#!/usr/bin/env pwsh
<#
.SYNOPSIS
  Captura el set completo de la UI (1280x800, 960x640, 860x540) y escribe un
  manifest.json con tamaño, dimensiones en px, bytes y sha256 de cada PNG.

.DESCRIPTION
  Envuelve tools/shot.ps1: hace una captura unica por tamaño (asi, si algo falla,
  se sabe exactamente cual fallo) y deja los PNG con nombres consistentes
  <Prefix>-<ancho>.png, igual que "shot.ps1 -All". Despues escribe
  <Prefix>-manifest.json para verificar que las capturas son las esperadas.

  Requiere lo mismo que shot.ps1: PowerShell 7, la app compilada (o -Rebuild).
  Invariantes de captura: offscreen, sin foco, sin CopyFromScreen.

.EXAMPLE
  pwsh tools/capture_set.ps1 preview/ui/after
  # -> preview/ui/after-1280.png, after-960.png, after-860.png, after-manifest.json

.EXAMPLE
  pwsh tools/capture_set.ps1 -Prefix preview/ui/tools-check -Rebuild

.NOTES
  Codigos de salida: 0 = ok; 1 = error (captura, build o manifest).
#>
[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [string]$Prefix = 'preview/ui/capture',

    [switch]$Rebuild,

    [string[]]$Sizes = @('1280x800', '960x640', '860x540'),

    [ValidateRange(1, 20)]
    [int]$Retries = 5,

    [ValidateRange(10, 600)]
    [int]$TimeoutSeconds = 120
)

$ErrorActionPreference = 'Stop'
$NL = [Environment]::NewLine
$Root = Split-Path -Parent $PSScriptRoot
$ShotScript = Join-Path $PSScriptRoot 'shot.ps1'
$DefaultExe = Join-Path $Root 'app\target\debug\wow-cursors.exe'

function Resolve-FromRoot([string]$Path) {
    if ([IO.Path]::IsPathRooted($Path)) { return [IO.Path]::GetFullPath($Path) }
    return [IO.Path]::GetFullPath([IO.Path]::Combine($Root, $Path))
}

function Get-RelPath([string]$Path) {
    $full = [IO.Path]::GetFullPath($Path)
    $sep = [IO.Path]::DirectorySeparatorChar
    if ($full.StartsWith($Root + $sep, [StringComparison]::OrdinalIgnoreCase)) {
        return ($full.Substring($Root.Length + 1) -replace '\\', '/')
    }
    return $full
}

function Get-PngInfo([string]$Path) {
    $fi = Get-Item -LiteralPath $Path
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $buf = New-Object byte[] 26
        $read = $stream.Read($buf, 0, 26)
        if ($read -lt 26 -or $buf[0] -ne 0x89 -or $buf[1] -ne 0x50 -or $buf[2] -ne 0x4E -or $buf[3] -ne 0x47) {
            throw "no es un PNG válido: $Path"
        }
        $w = ([int]$buf[16] -shl 24) -bor ([int]$buf[17] -shl 16) -bor ([int]$buf[18] -shl 8) -bor [int]$buf[19]
        $h = ([int]$buf[20] -shl 24) -bor ([int]$buf[21] -shl 16) -bor ([int]$buf[22] -shl 8) -bor [int]$buf[23]
        return [pscustomobject]@{ Width = $w; Height = $h; Bytes = $fi.Length; Path = $fi.FullName }
    }
    finally {
        $stream.Dispose()
    }
}

try {
    if (-not (Test-Path -LiteralPath $ShotScript)) {
        throw "no encontré tools/shot.ps1 en $PSScriptRoot"
    }
    if ($Prefix -match '\.png$') {
        throw "el prefijo no debe terminar en .png (ej. preview/ui/after): $Prefix"
    }
    if ($Sizes.Count -eq 0) {
        throw "-Sizes no puede estar vacío"
    }

    $entries = [System.Collections.Generic.List[object]]::new()
    $first = $true
    foreach ($size in $Sizes) {
        if ($size -notmatch '^\s*(\d{2,4})\s*[xX]\s*(\d{2,4})\s*$') {
            throw "tamaño inválido: '$size' (usá WxH, ej. 1280x800)"
        }
        $label = [int]$Matches[1]
        $outRel = "$Prefix-$label.png"
        $outAbs = Resolve-FromRoot $outRel
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $outAbs) | Out-Null

        $shotArgs = @{
            Size           = $size
            Out            = $outRel
            Retries        = $Retries
            TimeoutSeconds = $TimeoutSeconds
        }
        # Compilar una sola vez: -Rebuild solo en la primera captura.
        if ($Rebuild -and $first) { $shotArgs['Rebuild'] = $true }
        $first = $false

        Write-Host "== captura $size -> $outRel"
        & $ShotScript @shotArgs
        if ($LASTEXITCODE -ne 0) {
            throw "shot.ps1 falló para $size (exit $LASTEXITCODE)"
        }

        $png = Get-PngInfo $outAbs
        $hash = (Get-FileHash -LiteralPath $outAbs -Algorithm SHA256).Hash.ToLowerInvariant()
        $entries.Add([ordered]@{
                file   = (Get-RelPath $outAbs)
                size   = ($size -replace '\s', '')
                width  = $png.Width
                height = $png.Height
                bytes  = $png.Bytes
                sha256 = $hash
            })
    }

    $manifest = [ordered]@{
        schema       = 1
        tool         = 'tools/capture_set.ps1'
        generated_at = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
        prefix       = $Prefix
        exe          = (Get-RelPath $DefaultExe)
        captures     = $entries
    }
    $manifestRel = "$Prefix-manifest.json"
    $manifestAbs = Resolve-FromRoot $manifestRel
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $manifestAbs) | Out-Null
    Set-Content -LiteralPath $manifestAbs -Value (ConvertTo-Json -InputObject $manifest -Depth 6) -Encoding utf8

    Write-Host ""
    Write-Host "== manifest: $(Get-RelPath $manifestAbs)"
    foreach ($entry in $entries) {
        Write-Host ("   {0,-10} {1,5}x{2,-5} {3,10:N0} bytes  sha256={4}  {5}" -f $entry.size, $entry.width, $entry.height, $entry.bytes, $entry.sha256, $entry.file)
    }
    Write-Host ("ok: {0} captura(s) + manifest en {1}" -f $entries.Count, $Root)
    exit 0
}
catch {
    Write-Host ("ERROR: {0}" -f $_.Exception.Message) -ForegroundColor Red
    exit 1
}
