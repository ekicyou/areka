# Brief: balloon-webp-names

> 2026-10-10 `/kiro-discovery`（開発者「デフォルトバルーンを作ってほしい」「画像ファイルなどは現代的なフォーマットにする」「online0.png などのアニメは動画 webp などで実現する」）で起票した。自前の既定バルーン（`default-balloon-selfmade`）が絵を WebP で持てるようにする、エンジンの側の小さい前提。roadmap「自前の既定バルーンと検体『どっとさくら』」節。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

バルーンの絵は、名前が `.png` で終わるものしか拾われない。WebP で作った絵を置くには、中身が WebP なのに名前を `.png` にするしかない（中身は署名で見分けるので動くが、名前が嘘になる）。

そのうえ、動かない WebP は Windows の読み手（WIC）に任せているので、Windows に WebP の拡張が入っていない機械では読めない。既定バルーンのように「どの機械でも必ず出る」ことが要る絵には使えない。

## Current State

- バルーンの面として拾うのは `{接頭辞}{数字}.png` だけ。接頭辞は `balloons`・`balloonk`・`balloonp{n}def` の 3 つ（`crates/areka-emo-present/src/balloon.rs` の系列の表 `BALLOON_FAMILY` と、名前から面の番号を取り出す `face_digits_of`・拡張子の定数 `FRAME_SUFFIX`）。面別の設定は `{接頭辞}{数字}s.txt`。
- 絵の中身は拡張子でなく署名で見分ける（`crates/areka-emo-atlas/src/decode/sniff.rs`）。動く APNG と動く WebP（コマ 2 枚以上）は `image` クレートで読み、動かない絵は WIC で読む。動く GIF は読まない（2026-10-04 の裁定）。
- `image` の WebP の読み手 `image-webp` はすでに依存に在る（動く WebP のため・`tech.md`）。動かない WebP を読むのに新しい依存は要らない。
- 動く絵をバルーンの面にした検体と、本物の読み手から合成までを通すテストは在る（`crates/areka-emo-compose/tests/fixtures/animated-playback/balloon`・`film_playback_e2e_tests.rs`）。どちらも名前は `.png` のまま中身を APNG・WebP にしている。
- 印の絵（`arrow*`・`online*`・`sstp`）はまだ読んでいない（`balloon-markers` が作る）。

## Desired Outcome

- バルーンのフォルダに `balloons0.webp`・`balloonk0.webp` の名前で置いた絵が、`.png` の名前の絵と同じに面として出る。動く WebP なら今と同じに動く。
- 動かない WebP が、Windows の拡張の有無に関わらず読める。
- 同じ面に `.png` と `.webp` の両方が在るときにどちらを採るかが決まっていて、テストで固定されている。
- 後から印の絵を読む `balloon-markers` が、同じ「名前から絵のファイルを探す」1 か所を通るだけで `.webp` の印も拾える。

## Approach

「名前から絵のファイルを探す」所を 1 か所にまとめ、受け付ける拡張子を `.png` と `.webp` の 2 つにする。動かない WebP は、動く WebP と同じ `image` の腕で読む（WIC に回さない）。拡張子を増やすだけで、絵の中身の見分け（署名）は今のまま。

## 議題（要件の段で決める）

1. **`.png` と `.webp` の両方が在るときの勝ち負け**。ukadoc に決まりは無い（areka の拡張）。案: `.png` を先に採る（SSP と両方で使えるバルーンが、SSP と同じ絵で出る）。
2. **拡張子はこの 2 つで止めるか**。`.apng` や AVIF は足さない案を推す（動く絵は APNG と WebP の 2 形式だけ、の裁定の範囲に収める）。
3. **動かない WebP を `image` で読む範囲**。バルーンだけでなく、シェルの `.png` の名前に WebP を入れた絵も同じ腕を通るので、読み手を替えるとシェルにも効く。色の扱い（α の掛け方）が WIC の腕と同じになることをテストで見る。
4. **シェルの絵の名前**（`surface0.webp`・element定義のファイル名）は範囲に入れない案を推す。element定義は名前を拡張子つきで書くので今でも `.webp` を名指せるかを確かめ、足りない所だけを記録して、要望が出てから起票する。
5. **SSP で読めないバルーンになること**の伝え方。`.webp` の名前の絵だけのバルーンは SSP では出ない。areka の説明書（`dist/README.txt`）と互換の記録（`doc/COMPAT_ARCHITECTURE.md`）に 1 行ずつ書く。

## Scope

- **In**: バルーンの面の絵の名前に `.webp` を受けること／名前から絵のファイルを探す所の一本化／動かない WebP を `image` で読むこと／`.png` と `.webp` の勝ち負けの決まりとテスト／`.webp` の名前の面（動かない・動く）の検体とテスト／互換の記録と説明書の 1 行ずつ／網羅台帳の備考（areka の拡張）。
- **Out**: 印の絵を読むこと・出すこと（`balloon-markers`）／シェルの絵の名前（議題 4）／動く GIF・AVIF・JPEG XL／`.pna`（使わない決まりのまま）／バルーンの descript の鍵を足すこと／既定バルーンの絵そのもの（`default-balloon-selfmade`）。

## Boundary Candidates

- 名前の解決（`crates/areka-emo-present/src/balloon.rs` の系列と拡張子）。
- 動かない WebP の読み手の振り分け（`crates/areka-emo-atlas/src/decode/`）。
- 検体とテスト・文書。

## Out of Boundary

- `crates/areka-parsers/src/balloon/`（descript の読み手）。鍵は足さない。
- 合成器と文字の層。絵の読み口より先は今のまま。
- 動く絵の上限（コマ数・画素数）。変えない。

