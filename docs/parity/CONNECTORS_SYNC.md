# Comptes, connecteurs et synchronisation

Référence Vue `36f02bab`. Les tests indiqués utilisent des données de test. Pour chaque parcours, exécuter la référence et comparer les résultats dans les interfaces Rust applicables.

| Parcours | Critère de comparaison | Référence |
| --- | --- | --- |
| P18-01 · Se connecter au compte Tessel depuis les réglages. | Comparer le retour du navigateur externe et la remise unique de la session au bon processus. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/tesselAccount.spec.js) |
| P18-02 · Perdre la connexion réseau pendant une session. | Vérifier que le compte reste connecté hors ligne et comparer le traitement d’un refus d’authentification du serveur. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/tesselAccount.spec.js) |
| P18-03 · Annuler une connexion en cours et revenir aux réglages. | Comparer l’état du formulaire, la reprise si la demande est encore en attente et l’arrêt du suivi quand la page ferme. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/settingsTesselAccount.spec.js) |
| P18-04 · Ouvrir GitHub dans un projet. | Comparer l’état de connexion, les demandes de fusion du dépôt, leurs filtres et le détail des vérifications. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/githubService.spec.js) |
| P18-05 · Connecter Linear et consulter ses tickets. | Comparer les filtres, le cache et la conservation de la connexion précédente après une erreur. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/linearService.spec.js) |
| P18-06 · Activer la synchronisation des réglages. | Comparer la confirmation de la phrase, le cas hors ligne et le cas où le stockage sécurisé est indisponible. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/settingsTesselSync.spec.js) |
| P18-07 · Restaurer une copie synchronisée de test. | Comparer la vérification du compte et du format, et le refus d’une copie altérée sans remplacer les réglages locaux. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/settingsSync.spec.js) |
