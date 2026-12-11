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
from heap_map import DumperEvent, HeapMap, PathClass  # noqa: E402
from heap_talks import Cycle, TalkMark, TimeBase, TraceMeta, ZeroCheck  # noqa: E402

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


TID_UI = 100
TID_DRIVER = 200
LIST_STACK = ("ntdll.dll!RtlAllocateHeap", "areka.exe!alloc::raw_vec::finish_grow",
              "areka.exe!areka_kanade::balloon::Lines::push", "areka.exe!main")
TEXT_STACK = ("ntdll.dll!RtlAllocateHeap", "areka.exe!alloc::raw_vec::finish_grow",
              "areka.exe!areka_kanade::balloon::Text::rebuild", "areka.exe!main")
TICK_STACK = ("ntdll.dll!RtlAllocateHeap", "areka.exe!areka_seriko::looper::LoopRuntime::on_tick", "areka.exe!main")
DRAW_STACK = ("ntdll.dll!RtlAllocateHeap", "d2d1.dll!D2DDevice::CreateThing",
              "areka.exe!windows_bindings::bindings::ID2D1DeviceContext::DrawBitmap",
              "areka.exe!windows_bindings::bindings::impl_draw",
              "areka.exe!wintf::ecs::graphics::composite::SurfaceComposite::present", "areka.exe!main")
DRIVER_STACK = ("ntdll.dll!RtlAllocateHeap", "igd10umt64xe.dll!0x00007ffb11112222", "kernel32.dll!BaseThreadInitThunk")
GROW_CYCLES = [Cycle(0, None, 0.0, None)] + [Cycle(k, 10 + k, k * 10_000.0, k * 10_000.0 + 3000.0) for k in range(1, 6)]
GROW_SNAPSHOTS = [c.start_ms - heap_talks.SNAPSHOT_LEAD_MS for c in GROW_CYCLES[1:]]


def _ev(kind: str, t_ms: float, tid: int, **fields: str) -> DumperEvent:
    return DumperEvent(kind, t_ms, tid, fields)


def _stack(t_ms: float, tid: int, frames: tuple[str, ...]) -> list[DumperEvent]:
    return [DumperEvent("Stack", t_ms, tid, {"No.": str(no), "Image!Function": f}) for no, f in enumerate(frames, 1)]


def _alloc(t_ms: float, tid: int, addr: int, size: int, frames: tuple[str, ...] = ()) -> list[DumperEvent]:
    return [_ev("HeapAlloc", t_ms, tid, Address=hex(addr), Size=hex(size))] + _stack(t_ms, tid, frames)


def _realloc(t_ms: float, old: int, old_size: int, new: int, new_size: int,
             frames: tuple[str, ...]) -> list[DumperEvent]:
    return [_ev("HeapRealloc", t_ms, TID_UI, OldAddress=hex(old), OldSize=hex(old_size), NewAddress=hex(new),
                NewSize=hex(new_size))] + _stack(t_ms, TID_UI, frames)


def _free(t_ms: float, addr: int) -> list[DumperEvent]:
    return [_ev("HeapFree", t_ms, TID_UI, Address=hex(addr))]


def _grow_map() -> HeapMap:
    """再確保で 16→32→64 KB と育つ入れ物・作り替えで 8→16→32 KB と育つ入れ物・3 周期に残る小さな塊・外のスレッドと描画。"""
    events = (_alloc(1000, TID_UI, 0xA000, 0x4000, LIST_STACK)
              + _alloc(2000, TID_UI, 0xD000, 0x2000, TEXT_STACK)
              + _alloc(9000, TID_UI, 0x7000, 0x20, DRAW_STACK) + _free(9100, 0x7000)
              + _alloc(11000, TID_UI, 0x1000, 0x40, TICK_STACK)
              + _realloc(12000, 0xA000, 0x4000, 0xB000, 0x8000, LIST_STACK)
              + _alloc(12500, TID_UI, 0x6000, 0x10)
              + _alloc(13000, TID_UI, 0xE000, 0x4000, TEXT_STACK) + _free(13000, 0xD000)
              + _alloc(21000, TID_UI, 0x1100, 0x40, TICK_STACK)
              + _realloc(22000, 0xB000, 0x8000, 0xC000, 0x10000, LIST_STACK)
              + _alloc(23000, TID_UI, 0xF000, 0x8000, TEXT_STACK) + _free(23000, 0xE000)
              + _alloc(30500, TID_UI, 0x7100, 0x20, DRAW_STACK) + _free(30600, 0x7100)
              + _alloc(31000, TID_UI, 0x1200, 0x40, TICK_STACK)
              + [_ev("HeapExtend", 40000, TID_UI, Address=hex(0x4000), CommittedSize=hex(0x2000))]
              + _alloc(41000, TID_UI, 0x7200, 0x20, DRAW_STACK) + _free(41200, 0x7200)
              + _alloc(41500, TID_DRIVER, 0x5000, 0x80, DRIVER_STACK)
              + _free(55000, 0x9999))
    hm = HeapMap(snapshot_ms=GROW_SNAPSHOTS)
    for event in events:
        hm.apply(event)
    return hm


