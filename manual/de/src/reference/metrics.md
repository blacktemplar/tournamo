# Kennzahlen

Eine Kennzahl ist eine Zahl, die für jeden Teilnehmer aus den Ergebnissen
berechnet wird, z. B. die Punkte. Kriterien reihen danach; die Tabelle zeigt sie
als Spalten.

Ein kampfloses Spiel zählt als gewonnenes oder verlorenes Spiel, wo immer Spiele
gezählt werden (Siege und Niederlagen, Punkte, Punkte pro Spiel), aber die
Bilanzen von Punkten und Sätzen lassen es aus, da nichts gespielt wurde.

## Punkte

Für jeden Sieg, jedes Unentschieden und jedes Freilos, wie unten eingestellt. Eine kampflose Niederlage und jede Art von Abwesenheit zählen getrennt, sodass z. B. ein kampfloses Spiel einen Punkt kosten kann.

{{#include ../generated/settings/tournament_engine-points.md}}

## Punkte pro Spiel

Die in Spielen erzielten Punkte geteilt durch die gespielten Spiele; Freilose zählen nicht.

{{#include ../generated/settings/tournament_engine-points_per_match.md}}

## Punkte je Runde

Die in jeder Runde erzielten Punkte, wie die Punkte oben sie geben. Die Tabelle zeigt sie nicht: Sie sind, was eine Paarung nach den Punkten liest, die ein Teilnehmer vor einer Runde hatte.

{{#include ../generated/settings/tournament_engine-points_by_round.md}}

## Bilanz aus Siegen, Unentschieden und Niederlagen

Wie viele Spiele gewonnen, unentschieden gespielt und verloren wurden, und die Freilose.
Die Spalte zeigt die Bilanz als Siege-Unentschieden-Niederlagen, z. B. 2-1-0, und
dahinter die Freilose jeder Art, wo es welche gab, z. B. 2-1-0 +1 Freilos; eine
Runde, in der jemand ohne Freilos fehlte, zählt nicht mit.

{{#include ../generated/settings/tournament_engine-wins_draws_losses.md}}

## Erzielte und erhaltene Punkte

Die Punkte oder Tore aller Spiele, wie die Ergebnisse sie angeben.

{{#include ../generated/settings/tournament_engine-points_balance.md}}

## Punktedifferenz

Die erzielten Punkte oder Tore minus die erhaltenen.

{{#include ../generated/settings/tournament_engine-points_difference.md}}

## Gewonnene und verlorene Sätze

Die Sätze aller Spiele, wie die Ergebnisse sie angeben.

{{#include ../generated/settings/tournament_engine-games_balance.md}}

## Satzdifferenz

Die gewonnenen Sätze minus die verlorenen.

{{#include ../generated/settings/tournament_engine-games_difference.md}}

## Buchholz

Die Punkte aller Gegner, wie im Schach gezählt: Wer auf stärkere Gegner traf, hat mehr.

In einem [Monster-DYP](formats/monster-dyp.md), in dem die Partner wechseln und jeder für sich gewertet wird, zählt jedes Spiel die Punkte beider Gegner abzüglich derer des Partners: Ein starker Partner macht ein Spiel leichter. Wer zweimal Partner oder Gegner war, zählt zweimal. Der Wert kann negativ sein.

Nicht gespielte Runden zählen so, wie die Feinwertungsregeln der FIDE (gültig seit 1. März 2026) sie zählen:

- Ein **Freilos** zählt als Partie gegen einen Gegner mit den eigenen Punkten, aber höchstens den Punkten eines Remis in jeder Runde.
- Eine **kampflose Partie**, gewonnen oder verloren, zählt als Partie gegen einen Gegner mit den eigenen Punkten, aber höchstens denen des zugelosten Gegners (in einem Monster-DYP dem, was das zugeloste Spiel gezählt hätte).
- Für die Buchholz der Gegner zählt ein **beantragtes Freilos**, nach dem der Spieler nicht mehr gespielt hat (oder in der letzten Runde), als Remis, gleich was es ihm eingebracht hat.

Eine Phase eines Wettbewerbs, der mit einer früheren Version gespeichert wurde, zählt wie damals, bis die Phase bearbeitet wird: eine der Version 0.6.0 in einem Monster-DYP jeden Gegner und keinen Partner, eine ältere außerdem ein Freilos als kein Gegner und eine kampflose Partie als gespielte.

{{#include ../generated/settings/tournament_engine-buchholz.md}}

## Fein-Buchholz

Die Buchholz-Wertung aller Gegner. In einem Monster-DYP ist sie nutzlos: Sie berücksichtigt die Partner nicht und bevorzugt oft den schwächeren von zwei Spielern.

{{#include ../generated/settings/tournament_engine-buchholz_of_buchholz.md}}

## Sonneborn-Berger

Die Punkte der besiegten Gegner plus die Hälfte der Punkte der Gegner, gegen die unentschieden gespielt wurde (die Gewichte unten). In einem Monster-DYP werden wie bei der Buchholz zuerst die Punkte des Partners von denen der Gegner abgezogen.

Nicht gespielte Runden zählen wie bei der Buchholz oben, jede gewichtet mit dem Ergebnis, dem ihre Punkte entsprechen: Ein Freilos, das so viel wie ein Sieg wert ist, zählt seinen Gegner voll, eines, das so viel wie ein Remis wert ist, zur Hälfte, eines, das weniger wert ist, gar nicht.

{{#include ../generated/settings/tournament_engine-sonneborn_berger.md}}

## Punkte gegen jeden Gegner

Die Punkte, die ein Teilnehmer gegen jeden Gegner erzielte, wie die Wertung sie zählt, die der gespielten Spiele getrennt von denen kampfloser. Danach reihen „mehr Punkte im direkten Vergleich“ (ohne kampflose) und „mehr Koya-Punkte“ (mit ihnen).

{{#include ../generated/settings/tournament_engine-points_against_opponents.md}}

## Fortschrittswertung

Die Punkte, die ein Teilnehmer nach jeder Runde hatte, zusammengezählt, wie die Summe der Fortschrittswertungen der FIDE: Früh erzielte Punkte zählen in jeder Runde danach. Jede Runde bis zur letzten bisher gespielten zählt, eine nicht gespielte mit den Punkten, die der Teilnehmer da hatte.

{{#include ../generated/settings/tournament_engine-progressive_scores.md}}

## Gewonnene Runden

Die Runden, in denen ein Teilnehmer so viele Punkte erzielte, wie ein Sieg bringt, durch ein Spiel, kampflos oder durch ein Freilos, wie die Zahl der Siege der FIDE (WIN); auch die gespielten gewonnenen Spiele, wie ihre gewonnenen Partien (WON).

{{#include ../generated/settings/tournament_engine-rounds_won.md}}

## Spiele als Seite B

Die Spiele, die ein Teilnehmer als Seite B spielte, die im Schach Schwarz hat oder auswärts spielt, und wie viele davon er gewann, wie die mit Schwarz gespielten und gewonnenen Partien der FIDE (BPG, BWG); eine kampflose Partie ist kein gespieltes Spiel. Sie bedeuten nur etwas, wo die Seiten Rollen haben.

{{#include ../generated/settings/tournament_engine-matches_as_side_b.md}}

## Runde der ersten Niederlage

Die Runde, in der ein Teilnehmer zum ersten Mal verlor.

{{#include ../generated/settings/tournament_engine-round_of_first_loss.md}}

## Runde des Ausscheidens

Die Runde, in der ein Teilnehmer ausschied.

{{#include ../generated/settings/tournament_engine-round_of_elimination.md}}
