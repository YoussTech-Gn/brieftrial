#!/usr/bin/env python3
"""Apply the rule in SECTION-RULE.md to context/full.md.

Usage:
  select_section.py            print each section's line count and the one picked
  select_section.py --write    also write context/edited.md
  select_section.py --check    exit 1 unless context/edited.md is full.md minus that section
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
FULL = ROOT / "context" / "full.md"
EDITED = ROOT / "context" / "edited.md"


def sections(lines):
    """Return (start, end, heading) for each `## ` section; end is exclusive."""
    starts = [i for i, line in enumerate(lines) if line.startswith("## ")]
    ends = starts[1:] + [len(lines)]
    return [(s, e, lines[s].rstrip("\n")) for s, e in zip(starts, ends)]


def pick(found):
    # max() returns the first maximal element, which is the tie rule: earliest wins.
    return max(found, key=lambda sec: sec[1] - sec[0])


def main(argv):
    lines = FULL.read_text(encoding="utf-8").splitlines(keepends=True)
    found = sections(lines)
    start, end, heading = pick(found)
    for s, e, h in found:
        print(f"{e - s:3d} lines  {h}")
    print(f"picked: {heading}")
    expected = "".join(lines[:start] + lines[end:])
    if "--write" in argv:
        EDITED.write_text(expected, encoding="utf-8")
        print(f"wrote {EDITED.relative_to(ROOT)}")
    if "--check" in argv:
        actual = EDITED.read_text(encoding="utf-8")
        if actual != expected:
            print("edited.md differs from full.md minus the picked section", file=sys.stderr)
            return 1
        print("edited.md matches")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
