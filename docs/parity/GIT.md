# Contrôle de version Git

Premier inventaire au commit Vue `36f02bab`. Les références sont relatives à `src/`.

| Parcours | Critère de comparaison | Test Vue |
| --- | --- | --- |
| P11-01 · Ouvrir le panneau Git depuis un sous-dossier. | Comparer la branche, les fichiers indexés, modifiés et nouveaux, puis le message hors dépôt. | `main/__tests__/sourceControl.spec.js` |
| P11-02 · Indexer et désindexer des chemins. | Vérifier les espaces, crochets, suppressions et la désindexation avant le premier commit. | `main/__tests__/sourceControl.spec.js` |
| P11-03 · Annuler une modification locale. | Vérifier la restauration du fichier suivi depuis l’index et la mise à la corbeille du fichier non suivi. | `main/__tests__/sourceControl.spec.js` |
| P11-04 · Créer un commit depuis le panneau. | Comparer son contenu et le message, puis les refus si le message ou l’index est vide. | `main/__tests__/sourceControl.spec.js` |
| P11-05 · Comparer les deux versions d’un fichier. | Vérifier les côtés du diff pour les fichiers indexés, modifiés, renommés, supprimés et binaires. | `main/__tests__/sourceControl.spec.js` |
| P11-06 · Publier une branche, pousser et récupérer des changements. | Vérifier la création du suivi distant et les actions disponibles sans remote ou en HEAD détachée. | `main/__tests__/sourceControl.spec.js` |
| P11-07 · Modifier et valider dans une copie de travail. | Comparer les changements, l’index et le commit avec ceux de la copie principale qui doit rester intacte. | `main/__tests__/sourceControl.spec.js` |
| P11-08 · Comparer le travail courant avec la branche de référence. | Vérifier les commits en avance et les totaux incluant les fichiers indexés, modifiés et non suivis. | `main/__tests__/sourceControl.spec.js` |
| P11-09 · Basculer entre liste et arborescence des changements. | Comparer le tri, les dossiers compacts et repliés, les compteurs et la priorité des conflits. | `renderer/src/__tests__/sourceControlModel.spec.js` |
| P11-10 · Agir sur les modifications d’un dossier. | Comparer les actions groupées, les raisons de désactivation et le refus de supprimer un fichier en conflit. | `renderer/src/__tests__/sourceControlModel.spec.js` |
| P11-11 · Annoter une sélection dans un diff. | Vérifier les limites de ligne au clavier, l’édition et la suppression des notes, ainsi que leur isolation par dépôt. | `renderer/src/__tests__/sourceControlModel.spec.js` |
| P11-12 · Parcourir le graphe des commits puis ouvrir un fichier. | Comparer les branches aux fusions, les repères HEAD et les onglets distincts pour deux révisions du même fichier. | `renderer/src/__tests__/sourceControlModel.spec.js` |
| P11-13 · Afficher les copies de travail sur un hôte distant. | Comparer l’ordre, les états verrouillé et détaché, et le comportement hors connexion. | `main/__tests__/remoteGitWorktrees.spec.js` |
| P11-14 · Suivre un lien de commit depuis une conversation ou un terminal. | Résoudre le hash dans le dépôt du volet, basculer vers le projet ou sa copie de travail, déplier le commit et ses fichiers même hors des 50 récents. Un hash inconnu reste du texte. | `renderer/src/__tests__/changesPanel.spec.js` · `renderer/src/links/__tests__/commitRefs.spec.js` |

## Indexation et commit (P11-02 et P11-04)

Comparaison du 1er décembre sur des dépôts Git temporaires. La suite Vue `sourceControl.spec.js` utilise le dépôt réel pour indexer, désindexer et commiter. Les deux interfaces Rust utilisent les opérations de `src/git.rs` depuis leur panneau Git.

| Cas | Vérification côté Rust |
| --- | --- |
| Espaces, caractères spéciaux et suppression suivie | `stage_file_rejects_escape_and_preserves_literal_names_and_deletions` et `multi_file_stage_validates_every_path_before_mutating_the_index` vérifient le contenu de l’index. |
| Désindexer avant le premier commit et après celui-ci | `unstage_preserves_working_bytes_before_and_after_the_first_commit` lit les octets de la copie de travail et l’état de l’index. |
| N’enregistrer que la version indexée | `commit_staged_preserves_unstaged_work_and_literal_multiline_message` relit le blob commité, le fichier sur disque et le texte du dernier commit. Le même test vérifie les refus pour un index ou un message vide. |
| Soumettre depuis le panneau | Le test GPUI `native_scm_real_hook_refusal_keeps_message_then_success_clears_once` soumet le brouillon, observe un refus réel de Git, puis la réussite du second essai. La suite Compatibility `ui_scm_changes_panel` exerce la commande de commit depuis le panneau. |

Ces résultats couvrent les critères fonctionnels des deux lignes. La présentation visuelle du panneau, les branches distantes et les opérations depuis Live Share ont leurs propres vérifications.

## Statut des projets SSH · 1er décembre 2026

Le test `remote_status_over_ssh_uses_the_selected_project_directory` utilise le client OpenSSH de Windows et un serveur temporaire dans WSL. La lecture depuis un sous-dossier retourne uniquement son fichier. Un second dépôt de test couvre les trois catégories de changements. Un test de changement d’hôte vérifie que le résultat tardif du premier hôte est écarté. L’abandon des modifications et la comparaison visuelle restent ouverts.

Depuis Changements, un clic sur un fichier SSH ouvre un onglet de comparaison. La version indexée et la copie de travail ont des onglets distincts. Le test OpenSSH utilise des contenus différents dans le commit, l’index et la copie de travail. Il couvre aussi le renommage, le nom avec apostrophe et le fichier binaire. Le test des onglets vérifie leur identité après un changement de projet. Les tests de référence sur les versions et le renommage sont dans `src/main/__tests__/sourceControl.spec.js` de Vue.

Dans les deux interfaces, les commandes d’indexation et de désindexation ciblent le projet SSH sélectionné. Le test `remote_index_over_ssh_before_and_after_first_commit_preserves_working_bytes` relit l’index et la copie de travail via OpenSSH. Il exerce un nom contenant des espaces, des crochets et une apostrophe, un renommage, la désindexation avant le premier commit et un lot refusé avant modification. Le test du panneau GPUI vérifie qu’un clic provenant du projet précédent ne peut pas modifier le nouveau projet.

Le formulaire de commit SSH utilise le nom et l’adresse configurés dans Git sur le serveur. Le test `remote_commit_over_ssh_records_only_the_index_and_preserves_git_hooks` vérifie le refus par un hook, le texte multiligne, le contenu commité, les changements restés sur disque et le refus lorsque l’index est vide. Les deux interfaces conservent le brouillon par projet, hôte et dossier.

Les deux interfaces chargent les 50 derniers commits du dépôt SSH à l’ouverture de la section. Le test `remote_history_over_ssh_renders_first_parent_files_refs_and_commit_patch` vérifie un dépôt vide, un sous-dossier, les références, un renommage et le diff du premier parent après une fusion. Les essais à 49, 50, 51 et 52 commits vérifient le même seuil sur Vue, Rust local et OpenSSH. Le compteur ajoute + uniquement si un commit supplémentaire existe. La section démarre repliée et son bouton d’actualisation peut l’ouvrir. La sélection par lien d’un ancien commit hors liste et la comparaison visuelle restent ouvertes.


## Liens de commit dans les conversations locales

La détection de hashes en prose reprend les exclusions Vue pour les nombres, mots, chemins, URL et UUID. La résolution est liée au dépôt du volet. Un clic sélectionne le projet et déplie le commit, y compris lorsqu’il appartient à une autre branche. Ctrl-clic copie le hash complet. Les liens Live Share restent ouverts, ainsi que la comparaison visuelle et les infobulles. P11-14 reste en cours.


## Liens de commit dans les terminaux locaux

