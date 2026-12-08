# ดาวน์โหลดและติดตั้ง VibeKidbright IDE

ดาวน์โหลดฟรีจาก [GitHub Releases รุ่นล่าสุด](https://github.com/Natthaphon-SNT/vibeKidbright/releases/latest) โดยไม่ต้องมีบัญชี GitHub ตัวแอปและคู่มือใช้ [MIT License](../LICENSE) อ่านซอร์ส สร้างตัวติดตั้งเอง และแจกจ่ายต่อได้ตามเงื่อนไข MIT ไลบรารี โมเดล และทรัพยากรภายนอกมีเงื่อนไขของแต่ละรายการ

## เลือกไฟล์ให้ตรงกับเครื่อง

| เครื่อง | ไฟล์ใน Assets | วิธีติดตั้ง |
| --- | --- | --- |
| Windows x64 | `*_x64-setup.exe` | เปิดไฟล์และเลือกโฟลเดอร์ที่เขียนได้บน C หรือ D โหมดปกติติดตั้งสำหรับบัญชีที่เปิดตัวติดตั้ง เลือกภาษาไทยหรืออังกฤษได้ |
| Windows x64 สำหรับโรงเรียนและองค์กร | `*_x64_en-US.msi` | ใช้เมื่อผู้ดูแลติดตั้งผ่าน Windows Installer หรือนโยบายองค์กร |
| macOS Apple Silicon และ Intel | `*_universal.dmg` | เปิด DMG แล้วลากแอปไปไว้ใน Applications ถ้าบัญชีเขียนโฟลเดอร์กลางไม่ได้ ให้ใช้ Applications ในโฟลเดอร์ผู้ใช้ |
| Ubuntu 24.04 Desktop x64 | `*_amd64.deb` | เปิดด้วยตัวจัดการแพ็กเกจ หรือใช้ `sudo apt install ./ชื่อไฟล์.deb` แล้วเปิด VibeKidbright IDE จากเมนูแอป |

เช็ก Windows ที่ **Settings → System → About → System type** สำหรับ Ubuntu ใช้ **Settings → System → About** ใช้ไฟล์ที่ตรงกับสถาปัตยกรรมของเครื่อง

## เปิดใช้ครั้งแรก

- เปิด IDE เพื่ออ่านบทเรียน สร้างหรือแก้ไขโค้ด และค้นฐานความรู้ที่แนบมากับแอปได้ทันที ตัวติดตั้งแนบไลบรารีและโมเดลค้นหาไว้แล้ว การเปิด IDE ไม่ต้องมี Node.js, Rust หรือ ESP-IDF
- ติดตั้ง **ESP-IDF** เมื่อต้องการสร้างและแฟลชเฟิร์มแวร์ KidBright32 เท่านั้น บน Windows เปิด **Setup / Repair ESP-IDF → Install from Espressif** แล้วเลือกโฟลเดอร์สั้นที่บัญชีเขียนได้ เช่น `D:\SDK` เส้นทาง SDK ควรใช้อักษรอังกฤษและไม่มีช่องว่าง ส่วนโฟลเดอร์ตัว IDE มีช่องว่างได้
- บน macOS ดู [วิธีตั้งค่า ESP-IDF ให้ตรงกับชิป](macos-installer-setup.md) บน Ubuntu ติดตั้ง [ESP-IDF จาก Espressif](https://docs.espressif.com/projects/esp-idf/en/v5.5.4/esp32/get-started/linux-macos-setup.html) แล้วเลือก SDK และ Tools ผ่าน **Setup / Repair ESP-IDF → Manual Path** หาก Linux ไม่เห็นพอร์ต USB ให้ตรวจสิทธิ์ serial ของบัญชีกับผู้ดูแลเครื่อง
- บริการ AI บนคลาวด์ใช้บัญชีและ API key ของผู้ให้บริการที่เลือก เมื่อตั้งค่าบน Linux ให้ใช้เดสก์ท็อปที่มี Secret Service เช่น GNOME Keyring เพื่อเก็บ API key ผ่านระบบปฏิบัติการ

## ตรวจไฟล์และสถานะลายเซ็น

ใช้ `SHA256SUMS-windows.txt`, `SHA256SUMS-macos.txt` หรือ `SHA256SUMS-linux.txt` ที่แนบในรุ่นเดียวกันเพื่อตรวจว่าไฟล์ตรงกับไฟล์ที่เผยแพร่ บน Windows ใช้ PowerShell ในโฟลเดอร์ดาวน์โหลด และเปลี่ยนชื่อไฟล์ในคำสั่งให้ตรงกับไฟล์จริง

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath '.\ชื่อไฟล์ติดตั้ง.exe'
```

บน macOS ใช้ `shasum -a 256 -c SHA256SUMS-macos.txt` และบน Ubuntu ใช้ `sha256sum -c SHA256SUMS-linux.txt` ให้เก็บไฟล์ checksum และตัวติดตั้งไว้ในโฟลเดอร์เดียวกันก่อนตรวจ

รายงานใน Assets ระบุผลทดสอบการติดตั้งและสถานะลายเซ็นเท่าที่ตรวจได้ หาก Windows SmartScreen หรือ Gatekeeper แจ้งเตือน ให้ตรวจแหล่งดาวน์โหลดและนโยบายของเครื่องก่อนดำเนินการ สำหรับ Mac ดู [ขั้นตอน Open Anyway ของ Apple](https://support.apple.com/en-us/102445) เครื่องที่โรงเรียนหรือองค์กรจัดการอาจต้องให้ผู้ดูแลอนุญาตติดตั้ง

## English quick start

Download the package for your machine from [the latest public release](https://github.com/Natthaphon-SNT/vibeKidbright/releases/latest). Use the per-user `.exe` on Windows x64, the universal `.dmg` on Intel or Apple Silicon Mac, or the `amd64.deb` on Ubuntu 24.04 Desktop x64. The editor and local knowledge library work before ESP-IDF setup. Install the SDK in **Setup / Repair ESP-IDF** when you need to build or flash KidBright32 firmware. Cloud AI requires your own provider credentials.
