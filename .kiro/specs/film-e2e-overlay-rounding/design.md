# 設計: film-e2e-overlay-rounding

## Overview

**Purpose**: 動く WebP の重ねる指定のコマの不透明な画素が 255 で出る事実に、結合テストの期待・検体の README・読み手の兄弟テストを合わせ、全体テストの毎回の赤（`shell_films_play_from_the_real_reader_to_the_composer`・`balloon_films_play_from_the_real_reader_to_the_composer`）を消す。

**Users**: spec の完了の手順で全体テスト（`tools/test-all.ps1`）を回す開発者と AI。触っていないクレートの赤を調べ直す手間が消え、重ねるコマの見え方の変化は完全一致の判定で赤として知らされる。

**Impact**: 製品のコード・依存（`Cargo.lock`）・検体のバイト列は変えない。変えるのはテスト 2 ファイルと README 1 ファイルだけ。正しい見え方は 255（WebP の仕様 RFC 9649 §2.7.1.1 の重ね合わせの式で `src.A = 255` なら `blend.RGB = src.RGB`・libwebp の `anim_decode.c` も不透明な画素を重ね算に通さない）と要件の討議で確定済みで、本設計はその道（要件 2.3 → 要件 3）の形を決める。

### Goals
- 結合テスト 2 本が `alpha.webp` の 2 番のコマを (2,2) 青 (0,0,255,255)・(7,7) 緑 (0,255,0,255) の完全一致で見分け、全体テストで緑になる。
- 読み手の兄弟テスト（`image_arm_tests.rs`）から色の許し（`tol`）を仕組みごと外し、全部の決め手の画素を完全一致で見張る。
- 検体の README の `alpha.webp` の表と説明文を、今の値（255）と式の根拠だけで書き直す。
- 測った値・判断の根拠・直す前の赤を `research.md` に残す。

### Non-Goals
- `d6673bea7` の前（固定コミット `75f8109`）を実際に組んで回すこと（要件の討議で「回さない・ソースの差分と計算を根拠にする」と確定）。
- 製品の側で 254 に合わせること（仕様に反する・外のクレートを手直ししない決まりと CPU で画素を作り直さない決まりに反する）。
- 半透明な画素の重ね算の値（公開版 0.2.5 の `scale + 1` で変わった所）の見張り。今の検体の決め手の画素には半透明な重ねが無い。
- 依存の版を変えるときに `areka-runtime` の結合テストも回す決まりの追加（`/update` スキルの手順の話）。
- 他の揺れるテスト（`areka-test-parallel-flakes`・`wintf-gpu-test-load-flakes`・`areka-test-wait-wording`）。

## Boundary Commitments

### This Spec Owns
- `crates/areka-runtime/src/film_playback_e2e_tests.rs` の `alpha.webp` 2 番のコマの期待の値・その定数・`//!` の説明の該当行。
- `crates/areka-emo-atlas/src/decode/image_arm_tests.rs` の `assert_px` の形（色の許しの引数を外す）と、その呼び出し全部・`//!` の「±1 を許す」の文。
- `crates/areka-emo-atlas/src/testdata/animated/README.md` の `alpha.webp` の節の 1 番・2 番の行の色の値と、重ねる指定のコマの色の説明文（133 行目）、`basic.apng` の節の 66 行目「APNG の重ねるコマでは色のずれは出ない…」の文（消す）。
- `.kiro/specs/film-e2e-overlay-rounding/research.md` の測定の記録（直す前の赤・読み手と合成の後の完全一致の値・判断の根拠）。

### Out of Boundary
- 製品のコード（`areka-emo-atlas` の読み手 `image_arm`・`areka-emo-compose` の合成・`areka-emo-present` の描画）。
- `Cargo.toml`・`Cargo.lock`（一時的な戻しも含めて触らない）。
- 検体のバイト列（`testdata/animated/*`・`areka-emo-compose/tests/fixtures/animated-playback/*`）と作り手 `gen_animated_samples.rs`。
- `areka-emo-compose/tests/fixtures/animated-playback/README.md`（254 も「丸め」も書いていない）。
- README の `alpha.webp` の節のうち色の値と 133 行目以外の記述（例: 1 番の行の「公開版 0.2.4 ではここに赤が残る」は前のコマの消し方の話で、太字の画素が何を見張っているかの理由なので残す）。
- 外のクレート（`image-webp`・`image`）の手直し・フォーク・`[patch]`。

### Allowed Dependencies
- 今の `image` 0.25.10・`image-webp` 0.2.5（`Cargo.lock` のまま）が返す値。
- 既存のテストの道具（`film_playback_e2e_tests.rs` の `rgba`・`alpha_frame`・`two_color_frame`、`image_arm_tests.rs` の `rgba`・`frames`・`sample`）。新しい道具・依存は足さない。

