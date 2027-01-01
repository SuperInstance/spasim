//! The universe: sign-on, motion, combat and planetary economics.
//!
//! Every number here is transcribed from a unit of the TUTOR listing, and the doc
//! comments name the unit and line. Where the listing is self-contradictory (it is a
//! mid-"overhaul" snapshot — the title screen says so) the resolution is marked
//! **Resolution** and explained.
//!
//! The original had no score and no winner: it was a shared space. This module adds
//! an [`Event`] log, which the agent layer turns into rewards and observations.

use crate::commands::{Action, CommandError, Resource};
use crate::math3::{Camera, Heading, Vec3};
use crate::model::{EntityRef, Kind, Team, NEUTRAL_PLANET, PLANETS, SLOTS, SLOTS_PER_TEAM, TEAMS};
use crate::rng::Rng;
use crate::words::{self, flag, Common, Student};

/// `10&8` — energy at sign-on (lines 196, 201).
pub const ENERGY_INIT: f64 = 1.0e8;
/// `10&7` — shield strength at sign-on (lines 198).
pub const SHIELD_INIT: f64 = 1.0e7;
/// `pls=10000` — planet radius (line 13).
pub const PLANET_RADIUS: f64 = 10_000.0;
/// `pls/4` — how close you must be to load (line 1177).
pub const LOAD_RANGE: f64 = PLANET_RADIUS / 4.0;
/// Half-width of the universe: `randu wx1,10&5\2` centred on zero (lines 216–217).
pub const UNIVERSE_EXTENT: f64 = 1.0e5;
/// Planets are placed within ±`10&6/2` (lines 406–407).
pub const PLANET_EXTENT: f64 = 5.0e5;
/// `ppop←10&7` — initial population (line 399).
pub const POPULATION_INIT: f64 = 1.0e7;
/// Standard of living below which a planet revolts: `wr/3` with `wr = π/2` (line 1289).
pub const REVOLT_THRESHOLD: f64 = core::f64::consts::FRAC_PI_2 / 3.0;
/// A revolt lasts `60/wr` ticks (line 1289).
pub const REVOLT_TICKS: f64 = 60.0 / core::f64::consts::FRAC_PI_2;
/// Economic update interval. The listing gates on `clock−time` in two inconsistent
/// ways (lines 1273 and 1276: "exactly 2" and "more than 20"); 20 is the value that
/// makes the growth/consumption arithmetic sensible. **Resolution.**
pub const PLANET_PERIOD: u64 = 20;
/// The neutral planet regenerates `10&8` material per tick (line 1293).
pub const NEUTRAL_GROWTH: f64 = 1.0e8;

/// Why a sign-on was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignOnError {
    /// All six slots of that team are taken ("No room on that team.", line 168).
    NoRoom,
    /// The universe is condensing after an operator backout (line 155).
    Condensing,
    /// The team index was out of range.
    BadTeam,
}

/// Something that happened, for rewards, rendering and observations.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Tick it happened on.
    pub tick: u64,
    /// The agent whose action caused it, if any.
    pub agent: Option<usize>,
    /// The object it happened to, if any.
    pub target: Option<EntityRef>,
    /// What happened.
    pub kind: EventKind,
    /// A human-readable line, in the original's voice where it had one.
    pub text: String,
}

/// Kinds of event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// A player joined a team.
    SignedOn,
    /// A player left; resources returned to the planet.
    WrappedUp,
    /// A phasor hit was absorbed by shields ("power=N unit hit on shields", line 558).
    ShieldHit,
    /// A phasor broke through shields ("Shields Down", line 538).
    ShieldsDown,
    /// An object was destroyed ("SHIP DESTROYED", line 1447).
    Destroyed,
    /// A torpedo was launched.
    Launched,
    /// A torpedo was detonated ("DETONATE", line 1496).
    Detonated,
    /// Repair progressed.
    Repaired,
    /// Material or energy was loaded at a planet.
    Loaded,
    /// Material or energy was transported between objects.
    Transported,
    /// A message was posted.
    Message,
    /// A planet's proletariat revolted ("PLANETARY PROLETARIAT REVOLT", line 1386).
    Revolt,
    /// A planet in revolt lost population.
    Famine,
    /// The request could not be honoured (energy, material, range, control).
    Refused,
    /// An operator started a backout ("Backout in progress", line 1015).
    Backout,
}

/// A player: their private student block plus identity.
#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    /// TUTOR `v`-space.
    pub student: Student,
    /// Sign-on name (`nam`, 24 characters in the original).
    pub name: String,
    /// Pseudonym shown in rosters (`pnam`).
    pub pseudonym: String,
    /// Terminal station id (`stat`), used by the backout logic.
    pub station: u64,
}

/// Index of an agent = its slot (0..24).
pub type AgentId = usize;

/// The shared universe.
#[derive(Debug, Clone)]
pub struct Universe {
    /// The common block.
    pub common: Common,
    /// One agent per slot; `None` where nobody has signed on.
    pub agents: Vec<Option<Agent>>,
    /// Deterministic randomness for the universe (`randu`).
    pub rng: Rng,
    /// Everything that happened, in order. Call [`Universe::drain_events`] each tick.
    pub events: Vec<Event>,
    /// Tick on which each object was destroyed, for the five-tick explosion flash
    /// (the original reused the energy word as this timer — line 552).
    destroyed_at: Vec<Option<u64>>,
}

/// A default heading, for callers that need one (planets have no orientation).
pub fn default_heading() -> Heading {
    Heading::default()
}

/// Destroy an object (`destme`, lines 1440–1465): position → `.`, energy → −1,
/// exist bit cleared. The original reused the energy word as an explosion timer
/// (line 552); we keep a separate table.
fn destroy(
    common: &mut Common,
    agents: &mut [Option<Agent>],
    events: &mut Vec<Event>,
    destroyed_at: &mut [Option<u64>],
    object: EntityRef,
    by: Option<usize>,
) {
    common.set_position(object, None);
    common.set(words::AE, object.index(), -1.0);
    destroyed_at[object.index()] = Some(common.clock());
    if let Some(a) = agents[object.slot].as_mut() {
        a.student.set_exists(object.kind, false);
        if a.student.controlled().kind == object.kind {
            a.student.set(words::ISAVE, 0, 0.0);
            a.student.set_bit(flag::CONTORP, false);
            a.student.set_bit(flag::CONBASE, false);
        }
    }
    events.push(Event {
        tick: common.clock(),
        agent: by,
        target: Some(object),
        kind: EventKind::Destroyed,
        text: format!("{object} DESTROYED"),
    });
}

/// Write an object's heading into the shared sines/cosines (`move`, lines 429–437).
fn publish_orientation(common: &mut Common, object: EntityRef, heading: Heading) {
    // Only the 24 ships have published trig in the common block (`snt…csr`, 24 words
    // each); a base's or torpedo's heading lives in its owner's student block.
    if object.kind != Kind::Ship {
        return;
    }
    let (sr, cr) = heading.ro.to_radians().sin_cos();
    let (st, ct) = heading.thta.to_radians().sin_cos();
    let i = object.slot;
    common.set(words::SNR, i, cr); // sin(90−ro) = cos(ro)
    common.set(words::CSR, i, sr); // cos(90−ro) = sin(ro)
    common.set(words::SNT, i, st);
    common.set(words::CST, i, ct);
}

/// Planet position.
fn planet_pos(common: &Common, planet: usize) -> Vec3 {
    Vec3::new(
        common.get(words::POX, planet),
        common.get(words::POY, planet),
        common.get(words::POZ, planet),
    )
}

