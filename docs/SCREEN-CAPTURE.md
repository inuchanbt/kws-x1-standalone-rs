# KWS-X1 Screen Capture on firmware 0.13.1

This hardware-test candidate combines upstream `firmware-v0.13.1` (5913850) with the screenshot journal and boot-group filenames from the capture fork. The `capture` binary provides normal measurement and charging controls together with screenshot capture. For Charging Logs use the upstream `firmware` binary with its `logger` feature. Both applications use the same six dedicated flash sectors.

## Taking and exporting screenshots

Hold Left + Right for about half a second to save the displayed screen. On PD, Charger, Cable or System details, release before two seconds for a screen image or hold for two seconds for the full list. Wait for `CAPTURE SAVED`. Power up from a PC data cable with Left + Right held to export the read-only BMP drive. Keep the opposite connector empty and the slider at OFF/PASS.

Files from the same measurement boot share a prefix such as `0001_`. A later boot that saves a capture gets another group. Older untagged records keep their original names. Copy the files you need before changing firmware. If you are running Charging Logs, export your CSVs from that firmware first. Occupied sectors can limit free space when switching applications.

## Building and packaging

Build the application from this branch with Rust 1.99.1 and the `thumbv7em-none-eabihf` target. The candidate binaries were built with the following feature set.

```powershell
$env:KWS_INSTALLER_MANUFACTURER = 'usb.pd.epr.240w@gmail.com'
cargo build --release --locked -p firmware --bin capture --bin unpacker --features screen-capture,usb-install --target thumbv7em-none-eabihf
cargo test --locked -p firmware-core --features capture-backup --test screenshot
```

The Windows split test bundle contains **two standalone images**. Both passed packer audits against the candidate ELF and dry runs with the official Windows flasher v0.3.1. The split packer installs the upper code through a temporary unpacker, then installs the main application directly using the stock bootloader. A separate offline experiment with the v0.13.1 packer and USB unpacker produced one X1C with two automatic stages. Its audit and dry run used a locally built flasher with the same installer manufacturer. The split ZIP below uses the manual procedure.

For the split packages, use the capture fork's `firmware-pack`, non-USB `unpacker` and `tools/logger_package_audit.py` from [the previous four-digit candidate source](https://github.com/inuchanbt/kws-x1-standalone-rs/commit/318d63c75c98b36586582d06f216b09d647b4179). Build the host packer with `cargo build -p firmware-pack --release --locked` and the unpacker with `cargo build -p firmware --bin unpacker --release --locked --target thumbv7em-none-eabihf` in the older checkout. Pass the **new** capture ELF via `--firmware` and the split toolchain via `--unpacker`, `--packer` and `--flasher`. Give the audit script a fresh output directory via `--out`. It builds and audits both images against the input ELFs, checks rejection of damaged images and runs the flasher offline.

## Windows installation

Extract the candidate Windows split ZIP and run the following command in its directory. The offline check verifies file hashes and rehearses both images with the meter disconnected.

```powershell
.\CHECK-OFFLINE.ps1
```

Back up wanted captures and charging logs from the currently installed firmware. Disconnect the charger and load, set the unpowered meter to OFF/PASS, leave its opposite port empty and use a PC data cable on the female USB-C port. Use both files from the same ZIP.

1. Hold Back + OK while connecting to the PC. Release after about one second and confirm Bootloader V1.1. Run the upper stage.

   ```powershell
   .\flasher.exe --image .\firmware-upper.X1C --confirm-sha256 5cd53af67e73ff08c101f0b16525284f71e800df021eae3eb2c44b89fa99a752
   ```

   Wait for **two short backlight flashes followed by steady light**. Proceed only after observing this signal.

2. Disconnect, then use Back + OK to enter Bootloader V1.1 again. Run the main stage.

   ```powershell
   .\flasher.exe --image .\firmware.X1C --confirm-sha256 4d76e95c436a0b65d07b4a0071cefad097d6675868bba86909b02c83f1311001
   ```

   Keep USB connected until the normal measurement screen appears.

## Size and validation

With Rust 1.99.1 and the same locked ARM release settings, the integrated source originally exceeded main FLASH by 1,028 bytes at the final linker section. The capture build now shares calls to the existing numeric and text formatters in the UI, PD detail and System pages. Only the normal measurement UI calls the SCP ratings formatter, after startup verifies the upper image. Its code sits alongside the existing meter header in upper flash.

| Region | Used | Limit | Free |
| --- | ---: | ---: | ---: |
| Main load image including the initial values of .data | 209,712 B | 209,916 B | 204 B |
| Upper code | 122,528 B | 122,880 B | 352 B |

The dedicated capture sectors still start at `0x62000`. The existing 40 KiB minimum stack assertion passed. These are link-time sizes. The 55 host tests covered capture compatibility, charger scan, SCP controls, settings, charging logs, screen rendering and the unpacker margin. All 29 host example screens matched the RGB pixels of the upstream v0.13.1 reference images with the logger UI and capture formatting selected. This candidate has not been installed on a meter. The previous [0.13.0 release](https://github.com/inuchanbt/kws-x1-standalone-rs/releases/tag/firmware-v0.13.0-capture.1) has its own hardware test record.

## 日本語

本家v0.13.1のSCP定格表示・設定保存を取り込み、通常BMP・縦長BMP・起動番号を維持した実機試験用候補です。mainの空きは204 B、上位は352 Bです。保存領域は従来どおりです。Windows用ZIPは前版と同じ「上位用→main用」の2ファイル構成です。実機では未検証です。更新する際は現在のファームのUSB出力で必要なBMP・CSVを退避し、上の手順で各段階の表示を確認してください。
