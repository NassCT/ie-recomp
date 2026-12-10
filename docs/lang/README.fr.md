<p align="center">
  <img src="../media/logo.png" alt="IE Recomp" width="140">
</p>

<h1 align="center">Inazuma Eleven Recomp</h1>

<h3 align="center">Inazuma Eleven, en natif sur PC.</h3>
<p align="center">Le jeu DS reconstruit pour ton ordinateur depuis ta propre cartouche : plus net, plus fluide, modifiable.</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><b>Télécharger</b></a> ·
  <a href="#comment-jouer">Comment jouer</a> · <a href="#fonctions">Fonctions</a> · <a href="#pourquoi-ie-recomp">Pourquoi IE Recomp</a> ·
  <a href="../player-guide.fr.md">Guide</a> · <a href="../faq.fr.md">FAQ</a> ·
  <a href="https://github.com/NassCT/ie-recomp/issues/new">Signaler un problème</a> ·
  <a href="#soutenir-ie-recomp">Soutenir</a> · <a href="https://discord.gg/f9UvJyygQt">Discord</a> · <a href="#crédits">Crédits</a>
</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><img src="../../assets/badges/telecharger.svg" alt="Télécharger IE Recomp"></a>
  <img src="../../assets/badges/windows-10-11-0078d4.svg" alt="Windows 10 et 11">
  <img src="../../assets/badges/jeu-inazuma-eleven-2-fr-ff8a00.svg" alt="Inazuma Eleven 2, version française">
  <a href="https://discord.gg/f9UvJyygQt"><img src="../../assets/badges/discord-rejoindre-5865f2.svg" alt="Rejoindre le serveur Discord"></a>
</p>

<!-- Dons : remplacer chaque #soutenir-ie-recomp par ta page (liens dans la partie Soutenir). -->
<p align="center">
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/sponsor-ea4aaa.svg" alt="Sponsor sur GitHub"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/buy-me-a-coffee-ffdd00.svg" alt="Buy me a coffee"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/ko-fi-ff5e5b.svg" alt="Ko-fi"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/paypal-003087.svg" alt="PayPal"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/patreon-000.svg" alt="Patreon"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/stripe-635bff.svg" alt="Faire un don avec Stripe"></a>
</p>

<p align="center"><sub><a href="../../README.md">English</a> · <b>Français</b></sub></p>

**Gratuit, sans compte, rien d'autre à télécharger que le launcher.** Donne-lui ta cartouche et il construit le jeu pour ton PC, en quelques minutes.

<p align="center">
  <img src="../media/launcher-home.webp" width="900" alt="Le launcher IE Recomp : l'accueil avec le bouton Continuer et la sauvegarde choisie">
  <br><sub>Reprends ta partie là où tu l'as laissée.</sub>
</p>

## Comment jouer

**Ce qu'il te faut** : ta propre copie de la cartouche DS française, en fichier `.nds` (zippé, ça marche aussi pour les archives ci-dessous). Aucun fichier du jeu n'est fourni avec IE Recomp, et aucun n'est téléchargé.

| Jeu | Cartouche (code du jeu) |
| --- | --- |
| *Inazuma Eleven 2 : Tempête de Feu* | française, `BEEF` |
| *Inazuma Eleven 2 : Tempête de Glace* | française, `BEBF` |
| *Inazuma Eleven* | française, `YEEF` |

**Où le trouver**