def case_labels(failures: list[str]) -> None:
    for seq, want in (([1, 1, 0, 0, 0], "growing"), ([0, 0, 0, 1, 1], "high-water"), ([0, 1, 0, 0, 1], "once"),
                      ([1, 0, 1, 0, 0], "growing"), ([0, 0, 0, 0, 1], "high-water"), ([0, 0, 1, 0, 0], "once")):
        _check(failures, f"label_of.{seq}", heap_talks.label_of(seq), want)


def case_growing_live(failures: list[str]) -> None:
    for seq, want in (([0, 10, 20, 20, 20], True), ([16, 32, 64, 64, 64], True), ([10, 20, 10, 20, 30], False),
                      ([10, 20, 30, 20, 20], False), ([10, 10, 10, 20, 30], False), ([10, 20, 20, 30, 40], False),
                      ([5, 10], False), ([], False)):
        _check(failures, f"growing_live_of.{seq}", heap_talks.growing_live_of(seq), want)


def case_grow_groups(failures: list[str]) -> None:
    hm = _grow_map()
    survivors = hm.survivors()
    groups = heap_talks.group_survivors(survivors, GROW_CYCLES)
    sid = {name: hm.stacks.intern(list(frames)) for name, frames in
           (("list", LIST_STACK), ("text", TEXT_STACK), ("tick", TICK_STACK), ("driver", DRIVER_STACK))}
    got = [(g.label, g.path_class, g.size, g.per_cycle, g.present, g.stack_ids) for g in groups]
    _check(failures, "grow.groups", got, [
        ("growing", PathClass.AREKA, 0x40, (0, 1, 1, 1, 0, 0), 3, (sid["tick"],)),
        ("high-water", PathClass.EXTERNAL_THREAD, 0x80, (0, 0, 0, 0, 1, 0), 1, (sid["driver"],)),
        ("once", PathClass.AREKA, 0x10000, (0, 0, 1, 0, 0, 0), 1, (sid["list"],)),
        ("once", PathClass.AREKA, 0x8000, (0, 0, 1, 0, 0, 0), 1, (sid["text"],)),
        ("once", PathClass.UNKNOWN, 0x10, (0, 1, 0, 0, 0, 0), 1, ()),
    ])
    _check(failures, "grow.groups_sum", sum(sum(g.per_cycle) for g in groups), len(survivors))
    live = {g.path: (g.growing_live, g.bytes_per_snapshot) for g in heap_talks.group_path_live(hm)}
    _check(failures, "grow.list_live", live.get("areka.exe!areka_kanade::balloon::Lines::push"),
           (True, (0x4000, 0x8000, 0x10000, 0x10000, 0x10000)))
    _check(failures, "grow.text_live", live.get("areka.exe!areka_kanade::balloon::Text::rebuild"),
           (True, (0x2000, 0x4000, 0x8000, 0x8000, 0x8000)))
    _check(failures, "grow.nostack_live", live.get("(no stack)"), (False, (0, 0x10, 0x10, 0x10, 0x10)))
    _check(failures, "grow.counts", heap_talks.counts(groups, heap_talks.group_path_live(hm), survivors,
                                                       hm.prewindow_frees(), GROW_CYCLES),
           {"talks": 5, "survivors": 7, "growing_groups": 1, "growing_live_groups": 3, "growing_areka_groups": 4,
            "high_water_groups": 1, "prewindow_frees": 1, "prewindow_frees_unknown": 1})


