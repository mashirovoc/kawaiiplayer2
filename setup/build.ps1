# インストーラー(自作)を作る: アプリを release ビルドして payload.zip にまとめ、インストーラーをビルドして out/ に置く
$root = Split-Path $PSScriptRoot -Parent
$dev = "$root/dev"
Push-Location $dev
cargo build --release
$ok = $LASTEXITCODE
Pop-Location
if ($ok -ne 0) { exit 1 }
$zip = "$PSScriptRoot/payload.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path "$dev/target/release/kawaiiplayer2.exe", "$dev/vendor/mpv/libmpv-2.dll", "$dev/assets" -DestinationPath $zip -CompressionLevel Optimal
Set-Location $PSScriptRoot
cargo build --release
if ($LASTEXITCODE -ne 0) { exit 1 }
$ver = (Select-String -Path "$dev/Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
New-Item -ItemType Directory -Force out | Out-Null
Copy-Item target/release/kawaiiplayer2-setup.exe "out/kawaiiplayer2-setup-$ver.exe" -Force
Write-Host "setup/out/kawaiiplayer2-setup-$ver.exe を作りました"
