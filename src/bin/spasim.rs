//! The `spasim` command line.
//!
//! ```text
//! spasim layout                         print the common/student block schema
//! spasim play  [--scenario S] [--seed N] [--width W --height H]
//!                                       interactive: type commands, see the view
//! spasim arena [--scenario S] [--seed N] [--ticks T] [--render]
//!                                       headless bot match, prints returns
//! spasim serve                          agent protocol on stdin/stdout
//! spasim embed  [--scenario S] [--seed N]
//!                                       feature vectors for every agent, JSON lines
//! spasim reflex [phrase …]              teach SPASIM's vocabulary, match phrases
//! ```

use std::io::{self, BufRead, Write};

use spasim::commands::{self, Action};
use spasim::env::{EnvConfig, Environment, Scenario};
use spasim::model::{Kind, SLOTS_PER_TEAM};
use spasim::reflex::{MatchType, ReflexStore};

struct Opts {
    scenario: Scenario,
    seed: u64,
    ticks: u64,
    width: usize,
    height: usize,
    render: bool,
    ansi: bool,
    policy: String,
    seeds: u64,
    rest: Vec<String>,
}

fn parse_opts(args: &[String]) -> Opts {
    let mut o = Opts {
        scenario: Scenario::Melee,
        seed: 0,
        ticks: 300,
        width: 80,
        height: 28,
        render: false,
        ansi: false,
        policy: "warp".into(),
        seeds: 5,
        rest: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let mut next = |name: &str| -> Option<String> {
            if a == name {
                i += 1;
                args.get(i).cloned()
            } else {
                a.strip_prefix(name)
                    .and_then(|v| v.strip_prefix('='))
                    .map(str::to_string)
            }
        };
        if let Some(v) = next("--scenario") {
            o.scenario = Scenario::parse(&v).unwrap_or(o.scenario);
        } else if let Some(v) = next("--seed") {
            o.seed = v.parse().unwrap_or(o.seed);
        } else if let Some(v) = next("--ticks") {
            o.ticks = v.parse().unwrap_or(o.ticks);
        } else if let Some(v) = next("--width") {
            o.width = v.parse().unwrap_or(o.width);
        } else if let Some(v) = next("--height") {
            o.height = v.parse().unwrap_or(o.height);
        } else if a == "--render" {
            o.render = true;
        } else if a == "--ansi" {
            o.ansi = true;
        } else if let Some(v) = next("--policy") {
            o.policy = v;
        } else if let Some(v) = next("--seeds") {
            o.seeds = v.parse().unwrap_or(o.seeds);
        } else {
            o.rest.push(args[i].clone());
        }
        i += 1;
    }
    o
}

