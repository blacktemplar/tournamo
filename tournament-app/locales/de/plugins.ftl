# The plugins and metrics of tournament-engine in German, see `PluginText` and `MetricText` in
# `src/i18n.rs` for the keys.

## What plugins require of each other, said where they do not fit together

facts =
    .points = die Punkte
    .points-by-round = die Punkte jeder Runde
    .buchholz = die Buchholz-Wertung
    .games-won = die gewonnenen Sätze
    .games-balance = die gewonnenen und verlorenen Sätze
    .wins-draws-losses = die Siege, Unentschieden und Niederlagen
    .points-scored = die erzielten Punkte
    .points-balance = die erzielten und erhaltenen Punkte
    .eliminations = ein Format, das sagt, welche Spiele ausscheiden lassen
    .ranked-metric = die Wertung, nach der es ordnet
    .entrants-per-qualifier = die hereinkommenden Teilnehmer
    .single-entrants-coming-in = einzeln hereinkommende Teilnehmer
    .entrants-per-ranking = die gewerteten Teilnehmer
    .single-players = einzelne Spieler
    .single-entrants = einzelne Teilnehmer
    .teams-of = Teams aus { $count }

## The fields of a phase itself, which are no plugin's

phase =
    .field-format = Format
    .field-format-description = wie die Spiele angesetzt werden
    .field-teams = Teams
    .field-teams-description = ob die Teilnehmer allein oder zusammen spielen
    .field-divisions = Gruppen
    .field-divisions-description = in wie vielen Teilen die Phase gespielt wird, jeder für sich
    .field-draw = Auslosung
    .field-draw-description = wie die Teilnehmer auf die Gruppen verteilt werden
    .field-seeding = Setzung
    .field-seeding-description = in welcher Reihenfolge das Format die Teilnehmer einer Gruppe setzt
    .field-match_format = Spielformat
    .field-match_format-description = was zu einem Spiel eingetragen wird
    .field-sides_have_roles = Rollen der Seiten
    .field-sides_have_roles-description = ob die zuerst genannte Seite eines Spiels eine eigene Rolle hat, etwa Weiß im Schach oder das Heimrecht
    .field-ranking = Reihenfolge der Tabelle
    .field-ranking-description = die Besten zuerst; jedes Kriterium entscheidet nur, wo die vor ihm gleich sind
    .field-metrics = Kennzahlen
    .field-metrics-description = für jeden Teilnehmer berechnet
    .field-across = gruppenübergreifend verglichen nach
    .field-across-description = nach dem Platz in der Gruppe: wie Teilnehmer desselben Platzes in verschiedenen Gruppen gegeneinander gereiht werden

## Match formats

plugin-tournament_engine-winner_only =
    .label = nur Sieger
    .description = wer gewonnen hat oder, wo das Format Unentschieden zulässt, ob es unentschieden ausging, ohne Spielstand
    .level-match = Spiel
plugin-tournament_engine-scored =
    .label = Spielstand
    .description = die Punkte oder Tore jeder Seite
    .level-match = Spiel
    .value-score = Punkte
    .field-winning_score = Gewinnpunktzahl
    .field-winning_score-description = was ein Sieger üblicherweise hat, oder mehr, dann mit einem oder zwei Punkten Vorsprung; jeder andere Spielstand wird angemerkt, da er ein Tippfehler sein kann
plugin-tournament_engine-best_of =
    .label = nach Sätzen
    .description = wer die meisten Sätze gewinnt, gewinnt; jeder Satz nach seinem Spielstand
    .level-match = Spiel
    .level-game = Satz
    .value-score = Punkte
    .field-games = Best of (Sätze)
    .field-winning_score = Gewinnpunktzahl eines Satzes
    .field-winning_score-description = was der Sieger eines Satzes üblicherweise hat, oder mehr, dann mit einem oder zwei Punkten Vorsprung; jeder andere Spielstand wird angemerkt, da er ein Tippfehler sein kann

## Phase formats

plugin-tournament_engine-round_robin =
    .label = Jeder gegen jeden
    .description = alle spielen gegen alle
plugin-tournament_engine-random_rounds =
    .label = zufällige Runden
    .description = für viele Teilnehmer und wenig Zeit: einige Runden von Jeder gegen jeden, zufällig gewählt, sodass sich niemand zweimal trifft
    .field-rounds = Runden
    .field-rounds-description = ist Jeder gegen jeden kürzer, wird das ganz gespielt
