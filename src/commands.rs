//! The command set.
//!
//! The original dispatched on a single keystroke through a jump table:
//! `do c-8,x,mag,allmess,abso,x,sethta,setro,sys,unset,trans,shelp,setgoal,phot,load,rep,x,
//! photset,setf,mess,shoot,setphas,cursor,jump,bullseye,range,x` (lines 299–300). Every
//! command is a unit; every argument was typed at an `arrow` prompt.
//!
//! For agents we want the same commands as *data*: one [`Action`] per unit, parsed from a
//! short line of text so that a model, a script and a human all use the same vocabulary.
//! The parser is deliberately tiny and deterministic; the [`crate::reflex`] layer is where
//! fuzzy, embedding-based dispatch lives.

use crate::model::{EntityRef, Kind, Team};
use core::fmt;

/// A resource players move around (`match c,m,e` in `trans` and `load`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    /// Raw material (`m`, `mat`).
    Material,
    /// Anti-entropy (`e`, `ae`).
    Energy,
}

impl Resource {
    /// Parse `m`/`material` or `e`/`energy`.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "m" | "mat" | "material" => Some(Resource::Material),
            "e" | "energy" | "ae" => Some(Resource::Energy),
            _ => None,
        }
    }
}

impl fmt::Display for Resource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Resource::Material => "material",
            Resource::Energy => "energy",
        })
    }
}

/// Where a message goes (`mess`, `allmess`, `sys`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageTo {
    /// One team (`i` = intrateam).
    Team(Option<Team>),
    /// Everybody (`M`).
    All,
    /// The operator console (`U`, operators only in the original).
    System,
}

/// What to steer toward (`setgoal`/`keepg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// No goal.
    None,
    /// A planet.
    Planet(usize),
    /// An object.
    Object(EntityRef),
}

/// Every command a player can issue. One variant per TUTOR unit.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Do nothing this tick.
    Noop,
    /// `x` / `w`: change the target roll (`finro ← finro ± wr`).
    Roll {
        /// Degrees to add to the target roll.
        delta_deg: f64,
    },
    /// `d` / `a`: change the target pitch (`fthta ← fthta ± wr`).
    Pitch {
        /// Degrees to add to the target theta.
        delta_deg: f64,
    },
    /// `T` / `O` (`sethta`, `setro`): set target angles directly.
    SetHeading {
        /// Target roll in degrees, if given.
        ro: Option<f64>,
        /// Target theta in degrees, if given.
        thta: Option<f64>,
    },
    /// `U` (`unset`): snap targets to the current heading.
    Unset,
    /// `-` / `=` / `+`: `accel(i2) ← c−34`, i.e. −1, 0 or +1.
    Accelerate {
        /// Which kind; `None` for the controlled object.
        kind: Option<Kind>,
        /// −1 decelerate, 0 cruise, 1 accelerate (2 is accepted as in the original).
        level: i8,
    },
    /// `j` (`jump`): take control of the ship, base or torpedo.
    Jump {
        /// The kind to control.
        to: Kind,
    },
    /// `C` + NEXT1 (`cursor`): aim at an object.
    AimAt {
        /// The object to aim at.
        target: EntityRef,
    },
    /// Like [`Action::AimAt`] but for a planet.
    AimAtPlanet {
        /// Planet index 0..4.
        planet: usize,
    },
    /// `h` (`setgoal`): choose the goal shown on the console.
    SetGoal {
        /// The new goal.
        goal: Goal,
    },
    /// `m` (`mag`): set the view distance.
    Magnify {
        /// View distance; sign selects direction as in the original.
        distance: f64,
    },
    /// `W`: magnify-with-warp toggle.
    ToggleMagWarp,
    /// `q` / `z`: absolute (origin) view on or off.
    AbsoluteView {
        /// On/off.
        on: bool,
    },
    /// `S` (`setphas`): phasor power and beam diameter.
    SetPhasor {
        /// Power per shot.
        power: f64,
        /// Beam diameter, 1..1000.
        diameter: f64,
    },
    /// `s` (`shoot`): fire the phasor this tick.
    Fire {
        /// Power for this shot; `None` uses the set power.
        power: Option<f64>,
    },
    /// `P` (`photset`): set the torpedo's energy before launch.
    SetTorpedo {
        /// Energy to give the torpedo.
        energy: f64,
    },
    /// `p` (`phot`): launch and ride the torpedo.
    LaunchTorpedo,
    /// `help1` from the main loop (`deton`): detonate the torpedo you are riding.
    Detonate,
    /// `f` (`setf`): move energy into the shield field.
    SetShields {
        /// New field strength.
        strength: f64,
    },
    /// `r` (`rep`): one tick of repair.
    Repair,
    /// `l` (`load`): take material or energy from a nearby planet.
    Load {
        /// Material or energy.
        what: Resource,
        /// How much.
        amount: f64,
    },
    /// `T` (`trans`): send material or energy to another object.
    Transport {
        /// Destination.
        to: EntityRef,
        /// Material or energy.
        what: Resource,
        /// How much.
        amount: f64,
    },
    /// `i` / `M` / `U`: post a message.
    Message {
        /// Recipients.
        to: MessageTo,
        /// Up to 60 characters.
        text: String,
    },
    /// `D`: toggle numeric data beside the wireframe (`shodata`).
    ToggleData,
    /// `v` (`range`): report the range to an object or planet (an observation request).
    Range {
        /// Object to measure to, if an object.
        target: Option<EntityRef>,
        /// Planet to measure to, if a planet.
        planet: Option<usize>,
    },
    /// `t`: help (in the original, `jumpout spasimhelp`).
    Help,
    /// Operator `backout`: condense the universe for up to five minutes.
    Backout {
        /// Minutes, 1..5.
        minutes: u64,
    },
    /// Leave the universe (`wrapup`); the original's `g` ("KILL") jumped to =dogfight=.
    Leave,
}

