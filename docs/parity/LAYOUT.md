# Disposition des panneaux

Inventaire initial de P06 pour la [référence Vue épinglée](https://github.com/mindkind1337/tessel/tree/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src). Les validations nécessitent une même disposition et une même taille de fenêtre dans les deux versions.

| Parcours | Critère | Source Vue |
|---|---|---|
| P06-01 · Ajouter des terminaux dans une fenêtre large puis étroite. | Comparer la forme automatique, l’ordre par rangée, les cellules égales et la dernière rangée étirée. | paneGrid.js |
| P06-02 · Redimensionner au pointeur des séparateurs horizontaux et verticaux dans des grilles imbriquées. | Vérifier la longueur du split net des séparateurs, les minima de 325 et 156 pixels et les deux voisins affectés. | components/PaneGrid.vue |
| P06-03 · Atteindre un séparateur au clavier et utiliser les quatre flèches. | Vérifier le sens selon l’orientation, le pas de deux points de pourcentage et le minimum de 5 % pour chaque voisin. | components/PaneGrid.vue |
| P06-04 · Scinder, fermer, déplacer et redisposer des panneaux en cours de session. | Comparer l’identité des terminaux, le contenu déjà affiché et le maintien de la session pendant chaque opération. | components/PaneGrid.vue |
| P06-05 · Redisposer la grille du projet puis celle d’une copie de tâche. | Vérifier que seules les feuilles de la vue active sont redisposées et que les autres sessions conservent leur grille. | paneGrid.js |
| P06-06 · Restaurer une disposition manuelle puis revenir à une disposition automatique. | Vérifier les modes par vue, l’ancien champ manualSizes et la disparition des modes de vues fermées. | paneGrid.js |
| P06-07 · Glisser les bordures de la barre latérale et du panneau droit, replier puis rouvrir. | Comparer les limites selon la taille de la fenêtre, la largeur restaurée et la place réservée aux terminaux. | layoutLimits.js, __tests__/layoutLimits.spec.js |
| P06-08 · Maintenir un glissement de barre latérale, faire une pause, puis relâcher. | Vérifier que le PTY conserve ses dimensions pendant le glissement et est ajusté une fois après le relâchement. | __tests__/terminalFitLayoutDrag.spec.js |
| P06-09 · Ouvrir la grille partagée d’un projet avec une copie de tâche et un panneau plein écran. | Comparer la grille de la vue affichée, les types de panneaux et le traitement d’une sélection absente de l’arbre. | liveShareLayout.js, __tests__/liveShareLayout.spec.js |

### P06-03 · Vérification du 1er décembre 2026

Le composant Vue de référence et le test Rust `split_divider_keyboard_resizes_only_its_axis_and_persists` ont été exercés avec deux panneaux de même taille, côte à côte puis superposés. Dans chaque orientation, la flèche perpendiculaire conserve 50/50. Une pression dans l’axe donne 52/48. En sens inverse, le mouvement s’arrête à 6/94 et repart à 8/92. Le test GPUI vérifie le changement de focus et relit les proportions dans le fichier de disposition. Le test `compatibility_divider_keyboard_matches_reference_and_saves` traverse les contrôles par Tab dans le panneau de travail egui, envoie les flèches et relit le fichier sauvegardé après chaque étape. Dans les deux orientations, les proportions concordent avec Vue et le Tab suivant quitte le séparateur.
