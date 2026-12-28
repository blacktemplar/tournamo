# What the GUI says in German.

app-title = Tournamo
place-title = { $place } · { $name } – Tournamo
printed-as-of = Stand:
language = Sprache
theme = Farben
theme-system = Wie das System
theme-light = Hell
theme-dark = Dunkel
undo = Rückgängig
redo = Wiederherstellen
undo-since-opened = Rückgängig umfasst, was hier seit dem Öffnen dieses Turniers getan wurde. Um ein Ergebnis von davor zu ändern, ändere es bei seinem Spiel.
undo-unsaved = Erst die Änderungen der Phasen speichern oder abbrechen.
undo-start-title = Start rückgängig machen?
undo-start-description = Das Turnier kehrt zur Vorbereitung zurück, wo Teilnehmer und Phase geändert werden können. Wiederherstellen startet es wieder.
undo-start = Start rückgängig machen
undo-start-named = Start rückgängig machen: { $phase }
unstart-description = Das Turnier kehrt zur Vorbereitung zurück, wo Teilnehmer und Phasen geändert werden können. Ein neuer Start lost dieselben Lose.
not-persisted-summary = Dieser Browser behält die hier gespeicherten Turniere womöglich nicht.
not-persisted = Zum Beispiel in einem privaten Fenster, oder wenn ihm der Platz ausgeht. Exportiere sie, um eine Kopie zu behalten.
not-persisted-install = Als App installiert, darf die Seite sie meist behalten.
export-this-competition = Dieses Turnier exportieren
played-otherwise-summary = Dieses Turnier wurde womöglich anders gespielt, als es jetzt angezeigt wird.
played-otherwise = Diese Version von Tournamo spielt das Getane in { $phases } mit anderen Spielen, Ergebnissen oder Rängen nach, als gespeichert waren. Was gespeichert war, bleibt beim Turnier; exportiere es, um eine Kopie zu behalten.
played-otherwise-forget = Nur behalten, was es jetzt zeigt
played-otherwise-report = Das sollte nie passieren. Bitte melde es auf GitHub, mit der exportierten Datei im Anhang, wenn du sie teilen kannst: Sie enthält die eingegebenen Namen.
played-otherwise-report-link = Auf GitHub melden
not-opened-export = Was davon gespeichert ist, lässt sich noch exportieren, z. B. für einen Fehlerbericht oder eine spätere Version.
install = App installieren
dont-show-again = Nicht mehr anzeigen
error-detail = Einzelheiten
error-no-storage = der Browser lässt die Seite keine Turniere speichern
error-not-saved = die Änderungen konnten nicht gespeichert werden
error-not-exported = die Datei konnte nicht erstellt werden
source-code = Quellcode

## The help

