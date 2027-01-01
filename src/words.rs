//! The common block and the student block: SPASIM's state as flat word vectors.
//!
//! TUTOR had no records. Jim Bowery kept the entire universe — 72 objects' positions,
//! orientations, energies, shields, five planets' economies, the alliance matrix — in
//! one block of 1,932 60-bit CDC words (`common spasim,duh,1932,checkpt`) shared
//! between every player's process, and each player's private view state in their own
//! `v`-space. The `define` block at the top of `xspasim` is not a data structure; it is
//! a *learned position table* into those vectors: `xoc(i)=vc(i+1)`,
//! `prz(i)=v(i+62+48)`, `dam(i)=vc(i+385+48)`.
//!
//! That is exactly what machine learning calls an embedding: a dense numeric vector
//! where semantics are carried by offset. It was sloppy — one word could be a
//! coordinate, a sentinel (the TUTOR `.` for "no ship"), or ten packed booleans — and
//! nothing stopped you from indexing the wrong slot. It was also, for its day, a
//! remarkably compact multi-agent shared-world protocol: every player's process ran
//! the *same* loop over the *same* vector, which is how 32 people shared one universe
//! at ~10 updates per second.
//!
//! This module keeps both vectors as the real storage and makes the schema explicit:
//!
//! * every region has a named [`Region`] with its TUTOR offset, stride and length;
//! * [`Common::get`]/[`Common::set`] and [`Student::get`]/[`Student::set`] take a
//!   `Region` and an index and panic only on a schema violation;
//! * [`layout()`] prints both tables, and the test-suite pins every offset to the
//!   line of the listing it was transcribed from.

use crate::model::{EntityRef, Kind, SLOTS, TEAMS};

/// The empty-slot sentinel. SPASIM writes **π** into `xoc` when a slot holds no object
/// (`xoc(sno)←π`, found again with `find π,xoc(type×6),6,sno`); the line-printer dump
/// shows `3.142e0` in every empty slot. A transcendental constant, chosen because no real
/// coordinate ever equals it. (My first reading took `.` for TUTOR's "undefined"; it is
/// the π glyph.)
pub const EMPTY: f64 = core::f64::consts::PI;

/// Words in the shared block (`common spasim,duh,1932,checkpt`, line 113).
pub const COMMON_WORDS: usize = 1932;

/// Words in a student's private block (TUTOR `v1..v1500`; SPASIM used roughly the
/// first 150 plus a scratch area, we reserve a little more).
pub const STUDENT_WORDS: usize = 96;

/// A named region of a word vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// TUTOR `define` name (e.g. `xoc`).
    pub name: &'static str,
    /// Zero-based index of the first word. TUTOR's `vc` is one-based, so the TUTOR
    /// word number is `offset + 1`.
    pub offset: usize,
    /// Distance in words between consecutive elements.
    pub stride: usize,
    /// Number of elements.
    pub len: usize,
    /// What the numbers mean.
    pub meaning: &'static str,
}

impl Region {
    /// Index of element `i` of this region. Panics if `i` is out of range.
    #[inline]
    pub const fn index(&self, i: usize) -> usize {
        assert!(i < self.len, "region index out of range");
        self.offset + i * self.stride
    }
}

macro_rules! region {
    ($name:ident, $text:expr, $offset:expr, $len:expr, $meaning:expr) => {
        #[doc = concat!("TUTOR region `", stringify!($name), "` at word ", stringify!($offset), "+1: ", $meaning, ".")]
        pub const $name: Region =
            Region { name: $text, offset: $offset, stride: 1, len: $len, meaning: $meaning };
    };
}

// ---------------------------------------------------------------------------
// Shared block. Transcribed from `define ship` (lines 12–111). TUTOR vc-index − 1.
// ---------------------------------------------------------------------------

