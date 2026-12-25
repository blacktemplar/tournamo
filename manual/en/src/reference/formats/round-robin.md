# Round robin

Everyone plays everyone else once. All rounds are scheduled at the start: with
`n` entrants, `n − 1` rounds where `n` is even, and `n` rounds where it is odd,
each entrant then having a bye in one of them.

The rounds are those of FIDE's *Berger tables*, as many clubs use them: the
pairings, the order of the rounds and who is on which side. Who has which number
of the table is drawn by lot, but so that the two best seeds meet in the last
round. Where entrants are seeded by a rating, e.g. in groups, the match everyone
waits for comes last. With an odd number of entrants, the highest number of the
table is the bye.

Everyone is on side A and on side B equally often but for one match, e.g. white
and black, and never on the same side more than twice in a row. With late
entrants it is not always that even.

## The standings

Suggested: **more points**, then [the score](../match-formats.md#the-score-in-the-standings),
if one is entered, then **more Sonneborn-Berger** (who scored against the
stronger opponents), showing the wins, draws and losses. A bye scores no
point here, since every entrant has one with an odd number, and it would add the
same to every total.

## Settings

{{#include ../../generated/settings/tournament_engine-round_robin.md}}

The number of rounds follows from the number of entrants. For fewer rounds, see
[Random rounds](random-rounds.md).

## Absences, withdrawals and late entrants

**Absences:** The matches of the rounds missed are lost by forfeit; no bye can be asked for.

Since every round is scheduled at the start, an absent entrant cannot be left
out of a round: their matches of those rounds without a result are lost by
forfeit as soon as they are marked absent.

**Withdrawals:** The matches left are lost by forfeit.

**Late entrants:** Plays everyone: in the byes, in rounds added for matches moved to make room, else in catch-up matches.

A late entrant plays everyone, fitted into the rounds:

- In a round where someone has a bye, they play that entrant.
- Joining an even number of entrants, two rounds are added: in a round not
  under way yet, a match moves to one of the new rounds to make room, the late
  entrant playing one side of it and the other side getting a bye.
- Where neither fits, they play a *catch-up* in a round already played or under
  way, marked “catch-up”, which their opponent plays besides their match of that
  round. *Matches* has one match of each entrant ready at a time.

Rounds added come after the others, so the top two may then meet before the last
round.

Catch-ups are kept as few as possible, at the price of more byes later; the
rounds stay as many as the group needs, unless the catch-ups do not fit. A round
is *under way* once a match of it has a result, or while it is the first with
a match to play.

## Correcting a result

Any result can be corrected in place (*Keep the matches*): the rounds do not
depend on the results.
