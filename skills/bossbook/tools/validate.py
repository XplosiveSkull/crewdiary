#!/usr/bin/env python3
"""Validate the BossBook skills bundle. Stdlib only.

Checks: the 9 skills exist (and no extras), SKILL.md frontmatter name
matches the folder, description is non-empty, the invocation field is
present and matches the contract (user-invoked skills may call
model-invoked ones, never the reverse), required sections are present,
SCOPE.md exists, no banned personal traces appear in shipped BossBook
files, and internal links in the BossBook README resolve to real files.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent  # skills/bossbook/
# skill -> invocation. user = the boss starts it; model = the agent
# applies it unasked. User-invoked may call model-invoked, never reverse.
SKILLS = {
    "ask-boss": "user",
    "setup-bossbook": "user",
    "mock-first": "user",
    "plain-verdict": "user",
    "launch-gate": "user",
    "ask-before-risky": "model",
    "prove-done": "model",
    "no-slop-design": "model",
    "checklist-build": "model",
}
REQUIRED_SECTIONS = [
    "## When to use",
    "## Hard rules",
    "## Anti-patterns",
    "## Invocation contract",
]
BANNED = ["Xplosive", "NiRo", "sunlit_canvas", "Sunlit Canvas"]

errors = []


def check_skill(name: str, invocation: str) -> None:
    path = ROOT / name / "SKILL.md"
    if not path.is_file():
        errors.append(f"{name}: missing SKILL.md")
        return
    text = path.read_text(encoding="utf-8")
    match = re.match(r"^---\n(.*?)\n---\n", text, re.DOTALL)
    if not match:
        errors.append(f"{name}: missing frontmatter")
        return
    front = match.group(1)
    name_match = re.search(r"^name:\s*(\S+)\s*$", front, re.MULTILINE)
    if not name_match or name_match.group(1) != name:
        errors.append(f"{name}: frontmatter name does not match folder")
    desc_match = re.search(r"^description:\s*(.+)$", front, re.MULTILINE)
    if not desc_match or len(desc_match.group(1).strip()) < 40:
        errors.append(f"{name}: description missing or too short")
    inv_match = re.search(r"^invocation:\s*(\S+)\s*$", front, re.MULTILINE)
    if not inv_match:
        errors.append(f"{name}: invocation field missing")
    elif inv_match.group(1) not in ("user", "model"):
        errors.append(
            f"{name}: invocation '{inv_match.group(1)}' is not user|model"
        )
    elif inv_match.group(1) != invocation:
        errors.append(
            f"{name}: invocation is '{inv_match.group(1)}', "
            f"contract says '{invocation}'"
        )
    for section in REQUIRED_SECTIONS:
        if section not in text:
            errors.append(f"{name}: missing section '{section}'")


def check_no_extra_skills() -> None:
    found = {p.parent.name for p in ROOT.glob("*/SKILL.md") if p.is_file()}
    for extra in sorted(found - set(SKILLS)):
        errors.append(f"{extra}: skill folder not in the 9-skill contract")


def check_scope() -> None:
    scope = ROOT / "SCOPE.md"
    if not scope.is_file():
        errors.append("SCOPE.md: missing (admission bar)")
        return
    text = scope.read_text(encoding="utf-8")
    for phrase in ("trap it flips", "non-coder boss test", "One job"):
        if phrase not in text:
            errors.append(f"SCOPE.md: admission bar missing '{phrase}'")


def check_banned() -> None:
    for path in sorted(ROOT.rglob("*")):
        if path.is_file() and path.suffix in {".md", ".py"}:
            if path.resolve() == Path(__file__).resolve():
                continue  # the banned list itself lives here
            text = path.read_text(encoding="utf-8")
            # The repo owner name in install commands/URLs is allowed;
            # the personal name standing alone is not.
            text = text.replace("XplosiveSkull", "")
            for word in BANNED:
                if word in text:
                    errors.append(
                        f"{path.relative_to(ROOT)}: banned trace '{word}'"
                    )


def check_readme_links() -> None:
    readme = ROOT / "README.md"
    if not readme.is_file():
        errors.append("README.md: missing")
        return
    text = readme.read_text(encoding="utf-8")
    for target in re.findall(r"\]\(([^)]+)\)", text):
        if target.startswith(("http://", "https://", "#", "mailto:")):
            continue
        resolved = (ROOT / target.split("#")[0]).resolve()
        if not resolved.exists():
            errors.append(f"README.md: broken internal link '{target}'")
    for name in SKILLS:
        if f"({name}/SKILL.md)" not in text:
            errors.append(f"README.md: skill '{name}' not linked in table")
    if "(SCOPE.md)" not in text:
        errors.append("README.md: SCOPE.md not linked")


def main() -> int:
    for name, invocation in SKILLS.items():
        check_skill(name, invocation)
    check_no_extra_skills()
    check_scope()
    check_banned()
    check_readme_links()
    if errors:
        print(f"FAIL ({len(errors)} problem(s)):")
        for error in errors:
            print(f"  - {error}")
        return 1
    print(
        f"OK: {len(SKILLS)} skills valid (invocation contract holds), "
        "SCOPE.md present, no banned traces, README links resolve."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
