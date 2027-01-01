//! Domain vocabulary: teams, kinds of object, and how to name one.
//!
//! SPASIM's "teams" are four physics in-jokes — Aggstroms, Fouriers, Diffractions and
//! Lasers — and the help screen invites you to "Join the Sect of the Aggememnon". Each
//! team owns six slots; each slot can hold a ship, a base and a torpedo, so the universe
//! is 72 objects. TUTOR addressed them as `xoc(sno)`, `xoc(sno+24)`, `xoc(sno+48)` with
//! a 1-based `sno`; here they are [`EntityRef`]s with a 0-based slot.

use core::fmt;

/// Teams in the universe.
pub const TEAMS: usize = 4;
/// Slots per team (players per team).
pub const SLOTS_PER_TEAM: usize = 6;
/// Slots in the universe (`SLOTS_PER_TEAM * TEAMS`).
pub const SLOTS: usize = SLOTS_PER_TEAM * TEAMS;
/// Team planets plus the neutral planet at index 4.
pub const PLANETS: usize = 5;
/// Index of the neutral planet.
pub const NEUTRAL_PLANET: usize = 4;

/// The four teams, in TUTOR's order (1 = Aggstroms … 4 = Lasers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(usize)]
pub enum Team {
    /// Team 1 — Aggstroms (`A`).
    Aggstroms = 0,
    /// Team 2 — Fouriers (`F`).
    Fouriers = 1,
    /// Team 3 — Diffractions (`D`).
    Diffractions = 2,
    /// Team 4 — Lasers (`L`).
    Lasers = 3,
}

impl Team {
    /// All teams.
    pub const ALL: [Team; TEAMS] = [
        Team::Aggstroms,
        Team::Fouriers,
        Team::Diffractions,
        Team::Lasers,
    ];
    /// From a 0-based index.
    pub fn from_index(i: usize) -> Option<Self> {
        Self::ALL.get(i).copied()
    }
    /// The team's letter (used by `getper` to parse targets: `as,fs,ds,ls`).
    pub const fn letter(self) -> char {
        match self {
            Team::Aggstroms => 'A',
            Team::Fouriers => 'F',
            Team::Diffractions => 'D',
            Team::Lasers => 'L',
        }
    }
    /// Parse a team from its letter or its name (case-insensitive).
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        if let Ok(n) = t.parse::<usize>() {
            return n.checked_sub(1).and_then(Self::from_index);
        }
        let lower = t.to_ascii_lowercase();
        Self::ALL.iter().copied().find(|team| {
            team.letter().to_ascii_lowercase().to_string() == lower
                || team.plain().to_ascii_lowercase().starts_with(&lower)
                || team.plain().to_ascii_lowercase() == lower
        })
    }
    /// Lower-case name.
    pub const fn plain(self) -> &'static str {
        match self {
            Team::Aggstroms => "aggstroms",
            Team::Fouriers => "fouriers",
            Team::Diffractions => "diffractions",
            Team::Lasers => "lasers",
        }
    }
    /// The team's own planet index.
    pub const fn planet(self) -> usize {
        self as usize
    }
}

impl fmt::Display for Team {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.plain())
    }
}

/// What kind of object occupies a slot. TUTOR used offsets 0/24/48 from `sno`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(usize)]
pub enum Kind {
    /// The player's ship (`xoc(sno)`), 2 units, health 100.
    Ship = 0,
    /// The team's base (`xoc(sno+24)`), 50 units, health 10000.
    Base = 1,
    /// The player's photon torpedo (`xoc(sno+48)`), 1 unit.
    Torp = 2,
}

