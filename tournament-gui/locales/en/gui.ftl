# What the GUI says in English. Why an action was refused, and the plugins, are translated by
# tournament-app.

app-title = Tournamo
# the title of the page while a competition is open: the place of it shown, e.g. "Entrants" or a
# phase, and its name
place-title = { $place } · { $name } – Tournamo
# in the heading of a printed page, before the date and time of printing
printed-as-of = As of
language = Language
# whether the page is light or dark
theme = Colours
theme-system = Like the system
theme-light = Light
theme-dark = Dark
undo = Undo
redo = Redo
# under the pointer on Undo while there is nothing to undo, e.g. after a reload
undo-since-opened = Undo covers what was done here since this competition was opened. To change a result reported before, edit it by its match.
# under the pointer on Undo and Redo while changes of the phases before the start are not saved
undo-unsaved = Save the changes of the phases first, or cancel them.
# undoing the start leaves play, so it is asked about first
undo-start-title = Undo the start?
undo-start-description = The competition goes back to its setup, where the entrants and the phase can be changed. Redo starts it again.
undo-start = Undo the start
# $phase: what a phase is called, its name or else its number and format
undo-start-named = Undo the start: { $phase }
# undoing the start of a phase that started with the competition, asked about first
unstart-description = The competition goes back to its setup, where the entrants and the phases can be changed. Starting it again draws the same lots.
# the browser refused to keep what is stored, which a private window does as well; the first line,
# which stays shown when the warning is folded, then what it unfolds to
not-persisted-summary = This browser may not keep the competitions stored here.
not-persisted = For example in a private window, or when it runs short of space. Export them to keep a copy.
# shown while the browser offers to install the page
not-persisted-install = Installed as an app, the page is usually allowed to keep them.
export-this-competition = Export this competition
played-otherwise-summary = This competition may have been played otherwise than it now shows.
played-otherwise = This version of Tournamo replays what was done into other matches, results or ranks than were stored, in { $phases }. What was stored is kept with the competition; export it to keep a copy.
played-otherwise-forget = Keep only what it now shows
played-otherwise-report = This should never happen. Please report it on GitHub, with the exported file attached if you can share it: it holds the names entered.
played-otherwise-report-link = Report it on GitHub
not-opened-export = What is stored of it can still be exported, e.g. for a bug report or a later version.
install = Install the app
# hides the warning for good
dont-show-again = Don’t show again
# the errors below with a reason from the browser or the storage show it, in English, folded away
# below this
error-detail = Details
error-no-storage = the browser does not let the page store competitions
error-not-saved = the changes could not be saved
error-not-exported = the file could not be made
# a link to the repository, shown with GitHub's icon
source-code = Source code

## The help

help = Help
# the menu of the help, the manual, the source code, the language and the colours, where the sidebar does not show them
page-menu = More
# the title of the page while the help is shown
help-running = Running a competition
help-running-steps = A competition is run in four steps; until the start, its overview lists the first three, each ticked once done:
help-running-entrants = Under “Entrants”, enter the entrants by name, or paste a list with a name on each line; a rating may follow a name after a “;”, e.g. “Alice;1500”.
help-running-phase = Under “How it is played”, choose how they play: a template, which sets up all phases at once, e.g. groups and a knockout, or a phase of your own. Then save it; it can be changed until the start.
help-running-start = Start. The matches are scheduled and the draw is shown, and the entrants are fixed from then on, though their names can still be corrected.
help-running-results = Report the results under “Matches”, which lists the matches to play next, those whose players have the most matches left first: by each match, in the field above the matches (on a phone under “Type in results”), e.g. “3 1” for a win of the left side of match 3, or in the bracket. The standings follow every result. A Swiss system pairs each round when you ask for it, with “Pair round” above the matches, so that absences still count for it. A phase's “Rounds” keep every match, round by round.
help-manual = This help is the short version, and works offline. The manual describes everything in detail: every format and setting, absences, late entrants and more; it needs an internet connection.
help-trouble = When something goes wrong
help-trouble-mistakes = A result entered wrongly is changed with the pencil by its match. Where that would change later matches, Tournamo asks first: Keep the matches changes this result alone; the arrow back beside the pencil reopens the match.
help-trouble-undo = Undo takes back what was done since the competition was opened, the start too. Starting again draws the same: what is drawn is fixed when the competition is created.
help-trouble-people = Someone missing rounds is marked absent under the phase's “Players”, or with “Mark absent” by their name under “Entrants”; someone leaving for good is withdrawn under “Entrants”; someone arriving after the start is added under “Entrants”, where a phase takes them.
help-formats = Formats and standings
help-formats-text = Every format, template, criterion and metric in short; the manual says how each behaves and what its settings do.
help-templates = Templates
help-seeding = Seeding
help-seeding-text = Entrants can be rated: switch on “Ratings” above the entrants. The start orders them by rating, best first, those of equal ratings or none by lot; groups are dealt and knockouts seeded in this order, so that the best meet as late as possible.
help-criteria = Criteria
help-metrics = Metrics
help-stored = Your data stays on your device
help-stored-here = Tournamo stores all competitions locally in your browser (in its IndexedDB). Nothing you enter leaves your device: no data is sent to a server, there is no tracking, and no account is required.
help-stored-hosting = The page itself is delivered by GitHub Pages, which, like any web server, receives your IP address when you load it.
help-stored-lost = Your competitions are therefore only available in this browser on this device. They are deleted when you clear your browser’s site data or close a private window.
help-stored-export = To create a backup or continue on another device, export the competition as a file and import it there, with “Import from a file” in the list of competitions; one named like a competition stored already gets a number added, e.g. “Cup (2)”. The file holds everything that was done, which the import plays through again, and the names; it is not meant to be read.
help-offline = Offline use and installation
help-offline-text = Once loaded, Tournamo also works without an internet connection. You can install it as an app from your browser’s menu; installed apps are usually allowed to keep their data permanently.
help-tabs = If a competition is open in several tabs, it can only be edited in one of them at a time. The other tabs show it read-only and update automatically.
help-open-source = Open source
help-media-owner = Media owner (disclosure under § 25 MedienG): { $owner }, Austria.
help-open-source-text = Tournamo is free, open-source software, licensed under MIT or Apache 2.0. The source code is available on GitHub, where you can also report bugs and suggest improvements.
help-version = This is version { $version }.
# the list of links below a section of the help to the pages of the manual on it, for screen readers
in-manual = In the manual
# the manual, online, which every screen and the help link to, and the pages of it they link to
manual = Manual
manual-running = Running a competition
manual-mistakes = Fixing mistakes
manual-absences = Absences
manual-withdrawals = Withdrawals
manual-late-entrants = Late entrants
manual-formats = Formats
manual-standings = The standings
manual-teams = Teams
manual-groups = Groups, draw and seeding
manual-data = Your data

