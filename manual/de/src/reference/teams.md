# Teams

Eine Phase kann statt zwischen einzelnen Teilnehmern zwischen Teams gespielt
werden. Tabelle, Spiele und Rangliste nennen ein Team mit seinen Mitgliedern, und
ein Ergebnis lässt sich mit dem Namen jedes der beiden eintippen.

Ein Team bleibt in den Phasen danach zusammen, außer eine spätere Phase teilt es
auf. Nur eine Phase, die Teams aufteilt, nimmt Teams verschiedener Größe, z. B.
die Paare eines DYP und die Besten der Anmeldung. Der
[Monster-DYP](formats/monster-dyp.md) lost für jedes Spiel neue Partner und
nimmt daher nur einzelne Teilnehmer.

## Unverändert

Die Vorgabe: Alle spielen, wie sie kommen, allein aus der Anmeldung, in ihrem
Team aus einer Phase mit Teams.

{{#include ../generated/settings/tournament_engine-keep.md}}

## Geloste Paare

Zu Beginn der Phase werden die Teilnehmer durch das Los zu Paaren, die
durchgehend zusammen spielen, wie bei einem DYP (draw your partner). Braucht eine
gerade Zahl von Teilnehmern.

{{#include ../generated/settings/tournament_engine-random_pairs.md}}

## Beste mit Schlechtesten

Der Erste spielt mit dem Letzten, der Zweite mit dem Vorletzten und so weiter:
aus der Anmeldung nach Wertungszahl (durch das Los, wo keine da ist), aus einer
Phase nach Platz. Braucht eine gerade Zahl von Teilnehmern.

{{#include ../generated/settings/tournament_engine-best_with_worst.md}}

## Alle allein

Teams einer Phase mit Teams werden aufgeteilt, ihre Mitglieder spielen allein:
z. B. ein DYP, danach ein K.-o.-System im Einzel um den einen Sieger. Aus der
Anmeldung dasselbe wie unverändert.

{{#include ../generated/settings/tournament_engine-split.md}}
