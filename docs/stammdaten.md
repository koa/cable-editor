# Konzept: Seiten für Eigentümer und Schachttypen

Stand: 29.09.2026 – umgesetzt; die UID der Eigentümer entfällt mit der Lieferung pro Datenherr.
Was davon der Leitungskataster braucht (Name in der Lieferung, Objektart, Masse), steht in
`docs/leitungskataster.md`; wo die Seiten liegen, in `docs/navigation.md`.

## Eigentümer (umgesetzt)

Eigentümer von Schächten und Trassen (Tabelle `eigentuemer`, GraphQL `Owner`, `listOwner`).

- Seite `PlanView::ListOfOwners`, Bereich „Eigentümer“; für alle lesbar, ändern nur Admin.
- Tabelle: Name, Name in der Lieferung, Standard, Anzahl Schächte und Trassen (davon
  geliefert).
- Anlegen und Bearbeiten in einem Dialog (zwei Felder), keine eigene Seite; die Aktionen im
  Menü der Zeile.
- „Als Standard setzen“: der Standard-Eigentümer wird neuen Schächten und Trassen vorgewählt;
  es gibt genau einen.
- Löschen nur ohne Schächte und Trassen und nicht den Standard-Eigentümer; sonst nennt die
  Meldung, was noch auf ihn verweist.
- Trassenliste: Spalte „Eigentümer“.

GraphQL (Admin): `createOwner`, `updateOwner` (`OwnerInput`: `name`, `lkName`; Name
getrimmt, nicht leer und eindeutig),
`setDefaultOwner` (setzt `standard` in einer Transaktion um), `deleteOwner`; an `Owner` die
Zählfelder `schachtCount`, `ductCount`, `deliveredDuctCount` über den Loader.

## Schachttypen (umgesetzt)

Typen von Schächten (Tabelle `schacht_typ`, GraphQL `SchachtTyp`).

- Seiten `PlanView::ListOfCabinetTypes`, `PlanView::CabinetType { id }` und
  `PlanView::NewCabinetType { id }` (`IdOrNew`, die temporäre Id im Pfad), Bereich „Schachttyp“;
  für alle lesbar, ändern nur Admin.
- Felder: Name (max. 20 Zeichen), Icon und die Felder für den Leitungskataster.
- Icon: aus einer SVG-Datei (höchstens 64 KiB, wohlgeformt, Wurzel `<svg>`), ohne Datei ein
  einfacher Kreis; angezeigt als `<img>` mit `data:`-URL, damit ein Skript im SVG nicht läuft.
- Namen sind eindeutig (die Schacht-Seite wählt den Typ nach Namen).
- Die Liste zeigt die Anzahl Schächte; Löschen nur ohne Schächte.

GraphQL (Admin): `createSchachtTyp`, `updateSchachtTyp`, `deleteSchachtTyp`.

## Umsetzung

Je ein Commit für Eigentümer und für Schachttypen: Mutationen, Seite, Mock
(`local/mock/server.mjs`); geprüft mit `local/realdb/check.mjs` (Änderungen und Weigerungen)
und Screenshots (`local/mock/screenshot.mjs`, Handy und Desktop).
