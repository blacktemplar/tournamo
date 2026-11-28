//! The TRF layer: a file as its lines, parsed and written in their columns.

use std::fmt::Write as _;

use thiserror::Error;

use crate::Score;

/// The codes of the header lines of TRF16 a [`Header`] may have.
pub mod codes {
    pub const TOURNAMENT_NAME: &str = "012";
    pub const CITY: &str = "022";
    pub const FEDERATION: &str = "032";
    pub const START_DATE: &str = "042";
    pub const END_DATE: &str = "052";
    pub const NUMBER_OF_PLAYERS: &str = "062";
    pub const NUMBER_OF_RATED_PLAYERS: &str = "072";
    pub const NUMBER_OF_TEAMS: &str = "082";
    pub const TYPE_OF_TOURNAMENT: &str = "092";
    pub const CHIEF_ARBITER: &str = "102";
    pub const DEPUTY_CHIEF_ARBITER: &str = "112";
    pub const RATE_OF_PLAY: &str = "122";
    pub const DATES_OF_ROUNDS: &str = "132";
}

/// A TRF file: its lines, in order.
///
/// [`parse`](Self::parse) then [`write`](Self::write) gives a file that parses into the same lines;
/// a file written by `write` is written again byte for byte.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrfFile {
    pub lines: Vec<Line>,
}

/// A line of a [`TrfFile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// `001`: a player and the rounds they played.
    Player(TrfPlayer),
    /// `XXR` or `142`: how many rounds the tournament has.
    TotalRounds { code: RoundsCode, rounds: u32 },
    /// `XXC`: options of the pairing program, each a word, such as `white1` (the top player of the
    /// first round plays white), `black1` or `rank` (pair by rank, not by starting number).
    Configuration(Vec<String>),
    /// `BBW`, `BBD`, `BBL`, `BBZ`, `BBF` or `BBU` (bbpPairings' extension): the points of a kind of
    /// result.
    PointValue { kind: PointKind, points: Score },
    /// `162` (TRF-2026): the points of kinds of results, each a letter (`W`, `D`, `L`, `Z` or `A`,
    /// `P`, ...) with its points.
    PointSystem(Vec<(char, Score)>),
    /// A line of a code of three characters and a text, such as the name of the tournament, see
    /// [`codes`].
    Header(Header),
    /// Any other line, such as an empty one, as it was.
    Other(String),
}

/// Which code a line of [`Line::TotalRounds`] has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundsCode {
    /// `XXR`, the extension of JaVaFo and bbpPairings.
    Xxr,
    /// `142`, of TRF-2026.
    Trf2026,
}

impl RoundsCode {
    fn code(self) -> &'static str {
        match self {
            RoundsCode::Xxr => "XXR",
            RoundsCode::Trf2026 => "142",
        }
    }
}

/// The kind of result whose points a [`Line::PointValue`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointKind {
    /// `BBW`: a win, also by forfeit, and a full-point bye.
    Win,
    /// `BBD`: a draw, and a half-point bye.
    Draw,
    /// `BBL`: a game lost when played.
    Loss,
    /// `BBZ`: a zero-point bye, and a round not paired.
    ZeroPointBye,
    /// `BBF`: a game lost by forfeit.
    ForfeitLoss,
    /// `BBU`: a pairing-allocated bye.
    PairingAllocatedBye,
}

impl PointKind {
    const ALL: [PointKind; 6] = [
        PointKind::Win,
        PointKind::Draw,
        PointKind::Loss,
        PointKind::ZeroPointBye,
        PointKind::ForfeitLoss,
        PointKind::PairingAllocatedBye,
    ];

    fn code(self) -> &'static str {
        match self {
            PointKind::Win => "BBW",
            PointKind::Draw => "BBD",
            PointKind::Loss => "BBL",
            PointKind::ZeroPointBye => "BBZ",
            PointKind::ForfeitLoss => "BBF",
            PointKind::PairingAllocatedBye => "BBU",
        }
    }
}

/// A line of a code and a text: the code, three characters, and the text after the space after
/// it, without trailing whitespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub code: String,
    pub text: String,
}

