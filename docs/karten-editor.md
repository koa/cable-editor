# Konzept: Schächte, Trassen und Kabel auf der Karte bearbeiten

Stand: 07.12.2026 – umgesetzt (`pages/map/`, `saveMapChanges`); Abweichungen vom Entwurf unter
„Umgesetzt“.

## Ziel

Was auf der Karte zu sehen ist, lässt sich dort auch bearbeiten: Schächte setzen, verschieben
und ändern, Trassen zwischen Schächten ziehen, ihren Verlauf zeichnen und ihre Eigenschaften
ändern, Kabel durch die Trassen einziehen. Heute führt jede dieser Aufgaben auf eine eigene
Seite mit eigener Karte (neuer Schacht, Eigenschaften des Schachts, neue Trasse, „Bearbeiten“
der Trasse, die Kabel-Seite mit ihrer Karte für den Kabelweg), der Verlauf einer Trasse kommt nur
aus einer GeoJSON- oder GPX-Datei, und von der Karte aus kommt man nur zum Lesen.

Die Karte (`PlanView::Map`) wird dafür der eine Karten-Editor. Die Seiten bleiben für das, was
nicht auf die Karte gehört: Panels und ihre Verbindungen, Etiketten (Schacht-Übersicht),
Arbeitsauftrag, Stammdaten.

## Grundsätze

- **Auswählen, dann bearbeiten:** ein Klick wählt ein Objekt; seine Eigenschaften erscheinen
  in einem Panel neben der Karte (Desktop) bzw. als Blatt von unten (Handy), dort wird auch
  gespeichert. Kein Bearbeitungsmodus für die ganze Karte, keine versteckten Doppelklicks.
- **Ein Werkzeug zur Zeit:** eine schmale Werkzeugleiste auf der Karte: *Auswählen* (Standard),
  *Schacht setzen*, *Trasse ziehen*, *Kabel einziehen*. Das aktive Werkzeug sagt in einer Zeile über der Karte,
  was der nächste Klick tut („Klicke auf den Schacht, bei dem die Trasse beginnt“). `Esc` bzw.
  „Abbrechen“ führt immer zurück zu *Auswählen*.
- **Änderungen werden gesammelt, „Speichern“ schreibt alle:** Verschieben, Zeichnen, neue
  Objekte, Löschen und das Formular ändern nur den Stand im UI (geänderte Objekte in der
  Warnfarbe wie heute beim Platzieren). Eine Leiste zeigt die Zahl der ungespeicherten
  Änderungen; aufgeklappt listet sie sie, jede mit „Rückgängig“ (das ist das Rückgängig der
  Karte), dazu „Alle verwerfen“ und „Speichern“. Erst „Speichern“ schreibt alles in einem
  Request, also in einer Transaktion: alles oder nichts, dann der Toast („4 Änderungen
  gespeichert“). Die Auswahl lässt sich mit ungespeicherten Änderungen frei wechseln; erst das
  Verlassen der Karte fragt `Unsaved`.
- **Rollen:** Leser sehen das Panel nur lesend und keine Werkzeugleiste; Planer bearbeiten;
  Löschen nur für Admins (wie heute).
- **Geometrie gilt für alle Planungen:** Schächte, Trassen und Kabel sind Stammdaten. Das Panel sagt
  es beim ersten Ändern in einer Planung ausser dem Ist-Zustand einmal („Gilt für alle
  Planungen“), damit niemand meint, er plane nur.

## Aufbau

Desktop (ab der Breite, ab der `.map-layout` heute nebeneinander zeigt):