## The competitions stored

competitions = Competitions
no-competitions = No competition is stored in this browser yet.
# how far a competition of the list is
progress-setup = Not started · { $entrants ->
        [one] one entrant
       *[other] { $entrants } entrants
    }
# $round: the first round with a match to play; $open: its matches to play
progress-to-pair = Round { $round } to pair
progress-playing = Round { $round } · { $open ->
        [one] one match to play
       *[other] { $open } matches to play
    }
progress-finished = Every match played
# $winners: what the message winners says
progress-won = Finished · { $winners }
export = Export
export-competition = Export { $name }
rename = Rename
rename-competition = Rename { $name }
rename-title = Rename { $name }
# said while a name is typed that another competition has; it is taken all the same
competition-name-taken = Another competition is named “{ $name }” already.
delete = Delete
delete-competition = Delete { $name }
delete-title = Delete { $name }?
delete-description = Everything stored of it in this browser is removed. Export it first to keep a copy.
error-competition-open-elsewhere = the competition is open in another tab; close it there first
error-not-deleted = the competition could not be deleted
new-competition = New competition
# what the page is for, above the new competition
intro = Tournamo runs a tournament in your browser: enter the entrants, choose a format, start, and report the results.
# a link to the help on running a competition
how-it-works = How it works
# a link to the help on the formats and the order of the standings
formats-explained = Formats and standings explained
create = Create
import = Import from a file
error-empty-competition-name = a competition needs a name
error-file-not-read = the file could not be read
error-competitions-unreadable = the competitions stored cannot be read

## The competition open

opening = Opening the competition…
all-competitions = All competitions
# the links to the places of a competition: its overview, its entrants, its phases, its ranking
competition-places = Competition
overview = Overview
# the way back from a phase to the list of the phases, where the screen is narrow
up-to-phases = All phases
entrants-count = { $count ->
    [one] { $count } entrant
   *[other] { $count } entrants
}
competition-setting-up = setting up
competition-running = started
# the list of the phases of a competition without any
no-phases = No phase yet: how the competition is played is chosen under “How it is played”.
# how far a phase is: $played is e.g. "12/24", matches with a result of all matches
matches-played = { $played } played
# the views of a started phase: its standings, its bracket or cross table, its rounds, its settings
views-of-phase = Views of the phase
settings = Settings
# what can be done with the competition as a whole
competition-actions = Competition actions
read-only = This competition is open in another tab, so it is only shown here. It follows what is done there, and can be changed here once that tab leaves it.
out-of-date = This competition could not be brought up to date with another tab, so it is only shown here. Reload the page to change it.

## The overview

# before the start, the steps of setting up a competition, each ticked once done
get-ready = Get ready
get-ready-hint = Each step can be changed until the start.
# said after the title of a step ticked
step-done = , done
checklist-no-entrants = None yet.
checklist-entrants = { $count ->
    [one] One entered.
   *[other] { $count } entered.
}
checklist-entrants-rated = { $count } entered, { $rated } with a rating.
checklist-not-chosen = Not chosen yet.
# $template: the label of the template the phases were added by; $phases: the phases, listed
checklist-template = { $template }: { $phases }
how-it-is-played = How it is played
add = Add
edit = Edit
choose = Choose
change = Change
add-entrants = Add entrants
choose-how-played = Choose how it is played
edit-entrants = Edit the entrants
change-how-played = Change how it is played
# while running: what the operator has to do for the competition to go on
needs-you-now = Needs you now
ready-to-play = { $count ->
    [one] One match is ready to play.
   *[other] { $count } matches are ready to play.
}
nothing-needs-you = Nothing needs you now.
# once finished: the first three places
podium = Podium
whole-ranking = Whole ranking
# how far a phase is: $round is the round played, or its stage, $played what matches-played says
phase-round-played = { $round } · { $played }
# a phase not started, waiting for the phases it takes its entrants from; $phases: their names
phase-after = after { $phases }
# the progress of the groups of a phase, a chip each
groups-progress = Groups

## Before the start

# the dialog listing the entrants after the start, to correct a name
entrants-unnamed = { $count ->
    [one] An entrant has
   *[other] { $count } entrants have
} no name; give them one under “Entrants”.
entrants-after-start = The competition has started: names can still be corrected, entrants marked absent from rounds or withdrawn, and someone arriving late added where a phase takes them.
entrants = Entrants
no-entrants = No entrants yet. Each one is added by its name, or several at once by pasting a list with a name on each line, followed by a rating after a semicolon or a tab where there is one.
name = Name
add-entrant = Add entrant
# the name typed looks like that of an entrant, e.g. differing in case only, so that it is refused
entrant-like = “{ $name }” is entered already.
# $count: how many lines of a list pasted were not added, each listed below with why
lines-not-added = { $count ->
        [one] This line was not added; the others were:
       *[other] These { $count } lines were not added; the others were:
    }
