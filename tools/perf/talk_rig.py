#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""トークあり・なしの 2 本の走りから、トーク 1 回あたりに残る量とトークによらない 1 分あたりの増えを出す読み。

    python tools/perf/talk_rig.py --on <dir> --off <dir> [--heap-summary <file>] [--hour-per-talk-kb X]
        [--warm-sec 120] [--latter-talks-per-min X] [--name N] [--elapsed-sec N] --out <file>
    python tools/perf/talk_rig.py --selftest

走りのフォルダ（procs.csv・run.log）の読みと毎分の底・傾きは idle-breakdown.py・idle_memory.py・judge-perf.py の
関数を借りるだけで、`mem verdict` の判定の式と上限は使わない。数えるのに要る出来事が欠けたら、どの数も出さずに
終了コード 4 で欠けの種類を `missing=` に並べる。端末へは ASCII の 3 行、詳しい一覧は `--out` のファイルへ。
"""

from __future__ import annotations

import argparse
import importlib.util
import re
import sys
from dataclasses import dataclass, field
from datetime import datetime, timedelta
from pathlib import Path

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import idle_memory  # noqa: E402
from perf_lines import CpuSample, parse_fields, parse_timestamp  # noqa: E402


def _load_breakdown():
    spec = importlib.util.spec_from_file_location("idle_breakdown", _TOOLS_DIR / "idle-breakdown.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


breakdown = _load_breakdown()
judge_perf = breakdown.judge_perf

EXIT_OK, EXIT_SELFTEST_FAIL, EXIT_BAD_INPUT, EXIT_MISSING = 0, 1, 3, 4
MIN_FLOORS = 4
MATCH_TOLERANCE = 0.30
NA = "-"
EXTENTS_RE = re.compile(r"^T=\S+ extents_kb=(-?[0-9.]+)")


@dataclass(frozen=True)
class RigWindow:
    start: datetime
    end: datetime | None = None


@dataclass
class RunGrowth:
    floors: list[tuple[int, float | None]] = field(default_factory=list)
    window_min: float = 0.0
    growth_mb: float = 0.0
    talks: list[datetime] = field(default_factory=list)
    all_talks: list[datetime] = field(default_factory=list)
    origin: datetime | None = None
    missing: list[str] = field(default_factory=list)


@dataclass
class HeapFacts:
    steps: int
    lost_buffers: int
    lost_events: int
    extents_kb: float
    trace_start: datetime
    trace_stop: datetime
    steps_text: str


class BadInput(Exception):
    pass


def _ascii(text: object) -> str:
    return str(text).encode("ascii", "backslashreplace").decode("ascii")


def read_run(run: Path, warm_sec: float) -> RunGrowth:
    """温めの後の窓の毎分の private の底・回帰の増え・steady_talk の時刻。"""
    if not run.is_dir():
        raise BadInput(f"run folder not found: {run}")
    got = RunGrowth()
    try:
        log = breakdown.scan_log(run / "run.log")
    except breakdown.ToolError:
        got.missing.append("no_talks")
        return got
    launch = log.times[0]
    steady_from = (log.first_apply_at or launch) + timedelta(seconds=judge_perf.WARMUP_EXCLUDE_SEC)
    window = RigWindow(steady_from + timedelta(seconds=warm_sec))
    got.origin = launch
    got.all_talks = [at for at, name in log.talks if name == idle_memory.MEM_TALK_MARKER]
    procs = breakdown.read_procs(run / "procs.csv")
    rows = [r for r in procs or [] if r.get("process") == "areka" and r.get("_at") is not None
            and r["_at"] >= window.start and idle_memory._num(r, "private_bytes") is not None]  # type: ignore[operator]
    if not rows:
        got.missing.append("no_procs")
        return got
    bins = idle_memory._bins(rows, launch, window.start)
    usable = [b for b in bins if b.floor is not None]
    got.floors = [(b.name, b.floor) for b in bins]
    if len(usable) < MIN_FLOORS:
        got.missing.append("few_floors")
        return got
    window = RigWindow(window.start, usable[-1].start + timedelta(seconds=idle_memory.MEM_FLOOR_BIN_SEC))
    got.window_min = (window.end - window.start).total_seconds() / 60  # type: ignore[operator]
    slope = judge_perf.regression_slope_per_min([CpuSample(at=b.start, percent=b.floor) for b in usable])
    got.growth_mb = slope * got.window_min
    got.talks = [at for at in got.all_talks if window.start <= at < window.end]  # type: ignore[operator]
    return got


def _utc(text: str) -> datetime | None:
    return parse_timestamp(text.strip() + " ")


def read_heap(summary: Path, on: Path) -> HeapFacts | None:
    """経路なしの heap-map の要約・Extents・記録の窓（heap-trace.txt）。どれか読めなければ None。"""
    extents, trace = summary.parent / "heap-map-extents.txt", on / "heap-trace.txt"
    if not (summary.is_file() and extents.is_file() and trace.is_file()):
        return None
    head = summary.read_text(encoding="utf-8").splitlines()[:1]
    fields = parse_fields(head[0].removeprefix("HEAP-MAP RESULT ")) if head else {}
    meta = breakdown.read_meta(trace)
    start, stop = _utc(meta.get("trace_start_utc", "")), _utc(meta.get("trace_stop_utc", ""))
    values = [float(m.group(1)) for line in extents.read_text(encoding="utf-8").splitlines()
              if (m := EXTENTS_RE.match(line))]
    try:
        steps, lost_b, lost_e = (int(fields[k]) for k in ("steps", "lost_buffers", "lost_events"))
    except (KeyError, ValueError):
        return None
    if fields.get("code") != "0" or fields.get("missing") != "none" or not values or start is None or stop is None:
        return None
    steps_file = summary.parent / "heap-map-steps.txt"
    return HeapFacts(steps, lost_b, lost_e, values[-1], start, stop,
                     steps_file.read_text(encoding="utf-8") if steps_file.is_file() else "")


def match_hour(on_per_talk_kb: float, hour_per_talk_kb: float) -> tuple[float, bool]:
    ratio = on_per_talk_kb / hour_per_talk_kb
    return ratio, abs(ratio - 1) <= MATCH_TOLERANCE


def _parse_args(argv: list[str]) -> argparse.Namespace:
    p = argparse.ArgumentParser(prog="talk_rig.py")
    p.add_argument("--on", type=Path)
    p.add_argument("--off", type=Path)
    p.add_argument("--heap-summary", type=Path)
    p.add_argument("--hour-per-talk-kb", type=float)
    p.add_argument("--warm-sec", type=float, default=120.0)
    p.add_argument("--latter-talks-per-min", type=float)
    p.add_argument("--name", default=NA)
    p.add_argument("--elapsed-sec", default=NA)
    p.add_argument("--out", type=Path)
    p.add_argument("--selftest", action="store_true")
    return p.parse_args(argv)


def _detail(on: RunGrowth, off: RunGrowth, heap: HeapFacts | None, missing: list[str]) -> str:
    lines = [f"missing={','.join(missing) or 'none'}"]
    for tag, run in (("on", on), ("off", off)):
        lines += [f"{tag} {name}:{idle_memory._mb(floor)}" for name, floor in run.floors]
        if run.origin is not None:
            lines += [f"talk_{tag} at_sec={int((at - run.origin).total_seconds())}" for at in run.talks]
    if heap is not None:
        lines.append(f"heap trace_start={heap.trace_start.isoformat()} trace_stop={heap.trace_stop.isoformat()} "
                     f"extents_kb={heap.extents_kb:.1f}")
        lines += heap.steps_text.splitlines()
    return "".join(_ascii(line) + "\n" for line in lines)


def run(args: argparse.Namespace) -> int:
    if args.on is None or args.off is None or args.out is None:
        raise BadInput("--on, --off and --out are required")
    if args.hour_per_talk_kb is not None and args.hour_per_talk_kb <= 0:
        raise BadInput("--hour-per-talk-kb must be positive")
    on, off = read_run(args.on, args.warm_sec), read_run(args.off, args.warm_sec)
    missing = [kind for kind in ("no_procs", "few_floors") if kind in on.missing + off.missing]
    if "no_talks" in on.missing + off.missing or (not missing and len(on.talks) - len(off.talks) < 1):
        missing.insert(0, "no_talks")
    heap = None
    if args.heap_summary is not None:
        heap = read_heap(args.heap_summary, args.on)
        if heap is None:
            missing.append("heap_missing")
        elif heap.lost_buffers or heap.lost_events:
            missing.append("heap_lost")
        elif not any(heap.trace_start <= at < heap.trace_stop for at in on.all_talks):
            missing.insert(0, "no_talks")
    missing = list(dict.fromkeys(missing))

    v: dict[str, str] = dict.fromkeys(
        ("talks_on", "talks_off", "window_min", "growth_on_mb", "growth_off_mb", "per_talk_kb", "on_per_talk_kb",
         "off_per_min_kb", "predicted_slope", "steps", "extents_per_talk_kb", "lost_buffers", "lost_events",
         "match", "ratio"), NA)
    code = EXIT_MISSING if missing else EXIT_OK
    if not missing:
        n_on, n_off = len(on.talks), len(off.talks)
        per_talk = (on.growth_mb - off.growth_mb) * 1024 / (n_on - n_off)
        on_per_talk = on.growth_mb * 1024 / n_on
        off_per_min = off.growth_mb * 1024 / off.window_min
        v.update(talks_on=str(n_on), talks_off=str(n_off), window_min=f"{on.window_min:.1f}",
                 growth_on_mb=f"{on.growth_mb:.3f}", growth_off_mb=f"{off.growth_mb:.3f}",
                 per_talk_kb=f"{per_talk:.1f}", on_per_talk_kb=f"{on_per_talk:.1f}",
                 off_per_min_kb=f"{off_per_min:.2f}")
        if args.latter_talks_per_min is not None:
            v["predicted_slope"] = f"{(per_talk * args.latter_talks_per_min + off_per_min) / 1024:.4f}"
        if heap is not None:
            n_trace = sum(heap.trace_start <= at < heap.trace_stop for at in on.all_talks)
            v.update(steps=str(heap.steps), extents_per_talk_kb=f"{heap.extents_kb / n_trace:.1f}",
                     lost_buffers=str(heap.lost_buffers), lost_events=str(heap.lost_events))
        if args.hour_per_talk_kb is not None:
            ratio, inside = match_hour(on_per_talk, args.hour_per_talk_kb)
            v.update(ratio=f"{ratio:.2f}", match="yes" if inside else "no")

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(_detail(on, off, None if missing else heap, missing), encoding="utf-8", newline="\n")
    print(f"TALK-RIG SPLIT talks_on={v['talks_on']} talks_off={v['talks_off']} window_min={v['window_min']} "
          f"growth_on_mb={v['growth_on_mb']} growth_off_mb={v['growth_off_mb']}")
    print(f"TALK-RIG HEAP steps={v['steps']} extents_per_talk_kb={v['extents_per_talk_kb']} "
          f"lost_buffers={v['lost_buffers']} lost_events={v['lost_events']}")
    print(f"TALK-RIG RESULT code={code} name={_ascii(args.name)} elapsed_sec={_ascii(args.elapsed_sec)} "
          f"talks_on={v['talks_on']} talks_off={v['talks_off']} per_talk_kb={v['per_talk_kb']} "
          f"on_per_talk_kb={v['on_per_talk_kb']} off_per_min_kb={v['off_per_min_kb']} "
          f"predicted_slope={v['predicted_slope']} steps={v['steps']} "
          f"extents_per_talk_kb={v['extents_per_talk_kb']} lost_buffers={v['lost_buffers']} "
          f"lost_events={v['lost_events']} match={v['match']} ratio={v['ratio']} "
          f"missing={','.join(missing) or 'none'} out={_ascii(args.out.resolve())}")
    return code


def main(argv: list[str]) -> int:
    try:
        args = _parse_args(argv)
    except SystemExit:
        return EXIT_BAD_INPUT
    if args.selftest:
        import talk_rig_selftest
        return EXIT_SELFTEST_FAIL if talk_rig_selftest.main() else EXIT_OK
    try:
        return run(args)
    except (BadInput, breakdown.ToolError) as exc:
        sys.stderr.write(f"[talk-rig] {_ascii(exc)}\n")
        print(f"TALK-RIG RESULT code={EXIT_BAD_INPUT} missing=- out=-")
        return EXIT_BAD_INPUT


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
