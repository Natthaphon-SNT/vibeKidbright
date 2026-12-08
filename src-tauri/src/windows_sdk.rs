//! The official Espressif installer is a separate trust path from the legacy ZIPs.
use super::{emit_progress, make_http_client};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Read,
    os::windows::fs::OpenOptionsExt,
    path::{Component, Path, PathBuf, Prefix},
    process::Command,
    sync::{atomic::{AtomicBool, Ordering}, Arc},
    time::Duration,
};
use tauri::{AppHandle, Emitter};

const EIM_URL: &str = "https://github.com/espressif/idf-im-ui/releases/download/v0.23.2/eim-cli-windows-x64-v0.23.2.exe";
const EIM_SHA256: &str = "abf5a39676016ca5ab06438424d5019732a08c7bddcde4329452028daf842d5d";
const EIM_BYTES: u64 = 23_256_888;
const IDF_VERSION: &str = "v5.5.4";

fn install_parent(path: &Path) -> Result<PathBuf, String> {
    let parent = dunce::canonicalize(path)
        .map_err(|e| format!("Cannot open SDK destination {}: {e}", path.display()))?;
    if !parent.is_dir() {
        return Err(format!("The SDK destination is not a folder: {}", parent.display()));
    }
    let local_drive = matches!(parent.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)));
    let text = parent.to_string_lossy();
    // Espressif documents a Windows SDK/tools path limit of 90 characters.
    // Reserve space for the generated installation name and SDK subdirectories.
    if !local_drive || text.len() > 53 || !text.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'\\' | b'-' | b'_' | b'.')
    }) {
        return Err("Choose a short folder on a local drive without spaces or non-ASCII characters, such as D:\\ or D:\\SDK.".into());
    }
    Ok(parent)
}

fn create_installation_dir(parent: &Path) -> Result<PathBuf, String> {
    tempfile::Builder::new().prefix("VibeSDK-").rand_bytes(6).tempdir_in(parent)
        .map(tempfile::TempDir::keep)
        .map_err(|e| format!("Cannot create an SDK folder in {}: {e}. Choose a writable folder in Setup.", parent.display()))
}

fn default_destinations(executable: &Path, local_data: Option<PathBuf>) -> Vec<PathBuf> {
    let Some(drive) = executable.ancestors().last() else {
        return Vec::new();
    };
    let mut choices = Vec::new();
    // The app directory and the drive root can both be read-only for a standard user.
    if let Some(local) = local_data.filter(|path| path.starts_with(drive)) {
        choices.push(local);
    }
    if let Some(app_directory) = executable.parent().filter(|path| *path != drive) {
        choices.push(app_directory.to_owned());
    }
    choices.push(drive.to_owned());
    choices
}

