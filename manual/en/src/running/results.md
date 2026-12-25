# Entering results

*Matches* lists the matches to play now, and each phase its matches round by
round under *Rounds* (see [What a phase shows](views.md)). There are several
ways to report a result:

- **In the row of the match**: choose the side that won, or *Draw* where the
  format allows draws. A match format with scores (e.g. sets) has fields for
  them right there.
- **Typed in**: in the field above the matches (`/` takes you there; on a
  phone, open *Type in results* first), type the number of the match and the
  winner's side, `3 1` for the left side of match 3, `3 2` for the right one,
  `3 x` for a draw; or part of the winner's name, e.g. `ali`, with the number
  of the match where the name fits several (`ali 5`): in a round robin, which
  schedules every round at once, it fits one match of each round, so the
  number is needed; the matches ready are listed first. Scores follow, the left
  side's first after a number, the winner's first after a name: `3 21-17 19-21`,
  `ali 21-17`. Below the field, Tournamo says which match it would report and
  how, before you confirm.
- **In the bracket** of a knockout: choose the winner; where the match format
  enters scores, choosing the match opens the dialog.
- **In the dialog** (*Enter result*, *Details* beside the fields of a score,
  or *…* beside the buttons of a match): every value of the match format, and
  whether a side did not turn up (*Forfeit*).

The standings follow every result. Tournamo then says what the result did: in a
knockout who moves on to which round, who drops into the loser bracket and who
is out, or who is second, third or fourth after a match that decides it (a
final, the match for third place); once a round or a group has every result,
that it is finished, and which round to pair next where the phase pairs each
round when asked; once the phase is finished, who won it.

## Scores and what they decide

A [match format](../reference/match-formats.md) that enters scores suggests the
result from them: the side with more points, or more games won. A score that
looks like a typo (e.g. 25–3 in a game to 21) is pointed out but taken as
entered, since the referee decides. In the dialog, *Override result* chooses a
result other than the one the scores suggest, e.g. a match awarded to the side
that lost on the court. In a knockout, which takes no draws, a tied score decides
nothing: choose the winner there, e.g. of the penalties, or type it after the
score, e.g. `3 2-2 1`.

## Forfeits

A side that did not turn up loses by forfeit: in the dialog, under *Forfeit*,
choose who did not turn up, or *Neither turned up* where both sides lose. A win
by forfeit counts as a win and a loss by forfeit as a loss, scored as the
[points](../reference/metrics.md#points) say; the balances of points or games
leave a forfeit out, since nothing was played. Where a side is
[absent](absences.md) from a round, Tournamo enters its forfeits itself.

## Pairing a round

A Swiss system (the [Dutch system](../reference/formats/dutch.md), a
[Monster DYP](../reference/formats/monster-dyp.md) drawn by points) pairs each
round on the results of the rounds before, so it pairs a round only when you
ask for it: *Pair round N*, above the matches to play and below the round
before, once that round has every result, and right after the start for round
1. Until then the round can still
be prepared: [absences](absences.md) and byes asked for,
[withdrawals](withdrawals.md) and [late entrants](late-entrants.md) all count
for it. The button names who is absent from the round. Where the phase has
groups, each group pairs its rounds on its own. Where no pairing fits the rules
any more, the phase ends there, and its *Rounds* and *Settings* say so. To reopen
a result or set fewer rounds after that, first take back the round without a
pairing with *Unpair round N*, in the menu of the last round.

*Unpair round N*, in the *Round* menu above the matches in the phase's
*Rounds* (with groups, the *…* of the group's card), takes the pairing back while none of the round's matches has a
result, e.g. to mark someone absent from it who left in the meantime; then pair
it again. A result of the round before can be reopened only once the round
after it is unpaired, since that round was paired on it;
[changing it](mistakes.md#a-result-entered-wrongly) needs no unpairing.

## Changing the matches of a round

*Change matches*, in the same menu, changes the matches of the round shown by
hand, e.g. so that two members of a club do not meet, or to undo a pairing
mistake: pick two teams and *Swap* them, each taking the other's place, in a
match, on a side, or with a bye; swap as often as needed, then *Change
matches*. A warning names two teams that also meet in another round, earlier or
later, e.g. *Eva and Ann also meet in round 1*; the change can be made all the
same. Matches with a result stay as they are, and later rounds
are paired on the matches as changed. *Undo* changes them back. This works in
formats that pair round by round or schedule every round at the start (Swiss
systems, round robins, random rounds), not in a knockout, which keeps its
bracket.

## Byes

Where a round leaves an entrant without an opponent, e.g. with an odd number of
entrants, the entrant has a *bye*: they move on without a match and score as the
phase says, e.g. the points for a bye. A bye counts once the entrant has played
every round before it.
