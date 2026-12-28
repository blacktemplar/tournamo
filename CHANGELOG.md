# Changelog

What changed for those running competitions with Tournamo, and for the data
they saved. The format follows [Keep a Changelog](https://keepachangelog.com),
and versions follow [Semantic Versioning](https://semver.org).

From 0.1.0 on, competitions saved by an earlier version keep opening in every
later one: a file whose `"format"` changes is migrated, not refused.

## [Unreleased]

### Added

- **Matches are started, at courts and tables too.** *Start* in the row of a
  match lists it as being played, first in *Matches* and since when. *Courts and
  tables*, before the start under *How it is played* and then in the heading of
  *Matches*, lists where the matches are played, by a
  word and how many ("Court" and 6) or one by one ("Centre Court"). Each match
  then has a button sending it to the first one free instead, any other a
  click away; a result frees the court, and a match can be moved. A phase's
  *Rounds* and its *Bracket* name the court of a match being played. A result
  needs no start. What a match started depends on stays as it is: unpairing its
  round, e.g., is refused, naming the match, until its start is taken back. Files
  are now saved in format 7: older versions refuse them as too new, and older
  files open as they did.

- **A round is played at once, by board**, as in chess, bridge or a quiz, if
  chosen in *Courts and tables*. *Matches* and *Rounds* then name the board of
  each match, from 1 for the first, *Matches* lists them by round and board
  rather than by urgency, and nothing needs to be started. The courts or tables
  listed name the boards in their order. Two players swapped by hand leave
  everyone else at their boards. Without that choice, one match is played after
  another as before.

- **The Dutch system numbers the matches of a round from the top board down**:
  the pairing with the highest score first, rather than by starting number.
- **The matches of a knockout still to come are listed too.** *Matches* lists
  every match of the bracket from the start, those to come last under
  *Upcoming*, their sides by name once they are known and until then by where
  they come from ("Winner of match 5"), so that it shows what is left to play. A
  grand final that may be played again says *if needed*.

- **A competition played otherwise than stored says so.** Should a newer
  version play a stored or imported competition through into other matches,
  results or ranks than it was stored with, it names the phases that differ on
  opening, with a link to report it on GitHub. What was stored is kept with the competition, in the browser and in
  every export (as the file's `played`, which earlier versions ignore), until
  *Keep only what it now shows*. A competition that cannot be played through at
  all offers to export what is stored of it where it fails to open.

- **The matches of a round are changed by hand.** *Change matches*, in the
  new *Round* menu above the matches of a phase's *Rounds* (the CLI's `swap`),
  swaps two teams at a time, each taking the other's place in
  a match, on a side or with a bye, e.g. so that two members of a club do not
  meet; matches with a result stay, and later rounds are paired on the matches
  as changed. It warns of two teams that also meet in another round, and
  refuses nothing for it. Swiss systems, round robins and random rounds take
  it, a knockout does not. *Unpair round N* moved into the same menu.

- **The lists of matches show who plays white.** Where the sides of a match
  have roles, as in the Dutch system, a light square stands before the side
  named first and a dark one before the other, in *Rounds*, in *Matches* and in
  print. For a sport without colours, set the phase's *Roles of the sides* to
  no.
- **The matches of a Swiss system show the points before the round.** From
  round 2 on, the points each side had when the round was paired stand after
  its name, also when an earlier round is looked at later: in the Dutch system,
  and in a Monster DYP drawn by points for the two of a team together, unless
  the phase was added by an earlier version.

### Changed

- **A round says of how many.** The phases of the overview, the heading of the
  round shown under *Rounds* and the card of each group say "Round 2 of 5"
  where they said "Round 2". Where the results decide how many rounds there
  are, as in a double elimination whose grand final may be played again, and in
  a phase started with an earlier version of its format, the number is left
  out.
- **Buchholz and Sonneborn-Berger count the partners of a Monster DYP.** Each
  match counts the points of the two opponents less those of the partner, as a
  strong partner makes a match easier; before, partners did not count. A cut
  leaves out a whole match rather than one of its two opponents. Where everyone
  plays with a fixed team or alone, nothing changes. Phases saved before keep
  counting as they did until they are edited.
- **The phases are set up in one form, and saved together.** Before the start,
  *How it is played* shows the form of all phases, at every level the same for a
  template and for phases of your own: change them, add and remove some, then
  *Save*. Saved, they are a summary to read, which also names the match format
  and drawn pairs and marks what differs from the template; *Edit* opens the form
  of all of them again. Nothing counts before it is saved, so changes need not
  fit one by one, and one *Undo* takes back all that was saved at once. Leaving the
  form with changes, by *Cancel*, a link or the browser's Back, asks whether to
  save them, discard them or keep editing, and then goes on; closing or reloading
  the page has the browser ask. Choosing another template or own phases asks
  before it discards changes made in the form. *Start*, *Undo* and *Redo* wait
  until the changes are saved. After the start, each phase is added and edited in
  its dialog as before.
- **A score counts in the standings by default.** With the match format *Score*,
  a round robin, random rounds and a Monster DYP break ties of the points by the
  points (or goals) difference, then the points scored, before the tie breaks
  they had; with *Best of games* by the games difference first. The comparison
  across groups does the same. The setup changes the order of the standings with
  the match format, also where that is set for every phase at once, unless the
  order was changed by hand. Swiss systems and knockouts rank as before, and so
  do phases added before, whose settings now count as changed where they differ
  from this.
- **Each phase says how long it takes before it is saved.** Below
  its settings stands how many rounds and matches it takes with the entrants
  entered, or why it cannot start with them, e.g. too few for its groups, and
  a warning above 50 rounds; it changes as the settings do.
- **Round robins and random rounds play FIDE's Berger tables.** The pairings, the
  order of the rounds and the sides are those of the printed tables, the numbers
  drawn by lot. So everyone is about equally often on side A and on side B, e.g.
  white and black: in a round robin, each as often but for one match. The last
  seed was on side B in every match of a round robin of an even number, as was
  every late entrant. The numbers of a round robin are turned so that the best
  two seeds meet in the last round, rather than about halfway. Random rounds
  play the first rounds of the table. A knockout whose first round has results
  can no longer be changed to a round robin. Phases saved before keep their
  rounds and sides until they are updated in their settings, which a round robin
  or random rounds with results mostly refuse.
- **A draw in a best of 3 is questioned.** Where a draw is typed (`1 x`) or
  chosen for a match of an odd number of games, Tournamo points out that such a
  match seldom ends in one, but takes it. A draw that a drawn game leads to is
  not questioned. In a knockout, a tied score typed with its winner
  (`3 2-2 1`) no longer says that the match needs one.
- **The win-draw-loss record shows the byes.** Where an entrant had byes,
  the *W-D-L* column adds them after the record, e.g. 2-1-0 +1 bye, so that
  the points of a bye show where they come from.
- **The Swiss system template adds a phase called "Swiss system".** Its phase
  was named by its format, the Dutch system; the format stays the same.
- **The setup's phases are headed "Phases" throughout.** The card of *How it is
  played* was headed "Phase" until there were several.
- **German names each bracket of a double elimination alike throughout.** They
  are "Gewinnerseite" and "Verliererseite" in the names of the rounds, the
  messages and the manual too, as in the headings of the bracket, and a round
  is "Runde 2 der Verliererseite" where it was "Verliererrunde 2".
- **Templates are listed by name in every language.** *How is it played?*
  lists them in the order of their names in the language shown; in German they
  kept the English order.
- **Ending an absence earlier is labelled.** In a phase's *Players*, the field
  of an absence's last round says *Last round* and what leaving it empty means,
  and its button is called *Change last round*.
- **The start names the phases still to save.** While phases are set up under
  *How it is played* but not saved, *Start* says to save them first rather than
  that the competition has no phase, and leads to *Save*.
- **The start shows the draw.** Starting a competition shows the phase it
  started in its *Bracket*, its *Cross table* or its *Rounds*, whichever shows
  who meets whom (the *Overview* where several start at once); starting a later
  phase shows its draw too, rather than *Matches*.
- **A result says what it did.** After a result, Tournamo also says who moves
  on to which round of a knockout, who drops into the loser bracket and who is
  out, or in which place a final, a match for third place or the last match of
  the loser bracket leaves them, that a round or group is finished (and which
  round to pair next, where it is paired when asked), and who won the phase
  once it is finished.
- **The matches a match waits for are named in order.** Typing a result of a
  match of a knockout that cannot be played yet names those it waits for in
  ascending order, "matches 1, 2" where it said "matches 2, 1", and each once.
- **A typed name lists the matches playable now first.** Where part of a
  name fits several open matches, *Matches fitting …* lists those ready in the
  order of *Matches*, then the others, and the message asking for the
  number names the first of them. The hint under the field and the manual say
  that in a round robin, which schedules every round at once, a name needs the
  number of its match.
- **Nobody sits out twice in a row in a Monster DYP** where someone else with as
  few byes can. Before, once everyone had sat out equally often, the draw could
  leave out again who had just waited. Phases saved with 0.6.0 and earlier
  play on as before until they are updated in their settings.
- **A Swiss system pairs each round when asked.** The Dutch system and a
  Monster DYP drawn by points no longer pair a round on their own: *Pair round
  N* under the matches (the CLI's `pair`) pairs it, round 1 included, once the
  round before has every result. Until then the round can be prepared, so
  absences and byes asked for, withdrawals and entrants joining late count in
  it, also in round 1; who is absent is named next to the button. *Unpair round
  N* (the CLI's `unpair`) takes a pairing back while none of its matches has a
  result; a result of the round before is reopened only then. The list of
  competitions says "Round N to pair" meanwhile.
  Competitions saved with 0.6.0 and earlier keep pairing on their own until
  their phase is edited, which updates it to pairing when asked.

- **More of a competition at once on a big screen.** Once started, a
  competition uses the width of the screen where what it shows needs it; the
  standings of the groups stand side by side where there is room, and names in the standings and the
  ranking no longer break over two lines where the table has room for them.
  Each entrant of the setup takes one line, removing it is the bin icon.
- **A bracket shows its byes.** Every round of a knockout's bracket has all
  its pairings, as a printed bracket does: of five entrants the quarterfinals
  are four pairings, three of them against a *bye*, whose entrant the
  semifinals name. Before, those pairings were left out and the entrant tagged
  "bye" in the next round.
- **A round at a glance.** Where the list of matches has room (a laptop beside
  the standings, a tablet), a match to play takes one line: the names with
  their buttons between them, any other result behind *…*. A finished match is
  edited by the pencil and reopened by the arrow back, as in the bracket, so
  that its line is no longer two buttons wide.
- **Matches take fewer rows.** The phase, group and round of a match stand with
  its number rather than on a row of their own. A score is entered on the line
  of the names where there is room, else each value beside its name; the games
  of a best of are a scoreboard, a column per game, that takes two rows however
  many of its up to seven games are played, where a best of five took a row per
  game (on a phone, a best of five and longer lie below the names). *Report*
  and *Details* stand beside the values where there is room, any other result is
  behind *…* everywhere, and where the list is narrow the names are stacked,
  each beside its button. Printed, every match takes one line, whatever its
  format, and the rounds of groups use the width of the paper, with the scores
  of the games.
- **Each part of a competition is a place of its own.** Its *Overview*, its
  *Entrants*, each of its phases and, once started, its *Ranking*, the same
  before and after the start: on a big screen listed in a sidebar, each phase
  with how many of its matches are played; on a phone in a bar at the bottom
  (*Overview*, *Phases*, *Entrants*), a phase leading back to the list of
  phases by its arrow. A started phase shows its views as tabs: *Standings*,
  *Bracket* or *Cross table*, *Rounds* (its matches) and *Settings*. Where it is
  played in groups, chips show one group or all of them, in every view, and the
  choice stays while switching tabs. Each place has an address of its own, so
  a reload and the browser's back button keep it, and a phase reopens in the
  view seen last. After the start the entrants are corrected and withdrawn on
  their page rather than in a dialog. Cards lift off the page by a shadow
  rather than a border, and joined buttons, e.g. the groups, are rounded off.
- **What to play next, in one list.** *Matches* (in the sidebar, and on a phone
  in the bar at the bottom with how many are ready) lists the matches being
  played and below them *Upcoming*, every other match without a result of every
  phase under way, in the order they are best played in: those of the players
  with the most matches left first, so that no group holds up the end (e.g. a
  group of five before one of four), then those that can be played now, then
  those whose players rested longest. A match that is ready can be started and
  reported in its row; one a player of which should play another match first
  says which, and one a player of which is playing says who and in which match,
  so that an important match is seen, and its players called, before it can
  start. The order is only a suggestion: any match can be reported, and any
  started unless a player of it is playing. The first 50 are shown, more with
  *Show more*. Each names its group and round, and its phase where several are
  under way; *Phase* narrows the list to a phase or one of its groups. *Pair
  round N* and starting the next phase stand above the matches. The start, and
  starting a phase, lead there, and results typed in find the matches of every
  phase. A phase's *Rounds* now show every match round by round, without
  *Playable now*.
- **The overview says what is left to do.** Before the start it is a checklist:
  *Entrants*, *How it is played*, each a page of its own and ticked once done,
  and *Start*, which says why the competition cannot start yet, or how long its
  first phase takes. What is set up of the phases and not added yet stays while
  another page is looked at. Once started, *Needs you now* lists the rounds to
  pair, the phases that can start (with a tie their cut goes through) and how
  many matches are ready, beside the phases, each with its round and a bar of
  its matches played, and of groups how far each group is; once finished, the
  podium.
- **A phase's players have a tab of their own.** *Players* lists the phase's
  absences (marked, changed and taken back there rather than in a dialog under
  its rounds), who joined late with the rounds they missed, and every team with
  whether it plays the round to come. After the start, *Entrants* marks an
  entrant absent by their name, tags those absent with a link to the phase, and
  adds an entrant arriving late with *Add* (no longer under the rounds).
- **Each group has its own rounds.** Where a phase is played in groups, its
  *Rounds* show a card per group, side by side where there is room, rather
  than one list of every group's matches with one choice of round: each card
  lists its group's rounds up to the current one, the later rounds folded to a
  line of their pairings, and its *…* is the menu of the group's round.
- **Some motion, where the system allows it.** A result just reported
  settles into its line, the toast rises into place and the *Round* menu drops
  in, each in 150 ms; none where the system asks for less motion.
- **A swipe goes to the next group.** On a phone, swiping sideways across a
  phase played in groups shows the next or previous group, as its chip does.
- **Scores are entered from the bracket.** In a knockout whose match format
  enters more than who won, e.g. a score or games, a click on a match to play
  opens the dialog entering its result, and the hint above the bracket says so
  rather than asking for the name of the side that won.
- **The field typing in results is always there.** Where there is room, the
  field above the matches is shown without opening it, and `/` takes the focus
  there; on a phone it still folds behind *Type in results*.
- **The help, the language and the colours are always at hand.** Rather than
  in a footer at the very bottom of the page, the help, the manual, the source
  code, the language (a globe) and the colours (a sun, a moon or a screen for
  the system's) show as a row of icons, each named where the pointer rests on
  it, at the right of the bar on top or at the bottom of a competition's
  sidebar; where the screen is too narrow for the sidebar, in a menu behind
  "…" at the right of the bar.
- **A table is only as wide as it needs.** On a wide screen, the standings
  (unless groups stand side by side), the ranking, the cross table and who
  plays no longer stretch over the whole width, which spread a row's numbers
  far from its name.
- **Every view as wide as the others.** On a wide screen the overview, the
  matches, a phase's rounds, its bracket and its other views no longer each
  fill the screen: they are all as wide as a list of entrants, wider only
  where a table, a bracket or groups side by side need it, so that the page
  keeps still from one view to the next.
- **The levels of the settings are a switch.** *Basic*, *Advanced* and
  *Expert* are a pill-shaped track, the level chosen raised on it, beside the
  heading of *How it is played* and above the form of a phase, rather than a
  row of radio buttons after "Settings shown".
- **The settings of a phase are in sections.** The form of a phase groups its
  settings under three headings, *Who plays*, *How matches are played* and
  *Standings*, its labels and choices lined up in two columns; the long label
  of a metric's setting wraps rather than running into its field.
- **A long table keeps its header in sight.** Standings, the ranking and the
  players longer than the screen scroll within their card, their header row
  staying on top.
- **A phase waiting for another says what it waits for.** Instead of a count
  of matches played, its *Start* names, of groups, the groups with matches
  left and how many each has, e.g. "3 matches in group A"; of a phase without
  groups, e.g. a knockout, the matches left by number and stage, e.g. "match 4 (Third
  place)", or their count where there are many. The ranking says the same for
  each phase entrants wait for.
- **The help opens over the page.** The question mark, and the links to the
  help such as *How it works*, open it as a dialog over what is shown; closing
  it (*Close*, Escape, or a click beside it) leaves you where you were. Before,
  the help was a page of its own, whose arrow back led to all competitions
  even when it was opened from a competition.

### Fixed

- **Undo no longer crashes the page after a change in another tab.** After a
  match was reopened or its result edited, and its round then unpaired in
  another tab, *Undo* or *Redo* stopped the page; so did *Undo* after the start
  of a phase was undone and the phase then removed in another tab. Now it says
  what it did, or that the competition was changed elsewhere.
- **The bracket no longer names a match nobody plays.** After a double forfeit
  in the winner bracket of a double elimination, it said *Winner of 5* for a
  match 5 that is never played; now it names who goes on from it. The grand
  final played again reads *not needed* as soon as that is clear, also where a
  double forfeit left the grand final as the last match.

- **A Swiss says how long it takes.** The setup said that a phase of the Dutch
  system, or of a Monster DYP drawn by points, takes 0 rounds and 0 matches. It
  now gives its rounds and matches. Where more rounds are set than the entrants
  are sure to have pairings for, it says "up to", and *Start* asks whether to
  start although the phase may end early, or to add entrants or change the
  rounds or the format first. While the phase runs, its settings warn of it as
  long as it may still happen.
- **The setup stays fast with many entrants.** How long a phase takes was found
  by playing it out after every change of its form, which held the page up with
  a hundred entrants. It is now calculated. A phase set up with an earlier
  version of its format says it again once its format is updated.
- **The first list of choices opens in its final look.** On a slow connection
  the first one opened, e.g. the criteria of a ranking, showed without its style
  and then moved from under the pointer; a page used offline before any was
  shown lacked the style altogether.
- **Editing asks before it redraws what came after.** Saving another result of
  an earlier match, or other settings of a phase, could pair a Swiss round anew
  that was already paired, or start a later phase again with other teams, without
  a word. Now it is asked first, naming the rounds or the phase. For a result,
  *Keep the matches* (before: *Correct anyway*) changes it alone and leaves
  everything after it; *Pair again* or *Start again* draws it anew, as long as no
  result is in the way. An edit that changes nothing later is saved at once.
- **After *Keep the matches*, places and medals go by who played on.** A
  corrected group result that moved an entrant into a qualifying place, after
  the knockout had started without them, ranked them among those who played it:
  they could get a medal, even win. Now they are placed by the group phase,
  first of those who did not go on, and whoever did go on by the knockout. The
  groups' standings mark those who went on, whatever their place is now.
- **After *Keep the matches*, nobody plays two of the next phases.** Where one
  phase took the first places and another the places after them, and a result
  corrected between their starts moved an entrant across the cut, the second
  started with an entrant playing the first already, and left another out. Now
  it takes those the first did not, also where someone withdrawn from a group
  between the starts moved the places. A competition saved after two such starts
  is played through by the new rule, too: the second phase gets other entrants,
  which the competition says on opening, or, where it has results already, the
  competition no longer opens. What is stored of it can still be exported.
- **The start of a phase is not undone where another would change by it.** After
  such a correction, a withdrawal or an absence, undoing the start of the first
  phase would start the second with others. It is refused, naming the second,
  whose start is undone first.
- **A tie is not warned of twice.** Where two phases take the places before and
  after a tie, only the start of the first warns that the lot decides, no longer
  the start of the second too, for which nothing is left to decide.
- **A tap on the message of what was just done only dismisses it.** It went
  through to what the message covered, e.g. a name in the bracket, and so
  reported a result.
- **A phase's *Players* say who does not play in the round.** Everyone not
  absent or withdrawn was said to play, also with a bye or once knocked out.
  Now they say *bye*, *no more matches*, or *waits* where someone plays on, but
  not in this round, e.g. while only the loser bracket plays. Once the phase is
  finished, they no longer show a next round nor offer *Mark absent*. The round
  shown, which an absence starts with by default, is no longer one too late where
  a group has yet to pair a round that another has played.
- **A tab that is behind no longer overwrites what another tab saved.** With a
  competition open in two tabs, one that could not read what the other had
  saved, e.g. since that one ran a newer version, could still be used once the
  other was closed, and its next change replaced the results saved there. Now
  it stays read-only and asks to reload the page.

- **Drawn pairs that no longer fit can be taken back where they were chosen.**
  In the basic settings of a template, choosing a Monster DYP hid the checkbox
  *Draw your partner (DYP)* although it was ticked and was what did not fit. Now
  it stays until it is unticked.
- **A Monster DYP with drawn pairs says what to do.** The basic settings said
  only that there were errors in the advanced settings. Now the format says that
  it draws partners itself, so to untick *Draw your partner (DYP)*. In a phase
  after one of drawn pairs it also says that the advanced settings can split the
  pairs for that phase alone.
- **Unticking *Draw your partner (DYP)* keeps the Monster DYP just chosen.** For
  phases already added, the format went back to the one before without a word.

- **Starting a Swiss says to pair round 1.** The message of the start said
  "0 matches to play". It now says to pair round 1 to get the first matches,
  and the phase no longer counts "0/0" matches before that.

- **How far a phase is counts all its matches.** A knockout or a Swiss system
  counted only the matches scheduled so far, so that its bar went back after a
  result or on pairing a round (5/6, then 6/8). Now the matches of the rounds to
  come count from the start, for each group too: a knockout of eight with a
  match for third place goes from 0/8 to 8/8. What a withdrawal or an absence
  leaves out no longer counts. A group is marked as done only once it has no
  round left to pair. A Swiss started with an earlier version of its format
  counts as before.

- **A Swiss that ran out of pairings keeps saying so.** Where no pairing was
  left for a round, only a passing message said that the phase ended there. Now
  its *Rounds* and *Settings* say so, and *Unpair round N* is in the *Round* menu
  of the last round also without groups, where it was missing: until then a
  result could not be reopened nor fewer rounds set.

- **No empty choice of rounds.** The choice of the round shown was there, empty,
  before round 1 of a Swiss was paired. It is now hidden until then, and while a
  typed result shows the matches it fits, whichever their round.

- **A refusal names the round changed by hand.** Where only the matches of a
  round changed by hand were in the way of editing a result or a phase, or of
  taking back an absence or a withdrawal, the message said to reopen the match
  of a later result, though there was none. It now names the round, and says
  to unpair it where that helps.

- **The dialog editing a result lies above the page.** In *Rounds*, the tabs of
  the phase, the sidebar and the buttons of other matches covered parts of it, so
  that a tap on *Cancel* could reopen another match.

- **The bracket no longer offers to reopen a match decided by an absence.**
  Reopening it was refused, since the result goes with the absence. The
  bracket now says *Absent* instead, on the line of whoever was absent.

- **Both sides of a knockout match can be missing.** Marking the second of them
  absent was refused, since the first absence had sent them on, and in a final
  even the button was gone. Now both lose the match, and whoever comes next
  goes on. The dialog proposes the round of that match. Matches played since
  are named, to be reopened first.

- **A match won by an absence can be edited.** Its pencil opens the result as
  for any other match, e.g. to choose *Neither turned up*. The absence stays for
  the other rounds.

- **An entrant with a bye can be marked absent.** Marking someone absent was
  refused where they had a bye in one of the rounds, with the advice to mark
  them absent instead. So with an odd number of entrants in a round robin or in
  random rounds, nobody could be marked absent from the first round to the end.
  Now the matches of those rounds are lost by forfeit, and the bye becomes an
  absence, worth the *Points for an absence*: 0, unless set otherwise. In a
  knockout, the bye stays.

- **A withdrawn entrant scores for no bye after they left.** In a round robin or
  random rounds with an odd number of entrants, a bye still to come counted for
  them, e.g. a point in random rounds. Now it counts as an absence. Withdrawals
  entered in an earlier version stay as they were.

- **An absent entrant of a knockout is no longer listed with a bye as well.**
  They could have a bye for their absence and a match lost by forfeit in the
  same round, and byes in rounds after they were out, each counted as an
  absence. Only where a knockout was ranked by points, with points set for an
  absence, can the points of a competition saved before change by this.

- **A match lost by a withdrawal says so.** In the list of matches it was
  noted *Absent*, though it goes with the withdrawal, which is taken back
  under *Entrants*. Now it says *Withdrawn*, there and in the bracket. Where
  the other side was absent, the bracket notes each on its own line, and the
  list says *Absent*.

- **No bronze for a crowd.** Where a finalist and the loser of a semifinal
  withdrew from a knockout, the four losers of the quarterfinals shared third
  place and each got a bronze medal. Now nobody gets bronze where more than
  three share third place; the places stay as they were.

- **Clearing the last rating keeps the ratings shown.** Where they showed
  because an entrant had one, e.g. pasted with the names, clearing the last one
  removed the field being edited with all the others. Now they stay until
  *Ratings* is switched off.
- **A phase of pairs counts only who goes on.** After a withdrawal, a later
  phase of drawn pairs, or of the best with the worst, did not start although
  the entrants left made pairs; and a started phase of an odd number of
  entrants could be changed to pairs, which left one of them out without a
  word. Now those withdrawn do not count, neither at the start nor in what the
  settings of a phase not started yet say of its entrants, rounds and matches.
  A competition saved with a phase that left an entrant out this way (possible
  since 0.6.0) no longer opens; it can still be exported.
- **An edit to pairs that do not come out even says so.** Changing a started
  phase of an odd number of entrants to drawn pairs, or to the best with the
  worst, was refused by saying that the phase had started with its own
  entrants, or with a reason in English. Now it says that the phase cannot
  form its teams of that many entrants.
- **An edit to take entrants from an unfinished phase says so.** Changing a
  started phase to take its entrants from a phase that was not finished when
  it started was refused by saying that the phase had started with its own
  entrants. Now it names the phase that was not finished.
- **The average Buchholz of opponents shows two decimals.** Its column in the
  standings showed up to nine, e.g. 4.666666667, and pushed the next columns
  off a narrow screen; now it shows 4.67. The ranking still compares the exact
  average.
- **A number not taken in the ranking or metrics of a phase stays shown.**
  While such a number was still to be corrected, entering one in another
  setting made ranking and metrics follow the format again, so that changing
  the format dropped what was typed.
- **The basic view's places say what is wrong with them.** Where a phase does
  not take the number of places typed, e.g. *best six*, a screen reader now
  reads why with the field, and *Add phases* leads to it.
- **Errors in settings not shown are pointed out.** With e.g. *x* typed as the
  first place a knockout takes, and then the basic settings chosen, *Add phases*
  did nothing, without a word. Now it leads to *There are errors in the advanced
  settings*, with a link to them. An error naming a setting not shown is
  no longer spelled out, e.g. that a format does not take drawn pairs.
- **A phase whose sources send both single entrants and pairs says so.** Adding
  it did nothing, without a word.
- **The basic view of a template's setup follows the other settings.** What it
  shows of a phase was decided once: places or groups chosen at the advanced
  settings, before the phases were added, did not show on coming back to the
  basic ones, nor did what was wrong with the places. Now they do.
- **A ranking criterion that repeats another says so.** Adding Buchholz again
  next to one with its default settings did nothing without a word, and a
  setting that made two criteria the same turned back. Now both stay, the later
  one with *This is chosen twice*, and the phase can be added once the two
  differ.
- **Removing a criterion the ranking holds twice no longer stops the page.**
  With e.g. two Buchholz in the ranking, removing one of them froze the page
  until it was loaded again.
- **What is wrong with a ranking criterion is not numbered as one.** Why a
  number was not taken got a number of its own in the list, and the criteria
  after it moved on by one.

- **A double click reports one match.** Where a reported match leaves the list
  or shrinks to one line, the next one takes its place; the second click of a
  double click or a double tap on *Wins*, *Draw* or *Report* was taken for that
  match too. For a moment after a result is reported, the buttons reporting
  one now take no click or tap, in the bracket as well; the keyboard reports at
  once.

- **The list of competitions follows other tabs.** A competition created,
  imported or deleted in one tab appears in, or leaves, the list shown in
  another at once, rather than only once that is reloaded.

- **A competition opened in a second tab misses nothing.** A result or a new
  name saved in one tab while another was still opening the competition did not
  show there until the next change, e.g. a final on a second screen; now it
  shows at once.

- **The focus moves on to a competition opened from the list.** Once it is
  created, imported or opened, the focus is on what it shows, rather than lost
  on the page, and a screen reader says that a new one was created. Where it
  does not open, the focus is on why.
- **Pairing a round from the overview keeps the focus.** It moves to the
  heading *Needs you now*, rather than being lost with the button.
- **Deleting a competition keeps the focus in the list.** It moves to the
  button deleting the next one, rather than being lost with the row.
- **The storage warning keeps the focus.** *Don't show again* and *Install the
  app* move it to the page's content, rather than losing it with the button.
- **Removing a source of a phase keeps the focus.** It moves to the button
  removing the next source, or to *Add source* once none is left.
- **A withdrawn entrant is called withdrawn in the rounds.** Under the rounds
  after their withdrawal they show as *Withdrawn*, and beside *Pair round* as
  paired without the withdrawn, no longer as *Absent* as if they were expected
  back.

- **A metric says once what needs it, and where.** Its row in the settings
  named a criterion twice when both the ranking and the comparison across the
  groups rank by it, and named criteria of the comparison without saying so;
  now each is named once, those of the comparison as such ("needed by the
  comparison across the groups: more points per match").
- **The toast shows where the system asks for less motion.** What a result
  did was gone at once there; now it shows for as long, without fading.
- **The toast uses the width of a phone.** What a result did was fitted into
  half the screen there; now it takes the width its text needs, so it is lower
  and covers less of the page. A name longer than a line wraps in it rather
  than running past its edge.
- The mark of a changed source in the basic settings of a phase is named by
  what its row says (*Changed: the best of Group phase*), not *Source 1*.

- **The entrants fit a phone once the competition has started.** Where the
  list is narrow, an entrant's *Mark absent* and *Withdraw* (in German
  *Als abwesend eintragen* and *Zurückziehen*) wrap below its name instead of
  running off the screen, the text of *Mark absent* breaking between its words
  to take fewer lines, and a long name breaks rather than run past the card.
- **The choice of a round fits a phone.** In a double elimination's *Rounds*,
  whose rounds have long names, it made the page scroll sideways; now it stays
  within its card, cutting off a name the heading below says in full.
- **The metrics of a phase fit the narrowest phone in German.** At the expert
  level, their table made the whole page scroll sideways at 320 px.
- **Undo and redo describe a forfeit alike.** Undoing a result won by forfeit
  said only who won; now undo and redo both say it was by forfeit.
- **A result names the winner's score first.** What a result says after the
  winner's name, e.g. on reporting it, gives the winner's score first ("Ann
  won, 2–1"), where it gave the left side's ("Ann won, 1–2").
- **The help points to the field results are typed into.** It named the
  phone's button *Type in results*, which the desktop does not show.
- ***Earlier starting place* says "phase".** Its description spoke of the
  seeding of the "division", a word Tournamo uses nowhere else.
- **A finished phase no longer says "as things stand".** Once a group phase is
  finished, the lines of the places compared across the groups say who goes
  on, without "as things stand".
- **A printed page says what it is.** It is headed with the competition, the
  phase and its view (or the place, e.g. *Ranking*), and the date and time of
  printing. Buttons, fields to fill in and notes on how to operate the page are
  no longer printed, e.g. among the entrants, the players and the matches of a
  round, nor an empty margin on the left of wide paper.
- **A printed bracket shows every round.** One larger than the paper is split
  over sheets, upright or sideways, rather than cut off at its edge: each takes
  some matches of a round and what follows from them, headed with its rounds and
  which of them it is, e.g. "Round of 64 to Semifinals · 1 of 2", and the last
  rounds have a sheet of their own. Each group starts a sheet of its own, unless
  all of them fit on one. It is printed smaller, down to three quarters, only where
  that saves sheets.
- **Long printed lists start on the first sheet.** Standings, a cross table, the
  ranking, the entrants or the matches of a round longer than a page start below
  the heading and go on over further sheets, rather than leaving the first with
  only the heading. Each of several groups still stays whole on a sheet where it
  fits.
- **A printed table shows every column.** One wider than the paper, e.g. the
  cross table of 40 entrants, is printed smaller, as wide as the page, rather
  than cut off at its edge.
- **Copied standings name their group and who goes on.** The text *Copy* takes
  of a group's standings starts with the group's name, and where teams go on to
  another phase, its last column names that phase in their rows.

- **The bar of a competition has a name of its own.** A screen reader called
  both the bar with *Undo*, *Redo* and *Export* and the links to the parts of
  a competition the navigation *Competition*. The bar is now a group called
  *Competition actions*.

- **Settings for all phases keep the template.** Changing the match format or
  *Draw your partner (DYP)* for all phases in the basic settings made the
  phases changed forget the template they came from: the setup no longer named
  it, or listed them as added, and the competition could open with the advanced
  settings. Competitions changed so before stay as they are.
- **A new phase no longer starts as a copy of one already there.** After the
  adding of a phase was undone, the form of a new phase starts out at it; it
  kept doing so once the phase was redone or added again.
- **A knockout offers no draw.** The result of a match in its dialog, in *Edit
  result* and when overriding a score no longer offers *Draw* in a knockout,
  which refuses draws (its games still may be drawn), and what typing a result
  hints at no longer names `X` there. A tied score or a drawn best of 1 no
  longer counts as a draw there either: the match stays undecided, with a
  warning that it needs a winner, chosen with *Override result* or typed after
  the score, e.g. `3 2-2 1`.
- **The field of an absence's last round shows its own absence's.** In a
  phase's *Players*, once an absence was taken back, the field of the next one
  could keep the last round of the one taken back, which *Change last round*
  then gave it. After undoing a change, the field shows the earlier last round
  again.

- **A number not taken stays while other settings are changed.** Where the
  settings of a phase did not take what was typed, e.g. *1O* groups, changing
  another setting put the number from before back without a word, and the phase
  could be added with it. Now the text stays, with why, until that field is
  corrected or a change replaces or removes it, and it moves along with its
  entry as a list, e.g. the order of the standings, is rearranged.
- **Pages print in light colours also where *Dark* is chosen.** They printed in
  the dark ones, with text too pale to read on white paper.

## [0.6.0] - 2026-12-10

Competitions saved with 0.5.0 and earlier open unchanged, and play on as they
were set up: their Buchholz, Sonneborn-Berger and Monster DYP keep counting
and drawing as before until their phase is edited. Earlier versions cannot
open what this version saves: the files it writes, and the competitions it
changes in the browser.

### Added

- **The Swiss system of chess.** FIDE's Dutch system as a format: every round,
  once the one before is finished, players of the same score meet, nobody
  twice, colours alternating (side A plays white), the bye to a player of the
  lowest score who had none, paired as bbpPairings, FIDE's reference, pairs
  it; 200 players pair a round in well under a second. It suggests ranking by
  points, Buchholz cut 1, Buchholz, Sonneborn-Berger and direct encounter. A
  "Swiss system" template sets it up.
- **FIDE's tie-breaks.** Buchholz and Sonneborn-Berger with cuts and medians
  (Bh C1, SB M1, …), direct encounter (DE), progressive scores (PS, also with
  a cut), Koya points (KS), the average Buchholz of opponents (AOB), rounds won
  (WIN, WON), matches played and won as side B (BPG, BWG), rounds elected to
  play (REP) and the earlier starting place (TPN), each with its column where
  it has one. A ranking may list a criterion again with other settings.
- **Forfeits.** A match is decided by a forfeit of one side or both; the
  dialog of a result offers it. A forfeit has no score, counts as a match won
  and lost, and is shown as + and − in the cross table. In a knockout both
  sides of a double forfeit are out, in the winner bracket of a double
  elimination both drop into the loser bracket. Losses played and by forfeit
  can score points of their own.
- **Absences, byes asked for and withdrawals.** An entrant of a started phase
  can be marked absent from some rounds or to the end, their matches without a
  result lost by forfeit; where a round is not paired yet, a full-, half- or
  zero-point bye can be asked for instead. A round with too few present is one
  of byes alone, which the next round follows at once. An entrant who leaves
  the competition is withdrawn: they lose their matches left by forfeit, keep
  their results, rank after everyone else of their phase and go on to no later
  phase. Both are taken back while no later result depends on them.
- **Late entrants** join a running Swiss, Monster DYP by points, round robin
  or random rounds after the start, placed by their rating.
- **Monster DYP** avoids repeated partners and opponents, and can draw
  opponents by points, as the Swiss system does, partners still at random.
- **Correcting a result in place,** where editing it is refused because later
  results would no longer fit: everything after it stays, and the standings
  count the corrected result. A knockout takes it only with the same winner.
- Roles of the sides (expert setting), such as white in chess.
- Every change is saved with the time it was made.
- **A manual** for operators, in English and German, online next to the app:
  how to run a competition, each task, and every format, template and
  criterion with its settings. The help, still offline, is its short version
  and links to it.

### Changed

- A competition is saved in format 6 (0.5.0 saved format 5): every change with
  its time, every phase with its template and the roles of its sides.
- **Templates instead of presets.** A competition without phases is set up by
  a template (groups and knockout, rounds and knockout, single or double
  elimination, Monster DYP, round robin, random rounds, Swiss system), whose
  phases are changed before they are added. The DYP preset is gone: a double
  elimination by drawn pairs is the same. The competition remembers its
  template, and says which phases were added to it or removed. In the CLI,
  `add-template` replaces `add-preset`.
- **A simpler setup.** Settings show at a level, basic, advanced or expert;
  at basic, each phase shows only its format, where its entrants come from
  and the few settings anyone decides, with the match format and DYP set once
  for the whole competition. Settings not changed by hand follow a new format,
  ranking and scoring their suggestions; what differs from the template or
  the defaults is marked with a dot, or counted where the level hides it.
  What a plugin does shows on its ⓘ.
- Buchholz and Sonneborn-Berger count byes and forfeits as FIDE's regulations
  of March 2026 do (an opponent of one's own points), where they counted no
  opponent and a game played. Phases of saved competitions count as before
  until edited.
- A new version of the Monster DYP, avoiding repeats; phases saved before draw
  as they did until their settings are saved.

## [0.5.0] - 2026-11-21

Competitions saved with 0.4.0 and earlier open unchanged. Earlier versions
cannot open what this version saves: the files it writes, and the competitions
it changes in the browser.

### Added

- **Phases.** A competition is played in several phases, each taking its
  entrants from the registration or from places of the phases before it, e.g.
  a qualification, then knockouts for places 1–8 and 9–16. A phase is named,
  started by hand once the phases it takes entrants from are finished, and its
  start can be undone while it has no result. The standings draw a line below
  the places going on; where it goes through a tie, the lot decides who goes
  on (asked first), while the tied keep their shared rank. The ranking of the
  competition places everyone by the phase they reached. Match numbers are
  unique in the whole competition.
- **Groups.** A phase can be played in several groups of one configuration,
  dealt by a draw (back and forth, at random, or in blocks playing for places
  of their own) and seeded by rank, at random or keeping groups apart. The
  same place of different groups is compared by criteria of its own, by
  default the points per match. Matches, standings, bracket and cross table
  are shown per group.
- **Ratings.** Entrants can be rated (e.g. by Elo), also in a pasted list
  after a `;` or a tab. The start orders the registration by rating, which
  seeds brackets and deals groups; the best rated can go straight to a later
  phase ("Only some places"). Ratings are saved with the names, not in the
  competition's history.
- **Teams (DYP, #1).** A phase can be played in pairs, drawn by lot at its
  start or paired best with worst, which stay together in later phases unless
  one splits them up, e.g. for a knockout of singles after a DYP. A team is
  named by its members, and a result can be typed with either name.
- **Presets** set up all phases of a competition at once: "groups then
  knockout", "qualification then knockouts" and "DYP". They add ordinary
  phases, which one undo takes back.
- **Columns of the standings** are chosen per metric and table. By default a
  table shows what it is ranked by and what that is calculated from; "Add
  metric" adds others.
- **Editing a result.** A finished match is corrected with "Edit"; results
  reported after it stay as long as they still fit, otherwise the dialog names
  the matches in the way.
- **Printing and copying.** The page prints what it shows without its
  controls, and a table of standings or the ranking can be copied as text,
  which pastes into a spreadsheet or a message.
- Names can be corrected after the start ("Entrants" beside "Add phase").
- CLI: `add-phase --name --from`, `start-phase`, `phases`, `presets`,
  `add-preset`, `add-entrant --rating`, `rate`, and `--phase` and
  `--division` for the commands about a phase.

### Changed

- A competition is saved in format 5 (0.4.0 saved format 2): the log names
  each change, and the competition stored next to it holds its phases with
  their divisions, its lots and the ratings.
- A new round-robin phase scores no point for a bye, which with an odd number
  of entrants everyone gets; phases added before keep their points.
- Double elimination from 17 entrants on drops the losers of the winner
  bracket in an order keeping entrants who met apart for longer (as Challonge
  does). Phases added before keep their order until updated in their form
  ("Update to the latest version").
- Single elimination can show and rank by the round of elimination.
- A reopened match starts out empty: a result is corrected with "Edit"
  instead. Undoing a report still keeps its result in the form.
- Entering: a score in the row of a match shows below each side's name; a
  pasted list of entrants adds every line it can, lists the others with why,
  and is one step of undo. A refused reopening or change of a phase names
  every match in the way at once.
- The help covers what testers looked for (the views, how far undo reaches,
  typing in a draw, column headers, teams, exported files). German terms are
  used alike everywhere, and lists of options follow their German labels.
- Library users: the engine reads only the current layout, older files are
  converted by `tournament_app::file::File::read`; undoable-state-machine 0.3
  (`StateMachine::apply_new` and `SessionHistory::apply_new` replace
  `apply_transition` and `apply_in`); a started `Phase` is played by its
  `Division`s (`DivisionData`, `DivisionView`, `DivisionBuilder` replace the
  `Phase*` ones) and ranked by `PhaseStandings`, `SliceRanker::rank` takes a
  `RankingScope`; `PhasePlugins` holds `teams`, `divisions`, `draw`, `seeding`
  and `across`; `Points` holds the points of matches and byes apart. In the
  app, `Session` takes the phase every view and action is about.

### Fixed

- Typed results: Enter in a score completes it (7 becomes 7–21) and reports
  the match; "Type in results" takes the focus; what is wrong with a line is
  named (a match waiting for others, a number too large, no score) rather
  than looked up as a name, and what the result's form would warn of is said.
  A name only part of a longer one in the match typed is refused where an
  entrant of exactly that name plays another.
- Points with decimals (0.1 for a draw) add up exactly, so equal points tie.
  The cross table counts the points of the phase rather than 1 per win and ½
  per draw.
- Undoing or redoing in one tab what another has changed since says so
  rather than breaking the page; a tab takes the name another gave the
  competition.
- Settings that do not fit together say why in plain words and what fits
  instead, also a metric the match format cannot feed.
- Numbers are read as the page's language writes them (German `1.800,5`);
  names are tidied of double spaces and have at most 100 characters.
- A click inside a dialog no longer closes it, and dialogs editing or adding
  a phase ask before discarding changes.
- The bracket outlines the match to play now, keeps the focus on a pairing
  reported, scrolls with the page, leaves out a match for third place against
  nobody, and names the rounds of a double elimination by stage ("Winners
  semifinals, Losers round 3").
- Layout and accessibility: skip links (WCAG 2.4.1); a match's number above
  its pairing; lists of choices and long texts stay within a phone's screen,
  where help of a field shows at its button; on a low screen only the bar
  stays on top; the focus lands where it belongs, without taking it from a
  field typed into; the cross table has a caption.
- Odds and ends: an import says the name it gave; the form warns of a phase
  of more than 50 rounds and says the limits of its numbers (a winning score
  at most 65535, points at most 1000); "winner only" no longer says a match
  may be drawn where the format allows no draws; the games of a best of are
  labelled "best of".

## [0.4.0] - 2026-11-09

Competitions saved with 0.3.0 and earlier open unchanged. Earlier versions
cannot open what this version saves: the files it writes, and the competitions
it changes in the browser.

### Added

- Match formats: right after its format, a phase chooses what is entered for
  each match: who won ("winner only", as every phase so far), the score of each
  side (21–17), or the games of a best of (up to 99), each with its score.
  Scores are entered in the row of the match, or in its dialog, which shows who
  wins by them and takes another result only on request; what looks like a
  typo is pointed out but taken. They are typed in like a result
  (`3 21-17 19-21 21-15`) and reported at the command line (`report 3 21-17`).
  Finished matches show their scores in the list of matches, the bracket and
  the cross table, and on a click what was reported; a match reopened keeps
  its scores. The standings show and rank by the points (or goals) scored and
  conceded and by the games won and lost, and their differences.

### Changed

- A competition is saved in format 2: a reported result is saved as a decision,
  so that it can later say why a match was decided and hold its score.
  Competitions of format 1 open unchanged; earlier versions refuse format 2 as
  a file of a newer version.

### Fixed

- In the browser, the button reopening a match no longer takes no click for a
  moment each time its match shows, as on going through the rounds: only right
  after a report, against a double tap.

## [0.3.0] - 2026-11-03

Competitions saved with 0.2.0 and earlier open unchanged. Once a browser has
opened this version, earlier ones can no longer open the competitions stored in
it.

### Changed

- The browser stores each competition as its file, the one it exports,
  rewritten with every change, rather than as a record per log entry and
  person. A competition stored by an earlier version is moved over by its next
  change. The database moves to version 3: a tab of an earlier version still
  open can no longer save and has to be reloaded.
- A competition that cannot be opened says whether it was saved by a newer
  version or is stored damaged, rather than which log entry or name could not be
  read; the detail still says where.

## [0.2.0] - 2026-11-03

Competitions saved with 0.1.x open unchanged. Once a browser has opened 0.2.0,
0.1.x can no longer open the competitions stored in it.

### Added

- An exported file, and a competition the CLI saves, also holds the competition
  as its log played out, so that a later version can still show it should it no
  longer replay the log. Still format 1: older versions ignore it and open the
  file as before.
- The browser stores the same next to each competition. A competition stored
  by an earlier version gets it when it is next opened. The database moves to
  version 2: a tab of an earlier version still open can no longer save and has
  to be reloaded.

## [0.1.1] - 2026-11-03

Competitions saved with 0.1.0 open unchanged.

### Added

- A help page on how a competition is run and on every format, criterion and
  metric, linked from the list of competitions, the entrants and the phase. It
  names the version.
- Entrants are renamed in place; pasting a list adds an entrant per line.
- Before the start, the phase says how many rounds and matches it takes.
- The view (matches, standings, bracket, cross table, phase) is in the URL, so
  a reload and the back button keep it.
- The cross table shows each entrant's total and tints wins and losses.
- Deleting a competition offers to export it first.

### Changed

- The form of the phase lists every choice and reports conflicts after
  selection. A new phase follows the format's suggested ranking and scoring
  until either is edited; "Apply suggested ranking" follows them again. Fields
  about draws are hidden for formats without draws.
- The bracket draws no box for a bye, so it is about half as high, and scrolls
  within itself.
- Rounds of a knockout are named by their stage (semifinals, final), also in
  the standings.
- The standings show the metrics ranked by right after the names, in the order
  of the criteria.
- A Monster DYP needs at least four entrants and takes at most 100 rounds
  (phases saved with more still load).
- Names of entrants differing only in case are refused.
- The command line uses the same operations and wording as the app.
- Plugin authors: ranking and scoring suggestions moved from the `Plugin` trait
  and derive to `PhaseFormat::suggestions`; `plugin-factory`'s `Draft` exposes
  its fields as a tree (`Draft::fields`) instead of `Candidate`s.

### Fixed

- Accessibility: the focus no longer falls to the page after an action,
  actions and results are announced, and buttons, the standings and the
  preview of a typed result are named properly.
- Phones: matches stack their sides, names break only between words, the
  standings keep rank and name in sight, and the bar and views no longer shift
  or get cut off.
- A number a field of the phase does not take keeps the phase from being saved,
  rather than being dropped unnoticed.
- Escape in a dropdown closes only the dropdown.
- A double tap reporting a result no longer reopens the match.
- Errors show at their field and are gone after the next action; a refused
  change of the phase names the match preventing it.
- An import that fails says why; a competition named only by spaces gets the
  file's name.
- Many smaller fixes to the look (dark theme, tabs, touch targets) and to the
  German wording.

## [0.1.0] - 2026-10-29

The first release, hosted at <https://blacktemplar.github.io/tournamo/>.

### Added

- Formats: round robin, random rounds of a round robin, single elimination
  (with an optional match for third place), double elimination (with an
  optional grand final reset) and Monster DYP.
- Rankings by criteria chosen and ordered per phase: points, wins, draws,
  losses, matches played, Buchholz, Buchholz of Buchholz, Sonneborn-Berger, and
  for knockouts the round of elimination or of the first loss.
- Results reported by tap, in the bracket, or typed (`3 1`, `ali`); every
  result and every action of a session can be undone and redone.
- Standings, a bracket and a cross table, for phones, tablets and laptops, in
  light or dark; English and German; WCAG 2.1 AA.
- Offline and installable; competitions stored in the browser, one tab changing
  a competition at a time; export and import as a file (format 1), which the
  command line (`tournament-cli`, also in the browser as `tournament-web`)
  opens and saves as well.
- A help page, which says that nothing entered leaves the device and that there
  is no tracking, that GitHub Pages, which serves the page, sees the IP address,
  and who the media owner is (§ 25 MedienG).

[Unreleased]: https://github.com/blacktemplar/tournamo/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/blacktemplar/tournamo/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/blacktemplar/tournamo/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/blacktemplar/tournamo/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/blacktemplar/tournamo/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/blacktemplar/tournamo/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/blacktemplar/tournamo/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/blacktemplar/tournamo/releases/tag/v0.1.0