def case_grow_texts(failures: list[str]) -> None:
    hm = _grow_map()
    base = _base()
    meta = TraceMeta(_at(2.0), _at(60.0))
    zero = ZeroCheck(True, 5, 200.0, 100.0)
    groups = heap_talks.group_survivors(hm.survivors(), GROW_CYCLES)
    live = heap_talks.group_path_live(hm)
    texts = (heap_talks.render_survivors(hm, base, GROW_CYCLES, meta, zero),
             heap_talks.render_talks(groups, live, GROW_CYCLES, hm.prewindow_frees()),
             heap_talks.render_stacks(hm, sorted({s.stack_id for s in hm.survivors() if s.stack_id is not None}
                                                 | {m.stack_id for m in hm.draw_marks()})))
    for name, got, want in zip(("survivors", "talks", "stacks"), texts, (WANT_SURVIVORS, WANT_TALKS, WANT_STACKS)):
        _check(failures, f"grow.render_{name}", got, want)


WANT_SURVIVORS = (
    'alignment source=tracestats etl_start_utc=2026-12-06T22:43:45.160502Z trace_start_utc=2026-12-06T22:43:47.160502Z trace_stop_utc=2026-12-06T22:44:45.160502Z start_lead_sec=2.000 stop_margin_sec=5.000 zero_checked=1 markers=5 marker_median_ms=200.000 marker_spread_ms=100.000 offset_ms=0.000\n'
    'alignment error dumper_us=1 start_100ns=1 run_log_us=1 near_boundary_survivors=3\n'
    'cycle 0 talk_id=- start_ms=0.000 start_utc=2026-12-06T22:43:45.160502Z done_ms=- survivors=0 bytes=0\n'
    'cycle 1 talk_id=11 start_ms=10000.000 start_utc=2026-12-06T22:43:55.160502Z done_ms=13000.000 survivors=2 bytes=80\n'
    'cycle 2 talk_id=12 start_ms=20000.000 start_utc=2026-12-06T22:44:05.160502Z done_ms=23000.000 survivors=3 bytes=98368\n'
    'cycle 3 talk_id=13 start_ms=30000.000 start_utc=2026-12-06T22:44:15.160502Z done_ms=33000.000 survivors=1 bytes=64\n'
    'cycle 4 talk_id=14 start_ms=40000.000 start_utc=2026-12-06T22:44:25.160502Z done_ms=43000.000 survivors=1 bytes=128\n'
    'cycle 5 talk_id=15 start_ms=50000.000 start_utc=2026-12-06T22:44:35.160502Z done_ms=53000.000 survivors=0 bytes=0\n'
    'survivor cycle=1 talk_id=11 alloc_ms=11000.000 alloc_utc=2026-12-06T22:43:56.160502Z size=64 thread=100 class=areka range=old stack=3 prev_draw=- prev_draw_ms=- path=areka.exe!areka_seriko::looper::LoopRuntime::on_tick\n'
    'survivor cycle=1 talk_id=11 alloc_ms=12500.000 alloc_utc=2026-12-06T22:43:57.660502Z size=16 thread=100 class=unknown range=old stack=- prev_draw=- prev_draw_ms=- path=(no stack)\n'
    'survivor cycle=2 talk_id=12 alloc_ms=21000.000 alloc_utc=2026-12-06T22:44:06.160502Z size=64 thread=100 class=areka range=old stack=3 prev_draw=- prev_draw_ms=- path=areka.exe!areka_seriko::looper::LoopRuntime::on_tick\n'
    'survivor cycle=2 talk_id=12 alloc_ms=22000.000 alloc_utc=2026-12-06T22:44:07.160502Z size=65536 thread=100 class=areka range=old stack=0 prev_draw=- prev_draw_ms=- path=areka.exe!areka_kanade::balloon::Lines::push\n'
    'survivor cycle=2 talk_id=12 alloc_ms=23000.000 alloc_utc=2026-12-06T22:44:08.160502Z size=32768 thread=100 class=areka range=old stack=1 prev_draw=- prev_draw_ms=- path=areka.exe!areka_kanade::balloon::Text::rebuild\n'
    'survivor cycle=3 talk_id=13 alloc_ms=31000.000 alloc_utc=2026-12-06T22:44:16.160502Z size=64 thread=100 class=areka range=old stack=3 prev_draw=areka.exe!windows_bindings::bindings::ID2D1DeviceContext::DrawBitmap<areka.exe!wintf::ecs::graphics::composite::SurfaceComposite::present prev_draw_ms=500.000 path=areka.exe!areka_seriko::looper::LoopRuntime::on_tick\n'
    'survivor cycle=4 talk_id=14 alloc_ms=41500.000 alloc_utc=2026-12-06T22:44:26.660502Z size=128 thread=200 class=external-thread range=new stack=4 prev_draw=areka.exe!windows_bindings::bindings::ID2D1DeviceContext::DrawBitmap<areka.exe!wintf::ecs::graphics::composite::SurfaceComposite::present prev_draw_ms=500.000 path=igd10umt64xe.dll!0x00007ffb11112222\n'
)
WANT_TALKS = (
    'prewindow_frees count=1 known=0 known_bytes=0 unknown=1\n'
    'rule growing=present_in_2plus_of_cycles_except_last_2 high_water=only_last_2 cycles=6 growing_live=rises_2plus_never_falls_except_last_2 snapshot_lead_sec=5 pathlive_min_bytes=1024 pathlive_shown=over_min_bytes_or_growing_live\n'
    'group label=growing class=areka size=64 present=3 count=3 bytes=192 cycles=0,1,1,1,0,0 stacks=3 path=areka.exe!areka_seriko::looper::LoopRuntime::on_tick\n'
    'group label=high-water class=external-thread size=128 present=1 count=1 bytes=128 cycles=0,0,0,0,1,0 stacks=4 path=igd10umt64xe.dll!0x00007ffb11112222\n'
    'group label=once class=areka size=65536 present=1 count=1 bytes=65536 cycles=0,0,1,0,0,0 stacks=0 path=areka.exe!areka_kanade::balloon::Lines::push\n'
    'group label=once class=areka size=32768 present=1 count=1 bytes=32768 cycles=0,0,1,0,0,0 stacks=1 path=areka.exe!areka_kanade::balloon::Text::rebuild\n'
    'group label=once class=unknown size=16 present=1 count=1 bytes=16 cycles=0,1,0,0,0,0 stacks=- path=(no stack)\n'
    'pathlive label=growing-live class=areka bytes=16384,32768,65536,65536,65536 stacks=0 path=areka.exe!areka_kanade::balloon::Lines::push\n'
    'pathlive label=growing-live class=areka bytes=8192,16384,32768,32768,32768 stacks=1 path=areka.exe!areka_kanade::balloon::Text::rebuild\n'
    'pathlive label=growing-live class=areka bytes=0,64,128,192,192 stacks=3 path=areka.exe!areka_seriko::looper::LoopRuntime::on_tick\n'
)
WANT_STACKS = (
    'stack 0 class=areka name=areka.exe!areka_kanade::balloon::Lines::push\n'
    '  ntdll.dll!RtlAllocateHeap\n'
    '  areka.exe!alloc::raw_vec::finish_grow\n'
    '  areka.exe!areka_kanade::balloon::Lines::push\n'
    '  areka.exe!main\n'
    'stack 1 class=areka name=areka.exe!areka_kanade::balloon::Text::rebuild\n'
    '  ntdll.dll!RtlAllocateHeap\n'
    '  areka.exe!alloc::raw_vec::finish_grow\n'
    '  areka.exe!areka_kanade::balloon::Text::rebuild\n'
    '  areka.exe!main\n'
    'stack 2 class=areka-called name=areka.exe!windows_bindings::bindings::ID2D1DeviceContext::DrawBitmap\n'
    '  ntdll.dll!RtlAllocateHeap\n'
    '  d2d1.dll!D2DDevice::CreateThing\n'
    '  areka.exe!windows_bindings::bindings::ID2D1DeviceContext::DrawBitmap\n'
    '  areka.exe!windows_bindings::bindings::impl_draw\n'
    '  areka.exe!wintf::ecs::graphics::composite::SurfaceComposite::present\n'
    '  areka.exe!main\n'
    'stack 3 class=areka name=areka.exe!areka_seriko::looper::LoopRuntime::on_tick\n'
    '  ntdll.dll!RtlAllocateHeap\n'
    '  areka.exe!areka_seriko::looper::LoopRuntime::on_tick\n'
    '  areka.exe!main\n'
    'stack 4 class=external-thread name=igd10umt64xe.dll!0x00007ffb11112222\n'
    '  ntdll.dll!RtlAllocateHeap\n'
    '  igd10umt64xe.dll!0x00007ffb11112222\n'
    '  kernel32.dll!BaseThreadInitThunk\n'
)


def run_cases(failures: list[str]) -> None:
    for case in (case_etl_start, case_talk_marks, case_trace_meta, case_alignment, case_zero, case_cycles,
                 case_two_talks, case_snapshots, case_marker, case_labels, case_growing_live, case_grow_groups,
                 case_grow_texts):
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
