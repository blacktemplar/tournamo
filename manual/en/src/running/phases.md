# Phases and templates

A competition is played in *phases*: e.g. a group phase, then a knockout of the
best. Each phase has a [format](../reference/formats.md) (who plays whom) and
takes its entrants from the registration or from places of the phases before
it.

## Templates

While the competition has no phase, “How is it played?” offers
[templates](../reference/templates.md): each sets up all phases at once, e.g.
*Groups and knockout*. Choose one, and the form of its phases opens. They are
ordinary phases: each can be changed or removed like any other, e.g. to play in
more groups.

Below its settings each phase says how many rounds and matches it takes with the
entrants entered so far, or why it cannot start with them: change the groups, or
how many go on, until it fits your time.

Instead of a template you can set up phases of your own: choose a format and
change what you like. *Add phase* adds the next one, to a template too; it can
take places of the phases before it, e.g. places 1–4 of the group phase.

## Saving the phases

*Save* saves all phases together; until then nothing you change counts, and
*Start*, *Undo* and *Redo* wait. What does not fit yet is pointed out, and *Save*
leads to it. *Cancel* leaves the phases as they were saved last.

Going elsewhere with changes that are not saved, by *Cancel*, a link or the
browser's Back, asks first: *Save* and *Discard changes* then go on to where you
were going, *Keep editing* stays. While something does not fit yet, *Save* is not
offered. Closing or reloading the page, the browser asks. Choosing another
template or own phases after you changed something in the form asks whether to
discard the changes.

Once saved, the phases are a summary to read, in which a dot marks what differs
from the template. *Edit* opens the form of all of them again, as often as you
like before the start. One *Undo* takes back all that was saved at once.

## Settings

A phase's settings are shown at three levels, chosen above the phases:

- **Basic**: what most competitions decide: how many go on, the groups, the
  rounds, the match format and whether everyone plays in drawn pairs.
- **Advanced**: also the order of the standings and the scoring.
- **Expert**: everything, e.g. how entrants are dealt to groups.

A level only hides settings; what is hidden keeps its value. Each page of the
reference lists the settings of a format or plugin with the level it is shown
from.

The form of a phase groups its settings in three sections: *Who plays* (name,
where its entrants come from, teams, groups, draw, seeding), *How matches are
played* (format, match format, roles of the sides) and *Standings* (their
order, the metrics, how groups are compared). The settings of a phase itself:

| Setting | What it means |
|---|---|
| Format | How the matches are scheduled, see [Formats](../reference/formats.md). |
| Teams | Whether the entrants play on their own or together, see [Teams](../reference/teams.md). |
| Groups | Into how many parts the phase is split, each played on its own. |
| Draw | How the entrants are dealt to the groups, see [Groups, draw and seeding](../reference/groups.md). |
| Seeding | In which order the format seeds the entrants of a group. |
| Match format | What is entered for a match, see [Match formats](../reference/match-formats.md). |
| Roles of the sides | Whether the side named first in a match has a role of its own, such as white in chess or playing at home: no, unless the format suggests it, as the [Dutch system](../reference/formats/dutch.md) does, whose pairing by colours follows it unless set otherwise. With roles, a light square stands before the side named first in the lists of matches, on screen and in print, and a dark one before the other: white and black in chess. |
| Order of the standings | The criteria the standings are ranked by, see [The standings](../reference/standings.md). |
| Metrics | What is calculated for each entrant, see [Metrics](../reference/metrics.md). |
| Compared across groups by | How entrants of the same place in different groups are ranked against each other. |

## Settings that follow

Settings you have not changed follow the format and the match format: choose
another one and the order of the standings, the scoring and the like change to
what suits it, e.g. to count the goals once a score is entered. What a
template chose stays while it still fits. A setting you changed yourself stays
as it is. Below the setting you changed, the phase says what followed it.

A setting that does not fit the others (e.g. a criterion needing a score with a
match format entering only the winner) is pointed out where it is; a phase with
such a problem cannot be saved.

## Changing a phase later

Before the start, *Edit* changes the phases, see
[Saving the phases](#saving-the-phases). After it, each phase is changed on its
own, in its *Settings*: *Edit phase*.
The results reported so far stay; a change that does not fit them is refused,
and the refusal names the matches in the way. Where a later phase has started and
would start with other teams, matches or sides, Tournamo asks first: *Start
again* makes the change and starts that phase anew, *Cancel* changes nothing.
