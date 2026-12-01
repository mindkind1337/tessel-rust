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

Une demande de fermeture limitée aux sessions en activité affiche le nombre d’agents et de terminaux, en français ou en anglais. Le test de la boîte de dialogue clique sur la case et sur Annuler, rouvre la boîte, puis clique sur la case et sur Quitter. Il rouvre le stockage du profil pour vérifier la préférence enregistrée. Les fichiers modifiés et les opérations en attente conservent leurs contrôles de fermeture propres. La validation de P01-03 à P01-05 dans la fenêtre GPUI reste ouverte.

## Fermeture de la fenêtre principale GPUI

La croix et la demande de fermeture du système passent par la même vérification. La boîte de dialogue propose les actions permises pour les fichiers locaux, les modifications distantes et les sessions en cours. La disponibilité de l’action est vérifiée de nouveau au moment de répondre. Le test de fenêtre `main_window_quit_prompt_cancels_then_saves_before_close` exerce l’annulation, une seconde demande pendant la première et l’enregistrement sur disque. La comparaison visuelle avec Vue, la fermeture par Alt+F4 dans l’application distribuée et la reprise d’un terminal distant après fermeture restent à valider.