remove-entrant = Remove { $name }
rename-entrant = Rename { $name }
ratings = Ratings
ratings-locked = On while an entrant has a rating.
rating-of = Rating of { $name }
seed = seed { $seed }
ratings-note = Entrants are seeded by rating, higher first; those without one follow by lot.
seeding-explained = Seeding explained
# the field of the name an entrant is renamed to
entrant-new-name = New name of { $name }
# the heading of the settings of a started phase; not `phase`, which is the app's message of the
# fields of a phase
phase-heading = Phase
how-played = How is it played?
own-phases = Own phases, one by one (advanced)
# $template: the label of the template the phases were added by
based-on = Based on the template “{ $template }”.
# $phases: the phases added besides those of the template, listed
added-to-template = Added to the template: { $phases }.
# $phases: the phases of the template that were removed, listed
removed-from-template = Removed from the template: { $phases }.
# a phase of a template without a name, by its position among them
template-phase-number = phase { $number }
# the heading once every match is played
finished = Finished
# the medals of the first three ranks in the standings, before the rank
medal-gold = Gold medal,
medal-silver = Silver medal,
medal-bronze = Bronze medal,
add-phase = Add phase
add-phase-description = The phase takes its entrants from the registration or from places of the phases before it.
# the heading of the phases of a competition, however many it has, also where they are set up
phases = Phases
remove-phase = Remove phase
# the buttons of the phases before the start: opening the form of all of them, and saving it
edit-phases = Edit
save-phases = Save
# $phase: what a phase is called, its name or else its number and format
edit-phase-named = Edit phase: { $phase }
remove-phase-named = Remove phase: { $phase }
# where a phase takes its entrants from
only-some-places = Only some places
registration = the registration
# how long the phase takes with the entrants entered, before the start; $rounds and $matches: what
# the messages below say
phase-scale = With { $entrants } entrants, the phase takes { $rounds } and { $matches }.
phase-scale-teams = With { $entrants } entrants in { $teams } teams, the phase takes { $rounds } and { $matches }.
scale-rounds = { $count ->
        [one] one round
       *[other] { $count } rounds
    }
# a number depending on the results, e.g. whether a grand final is played again
scale-rounds-range = { $least } to { $most } rounds
scale-matches = { $count ->
        [one] one match
       *[other] { $count } matches
    }
scale-matches-range = { $least } to { $most } matches
# of a phase that may end early, before a round no pairing is left for
scale-rounds-up-to = up to { $count } rounds
scale-matches-up-to = up to { $count } matches
start = Start
# why the start waits while the phases set up are not saved; a click on it leads to their button
start-unsaved = Save the phases first.

## Configuring the phase

# the name of a phase, optional; without one, a phase is called by its number and format
phase-name = Name
entrants-from = Entrants from
# a row taking a range of places; $number counts the rows from 1
source-of = Source { $number }
from-place = from place
to-place = to place
# what the last place of a range shows while it is empty
to-last-place = last
remove-source = Remove source { $number }
add-source = Add source

# what a choice of a plugin shows while none is chosen
choose-plugin = Choose…
# the choice of no plugin, and what the phase shows for a field without one
no-plugin = (none)
# next to a plugin the plugins chosen elsewhere recommend
recommended = (recommended)
# next to a plugin of which a later version has come out, which a phase added before keeps
earlier-version = (earlier version)
# $plugins: the plugins of a phase of which a later version has come out
outdated-plugins = This phase is played with an earlier version of { $plugins }. Updated, it is played with the latest version, if its results fit that.
update-plugins = Update to the latest version
# the choice of how many settings of a phase the forms show, remembered in the browser
# the sections of the form of a phase
section-who-plays = Who plays
section-how-played = How matches are played
section-standings = Standings
levels = Settings shown
level-basic = Basic
# the basic view of the phases before the start: settings of the whole competition, then each phase
match-format = Match format
mixed-match-formats = mixed match formats, see the advanced settings
dyp = Draw your partner (DYP): the entrants play in pairs drawn by lot
other-teams = other teams, see the advanced settings
# how many places of a phase, or of the registration, a phase takes: "The best [4] of Group phase"
basic-best = The best
basic-places = Places { $from }–
basic-of-phase = of { $phase }
basic-of-registration = of the registration
# what the mark of such a row is about, "Changed: the best of Group phase"; $of: basic-of-phase or
# basic-of-registration
basic-source-best = the best { $of }
basic-source-places = places { $from }– { $of }
level-advanced = Advanced
level-expert = Expert
# $count: how many settings the level hides that differ from the phase of the template the phase was
# added as, or else from what it would have by itself; $baseline: template or defaults; $level: the
# level showing them all, advanced or expert
hidden-settings = { $count ->
    [one] One setting differs from { $baseline ->
        [template] the template
       *[defaults] the defaults
    }, see the { $level ->
        [expert] expert
       *[advanced] advanced
    } settings.
   *[other] { $count } settings differ from { $baseline ->
        [template] the template
       *[defaults] the defaults
    }, see the { $level ->
        [expert] expert
       *[advanced] advanced
    } settings.
}
# a link to them, which does not name the settings
# $level: the level showing every setting with an error, advanced or expert
hidden-issues = { $level ->
    [expert] There are errors in the expert settings.
   *[advanced] There are errors in the advanced settings.
}
# under the format and the match format of a phase
followed-hint = Settings you have not changed follow it.
# $level: advanced or expert
show-level = { $level ->
    [expert] Show the expert settings
   *[advanced] Show the advanced settings
}
# next to the choice of a plugin added to a list
add-plugin = Add
# the button showing what is said about $subject, a plugin or a field
# a mark next to a field or a plugin of a list that differs from what is expected of it
# $baseline: template or defaults
mark-differs = { $baseline ->
    [template] differs from the template
   *[defaults] differs from the default
}
# $value: what the template has, or the default, e.g. "3" or "groups kept apart"
mark-differs-from = { $baseline ->
    [template] differs from the template: { $value }
   *[defaults] differs from the default: { $value }
}
mark-added = { $baseline ->
    [template] added, not in the template
   *[defaults] added, not suggested
}
# $place: where the template has it, or where it is suggested, from 1
mark-moved = { $baseline ->
    [template] moved; the template has it in place { $place }
   *[defaults] moved; suggested in place { $place }
}
mark-removed = { $baseline ->
    [template] removed from the template: { $plugins }
   *[defaults] removed from the suggestions: { $plugins }
}
# the name of the button of a mark
mark-label = Changed: { $subject }
about = About { $subject }
# $plugin: a plugin in a list
move-up = Move { $plugin } up
move-down = Move { $plugin } down
remove-plugin = Remove { $plugin }
# $plugin: a plugin added to a list since another one needs it
implied-plugin = { $plugin }, since another one needs it
# $needed_by: the plugins needing it, as a list
implied-plugin-needed-by = { $plugin }, needed by { $needed_by }
# the tables of standings a metric is shown in, heading a column of checkboxes
metrics-name = Metric
shown-in-divisions = Group tables
shown-in-comparison = Comparison
# $metric: a metric, the name of its checkbox where there is a column per table
show-in-divisions = Show { $metric } in the group tables
show-in-comparison = Show { $metric } in the comparison
# $needed_by: the plugins needing a metric, as a list
metric-needed-by = needed by { $needed_by }
# $across: the criteria comparing the rows of the groups that need a metric, as a list
metric-needed-across = needed by the comparison across the groups: { $across }
# $needed_by, $across: as for `metric-needed-by` and `metric-needed-across`
metric-needed-by-and-across = needed by { $needed_by }; by the comparison across the groups: { $across }
# the choice of a metric to add to a phase
add-metric = Add metric
# the choice of the calculator of a metric several can calculate
metric-provided-by = Calculated by
# a metric added that is shown nowhere and needed by nothing
metric-unused = not shown and not used
# why a metric is shown by rule, said of its checkbox
shown-ranked-in-divisions = shown since the standings are ranked by it
shown-ranked-in-comparison = shown since the rows compared are ranked by it
# $metric: a metric shown, calculated from the metric of the checkbox
shown-calculated-from = shown since it goes into { $metric }
# the summary of a phase: the metrics shown or hidden against the rule
columns-also-shows = Also shows
columns-hides = Hides
columns-compared-also-shows = Comparison also shows
columns-compared-hides = Comparison hides
yes = yes
no = no
edit-phase = Edit phase
edit-phase-title = Edit the phase
edit-phase-description = The results reported so far stay. A change that does not fit them is refused.
save-changes = Save changes
cancel = Cancel

