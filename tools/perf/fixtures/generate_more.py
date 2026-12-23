"""新しい判定の検体の組み立て（generate.py の main() が実行時に読み込む）。

generate.py 側は着手時の 1,244 行を越えない決まり（D11）があるので、増やす検体はここに置く。
generate を import するので、generate からは main() の中でだけ読むこと。
"""
from __future__ import annotations

from pathlib import Path

import generate as g


def _healthy(name: str) -> g.Fixture:
    """H11 の芯（合格する走行）。CPU 点は呼び手が足す。"""
    return (
        g.Fixture(name)
        .boot()
        .cycle_series(g.JUDGED_TARGET, g.JUDGED_SURFACE, g.MAIN_WAITS_MS, g.MAIN_CYCLES)
        .run_meta()
    )


def _at(sec: float):
    return g.T0 + g.timedelta(seconds=sec)


def _edit_perf_row(f: g.Fixture, sec: float, edit) -> g.Fixture:
    """`sec` 秒以降で最初の perf 行（定常状態の中）を 1 本だけ `edit` で書き換える。"""
    i = next(i for i, (at, _n, text) in enumerate(f.rows) if at >= _at(sec) and "perf(apply_show)" in text)
    at, n, text = f.rows[i]
    f.rows[i] = (at, n, edit(text))
    return f


def case_N1() -> g.Fixture:
    f = _healthy("N1_cpu_nan").cpu_series(count=12).cpu_point(250.0, float("nan"))
    return f.declare(
        "verdict", 2, "有限でない CPU の値は壊れた行（判定不能）", build="release",
        notes=[
            "cpu.csv に nan の値が 1 行ある。有限でない値を数として読むと、比べが全部",
            "偽になって平均や傾きが黙って狂う。壊れた行として数え、判定不能（2）にする。",
        ],
    )


class _BomFixture(g.Fixture):
    def write(self) -> Path:
        path = super().write()
        # run.log の先頭行は検索で読まれ BOM に鈍いので、先頭が厳密一致の cpu.csv にも付ける。
        for name in ("run.log", "cpu.csv"):
            f = path / name
            f.write_bytes(b"\xef\xbb\xbf" + f.read_bytes())
        return path


def case_U1() -> g.Fixture:
    f = _BomFixture("U1_bom_run_log")
    f.boot().cycle_series(g.JUDGED_TARGET, g.JUDGED_SURFACE, g.MAIN_WAITS_MS, g.MAIN_CYCLES)
    return f.cpu_series().run_meta().declare(
        "verdict", 0, "BOM 付きの run.log・cpu.csv も同じに読める", build="release",
        notes=[
            "run.log と cpu.csv の頭に UTF-8 の BOM（EF BB BF）を付けた、H11 の芯と同じ健全な走行。",
            "run.log は探して読むので BOM に左右されないが、BOM を字のまま残すと cpu.csv の",
            "見出しが一致しなくなり判定不能（2）になる。読むときに BOM を外して合格（0）に",
            "なることを縛る。",
        ],
    )


def _long(name: str, count: int, values=None, profile: str = "long") -> g.Fixture:
    f = _healthy(name).cpu_series(count=count)
    if values:
        f.cpu = []
        for i, v in enumerate(values):
            f.cpu_point(62.0 + 15.0 * i, v)
    return f.run_meta(profile=profile)


def case_L1() -> g.Fixture:
    return _long("L1_long_flat_pass", 89).declare(
        "verdict", 0, "長い走行（20 分超）で平坦な CPU は合格", build="release",
        notes=[
            "profile = long・CPU 89 点（15 秒おき・1,320 秒・1.50%）。20 分の下限を越え、",
            "平均も傾きも基準の内側なので、判定式⑷b まで適用されて合格（0）になる。",
        ],
    )


