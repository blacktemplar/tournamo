# What a phase shows

A competition has its places: its *Overview*, its *Entrants*, each of its
phases and, once started, its *Matches* and its *Ranking*. Where the screen has
room they are listed on the left, the matches with how many can be played now,
each phase with how many of its matches are played; on a phone the bar at the
bottom leads to the overview, the matches, the phases (straight to the only
one) and the entrants, and the arrow on top of a phase back to the list of
phases. Before the start, *How it is played* (on a phone the tab of the phases)
is where the phases are set up.

## Overview

The home of a competition. Before the start, a checklist: *Entrants* (ticked
once there are two), *How it is played* (ticked once a phase starts with the
competition), each leading to its page, and *Start*, which says why it cannot
start yet, or how many rounds and matches the first phase takes. What is set up
on a page and not added yet stays while another one is looked at.

Once started, *Needs you now*: the rounds to pair, the phases that can start
(with a tie their cut goes through, which the lot would decide), and how many
matches are ready to play, leading to *Matches*. Beside it the phases, each
with its state, its round (*Round 2 of 5*, or *Round 2* where the results
decide how many there are) and how many of its matches are played, drawn as a
bar, and of a phase in groups how far each group is; the matches of the rounds
to come count too, also before their entrants are known. Once finished, who won
and the podium.

## Matches

What is being played and what to play next, of every phase under way: the start,
and starting a phase, open it. On top, what a phase needs before its matches go
on: *Pair round N* where a round is to be paired, a phase that can start. Below,
the matches being played (*Playing*, see [Starting a
match](results.md#starting-a-match)), then *Upcoming*, all other matches without
a result, with how many of them are ready. They come in the order they are best
played in, so that no group holds up the end:

1. first the next match of the players with the most matches left in their group,
   since a player plays one match at a time and the group cannot finish before
   they have played them all, e.g. those of a group of five before those of a
   group of four, said by the match (“3 matches left each”). Rounds still to be
   paired count too, so that a Swiss system keeps up with a round robin beside
   it;
2. of those, the ones that can be played now, then those with the fewest players
   who should play another match first;
3. then by round, then those whose players rested longest, i.e. played longest
   ago.

A match is in one of three states:

- **Ready**: it is the next match of each of its players, and none of them is
  playing. It is started and reported in its row.
- **Another match comes first**: the row, a little muted, says which (“after
  match 3”). It can be started all the same; the order is only a suggestion.
- **A player is playing**: the row is grey and says who, and in which match
  (“playing now: Alice (match 2)”). It cannot start yet, but may be at the very
  top: then prepare it and call its players.

The results of the last two are entered behind *…*, or typed in. A player's next
match is in the round closest to its end, i.e. with the fewest matches left, and
of several in the lowest.

The later matches of a knockout come after all others, from the start: until both
sides are known, a match says where they come from (“Winner of match 5”) and
takes no result; the second grand final of a double elimination says *if
needed*.

The first 50 matches are shown; *Show more* shows more. Each match names its group and round, and its
phase where several are under way. Finished matches are in the *Rounds* of their
phase. Where there is more than one phase or group, *Phase* shows those of one alone, e.g. for a
helper looking after some of the hall.

A started phase shows its views as tabs: *Standings*, its *Bracket* or *Cross
table* where it has one, *Rounds*, *Players* and *Settings*. Where it is played in groups,
the chips below the tabs show one group or *All*, in every view (on a phone,
a swipe sideways goes to the next or previous group too); the choice
stays while switching tabs. A phase opens again in the view last seen of it.

Printing a page of a competition with the browser, e.g. the standings, the
entrants or the matches of a round for a notice board, leaves out the
navigation, the buttons and the notes on using them, and heads the first sheet
with the competition, the phase and its view, and the date and time of printing.

A bracket larger than the paper is split over several sheets. Each takes some
matches of a round and the rounds that follow from them, and is headed with its
rounds and which of these sheets it is, e.g. "Round of 64 to Semifinals · 1 of
2"; the last rounds have a sheet of their own. Each group starts a sheet of its
own, unless all groups fit on one. Where that saves sheets, the bracket is
printed smaller, down to three quarters of its size: 32 entrants fit on one
upright A4 sheet, 128 on five. The preview of the browser shows whether upright
or sideways takes fewer sheets. The sheets are made for A4; on larger paper,
enlarge them with the scale in the print dialog.

A table wider than the paper, e.g. the cross table of a large group, is printed
smaller, so that all its columns fit: that of 40 entrants at about half its size
on upright A4. Sideways or on larger paper it is easier to read.

## Rounds

Every match of the phase, round by round, the finished ones too: the place to
read a round again or correct a result. It opens at the current round and stays
there as results come in, so that a result just reported can be reopened at
once; a result typed in shows the round of its match, and the arrows go to the
round before and after. A round is paired here too; the *Round* menu above
the arrows unpairs it and [changes its matches](results.md#changing-the-matches-of-a-round).

Where the phase is played in groups, each group has a card of its own, side by
side where there is room, since each group plays its own rounds (a group of
five plays five, one of four three). A card lists the group's rounds one below
the other, each saying whether it is finished or playing, up to the current
round; a later round is folded to a line of its pairings, which opens to its
matches, until one of them has a result. The *…* beside the card's current
round is its *Round* menu. A chip shows one group's card alone.

## Players

Who plays in the phase: its [absences](absences.md), marked, changed and taken
back here; who [joined late](late-entrants.md), with the rounds they missed;
and every team, with its rating, its group and whether it plays the round to
come, is absent from it or withdrew.

## Standings

The standings of each group, best first, ranked by the
[order of the standings](../reference/standings.md). A line below a place says
who goes on to a later phase, e.g. “Places 1–2 go on to Knockout”. The columns
show what the standings are ranked by and what that is calculated from; the
“i” next to a short header, e.g. SB, says what it counts. A long table scrolls
within its card, its header row staying in sight.

Where a later phase takes only some entrants of one place across several
groups (e.g. the best two of three thirds), the rows of that place are compared
across the groups, and the comparison shows who goes on: as things stand while
the phase is played, for good once it is finished.

## Bracket

A knockout also shows its bracket: who meets whom, round by round, up to the
final, with the results. A winner can be chosen right in the bracket.

Each round shows every pairing of a full bracket (2, 4, 8, 16, … entrants).
Where there are fewer entrants, some pairings are against a *bye*: they are not
played, and the entrant moves on to the next round, where the bracket already
names them.

## Cross table

A phase whose entrants meet in pairs, e.g. a round robin or random rounds,
shows a cross table: every result of each entrant against each other, and their
byes.

## Settings

How the phase is played, as set up; *Edit phase* changes it while the results
played still fit (see [Fixing mistakes](mistakes.md)).

## Ranking

The ranking places everyone in the competition: those of the last phase by
their places there, then those who went out earlier by the phase they reached
and their place in it. Until every phase is finished, it shows the places as
things stand, and for each phase entrants wait for, what is still to be played
before it can start.
