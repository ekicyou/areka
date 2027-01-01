# 触ったクレートのテストと差分の確かめ

確かめた日: 2027-01-01。コミット: `1214b1131`。比べる元: `c2eb114ce`。コードは変えていない。

## テスト

どれも `--no-fail-fast` と `--test-threads=4` で走らせた。`gui_` と `#[ignore]` のテストは走らせていない。出力は `target/spine-gpu-device-release/final-test-*.log` に在る。

| 走り | 成功 | 失敗 | 無視 | 外した数 |
|---|---|---|---|---|
| `cargo test -p areka-runtime` | 2,068 | 0 | 3 | 0 |
| `cargo test -p areka-emo-text` | 2,180 | 0 | 48 | 0 |
| `cargo test -p areka-input` | 493 | 0 | 0 | 0 |
| `cargo test -p areka`（3 組だけ） | 25 | 0 | 0 | 2,602 |

3 組の内訳は、`alloc_talk_tests` が 5 本、`alloc_talk_shiori_tests` が 8 本、`alloc_talk_ways_tests` が 12 本で、合わせて 25 本である。

```
cargo test -p areka --no-fail-fast -- alloc_talk_tests:: alloc_talk_shiori_tests:: alloc_talk_ways_tests:: --test-threads=4
```

`alloc_talk_shiori_tests::a_long_talk_through_shiori_leaves_nothing_beyond_a_short_one` は、以前の重い全部の走りで 1 回赤になった（`alloc-talk-cage-flakes` に起票してある）。今回は赤にならなかった。

### `areka-session` と `areka` の残り

`peak-after.md` の走り（コミット `fcd4c125a`）の結果を使う。`git diff --stat fcd4c125a..HEAD -- crates` の出力は空で、その後にコードは変わっていない。

| 走り | 成功 | 失敗 | 無視 |
|---|---|---|---|
| `areka`（3 組を外す） | 2,581 | 0 | 21 |
| `areka-session` の組 1（`ghost_`） | 580 | 0 | 2 |
| `areka-session` の組 2（`ghost_` 以外） | 839 | 0 | 3 |
| `areka-session` の通し | 1,418 | **1** | 5 |

`areka-session` の 2 組は合わせて 1,424 本で、全部のテストを含み、全部通った。

通しの走りでは 1 本が失敗した。`ghost_session::shell_balloon_switch_composite_tests::a_composite_shell_is_switched_to_and_reloaded_with_the_tables_of_its_lenders` である。失敗の文は `peak-after.md` に在る。原因は `tasks.md` の `## Implementation Notes` の最後の項に書いた。今あるテストが、SHIORI のスレッドへ後から届く `OnShellChanged` を待たずに数えている。この spec の直しとは関係が無い。これはコードを読んだ結果で、再現はしていない。コードは直していない。

## 整形と警告

- `cargo fmt --all -- --check`: 出力なし、終了コード 0。
- `cargo clippy -p <クレート> --all-targets --message-format=short`: `areka-runtime`・`areka-session`・`areka`・`areka-input`・`areka-emo-text` の 5 つとも終了コード 0。

警告は元からたくさん在る。この枝が触った 15 ファイルを指す警告は次の 3 つだけである。3 つとも、`git blame` で見た指す行と、`git diff -U0` で見た変えた行が重ならない。新しい警告は無い。元のコミットを取り出してのビルドはしていない。

| 警告の行 | 内容 | この枝が変えた行 |
|---|---|---|
| `areka-emo-text/src/actor_test_support.rs:241` | `chunks_exact` | 90〜101 |
| `areka-session/src/ghost_session.rs:167` | very complex type | 799〜802 |
| `areka/src/mcp/dump_surface_gpu_test_support.rs:265` | needless borrow | 41・58・102 |

## 差分の確かめ

`git diff c2eb114ce..HEAD -- crates` は 15 ファイル、298 行の追加、8 行の削除である。

### 期待する値・テストの削除