### Revalidation Triggers
- `image-webp`・`image` の版上げで重ねる指定のコマの不透明な画素の値が変わったとき（結合テスト 2 本と兄弟テストが赤になる＝意図した見張り）。
- 合成（`areka-emo-compose`）の色空間・丸めの変更で、不透明な画素が 255 のまま通らなくなったとき（結合テスト 2 本が赤になる）。
- 検体 `alpha.webp`・`basic.apng` のバイト列を作り直したとき（README の表と期待を測り直す）。

## Architecture

### Existing Architecture Analysis
- 値の流れは「検体のバイト列 → 読み手（`image_arm`・`image` 経由で `image-webp`）→ 焼いた頁 → 合成（GPU）→ 画面の外の絵」。重ねる指定のコマの不透明な画素は読み手の段で 255 になり、合成は値を変えない（`research.md` 2.3・2.4 節）。
- 見張りは 2 段: 読み手の段を `image_arm_tests.rs` が、合成の後を `film_playback_e2e_tests.rs` が見る。どちらも README の表が正本。
- 本 spec は流れを変えず、見張りの期待と正本の文を事実に合わせるだけ。

```mermaid
graph LR
    Sample[alpha webp bytes] --> Reader[image arm reader]
    Reader --> Compose[GPU composer]
    Compose --> Pic[offscreen picture]
    Readme[testdata README table] -.-> ArmTests[image arm tests]
    Readme -.-> E2E[film playback e2e tests]
    Reader --> ArmTests
    Pic --> E2E
```

**Architecture Integration**:
- Selected pattern: 既存のテストの期待の直し（新しい部品なし）。
- Existing patterns preserved: `alpha_frame` の完全一致の match・1 番は出ないの判定・`rgba` の半透明を許さない検査・README の表を正本とする形。
- Steering compliance: GPU で画素を作る前提を変えない（`tech.md` Testing）。テストの本質（0 番と 2 番を見分ける）を外さない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Test | `cargo test`（Rust 2024・既存） | 期待の値の判定 | 新しい依存なし |
| Decoder（読むだけ） | `image` 0.25.10・`image-webp` 0.2.5 | 不透明な画素を元の色で返す | 版は変えない |

## File Structure Plan

### Modified Files
- `crates/areka-runtime/src/film_playback_e2e_tests.rs` — `alpha.webp` 2 番の期待を 255 へ。定数 `BLUE_254`・`GREEN_254` とその `///` を消し、`GREEN` を足して `BLUE` を使い回す。`//!` 6 行目の値を (0,0,255)・(0,255,0) へ。
- `crates/areka-emo-atlas/src/decode/image_arm_tests.rs` — `assert_px` から `tol` を外して完全一致だけにし、48 か所の呼び出しから許しの引数を消す。`//!` 4〜5 行目の「重ねる指定のコマの不透明な画素だけ色 ±1 を許す…」の文を消す。
- `crates/areka-emo-atlas/src/testdata/animated/README.md` — `alpha.webp` の節の 1 番・2 番の行の 254 を 255 へ。133 行目を式の根拠の文へ。`basic.apng` の節の 66 行目の「色のずれは出ない」の文を消す。
- `.kiro/specs/film-e2e-overlay-rounding/research.md` — 直す前の赤と、直した後の緑の記録を足す（実装の段）。

新しいファイルは作らない。

## Requirements Traceability

