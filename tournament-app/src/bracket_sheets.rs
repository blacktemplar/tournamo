//! Splitting printed brackets over sheets of paper, by the sizes a consumer measured of them.
//!
//! A sheet takes as many pairings of its first column as fit its height, a power of two, and the
//! columns after it that fit its width, up to the one before pairings of two sheets meet, so that
//! no line crosses sheets. The columns left go on on new sheets in the same way.

use std::ops::Range;

/// The smallest scale a bracket is printed at.
const SMALLEST: f64 = 0.75;

/// The room on a sheet. All lengths of this module are in one unit, e.g. CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paper {
    pub width: f64,
    pub height: f64,
    /// The height the heading of the page takes of the first sheet.
    pub heading: f64,
}

/// A part of a bracket drawn on its own, e.g. the loser bracket, at its natural size.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The height of what stands above the pairings on every sheet.
    pub above: f64,
    /// Between two columns.
    pub gap: f64,
    pub columns: Vec<Column>,
}

/// A column of a [`Part`], its pairings in rows of the same height.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub pairings: usize,
    pub width: f64,
    /// The height of its highest pairing.
    pub row: f64,
    /// The height of what is drawn from three quarters down the column, e.g. the match for third
    /// place; 0 if nothing is.
    pub below: f64,
}

/// How brackets are printed on a kind of paper, see [`split`].
#[derive(Debug, Clone, PartialEq)]
pub struct Sheets {
    /// At most 1.
    pub scale: f64,
    /// In the order they are printed.
    pub pieces: Vec<Piece>,
}

/// What a sheet shows of a part.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The index of the bracket.
    pub bracket: usize,
    /// The index of the part in its bracket.
    pub part: usize,
    /// The index of its first column.
    pub first_column: usize,
    /// The pairings of each of its columns.
    pub rows: Vec<Range<usize>>,
    /// Which of the sheets with these columns it is, from 1, and how many there are.
    pub number: usize,
    pub of: usize,
    /// Its size, before it is scaled.
    pub width: f64,
    pub height: f64,
    /// The height left free below its rows for [`Column::below`].
    pub below: f64,
    /// Whether it starts a new sheet, rather than following the piece before on the same.
    pub new_sheet: bool,
}

/// Splits `brackets`, e.g. one per group, each of its parts, over sheets of `paper`: at their
/// natural size, or, where that takes fewer sheets, as they fit scaled down to 75 %, then as large
/// as these sheets have room for. All brackets are on one sheet if they fit it, else each starts
/// its own. The parts of a bracket share a sheet where they fit; the pieces of one part never do.
pub fn split(brackets: &[Vec<Part>], paper: Paper) -> Sheets {
    let natural = split_at(brackets, paper, 1.0);
    let small = split_at(brackets, paper, SMALLEST);
    let started = |sheets: &Sheets| sheets.pieces.iter().filter(|piece| piece.new_sheet).count();
    if started(&small) >= started(&natural) {
        return natural;
    }
    let scale = largest_scale(&small.pieces, paper).clamp(SMALLEST, 1.0);
    Sheets { scale, ..small }
}

/// The largest scale at which every sheet of `pieces` fits `paper`.
fn largest_scale(pieces: &[Piece], paper: Paper) -> f64 {
    let mut scale = f64::INFINITY;
    let mut height = 0.0;
    for piece in pieces {
        height = if piece.new_sheet { 0.0 } else { height } + piece.height;
        let heights = (paper.height - paper.heading) / height;
        scale = scale.min(heights).min(paper.width / piece.width);
    }
    scale
}

