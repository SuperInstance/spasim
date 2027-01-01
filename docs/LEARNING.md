# The lab: reactions, discovery, and the mathematics underneath

*v0.5.0 — `spasim lab roundrobin|learn|ladder`. Every number below is reproducible from the
binary with the stated seeds; nothing here is estimated.*

v0.4 ended with three pilots and a benchmark that told them apart. This version asks the
next question: what happens when many agents fly from different points of view, how do they
*react* to one another, does discovery keep moving forward — and is there mathematics that
predicts what the play-test shows?

## 1. The instruments

* **Discovery** — for every agent, the tick of its first enemy inside phasor kill range,
  first hit dealt, first hit taken, first shields broken, first kill, first launch.
* **Reaction** — for every hit taken: did the agent change its action within three ticks,
  how many ticks later, and was the shooter in its sensor list at all.
* **Learning** — a (1+λ) evolution strategy over eleven pilot parameters (engage range,
  brake factor, warp cap, beam, power, shield floor, torpedo budget, jink, warp ladder,
  interception, energy reserve), evaluated on four fixed seeds against a fixed opponent,
  objective = own return − opponent's. Deterministic: `SPASIM_GENS` sets generations.
* **Round-robin** — five pilots, every pair in the dogfight (30,000 apart), every pair in
  the duel (random spawn up to 400,000 apart), and four pilot types (naive, warp, torp,
  needle; two each) in the eight-agent melee, over 50 seeds: 1,500 dogfight flights,
  1,500 duel flights, 400 melee flights.

## 2. Three pieces of mathematics

**The warp ladder.** A ship moves 10^w per tick and warp changes by ±1 per tick, so
braking from w still covers Σ 10^k = (10^w − 1)/9. The fastest crossing of distance D that
ends at warp 0 has no cruise phase: climb to W = ⌊log₁₀(9D/11)⌋ and brake. It takes 2W
ticks — logarithmic in distance. 400,000 units is **ten ticks**. Turning is 90°/(10^w+1)
per tick, so you aim *before* you climb.

**Kill range.** With energy E, shot power P (n = ⌊E/P⌋ shots), target shields S and beam
diameter pd, a hit at range r does P/(ln(r+1) + pd^1.7). Breaking shields with n−1 shots
and keeping one for the hull requires

    r_kill(n) = exp((1 − 1/n) · E/S − pd^1.7) − 1      in n ticks

For the stock ship (E = 10⁸, S = 10⁷, pd = 1): ten full-power shots reach **2,980**; twenty
half-power shots reach 4,914 in twice the time; the limit as P→0 is e⁹ − 1 = **8,103**. No
phasor ever kills a stock ship from beyond 8,103. A torpedo of energy E reaches
√(E·ln(E/S)) = **14,062** for 9×10⁷ — farther than any phasor. In a one-on-one, the torpedo
dominates every beam.

**The reserve.** A ship is destroyed at zero energy. Ten 10⁷ shots *are* the whole tank,
so a pilot that fires until dry has flown a ten-shot suicide. The usable budget is E − R.

## 3. What the round-robin shows (50 seeds)

Dogfight, per flight:

| pilot | hits dealt | enemy ships killed | own ship lost |
|---|---|---|---|
| naive — fire at anything in beam, accelerate forever | 203.3 | 0.17 | 33 % |
| warp — v0.4's best: needle beam, fight at warp ≤ 1 | 7.5 | **0.00** | **83 %** |
| torp — v0.4's torpedo opener | 0 | **1.00** | 50 % |
| ladder — warp with the closed-form cap | 7.5 | 0.00 | 67 % |
| needle — warp holding fire to 2,900 (the kill-range fix) | 6.7 | 0.00 | 83 % |

Melee (eight agents, two each of naive, warp, torp, needle): torpedoes kill most
(0.69 kills per flight) and 81 % of their ships die; needle 0.03 kills / 46 % deaths,
warp 0.04 / 30 %, naive 0.00 / 0 %. It is a war of attrition in which energy is the real
health bar.

**Finding 1 — v0.4's best pilot is destroyed in 83 % of its flights with zero kills.** The
warp pilot fires nine shots from 5,000–15,000, where each lands about 10⁶ against 10⁷
shields, then runs dry and is destroyed. Against another warp pilot neither can kill:
9 × 10⁶ < 10⁷.

**Finding 2 — the torpedo is the only thing that kills, and it is a kamikaze.** One 9×10⁷
torpedo destroys the enemy ship, the enemy base (5,000 units away, inside the 14,062
blast), the torpedo itself — and the launcher's own ship and base, because launch range
plus detonation range is less than twice the blast radius. Every torpedo flight ends with
both sides destroyed; the torpedo pilot "wins" only because the reward function charges
nothing for a self-destruction (see §6).

**Finding 3 — my own prediction was falsified.** The kill-range arithmetic said: hold fire
to 2,900 and ten shots will kill. The `needle` pilot did exactly that and still died in
83 % of dogfight flights with zero kills, because it lands only about seven hits before
the target leaves the beam and then spends its last energy anyway. The arithmetic was right
about *range* and silent about *count*: hitting with every shot matters as much as being
close, and the reserve matters more than either.

