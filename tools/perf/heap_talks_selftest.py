#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""`heap_talks` のトークの読みの自己試験（時刻の読み・区切り・範囲・0 の合わせ・周期の境・欠け）。

    python tools/perf/heap_talks_selftest.py

xperf もファイルも使わない。各ケースは `run_cases(failures)` に並び、違いを `failures` へ足す。
"""

from __future__ import annotations

import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import heap_talks  # noqa: E402
from heap_talks import TalkMark, TimeBase, TraceMeta  # noqa: E402

START_TEXT = "2026/12/06:22:43:45.1605020"
START = datetime(2026, 12, 6, 22, 43, 45, 160502, tzinfo=timezone.utc)
TRACESTATS = f"""Trace File : heap.etl
Total # Lost Buffers : 0
Total # Lost Events  : 0
Start time (UTC)     : {START_TEXT}
Clock type           : PerfCounter

Trace 0:
    Start time (UTC) : 2026/12/06:22:43:59.0000000
"""


def _check(failures: list[str], case: str, got: object, want: object) -> None:
    if got != want:
        failures.append(f"{case}: got={got!r} want={want!r}")


def _at(sec: float) -> datetime:
    return START + timedelta(microseconds=round(sec * 1_000_000))


def _base() -> TimeBase:
    start = heap_talks.read_etl_start(TRACESTATS)
    assert start is not None
    return TimeBase.from_start(start)


def _talks(*secs: float) -> list[TalkMark]:
    return [TalkMark(i + 1, _at(s)) for i, s in enumerate(secs)]


def case_etl_start(failures: list[str]) -> None:
    base = _base()
    _check(failures, "etl_start.utc", base.etl_start_utc, START)
    _check(failures, "etl_start.to_ms", base.to_ms(_at(1.0)), 1000.0)
    _check(failures, "etl_start.to_utc", base.to_utc(1000.0), _at(1.0))
    sub = heap_talks.read_etl_start(TRACESTATS.replace(START_TEXT, "2026/12/06:22:43:45.1605027", 1))
    assert sub is not None
    _check(failures, "etl_start.100ns", round(TimeBase.from_start(sub).to_ms(_at(1.0)), 4), 999.9993)
    _check(failures, "etl_start.missing", heap_talks.read_etl_start("Total # Lost Buffers : 0\n"), None)
    _check(failures, "etl_start.bad", heap_talks.read_etl_start("Start time (UTC) : soon\n"), None)


def case_talk_marks(failures: list[str]) -> None:
    log = "\n".join([
        '2026-12-06T22:44:00.000000Z  INFO kanade: start event="steady_talk" talk_id=7 origin="timer"',
        '  continuation event="steady_talk" talk_id=99',
        '2026-12-06T22:44:01.500000Z  INFO kanade: replace event="steady_talk_replace" talk_id=8',
        '\x1b[2m2026-12-06T22:44:05.250001Z\x1b[0m  INFO kanade: done event="steady_talk_done"',
        '2026-12-06T22:44:05.300000Z  INFO kanade: close event="steady_talk_done_close"',
        '2026-12-06T22:44:20.000000Z  INFO kanade: start event="steady_talk" talk_id=9 origin="mouse"',
        '2026-12-06T22:44:21.000000Z  INFO kanade: start event="steady_talk"',
    ])
    starts, dones = heap_talks.read_talk_marks(log)
    _check(failures, "talk_marks.starts", starts, [
        TalkMark(7, datetime(2026, 12, 6, 22, 44, 0, tzinfo=timezone.utc)),
        TalkMark(9, datetime(2026, 12, 6, 22, 44, 20, tzinfo=timezone.utc)),
        TalkMark(None, datetime(2026, 12, 6, 22, 44, 21, tzinfo=timezone.utc)),
    ])
    _check(failures, "talk_marks.dones", dones, [datetime(2026, 12, 6, 22, 44, 5, 250001, tzinfo=timezone.utc)])
    _check(failures, "talk_marks.empty", heap_talks.read_talk_marks("no talks\n"), ([], []))


def case_trace_meta(failures: list[str]) -> None:
    text = ("areka_start_utc = 2026-12-06T22:42:40.000Z\ntrace_start_utc = 2026-12-06T22:43:48.009Z\n"
            "stop_request_utc = 2026-12-06T22:53:50.100Z\ntrace_stop_utc = 2026-12-06T22:53:52.500Z\n")
    _check(failures, "trace_meta.read", heap_talks.read_trace_meta(text), TraceMeta(
        datetime(2026, 12, 6, 22, 43, 48, 9000, tzinfo=timezone.utc),
        datetime(2026, 12, 6, 22, 53, 52, 500000, tzinfo=timezone.utc)))
    _check(failures, "trace_meta.dash", heap_talks.read_trace_meta(text.replace("22:53:52.500Z", "-")), None)
    _check(failures, "trace_meta.none", heap_talks.read_trace_meta(""), None)


def case_alignment(failures: list[str]) -> None:
    base = _base()
    ok = TraceMeta(_at(2.85), _at(605.0))
    _check(failures, "alignment.ok", heap_talks.check_alignment(base, ok, 600_000.0), [])
    _check(failures, "alignment.edges", heap_talks.check_alignment(base, TraceMeta(_at(0.0), _at(600.0)), 600_000.0), [])
    _check(failures, "alignment.limit", heap_talks.check_alignment(base, TraceMeta(_at(600.0), _at(700.0)), 1.0), [])
    for name, meta, last in (("before_start", TraceMeta(_at(-0.001), _at(605.0)), 600_000.0),
                             ("late_start", TraceMeta(_at(600.001), _at(1300.0)), 600_000.0),
                             ("events_after_stop", ok, 605_001.0)):
        _check(failures, f"alignment.{name}", heap_talks.check_alignment(base, meta, last), ["time_alignment"])


def case_zero(failures: list[str]) -> None:
    base = _base()
    talks = _talks(30.0, 90.0, 150.0, 210.0)
    got, zero = heap_talks.check_zero(base, talks, [30_100.0, 90_200.0, None, 210_300.0])
    _check(failures, "zero.as_is.base", got, base)
    _check(failures, "zero.as_is.check", zero, heap_talks.ZeroCheck(True, 3, 200.0, 200.0))
    got, zero = heap_talks.check_zero(base, talks, [32_000.0, 91_900.0, 152_100.0, 212_000.0])
    _check(failures, "zero.shift.source", (got.source, got.offset_ms), ("tracestats+marker", 2000.0))
    _check(failures, "zero.shift.to_ms", got.to_ms(talks[0].utc), 32_000.0)
    _check(failures, "zero.shift.to_utc", got.to_utc(32_000.0), talks[0].utc)
    _check(failures, "zero.shift.check", zero, heap_talks.ZeroCheck(True, 4, 2000.0, 200.0))
    got, zero = heap_talks.check_zero(base, talks, [35_000.0, None, None, 215_000.0])
    _check(failures, "zero.few.base", got, base)
    _check(failures, "zero.few.check", zero, heap_talks.ZeroCheck(False, 2, None, None))


def case_cycles(failures: list[str]) -> None:
    base = _base()
    starts = _talks(-10.0, 30.0, 90.0, 150.0)
    dones = [_at(-5.0), _at(35.0), _at(156.0)]
    cycles = heap_talks.cycles_in_window(base, starts, dones, 200_000.0)
    _check(failures, "cycles.list", cycles, [
        heap_talks.Cycle(0, None, 0.0, None),
        heap_talks.Cycle(1, 2, 30_000.0, 35_000.0),
        heap_talks.Cycle(2, 3, 90_000.0, None),
        heap_talks.Cycle(3, 4, 150_000.0, 156_000.0),
    ])
    _check(failures, "cycles.missing", heap_talks.check_talks(cycles), [])
    for t_ms, want in ((0.0, 0), (29_999.999, 0), (30_000.0, 1), (89_999.0, 1), (90_000.0, 2),
                       (150_000.0, 3), (199_999.0, 3)):
        _check(failures, f"cycle_of.{t_ms}", heap_talks.cycle_of(cycles, t_ms), want)
    _check(failures, "cycles.head_talk", [c.start_ms for c in heap_talks.cycles_in_window(
        base, _talks(0.0, 30.0), [], 60_000.0)], [0.0, 30_000.0])
    _check(failures, "cycles.edges", heap_talks.cycles_in_window(base, _talks(30.0, 60.0), [_at(30.0)], 60_000.0), [
        heap_talks.Cycle(0, None, 0.0, None),
        heap_talks.Cycle(1, 1, 30_000.0, 30_000.0),
        heap_talks.Cycle(2, 2, 60_000.0, None),
    ])


def case_two_talks(failures: list[str]) -> None:
    base = _base()
    cycles = heap_talks.cycles_in_window(base, _talks(30.0, 90.0, 400.0), [], 200_000.0)
    _check(failures, "two_talks.count", len(cycles), 3)
    _check(failures, "two_talks.missing", heap_talks.check_talks(cycles), ["talks_in_window"])


def case_snapshots(failures: list[str]) -> None:
    base = _base()
    _check(failures, "snapshots", heap_talks.snapshot_times(base, _talks(-10.0, 30.0, 90.0), 0.0),
           [25_000.0, 85_000.0])


def case_marker(failures: list[str]) -> None:
    is_marker = heap_talks.script_receive_marker("kanade::talk::receive_script")
    tail = heap_talks.script_receive_marker("receive_script")
    hit = ("ntdll.dll!RtlAllocateHeap", "areka.exe!alloc::raw_vec::finish_grow",
           "areka.exe!areka_kanade::kanade::talk::receive_script", "areka.exe!main")
    _check(failures, "marker.qualified", is_marker(hit), True)
    _check(failures, "marker.tail", tail(hit), True)
    _check(failures, "marker.substring", tail(("areka.exe!x::pre_receive_script",)), False)
    _check(failures, "marker.other_image", tail(("pasta.dll!x::receive_script",)), False)
    _check(failures, "marker.exact", tail(("areka.exe!receive_script",)), True)


def run_cases(failures: list[str]) -> None:
    for case in (case_etl_start, case_talk_marks, case_trace_meta, case_alignment, case_zero, case_cycles,
                 case_two_talks, case_snapshots, case_marker):
        try:
            case(failures)
        except Exception as exc:  # noqa: BLE001
            failures.append(f"{case.__name__}: {type(exc).__name__}: {exc}")


def main() -> int:
    failures: list[str] = []
    run_cases(failures)
    for item in failures:
        sys.stderr.write(f"[selftest] NG {item}\n")
    print(f"HEAP-TALKS selftest code={1 if failures else 0} ng={len(failures)}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