```
┌ Breadcrumb: Planung › Karte ───────────────────────────────────────────────┐
├──────────────────────────────────────────────────┬─────────────────────────┤
│ [↖ Auswählen] [● Schacht setzen] [╱ Trasse ziehen]│ Schacht „Berg 925“     ✕│
│ Klicke auf die Karte, um den Schacht zu setzen.   │ Typ      [Spleissschacht]│
│                                                   │ Eigentümer [Gemeinde  ▾]│
│        ○──────────●══════════○                    │ Name     [Berg 925     ]│
│                   ▲ ausgewählt, ziehbar           │ Position 2'701'234.5 /  │
│                                                   │          1'259'876.1    │
│     ○─────────○                                   │ Lage     [ungenau     ▾]│
│                                                   │ Trassen  3 · Kabel 5    │
│ [Landeskarte|Luftbild]                 [+][-][⌖]  │ [Speichern] [Abbrechen] │
│                                                   │ Übersicht öffnen ›      │
│ Ohne Position (2) ▾                               │            [Löschen]    │
└──────────────────────────────────────────────────┴─────────────────────────┘
```

Handy: die Karte füllt den Bildschirm unter dem Breadcrumb (diese Seite scrollt nicht, ein
Finger bewegt die Karte; die Zwei-Finger-Regel gilt nur für Karten innerhalb scrollender
Seiten). Werkzeuge als Knöpfe am rechten Rand, die Hinweiszeile oben. Das Panel ist ein Blatt
von unten: eingeklappt nur Name, Typ und die Knöpfe, hochgezogen das ganze Formular.

```
┌ Planung › Karte ─────────┐
│ Klicke auf den Schacht,  │
│ bei dem die Trasse endet.│
│                       [↖]│
│     ○────●╌╌╌╌╌·      [●]│
│                       [╱]│
│                       [⌖]│
├──────────────────────────┤
│ ▔▔  Neue Trasse          │
│ Berg 925 → …             │
│ [Abbrechen]              │
└──────────────────────────┘
```

## Schächte

- **Auswählen:** Klick auf Marker oder Namen, grob: auf dem Handy genügt ein Treffer in der
  Nähe (Fangradius rund 30 px); wer es genau braucht, lädt eine Datei hoch. Das Panel zeigt die
  Felder von `CabinetProperties` (Name, Typ, Eigentümer, Position, Lagebestimmung, „Geändert“),
  dazu die Zahl der Trassen, die hier endenden Kabel (antippen wählt das Kabel) und „Panels und
  Kabel“ (die Übersicht: Panels, Kabel, Etiketten). Die Arbeit im Feld geschieht ebenfalls hier; die Übersicht bearbeitet keine
  Eigenschaften mehr.
- **Verschieben:** der ausgewählte Schacht ist ziehbar; die angeschlossenen Trassen ziehen
  ihre Enden gestrichelt mit (sie folgen ohnehin, die gespeicherte Linie hat nur die Punkte
  dazwischen). Die Position lässt sich weiterhin eintippen (LV95/WGS84) oder vom Gerät
  übernehmen; Lagebestimmung wird beim Verschieben nicht verändert, aber hervorgehoben, damit
  man sie bewusst setzt.
- **Neu (Werkzeug *Schacht setzen*):** Klick auf die Karte setzt einen neuen Marker, das Panel
  zeigt das leere Formular (Eigentümer: der Standard, Lagebestimmung `ungenau`), „Anlegen“
  speichert. Der Marker bleibt bis dahin ziehbar.
- **Ohne Position:** Schächte ohne Position stehen in einer aufklappbaren Liste unter der Karte
  („Ohne Position (2)“); Auswahl öffnet das Panel, ein Klick auf die Karte setzt die Position.
- **Löschen:** im Panel (Admins), mit `confirm_delete`; das Backend verweigert wie heute,
  solange Trassen oder Panels daran hängen, die Meldung erscheint als Toast.

## Trassen

- **Auswählen:** Klick auf die Linie (die breite unsichtbare Linie wie heute). Das Panel zeigt
  das Formular von `DuctView::Properties` (Schacht A/Z, Beschreibung, Eigentümer,
  Leitungskataster, Lagebestimmung, Breite), dazu Länge und die Kabel darin (antippen wählt das
  Kabel), jedes mit Bündeln, Fasern und den Schächten an seinen Enden: „k1.2 (4×12, Berghof –
  Berg-Stich)“, ebenso auf der Seite der Trasse. Die heutige Karte über der Karte (Card bei Klick) entfällt.
