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
