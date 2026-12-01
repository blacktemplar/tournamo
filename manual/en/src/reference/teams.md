# Teams

A phase can be played between teams instead of single entrants. The standings,
the matches and the ranking name a team by its members, and a result can be
typed in with the name of either.

A team stays together in the phases after it, unless a later phase splits it
up. Only a phase splitting teams up takes teams of different sizes, e.g. the
pairs of a DYP and the best of the registration. The
[Monster DYP](formats/monster-dyp.md) draws new partners for every match, so it
takes single entrants only.

## Unchanged

The default: everyone plays as they come in, on their own from the
registration, in their team from a phase played in teams.

{{#include ../generated/settings/tournament_engine-keep.md}}

## Drawn pairs

At the start of the phase, the entrants are drawn into pairs by lot, which play
together throughout, as in a DYP (draw your partner). Needs an even number of
entrants.

{{#include ../generated/settings/tournament_engine-random_pairs.md}}

## Best with worst

The first is paired with the last, the second with the second last, and so on:
from the registration in the order of the ratings (by lot where there are
none), from a phase by its places. Needs an even number of entrants.

{{#include ../generated/settings/tournament_engine-best_with_worst.md}}

## Everyone on their own

Teams of a phase played in teams are split up, so their members play on their
own: e.g. a DYP, then a knockout played singles for the one winner. From the
registration, the same as unchanged.

{{#include ../generated/settings/tournament_engine-split.md}}
