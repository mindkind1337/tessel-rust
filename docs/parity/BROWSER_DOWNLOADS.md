# Téléchargements du navigateur

Inventaire initial du domaine P14. Référence Vue : `36f02bab`, gestionnaire `browserGuest.js`, service `browserDownloads.js` et tests `browserDownloads.spec.js`. Dans Rust, voir [browser.rs](../../src/browser.rs), dont les tests de collision et de changement de projet, et les bancs Windows `--self-test-browser` et `--self-test-agent-browser`. Comparer sur une session locale avec documents synthétiques.

- **P14-DL-01** Téléchargement manuel dans un onglet propriétaire. Comparer le dialogue de destination et les octets du PDF direct, authentifié et blob dans un profil de test.
- **P14-DL-02** Téléchargement depuis un onglet contrôlé par un agent. Vérifier l’absence de dialogue, le dossier par défaut, le nom demandé et le chemin retourné à l’agent.
- **P14-DL-03** Deux téléchargements simultanés avec le même nom. Créer un fichier entre la sélection et la fin du transfert, puis vérifier son contenu et le nom du nouveau fichier.
- **P14-DL-04** Progression, annulation et interruption. Vérifier les compteurs et états de chaque onglet, puis la visibilité de l’erreur et le nettoyage des fichiers partiels.
- **P14-DL-05** Changement de projet pendant un transfert. Changer de projet durant un transfert lent puis vérifier le dossier final, les droits d’accès et les notifications du projet initial.
