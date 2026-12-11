#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""ヒープの記録の時刻と `run.log` のトークの区切りを合わせ、窓の中のトークの周期を決める読み。

時刻の対応の源は `xperf -a tracestats` の `Start time (UTC)`。dumper の `TimeStamp` は記録の始めからの µs なので、
ETL の ms ＝（UTC − Start time）× 1000。記録の始めは 100 ns の桁を落とさないよう、紀元からの 100 ns の数で持つ。
ファイルも端末も触らない。同じ入力から同じ結果を返す。
"""

from __future__ import annotations

import dataclasses
import re
import statistics
from bisect import bisect_right
from collections.abc import Callable, Iterable, Sequence
from datetime import datetime, timedelta, timezone
from typing import Literal

from heap_map import AREKA_IMAGE, GRAPHICS_IMAGES, NO_STACK, HeapMap, PathClass, PrewindowFrees, Survivor
from perf_lines import parse_timestamp, strip_ansi, to_utc_datetime

AREKA_FRAME = "areka.exe!"
TALK_START_EVENT = "steady_talk"
TALK_DONE_EVENT = "steady_talk_done"
#: SHIORI の返りを受ける関数。`start_talk` は `steady_talk` の記録より前に確保して前の周期へ入るので、この関数の中の記録の後の確保を目印に使う。
SCRIPT_RECEIVE_FUNCTION = "on_shiori_reply"
#: 仲介役が記録の始めの返事を返すまで待つ上限（秒）。
TRACE_START_WAIT_SEC = 600
#: 目印と `steady_talk` の差の中央値がこれ以内なら時刻をずらさない（境の近くの生き残りを数える幅と同じ）。
ZERO_TOLERANCE_MS = 1000.0
SNAPSHOT_LEAD_MS = 5000.0
MIN_TALKS_IN_WINDOW = 3
MISSING_ETL_START = "etl_start_time"
MISSING_TALK_MARKS = "talk_marks"
MISSING_TIME_ALIGNMENT = "time_alignment"
MISSING_TALKS_IN_WINDOW = "talks_in_window"

PATHLIVE_MIN_BYTES = 1024
NONE = "-"
AREKA_SIDE = frozenset({PathClass.AREKA, PathClass.AREKA_CALLED, PathClass.UNKNOWN})
LABEL_ORDER = ("growing", "high-water", "once")

Label = Literal["growing", "high-water", "once"]

_EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)
_START_RE = re.compile(r"^\s*Start time \(UTC\)\s*:\s*(\d{4})/(\d{2})/(\d{2}):(\d{2}):(\d{2}):(\d{2})\.(\d{7})\s*$",
                       re.M)
_EVENT_RE = re.compile(r'\sevent="([^"]*)"')
_TALK_ID_RE = re.compile(r"\stalk_id=(\d+)")
_META_RE = re.compile(r"^\s*(trace_start_utc|trace_stop_utc)\s*=\s*(\S+)\s*$", re.M)


def _ticks(utc: datetime) -> int:
    return (utc - _EPOCH) // timedelta(microseconds=1) * 10


@dataclasses.dataclass(frozen=True)
class TalkMark:
    talk_id: int | None
    utc: datetime


@dataclasses.dataclass(frozen=True)
class TraceMeta:
    trace_start_utc: datetime
    trace_stop_utc: datetime


@dataclasses.dataclass(frozen=True)
class TimeBase:
    """ETL の時刻（記録の始めからの ms）と UTC の対応。`offset_ms` は目印の中央値で合わせた量。"""

    etl_start_100ns: int
    source: Literal["tracestats", "tracestats+marker"] = "tracestats"
    offset_ms: float = 0.0

    @classmethod
    def from_start(cls, etl_start_100ns: int) -> TimeBase:
        return cls(etl_start_100ns)

    @property
    def etl_start_utc(self) -> datetime:
        """記録の始め（µs へ切り捨て）。"""
        return _EPOCH + timedelta(microseconds=self.etl_start_100ns // 10)

    def to_ms(self, utc: datetime) -> float:
        return (_ticks(utc) - self.etl_start_100ns) / 10_000 + self.offset_ms

    def to_utc(self, t_ms: float) -> datetime:
        ticks = self.etl_start_100ns + round((t_ms - self.offset_ms) * 10_000)
        return _EPOCH + timedelta(microseconds=round(ticks / 10))


@dataclasses.dataclass(frozen=True)
class ZeroCheck:
    checked: bool
    marker_count: int
    median_ms: float | None
    spread_ms: float | None


@dataclasses.dataclass(frozen=True)
class Cycle:
    index: int
    talk_id: int | None
    start_ms: float
    done_ms: float | None


def read_etl_start(tracestats_text: str) -> int | None:
    """`tracestats` の最初の `Start time (UTC)` を紀元からの 100 ns の数で。無いか読めなければ None。"""
    m = _START_RE.search(tracestats_text)
    if m is None:
        return None
    year, month, day, hour, minute, sec, frac = (int(g) for g in m.groups())
    try:
        whole = datetime(year, month, day, hour, minute, sec, tzinfo=timezone.utc)
    except ValueError:
        return None
    return _ticks(whole) + frac


def read_talk_marks(run_log_text: str) -> tuple[list[TalkMark], list[datetime]]:
    """`run.log` のトークの始まり（`steady_talk`）と終わり（`steady_talk_done`）。差し替えと閉じは数えない。"""
    starts: list[TalkMark] = []
    dones: list[datetime] = []
    for raw in run_log_text.splitlines():
        line = strip_ansi(raw)
        event = _EVENT_RE.search(line)
        if event is None or event.group(1) not in (TALK_START_EVENT, TALK_DONE_EVENT):
            continue
        at = parse_timestamp(line)
        if at is None:
            continue
        if event.group(1) == TALK_DONE_EVENT:
            dones.append(at)
        else:
            talk_id = _TALK_ID_RE.search(line)
            starts.append(TalkMark(int(talk_id.group(1)) if talk_id else None, at))
    return starts, dones


def read_trace_meta(heap_trace_text: str) -> TraceMeta | None:
    """`heap-trace.txt` の `trace_start_utc`・`trace_stop_utc`。どちらかが無いか読めなければ None。"""
    found: dict[str, datetime | None] = {}
    for key, value in _META_RE.findall(heap_trace_text):
        found[key] = to_utc_datetime(value.removesuffix("Z")) if value.endswith("Z") else None
    start, stop = found.get("trace_start_utc"), found.get("trace_stop_utc")
    return TraceMeta(start, stop) if start is not None and stop is not None else None


def check_alignment(base: TimeBase, meta: TraceMeta, last_event_ms: float) -> list[str]:
    """記録の始め ≤ 記録の起こし ≤ 記録の始め＋600 秒、かつ 記録の始め＋最後の出来事 ≤ 止め。外れたら欠けの名前。"""
    start_lead_ms = (_ticks(meta.trace_start_utc) - base.etl_start_100ns) / 10_000
    stop_ms = (_ticks(meta.trace_stop_utc) - base.etl_start_100ns) / 10_000
    if 0 <= start_lead_ms <= TRACE_START_WAIT_SEC * 1000 and last_event_ms <= stop_ms:
        return []
    return [MISSING_TIME_ALIGNMENT]


def check_zero(base: TimeBase, starts: Sequence[TalkMark],
               marker_ms: Sequence[float | None]) -> tuple[TimeBase, ZeroCheck]:
    """トークごとの目印（`starts` と同じ並び・無ければ None）と始まりの差で ETL の 0 を確かめ、外れていれば合わせる。

    目印がトークの半分以下なら確かめず `base` をそのまま返す。
    """
    diffs = [m - base.to_ms(s.utc) for s, m in zip(starts, marker_ms) if m is not None]
    if len(diffs) * 2 <= len(starts):
        return base, ZeroCheck(False, len(diffs), None, None)
    median = statistics.median(diffs)
    check = ZeroCheck(True, len(diffs), median, max(diffs) - min(diffs))
    if abs(median) <= ZERO_TOLERANCE_MS:
        return base, check
    return dataclasses.replace(base, source="tracestats+marker", offset_ms=base.offset_ms + median), check


def _in_window(base: TimeBase, starts: Sequence[TalkMark], window_start_ms: float,
               last_event_ms: float) -> list[tuple[TalkMark, float]]:
    return [(s, t) for s in starts if window_start_ms < (t := base.to_ms(s.utc)) <= last_event_ms]


def cycles_in_window(base: TimeBase, starts: Sequence[TalkMark], dones: Sequence[datetime],
                     last_event_ms: float) -> list[Cycle]:
    """c0（窓の頭から最初のトークの始まりまで）と、窓の中のトークの始まりごとの周期。

    窓の頭ちょうどに始まるトークは c0 に含め、周期を作らない。終わりは次の始まりより前の最初の `steady_talk_done`。
    """
    talks = _in_window(base, starts, 0.0, last_event_ms)
    done_ms = sorted(base.to_ms(d) for d in dones)
    cycles = [Cycle(0, None, 0.0, None)]
    for k, (mark, start_ms) in enumerate(talks):
        next_ms = talks[k + 1][1] if k + 1 < len(talks) else float("inf")
        done = next((d for d in done_ms if start_ms <= d < next_ms), None)
        cycles.append(Cycle(k + 1, mark.talk_id, start_ms, done))
    return cycles


def check_talks(cycles: Sequence[Cycle]) -> list[str]:
    """窓の中のトーク（c0 を除く周期）が 3 回に満たなければ欠けの名前。"""
    return [MISSING_TALKS_IN_WINDOW] if len(cycles) - 1 < MIN_TALKS_IN_WINDOW else []


def cycle_of(cycles: Sequence[Cycle], t_ms: float) -> int:
    """時刻の入る周期の番号。境ちょうどは新しい周期、窓の頭より前は c0。"""
    return max(bisect_right([c.start_ms for c in cycles], t_ms) - 1, 0)


def snapshot_times(base: TimeBase, starts: Sequence[TalkMark], window_start_ms: float) -> list[float]:
    """窓の中のトークの始まりそれぞれの 5 秒前（トークの後の待機の中）。"""
    return [t - SNAPSHOT_LEAD_MS for _, t in _in_window(base, starts, window_start_ms, float("inf"))]


def script_receive_marker(name: str) -> Callable[[Sequence[str]], bool]:
    """経路に `areka.exe!` のフレームで、関数の名が `name` と同じか `::name` で終わるものがあれば真の判定。"""
    suffix = "::" + name

    def is_marker(frames: Sequence[str]) -> bool:
        return any(f.startswith(AREKA_FRAME) and ((fn := f[len(AREKA_FRAME):]) == name or fn.endswith(suffix))
                   for f in frames)

    return is_marker


@dataclasses.dataclass(frozen=True)
class SurvivorGroup:
    path_class: PathClass
    size: int
    path: str
    per_cycle: tuple[int, ...]
    present: int
    label: Label
    stack_ids: tuple[int, ...]


@dataclasses.dataclass(frozen=True)
class PathLiveGroup:
    path_class: PathClass
    path: str
    bytes_per_snapshot: tuple[int, ...]
    growing_live: bool
    stack_ids: tuple[int, ...]


def label_of(per_cycle: Sequence[int]) -> Label:
    """最後の 2 周期を除いた周期で 2 つ以上に在れば growing、そこに無く最後の 2 周期に在れば high-water、ほかは once。"""
    head = sum(1 for n in per_cycle[:-2] if n)
    if head >= 2:
        return "growing"
    return "high-water" if head == 0 and any(per_cycle[-2:]) else "once"


def growing_live_of(bytes_per_snapshot: Sequence[int]) -> bool:
    """最後の 2 控えを除いた並びで 2 回以上増え、並び全体で一度も減らない。"""
    seq = list(bytes_per_snapshot)
    head = seq[:-2]
    rises = sum(1 for a, b in zip(head, head[1:]) if b > a)
    return rises >= 2 and all(b >= a for a, b in zip(seq, seq[1:]))


def group_survivors(survivors: Sequence[Survivor], cycles: Sequence[Cycle]) -> list[SurvivorGroup]:
    """（種別・大きさ・経路の名前）ごとの周期の数の並びと印。並びは印・種別・大きさの降順・経路の名前。"""
    found: dict[tuple[PathClass, int, str], tuple[list[int], set[int]]] = {}
    for s in survivors:
        per, sids = found.setdefault((s.path_class, s.size, s.path), ([0] * len(cycles), set()))
        per[cycle_of(cycles, s.alloc_ms)] += 1
        if s.stack_id is not None:
            sids.add(s.stack_id)
    groups = [SurvivorGroup(cls, size, path, tuple(per), sum(1 for n in per if n), label_of(per), tuple(sorted(sids)))
              for (cls, size, path), (per, sids) in found.items()]
    return sorted(groups, key=lambda g: (LABEL_ORDER.index(g.label), g.path_class.value, -g.size, g.path))


def group_path_live(hm: HeapMap) -> list[PathLiveGroup]:
    """控えごとの生きている量を（種別・経路の名前）でまとめる。並びは growing-live が先・種別・最後の量の降順・経路の名前。"""
    snaps = hm.live_snapshots()
    found: dict[tuple[PathClass, str], tuple[list[int], set[int]]] = {}
    for k, snap in enumerate(snaps):
        for sid, (_count, size) in snap.by_stack.items():
            path, cls = (NO_STACK, PathClass.UNKNOWN) if sid < 0 else hm.stacks.name(sid)
            per, sids = found.setdefault((cls, path), ([0] * len(snaps), set()))
            per[k] += size
            if sid >= 0:
                sids.add(sid)
    groups = [PathLiveGroup(cls, path, tuple(per), growing_live_of(per), tuple(sorted(sids)))
              for (cls, path), (per, sids) in found.items()]
    return sorted(groups, key=lambda g: (not g.growing_live, g.path_class.value,
                                         -(g.bytes_per_snapshot[-1] if g.bytes_per_snapshot else 0), g.path))


def counts(groups: Sequence[SurvivorGroup], path_live: Sequence[PathLiveGroup], survivors: Sequence[Survivor],
           frees: PrewindowFrees, cycles: Sequence[Cycle]) -> dict[str, int]:
    """`HEAP-MAP RESULT` の末尾の欄（`read_sec` を除く）を欄の並びで。"""
    growing = [g for g in groups if g.label == "growing"]
    live = [g for g in path_live if g.growing_live]
    return {
        "talks": len(cycles) - 1,
        "survivors": len(survivors),
        "growing_groups": len(growing),
        "growing_live_groups": len(live),
        "growing_areka_groups": sum(1 for g in [*growing, *live] if g.path_class in AREKA_SIDE),
        "high_water_groups": sum(1 for g in groups if g.label == "high-water"),
        "prewindow_frees": frees.count,
        "prewindow_frees_unknown": frees.count - frees.known_count,
    }


def draw_name(frames: Sequence[str]) -> str:
    """描画の API の像のすぐ外の areka.exe のフレーム `<` その外の `::bindings::` を含まない最初の areka.exe のフレーム。"""
    images = [f.partition("!")[0].lower() for f in frames]
    inner = next((i for i, image in enumerate(images) if image in GRAPHICS_IMAGES), len(frames))
    outer = [f for f, image in zip(frames[inner + 1:], images[inner + 1:]) if image == AREKA_IMAGE]
    if not outer:
        return NONE
    caller = next((f for f in outer[1:] if "::bindings::" not in f), NONE)
    return f"{outer[0]}<{caller}"


def _iso(utc: datetime) -> str:
    return utc.strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def _opt(value: object, fmt: str = "") -> str:
    return NONE if value is None else format(value, fmt)


def _ids(ids: Sequence[int]) -> str:
    return ",".join(str(i) for i in ids) or NONE


def render_survivors(hm: HeapMap, base: TimeBase, cycles: Sequence[Cycle], meta: TraceMeta, zero: ZeroCheck) -> str:
    """`heap-map-survivors.txt`: 対応の源と範囲の確かめ・見込みの誤差・周期ごとの数・生き残りの行（直前の描画の目印つき）。"""
    survivors = hm.survivors()
    marks = hm.draw_marks()
    mark_ms = [m.t_ms for m in marks]
    names: dict[int, str] = {}
    start_lead = (_ticks(meta.trace_start_utc) - base.etl_start_100ns) / 10_000_000
    stop_margin = (_ticks(meta.trace_stop_utc) - base.etl_start_100ns) / 10_000_000 - hm.last_event_ms() / 1000
    bounds = [c.start_ms for c in cycles[1:]]
    near = sum(1 for s in survivors if any(abs(s.alloc_ms - b) <= ZERO_TOLERANCE_MS for b in bounds))
    out = [f"alignment source={base.source} etl_start_utc={_iso(base.etl_start_utc)} "
           f"trace_start_utc={_iso(meta.trace_start_utc)} trace_stop_utc={_iso(meta.trace_stop_utc)} "
           f"start_lead_sec={start_lead:.3f} stop_margin_sec={stop_margin:.3f} zero_checked={int(zero.checked)} "
           f"markers={zero.marker_count} marker_median_ms={_opt(zero.median_ms, '.3f')} "
           f"marker_spread_ms={_opt(zero.spread_ms, '.3f')} offset_ms={base.offset_ms:.3f}",
           f"alignment error dumper_us=1 start_100ns=1 run_log_us=1 near_boundary_survivors={near}"]
    by_cycle = [cycle_of(cycles, s.alloc_ms) for s in survivors]
    for c in cycles:
        mine = [s for s, k in zip(survivors, by_cycle) if k == c.index]
        out.append(f"cycle {c.index} talk_id={_opt(c.talk_id)} start_ms={c.start_ms:.3f} "
                   f"start_utc={_iso(base.to_utc(c.start_ms))} done_ms={_opt(c.done_ms, '.3f')} "
                   f"survivors={len(mine)} bytes={sum(s.size for s in mine)}")
    for s, k in zip(survivors, by_cycle):
        prev_name = prev_ms = NONE
        i = bisect_right(mark_ms, s.alloc_ms) - 1
        if i >= 0 and cycle_of(cycles, marks[i].t_ms) == k:
            sid = marks[i].stack_id
            if sid not in names:
                names[sid] = draw_name(hm.stacks.frames(sid))
            prev_name, prev_ms = names[sid], f"{s.alloc_ms - marks[i].t_ms:.3f}"
        out.append(f"survivor cycle={k} talk_id={_opt(cycles[k].talk_id)} alloc_ms={s.alloc_ms:.3f} "
                   f"alloc_utc={_iso(base.to_utc(s.alloc_ms))} size={s.size} thread={s.thread_id} "
                   f"class={s.path_class.value} range={'new' if s.in_new_range else 'old'} "
                   f"stack={_opt(s.stack_id)} prev_draw={prev_name} prev_draw_ms={prev_ms} path={s.path}")
    return "".join(line + "\n" for line in out)


def render_talks(groups: Sequence[SurvivorGroup], path_live: Sequence[PathLiveGroup], cycles: Sequence[Cycle],
                 frees: PrewindowFrees) -> str:
    """`heap-map-talks.txt`: 窓の前の解放・規則・生き残りのまとめ・経路ごとの量の並び。

    `pathlive` は量が一度でも閾値を超えたまとめと、growing-live のまとめ（閾値の下でも判定の数に入るので隠さない）。
    """
    out = [f"prewindow_frees count={frees.count} known={frees.known_count} known_bytes={frees.known_bytes} "
           f"unknown={frees.count - frees.known_count}",
           f"rule growing=present_in_2plus_of_cycles_except_last_2 high_water=only_last_2 cycles={len(cycles)} "
           f"growing_live=rises_2plus_never_falls_except_last_2 snapshot_lead_sec={SNAPSHOT_LEAD_MS / 1000:g} "
           f"pathlive_min_bytes={PATHLIVE_MIN_BYTES} pathlive_shown=over_min_bytes_or_growing_live"]
    out += [f"group label={g.label} class={g.path_class.value} size={g.size} present={g.present} "
            f"count={sum(g.per_cycle)} bytes={sum(g.per_cycle) * g.size} cycles={','.join(map(str, g.per_cycle))} "
            f"stacks={_ids(g.stack_ids)} path={g.path}" for g in groups]
    out += [f"pathlive label={'growing-live' if g.growing_live else NONE} class={g.path_class.value} "
            f"bytes={','.join(map(str, g.bytes_per_snapshot))} stacks={_ids(g.stack_ids)} path={g.path}"
            for g in path_live if g.growing_live or max(g.bytes_per_snapshot, default=0) > PATHLIVE_MIN_BYTES]
    return "".join(line + "\n" for line in out)


def render_stacks(hm: HeapMap, stack_ids: Iterable[int]) -> str:
    """`heap-map-stacks.txt`: 渡した経路の表の番号ごとに種別・名前と内側からのフレーム。番号の順。"""
    out: list[str] = []
    for sid in sorted(set(stack_ids)):
        path, cls = hm.stacks.name(sid)
        out.append(f"stack {sid} class={cls.value} name={path}")
        out += [f"  {frame}" for frame in hm.stacks.frames(sid)]
    return "".join(line + "\n" for line in out)
