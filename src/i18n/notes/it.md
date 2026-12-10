# Note di versione per i giocatori

Traduzione di en.md: stesse versioni, stesse voci, stessi titoli di sezione (tradotti). Le versioni precedenti alla 0.1.30 sono solo in inglese. Traduzione nuova: le correzioni di chi parla italiano sono benvenute.

## 0.1.31

### Novità
- **Scorrimento fluido**: la nuova impostazione Sincronia verticale (Impostazioni › Schermo, Auto di base) evita che l'immagine scatti o si strappi scorrendo a schermo intero.
- **Lo schermo panoramico in un'unica impostazione**: Impostazioni › Schermo ha ora una sola scelta Schermo panoramico, Auto, 16:9, 21:9 o No, che allarga insieme la finestra e il 3D, come nel menu di pausa; Auto sceglie in base alla forma del tuo schermo.
- **Touch screen con il controller**: Impostazioni › Comandi regola il cursore dello stilo del controller: la levetta che lo muove, la velocità, l'accelerazione e i tasti che toccano.
- **Tutte le regioni della tua cartuccia**: Inazuma Eleven 2 Firestorm e Blizzard europei, e Inazuma Eleven europeo e italiano sono ora riconosciuti e conservati, ciascuno come una versione a sé accanto a quelle francesi. Diventano giocabili appena il kit di gioco costruisce la loro regione; il menu dei giochi indica quando uno è in attesa. Inazuma Eleven giapponese è riconosciuto, ma non ancora supportato.
- **Badge della regione**: un piccolo badge FR, EU, IT o JP accanto al nome del gioco indica la cartuccia con cui giochi, nella home, nei salvataggi, nella galleria, nelle mod, nella musica e nella ricerca.
- **Italiano e giapponese**: il launcher parla ora anche italiano e giapponese, e si avvia nella lingua del tuo sistema quando è inglese, francese, italiano o giapponese.
- **Cosa cambia tra Fire Storm e Blizzard**: la (i) accanto al nome del gioco ora elenca i giocatori, le tecniche speciali, gli avversari e le divise di ogni versione, e tiene le differenze della storia dietro un pulsante « Mostra gli spoiler ».
- **Segnala un bug dal launcher**: «Segnala un bug» (in basso a destra, o Impostazioni › Avanzate) invia un titolo, una descrizione, fino a 3 screenshot e l'ultimo registro del gioco al forum dei bug del server Discord, con gioco, versioni e sistema già compilati. Se non si può inviare, salvala in .zip per pubblicarla tu.
- **Modalità diagnostica e registri del gioco** (Impostazioni › Avanzate): ogni partita tiene il suo registro (gli ultimi 10 per gioco), da leggere, copiare, salvare o allegare a una segnalazione; con la modalità diagnostica il gioco scrive registri dettagliati che aiutano a trovare un bug.

### Modifiche
- **Nuove impostazioni predefinite**: una nuova installazione parte in inglese, a schermo intero e con lo schermo panoramico su Auto, e le copie di sicurezza tengono fino a 250 MB, salvataggi rapidi compresi. Le copie di sicurezza ancora ai vecchi 100 MB passano una volta a 250 MB; le altre impostazioni che hai già scelto restano.
- **Riavvolgimento con il controller**: tenere premuto L2 riavvolge, tenere premuto R2 accelera ancora (Impostazioni › Comandi).
- **Discord sempre attivo**: il tuo profilo Discord mostra che stai giocando quando l’app Discord è aperta; l’interruttore in Impostazioni › Informazioni non c’è più.
- **Una voce per gioco**: il menu dei giochi torna a una voce per gioco, Inazuma Eleven e Inazuma Eleven 2 (Fire Storm | Blizzard), con la regione e la lingua della cartuccia che hai dato. «Aggiungi una cartuccia» elenca le regioni compatibili, riconosce il file e lo mette da solo sotto la versione giusta; un gioco che hai in due regioni ha un piccolo selettore FR / EU·EN.
- **La risoluzione 3D per dimensione**: le scelte indicano ora la dimensione di ogni schermo, da DS originale (256 × 192) a 2560 × 1920, con il multiplo in piccolo, invece di nomi come 720p che per i video significano altro.
- **Editor solo sulle cartucce verificate**: l’editor dei salvataggi e l’editor modificano le cartucce francesi; per le altre regioni mostrano i dati in sola lettura finché il loro formato non è verificato.

