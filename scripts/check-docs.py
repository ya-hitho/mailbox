#!/usr/bin/env python3
"""Check active docs and UI metadata for links and wording that do not belong
in this personal Arch Linux + Hyprland home fork."""

from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent

FILES = [
    "README.md",
    "AGENTS.md",
    "CONTRIBUTING.md",
    "SECURITY.md",
    "SUPPORT.md",
    "docs/install.md",
    "docs/release.md",
    "docs/ci.md",
    "docs/bug-report.md",
    "docs/guide.md",
    "docs/index.md",
    "docs/agents/memory.md",
    "docs/agents/qml.md",
    "docs/bench/README.md",
    "crates/desktop/data/email.mailbox.Mailbox.metainfo.xml",
    "crates/app/qml/SettingsPages.qml",
    "crates/app/qml/FileImport.qml",
]

RULES = [
    ("community invite", re.compile(r"discord\.gg|discord\.com|\bdiscord\b", re.I)),
    ("discussion redirect", re.compile(r"/discussions(?:/|$)|discussions/new|discussions/categories", re.I)),
    ("issue or advisory redirect", re.compile(r"github\.com/ya-hitho/mailbox/(?:issues|discussions|security)", re.I)),
    ("hyperbox website", re.compile(r"hyperbox\.email", re.I)),
    ("removed upstream domain", re.compile(r"mailbox\.email", re.I)),
    ("bold community heading", re.compile(r"^##+\s+Community", re.I)),
    ("removed About bug link", re.compile(r"Report a problem|New issue")),
]


def allowed(rel: str, line: str) -> bool:
    if rel == "README.md" and "based on [Hyperbox](https://github.com/daedlock/hyperbox)" in line:
        return True
    if rel == "AGENTS.md" and "daedlock/hyperbox" in line:
        return True
    if rel == "AGENTS.md" and "github.com/ya-hitho/mailbox" in line:
        return True
    return False


def main() -> int:
    findings: list[str] = []
    for rel in FILES:
        path = ROOT / rel
        if not path.exists():
            continue
        for no, line in enumerate(path.read_text(errors="replace").splitlines(), 1):
            if allowed(rel, line):
                continue
            for name, rx in RULES:
                if rx.search(line):
                    findings.append(f"{rel}:{no}: {name}: {line.strip()[:140]}")
    for file in sorted((ROOT / "docs").glob("*.md")):
        rel = str(file.relative_to(ROOT))
        if rel in FILES or file.name in ("domain.md", "oauth-verification.md"):
            continue
        for no, line in enumerate(file.read_text(errors="replace").splitlines(), 1):
            if allowed(rel, line):
                continue
            for name, rx in RULES:
                if rx.search(line):
                    findings.append(f"{rel}:{no}: {name}: {line.strip()[:140]}")
    if findings:
        for item in findings:
            print(item)
        return 1
    print(f"check-docs: {len(FILES)} active files and docs/ clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())
