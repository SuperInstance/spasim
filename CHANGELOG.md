# Changelog — the evolution, version by version

Each version is frozen in `versions/spasim-<v>/` and `versions/spasim-<v>.tar.gz`.
Every change below was found by playing, not by reading code.

## 0.1.0 — the reverse engineering

Faithful port: common block with a checked schema, motion, phasors, torpedoes, economy,
the full command set, a Gymnasium-style environment, JSON + feature-vector observations,
a pincher-style reflex store, an ASCII renderer. 57 tests.

## 0.2.0 — first play-test

I drove the game through the new `playtest/harness.py` and through scripted `play`
sessions. What the play-test found, and what changed:

| # | finding | fix |
|---|---|---|
| F1 | Holding `+` for 12 ticks puts a ship at x = 10¹²; speed grows tenfold per tick and the universe is ±5·10⁵. Nothing in the observation helps an agent learn "aim, boost, brake". | Observation gains `stopping_distance` (Σ 10ᵏ, k < warp). |
| F2/F4 | Every agent in a 300-tick melee scored exactly 2.500. The −0.5 was a *revolt*: every planet starts at a living standard of 0.3, below the 0.52 threshold, so the first economy tick revolts through no fault of the agent. | Revolt is penalised only when a planet falls *from* contentment. |
| F3 | `in_view` only tests the 136° cone: an enemy 400,000 units away is "in view". Agents waste shots. | New `in_beam` — a default phasor fired now would strike it. |
| F5 | Two ships closing at 10⁵/tick are inside phasor range for zero ticks. | Documented; the pilot engages at warp ≤ 1 only. |
| F6 | Events were drained for rewards *before* observations were built, so observations never carried events and `arena` never printed a kill. | Events are kept and attached to the tick's observations. |
| F7 | My "warp-aware" pilot used `asin(|a−b|)` for off-axis angle — `asin(2) = NaN` for a target behind, and `NaN.max(0)` is 0, so "perfectly aligned" meant "boost away". | Proper `atan2(|cross|, dot)`. |
| F8 | In the dogfight both ships sat still: the boost rule was `range > 30,000` and they started 30,000 apart. | Engage range 12,000. |
| F9 | Firing at warp 4–5 lands where the target *was*: the phasor resolves after `move`. Ten shots, zero hits, both pilots out of energy at tick 240. `accel` is persistent and firing doesn't reset it. | The pilot sets accel to 0 before engaging. |
| F10 | **The enemy was invisible.** At 7,778 units a 3-unit ship projects to far less than one character cell. The scanner said "IN BEAM" and the screen was blank. | Single-dot fallback, as the original's `graph` dots; the crosshair yields to objects. |
| — | The observation never exposed the phasor settings, so an agent can't know what it is armed with. | `phasor: [power, diameter]` in JSON. |

**Front end (0.2):** `--ansi` — the PLATO panel's orange for the HUD, green allies, red
enemies; a crosshair; a HUD with heading, target, warp, energy, shields, health and stopping
distance; a scanner strip (`ship:L1 7778 ↑ IN BEAM`); tick events printed under the console.

**Back end (0.2):** `Scenario::Dogfight` (two ships 30,000 apart, face to face);
`Metrics` (time to first beam, closest approach, hits, kills, max speed); `--policy
warp|naive`; `spasim episode` exports an episode as JSON lines for a viewer.

**A balance fact the play-test surfaced, kept on purpose:** with the default beam a ship's
whole 10⁸ of energy does ~1.75×10⁶ to shields of 10⁷ — *a lone ship cannot break an equal
ship's shields*. With a needle beam (pd = 1) at 10⁷ per shot it can strip them in ten shots
but then has no energy left: two equal phasor-armed ships exhaust each other. Kills need a
photon torpedo or a second ship. Energy is both armour and ammunition; that is the
original's rock-paper-scissors.

Pilot comparison after the fixes (300 ticks):

| scenario | naive pilot | warp pilot |
|---|---|---|
| duel | closest 403,640, 0 hits, never moved | closest 37,982, crosses 400,000 units, max 10⁵ |
| dogfight | closest 29,400, 0 hits | closest 5,358, 18 shield hits |

## 0.3.0 — a real front end

The ASCII grid was honest but unreadable at range: a ship three units across is a dot,
and a dot in a character cell is one glyph among many. So the front end moved to the
browser without moving the simulation:

* `spasim episode` exports an episode as JSON lines — every agent's observation per
  tick plus agent 0's text view.
* `viewer/viewer.html` is a single self-contained file (no build, no libraries) that
  replays it on a canvas: the PLATO panel's orange glow, allies green, enemies red, the
  view cone drawn as a circle, a crosshair that yields to a target dead ahead, an
  "IN BEAM" ring on anything a phasor would hit right now, a console (heading, warp,
  stopping distance, energy, shields, health), a scanner sorted by range, a running log
  of hits and kills, and a timeline with play/pause and arrow-key scrubbing. Episodes
  load by file picker, drag-and-drop or paste.
* Observations now carry each planet's bearing, which the viewer needs to place it.

Tested by screenshot at tick 7 of the sample dogfight: the enemy ship under the
crosshair flagged IN BEAM, the enemy base off to the right, console and scanner live.

## 0.4.0 — a training ground, with numbers

A game you can play is not yet a training ground; a training ground is one where
strategies can be compared reproducibly. Because every episode is a pure function of its
seed and the action sequence, `spasim bench --seeds N` runs each shipped pilot over N
seeds of each scenario and prints one table. Building it forced two more fixes:

* **The torpedo pilot never left the pad.** The observation exposed no torpedo state, so
  the pilot re-armed every tick. Observations now carry `torpedo: [energy, in_flight]`.
* **"Out Of Energy!" on launch.** A torpedo is paid for from the launcher's energy
  (`ae(src) ← ae(src) − ae(torp)`), and eight ticks of maneuvering had already spent
  8,000 of 10⁸ — a full-energy shot is refused. The pilot budgets 9×10⁷, still a
  ~14,000-unit blast. This is the original's economy biting, and it stays.

What the benchmark shows (5 seeds, dogfight):

| pilot | closest approach | shield hits | destroyed | episodes ended |
|---|---|---|---|---|
| naive | 29,200 | 0 | 0 | 0 / 5 |
| warp (phasor) | 5,358 | 18 | 2 — both run dry | 0 / 5 |
| torp | 5,550 | 0 | 4 — mutual annihilation | 5 / 5 |

Three strategies, three fingerprints: the environment can tell them apart, which is the
minimum a training ground owes its agents.

## 0.5.0 — the lab

v0.4 could tell three pilots apart. v0.5 asks what many agents do to each other and
whether mathematics predicts it: `spasim lab roundrobin` flies five pilots against each
other over 50 seeds in three scenarios and records, per agent, the tick of every first
(discovery) and what the agent did after each hit (reaction); `spasim lab learn` tunes
eleven pilot parameters with a (1+λ) evolution strategy; `spasim lab ladder` prints the
warp schedule. The full write-up is `docs/LEARNING.md`.

Three results changed how the environment should be read:

* **v0.4's best pilot loses every fight it fights.** The needle-beam pilot fires nine
  shots from too far, exhausts its energy and is destroyed at zero — in 83 % of dogfights
  at 50 seeds. The torpedo is the only thing that kills, and it destroys its launcher too.
* **Three formulas explain it.** The warp ladder W = ⌊log₁₀(9D/11)⌋ crosses 400,000 units
  in ten ticks; the phasor kill range is exp((1 − 1/n)·E/S − pd^1.7) − 1, at most 8,103;
  a torpedo reaches 14,062. A ship needs an energy reserve because zero energy is death.
* **Discovery has two shapes.** With the torpedo available, learning is one step and a
  195-generation plateau. Without it, learning is a staircase that ends higher: the learner
  independently found the warp ladder and a three-tick jink after being hit, and became
  the first pilot that both kills and survives.

The lab also corrected three of its own instruments along the way (`in_beam` is
range-blind, self-destruction was counted as a kill, and the survival reward masked a
do-nothing strategy); each is described in the write-up. Known defect, left in and
documented: the reward function does not charge for a self-destruction.

### Pre-publication refinement (2026-12-29)

* Docs round-robin numbers re-measured against the current binary; melee composition
  described accurately (four pilot types, two each); `lab learn` default generations set
  to 200 (matching the docs) and its table now prints the ladder/intercept/reserve columns.
* `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and rustdoc warnings cleaned up;
  LICENSE added; packaging excludes the stray core dump and nested duplicate tree.