help = Hilfe
# the menu of the help, the manual, the source code, the language and the colours, where the sidebar does not show them
page-menu = Mehr
help-running = Ein Turnier durchführen
help-running-steps = Ein Turnier läuft in vier Schritten ab; bis zum Start zeigt seine Übersicht die ersten drei, jeden abgehakt, sobald er erledigt ist:
help-running-entrants = Trage unter „Teilnehmer“ die Teilnehmer mit ihren Namen ein oder füge eine Liste mit einem Namen pro Zeile ein; nach einem Namen kann hinter einem „;“ eine Wertungszahl folgen, z. B. „Alice;1500“.
help-running-phase = Wähle unter „Wie gespielt wird“, wie sie spielen: eine Vorlage, die alle Phasen auf einmal einrichtet, z. B. Gruppen und K.-o.-Phase, oder eine eigene Phase. Speichere sie dann; bis zum Start lässt sich das ändern.
help-running-start = Starte. Die Spiele werden angesetzt und die Auslosung gezeigt, und die Teilnehmer stehen von da an fest; ihre Namen lassen sich aber noch berichtigen.
help-running-results = Melde die Ergebnisse unter „Spiele“, wo die Spiele stehen, die als Nächstes zu spielen sind, die der Spieler mit den meisten offenen Spielen zuerst: bei jedem Spiel, im Feld über den Spielen (am Handy unter „Ergebnisse eintippen“), z. B. „3 1“ für einen Sieg der linken Seite von Spiel 3, oder im Turnierbaum. Die Tabelle folgt jedem Ergebnis. Ein Schweizer System lost jede Runde aus, wenn du es mit „Runde auslosen“ über den Spielen verlangst, damit Abwesenheiten noch für sie zählen. Unter „Runden“ einer Phase stehen alle ihre Spiele, Runde für Runde.
help-manual = Diese Hilfe ist die Kurzfassung und funktioniert auch offline. Das Handbuch beschreibt alles im Detail: jedes Format und jede Einstellung, Abwesenheiten, Nachzügler und mehr; es braucht eine Internetverbindung.
help-trouble = Wenn etwas schiefgeht
help-trouble-mistakes = Ein falsch eingetragenes Ergebnis wird mit dem Stift bei seinem Spiel geändert. Wo das spätere Spiele ändern würde, fragt Tournamo vorher: „Spiele behalten“ ändert nur dieses Ergebnis; der Pfeil zurück neben dem Stift öffnet das Spiel wieder.
help-trouble-undo = Rückgängig nimmt zurück, was seit dem Öffnen des Turniers getan wurde, auch den Start. Ein neuer Start lost dasselbe: Was gelost wird, steht fest, sobald das Turnier angelegt ist.
help-trouble-people = Wer Runden verpasst, wird unter „Spieler“ der Phase als abwesend eingetragen, oder mit „Als abwesend eintragen“ bei seinem Namen unter „Teilnehmer“; wer endgültig geht, wird unter „Teilnehmer“ zurückgezogen; wer nach dem Start kommt, wird unter „Teilnehmer“ hinzugefügt, wo eine Phase ihn aufnimmt.
help-formats = Formate und Tabelle
help-formats-text = Jedes Format, jede Vorlage, jedes Kriterium und jede Kennzahl in Kürze; das Handbuch sagt, wie sich jedes verhält und was seine Einstellungen bewirken.
help-templates = Vorlagen
help-seeding = Setzung
help-seeding-text = Teilnehmer können eine Wertungszahl bekommen: Dazu „Wertungszahlen“ über den Teilnehmern einschalten. Der Start ordnet sie nach Wertungszahl, die Besten zuerst, die mit gleicher oder keiner durch das Los; in dieser Reihenfolge werden Gruppen verteilt und K.-o.-Systeme gesetzt, sodass die Besten so spät wie möglich aufeinandertreffen.
help-criteria = Kriterien
help-metrics = Kennzahlen
help-stored = Deine Daten bleiben auf deinem Gerät
help-stored-here = Tournamo speichert alle Turniere lokal in deinem Browser (in dessen IndexedDB). Nichts, was du eingibst, verlässt dein Gerät: Es werden keine Daten an einen Server übertragen, es gibt kein Tracking, und du benötigst kein Konto.
help-stored-hosting = Die Seite selbst wird von GitHub Pages ausgeliefert, das wie jeder Webserver beim Laden deine IP-Adresse erhält.
help-stored-lost = Deine Turniere sind daher nur in diesem Browser auf diesem Gerät verfügbar. Sie werden gelöscht, wenn du die Websitedaten deines Browsers löschst oder ein privates Fenster schließt.
help-stored-export = Um eine Sicherungskopie zu erstellen oder auf einem anderen Gerät weiterzuarbeiten, exportiere das Turnier als Datei und importiere es dort mit „Aus einer Datei importieren“ in der Liste der Turniere; heißt schon ein gespeichertes Turnier so, bekommt es eine Nummer dazu, z. B. „Cup (2)“. Die Datei hält alles, was getan wurde, das der Import noch einmal durchspielt, und die Namen; zum Lesen ist sie nicht gedacht.
help-offline = Offline-Nutzung und Installation
help-offline-text = Nach dem ersten Laden funktioniert Tournamo auch ohne Internetverbindung. Über das Menü deines Browsers kannst du es als App installieren; installierte Apps dürfen ihre Daten in der Regel dauerhaft speichern.
help-tabs = Ist ein Turnier in mehreren Tabs geöffnet, kann es jeweils nur in einem davon bearbeitet werden. Die anderen Tabs zeigen es schreibgeschützt an und werden automatisch aktualisiert.
help-open-source = Open Source
help-media-owner = Medieninhaber (Offenlegung gemäß § 25 MedienG): { $owner }, Österreich.
help-open-source-text = Tournamo ist freie Open-Source-Software unter der MIT- oder Apache-2.0-Lizenz. Der Quellcode ist auf GitHub verfügbar, wo du auch Fehler melden und Verbesserungen vorschlagen kannst.
help-version = Dies ist Version { $version }.
# the list of links below a section of the help to the pages of the manual on it, for screen readers
in-manual = Im Handbuch
# the manual, online, which every screen and the help link to, and the pages of it they link to
manual = Handbuch
manual-running = Ein Turnier durchführen
manual-mistakes = Fehler korrigieren
manual-absences = Abwesenheiten
manual-withdrawals = Rückzüge
manual-late-entrants = Nachzügler
manual-formats = Formate
manual-standings = Die Tabelle
manual-teams = Teams
manual-groups = Gruppen, Auslosung und Setzung
manual-data = Deine Daten

## The competitions stored

competitions = Turniere
no-competitions = In diesem Browser ist noch kein Turnier gespeichert.
progress-setup = Nicht gestartet · { $entrants ->
        [one] ein Teilnehmer
       *[other] { $entrants } Teilnehmer
    }
progress-to-pair = Runde { $round } auszulosen
progress-playing = Runde { $round } · { $open ->
        [one] ein Spiel offen
       *[other] { $open } Spiele offen
    }
progress-finished = Alle Spiele gespielt
progress-won = Beendet · { $winners }
export = Exportieren
export-competition = { $name } exportieren
rename = Umbenennen
rename-competition = { $name } umbenennen
rename-title = { $name } umbenennen
competition-name-taken = Ein anderes Turnier heißt schon „{ $name }“.
delete = Löschen
delete-competition = { $name } löschen
delete-title = { $name } löschen?
delete-description = Alles, was davon in diesem Browser gespeichert ist, wird entfernt. Exportiere es vorher, um eine Kopie zu behalten.
error-competition-open-elsewhere = das Turnier ist in einem anderen Tab offen; schließe es zuerst dort
error-not-deleted = das Turnier konnte nicht gelöscht werden
new-competition = Neues Turnier
intro = Tournamo führt ein Turnier in deinem Browser: Teilnehmer eintragen, ein Format wählen, starten und die Ergebnisse melden.
how-it-works = So funktioniert es
formats-explained = Formate und Tabelle erklärt
create = Erstellen
import = Aus einer Datei importieren
error-empty-competition-name = ein Turnier braucht einen Namen
error-file-not-read = die Datei konnte nicht gelesen werden
error-competitions-unreadable = die gespeicherten Turniere können nicht gelesen werden

## The competition open

opening = Das Turnier wird geöffnet …
all-competitions = Alle Turniere
competition-places = Turnier
overview = Übersicht
up-to-phases = Alle Phasen
entrants-count = { $count ->
    [one] { $count } Teilnehmer
   *[other] { $count } Teilnehmer
}
competition-setting-up = in Vorbereitung
competition-running = begonnen
no-phases = Noch keine Phase: Wie das Turnier gespielt wird, wird unter „Wie gespielt wird“ gewählt.
matches-played = { $played } gespielt
views-of-phase = Ansichten der Phase
settings = Einstellungen
competition-actions = Turnieraktionen
read-only = Dieses Turnier ist in einem anderen Tab geöffnet und wird hier nur angezeigt. Es folgt dem, was dort getan wird, und kann hier geändert werden, sobald jener Tab es verlässt.
out-of-date = Dieses Turnier konnte nicht auf den Stand eines anderen Tabs gebracht werden und wird hier nur angezeigt. Lade die Seite neu, um es zu ändern.