def case_L2() -> g.Fixture:
    vals = [1.0 + 1.8 * i / 88 for i in range(89)]
    return _long("L2_long_rising_fail", 89, vals).declare(
        "verdict", 1, "長い走行で CPU が上り続けると⑷b だけ不合格", build="release",
        notes=[
            "89 点を 1.0 から 2.8% へ直線で上げた。平均は 3.0% の内側だが傾きは",
            "0.08 %/分で、収束の基準 0.05 %/分を越える。⑷b だけが不合格（1）になる。",
        ],
    )


def case_L3() -> g.Fixture:
    return _long("L3_long_too_short", 25).declare(
        "verdict", 2, "長い走行を名乗るのに 20 分に届かない走行は判定不能", build="release",
        notes=[
            "profile = long なのに CPU は 25 点（360 秒）しかない。⑷b を適用する条件の",
            "20 分に届かないので、黙って通さず判定不能（2）にする。",
        ],
    )


def case_L4() -> g.Fixture:
    vals = [1.0] * 44 + [1.5] * 45
    return _long("L4_long_window_diff_fail", 89, vals).declare(
        "verdict", 1, "長い走行で末尾窓と中間窓の差だけが上限を越えると不合格", build="release",
        notes=[
            "89 点のうち窓 1・2 の 44 点を 1.0%、窓 3・4 の 45 点を 1.5% にした。後半窓の中は",
            "平らで傾きは 0（上限 0.05 %/分の内側）、末尾窓 − 中間窓は 0.50%（上限 0.3% 越え）。",
            "⑷b の 2 つの条件のうち窓の差だけで不合格（1）になる（L2 は両方を越える）。",
        ],
    )


def case_L5() -> g.Fixture:
    vals = [1.5] * 44 + [1.0 + 1.0 * k / 44 for k in range(45)]
    return _long("L5_long_slope_fail", 89, vals).declare(
        "verdict", 1, "長い走行で後半窓の傾きだけが上限を越えると不合格", build="release",
        notes=[
            "窓 1・2 の 44 点を 1.5%、窓 3・4 の 45 点を 1.0% から 2.0% へ直線で上げた。",
            "後半窓の傾きは約 0.09 %/分（上限 0.05 越え）、末尾窓 − 中間窓は約 0.25%（上限 0.3% の内側）。",
            "⑷b の 2 つの条件のうち傾きだけで不合格（1）になる（傾きの符号を逆に読むと合格に化ける）。",
        ],
    )


def case_L6() -> g.Fixture:
    return _long("L6_hour_cut_short", 89, profile="hour").declare(
        "verdict", 2, "hour を名乗るのに 55 分に届かない走行は判定不能", build="release",
        notes=[
            "profile = hour・CPU 89 点（15 秒おき・定常 1,320 秒・1.50%）。long の下限の 20 分は",
            "越えるが hour の下限の 55 分（3,300 秒）には届かないので、黙って通さず判定不能（2）にする。",
        ],
    )


def case_L7() -> g.Fixture:
    return _long("L7_hour_flat_pass", 229, profile="hour").declare(
        "verdict", 0, "hour で 57 分超の平坦な CPU は合格", build="release",
        notes=[
            "profile = hour・CPU 229 点（15 秒おき・3,420 秒・1.50%）。hour の下限の 3,300 秒を越え、",
            "平均も傾きも基準の内側なので、判定式⑷b まで適用されて合格（0）になる。",
        ],
    )


def case_V1() -> g.Fixture:
    return _healthy("V1_dev_not_applicable").cpu_series(count=12, value=4.0).run_meta(build="dev").declare(
        "verdict", 0, "dev ビルドでは CPU の数値目標は適用外", build="dev",
        notes=[
            "build = dev。CPU 4.0% は release なら ⑷a で不合格（1）になる値。",
            "⑷a・⑷b は release だけの判定なので dev では適用外とし、ほかが健全なら合格（0）になる。",
        ],
    )


