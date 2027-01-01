# Reverse engineering `=spasim=` (xspasim, v3.6, © 1976)

Source: `xspasim` in [jabowery/spasim](https://github.com/jabowery/spasim), a 22 Dec 2022
line-printer listing from the Cyber1 PLATO system (NOS 2.8.7), 2,462 lines of TUTOR plus a
`list common` dump. Line numbers below are the listing's own (column 6–9).

Confidence labels: **[S]** read directly from the listing; **[V]** verified in Sherwood,
*The TUTOR Language* (1977); **[R]** resolution of an inconsistency, explained.

## 0. Reading the listing

The file is pure ASCII. TUTOR's special characters print as a stand-in glyph on the line
with a marker glyph on the next line in the same column:

| prints as | marker | TUTOR | meaning | uses |
|---|---|---|---|---|
| `-` | `<` | ← | assignment | 440 |
| `\` | `/` | × | multiplication | 219 |
| `.` | `p` | π | 3.14159… | 35 |
| `.` | `o` | ° | degrees | |
| `_` | `<` / `>` | ≤ / ≥ | | |
| `/` | `=` | ≠ | | |
| `<` `>` | `(` `)` | « » | embedded `show` | |
| `^` | `v` | ↕ | `writec` delimiter | |

`research/derender.py` folds these back into readable source. Two facts make the rest
legible: **logical values are −1 (true) and 0 (false)**, so `branch v, t_neg, t_zero, t_pos…`
takes the *first* tag when `v` is negative **[V]**; and **`.` in the listing is π, not
"undefined"** — an empty slot has `xoc(sno)←π`, found again with `find π,xoc(type×6),6,sno`
(line 166); the common dump shows `3.142e0` in every empty slot **[S]**.

Exponentiation is a superscript rendered `&` (`10&8`); `$diff$` is bitwise XOR, used as a
toggle (`shodata←shodata$diff$1`, line 303); `define` is textual macro substitution;
`segment` packs sub-word integers — `segment,flags=n61,1` is ten one-bit flags in one word
(lines 35–44).

## 1. Identity

Title screen (lines 1624–1642): "S P A S I M / AN INVESTIGATION OF HOLOGRAPHIC SPACE /
VERSION 3.6 / (c) 1976 / By Jim Bowery / Data Structure Assistance: Todd Little / Help
Lesson By Steve Lionel / spasim is being overhauled". Operators (lines 228–232):
bowery/iowa, steve/cornell, t little/research, armstrong & dave/pcp, dave fulle/uimc.

Wikipedia: 32 players, four teams of eight, released March 1974; v2 (July 1974, with Frank
Canzolino) added the strategy/resource layer; maintained by Steve Lionel. **This listing has
24 slots, four teams of six** — the "overhaul" in progress. Bowery (2013): "the major theme
of the game was the acquisition of nonterrestrial resources to keep the planet's population
from going into revolt over terrestrial limits to growth" — a Club-of-Rome mock-up.

## 2. The universe

| constant | value | line |
|---|---|---|
| teams | Aggstroms, Fouriers, Diffractions, Lasers (`writec i1,,Aggstroms,Fouriers,Diffractions,Lasers`) | 323 |
| slots per team | 6 (`find .,xoc(type×6),6,sno`) | 166 |
| objects per slot | ship `xoc(sno)`, base `xoc(sno+24)`, torpedo `xoc(sno+48)` | 62–64, 257 |
| sizes | `pls=10000, basz=50, spsz=2, tpsz=1` | 13 |
| coordinate range | ±10^5 (`randu wx1,10&5×2; wx1←wx1−10&5`) | 216–217 |
| planet placement | ±5×10^5 per axis | 406–408 |
| neutral planet | planet 4 at 1000× planet 1 | 411–413 |
| energy at sign-on | `ae(sno)←ae(sno+24)←10^8` | 196 |
| shields at sign-on | `fld←fld(sno+24)←10^7` | 198 |
| health | `dam(sno)←100`, `dam(sno+24)←10000` | 200–201 |
| population | `ppop←10^7`, `psol←pskil←.3` | 399–401 |
| clock | ticks; `conden←clock+60×minutes` ⇒ **1 tick = 1 s** | 1013 |
| screen | `gorigin 256,336`, `bounds −255,−176,255,173`, `scalex 5`, `scaley 3.5` | 118–121 |

### Common block layout (`define ship`, lines 12–111; zero-based = vc-index − 1)

| region | define | first word | length | meaning |
|---|---|---|---|---|
| xoc/yoc/zoc | `vc(i+1)/(i+73)/(i+145)` | 2 / 74 / 146 | 72 | coordinates; π = empty |
| snt/cst | `vc(i+217)/(i+241)` | 218 / 242 | 24 | sin/cos θ of each **ship** ("trigs of all 24") |
| snr/csr | `vc(i+265)/(i+289)` | 266 / 290 | 24 | sin(90−ρ)=cos ρ, cos(90−ρ)=sin ρ |
| ae | `vc(i+313)` | 314 | 72 | anti-entropy (energy); −1 = destroyed |
| mat/dam/skil/fld | `vc(i+385)/(i+433)/(i+481)/(i+529)` | 386 / 434 / 482 / 530 | 48 | material, health, skill, shields (ship+base) |
| nam/pnam | `nc(i+577)/(2i+601)` | | 24/48 | names, character-coded |
| tdis | `vc(i+721)` | 722 | 24 | torpedo limit |
| pox/poy/poz | `vc(i+745)/(i+750)/(i+755)` | 746 / 751 / 756 | 5 | planets (4 = neutral) |
| psol/pae | `vc(i+760)/(i+764)` | 761 / 765 | 4 | standard of living, energy reserve |
| pmat | `vc(i+768)` | 769 | 5 | raw material |
| ppop | `vc(i+773)` | 774 | 4 | population |
| pskil | `vc(i+777)` | 778 | 4 | man-skill |
| meshes | `ts=vc782` | 782 | 597 | 15- and 20-vertex ships, 4×24 bases, 24 planet, 4 torpedo |
| messages | `mess(i)=nc(i×6+tl+2)` | ~1381 | 60 chars | 4 team + all + system |
| id/nextb/warn/all | `nc1423…nc1432` | | | ids, warnings, alliance matrix |
| time/revolt | `vc(i+1440)` / `nc(i+1450)` | 1440 / 1450 | 4 | last economy tick; revolt-until |
| bstat/conden | `nc1499` / `vc1500` | 1499 / 1500 | 1 | backout status; condense-at |

The block is 1,932 words (`common spasim,duh,1932,checkpt`) but only the first 1,500 are
mapped per student (`comload nc1,1,1500`) **[S]** — exactly the window TUTOR provides **[V]**.
Private state lives in each student's `v1..v150`: `sno=n1, type=n2, isave=n3`, the view
`ox..cz`, the targets `finro/fthta`, per-kind `warp/accel/r` (3 each) and the flag word.

## 3. The game loop (`pray`, lines 234–312)

Every player's process runs the same loop against the shared block:

```
wait for the universe not to be condensing           (155)
move            for my ship, base, torpedo            (246 → 415)
setup           derive the camera from my object      (247 → 484/472)
screen          draw the frame                         (248)
teams           phasor hits on whatever is in view     (249 → 510)
planets         economy, revolt                        (250 → 1270)
matt            my base beams material to its planet   (251 → 1294)
phasor←0        one shot per keypress                  (260)
pause 10        wait up to 10 s for a key              (266)
```

There is no `reserve common` anywhere: each player writes only to their own slot's range and
cross-player reads are single statements, which TUTOR makes atomic **[S][V]**. After five
minutes of activity a player runs `backgnd` — lower scheduling priority (237–238).

## 4. Motion (`move`, `movmore`, lines 415–471)

For each kind k ∈ {ship, base, torpedo} that exists:

```
warp(k) ← max(warp(k) + accel(k), 0)            (454)
r(k)    ← 10^(warp(k)/ty)                       (455)   ty = 1 ship, 10 base, 2 torpedo   (444)
ae      ← ae − tz·10^4·|accel(k)|               (457)   tz = .1 ship, 10 base, 1 torpedo    (443)
if ae < 0: destroy                              (458 `branch ae,x,1mv`)
if controlled: ro,thta ← turn toward finro,fthta by wr = (π/2)/(r+1)   (259, 421–424; skipped when ae<1, line 420)
publish sines/cosines to the ship's snt..csr    (429–437)
x ← x + crot·ctht·r ;  y ← y + crot·stht·r ;  z ← z + srot·r          (462–464)
```

Heading is spherical: `crot = cos(90−ρ) = sin ρ`, `srot = sin(90−ρ) = cos ρ`, so the step is
along `(sin ρ cos θ, sin ρ sin θ, cos ρ)`. Because `wr` shrinks as `r` grows, **a ship at high
warp cannot turn** — an emergent rule the port pins with a test. `magwarp` mode sets the view
distance to `√r·magdir` (456).

## 5. Combat

**Phasor** (`shoot` 1546–1552, `teams` 510–580). Ship or base only. Pressing `s` spends
`ppow` (or the remaining energy) and arms `phasor` for one tick. In `teams`, for every live
object: skip allies (`allied = ally(myteam, theirteam)`, 512); require `wr ≥ vr`, i.e. the
object lies inside the view cone whose cosine is `vr = dist/√(25+dist²)` (204, 526); require
the lateral offset `√(1−wr²)·range` within the beam, `(1−wr·wr)·wx1² ≤ (pd − basz)²` (529).
Hit energy `i6 = ppow/(ln(|range|+1) + pd^1.7)` (533). Shields absorb; if `i6 > fld` the
overshoot fraction `i5 = 100·(i6−fld)/i6` goes to health as `dam ← dam − (100+i5)/10`
(540–544); health ≤ 0 ⇒ destroyed (546–549, "SHIP DESTROYED" 1447). Messages: "power=N unit
hit on shields" (558), "Shields Down" (538), "HIT" (531). **[R]** the listing subtracts the
base size from the beam; the port adds the target's size, so bigger targets are easier to hit.

**Photon torpedo** (`photset` 1553, `phot` 1467, `deton` 1486). Set the torpedo's energy
(`ae(sno+48)←wr`), launch (`ae(src) −= ae(torp)`, position at the launcher, inherit warp,
`contorp←1` — **you ride the torpedo**), then detonate: for all 48 ships and bases,
`fld ← fld − ae(torp)·exp(−d²/(ae(torp)+1))`; any object whose shields go negative is
destroyed. **There is no alliance test**: with 10^8 of energy the kill radius is ≈15,000
units and it takes out your own base and ship. **[R]** the listing then adds `fld/1000` to
health; the port treats negative shields as destruction, which is its evident intent.

**Shields** (`setf` 957): move energy between `ae` and `fld`; refused if `ae+fld < wr`.
**Repair** (`rep` 841): ship or base, never a torpedo; energy buys health with diminishing
random increments until `dam = 100·10^(2·i2)` (100 / 10000) — "DONE!" (865) or "Out Of
Energy!" (869). **[R]** one call = one repair tick.

## 6. Economy

**Loading** (`load` 1172–1248): within `pls/4 = 2500` of a planet. Material: at most
`ae/(10·isave+10)` at a cost of `wr/(10·isave+10)` energy; energy: `pae·exp(−(d²/(ae·skil+1))²)`
available, same overhead. The neutral planet (index 4) gives **all** of its material at once
(`neu` 1215) and regenerates `10^8` per tick (1293). "Not within range" (1180).

**Base → planet** (`matt` 1294): a base transfers `mat·exp(−(d²/(ae·skil+1))²)` of material
to its team's planet each tick — effectively everything within ~5,000 units, nothing beyond
~20,000 — and `ae ← ae·skil`.

**Planets** (`planets` 1270–1293), every [`PLANET_PERIOD` = 20 **R**] ticks per planet:
```
pmat ← pmat + 1000/elapsed + 1000                 (1277)
pae  ← pae + pmat·pskil/3 ;  pmat ← 0             (1279–1280)
pskil← 1 − exp(−psol·ppop/pae)                    (1286)
ppop ← ppop + ((psol + pskil(type))/2 − .5)·ppop  (1287)
psol ← 1 − exp(−(pae/ppop)²)                      (1288)
if (wr/3) > psol:  revolt ← clock + 60/wr         (1289)   wr = π/2 ⇒ revolt below 52 % living standard
   in revolt: ppop ← ppop/(psol + (1−psol)/1.1)   (1291)
```
"PLANETARY PROLETARIAT REVOLT" (1386). **[R]** the gate is "exactly 2 ticks" at 1273 and
"more than 20" at 1276; 20 makes the arithmetic sensible. The division `psol·ppop/pae` is
unguarded in the original (TUTOR yields `.` on 0/0); the port clamps `pae ≥ 1`.

**Transport** (`trans` 1098): send `m` or `e` to another object; energy cost
`(d²/10^6)·amount + amount`. **Leaving** (`wrapup` 1430): objects vanish; their energy,
shields and material return to the team planet.

## 7. The command set

Dispatch: `keytype c,x,w,d,a,e,c,z,q,m,M,A,O,T,E,I,U,t,h,g,p,l,r,D,P,f,i,s,S,C,j,B,v,W,-,-,+`
(268) then `do c-8,x,mag,allmess,abso,x,sethta,setro,sys,unset,trans,shelp,setgoal,phot,
load,rep,x,photset,setf,mess,shoot,setphas,cursor,jump,bullseye,range,x` (299–300). TUTOR's
`keytype` yields −1 for an unlisted key, which `branch c,1ag,x` sends back to the pause.

| key | unit | lines | port `Action` |
|---|---|---|---|
| x / w | `finro ← finro ± wr` | 289–296 | `Roll{delta}` |
| d / a | `fthta ← fthta ± wr` | | `Pitch{delta}` |
| A / O | `abso` / onboard | 1050, 305 | `AbsoluteView` |
| T / E | `sethta` / `setro` | 925, 935 | `SetHeading` |
| U | `unset` | 900 | `Unset` |
| − = + | `accel(i2) ← c−34` | 309 | `Accelerate{level}` |
| j | `jump` → `contj` | 903 | `Jump{to}` |
| C | `cursor` (arrow keys, NEXT1) | 761 | `AimAt` |
| m / W | `mag` / magwarp toggle | 980, 307 | `Magnify`, `ToggleMagWarp` |
| s / S | `shoot` / `setphas` | 1546, 1561 | `Fire`, `SetPhasor` |
| p / P / help1 | `phot` / `photset` / `deton` | 1467, 1553, 1486 | `LaunchTorpedo`, `SetTorpedo`, `Detonate` |
| f | `setf` | 957 | `SetShields` |
| r | `rep` | 841 | `Repair` |
| l | `load` | 1172 | `Load` |
| t / h | `trans` / `setgoal` | 1098, 1139 | `Transport`, `SetGoal` |
| i / M / U(op) | `mess` / `allmess` / `sys` | 801, 817, 827 | `Message` |
| D / v | `coord`,`pinfo` / `range` | 332, 1393, 1250 | `ToggleData`, `Range` |
| g | `doggy` → `jumpout dogfight` | 954 | `Leave` |
| op | `backout` | 1001 | `Backout{minutes}` |

## 8. Display

`setup`/`setup1` (484–483): eye at the controlled object; view point `magdir·5` ahead along
the heading; view direction `c`; `rs3 = 1/√(1−cz²)`; `dirflg = 1+2·((ro<0∧ro>−180)∨ro>180)`.
`create` (613–713): `k = dist/(t·c)`; screen `x = ((ox+k·tx−vpx)·cy − (oy+k·ty−vpy)·cx)·rs3`,
`y = (oz+k·tz−vpz)·rs3·dirflg`; dot radius `60·[dist·size/range]−1`. Objects closer than the
view point (`wx1<0`) are not drawn. Vertex rotation `prx←wx1·cth−pry·sth; prz←prx·sro+prz·cro…`
(636–639). Four ship meshes (15 or 20 vertices), one 24-vertex polyhedron for bases and
planets (`1plb`), a 4-vertex torpedo. The dump prints 152 of the 612 mesh words in display
mode; the port reconstructs those from the shapes' symmetry and the `gdraw` edge lists.

Console (1301–1391): MAG, "SHIP/BASE/TORP", "ENEMY CLOSING ON BASE" warnings, θ/ρ/x/y/z to
goal, energy/raw mat/shield/repair/skill per object, and a `rotate`d compass. `bye` (714)
draws a planet in random dots and "Welcome...".

## 9. What the listing cannot tell us

* The exact `nc` character packing and the message stride (`mess(i)=nc(i×6+tl+2)`).
* The original 32-slot keymap (this is the 24-slot overhaul); the duplicate `c` in the
  `keytype` list is probably two PLATO keys that render alike.
* Whether lines 449–452 (random damage from motion) were live.
* Dear's book and the Bitzer oral history were not reachable from the research sandbox.
