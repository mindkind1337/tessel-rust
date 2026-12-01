# SSH acceptance inventory

Audited on November 30, 2026 against Vue `36f02bab` and published Rust `3c21800` (b565). The findings below come from source inspection. Each row gives a reproducible acceptance case. Use synthetic targets in isolated profiles. A row spanning GPUI and Compatibility needs both observations.

| ID | Reference scenario | Rust evidence at b565 and acceptance still required |
| --- | --- | --- |
| SSH-01 | Open Settings > SSH with empty, loading, failed and populated target lists. Retry after a failure. | Compare all four visible states and enabled actions in both renderers. Compare Add/Edit dialog transitions and retry after a failed listing. |
| SSH-02 | Add a manual host. Inspect defaults before typing. | Vue uses port 22, persistence enabled and daemon disabled. Rust daemon defaults enabled. Record the intentional product difference until resolved. |
| SSH-03 | Paste `ssh://deploy@server:2222` as the only field, then Tab. Try an invalid port and a bracketed IPv6 address. | Verified in b603. The reference and both Rust forms expand valid endpoints on blur and reject an invalid port on submission. See the comparison below. |
| SSH-04 | Edit label, user, port, identity path with spaces, proxy and jump host. Reopen settings and inspect each field. | GPUI has a save/restore test. Compatibility at b565 exposes alias/folder and session switches. Capture actual keyboard/pointer input, both locales, collapsed and expanded views and small windows. |
| SSH-05 | Edit an imported alias with and without changing its resolved hostname. Remove the target, passively sync, then explicitly import. | Import resolved fields, retain the alias when its endpoint is unchanged, drop it when the host is replaced, and restore a removed alias once on explicit import. |
| SSH-06 | Submit a duplicate endpoint, then test the 500th and 501st manual target in a disposable store. | Verified with Vue and both Rust settings forms. Separate profiles for the same endpoint survive reopening, the 500th entry is accepted, and the 501st is refused. |
| SSH-07 | Focus host on open, cycle Tab/Shift+Tab, click backdrop with pristine and dirty forms, Escape and reopen. | The host field receives focus on open. Tab and Shift+Tab wrap at the dialog edges. A background press dismisses a pristine form and retains a dirty draft. Escape dismisses the form while Settings stays open on key repeat. Editing a field clears its validation error. |
| SSH-08 | Edit an existing row and inspect its label, endpoint and identity path, including two accounts on the same server. | Verified in b604 for both Rust renderers. See the two-account comparison below. |
| SSH-09 | Run Test with a trusted host, unknown key, missing SSH executable and a timeout. Double-click Test, then change the target while the test is running. | Test a trusted disposable server and an unknown key with Windows OpenSSH. Check the desktop notices for command absence and timeout. Repeat a request and edit or replace one of two rows sharing an endpoint while probes are pending. |
| SSH-10 | Open a terminal from a saved host, disconnect, then reconnect. Compare one-click disconnect vs confirmed removal and the temporary reconnect suppression. | Vue disconnect directly calls the service and records a 30-second grace period. Rust settings include confirmation for disconnect. Verify the effect of each action on panes, open files, metadata and reconnect, with two independent targets. |
| SSH-11 | Drop transport during a persistent terminal with output and an active remote process. Reconnect and inspect process identity, visible history and working directory. | Transport tests verify remote PID, working directory and terminal output with persistence on and off. The persistent test removes the starting folder before reattachment. Repeat the interruption from the packaged desktop to certify this scenario. |
| SSH-12 | Open Files and terminal on two ports/users of one hostname. Save a file and check its local history, trust state and lease after reconnect. | Rust uses scoped connection identities and tests routing. Compare actual SFTP bytes, remote cwd, preview isolation and history after switching targets. Track filesystem-specific cases in the remote filesystem domain. |
| SSH-13 | Compare activity indicators while disconnected, connecting, connected, sleeping or failed. Trigger file-only and terminal-only activity and open the status-bar host menu. | Vue exposes live per-host state, dynamic connect verb and aggregate counts. Rust Compatibility can omit status when unauthenticated. Compare transitions, labels, available actions and stale-state behavior before certification. |

## Source and acceptance entry points

- Reference [settings list and row actions](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/components/remote/RemoteHostsSettings.vue), [modal fields and focus](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/components/remote/RemoteHostForm.vue), [form, status and reconnect state](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/remoteHosts.js), [storage and connection service](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/remoteHosts.js).
- Native [GPUI save and tests](../../src/app/gpui_bridge.rs), [GPUI layout](../../src/gpui_ui/settings_view.rs), [Compatibility dialog](../../src/ssh_hosts_panel.rs), [target persistence](../../src/host_actions.rs), [SSH probe](../../src/ssh_connection_test.rs) and [transport-loss fixtures](../../src/ssh_reconnect.rs).
- Run `cargo test --locked --all-features -j 2 --test ssh_profile --test ui_ssh_hosts_panel` and `cargo test --locked --all-features -j 2 --bin tessel-rust ssh_settings_` for focused regressions. Attach paired captures and actual desktop outcomes separately to each row. This Settings and connection inventory leaves agent launch, Git, external editors, server installation and guest file-sharing paths for their cross-domain inventories.

