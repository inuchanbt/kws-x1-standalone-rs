# KWS-X1 Screen Capture on firmware 0.14.0

Screen Capture v0.14.0-capture.1 is based on [upstream firmware v0.14.0](https://github.com/kralonur/kws-x1-standalone-rs/releases/tag/firmware-v0.14.0). The capture build provides normal measurement and charging controls along with direct BMP capture. The upstream Charging Logs build provides Page Snapshots through `STORAGE.BIN` and a PC renderer.

## Taking and exporting screenshots

Hold Left + Right for about half a second to save the displayed screen. On PD, Charger, Cable or System details, release before two seconds for a screen image or hold for two seconds for the full list. A normal image shows `CAPTURE SAVED`. A full detail page shows `FULL PAGE BMP SAVED`.

Power up from a PC data cable with Left + Right held to export the read-only **KWS X1** drive. Keep the opposite connector empty and the slider at OFF/PASS. Files from the same measurement boot share a prefix such as `0001_`. A later boot that saves a capture gets another group. Older untagged records keep their original names.

Export wanted files from the currently installed firmware before switching builds. Save BMPs from Screen Capture and copy CSVs and `STORAGE.BIN` from Charging Logs. The upstream v0.14.0 installer uses the first Screen Capture storage sector as upper code. PC copies preserve the files if switching builds changes on-device storage.

## Windows installation

Download the Windows ZIP and `SHA256SUMS.txt` from the [release page](https://github.com/inuchanbt/kws-x1-standalone-rs/releases/tag/firmware-v0.14.0-capture.1). Verify the ZIP SHA-256, extract it, then run the offline check in PowerShell with the meter disconnected. The script verifies the bundle's file hashes and runs both flasher dry runs.

```powershell
.\CHECK-OFFLINE.ps1
```

Disconnect the charger and load, set the unpowered meter to OFF/PASS, leave its opposite port empty and use a PC data cable on the female USB-C port. Use both files from the same ZIP.

1. Hold Back + OK while connecting to the PC. Release after about one second and confirm Bootloader V1.1. Run the upper stage.

   ```powershell
   .\flasher.exe --image .\firmware-upper.X1C --confirm-sha256 81d5e76c08131a6e81864df0ccbe4269f3cf1d4e50ccd0248337695c9159ece8
   ```

   Wait for **two short backlight flashes followed by steady light**. Proceed only after observing this signal.
2. Disconnect, then use Back + OK to enter Bootloader V1.1 again. Run the main stage.

   ```powershell
   .\flasher.exe --image .\firmware.X1C --confirm-sha256 0d2c300dbea997401eab2194a606623660675b2377f4930d3de298bfbb0e12db
   ```

   Keep USB connected until Overview appears.

## Build and validation

The release binaries were built from `4664a1d55dc98209cc58cbb1ba9adc683f56c006` with Rust 1.99.1 and the `thumbv7em-none-eabihf` target.

```powershell
$env:KWS_INSTALLER_MANUFACTURER = 'usb.pd.epr.240w@gmail.com'
cargo build --release --locked -p firmware --bin capture --bin unpacker --features screen-capture,usb-install --target thumbv7em-none-eabihf
cargo test --locked -p firmware-core --features capture-backup --test screenshot
```

For the manual split packages, build the standalone unpacker and host packer from [the split packer source](https://github.com/inuchanbt/kws-x1-standalone-rs/commit/318d63c75c98b36586582d06f216b09d647b4179). Build `firmware-pack` with `cargo build -p firmware-pack --release --locked` and the non-USB `unpacker` with `cargo build -p firmware --bin unpacker --release --locked --target thumbv7em-none-eabihf` in that checkout. Pass its unpacker and the new capture ELF to the packer with `pack --stage upper` and `pack --stage main`. Use the same inputs with `audit --stage upper` and `audit --stage main`.

| Flash region | Used | Free |
| --- | ---: | ---: |
| Main load image | 206,376 B | 3,540 B |
| Upper code | 119,416 B | 3,464 B |

Capture storage starts at `0x62000`. The 73 host tests, both split-image offline audits and both Windows flasher dry runs passed.

One KWS-X1 updated from Screen Capture v0.13.1 using the Windows flasher v0.3.1 and Bootloader V1.1. The meter booted normally and exported `0004_OVERVIEW06.BMP` (240 × 135) and `0004_SYSTEM07.BMP` (240 × 324). The System image showed firmware 0.14.0 and included the final flash-storage row. The five pre-update BMPs exported with their previous filenames and SHA-256 values. The hardware test covered the manual split update, Overview and System capture, and USB export.

## 日本語

本家v0.14.0ベースの画面キャプチャ版です。通常BMPと詳細画面の縦長BMPをUSBドライブから取り出せます。本家のPage Snapshotsを使う場合はCharging Logs版を使用してください。切り替え前に必要なBMP・CSV・`STORAGE.BIN`を退避してください。

Windows ZIPには、実機で確認した上位用とmain用を収録しています。**上位用 → main用**の順で、上位用の完了表示を確認してから再びBootloader V1.1に入ります。実機1台で通常起動、同じ起動番号 `0004` の通常BMPとSystem縦長BMPの保存・USB出力、更新前の5枚のSHA-256一致を確認しました。
