//! What an agent can see.
//!
//! The original showed each player one plasma screen: a wireframe of whatever lay in the
//! view cone, a console of numbers for their own objects, and — only if they pressed `D`
//! (`shodata`) — numbers for the things they were looking at. Everything else about the
//! universe was invisible to them even though it sat in the shared block. That is partial
//! observability, arrived at by accident of screen real estate.
//!
//! An [`Observation`] makes that explicit. It is produced per agent, per tick, and comes
//! in two forms:
//!
//! * **JSON** — for a language model or a human, hand-serialised (no dependency);
//! * **a feature vector** — [`Observation::features`], a fixed-width `f32` array that is
//!   the modern, documented version of what TUTOR's authors did when they read
//!   `vc(i+62+48)`: a dense vector with meaning by position.

use crate::math3::Vec3;
use crate::model::{EntityRef, Kind, Team, PLANETS, SLOTS};
use crate::sim::{Event, Universe};
use crate::words;

/// Width of the feature vector: 24 (self) + 8 × 12 (objects) + 5 × 6 (planets) + 4 (flags) + 2 (time).
pub const OBS_DIM: usize = 24 + 8 * 12 + PLANETS * 6 + 4 + 2;
/// How many nearby objects are encoded.
pub const OBS_OBJECTS: usize = 8;

/// Something seen in the view.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// The object.
    pub object: EntityRef,
    /// Distance from the viewer.
    pub range: f64,
    /// Unit vector from viewer to object, in world axes.
    pub bearing: Vec3,
    /// Inside the 136° view cone — at *any* range (play-test F3: this alone is not "visible").
    pub in_view: bool,
    /// A phasor of the default beam fired now would strike it: in the cone and within
    /// the default beam width of the view axis.
    pub in_beam: bool,
    /// Same team or allied.
    pub allied: bool,
    /// Numeric status, present only with `shodata` on (the `D` key).
    pub data: Option<ObjectData>,
}

/// Numeric status of a seen object (`shodata`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectData {
    /// Energy.
    pub energy: f64,
    /// Shields.
    pub shields: Option<f64>,
    /// Health as a fraction of full.
    pub health: Option<f64>,
    /// Material.
    pub material: Option<f64>,
    /// Speed factor.
    pub speed: f64,
}

/// A planet as seen.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenPlanet {
    /// Index.
    pub planet: usize,
    /// Owning team, if any.
    pub team: Option<Team>,
    /// Distance from the viewer.
    pub range: f64,
    /// Unit vector from viewer to planet, in world axes.
    pub bearing: Vec3,
    /// Inside the view cone.
    pub in_view: bool,
    /// Economy, shown in full only for the viewer's own team (`pinfo`).
    pub economy: Option<PlanetData>,
}

/// Planetary economy (`PLANETARY STATUS`, lines 1393–1427).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanetData {
    /// Population.
    pub population: f64,
    /// Anti-entropy reserve.
    pub energy: f64,
    /// Raw material.
    pub material: f64,
    /// Standard of living, 0..1.
    pub standard_of_living: f64,
    /// Man-skill, 0..1.
    pub skill: f64,
    /// In revolt.
    pub revolt: bool,
}

/// One agent's view of the universe.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    /// Tick.
    pub tick: u64,
    /// The agent's slot.
    pub agent: usize,
    /// Team name.
    pub team: Team,
    /// The controlled object.
    pub controlled: EntityRef,
    /// Its position.
    pub position: Option<Vec3>,
    /// Its heading (degrees).
    pub heading: (f64, f64),
    /// Its target heading (degrees).
    pub target: (f64, f64),
    /// Warp level, speed factor and acceleration.
    pub motion: (f64, f64, f64),
    /// Energy, material, shields, health-as-fraction, skill.
    pub status: (f64, f64, f64, f64, f64),
    /// Same numbers for the ship and base when they exist.
    pub roster: Vec<(EntityRef, ObjectData)>,
    /// Objects nearby, nearest first, at most [`OBS_OBJECTS`].
    pub seen: Vec<Seen>,
    /// Planets.
    pub planets: Vec<SeenPlanet>,
    /// Flag state.
    pub flags: Flags,
    /// View distance.
    pub view_distance: f64,
    /// Distance still travelled if you decelerate from the current warp: Σ 10^k, k < warp.
    pub stopping_distance: f64,
    /// Phasor power per shot and beam diameter (`ppow`, `pd`), the `setphas` settings.
    pub phasor: (f64, f64),
    /// The torpedo's energy (`ae(sno+48)`) and whether it is in flight.
    pub torpedo: (f64, bool),
    /// Pending messages addressed to this player.
    pub messages: Vec<String>,
    /// Events since the last observation that involve this agent.
    pub events: Vec<Event>,
    /// Tick at which the universe condenses, if an operator started a backout.
    pub condensing_at: Option<u64>,
    /// Number of live teams.
    pub live_teams: usize,
}