- **Verlauf bearbeiten:** die ausgewählte Trasse zeigt ihre Knickpunkte als Griffe:
  - Griff ziehen verschiebt den Punkt,
  - ein Zwischengriff in der Mitte jedes Abschnitts (halb durchsichtig) fügt beim Ziehen einen
    Punkt ein,
  - Klick auf einen Griff und „Punkt entfernen“ (Handy) bzw. Rechtsklick (Desktop) entfernt ihn,
  - „Gerade Linie“ entfernt alle Punkte, „Aus Datei …“ bleibt für GPS-Aufnahmen.
  Gespeichert wird mit `setDuctLine`; vorher prüft `checkDuctLine` wie heute (Ende weiter als
  10 m vom Schacht: Rückfrage). Die Enden kleben am Schacht und sind keine Griffe.
- **Neu (Werkzeug *Trasse ziehen*):**
  1. Klick auf den Schacht, bei dem sie beginnt (andere Klicks tun nichts, die Hinweiszeile sagt
     es),
  2. Klicks auf die Karte setzen Knickpunkte (die Linie folgt dem Zeiger gestrichelt),
  3. Klick auf den Schacht, bei dem sie endet, schliesst ab; das Panel zeigt die Felder der
     neuen Trasse mit diesen beiden Schächten. Sie ist eine Änderung wie jede andere.
  Endet sie dort, wo noch kein Schacht ist, macht „Letzten Punkt als neuen Schacht“ aus dem
  letzten Knickpunkt einen neuen Schacht (ebenfalls ungespeichert). Beim Zeichnen entfernt
  „Letzten Punkt entfernen“ den letzten Knickpunkt.
  Die Linie rastet nicht an bestehenden Trassen ein: hätte sie denselben Verlauf, gehören die
  Kabel in die bestehende Trasse statt in eine zweite.
- **Schächte ändern:** nur bei einer Trasse ohne Kabel (das Backend verweigert sonst,
  `DuctEndsFixed`); im Panel sind A und Z dann gesperrt mit dem Grund daneben.
- **Löschen:** im Panel (Admins), mit `confirm_delete`.

## Kabel

Ein Kabel ist auf der Karte sein Weg: eine Folge von Trassen von Schacht zu Schacht. Es hat
keine eigene Geometrie, darum wird es nicht gezeichnet, sondern eingezogen.

- **Auswählen:** ein Kabel liegt in Trassen, die meist mehrere Kabel führen; ein Klick auf die
  Karte trifft darum die Trasse, nicht das Kabel. Ein Kabel wählt man
  - im Panel einer Trasse (ihre Kabel) oder eines Schachts (die dort endenden Kabel),
  - über die Suche im Panel, wenn nichts ausgewählt ist („Kabel suchen“, nach Namen),
  - über einen Link von anderen Seiten (`CableLink` öffnet die Karte mit dem Kabel, siehe
    unten).
  Der Weg des ausgewählten Kabels ist hervorgehoben (breit in der Akzentfarbe über den Trassen,
  die anderen Trassen blasser), seine Enden mit A und Z beschriftet; die Karte zoomt auf ihn.
- **Panel:** Name, Anzahl Bündel, Fasern pro Bündel, Länge (Summe der Trassen) und der Weg als
  Tabelle wie heute auf der Kabel-Seite (Schacht, Länge des Abschnitts; Schächte als Links, die
  den Schacht auswählen). Dazu „Weg bearbeiten“ und (Admins) „Löschen“.
