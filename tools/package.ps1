# Empaqueta la app para distribuir: .exe release + assets/ en un zip.
# Uso:  pwsh -File tools/package.ps1
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$app  = Join-Path $root "app"
$dist = Join-Path $root "dist"
$ver  = (Select-String -Path (Join-Path $app "Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value

Push-Location $app
cargo build --release
if ($LASTEXITCODE -ne 0) { Pop-Location; throw "cargo build fallo" }
Pop-Location

$stage = Join-Path $dist "wow-cursors-$ver-win64"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null

Copy-Item (Join-Path $app "target\release\wow-cursors.exe") $stage
Copy-Item (Join-Path $app "assets") $stage -Recurse
Copy-Item (Join-Path $root "README.md") $stage
Copy-Item (Join-Path $root "LICENSE") $stage

$zip = "$stage.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path "$stage\*" -DestinationPath $zip
Remove-Item $stage -Recurse -Force

"listo: $zip ({0:N2} MB)" -f ((Get-Item $zip).Length / 1MB)
