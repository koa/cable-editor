# Konzept: Einheitliche Bedienung im Frontend

Stand: 10.10.2026 – offene Fragen entschieden; das Prüfgerüst steht, alle Schritte unter „Umsetzung“ sind umgesetzt.

Diese Regeln gelten für jede neue oder geänderte Seite. Sie stammen aus einer Durchsicht des
ganzen Frontends; wo der Code noch abweicht, steht es unter „Umsetzung“. Wie Fehler entstehen
und was das Backend liefert, steht in `fehlermeldungen.md`, der Aufbau des Breadcrumbs in
`navigation.md`; hier geht es um das, was Benutzer an jeder Seite gleich erwarten.

## 1. Benennung von Aktionen

- Eine Aktion heisst überall gleich. Beschriftungen sind kurze Verben im Infinitiv, nur das
  erste Wort gross („Speichern“, nicht „Änderungen Speichern“).
- Feste Beschriftungen:

  | Aktion | Beschriftung | Variante |
  | --- | --- | --- |
  | Änderungen eines Formulars oder Editors übernehmen | „Speichern“ | Primary |
  | neues Objekt im Formular übernehmen | „Anlegen“ | Primary |
  | Formular oder Dialog verlassen, ohne zu übernehmen | „Abbrechen“ | Link |
  | gespeichertes Objekt löschen | „Löschen“ | DangerSecondary |
  | Teil eines Objekts aus dem Editor nehmen (Segment, Port, Panel), gespeichert erst mit „Speichern“ | „Entfernen“ | Secondary |
  | neues Objekt auf einer Liste | „Neuer Schacht“, „Neue Trasse“, „Neues Kabel“, „Neuer Eigentümer“, „Neuer Schachttyp“, „Neue Planung“ | Primary |
  | Formular eines Objekts öffnen | „Bearbeiten“ | Secondary |
  | nach einem Fehler nochmals laden | „Erneut laden“ | |

- Beschriftung, Titel der Ansicht und Breadcrumb-Eintrag sind derselbe Text, wenn sie dasselbe
  meinen („Loops verbinden“ überall so geschrieben). Ansichten zum Ändern heissen „… bearbeiten“,
  nicht „… ändern“.
- Ein Bestätigungsdialog wiederholt das Verb der Aktion: Titel „<Objekt> löschen?“, der Text
  nennt das Objekt und was daran hängt, die Knöpfe heissen „Löschen“ (Danger) und
  „Abbrechen“ (Link); nicht „Ja“ und „Nein“. Bei „Planung abschliessen“ heisst der Knopf
  „Abschliessen“, bei „In Netbox aktivieren“ „In Netbox aktivieren“. Jeder Bestätigungsdialog
  kommt aus `components/dialog.rs` (`confirm_delete`, `ask_delete`, sonst `ask` mit einer
  `Confirmation`); Esc schliesst ihn wie „Abbrechen“.
- „Löschen“ entfernt ein gespeichertes Objekt sofort, „Entfernen“ nimmt etwas aus einem Editor,
  dessen Änderungen noch nicht gespeichert sind.
- Knöpfe nur mit Symbol haben `aria_label` und `title` mit dem Namen der Aktion, denn auf
  Touchgeräten gibt es keinen Tooltip und Screenreader brauchen den Namen.
- Feldbeschriftungen sind Substantive, gross geschrieben („Name“).
- **Drucken:** Es gibt zwei verschiedene Dinge, und der Name sagt, welches:
  - „Etikett drucken“ druckt ein Etikett auf dem Etikettendrucker (Brady, per Bluetooth). Dazu
    gehören der Dialog („Etikett drucken“, Knopf „Etikett drucken“), die Statusleiste
    („Etikettendrucker verbinden“, „Etikettendrucker trennen“, „Kein Etikettendrucker
    verbunden“) und der Knopf, überall „Etikett drucken“, auch in Tabellenzeilen.
  - „Seite drucken“ öffnet den Druckdialog des Geräts für die ganze Seite (Drucker oder PDF,
    `window.print()`); Symbol Drucker, `title` „Druckdialog des Geräts öffnen (Drucker oder PDF)“.
  - Beide Knöpfe tragen unterschiedliche Symbole, damit sie auch ohne Text auseinanderzuhalten
    sind.
  - Die Knöpfe für Etiketten erscheinen nur, wenn der Browser Web Bluetooth kann
    (`use_printer_supported`, `check_printer_supported`), ebenso die Statusleiste. Ob ein
    Drucker am Gerät eingerichtet ist, kann ein Browser nicht erkennen; „Seite drucken“ bleibt
    darum immer sichtbar, denn der Druckdialog bietet auch PDF an.