region!(
    XOC,
    "xoc",
    1,
    72,
    "x coordinate; π = empty slot  (xoc(i)=vc(i+1))"
);
region!(YOC, "yoc", 73, 72, "y coordinate  (yoc(i)=vc(i+73))");
region!(ZOC, "zoc", 145, 72, "z coordinate  (zoc(i)=vc(i+145))");
region!(
    SNT,
    "snt",
    217,
    24,
    "sin(theta) of each SHIP  (snt(i)=vc(i+217); trigs of all 24)"
);
region!(CST, "cst", 241, 24, "cos(theta) of each ship");
region!(SNR, "snr", 265, 24, "sin(90-roll) = cos(roll) of each ship");
region!(CSR, "csr", 289, 24, "cos(90-roll) = sin(roll) of each ship");
region!(
    AE,
    "ae",
    313,
    72,
    "anti-entropy = energy; 10^8 on sign-on, -1 once destroyed"
);
region!(MAT, "mat", 385, 48, "raw material, ships and bases");
region!(
    DAM,
    "dam",
    433,
    48,
    "repair level (health): 100 ship, 10000 base"
);
region!(SKIL, "skil", 481, 48, "skill multiplier");
region!(
    FLD,
    "fld",
    529,
    48,
    "shield field strength; 10^7 on sign-on"
);
region!(TDIS, "tdis", 721, 24, "torpedo limit per slot");
region!(
    POX,
    "pox",
    745,
    5,
    "planet x; index 4 is the neutral planet"
);
region!(POY, "poy", 750, 5, "planet y");
region!(POZ, "poz", 755, 5, "planet z");
region!(PSOL, "psol", 760, 4, "standard of living");
region!(
    PAE,
    "pae",
    764,
    4,
    "planetary anti-entropy (energy reserve)"
);
region!(PMAT, "pmat", 768, 5, "planetary raw material");
region!(PPOP, "ppop", 773, 4, "population; 10^7 at universe start");
region!(PSKIL, "pskil", 777, 4, "man-skill");
/// Mesh vertex words: `ts=vc782` (Aggstrom ship, 15 verts), then ks/rs/as (20 verts each),
/// four 24-vertex bases, a 24-vertex planet, a 4-vertex torpedo.
pub const MESHES: Region = Region { name: "meshes", offset: 781, stride: 1, len: 597, meaning: "wireframe vertices (x,y,z triples): ts 15, ks/rs/as 20 each, 4 bases × 24, planet 24, torp 4" };
region!(
    PTIME,
    "ptime",
    1439,
    4,
    "last economic update tick per planet  (time(i)=vc(i+1440))"
);
region!(
    REVOLT,
    "revolt",
    1449,
    4,
    "tick until which the planet is in revolt  (revolt(i)=nc(i+1450))"
);
region!(BSTAT, "bstat", 1498, 1, "backout status  (bstat=nc1499)");
region!(
    CONDEN,
    "conden",
    1499,
    1,
    "condensing-from tick; > clock means the universe is closing"
);
/// The alliance matrix `ally(i,j)`, 4×4 row-major (`all=nc1432`, `ally(i,j)=all(i*6+j+1)`).
pub const ALLY: Region = Region {
    name: "ally",
    offset: 1536,
    stride: 1,
    len: TEAMS * TEAMS,
    meaning: "alliance matrix",
};
/// Per-team "enemy closing on base" warnings (`warn(i,j)=w(i*24+1+j)`).
pub const WARN: Region = Region {
    name: "warn",
    offset: 1552,
    stride: 1,
    len: TEAMS * 6,
    meaning: "enemy-closing warnings",
};
/// Message buffers: six 60-character messages (four team, all-players, system), one
/// character code per word (`mess(i)=nc(i*6+tl+2)` in the listing; the stride there is
/// unrecoverable from the dump, so we use a flat 60).
pub const MESS: Region = Region {
    name: "mess",
    offset: 1600,
    stride: 1,
    len: 330,
    meaning: "message buffers (4 team, all, system), one char code per word",
};
region!(
    CLOCK,
    "clock",
    1930,
    1,
    "universe clock (ticks, 1 tick = 1 s)"
);
region!(USERSIN, "usersin", 1931, 1, "players present");

// ---------------------------------------------------------------------------
// Student block (private per player). TUTOR v-index; `sno=n1` means v1 → index 0.
// ---------------------------------------------------------------------------

