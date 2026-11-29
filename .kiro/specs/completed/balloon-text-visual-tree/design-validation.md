# 設計の検証: balloon-text-visual-tree

- 対象: `design.md`（2026-11-28 生成）・`requirements.md`（承認済み）・`research.md`
- 進め方: `kiro-validate-design`（Analysis → Critical Issues → Strengths → GO/NO-GO）。対話なしで判定まで行った。
- 手で確かめたコード: wintf `ecs/graphics/damage.rs`（`plan`・`scroll_check`）・`visual/draw/diff.rs`（`item_bounds`・`item_entry`）・`visual/draw/builder.rs`（`TreeFrame::Root` の根の局所）・`visual/draw/README.md`（写し）・`readback.rs`・`composite.rs`（`copy_to`・`create_bitmap`・`read_all`）・`components.rs`（`SurfaceGraphics::composite`）・`core.rs`（`d3d()`）・`visual/mod.rs`（`wants_own_surface`）・`visual/promotion_shape.rs`（`OutOfBounds`）・`world/mod.rs`（13 段の順）・emo-present `mount.rs`・emo-text `surface.rs`・`actor_present.rs`・areka `mcp/dump_balloon.rs`・areka-input の `marker_at_point` の呼び手。

## Design Review Summary

差し込み口そのものを区画の描画面の持ち主にし、送りの節 1 つの整数の `offset` だけで送りを表し、行の節は `offset` (0, 0)・命令の列の中で `scale(k)`・補間 `NEAREST_NEIGHBOR` にする形は、wintf の写しの条件（`scroll_check` の「対の原点の差が同じ整数・線形の部分がビットで同じ・`exact` の差も同じ」と、最近傍ならにじみの余白 0）にコードの上で合っている。読み戻しの新しい口も `pub(crate)` の部品だけで `readback.rs` に閉じて組め、ウェーブの約束・同じフレームの届け・1,000 行も守れる見込み。残る弱さは「送りだけのフレーム」の外側（送りと行の中身の変化が同じフレームに重なる回）の扱いが書かれていないことと、呼び手の一覧の漏れと、測りの関門が落ちたときの戻り道の 3 つで、どれも設計の討議で決められる。

## 確かめた主張（コードと照合）

| 主張 | 結果 | 根拠 |
|---|---|---|
| 送りの節＋行の節の形が wintf の写しの条件を満たす | 満たす | 区画は自分の描画面を持つ → `plan` が描画面の全面の候補 E0 を先に見る。根の命令の列なし（差し込み口は `GraphicsCommandList` を持たない）。まとめ・図形の切り抜き・`SOURCE_OVER` でない件なし。行の節の項は `world_mat = 平行移動(送りの節の offset)`・拡大 1 なので `origin` と `exact` の差は整数で f32 でも丸まらず、`linear` は恒等。最近傍の件は `item_bounds` で余白 0。消える行・入る行は「写した後／写す前に描画面の外」の判定と、設計の「`local_aabb` と同じ矩形で区画と交わる行だけ節にする」が同じ物差し |
| 区画の位置だけの変化で描き直さない（1.5） | 満たす | `TreeFrame::Root` は根の局所の DIP で組むので持ち主の `offset` は項に入らない（README「描画の木を持つ持ち主: … 計画は `skip`」） |
| 節は `WorldVisual` を持つ（持ち主にならない） | 満たす | `wants_own_surface` は `!is_node` で持ち主。`VisualDrawContent` は `WorldVisual` を `require` で連れてくる・送りの節は明示で持つ |
| `readback.rs` だけで待たない読みを組める | 組める | `SurfaceGraphics::composite()`・`SurfaceComposite::copy_to`・`create_bitmap` は `pub(crate)`、`GraphicsCore::d3d()` は `pub`。`copy_to` は的を透明に塗るので、上がった子孫を一時の的へ写してから重ねる設計の手順は必要で正しい。入れ物の `bitmap` は非公開の欄なので `composite.rs` に触らない道はこれだけ |
| 同じフレームの合成に出る（1.9・4.6） | 出る | `try_tick_world` は Update → … → PostLayout → GraphicsSetup → Draw → PreRenderSurface（描画面の作成） → RenderSurface の順。`present_frame` は Update |
| ウェーブの約束 | 守れる | wintf は `readback.rs`（＋新しいテストのファイル）・`com/dxgi.rs`・`com/wuc.rs`・`com/mod.rs` の 1 行だけ。`create_composition_swap_chain`・`create_composition_surface_for_swap_chain` の本番の使い手は `surface.rs` だけ（git grep で確認）。`visual/draw/`・`draw_content.rs`・emo-present の `lib.rs`・`mount.rs`・areka-runtime の `frame/` に変更なし |
| 1,000 行 | 守れる見込み | `readback.rs` 228 行・`surface.rs` 937 行（書き直しで減る）・`actor_present.rs` 866 行・`viewbox_draw_render.rs` 809 行（書き直し）・`actor_test_support.rs` 527 行・`tests/support/mod.rs` 572 行。上限の近い `viewbox_draw_decoration_tests.rs`（966 行）は読み先の付け替えで越えうるので、タスクで分ける前提を置く |
| 記録の無い失敗の道 | 無い | 作る段は `error!`＋`Err`、読み戻しは wintf の `report` が 1 度だけ、縮退は `wintf::damage` の行だけ。`dump_balloon` の `Reader` は `Send` を求めないので `PendingSurfaceRead` を `Send` にしない決めと合う |

