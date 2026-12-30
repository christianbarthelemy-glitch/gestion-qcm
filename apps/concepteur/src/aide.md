## En bref

Le Concepteur sert à rédiger les questions, à les essayer, à produire des sujets PDF et à exporter des paquets chiffrés pour le logiciel Candidat. Les questions sont rangées dans des **bases** (fichiers `.db`), par **domaine** (Réseaux, Sécurité…) et par **niveau** (1, 2, 3…).

## Sur téléphone et tablette

Le logiciel est le même que sur ordinateur, avec les mêmes fichiers. Quelques différences :

- **Affichage** : dans les réglages (roue dentée), choisissez « Automatique », « Petit écran » (tout sur une colonne, pour un téléphone tenu debout) ou « Grand écran » (comme sur ordinateur).
- **Petit écran** : les bases et les domaines sont derrière le bouton « Bases et domaines », et les filtres derrière « Filtres ». Touchez l'énoncé d'une question pour la modifier.
- **Ouvrir…** montre les bases gardées par l'application. « Importer un fichier… » y ajoute une copie d'un fichier `.db` reçu par messagerie, câble ou clé USB ; le fichier d'origine n'est plus lié à cette copie. « Effacer » supprime définitivement une base de l'appareil.
- **Envoyer une copie…**, dans les réglages, transmet la base de travail à un ordinateur ou à un collègue. Faites-le régulièrement : désinstaller l'application efface ses bases.
- **Sujets PDF et paquets** : ils sont enregistrés dans `Documents/QCM Concepteur` sous Android, et dans l'app Fichiers (« QCM Concepteur ») sur iPhone et iPad. Un bouton « Envoyer… » apparaît après leur création.
- **Ordre d'un sujet PDF** : faites glisser une question par sa poignée ⠿, ou utilisez les flèches.

## Bases ouvertes

Vous pouvez ouvrir autant de bases que vous voulez en même temps. Elles sont listées en haut à gauche de l'onglet « Questions ».

- **Ouvrir…** : choisissez une ou plusieurs bases (Ctrl + clic pour en choisir plusieurs).
- **Nouvelle…** : crée une base vide.
- **×** à côté d'une base : la retire de la liste. **Retirer…** permet d'en cocher plusieurs. Les fichiers `.db` ne sont ni modifiés ni supprimés : « Annuler le retrait », proposé pendant 15 secondes, ou « Ouvrir… » les remet dans la liste.
- **★ Base de travail** : cliquez sur le nom d'une base pour en faire la base de travail. Les nouveaux domaines y sont créés, ainsi que les nouvelles questions par défaut. L'historique des paquets, le titre des paquets et l'en-tête des PDF y sont retenus.

Les domaines de même nom (sans tenir compte des majuscules) ne font qu'un : un domaine « Tableur » présent dans deux bases apparaît une seule fois, avec les questions des deux bases. **Tous les tirages utilisent toutes les bases ouvertes** : « Tester comme un candidat », les sujets PDF et les paquets candidat. Une question présente dans plusieurs bases (même énoncé, mêmes images, sons et vidéos) n'est tirée qu'une fois.

Les bases ouvertes sont rouvertes au démarrage suivant.

## Rédiger les questions

1. Créez un domaine avec le champ « Nouveau domaine » en bas à gauche. Renommer ou supprimer un domaine agit dans toutes les bases ouvertes qui l'ont ; un domaine qui contient des questions ne peut pas être supprimé.
2. « + Nouvelle question » : choisissez la base (si plusieurs sont ouvertes), le domaine, le niveau et le type : une seule bonne réponse, ou plusieurs bonnes réponses possibles.
3. Saisissez l'énoncé et de 2 à 8 propositions ; cochez la ou les bonnes réponses. L'explication est facultative : elle s'affiche dans les corrigés.
4. Ajoutez si besoin des images PNG ou JPEG (5 Mo au plus) à l'énoncé et à chaque proposition.
5. Ajoutez si besoin un son ou une vidéo à l'énoncé et à chaque proposition (voir ci-dessous).
6. « Enregistrer » : une question incomplète est refusée et la liste de ce qui manque s'affiche.

### Sons et vidéos

« + Son ou vidéo pour l'énoncé » et « + Son ou vidéo », sous chaque proposition, ajoutent un ou plusieurs fichiers de 100 Mo au plus. Une proposition peut ne contenir qu'un son ou qu'une vidéo, sans texte. Le lecteur est celui du Candidat : lecture, pause, arrêt avec retour au début, recul et avance de 10 secondes, position, et « Agrandir » pour une vidéo. Le candidat peut écouter autant de fois qu'il le souhaite.