impl Default for Universe {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Universe {
    /// A fresh universe from a seed: `initial common,ranplan` (lines 115, 391–413).
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut common = Common::new();
        for i in 0..72 {
            common.set_position(EntityRef::new(Kind::from_index(i / SLOTS), i % SLOTS), None);
            common.set(words::AE, i, -1.0);
        }
        // ranplan: population 10^7, standard of living .3, man-skill .3, no energy,
        // revolt timer at now, each team allied with itself.
        for t in 0..TEAMS {
            common.set(words::PPOP, t, POPULATION_INIT);
            common.set(words::PSOL, t, 0.3);
            common.set(words::PSKIL, t, 0.3);
            common.set(words::PAE, t, 0.0);
            common.set(words::PMAT, t, 0.0);
            common.set(words::PTIME, t, 0.0);
            common.set(words::REVOLT, t, 0.0);
            for u in 0..TEAMS {
                common.set(words::ALLY, t * TEAMS + u, if t == u { 1.0 } else { 0.0 });
            }
        }
        // Each planet gets two random draws per axis, each within ±5×10^5.
        for p in 0..TEAMS {
            for axis in [words::POX, words::POY, words::POZ] {
                let a = rng.between(-PLANET_EXTENT / 2.0, PLANET_EXTENT / 2.0);
                let b = rng.between(-PLANET_EXTENT / 2.0, PLANET_EXTENT / 2.0);
                let v = if p == 0 { a.min(b) } else { a.max(b) };
                common.set(axis, p, v);
            }
        }
        // Planet 4, the neutral one, sits at 1000× planet 1 (lines 411–413).
        for axis in [words::POX, words::POY, words::POZ] {
            common.set(axis, NEUTRAL_PLANET, common.get(axis, 0) * 1000.0);
        }
        common.set(words::PMAT, NEUTRAL_PLANET, 0.0);
        common.set(words::CONDEN, 0, 0.0);
        common.set(words::USERSIN, 0, 0.0);
        Self {
            common,
            agents: (0..SLOTS).map(|_| None).collect(),
            rng,
            events: Vec::new(),
            destroyed_at: vec![None; 72],
        }
    }

    /// Is the universe condensing (an operator backout is in progress)?
    pub fn condensing(&self) -> bool {
        let c = self.common.get(words::CONDEN, 0);
        c > self.common.clock() as f64
    }

    /// Operator backout: nobody may sign on and everyone is asked to leave for
    /// `minutes` (`backout`, lines 1001–1037).
    pub fn backout(&mut self, minutes: u64) {
        let until = self.common.clock() as f64 + 60.0 * minutes as f64;
        self.common.set(words::CONDEN, 0, until);
        self.common.set(words::BSTAT, 0, 1.0);
        self.events.push(Event {
            tick: self.common.clock(),
            agent: None,
            target: None,
            kind: EventKind::Backout,
            text: format!("Backout in progress for {minutes} min"),
        });
    }

    /// Remove every event (call once per tick after reading them).
    pub fn drain_events(&mut self) -> Vec<Event> {
        core::mem::take(&mut self.events)
    }

    /// Tick an object was destroyed on, if it was.
    pub fn destroyed_at(&self, object: EntityRef) -> Option<u64> {
        self.destroyed_at[object.index()]
    }

    /// Is the object present and not destroyed?
    pub fn alive(&self, object: EntityRef) -> bool {
        self.common.is_alive(object)
    }

    /// The agent in `slot`, if any.
    pub fn agent(&self, slot: usize) -> Option<&Agent> {
        self.agents.get(slot).and_then(Option::as_ref)
    }

    /// Does the team still have a live ship or base?
    pub fn team_alive(&self, team: usize) -> bool {
        (0..SLOTS_PER_TEAM).any(|i| {
            let slot = team * SLOTS_PER_TEAM + i;
            self.alive(EntityRef::ship(slot)) || self.alive(EntityRef::base(slot))
        })
    }

    /// Teams with at least one live ship or base.
    pub fn living_teams(&self) -> Vec<usize> {
        (0..TEAMS).filter(|t| self.team_alive(*t)).collect()
    }

    /// Planet position.
    pub fn planet_position(&self, planet: usize) -> Vec3 {
        planet_pos(&self.common, planet)
    }

    /// An object's heading, recovered from its published sines and cosines.
    pub fn heading(&self, object: EntityRef) -> Heading {
        if object.kind == Kind::Ship {
            let i = object.slot;
            let ro = self
                .common
                .get(words::SNR, i)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees(); // snr = cos(ro)
            let thta = self
                .common
                .get(words::SNT, i)
                .atan2(self.common.get(words::CST, i))
                .to_degrees();
            return Heading { ro, thta }.normalized();
        }
        self.agents[object.slot]
            .as_ref()
            .map(|a| a.student.heading(object.kind))
            .unwrap_or_default()
    }

    /// Sign on to a team (`signon`, `initv`, `mycoord`, lines 145–223).
    pub fn sign_on(
        &mut self,
        team: Team,
        name: &str,
        station: u64,
    ) -> Result<AgentId, SignOnError> {
        if self.condensing() {
            return Err(SignOnError::Condensing);
        }
        let first = team as usize * SLOTS_PER_TEAM;
        let slot = (first..first + SLOTS_PER_TEAM)
            .find(|s| self.agents[*s].is_none())
            .ok_or(SignOnError::NoRoom)?;
        let mut student = Student::new();
        student.set(words::SNO, 0, slot as f64 + 1.0);
        student.set(words::TYPE, 0, team as usize as f64 + 1.0);
        student.set(words::STATION, 0, station as f64);
        student.set(words::ISAVE, 0, 0.0);
        student.set(words::DIST, 0, 10.0);
        student.set(words::VR, 0, 10.0f64 / (25.0f64 + 100.0).sqrt());
        student.set(words::MAGDIR, 0, 1.0);
        student.set(words::PPOW, 0, 1.0);
        student.set(words::PD, 0, 1.0);
        student.set(words::GOAL, 0, -(team as usize as f64 + 1.0));
        student.set(words::VF, 0, 0.0);
        student.set(words::DIRFLG, 0, 1.0);
        student.set(words::TSWIT, 0, team as usize as f64 * 6.0);
        student.set(words::ODAM, 0, 100.0);
        student.set(words::LASD, 0, 0.0);
        for k in 0..3 {
            let h = Heading::default();
            student.set(words::RO, k, h.ro);
            student.set(words::THTA, k, h.thta);
            student.set(words::FINRO, k, h.ro);
            student.set(words::FTHTA, k, h.thta);
            student.set(words::WARP, k, 0.0);
            student.set(words::ACCEL, k, 0.0);
            student.set(words::R, k, 1.0);
            student.set(words::CTHT, k, 1.0);
            student.set(words::STHT, k, 0.0);
            student.set(words::CROT, k, 1.0);
            student.set(words::SROT, k, 0.0);
        }
        student.set_exists(Kind::Ship, true);
        student.set_exists(Kind::Base, true);
        student.set_exists(Kind::Torp, false);
        let t = team as usize;
        let ship = EntityRef::ship(slot);
        let base = EntityRef::base(slot);
        let torp = EntityRef::torp(slot);
        for e in [ship, base] {
            self.common.set(words::AE, e.index(), ENERGY_INIT);
            self.common.set(words::SKIL, e.index48(), 1.0);
            self.common.set(words::MAT, e.index48(), 0.0);
            self.common.set(words::FLD, e.index48(), SHIELD_INIT);
            publish_orientation(&mut self.common, e, Heading::default());
        }
        self.common.set(words::DAM, ship.index48(), 100.0);
        self.common.set(words::DAM, base.index48(), 10_000.0);
        self.common.set(words::AE, torp.index(), 0.0);
        self.common.set(words::TDIS, slot, 0.0);
        self.common.set(words::PTIME, t, self.common.clock() as f64);
        // mycoord: base and ship appear within ±25,000 of the team's planet.
        let offset = self
            .rng
            .between(-UNIVERSE_EXTENT / 4.0, UNIVERSE_EXTENT / 4.0);
        let planet = self.planet_position(t);
        let pos = planet + Vec3::new(offset, offset, offset);
        self.common.set_position(base, Some(pos.to_array()));
        self.common.set_position(ship, Some(pos.to_array()));
        self.common.set_position(torp, None);
        self.common
            .set(words::USERSIN, 0, self.common.get(words::USERSIN, 0) + 1.0);
        let name = name.chars().take(24).collect::<String>();
        let pseudonym = name.clone();
        let joined = format!("{name} joined the {}", team.plain());
        self.agents[slot] = Some(Agent {
            student,
            name,
            pseudonym,
            station,
        });
        self.events.push(Event {
            tick: self.common.clock(),
            agent: Some(slot),
            target: Some(ship),
            kind: EventKind::SignedOn,
            text: joined,
        });
        Ok(slot)
    }

