# Cycle de vie de l’application

Référence Vue `36f02bab`. Les tests indiqués utilisent des données de test. Pour chaque parcours, exécuter la référence et comparer les résultats dans les interfaces Rust applicables.

| Parcours | Critère de comparaison | Référence |
| --- | --- | --- |
| P01-01 · Démarrer une version distribuée avec un profil vierge. | Comparer la première fenêtre et les ressources disponibles, puis vérifier que le bureau et son processus principal démarrent depuis le binaire Rust sans Electron. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/index.js) |
| P01-02 · Minimiser la fenêtre, puis la restaurer. | Comparer les notifications de visibilité et l’état initial lorsque l’application démarre déjà masquée. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/windowVisibility.spec.js) |
| P01-03 · Quitter avec des terminaux actifs, arrêtés ou endormis. | Comparer les sessions comptées et la demande de confirmation. Répéter avec un agent natif, un éditeur et un navigateur. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/quitConfirm.spec.js) |
| P01-04 · Annuler la fermeture avec la case de mémorisation cochée. | Vérifier que la fenêtre reste ouverte et que la prochaine fermeture demande encore confirmation. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/quitConfirm.spec.js) |
| P01-05 · Confirmer la fermeture et mémoriser ce choix. | Comparer la préférence après relance, le texte au singulier et au pluriel en français et en anglais. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/quitConfirm.spec.js) |
| P01-06 · Suivre les ressources après le redémarrage du processus de fenêtre. | Comparer le seuil des alertes, leur temporisation, le projet identifié et la remise à zéro du suivi. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/windowMemoryWatch.spec.js) |

## Fermeture de Compatibility

Une demande de fermeture limitée aux sessions en activité affiche le nombre d’agents et de terminaux, en français ou en anglais. Le test de la boîte de dialogue clique sur la case et sur Annuler, rouvre la boîte, puis clique sur la case et sur Quitter. Il rouvre le stockage du profil pour vérifier la préférence enregistrée. Les fichiers modifiés et les opérations en attente conservent leurs contrôles de fermeture propres.

## Fermeture de la fenêtre principale GPUI

La croix et la demande de fermeture du système passent par la même vérification. La boîte de dialogue propose les actions permises pour les fichiers locaux, les modifications distantes et les sessions en cours. La disponibilité de l’action est vérifiée de nouveau au moment de répondre. Le test de fenêtre `main_window_quit_prompt_cancels_then_saves_before_close` exerce l’annulation, une seconde demande pendant la première et l’enregistrement sur disque. La comparaison visuelle avec Vue, la fermeture par Alt+F4 dans l’application distribuée et la reprise d’un terminal distant après fermeture restent à valider.

### Fermer avec un terminal actif

GPUI affiche le nombre de sessions, la case « Ne plus demander » et les boutons Annuler et Quitter. Le test de fenêtre `running_quit_checkbox_cancels_then_persists_after_confirm` passe par le gestionnaire de fermeture système, coche la case, annule, puis vérifie que la fenêtre reste ouverte et que la case repart décochée. Après confirmation, il rouvre le profil et vérifie la préférence sur disque. La référence `quitConfirm.spec.js` exerce la même règle et la transmission de la valeur par le composant Vue. Le test de Compatibility clique sur les contrôles de sa boîte de dialogue et rouvre également le profil.

Pour P01-05, le test Rust `quit_confirmation_localizes_counts_and_resume_notice` et la suite Vue `quitConfirm.spec.js` vérifient le même texte pour un agent en anglais, un terminal en français, et trois agents avec six terminaux dans les deux langues. Les tests de fermeture GPUI et Compatibility complètent cette comparaison en vérifiant la préférence après réouverture du profil.

### Décompte des sessions lors de la fermeture

Le scénario P01-03 compare les totaux de `countRunning` dans Vue au décompte commun à Compatibility et GPUI. Le cas mixte comporte deux agents en terminal, deux terminaux, un chat connecté entre deux commandes et des panneaux endormis ou déconnectés. Les deux versions annoncent trois agents et deux terminaux. Un test distinct ouvre un fichier et un onglet navigateur, puis vérifie qu’un chat déconnecté ne déclenche aucune confirmation et qu’un chat connecté à un processus de test en déclenche une. Les terminaux déjà arrêtés et une reconnexion SSH mise en veille sont également couverts. La confirmation conserve le décompte initial et respecte le choix coché lorsque le dernier processus s’arrête pendant la lecture.

## Visibilité de la fenêtre

Sous Windows, GPUI utilise le signal de présentation de la fenêtre. Son moteur le déduit de la visibilité Win32 et de l’état réduit. Le bureau lit cet état à l’ouverture, ignore les notifications identiques et demande un rafraîchissement à la restauration. Le travail des agents et des terminaux continue en arrière-plan. Les deux interfaces transmettent la visibilité au collecteur des ressources et des ports. La perte de focus seule garde la fenêtre visible.

Le test GPUI `window_visibility_starts_hidden_and_restores_resource_and_port_requests` démarre avec une fenêtre de test masquée, simule les transitions, vérifie la requête de collecte et attend un relevé mémoire non nul dans la vue. Le test Compatibility `window_visibility_compatibility_follows_the_viewport_without_treating_blur_as_minimize` passe par les informations de fenêtre d’egui avec et sans focus. La suite Vue `windowVisibility.spec.js` vérifie l’état initial, la réduction, une notification dupliquée et la restauration. Un essai complémentaire sur le ZIP Windows b576 a confirmé la réduction et la restauration au niveau Win32, sur un bureau isolé. Le test de collecte ci-dessus couvre le comportement ajouté en b595.

