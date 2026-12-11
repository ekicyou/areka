#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""ヒープの記録から Extents の段を経路と寿命に分ける道具の入口（核は `heap_map.py`）。

    python tools/perf/heap-map.py <heap.etl> --out <dir> [--symbol-path <dir>] [--step-gap-sec 5] [--bins 2,4,...,21]
        [--no-stack | --run-dir <dir>]
    python tools/perf/heap-map.py --selftest
    python tools/perf/heap-map.py --dump <dumper.txt> --tracestats <tracestats.txt> --out <dir> [...]

ETL からは `xperf -a tracestats` と `xperf -symbols -a dumper` を 1 回ずつ起こし、dumper の出力を流し読みする
（20 分の窓で 10 億行規模なので全部を持たない）。`--dump` は書き出し済みの dumper の文字を読み直す。
`--out` の下に段・留め具・Extents・要約の 4 つのファイルを UTF-8 で書き、端末には ASCII で高々 2 行の進みと
最後の 1 行 `HEAP-MAP RESULT ...` だけを出す。
終了コード: 0 読めた／1 xperf が非 0・記録が読めない／3 引数の誤り・`--out` が既に在る・ETL から読む時に
`--out` が作業木の `target\\` の外／4 地図に要る出来事の欠けか失った buffer・event が 0 でない（ファイルは書かない）。
`--no-stack` は経路を取らない記録を読む。`Stack` を要る種類から外すだけで、段・Extents・留め具は同じ規則で出し、
帰し方は全部経路なしになる。
`--run-dir` は `run.log` と `heap-trace.txt` の在る走りのフォルダ。`tracestats` の `Start time (UTC)` で記録の時刻を
`run.log` のトークへ合わせ、生き残り・トークのまとめ・経路の 3 つのファイルを足し、`HEAP-MAP RESULT` の末尾に数の欄を足す。
"""

from __future__ import annotations

import argparse
import collections
import dataclasses
import math
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from collections.abc import Iterable, Iterator
from datetime import datetime
from pathlib import Path

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import heap_map  # noqa: E402
import heap_talks  # noqa: E402

EXIT_OK, EXIT_XPERF, EXIT_BAD_ARGS, EXIT_INCOMPLETE = 0, 1, 3, 4
REPO_ROOT = Path(__file__).resolve().parents[2]
XPERF_DEFAULT_PATH = r"C:\Program Files (x86)\Windows Kits\10\Windows Performance Toolkit\xperf.exe"
STEPS_FILE, PINS_FILE = "heap-map-steps.txt", "heap-map-pins.txt"
EXTENTS_FILE, SUMMARY_FILE = "heap-map-extents.txt", "heap-map-summary.txt"
OUTPUT_FILES = (STEPS_FILE, PINS_FILE, EXTENTS_FILE, SUMMARY_FILE)
SURVIVORS_FILE, TALKS_FILE, STACKS_FILE = "heap-map-survivors.txt", "heap-map-talks.txt", "heap-map-stacks.txt"
RUN_LOG, HEAP_TRACE = "run.log", "heap-trace.txt"
#: 地図に要る出来事（領域の確定・返却、塊の確保・解放、経路）。頭の行が無ければ欠け。
REQUIRED_KINDS = ("HeapAlloc", "HeapFree", "HeapExtend", "HeapContract", "Stack")
#: 窓に必ず出る種類。頭の行があっても 0 件なら欠け（`-stackwalk` を付け忘れた記録など）。
NONZERO_KINDS = ("HeapAlloc", "Stack")
STACK_COLUMN = 23 - len("Stack")
_LOST = re.compile(r"^Total # Lost (Buffers|Events)\s*:\s*(\d+)\s*$", re.M)
NA = "-"


class ToolError(Exception):
    def __init__(self, code: int, message: str) -> None:
        super().__init__(message)
        self.code = code


class _Parser(argparse.ArgumentParser):
    def error(self, message: str):  # type: ignore[override]
        raise ToolError(EXIT_BAD_ARGS, f"bad arguments: {message}")


def _ascii(text: object) -> str:
    return str(text).encode("ascii", "backslashreplace").decode("ascii")


def _bins(text: str) -> list[float]:
    try:
        return [float(v) for v in text.split(",")]
    except ValueError:
        raise argparse.ArgumentTypeError(f"not a comma list of minutes: {text}") from None


def read_lost(text: str) -> tuple[int, int]:
    found = dict(_LOST.findall(text))
    if set(found) != {"Buffers", "Events"}:
        raise ToolError(EXIT_XPERF, "tracestats has no 'Total # Lost Buffers/Events' lines")
    return int(found["Buffers"]), int(found["Events"])


def read_headers(lines: Iterator[str]) -> dict[str, tuple[str, ...]]:
    """`BeginHeader` から `EndHeader` までを読み、種類ごとの欄の名前を返す（値の行の手前で止まる）。"""
    headers: dict[str, tuple[str, ...]] = {}
    inside = False
    for line in lines:
        text = line.strip()
        if text == "BeginHeader":
            inside = True
        elif text == "EndHeader":
            return headers
        elif inside and text:
            kind, names = heap_map.parse_header_line(text)
            headers[kind] = names
    raise ToolError(EXIT_XPERF, "dumper output has no BeginHeader/EndHeader block")


def scan(lines: Iterable[str], headers: dict[str, tuple[str, ...]], hm: heap_map.HeapMap) -> tuple[int, float]:
    """値の行を地図へ足す。(読んだ行の数, 最後の出来事の時刻 ms)。"""
    count = skipped = 0
    last_ms = 0.0
    add_stack = hm.add_stack
    targets = hm.stack_targets()
    parse = heap_map.parse_dumper_line
    for line in lines:
        count += 1
        # 行の大半が `Stack` なので、待つ確保が無ければ解かずに数えるだけ、在っても DumperEvent を作らず切る。
        # dumper は種類を 23 桁に右寄せする。寄せが違う行は下の一般の道で同じに扱われる（遅いだけ）。
        if line.startswith("Stack,", STACK_COLUMN):
            if not targets:
                skipped += 1
                continue
            _kind, ts, tid, no, _addr, frame = line.split(",", 5)
            add_stack(int(ts) / 1000, int(tid), int(no), frame.strip())
            continue
        event = parse(line, headers)
        if event is not None:
            last_ms = event.ts_ms
            hm.apply(event)
    hm.kind_counts["Stack"] += skipped
    return count, last_ms


def missing_kinds(headers: dict[str, tuple[str, ...]], counts: collections.Counter[str] | None,
                  no_stack: bool = False) -> list[str]:
    return [k for k in REQUIRED_KINDS if not (no_stack and k == "Stack")
            and (k not in headers or (counts is not None and k in NONZERO_KINDS and counts[k] == 0))]


def default_bins(last_ms: float) -> list[float]:
    """`heap-extents.txt` と同じ区切り: 2 分ごとと、窓の終わりを分で切り上げた点。"""
    end = max(1, math.ceil(last_ms / 60000))
    return [float(t) for t in range(2, end, 2)] + [float(end)]


def result_fields(code: int, steps: list[heap_map.Step] | None, lost: tuple[int, int], missing: list[str],
                  no_stack: bool, extra: dict[str, object] | None = None) -> str:
    steps = steps or []
    tail = "".join(f" {k}={v}" for k, v in (extra or {}).items())
    return (f"code={code} steps={len(steps)} areka_steps={sum(s.attributed_to == 'areka' for s in steps)} "
            f"external_steps={sum(s.attributed_to == 'external' for s in steps)} "
            f"unpinned_steps={sum(s.unpinned for s in steps)} no_stack_steps={sum(s.no_stack for s in steps)} "
            f"lost_buffers={lost[0]} lost_events={lost[1]} missing={','.join(missing) or 'none'} "
            f"no_stack_mode={int(no_stack)}{tail}")


def _xperf() -> str:
    found = shutil.which("xperf")
    if found:
        return found
    if Path(XPERF_DEFAULT_PATH).is_file():
        return XPERF_DEFAULT_PATH
    raise ToolError(EXIT_XPERF, "xperf.exe not found (PATH or Windows Performance Toolkit)")


def _xperf_env(symbol_path: Path | None) -> dict[str, str]:
    env = dict(os.environ)
    if symbol_path is not None:
        env["_NT_SYMBOL_PATH"] = str(symbol_path)
    env.setdefault("_NT_SYMBOL_PATH", str(REPO_ROOT / "target" / "release"))
    # 省くと xperf はドライブの直下の \SymCache に書く。
    env.setdefault("_NT_SYMCACHE_PATH", str(REPO_ROOT / "target" / "perf" / "symcache"))
    return env


class _Dumper:
    """`xperf -symbols -a dumper` を起こし、標準出力を行で流す。標準エラーは詰まらないよう別のスレッドで読み捨てる。"""

    def __init__(self, xperf: str, etl: Path, env: dict[str, str]) -> None:
        self.proc = subprocess.Popen([xperf, "-i", str(etl), "-symbols", "-quiet", "-a", "dumper"],
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env,
                                     encoding="utf-8", errors="replace", bufsize=1 << 20)
        self.err_tail: collections.deque[str] = collections.deque(maxlen=5)
        self._drain = threading.Thread(target=lambda: self.err_tail.extend(self.proc.stderr), daemon=True)
        self._drain.start()

    def close(self, *, kill: bool) -> int:
        if kill and self.proc.poll() is None:
            self.proc.kill()
        self.proc.stdout.close()
        code = self.proc.wait()
        self._drain.join(timeout=5)
        return code


def _progress(text: str) -> None:
    print(f"HEAP-MAP {_ascii(text)}", flush=True)


def _summary(fields: str, hm: heap_map.HeapMap, args: argparse.Namespace, bins: list[float]) -> str:
    lines = [f"HEAP-MAP RESULT {fields}",
             f"source={'etl' if args.etl else 'dump'} step_gap_sec={args.step_gap_sec:g} "
             f"bins={','.join(f'{b:g}' for b in bins)}",
             "extents=sum(HeapExtend.CommittedSize)-sum(HeapContract.DeCommitSize) (HeapCommit/HeapDecommit not added)",
             "step=HeapExtend ranges within step_gap_sec of the previous one",
             "attribution=pins (live at window end) else blocks at the range's peak fill; unknown counts as areka"]
    lines += [f"kind {kind}={n}" for kind, n in sorted(hm.kind_counts.items())]
    return "".join(line + "\n" for line in lines)


def _parse_args(argv: list[str]) -> argparse.Namespace:
    parser = _Parser(prog="heap-map.py")
    parser.add_argument("etl", type=Path, nargs="?")
    parser.add_argument("--dump", type=Path)
    parser.add_argument("--tracestats", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--symbol-path", type=Path)
    parser.add_argument("--step-gap-sec", type=float, default=5.0)
    parser.add_argument("--bins", type=_bins)
    parser.add_argument("--no-stack", action="store_true")
    parser.add_argument("--run-dir", type=Path)
    args = parser.parse_args(argv)
    if (args.etl is None) == (args.dump is None):
        parser.error("give exactly one of <heap.etl> or --dump")
    if args.dump is not None and args.tracestats is None:
        parser.error("--dump needs --tracestats")
    if args.etl is not None and args.tracestats is not None:
        parser.error("--tracestats is only for --dump (the ETL path runs xperf -a tracestats)")
    if args.step_gap_sec < 0:
        parser.error("--step-gap-sec must be >= 0")
    if args.out.exists():
        parser.error(f"--out already exists: {args.out}")
    src = args.etl or args.dump
    if not src.is_file() or (args.tracestats is not None and not args.tracestats.is_file()):
        parser.error(f"input not found: {src}")
    if args.run_dir is not None:
        if args.no_stack:
            parser.error("--run-dir needs stacks (not with --no-stack)")
        if not all((args.run_dir / name).is_file() for name in (RUN_LOG, HEAP_TRACE)):
            parser.error(f"--run-dir must hold {RUN_LOG} and {HEAP_TRACE}: {args.run_dir}")
    if args.etl is not None and not args.out.resolve().is_relative_to(REPO_ROOT / "target"):
        parser.error(f"--out must be under {REPO_ROOT / 'target'} when reading an ETL")
    return args


@dataclasses.dataclass(frozen=True)
class _Talks:
    base: heap_talks.TimeBase
    starts: list[heap_talks.TalkMark]
    dones: list[datetime]
    meta: heap_talks.TraceMeta
    #: 記録の頭より後のトークと始まりの ms（時刻の順）。窓の中のトークはこの頭の部分。
    after_start: list[tuple[heap_talks.TalkMark, float]]


def read_talks(run_dir: Path, tracestats_text: str) -> tuple[_Talks | None, list[str]]:
    """記録を読む前に決まる時刻の対応とトークの区切り。欠けがあれば (None, 欠けの名前)。"""
    missing: list[str] = []
    start = heap_talks.read_etl_start(tracestats_text)
    if start is None:
        missing.append(heap_talks.MISSING_ETL_START)
    starts, dones = heap_talks.read_talk_marks((run_dir / RUN_LOG).read_text(encoding="utf-8", errors="replace"))
    if not starts:
        missing.append(heap_talks.MISSING_TALK_MARKS)
    meta = heap_talks.read_trace_meta((run_dir / HEAP_TRACE).read_text(encoding="utf-8", errors="replace"))
    if meta is None:
        missing.append(heap_talks.MISSING_TIME_ALIGNMENT)
    if missing:
        return None, missing
    base = heap_talks.TimeBase.from_start(start)
    after = sorted(((s, t) for s in starts if (t := base.to_ms(s.utc)) > 0), key=lambda p: p[1])
    return _Talks(base, starts, dones, meta, after), []


def _talk_texts(hm: heap_map.HeapMap, talks: _Talks) -> tuple[dict[str, str], dict[str, object], list[str]]:
    """読み終えた地図から 3 つの書き出しと RESULT の末尾の欄（`read_sec` を除く）。欠けがあれば空と欠けの名前。"""
    last_ms = hm.last_event_ms()
    missing = heap_talks.check_alignment(talks.base, talks.meta, last_ms)
    window = [p for p in talks.after_start if p[1] <= last_ms]
    markers = hm.marker_times(heap_talks.script_receive_marker(heap_talks.SCRIPT_RECEIVE_FUNCTION))[:len(window)]
    base, zero = heap_talks.check_zero(talks.base, [s for s, _ in window], markers)
    cycles = heap_talks.cycles_in_window(base, talks.starts, talks.dones, last_ms)
    missing += heap_talks.check_talks(cycles)
    if missing:
        return {}, {}, missing
    survivors = hm.survivors()
    groups = heap_talks.group_survivors(survivors, cycles)
    path_live = heap_talks.group_path_live(hm)
    frees = hm.prewindow_frees()
    stack_ids = {s.stack_id for s in survivors if s.stack_id is not None} | {m.stack_id for m in hm.draw_marks()}
    texts = {SURVIVORS_FILE: heap_talks.render_survivors(hm, base, cycles, talks.meta, zero),
             TALKS_FILE: heap_talks.render_talks(groups, path_live, cycles, frees),
             STACKS_FILE: heap_talks.render_stacks(hm, stack_ids)}
    return texts, dict(heap_talks.counts(groups, path_live, survivors, frees, cycles)), []


def run(args: argparse.Namespace) -> int:
    read_started = time.perf_counter()
    dumper: _Dumper | None = None
    if args.etl is not None:
        xperf = _xperf()
        env = _xperf_env(args.symbol_path)
        stats = subprocess.run([xperf, "-i", str(args.etl), "-quiet", "-a", "tracestats"], capture_output=True,
                               env=env, encoding="utf-8", errors="replace")
        if stats.returncode != 0:
            raise ToolError(EXIT_XPERF, f"xperf tracestats failed (code={stats.returncode}): {stats.stderr.strip()}")
        stats_text = stats.stdout
        lost = read_lost(stats_text)
        talks, talk_missing = (None, []) if args.run_dir is None else read_talks(args.run_dir, stats_text)
        dumper = _Dumper(xperf, args.etl, env)
        lines: Iterator[str] = iter(dumper.proc.stdout)
    else:
        try:
            stats_text = args.tracestats.read_text(encoding="utf-8", errors="replace")
            lost = read_lost(stats_text)
            talks, talk_missing = (None, []) if args.run_dir is None else read_talks(args.run_dir, stats_text)
            dump_file = args.dump.open(encoding="utf-8", errors="replace", buffering=1 << 20)
        except OSError as exc:
            raise ToolError(EXIT_XPERF, f"cannot read input: {exc}") from None
        lines = iter(dump_file)
    if talks is None:
        hm = heap_map.HeapMap()
    else:
        hm = heap_map.HeapMap(snapshot_ms=heap_talks.snapshot_times(talks.base, talks.starts, 0.0),
                              talk_starts_ms=[t for _, t in talks.after_start])
    scanned = False
    try:
        headers = read_headers(lines)
        missing = missing_kinds(headers, None, args.no_stack) + talk_missing
        if missing or any(lost):
            return _finish(EXIT_INCOMPLETE, None, lost, missing, NA, args.no_stack)
        _progress(f"READ source={'etl' if dumper else 'dump'}")
        started, cpu_started = time.perf_counter(), time.process_time()
        count, last_ms = scan(lines, headers, hm)
        sec = time.perf_counter() - started
        cpu_sec = time.process_time() - cpu_started
        scanned = True
        _progress(f"SCANNED lines={count} sec={sec:.1f} lines_per_sec={count / sec if sec else 0:.0f} "
                  f"cpu_sec={cpu_sec:.1f}")
    finally:
        if dumper is None:
            dump_file.close()
        else:
            code = dumper.close(kill=not scanned)
    if dumper is not None and code != 0:
        raise ToolError(EXIT_XPERF, f"xperf dumper failed (code={code}): {' | '.join(dumper.err_tail).strip()}")
    missing = missing_kinds(headers, hm.kind_counts, args.no_stack)
    talk_texts: dict[str, str] = {}
    extra: dict[str, object] | None = None
    if talks is not None and not missing:
        talk_texts, extra, missing = _talk_texts(hm, talks)
    if missing:
        return _finish(EXIT_INCOMPLETE, None, lost, missing, NA, args.no_stack)
    steps = hm.steps(args.step_gap_sec)
    bins = args.bins or default_bins(last_ms)
    texts = {STEPS_FILE: heap_map.render_steps(steps), PINS_FILE: heap_map.render_pins(steps),
             EXTENTS_FILE: heap_map.render_extents(hm, bins)}
    if extra is not None:
        extra["read_sec"] = f"{time.perf_counter() - read_started:.1f}"
    fields = result_fields(EXIT_OK, steps, lost, [], args.no_stack, extra)
    texts[SUMMARY_FILE] = _summary(fields, hm, args, bins)
    texts.update(talk_texts)
    args.out.mkdir(parents=True)
    for name, text in texts.items():
        (args.out / name).write_text(text, encoding="utf-8", newline="\n")
    print(f"HEAP-MAP RESULT {fields} out={_ascii(args.out.resolve())}")
    return EXIT_OK


def _finish(code: int, steps: list[heap_map.Step] | None, lost: tuple[int, int], missing: list[str],
            out: str, no_stack: bool) -> int:
    print(f"HEAP-MAP RESULT {result_fields(code, steps, lost, missing, no_stack)} out={out}")
    return code


def main(argv: list[str]) -> int:
    if argv == ["--selftest"]:
        import heap_map_selftest

        return heap_map_selftest.main()
    try:
        return run(_parse_args(argv))
    except ToolError as exc:
        sys.stderr.write(f"heap-map: {_ascii(exc)}\n")
        return _finish(exc.code, None, (0, 0), [], NA, "--no-stack" in argv)
    except OSError as exc:
        sys.stderr.write(f"heap-map: {_ascii(exc)}\n")
        return _finish(EXIT_XPERF, None, (0, 0), [], NA, "--no-stack" in argv)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
