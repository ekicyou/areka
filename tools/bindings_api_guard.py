"""公開の口の見張りの判定: rustdoc の JSON を crate の根から歩き、束縛の型の漏れと許可表に無い c_void を拾う。

Run with python -I (standard library only). Terminal output is ASCII only.

  targets                  print "<package> <lib json stem>" for every crate whose lib instruction
                           writes crates/<package>/src/bindings.rs and that has a lib target
  calibrate <json>         walk the calibration fixture and require exactly the expected hits
  check <package>=<json>.. walk each crate; exit 1 on a leak or a c_void allowlist mismatch
"""

import json
import subprocess
import sys
from collections import deque
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
INSTRUCTION_DIR = ROOT / "crates" / "tool-bindings" / "src"
LIB_KINDS = {"lib", "rlib", "cdylib"}

FIXTURE_PACKAGE = "bindings-api-guard-fixture"
FIXTURE_LEAKS = {
    "leak_com",
    "LeakField::rect",
    "leak_handle",
    "WM_CLOSE",
    "<Point as From>",
    "<Point as Exposed>::Raw",
}
FIXTURE_NON_LEAKS = {"interface_generic", "core_result", "<Point as Internal>"}

# 取っ手の生の値を渡す口だけ。COM を型の無いポインタで渡す口は載せない。
C_VOID_ALLOWLIST = [
    ("areka-reactor", "reactor_thread::tooltip::tooltip_window", "出ているツールチップの窓の取っ手の値を外の crate へ渡す"),
    ("areka-shiori-host-ipc", "encode_hwnd_le", "SHIORI の要求に載せる窓の取っ手の値を 4 バイトに詰める"),
    ("areka-shiori-host-ipc", "hwnd_from_u32", "32bit の helper が受け取った窓の取っ手の値を戻す"),
    ("areka-shiori-host-ipc", "frames::send_copydata_detached", "SHIORI の IPC の境で送り先の窓の取っ手の値を受ける"),
    ("areka-shiori-host-ipc", "send_copydata", "SHIORI の IPC の境で送り先の窓の取っ手の値を受ける"),
    ("areka-shiori-host-ipc", "send_copydata_response", "SHIORI の IPC の境で送り先の窓の取っ手の値を受ける"),
    ("areka-shiori-host-ipc", "send_request", "SHIORI の IPC の境で送り先の窓の取っ手の値を受ける"),
    ("areka-shiori-makoto-testdll", "load", "MAKOTO DLL の書き出し口の ABI で HGLOBAL の取っ手の値を受け渡す"),
    ("areka-shiori-makoto-testdll", "request", "MAKOTO DLL の書き出し口の ABI で HGLOBAL の取っ手の値を受け渡す"),
    ("areka-shiori-testdll", "load", "SHIORI DLL の書き出し口の ABI で HGLOBAL の取っ手の値を受け渡す"),
    ("areka-shiori-testdll", "request", "SHIORI DLL の書き出し口の ABI で HGLOBAL の取っ手の値を受け渡す"),
    ("areka-shiori-testdll-loadu", "load", "SHIORI DLL の書き出し口の ABI で HGLOBAL の取っ手の値を受け渡す"),
    ("areka-shiori-testdll-loadu", "loadu", "SHIORI DLL の書き出し口の ABI で HGLOBAL の取っ手の値を受け渡す"),
    ("areka-shiori-testdll-loadu", "request", "SHIORI DLL の書き出し口の ABI で HGLOBAL の取っ手の値を受け渡す"),
    ("wintf-winmsg-executor", "util::window::get_instance_handle", "窓のクラスの登録に渡す自分の image の取っ手"),
    ("wintf-winmsg-executor", "util::window::WindowMessage::hwnd", "窓の手続きの引数の窓の取っ手の値"),
    ("wintf-winmsg-executor", "util::window::Window::hwnd", "持ち主の窓の取っ手の値"),
    ("wintf", "ecs::window::window_handle::WindowHandle::as_raw", "窓の取っ手の値を外の crate へ渡す"),
    ("wintf", "ecs::window::window_handle::WindowHandle::from_raw", "外の crate が得た窓の取っ手を包む"),
    ("wintf", "ecs::window::window_handle::CursorHandle::as_raw", "カーソルの取っ手の値を外の crate へ渡す"),
    ("wintf", "ecs::window::window_handle::CursorHandle::from_raw", "外の crate が作ったカーソルを包む"),
    ("wintf", "ecs::window::window_handle::MonitorHandle::as_raw", "モニターの取っ手の値を外の crate へ渡す"),
    ("wintf", "ecs::window::window_handle::MonitorHandle::from_raw", "外の crate が得たモニターの取っ手を包む"),
    ("wintf", "ecs::window::window_handle::ModuleHandle::as_raw", "モジュールの取っ手の値を外の crate へ渡す"),
    ("wintf", "ecs::window::window_handle::ModuleHandle::from_raw", "外の crate が得たモジュールの取っ手を包む"),
    ("wintf", "ecs::window::window_handle::ThreadHandle::as_raw", "スレッドの取っ手の値を外の crate へ渡す"),
    ("wintf", "ecs::window::window_handle::ThreadHandle::from_raw", "外の crate が得たスレッドの取っ手を包む"),
]


