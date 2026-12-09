import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";

const { invokeMock, listeners } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invokeMock(...args) }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, listener: (event: { payload: unknown }) => void) => {
    listeners.set(name, listener);
    return () => listeners.delete(name);
  }),
}));
vi.mock("../AiChat", () => ({ default: () => null }));
vi.mock("../WikiView", () => ({ default: () => null }));
vi.mock("../CodeEditor", () => ({ default: () => null }));

const ready = { status: "ready", path: "D:\\SDK\\esp-idf", platform: "windows" };
const missing = { status: "not_installed", platform: "windows", error: "ESP-IDF Python is missing." };

function pending<T>() {
  let resolve!: (result: T) => void;
  const promise = new Promise<T>(finish => { resolve = finish; });
  return { promise, resolve };
}

function openSetup() {
  fireEvent.click(screen.getByRole("button", { name: /Setup \/ Repair ESP-IDF/ }));
  return within(screen.getByRole("dialog", { name: "Setup / Repair ESP-IDF" }));
}

describe("Toolchain status in the sidebar", () => {
  beforeEach(() => {
    localStorage.clear();
    localStorage.setItem("vibe-active-view", "editor");
    listeners.clear();
    invokeMock.mockReset();
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "check_toolchain") return missing;
      if (command === "get_idf_custom_paths") return { idf_path: "D:\\SDK\\esp-idf", tools_path: "D:\\SDK\\tools" };
      return [];
    });
  });

  afterEach(cleanup);

  it("checks the SDK once on startup and keeps the editor clear while a check is pending or the SDK is missing", async () => {
    const initial = pending<typeof missing>();
    const original = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation((command: string) => command === "check_toolchain" ? initial.promise : original(command));
    render(<App />);

    expect(screen.getByText("Checking ESP-IDF…")).toHaveAttribute("role", "status");
    expect(screen.queryByText("Toolchain not installed")).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: "F5" });
    fireEvent.keyDown(window, { key: "F5" });

    await act(async () => initial.resolve(missing));
    expect(screen.getByText("ESP-IDF needs setup")).toBeVisible();
    expect(screen.getByRole("button", { name: "ESP-IDF setup required" })).toBeDisabled();
    expect(screen.queryByText(missing.error)).not.toBeInTheDocument();
    expect(invokeMock.mock.calls.filter(([command]) => command === "check_toolchain")).toHaveLength(1);
    expect(invokeMock).not.toHaveBeenCalledWith("check_esp_idf");
    expect(invokeMock.mock.calls.some(([command]) => command === "download_toolchain")).toBe(false);

    expect(openSetup().getByRole("alert")).toHaveTextContent(missing.error);
  });

  it("rechecks after saving paths even if a check from the previous configuration is still pending", async () => {
    const initial = pending<typeof missing>();
    const original = invokeMock.getMockImplementation()!;
    const checks = vi.fn().mockReturnValueOnce(initial.promise).mockResolvedValue(ready);
    invokeMock.mockImplementation((command: string) => command === "check_toolchain" ? checks() : original(command));
    render(<App />);
    const setup = openSetup();
    const save = setup.getByRole("button", { name: "Save & Apply" });
    await waitFor(() => expect(save).toBeEnabled());
    await act(async () => { fireEvent.click(save); });
    expect(checks).toHaveBeenCalledTimes(1);

    await act(async () => initial.resolve(missing));
    expect(await screen.findByText("ESP-IDF Ready")).toHaveAttribute("title", ready.path);
    expect(screen.getByRole("button", { name: /Build & Flash/ })).toBeEnabled();
    expect(checks).toHaveBeenCalledTimes(2);
  });

  it("shows progress inline and preserves the full installation error in Setup", async () => {
    const original = invokeMock.getMockImplementation()!;
    let rejectInstall!: (error: string) => void;
    const download = new Promise((_resolve, reject) => { rejectInstall = reject; });
    invokeMock.mockImplementation((command: string) => command === "download_toolchain" ? download : original(command));
    render(<App />);
    await screen.findByText("ESP-IDF needs setup");
    const setup = openSetup();
    await act(async () => { fireEvent.click(setup.getByRole("button", { name: "Install from Espressif" })); });
    expect(invokeMock).toHaveBeenCalledWith("download_toolchain", { url: null, destination: null });

    act(() => listeners.get("toolchain-progress")?.({ payload: { stage: "verifying", percent: 15, message: "Checking signature" } }));
    expect(screen.getByText("15% — Checking signature")).toBeVisible();
    expect(screen.queryByText("Setup Error")).not.toBeInTheDocument();

    const error = "Espressif installer SHA-256 or size did not match the pinned release.";
    await act(async () => rejectInstall(error));
    expect(screen.queryByText("15% — Checking signature")).not.toBeInTheDocument();
    expect(openSetup().getByRole("alert")).toHaveTextContent(error);
  });

  it.each(["linux", "macos"])("opens the native %s setup route from the sidebar", async platform => {
    const original = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation((command: string) => command === "check_toolchain"
      ? Promise.resolve({ ...missing, platform }) : original(command));
    render(<App />);
    await screen.findByText("ESP-IDF needs setup");

    const setup = openSetup();
    expect(setup.queryByRole("button", { name: "Install from Espressif" })).not.toBeInTheDocument();
    if (platform === "macos") expect(setup.getByRole("region", { name: "macOS ESP-IDF setup" })).toBeVisible();
    else expect(setup.getByText(/ESP-IDF.*Linux/)).toBeVisible();
  });
});