    /// Park two players' ships `apart` along +x from the first, facing each other, at warp 0.
    /// The `Dogfight` scenario uses this so a fight starts on tick one; the original started
    /// everyone at their own team's planet, hundreds of thousands of units apart.
    pub fn place_dogfight(&mut self, a: AgentId, b: AgentId, apart: f64) {
        let origin = self.planet_position(0) + Vec3::new(0.0, 2.0e5, 0.0);
        let pa = origin;
        let pb = origin + Vec3::new(apart, 0.0, 0.0);
        self.common
            .set_position(EntityRef::ship(a), Some(pa.to_array()));
        self.common.set_position(
            EntityRef::base(a),
            Some((pa + Vec3::new(0.0, 5_000.0, 0.0)).to_array()),
        );
        self.common
            .set_position(EntityRef::ship(b), Some(pb.to_array()));
        self.common.set_position(
            EntityRef::base(b),
            Some((pb + Vec3::new(0.0, 5_000.0, 0.0)).to_array()),
        );
        for (id, ro, thta) in [(a, 90.0, 0.0), (b, 90.0, 180.0)] {
            if let Some(ag) = self.agents[id].as_mut() {
                for k in 0..3 {
                    ag.student.set(words::RO, k, ro);
                    ag.student.set(words::THTA, k, thta);
                    ag.student.set(words::FINRO, k, ro);
                    ag.student.set(words::FTHTA, k, thta);
                }
            }
            publish_orientation(&mut self.common, EntityRef::ship(id), Heading { ro, thta });
        }
    }

    /// A player leaves (`wrapup`, lines 1430–1441): objects vanish and their energy,
    /// shields and material return to the team's planet.
    pub fn wrap_up(&mut self, agent: AgentId) {
        let Some(a) = self.agents[agent].take() else {
            return;
        };
        let t = a.student.team();
        let ship = EntityRef::ship(agent);
        let base = EntityRef::base(agent);
        let torp = EntityRef::torp(agent);
        let mut energy = 0.0;
        let mut material = 0.0;
        for e in [ship, base, torp] {
            if self.common.position(e).is_some() {
                energy += self.common.energy(e).max(0.0);
                if e.kind != Kind::Torp {
                    energy += self.common.get(words::FLD, e.index48()).max(0.0);
                    material += self.common.get(words::MAT, e.index48()).max(0.0);
                }
            }
            self.common.set_position(e, None);
            self.common.set(words::AE, e.index(), -1.0);
        }
        self.common
            .set(words::PAE, t, self.common.get(words::PAE, t) + energy);
        self.common
            .set(words::PMAT, t, self.common.get(words::PMAT, t) + material);
        self.common.set(
            words::USERSIN,
            0,
            (self.common.get(words::USERSIN, 0) - 1.0).max(0.0),
        );
        self.events.push(Event {
            tick: self.common.clock(),
            agent: Some(agent),
            target: None,
            kind: EventKind::WrappedUp,
            text: format!("{} left", a.name),
        });
    }

    /// The controlled object's kind.
    pub fn controlled_kind(&self, agent: AgentId) -> Option<Kind> {
        self.agent(agent).map(|a| a.student.controlled().kind)
    }

    /// Does the agent control an object that exists?
    pub fn controls(&self, agent: AgentId, kind: Kind) -> bool {
        self.agent(agent).is_some_and(|a| {
            a.student.controlled().kind == kind
                && a.student.exists(kind)
                && self.alive(EntityRef::new(kind, agent))
        })
    }

    /// The camera a player sees through (`setup`/`setup1`).
    pub fn camera(&self, agent: AgentId) -> Option<Camera> {
        let a = self.agent(agent)?;
        let obj = a.student.controlled();
        let pos = Vec3::from_array(self.common.position(obj)?);
        let dist = a.student.get(words::DIST, 0);
        let magdir = a.student.get(words::MAGDIR, 0);
        if a.student.get(words::VF, 0) != 0.0 {
            // Absolute view: eye at the origin looking along +x (`abso`/`restore`).
            return Some(Camera::new(
                Vec3::ZERO,
                Heading::default(),
                dist.max(1.0),
                magdir,
            ));
        }
        let heading = self.heading(obj);
        Some(Camera::new(pos, heading, dist.max(1.0), magdir))
    }

    /// Range from an agent's controlled object to a point.
    pub fn range_to(&self, agent: AgentId, point: Vec3) -> Option<f64> {
        let a = self.agent(agent)?;
        let pos = Vec3::from_array(self.common.position(a.student.controlled())?);
        Some((point - pos).norm())
    }

    /// Apply one action for an agent. Errors are refusals, not failures of the
    /// simulation; they are logged as [`EventKind::Refused`].
    pub fn apply(&mut self, agent: AgentId, action: &Action) -> Result<(), CommandError> {
        let err = self.apply_inner(agent, action);
        if let Err(e) = &err {
            let tick = self.common.clock();
            self.events.push(Event {
                tick,
                agent: Some(agent),
                target: None,
                kind: EventKind::Refused,
                text: e.to_string(),
            });
        }
        err
    }

