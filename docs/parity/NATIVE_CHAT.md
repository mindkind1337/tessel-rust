# Conversations natives

Inventaire initial du domaine P12 au commit Vue `36f02bab`. Les chemins sont relatifs à `src/`. Chaque parcours reste à comparer dans GPUI et Compatibility.

| Parcours | Résultat attendu | Référence |
| --- | --- | --- |
| P12-01 · Ouvrir un nouveau fil Codex et demander la liste des commandes. | Vérifier l’initialisation du fil, les paramètres du projet et le chargement des capacités disponibles à la demande. | `main/chat/__tests__/codexChat.spec.js` |
| P12-02 · Envoyer un message à un agent libre puis pendant un tour. | Comparer l’envoi immédiat, la mise en attente et la remise du message après la fin du tour. | `main/chat/__tests__/chatHeldMessages.spec.js` |
| P12-03 · Modifier ou retirer un message en attente. | Vérifier que seule la version finale est remise et qu’un retrait persiste après la fin du tour. | `main/chat/__tests__/chatHeldMessages.spec.js` |
| P12-04 · Envoyer immédiatement une instruction pendant un tour puis interrompre. | Comparer l’acceptation dans le tour courant ou le suivant et vérifier que l’instruction ne part qu’une fois. | `main/chat/__tests__/chatSteer.spec.js` |
| P12-05 · Ajouter une image à une conversation. | Comparer les formats reconnus par leurs octets, la taille affichée, le nom et le traitement d’un contenu invalide. | `main/chat/__tests__/chatImages.spec.js` |
| P12-06 · Coller du texte ou une image dans la zone de saisie. | Comparer le collage texte simple et le collage depuis le menu, puis vérifier que le même événement est traité une fois. | `renderer/src/chat/orca/composables/__tests__/use-native-chat-composer-paste.spec.js` |
| P12-07 · Naviguer au clavier dans le sélecteur de commandes. | Comparer Entrée, Tab, Échap et la composition IME. Vérifier le cas où le sélecteur ne propose aucun résultat. | `renderer/src/chat/orca/composables/__tests__/use-native-chat-composer-keydown.spec.js` |
| P12-08 · Lire un ancien message et changer d’onglet. | Comparer la restauration du défilement et le rattachement en fin de conversation lorsque le contenu se réduit. | `renderer/src/chat/orca/composables/__tests__/use-native-chat-transcript-scroll.spec.js` |
| P12-09 · Charger des messages plus anciens. | Vérifier le déclenchement du chargement et la présence du contrôle manuel lorsque l’observation automatique est indisponible. | `renderer/src/chat/orca/composables/__tests__/use-native-chat-older-history-autoload.spec.js` |
| P12-10 · Déplacer un travail Claude en arrière-plan. | Vérifier son état à la fin du tour principal et sa clôture lors de la notification correspondante. | `main/chat/__tests__/claudeBackgroundTasks.spec.js` |
| P12-11 · Recevoir une trame Claude illisible, puis la fin du tour. | Vérifier que la conversation quitte l’état de travail et reste utilisable après l’erreur de lecture. | `main/chat/__tests__/claudeChatFrameGuard.spec.js` |
| P12-12 · Afficher les commandes et capacités annoncées par le fournisseur. | Comparer les catégories, les doublons et les entrées mal formées. Vérifier que la liste conserve les capacités valides. | `main/chat/__tests__/commands.spec.js` |
