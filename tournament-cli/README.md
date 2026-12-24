# tournament-cli

An interactive command line interface for running a tournament with
[`tournament-engine`](../tournament-engine).

```text
cargo run -p tournament-cli -- [FILE]
```

Loads the competition saved to `FILE` if it exists, and otherwise starts a new
one that is saved there. Commands are then typed at a prompt until the session
is exited. The prompt shows the name of the file and marks unsaved changes with
a `*`.

## Example

```text
tournament> add Alice Bob "Carol C." Dave
4 entrant(s) added, 4 in total
tournament*> add-phase round-robin
phase added: round robin, ranked by more points, then more Sonneborn-Berger
tournament*> start
competition started, 6 match(es) scheduled
tournament*> matches
#1  round 1  Carol C.  vs  Dave      open
#2  round 1  Alice     vs  Bob       open
...
tournament*> report 1 a
#1: Carol C. beat Dave
tournament*> ranking
#  name      W-D-L  points  Sonneborn-Berger
1  Carol C.  1-0-0  1       0
2  Alice     0-0-0  0       0
...
tournament*> save cup.json
saved to cup.json
cup> exit
```

## Commands

| Command | Does |
|---|---|
| `entrants` | Lists the entrants, with their rating and seed where they have one. |
| `add-entrant <NAME>... [--rating <N>]` (`add`) | Adds entrants, rated `N` if given. Names must be unique; quote names containing spaces. If one name is invalid, none is added. |
| `rate <NAME> [<N>]` | Rates an entrant `N`, higher is better, or removes its rating. The start orders the registration by rating, equal ratings and the unrated by lot; only that order is saved in the log, the ratings are saved with the names. |
| `remove-entrant <NAME>` (`remove`) | Removes an entrant. |
| `add-phase [FORMAT [FIELD=VALUE]...] [--name <NAME>] [--from <SOURCE>]...` | Adds a phase: the format named, or, without a format, the phase configured at the prompt, see below. `--from` takes places of the registration or of a phase, e.g. `registration:1-8`, `1:9-` or `2`; by default the whole registration for the first phase, else every place of the phase before. A phase played in several divisions (groups) is added with `divisions=<N>` and, if they are not dealt in order, `draw=<DRAW>` (e.g. `in-blocks`). |
| `templates` / `add-template <TEMPLATE>` | Lists the templates, or adds the phases of one while the competition has no phase, see below. |
| `phases` / `start-phase <PHASE>` | Lists the phases, or starts one taking entrants from phases that are finished. |
| `edit-phase` | Changes the configuration of the phase at the prompt, see below. |
| `start` | Starts the competition and schedules the first matches. Entrants and ratings cannot be changed afterwards. |
| `matches [--open] [--round <ROUND>] [--phase <PHASE>] [--division <LETTER>]` | Lists the matches of a phase (by default the only running one), of all its divisions or of one, with their number, round, stage (for a format that names its stages, e.g. "Quarterfinals" in a knockout) and result, followed by the byes, i.e. who has no match in which round. `--open` leaves the byes out. |
| `report <NUMBER> <a\|b\|draw>` | Reports the result of a match: team a wins, team b wins, or a draw. |
| `report <NUMBER> <SCORE>... [a\|b\|draw]` | Reports the scores of a match whose phase enters them (its results are a score, or a best of games), team a's first, e.g. `21-17`, `21:17` or `21–17` (as `matches` shows them, so they can be copied from there): the match's score, or that of each game in order. The result is the one they give, unless one follows them. |
| `pair [--phase <PHASE>] [--division <LETTER>]` | Pairs the next round of a phase that pairs round by round (the Swiss system, a Monster DYP by points), round 1 included, once the round before is finished: of one division, or of every division with a round to pair. Before it, the round can be prepared (absences, entrants joining late); undoing it unpairs the round. `start` and `report` say when a round can be paired. |
| `unpair [--phase <PHASE>] [--division <LETTER>]` | Undoes the pairing of the latest round paired with `pair`, while none of its matches has a result, e.g. to mark someone absent from it first; a result of the round before can be undone only then. |
| `swap <NAME> <NAME> [--round <ROUND>] [--phase <PHASE>]` | Swaps two teams, each named by an entrant, in a round: each takes the other's match, side, catch-up or bye the format left, and in the same match they change sides; by default in the first round in which both have one. Matches with a result stay as they are; the matches added get new numbers. Formats deriving their matches from the results so far (the Swiss systems, the round robin, random rounds) take it, a knockout does not. Unpairing the round takes it back too. |
| `undo-report <NUMBER>` | Undoes the result reported for a match, however long ago it was reported, keeping every other change. |
| `ranking [--phase <PHASE>] [--division <LETTER>]` / `ranking --competition` | Shows the current standings of a phase with every metric it calculates: the overall standings of all its divisions, or those of one; or every entrant's place in the competition. |
| `undo` / `redo` | Undoes the last change made since the CLI was started, or redoes the last undone one. |
| `save [NAME]` | Saves to the file `NAME`, or to the file loaded from or last saved to. |
| `exit [--force]` (`quit`) | Exits. Refuses while there are unsaved changes, unless `--force` is given. |
| `help [COMMAND]` | Shows the commands, or the help of one of them. |

