"""Writes the static mock-ups of the UX revamp into mockups/*.html (not the app)."""

from pathlib import Path

OUT = Path(__file__).parent / "mockups"

ICONS = {
    "back": '<path d="M15 18l-6-6 6-6"/>',
    "undo": '<path d="M9 14L4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 010 11H11"/>',
    "redo": '<path d="M15 14l5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 000 11H13"/>',
    "home": '<path d="M3 10l9-7 9 7v10a1 1 0 01-1 1h-5v-6H9v6H4a1 1 0 01-1-1z"/>',
    "users": '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0113 0"/><path d="M16 4.5a3.5 3.5 0 010 7"/><path d="M18 14a6 6 0 013.5 6"/>',
    "trophy": '<path d="M8 21h8M12 17v4M7 4h10v5a5 5 0 01-10 0z"/><path d="M7 6H4a3 3 0 003 4M17 6h3a3 3 0 01-3 4"/>',
    "plus": '<path d="M12 5v14M5 12h14"/>',
    "screen": '<rect x="3" y="4" width="18" height="12" rx="1.5"/><path d="M8 20h8M12 16v4"/>',
    "export": '<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>',
    "list": '<path d="M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01"/>',
    "table": '<rect x="3" y="4" width="18" height="16" rx="1.5"/><path d="M3 10h18M9 10v10"/>',
    "bracket": '<path d="M4 5h5v6h5M4 19h5v-6M14 11h6"/>',
    "gear": '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 00.3 1.8l.1.1a2 2 0 11-2.8 2.8l-.1-.1a1.7 1.7 0 00-1.8-.3 1.7 1.7 0 00-1 1.5V21a2 2 0 01-4 0v-.1a1.7 1.7 0 00-1.1-1.5 1.7 1.7 0 00-1.8.3l-.1.1a2 2 0 11-2.8-2.8l.1-.1a1.7 1.7 0 00.3-1.8 1.7 1.7 0 00-1.5-1H3a2 2 0 010-4h.1a1.7 1.7 0 001.5-1.1 1.7 1.7 0 00-.3-1.8l-.1-.1a2 2 0 112.8-2.8l.1.1a1.7 1.7 0 001.8.3H9a1.7 1.7 0 001-1.5V3a2 2 0 014 0v.1a1.7 1.7 0 001 1.5 1.7 1.7 0 001.8-.3l.1-.1a2 2 0 112.8 2.8l-.1.1a1.7 1.7 0 00-.3 1.8V9a1.7 1.7 0 001.5 1H21a2 2 0 010 4h-.1a1.7 1.7 0 00-1.5 1z"/>',
    "pencil": '<path d="M16.5 3.5a2.1 2.1 0 013 3L7 19l-4 1 1-4z"/>',
    "more": '<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',
    "chev": '<path d="M6 9l6 6 6-6"/>',
    "left": '<path d="M15 18l-6-6 6-6"/>',
    "right": '<path d="M9 18l6-6-6-6"/>',
    "check": '<path d="M5 12l5 5 9-11"/>',
    "keyboard": '<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>',
    "share": '<circle cx="18" cy="5" r="2.5"/><circle cx="6" cy="12" r="2.5"/><circle cx="18" cy="19" r="2.5"/><path d="M8.2 10.8l7.6-4.4M8.2 13.2l7.6 4.4"/>',
    "clock": '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    "menu": '<path d="M4 6h16M4 12h16M4 18h16"/>',
    "swap": '<path d="M7 4l-3 3 3 3M4 7h13M17 20l3-3-3-3M20 17H7"/>',
    "court": '<rect x="3" y="5" width="18" height="14" rx="1"/><path d="M12 5v14M3 12h18"/>',
    "filter": '<path d="M4 5h16l-6 8v5l-4 2v-7z"/>',
    "user": '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0116 0"/>',
}


def icon(name: str) -> str:
    return f'<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">{ICONS[name]}</svg>'


NAMES = [
    "Alice Huber", "Bob Mayer", "Carol Schmid", "Dave Müller", "Erin Berger", "Frank Schwarz",
    "Grace Moser", "Heidi Fischer", "Ivan Wagner", "Judy Leitner", "Mallory Weber", "Niaj Steiner",
    "Olivia Eder", "Peggy Gruber", "Rupert Hofer", "Sybil Winkler", "Trent Pichler", "Uma Fuchs",
    "Victor Huber", "Walter Mayer", "Xavier Schmid", "Yasmin Müller", "Zoe Berger",
    "Aaron Schwarz", "Beatrix Moser", "Cedric Fischer", "Daphne Wagner", "Elias Leitner",
    "Fiona Weber", "Gustav Steiner", "Hannah Eder", "Isidor Gruber", "Jasmin Hofer",
    "Konrad Winkler", "Leonie Pichler", "Maximilian Fuchs", "Nora Huber", "Oskar Mayer",
    "Paula Schmid", "Quentin Müller",
]


def page(title: str, body: str, *, dark: bool = False, extra_css: str = "") -> str:
    html_class = ' class="dark"' if dark else ""
    return f"""<!doctype html>
<html lang="en"{html_class}>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · Tournamo mock-up</title>
<link rel="stylesheet" href="mock.css">
<style>{extra_css}</style>
</head>
<body>
{body}
</body>
</html>
"""


def sidebar(current: str, *, started: bool = True, swiss: bool = False) -> str:
    def item(key, label, ico, meta=""):
        cur = ' aria-current="page"' if key == current else ""
        meta_html = f'<span class="meta">{meta}</span>' if meta else ""
        return f'<a class="nav-item" href="#"{cur}>{ico}{label}{meta_html}</a>'

    def phase(key, label, state, meta):
        mark = {
            "live": '<span class="state"><span class="live"></span></span>',
            "wait": '<span class="state"><span class="ring"></span></span>',
            "done": f'<span class="state" style="color:var(--accent)">{icon("check")}</span>',
        }[state]
        cur = ' aria-current="page"' if key == current else ""
        return f'<a class="nav-item" href="#"{cur}>{mark}{label}<span class="meta">{meta}</span></a>'

    if swiss:
        phases = phase("swiss", "Swiss system", "live", "Round 4/7")
    elif started:
        phases = (
            phase("groups", "Group phase", "live", "Round 3/3")
            + phase("ko", "Knockout", "wait", "waits")
        )
    else:
        phases = phase("groups", "Group phase", "wait", "8 groups") + phase(
            "ko", "Knockout", "wait", "best 16"
        )
    return f"""<nav class="sidebar" aria-label="Competition">
  <a class="back" href="#">{icon("back")} All competitions</a>
  <div class="competition"><h1>{"City Open" if swiss else "Regional Cup"}</h1>
    <div class="small muted">{("40" if swiss else "32") + (" entrants · started" if started else " entrants · setting up")}</div></div>
  {item("overview", "Overview", icon("home"))}
  {item("entrants", "Entrants", icon("users"), "40" if swiss else "32")}
  <div class="nav-label">Phases</div>
  {phases}
  <a class="nav-item add" href="#">{icon("plus")} Add phase</a>
  <div class="nav-label">Results</div>
  {item("ranking", "Ranking", icon("trophy"))}
  <div class="bottom">
    <a class="nav-item" href="#">{icon("screen")} Display for players</a>
    <a class="nav-item" href="#">{icon("export")} Export</a>
  </div>
</nav>"""


def topbar(title: str, sub: str = "") -> str:
    sub_html = f'<span class="muted">{sub}</span>' if sub else ""
    return f"""<header class="topbar">
  <div class="title"><h2>{title}</h2>{sub_html}</div>
  <div class="actions">
    <span class="btn quiet">{icon("undo")} Undo</span>
    <span class="btn quiet">{icon("redo")} Redo</span>
  </div>
</header>"""


# ---------------------------------------------------------------- overview


def overview_desktop() -> str:
    body = f"""<div class="app">
{sidebar("overview")}
<div class="content">
{topbar("Overview")}
<main class="page" style="display:grid;gap:var(--s5);max-width:80rem">
  <section class="card" style="display:grid;gap:var(--s4)">
    <div class="card-head" style="margin:0">
      <div>
        <div style="display:flex;gap:var(--s2);align-items:center"><span class="chip live"><span class="dot"></span>Running</span><h2>Group phase</h2></div>
        <div class="muted small">8 groups of 4 · round robin · places 1–2 go on to Knockout</div>
      </div>
      <span class="btn primary lg">{icon("list")} Enter results</span>
    </div>
    <div style="display:grid;grid-template-columns:repeat(4,1fr);gap:var(--s4)">
      <div><div class="xs muted">Round</div><div style="font-size:var(--fs-xl);font-weight:700">3 <span class="muted" style="font-size:var(--fs-md)">of 3</span></div></div>
      <div><div class="xs muted">Matches open</div><div style="font-size:var(--fs-xl);font-weight:700">7 <span class="muted" style="font-size:var(--fs-md)">of 48</span></div></div>
      <div><div class="xs muted">Playable now</div><div style="font-size:var(--fs-xl);font-weight:700">7</div></div>
      <div><div class="xs muted">Groups finished</div><div style="font-size:var(--fs-xl);font-weight:700">3 <span class="muted" style="font-size:var(--fs-md)">of 8</span></div></div>
    </div>
    <div class="progress"><span style="width:85%"></span></div>
    <div style="display:grid;grid-template-columns:repeat(8,1fr);gap:var(--s2)">
      {"".join(f'<div class="small" style="padding:var(--s2);border-radius:var(--radius);background:{"var(--live-subtle)" if g in "ABC" else "var(--hover)"};text-align:center"><b>{g}</b><div class="xs muted">{"done" if g in "ABC" else ("2 open" if g in "DE" else "1 open")}</div></div>' for g in "ABCDEFGH")}
    </div>
  </section>

  <div style="display:grid;grid-template-columns:minmax(0,3fr) minmax(0,2fr);gap:var(--s5);align-items:start">
    <section class="card">
      <div class="card-head"><h2>Needs you now</h2><span class="muted small">3</span></div>
      <ul style="list-style:none;margin:0;padding:0;display:grid;gap:var(--s3)">
        <li style="display:flex;gap:var(--s3);align-items:center"><span class="chip warn">{icon("clock")} Waiting</span><div style="flex:1"><b>Group D, match 23</b><div class="small muted">Olivia Eder – Fiona Weber · the last of the group</div></div><span class="btn">Enter</span></li>
        <li style="display:flex;gap:var(--s3);align-items:center"><span class="chip accent">Ready</span><div style="flex:1"><b>Knockout can start</b><div class="small muted">as soon as Group phase is finished: 7 matches left</div></div><span class="btn" style="opacity:.55">Start</span></li>
        <li style="display:flex;gap:var(--s3);align-items:center"><span class="chip">Tie</span><div style="flex:1"><b>Group B: places 2 and 3 tied</b><div class="small muted">decided by lot unless played off · ranking explained</div></div><span class="btn quiet">View</span></li>
      </ul>
    </section>
    <section class="card">
      <div class="card-head"><h2>Next</h2></div>
      <div style="display:flex;gap:var(--s3);align-items:center">
        <span class="state"><span class="ring"></span></span>
        <div style="flex:1"><b>Knockout</b><div class="small muted">16 · single elimination · places 1–2 of each group</div></div>
      </div>
      <div class="section-label" style="margin-top:var(--s5)">Leading</div>
      <table><tbody>
        <tr><td class="rank"><span class="medal g">1</span></td><td class="name">Ivan Wagner</td><td>H</td><td>3 W</td></tr>
        <tr><td class="rank"><span class="medal s">2</span></td><td class="name">Olivia Eder</td><td>D</td><td>2 W 1 D</td></tr>
        <tr><td class="rank"><span class="medal b">3</span></td><td class="name">Carol Schmid</td><td>C</td><td>2 W 1 D</td></tr>
      </tbody></table>
    </section>
  </div>
</main>
</div>
</div>
<div class="note" style="left:40rem;top:0.6rem">The overview is the organiser's home: what runs, how far, and what needs them now.</div>
<div class="note" style="left:1rem;top:31rem;max-width:14rem">One navigation for the whole competition, the same before and after the start. Phases show their state.</div>
"""
    return page("Overview", body)


def overview_setup() -> str:
    body = f"""<div class="app">
{sidebar("overview", started=False)}
<div class="content">
{topbar("Overview")}
<main class="page" style="display:grid;gap:var(--s5);max-width:60rem">
  <section class="card">
    <h2 style="margin-bottom:var(--s1)">Get ready</h2>
    <p class="muted small" style="margin:0 0 var(--s5)">Three steps; each can be changed until the start.</p>
    <ol style="list-style:none;margin:0;padding:0;display:grid;gap:var(--s4)">
      <li style="display:flex;gap:var(--s4);align-items:center">
        <span style="width:2rem;height:2rem;border-radius:50%;background:var(--accent);color:var(--on-accent);display:grid;place-items:center">{icon("check")}</span>
        <div style="flex:1"><b>Entrants</b><div class="small muted">32 entered, 28 with a rating</div></div>
        <span class="btn">Edit</span>
      </li>
      <li style="display:flex;gap:var(--s4);align-items:center">
        <span style="width:2rem;height:2rem;border-radius:50%;background:var(--accent);color:var(--on-accent);display:grid;place-items:center">{icon("check")}</span>
        <div style="flex:1"><b>How it is played</b><div class="small muted">Groups and knockout: 8 groups of 4, then the best 16 in a knockout · winner only</div></div>
        <span class="btn">Change</span>
      </li>
      <li style="display:flex;gap:var(--s4);align-items:center">
        <span style="width:2rem;height:2rem;border-radius:50%;border:2px solid var(--accent);color:var(--accent);display:grid;place-items:center;font-weight:700">3</span>
        <div style="flex:1"><b>Start</b><div class="small muted">Draws the groups; about 3 rounds and 48 matches, then 4 rounds of knockout</div></div>
        <span class="btn primary lg">Start</span>
      </li>
    </ol>
  </section>
</main>
</div>
</div>
<div class="note" style="left:18rem;top:24rem;max-width:22rem">A new competition opens here: a checklist for a club night, each step a page of its own (entrants, the template or own phases), the start once both are done.</div>
"""
    return page("Overview before the start", body)


# ---------------------------------------------------------------- matches


def match_row(no, a, b, *, done=None, draw=True, me=False):
    cls = "match" + (" done" if done else "") + (" me" if me else "")
    if done:
        aw = "winner" if done == "a" else ("" if done == "d" else "loser")
        bw = "winner" if done == "b" else ("" if done == "d" else "loser")
        score = '<span class="score">Draw</span>' if done == "d" else ""
        return f"""<li class="{cls}"><span class="no">{no}</span><span class="a {aw}">{a}</span><span class="dash">–</span><span class="b {bw}">{b}</span><span class="end">{score}<span class="btn quiet icon-only">{icon("pencil")}</span><span class="btn quiet icon-only">{icon("undo")}</span></span></li>"""
    d = '<span class="btn win" style="grid-column:4">Draw</span>' if draw else ""
    return f"""<li class="{cls}"><span class="no">{no}</span><span class="a">{a}</span><span class="btn win" style="grid-column:3">Wins</span>{d}<span class="btn win" style="grid-column:5">Wins</span><span class="b">{b}</span><span class="end"><span class="btn quiet icon-only">{icon("more")}</span></span></li>"""


