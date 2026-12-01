# K.-o.-System

Wer ein Spiel verliert, scheidet aus; jede Runde halbiert das Feld bis zum
Finale. Unentschieden sind nicht erlaubt.

Ein Spiel wird angesetzt, sobald beide Seiten feststehen, ohne auf den Rest
seiner Runde zu warten. Der Turnierbaum folgt der Setzung: In der ersten Runde
spielt der Beste gegen den Schlechtesten, und die beiden Besten können sich
frühestens im Finale treffen. Ist die Zahl der Teilnehmer keine Zweierpotenz,
bekommen die Besten Freilose in die zweite Runde.

Auf Wunsch spielen die beiden Verlierer der Halbfinale neben dem Finale um Platz
drei; ohne dieses Spiel sind sie gemeinsam Dritte.

## Die Tabelle

Vorgeschlagen: **spätere erste Niederlage** (wer später ausschied, steht höher),
dann **weniger Niederlagen**, wo es ein Spiel um Platz drei gibt, um seine beiden
Seiten zu unterscheiden.

## Einstellungen

{{#include ../../generated/settings/tournament_engine-single_elimination.md}}

## Abwesenheiten, Rückzüge und Nachzügler

**Abwesenheiten:** Seine Spiele sind kampflos verloren, auch die später angesetzten; ein Freilos lässt sich nicht beantragen.

Der Turnierbaum setzt einen Abwesenden trotzdem dort an, wo er steht, und das
Spiel ist sofort kampflos verloren: Sein Gegner kommt weiter. Sind beide Seiten
abwesend, verlieren beide: Wer auf sie getroffen wäre, kommt ohne Spiel weiter.

**Rückzüge:** Sein Spiel ist sofort kampflos verloren, ebenso jedes Spiel, in das der Turnierbaum ihn noch setzt.

**Nachzügler:** Nicht möglich: Der Turnierbaum steht zu Beginn fest.

## Ein Ergebnis korrigieren

Ein Ergebnis lässt sich an Ort und Stelle nur bei gleichem Sieger korrigieren,
z. B. um einen Spielstand zu berichtigen: Wer weiterkam, ist Teil des
Turnierbaums.