## Critical Issues

🔴 **Critical Issue 1**: 送りと行の中身の変化が同じフレームに重なる回の描き方が決まっていない
**Concern**: wintf の全面の候補は、対の取れない項が 1 つでも写しの前後で描画面の中に在ると写しを捨てる（`scroll_check` の `lone_prev`・`lone_now`）。行の版が上がると対が取れないので、送りと同じフレームで前の行が変わる回（禁則や語の送りで前の行の字が次の行へ移る自動の送り・ホイールの送りでホバーが別の選択肢の行へ移る回）は、写しが捨てられて全部の描き直しになる。今の自前の計画は「写し＋変わった行の描き直し」でこれを済ませていた。設計の System Flows と Testing Strategy は「送りだけ」「変化なし」「字が足されただけ」の 3 つしか書いていない。
**Impact**: 要件 2.3 は「送りだけのフレーム」だけを欠陥にするので違反ではない。ただ、タイプ中の自動の送りと選択肢の上でのホイールは実際によく起きる送りなので、2 の目的（送るたびに全部を描き直さない）がそこで効かない。9.9 の実機の確かめが「`shift_area > 0` の回が 1 度でも在る」で通っても、主な道が全部の描き直しのままになりうる。
**Suggestion**: ⑴ 重なる回を System Flows に足し、期待する描き方（`full` か `partial` と `reason`）を決めて `visual_tree_scroll_test.rs` に 1 本ずつ固める。⑵ 「写しの先の中で対の取れない項は、写した後に範囲だけ描く」を wintf の写しの決まりの足りない所として、wintf 側の brief へ申し送る（この spec では wintf の決まりに触らない）。⑶ 9.9 の実機の確かめは、矢印の押下（ホバーの変わらない送り）で写しの行を残す手順に絞る。
**Traceability**: 2.2・2.3・2.5・9.3・9.9
**Evidence**: design.md「System Flows / 1 フレームの流れ」の箇条書き 3 つ・「LineRecorder」の `LineKey`（ホバーを含む）・「Testing Strategy / 結合」