    fn apply_inner(&mut self, agent: AgentId, action: &Action) -> Result<(), CommandError> {
        use crate::commands::Goal;
        if self.agents[agent].is_none() {
            return Err(CommandError::NotSignedOn);
        }
        let Universe {
            common,
            agents,
            rng,
            events,
            destroyed_at,
        } = self;
        let mut leave = false;
        let mut pending_destroy: Vec<EntityRef> = Vec::new();
        let student = agents[agent].as_mut().unwrap().student_mut();
        let common = &mut *common;
        let rng = &mut *rng;
        let events = &mut *events;
        let destroyed_at = &mut *destroyed_at;
        let controlled = student.controlled();
        let kind = controlled.kind;
        let k = kind as usize;
        match action {
            Action::Noop | Action::Help | Action::ToggleData | Action::Range { .. } => {}
            Action::Roll { delta_deg } => {
                let v = student.get(words::FINRO, k) + delta_deg;
                student.set(
                    words::FINRO,
                    k,
                    Heading { ro: v, thta: 0.0 }.normalized().ro,
                );
            }
            Action::Pitch { delta_deg } => {
                let v = student.get(words::FTHTA, k) + delta_deg;
                student.set(
                    words::FTHTA,
                    k,
                    Heading { ro: 0.0, thta: v }.normalized().thta,
                );
            }
            Action::SetHeading { ro, thta } => {
                if let Some(ro) = ro {
                    student.set(
                        words::FINRO,
                        k,
                        Heading { ro: *ro, thta: 0.0 }.normalized().ro,
                    );
                }
                if let Some(thta) = thta {
                    student.set(
                        words::FTHTA,
                        k,
                        Heading {
                            ro: 0.0,
                            thta: *thta,
                        }
                        .normalized()
                        .thta,
                    );
                }
            }
            Action::Unset => {
                // `unset` (lines 900–902): targets snap to the current angles.
                student.set(words::FTHTA, k, student.get(words::THTA, k));
                student.set(words::FINRO, k, student.get(words::RO, k));
            }
            Action::Accelerate {
                kind: target,
                level,
            } => {
                let kk = target.map_or(k, |t| t as usize);
                let v = (*level).clamp(-1, 2) as f64;
                student.set(words::ACCEL, kk, v);
            }
            Action::Jump { to } => {
                // `jump` + `contj` (lines 903–924): take control of an existing object.
                if !student.exists(*to) || !common.is_alive(EntityRef::new(*to, agent)) {
                    return Err(CommandError::NoSuchObject(EntityRef::new(*to, agent)));
                }
                student.set(words::ISAVE, 0, (*to as usize * SLOTS) as f64);
                student.set_bit(flag::CONBASE, *to == Kind::Base);
                student.set_bit(flag::CONTORP, *to == Kind::Torp);
            }
            Action::AimAt { target } => {
                let pos = common
                    .position(*target)
                    .ok_or(CommandError::NoSuchObject(*target))?;
                let me = common.position(controlled).ok_or(CommandError::NoEnergy)?;
                let h = Heading::from_forward(Vec3::from_array(pos) - Vec3::from_array(me))
                    .ok_or(CommandError::NoSuchObject(*target))?;
                student.set(words::FINRO, k, h.ro);
                student.set(words::FTHTA, k, h.thta);
            }
            Action::AimAtPlanet { planet } => {
                if *planet >= PLANETS {
                    return Err(CommandError::BadTarget);
                }
                let me = common.position(controlled).ok_or(CommandError::NoEnergy)?;
                let h = Heading::from_forward(planet_pos(common, *planet) - Vec3::from_array(me))
                    .ok_or(CommandError::BadTarget)?;
                student.set(words::FINRO, k, h.ro);
                student.set(words::FTHTA, k, h.thta);
            }
            Action::SetGoal { goal } => match goal {
                Goal::None => student.set(words::GOAL, 0, 0.0),
                Goal::Planet(p) => student.set(words::GOAL, 0, -(*p as f64 + 1.0)),
                Goal::Object(e) => {
                    common.position(*e).ok_or(CommandError::NoSuchObject(*e))?;
                    student.set(words::GOAL, 0, e.index() as f64 + 1.0);
                }
            },
            Action::Magnify { distance } => {
                if *distance <= 0.0 || !distance.is_finite() {
                    return Err(CommandError::BadAmount(*distance));
                }
                // `mag` (lines 980–993): the sign selects the magnification direction.
                student.set(words::MAGDIR, 0, distance.signum());
                student.set(words::DIST, 0, distance.abs());
                student.set(
                    words::VR,
                    0,
                    distance.abs() / (25.0 + distance * distance).sqrt(),
                );
            }
            Action::ToggleMagWarp => {
                let v = student.bit(flag::MAGWARP);
                student.set_bit(flag::MAGWARP, !v);
            }
            Action::AbsoluteView { on } => student.set(words::VF, 0, if *on { -1.0 } else { 0.0 }),
            Action::SetPhasor { power, diameter } => {
                // `setphas` (lines 1561–1575): power, then diameter in 1..1000.
                if *power < 0.0 || !power.is_finite() {
                    return Err(CommandError::BadAmount(*power));
                }
                if !(1.0..=1000.0).contains(diameter) {
                    return Err(CommandError::BadAmount(*diameter));
                }
                student.set(words::PPOW, 0, *power);
                student.set(words::PD, 0, *diameter);
            }
            Action::Fire { power } => {
                // `shoot` (lines 1546–1552): ship or base only; spends `ppow` once.
                if kind == Kind::Torp {
                    return Err(CommandError::NotControlled(Kind::Ship));
                }
                let want = power.unwrap_or(student.get(words::PPOW, 0)).max(0.0);
                let have = common.energy(controlled);
                if have <= 0.0 {
                    return Err(CommandError::NoEnergy);
                }
                let spend = want.min(have);
                common.set(words::AE, controlled.index(), have - spend);
                student.set(words::PPOW, 0, spend);
                student.set_bit(flag::PHASOR, true);
            }
            Action::SetTorpedo { energy } => {
                // `photset` (lines 1553–1560): only while no torpedo is in flight.
                let torp = EntityRef::torp(agent);
                if common.position(torp).is_some() {
                    return Err(CommandError::ObjectExists(torp));
                }
                if *energy < 0.0 || !energy.is_finite() {
                    return Err(CommandError::BadAmount(*energy));
                }
                common.set(words::AE, torp.index(), *energy);
                common.set_position(torp, None);
            }
            Action::LaunchTorpedo => {
                // `phot` (lines 1467–1485): pay the torpedo's energy, place it where the
                // launcher is, inherit its warp, then ride it.
                if kind == Kind::Torp {
                    return Err(CommandError::NotControlled(Kind::Ship));
                }
                let torp = EntityRef::torp(agent);
                if student.exists(Kind::Torp) {
                    return Err(CommandError::ObjectExists(torp));
                }
                let cost = common.energy(torp);
                let have = common.energy(controlled);
                if have < cost {
                    return Err(CommandError::NoEnergy);
                }
                common.set(words::AE, controlled.index(), have - cost);
                let pos = common.position(controlled).ok_or(CommandError::NoEnergy)?;
                common.set_position(torp, Some(pos));
                student.set(words::WARP, 2, student.get(words::WARP, k));
                student.set(words::ACCEL, 2, 0.0);
                student.set(
                    words::R,
                    2,
                    10f64.powf(student.get(words::WARP, 2) / Kind::Torp.speed_divisor()),
                );
                student.set_exists(Kind::Torp, true);
                student.set(words::ISAVE, 0, 48.0);
                student.set_bit(flag::CONTORP, true);
                student.set_bit(flag::CONBASE, false);
                publish_orientation(
                    common,
                    torp,
                    Heading {
                        ro: student.get(words::RO, 2),
                        thta: student.get(words::THTA, 2),
                    },
                );
                let tick = common.clock();
                events.push(Event {
                    tick,
                    agent: Some(agent),
                    target: Some(torp),
                    kind: EventKind::Launched,
                    text: "torpedo away".into(),
                });
            }
            Action::Detonate => {
                // `deton` (lines 1486–1518): you must control the torpedo. Every ship and
                // base within range — friend or foe, there is no alliance test — is hit.
                if !student.exists(Kind::Torp) || kind != Kind::Torp {
                    return Err(CommandError::NotControlled(Kind::Torp));
                }
                let torp = EntityRef::torp(agent);
                let Some(tp) = common.position(torp) else {
                    return Err(CommandError::NotControlled(Kind::Torp));
                };
                let tp = Vec3::from_array(tp);
                let power = common.energy(torp).max(0.0);
                let mut victims = Vec::new();
                for i in 0..48 {
                    let v = EntityRef::new(Kind::from_index(i / SLOTS), i % SLOTS);
                    let Some(p) = common.position(v) else {
                        continue;
                    };
                    let d2 = (Vec3::from_array(p) - tp).norm2();
                    let hit = power * (-d2 / (power + 1.0)).exp();
                    if hit <= 0.0 {
                        continue;
                    }
                    let shields = common.get(words::FLD, v.index48());
                    common.set(words::FLD, v.index48(), shields - hit);
                    if shields - hit < 0.0 {
                        victims.push(v);
                    }
                }
                common.set_position(torp, None);
                common.set(words::AE, torp.index(), 0.0);
                student.set_exists(Kind::Torp, false);
                student.set_bit(flag::CONTORP, false);
                student.set(words::ISAVE, 0, 0.0);
                let tick = common.clock();
                events.push(Event {
                    tick,
                    agent: Some(agent),
                    target: Some(torp),
                    kind: EventKind::Detonated,
                    text: format!("DETONATE: {} objects destroyed", victims.len()),
                });
                // The rider is in the blast too: friendly fire is faithful to the listing.
                pending_destroy = victims;
            }
            Action::SetShields { strength } => {
                // `setf` (lines 957–966): energy moves between the reservoir and the field.
                if *strength < 0.0 || !strength.is_finite() {
                    return Err(CommandError::BadAmount(*strength));
                }
                let e = controlled;
                let fld = common.get(words::FLD, e.index48());
                let ae = common.energy(e);
                if ae + fld < *strength {
                    return Err(CommandError::NoEnergy);
                }
                common.set(words::AE, e.index(), fld - strength + ae);
                common.set(words::FLD, e.index48(), *strength);
            }
            Action::Repair => {
                // `rep` (lines 841–872): ship or base, never a torpedo; energy buys repair
                // with diminishing random increments. One call = one repair tick; the
                // original looped with `tx←tx/2` until the player pressed STOP.
                if kind == Kind::Torp {
                    return Err(CommandError::NotControlled(Kind::Ship));
                }
                let e = controlled;
                let health = common.get(words::DAM, e.index48());
                let full = kind.full_health();
                let skill = common.get(words::SKIL, e.index48());
                let u = rng.next_f64();
                let gain = (full - health) * skill * u * 0.5;
                let cost = gain * 10_000.0 * (full / 100.0) / full.max(1.0);
                let have = common.energy(e);
                if have < cost {
                    return Err(CommandError::NoEnergy);
                }
                common.set(words::AE, e.index(), have - cost);
                common.set(words::DAM, e.index48(), (health + gain).min(full));
                let tick = common.clock();
                events.push(Event {
                    tick,
                    agent: Some(agent),
                    target: Some(e),
                    kind: EventKind::Repaired,
                    text: format!("repair {:.1}%", 100.0 * (health + gain).min(full) / full),
                });
            }
            Action::Load { what, amount } => {
                // `load` (lines 1172–1248): within `pls/4` of a planet.
                if *amount <= 0.0 || !amount.is_finite() {
                    return Err(CommandError::BadAmount(*amount));
                }
                let e = controlled;
                let me = Vec3::from_array(common.position(e).ok_or(CommandError::NoEnergy)?);
                let mut near: Option<usize> = None;
                for p in 0..PLANETS {
                    if (planet_pos(common, p) - me).norm() <= LOAD_RANGE {
                        near = Some(p);
                    }
                }
                let Some(p) = near else {
                    return Err(CommandError::OutOfRange);
                };
                // `ae←ae-wr/(10×isave+10)`: a ship pays a tenth of what it loads, a base 1/250.
                let overhead = 1.0 / (10.0 * student.get(words::ISAVE, 0) + 10.0);
                match what {
                    Resource::Material => {
                        let cap = common.energy(e) * overhead;
                        let avail = if p == NEUTRAL_PLANET {
                            common.get(words::PMAT, p)
                        } else {
                            common.get(words::PMAT, p).min(cap)
                        };
                        let take = amount.min(avail);
                        if take <= 0.0 {
                            return Err(CommandError::NoMaterial);
                        }
                        common.set(
                            words::MAT,
                            e.index48(),
                            common.get(words::MAT, e.index48()) + take,
                        );
                        common.set(words::AE, e.index(), common.energy(e) - take * overhead);
                        common.set(words::PMAT, p, common.get(words::PMAT, p) - take);
                    }
                    Resource::Energy => {
                        if p == NEUTRAL_PLANET {
                            return Err(CommandError::OutOfRange);
                        }
                        let d2 = (planet_pos(common, p) - me).norm2();
                        let skill = common.get(words::SKIL, e.index48());
                        let avail = common.get(words::PAE, p)
                            * (-(d2 / (common.energy(e) * skill + 1.0)).powi(2)).exp();
                        let take = amount.min(avail);
                        if take <= 0.0 {
                            return Err(CommandError::NoEnergy);
                        }
                        common.set(
                            words::AE,
                            e.index(),
                            common.energy(e) + take - take * overhead,
                        );
                        common.set(words::PAE, p, common.get(words::PAE, p) - take);
                    }
                }
                let tick = common.clock();
                events.push(Event {
                    tick,
                    agent: Some(agent),
                    target: Some(e),
                    kind: EventKind::Loaded,
                    text: format!("loaded {} at planet {p}", what),
                });
            }
            Action::Transport { to, what, amount } => {
                // `trans` (lines 1098–1135): cost grows with squared range.
                if *amount <= 0.0 || !amount.is_finite() {
                    return Err(CommandError::BadAmount(*amount));
                }
                if to.slot == agent {
                    return Err(CommandError::BadTarget);
                }
                let Some(p) = common.position(*to) else {
                    return Err(CommandError::NoSuchObject(*to));
                };
                let e = controlled;
                let me = Vec3::from_array(common.position(e).ok_or(CommandError::NoEnergy)?);
                let d2 = (Vec3::from_array(p) - me).norm2();
                let cost = *amount + (*amount * d2) / 1.0e6;
                match what {
                    Resource::Material => {
                        if common.get(words::MAT, e.index48()) < *amount {
                            return Err(CommandError::NoMaterial);
                        }
                        common.set(
                            words::MAT,
                            e.index48(),
                            common.get(words::MAT, e.index48()) - amount,
                        );
                        common.set(
                            words::MAT,
                            to.index48(),
                            common.get(words::MAT, to.index48()) + amount,
                        );
                    }
                    Resource::Energy => {
                        if common.energy(e) < cost {
                            return Err(CommandError::NoEnergy);
                        }
                        common.set(words::AE, to.index(), common.energy(*to) + amount);
                    }
                }
                if common.energy(e) < cost {
                    return Err(CommandError::NoEnergy);
                }
                common.set(words::AE, e.index(), common.energy(e) - cost);
                let tick = common.clock();
                events.push(Event {
                    tick,
                    agent: Some(agent),
                    target: Some(*to),
                    kind: EventKind::Transported,
                    text: format!("transported {} to {to}", what),
                });
            }
            Action::Message { to, text } => {
                let idx = match to {
                    crate::commands::MessageTo::Team(t) => {
                        t.map(|t| t as usize).unwrap_or(student.team())
                    }
                    crate::commands::MessageTo::All => 4,
                    crate::commands::MessageTo::System => 5,
                };
                let team_letter = Team::from_index(student.team()).map_or('?', Team::letter);
                let body: String =
                    format!("{}{} {}", team_letter, agent % SLOTS_PER_TEAM + 1, text)
                        .chars()
                        .take(60)
                        .collect();
                let body: String = body.chars().take(55).collect();
                for i in 0..55 {
                    let code = body.chars().nth(i).map(|c| c as u32 as f64).unwrap_or(0.0);
                    common.set(words::MESS, idx * 55 + i, code);
                }
                let tick = common.clock();
                events.push(Event {
                    tick,
                    agent: Some(agent),
                    target: None,
                    kind: EventKind::Message,
                    text: body,
                });
            }
            Action::Backout { minutes } => {
                if *minutes == 0 || *minutes > 5 {
                    return Err(CommandError::BadAmount(*minutes as f64));
                }
                let until = common.clock() as f64 + 60.0 * *minutes as f64;
                common.set(words::CONDEN, 0, until);
                common.set(words::BSTAT, 0, 1.0);
                events.push(Event {
                    tick: common.clock(),
                    agent: Some(agent),
                    target: None,
                    kind: EventKind::Backout,
                    text: format!("Backout in progress for {} min", minutes),
                });
            }
            Action::Leave => {
                leave = true;
            }
        }
        for v in pending_destroy {
            destroy(common, agents, events, destroyed_at, v, Some(agent));
        }
        if leave {
            self.wrap_up(agent);
        }
        Ok(())
    }