# asked before what was changed in a form is lost: by Escape or a click beside a dialog with the form of a phase, or by another choice of how the competition is played
discard-changes-title = Discard the changes?
discard-changes-description = What was changed in the form is lost.
discard-changes = Discard changes
keep-editing = Keep editing
# the form of all phases asking before it is left with changes, whose buttons are save-phases, discard-changes and keep-editing
unsaved-changes-title = Save the changes?
unsaved-changes-description = The phases were changed. What is not saved is lost.
# in place of the description while the phases cannot be saved, and save-phases is not offered
unsaved-changes-conflict = The phases cannot be saved yet, since some of their settings do not fit. Keep editing to change them, or discard the changes.

## After the start

# the state of a phase, next to its link, for screen readers
phase-not-started = not started:
phase-running = running:
phase-done = finished:
start-phase = Start { $phase }
phase-finished = { $phase } is finished
# a cut between the places taken and those not taken goes through a tie
tie-at-cut-title = Start with a tie decided by lot?
tie-at-cut-description = To decide it otherwise, cancel and add a criterion to the ranking of the phase first.
start-anyway = Start anyway
# asked before the start, and said in the settings of a running phase: a Swiss of many rounds and few entrants
may-end-early = So many rounds for so few entrants: there may be no pairing left before the last round, and the phase then ends early.
may-end-early-title = Start with so few entrants?
# before "may-end-early", where the competition has several phases
may-end-early-phases = { $phases }:
may-end-early-later = The number of rounds can still be changed while the phase runs.
change-rounds-or-format = Change rounds or format
# the ranking of the competition: every entrant's place
ranking = Ranking
ranking-provisional = As things stand: not every phase is finished.
# a phase entrants of the ranking wait for, and why it cannot start yet, e.g. "Final: the phase
# can start once its entrants are known: Group phase still has 2 matches in group A to play"
ranking-phase-waits = { $phase }: { $why }
place = Place
phase-reached = Phase reached
# the line below the rows of the standings going on to another phase: by their place, or the
# place going on as things stand by the comparison of the groups; and in that comparison
cut-by-place = { $count ->
    [one] Place { $from } goes
   *[other] Places { $from }–{ $through } go
} on to { $phase }
cut-compared = Place { $place } goes on to { $phase } as things stand, compared across the groups
cut-comparison = Go on to { $phase } as things stand
# what `cut-compared` and `cut-comparison` say once the phase is finished
cut-compared-final = Place { $place } goes on to { $phase }, compared across the groups
cut-comparison-final = Go on to { $phase }
# $names: the teams right below the line that share the rank of the last above it
cut-below-by-lot = { $names }: tied, below the line by lot

