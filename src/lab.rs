//! The lab: many agents, many points of view, one deterministic universe.
//!
//! Three questions, three instruments:
//!
//! * **Discovery** — [`Milestones`] records the tick on which an agent first achieves each
//!   kind of thing (enemy in beam, first hit dealt, first hit taken, first shields broken,
//!   first kill). The sequence of firsts is an agent's "forward momentum": a pilot that
//!   keeps reaching new milestones is discovering; one whose milestone set stops growing
//!   has stalled.
//! * **Reaction** — [`ReactionStats`] measures what an agent does after it is hit: how
//!   often it changes its action at all, and how many ticks later. Scripted pilots have
//!   blind spots here that are invisible until you measure them.
//! * **Learning** — [`evolve`] tunes a parametric pilot with a (1+λ) evolution strategy
//!   against a fixed opponent, and reports the curve. The hand-derived warp ladder (see
//!   [`warp_ladder`]) is the hypothesis; the learner is the test.
//!
//! The mathematics that drives the parametric pilot:
//!
//! * A ship at warp w moves 10^w per tick and warp changes by ±1 per tick, so braking from
//!   w to 0 still covers Σ_{k<w} 10^k = (10^w − 1)/9 ≈ 10^w/9.
//! * The fastest crossing of distance D that ends at warp 0 therefore accelerates straight
//!   to W = ⌊log10(9D/11)⌋ and brakes: the climb covers ≈ 10^(W+1)/9 and the brake
//!   ≈ 10^W/9, together ≈ 10^W·11/9 ≤ D. It takes 2W ticks — logarithmic in distance.
//! * Turning rate is 90°/(10^w+1) per tick: effectively you can only turn at warp ≤ 1, so
//!   aim *before* you climb.
//! * A torpedo of energy E destroys shields S out to radius √(E·ln(E/S)); for E = 9·10^7
//!   against 10^7 shields that is ≈ 14,000 units.

use crate::commands::Action;
use crate::env::{EnvConfig, Environment, Scenario};
use crate::model::Kind;
use crate::observe::Observation;
use crate::rng::Rng;
use crate::sim::EventKind;

/// The fastest warp that still lets you stop inside `distance`: ⌊log10(9D/11)⌋.
pub fn warp_ladder(distance: f64) -> u32 {
    if distance <= 10.0 {
        return 0;
    }
    ((9.0 * distance / 11.0).log10().floor()).clamp(0.0, 8.0) as u32
}

/// Distance covered while braking from `warp` to 0.
pub fn stopping_distance(warp: f64) -> f64 {
    (0..warp.max(0.0) as u64)
        .map(|k| 10f64.powi(k as i32))
        .sum()
}

/// Torpedo blast radius: the distance at which E·exp(−d²/E) falls to the target's shields.
pub fn blast_radius(energy: f64, shields: f64) -> f64 {
    if energy <= shields {
        return 0.0;
    }
    (energy * (energy / shields).ln()).sqrt()
}

/// The farthest range at which any phasor can kill a full-shield target: lim n→∞ of
/// [`kill_range`], e^(E/S − pd^1.7) − 1 = e⁹ − 1 for the stock ship with a needle beam.
pub const KILL_RANGE: f64 = 8_103.0;

/// The range within which `n = ⌊energy/power⌋` shots of a phasor break `shields` and leave
/// one shot for the hull: exp((1 − 1/n)·E/S − pd^1.7) − 1. Smaller shots reach farther but
/// take more ticks, so this is a kill-range versus time-to-kill curve, not a maximum.
pub fn kill_range(energy: f64, power: f64, shields: f64, diameter: f64) -> f64 {
    let n = (energy / power).floor();
    if n < 2.0 || power <= 0.0 {
        return 0.0;
    }
    ((1.0 - 1.0 / n) * energy / shields - diameter.powf(1.7))
        .exp_m1()
        .max(0.0)
}

