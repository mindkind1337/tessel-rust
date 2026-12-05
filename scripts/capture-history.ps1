param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$OutputDirectory,
    [ValidateSet('gpui', 'compat', 'both')][string]$Renderer = 'both',
    [switch]$Hover
)
$ErrorActionPreference = 'Stop'
$binaryPath = (Resolve-Path -LiteralPath $Executable).Path
$captureRoot = [IO.Path]::GetFullPath($OutputDirectory)
$runDirectory = Join-Path $captureRoot ([Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $runDirectory -Force
$oldGpui = $env:TESSEL_GPUI_SCREENSHOT
$oldCompat = $env:TESSEL_SETTLED_SCREENSHOT
try {
    $renderers = if ($Renderer -eq 'both') { @('gpui', 'compat') } else { @($Renderer) }
    foreach ($renderer in $renderers) {
        $png = Join-Path $runDirectory "$renderer.png"
        $env:TESSEL_GPUI_SCREENSHOT = if ($renderer -eq 'gpui') { $png } else { $null }
        $env:TESSEL_SETTLED_SCREENSHOT = if ($renderer -eq 'compat') { $png } else { $null }
        $data = Join-Path $runDirectory "$renderer-data"
        $arguments = @('--renderer', $renderer, '--history-fixture', '--data-dir', ('"' + $data + '"'))
        if ($Hover) { $arguments += '--history-hover-fixture' }
        $process = Start-Process -FilePath $binaryPath -ArgumentList $arguments -WorkingDirectory $runDirectory -WindowStyle Hidden -PassThru -RedirectStandardError (Join-Path $runDirectory "$renderer-stderr.txt") -RedirectStandardOutput (Join-Path $runDirectory "$renderer-stdout.txt")
        if (-not $process.WaitForExit(30000)) {
            $process.Kill()
            throw "Isolated $renderer history capture timed out."
        }
        if ($process.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $png)) {
            throw "History capture failed. Inspect $runDirectory"
        }
        if ($Hover -and -not (Test-Path -LiteralPath ([IO.Path]::ChangeExtension($png, 'json')))) {
            throw "Hover geometry report missing. Inspect $runDirectory"
        }
        Write-Output $png
    }
} finally {
    $env:TESSEL_GPUI_SCREENSHOT = $oldGpui
    $env:TESSEL_SETTLED_SCREENSHOT = $oldCompat
}
