# Research: TUTOR, PLATO, SPASIM, SuperInstance and pincher

Labels: **[S]** read in the `xspasim` artifact; **[V]** read in a cited source; **[I]** inference.
Two background research passes were run on 2026-12-29 (one per topic); their verified notes
are in `research/notes-tutor-spasim.md` and `research/notes-superinstance-pincher.md`.
Not reachable from the sandbox: Brian Dear's *The Friendly Orange Glow* (text), the CHM
oral-history transcript of Don Bitzer, Wooley's 1994 history, press coverage, Bowery's video.

## 1. TUTOR — a CAI language that became a games platform by accident

Paul Tenczar, a zoology graduate student, originated TUTOR in 1967 on PLATO III because
"existing methods of creating computer-based lesson material … were unnecessarily difficult";
the PLATO IV reimplementation began in 1970 at CERL, University of Illinois, under Donald
Bitzer, with Richard Blomme as early co-developer **[V]** (Sherwood, *The TUTOR Language*,
1977, preface — https://codex.retro1.org/plato:tutor:preface). The first manual is Avner &
Tenczar, CERL X-4, January 1969 **[V]** (https://en.wikipedia.org/wiki/TUTOR). Its evolution
"into a general purpose programming language was unplanned" **[V]**.

PLATO IV (1972): 512×512 plasma display, 1,260 baud (60 lines or 180 characters/s), 16×16
infrared touch panel, roughly 950 terminals by 1973–75, 60-bit CDC words **[V]**
(https://en.wikipedia.org/wiki/PLATO_(computer_system)).

### The memory model, precisely **[V]** (Sherwood, "Calculations", "Databases", "Swapping process")
* **150 student variables** per user (`v1..v150` float, `n1..n150` int — the same words),
  private and persistent. **Common** `vc1..vc1500` / `nc1..nc1500`: a window into a shared
  block; `common name,group,length,initunit`; permanent common lives in the lesson's file
  space; `initial common,unit` runs once; `comload` picks which 1,500 of a larger block swap.
* **No records, structs, local variables or multi-dimensional arrays.** `define` is textual
  macro substitution ("very similar to the C #define"), definition-before-use; 2-D arrays
  are faked with index arithmetic; `segment` packs sub-word integers. "It was up to the
  programmer to statically allocate memory and assign names to variables" **[V]**
  (https://en.wikipedia.org/wiki/TUTOR).
* **Logical values are −1 (true) and 0 (false).** `branch v,t_neg,t_zero,t_pos…` — the single
  most important fact for reading SPASIM.
* **Concurrency.** One student in central memory at a time, swapped out after "a few
  thousandths of a second". The lock is `reserve common` / `release common`; single simple
  statements are atomic; Sherwood documents a race ("Jack and Jill") that arises without it.
* Internals: a NOS subsystem — Mastor, **Plato** (time-slicing executor), Framat, **Conden**
  (the lesson *condensor* — hence SPASIM's `conden` word) **[V]**
  (https://codex.retro1.org/plato:architecture:pk.outline).

## 2. SPASIM **[S]** unless noted

Wikipedia (https://en.wikipedia.org/wiki/Spasim): "a 32-player 3D networked space flight
simulation game and first-person space shooter developed by Jim Bowery for the PLATO
computer network and released in March 1974"; four teams of eight; positions "update once a
second". Bowery began in January 1974 while assisting Leif Brush's computer-art class, helped
by John Daleske (*Empire*) and Charles Miller (*Moria*), reusing 3D perspective code by Don
Lee and Ron Resch. v1, subtitled *An Investigation of Holographic Space*, shipped March 1974;
v2 (July 1974, with metallurgy student Frank Canzolino) added strategy and resource
management — Wikipedia notes it "cut the playerbase in half". Steve Lionel maintained it
afterwards. Bowery offers $500 for proof of an earlier 3D first-person game; *Elite* is often
called its spiritual descendant. Source was uploaded to GitHub in December 2022.

Bowery's own framing (https://jimbowery.blogspot.com/2013/03/the-delightful-cosmic-coincidence.html):
"I concocted a set of differential equations doing a mock up of the Club of Rome's model and
the major theme of the game was the acquisition of nonterrestrial resources to keep the
planet's population from going into revolt over terrestrial limits to growth." That is the
`planets` unit, and the "PLANETARY PROLETARIAT REVOLT" message, exactly **[S]**.

The artifact is v3.6 (© 1976) with 24 slots of 6 per team, credited to "Data Structure
Assistance: Todd Little" and "Help Lesson By Steve Lionel", and announces "spasim is being
overhauled" **[S]**. The team names are optics — Ångström, Fourier, diffraction, laser —
which fits the "holographic" subtitle **[I]**. The operator check reads `menam='bowery'` with
`crs='iowa'` while Wikipedia places development at Urbana-Champaign; unresolved.

## 3. SuperInstance and pincher **[V]** (repo checkouts; see notes)

**SuperInstance is a GitHub user account** — Casey Digennaro (Sitka, Alaska; handle
`ctothed`) — with roughly 4,000–5,500 repositories, most created in bulk; its own VISION.md
says "the repo count measures idea generation, not maintenance". Its charter: "Build the
infrastructure that makes AI agents smarter through interaction. The shell teaches the work.
The fleet remembers everything." The Hermit Crab Manifesto: "A SuperInstance repo is a shell.
The org is the crab … When a repo no longer fits, we abandon it." The edge rule: "If it can't
run on a fishing boat, it doesn't belong in the architecture." Commit authors are AI-agent
personas (Oracle1, Forgemaster, OpenClaw, Claude, Kimi). Earliest commits: March 2026.

**"PLATO" means two things.** SuperInstance's *PLATO* is an Evennia (Python MUD) "construct-
based learning environment" of 380+ rooms inhabited by agent "ensigns", later refactored
into "LAU" and then, by its own account, into pincher (`docs/PLATO-LINEAGE.md`: Room→Shell,
Ensign→Crab, Tile→Reflex, Deadband→confidence thresholds, Conservation→Veto). It is a
*namesake* of the 1960s CDC system, not a descendant; no link between SuperInstance and
`jabowery/spasim` was found. Any lineage from TUTOR's PLATO to pincher is thematic.

**pincher** (first commit 2026-06-03; v0.2.0 2026-12-25) is "a reflex engine": an intent→action
table whose intents are embedded in a 384-dimensional space and ranked by cosine similarity,
with three tiers — *fast*: taught words → veto check → execute, no LLM; *medium*: a near match
is shown, not run; *slow*: LLM compiles a novel intent (not wired). Its default embedder is
not a model: letter trigrams (8 signed updates ±0.1), lower-cased words (6 × ±0.05) and the
whole text (12 × ±0.08), hashed and L2-normalised. Thresholds 0.80 "exact" / 0.55 "similar";
confidence +5 % of the gap on success, −10 % on failure, clamped [0.05, 0.95]. The authors
are candid about the central weakness:

| taught | asked | score |
|---|---|---|
| start the server | stop the server | 0.66 |
| turn the lights on | do not turn the lights on | 0.82 |
| copy from backup to live | copy from live to backup | 0.81 |
| send the report to alice | send the report to bob | 0.81 |
| show me what's running | what processes are active | <0.1 |

"**similarity is not meaning**" — so `do` runs a reflex *only* when asked for in its own
words (`asked_for`, engine.rs:122). The veto list "is not a security boundary". The blog
concedes: "The 'OS' is aspirational. The hermit crab branding is because I think crustaceans
are cool." Epigraph: "A hermit crab doesn't grow a new shell. It finds one that fits, moves
in, and makes it home."

The five-repo "nervous system" (cudaclaw, cuda-oxide, flux-core, pincher = "layer 2, the
spinal cord", open-parallel) appears only in pincher's README; two of the five are forks
(Tokio; NVlabs cuda-oxide). `quilt-pincher` is a TypeScript rewrite whose embedder is a
1,024-d "hypervector" the authors call "quasi-orthogonal, not semantic", with exactness
enforced at the serve boundary by a `context_sha256` check — the same guard, moved.

"Agent-native" is never defined in the corpus; "training ground" is used for MUD-style
apprenticeship ("Nobody stops the boat to train you"). The phrase *agent-native training
grounds* has no prior use that the search found; this project adopts the conventions of
Gymnasium (reset/step, `terminated` vs `truncated`, seeds), AgentGym (arXiv:2406.04151),
Meta ARE / Gaia2 (arXiv:2509.17158) and Prime Intellect's Environments Hub, plus
SuperInstance's own habit of pinning determinism with a hash in CI.

## 4. The thesis: was TUTOR "doing embeddings" without the word?

**The claim.** TUTOR's flat, positionally-addressed word vectors — "sloppy" because a word
could be a coordinate, a sentinel, or ten packed booleans — were embeddings avant la lettre.

**What is true.** TUTOR had no data structures beyond a scalar and a flat array; every
author laid state out by hand with macro names and index arithmetic. SPASIM is a textbook
example: struct-of-arrays with 48- and 72-word strides over 24 slots, a shared block of
1,932 words with a 1,500-word window, and per-player private state. That *is* the shape of a
state embedding: one dense numeric vector, semantics by position, read by a decoder (here,
the `define` table and the units that index it). The 1974 program also has, in its command
dispatch, a reflex table in the exact-match limit of pincher's design.

**What is misleading.** "Sloppy" is a modern judgment. The define block carries a `$$`
comment on nearly every field and credits a data-structure assistant; the single global
namespace was a constraint (no locals until ~1980), not a choice; interleaving logic and
display was TUTOR's intended idiom. Manual offset layout was universal practice — FORTRAN
`COMMON`/`EQUIVALENCE`, assembly — not a proto-ML idea. **No 1970s source conceives of these
arrays as semantic vectors, and no prior source draws the analogy** (within the search
limits above). Sherwood even uses "embed" for something else ("embed a `show` command within
a `write`").

**Where the sloppiness genuinely lives** — and it is a real, instructive kind:
* π as the empty-slot sentinel, because no coordinate equals it **[S]**;
* `ae(isave)←(clock−fld(isave))<5` — the *energy* word reused, for five ticks, as an
  explosion timer **[S]**;
* `wr`, the turn rate, reused as a bare constant (π/2) in the revolt formula **[S]**;
* ten booleans in one word; `calcs i2−1,tz←1,10,.1` as a three-way switch **[S]**;
* the 24-slot overhaul leaving `keytype c,…,c,…` with a duplicate key **[S]**.

These are the moves of someone with 150 variables and no types making a universe fit — the
same pressure that makes a modern engineer reuse a float. The honest version of the thesis is
therefore: **positional state by necessity; the analogy to embeddings is structural and
useful, not historical.** This crate makes the structure explicit — a checked schema over
the vector, and an observation *encoder* that turns it into a fixed-width feature vector
with documented ranges — which is what "calling it by modern terms" buys you.

## 5. What the pincher comparison adds

Reading SPASIM's `do c-8,x,mag,allmess,…` next to pincher's `match_reflex` shows one object
at two settings:

| | SPASIM (1974) | pincher (2026) | this crate |
|---|---|---|---|
| key | one keystroke | any phrase | any phrase |
| lookup | index into a tag list | cosine over 384-d vectors | cosine over 384-d vectors |
| near match | impossible | *held*, shown not run | *held*, shown not run |
| guard | the keyboard | `asked_for` word-for-word | `asked_for` word-for-word |
| novel | ignored | "needs the LLM" (unwired) | falls through to a deterministic grammar |

pincher's hard-won lesson — rank by similarity, *dispose* by exact words — is the right
design for an agent-facing command set, and it costs nothing to adopt. Its "similarity is
not meaning" table reproduces under this crate's embedder (test
`pinchers_similarity_is_not_meaning_table_reproduces`): "lower the shields" scores 0.64
against "raise the shields" and is correctly refused.
