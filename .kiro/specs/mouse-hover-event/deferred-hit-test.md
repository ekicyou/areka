# 止まったカーソルの毎 tick の当たり判定を省く直し（見送り）

基にしたコミット: 911963323。差分は同じフォルダの `deferred-hit-test.patch`（`crates/areka-input/src/` の `lib.rs`・`throttle.rs`・`char_pointer_tests.rs`・リポジトリの根で `git apply` で当たる）。

## 中身

- カーソルがキャラ窓の上で止まっていても、`dispatch_pointer_events` は毎 tick `OnPointerMoved` を配る。そのたびに `on_char_pointer_moved` が `hit_region_client` を解くが、位置が変わっていないので間引き（`plan_mouse_move`）が結果を捨てる。
- 直し: `MouseMoveThrottle::seen_at(pos)` を足し、その scope の間引きが同じ位置を見ていれば、解く前に false を返す。返り値も間引きの状態も送出も前の道と同じになる。`plan_mouse_move` の `moved` も同じ `seen_at` で書く。
- テスト（`char_pointer_tests.rs`）:
  - `a_resting_cursor_is_resolved_once`: 3 tick で解決 1 回、Move 1 件。
  - `skipping_a_resting_cursor_sends_what_the_throttle_alone_would`: 止まりと動きを混ぜ、呼ぶたびに当たりが変わる偽の判定で、動いた 4 回だけ解くこと、送る列が間引きの規則どおりであることを確かめる。

## 確かめ

- `cargo test -p areka-input`: 316 本緑。
- 変異: 判定の前の返しを無効にすると、2 本とも赤になる。
- `perf-review`: APPROVED（7 つの検査すべて PASS）。

## 根拠（周 3）

- 4 本の走りすべてで、カーソルがキャラ窓の不透明部 client (462,1084)・k=2 に載っていた。止まった点は Head・Bust の外なので `region=None`。
- `[hit_region_client]` の DEBUG 行は各走り 48,467〜50,348 行（毎秒約 120 行）。カーソルを外に置いた走りは 0 行。
- 同じコードの水準は、カーソルあり（周 3 の A）の平均 5.44%、カーソルなし（周 2 の B）の平均 3.75%。ただし印あり（marks-on）の DEBUG 行の費用が大きく混ざる。

## 見送った理由

- A/B はカーソルを (8,8) に置いて走るので、この差を見られない。採るには、A/B の走りでカーソルをキャラ窓の上へ置く選択肢（例 `-CursorAt client:<x>,<y>`）が要る。
- ⑷a の FINAL もカーソルを外に置いて測るので、ゲートの数字は動かない。効くのは、ポインタをゴーストの上に置いたままの実際のアイドルだけ。