## Empty host list and Add target, 1 December

The pinned Vue renderer used a temporary English demo profile at 1427 × 749 CSS pixels, scale 2. The simulated SSH service returned a successful empty host list and empty connection states. Opening Settings, selecting SSH Hosts and clicking Add target produced these two distinct states. The empty-list page has an Import button and an Add target button. Clicking Add target opens a dialog with Label, Host or alias, Username, Port, Identity File and an Advanced disclosure.

| Empty SSH list | Add target |
| --- | --- |
| ![Empty host list](captures/2026-12-01/vue-ssh-list.png) | ![Add SSH host](captures/2026-12-01/vue-ssh-add.png) |

The native GPUI capture used an empty isolated profile, --renderer gpui and --ssh-settings-fixture. Both client images measure 2854 × 1498 pixels. In b573 GPUI immediately displayed the form inline and puts Import below it. Vue initially displays the empty list and opens Add target in a separate dialog. Field order, labels, navigation icons and spacing also differ. Twelve focused native SSH settings tests passed; this visual comparison remains open.

![Native GPUI SSH settings](captures/2026-12-01/gpui-ssh-list.png)

### Native list and dialog in b574

| Empty SSH list | Add target |
| --- | --- |
| ![Native empty host list](captures/2026-12-01/gpui-ssh-list-b574.png) | ![Native Add SSH host dialog](captures/2026-12-01/gpui-ssh-add-b574.png) |

The empty state now offers Import and Add target. Add and Edit open a centered dialog. A click outside closes a pristine draft and keeps a modified draft open. Keyboard tests exercise forward and reverse focus traversal and Escape. The native dialog also includes the remote folder field. Populated lists, errors, icons and spacing still need comparison against Vue.

### SSH-03 — Coller une destination et quitter le champ

Le formulaire Vue recompilé depuis `36f02bab` a reçu les trois saisies suivantes dans le champ hôte, avec les autres champs vides. Après perte du focus puis soumission, son gestionnaire a produit les résultats ci-dessous. Les contrôles Rust utilisent les mêmes entrées dans les fenêtres GPUI et Compatibility.

| Saisie | Hôte après Tab | Utilisateur | Port | Enregistrement attendu |
|---|---|---|---|---|
| `ssh://deploy@server:2222` | `server` | `deploy` | 2222 | Hôte et options transmis séparément à OpenSSH |
| `ssh://me@[::1]:2200` | `::1` | `me` | 2200 | Adresse IPv6 sans crochets transmise à OpenSSH |
| `server:65536` | `server:65536` | vide | — | Erreur de port visible, aucune cible ajoutée |

Le test GPUI colle depuis le presse-papiers de test, simule Tab, clique sur Enregistrer et relit les arguments de connexion depuis le profil écrit sur disque. Le test Compatibility colle dans le champ, vérifie les valeurs affichées après Tab, soumet avec Entrée et inspecte la cible produite par le formulaire. Le test porte sur la destination choisie par l’application. Les connexions à un serveur et les reconnexions relèvent des scénarios SSH-09 à SSH-12.

Pour reproduire le contrôle Vue, copier [le test du formulaire](../../tests/fixtures/vue_ssh_endpoint_form.spec.js) dans `src/renderer/src/__tests__/` d’un clone isolé de la référence, puis le lancer avec Vitest.

### SSH-08 — Distinguer deux comptes sur le même serveur

La comparaison utilise deux profils portant le libellé « Lab ». Le premier sous-titre affiche `deploy@lab.example:22`. Le second affiche `audit@lab.example:2200 • C:/keys/read only`. Le chemin affiché provient des réglages du profil. Le formulaire de modification du second compte affiche `Lab · audit@lab.example:2200`. Dans les deux interfaces Rust, l’en-tête suit les modifications du brouillon.

Dans Vue `36f02bab`, modifier le nom d’utilisateur actualise le résumé. Modifier directement le champ numérique Port provoque une erreur dans `RemoteHostForm.vue`, qui appelle `trim()` sur une valeur numérique. Le modèle Rust accepte le nouveau port et actualise le résumé. Les tests utilisent des profils fictifs.

| Liste GPUI | Modification du deuxième compte |
|---|---|
| ![Comptes SSH distincts](captures/2026-12-01/gpui-ssh-account-list.png) | ![Compte et destination dans le formulaire](captures/2026-12-01/gpui-ssh-account-edit.png) |

### SSH-05 — Importer et modifier un alias

