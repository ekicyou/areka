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
from collections.abc import Callable, Sequence
from datetime import datetime, timedelta, timezone
from typing import Literal

from perf_lines import parse_timestamp, strip_ansi, to_utc_datetime

AREKA_FRAME = "areka.exe!"
TALK_START_EVENT = "steady_talk"
TALK_DONE_EVENT = "steady_talk_done"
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
