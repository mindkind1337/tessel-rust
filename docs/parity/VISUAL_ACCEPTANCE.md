# Visual acceptance for the 2 December checkpoint

Audit on 30 November 2026. The reference is Vue `36f02bab` and the inspected Rust build is b565 (`3c21800`). The five screens below have **zero verified matched pairs** in this audit. This measures capture coverage only. No application was started during the audit.

| Screen | Native evidence or capture route | Remaining acceptance |
| --- | --- | --- |
| Shell | The Compatibility app supports settled screenshots. Its grid fixture constructs a synthetic pane layout. | Match the empty workspace and populated grid, sidebar widths, focus, status bar and tab geometry. |
| Settings | The Compatibility fixture opens Settings. The GPUI test `ssh_settings_mouse_edit_add_and_cancel_return_to_list` exercises edit and cancel. | Match the SSH list, Add and Edit, advanced fields, invalid input and keyboard focus. |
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

Both captures are English and 2560 × 1600 physical pixels. The reference ran the real Vue renderer with its demo backend in a temporary checkout. The fixture supplied an empty workspace list, no teams, a 280 px sidebar, a 330 px Files panel and English settings. The demo playback timer was disabled. Edge ran headless at 1280 × 800 CSS pixels with a scale factor of 2 and local resources only. Compatibility used a new data directory and its settled screenshot hook. The capture was made from the checkout at b569. The development toolbar also probes Git near the executable; when worktrees share a Cargo target directory, its checkout and update labels can differ from the compiled revision. No personal workspace or account was used.

With these initial conditions Vue created a workspace with six terminal panes. Rust showed the new-project launcher. The pinned desktop renderer confirms this behavior in App.vue, restoreOrSeedLayout: after restoration yields no workspace, it creates workspace 1 and calls buildGrid(3, 2, ws). Build b569 therefore differed from Vue on a fresh profile. The Vue demo supplies simulated shell operations. At b569 GPUI had no recorded runtime capture.

The panel boundaries exposed a separate code difference. Vue uses 280 and 330 logical pixels for its default left and right panels. The previous GPUI defaults were 248 and 340, and Compatibility used 420 for the right panel. Rust now uses the existing port of the Vue width limits when resizing the sidebar and constraining the GPUI right panel.

## Fresh-profile regression

Build with the visual-test feature and run scripts/verify-first-open.ps1 with -Binary pointing at that executable. The script uses a temporary profile. It verifies that the first window saves six folderless shell identities in two rows of three, that the tree and identities survive restart, and that reopening a saved empty workspace leaves it empty. Use -Renderer compat or -Renderer gpui to exercise each runtime. The GPUI capture reads the native rendered scene from a hidden window. Terminal text and native child browser windows require separate acceptance checks.

![Compatibility first-launch grid](captures/2026-11-30/compat-first-grid.png)

### Vue and GPUI at the same client size

| Vue demo renderer, pinned desktop source | Native GPUI, first launch |
| --- | --- |
| ![Vue workspace and grid](captures/2026-11-30/vue-first-grid-gpui-size.png) | ![Native GPUI workspace and grid](captures/2026-11-30/gpui-first-grid.png) |

The GPUI frame measured 2854 × 1498 physical pixels. The Vue capture used 1427 × 749 CSS pixels and device scale 2. Both opened in English with six terminals. The native runtime checks confirmed equal row heights, equal column widths, the first pane selected, stable pane identities on restart and an intentionally empty layout staying empty. The Vue source builds equal row and column sizes and initially selects the first leaf.

The Vue sidebar names Workspace 1 and the selected shell. GPUI groups the panes under Unassigned Sessions and labels them Terminal. The toolbar actions, file-panel tabs, empty explorer and status bar also differ. These captures cover one shell configuration. French, compact sizing, matching shell contents and the remaining screens still require comparison.

### Files panel

[Compare the pinned Vue renderer and native GPUI with the same synthetic project](FILES_EDITOR.md#explorer-comparison-on-1-december). This is the third of the five baseline screens compared at the same client size.

### Terminal panel

[Compare the same terminal output in Vue and GPUI](TERMINALS.md#default-gpui-terminal-comparison). The browser is the remaining screen without a same-size GPUI comparison.

### Browser reference on 1 December

The isolated Electron reference window used the pinned Vue renderer with a temporary profile and a sandboxed webview. The captured frame was 2854 × 1498 physical pixels. The crop includes the tool buttons, address bar and the webview rendering the [local HTML fixture](fixtures/browser.html). The harness loaded the document directly into the guest after the address submission did not produce a confirmed page load in the simulated backend. This is visual evidence only. The full-window GPUI/WebView2 comparison remains open.

![Vue browser reference](captures/2026-12-01/vue-browser.png)


### Native browser startup on 1 December

On a separate Windows desktop the first GPUI navigation previously terminated the application in a nested message loop during WebView2 creation. With controller construction outside GPUI updates, the local HTTP server received the fixture request and the native Chromium rendering window remained visible at 658 × 1236 physical pixels inside the 2854 × 1498 client. The placement was checked three times before the toolbar layout change. Windows PrintWindow captured the parent toolbar but omitted the native child pixels. Whole-window visual acceptance remains open.

The updated toolbar is shown below. At 520 logical pixels or less the address gets its own row. At 521 pixels it shares the navigation row. The GPUI layout test measures both states and a second narrow layout after resizing.

Visible differences remain. In the Vue reference the tool buttons occupy two rows before the address field. The Rust fixture has one row and a text action for returning to the center. The b578 crop predates the Rust camera button. The saved-password control and the remaining permission states still require comparison.

![Native GPUI browser toolbar at narrow width](captures/2026-12-01/gpui-browser-toolbar-b578.png)

On Windows with pywin32 installed, run `python -B scripts/verify_gpui_browser_start.py <path-to-tessel-rust.exe>` against a visual-test build. The script serves the synthetic fixture over loopback, starts the binary on a separate desktop with a temporary profile, waits for the page to acknowledge its heading and CSS during animation frames and checks the native child window has a visible, nonzero viewport. It closes its test process and profile afterwards.

### Browser panel comparison on 1 December (b589)

The pinned Vue reference and the GPUI/WebView2 fixture both used a 2854 × 1498 client and the same local HTML. Both panel crops are 660 × 1370 physical pixels. Windows omitted the native page when capturing the GPUI parent window. The comparison below uses the parent toolbar captured before the camera click and the PNG saved by Tessel’s own camera button. Its 658 × 1148 pixels match the native child rectangle at (2196, 302) in the parent. The fixture copies these pixels into that rectangle without scaling. This measures the toolbar, the page and their placement. Desktop compositor clipping and occlusion still need a direct capture.

![Rust browser toolbar and local fixture](captures/2026-12-01/gpui-browser-b589.png)

| Measurement within the crop | Vue | GPUI |
| --- | ---: | ---: |
| First white page row | 283 | 222 |
| First exact-color pixel of the blue horizontal rule (x, y) | (69, 465) | (60, 387) |
| Last exact-color pixel of the rule (x, y) | (592, 466) | (601, 392) |

The page starts 61 physical pixels higher in Rust. Vue wraps additional controls onto a second toolbar row. The native field now includes the leading globe and uses the reference’s 13 px text and 10 px corner radius. The fixture’s different content margins and rule width remain visible even after accounting for toolbar height.

To reproduce the Rust crop with a visual-test binary on Windows at 200% desktop scaling, run `python -B scripts/verify_gpui_browser_start.py <path-to-tessel-rust.exe> --comparison <output.png>` with pywin32 and Pillow installed.
