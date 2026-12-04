# Requirements Document

## Project Description (Input)
全体テスト（`tools/test-all.ps1` の `x64 workspace tests`）で、`crates/areka-runtime/src/film_playback_e2e_tests.rs` の動く絵の結合テスト 2 本（`shell_films_play_from_the_real_reader_to_the_composer`・`balloon_films_play_from_the_real_reader_to_the_composer`）が main でも毎回同じ値で赤になる。赤の文は「`alpha.webp` の 0 番・2 番のどちらでもない（1 番は出ない）: ([0, 0, 255, 255], [0, 255, 0, 255])」。テストは `alpha.webp` の 2 番のコマ（重ねる指定）の決め手の画素を (2,2) 青 (0,0,254)・(7,7) 緑 (0,254,0) と期待しており、その根拠は検体の README の表の「重ねる指定のコマでは 255 → 254 になる（`image-webp` の重ね算の丸め）」という記述だが、実際には 255 で出る。

困っているのは、spec の完了の手順で全体テストを回す開発者と AI のすべて。触っていないクレートの赤を毎回調べて回し直す手間がかかり、赤のままでは動く WebP の重ねるコマの見え方が本当に変わったのかをこのテストで見張れない。

2026-12-04 の再測定では、赤は合成（`compose-f16-precision`）でなく、`image-webp` を git の固定コミットから crates.io の公開版 0.2.5 へ戻したコミット `d6673bea7` から出ている見込みが高い（未確定）。読み手の兄弟テスト（`image_arm_tests.rs`）は重ねるコマの色に ±1 を許すため、読み手が 254 を返している根拠にはならない。読み手が今 255 を返し、合成は値を変えていない見込み。

変えたいこと: 254 が 255 になった段と理由を突き止め、それが正しい見え方かを決めて記録し、正しければテストの期待と根拠の文書を事実に合わせ、誤りなら製品を直して、2 本を全体テストで緑にする。

## Introduction
本 spec は、動く WebP の重ねる指定のコマの色が結合テストの期待（254）と違う値（255）で出る件の原因を突き止め、どちらが正しい見え方かを決め、テストの期待・根拠の文書・製品のうち誤っている側を直して、全体テストの毎回の赤を消す。直した後も、本物の読み手から合成までの道で `alpha.webp` の 0 番と 2 番を見分けられること（テストの本質）を保ち、将来の版上げで色が変わったときには赤で知らせる見張りとして働き続けることを求める。

> **要件の討議で決めたこと（2026-12-04）**: 255 が正しい見え方で、直すのはテストの期待と根拠の文書（要件 2.3 の道）。根拠は WebP の仕様（RFC 9649 §2.7.1.1 の重ね合わせの式で `src.A = 255` なら `blend.RGB = src.RGB`）と libwebp の `anim_decode.c`（不透明な画素は重ね算に通さない）で、254 は `d6673bea7` の前に取り込んでいた `image-webp` の固定コミット `75f8109` の近似の誤差（`research.md` 2.3〜2.5 節）。製品の側で 254 に合わせる道は、仕様に反し、外のクレートを手直ししない決まりと CPU で画素を作り直さない決まりにも反するので採らない。

## Boundary Context
- **In scope**: 255 になった段と時点の特定と記録・正しい見え方の判断と記録・結合テスト 2 本の期待の値・検体の README の表と説明文（1 番・2 番の行と「丸め」の文）・読み手の兄弟テスト（`image_arm_tests.rs`）の色の許し（`alpha.webp` と `basic.apng` の重ねるコマの ±1）と「±1 を許す（重ね算の丸め）」の言い方。
- **Out of scope**: ほかの揺れるテスト（`areka-test-parallel-flakes`・`wintf-gpu-test-load-flakes`・`areka-test-wait-wording`）。動く WebP の読み手の作り替え。動く絵の検体そのもの（作り手の出力のバイト列）。外のクレート（`image-webp`・`image`）の手直し・フォーク・`[patch]`。依存の追加・版の変更（`Cargo.lock` を変えない）。
- **Adjacent expectations**: 合成（完了 `compose-f16-precision`）と描画は GPU で画素を作る前提のまま変えない。同じウェーブの他の spec（`seriko-stage-face-first-cue`・`clip-bake-warn-append-heading`・v0.2.0 の 2 本）のファイルに触らない。

## Requirements

### Requirement 1: 255 になった段と時点の特定
**Objective:** As a 全体テストの赤を読む開発者, I want 254 が 255 になった段と時点を事実で突き止めたい, so that 見込みでなく測った値で直し方を決められる