**Finding 4 — the ladder helps exactly where distance matters.** In the duel the ladder
pilot lands a first hit in 89 % of flights versus 71 % for the warp pilot (10.9 vs 7.4 hits
per flight). In the dogfight, which starts at 30,000, it matches warp — the scenario cannot
test the mathematics, which is why the duel was added.

**Finding 5 — reactions are fast and mostly accidental.** Reaction rates vary by pilot and
scenario (0–57 % of hits taken in the dogfight, 0–26 % in the duel, 0–24 % in the melee),
with latencies of 1.4–2.0 ticks where they occur — mostly the latency of whatever the pilot
was already doing. None of the scripted pilots explicitly reacts to being hit. Unaware hits
are 0 % in the dogfight and duel and up to 9 % in the melee (naive). A phasor has no range
limit, only logarithmic attenuation, so being hit from outside what you were watching is a
real event.

## 4. What learning shows

**With the torpedo available** the curve is a single step: −0.05 at generation 0, 4.03 by
generation 2, 5.34 by generation 5, 5.49 at generation 200. The step is the torpedo
(`torp 3.7×10⁷`), found by random mutation within two generations — exactly the strategy
§2 predicts. After that, nothing: the best moves 0.15 in 195 generations.

**Without the torpedo** (`SPASIM_NOTORP=1`) the curve is a staircase: −0.05, 0.50, 0.56,
1.01, 1.04, 1.54, 2.05 (six generations of small gains), then a jump to 8.15 at generation
nine, then flat at 8.18. The *median* candidate sits near 2.5 throughout: the winning
combination is rare and most mutations are worse than their parent. The final pilot scores
higher against the same opponent than the torpedo strategy did.

What it found, and what it did not:

| parameter | found | reading |
|---|---|---|
| `use_ladder` | **true** | the warp ladder, derived by hand in §2, found independently |
| `evade` | **3 ticks** | a reaction: jink 90° for three ticks after being hit |
| `power` | 2.4×10⁶ | ~41 small shots instead of 10 large ones |
| `engage_range` | 16,900 | opens fire from far, keeps firing as the range closes |
| `reserve` | **0** | *not* found — and not needed against this opponent |
| `intercept`, `shield_floor` | off | not found |

On seed 1 the evolved pilot kills the opponent's ship with 34 hits, takes none itself, and
survives all 300 ticks (return +7.97 against −0.21). It is the only pilot in the lab that
both kills and lives. The reserve stayed at zero because the opponent destroys itself at
about tick 110; outliving it never required saving energy. Against a torpedo opponent the
reserve would matter, and that experiment has not been run.

**Finding 6 — forward momentum has two shapes.** When a dominant weapon exists, discovery
is a step: it is found as soon as the search touches it, and momentum afterwards is zero.
When the dominant weapon is removed, discovery is a staircase: small gains from tuning,
then a jump when two or three parameters line up (here: smaller shots *and* farther
engagement *and* the ladder), then a plateau. The plateau is not the pilot's limit; it is
the *parameterisation's* limit — nothing in the eleven knobs can express "count my hits"
or "shoot the base", so the learner cannot find them.

## 5. The lab corrected its own instruments three times

* `in_beam` is range-blind (a phasor reaches across the universe), so "first enemy in beam
  at tick 5" in a 400,000-unit duel was meaningless. The milestone is now "inside kill
  range".
* A ship that runs dry destroys itself and the event carries its own agent as actor, so
  the kill counter logged suicides as kills (warp-vs-warp showed 1.00 kills each and no
  deaths). Kills now require an enemy target.
* The `alive` reward made the naive bot's +3.00 look like success; it is exactly 300 ticks
  × 0.01. The tables therefore report hits, kills and deaths, not reward.

## 6. Limits and open questions

* The reward function charges nothing for a self-destruction (the `shooter != owner`
  guard), so a kamikaze trade and a surviving pilot score the same. The learning objective
  only notices the difference through the survival bonus. This is a training-signal defect
  and is left in place, documented, for the next iteration.
* The learner tunes parameters; it cannot invent a behaviour. "Count hits and keep a
  reserve", "target the base", "shoot down the incoming torpedo" are all outside its
  search space. The torpedo counter in particular is untested: `intercept` exists but was
  never selected for.
* The opponent is fixed. Against a co-evolving opponent the plateau at 8.18 is where the
  interesting dynamics would begin.
* Clippy was not run for this version: the sandbox was recycled and the replacement
  toolchain had no clippy component. `cargo test` passes 63 unit tests and 1 doc test;
  the build has no warnings.

## 7. Reproduce

```text
spasim lab ladder
spasim lab roundrobin --seeds 50
SPASIM_GENS=200 spasim lab learn
SPASIM_NOTORP=1 SPASIM_GENS=200 spasim lab learn
```
