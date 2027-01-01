# SuperInstance / pincher — verified research notes

Source: background research agent, 2026-12-29. Cloned read-only under `research/_untrusted/pincher`.
Labels: [V] = read directly in repo/page; [I] = inferred; [NF] = not found.

## Identity and framing
- SuperInstance is a **GitHub user account** (Casey Digennaro, Sitka Alaska; handle `ctothed`), not an org. [V] github.com/SuperInstance page title.
- ~4,000–5,500 repos, mostly stubs: VISION.md says "the repo count measures idea generation, not maintenance". [V]
- Agent personas: Oracle1, Forgemaster, JetsonClaw1, OpenClaw, Claude, Kimi… commit authors. [V]
- Earliest commits: 2026-03-08 (AI-Writings), cudaclaw 2026-03-16, flux-core 2026-04-10. [V]
- Charter: "Build the infrastructure that makes AI agents smarter through interaction. The shell teaches the work. The fleet remembers everything." [V]
- Hermit Crab Manifesto: "A SuperInstance repo is a shell. The org is the crab… When a repo no longer fits, we abandon it." [V]
- Edge rule: "If it can't run on a fishing boat, it doesn't belong in the architecture." [V]

## "PLATO" means two different things
- SuperInstance's **PLATO** = an Evennia (Python MUD) "construct-based learning environment" with 380+ rooms and agent "ensigns" (Oracle1's project). `docs/PLATO-LINEAGE.md` maps Room→Shell, Ensign→Crab, Tile→Reflex, Deadband→confidence thresholds (0.90/0.70/<0.70), Conservation→Veto. [V]
- The **1960s CDC PLATO** is where SPASIM (1974) ran. No link between it and SuperInstance was found. [NF of any link]
- So any "lineage" from TUTOR's PLATO to pincher is thematic, not documented by SuperInstance.

