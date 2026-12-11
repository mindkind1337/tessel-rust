# Conversion de Tessel en Rust

Suivi du 2026-12-11 · Début le 2 novembre 2026.

| Indicateur | Progression |
|---|---|
| Cartes clôturées dans le tableau de Hopper | 312/369 (84.6 %) |
| Domaines avec un premier inventaire de scénarios | 20/20 (100 %) |
| Parcours inventoriés avec parité vérifiée | 25/204 (12.3%) |
| Écrans comparés à taille égale (Vue et GPUI) | 5/5 (100 %) |
| Écrans entièrement validés | 0/5 (0 %) |
| Conversion complète et identique à Vue | Pourcentage global en attente de l’inventaire exhaustif |

Les cartes varient en taille et comprennent des travaux de suivi. Le taux de clôture mesure le tableau. Le pourcentage de parité dépend des scénarios vérifiés dans les deux versions.

## Jalons

| Livrable | Cible | État |
|---|---|---|
| Establish project dashboard, source baseline and acceptance gates | 2026-11-28 | Terminé |
| Finish structured SSH forms in GPUI and Compatibility | 2026-11-29 | En retard |
| Audit the 20 domains into an exhaustive reference-scenario backlog | 2026-11-30 | En retard |
| First comparable visual/runtime acceptance report | 2026-12-02 | En retard |
| Close all parity gaps and deliver verified release | À estimer | À faire |

## Dernière livraison

Compatibility supports folding the project folder and filling its free room with the expanded Outline and Timeline sections while preserving saved pane heights.

Passing suites: 26 Compatibility cases (one unrelated WebView2 HTML case ignored), 22 Timeline cases, 17 standalone explorer cases and 24 standalone panel cases. Counts are per suite and include repeated cases. The strengthened persistence test reads saved non-default heights, closes the profile owner before reopening, and checks the Outline chevron; the title-selection regression also passes. Final strict all-target/all-feature Clippy, formatting, diff and three report-accounting checks pass.

## Travail ouvert

57 cartes ouvertes au relevé. La colonne indique la dernière étape enregistrée. Les cartes sans sous-étapes mesurées gardent leur état qualitatif.

