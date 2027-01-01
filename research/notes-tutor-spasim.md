# TUTOR / SPASIM — verified research notes

Source: background research agent, 2026-12-29. Primary documentation: Bruce Sherwood, *The TUTOR Language* (1977), chapter-by-chapter at https://codex.retro1.org/plato:tutor:start (all chapters read). [S]=in the xspasim artifact, [V]=verified external, [I]=inferred.
Not accessible from the sandbox: Dear's book text, CHM Bitzer transcript, Wooley 1994, Ars/USGamer press pieces, Bowery's video narration.

## Corrections this research forced on my reading of the listing
1. **`.` is π** (MICRO-p), an ordinary constant — not "undefined". SPASIM marks an empty slot with `xoc(sno)⇐π` and finds slots with `find π, xoc(type×6), 6, sno`; the `list common` dump shows `3.142e0` in those words. π is a sentinel no real coordinate ever takes. [S]
2. **Logical values are −1 (true) and 0 (false).** `branch v, t_neg, t_zero, t_pos…` takes the FIRST tag when v<0; omitted trailing tags apply to all larger values. Under this rule every line I had flagged as "inverted" is correct: `branch ae(sno+isave),1noae,1noae,x` (ae<0 or 0 → No Energy); `branch ae(sno+i1),x,1mv` (ae<0 → destroy, else move); `branch ae(sno+isave)-1,1nof,x` (ae<1 → no turn); `branch c,1ag,x` (keytype gives −1 for unlisted keys → re-pause); `branch isave-1,x,1ns` (ship → publish trig to slot sno). The listing is not buggy; my first semantics were. [V]/[S]
3. `\` with `/` beneath = `×` (multiplication). `&` = superscript exponentiation. `$diff$` = bitwise XOR (used as a toggle). Multiplication binds tighter than division. `==` tolerance 1e-11 relative / 1e-9 absolute. [V]
4. Name: TUTOR's early co-developer is **Richard Blomme** (Sherwood preface), not "Blume".

## Line-printer glyph table (main char / marker below → TUTOR char)
`-`/`<` → ← assign (440 uses) · `\`/`/` → × · `.`/`p` → π · `.`/`o` → ° · `_`/`<` or `>` → ≤ ≥ · `/`/`=` → ≠ · `.`/`=` → ≈ · `<`/`(` `>`/`)` → « » embedded show · `^`/`v` → ↕ writec delimiter. The two-line convention is Bowery's 2022 rendering (no PLATO printer doc found). [I]

## Origins [V]
- Paul Tenczar (zoology grad student) originated TUTOR in 1967 on PLATO III; PLATO IV reimplementation from 1970; CERL, Univ. of Illinois, led by Donald Bitzer. First doc: Avner & Tenczar, *The TUTOR Manual*, CERL X-4, Jan 1969. CDC later called it the "PLATO Author Language". Evolution into a general-purpose language was "unplanned".
- PLATO IV (1972): 512×512 plasma display, 1260 baud (60 lines / 180 chars per s), 16×16 touch panel, ~950 terminals 1973–75, 60-bit words.

## Memory model [V]
- 150 student variables per user (`v1..v150` float, `n1..n150` int — same words), private and persistent. Common: `vc1..vc1500` / `nc1..nc1500` window in central memory; `common name,group,length,init`; permanent common stored in lesson file space; `initial common,unit` runs once; `comload` chooses which 1500 of a larger block are swapped. `define` is textual macro substitution ("very similar to the C #define"), definition-before-use, no locals until ~1980. `segment` packs sub-word integer arrays. No records, no structs, no multi-dim arrays — 2-D faked by index arithmetic.
- SPASIM: `common spasim,duh,1932,checkpt` (1932 > 1500 window; every define tops out at 1500), `comload nc1,1,1500`, `initial common,ranplan`, `initial lesson,offback`. `checkpt` ≈ periodic write-back [I].
- Concurrency: one student in central memory at a time; swapping after "a few thousandths of a second". Lock = `reserve common` / `release common`; single statements are atomic (`vc1=vc1+1` safe); Sherwood documents a Jack-and-Jill race. **SPASIM uses no reserve/release** — each player owns a disjoint slot range and cross-player reads are single statements. [S]
- Scheduling internals: NOS subsystem with Mastor, Plato (time-slicing executor), Framat, Conden (lesson condensor). 16 ms terminal slots. `backgnd` lowers priority; SPASIM calls `backgnd` only after `tactive` > 300 s. Frame rate: Bowery "10 FPS at night with 32 people"; Wikipedia "update once a second".

## Input & judging [V]
`pause n|keys=…`, `time n` presses timeup, `keytype` (−1 if unlisted), `arrow/endarrow`, `match` (−1/0/1…), `judge cond,ok,x,wrong`, `store/storea/storen`, `long n`. Keys: NEXT ERASE HELP/HELP1 LAB/LAB1 DATA/DATA1 BACK/BACK1 TERM STOP ANS. `..op` variants = "Help on Page" family. `at 1812` = line 18 col 12 (32×64 screen). `doto label,i⇐first,last,incr` fast in-unit loop. `join` = textual substitution. No `if`/`loop` in SPASIM.

## Graphics [V]
`at`, `draw`, `gorigin`, `scalex/y`, `bounds`, `graph`, `gdraw`, `mode erase/write/rewrite`, `inhibit erase`, `showa/showt/showz` and `«s,expr»` embedding, `writec` with ↕ delimiter, `delay`, `press`, `chartst`, `charset`. `randu N,5` uniform integer 1..5. `find` returns 0-based offset or −1; `findall` lists all. `itoa`, `transfr`, `jumpout`. Not in Sherwood: `tactive`, `usersin`, `block`, `in` (semantics inferred from SPASIM usage). `clock` numeric seconds in this dialect.

## The "embedding" claim — evaluation
TRUE: no records/structs; 150/1500-word budgets forced manual static layout with macro names; SoA with 48/72-word strides; temps pre-allocated. SPASIM's define block has a `$$` comment on nearly every field and credits "Data Structure Assistance: Todd Little". [S][V]
MISLEADING: "sloppy" is a modern judgment — the layout is disciplined; one global namespace was a constraint not a choice; interleaved logic/display was TUTOR's intended CAI style.
NO EVIDENCE that 1970s authors conceived of positional arrays as semantic vectors, and no prior source draws the analogy. Manual offset layout was ubiquitous (FORTRAN COMMON/EQUIVALENCE, assembly). The analogy is structural/rhetorical, not history — present it as such. Caution: Sherwood uses "embed" for a different thing ("embed a show command within a write").
Genuinely *ad hoc* reuse in SPASIM (the real "sloppiness"): π as empty-slot sentinel; `ae(isave)⇐(clock-fld(isave))<5` reuses the energy word as an explosion timer; `wr` (turn rate) doubles as a constant in the revolt formula; ten booleans packed in one word; `calcs i2-1,tz⇐1,10,.1` as a 3-way switch.

## Jim Bowery / SPASIM [V Wikipedia; S artifact; V Bowery blog]
- "Spasim is a 32-player 3D networked space flight simulation game and first-person space shooter developed by Jim Bowery for the PLATO computer network and released in March 1974." Four teams of eight. Positions "update once a second".
- Jan 1974: Bowery, student assisting Prof. Leif Brush's first computer art class (Lindquist Center); helped by John Daleske (Empire) and Charles Miller (Moria); reused 3D perspective code by Don Lee and Ron Resch. v1 "An Investigation of Holographic Space" March 1974; v2 with metallurgy student Frank Canzolino added strategy/resource management, July 1974; maintained afterwards by Steve Lionel. Source uploaded to GitHub Dec 2022. Bowery offers $500 for proof of an earlier 3D first-person game; "spiritual ancestor" of Elite.
- Bowery 2013: "I concocted a set of differential equations doing a mock up of the Club of Rome's model and the major theme of the game was the acquisition of nonterrestrial resources to keep the planet's population from going into revolt over terrestrial limits to growth."
- Artifact: "VERSION 3.6", "(c) 1976", "Data Structure Assistance: Todd Little", "Help Lesson By Steve Lionel", affiliation "ucc", subject "CAI", "spasim is being overhauled". Privilege list: bowery/iowa, steve/cornell, t little/research, armstrong|dave/pcp, dave fulle/uimc. Teams Aggstroms/Fouriers/Diffractions/Lasers (optics terms — fits "holographic space" [I]). "PLANETARY PROLETARIAT REVOLT" matches the Club-of-Rome theme. "Join the Sect of the Aggememnon" (help unit `whazzat`) — unexplained. This v3.6 listing has 24 slots (4×6), not 32.
- Unresolved: Iowa (source, GitHub profile "Shenandoah, IA") vs Wikipedia's Urbana-Champaign.

## Dear / Bitzer
Dear's book text not accessible. platohistory.org hosts the PLATO@50 Games Panel (2010) and the 1973 notes file ("be sure there are at least 28 empty words in block a"). CHM oral history of Bitzer (July 2022) — no transcript reachable.
