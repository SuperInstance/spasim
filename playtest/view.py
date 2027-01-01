#!/usr/bin/env python3
"""Print the last (or Nth) frame of a `spasim play --ansi` session, ANSI stripped. Usage: view.py [n] < transcript"""
import re, sys
txt = sys.stdin.read()
frames = [f for f in txt.split("> ") if "SPASIM" in f]
n = int(sys.argv[1]) if len(sys.argv) > 1 else -2
print(re.sub(r"\x1b\[[0-9;]*m", "", frames[n]))