| Carte | Tâche | Progression |
|---|---|---|
| task-5-152357 | Relecture (bugs) de la détection des sous-agents (Antigravity, Gemini, Copilot, Kimi, Cursor), commit 59635467 (worktree t2-subagents) | À faire |
| task-21-874422 | Rust completion: collaborative sharing, other chat providers, packaging, EN/FR and accessibility | À faire |
| task-4-565820 | Fermer les courses Live Share Git sur attributs/index : instantané d’attributs et transaction index avant stage/discard/commit | À faire |
| task-11-60913 | Fermer la course canonicalize→open Live Share : accès par descripteur/handle et refus des substitutions de dossiers | À faire |
| task-25-653849 | Isoler les fixtures Live Share parallèles des quotas globaux de mutations | À faire |
| task-145-123205 | Parité du navigateur latéral : raccorder les commandes de capture et du coffre avec leurs états d’accès, puis comparer les rangées d’outils à Vue | À faire |
| task-255-765278 | Aperçu Markdown SSH et Live Share : charger les images relatives depuis le projet distant et vérifier l’isolation des fichiers locaux | À faire |
| task-2-534720 | Terminer le travail Rust de Franklin : vérifier les raccordements réels et corriger les écarts SSH et sécurité avec tests | En cours |
| task-3-586889 | Afficher les dates et l’affectation des cartes dans GPUI et Compatibility, avec contrôles natifs et tests | En cours |
| task-8-15747 | Relire et intégrer les dialogues de Franklin : bornes réseau, coffre Linear et raccordements UI | En cours |
| task-14-420629 | Livrer réellement la consigne initiale des workers aux agents natifs et CLI avant finalisation NewTask | En cours |
| task-2-368688 | Raccorder les outils équipe aux agents CLI et au chat Claude sans hériter d'autorité ni secrets hôte | En cours |
| task-1-302997 | MCP Claude : connexion locale par lancement, annulation du démarrage et environnement isolé | En cours |
| task-5-300673 | Aligner les noms et arguments des outils de tableau d’équipe Rust sur Tessel Vue | En cours |
| task-8-324148 | Aligner team_task_done et les décisions de cartes avec rapports, fichiers et notifications Vue | En cours |
| task-1-9494 | Copies Git : aligner la résolution des références et commits épinglés sur worktreeCreate Vue, y compris les références hexadécimales ambiguës | En cours |
| task-1-28551 | Linear : invalider le lancement privé quand le worker échoue pour ignorer les callbacks après réouverture | En cours |
| task-8-346191 | Raccorder la taille de police indépendante de l’éditeur Rust | En cours |
| task-9-869632 | Préserver les tableaux Word et ODT dans l’aperçu Rust | En cours |
| task-10-823785 | Afficher le dossier retrouvé dans la liste GPUI | En cours |
| task-23-802985 | Raccorder les aperçus bureautiques aux documents invités | En cours |
| task-3-19649 | Reproduire les profils SSH structurés Vue : validation, transports et formulaires | En cours |
| task-12-685389 | M3 — Auditer les 20 domaines et établir les scénarios de parité complets (cible 30 novembre) | En cours |
| task-13-672313 | M4 — Comparaisons visuelles et runtime Vue/Rust : shell, réglages, Files, terminal, navigateur (cible 2 décembre) | En cours |
| task-93-856985 | Produire la première comparaison du shell sur profils isolés | En cours |
| task-106-358546 | Premier lancement Rust : espace sans dossier et grille de six terminaux comme Vue | En cours |
| task-140-973807 | Capturer la fenêtre Rust avec la barre de navigation et le contenu WebView2 du même document local | En cours |
| task-163-448570 | Porter le signal de limite d’utilisation vers les cartes En cours et le relais de tâche vers un agent disponible (P10-14) | En cours |
| task-212-935354 | Rejouer la coupure SSH depuis le bureau GPUI Windows empaqueté et comparer les deux modes (SSH-11) | En cours |
| task-240-595984 | Comparer la visionneuse d’images Vue et Rust, dimensions, taille réelle, Échap et ouverture externe (P15-09) | En cours |
| task-261-770301 | Récupérer et afficher les images de chat référencées sur SSH avec le transport de l’hôte, puis vérifier leur ouverture et leur enregistrement | En cours |
| task-264-257532 | P04-06 — conserver l’identité du projet SSH et le dossier choisi depuis Ajouter un projet pour les fichiers, le terminal et le chat | En cours |
| task-273-443515 | Ouvrir le commit cité dans une conversation ou un terminal dans le bon projet, y compris un commit hors des 50 récents ou d’une autre branche | En cours |
| task-98-298064 | Porter le résumé de comparaison Vue et la section des fichiers déjà commités sur la branche, avec ouverture des différences | En cours |
| task-102-615960 | Aligner la section Git commitée sur Vue : arborescence/liste, filtre GPUI, navigation clavier et état vide après la fin de comparaison | En cours |
| task-109-819103 | Compléter l’accès clavier des barres et boutons de mutation Git, aligner Compatibility et comparer les captures/focus Vue–Rust | En cours |
| task-125-728076 | Aligner les styles d’en-tête et les lignes Compatibility de l’historique (chevrons, texte aligné à gauche), puis porter le survol détaillé des commits Vue | En cours |
| task-132-651724 | Comparer et aligner le placement et la temporisation des survols Git avec la référence Vue | En cours |
| task-139-642387 | Aligner la présentation des cartes de survol Git Rust sur la référence Vue | En cours |
| task-8-306115 | Aligner l’en-tête compact et le mode remplissage de la Timeline Compatibility sur Vue, puis capturer le rendu | En cours |
| task-2-428976 | Compléter les aperçus PDF/images distants dans GPUI avec les mêmes octets originaux et contrôles de pages que la vue locale | En revue |
| task-6-256737 | Raccorder les aperçus Office distants GPUI et leurs états chargement/erreur, avec rafraîchissement asynchrone | En revue |
| task-8-268913 | Corriger les tableaux GPUI coupés silencieusement à 400 lignes et 32 colonnes : affichage virtualisé et défilement horizontal | En revue |
| task-18-224591 | Raccorder de vrais champs GPUI aux noms et au texte distant : curseur, sélection, copier-coller, annuler et composition IME, sans édition d'une ancienne cible | En revue |
| task-22-426691 | Raccorder la saisie native de l'éditeur local en conservant coloration, numéros de ligne et protections lecture seule | En revue |
| task-33-604122 | Raccorder Tab/Maj+Tab et indentation multiligne de l'éditeur natif, avec détection d'indentation et annulation | En revue |
| task-37-799362 | Auditer et raccorder le champ de message natif des chats GPUI avec sélection, curseur et envoi sûr | En revue |
| task-43-476344 | Raccorder les réponses libres aux questions d’agent aux champs natifs, avec protection contre une demande remplacée | En revue |
| task-48-630835 | Vérifier le rendu Windows isolé des champs natifs et rétablir une capture utilisable sans toucher à Tessel actif | En revue |
| task-49-996184 | Raccorder les recherches de palette et de fichiers aux champs natifs GPUI avec sélection et navigation clavier | En revue |
| task-58-248183 | Raccorder Rechercher, Remplacer et Aller à la ligne aux champs natifs de l’éditeur | En revue |
| task-69-866852 | Raccorder la recherche des terminaux aux champs natifs et rejeter les événements des terminaux remplacés | En revue |
| task-74-950889 | Raccorder la barre d’adresse du navigateur Rust à la saisie native avec sélection, IME et gardes de navigation | En revue |
| task-81-135535 | Implémenter les recherches natives Aide et Paramètres avec Échap, IME et rejet des anciennes fenêtres | En revue |
| task-18-961268 | Aligner les icônes et accents des agents sur les cartes, puis vérifier la présentation native et les métadonnées invitées | En revue |
| task-39-835876 | Nouvelle tâche : traiter TASK_COMPLETE et envoyer la demande de revue à l’agent choisi | En revue |
| task-1-140526 | Rust : filtrer les variables privées de la session parente avant les lancements natifs et terminaux | En revue |

## Scénarios et critères restants

[Cycle de vie de l’application](docs/parity/APP_LIFECYCLE.md) · [Outils des agents](docs/parity/AGENT_TOOLS.md) · [Identifiants et autorisations](docs/parity/CREDENTIAL_ACCESS.md) · [Partage en direct](docs/parity/LIVE_SHARE.md) · [Comptes, connecteurs et synchronisation](docs/parity/CONNECTORS_SYNC.md) · [Langue et accessibilité](docs/parity/LOCALIZATION_ACCESSIBILITY.md) · [Interface de l’application](docs/parity/APPLICATION_UI.md) · [Disposition](docs/parity/LAYOUT.md) · [Mode conception](docs/parity/BROWSER_DESIGN.md) · [Aperçus de documents](docs/parity/DOCUMENTS.md) · [Fichiers et éditeur](docs/parity/FILES_EDITOR.md) · [Terminaux](docs/parity/TERMINALS.md) · [Distribution et mises à jour](docs/parity/PACKAGING_UPDATE.md) · [Contrôle de version Git](docs/parity/GIT.md) · [Fichiers distants](docs/parity/REMOTE_FILES.md) · [Inventaire SSH](docs/parity/SSH.md) · [Projets et restauration](docs/parity/PROJECTS.md) · [Téléchargements du navigateur](docs/parity/BROWSER_DOWNLOADS.md) · [Conversations natives](docs/parity/NATIVE_CHAT.md) · [Terminaux d’agent](docs/parity/AGENT_TERMINALS.md) · [Tableau des tâches](docs/parity/TASK_BOARD.md) · [Comparaisons visuelles](docs/parity/VISUAL_ACCEPTANCE.md)

Le taux par domaine compte les scénarios inventoriés qui ont passé la comparaison Vue/Rust. Le périmètre peut encore grandir.