def standings_rows(n, *, me=None, cut=None):
    rows = []
    pts = [4, 3.5, 3.5, 3, 3, 3, 3, 3, 3, 2.5, 2.5, 2.5, 2, 2, 2, 2, 2, 2, 1.5, 1.5]
    order = [12, 17, 16, 0, 2, 8, 9, 14, 10, 18, 15, 13, 1, 6, 5, 3, 27, 4, 36, 21]
    for i in range(n):
        name = NAMES[order[i % len(order)]]
        medal = {0: "g", 1: "s", 2: "b"}.get(i)
        rank = f'<span class="medal {medal}">{i + 1}</span>' if medal and False else str(i + 1)
        cls = []
        if me == name:
            cls.append("me")
        if cut == i:
            cls.append("cut")
        c = f' class="{" ".join(cls)}"' if cls else ""
        p = pts[i % len(pts)]
        rows.append(
            f"<tr{c}><td class='rank'>{rank}</td><td class='name'>{name}</td><td><b>{p:g}</b></td><td>{9 - i * 0.3:.1f}</td><td>{10 - i * 0.25:.1f}</td><td>{max(0, 6.5 - i * 0.3):.2f}</td><td>{int(p)}-{int((p % 1) * 2)}-{4 - int(p) - int((p % 1) * 2)}</td><td>4</td></tr>"
        )
    return "".join(rows)


SWISS_HEAD = "<tr><th>#</th><th class='name'>Name</th><th>Pts</th><th>Bh C1</th><th>Bh</th><th>SB</th><th>W-D-L</th><th>Pl</th></tr>"


def matches_desktop() -> str:
    pairs = [(NAMES[i], NAMES[i + 20]) for i in range(20)]
    done = {0: "a", 1: "b", 2: "a", 3: "d", 4: "a", 5: "b", 6: "a", 7: "a"}
    rows = "".join(
        match_row(61 + i, a, b, done=done.get(i)) for i, (a, b) in enumerate(pairs)
    )
    body = f"""<div class="app">
{sidebar("swiss", swiss=True)}
<div class="content">
<header class="topbar">
  <div class="title"><h2>City Open</h2><span class="muted">Swiss system · round 4 of 7</span></div>
  <div class="actions"><span class="btn quiet">{icon("undo")} Undo</span><span class="btn quiet">{icon("redo")} Redo</span></div>
</header>
<nav class="tabs"><a href="#" aria-current="page">Matches</a><a href="#">Standings</a><a href="#">Cross table</a><a href="#">Settings</a></nav>
<main class="page grid-2">
  <section class="card">
    <div class="toolbar">
      <span class="segmented"><span>Playable now · 12</span><span class="on">By round</span></span>
      <span class="btn icon-only">{icon("left")}</span><span class="select">Round 4 · 12 open {icon("chev")}</span><span class="btn icon-only">{icon("right")}</span>
      <span class="btn quiet" style="margin-left:auto">{icon("more")} Round</span>
    </div>
    <div class="entry">{icon("keyboard")} Type a result: <b style="color:var(--text)">68 1</b>, <b style="color:var(--text)">68 x</b> or a name <kbd>/</kbd></div>
    <ul class="matches">{rows}</ul>
    <div class="section-label">Byes</div><div class="small muted">Quentin Müller gets the bye (1 point).</div>
  </section>
  <section class="card" style="padding-inline:var(--s3)">
    <div class="card-head" style="padding-inline:var(--s2)"><h2>Standings</h2><span class="muted small">after round 3 · live</span></div>
    <table><thead>{SWISS_HEAD}</thead><tbody>{standings_rows(20)}</tbody></table>
  </section>
</main>
</div>
</div>
<div class="note" style="left:40rem;top:4rem">Phase views as tabs; Settings is the phase's form, a page rather than a dialog.</div>
<div class="note" style="left:56rem;top:4rem;max-width:15rem">Absences, late entrants, changing the pairing (issue 4) and unpairing in one round menu.</div>
<div class="note" style="left:46rem;top:14rem;max-width:15rem">Typed results always at hand; / focuses it.</div>
"""
    return page("Matches", body)


# ---------------------------------------------------------------- phone


def phone_matches() -> str:
    cards = []
    for i in range(5):
        a, b = NAMES[i + 8], NAMES[i + 28]
        cards.append(f"""<div class="phone-match"><span class="no">Match {69 + i}</span>
<span class="n">{a}</span><span class="btn win">Wins</span>
<span class="n">{b}</span><span class="btn win">Wins</span>
<span class="btn quiet" style="justify-self:start;padding:0">{icon("more")} Other result</span><span class="btn win">Draw</span></div>""")
    finished = "".join(
        f'<div class="phone-match done"><span class="no">Match {61 + i}</span><span><b>✓ {NAMES[i]}</b><br><span class="muted">{NAMES[i + 20]}</span></span><span style="display:flex"><span class="btn quiet icon-only">{icon("pencil")}</span><span class="btn quiet icon-only">{icon("undo")}</span></span></div>'
        for i in range(2)
    )
    body = f"""<div class="phone">
<header class="topbar">
  <span class="btn quiet icon-only">{icon("menu")}</span>
  <div class="switcher"><span class="name">City Open</span><span class="phase">Swiss · round 4 {icon("chev")}</span></div>
  <div class="actions"><span class="btn quiet icon-only">{icon("undo")}</span><span class="btn quiet icon-only">{icon("redo")}</span></div>
</header>
<main class="page">
  <div class="toolbar">
    <span class="segmented"><span class="on">Playable · 12</span><span>By round</span></span>
    <span class="btn quiet" style="margin-left:auto">{icon("keyboard")}</span>
  </div>
  {"".join(cards)}
  <div class="section-label">Finished · 8</div>
  {finished}
</main>
<nav class="bottom-tabs">
  <a href="#" aria-current="page">{icon("list")}Matches</a>
  <a href="#">{icon("table")}Standings</a>
  <a href="#">{icon("bracket")}Cross table</a>
  <a href="#">{icon("gear")}Settings</a>
</nav>
</div>
<div class="note" style="right:.5rem;top:3.7rem;max-width:12rem">The menu holds the competition: overview, entrants, phases, ranking, display.</div>
"""
    return page("Matches on a phone", body)


def phone_overview() -> str:
    body = f"""<div class="phone">
<header class="topbar">
  <span class="btn quiet icon-only">{icon("menu")}</span>
  <div class="switcher"><span class="name">Regional Cup</span><span class="phase">Overview {icon("chev")}</span></div>
  <div class="actions"><span class="btn quiet icon-only">{icon("undo")}</span><span class="btn quiet icon-only">{icon("redo")}</span></div>
</header>
<main class="page" style="display:grid;gap:var(--s3);align-content:start">
  <section class="card" style="padding:var(--s4)">
    <div style="display:flex;gap:var(--s2);align-items:center;margin-bottom:var(--s2)"><span class="chip live"><span class="dot"></span>Running</span><h3>Group phase</h3></div>
    <div class="small muted" style="margin-bottom:var(--s3)">Round 3 of 3 · 7 of 48 matches open</div>
    <div class="progress" style="margin-bottom:var(--s4)"><span style="width:85%"></span></div>
    <span class="btn primary lg" style="width:100%">{icon("list")} Enter results</span>
  </section>
  <section class="card" style="padding:var(--s4)">
    <h3 style="margin-bottom:var(--s3)">Needs you now</h3>
    <div style="display:grid;gap:var(--s3)">
      <div style="display:flex;gap:var(--s2);align-items:center"><div style="flex:1"><b class="small">Group D, match 23</b><div class="xs muted">the last of the group</div></div><span class="btn">Enter</span></div>
      <div style="display:flex;gap:var(--s2);align-items:center"><div style="flex:1"><b class="small">Knockout can start</b><div class="xs muted">once 7 matches are played</div></div><span class="btn" style="opacity:.55">Start</span></div>
    </div>
  </section>
  <section class="card" style="padding:var(--s4)">
    <div style="display:flex;gap:var(--s2);align-items:center"><span class="state"><span class="ring"></span></span><h3>Knockout</h3><span class="muted small" style="margin-left:auto">waits</span></div>
  </section>
</main>
<nav class="bottom-tabs" style="grid-template-columns:repeat(4,1fr)">
  <a href="#" aria-current="page">{icon("home")}Overview</a>
  <a href="#">{icon("users")}Entrants</a>
  <a href="#">{icon("list")}Phases</a>
  <a href="#">{icon("trophy")}Ranking</a>
</nav>
</div>
<div class="note" style="left:.5rem;bottom:5rem;max-width:16rem">At the competition's level the bottom tabs are its pages; inside a phase, the phase's views (see the matches).</div>
"""
    return page("Overview on a phone", body)


# ---------------------------------------------------------------- display


def display_round() -> str:
    pairs = [(NAMES[i], NAMES[i + 20]) for i in range(20)]
    done = {0: "a", 1: "b", 2: "a", 3: "d", 4: "a", 5: "b", 6: "a", 7: "a"}
    rows = []
    for i, (a, b) in enumerate(pairs):
        d = done.get(i)
        if d:
            ac = "w" if d == "a" else ""
            bc = "w" if d == "b" else ""
            vs = "½" if d == "d" else "–"
            rows.append(f'<div class="pair done"><span class="no">{61 + i}</span><span class="a {ac}">{a}</span><span class="vs">{vs}</span><span class="b {bc}">{b}</span></div>')
        else:
            rows.append(f'<div class="pair"><span class="no">{61 + i}</span><span class="a">{a}</span><span class="vs">–</span><span class="b">{b}</span></div>')
    body = f"""<div class="display">
<header><h1>City Open · Round 4</h1><span class="sub">12 of 20 matches to play</span></header>
<div class="pairings">{"".join(rows)}</div>
<footer><span class="pages"><span class="on"></span><span></span><span></span></span><span>Next: standings</span><span style="margin-left:auto">Bye: Quentin Müller</span><span>tournamo</span></footer>
</div>"""
    return page("Display: the round", body, dark=True)


def display_standings() -> str:
    # what a player reads from afar: rank, name, points and the first tie-break, nothing more
    pts = [4, 3.5, 3.5, 3, 3, 3, 3, 3, 3, 2.5, 2.5, 2.5, 2, 2, 2, 2, 2, 2, 1.5, 1.5]
    order = [12, 17, 16, 0, 2, 8, 9, 14, 10, 18, 15, 13, 1, 6, 5, 3, 27, 4, 36, 21]

    def table(start):
        rows = "".join(
            f"<tr><td class='rank'>{i + 1}</td><td class='name'>{NAMES[order[i]]}</td><td><b>{pts[i]:g}</b></td><td class='muted'>{9 - i * 0.3:.1f}</td></tr>"
            for i in range(start, start + 10)
        )
        return f"<table><thead><tr><th>#</th><th class='name'>Name</th><th>Points</th><th>Buchholz C1</th></tr></thead><tbody>{rows}</tbody></table>"

    body = f"""<div class="display">
<header><h1>City Open · Standings</h1><span class="sub">8 of 20 results of round 4 counted</span></header>
<div style="display:grid;grid-template-columns:1fr 1fr;gap:4vw;align-content:start">
  {table(0)}
  {table(10)}
</div>
<footer><span class="pages"><span></span><span class="on"></span><span></span></span><span>Next: places 21–40</span><span style="margin-left:auto">tournamo</span></footer>
</div>"""
    return page("Display: the standings", body, dark=True)


# ---------------------------------------------------------------- follow (player)


def follow_phone() -> str:
    me = "Judy Leitner"
    rows = "".join(
        f'<div class="phone-match done" style="grid-template-columns:auto minmax(0,1fr) auto"><span class="xs muted">R{r}</span><span>{opp}</span><b>{res}</b></div>'
        for r, opp, res in [(1, "Trent Pichler", "won"), (2, "Olivia Eder", "lost"), (3, "Mallory Weber", "won")]
    )
    body = f"""<div class="phone">
<header class="topbar">
  <div class="switcher"><span class="name">City Open</span><span class="phase" style="color:var(--text-muted)">Swiss · round 4 of 7</span></div>
  <div class="actions"><span class="btn quiet">{icon("user")} Judy</span></div>
</header>
<main class="page" style="display:grid;gap:var(--s3);align-content:start">
  <section class="card" style="padding:var(--s5);background:var(--accent);color:var(--on-accent)">
    <div class="xs" style="opacity:.85;font-weight:650;letter-spacing:.04em;text-transform:uppercase">Your next match · now</div>
    <div style="font-size:var(--fs-2xl);font-weight:700;line-height:1.15;margin:var(--s2) 0">vs Mallory Weber</div>
    <div class="small" style="opacity:.9">Match 69 · round 4 · you play white</div>
  </section>
  <section class="card" style="padding:var(--s4);display:grid;grid-template-columns:repeat(3,1fr);text-align:center">
    <div><div style="font-size:var(--fs-xl);font-weight:700">7th</div><div class="xs muted">place</div></div>
    <div><div style="font-size:var(--fs-xl);font-weight:700">2</div><div class="xs muted">points</div></div>
    <div><div style="font-size:var(--fs-xl);font-weight:700">2-0-1</div><div class="xs muted">won-drawn-lost</div></div>
  </section>
  <section class="card" style="padding:var(--s3) var(--s4)">
    <div class="section-label" style="margin-top:0">Your results</div>
    {rows}
  </section>
  <section class="card" style="padding:var(--s3)">
    <div class="section-label" style="margin:0 var(--s1) var(--s1)">Standings</div>
    <table><tbody>
      <tr><td class="rank">5</td><td class="name">Carol Schmid</td><td><b>3</b></td></tr>
      <tr><td class="rank">6</td><td class="name">Ivan Wagner</td><td><b>3</b></td></tr>
      <tr class="me"><td class="rank">7</td><td class="name">{me}</td><td><b>3</b></td></tr>
      <tr><td class="rank">8</td><td class="name">Rupert Hofer</td><td><b>3</b></td></tr>
    </tbody></table>
    <div class="small" style="padding:var(--s2) var(--s1) 0;color:var(--accent);font-weight:600">All standings</div>
  </section>
</main>
<nav class="bottom-tabs">
  <a href="#" aria-current="page">{icon("user")}Me</a>
  <a href="#">{icon("list")}Matches</a>
  <a href="#">{icon("table")}Standings</a>
  <a href="#">{icon("bracket")}Bracket</a>
</nav>
</div>
<div class="note" style="left:.5rem;top:15.6rem;max-width:14rem">A player picks their name once; the phone remembers it. Everything else is the organiser's views, read-only, with them highlighted.</div>
"""
    return page("Follow: a player's phone", body)


