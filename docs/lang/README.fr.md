<p align="center">
  <img src="../media/logo.png" alt="IE Recomp" width="140">
</p>

<h1 align="center">Inazuma Eleven Recomp</h1>

<h3 align="center">Inazuma Eleven, en natif sur PC.</h3>
<p align="center">Le jeu DS reconstruit pour ton ordinateur depuis ta propre cartouche : plus net, plus fluide, modifiable.</p>

<p align="center">
  <a href="#installer"><b>Installer</b></a> · <a href="#fonctions">Fonctions</a> ·
  <a href="#où-en-est-le-projet">Avancement</a> · <a href="#comment-ça-marche">Comment ça marche</a> ·
  <a href="#aide">Aide</a> · <a href="#crédits">Crédits</a>
</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp-launcher/releases/latest/download/ie-recomp-setup.exe"><img src="https://img.shields.io/github/v/release/NassCT/ie-recomp-launcher?filter=launcher-*&label=t%C3%A9l%C3%A9charger&color=1f8fff" alt="Télécharger IE Recomp"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=fff" alt="Windows 10 et 11">
  <img src="https://img.shields.io/badge/jeu-Inazuma%20Eleven%202%20(FR)-ff8a00" alt="Inazuma Eleven 2, version française">
  <a href="https://github.com/NassCT/ie-recomp-launcher/releases"><img src="https://img.shields.io/github/downloads/NassCT/ie-recomp-launcher/total?label=t%C3%A9l%C3%A9chargements&color=0ab887" alt="Téléchargements"></a>
</p>

<p align="center"><sub><a href="../../README.md">English</a> · <b>Français</b></sub></p>

**Gratuit, sans compte, rien d'autre à télécharger que le launcher.** Donne-lui ta cartouche et il construit le jeu pour ton PC, en quelques minutes.

<p align="center">
  <img src="../media/launcher-home.webp" width="900" alt="Le launcher IE Recomp : l'accueil avec le bouton Continuer et la sauvegarde choisie">
  <br><sub>Reprends ta partie là où tu l'as laissée.</sub>
</p>

## Installer