- **Gleiche Dinge, gleiche Wörter:** die Seiten eines Ports heissen „Front“ und „Back“ (Spalten,
  Texte), ein Port mit Faser ist „belegt“ (eine Faser, die schon anderswo liegt, „anderweitig
  belegt“), Bündel und Fasern eines Kabels stehen als „4×12“ (in der Kabelliste mit der Summe
  davor, „48 (4×12)“). Der Titel einer Seite ist der Name ihrer Ansicht im Breadcrumb und das
  Objekt („Übersicht – SCH 101“, „Ports bearbeiten – Kassette 1“).
- Ein Plan heisst in der Oberfläche überall „Planung“ („Planung: Ist-Zustand“, „Planung
  bearbeiten“, „Neue Planung“); der Ist-Zustand ist die Planung 0. Im Code bleibt es `plan`.

## 2. Menüführung

- Jede Art von Objekt ist ein Bereich im Bereichsmenü. Die Bereiche sind nach Zweck gruppiert:
  Planung (Planung bearbeiten, Arbeitsauftrag, Karte), Objekte (Schacht, Kabel, Trasse),
  Stammdaten (Eigentümer, Schachttyp, Datenprüfung), Lieferung (Leitungskataster, Netbox).
- Im Menü einer Ebene stehen die Ansichten, mit denen man am Objekt arbeitet (Übersicht,
  Panels bearbeiten, Fasern auflegen). „Bearbeiten“ der Eigenschaften eines Objekts steht nicht
  im Menü, sondern als Knopf auf der Übersicht des Objekts, sichtbar ab der nötigen Rolle.
  Ausnahmen sind Schacht, Trasse und Kabel: Ihre Eigenschaften und ihre Geometrie werden auf der
  Karte bearbeitet (`docs/karten-editor.md`); ihre Seiten zeigen sie und führen mit „Auf der Karte
  bearbeiten“ dorthin, das Kabel hat keine eigene Seite mehr (sein Link öffnet es auf der Karte).
  Beim Schacht bleiben die Panels eine eigene Ansicht („Panels bearbeiten“), weil sie kein
  Formularfeld sind, sondern ein eigener Editor.
- Ein neues Objekt mit eigener Seite (Schachttyp) zeigt im Breadcrumb als letztes Element
  „Neuer Schachttyp“, als Text.
- Was wie ein Knopf aussieht und navigiert, ist ein `PlanButton` (`components/plan_link.rs`:
  ein `PlanLink` mit den Klassen eines Knopfs, `variant`, `icon`); Seiten bauen kein rohes
  `Link<AppRoute>` und setzen `pf-v6-c-button` nicht selbst.
- Neue Objekte anlegen: Schacht, Trasse und Kabel entstehen auf der Karte mit ihrem Werkzeug
  („Neuer Schacht“ usw. in den Listen öffnet die Karte damit) und werden mit den übrigen
  gesammelten Änderungen gespeichert („Speichern“, Toast „3 Änderungen gespeichert“). Der
  Schachttyp öffnet dieselbe Seite wie zum Bearbeiten, mit `IdOrNew` als Schlüssel
  (`NewCabinetType`); was sich beim Anlegen unterscheidet (Beschriftung „Anlegen“, Vorgaben),
  unterscheidet die Komponente selbst. Objekte mit ein bis zwei Feldern (Eigentümer, Planung)
  bekommen einen Dialog. Nach dem Anlegen steht das Objekt in der Liste bzw. auf seiner Seite.

## 3. Verlinkung zwischen den Pages

- Wo eine Seite (ausser Formularen) ein Objekt nennt, ist der Name ein Link auf dessen
  Übersicht, mit der Komponente aus `components/links.rs`; dasselbe Objekt führt überall zum
  selben Ziel und trägt überall denselben Namen (z. B. `duct_title` bei Trassen ohne
  Beschreibung).