matches = Matches
# how many matches can be played now, beside the link to them
ready-count = { $count } ready
# the choice of the phase or group whose matches are shown, and the choice of all of them
matches-of = Phase
all-phases = All phases
# the matches started
playing-heading = Playing ({ $count })
# where a match is played that was started at no court or table
playing-now = playing
# $time: when the match was started, e.g. 14:05
playing-since = since { $time }
# the courts, tables or boards the matches are played at, a button and the dialog it opens
courts = Courts and tables
courts-description = Where the matches are played, and in which order.
# the choice in that dialog how the matches of the competition are played, and what each means
how-matches-are-played = How matches are played
one-after-another = One match after another
one-after-another-hint = The most urgent match first. List courts or tables, and a match can be sent to one that is free.
round-at-once = A round at once, by board
round-at-once-hint = As in chess: every match of a round has a board, from Board 1 for the first. Courts or tables listed name the boards in their order.
# the board a match of a round played at once is played at, where no court or table is listed for it
board = Board { $number }
court-name = Name
court-count = How many
court-hint = e.g. “Court” and 6 for Court 1 to Court 6. Leave the number empty for one with just its name, e.g. “Centre Court”.
add-courts = Add
remove-court = Remove { $place }
# sending a match to a court or table; $place: its name, e.g. Court 3
send-match = Send match { $number } to { $place }
send-match-title = Send match { $number } to
send-match-elsewhere = Send match { $number } to another court or table
move-match = Move match { $number } from { $place }
# the button opening the dialog of the one above; it must begin as that does
move-short = Move…
# starting a match where no courts or tables are listed, and a button of that; it must begin alike
start-match = Start match { $number }
start-match-short = Start
# taking back that a match was started, in the dialog of the courts, and as a button in the row of
# the match, each of whose texts must begin alike
take-back-start = Take back the start
take-back-start-of = Take back the start of match { $number }
take-back-start-short = Take back
no-court-free = No other court or table is free.
announce-added-court = { $place } is added.
announce-added-courts = { $first } to { $last } are added.
announce-removed-court = { $place } is removed.
announce-round-at-once = A round is played at once, by board.
announce-one-after-another = One match is played after another.
announce-sent-match = Match { $number }: { $place }.
announce-started-match = Match { $number } is started.
announce-took-back-start = The start of match { $number } is taken back.
# the matches to play next, in the order of play; $ready: how many of them can be played now, the
# others waiting for a match of one of their players
upcoming-heading = { $count ->
        [0] Upcoming (0)
       *[other] Upcoming ({ $count }) · { $ready } ready
    }
nothing-upcoming = Every match left is being played.
nothing-to-play = No match is left to play.
show-more = Show more
# why a match cannot be played yet; $players: those of its players who play now, separated by
# commas, each as player-in-match says, $count of them
players-playing = playing now: { $players }
player-in-match = { $player } (match { $number })
# $numbers: the numbers of the matches a player of it plays first, separated by commas
waits-for = { $count ->
        [one] after match { $numbers }
       *[other] after matches { $numbers }
    }
# a side of a match of a bracket to come, not known yet, by the number of the match it comes from
to-come-winner = Winner of match { $number }
to-come-loser = Loser of match { $number }
# why a match comes before others: a side, or each, has this many matches left to play, this one
# included; $most: yes where they may be fewer, as in a knockout, else no
matches-left-for = { $most ->
        [yes] up to { $count } matches left for { $team }
       *[no] { $count } matches left for { $team }
    }
matches-left-each = { $most ->
        [yes] up to { $count } matches left each
       *[no] { $count } matches left each
    }
# the matches of a phase, round by round
rounds = Rounds
# the view of a phase: who plays in it, its absences and late entrants
players = Players
who-plays = Who plays
rating = Rating
group = Group
# what a team is in the round to come, unless absent or withdrawn
plays = plays
has-bye = bye
waits = waits
no-more-matches = no more matches
players-under-entrants = Names and ratings are changed under
joined-late = Joined late
nobody-joined-late = Nobody has joined late.
late-entrants-under-entrants = Someone arriving late is added under
# the rounds a late entrant missed; $rounds: what `absence-round…` say; $kind: what `absence-kind-…` say
missed-rounds = missed { $rounds } as { $kind }
round = Round { $round }
# $last: the number of the last round, where it is known how many are played
round-of = Round { $round } of { $last }
# $round: the name of the round, as `round` says it or the stage it is of
round-with-open = { $round } ({ $open } open)
previous-round = Previous round
next-round = Next round
pair-round = Pair round { $round }
# $division: its heading, e.g. "Group A"
pair-round-in = Pair round { $round } in { $division }
# $teams: the teams absent from the round, separated by commas
pair-round-without = Paired without the absent: { $teams }.
# $teams: the teams withdrawn by the round, separated by commas
pair-round-without-withdrawn = Paired without the withdrawn: { $teams }.
unpair-round = Unpair round { $round }
# $division: its heading, e.g. "Group A"
unpair-round-in = Unpair round { $round } in { $division }
# the menu of the round shown, beside its stepper
round-menu = Round
round-menu-label = Round: more actions
round-menu-label-in = Round { $round } of { $division }: more actions
# the state of a round in the card of a group
round-finished = finished
round-playing = playing
change-matches = Change matches
# $division: the heading of a division, e.g. “Group A”
change-matches-in = Change matches of { $division }
change-matches-title = Change the matches of round { $round }
change-matches-description = Swap two teams at a time: each takes the other's place, in a match, on a side or with a bye. Matches with a result stay as they are.
swap-team = Team
swap-with = Swap with
swap = Swap
swap-same = choose two different teams
swap-not-taken = these two teams cannot take each other's places
# $a, $b: the names of the teams swapped
swapped = { $a } and { $b } swapped.
# a warning under the matches as swapped; $a, $b: the names of two teams; $rounds: the numbers of
# the $count other rounds, before or after this one, with a match of theirs, e.g. “1, 4”
rematch = { $a } and { $b } also meet in { $count ->
    [one] round
   *[other] rounds
 } { $rounds }.