- **Formats conseillés** : MP3 ou M4A pour un son, MP4 (H.264) pour une vidéo. Ils se lisent sur tous les appareils. WAV est accepté aussi, mais pèse plus lourd.
- WebM, Ogg et les vidéos MP4 codées autrement (H.265 ou HEVC, fréquent sur les téléphones récents) sont acceptés avec un avertissement : certains appareils ne savent pas les lire.
- Les fichiers sont copiés dans la base, puis dans les paquets : des vidéos courtes gardent des fichiers faciles à transmettre.
- Dans un sujet PDF, un son ou une vidéo ne peut pas être joué. La mention « [son à écouter] » ou « [vidéo à regarder] » le signale : à vous de le diffuser dans la salle.
- Sous Linux, si un fichier ne se lit pas, installez le paquet `gstreamer1.0-libav` (Ubuntu, Debian) ou `gstreamer1-plugin-libav` (Fedora).

Une base ouverte avec la version 0.8 ne peut plus être ouverte avec une version plus ancienne du Concepteur.

### Plusieurs lignes et code

L'énoncé, chaque proposition et l'explication peuvent tenir sur plusieurs lignes (touche Entrée). Une ligne vide sépare deux paragraphes. Un paragraphe de plusieurs lignes, ou qui commence par une espace, est considéré comme du **code** : il s'affiche en police à chasse fixe, avec ses retours à la ligne et son indentation, à l'écran comme dans les PDF. Séparez donc la phrase du code par une ligne vide :

```
Qu'affiche ce programme ?

for i in range(3):
    print(i)
```

Indentez avec des espaces (une tabulation compte pour 4 espaces). Dans les PDF, ≤ ≥ ≠ → ← s'écrivent <= >= != -> <-.

### Numéro des questions

Chaque question porte un **numéro**, son numéro d'ordre dans sa base : 1 pour la première, 2 pour la suivante… Il s'affiche dans la liste, avec ou sans filtre, et en haut de la question en cours de modification. Une nouvelle question prend le numéro suivant. Quand vous **supprimez** une question, toutes les suivantes de la base sont renumérotées ; la correction des sujets PDF et des copies d'examen déjà produits n'en est pas affectée. Deux bases ouvertes ont chacune leur propre numérotation.

Une question désactivée reste dans la base mais n'est plus jamais tirée ni exportée. Quand plusieurs bases sont ouvertes, une étiquette sous l'énoncé indique d'où vient chaque question.

## Retrouver des questions

Au-dessus de la liste, les filtres se combinent entre eux : seules les questions qui les respectent tous sont affichées.

- **Domaine** : le même choix que dans la colonne de gauche.
- **Base** : visible quand plusieurs bases sont ouvertes.
- **Niveau** : cliquez sur un ou plusieurs niveaux, ou sur « Tous ».
- **Contient** : les mots clés à trouver.
- **Ne contient pas** : les mots clés interdits. Une question qui correspond est masquée.
- **Chercher dans** : l'énoncé et les propositions, l'énoncé seulement ou les propositions seulement.

Les deux champs de mots clés s'écrivent de la même façon :

| Vous tapez | Questions trouvées |
|---|---|
| `boucle while` ou `boucle ET while` | celles qui contiennent « boucle » **et** « while », dans n'importe quel ordre |
| `boucle \| tableau` ou `boucle OU tableau` | celles qui contiennent « boucle » **ou** « tableau » |
| `"boucle while"` | celles qui contiennent exactement l'expression « boucle while » |
| `boucle while \| "pour chaque"` | celles qui contiennent « boucle » et « while », ou bien « pour chaque » |

Le ET passe avant le OU. ET et OU s'écrivent en majuscules. La ligne sous les champs montre comment la recherche a été comprise. Les majuscules et les accents ne comptent pas, et un mot clé est aussi trouvé à l'intérieur d'un mot plus long : `table` trouve « tableau ». Le signe `|` peut être remplacé par `;`, `,` ou `/` dans les réglages ; entre guillemets, il n'a pas de sens particulier.

Les filtres restent en place quand vous ouvrez une question. Ils ne changent que l'affichage : les tirages, les PDF et les paquets n'en tiennent pas compte. L'onglet « Paquet candidat » a ses propres filtres. « Effacer les filtres » réaffiche tout.

## Modifier plusieurs questions à la fois

1. Cochez les questions dans la colonne de gauche de la liste. **Tout sélectionner** coche toutes les questions affichées : utilisez d'abord les filtres pour n'afficher que celles qui vous intéressent. **Tout désélectionner** les décoche.
2. Au-dessus de la liste, choisissez le nouveau **domaine**, le nouveau **niveau**, ou les deux. Ce qui reste sur « Inchangé » n'est pas modifié.
3. **Appliquer** : toutes les questions cochées sont modifiées. « Annuler la modification » rend à chacune son domaine et son niveau d'avant, tant que vous n'avez pas quitté la liste.

