# Langue et accessibilité

Premier inventaire du domaine P20 au commit Vue `36f02bab`. Les chemins sont relatifs à `src/`.

| Parcours | Critère de comparaison | Référence Vue |
| --- | --- | --- |
| P20-01 · Lancer en langue système puis choisir explicitement le français ou l’anglais. | Comparer la priorité des langues et la mise à jour des menus pendant la session. | `main/__tests__/i18n.spec.js` |
| P20-02 · Passer les réglages du français à l’anglais. | Comparer les titres, groupes et choix visibles avant et après le changement. | `renderer/src/__tests__/settingsI18n.spec.js` |
| P20-03 · Rechercher un réglage en français et par son titre anglais. | Vérifier les résultats pour les lignes traduites et les noms de pages. | `renderer/src/__tests__/settingsI18n.spec.js` |
| P20-04 · Afficher les messages localisés avec variables, pluriels et traduction manquante. | Comparer l’interpolation, le choix de la forme et le retour au texte anglais. | `main/__tests__/i18n.spec.js` |
| P20-05 · Comparer les libellés français dans toute l’interface. | Vérifier la couverture des clés utilisées, la conservation des variables et la terminologie des panneaux. | `renderer/src/__tests__/i18n.spec.js` |
| P20-06 · Lire une heure de reprise de quota selon les paramètres régionaux. | Comparer heure seule, jour de semaine et date plus éloignée selon la langue et le fuseau. | `shared/__tests__/limitReset.spec.js` |
| P20-07 · Parcourir une liste de sélection au clavier et avec les technologies d’assistance. | Vérifier les noms, le lien avec la liste, l’option active, les éléments désactivés et l’état ouvert ou fermé. | `renderer/src/components/ui/ThemedSelect.vue` |
| P20-08 · Activer la réduction des animations. | Comparer les indicateurs d’activité de l’agent dans le tableau de bord et vérifier que l’état reste lisible. | `renderer/src/components/AgentDashboardRunning.vue` |