- **Weg bearbeiten:** die Karte zeigt, was ein Klick ändert, nach denselben Regeln wie heute auf
  der Kabel-Seite:
  - Trassen, die an ein Ende des Wegs anschliessen, sind Kandidaten (gestrichelt, mit „+“ in der
    Mitte): ein Klick hängt sie an dieses Ende an. Schliesst eine Trasse an beide Enden an (ein
    Ring), fragt ein kleines Menü, an welches;
  - der erste und der letzte Abschnitt tragen ein „−“: ein Klick nimmt ihn weg;
  - ein Kabel ohne Weg beginnt mit einer beliebigen Trasse.
  „Fertig“ (oder `Esc`) beendet das Bearbeiten; der geänderte Weg ist eine gesammelte Änderung
  wie jede andere.
- **Neu (Werkzeug *Kabel einziehen*):** das Panel zeigt ein neues Kabel (ein Bündel à 12 Fasern,
  Name leer) und die Karte ist gleich im Modus *Weg bearbeiten*: die erste angetippte Trasse
  beginnt den Weg. Ein Kabel ohne Weg oder ohne Namen lässt sich nicht speichern: die Leiste
  der Änderungen nennt es, „Speichern“ ist gesperrt, bis es behoben oder verworfen ist.
- **Fasern verringern, Weg kürzen:** Belegungen an Ports passen dann vielleicht nicht mehr
  (`docs/datenpruefung.md`). Das prüft erst der Server beim Speichern; er verweigert die ganze
  Speicherung (`PortUsagesBroken`), die Karte wählt das Kabel aus und zeigt die betroffenen
  Belegungen wie heute (`BrokenPortUsageList`). Das Panel warnt schon vorher, wenn das Kabel
  an Ports aufgelegt ist („An 6 Ports aufgelegt: Fasern und Enden prüfen“).
- **Abhängigkeiten in den gesammelten Änderungen:** ein Kabel darf durch eine neue Trasse laufen,
  die zu einem neuen Schacht führt; alles wird zusammen gespeichert. Wer die neue Trasse
  verwirft, verwirft auch den Abschnitt im Weg des Kabels (die Leiste sagt es). Eine Trasse,
  durch die ein Kabel läuft (gespeichert oder ungespeichert), lässt sich weder löschen noch an
  den Enden ändern.
- **Löschen:** im Panel (Admins), mit `confirm_delete`; verweigert, solange das Kabel an Ports
  aufgelegt ist (`CableAttached`, wie heute).

## Was sich an den anderen Seiten ändert

- „Neuer Schacht“, „Neue Trasse“ und „Neues Kabel“ in den Listen öffnen die Karte mit dem
  passenden Werkzeug, statt eigener Seiten (`PlanView::NewCabinet`, `NewDuct`, `NewCable`
  entfallen).
- Die Kabel-Seite (`PlanView::Cable`, `pages/cable/edit.rs`) entfällt: alles, was sie kann
  (Name, Bündel, Fasern, Weg, Löschen), hat das Panel des Kabels. `CableLink` (auf den Seiten
  der Panels, der Schacht-Übersicht, dem Arbeitsauftrag, der Datenprüfung, …) öffnet die Karte
  mit dem Kabel ausgewählt; das ist eine Änderung an einer Stelle (`components/links.rs`). Die
  Liste der Kabel bleibt (Suchen, Überblick, Länge) und verlinkt ebenso; im Breadcrumb führt
  „Kabel“ zur Liste, das Objektmenü `ListCable` entfällt.
- Die Schacht-Übersicht zeigt ihre Eigenschaften nur noch (auch im Feld wird auf der Karte
  bearbeitet) und bekommt „Auf der Karte bearbeiten“; ihre kleine Karte zeigt nur noch.
- `DuctView::Properties` entfällt; `DuctView::Show` bekommt „Auf der Karte bearbeiten“.
- Ein Link auf die Karte kann ein Objekt auswählen; die Auswahl steht im Pfad
  (`PlanView::Map { selection }`: `/plan/0/map/schacht/12`, `/plan/0/map/duct/7`, später
  `/plan/0/map/cable/15`), damit „Auf der Karte bearbeiten“ und zurück funktionieren und eine
  Auswahl verlinkbar ist.
