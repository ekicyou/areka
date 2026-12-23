# Brief: wintf-gpu-test-load-flakes

> 2026-12-03 起票。`shiori4-api` の完了の全体テスト（PR#534・コミット `46ebaf988`）で見つけた。`/kiro-discovery` の Path C。

- 優先度の区分: B（テストの揺れ。製品の振る舞いの誤りは、まだ見つかっていない）。

## Problem

全体テスト（`tools/test-all.ps1` の `x64 workspace tests`）の中でだけ、`wintf` の GPU の描画の試験 10 本が赤になる。同じ試験を `cargo test -p wintf --lib` で単独に回すと、1760 本全部が緑になる。

完了の手順は、触っていない crate の赤を「1 回だけ回し直して変わらなければ申し送りで緑」として扱う。そのため、この揺れが続くと次のことが起きる。

- 本物の描画の誤りが、揺れに紛れて見逃される。
- どの spec の完了でも、回し直しと申し送りの手間がかかる。

## Current State

- 赤になった 10 本は、どれも `crates/wintf/src/ecs/graphics` の下で、GPU で描いて読み戻した画素を比べる試験。
  - `visual/draw/emit_promotion_tests.rs`: `promote_and_demote_frames_match_all_nodes_with_f16_root_at_scale_1_and_1_25`
    - 「F16 拡大 1 回 7（Preparing）: ±1 を超える画素 900 個」と出た。期待 `[255, 0, 0, 255]` に対して読み戻しが `[0, 0, 0, 0]` で、描いた中身がまるごと無い形。
  - `visual/draw/emit_layer_tests.rs`:
    - `every_clip_shape_applies_modes_to_the_under_pixels_and_keeps_outside`: `MULTIPLY in rect (22, 18): got [51, 115, 39, 128], expected [142, 97, 33, 255]`
    - `narrowing_the_layer_bounds_does_not_change_the_edge_pixels`: `DESTINATION_OVER in rounded x1 (23, 13): got [96, 137, 51, 185], expected [102, 140, 52, 192]`
  - `visual/draw/emit_read_layer_tests.rs`:
    - `blend_atop_in_an_opacity_layer_matches_the_content_faded_over_the_under_pixels`
    - `layers_without_destination_reads_draw_the_same_bytes_as_today`
    - `blend_atop_in_a_geometry_clip_matches_the_content_drawn_without_the_layer_inside_the_shape`
  - `visual/draw/emit_blend_tests.rs`: `all_26_blends_match_the_formulas_and_keep_outside`
  - `visual/draw/emit_read_tests.rs`: `blend_atop_item_matches_copy_blend_and_source_atop_composed_directly`
  - `visual/draw/emit_precision_tests.rs`: `opacity_steps_through_nested_groups_and_layers_stay_within_one_step`
  - `composite_damage_bitmap_tests.rs`: `bitmap_items_transformed_and_moved_match_full_bytes`
- 揺れ方は 2 通りある。
  - 下の画素や混ぜた結果が少しずれる、または α が半分になる形（`emit_layer_tests` ほか）。
  - 描いた中身がまるごと読み戻せない形（`emit_promotion_tests`）。
- この試験の多くは、直前に main へ入った `compose-f16-precision`（PR#532）の近くにある。f16 の描画面・読み戻し・宛先を読む層が、並べて回したときに何かを取り合っている疑いがある。ただし、測ってはいない。
- 全体テストのログは、見つけたワークツリーの `target/kc-test-all.log` に残っている。ワークツリーを片付けると消える。
- 同じ「並べたときだけ赤」の形の `areka-test-parallel-flakes` は、`crates/areka` の置き場の並びと実機の起動の件で、触る場所が違う。

## Desired Outcome

- 揺れの原因を突き止めて、根を 1 か所で直す。全体テストの並び（`-j 4`）でも単独でも、同じ結果になるようにする。
- 原因が製品の側の誤り（共有の描画面・読み戻しの待ち・デバイスの使い回しなど）なら、それを直す。並べたときにしか出ない形を、決定論の試験で固める。
- 原因が試験の側（試験どうしが同じ資源を取り合う）なら、試験の本質を外さずに取り合いを無くす。

## Approach

1. **再現する**: 全体テストと同じ `-j 4` の並びで `wintf` の lib の試験を、他の crate の試験と一緒に何度か回す。どの組み合わせで赤が出るかを絞る。
   - 赤の文に、デバイスの状態（取り除かれたか）・描画面の種類（f16 か u8 か）・読み戻しの待ちの結果を足して、どこで外れたかを読めるようにする。
2. **仕分ける**: 次のどれかに切り分ける。
   - GPU のデバイスの取り除き・TDR
   - 共有の描画面や読み戻しの置き場の取り合い
   - 読み戻しの完了の待ちの不足
   - 試験の資源の取り合い
3. **直す**: 原因に合わせて根を 1 か所で直す。直す前に赤になる決定論の試験を 1 本添える（並びに頼らずに再現できる場合）。

## Scope

- **In**: 上の 10 本の揺れの原因の特定と直し。同じ原因で揺れる `wintf` の GPU の試験があれば、それも含める。
- **Out**:
  - `crates/areka` の揺れ（`areka-test-parallel-flakes`）。
  - ACM の白の倍率（`hdr-active-color-mode`）。
  - 全体テストの並べ方そのものの方針の変更。

## Boundary Candidates

- `wintf` の GPU の描画面と読み戻し（`ecs/graphics` の emit・composite・readback）。
- 試験の足場（デバイスの作り方・描画面の共有・読み戻しの待ち）。

## Out of Boundary

- GPU の試験を WARP（ソフトの描画）に替えて逃げること。GPU の試験は実 GPU で回す。
- 揺れる試験を `#[ignore]` にしたり、許す誤差を広げたりして通すこと。試験の本質を外さない。
- 全体テストの並び（`-j 4`）を落として逃げること。