def _explicit(name: str, wait_ms: float, cycles: int) -> g.Fixture:
    # 周期 4 秒にすると 20 本で定常が 60 秒を越える（1 秒周期だと届かない）。
    return (g.Fixture(name).boot()
            .cycle_series(g.JUDGED_TARGET, g.JUDGED_SURFACE, (wait_ms,), cycles,
                          cycle_period_ms=4000.0)
            .cpu_series().run_meta())


def case_S1() -> g.Fixture:
    return _explicit("S1_explicit_19_intervals", 150.0, 19).declare(
        "verdict", 2, "明示指定の系列の間隔が 19 本では判定不能", build="release",
        notes=[
            "判定対象の系列の窓の間隔が 19 本。下限の 20 本に 1 本足りないので、",
            "合否を出さず判定不能（2）にする。S2 と対で境目を固定する。",
        ],
    )


def case_S2() -> g.Fixture:
    return _explicit("S2_explicit_20_intervals", 150.0, 20).declare(
        "verdict", 0, "明示指定の系列の間隔がちょうど 20 本なら判定できる", build="release",
        notes=["S1 と同じ形で間隔が 20 本。下限ちょうどなので判定でき、合格（0）になる。"],
    )


def case_S3() -> g.Fixture:
    return _explicit("S3_explicit_over_limit", 200.0, 19).declare(
        "verdict", 1, "明示指定の系列が 20 本に届かなくても上限を越えたら不合格", build="release",
        notes=[
            "S1 と同じ 19 本で、待ちを 200 ms（上限 172.5 ms 越え）にした。間隔が下限の 20 本に",
            "届かない薄さは合格だけを止める。上限越えは判定不能より先に不合格（1）になる。",
        ],
    )


def case_B2() -> g.Fixture:
    f = (g.Fixture("B2_thin_steady_verdict").boot()
         .series(g.JUDGED_TARGET, g.JUDGED_SURFACE, 150.0, 40)
         .cpu_series(count=13).run_meta())
    return f.declare(
        "verdict", 2, "定常状態が薄い走行は合否判定では判定不能", build="release",
        notes=[
            "B1 と同じ入力を合否判定で読む。定常の時間幅が下限の 60 秒に届かないので、",
            "判定不能（2）になり、理由に薄い定常の文が出る。",
        ],
        contains=("秒しかありません（下限 VERDICT_MIN_STEADY_SEC=60 秒）",),
    )


def case_X3() -> g.Fixture:
    # 実行条件も debug にして、引数の choices だけが 3 の理由になるようにする。
    return _healthy("X3_build_debug_arg").cpu_series(count=12).run_meta(build="debug").declare(
        "verdict", 3, "build = debug は引数の誤り", build="debug",
        notes=["判定の build に debug は無い（argparse の choices が拒む）。終了コード 3。"],
    )


def case_K1() -> g.Fixture:
    f = _healthy("K1_boot_talk_excluded").cpu_series(count=12).cpu_point(12.0, 9.0).cpu_point(92.5, 4.2)
    for sec, event in ((2.0, "boot_talk"), (8.0, "boot_talk_done")):
        f._add(_at(sec), f'{g.ts(_at(sec))}  INFO kanade: 起動挨拶 event="{event}" talk_id=1')
    f.talk_span(90.0, 95.0)
    return f.declare(
        "baseline", 0, "起動の挨拶（boot_talk）は boot_talk_done で閉じ、その後の CPU の山を発話中の頂に巻き込まない", build="release",
        emit_metrics=True,
        notes=[
            "boot_talk（2 秒）〜boot_talk_done（8 秒）で区間が閉じ、12 秒の CPU 9.00 は区間の外（起動の挨拶の後）。",
            "boot_talk_done が終わりの組に無いと区間が次の終わり（95 秒の steady_talk_done）まで開き、",
            "後の発話の頂 4.20 が 9.00 に化ける。",
        ],
        contains=("metric=talk_peak_cpu_pct value=4.20",),
    )