fn config(o: &Opts) -> EnvConfig {
    EnvConfig {
        scenario: o.scenario,
        seed: o.seed,
        max_ticks: o.ticks,
        ..EnvConfig::default()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let o = parse_opts(&args[1.min(args.len())..]);
    let code = match cmd {
        "layout" => layout(),
        "play" => play(&o),
        "arena" => arena(&o),
        "serve" => serve(),
        "embed" => embed(&o),
        "reflex" => reflex(&o),
        "episode" => episode(&o),
        "bench" => bench(&o),
        "lab" => lab(&o),
        _ => {
            eprintln!(
                "{}",
                include_str!("../../README.md")
                    .lines()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            eprintln!("usage: spasim layout | play | arena | episode | bench | serve | embed | reflex | lab [ladder|roundrobin|learn]  [--scenario duel|melee|dogfight|full|economy] [--seed N] [--ticks T] [--seeds N] [--render] [--ansi] [--policy warp|naive|torp]");
            0
        }
    };
    std::process::exit(code);
}

fn layout() -> i32 {
    print!("{}", spasim::words::layout());
    0
}

/// Distance still covered while decelerating from `warp` to 0 (10^k per tick, k < warp).
fn stopping_distance(warp: f64) -> f64 {
    (0..warp.max(0.0) as u64)
        .map(|k| 10f64.powi(k as i32))
        .sum()
}

/// The v0.1.0 demo pilot: always accelerating, aiming at the nearest enemy. Kept so the
/// arena can show how badly it does (play-test F1).
fn bot_naive(env: &Environment, i: usize) -> Action {
    let obs = env.observe();
    let o = &obs[i];
    if let Some(enemy) = o
        .seen
        .iter()
        .find(|s| !s.allied && s.object.kind == Kind::Ship)
    {
        if enemy.in_view && enemy.range < 20_000.0 {
            return Action::Fire { power: Some(1e6) };
        }
        return Action::AimAt {
            target: enemy.object,
        };
    }
    Action::Accelerate {
        kind: None,
        level: 1,
    }
}

/// The v0.2.0 pilot: a warp controller. Turn only when slow enough to turn (wr = 90/(r+1)),
/// boost when aligned and far, brake so the stopping distance never exceeds the range,
/// and engage with a needle beam — a wide beam cannot break a ship's shields at all.
fn bot_warp(env: &Environment, i: usize) -> Action {
    let obs = env.observe();
    let o = &obs[i];
    let Some(enemy) = o
        .seen
        .iter()
        .filter(|s| !s.allied)
        .min_by(|a, b| a.range.total_cmp(&b.range))
    else {
        return Action::Accelerate {
            kind: None,
            level: 0,
        };
    };
    if o.phasor != (1.0e7, 1.0) {
        // Arm once: 10^7 per shot through a 1-unit beam, the only setting that can strip 10^7 of shield.
        return Action::SetPhasor {
            power: 1.0e7,
            diameter: 1.0,
        };
    }
    let range = enemy.range;
    let warp = o.motion.0;
    let have = spasim::math3::Heading {
        ro: o.heading.0,
        thta: o.heading.1,
    }
    .forward();
    let want = enemy.bearing;
    // Proper angle between two unit vectors: atan2(|cross|, dot) — never NaN (play-test F7).
    let off_axis = want.cross(have).norm().atan2(want.dot(have)).to_degrees();
    // The phasor resolves after movement in the same tick (`move` then `teams`), so a shot
    // fired at speed lands where the target was. Fight only at warp ≤ 1, with accel at 0.
    if range < 15_000.0 && (warp > 1.0 || o.motion.2 != 0.0) {
        return Action::Accelerate {
            kind: None,
            level: if warp > 1.0 { -1 } else { 0 },
        };
    }
    if enemy.in_beam && range < 15_000.0 && off_axis < 3.0 && warp <= 1.0 {
        return Action::Fire { power: None };
    }
    if off_axis > 4.0 && warp > 1.0 {
        return Action::Accelerate {
            kind: None,
            level: -1,
        };
    }
    // Two ships closing on each other close at twice your speed, so budget for both.
    if warp > 0.0
        && 2.0 * (stopping_distance(warp) + 10f64.powi(warp as i32)) > (range - 12_000.0).max(0.0)
    {
        return Action::Accelerate {
            kind: None,
            level: -1,
        };
    }
    if off_axis < 4.0 && range > 12_000.0 && warp < 5.0 {
        return Action::Accelerate {
            kind: None,
            level: 1,
        };
    }
    if off_axis > 0.5 {
        return Action::AimAt {
            target: enemy.object,
        };
    }
    Action::Accelerate {
        kind: None,
        level: 0,
    }
}

/// The v0.4.0 torpedo pilot: closes to the blast radius with the same warp controller,
/// then launches a 10^8 torpedo and rides it in. Everything within ~15,000 units dies —
/// the enemy, their base, your ship, your base. A strategy with a different fingerprint.
fn bot_torp(env: &Environment, i: usize) -> Action {
    let obs = env.observe();
    let o = &obs[i];
    let riding = o.controlled.kind == Kind::Torp;
    let nearest = o
        .seen
        .iter()
        .filter(|s| !s.allied)
        .min_by(|a, b| a.range.total_cmp(&b.range));
    let Some(enemy) = nearest else {
        return Action::Accelerate {
            kind: None,
            level: 0,
        };
    };
    if riding {
        return if enemy.range < 14_000.0 {
            Action::Detonate
        } else {
            Action::Accelerate {
                kind: None,
                level: 0,
            }
        };
    }
    // A torpedo is paid for from the launcher's energy (`ae(src) ← ae(src) − ae(torp)`), and
    // maneuvering has already spent some — a full 10^8 shot is refused "Out Of Energy!".
    // Budget 9×10^7: still a ~14,000-unit blast, and affordable after a long approach.
    if !o.torpedo.1 && o.torpedo.0 != 9.0e7 {
        return Action::SetTorpedo { energy: 9.0e7 };
    }
    if enemy.range < 13_000.0 && o.motion.0 <= 1.0 {
        return Action::LaunchTorpedo;
    }
    bot_warp(env, i)
}

fn bot(env: &Environment, i: usize, policy: &str) -> Action {
    match policy {
        "naive" => bot_naive(env, i),
        "torp" => bot_torp(env, i),
        _ => bot_warp(env, i),
    }
}

/// Run many seeds headless and compare strategies: the numbers a training run needs.
fn bench(o: &Opts) -> i32 {
    let seeds: Vec<u64> = (1..=o.seeds.max(1)).collect();
    let scenarios = [Scenario::Dogfight, Scenario::Duel];
    let policies = ["naive", "warp", "torp"];
    println!("| scenario | policy | seeds | closest approach | shield hits | shields down | destroyed | episodes ended | max speed |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for sc in scenarios {
        for pol in policies {
            let (mut closest, mut hits, mut down, mut dead, mut ended, mut speed) =
                (0.0, 0u64, 0u64, 0u64, 0u64, 0.0);
            let n = seeds.len() as f64;
            for &seed in &seeds {
                let mut env = Environment::new(EnvConfig {
                    scenario: sc,
                    seed,
                    max_ticks: 400,
                    ..EnvConfig::default()
                });
                let mut done = false;
                while env.tick() < 400 && !done {
                    let actions: Vec<Option<Action>> = (0..env.agents.len())
                        .map(|i| Some(bot(&env, i, pol)))
                        .collect();
                    let step = env.step(&actions);
                    done = step.terminated;
                }
                let m = env.metrics();
                closest += m.closest_approach;
                hits += m.shield_hits;
                down += m.shields_down;
                dead += m.destroyed;
                speed += m.max_speed;
                ended += done as u64;
            }
            println!(
                "| {:?} | {} | {} | {:.0} | {:.1} | {:.1} | {:.1} | {} | {:.0} |",
                sc,
                pol,
                seeds.len(),
                closest / n,
                hits as f64 / n,
                down as f64 / n,
                dead as f64 / n,
                ended,
                speed / n
            );
        }
    }
    0
}

fn view(env: &Environment, slot: usize, o: &Opts) -> String {
    if o.ansi {
        spasim::render::render_ansi(env.universe(), slot, o.width, o.height)
    } else {
        let mut s = spasim::render::render(env.universe(), slot, o.width, o.height).to_text();
        s.push_str(&spasim::render::console(env.universe(), slot, true));
        s
    }
}

fn arena(o: &Opts) -> i32 {
    let mut env = Environment::new(config(o));
    let names: Vec<String> = env
        .agents
        .iter()
        .map(|s| {
            env.universe()
                .agent(*s)
                .map(|a| format!("{}:{}", a.student.team() + 1, s % SLOTS_PER_TEAM + 1))
                .unwrap_or_default()
        })
        .collect();
    println!(
        "scenario {:?} seed {} agents {} policy {}",
        o.scenario,
        o.seed,
        env.agents.len(),
        o.policy
    );
    let mut t = 0;
    while t < o.ticks {
        let actions: Vec<Option<Action>> = (0..env.agents.len())
            .map(|i| Some(bot(&env, i, &o.policy)))
            .collect();
        let step = env.step(&actions);
        t += 1;
        if o.render && t % 10 == 0 {
            println!("--- tick {t} ---");
            print!(
                "{}",
                spasim::render::render(env.universe(), env.agents[0], o.width, o.height).to_text()
            );
            print!(
                "{}",
                spasim::render::console(env.universe(), env.agents[0], true)
            );
        }
        for e in step
            .observations
            .iter()
            .flat_map(|o| o.events.iter())
            .filter(|e| e.kind == spasim::sim::EventKind::Destroyed)
        {
            println!("tick {t}: {}", e.text);
        }
        if step.terminated || step.truncated {
            println!(
                "tick {t}: {}",
                if step.terminated {
                    "terminated"
                } else {
                    "truncated"
                }
            );
            break;
        }
    }
    println!("returns:");
    for (n, r) in names.iter().zip(&env.returns) {
        println!("  {n:<6} {r:.3}");
    }
    let m = env.metrics();
    println!("metrics: first_beam_tick={:?} closest_approach={:.0} shield_hits={} shields_down={} destroyed={} max_speed={:.0}",
        m.first_beam_tick, m.closest_approach, m.shield_hits, m.shields_down, m.destroyed, m.max_speed);
    println!("living teams: {:?}", env.universe().living_teams());
    println!("fingerprint: {:016x}", env.fingerprint());
    0
}

/// The lab: round-robin of policies, discovery and reaction tables, and a learning run.
fn lab(o: &Opts) -> i32 {
    use spasim::lab::*;
    let what = o.rest.first().map(String::as_str).unwrap_or("roundrobin");
    match what {
        "ladder" => {
            println!("distance  ladder-warp  ticks  covered");
            for d in [
                1_000.0,
                10_000.0,
                30_000.0,
                100_000.0,
                400_000.0,
                2_000_000.0,
            ] {
                let w = warp_ladder(d);
                let covered = (1..=w).map(|k| 10f64.powi(k as i32)).sum::<f64>()
                    + stopping_distance(w as f64);
                println!("{d:>9.0}  {w:>11}  {:>5}  {covered:.0}", 2 * w);
            }
            println!(
                "torpedo 9e7 vs shields 1e7: blast radius {:.0}",
                blast_radius(9.0e7, 1.0e7)
            );
            0
        }
        "learn" => {
            let gens: u32 = std::env::var("SPASIM_GENS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(200);
            let mut curve = Vec::new();
            let best = evolve(
                11,
                gens,
                12,
                &[1, 2, 3, 4],
                PilotParams {
                    brake_factor: 2.0,
                    max_warp: 5.0,
                    shield_floor: 0.0,
                    torp_budget: 0.0,
                    ..PilotParams::WARP
                },
                PilotParams::NEEDLE,
                std::env::var("SPASIM_NOTORP").is_err(),
                &mut |g| curve.push(g),
            );
            println!("generation  best  median  engage  brake  maxwarp  beam  power  shieldfloor  torp  ladder  intercept  reserve");
            for g in &curve {
                let p = g.params;
                println!("{:>10}  {:>5.2}  {:>6.2}  {:>6.0}  {:>5.2}  {:>7.0}  {:>4.0}  {:>5.1e}  {:>11.2}  {:>4.1e}  {:<6}  {:<9}  {:<7}", g.gen, g.best, g.median, p.engage_range, p.brake_factor, p.max_warp, p.beam, p.power, p.shield_floor, p.torp_budget, p.use_ladder, p.intercept, p.reserve);
            }
            println!("final: {:?}", best);
            // Decompose the final score against the opponent on one seed, so it is not taken on faith.
            let r = play(
                Scenario::Dogfight,
                1,
                300,
                &[
                    Assignment::Params(best),
                    Assignment::Params(PilotParams::NEEDLE),
                ],
            );
            for a in &r.agents {
                println!(
                    "  {:<8} reward {:+.2}  hits dealt {}  kills {}  deaths {}  ended tick {}",
                    a.policy, a.reward, a.hits_dealt, a.kills, a.deaths, r.ticks
                );
            }
            0
        }
        _ => {
            // Round-robin: every pilot flies against every pilot (dogfight, two agents) and all
            // four fly together in the melee (eight agents, two per team), over --seeds seeds.
            let pilots = [
                ("naive", Assignment::Naive),
                ("warp", Assignment::Params(PilotParams::WARP)),
                ("torp", Assignment::Params(PilotParams::TORP)),
                ("ladder", Assignment::Params(PilotParams::LADDER)),
                ("needle", Assignment::Params(PilotParams::NEEDLE)),
            ];
            let seeds = o.seeds.max(1);
            let mut duels = Vec::new();
            let mut melees = Vec::new();
            let mut far = Vec::new();
            for seed in 1..=seeds {
                for i in 0..pilots.len() {
                    for k in i..pilots.len() {
                        duels.push(play(
                            Scenario::Dogfight,
                            seed,
                            300,
                            &[pilots[i].1, pilots[k].1],
                        ));
                        far.push(play(Scenario::Duel, seed, 600, &[pilots[i].1, pilots[k].1]));
                    }
                }
                melees.push(play(
                    Scenario::Melee,
                    seed,
                    300,
                    &[
                        pilots[0].1,
                        pilots[0].1,
                        pilots[1].1,
                        pilots[1].1,
                        pilots[2].1,
                        pilots[2].1,
                        pilots[4].1,
                        pilots[4].1,
                    ],
                ));
            }
            let cell = |o: Option<(f64, usize)>| match o {
                Some((t, n)) => format!("{t:.0} ({n})"),
                None => "—".into(),
            };
            for (title, reports, ticks) in [
                (
                    "Dogfight (30,000 apart, face to face): every pilot against every pilot",
                    &duels,
                    300,
                ),
                (
                    "Duel (random spawn, up to 400,000 apart): every pilot against every pilot",
                    &far,
                    600,
                ),
                ("Melee: two of each pilot per team", &melees, 300),
            ] {
                println!("\n{title} — {} seeds, {ticks} ticks\n", seeds);
                println!("| pilot | flights | first enemy in beam: tick (flights) | first hit dealt | hits dealt | reacts to a hit | reaction latency | hit while unaware | in kill range: flights | kills | deaths | milestones ≥3 | mean reward |");
                println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
                for s in summarize(reports) {
                    println!("| {} | {} | {} | {} | {:.1} | {:.0}% | {:.1} | {:.0}% | {:.0}% | {:.2} | {:.2} | {:.0}% | {:+.2} |", s.name, s.flights, cell(s.first_beam), cell(s.first_hit), s.hits_dealt, 100.0 * s.react_rate, s.react_latency, 100.0 * s.unaware, 100.0 * s.first_beam.map_or(0.0, |x| x.1 as f64 / s.flights as f64), s.kills, s.deaths, 100.0 * s.discovery[3], s.reward);
                }
                if core::ptr::eq(reports, &duels) {
                    println!("\nMatchups (left pilot flew slot 0): reward, hits, kills, deaths — each side\n");
                    println!("| A | B | reward A | reward B | hits A | hits B | kills A | kills B | deaths A | deaths B | flights |");
                    println!("|---|---|---|---|---|---|---|---|---|---|---|");
                    for (a, b, ra, rb, ha, hb, ka, kb, da, db, n) in matchups(reports) {
                        println!("| {a} | {b} | {ra:+.2} | {rb:+.2} | {ha:.1} | {hb:.1} | {ka:.2} | {kb:.2} | {da:.2} | {db:.2} | {n} |");
                    }
                }
            }
            0
        }
    }
}

/// Export an episode as JSON lines — one object per tick with every agent's observation
/// and agent 0's view — for the web viewer and for regression.
fn episode(o: &Opts) -> i32 {
    let mut env = Environment::new(config(o));
    println!(
        "{{\"type\":\"meta\",\"scenario\":\"{:?}\",\"seed\":{},\"agents\":{},\"policy\":\"{}\"}}",
        o.scenario,
        o.seed,
        env.agents.len(),
        o.policy
    );
    let mut t = 0;
    while t < o.ticks {
        let actions: Vec<Option<Action>> = (0..env.agents.len())
            .map(|i| Some(bot(&env, i, &o.policy)))
            .collect();
        let step = env.step(&actions);
        t += 1;
        let obs: Vec<String> = step.observations.iter().map(|x| x.to_json()).collect();
        let view = if o.render {
            view(&env, env.agents[0], o)
        } else {
            String::new()
        };
        println!(
            "{{\"type\":\"tick\",\"tick\":{},\"rewards\":[{}],\"observations\":[{}],\"view\":{}}}",
            t,
            step.rewards
                .iter()
                .map(|r| format!("{r:.4}"))
                .collect::<Vec<_>>()
                .join(","),
            obs.join(","),
            spasim::observe::json_string(&view)
        );
        if step.terminated || step.truncated {
            println!(
                "{{\"type\":\"end\",\"tick\":{},\"terminated\":{},\"returns\":[{}]}}",
                t,
                step.terminated,
                env.returns
                    .iter()
                    .map(|r| format!("{r:.4}"))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            break;
        }
    }
    0
}

fn play(o: &Opts) -> i32 {
    let mut env = Environment::new(EnvConfig {
        max_ticks: u64::MAX,
        ..config(o)
    });
    let me = env.agents[0];
    println!("You are slot {me}. Type commands (help: 'help'), or 'quit'. Original single keys work too.");
    if o.ansi {
        let (o_, r) = (spasim::render::ansi::ORANGE, spasim::render::ansi::RESET);
        println!("{o_}+{r} accelerate  {o_}-{r} brake  {o_}={r} cruise  {o_}x{r}/{o_}w{r} roll  {o_}d{r}/{o_}a{r} pitch  {o_}s{r} fire  {o_}p{r} launch torpedo  {o_}r{r} repair");
    }
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let mut actions: Vec<Option<Action>> = vec![None; env.agents.len()];
    loop {
        print!("{}", view(&env, me, o));
        print!("> ");
        let _ = io::stdout().flush();
        let Some(line) = lines.next() else { break };
        let line = line.unwrap_or_default();
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "quit" {
            break;
        }
        match commands::parse_action(line) {
            Ok(a) => actions[0] = Some(a),
            Err(e) => {
                println!("{e}");
                continue;
            }
        }
        for (i, slot) in env.agents.iter().enumerate().skip(1) {
            let _ = slot;
            actions[i] = Some(bot(&env, i, &o.policy));
        }
        let step = env.step(&actions);
        for e in &step.observations[0].events {
            println!("  {}", e.text);
        }
        if !step.info[0].is_empty() {
            println!("  refused: {}", step.info[0]);
        }
        if step.terminated {
            println!("The universe is condensing. Goodbye.");
            break;
        }
    }
    0
}

fn serve() -> i32 {
    let stdin = io::stdin();
    let out = io::stdout();
    let mut out = out.lock();
    spasim::protocol::serve(
        |s| {
            let _ = writeln!(out, "{s}");
            let _ = out.flush();
        },
        stdin.lock().lines().map_while(Result::ok),
    );
    0
}

fn embed(o: &Opts) -> i32 {
    let env = Environment::new(config(o));
    for (i, obs) in env.observe().iter().enumerate() {
        let f: Vec<String> = obs.features().iter().map(|x| format!("{x:.4}")).collect();
        println!(
            "{{\"agent\":{i},\"dim\":{},\"features\":[{}]}}",
            f.len(),
            f.join(",")
        );
    }
    0
}

fn reflex(o: &Opts) -> i32 {
    let mut store = ReflexStore::with_spasim_commands();
    for (intent, action) in o.rest.iter().filter_map(|s| s.split_once(':')) {
        if let Ok(a) = commands::parse_action(action) {
            store.teach(intent, a);
        }
    }
    let phrases: Vec<String> = if o.rest.iter().any(|s| !s.contains(':')) {
        o.rest
            .iter()
            .filter(|s| !s.contains(':'))
            .cloned()
            .collect()
    } else {
        vec![
            "fire the phasor".into(),
            "do not fire the phasor".into(),
            "phasor the fire".into(),
            "make me a sandwich".into(),
            "raise the shields".into(),
            "lower the shields".into(),
        ]
    };
    println!("{:<28} {:<8} {:>5}  outcome", "request", "match", "sim");
    for p in phrases {
        let m = store.match_input(&p);
        let outcome = m
            .action
            .as_ref()
            .map(|_| "RUN".to_string())
            .or_else(|| m.held.clone())
            .unwrap_or_else(|| "novel → parse with the grammar".into());
        println!(
            "{:<28} {:<8} {:.3}  {}",
            p, m.match_type, m.similarity, outcome
        );
    }
    let _ = MatchType::Exact;
    0
}