    /// Advance the universe one tick: the body of `pray` (lines 246–267).
    pub fn tick(&mut self) {
        self.common.tick();
        for agent in 0..SLOTS {
            if self.agents[agent].is_some() {
                self.move_objects(agent);
            }
        }
        for agent in 0..SLOTS {
            if self.agents[agent].is_some() {
                self.phasor_scan(agent);
            }
        }
        self.planets();
        for agent in 0..SLOTS {
            if self.agents[agent].is_some() {
                self.material_flow(agent);
            }
        }
        // Line 260: `phasor←0` — one shot per press.
        for a in self.agents.iter_mut().flatten() {
            a.student.set_bit(flag::PHASOR, false);
        }
    }

    /// `move` + `movmore` (lines 415–471) for one player's three objects.
    fn move_objects(&mut self, agent: AgentId) {
        let Some(a) = self.agents[agent].as_mut() else {
            return;
        };
        let student = &mut a.student;
        let team = student.team();
        let rng = &mut self.rng;
        let common = &mut self.common;
        let events = &mut self.events;
        let destroyed_at = &mut self.destroyed_at;
        for k in 0..3usize {
            let kind = Kind::from_index(k);
            if !student.exists(kind) {
                continue;
            }
            let obj = EntityRef::new(kind, agent);
            let Some(pos) = common.position(obj) else {
                continue;
            };
            // 454–455: warp += accel (never below 0); r = 10^(warp/ty).
            let warp = (student.get(words::WARP, k) + student.get(words::ACCEL, k)).max(0.0);
            student.set(words::WARP, k, warp);
            let r = 10f64.powf(warp / kind.speed_divisor());
            student.set(words::R, k, r);
            // 457: energy cost = tz × 10^4 × |accel|.
            let accel = student.get(words::ACCEL, k).abs();
            let cost = kind.energy_cost() * 10_000.0 * accel;
            let energy = common.energy(obj) - cost;
            common.set(words::AE, obj.index(), energy);
            if energy <= 0.0 {
                // Line 458 `branch ae,x,1mv`: TUTOR conditions are −1 for true, so a negative
                // energy takes the first tag (fall through to destroy); anything else moves.
                if kind == Kind::Torp {
                    student.set_exists(Kind::Torp, false);
                    if student.controlled().kind == Kind::Torp {
                        student.set(words::ISAVE, 0, 0.0);
                    }
                }
                common.set_position(obj, None);
                common.set(words::AE, obj.index(), -1.0);
                destroyed_at[obj.index()] = Some(common.clock());
                events.push(Event {
                    tick: common.clock(),
                    agent: Some(agent),
                    target: Some(obj),
                    kind: EventKind::Destroyed,
                    text: format!("{obj} DESTROYED (out of energy)"),
                });
                continue;
            }
            // 456: in mag-warp mode the view distance follows the square root of speed.
            if student.bit(flag::MAGWARP) && kind == student.controlled().kind {
                let dist = r.sqrt() * student.get(words::MAGDIR, 0);
                student.set(words::DIST, 0, dist.abs().max(1.0));
                student.set(words::VR, 0, dist.abs() / (25.0 + dist * dist).sqrt());
            }
            // 259, 421–424: turn the *controlled* object toward its target by wr per tick.
            // Line 420 `branch ae-1,1nof,x`: energy below 1 takes the skip tag, so only an
            // object with energy turns.
            if kind == student.controlled().kind {
                // wr = (π/2)/(r+1) radians; the listing adds it to angles in degrees, so we
                // use the equivalent 90°/(r+1).
                let wr = 90.0 / (r + 1.0);
                let cur = Heading {
                    ro: student.get(words::RO, k),
                    thta: student.get(words::THTA, k),
                };
                let target = Heading {
                    ro: student.get(words::FINRO, k),
                    thta: student.get(words::FTHTA, k),
                };
                let next = cur.turn_toward(target, wr);
                student.set(words::RO, k, next.ro);
                student.set(words::THTA, k, next.thta);
            }
            // 429–437: publish the orientation, then move along it (462–464).
            let h = Heading {
                ro: student.get(words::RO, k),
                thta: student.get(words::THTA, k),
            };
            let (sr, cr) = h.ro.to_radians().sin_cos();
            let (st, ct) = h.thta.to_radians().sin_cos();
            student.set(words::SROT, k, sr);
            student.set(words::CROT, k, cr);
            student.set(words::STHT, k, st);
            student.set(words::CTHT, k, ct);
            if kind == Kind::Ship {
                publish_orientation(common, obj, h);
            }
            let p = Vec3::from_array(pos) + h.forward() * r;
            common.set_position(obj, Some(p.to_array()));
            let _ = team;
            let _ = rng;
        }
    }

