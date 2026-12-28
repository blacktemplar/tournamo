# Monster-DYP

„Draw your partner“, wie im Tischfußball: Jede Runde werden die Teilnehmer zu
Zweierteams gelost, und jedes Team spielt gegen ein anderes gelostes Team. Jeder
wird für sich gewertet und bekommt das Ergebnis jedes Spiels seines Teams.

Ist die Zahl der Teilnehmer kein Vielfaches von vier, setzen die übrigen die
Runde mit einem Freilos aus. Sie werden immer aus denen gelost, die die wenigsten
Runden ausgesetzt haben, sodass sich die Zahlen der gespielten Spiele höchstens
um eins unterscheiden, und niemand setzt zwei Runden hintereinander aus, wenn
stattdessen jemand anders mit ebenso wenigen Freilosen aussetzen kann. Ein
Monster-DYP braucht mindestens vier Teilnehmer.

Die Auslosung ist zufällig, vermeidet aber, zwei Teilnehmer öfter zu einem Team
zu machen als *Runden mit demselben Partner* und zwei öfter gegeneinander spielen
zu lassen als *Runden gegen denselben Gegner*, soweit sie einen Weg dafür findet.

## Zwei Arten zu losen

- **Alle Runden zu Beginn** (die Vorgabe): Jede Runde wird gelost, wenn die
  Phase beginnt.
- **Gegner nach Punkten**, wie im Schweizer System: Jede Runde wird gelost,
  wenn du es verlangst (*Runde 1 auslosen*, und jede nächste, sobald jedes
  Spiel der Runde davor ein Ergebnis hat, siehe
  [Eine Runde auslosen](../../running/results.md#eine-runde-auslosen)), und Teams spielen gegen Teams mit gleich vielen
  Punkten zusammen, soweit die Grenzen für Gegner es zulassen; von denen mit
  gleich vielen Freilosen, die nicht schon die Runde davor ausgesetzt haben,
  setzen die mit den wenigsten Punkten aus. Ab Runde 2 stehen in den Listen der
  Spiele hinter den Namen eines Teams die Punkte, die es vor der Runde zusammen
  hatte.

## Die Tabelle

Vorgeschlagen: **mehr Punkte**, dann
[der Spielstand](../match-formats.md#der-spielstand-in-der-tabelle), falls einer
eingetragen wird, mit den Siegen, Unentschieden und Niederlagen.
Aussetzen bringt standardmäßig so viel wie ein Sieg, die gespielten Spiele
brauchen also keine Feinwertung.

Um Gleichstände weiter aufzulösen, nimm die
[höhere Buchholz-Wertung](../criteria.md#höhere-buchholz-wertung) dazu: Sie zählt
die Punkte der Gegner abzüglich derer der Partner, bevorzugt also die mit den
schwereren Spielen. Nach wenigen Runden sagt sie wenig: Sie ist nur etwas besser
als das Los.

## Einstellungen

{{#include ../../generated/settings/tournament_engine-monster_dyp.md}}

## Abwesenheiten, Rückzüge und Nachzügler

**Abwesenheiten:** Nach Punkten: Die noch nicht gelosten Runden werden ohne ihn gelost, mit dem beantragten Freilos. Zu Beginn gelost: Sein Team verliert kampflos.

Nach Punkten gelost, wird eine noch nicht geloste Runde ohne den Abwesenden
gelost, und er bekommt das beantragte Freilos: so viel wert wie ein Sieg, ein
Unentschieden oder nichts, oder abwesend. Sind weniger als vier da, setzen alle
Anwesenden die Runde aus. Zu Beginn gelost, lässt er sich nicht
herausnehmen: Sein Team verliert die Spiele dieser Runden kampflos, sein Partner
mit ihm.

**Rückzüge:** Nach Punkten: Die Runden danach werden ohne ihn gelost. Zu Beginn gelost: Sein Team verliert die restlichen Spiele kampflos.

**Nachzügler:** Nach Punkten: Spielt ab der nächsten gelosten Runde mit, die Runden davor zählen wie gewählt. Zu Beginn gelost: nicht möglich.

Nach Punkten gelost, spielt ein Nachzügler ab der nächsten gelosten Runde mit,
und die zuvor gelosten Runden zählen für ihn als abwesend oder als das gewählte
Freilos. Ein Nachzügler, der vor *Runde auslosen* hinzugefügt wird, spielt die
Runde schon mit.
Zu Beginn gelost, lassen die Runden keinen Platz, und kein Nachzügler kann
dazukommen.

## Ein Ergebnis korrigieren

Jedes Ergebnis lässt sich an Ort und Stelle korrigieren (*Spiele
behalten*): Geloste Runden bleiben, wie sie sind, auch nach Punkten gelost.