fn installation_dir(destination: Option<&str>) -> Result<PathBuf, String> {
    if let Some(path) = destination {
        return create_installation_dir(&install_parent(Path::new(path))?);
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let local = directories::BaseDirs::new().map(|dirs| dirs.data_local_dir().to_owned());
    let drive = exe.ancestors().last().ok_or("Cannot determine the IDE's drive.")?;
    for choice in default_destinations(&exe, local) {
        if let Ok(parent) = install_parent(&choice) {
            if parent.starts_with(drive) {
                if let Ok(directory) = create_installation_dir(&parent) {
                    return Ok(directory);
                }
            }
        }
    }
    Err("The IDE's drive has no suitable writable SDK folder. Open Setup / Repair ESP-IDF and choose a short folder without spaces, such as D:\\SDK.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sdk_prefers_the_users_folder_on_the_same_drive() {
        let app = Path::new(r"C:\Users\user\AppData\Local\VibeKidbright IDE\vibe-kidbright.exe");
        let local = PathBuf::from(r"C:\Users\user\AppData\Local");
        assert_eq!(default_destinations(app, Some(local.clone()))[0], local);
        let app = Path::new(r"D:\VibeKidbright IDE\vibe-kidbright.exe");
        assert_eq!(default_destinations(app, Some(local)),
            vec![PathBuf::from(r"D:\VibeKidbright IDE"), PathBuf::from("D:\\")]);
    }
}

fn download_installer(path: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let mut response = make_http_client()?.get(EIM_URL).timeout(Duration::from_secs(180))
        .send().and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Cannot download Espressif Installation Manager: {e}"))?;
    let mut data = Vec::with_capacity(EIM_BYTES as usize);
    let mut chunk = [0; 64 * 1024];
    loop {
        if cancel.load(Ordering::SeqCst) { return Err("ESP-IDF installation cancelled.".into()); }
        let count = response.read(&mut chunk).map_err(|e| e.to_string())?;
        if count == 0 { break; }
        if data.len() + count > EIM_BYTES as usize { return Err("Espressif installer exceeded its pinned size.".into()); }
        data.extend_from_slice(&chunk[..count]);
    }
    if data.len() != EIM_BYTES as usize || format!("{:x}", Sha256::digest(&data)) != EIM_SHA256 {
        return Err("Espressif installer SHA-256 or size did not match the pinned release.".into());
    }
    fs::write(path, data).map_err(|e| format!("Cannot save Espressif installer: {e}"))
}

fn signed_installer(path: &Path, cancel: Arc<AtomicBool>) -> Result<fs::File, String> {
    // Keep a read-only handle that disallows writes or replacement until the
    // verified executable has finished running.
    let locked = OpenOptions::new().read(true).share_mode(1).open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::with_capacity(EIM_BYTES as usize);
    (&locked).take(EIM_BYTES + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() != EIM_BYTES as usize || format!("{:x}", Sha256::digest(&bytes)) != EIM_SHA256 {
        return Err("Espressif installer changed before signature verification.".into());
    }
    let powershell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows system directory unavailable.")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut command = Command::new(powershell);
    command.args(["-NoProfile", "-NonInteractive", "-Command",
        concat!("$s = Get-AuthenticodeSignature -LiteralPath $env:VIBEKIDBRIGHT_EIM_PAYLOAD; ",
                "if ($s.Status -ne 'Valid' -or $s.SignerCertificate.GetNameInfo('SimpleName', $false) ",
                "-ne 'Espressif Systems (Shanghai) Co., Ltd.') { exit 1 }")])
        .env("VIBEKIDBRIGHT_EIM_PAYLOAD", path);
    let result = crate::sdk_process::execute(command, Arc::new(|_, _| {}), cancel, Duration::from_secs(45))?;
    if !result.success { return Err("Windows could not validate the Espressif installer signature.".into()); }
    Ok(locked)
}

pub(super) fn install(
    app: &AppHandle, destination: Option<&str>, cancel: Arc<AtomicBool>,
) -> Result<(PathBuf, PathBuf), String> {
    let root = installation_dir(destination)?;
    let temp = root.join("temp");
    let registry = root.join("registry");
    let tools = root.join("tools");
    for path in [&temp, &registry] {
        fs::create_dir(path).map_err(|e| e.to_string())?;
    }
    let installer = root.join("eim.exe");
    emit_progress(app, "downloading", 5, &format!("Downloading Espressif Installation Manager to {}.", root.display()));
    download_installer(&installer, &cancel)?;
    emit_progress(app, "verifying", 15, "Verifying the Espressif installer SHA-256 and Windows signature...");
    let locked = signed_installer(&installer, cancel.clone())?;
    emit_progress(app, "extracting", 25, "Espressif is installing ESP-IDF 5.5.4 and the ESP32 compiler...");
    let mut command = Command::new(&installer);
    command.current_dir(&root)
        .args(["install", "--idf-versions", IDF_VERSION, "--target", "esp32",
            "--non-interactive", "true", "--do-not-track", "true",
            "--install-all-prerequisites", "true", "--skip-components-download", "true",
            "--mirror", "https://dl.espressif.com/github_assets",
            "--idf-mirror", "https://github.com", "--pypi-mirror", "https://pypi.org/simple"])
        .arg("--path").arg(&root)
        .arg("--tool-install-folder-name").arg(&tools)
        .arg("--tool-download-folder-name").arg(root.join("dist"))
        .arg("--esp-idf-json-path").arg(&registry)
        .arg("--activation-script-path-override").arg(&registry)
        .arg("--config-file-save-path").arg(root.join("eim_config.toml"))
        .env("TEMP", &temp).env("TMP", &temp)
        .env("PIP_CACHE_DIR", root.join("pip-cache")).env("UV_CACHE_DIR", root.join("uv-cache"))
        .env("IDF_TOOLS_PATH", &tools)
        .env_remove("IDF_PATH").env_remove("IDF_PYTHON_ENV_PATH").env_remove("VIRTUAL_ENV")
        .env_remove("PYTHONHOME").env_remove("PYTHONPATH").env_remove("ESP_IDF_VERSION");
    let handle = app.clone();
    let result = crate::sdk_process::execute(command, Arc::new(move |line, _| {
        let _ = handle.emit("terminal-output", line);
    }), cancel.clone(), Duration::from_secs(3600));
    drop(locked);
    let result = result?;
    if !result.success {
        let lines: Vec<_> = result.stderr.lines().rev().take(12).collect();
        return Err(format!("Espressif Installation Manager could not finish in {} (exit {:?}).\n{}",
            root.display(), result.code, lines.into_iter().rev().collect::<Vec<_>>().join("\n")));
    }
    let idf = root.join(IDF_VERSION).join("esp-idf");
    if !idf.join("tools/idf.py").is_file() || !tools.is_dir() {
        return Err(format!("Espressif installer did not generate the expected SDK layout in {}.", root.display()));
    }
    // EIM can reuse CMake/Ninja from the host PATH. Install any missing
    // build tools into the chosen SDK so it does not depend on another drive.
    let missing: Vec<_> = ["cmake", "ninja", "xtensa-esp-elf"].into_iter()
        .filter(|name| !tools.join(name).is_dir() && !tools.join("tools").join(name).is_dir())
        .collect();
    if !missing.is_empty() {
        emit_progress(app, "extracting", 85, "Installing build tools on the selected drive...");
        let python = tools.join("python").join(IDF_VERSION).join("venv/Scripts/python.exe");
        let mut command = Command::new(python);
        command.current_dir(&idf).arg(idf.join("tools/idf_tools.py"))
            .arg("--idf-path").arg(&idf).args(["--non-interactive", "install"]).args(missing)
            .env("IDF_TOOLS_PATH", &tools).env("IDF_PATH", &idf)
            .env("IDF_GITHUB_ASSETS", "dl.espressif.com/github_assets")
            .env("TEMP", &temp).env("TMP", &temp)
            .env_remove("PYTHONHOME").env_remove("PYTHONPATH");
        let handle = app.clone();
        let result = crate::sdk_process::execute(command, Arc::new(move |line, _| {
            let _ = handle.emit("terminal-output", line);
        }), cancel, Duration::from_secs(900))?;
        if !result.success {
            return Err(format!("Could not install missing ESP32 build tools on {}.\n{}", root.display(), result.stderr));
        }
    }
    Ok((idf, tools))
}