🔴 **Critical Issue 2**: 口の形を変える影響の一覧に漏れがあり、形を写したテストが古い形のまま残る
**Concern**: ⑴ `marker_at_point` に `&World` を足すと、`crates/areka/src/runtime_tests/frame_shell_box_arrow_tests.rs`（128・138 行）も変わるが、Modified Files に無い（組み立てで見つかるが、本体のテストの持ち場の見積りから漏れる）。⑵ emo-present の `presenter_hide_contract_tests.rs` は「`TextSurface::attach` と同じ形」と書いて差し込み口へ `VisualGraphics`（自前の SpriteVisual）を挿す写しを持つ。移した後の差し込み口は `OwnSurface`＋`Arrangement`＋送りの節なので、このテストは赤にならないまま違う形を固める。`frame_visibility_integration_tests.rs`（383 行付近）の説明も `VisualGraphics` の挿入に依っている。設計の境界は emo-present を「触らない」としており、この写しをどう扱うかが書かれていない。
**Impact**: 隠す・見せるの契約（1.7）の檻が、移した後の形を見ていないのに緑のまま残る。陳腐化テストの扱い（9.6）と境界の約束（10.3）のどちらにも載らない。
**Suggestion**: Modified Files に `frame_shell_box_arrow_tests.rs` を足す。`presenter_hide_contract_tests.rs` の写しは新しい形（`OwnSurface`＋物理ピクセルの `Arrangement`＋`HitTest::none()` の子）へ直すか、9.6 の手順で取り下げて同じ主張を emo-text 側の決定論のテスト（差し込み口の部分木ごと隠れる）へ移すかを討議で決め、境界の節に書く（要件の約束は emo-present の `lib.rs` を触らないことだけで、テストのファイルは禁じていない）。`frame_visibility_integration_tests.rs` の説明も合わせる。
**Traceability**: 1.7・9.5・9.6・10.3
**Evidence**: design.md「File Structure Plan / Modified Files（emo-text の外）」「Boundary Commitments / Out of Boundary」

🔴 **Critical Issue 3**: 測りの関門が落ちたときの代わりの形が決まっていない
**Concern**: 設計の芯（行の節の `NEAREST_NEIGHBOR`・守りの余白を足さない行の範囲）は測りの関門 1・2 に掛かっており、落ちたときは「設計へ戻る」だけが書かれている。特に関門 2 は、選択肢の帯の広げ（`band_extent`・`band_offset`）や下線、墨のはみ出しが既定の行間（拡大 1.25 で約 2.5 px）を越えると、隣の行と範囲が重なって wintf の帯の広げが全面まで届き、2.3 の欠陥になる。選択肢の並んだバルーンは送る機会の多い形で、ここが落ちる見込みは小さくない。
**Impact**: 最初のタスクで落ちると、実装の途中で設計の討議へ戻り、wave の並びが止まる。
**Suggestion**: 討議で代わりの形を 1 つ先に決めておく。候補: 行の節に「その行の送りの帯（行の上端から次の行の上端まで）」の矩形の切り抜きを持たせ、項の範囲を親の鎖の切り抜きで切らせる（`item_bounds` は `parent.clip` で切る・`scroll_check` は矩形の切り抜きを許す）。この形の代価（帯の外へ出る墨が切れる・3.4 の述語との兼ね合い）も関門 2 で一緒に測る項目に入れる。
**Traceability**: 2.2・2.3・3.3・3.4・9.3（仮定 5）
**Evidence**: design.md「Testing Strategy / 測りの関門」1・2・「決めたこと / 行の範囲」・「Open Questions / Risks」6

## Design Strengths

1. **送りを整数の 1 か所に閉じた**: 端数（`scale(k)`・台詞の座標の原点）を命令の列の中に閉じ、送りは送りの節の整数の物理ピクセルの `offset` だけにしたので、`scroll_check` の「原点・`exact` の差が同じ整数・`linear` がビットで同じ」が行列の積の丸めに依らずに成り立つ。描く位置・選択肢の当たり・箱の字の矩形が同じ `committed` を読む決めで、当たりと絵がずれる道も閉じている。
2. **wintf の働きを使い切り、足すのは読み戻しの口だけ**: 位置だけの変化の `skip`・自動の上げ下げ・入れ物の α の当たり（印）をそのまま受け、文字のための特別な仕組みを足していない。読み戻しの新しい口も `copy_to` が的を塗る性質まで踏まえた手順になっており、`composite.rs` と `visual/draw/` に触らずに組める。

## Final Assessment

- **Decision**: **GO**
- **Rationale**: 設計の芯（区画＝持ち主・送りの節の整数の `offset`・行の節の最近傍・読み戻しの口）はコードの上で wintf の写しの条件と `pub(crate)` の部品に合っており、ウェーブの約束・同じフレームの届け・記録の無い失敗の無さも守れる。3 つの課題は形を覆すものでなく、書き足しと前もっての決めで済む。
- **Next Steps**:
  1. 設計の討議（`/kiro-design-discussion balloon-text-visual-tree`）で上の 3 つと、design.md の Open Questions 1〜6 を議題にする。
  2. 決めを design.md に移した後、`/kiro-spec-tasks balloon-text-visual-tree` でタスクを作る（最初のタスクは測りの関門）。
