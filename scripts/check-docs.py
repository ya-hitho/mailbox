#!/usr/bin/env python3
"""Check repository text for retired product domains and check active docs and UI
metadata for links and wording that do not belong in this personal Arch Linux +
Hyprland home fork."""

from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent

FILES = [
    "README.md",
    "AGENTS.md",
    "SECURITY.md",
    "docs/install.md",
    "docs/release.md",
    "docs/ci.md",
    "docs/bug-report.md",
    "docs/guide.md",
    "docs/agents/memory.md",
    "docs/agents/qml.md",
    "docs/bench/README.md",
    "crates/desktop/data/email.mailbox.Mailbox.metainfo.xml",
    "crates/app/qml/SettingsPages.qml",
    "crates/app/qml/FileImport.qml",
]

SKIP_DIRS = {".git", "target", "dist", "node_modules", ".opencode"}
MAX_BYTES = 5 * 1024 * 1024

# Built from two parts so this file does not contain the domain it bans.
RETIRED_DOMAINS = re.compile(r"(?:hyper" + r"box|mail" + r"box)\.email", re.I)

ACTIVE_RULES = [
    ("community invite", re.compile(r"discord\.gg|discord\.com|\bdiscord\b", re.I)),
    ("discussion redirect", re.compile(r"/discussions(?:/|$)|discussions/new|discussions/categories", re.I)),
    ("issue or advisory redirect", re.compile(r"github\.com/ya-hitho/mailbox/(?:issues|discussions|security)", re.I)),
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


def review_files():
    for path in sorted(ROOT.rglob("*")):
        if not path.is_file() or any(part in SKIP_DIRS for part in path.parts):
            continue
        if path.stat().st_size > MAX_BYTES:
            continue
        try:
            data = path.read_bytes()
        except OSError:
            continue
        if b"\x00" in data:
            continue
        try:
            text = data.decode("utf-8")
        except UnicodeDecodeError:
            continue
        yield path.relative_to(ROOT).as_posix(), text


def main() -> int:
    findings: list[str] = []
    scanned = 0
    active = {rel for rel in FILES if (ROOT / rel).exists()}
    for rel, text in review_files():
        scanned += 1
        for no, line in enumerate(text.splitlines(), 1):
            if RETIRED_DOMAINS.search(line):
                findings.append(f"{rel}:{no}: retired product domain: {line.strip()[:140]}")
            if rel in active and not allowed(rel, line):
                for name, rx in ACTIVE_RULES:
                    if rx.search(line):
                        findings.append(f"{rel}:{no}: {name}: {line.strip()[:140]}")
    if findings:
        for item in findings:
            print(item)
        return 1
    print(f"check-docs: {scanned} files scanned; active docs clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())
