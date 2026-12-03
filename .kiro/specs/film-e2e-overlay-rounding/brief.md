# Brief: film-e2e-overlay-rounding

> 2026-12-03 起票（`balloon-webp-names` の完了の棚卸・最終検証の全体テストで見つけた 1 件・`/kiro-discovery` の Path C）。

- 優先度の区分: B（テストの赤。製品の見え方の誤りかどうかは未確定）。

## Problem

全体テスト（`tools/test-all.ps1` の `x64 workspace tests`）で、`crates/areka-runtime` の動く絵の結合テスト 2 本が毎回赤になる。main でも赤なので、どの spec の完了の手順も、触っていないクレートの赤を調べて回し直すことに時間を使う。赤のままだと、動く WebP の重ねるコマの見え方が本当に変わったのかを、このテストで見張れない。

## Current State

- 赤のテスト: `crates/areka-runtime/src/film_playback_e2e_tests.rs` の `shell_films_play_from_the_real_reader_to_the_composer` と `balloon_films_play_from_the_real_reader_to_the_composer`。どちらも `alpha_frame`（125 行）で落ちる。
- 赤の文: `alpha.webp の 0 番・2 番のどちらでもない（1 番は出ない）: ([0, 0, 255, 255], [0, 255, 0, 255])`。
- テストの期待: `alpha.webp` の 2 番のコマは (2,2) 青 (0,0,254)・(7,7) 緑 (0,254,0)（定数 `BLUE_254`・`GREEN_254`）。根拠は写し元 `crates/areka-emo-atlas/src/testdata/animated/README.md` の表で、「重ねる指定のコマ（1 番・2 番）では、不透明な画素の色が 255 → 254 になる（`image-webp` の重ね算の丸め）」とある。
- 実際: 合成の後の画素が (0,0,255)・(0,255,0) で出る。単独で回しても（`cargo test -p areka-runtime --lib film_playback_e2e`）毎回同じ値で、揺れではない。
- main の `85f5cd9c8`（`balloon-webp-names` の分かれ目）でも同じ値で赤。`balloon-webp-names` は `areka-runtime` も期待の値も読み手の動く絵の道も変えていない。
- 変わった時点は調べていない。合成の色空間を選べるようにし f16 で途中を丸めないようにした `compose-f16-precision`（PR#532）の着地の後に変わった見込みが高い（未確定）。
- `crates/areka-emo-atlas` の動く絵の読みのテスト（`image_arm_tests.rs`・`samples_e2e_tests.rs`）は 254 の値で緑のまま＝読み手が返すコマの画素は 254 で、合成の段で 255 になっている見込み。

## Desired Outcome

- 254 が 255 になる段と理由を突き止め、それが正しい見え方かどうかを決める。
- 正しいなら、テストの期待と、その根拠の README の表の言い方を合成の後の値に合わせる。誤りなら、合成（または色空間の変換）を直す。どちらだったかを記録する。
- 2 本が全体テストで緑になる。

## Approach

1. 2 番のコマの画素を、読み手の答え（254）・焼いた頁・合成の後の 3 か所で読み、255 になる段を突き止める。`compose-f16-precision` の前後のコミットで同じテストを回して、変わった時点を確かめる。
2. 変わった理由が「途中を丸めない」ことによる正しい値なら、期待を直す。丸めの扱いが要件と違うなら製品を直す。直す前に赤になる決定論のテストを 1 本添える。
3. どちらを採るかは要件の討議で決める（直し方が 2 通りあり、裁定が要る）。

## Scope

- **In**: 2 本の赤の原因の特定と、テストの期待か製品のどちらかの直し。根拠の README の表の言い方。
- **Out**: ほかの揺れるテスト（`areka-test-parallel-flakes`・`wintf-gpu-test-load-flakes`・`areka-test-wait-wording`）。動く WebP の読み手（`image_arm`）の作り替え。

## Boundary Candidates

- 合成の色空間と丸め（`areka-emo-compose` の合成の段・`compose-f16-precision` の持ち物だったもの）。
- 結合テストの期待の値（`crates/areka-runtime/src/film_playback_e2e_tests.rs`）と、その根拠の検体の README。

## Out of Boundary

- 動く絵の読み手が返すコマの画素（`areka-emo-atlas`・254 のまま緑）。
- 動く絵の検体そのもの（作り手 `gen_animated_samples.rs` の出力）。

## Upstream / Downstream

- **Upstream**: ✅ `compose-f16-precision`（合成の色空間）・✅ `areka-P0-animated-image-playback`（テストと検体）。
- **Downstream**: 全体テストの赤を読み分ける完了の手順のすべて。

## Existing Spec Touchpoints

- **Extends**: なし（完了済みの spec の持ち物の後始末）。
- **Adjacent**: `areka-test-parallel-flakes`・`wintf-gpu-test-load-flakes`（別の赤・同じウェーブに置いてよい＝触るファイルが重ならない）。

## Constraints

- 描画の画素は GPU（D2D）で作る前提を崩さない。CPU で画素を作り直して期待に合わせる案は採らない。
- 期待の値を直す場合も、テストの本質（読み手から合成までの道で 0 番と 2 番が見分けられること）を外さない。
