#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""`talk_rig` の自己較正（合成の走りのフォルダで期待の数をそのまま再現する）。

    python tools/perf/talk_rig_selftest.py

走りのフォルダは `idle_memory_selftest._write_run` で作る（起動 T0・定常は T0+60 秒から・
毎分の底を渡す）。温め 120 秒の後の窓は T0+180 秒から。
"""

from __future__ import annotations

import contextlib
import io
import sys
from datetime import timedelta
from pathlib import Path

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import idle_memory_selftest as base  # noqa: E402
import perf_selftest_common as common  # noqa: E402
import talk_rig  # noqa: E402

MINUTES = 12
# 窓（T0+180〜T0+780・10 分）の外に 1 回ずつ置き、数えないことも確かめる。
ON_TALKS = (100, *range(200, 780, 30), 790)
OFF_TALKS = (100, 250, 400, 550, 700)
SUMMARY_OK = ("HEAP-MAP RESULT code=0 steps=3 areka_steps=1 external_steps=2 unpinned_steps=0 no_stack_steps=3 "
              "lost_buffers=0 lost_events=0 missing=none\n")


def _runs(work: Path, on_talks: tuple[int, ...] = ON_TALKS, off_minutes: int = MINUTES) -> tuple[Path, Path]:
    on, off = work / "on", work / "off"
    base._write_run(on, "rig", [80 + 0.1 * k for k in range(MINUTES)],
                    talks=tuple((s, "steady_talk") for s in on_talks))
    base._write_run(off, "rig", [80 + 0.02 * k for k in range(off_minutes)],
                    talks=tuple((s, "steady_talk") for s in OFF_TALKS))
    return on, off


def _heap(on: Path, summary: str = SUMMARY_OK) -> Path:
    hm = on / "heap-map"
    hm.mkdir()
    (hm / "heap-map-summary.txt").write_text(summary, encoding="utf-8")
    (hm / "heap-map-extents.txt").write_text("T=2 extents_kb=64.0 live_kb=1.0\nT=5 extents_kb=192.0 live_kb=2.0\n",
                                             encoding="utf-8")
    (hm / "heap-map-steps.txt").write_text("step 1 synthetic\n", encoding="utf-8")
    stamp = lambda sec: (base.T0 + timedelta(seconds=sec)).strftime("%Y-%m-%dT%H:%M:%S.000Z")  # noqa: E731
    (on / "heap-trace.txt").write_text(f"trace_start_utc = {stamp(300)}\ntrace_stop_utc = {stamp(600)}\n",
                                       encoding="utf-8")
    return hm / "heap-map-summary.txt"


def _call(args: list[str]) -> tuple[int, list[str]]:
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        code = talk_rig.main(args)
    return code, buf.getvalue().splitlines()


def _fields(line: str) -> dict[str, str]:
    return dict(part.split("=", 1) for part in line.split()[2:] if "=" in part)


def _expect(ng: list[str], case: str, code: int, lines: list[str], want_code: int, want: dict[str, str]) -> None:
    if code != want_code:
        ng.append(f"{case}: exit code want {want_code} got {code}")
    if len(lines) != 3 or not all(line.isascii() for line in lines):
        ng.append(f"{case}: want 3 ASCII lines got {lines!a}")
        return
    heads = [" ".join(line.split()[:2]) for line in lines]
    if heads != ["TALK-RIG SPLIT", "TALK-RIG HEAP", "TALK-RIG RESULT"]:
        ng.append(f"{case}: line heads {heads!a}")
    got = {**_fields(lines[0]), **_fields(lines[1]), **_fields(lines[2])}
    for key, value in want.items():
        if got.get(key) != value:
            ng.append(f"{case}: {key} want {value} got {got.get(key)!a}")


NUMBERS_HIDDEN = {k: "-" for k in ("talks_on", "talks_off", "per_talk_kb", "on_per_talk_kb", "off_per_min_kb",
                                   "predicted_slope", "steps", "extents_per_talk_kb", "growth_on_mb", "match")}


def run_cases(ng: list[str]) -> None:
    with common.work_dir("talk-rig-") as work:
        on, off = _runs(work / "ok")
        summary = _heap(on)
        detail = work / "ok" / "talk-rig-detail.txt"
        args = ["--on", str(on), "--off", str(off), "--heap-summary", str(summary), "--out", str(detail),
                "--name", "rig-1", "--elapsed-sec", "840", "--latter-talks-per-min", "2"]
        # あり 20 回・10 分で 1.0 MB、なし 4 回で 0.2 MB: (1.0-0.2)*1024/16、1.0*1024/20、0.2*1024/10。
        # 記録の窓 T0+300〜T0+600 のトーク 10 回で extents 192 KB。見込み (51.2*2+20.48)/1024。
        ok = {"code": "0", "name": "rig-1", "elapsed_sec": "840", "talks_on": "20", "talks_off": "4",
              "window_min": "10.0", "growth_on_mb": "1.000", "growth_off_mb": "0.200", "per_talk_kb": "51.2",
              "on_per_talk_kb": "51.2", "off_per_min_kb": "20.48", "predicted_slope": "0.1200", "steps": "3",
              "extents_per_talk_kb": "19.2", "lost_buffers": "0", "lost_events": "0", "missing": "none"}
        code, lines = _call(args + ["--hour-per-talk-kb", "40"])
        _expect(ng, "match_inside", code, lines, 0, {**ok, "match": "yes", "ratio": "1.28"})
        text = detail.read_text(encoding="utf-8") if detail.is_file() else ""
        for needle in ("on 3:80.200", "off 12:80.220", "step 1 synthetic", "talk_on at_sec=200"):
            if needle not in text:
                ng.append(f"detail: {needle!a} not in talk-rig-detail.txt")
        code, lines = _call(args + ["--hour-per-talk-kb", "39"])
        _expect(ng, "match_outside", code, lines, 0, {"match": "no", "ratio": "1.31"})
        code, lines = _call(["--on", str(on), "--off", str(off), "--out", str(detail)])
        _expect(ng, "no_heap_no_hour", code, lines, 0,
                {"per_talk_kb": "51.2", "steps": "-", "extents_per_talk_kb": "-", "lost_buffers": "-",
                 "match": "-", "ratio": "-", "predicted_slope": "-", "name": "-", "elapsed_sec": "-"})

        on, off = _runs(work / "no_procs")
        (on / "procs.csv").unlink()
        code, lines = _call(["--on", str(on), "--off", str(off), "--out", str(work / "d1.txt")])
        _expect(ng, "no_procs", code, lines, 4, {**NUMBERS_HIDDEN, "missing": "no_procs"})

        on, off = _runs(work / "few", off_minutes=5)
        code, lines = _call(["--on", str(on), "--off", str(off), "--out", str(work / "d2.txt")])
        _expect(ng, "few_floors", code, lines, 4, {**NUMBERS_HIDDEN, "missing": "few_floors"})

        on, off = _runs(work / "no_talks", on_talks=OFF_TALKS)
        code, lines = _call(["--on", str(on), "--off", str(off), "--out", str(work / "d3.txt")])
        _expect(ng, "no_talks", code, lines, 4, {**NUMBERS_HIDDEN, "missing": "no_talks"})

        on, off = _runs(work / "lost")
        summary = _heap(on, SUMMARY_OK.replace("lost_buffers=0", "lost_buffers=2"))
        code, lines = _call(["--on", str(on), "--off", str(off), "--heap-summary", str(summary),
                             "--out", str(work / "d4.txt")])
        _expect(ng, "heap_lost", code, lines, 4, {**NUMBERS_HIDDEN, "missing": "heap_lost", "lost_buffers": "-"})

        on, off = _runs(work / "heap_missing")
        code, lines = _call(["--on", str(on), "--off", str(off), "--heap-summary", str(on / "nothing.txt"),
                             "--out", str(work / "d5.txt")])
        _expect(ng, "heap_missing", code, lines, 4, {**NUMBERS_HIDDEN, "missing": "heap_missing"})

        code, lines = _call(["--on", str(work / "absent"), "--off", str(off), "--out", str(work / "d6.txt")])
        if code != 3:
            ng.append(f"bad_input: exit code want 3 got {code}")


def main() -> int:
    failures: list[str] = []
    run_cases(failures)
    for item in failures:
        sys.stderr.write(f"[selftest] NG {item}\n")
    print(f"TALK-RIG selftest code={1 if failures else 0} ng={len(failures)}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