## The overview

get-ready = Vorbereiten
get-ready-hint = Jeder Schritt lässt sich bis zum Beginn ändern.
step-done = , erledigt
checklist-no-entrants = Noch keine.
checklist-entrants = { $count ->
    [one] Einer eingetragen.
   *[other] { $count } eingetragen.
}
checklist-entrants-rated = { $count } eingetragen, { $rated } mit Wertungszahl.
checklist-not-chosen = Noch nicht gewählt.
checklist-template = { $template }: { $phases }
how-it-is-played = Wie gespielt wird
add = Hinzufügen
edit = Bearbeiten
choose = Wählen
change = Ändern
add-entrants = Teilnehmer hinzufügen
choose-how-played = Wählen, wie gespielt wird
edit-entrants = Die Teilnehmer bearbeiten
change-how-played = Ändern, wie gespielt wird
needs-you-now = Jetzt zu tun
ready-to-play = { $count ->
    [one] Ein Spiel kann gespielt werden.
   *[other] { $count } Spiele können gespielt werden.
}
nothing-needs-you = Gerade ist nichts zu tun.
podium = Siegertreppchen
whole-ranking = Ganze Rangliste
phase-round-played = { $round } · { $played }
phase-after = nach { $phases }
groups-progress = Gruppen

## Before the start

entrants-unnamed = { $count ->
    [one] Ein Teilnehmer hat
   *[other] { $count } Teilnehmer haben
} keinen Namen; Namen lassen sich unter „Teilnehmer“ vergeben.
entrants-after-start = Das Turnier hat begonnen: Namen lassen sich noch berichtigen, Teilnehmer für Runden als abwesend eintragen oder zurückziehen, und wer spät kommt, wird hinzugefügt, wo eine Phase ihn aufnimmt.
entrants = Teilnehmer
no-entrants = Noch keine Teilnehmer. Jeder wird mit seinem Namen hinzugefügt, mehrere auf einmal durch Einfügen einer Liste mit einem Namen pro Zeile, gefolgt von einer Wertungszahl nach einem Semikolon oder Tabulator, wo es eine gibt.
name = Name
add-entrant = Teilnehmer hinzufügen
entrant-like = „{ $name }“ ist schon eingetragen.
lines-not-added = { $count ->
        [one] Diese Zeile wurde nicht hinzugefügt, die anderen schon:
       *[other] Diese { $count } Zeilen wurden nicht hinzugefügt, die anderen schon:
    }
remove-entrant = { $name } entfernen
rename-entrant = { $name } umbenennen
ratings = Wertungszahlen
ratings-locked = An, solange ein Teilnehmer eine Wertungszahl hat.
rating-of = Wertungszahl von { $name }
seed = Setzplatz { $seed }
ratings-note = Die Teilnehmer werden nach Wertungszahl gesetzt, höhere zuerst; die ohne eine folgen nach dem Los.
seeding-explained = Setzung erklärt
entrant-new-name = Neuer Name von { $name }
phase-heading = Phase
how-played = Wie wird gespielt?
own-phases = Eigene Phasen, eine nach der anderen (für Fortgeschrittene)
# $template: the label of the template the phases were added by
based-on = Basiert auf der Vorlage „{ $template }“.
# $phases: the phases added besides those of the template, listed
added-to-template = Zur Vorlage hinzugefügt: { $phases }.
# $phases: the phases of the template that were removed, listed
removed-from-template = Aus der Vorlage entfernt: { $phases }.
# a phase of a template without a name, by its position among them
template-phase-number = Phase { $number }
finished = Beendet
medal-gold = Goldmedaille,
medal-silver = Silbermedaille,
medal-bronze = Bronzemedaille,
add-phase = Phase hinzufügen
add-phase-description = Die Phase nimmt ihre Teilnehmer aus der Anmeldung oder von Plätzen der Phasen vor ihr.
phases = Phasen
remove-phase = Phase entfernen
edit-phases = Bearbeiten
save-phases = Speichern
edit-phase-named = Phase bearbeiten: { $phase }
remove-phase-named = Phase entfernen: { $phase }
only-some-places = Nur einige Plätze
registration = die Anmeldung
phase-scale = Mit { $entrants } Teilnehmern dauert die Phase { $rounds } mit { $matches }.
phase-scale-teams = Mit { $entrants } Teilnehmern in { $teams } Teams dauert die Phase { $rounds } mit { $matches }.
scale-rounds = { $count ->
        [one] eine Runde
       *[other] { $count } Runden
    }
scale-rounds-range = { $least } bis { $most } Runden
scale-matches = { $count ->
        [one] einem Spiel
       *[other] { $count } Spielen
    }
scale-matches-range = { $least } bis { $most } Spielen
scale-rounds-up-to = bis zu { $count } Runden
scale-matches-up-to = bis zu { $count } Spielen
start = Starten
start-unsaved = Erst die Phasen speichern.

## Configuring the phase

phase-name = Name
entrants-from = Teilnehmer aus
source-of = Quelle { $number }
from-place = ab Platz
to-place = bis Platz
to-last-place = letzter
remove-source = Quelle { $number } entfernen
add-source = Quelle hinzufügen