- **[Les versions sur GitHub](https://github.com/NassCT/ie-recomp/releases/latest)**, la page officielle :
  - Windows : `IE-Recomp-Launcher-<version>-Windows-x64-Setup.exe` (installateur, se met à jour tout seul), ou `IE-Recomp-<version>-Windows-x64.zip` (portable : dézippe où tu veux, lance `IE-Recomp.exe`) ;
  - Linux : `IE-Recomp-<version>-Linux-x64.AppImage`, ou le même dossier en `IE-Recomp-<version>-Linux-x64.tar.xz` (lance `AppRun`).
- **[Quiver Launcher](https://quiverlauncher.com)** et **[RecompLauncher](https://recomplauncher.com)**, des lanceurs qui installent les recompilations et les tiennent à jour (IE Recomp leur est proposé). Ils installent l'archive portable, demandent ta cartouche, construisent le jeu une fois et le lancent ; les mises à jour viennent d'eux.

**Étapes** (installateur ou archive portable)

1. **Lance Inazuma Eleven Recomp.** Windows peut afficher « Windows a protégé votre ordinateur », parce que le fichier n'est pas signé : clique sur « Informations complémentaires », puis « Exécuter quand même ». Pas besoin d'être administrateur. Le launcher de l'installateur télécharge le kit du jeu au premier lancement (quelques Mo) ; les archives l'ont déjà.
2. **Donne ta cartouche** : glisse le fichier `.nds` sur la fenêtre ou clique sur « Choisir la cartouche ». Le launcher la vérifie et construit le jeu pour ton PC, en quelques minutes la première fois ; ton fichier ne bouge pas. Sous Windows, il télécharge une fois le compilateur (environ 190 Mo) ; sous Linux, il utilise le compilateur C++ du système (`g++` ou `clang++`).
3. **Joue** : « Nouvelle partie », ou importe ta sauvegarde (`.sav`).

<sub>Autres fichiers d'une version : `IE-Recomp-Launcher-<version>-Windows-x64-Portable.exe` (le launcher seul) · `IE-Recomp-Launcher-<version>-SHA256.txt` (sommes de contrôle)</sub>

Les mises à jour se font en un clic sur **Mettre à jour**, pour le launcher comme pour le jeu. Chaque fichier est vérifié (SHA-256) avant d'être installé. Installé par Quiver Launcher ou RecompLauncher, IE Recomp ne se met jamais à jour lui-même et range tout dans le dossier de données de ce lanceur (Paramètres › Mises à jour l'indique).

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

## Pourquoi IE Recomp

Ce que tu gagnes par rapport au jeu sur DS ou dans un émulateur :

| | Nintendo DS | Émulateur | **IE Recomp** |
| --- | --- | --- | --- |
| Comment ça tourne | La console | Un programme imite toute la DS, processeur compris | **Le code du jeu lui-même, traduit pour ton PC** |
| Image | 256 × 192 par écran | Selon l'émulateur | **3D jusqu'à ×8, textures lissées, 3D à 60 images/s (prototype), FSR 1, SMAA** |
| Écrans | Deux, l'un au-dessus de l'autre | En général côte à côte ou empilés | **16:9 large ou empilés, écran du bas agrandi** |
| Sauvegardes | Dans le jeu | Dans le jeu, états sauvegardés | **Dans le jeu, états sauvegardés, retour en arrière, copie avant chaque partie** |
| Mods et traductions | — | Patcher des fichiers à la main | **Un onglet Mods, texte HD, textures HD, traductions du texte du jeu** |
| Modifier le jeu | — | Outils de hack | **Un éditeur intégré : joueurs, techniques, équipes, matchs, objets, boutiques** |
| Discord | — | « En train de jouer » au mieux | **Chapitre, lieu, score du match** |
| Mises à jour | — | À la main | **Un clic, chaque fichier vérifié** |
| Avoir le jeu | Ta cartouche | Un fichier que tu fournis | **Ta cartouche, construite sur ton PC ; rien n'est téléchargé** |

## Où en est le projet

| Jeu | Version | État |
| --- | --- | --- |
| **Inazuma Eleven 2 : Tempête de Feu** | française (`.nds`) | ✅ Jouable. Des tests automatiques jouent l'histoire du début jusqu'au chapitre 2 à chaque changement. |
| Les autres *Inazuma Eleven* | | 🔜 Plus tard |

| Système | État |
| --- | --- |
| **Windows 10 / 11** | ✅ Installateur, archive portable |
| **Linux** | 🧪 AppImage et archive à partir de la prochaine version (pas encore essayées par des joueurs) |
| **macOS** | 🔜 Plus tard |

Un bug ? [Signale-le](https://github.com/NassCT/ie-recomp/issues/new) avec ce que tu faisais et, si tu peux, une capture d'écran, ou dis-le sur [Discord](https://discord.gg/f9UvJyygQt).

## Comment ça marche

Le jeu DS est **recompilé statiquement** : chacune de ses 14 633 fonctions est traduite une fois du code ARM vers du C++, puis compilée pour ton PC. Les parties de la DS auxquelles le jeu parle (les écrans, la 2D et la 3D, le son, l'écran tactile, les sauvegardes) sont reconstruites dans le moteur, qui ajoute ce qu'une DS ne sait pas faire : haute résolution, filtres, mods.

**Le jeu n'est jamais téléchargé.** Il est construit sur ton PC, depuis ta cartouche. Ce dépôt ne contient aucune ROM, aucune sauvegarde et aucune image du jeu ; les images du launcher sont lues dans ta propre cartouche.

## Aide

[Guide du joueur](../player-guide.fr.md) ([in English](../player-guide.md)) · [FAQ](../faq.fr.md) · [Ajouter une langue](../adding-a-language.md) · [Développement](../development.md) · [Contribuer](../../CONTRIBUTING.md) · [Signaler un bug](https://github.com/NassCT/ie-recomp/issues/new) · [Discord](https://discord.gg/f9UvJyygQt)

<details>
<summary><b>Où sont tes fichiers</b></summary>

Tes données sont gardées à part du launcher : une réinstallation n'en perd aucune.

| Quoi | Windows | Linux |
|---|---|---|
| réglages, `saves/`, `mods/`, `backups/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| captures d'écran | `Images\IE Recomp` | `~/Pictures/IE Recomp` |
| la cartouche copiée, le kit, le jeu préparé | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

Installé par Quiver Launcher ou RecompLauncher, tout (sauvegardes, réglages, mods, captures, journaux, la cartouche copiée et le jeu préparé) est dans le dossier de données de ce lanceur pour le jeu (`recompdata`), et le kit est celui de l'archive.

Pour désinstaller : Paramètres de Windows, Applications, « Inazuma Eleven Recomp », Désinstaller. Tes sauvegardes, réglages et captures restent.

</details>

## Soutenir IE Recomp

**IE Recomp est gratuit et fait sur du temps libre.** Un don aide à le continuer et à amener d'autres jeux de la série sur PC.

<!-- Remplacer chaque #soutenir-ie-recomp ci-dessous par ta page :
     GitHub Sponsors : https://github.com/sponsors/PSEUDO
     Buy Me a Coffee : https://buymeacoffee.com/PSEUDO
     Ko-fi :           https://ko-fi.com/PSEUDO
     PayPal :          https://paypal.me/PSEUDO
     Patreon :         https://patreon.com/PSEUDO
     Stripe :          ton lien de paiement Stripe -->
<p align="center">
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/sponsor-sur-github-ea4aaa.svg" alt="Sponsor sur GitHub" height="40"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/buy-me-a-coffee-ffdd00.svg" alt="Buy me a coffee" height="40"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/ko-fi-ff5e5b.svg" alt="Ko-fi" height="40"></a>
  <br>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/paypal-003087.svg" alt="PayPal" height="40"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/patreon-000000.svg" alt="Patreon" height="40"></a>
  <a href="#soutenir-ie-recomp"><img src="../../assets/badges/stripe-635bff.svg" alt="Faire un don avec Stripe" height="40"></a>
</p>

Pas d'argent ? Une ⭐ sur ce dépôt, un bug signalé ou une traduction aident tout autant. Viens discuter sur **[Discord](https://discord.gg/f9UvJyygQt)**.

## Crédits

- La recompilation est partie d'[ie3ogre-nds-recomp](https://github.com/matheus2x/ie3ogre-nds-recomp) de matheus2x (licence MIT), avec [ds-decomp](https://github.com/AetiasHax/ds-decomp) (`dsd`).
- [SDL 3](https://libsdl.org), [Dear ImGui](https://github.com/ocornut/imgui), AMD FidelityFX FSR 1, SMAA, [Tauri](https://tauri.app) et React. Polices : Kanit et Barlow Semi Condensed (SIL Open Font Licence). Licences complètes dans le dossier `licenses/` du kit du jeu.

<sub>*Inazuma Eleven* est une série de LEVEL-5. IE Recomp est un projet de fans non officiel, sans lien avec LEVEL-5 ni Nintendo. Il ne fournit aucune donnée du jeu : il faut ta propre cartouche.</sub>
