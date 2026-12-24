# Vorlagen

Eine Vorlage richtet ein ganzes Turnier auf einmal ein, solange es keine Phase
hat: unter „Wie wird gespielt?“ wählen und *Phasen hinzufügen*. Die Phasen, die
sie hinzufügt, sind gewöhnliche Phasen, jede wie jede andere änderbar oder
entfernbar; das Formular jeder Phase markiert, was von der Vorlage abweicht.
Vorlagen haben keine eigenen Einstellungen: Was sie einrichten, wird in ihren
Phasen geändert.

## Gruppen und K.-o.-Phase

Gruppen, jede [Jeder gegen jeden](formats/round-robin.md), dann ein
[K.-o.-System](formats/single-elimination.md) der besten zwei jeder Gruppe, so
gesetzt, dass Teilnehmer derselben Gruppe so spät wie möglich
aufeinandertreffen.

Die Zahl der Gruppen richtet sich nach den Teilnehmern, sodass ab 8 Teilnehmern
jede Gruppe mindestens vier hat:

| Teilnehmer | Gruppen | Kommen weiter |
|---|---|---|
| bis 15 | 2 | 4 |
| 16 bis 31 | 4 | 8 |
| 32 bis 63 | 8 | 16 |

und so weiter, jeweils verdoppelt. Spielen alle in gelosten Paaren, zählen die
Paare, nicht die Teilnehmer. Beide Zahlen werden in den Phasen geändert. Bis zu
*Phasen hinzufügen* folgt, was du nicht geändert hast, den Teilnehmern, die du
hinzufügst oder entfernst. Schon hinzugefügte Phasen bleiben, wie sie sind; ein
Punkt markiert eine Zahl, die die Vorlage jetzt anders setzen würde, und sagt,
welche.

{{#include ../generated/settings/tournament_engine-template-groups_and_knockout.md}}

## Runden und K.-o.-Phase

[Zufällige Runden](formats/random-rounds.md) für alle als Qualifikation, dann ein
K.-o.-System der besten acht.

{{#include ../generated/settings/tournament_engine-template-rounds_and_knockout.md}}

## K.-o.-System

Ein [K.-o.-System](formats/single-elimination.md) aller.

{{#include ../generated/settings/tournament_engine-template-single_elimination.md}}

## Doppel-K.-o.-System

Ein [Doppel-K.-o.-System](formats/double-elimination.md) aller.

{{#include ../generated/settings/tournament_engine-template-double_elimination.md}}

## Monster-DYP

Ein [Monster-DYP](formats/monster-dyp.md) aller.

{{#include ../generated/settings/tournament_engine-template-monster_dyp.md}}

## Schweizer System

Ein Schweizer System aller, nach dem [Holländischen System](formats/dutch.md).

{{#include ../generated/settings/tournament_engine-template-swiss.md}}

## Jeder gegen jeden

[Jeder gegen jeden](formats/round-robin.md) für alle.

{{#include ../generated/settings/tournament_engine-template-round_robin.md}}

## Zufällige Runden

[Zufällige Runden](formats/random-rounds.md) für alle.

{{#include ../generated/settings/tournament_engine-template-random_rounds.md}}