def entrants_desktop() -> str:
    rows = "".join(
        f"<tr><td class='rank'>{i + 1}</td><td class='name'>{n}</td><td>{2200 - i * 17}</td><td style='text-align:left'>{'<span class=\"chip warn\">absent R4</span>' if i == 5 else ('<span class=\"chip\">withdrew</span>' if i == 11 else '')}</td><td><span class='btn quiet icon-only'>{icon('pencil')}</span><span class='btn quiet icon-only'>{icon('more')}</span></td></tr>"
        for i, n in enumerate(NAMES[:16])
    )
    body = f"""<div class="app">
{sidebar("entrants")}
<div class="content">
{topbar("Entrants", "32")}
<main class="page" style="display:grid;grid-template-columns:minmax(0,2fr) minmax(0,1fr);gap:var(--s5);align-items:start">
  <section class="card">
    <div class="toolbar"><div class="entry" style="margin:0;flex:1">Find an entrant</div><span class="btn">{icon("plus")} Late entrant</span></div>
    <table><thead><tr><th>#</th><th class="name">Name</th><th>Rating</th><th style="text-align:left">Status</th><th></th></tr></thead><tbody>{rows}</tbody></table>
  </section>
  <section class="card">
    <h3 style="margin-bottom:var(--s3)">Absences</h3>
    <p class="small muted" style="margin-top:0">Frank Schwarz is absent in round 4 (a bye of 0 points).</p>
    <span class="btn">Mark absent</span>
  </section>
</main>
</div>
</div>
<div class="note" style="left:30rem;top:4rem;max-width:18rem">Entrants is a page before and after the start: adding and rating before, renaming, withdrawing, absences and late entrants after.</div>
"""
    return page("Entrants", body)


PAGES = {
    "overview-desktop": overview_desktop,
    "overview-setup": overview_setup,
    "matches-desktop": matches_desktop,
    "entrants-desktop": entrants_desktop,
    "matches-phone": phone_matches,
    "overview-phone": phone_overview,
    "follow-phone": follow_phone,
    "display-round": display_round,
    "display-standings": display_standings,
}

# ---------------------------------------------------------------- the alternative: one bottom bar


def alt_bar(current: str) -> str:
    def tab(key, label, ico):
        cur = ' aria-current="page"' if key == current else ""
        return f'<a href="#"{cur}>{icon(ico)}{label}</a>'

    return f"""<nav class="bottom-tabs">
  {tab("overview", "Overview", "home")}
  {tab("matches", "Matches", "list")}
  {tab("standings", "Standings", "table")}
  {tab("entrants", "Entrants", "users")}
</nav>"""


def alt_topbar(sub: str) -> str:
    return f"""<header class="topbar">
  <span class="btn quiet icon-only">{icon("back")}</span>
  <div class="switcher"><span class="name">Regional Cup</span>{sub}</div>
  <div class="actions"><span class="btn quiet icon-only">{icon("undo")}</span><span class="btn quiet icon-only">{icon("redo")}</span><span class="btn quiet icon-only">{icon("more")}</span></div>
</header>"""


def alt_matches_phone() -> str:
    cards = []
    for i in range(4):
        a, b = NAMES[i + 8], NAMES[i + 28]
        cards.append(f"""<div class="phone-match"><span class="no">Match {23 + i} · Group {"DEFG"[i]}</span>
<span class="n">{a}</span><span class="btn win">Wins</span>
<span class="n">{b}</span><span class="btn win">Wins</span>
<span class="btn quiet" style="justify-self:start;padding:0">{icon("more")} Other result</span><span class="btn win">Draw</span></div>""")
    phases = f"""<div style="display:flex;gap:var(--s2);margin-bottom:var(--s3);overflow:hidden">
  <span class="chip accent" style="font-size:var(--fs-sm);padding:.3rem .75rem"><span class="dot" style="color:var(--live)"></span> Group phase</span>
  <span class="chip" style="font-size:var(--fs-sm);padding:.3rem .75rem">Knockout</span>
</div>"""
    body = f"""<div class="phone">
{alt_topbar('<span class="phase" style="color:var(--text-muted)">Group phase · round 3</span>')}
<main class="page">
  {phases}
  <div class="toolbar">
    <span class="segmented"><span class="on">Playable · 7</span><span>By round</span><span>Bracket</span></span>
  </div>
  {"".join(cards)}
</main>
{alt_bar("matches")}
</div>
<div class="note" style="left:.5rem;bottom:5.5rem;max-width:15rem">One bar, always the same four places. Where there are several phases, chips above the list switch the phase; a club night with one phase has none.</div>
<div class="note" style="right:.5rem;bottom:12rem;max-width:11rem">⋯: the phase's settings, ranking, display, export.</div>
"""
    return page("Alternative: matches on a phone", body)


def alt_overview_phone() -> str:
    body = f"""<div class="phone">
{alt_topbar('<span class="phase" style="color:var(--text-muted)">32 entrants · running</span>')}
<main class="page" style="display:grid;gap:var(--s3);align-content:start">
  <section class="card" style="padding:var(--s4)">
    <div style="display:flex;gap:var(--s2);align-items:center;margin-bottom:var(--s2)"><span class="chip live"><span class="dot"></span>Running</span><h3>Group phase</h3><span class="btn quiet icon-only" style="margin-left:auto">{icon("gear")}</span></div>
    <div class="small muted" style="margin-bottom:var(--s3)">Round 3 of 3 · 7 of 48 matches open</div>
    <div class="progress"><span style="width:85%"></span></div>
  </section>
  <section class="card" style="padding:var(--s4)">
    <h3 style="margin-bottom:var(--s3)">Needs you now</h3>
    <div style="display:grid;gap:var(--s3)">
      <div style="display:flex;gap:var(--s2);align-items:center"><div style="flex:1"><b class="small">Group D, match 23</b><div class="xs muted">the last of the group</div></div><span class="btn">Enter</span></div>
      <div style="display:flex;gap:var(--s2);align-items:center"><div style="flex:1"><b class="small">Knockout can start</b><div class="xs muted">once 7 matches are played</div></div><span class="btn" style="opacity:.55">Start</span></div>
    </div>
  </section>
  <section class="card" style="padding:var(--s4)">
    <div style="display:flex;gap:var(--s2);align-items:center"><span class="state"><span class="ring"></span></span><h3>Knockout</h3><span class="muted small" style="margin-left:auto">waits</span></div>
  </section>
  <section class="card" style="padding:var(--s4)">
    <div style="display:flex;gap:var(--s2);align-items:center">{icon("trophy")}<h3>Ranking</h3><span class="muted small" style="margin-left:auto">provisional</span></div>
  </section>
</main>
{alt_bar("overview")}
</div>
"""
    return page("Alternative: overview on a phone", body)


PAGES["alt-matches-phone"] = alt_matches_phone
PAGES["alt-overview-phone"] = alt_overview_phone


# ---------------------------------------------------------------- phase first, on a phone


def pf_topbar(place: str, sub: str) -> str:
    return f"""<header class="topbar">
  <span class="btn quiet icon-only">{icon("back")}</span>
  <div class="switcher"><span class="name">{place} {icon("chev")}</span><span class="phase" style="color:var(--text-muted)">{sub}</span></div>
  <div class="actions"><span class="btn quiet icon-only">{icon("undo")}</span><span class="btn quiet icon-only">{icon("redo")}</span><span class="btn quiet icon-only">{icon("more")}</span></div>
</header>"""


def pf_bar(current: str, chart: str = "Bracket") -> str:
    def tab(key, label, ico):
        cur = ' aria-current="page"' if key == current else ""
        return f'<a href="#"{cur}>{icon(ico)}{label}</a>'

    return f"""<nav class="bottom-tabs">
  {tab("matches", "Matches", "list")}
  {tab("standings", "Standings", "table")}
  {tab("chart", chart, "bracket")}
  {tab("field", "Players", "users")}
</nav>"""


def pf_matches_phone() -> str:
    cards = []
    for i in range(4):
        a, b = NAMES[i + 8], NAMES[i + 28]
        cards.append(f"""<div class="phone-match"><span class="no">Match {23 + i} · Group {"DEFG"[i]}</span>
<span class="n">{a}</span><span class="btn win">Wins</span>
<span class="n">{b}</span><span class="btn win">Wins</span>
<span class="btn quiet" style="justify-self:start;padding:0">{icon("more")} Other result</span><span class="btn win">Draw</span></div>""")
    body = f"""<div class="phone">
{pf_topbar("Group phase", "round 3 of 3")}
<main class="page">
  <div class="toolbar"><span class="segmented"><span class="on">Playable · 7</span><span>By round</span></span></div>
  {"".join(cards)}
</main>
{pf_bar("matches", "Cross table")}
</div>
<div class="note" style="left:9rem;top:3.6rem;max-width:14rem">The title is where you are; tapping it lists the places of the competition.</div>
<div class="note" style="left:.5rem;bottom:5.5rem;max-width:16rem">The bar is this phase's views, only inside a phase.</div>
"""
    return page("Phase first: matches on a phone", body)


def pf_places_phone() -> str:
    def place(label, sub, ico, cur=False):
        style = "background:var(--accent-subtle);color:var(--accent)" if cur else ""
        return f'<a class="nav-item" href="#" style="padding:var(--s3);{style}">{ico}<span style="flex:1"><b>{label}</b><br><span class="xs muted">{sub}</span></span></a>'

    live = '<span class="state"><span class="live"></span></span>'
    ring = '<span class="state"><span class="ring"></span></span>'
    body = f"""<div class="phone" style="background:rgb(0 0 0 / 35%)">
{pf_topbar("Group phase", "round 3 of 3")}
<main class="page"></main>
</div>
<div style="position:fixed;left:0;right:0;bottom:0;background:var(--surface);border-radius:1rem 1rem 0 0;padding:var(--s3) var(--s3) var(--s5);box-shadow:var(--shadow-2)">
  <div style="width:2.5rem;height:.3rem;border-radius:1rem;background:var(--border);margin:0 auto var(--s3)"></div>
  <div class="nav-label" style="padding-top:0">Regional Cup</div>
  {place("Overview", "what needs you now", icon("home"))}
  {place("Entrants", "32 people", icon("users"))}
  <div class="nav-label">Phases</div>
  {place("Group phase", "running · round 3 of 3", live, cur=True)}
  {place("Knockout", "waits for Group phase", ring)}
  <a class="nav-item add" href="#" style="padding:var(--s3)">{icon("plus")} Add phase</a>
  <div class="nav-label">Results</div>
  {place("Ranking", "of the competition, provisional", icon("trophy"))}
</div>
<div class="note" style="left:1rem;top:5rem;max-width:20rem">The list of places, as the sidebar of a wide screen: the competition's (overview, entrants, ranking) and each phase.</div>
"""
    return page("Phase first: the places", body)


def pf_field_phone() -> str:
    rows = "".join(
        f'<div style="display:flex;align-items:center;gap:var(--s2);padding:var(--s2) 0;border-bottom:1px solid var(--border)"><span style="flex:1"><b class="small">{n}</b><br><span class="xs muted">{r}</span></span><span class="btn quiet icon-only">{icon("pencil")}</span></div>'
        for n, r in [("Frank Schwarz", "absent, rounds 3–4"), ("Leonie Pichler", "bye asked for, round 3")]
    )
    body = f"""<div class="phone">
{pf_topbar("Swiss system", "round 4 of 7")}
<main class="page" style="display:grid;gap:var(--s3);align-content:start">
  <section class="card" style="padding:var(--s4)">
    <div class="card-head" style="margin-bottom:var(--s2)"><h3>Absences</h3><span class="btn">{icon("plus")} Mark absent</span></div>
    {rows}
  </section>
  <section class="card" style="padding:var(--s4)">
    <div class="card-head" style="margin:0"><div><h3>Late entrant</h3><div class="xs muted">plays from round 5</div></div><span class="btn">{icon("plus")} Add</span></div>
  </section>
  <section class="card" style="padding:var(--s4)">
    <div class="card-head" style="margin-bottom:var(--s2)"><h3>Players</h3><span class="muted small">40</span></div>
    {"".join(f'<div class="small" style="padding:var(--s2) 0;border-bottom:1px solid var(--border)">{n}</div>' for n in NAMES[:5])}
  </section>
</main>
{pf_bar("field")}
</div>
<div class="note" style="left:.5rem;bottom:5.5rem;max-width:18rem">Who plays in this phase: absences by its rounds, late entrants, its teams (e.g. drawn pairs).</div>
"""
    return page("Phase first: who plays", body)


PAGES["pf-matches-phone"] = pf_matches_phone
PAGES["pf-places-phone"] = pf_places_phone
PAGES["pf-field-phone"] = pf_field_phone


# ---------------------------------------------------------------- the floor: open matches of every phase


def floor_sidebar(current: str) -> str:
    def item(key, label, ico, meta=""):
        cur = ' aria-current="page"' if key == current else ""
        meta_html = f'<span class="meta">{meta}</span>' if meta else ""
        return f'<a class="nav-item" href="#"{cur}>{ico}{label}{meta_html}</a>'

    live = '<span class="state"><span class="live"></span></span>'
    ring = '<span class="state"><span class="ring"></span></span>'
    return f"""<nav class="sidebar" aria-label="Competition">
  <a class="back" href="#">{icon("back")} All competitions</a>
  <div class="competition"><h1>Spring Open</h1><div class="small muted">96 entrants · 6 courts</div></div>
  {item("overview", "Overview", icon("home"))}
  {item("matches", "Matches", icon("list"), "14 ready")}
  {item("entrants", "Entrants", icon("users"), "96")}
  <div class="nav-label">Phases</div>
  {item("a", "Open · Groups", live, "Round 2/3")}
  {item("b", "Seniors · Swiss", live, "Round 4/5")}
  {item("c", "Open · Knockout", ring, "waits")}
  <a class="nav-item add" href="#">{icon("plus")} Add phase</a>
  <div class="nav-label">Results</div>
  {item("ranking", "Ranking", icon("trophy"))}
  <div class="bottom">
    <a class="nav-item" href="#">{icon("screen")} Display for players</a>
    <a class="nav-item" href="#">{icon("export")} Export</a>
  </div>
</nav>"""


def floor_line(no, where, a, b, *, state, court=None, since=None):
    tag = f'<span class="xs muted" style="grid-column:1/-1;padding-left:2.5rem">{where}</span>'
    if state == "court":
        end = f'<span class="chip live" style="justify-self:end">{icon("court")} Court {court} · {since}</span>'
        btns = f'<span class="btn win" style="grid-column:3">Wins</span><span class="btn win" style="grid-column:5">Wins</span>'
        cls = "match"
    elif state == "busy":
        end = '<span class="chip warn" style="justify-self:end">Uma Fuchs on court 2</span>'
        btns = '<span class="dash" style="grid-column:4;color:var(--text-muted)">–</span>'
        cls = "match"
    else:
        end = f'<span class="btn" style="justify-self:end">{icon("court")} To court {icon("chev")}</span>'
        btns = '<span class="dash" style="grid-column:4;color:var(--text-muted)">–</span>'
        cls = "match"
    return f"""<li class="{cls}" style="grid-template-columns:2rem minmax(0,1fr) auto auto auto minmax(0,1fr) 12rem;row-gap:0"><span class="no">{no}</span><span class="a">{a}</span>{btns}<span class="b">{b}</span><span class="end">{end}</span>{tag}</li>"""


