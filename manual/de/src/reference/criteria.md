# Kriterien

Ein Kriterium reiht die Teilnehmer nach einer Kennzahl; es entscheidet nur
zwischen Teilnehmern, die nach allen Kriterien davor gleich sind. Jedes braucht
seine [Kennzahl](metrics.md), die mit ihm berechnet wird.

## Mehr Punkte

Üblicherweise das erste Kriterium; die Punkte legen fest, was jedes Ergebnis wert ist.

{{#include ../generated/settings/tournament_engine-more_points.md}}

## Mehr Punkte pro Spiel

Vergleicht Teilnehmer, die verschieden viele Spiele gespielt haben, z. B. in verschieden großen Gruppen.

{{#include ../generated/settings/tournament_engine-more_points_per_match.md}}

## Mehr Siege

Eine Feinwertung, die Siegen vor Unentschieden reiht: bei gleichen Punkten stehen mehr Siege höher.

{{#include ../generated/settings/tournament_engine-more_wins.md}}

## Mehr Unentschieden

Eine Feinwertung, die Unentschieden vor Siegen und Niederlagen reiht.

{{#include ../generated/settings/tournament_engine-more_draws.md}}

## Weniger Niederlagen

Eine Feinwertung, die Unentschieden vor Niederlagen reiht.

{{#include ../generated/settings/tournament_engine-fewer_losses.md}}

## Weniger gespielte Spiele

Dasselbe Ergebnis aus weniger Spielen steht höher.

{{#include ../generated/settings/tournament_engine-fewer_matches_played.md}}

## Höhere Punktedifferenz

Die erzielten Punkte oder Tore minus die erhaltenen. Braucht ein Spielformat mit Spielstand.

{{#include ../generated/settings/tournament_engine-higher_points_difference.md}}

## Mehr erzielte Punkte

Eine Feinwertung, die Angriff vor Verteidigung reiht. Braucht ein Spielformat mit Spielstand.

{{#include ../generated/settings/tournament_engine-more_points_scored.md}}

## Höhere Satzdifferenz

Die gewonnenen Sätze minus die verlorenen. Braucht ein Spielformat mit Sätzen.

{{#include ../generated/settings/tournament_engine-higher_games_difference.md}}

## Mehr gewonnene Sätze

Eine Feinwertung, die die gewonnenen Sätze zählt, nicht die verlorenen. Braucht ein Spielformat mit Sätzen.

{{#include ../generated/settings/tournament_engine-more_games_won.md}}

## Höhere Buchholz-Wertung

Eine Feinwertung zugunsten derer, die auf stärkere Gegner trafen: die Punkte aller Gegner.

{{#include ../generated/settings/tournament_engine-more_buchholz.md}}

## Höhere Fein-Buchholz-Wertung

Eine Feinwertung, wenn auch die Buchholz-Wertung gleich ist, nach den Gegnern der Gegner.

{{#include ../generated/settings/tournament_engine-more_buchholz_of_buchholz.md}}

## Höhere Sonneborn-Berger-Wertung

Eine Feinwertung zugunsten derer, die stärkere Gegner besiegten oder gegen sie unentschieden spielten.

{{#include ../generated/settings/tournament_engine-more_sonneborn_berger.md}}

## Spätere erste Niederlage

Nach der Runde der ersten Niederlage; nie verloren zu haben ist am besten. Für ein K.-o.-System.

{{#include ../generated/settings/tournament_engine-later_first_loss.md}}

## Späteres Ausscheiden

Nach der Runde des Ausscheidens; noch dabei zu sein ist am besten. Für ein Doppel-K.-o.-System.

{{#include ../generated/settings/tournament_engine-later_elimination.md}}