choose-plugin = Auswählen …
no-plugin = (keines)
recommended = (empfohlen)
earlier-version = (frühere Version)
outdated-plugins = Diese Phase wird mit einer früheren Version von { $plugins } gespielt. Aktualisiert wird sie mit der neuesten Version gespielt, sofern ihre Ergebnisse dazu passen.
update-plugins = Auf die neueste Version aktualisieren
section-who-plays = Wer spielt
section-how-played = Wie gespielt wird
section-standings = Tabelle
levels = Angezeigte Einstellungen
level-basic = Einfach
match-format = Spielformat
mixed-match-formats = verschiedene Spielformate, siehe die Einstellungen für Fortgeschrittene
dyp = Draw Your Partner (DYP): die Teilnehmer spielen in ausgelosten Paaren
other-teams = andere Teams, siehe die Einstellungen für Fortgeschrittene
basic-best = Die besten
basic-places = Plätze { $from }–
basic-of-phase = von { $phase }
basic-of-registration = der Anmeldung
basic-source-best = die besten { $of }
basic-source-places = Plätze { $from }– { $of }
level-advanced = Fortgeschritten
level-expert = Experte
hidden-settings = { $count ->
    [one] Eine Einstellung weicht { $baseline ->
        [template] von der Vorlage
       *[defaults] von den Standardwerten
    } ab, siehe die { $level ->
        [expert] Experteneinstellungen
       *[advanced] Einstellungen für Fortgeschrittene
    }.
   *[other] { $count } Einstellungen weichen { $baseline ->
        [template] von der Vorlage
       *[defaults] von den Standardwerten
    } ab, siehe die { $level ->
        [expert] Experteneinstellungen
       *[advanced] Einstellungen für Fortgeschrittene
    }.
}
hidden-issues = { $level ->
    [expert] In den Experteneinstellungen gibt es Fehler.
   *[advanced] In den Einstellungen für Fortgeschrittene gibt es Fehler.
}
followed-hint = Einstellungen, die du nicht geändert hast, passen sich daran an.
show-level = { $level ->
    [expert] Experteneinstellungen anzeigen
   *[advanced] Einstellungen für Fortgeschrittene anzeigen
}
add-plugin = Hinzufügen
mark-differs = { $baseline ->
    [template] weicht von der Vorlage ab
   *[defaults] weicht vom Standardwert ab
}
mark-differs-from = { $baseline ->
    [template] weicht von der Vorlage ab: { $value }
   *[defaults] weicht vom Standardwert ab: { $value }
}
mark-added = { $baseline ->
    [template] hinzugefügt, nicht in der Vorlage
   *[defaults] hinzugefügt, nicht empfohlen
}
mark-moved = { $baseline ->
    [template] verschoben; in der Vorlage an Stelle { $place }
   *[defaults] verschoben; empfohlen an Stelle { $place }
}
mark-removed = { $baseline ->
    [template] aus der Vorlage entfernt: { $plugins }
   *[defaults] aus den Empfehlungen entfernt: { $plugins }
}
mark-label = Geändert: { $subject }
about = Über { $subject }
move-up = { $plugin } nach oben schieben
move-down = { $plugin } nach unten schieben
remove-plugin = { $plugin } entfernen
implied-plugin = { $plugin }, da ein anderes es braucht
implied-plugin-needed-by = { $plugin }, benötigt für { $needed_by }
metrics-name = Kennzahl
# may break after "Gruppen" (a soft hyphen), or the table would be too wide for a phone
shown-in-divisions = Gruppen{"\u00AD"}tabellen
shown-in-comparison = Vergleich
show-in-divisions = { $metric } in den Gruppentabellen anzeigen
show-in-comparison = { $metric } im Vergleich anzeigen
metric-needed-by = benötigt für { $needed_by }
metric-needed-across = benötigt für den Vergleich der Gruppen: { $across }
metric-needed-by-and-across = benötigt für { $needed_by }; für den Vergleich der Gruppen: { $across }
add-metric = Kennzahl hinzufügen
metric-provided-by = Berechnet durch
metric-unused = nirgends angezeigt und nicht verwendet
shown-ranked-in-divisions = angezeigt, da die Tabelle danach gereiht ist
shown-ranked-in-comparison = angezeigt, da die verglichenen Zeilen danach gereiht sind
shown-calculated-from = angezeigt, da { $metric } daraus berechnet wird
columns-also-shows = Zeigt auch
columns-hides = Blendet aus
columns-compared-also-shows = Vergleich zeigt auch
columns-compared-hides = Vergleich blendet aus
yes = ja
no = nein
edit-phase = Phase bearbeiten
edit-phase-title = Die Phase bearbeiten
edit-phase-description = Die bisher gemeldeten Ergebnisse bleiben. Eine Änderung, die nicht zu ihnen passt, wird abgelehnt.
save-changes = Änderungen speichern
cancel = Abbrechen

discard-changes-title = Änderungen verwerfen?
discard-changes-description = Was im Formular geändert wurde, geht verloren.
discard-changes = Änderungen verwerfen
keep-editing = Weiter bearbeiten
unsaved-changes-title = Änderungen speichern?
unsaved-changes-description = Die Phasen wurden geändert. Was nicht gespeichert wird, geht verloren.
unsaved-changes-conflict = Die Phasen lassen sich noch nicht speichern, da einige ihrer Einstellungen nicht passen. Bearbeite sie weiter oder verwirf die Änderungen.

## After the start

