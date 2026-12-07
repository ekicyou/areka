#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""待機の CPU と WorkingSet の内訳を 1 本の走りの記録から出す道具（判定はしない）。

    python tools/perf/idle-breakdown.py run <run-dir> [--marks-off <run-dir> ...]   # -> <run-dir>/breakdown.txt
    python tools/perf/idle-breakdown.py gaps <run-dir>                               # -> <run-dir>/gaps.txt
    python tools/perf/idle-breakdown.py compare --a <A1> <A2> --b <B1> <B2> --out <dir>  # -> <dir>/breakdown-compare.txt
    python tools/perf/idle-breakdown.py --selftest

読むのは `run.log`・`cpu.csv`（必須）と `procs.csv`・`run-meta.txt`（任意）だけ。定常の窓・行の
文言・`cpu.csv` の見出し・傾きの式は `judge-perf.py` を importlib で読み、写しを持たない。

区分の CPU は 1 コアに対する %（CPU 秒 / 窓の秒 x 100）。窓は定常（最初の perf(apply_show) 行
＋WARMUP_EXCLUDE_SEC）に入った最初の perf(process) の snapshot から最後の snapshot まで。
`apply`・`compose`・`present` は壁時計の所要の和で、tick の中で回る（frame_system と
render_surface）ので `tick_fixed` からだけ引く。UI スレッドの 3 区分はサイクルの割合で割るので
和が perf(thread) の `ui` に一致する。`logging` は内数で和に足さない。tick の `[cost]` が無い走り
（印を出さない走り）では `ui` を割れないので `ui` は丸ごと `other` に残り、`apply`・`compose`・
`present` と `clickthrough` の UI スレッドの分はその内数として和に足さない。

`gaps` の長い間隔の分けは、間隔に重なる区分の所要（区分ごとの最大）の和が超過（間隔 − 走りの
中央値）の半分以上なら、和に入れた区分のうち最大の名を `held_by` に書き、届かなければ none と書く。
tick の `max_us` は apply・compose・present を中に含むので、tick が重なる間隔ではその 3 つを和に
足さない（二重に数えない）。`held_us` はその和、`evidence` は重なった区分を全部並べる。

