#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""`heap_map` の核の自己試験（手で組んだ出来事の並びを地図へ足し、段・留め具・帰し方・Extents を比べる）。

    python tools/perf/heap_map_selftest.py

ファイルも xperf も使わない。各ケースは `run_cases(failures)` に並び、違いを `failures` へ足す。
"""

from __future__ import annotations

import sys
from pathlib import Path

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import heap_map  # noqa: E402
from heap_map import DumperEvent, HeapMap, PathClass  # noqa: E402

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


def _build(events: list[DumperEvent]) -> HeapMap:
    hm = HeapMap()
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
    _check(ng, "fold.freed_frames", [(r.address, r.frames is None) for r in hm._kept], [(0x10020, False), (0x10200, True)])
    freed = [b for b in hm.steps(5.0)[0].occupants if b.free_ms is not None]
    _check(ng, "fold.freed_block", [(b.path, b.path_class) for b in freed],
           [("igd10umt64xe.dll!0x00007ffb11112222", PathClass.EXTERNAL_THREAD)])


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


def run_cases(ng: list[str]) -> None:
    for case in (case_one_step, case_unpinned_after_free, case_external_only, case_areka_called, case_empty_step,
                 case_step_grouping, case_realloc, case_extents_and_live, case_classify, case_deterministic,
                 case_parse_line, case_heap4_extents, case_stack_matching, case_fold_after_free, case_no_stack,
                 case_extend_offset, case_free_clears_stack):
        try:
            case(ng)
        except Exception as exc:  # noqa: BLE001
            ng.append(f"{case.__name__}: raised {type(exc).__name__}: {ascii(str(exc))}")


if __name__ == "__main__":
    failures: list[str] = []
    run_cases(failures)
    for item in failures:
        sys.stderr.write(f"[selftest] NG {item}\n")
    print(f"HEAP-MAP selftest code={1 if failures else 0} ng={len(failures)}")
    sys.exit(1 if failures else 0)
