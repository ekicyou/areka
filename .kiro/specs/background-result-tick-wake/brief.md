# Brief: background-result-tick-wake

> 起票: 2026-10-17（`areka-P0-user-data-root` の完了時の棚卸で、範囲の外の議題として `/kiro-discovery` の決まりで起票）。出どころは `completed/areka-P0-user-data-root/tasks.md` の Implementation Notes の「4.2 の写しの答えは起床の旗を立てず、次の回（遅くても心拍 30 コマ）で拾う…背景の結果の全般に旗を立てるかは範囲外の議題」と、同タスク 4.2 の点検。区分 C（バグでない持ち越し）。行数とファイルの位置は起票のとき（`user-data-root` のブランチ・2026-10-17）のもの＝着手時に引き直す。

## Problem

- **利用者**: tick の門を入れた形（`AREKA_TICK_GATE=1`）で、ゴーストの切り替えの写しが終わってから新しいゴーストが立ち上がるまで、最大で心拍 1 回ぶん（30 コマ＝60Hz で約 0.5 秒）遅れうる。切り替えの資産の組み立て・kanade からの切り替えの知らせなど、ほかの背景の結果も同じ。
- **開発者**: 背景のスレッドが出した結果が、起床の旗（`tick_wake::mark`）を立てない。門は「旗が無い」と正しく判断して省略し、結果は次に誰かが旗を立てた回か心拍の回で拾われる。設計の大原則「時刻は正確に扱う」（待ち時間は丸めない）から外れる。

## Current State

- tick の門は既定で切（`crates/wintf/src/ecs/world/tick_gate.rs`・既定 OFF・`AREKA_TICK_GATE=1|0` で上書き）。**今の既定の形では毎回回るので遅れは出ない**。遅れが出るのは門を入れた形（A/B の測り・`tick-gate-adoption` が既定を入れると決めた後）だけ。
- 心拍は `TICK_HEARTBEAT_FRAMES = 30`（同 53 行）。起動から 600 コマは無条件で回る（`TICK_GATE_WARMUP_FRAMES`）。
- 旗を立てずに結果を渡している背景の結果（起票のときに見えたもの・着手時に洗い出す）:
  - `crates/areka/src/emo2_boot/switch_copy.rs`（115 行・`user-data-root` の切り替えの写し・44 行の `std::thread::spawn` → `tx.send`）。
  - `crates/areka/src/emo2_boot/switch_assets.rs`（253 行・切り替えの資産の組み立て・141 行の `std::thread::Builder` → 148 行の `tx.send`）。
  - `crates/areka/src/emo2_boot/change_cue.rs`（kanade からの切り替えの知らせ）。
  - ほかの候補: `install/desk.rs`・`install/fetch_url.rs`・`roots/desk.rs`・`mcp/dump_surface.rs`・`emo2_boot/spine_wait.rs`・`shiori_host.rs` のスレッド（結果を ECS の刻みで拾うものだけが対象）。
- areka の側で旗を立てる生産者は `crates/areka/src/tick_gate_config_producers_tests.rs` の `AREKA_PRODUCERS`（今 7 行）が字面で見張る。旗を立てるファイルを足したら、この表に行を足さないと赤になる。

## Desired Outcome

- 背景のスレッドが ECS の刻みで拾われる結果を送るとき、送った直後に起床の旗を立てる（または立てない理由を記録する）。どの結果が対象かの一覧を要件で決め、全部をそろえる。
- 門を入れた形で、背景の結果が届いてから拾われるまでの遅れが心拍に頼らない（次の画面更新で拾われる）ことを、決定論テストで固定する。
- 旗を立てる新しいファイルが `AREKA_PRODUCERS` に載り、字面の見張りが抜けを捕まえる。

## Approach

1. 背景の結果の一覧を作る（送る所・拾う所・今の拾われ方＝次の旗か心拍か）。
2. 旗の種類を決める: 今ある旗（`PRESENT`・`REARM` など）を使い回すか、背景の結果の旗を wintf の `tick_wake.rs` に足すか（足すなら wintf の旗の表と名前の一覧も触る）。
3. 送る側で `tick_wake::mark` を呼ぶ形を推す（受け取り口を 1 か所にまとめる形と比べて要件で選ぶ）。
4. 門を入れた形の決定論テスト（偽の背景の結果を送り、次の刻みで拾われる）と、`AREKA_PRODUCERS` の行を足す。

## Scope

- **In**: 背景の結果の一覧・送る側の旗の立て方・（要るなら）旗の種類の追加・`AREKA_PRODUCERS` の行・門を入れた形の決定論テスト。
- **Out**: 門を既定で入れるか（`tick-gate-adoption`）・心拍の回数そのもの・「今」の読み取りの時計（`instant-to-interrupt-ticks`）・背景の処理の中身（写し・組み立て・インストール）。

## Boundary Candidates

- 背景のスレッドの送り口（`tx.send` の直後）と、ECS の刻みの受け取り口（`try_recv`）の境目。
- areka の旗（`crates/areka/src/`）と wintf の旗の表（`crates/wintf/src/ecs/world/tick_wake.rs`）。
- 字面の見張り（`tick_gate_config_producers_tests.rs`）。

## Out of Boundary

- 門の判断の純関数（`tick_gate.rs`）の規則。
- 背景のスレッドの起こし方・終わらせ方。

## Upstream / Downstream