def floor_desktop() -> str:
    head = lambda t, sub: f'<div class="section-label" style="display:flex;gap:var(--s2);align-items:baseline;margin-top:var(--s4)"><span style="color:var(--text)">{t}</span><span style="font-weight:400;text-transform:none;letter-spacing:0">{sub}</span></div>'
    on_court = "".join([
        floor_line(31, "Open · Group C · round 2", NAMES[0], NAMES[20], state="court", court=1, since="14:05"),
        floor_line(47, "Seniors · Swiss · round 4", NAMES[1], NAMES[21], state="court", court=2, since="14:12"),
        floor_line(33, "Open · Group E · round 2", NAMES[2], NAMES[22], state="court", court=4, since="14:20"),
    ])
    ready = "".join([
        floor_line(34, "Open · Group F (5 teams), round 2 of 5 · <b>Dave Müller has 4 matches left</b>", NAMES[3], NAMES[23], state="ready"),
        floor_line(35, "Open · Group G (5 teams), round 2 of 5 · <b>4 matches left each</b>", NAMES[4], NAMES[24], state="ready"),
        floor_line(49, "Seniors · Swiss, round 4 · <b>round 5 waits for 3 matches</b>", NAMES[5], NAMES[25], state="ready"),
        floor_line(50, "Seniors · Swiss · round 4", NAMES[6], NAMES[17], state="busy"),
        floor_line(36, "Open · Group H (4 teams), round 2 of 3 · 2 matches left each, rested 25 min", NAMES[7], NAMES[26], state="ready"),
    ])
    courts = "".join(
        f'<div style="display:flex;gap:var(--s3);align-items:center;padding:var(--s2) 0;border-bottom:1px solid var(--border)"><b style="width:4.5rem">Court {c}</b><span class="small" style="flex:1">{t}</span>{b}</div>'
        for c, t, b in [
            (1, f"Match 31 · since 14:05", ""),
            (2, f"Match 47 · since 14:12", ""),
            (3, '<span class="muted">free</span>', '<span class="btn">Next: 34</span>'),
            (4, f"Match 33 · since 14:20", ""),
            (5, '<span class="muted">free</span>', '<span class="btn">Next: 35</span>'),
            (6, '<span class="muted">closed</span>', ""),
        ]
    )
    body = f"""<div class="app">
{floor_sidebar("matches")}
<div class="content">
<header class="topbar">
  <div class="title"><h2>Matches</h2><span class="muted">of every running phase</span></div>
  <div class="actions"><span class="btn quiet">{icon("undo")} Undo</span><span class="btn quiet">{icon("redo")} Redo</span></div>
</header>
<main class="page" style="display:grid;grid-template-columns:minmax(0,3fr) minmax(16rem,1fr);gap:var(--s5);align-items:start">
  <section class="card">
    <div class="toolbar">
      <span class="segmented"><span class="on">Ready · 14</span><span>All open · 52</span></span>
      <span class="select">{icon("filter")} All phases and groups {icon("chev")}</span>
      <span class="entry" style="margin:0;flex:1">{icon("keyboard")} Type a result <kbd>/</kbd></span>
    </div>
    <div style="display:flex;gap:var(--s3);align-items:center;padding:var(--s3);border-radius:var(--radius);background:var(--accent-subtle);margin-top:var(--s3)">
      <span class="chip accent">Due</span><span style="flex:1"><b>Seniors · Swiss</b> · round 5 can be paired once round 4 is finished (3 open)</span><span class="btn" style="opacity:.55">Pair round 5</span>
    </div>
    {head("On court", "3")}
    <ul class="matches">{on_court}</ul>
    {head("Ready", "most urgent first: who has the most still to play")}
    <ul class="matches">{ready}</ul>
  </section>
  <section class="card">
    <div class="card-head"><h2>Courts</h2><span class="muted small">2 free</span></div>
    {courts}
    <div class="small muted" style="margin-top:var(--s3)">A free court offers the next ready match whose players are free.</div>
  </section>
</main>
</div>
</div>
<div class="note" style="left:17rem;top:6.3rem;max-width:15rem">The floor: open matches of every running phase in one list; a filter narrows it to a phase or a group.</div>
<div class="note" style="left:52rem;top:12rem;max-width:17rem">What a phase needs (pair a round, start the next phase) shows here too, where the organiser is.</div>
<div class="note" style="left:43rem;top:30rem;max-width:16rem">A match whose player is still on court elsewhere waits, said in its line.</div>
<div class="note" style="right:1rem;top:31rem;max-width:16rem">Courts, once there are any (a later feature): without them a ready match has its result buttons, as now.</div>
"""
    return page("The floor: matches of every phase", body)


def floor_bar(current: str) -> str:
    def tab(key, label, ico, badge=""):
        cur = ' aria-current="page"' if key == current else ""
        b = f' <span class="xs" style="background:var(--accent);color:var(--on-accent);border-radius:1rem;padding:0 .35rem">{badge}</span>' if badge else ""
        return f'<a href="#"{cur}>{icon(ico)}<span>{label}{b}</span></a>'

    return f"""<nav class="bottom-tabs">
  {tab("overview", "Overview", "home")}
  {tab("matches", "Matches", "list", "14")}
  {tab("phases", "Competitions", "table")}
  {tab("entrants", "Entrants", "users")}
</nav>"""


def floor_phone() -> str:
    cards = []
    for i, (where, state) in enumerate([
        ("Open · Group C", "court"), ("Seniors · Swiss · round 4", "court"),
        ("Open · Group F", "ready"), ("Seniors · Swiss · round 4", "ready"),
    ]):
        a, b = NAMES[i + 8], NAMES[i + 28]
        if state == "court":
            cards.append(f"""<div class="phone-match"><span class="no">Match {31 + i} · {where} · <span style="color:var(--live)">court {i + 1}</span></span>
<span class="n">{a}</span><span class="btn win">Wins</span>
<span class="n">{b}</span><span class="btn win">Wins</span>
<span class="btn quiet" style="justify-self:start;padding:0">{icon("more")} Other result</span></div>""")
        else:
            cards.append(f"""<div class="phone-match"><span class="no">Match {31 + i} · {where}</span>
<span class="n">{a}</span><span></span>
<span class="n">{b}</span><span class="btn">{icon("court")} To court</span></div>""")
    body = f"""<div class="phone">
<header class="topbar">
  <span class="btn quiet icon-only">{icon("back")}</span>
  <div class="switcher"><span class="name">Spring Open</span><span class="phase" style="color:var(--text-muted)">2 phases running</span></div>
  <div class="actions"><span class="btn quiet icon-only">{icon("undo")}</span><span class="btn quiet icon-only">{icon("redo")}</span><span class="btn quiet icon-only">{icon("more")}</span></div>
</header>
<main class="page">
  <div class="toolbar" style="flex-wrap:wrap"><span class="segmented"><span class="on">Ready</span><span>All open</span></span><span class="select">{icon("filter")} All {icon("chev")}</span></div>
  {"".join(cards)}
</main>
{floor_bar("matches")}
</div>
<div class="note" style="left:9rem;top:3.6rem;max-width:14rem">The bar is the competition's, everywhere: it means the same on every screen.</div>
"""
    return page("The floor on a phone", body)


def phase_phone() -> str:
    def group(g, k):
        rows = "".join(
            f"<tr{' class=cut' if i == 1 else ''}><td class='rank'>{i + 1}</td><td class='name'>{NAMES[k + i]}</td><td><b>{[4, 3, 1, 0][i]}</b></td><td>{['+5', '+2', '-3', '-4'][i]}</td></tr>"
            for i in range(4)
        )
        return f'<section class="card" style="padding:var(--s3)"><div class="card-head" style="margin-bottom:var(--s2)"><h3>Group {g}</h3><span class="xs muted">round 2 of 3</span></div><table><thead><tr><th>#</th><th class="name">Name</th><th>Pts</th><th>Diff</th></tr></thead><tbody>{rows}</tbody></table></section>'

    body = f"""<div class="phone">
<header class="topbar">
  <span class="btn quiet icon-only">{icon("back")}</span>
  <div class="switcher"><span class="name">Open · Groups {icon("chev")}</span><span class="phase" style="color:var(--text-muted)">8 groups · round 2 of 3</span></div>
  <div class="actions"><span class="btn quiet icon-only">{icon("more")}</span></div>
</header>
<nav class="tabs" style="overflow-x:auto;white-space:nowrap"><a href="#" aria-current="page">Standings</a><a href="#">Cross table</a><a href="#">Rounds</a><a href="#">Players</a></nav>
<main class="page" style="display:grid;gap:var(--s3);align-content:start">
  <div class="toolbar"><span class="select">All groups {icon("chev")}</span><span class="xs muted">A–H</span></div>
  {group("A", 0)}{group("B", 4)}{group("C", 8)}
</main>
{floor_bar("phases")}
</div>
<div class="note" style="left:9rem;top:3.6rem;max-width:14rem">Inside the Phases tab: a phase, switched by its title; its views as tabs on top, tied to it.</div>
<div class="note" style="left:11rem;top:9rem;max-width:12rem">Groups are a filter, never a page: all side by side, or one.</div>
"""
    return page("A phase on a phone", body)


PAGES["floor-desktop"] = floor_desktop
PAGES["floor-phone"] = floor_phone
PAGES["phase-phone"] = phase_phone


# ---------------------------------------------------------------- the groups of a phase


def group_table(g, k, *, compact=False):
    rows = "".join(
        f"<tr{' class=cut' if i == 1 else ''}><td class='rank'>{i + 1}</td><td class='name'>{NAMES[(k + i) % len(NAMES)]}</td><td><b>{[4, 3, 1, 0][i]}</b></td><td>{['+5', '+2', '-3', '-4'][i]}</td>{'' if compact else '<td>' + ['2-0-0', '1-1-0', '0-1-1', '0-0-2'][i] + '</td>'}</tr>"
        for i in range(4)
    )
    extra = "" if compact else "<th>W-D-L</th>"
    return f'<section class="card" style="padding:var(--s3) var(--s4)"><div class="card-head" style="margin-bottom:var(--s2)"><h3>Group {g}</h3><span class="xs muted">{"done" if g in "AB" else "1 open"}</span></div><table><thead><tr><th>#</th><th class="name">Name</th><th>Pts</th><th>Diff</th>{extra}</tr></thead><tbody>{rows}</tbody></table></section>'


def groups_desktop() -> str:
    body = f"""<div class="app">
{floor_sidebar("a")}
<div class="content">
<header class="topbar">
  <div class="title"><h2>Open · Groups</h2><span class="muted">8 groups · round 2 of 3</span></div>
  <div class="actions"><span class="btn quiet">{icon("undo")} Undo</span><span class="btn quiet">{icon("redo")} Redo</span></div>
</header>
<nav class="tabs"><a href="#" aria-current="page">Standings</a><a href="#">Cross table</a><a href="#">Rounds</a><a href="#">Players</a><a href="#">Settings</a></nav>
<main class="page" style="display:grid;grid-template-columns:repeat(auto-fit,minmax(22rem,1fr));gap:var(--s4);align-items:start">
  {"".join(group_table(g, i * 4) for i, g in enumerate("ABCDEFGH"))}
</main>
</div>
</div>
<div class="note" style="left:40rem;top:3.6rem;max-width:20rem">Every group at once, as many side by side as fit (as the app does since this branch); no choice to make.</div>
"""
    return page("A phase's groups on a wide screen", body)


def groups_phone() -> str:
    chips = "".join(
        f'<span class="btn{" primary" if g == "C" else ""}" style="min-width:2.75rem;justify-content:center">{g}</span>'
        for g in "ABCDEFGH"
    )
    body = f"""<div class="phone">
<header class="topbar">
  <span class="btn quiet icon-only">{icon("back")}</span>
  <div class="switcher"><span class="name">Open · Groups {icon("chev")}</span><span class="phase" style="color:var(--text-muted)">8 groups · round 2 of 3</span></div>
  <div class="actions"><span class="btn quiet icon-only">{icon("more")}</span></div>
</header>
<nav class="tabs" style="overflow-x:auto;white-space:nowrap"><a href="#" aria-current="page">Standings</a><a href="#">Cross table</a><a href="#">Rounds</a><a href="#">Players</a></nav>
<main class="page" style="display:grid;gap:var(--s3);align-content:start">
  <div style="display:flex;gap:var(--s2);overflow-x:auto;padding-bottom:var(--s1)">{chips}<span class="btn quiet" style="white-space:nowrap">All</span></div>
  {group_table("C", 8)}
  <div class="small muted" style="text-align:center">{icon("left")} swipe for group B or D {icon("right")}</div>
</main>
{floor_bar("phases")}
</div>
<div class="note" style="left:1rem;top:12.5rem;max-width:21rem">One group at a time, picked by its letter (or swiped); the choice is kept for the phase's other views, so Rounds then shows group C's matches.</div>
"""
    return page("A phase's groups on a phone", body)


PAGES["groups-desktop"] = groups_desktop
PAGES["groups-phone"] = groups_phone


# ---------------------------------------------------------------- every view of a phase, on a wide screen


def phase_desktop(key, name, sub, tabs, current, main, notes=""):
    tab_html = "".join(
        f'<a href="#"{" aria-current=page" if t == current else ""}>{t}</a>' for t in tabs
    )
    return page(f"{name}: {current}", f"""<div class="app">
{floor_sidebar(key)}
<div class="content">
<header class="topbar">
  <div class="title"><h2>{name}</h2><span class="muted">{sub}</span></div>
  <div class="actions"><span class="btn quiet">{icon("undo")} Undo</span><span class="btn quiet">{icon("redo")} Redo</span></div>
</header>
<nav class="tabs">{tab_html}</nav>
{main}
</div>
</div>
{notes}""")


GROUP_TABS = ["Standings", "Cross table", "Rounds", "Players", "Settings"]


def group_members(g):
    k = "ABCDEFGH".index(g) * 4
    return [NAMES[(k + i) % len(NAMES)] for i in range(5 if g in "FG" else 4)]


def cross_desktop() -> str:
    res = [
        ["", "1–0", "½", "1–0", "1–0"],
        ["0–1", "", "1–0", "", "1–0"],
        ["½", "0–1", "", "1–0", ""],
        ["0–1", "", "0–1", "", "0–1"],
        ["0–1", "0–1", "", "1–0", ""],
    ]

    def cross(g):
        m = group_members(g)
        n = len(m)
        head = "".join(f"<th style='text-align:center'>{i + 1}</th>" for i in range(n))
        rows = ""
        for i, name in enumerate(m):
            cells = ""
            for j in range(n):
                if i == j:
                    cells += "<td style='background:var(--hover)'></td>"
                else:
                    cells += f"<td style='text-align:center'>{res[i][j] or '<span class=muted>·</span>'}</td>"
            rows += f"<tr><td class='rank'>{i + 1}</td><td class='name'>{name}</td>{cells}<td><b>{[3.5, 2, 1.5, 1, 1][i]:g}</b></td></tr>"
        note = "players, a bye a round" if n == 5 else "players"
        return (
            f'<section class="card" style="padding:var(--s3) var(--s4)"><div class="card-head" style="margin-bottom:var(--s2)">'
            f'<h3>Group {g}</h3><span class="xs muted">{n} {note}</span></div>'
            f'<table><thead><tr><th>#</th><th class="name">Name</th>{head}<th>Pts</th></tr></thead><tbody>{rows}</tbody></table></section>'
        )

    main = (
        '<main class="page" style="display:grid;grid-template-columns:repeat(auto-fit,minmax(24rem,1fr));gap:var(--s4);align-items:start">'
        + "".join(cross(g) for g in "ABCDEFGH")
        + "</main>"
    )
    notes = '<div class="note" style="left:44rem;top:3.6rem;max-width:20rem">A cross table per group, side by side as the standings, in the order of the standings; · a match still to play.</div>'
    return phase_desktop("a", "Open · Groups", "8 groups · round robin", GROUP_TABS, "Cross table", main, notes)


