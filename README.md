# UX revamp: design plan (issue 160)

The plan of the redesign, agreed on 2026-12-13 (see *Not written in stone*). Mock-ups: `screens/*.png` (rendered from
`mockups/*.html`, which open in any browser; `python3 gen.py` writes them anew). They are static
sketches in the app's colours, not the app; purple notes explain them.

## Which mock-ups are current

The current design, desktop and phone covering the same places (a tournament *Spring Open* of two
competitions, *Open*: Groups then Knockout, *Seniors*: Swiss; and a chess *City Open* of one
competition, where the levels above the phase stay out of sight):

| Place | Desktop | Phone |
|---|---|---|
| Overview | `overview-tournament` | `m-overview` |
| Matches, one after another | `floor-desktop` | `m-floor` |
| Matches, a round at once | `round-desktop` | `m-round` |
| Entrants | `entrants-tournament` | `m-entrants` |
| Switching phase | the sidebar | back arrow to `m-competition` (`m-switcher` superseded) |
| Phase: Standings | `phase-standings-desktop` | `m-standings` |
| Phase: Cross table | `phase-cross-desktop` | `m-cross` |
| Phase: Rounds | `phase-rounds-desktop` | `m-rounds` |
| Phase: Players | `phase-players-desktop` | `m-players` |
| Phase: Settings | `phase-settings-desktop` | `m-settings` |
| Phase: Bracket | `phase-bracket-desktop` | `m-bracket` |
| Ranking | `ranking-desktop` | `m-ranking` |
| Many competitions | `competitions-desktop` | `m-competitions`, `m-competition` |
| Before the start | `overview-setup` | |
| Display, Follow | `display-*` | `follow-phone` |

How the levels map to a phone: the **tournament** is the bottom bar (*Overview*, *Matches*,
*Competitions* or, with one, *Phases*, *Entrants*), the same on every screen; a **competition** is a
page listing its phases and its ranking; a **phase** is a page below it, with a back arrow up to it
and its views as tabs on top; its **groups** (or stages of a bracket) are chips under the tabs, one shown at a time,
kept while switching tabs. A level with one member is left out (no headings for one competition,
no chips for one group).

**One view for one group or many**: a group's card looks the same alone and among others; picking
a chip narrows the view to that card, and a phase of one group shows its card without chips. A
knockout keeps its Standings beside the Bracket.

Superseded, kept for the record: `overview-desktop`, `matches-desktop`, `entrants-desktop`,
`matches-phone`, `overview-phone`, `alt-*`, `pf-*`, `floor-phone`, `phase-phone`, `groups-*`.

## Goals

1. **Organisers first**: running a club night must be effortless, and a large event must stay
   under control: what runs, how far, what needs the organiser now.
2. **Players and visitors as first-class audiences**: a screen in the room (display), and later
   each player's phone (follow).
3. **Slick, calm look** without costing overview: quiet until needed, one primary action per
   screen, clear type, subtle motion.
4. **Unchanged foundations**: WCAG 2.1 AA, names never cut, all logic in `tournament-app`, density
   following the room (container queries, no modes), offline first.

No current users: steps may change things boldly, but each step is a PR that works on its own.

## Three modes, one set of parts

| Mode | Who, where | Edits | Opens on |
|---|---|---|---|
| **Organise** | the organiser's device (PWA) | everything | the overview: what needs me now |
| **Display** | a projector or TV, a window of the organiser's device | nothing | rotating pages: the round, the standings, the bracket |
| **Follow** | a player's or visitor's phone | nothing (later: their own result) | "me": my next match, then the competition |

They share the same components (match lines, standings, bracket, cross table), which take what
they show as props, with the organiser's actions as optional handlers. That is also what issue 97
(server, SSR pages for visitors) asks for, so the revamp prepares it.

- **Display** needs no server: it is a read-only window that already follows the writing tab
  (`BroadcastChannel`). Opened by *Display for players* (`#<key>/display`), full screen.
