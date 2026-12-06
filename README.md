# IE Recomp : le launcher

Le launcher d'**IE Recomp**, le port PC de la série *Inazuma Eleven* (pour l'instant *Inazuma Eleven 2*). Il est fait en [Tauri 2](https://tauri.app) (Rust) et React + TypeScript.

> ⚠️ **Aucune donnée du jeu dans ce dépôt** : pas de ROM (`.nds`), pas de sauvegarde (`.sav`), pas d'image extraite. Les illustrations sont lues dans la cartouche **du joueur**, sur son PC. Ne force jamais un de ces fichiers avec `git add -f`.

Le design (règles, écrans, maquettes) est décrit dans [ie2-recomp-projet/docs/design/launcher](https://github.com/NassCT/ie2-recomp-projet/blob/main-ubb713/docs/design/launcher/README.md). Le plan du projet est dans sa [feuille de route](https://github.com/NassCT/ie2-recomp-projet/blob/main-ubb713/docs/feuille-de-route.md) (section 2.3.e).

## Où en est-on

| Fait | À faire (feuille de route) |
|---|---|
| Fenêtre Tauri sans bordure, boutons réduire / agrandir / fermer | Lire la vraie cartouche ; installer, désinstaller et ordonner les mods (2.3.e-4) |
| Toutes les pages du design : Accueil, Sauvegardes, Mods, Succès, Galerie, Paramètres (Affichage) | Premier lancement, écrans vides, autres sections des Paramètres, recherche `Ctrl K`, menu pause (2.3.e-5) |
| Menus Jeu, Langue et « Changer de sauvegarde », fenêtre Nouveautés | |
| Traductions français et anglais, vérification automatique | |
| **Les vraies sauvegardes** du dossier `saves/` du jeu, et les succès calculés à partir d'elles | |
| **Continuer et Jouer lancent le jeu** avec la sauvegarde choisie (écrite dans `ie2.ini`) | |
| **La Galerie** montre les captures du dossier `screenshots/` du jeu | |
| **Les Mods** du dossier `mods/`, activés ou non (liste de `ie2.ini`) | |

Dans la vraie fenêtre, les données du joueur sont rangées à part du launcher (fiche de décision 0005), pour qu'une réinstallation n'en perde rien :

| Quoi | Windows | Linux |
|---|---|---|
| réglages (`ie2.ini`, `launcher.json`), `saves/`, `mods/`, `copies/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| captures | `Images\IE Recomp` | `~/Images/IE Recomp` |
| cartouche copiée, jeu préparé (`jeu/`) | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

Le launcher lance le jeu depuis `jeu/` et lui donne ces dossiers (`NTR_DATA_DIR`, `NTR_SHOTS_DIR`). En développement, `IE_RECOMP_DIR` met tout dans un seul dossier. Le reste (la liste des jeux, les nouveautés) est encore des **exemples** (`src/data/mock.ts`), comme tout dans le navigateur.

## Lancer en développement

Il faut [Node.js](https://nodejs.org) 20 ou plus et [Rust](https://rustup.rs). Sous Linux, il faut aussi les bibliothèques de Tauri (`libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `librsvg2-dev`).

```bash
npm install
npm run tauri dev     # la vraie fenêtre du launcher
npm run dev           # seulement l'interface, dans le navigateur (http://localhost:1420)
IE_RECOMP_DIR=/chemin/du/jeu npm run tauri dev   # tout dans un seul dossier (jeu, sauvegardes, mods)
```

Dans le navigateur, l'adresse choisit l'écran : `#sauvegardes`, `#succes`, `#accueil/lang`, `#accueil/news`…

Les illustrations : sans image, le launcher affiche un dégradé neutre. Pour voir de vraies illustrations en développement, dépose tes propres images extraites de **ta** cartouche dans `public/art/` (`a05.png`, `a18.png`…). Ce dossier est ignoré par Git.

## Vérifier

```bash
npm test              # traductions + types TypeScript
cd src-tauri && cargo test --lib   # sauvegardes et ie2.ini (fichiers fabriqués par les tests)
npm run build         # interface de production (dist/)
npm run tauri build   # application complète
```

## Organisation

| Dossier | Contenu |
|---|---|
| `src/styles/app.css` | Tout le style, avec les règles du design en tête de fichier |
| `src/icons/` | Les icônes, dessinées pour le projet |
| `src/components/` | Barre du haut, onglets, pied de page, menus, briques de base (`ui.tsx`) |
| `src/pages/` | Une page par onglet |
| `src/i18n/` | Les traductions : un fichier JSON par langue dans `locales/` |
| `src/data/` | Les types des données et les exemples |
| `src-tauri/` | Le côté Rust (fenêtre, et plus tard la lecture des fichiers du jeu) |
| `scripts/check-i18n.mjs` | La vérification des traductions |

## Traduire le launcher

Tout le monde peut ajouter sa langue, sans savoir programmer : voir [docs/ajouter-une-langue.md](docs/ajouter-une-langue.md).

## Polices

Kanit et Barlow Semi Condensed, sous licence libre SIL OFL 1.1 (`src/assets/fonts/`).