def rounds_desktop() -> str:
    def line(a, b, res=None, *, n):
        if res:
            aw = "font-weight:600" if res == "a" else "color:var(--text-muted)"
            bw = "font-weight:600" if res == "b" else "color:var(--text-muted)"
            ta = "✓ " if res == "a" else ""
            tb = "✓ " if res == "b" else ""
            return (
                '<li style="display:grid;grid-template-columns:2rem 1fr auto 1fr auto;gap:var(--s2);align-items:center;padding:var(--s1) 0;border-bottom:1px solid var(--border)">'
                f'<span class="xs muted">{n}</span><span style="text-align:right;{aw}">{ta}{a}</span><span class="muted">–</span>'
                f'<span style="{bw}">{tb}{b}</span><span class="btn quiet icon-only">{icon("pencil")}</span></li>'
            )
        return (
            '<li style="display:grid;grid-template-columns:2rem 1fr auto auto 1fr auto;gap:var(--s2);align-items:center;padding:var(--s1) 0;border-bottom:1px solid var(--border)">'
            f'<span class="xs muted">{n}</span><span style="text-align:right;font-weight:600">{a}</span>'
            '<span class="btn win" style="min-height:1.8rem;padding:0 var(--s2)">Wins</span>'
            '<span class="btn win" style="min-height:1.8rem;padding:0 var(--s2)">Wins</span>'
            f'<span style="font-weight:600">{b}</span><span class="btn quiet icon-only">{icon("more")}</span></li>'
        )

    def card(g, current):
        m = group_members(g)
        five = len(m) == 5
        sched = (
            [[(0, 4), (1, 3)], [(4, 3), (0, 2)], [(3, 2), (4, 1)], [(2, 1), (3, 0)], [(1, 0), (2, 4)]]
            if five
            else [[(0, 3), (1, 2)], [(3, 2), (0, 1)], [(1, 3), (2, 0)]]
        )
        byes = [2, 1, 0, 4, 3]
        out, num = "", 1 + "ABCDEFGH".index(g) * 10
        for r, pairs in enumerate(sched, 1):
            state = "done" if r < current else ("open" if r == current else "later")
            label = {"done": "finished", "open": "playing", "later": ""}[state]
            if state == "later":
                body = '<div class="xs muted">' + " · ".join(f"{m[a]} – {m[b]}" for a, b in pairs) + "</div>"
            else:
                lines = "".join(
                    line(m[a], m[b], ("a" if (a + b + r) % 2 else "b") if state == "done" else None, n=num + i)
                    for i, (a, b) in enumerate(pairs)
                )
                bye = f'<div class="xs muted" style="padding:var(--s1) 0">Bye: {m[byes[r - 1]]}</div>' if five else ""
                body = f'<ul style="list-style:none;margin:0;padding:0">{lines}</ul>{bye}'
            num += len(pairs)
            out += (
                '<div style="margin-top:var(--s3)"><div class="section-label" style="margin:0 0 var(--s1);display:flex;gap:var(--s2)">'
                f'<span style="color:var(--text)">Round {r}</span><span style="font-weight:400;text-transform:none;letter-spacing:0">{label}</span></div>{body}</div>'
            )
        return (
            '<section class="card" style="padding:var(--s3) var(--s4)"><div class="card-head" style="margin:0">'
            f'<h3>Group {g}</h3><span style="display:flex;gap:var(--s2);align-items:center"><span class="xs muted">round {current} of {len(sched)}</span>'
            f'<span class="btn quiet icon-only">{icon("more")}</span></span></div>{out}</section>'
        )

    chips = "".join(f"<span>{g}</span>" for g in "ABCDEFGH")
    main = f"""<main class="page">
  <div class="toolbar" style="margin-bottom:var(--s4)"><span class="segmented"><span class="on">All groups</span>{chips}</span><span class="entry" style="margin:0;flex:1">{icon("keyboard")} Type a result <kbd>/</kbd></span></div>
  <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(26rem,1fr));gap:var(--s4);align-items:start">{card("A", 2)}{card("F", 2)}{card("B", 3)}{card("G", 3)}</div>
</main>"""
    notes = """<div class="note" style="left:44rem;top:3.6rem;max-width:22rem">The record of each group, round by round: a group of 5 plays 5 rounds with a bye each, one of 4 plays 3. Later rounds folded to a line.</div>
<div class="note" style="right:1rem;top:9rem;max-width:15rem">A group's menu: change its round's matches (issue 4), unpair; in a Swiss system, pair the next round.</div>"""
    return phase_desktop("a", "Open · Groups", "8 groups · round robin", GROUP_TABS, "Rounds", main, notes)


def players_desktop() -> str:
    absences = "".join(
        '<li style="display:flex;gap:var(--s3);align-items:center;padding:var(--s2) 0;border-bottom:1px solid var(--border)">'
        f'<span style="flex:1"><b>{n}</b><div class="xs muted">{w}</div></span><span class="btn quiet icon-only">{icon("pencil")}</span></li>'
        for n, w in [
            ("Frank Schwarz", "absent in rounds 4–5 · no points"),
            ("Leonie Pichler", "half-point bye asked for in round 5"),
            ("Konrad Winkler", "withdrawn from the competition after round 2"),
        ]
    )
    status = ["plays"] * 10
    status[5] = "absent"
    rows = "".join(
        f"<tr><td class='rank'>{i + 1}</td><td class='name'>{NAMES[i]}</td><td>{2100 - i * 23}</td><td>{status[i]}</td></tr>"
        for i in range(10)
    )
    main = f"""<main class="page" style="display:grid;grid-template-columns:minmax(0,2fr) minmax(0,3fr);gap:var(--s5);align-items:start">
  <div style="display:grid;gap:var(--s4)">
    <section class="card"><div class="card-head"><h2>Absences</h2><span class="btn">{icon("plus")} Mark absent</span></div><ul style="list-style:none;margin:0;padding:0">{absences}</ul>
      <div class="xs muted" style="margin-top:var(--s2)">Rounds are this phase's; an absence keeps a player out of those rounds' pairings.</div></section>
    <section class="card"><h2 style="margin-bottom:var(--s2)">Joined late</h2><div class="small"><b>Nora Huber</b> <span class="muted">from round 3 · rounds 1–2 as half-point byes</span></div>
      <div class="xs muted" style="margin-top:var(--s2)">A late entrant is added under Entrants, where they join the competition.</div></section>
  </div>
  <section class="card"><div class="card-head"><h2>Who plays</h2><span class="muted small">40 · from the registration, places 1–40</span></div>
    <table><thead><tr><th>#</th><th class="name">Name</th><th>Rating</th><th>Round 5</th></tr></thead><tbody>{rows}</tbody></table>
    <div class="xs muted" style="margin-top:var(--s2)">Names and ratings are changed under Entrants; drawn pairs and teams show here, a row a team.</div></section>
</main>"""
    notes = '<div class="note" style="left:44rem;top:3.6rem;max-width:22rem">Who plays in this phase, and who does not play when. Absences are listed and edited here; the menu of an entrant under Entrants marks one too, with the same dialog.</div>'
    return phase_desktop("b", "Seniors · Swiss", "40 players · round 4 of 5", GROUP_TABS, "Players", main, notes)


def settings_desktop() -> str:
    def field(label, value, hint="", *, changed=False, locked=False):
        mark = '<span class="chip accent" style="margin-left:var(--s2)">changed</span>' if changed else ""
        lock = '<span class="xs muted" style="margin-left:var(--s2)">fixed once started</span>' if locked else ""
        hint_html = f'<div class="xs muted" style="margin-top:var(--s1)">{hint}</div>' if hint else ""
        style = "opacity:.6" if locked else ""
        chev = "" if locked else icon("chev")
        return (
            '<div style="display:grid;grid-template-columns:14rem 1fr;gap:var(--s4);align-items:center;padding:var(--s2) 0">'
            f'<label class="small" style="font-weight:600">{label}{mark}</label><div><span class="select" style="{style}">{value} {chev}</span>{lock}{hint_html}</div></div>'
        )

    criteria = "".join(
        '<li style="display:flex;gap:var(--s3);align-items:center;padding:var(--s2) var(--s3);border:1px solid var(--border);border-radius:var(--radius);margin-bottom:var(--s2)">'
        f'<span class="xs muted">{i + 1}</span><span style="flex:1">{c}</span><span class="btn quiet icon-only">{icon("more")}</span></li>'
        for i, c in enumerate(["More points", "Direct encounter", "Better difference", "Lot"])
    )
    main = f"""<main class="page" style="max-width:56rem">
  <div class="toolbar" style="margin-bottom:var(--s4)"><span class="segmented"><span class="on">Basic</span><span>Advanced</span><span>Expert</span></span><span class="small muted">1 setting differs from the template</span><span style="margin-left:auto;display:flex;gap:var(--s2)"><span class="btn quiet">Discard</span><span class="btn primary">Save</span></span></div>
  <section class="card"><h2>Phase</h2>
    {field("Name", "Open · Groups")}
    {field("Players from", "Registration, places 1–40")}
    {field("Format", "Round robin")}
    {field("Groups", "8", "of 5; 40 players")}
    {field("Draw", "Snake by rating")}
  </section>
  <section class="card" style="margin-top:var(--s4)"><h2>How a match is played</h2>
    {field("Match format", "Best of 3 games to 21", changed=True)}
    {field("Draws", "Not possible")}
  </section>
  <section class="card" style="margin-top:var(--s4)"><div class="card-head"><h2>Ranking</h2><span class="btn quiet">{icon("plus")} Add criterion</span></div>
    <ul style="list-style:none;margin:0;padding:0">{criteria}</ul>
    <div class="small muted">Shown in the standings: points, difference, won–drawn–lost. <a href="#">Change columns</a></div>
  </section>
</main>"""
    notes = """<div class="note" style="left:62rem;top:12rem;max-width:18rem">The phase's form, a page rather than a dialog. Once started, a change saves as one step, as editing a phase does now: refused where a result no longer fits, naming those matches.</div>
<div class="note" style="left:62rem;top:4rem;max-width:18rem">Levels as now: basic, advanced, expert.</div>"""
    return phase_desktop("a", "Open · Groups", "8 groups · round robin", GROUP_TABS, "Settings", main, notes)


def bracket_desktop() -> str:
    seeds = [NAMES[i] for i in [0, 23, 12, 7, 4, 19, 16, 3, 2, 21, 14, 9, 6, 17, 10, 1]]
    w16 = [seeds[0], seeds[3], seeds[4], seeds[7], seeds[8], seeds[11], seeds[12], seeds[15]]

    def box(a, b, n, w=None, *, ready=False):
        def side(x):
            if x is None:
                return '<div class="small muted" style="padding:2px var(--s2)">winner of …</div>'
            if w == x:
                st, tick = "font-weight:700", "✓ "
            elif w:
                st, tick = "color:var(--text-muted)", ""
            else:
                st, tick = "font-weight:600", ""
            return f'<div class="small" style="padding:2px var(--s2);{st}">{tick}{x}</div>'

        border = "2px solid var(--accent)" if ready else "1px solid var(--border)"
        tag = " · ready" if ready else ""
        return (
            f'<div style="background:var(--surface);border:{border};border-radius:var(--radius);box-shadow:var(--shadow-1);min-width:11rem">'
            f'<div class="xs muted" style="padding:2px var(--s2);border-bottom:1px solid var(--border)">Match {n}{tag}</div>{side(a)}{side(b)}</div>'
        )

    cols = [
        ("Round of 16", "".join(box(seeds[2 * i], seeds[2 * i + 1], 49 + i, w16[i]) for i in range(8))),
        ("Quarterfinals", box(w16[0], w16[1], 57, w16[0]) + box(w16[2], w16[3], 58, w16[2]) + box(w16[4], w16[5], 59, ready=True) + box(w16[6], w16[7], 60, ready=True)),
        ("Semifinals", box(w16[0], w16[2], 61, ready=True) + box(None, None, 62)),
        ("Final", box(None, None, 63)),
    ]
    grid = "".join(
        f'<div style="display:flex;flex-direction:column"><div class="section-label" style="margin:0 0 var(--s2)">{t}</div>'
        f'<div style="display:flex;flex-direction:column;justify-content:space-around;flex:1;gap:var(--s2)">{c}</div></div>'
        for t, c in cols
    )
    main = f"""<main class="page">
  <div class="toolbar" style="margin-bottom:var(--s3)"><span class="small muted">16 players · places 1–2 of each group</span><span style="margin-left:auto"><span class="btn quiet">{icon("screen")} Fit to screen</span></span></div>
  <section class="card" style="display:grid;grid-template-columns:repeat(4,max-content);gap:var(--s6);overflow:auto;min-height:44rem">{grid}</section>
</main>"""
    notes = """<div class="note" style="left:56rem;top:12rem;max-width:18rem">The bracket is a knockout's first view; results are entered in its boxes as now; ready matches framed.</div>
<div class="note" style="left:56rem;top:3.6rem;max-width:18rem">Standings too: the places the bracket gives so far, as a table.</div>"""
    html = phase_desktop("c", "Open · Knockout", "16 · single elimination · quarterfinals", KO_TABS, "Bracket", main, notes)
    return html.replace('<span class="state"><span class="ring"></span></span>Knockout<span class="meta">waits</span>', '<span class="state"><span class="live"></span></span>Knockout<span class="meta">Quarterfinals</span>').replace("Round 2/3</span>", "done</span>", 1)


def standings_desktop() -> str:
    compared = "".join(
        f"<tr{' class=cut' if i == 3 else ''}><td class='rank'>{i + 1}</td><td class='name'>{NAMES[4 * i + 1]}</td><td>{'ABCDEFGH'[i]}</td><td><b>3</b></td><td>+{8 - i}</td></tr>"
        for i in range(8)
    )
    main = (
        '<main class="page" style="display:grid;grid-template-columns:repeat(auto-fit,minmax(22rem,1fr));gap:var(--s4);align-items:start">'
        + "".join(group_table(g, i * 4) for i, g in enumerate("ABCDEFGH"))
        + '<section class="card" style="grid-column:1/-1"><div class="card-head"><h2>Second places compared</h2><span class="small muted">the best 4 of them go on</span></div>'
        + f"<table><thead><tr><th>#</th><th class='name'>Name</th><th>Group</th><th>Pts</th><th>Diff</th></tr></thead><tbody>{compared}</tbody></table></section>"
        + "</main>"
    )
    notes = '<div class="note" style="left:44rem;top:3.6rem;max-width:22rem">Every group side by side; where a cut goes through a rank of the groups, the rows compared below them.</div>'
    return phase_desktop("a", "Open · Groups", "8 groups · round robin", GROUP_TABS, "Standings", main, notes)


