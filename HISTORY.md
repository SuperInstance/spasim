<!-- This file is the historical + reverse-engineering account moved out of README.md (pub-A4). It documents the 1974 PLATO/TUTOR original and this crate's architecture. The Rust-facing quickstart is in README.md. -->

# spasim — the 1974 PLATO universe as an agent-native Rust training ground

A comprehensive reverse engineering of **`=spasim=`** — Jim Bowery's 1974–76 multi-player
3D space simulation written in TUTOR on PLATO — into **dependency-free Rust**, organised
the way a modern agent-training system would be.

```text
[dependencies]      # nothing. std only. no unsafe. no build.rs.
```

> The 1974 program kept an entire shared universe in one flat vector of 60-bit words and
> addressed it by computed offsets. This crate keeps that vector as the real storage, gives
> it a checked schema, and puts a Gymnasium-style environment and a pincher-style reflex
> store on top.

## Why this exists

Three things turned out to be the same thing:

| 1974 (`xspasim`) | 2026 (pincher / SuperInstance) | here |
|---|---|---|
| `define xoc(i)=vc(i+1)` — a flat word vector with meaning by position | an *embedding*: a dense vector with meaning by position | `words::Common` — the vector, with a named, bounds-checked schema |
| `do c-8,x,mag,allmess,abso,…` — a jump table: one key → one unit | rank intents by cosine similarity, but **only run what was asked word for word** | `reflex::ReflexStore` — embedding match + the same guard |
| one plasma screen per player, numbers only if you pressed `D` | partial observability, observation vs. state | `observe::Observation` — JSON **and** a fixed-width feature vector |

The analogy is structural, not historical — see `docs/RESEARCH.md` for an honest
evaluation — but it is a productive one: the 1970s author's constraints (no records, no
locals, a 1,500-word window) produced a design that looks exactly like a modern
state-embedding layer, and his command table is a 1974 reflex store with the fuzziness
turned all the way down.


## The lab

```text
spasim lab ladder                     # the warp schedule: 400,000 units in ten ticks
spasim lab roundrobin --seeds 50      # five pilots, every pair, three scenarios
spasim lab learn                      # (1+λ) evolution of a pilot, 200 generations
SPASIM_NOTORP=1 spasim lab learn      # same, with the dominant weapon removed
```

The round-robin records, per agent, the tick of every first (enemy in kill range, first
hit dealt and taken, first kill) and what the agent did after each hit. The learner tunes
eleven parameters against a fixed opponent. What they show — including the finding that
v0.4's best pilot loses every fight it fights — is in [`docs/LEARNING.md`](docs/LEARNING.md),
with the three formulas that predict it: the warp ladder, the phasor kill range
`exp((1 − 1/n)·E/S − pd^1.7) − 1`, and the torpedo's blast reach.

## Three layers

**`words`** — the common block. [`words::Common`] is 1,932 words (the size of
`common spasim,duh,1932,checkpt`), addressed through [`words::Region`]s transcribed from
the listing: `xoc` at vc(2), `ae` at vc(314), `pmat` at vc(769), the alliance matrix, the
message buffers. Each player's private TUTOR `v`-space is a [`words::Student`]. Empty
slots hold **π** — the original's sentinel (`xoc(sno)←π`; the dump shows `3.142e0`).
`spasim layout` prints both tables; tests pin every offset to its listing line.

**`sim`** — the typed game. Sign-on, motion (`r = 10^(warp/ty)`, turn rate `wr = (π/2)/(r+1)`),
phasors with range/beam attenuation, photon torpedoes that devastate everything in range
(friendly fire included — the listing has no alliance test in `deton`), shields, repair,
loading at planets, transport, the planetary economy with its **PLANETARY PROLETARIAT
REVOLT** when the standard of living falls below `wr/3`, operator backout. Every rule cites
the TUTOR unit and line it came from.

**`viewer/`** — a web front end. `spasim episode` exports a game as JSON lines;
`viewer.html` replays it on a canvas with the PLATO panel's orange glow, allies in green,
enemies in red, a crosshair, a console, a scanner and a timeline. No dependencies, no
build step: open the file.

**`env` / `observe` / `reflex` / `protocol`** — the agent layer. `Environment::reset(seed)` /
`step(actions)` → observations, rewards, `terminated`, `truncated`, info. Fully
deterministic from the seed; `fingerprint()` pins a rollout. A line-delimited JSON
protocol on stdin/stdout so an LLM agent, a script and a human drive the same world.

## Use it

```text
cargo run --release -- layout                       # the common/student block schema
cargo run --release -- play --scenario duel         # you against a bot, ASCII view
cargo run --release -- arena --scenario melee --seed 7 --ticks 400 --render
cargo run --release -- serve < requests.jsonl       # agent protocol
cargo run --release -- embed --scenario full        # feature vectors, JSON lines
cargo run --release -- reflex                       # the three-tier dispatch demo
cargo run --release -- episode --scenario dogfight --ticks 60 --render > viewer/sample-dogfight.jsonl
                                                    # an episode for the web viewer
python3 -m http.server -d viewer                    # then open viewer.html
python3 -I playtest/harness.py --scenario dogfight  # play-test metrics for a policy
cargo run --release -- bench --seeds 5            # compare pilots over many seeds
```

