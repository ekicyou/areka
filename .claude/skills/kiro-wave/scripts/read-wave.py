"""Read the current wave that /kiro-next wrote into roadmap.md.

Usage:
  MSYS_NO_PATHCONV=1 git show origin/main:.kiro/steering/roadmap.md | python -I read-wave.py
  (Git Bash rewrites "origin/main:..." as a Windows path without MSYS_NO_PATHCONV=1.)
  ... | python -I read-wave.py --models <name>...   (requirements model of named specs)
  python -I read-wave.py --self-test

Prints "date <YYYY-MM-DD>" for the wave, then one line per spec: "<model> <name>"
(model is Fable or Opus, name as the block writes it), with " impl" after the name for a
"/kiro-validate-design <name>" line: a spec whose tasks are approved and that starts from
its implementation.
When the block is the release form ("/release <X.Y.Z>" and no spec), prints
"release <X.Y.Z>" instead of the spec lines.
A "scope docs" line follows the date when the wave's caption says 文書だけ (documents only).
Warnings go to stderr as "WARN ...". Exit 1 when no wave can be found.
The wave is the first fenced block of the "## ウェーブ編成（…）" section.
A spec is Fable when the block lists it under Fable OR the spec ledger's
"Fable" column says ○ — the stricter of the two wins. The column is the model for the
requirements, so an " impl" spec follows the block alone.
With --models, prints "<Fable|Opus|unknown> <name>" per named spec, looked up in
the spec ledger (header "spec…" … "Fable"), with " docs" after the name when a
documents-only block of the wave section (outlined waves included) lists it.
Names are compared without the old areka-P0- prefix (unstarted specs dropped it on
2026-10-23; completed and in-flight ones keep it, and the ledger omits it).
"""
import re
import sys

WAVES = "## ウェーブ編成（"
FENCE = "```"
PREFIX = "areka-P0-"
DOCS = "文書だけ"


def key(name):
    return name[len(PREFIX):] if name.startswith(PREFIX) else name


def read_models(text):
    """Requirements model per spec from every table whose first header cell starts
    with "spec" and that has a "Fable" column: ○ → Fable, − → Opus."""
    models, col = {}, None
    for l in text.splitlines():
        if not l.startswith("|"):
            col = None
            continue
        cells = [c.strip() for c in l.strip().strip("|").split("|")]
        if col is None:
            col = cells.index("Fable") if cells[0].startswith("spec") and "Fable" in cells else False
            continue
        if not col or set(cells[0]) <= set("-: ") or len(cells) <= col:
            continue
        m = re.match(r"`([a-z0-9-]+)`", cells[0])
        mark = cells[col]
        kind = "Fable" if mark.startswith("○") else "Opus" if mark.startswith(("−", "-")) else None
        if m and kind and models.get(key(m.group(1))) != "Fable":
            models[key(m.group(1))] = kind
    return models


def table_specs(sec, wave):
    """Specs of the wave's row ("| **C1**… | ① `name`… |") in the wave table."""
    for l in sec:
        if l.startswith(f"| **{wave}**"):
            return re.findall(r"[①-⑳㉑-㉟] `([a-zA-Z0-9-]+)`", l.split(" | ")[1])
    return []


def docs_only(text):
    """Specs listed in a start-command block of the wave section whose caption (the
    block's first line) says 文書だけ, the outlined waves included."""
    lines = text.splitlines()
    start = next((i for i, l in enumerate(lines) if l.startswith(WAVES)), len(lines))
    names, caption, inside = set(), None, False
    for l in lines[start + 1:]:
        s = l.strip()
        if s.startswith(FENCE):
            inside, caption = not inside, None
        elif not inside:
            if l.startswith("## "):
                break
        elif caption is None:
            caption = s
        elif DOCS in caption and s.startswith("/kiro-start "):
            names.add(key(s.split()[1]))
    return names


def read_wave(text):
    lines = text.splitlines()
    start = next((i for i, l in enumerate(lines) if l.startswith(WAVES)), None)
    if start is None:
        raise ValueError("no wave section (## ウェーブ編成（…）)")
    m = re.search(r"\d{4}-\d{2}-\d{2}", lines[start])
    if m is None:
        raise ValueError("no date in the wave section heading")
    end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
    sec = lines[start + 1:end]
    open_ = next((i for i, l in enumerate(sec) if l.strip().startswith(FENCE)), None)
    if open_ is None:
        raise ValueError("no start-command code block in the wave section")
    close = next((i for i in range(open_ + 1, len(sec)) if sec[i].strip().startswith(FENCE)), None)
    if close is None:
        raise ValueError("unterminated code block in the wave section")

    ledger = read_models(text)
    specs, warns, group, release = [], [], None, None
    for l in sec[open_ + 1:close]:
        s = l.strip()
        if s in ("Fable", "Opus"):
            group = s
        elif s.startswith("【"):
            group = None
        elif s.startswith("/kiro-start "):
            name = s.split()[1]
            model = group or "Opus"
            if ledger.get(key(name)) == "Fable" and model != "Fable":
                warns.append(f"{name}: ledger says Fable, block says {model}; treated as Fable")
                model = "Fable"
            specs.append((model, name, ""))
        elif s.startswith("/kiro-validate-design "):
            specs.append((group or "Opus", s.split()[1], " impl"))
        elif s.split()[:1] == ["/release"]:
            if not re.fullmatch(r"/release \d+\.\d+\.\d+", s):
                raise ValueError(f"bad release line: {s}")
            release = s.split()[1]
        elif s.startswith("/"):
            # e.g. "/kiro-design <name>" for a spec whose requirements already landed
            warns.append(f"{s}: not a start line; /kiro-wave does not start it, run it by hand")
    if release and specs:
        raise ValueError("the code block mixes /release with specs")
    block = [l.split() for l in sec[open_ + 1:close]]
    listed = {key(w[1]) for w in block if len(w) > 1 and w[0].startswith("/")}
    wave = next((w[1] for w in block if len(w) > 1 and w[0] == "Wave"), None)
    for name in table_specs(sec, wave):
        if key(name) not in listed:
            warns.append(f"{name}: in the wave table but not in the code block; not started")
    if not specs and not release:
        raise ValueError("the code block lists no /kiro-start, /kiro-validate-design or /release command")
    return m.group(0), specs, warns, release


