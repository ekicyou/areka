# Brief: balloon-offset-rescale-fix

> 起票: 2026-12-23 棚卸60で `balloon-dpi-switch-redraw` の件 2 を切り出した。件 1 は 2 枚のモニタの実機で見分けないと要件が決まらないが、こちらはコードから原因が分かっていて、実機を待たずに進められるため。

## Problem

台本（`\![set,balloonoffset]`・`\![set,balloonalign]`）が置いたバルーンを利用者がドラッグした後、拡大率の違うモニタへ移すと、キャラクターからの位置が余分にずれる。例: 拡大率 100% でキャラクター幅 400・バルーン幅 300、左に接する標準の −300 を利用者が −290 にずらし、150% へ移すと、−435 になるはずが −585 になる（コードを読んで当てた数・実機では未確認）。

## Current State

- 拡大率の相（`crates/areka-runtime/src/frame/rescale.rs`）が、キャラクターの窓でずれ全体に比を掛ける（−290 → −435）。その後、バルーンの窓の大きさの変わりで `reanchor_after_balloon_resize`（`crates/areka-placement/src/script_balloon.rs`）が、標準の差（−150）をもう一度足す。
- 利用者が動かしていないバルーンは標準で据え直すので起きない。バルーンを先に処理すると −440 になり、結果が窓の順でも変わる。
- 見えていないバルーンの大きさが後から着く道（`crates/areka-runtime/src/frame/scale_text.rs` の `reconcile_reported_sizes`）も同じ関数を呼ぶ。
- 今のテスト（`crates/areka-runtime/src/frame_dpi_balloon_script_tests.rs`）はバルーンの拡大率だけを変えるので、捕まえない。

## Desired Outcome

1. 上の例で −435 になる。キャラクターとバルーンのどちらの窓を先に処理しても、同じ値になる。
2. シェルとバルーンの窓が別のフレームで拡大率の待ちを抜ける場合と、バルーンだけが別のモニタに居る場合でも、標準の位置とずらした量が正しい比で変わる。
3. 利用者が動かしていないバルーンと、台本が置いていないバルーンの位置は今と変わらない。

## Approach

ずれを「標準の位置」と「利用者がずらした量」に分けて扱う。標準は新しい寸法から出し直し、ずらした量にだけ比を掛ける。どちらを控えに持つかは設計で決める。

## Scope

- **In**: 台本が置いて利用者がずらしたバルーンの、拡大率が変わったときの位置。上の 2 つの道と、窓の順の組み合わせの決定論テスト。
- **Out**: 移した後にバルーンの枠が見えない件（`balloon-dpi-switch-redraw`）・拡大率の切替の跳ね（`dpi-transition-two-tick-bounce`）・表示倍率の設定。

## Boundary Candidates

- ずれの持ち方（`areka-placement`）／拡大率の相からの呼び方（`areka-runtime`）。

## Out of Boundary

- 位置の記憶のファイルの形。

## Upstream / Downstream

- **Upstream**: なし（✅ `shell-balloon-scale-setting` は着地した）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `balloon-dpi-switch-redraw`・`balloon-directional-offset-keys`（`script_balloon.rs` の周り）。

## Constraints

- 位置と寸法を書く回数の約束（キャラクター 1 回・バルーン 1 回まで）を増やさない。
- 実機の確かめは拡大率の違う 2 枚のモニタが要る＝実装の最後のタスクにする。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- **触るファイル**: `crates/areka-placement/src/script_balloon.rs`・`crates/areka-runtime/src/frame/{rescale, scale_text}.rs`・テスト `frame_dpi_balloon_script_tests.rs`・`script_balloon_apply_tests.rs`。
- **規模**: 2〜4 タスク。**先に要るもの**: 無し。
- **優先度の区分**: B（バグ）。**要件定義のモデル**: Opus。
- **議題**: 今の `reanchor_after_balloon_resize` のテストが守る値のうち、変わるものが在るか。
