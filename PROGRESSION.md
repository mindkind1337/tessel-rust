# Conversion de Tessel en Rust

Suivi du 2026-12-01 · Début le 2 novembre 2026.

| Indicateur | Progression |
|---|---|
| Cartes clôturées dans le tableau de Hopper | 164/204 (80.4 %) |
| Domaines avec un premier inventaire de scénarios | 4/20 (20 %) |
| Écrans comparés à taille égale (Vue et GPUI) | 2/5 (40 %) |
| Écrans entièrement validés | 0/5 (0 %) |
| Conversion complète et identique à Vue | Pourcentage global en attente de l’inventaire exhaustif |

Les cartes varient en taille et comprennent des travaux de suivi. Le taux de clôture mesure le tableau. Le pourcentage de parité dépend des scénarios vérifiés dans les deux versions.

## Jalons

| Livrable | Cible | État |
|---|---|---|
| Establish project dashboard, source baseline and acceptance gates | 2026-11-28 | Terminé |
| Finish structured SSH forms in GPUI and Compatibility | 2026-11-29 | En retard |
| Audit the 20 domains into an exhaustive reference-scenario backlog | 2026-11-30 | En retard |
| First comparable visual/runtime acceptance report | 2026-12-02 | En cours |
| Close all parity gaps and deliver verified release | À estimer | À faire |

## Dernière livraison

Les nouvelles cellules de grille lancent le shell sélectionné et en affichent le nom. Les builds de développement suivent le dépôt source lorsque plusieurs worktrees partagent target. Huit parcours de terminal rejoignent l’inventaire. Les réglages SSH sont le deuxième écran comparé à taille égale.

Six terminaux CMD ont chacun exécuté une commande. Le test du terminal ouvert depuis un dossier, les 23 tests ciblés du terminal et le test du choix de worktree passent. Clippy strict couvre toutes les cibles et fonctionnalités. Douze tests des réglages SSH sont verts ; les captures de la liste montrent que Rust ouvre immédiatement le formulaire.

## Travail ouvert

40 cartes ouvertes au relevé. La colonne indique la dernière étape enregistrée. Les cartes sans sous-étapes mesurées gardent leur état qualitatif.

| Carte | Tâche | Progression |
|---|---|---|
| task-5-152357 | Relecture (bugs) de la détection des sous-agents (Antigravity, Gemini, Copilot, Kimi, Cursor), commit 59635467 (worktree t2-subagents) | À faire |
| task-21-874422 | Rust completion: collaborative sharing, other chat providers, packaging, EN/FR and accessibility | À faire |
| task-4-565820 | Fermer les courses Live Share Git sur attributs/index : instantané d’attributs et transaction index avant stage/discard/commit | À faire |
| task-11-60913 | Fermer la course canonicalize→open Live Share : accès par descripteur/handle et refus des substitutions de dossiers | À faire |
| task-25-653849 | Isoler les fixtures Live Share parallèles des quotas globaux de mutations | À faire |
| task-2-534720 | Terminer le travail Rust de Franklin : vérifier les raccordements réels et corriger les écarts SSH et sécurité avec tests | En cours |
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

[Terminaux](docs/parity/TERMINALS.md) · [Inventaire SSH](docs/parity/SSH.md) · [Projets et restauration](docs/parity/PROJECTS.md) · [Téléchargements du navigateur](docs/parity/BROWSER_DOWNLOADS.md) · [Comparaisons visuelles](docs/parity/VISUAL_ACCEPTANCE.md)

| Domaine | Critère à couvrir |
|---|---|
| Native application | Rust GUI and backend; no Electron/Vue runtime |
| Exact UI parity | Same chrome, project sidebar, pane grids/tabs, side panels, menus, themes, shortcuts and behavior as Tessel |
| Terminals | Real PTY, input, resize, ANSI, background draining, shutdown, scrollback |
| Projects | Persistent roots, selection, no process starts on restore |
| Files/editor | Confined browsing/create/rename/delete; tabs; conflict-aware atomic saving; dirty close guard |
| Layout | Persistent grid; project switching retains sessions |
| Agent terminals | Detect installed CLIs; project cwd; no invented provider flags |
| SSH | Host verification, keepalive, explicit reconnect, remote cwd |
| Remote filesystem | SFTP listing/read/save/download/create/rename/delete/previews; host verification; conflict protection |
| Task board | Per-project cards; persistence; safe movement |
| Git | Nonblocking, bounded status/diff/log; explicit mutations; worktrees; no auto polling storms |
| Native agent chat | Provider transports, streaming, approvals, resume and history |
| Agent tools | Authenticated scoped tools, approval UI, messages and task board |
| Browser | Engine integration; isolated profiles; navigation/download tests |
| Documents | HTML trust, PDF, images, Markdown, office documents |
| Credentials | OS-protected storage; explicit agent opt-in; never available to guests |
| Live Share | Authenticated transport; project scope; explicit guest rights; secret-isolation tests |
| Connectors/account/sync | Match existing service contracts; token isolation and consent |
| Packaging/update | Native installer, integrity verification, safe restart, CI artifacts |
| Localization/accessibility | EN/FR; keyboard navigation; screen reader acceptance |

Les prochaines publications actualisent le plan, le relevé des cartes et les preuves de validation.