phase-not-started = nicht begonnen:
phase-running = läuft:
phase-done = beendet:
start-phase = { $phase } starten
phase-finished = { $phase } ist beendet
tie-at-cut-title = Mit einem Gleichstand starten, den das Los entscheidet?
tie-at-cut-description = Um ihn anders zu entscheiden, brich ab und füge der Wertung der Phase zuerst ein Kriterium hinzu.
start-anyway = Trotzdem starten
may-end-early = So viele Runden für so wenige Teilnehmer: Vor der letzten Runde ist vielleicht keine Auslosung mehr möglich, und die Phase endet dann vorzeitig.
may-end-early-title = Mit so wenigen Teilnehmern starten?
may-end-early-phases = { $phases }:
may-end-early-later = Die Zahl der Runden lässt sich noch ändern, während die Phase läuft.
change-rounds-or-format = Runden oder Format ändern
ranking = Rangliste
ranking-provisional = Vorläufig: nicht jede Phase ist beendet.
ranking-phase-waits = { $phase }: { $why }
place = Platz
phase-reached = Erreichte Phase
cut-by-place = { $count ->
    [one] Platz { $from } kommt
   *[other] Plätze { $from }–{ $through } kommen
} weiter in { $phase }
cut-compared = Platz { $place } kommt nach jetzigem Stand weiter in { $phase }, im Vergleich der Gruppen
cut-comparison = Kommen nach jetzigem Stand weiter in { $phase }
cut-compared-final = Platz { $place } kommt weiter in { $phase }, im Vergleich der Gruppen
cut-comparison-final = Kommen weiter in { $phase }
cut-below-by-lot = { $names }: gleichauf, durch das Los unter der Linie

matches = Spiele
ready-count = { $count } bereit
matches-of = Phase
all-phases = Alle Phasen
playing-heading = Laufend ({ $count })
playing-now = läuft
playing-since = seit { $time }
courts = Plätze und Tische
courts-description = Wo gespielt wird, und in welcher Reihenfolge.
how-matches-are-played = So wird gespielt
one-after-another = Ein Spiel nach dem anderen
one-after-another-hint = Das dringendste Spiel zuerst. Sind Plätze oder Tische eingetragen, lässt sich ein Spiel zu einem freien schicken.
round-at-once = Eine Runde gleichzeitig, nach Brettern
round-at-once-hint = Wie beim Schach: Jedes Spiel einer Runde hat ein Brett, das erste Brett 1. Eingetragene Plätze oder Tische geben den Brettern der Reihe nach ihre Namen.
board = Brett { $number }
court-name = Name
court-count = Anzahl
court-hint = z. B. „Platz“ und 6 für Platz 1 bis Platz 6. Ohne Anzahl einer mit genau diesem Namen, z. B. „Centre-Court“.
add-courts = Hinzufügen
remove-court = { $place } entfernen
send-match = Spiel { $number } zu { $place } schicken
send-match-title = Spiel { $number } schicken zu
send-match-elsewhere = Schicken: Spiel { $number } zu einem anderen Platz oder Tisch
move-match = Verlegen: Spiel { $number } von { $place }
move-short = Verlegen…
start-match = Starten: Spiel { $number }
start-match-short = Starten
take-back-start = Start zurücknehmen
take-back-start-of = Zurücknehmen: Start von Spiel { $number }
take-back-start-short = Zurücknehmen
no-court-free = Kein anderer Platz oder Tisch ist frei.
announce-added-court = { $place } ist hinzugefügt.
announce-added-courts = { $first } bis { $last } sind hinzugefügt.
announce-removed-court = { $place } ist entfernt.
announce-round-at-once = Eine Runde wird gleichzeitig gespielt, nach Brettern.
announce-one-after-another = Ein Spiel wird nach dem anderen gespielt.
announce-sent-match = Spiel { $number }: { $place }.
announce-started-match = Spiel { $number } ist gestartet.
announce-took-back-start = Der Start von Spiel { $number } ist zurückgenommen.
upcoming-heading = { $count ->
        [0] Anstehend (0)
       *[other] Anstehend ({ $count }) · { $ready } bereit
    }
nothing-upcoming = Alle offenen Spiele laufen bereits.
nothing-to-play = Kein Spiel ist mehr offen.
show-more = Mehr anzeigen
players-playing = { $count ->
        [one] spielt gerade: { $players }
       *[other] spielen gerade: { $players }
    }
player-in-match = { $player } (Spiel { $number })
waits-for = { $count ->
        [one] nach Spiel { $numbers }
       *[other] nach den Spielen { $numbers }
    }
to-come-winner = Sieger von Spiel { $number }
to-come-loser = Verlierer von Spiel { $number }
matches-left-for = { $most ->
        [yes] noch bis zu { $count } Spiele für { $team }
       *[no] noch { $count } Spiele für { $team }
    }
matches-left-each = { $most ->
        [yes] noch je bis zu { $count } Spiele
       *[no] noch je { $count } Spiele
    }
rounds = Runden
players = Spieler
who-plays = Wer spielt
rating = Wertungszahl
group = Gruppe
plays = spielt
has-bye = Freilos
waits = wartet
no-more-matches = keine Spiele mehr
players-under-entrants = Namen und Wertungszahlen werden geändert unter
joined-late = Später dazugekommen
nobody-joined-late = Niemand ist später dazugekommen.
late-entrants-under-entrants = Wer spät kommt, wird hinzugefügt unter
missed-rounds = { $rounds } verpasst, als { $kind }
round = Runde { $round }
round-of = Runde { $round } von { $last }
round-with-open = { $round } ({ $open } offen)
previous-round = Vorherige Runde
next-round = Nächste Runde
pair-round = Runde { $round } auslosen
pair-round-in = Runde { $round } in { $division } auslosen
pair-round-without = Ausgelost ohne die Abwesenden: { $teams }.
# $teams: the teams withdrawn by the round, separated by commas
pair-round-without-withdrawn = Ausgelost ohne die Zurückgezogenen: { $teams }.
unpair-round = Auslosung von Runde { $round } zurücknehmen
unpair-round-in = Auslosung von Runde { $round } in { $division } zurücknehmen
round-menu = Runde
round-menu-label = Runde: weitere Aktionen
round-menu-label-in = Runde { $round } von { $division }: weitere Aktionen
# the state of a round in the card of a group
round-finished = beendet
round-playing = läuft
change-matches = Spiele ändern
change-matches-in = Spiele von { $division } ändern
change-matches-title = Die Spiele von Runde { $round } ändern
change-matches-description = Je zwei Teams tauschen: Jedes nimmt den Platz des anderen ein, in einem Spiel, auf einer Seite oder mit einem Freilos. Spiele mit Ergebnis bleiben, wie sie sind.
swap-team = Team
swap-with = Tauschen mit
swap = Tauschen
swap-same = wähle zwei verschiedene Teams
swap-not-taken = diese zwei Teams können ihre Plätze nicht tauschen
swapped = { $a } und { $b } getauscht.
rematch = { $a } und { $b } treffen auch in { $count ->
    [one] Runde
   *[other] den Runden
 } { $rounds } aufeinander.
