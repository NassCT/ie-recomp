<p align="center">
  <img src="../media/logo.png" alt="IE Recomp" width="140">
</p>

<h1 align="center">Inazuma Eleven Recomp</h1>

<h3 align="center">Inazuma Eleven, nativo su PC.</h3>
<p align="center">Il gioco DS ricostruito per il tuo computer dalla tua cartuccia: più nitido, più fluido, modificabile.</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><b>Scarica</b></a> ·
  <a href="https://github.com/NassCT/ie-recomp-engine"><b>Codice del motore</b></a> ·
  <a href="#come-giocare">Come giocare</a> · <a href="#il-launcher">Il launcher</a> · <a href="#download">Download</a> · <a href="#perché-ie-recomp">Perché IE Recomp</a> ·
  <a href="../player-guide.it.md">Guida</a> · <a href="../faq.it.md">FAQ</a> ·
  <a href="https://github.com/NassCT/ie-recomp/issues/new">Segnala un problema</a> ·
  <a href="#compilare-dai-sorgenti">Compilare</a> · <a href="#sostieni-ie-recomp">Sostieni</a> · <a href="https://discord.gg/f9UvJyygQt">Discord</a> · <a href="#riconoscimenti">Riconoscimenti</a>
</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><img src="../../assets/badges/download.svg" alt="Scarica IE Recomp"></a>
  <img src="../../assets/badges/windows-10-11-0078d4.svg" alt="Windows 10 e 11">
  <img src="../../assets/badges/game-inazuma-eleven-2-fr-ff8a00.svg" alt="Inazuma Eleven 2, versione francese">
  <a href="https://discord.gg/f9UvJyygQt"><img src="../../assets/badges/discord-join-5865f2.svg" alt="Unisciti al server Discord"></a>
  <a href="https://decompbuddy.com/games/inazuma-eleven-ie-recomp-nintendo-ds"><img src="https://decompbuddy.com/badge.svg" alt="Presente su Decomp Buddy"></a>
</p>

<p align="center"><sub><a href="../../README.md">English</a> · <a href="README.fr.md">Français</a> · <b>Italiano</b> · <a href="README.ja.md">日本語</a></sub></p>

> Traduzione nuova, da rileggere: le correzioni di chi parla italiano sono benvenute (un ticket o una pull request). In caso di dubbio fa fede la [versione inglese](../../README.md).

**Gratis, senza account, nessun file del gioco da scaricare.** Dai al launcher la tua cartuccia e costruisce il gioco per il tuo PC, in pochi minuti. Poi è la tua base per il gioco: salvataggi, mod, editor, obiettivi, screenshot, comandi e musica, in italiano, inglese, francese o giapponese.

<p align="center">
  <img src="../media/launcher-home.webp" width="900" alt="Il launcher IE Recomp: la home con il pulsante Continua e il salvataggio scelto">
  <br><sub>Riprendi la partita da dove l’avevi lasciata. (Dati di esempio del launcher, nessuna immagine del gioco.)</sub>
</p>

## Come giocare

**Cosa ti serve**: la tua copia di una cartuccia DS, come file `.nds` (anche zippato). Con IE Recomp non viene fornito nessun file del gioco, e nessuno viene scaricato. Il launcher riconosce queste cartucce; ogni regione è una versione a sé, con i propri file, quindi puoi tenerne diverse una accanto all’altra (un badge, FR, EU, IT o JP, indica quella con cui giochi).

| Gioco | Cartuccia | Regione | Lingua | Codice |
| --- | --- | --- | --- | --- |
| *Inazuma Eleven* | *Inazuma Eleven* | FR | Français | `YEEF` |
| *Inazuma Eleven* | *Inazuma Eleven* | EU | English | `YEEP` |
| *Inazuma Eleven* | *Inazuma Eleven* | IT | Italiano | `YEEI` |
| *Inazuma Eleven* | *イナズマイレブン* | JP | 日本語 | `YEEJ` (riconosciuta, non ancora supportata) |
| *Inazuma Eleven 2* | *Tempête de Feu* | FR | Français | `BEEF` |
| *Inazuma Eleven 2* | *Tempête de Glace* | FR | Français | `BEBF` |
| *Inazuma Eleven 2* | *Firestorm* | EU | English | `BEEP` |
| *Inazuma Eleven 2* | *Blizzard* | EU | English | `BEBP` |

