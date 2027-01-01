#!/usr/bin/env python3
"""De-render the CDC line-printer output of =xspasim= into readable TUTOR.

The PLATO listing prints TUTOR's special characters as ASCII stand-ins and
emits a "marker" line underneath each affected line.  The marker sits in the
column of the character it describes:

    '-'  with '<' below   ->  '←'  (assignment arrow)
    '_'  with '<' below   ->  '≤'
    '\\' with '/' below   ->  '×'  (multiplication)
    '.'  with 'p' below   ->  'π'
    '<'  with '>' below   ->  '≥'

Usage: derender.py <xspasim> <out.tsv>
"""
import sys

ASSIGN, LE, MUL, PI, GE = "←", "≤", "×", "π", "≥"


def de_render(lines):
    """Yield (lineno, text) with markers folded into the preceding line."""
    lines = [ln.rstrip("\r\n") for ln in lines]
    i = 0
    while i < len(lines):
        cur = lines[i]
        marker = lines[i + 1] if i + 1 < len(lines) else ""
        # A marker line is blank apart from a few marker glyphs.
        stripped = marker.strip()
        if stripped and set(stripped) <= set("<>/p\\_tv- "):
            chars = list(cur)
            for col, ch in enumerate(marker):
                if col >= len(chars) or ch == " ":
                    continue
                if ch == "<":
                    chars[col] = LE if chars[col] == "_" else ASSIGN
                elif ch == "/":
                    chars[col] = MUL
                elif ch == "p":
                    chars[col] = PI
                elif ch == ">":
                    chars[col] = GE
            cur = "".join(chars)
            i += 2
        else:
            i += 1
        yield cur


def main():
    src, dst = sys.argv[1], sys.argv[2]
    with open(src, encoding="utf-8", errors="replace") as fh:
        out = list(de_render(fh))
    with open(dst, "w", encoding="utf-8") as fh:
        for ln in out:
            fh.write(ln + "\n")
    n_assign = sum(l.count(ASSIGN) for l in out)
    n_mul = sum(l.count(MUL) for l in out)
    n_pi = sum(l.count(PI) for l in out)
    print(f"lines={len(out)} assignments={n_assign} multiplies={n_mul} pi={n_pi}")


if __name__ == "__main__":
    main()