plugin-tournament_engine-single_elimination =
    .label = K.-o.-System
    .description = wer ein Spiel verliert, scheidet aus; Unentschieden sind nicht erlaubt
    .field-third_place_match = Spiel um Platz drei
    .field-third_place_match-description = die beiden Verlierer der Halbfinale spielen es neben dem Finale; ohne es sind beide gemeinsam Dritte
    .stage-final = Finale
    .stage-semifinals = Halbfinale
    .stage-quarterfinals = Viertelfinale
    .stage-fraction-finals = { $fraction ->
        [8] Achtelfinale
        [16] Sechzehntelfinale
        [32] Zweiunddreißigstelfinale
        [64] Vierundsechzigstelfinale
       *[other] { $fraction }tel-Finale
    }
    .stage-third-place = Spiel um Platz drei
plugin-tournament_engine-double_elimination =
    .label = Doppel-K.-o.-System
    .description = wer zum zweiten Mal verliert, scheidet aus; Unentschieden sind nicht erlaubt
    .field-grand_final_reset = Wiederholung des großen Finales
    .field-grand_final_reset-description = verliert der Sieger der Gewinnerseite das große Finale, spielen die beiden es noch einmal; ohne Wiederholung scheidet aus, wer das große Finale verliert
    .stage-winners-final = Finale der Gewinnerseite
    .stage-winners-semifinals = Halbfinale der Gewinnerseite
    .stage-winners-quarterfinals = Viertelfinale der Gewinnerseite
    .stage-winners-fraction-finals = { $fraction ->
        [8] Achtelfinale der Gewinnerseite
        [16] Sechzehntelfinale der Gewinnerseite
        [32] Zweiunddreißigstelfinale der Gewinnerseite
        [64] Vierundsechzigstelfinale der Gewinnerseite
       *[other] { $fraction }tel-Finale der Gewinnerseite
    }
    .stage-losers-round = Runde { $round } der Verliererseite
    .stage-losers-final = Finale der Verliererseite
    .stage-grand-final = Großes Finale
    .stage-grand-final-reset = Wiederholung des großen Finales
plugin-tournament_engine-monster_dyp =
    .label = Monster-DYP
    .description = „Draw Your Partner“ wie beim Tischfußball: jede Runde werden die Teilnehmer zu Zweierteams gelost, die gegeneinander spielen, und jeder Teilnehmer wird für sich gewertet
    .field-rounds = Runden
    .field-rounds-description = alle werden zu Beginn gelost, außer bei Gegnern nach Punkten
    .field-swiss = Gegner nach Punkten
    .field-swiss-description = wie im Schweizer System: jede Runde wird für sich gelost, auf Anfrage, sobald die davor fertig ist, und Teams spielen gegen Teams mit gleich vielen Punkten
    .field-max_same_partner = Runden mit demselben Partner
    .field-max_same_partner-description = wie oft zwei Teilnehmer ein Team bilden dürfen, bevor die Auslosung es vermeidet
    .field-max_same_opponent = Runden gegen denselben Gegner
    .field-max_same_opponent-description = wie oft zwei Teilnehmer gegeneinander spielen dürfen, bevor die Auslosung es vermeidet
plugin-tournament_engine-dutch =
    .label = Holländisches System
    .description = das Schweizer System der FIDE-Regeln für Schach: jede Runde spielen Spieler mit gleich vielen Punkten gegeneinander, niemand zweimal gegen denselben Gegner, mit abwechselnden Farben
    .field-rounds = Runden
    .field-top_white = Weiß für den Ersten der Setzliste
    .field-top_white-description = in der ersten Runde, die Farben wechseln von Brett zu Brett
    .field-top_white-none = ausgelost
    .field-colours = Paarung nach Farben
    .field-colours-description = Weiß und Schwarz wechseln für jeden Spieler, soweit die Punkte es zulassen; ohne sie, für Sportarten ohne Farben, zählen nur die Punkte, das Auf- und Abrücken und dass niemand zweimal aufeinandertrifft
    .field-colours-none = wie die Rollen der Seiten

## Draws

plugin-tournament_engine-snake =
    .label = hin und zurück
    .description = die Gruppen bekommen die Teilnehmer abwechselnd, in ihrer Reihenfolge, hin und zurück