SAMPLE = """# Roadmap
## ウェーブ編成（着手順の正本・2026-01-02 棚卸㉙）
| Wave | ユニット | 開始コマンド | 根拠 |
|---|---|---|---|
| **C1**（3 本） | ① `a-spec`（v0.1.0） ② `e-spec` ③ `lost-spec`（v0.1.0） | `/kiro-start areka-P0-<名>` | ① `crates/x` |

**C1 の開始コマンド**:

```
Wave C1 3本（v0.1.0 2本＋割り込み 1本）
【本来の次の版 v0.1.0】
Fable
/kiro-start b-spec
Opus
/kiro-start areka-P0-a-spec
/kiro-design e-spec
/kiro-validate-design b-ready

【割り込み（版に縛らない・v0.1.0 の着地を遅らせない）】
Opus
/kiro-start c-spec
Fable
/kiro-validate-design f-ready
```
### その先のウェーブ（2026-01-02 の見込み）
```
Wave C2（見込み）1本（v0.1.0 1本）
【本来の次の版 v0.1.0】
Opus
/kiro-start z-spec
```
### 次
## spec 台帳
| spec（`areka-P0-` 省略） | 段 | 前提 | Fable |
|---|---|---|---|
| `a-spec`（**01-01 起票**） | 優先 | なし | − |
| `b-spec`（**01-01 起票**） | 優先 | なし | ○ |
| `c-spec` | その他 | なし | ○（理由） |
| `d-spec` | その他 | なし | 未定 |
| `b-ready` | その他 | なし | ○ |
"""

SAMPLE_RELEASE = """## ウェーブ編成（着手順の正本・2026-01-03 棚卸㉚）
```
Wave C2 リリース（v0.1.0 の spec は 0 本）
【本来の次の版 v0.1.0】
/release 0.1.0
```
"""


def self_test():
    date, specs, warns, release = read_wave(SAMPLE)
    assert release is None, release
    assert date == "2026-01-02", date
    assert specs == [("Fable", "b-spec", ""), ("Opus", "areka-P0-a-spec", ""), ("Opus", "b-ready", " impl"),
                     ("Fable", "c-spec", ""), ("Fable", "f-ready", " impl")], specs
    assert len(warns) == 3 and warns[2].startswith("lost-spec: in the wave table") and warns[0].startswith("/kiro-design e-spec") and warns[1].startswith("c-spec"), warns
    rel = SAMPLE_RELEASE
    assert read_wave(rel)[1:] == ([], [], "0.1.0"), read_wave(rel)
    assert docs_only(SAMPLE) == set(), docs_only(SAMPLE)
    outlined = SAMPLE.replace("Wave C2（見込み）1本（v0.1.0 1本）", "Wave 仕様2（見込み）1本（文書だけ）")
    assert docs_only(outlined) == {"z-spec"}, docs_only(outlined)
    models = read_models(SAMPLE)
    assert models == {"a-spec": "Opus", "b-spec": "Fable", "c-spec": "Fable", "b-ready": "Fable"}, models
    for bad in ("# none\n", "## ウェーブ編成（2026-01-02）\nno block\n", "## ウェーブ編成（x）\n```\n/kiro-start a\n```\n",
                rel.replace("/release 0.1.0", "/release 0.1.0\n/kiro-start a"), rel.replace("/release 0.1.0", "/release v0.1.0")):
        try:
            read_wave(bad)
            raise AssertionError("expected ValueError")
        except ValueError:
            pass
    print("selftest: all passed")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if "--self-test" in sys.argv:
        self_test()
        return 0
    if "--models" in sys.argv:
        text = sys.stdin.buffer.read().decode("utf-8")
        models, docs = read_models(text), docs_only(text)
        for name in sys.argv[sys.argv.index("--models") + 1:]:
            print(f"{models.get(key(name), 'unknown')} {name}{' docs' if key(name) in docs else ''}")
        return 0
    try:
        text = sys.stdin.buffer.read().decode("utf-8")
        date, specs, warns, release = read_wave(text)
    except ValueError as e:
        print(f"FAIL {e}", file=sys.stderr)
        return 1
    for w in warns:
        print(f"WARN {w}", file=sys.stderr)
    print(f"date {date}")
    docs = docs_only(text)
    if specs and all(key(n) in docs for _, n, _ in specs):
        print("scope docs")
    if release:
        print(f"release {release}")
    for model, name, kind in specs:
        print(f"{model} {name}{kind}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