    /// `teams` (lines 510–580): resolve the phasor for one player.
    fn phasor_scan(&mut self, agent: AgentId) {
        let Some(a) = self.agents[agent].as_ref() else {
            return;
        };
        if !a.student.bit(flag::PHASOR) {
            return;
        }
        let Some(cam) = self.camera(agent) else {
            return;
        };
        let viewer_team = a.student.team();
        let power = a.student.get(words::PPOW, 0);
        let diameter = a.student.get(words::PD, 0);
        let shooter = a.student.controlled();
        let mut hits: Vec<(EntityRef, f64)> = Vec::new();
        for i in 0..72 {
            let obj = EntityRef::new(Kind::from_index(i / SLOTS), i % SLOTS);
            let Some(p) = self.common.position(obj) else {
                continue;
            };
            if obj == shooter {
                continue;
            }
            // 512, 528: your own team (and allies) are never hit.
            if self.common.allied(viewer_team, obj.team()) {
                continue;
            }
            let p = Vec3::from_array(p);
            if !cam.in_view(p) {
                continue;
            }
            let rel = p - cam.eye;
            let dist = rel.norm();
            let wr = rel.dot(cam.dir) / dist;
            let lateral = dist * (1.0 - wr * wr).max(0.0).sqrt();
            // 529: ((1-wr×wr)×wx1×wx1) ≤ (pd + size)². **Resolution**: a bigger target is easier to hit.
            let beam = diameter + obj.kind.size();
            if lateral > beam {
                continue;
            }
            // 533: power falls off with range and beam width. (The listing's `'&1.7'!` is a
            // superscript rendered sideways: pd^1.7.)
            let hit = power / ((dist.abs() + 1.0).ln() + diameter.powf(1.7));
            hits.push((obj, hit));
        }
        for (obj, hit) in hits {
            if obj.kind == Kind::Torp {
                // 532: torpedoes take no shield damage in the listing; they are simply not drawn.
                continue;
            }
            let shields = self.common.get(words::FLD, obj.index48());
            if shields >= hit {
                self.common.set(words::FLD, obj.index48(), shields - hit);
                let tick = self.common.clock();
                self.events.push(Event {
                    tick,
                    agent: Some(agent),
                    target: Some(obj),
                    kind: EventKind::ShieldHit,
                    text: format!("power={} unit hit on shields", hit as u64),
                });
            } else {
                let through = (hit - shields) / hit;
                self.common.set(words::FLD, obj.index48(), 0.0);
                let health =
                    self.common.get(words::DAM, obj.index48()) - (100.0 + 100.0 * through) / 10.0;
                self.common.set(words::DAM, obj.index48(), health);
                let tick = self.common.clock();
                self.events.push(Event {
                    tick,
                    agent: Some(agent),
                    target: Some(obj),
                    kind: EventKind::ShieldsDown,
                    text: "Shields Down".into(),
                });
                if health <= 0.0 {
                    destroy(
                        &mut self.common,
                        &mut self.agents,
                        &mut self.events,
                        &mut self.destroyed_at,
                        obj,
                        Some(agent),
                    );
                }
            }
        }
    }

