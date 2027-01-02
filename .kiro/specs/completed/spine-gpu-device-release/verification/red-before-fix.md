# 足場の直しを外したときの赤

測った日: 2027-01-01。コミット `c9386ec0d` に、足場の直しと戻りを防ぐテストを足した状態。debug ビルド、実のハードウェア GPU。窓は出していない。

## 手順

1. 直しの在る状態で、戻りを防ぐテストを走らせた。通った。
2. `crates/areka-session/src/spine_harness_test_support.rs` の `shutdown_bounded` で、`finish_ui_task("emo-text", text_pump);` を `drop(text_pump);` へ戻した。変えたのはこの 1 行だけである。
3. 同じテストを走らせた。失敗した。
4. 1 行を元に戻し、もう 1 回走らせた。通った。

走らせたコマンド:

```text
cargo test -p areka-session --lib shutting_down_after_drawing
```

## 結果

| 状態 | 片付けの前 | 片付けの後 | テスト |
|---|---|---|---|
| 直しを外した | 29 | **9** | 失敗 |
| 直しが在る | 1 より大きい（テストが確かめる） | 1 | 成功 |

文字の面が在ることの確かめは、どちらの状態でも通っている。

## 直しを外したときの出力

この走りの後に `cargo fmt` で改行だけが変わった。今のファイルでは、失敗の行は 36 行目でなく 40 行目である。

```text
running 1 test
test spine_tests::gpu_release_tests::shutting_down_after_drawing_text_releases_the_d2d_device ... FAILED

failures:

---- spine_tests::gpu_release_tests::shutting_down_after_drawing_text_releases_the_d2d_device stdout ----

thread 'spine_tests::gpu_release_tests::shutting_down_after_drawing_text_releases_the_d2d_device' (36876) panicked at crates\areka-session\src\spine_tests\gpu_release_tests.rs:36:5:
assertion `left == right` failed: 片付けの後も D2D の装置が残っている: 参照の数は片付けの前 29・後 9
  left: 9
 right: 1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    spine_tests::gpu_release_tests::shutting_down_after_drawing_text_releases_the_d2d_device

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1422 filtered out; finished in 1.73s
```
