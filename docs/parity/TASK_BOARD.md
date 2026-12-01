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
| P10-14 | Atteindre la limite d’utilisation de l’agent affecté à une carte en cours. | Vérifier les messages avec et sans heure de reprise. Au clic, revérifier l’agent libre et éveillé du projet et de la même équipe, l’affectation et la remise des instructions. Vérifier le cas sans remplaçant et la visibilité depuis un tableau invité. |
| P10-15 | Terminer puis supprimer une dépendance de carte. | Comparer les messages pour une dépendance active, terminée ou supprimée, puis vérifier leur visibilité après la clôture de la carte. |
| P10-16 | Répondre à une décision demandée depuis une carte. | Comparer les réponses proposées, la transition après la réponse et la disponibilité des actions sur une source distante. |
| P10-17 | Déplier un rapport de réussite puis un rapport d’échec. | Comparer le résumé, la liste des fichiers, l’état ouvert et le comportement des liens dans les contextes local, SSH et invité. |
| P10-18 | Afficher le coût du travail réalisé sur une carte. | Comparer une carte sans utilisation mesurée à une carte avec utilisation. Vérifier les valeurs affichées et leur unité. |
| P10-19 | Afficher le volet de l’agent et ouvrir la revue d’une carte. | Comparer les actions dans les colonnes En cours et En revue pour une carte locale et pour une copie partagée dont la source propose la revue. |

### P10-10 · Ordre d’arrivée

Vue groupe les cartes dans `TaskBoard.vue` puis applique un tri stable par `columnSince`, avec zéro pour les dates absentes. Le test Rust `task_board_column_arrival_order_survives_reload_and_ties` vérifie la liste utilisée par Compatibility et celle transmise à GPUI après un déplacement. Pour Live Share, `task_board_arrival_order_preserves_guest_limit_and_stable_ties` vérifie que le classement intervient après la sélection des 500 cartes autorisées. Le jeu de référence [task_card_labels.json](../../tests/fixtures/task_card_labels.json) provient de cartes Vue montées avec la date locale du 8 janvier 2026 à 12 h 30. Il couvre une carte ajoutée aujourd’hui, une ancienne carte datée par son entrée en colonne, un travail de plus de 24 heures, un démarrage déduit de l’entrée en cours, une fin sans début et une carte sans date. Les six cas ont été exercés en en-US, en-CA, fr-CA et fr-FR. Le test `card_labels_match_mounted_vue_cards_in_four_locales` compare aussi les infobulles, caractère par caractère.

Dans Edge, à 260 pixels de large, le libellé français du travail terminé reste dans la carte, avec des chiffres tabulaires à 10,5 pixels. Les tests des vues Rust contrôlent les limites du libellé GPUI et le retour à la ligne dans Compatibility. La comparaison visuelle complète à données et dimensions identiques reste à effectuer.

### P10-14 · Signal du fournisseur

Le tableau utilise le résultat du tour courant de la conversation Codex native. Un tour échoué portant le code de limite ou le message reconnu produit un avis sur ses cartes en cours dans le projet actif. La reprise d’un tour efface l’avis. Les instantanés destinés aux invités excluent ce signal local. Pour une carte de Codex ou Claude natif bloquée, le bouton de relais revérifie l’affectation, l’état du tour et la disponibilité du remplaçant au clic. Il privilégie le même fournisseur parmi les conversations natives Codex ou Claude du projet. Si la source appartient à une équipe, le destinataire doit aussi en faire partie. La carte est enregistrée avant l’envoi, et un refus immédiat de la transmission rétablit l’affectation précédente. Le parcours est testé avec des conversations simulées. Claude utilise les refus de quota et les métadonnées d’erreur du fournisseur. Une fenêtre connue expire à l’heure annoncée et une confirmation de disponibilité lève l’avis. Les avertissements et le contenu textuel des messages ne déclenchent pas le relais. Les terminaux et la reprise à échéance des autres fournisseurs restent ouverts.