    /// `planets` (lines 1270–1293): the four team economies, every [`PLANET_PERIOD`] ticks.
    fn planets(&mut self) {
        let clock = self.common.clock();
        let skill_team = 0.3;
        let mut famines = Vec::new();
        let mut revolts = Vec::new();
        for p in 0..TEAMS {
            let last = self.common.get(words::PTIME, p) as u64;
            if clock.saturating_sub(last) < PLANET_PERIOD {
                continue;
            }
            let elapsed = (clock - last) as f64;
            self.common.set(words::PTIME, p, clock as f64);
            let in_revolt = self.common.get(words::REVOLT, p) > clock as f64;
            if in_revolt {
                // 1die: population shrinks toward the standard of living.
                let sol = self.common.get(words::PSOL, p);
                let pop = self.common.get(words::PPOP, p);
                let next = pop / (sol + (1.0 - sol) / 1.1);
                self.common.set(words::PPOP, p, next);
                famines.push(p);
            }
            // 1277–1284: material grows, then is converted to energy at the planet's skill.
            let pmat = self.common.get(words::PMAT, p) + 1000.0 / elapsed + 1000.0;
            self.common.set(words::PMAT, p, pmat);
            let pskil = self.common.get(words::PSKIL, p);
            let pae = self.common.get(words::PAE, p) + pmat * pskil / 3.0;
            self.common.set(words::PAE, p, pae);
            self.common.set(words::PMAT, p, 0.0);
            // 1286: pskil ← 1 − exp(−psol·ppop/pae). Guard the division the original left open.
            let psol = self.common.get(words::PSOL, p);
            let ppop = self.common.get(words::PPOP, p);
            let next_skill = 1.0 - (-psol * ppop / pae.max(1.0)).exp();
            self.common.set(words::PSKIL, p, next_skill);
            // 1287: population follows the average of living standard and skill.
            let growth = ((psol + skill_team) / 2.0 - 0.5) * ppop;
            self.common.set(words::PPOP, p, (ppop + growth).max(0.0));
            // 1288: psol ← 1 − exp(−(pae/ppop)²).
            let ppop = self.common.get(words::PPOP, p);
            let next_sol = 1.0 - (-(pae / ppop.max(1.0)).powi(2)).exp();
            self.common.set(words::PSOL, p, next_sol);
            // 1289: revolt when the living standard drops under wr/3.
            let was = self.common.get(words::REVOLT, p) > clock as f64;
            if REVOLT_THRESHOLD > next_sol {
                self.common
                    .set(words::REVOLT, p, clock as f64 + REVOLT_TICKS);
                if !was {
                    revolts.push(p);
                }
            }
        }
        // 1293: the neutral planet regenerates.
        let n = self.common.get(words::PMAT, NEUTRAL_PLANET) + NEUTRAL_GROWTH;
        self.common.set(words::PMAT, NEUTRAL_PLANET, n);
        for p in revolts {
            self.events.push(Event {
                tick: clock,
                agent: None,
                target: None,
                kind: EventKind::Revolt,
                text: format!(
                    "{}: PLANETARY PROLETARIAT REVOLT",
                    Team::from_index(p).map(|t| t.plain()).unwrap_or("?")
                ),
            });
        }
        for p in famines {
            self.events.push(Event {
                tick: clock,
                agent: None,
                target: None,
                kind: EventKind::Famine,
                text: format!(
                    "{}: population falling in revolt",
                    Team::from_index(p).map(|t| t.plain()).unwrap_or("?")
                ),
            });
        }
    }

    /// `matt` (lines 1294–1299): a base near its planet beams its material down.
    fn material_flow(&mut self, agent: AgentId) {
        let Some(a) = self.agents[agent].as_ref() else {
            return;
        };
        let base = EntityRef::base(agent);
        let Some(p) = self.common.position(base) else {
            return;
        };
        let planet = self.planet_position(a.student.team());
        let d2 = (Vec3::from_array(p) - planet).norm2();
        let ae = self.common.energy(base).max(0.0);
        let skill = self.common.get(words::SKIL, base.index48());
        let mat = self.common.get(words::MAT, base.index48());
        let transferred = mat * (-(d2 / (ae * skill + 1.0)).powi(2)).exp();
        self.common
            .set(words::MAT, base.index48(), mat - transferred);
        self.common.set(
            words::PMAT,
            a.student.team(),
            self.common.get(words::PMAT, a.student.team()) + transferred,
        );
        self.common.set(words::AE, base.index(), ae * skill);
    }
}

impl Agent {
    /// Mutable access to the private block.
    pub fn student_mut(&mut self) -> &mut Student {
        &mut self.student
    }
}

