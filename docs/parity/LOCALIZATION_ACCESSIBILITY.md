# Langue et accessibilité

## Langue du premier lancement

Sur le poste Windows de comparaison, les langues d’affichage sont `fr-FR` puis `en-US`. Vue et GPUI ouvrent un profil vierge en français. Rust examine les langues dans l’ordre, accepte les variantes régionales de l’anglais et du français, puis utilise l’anglais si la liste est vide ou sans langue prise en charge. Au redémarrage, le profil reprend la langue enregistrée. Le choix « Système » relit les langues de Windows à chaque démarrage. Un choix manuel reste actif même si la langue sélectionnée correspond déjà à celle du système. Les profils enregistrés avant b600 conservent leur langue et peuvent activer le suivi dans les réglages.

Les deux suites de référence Vue couvrent 23 tests. Les tests Rust vérifient les priorités inversées, les langues non prises en charge, les variantes régionales et la réouverture après un choix manuel. Le [panneau gauche au premier lancement](captures/2026-12-01/gpui-fresh-sidebar-fr.png) a été capturé sur un bureau isolé, avec six sessions et sans réglages préexistants.

## Parcours à comparer

Le test GPUI clique successivement sur English, Français et Système dans la page Général. Après chaque clic, il contrôle la langue utilisée par la fenêtre et le mode enregistré sur disque. Le test Compatibility clique sur la case de langue système et rouvre le profil. Un test de stockage recharge aussi un profil automatique dont la langue en cache diffère de la langue de Windows. La comparaison des menus traduits du parcours P20-01 reste ouverte.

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