plugin-tournament_engine-random =
    .label = zufällig
    .description = jeder Teilnehmer in eine Gruppe nach Los
plugin-tournament_engine-blocks =
    .label = in Blöcken
    .description = die Besten in die erste Gruppe, die Nächsten in die zweite und so weiter; jede Gruppe spielt um eigene Plätze

## Seedings

plugin-tournament_engine-seeded_in_order =
    .label = nach Rang
    .description = die Teilnehmer werden nach ihren Plätzen in den Phasen davor gesetzt, sonst nach Wertungszahl; die ohne Wertungszahl nach Los
plugin-tournament_engine-seeded_at_random =
    .label = zufällig
    .description = die Teilnehmer werden nach Los gesetzt
plugin-tournament_engine-group_winners_apart =
    .label = Gruppen getrennt
    .description = für ein K.-o.-System der Besten mehrerer Gruppen: Teilnehmer derselben Gruppe treffen so spät wie möglich aufeinander

## Teams

plugin-tournament_engine-keep =
    .label = unverändert
    .description = alle spielen, wie sie kommen: aus der Anmeldung allein, aus einer Phase mit Teams in ihrem Team
plugin-tournament_engine-random_pairs =
    .label = geloste Paare
    .description = die Teilnehmer werden zu Paaren gelost, die durchgehend zusammen spielen
plugin-tournament_engine-best_with_worst =
    .label = Beste mit Schlechtesten
    .description = paart den Ersten mit dem Letzten, den Zweiten mit dem Vorletzten und so weiter: aus der Anmeldung in der Reihenfolge der Wertungszahlen, ausgelost, wo es keine gibt, aus einer Phase nach ihren Plätzen
plugin-tournament_engine-split =
    .label = alle allein
    .description = die Teams einer Phase mit Teams werden aufgeteilt, sodass ihre Mitglieder allein spielen; für die Anmeldung dasselbe wie unverändert

## Metrics

metric-tournament_engine-matches_as_side_b =
    .label = Spiele als Seite B
    .description = die als Seite B gespielten Spiele, die im Schach Schwarz hat oder auswärts spielt
    .column = als B
metric-tournament_engine-points =
    .label = Punkte
    .description = für jeden Sieg, jedes Unentschieden und jedes Freilos
    .column = Punkte
metric-tournament_engine-points_per_match =
    .label = Punkte pro Spiel
    .description = die in Spielen erzielten Punkte geteilt durch die gespielten Spiele
    .column = P/S
metric-tournament_engine-points_by_round =
    .label = Punkte je Runde
    .description = die in jeder Runde erzielten Punkte
metric-tournament_engine-wins_draws_losses =
    .label = Bilanz aus Siegen, Unentschieden und Niederlagen
    .description = wie viele Spiele gewonnen, unentschieden gespielt und verloren wurden, und die Freilose
    .column = S-U-N
    .cell-wins-draws-losses = { $wins }-{ $draws }-{ $losses }
    .cell-wins-draws-losses-byes = { $wins }-{ $draws }-{ $losses } +{ $byes ->
        [one] 1 Freilos
       *[other] { $byes } Freilose
    }
metric-tournament_engine-points_balance =
    .label = erzielte und erhaltene Punkte
    .description = die Punkte oder Tore aller Spiele, wie die Ergebnisse sie angeben
    .column = +:−
    .cell-scored-conceded = { $scored }:{ $conceded }
metric-tournament_engine-points_difference =
    .label = Punktedifferenz
    .description = die erzielten Punkte oder Tore abzüglich der erhaltenen
    .column = ±
metric-tournament_engine-games_balance =
    .label = gewonnene und verlorene Sätze
    .description = die Sätze aller Spiele, wie die Ergebnisse sie angeben
    .column = Sätze
    .cell-won-lost = { $won }:{ $lost }
metric-tournament_engine-games_difference =
    .label = Satzdifferenz
    .description = die gewonnenen Sätze abzüglich der verlorenen
    .column = Sätze ±
metric-tournament_engine-buchholz =
    .label = Buchholz
    .description = die Punkte aller Gegner
    .column = Bh
metric-tournament_engine-buchholz_of_buchholz =
    .label = Fein-Buchholz
    .description = die Buchholz-Wertung aller Gegner
    .column = FBh
