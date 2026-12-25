# Jeder gegen jeden

Jeder spielt einmal gegen jeden anderen. Alle Runden werden zu Beginn angesetzt:
bei `n` Teilnehmern `n − 1` Runden, wenn `n` gerade ist, und `n` Runden, wenn es
ungerade ist, wobei dann jeder in einer davon ein Freilos hat.

Die Runden sind die der *Berger-Tabellen* der FIDE, wie viele Vereine sie
verwenden: die Paarungen, die Reihenfolge der Runden und wer auf welcher Seite
ist. Wer welche Nummer der Tabelle hat, wird gelost, aber so, dass die beiden
Bestgesetzten in der letzten Runde aufeinandertreffen. Wo die Setzung einer
Wertungszahl folgt, z. B. in Gruppen, kommt das Spiel, auf das alle warten,
damit zuletzt. Bei einer ungeraden Zahl von Teilnehmern ist die höchste Nummer
der Tabelle das Freilos.

Alle sind bis auf ein Spiel gleich oft auf Seite A und auf Seite B, z. B. Weiß
und Schwarz, und nie öfter als zweimal hintereinander auf derselben Seite. Mit
Nachzüglern ist es nicht immer ganz so ausgeglichen.

## Die Tabelle

Vorgeschlagen: **mehr Punkte**, dann
[der Spielstand](../match-formats.md#der-spielstand-in-der-tabelle), falls einer
eingetragen wird, dann **höhere Sonneborn-Berger-Wertung** (wer
gegen die Stärkeren gepunktet hat), mit den Siegen, Unentschieden und
Niederlagen. Ein Freilos bringt hier keinen Punkt, denn bei ungerader Zahl hat
jeder eines, und es würde jeder Summe dasselbe hinzufügen.

## Einstellungen

{{#include ../../generated/settings/tournament_engine-round_robin.md}}

Die Zahl der Runden folgt aus der Zahl der Teilnehmer. Für weniger Runden siehe
[Zufällige Runden](random-rounds.md).

## Abwesenheiten, Rückzüge und Nachzügler

**Abwesenheiten:** Die Spiele der verpassten Runden sind kampflos verloren; ein Freilos lässt sich nicht beantragen.

Da jede Runde zu Beginn angesetzt wird, lässt sich ein Abwesender aus keiner
Runde herausnehmen: Seine Spiele dieser Runden ohne Ergebnis sind kampflos
verloren, sobald er als abwesend eingetragen ist.

**Rückzüge:** Die restlichen Spiele sind kampflos verloren.

**Nachzügler:** Spielt gegen alle: in den Freilosen, in hinzugefügten Runden, in die Spiele verlegt werden, sonst in Nachholspielen.

Ein Nachzügler spielt gegen alle, in die Runden eingepasst:

- In einer Runde, in der jemand ein Freilos hat, spielt er gegen diesen.
- Kommt er zu einer geraden Zahl von Teilnehmern, werden zwei Runden
  hinzugefügt: In einer noch nicht laufenden Runde wird ein Spiel in eine der
  neuen Runden verlegt, um Platz zu machen; der Nachzügler spielt gegen eine
  Seite davon, die andere bekommt ein Freilos.
- Wo beides nicht passt, spielt er ein *Nachholspiel* in einer schon gespielten
  oder laufenden Runde, als „Nachholspiel“ gekennzeichnet, das sein Gegner neben
  seinem Spiel dieser Runde spielt. Unter *Spiele* ist von jedem Teilnehmer ein
  Spiel zugleich bereit.

Hinzugefügte Runden kommen nach den anderen, die ersten zwei treffen dann also
womöglich vor der letzten Runde aufeinander.

Nachholspiele werden so wenige wie möglich, um den Preis von mehr Freilosen
später; es bleibt bei so vielen Runden, wie die Gruppe braucht, außer die
Nachholspiele passen nicht. Eine Runde *läuft*, sobald ein Spiel davon ein
Ergebnis hat, oder solange sie die erste mit einem offenen Spiel ist.

## Ein Ergebnis korrigieren

Jedes Ergebnis lässt sich an Ort und Stelle korrigieren (*Spiele
behalten*): Die Runden hängen nicht von den Ergebnissen ab.