Ctrl-C clears the line being typed, Ctrl-D behaves like `exit`.

## Adding a phase by its format

`add-phase <FORMAT>` adds a phase without asking anything: the format named,
with everything else — ranking, metrics, and every field of the format not
answered on the command line — as the format recommends. A format is named by
its label with hyphens for spaces, or by its id, so a format of another crate
that is linked in is named the same way. A field of the format is answered as
`FIELD=VALUE`, with `yes`/`no` for a yes-or-no field.

| Format | Fields (offered answer) | Plays | Ranked by |
|---|---|---|---|
| `round-robin` | — | Everyone plays everyone. | Points (1 for a win or a bye, 0.5 for a draw), then the score, if the match format has one, and Sonneborn-Berger. |
| `single-elimination` | `third_place_match` (yes) | The loser of a match is out; draws are rejected. The two entrants knocked out in the semifinals play for third place, unless `third_place_match=no`, which leaves them third equal. | The round of the first loss, then the losses (only the round of the first loss without a match for third place). |
| `double-elimination` | `grand_final_reset` (yes) | An entrant is out after its second loss; draws are rejected. The champions of the winner and the loser bracket meet in the grand final, which is played once more if the champion of the winner bracket loses it, unless `grand_final_reset=no`. | The round of elimination, then the losses. |
| `random-rounds` | `rounds` (5) | That many randomly chosen rounds of a round robin. | Points (1 for a win or a bye, 0.5 for a draw), then the score, if the match format has one, Buchholz, Sonneborn-Berger and Buchholz of Buchholz. |
| `monster-dyp` | `rounds` (5), `swiss` (no), `max_same_partner` (1), `max_same_opponent` (2) | That many rounds in each of which the entrants are drawn into random teams of two, each playing another such team. Entrants left over sit the round out, in turns. The draw avoids teaming up two entrants more than `max_same_partner` times and letting them meet more than `max_same_opponent` times, where it finds a way. With `swiss=yes`, each round is drawn once the one before is finished, and teams play teams of as many points. | Points (1 for a win or for sitting out, 0.5 for a draw), then the score, if the match format has one. |

For example `add-phase random-rounds rounds=7` or
`add-phase single-elimination third_place_match=no`.

## Setting up the phases by a template

`add-template <TEMPLATE>` adds the phases of a whole competition at once, while
it has none: ordinary phases, each edited and removed as any phase, and one
`undo` takes all of them back. A template is named as a format is, and
`templates` lists them. It has no fields: change what it sets up with
`edit-phase`.

| Template | Phases |
|---|---|
| `groups-and-knockout` | A round robin in 2, 4, 8, ... groups, as many as leave each at least 4 of the entrants there are now, compared across groups by points per match, then points; then a single elimination of the best 2 of each (as many places in total), those of one group meeting as late as possible. |
| `rounds-and-knockout` | Random rounds for everyone; then a single elimination of the best 8. |
| `single-elimination`, `double-elimination`, `monster-dyp`, `round-robin`, `random-rounds` | One phase of everyone in that format. |

For example `add-template groups-and-knockout`.

## Configuring a phase

`add-phase` without a format asks for everything about the phase instead, one
question at a time. The questions are not written for the CLI: they are the
schemas of the plugins the engine has registered, so a plugin of another crate
that is linked in is asked for the same way.

