# The plugins and metrics of tournament-engine in English: nothing but where a screen says it
# otherwise, since the English of each is what its code says. A message here replaces it, see
# `PluginText` and `MetricText` in `src/i18n.rs` for the keys.

## The fields of a phase itself, which are no plugin's

# the code's "ranked by" is what the CLI asks, followed by "then" for each further criterion; as
# the heading of a list, it read as half a sentence
phase =
    .field-ranking = order of the standings

## Metrics

# the headers of the standings, abbreviated as chess does, so that the columns of numbers stay
# narrow; the toggletip of the header says the whole name
metric-tournament_engine-buchholz =
    .column = Bh
metric-tournament_engine-buchholz_of_buchholz =
    .column = BhBh
metric-tournament_engine-sonneborn_berger =
    .column = SB
metric-tournament_engine-progressive_scores =
    .column = PS
metric-tournament_engine-rounds_won =
    .column = WIN
metric-tournament_engine-matches_as_side_b =
    .column = BPG

## Criteria

# the headers of their columns of their own, abbreviated as those of their metrics are
plugin-tournament_engine-more_buchholz =
    .column-cut = Bh C{ $lowest }
    .column-median = Bh M{ $lowest }
    .column-left-out = Bh −{ $lowest }/−{ $highest }
plugin-tournament_engine-more_sonneborn_berger =
    .column-cut = SB C{ $lowest }
    .column-median = SB M{ $lowest }
    .column-left-out = SB −{ $lowest }/−{ $highest }
plugin-tournament_engine-more_progressive_scores =
    .column-cut = PS C{ $first }
plugin-tournament_engine-more_rounds_won =
    .column-played = WON
plugin-tournament_engine-more_wins_as_side_b =
    .column-won = BWG
plugin-tournament_engine-more_koya_points =
    .column-koya = { $limit ->
        [50] KS
       *[other] KS L{ $limit }
    }
plugin-tournament_engine-higher_average_buchholz_of_opponents =
    .column-average = AOB
plugin-tournament_engine-more_rounds_elected_to_play =
    .column-elected = REP