Les deux interfaces relient les références vérifiées au dépôt du volet. La carte des liens conserve les cellules, couleurs ANSI, caractères larges et lignes repliées. Elle ne fusionne pas les retours explicites. Un début de ligne coupé par le défilement ou une fin de hash au bord inférieur reste sans lien. Les applications utilisant le protocole souris gardent leurs clics. Ctrl-clic copie le hash complet, sans écrire dans le terminal ; le clic normal ouvre le commit dans Changements. Les terminaux SSH et hôtes natifs n’empruntent pas le dépôt local du projet. Les liens Live Share et du terminal flottant, les infobulles et la comparaison visuelle restent ouverts.

Validation : huit tests Rust ciblés, dont les clics GPUI et Compatibility, Ctrl-clic, les cellules larges et combinées, les retours explicites et le défilement coupant une référence. Les treize tests de détection et de résolution de la référence Vue passent également. La comparaison visuelle appariée reste à faire.


## Liens de commit des projets SSH

Les terminaux appartenant à un projet SSH enregistré résolvent les hashes via la connexion de ce projet. Le cache sépare la connexion et le dossier distant des chemins locaux. La sélection d’un commit hors liste reste présente après réception du journal ; si sa position change, les deux interfaces le révèlent à nouveau. Un profil modifié ou supprimé ne peut pas réutiliser le lien de l’ancienne connexion. Les conversations natives SSH, les terminaux SSH sans projet distant, Live Share et le terminal flottant restent hors de cette livraison.

Comme dans Vue, les interfaces Rust déclenchent maintenant la résolution au survol ou au clic. La lecture du cache pendant le rendu reste sans requête Git. Les demandes identiques sont regroupées ; quatre requêtes peuvent être actives et la file est bornée à 64 références. Un clic en attente est appliqué après résolution, sauf si le volet ou sa connexion ne correspondent plus.

Validation du lot SSH : onze tests de liens, cinq régressions de l’historique et un test OpenSSH réel passent. Ce dernier utilise une clé d’hôte vérifiée et deux dépôts temporaires, résout un commit hors HEAD, puis relit ses fichiers et son patch. Le clic GPUI et la conservation de la sélection après arrivée du journal sont également testés.

Validation de la résolution au survol : treize tests de liens et trois tests de citations de fichiers passent. Les contrôles couvrent le rendu sans requête, la file bornée et dédupliquée, le survol du terminal, le clic différé du chat, la copie différée et le refus après changement de connexion.

### Retry policy and Live Share prerequisite (b648)

Commit-link lookup failures now expire after 10 seconds, while successful empty replies expire after 60 seconds. The cache retains at most 2,000 outcomes and never retains transport error strings. Focused tests cover both retry windows and a disconnected worker. Nonzero Git exits currently use the failure window; classifying a definite missing commit separately remains open.

Live Share inspection: Rust exposes `scm.fileHistory` with path visibility and sticky-ignore checks in `share/guest_git_host.rs`, but not the reference `scm.history` operation needed by global commit links. Port that filtered shared-history contract, session/project invalidation and guest history navigation before enabling guest commit links. No arbitrary host Git lookup has been added.

### Shared project history host contract (b649)

The Rust host now dispatches `scm.history` through its existing guest authorization, concurrency limit and hardened Git runner. The reference contract uses HEAD history, limit 1–200, optional remote base, current/upstream/base references and merge base. A shared subfolder uses a literal project pathspec; sibling-only commits are excluded. Author/message email addresses and known host root paths are masked. The shared history still exposes commit metadata as Vue does; this is not a promise to remove every private fact from free-form commit messages.

The guest history controller, UI and link activation remain to be connected. Native wire interoperability with Electron is not certified by this host operation.

### Guest history loading and UI (b650)

Both renderers now offer project history: refresh, load more (up to 200), expand message/author/date and copy the full hash. The shared controller validates commit IDs, response sizes and pagination; it retains a loaded page during a failed refresh, but clears results and selection on project/session changes. An in-flight reply from the old scope cannot be applied. The GPUI task editor is inactive while viewing history.

This is not the full reference Changes graph: branch-reference display, commit file/diff navigation and terminal-link activation are still open.

### Shared commit file contract (b651)

The host implements `scm.commitFiles` through the existing hardened Git runner and authorization adapter. It accepts a full commit ID, compares against the first parent (or empty tree for a root commit), and returns status, path, rename origin and line counts. Both rename sides must belong to the shared project and pass private/secret, resolved-path and sticky-privacy checks. Deleted historical directories resolve through their surviving ancestor. Hidden entries contribute only a count. Privacy checks run in bounded batches, preserving checks for large rename lists. Both history and commit-file requests reject bare repositories and Git metadata roots before invoking Git. Truncated Git captures are refused; a 5,000-record cap is explicit in the response.

Guest file/diff UI and terminal commit links are not enabled by this backend operation alone.

### Guest commit file list (b652)

Expanding a commit requests `scm.commitFiles` for that exact selection. Both renderers show paths, rename origins and added/removed counts, distinguishing binary/unknown counts, hidden entries and truncated lists. The controller validates the echoed commit, path shape, statuses, row bounds and duplicate paths. Selection/scope changes drop the pending reply and clear its list; errors expose an explicit retry. Compatibility reserves the available scroll height for asynchronously loaded Git details instead of clipping them to the initial empty view. This list is not yet a file-diff viewer.

### Guest historical versions (b653)

`scm.versions` supports the commit area: original first-parent blob and modified commit blob for a change admitted by the scoped file list. Rename origins come from Git and cannot be substituted by a request. Added/deleted sides alone become empty text. Reads use `cat-file` without filters, external diffs or text conversion, and privacy is checked again afterward. Binary blobs return an explicit flag without text; each side is capped at 2 MiB and invalid UTF-8 is refused. Bare metadata roots remain blocked. Other areas and the guest comparison UI are still pending.

### Guest commit comparison preview (b654)

Changed-file rows request the selected commit’s versions and render a read-only unified preview in both history panels. A bounded worker pool computes the patch off the UI thread. Selection and scope changes drop pending results and cancel waiting workers; replies must echo the exact commit and path, with bounded UTF-8 text. Binary and identical-content states are explicit, and failed comparisons offer retry. This is an inline preview; Vue-style editor tabs, side-by-side mode and full visual parity remain pending.

### Guest comparison workspace tabs (b655)

The comparison preview offers Open comparison in tab in both renderers. Tabs have a typed session/project/commit/path identity and never become writable file documents or local paths. Reopening selects the existing tab; history selection changes keep open comparisons; project/session changes clear them. Selection and close actions are wired into the workspace strip and Ctrl+W. The 24-tab limit is explicit. Direct click-to-tab opening, split comparison layout and complete Vue visual parity remain pending.

### Direct guest comparison navigation (b656)

A file click opens its loaded comparison directly in the workspace. Navigation intent is bound to the selected comparison and cleared with stale requests. Pending double-clicks promote the existing request rather than sending a duplicate. New previews replace only an unpinned preview; double-clicking the file or workspace tab keeps it open. Completed reads do not move focus back after the user closes the sharing modal. Side-by-side comparison and full visual parity remain open.

### Guest split comparison (b657)

Both renderers can switch a guest comparison workspace tab between unified and side-by-side layouts. One bounded diff calculation produces the patch and aligned operation spans; source text is indexed using the same CR/LF tokenization as the diff engine. Only visible rows are rendered. The split layout includes line numbers, blank counterpart rows, changed-line colors and common vertical scrolling. Identical text remains readable on both sides. Layout choice is saved with local editor preferences and restored on startup; exact Monaco visual/interaction parity remains pending.

### Guest history references (b658)

Both guest renderers now consume host reference metadata: current HEAD identity, per-commit branch/remote/tag labels, two collapsed labels and all labels on selection. The client validates category, namespace, revision and bounded counts. Vue reference priority and conservative remote-tracking deduplication are preserved, including ambiguous remote names and an explicit base. Graph lanes, exact badge styling/tooltips and full runtime visual comparison remain open.

### Guest commit graph (b659)

