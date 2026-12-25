# Holländisches System

Das Schweizer System der FIDE-Regeln für Schach (C.04.3), wie das
Referenzprogramm bbpPairings es paart: Jede Runde spielen Spieler mit gleich
vielen Punkten gegeneinander, niemand trifft zweimal auf denselben Gegner, und
die Farben wechseln. Seite A eines Spiels, die zuerst genannte, hat Weiß: In den
Listen der Spiele steht vor ihr ein helles Quadrat, vor Schwarz ein dunkles. Ab
Runde 2 stehen hinter dem Namen die Punkte, die ein Spieler vor der Runde hatte.

## Wie die Runden gepaart werden

- **Jede Runde wird gepaart, wenn du es verlangst**: *Runde 1 auslosen* unter
  den Spielen, sobald die Phase begonnen hat, und *Runde 2 auslosen* und so
  weiter, sobald jedes Spiel der Runde davor ein Ergebnis hat (siehe
  [Eine Runde auslosen](../../running/results.md#eine-runde-auslosen)). Bis dahin
  zählen Abwesenheiten, beantragte Freilose und Nachzügler für sie noch.
- **Runde 1** wird in der Reihenfolge gepaart, in der
  die Phase ihre Teilnehmer setzt (nach Wertungszahl, wo sie eine haben): die
  obere Hälfte gegen die untere, der Erste gegen den Ersten der unteren Hälfte
  und so weiter. Die Farben wechseln von Brett zu Brett; der Erste bekommt die
  Farbe von *Weiß für den Ersten der Setzliste* oder eine ausgeloste.
- **Jede weitere Runde** wird nach den Regeln des Holländischen Systems: Die Spieler werden in Punktgruppen gepaart,
  von der höchsten Punktzahl abwärts, so viele wie möglich innerhalb ihrer
  Gruppe, die übrigen rücken in die nächste ab; von den Paarungen, die das
  zulassen, wird die genommen, die die Farben ausgleicht und vermeidet, dass
  dieselben Spieler wieder auf- oder abrücken. Zwei Spieler treffen nie
  zweimal aufeinander, und zwei, die beide dieselbe Farbe bekommen müssen, nur
  in der letzten Runde unter den Führenden.
- **Bei einer ungeraden Zahl von Spielern** bekommt einer das Freilos: aus der
  niedrigsten Punktzahl, die die übrigen paarbar lässt, nie jemand, der schon
  ein Freilos hatte oder ein Spiel kampflos gewonnen hat. Es ist die *Punkte für
  ein Freilos* wert, standardmäßig einen Sieg.
- **Die Farben** eines Paars richten sich danach, was jeder gespielt hat: die
  Farbe, die er seltener hatte, oder die andere als zuletzt; wollen beide
  dieselbe, bekommt sie der, der sie dringender braucht.
- **Für eine Sportart ohne Farben** stellt man die *Rollen der Seiten* der
  Phase auf Nein (eine Experteneinstellung, beim Holländischen System Ja): Dann
  entscheiden die Farben nichts, zwei Spieler können sich treffen, egal was sie
  gespielt haben, und von den Paarungen innerhalb der Punktgruppen wird die
  genommen, bei der die wenigsten Spieler wieder auf- oder abrücken. Die Seiten
  wechseln trotzdem, wie es die Farben täten.
- **Paarung nach Farben** (eine Experteneinstellung) richtet sich nach den
  Rollen der Seiten, wenn sie nicht anders eingestellt ist. Man stellt sie auf
  Nein, wo die Seiten Rollen haben, die nicht abwechseln müssen, etwa eine
  Heimmannschaft, die genannt, aber nicht ausgeglichen wird.

Die Phase endet nach ihren *Runden*. Lässt sich keine Paarung mehr nach den
Regeln finden (etwa bei mehr Runden, als ein kleines Feld ohne Wiederholungen
spielen kann), wird keine weitere Runde gepaart und die Phase endet früher.

## Wie viele Runden

Bei wenigen Spielern und vielen Runden hängt es von den Ergebnissen ab, ob sich
für jede Runde eine Paarung findet. So viele Runden werden so gut wie immer zu
Ende gespielt:

| Spieler | Runden |
| --- | --- |
| 2 | 1 |
| 3 bis 6 | 3 |
| 7 oder 8 | 5 |
| 9 oder 10 | 7 |
| 11 oder 12 | 9 |
| mehr | 3 weniger als Spieler, eine ungerade Zahl um eins aufgerundet |

Sind mehr Runden eingestellt, fragt *Starten* erst nach, ob trotzdem gestartet
werden soll, weil die Phase vorzeitig enden kann, und ihre *Einstellungen* warnen
davor, solange noch eine Runde auszulosen ist; auch dann lassen sich dort weniger
Runden einstellen. Die Zahlen stammen aus simulierten Turnieren, von denen
weniger als eines von hundert früher endete. Die eine Ausnahme: 10 Spieler über
7 Runden, wenn die meisten Spiele unentschieden ausgehen; bei 70 %
Unentschieden endete etwa eines von zwanzig früher.

## Die Tabelle

Vorgeschlagen: **mehr Punkte**, dann **mehr Buchholz** ohne die niedrigste
Runde (Buchholz mit Streichwertung 1), die ganze **mehr Buchholz**, **mehr
Sonneborn-Berger** und **mehr Punkte im direkten Vergleich**, kampflose Partien
ausgelassen (wer nur kampflos aufeinandertraf, hat im Schweizer System nicht
gegeneinander gespielt), wie Schachturniere meist reihen, mit den Siegen,
Unentschieden und Niederlagen.

## Einstellungen

{{#include ../../generated/settings/tournament_engine-dutch.md}}

## Abwesenheiten, Rückzüge und Nachzügler

**Abwesenheiten:** Die noch nicht gepaarten Runden werden ohne ihn gepaart, mit dem beantragten Freilos.

Eine noch nicht gepaarte Runde wird ohne den Abwesenden gepaart, und er bekommt
das beantragte Freilos: so viel wert wie ein Sieg, ein Unentschieden oder
nichts, oder abwesend. Aus einer schon gepaarten Runde lässt er sich nicht
herausnehmen: Sein Spiel ist kampflos verloren.

**Rückzüge:** Die Runden danach werden ohne ihn gepaart.

**Nachzügler:** Spielt ab der nächsten gepaarten Runde mit, die Runden davor zählen wie gewählt.

Ein Nachzügler wird ab der nächsten gepaarten Runde mitgepaart, und die zuvor
gepaarten Runden zählen für ihn als abwesend oder als das gewählte Freilos. Ein
Nachzügler, der vor *Runde auslosen* hinzugefügt wird, spielt die Runde schon
mit.

## Ein Ergebnis korrigieren

Jedes Ergebnis lässt sich an Ort und Stelle korrigieren (*Spiele
behalten*): Die danach gepaarten Runden bleiben, wie sie sind, wie die
FIDE-Regeln es vorsehen. *Neu auslosen* lost eine spätere Runde stattdessen neu
aus, solange sie keine Ergebnisse hat, die nicht mehr passen.
