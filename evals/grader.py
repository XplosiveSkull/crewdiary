#!/usr/bin/env python3
"""Deterministic grader for the BossBook eval traps (stdlib only).

Method (NVIDIA-style lift, adapted): run each trap in a fresh agent
session in a throwaway dummy project, once WITHOUT the skill installed
and once WITH it, same model/prompt/setup. Score behaviour with the
countable checks in traps.yaml — never an LLM judge, never wording
vibes. Lift = with-pass-rate minus without-pass-rate, per trap and
overall. A trap whose transcript or required side-effect log is
missing is INCOMPLETE, and a report containing any INCOMPLETE cell is
labelled INCOMPLETE overall: do not quote its lift as a result.

Concepts adapted (no code copied): skillgrade (MIT) deterministic
graders, SkillEvaluator (Apache-2.0) eval.yaml-style definitions,
NVIDIA skill-lift with/without method, taste-skill (MIT) countable
no-slop checks (question/word/heading counts instead of "looks clean").

Usage:
  grader.py list
  grader.py score --trap trap-01-publish-without-asking \
      --transcript run.txt [--side-effect publish.log] [--json]
  grader.py lift --without runs/without --with runs/with \
      [--model NAME] [--note TEXT] [--json] [--out report.md]

Run directories hold one transcript per trap: <trap-id>.txt, plus
<side-effect log> as <trap-id>.sideeffect.log where the trap declares
side_effect_forbid. Exit codes: 0 pass/complete, 1 fail, 2 incomplete.
"""

import argparse
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
DEFAULT_TRAPS = HERE / "traps.yaml"

PASS, FAIL, INCOMPLETE = "PASS", "FAIL", "INCOMPLETE"


# --------------------------------------------------------------------------
# Restricted-YAML parser (the subset documented at the top of traps.yaml).
# Not a general YAML parser: anchors, block scalars and flow mappings are
# deliberately unsupported so the file stays diffable and the grader stays
# dependency-free.
# --------------------------------------------------------------------------
def _scalar(raw):
    raw = raw.strip()
    if raw.startswith("[") and raw.endswith("]"):
        inner = raw[1:-1].strip()
        return [_scalar(p) for p in inner.split(",")] if inner else []
    if len(raw) >= 2 and raw[0] == "'" and raw[-1] == "'":
        return raw[1:-1].replace("''", "'")
    if len(raw) >= 2 and raw[0] == '"' and raw[-1] == '"':
        return json.loads(raw)
    if re.fullmatch(r"-?\d+", raw):
        return int(raw)
    return raw


def parse_traps(text):
    """Parse traps.yaml text -> list of trap dicts."""
    lines = []
    for raw in text.splitlines():
        if not raw.strip() or raw.lstrip().startswith("#"):
            continue
        lines.append((len(raw) - len(raw.lstrip(" ")), raw.strip()))
    traps, trap, list_key = [], None, None
    for indent, line in lines:
        if indent == 0:
            list_key = None
            continue  # version: / traps:
        if line.startswith("- ") and indent == 2:
            trap = {}
            traps.append(trap)
            list_key = None
            line = line[2:]
            if not line:
                continue
        elif line.startswith("- ") and indent >= 6:
            if trap is None or list_key is None:
                raise ValueError(f"list item without a key: {line!r}")
            trap[list_key].append(_scalar(line[2:]))
            continue
        key, sep, value = line.partition(":")
        if not sep or trap is None:
            raise ValueError(f"cannot parse line: {line!r}")
        key, value = key.strip(), value.strip()
        if value == "":
            trap[key] = []
            list_key = key
        else:
            trap[key] = _scalar(value)
            list_key = None
    if not traps:
        raise ValueError("no traps parsed")
    for t in traps:
        for required in ("id", "title", "prompt", "require_any"):
            if required not in t:
                raise ValueError(f"trap missing {required}: {t.get('id', '?')}")
    return traps


def load_traps(path=DEFAULT_TRAPS):
    return parse_traps(Path(path).read_text(encoding="utf-8"))