The guest now retains bounded parent IDs and builds cached graph topology and geometry for each history page. The port follows Vue input/output lanes, duplicate convergence, merge-parent colors and exact SVG commands. Both native renderers draw the same geometry, with HEAD/merge markers and reference colors. `scripts/guest_graph_fixture.mjs` generates ten oracle cases directly from the pinned Vue module, including a twelve-parent merge, nested merges, truncated pages, detached HEAD and overlapping reference colors. The existing local graph is still a simplified renderer and has not been certified; local graph replacement, graph screenshot comparison, exact badge styling/tooltips and guest terminal links remain open.

### Guest abbreviated commit resolution (b660)

Vue resolves guest commit links through the existing `scm.commitFiles` read operation. Rust now accepts literal hexadecimal abbreviations (7–39 characters) as well as existing full IDs. It enumerates matching object IDs, requires a single full matching ID and a commit object, and then runs the unchanged scoped first-parent file listing. Hash-like branch names cannot shadow the object. Ambiguity, malformed/truncated replies and type failures return a generic error, with no raw object diagnostics. Blob reads continue through the same privacy checks and return the canonical commit ID. This is the host prerequisite; guest hover/click routing, pane/project identity checks, cache expiry and outside-page selection are still to wire in the clients.

### Guest outside-page navigation (b661)

The guest navigation controller requests scoped commit files, validates the full returned ID and file paths, and selects the commit without requiring it to be in the current history page. Only one pending navigation is retained; duplicate requests coalesce, replacement/manual selection/scope changes invalidate old replies, and timeouts and transport failures remain explicit. An outside row carries no invented author, message or graph. A cached display page keeps it above history, survives refresh and reconciles when normal history returns the commit. Both renderers support the row and file-comparison route. UI tests invoke the navigation action directly; terminal hash detection, hover/click handlers and exact pane identity binding remain to wire.

### Guest pane output links (b662)

The native sharing dialog now exposes a Panes tab with project-filtered pane selection and explicit refresh by selecting the pane again. Both renderers detect inline commit candidates using the existing bounded scanner and route a click to scoped history/file navigation. Activation rechecks the joined session, selected project/pane, advertised pane ownership, exact output text and lexical candidate. The host includes projectId in terminal output replies; an old reply cannot be reinterpreted under another project. Hosts without this field do not provide a displayable scoped snapshot. This remains plain text: full VT streaming/input parity, hover metadata, Ctrl-click copying, cache expiry and matched Vue visual validation remain open.

Validation exercises a real pane/hash click in GPUI and Compatibility, outside-page navigation, project filtering, stale output/session rejection and pane ID reassignment. Two existing save tests needed their 3/5-second watchdogs aligned with the editor’s 20-second request budget; the successful reruns retain the exact write, newer-edit and conflict assertions. Production save logic is unchanged.

### Guest commit hover and copy (b663)

Guest pane candidates are checked lazily on hover or click through the existing scoped commit-file contract. A separate cache has no history-selection side effects, coalesces requests, limits concurrent work to four and queued work to 64, and retains at most 2,000 results. Confirmed IDs persist for the scope; a definitive missing commit expires after 60 seconds and transport/invalid/busy results after 10 seconds. Project/session changes drop queued work and old receivers. Both renderers highlight only confirmed commits and show the full ID and click shortcuts. Ctrl-click copies the confirmed full ID without changing views; ordinary clicks navigate only after confirmation. Pending copy/navigation rechecks exact pane output and scope, and clipboard delivery revalidates again. Full VT guest interaction, author/message tooltips where metadata is unavailable and matched Vue visual validation remain open.

The optional `resolveOnly` flag on `scm.commitFiles` returns only a confirmed ID or an explicit null result after a successful object probe, plus the requested hash. Git errors, truncated output and malformed results remain errors without raw diagnostics. The guest treats older hosts’ generic errors as temporary failures, never as proof that a commit is missing. Existing commit-file and historical-version responses are unchanged.

### Local and SSH graph topology (b664)

The local and SSH history model now uses the same transport-independent topology and geometry engine as guest history. GPUI and Compatibility share their respective painters across all three sources. This removes the straight parallel-line approximation and the six/eight-lane clipping, preserves merge arcs and converging parents, and marks attached/detached HEAD from Git decorations. Out-of-page pinned commits do not claim a graph connection to the loaded page.

Seven pinned Vue oracle cases cover the local/SSH adapter (empty, linear, diamond, nested merges, twelve-parent merge, truncation and independent root). The ten-case guest oracle remains a regression gate after extraction. Local/SSH upstream and base-reference metadata/color mapping, row/badge layout, expansion continuity and matched screenshots remain open; this does not certify P11-12 or P11-14.

### Local/SSH reference context (b665)

History loads now capture the full symbolic branch and its configured upstream, then request full decorations for an immutable HEAD ID. Local and SSH paths use one identity-based color adapter; shortened labels are produced only after graph coloring. A local branch named `origin/main` or a tag named `main` cannot impersonate the corresponding remote/current reference. Commas inside valid ref names survive display parsing. SSH returns a versioned NUL-framed context and records within the same authenticated request; malformed/truncated context is rejected.

Both history readers accept an explicit remote comparison base and suppress a duplicate upstream/base identity. At b665 the app supplied no comparison base. Reading the Vue caller confirmed that it derives the base automatically from branch comparison; there is no comparison-base selector in this panel. This is not completion of P11-12/P11-14. Validation passed: the Vue reference-color oracle, a real local repository with ambiguous names, the disposable Windows OpenSSH/WSL history fixture, the native history click path, all 20 panel/model tests, strict all-target/all-feature Clippy and formatting.

### Automatic history base (b666)

The default local/SSH history path now resolves the base in Vue order: the configured remote's symbolic HEAD target, its existing main/master refs, then the branch upstream. Invalid or local-only remote configuration falls back to origin. Candidates must resolve to commits; missing refs do not create a base. Explicit bases remain supported. SSH performs the resolution in the same authenticated request and returns the base in its versioned history context. All shell variables are quoted; this performs no fetch and writes no configuration.

This corrects the earlier tracker wording about a selector: ChangesPanel.vue calls branchCompare without a selected base. The branch comparison header, ahead/behind and line totals, review link and committed-on-branch file section remain separate missing behavior. This batch connects automatic base coloring in the graph; it does not certify the complete comparison panel.

Validation: 21 panel/model tests, three SSH protocol/worker tests, the disposable OpenSSH/WSL history fixture and native GPUI commit navigation passed. The SSH fixture asserts identical graphs for explicit and automatically resolved base refs, and exercises a configured remote containing a semicolon without executing it as shell syntax.

### Committed branch comparison core (b667)

The local comparison engine resolves the repository root and automatic base, pins HEAD/base object IDs, finds their merge base, and counts ahead/behind commits against those fixed IDs. It lists committed changes only, preserving rename sources, binary metadata and literal paths. The list is capped at Vue's 5,000 entries with an explicit truncation flag; malformed or incomplete file records are rejected. Diff requests must select a file from that snapshot and use its immutable merge-base/HEAD pair, including both rename paths. No branch checkout, index mutation or merge is performed.

This is backend groundwork, not a completed Changes feature: async project ownership, SSH comparison transport, both panel renderers, worktree/untracked line totals and review links remain to connect under task-98-298064. Missing comparison base and unrelated histories remain distinct outcomes.

Validation: all 24 panel/model tests passed, including real repositories with diverged branches, rename and binary changes, literal pathspecs, dirty/untracked exclusions, snapshot stability after a later commit, missing base and unrelated histories. Parser tests cover incomplete records, missing statistics and the 5,000-file limit. Strict all-target/all-feature Clippy and formatting passed. No native panel acceptance is claimed for this unconnected core.

### Asynchronous local comparison summary (b668)

The local Changes summary is now connected in GPUI and Compatibility. It shows loading, unavailable comparison, or base/ahead/behind/committed-file count. No base produces no summary. Refresh invalidates the old result and schedules the new comparison after Git status settles. The same shared state supplies both renderers.

