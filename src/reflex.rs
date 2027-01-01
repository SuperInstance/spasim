//! Reflexes: from a jump table to an embedding-ranked dispatcher.
//!
//! SPASIM dispatched commands by *index*. `keytype` turned a keypress into a number and
//! `do c-8,x,mag,allmess,abso,…` (lines 299–300) jumped to the n-th unit. It is the
//! fastest possible dispatcher and the least forgiving: one key, one command, nothing
//! else. The player had to know the key.
//!
//! pincher (SuperInstance, 2026) asks the opposite question: what if a taught phrase
//! could be found again when it is asked *differently*? Its answer is to embed each
//! intent in a 384-dimensional space and rank by cosine similarity, then — because
//! "similarity is not meaning" — refuse to *execute* anything the user did not ask for
//! word for word. A near match is shown, not run.
//!
//! This module is that idea with no dependencies, applied to SPASIM's command set:
//!
//! * [`Embedder`] — the same recipe as pincher's default build: letter trigrams, words
//!   and the whole text hashed into a fixed vector with signed updates, then
//!   L2-normalised. It encodes character and word overlap, not meaning — which is the
//!   point the tests below demonstrate on pincher's own examples.
//! * [`ReflexStore`] — teach an intent→action pair, match a request, execute only when
//!   asked for in the taught words; otherwise return the nearest reflex *held*.
//! * Confidence follows pincher's multiplicative rule.
//!
//! The 1974 author's single-key table and the 2026 reflex store are the same object —
//! a map from a short string to an [`Action`] — at two points on a line between exact
//! and fuzzy. The guard is what makes the fuzzy end safe.

use crate::commands::Action;
use core::hash::{Hash, Hasher};

/// Dimensionality, matching pincher's `EMBEDDING_DIM` (all-MiniLM-L6-v2).
pub const EMBEDDING_DIM: usize = 384;

/// Similarity at or above which a match counts as exact (pincher `MatchThresholds`).
pub const EXACT: f32 = 0.80;
/// Similarity at or above which a match counts as similar.
pub const SIMILAR: f32 = 0.55;

/// FNV-1a, so embeddings are stable across platforms (Rust's default hasher is not).
#[derive(Debug, Clone, Copy, Default)]
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= *b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }
}

fn hash(text: &str, salt: u64) -> u64 {
    let mut h = Fnv(0xcbf29ce484222325 ^ salt.wrapping_mul(0x9E3779B97F4A7C15));
    text.hash(&mut h);
    h.finish()
}

/// A deterministic, model-free text embedder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Embedder;

impl Embedder {
    /// Embed `text` into a unit vector of [`EMBEDDING_DIM`] elements.
    pub fn embed(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0.0f32; EMBEDDING_DIM];
        let lower = text.to_lowercase();
        let mut bump = |token: &str, salt: u64, updates: usize, weight: f32| {
            let h = hash(token, salt);
            for j in 0..updates {
                let idx = ((h >> ((j * 8) % 64)) as usize ^ (j * 64)) % EMBEDDING_DIM;
                let sign = if (h >> ((j + 56) % 64)) & 1 == 0 {
                    1.0
                } else {
                    -1.0
                };
                v[idx] += sign * weight;
            }
        };
        // Letter trigrams: 8 signed updates of ±0.1 (pincher uses SHA-256; the recipe is the same).
        let chars: Vec<char> = lower.chars().collect();
        if chars.len() >= 3 {
            for w in chars.windows(3) {
                let s: String = w.iter().collect();
                bump(&s, 1, 8, 0.1);
            }
        } else {
            bump(&lower, 1, 8, 0.1);
        }
        // Lowercased words: 6 signed updates of ±0.05.
        for word in lower.split_whitespace() {
            bump(word, 2, 6, 0.05);
        }
        // Whole text: 12 signed updates of ±0.08.
        bump(&lower, 3, 12, 0.08);
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            for x in &mut v {
                *x /= norm;
            }
        }
        v
    }
}

/// Cosine similarity of two vectors (pincher `cosine_similarity`).
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// How a request matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchType {
    /// Similarity ≥ [`EXACT`] *and* asked for in the taught words.
    Exact,
    /// Similarity ≥ [`SIMILAR`]: close, but not what was said.
    Similar,
    /// Nothing close.
    Novel,
}

impl core::fmt::Display for MatchType {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            MatchType::Exact => "exact",
            MatchType::Similar => "similar",
            MatchType::Novel => "novel",
        })
    }
}

/// One taught reflex.
#[derive(Debug, Clone, PartialEq)]
pub struct Reflex {
    /// The taught phrase.
    pub intent: String,
    /// The action it compiles to.
    pub action: Action,
    /// Its embedding.
    pub embedding: Vec<f32>,
    /// Confidence, 0.05..0.95.
    pub confidence: f64,
    /// Times it has run.
    pub invoke_count: u64,
}