- Unverändert: Panel-Editoren, Verbindungen, Loop-Editor und „Fasern auflegen“ (sie arbeiten mit
  Ports, nicht mit Geometrie), Arbeitsauftrag, Eigentümer, Schachttypen, Datenprüfung,
  Leitungskataster, Netbox.

## Backend

Die einzelnen Änderungen gibt es schon als Mutationen: `createSchacht`/`updateSchacht`
(Position in WGS84), `createDuct` mit `line`, `updateDuct`, `setDuctLine`, `checkDuctLine` und
die Löschungen; gezeichnete Punkte gehen als WGS84 (`CoordinateSystem`) hinaus, das Backend
rechnet wie bei Dateien in LV95 um. Mehrere Mutationen in einem Request laufen schon in einer
Transaktion, aber eine neue Trasse kann darin nicht auf die Id eines neuen Schachts aus
demselben Request verweisen. Darum eine neue Mutation `saveMapChanges(changes)`: die
gesammelten Änderungen in der Reihenfolge, in der sie anzuwenden sind (neue Schächte, Änderungen
an Schächten, neue Trassen, Änderungen an Trassen, neue Kabel, Änderungen an Kabeln (Name,
Fasern, Weg, wie `createCable`/`updateCable`), Löschungen von Kabeln, dann von Trassen, dann von
Schächten),
neue Objekte mit der temporären Id aus dem UI (`IdOrNew::Temporary`), auf die spätere
Änderungen verweisen dürfen; sie ruft dieselben Prüfungen wie die einzelnen Mutationen auf
(`DuctEndsFixed`, Ende weiter als 10 m vom Schacht: `confirmed` pro Trasse, Löschen nur ohne
Kabel bzw. Trassen, `CableAttached`, Weg ohne Lücke und nicht leer, und am Schluss einmal
`IssueCheck` für alle geänderten Kabel: `PortUsagesBroken`) und meldet einen Fehler mit dem Objekt, an dem er auftrat, damit die Karte
es auswählt.

## Entschieden

1. Die Eigenschaften eines Schachts werden nur noch auf der Karte bearbeitet, auch im Feld.
2. *Trasse ziehen* rastet nicht an bestehenden Trassen ein (gleicher Verlauf: dieselbe Trasse).
3. Der Fangradius darf grob sein; präzise Verläufe kommen aus einer Datei.
4. Änderungen werden im UI gesammelt und erst mit „Speichern“ geschrieben; Rückgängig ist das
   Verwerfen einzelner gesammelter Änderungen.
5. Kabel kommen auf die Karte; die Kabel-Seite mit ihrer eigenen Karte entfällt, es gibt nur
   noch einen Karten-Editor. Die Schacht-Übersicht bleibt für Panels und Etiketten.

Ein klickbarer Prototyp zeigt die Bedienung: `karten-editor/prototyp.html` im Browser öffnen
(Rollen Leser/Planer/Admin, Ansicht Desktop/Handy; ohne Zoomen und mit einer gezeichneten Karte
statt swisstopo).

## Umsetzung mit PatternFly

Fast alles sind Komponenten von patternfly-yew (`frontend-konventionen.md`, Abschnitt 6):

| Element | Umsetzung |
|---|---|
| Panel rechts / Blatt unten | `Drawer` mit `DrawerPosition::Right` bzw. `Bottom` und `inline`, die Karte als Inhalt; die Position nach der Breite |
| Werkzeuge | `ToggleGroup` mit `ToggleGroupItem` (Icon und Text, auf dem Handy nur Icon) |
| Hinweiszeile | `Alert` inline (info) mit `actions` |
| Ungespeicherte Änderungen | `Alert` inline (warning), die Liste in einer `ExpandableSection` mit `SimpleList`, `Button` Primary und Link |
| Formulare | `Form`, `FormGroup`, `TextInput`, `Checkbox`, das eigene `Select`, `HelperText` |
| „neu“, „geändert“, „wird gelöscht“ | `Label` blau, gold, rot |
| Länge, Knickpunkte, Weg | `DescriptionList`, `SimpleList` |
| Schliessen, Löschen, Toasts | `IconButton`, `confirm_delete`, `util::toast_success`/`toast_error` |