/// Why an action was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum CommandError {
    /// The agent has not signed on.
    NotSignedOn,
    /// Not enough anti-entropy ("Out Of Energy!", line 869).
    NoEnergy,
    /// Not enough raw material ("Not enough raw material to cover!", line 1128).
    NoMaterial,
    /// Too far from a planet to load ("Not within range", line 1180).
    OutOfRange,
    /// That object does not exist right now.
    NoSuchObject(EntityRef),
    /// That object already exists (a torpedo is in flight).
    ObjectExists(EntityRef),
    /// You must be controlling a different kind of object.
    NotControlled(Kind),
    /// A number was negative, non-finite or out of range.
    BadAmount(f64),
    /// A target could not be understood.
    BadTarget,
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::NotSignedOn => f.write_str("not signed on"),
            CommandError::NoEnergy => f.write_str("Out Of Energy!"),
            CommandError::NoMaterial => f.write_str("Not enough raw material to cover!"),
            CommandError::OutOfRange => f.write_str("Not within range"),
            CommandError::NoSuchObject(e) => write!(f, "no such object: {e}"),
            CommandError::ObjectExists(e) => write!(f, "{e} already exists"),
            CommandError::NotControlled(k) => write!(f, "you must control your {k}"),
            CommandError::BadAmount(v) => write!(f, "bad amount: {v}"),
            CommandError::BadTarget => f.write_str("bad target"),
        }
    }
}

impl core::error::Error for CommandError {}

/// "As much as there is": `load` with no amount takes everything available.
pub const MAX_LOAD: f64 = 1.0e12;

fn num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok()
}

/// Parse an object reference: `ship:F2`, `F2` (ship in slot 2 of team F), `base F2`,
/// `A1` and friends. Returns `None` if it cannot be understood.
pub fn parse_entity(text: &str) -> Option<EntityRef> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    let (kind, rest) = if let Some(r) = lower.strip_prefix("ship") {
        (Kind::Ship, r)
    } else if let Some(r) = lower.strip_prefix("base") {
        (Kind::Base, r)
    } else if let Some(r) = lower.strip_prefix("torp") {
        (Kind::Torp, r)
    } else if let Some(r) = lower.strip_prefix("s") {
        (Kind::Ship, r)
    } else if let Some(r) = lower.strip_prefix("b") {
        (Kind::Base, r)
    } else if let Some(r) = lower.strip_prefix("t") {
        (Kind::Torp, r)
    } else {
        (Kind::Ship, lower.as_str())
    };
    let rest = rest.trim_start_matches([':', '-', ' ', '.']);
    let rest = rest.trim();
    if rest.len() < 2 {
        return None;
    }
    let team = Team::parse(&rest[..1])?;
    let slot: usize = rest[1..].parse().ok()?;
    if slot == 0 || slot > 6 {
        return None;
    }
    Some(EntityRef::new(kind, team as usize * 6 + slot - 1))
}