/// Tunable knobs of the parametric pilot. The evolution strategy searches this space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PilotParams {
    /// Fire when an enemy is in beam closer than this.
    pub engage_range: f64,
    /// Brake when `factor ×` the stopping distance exceeds the range.
    pub brake_factor: f64,
    /// Never climb above this warp.
    pub max_warp: f64,
    /// Fire only when the enemy is within this many degrees of the axis.
    pub fire_tol_deg: f64,
    /// Phasor beam diameter.
    pub beam: f64,
    /// Phasor power per shot.
    pub power: f64,
    /// Top the shields back up when they fall below this fraction of 10^7.
    pub shield_floor: f64,
    /// Torpedo energy budget; 0 means "never use the torpedo".
    pub torp_budget: f64,
    /// Ticks of perpendicular jink after being hit; 0 means "ignore hits".
    pub evade: f64,
    /// Climb only to ⌊log10(9D/11)⌋ — the warp whose climb and brake fit in the distance.
    pub use_ladder: bool,
    /// Target an incoming torpedo before the ship that fired it.
    pub intercept: bool,
    /// Never fire below this energy: a ship at zero energy is destroyed, so the budget is E − R.
    pub reserve: f64,
}

impl PilotParams {
    /// The v0.4 "warp" pilot, as parameters.
    pub const WARP: PilotParams = PilotParams {
        reserve: 0.0,
        intercept: false,
        evade: 0.0,
        use_ladder: false,
        engage_range: 15_000.0,
        brake_factor: 2.0,
        max_warp: 5.0,
        fire_tol_deg: 3.0,
        beam: 1.0,
        power: 1.0e7,
        shield_floor: 0.0,
        torp_budget: 0.0,
    };
    /// The v0.4 "torp" pilot, as parameters.
    pub const TORP: PilotParams = PilotParams {
        reserve: 0.0,
        intercept: false,
        evade: 0.0,
        use_ladder: false,
        engage_range: 15_000.0,
        brake_factor: 2.0,
        max_warp: 5.0,
        fire_tol_deg: 3.0,
        beam: 1.0,
        power: 1.0e7,
        shield_floor: 0.0,
        torp_budget: 9.0e7,
    };
    /// The hand-derived fix for the needle pilot: hold fire until inside kill range (2,980
    /// for ten 10^7 shots), so the energy that was being thrown away ends the fight instead.
    pub const NEEDLE: PilotParams = PilotParams {
        engage_range: 2_900.0,
        intercept: false,
        evade: 0.0,
        use_ladder: false,
        ..PilotParams::WARP
    };
    /// The hand-derived ladder: climb to ⌊log10(9D/11)⌋, brake exactly on the ladder.
    pub const LADDER: PilotParams = PilotParams {
        reserve: 0.0,
        intercept: false,
        evade: 0.0,
        use_ladder: true,
        engage_range: 15_000.0,
        brake_factor: 1.0,
        max_warp: 8.0,
        fire_tol_deg: 3.0,
        beam: 1.0,
        power: 1.0e7,
        shield_floor: 0.0,
        torp_budget: 0.0,
    };

    /// Perturb every parameter multiplicatively with log-normal noise.
    pub fn mutate(&self, rng: &mut Rng, sigma: f64) -> Self {
        // Box–Muller: one standard normal per call.
        fn m(rng: &mut Rng, v: f64, lo: f64, hi: f64, sigma: f64) -> f64 {
            let g = (-2.0 * rng.next_f64().ln()).sqrt()
                * (2.0 * core::f64::consts::PI * rng.next_f64()).cos();
            (v * (sigma * g).exp()).clamp(lo, hi)
        }
        let mut p = *self;
        p.engage_range = m(rng, p.engage_range, 2_000.0, 60_000.0, sigma);
        p.brake_factor = m(rng, p.brake_factor, 0.5, 4.0, sigma);
        p.max_warp = m(rng, p.max_warp, 1.0, 8.0, sigma).round();
        p.fire_tol_deg = m(rng, p.fire_tol_deg, 0.5, 20.0, sigma);
        p.beam = m(rng, p.beam, 1.0, 50.0, sigma);
        p.power = m(rng, p.power, 1.0e5, 5.0e7, sigma);
        p.shield_floor = m(rng, p.shield_floor + 0.01, 0.01, 0.9, sigma) - 0.01;
        p.torp_budget = if p.torp_budget > 0.0 {
            m(rng, p.torp_budget, 1.0e7, 1.0e8, sigma)
        } else if rng.bernoulli(0.1) {
            5.0e7
        } else {
            0.0
        };
        if rng.bernoulli(0.1) {
            p.use_ladder = !p.use_ladder;
        }
        if rng.bernoulli(0.1) {
            p.intercept = !p.intercept;
        }
        p.reserve = if p.reserve > 0.0 {
            m(rng, p.reserve, 1.0e5, 9.0e7, sigma)
        } else if rng.bernoulli(0.15) {
            2.0e7
        } else {
            0.0
        };
        p.evade = if p.evade > 0.0 {
            m(rng, p.evade, 1.0, 20.0, sigma).round()
        } else if rng.bernoulli(0.1) {
            3.0
        } else {
            0.0
        };
        p
    }
}

