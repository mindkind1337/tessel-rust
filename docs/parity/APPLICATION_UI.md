# Interface de l’application

Référence Vue `36f02bab`. Les chemins ci-dessous sont relatifs à `src/renderer/src/`. Chaque comparaison doit utiliser les mêmes dimensions, thème, langue et données de départ.

| Parcours | Critère de comparaison | Source Vue |
| --- | --- | --- |
| P02-01 · Changer le thème de l’application. | Comparer les couleurs de surface, de bordure et de texte sur les mêmes écrans, puis la persistance au redémarrage. | `__tests__/themes.spec.js` |
| P02-02 · Redimensionner la barre d’outils. | Comparer les actions visibles, leur ordre et les commandes placées dans le menu de débordement. | `__tests__/toolbarFit.spec.js` |
| P02-03 · Rétrécir puis agrandir la barre d’état. | Comparer les libellés de statut aux seuils de 900 et 500 pixels logiques, les icônes seules et les éléments masqués dans les réglages. | `components/StatusBar.vue` |
| P02-04 · Ouvrir la palette de commandes au clavier. | Comparer l’emplacement, le focus de recherche, la ligne sélectionnée, les raccourcis affichés et la fermeture. | `components/CommandPalette.vue` |
| P02-05 · Ouvrir le menu contextuel d’un volet au bord de la fenêtre. | Comparer la position, la sélection, les séparateurs, les états désactivés et la fermeture par clic extérieur. | `components/PaneContextMenu.vue` |
| P02-06 · Parcourir les onglets du panneau latéral en largeur réduite. | Comparer l’indicateur de sélection, le débordement des libellés et la largeur laissée au contenu. | `components/SidePanel.vue` |
| P02-07 · Changer de vue dans un volet contenant plusieurs onglets. | Comparer le texte tronqué, les icônes, l’onglet actif et les boutons de fermeture. | `components/ViewTabs.vue` |
| P02-08 · Ouvrir une boîte de confirmation. | Comparer le fond atténué, les dimensions et les actions principales et secondaires au clavier et à la souris. | `components/ConfirmDialog.vue` |
| P02-09 · Ouvrir et refermer une liste de sélection. | Vérifier le thème du menu, la valeur sélectionnée, le placement et la restitution du focus. | `components/ui/ThemedSelect.vue` |
| P02-10 · Afficher une page dans le navigateur latéral et central. | Comparer les barres et la page à taille de fenêtre égale, le champ d’adresse, le retour à la ligne des boutons et les limites du contenu. | `components/BrowserPane.vue` |

## Marque de la barre de titre

La référence Vue dessine six carrés dans une zone de 16 × 16 pixels logiques. Les trois carrés de la première ligne forment la barre du T. Deux carrés centrés forment sa tige et un carré clair occupe le coin inférieur droit. GPUI et Compatibility utilisent désormais les mêmes coordonnées et les mêmes couleurs en développement et en production. Les douze combinaisons de position et de couleur ont été comparées au SVG du commit Vue `36f02bab`. Cette vérification couvre le logo. La comparaison du reste de la barre reste ouverte.