metric-tournament_engine-sonneborn_berger =
    .label = Sonneborn-Berger
    .description = die Punkte der besiegten Gegner und derer, gegen die unentschieden gespielt wurde
    .column = SB
metric-tournament_engine-points_against_opponents =
    .label = Punkte gegen jeden Gegner
    .description = die Punkte gegen jeden Gegner in den Spielen gegen ihn
metric-tournament_engine-progressive_scores =
    .label = Fortschrittswertung
    .description = die Punkte nach jeder Runde, zusammengezählt
    .column = FW
metric-tournament_engine-rounds_won =
    .label = gewonnene Runden
    .description = die Runden, die so viele Punkte wie ein Sieg brachten, durch ein Spiel, kampflos oder durch ein Freilos
    .column = Siege
metric-tournament_engine-round_of_first_loss =
    .label = Runde der ersten Niederlage
    .description = die Runde, in der ein Teilnehmer zum ersten Mal verloren hat
    .column = verloren in
    .cell-unbeaten = -
metric-tournament_engine-round_of_elimination =
    .label = Runde des Ausscheidens
    .description = die Runde, in der ein Teilnehmer ausgeschieden ist
    .column = raus in
    .cell-still-in = -

## Metrics calculators

plugin-tournament_engine-matches_as_side_b =
    .label = Spiele als Seite B
    .description = die als Seite B gespielten Spiele, die im Schach Schwarz hat oder auswärts spielt
plugin-tournament_engine-points =
    .label = Punkte
    .description = für jeden Sieg, jedes Unentschieden und jedes Freilos
    .field-points_for_win = Punkte für einen Sieg
    .field-points_for_draw = Punkte für ein Unentschieden
    .field-points_for_bye = Punkte für ein Freilos
    .field-points_for_bye-description = eine Runde ohne Spiel, z. B. bei einer ungeraden Zahl an Teilnehmern
    .field-points_for_loss = Punkte für eine Niederlage
    .field-points_for_loss-description = ein gespieltes und verlorenes Spiel
    .field-points_for_forfeit_loss = Punkte für eine kampflose Niederlage
    .field-points_for_forfeit_loss-description = ein Spiel, verloren ohne gespielt zu werden, da der Teilnehmer nicht angetreten ist
    .field-points_for_full_point_bye = Punkte für ein beantragtes Freilos mit vollem Punkt
    .field-points_for_full_point_bye-description = eine Runde, die der Teilnehmer mit den Punkten eines Siegs aussetzen wollte
    .field-points_for_half_point_bye = Punkte für ein beantragtes Freilos mit halbem Punkt
    .field-points_for_half_point_bye-description = eine Runde, die der Teilnehmer mit den Punkten eines Unentschiedens aussetzen wollte
    .field-points_for_zero_point_bye = Punkte für ein beantragtes Freilos ohne Punkt
    .field-points_for_zero_point_bye-description = eine Runde, die der Teilnehmer ohne Punkte aussetzen wollte
    .field-points_for_absence = Punkte für eine Abwesenheit
    .field-points_for_absence-description = eine Runde, in der der Teilnehmer abwesend war, ohne ein Freilos zu beantragen
plugin-tournament_engine-points_per_match =
    .label = Punkte pro Spiel
    .description = die in Spielen erzielten Punkte geteilt durch die gespielten Spiele
plugin-tournament_engine-points_by_round =
    .label = Punkte je Runde
    .description = die in jeder Runde erzielten Punkte
plugin-tournament_engine-points_against_opponents =
    .label = Punkte gegen jeden Gegner
    .description = die Punkte gegen jeden Gegner in den Spielen gegen ihn
plugin-tournament_engine-progressive_scores =
    .label = Fortschrittswertung
    .description = die Punkte nach jeder Runde, zusammengezählt
plugin-tournament_engine-rounds_won =
    .label = gewonnene Runden
    .description = die Runden, die so viele Punkte wie ein Sieg brachten, durch ein Spiel, kampflos oder durch ein Freilos
plugin-tournament_engine-wins_draws_losses =
    .label = Bilanz aus Siegen, Unentschieden und Niederlagen
    .description = wie viele Spiele gewonnen, unentschieden gespielt und verloren wurden, und die Freilose