### Correzioni
- **Aggiungere una cartuccia dal menu dei giochi**: scelto il file, la preparazione del gioco ora appare nella home con il suo avanzamento, come per la tua prima cartuccia, invece di procedere senza mostrare nulla dietro un errore; Annulla funziona in ogni fase e non lascia copie a metà; il launcher non chiede più di chiudere un gioco già chiuso; e il menu dei giochi ha un solo «Aggiungi una cartuccia».
- **Una finestra più grande e un benvenuto più chiaro**: il launcher si apre più grande (circa tre quarti dello schermo), la barra delle scorciatoie in basso non lascia più trasparire il testo, la pagina di benvenuto sta tutta senza scorrere (l’elenco delle cartucce accettate si apre su richiesta) e, prima della tua prima cartuccia, il menu dei giochi mostra « Nessun gioco » invece di nominare un gioco.
- **Salvataggi rapidi con mod**: l'elenco dei salvataggi rapidi ora indica le mod di ogni gruppo di slot, e le stesse mod ritrovano i loro salvataggi rapidi dopo un nuovo salvataggio nell'editor o una mod rimessa con un altro nome.

## 0.1.30

### Novità
- **Inazuma Eleven 1**: la tua cartuccia francese di Inazuma Eleven è ora riconosciuta e preparata come IE2. Sceglila nel menu dei giochi in alto; ha i suoi salvataggi, impostazioni, mod, immagini e il suo editor. Richiede il kit di gioco 0.1.60, che il launcher scarica da solo.
- **Navigazione con tastiera e controller**: le frecce o la croce direzionale passano da un pulsante all’altro, Invio (A) preme, Esc (B) chiude, Q / E (LB / RB) cambiano scheda, come indicano gli aiuti in fondo allo schermo.
- **Galleria: vista grande ed eliminazione**: un doppio clic (o Invio, A) mostra uno screenshot in grande, e Canc (Y) lo mette da parte dopo una conferma.
- **Editor: più dettagli sulle partite**: il livello dell’avversario, il campo, la regola, la musica, il tempo in cui inizia la partita, la schermata VS, e se l’avversario tiene i giocatori che hai reclutato.
- **Editor: prezzi di reclutamento**: la pagina di un giocatore mostra e cambia il livello a cui arriva e il suo costo in punti amicizia.

### Modifiche
- **Ogni impostazione del gioco in un solo posto**: schermo, audio, avanti veloce, riavvolgimento e notifiche degli obiettivi si impostano ora solo nel menu di pausa del gioco, che li applica subito. Il launcher tiene la lingua, le icone dei pulsanti, le copie di sicurezza, gli aggiornamenti, le cartelle e Discord.
- **Salvataggi e mod per gioco**: i salvataggi e le mod di IE1 compaiono solo sotto IE1, quelli di IE2 solo sotto IE2.

### Correzioni
- **Salvataggi di altre regioni**: un salvataggio fatto con una cartuccia spagnola, europea o di un’altra regione è ora elencato sotto entrambe le versioni di IE2, con una piccola etichetta che ne indica la cartuccia.
- **Controller Xbox via Bluetooth**: ora mostra i pulsanti Xbox invece di quelli PlayStation.
- **Pulsanti che non facevano nulla**: sono stati tolti, e il pulsante del salvataggio sopra gli obiettivi apre la lista dei salvataggi.