/// Player flag state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flags {
    /// Numeric data shown (`shodata`).
    pub data: bool,
    /// Phasor armed for this tick.
    pub phasor: bool,
    /// Magnify-with-warp.
    pub mag_warp: bool,
    /// Absolute (origin) view.
    pub absolute_view: bool,
}

fn log10_scale(v: f64) -> f64 {
    if v <= 0.0 {
        0.0
    } else {
        v.max(1.0).log10()
    }
}

impl Universe {
    /// Build the observation for `agent`. `data` forces numeric data for every seen
    /// object regardless of the player's `shodata` flag (useful for training).
    pub fn observe(&self, agent: usize, data: bool) -> Observation {
        let Some(a) = self.agent(agent) else {
            return Observation::empty(agent, self.common.clock(), self.living_teams().len());
        };
        let st = &a.student;
        let controlled = st.controlled();
        let team = Team::from_index(st.team()).unwrap_or(Team::Aggstroms);
        let cam = self.camera(agent);
        let position = self.common.position(controlled).map(Vec3::from_array);
        let heading = self.heading(controlled);
        let target = st.target(controlled.kind);
        let k = controlled.kind as usize;
        let flags = Flags {
            data: data || st.bit(words::flag::SHODATA),
            phasor: st.bit(words::flag::PHASOR),
            mag_warp: st.bit(words::flag::MAGWARP),
            absolute_view: st.get(words::VF, 0) != 0.0,
        };
        let status = |e: EntityRef| -> ObjectData {
            ObjectData {
                energy: self.common.energy(e),
                shields: (e.kind != Kind::Torp).then(|| self.common.get(words::FLD, e.index48())),
                health: (e.kind != Kind::Torp)
                    .then(|| self.common.get(words::DAM, e.index48()) / e.kind.full_health()),
                material: (e.kind != Kind::Torp).then(|| self.common.get(words::MAT, e.index48())),
                speed: st.get(words::R, e.kind as usize),
            }
        };
        let mut roster = Vec::new();
        for kind in Kind::ALL {
            let e = EntityRef::new(kind, agent);
            if self.alive(e) {
                roster.push((e, status(e)));
            }
        }
        let self_status = status(controlled);
        let mut seen: Vec<Seen> = Vec::new();
        for i in 0..72 {
            let e = EntityRef::new(Kind::from_index(i / SLOTS), i % SLOTS);
            if e.slot == agent {
                continue;
            }
            let Some(p) = self.common.position(e) else {
                continue;
            };
            let p = Vec3::from_array(p);
            let origin = position.unwrap_or(Vec3::ZERO);
            let rel = p - origin;
            let range = rel.norm();
            let bearing = rel.normalized().unwrap_or(Vec3::ZERO);
            let in_view = cam.is_some_and(|c| c.in_view(p));
            let in_beam = in_view
                && cam.is_some_and(|c| {
                    let rel = p - c.eye;
                    let wr = rel.dot(c.dir) / range;
                    range * (1.0 - wr * wr).max(0.0).sqrt() <= st.get(words::PD, 0) + e.kind.size()
                });
            seen.push(Seen {
                object: e,
                range,
                bearing,
                in_view,
                in_beam,
                allied: self.common.allied(st.team(), e.team()),
                data: flags.data.then(|| status(e)),
            });
        }
        seen.sort_by(|a, b| a.range.total_cmp(&b.range));
        seen.truncate(OBS_OBJECTS);
        let mut planets = Vec::new();
        for p in 0..PLANETS {
            let pos = self.planet_position(p);
            let rel = pos - position.unwrap_or(Vec3::ZERO);
            let own = p < 4 && p == st.team();
            planets.push(SeenPlanet {
                planet: p,
                team: (p < 4).then(|| Team::from_index(p)).flatten(),
                range: rel.norm(),
                bearing: rel.normalized().unwrap_or(Vec3::ZERO),
                in_view: cam.is_some_and(|c| c.in_view(pos)),
                economy: (own || flags.data).then_some(PlanetData {
                    population: self.common.get(words::PPOP, p.min(3)),
                    energy: self.common.get(words::PAE, p.min(3)),
                    material: self.common.get(words::PMAT, p),
                    standard_of_living: self.common.get(words::PSOL, p.min(3)),
                    skill: self.common.get(words::PSKIL, p.min(3)),
                    revolt: p < 4 && self.common.get(words::REVOLT, p) > self.common.clock() as f64,
                }),
            });
        }
        let conden = self.common.get(words::CONDEN, 0);
        let messages = self.messages_for(agent);
        let events = self
            .events
            .iter()
            .filter(|e| e.agent == Some(agent) || e.target.is_some_and(|t| t.slot == agent))
            .cloned()
            .collect();
        Observation {
            tick: self.common.clock(),
            agent,
            team,
            controlled,
            position,
            heading: (heading.ro, heading.thta),
            target: (target.ro, target.thta),
            motion: (
                st.get(words::WARP, k),
                st.get(words::R, k),
                st.get(words::ACCEL, k),
            ),
            status: (
                self_status.energy,
                self_status.material.unwrap_or(0.0),
                self_status.shields.unwrap_or(0.0),
                self_status.health.unwrap_or(0.0),
                self.common.get(words::SKIL, controlled.index48().min(47)),
            ),
            roster,
            seen,
            planets,
            flags,
            view_distance: st.get(words::DIST, 0),
            stopping_distance: (0..st.get(words::WARP, k) as u64)
                .map(|j| 10f64.powi(j as i32))
                .sum(),
            phasor: (st.get(words::PPOW, 0), st.get(words::PD, 0)),
            torpedo: (
                self.common.energy(EntityRef::torp(agent)),
                self.alive(EntityRef::torp(agent)),
            ),
            messages,
            events,
            condensing_at: (conden > self.common.clock() as f64).then_some(conden as u64),
            live_teams: self.living_teams().len(),
        }
    }

