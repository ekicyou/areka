# Brief: present-emit-tail-latency

> 2026-10-07 `animated-image-playback` の完了時の棚卸で起票（`completed/areka-P0-animated-image-playback/tasks.md` の Implementation Notes の 1.1・6.2、`research.md`「後の数字」）。

## Problem

シェルの絵を出す適用（emo-present の `ShowSurface`）のうち、約 1.2% が 16 ms を超える（最大 315〜360 ms）。その適用の間はその窓の絵が止まって見える。動く絵（APNG・動く WebP）は適用の回数を約 13 倍にするので、16 ms を超える適用の本数も同じ割合で増え、カクつきが目に見えやすくなった。

## Current State

- 適用の時間は `crates/areka-emo-present/src/presenter/show.rs` の `timing.mark(Stage::…)` で段ごとに測り、関数の終わりの `timing.emit(` が perf の行を 1 行出す。
- 16 ms を超えた適用は**全部**、最後に記録した段（合成の覚えに当たらなかったときは `Stage::MaskGen`、当たったときは `CacheLookup`）から `timing.emit(` までの、どの段にも入らない区間で時間を使っている。この区間に何があるか（`info!` の 1 行・窓寸の照合・`frame_of(world)`・`take_delta` など）は測っていない。
- `animated-image-playback` の前の実行体でも同じ割合で出る（6.2 の A/B 交互の計測）。本 spec が持ち込んだものではない。
- 中央値は速い（A/B 交互で前 p50 0.9〜1.5 ms・後 1.5 ms 前後）。問題は尾だけ。

## Desired Outcome

- 測っていない区間に段を足し、16 ms を超える適用の時間がどこで使われているかが perf の行で分かる。
- 原因を根本で直し、16 ms を超える適用が出なくなる（直せない外因なら、その理由と数字を記録して閉じる）。

## Approach

まず計測（区間に段を足す）→ 原因の特定 → 根本の直し、の順。原因の見立て（記録の書き出し・ロックの待ち・確保・OS の呼び出し）は計測の後に決める。時刻は正確に扱う（設計の大原則）ので、待ちを丸めたり間引いたりして見かけの数字を下げる案は取らない。

## Scope
- **In**: `show.rs` の適用の測っていない区間の計測と、その原因の直し。perf の行の段の追加。
- **Out**: 合成（emo-compose）そのものの速さ・動く絵の再生の決まり・文字の層。

## Boundary Candidates
- 表示の段（`crates/areka-emo-present/src/presenter/show.rs`・`presenter/` の計時）
- 原因が記録や OS の呼び出しなら、その呼び出し元

## Out of Boundary
- 動く絵の適用の回数を減らすこと（再生の決まりは `animated-image-playback` で確定）

## Upstream / Downstream
- **Upstream**: `animated-image-playback`（✅ 10-07・適用の回数が増えた）・draw-load-parity（perf の行と段の計時）
- **Downstream**: 動く絵を使うすべてのゴースト・`seriko-trigger-intervals`

## Existing Spec Touchpoints
- **Extends**: なし
- **Adjacent**: `tick-gate-adoption`（`apply_show` を対象外と確定済み）・`mcp-strict-errors`（`show.rs` に触る）

## Constraints
- 1 フレーム遅らせる解は取らない。状態の持ち方を変えて解く。
- 計測は `tools/perf/` の A/B 交互の手順で前後を比べる（機械の負荷で桁が動くので、単発の数字で判定しない）。
- 規模の見立て: S〜M（5〜10）。


## 追記（2026-10-23 `areka-P0-window-link-directives` の完了の棚卸）

- **件 1: ぱすたの動く WebP が合成の覚えに当たらないまま合成し直され続け、そのあいだ MCP の `sakurascript` の返事が遅れる**。
  - 見たこと（`.kiro/specs/completed/areka-P0-window-link-directives/signoff.md` の「申し送り」ⅳ）: ぱすた（`pasta-in-windows`）の実機の 3 回目の走り 1 で、MCP の `sakurascript` の返事が 4.5 秒と 10 秒超かかった。そのあいだ、面 1001・1002 の動く WebP の玉が毎秒 10〜48 回、`cache_hit=false`（合成の覚えに当たらない）で合成し直されていた。`loop ticker catch-up`（刻みが詰まった印）が 01:22:29 に 20 回出ていた。`window-link-directives` の判定の赤の原因ではなかった。
  - 本 spec との関わり: `cache_hit` は本 spec が測る `presenter/show.rs` の適用の perf の行の欄（覚えに当たらないと `Stage::MaskGen` まで進む）。動く絵の適用が重いと刻みが詰まり、同じ UI のスレッドで受ける MCP の返事も遅れる見込み（確かめていない）。
  - やること: まず測る。ぱすたを起こしたまま、適用の回数・`cache_hit` の割合・1 回の時間・刻みの詰まりと MCP の返事の遅れを並べ、遅れが適用の重さから来るかを切り分ける。動く絵のコマが毎回覚えに当たらないのが正しい（コマごとに絵が違う）のか、覚えの鍵が要らない違いを含んでいるのかも見る。
  - 起票の理由: 測る場所（適用の計時と perf の行）が本 spec と同じ。原因が合成の覚えの鍵や合成そのもの（本文の Out「合成そのものの速さ」）と分かったら、本 spec は計測と記録で閉じ、直しを別に起票する（本文の「分割の案」と同じ）。

## 申し送り（wintf-visual-damage-redraw より・2026-11-14）