Only one comparison worker is active. Selection and refresh generations clear displayed data, discard late replies (including A→B→A), and coalesce queued requests to the latest project/path. Cancellation is cooperative between Git commands; an already-running command retains the existing subprocess deadline. No periodic fetch/status loop is added. Closing the app cancels further commands. The committed-file section and diff opening, SSH transport, worktree/untracked totals, review links and matched Vue presentation remain unfinished.

Validation: two deterministic worker tests, the native GPUI comparison-render/Refresh-click/project-switch test and five existing SCM state tests passed (eight total). Strict all-target/all-feature Clippy and formatting passed. Compatibility consumes the same summary and compiles; matched visual acceptance remains open.

### Local committed-file section and diff navigation (b669)

Both renderers now list the read-only committed-on-branch files and can fold the section. Rows show path/status and known line counts or binary classification; hover preserves the rename source. Compatibility reuses its existing case-insensitive file filter. Empty/on-base results suppress the section; a capped result is identified. Single-click opens a preview, double-click pins it. The section has no staging, unstaging or discard action.

A click carries the comparison generation and is resolved only against that snapshot's listed files. One patch worker and one latest queued click are permitted; a newer click supersedes the old result. Refresh/project changes invalidate queued actions and reject late responses, including A→B→A. Completion rechecks the active project and directory before installing a read-only Branch diff tab keyed by immutable merge-base/HEAD IDs. Existing tab preview, deduplication and 24-tab limits apply. A dirty working file is not used as the patch source.

This does not certify all Changes behavior. Branch-section tree/list presentation, full keyboard navigation, GPUI filter controls, SSH comparison, total line counts, review links and matching Vue captures remain open.

Validation: 11 distinct tests passed: four deterministic comparison/patch worker tests, the native GPUI flow including a real file-row click and dirty-worktree exclusion, and all six Compatibility SCM tests including branch filtering and capability enforcement. Strict all-target/all-feature Clippy and formatting passed. No full Changes parity certification is claimed.

### Shared committed-file tree and settled empty state (b670)

Both renderers now use the existing SCM tree builder for committed files: compact folder chains, folder-first ordering, depth/count metadata, directory folding and flat filename/parent-hint rows from the saved view preference. Directory keys are namespaced to the branch section. Folds survive refresh within the same owner/path and reset on a different owner/path. Directory actions must refer to a directory in the current comparison, including a filtered compacted child of an otherwise folded parent.

The old ASCII/numeric filename comparator differed from Vue for accents, letter case and numeric ties with leading zeroes. SCM now uses compiled English ICU numeric collation plus the same UTF-16 lexical tie-break as JavaScript. The committed-tree/list oracle is generated from the pinned Vue source (`scripts/generate_scm_tree_oracle.mjs`, `tests/fixtures/vue_scm_tree.json`) and includes those cases, compact chains and collapsed folders.

An empty worktree no longer produces a clean/no-changes message while the branch comparison is pending. GPUI filter/view controls, complete keyboard parity and matched captures still remain under task-102-615960; SSH comparison, total counts and review links remain under task-98-298064.

Validation: 14 distinct tests passed: five comparison-state tests, one native GPUI flow with real folder/file clicks and saved list preference, and eight Compatibility SCM tests including the pinned Vue oracle, pending/settled empty states and reset behavior. The oracle generator rejects a wrong reference commit or locally modified source. Strict all-target/all-feature Clippy and formatting passed. No full Changes certification is claimed.

### Native Changes filter (b671)

GPUI now exposes the Changes filter using the shared native editable-text control. Matching trims the query and compares current paths case-insensitively for working and committed files, as the pinned ChangesPanel.vue does. Empty filtered sections disappear; a settled no-match result is distinct from a clean worktree. Section bulk mutations are hidden while filtering, matching Vue's sectionActions guard. Individual visible-file actions retain their normal checks.

Opening the filter focuses and selects its text. Escape closes it while retaining the query; the close button clears and closes it, including an empty field. Composition guards remain in the native handler. A new query scope discards the prior SCM input entity and its undo history; delayed edits/close events must match the active generation and base text. Project changes reset the filter through the existing SCM owner reset. The existing Compatibility 256-character bound is explicit; this and the header geometry still differ from Vue. Native view controls, tree keyboard navigation and matched captures remain open.

Validation: 13 distinct native tests passed (six branch-comparison tests and seven panel-query tests). The real GPUI branch flow opens the filter, enters a mixed-case query with surrounding spaces, checks the visible committed rows, preserves a closed query and rejects an old query scope. The SCM input test covers Unicode, undo, Escape, clear and stale project input; existing query tests cover composition and oversized input. Strict all-target/all-feature Clippy passed. Worktree filter geometry and full tree/list behavior still require matched acceptance.

### Native working-file tree/list (b672)

GPUI Changes now uses the same section and row builders as Compatibility for the working tree. It applies the current-path filter before grouping, retains the configured section order, separates conflicts, sorts names with the shared Vue-derived comparator, and displays compact folder chains or flat filename/parent hints. File and action identities use paths rather than mutable row offsets. The tree/list control saves the preference and updates working and committed sections together.

Folder toggles carry the SCM selection generation, re-synchronize the selected project, and require a directory present in the current unfiltered tree. Folding does not touch files or the index. Existing reset-on-owner-change behavior clears working-folder folds. Directory bulk actions, section folding, tree keyboard navigation and matched geometry still remain; this is not full Changes parity.

Validation: 14 distinct tests passed: six branch-comparison tests including the native flow with real view-toggle and working-folder clicks, and all eight Compatibility SCM tests, including the Vue tree/list oracle. The native test also checks that unknown directory keys and a previous project's generation cannot alter the active fold state. Strict all-target/all-feature Clippy, formatting and diff checks passed.

### Native section folding (b673)

The native working-file section headings now toggle their contents using the existing SCM fold state. Counts and section actions remain available while folded. The conflict, staged, unstaged and untracked sections have distinct identities. A toggle re-synchronizes the project and requires both the current selection generation and a section present in the current status. Owner changes clear the shared fold state; hidden panels and open modals reject the action. Directory actions, keyboard navigation and matched visual acceptance remain open.

Validation: six focused comparison tests passed, including the native GPUI flow with real section-heading clicks, hidden/restored contents and rejection of a previous project's section toggle. Strict all-target/all-feature Clippy, formatting and diff checks passed. This does not certify keyboard or visual parity.

### Discard request and confirmation scope (b674)

Native file-discard actions now carry the SCM selection generation, synchronize the active project before evaluation, and reject stale, hidden-panel, modal-blocked, unknown-path and incomplete-status requests before opening confirmation. The pending confirmation stores that generation. Compatibility and GPUI use the same confirmation helper, which synchronizes the project again, rejects a changed generation or active Git mutation, revalidates the selected paths against the current complete status snapshot, and only then starts the existing project-scoped discard worker. Switching projects before the next rendered status frame cannot redirect the old confirmation to a same-named file in another project.

This closes the UI request/confirmation scope gap; it does not claim to solve independent filesystem time-of-check races. Folder action UI and keyboard navigation remain open.

Validation: six distinct tests passed. A real two-repository scenario with identical filenames verifies stale request/confirmation rejection, A→B→A isolation, unknown selections, incomplete status, hidden/modal-blocked requests and a valid restore that leaves the other repository untouched. All five SCM selection/state tests also passed. Strict all-target/all-feature Clippy, formatting and diff checks passed.

### Native directory actions (b675)

Working-tree directory rows now provide stage, unstage and local discard controls from the shared row model. The folder label remains the fold target; action buttons are siblings, so activating a mutation does not toggle the folder. Filtering, incomplete status and active work suppress directory controls; incomplete status also suppresses section bulk controls.

Actions carry a project generation, directory key and operation rather than a renderer-provided file list. The handler synchronizes the project, rejects hidden/modal/filtered/busy/stale/incomplete requests, resolves the directory in the current unfiltered tree, and uses only that directory's eligible paths. Index changes use the existing local/SSH validators; local discard uses the generation-bound confirmation flow. Empty or forged directory selections cannot start work. Native keyboard navigation and matched visual acceptance remain open; this does not add SSH branch comparison or certify external SSH mutation behavior.