- Das gilt für Schacht, Panel, Kabel, Trasse, Schachttyp und Plan. Der Eigentümer hat keine
  eigene Seite und verlinkt auf die Liste der Eigentümer.
- Auf Formularseiten führen Links nicht von der Seite weg, solange Eingaben ungespeichert sind
  (siehe 5); bei Karten dort keine Navigation aus der Karte.

## 4. Fehlerbehandlung

- Ein Fehler erreicht Benutzer immer als `FrontendError` mit seinem Titel, den Details und der
  Herkunft; nie als `to_string()` oder `{:?}` einer Library. Fehler des Browsers (Datei lesen,
  Standort, Canvas) werden über einen Helfer zu einem `FrontendError`; im Frontend gibt es
  kein `expect` auf Zustand, den der Browser bestimmt.
- Wo er erscheint:
  - Laden einer Seite oder eines Menüs scheitert: Alert auf der Seite (im Menü `MenuError`),
    mit „Erneut laden“.
  - Eine Aktion scheitert, und die Eingaben stehen noch auf der Seite (Speichern, Löschen,
    Sync, Editoren wie Ports, Fasern und Loops): Toast (`util::toast_error`), die Seite bleibt.
  - Im Dialog: Alert im Dialog.
- Der Titel des Toasts ist „<Objekt> konnte nicht gespeichert|angelegt|gelöscht|geladen|
  angestossen|geändert|abgeschlossen|aktiviert werden“.
- „Nicht gefunden“ ist immer `FrontendError::NotFound` mit Art und Id des Objekts („Trasse 7 nicht gefunden“, Alert Danger), nie ein eigener Text.
- Ein Hinweis, der vor dem Speichern gilt (Feld fehlt, Kombination nicht erlaubt), ist ein
  Warning-Alert bei den Feldern und sperrt „Speichern“; er ist kein Fehler.
- Die Konsole meldet nur, was kein Fehler ist (z. B. Schrift nicht geladen).

## 5. Eingabe und Bestätigung von Änderungen

- **Rückmeldung:** Jede Änderung an gespeicherten Daten endet mit einem Toast in der
  Vergangenheit, im selben Muster wie der Fehlertitel: „Schacht gespeichert“, „Kabel angelegt“,
  „Trasse gelöscht“. Das gilt auch für die Editoren von Panels, Ports, Fasern und Loops und
  wenn danach die Seite wechselt.
- **Wohin danach:**
  - Formular für ein Objekt (`Properties`): nach dem Speichern und Anlegen auf die Übersicht
    des Objekts, nach dem Löschen auf die Liste.
  - Editor für eine Arbeitsansicht (Kabel, Panels, Ports, Fasern, Loops): bleibt auf der Seite
    und lädt die gespeicherten Daten neu.
- **Speichern-Knopf:** aktiv nur, wenn es Änderungen gibt und sie gültig sind; ohne Rolle für
  die Änderung gibt es ihn nicht (Seite schreibgeschützt). Ein Editor zeigt ihn unter seinem
  Inhalt als `SaveActions` (`components/save_actions.rs`): „Speichern“ zuerst, dann seine
  anderen Aktionen („Port hinzufügen“, „Löschen“). Beim Speichern zeigt der Knopf den
  Fortschritt, der Inhalt bleibt stehen und ist in einem `Saving` gesperrt; er wird nicht durch
  einen Spinner ersetzt.
- **Löschen:** ein gespeichertes Objekt wird immer erst nach Rückfrage gelöscht
  (`confirm_delete`, `ask_delete`). Was ein Editor nur im Speicher entfernt, fragt nicht, ist
  aber als „nicht gespeichert“ sichtbar, solange „Speichern“ fehlt.