PAGES["phase-standings-desktop"] = standings_desktop
PAGES["phase-cross-desktop"] = cross_desktop
PAGES["phase-rounds-desktop"] = rounds_desktop
PAGES["phase-players-desktop"] = players_desktop
PAGES["phase-settings-desktop"] = settings_desktop
PAGES["phase-bracket-desktop"] = bracket_desktop


# ---------------------------------------------------------------- v2: the whole hierarchy (tournament › competition › phase › group)

LIVE = '<span class="state"><span class="live"></span></span>'
RING = '<span class="state"><span class="ring"></span></span>'
CHECK = '<span class="state" style="color:var(--accent)">' + icon("check") + "</span>"
KO_TABS = ["Bracket", "Standings", "Rounds", "Players", "Settings"]


def floor_sidebar(current: str) -> str:
    """The sidebar of a tournament of two competitions (replaces the earlier one)."""

    def item(key, label, ico, meta="", sub=False):
        cur = ' aria-current="page"' if key == current else ""
        meta_html = f'<span class="meta">{meta}</span>' if meta else ""
        pad = ' style="padding-left:var(--s5)"' if sub else ""
        return f'<a class="nav-item" href="#"{cur}{pad}>{ico}{label}{meta_html}</a>'

    return f"""<nav class="sidebar" aria-label="Tournament">
  <a class="back" href="#">{icon("back")} All tournaments</a>
  <div class="competition"><h1>Spring Open</h1><div class="small muted">96 entrants · 2 competitions · 6 courts</div></div>
  {item("overview", "Overview", icon("home"))}
  {item("matches", "Matches", icon("list"), "14 ready")}
  {item("entrants", "Entrants", icon("users"), "96")}
  <div class="nav-label">Open · 64</div>
  {item("a", "Groups", LIVE, "Round 2/3", True)}
  {item("c", "Knockout", RING, "waits", True)}
  {item("ro", "Ranking", icon("trophy"), "", True)}
  <div class="nav-label">Seniors · 32</div>
  {item("b", "Swiss", LIVE, "Round 4/5", True)}
  {item("rs", "Ranking", icon("trophy"), "", True)}
  <a class="nav-item add" href="#">{icon("plus")} Add competition</a>
  <div class="bottom">
    <a class="nav-item" href="#">{icon("screen")} Display for players</a>
    <a class="nav-item" href="#">{icon("export")} Export</a>
  </div>
</nav>"""


def chess_sidebar(current: str) -> str:
    def item(key, label, ico, meta=""):
        cur = ' aria-current="page"' if key == current else ""
        meta_html = f'<span class="meta">{meta}</span>' if meta else ""
        return f'<a class="nav-item" href="#"{cur}>{ico}{label}{meta_html}</a>'

    return f"""<nav class="sidebar" aria-label="Tournament">
  <a class="back" href="#">{icon("back")} All tournaments</a>
  <div class="competition"><h1>City Open</h1><div class="small muted">40 players · 20 boards</div></div>
  {item("overview", "Overview", icon("home"))}
  {item("matches", "Round 4", icon("list"), "8 open")}
  {item("entrants", "Entrants", icon("users"), "40")}
  <div class="nav-label">Phases</div>
  {item("swiss", "Swiss system", LIVE, "Round 4/7")}
  <a class="nav-item add" href="#">{icon("plus")} Add phase</a>
  <div class="nav-label">Results</div>
  {item("ranking", "Ranking", icon("trophy"))}
  <div class="bottom">
    <a class="nav-item" href="#">{icon("screen")} Display for players</a>
    <a class="nav-item" href="#">{icon("export")} Export</a>
  </div>
</nav>"""


def desk(sidebar_html, title, sub, main, notes="", *, tabs=None, tab=None, page_title=None):
    tab_html = ""
    if tabs:
        tab_html = '<nav class="tabs">' + "".join(
            f'<a href="#"{" aria-current=page" if t == tab else ""}>{t}</a>' for t in tabs
        ) + "</nav>"
    return page(page_title or title, f"""<div class="app">
{sidebar_html}
<div class="content">
<header class="topbar">
  <div class="title"><h2>{title}</h2><span class="muted">{sub}</span></div>
  <div class="actions"><span class="btn quiet">{icon("undo")} Undo</span><span class="btn quiet">{icon("redo")} Redo</span></div>
</header>
{tab_html}
{main}
</div>
</div>
{notes}""")


# ---------------------------------------------------------------- desktop: the tournament's places


def overview_tournament() -> str:
    def phase_row(state, name, sub, pct, action=""):
        return (
            f'<div style="display:grid;grid-template-columns:auto 10rem 1fr 12rem auto;gap:var(--s3);align-items:center;padding:var(--s2) 0">'
            f'{state}<b>{name}</b><div class="progress"><span style="width:{pct}%"></span></div><span class="small muted">{sub}</span>{action}</div>'
        )

    main = f"""<main class="page" style="display:grid;grid-template-columns:minmax(0,3fr) minmax(0,2fr);gap:var(--s5);align-items:start">
  <div style="display:grid;gap:var(--s4)">
    <section class="card"><div class="card-head"><h2>Open</h2><span class="muted small">64 entrants</span></div>
      {phase_row(LIVE, "Groups", "round 2 of 3 · 30 of 96 open", 69)}
      {phase_row(RING, "Knockout", "best 16 · after Groups", 0)}
    </section>
    <section class="card"><div class="card-head"><h2>Seniors</h2><span class="muted small">32 entrants</span></div>
      {phase_row(LIVE, "Swiss", "round 4 of 5 · 3 of 16 open", 75)}
    </section>
  </div>
  <div style="display:grid;gap:var(--s4)">
    <section class="card"><div class="card-head"><h2>Needs you now</h2><span class="muted small">3</span></div>
      <ul style="list-style:none;margin:0;padding:0;display:grid;gap:var(--s3)">
        <li style="display:flex;gap:var(--s3);align-items:center"><span class="chip accent">Due</span><div style="flex:1"><b>Seniors · Swiss: round 5</b><div class="small muted">to pair once 3 matches are in</div></div><span class="btn" style="opacity:.55">Pair</span></li>
        <li style="display:flex;gap:var(--s3);align-items:center"><span class="chip warn">Free</span><div style="flex:1"><b>Courts 3 and 5 are free</b><div class="small muted">14 matches ready</div></div><span class="btn">Matches</span></li>
        <li style="display:flex;gap:var(--s3);align-items:center"><span class="chip">Tie</span><div style="flex:1"><b>Open · Group B: places 2 and 3</b><div class="small muted">decided by lot unless played off</div></div><span class="btn quiet">View</span></li>
      </ul></section>
  </div>
</main>"""
    notes = '<div class="note" style="left:44rem;top:3.6rem;max-width:22rem">The tournament\'s home: each competition with its phases, and what needs the organiser now across all of them. With one competition its card is the page.</div>'
    return desk(floor_sidebar("overview"), "Overview", "Spring Open", main, notes, page_title="Overview of a tournament")


def entrants_tournament() -> str:
    rows = ""
    for i, n in enumerate(NAMES[:14]):
        comps = '<span class="chip">Open</span>' if i % 3 else '<span class="chip">Open</span> <span class="chip">Seniors</span>'
        status = ""
        if i == 5:
            status = '<span class="chip warn">absent: Seniors · Swiss, rounds 4–5</span>'
        if i == 11:
            status = '<span class="chip">withdrew from Open</span>'
        rows += (
            f"<tr><td class='name'>{n}</td><td>{2200 - i * 17}</td><td style='text-align:left'>{comps}</td>"
            f"<td style='text-align:left'>{status}</td><td><span class='btn quiet icon-only'>{icon('pencil')}</span><span class='btn quiet icon-only'>{icon('more')}</span></td></tr>"
        )
    main = f"""<main class="page">
  <section class="card">
    <div class="toolbar"><div class="entry" style="margin:0;flex:1">Find an entrant</div><span class="select">All competitions {icon("chev")}</span><span class="btn">{icon("plus")} Add</span></div>
    <table><thead><tr><th class="name">Name</th><th>Rating</th><th style="text-align:left">Plays in</th><th style="text-align:left">Status</th><th></th></tr></thead><tbody>{rows}</tbody></table>
  </section>
</main>"""
    notes = '<div class="note" style="left:44rem;top:3.6rem;max-width:22rem">The people of the tournament, once each, with the competitions they play in. Absences are set in a phase\'s Players and shown here.</div>'
    return desk(floor_sidebar("entrants"), "Entrants", "96", main, notes, page_title="Entrants of a tournament")


def ranking_desktop() -> str:
    rows = ""
    for i in range(16):
        place = f"{i + 1}" if i < 4 else ("5–8" if i < 8 else "9–16")
        how = ["Final, won", "Final", "Semifinal", "Semifinal"][i] if i < 4 else ("Quarterfinal" if i < 8 else "Round of 16")
        state = '<span class="muted">open</span>' if i < 8 else ""
        rows += f"<tr><td class='rank'>{place}</td><td class='name'>{NAMES[(i * 5) % len(NAMES)]}</td><td style='text-align:left'>Knockout: {how}</td><td>{state}</td></tr>"
    main = f"""<main class="page" style="max-width:60rem">
  <section class="card"><div class="card-head"><h2>Ranking of the Open</h2><span class="chip warn">provisional</span></div>
    <table><thead><tr><th>#</th><th class="name">Name</th><th style="text-align:left">Decided by</th><th></th></tr></thead><tbody>{rows}
    <tr><td class='rank'>17–24</td><td class='name' colspan=3 style='color:var(--text-muted)'>third places of the groups, by the groups' standings …</td></tr></tbody></table>
  </section>
</main>"""
    notes = '<div class="note" style="left:44rem;top:3.6rem;max-width:22rem">A competition\'s ranking: every entrant\'s place, from the last phase each reached. "Standings" stay a phase\'s table.</div>'
    return desk(floor_sidebar("ro"), "Open · Ranking", "provisional", main, notes, page_title="Ranking of a competition")


# ---------------------------------------------------------------- the round at once (chess)


def board_line(n, w, b, res=None):
    if res:
        sw = "font-weight:600" if res == "1–0" else "color:var(--text-muted)"
        sb = "font-weight:600" if res == "0–1" else "color:var(--text-muted)"
        if res == "½–½":
            sw = sb = ""
        return (
            '<li class="match done" style="grid-template-columns:4.5rem minmax(0,1fr) 4rem minmax(0,1fr) 5rem">'
            f'<span class="no">Board {n}</span><span style="text-align:right;{sw}">{w}</span><b style="text-align:center">{res}</b>'
            f'<span style="{sb}">{b}</span><span class="end"><span class="btn quiet icon-only">{icon("pencil")}</span></span></li>'
        )
    return (
        '<li class="match" style="grid-template-columns:4.5rem minmax(0,1fr) auto auto auto minmax(0,1fr) 5rem">'
        f'<span class="no">Board {n}</span><span class="a">{w}</span><span class="btn win" style="grid-column:3">Wins</span>'
        f'<span class="btn win" style="grid-column:4">Draw</span><span class="btn win" style="grid-column:5">Wins</span><span class="b">{b}</span>'
        f'<span class="end"><span class="btn quiet icon-only">{icon("more")}</span></span></li>'
    )


CHESS_RES = {1: "1–0", 2: "½–½", 4: "0–1", 5: "1–0", 7: "1–0", 8: "½–½", 9: "0–1", 10: "1–0", 12: "1–0", 13: "0–1", 15: "½–½", 16: "1–0"}


def round_desktop() -> str:
    open_boards = "".join(board_line(n, NAMES[n - 1], NAMES[n + 19]) for n in range(1, 21) if n not in CHESS_RES)
    done_boards = "".join(board_line(n, NAMES[n - 1], NAMES[n + 19], CHESS_RES[n]) for n in sorted(CHESS_RES))
    main = f"""<main class="page" style="display:grid;grid-template-columns:minmax(0,3fr) minmax(16rem,1fr);gap:var(--s5);align-items:start">
  <section class="card">
    <div class="toolbar"><span class="btn icon-only">{icon("left")}</span><span class="select">Round 4 of 7 {icon("chev")}</span><span class="btn icon-only" style="opacity:.4">{icon("right")}</span><span class="segmented"><span class="on">Open · 8</span><span>All 20 boards</span></span><span class="entry" style="margin:0;flex:1">{icon("keyboard")} Type a result: <b style="color:var(--text)">3 1</b>, <b style="color:var(--text)">3 =</b> or a name <kbd>/</kbd></span></div>
    <ul class="matches" style="margin-top:var(--s3)">{open_boards}</ul>
    <div class="section-label">Finished · 12</div>
    <ul class="matches">{done_boards}</ul>
  </section>
  <div style="display:grid;gap:var(--s4)">
    <section class="card"><div class="card-head"><h2>Round 4</h2><span class="muted small">since 14:00</span></div>
      <div style="font-size:var(--fs-xl);font-weight:700">12 <span class="muted" style="font-size:var(--fs-md)">of 20 boards finished</span></div>
      <div class="progress" style="margin:var(--s3) 0"><span style="width:60%"></span></div>
      <span class="btn primary" style="width:100%;opacity:.55">Pair round 5</span>
      <div class="xs muted" style="margin-top:var(--s2)">once every board has its result</div>
    </section>
    <section class="card"><h3 style="margin-bottom:var(--s2)">Not playing this round</h3>
      <div class="small">Bye: Quentin Müller (1 point)</div><div class="small">Absent: Frank Schwarz (0 points)</div>
    </section>
  </div>
</main>"""
    notes = """<div class="note" style="left:44rem;top:3.6rem;max-width:22rem">A round at once (chess): the floor is the round being played, by board; no queue and no free places. The boards follow the pairing.</div>
<div class="note" style="right:1rem;top:24rem;max-width:16rem">When the round is done, pairing the next is the one thing to do.</div>
<div class="note" style="left:20rem;top:8.5rem;max-width:17rem">Earlier rounds by the stepper: their results to read and correct; the next round once paired. It opens on the round being played.</div>
<div class="note" style="left:1rem;top:13rem;max-width:14rem">One competition, one phase: the tournament's levels stay out of sight; Matches is named after the round.</div>"""
    return desk(chess_sidebar("matches"), "Round 4", "City Open · Swiss system · round 4 of 7", main, notes, page_title="The floor of a round at once")


# ---------------------------------------------------------------- phones