def case_K2() -> g.Fixture:
    f = _healthy("K2_talk_spans_closed_and_open").cpu_series(count=12)
    f.talk_span(80.0, 85.0).cpu_point(82.0, 3.0).cpu_point(87.0, 9.0).cpu_point(91.0, 6.0)
    f._add(_at(86.0), g.talk_line(_at(86.0), "steady_talk").replace("steady_talk", "sstp_send_started") + " parallel=true")
    f._add(_at(90.0), g.talk_line(_at(90.0), "steady_talk"))
    f._add(_at(92.0), g.talk_line(_at(92.0), "steady_talk_replace"))
    return f.declare(
        "baseline", 0, "発話区間は終わりで閉じ、入れ子の開始は畳み、終わりの無い発話は走行の最後で閉じる", build="release",
        emit_metrics=True,
        notes=[
            "steady_talk（80 秒）〜steady_talk_done（85 秒）の中に CPU 3.00、その後（87 秒）に 9.00。",
            "90 秒の steady_talk の中で 92 秒に steady_talk_replace（再生中の差し替え）があり、",
            "終わりの記録が無いまま走行が終わる。91 秒の 6.00 が発話中の頂になる。",
            "steady_talk_done で閉じないと 9.00、差し替えで区間を開き直すと 3.00、",
            "最後に閉じずに捨てると 3.00 に化ける。",
            "86 秒のパラレルの開始（parallel=true）は発話の始まりではない。数えると 9.00 に化ける。",
        ],
        contains=("metric=talk_peak_cpu_pct value=6.00",),
    )


def case_K3() -> g.Fixture:
    f = _healthy("K3_talk_replace_opens_span").cpu_series(count=12).cpu_point(87.0, 9.0).cpu_point(93.0, 5.0)
    f._add(_at(90.0), g.talk_line(_at(90.0), "steady_talk_replace"))
    f._add(_at(95.0), g.talk_line(_at(95.0), "steady_talk_done"))
    return f.declare(
        "baseline", 0, "開いた発話の無いところの steady_talk_replace も発話の始まりとして数える", build="release",
        emit_metrics=True,
        notes=[
            "90 秒に steady_talk_replace（差し替え）だけがあり、その前に開いた発話は無い。95 秒の",
            "steady_talk_done で閉じ、93 秒の CPU 5.00 が発話中の頂になる。差し替えを始まりの組から",
            "外すと区間が 1 本も無くなり、頂が「-」（測っていない）に化ける（K2 の入れ子では見えない）。",
            "87 秒の 9.00 は発話の外の囮で、区間を 90 秒より前から開くと頂が 9.00 に化ける。",
        ],
        contains=("metric=talk_peak_cpu_pct value=5.00",),
    )


def _profile(name: str, profile: str) -> g.Fixture:
    return _healthy(name).cpu_series(count=12).run_meta(profile=profile)


def case_M1() -> g.Fixture:
    return _profile("M1_profile_empty", "").declare(
        "verdict", 2, "run-meta.txt の profile が空なら判定不能", build="release",
        notes=[
            "profile = （空）。short か long か分からないので判定式⑷b の適用条件を決められない。",
            "空を「書いてある」と読むと適用外へ落ちて合格（0）になるので、判定不能（2）にする。",
        ],
    )


def case_M2() -> g.Fixture:
    return _profile("M2_profile_unknown", "medium").declare(
        "verdict", 2, "run-meta.txt の profile が short・long 以外なら判定不能", build="release",
        notes=["profile = medium。M1 と同じ理由で、知らない値も判定不能（2）にする。"],
    )


def _undated_catchup(name: str) -> g.Fixture:
    f = _healthy(name).cpu_series(count=12)
    f._add(_at(90.0), g.catchup_line(_at(90.0), "kanade").split("  ", 1)[1])  # 行頭の時刻を外す
    # 起動過渡に、欄が target だった頃の綴りの行と、欄の無い行を 1 本ずつ置く。
    for sec, field in ((30.0, 'target="dispatcher"'), (31.0, "")):
        f._add(_at(sec), g.catchup_line(_at(sec), "dispatcher").replace('lane="dispatcher"', field).rstrip())
    return f


