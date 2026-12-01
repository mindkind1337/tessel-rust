# Identifiants et autorisations

Référence Vue `36f02bab`. Les tests indiqués utilisent des données de test. Pour chaque parcours, exécuter la référence et comparer les résultats dans les interfaces Rust applicables.

| Parcours | Critère de comparaison | Référence |
| --- | --- | --- |
| P16-01 · Importer un CSV de test et rouvrir le coffre. | Comparer les champs entre guillemets, le stockage protégé et les données visibles dans la liste. Utiliser uniquement des comptes fictifs. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/browserPasswords.spec.js) |
| P16-02 · Chercher un compte enregistré. | Comparer la recherche par site et nom d’utilisateur, le total, le résultat vide et le chargement d’une longue liste. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/browserPasswords.spec.js) |
| P16-03 · Autoriser un agent pour un compte précis. | Comparer l’état initial, le consentement par compte et la vérification de l’origine exacte du site. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/browserPasswords.spec.js) |
| P16-04 · Utiliser le coffre pendant un partage. | Comparer la page privée de l’hôte, la page partagée et l’onglet invité, avec et sans demande d’un agent. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/browserPasswords.spec.js) |
| P16-05 · Ouvrir un coffre de test endommagé. | Vérifier le refus de l’opération et la confidentialité de l’erreur affichée. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/main/__tests__/browserPasswords.spec.js) |
| P16-06 · Supprimer un compte depuis la liste. | Vérifier la confirmation, son annulation et la suppression après acceptation. | [Référence Vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/__tests__/browserPasswords.spec.js) |
