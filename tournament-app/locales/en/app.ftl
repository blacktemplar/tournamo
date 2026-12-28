# What tournament-app says in English: why an action was refused. The Display of each error says
# its message, without the marks around its variables.

error-empty-name = an entrant name must not be empty
error-duplicate-name = there already is an entrant named “{ $name }”
# $max: the most characters a name has
error-name-too-long = a name has at most { $max } characters
# $number: the number of a line pasted, $line: the line, $why: why it was not added
error-line-refused = line { $number }, “{ $line }”: { $why }
error-entrant-added-after-start = the competition has started, so no entrant can be added anymore
error-unknown-entrant = there is no such entrant
error-entrant-removed-after-start = the competition has started, so no entrant can be removed anymore
error-no-rating = “{ $rating }” is no rating: a rating is a number, such as 1500
error-rating-after-start = the competition has started, so the ratings can no longer change
error-unknown-format = there is no format “{ $format }”
# $reason: in English, from the format's code
error-format-misconfigured = { $reason }
error-unknown-template = there is no template “{ $template }”
error-template-does-not-expand = the template does not work: { $reason }
error-invalid-phase-named = { $phase } cannot be played this way; its settings show what to change
error-phases-saved-after-start = the competition has started; its phases are changed one by one now
error-setting-does-not-fit = { $phase } cannot be played so; change it in the advanced settings
error-has-phases = the competition has phases already; a template sets up a competition without any
error-invalid-phase = the phase cannot be played this way; the form shows what to change
error-no-sources = choose where the phase takes its entrants from
error-source-empty = a range of places ends before it starts
error-sources-overlap = two ranges of places of the phase overlap
# $phase: the phase that takes some of the same places already
error-source-taken = { $phase } takes some of these places already
error-registration-closed = the competition has started, so a phase cannot take entrants from the registration alone anymore
error-mixed-team-sizes = the places taken are of teams of different sizes, e.g. single entrants and pairs, which a phase takes only with “everyone on their own”
error-place-not-taken = enter a place: a whole number from 1
error-no-such-phase = there is no such phase
error-phase-started-already = the phase has started already
error-phase-starts-with-competition = the phase takes its entrants from the registration and starts with the competition
# $phases: each phase not finished with what it has left to play, see waiting-phase
error-phase-waiting = the phase can start once its entrants are known: { $phases }
# $open: what the phase has left to play: the groups with matches left, else those matches, e.g.
# "Group phase still has 3 matches in group A and one match in group C to play"
waiting-phase = { $phase } still has { $open } to play
waiting-not-started = { $phase } has not started yet
# $division: the letter of a group
waiting-in-group = { $count ->
        [one] one match
       *[other] { $count } matches
    } in group { $division }
# a division of a phase whose divisions are levels, by the format of the phase and its letter
waiting-in-level = { $count ->
        [one] one match
       *[other] { $count } matches
    } in { $format } { $division }
# $round: the round of a group to be paired, once every match of the group is finished
waiting-round-in-group = round { $round } in group { $division }
waiting-round-in-level = round { $round } in { $format } { $division }
# the round of a phase of one division to be paired, once every match is finished
waiting-round = round { $round }
# matches of one division, too many to name one by one
waiting-matches = { $count } matches
waiting-match = match { $number }
# $stage: the stage the format names the match by, e.g. "Third place"
waiting-match-of-stage = match { $number } ({ $stage })
error-nothing-to-pair = there is no round to pair now: a match of the round before is still to play, or the last round is paired
error-nothing-to-unpair = no round of these matches was paired when asked, so none can be unpaired
error-pairing-depended-on-by = { $count ->
        [one] the result of match { $numbers } depends on this pairing; reopen that match first
       *[other] the results of matches { $numbers } depend on this pairing; reopen those matches first
    }