Seules les questions affichées sont modifiées : une question masquée par un filtre est décochée. Si une question vient d'une base qui n'a pas encore le domaine choisi, il y est créé.

## Bilan

L'onglet **Bilan** compte les questions actives par domaine et par niveau, toutes bases ouvertes réunies.

## Séries de questions

Une série se définit par un domaine, une tranche de niveaux, un type de questions (toutes, réponse unique seulement ou réponses multiples seulement) et un nombre de questions. Une question n'est jamais posée deux fois dans la même série. Le barème est « tout ou rien » : une question compte juste seulement si toutes ses bonnes réponses, et elles seules, sont cochées.

L'onglet **Tester comme un candidat** déroule une série exactement comme le fera le Candidat.

## Sujets PDF

1. Dans l'onglet « PDF », choisissez le domaine, les niveaux, le type et le nombre de questions, puis **Tirer les questions**.
2. Réordonnez la liste en faisant **glisser** une question à sa place (ou avec les flèches ↑ ↓). « Retirer » enlève une question ; « Tirer à nouveau » recommence.
3. **Créer le sujet et le corrigé…** : le sujet à remplir et son corrigé (`<sujet>-corrige.pdf`) sont enregistrés côte à côte.

Le sujet contient les champs Nom, Prénom et Date, puis chaque question : boutons ronds pour une réponse unique, cases carrées pour des réponses multiples. Il se remplit à l'écran (Adobe Reader, Edge, Firefox…) ou s'imprime. Les polices sont intégrées au PDF : il s'affiche à l'identique sur tous les postes.

**Corriger des PDF…** : sélectionnez les sujets remplis à l'écran. Le tableau donne le nom, le prénom, la date et le score de chacun. Les bases d'où viennent les questions doivent être ouvertes. Une question modifiée ou supprimée depuis l'impression compte fausse et son numéro est signalé.

## Paquets pour le Candidat

L'onglet **Paquet candidat** exporte les questions actives de toutes les bases ouvertes dans un paquet chiffré par un **mot de passe** (8 caractères au moins). Notez-le bien : il sera demandé à l'installation du paquet sur chaque poste, et un mot de passe oublié ne peut pas être retrouvé.

- **Entraînement** : le candidat peut savoir s'il a juste, immédiatement ou à la fin, avec ou sans le corrigé.
- **Examen** : le paquet ne contient aucune bonne réponse. Le candidat rend une copie chiffrée que seul le Concepteur sait lire. Vous pouvez imposer le type de questions.
- Choisissez aussi le titre affiché au candidat et, si vous le souhaitez, un chronomètre.

### Choisir les questions du paquet

Au départ, toutes les questions actives sont choisies. Vous pouvez :

- cocher ou décocher des **domaines** entiers ; **Aucun domaine** décoche tout, **Tous les domaines** recoche tout ;
- choisir **question par question** dans la liste, avec les mêmes filtres et la même recherche que dans l'onglet « Questions ». **Tout sélectionner** et **Tout désélectionner** agissent sur les questions affichées.

Une question cochée reste dans le paquet même quand un filtre la masque. « Seulement les questions choisies » permet de relire la sélection. Elle est gardée quand vous changez d'onglet, jusqu'à la fermeture du logiciel.

Un paquet qui contient des sons ou des vidéos demande un Candidat en version 0.8 au moins. Les autres paquets se lisent aussi avec les versions plus anciennes.


**Vérifier un paquet…** l'ouvre comme le ferait le Candidat. **Corriger des copies…** lit les fichiers `.qcmr` rapportés des postes (dossier `Documents\Copies QCM`) : la base de travail qui a exporté le paquet doit être ouverte.

## Réglages (roue dentée)

- **Affichage** (téléphone et tablette) : automatique, petit écran ou grand écran.
- **Base de travail** : en ouvrir une autre, en créer une, ou la déplacer dans un autre dossier (sur téléphone et tablette : la renommer ou en envoyer une copie).
- **En-tête des sujets PDF** : organisme, titre, consignes et logo, enregistrés tout de suite dans la base de travail.
- **Dossiers par défaut** (ordinateur) pour les PDF, les bases et les paquets.
- **Recherche de questions** : le signe qui veut dire « OU » entre deux mots clés.
- **Fusionner des bases** dans une nouvelle : les doublons exacts sont écartés, les questions de même énoncé mais différentes sont signalées « à vérifier ».
- **Diviser la base de travail** : une nouvelle base par domaine, ou une base avec une sélection de domaines et de niveaux.

Les bases d'origine ne sont jamais modifiées par une fusion ou une division.

## Sécurité

Un paquet est illisible sans son mot de passe, et refusé s'il a été modifié d'un seul octet. Un paquet « examen » ne contient aucune bonne réponse. Ne communiquez le mot de passe qu'aux formateurs qui installent les paquets : qui le connaît peut lire le paquet, et même en fabriquer un faux.