/// A player line (`001`): who the player is and what they played in each round, each field as its
/// columns hold it, trimmed, a field left blank empty or `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrfPlayer {
    /// The starting number, columns 5-8.
    pub number: u16,
    /// Column 10, `m` or `w`.
    pub sex: Option<char>,
    /// Columns 11-13, e.g. `GM`.
    pub title: String,
    /// Columns 15-47, `Lastname, Firstname`.
    pub name: String,
    /// Columns 49-52.
    pub rating: Option<u16>,
    /// Columns 54-56.
    pub federation: String,
    /// Columns 58-68.
    pub fide_id: String,
    /// Columns 70-79, `YYYY/MM/DD`.
    pub birth_date: String,
    /// The points as the file states them, columns 81-84.
    pub points: Option<Score>,
    /// The rank, columns 86-89.
    pub rank: Option<u16>,
    /// The rounds, from the first, each in ten columns from column 92. None ends blank.
    pub rounds: Vec<TrfRound>,
}

/// What a player played in a round: the opponent's starting number (columns 1-4 of the round,
/// `0000` or blank for none), the colour (column 6, `w`, `b`, or `-` or blank for none) and the
/// result (column 8, blank for none). All three `None` is a blank round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrfRound {
    pub opponent: Option<u16>,
    pub colour: Option<Colour>,
    pub result: Option<ResultCode>,
}

impl TrfRound {
    /// Whether the round is blank: no opponent, colour or result.
    pub fn is_blank(&self) -> bool {
        *self == Self::default()
    }
}

/// A colour of the pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Colour {
    White,
    Black,
}

impl Colour {
    pub fn opposite(self) -> Self {
        match self {
            Colour::White => Colour::Black,
            Colour::Black => Colour::White,
        }
    }
}

/// The result of a player in a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResultCode {
    /// `1`
    Win,
    /// `=`
    Draw,
    /// `0`
    Loss,
    /// `+`: a win by forfeit.
    ForfeitWin,
    /// `-`: a loss by forfeit.
    ForfeitLoss,
    /// `W`: a win of a game not rated, e.g. one that lasted less than a move.
    UnratedWin,
    /// `D`: a draw of a game not rated.
    UnratedDraw,
    /// `L`: a loss of a game not rated.
    UnratedLoss,
    /// `H`: a half-point bye.
    HalfPointBye,
    /// `F`: a full-point bye.
    FullPointBye,
    /// `U`: a pairing-allocated bye, given when the number of players to pair is odd.
    PairingAllocatedBye,
    /// `Z`: a zero-point bye.
    ZeroPointBye,
}

impl ResultCode {
    const ALL: [ResultCode; 12] = [
        ResultCode::Win,
        ResultCode::Draw,
        ResultCode::Loss,
        ResultCode::ForfeitWin,
        ResultCode::ForfeitLoss,
        ResultCode::UnratedWin,
        ResultCode::UnratedDraw,
        ResultCode::UnratedLoss,
        ResultCode::HalfPointBye,
        ResultCode::FullPointBye,
        ResultCode::PairingAllocatedBye,
        ResultCode::ZeroPointBye,
    ];

    /// Its character in the file.
    pub fn code(self) -> char {
        match self {
            ResultCode::Win => '1',
            ResultCode::Draw => '=',
            ResultCode::Loss => '0',
            ResultCode::ForfeitWin => '+',
            ResultCode::ForfeitLoss => '-',
            ResultCode::UnratedWin => 'W',
            ResultCode::UnratedDraw => 'D',
            ResultCode::UnratedLoss => 'L',
            ResultCode::HalfPointBye => 'H',
            ResultCode::FullPointBye => 'F',
            ResultCode::PairingAllocatedBye => 'U',
            ResultCode::ZeroPointBye => 'Z',
        }
    }

    /// The result of `code`, in either case.
    pub fn from_code(code: char) -> Option<Self> {
        let code = code.to_ascii_uppercase();
        Self::ALL.into_iter().find(|result| result.code() == code)
    }
}

/// Why a file does not parse: the line (counted from 1) and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("line {line}: {kind}")]
pub struct ParseError {
    pub line: usize,
    pub kind: ParseErrorKind,
}

/// What is wrong with a line of a file, see [`ParseError`]. Columns are counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseErrorKind {
    #[error("{}: `{text}` is no {what}", columns_text(*.columns))]
    Invalid {
        columns: (usize, usize),
        what: &'static str,
        text: String,
    },
    #[error("column {column}: `{text}` is outside every field")]
    OutsideFields { column: usize, text: String },
    #[error("`{0}` is no number of rounds")]
    InvalidRounds(String),
    #[error("`{0}` are no points")]
    InvalidPoints(String),
    #[error("`{0}` is no kind of result with its points")]
    InvalidPointSystem(String),
}

