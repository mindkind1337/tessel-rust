# Files and editor acceptance inventory (P05)

First source audit on 1 December 2026. Vue test names link to the pinned desktop revision. The third column identifies the native comparison point.

| ID and journey | Expected result | Native evidence |
| --- | --- | --- |
| P05-01 · Edit, undo to the saved bytes, save a BOM file and induce a write failure. | Compare dirty state, byte order mark, exact saved bytes and error feedback. A failed save must retain the draft. [editorDocuments](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/editorDocuments.spec.js) | [src/files.rs](../../src/files.rs) |
| P05-02 · Open two previews, pin one, dirty a preview and reopen the same Windows path with different case and separators. | Check tab reuse, placement after the active tab and protection of dirty or pinned tabs. [editorTabs](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/editorTabs.spec.js) | [tests/ui_gpui_panes_editors.rs](../../tests/ui_gpui_panes_editors.rs) |
| P05-03 · Change projects while directory refreshes and Git badges are outstanding. Return the older answers last. | The current project keeps its own rows and badges. A failed refresh retains cached rows with an error, while a deleted directory empties. [explorerAsync](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerAsync.spec.js) | [src/explorer_tree.rs](../../src/explorer_tree.rs) |
| P05-04 · Expand a chain of single-child directories and toggle compact folders and file icons. | Check the joined path, expansion, hit boxes, row height, indentation and guide alignment at normal and compact sizes. [explorerCompact](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerCompact.spec.js) | [tests/ui_explorer_tree.rs](../../tests/ui_explorer_tree.rs) |
| P05-05 · Move a row within the tree and drop a local file from Windows. Repeat with a read-only project. | Check the destination chosen for folder and file rows, move versus copy, refusal of invalid descendants and unchanged read-only files. [explorerDragDrop](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerDragDrop.spec.js) | [src/explorer_tree.rs](../../src/explorer_tree.rs) |
| P05-06 · Toggle display of Git-ignored entries and search names in the same project. | Compare visibility and dimming in both the tree and results; include a tracked file and an untracked directory. [explorerIgnored](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerIgnored.spec.js) | [tests/ui_explorer_settings_models.rs](../../tests/ui_explorer_settings_models.rs) |
| P05-07 · Reveal a nested folder using different path case and separators. Also supply an outside sibling sharing its prefix. | Files becomes visible, ancestors expand, the right entry is selected and the outside sibling is refused. [explorerReveal](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerReveal.spec.js) | [tests/ui_explorer_tree.rs](../../tests/ui_explorer_tree.rs) |
| P05-08 · Open a sparse checkout with zero, one and several visible checkout folders. | Compare initial scope and folder selector, then search within a chosen sparse folder and return to the entire project. [explorerSparse](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerSparse.spec.js) | [src/explorer_tree.rs](../../src/explorer_tree.rs) |
| P05-09 · Leave and revisit a populated Files panel, remount after a remote reconnect and delay Git status. | Check retained selection and expansion, isolation between windows, and that directory reads can complete before badge updates. [explorerTreeCache](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerTreeCache.spec.js) | [src/explorer_tree.rs](../../src/explorer_tree.rs) |
| P05-10 · Sort, filter and collapse nested Outline symbols. Move the caret, then change the file. | Check stable identity for duplicates, deepest containing symbol, hidden descendants, range navigation and restored sort order. [explorerOutlineTimeline](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerOutlineTimeline.spec.js) | [tests/ui_outline_tree.rs](../../tests/ui_outline_tree.rs) |
| P05-11 · Scroll a deep tree and inspect Open Editors with preview, dirty and browser tabs. | Check sticky ancestor rows up to seven, push-off at the end of a subtree and correct selection and folder for each open tab. [explorerVsCode](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/explorerVsCode.spec.js) | [src/explorer_tree.rs](../../src/explorer_tree.rs) |
| P05-12 · Navigate breadcrumbs in a local source file and a file on an SSH host. | Check project-relative folders and enclosing symbols; clicking a symbol selects its correct location without changing the remote root. [editorVsCode](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/editorVsCode.spec.js) | [src/app/gpui_bridge.rs](../../src/app/gpui_bridge.rs) |

Shared-file authorization, SSH transport and the rendering of PDFs, media and HTML have separate domain requirements. One matching screenshot cannot verify the file contents, mutation behavior or isolation cases above.

## Explorer comparison on 1 December

The reference demo at Vue commit 36f02bab and native GPUI opened the synthetic sample-shop project in English with collapsed folders. The native profile read the same fixture files from disk. Both client captures measured 2854 × 1498 pixels. The images below show the same rightmost 660 pixels between the title and status bars.

| Vue reference | GPUI before the changes (b574) |
| --- | --- |
| ![Vue Files panel](captures/2026-12-01/vue-files.png) | ![Initial native Files panel](captures/2026-12-01/gpui-files-b574.png) |

Both trees show db, docs, src, package.json and README.md in that order. Vue's simulator provides Git decorations that are absent from the plain native fixture. The native search controls, side tabs, tree spacing, Outline and Timeline sections still differ. This capture covers a collapsed local tree. The other interaction scenarios above require separate verification.

To repeat the tree comparison, use the FILES export from web-demo/src/scenario.js at the pinned commit. In an isolated copy of the demo, start with one workspace using PROJECT.cwd, open the Files side tab, and leave the folder rows collapsed. For Rust, write each FILES entry beneath a temporary sample-shop directory, open it as the active project in an isolated profile, and select Files. Keep both clients in English, wait for README.md to appear, and capture at the client size above. Git status is comparable only when the native fixture has an equivalent repository and working changes.

In the rendered Vue fixture the seven named tab buttons each measured 36 × 36 CSS pixels. Files alone had aria-selected=true. Its tooltip included Ctrl+Shift+X. Changes and Tasks included Ctrl+Shift+G and Ctrl+Shift+K respectively. The remaining accessible names were Dashboard, Task history — time and cost, Past conversations, and Conversations. The b574 native capture instead showed text tabs, with some labels clipped.

### GPUI after the explorer changes

![Native Files panel with the full project name and hover actions](captures/2026-12-01/gpui-files-b575.png)

In the resting state the full sample-shop name is visible, the disclosure arrows render as vectors, and file rows show their names without a column of trash icons. The restored-folder test hovers the header, invokes New file and verifies that the project reopens and the prompt targets the correct directory.

### Side panel tabs in b576

![Native Files with seven icon tabs](captures/2026-12-01/gpui-files-b576.png)

All seven buttons measured 36 × 36 native layout pixels in the GPUI interaction test. Clicking each twice selected the requested panel and kept it open. Keyboard shortcuts for Files, Changes and Tasks retained the editor selection in the existing runtime tests. With the synthetic tree at rest all seven icons fit. The search field, mode buttons, section spacing and colors still differ from Vue.