Le cartucce francesi sono supportate del tutto. Le altre sono già riconosciute e conservate; ciascuna diventa giocabile appena il kit di gioco costruisce la sua regione (il menu dei giochi lo indica, «in attesa del suo kit di gioco», e il launcher la costruisce da solo dopo l’aggiornamento). L’editor dei salvataggi e l’editor restano in sola lettura finché il loro formato non è verificato.

1. **Scarica il launcher** dalla [pagina delle versioni](https://github.com/NassCT/ie-recomp/releases/latest) (quale file: vedi [Download](#download)), oppure da un catalogo di giochi (vedi [Cataloghi di giochi](#cataloghi-di-giochi)).
2. **Avvialo.** Windows può dire «PC protetto da Windows», perché il file non è firmato: fai clic su «Ulteriori informazioni», poi «Esegui comunque». Non servono diritti di amministratore. Senza un kit di gioco, il launcher lo scarica prima (qualche MB); gli archivi lo contengono già.
3. **Dai la tua cartuccia**: trascina il file `.nds` sulla finestra o fai clic su «Scegli la cartuccia». Il launcher la controlla (dimensione e SHA-1), la copia nella sua cartella e costruisce il gioco per il tuo PC; il tuo file resta dov’è. La prima volta richiede qualche minuto: su Windows il launcher scarica una volta il compilatore (circa 190 MB); su Linux usa il compilatore C++ del sistema (`g++` o `clang++`).
4. **Gioca**: «Nuova partita», «Continua», oppure importa un salvataggio (`.sav`) dal tuo DS o da un emulatore.

Ogni gioco, versione e regione ha i propri salvataggi, impostazioni, mod e screenshot: passa dall’uno all’altro con il menu **Gioco** in alto. Le cartucce europee e italiana di un gioco leggono i salvataggi l’una dell’altra.

## Il launcher

| | |
| --- | --- |
| 🏠 **Home** | Continua l’ultimo salvataggio con un clic, o inizia una nuova partita in un nuovo file di salvataggio. Il salvataggio scelto mostra capitolo, squadra, livello e tempo di gioco; lo sfondo è una tua immagine se ne metti una in `backgrounds/`. **Ctrl K** cerca in tutto il launcher (pagine, impostazioni, salvataggi, azioni). |
| 💾 **Salvataggi** | Ogni salvataggio della versione con livello, rosa, tempo, capitolo e obiettivi; ordina, importa, duplica, rinomina, esporta ed elimina (un salvataggio eliminato si può ripristinare). I tuoi salvataggi rapidi (savestate) con immagine e luogo. Prima di ogni partita viene fatta una copia di sicurezza. |
| ✏️ **Editor dei salvataggi** | Cambia i punti prestigio e amicizia, il numero di oggetti e i livelli dei giocatori di un salvataggio di IE2, solo con i campi noti come sicuri. Ogni valore è controllato, i checksum del salvataggio sono ricalcolati e viene tenuta una copia di sicurezza («Ripristina la versione precedente»). |
| 🏆 **Obiettivi** | Per salvataggio: sbloccati, in corso e bloccati, con i progressi. |
| 🖼️ **Galleria** | I tuoi screenshot in gioco (F12): vista grande, precedente e successivo, filtro per versione, copia negli appunti, eliminazione e ripristino. |
| 🧩 **Mod** | Installa da una cartella o da un `.zip`, attiva e disattiva, imposta le opzioni, scegli l’ordine di caricamento (i conflitti sono indicati). Testo HD e texture HD sono inclusi nel gioco; anche le traduzioni del testo del gioco sono mod. |
| 🛠️ **Editor** | Giocatori, tecniche speciali, squadre, divise, partite della storia, oggetti e negozi, letti dalla tua cartuccia e salvati come una mod da condividere. |
| ⚙️ **Impostazioni** | Icone dei pulsanti (Xbox, PlayStation, Nintendo, tastiera), copie di sicurezza, lingua del launcher e del testo del gioco, cosa fa il launcher mentre giochi, aggiornamenti, cartelle, Discord, riconoscimenti. |
| 🎮 **Comandi** | Impostazioni › Comandi disegna un DS aperto con accanto a ogni pulsante il suo tasto o pulsante del controller: fai clic su uno e premi il nuovo tasto. Anche le scorciatoie (avanti veloce, riavvolgimento, salvataggio e caricamento rapidi, screenshot, schermo intero…), per tastiera e controller. Il menu di pausa del gioco legge le stesse impostazioni. |
| 🎵 **Musica** | Il pulsante della musica riproduce il tema principale, la sigla iniziale e i titoli di coda di ogni gioco di cui hai dato la cartuccia (*Inazuma Eleven 2* e *Inazuma Eleven*, raggruppati per gioco), decodificati dalla tua cartuccia: coda, casuale, ripetizione e volume. Silenzioso mentre il gioco è in esecuzione. |
| 💬 **Discord** | Il tuo profilo mostra che stai giocando, poi il capitolo, il luogo e il punteggio della partita. |
| ⌨️ **Tastiera e controller** | Tutto il launcher funziona con le frecce o la croce direzionale, Invio (A), Esc (B) e Q / E (LB / RB). |

<p align="center">
  <img src="../media/launcher-saves.webp" width="440" alt="La scheda Salvataggi: la lista dei salvataggi e il salvataggio scelto con livello, rosa, tempo e obiettivi">
  &nbsp;
  <img src="../media/launcher-editor.webp" width="440" alt="La scheda Editor: un giocatore con nome, ruolo, elemento e statistiche">
  <br><sub>Salvataggi ed editor, mostrati con i dati di esempio del launcher e nessuna immagine del gioco.</sub>
</p>

Nel gioco stesso: 3D fino a ×8, texture più morbide, 3D a 60 fps (prototipo), FSR 1 e SMAA, schermi affiancati in 16:9 o impilati, tastiera e gamepad, avanti veloce, riavvolgimento e savestate, tutto impostato nel menu di pausa del gioco (Esc).

## Download

Ogni versione del launcher nella [pagina delle versioni](https://github.com/NassCT/ie-recomp/releases/latest) ha questi file. Ogni file che il launcher scarica è controllato con i checksum SHA-256 della versione prima di essere usato.

| File | Cos’è | Aggiornamenti |
| --- | --- | --- |
| `IE-Recomp-Launcher-<versione>-Windows-x64-Setup.exe` | **Programma di installazione** (Windows, consigliato): voce nel menu Start, disinstallazione | **Si aggiorna da solo**: launcher e kit di gioco, un clic su **Aggiorna** |
| `IE-Recomp-Launcher-<versione>-Windows-x64-Portable.exe` | File unico **portatile**: solo il launcher, nulla installato | **Nessun aggiornamento automatico**: scarica la nuova versione dalla pagina delle versioni |
| `IE-Recomp-<versione>-Windows-x64.zip` | Archivio portatile: `IE-Recomp.exe`, il kit di gioco (`sdk/`) e `recomplauncher.json`; da estrarre dove vuoi | Nessun aggiornamento automatico (aggiornato dai cataloghi di giochi) |
| `IE-Recomp-<versione>-Linux-x64.AppImage` | Linux, portatile, con il kit di gioco dentro | Nessun aggiornamento automatico (aggiornato dai cataloghi di giochi) |
| `IE-Recomp-<versione>-Linux-x64.tar.xz` | Lo stesso, come cartella: avvia `AppRun` | Nessun aggiornamento automatico |
| `IE-Recomp-Launcher-<versione>-SHA256.txt` | I checksum dei file qui sopra | |

**Le copie portatili non si aggiornano mai da sole.** Non cercano nemmeno nuove versioni: Impostazioni › Aggiornamenti indica «Versione portatile: aggiornamenti disattivati», con un pulsante verso la pagina delle versioni. Una copia è portatile quando il suo nome contiene `-Portable`, quando accanto c’è un file chiamato `portable` (o `portable.txt`), quando è uno degli archivi qui sopra (`recomplauncher.json` o `sdk/` accanto), oppure, su Windows, quando non è stata installata dal programma di installazione (nessun `uninstall.exe` accanto). Solo la copia del programma di installazione si aggiorna da sola; puoi disattivarne la verifica automatica in Impostazioni › Launcher.

### Cataloghi di giochi

**[Quiver Launcher](https://quiverlauncher.com)** e **[RecompLauncher](https://recomplauncher.com)** installano ricompilazioni e le tengono aggiornate (IE Recomp è in fase di proposta a entrambi). Installano l’archivio portatile, leggono `recomplauncher.json` (i tre giochi, le cartucce di ogni regione e i comandi qui sotto), chiedono la tua cartuccia, costruiscono il gioco una volta e lo avviano. Installato così, IE Recomp non si aggiorna mai da solo e tiene tutto (impostazioni, salvataggi, mod, screenshot, log, la cartuccia copiata, il gioco costruito) nella cartella dei dati del catalogo; Impostazioni › Aggiornamenti indica quale catalogo lo gestisce.

Lo stesso programma lo fa dalla riga di comando:

```bash
IE-Recomp --prepare --data <dir> --ie2firestorm=<cartridge.nds or .zip> [--ie2blizzard=…] [--ie1=…] [--dry-run]
IE-Recomp --play --data <dir> [--game=ie2firestorm|ie2blizzard|ie1]
IE-Recomp --help
```

`--ie2firestorm`, `--ie2blizzard` e `--ie1` accettano la cartuccia di quel gioco di qualsiasi regione (la sua intestazione dice quale); per tenere più regioni, ognuna ha anche la propria opzione (`--ie2firestorm-en`, `--ie2blizzard-en`, `--ie1en`, `--ie1it`). `--prepare` costruisce il gioco senza finestra e stampa righe di avanzamento; `--play` avvia la versione scelta con il suo ultimo salvataggio e restituisce il codice di uscita del gioco. Dettagli: [docs/development.md](../development.md#game-catalogs-quiver-launcher-recomplauncher) (in inglese).

## Perché IE Recomp

Cosa ottieni rispetto al gioco su DS o in un emulatore:

| | Nintendo DS | Emulatore | **IE Recomp** |
| --- | --- | --- | --- |
| Come funziona | La console | Un programma imita tutto il DS, processore compreso | **Il codice del gioco stesso, tradotto per il tuo PC** |
| Immagine | 256 × 192 per schermo | Dipende dall’emulatore | **3D fino a ×8, texture morbide, 3D a 60 fps (prototipo), FSR 1, SMAA** |
| Schermi | Due, uno sopra l’altro | Di solito affiancati o impilati | **16:9 affiancati o impilati, schermo inferiore ingrandito** |
| Salvataggi | Nel gioco | Nel gioco, savestate | **Nel gioco, savestate, riavvolgimento, una copia di sicurezza prima di ogni partita, un editor dei salvataggi** |
| Mod e traduzioni | — | File da modificare a mano | **Una scheda Mod, testo HD, texture HD, traduzioni del testo del gioco** |
| Modificare il gioco | — | Strumenti di hacking | **Un editor integrato: giocatori, tecniche, squadre, partite, oggetti, negozi** |
| Discord | — | «Sta giocando» al massimo | **Capitolo, luogo, punteggio della partita** |
| Aggiornamenti | — | A mano | **Un clic con il programma di installazione, ogni file controllato** |
| Avere il gioco | La tua cartuccia | Un file che fornisci tu | **La tua cartuccia, costruita sul tuo PC; nulla viene scaricato** |

## Stato del progetto

| Gioco | Versione | Stato |
| --- | --- | --- |
| **Inazuma Eleven 2: Fire Storm** | francese (`BEEF`) | ✅ Giocabile. Test automatici giocano la storia dall’inizio al capitolo 2 a ogni modifica. |
| **Inazuma Eleven 2: Blizzard** | francese (`BEBF`) | ✅ Giocabile (stesso codice di gioco di Fire Storm). |
| **Inazuma Eleven** | francese (`YEEF`) | 🧪 Riconosciuto e preparato come IE2, con i propri salvataggi, impostazioni, mod e immagini; richiede il kit di gioco 0.1.60 o successivo. L’editor dei salvataggi non modifica ancora i salvataggi di IE1. |
| **Inazuma Eleven 2: Firestorm, Blizzard** | europee (`BEEP`, `BEBP`) | 🧪 Riconosciute e conservate; giocabili quando il kit di gioco costruirà la versione europea. Editor in sola lettura. |
| **Inazuma Eleven** | europea, italiana (`YEEP`, `YEEI`) | 🧪 Riconosciute e conservate; giocabili quando il kit di gioco costruirà ogni regione. Editor in sola lettura. |
| **Inazuma Eleven** | giapponese (`YEEJ`) | ⛔ Riconosciuta, non ancora supportata: il launcher lo dice e non la conserva. |
| Altri giochi di *Inazuma Eleven* | | 🔜 Più avanti |

| Sistema | Stato |
| --- | --- |
| **Windows 10 / 11** | ✅ Programma di installazione, file unico portatile, archivio portatile |
| **Linux** | 🧪 AppImage e archivio (ancora poco provati dai giocatori) |
| **macOS** | 🔜 Più avanti |

Hai trovato un bug? [Segnalalo](https://github.com/NassCT/ie-recomp/issues/new) con quello che stavi facendo e, se puoi, uno screenshot, oppure parlane su [Discord](https://discord.gg/f9UvJyygQt).

## Come funziona

Il gioco DS è **ricompilato staticamente**: ognuna delle sue funzioni è tradotta una volta dal codice ARM al C++, poi compilata sul tuo PC dal launcher. Le parti del DS con cui il gioco comunica (gli schermi, il 2D e il 3D, l’audio, il touch screen, i salvataggi) sono ricostruite nel motore, che aggiunge ciò che un DS non sa fare: alta risoluzione, filtri, mod.

**Il gioco non viene mai scaricato.** È costruito sul tuo PC, dalla tua cartuccia. Questo repository non contiene nessuna ROM e nessun salvataggio; le immagini, le icone e le musiche del gioco mostrate nel launcher sono lette dalla tua cartuccia. Il motore è un progetto separato; il suo **kit di gioco** compilato (il traduttore, il runtime, nessun dato del gioco) è pubblicato nelle versioni di questo repository.

## Lingue

Il launcher è in **inglese**, **francese**, **italiano** e **giapponese**: ogni lingua di una cartuccia supportata è una lingua a tutti gli effetti del progetto. Al primo avvio prende la lingua del tuo sistema se è una di queste, altrimenti l’inglese; Impostazioni › Lingua la cambia (e il menu di pausa del gioco; italiano e giapponese vi arrivano con il prossimo kit di gioco, i kit precedenti mostrano l’inglese). Il testo del gioco resta nella lingua della tua cartuccia; le mod di traduzione lo cambiano. Le traduzioni italiana e giapponese sono nuove: le correzioni di chi parla queste lingue sono benvenute (un ticket o una pull request).

Chiunque può aggiungere una lingua al launcher, senza programmare: copia `src/i18n/locales/en.json`, traducilo e controllalo con `npm run check-i18n` ([istruzioni](../adding-a-language.md), in inglese). Tedesco e spagnolo sono i prossimi candidati; non hanno ancora un catalogo.

## Compilare dai sorgenti

Il launcher usa [Tauri 2](https://tauri.app) (Rust) con React e TypeScript. Servono [Node.js](https://nodejs.org) 20 o successivo e [Rust](https://rustup.rs); su Linux, anche le librerie di Tauri (`libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `librsvg2-dev`).

```bash
npm install
npm run tauri dev                  # the launcher window, in development
npm run dev                        # only the interface, in the browser, with sample data (http://localhost:1420)
npm test                           # translations and TypeScript types
cd src-tauri && cargo test --lib   # the Rust side (saves, preparation, updates, music…)
npm run build                      # the production interface (dist/)
npm run tauri build                # the full application (and its installer on Windows)
```

`IE_RECOMP_DIR=<cartella>` tiene tutto in una sola cartella; `IE_RECOMP_DEV_KIT=<.zip o cartella del kit>` prova un kit di gioco che hai compilato tu. Le cartelle, le variabili, il processo di pubblicazione e l’organizzazione del codice: [docs/development.md](../development.md) (in inglese). Contribuire: [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Aiuto

[Guida del giocatore](../player-guide.it.md) ([English](../player-guide.md), [français](../player-guide.fr.md), [日本語](../player-guide.ja.md)) · [FAQ](../faq.it.md) ([English](../faq.md), [français](../faq.fr.md), [日本語](../faq.ja.md)) · [Comandi](../player-guide.it.md#i-comandi) · [In caso di problemi](../player-guide.it.md#in-caso-di-problemi) · [Aggiungere una lingua](../adding-a-language.md) · [Sviluppo](../development.md) · [Segnala un bug](https://github.com/NassCT/ie-recomp/issues/new) · [Discord](https://discord.gg/f9UvJyygQt)

<details>
<summary><b>Dove sono i tuoi file</b></summary>

I tuoi dati sono tenuti separati dal launcher, quindi una reinstallazione non ne perde nessuno.

| Cosa | Windows | Linux |
|---|---|---|
| impostazioni, `saves/`, `mods/`, `backups/`, `logs/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| screenshot | `Immagini\IE Recomp` | `~/Pictures/IE Recomp` |
| la cartuccia copiata, il kit, il gioco preparato | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

Impostazioni › Cartelle apre ciascuna di esse. Se installato da Quiver Launcher o RecompLauncher, tutto è nella cartella dei dati di quel catalogo per il gioco (`recompdata`), e il kit è quello dell’archivio.

Per disinstallare (programma di installazione): Impostazioni di Windows, App, «Inazuma Eleven Recomp», Disinstalla. Una copia portatile: elimina il suo file. Salvataggi, impostazioni e screenshot restano.

</details>

## Sostieni IE Recomp

**IE Recomp è gratuito e fatto nel tempo libero.** Una donazione aiuta a farlo andare avanti e a portare altri giochi della serie su PC. I link sono nella [versione inglese](../../README.md#support-ie-recomp).

Niente soldi? Una ⭐ su questo repository, la segnalazione di un bug o una traduzione aiutano altrettanto. Vieni a parlarne su **[Discord](https://discord.gg/f9UvJyygQt)**.

## Riconoscimenti

- La ricompilazione è partita da [ie3ogre-nds-recomp](https://github.com/matheus2x/ie3ogre-nds-recomp) di matheus2x (licenza MIT), con [ds-decomp](https://github.com/AetiasHax/ds-decomp) (`dsd`).
- [SDL 3](https://libsdl.org), [Dear ImGui](https://github.com/ocornut/imgui), AMD FidelityFX FSR 1, SMAA, [Tauri](https://tauri.app) e React. Caratteri: Kanit e Barlow Semi Condensed (SIL Open Font Licence). Licenze complete nella cartella `licenses/` del kit di gioco.

## Licenza

Il codice del launcher è sotto [licenza MIT](../../LICENSE). *Inazuma Eleven* appartiene a LEVEL-5 Inc.; le immagini, le icone e le musiche del gioco mostrate dal launcher sono lette dalla cartuccia del giocatore, e gli sfondi di fuoco e ghiaccio in `src/assets/backgrounds/` mostrano personaggi e logo di LEVEL-5: nessuno di questi è coperto da questa licenza.

<sub>*Inazuma Eleven* è una serie di LEVEL-5. IE Recomp è un progetto di fan non ufficiale, non affiliato a LEVEL-5 né a Nintendo. Non fornisce alcun dato del gioco: ti serve la tua cartuccia.</sub>