- **Follow** on players' own phones needs the data off the organiser's device, i.e. issue 97. Until
  then it can be built and used on the organiser's device as a read-only tab, and its layout is
  ready for the SSR pages. A player picks their name once (remembered on the phone, not in the log).

## Information architecture (organise)

Two kinds of work, two kinds of places:

- **The floor** is of the competition: which matches can be played now, sending them to courts
  (later), entering results. A large event runs phases in parallel (an open and a seniors'
  tournament, groups of several phases), and the organiser runs them from one list.
- **Understanding a phase** is of the phase: its standings, bracket or cross table, its rounds, who
  plays in it, its settings.

(Rejected: views first, *Matches*, *Standings*, ... each split by phase: standings and brackets
mean nothing across phases, and a bar of views looks global while what it shows depends on a
phase picked elsewhere, `alt-*-phone.png`. Phases only: the floor of parallel phases would be in
several pages, `pf-*-phone.png`.)

The competition's places, the same before and after the start:

- **Overview** (home): before the start a checklist (entrants, how it is played, start); while
  running a card per phase (state, round, matches open, progress, per group) with the next action,
  and *Needs you now*; finished: the podium.
- **Matches** (the floor, once started; `floor-desktop.png`, `floor-phone.png`): the open matches
  of every running phase, **without rounds**: a round is a division's (a group of 5 plays 5
  rounds, one of 4 plays 3), so rounds of different divisions mean nothing side by side. Three
  parts: *On court* (later), *Ready* (sides known, none playing, absent or resting), most urgent
  first (below), and *Waiting*, folded (a side not yet known, or busy: "Uma Fuchs on court 2"). Each
  line names its phase, group and its round there ("Group F, round 2 of 5") and, where it leads,
  why it is urgent. One filter, a tree of phase and its groups, kept in the URL, for a helper who
  looks after some of the hall. What a phase needs shows here as a line too (*Pair round 5*,
  *Knockout can start*). The typed entry finds a match among all of them.
- **Entrants**: the people of the competition. Before the start adding, pasting, rating; after it
  renaming, withdrawing, and adding a **late entrant**: a person joining the competition, who
  joins the phase taking them (a running phase fed by the registration whose format takes late
  entrants, as `Session::late_entry` says; asked only where more than one does). Each entrant
  absent somewhere is tagged ("absent in Swiss system, rounds 4–5"), linking to that phase; the
  menu of an entrant has *Mark absent* too, the same dialog as the phase's.
- **Each phase**: not started, its settings (the form, a page). Started, its views
  (`phase-phone.png`):
  - *Standings*: the phase's table, its groups side by side;
  - *Bracket* or *Cross table*, as the format has one (a knockout keeps its *Standings* too);
  - *Rounds*: the record, round by round, finished matches too, and what concerns a round:
    pairing it, unpairing, changing its matches (issue 4). Rounds are a division's: with groups,
    a card per group with its own rounds (side by side where there is room, the group picked on a
    phone), a stepper of rounds only where the phase has one division;
  - *Players*: who plays in this phase: its absences by its rounds (listed and edited here), who
    joined late, its teams;
  - *Settings*.
- **Ranking**: of the competition, provisional while it runs. *Standings* are a phase's table,
  *Ranking* the competition's, as the app already says.

