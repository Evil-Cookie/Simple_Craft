$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
$version = (Select-String '^version = "([^"]+)"' Cargo.toml).Matches[0].Groups[1].Value
$compiler = Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe'
if (!(Test-Path $compiler)) { $compiler = 'makensis.exe' }
New-Item -ItemType Directory -Force dist | Out-Null
cargo build --locked --release
if ($LASTEXITCODE) { throw 'Cargo build failed' }
$env:PYTHONUTF8 = '1'
python packaging/notices.py x86_64-pc-windows-msvc | Set-Content -Encoding utf8 target/ThirdParty.txt
if ($LASTEXITCODE) { throw 'Dependency notices failed' }
& $compiler "/DVERSION=$version" packaging/windows.nsi
if ($LASTEXITCODE) { throw 'NSIS failed' }
