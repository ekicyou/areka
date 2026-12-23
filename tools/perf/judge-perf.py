#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""areka 性能計測 判定スクリプト（集計モード・判定モード）。

`invoke-perf-run.ps1` が採取した実走ログ（run.log）と CPU 時系列（cpu.csv）を読み、

  * 集計モード（`--mode baseline`）: 段階別所要・キャッシュ命中率・コマ適用間隔・確保計数・
    進行境界スキップ件数・CPU 統計・合成キーの異なり数を集計する（要件 2.2・7.2）
  * 判定モード（`--mode verdict`）: 合格判定式⑴〜⑷（要件 4.2）を適用ビルドの別（要件 4.3/4.4）
    に従って判定し、CPU 時系列の収束判定（要件 5.1・5.3）を行う。判定根拠は較正値つきで出す

このスクリプトは Python 標準ライブラリだけで動く。リポジトリのビルドグラフには入らない
（design.md「Boundary Commitments / Allowed Dependencies」）。

使い方
------
    python judge-perf.py <run.log> <cpu.csv> --mode baseline [--build dev|release] [--meta <run-meta.txt>]
    python judge-perf.py <run.log> <cpu.csv> --mode verdict  --build dev|release   [--meta <run-meta.txt>]
    python judge-perf.py ... --emit-metrics       # 末尾に主要指標を metric=<名前> value=<値> で出す
    python judge-perf.py --selftest

判定モードでは `--build` の明示が要る（どの判定式を適用するかがビルド種別で変わるため）。

`--emit-metrics`（0.4.0・両モードで使える）
-------------------------------------------
レポートの末尾に、1 行 1 指標で `metric=<名前> value=<値>` を出す。読み口は本文の
`parse_fields` と同じ規則（`名前=値`・空白区切り）で、`perf-compare.py` が A/B の比較に読む。
**判定も数値も 1 つも変わらない**——足すのは行だけである。値を出せない指標は `-` にする。
`-` と `0` は違う（`0` は「数えて 0 だった」、`-` は「測っていない」）。
主な指標: `steady_idle_cpu_mean_pct`（主指標）・`frame_interval_p95_ms`・`catchup_count`・
`alloc_count`・`talk_peak_cpu_pct`・`cpu_p50_pct`／`cpu_p95_pct`／`cpu_max_pct`・
`catchup_dispatcher`／`catchup_kanade`／`catchup_loop_ticker`・`tick_skip_ratio`。

集計モード §9（catch-up）の読み方（0.4.0 で追補・要件 2.9）
----------------------------------------------------------
従来の件数に加えて、次を出す:

  * **系統別**（`dispatcher`／`kanade`／`loop_ticker`）。分けるのは行末の `lane=` フィールド（古い記録は `target=`）で
    あって文言ではない——dispatcher と kanade は同じ文言を出すので、文言で数えると
    2 系統が 1 つに潰れる（`ticker.rs` の catch-up の 3 つの `info!`）
  * **各発生の周辺状況**: 時刻・定常状態かどうか・直前の表示成立点との差（秒）・
    直前 10 秒の表示成立点数（発話再生中かどうかの代理）・その時刻を覆う `[tick]` 窓の
    `wall_us` と `skipped`
  * **仮説の数値**: 「フレーム駆動の負荷が CPU 競合でティッカーの起床を遅らせる」は要件 2.9 が
    書いているとおり **仮説** である。catch-up を覆った `[tick]` 窓の `wall_us` 平均 ÷
    全窓の平均を比として出し、成立／不成立／判定不能 の語を機械が付ける。
    `[tick]` を点灯せずに採った走行は **判定不能** であって不成立ではない
    （「調べたが違った」と「調べていない」を同じ語で書かない）

任意種のログ（0.4.0・無くても判定は成立する）
---------------------------------------------
`[tick] kind=window`（design.md C15）・`perf(thread)`／`perf(process)`（同 C14）・発話区間の印
（`event="steady_talk"` ほか）は **任意種** である。tick・thread・process は既定 OFF の観測で、
発話の印は info! で出すので既定の `RUST_LOG` でも出る。ただし採り方次第で 1 本も出ない走行がある。必要ログ種（`J_REQUIRED_LOG_KINDS`）は 0.3.2 から不変であり、
任意種が無いことを欠落として扱わない。レポート [4] に「有る／無い」を必ず出す。

`--selftest`（自己較正）は `fixtures/` の既知ログを **実運用と同じ入口（`main(argv)`）** で
走らせ、各 fixture の `case.txt` に書いてある期待終了コードを逐語再現する（要件 2.4）。
run.log・cpu.csv の指定は要らない。詳しくは「自己較正（--selftest）」の節を参照。

終了コード（design.md「Error Handling」・D7・signoff-scan.py 前例踏襲）
--------------------------------------------------------------------
    0  合格（集計モードは正常終了。判定モードは適用される判定式が全て合格）
    1  不合格（判定モード専用。集計モードは 1 を返さない）
    2  判定不能——必要ログ種の欠落・段フィールドの欠落・観測ゼロ・定常状態が空。
       部分集計は一切出さない（要件 2.5。沈黙を合格として読ませない）
    3  引数不正・ファイル読取不能・想定外の例外（traceback を stderr へ）

`--selftest` も同じ体系に載せる: `0`=全 fixture が期待どおり／`1`=1 つでも食い違い（＝道具が
壊れている＝不合格）／`3`=fixture 置き場が読めない・想定外の例外（`SELFTEST RESULT` は出さず、stderr の
最後の行が `JUDGE-PERF RESULT code=3`）。`2` は返さない（自己較正に「判定不能」は無い）。

**不合格(1) は判定不能(2) より優先する**。1 つの判定式が確定的に不合格で、別の判定式が
判定不能なら、総合は不合格である（design.md「Error Handling」）。

「観測が無い」を合格として読ませないこと（D7）
----------------------------------------------
判定モードは判定式ごとに「支える観測集合が空のときどうなるか」を持ち、レポートに明記する。
とくに **定常状態（ウォームアップ除外後）が空の走行は判定不能** である——空だと判定式⑵
（catch-up 0 件）と⑶（確保 0 件）が「観測が無いから 0」で恒真になるため。集計モードは
全区間の集計＋警告を出して 0 で終わるのが正しく、判定モードだけがこの区別を持つ。

run-meta.txt の所在（要件 4.5）
------------------------------
既定では `cpu.csv` と同じディレクトリの `run-meta.txt` を自動で探す
（`invoke-perf-run.ps1` が run.log・cpu.csv・run-meta.txt を同一の出力先へ並べて置くため）。
`--meta` を渡せばその位置を上書きできる。マシン条件はレポート先頭に必ず併記するので、
run-meta.txt が見つからない走行は「条件を書けない集計」として exit 2 で拒否する。
判定モードはさらに `profile` の記載も必須にする（無ければ exit 2）。判定式⑷b の適用条件が
profile で変わるため、profile が無いと途中で切れた長時間走行が黙って「適用外・exit 0」に
なるからである。`build` は `--build` と突合しているのに profile を見ていなかった非対称を塞ぐ。

ログ行の形（実測で確定した契約面）
--------------------------------
areka は `tracing_subscriber::registry().with(fmt::layer().with_filter(EnvFilter..))..init()` で
初期化する（`crates/areka-session/src/log_history.rs` の `init()`）。この fmt 層の既定書式が出す 1 行は次の形である：

    <時刻>Z <水準> <スパン>: <target>: <メッセージ> <名前>=<値> <名前>=<値> ...

実測サンプル（本スクリプトの開発時に、同一バージョンの tracing 0.1.44 /
tracing-subscriber 0.3.23 を同一の初期化で走らせて採取した逐語）:

    2026-08-14T04:17:25.043998Z DEBUG actor{actor="emo-text"}: \
    areka_emo_present::presenter::timing: perf(apply_show): 段階別計時 \
    target_id=TargetId(0) surface_id=1000 cache_hit=false t_cache_us=83 ...

