# KWS-X1 Screen Capture v0.15.0-capture.test.1

Private hardware test candidate based on [upstream firmware v0.15.0](https://github.com/kralonur/kws-x1-standalone-rs/releases/tag/firmware-v0.15.0) (`cc32b83d7bc50e6fdbbb4e5de4ba712d340bc7c2`). The direct BMP format and boot filenames come from [v0.14.0-capture.1](https://github.com/inuchanbt/kws-x1-standalone-rs/releases/tag/firmware-v0.14.0-capture.1). **Hardware validation is pending.**

## Using Screen Capture

* Hold Left + Right for about 0.5 s to save the displayed image. On PD, Charger, Cable and System detail lists, release between 0.5 s and 2 s for the screen, or hold for 2 s for the entire list. The meter shows `CAPTURE SAVED` or `FULL PAGE BMP SAVED` after committing an image. Very complex images can exceed the palette or record limit.
* For read-only export, disconnect other equipment, set OFF/PASS and leave the opposite port empty. Hold only Left + Right while powering up over a PC data cable. Copy the BMPs from **KWS X1**. Images taken during the same measurement boot have a common prefix such as `0001_`. Old untagged files keep their names.
* A separate Back + Left + Right boot opens the destructive clear prompt. Use Back to cancel. Keep this chord out of routine tests.
* The default firmware build has Charging Logs and Page Snapshots. The `screen-capture` build uses this storage for direct BMPs and omits the log menu and logging hooks. The normal measurement, charger controls, v0.15.0 PD stack and updated EPR receive path are compiled into the capture image.

## Storage and checks

Back up each installed build's files before switching. Copy all BMPs from Screen Capture, or `STORAGE.BIN`, `STATUS.TXT` and all CSVs from Charging Logs. Check the files on the PC before updating. Official firmware can overwrite the first BMP sector. Other occupied sectors can limit free space after switching. No conversion or automatic clearing is performed.

The code limit for capture is `0x62000`. Direct BMP storage remains at `[0x62000, 0x6e000)`. As in the previous fork, up to two blank non-energy settings sectors can be borrowed while leaving a blank spare. The linker, packer, unpacker and startup verification use the capture boundary. The packer checks the firmware and both unpackers for matching profile markers. QC and shared single-wire routines run from main. The shared UI supplies the same detail rows for display and full-page BMPs.

| Local ARM release build | Main bytes | Upper bytes | .data | .bss | SRAM2 | Static stack space |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Unchanged upstream tag | 206,944 | 128,572 | 3,960 | 46,672 | 64,800 | 39,224 |
| Capture branch, default Charging Logs | 207,168 | 128,580 | 3,960 | 46,672 | 64,800 | 39,224 |
| Screen Capture | 209,352 | 121,904 | 3,960 | 43,584 | 64,800 | 42,312 |

Main has 564 B left below the descriptor. Upper ends at `0x61c30`, leaving 976 B before the BMP area. Its last erase sector ends at `0x62000` exclusive. Stack space is a linker budget. Runtime stack use, power interruption, USB operation, PD 3.3 and EPR timing are unverified on the device. These are local builds and can differ from upstream binaries.

## Rebuild and audit on the host

Use Rust 1.99.1 with the `thumbv7em-none-eabihf` target. The commands below assume a fresh checkout, the default target directory, and PowerShell. The single X1C carries a USB second stage. Use the matching packer and both unpackers from this source. Keep the meter disconnected for the offline checks.

```powershell
$env:KWS_INSTALLER_MANUFACTURER = 'usb.pd.epr.240w@gmail.com'
$arm = 'thumbv7em-none-eabihf'
$elf = "target/$arm/release"
cargo build --release --locked -p firmware --target $arm --features screen-capture
Copy-Item "$elf/firmware" target/capture.elf
Copy-Item "$elf/unpacker" target/capture-unpacker.elf
cargo build --release --locked -p firmware --bin unpacker --target $arm --features screen-capture,usb-install
Copy-Item "$elf/unpacker" target/capture-usb.elf
$inputs = @('--firmware','target/capture.elf','--unpacker','target/capture-unpacker.elf','--usb-unpacker','target/capture-usb.elf')
cargo run --release --locked -p firmware-pack -- pack @inputs --out target/firmware.X1C
$hash = (Get-FileHash target/firmware.X1C -Algorithm SHA256).Hash.ToLowerInvariant()
cargo run --release --locked -p firmware-pack -- audit @inputs --image target/firmware.X1C --confirm-sha256 $hash
cargo test --locked -p firmware-core -p firmware-pack -p firmware-image -p fusb302-session -p log-viewer --lib --tests --features firmware-core/capture-backup
cargo test --locked -p log-viewer --example screens
cargo test --locked -p meter-ui --test capture_images --features screen-capture
```

The PC test runs passed 151 + 12 + 3 tests, including RGB565 round trips of synthetic Graph and Ripple pages, four detail headers and off-screen rows. A separate host harness read a previous unit's five-sector Charging Logs backup with simulated flash reads and the capture scanner and FAT renderer. All seven retained Overview and System BMPs matched their archived names and bytes. The harness stubbed erases and confirmed the two capture sectors were selected. A simulated invalid legacy slot stopped the clear. Neither test operates a physical meter.

## 日本語

本家v0.15.0を基にした非公開の実機試験候補です。通常充電操作を残し、Charging LogsとPage Snapshotsの代わりに直接BMP保存を組み込みました。従来の連番と縦長画像に対応します。更新は1ファイルでUSBの2段階処理を行う方式です。以前の上位用ファイルとの併用はできません。

更新前に現行版からBMPまたは `STORAGE.BIN`・`STATUS.TXT`・全CSVをPCへ退避し、照合してください。通常撮影は左右同時押し約0.5秒、詳細画面の縦長撮影は約2秒です。USB出力はOFF/PASSで左右だけを押しながらPCへ接続します。消去操作は不要です。

PCでのビルドと旧画像の照合が済んでいます。実機での起動、画像保存、USB出力、PD 3.3・EPRの動作、電断復旧は未検証です。
