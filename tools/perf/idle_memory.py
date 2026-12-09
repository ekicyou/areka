#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""待機の private ヒープを毎分の底で読み、頭打ちか増え続けるかを `mem` の行で出す。

`idle-breakdown.py` の兄弟。窓の数と分け方・傾きの式・走りの長さの定数・発話の印の語彙は
呼び手が渡す `judge_perf`（judge-perf.py を importlib で読んだもの）から引き、写しを持たない。
判定は行に書くだけで、終了コードと judge の総合判定には入らない。
"""

from __future__ import annotations

from collections import defaultdict
from datetime import datetime, timedelta
from types import ModuleType

from perf_lines import CpuSample

MEM_PLATEAU_BUDGET_MB_PER_DAY = 14.4
MEM_FLOOR_BIN_SEC = 60
MEM_FLOOR_MIN_SAMPLES = 2
MEM_TALK_MARKER = "steady_talk"
PROCS_OWN = ("areka", "helper")
MIB = 1024 * 1024
NA = "-"


def _num(row: dict[str, str], key: str) -> float | None:
    try:
        return float(row.get(key) or "")
    except ValueError:
        return None


def _mb(value: float | None) -> str:
    return NA if value is None else f"{value:.3f}"


def _slope(value: float | None) -> str:
    if value is None:
        return NA
    text = f"{value:.4f}"
    return "0.0000" if text == "-0.0000" else text


class _Bin:
    def __init__(self, start: datetime, name: int) -> None:
        self.start, self.name = start, name
        self.private: list[float] = []
        self.ws: list[float] = []

    @property
    def floor(self) -> float | None:
        return min(self.private) if len(self.private) >= MEM_FLOOR_MIN_SAMPLES else None

    @property
    def ws_floor(self) -> float | None:
        return min(self.ws) if len(self.ws) >= MEM_FLOOR_MIN_SAMPLES else None


def _bins(rows: list[dict[str, str]], launch: datetime, steady_from: datetime) -> list[_Bin]:
    by_index: dict[int, _Bin] = {}
    for row in rows:
        private, ws = _num(row, "private_bytes"), _num(row, "working_set_bytes")
        if private is None:
            continue
        index = int((row["_at"] - steady_from).total_seconds() // MEM_FLOOR_BIN_SEC)  # type: ignore[operator]
        if index not in by_index:
            start = steady_from + timedelta(seconds=index * MEM_FLOOR_BIN_SEC)
            by_index[index] = _Bin(start, int((start - launch).total_seconds() // 60))
        b = by_index[index]
        b.private.append(private / MIB)
        if ws is not None:
            b.ws.append(ws / MIB)
    if not by_index:
        return []
    out = []
    for index in range(max(by_index) + 1):
        start = steady_from + timedelta(seconds=index * MEM_FLOOR_BIN_SEC)
        out.append(by_index.get(index) or _Bin(start, int((start - launch).total_seconds() // 60)))
    return out


def _series(bins: list[_Bin], ws: bool = False) -> list[CpuSample]:
    return [CpuSample(at=b.start, percent=v) for b in bins if (v := (b.ws_floor if ws else b.floor)) is not None]


def _center(window: list[CpuSample]) -> datetime:
    return window[0].at + (window[-1].at - window[0].at) / 2


def _ws_minus_private(b: _Bin) -> float | None:
    pairs = len(b.ws) == len(b.private) and b.ws
    return sum(w - p for w, p in zip(b.ws, b.private)) / len(b.ws) if pairs else None


def memory_lines(judge_perf: ModuleType, talks: list[tuple[datetime, str]], meta: dict[str, str],
                 procs: list[dict[str, str]] | None, launch: datetime, steady_from: datetime) -> list[str]:
    """private の読みと頭打ちの判定の `mem` の行。"""
    if procs is None:
        return ["mem unavailable=no_procs_csv"]
    by_proc: dict[str, list[dict[str, str]]] = defaultdict(list)
    for row in procs:
        if row.get("_at") is not None and row["_at"] >= steady_from and _num(row, "private_bytes") is not None:  # type: ignore[operator]
            by_proc[row.get("process", "")].append(row)
    areka = by_proc.get("areka", [])
    if not areka:
        return ["mem unavailable=no_areka_rows_in_steady_window"]

    bins = _bins(areka, launch, steady_from)
    usable = [b for b in bins if b.floor is not None]
    out = ["mem floors basis=private_min_per_min unit=mb values="
           + ",".join(f"{b.name}:{_mb(b.floor)}" for b in bins)]

    mid = steady_from + (usable[-1].start - steady_from) / 2 if usable else steady_from
    first = [b for b in usable if b.start < mid]
    second = [b for b in usable if b.start >= mid]
    slope = judge_perf.regression_slope_per_min
    out.append(f"mem halves split=time private_first_mb_per_min={_slope(slope(_series(first)))} "
               f"private_second_mb_per_min={_slope(slope(_series(second)))} "
               f"ws_first_mb_per_min={_slope(slope(_series(first, ws=True)))} "
               f"ws_second_mb_per_min={_slope(slope(_series(second, ws=True)))}")

    count = judge_perf.CONVERGENCE_WINDOW_COUNT
    slope_from = judge_perf.CONVERGENCE_SLOPE_WINDOW_FROM
    middle_index = judge_perf.CONVERGENCE_MIDDLE_WINDOW_INDEX
    windows = judge_perf.split_windows(_series(usable), count)
    have_windows = len(usable) >= judge_perf.CONVERGENCE_MIN_SAMPLES_PER_WINDOW * count
    latter = [s for w in windows[slope_from - 1:] for s in w] if have_windows else []
    latter_slope = slope(latter) if latter else None
    tail = windows[-1] if have_windows else []
    middle = windows[middle_index - 1] if have_windows else []
    tail_mean = sum(s.percent for s in tail) / len(tail) if tail else None
    middle_mean = sum(s.percent for s in middle) / len(middle) if middle else None
    diff = tail_mean - middle_mean if tail_mean is not None and middle_mean is not None else None
    slope_max = MEM_PLATEAU_BUDGET_MB_PER_DAY / 1440
    diff_max = (slope_max * (_center(tail) - _center(middle)).total_seconds() / 60
                if tail and middle else None)

    latter_start = latter[0].at if latter else None
    latter_end = latter[-1].at + timedelta(seconds=MEM_FLOOR_BIN_SEC) if latter else None
    steady_talks = [at for at, name in talks if name == MEM_TALK_MARKER and at >= steady_from]
    if not talks:
        steady_count, latter_count, per_talk, reason = NA, NA, NA, "no_talk_events"
    elif latter_start is None or latter_end is None:
        steady_count, latter_count, per_talk, reason = str(len(steady_talks)), NA, NA, NA
    else:
        n = sum(1 for at in steady_talks if latter_start <= at < latter_end)
        steady_count, latter_count = str(len(steady_talks)), str(n)
        if n == 0:
            per_talk, reason = NA, "no_talks_in_latter"
        elif latter_slope is None:
            per_talk, reason = NA, NA
        else:
            span_min = (latter_end - latter_start).total_seconds() / 60
            per_talk, reason = f"{latter_slope * span_min * 1024 / n:.1f}", NA
    out.append(f"mem talks marker={MEM_TALK_MARKER} steady_count={steady_count} latter_count={latter_count} "
               f"per_talk_kb={per_talk} basis=latter_windows reason={reason}")

    out.append(f"mem ws_minus_private start_mb={_mb(_ws_minus_private(usable[0]) if usable else None)} "
               f"end_mb={_mb(_ws_minus_private(usable[-1]) if usable else None)}")

    latter_starts = {s.at for s in latter}
    for name in sorted(p for p in by_proc if p not in PROCS_OWN):
        other = [b for b in _bins(by_proc[name], launch, steady_from) if b.start in latter_starts]
        out.append(f"mem companion={name} private_latter_slope_mb_per_min={_slope(slope(_series(other)))} "
                   f"reference=yes")

    profile = meta.get("profile", "")
    times = [r["_at"] for r in areka]
    steady_sec = (max(times) - min(times)).total_seconds()  # type: ignore[type-var,operator]
    required_sec = judge_perf.PROFILE_MIN_SPAN_SEC.get(profile, judge_perf.LONG_RUN_MIN_SPAN_SEC)
    if steady_sec < judge_perf.LONG_RUN_MIN_SPAN_SEC and profile not in judge_perf.PROFILE_MIN_SPAN_SEC:
        verdict, why = NA, "short_run"
    elif steady_sec < required_sec:
        verdict, why = "inconclusive", "steady_below_required"
    elif not have_windows:
        verdict, why = "inconclusive", "too_few_floors"
    elif latter_slope is None or diff is None or diff_max is None:
        verdict, why = "inconclusive", "slope_undefined"
    else:
        settled = latter_slope <= slope_max and diff <= diff_max
        verdict, why = ("settled" if settled else "rising"), NA
    out.append(f"mem verdict={verdict} quantity=private_floor_per_min windows={count} "
               f"slope_windows={slope_from}-{count} middle_window={middle_index} "
               f"latter_slope_mb_per_min={_slope(latter_slope)} slope_max_mb_per_min={slope_max:.3f} "
               f"tail_mean_mb={_mb(tail_mean)} middle_mean_mb={_mb(middle_mean)} diff_mb={_mb(diff)} "
               f"diff_max_mb={_mb(diff_max)} budget_mb_per_day={MEM_PLATEAU_BUDGET_MB_PER_DAY} "
               f"steady_sec={int(steady_sec)} required_sec={int(required_sec)} reason={why}")

    if verdict == "settled" and tail_mean is not None and diff_max is not None:
        at_min = NA
        for i, b in enumerate(usable):
            if all(later.floor >= tail_mean - diff_max for later in usable[i:]):  # type: ignore[operator]
                at_min = str(b.name)
                break
        out.append(f"mem plateau level_mb={_mb(tail_mean)} at_min={at_min}")
    return out