`bench` is what makes this a training ground rather than a game: the same seed always
yields the same episode, so strategies can be compared with numbers. The three pilots
shipped with the crate, over five seeds of the dogfight:

| pilot | closest approach | shield hits | destroyed | episodes ended |
|---|---|---|---|---|
| naive (v0.1 demo bot) | 29,200 | 0 | 0 | 0 / 5 |
| warp (phasor) | 5,358 | 18 | 2 (mutual exhaustion) | 0 / 5 |
| torp (photon torpedo) | 5,550 | 0 | 4 (mutual annihilation) | 5 / 5 |

From Rust:

```rust
use spasim::commands::Action;
use spasim::env::{EnvConfig, Environment};

let mut env = Environment::new(EnvConfig { scenario: spasim::env::Scenario::Duel, seed: 7, ..Default::default() });
let first = env.observe();                       // Vec<Observation>
let step = env.step(&[Some(Action::Accelerate { kind: None, level: 1 }), None]);
assert!(!step.terminated);
let json = step.observations[0].to_json();      // for a model
let vec  = step.observations[0].features();     // [f32; 156], for a policy
```

An agent over the protocol — one JSON object per line:

```text
{"cmd":"reset","seed":7,"scenario":"duel"}
{"cmd":"step","actions":["aim at ship:L1", null]}
{"cmd":"act","agent":0,"text":"fire the phasor"}      ← exact words: runs
{"cmd":"act","agent":0,"text":"do not fire the phasor"}  ← similar: held, not run
```

```text
request                      match      sim  outcome
fire the phasor              exact    1.000  RUN
do not fire the phasor       similar  0.741  [NOT RUN] closest reflex is "fire the phasor"
lower the shields            similar  0.641  [NOT RUN] closest reflex is "raise the shields"
make me a sandwich           novel    0.150  novel → parse with the grammar
```

## What is faithful, what is added, what is resolved

**Faithful** (transcribed, line-cited): the memory layout; the four teams (Aggstroms,
Fouriers, Diffractions, Lasers) of six slots each; ship/base/torpedo per slot; all
constants (`pls=10000 basz=50 spsz=2 tpsz=1`, `10&8` energy, `10&7` shields, health 100
and 10000); the motion, energy-cost, phasor-attenuation, torpedo-blast, economy and revolt
equations; the full command set; the operator list and the backout.

**Added** (the original had none): rewards and `terminated`/`truncated`; the event log; the
feature vector; the JSON protocol; the reflex store. Rewards default to a shaping that
preserves the original's incentives and can be zeroed to recover a score-less universe.

**Resolved** (the listing is a mid-"overhaul" snapshot — its title screen says so): the
planet-economy period (lines 1273/1276 gate on "exactly 2" and "more than 20" ticks
inconsistently → 20); the repair loop's variables; the message-buffer stride (the dump
prints 152 of the 612 mesh words and the `nc` packing in display mode). Each is marked
**Resolution** in the source. Everything else that looked inverted at first reading turned
out to be correct once TUTOR's rule that *conditions are −1 for true* was applied.

## Layout

```text
spasim/
  Cargo.toml            no dependencies
  src/words.rs          common + student blocks, the schema        (offsets pinned by test)
  src/model.rs          Team, Kind, EntityRef
  src/math3.rs          Vec3, Heading (ro/thta), Camera (setup/setup1/create)
  src/rng.rs            seeded PCG — deterministic rollouts
  src/mesh.rs           the wireframes from the common block + OBJ loader
  src/sim.rs            Universe: sign-on, move, teams, planets, matt, deton, …
  src/commands.rs       Action = one variant per TUTOR unit; text grammar
  src/observe.rs        Observation → JSON / features()
  src/env.rs            Environment (reset/step), scenarios, rewards
  src/reflex.rs         pincher-style reflex store, no dependencies
  src/render.rs         the create unit on a character grid; console
  src/protocol.rs       JSON lines server + a tiny JSON parser
  src/bin/spasim.rs     layout | play | arena | episode | serve | embed | reflex
viewer/viewer.html         self-contained web viewer: PLATO-glow canvas, console, scanner, playback
playtest/harness.py        drives the protocol with a scripted policy and reports what happened
docs/
  REVERSE_ENGINEERING.md   the spec: every unit, every constant, line by line
  RESEARCH.md              TUTOR, PLATO, Bowery, SuperInstance, pincher — sourced
  AGENT_INTERFACE.md       actions, observations, rewards, protocol, determinism
research/
  derender.py              folds the line-printer marker lines back into TUTOR source
  notes-*.md               verified research notes
```

## Fidelity checks worth knowing

* `cargo test` pins: every region offset to the listing; the mesh word budget
  (`45 + 60·3 + 72·4 + 72 + 12 = 597`); π sentinels; that no word is ever NaN; that the
  same seed reproduces the same fingerprint; that a ship at high warp cannot turn
  (`wr = (π/2)/(r+1)`); that torpedoes destroy friend and foe alike; and pincher's own
  "similarity is not meaning" examples, reproduced with this embedder.

## Licence

MIT. The original `xspasim` is Jim Bowery's; the `meshes/*.obj` are his 2022
reconstructions. SuperInstance/pincher is MIT (Casey Digennaro); the reflex model here is
an independent, dependency-free re-implementation of the behaviour its README describes.
