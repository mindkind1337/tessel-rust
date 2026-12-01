# Distribution et mises à jour

Référence Vue au commit `36f02bab`. Les vérifications d’installation demandent un profil de test isolé et le paquet réellement distribué.

| Parcours | Critère de comparaison | Référence |
| --- | --- | --- |
| P19-01 · Installer Tessel sur Windows x64 dans le dossier de son choix. | Comparer l’assistant par utilisateur, le nom du produit, l’icône et les raccourcis Bureau et menu Démarrer. | `package.json` |
| P19-02 · Désinstaller puis réinstaller sur le même compte. | Vérifier que la désinstallation conserve les données utilisateur et que la réinstallation les retrouve. | `package.json` |
| P19-03 · Démarrer une copie distribuée sur un poste de test. | Vérifier la présence des ressources de terminal et de l’hôte, la disponibilité de la CLI et l’ouverture d’un PTY depuis l’application installée. | `package.json` |
| P19-04 · Vérifier les mises à jour dans une version installée ou de développement. | Comparer la disponibilité de la vérification et la persistance de la date de dernière réponse dans les états successifs. | `src/main/__tests__/updater.spec.js` |
| P19-05 · Suivre un téléchargement de mise à jour. | Comparer le numéro de version, la progression et l’apparition du bouton de redémarrage une fois le téléchargement terminé. | `src/renderer/src/__tests__/updateCard.spec.js` |
| P19-06 · Masquer un téléchargement puis une mise à jour prête. | Vérifier quand la carte revient et la mémorisation du choix pour cette version. | `src/renderer/src/__tests__/updateCard.spec.js` |
| P19-07 · Lire les notes de version et reporter l’installation. | Comparer listes et liens, rendu sûr du HTML, ouverture du lien de publication et disponibilité de Fermer pendant l’installation. | `src/renderer/src/__tests__/updateDialog.spec.js` |
| P19-08 · Vérifier les nouveaux commits dans une copie de développement. | Comparer le nombre de commits, le build, la liste des changements et le résultat sans réseau ou sans branche suivie. | `src/main/__tests__/devUpdate.spec.js` |
| P19-09 · Mettre à jour une copie de développement modifiée. | Comparer une avance rapide propre, une modification locale sans conflit et le refus lorsque les deux versions touchent le même fichier. | `src/main/__tests__/devUpdate.spec.js` |
| P19-10 · Déterminer si un redémarrage de développement est nécessaire. | Comparer une modification à chaud de l’interface, une modification du processus principal et les changements déjà présents au lancement. | `src/main/__tests__/devUpdate.spec.js` |
