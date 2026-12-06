# Inazuma Eleven Recomp : le launcher

Le launcher d'**Inazuma Eleven Recomp** (IE Recomp), le port PC de la série *Inazuma Eleven* (pour l'instant *Inazuma Eleven 2*). Il est fait en [Tauri 2](https://tauri.app) (Rust) et React + TypeScript.

> ⚠️ **Aucune donnée du jeu dans ce dépôt** : pas de ROM (`.nds`), pas de sauvegarde (`.sav`), pas d'image extraite. Les illustrations sont lues dans la cartouche **du joueur**, sur son PC. Ne force jamais un de ces fichiers avec `git add -f`.

## Installer et jouer

1. **Télécharge l'installateur** : [ie-recomp-setup.exe](https://github.com/NassCT/ie-recomp-launcher/releases/latest/download/ie-recomp-setup.exe) (Windows 10 et 11).
2. **Lance-le.** Windows peut afficher « Windows a protégé votre ordinateur », parce que le fichier n'est pas signé : clique sur « Informations complémentaires », puis « Exécuter quand même ». Il n'y a pas besoin d'être administrateur.
3. **Ouvre Inazuma Eleven Recomp** depuis le menu Démarrer (tape « Inazuma » dans la recherche de Windows) ou le raccourci du bureau. Au premier lancement, il télécharge le kit du jeu (quelques Mo).
4. **Donne ta cartouche** d'*Inazuma Eleven 2* en français (le fichier `.nds`) : glisse-la sur la fenêtre ou clique sur « Choisir la cartouche ». Le launcher la vérifie, en garde une copie et fabrique le jeu pour ton PC, en quelques minutes. Ton fichier d'origine ne bouge pas.
5. **Joue** : « Nouvelle partie », ou importe une sauvegarde.

Le jeu n'est jamais téléchargé : il est fabriqué sur ton PC à partir de ta cartouche. Ce dépôt ne fournit ni ROM ni fichier du jeu.

### Les mises à jour

Quand une nouvelle version est prête, le bouton **Mettre à jour** s'allume (en haut, et dans Paramètres, Mises à jour). Un clic suffit :
- **le launcher** : l'installateur se lance tout seul, puis le launcher redémarre ;
- **le jeu** (le kit) : il est téléchargé, puis le jeu est refabriqué à partir de ta cartouche.

Chaque fichier téléchargé est vérifié (empreinte SHA-256) avant d'être installé. Aucun compte n'est nécessaire.

### Désinstaller

Paramètres de Windows, Applications, « Inazuma Eleven Recomp », Désinstaller. Tes sauvegardes, réglages et captures restent sur ton PC (voir ci-dessous).

### Où sont tes fichiers

Les données du joueur sont rangées à part du launcher, pour qu'une réinstallation n'en perde rien :

| Quoi | Windows | Linux |
|---|---|---|
| réglages (`ie2.ini`, `launcher.json`), `saves/`, `mods/`, `backups/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| captures | `Images\IE Recomp` | `~/Images/IE Recomp` |
| la cartouche copiée (`cartridge/`), le kit (`kit/`), le jeu préparé (`game/`) | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

Le launcher lui-même s'installe dans `%LOCALAPPDATA%\Inazuma Eleven Recomp`. Avant chaque partie, une copie de sécurité des sauvegardes est faite dans `backups/`. Les dossiers d'une version plus ancienne du launcher (`copies/`, `jeu/`, `cartouche/`…) prennent leur nouveau nom tout seuls au lancement.

## Comment c'est fait

Le launcher est en [Tauri 2](https://tauri.app) (Rust) et React + TypeScript. Le moteur du jeu (le traducteur du code de la cartouche et le runtime) est un projet à part, encore privé ; ce dépôt en publie le **kit**, compilé, dans ses versions.

Les versions de ce dépôt :
- `launcher-vX.Y.Z` : `ie-recomp-setup.exe` (l'installateur), `ie-recomp-windows.exe` (le launcher seul) et `sha256sums.txt` ;
- `jeu-vX.Y.Z` : le kit du jeu pour Windows et Linux, et `sha256sums.txt`.

Pour publier le launcher, il suffit de changer la version dans `src-tauri/Cargo.toml` (la seule source du numéro) et d'envoyer sur `main` : `.github/workflows/version.yml` construit l'installateur sur GitHub et le publie si cette version n'existe pas encore.

## Lancer en développement

Il faut [Node.js](https://nodejs.org) 20 ou plus et [Rust](https://rustup.rs). Sous Linux, il faut aussi les bibliothèques de Tauri (`libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `librsvg2-dev`).

```bash
npm install
npm run tauri dev     # la vraie fenêtre du launcher
npm run dev           # seulement l'interface, dans le navigateur (http://localhost:1420)
IE_RECOMP_DIR=/chemin/du/jeu npm run tauri dev   # tout dans un seul dossier (jeu, sauvegardes, mods)
IE_SDK_DIR=/chemin/du/kit npm run tauri dev       # un kit à soi, au lieu de celui téléchargé
```

Dans le navigateur, l'adresse choisit l'écran : `#saves`, `#achievements`, `#home/lang`, `#home/news`, `#settings/controls`… ; `?empty` montre les écrans sans données, `?prep=cartridge|compile|error|kit` la préparation, `?update=1` des mises à jour.

Les illustrations : sans image, le launcher affiche un dégradé neutre. Pour voir de vraies illustrations en développement, dépose tes propres images extraites de **ta** cartouche dans `public/art/` (`a05.png`, `a18.png`…). Ce dossier est ignoré par Git.

## Vérifier

```bash
npm test              # traductions + types TypeScript
cd src-tauri && cargo test --lib   # sauvegardes, préparation, mises à jour (fichiers fabriqués par les tests)
npm run build         # interface de production (dist/)
npm run tauri build   # application complète et son installateur (NSIS sous Windows)
```

## Organisation

| Dossier | Contenu |
|---|---|
| `src/styles/app.css` | Tout le style, avec les règles du design en tête de fichier |
| `src/icons/` | Les icônes, dessinées pour le projet |
| `src/components/` | Barre du haut, onglets, pied de page, menus, briques de base (`ui.tsx`) |
| `src/pages/` | Une page par onglet |
| `src/i18n/` | Les traductions : un fichier JSON par langue dans `locales/` |
| `src/data/` | Les types des données, l'accès au côté Rust et les exemples du navigateur |
| `src-tauri/` | Le côté Rust : dossiers, sauvegardes, préparation du jeu (`prepare.rs`), mises à jour (`updates.rs`) |
| `scripts/check-i18n.mjs` | La vérification des traductions |

## Traduire le launcher

Tout le monde peut ajouter sa langue, sans savoir programmer : voir [docs/ajouter-une-langue.md](docs/ajouter-une-langue.md).

## Polices

Kanit et Barlow Semi Condensed, sous licence libre SIL OFL 1.1 (`src/assets/fonts/`).