fn columns_text((start, end): (usize, usize)) -> String {
    if start == end {
        format!("column {start}")
    } else {
        format!("columns {start}-{end}")
    }
}

/// Why a file cannot be written: a field whose value does not fit its columns.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WriteError {
    #[error("the {field} of player {number}, `{value}`, does not fit its columns")]
    DoesNotFit {
        number: u16,
        field: &'static str,
        value: String,
    },
    #[error("{0} points cannot be written with one decimal in four columns")]
    Points(Score),
    #[error("a line of the file holds a line break")]
    LineBreak,
}

impl TrfFile {
    /// Parses `text`, whose lines end in CR, LF or both. It tolerates trailing whitespace, short
    /// player lines and blank fields.
    ///
    /// # Errors
    /// If a line of a known code holds something its fields cannot, such as a starting number
    /// that is no number or text between the columns of a player line.
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut lines = Vec::new();
        let mut rest = text;
        let mut number = 0;
        while !rest.is_empty() {
            let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
            let line = &rest[..end];
            rest = &rest[end..];
            rest = rest
                .strip_prefix("\r\n")
                .or_else(|| rest.strip_prefix(['\r', '\n']))
                .unwrap_or(rest);
            number += 1;
            lines.push(parse_line(line).map_err(|kind| ParseError { line: number, kind })?);
        }
        Ok(Self { lines })
    }

    /// The file as text, each line in its columns, without trailing whitespace and ending in a CR
    /// as TRF16 asks.
    ///
    /// # Errors
    /// If a value does not fit its columns, such as a name longer than 33 characters, or points
    /// above 99.9.
    pub fn write(&self) -> Result<String, WriteError> {
        let mut text = String::new();
        for line in &self.lines {
            let written = write_line(line)?;
            if written.contains(['\r', '\n']) {
                return Err(WriteError::LineBreak);
            }
            text.push_str(written.trim_end());
            text.push('\r');
        }
        Ok(text)
    }

    /// The player lines, in order.
    pub fn players(&self) -> impl Iterator<Item = &TrfPlayer> {
        self.lines.iter().filter_map(|line| match line {
            Line::Player(player) => Some(player),
            _ => None,
        })
    }

    /// The text of the first header line of `code`, see [`codes`].
    pub fn header(&self, code: &str) -> Option<&str> {
        self.lines.iter().find_map(|line| match line {
            Line::Header(header) if header.code == code => Some(header.text.as_str()),
            _ => None,
        })
    }
}

// Where the fields of a player line are, by character from 0: start and end (exclusive).
const NUMBER: (usize, usize) = (4, 8);
const SEX: (usize, usize) = (9, 10);
const TITLE: (usize, usize) = (10, 13);
const NAME: (usize, usize) = (14, 47);
const RATING: (usize, usize) = (48, 52);
const FEDERATION: (usize, usize) = (53, 56);
const FIDE_ID: (usize, usize) = (57, 68);
const BIRTH_DATE: (usize, usize) = (69, 79);
const POINTS: (usize, usize) = (80, 84);
const RANK: (usize, usize) = (85, 89);
const FIELDS: [(usize, usize); 10] = [
    NUMBER, SEX, TITLE, NAME, RATING, FEDERATION, FIDE_ID, BIRTH_DATE, POINTS, RANK,
];
/// Where the first round starts; each takes [`ROUND_WIDTH`] characters.
const FIRST_ROUND: usize = 91;
const ROUND_WIDTH: usize = 10;
// within a round
const OPPONENT: (usize, usize) = (0, 4);
const COLOUR: usize = 5;
const RESULT: usize = 7;

