# Tournaments of Gacrux

Tournaments of the tests of Gacrux, FIDE's checker of pairings and tie-breaks
(<https://github.com/OttoMilvang/TieBreakServer>, `tests/fixtures/` at commit
`49b01e67ccb2f94945fa97b97ade66a35584b341`), as they are, under the licence in `LICENSE`, each with
the values of its tie-breaks under FIDE's regulations in force since 1 March 2026 (C.07), as
Gacrux gives them:

- `held_swiss_5.trf`: the Swiss tournament of five rounds of IA Mario Held's *Exercises in
  Tie-Breaking* (C.07-2023), with half-point and zero-point byes, pairing-allocated byes and
  forfeits. `held_swiss_5.2026-03-01.txt` is what `tiebreakchecker.py` of that commit (Python 3,
  `networkx`) writes for it, the suffix `/V2` (the rules of 2026, which the date of the tournament
  would not select) dropped from its header:

  ```sh
  python gacrux/tiebreakchecker.py -i held_swiss_5.trf -dT -t PTS WIN WON BWG BPG VUR DE PS PS/C1 \
      KS BH/V2 BH/C1/V2 BH/C2/V2 BH/M1/V2 BH/M2/V2 AOB/V2 FB/V2 SB/V2 SB/C1/V2 SB/C2/V2 SB/M1/V2 \
      SB/M2/V2
  ```

- `swiss_with_many_unplayed_rounds.trf`: seven rounds of fifteen players with every kind of round
  not played; `swiss_with_many_unplayed_rounds.2026-03-01.all.txt` is Gacrux's own table of its
  values under the rules of 2026.

- `held_swiss_9.trf`: the Swiss tournament of nine rounds of the same exercises, of its exercise
  in direct encounter.

- `held_round_robin.trf`: the round robin of six players of the same exercises, of its exercise in
  direct encounter with a forfeit (exercise 26), which Gacrux counts as played, as FIDE does where
  the pairings are given in advance.

Each tournament also has a table `<tournament>.pts-de.2026-03-01.txt`, its players ranked by the
points and then by direct encounter, written by `tiebreakchecker.py` as above with
`-t PTS DE`: its column `Rank` is what is compared.

`held_swiss_5.rep.2026-03-01.txt` and `swiss_with_many_unplayed_rounds.rep.2026-03-01.txt` are
written the same way with `-t PTS REP`, for the rounds elected to play, and
`held_swiss_5.pts-tpn.2026-03-01.txt` with `-t PTS TPN`, its players ranked by the points and then
by the starting number.

Each table has a row per player, by starting number, and a column per tie-break, by FIDE's acronym,
separated by tabs. The files of TRF end their lines as Gacrux has them: CR LF, but LF in `held_swiss_9.trf` and
`held_round_robin.trf`.