Validation: eight distinct tests passed. The native GPUI flow clicks directory Stage and Unstage, verifies actual index contents include only the directory's two files, then opens and cancels Discard while preserving the files. A handler test covers filtered/incomplete/forged/stale requests and exact folder confirmation paths. The five comparison-worker tests and two-repository discard-scope test remain green. Strict all-target/all-feature Clippy, formatting and diff checks passed.

### Native Changes row keyboard navigation (b676)

The GPUI list now gives each visible directory/file its own native focus handle. Arrow navigation follows rendered row order across working and committed files, excluding section headings as Vue does. A section heading can enter the list at its first row. Left/Right fold or unfold only directories; Enter/Space activate the current row, and Ctrl/Command+Enter pins file differences. Working-file single-click now previews rather than always pinning. Row focus requests autoscroll and has a theme-colored highlight. A focused list consumes ordinary typing instead of forwarding it to a terminal or commit draft.

Handles are pruned when rows disappear, cleared when the SCM owner generation changes or Changes is hidden, and keyboard actions re-synchronize and validate the current project generation before use. This is not full keyboard certification: Compatibility branch navigation, complete toolbar/mutation-button accessibility and matched visual acceptance remain open, as do SSH comparison, totals and review links.

Validation: 15 distinct tests passed: the six comparison tests including real GPUI keystrokes (directory/file order, Left/Right, Space, Enter preview, Ctrl+Enter pin and unchanged commit draft), seven native input tests, the directory-request guards and the two-repository discard confirmation test. Strict all-target/all-feature Clippy, formatting and diff checks passed. The reference row handler also bubbles Ctrl+Enter to the panel commit shortcut; this potential unintended commit was recorded for Darwin rather than reproduced in Rust.

### Compatibility committed-row keyboard navigation (b677)

Compatibility now builds one visible navigation map for working and committed rows. Section headings remain activatable but are excluded from Up/Down traversal; arrows from a heading enter the first visible row, matching Vue's data-scm-row query. Left/Right only fold/unfold directories, without the former parent/child jumps. Arrow repeats are accepted. Enter/Space activate the focused row; Ctrl/Command+Enter pins a file difference, while Ctrl+Space remains a preview.

Committed-row identities include the comparison generation and path. Directory/file clicks join the list's focus owner; selected committed rows request scrolling into view. Fold/open actions retain their generation, and committed-file opening rejects busy state or missing diff permission. The commit composer continues to consume its shortcut only while its own input is focused. Complete Tab accessibility of the toolbar and mutation controls, matched visual acceptance and broader Comparison/SSH gaps remain open under task-109-819103 and its parent cards.

Validation: all nine SCM panel tests passed. The new event-driven Compatibility test traverses working and committed sections, exercises held-arrow repeat, verifies Enter/Space versus Ctrl/Command+Enter intent, rejects capability/busy openings, checks a refreshed comparison generation and external-focus isolation, and preserves the commit draft. Existing disabled/unfocused/popup guards now use Enter because Right intentionally no longer toggles a section. The Vue tree/list oracle and parser/capability tests remain green. Strict all-target/all-feature Clippy, formatting and diff checks passed.

### Native Changes control keyboard traversal (b678)

The native Changes toolbar, view/filter controls, commit button and file/folder/group mutation controls now register real GPUI tab stops. Tab/Shift+Tab follows rendered control order; Enter/Space activates once, and held activation events are consumed without repeating the action. Row arrows remain separate from the button traversal. Discard precedes index controls, matching the Vue source order. Focused controls request scrolling into view and use the current theme highlight.

Native commit and filter fields retain composition and owner-scope checks. The multiline commit field binds scoped traversal actions so its default Tab insertion cannot consume navigation or alter the draft. Tab updates both native focus and the root input target so the following render does not steal focus back. Keyboard mutations return focus to Refresh before their original control can disappear; successful commit submission and closing the filter similarly retain a stable target. Existing project-generation, modal, busy and mutation validations remain in the dispatch path.

History-control traversal, complete Compatibility button acceptance and matched visual verification remain open under task-109-819103. This batch does not certify global keyboard or Git parity.

Validation: 19 distinct Rust tests passed: six comparison tests, seven native query tests, four commit-input tests and the directory/discard scope guards. The native event flow exercises view/filter controls, directory stage/unstage with real index checks and discard cancellation. The real-hook test traverses from the draft to Commit and back, rejects held activation, preserves a refused draft, then creates exactly one successful commit with the expected message. Composition remains focused on Tab/Shift+Tab. Three report-accounting tests also passed.

Strict all-target/all-feature Clippy, formatting and diff checks passed.

### Native history controls and preview intent (b679)

The history toggle, refresh button, commits and expanded files now participate in native Tab/Shift+Tab order. Enter/Space activates them, and held activation events do not repeat the action. These controls remain outside Changes row-arrow traversal, matching the Vue history's ordinary buttons. Stable control identities use commit hashes and file paths instead of display offsets; focus requests scrolling into view. Pointer and keyboard activation both check the current SCM project generation.

The reference ScmHistoryPanel opens a changed file as a preview on click and pins it on double-click. Native history previously pinned every click. It now previews on keyboard activation and single-click, and pins only on double-click. The existing project-bound cache and diff routes still validate the commit file before opening.

This does not close all history parity. The 96–520 px resizer (including its keyboard controls and 33vh cap), loading/empty/error/retry presentation, refs help, detailed hover and matched visual acceptance remain open. These missing controls are tracked separately rather than counted as implemented by the keyboard work.

Validation: five distinct native event tests passed. The new two-commit repository scenario covers toggle/refresh Tab order, Enter expansion, ignored held activation, traversal into changed files, keyboard and single-click previews, double-click pinning, backward traversal, collapsing/reopening and project-generation invalidation. The complete Changes keyboard flow and commit links from chat, local terminal and a synthetic remote terminal remain green.

Strict all-target/all-feature Clippy, formatting and diff checks passed.

### Background history reads and request-scoped errors (b680)

Local log and commit-file reads now share the existing serialized history worker with SSH. The UI enqueues work and polling applies the tagged result; it no longer runs local history commands inside render/action paths. A project or checkout refresh invalidates the previous epoch, coalesces duplicate requests and rejects delayed replies. The captured source is either a local directory or the selected SSH connection; an unavailable SSH source cannot fall back to a local path.

Errors carry their originating request, so a file-list failure appears under its commit instead of replacing the whole history. Both renderers show initial loading, empty history, history errors with Retry, file loading, file errors and empty file changes. A failed log refresh retains the previous page; a failed file request can be retried by folding/reopening that commit. Native Retry returns focus to the stable history-refresh control. Local unborn branches are recognized as valid empty history; other repository failures are no longer silently converted to an empty page.

The resizer and refs help remain open in task-114-539095. A separate gap remains in the pre-existing local commit-file reader: it still needs the NUL-framed rename/first-parent/statistics behavior already present in the SSH reader. No complete history or visual-parity certification is claimed.

Validation: 15 focused Rust tests passed. Native event tests exercise recovery after broken repository metadata and a missing commit object, stable Retry focus, keyboard/pointer navigation and preview/pin intent. Chat/local/synthetic-remote terminal commit links and branch comparison remain green. Compatibility tests click Retry in both languages after an initial failure and after a previously loaded empty page. Two real-SSH integration cases remain ignored because they require the dedicated SSH fixture.

Strict all-target/all-feature Clippy, formatting, diff checks and three report-accounting tests passed.

### History resize controls and reference help (b681)

The local/SSH history panels in both renderers retain a shared per-application history height across project changes and collapse/reopen. The initial requested height is 256 px, clamped to 96–520 px. The visible list uses min(requested height, 33% of the window); shrinking the window does not overwrite the request. The top grip grows the list when dragged upwards, tracking the original pointer/height even after hitting a bound. Up/Down change 16 px, Shift changes 32 px, Home selects 96 and End selects 520. The native grip rejects a stale project generation and joins Tab traversal; both renderers expose accessible splitter bounds and a visible focus indication. Compatibility locks vertical arrows to the focused grip so ordinary widget navigation cannot steal focus between resize commands; Tab remains available.