private の頭打ちだけはこの道具の唯一の判定で、`mem verdict` の行に書く（judge の総合判定と終了コードには入らない）。
端末には `IDLE-BREAKDOWN <sub> code=<n> out=<path>` の 1 行だけを出す（失敗の理由は stderr）。
終了コード: 0 完了／1 自己較正の食い違い／3 引数の誤り／4 必須の記録（run.log・cpu.csv）が無い・読めない。
"""

from __future__ import annotations

import argparse
import csv
import importlib.util
import re
import sys
from collections import defaultdict
from datetime import datetime, timedelta
from pathlib import Path

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

from perf_lines import (  # noqa: E402
    CostLine,
    CpuSample,
    parse_cost_line,
    parse_fields,
    parse_timestamp,
    percentile,
    read_cpu_csv,
    read_text_lines,
    split_after_message,
)
import idle_breakdown_selftest  # noqa: E402
import idle_memory  # noqa: E402


def _load_judge_perf():
    spec = importlib.util.spec_from_file_location("judge_perf", _TOOLS_DIR / "judge-perf.py")
    module = importlib.util.module_from_spec(spec)
    # dataclass の注釈の解決が sys.modules を引くので、実行の前に登録する。
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


judge_perf = _load_judge_perf()

EXIT_OK, EXIT_SELFTEST_FAIL, EXIT_BAD_INPUT, EXIT_MEASURE_FAILED = 0, 1, 3, 4
OUTPUT_FILENAME = "breakdown.txt"
GAPS_FILENAME = "gaps.txt"
COMPARE_FILENAME = "breakdown-compare.txt"

#: `wintf::damage` の行の文言（権威は crates/wintf/src/ecs/graphics/systems/render.rs の `log_damage`）。
DAMAGE_LINE_MESSAGE = "[render_surface] damage"
#: 毎フレームの処理の相別の所要（areka_runtime::frame_cost・1 秒の窓に 1 行）。
FRAME_COST_MESSAGE = "[frame_cost] kind=window"
#: 名簿外の残り（perf_thread_report.rs）。行の値は使わず、プロセス − 名簿で出す（TID の使い回しで膨らむため）。
ROLE_REST = "unregistered_rest"
#: tick 1 回で起こしうるワーカーの係の数＝13 本のうち SingleThreaded に固定していない本数
#: （crates/wintf/src/ecs/world/mod.rs の `single_threaded_schedules` が 6 本）。
MULTI_THREADED_SCHEDULES = 7
#: 合成の色空間ごとの入れ物の 1 画素のバイト数（無い・知らない値は U8）。
COMPOSE_PIXEL_BYTES = {"U8": 4, "F16": 8}
#: 入れ物のほかに描画面ごとに持つもの: WUC の描画面 4 B と当たりの ID の描き先 4 B。
SURFACE_EXTRA_PIXEL_BYTES = 4 + 4
#: 内蔵 GPU の共有のメモリにある D3D の資源は working_set_bytes に数えられない（実機で測った）ので、そのほかから引かない。
TEXTURES_IN_WORKING_SET = False
IMAGE_CACHE_ENTRIES = 3
GROWING_SLOPE_MB_PER_MIN = 0.1
MIB = 1024 * 1024
PROCS_OWN = idle_memory.PROCS_OWN
NA = "-"


class ToolError(Exception):
    def __init__(self, code: int, message: str, details: list[str] | None = None) -> None:
        super().__init__(message)
        self.code, self.details = code, details or []


def bad_input(message: str, details: list[str] | None = None) -> ToolError:
    return ToolError(EXIT_BAD_INPUT, message, details)


def measure_failed(message: str, details: list[str] | None = None) -> ToolError:
    return ToolError(EXIT_MEASURE_FAILED, message, details)


def f2(value: float | None) -> str:
    return NA if value is None else f"{value:.2f}"


def pct_of(values: list[float], q: float | None) -> float | None:
    """分位点（q が None なら最大）。空なら None。"""
    if not values:
        return None
    return max(values) if q is None else percentile(values, q)


def us(value: float | None) -> str:
    return NA if value is None else str(int(value))


# --- 読み --------------------------------------------------------------------


class RunLog:
    def __init__(self) -> None:
        self.times: list[datetime] = []
        self.first_apply_at: datetime | None = None
        self.apply: list[tuple[datetime, int]] = []
        self.damage: list[tuple[datetime, dict[str, str]]] = []
        self.cost: list[tuple[datetime, CostLine]] = []
        self.frame_cost: list[tuple[datetime, dict[str, str]]] = []
        self.talks: list[tuple[datetime, str]] = []
        self.process: dict[int, tuple[datetime, int, int]] = {}  # snap -> (at, wall_ms, cpu_us)
        self.roles: dict[int, dict[str, int]] = defaultdict(lambda: defaultdict(int))


def _int_field(fields: dict[str, str], key: str, line: str) -> int:
    try:
        return int(fields[key])
    except (KeyError, ValueError):
        raise measure_failed(f"run.log line has no integer field {key}", [ascii(line)]) from None


def scan_log(path: Path) -> RunLog:
    log = RunLog()
    for line in read_text_lines(path, "run log (run.log)", measure_failed):
        at = parse_timestamp(line)
        if at is None:
            continue
        log.times.append(at)
        if (tail := split_after_message(line, judge_perf.J_PERF_LINE_MESSAGE)) is not None:
            log.first_apply_at = log.first_apply_at or at
            log.apply.append((at, _int_field(parse_fields(tail), "t_total_us", line)))
        elif (tail := split_after_message(line, judge_perf.J_PERF_PROCESS_MESSAGE)) is not None:
            f = parse_fields(tail)
            snap = _int_field(f, "snap", line)
            log.process[snap] = (at, _int_field(f, "wall_ms", line), _int_field(f, "cpu_us", line))
        elif (tail := split_after_message(line, judge_perf.J_PERF_THREAD_MESSAGE)) is not None:
            f = parse_fields(tail)
            log.roles[_int_field(f, "snap", line)][f.get("role", NA)] += _int_field(f, "cpu_us", line)
        elif (tail := split_after_message(line, DAMAGE_LINE_MESSAGE)) is not None:
            log.damage.append((at, parse_fields(tail)))
        elif (tail := split_after_message(line, FRAME_COST_MESSAGE)) is not None:
            log.frame_cost.append((at, parse_fields(tail)))
        elif (cost := parse_cost_line(line, measure_failed)) is not None:
            log.cost.append((at, cost))
        elif (talk := judge_perf._talk_kind(line)) is not None:
            log.talks.append((at, talk[1]))
    if not log.times:
        raise measure_failed(f"run.log has no timestamped line: {path}")
    return log


def read_meta(path: Path) -> dict[str, str]:
    if not path.is_file():
        return {}
    meta: dict[str, str] = {}
    for line in read_text_lines(path, "run conditions (run-meta.txt)", bad_input):
        name, sep, value = line.strip().partition("=")
        if sep and not name.startswith(("#", "[")):
            meta[name.strip()] = value.strip()
    return meta


def read_procs(path: Path) -> list[dict[str, str]] | None:
    if not path.is_file():
        return None
    rows = list(csv.DictReader(read_text_lines(path, "process series (procs.csv)", measure_failed)))
    for row in rows:
        row["_at"] = parse_timestamp((row.get("timestamp") or "") + " ")  # type: ignore[assignment]
    return rows


def require_run(run: Path) -> tuple[RunLog, list[CpuSample], datetime]:
    if not run.is_dir():
        raise bad_input(f"run folder not found: {run}")
    for name in ("run.log", "cpu.csv"):
        if not (run / name).is_file():
            raise measure_failed(f"required record is missing: {run / name}")
    log = scan_log(run / "run.log")
    cpu = read_cpu_csv(run / "cpu.csv", judge_perf.J_CPU_CSV_HEADER, measure_failed)
    base = log.first_apply_at or log.times[0]
    return log, cpu, base + timedelta(seconds=judge_perf.WARMUP_EXCLUDE_SEC)


def steady_cpu_mean(cpu: list[CpuSample], steady_from: datetime) -> list[float]:
    return [s.percent for s in cpu if s.at >= steady_from]


def line_rate(log: RunLog, steady_from: datetime) -> float | None:
    end = log.times[-1]
    span = (end - steady_from).total_seconds()
    if span <= 0:
        return None
    return sum(1 for t in log.times if t >= steady_from) / span


# --- 区分 --------------------------------------------------------------------


def _cost_stats(costs: list[CostLine], cat: str, window_sec: float):
    rows = [c.values for c in costs if c.kind == "window" and c.cat == cat]
    if not rows:
        return None
    thread = sum(r["thread_cyc"] for r in rows)
    return {
        "share": sum(r["cyc"] for r in rows) / thread if thread else 0.0,
        "rate": sum(r["n"] for r in rows) / window_sec,
        "p50": percentile([r["p50_us"] for r in rows], 0.50),
        "p95": percentile([r["p95_us"] for r in rows], 0.95),
    }


def _event_stats(values: list[int], window_sec: float):
    if not values:
        return None
    return {"cpu": sum(values) / window_sec / 1e4, "rate": len(values) / window_sec,
            "p50": percentile(values, 0.50), "p95": percentile(values, 0.95)}


def _role_family(role: str) -> str:
    return re.sub(r"^(.+)-[0-9]+$", r"\1-*", role)


def breakdown_lines(run: Path, marks_off: list[Path]) -> list[str]:
    log, cpu, steady_from = require_run(run)
    meta = read_meta(run / "run-meta.txt")
    procs = read_procs(run / "procs.csv")
    steady = steady_cpu_mean(cpu, steady_from)

    snaps = sorted(s for s, (at, _w, _c) in log.process.items() if at >= steady_from)
    if len(snaps) >= 2:
        s0, s1 = snaps[0], snaps[-1]
        t0, wall0, cpu0 = log.process[s0]
        t1, wall1, cpu1 = log.process[s1]
        window_sec = (wall1 - wall0) / 1000.0
        process_pct: float | None = (cpu1 - cpu0) / window_sec / 1e4
        role_pct = {role: max(log.roles[s1].get(role, 0) - log.roles[s0].get(role, 0), 0) / window_sec / 1e4
                    for role in set(log.roles[s0]) | set(log.roles[s1]) if role != ROLE_REST}
    else:
        t0, t1 = steady_from, log.times[-1]
        window_sec = max((t1 - t0).total_seconds(), 1e-9)
        process_pct, role_pct = None, {}

    def inside(at: datetime) -> bool:
        return t0 < at <= t1

    costs = [c for at, c in log.cost if inside(at)]
    apply = _event_stats([v for at, v in log.apply if inside(at)], window_sec)
    damage = [f for at, f in log.damage if inside(at)]
    compose = _event_stats([int(f.get("compose_us", 0)) for f in damage], window_sec)
    present = _event_stats([int(f.get("present_us", 0)) for f in damage], window_sec)
    tick = _cost_stats(costs, "tick", window_sec)
    click = _cost_stats(costs, "clickthrough", window_sec)
    seriko_cost = _cost_stats(costs, "seriko_tick", window_sec)

    used: set[str] = set()

    def roles(*names: str, prefix: str | None = None) -> float | None:
        hit = [r for r in role_pct if r in names or (prefix and r.startswith(prefix))]
        used.update(hit)
        return sum(role_pct[r] for r in hit) if hit else None

    def zero(stats, key: str = "cpu") -> float:
        return stats[key] if stats else 0.0

    ui = role_pct.get("ui")
    tick_fixed = ui_outside = None
    if ui is not None and tick is not None:
        used.add("ui")
        vblank = roles("vblank") or 0.0
        tick_fixed = ui * tick["share"] - zero(apply) - zero(compose) - zero(present) + vblank
        ui_outside = ui * (1.0 - tick["share"] - zero(click, "share"))
    cursor = roles("cursor_monitor")
    click_pct = None
    if click is not None and ui is not None and tick is not None:
        click_pct = ui * click["share"] + (cursor or 0.0)
    elif cursor is not None:
        click_pct = cursor
    pools = roles("compute_pool", "decode_pool")
    seriko = roles("ticker_loop", "ticker_dispatcher_kanade", prefix="actor:seriko")

    cats: list[tuple[str, float | None, float | None, float | None, float | None, str]] = [
        ("tick_fixed", tick_fixed, tick and tick["rate"], tick and tick["p50"], tick and tick["p95"],
         "ui*tick_cyc_share-apply-compose-present+vblank"),
        ("task_pool", pools, tick["rate"] * MULTI_THREADED_SCHEDULES if tick and pools is not None else None,
         None, None,
         "compute_pool+decode_pool"),
        ("apply", apply and apply["cpu"], apply and apply["rate"], apply and apply["p50"], apply and apply["p95"],
         "perf_apply_show.t_total_us"),
        ("compose", compose and compose["cpu"], compose and compose["rate"], compose and compose["p50"],
         compose and compose["p95"], "damage.compose_us"),
        ("present", present and present["cpu"], present and present["rate"], present and present["p50"],
         present and present["p95"], "damage.present_us"),
        ("ui_outside_tick", ui_outside, None, None, None, "ui*(1-tick_cyc_share-clickthrough_cyc_share)"),
        ("clickthrough", click_pct, click and click["rate"], click and click["p50"], click and click["p95"],
         "ui*clickthrough_cyc_share+cursor_monitor"),
        ("seriko", seriko, seriko_cost and seriko_cost["rate"], seriko_cost and seriko_cost["p50"],
         seriko_cost and seriko_cost["p95"], "ticker_loop+actor:seriko*+ticker_dispatcher_kanade"),
    ]
    cpu_mean = sum(steady) / len(steady) if steady else None
    out = [
        f"run={run} window_sec={window_sec:.2f} process_cpu_pct={f2(process_pct)} cpu_csv_mean_pct={f2(cpu_mean)} "
        f"cpu_csv_p50_pct={f2(pct_of(steady, 0.50))} "
        f"cpu_csv_p95_pct={f2(pct_of(steady, 0.95))} cpu_csv_max_pct={f2(pct_of(steady, None))}"
    ]
    ui_inner = {"apply", "compose", "present"} if tick is None else set()
    for name, pct, rate, p50, p95, source in cats:
        out.append(f"cat={name} cpu_pct={f2(pct)} rate_per_s={f2(rate)} p50_us={us(p50)} p95_us={us(p95)} "
                   f"source={source}" + (" inner=ui" if name in ui_inner else ""))

    rate_on = line_rate(log, steady_from)
    marks_cost = logging_pct = off_mean = None
    if marks_off:
        off_means, off_rates = [], []
        for off in marks_off:
            off_log, off_cpu, off_from = require_run(off)
            values = steady_cpu_mean(off_cpu, off_from)
            if not values:
                raise measure_failed(f"marks-off run has no steady cpu.csv sample: {off}")
            off_means.append(sum(values) / len(values))
            off_rates.append(line_rate(off_log, off_from) or 0.0)
        off_mean = sum(off_means) / len(off_means)
        if cpu_mean is not None:
            marks_cost = cpu_mean - off_mean
            rate_diff = (rate_on or 0.0) - sum(off_rates) / len(off_rates)
            if rate_diff > 0:
                logging_pct = (rate_on or 0.0) * marks_cost / rate_diff
    out.append(f"cat=logging cpu_pct={f2(logging_pct)} rate_per_s={f2(rate_on)} p50_us=- p95_us=- "
               "source=line_rate*marks_cost/line_rate_diff inner=yes")

    cat_sum = sum(c[1] for c in cats if c[1] is not None and c[0] not in ui_inner)
    if process_pct is None:
        out.append("cat=other cpu_pct=- share_pct=- detail=no_perf_process_snapshots")
        other = None
    else:
        other = process_pct - cat_sum
        rest = process_pct - sum(role_pct.values())
        left = {ROLE_REST: rest}
        for role, pct in role_pct.items():
            if role not in used:
                left[_role_family(role)] = left.get(_role_family(role), 0.0) + pct
        detail = ";".join(f"{r}:{p:.2f}" for r, p in sorted(left.items(), key=lambda kv: (-kv[1], kv[0])))
        share = other / process_pct * 100 if process_pct else 0.0
        out.append(f"cat=other cpu_pct={f2(other)} share_pct={f2(share)} detail={detail}")
    out.append(f"categories_sum_pct={f2(cat_sum)} other_pct={f2(other)} process_cpu_pct={f2(process_pct)}")

    out.extend(frame_phase_lines([f for at, f in log.frame_cost if inside(at)]))
    out.extend(workingset_lines(log, meta, procs, steady_from))
    if marks_cost is not None:
        out.append(f"marks_cost_pct={f2(marks_cost)} marks_off_runs={len(marks_off)} "
                   f"marks_off_cpu_mean_pct={f2(off_mean)}")
    out.extend(idle_memory.memory_lines(judge_perf, log.talks, meta, procs, log.times[0], steady_from))
    return out


def frame_phase_lines(windows: list[dict[str, str]]) -> list[str]:
    """`[frame_cost]` の窓を足し、席 1 回あたりの相の所要（壁時計 µs）を大きい順に並べる。行が無ければ何も出さない。"""
    runs = sum(int(w.get("runs", 0)) for w in windows)
    if runs == 0:
        return []
    sums: dict[str, int] = defaultdict(int)
    for w in windows:
        for key, value in w.items():
            if key.endswith("_us") and key != "total_us":
                sums[key[:-3]] += int(value)
    total = sum(sums.values())
    out = [f"frame_phases windows={len(windows)} runs={runs} total_us_per_run={total / runs:.1f}"]
    for name, value in sorted(sums.items(), key=lambda kv: (-kv[1], kv[0])):
        share = value / total * 100 if total else 0.0
        out.append(f"frame_phase name={name} us_per_run={value / runs:.1f} share_pct={share:.2f}")
    return out


# --- 相手と WorkingSet ---------------------------------------------------------


def _num(row: dict[str, str], key: str) -> float | None:
    try:
        return float(row.get(key) or "")
    except ValueError:
        return None


def workingset_lines(log: RunLog, meta: dict[str, str], procs: list[dict[str, str]] | None,
                     steady_from: datetime) -> list[str]:
    if procs is None:
        return ["companion=none", "ws unavailable=no_procs_csv"]
    # SSP の数も areka と同じ定常の窓の、同じ採取の輪で書いた行だけで出す。
    steady_rows = [r for r in procs if r["_at"] is not None and r["_at"] >= steady_from]  # type: ignore[operator]
    by_proc: dict[str, list[dict[str, str]]] = defaultdict(list)
    for row in steady_rows:
        if _num(row, "working_set_bytes") is not None:
            by_proc[row.get("process", "")].append(row)

    out: list[str] = []
    companions = sorted(p for p in by_proc if p not in PROCS_OWN)
    companion_ws: dict[str, float] = {}
    for name in companions:
        rows = by_proc[name]
        cpus = [v for r in rows if (v := _num(r, "cpu_percent_1core")) is not None]
        ws = sum(_num(r, "working_set_bytes") or 0.0 for r in rows) / len(rows) / MIB
        companion_ws[name] = ws
        out.append(f"companion={name} rows={len(rows)} cpu_mean_pct={f2(sum(cpus) / len(cpus) if cpus else None)} "
                   f"cpu_p50_pct={f2(pct_of(cpus, 0.50))} cpu_p95_pct={f2(pct_of(cpus, 0.95))} "
                   f"cpu_max_pct={f2(pct_of(cpus, None))} ws_mb={ws:.2f}")
    if not companions:
        out.append("companion=none")

    areka = by_proc.get("areka", [])
    if not areka:
        return out + ["ws unavailable=no_areka_rows_in_steady_window"]

    def mean(key: str) -> float:
        return sum(_num(r, key) or 0.0 for r in areka) / len(areka) / MIB

    last_area: dict[str, int] = {}
    for _at, f in log.damage:
        if "surface_area" in f:
            last_area[f.get("entity", NA)] = int(f["surface_area"])
    mode = meta.get("compose_mode", "U8")
    px = COMPOSE_PIXEL_BYTES.get(mode, COMPOSE_PIXEL_BYTES["U8"])
    textures = sum(last_area.values()) * (px + SURFACE_EXTRA_PIXEL_BYTES) / MIB
    image_cache = IMAGE_CACHE_ENTRIES * max(last_area.values(), default=0) * 4 / MIB
    in_ws = (textures if TEXTURES_IN_WORKING_SET else 0.0) + image_cache
    ws = mean("working_set_bytes")
    measured = mean("gpu_dedicated_bytes") + mean("gpu_shared_bytes")
    out += [
        f"ws area=textures est_mb={textures:.2f} measured_mb={measured:.2f} compose_mode={mode}",
        f"ws area=image_cache est_mb={image_cache:.2f}",
        f"ws area=other mb={ws - in_ws:.2f}",
        f"ws total_mb={ws:.2f} private_mb={mean('private_bytes'):.2f} rows={len(areka)}",
    ]
    for name, other_ws in companion_ws.items():
        diff = ws - other_ws
        out.append(f"ws companion={name} diff_mb={diff:.2f} textures_mb={textures:.2f} "
                   f"image_cache_mb={image_cache:.2f} other_mb={diff - in_ws:.2f}")
    series = [CpuSample(at=r["_at"], percent=(_num(r, "working_set_bytes") or 0.0) / MIB)  # type: ignore[arg-type]
              for r in areka]
    slope = judge_perf.regression_slope_per_min(series)
    values = [s.percent for s in series]
    growing = NA if slope is None else ("yes" if slope > GROWING_SLOPE_MB_PER_MIN else "no")
    out.append(f"ws slope_mb_per_min={NA if slope is None else f'{slope:.3f}'} "
               f"range_mb={max(values) - min(values):.2f} growing={growing}")
    return out


# --- 長い間隔の並べ（gaps） -----------------------------------------------------


TICK_INNER = frozenset({"apply", "compose", "present"})


def _ms(value: float) -> str:
    return f"{value:.{judge_perf.FRAME_INTERVAL_COMPARE_DECIMALS}f}"


def _stamp(at: datetime) -> str:
    return at.strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def gaps_lines(run: Path) -> list[str]:
    log, cpu, _steady_from = require_run(run)
    try:
        scan = judge_perf.scan_log(run / "run.log")
        if not scan.perf:
            raise measure_failed(f"run.log has no perf(apply_show) line: {run / 'run.log'}")
        agg = judge_perf.aggregate(scan, cpu)
    except judge_perf.JudgeError as exc:
        raise measure_failed(f"judge-perf could not read the run: {exc.message}", exc.details) from None
    pool = judge_perf.judged_interval_pool(agg)
    if not pool:
        raise measure_failed(f"no frame interval in the judged window: {run}")
    decimals = judge_perf.FRAME_INTERVAL_COMPARE_DECIMALS
    limit = round(judge_perf.FRAME_INTERVAL_MAX_WAIT_MS * (1.0 + judge_perf.FRAME_INTERVAL_TOLERANCE), decimals)
    median = percentile(pool, 0.50)
    out = [f"run={run} count={len(pool)} p50_ms={_ms(median)} p95_ms={_ms(percentile(pool, 0.95))} "
           f"max_ms={_ms(max(pool))} limit_ms={_ms(limit)}"]

    fires = scan.fire_times_by_scope()
    timelines = judge_perf.judged_scope_timelines(scan)
    for key in judge_perf.FRAME_INTERVAL_JUDGED_SERIES:
        group = sorted((r for r in agg.steady_perf if r.series_key == key), key=lambda r: r.at)
        for prev, rec in zip(group, group[1:]):
            # 2 本だけを渡して、窓 C の定義が残す間隔かどうかを judge-perf に決めさせる。
            kept = judge_perf.judge_window_intervals([prev, rec], fires, timelines).get(key)
            if not kept or round(kept[0], decimals) <= limit:
                continue
            a, b, dur = prev.at, rec.at, kept[0]
            held = _held_in(log, scan, a, b)
            ranked = sorted(held.items(), key=lambda kv: (-kv[1], kv[0]))
            summed = [(c, v) for c, v in ranked if not ("tick" in held and c in TICK_INNER)]
            held_us = sum(v for _c, v in summed)
            excess_ms = dur - median
            held_by = summed[0][0] if summed and held_us / 1000.0 >= excess_ms / 2 else "none"
            evidence = ",".join(f"{c}:{v}" for c, v in ranked) or "none"
            out.append(f"series={key[0]}/{key[1]} start={_stamp(a)} end={_stamp(b)} dur_ms={_ms(dur)} "
                       f"excess_ms={_ms(excess_ms)} held_by={held_by} held_us={held_us} evidence={evidence}")
    return out


def _held_in(log: RunLog, scan, a: datetime, b: datetime) -> dict[str, int]:
    """区間 (a, b] に終わった区分の行の所要（区分ごとの最大・us）。`[tick]` は窓が区間に重なれば数える。"""
    held: dict[str, int] = {}

    def put(cat: str, value: int | None) -> None:
        if value:
            held[cat] = max(held.get(cat, 0), value)

    for at, cost in log.cost:
        if cost.kind == "slow" and a < at <= b:
            put(cost.cat, cost.values["dur_us"])
    for window in scan.tick_windows:
        start = window.at - timedelta(seconds=window.span_sec or 0.0)
        if start < b and window.at > a:
            put("tick", window.max_us)
    for at, value in log.apply:
        if a < at <= b:
            put("apply", value)
    for at, fields in log.damage:
        if a < at <= b:
            put("compose", int(fields.get("compose_us", 0)))
            put("present", int(fields.get("present_us", 0)))
    return held


# --- 区分の差（compare） ---------------------------------------------------------


def _read_categories(run: Path) -> dict[str, float | None]:
    path = run / OUTPUT_FILENAME
    if not path.is_file():
        raise measure_failed(f"required record is missing: {path}")
    cats: dict[str, float | None] = {}
    for line in read_text_lines(path, "breakdown (breakdown.txt)", measure_failed):
        if line.startswith("cat="):
            f = parse_fields(line)
            raw = f.get("cpu_pct", NA)
            try:
                cats[f["cat"]] = None if raw == NA else float(raw)
            except ValueError:
                raise measure_failed(f"breakdown.txt cpu_pct is not a number: {path}", [ascii(line)]) from None
    return cats


def compare_lines(a_runs: list[Path], b_runs: list[Path]) -> list[str]:
    a_cats = [_read_categories(r) for r in a_runs]
    b_cats = [_read_categories(r) for r in b_runs]

    def mean(side: list[dict[str, float | None]], cat: str) -> float | None:
        values = [c.get(cat) for c in side]
        return None if any(v is None for v in values) else sum(values) / len(values)  # type: ignore[arg-type]

    out = [f"a={','.join(map(str, a_runs))} b={','.join(map(str, b_runs))}"]
    for cat in a_cats[0]:
        am, bm = mean(a_cats, cat), mean(b_cats, cat)
        diff = None if am is None or bm is None else bm - am
        out.append(f"cat={cat} a_mean_pct={f2(am)} b_mean_pct={f2(bm)} diff_pct={f2(diff)}")
    return out


# --- 入口 --------------------------------------------------------------------


class _Parser(argparse.ArgumentParser):
    def error(self, message: str):  # type: ignore[override]
        raise bad_input(f"bad arguments: {message}")


def _terminal(sub: str, code: int, out: str) -> int:
    print(f"IDLE-BREAKDOWN {sub} code={code} out={out}")
    return code


def main(argv: list[str]) -> int:
    if argv == ["--selftest"]:
        failures = idle_breakdown_selftest.run_selftest(main)
        return _terminal("selftest", EXIT_SELFTEST_FAIL if failures else EXIT_OK, NA)
    sub = argv[0] if argv else NA
    try:
        parser = _Parser(prog="idle-breakdown.py")
        subs = parser.add_subparsers(dest="sub", required=True)
        run_p = subs.add_parser("run")
        run_p.add_argument("run_dir", type=Path)
        run_p.add_argument("--marks-off", type=Path, nargs="+", default=[])
        gaps_p = subs.add_parser("gaps")
        gaps_p.add_argument("run_dir", type=Path)
        cmp_p = subs.add_parser("compare")
        cmp_p.add_argument("--a", type=Path, nargs=2, required=True)
        cmp_p.add_argument("--b", type=Path, nargs=2, required=True)
        cmp_p.add_argument("--out", type=Path, required=True)
        args = parser.parse_args(argv)
        if args.sub == "run":
            lines = breakdown_lines(args.run_dir, args.marks_off)
            out = args.run_dir / OUTPUT_FILENAME
        elif args.sub == "gaps":
            lines = gaps_lines(args.run_dir)
            out = args.run_dir / GAPS_FILENAME
        else:
            lines = compare_lines(args.a, args.b)
            args.out.mkdir(parents=True, exist_ok=True)
            out = args.out / COMPARE_FILENAME
        out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
        return _terminal(args.sub, EXIT_OK, str(out))
    except ToolError as exc:
        sys.stderr.write(f"idle-breakdown: {exc} {' | '.join(exc.details)}\n".encode("ascii", "backslashreplace")
                         .decode("ascii"))
        return _terminal(sub, exc.code, NA)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
