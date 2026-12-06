# Brief: tick-gate-adoption

> **起票 2026-08-27（棚卸⑪・Path C）**: `draw-load-parity`（旧 W6.9〔新 W10〕・PR#118・2026-08-23 完了）が requirements.md 改訂欄に「引受先＝なし → 新規 spec が要る」と登記して閉じた案件の受け皿。**M1 完成を妨げない優先度（dlp と同格・開発者裁定 2026-08-22 の継承）**——解禁条件は下記「着手ゲート」参照。

## Problem

常駐アイドル時の CPU 消費が SSP 同等圏（目標 3.0% 未満）に達していない。`draw-load-parity` の最終判定は **release 定常平均 22.3%**（baseline 15.8%・自走ループ 3 周は全て不採用で頭打ち STOPPED）。未達の判定式＝⑵ catch-up・⑶ 表示用バッファ新規確保・⑷a アイドル CPU。

**合否の外で唯一目標近傍に届いた手がかりが「tick の門」**（`AREKA_TICK_GATE`・既定 OFF）である: 門 ON＋点灯 7 分の定常 CPU **3.30%**（p50 3.11・tick の 87.6% を省略）対 門 OFF **17.04%**＝約 5 分の 1。しかし dlp の自走ループでは**測定側の分解能不足で採用に至らなかった**（非点灯 A/B 7 分では A 自身が 6.3〜27.5% に散らばり Δ が埋没・副指標 count 規則が n=2 で 1 件差を悪化と読む・非昇格のため段③〔関数別帰属〕が全周 UNAVAILABLE）。

## Current State

- **門は実装済み・既定 OFF**: `crates/wintf/src/ecs/world/tick_gate.rs`（機構）＋`crates/areka/src/tick_gate_config.rs`（設定・決定論テスト同居）。dlp は `Cargo.toml` 非接触・**実行時の挙動は着手前と同じ**で閉じた。
- **計測基盤は完備**: スレッド名簿＋4 段の帰属（過程/スレッド/関数/相）・tick の相別観測・`tools/perf/perf-loop.ps1`（rank／compare）・エージェント 4 本（`.claude/agents/perf-{analyze,implement,measure,review}.md`）・スキル `perf-loop-iteration`・台帳駆動（`loop-ledger.md`）。証跡は `completed/areka-P0-draw-load-parity/results/`（baseline-20260823・iter-1..3・final-20260823・summary.md）。
- **是正すべきは測定側**（dlp 改訂欄 2026-08-23 が次 spec の要件候補として登記）: ⑴ 7 分×2 の A/B は本機の日中では分解能不足（**夜間・25 分・n≥3 のいずれかが要る**）⑵ 副指標 count 規則は n=2 で 1 件差を悪化と読む（catchup 16.5→19・allocs 0→1/5 で WORSE 判定）⑶ 昇格セッションで段③を採る。
- **未計測のまま閉じた項目**（同改訂欄 補記）: 発話中の頂（dlp 5.4・SSP 参考値 4.64）・Private メモリ/ハンドル/スレッド数（5.5）・catch-up 系統別突合の点灯走行（2.9＝「フレーム駆動の負荷が起床を遅らせる」仮説は `[tick] kind=window` 行なしで全走行判定不能）・dev の「単調上昇（未知機序候補）」。
- **残る最大項**（周 3 順位表・HEAD）: 段② `unregistered_rest`（名簿外）51.8%・次点 ui 44.2%・段④ framefinalize 34.0%／draw 22.3%。

## Desired Outcome

1. **門の本採用の可否が、十分な分解能の実測で確定している**——夜間または 25 分以上・n≥3 の A/B で、門 ON の CPU 削減と副作用（catch-up・ドラッグ・アニメ・入力応答）の有無が統計的に判読できる形。
2. 採用時: 既定 ON（または点灯条件の常時成立）で **⑷a アイドル CPU 3.0% 未満**を release 実機で満たし、catch-up 規則の再定義（省略した tick の追走意味論）が決定論テストで固定されている。
3. 非採用時: 却下根拠（副作用の実測）が登記され、残る最大項（段② 名簿外 51.8%）の次の一手が導出されている。
4. 段③（関数別帰属）が昇格セッションで一度は実採取され、順位表が 4 段とも埋まる。