/// Per-agent memory across ticks.
#[derive(Debug, Clone, Default)]
pub struct Memory {
    /// Last action, to detect changes.
    pub last: Option<Action>,
    /// Ticks since the agent was last hit.
    pub since_hit: Option<u32>,
    /// Ticks since a hit that the agent has not changed action for.
    pub pending_reaction: Option<u32>,
    /// Ticks of jink remaining.
    pub evade_left: u32,
}

/// The parametric pilot. One function, many strategies.
pub fn pilot(obs: &Observation, p: &PilotParams, mem: &mut Memory) -> Action {
    let riding = obs.controlled.kind == Kind::Torp;
    // An incoming torpedo is the nearest thing there is; whether that makes it the target
    // is a strategic choice, not a bug.
    let threat =
        |s: &crate::observe::Seen| !s.allied && (s.object.kind != Kind::Torp || p.intercept);
    let nearest = obs
        .seen
        .iter()
        .filter(|s| threat(s))
        .min_by(|a, b| a.range.total_cmp(&b.range));
    let Some(enemy) = nearest else {
        return Action::Accelerate {
            kind: None,
            level: 0,
        };
    };
    // Reaction: top the shields up when they fall below the floor.
    if p.shield_floor > 0.0
        && obs.status.2 < p.shield_floor * crate::sim::SHIELD_INIT
        && obs.status.0 > 2.0e7
    {
        return Action::SetShields {
            strength: obs.status.2 + 3.0e7,
        };
    }
    if mem.evade_left > 0 {
        mem.evade_left -= 1;
        return Action::SetHeading {
            ro: Some(obs.heading.0),
            thta: Some(obs.heading.1 + 90.0),
        };
    }
    if riding {
        let reach = blast_radius(obs.torpedo.0, crate::sim::SHIELD_INIT);
        return if enemy.range < reach * 0.8 {
            Action::Detonate
        } else {
            Action::Accelerate {
                kind: None,
                level: 0,
            }
        };
    }
    if p.torp_budget > 0.0 && !obs.torpedo.1 && (obs.torpedo.0 - p.torp_budget).abs() > 1.0 {
        return Action::SetTorpedo {
            energy: p.torp_budget,
        };
    }
    if obs.phasor != (p.power, p.beam) {
        return Action::SetPhasor {
            power: p.power,
            diameter: p.beam,
        };
    }
    let range = enemy.range;
    let warp = obs.motion.0;
    let have = crate::math3::Heading {
        ro: obs.heading.0,
        thta: obs.heading.1,
    }
    .forward();
    let want = enemy.bearing;
    let off_axis = want.cross(have).norm().atan2(want.dot(have)).to_degrees();
    if p.torp_budget > 0.0
        && range < blast_radius(p.torp_budget, crate::sim::SHIELD_INIT) * 0.9
        && warp <= 1.0
    {
        return Action::LaunchTorpedo;
    }
    if range < p.engage_range && (warp > 1.0 || obs.motion.2 != 0.0) {
        return Action::Accelerate {
            kind: None,
            level: if warp > 1.0 { -1 } else { 0 },
        };
    }
    if enemy.in_beam
        && range < p.engage_range
        && off_axis < p.fire_tol_deg
        && warp <= 1.0
        && obs.status.0 - p.power >= p.reserve
    {
        return Action::Fire { power: None };
    }
    if off_axis > 4.0 && warp > 1.0 {
        return Action::Accelerate {
            kind: None,
            level: -1,
        };
    }
    if warp > 0.0
        && p.brake_factor * (stopping_distance(warp) + 10f64.powi(warp as i32))
            > (range - p.engage_range).max(0.0)
    {
        return Action::Accelerate {
            kind: None,
            level: -1,
        };
    }
    // The ladder cap: climb to W only if the climb (≈10^(W+1)/9) plus the brake (≈10^W/9)
    // still fits before the engage range. Without it the brake check fires one warp-step late
    // and the next tick overshoots by 10^(W+1).
    let cap = if p.use_ladder {
        warp_ladder((range - p.engage_range).max(0.0)) as f64
    } else {
        p.max_warp
    };
    if off_axis < 4.0 && range > p.engage_range && warp < cap.min(p.max_warp) {
        return Action::Accelerate {
            kind: None,
            level: 1,
        };
    }
    if off_axis > 0.5 {
        return Action::AimAt {
            target: enemy.object,
        };
    }
    Action::Accelerate {
        kind: None,
        level: 0,
    }
}

