# Mode conception du navigateur

Référence Vue épinglée dans le plan. Voir [BrowserPane.vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/components/BrowserPane.vue) et [DesignModePanel.vue](https://github.com/mindkind1337/tessel/blob/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src/components/DesignModePanel.vue).

| Scénario | Validation attendue |
|---|---|
| P14-DM-01 · Capturer une page visible | Vérifier le bouton désactivé sur une page vierge, la miniature, les dimensions, la copie des pixels, le retrait et l’isolation entre deux onglets. Répéter en panneau central et latéral. |
| P14-DM-02 · Annoter un élément | Sélectionner un élément sur une page synthétique, ajouter une question ou une demande de modification, éditer le commentaire puis annuler une deuxième sélection. Vérifier le texte, la capture et la limite de 20 annotations. |
| P14-DM-03 · Transmettre les annotations | Comparer la copie du retour et son envoi explicite à la cible choisie. Vérifier la conservation des éléments en cas d’échec et le retrait des seuls éléments effectivement envoyés. |

Le lot b579 couvre la capture de page sous Windows dans GPUI. Les scénarios restent ouverts jusqu’à la comparaison Vue/Rust de chaque critère.

### Capture Windows

Le clic sur la caméra dans un bureau isolé a produit un PNG de 658 × 1148 pixels. L’image contient 3 252 pixels de la couleur exacte du filet bleu du document HTML synthétique. La miniature, les dimensions et les deux actions sont visibles dans le panneau. La comparaison de toute la fenêtre, page WebView2 comprise, reste ouverte.

![Capture de page dans le panneau latéral Rust](captures/2026-12-01/gpui-camera-tray-b579.png)
