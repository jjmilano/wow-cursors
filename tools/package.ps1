<#
.SYNOPSIS
  Empaqueta la app wow-cursors para distribuir (Windows x64).

.DESCRIPTION
  Compila app/ en modo release (salvo -SkipBuild), arma un stage reproducible en
  dist/wow-cursors-<ver>-win64/ con el exe, README.md, LICENSE, THIRD-PARTY-NOTICES.md,
  docs/ (sin docs/ui) y licenses/ (las OFL de las fuentes embebidas), genera
  SHA256SUMS.txt, comprime el stage a zip, lo borra y verifica el resultado: que el
  zip tenga todo lo obligatorio, que no se cuele nada de desarrollo ni de mockups y
  que el SHA256SUMS.txt de adentro coincida con el hash del exe del zip.

  La version sale de app/Cargo.toml; -Version la pisa (util para empaquetar un
  build concreto sin editar el manifest). -OutDir cambia el destino (por default
  dist/ en la raiz del repo) y sirve para probar el empaquetado sin pisar un
  release ya publicado.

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
    [switch]$DryRun,
    [string]$Version,
    [string]$OutDir
)

$ErrorActionPreference = "Stop"

# --- Rutas derivadas del script, nunca del cwd -------------------------------
$scriptDir = $PSScriptRoot
if ([string]::IsNullOrEmpty($scriptDir)) { throw "No pude resolver \$PSScriptRoot" }
$repo   = Split-Path -Parent $scriptDir
$app    = Join-Path $repo "app"
$cargo  = Join-Path $app "Cargo.toml"
$exe    = Join-Path $app "target\release\wow-cursors.exe"

# Destino del paquete: dist/ del repo por default; -OutDir permite empaquetar a
# otra carpeta (por ejemplo para probar sin tocar un release ya publicado).
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $dist = Join-Path $repo "dist"
} elseif ([System.IO.Path]::IsPathRooted($OutDir)) {
    $dist = $OutDir
} else {
    $dist = Join-Path $repo $OutDir
}
$dist = [System.IO.Path]::GetFullPath($dist)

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
if ([string]::IsNullOrWhiteSpace($Version)) {
    $version = Get-AppVersion -ManifestPath $cargo
    $versionSource = "app/Cargo.toml"
} else {
    $version = $Version.Trim()
    $versionSource = "-Version"
    $manifestVersion = Get-AppVersion -ManifestPath $cargo
    if ($manifestVersion -ne $version) {
        Write-Warning "La version pedida ($version) no coincide con app/Cargo.toml ($manifestVersion); empaqueto $version."
    }
}
$stageName = "wow-cursors-$version-win64"
$stage     = Join-Path $dist $stageName
$zip       = Join-Path $dist "$stageName.zip"
$zipSums   = Join-Path $dist "SHA256SUMS.txt"

function Test-ItemKind {
    param([string]$Path, [string]$Kind)
    if ($Kind -eq "dir") { return (Test-Path -LiteralPath $Path -PathType Container) }
    return (Test-Path -LiteralPath $Path -PathType Leaf)
}

# Contenido del paquete. Ahora todo es obligatorio: si falta una pieza el release
# no sale (antes README/LICENSE/docs eran opcionales y el zip podia quedar cojo).
$plan = @()
$plan += [pscustomobject]@{ Name = "wow-cursors.exe";      Source = $exe;                                              Kind = "file"; Required = $true }
$plan += [pscustomobject]@{ Name = "README.md";            Source = (Join-Path $repo "README.md");                      Kind = "file"; Required = $true }
$plan += [pscustomobject]@{ Name = "LICENSE";              Source = (Join-Path $repo "LICENSE");                        Kind = "file"; Required = $true }
$plan += [pscustomobject]@{ Name = "THIRD-PARTY-NOTICES.md"; Source = (Join-Path $repo "THIRD-PARTY-NOTICES.md");       Kind = "file"; Required = $true }
$plan += [pscustomobject]@{ Name = "docs";                 Source = (Join-Path $repo "docs");                           Kind = "dir";  Required = $true }

