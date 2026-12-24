# Gruppen, Auslosung und Setzung

Eine Phase kann in mehreren Gruppen gespielt werden, jede für sich im selben
Format. Die *Auslosung* verteilt die Teilnehmer auf die Gruppen; die *Setzung*
ordnet die jeder Gruppe, nach der ein K.-o.-System seinen Turnierbaum setzt.
Beides zeigt das Formular einer Phase ab der Stufe *Experte*.

Die Teilnehmer kommen in der Reihenfolge ihrer Quelle: die Anmeldung nach
Wertungszahl, die Plätze einer früheren Phase der Reihe nach.

## Die Auslosung

### Hin und zurück

Die Gruppen bekommen die Teilnehmer reihum, in ihrer Reihenfolge, hin und zurück
(1, 2, 3, 3, 2, 1, …): Die Besten kommen in verschiedene Gruppen.

{{#include ../generated/settings/tournament_engine-snake.md}}

### Zufällig

Jeder Teilnehmer durch das Los in eine Gruppe.

{{#include ../generated/settings/tournament_engine-random.md}}

### In Blöcken

Die Besten in die erste Gruppe, die nächsten in die zweite und so weiter. In
Blöcken verteilte Gruppen sind Stufen, jede spielt um eigene Plätze, z. B.
K.-o.-Runden A und B um die Plätze 1–4 und 5–8.

{{#include ../generated/settings/tournament_engine-blocks.md}}

## Gruppen nebeneinander

Nicht in Blöcken verteilte Gruppen stehen nebeneinander: Erst kommen die Ersten
aller Gruppen, dann die Zweiten und so weiter, Gleichstehende eines Platzes nach
dem Los. Nimmt eine spätere Phase nur einige eines Platzes, z. B. die besten zwei
von drei Dritten, werden sie nach *gruppenübergreifend verglichen nach*
verglichen, vorgeschlagen für Formate, die nach Punkten reihen: den Punkten pro
Spiel, die zu verschieden großen Gruppen passen, dann den Punkten, dann
[dem Spielstand](match-formats.md#der-spielstand-in-der-tabelle), falls einer
eingetragen wird.

## Die Setzung

### Nach Rang

Die Teilnehmer werden nach ihren Plätzen in den Phasen davor gesetzt, sonst nach
Wertungszahl; die ohne eine durch das Los.

{{#include ../generated/settings/tournament_engine-seeded_in_order.md}}

### Zufällig

Die Teilnehmer werden durch das Los gesetzt.

{{#include ../generated/settings/tournament_engine-seeded_at_random.md}}

### Gruppen getrennt

Für ein K.-o.-System der Besten mehrerer Gruppen: Teilnehmer derselben Gruppe
treffen so spät wie möglich aufeinander.

{{#include ../generated/settings/tournament_engine-group_winners_apart.md}}
