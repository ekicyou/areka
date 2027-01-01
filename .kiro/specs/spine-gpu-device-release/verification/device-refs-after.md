# 片付けの後に残る D2D の参照の数（直しの後）

直しの前の値と数え方は `device-refs.md` に在る。

## 条件

- 測った日: 2027-01-01。
- コード: `e882d4e51` に、下の表の上の 3 つの支えへ欄を足した物。下の 2 行は、`3c02a8d28` に `areka-input` の直しを足した物。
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

`Frontend` のテストは支えを 3 回作る。表は 3 つ目の数である。1 つ目と 2 つ目は、直しの後も 1 だった。

## 測り方

`device-refs.md` の「測り方」と同じコード・同じテストで測った。使い捨ての行は測った後に戻した。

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
