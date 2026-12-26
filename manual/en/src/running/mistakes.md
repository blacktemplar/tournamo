# Fixing mistakes

## A result entered wrongly

The pencil by the match (*Edit result*) opens its result, so that only what was wrong needs
changing. The results reported after it stay as long as they still fit, e.g. in
a knockout as long as the same side won.

An open match of a knockout that this one leads to simply gets the other winner.
Where a round paired since would be paired differently, or a phase started
since would start with other teams, matches or sides, Tournamo asks first and
names them:

- **Keep the matches** changes this result alone: everything after it stays as it
  is, even where it would have come out otherwise, and the standings count the
  corrected result. A knockout takes this only with the same winner, e.g. to
  correct a score. If the next phase has started, it keeps its entrants, and
  the ranking and the medals go by who plays there: an entrant only now in a
  qualifying place is ranked first of those who did not go on. Another phase
  started later, e.g. for the places after, takes them from those left.
- **Pair again** or **Start again** changes the result and draws those rounds or
  phases anew, as if it had been entered so from the start.
- **Cancel** changes nothing.

Where a later result would no longer fit (e.g. a knockout's next match was
played by the other side), Tournamo names the matches in the way, and nothing is
drawn anew: keep the matches, where that is offered, or reopen those first, then
change this one.

The arrow back by it (**Reopen match**) takes the result back, to be entered anew; the match is open again.
A match decided by an [absence](absences.md) has no arrow: its result goes with
the absence, until you edit it.

## Undo and redo

*Undo* takes back the last action, *Redo* does it again: a result, a phase
added, the start, an absence, everything that changes the competition. A result
undone stays entered in its match, so it can be reported again with a click.

Undo goes back only as far as the page was open: reloading the page or leaving
the competition forgets what could be undone, though not what was done.
Reopening a match works at any time, and so does undoing the start of a phase
once its matches are reopened.

## Refusals

Tournamo never leaves a competition inconsistent. Where a change would
contradict results already reported (undoing an absence whose forfeits were
followed by later matches, editing a phase so that played matches no longer
exist, changing a result that later matches depend on), it is refused, and the
refusal names every match in the way. Take those back first, or choose a change
that fits them. Where only
[matches changed by hand](results.md#changing-the-matches-of-a-round) are in the
way, it names their round.
