//! The sections a form of a phase lays its fields out in, each under a heading of its own.

use tournament_engine::PhasePlugins;

use super::FormField;

/// A part of the form of a phase: who plays, how the matches are played, how the standings rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    /// The name, the sources, the teams, the groups, how entrants are dealt to them and seeded.
    WhoPlays,
    /// The format, the match format and whether the sides have roles.
    HowPlayed,
    /// The order of the standings, the metrics and how groups are compared.
    Standings,
}

impl Section {
    /// The sections in the order the form shows them.
    pub const ALL: [Self; 3] = [Self::WhoPlays, Self::HowPlayed, Self::Standings];

    /// The section of the field of the phase named `name`, e.g. [`PhasePlugins::FORMAT`]; a field
    /// it does not know shows with how the matches are played.
    pub fn of(name: &str) -> Self {
        match name {
            PhasePlugins::TEAMS
            | PhasePlugins::DIVISIONS
            | PhasePlugins::DRAW
            | PhasePlugins::SEEDING => Self::WhoPlays,
            PhasePlugins::RANKING | PhasePlugins::METRICS | PhasePlugins::ACROSS => Self::Standings,
            _ => Self::HowPlayed,
        }
    }

    /// The key of the message heading it.
    pub fn message(self) -> &'static str {
        match self {
            Self::WhoPlays => "section-who-plays",
            Self::HowPlayed => "section-how-played",
            Self::Standings => "section-standings",
        }
    }
}

/// `fields`, the fields of a phase as [`FormView::fields`](super::FormView::fields) has them, by
/// section: every section in the order of [`Section::ALL`], each with its fields in their order,
/// possibly none.
pub fn by_section(fields: Vec<FormField>) -> Vec<(Section, Vec<FormField>)> {
    let mut sections: Vec<_> = Section::ALL
        .into_iter()
        .map(|section| (section, Vec::new()))
        .collect();
    for field in fields {
        let section = Section::of(field.name);
        if let Some((_, fields)) = sections.iter_mut().find(|(of, _)| *of == section) {
            fields.push(field);
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use plugin_factory::schema::Configurable as _;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    #[test]
    fn every_field_of_a_phase_has_its_section() {
        let sections: Vec<_> = PhasePlugins::schema()
            .fields()
            .iter()
            .map(|field| (field.name(), Section::of(field.name())))
            .collect();

        assert_eq!(
            sections,
            [
                (PhasePlugins::FORMAT, Section::HowPlayed),
                (PhasePlugins::TEAMS, Section::WhoPlays),
                (PhasePlugins::DIVISIONS, Section::WhoPlays),
                (PhasePlugins::DRAW, Section::WhoPlays),
                (PhasePlugins::SEEDING, Section::WhoPlays),
                (PhasePlugins::MATCH_FORMAT, Section::HowPlayed),
                (PhasePlugins::SIDES_HAVE_ROLES, Section::HowPlayed),
                (PhasePlugins::RANKING, Section::Standings),
                (PhasePlugins::METRICS, Section::Standings),
                (PhasePlugins::ACROSS, Section::Standings),
            ]
        );
    }
}
