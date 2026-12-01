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
