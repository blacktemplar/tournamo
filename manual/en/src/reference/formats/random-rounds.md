# Random rounds

Some rounds of a round robin, drawn by lot: everyone plays the same number of
matches and nobody meets anyone twice. For many entrants and little time,
e.g. a qualification before a knockout. All rounds are scheduled at the start.

With an odd number of entrants, one entrant has a bye in every round, and no
entrant has two. More rounds than a full round robin has give the full round
robin. Raising the number of rounds after the start keeps the rounds drawn and
adds new ones.

The rounds are the first ones of FIDE's *Berger tables*, who has which number
drawn by lot. Everyone is about equally often on side A and on side B, e.g.
white and black: at most two matches more on one than on the other, with late
entrants sometimes more.

## The standings

Suggested: **more points**, then [the score](../match-formats.md#the-score-in-the-standings),
if one is entered, then **more Buchholz** (the points of the opponents
met), **more Sonneborn-Berger** and **more Buchholz of Buchholz**, as tie breaks
telling apart who met stronger opponents, since everyone met different ones.

## Settings

{{#include ../../generated/settings/tournament_engine-random_rounds.md}}

## Absences, withdrawals and late entrants

**Absences:** The matches of the rounds missed are lost by forfeit; no bye can be asked for.

**Withdrawals:** The matches left are lost by forfeit.

**Late entrants:** The rounds stay as many; plays the bye of a round or one side of a match split by lot, and misses the rounds under way where nothing fits.

A late entrant is fitted into the rounds there are, without adding any:

- In every round where someone has a bye, they play that entrant (with an odd
  number of entrants, every round).
- In each round not under way yet that is left, an open match is split, chosen
  by lot: the late entrant plays one side, the other side gets a bye. Nobody
  meets anyone twice, gets a second bye, or plays more matches than the others.
- A round under way where they play nobody they miss, as absent, worth nothing.

A round is *under way* once a match of it has a result, or while it is the
first with a match to play: so before any result, round 1 is under way.

## Correcting a result

Any result can be corrected in place (*Keep the matches*): the rounds do not
depend on the results.
