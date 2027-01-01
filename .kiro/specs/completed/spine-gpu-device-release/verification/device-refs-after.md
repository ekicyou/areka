# 片付けの後に残る D2D の参照の数（直しの後）

直しの前の値と数え方は `device-refs.md` に在る。

## 条件

- 測った日: 2027-01-01。
- コード: `e882d4e51` に、下の表の上の 3 つの支えへ欄を足した物。`areka-input` の 2 行は、`3c02a8d28` に直しを足した物。`areka-emo-text` の 2 行は、`59f8e0788` に直しを足した物。
- debug ビルド、実のハードウェア GPU。窓は出していない。
- テストは支えごとに別の `cargo test` で、1 本だけを走らせた（`--nocapture`）。

数は、計測が自分で持つ 1 件を含む。1 なら、ほかに持ち主は居ない。

## 前と後

「後」は、片付けの後、追加でループを回す前に読んだ数である。

| 支えか所 | 測ったテスト | 直し | 前 | 後 |
|---|---|---|---|---|
| `LapRig` | `areka-session` の `a_parallel_flow_goes_on_over_a_shell_reload` | `_gpu` の前の欄 `_pump` | 9 | 1 |
| `GpuRig` | `areka` の `balloon_text_lies_on_the_background_at_the_text_area_origin` | 同上 | 9 | 1 |
| `Frontend` | `areka-runtime` の `a_preview_of_a_future_script_keeps_the_shown_glyphs_in_place` | 同上 | 24 | 1 |
| `areka-input` の `Rig` | `areka-input` の `a_right_press_on_a_link_is_recorded_without_selecting_or_breaking` | `_permit` の前の欄 `_pump` | 9 | 1 |
| 支えを通さない 1 本 | `areka-input` の `a_pressed_choice_row_settles_and_pressing_it_again_selects_nothing_without_warn` | テストの終わりで送信端を捨て、`finish_ui_task`、実行時を捨てる | 9 | 1 |
| `areka-emo-text` の `Rig`（`Scene` を通す） | `areka-emo-text` の `definition_and_script_reach_the_painted_result` | `Rig` の最後の欄 `_pump`。`Scene` の欄 `talk` を `rig` の前へ移す | 16 | 1 |
| `areka-emo-text` の `Rig`（直に使う） | `areka-emo-text` の `a_motion_in_the_full_text_rebuilds_the_surface_once_no_later_than_the_first_glyph` | `Rig` の最後の欄 `_pump` | 12 | 1・1 |

`Frontend` のテストは支えを 3 回作る。表は 3 つ目の数である。1 つ目と 2 つ目は、直しの後も 1 だった。

`a_motion_in_the_full_text_…` も支えを 2 回作る。「前」は 2 つ目の数である（1 つ目は 1）。「後」は 2 つの数を並べた。この行の「前」は、直しを入れる直前に同じコードで測った。`Scene` の行の「前」の 16 も、同じ時に測り直して同じ値だった。

## 測り方

`device-refs.md` の「測り方」と同じコード・同じテストで測った。使い捨ての行は測った後に戻した。

直に使うテストは `device-refs.md` の表に無い。`actor_reveal_motion_margin_tests.rs` の `stage` の中、`rig.world = world;` の直後で `hold("direct", &rig.world)` を呼んだ。`say("before teardown")` は置いていない。

## 出力

```text
Frontend#0 after teardown: d2d=1
Frontend#1 after teardown: d2d=1
Frontend#2 after teardown: d2d=1
LapRig#0 before teardown: d2d=50
LapRig#0 after teardown: d2d=1
GpuRig#0 before teardown: d2d=70
GpuRig#0 after teardown: d2d=1
settle test#0 before teardown: d2d=15
settle test#0 after teardown: d2d=1
input Rig#0 before teardown: d2d=15
input Rig#0 after teardown: d2d=1
```

`areka-emo-text`（直しの前）:

```text
scene#0 before teardown: d2d=22
scene#0 after teardown: d2d=16
direct#0 after teardown: d2d=1
direct#1 after teardown: d2d=12
```

`areka-emo-text`（直しの後）:

```text
scene#0 before teardown: d2d=22
scene#0 after teardown: d2d=1
direct#0 after teardown: d2d=1
direct#1 after teardown: d2d=1
```

## 完了の時に取り込んだテスト

`main` の PR#951 で入った `crates/areka-input/src/link_hover_tests.rs` も、受け取りの仕事を起こす。`a_settled_choice_sends_nothing` は、仕事を残したまま終わっていた。終わりで送信端を捨て、`finish_ui_task` を呼ぶ形へ直した。数え方は上と同じである（使い捨てのコードは戻した）。

| 場面 | 直しの前 | 直しの後 |
|---|---|---|
| バルーン | 9 | 1 |
| シェルの箱 | 22 | 1 |
