#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""`idle_memory` の自己試験（合成の走りのフォルダを作業場の下に作って `mem` の行を比べる）。

    python tools/perf/idle_memory_selftest.py

走りのフォルダは `perf_selftest_common.work_dir`（`target\\perf-loop-tmp\\` の下）に作り、
内訳の道具の読み（`require_run`・`read_meta`・`read_procs`）で読んでから `memory_lines` に渡す。
内訳の道具のファイル名にはハイフンがあり import できないので、呼び手がそのモジュールを渡す。
"""

from __future__ import annotations

import importlib.util
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path
from types import ModuleType

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

import idle_memory  # noqa: E402
import perf_selftest_common as common  # noqa: E402
from perf_lines import parse_timestamp  # noqa: E402

T0 = datetime(2026, 12, 5, tzinfo=timezone.utc)
MIB = 1024 * 1024
SAMPLE_OFFSETS = (0, 15, 30, 45)
SAMPLE_EXTRA_MB = (0.0, 0.03, 0.02, 0.01)
NOISE_MB = (0.0, 0.05, -0.05)
APPLY_LINE = ("DEBUG areka_emo_present::presenter::timing: perf(apply_show): x target_id=TargetId(0) "
              "surface_id=1000 cache_hit=false t_cache_us=0 t_compose_us=0 t_mask_us=0 t_upload_us=0 "
              "t_total_us=1000")


def _stamp(at: datetime) -> str:
    return at.strftime("%Y-%m-%dT%H:%M:%S.%f") + "Z"


def _write_run(run: Path, profile: str, floors: list[float | None], *, talks: tuple[tuple[int, str], ...] = (),
               step_mb: float = 0.0, ssp_slope: float | None = None, ws_slope: float = 0.0) -> None:
    """起動 T0・定常は T0+60 秒から。`floors[k]` は k 番目の毎分の private の底（None は採取なし）。"""
    run.mkdir(parents=True)
    rows = ["timestamp,process,pid,cpu_percent_1core,working_set_bytes,private_bytes,"
            "gpu_dedicated_bytes,gpu_shared_bytes,surface"]
    for k, floor in enumerate(floors):
        for offset, extra in zip(SAMPLE_OFFSETS, SAMPLE_EXTRA_MB):
            at = _stamp(T0 + timedelta(seconds=60 + k * 60 + offset))
            if floor is not None:
                private = floor + extra + (step_mb if offset in (15, 30) else 0.0)
                ws = private + 100 + ws_slope * k
                rows.append(f"{at},areka,100,1.00,{round(ws * MIB)},{round(private * MIB)},0,0,")
            if ssp_slope is not None:
                ssp = 300 + ssp_slope * max(0, k - 30) + extra
                rows.append(f"{at},ssp,300,1.00,{round(500 * MIB)},{round(ssp * MIB)},0,0,0")
    end = T0 + timedelta(seconds=60 + len(floors) * 60)
    log = [f"{_stamp(T0)} {APPLY_LINE}"]
    log += [f"{_stamp(T0 + timedelta(seconds=sec))}  INFO kanade: talk event=\"{name}\" talk_id=1"
            for sec, name in talks]
    log.append(f"{_stamp(end)}  INFO areka: end")
    (run / "procs.csv").write_text("\n".join(rows) + "\n", encoding="utf-8", newline="\n")
    (run / "run.log").write_text("\n".join(log) + "\n", encoding="utf-8", newline="\n")
    (run / "cpu.csv").write_text(f"timestamp,cpu_percent_1core\n{_stamp(T0 + timedelta(seconds=60))},1.00\n",
                                 encoding="utf-8", newline="\n")
    (run / "run-meta.txt").write_text(f"[実行]\nprofile = {profile}\n", encoding="utf-8", newline="\n")


def _read(breakdown: ModuleType, run: Path) -> dict[str, str]:
    log, _cpu, steady_from = breakdown.require_run(run)
    talks = []
    for line in (run / "run.log").read_text(encoding="utf-8").splitlines():
        kind = breakdown.judge_perf._talk_kind(line)
        if kind is not None and (at := parse_timestamp(line)) is not None:
            talks.append((at, kind[1]))
    lines = idle_memory.memory_lines(breakdown.judge_perf, talks, breakdown.read_meta(run / "run-meta.txt"),
                                     breakdown.read_procs(run / "procs.csv"), log.times[0], steady_from)
    out: dict[str, str] = {}
    for line in lines:
        if not line.isascii() or not line.startswith("mem "):
            raise AssertionError(f"not an ASCII mem line: {line!a}")
        head = line.split()[1]
        key = head if head.startswith("companion=") else head.split("=")[0]
        if key in out:
            raise AssertionError(f"mem {key} was written twice: {line!a}")
        out[key] = line
    return out


def _fields(line: str) -> dict[str, str]:
    return dict(part.split("=", 1) for part in line.split()[1:] if "=" in part)


def _plateau_floors() -> list[float]:
    return [80 + 0.2 * k if k < 10 else 82 + NOISE_MB[k % 3] for k in range(60)]


def _expect(ng: list[str], case: str, got: dict[str, str], key: str, want: dict[str, str]) -> None:
    fields = _fields(got.get(key, "mem"))
    for name, value in want.items():
        if fields.get(name) != value:
            ng.append(f"{case}: mem {key} {name} want {value} got {fields.get(name)!a} ({got.get(key)!a})")


def _expect_text(ng: list[str], case: str, got: dict[str, str], want: list[str]) -> None:
    lines = list(got.values())
    if lines != want:
        ng.append(f"{case}: mem lines want {want!a} got {lines!a}")


def run_cases(breakdown: ModuleType, ng: list[str]) -> None:
    """食い違いを `ng` に 1 行ずつ足す。`breakdown` は idle-breakdown.py を読んだモジュール。"""
    talk_lines = ((30, "steady_talk"), (90, "steady_talk"), (200, "steady_talk"), (300, "steady_talk_done"))
    verdict_head = "quantity=private_floor_per_min windows=4 slope_windows=3-4 middle_window=2"
    with common.work_dir("idle-memory-") as work:
        plateau = _plateau_floors()
        _write_run(work / "flat", "hour", plateau, talks=talk_lines)
        flat = _read(breakdown, work / "flat")
        _expect_text(ng, "flat_hour", flat, [
            "mem floors basis=private_min_per_min unit=mb values="
            + ",".join(f"{k + 1}:{v:.3f}" for k, v in enumerate(plateau)),
            "mem halves split=time private_first_mb_per_min=0.0561 private_second_mb_per_min=-0.0002 "
            "ws_first_mb_per_min=0.0561 ws_second_mb_per_min=-0.0002",
            "mem talks marker=steady_talk steady_count=2 latter_count=0 per_talk_kb=- basis=latter_windows "
            "reason=no_talks_in_latter",
            "mem ws_minus_private start_mb=100.000 end_mb=100.000",
            f"mem verdict=settled {verdict_head} latter_slope_mb_per_min=-0.0002 slope_max_mb_per_min=0.010 "
            "tail_mean_mb=82.000 middle_mean_mb=82.000 diff_mb=0.000 diff_max_mb=0.300 budget_mb_per_day=14.4 "
            "steady_sec=3585 required_sec=3300 reason=-",
            "mem plateau level_mb=82.000 at_min=10"])

        _write_run(work / "short", "short", plateau[:5], talks=talk_lines)
        _expect_text(ng, "short_run", _read(breakdown, work / "short"), [
            "mem floors basis=private_min_per_min unit=mb values=1:80.000,2:80.200,3:80.400,4:80.600,5:80.800",
            "mem halves split=time private_first_mb_per_min=0.2000 private_second_mb_per_min=0.2000 "
            "ws_first_mb_per_min=0.2000 ws_second_mb_per_min=0.2000",
            "mem talks marker=steady_talk steady_count=2 latter_count=- per_talk_kb=- basis=latter_windows reason=-",
            "mem ws_minus_private start_mb=100.000 end_mb=100.000",
            f"mem verdict=- {verdict_head} latter_slope_mb_per_min=- slope_max_mb_per_min=0.010 tail_mean_mb=- "
            "middle_mean_mb=- diff_mb=- diff_max_mb=- budget_mb_per_day=14.4 steady_sec=285 required_sec=1200 "
            "reason=short_run"])

        _write_run(work / "long10", "long", plateau[:10], talks=talk_lines)
        _expect(ng, "long_cut_few_floors", _read(breakdown, work / "long10"), "verdict",
                {"verdict": "inconclusive", "reason": "steady_below_required", "steady_sec": "585",
                 "required_sec": "1200"})

        # 窓 3 から 0.005 MB/分: 傾きも差（82.11 - 82 = 0.11）も 0 より大きく上限以下。
        # 区間 0 の 82 MB は後が下がるので頭打ちの時刻にならない。
        creep = [82.0 if k == 0 else 80 + 0.2 * k if k < 10 else 82 + 0.005 * max(0, k - 30) for k in range(60)]
        _write_run(work / "creep", "hour", creep, talks=talk_lines)
        creep_got = _read(breakdown, work / "creep")
        _expect(ng, "under_caps", creep_got, "verdict",
                {"verdict": "settled", "latter_slope_mb_per_min": "0.0050", "diff_mb": "0.110"})
        _expect(ng, "under_caps", creep_got, "plateau", {"level_mb": "82.110", "at_min": "11"})

        _write_run(work / "falling", "hour", [90 - 0.05 * k for k in range(60)], talks=talk_lines)
        _expect(ng, "falling", _read(breakdown, work / "falling"), "verdict",
                {"verdict": "settled", "latter_slope_mb_per_min": "-0.0500", "diff_mb": "-1.500"})

        twelve = [80.0 if k < 6 or k >= 54 else None for k in range(60)]
        _write_run(work / "twelve", "hour", twelve, talks=talk_lines)
        _expect(ng, "twelve_floors", _read(breakdown, work / "twelve"), "verdict",
                {"verdict": "settled", "reason": "-"})

        _write_run(work / "edge", "long", [80.0] * 20, talks=((300, "steady_talk_done"),))
        with (work / "edge" / "procs.csv").open("a", encoding="utf-8", newline="\n") as f:
            f.write(f"{_stamp(T0 + timedelta(seconds=60 + 1200))},areka,100,1.00,{180 * MIB},{80 * MIB},0,0,\n")
        edge = _read(breakdown, work / "edge")
        _expect(ng, "steady_equals_required", edge, "verdict",
                {"verdict": "settled", "steady_sec": "1200", "required_sec": "1200"})
        _expect(ng, "no_steady_talk", edge, "talks",
                {"steady_count": "0", "latter_count": "0", "per_talk_kb": "-", "reason": "no_talks_in_latter"})

        _write_run(work / "rising", "hour", [80 + 0.05 * k for k in range(60)], talks=talk_lines)
        rising = _read(breakdown, work / "rising")
        _expect(ng, "rising_hour", rising, "verdict", {"verdict": "rising", "latter_slope_mb_per_min": "0.0500"})
        if "plateau" in rising:
            ng.append("rising_hour: a plateau line was written for a rising run")

        # 窓 3 の頭で 1 MB 上がって平ら: 後半の窓の傾きは 0、末尾 81 - 中間 80 = 1 MB が上限 0.3 を超える。
        _write_run(work / "stair", "hour", [80.0 if k < 30 else 81.0 for k in range(60)], talks=talk_lines)
        _expect(ng, "diff_over_slope_under", _read(breakdown, work / "stair"), "verdict",
                {"verdict": "rising", "latter_slope_mb_per_min": "0.0000", "diff_mb": "1.000",
                 "diff_max_mb": "0.300"})

        # 窓 3 の頭で 0.6 MB 下がってから 0.02 MB/分: 末尾の平均 79.84（区間 45..59）- 中間 80 = -0.16。
        _write_run(work / "dip", "hour", [80.0 if k < 30 else 79.4 + 0.02 * (k - 30) for k in range(60)],
                   talks=talk_lines)
        _expect(ng, "slope_over_diff_under", _read(breakdown, work / "dip"), "verdict",
                {"verdict": "rising", "latter_slope_mb_per_min": "0.0200", "diff_mb": "-0.160"})

        sparse = [80.0 if k < 5 or k >= 54 else None for k in range(60)]
        _write_run(work / "sparse", "hour", sparse, talks=talk_lines)
        _expect(ng, "too_few_floors", _read(breakdown, work / "sparse"), "verdict",
                {"verdict": "inconclusive", "reason": "too_few_floors", "steady_sec": "3585",
                 "latter_slope_mb_per_min": "-", "diff_mb": "-"})

        _write_run(work / "cut", "hour", plateau[:40], talks=talk_lines)
        _expect(ng, "cut_hour", _read(breakdown, work / "cut"), "verdict",
                {"verdict": "inconclusive", "reason": "steady_below_required", "steady_sec": "2385",
                 "required_sec": "3300"})

        latter_talks = ((100, "steady_talk"), (60 + 12 * 60 + 30, "steady_talk_replace"))
        latter_talks += tuple((60 + 12 * 60 + 120 * i, "steady_talk") for i in range(5))
        ramp25 = [80 + 0.064 * max(0, k - 12) for k in range(25)]
        _write_run(work / "long25", "long", ramp25,
                   talks=latter_talks + ((60, "steady_talk"), (60 + 25 * 60, "steady_talk")))
        long25 = _read(breakdown, work / "long25")
        _expect(ng, "long25", long25, "verdict",
                {"verdict": "rising", "latter_slope_mb_per_min": "0.0640", "required_sec": "1200",
                 "diff_max_mb": "0.125"})
        # 後半の窓は区間 12..24 の 13 分（T0+780 秒から T0+1560 秒の手前まで）:
        # 0.064 x 13 x 1024 / 5 = 170.4。T0+60 秒と T0+1560 秒の印は定常に数え、後半の窓には数えない。
        _expect(ng, "per_talk", long25, "talks",
                {"steady_count": "8", "latter_count": "5", "per_talk_kb": "170.4", "reason": "-"})

        _write_run(work / "short25", "short", ramp25, talks=talk_lines)
        _expect(ng, "long_span_short_profile", _read(breakdown, work / "short25"), "verdict",
                {"verdict": "rising", "required_sec": "1200", "reason": "-"})

        _write_run(work / "silent", "hour", plateau)
        _expect(ng, "no_talk_events", _read(breakdown, work / "silent"), "talks",
                {"steady_count": "-", "latter_count": "-", "per_talk_kb": "-", "reason": "no_talk_events"})

        _write_run(work / "step", "hour", plateau, talks=talk_lines, step_mb=1.5)
        step = _read(breakdown, work / "step")
        for key in ("floors", "verdict", "plateau"):
            if step.get(key) != flat.get(key):
                ng.append(f"talk_step: mem {key} moved by a 20 s step: {step.get(key)!a} vs {flat.get(key)!a}")

        _write_run(work / "ssp", "hour", plateau, talks=talk_lines, ssp_slope=0.5)
        with (work / "ssp" / "procs.csv").open("a", encoding="utf-8", newline="\n") as f:
            for k in range(62):
                for offset in (0, 30):
                    at = _stamp(T0 + timedelta(seconds=60 + k * 60 + offset))
                    f.write(f"{at},other,400,1.00,{50 * MIB},{round((40 + 0.25 * k) * MIB)},0,0,\n")
                    f.write(f"{at},helper,500,1.00,{50 * MIB},{round((40 + 0.25 * k) * MIB)},0,0,\n")
                    f.write(f"{at},idle,600,1.00,{50 * MIB},{round((40 - 0.00002 * k) * MIB)},0,0,\n")
            f.write(f"not-a-time,areka,100,1.00,{50 * MIB},{50 * MIB},0,0,\n")
            f.write(f"{_stamp(T0 + timedelta(seconds=60 + 61 * 60))},areka,100,1.00,{50 * MIB},,0,0,\n")
        ssp = _read(breakdown, work / "ssp")
        want_keys = ["floors", "halves", "talks", "ws_minus_private", "companion=idle", "companion=other",
                     "companion=ssp", "verdict", "plateau"]
        if list(ssp) != want_keys:
            ng.append(f"ssp_reference: mem lines want {want_keys!a} got {list(ssp)!a}")
        _expect(ng, "ssp_reference", ssp, "companion=idle", {"private_latter_slope_mb_per_min": "0.0000"})
        if ssp.get("verdict") != flat.get("verdict"):
            ng.append(f"ssp_reference: the verdict moved with SSP: {ssp.get('verdict')!a}")
        _expect(ng, "ssp_reference", ssp, "companion=ssp",
                {"companion": "ssp", "private_latter_slope_mb_per_min": "0.5000", "reference": "yes"})
        _expect(ng, "ssp_reference", ssp, "companion=other",
                {"companion": "other", "private_latter_slope_mb_per_min": "0.2500", "reference": "yes"})

        # 使える区間は 3,4,25..59。中点は定常の始まりと区間 59 の間の 29.5 分で、区間 30（84 MB）は後半に入る。
        halves = [None if k < 3 or 5 <= k < 25 else (80 + 0.1 * k if k < 30 else 84.0) for k in range(60)]
        _write_run(work / "gap", "hour", halves, talks=talk_lines, ws_slope=0.05)
        with (work / "gap" / "procs.csv").open("a", encoding="utf-8", newline="\n") as f:
            f.write(f"{_stamp(T0 + timedelta(seconds=60 + 10 * 60))},areka,100,1.00,{70 * MIB},{70 * MIB},0,0,\n")
            at = _stamp(T0 + timedelta(seconds=60 + 3 * 60 + 50))
            f.write(f"{at},areka,100,1.00,{round(281.3 * MIB)},{round(81.3 * MIB)},0,0,\n")
        gap = _read(breakdown, work / "gap")
        _expect(ng, "time_halves", gap, "halves",
                {"split": "time", "private_first_mb_per_min": "0.1000", "private_second_mb_per_min": "0.0000",
                 "ws_first_mb_per_min": "0.1500", "ws_second_mb_per_min": "0.0500"})
        # WS - private = 100 + 0.05k: 最初の使える区間 k=3 は底でない 5 点目（差 200）を足した平均
        # (4 x 100.15 + 200) / 5 = 120.12、最後の k=59 で 102.95。
        _expect(ng, "time_halves", gap, "ws_minus_private", {"start_mb": "120.120", "end_mb": "102.950"})
        floors = gap.get("floors", "")
        if " values=1:-,2:-,3:-,4:80.300,5:80.400,6:-," not in floors or ",11:-," not in floors:
            ng.append(f"time_halves: a minute with fewer than 2 samples is not '-': {floors!a}")

        (work / "gap" / "procs.csv").unlink()
        if (got := _read(breakdown, work / "gap")) != {"unavailable": "mem unavailable=no_procs_csv"}:
            ng.append(f"no_procs_csv: want the single mem unavailable line: {got!a}")

        _write_run(work / "lone", "hour", [None] * 5)
        with (work / "lone" / "procs.csv").open("a", encoding="utf-8", newline="\n") as f:
            f.write(f"{_stamp(T0 + timedelta(seconds=60 + 90))},areka,100,1.00,{180 * MIB},{80 * MIB},0,0,\n")
        _expect_text(ng, "no_usable_floor", _read(breakdown, work / "lone"), [
            "mem floors basis=private_min_per_min unit=mb values=1:-,2:-",
            "mem halves split=time private_first_mb_per_min=- private_second_mb_per_min=- "
            "ws_first_mb_per_min=- ws_second_mb_per_min=-",
            "mem talks marker=steady_talk steady_count=- latter_count=- per_talk_kb=- basis=latter_windows "
            "reason=no_talk_events",
            "mem ws_minus_private start_mb=- end_mb=-",
            f"mem verdict=inconclusive {verdict_head} latter_slope_mb_per_min=- slope_max_mb_per_min=0.010 "
            "tail_mean_mb=- middle_mean_mb=- diff_mb=- diff_max_mb=- budget_mb_per_day=14.4 steady_sec=0 "
            "required_sec=3300 reason=steady_below_required"])

        _write_run(work / "warmup_only", "hour", [None] * 5, ssp_slope=0.0)
        with (work / "warmup_only" / "procs.csv").open("a", encoding="utf-8", newline="\n") as f:
            for sec in (10, 30):
                f.write(f"{_stamp(T0 + timedelta(seconds=sec))},areka,100,1.00,{80 * MIB},{80 * MIB},0,0,\n")
        want = {"unavailable": "mem unavailable=no_areka_rows_in_steady_window"}
        if (got := _read(breakdown, work / "warmup_only")) != want:
            ng.append(f"no_areka_rows_in_steady_window: want the single mem unavailable line: {got!a}")


def _load_breakdown() -> ModuleType:
    spec = importlib.util.spec_from_file_location("idle_breakdown", _TOOLS_DIR / "idle-breakdown.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


if __name__ == "__main__":
    failures: list[str] = []
    run_cases(_load_breakdown(), failures)
    for item in failures:
        sys.stderr.write(f"[selftest] NG {item}\n")
    print(f"IDLE-MEMORY selftest code={1 if failures else 0} ng={len(failures)}")
    sys.exit(1 if failures else 0)