```text
tournament*> add-phase
? Format
  double elimination — an entrant is out after its second loss, draws are not allowed
  Monster DYP — “draw your partner”, as in foosball: every round, entrants are drawn into teams of two that play each other, and each entrant is ranked on its own
  random rounds — for many entrants and little time: some rounds of a round robin, chosen at random, so that nobody meets anyone twice
> round robin — everyone plays everyone
  single elimination — the loser of a match is out, draws are not allowed
? Match format
> winner only — who won a match, or that it was drawn, without a score
  best of games — the side winning most games wins, each game decided by its score
  score — the points or goals each side scored
? Ranked by
> more points
  more Sonneborn-Berger
  fewer losses
  fewer matches played — the same result out of fewer matches ranks higher
  …
  (no further one)
? Ranked by, then
> more Sonneborn-Berger
  …
? Ranked by, then
> (no further one)
? Metrics
  [x] win-draw-loss record — how many matches were won, drawn and lost, and the byes
  [x] points — scored for every win, every draw and every bye
  [x] Sonneborn-Berger — the points of the opponents that were beaten or played to a draw
  [ ] Buchholz — the points of all opponents
  [ ] Buchholz of Buchholz — the Buchholz of all opponents
  [ ] match list — the matches an entrant played
  [ ] round of the first loss — the round in which an entrant lost for the first time
? Points: points for a win (1)
? Points: points for a draw (0.5)
? Points: points for a bye (1)
? Sonneborn-Berger: weight of a beaten opponent (1)
? Sonneborn-Berger: weight of an opponent played to a draw (0.5)
phase added: round robin, ranked by more points, then more Sonneborn-Berger
```

Every question after the format starts out at what the chosen format
recommends, so accepting all of them with Enter adds exactly what
`add-phase <FORMAT>` adds, and changing one thing means answering one question
differently. What the chosen format recommends is listed first, everything
else alphabetically. Enter confirms, Space toggles a metric, `↑`/`↓` move and typing
filters a list. Esc cancels the configuration and leaves the competition
unchanged, which is also what Ctrl-C does during it.

Every registered choice is offered, even if it conflicts with the current answers.
For example, a round robin can select a metric requiring a knockout, then the
operator is asked to resolve that conflict before the phase can be added. The ranking is asked
for one criterion at a time, each one only breaking the ties of the ones before
it, until `(no further one)` is chosen. Metrics start out at the format's
recommendations or the existing answers. A metric with nothing to configure,
such as the results, is calculated even when it was not picked; one that has to
be configured, such as the points, is never added unasked. An answer a plugin rejects, such as a negative number of rounds, is asked
again right away. After all questions, implied metrics are added to a copy and the
whole configuration is checked. Remaining conflicts and missing dependencies ask
for the fields where they can be resolved again, starting at the answers given.

Since this needs a terminal to ask at, a piped `add-phase` has to name a
format.

## Editing a phase

`edit-phase` asks the same questions again, each starting out at the answer the
phase is played with, whether it was added by its format or configured, so
accepting all of them changes nothing and changing one thing means answering
one question differently. A metric that was calculated without being picked is
among the chosen ones now and can be deselected like any other.

The phase is then played as if it had been added this way, before or after the
start: the results reported so far stay, and the ranking is recalculated with
the new configuration. An edit under which a reported result no longer fits,
e.g. a different format that does not schedule that match, is rejected; undo
those results first. An edit is a change like any other, so `undo` reverts it.
Like configuring, editing needs a terminal to ask at.

## Saving, undo and redo

A competition is saved as the JSON log of every change made to it, undos
included, not as a snapshot of its current state. The log knows the entrants by
id only; their names are saved next to it in the same file, under `people`, so
that they can be deleted without touching the log. Loading replays that log, and
a file whose log no longer replays is rejected instead of loading into a state
no sequence of changes could reach. A save is written to a temporary file next
to the target first, so a failed save never destroys the previous one.

`undo` reverts the latest change made since the CLI was started; repeated, it
walks further back. `redo` reapplies the latest undone change, but only until a
new change is made. As in an editor, this history is not saved: after a reload
there is nothing to undo, though a single result can still be undone with
`undo-report`. Undo and redo are changes themselves, so they count as unsaved.

`undo-report <NUMBER>` reaches a single result instead of the latest change: it
undoes the result reported for that match whenever it was reported, and every
result reported after it stays. A result another one depends on cannot be
undone on its own — undoing a semifinal would unschedule a final that already
has a result — so the dependent result has to be undone first. The match the
result was undone for is open again and can be reported anew, which is how a
result reported wrongly a while ago is corrected. Matches that were only
scheduled because of the undone result are unscheduled with it, which renumbers
the matches after them. An `undo-report` is a change like any other, so `undo`
right after it brings the result back.

Every new competition gets a random seed, which makes the shuffled pairings
differ between competitions while keeping them reproducible from the log. The
seed is the first entry of the log and is never undone.

If the input is not a terminal, e.g. piped in, and it ends with unsaved
changes, the session ends with an error and those changes are discarded.