/// The outcome of a request.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// How it matched.
    pub match_type: MatchType,
    /// Similarity to the nearest taught phrase.
    pub similarity: f32,
    /// The action, present only when it is safe to run.
    pub action: Option<Action>,
    /// What would have run, when held.
    pub held: Option<String>,
}

/// Update confidence after an execution (pincher `update_confidence`).
pub fn update_confidence(current: f64, success: bool) -> f64 {
    if success {
        (current + 0.05 * (1.0 - current)).min(0.95)
    } else {
        (current - 0.10 * current).max(0.05)
    }
}

/// A store of taught reflexes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReflexStore {
    reflexes: Vec<Reflex>,
}

impl ReflexStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// A store pre-taught with SPASIM's command vocabulary, so that plain English
    /// finds the right unit without any keys.
    pub fn with_spasim_commands() -> Self {
        let mut s = Self::new();
        for (phrase, action) in crate::reflex::canonical_reflexes() {
            s.teach(phrase, action);
        }
        s
    }

    /// Teach `intent` to run `action` (replacing an existing identical intent).
    pub fn teach(&mut self, intent: &str, action: Action) {
        let embedding = Embedder.embed(intent);
        if let Some(r) = self.reflexes.iter_mut().find(|r| r.intent == intent) {
            r.action = action;
            r.embedding = embedding;
            return;
        }
        self.reflexes.push(Reflex {
            intent: intent.to_string(),
            action,
            embedding,
            confidence: 0.5,
            invoke_count: 0,
        });
    }

    /// Number of reflexes.
    pub fn len(&self) -> usize {
        self.reflexes.len()
    }

    /// Is the store empty?
    pub fn is_empty(&self) -> bool {
        self.reflexes.is_empty()
    }

    /// All reflexes.
    pub fn all(&self) -> &[Reflex] {
        &self.reflexes
    }

    /// Whether `input` asks for `intent` in its own words (pincher `asked_for`).
    pub fn asked_for(intent: &str, input: &str) -> bool {
        let norm = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let i = norm(intent);
        let n = norm(input);
        n == i
            || n.starts_with(&format!("{i} "))
            || i.starts_with(&format!("{n} "))
                && n.split_whitespace().count() >= i.split_whitespace().count().min(2)
    }

    /// Find the nearest reflex and decide whether it may run.
    pub fn match_input(&self, input: &str) -> Outcome {
        let Some(best) = self.nearest(input) else {
            return Outcome {
                match_type: MatchType::Novel,
                similarity: 0.0,
                action: None,
                held: None,
            };
        };
        let similarity = best.1;
        let exact_words = Self::asked_for(&best.0.intent, input);
        let match_type = if similarity >= EXACT && exact_words {
            MatchType::Exact
        } else if similarity >= SIMILAR {
            MatchType::Similar
        } else {
            MatchType::Novel
        };
        // The guard: the engine proposes; the word-for-word check disposes.
        let action = (match_type == MatchType::Exact).then(|| best.0.action.clone());
        let held = (match_type == MatchType::Similar).then(|| {
            format!(
                "[NOT RUN] closest reflex is {:?} (similarity {:.2})",
                best.0.intent, similarity
            )
        });
        Outcome {
            match_type,
            similarity,
            action,
            held,
        }
    }

    /// Nearest taught reflex by cosine similarity.
    pub fn nearest(&self, input: &str) -> Option<(&Reflex, f32)> {
        let v = Embedder.embed(input);
        self.reflexes
            .iter()
            .map(|r| (r, cosine(&v, &r.embedding)))
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(core::cmp::Ordering::Equal))
    }

    /// Execute: run the action if the request was exact, and update confidence with
    /// `success` (the caller supplies the outcome of applying the action).
    pub fn execute(&mut self, input: &str, success: impl FnOnce(&Action) -> bool) -> Outcome {
        let outcome = self.match_input(input);
        if outcome.match_type == MatchType::Exact {
            let intent = self
                .nearest(input)
                .map(|(r, _)| r.intent.clone())
                .unwrap_or_default();
            if let Some(r) = self.reflexes.iter_mut().find(|r| r.intent == intent) {
                let ok = success(&r.action.clone());
                r.confidence = update_confidence(r.confidence, ok);
                r.invoke_count += 1;
            }
        }
        outcome
    }
}