def fail(message):
    print(message)
    sys.exit(1)


def is_bindings_file(span):
    if not span:
        return False
    name = span["filename"].replace("\\", "/").rsplit("/src/", 1)[-1].removeprefix("src/")
    return "/" not in name and is_bindings_module(name.removesuffix(".rs"))


def is_bindings_module(name):
    return name == "bindings" or name.startswith("bindings_")


class Walk:
    def __init__(self, doc):
        self.index = doc["index"]
        self.paths = doc["paths"]
        self.root = doc["root"]
        self.leaks = {}
        self.c_void = set()
        self.visited = {}
        # Impls of local traits held back until the trait itself is walked as public: with
        # --document-private-items a public type also lists impls of crate-private traits.
        self.deferred = {}

    def item(self, item_id):
        return self.index.get(str(item_id))

    def is_bindings(self, item_id):
        entry = self.paths.get(str(item_id))
        if entry and entry["crate_id"] == 0 and len(entry["path"]) > 1 and is_bindings_module(entry["path"][1]):
            return True
        item = self.item(item_id)
        return bool(item and item["crate_id"] == 0 and is_bindings_file(item.get("span")))

    def is_c_void(self, path):
        entry = self.paths.get(str(path.get("id")))
        return bool(entry and entry["crate_id"] != 0 and entry["path"][-1] == "c_void")

    def is_local(self, item_id):
        entry = self.paths.get(str(item_id))
        if entry:
            return entry["crate_id"] == 0
        item = self.item(item_id)
        return bool(item and item["crate_id"] == 0)

    def canonical(self, item_id):
        entry = self.paths.get(str(item_id))
        if entry and entry["crate_id"] == 0:
            return "::".join(entry["path"][1:])
        return None

    def scan(self, value):
        """Bindings type names and whether a *c_void occurs in one item's own signature."""
        found, c_void = [], False
        stack = [value]
        while stack:
            v = stack.pop()
            if isinstance(v, list):
                stack.extend(v)
            elif isinstance(v, dict):
                if isinstance(v.get("path"), str) and "id" in v and self.is_bindings(v["id"]):
                    found.append(v["path"])
                pointer = v.get("raw_pointer")
                if isinstance(pointer, dict) and isinstance(pointer.get("type"), dict):
                    inner = pointer["type"].get("resolved_path")
                    if isinstance(inner, dict) and self.is_c_void(inner):
                        c_void = True
                stack.extend(v.values())
        return found, c_void

    def run(self):
        queue = deque([(self.root, "", True)])
        while queue:
            self.drain(queue)
            for impl_id, (label, trait_id) in list(self.deferred.items()):
                if trait_id in self.visited:
                    del self.deferred[impl_id]
                    queue.append((impl_id, label, False))
        return self

    def drain(self, queue):
        while queue:
            item_id, label, public_only = queue.popleft()
            if item_id in self.visited:
                continue
            item = self.item(item_id)
            if item is None or item["crate_id"] != 0:
                continue
            kind, inner = next(iter(item["inner"].items()))
            if kind == "impl" and (inner.get("is_synthetic") or inner.get("blanket_impl")):
                continue
            if public_only and kind != "impl" and item["visibility"] != "public":
                continue
            self.visited[item_id] = label
            if is_bindings_file(item.get("span")):
                self.leaks.setdefault(label, []).append(item.get("name") or label)
                continue
            if kind == "use":
                target = inner.get("id")
                if target is None:
                    continue
                if self.is_bindings(target):
                    self.leaks.setdefault(label, []).append(inner["source"])
                elif inner.get("is_glob"):
                    module = self.item(target)
                    if module and "module" in module["inner"]:
                        prefix = self.canonical(target) or label.rsplit("::", 1)[0]
                        for child in module["inner"]["module"]["items"]:
                            queue.append((child, self.child_label(prefix, child), True))
                else:
                    queue.append((target, self.canonical(target) or label, True))
                continue
            found, c_void = self.scan(inner)
            if found:
                self.leaks.setdefault(label, []).extend(found)
                continue
            if c_void:
                self.c_void.add(label)
            for child, child_label, child_public in self.children(kind, inner, label):
                queue.append((child, child_label, child_public))

    def child_label(self, prefix, child_id):
        canonical = self.canonical(child_id)
        if canonical:
            return canonical
        child = self.item(child_id)
        name = (child or {}).get("name") or ""
        if child and "use" in child["inner"]:
            name = child["inner"]["use"]["name"]
        return f"{prefix}::{name}" if prefix else name

    def member(self, owner_label, member_id):
        member = self.item(member_id)
        return f"{owner_label}::{(member or {}).get('name')}"

    def impl_label(self, impl, owner_label):
        trait = impl.get("trait")
        if not trait:
            return owner_label
        for_path = impl.get("for", {}).get("resolved_path")
        owner = owner_label
        if isinstance(for_path, dict):
            owner = self.canonical(for_path.get("id")) or for_path["path"]
        return f"<{owner} as {trait['path'].rsplit('::', 1)[-1]}>"

    def children(self, kind, inner, label):
        if kind == "module":
            return [(c, self.child_label(label, c), True) for c in inner["items"]]
        if kind in ("struct", "union"):
            fields = []
            shape = inner.get("kind", {})
            if isinstance(shape, dict):
                plain = shape.get("plain")
                if plain:
                    fields = plain["fields"]
                elif "tuple" in shape:
                    fields = [f for f in shape["tuple"] if f is not None]
            if kind == "union":
                fields = inner.get("fields", [])
            out = [(f, self.member(label, f), True) for f in fields]
            return out + self.impls(inner.get("impls", []), label)
        if kind == "enum":
            out = [(v, self.member(label, v), False) for v in inner["variants"]]
            return out + self.impls(inner.get("impls", []), label)
        if kind == "variant":
            shape = inner.get("kind")
            fields = []
            if isinstance(shape, dict):
                if "tuple" in shape:
                    fields = [f for f in shape["tuple"] if f is not None]
                elif "struct" in shape:
                    fields = shape["struct"]["fields"]
            return [(f, self.member(label, f), False) for f in fields]
        if kind == "trait":
            out = [(i, self.member(label, i), False) for i in inner["items"]]
            return out + self.impls(inner.get("implementations", []), label, from_trait=True)
        if kind == "impl":
            public_only = inner.get("trait") is None
            return [(i, self.member(label, i), public_only) for i in inner["items"]]
        return []

    def impls(self, impl_ids, owner_label, from_trait=False):
        out = []
        for impl_id in impl_ids:
            impl = self.item(impl_id)
            if impl is None or "impl" not in impl["inner"]:
                continue
            inner = impl["inner"]["impl"]
            label = self.impl_label(inner, owner_label)
            trait = inner.get("trait")
            for_path = inner.get("for", {}).get("resolved_path")
            if from_trait and isinstance(for_path, dict) and self.is_local(for_path.get("id")):
                # A local type reaches its trait impls through its own impls list, only when public.
                continue
            if not from_trait and trait and self.is_local(trait.get("id")):
                self.deferred[impl_id] = (label, trait.get("id"))
                continue
            out.append((impl_id, label, False))
        return out