## Upstream / Downstream

- **Upstream**: なし（今すぐ着手できる）。完了 `areka-P0-animated-image-decode`・`areka-P0-animated-image-playback` の上に乗る。
- **Downstream**: `default-balloon-selfmade`（面の絵を `.webp` の名前で持つ）。`balloon-markers`（印の絵を同じ探し方で拾う）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `balloon-markers`（同じ系列の表 `SeriesFamily` に装飾の系列の行を足す＝同じファイルを触るので同時に走らせない・こちらを先に置く）。`balloon-canon-residue`（面の偶奇・`defaultsurface`＝系列解決の続き・同じファイル）。`animated-image-import`（シェルの読み手の側・重ならない見込み）。`config-parse-diagnostics`（読み手の診断・重ならない見込み）。

## Constraints

- 新しい依存を足さない（`image-webp` は在る）。
- `.png` の名前だけのバルーン（今の検体の全部）の見え方を 1 画素も変えない。
- 動く GIF に対応しない裁定（2026-10-04）と、α 付きの絵を正しく使う原則・`.pna` を使わない決まりを動かさない。
- 規模の見立ては S（4〜7 タスク）。

## 2026-12-03 棚卸㊼の再測定（main `75c968c7`）
- 前提の変化: 10-18 に v0.1.0 から外れた後、PR#533 で v0.2.0 へ入った。`default-balloon-selfmade` は面と動かない印を α 付きの PNG で持ち、オンラインの印だけを 1 枚の動く WebP `online0.webp` にして着地した＝この spec は向こうの働きの前提ではなく、`online0.webp` を拾うのはこの spec と `balloon-markers` の後。`balloon-scroll-arrows` が印の族の表 `crates/areka-emo-present/src/balloon_marker.rs` を作り、矢印・クリック待ちの絵を読むようになった（本文の「印の絵はまだ読んでいない」は古い）。`animated-image-import` が絵の見分け `decode/sniff.rs`（動く GIF の見分け）と振り分け `decode.rs` を触った。拡張子の定数 `FRAME_SUFFIX`（`balloon.rs` 37 行・`.png`）・系列の表 `BALLOON_FAMILY`（97 行）・`face_digits_of`（239 行）は在り、`.webp` の名前はまだ拾わない。
- 触るファイル: `crates/areka-emo-present/src/balloon.rs`（867 行）・`balloon_marker.rs`（399）・`shell_target.rs`（下の穴しだい）・振り分け `crates/areka-emo-atlas/src/decode.rs`（612）と `decode/image_arm.rs`（172）・`decode/sniff.rs`（200）・兄弟のテスト・`.webp` の名前の検体（新しいファイル）・`dist/README.txt` と `doc/COMPAT_ARCHITECTURE.md` §8 の 1 行ずつ・台帳の備考。
- 規模: 4〜7 タスク（変わらず）。
- 先に要るもの: 無し。v0.2.0 の未完了とのファイルの重なりは `windows-rs-migration`（全部・WIC の腕 `wic_arm.rs` を含む）だけ。`element-clipping-option`（emo-atlas の `manifest.rs`・`lib.rs`・`table.rs`、emo-present の `draw_nodes.rs`・`gpu_atlas.rs`）・`bottom-row-text-clip` とは 0。依存の席は使わない（`image` の機能 `webp` は在る）。emo-text の席は使わない。後ろで版の外の `balloon-markers`・`balloon-canon-residue`（`balloon.rs`）が待つ。
- 優先度の区分: A（開発者「画像ファイルなどは現代的なフォーマットにする」）。
- 要件定義のモデル: Opus（10-15 の基準に当たる所が無い）。
- 分割の案: 無し。
- 見つけた穴・古くなった記述: 名前の判定 `face_digits_of` はバルーンの面だけでなく、印（`balloon_marker.rs` 90 行）とシェルの面（`shell_target.rs` 90 行・接頭辞 `surface`）も使う＝`FRAME_SUFFIX` に `.webp` を足すだけだとシェルの `surface0.webp` も拾う。議題 4（シェルの名前は範囲の外）を守るなら拡張子を呼び手ごとに渡す形が要る（入れるなら議題 4 を改める）。Current State の行数（`balloon.rs` 701・`decode.rs` 380）と Downstream の `default-balloon-selfmade`（PNG を選んで着地済み）は古い。

## 申し送り（instant-to-interrupt-ticks より）
- **件: film の E2E の 2 本が赤**: `areka-runtime` の `film_playback_e2e_tests::{shell,balloon}_films_play_from_the_real_reader_to_the_composer` が `crates/areka-runtime/src/film_playback_e2e_tests.rs:125`（`alpha_frame`）で落ちる。`alpha.webp` の 2 番のコマの色が、定数 `BLUE_254`・`GREEN_254`（47・48 行の 254）でなく 255（`[0,0,255,255]`・`[0,255,0,255]`）で出る。棚卸㊼で `image-webp` を git の固定（rev `75f81091`）から crates.io の 0.2.5 へ戻した後から（`tools/test-all.ps1` の「x64 workspace tests」の赤はこの 2 本だけ）。見直す論点: 0.2.5 の復号の 255 が正しいのか（検体を作った道具の出す値・ほかの復号器の値と比べる）、テストの期待を 255 へ替えてよいのか、0.2.5 が固定の rev と違う復号をしているならそれを上流の差として扱うか。WebP の復号と試験の `.webp` を触るこの spec に預ける（開発者の判断で instant-to-interrupt-ticks の外の申し送り）。