region!(
    SNO,
    "sno",
    0,
    1,
    "slot number; 1-based in TUTOR, 0 = not signed on"
);
region!(TYPE, "type", 1, 1, "team 1..4");
region!(
    ISAVE,
    "isave",
    2,
    1,
    "controlled object offset: 0 ship, 24 base, 48 torpedo"
);
region!(CTH, "cth", 3, 1, "cos(theta) scratch");
region!(STH, "sth", 4, 1, "sin(theta) scratch");
region!(CRO, "cro", 5, 1, "sin(roll) scratch (cos(90-roll))");
region!(SRO, "sro", 6, 1, "cos(roll) scratch (sin(90-roll))");
region!(OX, "ox", 7, 1, "eye x (= controlled object position)");
region!(OY, "oy", 8, 1, "eye y");
region!(OZ, "oz", 9, 1, "eye z");
region!(VPX, "vpx", 10, 1, "view-point x");
region!(VPY, "vpy", 11, 1, "view-point y");
region!(VPZ, "vpz", 12, 1, "view-point z");
region!(CX, "cx", 13, 1, "view direction x (unit)");
region!(CY, "cy", 14, 1, "view direction y");
region!(CZ, "cz", 15, 1, "view direction z");
region!(TX, "tx", 16, 1, "scratch");
region!(TY, "ty", 17, 1, "scratch");
region!(TZ, "tz", 18, 1, "scratch");
region!(ODAM, "odam", 19, 1, "initial damage");
region!(MAGDIR, "magdir", 20, 1, "magnification sign");
region!(FINRO, "finro", 21, 3, "target roll per kind (deg)");
region!(FTHTA, "fthta", 24, 3, "target theta per kind (deg)");
region!(
    DIST,
    "dist",
    27,
    1,
    "view distance = magnification (10 on sign-on)"
);
region!(VDIST, "vdist", 28, 1, "|view point - eye|");
region!(RS3, "rs3", 29, 1, "1/sqrt(1-cz^2)");
region!(K, "k", 30, 1, "perspective depth");
region!(VF, "vf", 31, 1, "view flag: -1 absolute view, 0 onboard");
region!(DIRFLG, "dirflg", 32, 1, "screen sign");
region!(
    GOAL,
    "goal",
    33,
    1,
    "goal index; 0 none, -(type+1) own planet"
);
region!(X1, "x1", 34, 1, "cursor/bullseye point x");
region!(Y1, "y1", 35, 1, "cursor/bullseye point y");
region!(Z1, "z1", 36, 1, "cursor/bullseye point z");
region!(PPOW, "ppow", 37, 1, "phasor power");
region!(PD, "pd", 38, 1, "phasor beam diameter (1..1000)");
region!(GX, "gx", 39, 1, "goal x");
region!(GY, "gy", 40, 1, "goal y");
region!(GZ, "gz", 41, 1, "goal z");
region!(
    LASD,
    "lasd",
    42,
    1,
    "last damage sum (for the DAMAGE flash)"
);
region!(TSWIT, "tswit", 43, 1, "team being viewed in the rosters");
region!(X, "x", 44, 1, "viewer x");
region!(Y, "y", 45, 1, "viewer y");
region!(Z, "z", 46, 1, "viewer z");
region!(WR, "wr", 47, 1, "turn rate per tick = (pi/2)/(r+1)");
region!(VR, "vr", 48, 1, "view-cone cosine = dist/sqrt(25+dist^2)");
region!(
    WARP,
    "warp",
    49,
    3,
    "warp level per kind (ship, base, torp)"
);
region!(
    ACCEL,
    "accel",
    52,
    3,
    "acceleration per kind: -1 decelerate, 0 cruise, 1 accelerate"
);
region!(R, "r", 55, 3, "speed factor per kind = 10^(warp/ty)");
region!(CTHT, "ctht", 58, 3, "per-kind cos(theta)");
region!(STHT, "stht", 61, 3, "per-kind sin(theta)");
region!(CROT, "crot", 64, 3, "per-kind sin(roll)");
region!(SROT, "srot", 67, 3, "per-kind cos(roll)");
region!(
    RO,
    "ro",
    70,
    3,
    "current roll per kind (deg); TUTOR kept one `ro` for the whole player"
);
region!(THTA, "thta", 73, 3, "current theta per kind (deg)");
region!(
    FLAGS,
    "flags",
    76,
    1,
    "packed bits: shodata=1 phasor=2 allied=3 conbase=4 contorp=5 magwarp=7 exist(i)=8+i"
);
region!(STATION, "station", 77, 1, "terminal station id");
region!(
    HLP,
    "hlp",
    78,
    1,
    "help pointer; <0 means the player is in the help lesson"
);