    /// Decode the message buffers addressed to `agent` (own team, all-players, system).
    pub fn messages_for(&self, agent: usize) -> Vec<String> {
        let Some(a) = self.agent(agent) else {
            return Vec::new();
        };
        let team = a.student.team();
        let mut out = Vec::new();
        for idx in [team, 4, 5] {
            let mut s = String::new();
            for i in 0..55 {
                let c = self.common.get(words::MESS, idx * 55 + i);
                if c <= 0.0 {
                    break;
                }
                s.push(char::from_u32(c as u32).unwrap_or('?'));
            }
            if !s.is_empty() {
                out.push(s);
            }
        }
        out
    }
}

impl Observation {
    /// An observation for an absent agent.
    pub fn empty(agent: usize, tick: u64, live_teams: usize) -> Self {
        Self {
            tick,
            agent,
            team: Team::Aggstroms,
            controlled: EntityRef::ship(agent),
            position: None,
            heading: (0.0, 0.0),
            target: (0.0, 0.0),
            motion: (0.0, 0.0, 0.0),
            status: (0.0, 0.0, 0.0, 0.0, 0.0),
            roster: Vec::new(),
            seen: Vec::new(),
            planets: Vec::new(),
            flags: Flags {
                data: false,
                phasor: false,
                mag_warp: false,
                absolute_view: false,
            },
            view_distance: 0.0,
            stopping_distance: 0.0,
            phasor: (0.0, 0.0),
            torpedo: (0.0, false),
            messages: Vec::new(),
            events: Vec::new(),
            condensing_at: None,
            live_teams,
        }
    }

    /// Attach the tick's events (the environment drains them for rewards first).
    pub fn with_events(mut self, events: &[Event]) -> Self {
        self.events = events
            .iter()
            .filter(|e| {
                e.agent == Some(self.agent) || e.target.is_some_and(|t| t.slot == self.agent)
            })
            .cloned()
            .collect();
        self
    }

