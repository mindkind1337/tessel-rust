# Fichiers distants

Parcours de référence au commit Vue `36f02bab`. Chaque ligne indique le résultat à vérifier lors de la comparaison avec Rust.

| Parcours | Critère | Test Vue dans `src/main/__tests__/` |
| --- | --- | --- |
| P09-01 · Parcourir le dossier personnel de l’hôte avant d’ajouter un projet. | Vérifier les dossiers masqués, leur ordre et le retour d’erreur distinct pour un fichier et un dossier manquant. | `remoteFsAddProject.spec.js` |
| P09-02 · Initialiser ou cloner un projet dans le dossier choisi. | Comparer les chemins créés et le refus de réutiliser un dossier non vide. | `remoteFsAddProject.spec.js` |
| P09-03 · Déplier une chaîne de dossiers dans l’explorateur. | Vérifier le regroupement des lectures, les dossiers en premier et le masquage de .git. | `remoteFs.spec.js` |
| P09-04 · Consulter et enregistrer un fichier modifié sur le serveur. | Comparer la sauvegarde atomique avec version attendue et la conservation de la version concurrente en cas de conflit. | `remoteFs.spec.js` |
| P09-05 · Créer, renommer, déplacer et supprimer des entrées distantes. | Vérifier les noms spéciaux, les collisions, le refus de déplacer un dossier dans lui-même et la corbeille de l’hôte. | `remoteFs.spec.js` |
| P09-06 · Déposer un fichier local dans un dossier distant. | Comparer les octets reçus et le refus d’écraser un fichier ou un dossier déjà présent. | `remoteFs.spec.js` |
| P09-07 · Chercher par nom et par contenu dans une copie de travail partielle. | Comparer les correspondances littérales et la recherche sous un dossier à caractères accentués. | `remoteFs.spec.js` |
| P09-08 · Actualiser un fichier ou un projet après une modification sur l’hôte. | Vérifier les chemins signalés par le suivi et l’actualisation lorsque plusieurs dossiers sont ouverts. | `remoteFs.spec.js` |
| P09-09 · Traiter une racine annoncée vide par le service distant. | Comparer la vérification secondaire et le choix du transport suivant pour un dossier réellement vide et pour un résultat incomplet. | `remoteFsDaemonEmpty.spec.js` |
| P09-10 · Annuler une demande de connexion, puis rouvrir les fichiers. | Comparer le délai avant la prochaine sollicitation automatique et la reprise immédiate demandée par l’utilisateur. | `remoteFsAuthCancel.spec.js` |
| P09-11 · Consulter les fichiers pendant une opération d’agent sur le même hôte. | Vérifier que la vérification de l’agent peut répondre pendant une lecture de fichiers et que la connexion initiale ne demande les identifiants qu’une fois. | `remoteFsLanes.spec.js` |
| P09-12 · Télécharger depuis un projet SSH partagé en tant qu’invité. | Comparer les octets pour les fichiers binaires et vides, et vérifier la réutilisation de la connexion ouverte de l’hôte. | `remoteFsGuest.spec.js` |
| P09-13 · Rechercher et sauvegarder un fichier distant en tant qu’invité. | Comparer le filtrage des chemins ignorés, des liens et dépôts imbriqués, puis le refus d’une sauvegarde avec une version périmée. | `remoteFsGuest.spec.js` |