/// Splits `brackets` as [`split`] does, scaled by `scale`.
fn split_at(brackets: &[Vec<Part>], paper: Paper, scale: f64) -> Sheets {
    let width = paper.width / scale;
    // every sheet as if it were headed as the first is, so that they show as much
    let height = (paper.height - paper.heading) / scale;
    let lay_out = |shared: bool| {
        let mut pieces: Vec<Piece> = Vec::new();
        // what is left of the height of the current sheet
        let mut left = height;
        for (bracket, parts) in brackets.iter().enumerate() {
            for (index, part) in parts.iter().enumerate() {
                for (position, piece) in pieces_of(part, width, height).into_iter().enumerate() {
                    let own = position > 0 || (index == 0 && !shared);
                    let new_sheet = !pieces.is_empty() && (own || piece.height > left);
                    if new_sheet {
                        left = height;
                    }
                    left -= piece.height;
                    pieces.push(Piece {
                        bracket,
                        part: index,
                        new_sheet,
                        ..piece
                    });
                }
            }
        }
        pieces
    };
    let mut pieces = lay_out(true);
    if pieces.iter().any(|piece| piece.new_sheet) {
        pieces = lay_out(false);
    }
    Sheets { scale, pieces }
}

/// The pieces of `part` as if it were the only one, each fitting `width` and `height` unless a
/// single pairing does not.
fn pieces_of(part: &Part, width: f64, height: f64) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut first = 0;
    while let Some(column) = part.columns.get(first) {
        let fit = |rows: usize| part.above + to_f64(rows) * column.row <= height;
        let rows = if fit(column.pairings) {
            column.pairings
        } else {
            // the powers of two that leave no sheet with fewer
            let powers = (0..usize::BITS).map(|power| 1 << power);
            powers
                .take_while(|rows| *rows < column.pairings && column.pairings % rows == 0)
                .take_while(|rows| fit(*rows))
                .last()
                .unwrap_or(1)
        };
        let of = (column.pairings / rows).max(1);

        let mut piece_width = column.width;
        let mut rows_height = to_f64(rows) * column.row;
        let mut below = below_rows(column, rows_height);
        let mut end = first + 1;
        while let Some(next) = part.columns.get(end) {
            let wider = piece_width + part.gap + next.width;
            // meeting on another sheet
            if next.pairings == 0 || next.pairings % of != 0 || wider > width {
                break;
            }
            let higher = rows_height.max(to_f64(next.pairings / of) * next.row);
            let below_next = below_rows(next, higher);
            if part.above + higher + below_next > height {
                break;
            }
            (piece_width, rows_height, below) = (wider, higher, below_next);
            end += 1;
        }

        for number in 0..of {
            let rows = part.columns[first..end].iter().map(|column| {
                let rows = column.pairings / of;
                number * rows..(number + 1) * rows
            });
            pieces.push(Piece {
                bracket: 0,
                part: 0,
                first_column: first,
                rows: rows.collect(),
                number: number + 1,
                of,
                width: piece_width,
                height: part.above + rows_height + below,
                below,
                new_sheet: false,
            });
        }
        first = end;
    }
    pieces
}

/// How far what `column` draws from three quarters down its height of `rows` reaches below them.
fn below_rows(column: &Column, rows: f64) -> f64 {
    if column.below > 0.0 {
        (column.below - rows / 4.0).max(0.0)
    } else {
        0.0
    }
}

