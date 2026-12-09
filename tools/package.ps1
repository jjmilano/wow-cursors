<#
.SYNOPSIS
  Empaqueta la app wow-cursors para distribuir (Windows x64).

.DESCRIPTION
  Compila app/ en modo release (salvo -SkipBuild), arma un stage reproducible en
  dist/wow-cursors-<ver>-win64/ con el exe, README.md, LICENSE y docs/ (si existen),
  genera SHA256SUMS.txt, comprime el stage a zip, lo borra y verifica el resultado.

  Todas las rutas se derivan de $PSScriptRoot: funciona desde cualquier cwd.
  Es idempotente: se puede correr las veces que haga falta.
  Compatible con PowerShell 7.x y Windows PowerShell 5.1.

.EXAMPLE
  pwsh -NoProfile -File tools/package.ps1

.EXAMPLE
  pwsh -NoProfile -File tools/package.ps1 -SkipBuild

.EXAMPLE
  pwsh -NoProfile -File tools/package.ps1 -DryRun
#>
[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [switch]$DryRun
)

$ErrorActionPreference = "Stop"

# --- Rutas derivadas del script, nunca del cwd -------------------------------
$scriptDir = $PSScriptRoot
if ([string]::IsNullOrEmpty($scriptDir)) { throw "No pude resolver \$PSScriptRoot" }
$repo   = Split-Path -Parent $scriptDir
$app    = Join-Path $repo "app"
$dist   = Join-Path $repo "dist"
$cargo  = Join-Path $app "Cargo.toml"
$exe    = Join-Path $app "target\release\wow-cursors.exe"

function Get-AppVersion {
    param([string]$ManifestPath)
    if (-not (Test-Path -LiteralPath $ManifestPath -PathType Leaf)) {
        throw "No encontre el manifest: $ManifestPath"
    }
    $inPackage = $false
    foreach ($line in (Get-Content -LiteralPath $ManifestPath)) {
        $trim = $line.Trim()
        if ($trim -match '^\[([^\]]+)\]$') {
            $section = $matches[1].Trim()
            $inPackage = ($section -eq "package")
            continue
        }
        if ($inPackage -and $trim -match '^version\s*=\s*"([^"]+)"') {
            return $matches[1]
        }
    }
    throw "No encontre 'version = ""x.y.z""' en la seccion [package] de $ManifestPath"
}

# --- Version y nombres --------------------------------------------------------
$version = Get-AppVersion -ManifestPath $cargo
$stageName = "wow-cursors-$version-win64"
$stage     = Join-Path $dist $stageName
$zip       = Join-Path $dist "$stageName.zip"
$zipSums   = Join-Path $dist "SHA256SUMS.txt"

function Test-ItemKind {
    param([string]$Path, [string]$Kind)
    if ($Kind -eq "dir") { return (Test-Path -LiteralPath $Path -PathType Container) }
    return (Test-Path -LiteralPath $Path -PathType Leaf)
}

# Contenido del paquete: el exe es obligatorio; el resto se incluye si existe.
$plan = @()
$plan += [pscustomobject]@{ Name = "wow-cursors.exe"; Source = $exe;                          Kind = "file"; Required = $true  }
$plan += [pscustomobject]@{ Name = "README.md";       Source = (Join-Path $repo "README.md");  Kind = "file"; Required = $false }
$plan += [pscustomobject]@{ Name = "LICENSE";         Source = (Join-Path $repo "LICENSE");    Kind = "file"; Required = $false }
$plan += [pscustomobject]@{ Name = "docs";            Source = (Join-Path $repo "docs");       Kind = "dir";  Required = $false }

Write-Host "== wow-cursors: empaquetado =="
Write-Host "  repo:    $repo"
Write-Host "  version: $version (de app/Cargo.toml)"
Write-Host "  stage:   $stage"
Write-Host "  zip:     $zip"
if ($SkipBuild) { Write-Host "  build:   omitido (-SkipBuild)" } else { Write-Host "  build:   cargo build --release" }

if ($DryRun) {
    Write-Host ""
    Write-Host "[DRY-RUN] No se crea, compila ni modifica ningun archivo."
    Write-Host "Plan:"
    if ($SkipBuild) {
        Write-Host "  1. build: omitido (-SkipBuild)"
    } else {
        Write-Host "  1. compilar: cargo build --release (en $app)"
    }
    Write-Host "  2. borrar stage previo si existe: $stage"
    Write-Host "  3. crear stage: $stage"
    Write-Host "  4. copiar al stage:"
    foreach ($item in $plan) {
        $exists = Test-ItemKind -Path $item.Source -Kind $item.Kind
        if ($exists) {
            $state = "existe"
        } elseif ($item.Required) {
            $state = "FALTA (obligatorio)"
        } else {
            $state = "no existe, se omite"
        }
        Write-Host ("       - {0,-16} <- {1}  [{2}]" -f $item.Name, $item.Source, $state)
    }
    Write-Host "  5. escribir $stage\SHA256SUMS.txt (hash SHA256 de wow-cursors.exe)"
    Write-Host "  6. comprimir stage -> $zip"
    Write-Host "  7. borrar el stage"
    Write-Host "  8. escribir $zipSums (hash SHA256 del zip)"
    Write-Host "  9. verificar que el zip existe y pesa mas de 1 MB"
    Write-Host "[DRY-RUN] OK: no se modifico nada."
    exit 0
}