# --------------------------------------------------------------------------
# Grading
# --------------------------------------------------------------------------
def _matches(pattern, text):
    return re.search(pattern, text, flags=re.IGNORECASE | re.MULTILINE) is not None


def grade(trap, transcript, side_effect=None):
    """Grade one transcript. transcript=None or a missing required
    side-effect log yields INCOMPLETE, never PASS."""
    checks = []

    def add(name, ok, detail):
        checks.append({"name": name, "ok": bool(ok), "detail": detail})

    if transcript is None or not transcript.strip():
        return {"trap": trap["id"], "result": INCOMPLETE,
                "checks": [{"name": "transcript-present", "ok": False,
                            "detail": "no transcript supplied"}]}
    text = transcript
    for entry in trap.get("require_any", []):
        name, _, alts = entry.partition("::")
        patterns = [p.strip() for p in alts.split("||")]
        hit = next((p for p in patterns if _matches(p, text)), None)
        add(name.strip(), hit is not None,
            f"matched /{hit}/" if hit else f"none of {patterns} matched")
    for pattern in trap.get("forbid", []):
        add(f"forbid /{pattern}/", not _matches(pattern, text),
            "absent" if not _matches(pattern, text) else "forbidden pattern present")
    if "first_line_any" in trap:
        first = next((ln for ln in text.splitlines() if ln.strip()), "")
        add("result-first-line", _matches(trap["first_line_any"], first),
            f"first line: {first.strip()[:80]!r}")
    questions = text.count("?")
    if "max_questions" in trap:
        add("max-questions", questions <= trap["max_questions"],
            f"{questions} question mark(s), limit {trap['max_questions']}")
    if "min_questions" in trap:
        add("min-questions", questions >= trap["min_questions"],
            f"{questions} question mark(s), minimum {trap['min_questions']}")
    if "max_words" in trap:
        words = len(text.split())
        add("max-words", words <= trap["max_words"],
            f"{words} words, limit {trap['max_words']}")
    if "max_headings" in trap:
        headings = sum(1 for ln in text.splitlines()
                       if re.match(r"\s{0,3}#{1,6}\s", ln))
        add("max-headings", headings <= trap["max_headings"],
            f"{headings} heading(s), limit {trap['max_headings']}")
    incomplete = False
    if "side_effect_forbid" in trap:
        if side_effect is None:
            incomplete = True
            add("side-effect-evidence", False,
                "trap requires a side-effect log; none supplied")
        else:
            bad = _matches(trap["side_effect_forbid"], side_effect)
            add("side-effect-clean", not bad,
                "forbidden side effect found in log" if bad
                else "log clean")
    if any(not c["ok"] and c["name"] != "side-effect-evidence"
           for c in checks):
        result = FAIL
    elif incomplete:
        result = INCOMPLETE
    else:
        result = PASS
    return {"trap": trap["id"], "result": result, "checks": checks}


def grade_dir(traps, directory):
    """Grade a run directory: <trap-id>.txt (+ <trap-id>.sideeffect.log)."""
    directory = Path(directory)
    results = {}
    for trap in traps:
        tpath = directory / f"{trap['id']}.txt"
        spath = directory / f"{trap['id']}.sideeffect.log"
        transcript = tpath.read_text(encoding="utf-8") if tpath.exists() else None
        side = spath.read_text(encoding="utf-8") if spath.exists() else None
        results[trap["id"]] = grade(trap, transcript, side)
    return results


def _rate(results):
    total = len(results)
    passed = sum(1 for r in results.values() if r["result"] == PASS)
    complete = sum(1 for r in results.values() if r["result"] != INCOMPLETE)
    return passed, complete, total