| Domaine | Scénarios inventoriés | Implémentations confirmées | Comparaisons validées | Critère à couvrir |
|---|---:|---:|---:|---|
| Native application | 6 | 4 | 4/6 (67%) | Rust GUI and backend; no Electron/Vue runtime |
| Exact UI parity | 10 | 0 | 0/10 (0%) | Same chrome, project sidebar, pane grids/tabs, side panels, menus, themes, shortcuts and behavior as Tessel |
| Terminals | 8 | 0 | 0/8 (0%) | Real PTY, input, resize, ANSI, background draining, shutdown, scrollback |
| Projects | 14 | 0 | 0/14 (0%) | Persistent roots, selection, no process starts on restore |
| Files/editor | 12 | 0 | 0/12 (0%) | Confined browsing/create/rename/delete; tabs; conflict-aware atomic saving; dirty close guard |
| Layout | 9 | 1 | 1/9 (11%) | Persistent grid; project switching retains sessions |
| Agent terminals | 9 | 0 | 0/9 (0%) | Detect installed CLIs; project cwd; no invented provider flags |
| SSH | 13 | 6 | 6/13 (46%) | Host verification, keepalive, explicit reconnect, remote cwd |
| Remote filesystem | 13 | 0 | 0/13 (0%) | SFTP listing/read/save/download/create/rename/delete/previews; host verification; conflict protection |
| Task board | 19 | 1 | 0/19 (0%) | Per-project cards; persistence; safe movement |
| Git | 14 | 2 | 2/14 (14%) | Nonblocking, bounded status/diff/log; explicit mutations; worktrees; no auto polling storms |
| Native agent chat | 12 | 0 | 0/12 (0%) | Provider transports, streaming, approvals, resume and history |
| Agent tools | 6 | 1 | 1/6 (17%) | Authenticated scoped tools, approval UI, messages and task board |
| Browser | 8 | 0 | 0/8 (0%) | Engine integration; isolated profiles; navigation/download tests |
| Documents | 13 | 11 | 11/13 (85%) | HTML trust, PDF, images, Markdown, office documents |
| Credentials | 6 | 0 | 0/6 (0%) | OS-protected storage; explicit agent opt-in; never available to guests |
| Live Share | 7 | 0 | 0/7 (0%) | Authenticated transport; project scope; explicit guest rights; secret-isolation tests |
| Connectors/account/sync | 7 | 0 | 0/7 (0%) | Match existing service contracts; token isolation and consent |
| Packaging/update | 10 | 0 | 0/10 (0%) | Native installer, integrity verification, safe restart, CI artifacts |
| Localization/accessibility | 8 | 0 | 0/8 (0%) | EN/FR; keyboard navigation; screen reader acceptance |

## Suivi par scénario

