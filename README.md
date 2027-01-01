# spasim

A **dependency-free, deterministic Rust re-implementation of SPASIM (1974, PLATO/TUTOR)** — the first networked 3D multiplayer game — rebuilt as a seed-reproducible, agent-addressable simulation environment.

The historical and reverse-engineering background (the 1974 listing, the TUTOR units, the fidelity notes, the meshes) is in [`HISTORY.md`](HISTORY.md). This README is the Rust-facing contract: what the crate is, how to install it, and the `Environment`/`Action`/`Observation` API.

## Install

```bash
cargo install spasim          # installs the `spasim` CLI
spasim --help                 # layout | play | arena | episode | bench | serve | embed | reflex | lab
```

Add the library to a project:

```toml
[dependencies]
spasim = "0.5"
```

## What it is, in one paragraph

A fixed-tick, multi-agent space combat/economy simulation with a full unit-test
suite covering physics (motion, turning, energy), combat (phasor/torpedo/shields),
economy (mining/neutral growth), and a seeded `(1+λ)` evolution "lab" over pilot
parameters. Determinism is by `seed` + the action sequence;
`Environment::fingerprint()` is a 64-bit FNV hash over the world state you can
pin in CI.

## Quick start (Rust API)

```rust
use spasim::env::{EnvConfig, Environment, Scenario};

let config = EnvConfig {
    scenario: Scenario::Duel,
    seed: 7,
    ..Default::default()
};
let mut env = Environment::new(config);

let first = env.reset(Some(7));        // -> Vec<Observation>
let step = env.step(&[None, None]);    // Duel = two agents; None = no-op
println!("obs={} terminated={} truncated={} rewards={:?}",
    first.len(), step.terminated, step.truncated, step.rewards);
println!("fingerprint={:016x}", env.fingerprint());
```

Run the full test suite with `cargo test`, or compare the shipped pilots with
`spasim bench --seeds 5`.

## Agent interface (Gymnasium-style)

```text
Environment::new(EnvConfig { scenario, seed, max_ticks, full_observation, reward })
env.reset(Some(seed)) -> Vec<Observation>
env.step(&[Option<Action>]) -> Step { observations, rewards, terminated, truncated, info }
env.observe() -> Vec<Observation>
env.returns: Vec<f64>            // cumulative reward per agent (public field)
env.fingerprint() -> u64         // FNV hash over the world state
```

- `n` = the number of agents in the scenario (`Scenario::roster()`), in slot
  order; `None` = no-op.
- Invalid actions are **refused, not fatal**: the refusal lands in `step.info[i]`
  and the tick proceeds.
- `terminated`: at most one team still has a ship/base, or an operator `Backout`.
  `truncated`: `max_ticks` reached.

Actions (`spasim::commands::Action`, one variant per TUTOR unit) cover
roll/pitch/set-heading, accelerate, jump, aim, goal, magnify, phasor, torpedo,
shields, repair, load/transport (economy), message, backout, and quit. The full
text-grammar table is in [`docs/AGENT_INTERFACE.md`](docs/AGENT_INTERFACE.md).

## Determinism & reproducibility

- Everything follows from `seed` + the action sequence; `fingerprint()` pins it.
- Seeded scenarios: `Duel`, `Melee` (2 per team, 4 teams), `Dogfight` (two ships
  30,000 units apart), `Full` (24 slots), `Economy`.
- The `lab` subcommand (`roundrobin|learn|ladder`) runs a deterministic evolution
  strategy (`SPASIM_GENS` sets the generation count).

## Honest scope

This is a **game/combat simulation and an RL training ground**, not a
public-health or policy model. Its value to scientific simulation is its
fixed-tick determinism and its clean `Environment`/`Action`/`Observation`
interface — a worked example of a deterministic multi-agent environment.

## Repository & provenance

This crate's Rust source lives in this repository, `SuperInstance/spasim`,
and crates.io's `repository` field points here. The 1974 original listing,
its TUTOR units, and Jim Bowery's mesh reconstructions live at
<https://github.com/jabowery/spasim> as historical provenance only; the same
history is summarised in [`HISTORY.md`](HISTORY.md), and the reverse
engineering record is in [`docs/REVERSE_ENGINEERING.md`](docs/REVERSE_ENGINEERING.md).

## License

MIT OR Apache-2.0: see [`LICENSE-MIT`](LICENSE-MIT) and
[`LICENSE-APACHE`](LICENSE-APACHE).