/// Every shared region, for [`layout()`].
pub const COMMON_REGIONS: &[Region] = &[
    XOC, YOC, ZOC, SNT, CST, SNR, CSR, AE, MAT, DAM, SKIL, FLD, TDIS, POX, POY, POZ, PSOL, PAE,
    PMAT, PPOP, PSKIL, MESHES, PTIME, REVOLT, BSTAT, CONDEN, ALLY, WARN, MESS, CLOCK, USERSIN,
];
/// Every private region, for [`layout()`].
pub const STUDENT_REGIONS: &[Region] = &[
    SNO, TYPE, ISAVE, CTH, STH, CRO, SRO, OX, OY, OZ, VPX, VPY, VPZ, CX, CY, CZ, TX, TY, TZ, ODAM,
    MAGDIR, FINRO, FTHTA, DIST, VDIST, RS3, K, VF, DIRFLG, GOAL, X1, Y1, Z1, PPOW, PD, GX, GY, GZ,
    LASD, TSWIT, X, Y, Z, WR, VR, WARP, ACCEL, R, CTHT, STHT, CROT, SROT, RO, THTA, FLAGS, STATION,
    HLP,
];

/// Bit positions in a player's flag word (lines 35–44 of the listing).
pub mod flag {
    /// Show numeric data alongside the wireframe (`shodata`).
    pub const SHODATA: u32 = 1;
    /// Phasor is firing (`phasor`).
    pub const PHASOR: u32 = 2;
    /// Viewer's team is allied with the team being scanned (`allied`).
    pub const ALLIED: u32 = 3;
    /// Player controls their base (`conbase`).
    pub const CONBASE: u32 = 4;
    /// Player controls their torpedo (`contorp`).
    pub const CONTORP: u32 = 5;
    /// Magnify-with-warp mode (`magwarp`).
    pub const MAGWARP: u32 = 7;
    /// Object-exists bits start here: `exist(i)=flags(8+i)`, i = 0 ship, 1 base, 2 torp.
    pub const EXIST_BASE: u32 = 8;
}

/// A flat word vector addressed through [`Region`]s.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    words: Vec<f64>,
}