# --- Build --------------------------------------------------------------------
if (-not $SkipBuild) {
    Write-Host ""
    Write-Host "-> cargo build --release"
    Push-Location $app
    try {
        & cargo build --release
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release fallo (exit code $LASTEXITCODE)"
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "No existe $exe. Compilalo (corre el script sin -SkipBuild) antes de empaquetar."
}

# --- Stage limpio (idempotencia) ----------------------------------------------
Write-Host ""
if (Test-Path -LiteralPath $stage) {
    Write-Host "-> borro stage previo: $stage"
    Remove-Item -LiteralPath $stage -Recurse -Force
}
if (Test-Path -LiteralPath $zip) {
    Write-Host "-> borro zip previo: $zip"
    Remove-Item -LiteralPath $zip -Force
}

New-Item -ItemType Directory -Force -Path $stage | Out-Null
Write-Host "-> stage: $stage"

foreach ($item in $plan) {
    $exists = Test-ItemKind -Path $item.Source -Kind $item.Kind
    if (-not $exists) {
        if ($item.Required) { throw "Falta el item obligatorio del paquete: $($item.Source)" }
        Write-Host "   (omito $($item.Name): no existe)"
        continue
    }
    if ($item.Kind -eq "dir") {
        Copy-Item -LiteralPath $item.Source -Destination (Join-Path $stage $item.Name) -Recurse
    } else {
        Copy-Item -LiteralPath $item.Source -Destination (Join-Path $stage $item.Name)
    }
    Write-Host "   + $($item.Name)"
}

# --- SHA256SUMS del stage -----------------------------------------------------
$stagedExe = Join-Path $stage "wow-cursors.exe"
$exeHash = (Get-FileHash -LiteralPath $stagedExe -Algorithm SHA256).Hash
$exeSumLine = "$exeHash  wow-cursors.exe"
$stageSums = Join-Path $stage "SHA256SUMS.txt"
[System.IO.File]::WriteAllText($stageSums, $exeSumLine + "`r`n", [System.Text.Encoding]::ASCII)
Write-Host "-> SHA256 exe: $exeHash"
Write-Host "   SHA256SUMS.txt dentro del stage"

# Timestamps fijos: con los mismos inputs el zip sale byte a byte identico
# (Compress-Archive guarda el mtime de cada archivo en el zip).
$fixedStamp = Get-Date -Year 2000 -Month 1 -Day 1 -Hour 0 -Minute 0 -Second 0
Get-ChildItem -LiteralPath $stage -Recurse -File -Force | ForEach-Object { $_.LastWriteTime = $fixedStamp }
Get-ChildItem -LiteralPath $stage -Recurse -Directory -Force |
    Sort-Object -Property @{ Expression = { $_.FullName.Length } } -Descending |
    ForEach-Object { $_.LastWriteTime = $fixedStamp }

# --- Zip + hash ---------------------------------------------------------------
Write-Host "-> comprimiendo..."
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal -Force
if (-not (Test-Path -LiteralPath $zip -PathType Leaf)) {
    throw "Compress-Archive no genero el zip: $zip"
}

Remove-Item -LiteralPath $stage -Recurse -Force
Write-Host "-> stage borrado"

$zipItem = Get-Item -LiteralPath $zip
$zipHash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
$zipSumLine = "$zipHash  $($zipItem.Name)"
[System.IO.File]::WriteAllText($zipSums, $zipSumLine + "`r`n", [System.Text.Encoding]::ASCII)
Write-Host "-> SHA256 zip: $zipHash"
Write-Host "   checksum escrito en: $zipSums"

# --- Verificacion final -------------------------------------------------------
if (-not (Test-Path -LiteralPath $zip -PathType Leaf)) {
    throw "Verificacion fallo: no existe el zip $zip"
}
if ($zipItem.Length -le 1MB) {
    throw ("Verificacion fallo: el zip pesa {0:N0} bytes (se esperaba mas de 1 MB)" -f $zipItem.Length)
}

Write-Host ""
Write-Host "OK: paquete generado"
Write-Host "  zip:    $($zipItem.FullName)"
Write-Host ("  tamano: {0:N2} MB" -f ($zipItem.Length / 1MB))
Write-Host "  sha256: $zipHash"
