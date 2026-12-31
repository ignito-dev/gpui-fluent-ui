#!/usr/bin/env bash
# Checks what it can settle about the skill for applications: the component
# index, the guides and features it names, local links, the manifests and the
# copied test. API names in prose are not checked; its Rust blocks are
# compiled by the doc tests (`crates/gpui-fluent-ui/src/skill_docs.rs`).
set -euo pipefail

if [[ $# -ne 0 ]]; then
    echo "Usage: $0" >&2
    exit 2
fi

root=$(cd "$(dirname "$0")/.." && pwd)
python=python3
if ! "$python" -c 'import sys; sys.exit(sys.version_info.major != 3)' 2>/dev/null; then
    python=python
fi

"$python" - "$root" <<'PY'
import json
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
skill = root / "skills/gpui-fluent-ui"
documents = sorted(skill.rglob("*.md"))
errors = []


def read(path):
    return (root / path).read_text(encoding="utf-8")


manifest = read("crates/gpui-fluent-ui/Cargo.toml")
table_of_features = manifest.split("[features]", 1)[1].split("\n[", 1)[0]
features = set(re.findall(r"^([\w-]+) = \[", table_of_features, re.M))
components = set(re.findall(r"\]\((\w+)\.md[#)]", read("docs/components/README.md")))

# Every component is in the table of SKILL.md, under a guide that exists.
core = read("skills/gpui-fluent-ui/SKILL.md")
table = core.split("## You need, use", 1)[1].split("\n## ", 1)[0]
guides = set()
for row in table.splitlines():
    cells = [cell.strip() for cell in row.strip().strip("|").split("|")]
    if len(cells) == 3:
        guides.update(re.findall(r"`(\w+)`", cells[2]))
for missing in sorted(components - guides):
    errors.append(f"SKILL.md: the table misses the component `{missing}`")
for guide in sorted(guides):
    if not (root / f"docs/components/{guide}.md").is_file():
        errors.append(f"SKILL.md: there is no guide `{guide}`")

registered = read("crates/gpui-fluent-ui/src/skill_docs.rs")
for document in documents:
    where = document.relative_to(root).as_posix()
    text = document.read_text(encoding="utf-8")
    for listed in re.findall(r"features = \[([^\]]*)\]", text):
        for name in re.findall(r'"([^"]+)"', listed):
            if name not in features:
                errors.append(f"{where}: no such feature: {name}")
    # `rust,ignore` is for a block that is a copy of a compiled file.
    if re.search(r"^```rust(?!,ignore)", text, re.M) and f'"{where}"' not in registered:
        errors.append(f"{where}: its Rust blocks are not compiled: add it to skill_docs.rs")

# Local links, in the skill and in the pages that lead to it.
linking = documents + [root / "docs/first-app-window.md", root / "AGENTS.md", root / "README.md"]
for document in linking:
    where = document.relative_to(root).as_posix()
    text = re.sub(r"^```.*?^```", "", document.read_text(encoding="utf-8"), flags=re.S | re.M)
    for target in re.findall(r"\]\(([^)#\s]+)(?:#[^)]*)?\)", text):
        if "://" not in target and not (document.parent / target).exists():
            errors.append(f"{where}: broken link: {target}")

# The copy the published crate carries is the skill, file for file.
copy = root / "crates/gpui-fluent-ui/agents"


def files(folder):
    return {
        path.relative_to(folder).as_posix(): path.read_bytes()
        for path in folder.rglob("*")
        if path.is_file()
    }


ours, theirs = files(skill), files(copy)
for name in sorted(ours.keys() | theirs.keys()):
    if ours.get(name) != theirs.get(name):
        errors.append(f"crates/gpui-fluent-ui/agents/{name}: differs from skills/gpui-fluent-ui")

# The testing page shows a test that runs.
page = read("skills/gpui-fluent-ui/references/testing.md")
block = re.search(r"^```rust,ignore\n(.*?)^```", page, re.S | re.M)
if not block or block.group(1) != read("crates/gpui-fluent-ui/tests/skill_testing.rs"):
    errors.append("references/testing.md: its test differs from tests/skill_testing.rs")

front = re.match(r"---\n(.*?)\n---\n", core, re.S)
front = front.group(1) if front else ""
if not re.search(r"^name: gpui-fluent-ui$", front, re.M):
    errors.append("SKILL.md: the front matter must name the skill after its folder")
description = re.search(r"^description:[ \t]*(.+)$", front, re.M)
if not description or len(description.group(1).strip("'\" ")) not in range(1, 1025):
    errors.append("SKILL.md: the description must be 1 to 1024 characters on one line")

try:
    plugin = json.loads(read(".claude-plugin/plugin.json"))
    market = json.loads(read(".claude-plugin/marketplace.json"))
    listed = [entry for entry in market["plugins"] if entry["name"] == plugin["name"]]
    if not listed or not (root / listed[0]["source"] / "skills").is_dir():
        errors.append(".claude-plugin: the marketplace does not list the plugin's folder")
    if not market["name"] or not market["owner"]["name"] or not plugin["description"]:
        errors.append(".claude-plugin: a name or description is empty")
except (OSError, ValueError, KeyError, TypeError) as error:
    errors.append(f".claude-plugin: {error!r}")

if errors:
    print("\n".join(errors), file=sys.stderr)
    sys.exit(f"{len(errors)} problems in the skill")
print(f"Checked {len(documents)} skill files and {len(components)} components")
PY