| Requirement | Summary | Components | Flows |
|-------------|---------|------------|-------|
| 1.1 | 読み手と合成の後で完全一致の値を記録 | ArmTestsExact（±0 で緑＝読み手は 255）・直す前の赤の文（合成の後 255）・ResearchLog | 実装の手順 1・4 |
| 1.2 | `d6673bea7` の前後をソースと計算で比べる | ResearchLog（2.3 節に記録済み・後は 1.1 の実測で確かめる） | — |
| 1.3 | 時点が違ったとき | ResearchLog（`d6673bea7` で合っていると記録済み・該当しない） | — |
| 1.4 | 依存を一時的にも戻さない | 実装の手順全体（`Cargo.toml`・`Cargo.lock` に触らない） | — |
| 1.5 | 段と理由を根拠つきで残す | ResearchLog | 実装の手順 4 |
| 2.1 | 仕様の式で正しい色を決め引用を残す | ResearchLog（2.5 節）・Overview | — |
| 2.2 | 外の実装は仕様に反しない範囲でだけ材料にする | ResearchLog（libwebp は仕様と一致・SSP は測らない） | — |
| 2.3 | 255 なら要件 3 の道 | 本設計全体 | — |
| 2.4 | 254 なら製品を直す道 | 該当しない（Non-Goals に記録） | — |
| 2.5 | どちらの道かと理由を残す | ResearchLog | — |
| 3.1 | 2 番を合成の後の値で見分ける | E2EExpectation | — |
| 3.2 | 0 番と 2 番を見分け 1 番が出ないことを判定し続ける | E2EExpectation（match の形は変えない） | — |
| 3.3 | 完全一致のまま | E2EExpectation | — |
| 3.4 | README を今の値と式の根拠だけに | ReadmeTable | — |
| 3.5 | 定数の名前・説明から「254」「丸め」を消す | E2EExpectation（`GREEN` を足し `BLUE` を使い回す） | — |
| 3.6 | 兄弟テストを完全一致に・許しの引数と説明を消す | ArmTestsExact | — |
| 3.7 | `basic.apng` が ±0 で通らないときだけ許しを残す | ArmTestsExact（設計の段で ±0 で通ると実測＝該当しない） | — |
| 4.1 | 全体テストで緑 | E2EExpectation・完了の全体テスト | 実装の手順 3 |
| 4.2 | 直す前の赤を記録 | ResearchLog | 実装の手順 1 |
| 4.3 | 将来値が変われば赤で実際の値を示す | E2EExpectation（panic の文が `{other:?}`）・ArmTestsExact（`assert_eq!` が左右の値を出す） | — |
| 4.4 | 製品・`Cargo.lock`・検体を変えない | Boundary Commitments | — |
| 4.5 | 既存のテストを赤にしない | 実装の手順 3（3 クレートを回す） | 実装の手順 3 |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| E2EExpectation | `areka-runtime` のテスト | 合成の後の `alpha.webp` 2 番を 255 の完全一致で見分ける | 3.1, 3.2, 3.3, 3.5, 4.1, 4.3 | 合成の後の絵（P0） | State |
| ArmTestsExact | `areka-emo-atlas` のテスト | 読み手の決め手の画素を全部完全一致で見る | 1.1, 3.6, 3.7, 4.3, 4.5 | `image`・`image-webp`（P0） | State |
| ReadmeTable | 検体の文書 | `alpha.webp` の表と説明を今の値と式の根拠に | 3.4 | — | — |
| ResearchLog | spec の記録 | 測った値・判断・直す前の赤 | 1.1〜1.5, 2.1〜2.5, 4.2 | — | — |

### E2EExpectation（`film_playback_e2e_tests.rs`）

**決めたこと（定数の名前・要件 3.5）**: 既にある `BLUE`（`rgb` 系の 1 番の判定で使う `[0, 0, 255, 255]`）を使い回し、`GREEN` を 1 つ足す。`alpha.webp` 専用の名前は付けない。値が同じ色に別の名前を付ける理由が無くなった（254 だったから分けていた）ため。

```rust
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
```

```rust
fn alpha_frame(p22: [u8; 4], p77: [u8; 4], under: [u8; 4]) -> u32 {
    match (p22, p77) {
        (RED, p) if p == under => 0,
        (BLUE, GREEN) => 2,
        other => panic!("alpha.webp の 0 番・2 番のどちらでもない（1 番は出ない）: {other:?}"),
    }
}
```

- `//!` 6 行目は「2 番が (2,2) 青 (0,0,255)・(7,7) 緑 (0,255,0)」に直す。
- 不変: match の腕の形・panic の文・`rgba` の半透明の検査は変えない（3.2・4.3）。許しを足さない（3.3）。

### ArmTestsExact（`image_arm_tests.rs`）

**決めたこと**: `tol` を引数ごと外し、判定を `assert_eq!` にする。`assert_eq!` の赤の文が実際の値と期待の値を出すので、4.3 の「実際の値を示す」を保つ。

```rust
/// 決め手の画素。
fn assert_px(img: &DecodedImage, x: u32, y: u32, want: [u8; 4], what: &str) {
    assert_eq!(rgba(img, x, y), want, "{what} ({x},{y})");
}
```

- 48 か所の呼び出しから第 5 引数（`0` か `1`）を消す。複数行の呼び出し（`default_image_apng_starts_with_first_animation_frame`・`unmultiplied_read_keeps_the_colour_of_transparent_pixels` など）も同じ。
- `//!` 4 行目の後半（「「重ねる」指定のコマの不透明な画素だけ」）から 5 行目の終わり（「…α と「重ねない」指定のコマは完全一致。」）までを消し、4 行目は「…透明度の有無を判定する。」で終える。代わりの文は書かない（完全一致はコードで読める）。
- `assert_px` の `///`（35 行目）の「`tol` は色だけに効く（α は完全一致）。」を消し、「決め手の画素。」だけにする。
- 3.7: 設計の段で `alpha.webp`・`basic.apng` の重ねるコマを全部 ±0 にして回し、`alpha_webp_frames_delays_loop_and_pixels`・`basic_apng_frames_delays_loop_and_pixels` とも緑だった（一時的な書き換えは戻した）。`basic.apng` の許しを残す例外は要らない。