# $match: the sides of a catch-up, e.g. “Alice – Bob”
catch-up-of = Catch-up: { $match }
announce-changed-round = The matches of round { $round } are changed.
announce-changed-round-in = The matches of round { $round } of { $division } are changed.
# said by screen readers before the number of a match, and between its sides
match = Match
versus = against
# what a screen reader says after the name of a side for the points it had before the round, which
# the screen shows as “(2.5)”
points-before = { $points ->
    [one] { $points } point before the round
   *[other] { $points } points before the round
}
# what a screen reader says for the button reporting that a side won
wins = { $team } wins
# what that button shows, below the side's name; it must be a part of `wins`
wins-short = Wins
draw = Draw
# the button reporting a draw, for screen readers
draw-of = { $a } – { $b }: draw
won = { $team } won
# both sides lost a match without playing it
double-forfeit = Both forfeited
# a match won since the other side did not turn up
won-by-forfeit = { $team } won by forfeit
# a result and the scores it was reported with, the winner's first; $result: what `won` or `draw` say
result-with-scores = { $result }, { $scores }
reopen-match = Reopen match { $number }
# the result of a match whose match format enters more than who won, e.g. a score, in a dialog
open-result = Enter result
open-result-of = Enter result of match { $number }
# the button opening the dialog of a match decided by its winner alone, e.g. for a forfeit
other-result-of = Other result of match { $number }
# the choice of the dialog whether a side did not turn up, so that the match was not played
forfeit = Forfeit
forfeit-none = None, played
forfeit-by = { $team } did not turn up
forfeit-both = Neither turned up
# the button opening the dialog to correct the result of a finished match
edit-result-of = Edit result of match { $number }
# the button of that dialog replacing the result
save-result = Save
# the buttons going on with an edit that would draw later rounds or phases anew, asked about above them
keep-matches = Keep the matches
keep-matches-hint = Keeping the matches changes this result alone: everything after it stays as it is, and the standings count the result entered.
pair-again = Pair again
start-again = Start again
# the button opening the dialog of a result entered in the row of its match, for more than the row enters
result-details = Details
# what screen readers say of it
result-details-of = Details of the result of match { $number }
# the button reporting the result entered in the row of a match, for screen readers
report-match = Report match { $number }
# a value entered in the row of a match, for screen readers; $value: what it is, e.g. Score
quick-value-of = { $value } of { $team }, match { $number }
# the same of a part of the match; $part: e.g. Game 2
quick-value-of-in = { $value } of { $team } in { $part }, match { $number }
result-title = Result of match { $number }
# the dialog showing the result of a finished match as it was reported
result-details-description = { $a } against { $b }, as reported.
# the header of the column saying who won each part, e.g. each game, where it has no values
result-column = Result
# a warning of a part, e.g. of game 2; $warning: a sentence
part-warning = { $part }: { $warning }
# a value of the match itself; $value: e.g. Score; $score: e.g. 21–17, $a's first
reported-value = { $value }: { $a } { $score } { $b }
close = Close
result-description = { $a } against { $b }. Each value is taken as entered; what looks like a typo is pointed out.
part-numbered = { $name } { $number }
value-of = { $value } of { $team }
value-of-in = { $value } of { $team } in { $part }
result-of = Result: { $part }
result-as-entered = As entered: { $result }
result-open = Not decided yet
result-is = { $part }: { $result }
# a result, or that there is none yet, with the parts each side won in the order of the sides, e.g. 2–1 in games; $result: what `wins`, `draw` or `result-open` say
result-with-parts-won = { $result } ({ $won })
# a button, rarely used: choosing results other than those the values suggest
result-override = Override result
# a button, while overriding: dropping the results chosen
result-follow-values = Use result as entered
bye = Bye: { $team }
bye-in-stage = Bye: { $team } ({ $stage })
# a team absent from a round, without a bye asked for
bye-absent = Absent: { $team }
# a team withdrawn by a round
bye-withdrawn = Withdrawn: { $team }
# a team with a bye it asked for; $kind: what `absence-kind-…` say
bye-asked-for = { $team }: { $kind }
# at a match lost by forfeit since a side is absent from its round
decided-by-absence = Absent
# the same where the side withdrew
decided-by-withdrawal = Withdrawn
standings = Standings
rank = Rank
# the header of how many matches an entrant has a result of
played = Played
# a table with a row and a column per team, each cell the matches of the row's team against the
# column's
cross-table = Cross table
# the column of the points of a row, those of its results and of its byes, as the standings show
# them
cross-table-total = Points
# the column of the points of the byes of a row, where a bye scored points
cross-table-byes = Byes
# said to screen readers for the cells that show nothing: of a team against itself, of two that
# do not meet, of a match without a result
cross-table-self = same
cross-table-no-match = no match
cross-table-open = to be played
# how a match ended for the team of the row, said by screen readers for what it shows: 1, ½ and 0,
# or the points of the result
outcome-win = won
outcome-draw = drawn
outcome-loss = lost
# how a match decided by a forfeit ended, for screen readers, shown as + and −
outcome-win-forfeit = won by forfeit
outcome-loss-forfeit = lost by forfeit
# how a match ended for the team of the row, followed by the score shown for it, said by screen
# readers; $outcome: what `outcome-win`, `outcome-draw` or `outcome-loss` say; $score: e.g. 2–1, the
# row's first
outcome-with-score = { $outcome }, { $score }
# how a match ended for the team of the row, followed by its points for it; $points: e.g. 3
outcome-with-points = { $outcome }, { $points ->
        [one] { $points } point
       *[other] { $points } points
    }
# the bracket of a knockout, every match in it from the start
bracket = Bracket
bracket-winners = Winners bracket
bracket-losers = Losers bracket
bracket-grand-final = Grand final
# above a sheet of a printed bracket: its first and its last round
bracket-sheet-rounds = { $first } to { $last }
# after the rounds, where several sheets show the same: which of them it is
bracket-sheet-number = { $number } of { $count }
# above the bracket, while a match in it has no result: the names of its sides are buttons
bracket-report-hint = Choosing the name of the side that won reports the result.
bracket-enter-hint = Choosing a match opens its result to enter.
# a side of a match in the bracket that nobody takes
bracket-bye = Bye
# a side of a match in the bracket not decided yet, by the number of the match it comes from
winner-of-match = Winner of { $number }
loser-of-match = Loser of { $number }
# a match of the bracket only played if the one before ends a certain way, e.g. a grand final reset
if-needed = if needed
# a pairing only played if needed, once it is not
bracket-not-needed = not needed
# reporting a result by typing it
# what opens the field reporting results typed in
type-results = Type in results
enter-result = Enter a result
type-a-result = Type a result, e.g. 3 1
# the key that focuses the entry of results, shown in it
result-entry-shortcut = Press / to type a result
# what the toggletip holding the hint below is about, once a result typed in was reported
typing-results = typing in results
# $draws: yes if a match may end in a draw, else no
enter-result-hint = Type the number of the match, then 1 if the side on the left won{ $draws ->
        [yes] , X for a draw,
       *[no] {""}
    } or 2 if the side on the right won, e.g. “3 1”. Or type part of the winner’s name, with the number of the match if it fits several{ $draws ->
        [yes] {" "}and X for a draw, e.g. “ali”, “ali 5” or “ali X”.
       *[no] , e.g. “ali” or “ali 5”.
    } Where every round is scheduled at once, as in a round robin, a name fits several matches; those ready are listed first.
