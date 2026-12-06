# Konzept: Schachttypen

Stand: 06.12.2026 – die Typen legt die Migration `schachttypen` an; Durchmesser und die Typen
der einzelnen Schächte werden im UI erfasst (Bereich „Schachttyp“, nur Admins). Vertieft den
offenen Punkt „Schacht-Typen überarbeiten“ aus `todo.md`. Die Seiten und Felder selbst
beschreibt `stammdaten.md`, die Lieferung `leitungskataster.md`.

## Ziel

Der Typ eines Schachts soll sagen, was dort im Feld zu finden ist: ein Schacht im Boden, in dem
gespleisst wird, einer, durch den die Kabel nur laufen, die Einführung in ein Gebäude oder das
Rack mit den Patchpanels. Auf der Karte unterscheidet man sie am Icon.

Ein Typ hat: Name (höchstens 20 Zeichen, eindeutig), Icon (SVG-Datei), Objektart für den
Leitungskataster und die Innenmasse `Dimension1`/`Dimension2` (mm).

## Die Typen

| Icon | Name | Bedeutung | Objektart | Innenmasse |
|---|---|---|---|---|
| ![](schachttypen/spleissschacht.svg) | Spleissschacht | unterirdisch, mit Muffe zum Spleissen | Schacht rund | Durchmesser des Schachtkörpers, in beiden Feldern |
| ![](schachttypen/durchgangsschacht.svg) | Durchgangsschacht | unterirdisch ohne Muffe, nur Kabeldurchführung | Schacht rund | wie oben |
| ![](schachttypen/bep.svg) | BEP | Building Entry Point, Einführung ins Gebäude | Bauwerk | leer |
| ![](schachttypen/rack.svg) | Rack | Standort der Patchpanels | Bauwerk | leer |

Die Icons liegen in `docs/schachttypen/` und werden auf der Seite des Typs hochgeladen;
`schachttypen/vorschau.png` zeigt sie gross und in Kartengrösse auf Landeskarte und Luftbild.

## Entscheide

- **„Rack“ statt „Patchpanel“:** ein *Panel* ist im Cable Editor schon das, was in einem
  Schacht hängt (mit Ports). Der Schachttyp benennt den Ort, an dem die Patchpanels hängen.
- **Alle Schächte im geplanten Netz sind rund:** Objektart `Schacht rund`, das Icon der
  unterirdischen Typen ist ein runder Deckel.
- **Innenmass ist der Schachtkörper, nicht der Deckel:** SIA405 LKMap beschreibt
  `Dimension1` als „grösseres (Innen-)Mass eines Objektes (z. B. Länge/Durchmesser)“,
  `Dimension2` als das kleinere. Das Objekt ist der Schacht als Bauwerk: ein Deckel mit 60 cm
  auf einem Konus, der auf 80 cm aufweitet, ergibt 800 mm in beiden Feldern. Das passt zum
  Zweck des Katasters (wer daneben gräbt, trifft auf den Körper) und zum Abwassermodell
  (VSA-DSS), das den Deckel als eigenes Objekt mit eigenem Durchmesser führt. Das Modell regelt
  den Fall Konus nicht ausdrücklich; verbindlich wüsste es der Leitungskataster des Kantons.
- **Ein Typ pro Durchmesser:** Objektart und Masse gehören zum Typ, nicht zum einzelnen
  Schacht. Gibt es mehrere Durchmesser, bekommt jeder einen eigenen Typ mit demselben Icon,
  z. B. „Spleissschacht Ø80“.
- **Bildsprache:** die Form sagt, wo das Objekt ist (runder Deckel im Boden, Haus, Rack), die
  Füllung, ob dort gearbeitet wird (gefüllt: Muffe; hohl: nur Durchführung), die Farbe trennt
  zusätzlich (blau unterirdisch, grün Gebäude, violett Rack). Ein weisser Rand hält die Icons
  auf Landeskarte und Luftbild sichtbar, auch bei den 24 px auf der Karte.

## Migration

Ein Typ lässt sich nur löschen, solange kein Schacht ihn verwendet; die Migration
`schachttypen` benennt darum die Typen der ersten Migration um, statt sie zu ersetzen, ihre
Schächte behalten den Typ. Pro Typ: den alten Namen umbenennen, sofern es den neuen noch nicht
gibt, dann Icon (die Dateien in `docs/schachttypen/`) und Objektart setzen, und den Typ
anlegen, falls er noch fehlt:

| Typ | vorher | Objektart |
|---|---|---|
| Spleissschacht | Spleissschacht | Schacht rund |
| Durchgangsschacht | Kreuzung | Schacht rund |
| BEP | Hausanschluss | Bauwerk |
| Rack | – (neu) | Bauwerk |

Von Hand geänderte Icons dieser Typen werden dabei überschrieben. Die Innenmasse bleiben, wie
sie sind; `down.sql` stellt die Typen der ersten Migration mit ihren Icons wieder her (Rack
nur, wenn kein Schacht es hat).

## Im UI zu erfassen

1. Den Durchmesser des Schachtkörpers bei Spleiss- und Durchgangsschacht in beiden Feldern
   eintragen; bei mehreren Durchmessern je einen Typ mehr (Icon und Objektart kopieren).
2. Die Schächte prüfen und den passenden Typ setzen, vor allem die bisherigen „Kreuzungen“, wenn
   sie eine Muffe haben.

Eine Änderung von Typ oder Objektart ändert die Lieferung an den Leitungskataster: die Seite
„Leitungskataster“ zeigt danach, dass neu zu liefern ist (nach der Migration auch für die
bisherigen Hausanschlüsse, die jetzt Bauwerke sind). BEP und Rack kommen nur in die Lieferung,
wenn eine gelieferte Trasse bei ihnen endet.