catch-up-of = Nachholspiel: { $match }
announce-changed-round = Die Spiele von Runde { $round } sind geändert.
announce-changed-round-in = Die Spiele von Runde { $round } von { $division } sind geändert.
match = Spiel
versus = gegen
points-before = { $points ->
    [one] { $points } Punkt vor der Runde
   *[other] { $points } Punkte vor der Runde
}
wins = { $team } gewinnt
wins-short = Gewinnt
draw = Unentschieden
draw-of = { $a } – { $b }: Unentschieden
won = { $team } hat gewonnen
double-forfeit = Beide nicht angetreten
won-by-forfeit = { $team } hat kampflos gewonnen
# a result and the scores it was reported with, the winner's first; $result: what `won` or `draw` say
result-with-scores = { $result }, { $scores }
reopen-match = Spiel { $number } wieder öffnen
open-result = Ergebnis eintragen
open-result-of = Ergebnis eintragen: Spiel { $number }
other-result-of = Anderes Ergebnis: Spiel { $number }
forfeit = Kampflos
forfeit-none = Nein, gespielt
forfeit-by = { $team } nicht angetreten
forfeit-both = Beide nicht angetreten
edit-result-of = Ergebnis ändern: Spiel { $number }
save-result = Speichern
keep-matches = Spiele behalten
keep-matches-hint = Mit „Spiele behalten“ ändert sich nur dieses Ergebnis: alles danach bleibt, wie es ist, und der Stand zählt das eingegebene Ergebnis.
pair-again = Neu auslosen
start-again = Neu beginnen
result-details = Details
result-details-of = Details zum Ergebnis von Spiel { $number }
report-match = Spiel { $number } melden
quick-value-of = { $value } von { $team }, Spiel { $number }
quick-value-of-in = { $value } von { $team } in { $part }, Spiel { $number }
result-title = Ergebnis von Spiel { $number }
result-description = { $a } gegen { $b }. Jeder Wert wird genommen, wie er eingetragen ist; was nach einem Tippfehler aussieht, wird angemerkt.
part-numbered = { $name } { $number }
value-of = { $value } von { $team }
value-of-in = { $value } von { $team } in { $part }
result-of = Ergebnis: { $part }
result-as-entered = Wie eingetragen: { $result }
result-open = Noch nicht entschieden
result-details-description = { $a } gegen { $b }, wie gemeldet.
result-column = Ergebnis
part-warning = { $part }: { $warning }
reported-value = { $value }: { $a } { $score } { $b }
close = Schließen
result-is = { $part }: { $result }
result-with-parts-won = { $result } ({ $won })
result-override = Ergebnis abweichend festlegen
result-follow-values = Ergebnis wie eingetragen übernehmen
bye = Freilos: { $team }
bye-in-stage = Freilos: { $team } ({ $stage })
bye-absent = Abwesend: { $team }
# a team withdrawn by a round
bye-withdrawn = Zurückgezogen: { $team }
bye-asked-for = { $team }: { $kind }
decided-by-absence = Abwesend
decided-by-withdrawal = Zurückgezogen
standings = Tabelle
rank = Platz
played = Spiele
cross-table = Kreuztabelle
cross-table-total = Punkte
cross-table-byes = Freilose
cross-table-self = dieselben
cross-table-no-match = kein Spiel
cross-table-open = noch zu spielen
outcome-win = gewonnen
outcome-draw = unentschieden
outcome-loss = verloren
outcome-win-forfeit = kampflos gewonnen
outcome-loss-forfeit = kampflos verloren
outcome-with-score = { $outcome }, { $score }
outcome-with-points = { $outcome }, { $points ->
        [one] { $points } Punkt
       *[other] { $points } Punkte
    }
bracket = Turnierbaum
bracket-winners = Gewinnerseite
bracket-losers = Verliererseite
bracket-grand-final = Großes Finale
bracket-sheet-rounds = { $first } bis { $last }
bracket-sheet-number = { $number } von { $count }
bracket-report-hint = Der Name der Seite, die gewonnen hat, trägt das Ergebnis ein, wenn er gewählt wird.
bracket-enter-hint = Ein Spiel zu wählen öffnet sein Ergebnis zum Eintragen.
bracket-bye = Freilos
winner-of-match = Sieger von { $number }
loser-of-match = Verlierer von { $number }
if-needed = falls nötig
bracket-not-needed = nicht nötig
type-results = Ergebnisse eintippen
enter-result = Ergebnis eingeben
type-a-result = Ergebnis eintippen, z. B. 3 1
# the key that focuses the entry of results, shown in it
result-entry-shortcut = / drücken, um ein Ergebnis einzutippen
typing-results = das Eintippen von Ergebnissen
enter-result-hint = Tippe die Nummer des Spiels, dann 1, wenn die linke Seite gewonnen hat{ $draws ->
        [yes] , X für ein Unentschieden
       *[no] {""}
    } oder 2, wenn die rechte Seite gewonnen hat, z. B. „3 1“. Oder tippe einen Teil des Namens des Siegers, bei mehreren Treffern mit der Nummer des Spiels{ $draws ->
        [yes] {" "}und X für ein Unentschieden, z. B. „ali“, „ali 5“ oder „ali X“.
       *[no] , z. B. „ali“ oder „ali 5“.
    } Wo alle Runden auf einmal angesetzt sind, wie bei Jeder gegen jeden, passt ein Name auf mehrere Spiele; die bereiten stehen zuerst.