- **wintf の描画面ごとの所要の記録の行が在る**: target `wintf::damage`・水準 debug・文言 `[render_surface] damage`（`crates/wintf/src/ecs/graphics/systems/render.rs` の `log_damage`）。欄に `mode`（`full`・`partial`・`present`・`skip`）・`area`・`present_area` と、合成の所要 `compose_us`・描画面へ写す所要 `present_us` が在る。所要はこの target の debug が開いているときだけ測る（閉じていれば 0・計画と答えは変わらない）。適用の後の wintf の側の時間を切り分ける計測に使える。正本: `.kiro/specs/completed/wintf-visual-damage-redraw/design.md` の DamageRecord。
- **描かない回が増えた**: 計画が `skip` の回は入れ物を合成せず、WUC の描画面へも写さない（`BeginDraw` しない）。範囲だけの回の部分の `BeginDraw` は、前の合成を描画面へ写し終えた後だけ（写せていなければ全面で写す）。既存の `[tick]` の行の `rendersurface_us` は係の全体の所要のまま（文言と欄は変えていない）。この spec が wintf の描画の時間を見るなら、前後を比べるときこの変化の後の main で測る。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）

- 測り直したのは追記の件 1（ぱすたの動く WebP と MCP の返事の遅れ）だけ。静的な調べで、走らせてはいない。
- 件 1 の「`cache_hit=false` が続く」は正しい動き: 合成の覚えは 3 つまでで、鍵はサーフェス・着せ替え・コマの組。コマが替わるたびに絵が違うので当たらない（12-06 の面 1002 の走りでも 5,137 回中 0 回）。鍵の直しは要らない。
- 件 1 の「適用が重くて刻みが詰まる」は、release 版では無くなった見込み: 10-23 の走りは debug 版（`cargo test`）で、適用 1 回が中央値 8.7 ms（10-30 の測り）だった。その後 `animated-surface-log-flood`（10-31）・`hit-id-pass`（11-21・CPU のマスクを作らない）・`draw-methods-canon`（11-28・合成を GPU へ）・`idle-cpu-load`（12-06）が着地し、12-06 の release の 2 本では、適用が中央値 1.2 ms・p95 3.0 ms、`loop ticker catch-up` は 7 分で 0〜1 件（根拠は `completed/idle-cpu-load/results/after-1002-20261206/` の `judge-baseline.txt`）。
- まだ分からないこと: MCP の返事の遅れそのものを測った記録は、10-23 より後に無い。MCP は今も UI スレッドの刻みで汲み（`crates/areka/src/mcp/mod.rs` の `drain`・Input の段）、`sakurascript` は kanade の返事を次の刻みで受け取る。kanade は SHIORI との往復が終わるまで台本を受けないので、遅れの元が SHIORI の側だった可能性も残る。
- いちばん安い確かめ: ぱすたの実機の確かめがある spec（`balloon-append-tags`）の走りで、MCP の `get_status`（kanade を待たない）と `sakurascript` を 10 回ずつ送って所要を並べる（数分・静かな机は要らない）。両方が速ければ件 1 を閉じる。`sakurascript` だけが遅ければ SHIORI の往復、両方が遅ければ刻みの側。
- 本文の尾（16 ms を超える適用が約 1.2%）も、同じ 12-06 の release の 2 本では、最初の 60 秒を除くと 0 回（約 10,300 回の最大が 10.2 ms）、全部の区間でも最大 16.1 ms。emo2 では確かめていない。着手の前に短い走り 1 本で、まだ残るかを先に見る。
- 触るファイル: `crates/areka-emo-present/src/presenter/{show.rs(540), timing.rs(343)}` と `timing_tests.rs`(585)・`presenter_perf_log_tests.rs`(797)。段の名前を変えるなら `tools/perf/` の読み手も。段は今 5 つ（照会・計画・挿入・頁の上げ・節へ写す）で、最後の印（307 行目）の後の、配置・見える印・記録の区間がまだ段に入らない。Current State の `Stage::MaskGen` と、合成や `set_display` の話は古い。
- 規模: 5〜10 タスクのまま（残っていなければ計測と記録だけの 2〜3）。分割の案: なし。直しが emo-present の外で大きいと分かったら、計測と記録で閉じて別に起票する。
- 先に要るもの: 無し。同時に走らせない相手: `show.rs`・`presenter/` を触る spec（`balloon-element-order` ほか）。優先度の区分: B。要件定義のモデル: Opus（原因がロックやスレッドの待ちと分かったら、設計は Fable）。

## 申し送り（balloon-append-tags より・2026-12-23）

- 件 1 の「いちばん安い確かめ」を、ぱすたの実機（release 版）で行った。`get_status` と `sakurascript` を交互に 10 回ずつ送り、返事までの時間は、`get_status` が平均 16.0 ミリ秒・最大 19.0 ミリ秒、`sakurascript` が平均 15.8 ミリ秒・最大 17.9 ミリ秒だった。4 秒以上の遅れは 0 回である。両方が速いので、上の決めのとおり件 1 は閉じてよい。
- 測ったのは、台詞の合間の約 7 秒だけである。長く動かした後や、負荷の高いときは測っていない。
- 参照: `.kiro/specs/completed/balloon-append-tags/real-run.md` の「G: 返事までの時間」。

## 申し送り: `tick-gate-adoption` は閉じた

- 刻みを省く門は既定で働いているので、この spec は無い。上の本文で同 spec を相手に挙げた所は、重なりとしては数えない。測る側の直しは `roadmap.md` の覚え書きに在る。
