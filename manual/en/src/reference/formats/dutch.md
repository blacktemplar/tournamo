# Dutch system

The Swiss system of FIDE's rules for chess (C.04.3), as the reference program
bbpPairings pairs it: every round, players of the same score meet, nobody
meets the same opponent twice, and colours alternate. Side A of a match, the
one named first, plays white: a light square stands before it in the lists of
matches, a dark one before black. From round 2 on, the points a player had
before the round stand after the name.

## How the rounds are paired

- **Each round is paired when you ask for it**: *Pair round 1* under the
  matches, once the phase has started, and *Pair round 2* and so on once the
  round before has every result (see [Pairing a round](../../running/results.md#pairing-a-round)).
  Until then, absences, byes asked for and late entrants still count for it.
- **Round 1** is paired by the order the phase seeds its entrants in (by rating, where they have one): the top half against the bottom
  half, the first against the first of the lower half, and so on. The colours
  alternate from board to board, the top player getting the colour of *White
  for the top player*, or one drawn by lot.
- **Every later round** is paired by the rules of the Dutch system: players are paired in score groups from the
  highest score down, as many as possible within their group, the rest moved
  down to the next one; of the pairings that allow, the one balancing colours
  and avoiding the same players floating up or down again is taken. Two
  players never meet twice, and two players who must both get the same colour
  meet only in the last round, among the leaders.
- **With an odd number of players**, one gets the bye: of the lowest score the
  others leave pairable, never someone who had a bye already or won a match
  without playing it. It is worth the *points for a bye*, a win by default.
- **The colours** of a pair follow what each player played: the colour they
  played less, or the other one than last; where both want the same, the one
  wanting it more gets it.
- **For a sport without colours**, set the phase's *Roles of the sides* to no
  (an expert setting, yes for the Dutch system): the colours then decide
  nothing, so two players may meet whatever they played, and of the pairings
  within the score groups the one with the fewest players floating up or down
  again is taken. The sides still alternate as the colours would.
- **Pairing by colours** (an expert setting) follows the roles of the sides
  unless set otherwise: set it to no where the sides have roles that need not
  alternate, such as a home side named but not balanced.

The phase ends after its *Rounds*. Where no pairing fits the rules any more
(e.g. more rounds than a small field can play without rematches), no further
round is paired and the phase ends early.

## How many rounds

With few players and many rounds, whether every round finds a pairing depends
on the results. These numbers of rounds are as good as always played to the end:

| Players | Rounds |
| --- | --- |
| 2 | 1 |
| 3 to 6 | 3 |
| 7 or 8 | 5 |
| 9 or 10 | 7 |
| 11 or 12 | 9 |
| more | 3 fewer than players, an odd number counted as one more |

With more rounds set, *Start* asks first whether to start all the same, since the
phase may end early, and the phase's *Settings* warn of it while a round is left
to pair; fewer rounds can be set there then too. The numbers come from simulated tournaments, of which fewer than one in a
hundred ended before. The one exception: 10 players over 7 rounds where most
matches are drawn, which ended early in about one of twenty with 70 % draws.

## The standings

Suggested: **more points**, then **more Buchholz** without the lowest round
(Buchholz cut 1), the whole **more Buchholz**, **more Sonneborn-Berger** and
**more points in direct encounters**, forfeits left out (two who met only by
forfeit have not met in a Swiss system), as chess tournaments commonly rank,
showing the wins, draws and losses.

## Settings

{{#include ../../generated/settings/tournament_engine-dutch.md}}

## Absences, withdrawals and late entrants

**Absences:** The rounds not paired yet are paired without them, with the bye asked for.

A round not paired yet is paired without the absent player, and they get the
bye asked for: worth a win, a draw or nothing, or absent. A round already
paired cannot leave them out: their match is lost by forfeit.

**Withdrawals:** The rounds after are paired without them.

**Late entrants:** Plays from the next round paired, the rounds before count as chosen.

A late entrant is paired from the next round paired, and the rounds paired
before count for them as absent or as the bye chosen. A late entrant added
before *Pair round* plays the round it pairs.

## Correcting a result

Any result can be corrected in place (*Keep the matches*): the rounds paired
after it stay as they are, as FIDE's rules keep them. *Pair again* pairs a later
round anew instead, while it has no results that no longer fit.