enter-scores-hint = Spielstände folgen der Nummer, der der linken Seite zuerst, oder dem Namen, der des Siegers zuerst, z. B. „3 21-17 19-21“ oder „ali 21-17“.
result-entry-preview = Meldet Spiel { $number }: { $result }.
entry-found = Spiele zu „{ $text }“
entry-nothing-found = Kein Spiel passt zu „{ $text }“.
report = Melden

## What was done, as the page announces it

announce-reported = Spiel { $number }: { $result }.
announce-new-matches = { $count ->
        [one] Ein weiteres Spiel ist angesetzt.
       *[other] { $count } weitere Spiele sind angesetzt.
    }
announce-reaches = { $team } kommt weiter: { $stage }.
announce-plays-next = { $team } spielt als Nächstes: { $stage }.
announce-moves-on = { $team } kommt weiter.
announce-drops = { $team } fällt auf die Verliererseite.
announce-out = { $team } scheidet aus.
announce-finishes = { $team } belegt Platz { $place }.
announce-finishes-in = { $team } belegt Platz { $place } in { $whole }.
announce-round-finished = Runde { $round } ist beendet.
announce-round-finished-in = Runde { $round } in { $division } ist beendet.
announce-round-finished-to-pair = Runde { $round } ist beendet: Runde { $next } auslosen.
announce-round-finished-to-pair-in = Runde { $round } in { $division } ist beendet: Runde { $next } auslosen.
announce-division-finished = { $division } ist beendet.
announce-phase-won = { $count ->
        [one] { $winners } gewinnt { $phase }.
       *[other] { $winners } teilen sich Platz eins in { $phase }.
    }
announce-all-finished = Jedes Spiel hat ein Ergebnis.
announce-winners = { $winners }.
announce-reopened = Spiel { $number } ist wieder offen.
announce-edited = Spiel { $number } korrigiert: { $result }.
announce-unscheduled = { $count ->
        [one] Das wegen seines Ergebnisses angesetzte Spiel entfällt.
       *[other] Die { $count } wegen seines Ergebnisses angesetzten Spiele entfallen.
    }
announce-undone = Rückgängig gemacht: { $action }.
announce-redone = Wiederhergestellt: { $action }.
announce-added-entrant = { $name } hinzugefügt.
announce-added-entrants = { $count } Teilnehmer hinzugefügt.
announce-removed-entrant = { $name } entfernt.
announce-renamed-entrant = { $name } in { $new_name } umbenannt.
announce-added-phase = Die Phase ist hinzugefügt.
announce-saved-phases = { $count ->
        [0] Die Phasen sind entfernt.
        [one] Die Phase ist gespeichert.
       *[other] Die { $count } Phasen sind gespeichert.
    }
announce-edited-phase = Die Phase ist geändert.
announce-removed-phase = Die Phase ist entfernt.
announce-unstarted = Der Start ist rückgängig gemacht: Das Turnier ist wieder in der Vorbereitung.
announce-unstarted-phase = Der Start von { $phase } ist rückgängig gemacht.
announce-phase-finished = Jedes Spiel der Phase hat ein Ergebnis.
announce-round-to-pair = Runde { $round } kann jetzt ausgelost werden.
announce-paired = Runde { $round } ist ausgelost: { $count ->
        [one] ein Spiel
       *[other] { $count } Spiele
    } zu spielen.
announce-paired-in = Runde { $round } in { $division } ist ausgelost: { $count ->
        [one] ein Spiel
       *[other] { $count } Spiele
    } zu spielen.
no-pairing = Für Runde { $round } passt keine Auslosung, also werden keine weiteren Runden gespielt.
announce-unpaired = Die Auslosung von Runde { $round } ist zurückgenommen; die Runde ist neu auszulosen.
announce-unpaired-in = Die Auslosung von Runde { $round } in { $division } ist zurückgenommen; die Runde ist neu auszulosen.
announce-started-phase = { $count ->
        [0] { $phase } gestartet.
        [one] { $phase } gestartet: ein Spiel zu spielen.
       *[other] { $phase } gestartet: { $count } Spiele zu spielen.
    }
announce-pair-first-round = Für die ersten Spiele ist Runde 1 auszulosen.
announce-results-stay = { $count ->
        [one] Das gemeldete Ergebnis bleibt.
       *[other] Die { $count } gemeldeten Ergebnisse bleiben.
    }
announce-started = { $count ->
        [0] Gestartet.
        [one] Gestartet: ein Spiel zu spielen.
       *[other] Gestartet: { $count } Spiele zu spielen.
    }
action-add-entrant = Hinzufügen von { $name }
action-add-entrants = Hinzufügen von { $count } Teilnehmern
action-remove-entrant = Entfernen von { $name }
action-add-phase = Hinzufügen von { $phase }
action-add-phases = Hinzufügen von { $count } Phasen
action-edit-phase = Bearbeiten von { $phase }
action-change-phases = Ändern der Phasen
action-remove-phase = Entfernen von { $phase }
action-start-phase = Start von { $phase }
action-start = Start
action-unstart = Rückgängigmachen des Starts
action-unstart-phase = Rückgängigmachen des Starts von { $phase }
action-unstart-removed-phase = Rückgängigmachen des Starts einer Phase
action-report = Ergebnis von Spiel { $number } ({ $result })
action-reopen = { $number ->
        [0] Wiederöffnen eines Spiels
       *[other] Wiederöffnen von Spiel { $number }
    }