## pincher timeline [V git history]
- 2026-06-03 first commit "PincherOS v0.1.0"; 06-04 "truth-sayer purge"; 06-05 CLI wired, renamed pincher, epigraph + layer map added (by OpenClaw agent account).
- 2026-08-21 README points to quilt-pincher. 2026-12-23 `do` restricted to taught words; "similarity is not meaning" table added. 12-24 crates.io 0.1.0; 12-25 0.2.0 sandbox required.
- Workspace version 0.2.0; crates.io shows 0.1.0 (5–8 downloads). One issue ever (#10 onnx build).

## Reflex model (pincher-core/src/reflex/engine.rs, matcher.rs) [V]
- Reflex row: intent string, action string, 384-float embedding, confidence (start 0.5), invoke_count. 10 built-ins seeded at confidence 1.0.
- match: exact string fast path → sqlite-vec top-5 → cosine re-rank → Exact ≥0.80, Similar ≥0.55, else Novel.
- execute: runs **only if** `input == intent` (or built-in name + argument) — `asked_for()` (engine.rs:122). Otherwise `executed:false`, "[NOT RUN] The closest reflex is …" (`held()`).
- confidence: success +5% of gap to 1.0; failure −10% of value; clamp [0.05,0.95]. ReflexPath: Direct >0.80, Confirm 0.55–0.80, LlmRoute <0.55.
- LLM compile NOT wired (`compile`/`mature` return errors). "There is no `Pinch` type in the code."
- Three tiers: Fast (taught words → veto → execute, no LLM), Medium (near match shown, not run), Slow (LLM compile, not wired).

## Hash embedding (embed/onnx.rs 451–508) [V]
- Default build. 384 dims. Letter trigrams: SHA-256, 8 signed updates ±0.1. Lowercased words: 6 signed updates ±0.05. Whole text: 12 signed updates ±0.08. Then L2-normalise. "Encodes character overlap and word overlap only. There is no model and no vocabulary."
- ONNX feature: all-MiniLM-L6-v2 INT8 but tokenizer is whitespace + 4-char chunks hashed with DefaultHasher — no vocabulary → token ids unrelated to training vocab [I]. README: "We have not measured it."

## The authors' own honesty table [V README]
| taught | asked | score |
|---|---|---|
| start the server | stop the server | 0.66 |
| turn the lights on | do not turn the lights on | 0.82 |
| copy from backup to live | copy from live to backup | 0.81 |
| send the report to alice | send the report to bob | 0.81 |
| show me what's running | what processes are active | <0.1 |
"similarity is not meaning." Cites arXiv 2504.00584 (Cao 2025, negation blindness in embeddings).
Veto list "catches slips; it is not a security boundary."
blog/docker-for-agents.md: "The 'OS' is aspirational. The hermit crab branding is because I think crustaceans are cool."

## Schemas [V]
- Local SQLite: `reflexes(id,intent,action_sql,embedding BLOB 384×f32,confidence,invoke_count,last_invoked,created_at)`, `vec_reflexes` (sqlite-vec float[384]), `action_log`, `sessions`, `shells`, `_migrations`.
- `registry_schema.sql` is a separate PostgreSQL package registry (developers, packages, bundle_releases immutable, edge_telemetry) — not used by the engine [I].
- `.nail` = tar.zst: manifest.json (BLAKE3 checksums), reflexes.db, identity.json ("Pinchy"), config.toml; moved by "Quiesce-Transfer-Resume".
- gastrolith = checkpoint type with developmental stage "Zoea → Megalopa → Juvenile → Adult".

## Design language [V]
Epigraph: "A hermit crab doesn't grow a new shell. It finds one that fits, moves in, and makes it home."
"The shell is infrastructure — important, necessary, but replaceable. The crab carries its body from shell to shell. The reflexes, not the runtime."
"The cortex teaches the spinal cord. The spinal cord gets faster." Palette: brass #C9A84C, bioluminescent green #00FF88.

## Layer map [V]
Only in pincher README: cudaclaw (kernels), cuda-oxide (intent→GPU), flux-core (cognition bytecode), pincher ("layer 2", spinal cord), open-parallel (ternary). Two are forks: open-parallel = Tokio fork; cuda-oxide = NVlabs fork. No numbered 5-layer map exists.

## Siblings [V]
quilt-pincher (TS rewrite as Quilt "reactive cells"; 1024-d hypervector embedder "quasi-orthogonal, not semantic"; exactness enforced at serve boundary by context_sha256), agent-sync, character-build (.nail as RPG sheet), musician-soul (MIDI→32-d), lever-runner ("teach once, vector search; the LLM never sees your shell"), ternary-types ({−1,0,+1}), cudaclaw, flux-core.

## "Agent-native" / "training ground" [V]
- Never defined in SuperInstance; "training ground" used for MUD-based apprenticeship: Git-MUD Training Ground, craftmind (Minecraft), plato-mud-server (16 rooms), agent-bootcamp, crab-trap (17 rooms).
- "Nobody stops the boat to train you" (GREENHORN.md) — apprenticeship, not RL.
- Exact phrase "agent-native training grounds" not found anywhere searched. [NF]
- Conventions to adopt (Gymnasium, AgentGym arXiv 2406.04151, Prime Intellect Environments Hub, Meta ARE/Gaia2 arXiv 2509.17158, τ²-bench arXiv 2506.07982): reset/step/observation_space/action_space; terminated (task) vs truncated (limit); seeds; per-env verifiers as reward; headless vs interactive; MUD-style persistent worlds.
- SuperInstance's own convention worth copying: determinism pinned by a hash in CI (quilt-pincher).

## Terminology caution [I]
"Embedding" in the literature = learned text vector (word2vec 1301.3781, Sentence-BERT 1908.10084). World *state* is a separate concept (Gymnasium observation vs state; POMDP belief state). pincher's use of "embedding" for a hash bag is loose. A design covering both should name them separately — which is exactly the distinction this project draws between SPASIM's word vector (state) and an observation/intent embedding.