def case_C3() -> g.Fixture:
    return _undated_catchup("C3_undated_catchup_metric").declare(
        "baseline", 0, "時刻の読めない catch-up があれば catchup_count は - を出す", build="release",
        emit_metrics=True,
        notes=[
            "行頭に時刻の無い catch-up 行が 1 本ある。定常の中か外か分からないので、",
            "catchup_count は「測っていない」の - を出す（0 は「数えて 0」で、A/B の比べを欺く）。",
            "起動過渡の 2 本は、古い綴り target=\"dispatcher\" を dispatcher と読むことと、",
            "欄の無い行を既知の系統へ寄せず (lane 欄なし) と名指しすることを縛る。",
        ],
        contains=(
            "metric=catchup_count value=-",
            "metric=catchup_dispatcher value=1",
            "lane=(lane 欄なし): 1 件",
        ),
    )


def case_C4() -> g.Fixture:
    return _undated_catchup("C4_undated_catchup_verdict").declare(
        "verdict", 2, "時刻の読めない catch-up がある走行は合否判定では判定不能", build="release",
        notes=[
            "C3 と同じ入力を合否判定で読む。定常状態に catch-up は 0 件だが、時刻の無い 1 本が",
            "定常の中か外か分からないので、判定式⑵ は「0 件」と言い切らず判定不能（2）にする。",
        ],
        contains=("時刻不明 1 件",),
    )


def case_E4() -> g.Fixture:
    f = _healthy("E4_run_meta_without_values").cpu_series(count=12)
    f.meta = ["# 名前 = 値 の行が 1 つも無い実行条件", "[実行]"]
    return f.declare(
        "baseline", 2, "run-meta.txt に名前 = 値 の行が無ければ判定不能",
        notes=[
            "run-meta.txt はあるが見出しだけで、マシン条件が 1 つも書いていない。レポートに",
            "マシン条件を載せられない（要件 4.5）ので、集計モードでも判定不能（2）にする。",
        ],
    )


def case_A1() -> g.Fixture:
    f = _edit_perf_row(_healthy("A1_steady_alloc_fail").cpu_series(count=12), 100.0,
                       lambda t: t.replace("alloc_mask=0", "alloc_mask=1"))
    return f.declare(
        "verdict", 1, "定常状態で表示用バッファの確保が 1 回でもあれば不合格", build="release",
        notes=[
            "H11 の芯の定常状態の perf 行 1 本だけ alloc_mask=1 にした。判定式⑶ は定常状態の",
            "alloc_* 合計 0 を求めるので不合格（1）になり、確保の起きた適用を名指しする。",
        ],
        contains=("確保が起きた適用: 1 回",),
    )


def _bad_perf(name: str, edit, what: str) -> g.Fixture:
    f = _edit_perf_row(_healthy(name).cpu_series(count=12), 100.0, edit)
    return f.declare(
        "verdict", 2, f"{what} perf 行は判定不能", build="release",
        notes=[
            f"H11 の芯の定常状態の perf 行 1 本を、{what}形にした（要件 2.5）。",
            "その行を黙って捨てると残りの行で合格（0）に化けるので、判定不能（2）にする。",
        ],
    )


def case_R1() -> g.Fixture:
    return _bad_perf("R1_perf_line_missing_field", lambda t: t.replace(" t_mask_us=0", ""),
                     "必須の欄 t_mask_us が欠けた")


def case_R2() -> g.Fixture:
    return _bad_perf("R2_perf_line_undated", lambda t: t.split(" ", 1)[1], "行頭に時刻が無い")


def case_R3() -> g.Fixture:
    return _bad_perf("R3_perf_line_cache_hit_not_bool",
                     lambda t: t.replace("cache_hit=true", "cache_hit=yes"), "cache_hit が true／false でない")


def _seriko(at, text: str) -> str:
    return f"{g.ts(at)} INFO actor{{actor=seriko}}: areka_seriko::looper: {text}"