### ReadmeTable（`testdata/animated/README.md`）

- 66 行目（`basic.apng` の節）の「APNG の重ねるコマでは色のずれは出ない（緑・青とも 255 のまま）。」を消す。WebP の側の「ずれ」と対にした文で、直した後は無い「ずれ」を匂わせる経緯の名残になる。値は表に 255 で書いてある。
- 130 行目（1 番）: `(4,1)・(5,1)・(7,7) 緑 (0,254,0,255)` → `(0,255,0,255)`。同じ行の「公開版 0.2.4 ではここに赤が残る」は残す（太字の画素が見張る退行の理由）。
- 131 行目（2 番）: 青 `(0,0,254,255)` → `(0,0,255,255)`・緑 `(0,254,0,255)` → `(0,255,0,255)`。
- 133 行目を次の文に替える（前の値・版の経緯は書かない・3.4）:

  > 重ねる指定のコマ（1 番・2 番）でも、不透明な画素は元の色のまま出る（WebP の重ね合わせの式で、重ねる側の α が 255 なら色は重ねる側の色になる）。α は 255 のまま。

### ResearchLog（`research.md`）

- 実装の段で、直す前に結合テスト 2 本を単独で回した赤の文と値を記録する（4.2）。
- 直した後に 3 クレートのテストが緑だったことを記録する。
- 決め手の画素ごとの表（番・座標・読み手の値・合成の後の値）を数で書く（1.1）。読み手の値は兄弟テストが ±0 で緑だった画素の値、合成の後の値は直す前の赤の文の値（と直した後の緑）。1 番のコマ（待ち時間 0）は合成の後に出ないので、その欄は「出ないコマなので測れない」と明記する。次の版上げで比べる基準にする。

## 実装の手順

1. 直す前に `cargo test -p areka-runtime --lib film_playback_e2e` を回し、2 本の赤の文と値を `research.md` に記録する（4.2・1.1）。
2. 上の 3 ファイルを直す（3.1〜3.6）。
3. `cargo test -p areka-emo-atlas`・`cargo test -p areka-emo-compose`・`cargo test -p areka-runtime` を回して緑を確かめる（4.5・4.1 の手前）。全体テスト（4.1）は `/kiro-complete` の 1 回で確かめる。
4. 結果を `research.md` に記録する（1.1・1.5）。決め手の画素ごとの表（番・座標・読み手の値・合成の後の値・1 番の合成の後は「出ないコマなので測れない」）を数で書く。`git status` で製品のコード・`Cargo.toml`・`Cargo.lock`・検体に差分が無いことを確かめる（1.4・4.4）。

## Error Handling

- テストの赤の文: 結合テストは今の panic の文（実際の画素の組）をそのまま使う。兄弟テストは `assert_eq!` の左右の値と「`{what} ({x},{y})`」。
- 新しい失敗の道は足さない。

## Testing Strategy

- **兄弟テスト（読み手の段）**: `alpha_webp_frames_delays_loop_and_pixels` が 1 番の (4,1)・(5,1)・(7,7) 緑と 2 番の (2,2)・(3,3) 青・(4,1)・(7,7) 緑を 255 の完全一致で通す。`basic_apng_frames_delays_loop_and_pixels` が APNG の重ねるコマを完全一致で通す。ほかの 38 か所は前から ±0（今の許し 1 は 10 か所）なので振る舞いは変わらない。
- **結合テスト（合成の後）**: `shell_films_play_from_the_real_reader_to_the_composer`・`balloon_films_play_from_the_real_reader_to_the_composer` が 0 番と 2 番を見分け、1 番が出ないことを判定して緑になる。
- **見張りとしての確かめ（4.3）**: 期待の値を 1 か所 254 に戻すと赤になり、赤の文に実際の値が出ることは、直す前の赤（逆向きの同じ状況）で確かめ済みとし、別のテストは足さない。
- **回さないもの**: `d6673bea7` の前の組み直し（Non-Goals）。

## 設計の討議で決めたこと（2026-12-04・全部推奨案で確定）

1. README 130 行目の「公開版 0.2.4 ではここに赤が残る」は残す（前のコマの消し方の話で、太字の画素が見張る退行の理由）。
2. README 66 行目（`basic.apng` の節）の「APNG の重ねるコマでは色のずれは出ない…」は消す（無い「ずれ」を匂わせる経緯の名残）。
3. `research.md` に決め手の画素ごとの表（番・座標・読み手の値・合成の後の値）を数で書き、1 番の合成の後は「出ないコマなので測れない」と明記する。