#### Acceptance Criteria
1. When 原因を調べるとき, the 調査 shall `alpha.webp` の 1 番・2 番のコマの決め手の画素（README の表の画素）を、読み手が返すコマと合成の後の絵の 2 か所で、色の許しなし（完全一致）で読んで記録する。
2. When 原因を調べるとき, the 調査 shall `d6673bea7` の前（git の固定コミット `75f8109`）と後（crates.io の公開版 0.2.5）の `image-webp` の重ね算を、ソースの差分と計算（同じ画素の入力で出る値）で比べ、値が変わった時点を記録する。後の値は要件 1.1 の実測で確かめる。
3. If 値が変わった時点が `d6673bea7` でないと分かったとき, the 調査 shall 実際に変わった時点と段を突き止めて記録し、brief の見込みが外れたことを明記する。
4. The 調査 shall 時点を確かめるために取り込み先や依存（`Cargo.toml`・`Cargo.lock`）を一時的にでも戻さない。
5. The 調査 shall 255 になった段（読み手か、合成か、その間の変換か）と理由を、`research.md` に根拠つき（読んだ値・比べたコミットとソースの箇所・計算）で残す。

### Requirement 2: 正しい見え方の判断
**Objective:** As a areka の開発者, I want 重ねる指定のコマの不透明な画素がどの色で出るのが正しいかを正典に照らして決めたい, so that テストと製品のどちらを直すかを根拠をもって選べる

#### Acceptance Criteria
1. The 判断 shall 元の色が 255 で α が 255 の不透明な画素を重ねたコマの正しい色を、WebP のファイル形式の仕様（重ね合わせの式）に照らして決め、引用した根拠とともに spec の記録に残す。
2. The 判断 shall 外の実装（SSP・ほかのデコーダ）の振る舞いを、ファイル形式の仕様に反しない範囲でだけ判断の材料にする。
3. When 255 が正しい見え方と決まったとき, the spec shall 要件 3 の道（テストの期待と根拠の文書を事実に合わせる）を採る。
4. If 254 が正しい見え方（255 が誤り）と決まったとき, the spec shall 外のクレートを手直しせず、CPU で画素を作り直さずに製品の見え方を直す道を示し、その道が無ければ実装に入らずに要件の討議へ戻す。
5. The spec shall どちらの道を採ったかと理由を、`research.md` に残す。

### Requirement 3: テストの期待と根拠の文書を事実に合わせる
**Objective:** As a 全体テストを回す開発者と AI, I want 結合テストの期待と根拠の README が測った事実と一致していてほしい, so that 赤が出たときは本当に見え方が変わったときだけになる

#### Acceptance Criteria
1. If 要件 2.3 の道を採ったとき, the 動く絵の結合テスト（シェル・バルーンの 2 本） shall `alpha.webp` の 2 番のコマを、要件 1 で測った合成の後の決め手の画素の値で見分ける。
2. The 動く絵の結合テスト shall 今と同じく 0 番と 2 番を見分け、1 番（待ち時間 0）のコマが出ないことを判定し続ける。
3. The 動く絵の結合テスト shall 決め手の画素を色の許しを足さずに完全一致で判定し続ける（許しを広げて赤を消さない）。
4. The 検体の README（`areka-emo-atlas` の `testdata/animated/README.md`） shall `alpha.webp` の 1 番・2 番の決め手の画素の値と、重ねる指定のコマの色についての説明を、要件 1 で測った値と要件 2 の判断に一致させ、今の値とその根拠（WebP の重ね合わせの式どおり不透明な画素は元の色のまま）だけを書き、前の値（254）や版の違いの経緯は書かない。
5. The 結合テストの定数の名前と説明 shall 測った値と食い違う語（「254」「丸め」）を含まない。
6. The 読み手の兄弟テスト（`image_arm_tests.rs`） shall `alpha.webp` と `basic.apng` の重ねる指定のコマの決め手の画素を、色の許しなし（完全一致）で判定し、許しのためだけにある引数と「±1 を許す（重ね算の丸め）」の説明を残さない。
7. If `basic.apng` の重ねる指定のコマの決め手の画素が完全一致で通らないと実測で分かったとき, the 読み手の兄弟テスト shall その画素に限って許しを残し、その許しの本当の理由を説明に書く。

### Requirement 4: 全体テストで緑になり、見張りとして働き続ける
**Objective:** As a spec の完了の手順を回す開発者と AI, I want 2 本が全体テストで緑になり、将来の色の変化は赤で知らせてほしい, so that 触っていないクレートの赤を調べる手間が消え、見え方の変化も見逃さない

#### Acceptance Criteria
1. When 全体テスト（`tools/test-all.ps1` の `x64 workspace tests`）を回したとき, the 動く絵の結合テスト 2 本 shall 緑になる。
2. When 直しの前に 2 本を単独で回したとき, the spec shall 今の赤（赤の文と実際の画素の値）を直す前の赤として `research.md` に記録する。
3. If 将来の依存の版上げなどで `alpha.webp` の重ねる指定のコマの決め手の画素が測った値から変わったとき, the 動く絵の結合テスト shall 赤になり、赤の文に実際の画素の値を示す。
4. While 要件 2.3 の道を採っているあいだ, the spec shall 製品のコード・依存（`Cargo.lock`）・検体のバイト列を変えない。
5. The spec shall 動く WebP の読み手・合成・描画の既存のテストを赤にしない（`areka-emo-atlas`・`areka-emo-compose`・`areka-runtime` のテストが緑のまま）。
