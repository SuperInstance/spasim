//! The environment: a Gymnasium-style wrapper around [`Universe`].
//!
//! SPASIM had no score and no ending — it was a place, not a game with a result. To make
//! it a *training ground* we add the conventions the agent-environment literature settled
//! on (Gymnasium; AgentGym arXiv:2406.04151; Meta ARE arXiv:2509.17158):
//!
//! * `reset(seed)` → first observations; `step(actions)` → observations, rewards,
//!   `terminated`, `truncated`, info;
//! * `terminated` is decided by the world (one team left, or an operator condenses the
//!   universe); `truncated` only by [`EnvConfig::max_ticks`];
//! * everything is a pure function of the seed and the action sequence — no clocks, no
//!   thread timing, one [`crate::rng::Rng`] — so a rollout can be replayed exactly and pinned by a
//!   hash in CI (a convention SuperInstance uses in `quilt-pincher`).
//!
//! Rewards are an addition and are shaped so that the original's incentives survive:
//! hurting enemies, protecting your own ship and base, keeping your planet content.

use crate::commands::{Action, CommandError};
use crate::model::{EntityRef, Kind, Team, SLOTS_PER_TEAM};
use crate::observe::Observation;
use crate::sim::{EventKind, Universe};

/// Weights for the reward. All zero gives the original: a place with no score.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RewardWeights {
    /// Per unit of phasor energy absorbed by an enemy's shields.
    pub shield_hit: f64,
    /// Per shield-breaking hit on an enemy.
    pub shields_down: f64,
    /// For destroying an enemy ship.
    pub kill_ship: f64,
    /// For destroying an enemy base.
    pub kill_base: f64,
    /// For losing your own ship.
    pub lose_ship: f64,
    /// For losing your own base.
    pub lose_base: f64,
    /// Per tick of repair.
    pub repair: f64,
    /// Per tick, for having your own planet's standard of living above 0.8.
    pub content_planet: f64,
    /// When your planet revolts.
    pub revolt: f64,
    /// Per tick alive.
    pub alive: f64,
}

impl Default for RewardWeights {
    fn default() -> Self {
        Self {
            shield_hit: 1.0e-7,
            shields_down: 0.5,
            kill_ship: 1.0,
            kill_base: 3.0,
            lose_ship: -1.0,
            lose_base: -3.0,
            repair: 0.05,
            content_planet: 0.01,
            revolt: -0.5,
            alive: 0.01,
        }
    }
}

/// Scenario presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// One ship per side, two teams.
    Duel,
    /// Two players per team, all four teams.
    Melee,
    /// Six players per team, all four teams, the full 24-slot universe.
    Full,
    /// One player per team with no enemies in range; the economy is the task.
    Economy,
    /// Two ships 30,000 units apart, face to face, at warp 0: a fight from tick one.
    Dogfight,
}

impl Scenario {
    /// Teams and players per team.
    pub fn roster(self) -> Vec<(Team, usize)> {
        match self {
            Scenario::Duel => vec![(Team::Fouriers, 1), (Team::Lasers, 1)],
            Scenario::Economy => Team::ALL.iter().map(|t| (*t, 1)).collect(),
            Scenario::Melee => Team::ALL.iter().map(|t| (*t, 2)).collect(),
            Scenario::Full => Team::ALL.iter().map(|t| (*t, SLOTS_PER_TEAM)).collect(),
            Scenario::Dogfight => vec![(Team::Fouriers, 1), (Team::Lasers, 1)],
        }
    }
    /// Parse from text.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "duel" => Some(Scenario::Duel),
            "melee" => Some(Scenario::Melee),
            "full" => Some(Scenario::Full),
            "economy" => Some(Scenario::Economy),
            "dogfight" => Some(Scenario::Dogfight),
            _ => None,
        }
    }
}

/// Environment configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvConfig {
    /// Scenario roster.
    pub scenario: Scenario,
    /// Seed for universe placement and all randomness.
    pub seed: u64,
    /// Episode length limit.
    pub max_ticks: u64,
    /// Show numeric data for every seen object regardless of the `shodata` flag.
    pub full_observation: bool,
    /// Reward shaping.
    pub reward: RewardWeights,
}

impl Default for EnvConfig {
    fn default() -> Self {
        Self {
            scenario: Scenario::Melee,
            seed: 0,
            max_ticks: 2_000,
            full_observation: true,
            reward: RewardWeights::default(),
        }
    }
}

/// The result of one step.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// Per-agent observation, in slot order.
    pub observations: Vec<Observation>,
    /// Per-agent reward for this step, in slot order.
    pub rewards: Vec<f64>,
    /// The world reached a terminal state.
    pub terminated: bool,
    /// The step limit was reached.
    pub truncated: bool,
    /// Per-agent refusal messages from invalid actions, in slot order.
    pub info: Vec<String>,
}