# what the entry reports if submitted now; $result: what the message won or draw says
enter-scores-hint = Scores follow the number, the left side’s first, or the name, the winner’s first, e.g. “3 21-17 19-21” or “ali 21-17”.
result-entry-preview = Reports match { $number }: { $result }.
# the heading of the matches while the entry of results has text; $text: the text
entry-found = Matches fitting “{ $text }”
entry-nothing-found = No match fits “{ $text }”.
report = Report

## What was done, as the page announces it

# $result: as `won` or `draw` say it
announce-reported = Match { $number }: { $result }.
announce-new-matches = { $count ->
        [one] One more match is scheduled.
       *[other] { $count } more matches are scheduled.
    }
# where a team of a match of a bracket goes after its result; $stage: as the bracket names it
announce-reaches = { $team } moves on: { $stage }.
announce-plays-next = { $team } plays next: { $stage }.
# of a bracket whose stages have no names
announce-moves-on = { $team } moves on.
announce-drops = { $team } drops into the loser bracket.
announce-out = { $team } is out.
# a place a match of a bracket decided, from 2; $whole: the phase or the group it is a place of, where
# there are several
announce-finishes = { $place ->
    [2] { $team } is second.
    [3] { $team } is third.
    [4] { $team } is fourth.
   *[other] { $team } takes place { $place }.
}
announce-finishes-in = { $place ->
    [2] { $team } is second in { $whole }.
    [3] { $team } is third in { $whole }.
    [4] { $team } is fourth in { $whole }.
   *[other] { $team } takes place { $place } in { $whole }.
}
# what a result finished
announce-round-finished = Round { $round } is finished.
announce-round-finished-in = Round { $round } in { $division } is finished.
announce-round-finished-to-pair = Round { $round } is finished: pair round { $next }.
announce-round-finished-to-pair-in = Round { $round } in { $division } is finished: pair round { $next }.
announce-division-finished = { $division } is finished.
# $winners: the teams placed first, as `list-separator` joins them
announce-phase-won = { $count ->
        [one] { $winners } wins { $phase }.
       *[other] { $winners } share first place in { $phase }.
    }
announce-all-finished = Every match has a result.
# $winners: as `winners` says it, capitalized
announce-winners = { $winners }.
announce-reopened = Match { $number } is open again.
# $result: as `won` or `draw` say it, with the scores
announce-edited = Match { $number } corrected: { $result }.
announce-unscheduled = { $count ->
        [one] The match scheduled because of its result is gone.
       *[other] The { $count } matches scheduled because of its result are gone.
    }
# $action: one of the action-… messages
announce-undone = Undone: { $action }.
announce-redone = Redone: { $action }.
announce-added-entrant = Added { $name }.
# entrants added at once, from a list pasted with a name on each line
announce-added-entrants = Added { $count } entrants.
announce-removed-entrant = Removed { $name }.
announce-renamed-entrant = Renamed { $name } to { $new_name }.
announce-added-phase = The phase is added.
# the phases set up together before the start, $count as many as there are now
announce-saved-phases = { $count ->
        [0] The phases are removed.
        [one] The phase is saved.
       *[other] The { $count } phases are saved.
    }
announce-edited-phase = The phase is changed.
announce-removed-phase = The phase is removed.
announce-unstarted = The start is undone: the competition is back at its setup.
announce-unstarted-phase = The start of { $phase } is undone.
announce-phase-finished = Every match of the phase has a result.
announce-round-to-pair = Round { $round } can be paired now.
# $count: the matches of the round paired, at least one
announce-paired = Round { $round } is paired: { $count ->
        [one] one match
       *[other] { $count } matches
    } to play.
announce-paired-in = Round { $round } in { $division } is paired: { $count ->
        [one] one match
       *[other] { $count } matches
    } to play.
no-pairing = No pairing fits round { $round }, so no more rounds are played.
announce-unpaired = Round { $round } is unpaired, to pair again.
announce-unpaired-in = Round { $round } in { $division } is unpaired, to pair again.
# $count: the matches without a result, none where the first round is to be paired
announce-started-phase = { $count ->
        [0] Started { $phase }.
        [one] Started { $phase }: one match to play.
       *[other] Started { $phase }: { $count } matches to play.
    }
# after either of the two, where the first round is to be paired
announce-pair-first-round = Pair round 1 to get the first matches.
# $count: the matches with a result, at least one
announce-results-stay = { $count ->
        [one] The result reported stays.
       *[other] The { $count } results reported stay.
    }
# $count: the matches without a result, none where the first round is to be paired
announce-started = { $count ->
        [0] Started.
        [one] Started: one match to play.
       *[other] Started: { $count } matches to play.
    }
action-add-entrant = adding { $name }
# $count: at least two
action-add-entrants = adding { $count } entrants
action-remove-entrant = removing { $name }
action-add-phase = adding { $phase }
# $count: at least two
action-add-phases = adding { $count } phases
action-edit-phase = editing { $phase }
action-change-phases = changing the phases
action-remove-phase = removing { $phase }
action-start-phase = the start of { $phase }
action-start = the start
action-unstart = undoing the start
action-unstart-phase = undoing the start of { $phase }
# a phase removed since
action-unstart-removed-phase = undoing the start of a phase
# $result: as `won` or `draw` say it
action-report = the result of match { $number } ({ $result })
# $number: 0 for a match no longer there
action-reopen = { $number ->
        [0] reopening a match
       *[other] reopening match { $number }
    }