**[Télécharger IE Recomp pour Windows →](https://github.com/NassCT/ie-recomp-launcher/releases/latest/download/ie-recomp-setup.exe)**

1. **Lance l'installateur.** Windows peut afficher « Windows a protégé votre ordinateur », parce que le fichier n'est pas signé : clique sur « Informations complémentaires », puis « Exécuter quand même ». Pas besoin d'être administrateur.
2. **Ouvre Inazuma Eleven Recomp** depuis le menu Démarrer. Au premier lancement, il télécharge le kit du jeu (quelques Mo).
3. **Donne ta cartouche** : le fichier `.nds` d'*Inazuma Eleven 2* en version française. Glisse-le sur la fenêtre ou clique sur « Choisir la cartouche ». Le launcher la vérifie et construit le jeu ; ton fichier ne bouge pas.
4. **Joue** : « Nouvelle partie », ou importe ta sauvegarde (`.sav`).

<sub>Fichiers : `ie-recomp-setup.exe` (installateur) · `ie-recomp-windows.exe` (le launcher seul) · `sha256sums.txt`</sub>

Les mises à jour se font en un clic sur **Mettre à jour**, pour le launcher comme pour le jeu. Chaque fichier est vérifié (SHA-256) avant d'être installé.

## Fonctions

| | |
| --- | --- |
| 🖥️ **Un vrai jeu PC** | Pas d'émulateur : le code du jeu est traduit pour ton processeur. |
| 🔍 **Une image plus nette** | 3D jusqu'à ×8, textures lissées, 3D à 60 images/s (prototype), FSR 1 et SMAA, écrans en 16:9 ou empilés. |
| 🎮 **Clavier et manette** | Prêts à jouer, boutons placés comme sur une manette Nintendo, avance rapide et retour en arrière. |
| 💾 **Tes sauvegardes, à l'abri** | Sauvegardes du jeu, états sauvegardés, une copie de sécurité avant chaque partie ; importer, dupliquer, exporter. |
| 🧩 **Mods** | Installer depuis un dossier ou un `.zip`, activer, désactiver, régler. Texte HD et packs de textures HD. |
| ✏️ **Éditeur** | Joueurs, techniques spéciales, équipes, tenues, matchs de l'histoire, objets et boutiques, enregistrés en un mod à partager. |
| 🏆 **Succès et galerie** | Les succès, et tes captures d'écran au même endroit. |
| 💬 **Discord** | Ton profil montre le chapitre, le lieu et le score de ton match. |
| 🌍 **Ta langue** | Launcher en anglais et en français ; tout le monde peut ajouter sa langue. |

<p align="center">
  <img src="../media/launcher-saves.webp" width="440" alt="L'onglet Sauvegardes : la liste et la sauvegarde choisie avec son niveau, son effectif, son temps et ses succès">
  &nbsp;
  <img src="../media/launcher-editor.webp" width="440" alt="L'onglet Éditeur : un joueur avec son nom, son poste, son élément et ses statistiques">
  <br><sub>Les sauvegardes et l'éditeur, avec les données d'exemple du launcher et sans image du jeu.</sub>
</p>

## Où en est le projet

| Jeu | Version | État |
| --- | --- | --- |
| **Inazuma Eleven 2 : Tempête de Feu** | française (`.nds`) | ✅ Jouable. Des tests automatiques jouent l'histoire du début jusqu'au chapitre 2 à chaque changement. |
| Les autres *Inazuma Eleven* | | 🔜 Plus tard |

| Système | État |
| --- | --- |
| **Windows 10 / 11** | ✅ Installateur |
| **Linux** | 🔧 Kit du jeu prêt ; le launcher se construit depuis les sources ([développement](../development.md)) |
| **macOS** | 🔜 Plus tard |

Un bug ? [Signale-le](https://github.com/NassCT/ie-recomp-launcher/issues/new) avec ce que tu faisais et, si tu peux, une capture d'écran.

## Comment ça marche

Le jeu DS est **recompilé statiquement** : chacune de ses 14 633 fonctions est traduite une fois du code ARM vers du C++, puis compilée pour ton PC. Les parties de la DS auxquelles le jeu parle (les écrans, la 2D et la 3D, le son, l'écran tactile, les sauvegardes) sont reconstruites dans le moteur, qui ajoute ce qu'une DS ne sait pas faire : haute résolution, filtres, mods.

**Le jeu n'est jamais téléchargé.** Il est construit sur ton PC, depuis ta cartouche. Ce dépôt ne contient aucune ROM, aucune sauvegarde et aucune image du jeu ; les images du launcher sont lues dans ta propre cartouche.

## Aide

[Guide du joueur](../player-guide.fr.md) ([in English](../player-guide.md)) · [Ajouter une langue](../adding-a-language.md) · [Développement](../development.md) · [Signaler un bug](https://github.com/NassCT/ie-recomp-launcher/issues/new)

<details>
<summary><b>Où sont tes fichiers</b></summary>

Tes données sont gardées à part du launcher : une réinstallation n'en perd aucune.

| Quoi | Windows | Linux |
|---|---|---|
| réglages, `saves/`, `mods/`, `backups/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| captures d'écran | `Images\IE Recomp` | `~/Pictures/IE Recomp` |
| la cartouche copiée, le kit, le jeu préparé | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

Pour désinstaller : Paramètres de Windows, Applications, « Inazuma Eleven Recomp », Désinstaller. Tes sauvegardes, réglages et captures restent.

</details>

## Soutenir IE Recomp

**Le projet te plaît ?** Une ⭐ sur ce dépôt aide d'autres joueurs à le trouver. Signaler un bug ou traduire aide tout autant.

## Crédits

- La recompilation est partie d'[ie3ogre-nds-recomp](https://github.com/matheus2x/ie3ogre-nds-recomp) de matheus2x (licence MIT), avec [ds-decomp](https://github.com/AetiasHax/ds-decomp) (`dsd`).
- [SDL 3](https://libsdl.org), [Dear ImGui](https://github.com/ocornut/imgui), AMD FidelityFX FSR 1, SMAA, [Tauri](https://tauri.app) et React. Polices : Kanit et Barlow Semi Condensed (SIL Open Font Licence). Licences complètes dans le dossier `licenses/` du kit du jeu.

<sub>*Inazuma Eleven* est une série de LEVEL-5. IE Recomp est un projet de fans non officiel, sans lien avec LEVEL-5 ni Nintendo. Il ne fournit aucune donnée du jeu : il faut ta propre cartouche.</sub>
