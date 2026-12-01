# Terminal acceptance inventory (P03)

First pass on 1 December 2026 against Vue 36f02bab. Each row requires an observed desktop outcome. The native entries identify code and tests to inspect for that journey.

| ID | Action | Acceptance | Vue evidence | Native evidence |
| --- | --- | --- | --- | --- |
| P03-01 | Open a fresh workspace, select a shell and apply a layout preset. Send input to each new pane. | Check shell identity, ordered equal cells, focus, PTY replies and saved layout in both renderers. Compare startup with restore disabled separately. | App.vue (restoreOrSeedLayout, buildGrid) | src/app.rs; scripts/verify-first-open.ps1 |
| P03-02 | Drag a layout, pausing mid-drag, then release. Resize a divider and the window; repeat with a hidden project. | Record terminal rows/columns and PTY resize notifications during the drag, after release and when showing a hidden pane. | terminalFitLayoutDrag.spec.js | src/terminal.rs; tests/host_terminal_viewport.rs |
| P03-03 | Follow a file path after an emoji or wide glyph, ending on a wide glyph, or wrapping across rows. | The same target must open from either wrapped row. Compare clickable cell bounds, optional line/column and normal selection. | terminalLinkLines.spec.js; terminalLinkPaths.spec.js | src/terminal.rs; src/files.rs |
| P03-04 | A process exits before its pane appears. Open the pane and restart it in place. | Match the exit code and ended state. A late exit from the old process must leave its replacement usable. Repeat with a remote pane. | terminalPaneEndedBefore.spec.js | src/terminal.rs; src/app.rs; tests/host_terminal_events.rs |
| P03-05 | Open and immediately close a terminal, close a long-running terminal and repeat across projects. | Measure callback cleanup, process ownership and resource use. Capture the last output without touching a later pane. | terminalDispose.spec.js | src/terminal.rs; tests/host_terminal_lease_keeper.rs |
| P03-06 | Change typography, scrolling, contrast and GPU preferences while several terminals are visible, hidden and restored. | Compare glyphs, scroll movement, immediate settings updates and recovery when showing a hidden pane. Measure rendering cost with many panes. | terminalPaneSettings.spec.js; terminalWebgl.spec.js | src/terminal.rs; src/gpui_ui/theme.rs |
| P03-07 | Hide and reopen a floating terminal with output pending, then hide it after the prior focus target disappears. | Keep the terminal alive, route actions to its own pane, and restore focus to the previous target or active grid pane. | floatingTerminalPanel.spec.js | tests/floating_terminal_runtime.rs; tests/ui_floating_terminal_panel.rs |
| P03-08 | Broadcast input with some panes opted out. Have one terminal emit a device-status reply. | Only eligible panes receive user input. Emulator replies return to the originating process. Compare bracketed paste, mouse input and exited panes. | App.vue (routeInput, TERMINAL_REPLY) | src/terminal.rs; tests/ui_layout_broadcast.rs |

On 1 December, 23 native terminal tests passed. The additional preset test started six Command Prompt panes and checked an expanded command result in each. The Explorer test executed a relative file read from the selected directory. These checks cover the tested shell and runtime only.

The initial grid also appears in P04-14 for project restoration. The two scenarios share evidence and cannot be added together to estimate development effort. Local, remote and floating terminal lifetimes, graphics, keyboard and clipboard behavior still require end-to-end comparison.

## Docked transcript comparison on 1 December

The Vue demo received the ANSI byte sequence used by Terminal::visual_fixture through its simulated PTY. The renderer used its GPU acceleration Off setting. Native Compatibility opened its terminal fixture in a temporary profile. Both English client captures were 2560 × 1600 pixels. The images show equal-sized unscaled crops beginning at each terminal header.

| Vue terminal | Rust Compatibility terminal, b574 |
| --- | --- |
| ![Vue terminal transcript](captures/2026-12-01/vue-terminal-compat-size.png) | ![Compatibility terminal transcript](captures/2026-12-01/compat-terminal-b574.png) |

Both render the accented line, blue background, underline and green foreground. The glyphs, line spacing, fixture selection, pane title and header controls differ. The default GPUI renderer still needs its own comparison at matched dimensions. This pair does not increment the five-screen GPUI metric.

## Default GPUI terminal comparison

| Vue terminal | Native GPUI terminal |
| --- | --- |
| ![Vue ANSI fixture](captures/2026-12-01/vue-terminal-gpui-size.png) | ![GPUI ANSI fixture](captures/2026-12-01/gpui-terminal-b576.png) |

Both client frames were 2854 × 1498 physical pixels. These are unscaled 1220 × 410 crops around the docked pane header. GPUI used an isolated profile and the same terminal fixture as Compatibility. Vue received its ANSI bytes through the demo PTY with GPU acceleration Off. Both displayed the seven lines, accented text, emoji, a blue background, underline and green foreground. GPUI text occupied more width and height and its cursor was outlined. The Rust default font size is 15 and the pinned Vue default is 13. Font metrics, wide-cell shaping, pane focus and header layout still require comparison.

### Terminal cell measurements on Windows

In the pinned Vue terminal, Cascadia Mono at 13 CSS pixels produced a 7.617-pixel monospace advance and a 15-pixel line at the default spacing. At font sizes 10, 15, 20 and 28 the measured lines were 11, 18, 24 and 33 pixels respectively. The GPUI cell calculation uses Cascadia Mono's 2048-unit em, 1200-unit advance, 1900-unit ascent and 480-unit descent. The docked pane, floating drawer, PTY resize, scroll wheel and cursor share those dimensions. The existing profile's saved font size still takes precedence over the new-profile default.

| New profile, 13 px and normal spacing | Saved profile, 15 px and 1.5 spacing |
| --- | --- |
| ![Native terminal with the corrected defaults](captures/2026-12-01/gpui-terminal-b577-default.png) | ![Native terminal with saved line spacing](captures/2026-12-01/gpui-terminal-b577-custom.png) |

The default capture now has 30 physical pixels between successive text rows, matching Vue at scale 2. The custom profile produced 54 physical pixels between rows. Header offset, emoji shaping, cursor appearance and colors still differ.
