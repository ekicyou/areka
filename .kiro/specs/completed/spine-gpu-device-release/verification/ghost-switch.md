# ゴーストの切り替えで残る資源の数

測った日: 2027-01-01。コミット `52070a0dd` に、切り替えのテストを足した状態。debug ビルド、実のハードウェア GPU、Windows 11、論理 CPU 22。窓は出していない。

結論: 本番の切り替えに漏れは見つからなかった。A → B → A → B → A と替えても D2D の参照の数は 36 のままで、切り替えるたびに前のゴーストの `TextLayerRuntime` が落ちた。本番のコードは変えていない。

## 測り方

テストは `crates/areka-session/src/ghost_session_switch_gpu_release_tests.rs` の `switching_ghosts_back_and_forth_releases_the_previous_text_resources` である。

- 土台は `lap_rig_of`。偽の SHIORI のゴースト A・B、実 GPU、偽の窓ハンドルを使う。
- 通る経路は、起動が `boot_ghost`、切り替えが `request_ghost_switch` から `take_down`・`boot_into` まで。どちらも本番の関数である。
- 切り替えで生える窓は、本番と同じく `WintfTaskPool` へ積まれ、`drain_task_pool_commands` が World へ当てる。テストはその窓へ偽の `WindowHandle` と、96 の `DPI` を付ける。
- 数える時点は、スコープ 0 の文字の面が在り、字が「こんにちは」まで出て、トークの終わりの合図（`RuntimeWiring::talk_ends`）が届いた後である。
- D2D の参照の数には、数えるための 1 件（`D2dRefs`）を含む。今のゴーストが装置を使うので、1 にはならない。
- 前のゴーストの実行時は、切り替えの前に取った `Weak` の `upgrade()` で見る。

```text
cargo test -p areka-session --lib switching_ghosts_back -- --test-threads=1
```

## 段ごとの数

| 段 | D2D の参照の数 | 前のゴーストの `TextLayerRuntime` |
|---|---|---|
| 最初の A | 36 | ― |
| 1 回目の B | 36 | 落ちた |
| 2 回目の A（N1） | 36 | 落ちた |
| 2 回目の B | 36 | 落ちた |
| 3 回目の A（N2） | 36 | 落ちた |

N2 は N1 以下なので、合格である。数を出す 1 行を一時的に足し、次の走りをした。どの走りでも表と同じ値だった。

- 1 プロセスずつ 10 回（1 回 6〜9 秒）
- 4 プロセスを同時に走らせることを 3 回、計 12 回（1 回 10〜12 秒）

3 回目の A の後に、台詞の時計を止めたままフレームを回し、1〜2 フレームごとに 30 回読んだ走りも 1 回した。数は 36 のまま動かなかった。

`cargo test -p areka-session ghost_`（ほかのテストと並べた走り）の結果: 580 本が通り、失敗は 0 本、`#[ignore]` は 2 本だった（291 秒、`RUST_TEST_THREADS=4`）。切り替えのテストもこの中で通った。

## 漏れをわざと作ったときの赤

`switch_to` の先頭に次の 1 行を足し、前のゴーストの実行時の複製を持ち続けた。

```rust
std::mem::forget(Rc::clone(runtime(lap)));
```

切り替えのたびに参照が 6 ずつ増え、`Weak` の確かめが赤になった。

```text
thread '…::switching_ghosts_back_and_forth_releases_the_previous_text_resources' (45144) panicked at crates\areka-session\src\ghost_session_switch_gpu_release_tests.rs:133:5:
前のゴーストの文字の実行時が残った切り替え: ["1 回目の B", "2 回目の A", "2 回目の B", "3 回目の A"]（D2D の参照の数: [("最初の A", 36), ("1 回目の B", 42), ("2 回目の A", 48), ("2 回目の B", 54), ("3 回目の A", 60)]）

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1423 filtered out; finished in 7.94s
```

同じ複製を持ったまま、`Weak` の確かめだけを `true ||` で外した。数の確かめも赤になった。

```text
thread '…::switching_ghosts_back_and_forth_releases_the_previous_text_resources' (30188) panicked at crates\areka-session\src\ghost_session_switch_gpu_release_tests.rs:138:5:
D2D の参照の数が 2 回目の A の 48 から 3 回目の A の 60 へ増えた（全部の段: [("最初の A", 36), ("1 回目の B", 42), ("2 回目の A", 48), ("2 回目の B", 54), ("3 回目の A", 60)]）

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1423 filtered out; finished in 6.78s
```

どちらの出力も、テストの名前のモジュールの部分を「…」に縮め、スタックの表示を省いた。足した行は 2 つとも消し、もう 1 回走らせて緑に戻ったことを確かめた。