impl Kind {
    /// All kinds, in TUTOR's order.
    pub const ALL: [Kind; 3] = [Kind::Ship, Kind::Base, Kind::Torp];
    /// From a 0-based index.
    pub const fn from_index(i: usize) -> Self {
        match i {
            0 => Kind::Ship,
            1 => Kind::Base,
            _ => Kind::Torp,
        }
    }
    /// `pls=10000, basz=50, spsz=2, tpsz=1` (line 13): the size used for hit tests.
    pub const fn size(self) -> f64 {
        match self {
            Kind::Ship => 2.0,
            Kind::Base => 50.0,
            Kind::Torp => 1.0,
        }
    }
    /// `tz` in `move` (line 443): energy-cost multiplier. ship .1, base 10, torp 1.
    pub const fn energy_cost(self) -> f64 {
        match self {
            Kind::Ship => 0.1,
            Kind::Base => 10.0,
            Kind::Torp => 1.0,
        }
    }
    /// `ty` in `move` (line 444): speed exponent divisor. ship 1, base 10, torp 2.
    pub const fn speed_divisor(self) -> f64 {
        match self {
            Kind::Ship => 1.0,
            Kind::Base => 10.0,
            Kind::Torp => 2.0,
        }
    }
    /// Health at full repair (`dam(sno)←100`, `dam(sno+24)←10000`).
    pub const fn full_health(self) -> f64 {
        match self {
            Kind::Ship => 100.0,
            Kind::Base => 10000.0,
            Kind::Torp => 100.0,
        }
    }
    /// Parse from the letters the original used (`s`, `b`, `t`).
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "s" | "ship" => Some(Kind::Ship),
            "b" | "base" => Some(Kind::Base),
            "t" | "torp" | "torpedo" => Some(Kind::Torp),
            _ => None,
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Ship => "ship",
            Kind::Base => "base",
            Kind::Torp => "torp",
        })
    }
}

/// A reference to one of the 72 objects: a kind plus a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntityRef {
    /// Which of the slot's three objects.
    pub kind: Kind,
    /// 0-based slot, 0..24. Slot `s` belongs to team `s / 6`.
    pub slot: usize,
}

impl EntityRef {
    /// A reference of any kind.
    pub const fn new(kind: Kind, slot: usize) -> Self {
        assert!(slot < SLOTS, "slot out of range");
        Self { kind, slot }
    }
    /// The ship in `slot`.
    pub const fn ship(slot: usize) -> Self {
        Self::new(Kind::Ship, slot)
    }
    /// The base in `slot`.
    pub const fn base(slot: usize) -> Self {
        Self::new(Kind::Base, slot)
    }
    /// The torpedo in `slot`.
    pub const fn torp(slot: usize) -> Self {
        Self::new(Kind::Torp, slot)
    }
    /// Flat index into the 72-word arrays (`xoc(sno + 24*kind)` with 0-based `sno`).
    #[inline]
    pub const fn index(self) -> usize {
        self.slot + SLOTS * self.kind as usize
    }
    /// Index into the 48-word ship/base arrays (`mat`, `dam`, `skil`, `fld`).
    #[inline]
    pub const fn index48(self) -> usize {
        self.slot
            + match self.kind {
                Kind::Base => SLOTS,
                _ => 0,
            }
    }
    /// The slot's team.
    #[inline]
    pub const fn team(self) -> usize {
        self.slot / SLOTS_PER_TEAM
    }
    /// Same slot, different kind.
    pub const fn of_kind(self, kind: Kind) -> Self {
        Self {
            kind,
            slot: self.slot,
        }
    }
}

impl fmt::Display for EntityRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}{}",
            self.kind,
            Team::from_index(self.team()).map_or('?', Team::letter),
            self.slot % SLOTS_PER_TEAM + 1
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indices_match_tutor_addressing() {
        // TUTOR: xoc(sno), xoc(sno+24), xoc(sno+48) with 1-based sno.
        assert_eq!(EntityRef::ship(0).index(), 0);
        assert_eq!(EntityRef::base(0).index(), 24);
        assert_eq!(EntityRef::torp(23).index(), 71);
        assert_eq!(EntityRef::base(23).index48(), 47);
        assert_eq!(EntityRef::torp(23).index48(), 23);
    }

    #[test]
    fn team_parse() {
        assert_eq!(Team::parse("a"), Some(Team::Aggstroms));
        assert_eq!(Team::parse("4"), Some(Team::Lasers));
        assert_eq!(Team::parse("Fouriers"), Some(Team::Fouriers));
        assert_eq!(Team::parse("x"), None);
    }

    #[test]
    fn display_is_stable() {
        assert_eq!(EntityRef::base(7).to_string(), "base:F2");
        assert_eq!(Kind::Base.full_health(), 10000.0);
    }
}