plugin-tournament_engine-points_balance =
    .label = erzielte und erhaltene Punkte
    .description = die Punkte oder Tore aller Spiele, wie die Ergebnisse sie angeben
plugin-tournament_engine-points_difference =
    .label = Punktedifferenz
    .description = die erzielten Punkte oder Tore abzüglich der erhaltenen
plugin-tournament_engine-games_balance =
    .label = gewonnene und verlorene Sätze
    .description = die Sätze aller Spiele, wie die Ergebnisse sie angeben
plugin-tournament_engine-games_difference =
    .label = Satzdifferenz
    .description = die gewonnenen Sätze abzüglich der verlorenen
plugin-tournament_engine-buchholz =
    .label = Buchholz
    .description = die Punkte aller Gegner
plugin-tournament_engine-buchholz_of_buchholz =
    .label = Fein-Buchholz
    .description = die Buchholz-Wertung aller Gegner
plugin-tournament_engine-sonneborn_berger =
    .label = Sonneborn-Berger
    .description = die Punkte der besiegten Gegner und derer, gegen die unentschieden gespielt wurde
    .field-weight_for_win = Gewicht eines besiegten Gegners
    .field-weight_for_win-description = die Punkte dieses Gegners werden damit multipliziert
    .field-weight_for_draw = Gewicht eines Gegners, gegen den unentschieden gespielt wurde
    .field-weight_for_draw-description = die Punkte dieses Gegners werden damit multipliziert
plugin-tournament_engine-round_of_first_loss =
    .label = Runde der ersten Niederlage
    .description = die Runde, in der ein Teilnehmer zum ersten Mal verloren hat
plugin-tournament_engine-round_of_elimination =
    .label = Runde des Ausscheidens
    .description = die Runde, in der ein Teilnehmer ausgeschieden ist

## Ranking criteria

plugin-tournament_engine-higher_points_difference =
    .label = höhere Punktedifferenz
    .description = die erzielten Punkte oder Tore abzüglich der erhaltenen
plugin-tournament_engine-more_points_scored =
    .label = mehr erzielte Punkte
    .description = eine Feinwertung, die Angreifen über Verteidigen stellt
plugin-tournament_engine-higher_games_difference =
    .label = höhere Satzdifferenz
    .description = die gewonnenen Sätze abzüglich der verlorenen
plugin-tournament_engine-more_games_won =
    .label = mehr gewonnene Sätze
    .description = eine Feinwertung, die die gewonnenen Sätze zählt, nicht die verlorenen

plugin-tournament_engine-more_points =
    .label = mehr Punkte
    .description = meist das erste Kriterium; die Punkte legen fest, was jedes Ergebnis wert ist
plugin-tournament_engine-more_points_per_match =
    .label = mehr Punkte pro Spiel
    .description = vergleicht Teilnehmer mit verschieden vielen Spielen, z. B. in verschieden großen Gruppen
plugin-tournament_engine-more_wins =
    .label = mehr Siege
    .description = eine Feinwertung, die Siege über Unentschieden stellt
plugin-tournament_engine-more_rounds_elected_to_play =
    .label = mehr selbst gewählte Runden
    .description = eine Feinwertung gegen beantragte Freilose, Abwesenheiten und kampflos verlorene Partien
    .column-elected = gewählte Runden
    .column-elected-label = Runden, die ein Teilnehmer spielen wollte
plugin-tournament_engine-more_draws =
    .label = mehr Unentschieden
    .description = eine Feinwertung, die Unentschieden über Siege wie über Niederlagen stellt
plugin-tournament_engine-fewer_losses =
    .label = weniger Niederlagen
    .description = eine Feinwertung, die Unentschieden über Niederlagen stellt
plugin-tournament_engine-fewer_matches_played =
    .label = weniger gespielte Spiele
    .description = dasselbe Ergebnis aus weniger Spielen ist besser
