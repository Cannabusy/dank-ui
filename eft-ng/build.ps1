$ErrorActionPreference = "Stop"

# Emit a linker map file (eft.map) so crash RVAs can be resolved to symbols.
# MSVC ignores /MAP unless /DEBUG is also passed, and the profile's strip=symbols
# suppresses it — so disable stripping for these instrumented builds.
$env:RUSTFLAGS = "-C link-arg=/MAP -C link-arg=/DEBUG"
$env:CARGO_PROFILE_RELEASE_STRIP = "none"

cargo build --release -p eft
if ($LASTEXITCODE -ne 0) {
    throw "cargo build failed - refusing to copy a stale dll"
}

$out = "target\x86_64-pc-windows-msvc\release\eft.dll"
if (!(Test-Path $out)) { throw "build produced no dll" }
Copy-Item $out "eft.dll" -Force
Write-Host "eft.dll  $((Get-Item eft.dll).Length) bytes"