**Order of play** (the floor's *Ready*, and what a free court offers): not by round but by
urgency, so that no group holds up the end. A suggestion, never logged (only sending a match to a
court is), so the rule may change freely; logic in `tournament-app`, a rule of its own (later
perhaps an axis, if hosts want others):

1. **The longest remaining path first**: a side plays one match at a time, so a division cannot
   finish before its busiest side has played all it has left. A match ranks by the most matches
   either side still has to play (in a round robin of 5 that is 4 after the first, in one of 4 only
   3); a phase whose next round or a later phase waits on the match adds what waits.
2. **Rest**: of equals, the match whose sides have rested longest (a minimum rest, later a setting,
   keeps a side just off court waiting).
3. **The division's own order**: its round, then the match's number, so that the order is stable
   and the round's byes stay as the format planned them.

The line says the reason where it leads ("Dave Müller has 4 matches left"); the organiser may call
any ready match. Formats that pair a round once the last is finished (Swiss) give the floor only
their current round anyway; a knockout's next match is ready once both sides are known.

**Sports differ in how the floor runs**, so the floor is shaped by how the competition is played,
not by one sport (later a *sport* preset, chosen when creating a tournament, sets this with the
match format, ranking, templates and words):

- **One match after another** (badminton, table tennis, tennis, darts, beach volleyball): the
  places are few and shared; matches are called to the next free one, in the order of play. The
  floor as drawn: *On court*, *Ready*, a column of places.
- **A round at once** (chess, also bridge, a quiz): every match of a round starts together at its
  own place, numbered by the pairing (board 1 for the top pairing); the round is the unit. No
  queue, no column of free places: the floor is the round being played, its results to enter and
  how many are finished ("37 of 40 boards"), and *Pair round 5* once it is done.
- **Places are optional and named by the sport**: court, table, board, pitch, lane, or none at
  all (a club night without numbered places).

Until sports exist, a setting of the competition (or the tournament) says which of the two and
what a place is called; by default one after another, without places (a format does not tell the sport: badminton plays Swiss systems too).

**Divisions** (groups, or levels) are never a page of their own: they share the phase's rounds,
players and settings. How a view shows them follows the room (`groups-desktop.png`,
`groups-phone.png`):

- **Where there is room, all at once**, with no choice to make: the standings of every group side
  by side, as many as fit (as the app does since this branch), the matches of all groups labelled,
  a bracket per level one below the other.
- **On a phone, one at a time**, picked by its letter in a row of chips (or swiped to the next);
  the first open on the group of the operator's last choice, else A. The choice is the phase's,
  kept while switching its views (Standings of C, then Rounds of C), and in the URL; *All* stacks
  them, for scrolling through.
- The floor (the tournament's Matches) shows every group's matches, labelled; its filter narrows
  them where a helper looks after only some.

**Many competitions** (`competitions-desktop.png`, `m-competitions.png`, `m-competition.png`):
with several, the phone's tab is *Competitions* (with one, *Phases*, straight to the phase): a page
listing them, found by name, filtered by state (running, waiting, done). A competition has a page
of its own: its phases, its ranking, and the tournament's Entrants and Matches narrowed to it. A
phase is reached through its competition's page and goes back up to it by its back arrow (no
hidden sheet behind the title): Competitions › U13 Women's doubles › Groups, one step at a time.
The tab keeps where it was (it reopens the phase last seen; tapped again, it goes up to the top).
With one competition its page is the top of the *Phases* tab.
The sidebar lists competitions a line each, the open one unfolded, with a search above.

A round at once has a **round stepper** on the floor (earlier rounds to read and correct, the
next once paired), opening on the round being played.

**Courts** (later, an issue of its own): a match is *waiting* (a side unknown or busy), *ready*,
*on court* (court 3, since 14:05) or *finished*. The floor gets a column of courts (free ones offer
the next ready match whose players are free) and *To court* on a ready match; results are entered
for matches on court. Without courts nothing changes: a ready match has its result buttons, as now.
A match sent to a court is a logged transition (devices of several helpers must agree, issue 97),
and so is the list of courts.

Navigation: where the screen has room (≥ 64rem) a **sidebar**: Overview, Matches (with the count
ready), Entrants, each phase with its state and progress, Ranking; a phase's views as tabs on its
page. On a tablet and phone **one bottom bar of the competition**, the same on every screen:
*Overview*, *Matches*, *Phases*, *Entrants*. *Phases* opens the phase (straight to it where there
is one, else the last one seen; its title switches to another phase or the ranking, and the list
of phases ends with *Ranking*); a phase's views are **tabs on top**, under its title, so they read
as the phase's. Before the start *Matches* is not there yet (three tabs). A club night with one
phase without groups shows no phase labels and no filter: the floor is that phase's matches.
Rejected: a drawer plus bottom tabs (`matches-phone.png`). Routes stay in the fragment
(`#<key>/matches`, `#<key>/2/players`) until the server's paths (issue 97); the browser's back
button works within the app (history entries per place), which it does not today.

## Tournaments (future): one more level, not one more navigation

Later a **tournament** holds several competitions (open, seniors) that share a venue, courts and
people (a person plays one match at a time, in whichever competition). The hierarchy is then
tournament › competition › phase › division. The UI does not navigate it level by level:

- **The floor and the courts are the tournament's** (the players and courts they schedule are
  shared). Today the competition plays that role; later the same page moves up and its filter gains
  a level (competition › phase › group).
