[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
function Assert-CleanCheckout {
    $changes = @(git status --porcelain --untracked-files=all)
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read checkout status.' }
    if ($changes.Count) {
        throw ("Package only a clean committed checkout. Changed paths:" + [Environment]::NewLine + ($changes -join [Environment]::NewLine))
    }
}
function Test-PackagedExecutable([string]$Executable, [string]$Check) {
    $process = Start-Process -FilePath $Executable -ArgumentList $Check -WorkingDirectory (Split-Path $Executable) -WindowStyle Hidden -PassThru
    try {
        if (-not $process.WaitForExit(120000)) {
            $process.Kill()
            throw "Packaged executable timed out during $Check."
        }
        if ($process.ExitCode -ne 0) { throw "Packaged executable failed $Check (exit $($process.ExitCode))." }
    } finally { $process.Dispose() }
}
Push-Location $repoRoot
try {
    Assert-CleanCheckout
    $commit = (git rev-parse HEAD).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read commit.' }
    $build = (git rev-list --count HEAD).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read build number.' }
    $executables = @{}
    cargo build --release --locked --bins -j 2 --message-format=json-render-diagnostics | ForEach-Object {
        $record = $_ | ConvertFrom-Json
        if ($record.reason -eq 'compiler-artifact' -and $record.executable) {
            $executables[$record.target.name] = $record.executable
        }
    }
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    Assert-CleanCheckout
    if ((git rev-parse HEAD).Trim() -ne $commit) { throw 'Checkout changed during packaging; no archive was produced.' }
    $exe = $executables['tessel-rust']
    $sshExe = $executables['tessel-ssh']
    if (-not $exe -or -not $sshExe) { throw 'Cargo did not report both Windows executables.' }
    $identity = (& $exe --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $identity.EndsWith("b$build ($($commit.Substring(0,7)))")) { throw 'Compiled build identity does not match the checkout.' }
    # Every package uses a new staging directory; no recursive cleanup or overwrite.
    $packageRoot = Join-Path $repoRoot 'target\packages'
    New-Item -ItemType Directory -Force -Path $packageRoot | Out-Null
    $stage = Join-Path $packageRoot ([guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $stage | Out-Null
    Copy-Item -LiteralPath $exe -Destination $stage
    Copy-Item -LiteralPath $sshExe -Destination $stage
    $sshHash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $stage 'tessel-ssh.exe')).Hash.ToLowerInvariant()
    foreach ($name in @('README.md','MIGRATION.md','LICENSE','THIRD_PARTY_NOTICES.md')) { Copy-Item -LiteralPath (Join-Path $repoRoot $name) -Destination $stage }
    $binaryHash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $stage 'tessel-rust.exe')).Hash.ToLowerInvariant()
    [ordered]@{ commit=$commit; build="b$build"; target='x86_64-pc-windows-msvc'; sha256=$binaryHash; configuration='release'; signed=$false } | ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $stage 'build.json')
    @("$binaryHash  tessel-rust.exe", "$sshHash  tessel-ssh.exe") | Set-Content -Encoding ascii (Join-Path $stage 'SHA256SUMS.txt')
    $archive = Join-Path $packageRoot "tessel-rust-b$build-$($commit.Substring(0,7))-windows-x64.zip"
    if (Test-Path -LiteralPath $archive) { throw 'This package already exists; it was not overwritten.' }
    $candidate = Join-Path $stage 'candidate.zip'
    $files = @(Get-ChildItem -LiteralPath $stage -File | Select-Object -ExpandProperty FullName)
    Compress-Archive -LiteralPath $files -DestinationPath $candidate -CompressionLevel Optimal
    $verify = Join-Path $packageRoot ([guid]::NewGuid().ToString())
    Expand-Archive -LiteralPath $candidate -DestinationPath $verify
    $readback = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $verify 'tessel-rust.exe')).Hash.ToLowerInvariant()
    if ($readback -ne $binaryHash) { throw 'Package readback checksum mismatch.' }
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $verify 'tessel-ssh.exe')).Hash -ne $sshHash) { throw 'SSH companion checksum mismatch.' }
    $installed = Join-Path $verify 'tessel-rust.exe'
    foreach ($check in @('--self-test-pdf', '--self-test-office')) {
        Test-PackagedExecutable $installed $check
    }
    python -B (Join-Path $PSScriptRoot 'test-windows-desktop.py') $installed
    if ($LASTEXITCODE -ne 0) { throw 'Packaged desktop startup acceptance failed.' }
    $archiveHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $candidate).Hash.ToLowerInvariant()
    [IO.File]::Move($candidate, $archive)
    "$archiveHash  $([IO.Path]::GetFileName($archive))" | Set-Content -Encoding ascii "$archive.sha256"
    Write-Output $archive
    Write-Output "SHA256 $archiveHash"
} finally { Pop-Location }
