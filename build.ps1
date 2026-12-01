$ErrorActionPreference = "Stop"
# CRT estático: o .exe não precisa do VC++ Redistributable
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release
$f = Get-Item .\target\release\vinovim-taskbar.exe
"OK -> {0} ({1:N0} KB)" -f $f.FullName, ($f.Length / 1KB)