- **A level with one member is invisible**: no label, no filter level, no page of its own. A club
  night (one competition, one phase, no groups) looks as today; a line names its match by the
  shortest path that tells it apart ("Seniors · Group C").
- **Information pages stay at the phase**, its divisions all at once where there is room, one at a time on a phone; the sidebar shows competitions
  with their phases under them and each competition's ranking; the tournament's overview, matches
  and people above them. On a phone the bar stays the tournament's (*Overview*, *Matches*, the
  phases' tab, *People* / *Entrants*); the title of a phase switches within the whole tree.
- **People are the tournament's**, entrants a competition's (who plays in the seniors).
- **Divisions stay** in the engine: groups as parallel phases would need what divisions give anyway
  (one configuration, one draw dealing entrants across groups, rows compared across groups, one
  source "places 1–2 of each group"), i.e. the same concept under another name, while the UI
  already flattens them into a filter.

## Screens

- **Matches** (the floor) and a phase's **Rounds**: one list, lines where there is room, cards on a
  phone (as now). One toolbar line: *Ready* / *All open* (the floor) or the round stepper
  (rounds), the filter of phases and groups, and in rounds a *Round* menu holding unpairing,
  **changing the pairing** (issue 4's GUI: pick two teams to swap) and what else concerns the round.
  The typed entry is a field always shown where there is room (a shortcut focuses it), folded on a
  phone. *Pair round N* stays the primary button where a round is due.
- **Standings**: as now (groups side by side, cut lines, compared rows); the column header stays in
  sight while the page scrolls.
- **Bracket**: as now, plus *Fit to screen* (issue 10), shared with the display.
- **Phase settings**: the form as now (basic / advanced / expert), on its page.
- **Setup by template**: *How it is played* is a page of the checklist; the basic view of the
  template's phases as now.

## Display

Large type sized by the screen (`vw`), dark by default, no controls (a strip appears on a mouse
move: pages shown, seconds per page, full screen, close). Pages, each fitting the screen without
scrolling, longer lists split and rotated (20 matches a page in two columns, 20 rows of standings):

1. the round being played (finished matches recede, the winner ticked), byes in the footer;
2. the standings, reduced to rank, name, points and the first tie-break;
3. the bracket fit to the screen, for a knockout;
4. once finished, the podium.

## Follow

- *Me*: the next match (opponent, number, playable now or waiting for the pairing), place, points,
  results so far; me highlighted in every list, the standings and the bracket.
- *Matches*, *Standings*, *Bracket*: the organiser's views without the controls.
- Without a name chosen ("just watching") it opens on the matches.

## Look

- **Type scale** (12/14/16/20/24/32), tabular numerals, headings tighter; the system's font
  (`system-ui`: no download, native look, as GitHub and most tools and dashboards). A theme may
  name a web font of its own (below).
- **Elevation instead of outlines**: cards with a soft shadow and a larger radius, hairlines within
  lists, outlined controls only where something is to press; quiet icon buttons for what is
  secondary.
- **One accent** (the navy of the logo) plus state colours: green for *running/live*, amber for
  *waiting*, the medals; segmented controls as pills.
- **Motion**: 150 ms for a match settling into its finished line, the toast, the drawer; none
  under reduced motion.
- **Dark theme** as first-class as the light one; the display defaults to dark.

## Themes (a federation's look)

A host, e.g. a federation, gives the app its colours, font, logo and a banner with a stylesheet on
top, without changing the app:

- **Tokens in tiers**: a few *brand* tokens (accent, its tints, font, radius, logo) from which the
  *semantic* tokens the components use are derived (`--accent`, `--surface`, `--live`, ...);
  components never name a colour. A theme sets the brand tokens, rarely a semantic one.
- **Cascade layers** (`@layer base, app, theme`): the theme's file wins without fighting
  specificity, and an app update does not break it as long as the token names hold. The token names
  are a contract, documented and kept stable.
- **Slots for what is not a colour**: an empty banner slot above the bar and the logo in the
  sidebar and the display's footer, filled by the theme (an image as CSS background, or a small
  config naming a logo and a link); the display has a corner for a sponsor's logo.