fn parse_line(line: &str) -> Result<Line, ParseErrorKind> {
    let code = line.get(..3).unwrap_or("");
    let text = || line.get(3..).unwrap_or("").trim();
    Ok(match code {
        "001" => Line::Player(parse_player(line)?),
        "XXR" | "142" => Line::TotalRounds {
            code: if code == "XXR" {
                RoundsCode::Xxr
            } else {
                RoundsCode::Trf2026
            },
            rounds: text()
                .parse()
                .map_err(|_| ParseErrorKind::InvalidRounds(text().to_owned()))?,
        },
        "XXC" => Line::Configuration(text().split_whitespace().map(str::to_owned).collect()),
        "162" => Line::PointSystem(parse_point_system(text())?),
        _ => match PointKind::ALL.into_iter().find(|kind| kind.code() == code) {
            Some(kind) => Line::PointValue {
                kind,
                points: parse_points(text())?,
            },
            None => match line.chars().nth(3) {
                Some(' ') | None
                    if code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_alphanumeric()) =>
                {
                    Line::Header(Header {
                        code: code.to_owned(),
                        text: line[3..]
                            .strip_prefix(' ')
                            .unwrap_or("")
                            .trim_end()
                            .to_owned(),
                    })
                }
                _ => Line::Other(line.trim_end().to_owned()),
            },
        },
    })
}

fn parse_points(text: &str) -> Result<Score, ParseErrorKind> {
    text.parse()
        .map_err(|_| ParseErrorKind::InvalidPoints(text.to_owned()))
}

/// The entries of a `162` line: a letter, then its points, attached or after a space.
fn parse_point_system(text: &str) -> Result<Vec<(char, Score)>, ParseErrorKind> {
    let invalid = || ParseErrorKind::InvalidPointSystem(text.to_owned());
    let mut entries = Vec::new();
    let mut words = text.split_whitespace();
    while let Some(word) = words.next() {
        let mut chars = word.chars();
        let kind = chars
            .next()
            .filter(char::is_ascii_alphabetic)
            .ok_or_else(invalid)?;
        let points = match chars.as_str() {
            "" => words.next().ok_or_else(invalid)?,
            points => points,
        };
        entries.push((kind, points.parse().map_err(|_| invalid())?));
    }
    Ok(entries)
}

fn parse_player(line: &str) -> Result<TrfPlayer, ParseErrorKind> {
    let chars: Vec<char> = line.chars().collect();
    let field = |(start, end): (usize, usize)| -> String {
        chars
            .get(start.min(chars.len())..end.min(chars.len()))
            .unwrap_or_default()
            .iter()
            .collect::<String>()
            .trim()
            .to_owned()
    };
    let invalid = |columns: (usize, usize), what| ParseErrorKind::Invalid {
        columns: (columns.0 + 1, columns.1),
        what,
        text: field(columns),
    };
    let number = |columns, what| -> Result<Option<u16>, ParseErrorKind> {
        let text = field(columns);
        if text.is_empty() {
            return Ok(None);
        }
        text.parse().map(Some).map_err(|_| invalid(columns, what))
    };
    // the characters between the fields, up to the first round, are blank
    let mut gap_start = 3;
    for (start, end) in FIELDS.into_iter().chain([(FIRST_ROUND, FIRST_ROUND)]) {
        outside_fields(&chars, gap_start, start)?;
        gap_start = end;
    }

    let mut rounds = Vec::new();
    let mut start = FIRST_ROUND;
    while start < chars.len() {
        let at = |offset: usize| (start + offset, start + offset + 1);
        let opponent = match number((start + OPPONENT.0, start + OPPONENT.1), "starting number")? {
            Some(0) | None => None,
            Some(number) => Some(number),
        };
        let colour = match field(at(COLOUR)).as_str() {
            "w" | "W" => Some(Colour::White),
            "b" | "B" => Some(Colour::Black),
            "-" | "" => None,
            _ => return Err(invalid(at(COLOUR), "colour")),
        };
        let result = match field(at(RESULT)).chars().next() {
            None => None,
            Some(code) => {
                Some(ResultCode::from_code(code).ok_or_else(|| invalid(at(RESULT), "result"))?)
            }
        };
        outside_fields(&chars, start + OPPONENT.1, start + COLOUR)?;
        outside_fields(&chars, start + COLOUR + 1, start + RESULT)?;
        outside_fields(&chars, start + RESULT + 1, start + ROUND_WIDTH)?;
        rounds.push(TrfRound {
            opponent,
            colour,
            result,
        });
        start += ROUND_WIDTH;
    }
    while rounds.last().is_some_and(TrfRound::is_blank) {
        rounds.pop();
    }

    let sex = field(SEX).chars().next();
    let points = match field(POINTS).as_str() {
        "" => None,
        text => Some(text.parse().map_err(|_| invalid(POINTS, "points"))?),
    };
    Ok(TrfPlayer {
        number: number(NUMBER, "starting number")?
            .ok_or_else(|| invalid(NUMBER, "starting number"))?,
        sex,
        title: field(TITLE),
        name: field(NAME),
        rating: number(RATING, "rating")?,
        federation: field(FEDERATION),
        fide_id: field(FIDE_ID),
        birth_date: field(BIRTH_DATE),
        points,
        rank: number(RANK, "rank")?,
        rounds,
    })
}