/// The training ground.
#[derive(Debug, Clone)]
pub struct Environment {
    /// The world.
    pub universe: Universe,
    config: EnvConfig,
    /// Slots that hold an agent this episode, in order.
    pub agents: Vec<usize>,
    tick: u64,
    /// Cumulative reward per agent.
    pub returns: Vec<f64>,
    /// Teams present at the start, used for the termination test.
    teams: Vec<usize>,
    /// Events from the most recent tick, attached to that tick's observations.
    last_events: Vec<crate::sim::Event>,
    /// Teams whose planet has been content (living standard > 0.8) at least once.
    content: std::collections::BTreeSet<usize>,
    /// Play-test counters.
    metrics: Metrics,
}

/// What happened over an episode — the numbers a play-tester wants.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Metrics {
    /// Tick on which any agent first had an enemy inside its beam.
    pub first_beam_tick: Option<u64>,
    /// Smallest distance any agent came to an enemy object.
    pub closest_approach: f64,
    /// Phasor hits absorbed by shields, all agents.
    pub shield_hits: u64,
    /// Shield-breaking hits, all agents.
    pub shields_down: u64,
    /// Objects destroyed, all agents.
    pub destroyed: u64,
    /// Largest speed factor any agent reached.
    pub max_speed: f64,
}

impl Metrics {
    fn record(&mut self, obs: &[Observation], events: &[crate::sim::Event]) {
        use crate::sim::EventKind::*;
        for o in obs {
            self.max_speed = self.max_speed.max(o.motion.1);
            for s in o.seen.iter().filter(|s| !s.allied) {
                self.closest_approach = if self.closest_approach == 0.0 {
                    s.range
                } else {
                    self.closest_approach.min(s.range)
                };
                if s.in_beam && self.first_beam_tick.is_none() {
                    self.first_beam_tick = Some(o.tick);
                }
            }
        }
        for e in events {
            match e.kind {
                ShieldHit => self.shield_hits += 1,
                ShieldsDown => self.shields_down += 1,
                Destroyed => self.destroyed += 1,
                _ => {}
            }
        }
    }
}

impl Environment {
    /// Create and reset.
    pub fn new(config: EnvConfig) -> Self {
        let mut env = Self {
            universe: Universe::new(config.seed),
            config,
            agents: Vec::new(),
            tick: 0,
            returns: Vec::new(),
            teams: Vec::new(),
            last_events: Vec::new(),
            content: Default::default(),
            metrics: Metrics::default(),
        };
        env.reset(None);
        env
    }

    /// The world.
    pub fn universe(&self) -> &Universe {
        &self.universe
    }

    /// The active configuration.
    pub fn config(&self) -> &EnvConfig {
        &self.config
    }

    /// Ticks elapsed this episode.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Reset the episode. A seed overrides [`EnvConfig::seed`].
    pub fn reset(&mut self, seed: Option<u64>) -> Vec<Observation> {
        if let Some(s) = seed {
            self.config.seed = s;
        }
        self.universe = Universe::new(self.config.seed);
        self.agents.clear();
        self.returns.clear();
        self.teams.clear();
        self.tick = 0;
        for (team, n) in self.config.scenario.roster() {
            self.teams.push(team as usize);
            for i in 0..n {
                let name = format!("{}{}", team.letter(), i + 1);
                if let Ok(slot) = self.universe.sign_on(
                    team,
                    &name,
                    slot_station(team as usize * SLOTS_PER_TEAM + i),
                ) {
                    self.agents.push(slot);
                    self.returns.push(0.0);
                }
            }
        }
        if self.config.scenario == Scenario::Dogfight && self.agents.len() == 2 {
            self.universe
                .place_dogfight(self.agents[0], self.agents[1], 30_000.0);
        }
        self.universe.drain_events();
        self.observe()
    }