def case_P15() -> g.Fixture:
    f = _healthy("P15_other_stop_messages").cpu_series(count=12)
    for sec, anim, message in (
        (64.0, "1401", "seriko: loop 末尾残留（最終コマ保持・再抽選対象へ・要件 4.4/9.4）"),
        (66.0, "1402", "seriko: loop bind から外れた ID の再生を停止（保持コマ除去・bindopt 7.3）"),
    ):
        f._add(_at(sec), g.fire_line(_at(sec), animation_id=anim))
        f._add(_at(sec + 1.0), _seriko(_at(sec + 1.0), f'{message} scope="0" slot=Shell animation_id={anim}'))
    return f.declare(
        "verdict", 0, "末尾残留と bind 外れの停止もアニメの終わりとして数える", build="release",
        notes=[
            "定常の系列の前に、同じ scope=\"0\" で 1401 を発火→末尾残留、1402 を発火→bind 外れの停止で",
            "終わらせた。どちらかを停止と読まないと、そのアニメが走り続けて活性 2 本になり、",
            "窓 C の条件 4 が判定対象の間隔を全部落として判定不能（2）に化ける。正しくは合格（0）。",
        ],
    )


def case_P16() -> g.Fixture:
    # P14 と同じ寸法で、重なるアニメを判定対象と **同じ** scope="0" にし、停止を区間 (a, b] の中に置く。
    f = (g.Fixture("P16_same_scope_stop_inside_interval").boot()
         .cycle_series(g.JUDGED_TARGET, g.JUDGED_SURFACE, g.MAIN_WAITS_MS, g.P14_HEALTHY_CYCLES)
         .cycle_series(g.JUDGED_TARGET, g.JUDGED_SURFACE, (g.P14_SLOW_INTERVAL_MS,), g.P14_SLOW_CYCLES,
                       start_sec=g.P14_SLOW_START_SEC))
    for c in range(g.P14_SLOW_CYCLES):
        f.other_scope_span(at_sec=g.P14_SLOW_START_SEC + c - 0.010, duration_ms=200.0,
                           scope="0", animation_id="1402")
    return f.cpu_series().run_meta().declare(
        "verdict", 0, "同じ scope の 2 本目が遅い区間だけを覆う（残る穴・区間の始め a で数える）", build="release",
        notes=[
            "P14 の 400ms の間隔 10 本の各区間で、同じ scope=\"0\" の 1402 が a の 10ms 前に発火し、",
            "a から 190ms 後（区間 (a, b] の中）に止まる。a では 2 本走っているので、窓 C の条件 4 が",
            "この 10 本を落とし、残る 140 本で合格（0）になる。",
            "【この fixture が固定している「残る穴」】落ちた 10 本は上限超過そのもので、同じ scope の",
            "2 本目が遅い区間だけを覆うと証跡が消える（README・FRAME_INTERVAL_IDLE_MAX_ACTIVE の注記）。",
            "期待 0 は正しさの主張ではなく、この既知の穴の記録である。この検体が見分けるのは",
            "「a で数える」か「b で数える」かで、b では 1 本に戻っているので、b だけで数えると",
            "10 本が残り、上位 5% が 400ms＝不合格（1）へ変わる。",
        ],
    )


_TAIL = "seriko: loop 末尾残留（最終コマ保持・再抽選対象へ・要件 4.4/9.4）"