Eigener Code bleibt:
- die Karte selbst (Leaflet über `geo/map.rs`): Marker, Linien, Griffe als ziehbare Marker,
  die Badges „+“ und „−“ beim Weg eines Kabels;
- „Punkt entfernen“ am Knickpunkt als eigenes `PopupMenu` (die popper-basierten Menüs von
  patternfly-yew werden nicht verwendet);
- das Platzieren der Werkzeuge über der Karte (CSS, wie heute die Wahl des Hintergrunds);
- der halb offene Zustand des Blatts auf dem Handy: `Drawer` kennt nur offen und zu, eingeklappt
  (nur Titel und Knöpfe) ist eine eigene Klasse mit `max-height`; der Griff ist ein `Button`,
  Antippen klappt auf und zu (kein Ziehen).

## Umgesetzt

In einem Schritt, statt der geplanten sechs. Wo die Umsetzung vom Entwurf oben abweicht:

- **Löschen** fragt nicht nach (`confirm_delete`), sondern ist eine gesammelte Änderung wie jede
  andere: das Objekt ist „wird gelöscht“ markiert, „Nicht löschen“ oder „Rückgängig“ nimmt es
  zurück, erst „Speichern“ löscht (Admins; `saveMapChanges` verweigert Planern das Löschen).
  Was sich nicht löschen lässt (Schacht mit Trassen, Trasse mit Kabeln), sagt das Panel gleich.
- **Das Panel warnt nicht vorher**, wenn ein Kabel an Ports aufgelegt ist: dafür bräuchte jede
  Karte die Belegungen aller Kabel. Es weist darauf hin, dass das Speichern die Belegungen prüft;
  verweigert der Server (`PortUsagesBroken`), wählt die Karte das Kabel und der Toast nennt die
  Belegungen.
- **Ring:** schliesst eine Trasse an beide Enden eines Kabelwegs an, nimmt ein Klick das Ende,
  das näher beim Klick liegt (statt eines Menüs).
- **Verlauf aus Datei** geht nur zwischen gespeicherten, nicht verschobenen Schächten, weil das
  Backend die Linie an deren gespeicherte Positionen anpasst (`checkDuctLine`).
- **Ein einzelner Knickpunkt** wird als Linie aus zwei gleichen Punkten gespeichert (eine Linie
  braucht zwei); die Ansicht `trassen_mit_endpunkten` lässt den wiederholten Punkt weg (Migration
  `trasse-ein-knickpunkt`). Vorher behielt das Backend in diesem Fall die Enden der Datei.
- **Die Schacht-Übersicht** hat keine kleine Karte mehr; sie zeigt die Eigenschaften und führt
  mit „Auf der Karte bearbeiten“ (Leser: „Auf der Karte zeigen“) zur Karte.
- **Die Hinweiszeile** ist eine eigene Leiste mit `Button`s statt eines `Alert`.
- Ein neues Objekt steht nicht im Pfad (es hat noch keine Id); nach dem Speichern wählt die Karte
  es unter seiner Id und der Pfad nennt es.

Geprüft: `local/realdb/check.mjs` (neue Objekte, die aufeinander verweisen; alles oder nichts;
die Weigerung mit ihrem Objekt; ein Kabelweg, der Belegungen bricht; verschobener Schacht nimmt
die Trasse mit; Löschen in der Reihenfolge), `local/konventionen` (Routen, Speichern mit Toast,
Fehler als Toast, Warnung beim Verlassen).