error-pairing-depended-on = a later change depends on this pairing
error-round-unknown-entrant = an entrant named plays in no team of this round
error-round-not-changeable = the format of this phase takes no such change of its matches
error-round-not-paired = round { $round } is not paired yet
error-round-unchanged = the matches of the round stay as they are
error-round-twice = { $name } would have two matches or byes in the round
error-round-left-out = { $name } would have no match or bye in the round
error-round-new-catch-up = a catch-up can only take the place of a catch-up of one of its entrants, so that only who joined late plays twice in a round
error-round-match-twice = this match is in the round already
# $rounds: the rounds as the waiting-round… messages name them
error-round-paired-after = { $count ->
        [one] { $rounds } is paired after this; unpair it first
       *[other] { $rounds } are paired after this; unpair them first
    }
# $phase: the phase of the rounds; $rounds: the rounds as the waiting-round… messages name them
error-round-changed-by-hand = in { $phase }, the matches of { $rounds } were changed by hand after this
error-round-changed-by-hand-unpair = in { $phase }, the matches of { $rounds } were changed by hand after this; { $count ->
        [one] unpair that round first
       *[other] unpair those rounds first
    }
error-phase-removed-after-start = the phase has started, so it cannot be removed anymore
# $phases: the phases taking entrants from the one to remove
error-phase-in-use = { $count ->
        [one] { $phases } takes entrants from this phase; remove that first
       *[other] { $phases } take entrants from this phase; remove those first
    }
# $phase: a later phase, started, taking entrants from the one changed
error-later-phase-started = { $phase } has started with the entrants of this phase; undo its start first
# $phase: the phase changed; $source: the phase it is to take entrants from
error-started-before-source-finished = { $phase } started before { $source } was finished, so it cannot take entrants from it; undo the start of { $phase } first
error-phase-not-started = the phase has not started
# $phases: the phases with results that undoing the start would take back to their setup
error-unstart-played = { $count ->
        [one] { $phases } has results; reopen its matches first
       *[other] { $phases } have results; reopen their matches first
    }
# $phases: the later phases, started, taking entrants from a phase whose start is to be undone
error-unstart-in-use = { $count ->
        [one] { $phases } has started with entrants of this phase; undo its start first
       *[other] { $phases } have started with entrants of this phase; undo their starts first
    }
# $phases: the phases started since, which without the start to be undone would have taken entrants
# of it
error-unstart-starts-otherwise = { $count ->
        [one] { $phases } started since and would then start with others; undo its start first
       *[other] { $phases } started since and would then start with others; undo their starts first
    }
# a tie that a cut between places goes through; $favoured and $others: the names of the teams
# before and after the cut
warning-cut-through-tie = in { $phase }, more entrants share place { $rank } than go on: the lot takes { $favoured }, not { $others }
warning-cut-through-tie-in-group = in group { $group } of { $phase }, more entrants share place { $rank } than go on: the lot takes { $favoured }, not { $others }
# a phase without a name: its number and the label of its format
phase-unnamed = { $number } · { $format }
error-no-phase = the competition has no phase yet
# $count: how many matches have a result the changed phase does not fit; $matches: a list of
# them, of the phase itself and of later phases, see matches-of-edited-phase
error-result-does-not-fit = changed this way, the phase does not fit the { $count ->
        [one] result
       *[other] results
    } of { $matches }; reopen { $count ->
        [one] that match
       *[other] those matches
    } first
# $numbers: the numbers of matches, e.g. "5, 7, 9"
matches-of-edited-phase = { $count ->
        [one] its match { $numbers }
       *[other] its matches { $numbers }
    }
matches-of-later-phase = { $count ->
        [one] match { $numbers }
       *[other] matches { $numbers }
    } of { $phase }, which it sends entrants to
# $reason: in English, from the engine
error-phase-change-does-not-fit = the phase cannot be changed this way, since a later change no longer fits it: { $reason }
error-started-already = the competition has started already
error-too-few-entrants = a competition needs at least two entrants
error-too-few-for-format = the format needs at least { $count } entrants
error-too-few-for-divisions = { $divisions } groups need at least { $count } entrants: lower the number of groups
error-field-does-not-fit = { $phase } cannot form its teams ({ $teams }) of { $count } entrants, as the number does not come out even
# of a phase being configured
warning-many-rounds = { $count } rounds are more than a competition usually plays, and one this big is slow to save: is the phase meant this way?
warning-too-many-groups = { $divisions } groups need at least { $count } entrants; { $teams } entrants make at most { $most ->
        [one] one group
       *[other] { $most } groups
    }