- **Upstream**: ✅ `user-data-root`（2026-10-17 完了・切り替えの写しを足した）。
- **Downstream**: `tick-gate-adoption`（保留・門を既定で入れるかを決める）＝門を入れる前にこの spec が着地していれば、背景の結果の遅れが A/B の測りに混ざらない。

## Existing Spec Touchpoints

- **Extends**: 完了 `user-data-root`（切り替えの写し）・tick の門（`AREKA_PRODUCERS` の見張り）。
- **Adjacent**（同じ時に走らせない相手）:
  - `instant-to-interrupt-ticks`（v0.2.0・据え置き）: `tick_wake.rs` の時計を替える。この spec が旗の種類を `tick_wake.rs` に足す形を選んだら、同じファイル＝直列。
  - `tick-gate-adoption`（v0.2.0・保留）: 門と生産者の見張りを触る・計測を汚すので他と並べない。この spec はその前に置く。
  - `emo2_boot` の結線の列（`switch_assets.rs`）: `extra-character-windows`・`mcp-reload` が同じファイルを触る＝同じウェーブに置かない。
  - `multi-ghost-runtime`（v0.1.0）: 切り替えと箱の結線を作り直す＝`switch_copy.rs`・`switch_assets.rs` の照合が要る。

## Constraints

- 段は**その他**・区分 C・版に縛らない（道具と手入れ）。v0.2.0 の間に挟むのは、`instant-to-interrupt-ticks`・`tick-gate-adoption` が走っていないときで、`tick_wake.rs` に触らない形を選んだときだけ（版の段の「v0.2.0 の間に挟むときの注意」）。
- 「時刻は正確に扱う」: 遅れを心拍で丸めない・拾う回を引き上げる案（心拍を短くする）は出さない。
- 1 フレーム遅らせる解は取らない。
- 決定論テスト網羅は必達。旗はプロセスで 1 組しか無い＝「立っていないはず」は主張しない（見張りの表の頭の注意）。
- 依存は足さない。
- 規模の見込み: S〜M（5〜9。一覧 1・旗の種類 0〜2・送る側 2〜4・テスト 2）。
- 要件定義のモデル: Opus。

## 優先度の区分

C（バグでない持ち越し。今の既定〔門は切〕では遅れは出ず、門を入れる前に片づけておくもの）。

## 2026-11-29 棚卸㊻の再測定（main 23083eb1）
- **前提の変化**: crate 分けで送る側の置き場が動いた＝切り替えの写し `crates/areka-session/src/switch_copy.rs`（129 行）、切り替えの資産と知らせ `crates/areka-runtime/src/{switch_assets 255,change_cue 122,switch_cue 121,reload_cue 105}.rs`。本文の `emo2_boot/` の道は古い。ほかの候補に更新の机 `crates/areka/src/update/{desk 739,worker 318}.rs`（`mpsc` で結果を返す）が増えた。`install/desk.rs` は 701 行・`install/worker.rs` は 458 行。旗の見張り `tick_gate_config_producers_tests.rs` は 327 行・`AREKA_PRODUCERS` は 9 行（`[…; 9]`）で、本体・emo-text・実行系・入力・`areka-session`・`areka-placement` の 6 つの `src` を歩く。`tick_wake.rs` 358 行・`tick_gate.rs` 216 行。C29 の着地で送る側は動いていない（MCP の `set_property` は本体の `mcp/mod.rs` に 3 行足しただけ＝今の MCP の受け口に乗る）。
- **触るファイル**: 上の送る側のうち一覧で対象と決めたもの・MCP の受け口（本体の `mcp/mod.rs`・`crates/areka-mcp/src/server.rs`）・`tick_gate_config_producers_tests.rs`・旗の種類を足すなら wintf の `tick_wake.rs`。
- **規模**: 6〜10 のまま（候補が 2 つ増えた分は一覧の 1 タスクに入る）。
- **先に要るもの**: 働きの上では無い。
- **同じウェーブに置けない相手**: `instant-to-interrupt-ticks`＝旗の形に関わらず `crates/areka-runtime/src/switch_assets.rs`（174 行の `Instant::now`）と本体の `install/worker.rs`（326 行）を両方が触る＝同じウェーブに置けない（取る順は `instant-to-interrupt-ticks` → この spec のまま）。`tick-gate-adoption` とは同じ時に走らせず、その前に着地させる。ほかの v0.2.0（`animated-image-import`・`compose-f16-precision`・`element-clipping-option`・`shiori4-api`）とは重ならない。版の外は前回のまま（`multi-ghost-runtime`・`mcp-shiori-query`・`mcp-user-response`・`check-script-arg-checks`・`makoto-reload-directives`・`extra-character-windows`・`mcp-reload`）。
- **席**: `Cargo.lock` の席も emo-text の席も使わない。静かな机・長い負荷の走行・人の待ちは要らない。
- **優先度の区分**: C（バグでない持ち越し・今の既定〔門は切〕では遅れは出ない）。
- **要件定義のモデル**: Opus（今ある旗と、送る側で旗を立てる先例に乗る）。
- **分割の案**: 無し。
- **見つけた穴・古くなった記述**: Current State の `emo2_boot/` の道と行数、`AREKA_PRODUCERS`「今 7 行」（今は 9 行）が古い。「ほかの候補」に MCP の受け口・読み直しの知らせ（`reload_cue.rs`）・更新の机（`update/desk.rs`・`update/worker.rs`）が無い。
