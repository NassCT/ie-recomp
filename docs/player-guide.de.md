# Spielerhandbuch

So spielst du **Inazuma Eleven Recomp** nach der Installation (Installation: siehe [README](lang/README.de.md#so-spielst-du)). Auch auf [Englisch](player-guide.md), [Französisch](player-guide.fr.md), [Italienisch](player-guide.it.md), [Japanisch](player-guide.ja.md) und [Spanisch](player-guide.es.md).

> Neue Übersetzung: Korrekturen von deutschen Muttersprachlern sind willkommen. Im Zweifel gilt die [englische Fassung](player-guide.md).

## Steuerung

Jede Taste und jeder Button lässt sich im Launcher (Einstellungen › Steuerung: Klicke eine Taste auf dem abgebildeten DS oder 3DS an und drücke dann die gewünschte Tastatur- oder Controller-Taste) oder im Pausenmenü des Spiels (Seite Steuerung, die dasselbe interaktive DS- / 3DS-Konsolendiagramm direkt im Spiel zeigt) ändern. Beide lesen und schreiben dieselbe Datei (`ie2firestorm.ini`, `ie2blizzard.ini`, `ie1.ini` usw.); der Launcher schreibt in die Dateien aller Versionen des Spiels. Esc bricht das Warten ab; eine bereits belegte Taste wandert zur neuen Aktion (die bisherige erhält die ersetzte Taste). Die Auswahl **Tastensymbole** (Auto, Xbox, PlayStation, Nintendo, Tastatur) steuert auch die Symbole im Pausenmenü; Auto wechselt live auf das zuletzt benutzte Eingabegerät.

### Tastatur

Die Tasten sind nach ihrer **Position** auf der Tastatur belegt: Die Tabelle nennt die Tasten auf einer deutschen QWERTZ-Tastatur sowie die entsprechende Position auf QWERTY und AZERTY. Launcher und Pausenmenü zeigen die Namen deiner eigenen Tastatur an.

| DS | Taste (QWERTZ) | Gleiche Position auf QWERTY |
|---|---|---|
| Steuerkreuz | W A S D oder Pfeiltasten | W A S D |
| A | V | V |
| B | C | C |
| X | X | X |
| Y | Y | Z |
| L | Q | Q |
| R | E | E |
| Start | Eingabe | Enter |
| Select | Umschalt (links oder rechts) oder Rücktaste | Gleich |

Die **linke Maustaste** berührt den unteren Bildschirm (Touchpen).

| Kurzbefehl | Taste |
|---|---|
| Pausenmenü (Einstellungen, Schnellspeicherungen, Erfolge) | Esc |
| Pause ohne Menü (zweimal schnell drücken: Bild einfrieren) | P |
| Vorspulen (halten / umschalten) | Tab / F2 |
| Auto-A zum schnellen Weiterklicken von Dialogen (halten / umschalten) | F / F3 |
| Zurückspulen (halten) | R |
| Schnellspeicherung: speichern / laden | F5 / F9 |
| Schnellspeicherung: vorheriger / nächster Platz (1 bis 5) | F6 / F7 |
| Bildschirmfoto | F12 |
| Vollbild | F11 |
| Bildschirme tauschen | F4 |

### Controller

Die Tasten folgen ihrer **Position**, wie bei einem Nintendo-Controller: DS A = rechte Taste, B = untere, X = obere, Y = linke. L und R sind die Schultertasten, Start und Select sind Start und Back, Steuerkreuz und linker Stick steuern die Bewegung. Der **rechte Stick** bewegt einen Touchpen-Zeiger über den unteren Bildschirm (linken Stick drücken zum Halten und Ziehen, rechten Stick drücken für ein kurzes Tippen; Stick, **Zeigergeschwindigkeit** und Beschleunigung lassen sich unter Einstellungen › Steuerung ändern). Der **rechte Trigger** spult vor (gehalten), der **linke Trigger** spult zurück (gehalten) und die Guide-Taste (Home) öffnet das Pausenmenü.

<!-- Hidden for now (`trialsOffered` in src/data/source.ts).
**Mit den Tasten spielen** (Einstellungen › Steuerung oder Pausenmenü; standardmäßig an): Die Tasten tun, was der Stift tut, auch in Spielen (laufen, passen, schießen). Aus: Wie auf der Konsole wird ein Spiel mit dem Stift oder der Maus gespielt.
-->

## Regionen

Das Spielemenü oben zeigt einen Eintrag pro Spiel: *Inazuma Eleven*, *Inazuma Eleven 2* mit Feuersturm und Eissturm (Firestorm und Blizzard) nebeneinander und *Inazuma Eleven 3* für Nintendo 3DS. Jeder Eintrag nennt Region und Sprache deines Moduls (`FR`, `EU · English`, `IT`, `ES`, `JP`…), direkt aus der Datei erkannt. „Modul hinzufügen“ unten im Menü (ein Klick auf eine Version ohne Modul tut dasselbe) listet die unterstützten Module auf (insgesamt 19 Handelsmodule), erkennt die gewählte Datei und ordnet sie richtig ein: Ein europäisches Firestorm, das über die Blizzard-Hälfte gewählt wird, wird als Firestorm hinzugefügt und der Launcher meldet das. Hast du ein Spiel in mehreren Regionen, wechseln kleine Abzeichen (`FR`, `EU·EN`, `IT`, `ES`, `JP` sowie `EU·EN/FR/DE` und `EU·EN/ES/IT` bei IE3) neben dem Namen im Menü und auf der Startseite zwischen ihnen. Anschließend wird das Spiel auf der Startseite mit Fortschritt und Abbrechen-Schaltfläche vorbereitet, genau wie beim ersten Modul; Abbrechen stoppt sofort und fügt nichts hinzu. Einstellungen › Anzeige und Steuerung gelten immer für die aktuell gewählte Version.

Jede Region eines Spiels ist eine eigene Version: Das französische *Tempête de Feu* (`BEEF`), das europäische englische *Firestorm* (`BEEP`), das italienische *Tempesta di Fuoco* (`BEEI`) und das spanische *Tormenta de Fuego* (`BEES`) bestehen nebeneinander, jeweils mit eigenen Einstellungen, Spielständen, Mods und Bildschirmfotos. Jedes Modul zeigt stets seinen Originaltitel in Großschrift mit dem übersetzten Editionsnamen darunter in Kleinschrift, sofern er abweicht (und `Strg K` durchsucht beide Namen), neben einem `Region · Sprache`-Abzeichen (`FR`, `EU`, `IT`, `ES`, `JP`) in Titelleiste, Startseite, Spielständen, Galerie, Mods und Musik. Europäische Module desselben DS-Spiels können Spielstände untereinander lesen (der Reiter Spielstände zeigt ihre Region); das japanische *Inazuma Eleven* (`YEEJ`, 2008 — als **Vorschau**) besitzt eine eigene Spielstandgruppe mit 3 Plätzen. Spielstand-Editor und Spieleditor funktionieren auf geprüften europäischen DS-Modulen: französisches *Inazuma Eleven 2* (`BEEF`, `BEBF`) sowie alle 8 europäischen *Inazuma-Eleven-2*-Module (`BEEF`, `BEBF`, `BEEP`, `BEBP`, `BEEI`, `BEBI`, `BEES`, `BEBS`) und alle 4 europäischen *Inazuma-Eleven*-Module (`YEEF`, `YEEP`, `YEEI`, `YEES`); das japanische `YEEJ` und ungeprüfte Regionen öffnen schreibgeschützt.

## Inazuma Eleven 3 (Nintendo 3DS, Europa)

Der Launcher bereitet alle **6 europäischen Nintendo-3DS-Editionen** unter einem einzigen Eintrag **Inazuma Eleven 3** vor und startet sie: *Inazuma Eleven 3: Team Oger greift an!* (`AXGP` EN/FR/DE, `AXGZ` EN/ES/IT), *Inazuma Eleven 3: Explosion* (`AXBP` EN/FR/DE, `AXBZ` EN/ES/IT) und *Inazuma Eleven 3: Kettenblitz* (`AXSP` EN/FR/DE, `AXSZ` EN/ES/IT).

- **Modul-Dump, Symbole, Illustrationen und Soundtrack**: Verwende einen entschlüsselten `.3ds`- oder `.cci`-Dump deines eigenen europäischen Moduls. Der Launcher prüft den Header, ohne die gesamte Datei in den Arbeitsspeicher zu laden, merkt sich den Pfad ohne Duplizierung der 1,6-GB-Datei und extrahiert das **native 48 × 48-Modulsymbol**, **26 Illustrationen** für die Startseite sowie den gestreamten **Soundtrack** (Titelthema, lokalisiertes Intro in der Launcher-Sprache und Abspann) lokal direkt aus deinem Dump.
- **Vorbereitung und Spielen**: Sobald das 3DS-Spiel-Kit installiert ist, baut der Launcher jede Edition sauber aus deinem Dump auf der Startseite (mit Abbrechen-Schaltfläche) und startet sie mit automatischen Sicherungen (`saves/<Version>/`).
- **3DS-Einstellungen und Funktionen**: Einstellungen › Anzeige bietet 3DS-spezifische **3D-Auflösung** (`Auto`, Original-3DS 400 × 240 bis 3200 × 1920 `×8`), **Limit für Bilder pro Sekunde** (`Original-3DS` / `Unbegrenzt` / `Höchstens 30`), **Breitbild** (`Auto`, `16:9`, `16:10`, `21:9`, `Aus`), **Bildschirmanordnung**, **Bild-in-Bild**, **Renderer** (`Auto`, Vulkan, Direct3D 11 unter Windows, OpenGL und natives Metal unter macOS — Auto wählt Vulkan oder Metal; Direct3D 12 wird auf dem 3DS nicht genutzt) sowie einen integrierten **3D-Benchmark** im Pausenmenü; Einstellungen › Spiel wählt die **Konsolensprache** (`Auto` folgt der Launcher-Sprache); Einstellungen › Steuerung (und das interaktive 3DS-Diagramm im Pausenmenü des Spiels) ergänzt `ZL`, `ZR`, das Schiebepad und **Vorspulen** (`Tab` / `F2`, rechter Trigger); asynchrone `F12`-Bildschirmfotos landen direkt in der Galerie; und der Reiter Mods installiert und ordnet HD-Texturpakete (`hd/textures/` oder `textures/`) für alle 6 Editionen. Die Seite Erfolge zeigt die 32 Erfolge des Spiels (Kapitel, Story-Spiele, Teamstufe, Kader, erste Male).

## Spielstände und Schnellspeicherungen

- **Der Spielstand im Spiel** ist der reguläre Spielstand wie auf dem DS. Er liegt in deinem Datenordner (`saves/`) und übersteht Updates. Vor jeder Sitzung erstellt der Launcher automatisch eine **Sicherung** in `backups/`.
- **Ein neues Spiel starten**, ohne Spielstände zu verlieren: „Neues Spiel“ auf der Startseite oder unter Spielstände beginnt in einer neuen Datei von vorn; deine vorhandenen Spielstände bleiben erhalten.
- **Schnellspeicherungen** (F5 / F9 oder Pausenmenü) frieren jeden beliebigen Spielmoment ein. Sie funktionieren nur mit der Spielversion, die sie angelegt hat: Nach einem Update meldet das Spiel, ein Platz stamme „aus einem anderen Build“, und du spielst von deinem regulären Spielstand weiter. Nutze Schnellspeicherungen als Komfort, nicht als einzigen Spielstand.
- **Im Reiter Spielstände**: „Spielstand-Ordner“ öffnet den Ordner; beim Importieren einer `.sav`-Datei (oder DeSmuME-`.dsv`) prüft der Launcher die Übereinstimmung mit dem aktiven Spiel, lehnt leere, beschädigte oder spiel-fremde Dateien ab und normalisiert 512-KiB- / `.dsv`-Dumps auf 64 KiB; „Gelöschte Spielstände“ listet gelöschte Dateien (`saves/deleted/`) auf und stellt sie mit Namen und Erfolgen wieder her, niemals über einen anderen Spielstand hinweg; „Schnellspeicherungen“ gruppiert die Plätze nach Mod-Kombination (jede Mod-Auswahl, die Spieldateien ändert, besitzt eigene Plätze) samt Vorschau, Datum und Ort und löscht sie nach Bestätigung endgültig.
- **Spielstand bearbeiten** (*Inazuma Eleven 2* FR und alle 8 europäischen *Inazuma-Eleven-2*-Module — FR / EU / IT / ES — sowie alle 4 europäischen *Inazuma-Eleven*-Module — FR / EU / IT / ES; das japanische `YEEJ` bleibt schreibgeschützt): Über das Regler-Symbol eines Spielstands änderst du Elanpunkte, Freundschaftspunkte, Item-Anzahlen (0 bis 99; Story-Items und Schlüssel sind sichtbar, aber gesperrt), das Level jedes Spielers (1 bis 99, setzt die Erfahrung auf den Levelbeginn und berechnet das Teamlevel neu), die **6 erlernten Spezialtechniken** jedes Spielers (2 × 3-Raster mit durchsuchbarer, nach Typ filterbarer Auswahl, Leeren einzelner Plätze und Zurücksetzen pro Spieler) sowie — bei *Inazuma Eleven* — die **System**-Einstellungen im Spiel (Tonausgabe: Lautsprecher / Kopfhörer; B-Taste: Rennen / Gehen). Schließe das Spiel zuvor. Vor jeder Änderung entsteht eine Sicherung in `backups/`, die sich über „Vorherige Version wiederherstellen“ zurückholen lässt. Bearbeitete Spielstände werden dauerhaft als **Bearbeitet** und importierte dauerhaft als **Importiert** markiert (auch nach Wiederherstellung einer Sicherung). Namen, Level und Spezialtechniken erfordern das vorbereitete Spiel. Ungeprüfte Regionen öffnen schreibgeschützt mit Hinweis.
- **Zurückspulen** (R halten oder linker Trigger am Controller) geht bis zu 30 Sekunden zurück (Pausenmenü › Spiel).

## Erfolge

Der Launcher verfolgt **Erfolge** je Spielstand (Reiter Erfolge), und das Spiel zeigt beim Freischalten Einblendungen (**Erfolgsbenachrichtigungen**, im Pausenmenü standardmäßig aktiv).

Wenn du das Spiel über **RecompLauncher** startest, synchronisiert **Recomp Achievements** Freischaltungen und Live-Status direkt mit RecompLauncher (ohne doppelte Pop-ups):
- **Normal / Hardcore (Gewertet)**: Erfolge, die im regulären Spiel live freigeschaltet werden, zählen gewertet.
- **Casual**: Bereits auf einem geladenen Spielstand vorhandene Erfolge werden als Casual synchronisiert, und das Nutzen von **Schnellspeicherung** oder **Zurückspulen** schaltet die Sitzung auf Casual um, damit gewertete Durchläufe fair bleiben.

## Galerie

Der Reiter Galerie zeigt deine Bildschirmfotos (F12 im Spiel). Bei mehreren Versionen kannst du nach Version filtern. Ein Doppelklick (oder Eingabe, A) vergrößert ein Bild; Pfeile, ← → oder LB / RB wechseln zum vorherigen oder nächsten. „Kopieren“ (Leertaste, X) kopiert das Bild in die Zwischenablage; „Löschen“ legt es beiseite und „Gelöscht“ holt es zurück.

## Wiki

Der Tab Wiki wird aus deinem eigenen Modul gelesen. **Orte** zeigt die Karte des Spiels für jeden Ort mit Ausgängen, Truhen und den Spielern, die dort warten; klicke auf eine Markierung, um ihr zu folgen (eine Zahl: mehrere Spieler an derselben Stelle), und auf Zurück, um zurückzukehren. **Spieler** sagt, wo jeder Spieler zum Anwerben wartet (und, wenn bekannt, mit welchem Level er kommt und was er kostet); **Items** die Truhen und Läden mit dem jeweiligen Item; **Läden**, was jeder verkauft.

## Bild

Im Launcher (Einstellungen › Anzeige, wirksam ab dem nächsten Start) oder im Pausenmenü (Esc im Spiel, Seite Anzeige, sofort wirksam): Beide zeigen dieselben Einstellungen, jeweils mit einem kurzen Erklärsatz.

- **3D-Auflösung**: nach der Bildgröße pro Bildschirm benannt: **Original-DS** (256 × 192, ×1), dann 512 × 384 (×2, Standard), 768 × 576 (×3), 1024 × 768 (×4), 1536 × 1152 (×6) und 2048 × 1536 (×8), plus **Auto**, das während des Spielens automatisch die höchste flüssige Stufe für deinen Prozessor wählt (bis ×8). Höher bedeutet schärfer; hochauflösendes 3D (×2 und höher) nutzt paralleles Mehrkern-Rendering (über 1024 × 768 profitiert es weiterhin von mehreren CPU-Kernen). **Wird das Spiel langsam, senke sie zuerst oder probiere Auto.**
- **Limit für Bilder pro Sekunde**: **Original-DS** (Standard), **Unbegrenzt** (Zwischenbilder: Das 3D folgt deinem Bildschirm (60, 120, 144 Hz), statt sich 30-mal pro Sekunde zu bewegen, mit leichter Verzögerung; so viele Bilder, wie dein PC schafft, ohne VSync; er arbeitet dann mehr) oder **Höchstens 30** (Das Fenster zeigt jedes zweite Bild, während Spiellogik, Ton und Steuerung voll weiterlaufen — praktisch für Frame-Generation-Tools (wie Lossless Scaling), um 30 auf 60 fps zu verdoppeln).
- **Texturfilterung**: glättet die Pixel der 3D-Texturen, was der DS nicht tat. Nur oberhalb von Original-DS. Im Pausenmenü ist es eine gemeinsame Auswahl mit der Kantenglättung: **3D-Glättung**.
- **Kamerazoom** (im Pausenmenü des Spiels): rückt die Kamera in den Städten weiter weg, von 100 (die Ansicht des Spiels, Standard) bis 60. Spiele ändern sich nicht.
- **Breitbild**: **Auto** (Standard), **16:9**, **16:10**, **21:9** oder **Aus**. Auto wählt passend zum Monitor: **21:9** auf Ultrawide-Bildschirmen, **16:9** auf 16:9-Bildschirmen, **16:10** auf 16:10- oder 3:2-Bildschirmen (etwa Steam Deck oder Legion Go) und **Aus** bei 4:3. Wenn aktiv, wird das Fenster breit: ein Bildschirm groß, der andere klein darüber (**Bild-in-Bild**) und 3D auf die Breite erweitert (experimentell, siehe Grenzen unten). Ziehe das kleine Bild mit der rechten Maustaste, ändere seine Größe mit dem Mausrad und setze es per Rechts-Doppelklick auf Standardposition und -größe zurück. Die Maus bedient den gesamten erweiterten unteren Bildschirm.
- **Zweites Fenster** (sowohl für DS als auch für *Inazuma Eleven 3* auf 3DS): öffnet den oberen Bildschirm in einem eigenen größenveränderbaren Fenster für einen zweiten Monitor, während das Hauptfenster den unteren Bildschirm, auf dem gespielt wird, groß behält (auch im Breitbild ohne eingeblendetes kleines Bild). `F4` tauscht beide Fenster, `F11` schaltet Vollbild im aktiven Fenster um, und Maus sowie Controller-Touchpen folgen dem unteren Bildschirm in sein Fenster. Das Schließen des zweiten Fensters kehrt sauber zu einem Fenster zurück.
- **Bildschirmanordnung** (wenn Breitbild und Zweites Fenster aus sind): Hybrid (unterer Bildschirm groß neben beiden kleinen), Gestapelt wie auf dem DS, Nebeneinander oder Einzelbildschirm. `F4` tauscht beide Bildschirme.
- **Schrift des Spiels** (DS-Spiele, im Pausenmenü des Spiels): die Schrift ist die des DS oder eine scharfe.
- **Renderer**: Auto ist die richtige Wahl (wählt Direct3D 12 für DS unter Windows, Vulkan oder natives Metal auf macOS Apple Silicon, wenn verfügbar; auf dem 3DS kommen Vulkan, Direct3D 11, OpenGL oder Metal zum Einsatz, kein Direct3D 12). Direct3D 12 (DS), Vulkan und Metal aktivieren zusätzlich die **Kantenglättung** (SMAA, ein oder aus).

**HD-Text** („HD text (choose a font)“ im Reiter Mods) wird mit *Inazuma Eleven 2* mitgeliefert. Standardmäßig ersetzt die Mod nichts: Sie bleibt auf „The game's letters (unchanged)“, also dem Originaltext des DS. Für scharfen Text wähle in den Mod-Optionen (Pausenmenü › Einstellungen › Mods) Atkinson Hyperlegible oder Rubik: Der Spieltext wird dann bei 3D-Auflösung über ×1 in Fensterauflösung an derselben Stelle neu gezeichnet. Zeichen außerhalb der Schriftart (Kana, Kanji) bleiben wie im Original.

### Grenzen

- **3D wird vom Prozessor gezeichnet**, nicht von der Grafikkarte — unabhängig von der API. Der Aufwand wächst quadratisch mit der Auflösung: ×4 zeichnet 16-mal so viele Pixel wie ×1, ×8 64-mal so viele. Mit dem Mehrkern-3D-Rendering teilen hohe Auflösungen (ab ×2) die Arbeit auf mehrere Kerne auf; ×8 erfordert dennoch eine schnelle CPU.
- **Auf der Grafikkarte**: Die Kantenglättung (SMAA) läuft dort sehr sparsam, mit Vulkan, Direct3D 12 (DS unter Windows) oder nativem Metal unter macOS (Auto wählt eines davon, wenn verfügbar; unter Direct3D 11 oder OpenGL bleibt sie aus). Sie glättet nur 3D; HUD und Text bleiben unverändert. Pixel-Art-Texturen (Gesichter, Trikots) verändert sie kaum.
- **Erst ab ×2**: Texturfilterung und HD-Text bewirken bei ×1 (Original-DS) nichts.
- **Breitbild-3D ist experimentell.** Nur 3D wird breiter; 2D (Menüs, Dialogboxen, HUD, die Karte oben) bleibt zentriert in 4:3. Die erweiterte 3D-Sichtbarkeit (`BOX_TEST`) mehr Objekte in die Seitenbereiche und verhindert Schlieren bei 2D-Dialogboxen, dennoch können Figuren oder Objekte, die der Spielcode selbst außerhalb von 4:3 ausblendet, am Rand plötzlich erscheinen oder Kulissen früher enden (z. B. schwarze Ecken in Straßen bei 21:9). Bildschirme ohne 3D bleiben 4:3. Das breitere Bild benötigt außerdem mehr CPU-Leistung (etwa ein Fünftel mehr bei 16:10, ein Drittel bei 16:9, drei Viertel bei 21:9).

## Hintergrund der Startseite

Die Bilder und die Musik im Launcher stammen aus deinem eigenen Modul (DS oder 3DS): Das Spielemenü zeigt das DS-Symbol jeder Version und das native 48 × 48-Modulsymbol jedes 3DS-Dumps, während die Startseite eine aus deinem Modul extrahierte Illustration anzeigt (und das Musikmenü den zugehörigen Soundtrack abspielt). Für ein eigenes Hintergrundbild auf der Startseite kopiere es in den Ordner `backgrounds` im Datenordner des Launchers (Einstellungen › Spielstände und Dateien › Spielerdaten; unter Windows `%APPDATA%\IE Recomp\backgrounds`) mit dem Namen der Version: `ie2firestorm` für Feuersturm/Firestorm, `ie2blizzard` für Eissturm/Blizzard (weitere Regionen: `ie2firestorm-en`, `ie2blizzard-en`, `ie2firestorm-it`, `ie2blizzard-it`, `ie2firestorm-es`, `ie2blizzard-es`, `ie1`, `ie1en`, `ie1it`, `ie1es`, `ie1jp` sowie für IE3 `ie3ogre`, `ie3ogre-esit`, `ie3bomb`, `ie3bomb-esit`, `ie3spark`, `ie3spark-esit`) als `.png`, `.jpg` oder `.webp` (z. B. `%APPDATA%\IE Recomp\backgrounds\ie2blizzard.webp`). Es erscheint beim nächsten Start oder Versionswechsel. Lösche die Datei, um das Originalbild zurückzuerhalten. Das Bild verlässt deinen PC nie.

## Discord

Ist die Discord-App auf demselben PC geöffnet, kann dein Profil anzeigen, dass du spielst: Kapitel, Teamlevel, aktueller Ort (Region wie Tokio und Schauplatz) sowie ob du erkundest, ein Spiel bestreitest (mit Spielstand) oder eine Zwischensequenz siehst. Außer dem, was Discord selbst anzeigt, geht nichts ins Internet. Die Funktion ist immer aktiv; ohne geöffnete Discord-App wird nichts angezeigt.

## Mods

Der Reiter Mods installiert Mods (Feld „Mod hier ablegen“ oder Ordner bzw. `.zip` auf das Fenster ziehen), aktiviert/deaktiviert sie und legt ihre Reihenfolge fest; eine neu installierte Mod startet deaktiviert. Optionen einer Mod liegen, falls vorhanden, im Pausenmenü des Spiels (Einstellungen › Mods). Mitgelieferte Mods (wie HD-Text) sind als „Im Spiel enthalten“ markiert: Sie lassen sich deaktivieren, aber nicht deinstallieren, und der Launcher stellt ihren Ordner bei Bedarf wieder her. Wer selbst eine Mod erstellen möchte, findet unter [your first mod in 5 minutes](https://github.com/NassCT/ie-recomp-engine/blob/main/docs/modding/MODS.md#your-first-mod-in-5-minutes) (Englisch) eine kurze Schritt-für-Schritt-Anleitung.

Aktivierte Mods sind in ihrer Ladereihenfolge nummeriert: Ersetzen zwei Mods dieselbe Datei, gewinnt die spätere. Beide zeigen dann „Konflikt“, und die Detailseite listet die betroffenen Dateien sowie die aktive Version auf; „Früher“ und „Später“ ändern die Reihenfolge. „Deinstalliert“ holt eine entfernte Mod (oder eine durch ein Update ersetzte ältere Version) deaktiviert zurück.

Auch eine Übersetzung des Spieltexts ist eine Mod: Nach der Installation wählst du sie unter Einstellungen › Spiel › „Spieltext“ (immer eine gleichzeitig).

## Editor

Der Reiter Editor ändert Spieler (Namen, Spitzname in der Spielersuche, Position, Element, FP, TP, Werte, Spezialtechniken), Spezialtechniken (TP, Stärke, Element), Teams (Name, Kapitän, Formation, Trikots, Schuhe und Handschuhe, Kader und Rückennummern), den Gegner jedes Story-Spiels, Items (Preis, wiederhergestellte Werte) sowie das Sortiment jedes Ladens aus deinem eigenen Modul; bereite das Spiel zuerst vor. „Speichern“ legt deine Änderungen als Mod „Editor“ ab und aktiviert sie: Deaktiviere sie unter Mods, um wieder unverändert zu spielen. Die Mod enthält nur deine Änderungen und lässt sich daher teilen. Änderungen wirken ab dem nächsten Spielstart (bestehende Spielstände behalten bereits erlernte Spezialtechniken: Änderungen an erlernbaren Techniken gelten für neue Spielstände, neue Spieler und künftige Stufenaufstiege; zum direkten Ändern in einem vorhandenen Spielstand nutze den Spielstand-Editor). Der Editor unterstützt die französischen *Inazuma-Eleven-2*-Module (`BEEF`, `BEBF`) sowie alle 8 europäischen *Inazuma-Eleven-2*-Module (FR / EU / IT / ES) und alle 4 europäischen *Inazuma-Eleven*-Module (FR / EU / IT / ES); das japanische `YEEJ` und weitere ungeprüfte Regionen bleiben schreibgeschützt. Für *Inazuma Eleven 3* (3DS) ändert der Editor die Spieler: Name und Kurzname in einer Sprache des Moduls (neben der Suche gewählt) sowie Wachstum, Position, Element und „Mädchen“ in allen seinen Sprachen. Seine Mod „Editor“ enthält die Tabellen des Spiels, aus deinem Modul erstellt: Behalte sie für dich und teile sie nicht. Werte und Spezialtechniken bleiben vorerst schreibgeschützt.

## Launcher-Einstellungen

Unter Einstellungen › Allgemein legst du fest, was der Launcher beim Spielstart tut: offen bleiben, minimieren (kommt nach dem Spiel zurück) oder schließen. Dort lässt sich auch die automatische Update-Suche abschalten (dann prüft der Launcher nur noch auf Klick unter Neuigkeiten oder Einstellungen › Über). Einstellungen › Erweitert: „Spiel erneut vorbereiten“ baut das Spiel aus deiner Modulkopie wie beim ersten Mal neu, falls etwas klemmt: Spielstände, Mods und Einstellungen bleiben erhalten. Einstellungen › Über listet alle verwendeten Projekte und Lizenzen auf.

## Designs und Wetter

Beides ist anfangs aus. **Einstellungen › Allgemein › Design** ändert das Aussehen des Launchers und des Pausemenüs in den drei Spielen: Inazuma (Standard), Arcade, Victory Dark oder Victory Light. **Einstellungen › Anzeige › Spielmenüs** zeigt auch das Menü des Spiels in diesem Design („Modern“). **Einstellungen › Spiel** wählt Uhrzeit und Wetter im Freien: Abend, Schnee, Regen, Laub… Ein Ort mit eigenem Wetter, etwa der Schneesturm in Hokkaido, behält es. Das Pausemenü hat dieselben Einstellungen.

## Unter Linux

> Getestet unter Fedora (KDE).

Der Launcher läuft auf 64-Bit-PCs (x86-64). Er wird unter Ubuntu 22.04 gebaut und läuft daher auch auf älteren Systemen sowie auf dem Steam Deck (SteamOS).

1. **Download**: Hole dir auf der [Releases-Seite](https://github.com/NassCT/ie-recomp/releases/latest) `IE-Recomp-X.Y.Z-Linux-x64.AppImage` (eine Datei) oder `IE-Recomp-X.Y.Z-Linux-x64.tar.xz` (als Ordner). Beide enthalten das Spiel-Kit.
2. **Start**: Mache das AppImage ausführbar (Dateimanager: Eigenschaften › Berechtigungen › „Datei als Programm ausführen“ oder im Terminal `chmod +x IE-Recomp-*.AppImage`) und starte es. Beim tar.xz: beliebig entpacken und `AppRun` starten.
3. **C++-Compiler**: Nichts zu tun. Das Spiel wird auf deinem Rechner mit dem Compiler des Systems gebaut (`c++`, Teil von g++), wenn einer da ist, der funktioniert; sonst lädt der Launcher selbst einen herunter (57 MB, einmalig, entpackt etwa 460 MB) und legt ihn in seinen eigenen Ordner. Im System wird nichts installiert.
4. **Updates**: Erscheint eine neue Version, bietet der Launcher sie an, und das AppImage ersetzt sich mit einem Klick selbst, am selben Ort und unter demselben Namen: Eine Verknüpfung in Steam bleibt gültig. Startet die neue Version nicht, kommt die alte von selbst zurück; Spielstände und Einstellungen bleiben unberührt. Fällt im falschen Moment der Strom aus und nichts öffnet sich mehr, liegt die alte Version noch daneben: Lösche das AppImage und entferne `.before-update` am Ende des Namens der anderen Datei. Das tar.xz ersetzt du von Hand: Lade das neue herunter. Eine leere Datei namens `portable` neben dem AppImage schaltet seine Updates ab.

Öffnet das AppImage nicht mit dem Hinweis „No suitable fusermount binary found“, installiere FUSE 3 (Paket `fuse3` deiner Distribution) oder nutze das tar.xz, das kein FUSE benötigt.

**Auf dem Steam Deck**, ohne Terminal: Lade im Desktop-Modus das AppImage mit dem Browser herunter, erlaube das Ausführen (Schritt 2), klicke es mit rechts an und wähle „Zu Steam hinzufügen“ (oder in Steam: Spiele › Steam-fremdes Spiel hinzufügen). Starte es dort einmal, um dein Modul anzugeben; danach öffnet es sich aus dem Spielmodus, und alles geht mit dem Controller. **Ansicht + Menü** zusammen öffnen das Pausenmenü eines Spiels, da Steam seine eigene Taste behält. Noch nicht auf einem echten Steam Deck ausprobiert: Sag uns, wenn ein Schritt anders ist.

Spielstände, Einstellungen, Mods, Protokolle, Modulkopie und vorbereitetes Spiel liegen unter `~/.local/share/ie-recomp`, Bildschirmfotos im Ordner `IE Recomp` deines Bilderordners (`~/Pictures/IE Recomp`). Die Discord-Anzeige funktioniert auch mit den Flatpak- und Snap-Versionen von Discord.

## Auf dem Mac

> Getestet auf einem MacBook Air M1 (Apple Silicon). Intel-Macs wurden noch nicht getestet, sollten aber funktionieren.

Der Launcher läuft auf Apple Silicon (M1 und neuer) sowie Intel-Macs ab macOS 11 (Big Sur).

1. **Installation**: Öffne `IE-Recomp-Launcher-X.Y.Z-macOS-universal.dmg` (Releases-Seite) und ziehe **Inazuma Eleven Recomp** in den Ordner **Programme**.
2. **Erster Start**: Die App ist nicht von Apple signiert, daher blockiert macOS sie beim ersten Mal („Apple konnte nicht überprüfen…“). Klicke **Fertig**, öffne **Systemeinstellungen › Datenschutz & Sicherheit**, scrolle zum Hinweis für Inazuma Eleven Recomp, klicke **Dennoch öffnen** und bestätige mit deinem Passwort. Bis macOS 14 funktioniert auch Rechtsklick › **Öffnen**. Danach startet sie normal.
3. **Apples Compiler**: Das Spiel wird auf deinem Mac mit Apples kostenlosen „Command Line Tools“ (~1 GB) gebaut. Fehlen sie, öffnet macOS ein Installationsfenster: Klicke **Installieren**, warte bis zum Ende und klicke im Launcher „Erneut versuchen“. Du kannst sie auch vorab im Terminal mit `xcode-select --install` installieren.
4. **Updates**: Das Spiel aktualisiert sich wie überall sonst. Für den Launcher lädt „Aktualisieren“ das neue Disk-Image herunter und öffnet es: Ziehe die App in Programme und ersetze die alte.

Meldet macOS, die App sei „beschädigt“, handelt es sich um dieselbe Sperre: Führe im Terminal `xattr -dr com.apple.quarantine "/Applications/Inazuma Eleven Recomp.app"` aus und öffne sie erneut.

Spielstände und Einstellungen liegen unter `~/Library/Application Support/IE Recomp`, Bildschirmfotos unter `Pictures/IE Recomp`. Der native **Metal**-Renderer schaltet die Kantenglättung (SMAA) auf Apple-Silicon-Macs automatisch über den Renderer `Auto` frei. Auf dem Mac gilt eine Schnellspeicherung nur, solange das Spiel läuft: Speichere vor dem Beenden im Spiel.

## Fehlerbehebung

| Problem | Lösung |
|---|---|
| Windows meldet „Der Computer wurde durch Windows geschützt“ | Das Installationsprogramm ist nicht signiert. Klicke „Weitere Informationen“ und „Trotzdem ausführen“. |
| Das Modul wird abgelehnt | IE Recomp akzeptiert die im [README](lang/README.de.md#so-spielst-du) genannten Module: DS-`.nds`-Dumps (*Inazuma Eleven* FR / EU / IT sowie ES und japanisches `YEEJ` als Vorschau; *Inazuma Eleven 2* FR / EU sowie IT und ES) und entschlüsseltes europäisches *Inazuma Eleven 3* (`.3ds` / `.cci`, alle 6 Editionen). Der Launcher nennt Spiel und Region. Veränderte, verschlüsselte oder beschädigte Dateien werden abgelehnt. |
| „Wartet auf sein Spiel-Kit“ | Das Modul wurde erkannt und gespeichert, aber das Spiel-Kit baut diese Region noch nicht. Deine anderen Versionen bleiben spielbar; der Launcher baut diese automatisch nach einem Update. |
| Die Vorbereitung schlägt fehl | Klicke „Erneut versuchen“. „Protokoll“ öffnet `logs/`: Sende `preparation.log` mit deinem Fehlerbericht. |
| Das Spiel ist langsam | Senke die 3D-Auflösung (oder stelle sie im Pausenmenü › Anzeige auf Auto), stelle Limit für Bilder pro Sekunde auf Original-DS und schließe andere Programme. |
| Kein Ton | Prüfe die Lautstärke (Pausenmenü › Ton) und das Windows-/System-Ausgabegerät. |
| Eine Schnellspeicherung lädt nach einem Update nicht | Normal: Schnellspeicherungen gehören zu einer bestimmten Version. Lade deinen regulären Spielstand. |
| Linux: Das AppImage öffnet nicht | Ausführbar machen („Datei als Programm ausführen“ oder `chmod +x`). Bei „No suitable fusermount binary found“ `fuse3` installieren oder das tar.xz nutzen. |
| Linux: Der Compiler lässt sich nicht herunterladen | Der Launcher braucht dafür einmal das Internet. Oder installiere g++ selbst (Fedora: `sudo dnf install gcc-c++`; Debian, Ubuntu, Mint: `sudo apt install g++`; Arch: `sudo pacman -S gcc`) und klicke „Erneut versuchen“. |
| Das Spiel startet gar nicht | Im Launcher öffnet Einstellungen › Spielstände und Dateien › Protokolle den Protokollordner (eine Datei pro Sitzung). Sende die neueste mit deinem Bericht. Hilft das nicht, probiere Einstellungen › Erweitert › „Spiel erneut vorbereiten“. |

**Fehler melden**: „Fehler melden“ unten rechts im Launcher (oder Einstellungen › Erweitert) sendet Titel, Beschreibung, bis zu 3 Bildschirmfotos (ablegen, einfügen oder auswählen) und das neueste Spielprotokoll an das Fehlerforum auf Discord; Spiel, Versionen und System sind vorausgefüllt. Falls das Senden fehlschlägt, erzeugt „Bericht speichern“ eine `.zip`-Datei zum eigenen Hochladen auf Discord. Wenn auf Discord danach gefragt wird, schalte den **Diagnosemodus** ein (Einstellungen › Erweitert) und spiele bis der Fehler wieder auftritt: Das Spiel schreibt dann ausführliche Protokolle. Einstellungen › Erweitert › Spielprotokolle zeigt die letzten 10 Protokolle pro Spiel zum Kopieren, Speichern oder Anhängen. **Sende niemals dein Modul oder eine Kopie des Spiels.**

## Mitwirkende

- Die Neukompilierungs-Engine startete auf Basis von [ie3ogre-nds-recomp](https://github.com/matheus2x/ie3ogre-nds-recomp) von matheus2x (MIT-Lizenz).
- [SDL 3](https://libsdl.org) (zlib-Lizenz), [Dear ImGui](https://github.com/ocornut/imgui) (MIT), [ds-decomp](https://github.com/AetiasHax/ds-decomp) (`dsd`), AMD FidelityFX FSR 1, SMAA, die Schriftarten Kanit und Barlow Semi Condensed (SIL Open Font Licence), [Tauri](https://tauri.app) und React für den Launcher. Vollständige Lizenzen liegen im Ordner `licenses/` des Spiel-Kits; der Launcher zeigt alle mitgelieferten Bibliotheken mit Lizenz unter Einstellungen › Über.
- *Inazuma Eleven* ist eine Reihe von LEVEL-5. IE Recomp ist ein inoffizielles Fanprojekt ohne Verbindung zu LEVEL-5 oder Nintendo. Es liefert keine Spieldaten: Du brauchst dein eigenes Modul.