plugin-tournament_engine-more_buchholz =
    .label = höhere Buchholz-Wertung
    .description = eine Feinwertung zugunsten derer, die auf stärkere Gegner trafen
    .field-lowest = niedrigste ausgelassen
    .field-lowest-description = wie viele Runden gegen die Gegner mit den wenigsten Punkten ausgelassen werden, 1 für die Streichwertung 1 der FIDE und ihre Median-Wertung 1, zuerst eine Runde, in der der Spieler nicht spielen wollte
    .field-highest = höchste ausgelassen
    .field-highest-description = wie viele Runden gegen die Gegner mit den meisten Punkten ausgelassen werden, 1 für die Median-Wertung 1 der FIDE
    .column-cut = Bh S{ $lowest }
    .column-cut-label = Buchholz-Wertung mit Streichung { $lowest }, { $lowest ->
        [one] die niedrigste Runde ausgelassen
       *[other] die { $lowest } niedrigsten Runden ausgelassen
    }
    .column-median = Bh M{ $lowest }
    .column-median-label = Buchholz-Wertung Median { $lowest }, { $lowest ->
        [one] die niedrigste und die höchste Runde ausgelassen
       *[other] die { $lowest } niedrigsten und die { $lowest } höchsten Runden ausgelassen
    }
    .column-left-out = Bh −{ $lowest }/−{ $highest }
    .column-left-out-label = Buchholz-Wertung, die { $lowest } niedrigsten und die { $highest } höchsten Runden ausgelassen
plugin-tournament_engine-more_buchholz_of_buchholz =
    .label = höhere Fein-Buchholz-Wertung
    .description = eine Feinwertung, falls auch die Buchholz-Wertung gleich ist, nach den Gegnern der Gegner
plugin-tournament_engine-more_sonneborn_berger =
    .label = höhere Sonneborn-Berger-Wertung
    .description = eine Feinwertung zugunsten derer, die stärkere Gegner besiegten oder gegen sie unentschieden spielten
    .field-lowest = niedrigste ausgelassen
    .field-lowest-description = wie viele Runden gegen die Gegner mit den wenigsten Punkten ausgelassen werden, 1 für die Streichwertung 1 der FIDE und ihre Median-Wertung 1, zuerst eine Runde, in der der Spieler nicht spielen wollte
    .field-highest = höchste ausgelassen
    .field-highest-description = wie viele Runden gegen die Gegner mit den meisten Punkten ausgelassen werden, 1 für die Median-Wertung 1 der FIDE
    .column-cut = SB S{ $lowest }
    .column-cut-label = Sonneborn-Berger-Wertung mit Streichung { $lowest }, { $lowest ->
        [one] die niedrigste Runde ausgelassen
       *[other] die { $lowest } niedrigsten Runden ausgelassen
    }
    .column-median = SB M{ $lowest }
    .column-median-label = Sonneborn-Berger-Wertung Median { $lowest }, { $lowest ->
        [one] die niedrigste und die höchste Runde ausgelassen
       *[other] die { $lowest } niedrigsten und die { $lowest } höchsten Runden ausgelassen
    }
    .column-left-out = SB −{ $lowest }/−{ $highest }
    .column-left-out-label = Sonneborn-Berger-Wertung, die { $lowest } niedrigsten und die { $highest } höchsten Runden ausgelassen
plugin-tournament_engine-more_points_in_direct_encounters =
    .label = mehr Punkte im direkten Vergleich
    .description = eine Feinwertung nach den Ergebnissen der Gleichplatzierten gegeneinander
    .field-forfeits_count = kampflose Partien zählen
    .field-forfeits_count-description = ob ein kampflos entschiedenes Spiel als gespielt zählt, wie die FIDE es zählt, wo die Paarungen im Voraus feststehen, wie in einem Rundenturnier, nicht im Schweizer System, in dem die beiden nicht gegeneinander gespielt haben
plugin-tournament_engine-more_progressive_scores =
    .label = höhere Fortschrittswertung
    .description = eine Feinwertung zugunsten derer, die früh punkteten
    .field-first = erste Runden ausgelassen
    .field-first-description = wie viele der ersten Runden ausgelassen werden, 1 für die Streichwertung 1 der FIDE
    .column-cut = FW S{ $first }
    .column-cut-label = Fortschrittswertung mit Streichung { $first }, { $first ->
        [one] die erste Runde ausgelassen
       *[other] die ersten { $first } Runden ausgelassen
    }
