#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(rust_2018_idioms, unreachable_pub)]
#![warn(missing_docs, missing_debug_implementations)]

//! # spasim — the 1974 PLATO universe as an agent-native Rust environment
//!
//! This crate is a comprehensive reverse engineering of `=spasim=` (Jim Bowery,
//! 1974–1976, written in TUTOR on PLATO) into dependency-free Rust, organised
//! the way a modern agent-training system would be.
//!
//! ## Three layers
//!
//! 1. **`words`** — the *common block*. TUTOR kept the whole universe in one flat
//!    vector of 60-bit words (`vc1..vc1500`), addressed by computed offsets. That is
//!    an embedding: meaning lives in position. This crate keeps that vector as the
//!    literal storage and gives it a checked schema.
//! 2. **`sim`** — the typed game: sign-on, motion, phasors, photon torpedoes,
//!    planetary economics, alliances, the full command set of the original.
//! 3. **`env` / `observe` / `reflex`** — the agent layer: a Gymnasium-style
//!    `reset`/`step` API, partial observations as JSON *and* as a fixed-width
//!    feature vector, deterministic seeds, and a pincher-style reflex store that
//!    replaces the original's single-key jump table with embedding similarity
//!    guarded by a word-for-word check.

pub mod commands;
pub mod env;
pub mod lab;
pub mod math3;
pub mod mesh;
pub mod model;
pub mod observe;
pub mod protocol;
pub mod reflex;
pub mod render;
pub mod rng;
pub mod sim;
pub mod words;

pub use env::{EnvConfig, Environment, Step};
pub use model::{EntityRef, Kind, Team, SLOTS, SLOTS_PER_TEAM, TEAMS};
pub use observe::Observation;
pub use sim::{Agent, AgentId, Universe};
