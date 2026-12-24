# Groups, draw and seeding

A phase can be played in several groups, each on its own in the same format.
The *draw* deals the entrants to the groups; the *seeding* orders those of each
group, which a knockout seeds its bracket by. Both show in the form of a phase
from the level *Expert*.

The entrants come in the order of their source: the registration by rating,
the places of an earlier phase in order.

## The draw

### Back and forth

The groups get the entrants in turn, in their order, back and forth (1, 2, 3,
3, 2, 1, …): the best end up in different groups.

{{#include ../generated/settings/tournament_engine-snake.md}}

### At random

Every entrant to a group by lot.

{{#include ../generated/settings/tournament_engine-random.md}}

### In blocks

The best into the first group, the next into the second, and so on. Groups dealt
in blocks are levels, each playing for places of its own, e.g. knockouts A and B
for places 1–4 and 5–8.

{{#include ../generated/settings/tournament_engine-blocks.md}}

## Groups side by side

Groups not dealt in blocks stand side by side: the firsts of all groups come
first, then the seconds, and so on, those tied within one place placed by lot.
Where a later phase takes only some of one place, e.g. the best two of three
thirds, they are compared by *compared across groups by*, suggested for formats
ranking by points: the points per match, which suit groups of different sizes,
then the points, then [the score](match-formats.md#the-score-in-the-standings),
if one is entered.

## The seeding

### By rank

The entrants are seeded by their places in the phases before, or else by
rating; those without a rating by lot.

{{#include ../generated/settings/tournament_engine-seeded_in_order.md}}

### At random

The entrants are seeded by lot.

{{#include ../generated/settings/tournament_engine-seeded_at_random.md}}

### Groups kept apart

For a knockout of the best of several groups: entrants of one group meet as late
as possible.

{{#include ../generated/settings/tournament_engine-group_winners_apart.md}}
