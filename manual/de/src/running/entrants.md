# Teilnehmer und Wertungszahlen

## Teilnehmer hinzufügen

Unter „Teilnehmer“ einen Namen tippen und hinzufügen, oder eine Liste mit einem
Namen pro Zeile einfügen, z. B. aus einer Tabellenkalkulation kopiert. Von einer
Liste werden die Zeilen, die nicht hinzugefügt werden können, mit Grund
aufgezählt (z. B. ein doppelter Name); die anderen werden hinzugefügt.

Namen sind das, was Tournamo anzeigt; sie werden neben dem Turnier gespeichert,
nicht in seinem Verlauf, und lassen sich daher jederzeit berichtigen, auch nach
dem Start.

## Wertungszahlen

Eine Wertungszahl sagt, wie stark jemand ist: irgendeine Zahl, bei der mehr
besser ist, z. B. eine Elo-Zahl. „Wertungszahlen“ über den Teilnehmern
einschalten, um sie einzutragen, oder sie hinter den Namen tippen, getrennt durch
`;` oder einen Tabulator: `Alice;1500`. Zahlen werden geschrieben, wie deine
Sprache sie schreibt (`1.800,5` im Deutschen, `1,800.5` im Englischen).

Wertungszahlen zählen beim Start: Er ordnet die *Anmeldung* (die Liste aller
Eingetragenen) nach Wertungszahl, die Besten zuerst. Teilnehmer mit gleicher
Wertungszahl und die ohne eine (nach allen mit einer) ordnet das Los. Mit dieser
Reihenfolge arbeiten die Phasen:

- ein K.-o.-System aus der Anmeldung setzt seinen Turnierbaum danach, sodass die
  Besten so spät wie möglich aufeinandertreffen;
- Gruppen werden daraus verteilt, z. B. hin und zurück, sodass die Besten in
  verschiedene Gruppen kommen (siehe
  [Gruppen, Auslosung und Setzung](../reference/groups.md));
- eine Phase kann nur einige Plätze davon nehmen, z. B. die besten acht direkt in
  die Hauptphase, die übrigen in eine Qualifikation.

Ohne Wertungszahlen ordnet das Los alle. Nach dem Start ändern Wertungszahlen
nichts mehr, außer wo ein [Nachzügler](late-entrants.md) eingereiht wird.

## Nach dem Start

Mit dem Start stehen die Teilnehmer fest. Wer geht, wird
[zurückgezogen](withdrawals.md), wer Runden verpasst, wird als
[abwesend](absences.md) eingetragen, und wer zu spät kommt, kommt als
[Nachzügler](late-entrants.md) dazu, wo das Format das zulässt.
