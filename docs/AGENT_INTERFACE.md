# Agent interface

## Environment API (Gymnasium-style)

```rust
Environment::new(EnvConfig { scenario, seed, max_ticks, full_observation, reward })
env.reset(Some(seed)) -> Vec<Observation>
env.step(&[Option<Action>; n]) -> Step { observations, rewards, terminated, truncated, info }
env.observe() / env.returns / env.fingerprint()
```

* `n` = number of agents in the scenario (`scenario.roster()`), in slot order.
* `None` = do nothing. Invalid actions are *refused*, not fatal: the refusal text lands in
  `info[i]` and the tick proceeds.
* `terminated`: ≤ 1 team still has a ship or base, **or** an operator `Backout` made the
  universe condense (faithful to the original's `conden > clock`). `truncated`: `max_ticks`.
* Determinism: everything follows from `seed` + the action sequence. `fingerprint()` is a
  64-bit FNV hash of every word in both blocks; pin it in CI.

Scenarios: `Duel` (1v1, each at their own planet ~400,000 apart), `Melee` (4 teams × 2),
`Full` (4 × 6 = the whole 24-slot universe), `Economy` (one per team, no enemies in
sight), `Dogfight` (two ships 30,000 apart, face to face, at warp 0 — added in 0.2 after
play-testing showed a duel takes 150+ ticks to reach contact).

## Actions (`commands::Action`, one per TUTOR unit)

Text grammar (what the protocol accepts; `commands::parse_action`):

| text | action | TUTOR |
|---|---|---|
| `roll +10` / `x` / `w` | `Roll{delta_deg}` | finro ± wr |
| `pitch -5` / `d` / `a` | `Pitch{delta_deg}` | fthta ± wr |
| `setheading 30 120`, `T 45`, `E 10` | `SetHeading{ro,thta}` | sethta, setro |
| `unset` / `U` | `Unset` | unset |
| `+` `-` `=` `accel 1` | `Accelerate{level: -1..2}` | accel ← c−34 |
| `jump base` / `j ship` | `Jump{to}` | jump/contj |
| `aim at base:F2`, `aim at planet 2`, `C ship:L1` | `AimAt` / `AimAtPlanet` | cursor |
| `goal planet 3`, `goal ship:A1` | `SetGoal` | setgoal |
| `magnify 50`, `magwarp` / `W` | `Magnify`, `ToggleMagWarp` | mag |
| `absolute` / `A`, `onboard` / `O` | `AbsoluteView{on}` | abso |
| `setphasor 1e6 10` / `S 1e6` | `SetPhasor{power,diameter}` | setphas |
| `fire` / `s`, `fire 5e5` | `Fire{power}` | shoot |
| `torp 1e8` / `P 1e8` | `SetTorpedo{energy}` | photset |
| `launch` / `p` | `LaunchTorpedo` | phot |
| `deton` | `Detonate` | deton |
| `shields 8e6` / `f` | `SetShields{strength}` | setf |
| `repair` / `r` | `Repair` | rep |
| `load e 1000`, `load m` | `Load{what,amount}` | load |
| `transport m to A1 500` | `Transport{to,what,amount}` | trans |
| `message all hi`, `message to F hi`, `i hi`, `M hi` | `Message{to,text}` | mess/allmess |
| `data` / `D` | `ToggleData` | shodata |
| `range planet 2`, `range base:A1`, `v …` | `Range` | range |
| `help` | `Help` | shelp |
| `backout 2` | `Backout{minutes}` | backout (operator) |
| `quit` / `g` | `Leave` | wrapup |

Object references: `ship:F2`, `base:A1`, `torp:L6` (also `F2`, `bF2`). Teams: `A F D L`,
`1..4`, or names. Planets: `planet 1..4`, `neutral`.

## Observation (`observe::Observation`)

Per agent, per tick. JSON (`to_json()`) and a feature vector (`features()`, `OBS_DIM = 156`,
every entry in [−1, 1]):

```
self      24   kind one-hot, sin/cos ρ and θ, target deltas, warp, log r, accel,
               log energy / material / shields, health, log skill, position, view distance, flags
objects   8×12 nearest live objects: kind one-hot, allied, log range, bearing (world axes),
               in_view, and — only with data on — log energy, log shields, health
planets   5×6  log range, in_view, and for own team (or with data on): living standard,
               log population, log energy, revolt
tail       6   phasor armed, mag-warp, condensing, live teams/4, tick/1000, destroyed-event count
```

Fields added by play-testing (0.2–0.4), all in JSON:

| field | why |
|---|---|
| `objects[].in_beam` | `in_view` only tests the 136° cone — true at any range. `in_beam` means a default phasor fired now would strike it. |
| `stopping_distance` | Σ 10^k for k < warp: how far you still travel while braking to warp 0. |
| `phasor: [power, diameter]` | What you are armed with; an agent cannot otherwise tell. |
| `torpedo: [energy, in_flight]` | Whether the torpedo is armed, affordable, or already riding. |
| `planets[].bearing` | Unit vector to the planet; the web viewer places it from this. |
| `events[]` | Fixed in 0.2: they were drained for rewards before observations were built, so they never arrived. |

Partial observability is the original's: without `shodata` (the `D` key) you see wireframes
and ranges but not an enemy's energy, shields or health; planetary economies are shown in
full only for your own team (`pinfo`). `EnvConfig::full_observation = true` lifts this for
training. Messages addressed to the agent (own team, all-players, system) are included.

## Rewards (`env::RewardWeights`, an addition)

| event | weight |
|---|---|
| phasor energy absorbed by an enemy's shields | +1e-7 per unit |
| shields broken on an enemy | +0.5 |
| enemy ship / base destroyed | +1 / +3 |
| own ship / base destroyed (by someone else) | −1 / −3 |
| repair tick | +0.05 |
| own planet's living standard > 0.8 | +0.01 / tick |
| own planet in revolt | −0.5 |
| own ship alive | +0.01 / tick |

All zero ⇒ the original: a place with no score (`zero_weights_reproduce_the_original_no_score`).

## Protocol (`spasim serve`, JSON lines on stdin/stdout)

```
→ {"cmd":"reset","seed":7,"scenario":"duel"}           ← {"type":"reset","agents":[6,18],"observations":[…]}
→ {"cmd":"step","actions":["accelerate","aim at ship:F1"]}  ← {"type":"step","tick":1,"rewards":[…],"terminated":false,"truncated":false,"info":["",""],"observations":[…]}
→ {"cmd":"act","agent":0,"text":"fire the phasor"}     ← {"type":"act","match":"exact","similarity":1.0,"held":null,"action":true,"step":{…}}
→ {"cmd":"act","agent":0,"text":"do not fire the phasor"}  ← {"type":"act","match":"similar","held":"[NOT RUN] …","action":false,"step":{…}}
→ {"cmd":"teach","intent":"bite them","action":"fire"}
→ {"cmd":"match","text":"bite them"}                   ← {"type":"match","match":"exact",…}
→ {"cmd":"render","agent":0,"width":64,"height":24}    ← {"type":"render","view":"…ascii…\n"}
→ {"cmd":"console","agent":0}                          ← {"type":"console","text":"…"}
→ {"cmd":"features"}                                   ← {"type":"features","dim":160,"vectors":[[…],[…]]}
→ {"cmd":"layout"}                                     ← {"type":"layout","text":"…"}
→ {"cmd":"quit"}
```

Command-line helpers built on the same environment:

```
spasim play   --scenario dogfight --ansi      # you, against a bot, on the terminal
spasim arena  --scenario duel --policy warp   # bots only; prints returns and metrics
spasim bench  --seeds 5                       # naive / warp / torp pilots over many seeds
spasim episode --scenario dogfight --ticks 60 > episode.jsonl   # for viewer/viewer.html
```

Three pilots ship with the crate so the environment can be exercised without a model:
`naive` (the original demo bot: always accelerating), `warp` (a phasor pilot that only
turns when slow enough and fights at warp ≤ 1), and `torp` (closes, launches a budgeted
9×10⁷ torpedo and rides it in). Over five seeds of the dogfight they produce 0, 18 and 0
shield hits and 0, 2 and 4 destroyed objects — three distinguishable fingerprints.

`act` is the three-tier path: exact in the taught words → run the reflex; similar → hold and
report; novel → compile with the deterministic grammar, or do nothing if that fails too.

## A minimal agent loop (Python, no libraries)

```python
import json, subprocess
p = subprocess.Popen(["spasim","serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def call(obj):
    p.stdin.write(json.dumps(obj)+"\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())
call({"cmd":"reset","seed":1,"scenario":"duel"})
while True:
    s = call({"cmd":"step","actions":["accelerate", None]})
    obs = s["observations"][0]
    enemies = [o for o in obs["objects"] if not o["allied"]]
    if enemies and enemies[0]["in_view"]:
        s = call({"cmd":"act","agent":0,"text":"fire the phasor"})
    if s["terminated"] or s["truncated"]: break
print(s["observations"][0]["energy"])
```
