# Criteria

A criterion ranks the entrants by a metric; it decides only between entrants
all criteria before it leave tied. Each needs its [metric](metrics.md), which is
calculated with it.

## More points

Usually the first criterion; the points set what each result is worth.

{{#include ../generated/settings/tournament_engine-more_points.md}}

## More points per match

Compares entrants who played different numbers of matches, e.g. in groups of different sizes.

{{#include ../generated/settings/tournament_engine-more_points_per_match.md}}

## More wins

A tie break that ranks winning above drawing: of equal points, more wins rank higher.

{{#include ../generated/settings/tournament_engine-more_wins.md}}

## More rounds elected to play

A tie break against rounds an entrant chose not to play: the half-point and zero-point byes it asked for, the rounds it was absent from and the matches it lost by forfeit count against it, as FIDE's rounds one elected to play (REP). Byes the format allocated and full-point byes count as rounds played. Shown in a column of its own.

{{#include ../generated/settings/tournament_engine-more_rounds_elected_to_play.md}}

## More draws

A tie break that ranks drawing above both winning and losing.

{{#include ../generated/settings/tournament_engine-more_draws.md}}

## Fewer losses

A tie break that ranks drawing above losing.

{{#include ../generated/settings/tournament_engine-fewer_losses.md}}

## Fewer matches played

The same result out of fewer matches ranks higher.

{{#include ../generated/settings/tournament_engine-fewer_matches_played.md}}

## Higher points difference

The points or goals scored minus those conceded. Needs a match format with a score.

{{#include ../generated/settings/tournament_engine-higher_points_difference.md}}

## More points scored

A tie break that ranks attacking above defending. Needs a match format with a score.

{{#include ../generated/settings/tournament_engine-more_points_scored.md}}

## Higher games difference

The games won minus those lost. Needs a match format with games.

{{#include ../generated/settings/tournament_engine-higher_games_difference.md}}

## More games won

A tie break counting the games won, not those lost. Needs a match format with games.

{{#include ../generated/settings/tournament_engine-more_games_won.md}}

## More Buchholz

A tie break favouring those who met stronger opponents: the points of all opponents, in a Monster DYP less those of the partners.

It can leave out the rounds against the weakest and the strongest opponents, as FIDE's modifiers do: Buchholz cut 1 leaves out the lowest, cut 2 the two lowest, median 1 the lowest and the highest, median 2 the two of each. A round the player chose not to play (a bye asked for, a forfeit lost) is left out first. In a Monster DYP a round is its whole match, both opponents and the partner. List the criterion twice to rank by the cut Buchholz and then the whole one. A cut Buchholz shows in a column of its own, in the place of the criterion, headed as FIDE abbreviates it (Bh C1 for cut 1, Bh M1 for median 1); it shows wherever the Buchholz shows.

{{#include ../generated/settings/tournament_engine-more_buchholz.md}}

## Higher average Buchholz of opponents

A tie break favouring those whose opponents met stronger opponents: the average Buchholz of the opponents played, forfeits left out, as FIDE's average of opponents' Buchholz (AOB), shown in a column of its own, rounded to two decimals; the ranking compares the exact average. An entrant who played nobody ranks last. Rankings compared across groups stay tied. Not for a Monster DYP, where it often favours the weaker player.

{{#include ../generated/settings/tournament_engine-higher_average_buchholz_of_opponents.md}}

## More Buchholz of Buchholz

A tie break for when the Buchholz is level too, by the opponents’ opponents. Not for a Monster DYP, where it often favours the weaker player.

{{#include ../generated/settings/tournament_engine-more_buchholz_of_buchholz.md}}

## More Sonneborn-Berger

A tie break favouring those who beat or drew stronger opponents.

Like more Buchholz, it can leave out the rounds against the weakest and the strongest opponents (FIDE's cut and median); of several opponents of the fewest points, the round that added the least is left out. A cut Sonneborn-Berger shows in a column of its own too (SB C1, SB M1).

{{#include ../generated/settings/tournament_engine-more_sonneborn_berger.md}}

## More points in direct encounters

A tie break by the results of the tied entrants against each other, as FIDE's direct encounter: the points each scored against the others tied with it count, averaged where two met more than once; a forfeit counts as if the match had been played, as FIDE counts it where the pairings are given in advance, as in a round robin. In a Swiss system, where two who met only by forfeit have not met and may still be paired, leave it out (expert setting). If all of them met each other, these points rank them; otherwise an entrant ranks ahead of the others only if none of them could catch up by winning the matches not played, and so on. Entrants still tied are ranked again by their matches among themselves alone. Rankings compared across groups stay tied.

{{#include ../generated/settings/tournament_engine-more_points_in_direct_encounters.md}}

## More Koya points

A tie break for round robins by the points scored against the opponents who scored at least half the points possible, as FIDE's Koya system (KS); forfeits count. The most points possible are those of a win in every match of the entrant that played the most so far. The limit can be raised or lowered (FIDE's modifier, e.g. KS-L40 for 40 percent). The Koya points show in a column of their own. Rankings compared across groups stay tied.

{{#include ../generated/settings/tournament_engine-more_koya_points.md}}

## More progressive scores

A tie break favouring those who scored early, by the points after each round added up.

It can leave out the first rounds, as FIDE's cut 1 leaves out the first; such a cut shows in a column of its own (PS C1).

{{#include ../generated/settings/tournament_engine-more_progressive_scores.md}}

## More rounds won

A tie break by the rounds won, as FIDE's number of wins (WIN): a forfeit or a bye counts where it scored as many points as a win. Unlike more wins, it counts such byes. With *only matches played*, it counts only the matches won as played, as FIDE's games won (WON), shown in a column of its own.

{{#include ../generated/settings/tournament_engine-more_rounds_won.md}}

## More matches as side B

A tie break favouring those who played black more often, as FIDE's games played with black (BPG), where the sides have roles.

{{#include ../generated/settings/tournament_engine-more_matches_as_side_b.md}}

## More wins as side B

A tie break favouring those who won with black more often, as FIDE's games won with black (BWG), where the sides have roles; shown in a column of its own.

{{#include ../generated/settings/tournament_engine-more_wins_as_side_b.md}}

## Earlier starting place

A last tie break by the order of the start: the place an entrant started its group in, which is how the format seeded it (by rating where the registration was ordered by rating, else by lot), as FIDE's tournament pairing number (TPN). It never leaves a tie within a group; reversed, the later place ranks higher. Rankings compared across groups stay tied.

{{#include ../generated/settings/tournament_engine-earlier_starting_place.md}}

## Later first loss

By the round of the first loss; never having lost is best. For a single elimination.

{{#include ../generated/settings/tournament_engine-later_first_loss.md}}

## Later elimination

By the round of elimination; still being in is best. For a double elimination.

{{#include ../generated/settings/tournament_engine-later_elimination.md}}