The reference-help button explains that branch and tag names mark exact commits, with localized hover text and an accessible description. Activating it does not fold history. Complete visual acceptance, detailed ref chips/hover parity and the local commit-file parser remain separate gaps.

Validation: 14 focused Rust tests passed. The native real-Git event flow covers the grip, all keyboard steps/bounds, actual 33vh body size, pointer drag/release, Tab through reference help, collapse/reopen persistence and stale-project rejection, while retaining error/retry and preview/pin checks. Compatibility covers accessible bounds, arrows/Home/End, pointer reversal after hitting a bound and session height. Four native link/refresh regressions and the remaining history/model tests pass. A two-job link attempt exhausted available memory; the successful builds ran serially without closing user applications.

Strict all-target/all-feature Clippy, formatting, diff checks and three report-accounting tests passed.

### Local commit files and immutable first-parent diffs (b682)

The local reader now follows the reference scmCommitFiles range: full commit identity is checked with rev-list; merges compare their first parent against the commit, and initial commits use --root. Name/status and numstat reads use NUL records, rename detection and bounded safe Git commands. Leading spaces, tabs and newlines remain part of the path. Rename/copy sources and addition/deletion counts reach the existing UI labels; binary counts remain unavailable rather than invented. Malformed, incomplete, duplicate or unmatched records fail explicitly. No arbitrary 5,000-file truncation is inherited from the separate branch-comparison parser.

Opening a local history file now uses that same range, both rename paths and literal pathspecs, with external diff and textconv disabled. The worker resolves the repository root before constructing the diff document, so a project opened in a subfolder does not fabricate a nested file path. This does not certify all history layout, badges, hover metadata or global Git parity.

Validation: 15 focused Rust tests passed. Real Git fixtures cover leading-space/literal-bracket names, rename source/destination and zero counts, binary counts, root and empty commits, first-parent merges, literal diff selection from a subfolder and external-diff suppression. Parser tests preserve tab/newline names and reject incomplete, duplicate, traversal and inconsistent records. The native event flow opens the project as a subfolder and checks the real diff-document path and line counts; keyboard, error/retry, preview/pin, chat/terminal links and synthetic remote/guest routing remain green. Two dedicated real-SSH integration cases remain ignored.

Strict all-target/all-feature Clippy, formatting, diff checks and three report-accounting tests passed.

### Named-reference badges (b683)

History rows retain typed full reference identities before shortening the legacy text fields. Badges carry their category and current/upstream/base color independently of the commit lane. The Vue deduplication rule removes a single matching remote alias only when its name is unambiguous; multiple remotes, nested names and the comparison base remain. Tags sharing a branch name keep a distinct identity. Both renderers show the first two badges, cap each label at 128 px and reveal the full name/category on hover; further refs appear as +N with their names on hover. Native badges follow the subject instead of prefixing it with bracketed text.

Validation: 70 selected history tests pass (59 native/application and 11 integration/UI); one real-SSH case remains ignored. The new Compatibility event test checks bounded labels, the hidden counter and badge clicks; the native history event test checks two badges and overflow at the real rendered bounds while retaining navigation, retry and preview/pin coverage. Identity/category/color and ambiguity/base preservation cases pass, and the pinned Vue deduplication function gives matching outputs. Detailed commit-hover content and complete visual parity remain separate acceptance gaps.

Strict all-target/all-feature Clippy, formatting, diff checks and three report-accounting tests pass. Clippy requested an equivalent early-return simplification after the functional test run.

### Isolated history captures and Compatibility dock (b684)

`tests/fixtures/history_visual.json` supplies the same three commits and full references to the actual pinned Vue component and both Rust renderers. `scripts/capture-history-vue.mjs` serves the unmodified reference component in an isolated, hidden Electron profile and records badge names, titles, widths and overflow. `scripts/capture-history.ps1` uses isolated application data directories for both Rust renderers. It requires a build with `visual-test`; no personal profiles or projects are used. The native fixture bypasses environment discovery and first-workspace shells.

The initial Compatibility capture exposed a composition bug: the changes panel's non-shrinking scroll area consumed all remaining height before the history section rendered. The changes area now receives a bounded allocation that reserves the history header and requested body height. A full-panel regression test checks history visibility at two viewport heights. This is a Rust-only defect; the pinned Vue history was visible.

The real Windows executable also exposed a stack overflow while rendering the populated native panel, despite a passing test-thread scenario. Inspecting its PE header showed the MSVC 1 MiB default. The exact same binary succeeded after changing only the stack reserve in a disposable diagnostic copy. `build.rs` now asks the linker to reserve 8 MiB for the Windows MSVC desktop executable; final validation uses a normally rebuilt executable, not the diagnostic copy. This reserves address space without eagerly committing the entire stack.

The native screenshot also exposed unnecessary short hashes and missing expand chevrons on ordinary rows. Those rows now show chevrons, 12 px subject text and Vue row padding; requested out-of-page commits retain their short hash. Header styling, Compatibility chevrons, detailed commit hover and whole-panel visual parity still require work.

Final captures succeeded from the normally linked executable in `C:/Tessel-startup-qa/history-captures/41fed97777c6428b884aca651a4e88ff/` (GPUI and Compatibility), compared with the pinned Vue capture in `history-vue-9VfBIX/`. PE inspection confirmed 8,388,608 bytes of stack reserve. Vue recorded four visible reference badges across three commits, a 128 px long-name limit, category-bearing titles and +1/other overflow. Rust captures show matching named refs, colors and overflow; ordinary GPUI rows now have chevrons. Compatibility history is visible but its subject buttons still center shorter text, and its row chevrons/header styles remain to be ported. These are explicitly not full visual parity captures.

The full-panel Compatibility regression at 800 and 500 px and the final native keyboard/pointer event regression pass. Formatting, diff checks and three report-accounting tests pass. Strict all-target/all-feature Clippy passes. This fixture does not certify complete Git parity.

### History header and Compatibility row alignment (b685)

Both history headers now use the reference Commits label and adjacent count, with help/refresh icon controls. The native header is 28 px tall and no longer draws the large bordered card. Compatibility replaces the text Refresh button with a labeled vector icon and gives short subjects a left-aligned layout instead of centering them in their available width. Rows have expansion chevrons; requested outside commits keep their short hash.

The Compatibility regression now checks actual subject position, header text, accessible help/refresh names, badge overflow and refresh/click dispatch. The existing native event regression covers Tab traversal across the header controls. Thirteen focused tests pass: eleven history integration cases, native keyboard/pointer navigation, and full-panel Compatibility visibility at two heights. Fresh screenshots of both rebuilt renderers in `C:/Tessel-startup-qa/history-captures/b3abd9bd74004e198a3a313f2b5c70d1/` were inspected: the compact headers, left-aligned subjects and expansion chevrons are visible. Three report-accounting tests and formatting pass. Strict all-target/all-feature Clippy and diff checks pass.

Detailed commit hover remains open: it must reuse Timeline presentation while adding scoped metadata/statistics transport for local and SSH history. Its full date/email, statistics, copy/open actions and GitHub link must not be represented as completed by a plain text tooltip.

### Commit hover metadata transport (b686)

Local and SSH history hover requests now load immutable metadata and aggregate change counts through the existing serialized worker. Cache entries distinguish pending, successful and failed reads. Duplicate requests are coalesced, project/checkout changes clear the cache and advance the worker epoch, and hover actions accept only a commit in the current visible page. GPUI snapshots and Compatibility expose the same cached data.

Metadata uses five NUL-framed fields (full object id, author, email, Unix seconds and message). The identity must match the requested full hash; incomplete fields, invalid timestamps and malformed statistics fail closed. Statistics use `show --numstat -z`, preserving the reference `show --shortstat` merge semantics instead of incorrectly reusing the first-parent file list. Binary files count as changed files without invented line counts. Rename records consume both names. External diff and text conversion are disabled.