# $result: as `won` or `draw` say it, with the scores; $number: 0 for a match no longer there
action-edit-result = { $number ->
        [0] correcting a match
       *[other] correcting match { $number } ({ $result })
    }


## Absences

# the button opening the dialog of the absences of the phase, and its title
absences = Absences
absences-description = An entrant missing rounds loses their matches of those rounds without a result by forfeit; a round paired without them gives them the bye asked for.
no-absences = Nobody is marked absent.
absent-entrant = Entrant
absent-from = First round
absent-until = Last round
absent-until-hint = empty: to the end
# the field choosing what an absent entrant gets for a round paired without them
absent-as = As
absence-kind-full-point-bye = full-point bye
absence-kind-half-point-bye = half-point bye
absence-kind-zero-point-bye = zero-point bye
absence-kind-absent = absent
mark-absent = Mark absent
mark-entrant-absent = Mark absent: { $name }
# the field choosing the phase an entrant is marked absent in, where they play in several
absent-phase = Phase
# where an entrant is absent, by their name under the entrants; $rounds: what `absence-round…` say; $kind: what `absence-kind-…` say
absent-in = absent in { $phase }: { $rounds }, { $kind }
absence-round-not-taken = a round is a number from 1
absence-round = round { $from }
absence-rounds = rounds { $from }–{ $until }
absence-rounds-on = from round { $from } on
# $rounds: what `absence-round…` say; $kind: what `absence-kind-…` say
absence-of = { $name }: { $rounds }, { $kind }
absence-last-round-of = Last round of the absence of { $name }
change-absence = Change last round
change-absence-of = Change last round of the absence of { $name }
take-back-absence = Take back
take-back-absence-of = Take back the absence of { $name }
# $absence: what `absence-of` says
announce-marked-absent = Marked absent: { $absence }.
announce-took-back-absence = The absence of { $name } is taken back.
announce-changed-absence = Changed absence: { $absence }.
# $rounds: what `absence-round…` say
action-mark-absent = marking { $name } absent ({ $rounds })
action-take-back-absence = taking back the absence of { $name }
action-change-absence = changing the absence of { $name } ({ $rounds })
# an entrant who left the competition, next to their name
withdrawn = withdrawn
withdraw = Withdraw
withdraw-entrant = Withdraw { $name }
reinstate = Take back
reinstate-entrant = Take back the withdrawal of { $name }
announce-withdrew = { $name } is withdrawn.
announce-reinstated = The withdrawal of { $name } is taken back.
action-withdraw = withdrawing { $name }
action-reinstate = taking back the withdrawal of { $name }

## Late entrants

# the button opening the dialog adding an entrant arriving after the start, and its title
late-entrant = Late entrant
late-entrant-description = Someone arriving after the start joins the group the draw gives them. Where rounds are drawn one at a time, they play from the next round drawn, and the rounds drawn before count for them as chosen below; in a round robin they play everyone, fitted into the rounds; in random rounds they play every round they can, missing only rounds under way.
late-entrant-name = Name
late-entrant-rating = Rating
late-entrant-rating-hint = optional: places them among the others, for their group and their place in the draw
# the field choosing what a late entrant gets for each round drawn before they joined
late-entrant-missed = Rounds missed as
add-late-entrant = Add
add-a-late-entrant = Add a late entrant
# the field choosing the phase a late entrant joins, where several take them
late-entrant-phase = Joins
# next to the number of a match an entrant joining late plays besides the match of its round
catch-up = catch-up
announce-joined-late = { $name } joins late.
# $division: the heading of the group they joined, e.g. Group B
announce-joined-late-in = { $name } joins late, in { $division }.
action-add-late-entrant = adding { $name } late
action-pair-round = pairing round { $round }
action-unpair-round = unpairing round { $round }
action-change-round = changing the matches of round { $round }
action-set-places = changing the courts and tables
# $number: the number of the match, 0 if it is not there any more; $place: e.g. Court 3
action-send-match = { $number ->
        [0] sending a match to { $place }
       *[other] sending match { $number } to { $place }
    }
action-start-match = { $number ->
        [0] starting a match
       *[other] starting match { $number }
    }
action-take-back-start = { $number ->
        [0] taking back the start of a match
       *[other] taking back the start of match { $number }
    }
## Names

# an entrant without a name, e.g. of a competition entered elsewhere
no-name = (no name)
# between the names of the members of a team
team-separator = {" & "}
# between the teams of a list, e.g. those tied for first
list-separator = {", "}
# $count: how many teams are ranked first; $winners: their names
winners = { $count ->
        [one] winner: { $winners }
       *[other] tied for first: { $winners }
    }

## Divisions of a phase

division-group = Group { $letter }
division-of-format = { $format } { $letter }
division = Group
all-divisions = All
divisions-shown = Groups shown
compared-heading = Place { $rank } compared across the groups
compared-hint = The same place of every group is ranked by the comparison across the groups, in the end by lot.
# buttons shown only while they have the keyboard's focus: past the bars at the top of the page,
# and past the list of entrants
skip-to-content = Skip to content
skip-to-new-entrant = Skip to the new entrant
# in the ranking, the phase entrants wait for; $phase: its name
phase-not-started-yet = { $phase } (not started)
# the column of copied standings naming the phase each team goes on to
goes-on-to = Goes on to
# a button below a table, copying it as text to paste into a spreadsheet or a message
copy = Copy
# $table: what the table is called, e.g. "Standings"
copy-table = Copy { $table } as text
announce-copied = Copied as text, to paste into a spreadsheet or a message.
announce-created = Created the competition “{ $name }”.
announce-imported = Imported as a new competition, “{ $name }”.
