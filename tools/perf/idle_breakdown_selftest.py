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

import perf_selftest_common as common
from perf_lines import parse_cost_line

FIXTURES = Path(__file__).resolve().parent / "fixtures-breakdown"
TERMINAL_RE = re.compile(r"^IDLE-BREAKDOWN run code=(\d+) out=(\S+)$")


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


def _run_case(main: Callable[[list[str]], int], work: Path, name: str, extra: list[str],
              expected_name: str, ng: list[str]) -> None:
    run = work / name
    code, out, _err = common.invoke(main, ["run", str(run), *extra], 1)
    lines = out.splitlines()
    m = TERMINAL_RE.match(lines[0]) if len(lines) == 1 else None
    if code != 0 or m is None or m.group(1) != "0" or Path(m.group(2)) != run / "breakdown.txt":
        ng.append(f"{name}: terminal is not one IDLE-BREAKDOWN line with code=0 (code={code} out={out!a})")
        return
    want = (FIXTURES / expected_name).read_text(encoding="utf-8").replace("<RUN>", str(run))
    got = (run / "breakdown.txt").read_text(encoding="utf-8")
    if got != want:
        ng.append(common.first_difference(f"{name}/breakdown.txt", want, got))


def _expect_code(main: Callable[[list[str]], int], argv: list[str], want: int, what: str,
                 ng: list[str]) -> None:
    code, out, _err = common.invoke(main, argv, 1)
    if code != want or out.splitlines() != [f"IDLE-BREAKDOWN run code={want} out=-"]:
        ng.append(f"{what}: want code={want} and one terminal line, got code={code} out={out!a}")


def run_selftest(main: Callable[[list[str]], int]) -> int:
    """食い違いを stderr へ 1 行ずつ出し、その数を返す。"""
    ng: list[str] = []
    _check_cost_reader(ng)
    with common.work_dir("idle-breakdown-") as work:
        for name in ("marks_on", "marks_off", "other_zero"):
            shutil.copytree(FIXTURES / name, work / name)
        # 区分の値・other・印の費用・WorkingSet の見積もりと傾き・窓の外の SSP の行を除くこと。
        _run_case(main, work, "marks_on", ["--marks-off", str(work / "marks_off")],
                  "expected_marks_on.txt", ng)
        # other が 0 でも 0.00 と書き、行の無い区分は '-' と書く。
        _run_case(main, work, "other_zero", [], "expected_other_zero.txt", ng)
        _expect_code(main, ["run", str(work / "missing")], 3, "missing run folder", ng)
        (work / "other_zero" / "cpu.csv").unlink()
        _expect_code(main, ["run", str(work / "other_zero")], 4, "missing cpu.csv", ng)
    for line in ng:
        sys.stderr.write(f"[selftest] NG {line}\n")
    return len(ng)