## Approach

dlp が建てた自走ループ（perf-loop）を**測定側 3 是正を先に済ませてから**再入する。1 周 1 変更・台帳駆動・Cargo.toml の扱いは要件で再裁定（dlp の非接触制約は「挙動不変で閉じる」ための制約だったため、本採用 spec では既定変更が本務＝制約の形が変わる）。

## Scope

- **In**: 門の本採用裁定（A/B 設計の作り直し＝夜間/長時間/n≥3）・catch-up 規則の再定義・count 規則の是正・段③昇格・採用時の既定 ON 化と決定論テスト・dlp 未計測 4 項目の採取。
- **Out**: 門以外の新規最適化手段の探索（段② 名簿外の解体は「次の一手の導出」まで＝実装は別途）・SSP 側の再採取（開発者裁定 2026-08-22＝調べない）・描画方式の変更。

## Boundary Candidates

- 測定側是正（perf-loop 道具の改修）と製品側変更（門の既定 ON）は独立に検証可能な 2 群。
- catch-up 規則の再定義は `tick_gate.rs`／`tick_gate_config.rs` 内で閉じる（kanade/dola の絶対時刻台本は門の省略と独立＝dlp 設計の帰結を継承）。

## Out of Boundary

- `presenter/show.rs`（`apply_show` は CPU の 3.3%＝dlp が対象外と確定済み・pwc の領分）。
- クリック透過・αマスク追随の「毎フレーム評価」前提そのものの改廃（調停は dlp 設計が済ませた範囲を継承し、逸脱が要るなら要件で再裁定）。

## Upstream / Downstream

- **Upstream**: `completed/areka-P0-draw-load-parity`（門・計測基盤・台帳・改訂欄が申し送り正本）・`completed/areka-P0-dpi-transition-atomicity`（`wintf::transition` 観測チャネル）・`completed/areka-P0-recompose-budget`（判定式の系譜）。
- **Downstream**: なし（M1 完成宣言は本 spec に依存しない）。

## Existing Spec Touchpoints

- **Extends**: なし（新規境界）。
- **Adjacent**: `present-write-coherence`（旧 W6.95〔新 W11〕・提示タイミングの軸＝pwc が tick 実形の上で規模を見積もる関係は dlp⇄pwc 台帳の継承。**本 spec は pwc より後**——同じ理由で直列）。`emo2-conformance-e2e`（W7・一周走行と干渉するため並走不可）。

## Constraints

- **着手ゲート**: M1 完成（e2e 完走）後、または開発者の明示裁定による前倒し。**夜間または 25 分以上の実機走行を n≥3 回せる環境**が実測の前提（日中 7 分では分解能不足が dlp で実証済み）。
- 実機判定は areka 実ゴースト（emo2）＋実 DPI・有界 auto-exit＋ログ grep（記憶 areka-real-machine-signoff-bounded-auto-exit）。
- 1 ファイル 1,000 行の目安・兄弟テスト配置・ログ捕捉は `log-capture-kit`／一時パスは `temp-path-kit`（cage 着地形）に従う。

---

> **📌 2026-09-02 棚卸⑫**——アンカー **ドリフト 0**（`tick_gate.rs`:154/:53/:58・`tick_gate_config.rs:25`・`tools/perf/perf-loop.ps1`・agents 4 本・dlp `results/` 全実在）。ウェーブ番号整数化＝本文の W6.9→**W10**・W6.95→**W11**（roadmap 冒頭対応表）。編成＝**M1 完成後・単独**（e2e と並走不可）。⚠ **開発者方針「長時間試行禁止」**（zsp の 4,440 走行の教訓・記憶 areka-p0-scope-zorder-pinning）と本 spec の走行時間要求（夜間/25 分/n≥3）が正面衝突する——要件段階で「始める前に決着可能な A/B 設計」を先に組むこと。分割シーム＝測定側是正 ⇄ 製品側変更（brief 記載どおり）。zsp 残件 B-3（生産者名簿の穴・`tick_gate_tests.rs`／`tick_gate_config_producers_tests.rs`）は `zorder-chain-residue` が持つ（本 spec は名簿を読む側）。