def walk_file(json_path):
    try:
        with open(json_path, encoding="utf-8") as f:
            doc = json.load(f)
    except (OSError, ValueError) as e:
        fail(f"cannot read rustdoc json: {json_path}: {type(e).__name__}")
    return Walk(doc).run()


def judge(package, walk, allowlist):
    """Lines for one crate; allowlist entries of other crates are not looked at."""
    lines = []
    for site in sorted(walk.leaks):
        for type_name in sorted(set(walk.leaks[site])):
            lines.append(f"leak: {package} {site} -> {type_name}")
    listed = {site for crate, site, _ in allowlist if crate == package}
    for site in sorted(walk.c_void - listed):
        lines.append(f"c_void: {package} {site}")
    for site in sorted(listed - walk.c_void):
        lines.append(f"c_void: {package} {site} is in the allowlist but not on the public surface")
    return lines


def cmd_targets():
    targets = {}
    for path in sorted(INSTRUCTION_DIR.glob("*.txt")):
        package = path.stem
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.strip() == f"--out crates/{package}/src/bindings.rs":
                targets[package] = None
    r = subprocess.run(
        ["cargo", "metadata", "--offline", "--no-deps", "--format-version", "1"],
        cwd=ROOT,
        capture_output=True,
    )
    if r.returncode:
        fail(f"cargo metadata exited with code {r.returncode}")
    packages = {p["name"]: p for p in json.loads(r.stdout.decode("utf-8"))["packages"]}
    for package in targets:
        if package not in packages:
            fail(f"target: instruction names a package not in the workspace: {package}")
        libs = [t for t in packages[package]["targets"] if LIB_KINDS & set(t["kind"])]
        targets[package] = libs[0]["name"].replace("-", "_") if libs else None
    lib_targets = {p: stem for p, stem in targets.items() if stem}
    stale = sorted({crate for crate, _, _ in C_VOID_ALLOWLIST} - set(lib_targets))
    for crate in stale:
        print(f"c_void: allowlist names a crate that is not a target: {crate}")
    if stale:
        sys.exit(1)
    for package, stem in sorted(lib_targets.items()):
        print(f"{package} {stem}")


