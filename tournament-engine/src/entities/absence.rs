use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::RankingId;
#[cfg(doc)]
use crate::{Bye, MatchResult, ResultReason};

/// Rounds of a phase a ranking is absent from, as the operator said before they were played: a
/// bye asked for, or an absence.
///
/// Every match of the ranking in one of these rounds that has no result is lost by forfeit
/// ([`ResultReason::FORFEIT`]; a [`MatchResult::DoubleForfeit`] where the other side is absent
/// too), and a round paired without a match for it gives it a [`Bye`] of [its kind](Self::kind),
/// also in place of one the format gave it, but in a bracket, which gives byes of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Absence {
    ranking: RankingId,
    from: NonZeroU32,
    until: Option<NonZeroU32>,
    kind: AbsenceKind,
}

impl Absence {
    /// `ranking` absent from the round `from` on, until the round `until` or, if `None`, to the end
    /// of the phase.
    pub fn new(
        ranking: RankingId,
        from: NonZeroU32,
        until: Option<NonZeroU32>,
        kind: AbsenceKind,
    ) -> Self {
        Self {
            ranking,
            from,
            until,
            kind,
        }
    }

    /// The ranking absent.
    pub fn ranking(&self) -> RankingId {
        self.ranking
    }

    /// The first round it is absent from.
    pub fn from(&self) -> NonZeroU32 {
        self.from
    }

    /// The last round it is absent from, `None` if every round from [`Self::from`] on.
    pub fn until(&self) -> Option<NonZeroU32> {
        self.until
    }

    /// What it gets for a round it is not paired in.
    pub fn kind(&self) -> AbsenceKind {
        self.kind
    }

    /// Whether it is absent from `round`.
    pub fn covers(&self, round: NonZeroU32) -> bool {
        self.from <= round && self.until.is_none_or(|until| round <= until)
    }

    /// Whether it is absent from a round `other` is absent from too.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.covers(other.from) || other.covers(self.from)
    }
}

/// What a ranking absent from a round gets for it where it is not paired, as FIDE's Tournament
/// Report Files tell them apart; the points of each are those of the
/// [`PointsCalculator`](crate::plugins::metrics_calculator::points::PointsCalculator).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AbsenceKind {
    /// A bye asked for, worth as much as a win by default.
    FullPointBye,
    /// A bye asked for, worth as much as a draw by default.
    HalfPointBye,
    /// A bye asked for, worth nothing by default.
    ZeroPointBye,
    /// Absent without asking for a bye, worth nothing by default.
    Absent,
}

impl AbsenceKind {
    /// Every kind.
    pub const ALL: [Self; 4] = [
        Self::FullPointBye,
        Self::HalfPointBye,
        Self::ZeroPointBye,
        Self::Absent,
    ];

    /// Whether it is a bye asked for, which a round already paired for the ranking cannot give.
    pub fn is_bye(self) -> bool {
        self != Self::Absent
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::EntrantId;

    fn round(round: u32) -> NonZeroU32 {
        NonZeroU32::new(round).unwrap()
    }

    fn absence(from: u32, until: Option<u32>) -> Absence {
        let ranking = RankingId::derive([&EntrantId::new(Uuid::from_u128(1))]);
        Absence::new(ranking, round(from), until.map(round), AbsenceKind::Absent)
    }

    #[test]
    fn an_absence_covers_its_rounds_alone() {
        let absence = absence(2, Some(3));

        let covered: Vec<_> = (1..=4).filter(|&r| absence.covers(round(r))).collect();

        assert_eq!(covered, [2, 3]);
    }

    #[test]
    fn an_absence_to_the_end_covers_every_round_from_its_first_on() {
        assert!(absence(2, None).covers(round(100)));
        assert!(!absence(2, None).covers(round(1)));
    }

    #[test]
    fn absences_overlap_where_they_share_a_round() {
        assert!(absence(2, Some(3)).overlaps(&absence(3, None)));
        assert!(absence(3, None).overlaps(&absence(1, Some(3))));
        assert!(!absence(1, Some(2)).overlaps(&absence(3, None)));
    }
}