def _cycles_with_tail(name: str, last_ms: float, odd: int, after_tail_ms: float | None) -> g.Fixture:
    """実物と同じく各巡の終わりに末尾残留を置く 1400 の巡（f+0・f+150・f+171 に末尾残留・f+172）。

    70 巡の後に `odd` 巡を 4 秒おきに足す。その巡の最後のコマは f+`last_ms`、末尾残留は f+171 のまま。
    `after_tail_ms` があれば、その巡の f+`after_tail_ms` に発火の無い適用（トークの bind の適用）を置く。
    """
    f = g.Fixture(name).boot()

    def cycle(fired, last):
        f._add(fired, g.fire_line(fired))
        for ms in (0.0, 150.0, last):
            at = fired + g.timedelta(milliseconds=ms)
            f._add(at, g.perf_line(at, g.JUDGED_TARGET, g.JUDGED_SURFACE))
        tail = fired + g.timedelta(milliseconds=171.0)
        f._add(tail, _seriko(tail, f'{_TAIL} scope="0" slot=Shell animation_id=1400'))

    for c in range(g.MAIN_CYCLES):
        cycle(_at(g.STEADY_START_SEC + c), 172.0)
    for c in range(odd):
        fired = _at(g.STEADY_START_SEC + g.MAIN_CYCLES + 4 * c)
        cycle(fired, last_ms)
        if after_tail_ms is not None:
            at = fired + g.timedelta(milliseconds=after_tail_ms)
            f._add(at, g.perf_line(at, g.JUDGED_TARGET, g.JUDGED_SURFACE))
    return f.cpu_series().run_meta()


def case_P17() -> g.Fixture:
    return _cycles_with_tail("P17_gap_after_animation_stopped", 172.0, 10, 3000.0).declare(
        "verdict", 0, "アニメが止まった後の、次の bind の適用までの空白は判定に使わない", build="release",
        notes=[
            "実物と同じく各巡の終わりに末尾残留を置いた 1400 の 80 巡のうち 10 巡で、最後のコマ（f+172）の",
            "後、次の発火の前の f+3000 に発火の無い適用（トークの bind の適用）が来る。",
            "区間 (f+172, f+3000] は発火から 172ms 以内に始まり次の発火を含まないので、条件 2・3 だけでは",
            "2,828ms の間隔として 10 本残り（170 本の 5.9%）、上位 5% が 2,828ms＝不合格（1）になる。",
            "a＝f+172 では末尾残留の後でアニメが 1 本も走っていないので、窓 C の条件 5 がこの 10 本を落とし、",
            "残る 160 本で合格（0）になる。",
        ],
    )


def case_P18() -> g.Fixture:
    return _cycles_with_tail("P18_late_last_frame_after_tail", 400.0, 10, None).declare(
        "verdict", 1, "末尾残留が先に出ても、遅れた最後のコマの間隔は残る", build="release",
        notes=[
            "P17 と同じ 80 巡のうち 10 巡で、最後のコマが f+172 でなく f+400 に遅れる（末尾残留は f+171 のまま）。",
            "区間 (f+150, f+400] の始め a＝f+150 ではアニメがまだ走っているので、条件 5 は落とさない。",
            "250ms の間隔 10 本が残り（160 本の 6.25%）、上位 5% が 250ms＝不合格（1）。",
            "停止ログを区間の終わりに使う（(a, b] に停止があれば落とす）と、この 10 本が消えて合格（0）に化ける。",
        ],
    )


def check_names(names: list[str]) -> set[str]:
    """検体の名が空でなく重ならないことを確かめる（generate.py の main() が書く前に呼ぶ）。"""
    if "" in names or len(set(names)) != len(names):  # 空の名は write() が fixtures/ ごと消す・重なりは黙って上書き
        raise SystemExit("every fixture needs its own non-empty name")
    return set(names)


for _bad in (["", "a"], ["a", "a"]):  # 自己確認: 空の名と重なる名は止まる
    try:
        check_names(_bad)
    except SystemExit:
        pass
    else:
        raise AssertionError(f"check_names let {_bad} through")


CASES = (case_N1, case_U1, case_L1, case_L2, case_L3, case_L4, case_L5, case_L6, case_L7, case_V1,
         case_S1, case_S2, case_S3, case_B2, case_X3, case_K1, case_K2, case_K3,
         case_M1, case_M2, case_C3, case_C4, case_E4, case_A1,
         case_R1, case_R2, case_R3, case_P15, case_P16, case_P17, case_P18)
