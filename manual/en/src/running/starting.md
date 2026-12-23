# Starting

*Start* fixes the entrants, orders the registration by rating (by lot where
ratings are equal or missing) and starts every phase that takes its entrants
from the registration: each forms its teams, deals its groups, and schedules
its matches.

The start then shows the draw: the phase started in its *Bracket*, *Cross table*
or *Rounds*, whichever shows who meets whom (see [What a phase shows](views.md));
where several phases start at once, the *Overview*. Starting a later phase shows
its draw in the same way.

## What is drawn

Everything drawn by lot (the order of equal ratings, the groups, drawn pairs,
the rounds of random rounds or a Monster DYP) is fixed when the competition is
created. Undoing the start and starting again draws the same, so a draw cannot
be repeated until it suits someone; it changes only with what it is drawn of,
e.g. the entrants or the phase.

## A phase after another

A phase taking places of earlier phases starts once they are finished:
*Start* with its name appears above it. Where the places taken end in a tie
that nothing in the order of the standings breaks, Tournamo asks first: *Start
anyway* decides the tie by lot; to decide it otherwise, cancel and add a
criterion to the order of the standings of the phase before.

Until then, its *Start* says what is still to be played: of groups, the groups
with matches left and how many each has; of a phase without groups, e.g. a
knockout, the matches left by number, or how many where there are more than
three.

## A phase too small or too large

A phase that cannot be played with the entrants it gets does not start, and
says why: e.g. drawn pairs need an even number, a Monster DYP at least four.
Where a phase would be very long, e.g. a round robin of a hundred entrants, its
form warns, and says how many rounds and matches it takes.

A Swiss set to play more rounds than its players are sure to have pairings for
says "up to" as many, and *Start* asks first, since it may end early (see [Dutch
system](../reference/formats/dutch.md#how-many-rounds)): add more entrants,
change the rounds or the format, or *Start anyway*. The number of rounds can still
be changed while it runs, in its *Settings*, which warn as long as it may end
early.

## Undoing the start

The start is undone like any action, with *Undo*, or with *Undo the start*
above the phases, which asks first: the competition goes back to its setup,
where entrants and phases can be changed again. A later phase's start is undone
under that phase once its matches are reopened.
