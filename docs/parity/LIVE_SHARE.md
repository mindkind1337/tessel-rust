# Partage en direct

Référence Vue `36f02bab`. Les tests indiqués utilisent des données de test. Pour chaque parcours, exécuter la référence et comparer les résultats dans les interfaces Rust applicables.

| Parcours | Critère de comparaison | Référence |
| --- | --- | --- |
| P17-01 · Inviter deux personnes à des projets distincts. | Comparer le projet présélectionné et les ressources visibles pour chaque personne. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/liveShareInvites.spec.js) |
| P17-02 · Révoquer une invitation ou atteindre sa limite. | Comparer expiration, nombre d’utilisations, connexions déjà ouvertes et comportement des autres invitations. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/liveShareInvites.spec.js) |
| P17-03 · Accorder puis retirer la saisie dans le terminal. | Comparer le mode observateur, les entrées autorisées et le code de vérification des deux participants. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/liveShareSession.spec.js) |
| P17-04 · Parcourir les fichiers distants depuis une session invitée. | Comparer dossiers masqués, liens, fichiers ignorés et indicateurs de lecture seule. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/liveShareRemoteFiles.spec.js) |
| P17-05 · Vérifier le périmètre des opérations invitées. | Comparer les droits requis, les chemins relatifs renvoyés et les messages de refus pour un autre projet. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/liveShareRequests.spec.js) |
| P17-06 · Rejoindre le partage après un redémarrage. | Comparer reconnexion de l’invité, réutilisation de l’invitation et reprise lorsque le tunnel doit être recréé. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/liveShareRestart.spec.js) |
| P17-07 · Coller un fichier dans le terminal partagé. | Comparer la livraison dans le volet prévu, le refus après révocation et le retour dans les actions récentes. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/liveSharePaste.spec.js) |
