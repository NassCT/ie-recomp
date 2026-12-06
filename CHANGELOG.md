# Journal des modifications : ie2-launcher

Toutes les modifications notables du launcher. Format : [Keep a Changelog](https://keepachangelog.com/fr/). Versions : [SemVer](https://semver.org/lang/fr/).

## [Non publié]

## [0.1.5] - 2026-12-06

### Ajouté
- **Le launcher vérifie tout seul s'il y a une mise à jour** : toutes les 30 minutes, et quand tu reviens sur la fenêtre (au plus une fois toutes les 10 minutes). Une seule petite demande à GitHub à chaque fois.
- **Les notes de la version installée restent lisibles** : la fenêtre Nouveautés les montre aussi quand tout est à jour.

### Changé
- **L'anglais est la langue de départ** : le français se choisit dans le menu Langue, et le choix est gardé. Les noms des touches (Enter / Entrée, Esc / Échap…) suivent la langue. `en.json` est la référence des traductions (`scripts/check-i18n.mjs`).
- **L'en-tête des fenêtres se distingue de leur contenu** (Nouveautés, confirmations) : fond plus clair et flou derrière le titre.
- **Des notes de version qui disent ce qui change** : elles viennent de ce journal, section de la version (`scripts/release-notes.mjs`) ; `npm test` refuse une version sans sa section.

### Corrigé
- **La préparation du jeu garde son avancement quand on change d'onglet** : avant, au retour sur l'accueil, elle repartait de zéro et disait qu'une préparation tournait déjà.
- **La fenêtre se déplace depuis toute la barre du haut**, logo et textes compris ; un double-clic l'agrandit.
- **Le « R » du logo n'est plus coupé.**
- **La zone « Glisser un mod ici » prend toute la largeur** quand il n'y a pas encore de mod.

## [0.1.4] - 2026-12-06

### Ajouté
- **Installer et désinstaller un mod depuis le launcher** : bouton « Installer un mod » (un .zip), ou un dossier ou un .zip glissé sur la fenêtre ; « Désinstaller » demande confirmation et garde le mod dans `mods/.deleted`. Un message dit ce qui s'est passé (installé, mis à jour, désinstallé, ou pourquoi ce n'est pas un mod).

### Changé
- **Nouvelle icône** : le ballon et l'éclair du porteur, dans Windows (fichier, installateur, barre des tâches, menu Démarrer).

## [0.1.3] - 2026-12-06