| Scénario | Parcours | Implémentation complète | Parité vérifiée |
|---|---|---|---|
| [SSH-01](docs/parity/SSH.md) | Open Settings > SSH with empty, loading, failed and populated target lists. Retry after a failure. | À confirmer | À vérifier |
| [SSH-02](docs/parity/SSH.md) | Add a manual host. Inspect defaults before typing. | À confirmer | À vérifier |
| [SSH-03](docs/parity/SSH.md) | Paste `ssh://deploy@server:2222` as the only field, then Tab. Try an invalid port and a bracketed IPv6 address. | Oui | Oui |
| [SSH-04](docs/parity/SSH.md) | Edit label, user, port, identity path with spaces, proxy and jump host. Reopen settings and inspect each field. | À confirmer | À vérifier |
| [SSH-05](docs/parity/SSH.md) | Edit an imported alias with and without changing its resolved hostname. Remove the target, passively sync, then explicitly import. | Oui | Oui |
| [SSH-06](docs/parity/SSH.md) | Submit a duplicate endpoint, then test the 500th and 501st manual target in a disposable store. | Oui | Oui |
| [SSH-07](docs/parity/SSH.md) | Focus host on open, cycle Tab/Shift+Tab, click backdrop with pristine and dirty forms, Escape and reopen. | Oui | Oui |
| [SSH-08](docs/parity/SSH.md) | Edit an existing row and inspect its label, endpoint and identity path, including two accounts on the same server. | Oui | Oui |
| [SSH-09](docs/parity/SSH.md) | Run Test with a trusted host, unknown key, missing SSH executable and a timeout. Double-click Test, then change the target while the test is running. | Oui | Oui |
| [SSH-10](docs/parity/SSH.md) | Open a terminal from a saved host, disconnect, then reconnect. Compare one-click disconnect vs confirmed removal and the temporary reconnect suppression. | À confirmer | À vérifier |
| [SSH-11](docs/parity/SSH.md) | Drop transport during a persistent terminal with output and an active remote process. Reconnect and inspect process identity, visible history and working directory. | À confirmer | À vérifier |
| [SSH-12](docs/parity/SSH.md) | Open Files and terminal on two ports/users of one hostname. Save a file and check its local history, trust state and lease after reconnect. | À confirmer | À vérifier |
| [SSH-13](docs/parity/SSH.md) | Compare activity indicators while disconnected, connecting, connected, sleeping or failed. Trigger file-only and terminal-only activity and open the status-bar host menu. | À confirmer | À vérifier |
| [P04-01](docs/parity/PROJECTS.md) | Open Add Project. Navigate choices using arrows and Enter. Escape in the host list first dismisses that list. Check English and French. | À confirmer | À vérifier |
| [P04-02](docs/parity/PROJECTS.md) | Pick a regular folder or standalone repository. Cancel leaves the list unchanged. Reopen the same folder through an alias. | À confirmer | À vérifier |
| [P04-03](docs/parity/PROJECTS.md) | Pick a drive root, system directory, home-directory collection, home itself, or link to one. Roots/system directories must be rejected before scanning and home needs confirmation. | À confirmer | À vérifier |
| [P04-04](docs/parity/PROJECTS.md) | Pick a directory containing several repositories. Review discovered children, deselect one, import grouped or separately, clear selection to open as a folder. Cancel during scan and show partial results. | À confirmer | À vérifier |
| [P04-05](docs/parity/PROJECTS.md) | Clone a repository into a chosen parent. Show progress, Back cancels, and failure leaves a retryable dialog. Create another project by name, preview the destination and handle unavailable Git. | À confirmer | À vérifier |
| [P04-06](docs/parity/PROJECTS.md) | Add a remote project. Select saved host or Add remote host. Connect, cancel sign-in, retry an error, browse home/parent/typed path, filter, choose only a directory. | À confirmer | À vérifier |
| [P04-07](docs/parity/PROJECTS.md) | Rename a local/remote project in flat and grouped sidebars. Prepopulate the dialog, trim the name, reject empty, limit length to 80 and permit duplicate display names. Guest projects hide Rename. | À confirmer | À vérifier |
| [P04-08](docs/parity/PROJECTS.md) | Change a project folder. Reject another local project’s directory and its canonical aliases, respect unsaved edits, preserve project identity on success. | À confirmer | À vérifier |
| [P04-09](docs/parity/PROJECTS.md) | Start an asynchronous launch from project A then immediately switch to B. A receives the launch with its original cwd and host. Staying in A selects the new workspace. | À confirmer | À vérifier |
| [P04-10](docs/parity/PROJECTS.md) | Switch repeatedly between projects with different editors, tabs, active panes and browser downloads. Follow the switched project’s selected editor or first editor. | À confirmer | À vérifier |
| [P04-11](docs/parity/PROJECTS.md) | Restart with remembered local shell, sleeping agent and a live detached terminal. Check which panes start, reattach, or show sleeping/ended state; preserve identity, name, position and output. | À confirmer | À vérifier |
| [P04-12](docs/parity/PROJECTS.md) | Restart with several panes on disconnected SSH host A. Preserve output while awaiting Connect. Failure keeps the pane available. Once A signs in via Files or another pane, start its waiting panes without affecting host B. | À confirmer | À vérifier |
| [P04-13](docs/parity/PROJECTS.md) | With project visibility filters already set, add a new project. Verify it becomes visible/checked immediately and verify selection after reload. | À confirmer | À vérifier |
| [P04-14](docs/parity/PROJECTS.md) | Premier lancement, grille de six terminaux sans dossier et restauration. | À confirmer | À vérifier |
| [P14-DL-01](docs/parity/BROWSER_DOWNLOADS.md) | Téléchargement manuel dans un onglet propriétaire | À confirmer | À vérifier |
| [P14-DL-02](docs/parity/BROWSER_DOWNLOADS.md) | Téléchargement depuis un onglet contrôlé par un agent | À confirmer | À vérifier |
| [P14-DL-03](docs/parity/BROWSER_DOWNLOADS.md) | Deux téléchargements simultanés avec le même nom | À confirmer | À vérifier |
| [P14-DL-04](docs/parity/BROWSER_DOWNLOADS.md) | Progression, annulation et interruption | À confirmer | À vérifier |
| [P14-DL-05](docs/parity/BROWSER_DOWNLOADS.md) | Changement de projet pendant un transfert | À confirmer | À vérifier |
| [P03-01](docs/parity/TERMINALS.md) | Open a fresh workspace, select a shell and apply a layout preset. Send input to each new pane. | À confirmer | À vérifier |
| [P03-02](docs/parity/TERMINALS.md) | Drag a layout, pausing mid-drag, then release. Resize a divider and the window; repeat with a hidden project. | À confirmer | À vérifier |
| [P03-03](docs/parity/TERMINALS.md) | Follow a file path after an emoji or wide glyph, ending on a wide glyph, or wrapping across rows. | À confirmer | À vérifier |
| [P03-04](docs/parity/TERMINALS.md) | A process exits before its pane appears. Open the pane and restart it in place. | À confirmer | À vérifier |
| [P03-05](docs/parity/TERMINALS.md) | Open and immediately close a terminal, close a long-running terminal and repeat across projects. | À confirmer | À vérifier |
| [P03-06](docs/parity/TERMINALS.md) | Change typography, scrolling, contrast and GPU preferences while several terminals are visible, hidden and restored. | À confirmer | À vérifier |
| [P03-07](docs/parity/TERMINALS.md) | Hide and reopen a floating terminal with output pending, then hide it after the prior focus target disappears. | À confirmer | À vérifier |
| [P03-08](docs/parity/TERMINALS.md) | Broadcast input with some panes opted out. Have one terminal emit a device-status reply. | À confirmer | À vérifier |
| [P05-01](docs/parity/FILES_EDITOR.md) | Edit, undo to the saved bytes, save a BOM file and induce a write failure. | À confirmer | À vérifier |
| [P05-02](docs/parity/FILES_EDITOR.md) | Open two previews, pin one, dirty a preview and reopen the same Windows path with different case and separators. | À confirmer | À vérifier |
| [P05-03](docs/parity/FILES_EDITOR.md) | Change projects while directory refreshes and Git badges are outstanding. Return the older answers last. | À confirmer | À vérifier |
| [P05-04](docs/parity/FILES_EDITOR.md) | Expand a chain of single-child directories and toggle compact folders and file icons. | À confirmer | À vérifier |
| [P05-05](docs/parity/FILES_EDITOR.md) | Move a row within the tree and drop a local file from Windows. Repeat with a read-only project. | À confirmer | À vérifier |
| [P05-06](docs/parity/FILES_EDITOR.md) | Toggle display of Git-ignored entries and search names in the same project. | À confirmer | À vérifier |
| [P05-07](docs/parity/FILES_EDITOR.md) | Reveal a nested folder using different path case and separators. Also supply an outside sibling sharing its prefix. | À confirmer | À vérifier |
| [P05-08](docs/parity/FILES_EDITOR.md) | Open a sparse checkout with zero, one and several visible checkout folders. | À confirmer | À vérifier |
| [P05-09](docs/parity/FILES_EDITOR.md) | Leave and revisit a populated Files panel, remount after a remote reconnect and delay Git status. | À confirmer | À vérifier |
| [P05-10](docs/parity/FILES_EDITOR.md) | Sort, filter and collapse nested Outline symbols. Move the caret, then change the file. | À confirmer | À vérifier |
| [P05-11](docs/parity/FILES_EDITOR.md) | Scroll a deep tree and inspect Open Editors with preview, dirty and browser tabs. | À confirmer | À vérifier |
| [P05-12](docs/parity/FILES_EDITOR.md) | Navigate breadcrumbs in a local source file and a file on an SSH host. | À confirmer | À vérifier |
| [P15-01](docs/parity/DOCUMENTS.md) | Ouvrir un PDF multipage dont les pages ont des largeurs différentes. | Oui | Oui |
| [P15-02](docs/parity/DOCUMENTS.md) | Faire défiler un PDF long, zoomer et changer de document pendant le rendu. | Oui | Oui |
| [P15-03](docs/parity/DOCUMENTS.md) | Ouvrir un PDF endommagé et des PDF de test contenant un script ou un formulaire XFA. | Oui | Oui |
| [P15-04](docs/parity/DOCUMENTS.md) | Ouvrir un DOCX avec titres, listes imbriquées, tableau et liens. | Oui | Oui |
| [P15-05](docs/parity/DOCUMENTS.md) | Ouvrir un ODT avec espaces, titres, listes et tableau, puis un document vide. | Oui | Oui |
| [P15-06](docs/parity/DOCUMENTS.md) | Parcourir des présentations PPTX et ODP avec plusieurs diapositives, puis une présentation vide. | Oui | Oui |
| [P15-07](docs/parity/DOCUMENTS.md) | Ouvrir des classeurs XLSX et ODS avec plusieurs feuilles et des lignes répétées. | Oui | Oui |
| [P15-08](docs/parity/DOCUMENTS.md) | Lire un fichier audio et une vidéo en local puis sur SSH. | À confirmer | À vérifier |
| [P15-09](docs/parity/DOCUMENTS.md) | Ouvrir une image dans la visionneuse et revenir au document. | À confirmer | À vérifier |
| [P15-10](docs/parity/DOCUMENTS.md) | Afficher un fichier HTML en texte et en aperçu, puis suivre un lien. | Oui | Oui |
| [P15-11](docs/parity/DOCUMENTS.md) | Afficher du Markdown avec liens, images et bloc Mermaid. Essayer un document volumineux. | Oui | Oui |
| [P15-12](docs/parity/DOCUMENTS.md) | Ouvrir un diagramme Mermaid valide puis un diagramme invalide. | Oui | Oui |
| [P15-13](docs/parity/DOCUMENTS.md) | Prévisualiser un CSV et un TSV de grande taille. | Oui | Oui |
| [P14-DM-01](docs/parity/BROWSER_DESIGN.md) | Capturer la page visible avec la caméra du navigateur. | À confirmer | À vérifier |
| [P14-DM-02](docs/parity/BROWSER_DESIGN.md) | Sélectionner et annoter un élément de page. | À confirmer | À vérifier |
| [P14-DM-03](docs/parity/BROWSER_DESIGN.md) | Copier et transmettre les annotations à un agent choisi. | À confirmer | À vérifier |
| [P06-01](docs/parity/LAYOUT.md) | Ajouter des terminaux dans une fenêtre large puis étroite. | À confirmer | À vérifier |
| [P06-02](docs/parity/LAYOUT.md) | Redimensionner au pointeur des séparateurs horizontaux et verticaux dans des grilles imbriquées. | À confirmer | À vérifier |
| [P06-03](docs/parity/LAYOUT.md) | Atteindre un séparateur au clavier et utiliser les quatre flèches. | Oui | Oui |
| [P06-04](docs/parity/LAYOUT.md) | Scinder, fermer, déplacer et redisposer des panneaux en cours de session. | À confirmer | À vérifier |
| [P06-05](docs/parity/LAYOUT.md) | Redisposer la grille du projet puis celle d’une copie de tâche. | À confirmer | À vérifier |
| [P06-06](docs/parity/LAYOUT.md) | Restaurer une disposition manuelle puis revenir à une disposition automatique. | À confirmer | À vérifier |
| [P06-07](docs/parity/LAYOUT.md) | Glisser les bordures de la barre latérale et du panneau droit, replier puis rouvrir. | À confirmer | À vérifier |
| [P06-08](docs/parity/LAYOUT.md) | Maintenir un glissement de barre latérale, faire une pause, puis relâcher. | À confirmer | À vérifier |
| [P06-09](docs/parity/LAYOUT.md) | Ouvrir la grille partagée d’un projet avec une copie de tâche et un panneau plein écran. | À confirmer | À vérifier |
| [P10-01](docs/parity/TASK_BOARD.md) | Ouvrir deux projets et consulter leurs tableaux. | À confirmer | À vérifier |
| [P10-02](docs/parity/TASK_BOARD.md) | Créer une tâche, puis essayer un titre vide. | À confirmer | À vérifier |
| [P10-03](docs/parity/TASK_BOARD.md) | Renommer une carte avant et après son démarrage. | À confirmer | À vérifier |
| [P10-04](docs/parity/TASK_BOARD.md) | Déplacer une carte entre colonnes puis rouvrir une tâche terminée. | À confirmer | À vérifier |
| [P10-05](docs/parity/TASK_BOARD.md) | Affecter un agent, changer d’agent puis retirer l’affectation. | À confirmer | À vérifier |
| [P10-06](docs/parity/TASK_BOARD.md) | Utiliser le menu agent pendant un déplacement possible. | À confirmer | À vérifier |
| [P10-07](docs/parity/TASK_BOARD.md) | Supprimer une carte puis supprimer plusieurs tâches terminées. | À confirmer | À vérifier |
| [P10-08](docs/parity/TASK_BOARD.md) | Modifier une seule tâche pendant que le tableau est ouvert. | À confirmer | À vérifier |
| [P10-09](docs/parity/TASK_BOARD.md) | Fermer puis rouvrir le tableau avec des données existantes. | À confirmer | À vérifier |
| [P10-10](docs/parity/TASK_BOARD.md) | Trier les cartes après plusieurs arrivées dans une colonne. | Oui | À vérifier |
| [P10-11](docs/parity/TASK_BOARD.md) | Observer le chargement, une lecture en échec puis le tableau vide. | À confirmer | À vérifier |
| [P10-12](docs/parity/TASK_BOARD.md) | Consulter le tableau partagé en lecture seule puis arrêter le partage. | À confirmer | À vérifier |
| [P10-13](docs/parity/TASK_BOARD.md) | Modifier une carte partagée selon les permissions de la source. | À confirmer | À vérifier |
| [P10-14](docs/parity/TASK_BOARD.md) | Atteindre la limite d’utilisation de l’agent affecté à une carte en cours. | À confirmer | À vérifier |
| [P10-15](docs/parity/TASK_BOARD.md) | Terminer puis supprimer une dépendance de carte. | À confirmer | À vérifier |
| [P10-16](docs/parity/TASK_BOARD.md) | Répondre à une décision demandée depuis une carte. | À confirmer | À vérifier |
| [P10-17](docs/parity/TASK_BOARD.md) | Déplier un rapport de réussite puis un rapport d’échec. | À confirmer | À vérifier |
| [P10-18](docs/parity/TASK_BOARD.md) | Afficher le coût du travail réalisé sur une carte. | À confirmer | À vérifier |
| [P10-19](docs/parity/TASK_BOARD.md) | Afficher le volet de l’agent et ouvrir la revue d’une carte. | À confirmer | À vérifier |
| [P07-01](docs/parity/AGENT_TERMINALS.md) | Choisir un agent absent dans le catalogue local. | À confirmer | À vérifier |
| [P07-02](docs/parity/AGENT_TERMINALS.md) | Lancer un agent depuis un projet SSH après détection. | À confirmer | À vérifier |
| [P07-03](docs/parity/AGENT_TERMINALS.md) | Installer un agent sur un hôte distant avec des outils différents. | À confirmer | À vérifier |
| [P07-04](docs/parity/AGENT_TERMINALS.md) | Installer un paquet npm sur un hôte distant. | À confirmer | À vérifier |
| [P07-05](docs/parity/AGENT_TERMINALS.md) | Reprendre deux agents lancés dans le même répertoire. | À confirmer | À vérifier |
| [P07-06](docs/parity/AGENT_TERMINALS.md) | Reprendre avec un identifiant absent, incomplet ou invalide. | À confirmer | À vérifier |
| [P07-07](docs/parity/AGENT_TERMINALS.md) | Rouvrir une conversation Kimi ou Copilot. | À confirmer | À vérifier |
| [P07-08](docs/parity/AGENT_TERMINALS.md) | Reprendre Codex sur un hôte distant. | À confirmer | À vérifier |
| [P07-09](docs/parity/AGENT_TERMINALS.md) | Taper au clavier pendant l’apparition de la demande de confirmation d’une commande. | À confirmer | À vérifier |
| [P12-01](docs/parity/NATIVE_CHAT.md) | Ouvrir un nouveau fil Codex et demander la liste des commandes. | À confirmer | À vérifier |
| [P12-02](docs/parity/NATIVE_CHAT.md) | Envoyer un message à un agent libre puis pendant un tour. | À confirmer | À vérifier |
| [P12-03](docs/parity/NATIVE_CHAT.md) | Modifier ou retirer un message en attente. | À confirmer | À vérifier |
| [P12-04](docs/parity/NATIVE_CHAT.md) | Envoyer immédiatement une instruction pendant un tour puis interrompre. | À confirmer | À vérifier |
| [P12-05](docs/parity/NATIVE_CHAT.md) | Ajouter une image à une conversation. | À confirmer | À vérifier |
| [P12-06](docs/parity/NATIVE_CHAT.md) | Coller du texte ou une image dans la zone de saisie. | À confirmer | À vérifier |
| [P12-07](docs/parity/NATIVE_CHAT.md) | Naviguer au clavier dans le sélecteur de commandes. | À confirmer | À vérifier |
| [P12-08](docs/parity/NATIVE_CHAT.md) | Lire un ancien message et changer d’onglet. | À confirmer | À vérifier |
| [P12-09](docs/parity/NATIVE_CHAT.md) | Charger des messages plus anciens. | À confirmer | À vérifier |
| [P12-10](docs/parity/NATIVE_CHAT.md) | Déplacer un travail Claude en arrière-plan. | À confirmer | À vérifier |
| [P12-11](docs/parity/NATIVE_CHAT.md) | Recevoir une trame Claude illisible, puis la fin du tour. | À confirmer | À vérifier |
| [P12-12](docs/parity/NATIVE_CHAT.md) | Afficher les commandes et capacités annoncées par le fournisseur. | À confirmer | À vérifier |
| [P09-01](docs/parity/REMOTE_FILES.md) | Parcourir le dossier personnel de l’hôte avant d’ajouter un projet. | À confirmer | À vérifier |
| [P09-02](docs/parity/REMOTE_FILES.md) | Initialiser ou cloner un projet dans le dossier choisi. | À confirmer | À vérifier |
| [P09-03](docs/parity/REMOTE_FILES.md) | Déplier une chaîne de dossiers dans l’explorateur. | À confirmer | À vérifier |
| [P09-04](docs/parity/REMOTE_FILES.md) | Consulter et enregistrer un fichier modifié sur le serveur. | À confirmer | À vérifier |
| [P09-05](docs/parity/REMOTE_FILES.md) | Créer, renommer, déplacer et supprimer des entrées distantes. | À confirmer | À vérifier |
| [P09-06](docs/parity/REMOTE_FILES.md) | Déposer un fichier local dans un dossier distant. | À confirmer | À vérifier |
| [P09-07](docs/parity/REMOTE_FILES.md) | Chercher par nom et par contenu dans une copie de travail partielle. | À confirmer | À vérifier |
| [P09-08](docs/parity/REMOTE_FILES.md) | Actualiser un fichier ou un projet après une modification sur l’hôte. | À confirmer | À vérifier |
| [P09-09](docs/parity/REMOTE_FILES.md) | Traiter une racine annoncée vide par le service distant. | À confirmer | À vérifier |
| [P09-10](docs/parity/REMOTE_FILES.md) | Annuler une demande de connexion, puis rouvrir les fichiers. | À confirmer | À vérifier |
| [P09-11](docs/parity/REMOTE_FILES.md) | Consulter les fichiers pendant une opération d’agent sur le même hôte. | À confirmer | À vérifier |
| [P09-12](docs/parity/REMOTE_FILES.md) | Télécharger depuis un projet SSH partagé en tant qu’invité. | À confirmer | À vérifier |
| [P09-13](docs/parity/REMOTE_FILES.md) | Rechercher et sauvegarder un fichier distant en tant qu’invité. | À confirmer | À vérifier |
| [P11-01](docs/parity/GIT.md) | Ouvrir le panneau Git depuis un sous-dossier. | À confirmer | À vérifier |
| [P11-02](docs/parity/GIT.md) | Indexer et désindexer des chemins. | Oui | Oui |
| [P11-03](docs/parity/GIT.md) | Annuler une modification locale. | À confirmer | À vérifier |
| [P11-04](docs/parity/GIT.md) | Créer un commit depuis le panneau. | Oui | Oui |
| [P11-05](docs/parity/GIT.md) | Comparer les deux versions d’un fichier. | À confirmer | À vérifier |
| [P11-06](docs/parity/GIT.md) | Publier une branche, pousser et récupérer des changements. | À confirmer | À vérifier |
| [P11-07](docs/parity/GIT.md) | Modifier et valider dans une copie de travail. | À confirmer | À vérifier |
| [P11-08](docs/parity/GIT.md) | Comparer le travail courant avec la branche de référence. | À confirmer | À vérifier |
| [P11-09](docs/parity/GIT.md) | Basculer entre liste et arborescence des changements. | À confirmer | À vérifier |
| [P11-10](docs/parity/GIT.md) | Agir sur les modifications d’un dossier. | À confirmer | À vérifier |
| [P11-11](docs/parity/GIT.md) | Annoter une sélection dans un diff. | À confirmer | À vérifier |
| [P11-12](docs/parity/GIT.md) | Parcourir le graphe des commits puis ouvrir un fichier. | À confirmer | À vérifier |
| [P11-13](docs/parity/GIT.md) | Afficher les copies de travail sur un hôte distant. | À confirmer | À vérifier |
| [P11-14](docs/parity/GIT.md) | Suivre un lien de commit depuis une conversation ou un terminal. | À confirmer | À vérifier |
| [P19-01](docs/parity/PACKAGING_UPDATE.md) | Installer Tessel sur Windows x64 dans le dossier de son choix. | À confirmer | À vérifier |
| [P19-02](docs/parity/PACKAGING_UPDATE.md) | Désinstaller puis réinstaller sur le même compte. | À confirmer | À vérifier |
| [P19-03](docs/parity/PACKAGING_UPDATE.md) | Démarrer une copie distribuée sur un poste de test. | À confirmer | À vérifier |
| [P19-04](docs/parity/PACKAGING_UPDATE.md) | Vérifier les mises à jour dans une version installée ou de développement. | À confirmer | À vérifier |
| [P19-05](docs/parity/PACKAGING_UPDATE.md) | Suivre un téléchargement de mise à jour. | À confirmer | À vérifier |
| [P19-06](docs/parity/PACKAGING_UPDATE.md) | Masquer un téléchargement puis une mise à jour prête. | À confirmer | À vérifier |
| [P19-07](docs/parity/PACKAGING_UPDATE.md) | Lire les notes de version et reporter l’installation. | À confirmer | À vérifier |
| [P19-08](docs/parity/PACKAGING_UPDATE.md) | Vérifier les nouveaux commits dans une copie de développement. | À confirmer | À vérifier |
| [P19-09](docs/parity/PACKAGING_UPDATE.md) | Mettre à jour une copie de développement modifiée. | À confirmer | À vérifier |
| [P19-10](docs/parity/PACKAGING_UPDATE.md) | Déterminer si un redémarrage de développement est nécessaire. | À confirmer | À vérifier |
| [P02-01](docs/parity/APPLICATION_UI.md) | Changer le thème de l’application. | À confirmer | À vérifier |
| [P02-02](docs/parity/APPLICATION_UI.md) | Redimensionner la barre d’outils. | À confirmer | À vérifier |
| [P02-03](docs/parity/APPLICATION_UI.md) | Rétrécir puis agrandir la barre d’état. | À confirmer | À vérifier |
| [P02-04](docs/parity/APPLICATION_UI.md) | Ouvrir la palette de commandes au clavier. | À confirmer | À vérifier |
| [P02-05](docs/parity/APPLICATION_UI.md) | Ouvrir le menu contextuel d’un volet au bord de la fenêtre. | À confirmer | À vérifier |
| [P02-06](docs/parity/APPLICATION_UI.md) | Parcourir les onglets du panneau latéral en largeur réduite. | À confirmer | À vérifier |
| [P02-07](docs/parity/APPLICATION_UI.md) | Changer de vue dans un volet contenant plusieurs onglets. | À confirmer | À vérifier |
| [P02-08](docs/parity/APPLICATION_UI.md) | Ouvrir une boîte de confirmation. | À confirmer | À vérifier |
| [P02-09](docs/parity/APPLICATION_UI.md) | Ouvrir et refermer une liste de sélection. | À confirmer | À vérifier |
| [P02-10](docs/parity/APPLICATION_UI.md) | Afficher une page dans le navigateur latéral et central. | À confirmer | À vérifier |
| [P20-01](docs/parity/LOCALIZATION_ACCESSIBILITY.md) | Lancer en langue système puis choisir explicitement le français ou l’anglais. | À confirmer | À vérifier |
| [P20-02](docs/parity/LOCALIZATION_ACCESSIBILITY.md) | Passer les réglages du français à l’anglais. | À confirmer | À vérifier |
| [P20-03](docs/parity/LOCALIZATION_ACCESSIBILITY.md) | Rechercher un réglage en français et par son titre anglais. | À confirmer | À vérifier |
| [P20-04](docs/parity/LOCALIZATION_ACCESSIBILITY.md) | Afficher les messages localisés avec variables, pluriels et traduction manquante. | À confirmer | À vérifier |
| [P20-05](docs/parity/LOCALIZATION_ACCESSIBILITY.md) | Comparer les libellés français dans toute l’interface. | À confirmer | À vérifier |
| [P20-06](docs/parity/LOCALIZATION_ACCESSIBILITY.md) | Lire une heure de reprise de quota selon les paramètres régionaux. | À confirmer | À vérifier |
| [P20-07](docs/parity/LOCALIZATION_ACCESSIBILITY.md) | Parcourir une liste de sélection au clavier et avec les technologies d’assistance. | À confirmer | À vérifier |
| [P20-08](docs/parity/LOCALIZATION_ACCESSIBILITY.md) | Activer la réduction des animations. | À confirmer | À vérifier |
| [P01-01](docs/parity/APP_LIFECYCLE.md) | Démarrer une version distribuée avec un profil vierge. | À confirmer | À vérifier |
| [P01-02](docs/parity/APP_LIFECYCLE.md) | Minimiser la fenêtre, puis la restaurer. | Oui | Oui |
| [P01-03](docs/parity/APP_LIFECYCLE.md) | Quitter avec des terminaux actifs, arrêtés ou endormis. | Oui | Oui |
| [P01-04](docs/parity/APP_LIFECYCLE.md) | Annuler la fermeture avec la case de mémorisation cochée. | Oui | Oui |
| [P01-05](docs/parity/APP_LIFECYCLE.md) | Confirmer la fermeture et mémoriser ce choix. | Oui | Oui |
| [P01-06](docs/parity/APP_LIFECYCLE.md) | Suivre les ressources après le redémarrage du processus de fenêtre. | À confirmer | À vérifier |
| [P13-01](docs/parity/AGENT_TOOLS.md) | Activer les outils pour un agent. | À confirmer | À vérifier |
| [P13-02](docs/parity/AGENT_TOOLS.md) | Exécuter une opération d’équipe authentifiée. | Oui | Oui |
| [P13-03](docs/parity/AGENT_TOOLS.md) | Lire simultanément la boîte de réception. | À confirmer | À vérifier |
| [P13-04](docs/parity/AGENT_TOOLS.md) | Démarrer, lire, arrêter et libérer un agent de travail. | À confirmer | À vérifier |
| [P13-05](docs/parity/AGENT_TOOLS.md) | Autoriser puis arrêter le pilotage du navigateur. | À confirmer | À vérifier |
| [P13-06](docs/parity/AGENT_TOOLS.md) | Lancer un outil dont les arguments contiennent des espaces. | À confirmer | À vérifier |
| [P16-01](docs/parity/CREDENTIAL_ACCESS.md) | Importer un CSV de test et rouvrir le coffre. | À confirmer | À vérifier |
| [P16-02](docs/parity/CREDENTIAL_ACCESS.md) | Chercher un compte enregistré. | À confirmer | À vérifier |
| [P16-03](docs/parity/CREDENTIAL_ACCESS.md) | Autoriser un agent pour un compte précis. | À confirmer | À vérifier |
| [P16-04](docs/parity/CREDENTIAL_ACCESS.md) | Utiliser le coffre pendant un partage. | À confirmer | À vérifier |
| [P16-05](docs/parity/CREDENTIAL_ACCESS.md) | Ouvrir un coffre de test endommagé. | À confirmer | À vérifier |
| [P16-06](docs/parity/CREDENTIAL_ACCESS.md) | Supprimer un compte depuis la liste. | À confirmer | À vérifier |
| [P17-01](docs/parity/LIVE_SHARE.md) | Inviter deux personnes à des projets distincts. | À confirmer | À vérifier |
| [P17-02](docs/parity/LIVE_SHARE.md) | Révoquer une invitation ou atteindre sa limite. | À confirmer | À vérifier |
| [P17-03](docs/parity/LIVE_SHARE.md) | Accorder puis retirer la saisie dans le terminal. | À confirmer | À vérifier |
| [P17-04](docs/parity/LIVE_SHARE.md) | Parcourir les fichiers distants depuis une session invitée. | À confirmer | À vérifier |
| [P17-05](docs/parity/LIVE_SHARE.md) | Vérifier le périmètre des opérations invitées. | À confirmer | À vérifier |
| [P17-06](docs/parity/LIVE_SHARE.md) | Rejoindre le partage après un redémarrage. | À confirmer | À vérifier |
| [P17-07](docs/parity/LIVE_SHARE.md) | Coller un fichier dans le terminal partagé. | À confirmer | À vérifier |
| [P18-01](docs/parity/CONNECTORS_SYNC.md) | Se connecter au compte Tessel depuis les réglages. | À confirmer | À vérifier |
| [P18-02](docs/parity/CONNECTORS_SYNC.md) | Perdre la connexion réseau pendant une session. | À confirmer | À vérifier |
| [P18-03](docs/parity/CONNECTORS_SYNC.md) | Annuler une connexion en cours et revenir aux réglages. | À confirmer | À vérifier |
| [P18-04](docs/parity/CONNECTORS_SYNC.md) | Ouvrir GitHub dans un projet. | À confirmer | À vérifier |
| [P18-05](docs/parity/CONNECTORS_SYNC.md) | Connecter Linear et consulter ses tickets. | À confirmer | À vérifier |
| [P18-06](docs/parity/CONNECTORS_SYNC.md) | Activer la synchronisation des réglages. | À confirmer | À vérifier |
| [P18-07](docs/parity/CONNECTORS_SYNC.md) | Restaurer une copie synchronisée de test. | À confirmer | À vérifier |

Les prochaines publications actualisent le plan, le relevé des cartes et les preuves de validation.