Les tests utilisent une configuration temporaire avec HostName, User, Port et IdentityFile. Les deux formulaires affichent les valeurs importées. OpenSSH reçoit encore l’alias pour une connexion sans modification. Modifier le nom d’hôte remplace la destination. Une synchronisation actualise les profils issus de la configuration et conserve les profils manuels, y compris les anciens profils sans provenance enregistrée. Dans GPUI, un alias supprimé reste absent après synchronisation et revient une seule fois après import explicite.

### SSH-06 — Doublons et capacité

Dans un magasin temporaire de 499 entrées, le formulaire GPUI sauvegarde un doublon, refuse l’entrée suivante et conserve le brouillon. Après réouverture, les deux entrées visant le même hôte portent des identifiants distincts. Le formulaire Compatibility soumet le même doublon à 499 entrées et affiche son erreur de capacité à 500. La limite s’applique aux ajouts manuels et aux nouveaux alias importés. Les anciennes listes Rust de 501 à 1 000 entrées restent lisibles et modifiables.

Pour reproduire le comportement Vue, copier [le test de capacité](../../tests/fixtures/vue_ssh_capacity.spec.js) dans `src/main/__tests__/` du clone de référence et le lancer avec Vitest.

### SSH-07 — Navigation et protection de la saisie

Le test du composant Vue simule un changement dans le champ hôte, un clic sur l’arrière-plan, le retour à la valeur initiale et un deuxième clic. Dans Compatibility, le clic vise le bouton Importer, tant en création qu’en modification. Le premier clic conserve la saisie, le deuxième ferme le formulaire et aucun des deux ne déclenche l’import. Tab sur le dernier bouton revient à Fermer et Maj+Tab fait le trajet inverse. Le test de fenêtre GPUI vérifie le focus, le brouillon et la réouverture du formulaire. Après fermeture par Échap, une répétition de la même touche laisse les paramètres affichés. Les vérifications visuelles du placement des fenêtres restent distinctes.

### SSH-09 — Tester une connexion depuis les paramètres

OpenSSH Windows se connecte à un serveur OpenSSH temporaire dans WSL, avec une identité et un fichier de clés connues créés pour le test. Le modèle qui alimente les paramètres GPUI publie l’indicateur en cours, puis la réussite ou le détail du refus. Deux autres essais couvrent une commande absente et un délai raccourci. Un test à réponses contrôlées lance deux profils de même destination, ignore le clic supplémentaire sur la première ligne et vérifie les résultats après modification et recréation d’une entrée. Les terminaux et les sessions de production ne sont pas utilisés.

Pour rejouer le parcours Windows avec WSL et sshd disponibles, lancer `cargo test --locked --all-features -j 2 --bin tessel-rust ssh_settings_delivers_real_openssh -- --ignored --test-threads=1`. Le test de concurrence fait partie de la suite ordinaire.

La restauration des paramètres pendant un test SSH abandonne le résultat de l’ancien espace et permet de retester immédiatement le même profil. Le test de régression restaure une sauvegarde pendant une réponse différée et vérifie le résultat du nouveau test.

### SSH-11 — Perte du transport dans un terminal actif

Le banc d’essai utilise Windows OpenSSH, un serveur WSL temporaire et le terminal Rust. Avec tmux, le shell passe dans un sous-dossier contenant un espace. Le test supprime le dossier de lancement initial puis coupe le relais SSH. Après reconnexion, il vérifie le PID de la fenêtre tmux, le PID rapporté par le shell, le répertoire courant et une ligne affichée avant la coupure. Sans persistance, le shell reçoit un nouveau PID, revient dans son dossier de lancement et la recherche locale retrouve une ligne sortie de l’écran. Le contrôle depuis l’exécutable Windows empaqueté reste à faire.

Sur ce banc Windows, certaines reconnexions ajoutaient une réponse de contrôle du terminal devant la première commande. Augmenter le délai de décodage de tmux ne suffisait pas. Le correctif ajuste les capacités annoncées à tmux pour le client xterm-256color de Windows OpenSSH. Le test vérifie le résultat d’une commande sur le serveur temporaire.

Sur Windows avec WSL, sshd et tmux, lancer `cargo test --locked --all-features -j 2 --bin tessel-rust ssh_reconnect_ -- --ignored --test-threads=1`.

Le paquet Windows b610 du commit d9c0077 a été compilé depuis une copie propre, décompressé et lancé sur un bureau privé. Trois essais avec persistance et trois sans persistance ont observé le même comportement. Le terminal restauré reste en veille. Après un clic sur son bouton de réveil, le serveur de test reçoit la ligne d’identification SSH. Si le serveur ferme la connexion à ce stade, aucune seconde connexion n’arrive dans les trois secondes suivantes. L’essai se termine avant authentification.

Pour reproduire le test du paquet sur Windows avec Python, pywin32 et Pillow, lancer `python -B scripts/test-windows-ssh-wake.py <chemin-vers-tessel-rust.exe>` après décompression du ZIP.
