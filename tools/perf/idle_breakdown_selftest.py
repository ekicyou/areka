#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""`idle-breakdown.py --selftest` の中身（兄弟の `fixtures-breakdown/` を読む）。

本体のファイル名にはハイフンがあり import できないので、本体が `main` を渡す。
走りは `perf_selftest_common.work_dir`（`target\\perf-loop-tmp\\` の下）へ写してから回し、
fixture のフォルダには何も書かない。期待の値は手で検算したもの（`expected_*.txt`）。
"""

from __future__ import annotations

import re
import shutil
import sys
from collections.abc import Callable
from pathlib import Path

import idle_memory_selftest
import perf_selftest_common as common
from perf_lines import parse_cost_line

FIXTURES = Path(__file__).resolve().parent / "fixtures-breakdown"
TERMINAL_RE = re.compile(r"^IDLE-BREAKDOWN (\S+) code=(\d+) out=(\S+)$")


class _Fail(Exception):
    pass


def _fail(message: str, details: list[str] | None = None) -> Exception:
    return _Fail(" | ".join([message, *(details or [])]))


def _check_cost_reader(ng: list[str]) -> None:
    sample = ("2026-12-05T00:00:00.000000Z DEBUG wintf::cost: [cost] kind=window cat=tick t_ms=1003 n=120 "
              "sum_us=69360 p50_us=541 p95_us=812 max_us=1904 cyc=171840000 thread_cyc=243600000")
    got = parse_cost_line(sample, _fail)
    if got is None or got.kind != "window" or got.cat != "tick" or got.values["thread_cyc"] != 243600000:
        ng.append(f"cost reader: window sample read as {got!a}")
    slow = parse_cost_line("[cost] kind=slow cat=clickthrough dur_us=17250", _fail)
    if slow is None or slow.values != {"dur_us": 17250}:
        ng.append(f"cost reader: slow sample read as {slow!a}")
    if parse_cost_line("[tick] kind=window frame=1", _fail) is not None:
        ng.append("cost reader: a non-[cost] line was read")
    try:
        parse_cost_line("[cost] kind=window cat=tick t_ms=1", _fail)
        ng.append("cost reader: a window line without fields was accepted")
    except _Fail:
        pass


def _invoke_ok(main: Callable[[list[str]], int], argv: list[str], out_path: Path, what: str,
               ng: list[str]) -> str | None:
    code, out, _err = common.invoke(main, argv, 1)
    lines = out.splitlines()
    m = TERMINAL_RE.match(lines[0]) if len(lines) == 1 else None
    if code != 0 or m is None or m.group(1) != argv[0] or m.group(2) != "0" or Path(m.group(3)) != out_path:
        ng.append(f"{what}: terminal is not one IDLE-BREAKDOWN line with code=0 (code={code} out={out!a})")
        return None
    return out_path.read_text(encoding="utf-8")


def _run_case(main: Callable[[list[str]], int], work: Path, name: str, extra: list[str],
              expected_name: str, ng: list[str]) -> None:
    run = work / name
    got = _invoke_ok(main, ["run", str(run), *extra], run / "breakdown.txt", name, ng)
    if got is None:
        return
    want = (FIXTURES / expected_name).read_text(encoding="utf-8").replace("<RUN>", str(run))
    if got != want:
        ng.append(common.first_difference(f"{name}/breakdown.txt", want, got))


def _check_no_tick(main: Callable[[list[str]], int], work: Path, ng: list[str]) -> None:
    """tick の [cost] が無い走りでも other が detail の和と合う（UI スレッドの区分は ui ごと other に残る）。"""
    run = work / "no_tick"
    got = _invoke_ok(main, ["run", str(run)], run / "breakdown.txt", "no_tick", ng)
    if got is None:
        return
    other = next((line for line in got.splitlines() if line.startswith("cat=other ")), "")
    fields = dict(f.split("=", 1) for f in other.split())
    try:
        detail_sum = sum(float(part.rsplit(":", 1)[1]) for part in fields["detail"].split(";"))
        ok = abs(float(fields["cpu_pct"]) - detail_sum) < 0.015
    except (KeyError, ValueError, IndexError):
        ok = False
    if not ok:
        ng.append(f"no_tick: other does not match the sum of its detail: {other!a}")


def _frame_cost_case(main: Callable[[list[str]], int], work: Path, ng: list[str]) -> None:
    """`[frame_cost]` の窓を足して席 1 回あたりへ割り、大きい順に並べる。窓の外の行は数えない。"""
    run = work / "frame_cost"
    shutil.copytree(FIXTURES / "marks_on", run)
    head = "DEBUG areka_runtime::frame_cost: [frame_cost] kind=window t_ms=1000"
    with (run / "run.log").open("a", encoding="utf-8", newline="\n") as f:
        f.write(f"2026-12-05T00:00:30.000000Z {head} runs=50 total_us=9000 text_us=9000 drain_us=0\n")
        f.write(f"2026-12-05T00:02:00.000000Z {head} runs=100 total_us=4000 text_us=3000 drain_us=1000\n")
        f.write(f"2026-12-05T00:02:10.000000Z {head} runs=100 total_us=2000 text_us=1000 drain_us=1000\n")
    got = _invoke_ok(main, ["run", str(run)], run / "breakdown.txt", "frame_cost", ng)
    if got is None:
        return
    lines = [line for line in got.splitlines() if line.startswith("frame_phase")]
    want = [
        "frame_phases windows=2 runs=200 total_us_per_run=30.0",
        "frame_phase name=text us_per_run=20.0 share_pct=66.67",
        "frame_phase name=drain us_per_run=10.0 share_pct=33.33",
    ]
    if lines != want:
        ng.append(f"frame_cost: want {want!a}, got {lines!a}")
    if any(line.startswith("frame_phase") for line in (FIXTURES / "expected_marks_on.txt").read_text(encoding="utf-8").splitlines()):
        ng.append("frame_cost: the marks_on fixture should have no frame_phase lines")


def _gaps_case(main: Callable[[list[str]], int], work: Path, ng: list[str]) -> None:
    run = work / "gaps"
    got = _invoke_ok(main, ["gaps", str(run)], run / "gaps.txt", "gaps", ng)
    if got is None:
        return
    want = (FIXTURES / "expected_gaps.txt").read_text(encoding="utf-8").replace("<RUN>", str(run))
    if got != want:
        ng.append(common.first_difference("gaps/gaps.txt", want, got))


def _compare_case(main: Callable[[list[str]], int], work: Path, ng: list[str]) -> None:
    root = work / "compare"
    runs = {k: root / k for k in ("A1", "A2", "B1", "B2")}
    out = work / "compare-out"
    argv = ["compare", "--a", str(runs["A1"]), str(runs["A2"]), "--b", str(runs["B1"]), str(runs["B2"]),
            "--out", str(out)]
    got = _invoke_ok(main, argv, out / "breakdown-compare.txt", "compare", ng)
    if got is None:
        return
    want = (FIXTURES / "expected_compare.txt").read_text(encoding="utf-8")
    for key, path in runs.items():
        want = want.replace(f"<{key}>", str(path))
    if got != want:
        ng.append(common.first_difference("compare/breakdown-compare.txt", want, got))


def _expect_code(main: Callable[[list[str]], int], argv: list[str], want: int, what: str,
                 ng: list[str]) -> None:
    code, out, _err = common.invoke(main, argv, 1)
    if code != want or out.splitlines() != [f"IDLE-BREAKDOWN {argv[0]} code={want} out=-"]:
        ng.append(f"{what}: want code={want} and one terminal line, got code={code} out={out!a}")


def run_selftest(main: Callable[[list[str]], int]) -> int:
    """食い違いを stderr へ 1 行ずつ出し、その数を返す。"""
    ng: list[str] = []
    _check_cost_reader(ng)
    with common.work_dir("idle-breakdown-") as work:
        for name in ("marks_on", "marks_off", "other_zero", "no_tick", "gaps", "compare"):
            shutil.copytree(FIXTURES / name, work / name)
        # 区分の値・other・印の費用・WorkingSet の見積もりと傾き・窓の外の SSP の行を除くこと。
        _run_case(main, work, "marks_on", ["--marks-off", str(work / "marks_off")],
                  "expected_marks_on.txt", ng)
        # other が 0 でも 0.00 と書き、行の無い区分は '-' と書く。
        _run_case(main, work, "other_zero", [], "expected_other_zero.txt", ng)
        _check_no_tick(main, work, ng)
        _frame_cost_case(main, work, ng)
        # 区分の行が重なる長い間隔は held_by=<区分>、重ならない長い間隔は held_by=none、
        # 1 つでは超過の半分に届かず和で届く長い間隔は held_by=<最大の区分>。
        _gaps_case(main, work, ng)
        # 片方に '-' のある区分は平均も差も '-'。
        _compare_case(main, work, ng)
        idle_memory_selftest.run_cases(sys.modules[main.__module__], ng)
        _expect_code(main, ["gaps", str(work / "missing")], 3, "gaps: missing run folder", ng)
        _expect_code(main, ["compare", "--a", str(work / "missing"), str(work / "missing"), "--b",
                            str(work / "missing"), str(work / "missing"), "--out", str(work / "cmp-x")],
                     4, "compare: missing breakdown.txt", ng)
        _expect_code(main, ["run", str(work / "missing")], 3, "missing run folder", ng)
        (work / "other_zero" / "cpu.csv").unlink()
        _expect_code(main, ["run", str(work / "other_zero")], 4, "missing cpu.csv", ng)
    for line in ng:
        sys.stderr.write(f"[selftest] NG {line}\n")
    return len(ng)