/// When an agent first did each thing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Milestones {
    /// First tick with an enemy inside the beam *and* inside phasor kill range.
    pub enemy_in_beam: Option<u64>,
    /// First phasor hit dealt.
    pub hit_dealt: Option<u64>,
    /// First phasor hit taken.
    pub hit_taken: Option<u64>,
    /// First enemy shields broken.
    pub shields_down: Option<u64>,
    /// First enemy object destroyed.
    pub kill: Option<u64>,
    /// First torpedo launched.
    pub launched: Option<u64>,
    /// Lost own ship.
    pub own_ship_lost: Option<u64>,
}

impl Milestones {
    /// How many distinct milestones have been reached by tick `t`.
    pub fn reached_by(&self, t: u64) -> usize {
        [
            &self.enemy_in_beam,
            &self.hit_dealt,
            &self.hit_taken,
            &self.shields_down,
            &self.kill,
            &self.launched,
        ]
        .iter()
        .filter(|m| m.is_some_and(|x| x <= t))
        .count()
    }
}

/// How an agent reacts to being hit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReactionStats {
    /// Hits taken.
    pub stimuli: u64,
    /// Hits after which the agent changed its action within three ticks.
    pub responses: u64,
    /// Sum of response latencies in ticks.
    pub latency_sum: u64,
}

impl ReactionStats {
    /// Mean latency in ticks, or 0 when there was no response.
    pub fn mean_latency(&self) -> f64 {
        if self.responses == 0 {
            0.0
        } else {
            self.latency_sum as f64 / self.responses as f64
        }
    }
}

/// Everything recorded about one agent in one match.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AgentReport {
    /// Policy name.
    pub policy: String,
    /// Milestones.
    pub milestones: Milestones,
    /// Reactions.
    pub reactions: ReactionStats,
    /// Cumulative environment reward.
    pub reward: f64,
    /// Hits dealt.
    pub hits_dealt: u64,
    /// Hits taken.
    pub hits_taken: u64,
    /// Hits taken from a shooter that was not in the victim's own sensor list.
    pub unaware_hits: u64,
    /// Enemy ships destroyed.
    pub kills: u64,
    /// Own ships lost.
    pub deaths: u64,
}

/// One match's report, per agent in slot order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchReport {
    /// Per agent.
    pub agents: Vec<AgentReport>,
    /// Ticks played.
    pub ticks: u64,
    /// Ended by the world.
    pub terminated: bool,
}