/// Parse a planet: `planet 1..4`, `A`/`F`/`D`/`L`, or `neutral`.
pub fn parse_planet(text: &str) -> Option<usize> {
    let t = text.trim().to_ascii_lowercase();
    let t = t.strip_prefix("planet ").unwrap_or(&t).trim().to_string();
    if t == "neutral" || t == "n" || t == "5" {
        return Some(crate::model::NEUTRAL_PLANET);
    }
    Team::parse(&t).map(|team| team.planet())
}

/// Parse one line into an [`Action`]. The grammar is `<verb> [args]`; verbs are the
/// TUTOR unit names or their plain-English equivalents. Single letters from the
/// original keyboard (`x`, `w`, `d`, `a`, …) are accepted too.
pub fn parse_action(line: &str) -> Result<Action, String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(Action::Noop);
    }
    let mut it = line.split_whitespace();
    let raw_verb = it.next().unwrap_or("");
    // Single letters keep their case: on the PLATO keyboard `d` pitched and `D` showed data.
    let verb = if raw_verb.chars().count() == 1 {
        raw_verb.to_string()
    } else {
        raw_verb.to_ascii_lowercase()
    };
    let args: Vec<&str> = it.collect();
    let first = || args.first().copied();
    let f = |i: usize| -> Result<f64, String> {
        args.get(i)
            .and_then(|s| num(s))
            .ok_or_else(|| format!("expected a number at argument {}", i + 1))
    };
    let entity = |i: usize| -> Result<EntityRef, String> {
        args.get(i)
            .and_then(|s| parse_entity(s))
            .ok_or_else(|| format!("cannot read an object from {:?}", args.get(i)))
    };
    let action = match verb.as_str() {
        "noop" | "wait" | "." => Action::Noop,
        "x" | "roll+" | "roll-right" => Action::Roll { delta_deg: 10.0 },
        "w" | "roll-" | "roll-left" => Action::Roll { delta_deg: -10.0 },
        "d" | "pitch+" | "pitch-up" | "pitchup" => Action::Pitch { delta_deg: 10.0 },
        "a" | "pitch-" | "pitch-down" => Action::Pitch { delta_deg: -10.0 },
        "roll" => Action::Roll { delta_deg: f(0)? },
        "pitch" => Action::Pitch { delta_deg: f(0)? },
        "sethta" | "settheta" | "set-theta" | "T" if !args.is_empty() => Action::SetHeading {
            ro: None,
            thta: Some(f(0)?),
        },
        "setro" | "setroll" | "set-roll" | "E" if !args.is_empty() => Action::SetHeading {
            ro: Some(f(0)?),
            thta: None,
        },
        "heading" | "setheading" | "set-heading" => Action::SetHeading {
            ro: Some(f(0)?),
            thta: Some(f(1)?),
        },
        "unset" | "u" | "U" => Action::Unset,
        "-" | "decelerate" | "decel" | "slow" => Action::Accelerate {
            kind: None,
            level: -1,
        },
        "=" | "cruise" | "coast" => Action::Accelerate {
            kind: None,
            level: 0,
        },
        "+" | "accelerate" | "speed-up" | "thrust" => Action::Accelerate {
            kind: None,
            level: 1,
        },
        "accel" => {
            let level = f(0)? as i8;
            Action::Accelerate { kind: None, level }
        }
        "jump" | "control" | "j" | "J" => Action::Jump {
            to: Kind::parse(first().unwrap_or("ship")).ok_or("expected ship, base or torp")?,
        },
        "aim" | "aimat" | "target" | "C" => Action::AimAt {
            target: entity(if args.first() == Some(&"at") { 1 } else { 0 })?,
        },
        "aimatplanet" | "aim-planet" => Action::AimAtPlanet {
            planet: parse_planet(first().unwrap_or("")).ok_or("expected a planet")?,
        },
        "goal" | "setgoal" | "h" => {
            let joined = args.join(" ");
            let goal = if args.is_empty() {
                Goal::None
            } else if let Some(p) = parse_planet(&joined) {
                Goal::Planet(p)
            } else if let Some(p) = first().and_then(parse_planet) {
                Goal::Planet(p)
            } else {
                Goal::Object(
                    parse_entity(&joined)
                        .or_else(|| first().and_then(parse_entity))
                        .ok_or("cannot read goal")?,
                )
            };
            Action::SetGoal { goal }
        }
        "mag" | "magnify" | "zoom" | "m" => Action::Magnify { distance: f(0)? },
        "magwarp" | "W" => Action::ToggleMagWarp,
        "absolute" | "q" | "A" => Action::AbsoluteView { on: true },
        "onboard" | "z" | "O" => Action::AbsoluteView { on: false },
        "setphas" | "setphasor" | "phasor" | "S" | "s" if !args.is_empty() => Action::SetPhasor {
            power: f(0)?,
            diameter: args.get(1).and_then(|s| num(s)).unwrap_or(1.0),
        },
        "shoot" | "fire" | "s" => Action::Fire {
            power: first().and_then(num),
        },
        "photset" | "torp-set" | "settorp" | "P" | "p" if !args.is_empty() => {
            Action::SetTorpedo { energy: f(0)? }
        }
        "phot" | "launch" | "torp" | "torpedo" | "p" => {
            if let Some(e) = first().and_then(num) {
                Action::SetTorpedo { energy: e }
            } else {
                Action::LaunchTorpedo
            }
        }
        "deton" | "detonate" | "boom" => Action::Detonate,
        "setf" | "shields" | "fieldset" | "f" | "F" => Action::SetShields { strength: f(0)? },
        "rep" | "repair" | "r" | "R" => Action::Repair,
        "load" | "l" | "L" => {
            if args.is_empty() {
                Action::Load {
                    what: Resource::Material,
                    amount: MAX_LOAD,
                }
            } else if let Some(what) = Resource::parse(args[0]) {
                Action::Load {
                    what,
                    amount: args.get(1).and_then(|s| num(s)).unwrap_or(MAX_LOAD),
                }
            } else {
                return Err("load: expected `m` or `e` first".into());
            }
        }
        "trans" | "transport" | "send" | "t" => {
            let what = Resource::parse(args.first().copied().unwrap_or(""))
                .ok_or("transport: expected `m` or `e` first")?;
            let to_pos = args
                .iter()
                .position(|a| a.eq_ignore_ascii_case("to"))
                .ok_or("transport: expected `to <object>`")?;
            let to = parse_entity(args.get(to_pos + 1).copied().unwrap_or(""))
                .ok_or("transport: cannot read destination")?;
            let amount = if to_pos >= 2 {
                num(args[to_pos - 1]).ok_or("transport: expected an amount before `to`")?
            } else {
                num(args.get(to_pos + 2).copied().unwrap_or(""))
                    .ok_or("transport: expected an amount")?
            };
            Action::Transport { to, what, amount }
        }
        "mess" | "message" | "msg" | "i" | "I" => {
            let text = line
                .split_once(char::is_whitespace)
                .map(|(_, t)| t.to_string())
                .unwrap_or_default();
            if let Some(rest) = text.strip_prefix("all ") {
                Action::Message {
                    to: MessageTo::All,
                    text: rest.to_string(),
                }
            } else if let Some(rest) = text.strip_prefix("system ") {
                Action::Message {
                    to: MessageTo::System,
                    text: rest.to_string(),
                }
            } else if let Some(rest) = text.strip_prefix("to ") {
                let mut parts = rest.splitn(2, ' ');
                let team =
                    Team::parse(parts.next().unwrap_or("")).ok_or("message: expected a team")?;
                Action::Message {
                    to: MessageTo::Team(Some(team)),
                    text: parts.next().unwrap_or("").to_string(),
                }
            } else {
                Action::Message {
                    to: MessageTo::Team(None),
                    text,
                }
            }
        }
        "allmess" | "M" => Action::Message {
            to: MessageTo::All,
            text: line
                .split_once(char::is_whitespace)
                .map(|(_, t)| t.to_string())
                .unwrap_or_default(),
        },
        "view" | "data" | "D" => Action::ToggleData,
        "range" | "distance" | "v" => {
            if let Some(p) = first().and_then(parse_planet) {
                Action::Range {
                    target: None,
                    planet: Some(p),
                }
            } else {
                Action::Range {
                    target: Some(entity(0)?),
                    planet: None,
                }
            }
        }
        "help" | "?" => Action::Help,
        "backout" => Action::Backout {
            minutes: f(0)? as u64,
        },
        "leave" | "quit" | "g" | "kill" => Action::Leave,
        other => return Err(format!("unknown command {other:?}")),
    };
    Ok(action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PLANETS;

    #[test]
    fn parses_every_unit() {
        use Action::*;
        assert_eq!(parse_action("roll +15"), Ok(Roll { delta_deg: 15.0 }));
        assert_eq!(parse_action("pitch -5"), Ok(Pitch { delta_deg: -5.0 }));
        assert_eq!(
            parse_action("setheading 30 120"),
            Ok(SetHeading {
                ro: Some(30.0),
                thta: Some(120.0)
            })
        );
        assert_eq!(parse_action("unset"), Ok(Unset));
        assert_eq!(
            parse_action("+"),
            Ok(Accelerate {
                kind: None,
                level: 1
            })
        );
        assert_eq!(parse_action("jump base"), Ok(Jump { to: Kind::Base }));
        assert_eq!(
            parse_action("aim at base:F2"),
            Ok(AimAt {
                target: EntityRef::base(7)
            })
        );
        assert_eq!(
            parse_action("goal planet 3"),
            Ok(SetGoal {
                goal: Goal::Planet(2)
            })
        );
        assert_eq!(parse_action("magnify 50"), Ok(Magnify { distance: 50.0 }));
        assert_eq!(parse_action("W"), Ok(ToggleMagWarp));
        assert_eq!(
            parse_action("setphasor 1e6 10"),
            Ok(SetPhasor {
                power: 1e6,
                diameter: 10.0
            })
        );
        assert_eq!(parse_action("fire"), Ok(Fire { power: None }));
        assert_eq!(parse_action("fire 5e5"), Ok(Fire { power: Some(5e5) }));
        assert_eq!(parse_action("torp 1e8"), Ok(SetTorpedo { energy: 1e8 }));
        assert_eq!(parse_action("launch"), Ok(LaunchTorpedo));
        assert_eq!(parse_action("deton"), Ok(Detonate));
        assert_eq!(
            parse_action("shields 8e6"),
            Ok(SetShields { strength: 8e6 })
        );
        assert_eq!(parse_action("repair"), Ok(Repair));
        assert_eq!(
            parse_action("load e 1000"),
            Ok(Load {
                what: Resource::Energy,
                amount: 1000.0
            })
        );
        assert_eq!(
            parse_action("transport m to A1 500"),
            Ok(Transport {
                to: EntityRef::ship(0),
                what: Resource::Material,
                amount: 500.0
            })
        );
        assert_eq!(
            parse_action("message all hello there"),
            Ok(Message {
                to: MessageTo::All,
                text: "hello there".into()
            })
        );
        assert_eq!(parse_action("backout 2"), Ok(Backout { minutes: 2 }));
        assert_eq!(parse_action(""), Ok(Noop));
    }

    #[test]
    fn original_single_keys() {
        assert_eq!(parse_action("x"), Ok(Action::Roll { delta_deg: 10.0 }));
        assert_eq!(parse_action("a"), Ok(Action::Pitch { delta_deg: -10.0 }));
        assert_eq!(
            parse_action("-"),
            Ok(Action::Accelerate {
                kind: None,
                level: -1
            })
        );
        assert_eq!(parse_action("s"), Ok(Action::Fire { power: None }));
        assert_eq!(parse_action("p"), Ok(Action::LaunchTorpedo));
        assert_eq!(parse_action("r"), Ok(Action::Repair));
        assert_eq!(parse_action("D"), Ok(Action::ToggleData));
        assert_eq!(
            parse_action("T 45"),
            Ok(Action::SetHeading {
                ro: None,
                thta: Some(45.0)
            })
        );
        assert_eq!(parse_action("U"), Ok(Action::Unset));
    }

    #[test]
    fn rejects_nonsense() {
        assert!(parse_action("wibble").is_err());
        assert!(parse_action("roll").is_err());
        assert!(parse_action("aim nowhere").is_err());
        assert!(parse_action("transport m").is_err());
    }

    #[test]
    fn entity_parsing() {
        assert_eq!(parse_entity("F2"), Some(EntityRef::ship(7)));
        assert_eq!(parse_entity("base a1"), Some(EntityRef::base(0)));
        assert_eq!(parse_entity("torp:L6"), Some(EntityRef::torp(23)));
        assert_eq!(parse_entity("D9"), None);
        assert_eq!(parse_planet("Lasers"), Some(3));
        assert_eq!(parse_planet("neutral"), Some(PLANETS - 1));
    }
}