- **Ungespeicherte Änderungen:** Eine Seite mit Änderungen, die noch fehlen, warnt beim
  Verlassen: bei jedem Wechsel in der App (Breadcrumb, Links) mit einem Dialog „Änderungen
  verwerfen?“ (Knöpfe „Verwerfen“ und „Weiter bearbeiten“), beim Schliessen und Neuladen des
  Fensters mit dem Hinweis des Browsers (`beforeunload`); bei „Zurück“ im Browser bleibt die Adresse
  auf der Seite und der Dialog erscheint. `yew-nested-router` (0.9) lässt einen Wechsel nicht
  abfangen: `Link`, `push` und `replace` navigieren sofort, und `popstate` ist nicht zu
  verhindern. Darum wacht `UnsavedGuard` (`components/unsaved.rs`) um den Router selbst: Er fängt
  Klicks auf Links der App und `popstate` in der Capture-Phase ab, bevor der Router sie sieht,
  schiebt bei „Zurück“ die Adresse der Seite wieder auf den Stapel und fragt. Nur „Verwerfen“
  führt weiter. Eine Seite mit Änderungen hält ein `Unsaved` und meldet nach jedem Rendern
  `set(hat_aenderungen)`; ohne Änderungen, schreibgeschützt oder beim Laden meldet sie `false`.
  Was eine Seite selbst öffnet (`util::navigate` nach Speichern oder Löschen), fragt nicht.
  Ein neues Objekt, in dem noch nichts eingegeben ist, hat nichts zu verlieren.
- **Dialoge mit Formular:** „Speichern“ oder „Anlegen“ und „Abbrechen“; Enter sendet ab,
  Abbrechen und Esc schliessen ohne Rückfrage. Sie sind ein `FormDialog`
  (`components/dialog.rs`), der „Speichern“ ohne gültige Änderungen sperrt und Enter dann
  ignoriert; ein `Modal` baut nur `dialog.rs`.

## 6. Tabellen und PatternFly-Komponenten

- **Tabellen:** jede Tabelle ist ein `ListTable` (`components/table.rs`): kompakt, auf dem Handy
  ein Block je Zeile mit der Spaltenüberschrift vor jeder Zelle (Grid-Modus von PatternFly), ohne
  Zeilen an ihrer Stelle ein Satz, was fehlt (`empty`, z. B. „Keine Kabel.“). Die Spalten sind ein
  Enum `Columns`, der Tabellenkopf heisst `header`, Spaltenbreiten setzt `TableColumn`
  (`width`), nicht CSS. Eine Seite, die gedruckt wird (Panel-Übersicht, Arbeitsauftrag), setzt
  `printable`: PatternFlys Grid-Modus hängt nur von der Breite ab und machte auch aus der
  schmalen A4-Seite Blöcke, so bleibt sie auf Papier eine Tabelle und wird nur auf dem
  Bildschirm eines Handys zu Blöcken. Eine Zeile kann eine Klasse tragen (`row_class`, z. B.
  geändert in der Planung). Eine Tabelle von Hand (`<table>`, `Table`, `ComposableTable`)
  braucht einen Grund (`konventionen:ignore`).
- **Listen:** eine Liste von Objekten (Schächte, Trassen, Kabel, Schachttypen, Eigentümer) ist
  ein `SortedListTable`: ein Klick auf die Spaltenüberschrift sortiert, die Zeilen sagen mit
  `SortableRow`, wie sie sich je Spalte vergleichen (Namen wie angezeigt, Zahlen nach Wert;
  Symbole und Aktionen nicht). Was man mit der Liste tun kann („Neuer Schacht“, „Neue
  Planung“) steht in `actions`, in einer Toolbar über der Tabelle, auch ohne Zeilen.