### Changé
- **Le code est en anglais** (demande du porteur) : identifiants, fichiers (`src/pages/Home.tsx`, `Saves.tsx`, `Achievements.tsx`, `Gallery.tsx`, `Settings.tsx`), onglets et adresses (`#home`, `#saves`, `#achievements`, `#gallery`, `#settings`, `?empty`, `?update=1`), clés de traduction (`home.*`, `saves.*`, `settings.*`, `update.*`…), étapes échangées avec le côté Rust. Les textes affichés ne changent pas. Les dossiers et fichiers écrits par le launcher prennent des noms anglais : `copies/` → `backups/` (et `rapides/` → `states/`), `saves/supprimees/` → `saves/deleted/`, `mods/.supprimes/` → `mods/.deleted/`, `<sauvegarde>.nom.json` → `<sauvegarde>.label.json`, `jeu/` → `game/`, `cartouche/` → `cartridge/`, `telechargements/` → `downloads/`, `outils/` → `tools/`, `jeu.version` → `game.version`, `kit.nouveau`/`kit.ancien` → `kit.new`/`kit.old`, `<exe>.ancien` → `<exe>.old`. Au lancement, les anciens noms sont renommés tout seuls (rien n'est renommé si le nouveau existe déjà). 1 test (`paths.rs`). Les étiquettes des versions (`jeu-vX.Y.Z`, `launcher-vX.Y.Z`) et les noms des fichiers publiés ne changent pas.

## [0.1.2] - 2026-12-06

### Corrigé
- **La mise à jour du launcher tournait en boucle** : le launcher lisait son numéro dans `Cargo.toml` (resté à 0.1.0) alors que la version publiée venait de `tauri.conf.json` (0.1.1). Le numéro n'a plus qu'une source, `src-tauri/Cargo.toml` ; un test vérifie que `tauri.conf.json` n'en a pas.

### Changé
- **Le launcher s'appelle « Inazuma Eleven Recomp » dans Windows** (menu Démarrer, recherche, Applications, titre de la fenêtre) : taper « Inazuma » suffit pour le trouver. Il s'installe dans `%LOCALAPPDATA%\Inazuma Eleven Recomp` ; les données du joueur ne bougent pas.

## [0.1.1] - 2026-12-06

### Ajouté
- **Un vrai installateur Windows** (`ie-recomp-setup.exe`, NSIS, sans droits d'administrateur) : entrée dans le menu Démarrer, raccourci sur le bureau, ligne dans « Applications » de Windows pour désinstaller. Le launcher s'installe dans `%LOCALAPPDATA%\IE Recomp`. La mise à jour du launcher télécharge l'installateur et le lance sans questions (`/P /UPDATE /R`), puis il redémarre. Le fichier seul `ie-recomp-windows.exe` est encore publié, pour les launchers 0.1.0.
- **Le README pour les joueurs** : installer, jouer, mettre à jour, désinstaller, où sont les fichiers.

### Changé
- **Le dépôt s'appelle `ie-recomp-launcher` et il est public.** Le launcher et le kit y sont publiés, dans ses versions. Le launcher publie avec le jeton que GitHub donne à chaque exécution, sans secret. Le dépôt `ie-recomp-releases` n'existe plus.
- **Publier une version** : il suffit de changer la version de `src-tauri/tauri.conf.json` et d'envoyer sur `main`. `.github/workflows/version.yml` publie alors le launcher dans `ie-recomp-releases` si cette version n'y est pas encore. Il n'y a plus d'étiquette à poser.

## [0.1.0] - 2026-12-06

### Changé
- Le projet s'appelle **IE Recomp** (fiche de décision 0005) : logo, titre de la fenêtre, nom du programme et identifiant `fr.ierecomp.launcher`.
- Les données du joueur sont rangées à part du launcher (feuille de route 2.3.g) : réglages, sauvegardes, mods et copies dans `%APPDATA%\IE Recomp` (Linux : `~/.local/share/ie-recomp`), captures dans `Images\IE Recomp`, cartouche et jeu préparé dans `%LOCALAPPDATA%\IE Recomp` (`src-tauri/src/paths.rs`, crate `dirs`). Le jeu est lancé depuis `game/` avec `NTR_DATA_DIR` et `NTR_SHOTS_DIR`. `IE_RECOMP_DIR` remplace `IE2_ROOT` en développement.
- Page Sauvegardes : Renommer, Copies, Exporter et Supprimer en icônes (avec infobulle) ; les colonnes ne débordent plus.

### Ajouté
- Copies de sécurité (feuille de route 2.3.g, demande du porteur) : une copie de la sauvegarde avant chaque partie, dans `backups/<sauvegarde>/`, seulement si elle a changé. Place de 50 Mo à 1 Go (100 Mo par défaut) ou illimitée : les plus vieilles partent d'abord, les 3 dernières de chaque sauvegarde restent toujours. Option pour copier aussi les sauvegardes rapides. Paramètres > Sauvegardes avec une barre « place utilisée / place donnée ». Bouton Copies (horloge) dans la page Sauvegardes : la liste des copies, Remettre avec confirmation (la sauvegarde actuelle est copiée avant). Réglages du launcher dans `launcher.json`. 4 tests (`backups.rs`, `settings.rs`).
- Reprendre une ancienne installation (Paramètres > Dossiers) : sauvegardes, mods, captures et réglages copiés depuis un ancien dossier du jeu, sans rien y effacer ni rien écraser. 1 test (`migrate.rs`).
- Paramètres > Dossiers : les trois dossiers, chacun avec « Ouvrir ».
- Préparation du jeu en Rust (feuille de route 2.3.e-6), sans l'ancien launcher C++ : la cartouche est reconnue (code puis empreinte), copiée dans `cartridge/`, mise en paquet (`ie2.pak`, identique à celui du jeu), extraite par `dsd`, recompilée, compilée sur plusieurs cœurs et liée dans `game/`. Sous Windows, le compilateur est téléchargé et vérifié (SHA-256) au premier lancement. Un jeu fait avec un autre kit est refait. Journal dans `logs/preparation.log`. Testé de bout en bout avec la vraie cartouche : 2 min 18 sur 3 cœurs, le jeu démarre (`cartridge.rs`, `prepare.rs`, 5 tests dont 2 à lancer à la main).
- Premier lancement (feuille de route 2.3.e-6) : l'accueil demande la cartouche (glissée sur la fenêtre ou choisie), puis montre la préparation en quatre temps (lire la cartouche, traduire le code, fabriquer le jeu, assembler) avec une barre, le nombre de fichiers et de cœurs, et Annuler. En cas d'échec : le message, Réessayer et le journal. Après une mise à jour du kit, le jeu est refait tout seul. « Reprendre une ancienne installation » est proposé dès ce premier écran. Si la copie de la cartouche a disparu alors qu'il y a des sauvegardes : écran « Cartouche introuvable ». Commandes `readiness`, `prepare_game`, `cancel_prepare` (évènements `prepare-step`, `prepare-done`). Icône cartouche. Testé dans la vraie fenêtre avec un dossier neuf : de la cartouche au jeu lancé.
- Nouvelle partie : sans sauvegarde, l'accueil propose « Nouvelle partie » (le jeu enregistre dans `ie2.sav`, sinon `ie2-1.sav`…) ; un fichier créé par le jeu sans jamais avoir été enregistré est repris. 1 test (`game.rs`).
- Mises à jour (feuille de route 2.3.c, fiches 0005 et 0006) : le launcher est un seul fichier, sans compte ni jeton. Au premier lancement, il télécharge le kit du jeu depuis le dépôt public `NassCT/ie-recomp-releases` (étiquettes `jeu-vX.Y.Z`) dans `kit/` du dossier local. La fenêtre Nouveautés montre les nouvelles versions du jeu et du launcher (`launcher-vX.Y.Z`) avec leurs notes ; « Mettre à jour » télécharge le kit (le jeu est ensuite refait tout seul, la cartouche et le compilateur restent) puis le launcher, qui se remplace et redémarre. Chaque fichier est vérifié par SHA-256 avant usage ; un kit à moitié écrit n'est jamais utilisé. Commandes `update_status`, `update` (`updates.rs`, 3 tests, plus 1 à lancer à la main contre GitHub). Publication automatique du launcher Windows sur une étiquette vX.Y.Z (`.github/workflows/version.yml`, secret `RELEASES_TOKEN`). Paramètres > Mises à jour : versions installées et prêtes, Vérifier.

### Corrigé
- Le dossier des sauvegardes s'appelle « saves » (le texte disait « sauvegardes »).
- « 1 activés » : pluriels séparés pour les mods installés et activés.
- Touches du clavier (Ctrl K, Entrée, Échap…) en gras : Barlow Semi Condensed Bold ajoutée (SIL OFL).
- Touche « Ctrl K » : police droite (la balise `<i>` la mettait en italique) et arrondi de 3 px comme le reste.
- Carte de l'accueil : le trait orange passe sous le contour.
- Barre du haut et pied de page : le trait de couleur recouvre exactement la ligne fine, sans décalage.
- Élément choisi : contenu poussé de 2 à 3 px seulement après la bande, au lieu de 6 à 8 px (trop de vide).
- Ligne choisie (Mods) : contour opaque, qui passe par-dessus la bande jaune au lieu de la laisser déborder.
- Encoche de l'élément choisi refaite comme « Récentes » : une bande collée au bord gauche, sur toute la hauteur, suivie d'un trait sombre ; contenu poussé d'autant.
- Encoche de l'élément choisi : écartée du bord (6 px), plus de vide en haut et en bas, et le contenu poussé pour garder la même marge qu'un élément non choisi ; largeur des boutons inchangée (feuille de route 2.3.e-2).

### Corrigé
- L'encoche de l'élément choisi (jaune, ou blanche sur l'orange) est une barre posée à l'intérieur du bord, avec du vide en haut et en bas ; le contenu des lignes commence plus loin, pour garder la même marge qu'une ligne non choisie.

### Ajouté
- Nom des sauvegardes (feuille de route 2.3.e-4, demande du porteur) : une copie s'appelle « … (Copie) », puis « (Copie 2) », « (Copie 3) »… ; la copie d'une copie prend le numéro suivant au lieu d'empiler « (Copie) (Copie) ». Bouton « Renommer » (crayon) : nom libre de 40 caractères au plus, vide pour revenir à « JOUEUR · Chapitre N ». Le nom est rangé à côté de la sauvegarde dans `<nom>-<n>.label.json`, jamais dans le .sav (le jeu l'écrase et sa somme de contrôle doit rester juste) ; il suit la sauvegarde mise de côté. Dans la liste, un nom long est coupé par « … » mais le numéro de copie reste visible ; la date passe sous le nom. Les touches Q et E ne changent plus d'onglet pendant qu'on écrit.
- Installer et désinstaller un mod, côté Rust (feuille de route 2.3.e-4) : mêmes règles que l'ancien launcher (dossier ou .zip avec `mod.ini`, refus d'un mod pour un autre jeu, copie par un dossier temporaire, une version plus ancienne du même mod remplacée et sa place dans la liste gardée) ; un mod désinstallé est mis de côté dans `mods/.deleted/`. Boutons à venir. 2 tests.
- Gérer les sauvegardes (feuille de route 2.3.e-4) : Importer (fenêtre « Ouvrir » du système, refuse un fichier qui n'est pas une sauvegarde d'IE2), Dupliquer, Exporter (« Enregistrer sous »), Supprimer avec confirmation ; noms « <nom>-<n>.sav » et succès qui suivent, comme l'ancien launcher ; une sauvegarde supprimée est gardée dans `saves/deleted/`. Fenêtre de confirmation et message de résultat dans la barre du bas (`src/components/Dialogs.tsx`). Module `dialog` de Tauri. 2 tests.
- Écrans vides (feuille de route 2.3.e-5) : un cadre en pointillés comme la zone de dépôt, avec une icône, un titre et un message (`Empty` dans `src/components/ui.tsx`), pour l'Accueil, les Sauvegardes et les Succès sans sauvegarde, la Galerie sans capture et les Mods sans mod. Dans le navigateur, `?empty` dans l'adresse montre ces écrans.
- La page Mods montre les vrais mods (feuille de route 2.3.e-4) : dossiers et `.zip` de `mods/` décrits par leur `mod.ini` (aussi dans le seul dossier d'un .zip), les activés d'abord dans leur ordre ; l'interrupteur réécrit `[mods] enabled` de `ie2.ini` ; « Ouvrir le dossier ». Écran provisoire sans mod. 2 tests (`src-tauri/src/mods.rs`).
- La Galerie montre les vraies captures (feuille de route 2.3.e-4) : PNG et BMP du dossier `screenshots/` du jeu, la plus récente d'abord, affichées par le protocole `asset:` (limité à ce dossier) ; « Ouvrir le dossier » ouvre l'explorateur. Le filtre par sauvegarde est retiré : une capture n'est liée à aucune sauvegarde. Écran provisoire sans capture. 2 tests (`src-tauri/src/shots.rs`).
- Lancer le jeu (feuille de route 2.3.e-4) : Continuer et Jouer écrivent la sauvegarde choisie dans `ie2.ini` (`[game] save`, le reste du fichier ne bouge pas) et lancent `ie2` depuis le dossier du jeu, comme l'ancien launcher ; « En jeu » pendant la partie, sauvegardes relues à la fermeture. Au démarrage, la sauvegarde choisie est celle de `ie2.ini`. Message provisoire si le jeu ne démarre pas. 6 tests (`src-tauri/src/game.rs`).
- Icônes des boutons de manette dessinées pour le projet (`src/icons/Glyph.tsx`) : Xbox, PlayStation, Nintendo et clavier ; réglage « Icônes des boutons » dans Paramètres > Commandes (Auto choisit d'après la manette branchée, le clavier sans manette).
- Les vraies sauvegardes (feuille de route 2.3.e-4) : le côté Rust lit le dossier `saves/` du jeu (`src-tauri/src/saves.rs`, même format que le port C++, 6 tests) ; Accueil, Sauvegardes, menu « Changer » et Succès les affichent ; les 23 succès sont calculés à partir de la sauvegarde choisie (`src/data/achievements.ts`). Écran provisoire quand il n'y a aucune sauvegarde. Exemple `cargo run --example save_info -- <dossier>`.
- Squelette Tauri 2 + React + TypeScript : fenêtre sans bordure de 1100 × 680, boutons réduire / agrandir / fermer (feuille de route 2.3.e-2).
- Le style du design validé (`src/styles/app.css`) et les icônes dessinées pour le projet (`src/icons/`).
- Les pages Accueil, Sauvegardes, Mods, Succès, Galerie et Paramètres (Affichage), les menus Jeu, Langue et « Changer de sauvegarde », la fenêtre Nouveautés, avec des données d'exemple.
- Traductions avec i18next : `fr.json` (référence) et `en.json`, pluriels, variables, français en secours ; avancement de chaque langue dans le menu Langue ; `npm run check-i18n` ; guide [Ajouter une langue](docs/ajouter-une-langue.md) (feuille de route 2.3.e-3).
- Les illustrations viennent de `public/art/` (ignoré par Git) ; sans image, un dégradé neutre.
