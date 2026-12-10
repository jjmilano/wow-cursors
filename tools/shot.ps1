#!/usr/bin/env pwsh
<#
.SYNOPSIS
  Captura la UI de WoW Cursors SIN abrir ventana visible: offscreen, sin robar
  foco ni mouse. Pensado para QA visual pixel-perfect de la v1.4.0.

.DESCRIPTION
  Invoca el modo QA de la app (--screenshot <png> [--size WxH]): la ventana se
  crea fuera de pantalla, oculta, sin activarse; egui renderiza, pide el PNG al
  backend y la app cierra. NO usa CopyFromScreen ni SetForegroundWindow.

  Modos:
    * Captura unica (por defecto): uno de 1280x800, 960x640 o 860x540 (cualquier
      WxH entre 860x540 y 4096x4096, el mismo rango que valida el binario).
      Tamaño por posicional o -Size; salida por posicional o -Out.
    * Set completo (-All): <Prefix>-1280.png, <Prefix>-960.png, <Prefix>-860.png.

  Compila la app con "cargo build" solo si falta el exe (o si se pasa -Rebuild).
  Si el exe esta bloqueado (otra captura / un cargo build en curso: "Access is
  denied", os error 5/32) o la captura falla, reintenta hasta -Retries veces.
  Sale con codigo 0 solo si todos los PNG existen y son validos.

.PARAMETER Size
  Tamaño logico WxH. Default: 1280x800. Estandar: 1280x800 / 960x640 / 860x540.

.PARAMETER Out
  Ruta del PNG de salida (relativa a la raiz del repo, o absoluta).
  Si termina en "/" o "\" se usa <dir>/<Size>.png. Default: preview/ui/shot.png.

.PARAMETER All
  Captura el set completo de tres tamaños.

.PARAMETER Prefix
  Prefijo de salida con -All (posicional en ese modo).
  Default: preview/ui/after. Ej.: -All preview/ui/tools-check.

.PARAMETER Rebuild
  Fuerza "cargo build" aunque app/target/debug/wow-cursors.exe ya exista.

.PARAMETER ExePath
  Binario alternativo (QA/diagnostico). Default: app/target/debug/wow-cursors.exe.
  No se combina con -Rebuild.

.PARAMETER Retries
  Intentos maximos por captura (default 5, incluye el primero). Espera 2 s entre
  intentos.

.PARAMETER TimeoutSeconds
  Timeout por captura (default 120 s). Si vence, mata el proceso y reintenta.

.EXAMPLE
  pwsh tools/shot.ps1 1280x800 preview/ui/tools-single.png

.EXAMPLE
  pwsh tools/shot.ps1 -Size 960x640 -Out preview/ui/after-960.png

.EXAMPLE
  pwsh tools/shot.ps1 -All preview/ui/tools-check
  # -> preview/ui/tools-check-1280.png (1600x1000), -960.png (1200x800), -860.png (1075x675)

.EXAMPLE
  pwsh tools/shot.ps1 -All -Prefix preview/ui/after -Rebuild

.NOTES
  Codigos de salida: 0 = ok, 1 = error (validacion, build o captura).
  Requisitos: PowerShell 7+, cargo en %USERPROFILE%\.cargo\bin (solo si hace falta
  compilar). La app escribe el PNG a 125 % de DPI: 1280x800 -> 1600x1000 px.
#>
[CmdletBinding(DefaultParameterSetName = 'Single')]
param(
    [Parameter(Position = 0, ParameterSetName = 'Single')]
    [string]$Size = '1280x800',

    [Parameter(Position = 1, ParameterSetName = 'Single')]
    [string]$Out = 'preview/ui/shot.png',

    [Parameter(ParameterSetName = 'All')]
    [switch]$All,

    [Parameter(Position = 0, ParameterSetName = 'All')]
    [string]$Prefix = 'preview/ui/after',

    [switch]$Rebuild,

    [string]$ExePath,

    [ValidateRange(1, 20)]
    [int]$Retries = 5,

    [ValidateRange(10, 600)]
    [int]$TimeoutSeconds = 120
)

$ErrorActionPreference = 'Stop'
$NL = [Environment]::NewLine

# --- rutas y constantes ------------------------------------------------------
$Root = Split-Path -Parent $PSScriptRoot
$AppDir = Join-Path $Root 'app'
$DefaultExe = Join-Path $AppDir 'target\debug\wow-cursors.exe'
$DelaySeconds = 2
$StandardSizes = @{ '1280x800' = $true; '960x640' = $true; '860x540' = $true }
# Mismo rango que app/src/shot.rs (MIN_W/MIN_H/MAX_LADO): el binario rechaza un
# --size fuera de ahí, así que se valida antes para dar el error claro acá.
$MinW = 860
$MinH = 540
$MaxSide = 4096
# Set de -All como objetos (NO como arrays anidados: el pipeline de PowerShell
# aplana los arrays de un "if" y era el bug del modo captura unica).
$AllSet = @(
    [pscustomobject]@{ Size = '1280x800'; Suffix = '-1280' }
    [pscustomobject]@{ Size = '960x640';  Suffix = '-960'  }
    [pscustomobject]@{ Size = '860x540';  Suffix = '-860'  }
)

# --- helpers -----------------------------------------------------------------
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

function Assert-Size([string]$Raw) {
    if ($Raw -notmatch '^\s*(\d{2,4})\s*[xX]\s*(\d{2,4})\s*$') {
        throw "tamaño inválido: '$Raw' (usá WxH, ej. 1280x800)"
    }
    $w = [int]$Matches[1]
    $h = [int]$Matches[2]
    if ($w -lt $MinW -or $h -lt $MinH -or $w -gt $MaxSide -or $h -gt $MaxSide) {
        throw "tamaño fuera de rango: $($w)x$($h) (mínimo $($MinW)x$($MinH), máximo $($MaxSide)x$($MaxSide))"
    }
    $norm = "$($w)x$($h)"
    if (-not $StandardSizes.ContainsKey($norm)) {
        Write-Warning "tamaño no estándar: $norm (los de QA son 1280x800, 960x640, 860x540)"
    }
    return $norm
}

function Get-CargoPath {
    $candidates = @(
        (Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'),
        'cargo'
    )
    foreach ($c in $candidates) {
        if ($c -eq 'cargo') {
            $cmd = Get-Command cargo -ErrorAction SilentlyContinue
            if ($cmd) { return $cmd.Source }
        }
        elseif (Test-Path -LiteralPath $c) {
            return $c
        }
    }
    return $null
}

function Invoke-CargoBuild {
    $cargo = Get-CargoPath
    if (-not $cargo) {
        throw "no encontré cargo (esperaba $env:USERPROFILE\.cargo\bin\cargo.exe o 'cargo' en PATH)"
    }
    Write-Host "[build] cargo build en app/ ..."
    Push-Location $AppDir
    try {
        $output = & $cargo build 2>&1
        $code = $LASTEXITCODE
    }
    finally {
        Pop-Location
    }
    $text = (@($output) | ForEach-Object { "$_" }) -join $NL
    if ($code -ne 0) {
        $tail = ((@($text -split '\r?\n')) | Select-Object -Last 12) -join $NL
        throw "cargo build falló (exit $code):$NL$tail"
    }
    if (-not (Test-Path -LiteralPath $DefaultExe)) {
        throw "cargo build terminó ok pero no existe: $DefaultExe"
    }
    Write-Host "[build] ok: $(Get-RelPath $DefaultExe)"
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
        # IHDR: ancho y alto en big-endian a partir del byte 16.
        $w = ([int]$buf[16] -shl 24) -bor ([int]$buf[17] -shl 16) -bor ([int]$buf[18] -shl 8) -bor [int]$buf[19]
        $h = ([int]$buf[20] -shl 24) -bor ([int]$buf[21] -shl 16) -bor ([int]$buf[22] -shl 8) -bor [int]$buf[23]
        if ($w -le 0 -or $h -le 0) { throw "PNG con dimensiones inválidas: $Path" }
        return [pscustomobject]@{ Width = $w; Height = $h; Bytes = $fi.Length; Path = $fi.FullName }
    }
    finally {
        $stream.Dispose()
    }
}

function Invoke-CaptureOnce([string]$ShotSize, [string]$Path) {
    $dir = Split-Path -Parent $Path
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    # Borrar el PNG previo: si la captura falla no queremos leer un archivo viejo.
    if (Test-Path -LiteralPath $Path) { Remove-Item -LiteralPath $Path -Force }
    $tmpBase = [IO.Path]::Combine([IO.Path]::GetTempPath(), "wow-cursors-shot-$([guid]::NewGuid().ToString('N'))")
    $stdoutFile = "$tmpBase.out"
    $stderrFile = "$tmpBase.err"
    try {
        $startArgs = @{
            FilePath               = $Exe
            PassThru               = $true
            WindowStyle            = 'Hidden'
            ArgumentList           = ('--screenshot "{0}" --size {1}' -f $Path, $ShotSize)
            RedirectStandardOutput = $stdoutFile
            RedirectStandardError  = $stderrFile
        }
        $proc = Start-Process @startArgs
        if (-not $proc.WaitForExit($TimeoutSeconds * 1000)) {
            try { $proc.Kill($true) } catch { }
            throw "timeout: la captura $ShotSize no terminó en $TimeoutSeconds s"
        }
        $proc.WaitForExit()
        $proc.Refresh()
        $stdout = if (Test-Path -LiteralPath $stdoutFile) { (Get-Content -LiteralPath $stdoutFile -Raw -ErrorAction SilentlyContinue) } else { '' }
        $stderr = if (Test-Path -LiteralPath $stderrFile) { (Get-Content -LiteralPath $stderrFile -Raw -ErrorAction SilentlyContinue) } else { '' }
        $exitCode = $proc.ExitCode
        $log = ((("$stdout$NL$stderr").Trim()) -split '\r?\n' | Where-Object { $_ -ne '' })
        if ($exitCode -ne 0) {
            $detail = (@($log) | Select-Object -Last 6) -join ' | '
            throw "la app salió con código $exitCode (args: --screenshot '$Path' --size $ShotSize): $detail"
        }
        if (-not (Test-Path -LiteralPath $Path)) {
            $detail = (@($log) | Select-Object -Last 6) -join ' | '
            throw "no se generó el PNG: $Path (salida: $detail)"
        }
        $png = Get-PngInfo $Path
        if ($png.Bytes -lt 100) {
            throw "PNG sospechosamente chico ($($png.Bytes) bytes): $Path"
        }
        return [pscustomobject]@{ Png = $png; Log = (@($log) -join ' | ') }
    }
    finally {
        Remove-Item -LiteralPath $stdoutFile, $stderrFile -Force -ErrorAction SilentlyContinue
    }
}

function Invoke-Capture([string]$ShotSize, [string]$Path) {
    $lastError = ''
    for ($attempt = 1; $attempt -le $Retries; $attempt++) {
        try {
            return Invoke-CaptureOnce $ShotSize $Path
        }
        catch {
            $lastError = $_.Exception.Message
            $firstLine = (@($lastError -split '\r?\n') | Select-Object -First 1)
            if ($attempt -lt $Retries) {
                Write-Warning ("captura {0} falló (intento {1}/{2}): {3} — reintento en {4} s" -f $ShotSize, $attempt, $Retries, $firstLine, $DelaySeconds)
                Start-Sleep -Seconds $DelaySeconds
            }
        }
    }
    throw "no se pudo capturar $ShotSize -> $Path tras $Retries intento(s). Último error: $lastError"
}

# --- main --------------------------------------------------------------------
try {
    if ($Rebuild -and $ExePath) {
        throw "no combines -Rebuild con -ExePath"
    }

    $Exe = if ($ExePath) { Resolve-FromRoot $ExePath } else { $DefaultExe }
    if ($ExePath -and -not (Test-Path -LiteralPath $Exe)) {
        throw "no existe el binario indicado en -ExePath: $Exe"
    }

    # 1) Compilar solo si falta el exe o si se pidió -Rebuild. Reintentar si el
    #    exe está bloqueado por otra captura/build (Access denied / os error 5/32).
    if ($Rebuild -or -not (Test-Path -LiteralPath $DefaultExe)) {
        $built = $false
        for ($attempt = 1; $attempt -le $Retries; $attempt++) {
            try {
                Invoke-CargoBuild
                $built = $true
                break
            }
            catch {
                $msg = $_.Exception.Message
                if ($attempt -eq $Retries) {
                    throw "no se pudo compilar la app tras $Retries intento(s): $msg"
                }
                Write-Warning ("build falló (intento {0}/{1}): {2} — reintento en {3} s" -f $attempt, $Retries, (@($msg -split '\r?\n') | Select-Object -First 1), $DelaySeconds)
                Start-Sleep -Seconds $DelaySeconds
            }
        }
        if (-not $built) { throw "no se pudo compilar la app" }
    }

    # 2) Resolver los destinos (objetos, no arrays anidados).
    $targets = [System.Collections.Generic.List[object]]::new()
    if ($All) {
        if ($Prefix -match '\.png$') {
            throw "con -All pasá un prefijo sin extensión (ej. preview/ui/after), no un .png: $Prefix"
        }
        foreach ($entry in $AllSet) {
            $rel = "$Prefix$($entry.Suffix).png"
            $targets.Add([pscustomobject]@{
                    Size    = $entry.Size
                    Path    = (Resolve-FromRoot $rel)
                    Display = ($rel -replace '\\', '/')
                })
        }
    }
    else {
        $normalized = Assert-Size $Size
        $outRel = $Out.Trim()
        if ($outRel -match '[\\/]$') { $outRel = "$outRel$normalized.png" }
        if ($outRel -notmatch '\.png$') {
            throw "la salida debe ser un archivo .png: '$Out' (ej. preview/ui/after-1280.png)"
        }
        $targets.Add([pscustomobject]@{
                Size    = $normalized
                Path    = (Resolve-FromRoot $outRel)
                Display = ($outRel -replace '\\', '/')
            })
    }

    # 3) Capturar (con reintentos) y reportar ruta + bytes + dimensiones.
    $done = 0
    foreach ($t in $targets) {
        $res = Invoke-Capture $t.Size $t.Path
        $rel = Get-RelPath $res.Png.Path
        Write-Host ("ok  {0,-9} -> {1}x{2} px  {3,10:N0} bytes  {4}" -f $t.Size, $res.Png.Width, $res.Png.Height, $res.Png.Bytes, $rel)
        $done++
    }
    Write-Host ("ok: {0}/{1} captura(s) en {2} (offscreen, sin foco, sin CopyFromScreen)" -f $done, $targets.Count, $Root)
    exit 0
}
catch {
    Write-Host ("ERROR: {0}" -f $_.Exception.Message) -ForegroundColor Red
    exit 1
}
