# KWS-X1 Screen Capture on firmware 0.13.0

This hardware-test candidate combines upstream `firmware-v0.13.0` with the screenshot journal and boot-group filenames from the capture fork. The `capture` binary provides normal measurement and charging controls together with screenshot capture. For Charging Logs use the upstream `firmware` binary with its `logger` feature. Both applications use the same six dedicated flash sectors.

## Taking and exporting screenshots

Hold Left + Right for about half a second to save the displayed screen. On PD, Charger, Cable or System details, release before two seconds for a screen image or hold for two seconds for the full list. Wait for `CAPTURE SAVED`. Power up from a PC data cable with Left + Right held to export the read-only BMP drive. Keep the opposite connector empty and the slider at OFF/PASS.

Files from the same measurement boot share a prefix such as `0001_`. A later boot that saves a capture gets another group. Older untagged records keep their original names. Copy the files you need before changing firmware. If you are running Charging Logs, export your CSVs from that firmware first. Occupied sectors can limit free space when switching applications.

## Building and packaging

Build the application from this branch with Rust 1.99.1 and the `thumbv7em-none-eabihf` target. The candidate was built with the following feature set.

```powershell
$env:KWS_INSTALLER_MANUFACTURER = 'usb.pd.epr.240w@gmail.com'
cargo build --release --locked -p firmware --bin capture --bin unpacker --features screen-capture,usb-install --target thumbv7em-none-eabihf
cargo test --locked -p firmware-core --features capture-backup --test screenshot
```

The Windows candidate uses **two standalone images**. The upstream single-file USB installer rehearsal rejected the capture application's in-place decompression layout. The split packer installs the upper code through a temporary unpacker, then installs the main application directly using the stock bootloader. The USB unpacker from the command above is only for evaluating upstream packaging.

For the split packages, use the capture fork's `firmware-pack`, non-USB `unpacker` and `tools/logger_package_audit.py` from [the previous four-digit candidate source](https://github.com/inuchanbt/kws-x1-standalone-rs/commit/318d63c75c98b36586582d06f216b09d647b4179). Build the host packer with `cargo build -p firmware-pack --release --locked` and the unpacker with `cargo build -p firmware --bin unpacker --release --locked --target thumbv7em-none-eabihf` in the older checkout. Pass the **new** capture ELF via `--firmware` and the split toolchain via `--unpacker`, `--packer` and `--flasher`. Give the audit script a fresh output directory via `--out`. It builds and audits both images against the input ELFs, checks rejection of damaged images and runs the flasher offline.

## Windows test bundle

`firmware-upper.X1C` is stage 1 and `firmware.X1C` is stage 2. Each file has its own SHA-256 in `SHA256SUMS`. Both use the standalone mode of the included upstream Windows flasher v0.3.1. Each physical stage would require its own bootloader entry. The upper linker and packer boundary is `0x62000`, where dedicated screenshot storage begins. The package has only been checked offline for this version.

To repeat the two dry runs from the extracted bundle in PowerShell, with the meter disconnected:

```powershell
foreach ($line in Get-Content .\SHA256SUMS) {
    $hash, $name = $line -split '  ', 2
    if ((Get-FileHash -LiteralPath $name).Hash -ne $hash) { throw "Hash mismatch: $name" }
    if ($name.EndsWith('.X1C')) {
        .\flasher.exe --dry-run --image $name --confirm-sha256 $hash
        if ($LASTEXITCODE) { throw "Dry run failed: $name" }
    }
}
```

## 日本語

本家0.13.0をベースにした画面キャプチャ版です。通常BMP、詳細画面の縦長BMP、起動単位の4桁以上のファイル名に対応します。充電ログを使う場合は本家のCharging Logs版を選んでください。切り替え前に、現在のファームのUSB出力で必要なBMP・CSVを退避してください。

この候補は前版と同じ2ファイル構成です。順序は `firmware-upper.X1C` → `firmware.X1C` で、それぞれブートローダーから書き込む方式です。上記のdry runは本体を外して実行できます。この候補の本体起動・保存・USB出力は実機試験待ちです。