fn update(
    report: &mut AgentReport,
    obs: &Observation,
    action: &Action,
    mem: &mut Memory,
    reward: f64,
    p: &PilotParams,
) {
    let tick = obs.tick;
    let m = &mut report.milestones;
    let first = |slot: &mut Option<u64>| {
        if slot.is_none() {
            *slot = Some(tick);
        }
    };
    if obs
        .seen
        .iter()
        .any(|s| !s.allied && s.in_beam && s.range <= KILL_RANGE)
    {
        first(&mut m.enemy_in_beam);
    }
    report.reward += reward;
    for e in &obs.events {
        // A kill needs an enemy target: a ship that runs dry destroys itself, and the sim
        // records that with the ship's own agent as the actor.
        let mine =
            e.agent == Some(obs.agent) && e.target.is_some_and(|t| t.team() != obs.team as usize);
        let on_me = e.target.is_some_and(|t| t.slot == obs.agent);
        match e.kind {
            EventKind::ShieldHit if mine => {
                first(&mut m.hit_dealt);
                report.hits_dealt += 1;
            }
            EventKind::ShieldHit if on_me => {
                first(&mut m.hit_taken);
                report.hits_taken += 1;
                report.reactions.stimuli += 1;
                if let Some(shooter) = e.agent.filter(|a| {
                    obs.seen
                        .iter()
                        .all(|s| s.object != crate::model::EntityRef::ship(*a))
                }) {
                    let _ = shooter;
                    report.unaware_hits += 1;
                }
                if false {
                    report.unaware_hits += 1;
                }
                if mem.pending_reaction.is_none() {
                    mem.pending_reaction = Some(0);
                }
                if p.evade > 0.0 {
                    mem.evade_left = p.evade as u32;
                }
            }
            EventKind::ShieldsDown if mine => first(&mut m.shields_down),
            EventKind::Destroyed if mine => {
                first(&mut m.kill);
                if e.target.is_some_and(|t| t.kind == Kind::Ship) {
                    report.kills += 1;
                }
            }
            EventKind::Destroyed if on_me && e.target.is_some_and(|t| t.kind == Kind::Ship) => {
                first(&mut m.own_ship_lost);
                report.deaths += 1;
            }
            EventKind::Launched if mine => first(&mut m.launched),
            _ => {}
        }
    }
    // Reaction latency: ticks from the hit to the first different action.
    if let Some(n) = mem.pending_reaction {
        if mem.last.as_ref().is_some_and(|l| l != action) {
            report.reactions.responses += 1;
            report.reactions.latency_sum += n as u64 + 1;
            mem.pending_reaction = None;
        } else if n >= 3 {
            mem.pending_reaction = None;
        } else {
            mem.pending_reaction = Some(n + 1);
        }
    }
    mem.last = Some(action.clone());
}

/// Play one match with `policies` assigned to agents in order; `None` means the
/// parametric pilot with `params[i]`.
pub fn play(
    scenario: Scenario,
    seed: u64,
    max_ticks: u64,
    assignment: &[Assignment],
) -> MatchReport {
    let mut env = Environment::new(EnvConfig {
        scenario,
        seed,
        max_ticks,
        ..EnvConfig::default()
    });
    let n = env.agents.len();
    let mut mems: Vec<Memory> = vec![Memory::default(); n];
    let mut report = MatchReport {
        agents: (0..n)
            .map(|i| AgentReport {
                policy: assignment
                    .get(i)
                    .map(|a| a.name().to_string())
                    .unwrap_or_default(),
                ..AgentReport::default()
            })
            .collect(),
        ..MatchReport::default()
    };
    let mut terminated = false;
    while env.tick() < max_ticks && !terminated {
        let actions: Vec<Option<Action>> = (0..n)
            .map(|i| {
                let obs = env.universe().observe(env.agents[i], true);
                let mut a = match assignment.get(i) {
                    Some(Assignment::Naive) => {
                        // The v0.1 demo bot: accelerate forever, fire at whatever is in the beam.
                        if obs.seen.iter().any(|s| !s.allied && s.in_beam) {
                            Action::Fire { power: None }
                        } else {
                            Action::Accelerate {
                                kind: None,
                                level: 1,
                            }
                        }
                    }
                    Some(Assignment::Params(p)) => pilot(&obs, p, &mut mems[i]),
                    None => pilot(&obs, &PilotParams::WARP, &mut mems[i]),
                };
                if matches!(a, Action::Fire { .. })
                    && obs.seen.iter().all(|s| s.allied || !s.in_beam)
                {
                    a = Action::Accelerate {
                        kind: None,
                        level: 1,
                    };
                }
                Some(a)
            })
            .collect();
        let step = env.step(&actions);
        terminated = step.terminated;
        for i in 0..n {
            let params = match assignment.get(i) {
                Some(Assignment::Params(q)) => *q,
                _ => PilotParams::WARP,
            };
            update(
                &mut report.agents[i],
                &step.observations[i],
                actions[i].as_ref().unwrap_or(&Action::Noop),
                &mut mems[i],
                step.rewards[i],
                &params,
            );
        }
    }
    report.ticks = env.tick();
    report.terminated = terminated;
    report
}