【重要】色付け（ANSI エスケープ）は既定で **有効** である。
`tracing-subscriber-0.3.23/src/fmt/fmt_layer.rs` の `Default for Layer` は
「ansi feature が有効で、かつ環境変数 `NO_COLOR` が未設定または空なら色を付ける」と
決めており、出力先が端末かどうかを見ていない。`invoke-perf-run.ps1` は `NO_COLOR` を
設定して起動するが、手で起動した走行や設定前に採った run.log には色コードが入っている。
本スクリプトは読み込み時に ANSI エスケープを除去してから解析する（除去後の行が
`NO_COLOR=1` で採取した行と逐語一致することを実測で確認済み）。
"""

from __future__ import annotations

import argparse
import functools
import sys
import traceback
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from datetime import datetime, timedelta
from pathlib import Path

# 0.4.0 の §9 追補（表の組み立てと印字）は兄弟モジュールにある。判定式は 1 つも無く、
# 較正値も持たない（値の所在は下のバナー 1 箇所のまま）。
# スクリプトとして起動したときは自分の置き場が `sys.path[0]` なのでそのまま読めるが、
# 他所から import されたときのために置き場を **末尾へ** 足す（先頭へ差し込むと、
# 同名のモジュールがあったときに標準ライブラリを覆い隠しうる）。
_TOOLS_DIR = str(Path(__file__).resolve().parent)
if _TOOLS_DIR not in sys.path:
    sys.path.append(_TOOLS_DIR)
import judge_perf_catchup  # noqa: E402  （置き場を通してから読む）
from perf_lines import (  # noqa: E402
    FIELD_KEY_RE as _FIELD_KEY_RE,
    CpuSample,
    parse_fields,
    parse_timestamp,
    percentile,
    read_cpu_csv,
    read_text_lines,
    split_after_message,
    strip_ansi,
)

# =============================================================================
# 較正値バナー（要件 2.6 / 4.5 / 5.3）
# -----------------------------------------------------------------------------
# 本スクリプトが使う値は **すべてここにある**。README・判定モード・
# task 2.4（自己較正）はこのバナーを唯一の所在として参照する。値を変えるときはここだけを
# 書き換える。
#
# 【他ゴーストへ流用しないこと】末尾に「emo2 固有」と書いた値は、計測 fixture である
# ゴースト emo2 のアニメ定義・実寸から来ている。別のゴーストで測るときは必ず測り直す。
# =============================================================================

#: 本スクリプトの版（レポート先頭に出す。較正値を変えたら上げる）。
SCRIPT_VERSION = (
    "0.6.0 (窓 C に条件 5 を足した: a で同じ scope のアニメが 1 本も走っていない間隔"
    "（アニメが止まった後の、次の bind の適用までの空白）を判定に使わない)"
)

#: 終了コード表（バナーが唯一の所在であるため、docstring だけでなくここにも置く）。
#: 【優先順位】FAIL(1) は INCONCLUSIVE(2) より優先する（design.md「Error Handling」）。
#: 判定式が 1 つでも確定的に不合格なら、他が判定不能でも総合は不合格である。
EXIT_CODE_TABLE = (
    ("0", "合格（適用される判定式が全て合格。適用外だけで 0 にはしない）"),
    ("1", "不合格（判定式のいずれかが確定的に不合格）"),
    ("2", "判定不能（観測ゼロ・必要ログ種の欠落・定常状態が空・データ不足）"),
    ("3", "引数不正・ファイル読取不能・想定外の例外"),
)

#: 自己較正（`--selftest`）の較正値。集計・判定の数値には一切関与しないため、
#: レポート[2] の較正値表ではなく `--selftest` 自身の出力へ印字する（所在はここ 1 箇所）。
SELFTEST_FIXTURES_DIRNAME = "fixtures"
SELFTEST_CASE_FILENAME = "case.txt"

#: 総合判定の決め方（要件 4.2 の運用形・D7「沈黙を PASS にしない」）。
VERDICT_PRECEDENCE = (
    "不合格が 1 つでもあれば 不合格(1)／"
    "なければ判定不能が 1 つでもあれば 判定不能(2)／"
    "合格が 1 つ以上あれば 合格(0)／"
    "全て適用外なら 判定不能(2)"
)

# --- コマ適用間隔（要件 4.2⑴ の入力） ---------------------------------------
#
# 【この節の出所＝task 3.2 の裁定（`baseline-2026-08-14.md` §5）】
# 以前ここには `FRAME_INTERVAL_EXPECTED_MS = 172.0` が「期待するコマ間隔」として置いてあり、
# **それは誤りだった**。emo2 のキャラ（`surface1000`）に掛かる `animation1400`（まばたき）の
# 定義は検体 `vendors/sample_ghost/emo2.nar` の中の `shell/master/surfaces.txt` にあり、
# （展開した実物の道は `cargo run -p sample-ghost-kit --bin nar-sample-path -- emo2` が
#  出す `folder=` の行の下）、
# コマの待ち時間は **0 → 150 → 22** である。172 は 150 と 22 の **和＝サイクル全長** であって、
# コマとコマの間隔ではない。実際のコマ間隔は **150ms と 22ms の 2 種** であり、
# 「単一の指定間隔」はこのアニメには存在しない。
#
# ゆえに判定式⑴ は次の形へ確定した（3.2 の裁定・レビューが p95 を独立に再導出して合意）:
#
#   * 上限 …… **最大のコマ待ち時間** 150ms x (1 + 許容率)。サイクル全長 172 は上限に使わない
#   * 窓 …… seriko の「loop 抽選発火」を起点に、サイクルの内側だけを切り出す
#            （下の FRAME_INTERVAL_WINDOW が定義そのもの）
#
# 較正の検算（3 走行の実測・この値が出ないなら道具が壊れている）:
#
#   release long  … 判定対象 309 本・p95 164.0ms → 合格
#   release short … 判定対象  65 本・p95 178.6ms → 不合格
#   dev short     … 判定対象  22 本・p95 822.0ms → 不合格

#: そのアニメ定義に現れる **最大のコマ待ち時間**（ミリ秒）。判定式⑴の上限の土台。
#: emo2 の `animation1400` は待ち 0 → 150 → 22 なので 150。**emo2 固有**。
FRAME_INTERVAL_MAX_WAIT_MS = 150.0

#: そのアニメ定義の **サイクル全長**（ミリ秒）＝全コマの待ち時間の和。
#: 判定窓の条件 2（発火からどれだけ離れた適用までをサイクル内とみなすか）に使う。
#: **上限ではない**——ここを上限に使ったのが是正前の誤りである。**emo2 固有**。
FRAME_INTERVAL_CYCLE_SPAN_MS = 172.0

#: 上の 2 値の出どころ（アニメ定義のコマ待ち列）。読み手が再導出できるように併記する。
#: 和 0+150+22 = 172 が CYCLE_SPAN、最大 150 が MAX_WAIT である。**emo2 固有**。
FRAME_INTERVAL_ANIMATION_WAITS_MS = (0.0, 150.0, 22.0)

#: 最大コマ待ちからの許容率。判定は p95 <= 最大コマ待ち x (1 + 許容率)（要件 4.2⑴）。
FRAME_INTERVAL_TOLERANCE = 0.15

#: コマ適用間隔の系列の分け方（design.md「較正値台帳」FRAME_INTERVAL_WINDOW）。
#: 同時刻に別対象へ適用が走ると、混ぜた列の差分は「間隔」ではなくなる（重畳による
#: 偽陽性・偽陰性）。ゆえに `target_id` と `surface_id` の組ごとに列を分け、
#: 各列の中で連続する適用の時刻差だけを間隔として数える。
FRAME_INTERVAL_SERIES_KEY = ("target_id", "surface_id")

#: 窓 C の条件 4 に使う、推定活性アニメ本数の上限。
#: 【なぜ要るか】系列の鍵は (target_id, surface_id) であって **アニメ単位ではない**。
#: 同じ鍵の上で 2 本のアニメが同時に走ると、両者のコマ適用が 1 本の列に混ざり、
#: 隣り合う適用の差は **どちらのアニメのコマ間隔でもなくなる**。混ざり方の位相しだいで
#: 偽の不合格にも **偽の合格** にも倒れる:
#:   * 遅いアニメのコマがサイクルの外に落ちる位相 → 長い空きが間隔として残り偽の不合格
#:   * 遅いアニメのコマがサイクルの内側へ落ちる位相 → 長い間隔が短い間隔 2 本へ割られ、
#:     **上限の 4 倍で動いているアニメが判定の窓から丸ごと消えて合格に化ける**
#: 後者は「速い系列だけが残って合格」という、本 spec が二度踏んだ形そのものである
#: （fixture P13 がその位相を固定している。P12 は前者）。
#: ゆえに、区間の始め a で推定活性本数がこの値を超える間隔は判定に使わない（b の本数は
#: 条件 3 により a 以下＝(a, b] には停止しか無いので、b を見る必要は無い）。
#:
#: 【数える範囲＝判定対象系列に対応する scope のアニメだけ（0.3.2 の是正）】
#: 活性本数は **系列ごと**（FRAME_INTERVAL_SERIES_SCOPE がその系列に結び付けた scope）に
#: 数える。全 scope をまたいで 1 つの集合を作ってはならない。
#: 理由は上の「なぜ要るか」がそのまま裏返しになる——条件 4 が要るのは
#: **同一の系列鍵に 2 本のアニメが乗ると隣り合う差がどちらの間隔でもなくなる** からであって、
#: 別 scope のアニメは **別の系列鍵**（別の target_id）へコマを出す。ケロが動いていることは、
#: キャラのコマ送りが健全かどうかについて何も語らない。
#: 全 scope で数えると「別のアニメがこの系列を汚している」と「マシンが忙しい」が混ざるが、
#: 判定式⑴が測っているのは後者ではない。
#: 【混ぜると何が起きたか（実測）】0.3.1 は全 scope で数えていた。長時間 release で
#: 42 本の間隔が落ち（309 → 267 本）、**その 42 本は 1 本残らず「キャラ 1 本＋ケロ 1 本」**
#: であって、キャラの 2 本重なりは 1 件も無かった。しかも落ちた 42 本のうち 1 本は
#: 上限超過（173.997ms）で、上限超過が 9 → 8 件へ減っていた＝**判定式⑴が探している当の
#: 証跡を消していた**。短時間 release では、上限超過だった 5 本の区間にケロの発火・停止を
#: 挟むだけで p95 が 178.615 → 161.928ms へ落ち、⑴ が不合格から **合格へ反転** する
#: （fixture P14 がこの形を固定している）。安全側に倒れる見張りではなく偽合格の経路だった。
#: 【この見張りの届く範囲】活性本数は発火・停止 info! の収支からの **間接推定** なので、
#: 2 本目のアニメが発火の記録を出していなければ数えられない（fixture P12 がその形）。
#: 【落とす方向は一方通行】条件 4 は間隔を **減らす** ことしかしない。ゆえに走行の相が
#: 変わって落ちる本数が増えれば、系列は FRAME_INTERVAL_MIN_SAMPLES を割って
#: **判定不能** へ倒れる（合格ではない）。
#: ただし「減るだけ」は「安全側」を意味しない——落ちた中に上限超過が入っていれば、
#: 残った間隔の p95 は下がる。それが 0.3.2 で塞いだ経路そのものである。
#: 同一 scope・同一鍵の重畳では落とすのが正しい（その差はどちらのコマ間隔でもない）が、
#: 遅い区間だけを覆う重畳なら証跡は同じように消える。この窓が測れる範囲の限界である。
FRAME_INTERVAL_IDLE_MAX_ACTIVE = 1

#: 測定窓の定義（task 3.2 の裁定で確定）。本スクリプトは 2 つの窓を集計して並べて出す：
#:   窓 A: 起動過渡（WARMUP_EXCLUDE_SEC）を除いただけの窓。参考表示にのみ使う
#:   窓 C: 発火起点の窓。**判定式⑴が使うのはこちら**
#:
#: 窓 C の定義（判定対象の系列の、連続する 2 回の適用時刻 a < b について）:
#:   1. その系列に対応する scope（FRAME_INTERVAL_SERIES_SCOPE）の「loop 抽選発火」
#:      （J_SERIKO_FIRE_MESSAGE）のうち、a 以前で最も新しいものの時刻を f とする。
#:      f が存在しない系列・時刻は対象外
#:   2. a - f <= FRAME_INTERVAL_CYCLE_SPAN_MS（＝サイクルの内側にある適用だけを起点にする）
#:   3. 区間 (a, b] に新しい「loop 抽選発火」が無い（サイクルとサイクルの間の空白を落とす）
#:   4. a で、**その系列に対応する scope の**（＝条件 1 と同じ scope の）推定活性アニメ本数が
#:      FRAME_INTERVAL_IDLE_MAX_ACTIVE 以下（b の本数は条件 3 により a 以下＝(a, b] には停止しか無い）
#:      （＝同じ鍵に 2 本のアニメが混ざった区間を落とす。別 scope のアニメは数えない）
#:   5. a で、条件 4 と同じ推定活性アニメ本数が 1 以上
#:      （＝a の時点でアニメが既に止まっている間隔を落とす）
#:
#: 条件 3 が「まばたきは数秒に 1 回しか起きない」という **正常な空白** を落とし、
#: 条件 2 が発火と無関係な適用（会話で別の絵に切り替わる等）を落とす。
#: 条件 4 が「隣り合う差がどちらのアニメの間隔でもない」区間を落とす（上の
#: FRAME_INTERVAL_IDLE_MAX_ACTIVE の但し書き）。条件 5 は、アニメが止まった後の空白を落とす
#: ——bind がアニメを途中で止めた所や、末尾残留で 1 巡を終えた最後のコマから、トークの bind が
#: 次にコマを適用するまでの数秒は、条件 2・3 を通ってしまう（発火から 172ms 以内に始まり、
#: 区間に次の発火が無い）。トークと重なる走りではこの空白が判定窓の 5% を超え、p95 が
#: 数百 ms に跳ぶ（コマの遅れではない）。終わりのコマ b ではなく
#: 始めの a で見るので、停止ログが最後のコマの適用より先に出ても最後の間隔は落ちない。
#: 条件 4 が **同じ scope しか数えない** のは、
#: 別 scope のアニメは別の系列鍵へコマを出すからである（0.3.2 の是正。全 scope で数えて
#: いた 0.3.1 は、ケロが動いているだけでキャラの間隔を落としていた）。
#: **停止ログ（J_SERIKO_STOP_MESSAGES）は窓の終端に使わない**——停止は最後のコマの適用より
#: 先に出ることがあり、終端に使うと最後のコマが毎回落ちる（3.2 で実測確認）。
#: ただし停止ログは条件 4 の活性本数の収支には使う（終端に使うのとは別の話である）。
FRAME_INTERVAL_WINDOW = (
    "窓 C（発火起点）: 「loop 抽選発火」時刻 f を起点に、a - f <= "
    "FRAME_INTERVAL_CYCLE_SPAN_MS かつ区間 (a, b] に次の発火を含まず、"
    "さらに a で **同じ scope の** 推定活性アニメ本数が "
    "FRAME_INTERVAL_IDLE_MAX_ACTIVE 以下かつ 1 以上の間隔だけを判定に使う"
    "（別 scope のアニメは数えない。0 本＝アニメが止まった後の空白は落とす）。"
    "停止ログは終端に使わない（最後のコマの適用より先に出るため。活性本数の収支には使う）。"
    "窓 A（起動過渡のみ除外）は参考表示にとどめる"
)

#: 系列（target_id x surface_id）と seriko の発火ログの scope の対応。**emo2 固有**。
#: 発火ログはベースサーフェス ID を持たないため、系列と発火をつなぐのはこの表だけである。
#: 実測（3.1 のベースライン）: scope="0" がキャラ（TargetId(0) / surface_id=1000）、
#: scope="1" がケロ（TargetId(2)）。**ケロは表に入れない**——ケロのアニメ ID は複数のベース
#: サーフェスで同じ 0 であり、待ち時間もベースごとに違い（2100 は 40/80・2110 は 160）、
#: さらに 1 サイクルの中でベースサーフェスが変わる。系列が 1 つのアニメ定義と対応しないので
#: この窓では判定できない（3.2 の裁定・ログの情報量の限界であって窓の失敗ではない）。
#: 表に無い系列は起点 f を持てないので窓 C の間隔が 0 本になる。
FRAME_INTERVAL_SERIES_SCOPE: tuple[tuple[tuple[str, str], str], ...] = (
    (("TargetId(0)", "1000"), "0"),
)

#: 判定式⑴が使う窓（要件 4.2⑴・design.md 較正値台帳）。
FRAME_INTERVAL_JUDGE_WINDOW = "窓 C（起動過渡を除外し、さらに発火起点でサイクルの内側へ絞った窓）"

#: 判定式⑴の判定粒度（design.md 較正値台帳・合格判定式⑴）。target_id へ畳んだ 1 本の p95で
#: 判定してはならない——遅い系列がまるごと速い系列の 5% の裾へ吸収されるため。
FRAME_INTERVAL_JUDGE_GRANULARITY = (
    "系列ごと（target_id x surface_id）に判定し、1 系列でも上限超過なら不合格。"
    "同一 target の系列をまとめた p95 は参考表示にとどめる"
    "（速い系列の 5% 裾に遅い系列が丸ごと吸収されるため）"
)

#: 判定式⑴の対象系列を明示指定する一覧（(target_id, surface_id) の並び）。**空にはできない**
#: （下の assert が起動の時点で止める）。
#: 【task 3.2 の裁定で確定】emo2 の実走で判定に耐える系列は **キャラの 1 本だけ** である。
#: ケロ（TargetId(2)）は上の FRAME_INTERVAL_SERIES_SCOPE の注記の理由で判定できず、
#: バルーン（TargetId(1)/TargetId(3)）はアニメのコマ送りではない散発的な書き換えである。
#: **指定は all-or-nothing**——漏れた系列は黙って除外され合格を止めない。走行に現れる
#: 「判定に耐える系列」を完全に列挙すること（漏らすと鈍化が無言で通る）。
FRAME_INTERVAL_JUDGED_SERIES: tuple[tuple[str, str], ...] = (
    ("TargetId(0)", "1000"),
)
assert FRAME_INTERVAL_JUDGED_SERIES, "FRAME_INTERVAL_JUDGED_SERIES must not be empty"

#: 判定に足る間隔の本数の下限。
#: 明示指定の系列は、これ未満でも **不合格は返す**（確定的な違反を本数不足に埋もれさせない）が、
#:   **合格は返さない**（薄い観測を合格として売らない）。3.2 の実測では dev short の判定対象が
#:   22 本まで減る（遅くなるほど条件 2 で 2 コマ目以降が窓から外れるため）ので、
#:   30 のままだと本当は不合格の走行を不合格と言えなくなる。ゆえに 20 へ下げた。
FRAME_INTERVAL_MIN_SAMPLES = 20

#: 判定窓で消えた系列の注記（窓 A の p95）が使う物差し。平均間隔が「最大コマ待ち x この倍率」を
#: 超える系列は、アニメのコマ送りではなく散発的な適用（バルーンの書き換え等）と読める。合否には使わない。
FRAME_INTERVAL_MAX_MEAN_FACTOR = 10.0

# --- 判定対象から外した系列を合格に読み替えない規則（D7）----------------------
#
# 判定窓で間隔が 1 本も残らなかった系列は、間隔の表に鍵が立たず、誰にも数えられないまま
# 「残った速い系列が上限内＝合格」に化ける。`vanished_series()` が perf レコードから数え直して
# 除外へ差し戻す。ただし **明示指定した系列自身が測れていない場合は合格を返さない**:
#   (a) 定常状態の perf 行を 1 本も出していない（指定の空振り）
#   (b) 定常状態には現れるが、判定窓に間隔を 1 本も残していない
#   (c) 間隔が MIN_SAMPLES に満たない（不合格なら不合格を返し、上限内でも合格は返さない）
FRAME_INTERVAL_EXCLUSION_BLOCKS_PASS = (
    "明示指定した系列自身を測れていないとき（定常状態に perf 行が 1 本も無い／"
    "判定窓に間隔が 1 本も残らない／間隔が FRAME_INTERVAL_MIN_SAMPLES に満たない）は"
    "合格を返さない（不合格は優先する）。それ以外の系列を判定対象から外すのは意図した"
    "対象外であり、合格を止めない。"
)

#: 判定式⑴の比較と表示を丸める桁数（ミリ秒の小数点以下）。
#: 【なぜ要るか】上限は FRAME_INTERVAL_MAX_WAIT_MS x (1 + FRAME_INTERVAL_TOLERANCE) という
#: 浮動小数点の積である。積が 2 進で割り切れない較正値の組では、表示上ちょうど上限の走行が
#: 「p95 X ms > 上限 X ms（超過）」という、表示と判定の食い違う根拠を出す
#: （是正前の 172.0 x 1.15 = 197.79999999999998 が実際にその形だった。現在の
#:  150.0 x 1.15 = 172.5 はたまたま 2 進で厳密だが、較正値を変えれば再び崩れる）。
#: 実測 p95 の側にも同じ危険がある。run.log の時刻はマイクロ秒分解能なので、間隔として
#: 意味を持つ桁は 0.001ms までである。ゆえに実測 p95 と上限の **双方** をこの桁へ丸めてから
#: 比べ、同じ桁で表示する。丸めが動かすのは 0.0005ms 未満の差だけであり、
#: 判定の意味（⑴は ≦）は変えない。
FRAME_INTERVAL_COMPARE_DECIMALS = 3

# --- 定常状態の開始境界 -------------------------------------------------------

#: 起動過渡（初回確保・ウォームアップ）として集計から外す秒数。
#: 最初の perf 行の時刻を 0 秒として数える。
#: task 3.2 のベースライン（3 走行）で 60 秒とも起動過渡が落ちていることを確認し据え置いた。
WARMUP_EXCLUDE_SEC = 60.0

#: 判定モード限定: 定常状態がこの回数未満の適用しか含まなければ判定式⑵⑶を判定不能にする。
#: 【由来】定常状態が空だと⑵（catch-up 0 件）と⑶（確保 0 件）は「観測が無いから 0」で
#: 恒真になり、沈黙が合格として読まれる（2.2→2.3 申し送り）。空だけでなく、実質的に空と
#: 変わらない薄さも同じ穴なので、下限を明示の較正値として置く。
VERDICT_MIN_STEADY_APPLIES = 30

#: 判定モード限定: 定常状態の時間幅の下限（秒）。上と同じ理由。
VERDICT_MIN_STEADY_SEC = 60.0

# --- CPU（要件 4.2⑷ / 5.1） --------------------------------------------------

#: release ビルドのアイドル CPU 上限（1 コア換算パーセント）。
#: 議題 2 裁定（同一ゴーストを表示中の SSP 実測 2.2〜2.8% の同等圏）。
#: 判定は「< 3.0%」の **狭義** の比較である（要件 4.4 の文言が「3% 未満」であるため）。
#: 【2026-08-22 裁定】この 3.0% は **CPU の絶対値** である。画素数や描画方式の差で
#: 正規化した目標は置かない（要件 5.1・5.2: SSP は GDI 描画・areka は D2D 描画であり、
#: 描画方式が違うことは areka が負けてよい理由にならない）。下の SSP 参考値と比べる際も、
#: 参考値の側を割り引いたり掛け増したりしない。
IDLE_CPU_MAX_RELEASE_PCT = 3.0

#: SSP 側の参考値（2026-08-15 実測・同一ゴーストを同一手順で表示）。**合否には使わない**。
#: 要件 5.2 は「SSP の描画方式を調査の対象にせず、目標の根拠にも使わない」と決めており、
#: ここに置くのは「同じ手順で測るとこうだった」という記録のためだけである。
#: 判定式は 1 つもこの値を読まない（読んでいないことは判定式の calibration 一覧で分かる）。
SSP_REFERENCE_IDLE_PCT = 3.05
SSP_REFERENCE_TALK_PEAK_PCT = 4.64
SSP_REFERENCE_MEASURED_ON = "2026-08-15"
SSP_REFERENCE_USE = "参考値・合否に不使用（要件 5.2・再採取は本 spec の要件ではない）"

#: 判定式⑷の前半が閾値と比べる統計量。定常状態（ウォームアップ除外後）の平均を使う。
#: 【なぜ平均か】要件 4.4 の較正の出所である SSP 実測 2.2〜2.8% は「定常値」として採られており、
#: 分位点ではない。同じ土俵に載せるため平均を判定に使い、p50/p95/最大は根拠として併記する。
IDLE_CPU_STATISTIC = "定常状態（ウォームアップ除外後）の平均（1 コア換算 %）"

#: 判定式⑷の前半に必要な CPU 採取点の下限（定常状態内）。これ未満なら判定不能。
VERDICT_MIN_CPU_SAMPLES = 5

#: 判定式⑷の後半「20 分超で単調上昇しない」が成立を主張できる走行長（秒）。
#: 定常状態の CPU 時系列の時間幅がこれ未満の走行では、後半は **適用外** として扱い、
#: 終了コードに寄与させない（design.md Flow 1: 長時間水準はベースラインと最終判定の 2 回のみ・
#: 中間の是正ループは短時間水準。task 7.1 は短時間水準で⑴〜⑶を判定する）。
#: ただし run-meta.txt の profile が long の走行でこれに届かない場合は、途中で切れた長時間走行と
#: みなして **判定不能** にする（短いのに「長時間の性質を確かめた」と読ませないため）。
LONG_RUN_MIN_SPAN_SEC = 1200.0

#: profile=hour（60 分の走り）の定常の時間幅の下限（秒）。60 分の走りの定常は約 3,540 秒で、
#: long の下限 1,200 秒と実測 1,438.7 秒の差と同じ約 240 秒の余裕を置く。
HOUR_RUN_MIN_SPAN_SEC = 3300.0

#: 途中で切れた長時間の走りを判定不能にする水準と、その定常の時間幅の下限（秒）。
PROFILE_MIN_SPAN_SEC = {"long": LONG_RUN_MIN_SPAN_SEC, "hour": HOUR_RUN_MIN_SPAN_SEC}
PROFILE_MIN_SPAN_NAME = {"long": "LONG_RUN_MIN_SPAN_SEC", "hour": "HOUR_RUN_MIN_SPAN_SEC"}

#: run-meta.txt の profile が取れる値（これ以外は判定モードが判定不能で拒む）。
KNOWN_PROFILES = ("short", "long", "hour")

#: CPU 時系列の想定刻み（秒）。`invoke-perf-run.ps1` の CPU_SAMPLE_INTERVAL_SEC と対。
#: 【重要】ランナーは次回時刻を絶対時刻で積み上げるためドリフトしないが、マシンが詰まって
#: 刻みを飛ばした場合は印を残さずに欠測する。ゆえに本スクリプトは刻みを均等と仮定せず、
#: 行ごとの timestamp の差から実際の間隔を出す。この値は「欠測らしさ」の報告にのみ使う。
CPU_SAMPLE_INTERVAL_EXPECTED_SEC = 15.0

#: 実測間隔がこの倍率を超えたら「刻みを飛ばした疑い」として件数を報告する。
CPU_SAMPLE_GAP_FACTOR = 1.5

#: 収束判定（要件 5.1・5.3）。時系列を等分する窓の数。
CONVERGENCE_WINDOW_COUNT = 4

#: 収束判定: 後半窓の回帰傾きの上限（パーセント毎分）。recompose-budget の task 7.2（長時間水準の最終判定）で確定した値。
CONVERGENCE_SLOPE_MAX_PCT_PER_MIN = 0.05

#: 収束判定: 末尾窓平均 − 中間窓平均 の上限（パーセント）。recompose-budget の task 7.2（長時間水準の最終判定）で確定した値。
CONVERGENCE_WINDOW_DIFF_MAX_PCT = 0.3

#: 収束判定: 窓の切り方。**採取点の個数**で等分する（時間で等分しない）。
#: 刻みを飛ばした欠測があっても窓ごとの点数が偏らない。集計モードの窓別平均と同一の切り方。
CONVERGENCE_WINDOW_SPLIT = "定常状態の採取点を個数で等分（時間等分ではない）"

#: 収束判定: 回帰傾きを取る窓の範囲（1 始まり）。「後半窓」＝後ろ半分の窓。
CONVERGENCE_SLOPE_WINDOW_FROM = CONVERGENCE_WINDOW_COUNT // 2 + 1

#: 収束判定: 「中間窓」の番号（1 始まり）。末尾窓との間に十分な時間差を取るため後ろ半分の直前を採る。
CONVERGENCE_MIDDLE_WINDOW_INDEX = CONVERGENCE_WINDOW_COUNT // 2

#: 収束判定: 傾きの求め方。
CONVERGENCE_SLOPE_METHOD = "最小二乗（x=経過分・y=1 コア換算 %）"

#: 収束判定: 1 窓あたりに必要な採取点の下限。全体でこれ x 窓数に満たなければ収束判定は判定不能。
CONVERGENCE_MIN_SAMPLES_PER_WINDOW = 3

# --- 分位点の求め方 -----------------------------------------------------------

#: p50/p95 の定義。nearest-rank（昇順に並べ、ceil(q * n) 番目の値をそのまま採る）。
#: 補間しないので、同じ入力からは必ず同じ値が出る（道具の再現性）。
PERCENTILE_METHOD = "nearest-rank（補間なし・ceil(q*n) 番目）"

# --- ログの文言（J_*）--------------------------------------------------------

#: perf サマリ行の固定文言（`presenter/timing.rs` の `perf(apply_show)` の `debug!`）。
J_PERF_LINE_MESSAGE = "perf(apply_show): 段階別計時"

#: 表示成立点の行の固定文言（`presenter/show.rs` の `apply(ShowSurface)` の `info!`/`debug!`）。
#: 水準は、最初の表示と状態の替わりが INFO・コマ送りだけの適用が DEBUG。
#: 性能の走行は `areka_emo_present=debug`（invoke-perf-run.ps1・invoke-followup-checks.ps1）で全部拾う。
J_SHOW_LINE_MESSAGE = "apply(ShowSurface): 表示・マスクを更新"

#: 進行境界スキップ（catch-up）の実文言。
#: `ticker.rs` の dispatcher・kanade の `info!` が前者、`loop_ticker` の `info!` が後者。
#: 【重要な落とし穴】後者は前者を部分文字列として **含む**。素朴に「含む行を数える」と
#: loop_ticker の 1 行が両方に数えられて二重計上になる。ゆえに必ず長いほうから先に判定する。
J_CATCHUP_LOOP_MESSAGE = "loop ticker catch-up: skipped multiple boundaries, firing once"
J_CATCHUP_TICKER_MESSAGE = "ticker catch-up: skipped multiple boundaries, firing once"

#: seriko のループ発火・停止 info!（`areka-seriko/src/looper.rs`）。
#: 活性アニメ本数の直接ログは無いため、この収支から推定する（design.md「収束判定」）。
J_SERIKO_FIRE_MESSAGE = "seriko: loop 抽選発火"
J_SERIKO_STOP_MESSAGES = (
    "seriko: loop 末尾残留",  # looper.rs 最終コマ保持・再抽選対象へ
    "seriko: loop 停止",  # looper.rs 負 surface でベース復帰
    "seriko: loop bind から外れた ID の再生を停止",  # looper.rs 再生の停止（bind 外れ）
)

#: catch-up の発行元 3 系統（`ticker.rs` の `lane = "…"`・古い記録は `target = "…"`）。
#: 【dispatcher と kanade は文言で分けられない】どちらも同じ短いほうの文言を出すので、
#: 分けられるのは lane の値だけである（要件 2.9 が「系統別に数える」と言う以上、
#: 文言で数える実装はこの 2 系統を 1 つに潰す＝要求を満たさない）。
J_CATCHUP_TARGETS = ("dispatcher", "kanade", "loop_ticker")

#: 【lane はフィールドである】`tracing::info!(lane = "dispatcher", "…")` は行末に
#: `lane="dispatcher"` の形で出る。audit-ghost-catalog（#53）より前の ticker.rs は同じ欄を
#: `target = "…"` と綴っていた（メタデータの `target:` ではない）ので、記録済みの走行ログは
#: `target="…"` を持つ。lane を先に読み、無ければ target を読む。実測の逐語（45 秒の実走ログ・旧綴り）:
#:   …Z  INFO actor{actor=loop-ticker}: areka_ghost::ticker: loop ticker catch-up:
#:   skipped multiple boundaries, firing once target="loop_ticker"（値は引用符付き・`unquote_field` で落とす）
J_CATCHUP_TARGET_FIELDS = ("lane", "target")

#: 【任意種】以下の 3 種は「有れば読む」行である。**必要ログ種ではない**——
#: 1 本も無い走行でも判定は成立しなければならない（`J_REQUIRED_LOG_KINDS` は不変）。
#: tick・thread・process は既定 OFF の観測で、発話の印は既定の RUST_LOG でも出る。採り方次第で 1 本も出ない走行がある（design.md C14・C15）。

#: フレーム駆動の 1 秒窓（wintf・target `wintf::tick`・design.md C15）。
#: 行の時刻は **窓が閉じた時刻** であり、窓が覆う区間は `[時刻 − t_ms, 時刻]` である。
J_TICK_LINE_MESSAGE = "[tick] kind=window"
#: フィールドを切り出す位置。この文字列より後ろを `parse_fields` に渡す。
J_TICK_FIELD_PREFIX = "[tick] "
#: `[tick] kind=window` に載るフィールド（design.md C15 の順・末尾 13 本が相別 µs）。
J_TICK_WINDOW_FIELDS = (
    "kind", "frame", "t_ms", "ticks", "skipped", "heartbeat",
    "wall_us", "max_us", "ui_cpu_us",
    "input_us", "update_us", "prelayout_us", "layout_us", "postlayout_us",
    "uisetup_us", "graphicssetup_us", "draw_us", "prerendersurface_us",
    "rendersurface_us", "composition_us", "commitcomposition_us", "framefinalize_us",
)

#: スレッド別・プロセス全体の CPU 報告（areka・target `areka::perf`・design.md C14）。
J_PERF_THREAD_MESSAGE = "perf(thread): スレッド別 CPU"
J_PERF_PROCESS_MESSAGE = "perf(process): プロセス CPU"

#: 発話（talk）区間の印。開始と終了で挟まれた区間の CPU 採取点が「発話中の頂」になる
#: （要件 5.4・合否には載せない）。`areka-kanade/src/schedule/` の info! の `event = "…"` の値（`target: "kanade"` は target 位置に出る）。
J_TALK_EVENT_FIELD = "event"
J_TALK_START_EVENTS = (
    "boot_talk",  # schedule/boot.rs
    "steady_talk", "steady_talk_replace",  # schedule/steady.rs
    "sstp_send_started", "sstp_notify_talk",  # schedule/sstp.rs
    "choice_script_started",  # schedule/steady_choice_script.rs
    "close_talk_start",  # schedule/close.rs
    "change_talk_start", "change_yielded_talk_start",  # schedule/change.rs
)
J_TALK_END_EVENTS = (
    "steady_talk_done", "steady_talk_done_close",  # schedule/steady.rs
    "boot_talk_done",  # schedule/boot.rs
    "close_talk_done_quit",  # schedule/close.rs
    "change_talk_done_unload", "change_cancelled", "change_pending_consumed",  # schedule/change.rs
    "talk_done_quit", "talk_done_break_quit", "talk_done_interrupted_as_non_quit",  # schedule/mod.rs
)

#: 任意種の一覧（レポート [4] に「有る／無い」を必ず出す。無いことは欠落ではない）。
J_OPTIONAL_LOG_KINDS = (
    "フレーム駆動の窓 [tick] kind=window",
    "スレッド別 CPU perf(thread)",
    "プロセス CPU perf(process)",
    "発話区間の印 event=",
)

#: 【要件 2.12 の関門】1 行の中に同じフィールド名を 2 度出さないこと。`parse_fields` は
#: 後勝ちで上書きするので、名前が重なった行は先に書いた値が黙って消える（数値が 1 つ
#: 静かに入れ替わっても、どのテストも赤にならない種類の壊れ方である）。
#: ここに置いた逐語サンプルを `--selftest` が毎回読み直し、名前の重複が無いことを確かめる。
#: 【出所】`[tick]` は 45 秒の実走ログからの逐語。catch-up は同じ実走ログの逐語の欄名を今の
#: `lane=` へ替えたもの。`perf(apply_show)` は今の `presenter/timing.rs` の `debug!` の欄の順。
#: `perf(thread)` / `perf(process)` は design.md C14 の行契約からの逐語。
J_LINE_VOCABULARY_SAMPLES = (
    (
        "perf(apply_show)",
        '2026-08-14T04:17:25.043998Z DEBUG actor{actor="emo-text"}: '
        "areka_emo_present::presenter::timing: perf(apply_show): 段階別計時 "
        "target_id=TargetId(0) surface_id=1000 cache_hit=false t_cache_us=83 "
        "t_compose_us=0 t_mask_us=0 t_upload_us=40 t_total_us=120 "
        "alloc_compose_dst=0 alloc_mask=0 key_hash=0x9f3a2b1c4d5e6f70 frame=12",
    ),
    (
        "catch-up（lane フィールド・古い記録は target）",
        "2026-08-22T19:18:27.526356Z  INFO actor{actor=loop-ticker}: areka_ghost::ticker: "
        'loop ticker catch-up: skipped multiple boundaries, firing once lane="loop_ticker"',
    ),
    (
        "[tick] kind=window（0.4.0 の任意種）",
        "2026-08-22T19:18:18.470014Z DEBUG actor{actor=emo-text}: wintf::tick: "
        "[tick] kind=window frame=38 t_ms=1006 ticks=38 skipped=0 heartbeat=0 "
        "wall_us=1210594 max_us=680880 ui_cpu_us=1046875 input_us=33445 update_us=15447 "
        "prelayout_us=122169 layout_us=23679 postlayout_us=24679 uisetup_us=41068 "
        "graphicssetup_us=18288 draw_us=40755 prerendersurface_us=6711 rendersurface_us=1581 "
        "composition_us=4315 commitcomposition_us=569 framefinalize_us=874920",
    ),
    (
        "perf(thread)（0.4.0 の任意種）",
        "2026-08-22T19:18:18.470014Z  INFO areka::perf: perf(thread): スレッド別 CPU "
        "snap=1 t_s=5 tid=19224 name=main role=ui cpu_us=3343750 kernel_us=312500 "
        "user_us=3031250",
    ),
    (
        "perf(process)（0.4.0 の任意種）",
        "2026-08-22T19:18:18.470014Z  INFO areka::perf: perf(process): プロセス CPU "
        "snap=1 t_s=5 wall_ms=5001 cpu_us=4546875 kernel_us=781250 user_us=3765625 "
        "threads=14",
    ),
)

# --- §9 追補（catch-up の系統別・要件 2.9）------------------------------------

#: 各発生の「直前 N 秒の表示成立点数」を数える窓（秒）。発話再生中かどうかの代理である
#: （発話中はコマ適用が詰まるので、直前 10 秒の成立点数が跳ね上がる）。
CATCHUP_SHOW_WINDOW_SEC = 10.0

#: 仮説「フレーム駆動の負荷が起床を遅らせる」を 成立 と書く比の下限。
#: catch-up を覆った `[tick]` 窓の wall_us 平均 ÷ 全窓の wall_us 平均がこれ以上なら 成立。
#: 【暫定値】1.5 は「半分以上重い窓に偏っている」を成立の目安に採ったもので、実測で
#: 見直しうる（要件 5.8: 見直したら根拠をここへ書く）。合否には一切関与しない。
CATCHUP_TICK_LOAD_RATIO_MIN = 1.5

#: `t_ms` を読めなかった `[tick]` 窓を「その時刻を覆っている」と見なす上限（秒）。
#: 窓幅が分からないまま覆っていると言い切らないための歯止め。
CATCHUP_TICK_MATCH_MAX_SEC = 2.0

#: §9 追補の表に出す行数の上限（超えた分は件数だけ書く）。25 分走行でレポートが
#: 読めない長さにならないようにするための表示上の都合であり、集計は全件から出す。
CATCHUP_DETAIL_MAX_ROWS = 200

# --- --emit-metrics（C10 が読む主要指標）---------------------------------------

#: 値を出せないときに書く語。**0 とは違う**（0 は「数えて 0 だった」である）。
METRIC_UNAVAILABLE = "-"

#: 指標の桁。同じ入力からは同じ文面が出ること（要件 2.10）。
METRIC_PCT_DECIMALS = 2
METRIC_RATIO_DECIMALS = 3

#: 必要ログ種の一覧（欠けたら部分集計を出さずに exit 2・要件 2.5）。
#: `run.stderr.log` は必要ログ種では **ない**。標準出力と標準エラーは同一ファイルへ流せない
#: ためランナーが別ファイルへ分けているだけであり、欠落扱いにしてはならない。
J_REQUIRED_LOG_KINDS = (
    ("perf サマリ行", J_PERF_LINE_MESSAGE),
    ("表示成立点の行", J_SHOW_LINE_MESSAGE),
)

#: CPU 時系列 CSV のヘッダ（`invoke-perf-run.ps1` の CSV_HEADER と対）。
J_CPU_CSV_HEADER = ("timestamp", "cpu_percent_1core")

#: perf サマリ行に必ず載るフィールド（design.md「perf サマリ行スキーマ」の 11 個）。
#: 1 つでも欠けた行があれば部分集計を出さずに exit 2（要件 2.5）。
#: 【task 3.1 の是正】`t_resample_us`・`alloc_resample_dst`・`alloc_xmap` はリサンプル
#: 処理そのものの撤去に伴い emitter が出さなくなった（要件 3.3/3.4）。旧スキーマ
#: （この 3 つを含む 14 フィールド）の fixture 行は、この 2 タプルに名前が無ければ
#: 単なる余剰フィールドとして無害に読み飛ばされる。
J_PERF_STAGE_FIELDS = (
    "t_cache_us",
    "t_compose_us",
    "t_mask_us",
    "t_upload_us",
    "t_total_us",
)
J_PERF_ALLOC_FIELDS = (
    "alloc_compose_dst",
    "alloc_mask",
)
J_PERF_IDENT_FIELDS = ("target_id", "surface_id", "cache_hit", "key_hash")
J_PERF_REQUIRED_FIELDS = J_PERF_IDENT_FIELDS + J_PERF_STAGE_FIELDS + J_PERF_ALLOC_FIELDS

#: マシン条件に必ず載せる DPI 構成の出どころ（2.1→2.2 申し送り 2）。
#: run-meta.txt に DPI は無い。run.log の起動時ログ（`areka_placement`）と表示成立点の行
#: から拾う。合成コストは DPI に比例し、ベースラインは 2 モニタ混在 DPI で採取されるため、
#: DPI を書かないレポートは再現できない。
J_DPI_BOOT_FIELDS = (
    "primary_dpi",
    "shell_author_dpi",
    "balloon_author_dpi",
    "k_shell",
    "k_balloon",
)
J_DPI_SHOW_FIELDS = (
    "author_dpi",
    "window_dpi",
    "k",
    "k_ratio",
    "native_w",
    "native_h",
    "scaled_w",
    "scaled_h",
)

# =============================================================================
# 終了コードと失敗の伝え方
# =============================================================================

EXIT_OK = 0
EXIT_FAIL = 1  # 合否判定モード専用。集計モードは返さない
EXIT_INCONCLUSIVE = 2
EXIT_BAD_INPUT = 3


class JudgeError(Exception):
    """理由と終了コードを必ず持つ失敗（黙って落ちる経路を作らない）。"""

    def __init__(self, code: int, message: str, details: list[str] | None = None):
        super().__init__(message)
        self.code = code
        self.message = message
        self.details = details or []


def inconclusive(message: str, details: list[str] | None = None) -> JudgeError:
    """判定不能（必要ログ種の欠落・段フィールドの欠落・観測ゼロ）。"""
    return JudgeError(EXIT_INCONCLUSIVE, message, details)


def bad_input(message: str, details: list[str] | None = None) -> JudgeError:
    """引数不正・ファイル読取不能。"""
    return JudgeError(EXIT_BAD_INPUT, message, details)


# =============================================================================
# ログ行の解析は道具に依らない読み方の兄弟モジュール perf_lines にある。
# `parse_fields` ほかは同じ名前で読み込むので、名前で指す注記はずれない。
# =============================================================================


# =============================================================================
# perf サマリ行
# =============================================================================


@dataclass
class PerfRecord:
    """perf サマリ行 1 本（＝表示 1 コマの適用 1 回）。"""

    line_no: int
    at: datetime
    target_id: str
    surface_id: str
    cache_hit: bool
    key_hash: str
    stages: dict[str, int]
    allocs: dict[str, int]

    @property
    def series_key(self) -> tuple[str, str]:
        return (self.target_id, self.surface_id)


@dataclass
class LogScan:
    """run.log を 1 度なめて集めたもの。"""

    perf: list[PerfRecord] = field(default_factory=list)
    show_count: int = 0
    #: 表示成立点の時刻（昇順・時刻を読めた行だけ）。§9 追補の「前表示差」「直前 N 秒の
    #: 成立点数」がここから出る。`show_count` は時刻を読めない行も数えるので一致しない
    #: ことがある（数の意味が違うので、片方をもう片方から引き算しないこと）。
    show_times: list[datetime] = field(default_factory=list)
    first_at: datetime | None = None
    last_at: datetime | None = None
    catchup: list[tuple[datetime | None, str, str]] = field(default_factory=list)
    #: 【任意種】フレーム駆動の 1 秒窓（`[tick] kind=window`）。無くても判定は成立する。
    tick_windows: list[judge_perf_catchup.TickWindow] = field(default_factory=list)
    #: 【任意種】スレッド別・プロセス全体の CPU 報告の行数（中身は 0.4.0 では読まない——
    #: 読み口だけ開けておき、順位表を組むのは perf-rank.py の仕事である）。
    thread_report_lines: int = 0
    process_report_lines: int = 0
    #: 【任意種】発話区間の印。`(時刻, "start"|"end", event 名)`。
    talk_events: list[tuple[datetime, str, str]] = field(default_factory=list)
    seriko_events: list[tuple[datetime | None, str, str, str]] = field(default_factory=list)
    boot_dpi: dict[str, str] = field(default_factory=dict)
    show_dpi_variants: Counter = field(default_factory=Counter)

    def fire_times_by_scope(self) -> dict[str, list[datetime]]:
        """scope ごとの「loop 抽選発火」時刻（昇順）。判定窓（窓 C）の起点になる。

        停止（J_SERIKO_STOP_MESSAGES）は入れない——停止ログは最後のコマの適用より先に
        出ることがあり、窓の終端に使うと最後のコマが毎回落ちる（task 3.2 で実測確認）。
        """
        by_scope: dict[str, list[datetime]] = defaultdict(list)
        for at, kind, scope, _anim in self.seriko_events:
            if kind == "fire" and at is not None:
                by_scope[scope].append(at)
        for times in by_scope.values():
            times.sort()
        return by_scope


def _catchup_kind(line: str) -> str | None:
    """catch-up 行の種別。長いほう（loop）から順に見る（部分文字列の罠）。"""
    if J_CATCHUP_LOOP_MESSAGE in line:
        return "loop_ticker"
    if J_CATCHUP_TICKER_MESSAGE in line:
        return "ticker"
    return None


def _catchup_target(line: str) -> str:
    """catch-up 行の発行元（`lane=` フィールド・古い記録は `target=` の値）。

    3 系統を分けられるのはこの値だけである（dispatcher と kanade は文言が同一）。
    値は引用符付きで出るので落とす。フィールドが無い行は、語彙に無い値として
    そのまま名指しする——黙って既知の 3 系統のどれかへ寄せない（要件 2.11）。
    """
    fields = parse_fields(line)
    raw = next((fields[k] for k in J_CATCHUP_TARGET_FIELDS if k in fields), None)
    if raw is None:
        return "(lane 欄なし)"
    return unquote_field(raw)


def _parse_tick_window(line: str, at: datetime | None):
    """`[tick] kind=window` を 1 本読む。時刻を読めない行は捨てる（表に置けない）。

    値が読めないフィールドは `None` のままにする。**0 で埋めない**——0 は「数えて 0
    だった」であり、「読めなかった」とは違う（沈黙を観測として読ませない・D7）。
    """
    if at is None:
        return None
    fields = parse_fields(split_after_message(line, J_TICK_FIELD_PREFIX) or "")

    def number(name: str) -> int | None:
        raw = fields.get(name)
        if raw is None:
            return None
        try:
            return int(raw)
        except ValueError:
            return None

    t_ms = number("t_ms")
    return judge_perf_catchup.TickWindow(
        at=at,
        span_sec=(t_ms / 1000.0) if t_ms is not None else None,
        wall_us=number("wall_us"),
        max_us=number("max_us"),
        ticks=number("ticks"),
        skipped=number("skipped"),
    )


def _talk_kind(line: str) -> tuple[str, str] | None:
    """発話区間の印なら `(種別, event 名)` を返す。それ以外は None。

    `event="…"` を含む行だけを見て、値が語彙に載っているものだけを拾う。
    語彙に無い `event=` の行（別の用途の観測行）は素通りさせる。
    """
    if f'{J_TALK_EVENT_FIELD}="' not in line:
        return None
    fields = parse_fields(line)
    event = unquote_field(fields.get(J_TALK_EVENT_FIELD, ""))
    if fields.get("parallel") == "true":
        return None  # パラレルの開始は発話の区間を開かない（対になる終わりの行が無い）
    if event in J_TALK_START_EVENTS:
        return ("start", event)
    if event in J_TALK_END_EVENTS:
        return ("end", event)
    return None


def _seriko_kind(line: str) -> str | None:
    if J_SERIKO_FIRE_MESSAGE in line:
        return "fire"
    for stop in J_SERIKO_STOP_MESSAGES:
        if stop in line:
            return "stop"
    return None


def unquote_field(value: str) -> str:
    """`scope="0"` のように引用符付きで出る値から引用符を落とす。

    `tracing` は文字列フィールドを引用符付きで出す（実測の逐語:
    `seriko: loop 抽選発火（…） scope="0" slot=Shell animation_id=1400 k=4`）。
    較正値 FRAME_INTERVAL_SERIES_SCOPE は引用符なしの `"0"` で書いてあるので、
    突合の前にここで揃える。引用符が付いていない値はそのまま返す。
    """
    if len(value) >= 2 and value[0] == '"' and value[-1] == '"':
        return value[1:-1]
    return value


def scan_log(path: Path) -> LogScan:
    """run.log を 1 度だけなめて必要なものを全部集める。"""
    lines = read_text_lines(path, "run log (run.log)", bad_input)
    scan = LogScan()
    bad_lines: list[str] = []

    for i, line in enumerate(lines, start=1):
        if not line.strip():
            continue
        at = parse_timestamp(line)
        if at is not None:
            if scan.first_at is None:
                scan.first_at = at
            scan.last_at = at

        if J_PERF_LINE_MESSAGE in line:
            record = _parse_perf_line(i, line, at, bad_lines)
            if record is not None:
                scan.perf.append(record)
            continue

        if J_SHOW_LINE_MESSAGE in line:
            scan.show_count += 1
            if at is not None:
                scan.show_times.append(at)
            fields = parse_fields(split_after_message(line, J_SHOW_LINE_MESSAGE) or "")
            variant = tuple(
                f"{name}={fields.get(name, '(無し)')}" for name in J_DPI_SHOW_FIELDS
            )
            scan.show_dpi_variants[variant] += 1
            continue

        kind = _catchup_kind(line)
        if kind is not None:
            # 0.4.0: 系統は lane フィールド（古い記録は target）で分ける（文言では dispatcher と kanade を
            # 区別できない）。値は引用符付きで出るので落としてから積む。
            scan.catchup.append((at, kind, _catchup_target(line)))
            continue

        # --- ここから任意種（無くても判定は成立する・J_REQUIRED_LOG_KINDS は不変）---
        if J_TICK_LINE_MESSAGE in line:
            window = _parse_tick_window(line, at)
            if window is not None:
                scan.tick_windows.append(window)
            continue

        if J_PERF_THREAD_MESSAGE in line:
            scan.thread_report_lines += 1
            continue

        if J_PERF_PROCESS_MESSAGE in line:
            scan.process_report_lines += 1
            continue

        talk = _talk_kind(line)
        if talk is not None:
            if at is not None:
                scan.talk_events.append((at, talk[0], talk[1]))
            continue

        skind = _seriko_kind(line)
        if skind is not None:
            fields = parse_fields(line)
            scan.seriko_events.append(
                (
                    at,
                    skind,
                    unquote_field(fields.get("scope", "?")),
                    unquote_field(fields.get("animation_id", "?")),
                )
            )
            continue

        if not scan.boot_dpi and "primary_dpi=" in line:
            fields = parse_fields(line)
            for name in J_DPI_BOOT_FIELDS:
                if name in fields:
                    scan.boot_dpi[name] = fields[name]

    if bad_lines:
        raise inconclusive(
            f"{len(bad_lines)} perf summary lines lack required fields (requirement 2.5)",
            bad_lines[:20] + ([f"... and {len(bad_lines) - 20} more"] if len(bad_lines) > 20 else []),
        )
    return scan


def _parse_perf_line(
    line_no: int, line: str, at: datetime | None, bad_lines: list[str]
) -> PerfRecord | None:
    """perf サマリ行 1 本を読む。欠落・値異常は bad_lines へ積んで None を返す。"""
    tail = split_after_message(line, J_PERF_LINE_MESSAGE)
    fields = parse_fields(tail or "")

    missing = [name for name in J_PERF_REQUIRED_FIELDS if name not in fields]
    if missing:
        bad_lines.append(f"line {line_no}: missing fields {', '.join(missing)}")
        return None

    if at is None:
        bad_lines.append(f"line {line_no}: no leading timestamp (frame intervals cannot be computed)")
        return None

    numbers: dict[str, int] = {}
    for name in J_PERF_STAGE_FIELDS + J_PERF_ALLOC_FIELDS:
        try:
            numbers[name] = int(fields[name])
        except ValueError:
            bad_lines.append(f"line {line_no}: {name} is not an integer (value {ascii(fields[name])})")
            return None

    raw_hit = fields["cache_hit"]
    if raw_hit not in ("true", "false"):
        bad_lines.append(f"line {line_no}: cache_hit is not true/false (value {ascii(raw_hit)})")
        return None

    return PerfRecord(
        line_no=line_no,
        at=at,
        target_id=fields["target_id"],
        surface_id=fields["surface_id"],
        cache_hit=(raw_hit == "true"),
        key_hash=fields["key_hash"],
        stages={name: numbers[name] for name in J_PERF_STAGE_FIELDS},
        allocs={name: numbers[name] for name in J_PERF_ALLOC_FIELDS},
    )


# CPU 時系列 CSV は perf_lines の `read_cpu_csv`・`CpuSample` で読む（呼び出しは load_inputs）。


# =============================================================================
# run-meta.txt（マシン条件・要件 4.5）
# =============================================================================


def read_run_meta(path: Path) -> list[tuple[str, list[tuple[str, str]]]]:
    """`[見出し]` と `名前 = 値` の並びを、順序を保ったまま読む。"""
    lines = read_text_lines(path, "run conditions (run-meta.txt)", bad_input)
    sections: list[tuple[str, list[tuple[str, str]]]] = []
    current: list[tuple[str, str]] = []
    title = "(見出しなし)"
    for line in lines:
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if stripped.startswith("[") and stripped.endswith("]"):
            if current:
                sections.append((title, current))
            title = stripped[1:-1]
            current = []
            continue
        if "=" in stripped:
            name, _, value = stripped.partition("=")
            current.append((name.strip(), value.strip()))
    if current:
        sections.append((title, current))
    if not sections:
        raise inconclusive(
            f"run-meta.txt has no machine conditions: {path}",
            ["requirement 4.5 needs the machine conditions in the report"],
        )
    return sections


def meta_lookup(sections, name: str) -> str | None:
    for _title, items in sections:
        for key, value in items:
            if key == name:
                return value
    return None


# =============================================================================
# 統計
# =============================================================================


# `percentile` は perf_lines から読む（nearest-rank＝PERCENTILE_METHOD の実装）。


def describe(values: list[float]) -> dict[str, float]:
    return {
        "n": float(len(values)),
        "min": min(values),
        "p50": percentile(values, 0.50),
        "p95": percentile(values, 0.95),
        "max": max(values),
        "mean": sum(values) / len(values),
    }


def split_windows(items: list, count: int) -> list[list]:
    """並びを個数で等分する（CONVERGENCE_WINDOW_SPLIT）。集計モードと判定モードで同一の切り方。"""
    if count <= 0 or not items:
        return []
    size = len(items) / count
    return [items[int(w * size): int((w + 1) * size)] for w in range(count)]


def regression_slope_per_min(samples: list["CpuSample"]) -> float | None:
    """最小二乗の傾き（パーセント毎分）。x が 1 点に潰れている場合は None。"""
    if len(samples) < 2:
        return None
    base = samples[0].at
    xs = [(s.at - base).total_seconds() / 60.0 for s in samples]
    ys = [s.percent for s in samples]
    n = len(xs)
    mean_x = sum(xs) / n
    mean_y = sum(ys) / n
    sxx = sum((x - mean_x) ** 2 for x in xs)
    if sxx == 0.0:
        return None
    sxy = sum((x - mean_x) * (y - mean_y) for x, y in zip(xs, ys))
    return sxy / sxx


def fmt_stats(values: list[float], unit: str = "", decimals: int = 1) -> str:
    """要約統計の 1 行表示。

    `decimals` は表示桁数。既定の 1 桁は集計モードの一覧向けである。判定式の根拠行のように
    同じ行の中で閾値と実測を突き合わせる場合は、比較に使う桁（判定式⑴なら
    FRAME_INTERVAL_COMPARE_DECIMALS）を渡して行全体の桁を揃えること。桁が混ざると
    「p95 172.5ms … → p95 172.502ms vs 上限 172.500ms（超過）」のように、同じ行の中で
    同じ値が違う数字に見える（要件 4.5 が求める「比べた閾値の明記」を濁らせる）。
    """
    if not values:
        return "観測なし"
    s = describe(values)
    d = decimals
    return (
        f"n={int(s['n'])}  最小={s['min']:.{d}f}{unit}  p50={s['p50']:.{d}f}{unit}  "
        f"p95={s['p95']:.{d}f}{unit}  最大={s['max']:.{d}f}{unit}  平均={s['mean']:.{d}f}{unit}"
    )


# =============================================================================
# 活性アニメ本数の推定（要件 5.1 の傍証）
# =============================================================================


def active_animation_timeline(
    scan: LogScan, scope: str | None = None
) -> list[tuple[datetime, int]]:
    """seriko の発火・停止 info! の収支から、時刻ごとの活性アニメ本数を推定する。

    `scope` を渡すとその scope の発火・停止だけを数える。`None` なら全 scope をまたいで
    数える——こちらは **参考表示専用** である（レポート [12]）。判定（窓 C の条件 4）が
    使うのは必ず scope 指定のほうで、入口は `judged_scope_timelines()` である。

    【全 scope で数えてはならない理由（0.3.2 の是正）】条件 4 が要るのは、同じ系列鍵
    (target_id, surface_id) の上に 2 本のアニメが乗ると隣り合う差がどちらのコマ間隔でも
    なくなるからである。別 scope のアニメは **別の系列鍵** へコマを出すので、その系列の
    コマ送りが健全かどうかについて何も語らない。全 scope で数えると
    「別のアニメがこの系列を汚している」と「マシンが忙しい」が混ざる。
    実測では、混ぜていた 0.3.1 が長時間 release で 42 本（309 → 267 本）を落とし、その
    42 本は全て「キャラ 1 本＋ケロ 1 本」——上限超過を 1 本（173.997ms）含んでいた。

    活性集合サイズの直接ログは存在しないため、これは **間接推定** である
    （design.md「収束判定」の但し書きと同じ性質）。停止が発火より先に現れた場合は
    負にせず 0 で止める（起動前から走っていたぶんは観測できない）。
    """
    active: set[tuple[str, str]] = set()
    timeline: list[tuple[datetime, int]] = []
    for at, kind, ev_scope, anim in sorted(
        (e for e in scan.seriko_events if e[0] is not None), key=lambda e: e[0]
    ):
        if scope is not None and ev_scope != scope:
            continue
        key = (ev_scope, anim)
        if kind == "fire":
            active.add(key)
        else:
            active.discard(key)
        timeline.append((at, len(active)))
    return timeline


def judged_scope_timelines(scan: LogScan) -> dict[str, list[tuple[datetime, int]]]:
    """窓 C の条件 4 が使う、**scope ごと** の活性本数の収支。

    鍵は FRAME_INTERVAL_SERIES_SCOPE が判定対象の系列に結び付けた scope である。
    表に無い scope はそもそも窓 C の起点を持てないので、ここにも現れない。
    """
    return {
        scope: active_animation_timeline(scan, scope=scope)
        for scope in {scope for _key, scope in FRAME_INTERVAL_SERIES_SCOPE}
    }


def active_count_at(timeline: list[tuple[datetime, int]], at: datetime) -> int:
    """`at` の時点で走っていたと推定されるアニメ本数（直前の収支）。

    窓 C の条件 4（FRAME_INTERVAL_IDLE_MAX_ACTIVE）がこれを使う。渡す `timeline` は
    **判定対象系列の scope に限定したもの**（`judged_scope_timelines()` の値）である。
    発火・停止の記録より前の時刻は 0 を返す（起動前から走っていたぶんは観測できない）。
    """
    lo, hi = 0, len(timeline)
    while lo < hi:
        mid = (lo + hi) // 2
        if timeline[mid][0] <= at:
            lo = mid + 1
        else:
            hi = mid
    return timeline[lo - 1][1] if lo > 0 else 0


# =============================================================================
# 集計
# =============================================================================


@dataclass
class Aggregation:
    scan: LogScan
    cpu: list[CpuSample]
    steady_from: datetime
    steady_perf: list[PerfRecord]
    #: 定常状態（steady_from 以降）の CPU 採取点と catch-up。ここで 1 度だけ絞り、各所が読む。
    steady_cpu: list[CpuSample]
    steady_catchup: list[tuple]
    #: 窓 A（起動過渡のみ除外）。参考表示にのみ使う。
    intervals_warmup: dict[tuple[str, str], list[float]]
    #: 窓 C（発火起点）。**判定式⑴が使うのはこちら**（FRAME_INTERVAL_WINDOW）。
    intervals_judge: dict[tuple[str, str], list[float]]


def frame_intervals(records: list[PerfRecord]) -> dict[tuple[str, str], list[float]]:
    """窓 A のコマ適用間隔（ミリ秒）を系列（target_id x surface_id）ごとに出す。

    系列を分けるのは、別対象への適用が同じ時間帯に重なると、混ぜた列の差分が「間隔」で
    なくなるためである（FRAME_INTERVAL_SERIES_KEY）。ここでは絞り込みを掛けず、
    連続する適用の時刻差をそのまま並べる（判定には使わない参考表示）。
    """
    by_series: dict[tuple[str, str], list[float]] = defaultdict(list)
    grouped: dict[tuple[str, str], list[PerfRecord]] = defaultdict(list)
    for record in records:
        grouped[record.series_key].append(record)

    for key, group in grouped.items():
        group.sort(key=lambda r: r.at)
        for previous, record in zip(group, group[1:]):
            by_series[key].append((record.at - previous.at).total_seconds() * 1000.0)
    return by_series


def _latest_at_or_before(times: list[datetime], at: datetime) -> datetime | None:
    """`times`（昇順）のうち `at` 以前で最も新しいもの。無ければ None。"""
    lo, hi = 0, len(times)
    while lo < hi:
        mid = (lo + hi) // 2
        if times[mid] <= at:
            lo = mid + 1
        else:
            hi = mid
    return times[lo - 1] if lo > 0 else None


def _has_time_in_half_open(times: list[datetime], after: datetime, until: datetime) -> bool:
    """`times`（昇順）が区間 (after, until] に 1 つでも入っているか。"""
    lo, hi = 0, len(times)
    while lo < hi:
        mid = (lo + hi) // 2
        if times[mid] <= after:
            lo = mid + 1
        else:
            hi = mid
    return lo < len(times) and times[lo] <= until


def judge_window_intervals(
    records: list[PerfRecord],
    fires_by_scope: dict[str, list[datetime]],
    timelines: dict[str, list[tuple[datetime, int]]],
) -> dict[tuple[str, str], list[float]]:
    """窓 C（発火起点）のコマ適用間隔を系列ごとに出す（判定式⑴の入力）。

    定義は較正値 FRAME_INTERVAL_WINDOW にある逐語のとおり。連続する 2 回の適用時刻
    a < b について、次を **全て** 満たす間隔だけを残す:

      1. その系列に対応する scope（FRAME_INTERVAL_SERIES_SCOPE）の発火のうち、
         a 以前で最も新しいものを f とする（存在しなければ対象外）
      2. a - f <= FRAME_INTERVAL_CYCLE_SPAN_MS
      3. 区間 (a, b] に次の発火が無い
      4. a で、**1 と同じ scope の** 推定活性アニメ本数が FRAME_INTERVAL_IDLE_MAX_ACTIVE 以下
         （別 scope は数えない。b の本数は条件 3 により a 以下。b だけで数えると途中で止まる 2 本目を見逃す・P16）
      5. a で、4 と同じ本数が 1 以上（アニメが止まった後の空白を落とす・P17。遅れた最後のコマは残す・P18）

    【なぜこの形か（task 3.2）】この系列の生の差分は性質の違う 4 種類を混ぜている——
    サイクル内のコマ間隔（判定したいのはこれ）／サイクルとサイクルの間の空白（まばたきは
    数秒に 1 回しか起きない。**この空白は正常**）／会話などで別の絵に切り替わったときの間隔／
    同じ鍵の上で 2 本のアニメが同時に走っているときの、混ざった列の差。
    条件 3 が 2 つ目を、条件 2 が 3 つ目を、条件 4 が 4 つ目を落とす。

    【条件 4 が要る理由（remediation 1）】系列の鍵は (target_id, surface_id) であって
    アニメ単位ではない。2 本のアニメが同じ鍵に混ざると、隣り合う差は **どちらのアニメの
    コマ間隔でもない**。位相しだいで偽の不合格にも **偽の合格** にも倒れ、後者では上限の
    4 倍で動いているアニメが窓から丸ごと消えて合格に化ける（fixture P13 が固定）。
    条件 4 が無いとその走行が exit 0 を返す——本 spec が二度踏んだ形である。

    【条件 4 が同じ scope しか数えない理由（remediation 2 / 0.3.2）】上の理由がそのまま
    範囲を決める。別 scope のアニメは **別の系列鍵** へコマを出すので、この系列の列を
    汚さない。全 scope で数えていた 0.3.1 は、ケロが動いているだけでキャラの間隔を落として
    おり、長時間 release で 42 本（309 → 267 本・うち上限超過 1 本 173.997ms）を捨てていた。
    上限超過の区間だけを別 scope の発火が覆えば、⑴ は不合格から合格へ反転する
    （fixture P14 がその形を固定している）。

    【この窓が判定できないもの】FRAME_INTERVAL_SERIES_SCOPE に対応の無い系列は起点 f を
    持てないので間隔が 0 本になる。黙って消えないよう、判定式⑴（`judge_frame_interval`）が
    `vanished_series()` で perf レコードから数え直して除外として名指しする。
    条件 4 の活性本数は発火・停止 info! の収支からの **間接推定** なので、発火の記録を
    出さない書き換えが同じ鍵に混ざる形は今も見張れない（fixture P12 がその形）。
    """
    scope_of: dict[tuple[str, str], str] = dict(FRAME_INTERVAL_SERIES_SCOPE)
    by_series: dict[tuple[str, str], list[float]] = defaultdict(list)
    grouped: dict[tuple[str, str], list[PerfRecord]] = defaultdict(list)
    for record in records:
        grouped[record.series_key].append(record)

    for key, group in grouped.items():
        scope = scope_of.get(key)
        if scope is None:
            continue
        fires = fires_by_scope.get(scope) or []
        if not fires:
            continue
        # 条件 4 が数えるのは **この系列に対応する scope だけ**（0.3.2）。
        timeline = timelines.get(scope) or []
        group.sort(key=lambda r: r.at)
        for previous, record in zip(group, group[1:]):
            a, b = previous.at, record.at
            fired_at = _latest_at_or_before(fires, a)
            if fired_at is None:
                continue
            if (a - fired_at).total_seconds() * 1000.0 > FRAME_INTERVAL_CYCLE_SPAN_MS:
                continue
            if _has_time_in_half_open(fires, a, b):
                continue
            # b は見ない: 条件 3 で (a, b] に発火が無いので、b の本数は a 以下である。
            if not 1 <= active_count_at(timeline, a) <= FRAME_INTERVAL_IDLE_MAX_ACTIVE:
                continue
            by_series[key].append((b - a).total_seconds() * 1000.0)
    return by_series


def aggregate(scan: LogScan, cpu: list[CpuSample]) -> Aggregation:
    base = scan.perf[0].at
    steady_from = base + timedelta(seconds=WARMUP_EXCLUDE_SEC)
    steady_perf = [r for r in scan.perf if r.at >= steady_from]
    fires = scan.fire_times_by_scope()
    # 窓 C の条件 4（FRAME_INTERVAL_IDLE_MAX_ACTIVE）が使う推定活性本数の収支。
    # 走行全体から組む（定常状態だけで組むと、定常より前に始まったアニメを数え落とす）。
    # **scope ごとに分けて組む**——全 scope を 1 つの集合にすると、別 scope のアニメが
    # 動いているだけで判定対象の間隔が落ちる（0.3.2 の是正・fixture P14）。
    timelines = judged_scope_timelines(scan)
    return Aggregation(
        scan=scan,
        cpu=cpu,
        steady_from=steady_from,
        steady_perf=steady_perf,
        steady_cpu=[s for s in cpu if s.at >= steady_from],
        steady_catchup=[e for e in scan.catchup if e[0] is not None and e[0] >= steady_from],
        intervals_warmup=frame_intervals(steady_perf),
        intervals_judge=judge_window_intervals(steady_perf, fires, timelines),
    )


# =============================================================================
# 0.4.0 で足した読み口（catch-up の系統別・発話区間・主要指標）
# -----------------------------------------------------------------------------
# ここにあるのは **集計だけ** である。判定式は 1 つも触っていない（0.3.2 と同じ合否が
# 出ることは fixture の `--selftest` が押さえる）。
# =============================================================================


def catchup_analysis(agg: "Aggregation") -> judge_perf_catchup.CatchupAnalysis:
    """§9 追補の材料（集計モード・判定モード・`--emit-metrics` が同じ入力から作る）。"""
    return judge_perf_catchup.analyze(
        events=[(at, target) for at, _kind, target in agg.scan.catchup],
        steady_events=[(at, target) for at, _kind, target in agg.steady_catchup],
        show_times=agg.scan.show_times,
        tick_windows=agg.scan.tick_windows,
        show_window_sec=CATCHUP_SHOW_WINDOW_SEC,
        ratio_min=CATCHUP_TICK_LOAD_RATIO_MIN,
        tick_match_max_sec=CATCHUP_TICK_MATCH_MAX_SEC,
    )


def talk_spans(scan: LogScan) -> list[tuple[datetime, datetime]]:
    """発話（talk）区間を `(開始, 終了)` の並びで返す。

    開始が入れ子になっても区間は 1 本に畳む（`steady_talk_replace` は再生中の差し替えで
    あって新しい発話の始まりではない）。終了の記録が無いまま走行が終わった発話は、
    最後に読めた時刻で閉じる——開きっぱなしを捨てると、終了直前の頂が丸ごと消える。
    """
    spans: list[tuple[datetime, datetime]] = []
    opened: datetime | None = None
    for at, kind, _event in sorted(scan.talk_events, key=lambda e: (e[0], e[1])):
        if kind == "start":
            if opened is None:
                opened = at
        elif opened is not None:
            spans.append((opened, at))
            opened = None
    if opened is not None and scan.last_at is not None and scan.last_at >= opened:
        spans.append((opened, scan.last_at))
    return spans


def talk_peak_cpu_pct(agg: "Aggregation") -> float | None:
    """発話中の CPU の頂（要件 5.4・**合否には載せない**）。

    発話区間の印が 1 本も無い走行、あるいは区間に CPU 採取点が 1 点も入らない走行では
    `None` を返す（0 ではない——測っていないことを 0 と書かない）。
    """
    spans = talk_spans(agg.scan)
    if not spans:
        return None
    inside = [
        sample.percent
        for sample in agg.cpu
        if any(start <= sample.at <= end for start, end in spans)
    ]
    return max(inside) if inside else None


def judged_interval_pool(agg: "Aggregation") -> list[float]:
    """判定式⑴と同じ窓（窓 C）の間隔を、判定対象の系列ぶんだけ集めた 1 本の列。

    【合否には使わない】判定式⑴ は **系列ごとに** 判定する（FRAME_INTERVAL_JUDGE_GRANULARITY）。
    ここで畳むのは `--emit-metrics` が A/B 比較へ渡す 1 つの数を作るためだけであり、
    畳んだ p95 で合否を決めてはならない（系列をまたいで畳むと遅い系列が速い系列に隠れる）。
    """
    pool: list[float] = []
    for key in FRAME_INTERVAL_JUDGED_SERIES:
        pool.extend(agg.intervals_judge.get(key, []))
    return pool


def _metric(name: str, value: str) -> str:
    return f"metric={name} value={value}"


def _metric_num(name: str, value: float | None, decimals: int) -> str:
    if value is None:
        return _metric(name, METRIC_UNAVAILABLE)
    return _metric(name, f"{value:.{decimals}f}")


def render_metrics(agg: "Aggregation") -> list[str]:
    """`--emit-metrics`: 主要指標を `metric=<name> value=<v>` の行で返す（C10 が読む）。

    読み口の規則は `parse_fields` と同じ（`名前=値`・空白区切り・1 行 1 指標）。
    値を出せない指標は `-` にする。**0 で埋めない**——0 は「数えて 0 だった」であり、
    「測っていない」とは違う。この区別が消えると、観測の無い走行が「改善した走行」に化ける。

    【catch-up の数え方】`catchup_count` は **定常状態**（判定式⑵ の入力）、
    `catchup_count_total` と系統別（`catchup_<系統>`）は **全区間** である。
    系統別の和 ＋ `catchup_other` ＝ `catchup_count_total` が常に成り立つ。
    """
    analysis = catchup_analysis(agg)
    steady_cpu = [sample.percent for sample in agg.steady_cpu]
    intervals = judged_interval_pool(agg)
    steady_allocs = sum(
        record.allocs[name] for record in agg.steady_perf for name in J_PERF_ALLOC_FIELDS
    )
    known = sum(analysis.total_by_target.get(t, 0) for t in J_CATCHUP_TARGETS)
    other = sum(analysis.total_by_target.values()) - known

    lines = [
        "",
        "=" * 78,
        "主要指標（--emit-metrics・読み口は parse_fields と同じ「名前=値」・"
        f"出せない値は {METRIC_UNAVAILABLE}）",
        "  catchup_count は定常状態（判定式⑵ の入力）、catchup_count_total と系統別は全区間。",
        "=" * 78,
        _metric_num("steady_idle_cpu_mean_pct",
                    (sum(steady_cpu) / len(steady_cpu)) if steady_cpu else None,
                    METRIC_PCT_DECIMALS),
        _metric_num("cpu_p50_pct",
                    percentile(steady_cpu, 0.50) if steady_cpu else None,
                    METRIC_PCT_DECIMALS),
        _metric_num("cpu_p95_pct",
                    percentile(steady_cpu, 0.95) if steady_cpu else None,
                    METRIC_PCT_DECIMALS),
        _metric_num("cpu_max_pct", max(steady_cpu) if steady_cpu else None,
                    METRIC_PCT_DECIMALS),
        _metric_num("talk_peak_cpu_pct", talk_peak_cpu_pct(agg), METRIC_PCT_DECIMALS),
        _metric("ssp_reference_idle_pct", f"{SSP_REFERENCE_IDLE_PCT:.2f}"),
        _metric("ssp_reference_talk_peak_pct", f"{SSP_REFERENCE_TALK_PEAK_PCT:.2f}"),
        _metric_num("frame_interval_p95_ms",
                    percentile(intervals, 0.95) if intervals else None,
                    FRAME_INTERVAL_COMPARE_DECIMALS),
        _metric("frame_interval_samples", str(len(intervals))),
        _metric("catchup_count", METRIC_UNAVAILABLE if any(e[0] is None for e in agg.scan.catchup) else str(len(agg.steady_catchup))),
        _metric("catchup_count_total", str(len(agg.scan.catchup))),
    ]
    for target in J_CATCHUP_TARGETS:
        lines.append(_metric(f"catchup_{target}", str(analysis.total_by_target.get(target, 0))))
    lines += [
        _metric("catchup_other", str(other)),
        _metric("alloc_count", str(steady_allocs)),
        _metric("steady_apply_count", str(len(agg.steady_perf))),
        _metric_num("steady_span_sec", steady_state_status(agg).span_sec, 1),
        _metric("tick_window_count", str(analysis.tick_windows)),
        _metric_num("tick_skip_ratio", analysis.skip_ratio, METRIC_RATIO_DECIMALS),
        _metric_num("catchup_tick_load_ratio", analysis.ratio, METRIC_RATIO_DECIMALS),
        _metric("catchup_tick_load_verdict", analysis.verdict_word),
        _metric("cpu_samples_steady", str(len(steady_cpu))),
        _metric("script_version", SCRIPT_VERSION.split(" ", 1)[0]),
    ]
    return lines


# =============================================================================
# レポート
# =============================================================================


class Report:
    def __init__(self) -> None:
        self.lines: list[str] = []

    def head(self, title: str) -> None:
        self.lines.append("")
        self.lines.append("=" * 78)
        self.lines.append(title)
        self.lines.append("=" * 78)

    def sub(self, title: str) -> None:
        self.lines.append("")
        self.lines.append(f"-- {title} " + "-" * max(0, 74 - len(title)))

    def line(self, text: str = "") -> None:
        self.lines.append(text)

    def render(self) -> str:
        return "\n".join(self.lines)


def render_machine_conditions(report: Report, sections, scan: LogScan) -> None:
    """要件 4.5: 測定マシンの条件をレポート先頭に併記する。"""
    report.head("[1] 測定マシンの条件（要件 4.5）")
    for title, items in sections:
        report.sub(f"run-meta.txt [{title}]")
        for name, value in items:
            report.line(f"  {name} = {value}")

    report.sub("DPI 構成（run.log 由来・run-meta.txt には無い）")
    report.line(
        "  合成コストは DPI に比例し、ベースラインは 2 モニタ混在 DPI で採取される。"
    )
    report.line("  DPI を書かないレポートは同一条件で再測できない。")
    if scan.boot_dpi:
        for name in J_DPI_BOOT_FIELDS:
            if name in scan.boot_dpi:
                report.line(f"  {name} = {scan.boot_dpi[name]}")
    else:
        report.line("  起動時 DPI ログ（primary_dpi を含む行）は run.log にありません。")
    if scan.show_dpi_variants:
        report.line("  表示成立点の行 に現れた DPI/寸法の組み合わせ（出現数の多い順）:")
        for variant, count in scan.show_dpi_variants.most_common():
            report.line(f"    [{count} 回] " + "  ".join(variant))
    else:
        report.line("  表示成立点の行 からは DPI を拾えませんでした。")


def render_calibration(report: Report) -> None:
    """要件 2.6 / 5.3: 較正値をレポートに明記する（本文が使う値はすべてバナー由来）。"""
    report.head("[2] 較正値（要件 2.6 / 4.5 / 5.3・所在はスクリプト冒頭のバナー 1 箇所）")
    rows = [
        ("SCRIPT_VERSION", SCRIPT_VERSION, ""),
        (
            "FRAME_INTERVAL_MAX_WAIT_MS",
            FRAME_INTERVAL_MAX_WAIT_MS,
            "上限の土台＝アニメ定義の最大コマ待ち・emo2 固有・流用禁止（task 3.2）",
        ),
        (
            "FRAME_INTERVAL_CYCLE_SPAN_MS",
            FRAME_INTERVAL_CYCLE_SPAN_MS,
            "判定窓の条件 2＝サイクル全長・**上限ではない**・emo2 固有（task 3.2）",
        ),
        (
            "FRAME_INTERVAL_ANIMATION_WAITS_MS",
            list(FRAME_INTERVAL_ANIMATION_WAITS_MS),
            "上の 2 値の出どころ（emo2 animation1400 のコマ待ち列）",
        ),
        ("FRAME_INTERVAL_TOLERANCE", FRAME_INTERVAL_TOLERANCE, ""),
        (
            "FRAME_INTERVAL_IDLE_MAX_ACTIVE",
            FRAME_INTERVAL_IDLE_MAX_ACTIVE,
            "判定窓の条件 4＝区間の始め a の推定活性アニメ本数の上限（b は条件 3 により a 以下）。"
            "同じ鍵に 2 本のアニメが混ざるとその差はどちらのコマ間隔でもなくなる"
            "（位相しだいで偽の合格へ倒れる）。"
            "数えるのは **その系列に対応する scope だけ**（0.3.2）",
        ),
        ("FRAME_INTERVAL_SERIES_KEY", " x ".join(FRAME_INTERVAL_SERIES_KEY), ""),
        ("FRAME_INTERVAL_WINDOW", FRAME_INTERVAL_WINDOW, ""),
        ("FRAME_INTERVAL_JUDGE_WINDOW", FRAME_INTERVAL_JUDGE_WINDOW, "判定式⑴が使う窓"),
        (
            "FRAME_INTERVAL_SERIES_SCOPE",
            [f"{t} / surface_id={s} → scope={scope}"
             for (t, s), scope in FRAME_INTERVAL_SERIES_SCOPE]
            or "（空＝どの系列も発火と結び付かない＝窓 C が全て空になる）",
            "系列と発火ログの対応・emo2 固有",
        ),
        (
            "FRAME_INTERVAL_JUDGE_GRANULARITY",
            FRAME_INTERVAL_JUDGE_GRANULARITY,
            "判定式⑴の判定粒度",
        ),
        (
            "FRAME_INTERVAL_JUDGED_SERIES",
            [f"{t} / surface_id={s}" for t, s in FRAME_INTERVAL_JUDGED_SERIES],
            "task 3.2 で確定・指定は all-or-nothing",
        ),
        (
            "FRAME_INTERVAL_MIN_SAMPLES",
            FRAME_INTERVAL_MIN_SAMPLES,
            "明示指定の系列に「合格を返さない」下限",
        ),
        (
            "FRAME_INTERVAL_MAX_MEAN_FACTOR",
            FRAME_INTERVAL_MAX_MEAN_FACTOR,
            "窓 A の p95 注記の物差し（合否には使わない）",
        ),
        (
            "FRAME_INTERVAL_EXCLUSION_BLOCKS_PASS",
            FRAME_INTERVAL_EXCLUSION_BLOCKS_PASS,
            "判定対象から外した系列を合格に読み替えない規則（D7）",
        ),
        (
            "FRAME_INTERVAL_COMPARE_DECIMALS",
            FRAME_INTERVAL_COMPARE_DECIMALS,
            "判定式⑴の比較・表示を揃える桁（ms 小数点以下）",
        ),
        ("WARMUP_EXCLUDE_SEC", WARMUP_EXCLUDE_SEC, "task 3.2 の実測で 60 秒を据え置き"),
        ("VERDICT_MIN_STEADY_APPLIES", VERDICT_MIN_STEADY_APPLIES, "判定式⑵⑶の成立条件・暫定"),
        ("VERDICT_MIN_STEADY_SEC", VERDICT_MIN_STEADY_SEC, "判定式⑵⑶の成立条件・暫定"),
        (
            "IDLE_CPU_MAX_RELEASE_PCT",
            IDLE_CPU_MAX_RELEASE_PCT,
            "判定式⑷前半・狭義の < 比較。"
            "2026-08-22 裁定＝**CPU の絶対値**であり、SSP の描画方式（GDI）と areka（D2D）の"
            "差で正規化しない（要件 5.1・5.2）",
        ),
        (
            "SSP_REFERENCE_IDLE_PCT",
            SSP_REFERENCE_IDLE_PCT,
            f"SSP 参考値（{SSP_REFERENCE_MEASURED_ON} 実測・アイドル）・{SSP_REFERENCE_USE}",
        ),
        (
            "SSP_REFERENCE_TALK_PEAK_PCT",
            SSP_REFERENCE_TALK_PEAK_PCT,
            f"SSP 参考値（{SSP_REFERENCE_MEASURED_ON} 実測・発話の頂）・{SSP_REFERENCE_USE}",
        ),
        (
            "CATCHUP_SHOW_WINDOW_SEC",
            CATCHUP_SHOW_WINDOW_SEC,
            "§9 追補・直前 N 秒の表示成立点数を数える窓（発話再生中かの代理）・合否に不使用",
        ),
        (
            "CATCHUP_TICK_LOAD_RATIO_MIN",
            CATCHUP_TICK_LOAD_RATIO_MIN,
            "§9 追補・仮説を 成立 と書く比の下限・暫定・合否に不使用（要件 2.9）",
        ),
        (
            "CATCHUP_TICK_MATCH_MAX_SEC",
            CATCHUP_TICK_MATCH_MAX_SEC,
            "§9 追補・t_ms を読めない [tick] 窓を「覆っている」と見なす上限",
        ),
        ("IDLE_CPU_STATISTIC", IDLE_CPU_STATISTIC, "判定式⑷前半が閾値と比べる量"),
        ("VERDICT_MIN_CPU_SAMPLES", VERDICT_MIN_CPU_SAMPLES, "判定式⑷前半の成立条件・暫定"),
        ("LONG_RUN_MIN_SPAN_SEC", LONG_RUN_MIN_SPAN_SEC, "判定式⑷後半の適用条件（20 分）"),
        ("HOUR_RUN_MIN_SPAN_SEC", HOUR_RUN_MIN_SPAN_SEC, "profile=hour の走りの定常の下限（55 分）"),
        ("CPU_SAMPLE_INTERVAL_EXPECTED_SEC", CPU_SAMPLE_INTERVAL_EXPECTED_SEC, "欠測報告のみに使用"),
        ("CPU_SAMPLE_GAP_FACTOR", CPU_SAMPLE_GAP_FACTOR, ""),
        ("CONVERGENCE_WINDOW_COUNT", CONVERGENCE_WINDOW_COUNT, "収束判定・要件 5.1/5.3"),
        ("CONVERGENCE_WINDOW_SPLIT", CONVERGENCE_WINDOW_SPLIT, ""),
        (
            "CONVERGENCE_SLOPE_WINDOW_FROM",
            f"窓{CONVERGENCE_SLOPE_WINDOW_FROM} 〜 窓{CONVERGENCE_WINDOW_COUNT}（＝後半窓）",
            "",
        ),
        (
            "CONVERGENCE_MIDDLE_WINDOW_INDEX",
            f"窓{CONVERGENCE_MIDDLE_WINDOW_INDEX}（＝中間窓）",
            "",
        ),
        ("CONVERGENCE_SLOPE_METHOD", CONVERGENCE_SLOPE_METHOD, ""),
        (
            "CONVERGENCE_SLOPE_MAX_PCT_PER_MIN",
            CONVERGENCE_SLOPE_MAX_PCT_PER_MIN,
            "収束判定・recompose-budget task 7.2 で確定",
        ),
        (
            "CONVERGENCE_WINDOW_DIFF_MAX_PCT",
            CONVERGENCE_WINDOW_DIFF_MAX_PCT,
            "収束判定・recompose-budget task 7.2 で確定",
        ),
        (
            "CONVERGENCE_MIN_SAMPLES_PER_WINDOW",
            CONVERGENCE_MIN_SAMPLES_PER_WINDOW,
            f"全体で {CONVERGENCE_MIN_SAMPLES_PER_WINDOW * CONVERGENCE_WINDOW_COUNT} 点未満なら判定不能",
        ),
        ("PERCENTILE_METHOD", PERCENTILE_METHOD, ""),
        ("J_PERF_LINE_MESSAGE", J_PERF_LINE_MESSAGE, ""),
        ("J_SHOW_LINE_MESSAGE", J_SHOW_LINE_MESSAGE, ""),
        ("J_CATCHUP_TICKER_MESSAGE", J_CATCHUP_TICKER_MESSAGE, "dispatcher / kanade"),
        ("J_CATCHUP_LOOP_MESSAGE", J_CATCHUP_LOOP_MESSAGE, "loop_ticker"),
        ("J_SERIKO_FIRE_MESSAGE", J_SERIKO_FIRE_MESSAGE, ""),
        ("J_SERIKO_STOP_MESSAGES", list(J_SERIKO_STOP_MESSAGES), ""),
        ("J_CPU_CSV_HEADER", ",".join(J_CPU_CSV_HEADER), ""),
        ("J_PERF_IDENT_FIELDS", list(J_PERF_IDENT_FIELDS), ""),
        ("J_PERF_STAGE_FIELDS", list(J_PERF_STAGE_FIELDS), ""),
        ("J_PERF_ALLOC_FIELDS", list(J_PERF_ALLOC_FIELDS), ""),
        (
            "J_PERF_REQUIRED_FIELDS",
            f"{len(J_PERF_REQUIRED_FIELDS)} 個（上の 3 つの和・1 つでも欠ければ exit 2）",
            "",
        ),
        ("J_DPI_BOOT_FIELDS", list(J_DPI_BOOT_FIELDS), "run.log の起動時ログから"),
        ("J_DPI_SHOW_FIELDS", list(J_DPI_SHOW_FIELDS), "表示成立点の行 から"),
        ("J_CATCHUP_TARGETS", list(J_CATCHUP_TARGETS), "catch-up の系統・lane（古い記録は target）フィールドの値"),
        (
            "J_TICK_LINE_MESSAGE",
            J_TICK_LINE_MESSAGE,
            "任意種。行の時刻は窓が **閉じた** 時刻（覆う区間は [時刻 − t_ms, 時刻]）",
        ),
        ("J_PERF_THREAD_MESSAGE", J_PERF_THREAD_MESSAGE, "任意種"),
        ("J_PERF_PROCESS_MESSAGE", J_PERF_PROCESS_MESSAGE, "任意種"),
        (
            "J_TALK_START_EVENTS",
            list(J_TALK_START_EVENTS),
            "任意種。発話中の頂（要件 5.4・合否に不使用）の区間の始まり",
        ),
        ("J_TALK_END_EVENTS", list(J_TALK_END_EVENTS), "同・区間の終わり"),
        (
            "J_REQUIRED_LOG_KINDS",
            [name for name, _ in J_REQUIRED_LOG_KINDS] + ["CPU 時系列 CSV", "run-meta.txt"],
            "run.stderr.log は必要ログ種ではない。0.4.0 で足した 4 種は **任意種** であり"
            "ここには入らない（無い走行でも判定は成立する）",
        ),
        (
            "J_OPTIONAL_LOG_KINDS",
            list(J_OPTIONAL_LOG_KINDS),
            "有れば読む・無くても欠落ではない（採り方次第で 1 本も出ない走行がある）",
        ),
    ]
    for name, value, note in rows:
        suffix = f"   ← {note}" if note else ""
        report.line(f"  {name} = {value}{suffix}")
    report.line("")
    report.line("  終了コード（EXIT_CODE_TABLE）:")
    for code, meaning in EXIT_CODE_TABLE:
        report.line(f"    {code} = {meaning}")
    report.line(f"  総合判定の決め方（VERDICT_PRECEDENCE）: {VERDICT_PRECEDENCE}")
    report.line("")
    report.line("  【他ゴーストへ流用しないこと】「emo2 固有」と付した値は計測 fixture である")
    report.line("  ゴースト emo2 のアニメ定義・実寸に由来する。別のゴーストでは測り直すこと。")


def render_stage_times(report: Report, agg: Aggregation, section: str = "5") -> None:
    report.head(f"[{section}] 段階別所要（要件 2.2）")
    report.line(f"  分位点の求め方: {PERCENTILE_METHOD}")
    for label, records in (
        ("全区間", agg.scan.perf),
        (f"定常状態（開始から {WARMUP_EXCLUDE_SEC:.0f} 秒を除外）", agg.steady_perf),
    ):
        report.sub(label)
        if not records:
            report.line("  観測なし")
            continue
        for name in J_PERF_STAGE_FIELDS:
            values = [float(r.stages[name]) for r in records]
            s = describe(values)
            report.line(
                f"  {name:<16} n={int(s['n']):<6} p50={s['p50']:>10.0f}us "
                f"p95={s['p95']:>10.0f}us  最大={s['max']:>10.0f}us  平均={s['mean']:>10.0f}us"
            )
        report.line("")
        report.line("  補足: 段の帯は名前より広い（1.3→3.2 申し送り）。")
        report.line("    t_cache_us  はターゲット照会と k 導出を含む。")
        report.line("    t_compose_us は計画を組む時間（CPU の合成は無い）。")
        report.line("    t_mask_us   は合成メモへの挿入（スロット置換＋計画の席の交代）を含む。")
        report.line("    t_upload_us は初回適用の chain/mount 遅延生成を含み、命中経路では照会以降の全部を含む。")


def render_cache_hits(report: Report, agg: Aggregation, section: str = "6") -> None:
    report.head(f"[{section}] キャッシュ命中率（要件 2.2）")
    for label, records in (
        ("全区間", agg.scan.perf),
        ("定常状態", agg.steady_perf),
    ):
        if not records:
            report.line(f"  {label}: 観測なし")
            continue
        hits = sum(1 for r in records if r.cache_hit)
        report.line(
            f"  {label}: 適用 {len(records)} 回中 命中 {hits} 回 "
            f"（{hits / len(records) * 100:.1f}%・不命中 {len(records) - hits} 回）"
        )
    report.sub("対象別（target_id x surface_id）")
    per: dict[tuple[str, str], list[PerfRecord]] = defaultdict(list)
    for record in agg.scan.perf:
        per[record.series_key].append(record)
    for key, records in sorted(per.items(), key=lambda kv: -len(kv[1])):
        hits = sum(1 for r in records if r.cache_hit)
        report.line(
            f"  {key[0]} / surface_id={key[1]}: 適用 {len(records)} 回・"
            f"命中 {hits} 回（{hits / len(records) * 100:.1f}%）"
        )


def render_intervals(report: Report, agg: Aggregation, section: str = "7") -> None:
    report.head(f"[{section}] コマ適用間隔（要件 2.2・判定式⑴の入力）")
    report.line(f"  系列の分け方: {' x '.join(FRAME_INTERVAL_SERIES_KEY)}")
    report.line(f"  測定窓: {FRAME_INTERVAL_WINDOW}")
    report.line(
        f"  最大コマ待ち {FRAME_INTERVAL_MAX_WAIT_MS:.0f}ms"
        f"・許容率 {FRAME_INTERVAL_TOLERANCE:.0%} "
        f"→ 判定式⑴の上限は "
        f"{FRAME_INTERVAL_MAX_WAIT_MS * (1 + FRAME_INTERVAL_TOLERANCE):.1f}ms"
        "（判定そのものは --mode verdict）"
    )
    report.line(
        f"  サイクル全長 {FRAME_INTERVAL_CYCLE_SPAN_MS:.0f}ms は窓 C の条件 2 に使う値であり"
        "上限ではない（task 3.2）。"
    )
    report.line(
        f"  窓 C の条件 4: 区間の始め a の推定活性アニメ本数 <= "
        f"{FRAME_INTERVAL_IDLE_MAX_ACTIVE} 本。"
        "同じ鍵に 2 本のアニメが混ざった区間の差は、どちらのアニメのコマ間隔でもない。"
    )
    report.line(
        "  条件 4 が数えるのは **その系列に対応する scope のアニメだけ**（0.3.2）。"
        "別 scope（例: ケロ）のアニメは別の系列鍵へコマを出すので数えない。"
    )
    for scope, timeline in sorted(judged_scope_timelines(agg.scan).items()):
        counts = [float(c) for _at, c in timeline]
        report.line(
            f"    scope={scope} の推定活性本数（条件 4 が実際に見た値）: "
            + (fmt_stats(counts, " 本") if counts else "発火・停止のログが 1 件もありません")
        )
    fires = agg.scan.fire_times_by_scope()
    report.line(
        "  窓 C の起点になった発火: "
        + (
            "／".join(f"scope={scope}: {len(times)} 件" for scope, times in sorted(fires.items()))
            or "（1 件も無い＝窓 C は全て空になる）"
        )
    )
    report.line(
        "  系列と scope の対応: "
        + (
            "／".join(
                f"{t}/surface_id={s} → scope={scope}"
                for (t, s), scope in FRAME_INTERVAL_SERIES_SCOPE
            )
            or "（空）"
        )
    )

    for label, table in (
        ("窓 A: 起動過渡のみ除外（参考表示・判定には使わない）", agg.intervals_warmup),
        ("窓 C: さらに発火起点でサイクルの内側へ限定（判定式⑴が使う窓）", agg.intervals_judge),
    ):
        report.sub(label)
        if not table:
            report.line("  間隔を出せる連続適用がありません")
            continue
        for key, values in sorted(table.items(), key=lambda kv: -len(kv[1])):
            report.line(f"  {key[0]} / surface_id={key[1]}: {fmt_stats(values, 'ms')}")
        by_target: dict[str, list[float]] = defaultdict(list)
        for (target_id, _surface), values in table.items():
            by_target[target_id].extend(values)
        report.line("")
        report.line("  対象（target_id）別のまとめ:")
        for target_id, values in sorted(by_target.items()):
            report.line(f"    {target_id}: {fmt_stats(values, 'ms')}")


def render_allocs(report: Report, agg: Aggregation, section: str = "8") -> None:
    report.head(f"[{section}] 表示用バッファの新規確保 計数（要件 2.2・判定式⑶の入力）")
    for label, records in (
        ("全区間", agg.scan.perf),
        ("定常状態", agg.steady_perf),
    ):
        report.sub(label)
        if not records:
            report.line("  観測なし")
            continue
        total = 0
        for name in J_PERF_ALLOC_FIELDS:
            value = sum(r.allocs[name] for r in records)
            total += value
            nonzero = sum(1 for r in records if r.allocs[name] > 0)
            report.line(f"  {name:<20} 合計 {value:>8}  （発生した適用 {nonzero} 回）")
        report.line(f"  {'合計':<20} 合計 {total:>8}")


def render_catchup(report: Report, agg: Aggregation, section: str = "9") -> None:
    report.head(f"[{section}] 進行境界スキップ（catch-up）件数（要件 2.2・判定式⑵の入力）")
    report.line("  数え方: 長い文言（loop_ticker）を先に判定してから短い文言を数える。")
    report.line("  短いほうは長いほうの部分文字列であり、素朴に数えると二重計上になる。")
    # 0 件でも下の §9 追補（仮説の語）は出す（無い走行で節を黙って短くしない）。
    sections = (("全区間", agg.scan.catchup), ("定常状態", agg.steady_catchup)) if agg.scan.catchup else ()
    if not sections:
        report.line("  0 件（全区間）")
    for label, events in sections:
        counts: Counter = Counter()
        for _at, kind, target in events:
            counts[(kind, target)] += 1
        report.sub(label)
        report.line(f"  合計 {len(events)} 件")
        for (kind, target), count in sorted(counts.items()):
            report.line(f"    文言={kind}  lane={target}: {count} 件")

    # --- 0.4.0: 系統別・各発生の時刻突合と仮説の数値（要件 2.9）--------------
    judge_perf_catchup.render(
        report.line,
        catchup_analysis(agg),
        targets=J_CATCHUP_TARGETS,
        show_window_sec=CATCHUP_SHOW_WINDOW_SEC,
        ratio_min=CATCHUP_TICK_LOAD_RATIO_MIN,
        max_rows=CATCHUP_DETAIL_MAX_ROWS,
    )


def render_cpu(report: Report, agg: Aggregation, section: str = "10") -> None:
    report.head(f"[{section}] CPU 時系列（要件 2.2 / 2.3・判定式⑷と収束判定の入力）")
    samples = agg.cpu
    first, last = samples[0].at, samples[-1].at
    span_sec = (last - first).total_seconds()
    report.line(f"  採取点 {len(samples)} 点・{first.isoformat()} 〜 {last.isoformat()}（{span_sec:.0f} 秒）")
    report.line("  単位: 1 コアを 100% とする換算値（複数コア使用時は 100 超もあり得る）。")
    report.line("  1 行は約 1 秒幅の瞬時値であり、刻み幅の平均ではない。")

    report.sub("刻み（均等と仮定しない・2.1→2.2 申し送り 1）")
    gaps = [
        (samples[i + 1].at - samples[i].at).total_seconds() for i in range(len(samples) - 1)
    ]
    if not gaps:
        report.line("  採取点が 1 点しかないため刻みを出せません")
    else:
        report.line(f"  実測の刻み（秒）: {fmt_stats(gaps, 's')}")
        limit = CPU_SAMPLE_INTERVAL_EXPECTED_SEC * CPU_SAMPLE_GAP_FACTOR
        skipped = [g for g in gaps if g > limit]
        report.line(
            f"  期待刻み {CPU_SAMPLE_INTERVAL_EXPECTED_SEC:.0f}s x {CPU_SAMPLE_GAP_FACTOR} "
            f"= {limit:.1f}s を超えた刻み: {len(skipped)} 箇所"
            + (f"（最大 {max(skipped):.1f}s）" if skipped else "")
        )
        report.line("  ランナーは絶対時刻へ積み上げるためドリフトしないが、")
        report.line("  マシンが詰まったときの欠測は印を残さない。上の件数がその痕跡である。")

    for label, subset in (
        ("全区間", samples),
        ("定常状態", agg.steady_cpu),
    ):
        report.sub(label)
        if not subset:
            report.line("  観測なし")
            continue
        report.line(f"  CPU: {fmt_stats([s.percent for s in subset], '%')}")

    report.sub(f"窓別平均（{CONVERGENCE_WINDOW_COUNT} 等分・収束判定の入力）")
    steady = agg.steady_cpu
    if len(steady) < CONVERGENCE_WINDOW_COUNT:
        report.line(
            f"  定常状態の採取点が {len(steady)} 点しかなく "
            f"{CONVERGENCE_WINDOW_COUNT} 等分できません（短時間水準では通常の状態）。"
        )
    else:
        for w, chunk in enumerate(split_windows(steady, CONVERGENCE_WINDOW_COUNT)):
            if not chunk:
                continue
            mean = sum(s.percent for s in chunk) / len(chunk)
            report.line(
                f"  窓{w + 1}: n={len(chunk)}  平均={mean:.2f}%  "
                f"（{chunk[0].at.strftime('%H:%M:%S')} 〜 {chunk[-1].at.strftime('%H:%M:%S')}）"
            )


def render_compose_keys(report: Report, agg: Aggregation, section: str = "11") -> None:
    report.head(f"[{section}] 合成キーの異なり数（要件 7.2・キャッシュ容量の裁定材料）")
    report.line("  キャッシュ容量は承認済み要件で 3・置換方式は LRU である（2026-08-15 の開発者裁定で")
    report.line("  1 から改訂）。以下は「その容量で足りるのか」を実測で示すための材料であり、")
    report.line("  容量変更は開発者の明示的な裁定なしに行わない。")
    for label, records in (("全区間", agg.scan.perf), ("定常状態", agg.steady_perf)):
        report.sub(label)
        if not records:
            report.line("  観測なし")
            continue
        pairs = Counter((r.key_hash, r.surface_id) for r in records)
        report.line(f"  異なり数（key_hash x surface_id）: {len(pairs)}")
        report.line(f"  異なり数（key_hash のみ）        : {len({r.key_hash for r in records})}")
        report.line(f"  異なり数（surface_id のみ）      : {len({r.surface_id for r in records})}")
        per_target: dict[str, set] = defaultdict(set)
        for record in records:
            per_target[record.target_id].add((record.key_hash, record.surface_id))
        for target_id, keys in sorted(per_target.items()):
            report.line(f"    {target_id}: 異なりキー {len(keys)} 個")
        report.line("  出現の多いキー（上位 10）:")
        for (key_hash, surface_id), count in pairs.most_common(10):
            report.line(f"    key_hash={key_hash} surface_id={surface_id}: {count} 回")


def render_seriko(report: Report, agg: Aggregation, section: str = "12") -> None:
    report.head(f"[{section}] seriko のループ発火・停止（要件 5.1 の傍証・窓 C の起点）")
    report.line("  活性アニメ本数を直接出すログは無い。以下は発火・停止 info! の収支からの")
    report.line("  **間接推定** であり、そのつもりで読むこと。")
    fires = sum(1 for e in agg.scan.seriko_events if e[1] == "fire")
    stops = sum(1 for e in agg.scan.seriko_events if e[1] == "stop")
    report.line(f"  発火 {fires} 件・停止 {stops} 件")
    timeline = active_animation_timeline(agg.scan)
    if timeline:
        counts = [c for _at, c in timeline]
        report.line(
            f"  推定活性本数の推移（全 scope 合算・**参考表示**）: "
            f"{fmt_stats([float(c) for c in counts], ' 本')}"
        )
        report.line(f"  末尾時点の推定活性本数（全 scope 合算）: {counts[-1]} 本")
        report.line(
            "  【判定はこの合算値を使わない】窓 C の条件 4 は判定対象系列の scope だけを"
            "数える（0.3.2）。条件 4 が実際に見た scope 別の値は"
            "「コマ適用間隔」の節に出る。"
        )
        per_scope = Counter(scope for _at, kind, scope, _a in agg.scan.seriko_events)
        report.line(
            "  scope 別の発火・停止の件数: "
            + "／".join(f"scope={s}: {c} 件" for s, c in sorted(per_scope.items()))
        )
    else:
        report.line("  発火・停止のログが 1 件もありません（RUST_LOG に seriko が乗っていない疑い）。")


# =============================================================================
# 合否判定（要件 4.2 の判定式⑴〜⑷・4.3・4.4／収束判定 要件 5.1・5.3）
# -----------------------------------------------------------------------------
# 【この節を貫く規律】観測が無いことを合格として読ませない（D7）。
# 判定式ごとに「支える観測集合が空のときどうなるか」を必ず 1 行で持たせ、レポートに出す。
# 恒真（観測が無いから 0 件）は合格ではなく判定不能である。
# =============================================================================

STATUS_PASS = "合格"
STATUS_FAIL = "不合格"
STATUS_INCONCLUSIVE = "判定不能"
STATUS_NOT_APPLICABLE = "適用外"


@dataclass
class FormulaResult:
    """判定式 1 本の結果。読み手が「何と何を比べて、いくつの観測でそうなったか」を追える形。"""

    tag: str  # ⑴ ⑵ ⑶ ⑷a ⑷b
    title: str
    applies_to: str  # 適用ビルド（要件 4.3 / 4.4）
    status: str
    measured: str  # 実測値
    threshold: str  # 比べた閾値（較正値名つき）
    calibration: tuple[str, ...]  # 使った較正値の名前
    observations: str  # 支える観測集合の大きさ
    empty_behavior: str  # 観測集合が空のときの挙動（D7）
    reasons: list[str] = field(default_factory=list)


def derive_exit_code(results: list[FormulaResult]) -> tuple[int, str]:
    """終了コードを決める。**不合格(1) は判定不能(2) より優先**（design.md「Error Handling」）。

    適用外しか無い場合は合格にせず判定不能にする（沈黙を合格として読ませない・D7）。
    """
    statuses = [r.status for r in results]
    if STATUS_FAIL in statuses:
        failed = "・".join(r.tag for r in results if r.status == STATUS_FAIL)
        return EXIT_FAIL, f"不合格（判定式 {failed} が確定的に不合格）"
    if STATUS_INCONCLUSIVE in statuses:
        unknown = "・".join(r.tag for r in results if r.status == STATUS_INCONCLUSIVE)
        return EXIT_INCONCLUSIVE, f"判定不能（判定式 {unknown} を判定できる観測がない）"
    if STATUS_PASS in statuses:
        return EXIT_OK, "合格（適用される判定式が全て合格）"
    return EXIT_INCONCLUSIVE, "判定不能（適用される判定式が 1 つも無い）"


# --- 定常状態の成立（判定式⑵⑶の前提）---------------------------------------


@dataclass
class SteadyState:
    ok: bool
    applies: int
    span_sec: float
    notes: list[str]


def steady_state_status(agg: "Aggregation") -> SteadyState:
    """定常区間が判定を支えられる厚みを持つか。

    【2.2→2.3 申し送りの核心】定常区間が空だと判定式⑵（catch-up 0 件）と⑶（確保 0 件）は
    「観測が無いから 0」で恒真になる。集計モードは全区間の集計＋警告で exit 0 が正しいが、
    判定モードは合格にしてはならない。
    """
    records = agg.steady_perf
    if not records:
        return SteadyState(
            ok=False,
            applies=0,
            span_sec=0.0,
            notes=[
                "定常状態に perf 行が 1 本もありません"
                f"（WARMUP_EXCLUDE_SEC={WARMUP_EXCLUDE_SEC:.0f} 秒が走行長に対して大きすぎるか、走行が短すぎます）。",
                "この状態では判定式⑵と⑶が「観測が無いから 0 件」で恒真になります。"
                "恒真を合格として読ませないため判定不能にします。",
            ],
        )
    span = (max(r.at for r in records) - agg.steady_from).total_seconds()
    notes: list[str] = []
    ok = True
    if len(records) < VERDICT_MIN_STEADY_APPLIES:
        ok = False
        notes.append(
            f"定常状態の適用が {len(records)} 回しかありません"
            f"（下限 VERDICT_MIN_STEADY_APPLIES={VERDICT_MIN_STEADY_APPLIES} 回）。"
        )
    if span < VERDICT_MIN_STEADY_SEC:
        ok = False
        notes.append(
            f"定常状態の時間幅が {span:.1f} 秒しかありません"
            f"（下限 VERDICT_MIN_STEADY_SEC={VERDICT_MIN_STEADY_SEC:.0f} 秒）。"
        )
    if not ok:
        notes.append(
            "薄すぎる定常区間では「0 件」が中身のある観測なのか観測不足なのか区別できません。"
        )
    return SteadyState(ok=ok, applies=len(records), span_sec=span, notes=notes)


# --- 判定式⑴ コマ適用間隔 ----------------------------------------------------


def vanished_series(
    agg: "Aggregation",
    table: dict[tuple[str, str], list[float]],
    limit: float,
) -> list[tuple[tuple[str, str], str]]:
    """判定窓で間隔が 1 本も残らなかった系列を、窓 A の p95 注記つきで返す。

    返すのは `(系列の鍵, 窓 A の p95 注記)` の並びである。除外の理由の文は呼び出し側の
    `judge_frame_interval` が組み、「その系列がどれだけ遅かったか」の注記を必ず添える。

    【なぜ要るか（この関数が塞ぐ穴）】
    `judge_window_intervals` が返す表は「判定窓の中で **隣接が 2 点そろった** 系列」しか
    鍵を持たない。ゆえに次の系列は、判定対象にも除外一覧にも現れない＝**誰にも数えられない**：

      * 判定窓（窓 C）で適用の隣接が全部落ちた系列（発火から離れている・区間に発火が挟まる）
      * FRAME_INTERVAL_SERIES_SCOPE に対応が無く、そもそも起点 f を持てない系列
      * 判定窓の中の適用が 1 回以下しかない系列（間隔は 0 本になる）

    どれも外れる条件は本 spec が直そうとしている鈍化そのものである。とくに 3 つ目は倒錯して
    いて、適用 2 回（間隔 1 本）の系列は FRAME_INTERVAL_MIN_SAMPLES で捕まるのに、適用 1 回の
    **もっと遅い** 系列はすり抜ける。遅いほど見逃されるという逆転を残してはならない。
    明示指定した系列（FRAME_INTERVAL_JUDGED_SERIES）がこの形で消えた走行は、
    `judge_frame_interval` の明示指定の関門が合格を止める（判定不能・#36）。この関数は
    走行の perf レコードそのものから「判定され得た系列」を数え直し、表に無い鍵を返す。
    呼び出し側は明示指定に無い系列だけを `excluded` に足す——**報告だけ** で合否は動かさない。

    【窓 A の p95 を併記する理由】
    消えた系列が「遅いから消えた（＝本 spec が追っている鈍化）」のか「速いが散発的なだけ
    （バルーンの書き換え等）」なのかは、判定窓の外＝窓 A（起動過渡のみ除外）を見ないと
    分からない。FRAME_INTERVAL_JUDGED_SERIES を将来見直すときにこの区別が要る。
    README §12 項目 1 は「その走行に現れた系列に対して指定が妥当か」を毎回この一覧で
    見直させるので、注記を落とすと材料なしの作業になる。ゆえに注記を返し、
    除外の理由に必ず添える。
    """
    lines: list[tuple[tuple[str, str], str]] = []
    for key in sorted({record.series_key for record in agg.steady_perf}):
        if key in table:
            continue
        window_a = agg.intervals_warmup.get(key) or []
        if window_a:
            p95_a = round(percentile(window_a, 0.95), FRAME_INTERVAL_COMPARE_DECIMALS)
            mean_a = sum(window_a) / len(window_a)
            mean_cap = FRAME_INTERVAL_MAX_WAIT_MS * FRAME_INTERVAL_MAX_MEAN_FACTOR
            note = (
                f"窓 A（起動過渡のみ除外）の p95 {p95_a:.{FRAME_INTERVAL_COMPARE_DECIMALS}f}ms"
                f"（{len(window_a)} 本・平均 {mean_a:.1f}ms）"
            )
            # 「遅くなったアニメ」と「もともと散発的な系列（バルーンの書き換え等）」の読み分けに、
            # 物差し（平均 vs 最大コマ待ち x MAX_MEAN_FACTOR）を併記する。
            # ただしこの物差しを超えた側では、両者は閾値だけでは区別できない。そこを
            # 断定すると、鈍化を「バルーンだから」と読み捨てる余地を作ってしまう。
            if mean_a > mean_cap:
                note += (
                    f" ＝ 平均が最大コマ待ち x FRAME_INTERVAL_MAX_MEAN_FACTOR={mean_cap:.0f}ms を"
                    "超える。この水準では「鈍化したアニメ」と「もともと散発的な系列"
                    "（バルーンの書き換え等）」を閾値だけでは区別できない"
                    "（どちらとも決めない。FRAME_INTERVAL_JUDGED_SERIES の明示指定で決めること）"
                )
            elif p95_a > limit:
                note += (
                    " ＝ コマ送りの水準（平均は最大コマ待ち x "
                    f"FRAME_INTERVAL_MAX_MEAN_FACTOR={mean_cap:.0f}ms の内側）でありながら"
                    f"上限 {limit:.{FRAME_INTERVAL_COMPARE_DECIMALS}f}ms を超えている"
                    "＝本 spec が追っている鈍化の疑いが濃い"
                )
            else:
                note += (
                    f" ＝ 上限 {limit:.{FRAME_INTERVAL_COMPARE_DECIMALS}f}ms の内側であり、"
                    "判定窓の絞り込みだけで消えたと読める"
                )
        else:
            note = "窓 A（起動過渡のみ除外）にも間隔が無い（定常状態の適用が 1 回だけ）"
        lines.append((key, note))
    return lines


def judge_frame_interval(agg: "Aggregation") -> FormulaResult:
    """⑴ コマ適用間隔の p95 ≦ 最大コマ待ち x（1＋許容率）。dev・release 両方（要件 4.3）。

    【task 3.2 の裁定】上限の土台はサイクル全長（172ms）ではなく **最大コマ待ち**（150ms）
    である。窓は「loop 抽選発火」を起点にサイクルの内側だけを切り出す（窓 C）。
    詳細は較正値バナーの FRAME_INTERVAL_MAX_WAIT_MS / FRAME_INTERVAL_WINDOW を参照。
    """
    # 上限は浮動小数点の積なので、丸めずに比べると表示上ちょうど上限の走行が
    # 「X ms > X ms」という食い違う根拠を出しうる。実測側も同じ桁へ丸めて比べ、
    # 同じ桁で表示する（FRAME_INTERVAL_COMPARE_DECIMALS）。
    limit = round(
        FRAME_INTERVAL_MAX_WAIT_MS * (1.0 + FRAME_INTERVAL_TOLERANCE),
        FRAME_INTERVAL_COMPARE_DECIMALS,
    )
    fmt = f".{FRAME_INTERVAL_COMPARE_DECIMALS}f"
    calibration = (
        "FRAME_INTERVAL_MAX_WAIT_MS",
        "FRAME_INTERVAL_CYCLE_SPAN_MS",
        "FRAME_INTERVAL_ANIMATION_WAITS_MS",
        "FRAME_INTERVAL_TOLERANCE",
        # 判定窓の条件 4。同じ鍵に 2 本のアニメが混ざった区間を落とす閾値であり、
        # ここが無いと上限の 4 倍のアニメが窓から消えて合格に化ける（fixture P13）。
        "FRAME_INTERVAL_IDLE_MAX_ACTIVE",
        "FRAME_INTERVAL_JUDGE_WINDOW",
        # 判定を系列ごとに行う（target へ畳まない）という粒度そのもの。合否の意味が
        # ここで決まるので、「使った較正値」に必ず出す（要件 4.5）。
        "FRAME_INTERVAL_JUDGE_GRANULARITY",
        # 系列と発火をつなぐ唯一の表。ここに無い系列は窓 C の間隔が 0 本になるので、
        # 「使った較正値」にも出しておく（要件 4.5・値の所在は冒頭バナー 1 箇所）。
        "FRAME_INTERVAL_SERIES_SCOPE",
        "FRAME_INTERVAL_SERIES_KEY",
        "FRAME_INTERVAL_JUDGED_SERIES",
        "FRAME_INTERVAL_MIN_SAMPLES",
        "FRAME_INTERVAL_MAX_MEAN_FACTOR",
        "FRAME_INTERVAL_EXCLUSION_BLOCKS_PASS",
        "FRAME_INTERVAL_COMPARE_DECIMALS",
        "PERCENTILE_METHOD",
    )
    empty_behavior = (
        "判定対象の系列が 1 つも残らなければ判定不能（間隔が無いことを合格として読ませない）。"
        "判定窓に間隔が 1 本も残らなかった系列も、間隔の表に鍵が立たないだけで「無かったこと」"
        "にはせず、走行の perf レコードから数え直して除外として名指しする（窓 A の p95 併記）。"
        "明示指定した系列が定常状態の perf 行を 1 本も出していない場合は、数え直す元の表にも"
        "現れないので、指定と実測を直接突き合わせて判定不能にする。"
        " さらに " + FRAME_INTERVAL_EXCLUSION_BLOCKS_PASS
        + " 鈍化したアニメほど出すコマ数が減って FRAME_INTERVAL_MIN_SAMPLES で落ちるため、"
        "除外を黙って合格に読み替えると本 spec が直そうとしている鈍化そのものを見逃す。"
    )
    threshold = (
        f"p95 <= {limit:{fmt}}ms"
        f"（FRAME_INTERVAL_MAX_WAIT_MS={FRAME_INTERVAL_MAX_WAIT_MS:.0f}ms x "
        f"(1 + FRAME_INTERVAL_TOLERANCE={FRAME_INTERVAL_TOLERANCE:.0%})"
        f"・比較と表示は小数点以下 {FRAME_INTERVAL_COMPARE_DECIMALS} 桁へ丸めて揃える）"
    )
    result = functools.partial(
        FormulaResult,
        tag="⑴",
        title="コマ適用間隔の p95",
        applies_to="dev・release",
        threshold=threshold,
        calibration=calibration,
        empty_behavior=empty_behavior,
    )
    reasons: list[str] = []

    table = agg.intervals_judge

    # 判定窓で間隔が 1 本も残らなかった系列（表に鍵が立たない＝誰にも数えられない系列）。
    # 表の鍵の集合ではなく、走行の perf レコードから「判定され得た系列」を数え直す。
    vanished = vanished_series(agg, table, limit)

    # 【明示指定の関門（D7 の解除条件の裏側）】明示指定した系列を **測れていない** 走行を
    # 合格にしてはならない。測れていない形は 2 つあり、どちらも黙って進む経路を持つ:
    #   (a) 定常状態の perf 行を 1 本も出していない（＝指定の空振り。RUST_LOG の絞り込みミスや
    #       面の呼称・対象 ID の変化で起きる。`vanished_series()` が数え直す元の表にすら
    #       現れないので、除外一覧にも判定対象にも出てこない）
    #   (b) 定常状態には現れるが、判定窓に間隔を 1 本も残していない
    # 他の系列がどれだけ上限内でも、対象と決めた系列を測れていないのだから合格ではない。
    # 理由は判定対象の絞り込みより **前** に集める（表が空でもこの理由が出るように）。
    steady_series = {record.series_key for record in agg.steady_perf}
    unmeasured: list[str] = []
    for key in FRAME_INTERVAL_JUDGED_SERIES:
        label = f"{key[0]} / surface_id={key[1]}"
        if key not in steady_series:
            unmeasured.append(
                f"{label}: 定常状態の perf 行が 1 本も無い（指定の空振り）。"
                "ログ水準の絞り込み・面の呼称・対象 ID の変化を疑うこと"
            )
        elif key not in table:
            window_a = agg.intervals_warmup.get(key) or []
            detail = (
                f"窓 A（起動過渡のみ除外）には {len(window_a)} 本ある"
                if window_a
                else "窓 A（起動過渡のみ除外）にも間隔が無い（定常状態の適用が 1 回だけ）"
            )
            unmeasured.append(
                f"{label}: 定常状態には現れるが判定窓に間隔が 1 本も残らない（{detail}）。"
                "発火が出ていない／FRAME_INTERVAL_SERIES_SCOPE の対応が無い／適用が発火から"
                f"FRAME_INTERVAL_CYCLE_SPAN_MS={FRAME_INTERVAL_CYCLE_SPAN_MS:.0f}ms 以上"
                "離れている／同じ鍵の上で 2 本以上のアニメが走り続けている"
                f"（推定活性アニメ本数が FRAME_INTERVAL_IDLE_MAX_ACTIVE="
                f"{FRAME_INTERVAL_IDLE_MAX_ACTIVE} 本を超える）、のいずれかを疑うこと"
            )
    if unmeasured:
        reasons.append(
            f"FRAME_INTERVAL_JUDGED_SERIES で明示指定した {len(unmeasured)} 系列を"
            "測れていません:"
        )
        reasons.extend(f"  - {text}" for text in unmeasured)

    judged: dict[tuple[str, str], list[float]] = {}
    excluded: list[str] = []
    #: 明示指定した系列のうち、間隔が FRAME_INTERVAL_MIN_SAMPLES に満たないもの。
    #: 判定はする（不合格なら不合格を返す）が、上限内でも合格は返さない。
    pinned_thin: list[str] = []
    for key, values in sorted(table.items(), key=lambda kv: -len(kv[1])):
        mean = sum(values) / len(values)
        label = f"{key[0]} / surface_id={key[1]}（{len(values)} 本・平均 {mean:.1f}ms）"
        if key not in FRAME_INTERVAL_JUDGED_SERIES:
            excluded.append(f"{label}: FRAME_INTERVAL_JUDGED_SERIES の明示指定に無い")
            continue
        judged[key] = values
        if len(values) < FRAME_INTERVAL_MIN_SAMPLES:
            # 【薄さは合格を止める】除外にすると「対象と決めた系列を測れていない」形になる。
            # そこで判定はさせたうえで（不合格は返る）、合格だけを止める。
            pinned_thin.append(
                f"{label}: 間隔が "
                f"FRAME_INTERVAL_MIN_SAMPLES={FRAME_INTERVAL_MIN_SAMPLES} 本に満たない"
            )

    # 判定窓で消えた系列も除外として名指しする（表に鍵が無いので上の走査には現れない）。
    # 明示指定した系列は関門の未観測に名指し済みなので、ここでは数えない。
    # 窓 A の注記（note）を捨てないこと: 消えた系列が「遅いから消えた」のか「速いが散発的な
    # だけ」なのかは窓 A の p95 を見ないと分からず、README §12 項目 1 の見直しの材料になる。
    for key, note in (v for v in vanished if v[0] not in FRAME_INTERVAL_JUDGED_SERIES):
        excluded.append(
            f"{key[0]} / surface_id={key[1]}（判定窓の間隔 0 本）: "
            f"FRAME_INTERVAL_JUDGED_SERIES の明示指定に無い。{note}"
        )

    if excluded:
        reasons.append("判定対象から外した系列:")
        reasons.extend(f"  - {text}" for text in excluded)

    # 【判定は系列ごと】target_id へ畳んで 1 本の p95 を採ってはならない。同一 target の
    # 複数系列を連結すると、遅い系列がまるごと速い系列の 5% の裾へ吸収され、スロー再生が
    # 合格に化ける（例: 3000 本 150ms ＋ 30 本 300ms → まとめた p95 は 150.0ms で「合格」）。
    # 要件 4.2⑴ が測るのは「あるアニメのコマ適用間隔 vs そのアニメの指定間隔」であり、
    # 人がスロー再生に気づくのは、隣の系列がどれだけ滑らかでも変わらない。
    # perf 行の surface_id は表示要求の基底 surface id なので、1 つの target が表情替えで
    # 複数の系列を正当に出す。「target あたり 1 系列」には縮められない。
    # まとめた p95 は参考表示としてだけ残す（FRAME_INTERVAL_JUDGE_GRANULARITY）。
    by_target: dict[str, list[tuple[str, list[float]]]] = defaultdict(list)
    for (target_id, surface_id), values in judged.items():
        by_target[target_id].append((surface_id, values))

    # 【順序が意味を持つ】確定的な違反（上限超過）を先に確定させる。除外による判定不能より
    # 不合格が優先する（design.md「Error Handling」）。
    measured_parts: list[str] = []
    failures: list[str] = []
    for target_id, entries in sorted(by_target.items()):
        pooled: list[float] = []
        for surface_id, values in sorted(entries, key=lambda entry: entry[0]):
            pooled.extend(values)
            p95 = round(percentile(values, 0.95), FRAME_INTERVAL_COMPARE_DECIMALS)
            mark = "OK" if p95 <= limit else "超過"
            # 判定した系列にも、除外した系列と同じ密度で実測を並べる（要件 4.2⑴ の根拠）。
            # 除外側だけが n・最小・p50・p95・最大・平均を出していた非対称が、
            # まとめた p95 に吸収された系列を「読めば分かる」はずの位置から消していた。
            reasons.append(
                f"系列 {target_id} / surface_id={surface_id}: "
                f"{fmt_stats(values, 'ms', FRAME_INTERVAL_COMPARE_DECIMALS)} → "
                f"p95 {p95:{fmt}}ms vs 上限 {limit:{fmt}}ms（{mark}）"
            )
            measured_parts.append(
                f"{target_id}/surface_id={surface_id}: p95={p95:{fmt}}ms（{len(values)} 本）"
            )
            if p95 > limit:
                failures.append(
                    f"{target_id} / surface_id={surface_id}"
                    f"（p95 {p95:{fmt}}ms > {limit:{fmt}}ms）"
                )
        pooled_p95 = round(percentile(pooled, 0.95), FRAME_INTERVAL_COMPARE_DECIMALS)
        reasons.append(
            f"  （参考・判定には使わない）対象 {target_id} の {len(entries)} 系列を"
            f"まとめた p95 {pooled_p95:{fmt}}ms（{len(pooled)} 本）"
        )

    total = sum(len(v) for v in judged.values())
    observations = (
        f"判定対象 {len(judged)} 系列・間隔 {total} 本（対象 {len(by_target)} 個）"
        "／判定は系列ごと（target 別のまとめは参考表示）"
    )
    if excluded:
        observations += f"／判定対象から外した系列 {len(excluded)} 本（根拠に列挙）"

    if failures:
        return result(
            status=STATUS_FAIL,
            measured="  ".join(measured_parts),
            observations=observations,
            reasons=reasons + [f"上限を超えた系列: {'・'.join(failures)}"],
        )

    # 【不合格が先】未観測は関門で集めるだけにし、上限越えを確かめた後で判定不能にする（#8）。
    if unmeasured:
        reasons.append(
            "明示指定した対象を測れていないので、他の系列が上限内でも走行の合格としては"
            "読ませません（判定不能）。明示指定は all-or-nothing であり、"
            "指定した系列が観測されていることまで含めて初めて合格が意味を持ちます。"
        )
        return result(
            status=STATUS_INCONCLUSIVE,
            measured=f"明示指定 {len(unmeasured)} 系列を測れていない",
            observations=(
                f"判定窓の系列 {len(table)} 本／明示指定 "
                f"{len(FRAME_INTERVAL_JUDGED_SERIES)} 系列のうち "
                f"{len(unmeasured)} 系列が未計測"
            ),
            reasons=reasons,
        )

    # 明示指定した系列の観測が薄すぎるときは合格を返さない（不合格は上で既に返している）。
    # 【なぜ「除外」ではなく「合格だけ止める」か】明示指定を除外へ落とすと判定対象が空になり、
    # 上限超過が出ていてもそれを見る前に判定不能へ倒れる。不合格は判定不能に優先するので、
    # 判定はさせたうえで合格だけを止めるのが正しい順序である。
    if pinned_thin:
        reasons.append("明示指定した系列のうち、観測が薄いもの:")
        reasons.extend(f"  - {text}" for text in pinned_thin)
        reasons.append(
            f"FRAME_INTERVAL_MIN_SAMPLES={FRAME_INTERVAL_MIN_SAMPLES} 本に満たない系列の p95 は"
            "「2 番目に悪い値」程度の粗さしかありません。上限内であっても合格としては"
            "読ませません（判定不能）。鈍化した系列ほど窓に残る間隔が減るため、"
            "この経路は本 spec が追っている鈍化そのものと同じ向きに効きます。"
        )
        return result(
            status=STATUS_INCONCLUSIVE,
            measured="  ".join(measured_parts)
            + f"（ただし明示指定 {len(pinned_thin)} 系列の観測が薄い）",
            observations=observations,
            reasons=reasons,
        )

    return result(
        status=STATUS_PASS,
        measured="  ".join(measured_parts),
        observations=observations,
        reasons=reasons,
    )


# --- 判定式⑵ 進行境界スキップ（catch-up）------------------------------------


def judge_catchup(agg: "Aggregation", steady: SteadyState) -> FormulaResult:
    """⑵ 定常状態の catch-up 件数 = 0。dev・release 両方に適用（要件 4.3）。"""
    calibration = (
        "WARMUP_EXCLUDE_SEC",
        "VERDICT_MIN_STEADY_APPLIES",
        "VERDICT_MIN_STEADY_SEC",
        "J_CATCHUP_TICKER_MESSAGE",
        "J_CATCHUP_LOOP_MESSAGE",
    )
    empty_behavior = (
        "定常区間が空（または薄すぎる）なら「0 件」が恒真になるため判定不能。合格にしない。"
    )
    threshold = "定常状態の catch-up 件数 = 0 件"

    in_steady = agg.steady_catchup
    undated = [e for e in agg.scan.catchup if e[0] is None]
    reasons = [
        f"全区間の catch-up: {len(agg.scan.catchup)} 件"
        f"（うち定常状態 {len(in_steady)} 件・時刻を読めない行 {len(undated)} 件）",
        "数え方: 長い文言（loop_ticker）を先に判定してから短い文言を数える（二重計上の罠）。",
    ]

    # 確定的な違反が 1 件でもあれば不合格（判定不能より優先）。
    if in_steady:
        counts: Counter = Counter((kind, target) for _at, kind, target in in_steady)
        for (kind, target), count in sorted(counts.items()):
            reasons.append(f"  文言={kind}  lane={target}: {count} 件")
        return FormulaResult(
            tag="⑵",
            title="定常状態の進行境界スキップ（catch-up）件数",
            applies_to="dev・release",
            status=STATUS_FAIL,
            measured=f"{len(in_steady)} 件",
            threshold=threshold,
            calibration=calibration,
            observations=f"定常状態の適用 {steady.applies} 回・時間幅 {steady.span_sec:.1f} 秒",
            empty_behavior=empty_behavior,
            reasons=reasons,
        )

    if not steady.ok:
        return FormulaResult(
            tag="⑵",
            title="定常状態の進行境界スキップ（catch-up）件数",
            applies_to="dev・release",
            status=STATUS_INCONCLUSIVE,
            measured="0 件（ただし恒真）",
            threshold=threshold,
            calibration=calibration,
            observations=f"定常状態の適用 {steady.applies} 回・時間幅 {steady.span_sec:.1f} 秒",
            empty_behavior=empty_behavior,
            reasons=reasons + steady.notes,
        )

    if undated:
        return FormulaResult(
            tag="⑵",
            title="定常状態の進行境界スキップ（catch-up）件数",
            applies_to="dev・release",
            status=STATUS_INCONCLUSIVE,
            measured=f"定常状態 0 件・時刻不明 {len(undated)} 件",
            threshold=threshold,
            calibration=calibration,
            observations=f"定常状態の適用 {steady.applies} 回・時間幅 {steady.span_sec:.1f} 秒",
            empty_behavior=empty_behavior,
            reasons=reasons
            + [
                "時刻を読めない catch-up 行があり、定常状態の内か外かを決められません。"
                "定常状態 0 件と言い切れないため判定不能にします。",
            ],
        )

    return FormulaResult(
        tag="⑵",
        title="定常状態の進行境界スキップ（catch-up）件数",
        applies_to="dev・release",
        status=STATUS_PASS,
        measured="0 件",
        threshold=threshold,
        calibration=calibration,
        observations=f"定常状態の適用 {steady.applies} 回・時間幅 {steady.span_sec:.1f} 秒",
        empty_behavior=empty_behavior,
        reasons=reasons,
    )


# --- 判定式⑶ 表示用バッファの新規確保 ----------------------------------------


def judge_allocations(agg: "Aggregation", steady: SteadyState) -> FormulaResult:
    """⑶ 定常状態の alloc_* 合計 = 0。dev・release 両方に適用（要件 4.3）。"""
    calibration = (
        "WARMUP_EXCLUDE_SEC",
        "VERDICT_MIN_STEADY_APPLIES",
        "VERDICT_MIN_STEADY_SEC",
        "J_PERF_ALLOC_FIELDS",
    )
    empty_behavior = (
        "定常区間が空（または薄すぎる）なら「合計 0」が恒真になるため判定不能。合格にしない。"
    )
    threshold = "定常状態の alloc_* 合計 = 0"
    observations = f"定常状態の適用 {steady.applies} 回・時間幅 {steady.span_sec:.1f} 秒"

    per_field = {
        name: sum(r.allocs[name] for r in agg.steady_perf) for name in J_PERF_ALLOC_FIELDS
    }
    total = sum(per_field.values())
    reasons = [
        "内訳（定常状態）: "
        + "  ".join(f"{name}={value}" for name, value in per_field.items()),
    ]

    if total > 0:
        offenders = [
            r for r in agg.steady_perf if any(r.allocs[n] > 0 for n in J_PERF_ALLOC_FIELDS)
        ]
        reasons.append(f"確保が起きた適用: {len(offenders)} 回（最初の 5 件を示す）")
        for record in offenders[:5]:
            detail = " ".join(
                f"{n}={record.allocs[n]}" for n in J_PERF_ALLOC_FIELDS if record.allocs[n] > 0
            )
            reasons.append(
                f"  {record.line_no} 行目 {record.at.isoformat()} "
                f"{record.target_id} / surface_id={record.surface_id}: {detail}"
            )
        return FormulaResult(
            tag="⑶",
            title="定常状態の表示用バッファ新規確保",
            applies_to="dev・release",
            status=STATUS_FAIL,
            measured=f"合計 {total}",
            threshold=threshold,
            calibration=calibration,
            observations=observations,
            empty_behavior=empty_behavior,
            reasons=reasons,
        )

    if not steady.ok:
        return FormulaResult(
            tag="⑶",
            title="定常状態の表示用バッファ新規確保",
            applies_to="dev・release",
            status=STATUS_INCONCLUSIVE,
            measured="合計 0（ただし恒真）",
            threshold=threshold,
            calibration=calibration,
            observations=observations,
            empty_behavior=empty_behavior,
            reasons=reasons + steady.notes,
        )

    return FormulaResult(
        tag="⑶",
        title="定常状態の表示用バッファ新規確保",
        applies_to="dev・release",
        status=STATUS_PASS,
        measured="合計 0",
        threshold=threshold,
        calibration=calibration,
        observations=observations,
        empty_behavior=empty_behavior,
        reasons=reasons,
    )


# --- 収束判定（要件 5.1・5.3）------------------------------------------------


@dataclass
class Convergence:
    """CPU 時系列が頭打ちへ収束したか、単調上昇を続けるか。"""

    verdict: str  # CONVERGENCE_SETTLED / CONVERGENCE_RISING / CONVERGENCE_UNKNOWN のいずれか
    slope: float | None
    window_means: list[tuple[int, int, float, datetime, datetime]]
    diff: float | None
    notes: list[str]


CONVERGENCE_SETTLED = "頭打ち（定常到達）"
CONVERGENCE_RISING = "単調上昇（未知機序候補）"
CONVERGENCE_UNKNOWN = "判定不能"


def judge_convergence(agg: "Aggregation") -> Convergence:
    """design.md「収束判定」の定義をそのまま実装する。

        ウォームアップ除外後の CPU 時系列を窓分割し、
        後半窓の回帰傾き <= 上限 かつ 末尾窓平均 − 中間窓平均 <= 上限 なら「頭打ち」、
        いずれか超過なら「単調上昇（未知機序候補）」。
    """
    steady = agg.steady_cpu
    need = CONVERGENCE_MIN_SAMPLES_PER_WINDOW * CONVERGENCE_WINDOW_COUNT
    if len(steady) < need:
        return Convergence(
            verdict=CONVERGENCE_UNKNOWN,
            slope=None,
            window_means=[],
            diff=None,
            notes=[
                f"定常状態の CPU 採取点が {len(steady)} 点しかなく、"
                f"{CONVERGENCE_WINDOW_COUNT} 窓 x "
                f"CONVERGENCE_MIN_SAMPLES_PER_WINDOW={CONVERGENCE_MIN_SAMPLES_PER_WINDOW} "
                f"= {need} 点に届きません。",
                "窓を作れない時系列から収束の有無は読めません（観測不足を収束と読ませない）。",
            ],
        )

    windows = split_windows(steady, CONVERGENCE_WINDOW_COUNT)
    means = [
        (
            i + 1,
            len(chunk),
            sum(s.percent for s in chunk) / len(chunk),
            chunk[0].at,
            chunk[-1].at,
        )
        for i, chunk in enumerate(windows)
        if chunk
    ]
    latter: list[CpuSample] = []
    for i, chunk in enumerate(windows):
        if i + 1 >= CONVERGENCE_SLOPE_WINDOW_FROM:
            latter.extend(chunk)
    slope = regression_slope_per_min(latter)
    tail_mean = means[-1][2]
    middle = next(
        (m for m in means if m[0] == CONVERGENCE_MIDDLE_WINDOW_INDEX), None
    )
    notes = [
        f"窓の切り方: {CONVERGENCE_WINDOW_SPLIT}（{CONVERGENCE_WINDOW_COUNT} 窓）",
        f"傾きの求め方: {CONVERGENCE_SLOPE_METHOD}"
        f"・対象は 窓{CONVERGENCE_SLOPE_WINDOW_FROM}〜窓{CONVERGENCE_WINDOW_COUNT}（{len(latter)} 点）",
    ]
    if middle is None or slope is None:
        notes.append(
            "後半窓の回帰または中間窓の平均を出せません（時刻が 1 点に潰れている等）。"
        )
        return Convergence(CONVERGENCE_UNKNOWN, slope, means, None, notes)

    diff = tail_mean - middle[2]
    slope_ok = slope <= CONVERGENCE_SLOPE_MAX_PCT_PER_MIN
    diff_ok = diff <= CONVERGENCE_WINDOW_DIFF_MAX_PCT
    notes.append(
        f"後半窓の回帰傾き {slope:+.4f} %/分 vs 上限 "
        f"CONVERGENCE_SLOPE_MAX_PCT_PER_MIN={CONVERGENCE_SLOPE_MAX_PCT_PER_MIN}"
        f" → {'以内' if slope_ok else '超過'}"
    )
    notes.append(
        f"末尾窓平均 {tail_mean:.2f}% − 中間窓（窓{CONVERGENCE_MIDDLE_WINDOW_INDEX}）平均 "
        f"{middle[2]:.2f}% = {diff:+.2f}% vs 上限 "
        f"CONVERGENCE_WINDOW_DIFF_MAX_PCT={CONVERGENCE_WINDOW_DIFF_MAX_PCT}"
        f" → {'以内' if diff_ok else '超過'}"
    )
    verdict = CONVERGENCE_SETTLED if (slope_ok and diff_ok) else CONVERGENCE_RISING
    return Convergence(verdict, slope, means, diff, notes)


# --- 判定式⑷ アイドル CPU（release のみ・要件 4.3/4.4）-----------------------


def judge_idle_cpu(
    agg: "Aggregation", build: str, convergence: Convergence, meta_profile: str | None
) -> list[FormulaResult]:
    """⑷ アイドル CPU < 3.0% かつ 20 分超で単調上昇しない。**release のみ**（要件 4.4）。

    前半（閾値）と後半（20 分超で単調上昇しない）を別々の結果として返す。両者は成立条件が
    違うためひとまとめにすると「短時間走行なのに長時間の性質を確かめた」と読まれてしまう。
    """
    calibration_a = (
        "IDLE_CPU_MAX_RELEASE_PCT",
        "IDLE_CPU_STATISTIC",
        "WARMUP_EXCLUDE_SEC",
        "VERDICT_MIN_CPU_SAMPLES",
    )
    calibration_b = (
        "LONG_RUN_MIN_SPAN_SEC",
        "HOUR_RUN_MIN_SPAN_SEC",
        "CONVERGENCE_WINDOW_COUNT",
        "CONVERGENCE_WINDOW_SPLIT",
        "CONVERGENCE_SLOPE_METHOD",
        "CONVERGENCE_SLOPE_MAX_PCT_PER_MIN",
        "CONVERGENCE_WINDOW_DIFF_MAX_PCT",
        "CONVERGENCE_MIN_SAMPLES_PER_WINDOW",
    )
    empty_a = "定常状態の CPU 採取点が下限に満たなければ判定不能（無観測を合格にしない）。"
    empty_b = (
        "20 分超に満たない走行では適用外（終了コードに寄与しない）。"
        "ただし profile=long の走行が 20 分に届かない場合（profile=hour は 55 分に届かない場合）は"
        "途中で切れた走行として判定不能。"
        "この分岐は profile に依存するため、判定モードは run-meta.txt の profile が short／long／hour でない入力を"
        "読み込み時点で判定不能(2) として拒む（適用外へ黙って落とさない）。"
    )

    steady = agg.steady_cpu
    span = (steady[-1].at - steady[0].at).total_seconds() if len(steady) >= 2 else 0.0

    if build != "release":
        note = (
            "要件 4.4: dev ビルドには CPU の数値目標を課さない"
            "（要件 4.3 の判定式⑴〜⑶のみ適用）。適用外は合格ではなく、終了コードに寄与しない。"
        )
        return [
            FormulaResult(
                tag="⑷a",
                title="アイドル CPU（1 コア換算）",
                applies_to="release のみ",
                status=STATUS_NOT_APPLICABLE,
                measured=(
                    f"参考値 平均 {sum(s.percent for s in steady) / len(steady):.2f}%"
                    if steady
                    else "参考値なし"
                ),
                threshold=f"< {IDLE_CPU_MAX_RELEASE_PCT}%（release のみ）",
                calibration=calibration_a,
                observations=f"定常状態の CPU 採取点 {len(steady)} 点",
                empty_behavior=empty_a,
                reasons=[note, f"本走行のビルド種別: {build}"],
            ),
            FormulaResult(
                tag="⑷b",
                title="20 分超で単調上昇しない",
                applies_to="release のみ",
                status=STATUS_NOT_APPLICABLE,
                measured=f"参考値 収束判定={convergence.verdict}",
                threshold="収束判定が「頭打ち」であること",
                calibration=calibration_b,
                observations=f"定常状態の CPU 採取点 {len(steady)} 点・時間幅 {span:.0f} 秒",
                empty_behavior=empty_b,
                reasons=[note, f"本走行のビルド種別: {build}"],
            ),
        ]

    # ---- ⑷a 閾値の半分 ----
    if len(steady) < VERDICT_MIN_CPU_SAMPLES:
        first = FormulaResult(
            tag="⑷a",
            title="アイドル CPU（1 コア換算）",
            applies_to="release のみ",
            status=STATUS_INCONCLUSIVE,
            measured="観測不足",
            threshold=f"< {IDLE_CPU_MAX_RELEASE_PCT}%",
            calibration=calibration_a,
            observations=f"定常状態の CPU 採取点 {len(steady)} 点",
            empty_behavior=empty_a,
            reasons=[
                f"定常状態の CPU 採取点が {len(steady)} 点しかありません"
                f"（下限 VERDICT_MIN_CPU_SAMPLES={VERDICT_MIN_CPU_SAMPLES} 点）。",
                "起動過渡を除いた区間に観測が無い走行から、アイドル CPU は読めません。",
            ],
        )
    else:
        values = [s.percent for s in steady]
        mean = sum(values) / len(values)
        ok = mean < IDLE_CPU_MAX_RELEASE_PCT
        first = FormulaResult(
            tag="⑷a",
            title="アイドル CPU（1 コア換算）",
            applies_to="release のみ",
            status=STATUS_PASS if ok else STATUS_FAIL,
            measured=f"平均 {mean:.2f}%",
            threshold=(
                f"< {IDLE_CPU_MAX_RELEASE_PCT}%"
                f"（IDLE_CPU_MAX_RELEASE_PCT・比べる量は {IDLE_CPU_STATISTIC}）"
            ),
            calibration=calibration_a,
            observations=f"定常状態の CPU 採取点 {len(steady)} 点・時間幅 {span:.0f} 秒",
            empty_behavior=empty_a,
            reasons=[
                f"定常状態の CPU: {fmt_stats(values, '%')}",
                "1 行は約 1 秒幅の瞬時値であり刻み幅の平均ではない（2.1→2.4 申し送り）。",
                "【読み方の注意】平均は 1 回の長い非アイドル区間に引きずられる"
                "（分位点と違って裾に強くない）。CPU の窓は判定式⑴の窓 C と違って"
                "talk 再生区間を落としていない（会話中の負荷も込みの定常値である）ので、"
                "上の p50 と平均を必ず突き合わせること。"
                "両者が離れていたら、比べる量ではなく窓の切り方を疑う。",
            ]
            + (
                []
                if ok
                else [
                    f"平均 {mean:.2f}% が上限 {IDLE_CPU_MAX_RELEASE_PCT}% を下回っていません。"
                    "要件 4.6 に従い残る最大内訳を特定して是正へ戻ること。",
                ]
            ),
        )

    # ---- ⑷b 20 分超で単調上昇しない ----
    declared_profile = (meta_profile or "").strip().lower()
    required_span = PROFILE_MIN_SPAN_SEC.get(declared_profile)
    long_enough = span >= LONG_RUN_MIN_SPAN_SEC and (required_span is None or span >= required_span)
    observations_b = f"定常状態の CPU 採取点 {len(steady)} 点・時間幅 {span:.0f} 秒"
    if not long_enough:
        if required_span is not None:
            span_name = PROFILE_MIN_SPAN_NAME[declared_profile]
            second = FormulaResult(
                tag="⑷b",
                title="20 分超で単調上昇しない",
                applies_to="release のみ",
                status=STATUS_INCONCLUSIVE,
                measured=f"収束判定={convergence.verdict}",
                threshold=f"時間幅 >= {span_name}={required_span:.0f} 秒",
                calibration=calibration_b,
                observations=observations_b,
                empty_behavior=empty_b,
                reasons=[
                    f"run-meta.txt の profile は {declared_profile} ですが、定常状態の CPU 時系列は "
                    f"{span:.0f} 秒しかありません（必要 {required_span:.0f} 秒）。",
                    "途中で切れた長時間走行とみなします。"
                    "短い走行を「長時間の性質を確かめた」と読ませないため判定不能にします。",
                ],
            )
        else:
            second = FormulaResult(
                tag="⑷b",
                title="20 分超で単調上昇しない",
                applies_to="release のみ・長時間水準（20 分超）のみ",
                status=STATUS_NOT_APPLICABLE,
                measured=f"参考値 収束判定={convergence.verdict}",
                threshold=f"時間幅 >= LONG_RUN_MIN_SPAN_SEC={LONG_RUN_MIN_SPAN_SEC:.0f} 秒",
                calibration=calibration_b,
                observations=observations_b,
                empty_behavior=empty_b,
                reasons=[
                    f"本走行の定常状態は {span:.0f} 秒で、20 分超の性質を確かめられません。",
                    "design.md Flow 1: 長時間水準はベースライン（第 1 段）と最終合格判定"
                    "（第 4 段）の 2 回のみで、中間の是正ループは短時間水準で回す。"
                    "したがって短時間走行では本判定は適用外とし、終了コードに寄与させない。",
                    "【未検証であることの明示】この走行は 20 分超で単調上昇しないことを"
                    "確かめていない。長時間水準の判定は recompose-budget の task 7.2 が行う。",
                    "上の参考値は収束判定（要件 5.1）の結果であって、⑷後半の合格ではない。",
                ],
            )
    else:
        status = {
            CONVERGENCE_SETTLED: STATUS_PASS,
            CONVERGENCE_RISING: STATUS_FAIL,
            CONVERGENCE_UNKNOWN: STATUS_INCONCLUSIVE,
        }[convergence.verdict]
        reasons = [f"収束判定: {convergence.verdict}"] + convergence.notes
        if status == STATUS_FAIL:
            reasons.append(
                "要件 5.2: 頭打ちに収束しない場合は未知の機序として実測データを添えて記録し、"
                "本 spec の範囲で是正可能かを判定のうえ、範囲外なら独立した課題として起票する。"
            )
        second = FormulaResult(
            tag="⑷b",
            title="20 分超で単調上昇しない",
            applies_to="release のみ・長時間水準（20 分超）のみ",
            status=status,
            measured=f"収束判定={convergence.verdict}",
            threshold=(
                f"傾き <= {CONVERGENCE_SLOPE_MAX_PCT_PER_MIN} %/分 かつ "
                f"末尾窓平均 − 中間窓平均 <= {CONVERGENCE_WINDOW_DIFF_MAX_PCT}%"
            ),
            calibration=calibration_b,
            observations=observations_b,
            empty_behavior=empty_b,
            reasons=reasons,
        )
    return [first, second]


# --- 傍証: seriko の発火・停止（要件 5.1 の但し書き）--------------------------


def render_convergence(report: Report, agg: "Aggregation", convergence: Convergence) -> None:
    report.head("[6] 収束判定（要件 5.1・根拠は較正値つき＝要件 5.3）")
    report.line("  定義（design.md「収束判定」）: ウォームアップ除外後の CPU 時系列を窓分割し、")
    report.line("  後半窓の回帰傾き <= 上限 かつ 末尾窓平均 − 中間窓平均 <= 上限 なら「頭打ち」、")
    report.line("  いずれか超過なら「単調上昇（未知機序候補）」。")
    report.line("")
    report.line(f"  判定: {convergence.verdict}")
    for note in convergence.notes:
        report.line(f"    - {note}")
    if convergence.window_means:
        report.sub("窓別平均")
        tail_index = convergence.window_means[-1][0]
        for index, count, mean, first, last in convergence.window_means:
            mark = []
            if index == CONVERGENCE_MIDDLE_WINDOW_INDEX:
                mark.append("中間窓")
            if index == tail_index:
                mark.append("末尾窓")
            if index >= CONVERGENCE_SLOPE_WINDOW_FROM:
                mark.append("後半窓")
            report.line(
                f"  窓{index}: n={count}  平均={mean:.2f}%  "
                f"（{first.strftime('%H:%M:%S')} 〜 {last.strftime('%H:%M:%S')}）"
                + (f"  ← {'・'.join(mark)}" if mark else "")
            )

    report.sub("傍証: seriko のループ発火・停止の窓別件数")
    report.line("  【重要】活性アニメの集合サイズを直接出すログは存在しない。以下は発火・停止")
    report.line("  info! の件数であり、活性集合の大きさは**間接推定**にとどまる（そのつもりで読むこと）。")
    windows = split_windows(agg.steady_cpu, CONVERGENCE_WINDOW_COUNT)
    total_fire = sum(1 for _at, kind, _s, _a in agg.scan.seriko_events if kind == "fire")
    total_stop = sum(1 for _at, kind, _s, _a in agg.scan.seriko_events if kind == "stop")
    undated = sum(1 for at, _kind, _s, _a in agg.scan.seriko_events if at is None)
    if not any(windows):
        report.line("  定常状態の CPU 採取点が無いため窓を作れません。")
        report.line(
            f"  （全区間の合計は 発火 {total_fire} 件・停止 {total_stop} 件＝[8.8] と同じ数え方）"
        )
        return
    attributed_fire = 0
    attributed_stop = 0
    for i, chunk in enumerate(windows, start=1):
        if not chunk:
            continue
        start, end = chunk[0].at, chunk[-1].at
        fires = sum(
            1 for at, kind, _s, _a in agg.scan.seriko_events
            if kind == "fire" and at is not None and start <= at <= end
        )
        stops = sum(
            1 for at, kind, _s, _a in agg.scan.seriko_events
            if kind == "stop" and at is not None and start <= at <= end
        )
        attributed_fire += fires
        attributed_stop += stops
        report.line(
            f"  窓{i}（{start.strftime('%H:%M:%S')} 〜 {end.strftime('%H:%M:%S')}）: "
            f"発火 {fires} 件・停止 {stops} 件・収支 {fires - stops:+d}"
        )

    # 【突合を出す】窓の境界は「各窓の最初と最後の CPU 採取点の時刻」なので、窓と窓の隙間や
    # 定常状態の CPU 採取範囲の外に落ちた発火・停止はどの窓にも入らない。突合を書かないと、
    # 上の窓別件数の合計と [8.8] の全体件数が黙って食い違って見える。
    report.line("")
    report.line("  窓別件数と全体件数の突合（窓の境界＝各窓の最初と最後の CPU 採取点の時刻）:")
    report.line(
        f"    発火: 窓に入った {attributed_fire} 件 / 全体 {total_fire} 件 → "
        f"どの窓にも入らなかった {total_fire - attributed_fire} 件"
    )
    report.line(
        f"    停止: 窓に入った {attributed_stop} 件 / 全体 {total_stop} 件 → "
        f"どの窓にも入らなかった {total_stop - attributed_stop} 件"
    )
    report.line(f"    うち時刻を読めなかった行: {undated} 件（時刻が無いのでどの窓にも入らない）")
    report.line("    窓に入らない残りの内訳: 定常状態の最初の採取点より前／最後の採取点より後／")
    report.line(
        f"    窓と窓の隙間（隣り合う CPU 採取点の間＝ふつうは約 "
        f"{CPU_SAMPLE_INTERVAL_EXPECTED_SEC:.0f} 秒・cpu.csv に欠測があればそれより長い）。"
    )
    report.line("    窓別件数は傍証であり、全体件数と一致しないのは上の理由による（数え落としではない）。")


def render_verdict(report: Report, results: list[FormulaResult]) -> None:
    report.head("[5] 判定結果（要件 4.2 の判定式⑴〜⑷・適用範囲は要件 4.3 / 4.4）")
    report.line("  判定の語: 合格／不合格／判定不能（観測が無い・足りない）／適用外（この走行の対象外）")
    report.line("  適用外は合格ではない。終了コードにも寄与しない。")
    for result in results:
        report.sub(f"{result.tag} {result.title}  →  {result.status}")
        report.line(f"  適用ビルド : {result.applies_to}")
        report.line(f"  実測値     : {result.measured}")
        report.line(f"  比べた閾値 : {result.threshold}")
        report.line(f"  観測集合   : {result.observations}")
        report.line(f"  空のときは : {result.empty_behavior}")
        report.line(f"  使った較正値: {', '.join(result.calibration)}")
        if result.reasons:
            report.line("  根拠:")
            for reason in result.reasons:
                report.line(f"    {reason}")


# =============================================================================
# 必要ログ種の検査（要件 2.5）
# =============================================================================


def check_required(scan: LogScan, run_log: Path) -> None:
    """必要ログ種の関門（CPU の採取点が 0 の cpu.csv は `read_cpu_csv` が先に断る）。"""
    missing: list[str] = []
    if not scan.perf:
        missing.append(
            f"no perf summary line (message {ascii(J_PERF_LINE_MESSAGE)}); "
            "RUST_LOG may lack areka_emo_present=debug"
        )
    if scan.show_count == 0:
        missing.append(f"no show line (message {ascii(J_SHOW_LINE_MESSAGE)})")
    if missing:
        raise inconclusive(
            f"required log kinds are missing ({run_log}; requirement 2.5)",
            missing,
        )


# =============================================================================
# 入力の読み込み（集計モードと判定モードで共通）
# =============================================================================


@dataclass
class Inputs:
    run_log: Path
    cpu_csv: Path
    meta_path: Path
    sections: list
    scan: LogScan
    cpu: list[CpuSample]
    agg: "Aggregation"
    build: str | None
    profile: str | None


def load_inputs(args: argparse.Namespace, require_build: bool) -> Inputs:
    """3 つの入力を読み、必要ログ種を検査して集計まで済ませる。

    `require_build` は判定モード用。どの判定式を適用するかがビルド種別で変わる（要件 4.3/4.4）
    ため、判定モードでは推定に頼らず明示を求める。
    """
    run_log = Path(args.run_log)
    cpu_csv = Path(args.cpu_csv)
    meta_given = args.meta is not None
    meta_path = Path(args.meta) if meta_given else cpu_csv.parent / "run-meta.txt"

    if require_build and not args.build:
        raise bad_input(
            "verdict mode needs --build dev|release",
            [
                "requirements 4.3/4.4: the formulas depend on the build (1-3 both, 4 release only)",
                "guessing the build from run-meta.txt would let a mix-up pass silently",
            ],
        )

    for path, what in ((run_log, "run log"), (cpu_csv, "CPU series")):
        if not path.is_file():
            raise bad_input(f"{what} file not found: {path}")
    if not meta_path.is_file():
        # 明示指定されたパスが無いのは引数の誤り（3）。自動探索で見つからないのは
        # 走行に条件ファイルが無いということ＝欠落（2）。両者は直し方が違うので分ける。
        if meta_given:
            raise bad_input(f"--meta file not found: {meta_path}")
        raise inconclusive(
            f"run-meta.txt not found: {meta_path}",
            [
                "requirement 4.5 needs the machine conditions in the report",
                "it is looked up next to cpu.csv; pass --meta <path> if it is elsewhere",
            ],
        )

    sections = read_run_meta(meta_path)
    scan = scan_log(run_log)
    cpu = read_cpu_csv(
        cpu_csv, J_CPU_CSV_HEADER, inconclusive,
        broken_note=" (requirement 2.5)", read_fail=bad_input,
    )
    check_required(scan, run_log)

    meta_build = meta_lookup(sections, "build")
    build = args.build or meta_build
    if args.build and meta_build and args.build != meta_build:
        raise bad_input(
            "--build differs from run-meta.txt build (logs of another run?)",
            [f"--build = {args.build}", f"run-meta.txt build = {meta_build}"],
        )

    meta_profile = meta_lookup(sections, "profile")
    if require_build and (meta_profile or "").strip().lower() not in KNOWN_PROFILES:
        # 【黙って適用外へ落とさない】判定式⑷b は「20 分に届かない走行は適用外。ただし profile=long なら
        # 途中で切れた長時間走行として判定不能」と決めている。profile が無い・空・知らない値だと後者の
        # 枝へ入れず、切れた長時間走行が黙って「適用外・終了コード 0」になる（build だけ突合する非対称）。
        # 終了コードは 2: run-meta.txt が無い場合と同じく「走行条件を書けない＝データ不足」で、引数の誤り(3)ではない。
        raise inconclusive(
            f"run-meta.txt profile is not one of short, long, hour ({ascii(meta_profile)}): {meta_path}",
            [
                "verdict mode uses profile for formula 4b: a run shorter than "
                f"LONG_RUN_MIN_SPAN_SEC={LONG_RUN_MIN_SPAN_SEC:.0f} s with profile=long "
                f"(HOUR_RUN_MIN_SPAN_SEC={HOUR_RUN_MIN_SPAN_SEC:.0f} s with profile=hour) is inconclusive",
                "with any other profile a cut-short long run would silently exit 0 (requirement 5.1, D7)",
                "invoke-perf-run.ps1 always writes profile; a hand-made run-meta.txt needs profile = short, long or hour",
            ],
        )

    return Inputs(
        run_log=run_log,
        cpu_csv=cpu_csv,
        meta_path=meta_path,
        sections=sections,
        scan=scan,
        cpu=cpu,
        agg=aggregate(scan, cpu),
        build=build,
        profile=meta_profile,
    )


def render_inputs(report: Report, inputs: Inputs) -> None:
    report.head("[3] 入力")
    report.line(f"  実走ログ     : {inputs.run_log}")
    report.line(f"  CPU 時系列   : {inputs.cpu_csv}")
    report.line(f"  実行条件     : {inputs.meta_path}")
    stderr_log = inputs.run_log.parent / "run.stderr.log"
    report.line(
        f"  標準エラー   : {stderr_log}"
        + (
            f"（{stderr_log.stat().st_size} バイト）"
            if stderr_log.is_file()
            else "（なし）"
        )
    )
    report.line("    ※ 標準出力と標準エラーは同一ファイルへ流せないためランナーが分けている。")
    report.line("       必要ログ種ではないので、無くても集計は成立する。")


def render_required_check(report: Report, inputs: Inputs) -> None:
    scan, cpu, agg = inputs.scan, inputs.cpu, inputs.agg
    report.head("[4] 必要ログ種の検査（要件 2.5）")
    report.line(f"  perf サマリ行      : {len(scan.perf)} 本  → OK")
    report.line(f"  表示成立点の行   : {scan.show_count} 本  → OK")
    report.line(f"  CPU 時系列         : {len(cpu)} 点  → OK")
    report.line(
        f"  実行条件           : {sum(len(items) for _t, items in inputs.sections)} 項目 → OK"
    )
    report.line(
        f"  perf 行の全 {len(J_PERF_REQUIRED_FIELDS)} フィールドが全行に揃っていることを確認済み。"
    )
    if scan.first_at and scan.last_at:
        report.line(
            f"  ログの時間幅       : {scan.first_at.isoformat()} 〜 {scan.last_at.isoformat()}"
        )
    report.line(
        f"  定常状態の開始     : {agg.steady_from.isoformat()}"
        f"（最初の perf 行から {WARMUP_EXCLUDE_SEC:.0f} 秒後）"
    )

    report.sub("任意種の有無（0.4.0・無いことは欠落ではない）")
    report.line("  発話の印は既定の RUST_LOG でも出るが、採り方次第で 1 本も出ない走行がある。")
    report.line("  判定式はどれもこれらを読まないので、有無は合否を動かさない。")
    counts = (len(scan.tick_windows), scan.thread_report_lines, scan.process_report_lines, len(scan.talk_events))
    for label, count in zip(J_OPTIONAL_LOG_KINDS, counts, strict=True):
        report.line(f"  {label:<38s}: {count} 本" + ("" if count else "  → 無し"))


# =============================================================================
# 集計モード
# =============================================================================


def run_baseline(args: argparse.Namespace) -> int:
    inputs = load_inputs(args, require_build=False)
    sections, scan, agg, build = inputs.sections, inputs.scan, inputs.agg, inputs.build

    report = Report()
    report.line("=" * 78)
    report.line("areka 性能計測 集計レポート（judge-perf.py）")
    report.line("=" * 78)
    report.line("  モード       : baseline（集計のみ・合否判定は --mode verdict）")
    report.line(f"  スクリプト版 : {SCRIPT_VERSION}")
    report.line(f"  ビルド種別   : {build or '(不明)'}")
    render_machine_conditions(report, sections, scan)
    render_calibration(report)

    render_inputs(report, inputs)
    render_required_check(report, inputs)
    if not agg.steady_perf:
        report.line(
            "  【注意】定常状態に perf 行が 1 本もありません。"
            "WARMUP_EXCLUDE_SEC が走行長に対して大きすぎます。"
        )

    render_stage_times(report, agg)
    render_cache_hits(report, agg)
    render_intervals(report, agg)
    render_allocs(report, agg)
    render_catchup(report, agg)
    render_cpu(report, agg)
    render_compose_keys(report, agg)
    render_seriko(report, agg)

    report.head("[13] 読むときの注意（この集計の限界）")
    caveats = [
        "判定式⑴の窓は窓 C（発火起点）である。窓 A を並べてあるのは参考であり、"
        "窓 A の p95 はサイクルとサイクルの間の正常な空白を含むので合否の材料にならない。",
        "窓 C はケロ（TargetId(2)）を判定できない。ケロのアニメ ID は複数のベースサーフェスで"
        "同じ 0 であり、1 サイクルの中でベースサーフェスが変わるため、系列が 1 つのアニメ定義と"
        "対応しない（task 3.2・ログの情報量の限界であって窓の失敗ではない）。",
        "窓 C は talk 再生区間を名指しで落としてはいない。落ちるのは「発火から"
        f"{FRAME_INTERVAL_CYCLE_SPAN_MS:.0f}ms 以上離れた適用」であって、"
        "会話中でも発火直後の適用は窓に入る。",
        "同一の (target_id, surface_id) に 2 本のアニメが重なると互いを隠す"
        "（混ざった列の隣接差はどちらのコマ間隔でもなくなる）。窓 C の条件 4 が塞ぐのは 2 本目が"
        "自分の発火を記録する形だけで、記録の無い書き換えが混ざる形は塞いでいない（fixture P12）。",
        "活性アニメ本数は発火・停止 info! の収支からの間接推定であり、直接の観測ではない"
        "（要件 5.1 の傍証と、判定式⑴の窓 C の条件 4 に使う）。",
    ]
    if not agg.steady_perf:
        caveats.insert(
            0,
            "【重大】定常状態に perf 行が 1 本もない。WARMUP_EXCLUDE_SEC が走行長に対して"
            "大きすぎるので、この走行から定常状態の数値は読めない。",
        )
    if len(agg.steady_cpu) < CONVERGENCE_MIN_SAMPLES_PER_WINDOW * CONVERGENCE_WINDOW_COUNT:
        caveats.append(
            f"定常状態の CPU の採取点が {len(agg.steady_cpu)} 点しかなく、収束判定（要件 5.1）に"
            "足りない（判定モードでは判定不能になる）。長時間水準で採り直すこと。"
        )
    for i, text in enumerate(caveats, start=1):
        report.line(f"  ({i}) {text}")

    report.line("")
    report.line("=" * 78)
    report.line("集計は以上。合否判定（要件 4.2 の判定式⑴〜⑷）と収束判定（要件 5.1）は")
    report.line("--mode verdict が行う。")
    if getattr(args, "emit_metrics", False):
        report.lines.extend(render_metrics(agg))
    report.line(f"JUDGE-PERF RESULT code={EXIT_OK}")  # 最後の行は ASCII の決まった形（D9・指標の行より後）

    print(report.render())
    return EXIT_OK


# =============================================================================
# 判定モード
# =============================================================================


def run_verdict(args: argparse.Namespace) -> int:
    """合否判定（要件 4.2 の判定式⑴〜⑷・4.3・4.4）と収束判定（要件 5.1・5.3）。"""
    inputs = load_inputs(args, require_build=True)
    agg, build = inputs.agg, inputs.build
    assert build is not None  # require_build=True が保証する

    steady = steady_state_status(agg)
    convergence = judge_convergence(agg)
    results = [
        judge_frame_interval(agg),
        judge_catchup(agg, steady),
        judge_allocations(agg, steady),
        *judge_idle_cpu(agg, build, convergence, inputs.profile),
    ]
    code, summary = derive_exit_code(results)

    report = Report()
    report.line("=" * 78)
    report.line("areka 性能計測 合否判定レポート（judge-perf.py）")
    report.line("=" * 78)
    report.line("  モード       : verdict（要件 4.2 の判定式⑴〜⑷・収束判定 要件 5.1）")
    report.line(f"  スクリプト版 : {SCRIPT_VERSION}")
    report.line(f"  ビルド種別   : {build}")
    report.line(f"  水準         : {inputs.profile}")  # 判定モードは short／long／hour でなければ読み込みで断る
    render_machine_conditions(report, inputs.sections, inputs.scan)
    render_calibration(report)
    render_inputs(report, inputs)
    render_required_check(report, inputs)

    report.sub("定常状態の成立（判定式⑵⑶の前提）")
    report.line(
        f"  定常状態の適用 {steady.applies} 回・時間幅 {steady.span_sec:.1f} 秒 → "
        + ("判定を支えられる" if steady.ok else "支えられない")
    )
    report.line(
        f"  下限: VERDICT_MIN_STEADY_APPLIES={VERDICT_MIN_STEADY_APPLIES} 回 / "
        f"VERDICT_MIN_STEADY_SEC={VERDICT_MIN_STEADY_SEC:.0f} 秒"
    )
    for note in steady.notes:
        report.line(f"  - {note}")

    render_verdict(report, results)
    render_convergence(report, agg, convergence)

    report.head("[7] 総合判定")
    for result in results:
        report.line(f"  {result.tag} {result.title}: {result.status}")
    report.line("")
    report.line(f"  総合判定の決め方: {VERDICT_PRECEDENCE}")
    report.line(f"  総合           : {summary}")
    report.line(f"  終了コード     : {code}")
    if code == EXIT_FAIL:
        report.line(
            "  要件 4.6: 残る最大内訳を特定して是正（要件 3）へ戻る。"
            "ただし残る最大内訳がキャッシュ不命中による再合成コストなら要件 7 の裁定ゲートへ回す。"
        )
        report.line("  下の参考集計（段階別所要・命中率）が内訳特定の材料である。")
    if code == EXIT_INCONCLUSIVE:
        report.line(
            "  判定不能は合格ではない。上の各判定式の「空のときは」の記述に従い、"
            "観測を採り直すこと。"
        )

    report.head("[8] 参考: 集計（design.md「集計（両モード共通・R2.2）」）")
    report.line("  以下は判定の根拠を追うための集計である。判定そのものは上の [5][6] にある。")
    # 節番号は 1 つのレポートの中で重複させない（task 7.x が節番号で引用するため）。
    # 集計モードでは [5]〜[12]、判定モードでは [8.1]〜[8.8] として出す。
    render_stage_times(report, agg, section="8.1")
    render_cache_hits(report, agg, section="8.2")
    render_intervals(report, agg, section="8.3")
    render_allocs(report, agg, section="8.4")
    render_catchup(report, agg, section="8.5")
    render_cpu(report, agg, section="8.6")
    render_compose_keys(report, agg, section="8.7")
    render_seriko(report, agg, section="8.8")

    report.line("")
    report.line("=" * 78)
    if getattr(args, "emit_metrics", False):
        report.lines.extend(render_metrics(agg))
    report.line(f"JUDGE-PERF RESULT code={code}")  # 最後の行は ASCII の決まった形（D9・総合の語は [7]・指標の行より後）

    print(report.render())
    return code


# =============================================================================
# 自己較正（--selftest・要件 2.4 / 2.6・design.md「judge-perf.py → 自己較正」・D7）
# -----------------------------------------------------------------------------
# 【何のためにあるか】判定の道具そのものが壊れていないことを、既知の入力で毎回確かめる。
# 緑は道具が壊れていても出る。ゆえに合格を再現する fixture と同格に、不合格・判定不能を
# 再現する fixture を置き、**そのどちらも実際に走って期待どおりになった** ことを出力に出す。
# 「全部通った」と「1 つも走らなかった」が見分けられない自己較正は、無いのと同じである。
#
# 【実運用と同じ経路を通ること】fixture ごとに `main(argv)` を呼ぶ。判定用の関数を
# 直接叩く別経路を作らない——別経路を作ると、入口（引数の検査・モードの振り分け・
# 例外から終了コードへの変換）が壊れても自己較正は緑のままになる。
#
# 【期待値の所在】各 fixture ディレクトリの `case.txt`。fixture と期待値を同じ場所に
# 置いてあるので、片方だけが更新されて静かにずれることがない。
# =============================================================================


@dataclass
class SelftestCase:
    """fixture 1 件（`case.txt` の中身そのもの）。"""

    name: str
    directory: Path
    title: str
    mode: str
    build: str | None
    expected: int
    twin: str | None
    #: 標準出力に必ず現れる文字列（`case.txt` の `contains =` 行・0 件以上）。
    #: 終了コードだけを見る自己較正は「レポートの中身が空になった」ことを検出できない。
    #: 0.4.0 で足した §9 の表と仮説の語は終了コードを動かさないので、ここで固定する。
    contains: tuple[str, ...] = ()
    #: `--emit-metrics` を付けて呼ぶか（`case.txt` の `emit_metrics = yes`）。
    emit_metrics: bool = False

    def argv(self) -> list[str]:
        args = [
            str(self.directory / "run.log"),
            str(self.directory / "cpu.csv"),
            "--mode",
            self.mode,
        ]
        if self.build:
            args += ["--build", self.build]
        if self.emit_metrics:
            args.append("--emit-metrics")
        return args


def _selftest_read_case(directory: Path) -> SelftestCase:
    """`case.txt` を読む。読めない・欠けているのは fixture 置き場の不備（exit 3）。"""
    path = directory / SELFTEST_CASE_FILENAME
    if not path.is_file():
        raise bad_input(
            f"fixture has no {SELFTEST_CASE_FILENAME}: {directory}",
            ["a fixture without an expected exit code cannot be judged"],
        )
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        raise bad_input(f"cannot read {path}", [ascii(str(exc))]) from exc

    fields: dict[str, str] = {}
    contains: list[str] = []
    for line in text.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if "=" not in stripped:
            raise bad_input(f"line without '=' in {path}: {ascii(stripped)}", ["write name = value"])
        key, _, value = stripped.partition("=")
        key = key.strip()
        if key not in ("mode", "exit", "build", "twin", "title", "note", "contains", "emit_metrics"):
            raise bad_input(f"unknown key in {path} ({ascii(key)})", ["a misspelt key silently drops its check"])
        if key == "note":  # 人が読む説明。機械は使わない
            continue
        if key == "contains":  # 何度でも書ける（上書きせず積む）
            contains.append(value.strip())
            continue
        if key in fields:
            raise bad_input(f"{key} written twice in {path}", ["the later value would silently win"])
        fields[key] = value.strip()

    missing = [name for name in ("mode", "exit") if name not in fields]
    if missing:
        raise bad_input(
            f"{path} lacks {', '.join(missing)}",
            ["required: mode, exit (optional: build, twin, title, note, contains, emit_metrics)"],
        )
    if fields["mode"] not in MODES:
        raise bad_input(
            f"bad mode in {path} ({ascii(fields['mode'])})",
            [f"allowed: {', '.join(sorted(MODES))}"],
        )
    try:
        expected = int(fields["exit"])
    except ValueError as exc:
        raise bad_input(f"exit in {path} is not an integer ({ascii(fields['exit'])})") from exc

    return SelftestCase(
        name=directory.name,
        directory=directory,
        title=fields.get("title", "(説明なし)"),
        mode=fields["mode"],
        build=fields.get("build") or None,
        expected=expected,
        twin=fields.get("twin") or None,
        contains=tuple(contains),
        emit_metrics=fields.get("emit_metrics", "").lower() in ("yes", "true", "1"),
    )


def _selftest_collect(root: Path) -> list[SelftestCase]:
    if not root.is_dir():
        raise bad_input(
            f"fixture folder not found: {root}",
            [f"the selftest reads {SELFTEST_FIXTURES_DIRNAME}/ next to this script"],
        )
    cases = [
        _selftest_read_case(child)
        for child in sorted(root.iterdir())
        if child.is_dir() and not child.name.startswith((".", "_"))
    ]
    if not cases:
        raise bad_input(
            f"no fixture in {root}",
            ["a selftest without fixtures checks nothing and stays green (D7)"],
        )
    return cases


def _selftest_invoke(case: SelftestCase) -> tuple[int, str, str]:
    """実運用と同じ入口 `main(argv)` を呼び、終了コード・標準出力・stderr の最初の行を持ち帰る。"""
    import contextlib
    import io

    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        try:
            code = main(case.argv())
        except SystemExit as exc:  # 引数解析が直接終了する経路も終了コードとして拾う
            code = exc.code if isinstance(exc.code, int) else EXIT_BAD_INPUT
    return code, out.getvalue(), next(iter(err.getvalue().splitlines()), "")


def _selftest_normalize(case: SelftestCase, text: str) -> str:
    """双子どうしのレポート比較のため、fixture 名（＝入力パスの違い）だけを伏せる。"""
    return text.replace(case.name, "<FIXTURE>")


def run_selftest() -> int:
    """`fixtures/` の既知ログで終了コードを逐語再現する（要件 2.4）。"""
    root = Path(__file__).resolve().parent / SELFTEST_FIXTURES_DIRNAME
    cases = _selftest_collect(root)

    report = Report()
    report.line("=" * 78)
    report.line("judge-perf.py 自己較正（--selftest・要件 2.4 / 2.6・D7）")
    report.line("=" * 78)
    report.line(f"  スクリプト版   : {SCRIPT_VERSION}")
    report.line(f"  fixture 置き場 : {root}")
    report.line(f"  期待値の所在   : 各 fixture の {SELFTEST_CASE_FILENAME}")
    report.line("  経路           : 実運用と同じ入口 main(argv) を fixture ごとに呼ぶ")
    report.line("  終了コード     : 0=全件一致 / 1=1 件でも食い違い / 3=fixture を読めない・想定外の例外（stderr に JUDGE-PERF RESULT code=3）")

    outputs: dict[str, str] = {}
    first_err: dict[str, str] = {}
    results: list[tuple[SelftestCase, int, bool]] = []
    report.sub("逐語再現（期待終了コードとの突き合わせ）")
    for case in cases:
        code, stdout, first_err[case.name] = _selftest_invoke(case)
        outputs[case.name] = stdout
        ok = code == case.expected
        results.append((case, code, ok))
        build = f"/{case.build}" if case.build else ""
        report.line(
            f"  {'一致  ' if ok else '不一致'} {case.name:<40s} "
            f"期待 {case.expected} 実際 {code}  [{case.mode}{build}]  {case.title}"
        )

    # --- レポート本文の固定（`contains =`）---------------------------------
    # 終了コードは合っているのにレポートの中身が消えた、という壊れ方を捕まえる。
    # 0.4.0 で足した §9 の表と仮説の語は終了コードを動かさないので、ここで固定する。
    missing_text: list[tuple[str, str]] = []
    checked_text = 0
    for case in cases:
        for needle in case.contains:
            checked_text += 1
            if needle not in outputs[case.name]:
                missing_text.append((case.name, needle))
    if checked_text:
        report.sub("レポート本文の固定（case.txt の contains 行）")
        report.line(
            f"  {checked_text} 件の文字列を突き合わせ、"
            f"{checked_text - len(missing_text)} 件が標準出力に現れました。"
        )
        for name, needle in missing_text:
            report.line(f"  【欠落】{name}: {needle!r} がレポートにありません")

    # --- 行の語彙（要件 2.12: 1 行に同じフィールド名を 2 度出さない）--------
    # `parse_fields` は後勝ちで上書きするので、名前が重なると先の値が黙って消える。
    # 逐語サンプルを毎回読み直し、名前の数と辞書の大きさが一致することを確かめる。
    vocabulary_failures: list[str] = []
    report.sub("行の語彙（1 行にフィールド名の重複が無いこと・要件 2.12）")
    for label, sample in J_LINE_VOCABULARY_SAMPLES:
        names = [m.group(1) for m in _FIELD_KEY_RE.finditer(strip_ansi(sample))]
        parsed = parse_fields(strip_ansi(sample))
        duplicated = sorted({n for n in names if names.count(n) > 1})
        ok = not duplicated and len(names) == len(parsed)
        report.line(
            f"  {'一致  ' if ok else '不一致'} {label}: フィールド名 {len(names)} 個 / "
            f"読み取り {len(parsed)} 個"
            + (f"  【重複】{'・'.join(duplicated)}" if duplicated else "")
        )
        if not ok:
            vocabulary_failures.append(label)

    # 逐語サンプルの `[tick]` 行と、バナーに書いた名前の一覧が同じであること。
    # 片方だけを直すと、レポートの説明が実物と静かにずれる（doc の主張は裏取りする）。
    tick_sample = next(
        (text for label, text in J_LINE_VOCABULARY_SAMPLES if J_TICK_LINE_MESSAGE in text),
        None,
    )
    tick_names = (
        tuple(parse_fields(split_after_message(tick_sample, J_TICK_FIELD_PREFIX) or ""))
        if tick_sample
        else ()
    )
    tick_ok = tick_names == J_TICK_WINDOW_FIELDS
    report.line(
        f"  {'一致  ' if tick_ok else '不一致'} J_TICK_WINDOW_FIELDS （{len(J_TICK_WINDOW_FIELDS)} 個）が [tick] の逐語サンプルと同じ名前・同じ順序"
    )
    tick_failures = [] if tick_ok else ["J_TICK_WINDOW_FIELDS と [tick] 逐語サンプルの食い違い"]

    # --- 双子の突き合わせ（色付きログが色なしと同じ結論になること）-----------
    twin_checks: list[tuple[str, str, bool, str]] = []
    for case in cases:
        if not case.twin:
            continue
        partner = next((c for c in cases if c.name == case.twin), None)
        if partner is None:
            twin_checks.append(
                (case.name, case.twin, False, f"双子 {case.twin} が fixture 置き場にありません")
            )
            continue
        mine = _selftest_normalize(case, outputs[case.name])
        theirs = _selftest_normalize(partner, outputs[partner.name])
        if mine == theirs:
            twin_checks.append((case.name, partner.name, True, "レポートが一字一句一致"))
        else:
            first = next(
                (
                    f"{i} 行目: {a!r} ≠ {b!r}"
                    for i, (a, b) in enumerate(
                        zip(mine.splitlines(), theirs.splitlines()), start=1
                    )
                    if a != b
                ),
                "行数が違う",
            )
            twin_checks.append((case.name, partner.name, False, f"レポートが違う（{first}）"))
    if twin_checks:
        report.sub("双子の突き合わせ（色を落とした結果が色なしと同一になること）")
        for name, partner, ok, detail in twin_checks:
            report.line(f"  {'一致  ' if ok else '不一致'} {name} ⇔ {partner}: {detail}")

    # --- 赤の実施状況（D7: 毎回赤も作る）------------------------------------
    report.sub("赤の実施状況（緑だけの自己較正は較正になっていない・D7）")
    labels = {
        EXIT_OK: "0 合格",
        EXIT_FAIL: "1 不合格",
        EXIT_INCONCLUSIVE: "2 判定不能",
        EXIT_BAD_INPUT: "3 引数不正・読取不能",
    }
    red_missing: list[str] = []
    for code in sorted(labels):
        registered = [c for c, _got, _ok in results if c.expected == code]
        reproduced = [c for c, _got, ok in results if c.expected == code and ok]
        report.line(
            f"  期待 {labels[code]:<22s}: 登録 {len(registered)} 件 / "
            f"実際に再現 {len(reproduced)} 件"
            + (f"  （{'・'.join(c.name for c in reproduced)}）" if reproduced else "")
        )
        if not reproduced:  # 4 つの終了コードを毎回再現する（D7・#42）
            red_missing.append(labels[code])

    mismatches = [(c, got) for c, got, ok in results if not ok]
    twin_failed = [name for name, _p, ok, _d in twin_checks if not ok]

    report.head("自己較正の結果")
    report.line(f"  fixture {len(results)} 件中 {len(results) - len(mismatches)} 件が期待どおり。")
    for case, got in mismatches:
        report.line(
            f"  【食い違い】{case.name}: 期待 {case.expected} に対し実際 {got}"
            f"（{case.mode}{'/' + case.build if case.build else ''}・{case.title}）"
            f"{' stderr: ' + first_err[case.name] if first_err[case.name] else ''}"
        )
    for name in twin_failed:
        report.line(f"  【食い違い】{name}: 色なしの双子とレポートが一致しません。")
    for label in red_missing:
        report.line(
            f"  【較正になっていない】期待「{label}」を再現した fixture が 1 件もありません。"
            "4 つの終了コードが毎回再現されない自己較正は、道具が壊れていても緑を返します（D7）。"
        )

    for name, needle in missing_text:
        report.line(f"  【食い違い】{name}: レポートに {needle!r} がありません。")
    for label in vocabulary_failures:
        report.line(
            f"  【食い違い】{label}: 1 行にフィールド名の重複があります（要件 2.12）。"
            "parse_fields は後勝ちで上書きするので、先に書いた値が黙って消えます。"
        )
    for label in tick_failures:  # 重複ではなく、名前の一覧そのもののずれ
        report.line(f"  【食い違い】{label}: [tick] 行のフィールド名の一覧（名前・順序）がずれています。")

    # 検体では作れない場面（想定外の例外・明示指定 2 系列・最後の行）は差し替えで確かめる（D12）
    import judge_perf_selftest_inproc  # noqa: E402

    inproc_checks, inproc_failures = judge_perf_selftest_inproc.run(sys.modules[__name__])
    report.line(f"  差し替えの較正: {inproc_checks} 件・食い違い {len(inproc_failures)} 件")
    for reason in inproc_failures:
        report.line(f"  【食い違い】差し替えの較正: {reason}")
    if not inproc_checks:  # 1 つも走らない差し替えの較正は、壊れていても緑を返す（D7）
        inproc_failures = ["no in-process check ran"]
        report.line("  【較正になっていない】差し替えの較正が 1 件も走っていません。")
    failed = [*mismatches, *twin_failed, *red_missing, *missing_text, *vocabulary_failures, *tick_failures, *inproc_failures]
    code = EXIT_FAIL if failed else EXIT_OK
    if code == EXIT_OK:
        report.line("  合格・不合格・判定不能・引数不正のいずれも期待どおり再現しました。")
    else:
        report.line(
            "  判定スクリプトか fixture のどちらかが変わっています。"
            "実走の判定に使う前に、どちらが正しいかを決めてください。"
        )
    report.line("")
    report.line("=" * 78)  # 最後の行は ASCII の決まった形（D9・ok は期待どおりの fixture・ng は食い違いの件数）
    report.line(f"SELFTEST RESULT ok={len(results) - len(mismatches)} ng={len(failed)}")
    print(report.render())
    return code


#: モードの登録簿。
#: `--selftest` はこの登録簿ではなく `main(argv)` を入口として使う——
#: fixture ごとに `main([run.log, cpu.csv, "--mode", …, "--build", …])` を呼び、
#: 返り値（終了コード）を期待値と突き合わせるので、実運用と同じ経路を逐語再現できる。
MODES = {
    "baseline": run_baseline,
    "verdict": run_verdict,
}


# =============================================================================
# 入口
# =============================================================================


class Parser(argparse.ArgumentParser):
    """引数不正の終了コードを 3 に揃える（argparse の既定は 2＝判定不能と衝突する）。"""

    def error(self, message: str):  # type: ignore[override]
        sys.stderr.write(f"[judge-perf] bad arguments: {message}\n{self.format_usage()}")
        sys.stderr.write(f"JUDGE-PERF RESULT code={EXIT_BAD_INPUT}\n")
        raise SystemExit(EXIT_BAD_INPUT)


def build_parser() -> Parser:
    parser = Parser(
        prog="judge-perf.py",
        description="areka 性能計測の集計・判定（要件 2.2/2.5/2.6/4.5/7.2）",
    )
    # `--selftest` は run.log / cpu.csv / --mode を取らない（fixture 側が全部持っている）。
    # ゆえに必須指定を argparse から外し、下の `_require_run_arguments` で明示的に検査する。
    # 検査に落ちたときの終了コードは従来どおり 3（Parser.error 経由）である。
    parser.add_argument("run_log", nargs="?", help="実走ログ run.log のパス")
    parser.add_argument("cpu_csv", nargs="?", help="CPU 時系列 cpu.csv のパス")
    parser.add_argument(
        "--mode",
        choices=sorted(MODES),
        help="baseline=集計／verdict=合否判定（要件 4.2 の判定式⑴〜⑷・収束判定 要件 5.1）",
    )
    parser.add_argument(
        "--selftest",
        action="store_true",
        help=f"自己較正: {SELFTEST_FIXTURES_DIRNAME}/ の既知ログで期待終了コードを逐語再現する"
        "（要件 2.4・run.log / cpu.csv の指定は不要）",
    )
    parser.add_argument(
        "--build",
        choices=("dev", "release"),
        help="ビルド種別。省略時は run-meta.txt の build を使う",
    )
    parser.add_argument(
        "--meta",
        help="実行条件 run-meta.txt のパス（省略時は cpu.csv と同じディレクトリを探す）",
    )
    parser.add_argument(
        "--emit-metrics",
        action="store_true",
        help="レポートの末尾に主要指標を metric=<name> value=<v> の行で出す"
        "（perf-compare.py が読む・両モードで使える。判定と数値は 1 つも変わらない）",
    )
    return parser


def main(argv: list[str]) -> int:
    try:  # 符号化できない字も消さずに逃がして出す（D9）
        sys.stdout.reconfigure(encoding="utf-8", errors="backslashreplace")  # type: ignore[union-attr]
        sys.stderr.reconfigure(encoding="utf-8", errors="backslashreplace")  # type: ignore[union-attr]
    except (AttributeError, OSError):
        pass

    parser = build_parser()
    args = parser.parse_args(argv)

    if args.selftest:
        if (
            args.run_log or args.cpu_csv or args.mode or args.build or args.meta
            or args.emit_metrics
        ):
            parser.error("--selftest takes no other arguments (the fixtures carry inputs, mode, build and --emit-metrics)")
        try:
            return run_selftest()
        except JudgeError as exc:
            sys.stderr.write(f"[judge-perf] selftest cannot start: {exc.message}\n")
            for detail in exc.details:
                sys.stderr.write(f"  - {detail}\n")
            sys.stderr.write(f"JUDGE-PERF RESULT code={exc.code}\n")
            return exc.code
        except Exception:  # 想定外の例外は道具の故障（3）。fixture の不合格(1)と読ませない（#6）
            traceback.print_exc()
            sys.stderr.write(f"JUDGE-PERF RESULT code={EXIT_BAD_INPUT}\n")
            return EXIT_BAD_INPUT

    # --selftest でないなら、実走ログ・CPU 時系列・モードは必須である
    # （argparse の必須指定から外した分をここで明示的に見る。落ちたら従来どおり exit 3）。
    lacking = [
        name
        for name, value in (
            ("run_log", args.run_log),
            ("cpu_csv", args.cpu_csv),
            ("--mode", args.mode),
        )
        if not value
    ]
    if lacking:
        parser.error(f"missing: {', '.join(lacking)}")

    try:
        return MODES[args.mode](args)
    except JudgeError as exc:
        label = {EXIT_INCONCLUSIVE: "inconclusive", EXIT_BAD_INPUT: "bad input"}.get(exc.code, "failed")
        sys.stderr.write(f"[judge-perf] {label}: {exc.message}\n")
        for detail in exc.details:
            sys.stderr.write(f"  - {detail}\n")
        sys.stderr.write(f"[judge-perf] no partial report was written\nJUDGE-PERF RESULT code={exc.code}\n")
        return exc.code
    except Exception:  # 想定外の例外は道具の故障。Python の既定の 1（不合格）と読ませない（#6）
        traceback.print_exc()
        sys.stderr.write(f"JUDGE-PERF RESULT code={EXIT_BAD_INPUT}\n")
        return EXIT_BAD_INPUT


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