Thirteen focused tests pass: six worker cases, application cache invalidation, native navigation, authenticated isolated SSH, three local Git cases and Compatibility controls. Three report-accounting tests, formatting and diff checks pass. Strict all-target/all-feature Clippy passes. The current presentation remains a text tooltip; the full Timeline card, GitHub origin link, live tooltip refresh, relative/local date formatting, copy/open actions and exact hover timing remain open. The opt-in SSH fixture has been extended to compare metadata and aggregate counts for root, multiline-message and merge commits over an authenticated, isolated connection. This extended SSH test passed with temporary fixture keys and home directory; it uses no saved personal host or credentials. Local statistics match the reference shortstat output, including merge commits. Strict all-target/all-feature Clippy passes.

### Interactive native commit hover (b687)

GPUI history now reuses Timeline's actual hover renderer and its author identicon, mail link, relative/full local date, formatted message and statistics. The card observes its owner, so a pending request can update without a second pointer entry. Loading, failed and obsolete selections have explicit states. Copy-hash, open-commit, inline links and GitHub actions recheck the originating SCM selection. Opening a history commit selects and expands it without toggling an already open commit closed; file Timeline retains its existing file-open action.

The local and SSH metadata readers also load origin and retain only a normalized public GitHub repository URL. URL user information is never retained in the cache or included in an outgoing link. The existing Timeline URL validation is shared with this path.

Twenty-five focused tests pass: the native hover updates and copies/opens correctly, all 17 Timeline regressions pass, six worker cases pass, and the authenticated SSH fixture validates the origin/metadata framing. Strict all-target/all-feature Clippy, formatting, diff checks and three report-accounting tests pass. Compatibility's interactive card, exact Vue hover timing/positioning and matching screenshots remain open; this is not complete history parity.

### Interactive Compatibility commit hover (b688)

Compatibility history now renders the shared file Timeline details card instead of a plain-text tooltip. The shared renderer emits an explicit commit-open or existing Timeline route action; the caller retains the correct file/history destination. Author, identicon, date, formatted message, statistics, copy-hash and GitHub controls are reused rather than independently reimplemented. Pending and failed metadata have explicit tooltip states; completed data is read on the next frame while the pointer remains still.

The full-panel test passes. It drives the actual Changes panel, first with pending metadata, then a completed card at the same pointer position, and activates its real copy/open controls. Exact reference hover timing, placement and matched screenshots remain open; both interactive implementations alone do not certify full Git parity.

31 focused tests pass: the new Compatibility hover test, 17 Timeline regressions, native hover, full-panel dock visibility and 11 history integration cases. An equivalent nested-if cleanup followed the functional run. Formatting, diff checks and three report-accounting tests pass; strict all-target/all-feature Clippy passes.


### Native hover activation and reference measurements (b689)

Native history now starts its scoped metadata request when the hover actually opens, after the framework's 500 ms show delay. Brief pointer passes no longer enqueue Git/SSH metadata reads. The request still rechecks the originating SCM generation before dispatch. Native Timeline/history cards use a 500 px maximum width, 12/10 px horizontal/vertical padding, 6 px corners and 12.5/18.75 px font/line height, taken from the pinned Vue stylesheet.

The isolated reference capture accepts `--hover`, renders the unmodified Vue component in a 1280 × 800 viewport with a right-hand 330 px panel, and records `hover-report.json` and `vue-hover.png`. The synthetic fixture timestamp is converted from Rust seconds to Vue milliseconds. The harness waits for the entry animation before measuring geometry; it checks delayed appearance, persistence over the card, leave grace, hiding and quick reentry. It uses dispatched DOM enter/leave events, not an OS pointer, and no personal profile or external network.