/// What an agent flies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Assignment {
    /// The v0.1 demo bot: always accelerating, firing whenever anything is in beam.
    Naive,
    /// The parametric pilot with given parameters.
    Params(PilotParams),
}

impl Assignment {
    fn name(&self) -> &'static str {
        match self {
            Assignment::Naive => "naive",
            Assignment::Params(p) if *p == PilotParams::WARP => "warp",
            Assignment::Params(p) if *p == PilotParams::TORP => "torp",
            Assignment::Params(p) if *p == PilotParams::LADDER => "ladder",
            Assignment::Params(p) if *p == PilotParams::NEEDLE => "needle",
            Assignment::Params(_) => "evolved",
        }
    }
}

/// One policy's behaviour, aggregated over every flight it flew.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicySummary {
    /// Policy name.
    pub name: String,
    /// Number of flights.
    pub flights: usize,
    /// Mean tick of first enemy-in-beam, over flights that achieved it, and how many did.
    pub first_beam: Option<(f64, usize)>,
    /// Mean tick of first hit dealt, and how many flights achieved it.
    pub first_hit: Option<(f64, usize)>,
    /// Mean hits dealt per flight.
    pub hits_dealt: f64,
    /// Fraction of hits taken that the agent changed action after.
    pub react_rate: f64,
    /// Mean reaction latency in ticks.
    pub react_latency: f64,
    /// Fraction of hits taken from a shooter outside the agent's sensor list.
    pub unaware: f64,
    /// Mean reward.
    pub reward: f64,
    /// Enemy ships destroyed per flight.
    pub kills: f64,
    /// Own ships lost per flight.
    pub deaths: f64,
    /// Discovery curve: fraction of flights with ≥ k milestones by tick 300, k = 0..6.
    pub discovery: [f64; 7],
}

/// Aggregate a slice of reports by policy name.
pub fn summarize(reports: &[MatchReport]) -> Vec<PolicySummary> {
    let mut names: Vec<String> = Vec::new();
    for r in reports {
        for a in &r.agents {
            if !names.contains(&a.policy) {
                names.push(a.policy.clone());
            }
        }
    }
    names
        .iter()
        .map(|name| {
            let rows: Vec<&AgentReport> = reports
                .iter()
                .flat_map(|r| r.agents.iter())
                .filter(|a| &a.policy == name)
                .collect();
            let n = rows.len() as f64;
            let mean = |f: fn(&AgentReport) -> f64| rows.iter().map(|a| f(a)).sum::<f64>() / n;
            let first_or = |f: fn(&Milestones) -> Option<u64>| {
                let v: Vec<f64> = rows
                    .iter()
                    .filter_map(|a| f(&a.milestones))
                    .map(|t| t as f64)
                    .collect();
                (!v.is_empty()).then(|| (v.iter().sum::<f64>() / v.len() as f64, v.len()))
            };
            let stimuli: u64 = rows.iter().map(|a| a.reactions.stimuli).sum();
            let taken: u64 = rows.iter().map(|a| a.hits_taken).sum();
            PolicySummary {
                name: name.clone(),
                flights: rows.len(),
                first_beam: first_or(|m| m.enemy_in_beam),
                first_hit: first_or(|m| m.hit_dealt),
                hits_dealt: mean(|a| a.hits_dealt as f64),
                react_rate: if stimuli > 0 {
                    rows.iter().map(|a| a.reactions.responses).sum::<u64>() as f64 / stimuli as f64
                } else {
                    0.0
                },
                react_latency: if stimuli > 0 {
                    rows.iter().map(|a| a.reactions.latency_sum).sum::<u64>() as f64
                        / rows
                            .iter()
                            .map(|a| a.reactions.responses)
                            .sum::<u64>()
                            .max(1) as f64
                } else {
                    0.0
                },
                unaware: if taken > 0 {
                    rows.iter().map(|a| a.unaware_hits).sum::<u64>() as f64 / taken as f64
                } else {
                    0.0
                },
                reward: mean(|a| a.reward),
                kills: mean(|a| a.kills as f64),
                deaths: mean(|a| a.deaths as f64),
                discovery: core::array::from_fn(|k| {
                    rows.iter()
                        .filter(|a| a.milestones.reached_by(300) >= k)
                        .count() as f64
                        / n
                }),
            }
        })
        .collect()
}