impl Student {
    /// Heading of the given kind's target.
    pub fn target(&self, kind: Kind) -> Heading {
        Heading {
            ro: self.get(words::FINRO, kind as usize),
            thta: self.get(words::FTHTA, kind as usize),
        }
    }
    /// Heading of the given kind.
    pub fn heading(&self, kind: Kind) -> Heading {
        Heading {
            ro: self.get(words::RO, kind as usize),
            thta: self.get(words::THTA, kind as usize),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one() -> Universe {
        let mut u = Universe::new(1);
        u.sign_on(Team::Fouriers, "ada", 1).unwrap();
        u
    }

    #[test]
    fn sign_on_places_ship_and_base_near_planet() {
        let u = one();
        let planet = u.planet_position(1);
        for e in [EntityRef::ship(6), EntityRef::base(6)] {
            let p = Vec3::from_array(u.common.position(e).unwrap());
            let d = (p - planet).norm();
            assert!(
                d <= UNIVERSE_EXTENT / 4.0 * 3f64.sqrt() + 1e-6,
                "distance {d}"
            );
            assert_eq!(u.common.energy(e), ENERGY_INIT);
        }
        assert_eq!(
            u.common.get(words::DAM, EntityRef::ship(6).index48()),
            100.0
        );
        assert_eq!(
            u.common.get(words::DAM, EntityRef::base(6).index48()),
            10000.0
        );
        assert_eq!(
            u.common.get(words::FLD, EntityRef::ship(6).index48()),
            SHIELD_INIT
        );
        assert!(u.alive(EntityRef::ship(6)));
        assert!(!u.alive(EntityRef::torp(6)));
    }

    #[test]
    fn team_fills_up() {
        let mut u = Universe::new(1);
        for i in 0..6 {
            assert_eq!(u.sign_on(Team::Lasers, "x", i as u64), Ok(18 + i));
        }
        assert_eq!(u.sign_on(Team::Lasers, "y", 9), Err(SignOnError::NoRoom));
        assert!(u.sign_on(Team::Aggstroms, "y", 9).is_ok());
    }

    #[test]
    fn motion_follows_heading_and_costs_energy() {
        let mut u = one();
        let start = Vec3::from_array(u.common.position(EntityRef::ship(6)).unwrap());
        u.tick();
        let moved = Vec3::from_array(u.common.position(EntityRef::ship(6)).unwrap());
        // warp 0 → r = 1 → one unit per tick along +x.
        assert!(
            (moved - start - Vec3::new(1.0, 0.0, 0.0)).norm() < 1e-9,
            "{moved:?}"
        );
        u.apply(6, &Action::Pitch { delta_deg: 45.0 }).unwrap();
        u.tick();
        let h = u.heading(EntityRef::ship(6));
        assert!(
            (h.thta - 45.0).abs() < 1e-9,
            "at warp 0 the turn rate is 45°/tick: {h:?}"
        );
        assert!(
            u.heading(EntityRef::base(6)).thta.abs() < 1e-9,
            "only the controlled object turns"
        );
        u.apply(
            6,
            &Action::Accelerate {
                kind: None,
                level: 1,
            },
        )
        .unwrap();
        u.tick();
        assert!(u.common.energy(EntityRef::ship(6)) < ENERGY_INIT);
        // wr = (π/2)/(r+1): a ship at high warp cannot turn. Faithful to the listing.
        u.apply(6, &Action::Pitch { delta_deg: 90.0 }).unwrap();
        for _ in 0..12 {
            u.tick();
        }
        let h = u.heading(EntityRef::ship(6));
        assert!(h.thta < 60.0, "turning must stall at high warp: {h:?}");
    }

    #[test]
    fn turning_takes_the_short_way() {
        let mut u = one();
        u.apply(
            6,
            &Action::SetHeading {
                ro: None,
                thta: Some(350.0),
            },
        )
        .unwrap();
        u.tick();
        let h = u.heading(EntityRef::ship(6));
        assert!(h.thta > 340.0, "{h:?}");
    }

    #[test]
    fn torpedo_devastates_everything_in_range() {
        let mut u = Universe::new(2);
        u.sign_on(Team::Fouriers, "ada", 1).unwrap();
        u.sign_on(Team::Lasers, "bob", 2).unwrap();
        // Park bob's ship next to ada's.
        let p = u.common.position(EntityRef::ship(6)).unwrap();
        u.common
            .set_position(EntityRef::ship(18), Some([p[0] + 100.0, p[1], p[2]]));
        u.apply(6, &Action::SetTorpedo { energy: 1e8 }).unwrap();
        u.apply(6, &Action::LaunchTorpedo).unwrap();
        assert_eq!(u.controlled_kind(6), Some(Kind::Torp));
        assert!(u.alive(EntityRef::torp(6)));
        u.apply(6, &Action::Detonate).unwrap();
        assert!(!u.alive(EntityRef::ship(18)));
        assert!(
            u.alive(EntityRef::base(18)),
            "bob's base is a planet away: out of the blast"
        );
        assert!(
            !u.alive(EntityRef::base(6)),
            "ada's own base is in the blast: no alliance test in `deton`"
        );
        assert!(
            !u.alive(EntityRef::ship(6)),
            "friendly fire is faithful to the listing"
        );
        assert!(!u.alive(EntityRef::torp(6)));
    }

    #[test]
    fn phasor_hits_only_enemies_in_the_beam() {
        let mut u = Universe::new(3);
        u.sign_on(Team::Fouriers, "ada", 1).unwrap();
        u.sign_on(Team::Aggstroms, "sam", 2).unwrap(); // slot 0
        let p = u.common.position(EntityRef::ship(6)).unwrap();
        // sam's ship sits 1000 units in front of ada, on axis.
        u.common
            .set_position(EntityRef::ship(0), Some([p[0] + 1000.0, p[1], p[2]]));
        // sam's base sits 1000 units in front but 500 off axis.
        u.common.set_position(
            EntityRef::base(0),
            Some([p[0] + 1000.0, p[1] + 500.0, p[2]]),
        );
        u.apply(
            6,
            &Action::SetPhasor {
                power: 1e6,
                diameter: 10.0,
            },
        )
        .unwrap();
        u.apply(6, &Action::Fire { power: None }).unwrap();
        assert!(u.agents[6].as_ref().unwrap().student.bit(flag::PHASOR));
        u.tick();
        assert!(
            !u.agents[6].as_ref().unwrap().student.bit(flag::PHASOR),
            "one shot per press"
        );
        let hits: Vec<_> = u
            .events
            .iter()
            .filter(|e| e.kind == EventKind::ShieldHit)
            .collect();
        assert_eq!(
            hits.len(),
            1,
            "only the on-axis ship is hit: {:?}",
            u.events
        );
        assert_eq!(hits[0].target, Some(EntityRef::ship(0)));
        assert!(u.common.get(words::FLD, EntityRef::ship(0).index48()) < SHIELD_INIT);
        assert_eq!(
            u.common.get(words::FLD, EntityRef::base(0).index48()),
            SHIELD_INIT
        );
    }

    #[test]
    fn shields_down_then_destroyed() {
        let mut u = Universe::new(3);
        u.sign_on(Team::Fouriers, "ada", 1).unwrap();
        u.sign_on(Team::Aggstroms, "sam", 2).unwrap();
        let p = u.common.position(EntityRef::ship(6)).unwrap();
        u.common
            .set_position(EntityRef::ship(0), Some([p[0] + 1000.0, p[1], p[2]]));
        u.apply(
            6,
            &Action::SetPhasor {
                power: 1e7,
                diameter: 1.0,
            },
        )
        .unwrap();
        u.common.set(words::FLD, EntityRef::ship(0).index48(), 1e6);
        let mut destroyed = false;
        for _ in 0..20 {
            u.apply(6, &Action::Fire { power: None }).unwrap();
            u.tick();
            if !u.alive(EntityRef::ship(0)) {
                destroyed = true;
                break;
            }
        }
        assert!(destroyed);
        assert!(u.events.iter().any(|e| e.kind == EventKind::ShieldsDown));
        assert!(u
            .events
            .iter()
            .any(|e| e.kind == EventKind::Destroyed && e.target == Some(EntityRef::ship(0))));
    }

    #[test]
    fn load_requires_a_planet() {
        let mut u = one();
        let a = 6;
        // Far from any planet: refused.
        u.common
            .set_position(EntityRef::ship(a), Some([9e4, 9e4, 9e4]));
        assert!(matches!(
            u.apply(
                a,
                &Action::Load {
                    what: Resource::Energy,
                    amount: 10.0
                }
            ),
            Err(CommandError::OutOfRange)
        ));
        // On the team planet: material is there after an economy tick.
        u.common
            .set_position(EntityRef::ship(a), Some(u.planet_position(1).to_array()));
        u.common.set(words::PAE, 1, 1e6);
        let before = u.common.energy(EntityRef::ship(a));
        u.apply(
            a,
            &Action::Load {
                what: Resource::Energy,
                amount: 1000.0,
            },
        )
        .unwrap();
        assert!(u.common.energy(EntityRef::ship(a)) > before);
    }

    #[test]
    fn wrapup_returns_resources() {
        let mut u = one();
        u.common.set(words::PAE, 1, 0.0);
        u.wrap_up(6);
        assert!(u.agents[6].is_none());
        assert!(!u.alive(EntityRef::ship(6)));
        assert!(u.common.get(words::PAE, 1) >= 2.0 * ENERGY_INIT);
        assert_eq!(u.common.get(words::USERSIN, 0), 0.0);
    }

    #[test]
    fn backout_blocks_signon() {
        let mut u = Universe::new(5);
        u.backout(1);
        assert!(u.condensing());
        assert_eq!(
            u.sign_on(Team::Fouriers, "x", 1),
            Err(SignOnError::Condensing)
        );
        for _ in 0..61 {
            u.tick();
        }
        assert!(!u.condensing());
        assert!(u.sign_on(Team::Fouriers, "x", 1).is_ok());
    }

    #[test]
    fn economy_ticks_and_neutral_grows() {
        let mut u = one();
        for _ in 0..25 {
            u.tick();
        }
        assert!(u.common.get(words::PMAT, NEUTRAL_PLANET) > 0.0);
        assert!(
            u.common.get(words::PAE, 1) > 0.0,
            "planet energy must grow: {}",
            u.common.get(words::PAE, 1)
        );
    }

    #[test]
    fn no_nan_after_long_run() {
        let mut u = Universe::new(9);
        for t in Team::ALL {
            u.sign_on(t, "p", 1).unwrap();
        }
        for i in 0..200 {
            for s in 0..4usize {
                u.apply(
                    s * 6,
                    &Action::Accelerate {
                        kind: None,
                        level: 1,
                    },
                )
                .unwrap();
                u.apply(
                    s * 6,
                    &Action::Pitch {
                        delta_deg: (i % 7) as f64,
                    },
                )
                .unwrap();
            }
            u.tick();
        }
        // π sentinels and real numbers only: nothing in the block may ever be NaN or infinite.
        assert!(u.common.as_slice().iter().all(|w| w.is_finite()));
        assert!(u.agents.iter().flatten().all(|a| a
            .student
            .as_slice()
            .iter()
            .all(|w| w.is_finite())));
    }
}
