$ErrorActionPreference = "Stop"
cargo build --release -p eft
$out = "target\x86_64-pc-windows-msvc\release\eft.dll"
if (!(Test-Path $out)) { throw "build produced no dll" }
Copy-Item $out "eft.dll" -Force
Write-Host "eft.dll  $((Get-Item eft.dll).Length) bytes"
