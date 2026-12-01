# Terminaux d’agent

Inventaire initial du domaine P07 au commit Vue `36f02bab`. Chaque parcours doit être exercé avec les deux interfaces Rust. Les tests cités sont les références Vue sous `src/`.

| Scénario | Résultat à comparer | Référence |
| --- | --- | --- |
| P07-01 · Choisir un agent absent dans le catalogue local. | Comparer les moyens d’installation proposés pour chaque préréglage et les conditions de confirmation. | `main/__tests__/agentInstalls.spec.js` |
| P07-02 · Lancer un agent depuis un projet SSH après détection. | Vérifier le programme trouvé sur l’hôte, le répertoire du projet et le comportement si la détection est absente ou échoue. | `renderer/src/__tests__/remoteAgentLaunch.spec.js` |
| P07-03 · Installer un agent sur un hôte distant avec des outils différents. | Comparer les choix pour Claude et Antigravity et le message affiché lorsque les outils de téléchargement manquent. | `renderer/src/__tests__/remoteAgentInstalls.spec.js` |
| P07-04 · Installer un paquet npm sur un hôte distant. | Comparer le chemin proposé lorsque le préfixe appartient à l’utilisateur ou au système. | `renderer/src/__tests__/remoteAgentInstalls.spec.js` |
| P07-05 · Reprendre deux agents lancés dans le même répertoire. | Vérifier que chaque volet retrouve son propre identifiant de conversation parmi les sessions apparues après le lancement. | `main/__tests__/agentResume.spec.js` |
| P07-06 · Reprendre avec un identifiant absent, incomplet ou invalide. | Vérifier le retour à un lancement neuf et les arguments exacts pour chaque fournisseur. | `renderer/src/__tests__/agentResumeLine.spec.js` |
| P07-07 · Rouvrir une conversation Kimi ou Copilot. | Vérifier la détection de l’identifiant depuis les fichiers de session propres au fournisseur et le cas du fichier absent. | `main/__tests__/agentResume.spec.js` |
| P07-08 · Reprendre Codex sur un hôte distant. | Comparer les arguments passés selon la présence de l’ancienne session et le choix de reprendre ou de démarrer à neuf. | `renderer/src/__tests__/remoteAgentLaunch.spec.js` |
| P07-09 · Taper au clavier pendant l’apparition de la demande de confirmation d’une commande. | Comparer la restitution du clavier, le clic explicite, Tab et Maj+Tab, ainsi que le comportement sur un poste invité. | `renderer/src/__tests__/agentCommandApproval.spec.js` |