    /// Advance one tick with one action per agent (same order as `observations`).
    /// `None` means "do nothing".
    pub fn step(&mut self, actions: &[Option<Action>]) -> Step {
        let mut rewards = vec![0.0; self.agents.len()];
        let mut info = vec![String::new(); self.agents.len()];
        let mut alive_bonus = vec![0.0; self.agents.len()];
        for (i, slot) in self.agents.iter().enumerate() {
            let action = actions.get(i).cloned().flatten().unwrap_or(Action::Noop);
            match self.universe.apply(*slot, &action) {
                Ok(()) => {}
                Err(CommandError::NotSignedOn) => {}
                Err(e) => info[i] = e.to_string(),
            }
            let own_team = self.universe.agent(*slot).map(|a| a.student.team());
            if self.universe.alive(EntityRef::ship(*slot)) {
                alive_bonus[i] += self.config.reward.alive;
            }
            if let Some(t) = own_team {
                if self.universe.common.get(crate::words::PSOL, t) > 0.8 {
                    alive_bonus[i] += self.config.reward.content_planet;
                }
            }
        }
        self.universe.tick();
        self.tick += 1;
        let events = self.universe.drain_events();
        self.last_events = events.clone();
        for event in &events {
            let event = event.clone();
            let w = &self.config.reward;
            let shooter = event
                .agent
                .and_then(|a| self.agents.iter().position(|s| *s == a));
            let owner = event
                .target
                .map(|t| t.slot)
                .and_then(|s| self.agents.iter().position(|a| *a == s));
            match event.kind {
                EventKind::ShieldHit => {
                    if let (Some(i), Some(t)) = (shooter, event.target) {
                        let hit = event
                            .text
                            .trim_start_matches("power=")
                            .trim_end_matches(" unit hit on shields")
                            .parse::<f64>()
                            .unwrap_or(0.0);
                        if self.enemy(i, t) {
                            rewards[i] += w.shield_hit * hit;
                        }
                    }
                }
                EventKind::ShieldsDown => {
                    if let (Some(i), Some(t)) = (shooter, event.target) {
                        if self.enemy(i, t) {
                            rewards[i] += w.shields_down;
                        }
                    }
                }
                EventKind::Destroyed => {
                    if let (Some(i), Some(t)) = (shooter, event.target) {
                        if self.enemy(i, t) {
                            rewards[i] += if t.kind == Kind::Base {
                                w.kill_base
                            } else {
                                w.kill_ship
                            };
                        }
                    }
                    if let (Some(i), Some(t)) = (owner, event.target) {
                        if shooter != owner {
                            rewards[i] += match t.kind {
                                Kind::Ship => w.lose_ship,
                                Kind::Base => w.lose_base,
                                Kind::Torp => 0.0,
                            };
                        }
                    }
                }
                EventKind::Repaired => {
                    if let Some(i) = shooter {
                        rewards[i] += w.repair;
                    }
                }
                EventKind::Revolt => {
                    // Play-test F4: every planet *starts* at a living standard of 0.3, below the
                    // revolt threshold, so the first economy tick revolts through no fault of the
                    // agent. Penalise only a fall from contentment.
                    let team = Team::ALL
                        .iter()
                        .position(|t| event.text.starts_with(t.plain()));
                    if team.is_some_and(|t| self.content.remove(&t)) {
                        for (i, slot) in self.agents.iter().enumerate() {
                            if self.universe.agent(*slot).map(|a| a.student.team()) == team {
                                rewards[i] += w.revolt;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        for (i, slot) in self.agents.iter().enumerate() {
            if let Some(a) = self.universe.agent(*slot) {
                let t = a.student.team();
                if self.universe.common.get(crate::words::PSOL, t) > 0.8 {
                    rewards[i] += self.config.reward.content_planet;
                    self.content.insert(t);
                }
                if self.universe.alive(EntityRef::ship(*slot)) {
                    rewards[i] += self.config.reward.alive;
                }
            }
            self.returns[i] += rewards[i];
        }
        let _ = alive_bonus;
        let living = self.universe.living_teams();
        let teams_left = living.iter().filter(|t| self.teams.contains(t)).count();
        let terminated = self.universe.condensing() || teams_left <= 1;
        let truncated = !terminated && self.tick >= self.config.max_ticks;
        let observations = self.observe_with_events(&self.last_events);
        self.metrics.record(&observations, &events);
        Step {
            observations,
            rewards,
            terminated,
            truncated,
            info,
        }
    }

    fn enemy(&self, agent_index: usize, target: EntityRef) -> bool {
        let slot = self.agents[agent_index];
        self.universe
            .agent(slot)
            .map(|a| !self.universe.common.allied(a.student.team(), target.team()))
            .unwrap_or(false)
    }

    /// Observations for every agent this episode.
    pub fn observe(&self) -> Vec<Observation> {
        self.observe_with_events(&[])
    }

    fn observe_with_events(&self, events: &[crate::sim::Event]) -> Vec<Observation> {
        self.agents
            .iter()
            .map(|s| {
                self.universe
                    .observe(*s, self.config.full_observation)
                    .with_events(events)
            })
            .collect()
    }

    /// Play-test metrics for the episode so far.
    pub fn metrics(&self) -> &Metrics {
        &self.metrics
    }

    /// A hash of the whole world, for pinning determinism in tests.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for w in self.universe.common.as_slice() {
            let bytes = if w.is_finite() {
                w.to_bits()
            } else {
                0x7ff8000000000000
            };
            for b in bytes.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
        for a in &self.universe.agents {
            for w in a.as_ref().map(|a| a.student.as_slice()).unwrap_or(&[]) {
                let bytes = if w.is_finite() {
                    w.to_bits()
                } else {
                    0x7ff8000000000000
                };
                for b in bytes.to_le_bytes() {
                    h ^= b as u64;
                    h = h.wrapping_mul(0x100000001b3);
                }
            }
        }
        h
    }
}

fn slot_station(slot: usize) -> u64 {
    slot as u64 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scripted(seed: u64) -> (Environment, Vec<f64>, u64, bool, bool) {
        let mut env = Environment::new(EnvConfig {
            scenario: Scenario::Duel,
            seed,
            max_ticks: 120,
            ..EnvConfig::default()
        });
        env.reset(None);
        let mut returns = Vec::new();
        let mut last = None;
        for t in 0..120u64 {
            let n = env.agents.len();
            let actions: Vec<Option<Action>> = (0..n)
                .map(|i| {
                    let o = &env.observe()[i];
                    let enemy = o
                        .seen
                        .iter()
                        .find(|s| !s.allied && s.object.kind == Kind::Ship);
                    let mut acts = vec![Some(Action::Accelerate {
                        kind: None,
                        level: 1,
                    })];
                    if let Some(e) = enemy {
                        acts.push(Some(Action::AimAt { target: e.object }));
                        if e.in_view {
                            acts.push(Some(Action::Fire { power: Some(1e6) }));
                        }
                    }
                    acts[(t as usize + i) % acts.len()].clone()
                })
                .collect();
            let step = env.step(&actions);
            if step.terminated || step.truncated {
                last = Some((step.terminated, step.truncated));
                break;
            }
        }
        for (i, _) in env.agents.iter().enumerate() {
            returns.push(env.returns[i]);
        }
        let (term, trunc) = last.unwrap_or((false, true));
        (env, returns, 0, term, trunc)
    }

    #[test]
    fn same_seed_same_rollout() {
        let a = scripted(7);
        let b = scripted(7);
        assert_eq!(a.0.fingerprint(), b.0.fingerprint());
        assert_eq!(a.1, b.1);
        assert_eq!(a.3, b.3);
        let c = scripted(8);
        assert_ne!(
            a.0.fingerprint(),
            c.0.fingerprint(),
            "different seeds give different universes"
        );
    }

    #[test]
    fn reset_clears_state() {
        let mut env = Environment::new(EnvConfig {
            scenario: Scenario::Melee,
            seed: 3,
            ..EnvConfig::default()
        });
        env.step(&[Some(Action::Accelerate {
            kind: None,
            level: 1,
        })]);
        env.reset(Some(3));
        assert_eq!(env.tick(), 0);
        assert!(env.returns.iter().all(|r| *r == 0.0));
        assert_eq!(env.agents.len(), 8);
    }

    #[test]
    fn invalid_actions_are_reported_not_fatal() {
        let mut env = Environment::new(EnvConfig {
            scenario: Scenario::Duel,
            seed: 1,
            ..EnvConfig::default()
        });
        let step = env.step(&[Some(Action::Detonate), Some(Action::Repair)]);
        assert!(step.info[0].contains("torp"), "{}", step.info[0]);
        assert!(!step.terminated);
    }

    #[test]
    fn truncation_at_limit() {
        let mut env = Environment::new(EnvConfig {
            scenario: Scenario::Duel,
            seed: 1,
            max_ticks: 5,
            ..EnvConfig::default()
        });
        for _ in 0..4 {
            let s = env.step(&[]);
            assert!(!s.truncated);
        }
        assert!(env.step(&[]).truncated);
    }

    #[test]
    fn observations_are_json_and_features() {
        let env = Environment::new(EnvConfig::default());
        for o in env.observe() {
            assert_eq!(o.features().len(), crate::observe::OBS_DIM);
            assert!(o.to_json().contains("\"planets\""));
        }
    }

    #[test]
    fn zero_weights_reproduce_the_original_no_score() {
        let mut env = Environment::new(EnvConfig {
            scenario: Scenario::Melee,
            seed: 2,
            reward: RewardWeights {
                shield_hit: 0.0,
                shields_down: 0.0,
                kill_ship: 0.0,
                kill_base: 0.0,
                lose_ship: 0.0,
                lose_base: 0.0,
                repair: 0.0,
                content_planet: 0.0,
                revolt: 0.0,
                alive: 0.0,
            },
            ..EnvConfig::default()
        });
        let s = env.step(&[]);
        assert!(s.rewards.iter().all(|r| *r == 0.0));
    }
}
