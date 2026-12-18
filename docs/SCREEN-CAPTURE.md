# KWS-X1 Screen Capture v0.15.0-capture.1

Based on [upstream firmware v0.15.0](https://github.com/kralonur/kws-x1-standalone-rs/releases/tag/firmware-v0.15.0). This fork saves BMPs directly on the meter. It retains the normal charging controls and replaces Charging Logs and Page Snapshots with Screen Capture.

## Windows x64 installation

**Use the included matching flasher.exe and one firmware.X1C.** The Windows flasher handles both USB stages in one command. Older separate upper images are incompatible. The upstream flasher uses a different USB manufacturer string and can time out after stage 1.

1. Back up all files before switching builds. For Screen Capture, copy the BMPs. For Charging Logs, copy `STORAGE.BIN`, `STATUS.TXT` and all CSVs. Check your copies. The builds share flash space. Switching can overwrite data.
2. Download `kws-x1-v0.15.0-capture.1-windows.zip` and `SHA256SUMS.txt` from [this release](https://github.com/inuchanbt/kws-x1-standalone-rs/releases/tag/firmware-v0.15.0-capture.1). Compare the ZIP hash with the entry in the downloaded text file using PowerShell.

```powershell
Get-FileHash .\kws-x1-v0.15.0-capture.1-windows.zip -Algorithm SHA256
```

3. Extract the ZIP to a new folder. Open PowerShell in that folder and run `.\CHECK-OFFLINE.ps1`. It checks the file hashes and installer strings and runs a dry run without opening the device. Stop if any check fails.
4. Disconnect chargers and loads. Set **OFF/PASS** and leave the opposite port empty. Hold **Back + OK** while connecting the meter's USB-C receptacle to the PC with a data cable. Release after about one second. Confirm Bootloader V1.1. Connect only one meter.
5. Run this command once. **Keep the cable connected until Overview appears**, even if the screen is blank or the transfer has finished. The meter writes main firmware after the transfer. A matching upper region is automatically skipped.

```powershell
.\flasher.exe --image .\firmware.X1C --confirm-sha256 6bfecee80264f31847a4a8cb6651b3e67d208ed706734eab8727c6658ef622b3
```

If stage 2 times out and Windows still sees the waiting installer with a blank backlit screen, keep it connected and repeat the command above with the same package. The flasher checks the build identity before resuming. If Overview has appeared, the installation is complete.

## Hardware checks on one KWS-X1

The first installation used the upstream flasher for stage 1. It timed out waiting for the installer. The matching Windows build included here resumed stage 2, sent 121,904 bytes and received verification from the meter. The meter booted to Overview. Seven previously archived BMPs still matched by SHA-256 after eight new captures. A subsequent FULL message left all 15 files unchanged.

After clearing, the next two capture groups used prefixes `0001_` and `0002_`. The 15 exported images included normal screens (240 × 135) and full-page System (240 × 324), PD Session (240 × 156) and Charger (240 × 264) images. System showed version 0.15.0. Available space and image complexity determine how many captures fit.

A second installation used the included flasher from Bootloader V1.1 in a single command. It verified stage 1, detected the installer automatically and skipped the matching upper region. Overview appeared and all 15 pre-update BMPs matched by filename, size and SHA-256. A single run with this flasher starting from a different upper region remains untested. PD 3.3 and EPR timing, peak stack use and power-loss recovery were outside this test.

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

Main has 564 B left below the descriptor. Upper ends at `0x61c30`, leaving 976 B before the BMP area. Its last erase sector ends at `0x62000` exclusive. Stack space is a linker budget. Runtime stack use, power interruption, PD 3.3 and EPR timing are unverified on the device. These are local builds and can differ from upstream binaries.

## Rebuild and audit on the host

Use a Windows C compiler for HIDAPI and Rust 1.99.1 with the `thumbv7em-none-eabihf` target. The commands below assume a fresh checkout, the default target directory, and PowerShell. The single X1C carries a USB second stage. Use the matching packer and both unpackers from this source. Keep the meter disconnected for the offline checks.

```powershell
$env:KWS_INSTALLER_MANUFACTURER = 'usb.pd.epr.240w@gmail.com'
$arm = 'thumbv7em-none-eabihf'
$elf = "target/$arm/release"
cargo build --release --locked -p flasher
cargo test --release --locked -p flasher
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

The flasher passed 14 host tests. The other PC test runs passed 151 + 12 + 3 tests, including RGB565 round trips of synthetic Graph and Ripple pages, four detail headers and off-screen rows. A separate host harness read a previous unit's five-sector Charging Logs backup with simulated flash reads and the capture scanner and FAT renderer. All seven retained Overview and System BMPs matched their archived names and bytes. The harness stubbed erases and confirmed the two capture sectors were selected. A simulated invalid legacy slot stopped the clear. Neither test operates a physical meter.

## 日本語

本家v0.15.0をベースにした直接BMP保存版です。通常の充電操作を残し、Charging LogsとPage Snapshotsの代わりにScreen Captureを搭載しています。

**更新には同梱のWindows x64用flasher.exeとfirmware.X1C 1本を使います。** 旧版の上位用ファイルは使えません。本家フラッシャーではUSB識別文字列の違いで2段階目がタイムアウトする場合があります。

1. 更新前にBMP、または充電ログの `STORAGE.BIN`・`STATUS.TXT`・全CSVを退避し、照合してください。保存領域の一部が重なるため、切り替えでデータが上書きされることがあります。
2. ZIPのSHA-256を公開の `SHA256SUMS.txt` と照合し、新規フォルダーに展開します。PowerShellで `.\CHECK-OFFLINE.ps1` を実行し、成功を確認します。
3. 充電器・負荷を外し、OFF/PASS、反対側端子は空の状態で、Back＋OKを押しながらPCへデータケーブルで接続します。約1秒後に離し、Bootloader V1.1を確認します。
4. 英語手順5のコマンドを1回実行し、**Overviewが出るまでUSBを抜かないでください。** 同じ上位データが入っていれば転送は自動省略されます。2段階目でタイムアウトし、画面が空白でバックライトが点灯し、Windowsにインストーラーが残っている場合は、接続を維持して同じ組で同じコマンドを再実行します。

通常撮影は左右同時押し約0.5秒、詳細一覧の縦長撮影は約2秒です。USB出力はOFF/PASSで左右だけを押しながらPCに接続し、KWS X1ドライブからコピーします。起動ごとにファイル名の先頭番号が変わります。消去後は番号が再利用されるため別フォルダーに退避してください。

実機1台で、同梱版による2段階目からの再開と121,904バイトの転送を確認しました。同じ版の再インストールでは、同梱版だけで最初から1コマンドで完了し、上位転送は自動省略されました。Overviewまで起動し、更新前後のBMP 15枚は全件SHA-256が一致しました。異なる上位データからの1回通しの転送、PD 3.3・EPRのタイミング、電断復旧は未確認です。