warning-teams-unfit = its teams ({ $teams }) cannot be formed of { $count } entrants, as the number does not come out even
error-not-started = the competition has not started yet
error-unknown-match = there is no such match
error-match-finished-already = the match has a result already
error-draw-not-allowed = a match of this format cannot end in a draw
error-undecided = the result does not say who won
error-value-not-taken = a value entered is not taken; correct the one marked
# $draws, here and below: yes if the match, here any open one, may end in a draw, else no
error-result-unreadable = enter the number of a match and its result, { $draws ->
        [yes] 1, X or 2
       *[no] 1 or 2
    }, e.g. “3 1”, or part of the winner's name
error-no-match-numbered = there is no match { $number }
error-match-numbered-finished-already = match { $number } has a result already
error-result-missing = enter the result of match { $number } as well: { $draws ->
        [yes] 1, X or 2
       *[no] 1 or 2
    }
# $entered: part of the winner's name, as entered
error-no-name-found = no open match has an entrant whose name contains “{ $entered }”
error-name-elsewhere = “{ $name }” is only part of a name in match { $number }, while an entrant of that name plays in match { $elsewhere }: enter more of the name, or the other match's number
error-name-not-in-match = no open match { $number } has an entrant whose name contains “{ $name }”
# $matches: how many open matches have an entrant whose name contains $name; $number: one of them
error-name-in-several-matches = “{ $name }” fits { $matches } open matches; add the number of one, e.g. “{ $name } { $number }”
error-name-on-both-sides = “{ $name }” fits both sides of match { $number }; enter more of the name
# $parts: how many scores the match takes, e.g. one per game of a best of; $draws: as above
error-scores-too-many = { $parts ->
        [0] match { $number } takes no scores: enter its result, { $draws ->
                [yes] 1, X or 2
               *[no] 1 or 2
            }
        [one] match { $number } takes a single score
       *[other] match { $number } takes at most { $parts } scores, one per game
    }
error-scores-not-whole = match { $number } takes whole numbers as scores
# $count: how many matches it waits for; $waiting: their numbers, e.g. "1, 2"
error-match-not-playable-yet = { $count ->
        [0] match { $number } cannot be played yet
        [one] match { $number } cannot be played yet: it waits for match { $waiting }
       *[other] match { $number } cannot be played yet: it waits for matches { $waiting }
    }
# $value: a number entered, $max: the largest score
error-score-too-large = { $value } is too large for a score of match { $number }: at most { $max }
# $word: what was entered after the number of the match
error-not-a-score = “{ $word }” is no score of match { $number }: a score is two numbers, e.g. 21-17
error-not-a-result = “{ $word }” is no result of match { $number }: enter { $draws ->
        [yes] 1, X or 2
       *[no] 1 or 2
    }, or its score, e.g. 21-17
error-scores-undecided = the scores entered do not say who won match { $number }; add the result: { $draws ->
        [yes] 1, X or 2
       *[no] 1 or 2
    }
error-result-against-scores = the result entered for match { $number } is not the one its scores say
error-match-not-reported = the match has no result that could be undone
error-result-depended-on = a later result depends on this one; undo that one first
# $count: how many matches have a result depending on the one to reopen; $numbers: their numbers,
# e.g. "5, 7, 9"
error-result-depended-on-by = { $count ->
        [one] the result of match { $numbers } depends on this one; reopen that match first
       *[other] the results of matches { $numbers } depend on this one; reopen those matches first
    }
