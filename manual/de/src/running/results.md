# Ergebnisse eintragen

*Spiele* listet die Spiele, die jetzt zu spielen sind, und jede Phase ihre
Spiele Runde für Runde unter *Runden* (siehe [Was eine Phase zeigt](views.md)).
Ein Ergebnis lässt sich auf mehrere Arten melden:

- **In der Zeile des Spiels**: die Seite wählen, die gewonnen hat, oder
  *Unentschieden*, wo das Format Unentschieden zulässt. Ein Spielformat mit
  Spielstand (z. B. Sätzen) hat die Felder dafür gleich dort.
- **Eingetippt**: im Feld über den Spielen (`/` führt dorthin; auf einem
  Handy zuerst *Ergebnisse eintippen* öffnen) die Nummer des Spiels und
  die Seite des Siegers tippen, `3 1` für die linke Seite von Spiel 3, `3 2` für
  die rechte, `3 x` für ein Unentschieden; oder einen Teil des Namens des
  Siegers, z. B. `ali`, mit der Nummer des Spiels, wo der Name auf mehrere passt
  (`ali 5`): bei Jeder gegen jeden, das alle Runden auf einmal ansetzt, passt er
  auf ein Spiel jeder Runde, die Nummer ist also nötig; die bereiten Spiele
  stehen zuerst. Spielstände folgen, nach einer Nummer der der linken Seite zuerst,
  nach einem Namen der des Siegers zuerst: `3 21-17 19-21`, `ali 21-17`. Unter
  dem Feld sagt Tournamo, welches Spiel es wie melden würde, bevor du bestätigst.
- **Im Turnierbaum** eines K.-o.-Systems: den Sieger wählen; wo das
  Spielformat Spielstände einträgt, öffnet das Spiel zu wählen den Dialog.
- **Im Dialog** (*Ergebnis eintragen*, *Details* neben den Feldern eines
  Spielstands, oder *…* neben den Schaltflächen eines Spiels): jeder Wert des
  Spielformats, und ob eine Seite nicht angetreten ist (*Kampflos*).

Die Tabelle folgt jedem Ergebnis. Danach sagt Tournamo, was das Ergebnis bewirkt
hat: im K.-o.-System, wer in welche Runde weiterkommt, wer auf die Verliererseite
fällt und wer ausscheidet, oder wer nach einem Spiel, das darüber entscheidet
(Finale, Spiel um Platz drei), Platz 2, 3 oder 4 belegt; hat eine Runde oder
Gruppe jedes Ergebnis, dass sie beendet ist, und welche Runde als Nächstes
auszulosen ist, wo die Phase jede Runde auf Anfrage auslost; ist die Phase
beendet, wer sie gewonnen hat.

## Spielstände und was sie entscheiden

Ein [Spielformat](../reference/match-formats.md) mit Spielstand schlägt das
Ergebnis daraus vor: die Seite mit mehr Punkten oder mehr gewonnenen Sätzen. Ein
Spielstand, der nach einem Tippfehler aussieht (z. B. 25:3 in einem Satz auf 21),
wird angemerkt, aber wie eingetragen übernommen, denn es entscheidet die
Spielleitung. Im Dialog legt *Ergebnis abweichend festlegen* ein anderes
Ergebnis fest als das, das der Spielstand nahelegt, z. B. ein Spiel, das der
Seite zugesprochen wird, die auf dem Platz verloren hat. Im K.-o.-System, das
kein Unentschieden kennt, entscheidet ein Gleichstand nichts: Leg dort den Sieger
fest, z. B. den des Elfmeterschießens, oder tippe ihn nach dem Spielstand ein,
z. B. `3 2-2 1`.

## Kampflose Spiele

