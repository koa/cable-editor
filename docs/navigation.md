# Konzept: Navigation

Stand: 27.09.2026.

- Alle Seiten liegen im Pfad hinter dem Plan (`/plan/<id>/…`), auch solche für Daten, die
  nicht plan-bezogen sind (Stammdaten wie Schächte, Trassen, Eigentümer, Schachttypen): so
  lässt sich jedes Element direkt verlinken. Der Plan ist eher eine globale Einstellung der UI,
  die beim Wechseln die aktuelle Ansicht behält. Wer eine Planung ohne Ansicht wählt (in der
  Liste der Planungen oder im Breadcrumb auf der Übersicht), landet auf ihrer Karte.
- Was eine Seite gerade zeigt, steht in der Adresse, damit ein geschickter Link dasselbe zeigt:
  bei der Karte der Ausschnitt, der Hintergrund und die Kabelsuche
  (`/plan/0/map/schacht/12?ansicht=19/47.41963/8.88611&hintergrund=av&suche=K-10`), bei den
  Karten der Trasse und des Leitungskatasters Ausschnitt und Hintergrund, beim Arbeitsauftrag
  der gewählte Schacht (`?schacht=12`), beim Bearbeiten der Panels die aufgeklappten
  (`?offen=22&offen=25`). Diese Angaben ersetzen den Eintrag im
  Verlauf des Browsers, statt neue anzulegen: „Zurück“ verlässt die Seite oder geht zur
  vorherigen Auswahl, nicht zum vorherigen Ausschnitt. Fehlt eine Angabe oder ist sie
  ungültig, zeigt die Seite das Übliche (die Karte alles bzw. die Auswahl).
- Jede Art von Element ist ein Bereich im Bereichsmenü des Breadcrumbs („Planung bearbeiten“,
  „Arbeitsauftrag“ (nur bei einer Planung, der Ist-Zustand plant nichts), „Karte“, „Schacht“, „Kabel“, „Trasse“, „Eigentümer“, „Schachttyp“, „Leitungskataster“,
  „Netbox“), nach Zweck gruppiert in Planung, Objekte, Stammdaten und Lieferung; neue Arten
  kommen als weitere Bereiche dazu.
- Jedes Menü im Breadcrumb bietet genau eine Ebene an, und genau ein Eintrag ist aktiv: das
  Menü einer Elementart nur die Elemente (z. B. die Schächte), das nächste Menü die Ansichten
  des Elements darüber und die Elemente eine Ebene tiefer (bei einem Schacht seine Ansichten
  und Root-Panels, bei einem Panel seine Ansichten und Unterpanels). Auf einer Ansicht ist
  die Ansicht aktiv, auf einem Panel das Panel.
- Auf dem Handy zeigt der Breadcrumb die Planung und die letzten zwei Ebenen, die Ebenen
  dazwischen hinter „…“, das sie bis zur nächsten Seite alle zeigt: sonst stünden auf einer
  Panel-Seite bis zu sechs Zeilen vor dem Titel.
