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

## Mehr selbst gewählte Runden

Eine Feinwertung gegen Runden, die ein Teilnehmer nicht spielen wollte: Die beantragten Freilose mit halbem oder ohne Punkt, die Runden, in denen er abwesend war, und die kampflos verlorenen Partien zählen gegen ihn, wie die Runden, die einer spielen wollte, der FIDE (REP). Vom Format zugeteilte Freilose und Freilose mit vollem Punkt zählen als gespielte Runden. In einer eigenen Spalte.

{{#include ../generated/settings/tournament_engine-more_rounds_elected_to_play.md}}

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

Eine Feinwertung zugunsten derer, die auf stärkere Gegner trafen: die Punkte aller Gegner, in einem Monster-DYP abzüglich derer der Partner.

Sie kann die Runden gegen die schwächsten und die stärksten Gegner auslassen, wie es die Modifikatoren der FIDE tun: Buchholz mit Streichwertung 1 lässt die niedrigste aus, Streichwertung 2 die beiden niedrigsten, Median 1 die niedrigste und die höchste, Median 2 je die beiden. Eine Runde, die der Spieler nicht spielen wollte (ein beantragtes Freilos, eine kampflos verlorene Partie), wird zuerst ausgelassen. In einem Monster-DYP ist eine Runde das ganze Spiel, beide Gegner und der Partner. Wer erst nach der gestrichenen und dann nach der ganzen Buchholz-Wertung reihen will, nimmt das Kriterium zweimal. Eine gestrichene Buchholz-Wertung zeigt die Tabelle in einer eigenen Spalte an der Stelle des Kriteriums (Bh S1 für Streichwertung 1, Bh M1 für Median 1), überall dort, wo sie die Buchholz-Wertung zeigt.

{{#include ../generated/settings/tournament_engine-more_buchholz.md}}

## Höhere durchschnittliche Buchholz-Wertung der Gegner

Eine Feinwertung zugunsten derer, deren Gegner auf stärkere Gegner trafen: der Durchschnitt der Buchholz-Wertungen der gespielten Gegner, ohne kampflose Partien, wie der Durchschnitt der Buchholz-Wertungen der Gegner der FIDE (AOB), in einer eigenen Spalte, auf zwei Nachkommastellen gerundet; gereiht wird nach dem genauen Durchschnitt. Wer gegen niemanden spielte, wird zuletzt gereiht. Über Gruppen hinweg verglichene Reihen bleiben gleich. Nicht für ein Monster-DYP, in dem sie oft den schwächeren Spieler bevorzugt.

{{#include ../generated/settings/tournament_engine-higher_average_buchholz_of_opponents.md}}

## Höhere Fein-Buchholz-Wertung

Eine Feinwertung, wenn auch die Buchholz-Wertung gleich ist, nach den Gegnern der Gegner. Nicht für ein Monster-DYP, in dem sie oft den schwächeren Spieler bevorzugt.

{{#include ../generated/settings/tournament_engine-more_buchholz_of_buchholz.md}}

## Höhere Sonneborn-Berger-Wertung

Eine Feinwertung zugunsten derer, die stärkere Gegner besiegten oder gegen sie unentschieden spielten.

Wie die höhere Buchholz-Wertung kann sie die Runden gegen die schwächsten und die stärksten Gegner auslassen (Streichwertung und Median der FIDE); von mehreren Gegnern mit den wenigsten Punkten wird die Runde ausgelassen, die am wenigsten beitrug. Auch eine gestrichene Sonneborn-Berger-Wertung hat eine eigene Spalte (SB S1, SB M1).

{{#include ../generated/settings/tournament_engine-more_sonneborn_berger.md}}

## Mehr Punkte im direkten Vergleich

Eine Feinwertung nach den Ergebnissen der Gleichplatzierten gegeneinander, wie der direkte Vergleich der FIDE: Es zählen die Punkte, die jeder gegen die anderen Gleichplatzierten erzielte, gemittelt, wo zwei mehrmals aufeinandertrafen; eine kampflose Partie zählt, als wäre sie gespielt worden, wie die FIDE sie zählt, wo die Paarungen im Voraus feststehen, wie in einem Rundenturnier. Im Schweizer System, in dem zwei, die nur kampflos aufeinandertrafen, nicht gegeneinander gespielt haben und noch gepaart werden können, lässt man sie aus (Experteneinstellung). Haben alle gegeneinander gespielt, reihen diese Punkte sie; sonst wird ein Teilnehmer nur vor die anderen gereiht, wenn keiner von ihnen ihn einholen könnte, indem er die nicht gespielten Spiele gewinnt, und so weiter. Wer dann noch gleich ist, wird allein nach den Spielen untereinander erneut gereiht. Über Gruppen hinweg verglichene Reihen bleiben gleich.

{{#include ../generated/settings/tournament_engine-more_points_in_direct_encounters.md}}

## Mehr Koya-Punkte

Eine Feinwertung für Rundenturniere nach den Punkten gegen die Gegner, die mindestens die Hälfte der möglichen Punkte erzielten, wie das Koya-System der FIDE (KS); kampflose Partien zählen. Die meisten möglichen Punkte sind die eines Siegs in jedem Spiel des Teilnehmers, der bisher die meisten spielte. Die Grenze lässt sich erhöhen oder senken (der Modifikator der FIDE, z. B. KS-L40 für 40 Prozent). Die Koya-Punkte zeigt eine eigene Spalte. Über Gruppen hinweg verglichene Reihen bleiben gleich.

{{#include ../generated/settings/tournament_engine-more_koya_points.md}}

## Höhere Fortschrittswertung

Eine Feinwertung zugunsten derer, die früh punkteten, nach den Punkten nach jeder Runde, zusammengezählt.

Sie kann die ersten Runden auslassen, wie die Streichwertung 1 der FIDE die erste auslässt; eine solche Wertung hat eine eigene Spalte (FW S1).

{{#include ../generated/settings/tournament_engine-more_progressive_scores.md}}

## Mehr gewonnene Runden

Eine Feinwertung nach den gewonnenen Runden, wie die Zahl der Siege der FIDE (WIN): Ein kampfloser Sieg oder ein Freilos zählt, wo es so viele Punkte wie ein Sieg brachte. Anders als „mehr Siege“ zählt sie solche Freilose. Mit *nur gespielte Spiele* zählt sie nur die gespielten gewonnenen Spiele, wie die gewonnenen Partien der FIDE (WON), in einer eigenen Spalte.

{{#include ../generated/settings/tournament_engine-more_rounds_won.md}}

## Mehr Spiele als Seite B

Eine Feinwertung zugunsten derer, die öfter Schwarz hatten, wie die mit Schwarz gespielten Partien der FIDE (BPG), wo die Seiten Rollen haben.

{{#include ../generated/settings/tournament_engine-more_matches_as_side_b.md}}

## Mehr Siege als Seite B

Eine Feinwertung zugunsten derer, die öfter mit Schwarz gewannen, wie die mit Schwarz gewonnenen Partien der FIDE (BWG), wo die Seiten Rollen haben; in einer eigenen Spalte.

{{#include ../generated/settings/tournament_engine-more_wins_as_side_b.md}}

## Früherer Startplatz

Eine letzte Feinwertung nach der Reihenfolge am Start: der Platz, mit dem ein Teilnehmer in seine Gruppe startete, so wie das Format ihn setzte (nach Wertungszahl, wo die Anmeldung danach geordnet wurde, sonst ausgelost), wie die Startnummer der FIDE (TPN). Sie lässt innerhalb einer Gruppe nichts gleich; umgekehrt wird der spätere Platz höher gereiht. Über Gruppen hinweg verglichene Reihen bleiben gleich.

{{#include ../generated/settings/tournament_engine-earlier_starting_place.md}}

## Spätere erste Niederlage

Nach der Runde der ersten Niederlage; nie verloren zu haben ist am besten. Für ein K.-o.-System.

{{#include ../generated/settings/tournament_engine-later_first_loss.md}}

## Späteres Ausscheiden

Nach der Runde des Ausscheidens; noch dabei zu sein ist am besten. Für ein Doppel-K.-o.-System.

{{#include ../generated/settings/tournament_engine-later_elimination.md}}