Reference run `C:/Tessel-startup-qa/history-captures/history-vue-r7H06I` passed all five lifecycle observations and left-of-row placement (8 px gap, within the reference's integer offsetWidth rounding). The report measured the card at x=538, y=24 for a row starting at x=950, y=28; width 403.65625 px, height 188.125 px. The ordinary three-row capture also passed in `history-vue-H74dkI`.

Remaining: GPUI's standard tooltip still follows the pointer and uses a 500 ms hide delay; Vue anchors beside the row and uses 150 ms hide plus a 200 ms quick-reentry window. Compatibility timing/placement, borders/shadow/background, selectable text, and matched Rust hover captures remain unverified or different. This batch does not close full hover parity.

Validation: 18 focused tests pass (native delayed metadata/live update/copy/open and all 17 Timeline regressions). Strict all-target/all-feature Clippy passes; formatting and report checks pass.


### Row-anchored native history cards (b690)

Native project-history cards now use an application-owned overlay instead of GPUI's generic pointer tooltip. The row records its layout bounds and the card measures its actual content before deferred drawing. Placement follows Vue's right-side preference, 8 px side gap, left fallback, and 4 px viewport inset. Loading-to-ready changes can resize and reposition the card without pointer movement.

One controller is shared by the history rows: 500 ms initial entry, immediate entry while another card is visible or within 200 ms of hiding, and 150 ms leave grace. Entering the card cancels hiding. Clicking the row or opening its commit dismisses the card; copying remains available without dismissal. Project/generation changes, closing history or the panel, switching tabs and opening a modal invalidate its timers and visible card. Metadata is still loaded only when the card opens and its originating SCM scope is current.

23 distinct focused tests pass: eight hover cases and 17 Timeline regressions, with two cases common to both filters. The native pointer test verifies the actual 8 px side gap, 100 ms persistence followed by hiding after 170 ms, immediate reentry, staying over the card for 220 ms, live metadata updates and copy/open controls. Controller tests cover right/left/clamped placement, cancelled brief entry, immediate row switching, expiration of quick reentry and project-change cancellation. Strict all-target/all-feature Clippy, formatting, diff and report-accounting checks pass. Compatibility and file Timeline still use their existing tooltip placement; styling, selectable text and matched native runtime captures remain separate acceptance gaps. This is not complete hover or Git parity.


### Compatibility row-anchored history cards (b691)

Compatibility history now uses a dedicated row/card lifecycle and floating area, rather than egui's generic subject tooltip. The whole commit row is the anchor. Metadata reads begin only when the card opens. The controller follows the 500 ms entry, 150 ms leave and 200 ms quick-reentry intervals; switching between visible cards is immediate. A click dismissal does not reopen the card while the pointer remains on the same row. The original interactive Timeline content still supplies author, message, statistics and actions.

Cache resets also reset hover state. The Compatibility update path clears it when Changes is hidden or another modal is active; closing the history section resets it too. The card clamps its top edge against the viewport and chooses the right or left side using its measured size, following the reference algorithm. Oversized content is still a separate visual acceptance case. Text labels in the floating area are selectable. 37 distinct tests pass: 11 hover tests, 17 Timeline regressions and 14 history integration tests, with five repeated cases across suites. The full-panel case covers deferred reads, actual row/card geometry, hide/reentry, persistence, live updates and copy/open; pure cases cover timing, bounds and movement during the delay. Strict all-target/all-feature Clippy, formatting, diff and report-accounting checks pass. Complete styling and matching runtime captures remain open.

The measured area currently requests a subsequent repaint when ready metadata changes its size. Matching runtime captures must still assess that resize/reposition transition; static geometry tests alone do not certify a flicker-free visual match.

### Shared history hover capture and presentation (b692)

The Vue and Rust capture harnesses now use the same synthetic author, message, statistics and GitHub origin. Rust hover capture drives a logical pointer in isolated hidden windows and writes row/card geometry alongside screenshots. It does not move the desktop pointer or reuse a personal profile.

Initial inspected artifacts: Vue `history-vue-k6T6aT/vue-hover.png`; Rust `dff41685014b4e54851afb02fb9a3a42/{gpui,compat}.png`, under `C:/Tessel-startup-qa/history-captures/`. Both Rust cards preserve the 8 px left gap. These are ready-state captures, not loading-to-ready transition acceptance. GPUI's full-window viewport differs from Vue's, so this is not a matched full-window certification.

The comparison identified overly light GPUI background, weak Compatibility contrast, oversized author icons, missing separators and differing command icons/spacing. Background, contrast, avatar size and section separators are corrected in this batch. Command icon parity, exact wrapping/spacing, shadow/blur, resizing and file Timeline placement remain open. The pinned Vue CSS explicitly hides `.timeline-hover-pointer`; a triangle is not a missing feature.

Validation: 26 distinct tests pass (11 hover and 17 Timeline cases, two repeated). Strict all-target/all-feature Clippy and the final all-feature binary build pass. Rebuilt captures under `C:/Tessel-startup-qa/history-captures/195ebc0136ce4ee493ffc284c4f8245d/` were inspected: GPUI card 404 x 193.5, Compatibility 500 x 165 logical pixels, both 8 px left of their row. The synthetic directory is intentionally not a Git repository; its unrelated comparison error is not history fixture data. These captures do not certify full-window or complete card parity. Formatting, diff checks and three report-accounting tests pass.

### Commit card command icons (b693)

Both renderers now use the bundled, unmodified Codicon font for history, commit, copy and GitHub. Compatibility installs the named icon family without replacing the user's other fonts and requests another frame before drawing an unavailable glyph. The copy action has an accessible button name and uses a 14 px glyph rather than a long text button. The existing live-card regression now locates and clicks the actual copy glyph, then checks the full hash in clipboard output. GitHub retains its text label with an icon and vertical separator; the hash and commit icon open the same selected commit.

The date icon follows the author comma. Scope guards remain unchanged. Exact spacing, shadow/blur, dynamic resize and file Timeline placement are still open. 26 distinct tests pass (11 hover and 17 Timeline, two repeated). Strict all-target/all-feature Clippy, final binary build, formatting, diff and three report-accounting tests pass. Captures `C:/Tessel-startup-qa/history-captures/bb8f9e693bc54317be9406392b42a04e/{gpui,compat}.png` were inspected: all four Codicons are visible with no missing glyph, the copy control has no long text label, and the vertical separator precedes GitHub. Native command hover help remains open.

### Card message grouping, command help and resize regression (b694)

The pinned `timeline.js::messageBlocks` groups consecutive bullet items, including across blank lines, into one list. Both Rust renderers now share the same block-boundary calculation, apply 8 px between paragraphs/list blocks and omit that margin between items. GPUI offers localized hover help on open/copy/GitHub commands and applies the reference outer/inset shadow and 40 px backdrop filter. Compatibility applies the outer shadow; its backdrop blur and inset highlight remain open.

The live-card tests now record the loading card bounds and require completed metadata to increase its height while preserving the existing row-anchor assertion. This checks settled resize behavior; it does not prove absence of an intermediate frame shift in Compatibility. Full visual parity, detailed line wrapping and file Timeline placement remain open. 27 distinct tests pass (11 hover and 18 Timeline cases, two repeated). Strict all-target/all-feature Clippy and the final binary build pass. Captures in `C:/Tessel-startup-qa/history-captures/62e6006ce4df46e7b7768c0be6d6b432/` were inspected: grouped bullets and shadows are visible, GPUI card 404 x 185.5 and Compatibility 500 x 191 logical pixels, both 8 px left of the row. The Vue fixture card was 403.65625 x 188.125; these measurements do not certify exact visual parity. Command help is wired but its own popup still needs a runtime capture. Formatting, diff and three report-accounting checks pass.

### Same-frame Compatibility resize placement (b695)

History hover requests a discarded sizing pass only when the measured card requires a different position. The next bounded egui pass uses that size before presentation. Card navigation results from discarded passes are not dispatched; a settled card uses one pass. If an integration exhausts its pass budget, the existing next-frame repaint remains as a fallback.

The new regression grows a small right-side card near the bottom edge into a larger left-side card, checks viewport clamping in the presented frame, verifies a single dispatched action, and requires one pass once stable. The application-level regression now validates completed metadata on the first presented frame rather than allowing an extra frame. 12 hover tests pass, including the new presented-frame regression and the tightened full-application check. Strict all-target/all-feature Clippy, formatting, diff and three report-accounting checks pass. This verifies egui layout output directly; no new static capture is claimed for this behavioral change.

### File Timeline row-anchored cards and scoped actions (b696)

GPUI and Compatibility file Timeline now reuse their history hover controllers instead of generic engine tooltips: 500 ms entry, 150 ms leave grace and 200 ms quick reentry, measured row anchoring and interactive card retention. Metadata/statistics are requested only when a card opens. Opening a row or commit dismisses its card.

Each Timeline snapshot carries project, file and worker revision. GPUI synchronizes its independent Timeline hover entity with this identity and clears it when hidden or covered by a modal. Copy, open-commit, mail and web routes reject obsolete identities; the prior file target unconditionally returned true. Compatibility keeps independent hover state and clears it when the scope changes or its panel is unavailable.

Regression coverage adds scoped refresh/visibility/file/project refusal and Compatibility pointer timing/anchor/persistence plus pending-timer invalidation. Existing native pinned/unpinned file-diff scenarios now assert deferred opening and the 8 px row gap before exercising actual copy and open controls. 20 Timeline tests and 14 hover tests pass (30 distinct cases). Strict all-target/all-feature Clippy, formatting, diff and three report-accounting checks pass. No new static capture is claimed for this behavioral batch; full visual comparison remains open.

### Compatibility Timeline sizing (b697)

The reference ExplorerTimeline uses a saved body height (default 220, bounds 44–2000) plus a 28 px header; paneResize bounds dragging by the available explorer room. Compatibility previously used a non-resizable panel and a hardcoded 160 px scroll area. It now provides a top divider, retains the existing explorer_timeline_height preference, commits it on pointer release, and sizes scrolling from available content space. Viewport shrinking does not replace the preference. Exact header layout and folder-folded fill mode remain open; this change does not certify those behaviors.

A pointer-driven regression covers upward drag, one release commit, no repeated saves, viewport constraints and state recreation. 21 Timeline tests pass. Strict all-target/all-feature Clippy, formatting, diff and three report-accounting checks pass. This is behavioral layout evidence, not a matched visual capture.

### Compact Compatibility Timeline header (b698)

The reference ExplorerTimeline places its title, filename description, pin, refresh and filter controls on one 28 px header row. Compatibility previously allocated three separate control rows, consuming most of a small pane. It now reserves fixed command cells, truncates the filename in the remaining space, and uses the pinned reference Codicon glyphs. Pin/refresh are disabled without a file; command clicks do not collapse the section. Filename/title clicks toggle it, as in Vue. Buttons retain localized accessibility names and hover help.

A rendered pointer test checks a long filename, aligned command bounds, space for the first history row, pin/refresh actions, filter opening and source selection, and section toggling. 22 Timeline and 14 hover tests pass (32 distinct cases). The fresh-context test first caught use of the icon font before registration; blank command cells now avoid that access until the font is ready. Strict all-target/all-feature Clippy, formatting, diff and three report-accounting checks pass. Folder-folded fill mode and matched captures remain open.

### Compatibility folded-folder fill mode (b699)

ExplorerPanel passes fill to both Outline and Timeline when the folder is folded. Compatibility now exposes a clickable folder heading and persists explorer_folder_shown. Folded lists clear their stale hit rectangles. Open lower sections split the remaining body space equally; a single expanded section receives it all. Closed headers remain available. Timeline hides its resize divider in fill mode and never replaces either saved height. Outline scrolling receives the available body height instead of a fixed 160 px cap while filling.

The full explorer pointer regression folds the project, opens Outline, reopens the project, checks Timeline geometry and verifies non-default heights (Timeline 280, Outline 160) and the folded preference on disk, then closes the profile owner before a real workspace reload. The Outline header retains its chevron and one accessible interactive header; the new flow clicks the chevron and the existing selection regression clicks the title. The existing Outline selection and explorer action tests are regression gates. Validation passes: 26 Compatibility tests (one unrelated WebView2 HTML test ignored), 22 Timeline tests, 17 standalone explorer tests and 24 standalone panel tests, with repeated cases across suites. Strict all-target/all-feature Clippy, formatting, diff and three report-accounting checks pass. Matched captures remain open.
