# Visual acceptance for the 2 December checkpoint

Audit on 30 November 2026. The reference is Vue `36f02bab` and the inspected Rust build is b565 (`3c21800`). The five screens below have **zero verified matched pairs** in this audit. This measures capture coverage only. No application was started during the audit.

| Screen | Native evidence or capture route | Remaining acceptance |
| --- | --- | --- |
| Shell | The Compatibility app supports settled screenshots. Its grid fixture constructs a synthetic pane layout. | Match the empty workspace and populated grid, sidebar widths, focus, status bar and tab geometry. |
| Settings | The Compatibility fixture opens Settings. The GPUI test `ssh_settings_mouse_edit_and_cancel_restore_add_form` exercises edit and cancel. | Match the SSH list, Add and Edit, advanced fields, invalid input and keyboard focus. |
| Files | The Compatibility explorer fixture seeds a synthetic tree. | Use the same root, entries, ordering, expansion and selection. Match both empty and populated listings. |
| Terminal | The Compatibility terminal fixture seeds a pane. The existing model-picker script also captures a floating terminal. | Match pane bounds, transcript, prompt, font metrics and cursor phase. Compare a docked pane before comparing floating. |
| Browser | Windows `--self-test-agent-browser` exercises WebView2 capture. GPUI has browser tab pointer tests. | Capture the complete window including the browser child surface and Tessel toolbar with the same local HTML. A browser-content PNG alone cannot cover the toolbar or HWND placement. |

## Commands available today

Run the following in an isolated Rust checkout for the Compatibility side. Use a binary built from the recorded commit with the `visual-test` feature. Each run has a new empty data directory. Width, height, DPI, theme and language still need to be measured and matched on the reference side. These commands have been checked against source, and await execution for this checkpoint.

```powershell
$binary = (Resolve-Path "$env:CARGO_TARGET_DIR/debug/tessel-rust.exe").Path
$captureRoot = Join-Path $env:TEMP ("tessel-parity-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $captureRoot | Out-Null
$previousCapture = $env:TESSEL_SETTLED_SCREENSHOT
try {
    foreach ($scenario in 'grid','settings','explorer','terminal') {
        $data = Join-Path $captureRoot "$scenario-data"
        New-Item -ItemType Directory -Path $data | Out-Null
        $env:TESSEL_SETTLED_SCREENSHOT = Join-Path $captureRoot "$scenario.png"
        & $binary --renderer compat --data-dir $data "--$scenario-fixture"
        if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $env:TESSEL_SETTLED_SCREENSHOT)) {
            throw "Capture failed for $scenario"
        }
    }
} finally { $env:TESSEL_SETTLED_SCREENSHOT = $previousCapture }
```

The checked-in Windows script `scripts/capture-model-picker.ps1 -Executable $binary -OutputDirectory $captureRoot -Floating` provides a bounded native capture with exit-code and image checks. The screenshot writer lives in the Compatibility update path. A GPUI build, a passing GPUI interaction test and a Compatibility PNG provide different evidence.

## Reference and comparison work

The reference entry point is `npm run dev` in a **separate checkout** of the pinned Vue commit. Its main process reads `TESSEL_USER_DATA` and `TESSEL_PTYHOST_CHANNEL`. Set a fresh temporary profile and unique PTY channel for each run. Check the launcher for ports and process reuse before attempting a second development instance. The checked-in material reviewed here does not supply a five-screen Vue fixture driver or an end-to-end matched-capture command. The remaining implementation is to seed identical synthetic data, select the requested screen and capture the settled window from the isolated process in Vue and GPUI.

For each screen retain reference and candidate PNGs, client bounds in physical pixels, Windows display scaling, language, theme, sampled focus/hover state, fixture inputs and both Git commits. Require equivalent client bounds before creating a difference image. Record cursor blinking or time-dependent labels as explicit regions. Inspect every unmasked discrepancy and attach the issue or fix to its scenario. Repeat the reference/candidate pair for English and French and compact and normal widths. Record actual captures and paths before moving any scenario into the verified count.

Sources: [native startup](../../src/main.rs), [Compatibility fixtures and writer](../../src/app.rs), [GPUI interaction tests](../../src/gpui_ui/tests.rs), [capture script](../../scripts/capture-model-picker.ps1), [isolated reference notes](../../MIGRATION.md#isolated-visual-reference). Vue source locations at the pinned commit are `src/main/index.js`, `package.json` and `launch.mjs`.

## First-open comparison, November 30

| Vue renderer at 36f02bab | Rust Compatibility at b569 |
|---|---|
| ![Vue first open](captures/2026-11-30/vue-first-open.png) | ![Rust Compatibility first open](captures/2026-11-30/compat-first-open-b569.png) |

Both captures are English and 2560 × 1600 physical pixels. The reference ran the real Vue renderer with its demo backend in a temporary checkout. The fixture supplied an empty workspace list, no teams, a 280 px sidebar, a 330 px Files panel and English settings. The demo playback timer was disabled. Edge ran headless at 1280 × 800 CSS pixels with a scale factor of 2 and local resources only. Compatibility used a new data directory and its settled screenshot hook. Its capture includes the native build label b569. No personal workspace or account was used.

With these initial conditions Vue created a workspace with six terminal panes. Rust showed the new-project launcher. The pinned desktop renderer confirms this behavior in App.vue, restoreOrSeedLayout: after restoration yields no workspace, it creates workspace 1 and calls buildGrid(3, 2, ws). The Rust fresh-profile launcher is a confirmed startup difference. The Vue demo supplies simulated shell operations. GPUI still needs its own runtime capture.

The panel boundaries exposed a separate code difference. Vue uses 280 and 330 logical pixels for its default left and right panels. The previous GPUI defaults were 248 and 340, and Compatibility used 420 for the right panel. Rust now uses the existing port of the Vue width limits when resizing the sidebar and constraining the GPUI right panel.