## 2026-11-04 棚卸㉞の再測定（main `932406f9`）
- **前提の変化**: 保留のまま。門は今も既定で切（`crates/wintf/src/ecs/world/mod.rs` の `tick_gate_enabled: false`・`AREKA_TICK_GATE` で上書き）。門の仕組み（`crates/wintf/src/ecs/world/tick_gate.rs`）・設定（`crates/areka/src/tick_gate_config.rs`）・World の `mod.rs` を触ったコミットは 10-10 の後 0。`tools/perf/` には 3 本の spec の変更が入った。基準の数（08-23）はさらに古い＝着手するなら測り直しから。開発者方針「長い試行はしない」と本文の「夜間・25 分・3 回以上」の衝突は解けていない＝着手の前に短い A/B の測り方を組む順は変わらない。
- **触るファイル**（着手するなら）: `tick_gate.rs`（222 行）・World の `mod.rs`（944＝上限の近く）・`tick_gate_config.rs`（103）・本体の `crates/areka/src/main.rs`（986＝上限の近く）・`tools/perf/` の PowerShell。「1 件の差を悪化と読む」数え方の決まりを直すなら `tools/perf/perf-compare.py` も。
- **規模**: M〜L のまま。
- **先に要るもの（見直しと crate 分けを含む）**: 開発者による保留の解除。機能の先に `background-result-tick-wake`（背景の結果で起こす旗・あちらの brief が「門を入れる前に」と書く）。見直しは台帳の `audit-areka-app`・`audit-wintf-graphics-world`・`audit-tools-perf-run` に、`perf-compare.py` を直すなら `audit-tools-perf-judge` を足す。台帳にある `audit-seriko`・`audit-emo-present` は触るファイルに当たらない（外す候補）。`main.rs` は crate 分けの `session-module-gather` が項目を外へ出す＝その後（`audit-areka-app` が `session-crate-split` の後なので結果は同じ）。同じ `tools/perf/` を使う `present-emit-tail-latency` と、門の見張りのテストを触る `zorder-chain-residue` とは並べない。
- **優先度の区分**: D（保留）。
- **要件定義のモデル**: Fable（省いた刻みの追いつき方＝時刻の決まりを新しく組む）。
- **分割の案**: 本文どおり「測る側の直し」と「門の既定を入れる側」の 2 つ。今は切らない。
- **見つけた穴・古くなった記述**: なし。

## 申し送り（idle-cpu-load より）
- **引き取って済んだ範囲**: `idle-cpu-load` が刻みを省く門を既定で入れた。wintf の公開の口 `EcsWorld::set_tick_gate`、areka の `tick_gate_config` で既定で有効（`AREKA_TICK_GATE` は上書きに残す）、毎 tick 1 回を前提にする所の穴（T6・C3・P3・P5・N2・P6・P8・P10・P11・P13・T11・T8）の直しと決定論テスト。交互の比べは `ADOPTED`（差 −2.37・ばらつき 2.14）、最終判定の ⑷a は release 2 本で 0.71% と 1.62%。Desired Outcome の 1・2 はこれで満たした。背景の結果で tick を起こす口も同じ spec が入れた（`background-result-tick-wake` は取り下げ）。正本は `.kiro/specs/completed/idle-cpu-load/verification.md` §9。
- **残る範囲**（`idle-cpu-load` は行っていない）:
  - 副指標の数の決まりの是正: `tools/perf/perf-compare.py` の `count` の規則は今も「mean(B) > mean(A) なら悪化・許容なし」で、n=2 の 1 件差を悪化と読む。
  - Desired Outcome の 4: 段③（関数別の帰属）は昇格が要って `UNAVAILABLE` のまま（`idle-cpu-load` は `[frame_cost]` の相別の所要で代えた）。
  - Scope の「`draw-load-parity` の未計測 4 項目の採取」（発話中の頂・Private メモリ／ハンドル／スレッド数・catch-up の系統別の点灯走行・dev の単調上昇）。待機中の WorkingSet の増えは `idle-memory-growth` が持つ。
- この残りを本 spec の範囲として残すか、閉じるかは次の棚卸で決める。