    /// The feature vector. Every entry is in a known range; energies are log-scaled
    /// because the original's magnitudes span 10^0..10^8.
    pub fn features(&self) -> Vec<f32> {
        let mut f = vec![0.0f32; OBS_DIM];
        let mut put = |i: usize, v: f32| f[i] = v;
        // --- self (24) ---
        let k = self.controlled.kind as usize;
        put(k, 1.0);
        let (sr, cr) = self.heading.0.to_radians().sin_cos();
        let (st, ct) = self.heading.1.to_radians().sin_cos();
        put(3, sr as f32);
        put(4, cr as f32);
        put(5, st as f32);
        put(6, ct as f32);
        put(7, (self.target.0 - self.heading.0) as f32 / 180.0);
        put(8, (self.target.1 - self.heading.1) as f32 / 180.0);
        put(9, self.motion.0 as f32 / 10.0);
        put(10, log10_scale(self.motion.1) as f32 / 5.0);
        put(11, self.motion.2 as f32 / 2.0);
        put(12, log10_scale(self.status.0) as f32 / 8.0);
        put(13, log10_scale(self.status.1) as f32 / 8.0);
        put(14, log10_scale(self.status.2) as f32 / 8.0);
        put(15, self.status.3 as f32);
        put(16, log10_scale(self.status.4) as f32);
        let ext = crate::sim::PLANET_EXTENT / 2.0;
        put(
            17,
            self.position
                .map(|p| p.x as f32 / ext as f32)
                .unwrap_or(0.0),
        );
        put(
            18,
            self.position
                .map(|p| p.y as f32 / ext as f32)
                .unwrap_or(0.0),
        );
        put(
            19,
            self.position
                .map(|p| p.z as f32 / ext as f32)
                .unwrap_or(0.0),
        );
        put(20, self.view_distance.log10() as f32 / 6.0);
        put(21, self.flags.data as u8 as f32);
        put(22, self.flags.mag_warp as u8 as f32);
        put(23, (self.stopping_distance.log10() / 12.0) as f32);
        // --- objects (8 × 12) ---
        for (n, s) in self.seen.iter().enumerate() {
            let b = 24 + n * 12;
            put(b + s.object.kind as usize, 1.0);
            put(b + 3, s.allied as u8 as f32);
            put(b + 4, log10_scale(s.range) as f32 / 6.0);
            put(b + 5, s.bearing.x as f32);
            put(b + 6, s.bearing.y as f32);
            put(b + 7, s.bearing.z as f32);
            put(b + 8, s.in_beam as u8 as f32);
            if let Some(d) = s.data {
                put(b + 9, log10_scale(d.energy) as f32 / 8.0);
                put(b + 10, log10_scale(d.shields.unwrap_or(0.0)) as f32 / 8.0);
                put(b + 11, d.health.unwrap_or(0.0) as f32);
            }
        }
        // --- planets (5 × 6) ---
        for (n, p) in self.planets.iter().enumerate() {
            let b = 24 + OBS_OBJECTS * 12 + n * 6;
            put(b, log10_scale(p.range) as f32 / 7.0);
            put(b + 1, p.in_view as u8 as f32);
            if let Some(e) = p.economy {
                put(b + 2, e.standard_of_living as f32);
                put(b + 3, log10_scale(e.population) as f32 / 8.0);
                put(b + 4, log10_scale(e.energy) as f32 / 9.0);
                put(b + 5, e.revolt as u8 as f32);
            }
        }
        // --- flags and time ---
        let b = 24 + OBS_OBJECTS * 12 + PLANETS * 6;
        put(b, self.flags.phasor as u8 as f32);
        put(b + 1, self.flags.mag_warp as u8 as f32);
        put(b + 2, self.condensing_at.is_some() as u8 as f32);
        put(b + 3, self.live_teams as f32 / 4.0);
        put(b + 4, (self.tick % 1000) as f32 / 1000.0);
        put(
            b + 5,
            self.events
                .iter()
                .filter(|e| e.kind == crate::sim::EventKind::Destroyed)
                .count() as f32,
        );
        // Every entry is bounded: the neutral planet sits 1000× further out than anything else.
        for v in &mut f {
            *v = v.clamp(-1.0, 1.0);
        }
        f
    }