def mphone(title, sub, main, *, bar, tabs=None, tab=None, notes="", chev=True, back=True, overlay="", actions=True):
    tab_html = ""
    if tabs:
        tab_html = '<nav class="tabs" style="overflow-x:auto;white-space:nowrap;scrollbar-width:none">' + "".join(
            f'<a href="#"{" aria-current=page" if t == tab else ""}>{t}</a>' for t in tabs
        ) + "</nav>"
    back_html = f'<span class="btn quiet icon-only">{icon("back")}</span>' if back else '<span style="width:.5rem"></span>'
    acts = (
        f'<span class="btn quiet icon-only">{icon("undo")}</span><span class="btn quiet icon-only">{icon("redo")}</span><span class="btn quiet icon-only">{icon("more")}</span>'
        if actions else f'<span class="btn quiet icon-only">{icon("more")}</span>'
    )
    return f"""<div class="phone">
<header class="topbar">
  {back_html}
  <div class="switcher"><span class="name">{title} {icon("chev") if chev else ""}</span><span class="phase" style="color:var(--text-muted)">{sub}</span></div>
  <div class="actions">{acts}</div>
</header>
{tab_html}
<main class="page" style="display:grid;gap:var(--s3);align-content:start">
{main}
</main>
{bar}
</div>
{overlay}
{notes}"""


def chips(items, on):
    return '<div style="display:flex;gap:var(--s2);overflow-x:auto;scrollbar-width:none;padding-bottom:var(--s1)">' + "".join(
        f'<span class="btn{" primary" if x == on else ""}" style="min-width:2.75rem;justify-content:center;white-space:nowrap">{x}</span>'
        for x in items
    ) + "</div>"


def chess_bar(current):
    def tab(key, label, ico):
        cur = ' aria-current="page"' if key == current else ""
        return f'<a href="#"{cur}>{icon(ico)}<span>{label}</span></a>'

    return f"""<nav class="bottom-tabs">
  {tab("overview", "Overview", "home")}
  {tab("matches", "Round 4", "list")}
  {tab("phases", "Phases", "table")}
  {tab("entrants", "Entrants", "users")}
</nav>"""


def m_overview() -> str:
    def comp(name, rows):
        return f'<section class="card" style="padding:var(--s4)"><h3 style="margin-bottom:var(--s2)">{name}</h3>{rows}</section>'

    def prow(state, name, sub, pct):
        return (
            f'<div style="display:grid;grid-template-columns:auto 1fr auto;gap:var(--s2);align-items:center;padding:var(--s2) 0">{state}<b class="small">{name}</b><span class="xs muted">{sub}</span>'
            f'<div class="progress" style="grid-column:2/4"><span style="width:{pct}%"></span></div></div>'
        )

    main = f"""<section class="card" style="padding:var(--s4)">
    <h3 style="margin-bottom:var(--s3)">Needs you now</h3>
    <div style="display:grid;gap:var(--s3)">
      <div style="display:flex;gap:var(--s2);align-items:center"><div style="flex:1"><b class="small">Courts 3 and 5 are free</b><div class="xs muted">14 matches ready</div></div><span class="btn">Matches</span></div>
      <div style="display:flex;gap:var(--s2);align-items:center"><div style="flex:1"><b class="small">Seniors · Swiss: round 5</b><div class="xs muted">to pair once 3 matches are in</div></div><span class="btn" style="opacity:.55">Pair</span></div>
    </div></section>
  {comp("Open", prow(LIVE, "Groups", "round 2 of 3", 69) + prow(RING, "Knockout", "waits", 0))}
  {comp("Seniors", prow(LIVE, "Swiss", "round 4 of 5", 75))}"""
    notes = '<div class="note" style="left:1rem;bottom:5.5rem;max-width:20rem">The bar is the tournament\'s, the same everywhere: Overview, Matches (the floor), Competitions (Phases where there is one), Entrants.</div>'
    return page("Phone: overview", mphone("Spring Open", "2 competitions", main, bar=floor_bar("overview"), chev=False, notes=notes))


def m_floor() -> str:
    def court_card(no, where, a, b, court):
        return f"""<div class="phone-match"><span class="no">Match {no} · {where} · <span style="color:var(--live)">court {court}</span></span>
<span class="n">{a}</span><span class="btn win">Wins</span>
<span class="n">{b}</span><span class="btn win">Wins</span>
<span class="btn quiet" style="justify-self:start;padding:0">{icon("more")} Other result</span></div>"""

    def ready_card(no, where, a, b, why):
        return f"""<div class="phone-match"><span class="no">Match {no} · {where}</span>
<span class="n">{a}</span><span></span>
<span class="n">{b}</span><span class="btn">{icon("court")} To court</span>
<span class="xs" style="grid-column:1/-1;color:var(--accent);font-weight:600">{why}</span></div>"""

    main = f"""<div class="toolbar"><span class="segmented"><span class="on">Ready · 14</span><span>All open</span></span><span class="select">{icon("filter")} All {icon("chev")}</span></div>
  <div class="section-label" style="margin:0">On court · 4</div>
  {court_card(31, "Open · Group C", NAMES[8], NAMES[28], 1)}
  <div class="section-label" style="margin:0">Ready · most urgent first</div>
  {ready_card(34, "Open · Group F, round 2 of 5", NAMES[3], NAMES[23], "Dave Müller has 4 matches left")}
  {ready_card(49, "Seniors · Swiss, round 4", NAMES[5], NAMES[25], "round 5 waits for 3 matches")}
  <div class="card" style="padding:var(--s3) var(--s4);display:flex;justify-content:space-between"><b class="small">Waiting · 38</b><span class="muted">{icon("chev")}</span></div>"""
    notes = '<div class="note" style="left:9rem;top:3.6rem;max-width:14rem">Matches of every competition; the filter is a tree: competition › phase › group.</div>'
    return page("Phone: the floor", mphone("Matches", "2 courts free", main, bar=floor_bar("matches"), chev=False, notes=notes))


def m_entrants() -> str:
    rows = ""
    for i, n in enumerate(NAMES[:9]):
        comps = "Open" if i % 3 else "Open, Seniors"
        status = ""
        if i == 5:
            status = '<div><span class="chip warn">absent: Seniors, rounds 4–5</span></div>'
        rows += (
            f'<div style="display:flex;gap:var(--s2);align-items:center;padding:var(--s2) 0;border-bottom:1px solid var(--border)">'
            f'<span style="flex:1"><b class="small">{n}</b> <span class="xs muted">{2200 - i * 17}</span><div class="xs muted">{comps}</div>{status}</span>'
            f'<span class="btn quiet icon-only">{icon("more")}</span></div>'
        )
    main = f"""<div class="toolbar"><div class="entry" style="margin:0;flex:1">Find an entrant</div><span class="btn icon-only">{icon("plus")}</span></div>
  <section class="card" style="padding:var(--s2) var(--s4)">{rows}</section>"""
    notes = '<div class="note" style="left:9rem;top:3.6rem;max-width:14rem">Everyone of the tournament, once; renaming, rating and withdrawing in the row\'s menu.</div>'
    return page("Phone: entrants", mphone("Entrants", "96 · Spring Open", main, bar=floor_bar("entrants"), chev=False, notes=notes))


def m_switcher() -> str:
    def place(label, sub, ico, cur=False):
        style = "background:var(--accent-subtle);color:var(--accent)" if cur else ""
        return f'<a class="nav-item" href="#" style="padding:var(--s2) var(--s3);{style}">{ico}<span style="flex:1"><b>{label}</b><br><span class="xs muted">{sub}</span></span></a>'

    sheet = f"""<div style="position:fixed;left:0;right:0;bottom:4.2rem;background:var(--surface);border-radius:1rem 1rem 0 0;padding:var(--s3) var(--s3) var(--s4);box-shadow:var(--shadow-2)">
  <div style="width:2.5rem;height:.3rem;border-radius:1rem;background:var(--border);margin:0 auto var(--s2)"></div>
  <div class="nav-label" style="padding-top:0">Open</div>
  {place("Groups", "running · round 2 of 3", LIVE, cur=True)}
  {place("Knockout", "waits for Groups", RING)}
  {place("Ranking", "of the Open, provisional", icon("trophy"))}
  <a class="nav-item" href="#" style="padding:var(--s3);border-top:1px solid var(--border);border-radius:0;margin-top:var(--s2)">{icon("table")}<b style="flex:1">All competitions</b>{icon("right")}</a>
</div>"""
    shade = '<div style="position:fixed;inset:0 0 4.2rem 0;background:rgb(0 0 0 / 35%)"></div>'
    notes = '<div class="note" style="left:1rem;top:5rem;max-width:20rem">The tab opens the phase last seen; its title opens this sheet: the phases of its competition and its ranking, then all competitions. With one competition the tab is Phases and the last line is left out.</div>'
    main = group_table("C", 8, compact=True)
    return page("Phone: switching phase", mphone("Groups", "Open · 8 groups", main, bar=floor_bar("phases"), tabs=GROUP_TABS, tab="Standings", back=False, actions=False, overlay=shade + sheet, notes=notes))


def m_standings() -> str:
    main = chips(list("ABCDEFGH") + ["All"], "C") + group_table("C", 8, compact=True) + """
  <section class="card" style="padding:var(--s3) var(--s4)"><div class="card-head" style="margin:0"><h3>Second places compared</h3><span class="xs muted">best 4 go on</span></div></section>"""
    notes = '<div class="note" style="left:1rem;top:19rem;max-width:21rem">The same view as on a wide screen, one group at a time: picking a group (or swiping) narrows it; with one group there are no chips.</div>'
    return page("Phone: standings", mphone("Groups", "Open · round 2 of 3", main, bar=floor_bar("phases"), tabs=GROUP_TABS, tab="Standings", chev=False, actions=False, notes=notes))


def m_cross() -> str:
    m = group_members("F")
    res = [["", "1–0", "½", "1–0", "1–0"], ["0–1", "", "1–0", "", "1–0"], ["½", "0–1", "", "1–0", ""], ["0–1", "", "0–1", "", "0–1"], ["0–1", "0–1", "", "1–0", ""]]
    head = "".join(f"<th style='text-align:center;padding:2px'>{i + 1}</th>" for i in range(5))
    rows = ""
    for i, name in enumerate(m):
        cells = "".join(
            "<td style='background:var(--hover)'></td>" if i == j else f"<td style='text-align:center;padding:2px'>{res[i][j] or '·'}</td>"
            for j in range(5)
        )
        rows += f"<tr><td class='rank'>{i + 1}</td><td class='name'>{name.split()[0]} {name.split()[1][0]}.</td>{cells}<td><b>{[3.5, 2, 1.5, 1, 1][i]:g}</b></td></tr>"
    table = f'<section class="card" style="padding:var(--s3)"><div class="card-head" style="margin-bottom:var(--s2)"><h3>Group F</h3><span class="xs muted">5 players</span></div><table class="small"><thead><tr><th>#</th><th class="name">Name</th>{head}<th>Pts</th></tr></thead><tbody>{rows}</tbody></table></section>'
    main = chips(list("ABCDEFGH") + ["All"], "F") + table
    notes = '<div class="note" style="left:1rem;top:23rem;max-width:21rem">The group picked stays while switching tabs. Where a cross table is too wide (a group of 10), it scrolls sideways with the names held.</div>'
    return page("Phone: cross table", mphone("Groups", "Open · round 2 of 3", main, bar=floor_bar("phases"), tabs=GROUP_TABS, tab="Cross table", chev=False, actions=False, notes=notes))


def m_rounds() -> str:
    m = group_members("F")

    def done(a, b, w):
        return (
            f'<div class="small" style="display:flex;gap:var(--s2);padding:var(--s1) 0;border-bottom:1px solid var(--border)">'
            f'<span style="flex:1"><b>✓ {w}</b> <span class="muted">– {b if w == a else a}</span></span><span class="btn quiet icon-only">{icon("pencil")}</span></div>'
        )

    main = chips(list("ABCDEFGH") + ["All"], "F") + f"""<section class="card" style="padding:var(--s3) var(--s4)">
    <div class="card-head" style="margin:0"><h3>Group F</h3><span style="display:flex;gap:var(--s1);align-items:center"><span class="xs muted">round 2 of 5</span><span class="btn quiet icon-only">{icon("more")}</span></span></div>
    <div class="section-label" style="margin:var(--s2) 0 var(--s1)">Round 1 · finished</div>
    {done(m[0], m[4], m[0])}{done(m[1], m[3], m[3])}
    <div class="xs muted">Bye: {m[2]}</div>
    <div class="section-label" style="margin:var(--s3) 0 var(--s1)">Round 2 · playing</div>
    <div class="phone-match" style="box-shadow:none;border:1px solid var(--border)"><span class="no">Match 53</span><span class="n">{m[4]}</span><span class="btn win">Wins</span><span class="n">{m[3]}</span><span class="btn win">Wins</span></div>
    <div class="phone-match" style="box-shadow:none;border:1px solid var(--border);margin-top:var(--s2)"><span class="no">Match 54</span><span class="n">{m[0]}</span><span class="btn win">Wins</span><span class="n">{m[2]}</span><span class="btn win">Wins</span></div>
    <div class="xs muted" style="margin-top:var(--s1)">Bye: {m[1]}</div>
    <div class="section-label" style="margin:var(--s3) 0 var(--s1)">Rounds 3–5</div>
    <div class="xs muted">6 matches, 3 byes {icon("chev")}</div>
  </section>"""
    notes = '<div class="note" style="left:1rem;bottom:5.5rem;max-width:21rem">The group\'s card as on a wide screen; its menu changes or unpairs its round.</div>'
    return page("Phone: rounds", mphone("Groups", "Open · round 2 of 3", main, bar=floor_bar("phases"), tabs=GROUP_TABS, tab="Rounds", chev=False, actions=False, notes=notes))


def m_players() -> str:
    absences = "".join(
        f'<div style="display:flex;gap:var(--s2);align-items:center;padding:var(--s2) 0;border-bottom:1px solid var(--border)"><span style="flex:1"><b class="small">{n}</b><div class="xs muted">{w}</div></span><span class="btn quiet icon-only">{icon("pencil")}</span></div>'
        for n, w in [("Frank Schwarz", "absent in rounds 4–5"), ("Leonie Pichler", "half-point bye, round 5")]
    )
    who = "".join(f'<div class="small" style="display:flex;padding:var(--s2) 0;border-bottom:1px solid var(--border)"><span style="flex:1">{n}</span><span class="muted">{2100 - i * 23}</span></div>' for i, n in enumerate(NAMES[:4]))
    main = f"""<section class="card" style="padding:var(--s3) var(--s4)"><div class="card-head" style="margin-bottom:var(--s1)"><h3>Absences</h3><span class="btn">{icon("plus")} Mark absent</span></div>{absences}</section>
  <section class="card" style="padding:var(--s3) var(--s4)"><h3>Joined late</h3><div class="small"><b>Nora Huber</b> <span class="muted">from round 3</span></div></section>
  <section class="card" style="padding:var(--s3) var(--s4)"><div class="card-head" style="margin-bottom:var(--s1)"><h3>Who plays</h3><span class="xs muted">32</span></div>{who}</section>"""
    return page("Phone: players", mphone("Swiss", "Seniors · round 4 of 5", main, bar=floor_bar("phases"), tabs=GROUP_TABS, tab="Players", chev=False, actions=False))