Eine Seite, die nicht antritt, verliert kampflos: im Dialog unter *Kampflos*
wählen, wer nicht angetreten ist, oder *Beide nicht angetreten*, wo beide Seiten
verlieren. Ein kampfloser Sieg zählt als Sieg, eine kampflose Niederlage als
Niederlage, mit den Punkten, die die [Punkte](../reference/metrics.md#punkte)
vorsehen; die Bilanzen von Punkten oder Sätzen lassen ein kampfloses Spiel aus,
da nichts gespielt wurde. Ist eine Seite in einer Runde
[abwesend](absences.md), trägt Tournamo ihre kampflosen Spiele selbst ein.

## Eine Runde auslosen

Ein Schweizer System (das [Holländische System](../reference/formats/dutch.md),
ein [Monster DYP](../reference/formats/monster-dyp.md) nach Punkten) lost jede
Runde nach den Ergebnissen der Runden davor aus, also erst, wenn du es
verlangst: *Runde N auslosen* über den Spielen, die jetzt zu spielen sind, und
unter der Runde davor, sobald jedes Spiel der Runde davor ein Ergebnis hat, und
für Runde 1 gleich nach dem Start. Bis dahin lässt
sich die Runde noch vorbereiten: [Abwesenheiten](absences.md) und beantragte
Freilose, [Rückzüge](withdrawals.md) und [Nachzügler](late-entrants.md) zählen
alle für sie. Die Schaltfläche nennt, wer in der Runde abwesend ist. Hat die
Phase Gruppen, lost jede Gruppe ihre Runden für sich aus. Passt keine Paarung
mehr zu den Regeln, endet die Phase dort, und ihre *Runden* und *Einstellungen*
sagen es. Um danach ein Ergebnis wieder zu öffnen oder weniger Runden
einzustellen, nimm zuerst die Runde ohne Paarung mit *Auslosung von Runde N
zurücknehmen* im Menü der letzten Runde zurück.

*Auslosung von Runde N zurücknehmen*, im Menü *Runde* über den Spielen in den
*Runden* der Phase (bei Gruppen das *…* der Karte der Gruppe), nimmt die Auslosung zurück, solange kein Spiel der Runde ein
Ergebnis hat, z. B. um jemanden, der inzwischen gegangen
ist, als abwesend einzutragen; danach wird die Runde neu ausgelost. Ein
Ergebnis der Runde davor lässt sich erst wieder öffnen, wenn die Runde danach
nicht mehr ausgelost ist, da sie auf ihm beruht;
[ändern](mistakes.md#ein-falsch-eingetragenes-ergebnis) lässt es sich auch so.

## Die Spiele einer Runde ändern

*Spiele ändern*, im selben Menü, ändert die Spiele der gezeigten Runde von
Hand, z. B. damit zwei Mitglieder eines Vereins nicht aufeinandertreffen, oder
um einen Fehler der Auslosung zu beheben: zwei Teams wählen und *Tauschen*,
jedes nimmt den Platz des anderen ein, in einem Spiel, auf einer Seite oder mit
einem Freilos; so oft wie nötig tauschen, dann *Spiele ändern*. Eine Warnung
nennt zwei Teams, die auch in einer anderen Runde, davor oder danach,
aufeinandertreffen, z. B. *Eva und Ann treffen auch in Runde 1 aufeinander*;
ändern lassen sich die Spiele trotzdem. Spiele mit
Ergebnis bleiben, wie sie sind, und spätere Runden werden auf den geänderten
Spielen ausgelost. *Rückgängig* ändert sie zurück. Das geht in Formaten, die
Runde für Runde auslosen oder jede Runde beim Start ansetzen (Schweizer
Systeme, Rundenturniere, zufällige Runden), nicht in einem K.-o.-System, das
seinen Turnierbaum behält.

## Freilose

Bleibt ein Teilnehmer in einer Runde ohne Gegner, z. B. bei einer ungeraden Zahl
von Teilnehmern, hat er ein *Freilos*: Er kommt ohne Spiel weiter und erhält, was
die Phase dafür vorsieht, z. B. die Punkte für ein Freilos. Ein Freilos zählt,
sobald der Teilnehmer jede Runde davor gespielt hat.