error-absent-unknown-entrant = the entrant plays in no team of this phase
error-absent-no-rounds = the last round comes before the first
error-absent-already = absent from round { $round } already
error-absent-played = round { $round } has a result of this entrant already
# $count: how many matches were played since the team won by the absence of its opponent, which
# both would lose now; $numbers: their numbers, e.g. "5, 7, 9"
error-absent-played-since = { $count ->
        [one] both would lose the match won by forfeit, and match { $numbers } was played after it; reopen that match first
       *[other] both would lose the match won by forfeit, and matches { $numbers } were played after it; reopen those matches first
    }
# $number: the number of a match won by forfeit, which an entrant of it withdrawing decides
error-match-of-withdrawn = an entrant of match { $number } has withdrawn; take the withdrawal back first, enter the result of the match, then withdraw them again
error-absent-paired = round { $round } is paired already, so no bye can be asked for it; mark the entrant absent instead
error-absent-not-paired = round { $round } is not paired yet, and this format might pair two absent entrants, which it does not take
error-absent-no-byes = this format pairs every round at the start, so no bye can be asked for; mark the entrant absent instead
error-absent-double-forfeit = both sides of a match would be absent, which this format does not take
error-absence-not-marked = this absence is not marked
error-absence-depended-on = a later result depends on this absence; reopen that match first
# $count: how many matches have a result depending on the absence; $numbers: their numbers,
# e.g. "5, 7, 9"
error-absence-depended-on-by = { $count ->
        [one] the result of match { $numbers } depends on this absence; reopen that match first
       *[other] the results of matches { $numbers } depend on this absence; reopen those matches first
    }
# places: courts, tables or boards, named by the operator, e.g. “Court 3”
error-place-without-name = a court or table needs a name
error-place-twice = the name “{ $place }” is given twice
error-place-count = how many is a number from 1 to { $most }, or left empty for one with the name as it is
error-started-match-gone = there is no such match anymore
error-no-such-place = “{ $place }” is not open
# $count: how many matches started are in the way of a change, $numbers: their numbers, e.g. "5, 7"
error-matches-started = { $count ->
        [one] match { $numbers } has started; take back its start first
       *[other] matches { $numbers } have started; take back their starts first
    }
error-place-taken = match { $number } is on “{ $place }” already
error-entrant-playing = an entrant of this match is still playing match { $number }
error-withdraw-not-started = the competition has not started; remove the entrant instead
error-late-entrant-not-taken = this phase takes no entrant arriving late: it has to be running, take entrants of the registration, rank single entrants and draw its rounds one at a time, be a round robin or random rounds
error-already-withdrawn = the entrant has withdrawn already
error-not-withdrawn = the entrant has not withdrawn
error-withdrawal-depended-on = a later result depends on this withdrawal; reopen that match first
# $count: how many matches have a result depending on the withdrawal; $numbers: their numbers,
# e.g. "5, 7, 9"
error-withdrawal-depended-on-by = { $count ->
        [one] the result of match { $numbers } depends on this withdrawal; reopen that match first
       *[other] the results of matches { $numbers } depend on this withdrawal; reopen those matches first
    }
error-match-not-reported-to-edit = the match has no result that could be edited
error-edit-depended-on = changed this way, a later result no longer fits; reopen that match first
# a question, with buttons below it to go on or not; $rounds: the rounds as the waiting-round…
# messages name them; $phases: the later phases, started; $count: how many of $rounds, else of $phases
error-redraws-rounds = changed this way, { $rounds } would be paired differently
error-redraws-phases = changed this way, { $phases } would start with other teams, matches or sides
error-redraws-rounds-and-phases = changed this way, { $rounds } would be paired differently, and { $phases } would start with other teams, matches or sides
# $redraw: one of the three messages above; $numbers: the matches whose results no longer fit then
error-redraws-played = { $count ->
        [one] { $redraw }, but the result of match { $numbers } does not fit that; reopen that match first
       *[other] { $redraw }, but the results of matches { $numbers } do not fit that; reopen those matches first
    }
# $count: how many matches have a result that no longer fits the one edited; $numbers: their
# numbers, e.g. "5, 7, 9"
error-edit-does-not-fit = { $count ->
        [one] changed this way, the result of match { $numbers } no longer fits; reopen that match first
       *[other] changed this way, the results of matches { $numbers } no longer fit; reopen those matches first
    }
