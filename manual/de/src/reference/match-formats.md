# Spielformate

Das Spielformat einer Phase sagt, was zu einem Spiel eingetragen wird: nur der
Sieger, ein Spielstand oder Sätze. Es lehnt nie ein Ergebnis ab, weil es gegen
die Regeln eines Sports verstößt: Was nach einem Tippfehler aussieht, wird
angemerkt, und das Ergebnis wird wie eingetragen übernommen.

## Nur Sieger

Wer ein Spiel gewonnen hat oder dass es unentschieden ausging, wo das Format
Unentschieden zulässt, ohne Spielstand. Nach Punktedifferenz oder Sätzen lässt
sich damit nicht reihen.

{{#include ../generated/settings/tournament_engine-winner_only.md}}

## Spielstand

Die Punkte oder Tore jeder Seite. Die Seite mit mehr gewinnt; ein gleicher
Spielstand ist ein Unentschieden, wo das Format Unentschieden zulässt. Mit einer
*Gewinnpunktzahl*, z. B. 21, wird jeder Spielstand außer dem, dass der Sieger sie
hat, oder mehr mit einem oder zwei Punkten Vorsprung, als möglicher Tippfehler
angemerkt.

{{#include ../generated/settings/tournament_engine-scored.md}}

## Nach Sätzen

Ein Spiel aus Sätzen, jeder durch seinen Spielstand entschieden: Die Seite mit
den meisten gewonnenen Sätzen gewinnt, z. B. bei Best of 3 mit zwei gewonnenen
Sätzen. Der Spielstand jedes Satzes wird eingetragen; ein nicht nötiger Satz
bleibt leer. Ein Unentschieden, das bei einer ungeraden Zahl von Sätzen
eingetragen wird, wird angemerkt, außer ein unentschiedener Satz führt dazu.

{{#include ../generated/settings/tournament_engine-best_of.md}}

## Der Spielstand in der Tabelle

Wo ein Spielstand eingetragen wird, schlagen *Jeder gegen jeden*, *Zufällige
Runden* und der *Monster-DYP* vor, einen Gleichstand nach Punkten danach
aufzulösen, vor ihren übrigen Feinwertungen: zuerst nach der höheren
Satzdifferenz, wo ein Spiel Sätze hat, dann nach der höheren Punktedifferenz und
mehr erzielten Punkten. Dasselbe gilt für [gruppenübergreifend
verglichene](groups.md#gruppen-nebeneinander) Teilnehmer. Das Holländische System
und die K.-o.-Formate reihen nicht nach dem Spielstand, außer du fügst ihn der
Reihenfolge der Tabelle hinzu.