## Démarrage du paquet Windows

Le contrôle `scripts/test-windows-desktop.py` lance le binaire extrait avec un profil temporaire et l’option normale `--renderer gpui`. Il attend la fenêtre GPUI du processus, la réduit et la restaure par messages Win32, puis lui envoie Alt+F4 et vérifie que le processus se termine avec succès. Le bureau privé reste séparé de celui de l’utilisateur. Le premier essai a utilisé [l’artefact GitHub b576](https://github.com/mindkind1337/tessel-rust/actions/runs/46586475809), après vérification du SHA-256 du ZIP. Le contrôle de packaging teste également les lecteurs PDF et Office depuis le répertoire extrait. La comparaison visuelle de la première fenêtre distribuée avec la référence Vue reste ouverte pour P01-01.

Le **ZIP local b596** (`8aeac2d`, Windows x64) a passé les tests PDF et Office, puis le test de première fenêtre GPUI avec un profil vierge. La fenêtre a été réduite, restaurée et fermée par Alt+F4. Les empreintes des deux exécutables extraits correspondent au manifeste. SHA-256 de l’archive testée : `3d800b4d54e8eec6d0bdbfc4b08398c682f5e420d741e104350c81ef66208f72`. Le [workflow GitHub b596](https://github.com/mindkind1337/tessel-rust/actions/runs/46621523740) s’est arrêté avant son étape de packaging sur un test du catalogue d’icônes.

## Comparaison du premier lancement sur Windows

Le build Vue disponible au début du relevé et le ZIP Rust b596 ont été lancés sur des bureaux Win32 privés, avec un profil neuf par essai. Vue disposait d’un canal PTY de test distinct. Les deux applications ont ouvert six terminaux PowerShell, sur trois colonnes et deux rangées. Vue a maximisé sa fenêtre et laissé le panneau droit fermé. Le ZIP b596 a ouvert une fenêtre normale de 2560 × 1600 pixels physiques et affiché le panneau Fichiers.

Après correction, Windows signale la fenêtre maximisée pour les deux moteurs Rust. À une échelle de 200 %, Vue et GPUI disposent de 3840 × 2064 pixels clients. Compatibility dispose de 3840 × 2019 pixels clients avec la barre de titre Windows. Le test du bureau vérifie le démarrage GPUI maximisé, les six sessions et le panneau droit fermé avant la réduction, la restauration et la fermeture. Les profils déjà enregistrés conservent leur choix de panneau.

Les captures ci-dessous montrent la même zone de 540 × 750 pixels du panneau gauche, sans redimensionnement, après avoir ramené les deux fenêtres à une surface cliente de 2000 × 1250. Vue regroupe les terminaux sous « Espace de travail 1 ». GPUI les présente encore dans « Unassigned sessions ». La langue initiale et les commandes du panneau diffèrent également. P01-01 reste ouvert.

| Vue | GPUI |
|---|---|
| ![Panneau gauche au premier lancement de Vue](captures/2026-12-01/vue-fresh-sidebar.png) | ![Panneau gauche au premier lancement de GPUI](captures/2026-12-01/gpui-fresh-sidebar.png) |

Depuis b599, un nouveau profil Rust sélectionne le français sur ce poste. À cette étape, les terminaux figuraient encore dans le groupe sans projet. [Vérification de la langue et nouvelle capture](LOCALIZATION_ACCESSIBILITY.md#langue-du-premier-lancement).

Depuis b602, les six terminaux ont un espace nommé au premier lancement. La sélection dans le panneau et le changement d’espace au clavier ramènent à cette grille après l’ouverture d’un dossier. Le nom est conservé à la réouverture. Les commandes et les dimensions du panneau restent à comparer pour P01-01.

La référence Vue a ensuite été recompilée depuis le commit `36f02bab` dans un clone isolé. Son panneau commence par « Projets ». Le champ « Rechercher » visible dans la première capture provenait du build local antérieur. Pour les prochaines comparaisons, utiliser le rendu recompilé ci-dessous.

![Panneau gauche de Vue compilé depuis 36f02bab](captures/2026-12-01/vue-pinned-sidebar.png)

![Six terminaux dans le premier espace GPUI b602](captures/2026-12-01/gpui-initial-workspace.png)

En b603, GPUI affiche le dossier, l’espace actif puis « 6 terminaux ». Le compteur replie sa liste. Le dossier replie tout le groupe et conserve ce choix à la réouverture. Sur le même cadrage que Vue, le titre du dossier apparaît à la même hauteur. Les lignes de terminaux sont plus espacées dans GPUI et les commandes visibles et les couleurs diffèrent encore.

![Dossier, espace et compteur de sessions dans GPUI b603](captures/2026-12-01/gpui-initial-workspace-summary.png)

Le [ZIP GitHub b599](https://github.com/mindkind1337/tessel-rust/actions/runs/46632863557) a également passé la vérification du SHA-256 et le test Windows sur bureau isolé (ouverture, réduction, restauration et fermeture). Empreinte de l’archive vérifiée : `493c8a351d6fdea01d7576ac8f44636218dbc2af03b03a6b91b6d719ce081913`.
