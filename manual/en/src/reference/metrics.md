# Metrics

A metric is a number calculated for each entrant from the results, e.g. the
points. Criteria rank by them; the standings show them as columns.

A forfeit counts as a match won or lost wherever matches are counted (wins and
losses, points, points per match), but the balances of points and games leave
it out, since nothing was played.

## Points

Scored for every win, every draw and every bye, as set below. A loss by forfeit and each kind of absence score apart, so that e.g. a forfeit can cost a point.

{{#include ../generated/settings/tournament_engine-points.md}}

## Points per match

The points scored in matches divided by the matches played; byes do not count.

{{#include ../generated/settings/tournament_engine-points_per_match.md}}

## Points by round

The points scored in each round, as the points above give them. The standings do not show them: they are what pairing by the points an entrant had before a round reads.

{{#include ../generated/settings/tournament_engine-points_by_round.md}}

## Win-draw-loss record

How many matches were won, drawn and lost, and the byes. The column shows the
record as wins-draws-losses, e.g. 2-1-0, and the byes of every kind after it
where there were any, e.g. 2-1-0 +1 bye; a round missed without a bye does not
count.

{{#include ../generated/settings/tournament_engine-wins_draws_losses.md}}

## Points scored and conceded

The points or goals of all matches, as the results say.

{{#include ../generated/settings/tournament_engine-points_balance.md}}

## Points difference

The points or goals scored minus those conceded.

{{#include ../generated/settings/tournament_engine-points_difference.md}}

## Games won and lost

The games, or sets, of all matches, as the results say.

{{#include ../generated/settings/tournament_engine-games_balance.md}}

## Games difference

The games won minus those lost.

{{#include ../generated/settings/tournament_engine-games_difference.md}}

## Buchholz

The points of all opponents, as chess counts it: whoever met stronger opponents has more.

In a [Monster DYP](formats/monster-dyp.md), where partners change and everyone is ranked on their own, each match counts the points of both opponents less those of the partner: a strong partner makes a match easier. Whoever was a partner or an opponent twice counts twice. The value can be negative.

Rounds not played count as FIDE's tie-break rules (in force since 1 March 2026) count them:

- A **bye** counts as a game against an opponent with the player's own points, but at most the points of a draw in every round.
- A **forfeit**, won or lost, counts as a game against an opponent with the player's own points, but at most those of the opponent drawn (in a Monster DYP, what the match drawn would have counted).
- For the Buchholz of their opponents, a **bye a player asked for** after which they played no more (or in the last round) counts as a draw, whatever it gave them.

A phase of a competition saved with an earlier version counts as it did then, until the phase is edited: one of 0.6.0 every opponent of a Monster DYP and no partner, an older one also a bye as no opponent and a forfeit as a game played.

{{#include ../generated/settings/tournament_engine-buchholz.md}}

## Buchholz of Buchholz

The Buchholz of all opponents. It is of no use in a Monster DYP, where it takes no account of the partners and often favours the weaker of two players.

{{#include ../generated/settings/tournament_engine-buchholz_of_buchholz.md}}

## Sonneborn-Berger

The points of the opponents that were beaten, plus half of those of the opponents played to a draw (the weights below). In a Monster DYP, the partner's points are subtracted from those of the opponents first, as for the Buchholz.

Rounds not played count as for the Buchholz above, each weighted by the result its points correspond to: a bye worth a win counts its opponent fully, one worth a draw half, one worth less not at all.

{{#include ../generated/settings/tournament_engine-sonneborn_berger.md}}

## Points against each opponent

The points an entrant scored against each opponent, as the scoring counts them, those of the matches played apart from those of forfeits. What more points in direct encounters ranks by (without forfeits) and more Koya points (with them).

{{#include ../generated/settings/tournament_engine-points_against_opponents.md}}

## Progressive scores

The points an entrant had after each round, added up, as FIDE's sum of progressive scores: points scored early count in every round after. Every round up to the last one played so far counts, a round not played with the points the entrant had then.

{{#include ../generated/settings/tournament_engine-progressive_scores.md}}

## Rounds won

The rounds in which an entrant scored as many points as a win gives, by a match, a forfeit or a bye, as FIDE's number of wins (WIN); also the matches won as played, as its games won (WON).

{{#include ../generated/settings/tournament_engine-rounds_won.md}}

## Matches as side B

The matches an entrant played as side B, which plays black in chess or away, and how many of them it won, as FIDE's games played and won with black (BPG, BWG); a forfeit is no match played. It means something only where the sides have roles.

{{#include ../generated/settings/tournament_engine-matches_as_side_b.md}}

## Round of the first loss

The round in which an entrant lost for the first time.

{{#include ../generated/settings/tournament_engine-round_of_first_loss.md}}

## Round of elimination

The round in which an entrant was knocked out.

{{#include ../generated/settings/tournament_engine-round_of_elimination.md}}
