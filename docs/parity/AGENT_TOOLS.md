# Outils des agents

Référence Vue `36f02bab`. Les tests indiqués utilisent des données de test. Pour chaque parcours, exécuter la référence et comparer les résultats dans les interfaces Rust applicables.

| Parcours | Critère de comparaison | Référence |
| --- | --- | --- |
| P13-01 · Activer les outils pour un agent. | Vérifier la conservation des réglages existants, la sauvegarde initiale et une deuxième installation sans changement. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/teamInstall.spec.js) |
| P13-02 · Exécuter une opération d’équipe authentifiée. | Vérifier qu’une opération valide est traitée une fois et que les requêtes invalides sont refusées. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/teamAuth.spec.js) |
| P13-03 · Lire simultanément la boîte de réception. | Comparer les identifiants remis aux deux lecteurs et vérifier que les messages suivants restent accessibles. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/teamInboxRace.spec.js) |
| P13-04 · Démarrer, lire, arrêter et libérer un agent de travail. | Comparer le résultat transmis au responsable, les arguments refusés et le comportement hors équipe. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/teamWorkers.spec.js) |
| P13-05 · Autoriser puis arrêter le pilotage du navigateur. | Vérifier le périmètre de la page et la révocation de la destination de téléchargement au clic sur Arrêter. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/agentBrowser.spec.js) |
| P13-06 · Lancer un outil dont les arguments contiennent des espaces. | Comparer arguments vides, guillemets et chemins Windows, puis le résultat et le code de sortie du processus. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/agentTools.spec.js) |

## Comparaison du traitement unique des requêtes (P13-02)

Vérification du 1er décembre avec la référence Vue `36f02bab` et le port Rust issu de `8540abf`. Les deux implémentations ont traité une opération de liste autorisée et refusé une répétition de la même requête. Les cas de signature invalide et de périmètre incorrect ont également été exercés. Dans le courtier Rust, la requête valide reçoit sa réponse et la file reste vide après les refus.

| Vérification | Résultat |
| --- | --- |
| Vue, `src/main/__tests__/teamAuth.spec.js` | 3 tests réussis. Acceptation unique, contexte de la requête, capacité du cache et signatures invalides. |
| Rust, `team_mcp_auth::tests::` | 4 tests réussis. Identité du volet, projet, durée de validité et révocation. |
| Rust, `team_mcp_broker::tests::` | 9 tests réussis. Transport local, réponse authentifiée et refus avant transmission. |
| Rust, `teams_relay::tests::` | 10 tests réussis, dont la saturation du cache et la conservation de la protection des requêtes déjà reçues. |

La comparaison porte sur le résultat de l’autorisation et de la remise unique. Les commandes des agents, le parcours d’approbation visuel et les autres opérations ont leurs propres vérifications.