- **Light and dark** for every brand token (`light-dark()`), and a check of the theme's contrast
  (WCAG AA, as the tokens meet now), so that a brand colour does not make text unreadable.
- How a host ships it (a file next to `index.html`, a build variable as the media owner already is)
  is decided with the server (issue 97).

## Steps (each a PR)

1. **Shell and look together** (the look follows the structure): tokens (type scale, elevation,
   radius, state colours, in tiers and layers for themes); the sidebar, the phone's bottom bar
   (Overview, Matches, Phases, Entrants) and the back arrow up to the competition; Overview,
   Entrants, each phase (Standings, Bracket or Cross table, Rounds, Players, Settings) and Ranking
   as places; divisions side by side where there is room, chips on a phone; setup and play the
   same structure; history entries per place. The biggest step: most e2e tests go through it (the
   `Gui` helpers absorb most, as they find controls by name).
2. **The floor**: the competition's Matches, ready matches by urgency (one after another) or the
   round with its stepper (a round at once); the phase's Rounds; the filter of phases and groups.
3. **Overview**: the checklist, the phase cards, *Needs you now*.
4. **Matches toolbar and the round menu**, with changing the pairing (issue 4); absences and late
   entrants from Entrants (*Mark absent*, *Add* after the start) and in the phase's Players.
5. **Display** (issue 10): pages, seconds per page, several screens.
6. **Components as props** and **Follow** (issue 211), usable locally; on phones with issue 97.

Planned elsewhere, each with the places it needs here: places and the order of play (issue 207),
tournaments of several competitions, with the *Competitions* tab and page (issue 208), sports
(issue 209), themes (issue 210), parallel phases and levels (issue 212).

## Decided

1. The floor of the competition (later the tournament): no rounds, ready matches by urgency, or a
   round at once with a stepper, as the sport plays; places optional, named by the sport. Beside
   it a page per phase (Standings, also for a knockout; Bracket or Cross table; Rounds; Players;
   Settings).
2. Divisions all at once on wide screens, one at a time by chips on a phone; one view for one
   group or many.
3. Phone: one bottom bar of the tournament (Overview, Matches, *Phases*, or *Competitions* with
   several, Entrants); a competition's page lists its phases and ranking; a phase below it with a
   back arrow up, its views as tabs on top. No hidden switcher behind a title.
4. Absences live in the phase's Players (they count in its rounds), reachable from Entrants;
   late entrants are added under Entrants and join the phase fed by the registration that takes
   them.
5. The system font; a theme may bring its own. Themes: brand tokens, layers and slots, so that a
   host restyles with CSS on top (later).
6. The display is planned in issue 10, not built now. The look is designed with the new
   structure, not before it.

## Not written in stone

The mock-ups and this plan are a direction, not a contract. Where building a step shows something
works better otherwise (what the logic hands out, what a test or a real tournament reveals, a
simpler way to the same overview), change it and update this plan: replanning is always fine. What
should hold are the goals above: organisers keep the overview, small and large tournaments, phone
and desktop, simplicity without losing what the app can do.