fn to_f64(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::INFINITY, f64::from)
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    /// A4 in CSS pixels, without its margins.
    const UPRIGHT: Paper = Paper {
        width: 716.0,
        height: 1046.0,
        heading: 120.0,
    };
    const SIDEWAYS: Paper = Paper {
        width: 1046.0,
        height: 716.0,
        heading: 120.0,
    };

    /// A part with columns of so many `pairings`, about as large as the GUI draws them.
    fn part(pairings: &[usize]) -> Part {
        Part {
            above: 80.0,
            gap: 24.0,
            columns: pairings
                .iter()
                .map(|pairings| Column {
                    pairings: *pairings,
                    width: 160.0,
                    row: 67.0,
                    below: 0.0,
                })
                .collect(),
        }
    }

    /// The knockout of `entrants`, a power of two, with a match for third place.
    fn knockout(entrants: u32) -> Part {
        let rounds: Vec<_> = (0..entrants.ilog2())
            .rev()
            .map(|round| 1 << round)
            .collect();
        let mut part = part(&rounds);
        part.columns.last_mut().expect("it has a final").below = 121.0;
        part
    }

    /// The matches per round each piece shows, with its number among those of the same rounds.
    fn shown(sheets: &Sheets) -> Vec<(Vec<usize>, usize, usize)> {
        let pieces = sheets.pieces.iter();
        pieces
            .map(|piece| {
                let rows = piece.rows.iter().map(ExactSizeIterator::len).collect();
                (rows, piece.number, piece.of)
            })
            .collect()
    }

    fn new_sheets(sheets: &Sheets) -> Vec<bool> {
        sheets.pieces.iter().map(|piece| piece.new_sheet).collect()
    }

    #[test]
    fn a_bracket_that_fits_stays_on_one_sheet_at_its_size() {
        let sheets = split(&[vec![knockout(8)]], UPRIGHT);

        assert_eq!(sheets.scale, 1.0);
        assert_eq!(shown(&sheets), [(vec![4, 2, 1], 1, 1)]);
        assert_eq!(new_sheets(&sheets), [false]);
    }

    #[test]
    fn a_bracket_is_scaled_down_where_that_saves_sheets() {
        let sheets = split(&[vec![knockout(32)]], UPRIGHT);

        assert_eq!(shown(&sheets), [(vec![16, 8, 4, 2, 1], 1, 1)]);
        assert!((0.75..1.0).contains(&sheets.scale), "{}", sheets.scale);
    }

    #[test]
    fn a_bracket_keeps_its_size_where_scaling_saves_no_sheet() {
        // too wide for one sheet even at the smallest scale, two sheets at any
        let mut wide = part(&[1, 1]);
        wide.columns[0].width = 600.0;
        wide.columns[1].width = 600.0;

        let sheets = split(&[vec![wide]], UPRIGHT);

        assert_eq!(sheets.scale, 1.0);
        assert_eq!(shown(&sheets), [(vec![1], 1, 1), (vec![1], 1, 1)]);
    }

    #[test]
    fn a_large_bracket_ends_each_sheet_before_two_of_them_meet() {
        let sheets = split(&[vec![knockout(128)]], UPRIGHT);

        let quarter = |number| (vec![16, 8, 4, 2, 1], number, 4);
        assert_eq!(
            shown(&sheets),
            [
                quarter(1),
                quarter(2),
                quarter(3),
                quarter(4),
                (vec![2, 1], 1, 1)
            ]
        );
        assert_eq!(new_sheets(&sheets), [false, true, true, true, true]);
        let third = &sheets.pieces[2];
        assert_eq!(third.rows, [32..48, 16..24, 8..12, 4..6, 2..3]);
        assert_eq!(sheets.pieces[4].first_column, 5);
    }

    #[test]
    fn sheets_sideways_take_fewer_matches_and_more_rounds() {
        let sheets = split(&[vec![knockout(64)]], SIDEWAYS);

        let mut expected: Vec<_> = (1..=4)
            .map(|number| (vec![8, 4, 2, 1], number, 4))
            .collect();
        expected.push((vec![2, 1], 1, 1));
        assert_eq!(shown(&sheets), expected);
    }

    #[test]
    fn a_sheet_takes_a_power_of_two_even_if_more_would_fit() {
        let mut names = knockout(32);
        // 15 of them fit scaled down
        names.columns[0].row = 76.0;

        let sheets = split(&[vec![names]], UPRIGHT);

        assert_eq!(
            shown(&sheets),
            [
                (vec![8, 4, 2, 1], 1, 2),
                (vec![8, 4, 2, 1], 2, 2),
                (vec![1], 1, 1)
            ]
        );
    }

    #[test]
    fn long_names_leave_fewer_rounds_and_matches_on_a_sheet() {
        let mut names = knockout(32);
        for column in &mut names.columns {
            column.width = 270.0;
            column.row = 110.0;
        }

        let sheets = split(&[vec![names]], UPRIGHT);

        assert!(sheets.scale >= 0.75);
        assert_eq!(shown(&sheets)[0], (vec![8, 4, 2], 1, 2));
    }

    #[test]
    fn rounds_that_do_not_fit_the_width_go_on_on_a_new_sheet() {
        // the loser bracket of 32, whose rounds are as long as the one before every other time
        let sheets = split(&[vec![part(&[8, 8, 4, 4, 2, 2, 1, 1])]], UPRIGHT);

        assert_eq!(
            shown(&sheets),
            [(vec![8, 8, 4, 4], 1, 1), (vec![2, 2, 1, 1], 1, 1)]
        );
        assert_eq!(new_sheets(&sheets), [false, true]);
    }

    #[test]
    fn parts_share_a_sheet_where_they_fit() {
        let double = vec![part(&[4, 2, 1]), part(&[2, 2, 1, 1]), part(&[1, 1])];

        let sheets = split(&[double], UPRIGHT);
        assert_eq!(new_sheets(&sheets), [false; 3]);
    }

    #[test]
    fn groups_share_one_sheet_if_all_of_them_fit_it() {
        let sheets = split(&vec![vec![knockout(8)]; 2], UPRIGHT);

        assert_eq!(new_sheets(&sheets), [false, false]);
        assert_eq!(sheets.pieces[1].bracket, 1);

        // four of them only scaled down
        let sheets = split(&vec![vec![knockout(4)]; 4], UPRIGHT);
        assert_eq!(new_sheets(&sheets), [false; 4]);
        assert!((0.75..1.0).contains(&sheets.scale), "{}", sheets.scale);
    }

    #[test]
    fn groups_each_start_a_sheet_if_not_all_of_them_fit_one() {
        // two would fit a sheet, but not four
        let sheets = split(&vec![vec![knockout(8)]; 4], UPRIGHT);
        assert_eq!(new_sheets(&sheets), [false, true, true, true]);
        assert_eq!(sheets.scale, 1.0);

        // the parts of each stay together
        let double = vec![part(&[4, 2, 1]), part(&[2, 2, 1, 1]), part(&[1, 1])];
        let sheets = split(&[double.clone(), double], UPRIGHT);
        assert_eq!(
            new_sheets(&sheets),
            [false, false, false, true, false, false]
        );
    }

    #[test]
    fn the_match_for_third_place_needs_room_below_a_short_column() {
        let sheets = split(&[vec![knockout(4)]], UPRIGHT);
        let [piece] = &sheets.pieces[..] else {
            panic!("it fits a sheet: {sheets:?}");
        };
        // from three quarters of two rows
        assert!((piece.below - 87.5).abs() < 0.01, "{}", piece.below);
        assert!((piece.height - (80.0 + 134.0 + 87.5)).abs() < 0.01);

        assert_eq!(split(&[vec![knockout(32)]], UPRIGHT).pieces[0].below, 0.0);
    }

    #[test]
    fn a_column_of_no_power_of_two_is_split_without_leaving_any_out() {
        let sheets = split(&[vec![part(&[24, 12, 6])]], UPRIGHT);

        let expected: Vec<_> = (1..=3).map(|number| (vec![8, 4, 2], number, 3)).collect();
        assert_eq!(shown(&sheets), expected);
    }

    #[test]
    fn a_pairing_larger_than_the_paper_still_gets_a_sheet() {
        let mut huge = part(&[2, 1]);
        huge.columns[0].row = 5000.0;
        huge.columns[0].width = 5000.0;

        let sheets = split(&[vec![huge]], UPRIGHT);

        assert_eq!(
            shown(&sheets),
            [(vec![1], 1, 2), (vec![1], 2, 2), (vec![1], 1, 1)]
        );
    }

    #[test]
    fn nothing_takes_no_sheet() {
        assert_eq!(split(&[], UPRIGHT).pieces, []);
    }
}
