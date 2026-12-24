# Match formats

The match format of a phase says what is entered for a match: only who won, a
score, or games. It never refuses a result for breaking a sport's rules: what
looks like a typo is pointed out, and the result is taken as entered.

## Winner only

Who won a match, or that it was drawn where the format allows draws, without a
score. Ranking by points difference or games is not possible with it.

{{#include ../generated/settings/tournament_engine-winner_only.md}}

## Score

The points or goals each side scored. The side with more wins; equal scores are
a draw where the format allows draws. With a *winning score*, e.g. 21, any score
but the winner having it, or more while winning by one or two, is pointed out as
a possible typo.

{{#include ../generated/settings/tournament_engine-scored.md}}

## Best of games

A match of games (or sets), each decided by its score: the side winning most
games wins, e.g. best of 3: two games won. Each game's score is entered; a game
not needed stays empty. A draw entered for a best of an odd number of games is
pointed out, unless a drawn game makes it one.

{{#include ../generated/settings/tournament_engine-best_of.md}}

## The score in the standings

Where a score is entered, a round robin, random rounds and a Monster DYP suggest
breaking ties of the points by it, before their other tie breaks: first by the
higher games difference where a match has games, then by the higher points
difference and more points scored. The same goes for entrants [compared across
groups](groups.md#groups-side-by-side). The Dutch system and the knockouts do not
rank by the score, unless you add it to the order of the standings.
