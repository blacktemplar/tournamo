# Monster DYP

“Draw your partner”, as played in foosball: every round, the entrants are drawn
into teams of two, and every team plays another drawn team. Everyone is ranked
on their own, scoring the result of every match their team played.

Where the number of entrants is not a multiple of four, those left over sit the
round out with a bye. They are always drawn from those who sat out the fewest
rounds, so the numbers of matches played differ by at most one, and nobody sits
out two rounds in a row where someone else with as few byes can. A Monster DYP
needs at least four entrants.

The draw is random, but avoids teaming up two entrants more often than *Rounds
with the same partner*, and letting two entrants play against each other more
often than *Rounds against the same opponent*, as far as it finds a way to.

## Two ways to draw

- **All rounds at the start** (the default): every round is drawn when the phase
  starts.
- **Opponents by points**, as in the Swiss system: each round is drawn when you
  ask for it (*Pair round 1*, and each next one once the round before has every
  result, see [Pairing a round](../../running/results.md#pairing-a-round)), and teams play teams with as many points together,
  as far as the limits on opponents allow; of those with equally many byes who
  did not sit out the round before, those with the fewest points sit out. From
  round 2 on, the points a team had together before the round stand after its
  names in the lists of matches.

## The standings

Suggested: **more points**, then [the score](../match-formats.md#the-score-in-the-standings),
if one is entered, showing the wins, draws and losses. Sitting a round
out scores like a win by default, so the matches played need no tie break.

To separate players still level, add [more Buchholz](../criteria.md#more-buchholz):
it counts the points of the opponents less those of the partners, so it favours
those who had the harder matches. After a few rounds it says little: it is only
somewhat better than drawing lots.

## Settings

{{#include ../../generated/settings/tournament_engine-monster_dyp.md}}

## Absences, withdrawals and late entrants

**Absences:** By points: the rounds not drawn yet are drawn without them, with the bye asked for. Drawn at the start: their team loses by forfeit.

Drawn by points, a round not drawn yet is drawn without the absent entrant,
and they get the bye asked for: worth a win, a draw or nothing, or absent.
With fewer than four present, everyone present sits the round out.
Drawn at the start, they cannot be left out: their team loses the matches of
those rounds by forfeit, which their partner loses with them.

**Withdrawals:** By points: the rounds after are drawn without them. Drawn at the start: their team loses the matches left by forfeit.

**Late entrants:** By points: plays from the next round drawn, the rounds before count as chosen. Drawn at the start: not possible.

Drawn by points, a late entrant plays from the next round drawn, and the rounds
drawn before count for them as absent or as the bye chosen. A late entrant
added before *Pair round* plays the round it draws. Drawn at the start, the rounds leave no room, and
no late entrant can join.

## Correcting a result

Any result can be corrected in place (*Keep the matches*): rounds drawn stay as
they are, also when drawn by points.