action-edit-result = { $number ->
        [0] Korrigieren eines Spiels
       *[other] Korrigieren von Spiel { $number } ({ $result })
    }


## Absences

absences = Abwesenheiten
absences-description = Wer Runden verpasst, verliert seine Spiele dieser Runden ohne Ergebnis kampflos; eine ohne ihn ausgeloste Runde gibt ihm das beantragte Freilos.
no-absences = Niemand ist als abwesend eingetragen.
absent-entrant = Teilnehmer
absent-from = Erste Runde
absent-until = Letzte Runde
absent-until-hint = leer: bis zum Ende
absent-as = Als
absence-kind-full-point-bye = Freilos mit vollem Punkt
absence-kind-half-point-bye = Freilos mit halbem Punkt
absence-kind-zero-point-bye = Freilos ohne Punkt
absence-kind-absent = abwesend
mark-absent = Als abwesend eintragen
mark-entrant-absent = Als abwesend eintragen: { $name }
absent-phase = Phase
absent-in = abwesend in { $phase }: { $rounds }, { $kind }
absence-round-not-taken = eine Runde ist eine Zahl ab 1
absence-round = Runde { $from }
absence-rounds = Runden { $from }–{ $until }
absence-rounds-on = ab Runde { $from }
absence-of = { $name }: { $rounds }, { $kind }
absence-last-round-of = Letzte Runde der Abwesenheit von { $name }
change-absence = Letzte Runde ändern
change-absence-of = Letzte Runde ändern: Abwesenheit von { $name }
take-back-absence = Zurücknehmen
take-back-absence-of = Die Abwesenheit von { $name } zurücknehmen
announce-marked-absent = Als abwesend eingetragen: { $absence }.
announce-took-back-absence = Die Abwesenheit von { $name } ist zurückgenommen.
announce-changed-absence = Abwesenheit geändert: { $absence }.
action-mark-absent = Eintragen von { $name } als abwesend ({ $rounds })
action-take-back-absence = Zurücknehmen der Abwesenheit von { $name }
action-change-absence = Ändern der Abwesenheit von { $name } ({ $rounds })
withdrawn = zurückgezogen
withdraw = Zurückziehen
withdraw-entrant = { $name } zurückziehen
reinstate = Zurücknehmen
reinstate-entrant = Den Rückzug von { $name } zurücknehmen
announce-withdrew = { $name } ist zurückgezogen.
announce-reinstated = Der Rückzug von { $name } ist zurückgenommen.
action-withdraw = Zurückziehen von { $name }
action-reinstate = Zurücknehmen des Rückzugs von { $name }

## Late entrants

late-entrant = Nachzügler
late-entrant-description = Wer nach dem Beginn kommt, kommt in die Gruppe, die die Auslosung ihm gibt. Wo die Runden einzeln ausgelost werden, spielt er ab der nächsten ausgelosten Runde mit, und die zuvor ausgelosten Runden zählen für ihn wie unten gewählt; im Rundenturnier spielt er gegen alle, in die Runden eingepasst; bei zufälligen Runden spielt er jede Runde, die er kann, und verpasst nur laufende Runden.
late-entrant-name = Name
late-entrant-rating = Wertungszahl
late-entrant-rating-hint = optional: ordnet ihn unter die anderen ein, für seine Gruppe und seinen Platz in der Auslosung
late-entrant-missed = Verpasste Runden als
add-late-entrant = Hinzufügen
add-a-late-entrant = Nachzügler hinzufügen
late-entrant-phase = Spielt in
# next to the number of a match an entrant joining late plays besides the match of its round
catch-up = Nachholspiel
announce-joined-late = { $name } kommt als Nachzügler dazu.
# $division: the heading of the group they joined, e.g. Group B
announce-joined-late-in = { $name } kommt als Nachzügler dazu, in { $division }.
action-add-late-entrant = Hinzufügen des Nachzüglers { $name }
action-pair-round = Auslosen von Runde { $round }
action-unpair-round = Zurücknehmen der Auslosung von Runde { $round }
action-change-round = Ändern der Spiele von Runde { $round }
action-set-places = Ändern der Plätze und Tische
action-send-match = { $number ->
        [0] Schicken eines Spiels zu { $place }
       *[other] Schicken von Spiel { $number } zu { $place }
    }
action-start-match = { $number ->
        [0] Starten eines Spiels
       *[other] Starten von Spiel { $number }
    }
action-take-back-start = { $number ->
        [0] Zurücknehmen des Starts eines Spiels
       *[other] Zurücknehmen des Starts von Spiel { $number }
    }
## Names

no-name = (ohne Namen)
team-separator = {" & "}
list-separator = {", "}
winners = { $count ->
        [one] Sieger: { $winners }
       *[other] geteilter erster Platz: { $winners }
    }

## Divisions of a phase

division-group = Gruppe { $letter }
division-of-format = { $format } { $letter }
division = Gruppe
all-divisions = Alle
divisions-shown = Gezeigte Gruppen
compared-heading = Platz { $rank } im Vergleich der Gruppen
compared-hint = Derselbe Platz aller Gruppen wird durch den Vergleich der Gruppen gereiht, zuletzt durch das Los.
skip-to-content = Zum Inhalt springen
skip-to-new-entrant = Zum neuen Teilnehmer springen
phase-not-started-yet = { $phase } (noch nicht begonnen)
goes-on-to = Weiter in
copy = Kopieren
copy-table = { $table } als Text kopieren
announce-copied = Als Text kopiert, zum Einfügen in eine Tabellenkalkulation oder eine Nachricht.
announce-created = Turnier „{ $name }“ erstellt.
announce-imported = Als neues Turnier „{ $name }“ importiert.