    /// Serialise to JSON. Hand-written: the crate has no dependencies.
    pub fn to_json(&self) -> String {
        let mut s = String::with_capacity(2048);
        let f = |s: &mut String, v: f64| {
            if v.is_finite() {
                s.push_str(&format!("{v:.4}"));
            } else {
                s.push_str("null");
            }
        };
        s.push_str("{\"tick\":");
        s.push_str(&self.tick.to_string());
        s.push_str(",\"agent\":");
        s.push_str(&self.agent.to_string());
        s.push_str(",\"team\":\"");
        s.push_str(self.team.plain());
        s.push_str("\",\"controlled\":\"");
        s.push_str(&self.controlled.to_string());
        s.push_str("\",\"position\":");
        match self.position {
            Some(p) => {
                s.push('[');
                f(&mut s, p.x);
                s.push(',');
                f(&mut s, p.y);
                s.push(',');
                f(&mut s, p.z);
                s.push(']');
            }
            None => s.push_str("null"),
        }
        s.push_str(",\"heading\":{\"ro\":");
        f(&mut s, self.heading.0);
        s.push_str(",\"thta\":");
        f(&mut s, self.heading.1);
        s.push_str("},\"target\":{\"ro\":");
        f(&mut s, self.target.0);
        s.push_str(",\"thta\":");
        f(&mut s, self.target.1);
        s.push_str("},\"warp\":");
        f(&mut s, self.motion.0);
        s.push_str(",\"speed\":");
        f(&mut s, self.motion.1);
        s.push_str(",\"accel\":");
        f(&mut s, self.motion.2);
        s.push_str(",\"energy\":");
        f(&mut s, self.status.0);
        s.push_str(",\"material\":");
        f(&mut s, self.status.1);
        s.push_str(",\"shields\":");
        f(&mut s, self.status.2);
        s.push_str(",\"health\":");
        f(&mut s, self.status.3);
        s.push_str(",\"skill\":");
        f(&mut s, self.status.4);
        s.push_str(",\"flags\":{\"data\":");
        s.push_str(if self.flags.data { "true" } else { "false" });
        s.push_str(",\"mag_warp\":");
        s.push_str(if self.flags.mag_warp { "true" } else { "false" });
        s.push_str(",\"absolute_view\":");
        s.push_str(if self.flags.absolute_view {
            "true"
        } else {
            "false"
        });
        s.push_str("},\"view_distance\":");
        f(&mut s, self.view_distance);
        s.push_str(",\"stopping_distance\":");
        f(&mut s, self.stopping_distance);
        s.push_str(",\"torpedo\":[");
        f(&mut s, self.torpedo.0);
        s.push(',');
        s.push_str(if self.torpedo.1 { "true" } else { "false" });
        s.push_str("],\"phasor\":[");
        f(&mut s, self.phasor.0);
        s.push(',');
        f(&mut s, self.phasor.1);
        s.push(']');
        s.push_str(",\"roster\":[");
        for (n, (e, d)) in self.roster.iter().enumerate() {
            if n > 0 {
                s.push(',');
            }
            s.push_str("{\"id\":\"");
            s.push_str(&e.to_string());
            s.push_str("\",\"energy\":");
            f(&mut s, d.energy);
            s.push_str(",\"shields\":");
            f(&mut s, d.shields.unwrap_or(f64::NAN));
            s.push_str(",\"health\":");
            f(&mut s, d.health.unwrap_or(f64::NAN));
            s.push_str(",\"material\":");
            f(&mut s, d.material.unwrap_or(f64::NAN));
            s.push_str(",\"speed\":");
            f(&mut s, d.speed);
            s.push('}');
        }
        s.push_str("],\"objects\":[");
        for (n, o) in self.seen.iter().enumerate() {
            if n > 0 {
                s.push(',');
            }
            s.push_str("{\"id\":\"");
            s.push_str(&o.object.to_string());
            s.push_str("\",\"kind\":\"");
            s.push_str(&o.object.kind.to_string());
            s.push_str("\",\"team\":\"");
            s.push_str(Team::from_index(o.object.team()).map_or("?", Team::plain));
            s.push_str("\",\"allied\":");
            s.push_str(if o.allied { "true" } else { "false" });
            s.push_str(",\"range\":");
            f(&mut s, o.range);
            s.push_str(",\"bearing\":[");
            f(&mut s, o.bearing.x);
            s.push(',');
            f(&mut s, o.bearing.y);
            s.push(',');
            f(&mut s, o.bearing.z);
            s.push_str("],\"in_view\":");
            s.push_str(if o.in_view { "true" } else { "false" });
            s.push_str(",\"in_beam\":");
            s.push_str(if o.in_beam { "true" } else { "false" });
            if let Some(d) = o.data {
                s.push_str(",\"energy\":");
                f(&mut s, d.energy);
                s.push_str(",\"shields\":");
                f(&mut s, d.shields.unwrap_or(f64::NAN));
                s.push_str(",\"health\":");
                f(&mut s, d.health.unwrap_or(f64::NAN));
            }
            s.push('}');
        }
        s.push_str("],\"planets\":[");
        for (n, p) in self.planets.iter().enumerate() {
            if n > 0 {
                s.push(',');
            }
            s.push_str("{\"id\":");
            s.push_str(&p.planet.to_string());
            s.push_str(",\"team\":");
            match p.team {
                Some(t) => {
                    s.push('"');
                    s.push_str(t.plain());
                    s.push('"');
                }
                None => s.push_str("null"),
            }
            s.push_str(",\"range\":");
            f(&mut s, p.range);
            s.push_str(",\"bearing\":[");
            f(&mut s, p.bearing.x);
            s.push(',');
            f(&mut s, p.bearing.y);
            s.push(',');
            f(&mut s, p.bearing.z);
            s.push_str("],\"in_view\":");
            s.push_str(if p.in_view { "true" } else { "false" });
            if let Some(e) = p.economy {
                s.push_str(",\"population\":");
                f(&mut s, e.population);
                s.push_str(",\"energy\":");
                f(&mut s, e.energy);
                s.push_str(",\"material\":");
                f(&mut s, e.material);
                s.push_str(",\"standard_of_living\":");
                f(&mut s, e.standard_of_living);
                s.push_str(",\"skill\":");
                f(&mut s, e.skill);
                s.push_str(",\"revolt\":");
                s.push_str(if e.revolt { "true" } else { "false" });
            }
            s.push('}');
        }
        s.push_str("],\"messages\":[");
        for (n, m) in self.messages.iter().enumerate() {
            if n > 0 {
                s.push(',');
            }
            s.push('"');
            s.push_str(&m.replace('\\', "\\\\").replace('"', "\\\""));
            s.push('"');
        }
        s.push_str("],\"events\":[");
        for (n, e) in self.events.iter().enumerate() {
            if n > 0 {
                s.push(',');
            }
            s.push_str("{\"kind\":\"");
            s.push_str(&format!("{:?}", e.kind).to_lowercase());
            s.push_str("\",\"target\":");
            match e.target {
                Some(t) => {
                    s.push('"');
                    s.push_str(&t.to_string());
                    s.push('"');
                }
                None => s.push_str("null"),
            }
            s.push_str(",\"text\":\"");
            s.push_str(&e.text.replace('\\', "\\\\").replace('"', "\\\""));
            s.push_str("\"}");
        }
        s.push_str("],\"condensing_at\":");
        match self.condensing_at {
            Some(t) => s.push_str(&t.to_string()),
            None => s.push_str("null"),
        }
        s.push_str(",\"live_teams\":");
        s.push_str(&self.live_teams.to_string());
        s.push('}');
        s
    }
}