# Licencias de las fuentes embebidas: Cinzel y Lato son OFL-1.1 y la licencia
# obliga a distribuir su texto junto al binario (P0-2 del audit be-quality).
# Viajan en licenses/ dentro del zip, ademas de estar citadas en
# THIRD-PARTY-NOTICES.md.
$fontLicenses = @()
$fontsDir = Join-Path $app "assets\fonts"
foreach ($name in @("OFL-Cinzel.txt", "OFL-Lato.txt")) {
    $fontLicenses += [pscustomobject]@{ Name = $name; Source = (Join-Path $fontsDir $name) }
}

Write-Host "== wow-cursors: empaquetado =="
Write-Host "  repo:    $repo"
Write-Host "  version: $version (de $versionSource)"
Write-Host "  stage:   $stage"
Write-Host "  zip:     $zip"
if ($SkipBuild) { Write-Host "  build:   omitido (-SkipBuild)" } else { Write-Host "  build:   cargo build --release --locked" }

if ($DryRun) {
    Write-Host ""
    Write-Host "[DRY-RUN] No se crea, compila ni modifica ningun archivo."
    Write-Host "Plan:"
    if ($SkipBuild) {
        Write-Host "  1. build: omitido (-SkipBuild)"
    } else {
        Write-Host "  1. compilar: cargo build --release --locked (en $app)"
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
    Write-Host "       (de docs/ se excluye docs/ui)"
    Write-Host "       ademas, en licenses/:"
    foreach ($lic in $fontLicenses) {
        if (Test-Path -LiteralPath $lic.Source -PathType Leaf) {
            $state = "existe"
        } else {
            $state = "FALTA (obligatorio)"
        }
        Write-Host ("       - licenses/{0} <- {1}  [{2}]" -f $lic.Name, $lic.Source, $state)
    }
    Write-Host "  5. escribir $stage\SHA256SUMS.txt (hash SHA256 de wow-cursors.exe)"
    Write-Host "  6. comprimir stage -> $zip"
    Write-Host "  7. borrar el stage"
    Write-Host "  8. escribir $zipSums (hash SHA256 del zip)"
    Write-Host "  9. verificar el zip: entradas obligatorias, nada de desarrollo, tamano y SHA256SUMS interno"
    Write-Host "[DRY-RUN] OK: no se modifico nada."
    exit 0
}

# --- Build --------------------------------------------------------------------
if (-not $SkipBuild) {
    Write-Host ""
    Write-Host "-> cargo build --release --locked"
    Push-Location $app
    try {
        & cargo build --release --locked
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release --locked fallo (exit code $LASTEXITCODE)"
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

if (-not (Test-Path -LiteralPath $dist -PathType Container)) {
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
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

    # docs/ui son mockups y research del rediseño: no van al paquete.
    if ($item.Kind -eq "dir" -and $item.Name -eq "docs") {
        $docsUi = Join-Path (Join-Path $stage $item.Name) "ui"
        if (Test-Path -LiteralPath $docsUi -PathType Container) {
            Remove-Item -LiteralPath $docsUi -Recurse -Force
            Write-Host "   (excluido docs/ui del paquete)"
        }
    }
}

# --- Licencias de fuentes (OFL) -----------------------------------------------
# Van en licenses/ para cumplir con la OFL: el texto de la licencia tiene que
# viajar con la distribucion del binario que embebe las fuentes.
$licensesStage = Join-Path $stage "licenses"
New-Item -ItemType Directory -Force -Path $licensesStage | Out-Null
foreach ($lic in $fontLicenses) {
    if (-not (Test-Path -LiteralPath $lic.Source -PathType Leaf)) {
        throw "Falta la licencia obligatoria de fuente: $($lic.Source)"
    }
    Copy-Item -LiteralPath $lic.Source -Destination (Join-Path $licensesStage $lic.Name)
    Write-Host "   + licenses/$($lic.Name)"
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
# Se valida el zip entero, no solo que exista: contenido obligatorio, ausencia de
# archivos de desarrollo y coherencia del SHA256SUMS.txt interno (es lo que el
# usuario usa para verificar la descarga).
if (-not (Test-Path -LiteralPath $zip -PathType Leaf)) {
    throw "Verificacion fallo: no existe el zip $zip"
}
if ($zipItem.Length -le 1MB) {
    throw ("Verificacion fallo: el zip pesa {0:N0} bytes (se esperaba mas de 1 MB)" -f $zipItem.Length)
}

# System.IO.Compression viene cargado en PS 7; en Windows PowerShell 5.1 hay que
# cargar el assembly a mano. Las entradas se guardan con '/' como separador.
if (-not ("System.IO.Compression.ZipFile" -as [type])) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
}

$checkDir = Join-Path ([System.IO.Path]::GetTempPath()) ("wow-cursors-verify-" + [guid]::NewGuid().ToString("N"))
try {
    $archive = [System.IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $entries = @($archive.Entries | ForEach-Object { $_.FullName -replace '\\', '/' })
    } finally {
        $archive.Dispose()
    }

    $requiredEntries = @(
        "wow-cursors.exe",
        "README.md",
        "LICENSE",
        "THIRD-PARTY-NOTICES.md",
        "SHA256SUMS.txt",
        "docs/ROLES.md",
        "licenses/OFL-Cinzel.txt",
        "licenses/OFL-Lato.txt"
    )
    $missing = @($requiredEntries | Where-Object { $entries -notcontains $_ })
    if ($missing.Count -gt 0) {
        throw ("Verificacion fallo: faltan en el zip: " + ($missing -join ", "))
    }

    # Nada de fuentes de la app, tooling ni mockups del rediseño: el zip es para
    # usuarios finales.
    $forbidden = @($entries | Where-Object {
        $_ -match '^(preview/|app/|tools/|docs/ui/)' -or $_ -like "*.pdb"
    })
    if ($forbidden.Count -gt 0) {
        throw ("Verificacion fallo: el zip no debe incluir: " + ($forbidden -join ", "))
    }

    # SHA256SUMS.txt de adentro tiene que apuntar al exe del zip con su hash real.
    [System.IO.Compression.ZipFile]::ExtractToDirectory($zip, $checkDir)
    $innerSum = (Get-Content -LiteralPath (Join-Path $checkDir "SHA256SUMS.txt") -Raw).Trim()
    if ($innerSum -notmatch '^([0-9A-Fa-f]{64})\s{2}wow-cursors\.exe$') {
        throw "Verificacion fallo: SHA256SUMS.txt del zip tiene formato inesperado: '$innerSum'"
    }
    $innerExeHash = (Get-FileHash -LiteralPath (Join-Path $checkDir "wow-cursors.exe") -Algorithm SHA256).Hash
    if ($matches[1].ToUpperInvariant() -ne $innerExeHash) {
        throw ("Verificacion fallo: SHA256SUMS.txt no coincide con el exe del zip ({0} vs {1})" -f $matches[1], $innerExeHash)
    }
    Write-Host "-> verificacion del zip OK: $($entries.Count) entradas, SHA256SUMS.txt coincide con el exe"
} finally {
    if (Test-Path -LiteralPath $checkDir) { Remove-Item -LiteralPath $checkDir -Recurse -Force }
}

Write-Host ""
Write-Host "OK: paquete generado"
Write-Host "  zip:    $($zipItem.FullName)"
Write-Host ("  tamano: {0:N2} MB" -f ($zipItem.Length / 1MB))
Write-Host "  sha256: $zipHash"
Write-Host "  sums:   $zipSums"