/// The taught vocabulary: plain-English phrases mapped to the TUTOR units they stand
/// for. Phrases are chosen to overlap in *words* with the way people actually ask,
/// which is all the embedder can see.
pub fn canonical_reflexes() -> Vec<(&'static str, Action)> {
    use Action::*;
    vec![
        ("roll right", Roll { delta_deg: 10.0 }),
        ("roll left", Roll { delta_deg: -10.0 }),
        ("pitch up", Pitch { delta_deg: 10.0 }),
        ("pitch down", Pitch { delta_deg: -10.0 }),
        (
            "accelerate",
            Accelerate {
                kind: None,
                level: 1,
            },
        ),
        (
            "decelerate",
            Accelerate {
                kind: None,
                level: -1,
            },
        ),
        (
            "cruise",
            Accelerate {
                kind: None,
                level: 0,
            },
        ),
        ("fire the phasor", Fire { power: None }),
        ("launch the torpedo", LaunchTorpedo),
        ("detonate the torpedo", Detonate),
        ("repair the ship", Repair),
        ("raise the shields", SetShields { strength: 8.0e6 }),
        (
            "set the photon torpedo strength",
            SetTorpedo { energy: 1.0e8 },
        ),
        (
            "jump to the base",
            Jump {
                to: crate::model::Kind::Base,
            },
        ),
        (
            "jump to the ship",
            Jump {
                to: crate::model::Kind::Ship,
            },
        ),
        ("unset the heading", Unset),
        ("toggle the magnify warp", ToggleMagWarp),
        ("toggle the data display", ToggleData),
        ("help", Help),
        (
            "load material",
            Load {
                what: crate::commands::Resource::Material,
                amount: crate::commands::MAX_LOAD,
            },
        ),
        (
            "load energy",
            Load {
                what: crate::commands::Resource::Energy,
                amount: crate::commands::MAX_LOAD,
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands;

    #[test]
    fn embedding_is_deterministic_and_unit() {
        let a = Embedder.embed("fire the phasor");
        let b = Embedder.embed("fire the phasor");
        assert_eq!(a, b);
        assert!((cosine(&a, &b) - 1.0).abs() < 1e-5);
        assert_eq!(a.len(), EMBEDDING_DIM);
        assert_ne!(
            Embedder.embed("stop the server"),
            Embedder.embed("start the server")
        );
    }

    #[test]
    fn pinchers_similarity_is_not_meaning_table_reproduces() {
        // The README's examples, scored with this embedder. The lesson is identical:
        // a hash of words and trigrams cannot tell "start" from "stop".
        let pairs = [
            ("start the server", "stop the server", 0.4, 0.9),
            ("turn the lights on", "do not turn the lights on", 0.6, 0.95),
            (
                "copy from backup to live",
                "copy from live to backup",
                0.6,
                0.95,
            ),
            (
                "send the report to alice",
                "send the report to bob",
                0.6,
                0.95,
            ),
            (
                "show me what's running",
                "what processes are active",
                0.0,
                0.3,
            ),
        ];
        for (taught, asked, lo, hi) in pairs {
            let s = cosine(&Embedder.embed(taught), &Embedder.embed(asked));
            assert!((lo..=hi).contains(&s), "{taught:?} vs {asked:?} = {s}");
        }
    }

    #[test]
    fn exact_words_run_and_near_matches_are_held() {
        let store = ReflexStore::with_spasim_commands();
        let fire = store.match_input("fire the phasor");
        assert_eq!(fire.match_type, MatchType::Exact);
        assert!(fire.action.is_some());
        // Same words, more of them: shown, not run.
        let negated = store.match_input("do not fire the phasor");
        assert_ne!(
            negated.match_type,
            MatchType::Exact,
            "a negation must never run"
        );
        assert!(negated.action.is_none());
        // Reordered / paraphrased: similarity finds it, the guard holds it.
        let para = store.match_input("phasor the fire");
        assert!(para.similarity > 0.5, "{para:?}");
        assert!(para.action.is_none(), "{para:?}");
        let nothing = store.match_input("make me a sandwich");
        assert_eq!(nothing.match_type, MatchType::Novel);
    }

    #[test]
    fn confidence_follows_pinchers_rule() {
        let mut c = 0.5;
        for _ in 0..100 {
            c = update_confidence(c, true);
        }
        assert!((c - 0.95).abs() < 1e-9);
        for _ in 0..100 {
            c = update_confidence(c, false);
        }
        assert!((c - 0.05).abs() < 1e-9);
    }

    #[test]
    fn execute_counts_and_learns() {
        let mut store = ReflexStore::with_spasim_commands();
        let out = store.execute("accelerate", |_| true);
        assert!(out.action.is_some());
        let r = store
            .all()
            .iter()
            .find(|r| r.intent == "accelerate")
            .unwrap();
        assert_eq!(r.invoke_count, 1);
        assert!(r.confidence > 0.5);
        store.execute("accelerate", |_| false);
        let r = store
            .all()
            .iter()
            .find(|r| r.intent == "accelerate")
            .unwrap();
        assert!(r.confidence < 0.575 - 1e-12);
    }

    #[test]
    fn parser_is_the_fallback_for_novel() {
        // The three tiers: exact reflex → run; near match → hold; novel → compile via
        // the deterministic grammar (the "slow" tier, minus the LLM).
        let store = ReflexStore::with_spasim_commands();
        let input = "aim at base:F2";
        let out = store.match_input(input);
        assert_eq!(out.match_type, MatchType::Novel);
        assert!(commands::parse_action(input).is_ok());
    }
}