plugin-tournament_engine-more_rounds_won =
    .label = mehr gewonnene Runden
    .description = eine Feinwertung nach den gewonnenen Runden, kampflose Siege und Freilose, die so viel wie ein Sieg wert sind, eingeschlossen, außer wenn nur gespielte Spiele zählen
    .field-only_played = nur gespielte Spiele
    .field-only_played-description = ob nur die gespielten gewonnenen Spiele zählen, wie bei den gewonnenen Partien der FIDE, nicht kampflose Siege und Freilose, die so viel wie ein Sieg wert sind, wie bei ihrer Zahl der Siege
    .column-played = gesp. Siege
    .column-played-label = gespielte gewonnene Spiele
plugin-tournament_engine-higher_average_buchholz_of_opponents =
    .label = höhere durchschnittliche Buchholz-Wertung der Gegner
    .description = eine Feinwertung zugunsten derer, deren Gegner auf stärkere Gegner trafen
    .column-average = Bh der Gegner
    .column-average-label = durchschnittliche Buchholz-Wertung der gespielten Gegner
plugin-tournament_engine-more_koya_points =
    .label = mehr Koya-Punkte
    .description = eine Feinwertung für Rundenturniere nach den Punkten gegen die, die mindestens die Hälfte der möglichen Punkte erzielten
    .field-limit = Grenze in Prozent
    .field-limit-description = wie viel der meisten möglichen Punkte ein Gegner braucht, um zu zählen, 50 nach den Regeln der FIDE
    .column-koya = { $limit ->
        [50] Koya
       *[other] Koya { $limit } %
    }
    .column-koya-label = Koya-Punkte, gegen die Gegner mit mindestens { $limit } % der meisten möglichen Punkte
plugin-tournament_engine-more_matches_as_side_b =
    .label = mehr Spiele als Seite B
    .description = eine Feinwertung zugunsten derer, die öfter Schwarz hatten, wie die mit Schwarz gespielten Partien der FIDE
plugin-tournament_engine-more_wins_as_side_b =
    .label = mehr Siege als Seite B
    .description = eine Feinwertung zugunsten derer, die öfter mit Schwarz gewannen, wie die mit Schwarz gewonnenen Partien der FIDE
    .column-won = Siege als B
    .column-won-label = als Seite B gewonnene Spiele
plugin-tournament_engine-earlier_starting_place =
    .label = früherer Startplatz
    .description = eine letzte Feinwertung nach der Reihenfolge am Start, in der die Phase gesetzt wurde
    .field-reversed = umgekehrt
    .field-reversed-description = ob stattdessen der spätere Startplatz höher gereiht wird
plugin-tournament_engine-later_first_loss =
    .label = spätere erste Niederlage
    .description = nach der Runde der ersten Niederlage; nie verloren zu haben ist am besten
plugin-tournament_engine-later_elimination =
    .label = späteres Ausscheiden
    .description = nach der Runde des Ausscheidens; noch dabei zu sein ist am besten

## Templates

plugin-tournament_engine-template-groups_and_knockout =
    .label = Gruppen und K.-o.-Phase
    .description = alle spielen gegen alle anderen ihrer Gruppe, dann spielen die Besten im K.-o.-System weiter
    .phase-group-phase = Gruppenphase
    .phase-knockout = K.-o.-Phase
plugin-tournament_engine-template-rounds_and_knockout =
    .label = Runden und K.-o.-Phase
    .description = einige Runden gegen zufällige Gegner ordnen alle, dann spielen die Besten im K.-o.-System weiter
    .phase-qualification = Qualifikation
    .phase-knockout = K.-o.-Phase
plugin-tournament_engine-template-single_elimination =
    .label = K.-o.-System
    .description = wer ein Spiel verliert, scheidet aus
plugin-tournament_engine-template-double_elimination =
    .label = Doppel-K.-o.-System
    .description = wer ein Spiel verliert, bekommt eine zweite Chance und scheidet erst nach einer zweiten Niederlage aus
plugin-tournament_engine-template-monster_dyp =
    .label = Monster-DYP
    .description = Runden mit einem neu gelosten Partner für jedes Spiel, jeder für sich gewertet
plugin-tournament_engine-template-swiss =
    .label = Schweizer System
    .description = einige Runden, jede zwischen Spielern mit gleich vielen Punkten, wie im Schach
    .phase-swiss = Schweizer System
plugin-tournament_engine-template-round_robin =
    .label = Jeder gegen jeden
    .description = alle spielen gegen alle
plugin-tournament_engine-template-random_rounds =
    .label = zufällige Runden
    .description = einige Runden, jede gegen einen zufällig gelosten Gegner