macro_rules! impl_words {
    ($t:ident, $n:expr) => {
        impl $t {
            /// A zeroed block.
            pub fn new() -> Self {
                Self {
                    words: vec![0.0; $n],
                }
            }
            /// Read one word.
            #[inline]
            pub fn get(&self, region: Region, i: usize) -> f64 {
                self.words[region.index(i)]
            }
            /// Write one word.
            #[inline]
            pub fn set(&mut self, region: Region, i: usize, value: f64) {
                self.words[region.index(i)] = value;
            }
            /// Read a word as a boolean (TUTOR: nonzero is true).
            #[inline]
            pub fn flag(&self, region: Region, i: usize) -> bool {
                self.get(region, i) != 0.0
            }
            /// Write a boolean.
            #[inline]
            pub fn set_flag(&mut self, region: Region, i: usize, value: bool) {
                self.set(region, i, if value { 1.0 } else { 0.0 });
            }
            /// The raw vector (for the observation encoder and tests).
            #[inline]
            pub fn as_slice(&self) -> &[f64] {
                &self.words
            }
            /// Mutable raw vector. Prefer typed setters.
            #[inline]
            pub fn as_mut_slice(&mut self) -> &mut [f64] {
                &mut self.words
            }
            /// Every word, as a feature vector (the literal embedding).
            pub fn to_features(&self) -> Vec<f32> {
                self.words.iter().map(|&w| w as f32).collect()
            }
        }
        impl Default for $t {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

/// The shared universe: 1,932 words visible to every player.
#[derive(Debug, Clone, PartialEq)]
pub struct Common {
    words: Vec<f64>,
}
/// One player's private state: TUTOR's `v`-space.
#[derive(Debug, Clone, PartialEq)]
pub struct Student {
    words: Vec<f64>,
}

impl_words!(Common, COMMON_WORDS);
impl_words!(Student, STUDENT_WORDS);

impl Common {
    /// Test bit `bit` of a player's packed flag word.
    #[inline]
    pub fn bit(&self, player: usize, bit: u32) -> bool {
        (self.get(FLAGS, player) as u64 >> bit) & 1 == 1
    }
}

impl Student {
    /// Test bit `bit` of the packed flag word.
    #[inline]
    pub fn bit(&self, bit: u32) -> bool {
        (self.get(FLAGS, 0) as u64 >> bit) & 1 == 1
    }
    /// Set bit `bit` of the packed flag word.
    #[inline]
    pub fn set_bit(&mut self, bit: u32, value: bool) {
        let w = self.get(FLAGS, 0) as u64;
        let w = if value {
            w | (1 << bit)
        } else {
            w & !(1 << bit)
        };
        self.set(FLAGS, 0, w as f64);
    }
    /// Does this player's object of `kind` exist? (`exist(i)`.)
    #[inline]
    pub fn exists(&self, kind: Kind) -> bool {
        self.bit(flag::EXIST_BASE + kind as u32)
    }
    /// Mark an object as existing or not.
    #[inline]
    pub fn set_exists(&mut self, kind: Kind, value: bool) {
        self.set_bit(flag::EXIST_BASE + kind as u32, value);
    }
    /// The object this player currently controls.
    #[inline]
    pub fn controlled(&self) -> EntityRef {
        let kind = match self.get(ISAVE, 0) as usize / SLOTS {
            1 => Kind::Base,
            2 => Kind::Torp,
            _ => Kind::Ship,
        };
        EntityRef::new(kind, self.get(SNO, 0) as usize - 1)
    }
    /// The slot index (0-based) of this player.
    #[inline]
    pub fn slot(&self) -> usize {
        self.get(SNO, 0) as usize - 1
    }
    /// The player's team index (0-based).
    #[inline]
    pub fn team(&self) -> usize {
        self.get(TYPE, 0) as usize - 1
    }
}

impl Common {
    /// The `x`/`y`/`z` of an object, or `None` when the slot is empty (the `.` sentinel).
    pub fn position(&self, object: EntityRef) -> Option<[f64; 3]> {
        let i = object.index();
        let x = self.get(XOC, i);
        if x == EMPTY {
            return None;
        }
        Some([x, self.get(YOC, i), self.get(ZOC, i)])
    }
    /// Write a position, or clear the slot with `None`.
    pub fn set_position(&mut self, object: EntityRef, pos: Option<[f64; 3]>) {
        let i = object.index();
        match pos {
            Some([x, y, z]) => {
                self.set(XOC, i, x);
                self.set(YOC, i, y);
                self.set(ZOC, i, z);
            }
            None => {
                for r in [XOC, YOC, ZOC] {
                    self.set(r, i, EMPTY);
                }
            }
        }
    }
    /// Energy of an object (`ae`).
    #[inline]
    pub fn energy(&self, object: EntityRef) -> f64 {
        self.get(AE, object.index())
    }
    /// Is the object alive (has a position and was not destroyed)?
    pub fn is_alive(&self, object: EntityRef) -> bool {
        self.position(object).is_some() && self.energy(object) >= 0.0
    }
    /// Allied(a, b) from the 4×4 matrix.
    #[inline]
    pub fn allied(&self, a: usize, b: usize) -> bool {
        self.get(ALLY, a * TEAMS + b) != 0.0
    }
    /// The universe clock.
    #[inline]
    pub fn clock(&self) -> u64 {
        self.get(CLOCK, 0) as u64
    }
    /// Advance the clock one tick.
    pub fn tick(&mut self) {
        self.set(CLOCK, 0, self.get(CLOCK, 0) + 1.0);
    }
    /// Both schema tables as printable text.
    pub fn layout() -> String {
        fn table(title: &str, regions: &[Region]) -> String {
            let mut out = format!("\n{title}\n{:-<74}\n", "");
            out.push_str(&format!(
                "{:<10} {:>8} {:>6} {:>4}  {}\n",
                "region", "word", "stride", "len", "meaning"
            ));
            for r in regions {
                let word = r.offset + 1;
                out.push_str(&format!(
                    "{:<10} {:>8} {:>6} {:>4}  {}\n",
                    r.name, word, r.stride, r.len, r.meaning
                ));
            }
            out
        }
        let mut s = table(
            "common block  (`common spasim,duh,1932,checkpt`) — shared by every player",
            COMMON_REGIONS,
        );
        s.push_str(&table(
            "student block  (TUTOR `v`-space) — private to one player",
            STUDENT_REGIONS,
        ));
        s
    }
}

/// Print both schema tables (see [`Common::layout`]).
pub fn layout() -> String {
    Common::layout()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_offsets_match_tutor_defines() {
        // (region, element, expected zero-based index, listing line)
        assert_eq!(XOC.index(0), 1); // line 62: xoc(i)=vc(i+1)  → vc2
        assert_eq!(YOC.index(0), 73); // line 63
        assert_eq!(ZOC.index(0), 145); // line 64
        assert_eq!(SNT.index(0), 217); // line 65: vc(i+217) → vc218
        assert_eq!(CST.index(0), 241); // +24
        assert_eq!(SNR.index(0), 265); // +48
        assert_eq!(CSR.index(0), 289); // +72
        assert_eq!(AE.index(0), 313); // line 69: vc(i+313) → vc314
        assert_eq!(MAT.index(0), 385); // line 71
        assert_eq!(DAM.index(0), 433); // 385+48
        assert_eq!(SKIL.index(0), 481); // 385+96
        assert_eq!(FLD.index(0), 529); // 385+96+48
        assert_eq!(TDIS.index(0), 721); // line 79
        assert_eq!(POX.index(0), 745); // 721+24
        assert_eq!(PMAT.index(0), 768); // 721+15+32
        assert_eq!(PPOP.index(0), 773); // 721+20+32
        assert_eq!(PSKIL.index(0), 777); // vc(i+721+24+32) → vc(778) for i=1
        assert_eq!(MESHES.index(0), 781); // line 89: ts=vc782
        assert_eq!(MESHES.index(0) + MESHES.len, 1378); // ends before the message region (line 96)
        assert_eq!(PTIME.index(0), 1439); // line 102: time(i)=vc(i+1440)
        assert_eq!(REVOLT.index(0), 1449); // line 104
        assert_eq!(BSTAT.index(0), 1498); // line 105
        assert_eq!(CONDEN.index(0), 1499); // line 106
    }

    #[test]
    fn mesh_word_budget_matches_listing() {
        // ts=45 words, ks=rs=as=60 each, 4 bases × 72, planet 72, torp 12.
        assert_eq!(45 + 60 * 3 + 72 * 4 + 72 + 12, MESHES.len);
        assert_eq!(
            MESHES.offset + MESHES.len,
            1378,
            "tl = sl + 5·72 + 12: messages begin right after (line 96)"
        );
    }

    #[test]
    fn regions_do_not_overlap_in_common() {
        let mut sorted: Vec<(usize, usize, &str)> = COMMON_REGIONS
            .iter()
            .map(|r| (r.offset, r.offset + r.len * r.stride, r.name))
            .collect();
        sorted.sort();
        for w in sorted.windows(2) {
            assert!(
                w[0].1 <= w[1].0,
                "{} ends at {} but {} starts at {}",
                w[0].2,
                w[0].1,
                w[1].2,
                w[1].0
            );
        }
        assert!(
            sorted.last().unwrap().1 <= COMMON_WORDS,
            "common block must fit in 1932 words"
        );
    }

    #[test]
    fn packed_flags_round_trip() {
        let mut s = Student::new();
        assert!(!s.exists(Kind::Ship));
        s.set_exists(Kind::Torp, true);
        s.set_bit(flag::PHASOR, true);
        assert!(s.exists(Kind::Torp));
        assert!(!s.exists(Kind::Ship));
        assert!(s.bit(flag::PHASOR));
        s.set_exists(Kind::Torp, false);
        assert!(!s.exists(Kind::Torp));
        assert!(
            s.bit(flag::PHASOR),
            "clearing one bit must not disturb another"
        );
    }

    #[test]
    fn pi_marks_an_empty_slot() {
        let mut c = Common::new();
        let e = EntityRef::ship(0);
        c.set_position(e, Some([1.0, 2.0, 3.0]));
        assert_eq!(c.position(e), Some([1.0, 2.0, 3.0]));
        c.set_position(e, None);
        assert_eq!(c.position(e), None);
        assert_eq!(
            c.as_slice()[XOC.index(0)],
            core::f64::consts::PI,
            "the dump shows 3.142e0 in empty slots"
        );
    }

    #[test]
    fn controlled_object_from_isave() {
        let mut s = Student::new();
        s.set(SNO, 0, 7.0); // TUTOR 1-based slot 7
        for (isave, kind) in [(0.0, Kind::Ship), (24.0, Kind::Base), (48.0, Kind::Torp)] {
            s.set(ISAVE, 0, isave);
            assert_eq!(s.controlled(), EntityRef::new(kind, 6));
        }
    }
}
