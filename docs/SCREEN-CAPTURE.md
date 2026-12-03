# KWS-X1 Screen Capture on firmware 0.13.0

Screen Capture v0.13.0-capture.1 combines upstream `firmware-v0.13.0` with the screenshot journal and boot-group filenames from the capture fork. The `capture` binary provides normal measurement and charging controls together with screenshot capture. For Charging Logs use the upstream `firmware` binary with its `logger` feature. Both applications use the same six dedicated flash sectors.

## Taking and exporting screenshots

Hold Left + Right for about half a second to save the displayed screen. On PD, Charger, Cable or System details, release before two seconds for a screen image or hold for two seconds for the full list. Wait for `CAPTURE SAVED`. Power up from a PC data cable with Left + Right held to export the read-only BMP drive. Keep the opposite connector empty and the slider at OFF/PASS.

Files from the same measurement boot share a prefix such as `0001_`. A later boot that saves a capture gets another group. Older untagged records keep their original names. Copy the files you need before changing firmware. If you are running Charging Logs, export your CSVs from that firmware first. Occupied sectors can limit free space when switching applications.

## Building and packaging

Build the application from this branch with Rust 1.99.1 and the `thumbv7em-none-eabihf` target. The published binaries were built with the following feature set.

```powershell
$env:KWS_INSTALLER_MANUFACTURER = 'usb.pd.epr.240w@gmail.com'
cargo build --release --locked -p firmware --bin capture --bin unpacker --features screen-capture,usb-install --target thumbv7em-none-eabihf
cargo test --locked -p firmware-core --features capture-backup --test screenshot
```

The Windows release uses **two standalone images**. The upstream single-file USB installer rehearsal rejected the capture application's in-place decompression layout. The split packer installs the upper code through a temporary unpacker, then installs the main application directly using the stock bootloader. The USB unpacker from the command above is only for evaluating upstream packaging.

For the split packages, use the capture fork's `firmware-pack`, non-USB `unpacker` and `tools/logger_package_audit.py` from [the previous four-digit candidate source](https://github.com/inuchanbt/kws-x1-standalone-rs/commit/318d63c75c98b36586582d06f216b09d647b4179). Build the host packer with `cargo build -p firmware-pack --release --locked` and the unpacker with `cargo build -p firmware --bin unpacker --release --locked --target thumbv7em-none-eabihf` in the older checkout. Pass the **new** capture ELF via `--firmware` and the split toolchain via `--unpacker`, `--packer` and `--flasher`. Give the audit script a fresh output directory via `--out`. It builds and audits both images against the input ELFs, checks rejection of damaged images and runs the flasher offline.

## Windows installation

Download the Windows ZIP and SHA256SUMS.txt from the [Screen Capture release](https://github.com/inuchanbt/kws-x1-standalone-rs/releases/tag/firmware-v0.13.0-capture.1). Check the ZIP SHA-256, extract the ZIP, then run the following in PowerShell in the extracted directory. The offline check verifies the files and runs both flasher dry runs with the meter disconnected.

```powershell
.\CHECK-OFFLINE.ps1
```

Back up wanted captures and charging logs from the currently installed firmware. Disconnect the charger and load, set the unpowered meter to OFF/PASS, leave its opposite port empty and use a PC data cable on the female USB-C port. Use both files from the same ZIP.

1. Hold Back + OK while connecting to the PC. Release after about one second and confirm Bootloader V1.1. Run the upper stage.

   ```powershell
   .\flasher.exe --image .\firmware-upper.X1C --confirm-sha256 c8f0eb056d9f31e923d00b032df03e55dd64c3c01f610c0775d952ee492cd0a4
   ```

   Wait for **two short backlight flashes followed by steady light**. Proceed only after observing this signal.

2. Disconnect, then use Back + OK to enter Bootloader V1.1 again. Run the main stage.

   ```powershell
   .\flasher.exe --image .\firmware.X1C --confirm-sha256 57368c9706783345a4f23c985c95170f7597f3743b29239f7eb194b41095e0d9
   ```

   Keep USB connected until the normal measurement screen appears.

## Validation

Both images were installed on one KWS-X1 with Bootloader V1.1 using the bundled Windows flasher v0.3.1. The System page reported version 0.13.0. On PC USB power the meter saved and exported a 240 × 135 `0001_OVERVIEW01.BMP`. After a power cycle it exported a 240 × 324 `0002_SYSTEM02.BMP`, including the final flash-storage row. The first BMP still matched its previous PC backup by SHA-256. The 16 host capture tests passed. The upper section is 122,272 bytes and ends 608 bytes before the dedicated storage boundary at `0x62000`.

This release's physical test covered Overview and System. Active charging, the other detail pages, interrupted updates and downgrade recovery were outside that test.

## 日本語

本家0.13.0をベースにした画面キャプチャ版です。通常BMP、詳細画面の縦長BMP、起動単位の4桁以上のファイル名に対応します。充電ログを使う場合は本家のCharging Logs版を選んでください。切り替え前に、現在のファームのUSB出力で必要なBMP・CSVを退避してください。

Windows版は前版と同じ2ファイル構成です。上の手順で先に `firmware-upper.X1C` を書き込み、バックライトが短く2回点滅して点灯したら、再度Bootloader V1.1に入り `firmware.X1C` を書き込んでください。実機1台で通常起動、Overviewの通常BMP、再起動後のSystemの縦長BMP、最初の画像のハッシュ一致を確認しました。
