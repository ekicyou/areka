#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""ヒープの記録の番地の地図を組み、Extents の段を経路と寿命に分ける核。

入口（`heap-map.py`）が `xperf -a dumper -add_fieldnames` の行を `parse_header_line`・`parse_dumper_line`
で出来事に解き、記録の時刻順に `HeapMap.apply` へ渡す。核はファイルも端末も触らず、書き出しは文字で返す。
並びは時刻・番地・経路の名前で決め、同じ入力から同じ文字を返す。
"""

from __future__ import annotations

import dataclasses
import enum
import math
from array import array
from bisect import bisect_right, insort
from collections import Counter
from collections.abc import Callable, Iterable, Mapping, Sequence
from typing import Literal

AREKA_IMAGE = "areka.exe"
#: 描画の目印にする描画の API の像。
GRAPHICS_IMAGES = frozenset({"d2d1.dll", "d3d11.dll", "dxgi.dll", "dcomp.dll"})
#: 経路の名前と種別を決めるときに読み飛ばす、ヒープの実装と C の確保の口の像。
HEAP_IMPL_IMAGES = frozenset({"ntdll.dll", "ntoskrnl.exe", "kernel32.dll", "kernelbase.dll", "ucrtbase.dll",
                              "msvcrt.dll", "unknown"})
#: 経路の名前に使わない areka.exe の中の確保の下回り（heap-alloc-count.txt と同じ名付け）。
RUNTIME_PREFIXES = ("alloc::", "core::", "std::", "hashbrown::", "__rust", "__rdl", "__rg_")
MAP_KINDS = frozenset({"HeapAlloc", "HeapFree", "HeapRealloc", "HeapExtend", "HeapCommit", "HeapDecommit",
                       "HeapContract", "Stack"})
NO_STACK = "(no stack)"
NONE = "-"
PAGE = 0x1000


class PathClass(enum.Enum):
    AREKA = "areka"
    AREKA_CALLED = "areka-called"
    EXTERNAL_THREAD = "external-thread"
    UNKNOWN = "unknown"


@dataclasses.dataclass(frozen=True)
class DumperEvent:
    kind: str
    ts_ms: float
    thread_id: int
    fields: Mapping[str, str]


@dataclasses.dataclass(frozen=True)
class Block:
    address: int
    size: int
    thread_id: int
    alloc_ms: float
    free_ms: float | None
    path: str
    path_class: PathClass
    subsegment: int | None


@dataclasses.dataclass(frozen=True)
class Step:
    start_ms: float
    end_ms: float
    ranges: tuple[tuple[int, int], ...]
    added_kb: float
    occupants: tuple[Block, ...]
    pins: tuple[Block, ...]
    attributed_to: Literal["areka", "external", "none"]
    unpinned: bool
    no_stack: bool


@dataclasses.dataclass(frozen=True)
class PrewindowFrees:
    count: int
    known_count: int
    known_bytes: int


@dataclasses.dataclass(frozen=True)
class Survivor:
    address: int
    size: int
    thread_id: int
    alloc_ms: float
    stack_id: int | None
    path: str
    path_class: PathClass
    in_new_range: bool


@dataclasses.dataclass(frozen=True)
class DrawMark:
    t_ms: float
    thread_id: int
    stack_id: int


@dataclasses.dataclass(frozen=True)
class LiveSnapshot:
    t_ms: float
    by_stack: Mapping[int, tuple[int, int]]


def is_draw_stack(frames: Sequence[str]) -> bool:
    """経路（内側から）に描画の API の像があり、その外側に areka.exe のフレームがある。"""
    images = [f.partition("!")[0].lower() for f in frames]
    inner = next((i for i, image in enumerate(images) if image in GRAPHICS_IMAGES), None)
    return inner is not None and AREKA_IMAGE in images[inner + 1:]


def parse_header_line(line: str) -> tuple[str, tuple[str, ...]]:
    """`BeginHeader` と `EndHeader` の間の 1 行を (種類, 種類の後の欄の名前) に解く。"""
    cols = [c.strip() for c in line.split(",")]
    return cols[0], tuple(cols[1:])


def parse_dumper_line(line: str, headers: Mapping[str, Sequence[str]]) -> DumperEvent | None:
    """値の行を出来事に解く。地図に使う種類でない行と空の行は None。"""
    kind, sep, rest = line.partition(",")
    kind = kind.strip()
    if not sep or kind not in MAP_KINDS or kind not in headers:
        return None
    names = headers[kind]
    # 最後の欄（経路の `Image!Function`）は Rust の型引数の `,` を含むので、欄の数で切る。
    values = [v.strip() for v in rest.split(",", len(names) - 1)]
    fields = dict(zip(names, values))
    ts_ms = int(fields.pop("TimeStamp")) / 1000
    tid = int(fields.pop("ThreadID"))
    return DumperEvent(kind, ts_ms, tid, fields)


def _int(text: str) -> int:
    return int(text, 16) if text.lower().startswith("0x") else int(text)


def classify(frames: Sequence[str]) -> tuple[str, PathClass]:
    """経路（内側から）の名前と種別。名前は最も内側の areka.exe のフレーム、無ければ最も内側の外の部品。"""
    if not frames:
        return NO_STACK, PathClass.UNKNOWN
    split = [(f.partition("!")[0].lower(), f.partition("!")[2], f) for f in frames]
    areka = [(func, f) for image, func, f in split if image == AREKA_IMAGE]
    caller = next(((image, f) for image, _func, f in split if image not in HEAP_IMPL_IMAGES), None)
    if areka:
        name = next((f for func, f in areka if not func.startswith(RUNTIME_PREFIXES) and not func.startswith("0x")),
                    areka[0][1])
        own = caller is not None and caller[0] == AREKA_IMAGE
        return name, PathClass.AREKA if own else PathClass.AREKA_CALLED
    return (caller[1] if caller else frames[0]), PathClass.EXTERNAL_THREAD


class StackTable:
    """経路の表。同じフレームの並びは同じ番号で、名前と種別は引くときに付ける。"""

    def __init__(self) -> None:
        self._ids: dict[tuple[str, ...], int] = {}
        self._raw: list[tuple[str, ...]] = []
        self._resolved: dict[str, str] = {}

    def intern(self, frames: Sequence[str]) -> int:
        key = tuple(frames)
        sid = self._ids.get(key)
        if sid is None:
            sid = self._ids[key] = len(self._raw)
            self._raw.append(key)
        return sid

    def raw(self, stack_id: int) -> tuple[str, ...]:
        return self._raw[stack_id]

    def frames(self, stack_id: int) -> tuple[str, ...]:
        raw = self._raw[stack_id]
        return tuple(self._resolved.get(f, f) for f in raw) if self._resolved else raw

    def name(self, stack_id: int) -> tuple[str, PathClass]:
        # 種別は解く前の並びで決める（解き手が像の名を変えても種別は変わらない）。
        return classify(self.frames(stack_id))[0], classify(self._raw[stack_id])[1]

    def set_resolver(self, resolve: Callable[[Sequence[str]], dict[str, str]]) -> None:
        self._resolved = dict(resolve(sorted({f for raw in self._raw for f in raw})))


class _Rec:
    """`frames` は経路の行を受ける間だけ持つ。新しい範囲の塊は解放の時に経路の表の番号へ畳み、ほかは捨てる。"""

    __slots__ = ("address", "size", "thread_id", "alloc_ms", "free_ms", "frames", "range_idx", "stack_id")

    def __init__(self, address: int, size: int, thread_id: int, alloc_ms: float, range_idx: int | None) -> None:
        self.address = address
        self.size = size
        self.thread_id = thread_id
        self.alloc_ms = alloc_ms
        self.free_ms: float | None = None
        self.frames: list[str] | None = []
        self.range_idx = range_idx
        self.stack_id: int | None = None

    def fold(self, stacks: StackTable) -> None:
        if self.frames:
            self.stack_id = stacks.intern(self.frames)
        self.frames = None

    def block(self, stacks: StackTable) -> Block:
        path, path_class = (NO_STACK, PathClass.UNKNOWN) if self.stack_id is None else stacks.name(self.stack_id)
        # dumper の LFH の区画の出来事は区画の記述子の番地しか持たず、塊の番地を区画に結べない。
        return Block(self.address, self.size, self.thread_id, self.alloc_ms, self.free_ms, path, path_class, None)


class HeapMap:
    """確定した範囲の表と生きている塊の表。出来事は記録の時刻順に `apply` へ渡す。

    `snapshot_ms` を渡すと、出来事がその時刻を越えたときの生きている量を経路ごとに控える。`talk_starts_ms` を渡すと、
    その区切りごとに経路ごとの最初の確保の時刻を持つ（`marker_times`）。
    """

    def __init__(self, *, snapshot_ms: Sequence[float] = (), talk_starts_ms: Sequence[float] = ()) -> None:
        self.kind_counts: Counter[str] = Counter()
        self.stacks = StackTable()
        self._live: dict[int, _Rec] = {}
        self._kept: list[_Rec] = []
        self._stack_target: dict[int, tuple[float, _Rec]] = {}
        self._ranges: list[tuple[int, int, float]] = []
        self._sorted: list[tuple[int, int, int]] = []
        self._sorted_starts: list[int] = []
        self._max_end: list[int] = []
        self._extent_t: list[float] = []
        self._extent_bytes: list[int] = []
        self._live_t = array("d")
        self._live_bytes_at = array("q")
        self._live_bytes = 0
        self._prewindow = [0, 0, 0]
        self._last_ms = 0.0
        self._snap_ms = sorted(snapshot_ms, reverse=True)
        self._next_snap = self._snap_ms[-1] if self._snap_ms else math.inf
        self._snapshots: list[LiveSnapshot] = []
        self._marks: list[DrawMark] = []
        self._draw_sid: dict[int, bool] = {}
        self._talk_ms = sorted(talk_starts_ms)
        self._first_alloc: list[dict[int, float]] = [{} for _ in self._talk_ms]

    def apply(self, event: DumperEvent) -> None:
        self.kind_counts[event.kind] += 1
        f = event.fields
        t = event.ts_ms
        kind = event.kind
        self._last_ms = t
        if t > self._next_snap:
            self._snapshot(t)
        if kind == "HeapAlloc":
            self._alloc(t, event.thread_id, _int(f["Address"]), _int(f["Size"]))
        elif kind == "HeapFree":
            self._untarget(event.thread_id)
            self._free(t, _int(f["Address"]))
        elif kind == "HeapRealloc":
            self._free(t, _int(f["OldAddress"]), _int(f["OldSize"]))
            self._alloc(t, event.thread_id, _int(f["NewAddress"]), _int(f["NewSize"]))
        elif kind == "Stack":
            self._stack(t, event.thread_id, int(f["No."]), f["Image!Function"])
        # HeapCommit・HeapDecommit は同じ領域を HeapExtend・HeapContract と対で出すので、足すと二重になる
        # （heap-4 の heap-extents.txt の T=2・T=4 は HeapExtend の CommittedSize の和だけで合う）。
        # HeapExtend の Address は確定したページの 0x40 前を指すので、ページの頭へ上げる（HeapCommit の Block と同じ）。
        elif kind == "HeapExtend":
            self._add_range(t, -(-_int(f["Address"]) // PAGE) * PAGE, _int(f["CommittedSize"]))
        elif kind == "HeapContract":
            self._add_extent(t, -_int(f["DeCommitSize"]))

    def add_stack(self, t_ms: float, thread_id: int, no: int, frame: str) -> None:
        """`Stack` の行を `DumperEvent` を作らずに足す（`apply` と同じ結果・行の大半が `Stack` なので速い道）。"""
        self.kind_counts["Stack"] += 1
        self._last_ms = t_ms
        if t_ms > self._next_snap:
            self._snapshot(t_ms)
        self._stack(t_ms, thread_id, no, frame)

    def stack_targets(self) -> Mapping[int, object]:
        """経路の行を待っている確保（スレッドごと）の生きた表。空の間に来た `Stack` の行はどの塊にも付かない。"""
        return self._stack_target

    def set_resolver(self, resolve: Callable[[Sequence[str]], dict[str, str]]) -> None:
        """生きている塊の経路も表へ畳んでから、経路の表に解き手を渡す。"""
        self._close_targets()
        self.stacks.set_resolver(resolve)

    def prewindow_frees(self) -> PrewindowFrees:
        """窓の前に確保された塊の解放の数。大きさの分かったもの（`HeapRealloc` の `OldSize`）は生きている量から引いてある。"""
        return PrewindowFrees(*self._prewindow)

    def survivors(self) -> list[Survivor]:
        """読み終えた時に生きている塊の全部（確保の時刻・番地の順）。読み終えた後（解き手を渡すなら渡した後）に呼ぶ。"""
        self._close_targets()
        out = []
        for rec in self._live.values():
            path, path_class = (NO_STACK, PathClass.UNKNOWN) if rec.stack_id is None else self.stacks.name(rec.stack_id)
            out.append(Survivor(rec.address, rec.size, rec.thread_id, rec.alloc_ms, rec.stack_id, path, path_class,
                                rec.range_idx is not None))
        return sorted(out, key=lambda s: (s.alloc_ms, s.address))

    def draw_marks(self) -> list[DrawMark]:
        """描画の目印（時刻の順）。読み終えた後に呼ぶ。"""
        self._close_targets()
        return sorted(self._marks, key=lambda m: (m.t_ms, m.thread_id, m.stack_id))

    def live_snapshots(self) -> list[LiveSnapshot]:
        return list(self._snapshots)

    def marker_times(self, is_marker: Callable[[Sequence[str]], bool]) -> list[float | None]:
        """トークの区切りごとに、`is_marker` が解いた後の経路に合う最初の確保の時刻（無ければ None）。"""
        self._close_targets()
        hits: dict[int, bool] = {}
        for first in self._first_alloc:
            for sid in first.keys() - hits.keys():
                hits[sid] = is_marker(self.stacks.frames(sid))
        return [min((t for sid, t in first.items() if hits[sid]), default=None) for first in self._first_alloc]

    def last_event_ms(self) -> float:
        return self._last_ms

    def extents_at(self, t_ms: float) -> float:
        i = bisect_right(self._extent_t, t_ms) - 1
        return self._extent_bytes[i] / 1024 if i >= 0 else 0.0

    def live_kb_at(self, t_ms: float) -> float:
        i = bisect_right(self._live_t, t_ms) - 1
        return self._live_bytes_at[i] / 1024 if i >= 0 else 0.0

    def steps(self, gap_sec: float) -> list[Step]:
        self._close_targets()
        groups: list[list[int]] = []
        for idx, (_addr, _size, t) in enumerate(self._ranges):
            if groups and t - self._ranges[groups[-1][-1]][2] <= gap_sec * 1000:
                groups[-1].append(idx)
            else:
                groups.append([idx])
        by_range: dict[int, list[_Rec]] = {}
        for rec in self._kept:
            by_range.setdefault(rec.range_idx, []).append(rec)
        return [self._step(group, by_range) for group in groups]

    def _step(self, group: list[int], by_range: Mapping[int, list[_Rec]]) -> Step:
        occupants = tuple(sorted((rec.block(self.stacks) for idx in group for rec in by_range.get(idx, ())),
                                 key=lambda b: (b.alloc_ms, b.address, b.path)))
        pins = tuple(b for b in occupants if b.free_ms is None)
        deciding = pins if pins else _at_peak(occupants)
        ranges = tuple(sorted((self._ranges[idx][0], self._ranges[idx][1]) for idx in group))
        return Step(self._ranges[group[0]][2], self._ranges[group[-1]][2], ranges,
                    sum(size for _addr, size in ranges) / 1024, occupants, pins, _attribute(deciding), not pins,
                    any(b.path_class is PathClass.UNKNOWN for b in deciding))

    def _alloc(self, t: float, tid: int, addr: int, size: int) -> None:
        if (stale := self._live.get(addr)) is not None:
            self._free(t, stale.address)
        rec = _Rec(addr, size, tid, t, self._range_of(addr))
        self._live[addr] = rec
        if rec.range_idx is not None:
            self._kept.append(rec)
        self._untarget(tid)
        self._stack_target[tid] = (t, rec)
        self._mark_live(t, size)

    def _free(self, t: float, addr: int, old_size: int | None = None) -> None:
        rec = self._live.pop(addr, None)
        if rec is None:
            self._prewindow[0] += 1
            if old_size is not None:
                self._prewindow[1] += 1
                self._prewindow[2] += old_size
                self._mark_live(t, -old_size)
        else:
            rec.free_ms = t
            self._close(rec)
            self._mark_live(t, -rec.size)

    def _stack(self, t: float, tid: int, no: int, frame: str) -> None:
        target = self._stack_target.get(tid)
        if target is None:
            return
        at, rec = target
        if at == t and rec.frames is not None and no == len(rec.frames) + 1:
            rec.frames.append(frame)
        else:
            self._untarget(tid)

    def _untarget(self, tid: int) -> None:
        target = self._stack_target.pop(tid, None)
        if target is not None:
            self._close(target[1])

    def _close_targets(self) -> None:
        for tid in list(self._stack_target):
            self._untarget(tid)

    def _close(self, rec: _Rec) -> None:
        """経路の行が揃った確保を経路の表の番号へ畳み、目印と区切りごとの最初の確保を数える。"""
        if rec.frames is None:
            return
        rec.fold(self.stacks)
        sid = rec.stack_id
        if sid is None:
            return
        draw = self._draw_sid.get(sid)
        if draw is None:
            draw = self._draw_sid[sid] = is_draw_stack(self.stacks.raw(sid))
        if draw:
            self._marks.append(DrawMark(rec.alloc_ms, rec.thread_id, sid))
        k = bisect_right(self._talk_ms, rec.alloc_ms) - 1
        if k >= 0:
            first = self._first_alloc[k]
            if first.get(sid, math.inf) > rec.alloc_ms:
                first[sid] = rec.alloc_ms

    def _snapshot(self, t: float) -> None:
        # 控えの時刻より後の出来事なので、待っている経路の行はもう来ない。
        self._close_targets()
        while self._snap_ms and self._snap_ms[-1] < t:
            by_stack: dict[int, tuple[int, int]] = {}
            for rec in self._live.values():
                key = -1 if rec.stack_id is None else rec.stack_id
                count, size = by_stack.get(key, (0, 0))
                by_stack[key] = (count + 1, size + rec.size)
            self._snapshots.append(LiveSnapshot(self._snap_ms.pop(), by_stack))
        self._next_snap = self._snap_ms[-1] if self._snap_ms else math.inf

    def _mark_live(self, t: float, delta: int) -> None:
        self._live_bytes += delta
        # 1 ms の区切りで持つ（20 分の窓で数百万件の確保を 1 件ずつ持たない）。
        key = float(math.ceil(t))
        if self._live_t and self._live_t[-1] == key:
            self._live_bytes_at[-1] = self._live_bytes
        else:
            self._live_t.append(key)
            self._live_bytes_at.append(self._live_bytes)

    def _add_range(self, t: float, addr: int, size: int) -> None:
        idx = len(self._ranges)
        self._ranges.append((addr, size, t))
        insort(self._sorted, (addr, addr + size, idx))
        self._sorted_starts = [s for s, _e, _i in self._sorted]
        self._max_end = []
        top = 0
        for _s, end, _i in self._sorted:
            top = max(top, end)
            self._max_end.append(top)
        self._add_extent(t, size)

    def _add_extent(self, t: float, delta: int) -> None:
        now = (self._extent_bytes[-1] if self._extent_bytes else 0) + delta
        self._extent_t.append(t)
        self._extent_bytes.append(now)

    def _range_of(self, addr: int) -> int | None:
        """番地を含む範囲のうち最も後に足したもの（どの塊も高々 1 つの段に属する）。"""
        i = bisect_right(self._sorted_starts, addr) - 1
        best: int | None = None
        while i >= 0 and self._max_end[i] > addr:
            _start, end, idx = self._sorted[i]
            if addr < end and (best is None or idx > best):
                best = idx
            i -= 1
        return best



def _attribute(blocks: Iterable[Block]) -> Literal["areka", "external", "none"]:
    """経路の分からない塊（unknown）は areka の側に数える（外に帰して判定を偽の緑にしない）。"""
    classes = {b.path_class for b in blocks}
    if not classes:
        return "none"
    return "external" if classes == {PathClass.EXTERNAL_THREAD} else "areka"


def _at_peak(occupants: Sequence[Block]) -> list[Block]:
    """範囲が最も埋まっていた時点（同じ高さなら早い方）に居た塊。"""
    moves = sorted([(b.alloc_ms, 1, b.size) for b in occupants]
                   + [(b.free_ms, 0, -b.size) for b in occupants if b.free_ms is not None])
    filled = best = 0
    peak: float | None = None
    for t, _order, delta in moves:
        filled += delta
        if filled > best:
            best, peak = filled, t
    if peak is None:
        return []
    return [b for b in occupants if b.alloc_ms <= peak and (b.free_ms is None or b.free_ms > peak)]


def _ms(value: float | None) -> str:
    return "LIVE" if value is None else f"{value:.3f}"


def _sub(value: int | None) -> str:
    return NONE if value is None else f"0x{value:016x}"


def render_steps(steps: Sequence[Step]) -> str:
    """段ごとに時刻・範囲・置かれた塊（大きさ・経路・種別・確保の時刻・解放の時刻か LIVE）。"""
    out: list[str] = []
    for n, s in enumerate(steps, 1):
        out.append(f"step {n} start_ms={s.start_ms:.3f} end_ms={s.end_ms:.3f} added_kb={s.added_kb:.1f} "
                   f"ranges={len(s.ranges)} occupants={len(s.occupants)} pins={len(s.pins)} "
                   f"attributed={s.attributed_to} unpinned={int(s.unpinned)} no_stack={int(s.no_stack)}")
        out += [f"  range 0x{addr:016x} size_kb={size / 1024:.1f}" for addr, size in s.ranges]
        out += [f"  block 0x{b.address:016x} size={b.size} alloc_ms={_ms(b.alloc_ms)} free_ms={_ms(b.free_ms)} "
                f"class={b.path_class.value} thread={b.thread_id} subsegment={_sub(b.subsegment)} path={b.path}"
                for b in s.occupants]
    return "".join(line + "\n" for line in out)


def render_pins(steps: Sequence[Step]) -> str:
    """段ごと・範囲ごとに、留め具を経路でまとめた数と大きさの合計と種別、段の帰し方と unpinned の印。"""
    out: list[str] = []
    for n, s in enumerate(steps, 1):
        out.append(f"step {n} start_ms={s.start_ms:.3f} attributed={s.attributed_to} unpinned={int(s.unpinned)} "
                   f"no_stack={int(s.no_stack)} pins={len(s.pins)}")
        placed: set[int] = set()
        for addr, size in s.ranges:
            mine = [b for b in s.pins if addr <= b.address < addr + size and b.address not in placed]
            placed.update(b.address for b in mine)
            out.append(f"  range 0x{addr:016x} size_kb={size / 1024:.1f} pins={len(mine)} "
                       f"pin_bytes={sum(b.size for b in mine)}")
            groups: dict[tuple[str, PathClass], list[Block]] = {}
            for b in mine:
                groups.setdefault((b.path, b.path_class), []).append(b)
            out += [f"    count={len(bs)} bytes={sum(b.size for b in bs)} class={cls.value} path={path}"
                    for (path, cls), bs in sorted(groups.items(), key=lambda kv: (kv[0][0], kv[0][1].value))]
    return "".join(line + "\n" for line in out)


def render_extents(hm: HeapMap, bins_min: Sequence[float]) -> str:
    """`heap-extents.txt` と同じ区切り（窓の始めからの分）で Extents と生きている量。"""
    return "".join(f"T={t:g} extents_kb={hm.extents_at(t * 60000):.1f} live_kb={hm.live_kb_at(t * 60000):.1f}\n"
                   for t in bins_min)