error-correction-not-accepted = the format keeps who won this match, so it can be corrected only with the same winner; reopen the later matches first
error-nothing-to-undo = there is nothing to undo
error-nothing-to-redo = there is nothing to redo
error-undo-changed-elsewhere = a change made elsewhere since keeps this from being undone, so nothing more can be undone
error-redo-changed-elsewhere = a change made elsewhere since keeps this from being redone, so nothing more can be redone
error-competition-not-found = there is no such competition
# the messages below have a detail, in English, saying why: from the storage, from reading JSON or
# from the engine
error-competition-unreadable = the competition cannot be read
error-competition-newer = the competition was saved by a newer version of Tournamo, which this one cannot open; reload the page for the newest
error-competition-damaged = the competition is stored damaged
error-log-does-not-replay = the log does not replay
error-file-no-competition = the file is no competition of Tournamo
error-file-newer = the file is of a newer version of Tournamo, which this one cannot open; reload the page for the newest
error-file-damaged = the file is a competition of Tournamo, but damaged
# $reason: in English, why the engine refused an action
error-rejected = { $reason }

# a round of the phase in a column of the standings, e.g. the one an entrant was knocked out in
cell-round = round { $round }

## The form of a phase

# the numbers a field takes; $whole: yes or no, $bounds: both, min, max or none, $multiple: 0 for
# any number
number-range = { $whole ->
        [yes] a whole number
       *[no] a number
    }{ $bounds ->
        [both] {" "}from { $min } to { $max }
        [min] {" "}of at least { $min }
        [max] {" "}of at most { $max }
       *[none] {""}
    }{ $multiple ->
        [0] {""}
       *[other] {" "}that is a multiple of { $multiple }
    }
# what an answer leads to that the operator may not want, although the phase can be played so
# what followed a change of a phase: the fields holding what was expected of them, e.g. the ranking a new format suggests
# $cause: followed-format, followed-match-format or followed-change
followed-shown = adjusted to { $cause }: { $settings }
# $levels: advanced, expert or both, the levels hiding fields that followed, which are not named
followed-hidden = { $levels ->
    [expert] the expert settings were
    [both] the advanced and expert settings were
   *[advanced] the advanced settings were
} adjusted to { $cause }
followed-format = the format { $plugin }
followed-match-format = the match format { $plugin }
followed-change = the change
# a field of a list of fields
field-label = { $field }
warning-unranked = ranked by nothing, every entrant is tied in the standings
warning-lot-decides-cut = the entrants on both sides of the cut after place { $place } of the registration have equal ratings or none, so the lot decides who is on which side
# where the places a source takes of a phase played in groups side by side lie in its groups,
# e.g. "with 3 groups side by side, places 1–8 are places 1–2 of each group and the best 2 of
# those in place 3 of their group, those of one place compared across the groups"; $parts: a list
# of the group-place messages below; $compared: "yes" where a part takes some of one place
places-in-groups = with { $groups } groups side by side, { $count ->
        [one] place { $from } is
       *[other] places { $from }–{ $to } are
    } { $parts }{ $compared ->
        [yes] , those of one place compared across the groups
       *[no] {""}
    }
places-on-in-groups = with { $groups } groups side by side, the places from { $from } on are { $parts }{ $compared ->
        [yes] , those of one place compared across the groups
       *[no] {""}
    }
group-place = place { $rank } of each group
group-places = places { $first }–{ $last } of each group
group-places-on = the places from { $rank } on of each group
group-places-best = { $count ->
        [one] the best
       *[other] the best { $count }
    } of those in place { $rank } of their group
group-places-worst = { $count ->
        [one] the worst
       *[other] the worst { $count }
    } of those in place { $rank } of their group
