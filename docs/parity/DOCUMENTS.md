# Aperçus de documents

Inventaire initial de P15, relevé le 1er décembre 2026 sur la [référence Vue](https://github.com/mindkind1337/tessel/tree/36f02babd0c4b948ec04caf279cc704101472418/src/renderer/src). Les composants se trouvent dans `components/` et les tests dans `__tests__/`. Les comparaisons utilisent les mêmes données synthétiques dans Vue et Rust.

| Scénario | Parcours | Critère de validation | Source Vue |
|---|---|---|---|
| P15-01 | Ouvrir un PDF multipage dont les pages ont des largeurs différentes. | Vérifier le nombre de pages, l’ajustement à la plus large et le recalcul après redimensionnement. | PdfView.vue |
| P15-02 | Faire défiler un PDF long, zoomer et changer de document pendant le rendu. | Vérifier les paliers de 25 %, les bornes de 25 à 400 %, la netteté et l’absence de pages du fichier précédent. | PdfView.vue |
| P15-03 | Ouvrir un PDF endommagé et des PDF de test contenant un script ou un formulaire XFA. | Vérifier le message de lecture impossible et la désactivation des scripts et des formulaires XFA. | PdfView.vue, officeDocs.spec.js |
| P15-04 | Ouvrir un DOCX avec titres, listes imbriquées, tableau et liens. | Comparer les niveaux, styles gras et italiques, sauts de ligne et cellules. Tester un lien Web et un lien fichier rendu en texte. | DocView.vue, officeDocs.spec.js |
| P15-05 | Ouvrir un ODT avec espaces, titres, listes et tableau, puis un document vide. | Comparer le texte, les liens, la structure et le message du document sans texte. | DocView.vue, officeDocs.spec.js |
| P15-06 | Parcourir des présentations PPTX et ODP avec plusieurs diapositives, puis une présentation vide. | Vérifier l’ordre du document, le contenu de chaque diapositive et le message sans diapositive. | DocView.vue, officeDocs.spec.js |
| P15-07 | Ouvrir des classeurs XLSX et ODS avec plusieurs feuilles et des lignes répétées. | Changer de feuille. Comparer cellules affichées, état vide, limite de lignes, nombre de lignes supplémentaires et mention lecture seule. | SheetView.vue, officeDocs.spec.js |
| P15-08 | Lire un fichier audio et une vidéo en local puis sur SSH. | Comparer lecture, pause et déplacement. Changer de fichier pendant le chargement et essayer un format illisible. | MediaView.vue |
| P15-09 | Ouvrir une image dans la visionneuse et revenir au document. | Comparer dimensions, affichage ajusté et taille réelle, fermeture par Échap et présence de la commande de visionneuse externe. | ImageViewer.vue, imageViewer.spec.js |
| P15-10 | Afficher un fichier HTML en texte et en aperçu, puis suivre un lien. | Comparer le texte lisible, la navigation, les commandes du navigateur et la décision de confiance du dossier sur un exemple synthétique. | HtmlView.vue, htmlPreviewTrust.spec.js |
| P15-11 | Afficher du Markdown avec liens, images et bloc Mermaid. Essayer un document volumineux. | Comparer l’aperçu assaini, les liens et le choix entre rendu volontaire et source pour un fichier volumineux. | RichView.vue |
| P15-12 | Ouvrir un diagramme Mermaid valide puis un diagramme invalide. | Vérifier le rendu en thème clair et sombre et la présence d’un message pour une syntaxe invalide. | RichView.vue |
| P15-13 | Prévisualiser un CSV et un TSV de grande taille. | Comparer en-têtes et cellules, vérifier le nombre de lignes omises et retrouver toutes les lignes en vue source. | RichView.vue |

## P15-13 — Aperçus CSV et TSV

Pour chacun des deux formats, le fichier de comparaison contient les colonnes Name et Value, puis 5 003 lignes numérotées. Le composant Vue affiche les deux en-têtes, 5 000 lignes et un avis pour les trois lignes restantes. Le test Rust ouvre les fichiers depuis le projet, vérifie les valeurs de la grille et les en-têtes peints dans Compatibility, puis revient en vue source et compare le texte entier. Le périmètre vérifié est le fichier local à deux colonnes.

Le test Vue se rejoue en copiant [la fixture](../../tests/fixtures/vue_delimited_capacity.spec.js) dans src/renderer/src/__tests__ de la référence 36f02bab, puis en lançant Vitest sur ce fichier. Le test Rust est `delimited_preview_keeps_header_and_5000_data_rows_with_full_source`.

## P15-06 — Présentations PowerPoint et OpenDocument

Les deux interfaces Rust et le composant DocView de Vue ouvrent les quatre mêmes [archives de test](../../tests/fixtures/slides). Les présentations de trois diapositives contiennent « First », une page blanche et « Last ». Dans le PowerPoint, les parties XML portent les numéros 3, 1 et 2 dans cet ordre. La page blanche garde son numéro. Les deux présentations vides affichent le message dédié. Le PowerPoint vide ne contient aucun fichier de relations de diapositives.

Le test Rust `presentation_files_render_blank_pages_and_empty_decks` inspecte les libellés peints en mode Compatibilité et les éléments rendus dans GPUI. Pour rejouer la comparaison Vue, copier [le test](../../tests/fixtures/vue_ordered_slides.spec.js) dans src/renderer/src/__tests__ du clone de référence, définir TESSEL_SLIDE_FIXTURES sur le chemin absolu du dossier des quatre archives, puis lancer Vitest sur le test.

## P15-05 — Texte OpenDocument

Le même [ODT de comparaison](../../tests/fixtures/odt/structured.odt) contient un titre, un espace répété 130 fois, une note de bas de page, un commentaire, une liste, un tableau et un lien Web. Vue et Rust affichent 100 espaces et préservent le texte avant et après les notes. La liste et les deux cellules du tableau gardent leur ordre. En mode Compatibilité, un document texte s’ouvre sur une page sans sélecteur de feuille. Le second ODT vérifie le message de document vide. Le lien « Site » conserve son adresse dans Vue et dans les deux interfaces Rust. Le test Vue clique dessus et vérifie l’adresse reçue par le routeur. Le test Compatibilité observe la commande d’ouverture après un clic. Le test Windows GPUI clique sur le texte et lit l’adresse du nouvel onglet. Un cas distinct vérifie les caractères accentués, le courrier et une destination locale qui doit rester du texte.

Le test Rust est nommé `odt_text_preview_preserves_structure_and_reports_empty_documents`. Pour rejouer la [comparaison Vue](../../tests/fixtures/vue_odt_text.spec.js), copier le test dans src/renderer/src/__tests__ du clone de référence, définir TESSEL_ODT_FIXTURES sur le dossier des deux ODT et lancer Vitest.

## P15-04 — Liens des documents Word

Le [DOCX de comparaison](../../tests/fixtures/docx/links.docx) contient un lien Web réparti sur deux fragments de texte, un lien fichier, une référence sans destination, un trait d’union insécable et un retour à la ligne. Le [test Vue](../../tests/fixtures/vue_word_links.spec.js) vérifie les deux fragments par un clic et compare leur destination, paramètres compris. Pour le rejouer, copier le test dans src/renderer/src/__tests__ du clone de référence et définir TESSEL_DOCX_FIXTURES sur le dossier des deux DOCX. Le second fichier enregistre le rendu de référence des titres, listes, cellules et styles de caractère.

Les tests Rust vérifient le texte, la plage cliquable et l’adresse affichée dans l’onglet GPUI. Pour le [document mis en forme](../../tests/fixtures/docx/formatted.docx), le test compare les styles de cinq mots dans les fragments fournis au moteur GPUI et dans le texte peint en mode Compatibilité sous Windows. Il vérifie aussi le titre de niveau 2, les deux niveaux de liste et les deux cellules du tableau. Un test distinct combine un libellé accentué en italique et du texte ordinaire dans le même lien, suivi de texte gras hors du lien.

## P15-07 — Classeurs XLSX et ODS

Les deux [classeurs de comparaison](../../tests/fixtures/workbooks) contiennent une feuille Data de 5 003 lignes à deux colonnes et une feuille Blank vide. L’ODS utilise la répétition OpenDocument pour les lignes et les cellules. Le [test Vue](../../tests/fixtures/vue_workbook_rows.spec.js) vérifie la mention lecture seule, les colonnes A et B, les deux valeurs de la ligne 5 000, le nombre de lignes omises et le passage à la feuille vide puis le retour à Data. Pour le rejouer dans le clone de référence, définir TESSEL_WORKBOOK_FIXTURES sur le dossier des classeurs. Les tests Rust lisent les deux mêmes archives. Ils vérifient les valeurs de la dernière ligne visible et les trois lignes supplémentaires. Dans GPUI et Compatibilité, un clic ouvre la feuille vide et masque l’avis. Un clic sur Data réaffiche la grille avec l’avis.

## P15-01 — PDF à pages de largeurs différentes

Le [PDF synthétique](../../tests/fixtures/pdf/mixed-widths.pdf) contient deux pages de 300 × 180 et 600 × 320 points. À une densité de 1, les largeurs de volet de 648, 948 et 348 pixels donnent respectivement 100 %, 150 % et 50 %. La page étroite conserve la moitié de la largeur de la seconde page.

Le [test Vue dans Chromium](../../tests/fixtures/vue_pdf_width.mjs) monte le composant PdfView du clone de référence, fournit les octets du PDF à son lecteur et utilise le worker de pdf.js. Il vérifie le nombre de pages, le zoom, les dimensions des canevas et un pixel coloré sur chaque page après redimensionnement. Pour le rejouer, copier le script à la racine du clone Vue avec ses dépendances installées, définir TESSEL_CHROMIUM sur l’exécutable Chromium et TESSEL_PDF_FIXTURE sur le PDF synthétique, puis lancer le script avec Node.

Côté Rust, le test ouvre le même fichier dans les deux vues, attend le rendu isolé des pages et vérifie les dimensions des images GPUI ainsi que celles des textures et des rectangles dessinés en mode Compatibilité à chaque largeur.

## P15-02 — Zoom, densité d’écran et remplacement de document

Le [PDF rouge de 32 pages](../../tests/fixtures/pdf/long-pages.pdf) et le PDF bleu à deux largeurs distinguent les pixels de chaque fichier. Le test Chromium parcourt les paliers de 25 % entre 25 % et 400 %, vérifie les bornes, revient à l’ajustement et fait défiler le document jusqu’à la page 32. À densité 2, sa largeur de 140 pixels logiques demande un canevas de 280 pixels. En Rust, les vues GPUI et Compatibilité recalculent la résolution des textures lorsque seule la densité change. Le test du document long vérifie également les pixels du second fichier après le remplacement alors que le premier est encore en cours de rendu.

**Écart dans la référence Vue.** Après l’ouverture du document long, changer la propriété file du composant PdfView déclenche une erreur dans close() avec pdf.js 6.4.299. Le code appelle destroy() sur le PDFDocumentProxy. Le test consigne le résultat du remplacement séparément des assertions sur le zoom et les pixels. Le défaut a été signalé à Darwin et Franklin. Darwin l’a corrigé dans [Tessel Vue b1859](https://github.com/mindkind1337/tessel/commit/2da85e63571b54aad13a9ef1b63a695a1b66cd80). Une seconde exécution dans le clone de référence avec le composant PdfView de ce commit et TESSEL_EXPECT_PDF_REPLACEMENT=1 vérifie que le document bleu remplace le rouge à densité 2. Le scénario de remplacement est validé sur cette révision corrigée.

## P15-03 — PDF illisible, action JavaScript et formulaire XFA

Le test Chromium ouvre un fichier tronqué, vérifie le message « This PDF could not be read. », puis ouvre une page valide dans le même composant. Trois PDF synthétiques représentent la même page bleue de 100 × 100 points. Le premier sert de témoin, le deuxième contient une action JavaScript demandant une boîte de dialogue, et le troisième contient un formulaire XFA avec un champ de texte. Le test compare le contenu complet des canevas et compte les dialogues et les champs affichés.

En Rust, le test passe les mêmes fichiers au lecteur en processus isolé, vérifie le refus du document tronqué, puis compare chaque pixel des deux variantes au témoin. GPUI vérifie aussi que le message de lecture impossible remplace l’indicateur de chargement. Le mode Compatibilité traduit le message et donne accès au diagnostic du moteur au survol.

## P15-09 — Visionneuse d’images

Le [test Chromium](../../tests/fixtures/vue_image_viewer.mjs) ouvre un portrait synthétique de 100 × 2 000 pixels dans ImageViewer. Avec une fenêtre de 900 × 720 pixels, le portrait ajusté mesure 27 × 543 pixels dans Vue. Le script vérifie les dimensions naturelles après un clic, le défilement, le chemin remis à la commande externe, la fermeture par Échap et le retour en mode ajusté à la réouverture. La commande externe disparaît lorsque le document Vue ne dispose que de données en mémoire.

Dans l’éditeur Rust, cliquer sur une image locale ouvre la visionneuse dans les deux interfaces. Le test GPUI utilise maintenant la même fenêtre de 900 × 720 que Chromium et vérifie les dimensions ajustées de 27 × 543 à un pixel près. Les tests vérifient le passage en taille réelle et le retour au document. L’ouverture de l’application système utilise les contrôles de chemin de l’explorateur. L’association Windows effective dépend de l’application choisie sur le poste. La comparaison Chromium des pièces jointes du chat affiche deux images en mémoire, parcourt les deux positions puis ferme la galerie avec Échap. Dans l’historique Codex Rust, les miniatures des messages utilisateur conservent leur rapport hauteur/largeur. La visionneuse décode la source d’origine et accepte le passage entre les images d’un même message. Copier utilise les pixels à la résolution d’origine. Enregistrer conserve les octets de la pièce jointe et protège une destination existante. Ouvrir dans un onglet crée une copie temporaire en dehors du projet. Le test vérifie que fermer l’onglet supprime cette copie. Le chat Claude en direct rattache les images intégrées à leur message ou à leur résultat d’outil. Les images suivent la conversation lorsque les anciens messages sont retirés. Les résultats MCP, les résultats d’outils dynamiques et les images générées dans Codex conservent leurs légendes et leurs images en direct et après reprise. La pagination de l’historique et le retrait des anciens messages préservent la position des images. Les chemins absolus et URL de fichiers locaux sont lus en arrière-plan pour les images PNG, JPEG, GIF et WebP jusqu’à 2 Mio. La copie à enregistrer reste celle qui a servi à produire la miniature. À la reprise de Claude, le lecteur conserve la limite de fin du transcript avant de démarrer le processus. Chaque page se place avant les messages déjà affichés. Les images du message et les images des résultats d’outils gardent leur source, y compris la copie de secours enregistrée par Claude dans un résultat de lecture. Les tests utilisent un profil temporaire, un autre profil vide et une conversation synthétique. Les chemins relatifs des messages Codex et des résultats d’outil sont résolus depuis le dossier du volet. Les liens de fichier encodés du chat sont décodés avant cette résolution. Un historique identifié comme distant conserve les références sous forme de noms. La récupération des images référencées sur un hôte SSH reste à vérifier.

Dans le panneau Fichiers SSH, le clic gauche sur une image ouvre les pixels déjà chargés en mémoire. Le test GPUI passe en taille réelle, ferme par Échap et retrouve le même rectangle d’aperçu. Le test Compatibilité vérifie que le clic sélectionne la texture du document distant. Les deux tests vérifient aussi le menu de téléchargement du clic droit. Ils utilisent un panneau SFTP de test avec une image de 320 × 160 pixels.

## P15-10 — HTML, brouillon et confiance du dossier

Le [test Vue dans Chromium](../../tests/fixtures/vue_html_view.mjs) monte HtmlView avec un brouillon synthétique. Il vérifie le texte brut exact, une première ouverture sans exécution du script, le refus puis l’octroi de confiance, la navigation vers un document voisin, le retour par Recharger et le retrait de confiance. La commande d’ouverture dans le navigateur est contrôlée à la frontière du routeur. Le site de test est servi sur la boucle locale.

Dans les deux interfaces Rust, le même brouillon s’affiche en quatre lignes. En Compatibilité, le test clique sur Texte brut, sélectionne le contenu, vérifie la copie puis revient à l’aperçu et à la source. Le brouillon et le fichier sur disque conservent chacun leur contenu. Les deux essais supplémentaires avec WebView2 vérifient le chargement du brouillon, des ressources locales et la navigation. Le test Windows de Compatibilité monte la barre et l’éditeur egui dans une fenêtre de test avec WebView2. Il mesure la couleur CSS, suit un lien vers un second fichier, recharge le brouillon initial et vérifie l’effet du choix de confiance sur un script témoin. Masquer puis réafficher la vue conserve le document. Passer en texte brut ou ouvrir la page dans le navigateur libère la vue enfant. Une simulation du panneau SSH vérifie les trois modes sur le même brouillon, sans connexion à un hôte réel.

## P15-12 — Diagramme Mermaid

La comparaison ouvre un organigramme de gauche à droite avec deux libellés accentués. Le test Chromium relève la couleur des nœuds en clair et sombre, puis retire le diagramme après une flèche incomplète. Les tests Rust ouvrent les extensions .mmd et .mermaid dans les interfaces GPUI et Compatibilité et vérifient le remplacement de l’aperçu par une erreur. Le scénario couvre cet organigramme. La prise en charge de toutes les familles de diagrammes reste ouverte.

## P15-11 — Commandes des documents Markdown volumineux

Le test Chromium ouvre un document accentué dépassant 600 Kio, choisit la source puis autorise le rendu. Une fois le brouillon passé au-dessus de 1 Mio, seule la source reste disponible. Le test GPUI clique sur la commande de source, vérifie le choix de rendu du premier onglet, puis ouvre un deuxième fichier au-dessus du seuil maximal et rejoue une action de l’ancien onglet. Les images Markdown et les liens restent à comparer avant de valider le parcours complet.

## P15-11 — Images, liens et diagramme dans le même document

La référence Chromium charge une image locale, ouvre le fichier voisin à partir de son lien, dessine le diagramme Mermaid et retire un contrôle de formulaire du document. Les fichiers synthétiques Rust vérifient les pixels et la taille de l’image, sa position entre deux fragments de texte, le lien porté par l’image, ainsi que le diagramme suivant. La vue GPUI vérifie la destination après un clic sur l’image. La vue Compatibilité vérifie la texture soumise au rendu. Modifier le brouillon remplace son aperçu. Les chemins d’images du disque ne sont activés que pour un Markdown ouvert localement. Le chargement des images relatives via SSH et Live Share reste à intégrer.
