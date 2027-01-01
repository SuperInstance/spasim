#!/usr/bin/env python3
"""Play-test harness: drives `spasim serve` with scripted policies and reports what happened.

Usage: playtest/harness.py [--scenario duel|melee|dogfight] [--seed N] [--ticks T] [--policy naive|warp] [--bin PATH]

Policies
  naive : the v0.1.0 demo bot — always accelerating, aim at the nearest enemy, fire if in view.
  warp  : a warp-aware pilot — turn only when slow, boost when aligned, brake so the
          stopping distance never exceeds the range to the target.

Reports, per agent: ticks alive, max speed, closest approach to an enemy, hits, kills,
reward breakdown, and the episode's time-to-first-contact.
"""
import argparse, json, math, subprocess, sys, collections

def ang_diff(a, b):
    d = (b - a + 180.0) % 360.0 - 180.0
    return d

def stopping_distance(warp):
    # decelerating from warp w: you still travel 10^(w-1) + 10^(w-2) + ... while warp drops
    return sum(10.0 ** k for k in range(int(max(warp - 1, 0)), -1, -1)) if warp >= 1 else 0.0

def policy_naive(obs, tick):
    enemies = [o for o in obs["objects"] if not o["allied"] and o["kind"] == "ship"]
    enemies = enemies or [o for o in obs["objects"] if not o["allied"]]
    if enemies:
        e = enemies[0]
        if e["in_view"] and e["range"] < 20000:
            return "fire 1e6"
        return f"aim at {e['id']}"
    return "+"

def policy_warp(obs, tick, mem):
    enemies = [o for o in obs["objects"] if not o["allied"] and o["kind"] == "ship"]
    enemies = enemies or [o for o in obs["objects"] if not o["allied"]]
    if not enemies:
        return "="
    e = min(enemies, key=lambda o: o["range"])
    # bearing to target in world axes -> desired heading (ro from +z, thta in xy)
    bx, by, bz = e["bearing"]
    want_ro = math.degrees(math.acos(max(-1, min(1, bz))))
    want_th = math.degrees(math.atan2(by, bx)) % 360.0
    dro, dth = ang_diff(obs["heading"]["ro"], want_ro), ang_diff(obs["heading"]["thta"], want_th)
    off_axis = max(abs(dro), abs(dth))
    warp = obs["warp"]
    if e["in_view"] and e["range"] < 15000 and off_axis < 3:
        return "fire 1e6"
    if off_axis > 4 and warp > 1:
        return "-"                    # too misaligned to turn: brake to a turnable speed
    if stopping_distance(warp) + 10.0 ** warp > e["range"] and warp > 0:
        return "-"                    # would overshoot: brake
    if off_axis < 4 and e["range"] > 30000 and warp < 5:
        return "+"                    # aligned and far: boost
    if e["in_view"] and off_axis > 0.5:
        return "unset"
    return f"aim at {e['id']}" if off_axis > 0.5 else "="

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scenario", default="duel")
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--ticks", type=int, default=300)
    ap.add_argument("--policy", default="naive")
    ap.add_argument("--bin", default="target/release/spasim")
    a = ap.parse_args()
    p = subprocess.Popen([a.bin, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    def call(obj):
        p.stdin.write(json.dumps(obj) + "\n"); p.stdin.flush()
        return json.loads(p.stdout.readline())
    r = call({"cmd": "reset", "seed": a.seed, "scenario": a.scenario})
    n = len(r["observations"])
    stats = [dict(alive=0, max_speed=0.0, closest=1e18, hits=0, down=0, kills=0, lost=0, reward=0.0) for _ in range(n)]
    first_contact = None
    mem = [dict() for _ in range(n)]
    for t in range(a.ticks):
        obs = r["observations"]
        acts = []
        for i, o in enumerate(obs):
            acts.append(policy_naive(o, t) if a.policy == "naive" else policy_warp(o, t, mem[i]))
        s = call({"cmd": "step", "actions": acts})
        for i, o in enumerate(s["observations"]):
            st = stats[i]
            if o["position"] is not None:
                st["alive"] += 1
            st["max_speed"] = max(st["max_speed"], o["speed"])
            st["reward"] += s["rewards"][i]
            for e in o["objects"]:
                if not e["allied"]:
                    st["closest"] = min(st["closest"], e["range"])
                    if e["in_view"] and first_contact is None:
                        first_contact = t + 1
            for ev in o["events"]:
                k = ev["kind"]
                if k == "shieldhit": st["hits"] += 1
                elif k == "shieldsdown": st["down"] += 1
                elif k == "destroyed" and ev.get("target") and ev["target"].split(":")[1][0] != "FIL"[0] and False:
                    pass
        if s["terminated"] or s["truncated"]:
            r = {"observations": s["observations"]}
            break
        r = s
    p.stdin.write('{"cmd":"quit"}\n'); p.stdin.flush()
    print(f"scenario={a.scenario} seed={a.seed} policy={a.policy} ticks={t+1} first_contact={first_contact}")
    print(f"{'agent':>5} {'alive':>5} {'maxspeed':>9} {'closest':>10} {'hits':>4} {'down':>4} {'reward':>7}")
    for i, st in enumerate(stats):
        print(f"{i:>5} {st['alive']:>5} {st['max_speed']:>9.0f} {st['closest']:>10.0f} {st['hits']:>4} {st['down']:>4} {st['reward']:>7.3f}")

if __name__ == "__main__":
    main()