/// Fails if a character from `start` to `end` is not whitespace.
fn outside_fields(chars: &[char], start: usize, end: usize) -> Result<(), ParseErrorKind> {
    let gap = chars
        .get(start.min(chars.len())..end.min(chars.len()))
        .unwrap_or_default();
    match gap.iter().position(|char| !char.is_whitespace()) {
        Some(at) => Err(ParseErrorKind::OutsideFields {
            column: start + at + 1,
            text: gap.iter().collect::<String>().trim().to_owned(),
        }),
        None => Ok(()),
    }
}

fn write_line(line: &Line) -> Result<String, WriteError> {
    Ok(match line {
        Line::Player(player) => write_player(player)?,
        Line::TotalRounds { code, rounds } => format!("{} {rounds}", code.code()),
        Line::Configuration(words) => format!("XXC {}", words.join(" ")),
        Line::PointValue { kind, points } => format!("{} {}", kind.code(), self::points(*points)?),
        Line::PointSystem(entries) => {
            // as bbpPairings writes it: each entry in nine columns from column 6
            let mut text = String::from("162  ");
            for (kind, points) in entries {
                write!(text, "{kind}{}    ", self::points(*points)?).unwrap();
            }
            text
        }
        Line::Header(header) => format!("{} {}", header.code, header.text),
        Line::Other(text) => text.clone(),
    })
}

fn write_player(player: &TrfPlayer) -> Result<String, WriteError> {
    let fit = |field: &'static str, value: &str, (start, end): (usize, usize)| {
        if value.chars().count() <= end - start {
            Ok(())
        } else {
            Err(WriteError::DoesNotFit {
                number: player.number,
                field,
                value: value.to_owned(),
            })
        }
    };
    let number = player.number.to_string();
    let sex = player.sex.map(String::from).unwrap_or_default();
    let rating = player
        .rating
        .map(|rating| rating.to_string())
        .unwrap_or_default();
    let rank = player.rank.map(|rank| rank.to_string()).unwrap_or_default();
    let points = match player.points {
        Some(points) => self::points(points)?,
        None => String::new(),
    };
    fit("starting number", &number, NUMBER)?;
    fit("sex", &sex, SEX)?;
    fit("title", &player.title, TITLE)?;
    fit("name", &player.name, NAME)?;
    fit("rating", &rating, RATING)?;
    fit("federation", &player.federation, FEDERATION)?;
    fit("FIDE id", &player.fide_id, FIDE_ID)?;
    fit("birth date", &player.birth_date, BIRTH_DATE)?;
    fit("rank", &rank, RANK)?;
    let mut text = format!(
        "001 {number:>4} {sex:1}{title:>3} {name:<33} {rating:>4} {federation:<3} {fide_id:>11} \
         {birth_date:<10} {points:>4} {rank:>4}  ",
        title = player.title,
        name = player.name,
        federation = player.federation,
        fide_id = player.fide_id,
        birth_date = player.birth_date,
    );
    for round in &player.rounds {
        if round.is_blank() {
            text.push_str(&" ".repeat(ROUND_WIDTH));
            continue;
        }
        let opponent = match round.opponent {
            Some(opponent) => opponent.to_string(),
            None => "0000".to_owned(),
        };
        fit("opponent", &opponent, OPPONENT)?;
        let colour = match round.colour {
            Some(Colour::White) => 'w',
            Some(Colour::Black) => 'b',
            None => '-',
        };
        let result = round.result.map_or(' ', ResultCode::code);
        write!(text, "{opponent:>4} {colour} {result}  ").unwrap();
    }
    Ok(text)
}

/// `points` as TRF writes them: with one decimal, in four columns.
fn points(points: Score) -> Result<String, WriteError> {
    let tenths = points.get() * 10.0;
    // a score of one decimal is that decimal's nearest `f64`, not exactly so many tenths
    if (tenths - tenths.round()).abs() < 1e-6 && (0.0..999.5).contains(&tenths) {
        Ok(format!("{:>4.1}", points.get()))
    } else {
        Err(WriteError::Points(points))
    }
}