group-place-between = place { $place } of those in place { $rank } of their group
group-places-between = places { $first }–{ $last } of those in place { $rank } of their group
# the last two items of a list, e.g. "a, b and c" with $first "a, b"
list = { $first } and { $last }
# what looks like a typo in a result entered, though it is taken
# $winning: the score a winner usually has
# $name: a player of the match entered, $number: the match they play first, or now
warning-out-of-turn = { $name } still has match { $number } to play first
warning-playing = { $name } is playing in match { $number }
warning-below-winning-score = neither side has { $winning }, which a winner usually has
warning-winning-lead = at { $winning } or more, a winner usually leads by one or two
warning-result-disagrees = this is not the result the score suggests
warning-draw-of-odd = a match of an odd number of games seldom ends in a draw
warning-needs-winner = what is entered makes a draw, but the match needs a winner
warning-more-than-decided = more is entered than it took to decide the match
# $a, $b: the parts, e.g. games, each side had won when the match was decided, side A's first
warning-more-than-decided-at = the match was decided at { $a }–{ $b } already, yet more is entered
# what is wrong with the answer of a field, or with a plugin chosen
issue-unanswered = this needs an answer
# the variables of number-range
issue-out-of-range = this takes { number-range }
# $entered: what the operator typed
issue-not-a-number = “{ $entered }” is no number
issue-duplicate = this is chosen twice
# $reason: in English, from the plugin
issue-rejected = this is not taken: { $reason }
# $reason: in English
issue-invalid = { $reason }
# $reason: in English
issue-incompatible = this does not fit next to the others: { $reason }
# at the format in the basic view, $plugin: a Monster DYP; the checkbox is dyp of gui.ftl
issue-draws-partners = { $plugin } draws partners itself, so untick “Draw your partner (DYP)” above
# the same of a later phase, which the drawn pairs come into
issue-draws-partners-later = { $plugin } draws partners itself: untick “Draw your partner (DYP)” for all phases, or split the pairs for this phase in the advanced settings
# $plugin: a plugin, $fact: in English, what it needs
issue-unprovided = { $plugin } needs { $fact }, which nothing provides
# $plugin: a plugin, $providers: the plugins of which it needs one
issue-unprovided-by = { $plugin } needs one of these: { $providers }
# as issue-unprovided-by, where $plugin is there since $needer needs it
issue-unprovided-for = { $needer } needs { $plugin }, which needs one of these: { $providers }
# $lacking: what each of the providers needs in turn, e.g. what a match format keeps
issue-unprovided-lacking = { $plugin } needs { $count ->
        [one] { $providers }, which needs
       *[other] one of these: { $providers }, which need
    } { $lacking }, and nothing chosen provides that
# $plugin: a plugin, $condition: what it needs, $provider: issue-provider, $provided: what that
# gives instead
issue-unmet = { $plugin } needs { $condition }, but { $provider } gives { $provided }
# as issue-unmet, where what it gives says nothing more
issue-unmet-unsaid = { $plugin } needs { $condition }, which { $provider } does not give
# as issue-unmet, where what it gets comes into the phase from its sources
issue-unmet-coming-in = { $plugin } needs { $condition }, but { $provided } come in
# as issue-unmet-coming-in, where what comes in says nothing more
issue-unmet-context = { $plugin } needs { $condition }, which does not come in
# $plugin: the plugin giving what another one gets, $field: the field it is chosen in
issue-provider = { $plugin } ({ $field })
# $issue: issue-unmet or one like it, $field: a field, $count: how many fit, $choices: the
# plugins that fit as the field's answer
issue-fitting = { $issue }; as { $field }, { $count ->
        [one] this fits
       *[other] these fit
    }: { $choices }

# where a phase takes its entrants from
everyone-registered = everyone registered
every-place-of = every place of { $phase }
places-of = places { $from }–{ $to } of { $phase }
places-from-of = places from { $from } of { $phase }
registration-places = places { $from }–{ $to } of the registration
registration-places-from = places from { $from } of the registration

# what a setting was expected to hold, said where it differs
value-none = not set
value-left-out = { $meaning }
value-on = on
value-off = off
value-number = { $number }
value-plugin = { $plugin }
value-name = “{ $name }”
value-no-name = no name
value-sources = { $sources }