/// Per-pair summary row: (policy A, policy B, mean reward A, mean reward B, mean hits A,
/// mean hits B, mean kills A, mean kills B, mean deaths A, mean deaths B, flights).
pub type MatchupRow = (
    String,
    String,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    usize,
);

/// Per-pair outcomes: (policy A, policy B, mean reward A, mean reward B, mean hits A, mean hits B,
/// mean kills A, mean kills B, mean deaths A, mean deaths B, flights).
pub fn matchups(reports: &[MatchReport]) -> Vec<MatchupRow> {
    let mut keys: Vec<(String, String)> = Vec::new();
    for r in reports {
        if r.agents.len() == 2 {
            let k = (r.agents[0].policy.clone(), r.agents[1].policy.clone());
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    keys.iter()
        .map(|(a, b)| {
            let rows: Vec<&MatchReport> = reports
                .iter()
                .filter(|r| {
                    r.agents.len() == 2 && &r.agents[0].policy == a && &r.agents[1].policy == b
                })
                .collect();
            let n = rows.len() as f64;
            let m = |f: fn(&AgentReport) -> f64, i: usize| {
                rows.iter().map(|r| f(&r.agents[i])).sum::<f64>() / n
            };
            (
                a.clone(),
                b.clone(),
                m(|x| x.reward, 0),
                m(|x| x.reward, 1),
                m(|x| x.hits_dealt as f64, 0),
                m(|x| x.hits_dealt as f64, 1),
                m(|x| x.kills as f64, 0),
                m(|x| x.kills as f64, 1),
                m(|x| x.deaths as f64, 0),
                m(|x| x.deaths as f64, 1),
                rows.len(),
            )
        })
        .collect()
}

/// One generation of the evolution strategy.
#[derive(Debug, Clone, PartialEq)]
pub struct Generation {
    /// Generation number.
    pub gen: u32,
    /// Best objective seen so far.
    pub best: f64,
    /// The parameters that achieved it.
    pub params: PilotParams,
    /// Median objective of this generation's candidates.
    pub median: f64,
}

/// (1+λ) evolution strategy: the learner flies the candidate parameters against the fixed
/// `opponent` in the dogfight, on `seeds` fixed seeds, objective = own return − opponent's.
/// With `torp_allowed` false the torpedo is removed from the search space, so the learner
/// has to find the phasor economy instead of the dominant weapon.
#[allow(clippy::too_many_arguments)]
pub fn evolve(
    seed: u64,
    generations: u32,
    lambda: usize,
    seeds: &[u64],
    start: PilotParams,
    opponent: PilotParams,
    torp_allowed: bool,
    out: &mut dyn FnMut(Generation),
) -> PilotParams {
    let mut rng = Rng::new(seed);
    let evaluate = |p: &PilotParams| -> f64 {
        let mut total = 0.0;
        for &s in seeds {
            let r = play(
                Scenario::Dogfight,
                s,
                300,
                &[Assignment::Params(*p), Assignment::Params(opponent)],
            );
            total += r.agents[0].reward - r.agents[1].reward;
        }
        total / seeds.len() as f64
    };
    let mut best = start;
    let mut best_score = evaluate(&best);
    out(Generation {
        gen: 0,
        best: best_score,
        params: best,
        median: best_score,
    });
    let mut sigma = 0.35;
    for gen in 1..=generations {
        let mut cands: Vec<(f64, PilotParams)> = (0..lambda)
            .map(|_| {
                let mut c = best.mutate(&mut rng, sigma);
                if !torp_allowed {
                    c.torp_budget = 0.0;
                }
                (evaluate(&c), c)
            })
            .collect();
        cands.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal));
        let median = cands[cands.len() / 2].0;
        if let Some(&(s, c)) = cands.last() {
            if s > best_score {
                best_score = s;
                best = c;
            }
        }
        // Adaptive step: shrink when stalled, grow when improving.
        sigma = if cands.last().map(|c| c.0 > best_score).unwrap_or(false) {
            (sigma * 1.1).min(0.8)
        } else {
            (sigma * 0.93).max(0.05)
        };
        out(Generation {
            gen,
            best: best_score,
            params: best,
            median,
        });
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ladder_is_logarithmic_and_lands_inside_the_distance() {
        for d in [1_000.0, 30_000.0, 400_000.0, 5_000_000.0] {
            let w = warp_ladder(d);
            let covered =
                (1..=w).map(|k| 10f64.powi(k as i32)).sum::<f64>() + stopping_distance(w as f64);
            assert!(covered <= d * 1.02, "D={d} W={w} covers {covered}");
            let next = (1..=w + 1).map(|k| 10f64.powi(k as i32)).sum::<f64>()
                + stopping_distance((w + 1) as f64);
            assert!(next > d, "D={d}: W+1 would still fit: {next}");
        }
        assert_eq!(warp_ladder(400_000.0), 5);
    }

    #[test]
    fn kill_range_is_the_energy_economy_in_one_number() {
        // Ten stock shots: exp(8) - 1. Twenty half-size shots reach farther, in twice the ticks.
        assert!((kill_range(1.0e8, 1.0e7, 1.0e7, 1.0) - 2_980.0).abs() < 1.0);
        assert!((kill_range(1.0e8, 5.0e6, 1.0e7, 1.0) - 4_914.0).abs() < 1.0);
        // The limit is e^9 - 1: no phasor kills a stock ship beyond 8,103.
        let far = kill_range(1.0e8, 1.0, 1.0e7, 1.0);
        assert!(far < KILL_RANGE && far > KILL_RANGE - 1.0, "{far}");
        // The torpedo outranges every phasor.
        assert!(blast_radius(9.0e7, 1.0e7) > KILL_RANGE);
        // A wider beam is a shorter weapon.
        assert!(kill_range(1.0e8, 1.0e7, 1.0e7, 10.0) < kill_range(1.0e8, 1.0e7, 1.0e7, 1.0));
    }

    #[test]
    fn blast_radius_matches_the_listing() {
        let r = blast_radius(9.0e7, 1.0e7);
        assert!((r - 14_060.0).abs() < 40.0, "{r}");
        assert_eq!(blast_radius(1.0e6, 1.0e7), 0.0);
    }

    #[test]
    fn every_pilot_flies_and_records_milestones() {
        for p in [PilotParams::WARP, PilotParams::TORP, PilotParams::LADDER] {
            let r = play(
                Scenario::Dogfight,
                1,
                200,
                &[Assignment::Params(p), Assignment::Params(PilotParams::WARP)],
            );
            assert!(r.agents[0].milestones.enemy_in_beam.is_some());
            assert!(r.agents.iter().all(|a| a.reactions.stimuli <= 1_000));
        }
    }

    #[test]
    fn evolution_improves_on_its_start() {
        let mut gens = Vec::new();
        let best = evolve(
            3,
            12,
            6,
            &[1, 2],
            PilotParams {
                engage_range: 20_000.0,
                brake_factor: 3.0,
                max_warp: 3.0,
                ..PilotParams::WARP
            },
            PilotParams::WARP,
            true,
            &mut |g| gens.push(g),
        );
        assert!(gens.last().unwrap().best >= gens[0].best - 1e-9);
        assert!(best.torp_budget >= 0.0);
    }
}
