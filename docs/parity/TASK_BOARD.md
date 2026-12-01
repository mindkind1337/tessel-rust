# Tableau des tâches

Référence Vue au commit `36f02bab`. Les comportements proviennent de `src/renderer/src/__tests__/TaskBoard.spec.js`, `taskBoardStore.spec.js`, `taskBoardSource.spec.js` et `src/main/__tests__/taskBoardPersistence.spec.js`. Chaque ligne demande une comparaison dans les deux moteurs Rust.

| Scénario | Parcours | Résultat à vérifier |
| --- | --- | --- |
| P10-01 | Ouvrir deux projets et consulter leurs tableaux. | Vérifier l’ordre des quatre colonnes et l’isolation des cartes par espace de travail. |
| P10-02 | Créer une tâche, puis essayer un titre vide. | La carte au titre nettoyé apparaît dans le projet actif, en première colonne et sans agent. Un titre vide ne crée aucune carte. |
| P10-03 | Renommer une carte avant et après son démarrage. | En première colonne, enregistrer le titre modifié puis tenter un titre blanc. Vérifier le maintien du titre et la disparition de la commande après le démarrage. |
| P10-04 | Déplacer une carte entre colonnes puis rouvrir une tâche terminée. | Vérifier le glisser-déposer, le premier démarrage, la date de fin et sa suppression à la réouverture. |
| P10-05 | Affecter un agent, changer d’agent puis retirer l’affectation. | Comparer le sélecteur dans les deux premières colonnes, le nom affiché dans les deux dernières et le libellé de repli pour un volet sans titre. |
| P10-06 | Utiliser le menu agent pendant un déplacement possible. | Le clic dans le menu permet la sélection sans déclencher le glissement de la carte. |
| P10-07 | Supprimer une carte puis supprimer plusieurs tâches terminées. | Vérifier la suppression individuelle dans chaque colonne et la conservation des cartes non sélectionnées lors de la suppression groupée. |
| P10-08 | Modifier une seule tâche pendant que le tableau est ouvert. | Vérifier que les autres cartes conservent leur identité et leur état interactif pendant la mise à jour. |
| P10-09 | Fermer puis rouvrir le tableau avec des données existantes. | Tester la restauration depuis un tableau et une enveloppe tasks, puis le démarrage avec un fichier vide ou absent. |
| P10-10 | Trier les cartes après plusieurs arrivées dans une colonne. | Vérifier l’ordre d’arrivée, la date affichée pour une ancienne carte et la durée visible sur une carte terminée. |
| P10-11 | Observer le chargement, une lecture en échec puis le tableau vide. | Distinguer les trois états et vérifier que le tableau local reste utilisable après un échec de lecture. |
| P10-12 | Consulter le tableau partagé en lecture seule puis arrêter le partage. | Seules les cartes de la source distante sont visibles. Vérifier les commandes disponibles et le message de fin de partage. |
| P10-13 | Modifier une carte partagée selon les permissions de la source. | Vérifier que chaque mutation autorisée est envoyée à sa source et que le tableau local reste intact. |

### P10-10 · Ordre d’arrivée

Vue groupe les cartes dans `TaskBoard.vue` puis applique un tri stable par `columnSince`, avec zéro pour les dates absentes. Le test Rust `task_board_column_arrival_order_survives_reload_and_ties` vérifie la liste utilisée par Compatibility et celle transmise à GPUI après un déplacement. Pour Live Share, `task_board_arrival_order_preserves_guest_limit_and_stable_ties` vérifie que le classement intervient après la sélection des 500 cartes autorisées. La comparaison des dates et durées affichées reste ouverte.