/// Escape a string as a JSON string literal (including the quotes).
pub fn json_string(text: &str) -> String {
    let mut s = String::with_capacity(text.len() + 2);
    s.push('"');
    for c in text.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\t' => s.push_str("\\t"),
            c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_have_fixed_width_and_range() {
        let mut u = Universe::new(11);
        u.sign_on(Team::Fouriers, "a", 1).unwrap();
        u.sign_on(Team::Lasers, "b", 2).unwrap();
        u.tick();
        let f = u.observe(6, true).features();
        assert_eq!(f.len(), OBS_DIM);
        assert!(f.iter().all(|v| v.is_finite() && v.abs() <= 1.5), "{f:?}");
    }

    #[test]
    fn json_is_well_formed_enough() {
        let mut u = Universe::new(11);
        u.sign_on(Team::Fouriers, "a\"da", 1).unwrap();
        u.apply(
            6,
            &crate::commands::Action::Message {
                to: crate::commands::MessageTo::All,
                text: "hi \"there\"".into(),
            },
        )
        .unwrap();
        let j = u.observe(6, true).to_json();
        assert!(j.starts_with("{\"tick\":"));
        assert!(j.ends_with("}"));
        assert!(j.contains("\\\"there\\\""));
        assert_eq!(j.matches('{').count(), j.matches('}').count());
        assert_eq!(j.matches('[').count(), j.matches(']').count());
    }

    #[test]
    fn partial_observability_respects_shodata() {
        let mut u = Universe::new(12);
        u.sign_on(Team::Fouriers, "a", 1).unwrap();
        u.sign_on(Team::Lasers, "b", 2).unwrap();
        let blind = u.observe(6, false);
        assert!(blind.seen.iter().all(|s| s.data.is_none()));
        let open = u.observe(6, true);
        assert!(open.seen.iter().all(|s| s.data.is_some()));
        assert_eq!(blind.seen.len(), open.seen.len());
    }
}
