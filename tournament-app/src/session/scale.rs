//! How many rounds and matches a phase takes, as its format says.

#[cfg(doc)]
use tournament_engine::plugins::phase_format::PhaseFormat;
use tournament_engine::{
    Division, PhaseId, SourceOf,
    plugins::phase_format::{Extent, Length},
};

use super::{Session, phase::completed, teams_formed, teams_plugin, views};
use crate::{
    form::{PhaseForm, TemplateForm},
    i18n::Text,
    view::{PhaseName, Scale},
};

impl Session {
    /// How many entrants the phase `form` configures takes from its sources, as many as there are
    /// now: those registered for the first phase, else those of the places of the phases before
    /// it, as many as their sources take in turn until they start. Each member of a team counts.
    pub fn entrants_taken(&self, form: &PhaseForm) -> usize {
        self.field_taken(form.sources(), None).entrants
    }

    /// What keeps the phase `form` configures from starting with the places its sources take, as
    /// many as there are now: its teams cannot be formed of them, e.g. an odd number of them into
    /// pairs, or they are too few for its groups, saying how many groups they make at most;
    /// `None` if neither, or if the form is not complete or holds what a field did not take.
    ///
    /// A form of the template `unadded` takes places of the forms before it as they stand.
    pub fn unfit(&self, form: &PhaseForm, unadded: Option<&TemplateForm>) -> Option<Text> {
        if !form.all_taken() {
            return None;
        }
        let taken = self.field_taken(form.sources(), unadded);
        let configured = completed(form.draft()).ok()?;
        let teams = configured.teams();
        if !teams.fits(taken.qualifiers) {
            return Some(
                Text::new("warning-teams-unfit")
                    .with("count", taken.qualifiers)
                    .with("teams", teams_plugin(teams)),
            );
        }
        let formed = teams_formed(taken, form.teams_of_one_size());
        let per_division = configured.format().min_entrants().max(1);
        let divisions = configured.divisions().get() as usize;
        // too few for the format alone is said once the start is refused
        (formed >= per_division && formed < per_division.saturating_mul(divisions)).then(|| {
            Text::new("warning-too-many-groups")
                .with("divisions", divisions)
                .with("count", per_division.saturating_mul(divisions))
                .with("teams", formed)
                .with("most", formed / per_division)
        })
    }

    /// How many rounds and matches the phase `form` configures takes with the entrants its sources
    /// take, as many as there are now, formed into its teams and dealt evenly to its divisions, as
    /// its format says (see [`PhaseFormat::length`]); `None` if the format does not say, if the
    /// phase does not start with them, or if the form holds what a field did not take, since its
    /// draft is then not what it shows. For a form of the template `unadded` see [`Self::unfit`].
    pub fn scale(&self, form: &PhaseForm, unadded: Option<&TemplateForm>) -> Option<Scale> {
        if !form.all_taken() {
            return None;
        }
        let taken = self.field_taken(form.sources(), unadded);
        let configured = completed(form.draft()).ok()?;
        let (teams, format) = (configured.teams(), configured.format());
        let formed = teams_formed(taken, form.teams_of_one_size());
        let divisions = configured.divisions().get() as usize;
        let needed = format.min_entrants().max(1).saturating_mul(divisions);
        if !teams.fits(taken.qualifiers) || formed < needed {
            return None;
        }
        let (size, larger) = (formed / divisions, formed % divisions);
        let lengths = [(divisions - larger, size), (larger, size + 1)]
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, size)| Some((count, format.length(size)?)))
            .collect::<Option<Vec<_>>>()?;
        // the divisions play their rounds side by side
        let rounds = |of: fn(Extent) -> usize| {
            let rounds = lengths.iter().map(|(_, length)| of(length.rounds));
            rounds.max().unwrap_or(0)
        };
        let matches = |of: fn(Extent) -> usize| {
            let matches = lengths
                .iter()
                .map(|(count, length)| count * of(length.matches));
            matches.sum()
        };
        Some(Scale {
            entrants: taken.entrants,
            teams: formed,
            length: Length {
                rounds: Extent {
                    min: rounds(|rounds| rounds.min),
                    max: rounds(|rounds| rounds.max),
                },
                matches: Extent {
                    min: matches(|matches| matches.min),
                    max: matches(|matches| matches.max),
                },
                may_end_early: lengths.iter().any(|(_, length)| length.may_end_early),
            },
        })
    }

    /// The phases starting with the competition that [may end early](Self::may_end_early), in
    /// order: what to ask about before [`Self::start`]. Empty once the competition has started.
    pub fn early_ends_at_start(&self) -> Vec<PhaseName> {
        if self.competition().is_started() {
            return Vec::new();
        }
        self.competition()
            .phases()
            .values()
            .filter(|phase| {
                let mut sources = phase.sources().iter();
                sources.all(|source| source.of() == SourceOf::Registration)
            })
            .filter(|phase| self.may_end_early(phase.id()))
            .map(|phase| self.phase_name(phase))
            .collect()
    }

    /// Whether the phase `phase` is set to play so many rounds for so few teams that it may find
    /// no pairing left before its last round, and then end early, as its format says (see
    /// [`Length::may_end_early`]): before its start with the entrants its sources take now, then,
    /// while a division has a round left to pair, with those not withdrawn.
    pub fn may_end_early(&self, phase: PhaseId) -> bool {
        let Some(found) = self.phase(phase) else {
            return false;
        };
        if found.is_started() {
            return found.divisions().iter().any(division_may_end_early);
        }
        self.phase_form_to_edit(phase)
            .ok()
            .and_then(|form| self.scale(&form, None))
            .is_some_and(|scale| scale.length.may_end_early)
    }
}

/// Whether `division` has a round left to pair and may end before its last, see
/// [`Session::may_end_early`].
fn division_may_end_early(division: &Division) -> bool {
    let (data, format) = (division.data(), division.format());
    let Some(round) = format.next_round(data) else {
        return false;
    };
    let playing = data
        .rankings()
        .keys()
        .filter(|ranking| !views::withdrawn_from(data, **ranking, round))
        .count();
    playing >= format.min_entrants()
        && format
            .length(playing)
            .is_some_and(|length| length.may_end_early)
}