`git diff c2eb114ce..HEAD -- crates | grep -E '^-[^-]'` で、消した 8 行を全部見た。`use` の行が 5 つ、`Scene` の欄 `talk`（前へ移した）が 1 つ、送信端の束縛 `_sink, _join` を名前のある変数にした行が 1 つ、`drop(text_pump)`（`finish_ui_task` に替えた）が 1 つである。`assert`・`#[test]`・`fn` を消した行は 0 である。今あるテストの期待する値は変わっていない。削除したテストも無い。

### `#[ignore]`・装置の許可・ソフトウェア描画

| 数えた物 | `c2eb114ce` | `HEAD` |
|---|---|---|
| `#[ignore` を含む行 | 175 | 175 |
| `#[test]` の行 | 25,342 | 25,346 |

- 数え方は `git grep -h '#\[ignore' <コミット> -- crates | wc -l` と `git grep -hE '^\s*#\[test\]' <コミット> -- crates | wc -l` である。増えた 4 本は、`spine_wait_tests.rs` の 2 本、`gpu_release_tests.rs` の 1 本、`ghost_session_switch_gpu_release_tests.rs` の 1 本である。
- 装置の許可の数は `spine_wait.rs` の `GpuSlots::new(4)` で決まる。このファイルは差分に無い。差分で `GpuPermit` を含む行の変更は、`use` の行に `PumpOnDrop` を足した物だけで、許可を取る呼び出しは増減していない。
- 差分の追加行と削除行に、`WARP`・`DRIVER_TYPE`・`D2D1_RENDER_TARGET_TYPE_SOFTWARE` は無い。

### 本番のコードを変えていないこと

`Cargo.toml` と `Cargo.lock` は差分に無い。

| ファイル | 本番のビルドに入らない理由 |
|---|---|
| `areka-emo-text/src/actor_choice_marker_tests.rs` | `actor_present.rs` が `#[cfg(test)]` で読む |
| `areka-emo-text/src/actor_lookahead_tests.rs` | `actor.rs` が `#[cfg(test)]` で読む |
| `areka-emo-text/src/actor_test_support.rs` | `actor.rs` が `#[cfg(test)]` で読む |
| `areka-input/src/balloon_choice_settle_tests.rs` | `balloon.rs` が `#[cfg(test)]` で読む |
| `areka-input/src/link_press_balloon_tests.rs` | `link_press.rs` が `#[cfg(test)]` で読む |
| `areka-runtime/src/same_script_test_support.rs` | `lib.rs` が `#[cfg(test)]` で読む |
| `areka-runtime/src/spine.rs` | `lib.rs` が `#[cfg(any(test, feature = "test-support"))]` で読む |
| `areka-runtime/src/spine_wait_tests.rs` | `spine.rs` が `#[cfg(test)]` で読む |
| `areka-session/src/ghost_session.rs` | 足した 4 行は `#[cfg(test)]` の付いた `mod` の宣言だけ |
| `areka-session/src/ghost_session_switch_gpu_release_tests.rs` | 上の `#[cfg(test)]` の `mod` |
| `areka-session/src/shell_balloon_switch_session_lap_test_support.rs` | `ghost_session.rs` が `#[cfg(any(test, feature = "test-support"))]` で読む |
| `areka-session/src/spine_harness_test_support.rs` | `lib.rs` が `#[cfg(any(test, feature = "test-support"))]` で読む |
| `areka-session/src/spine_tests/gpu_release_tests.rs` | `spine_tests` の子 |
| `areka-session/src/spine_tests/mod.rs` | `lib.rs` が `#[cfg(test)]` で読む |
| `areka/src/mcp/dump_surface_gpu_test_support.rs` | `dump_surface.rs` が `#[cfg(all(test, target_pointer_width = "64"))]` で読む |

`test-support` の機能が本番に付かないことも確かめた。`cargo tree -p areka -e normal,features --target x86_64-pc-windows-msvc` の出力に、`test-support` を含む行は 0 である。

## 走らせていない物

全体テストは走らせていない（`/kiro-complete` で 1 回走らせる）。