def cmd_calibrate(json_path):
    walk = walk_file(json_path)
    lines = judge(FIXTURE_PACKAGE, walk, C_VOID_ALLOWLIST)
    problems = []
    for site in sorted(FIXTURE_LEAKS - set(walk.leaks)):
        problems.append(f"calibration: expected leak not found: {site}")
    for site in sorted(set(walk.leaks) - FIXTURE_LEAKS):
        problems.append(f"calibration: unexpected leak: {site}")
    seen = set(walk.visited.values()) | {label for label, _ in walk.deferred.values()}
    for site in sorted(FIXTURE_NON_LEAKS - seen):
        problems.append(f"calibration: non-leak item not seen: {site}")
    problems += [f"calibration: unexpected {line}" for line in lines if line.startswith("c_void:")]
    for line in problems:
        print(line)
    if problems:
        sys.exit(1)
    others = sum(1 for crate, _, _ in C_VOID_ALLOWLIST if crate != FIXTURE_PACKAGE)
    print(
        f"calibration: ok ({len(FIXTURE_LEAKS)} leaks, {len(FIXTURE_NON_LEAKS)} non-leaks seen, "
        f"{others} allowlist entries of other crates not checked)"
    )


def cmd_check(pairs):
    red = False
    for pair in pairs:
        package, sep, json_path = pair.partition("=")
        if not sep:
            fail(f"expected <package>=<json>: {pair}")
        walk = walk_file(json_path)
        lines = judge(package, walk, C_VOID_ALLOWLIST)
        for line in lines:
            print(line)
        red = red or bool(lines)
        print(f"walked: {package} {len(walk.visited)} items")
    sys.exit(1 if red else 0)


def main(argv):
    if argv[:1] == ["targets"] and len(argv) == 1:
        cmd_targets()
    elif argv[:1] == ["calibrate"] and len(argv) == 2:
        cmd_calibrate(argv[1])
    elif argv[:1] == ["check"] and len(argv) > 1:
        cmd_check(argv[1:])
    else:
        fail("usage: bindings_api_guard.py targets | calibrate <json> | check <package>=<json>...")


if __name__ == "__main__":
    main(sys.argv[1:])
