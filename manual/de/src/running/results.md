# Ergebnisse eintragen

*Spiele* listet die Spiele, die als Nächstes zu spielen sind, und jede Phase ihre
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

## Ein Spiel starten

*Starten* in der Zeile eines Spiels sagt, dass es läuft: *Spiele* führt es
zuerst auf, unter *Laufend* und mit der Zeit, zu der es begonnen hat, und die
anderen Spiele der Beteiligten können erst beginnen, wenn es ein Ergebnis hat. Das Starten ist freiwillig; ein Ergebnis
lässt sich für jedes Spiel melden.

Wurde ein Spiel versehentlich gestartet oder abgebrochen, ist es nach
*Zurücknehmen* in seiner Zeile wieder offen. Bis dahin lässt sich nichts ändern,
wovon das Spiel abhängt: Etwa die Auslosung seiner Runde lässt sich nicht
zurücknehmen und das Ergebnis nicht wieder öffnen, das entschieden hat, wer es
spielt. Tournamo nennt dann die Spiele, deren Start zuerst zurückzunehmen ist.

## Plätze und Tische

Wo auf einigen Plätzen, Tischen oder Brettern gespielt wird, behält Tournamo im
Blick, was wo läuft. Unter *Plätze und Tische*, vor dem Start auf der Seite *Wie
gespielt wird*, danach in der Überschrift von *Spiele*, trägst du sie ein: einen
Namen und die Anzahl, z. B. `Platz` und 6 für Platz 1 bis Platz 6, oder nur einen
Namen, z. B. `Centre-Court`. Der Papierkorb daneben entfernt einen, z. B. wenn
ein Platz früher schließt; ein Spiel darauf bleibt dort, bis es ein Ergebnis hat.

Ein Spiel wird dann gestartet, indem du es auf einen Platz schickst, in den zwei
Listen von *Spiele*:

- **Laufend**: die Spiele auf einem Platz, und seit wann. Ihre Ergebnisse werden
  dort wie überall gemeldet; mit dem Ergebnis ist der Platz wieder frei.
  *Verlegen…* schickt ein Spiel auf einen anderen Platz oder nimmt seinen Start
  zurück.
- **Anstehend**: die Spiele, die als Nächstes zu spielen sind, die dringendsten
  zuerst. Der Knopf mit dem Pfeil, z. B. *→ Platz 2*, schickt das Spiel auf den
  ersten freien Platz, der daneben auf jeden anderen freien. Er ist blasser, wo
  ein anderes Spiel zuerst gespielt werden sollte. Diese Knöpfe gibt es nicht,
  solange alle Plätze belegt sind, und nicht bei einem Spiel, von dem jemand noch
  spielt oder eine Seite noch nicht feststeht.

Auch die *Runden* einer Phase und ihr *Turnierbaum* nennen den Platz eines
laufenden Spiels. *Rückgängig* nimmt auch das Schicken eines Spiels zurück, und
ein wieder geöffnetes Spiel ist wieder auf seinem Platz, auch wenn dort
inzwischen ein anderes läuft; dann verlegst du eines von beiden.

## Eine Runde gleichzeitig, nach Brettern

Beim Schach, beim Bridge oder bei einem Quiz beginnen alle Spiele einer Runde
gleichzeitig, jedes an seinem Brett oder Tisch. Wähle dafür unter *Plätze und
Tische* die Einstellung *Eine Runde gleichzeitig, nach Brettern*, vor dem Start
oder später:

- Jedes Spiel zeigt sein Brett, das erste *Brett 1*; im [Holländischen
  System](../reference/formats/dutch.md) ist das die Spitzenpaarung. Mit der
  kleineren Nummer daneben, z. B. *Spiel 17*, tippst du ein Ergebnis ein. Auch
  die *Runden* einer Phase nennen die Bretter.
- *Spiele* ordnet die anstehenden Spiele nach Runde und Brett statt nach
  Dringlichkeit.
- Nichts muss gestartet werden, also gibt es kein *Starten*. Ein vorher
  gestartetes Spiel *läuft* weiter, bis es ein Ergebnis hat oder *Zurücknehmen*
  in seiner Zeile den Start zurücknimmt.
- Jede Gruppe hat eigene Bretter, die sie die ganze Phase behält, z. B. Gruppe A
  die Bretter 1 bis 4 und Gruppe B die Bretter 5 bis 8.

Eingetragene Plätze oder Tische geben den Brettern der Reihe nach ihre Namen. Mit
*Ein Spiel nach dem anderen* geht es zurück; ein vorher gestartetes Spiel läuft
dann wieder auf seinem Platz.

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
verlangst: *Runde N auslosen* über den Spielen, die als Nächstes zu spielen sind, und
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
*Runden* der Phase (bei Gruppen das *…* der Karte der Gruppe), nimmt die
Auslosung zurück, solange kein Spiel der Runde ein Ergebnis hat oder läuft, z. B.
um jemanden, der inzwischen gegangen ist, als abwesend einzutragen; danach wird die Runde neu ausgelost. Ein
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