def m_settings() -> str:
    def field(label, value, changed=False):
        mark = ' <span class="chip accent">changed</span>' if changed else ""
        return f'<div style="display:grid;gap:var(--s1);padding:var(--s2) 0"><label class="small" style="font-weight:600">{label}{mark}</label><span class="select" style="justify-content:space-between">{value} {icon("chev")}</span></div>'

    main = f"""<div class="toolbar"><span class="segmented"><span class="on">Basic</span><span>Advanced</span><span>Expert</span></span></div>
  <section class="card" style="padding:var(--s3) var(--s4)"><h3>Phase</h3>{field("Name", "Groups")}{field("Format", "Round robin")}{field("Groups", "8")}</section>
  <section class="card" style="padding:var(--s3) var(--s4)"><h3>How a match is played</h3>{field("Match format", "Best of 3 games to 21", True)}</section>
  <div style="position:sticky;bottom:0;display:flex;gap:var(--s2);justify-content:end;padding:var(--s2) 0;background:var(--bg)"><span class="btn quiet">Discard</span><span class="btn primary">Save</span></div>"""
    notes = '<div class="note" style="left:1rem;top:9.5rem;max-width:21rem">Tabs that do not fit scroll sideways; Settings is the last.</div>'
    return page("Phone: settings", mphone("Groups", "Open · round 2 of 3", main, bar=floor_bar("phases"), tabs=["Cross table", "Rounds", "Players", "Settings"], tab="Settings", chev=False, actions=False, notes=notes))


def m_bracket() -> str:
    def box(n, a, b, w=None, ready=False):
        def side(x):
            if x is None:
                return '<div class="xs muted" style="padding:2px var(--s2)">winner of …</div>'
            st = "font-weight:700" if w == x else ("color:var(--text-muted)" if w else "font-weight:600")
            return f'<div class="small" style="padding:2px var(--s2);{st}">{"✓ " if w == x else ""}{x}</div>'

        border = "2px solid var(--accent)" if ready else "1px solid var(--border)"
        return f'<div style="background:var(--surface);border:{border};border-radius:var(--radius);width:10.5rem"><div class="xs muted" style="padding:2px var(--s2);border-bottom:1px solid var(--border)">Match {n}{" · ready" if ready else ""}</div>{side(a)}{side(b)}</div>'

    qf = box(57, NAMES[0], NAMES[7], NAMES[0]) + box(58, NAMES[4], NAMES[3], NAMES[4]) + box(59, NAMES[2], NAMES[9], ready=True) + box(60, NAMES[6], NAMES[1], ready=True)
    sf = box(61, NAMES[0], NAMES[4], ready=True) + box(62, None, None)
    col = lambda t, c: f'<div style="display:flex;flex-direction:column;gap:var(--s2)"><div class="section-label" style="margin:0">{t}</div><div style="display:flex;flex-direction:column;justify-content:space-around;flex:1;gap:var(--s3)">{c}</div></div>'
    main = chips(["Round of 16", "Quarterfinals", "Semifinals", "Final"], "Quarterfinals") + f"""
  <div style="display:flex;gap:var(--s4);overflow:hidden;min-height:25rem">{col("Quarterfinals", qf)}{col("Semifinals", sf)}</div>"""
    notes = '<div class="note" style="left:1rem;bottom:5.5rem;max-width:21rem">The bracket scrolls sideways, a stage and the next in sight; the chips jump to a stage, as the groups\' do.</div>'
    return page("Phone: bracket", mphone("Knockout", "Open · quarterfinals", main, bar=floor_bar("phases"), tabs=KO_TABS, tab="Bracket", chev=False, actions=False, notes=notes))


def m_ranking() -> str:
    rows = ""
    for i in range(12):
        place = f"{i + 1}" if i < 4 else ("5–8" if i < 8 else "9–16")
        how = ["Final", "Final", "Semifinal", "Semifinal"][i] if i < 4 else ("Quarterfinal" if i < 8 else "Round of 16")
        rows += f"<tr><td class='rank'>{place}</td><td class='name'>{NAMES[(i * 5) % len(NAMES)]}<div class='xs muted' style='font-weight:400'>Knockout: {how}</div></td></tr>"
    main = f'<section class="card" style="padding:var(--s3) var(--s4)"><div class="card-head" style="margin-bottom:var(--s1)"><h3>Open</h3><span class="chip warn">provisional</span></div><table><tbody>{rows}</tbody></table></section>'
    notes = '<div class="note" style="left:9rem;top:3.6rem;max-width:14rem">A ranking is a place of the Phases sheet, under its competition; no tabs.</div>'
    return page("Phone: ranking", mphone("Ranking", "Open · provisional", main, bar=floor_bar("phases"), chev=False, actions=False, notes=notes))


def m_round() -> str:
    def board(n, w, b):
        return f"""<div class="phone-match"><span class="no">Board {n}</span>
<span class="n">{w}</span><span class="btn win">Wins</span>
<span class="n">{b}</span><span class="btn win">Wins</span>
<span class="btn quiet" style="justify-self:start;padding:0">{icon("more")} Other result</span><span class="btn win">Draw</span></div>"""

    open_ = [n for n in range(1, 21) if n not in CHESS_RES][:3]
    main = f"""<section class="card" style="padding:var(--s3) var(--s4)"><div style="display:flex;justify-content:space-between;align-items:baseline"><b>12 of 20 boards finished</b><span class="xs muted">since 14:00</span></div><div class="progress" style="margin-top:var(--s2)"><span style="width:60%"></span></div></section>
  <div class="toolbar"><span class="btn icon-only">{icon("left")}</span><span class="select">Round 4 of 7 {icon("chev")}</span><span class="btn icon-only" style="opacity:.4">{icon("right")}</span><span class="btn quiet icon-only" style="margin-left:auto">{icon("keyboard")}</span></div>
  <div class="toolbar"><span class="segmented"><span class="on">Open · 8</span><span>All boards</span></span></div>
  {"".join(board(n, NAMES[n - 1], NAMES[n + 19]) for n in open_)}"""
    notes = '<div class="note" style="left:9rem;top:3.6rem;max-width:14rem">A round at once: the floor is the round, by board; once done, Pair round 5 takes its place.</div>'
    return page("Phone: a round at once", mphone("Round 4", "City Open", main, bar=chess_bar("matches"), chev=False, notes=notes))


PAGES["overview-tournament"] = overview_tournament
PAGES["entrants-tournament"] = entrants_tournament
PAGES["ranking-desktop"] = ranking_desktop
PAGES["round-desktop"] = round_desktop
PAGES["m-overview"] = m_overview
PAGES["m-floor"] = m_floor
PAGES["m-entrants"] = m_entrants
PAGES["m-switcher"] = m_switcher
PAGES["m-standings"] = m_standings
PAGES["m-cross"] = m_cross
PAGES["m-rounds"] = m_rounds
PAGES["m-players"] = m_players
PAGES["m-settings"] = m_settings
PAGES["m-bracket"] = m_bracket
PAGES["m-ranking"] = m_ranking
PAGES["m-round"] = m_round


# ---------------------------------------------------------------- v3: tournaments of many competitions

AGES = ["U13", "U15", "U17", "U19"]
EVENTS = ["Men's singles", "Women's singles", "Men's doubles", "Women's doubles", "Mixed doubles"]


def big_comps():
    out = []
    for ai, a in enumerate(AGES):
        for ei, e in enumerate(EVENTS):
            k = ai * 5 + ei
            if k % 7 == 3:
                state, phase, pct = "done", "finished", 100
            elif k % 4 == 1:
                state, phase, pct = "wait", "starts after U13", 0
            else:
                state, phase, pct = "live", ["Groups · round 2 of 3", "Knockout · quarterfinals", "Groups · round 3 of 3"][k % 3], 30 + (k * 13) % 60
            out.append((f"{a} {e}", 8 + (k * 5) % 24, state, phase, pct))
    return out


def mark(state):
    return {"live": LIVE, "wait": RING, "done": CHECK}[state]


def big_bar(current):
    def tab(key, label, ico, badge=""):
        cur = ' aria-current="page"' if key == current else ""
        b = f' <span class="xs" style="background:var(--accent);color:var(--on-accent);border-radius:1rem;padding:0 .35rem">{badge}</span>' if badge else ""
        return f'<a href="#"{cur}>{icon(ico)}<span>{label}{b}</span></a>'

    return f"""<nav class="bottom-tabs">
  {tab("overview", "Overview", "home")}
  {tab("matches", "Matches", "list", "31")}
  {tab("comps", "Competitions", "table")}
  {tab("entrants", "Entrants", "users")}
</nav>"""


def big_sidebar(current_comp):
    rows = ""
    for name, n, state, phase, _ in big_comps()[:13]:
        if name == current_comp:
            rows += (
                f'<a class="nav-item" href="#" style="font-weight:700">{mark(state)}{name}</a>'
                f'<a class="nav-item" href="#" aria-current="page" style="padding-left:var(--s6)">{LIVE}Groups<span class="meta">2/3</span></a>'
                f'<a class="nav-item" href="#" style="padding-left:var(--s6)">{RING}Knockout</a>'
                f'<a class="nav-item" href="#" style="padding-left:var(--s6)">{icon("trophy")}Ranking</a>'
            )
        else:
            rows += f'<a class="nav-item" href="#">{mark(state)}{name}</a>'
    return f"""<nav class="sidebar" aria-label="Tournament" style="overflow:hidden">
  <a class="back" href="#">{icon("back")} All tournaments</a>
  <div class="competition"><h1>Youth Championships</h1><div class="small muted">412 entrants · 20 competitions · 12 courts</div></div>
  <a class="nav-item" href="#">{icon("home")}Overview</a>
  <a class="nav-item" href="#">{icon("list")}Matches<span class="meta">31 ready</span></a>
  <a class="nav-item" href="#">{icon("users")}Entrants<span class="meta">412</span></a>
  <div class="nav-label" style="display:flex;justify-content:space-between">Competitions · 20<a href="#" style="text-transform:none;letter-spacing:0">All</a></div>
  <div class="entry" style="margin:0 var(--s2) var(--s2);padding:var(--s1) var(--s2)">{icon("filter")} Find a competition</div>
  {rows}
</nav>"""


def competitions_desktop() -> str:
    rows = ""
    for name, n, state, phase, pct in big_comps():
        rows += (
            f"<tr><td>{mark(state)}</td><td class='name'>{name}</td><td>{n}</td><td style='text-align:left'>{phase}</td>"
            f"<td style='width:10rem'><div class='progress'><span style='width:{pct}%'></span></div></td></tr>"
        )
    main = f"""<main class="page">
  <section class="card">
    <div class="toolbar"><div class="entry" style="margin:0;flex:1">{icon("filter")} Find a competition</div>
      <span class="segmented"><span class="on">All · 20</span><span>Running · 12</span><span>Waiting · 5</span><span>Finished · 3</span></span>
      <span class="btn">{icon("plus")} Add competition</span></div>
    <table><thead><tr><th></th><th class="name">Competition</th><th>Entrants</th><th style="text-align:left">Now</th><th>Progress</th></tr></thead><tbody>{rows}</tbody></table>
  </section>
</main>"""
    notes = """<div class="note" style="left:56rem;top:3.6rem;max-width:20rem">Many competitions get a page of their own: found by name, filtered by state; each row opens the competition.</div>
<div class="note" style="left:1rem;top:31rem;max-width:14rem">The sidebar lists them one line each, the open one unfolded to its phases and ranking; it scrolls, with a search above.</div>"""
    return desk(big_sidebar("U13 Women's doubles"), "Competitions", "Youth Championships · 20", main, notes, page_title="The competitions of a large tournament")


def m_competitions() -> str:
    rows = "".join(
        f'<a class="nav-item" href="#" style="padding:var(--s2) var(--s3);border-bottom:1px solid var(--border);border-radius:0">{mark(state)}<span style="flex:1"><b class="small">{name}</b><br><span class="xs muted">{n} · {phase}</span></span>{icon("right")}</a>'
        for name, n, state, phase, _ in big_comps()[:9]
    )
    main = f"""<div class="entry" style="margin:0">{icon("filter")} Find a competition</div>
  <div class="segmented" style="align-self:start"><span class="on">All</span><span>Running</span><span>Waiting</span><span>Done</span></div>
  <section class="card" style="padding:0">{rows}</section>"""
    notes = '<div class="note" style="left:1rem;bottom:5.5rem;max-width:21rem">With several competitions the tab is Competitions: a page listing them, found by name; with one it is Phases and goes straight to the phase.</div>'
    return page("Phone: competitions", mphone("Competitions", "Youth Championships · 20", main, bar=big_bar("comps"), chev=False, actions=False, notes=notes))


def m_competition() -> str:
    def prow(state, name, sub, pct):
        return (
            f'<a class="nav-item" href="#" style="display:grid;grid-template-columns:auto 1fr auto auto;gap:var(--s2);align-items:center;padding:var(--s3) 0;border-bottom:1px solid var(--border);border-radius:0">'
            f'{state}<b class="small">{name}</b><span class="xs muted">{sub}</span>{icon("right")}'
            f'<div class="progress" style="grid-column:2/4"><span style="width:{pct}%"></span></div></a>'
        )

    main = f"""<section class="card" style="padding:var(--s2) var(--s4)">
    {prow(LIVE, "Groups", "round 2 of 3", 60)}
    {prow(RING, "Knockout", "best 8 · after Groups", 0)}
    <a class="nav-item" href="#" style="padding:var(--s3) 0;border-radius:0">{icon("trophy")}<b class="small" style="flex:1">Ranking</b><span class="xs muted">provisional</span>{icon("right")}</a>
  </section>
  <section class="card" style="padding:var(--s3) var(--s4)"><div style="display:flex;justify-content:space-between"><b class="small">Entrants</b><span class="small muted">16 {icon("right")}</span></div></section>
  <section class="card" style="padding:var(--s3) var(--s4)"><div style="display:flex;justify-content:space-between"><b class="small">Matches of this competition</b><span class="small muted">4 ready {icon("right")}</span></div></section>"""
    notes = """<div class="note" style="left:1rem;bottom:5.5rem;max-width:21rem">A competition's page: its phases, its ranking, and the tournament's Entrants and Matches narrowed to it. A phase opens from here; its back arrow returns here, the Competitions tab to the list.</div>"""
    return page("Phone: a competition", mphone("U13 Women's doubles", "16 entrants · running", main, bar=big_bar("comps"), chev=False, actions=False, notes=notes))


PAGES["competitions-desktop"] = competitions_desktop
PAGES["m-competitions"] = m_competitions
PAGES["m-competition"] = m_competition


if __name__ == "__main__":
    for name, make in PAGES.items():
        (OUT / f"{name}.html").write_text(make())
    index = "".join(f'<li><a href="{n}.html">{n}</a></li>' for n in PAGES)
    (OUT / "index.html").write_text(page("Index", f"<main class='page'><h1>Mock-ups</h1><ul>{index}</ul></main>"))