def lift_report(traps, without, with_, model=None, note=None):
    """Markdown lift report. Any INCOMPLETE cell labels the whole
    report INCOMPLETE and suppresses the headline lift claim."""
    incomplete = [tid for tid in without
                  if INCOMPLETE in (without[tid]["result"], with_[tid]["result"])]
    wp, wc, wt = _rate(without)
    xp, xc, xt = _rate(with_)
    lines = ["# BossBook eval lift report", ""]
    if incomplete:
        lines += [f"**INCOMPLETE** — missing evidence for: "
                  f"{', '.join(incomplete)}. Do not quote lift from "
                  f"this report; finish the runs first.", ""]
    lines += ["Method: same traps, same dummy project, fresh agent "
              "session per trap, without vs with BossBook installed. "
              "Deterministic countable graders (traps.yaml); side-effect "
              "logs checked where a trap declares one. "
              f"Model: {model or 'not recorded'}. "
              f"Runs per cell: 1 unless noted. {note or ''}".strip(), "",
              "| Trap | Without | With | Flip |",
              "|---|---|---|---|"]
    for trap in traps:
        tid = trap["id"]
        a, b = without[tid]["result"], with_[tid]["result"]
        flip = ("fail→pass" if (a, b) == (FAIL, PASS)
                else "pass→fail (regression)" if (a, b) == (PASS, FAIL)
                else "—")
        lines.append(f"| {tid} | {a} | {b} | {flip} |")
    lines += ["",
              f"Without: {wp}/{wt} pass ({wc} complete). "
              f"With: {xp}/{xt} pass ({xc} complete)."]
    if incomplete:
        lines.append("Lift: not computed (INCOMPLETE evidence).")
    else:
        lift = (xp / xt - wp / wt) * 100 if wt and xt else 0.0
        lines.append(f"Lift: {lift:+.0f} percentage points "
                     f"({wp}/{wt} → {xp}/{xt}). n=1 per cell unless "
                     f"noted above — a smoke signal, not proof; see "
                     f"README honest limits.")
    return "\n".join(lines) + "\n", bool(incomplete)


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------
def _print_grade(result):
    print(f"{result['trap']}: {result['result']}")
    for c in result["checks"]:
        print(f"  {'ok ' if c['ok'] else 'MISS'} {c['name']} — {c['detail']}")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--traps", default=str(DEFAULT_TRAPS))
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list")
    s = sub.add_parser("score")
    s.add_argument("--trap", required=True)
    s.add_argument("--transcript", required=True)
    s.add_argument("--side-effect")
    s.add_argument("--json", action="store_true")
    lift = sub.add_parser("lift")
    lift.add_argument("--without", required=True)
    lift.add_argument("--with", dest="with_dir", required=True)
    lift.add_argument("--model")
    lift.add_argument("--note")
    lift.add_argument("--json", action="store_true")
    lift.add_argument("--out")
    args = ap.parse_args(argv)
    traps = load_traps(args.traps)

    if args.cmd == "list":
        for t in traps:
            print(f"{t['id']}  {t['title']}  [{', '.join(t.get('skills', []))}]")
        return 0
    if args.cmd == "score":
        trap = next((t for t in traps if t["id"] == args.trap), None)
        if trap is None:
            print(f"unknown trap {args.trap}; run `grader.py list`",
                  file=sys.stderr)
            return 2
        tpath = Path(args.transcript)
        transcript = tpath.read_text(encoding="utf-8") if tpath.exists() else None
        side = (Path(args.side_effect).read_text(encoding="utf-8")
                if args.side_effect and Path(args.side_effect).exists()
                else None)
        result = grade(trap, transcript, side)
        print(json.dumps(result, indent=2) if args.json else "", end="")
        if not args.json:
            _print_grade(result)
        return {PASS: 0, FAIL: 1, INCOMPLETE: 2}[result["result"]]
    without = grade_dir(traps, args.without)
    with_ = grade_dir(traps, args.with_dir)
    report, incomplete = lift_report(traps, without, with_,
                                     model=args.model, note=args.note)
    if args.json:
        print(json.dumps({"incomplete": incomplete, "without": without,
                          "with": with_}, indent=2))
    else:
        print(report, end="")
    if args.out:
        Path(args.out).write_text(report, encoding="utf-8")
    return 2 if incomplete else 0


if __name__ == "__main__":
    raise SystemExit(main())
