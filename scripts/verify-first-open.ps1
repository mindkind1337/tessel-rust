param(
    [Parameter(Mandatory)][string]$Binary,
    [ValidateSet('compat', 'gpui')][string]$Renderer = 'compat'
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Binary).Path
$run = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ("tessel-first-open-" + [guid]::NewGuid()))
$profileDir = Join-Path $run.FullName 'profile'
$captureVariable = if ($Renderer -eq 'gpui') { 'TESSEL_GPUI_SCREENSHOT' } else { 'TESSEL_SETTLED_SCREENSHOT' }
$previousCapture = [Environment]::GetEnvironmentVariable($captureVariable)
try {
    foreach ($stage in 'fresh', 'restored', 'saved-empty') {
        $png = Join-Path $run.FullName "$stage.png"
        [Environment]::SetEnvironmentVariable($captureVariable, $png)
        $child = Start-Process $exe -WindowStyle Hidden -PassThru -WorkingDirectory $run.FullName -ArgumentList @('--renderer', $Renderer, '--data-dir', ('"' + $profileDir + '"'))
        if (!$child.WaitForExit(30000)) {
            $child.Kill()
            throw "Capture timed out at $stage. Build the binary with --features visual-test."
        }
        if ($child.ExitCode -ne 0 -or !(Test-Path -LiteralPath $png)) {
            throw "Capture failed at $stage"
        }
        $path = Join-Path $profileDir 'workspace.json'
        $state = Get-Content -Raw -LiteralPath $path | ConvertFrom-Json
        if ($stage -eq 'saved-empty') {
            if ($state.sessions.Count -ne 0) { throw 'An intentionally empty workspace was repopulated' }
            continue
        }
        if ($state.sessions.Count -ne 6 -or @($state.sessions | Where-Object { $_.launch -ne 'Shell' -or $null -ne $_.project }).Count) {
            throw "Expected six local folderless shells at $stage"
        }
        $root = $state.terminal_layouts.global.tree
        if ($root.dir -ne 'col' -or $root.children.Count -ne 2) { throw "Expected two rows at $stage" }
        foreach ($row in $root.children) {
            if ($row.dir -ne 'row' -or $row.children.Count -ne 3) { throw "Expected three columns at $stage" }
        }
        $gridIds = foreach ($row in $root.children) {
            foreach ($leaf in $row.children) { $leaf.id }
            foreach ($width in $row.sizes) {
                if ([math]::Abs($width - (100 / 3)) -gt 0.001) { throw "Unequal columns at $stage" }
            }
        }
        if (($root.sizes -join ',') -ne '50,50' -or ($gridIds -join ',') -ne ($state.sessions.id -join ',') -or
            $state.terminal_layouts.global.focused -ne $gridIds[0]) {
            throw "Unexpected row sizes, pane order or initial focus at $stage"
        }
        $ids = $state.sessions.id -join ','
        $tree = $state.terminal_layouts.global.tree | ConvertTo-Json -Depth 30 -Compress
        if ($stage -eq 'fresh') {
            $originalIds = $ids
            $originalTree = $tree
        } else {
            if ($ids -ne $originalIds -or $tree -ne $originalTree) { throw 'Layout changed on restart' }
            $state.sessions = @()
            $state.terminal_layouts = @{}
            $state | ConvertTo-Json -Depth 60 | Set-Content -LiteralPath $path -Encoding utf8NoBOM
        }
    }
    Write-Output "Fresh grid, restored identities and saved empty workspace verified. Captures: $($run.FullName)"
} finally {
    [Environment]::SetEnvironmentVariable($captureVariable, $previousCapture)
}
