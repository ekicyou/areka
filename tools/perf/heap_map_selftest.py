#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""`heap_map` の核と入口 `heap-map.py` の自己試験（手で組んだ出来事の並びを地図へ足し、段・留め具・帰し方・Extents を比べる）。

    python tools/perf/heap_map_selftest.py

xperf は使わない。入口のケースだけ `target\\perf-loop-tmp\\` の下に dumper の断片を書いて読ませる。
各ケースは `run_cases(failures)` に並び、違いを `failures` へ足す。`main` はトークの読みの自己試験
（`heap_talks_selftest.run_cases`）も続けて回す。
"""

from __future__ import annotations

import importlib.util
import re
import sys
from collections.abc import Sequence
from pathlib import Path
from unittest import mock

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import heap_map  # noqa: E402
from heap_map import DumperEvent, HeapMap, PathClass  # noqa: E402
from perf_selftest_common import REPO_ROOT, invoke, work_dir  # noqa: E402

TID_UI = 100
TID_DRIVER = 200
RUST_STACK = ("ntdll.dll!RtlpAllocateHeapInternal", "ntdll.dll!RtlAllocateHeap",
              "areka.exe!std::sys::alloc::windows::process_heap_alloc", "areka.exe!alloc::raw_vec::finish_grow",
              "areka.exe!areka_seriko::looper::LoopRuntime::on_tick", "areka.exe!main")
CALLED_STACK = ("ntdll.dll!RtlAllocateHeap", "ucrtbase.dll!malloc", "d2d1.dll!D2DDevice::CreateThing",
                "areka.exe!wintf::ecs::graphics::composite::SurfaceComposite::present", "areka.exe!main")
DRIVER_STACK = ("ntdll.dll!RtlAllocateHeap", "igd10umt64xe.dll!0x00007ffb11112222", "kernel32.dll!BaseThreadInitThunk")


def _ev(kind: str, t_ms: float, tid: int, **fields: str) -> DumperEvent:
    return DumperEvent(kind, t_ms, tid, fields)


def _alloc(t_ms: float, tid: int, addr: int, size: int, stack: tuple[str, ...]) -> list[DumperEvent]:
    return [_ev("HeapAlloc", t_ms, tid, Address=hex(addr), Size=hex(size))] + _stack(t_ms, tid, stack)


def _stack(t_ms: float, tid: int, frames: tuple[str, ...]) -> list[DumperEvent]:
    return [DumperEvent("Stack", t_ms, tid, {"No.": str(no), "Image!Function": frame})
            for no, frame in enumerate(frames, 1)]


def _free(t_ms: float, tid: int, addr: int) -> list[DumperEvent]:
    return [_ev("HeapFree", t_ms, tid, Address=hex(addr))]


def _extend(t_ms: float, addr: int, size: int) -> list[DumperEvent]:
    return [_ev("HeapExtend", t_ms, TID_UI, Address=hex(addr), CommittedSize=hex(size))]


def _build(events: list[DumperEvent], **kwargs: Sequence[float]) -> HeapMap:
    hm = HeapMap(**kwargs)
    for event in events:
        hm.apply(event)
    return hm


def _check(ng: list[str], case: str, got: object, want: object) -> None:
    if got != want:
        ng.append(f"{case}: got {got!a} want {want!a}")


def _one_step_events() -> list[DumperEvent]:
    """範囲 1 つ（0x10000・64 KB）に areka の留め具 1 つ・解放された塊 1 つ・範囲の外の塊 1 つ。"""
    return (_alloc(10, TID_UI, 0x1000, 0x40, RUST_STACK)
            + _extend(1000, 0x10000, 0x10000)
            + _alloc(1100, TID_UI, 0x10020, 0x100, RUST_STACK)
            + _alloc(1200, TID_DRIVER, 0x10200, 0x80, DRIVER_STACK)
            + _free(1500, TID_DRIVER, 0x10200)
            + _free(1600, TID_UI, 0x1000))


def case_one_step(ng: list[str]) -> None:
    steps = _build(_one_step_events()).steps(5.0)
    _check(ng, "one_step.count", len(steps), 1)
    if len(steps) != 1:
        return
    step = steps[0]
    _check(ng, "one_step.span", (step.start_ms, step.end_ms), (1000, 1000))
    _check(ng, "one_step.ranges", step.ranges, ((0x10000, 0x10000),))
    _check(ng, "one_step.added_kb", step.added_kb, 64.0)
    _check(ng, "one_step.occupants", [(b.address, b.size, b.alloc_ms, b.free_ms, b.path, b.path_class)
                                      for b in step.occupants],
           [(0x10020, 0x100, 1100, None, "areka.exe!areka_seriko::looper::LoopRuntime::on_tick", PathClass.AREKA),
            (0x10200, 0x80, 1200, 1500, "igd10umt64xe.dll!0x00007ffb11112222", PathClass.EXTERNAL_THREAD)])
    _check(ng, "one_step.pins", [b.address for b in step.pins], [0x10020])
    _check(ng, "one_step.attributed", (step.attributed_to, step.unpinned), ("areka", False))


def case_unpinned_after_free(ng: list[str]) -> None:
    """留め具に解放を 1 行足すと留め具 0 になり、最も埋まっていた時点の塊で帰して unpinned。"""
    steps = _build(_one_step_events() + _free(1700, TID_UI, 0x10020)).steps(5.0)
    if len(steps) != 1:
        ng.append(f"unpinned.count: got {len(steps)} want 1")
        return
    step = steps[0]
    _check(ng, "unpinned.pins", step.pins, ())
    _check(ng, "unpinned.attributed", (step.attributed_to, step.unpinned), ("areka", True))


def case_external_only(ng: list[str]) -> None:
    events = (_extend(1000, 0x10000, 0x10000)
              + _alloc(1100, TID_DRIVER, 0x10020, 0x100, DRIVER_STACK))
    step = _build(events).steps(5.0)[0]
    _check(ng, "external.attributed", (step.attributed_to, step.unpinned), ("external", False))


def case_areka_called(ng: list[str]) -> None:
    events = (_extend(1000, 0x10000, 0x10000)
              + _alloc(1100, TID_DRIVER, 0x10020, 0x100, DRIVER_STACK)
              + _alloc(1200, TID_UI, 0x10200, 0x100, CALLED_STACK))
    step = _build(events).steps(5.0)[0]
    _check(ng, "called.classes", [(b.path, b.path_class) for b in step.pins],
           [("igd10umt64xe.dll!0x00007ffb11112222", PathClass.EXTERNAL_THREAD),
            ("areka.exe!wintf::ecs::graphics::composite::SurfaceComposite::present", PathClass.AREKA_CALLED)])
    _check(ng, "called.attributed", step.attributed_to, "areka")


def case_empty_step(ng: list[str]) -> None:
    step = _build(_extend(1000, 0x10000, 0x10000)).steps(5.0)[0]
    _check(ng, "empty.attributed", (step.occupants, step.attributed_to, step.unpinned), ((), "none", True))


def case_step_grouping(ng: list[str]) -> None:
    """5 秒以内に続く足しは 1 つの段、5 秒を超えた足しは次の段。"""
    events = (_extend(1000, 0x10000, 0x1000) + _extend(5000, 0x20000, 0x2000)
              + _extend(9500, 0x30000, 0x1000)
              + _extend(16000, 0x40000, 0x1000))
    hm = _build(events)
    _check(ng, "grouping.5s", [(s.start_ms, s.end_ms, s.ranges, s.added_kb) for s in hm.steps(5.0)],
           [(1000, 9500, ((0x10000, 0x1000), (0x20000, 0x2000), (0x30000, 0x1000)), 16.0),
            (16000, 16000, ((0x40000, 0x1000),), 4.0)])
    _check(ng, "grouping.3s", len(hm.steps(3.0)), 4)


def case_realloc(ng: list[str]) -> None:
    """再確保は古い番地の解放と新しい番地の確保の対で、新しい塊は再確保の経路を持つ。"""
    events = (_extend(1000, 0x10000, 0x10000)
              + _alloc(1100, TID_UI, 0x10020, 0x40, DRIVER_STACK)
              + [_ev("HeapRealloc", 1300, TID_UI, NewAddress=hex(0x10400), OldAddress=hex(0x10020),
                     NewSize=hex(0x200), OldSize=hex(0x40))]
              + _stack(1300, TID_UI, RUST_STACK))
    hm = _build(events)
    step = hm.steps(5.0)[0]
    _check(ng, "realloc.occupants", [(b.address, b.size, b.alloc_ms, b.free_ms, b.path_class)
                                     for b in step.occupants],
           [(0x10020, 0x40, 1100, 1300, PathClass.EXTERNAL_THREAD), (0x10400, 0x200, 1300, None, PathClass.AREKA)])
    _check(ng, "realloc.live_kb", hm.live_kb_at(1300), 0.5)


def case_extents_and_live(ng: list[str]) -> None:
    """Extents は HeapExtend の足し − HeapContract の引きの累計（対で出る HeapCommit・HeapDecommit は数えない）。
    生きている量は窓の中で確保されて生きている塊の合計。"""
    events = (_extend(1000, 0x10000, 0x10000)
              + [_ev("HeapCommit", 1000, TID_UI, Block=hex(0x10040), Size=hex(0x10000))]
              + _alloc(1100, TID_UI, 0x10020, 0x400, RUST_STACK)
              + _extend(2000, 0x20000, 0x2000)
              + _alloc(2100, TID_UI, 0x20020, 0x800, RUST_STACK)
              + [_ev("HeapDecommit", 3000, TID_UI, Block=hex(0x50000), Size=hex(0x4000))]
              + [_ev("HeapContract", 4000, TID_UI, DeCommitAddr=hex(0x50000), DeCommitSize=hex(0x4000))]
              + _free(4500, TID_UI, 0x10020)
              + _free(4600, TID_UI, 0x99990))
    hm = _build(events)
    _check(ng, "extents", [hm.extents_at(t) for t in (999, 1000, 2000, 3000, 4000)], [0.0, 64.0, 72.0, 72.0, 56.0])
    _check(ng, "live", [hm.live_kb_at(t) for t in (1099, 1100, 2100, 4500, 4600)], [0.0, 1.0, 3.0, 2.0, 2.0])


def case_classify(ng: list[str]) -> None:
    _check(ng, "classify.no_stack", heap_map.classify(()), ("(no stack)", PathClass.UNKNOWN))
    _check(ng, "classify.skip_std",
           heap_map.classify(("ntdll.dll!RtlAllocateHeap", "areka.exe!alloc::alloc::alloc",
                              "areka.exe!hashbrown::raw::RawTable::reserve_rehash",
                              "areka.exe!dola::value::impl$4::clone")),
           ("areka.exe!dola::value::impl$4::clone", PathClass.AREKA))
    _check(ng, "classify.only_std", heap_map.classify(("ntdll.dll!RtlAllocateHeap", "areka.exe!std::thread::spawn")),
           ("areka.exe!std::thread::spawn", PathClass.AREKA))


def case_fold_after_free(ng: list[str]) -> None:
    """解放した塊は経路の行を捨て、名前と種別だけを持ち続ける。"""
    hm = _build(_one_step_events())
    _check(ng, "fold.freed_frames", [(r.address, r.frames, r.stack_id is not None) for r in hm._kept],
           [(0x10020, None, True), (0x10200, None, True)])
    freed = [b for b in hm.steps(5.0)[0].occupants if b.free_ms is not None]
    _check(ng, "fold.freed_block", [(b.path, b.path_class) for b in freed],
           [("igd10umt64xe.dll!0x00007ffb11112222", PathClass.EXTERNAL_THREAD)])


def case_stack_table(ng: list[str]) -> None:
    """同じ並びは経路の表の同じ番号。解放した新しい範囲の塊は経路を番号だけで持ち、範囲の外の確保にも経路が結ばれる。"""
    events = (_alloc(10, TID_UI, 0x1000, 0x40, RUST_STACK)
              + _extend(1000, 0x10000, 0x10000)
              + _alloc(1100, TID_UI, 0x10020, 0x100, RUST_STACK)
              + _alloc(1200, TID_DRIVER, 0x10200, 0x80, DRIVER_STACK)
              + _alloc(1300, TID_UI, 0x10400, 0x80, RUST_STACK)
              + _free(1500, TID_UI, 0x10020) + _free(1500, TID_DRIVER, 0x10200) + _free(1600, TID_UI, 0x10400))
    hm = _build(events)
    table = hm.stacks
    kept = {r.address: r for r in hm._kept}
    _check(ng, "stacks.freed_frames", [kept[a].frames for a in (0x10020, 0x10200, 0x10400)], [None, None, None])
    sid = kept[0x10020].stack_id
    _check(ng, "stacks.same_id", (kept[0x10400].stack_id, table.intern(list(RUST_STACK))), (sid, sid))
    _check(ng, "stacks.other_id", kept[0x10200].stack_id != sid, True)
    _check(ng, "stacks.frames", (table.frames(sid), table.frames(kept[0x10200].stack_id)), (RUST_STACK, DRIVER_STACK))
    _check(ng, "stacks.name", table.name(sid), ("areka.exe!areka_seriko::looper::LoopRuntime::on_tick", PathClass.AREKA))
    _check(ng, "stacks.outside_range", table.frames(hm._live[0x1000].stack_id), RUST_STACK)


def case_stack_resolver(ng: list[str]) -> None:
    """名前は読み終えた後に渡した解き手を通して付き、種別は像の名だけで決まる。生きている塊の経路も解き手に渡る。"""
    raw = ("ntdll.dll!RtlAllocateHeap", "areka.exe!0x00007ff700001000", "areka.exe!main")
    outside = ("ntdll.dll!RtlAllocateHeap", "areka.exe!0x00007ff700002000", "areka.exe!main")
    names = {"areka.exe!0x00007ff700001000": "areka.exe!areka::talk::run",
             "areka.exe!0x00007ff700002000": "areka.exe!areka::outside",
             "ntdll.dll!RtlAllocateHeap": "d2d1.dll!Resolved"}
    seen: list[str] = []

    def resolve(frames: Sequence[str]) -> dict[str, str]:
        seen.extend(frames)
        return {f: names[f] for f in frames if f in names}

    events = (_alloc(10, TID_DRIVER, 0x1000, 0x40, outside)
              + _extend(1000, 0x10000, 0x10000) + _alloc(1100, TID_UI, 0x10020, 0x10, raw))
    _check(ng, "resolver.before", [(b.path, b.path_class) for b in _build(events).steps(5.0)[0].pins],
           [("areka.exe!main", PathClass.AREKA)])
    hm = _build(events)
    hm.set_resolver(resolve)
    _check(ng, "resolver.live_pin", [(b.path, b.path_class) for b in hm.steps(5.0)[0].pins],
           [("areka.exe!areka::talk::run", PathClass.AREKA)])
    _check(ng, "resolver.outside_passed", "areka.exe!0x00007ff700002000" in seen, True)
    _check(ng, "resolver.outside_name", hm.stacks.name(hm._live[0x1000].stack_id),
           ("areka.exe!areka::outside", PathClass.AREKA))
    sid = hm.stacks.intern(raw)
    _check(ng, "resolver.frames", hm.stacks.frames(sid), ("d2d1.dll!Resolved", "areka.exe!areka::talk::run", "areka.exe!main"))


def case_no_stack(ng: list[str]) -> None:
    """経路の無い塊は unknown で、留め具（留め具 0 なら最も埋まっていた時点の塊）に居れば areka に帰して no_stack。"""
    pinned = (_extend(1000, 0x10000, 0x10000)
              + _alloc(1100, TID_DRIVER, 0x10020, 0x100, DRIVER_STACK)
              + [_ev("HeapAlloc", 1200, TID_UI, Address=hex(0x10200), Size=hex(0x80))])
    step = _build(pinned).steps(5.0)[0]
    _check(ng, "no_stack.pinned", (step.attributed_to, step.unpinned, step.no_stack), ("areka", False, True))
    _check(ng, "no_stack.class", [b.path_class for b in step.pins], [PathClass.EXTERNAL_THREAD, PathClass.UNKNOWN])
    step = _build(pinned + _free(1300, TID_DRIVER, 0x10020) + _free(1300, TID_UI, 0x10200)).steps(5.0)[0]
    _check(ng, "no_stack.peak", (step.attributed_to, step.unpinned, step.no_stack), ("areka", True, True))
    step = _build(_extend(1000, 0x10000, 0x10000)
                  + _alloc(1100, TID_DRIVER, 0x10020, 0x100, DRIVER_STACK)).steps(5.0)[0]
    _check(ng, "no_stack.absent", (step.attributed_to, step.no_stack), ("external", False))


def case_extend_offset(ng: list[str]) -> None:
    """HeapExtend の Address は確定したページの 0x40 前。範囲はページの頭からで、終わりの 64 B の塊も範囲に入る。"""
    events = (_extend(1000, 0xffc0, 0x1000)
              + _alloc(1100, TID_UI, 0xffd0, 0x10, RUST_STACK)
              + _alloc(1200, TID_UI, 0x10fd0, 0x20, RUST_STACK))
    step = _build(events).steps(5.0)[0]
    _check(ng, "extend_offset.ranges", step.ranges, ((0x10000, 0x1000),))
    _check(ng, "extend_offset.occupants", [b.address for b in step.occupants], [0x10fd0])


def case_free_clears_stack(ng: list[str]) -> None:
    """同じスレッドの解放の後に来た経路の行は、その前の確保に付けない。"""
    events = (_extend(1000, 0x10000, 0x10000)
              + [_ev("HeapAlloc", 1100, TID_UI, Address=hex(0x10020), Size=hex(0x10))]
              + _free(1100, TID_UI, 0x99990)
              + _stack(1100, TID_UI, RUST_STACK))
    _check(ng, "free_clears_stack", [b.path for b in _build(events).steps(5.0)[0].pins], ["(no stack)"])


def case_deterministic(ng: list[str]) -> None:
    """同じ出来事から同じ書き出し、並びは時刻・番地・経路の名前。"""
    texts = []
    for _ in range(2):
        hm = _build(_one_step_events())
        steps = hm.steps(5.0)
        texts.append((heap_map.render_steps(steps), heap_map.render_pins(steps),
                      heap_map.render_extents(hm, [1, 2])))
    _check(ng, "deterministic", texts[0], texts[1])
    pins = texts[0][1]
    for want in ("areka.exe!areka_seriko::looper::LoopRuntime::on_tick", "areka", "attributed=areka"):
        if want not in pins:
            ng.append(f"render_pins: {want!a} missing in {pins!a}")
    if "LIVE" not in texts[0][0] or "1500" not in texts[0][0]:
        ng.append(f"render_steps: live / freed blocks missing in {texts[0][0]!a}")


def case_prewindow_frees(ng: list[str]) -> None:
    """知らない番地の HeapFree は数に入り量を変えない。知らない古い番地の HeapRealloc は OldSize を量から引く。"""
    events = (_alloc(100, TID_UI, 0x1000, 0x400, RUST_STACK)
              + _free(200, TID_UI, 0x9000)
              + [_ev("HeapRealloc", 300, TID_UI, NewAddress=hex(0x2000), OldAddress=hex(0x8000),
                     NewSize=hex(0x800), OldSize=hex(0x1000))]
              + _stack(300, TID_UI, RUST_STACK))
    hm = _build(events)
    _check(ng, "prewindow.frees", hm.prewindow_frees(), heap_map.PrewindowFrees(2, 1, 0x1000))
    _check(ng, "prewindow.live_kb", [hm.live_kb_at(t) for t in (100, 200, 300)], [1.0, 1.0, -1.0])
    _check(ng, "prewindow.last_event_ms", hm.last_event_ms(), 300)
    _check(ng, "prewindow.none", _build(_one_step_events()).prewindow_frees(), heap_map.PrewindowFrees(0, 0, 0))


def case_survivors(ng: list[str]) -> None:
    """範囲の外の確保も経路つきで生き残りに出て、範囲の中の留め具はすべて生き残りに含まれる。"""
    events = (_alloc(10, TID_UI, 0x1000, 0x40, RUST_STACK)
              + _alloc(20, TID_DRIVER, 0x3000, 0x20, DRIVER_STACK)
              + _free(30, TID_DRIVER, 0x3000)
              + _extend(1000, 0x10000, 0x10000)
              + _alloc(1100, TID_UI, 0x10020, 0x100, RUST_STACK)
              + _alloc(1200, TID_DRIVER, 0x10200, 0x80, DRIVER_STACK)
              + [_ev("HeapAlloc", 1200, TID_UI, Address=hex(0x10100), Size=hex(0x10))]
              + _free(1500, TID_DRIVER, 0x10200))
    for resolved in (False, True):
        hm = _build(events)
        if resolved:
            hm.set_resolver(lambda frames: {})
        got = hm.survivors()
        sid = hm.stacks.intern(list(RUST_STACK))
        name = "areka.exe!areka_seriko::looper::LoopRuntime::on_tick"
        _check(ng, f"survivors.{resolved}", got,
               [heap_map.Survivor(0x1000, 0x40, TID_UI, 10, sid, name, PathClass.AREKA, False),
                heap_map.Survivor(0x10020, 0x100, TID_UI, 1100, sid, name, PathClass.AREKA, True),
                heap_map.Survivor(0x10100, 0x10, TID_UI, 1200, None, "(no stack)", PathClass.UNKNOWN, True)])
        pins = {b.address for s in hm.steps(5.0) for b in s.pins}
        _check(ng, f"survivors.pins_included.{resolved}", pins <= {s.address for s in got if s.in_new_range}, True)
        _check(ng, f"survivors.matches_live.{resolved}", sorted(s.address for s in got), sorted(hm._live))


def case_draw_marks(ng: list[str]) -> None:
    """描画の API の像の外側に areka.exe のフレームを持つ確保だけが目印。外のスレッドと内側だけの areka は目印でない。"""
    graphics_outside = ("ntdll.dll!RtlAllocateHeap", "d3d11.dll!0x00007ffb33334444", "kernel32.dll!BaseThreadInitThunk")
    areka_inside = ("ntdll.dll!RtlAllocateHeap", "areka.exe!areka::callback", "dxgi.dll!0x00007ffb55556666",
                    "kernel32.dll!BaseThreadInitThunk")
    events = (_alloc(50, TID_DRIVER, 0x5000, 0x20, graphics_outside)
              + _alloc(60, TID_DRIVER, 0x5100, 0x20, areka_inside)
              + _alloc(100, TID_UI, 0x1000, 0x40, CALLED_STACK)
              + _alloc(200, TID_UI, 0x2000, 0x40, RUST_STACK)
              + _free(250, TID_UI, 0x1000)
              + _alloc(300, TID_DRIVER, 0x3000, 0x40, CALLED_STACK))
    hm = _build(events)
    sid = hm.stacks.intern(list(CALLED_STACK))
    _check(ng, "draw_marks", hm.draw_marks(),
           [heap_map.DrawMark(100, TID_UI, sid), heap_map.DrawMark(300, TID_DRIVER, sid)])
    _check(ng, "draw_marks.images", heap_map.GRAPHICS_IMAGES,
           frozenset({"d2d1.dll", "d3d11.dll", "dxgi.dll", "dcomp.dll"}))


def case_live_snapshots(ng: list[str]) -> None:
    """控えの時刻を越えた出来事の前に、生きている塊を経路の表の番号ごとの数と量へまとめる（経路なしは -1）。"""
    events = (_alloc(100, TID_UI, 0x1000, 0x40, RUST_STACK)
              + [_ev("HeapAlloc", 120, TID_DRIVER, Address=hex(0x4000), Size=hex(0x10))]
              + _alloc(150, TID_UI, 0x1100, 0x30, RUST_STACK)
              + _alloc(200, TID_UI, 0x2000, 0x20, CALLED_STACK)
              + _free(220, TID_UI, 0x1000) + _free(220, TID_UI, 0x1100)
              + _alloc(300, TID_UI, 0x3000, 0x20, RUST_STACK))
    hm = _build(events, snapshot_ms=(250, 150))
    rust, called = hm.stacks.intern(list(RUST_STACK)), hm.stacks.intern(list(CALLED_STACK))
    _check(ng, "snapshots", hm.live_snapshots(),
           [heap_map.LiveSnapshot(150, {rust: (2, 0x70), -1: (1, 0x10)}),
            heap_map.LiveSnapshot(250, {called: (1, 0x20), -1: (1, 0x10)})])
    _check(ng, "snapshots.none", _build(events).live_snapshots(), [])
    plain, snap = _build(_one_step_events()), _build(_one_step_events(), snapshot_ms=(1100, 1300))
    _check(ng, "snapshots.same_texts",
           [(heap_map.render_steps(h.steps(5.0)), heap_map.render_pins(h.steps(5.0)), heap_map.render_extents(h, [1]))
            for h in (snap,)],
           [(heap_map.render_steps(plain.steps(5.0)), heap_map.render_pins(plain.steps(5.0)),
             heap_map.render_extents(plain, [1]))])


def case_marker_times(ng: list[str]) -> None:
    """名前を解いた後の判定に合う経路から、トークごとに最初の確保の時刻を 1 つ（無いトークは None）。"""
    raw = ("ntdll.dll!RtlAllocateHeap", "areka.exe!0x00007ff700003000", "areka.exe!main")
    named = ("ntdll.dll!RtlAllocateHeap", "areka.exe!areka::shiori::take_script", "areka.exe!main")

    def is_marker(frames: Sequence[str]) -> bool:
        return "areka.exe!areka::shiori::take_script" in frames

    def events(script: tuple[str, ...]) -> list[DumperEvent]:
        return (_alloc(500, TID_UI, 0x1000, 0x10, script)
                + _alloc(1100, TID_UI, 0x1100, 0x10, RUST_STACK)
                + _alloc(1200, TID_UI, 0x1200, 0x10, script)
                + _alloc(1250, TID_DRIVER, 0x1300, 0x10, script)
                + _free(1260, TID_DRIVER, 0x1300)
                + _alloc(1300, TID_UI, 0x1700, 0x10, script)
                + _alloc(2500, TID_UI, 0x1400, 0x10, RUST_STACK)
                + _alloc(3050, TID_UI, 0x1500, 0x10, script)
                + _alloc(3100, TID_DRIVER, 0x1600, 0x10, script))

    starts = (1000, 2000, 3000)
    hm = _build(events(raw), talk_starts_ms=starts)
    hm.set_resolver(lambda frames: {"areka.exe!0x00007ff700003000": "areka.exe!areka::shiori::take_script"})
    _check(ng, "marker_times.resolved", hm.marker_times(is_marker), [1200, None, 3050])
    _check(ng, "marker_times.named", _build(events(named), talk_starts_ms=starts).marker_times(is_marker),
           [1200, None, 3050])
    _check(ng, "marker_times.no_talks", _build(events(named)).marker_times(is_marker), [])


HEADER_ALLOC = ("              HeapAlloc,  TimeStamp,     Process Name ( PID),   ThreadID,         HeapHandle,"
                "            Address,       Size, Source")
HEADER_FREE = ("               HeapFree,  TimeStamp,     Process Name ( PID),   ThreadID,         HeapHandle,"
               "            Address, __Reserved, Source")
HEADER_STACK = "                  Stack,  TimeStamp,   ThreadID, No.,            Address,            Image!Function"
HEADER_VALLOC = ("           VirtualAlloc,  TimeStamp,     Process Name ( PID),           BaseAddr,            EndAddr,"
                 " Flags")


def case_parse_line(ng: list[str]) -> None:
    """dumper の頭の行の欄の名前で値の行を解く（heap-4 の記録の書き出しと同じ形）。"""
    header = heap_map.parse_header_line(HEADER_ALLOC)
    _check(ng, "parse.header", header,
           ("HeapAlloc", ("TimeStamp", "Process Name ( PID)", "ThreadID", "HeapHandle", "Address", "Size", "Source")))
    headers = dict(heap_map.parse_header_line(h) for h in (HEADER_ALLOC, HEADER_FREE, HEADER_STACK, HEADER_VALLOC))
    _check(ng, "parse.alloc", heap_map.parse_dumper_line(
        "              HeapAlloc,  120006926,        areka.exe (38208),      42868, 0x00000292d0370000,"
        " 0x00000292e04d7430, 0x00000010, LOWFRAG", headers),
        DumperEvent("HeapAlloc", 120006926 / 1000, 42868,
                    {"Process Name ( PID)": "areka.exe (38208)", "HeapHandle": "0x00000292d0370000",
                     "Address": "0x00000292e04d7430", "Size": "0x00000010", "Source": "LOWFRAG"}))
    _check(ng, "parse.free_empty_column", heap_map.parse_dumper_line(
        "               HeapFree,  120003736,        areka.exe (38208),      19640, 0x00000292d0370000,"
        " 0x00000292e026f080,           , LOWFRAG", headers).fields["__Reserved"], "")
    _check(ng, "parse.stack_with_commas", heap_map.parse_dumper_line(
        "                  Stack,  120006926,      42868,   3, 0x00007ff7fa189290,"
        "        areka.exe!core::ptr::drop_in_place<tuple$<u32,alloc::string::String> >", headers),
        DumperEvent("Stack", 120006926 / 1000, 42868,
                    {"No.": "3", "Address": "0x00007ff7fa189290",
                     "Image!Function": "areka.exe!core::ptr::drop_in_place<tuple$<u32,alloc::string::String> >"}))
    _check(ng, "parse.not_heap", heap_map.parse_dumper_line(
        "           VirtualAlloc,  120000315,        rustc.exe (32488), 0x000001eb3e4b0000, 0x000001eb3e4d3000,"
        "  COMMIT ", headers), None)
    _check(ng, "parse.blank", heap_map.parse_dumper_line("", headers), None)


HEADER_EXTEND = ("HeapExtend, TimeStamp, Process Name ( PID), ThreadID, HeapHandle, Address, CommittedSize, FreeSpace,"
                 " CommittedSpace, ReservedSpace, NoOfUCR, AllocatedSize")
HEADER_COMMIT = "HeapCommit, TimeStamp, Process Name ( PID), ThreadID, HeapHandle, Block, Size, Caller"
#: heap-4 の記録の始めから 250 秒の HeapExtend・HeapCommit（欄の間の空白だけ詰めた）。
HEAP4_EXTEND_LINES = (
    "HeapExtend, 118261390, areka.exe (38208), 42000, 0x00000292d0370000, 0x00000292d022f000, 8192, 95456, 83087360, 92524544, 6, 24824096",
    "HeapCommit, 118261391, areka.exe (38208), 42000, 0x00000292d0370000, 0x00000292d022f000, 0x00002000, ALLOCATE_HEAP",
    "HeapCommit, 119716228, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e04ed000, 0x00009000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 119716236, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e04ecfc0, 36864, 101824, 83132416, 92524544, 6, 24751424",
    "HeapCommit, 119716277, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e04f6000, 0x00005000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 119716279, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e04f5fc0, 20480, 104032, 83152896, 92524544, 6, 24769696",
    "HeapCommit, 119716634, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e04fb000, 0x00003000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 119716637, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e04fafc0, 12288, 107904, 83165184, 92524544, 6, 24778112",
    "HeapCommit, 119716663, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e04fe000, 0x00004000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 119716665, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e04fdfc0, 16384, 110144, 83181568, 92524544, 6, 24792256",
    "HeapCommit, 162233772, areka.exe (38208), 34596, 0x00000292d0370000, 0x00000292e0502000, 0x00002000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162233781, areka.exe (38208), 34596, 0x00000292d0370000, 0x00000292e0501fc0, 8192, 100432, 83189760, 92524544, 6, 24881328",
    "HeapCommit, 162676459, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0504000, 0x00021000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162676475, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0503fc0, 135168, 98224, 83324928, 92524544, 6, 24997968",
    "HeapCommit, 162676709, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0525000, 0x0000d000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162676714, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0524fc0, 53248, 102304, 83378176, 92524544, 6, 25047136",
    "HeapCommit, 162677772, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0532000, 0x0000d000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162677786, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0531fc0, 53248, 105056, 83431424, 92524544, 6, 25097632",
    "HeapCommit, 162678407, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e053f000, 0x0000d000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162678415, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e053efc0, 53248, 107808, 83484672, 92524544, 6, 25148128",
    "HeapCommit, 162679520, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e054c000, 0x0000d000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162679532, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e054bfc0, 53248, 103872, 83537920, 92524544, 6, 25205312",
    "HeapCommit, 162728923, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0559000, 0x00006000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162728932, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0558fc0, 24576, 99296, 83562496, 92524544, 6, 25236512",
    "HeapCommit, 162729529, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e055f000, 0x00002000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162729541, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e055efc0, 8192, 92672, 83570688, 92524544, 6, 25251328",
    "HeapCommit, 162729800, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0561000, 0x00009000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 162729809, areka.exe (38208), 14060, 0x00000292d0370000, 0x00000292e0560fc0, 36864, 94176, 83607552, 92524544, 6, 25286688",
    "HeapCommit, 163057693, areka.exe (38208), 18264, 0x00000292d0370000, 0x00000292e056a000, 0x00002000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 163057713, areka.exe (38208), 18264, 0x00000292d0370000, 0x00000292e0569fc0, 8192, 98128, 83615744, 92524544, 6, 25292976",
    "HeapCommit, 217007202, areka.exe (38208), 18264, 0x00000292d0370000, 0x00000292e056c000, 0x00002000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 217007208, areka.exe (38208), 18264, 0x00000292d0370000, 0x00000292e056bfc0, 8192, 120800, 83623936, 92524544, 6, 25276704",
    "HeapCommit, 243258447, areka.exe (38208), 8316, 0x00000292d0370000, 0x00000292e056e000, 0x00009000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 243258452, areka.exe (38208), 8316, 0x00000292d0370000, 0x00000292e056dfc0, 36864, 142288, 83660800, 92524544, 6, 25355568",
    "HeapCommit, 243273883, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e0577000, 0x00006000, FIND_AND_COMMIT_PAGES",
    "HeapExtend, 243273888, areka.exe (38208), 20420, 0x00000292d0370000, 0x00000292e0576fc0, 24576, 151280, 83685376, 92524544, 6, 25006720",
)


def case_heap4_extents(ng: list[str]) -> None:
    """heap-4 の heap-extents.txt の T=2（92.0 KB）と T=4（524.0 KB）を同じ記録の行から再現する。"""
    headers = dict(heap_map.parse_header_line(h) for h in (HEADER_EXTEND, HEADER_COMMIT))
    hm = _build([e for e in (heap_map.parse_dumper_line(line, headers) for line in HEAP4_EXTEND_LINES) if e])
    _check(ng, "heap4.extents", [hm.extents_at(t * 60000) for t in (2, 4)], [92.0, 524.0])
    _check(ng, "heap4.kinds", (hm.kind_counts["HeapExtend"], hm.kind_counts["HeapCommit"]), (18, 18))


def case_stack_matching(ng: list[str]) -> None:
    """経路の行は同じスレッド・同じ時刻の最後の確保に付く。間に他の行が挟まっても、番号が 1 に戻れば付けない。"""
    events = (_extend(1000, 0x10000, 0x10000)
              + [_ev("HeapAlloc", 1100, TID_UI, Address=hex(0x10020), Size=hex(0x10)),
                 _ev("HeapAlloc", 1100, TID_DRIVER, Address=hex(0x10040), Size=hex(0x10))]
              + _stack(1100, TID_UI, RUST_STACK)
              + _stack(1100, TID_UI, DRIVER_STACK)
              + _stack(1100, TID_DRIVER, CALLED_STACK)
              + _stack(1200, TID_DRIVER, RUST_STACK))
    step = _build(events).steps(5.0)[0]
    _check(ng, "stack_matching", [(b.address, b.path, b.path_class) for b in step.pins],
           [(0x10020, "areka.exe!areka_seriko::looper::LoopRuntime::on_tick", PathClass.AREKA),
            (0x10040, "areka.exe!wintf::ecs::graphics::composite::SurfaceComposite::present",
             PathClass.AREKA_CALLED)])


def case_add_stack_matches_apply(ng: list[str]) -> None:
    """`add_stack` の速い道は `Stack` の `DumperEvent` を `apply` に渡すのと同じ地図を組む。"""
    events = _one_step_events()
    slow, fast = _build(events), HeapMap()
    for e in events:
        if e.kind == "Stack":
            fast.add_stack(e.ts_ms, e.thread_id, int(e.fields["No."]), e.fields["Image!Function"])
        else:
            fast.apply(e)
    _check(ng, "add_stack.same", (heap_map.render_steps(fast.steps(5.0)), fast.kind_counts),
           (heap_map.render_steps(slow.steps(5.0)), slow.kind_counts))


# --- 入口（heap-map.py）---------------------------------------------------------

def _load_entry():
    spec = importlib.util.spec_from_file_location("heap_map_entry", _TOOLS_DIR / "heap-map.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


DUMP_HEADERS = (
    "BeginHeader",
    "              HeapAlloc,  TimeStamp,     Process Name ( PID),   ThreadID,         HeapHandle,"
    "            Address,       Size, Source",
    "               HeapFree,  TimeStamp,     Process Name ( PID),   ThreadID,         HeapHandle,"
    "            Address, __Reserved, Source",
    "             HeapExtend,  TimeStamp,     Process Name ( PID),   ThreadID,         HeapHandle,"
    "            Address,  CommittedSize,      FreeSpace, CommittedSpace,  ReservedSpace, NoOfUCR,  AllocatedSize",
    "           HeapContract,  TimeStamp,     Process Name ( PID),   ThreadID,         HeapHandle,"
    "       DeCommitAddr,   DeCommitSize,      FreeSpace, CommittedSpace,  ReservedSpace, NoOfUCR,  AllocatedSize",
    "                  Stack,  TimeStamp,   ThreadID, No.,            Address,            Image!Function",
    "EndHeader",
)
#: 範囲 1 つ（64 KB）に areka の留め具 1 つと外のスレッドの解放された塊 1 つ。範囲の前の塊の経路は読み飛ばす。
DUMP_BODY = (
    "              HeapAlloc,     900000,        areka.exe (38208),        100, 0x0000000000300000,"
    " 0x0000000000001000, 0x00000040, LOWFRAG",
    "                  Stack,     900000,        100,   1, 0x00007ffb00000001,        ntdll.dll!RtlAllocateHeap",
    "                  Stack,     900000,        100,   2, 0x00007ff700000005,        areka.exe!main",
    "             HeapExtend,    1000000,        areka.exe (38208),        100, 0x0000000000300000,"
    " 0x000000000000ffc0, 65536, 0, 0, 0, 0, 0",
    "              HeapAlloc,    1100000,        areka.exe (38208),        100, 0x0000000000300000,"
    " 0x0000000000010020, 0x00000100, LOWFRAG",
    "                  Stack,    1100000,        100,   1, 0x00007ffb00000001,        ntdll.dll!RtlAllocateHeap",
    "                  Stack,    1100000,        100,   2, 0x00007ff700000002,"
    "        areka.exe!core::ptr::drop_in_place<tuple$<u32,alloc::string::String> >",
    "                  Stack,    1100000,        100,   3, 0x00007ff700000003,"
    "        areka.exe!areka_seriko::looper::LoopRuntime::on_tick",
    "              HeapAlloc,    1200000,        areka.exe (38208),        200, 0x0000000000300000,"
    " 0x0000000000010200, 0x00000080, LOWFRAG",
    "                  Stack,    1200000,        200,   1, 0x00007ffb00000001,        ntdll.dll!RtlAllocateHeap",
    "                  Stack,    1200000,        200,   2, 0x00007ffb00000004,        igd10umt64xe.dll!0x00007ffb11112222",
    "               HeapFree,    1500000,        areka.exe (38208),        200, 0x0000000000300000,"
    " 0x0000000000010200,           , LOWFRAG",
)
TRACESTATS = ("Number of Processors : 22", "Total # Lost Buffers : 0", "Total # Lost Events  : {lost}", "")


def _entry_inputs(root: Path, name: str, lines: tuple[str, ...], lost: int = 0) -> tuple[Path, Path]:
    dump, stats = root / f"{name}.dump.txt", root / f"{name}.tracestats.txt"
    dump.write_text("\n".join(lines) + "\n", encoding="utf-8")
    stats.write_text("\n".join(TRACESTATS).format(lost=lost), encoding="utf-8")
    return dump, stats


def _result_line(stdout: str) -> str:
    lines = stdout.splitlines()
    return lines[-1] if lines else ""


def case_entry(ng: list[str]) -> None:
    entry = _load_entry()
    with work_dir("heap-map-") as root:
        dump, stats = _entry_inputs(root, "ok", DUMP_HEADERS + DUMP_BODY)
        texts = []
        for out in (root / "out1", root / "out2"):
            code, stdout, _err = invoke(entry.main, ["--dump", str(dump), "--tracestats", str(stats),
                                                     "--out", str(out)], 9)
            _check(ng, "entry.ok.code", code, 0)
            line = _result_line(stdout)
            want = ("HEAP-MAP RESULT code=0 steps=1 areka_steps=1 external_steps=0 unpinned_steps=0 "
                    "no_stack_steps=0 lost_buffers=0 lost_events=0 missing=none no_stack_mode=0 out=")
            _check(ng, "entry.ok.result", line[:len(want)], want)
            _check(ng, "entry.ok.terminal", (stdout.isascii(), len(stdout.splitlines()) <= 3), (True, True))
            names = sorted(p.name for p in out.iterdir()) if out.is_dir() else []
            _check(ng, "entry.ok.files", names, sorted(entry.OUTPUT_FILES))
            texts.append([(out / n).read_bytes() for n in sorted(entry.OUTPUT_FILES)] if names else [])
        _check(ng, "entry.ok.deterministic", texts[0], texts[1])
        steps = (root / "out1" / entry.STEPS_FILE).read_text(encoding="utf-8")
        for want in ("path=areka.exe!areka_seriko::looper::LoopRuntime::on_tick", "free_ms=1500.000",
                     "class=external-thread"):
            if want not in steps:
                ng.append(f"entry.ok.steps: {want!a} missing")
        summary = (root / "out1" / entry.SUMMARY_FILE).read_text(encoding="utf-8")
        for want in ("code=0 steps=1 areka_steps=1", "kind HeapAlloc=3", "kind Stack=7", "step_gap_sec=5"):
            if want not in summary:
                ng.append(f"entry.ok.summary: {want!a} missing")
        extents = (root / "out1" / entry.EXTENTS_FILE).read_text(encoding="utf-8")
        _check(ng, "entry.ok.extents", extents, "T=1 extents_kb=64.0 live_kb=0.3\n")

        no_extend = tuple(line for line in DUMP_HEADERS + DUMP_BODY if "HeapExtend," not in line)
        dump, stats = _entry_inputs(root, "missing", no_extend)
        out = root / "out-missing"
        code, stdout, _err = invoke(entry.main, ["--dump", str(dump), "--tracestats", str(stats),
                                                 "--out", str(out)], 9)
        _check(ng, "entry.missing", (code, " missing=HeapExtend " in _result_line(stdout), out.exists()),
               (4, True, False))

        no_stack = tuple(line for line in DUMP_HEADERS + DUMP_BODY if line not in DUMP_BODY or "Stack," not in line)
        dump, stats = _entry_inputs(root, "nostack", no_stack)
        code, stdout, _err = invoke(entry.main, ["--dump", str(dump), "--tracestats", str(stats),
                                                 "--out", str(out)], 9)
        _check(ng, "entry.no_stack_events", (code, " missing=Stack " in _result_line(stdout), out.exists()),
               (4, True, False))
        no_stack_kind = tuple(line for line in DUMP_HEADERS + DUMP_BODY if "Stack," not in line)
        for name, lines in (("events", no_stack), ("kind", no_stack_kind)):
            dump, stats = _entry_inputs(root, f"nostack-{name}", lines)
            code, stdout, _err = invoke(entry.main, ["--dump", str(dump), "--tracestats", str(stats),
                                                     "--out", str(out)], 9)
            _check(ng, f"entry.no_stack.{name}.default", (code, " missing=Stack no_stack_mode=0 " in
                                                          _result_line(stdout), out.exists()), (4, True, False))
            flagged = root / f"out-nostack-{name}"
            code, stdout, _err = invoke(entry.main, ["--dump", str(dump), "--tracestats", str(stats),
                                                     "--out", str(flagged), "--no-stack"], 9)
            line = _result_line(stdout)
            _check(ng, f"entry.no_stack.{name}.flag", (code, " missing=none no_stack_mode=1 " in line,
                                                       " steps=1 " in line, " no_stack_steps=1 " in line,
                                                       len(list(flagged.iterdir())) if flagged.is_dir() else 0),
                   (0, True, True, True, len(entry.OUTPUT_FILES)))

        dump, stats = _entry_inputs(root, "lost", DUMP_HEADERS + DUMP_BODY, lost=1)
        code, stdout, _err = invoke(entry.main, ["--dump", str(dump), "--tracestats", str(stats),
                                                 "--out", str(out)], 9)
        _check(ng, "entry.lost", (code, " lost_events=1 " in _result_line(stdout), out.exists()), (4, True, False))

        code, _out, _err = invoke(entry.main, ["--dump", str(dump), "--tracestats", str(stats),
                                               "--out", str(root / "out1")], 9)
        _check(ng, "entry.out_exists", code, 3)
        code, _out, _err = invoke(entry.main, ["--dump", str(dump), "--out", str(out)], 9)
        _check(ng, "entry.no_tracestats", code, 3)
        code, _out, _err = invoke(entry.main, [str(dump), "--out", str(REPO_ROOT / "tools" / "heap-map-out")], 9)
        _check(ng, "entry.etl_out_outside_target", (code, (REPO_ROOT / "tools" / "heap-map-out").exists()), (3, False))
        with mock.patch.object(entry, "XPERF_DEFAULT_PATH", str(root / "no-xperf.exe")), \
                mock.patch.dict(entry.os.environ, {"PATH": ""}):
            code, stdout, _err = invoke(entry.main, [str(dump), "--out", str(out)], 9)
        _check(ng, "entry.xperf_missing", (code, stdout.isascii(), out.exists()), (1, True, False))


FIXTURES = _TOOLS_DIR / "fixtures-heap-map"
PIN_FREE_LINE = ("               HeapFree,    1700000,        areka.exe (38208),        100, 0x0000000000300000,"
                 " 0x0000000000010020,           , LOWFRAG")


def _fixture_run(entry, dump: Path, stats: Path, out: Path) -> tuple[int, str]:
    code, stdout, _err = invoke(entry.main, ["--dump", str(dump), "--tracestats", str(stats), "--out", str(out)], 9)
    return code, _result_line(stdout).partition(" out=")[0]


def case_fixtures(ng: list[str]) -> None:
    entry = _load_entry()
    ok, lost = FIXTURES / "tracestats-ok.txt", FIXTURES / "tracestats-lost.txt"
    want_ok = ("HEAP-MAP RESULT code=0 steps={n} areka_steps={n} external_steps=0 unpinned_steps=0 no_stack_steps=0 "
                "lost_buffers=0 lost_events=0 missing=none no_stack_mode=0")
    with work_dir("heap-map-fx-") as root:
        for name, steps in (("one-step", 1), ("no-step", 0)):
            out = root / name
            code, line = _fixture_run(entry, FIXTURES / f"{name}.dump.txt", ok, out)
            _check(ng, f"fixture.{name}.result", (code, line), (0, want_ok.format(n=steps)))
            for want in sorted((FIXTURES / f"expected-{name}").iterdir()):
                got = (out / want.name).read_bytes() if (out / want.name).is_file() else None
                _check(ng, f"fixture.{name}.{want.name}", got, want.read_bytes())
            _check(ng, f"fixture.{name}.files", len(list(out.iterdir())), len(entry.OUTPUT_FILES))
        code, line = _fixture_run(entry, FIXTURES / "missing-extend.dump.txt", ok, root / "m")
        _check(ng, "fixture.missing", (code, line.endswith(" missing=HeapExtend no_stack_mode=0"), (root / "m").exists()),
               (4, True, False))
        code, line = _fixture_run(entry, FIXTURES / "one-step.dump.txt", lost, root / "l")
        _check(ng, "fixture.lost", (code, " lost_events=1 " in line + " ", (root / "l").exists()), (4, True, False))

        perturbed = root / "perturbed.dump.txt"
        perturbed.write_bytes(((FIXTURES / "one-step.dump.txt").read_text(encoding="utf-8").rstrip("\n")
                               + "\n" + PIN_FREE_LINE + "\n").encode("utf-8"))
        out = root / "p"
        code, line = _fixture_run(entry, perturbed, ok, out)
        pins = (out / entry.PINS_FILE).read_bytes() if out.is_dir() else b""
        _check(ng, "fixture.perturbed.differs", pins != (FIXTURES / "expected-one-step" / entry.PINS_FILE).read_bytes(),
               True)
        _check(ng, "fixture.perturbed.unpinned", (code, " unpinned_steps=1 " in line + " ", b" pins=0" in pins),
               (0, True, True))


TALKS_RESULT = ("HEAP-MAP RESULT code=0 steps=1 areka_steps=1 external_steps=0 unpinned_steps=0 no_stack_steps=0 "
                "lost_buffers=0 lost_events=0 missing=none no_stack_mode=0 talks=5 survivors=8 growing_groups=1 "
                "growing_live_groups=1 growing_areka_groups=2 high_water_groups=1 prewindow_frees=2 "
                "prewindow_frees_unknown=2 read_sec=-")


def _no_read_sec(data: bytes) -> bytes:
    """`read_sec` は読みにかかった秒なので、期待の文字では `-` に置く。"""
    return re.sub(rb"read_sec=[0-9.]+", b"read_sec=-", data)


def _talks_run(entry, out: Path, run: str, stats: str = "tracestats-start.txt",
               extra: Sequence[str] = ()) -> tuple[int, str]:
    code, stdout, _err = invoke(entry.main, ["--dump", str(FIXTURES / "talks.dump.txt"), "--tracestats",
                                             str(FIXTURES / stats), "--out", str(out),
                                             "--run-dir", str(FIXTURES / run), *extra], 9)
    return code, _no_read_sec(_result_line(stdout).partition(" out=")[0].encode()).decode()


def case_fixtures_talks(ng: list[str]) -> None:
    entry = _load_entry()
    expected = FIXTURES / "expected-talks"
    with work_dir("heap-map-talks-") as root:
        out = root / "ok"
        _check(ng, "talks.result", _talks_run(entry, out, "talks-run"), (0, TALKS_RESULT))
        _check(ng, "talks.files", sorted(p.name for p in out.iterdir()) if out.is_dir() else [],
               sorted(p.name for p in expected.iterdir()))
        for want in sorted(expected.iterdir()):
            got = _no_read_sec((out / want.name).read_bytes()) if (out / want.name).is_file() else None
            _check(ng, f"talks.{want.name}", got, want.read_bytes())

        out = root / "plain"
        code, line = _fixture_run(entry, FIXTURES / "talks.dump.txt", FIXTURES / "tracestats-start.txt", out)
        _check(ng, "talks.plain.result", (code, line.endswith(" no_stack_mode=0")), (0, True))
        _check(ng, "talks.plain.files", sorted(p.name for p in out.iterdir()), sorted(entry.OUTPUT_FILES))
        for name in (entry.STEPS_FILE, entry.PINS_FILE, entry.EXTENTS_FILE):
            _check(ng, f"talks.plain.{name}", (out / name).read_bytes(), (expected / name).read_bytes())

        out = root / "shifted"
        code, _line = _talks_run(entry, out, "talks-run-shifted")
        survivors = (out / entry.SURVIVORS_FILE).read_text(encoding="utf-8") if out.is_dir() else ""
        _check(ng, "talks.shifted.alignment", (code, " source=tracestats+marker " in survivors,
                                               " offset_ms=2200.000" in survivors), (0, True, True))
        _check(ng, "talks.shifted.starts",
               re.findall(r"^cycle [1-9]\d* .*? start_ms=(\S+)", survivors, re.MULTILINE),
               ["10200.000", "20200.000", "30200.000", "40200.000", "50200.000"])

        def cycles(path: Path) -> list[str]:
            text = path.read_text(encoding="utf-8") if path.is_file() else ""
            return [re.sub(r" stacks=\S+", "", s) for s in text.splitlines() if s.startswith("group ")]

        _check(ng, "talks.shifted.cycles", cycles(out / entry.TALKS_FILE), cycles(expected / entry.TALKS_FILE))

        for case, run, stats, missing in (("no_start", "talks-run", "tracestats-no-start.txt", "etl_start_time"),
                                          ("bad_time", "talks-run-bad-time", "tracestats-start.txt",
                                           "time_alignment")):
            out = root / case
            code, line = _talks_run(entry, out, run, stats)
            _check(ng, f"talks.{case}", (code, line.endswith(f" missing={missing} no_stack_mode=0"), out.exists()),
                   (4, True, False))
        out = root / "with-no-stack"
        code, _line = _talks_run(entry, out, "talks-run", extra=("--no-stack",))
        _check(ng, "talks.run_dir_no_stack", (code, out.exists()), (3, False))


def run_cases(ng: list[str]) -> None:
    for case in (case_one_step, case_unpinned_after_free, case_external_only, case_areka_called, case_empty_step,
                 case_step_grouping, case_realloc, case_extents_and_live, case_classify, case_deterministic,
                 case_parse_line, case_heap4_extents, case_stack_matching, case_fold_after_free, case_no_stack,
                 case_extend_offset, case_free_clears_stack, case_add_stack_matches_apply, case_stack_table,
                 case_stack_resolver, case_prewindow_frees, case_survivors, case_draw_marks, case_live_snapshots,
                 case_marker_times, case_entry, case_fixtures, case_fixtures_talks):
        try:
            case(ng)
        except Exception as exc:  # noqa: BLE001
            ng.append(f"{case.__name__}: raised {type(exc).__name__}: {ascii(str(exc))}")


def main() -> int:
    import heap_talks_selftest

    failures: list[str] = []
    run_cases(failures)
    heap_talks_selftest.run_cases(failures)
    for item in failures:
        sys.stderr.write(f"[selftest] NG {item}\n")
    print(f"HEAP-MAP selftest code={1 if failures else 0} ng={len(failures)}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