- **Aktionen einer Seite:** was man auf einer Seite tun kann („Auf der Karte bearbeiten“,
  „Panels bearbeiten“, „Seite drucken“, „Planung abschliessen“, „Jetzt synchronisieren“) steht in
  einer Toolbar unter dem Titel (`PageLayout`'s `actions`), die primäre zuerst, nicht gedruckt;
  bei Listen die Toolbar über der Tabelle (`ListTable`'s `actions`). Ein Editor speichert unten
  (`SaveActions`), auch der Name einer Planung. Ausnahme: „Herunterladen“ beim Leitungskataster
  steht neben dem Stand der Lieferung, zu dem es gehört.
- **Aktionen einer Zeile:** in der letzten Spalte ohne Überschrift. Handgriffe eines Editors
  (verschieben, entfernen) sind Symbolknöpfe nebeneinander, Aktionen mit Text ab zwei ein Menü
  (`PopupMenu`), eine einzelne ein Knopf.
- **Nur Aktionen, die etwas bewirken:** ein Knopf oder Menüeintrag erscheint nur, wo er für das
  Objekt etwas tun kann, nicht gesperrt oder ins Leere führend. Für die Ansichten eines Panels
  entscheidet das `PanelView::offered` (Fasern auflegen nur bei Spleiss- oder Stecker-Ports,
  Loops verbinden nur bei Loop-Ports, beides nur in einer Planung), im Breadcrumb-Menü, im
  Panel-Editor und in der Panel-Übersicht gleich. Wer einen solchen Editor trotzdem öffnet (alter
  Link), sieht den Grund und die Ansichten, die etwas tun können (`pages/panel/mod.rs`
  `not_offered`), kein leeres Formular.
- **Komponenten statt Klassen:** wo patternfly-yew eine Komponente hat (`Panel`, `Label`, `List`,
  `ToggleGroup`, `Divider`, `Card`, `Alert`, `Title`), wird sie verwendet, nicht die Klassen von
  PatternFly auf HTML-Elementen. Ausnahmen, weil patternfly-yew es nicht kann: Links mit dem
  Aussehen eines Knopfs (`PlanButton`, ein `Button` ist kein Link), Knöpfe mit
  `title` (`IconButton`, `PrintPageButton`), das eigene `PopupMenu`, Seite und Breadcrumb im
  Router, die Data-List der Panels (patternfly-yew hat keine), das Faser-Label
  (`FiberLabel`: eigene Farben, `Label` kennt nur seine Palette) und die Sprunglinks
  (`components/jump_links.rs` `JumpLinks`, PatternFlys JumpLinks, so geschrieben wie die
  Komponenten von patternfly-yew, damit sie dorthin gehen könnten).
- **Layout ohne `style`:** was nebeneinander oder untereinander steht, ordnen `Flex`, `Split`,
  `Stack` oder `InputGroup` von patternfly-yew; Abstände geben Utility-Klassen
  (`pf-v6-u-mt-md`), alles andere eine Klasse in `style.scss` (auch die Druckansicht). Ein
  `style=` im Markup braucht einen Grund (`konventionen:ignore stil-in-klassen`).
- **Nur Klassen, die es gibt:** eine Klasse von PatternFly 5 (`pf-v6-u-color-200`, `pf-m-cyan`)
  hat in PatternFly 6 keine Wirkung. Gedämpfter Text ist `pf-v6-u-text-color-subtle`.

## 7. Farben und Zeichen

Eine Farbe und ein Zeichen bedeuten auf jeder Seite dasselbe:

- **Orange (Warnfarbe): geändert.** In der gezeigten Planung geändert (`components/changed.rs`
  `ChangedMark`, ein Punkt; die Tönung geänderter Zeilen; das Label „x Ports geändert“), auf der
  Karte noch nicht gespeichert. Sonst nichts, auch kein Status.
- **Blau (Markenfarbe): ausgewählt** bzw. das Objekt, um das es auf der Seite geht (die Trasse auf
  ihrer Seite).
- **Rot: Fehler und Löschen.**
- **Port-Typen:** Spleiss grün, Stecker türkis, Loop lila. Der Status eines Ports in der
  Panel-Übersicht ist neutral: gefüllt durchverbunden, umrandet einseitig belegt, ein Strich frei;
  ein Loop lila wie sein Label.
- **Zeichen:** 🔗 Faser auflegen oder Loop verbinden, 🔗 durchgestrichen Faser lösen oder Loop
  auftrennen, × nur schliessen oder abbrechen, ⊘ nicht möglich (mit dem Grund daneben),
  ⚠ nur Warnungen, der Drucker nur für „Seite drucken“, ein Etikett für den Etikettendrucker.

## Prüfung

Die Einhaltung wird nur lokal geprüft, nicht in der CI. Vor jedem Review einer Änderung am
Frontend läuft `local/konventionen/run.sh` (baut das Frontend, startet den Mock einmal je Rolle
`ADMIN`, `PLANNER`, `READER`); `SKIP_BUILD=1` nimmt das vorhandene `dist/`, `VERBOSE=1` zeigt die
noch nicht eingeschalteten Prüfungen einzeln. Drei Ebenen, von der strengsten zur weichsten:

| Ebene | Werkzeug | Prüft |
| --- | --- | --- |
| Compiler | `cargo clippy -p cable-editor-frontend --target wasm32-unknown-unknown` (`cable-editor-frontend/clippy.toml`, `[lints.clippy]`) | keine Browser-Dialoge (`alert`, `confirm`, `prompt`), kein `log::error!` (Fehler gehören in die Oberfläche), keine Panics (`unwrap`, `expect`, `panic!`), kein rohes `Link` des Routers |
| Quelltext | `local/konventionen/static.mjs` | Beschriftungen (Abschnitt 1), Fehler als `FrontendError` und Toast-Titel (4), Symbolknöpfe als `IconButton`, „Seite drucken“ nur an einer Stelle, `PlanLink` statt `Link<AppRoute>` und `PlanButton` statt Knopf-Klassen auf einem Link (3), Dialoge nur aus `dialog.rs` (1, 5), Sortieren nur in `SortedListTable` (6), kein `style=` (6), Tabellen als `ListTable`, Komponenten statt Klassen von PatternFly, keine Klassen, die es in PatternFly 6 nicht gibt (6) |
| Browser | `local/konventionen/pages.mjs` (Playwright gegen den Mock) | Verlassen einer Seite mit Änderungen (Link, „Zurück“, Fenster schliessen), jede Route als Handy und Desktop: keine Konsolenfehler, kein waagerechter Überlauf, genau eine sichtbare `h1`, höchstens ein aktiver Eintrag je Breadcrumb-Menü, „Keine Berechtigung“ ohne die nötige Rolle, jeder Knopf und Link hat einen Namen |

- Eine Prüfung mit „ausstehend“ gehört zu einem Umsetzungsschritt, der noch fehlt; der Commit
  dieses Schritts schaltet sie ein (`step` in den Tabellen der Skripte, Lint in `Cargo.toml`), damit
  die Prüfung danach immer grün ist.
- Eine Ausnahme steht im Code und hat einen Grund: `// konventionen:ignore <regel> <Grund>` in der
  Zeile davor, bei Clippy `#[allow(...)]` mit einem Satz. `run.sh` nennt ihre Zahl.
- `pages.mjs` hat für jede Route der Enums in `pages/router.rs` einen Eintrag (`ROUTES`) und bricht
  ab, wenn einer fehlt oder überzählig ist; eine neue Route gehört also mit ihrem Eintrag in
  denselben Commit.
- `MOCK_FAIL=updateCable,deleteCable` (oder `*`) lässt Mutationen des Mocks wie bei einer
  kaputten Datenbank fehlschlagen, `GET /mock/fail?mutations=…` ändert das im laufenden Mock.
- Jede neue Regel dieser Datei kommt im selben Commit in eine der Ebenen oder in die Prüfliste.

Was sich nicht automatisch prüfen lässt, geht der Reviewer bei jeder Änderung durch:

- [ ] Beschriftungen sind kurze Verben und stimmen mit Abschnitt 1 überein; Sonderfälle sind
      begründet.
- [ ] Jede Aktion, die Daten ändert, endet mit Toast (Erfolg) oder Fehler im Muster von 4 und 5.
- [ ] Jedes Objekt, das die Seite zeigt, ist verlinkt (Abschnitt 3), Ausnahme: Formulare.
- [ ] Das Menü bietet nur eine Ebene an, die Gruppierung der Bereiche stimmt (Abschnitt 2).
- [ ] Texte sind verständlich, deutsch und ohne technische Wörter, die Benutzer nicht kennen.
- [ ] Auf dem Handy (Screenshot) ist alles bedienbar; kein Text ist abgeschnitten.

## Umsetzung

Schrittweise, je ein Commit, jeder vor dem Commit durchgesehen:

1. (erledigt) Fehler als `FrontendError`: Alerts mit `to_string()`, Debug-Ausgaben, eigene
   „nicht gefunden“-Texte, `expect` im Browserzustand, Fehler der Editoren als Toast.
   Ausnahmen mit `#[allow(clippy::expect_used)]`: fehlender Yew-Kontext, `build.rs`. Ein Toast
   zeigt den Titel des `FrontendError` (`util::ToastText`), nicht dessen englischen `Display`.
2. (erledigt) Beschriftungen nach Abschnitt 1 (auch „Etikett drucken“ und „Seite drucken“),
   `aria_label` und `title` der Symbolknöpfe (`components/icon_button.rs` `IconButton`, denn
   patternfly-yew kennt kein `title`; `PopupMenu` setzt es aus seinem `aria_label`),
   Bestätigungsdialog (`confirm_delete(scope, Art, Name, …)`, Titel „<Art> löschen?“).
   „Seite drucken“ ist `components/print_page.rs`.
3. (erledigt) Rückmeldung nach Abschnitt 5: Toasts in den Editoren, beim Löschen und beim Anlegen
   einer Planung oder eines Kabels; „Speichern“ und „Anlegen“ nur aktiv bei Änderungen. Ein
   Dialog im Backdrop kennt den Toaster nicht (der `BackdropViewer` liegt ausserhalb des
   `ToastViewer`): er meldet Erfolg und Fehler der Seite, die ihn geöffnet hat, und die zeigt den
   Toast (`NewPlanDialog`). Beim Löschen kommt der Toast vor dem Wechsel auf die
   Liste.
4. (erledigt) Links für Schachttyp, Eigentümer und Plan; `PlanLink` statt `Link<AppRoute>`.
   `components/links.rs` hat `SchachtTypLink` (Seite des Typs) und `OwnerLink` (Liste der
   Eigentümer), `plan_link.rs` neben `PlanLink` (bleibt im Plan des Pfads) `PlanNameLink` für
   einen anderen Plan (auf dessen Schächte, wie die Liste der Planungen). Clippy verbietet
   `Link` ausserhalb von `plan_link.rs` (`disallowed-types`).
5. (erledigt) Bereichsmenü gruppiert (`MenuDropdown` mit `groups`); „Planung“ statt „Plan“ in der
   Oberfläche (die Regel `plan-statt-planung` prüft die Texte); das Kabel auf einer Seite für
   Ansehen, Anlegen und Bearbeiten (`PlanView::NewCable { id }`, `EditCable` mit `IdOrNew`, kein
   Dialog). `createCable` nimmt Name, Fasern und Kabelweg auf einmal und verweigert einen leeren
   Weg, damit es kein Kabel ohne Segment gibt; danach öffnet die Kabelseite. Seit 07.12.2026
   ersetzt die Karte diese Seite (`docs/karten-editor.md`).
6. (erledigt) Warnung bei ungespeicherten Änderungen (`components/unsaved.rs`): `UnsavedGuard`
   um den Router, `Unsaved` auf der Karte (Schächte, Trassen, Kabel), in den Schachttypen, in
   Planung, Panel-Editor, Fasern auflegen und Loops. `pages.mjs` prüft Link, „Zurück“ und
   das Schliessen des Fensters (`LEAVE_FLOWS`) und dass nach dem Speichern nicht mehr gefragt wird.
7. (erledigt) Tabellen und Komponenten nach Abschnitt 6: `Panel`, `Label`, `List`,
   `ToggleGroup`, `Divider` und `IconButton` statt Klassen; `ListTable` für alle Tabellen, auch
   die von Hand in Panel-Übersicht, Port-Editor und Arbeitsauftrag (die Panel-Übersicht ohne
   ihre eigene Kartenansicht fürs Handy); `pf-v6-u-color-200` durch `pf-v6-u-text-color-subtle`
   ersetzt. `node local/mock/screenshot.mjs --print` zeigt eine Seite, wie sie gedruckt wird.

## Entschieden

- **Schacht, Trasse, Kabel bearbeiten (seit 07.12.2026):** auf der Karte, für alle drei gleich
  (`docs/karten-editor.md`): die Änderungen werden gesammelt und zusammen gespeichert. Die
  früheren Seiten (neuer Schacht, Trasse bearbeiten, neue Trasse, die Kabelseite, die Eigenschaften
  in der Schacht-Übersicht) gibt es nicht mehr.
- **Planung:** so heisst der Plan in der Oberfläche.
- **Warnung beim Verlassen:** die App fragt selbst nach (siehe 5) und fängt Klicks und „Zurück“
  global ab, weil der Router den Wechsel nicht abfangen lässt; dadurch muss nicht jeder Link
  etwas davon wissen.