## Upstream / Downstream

- **Upstream**: `compose-f16-precision`（f16 の描画面と読み戻し）、`wintf-d2d-composite-rules`（混ぜ方と層）。
- **Downstream**: 全体テストを回すすべての spec の完了の手順。揺れが無くなれば、触っていない crate の赤の回し直しが要らなくなる。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `areka-test-parallel-flakes`（並べたときだけ赤の areka の件。同じウェーブに置いてよい）、`hdr-active-color-mode`（同じ `wintf` の描画の近く。触るファイルが重なれば直列）。

## Constraints

- GPU の試験は実 GPU で回す。WARP の案は出さない。
- 高負荷の再現は何度も回さない。2 回目からは赤の出た試験だけに絞って短く回す。所要時間は先に伝える。
- 全体テストや並べて回す再現は、排他テストの机を取って行う。

## 申し送り（dev-folder-alias より）

- **件 1**: 全体テスト（`x64 workspace tests`）の中でだけ、`crates/areka-emo-text/tests/visual_tree_answer_test.rs` の `emo2_horizontal_typing_and_arrow_scrolls_match_a_fresh_region` が 1 回赤になった（2026-12-08・`dev-folder-alias` の最終検証・コミット `a866bed51`）。同じ試験を `cargo test -p areka-emo-text --test visual_tree_answer_test` で単独に回すと 20 本とも緑。
  - 出た文: `Case { sample: Emo2, vertical: false, k: 2.0 } タイプライター t=TimeSpan(37000000): 区画 0 と 19 の画素が 6 個違う（最初は x=96 y=83: [0, 0, 0, 255] と [0, 0, 0, 0]）`。読み戻しの片方で描いた画素が無い形で、Current State の `emit_promotion_tests.rs` の `[0, 0, 0, 0]` の赤と同じ向き。
  - 触る場所は `wintf` の外（`areka-emo-text` の試験）だが、GPU の描画の読み戻しが負荷の下で欠ける同じ根の疑いがあるので、ここで一緒に見る。根が別と分かったら分けてよい。
- **件 2**（dwrite-metrics-cache-cap より）: 同じ `visual_tree_answer_test.rs` の `emo2_horizontal_phrase_wrap_with_scroll_matches_a_fresh_region` が、全体テストの中でだけ 1 回赤になった（2026-12-08・`dwrite-metrics-cache-cap` の最終検証）。出た文は k=2.0・12 字目・区画 0 と 1 の画素が 14 個違う（最初は `[0, 0, 0, 0]` と `[0, 0, 0, 255]`）。単独に回すと 20 本とも緑。main と枝の同じバイナリを 3 本ずつ同時に 10 回（各 30 本）回しても両方とも赤は 0 本で、件 1 と同じ根（負荷の下の読み戻しの欠け）の疑い。

## 申し送り（text-reveal-dance より・2026-12-13）

- 完了前の全体テスト（コミット `ddf9255c2`・ほかのセッションの作業と重なっていた）で、`wintf` の lib の試験が 34 本赤になった。族は `emit_tests`・`emit_read_tests`・`emit_read_layer_tests`・`emit_layer_tests`・`emit_promotion_tests`・`emit_blend_tests`・`emit_precision_tests`・`composite_damage_bitmap_tests`・`promotion_round_tests`・`promotion_round_log_tests`。直後の `cargo test -p wintf` は全部緑（lib 1,892 本）。
- 失敗の文は 2 種類。ほとんどが `0x8899000C`（`D2DERR_RECREATE_TARGET`・`EndDraw`・ビットマップの作成・合成）、3 件が `CreateDrawingSurface` の `0x887A0005`（`DXGI_ERROR_DEVICE_REMOVED`）。1 度の装置の喪失が、同じ装置を使う試験へ続けて広がった形に見える（原因は調べていない）。論点: 失った装置を次の試験が使い続けていないか、`GetDeviceRemovedReason` を失敗の文に残せないか。

## 申し送り（readme-viewer より）

- 2026-12-23 の完了の全体テスト（コミット `7c8fef032`・`x64 workspace tests`）で、この brief の 10 本に無い試験が 1 本だけ赤になった: `crates/wintf/src/ecs/graphics/readback_tests.rs` の `read_all_follows_the_same_rules`（111 行・`at(3, 3)` が期待 `[0, 255, 0, 255]` に対して `[0, 0, 0, 0]`）。
- 描いた中身がまるごと読み戻せない形で、「揺れ方」の 2 つ目と同じ。使うのは WARP の装置（`warp_device()`）。
- `readme-viewer` の枝は `wintf` を 1 行も変えていない。単独の回し直しの結果は、完了 `readme-viewer` の `tasks.md` の Implementation Notes に書いた。

## 申し送り（flele より・2026-12-23）

- 完了の全体テスト（コミット `eb6d08868`・`x64 workspace tests`）で、`wintf` の lib の試験が 13 本赤になった。族は `emit_layer_tests`・`emit_read_layer_tests`・`emit_promotion_tests`・`emit_group_sampling_tests`・`emit_read_tests`・`emit_precision_tests`・`promotion_round_tests`・`promotion_round_log_tests`。
- 失敗の文に `0x8899000C`（`D2DERR_RECREATE_TARGET`）と `0x887A0005`（`DXGI_ERROR_DEVICE_REMOVED`）が出た。`text-reveal-dance` の申し送りと同じ形。System のイベントログに、同じ時間帯のドライバーの記録は見つからなかった。
- 直後の `cargo test -p wintf --lib` は 2,039 本全部が緑。`flele` の枝は `crates/wintf` を 1 行も変えていない。
