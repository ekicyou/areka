# Design Document: balloon-webp-names

## Overview

**Purpose**: バルーンの作者が、面の絵と印の絵を `balloons0.webp`・`arrow0.webp` のような中身と合った `.webp` の名前で置けるようにし、動かない WebP を Windows の WebP の拡張機能の有無に関わらず読めるようにする。

**Users**: バルーンの作者（とくに既定バルーンを作る開発者）と、後続の `balloon-markers`（オンライン・SSTP の印を同じ探し方で拾う）。

**Impact**: 名前の判定 `face_digits_of`（今は `balloon.rs`・拡張子は定数 `FRAME_SUFFIX = ".png"` 1 つ）を新しい兄弟のモジュール `image_name.rs` へ移し、受け付ける拡張子の並びを呼び手から渡す形にする。WIC の腕 `WicDecoderArm` の 1 枚読みの先頭で、中身が WebP の絵を `image_arm` へ回す。`.png` の名前だけのバルーン・シェルと、中身が PNG・APNG・GIF の絵の見え方は変えない。

### Goals
- バルーンの面と印の族の名前に `.webp` を受け付け、同じ面・同じ印に `.png` と `.webp` が在れば `.png` を採る決まりを決定論のテストで固定する。
- シェルの面の名前は `.png` だけのまま、同じ 1 つの判定を通す。
- 動かない WebP を、焼き・印・当たり判定の絵・採寸のどの読みでも `image` で読み、WIC へ回さない。
- `.webp` の名前の面（動かない・動く）の検体を本物の読み手で通す。

### Non-Goals
- オンライン（`online*`）・SSTP（`sstp*`）の印を読むこと、印を動かすこと（`balloon-markers`）。
- シェルの面の名前 `surface{数字}.webp` を拾うこと。
- 動く GIF・AVIF・JPEG XL・`.apng` の拡張子・`.pna` を受けること。
- バルーンの descript の鍵を足すこと（`areka-parsers` は触らない）。
- 動く絵の上限、合成と文字の層、面の偶奇（`balloon-canon-residue`）。

## Boundary Commitments

### This Spec Owns
- 名前から絵のファイルを探す決まり（接頭辞の完全一致・英字の大小を区別しない・数字の部分の検査・拡張子の並び）と、その置き場 `crates/areka-emo-present/src/image_name.rs`。
- 拡張子の並びの定数 2 つ（`PNG_OR_WEBP`・`PNG_ONLY`）と、その並びの順が勝ち負けの順であるという約束。
- バルーンの面の選び（`select_faces`）・印の選び（`select_marker_names`・`select_single_marker_name`・書いた名前の不在の判定）・シェルの面の選び（`select_surface_images`）が、どの並びを渡すか。
- 動かない WebP の 1 枚読み（`image_arm::read_still_webp`）と、`WicDecoderArm` の 1 枚読みでの振り分け。
- 新しい検体（素の動かない WebP 3 つと、`.webp` の名前のバルーン 1 つ）と、そのテスト。
- 説明書・互換の記録・網羅台帳へ足す行（と、要件 7.5 が名指す「残る場合」の 1 文の直し）。

### Out of Boundary
- `crates/areka-emo-present/src/draw_nodes.rs`・`gpu_atlas.rs`、`crates/areka-emo-atlas/src/lib.rs`・`table.rs`（`element-clipping-option` の持ち分・並走の約束 ⑷）。
- `crates/areka-parsers/`（descript の読み手）・`crates/areka-emo-atlas/src/decode/sniff.rs`・`decode.rs`（`ElementDecoder` の約束は変えない）。
- `crates/areka-runtime/src/shell_box_assets.rs`（シェルのフォルダの箱の矢印は `resolve_marker_pair` を通るので、触らずに `.webp` を拾う）。
- `SeriesFamily` の形（欄を足さない）・族の表（`BALLOON_FAMILY`・`ARROW_FAMILY`・`CLICKWAIT_FAMILY`・`MARKER_FAMILY`）の中身。
- 読めない絵の扱いの決まりそのもの（バルーンの面は読み込みの失敗・シェルはその絵だけ・印はその印だけ＝今のまま）。

### Allowed Dependencies
- `areka-emo-present` → `areka-emo-atlas`（`ElementDecoder`・`WicDecoderArm`・`Normalizer`。今のまま）。
- `areka-emo-atlas` の `decode/wic_arm.rs` → `decode/image_arm.rs` → `decode/sniff.rs::format_of`（今のままの向き）。
- `image` 0.25.10（機能 `png`・`webp`）・`image-webp` 0.2.5。新しい依存・新しい機能は足さない。
- 依存の向き: `image_name`（純粋・何も import しない）← `balloon`・`balloon_marker`・`shell_target`。`image_name` から上の層を呼ばない。

### Revalidation Triggers
- `face_digits_of` の形（引数・戻り）か、`PNG_OR_WEBP` の中身・順を変えるとき → `balloon-markers`（オンライン・SSTP の印を同じ選びに載せる）を確かめ直す。
- `select_faces` の鍵の順を変えるとき → `balloon-canon-residue`（面の偶奇・`balloon.defaultsurface`）を確かめ直す。
- `WicDecoderArm` を書き直すとき（`windows-rs-migration`）→ 動かない WebP の振り分けを残すこと。本 spec のテスト（WIC の腕の答えが `image_arm` の答えと同じ）が縛る。
- `image`・`image-webp` の版上げ → 検体を作り直し、乗算済み・乗算しない読みの一致のテストを通す。

## Architecture

### Existing Architecture Analysis
- 名前の判定は `balloon.rs::face_digits_of`（3 段: 接頭辞の strip・`.png` の strip・全数字）1 本で、呼び手は `select_faces`（面）・`select_marker_names`（矢印・クリック待ち）・`select_surface_images`（シェル）。番号の無い行の中の印だけ `balloon_marker.rs` が `format!("{}.png", …)` を手で 2 か所書く。
- 同じ鍵の中の選びは「ファイル名の辞書順で最小」。`BALLOONS0.WEBP` は大文字なので `balloons0.png` より辞書順で前＝今の決まりのままでは要件 2.2 を満たさない。
- 絵の形式は中身の署名で見分ける（`sniff::format_of`）。動く APNG・WebP の全コマと 1 枚目は `image_arm` が読み、動かない絵は `WicDecoderArm::read` が WIC で読む。1 枚読みの呼び手は焼きの `animated::still`・印の `balloon_marker::load_marker_image`・当たり判定の `emo-compose/hit_mask.rs`・採寸の `areka-placement/measure_first_frame.rs` で、本番はどれも `WicDecoderArm` を通る。
- 行数: `balloon.rs` 867・`balloon_marker.rs` 399・`shell_target.rs` 973（900 を越える）・`wic_arm.rs` 320・`image_arm.rs` 172。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph EmoPresent
        ImageName[image_name]
        Balloon[balloon select_faces]
        Marker[balloon_marker selects]
        Shell[shell_target select_surface_images]
    end
    subgraph EmoAtlas
        WicArm[wic_arm read]
        ImageArm[image_arm read_still_webp]
        Sniff[sniff format_of]
        WIC[Windows WIC]
    end
    Runtime[areka_runtime shell_box_assets] --> Marker
    Balloon --> ImageName
    Marker --> ImageName
    Shell --> ImageName
    Balloon --> WicArm
    Marker --> WicArm
    Shell --> WicArm
    WicArm --> ImageArm
    ImageArm --> Sniff
    WicArm --> WIC
```

**Architecture Integration**:
- 採る形: 純粋な判定を 1 つの兄弟のモジュールに置き、呼び手が並びを渡す（案 E1＋B）。読み手は署名で選ぶ今の形のまま、1 枚読みの入口で WebP だけを `image` へ回す。
- 守る今の形: 純核（fs に依らない選び）＋兄弟の `*_tests.rs`・署名で選ぶ読み手・`ElementDecoder` の約束・log-first の失敗。
- 新しい部品の理由: `image_name.rs` は 900 行の決まり（`balloon.rs` 867 行・後続 2 本が触る）と要件 3.1 の「1 か所」のため。`read_still_webp` は WIC に頼らない動かない WebP の読みのため。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 名前の判定 | Rust std（`str::to_ascii_lowercase`・`strip_prefix`・`strip_suffix`） | 接頭辞＋数字＋拡張子の判定 | 今の 3 段のまま |
| 動かない WebP の読み | `image` 0.25.10（`WebPDecoder`・`DynamicImage::from_decoder`）・`image-webp` 0.2.5 | WIC に頼らない 1 枚読み | 依存は今のまま（機能 `webp` は在る） |
| 動かない PNG・GIF などの読み | Windows WIC（`windows` 0.62） | 今のまま | 変えない |
| 検体の作り手 | `image` の可逆の書き手（`examples/common/riff.rs::encode_vp8l` と同じ `WebPEncoder::new_lossless`） | 動かない可逆 WebP（旗あり・旗なし） | 同じ版なら同じバイト列 |

## File Structure Plan

### Directory Structure
```
crates/areka-emo-present/
├── src/
│   ├── image_name.rs              # 新: 名前から絵のファイルを探す決まり（判定 2 関数・並びの定数 2 つ）
│   ├── image_name_tests.rs        # 新: 判定の決定論のテスト（拡張子・大小・数字・並びの位置・シェルは .png だけ）
│   └── balloon_webp_tests.rs      # 新: 本物の読み手で .webp の名前のバルーンと印を読むテスト
└── tests/fixtures/webp-names/balloon/   # 新: .webp の名前のバルーンの検体
    ├── README.md                  # 写し元と、各ファイルの役
    ├── balloons0.webp             # still_alpha.webp の写し（動かない・α 付き可逆）
    ├── balloons1.webp             # alpha.webp の写し（動く WebP・3 コマ）
    ├── balloons2.png              # still_alpha.png の写し（勝つ側）
    ├── BALLOONS2.WEBP             # still_rgb.webp の写し（負ける側・大文字）
    └── balloons3.webp             # still_alpha.png の写し（名前が .webp で中身が PNG）
crates/areka-emo-atlas/
├── src/decode/wic_arm_webp_tests.rs     # 新: WIC の腕で動かない WebP を読むテスト（PNG との一致・旗なし・壊れた絵）
└── src/testdata/animated/
    ├── still_alpha.webp           # 新: 動かない可逆 WebP・α あり（VP8L の α の印あり）
    ├── still_alpha.png            # 新: 同じ画素の RGBA 8 ビット PNG
    └── still_rgb.webp             # 新: 動かない可逆 WebP・α の印なし
```

### Modified Files
- `crates/areka-emo-present/src/balloon.rs` — `FRAME_SUFFIX` と `face_digits_of` を `image_name.rs` へ移す（消す）。`face_id_of` は `image_name::face_digits_of(prefix, name, PNG_OR_WEBP)` を呼び（番号, 拡張子の位置）を返す。`select_faces` の鍵を `(u32, usize, usize)` にする。`ResolvedFace::surface_id` の文書の `.png` を並びの言い方へ直す。`#[cfg(test)] #[path = "balloon_webp_tests.rs"] mod webp_tests;` を足す。行数は減る。
- `crates/areka-emo-present/src/balloon_marker.rs` — import を `crate::image_name` へ。`select_marker_names` の鍵を `(u32, usize, usize)` にし `pick` の範囲を合わせる。`select_single_marker_name` と `resolve_single_marker_listed` の書いた名前の不在の判定の手書き 2 か所を `plain_image_rank(…, PNG_OR_WEBP)` へ替える。`//!` と文書の注釈の `.png` を直す。
- `crates/areka-emo-present/src/shell_target.rs` — `select_surface_images` の 1 行を `face_digits_of(SURFACE_PREFIX, name, PNG_ONLY).map(|(d, _)| d)` に、`use` と文書の注釈の道（`crate::balloon::face_digits_of` → `crate::image_name::face_digits_of`）を直す。行は増やさない（973 行・900 越え）。
- `crates/areka-emo-present/src/lib.rs` — `pub(crate) mod image_name;` を 1 行足し、69 行の文書の注釈の道を直す（emo-atlas の `lib.rs` ではない）。
- `crates/areka-emo-present/src/balloon_series_tests.rs` — 既存の `face_id_of` の照合 11 か所を戻りの形に合わせて機械的に直す（`Some(n)` → `Some((n, 0))`。照らす番号と入力は変えない＝5.1 の檻を弱めない）。`select_faces` の `.webp` の決定論のテスト（要件 1.1〜1.3・1.7・2.1〜2.4）と、`face_id_of` の拡張子の位置（`.webp` → 1）を足す。
- `crates/areka-emo-present/src/balloon_marker_tests.rs` — 印の族の `.webp` の決定論のテスト（要件 3.3・3.4・6.4）を足す。
- `crates/areka-emo-present/src/balloon_target_tests.rs` — 神託 `pre_spec_faces` の `FRAME_SUFFIX` を字面の `".png"` に替える（前の版の決まりの写しなので並びを使わない）。
- `crates/areka-emo-present/src/shell_target_names_tests.rs` — `surface0.webp` を面に採らないテスト（要件 3.2・6.3）を足す。
- `crates/areka-emo-atlas/src/decode/image_arm.rs` — `read_still_webp` を足し、`to_bgra` の「RGBA → BGRA（乗算するか）」の部分を `read_still_webp` と共有する小さな関数へ切り出す。`//!` の「動く絵」を「動く絵と動かない WebP」に直す。
- `crates/areka-emo-atlas/src/decode/image_arm_tests.rs` — `read_still_webp` の単体のテスト（PNG は `None`・旗なしは `has_alpha` 偽・`single.webp` は読める・寸法の上限）を足す。
- `crates/areka-emo-atlas/src/decode/wic_arm.rs` — `read` の不在の確かめの後に振り分けを足す（数行）。`//!` に「中身が WebP の動かない絵は `image` で読む」を足す。`#[cfg(test)] #[path = "wic_arm_webp_tests.rs"] mod webp_tests;` を足す。
- `crates/areka-emo-atlas/src/samples_e2e_tests.rs` — 焼く検体に `single.webp`・`still_alpha.webp` を足し、`//!` の「`single.webp` はここに入れない」を直す。
- `crates/areka-emo-atlas/examples/gen_animated_samples.rs` — 動かない WebP 2 つと PNG 1 つを書く。
- `crates/areka-emo-atlas/src/testdata/animated/README.md` — 数（12 → 15）と表に 3 行。
- `dist/README.txt` — 新しい短い節「■ バルーンの絵を WebP で置く（バルーンの作者の方へ）」（要件 7.1・7.4）。
- `doc/COMPAT_ARCHITECTURE.md` — §8 の表に新しい 2 行（`.webp` の名前と `.png` が先／動かない WebP の読み手と見え方の変わり得る所）を、既存の行「バルーン面 ID 判定の厳格化」の直後へ挿す。「動く絵（APNG・動く WebP）の読み込み」の節の「残る場合」の 1 文を直す（要件 7.5）。
- `doc/ukadoc-coverage/ledger/assets.toml` — `ukadoc:manual_balloon` の `note` に 1 行足す。`arrow.filename`・`marker.filename` の `note` の「.png だけ」の古い言い回しを、その場で今の事実（`.png` と `.webp`・`.png` が先）に書き直す。状態と担当は動かさない。

## System Flows

### 名前の選び（バルーンの面・印）

```mermaid
flowchart TB
    Names[folder file names] --> Judge[face_digits_of with ext list]
    Judge --> Key[key number chain_pos ext_pos]
    Key --> Map[BTreeMap ordered by key then name]
    Map --> Pick[first entry per number]
```

- 鍵の順が決まりそのもの: 連鎖の位置（2.3）→ 拡張子の位置（2.1・2.2）→ 同じ鍵の中は名前の辞書順最小（2.4）。走査の順にも大小にも依らない。

### 1 枚読みの振り分け

```mermaid
flowchart TB
    Read[WicDecoderArm read] --> Exists{file exists}
    Exists -- no --> NotFound[DecodeError NotFound]
    Exists -- yes --> Head{head is WebP}
    Head -- yes --> ImageArm[image_arm read_still_webp]
    ImageArm --> Ok1[DecodedImage or Decode error]
    Head -- no --> Wic[WIC as before]
```

- 先頭 12 バイトが読めない・WebP でない絵は今までどおり WIC へ行く（PNG・GIF・BMP・APNG の 1 枚読みは変わらない＝5.3）。
- 中身が WebP なら、読めても読めなくても WIC へは行かない（4.1・4.5）。動く WebP をこの入口で読むと動きの 1 枚目（今の縮めの段 2 と印の読み・3.5）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | `.webp` の名前の面を同じ番号・同じ連鎖の順で採る | ImageName・BalloonFaceSelect | `face_digits_of`・`select_faces` | 名前の選び |
| 1.2 | 拡張子の大小を区別しない | ImageName | `face_digits_of` | 名前の選び |
| 1.3 | `.webp` にも同じ名前の決まり | ImageName | `face_digits_of` | 名前の選び |
| 1.4 | 面の設定は `{接頭辞}{番号}s.txt` | BalloonFaceSelect | `ResolvedFace::override_file_name`（変えない） | — |
| 1.5 | 面 0 が `.webp` だけでも読み込む | BalloonFaceSelect・WebpBalloonFixture | `resolve_balloon_faces`（変えない） | 名前の選び |
| 1.6 | `.webp` の名前の動く面が動く | WebpBalloonFixture | 今の焼き（`sniff`・`image_arm::read_frames`） | — |
| 1.7 | `.png`・`.webp` 以外は採らない | ImageName | `PNG_OR_WEBP` | 名前の選び |
| 1.8 | 形式は中身の署名で見分ける | StillWebpReader・WebpBalloonFixture | `read_still_webp`（署名で選ぶ） | 1 枚読みの振り分け |
| 2.1 | 両方在れば `.png` | BalloonFaceSelect | 鍵の拡張子の位置 | 名前の選び |
| 2.2 | 大小・走査順に依らない | BalloonFaceSelect | 鍵の順 | 名前の選び |
| 2.3 | 連鎖の順が拡張子より先 | BalloonFaceSelect | 鍵の順 | 名前の選び |
| 2.4 | 同じ拡張子の大小違いは辞書順最小 | BalloonFaceSelect・MarkerSelect | 鍵の中の辞書順 | 名前の選び |
| 2.5 | 決定論のテストで固定 | BalloonFaceSelect | `balloon_series_tests.rs` | — |
| 3.1 | 1 つの判定・並びは呼び手ごと | ImageName | `face_digits_of`・`plain_image_rank`・2 つの定数 | — |
| 3.2 | シェルの面は `.png` だけ | ShellSurfaceSelect | `PNG_ONLY` | — |
| 3.3 | 印の族も `.webp`・`.png` が先（箱の矢印・クリック待ち含む） | MarkerSelect | `select_marker_names`・`select_single_marker_name` | 名前の選び |
| 3.4 | 書いた名前にも同じ拡張子の決まり | MarkerSelect | 書いた名前は候補の先頭・不在の判定も `plain_image_rank` | 名前の選び |
| 3.5 | 動く WebP の印は 1 枚目の動かない絵 | StillWebpReader・MarkerSelect | `load_marker_image`（変えない）→ `read_still_webp` | 1 枚読みの振り分け |
| 3.6 | オンライン・SSTP の印は読まない | （族も呼び手も足さない） | — | — |
| 4.1 | 動かない WebP を拡張機能に依らず読む | StillWebpReader・WicArmDispatch | `read_still_webp` | 1 枚読みの振り分け |
| 4.2 | バルーン・印・シェル・当たり判定・採寸の全部 | WicArmDispatch | `WicDecoderArm::decode`／`decode_unmultiplied` | 1 枚読みの振り分け |
| 4.3 | α 付き可逆は同じ画素の PNG と同じ色と α | StillWebpReader | `premultiply`（WIC と全通り一致）・乗算しない読み | — |
| 4.4 | 旗なしは α の無い PNG と同じ決まり | StillWebpReader | `has_alpha = false` → `Normalizer` の今の規則 | — |
| 4.5 | 壊れた WebP は記録して今の読めない絵と同じ扱い・WIC へ回さない | WicArmDispatch | `Some(Err)` → `DecodeError::Decode { path, source }` | 1 枚読みの振り分け |
| 4.6 | element定義が `.webp` を名指せば描く | StillWebpReader・SampleBake | `samples_e2e_tests.rs` | — |
| 5.1 | `.png` だけのバルーンは 1 画素も変えない | BalloonFaceSelect・WicArmDispatch | 神託 `pre_spec_faces`・既存の試験 | — |
| 5.2 | `.png` だけの印は変えない | MarkerSelect | 既存の `balloon_marker_tests.rs` | — |
| 5.3 | PNG・APNG・GIF の読みは変えない | WicArmDispatch | WebP でなければ WIC | 1 枚読みの振り分け |
| 5.4 | 動く GIF・`.pna`・上限の決まりは変えない | （触らない） | — | — |
| 6.1 | `.webp` の名前の動かない面・動く面の検体を本物の読み手で | WebpBalloonFixture | `balloon_webp_tests.rs` | — |
| 6.2 | 両方在れば `.png` をテストで固定 | BalloonFaceSelect・WebpBalloonFixture | `balloon_series_tests.rs`・検体の `balloons2` | — |
| 6.3 | シェルの `surface{数字}.webp` を採らない | ShellSurfaceSelect | `shell_target_names_tests.rs` | — |
| 6.4 | 印の `.webp` を拾い `.png` が先 | MarkerSelect | `balloon_marker_tests.rs` | — |
| 6.5 | α 付き可逆 WebP と同じ画素の PNG の答えが一致 | WicArmDispatch | `wic_arm_webp_tests.rs` | — |
| 6.6 | 旗なしの抜き色の扱い | WicArmDispatch | `wic_arm_webp_tests.rs` | — |
| 7.1 | 説明書に `.webp` の名前・`.png` が先・SSP では出ない | Docs | `dist/README.txt` | — |
| 7.2 | §8 に新しい 1 行 | Docs | `doc/COMPAT_ARCHITECTURE.md` | — |
| 7.3 | 台帳の備考 | Docs | `doc/ukadoc-coverage/ledger/assets.toml` | — |
| 7.4 | 見え方の変わり得る所を説明書と互換の記録に | Docs | `dist/README.txt`・`doc/COMPAT_ARCHITECTURE.md` | — |
| 7.5 | 「残る場合」の WebP の記述を直す | Docs | `doc/COMPAT_ARCHITECTURE.md` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| ImageName | emo-present・純粋 | 名前から絵のファイルを探す 1 つの判定と拡張子の並び | 1.1〜1.3・1.7・3.1 | なし | Service |
| BalloonFaceSelect | emo-present・純核 | バルーンの面の選びに並びと拡張子の位置を使う | 1.1・1.4・1.5・2.1〜2.5・5.1 | ImageName (P0) | Service |
| MarkerSelect | emo-present・純核＋読み込み | 印の族の選びに並びと拡張子の位置を使う | 2.4・3.3〜3.6・5.2・6.4 | ImageName (P0)・WicArmDispatch (P1) | Service |
| ShellSurfaceSelect | emo-present・純核 | シェルの面の選びは `.png` だけを渡す | 3.2・6.3 | ImageName (P0) | Service |
| StillWebpReader | emo-atlas・読み手 | 動かない WebP を `image` で 1 枚読む | 1.8・3.5・4.1・4.3・4.4・4.6 | `image` (P0)・`sniff::format_of` (P0) | Service |
| WicArmDispatch | emo-atlas・読み手 | 1 枚読みの入口で WebP を StillWebpReader へ回す | 4.1・4.2・4.5・5.3・6.5・6.6 | StillWebpReader (P0)・WIC (P0) | Service |
| WebpBalloonFixture | 検体＋試験 | `.webp` の名前のバルーンを本物の読み手で通す | 1.5・1.6・1.8・6.1・6.2 | 全部 (P1) | — |
| SampleBake | 試験 | element定義が名指す `.webp` の動かない絵を本物の読み手で焼く | 4.6 | WicArmDispatch (P1) | — |
| Docs | 文書 | 説明書・互換の記録・台帳 | 7.1〜7.5 | — | — |

### emo-present・名前の判定

#### ImageName

| Field | Detail |
|---|---|
| Intent | 名前から絵のファイルを探す判定を 1 か所に置く |
| Requirements | 1.1, 1.2, 1.3, 1.7, 3.1 |

**Responsibilities & Constraints**
- 判定は今の 3 段のまま（接頭辞の完全一致の strip・拡張子の strip・残りが空でない全 ASCII 数字）。英字の大小は接頭辞と拡張子の両方で区別しない。
- 拡張子は並びの前から順に照らし、最初に合ったものの位置を返す（`balloons0.png.webp` は残りが `0.png` で数字でないので面でない）。
- 並びの順が優先の順（前ほど勝つ）。並びは 2 つだけ持つ。
- fs にも記録にも触らない。

**Dependencies**
- Inbound: BalloonFaceSelect・MarkerSelect・ShellSurfaceSelect — 判定 (P0)

**Contracts**: Service [x]

##### Service Interface
```rust
/// バルーンの面と印の族が受け付ける拡張子（前ほど優先）。
pub(crate) const PNG_OR_WEBP: &[&str] = &[".png", ".webp"];
/// シェルの面が受け付ける拡張子。
pub(crate) const PNG_ONLY: &[&str] = &[".png"];

/// `{prefix}{数字列}{拡張子}`（大小無視・拡張子は `exts` のどれか）なら（数字列, `exts` の中の位置）。
pub(crate) fn face_digits_of(prefix: &str, name: &str, exts: &[&str]) -> Option<(String, usize)>;

/// `{stem}{拡張子}`（大小無視）なら `exts` の中の位置（番号の無い印の名前）。
pub(crate) fn plain_image_rank(stem: &str, name: &str, exts: &[&str]) -> Option<usize>;
```
- Preconditions: `exts` の各要素は `.` で始まる小文字の拡張子。
- Postconditions: 戻りの数字列は空でなく全 ASCII 数字（`u32` へ収まるかは呼び手が決める＝シェルは桁あふれを別に数える）。位置は `exts.len()` 未満。
- Invariants: `PNG_OR_WEBP[0] == ".png"`（`.png` が先）。

**Implementation Notes**
- Integration: `balloon.rs` の `face_digits_of` の本体と文書の注釈をそのまま移し、拡張子の段だけ並びにする（移す所の検査は落とさない）。
- Validation: `image_name_tests.rs` に、拡張子の大小・並びの位置・並びの外の拡張子（`.apng`・`.gif`・`.avif`・`.jxl`・`.pna`）・符号つき（`balloons+0.webp`）・二重の拡張子・`PNG_ONLY` では `.webp` が `None` を置く。
- Risks: なし（純粋な関数）。

#### BalloonFaceSelect（`balloon.rs::select_faces`）

| Field | Detail |
|---|---|
| Intent | 面の選びの鍵に拡張子の位置を足す |
| Requirements | 1.1, 1.4, 1.5, 2.1, 2.2, 2.3, 2.4, 2.5, 5.1 |

**Responsibilities & Constraints**
- `face_id_of(prefix, name) -> Option<(u32, usize)>` は `face_digits_of(prefix, name, PNG_OR_WEBP)` の数字列を `u32` に読む（収まらなければ面でない・今のまま）。
- `select_faces` の鍵を `(面の番号, 連鎖の位置, 拡張子の位置)` にする。同じ鍵の中は今までどおり辞書順最小。番号ごとに鍵の最初の 1 つを採る（今の「同じ番号の 2 つ目以降を飛ばす」のまま）。
- `ResolvedFace` の形・`override_file_name`（`{prefix}{id}s.txt`・拡張子に依らない）・`NoFace0` の判定は変えない（1.4・1.5 は判定が `.webp` を拾うことで満たす）。

**Contracts**: Service [x]

##### Service Interface
```rust
pub(crate) fn select_faces<S: AsRef<str>>(names: &[S], chain: &[SeriesPrefix]) -> Vec<ResolvedFace>; // 形は変えない
```
- Postconditions: `.png` の名前だけの入力では、前の版と同じ答え（拡張子の位置は全部 0 なので鍵の順は前と同じ）。

**Implementation Notes**
- Validation: `balloon_series_tests.rs` に、`balloons0.webp` だけ・`BALLOONS0.WEBP`・`balloons0.png`＋`BALLOONS0.WEBP`（入力の順を入れ替えて 2 通り）・スコープ 1 の `balloonk0.webp`＋`balloons0.png`・`balloons0.WEBP`＋`balloons0.webp`（同じ拡張子の大小違い）・並びの外の拡張子を置く。5.1 は既存の神託のテスト（emo2 の実資産）と既存の `select_faces` のテストが変わらず通ることで見る。
- Risks: なし。

#### MarkerSelect（`balloon_marker.rs`）

| Field | Detail |
|---|---|
| Intent | 印の族の選び（番号つき・番号なし・書いた名前の不在）に同じ並びと拡張子の位置を使う |
| Requirements | 2.4, 3.3, 3.4, 3.5, 3.6, 5.2, 6.4 |

**Responsibilities & Constraints**
- `select_marker_names`: 鍵を `(番号, 候補の位置, 拡張子の位置)` にし、`pick` は `(n, 0, 0)..(n + 1, 0, 0)` の範囲の最初を採る。書いた名前（`arrow.filename` など）は今までどおり候補の先頭（3.4）。
- `select_single_marker_name`: 候補ごとに `plain_image_rank(候補, 名前, PNG_OR_WEBP)` が `Some` の名前から `(拡張子の位置, 名前)` の最小を採り、最初に見つかった候補で止める。
- `resolve_single_marker_listed` の書いた名前の不在の判定: 見つかったファイル名に `plain_image_rank(書いた名前, …, PNG_OR_WEBP).is_some()` が立つかで決める（手書きの `format!("{}.png")` を消す）。
- 矢印はバルーンのフォルダとシェルのフォルダの箱のどちらも `resolve_marker_pair(_listed)` → `select_marker_names` を通るので、`shell_box_assets.rs` は触らずに同じ決まりになる（3.3）。クリック待ちは絵を読まないが、選びは `select_marker_names` なので同じ決まり。
- 印の絵の読み（`load_marker_image` の `decoder.decode`）は変えない。動く WebP の印は WicArmDispatch で動きの 1 枚目になる（3.5）。
- 族と呼び手は足さない（オンライン・SSTP は読まない＝3.6）。

**Contracts**: Service [x]（関数の形は変えない・鍵の中身だけ変える）

**Implementation Notes**
- Validation: `balloon_marker_tests.rs` に、矢印の `arrow0.webp`・`arrow0.png`＋`ARROW0.WEBP`・書いた名前 `myarrow0.webp`、クリック待ちの `clickwait0.webp`、行の中の印の `marker.webp`・`marker.png`＋`MARKER.WEBP`・書いた名前 `mymarker.webp` で不在の判定が立たないこと、を置く。5.2 は既存の印のテストが変わらず通ることで見る。
- Risks: 番号の無い印の手書きを消すので、今のテスト（大小違いの辞書順最小）が守られることを既存のテストで確かめる。

#### ShellSurfaceSelect（`shell_target.rs::select_surface_images`）

| Field | Detail |
|---|---|
| Intent | シェルの面は `.png` だけを受ける |
| Requirements | 3.2, 6.3 |

**Implementation Notes**
- Integration: 呼び出しを `face_digits_of(SURFACE_PREFIX, name, PNG_ONLY).map(|(digits, _)| digits)` に替えるだけ。重複・桁あふれの扱いは変えない。行は増やさない。
- Validation: `shell_target_names_tests.rs` に `surface0.webp`・`SURFACE1.WEBP` が `images`・`duplicates`・`overflow` のどれにも入らず、`surface0.png` と並べても `surface0.png` だけが採られることを置く。

### emo-atlas・読み手

#### StillWebpReader（`image_arm::read_still_webp`）

| Field | Detail |
|---|---|
| Intent | 中身が WebP の絵を `image` で 1 枚読む |
| Requirements | 1.8, 3.5, 4.1, 4.3, 4.4, 4.6 |

**Responsibilities & Constraints**
- 先頭 12 バイトを `sniff::format_of` で見て、WebP でなければ（読めない・短いときも）`None`。名前の拡張子は見ない（1.8）。
- WebP なら `WebPDecoder` を開き、見出しの寸法で `pixel_len` を先に通してから読む（上限を越えたら確保せずに `Err`）。`has_alpha` は読む前の `color_type().has_alpha()`（`VP8X` の α の旗・単体の `VP8L` の α の印・単体の `VP8 ` は偽）。
- 画素は `DynamicImage::from_decoder(...).into_rgba8()` で RGBA 8 ビットにし（`Rgb8` は α＝255 になる）、`to_bgra` と共有する変換で BGRA へ直す。`premultiplied` が真なら `premultiply`（WIC と全 65,536 通り一致）、偽なら色に α を掛けない。
- 動く WebP を渡されたら動きの 1 枚目を返す（`image-webp` の `read_image`）。
- 向き（EXIF）と ICC は当てない（WIC の 1 枚読みと同じ）。

**Dependencies**
- Inbound: WicArmDispatch (P0)
- External: `image` 0.25.10 `WebPDecoder`・`DynamicImage`（P0）

**Contracts**: Service [x]

##### Service Interface
```rust
/// 中身が WebP なら 1 枚読む（動く WebP は動きの 1 枚目）。WebP でなければ `None`。
pub(crate) fn read_still_webp(path: &Path, premultiplied: bool) -> Option<Result<DecodedImage, String>>;
```
- Postconditions: `Some(Ok(img))` なら `img.stride == img.width * 4`・`img.bgra.len() == stride * height`。`Some(Err(reason))` の `reason` は `image` の失敗の文か寸法の上限の文。
- Invariants: 同じファイルからは同じ答え（状態を持たない）。

**Implementation Notes**
- Validation: `image_arm_tests.rs` に、`still_alpha.png` は `None`・`still_alpha.webp` は `has_alpha` 真・`still_rgb.webp` は `has_alpha` 偽で全部の α が 255・`single.webp` が読める・寸法の上限を越える見出しは確保せず `Err`（失敗の文が寸法の上限の文であることまで照らす。見出しの寸法だけを大きくした検体はチャンクの欠けで先に落ちることがあるので、上限の分岐を通ったことを文で確かめる）、を置く。
- Risks: 非可逆の WebP は Windows の読み手と色が 1〜数段ずれ得る（検体は作れない・リポジトリ内の該当 0）。説明書と互換の記録に書く。

#### WicArmDispatch（`WicDecoderArm::read`）

| Field | Detail |
|---|---|
| Intent | 1 枚読みの入口で中身が WebP の絵を StillWebpReader へ回し、WIC へ行かせない |
| Requirements | 4.1, 4.2, 4.5, 5.3, 6.5, 6.6 |

**Responsibilities & Constraints**
- `read(path, target)` は不在の確かめ（`NotFound`）の後に `image_arm::read_still_webp(path, target が PBGRA)` を呼び、`Some(answer)` なら `with_path` で `DecodeError::Decode { path, source }` に包んで返す。`None` なら今までどおり WIC。
- `decode`・`decode_unmultiplied` の約束（`ElementDecoder` の文書）は変えない。呼び手（焼き・印・当たり判定・採寸）は何も変えずに 4.2 を満たす。
- 読めない WebP の記録は今の道のまま: 焼きは `BakeError::Decode`（パスと理由つき）を集め、バルーンの面なら `error!` の後 `BalloonLoadError::Bake`、シェルはその絵だけ、印は `load_marker_image` の `warn!` でその印だけ（4.5）。新しい記録の道は作らない。

**Contracts**: Service [x]（`ElementDecoder` の実装・形は変えない）

**Implementation Notes**
- Integration: `wic_arm.rs` は C31 のロードマップの「触るファイル」の列に無い。C31 の他の 5 本は触らないので並走の衝突は 0。後の `windows-rs-migration` は同じ関数を書き直すので、振り分けを残すこと（Revalidation Triggers）。
- Validation: `wic_arm_webp_tests.rs`（本物の WIC の腕・COM を初期化して）に、(a) `decode(still_alpha.webp)` と `decode(still_alpha.png)` の画素・寸法・`has_alpha` が一致、`decode_unmultiplied` でも一致（6.5・4.3）、(b) `decode(still_rgb.webp)` は `has_alpha` 偽で、`Normalizer` に `use_self_alpha` の `On` を当てると左上の色が抜け、`Full` では抜けない（6.6・4.4）、(c) 先頭だけ WebP の壊れたファイルは `DecodeError::Decode` でパスつき、理由は `read_still_webp` が返す文と同じ（WIC の文ではない＝4.5）、(d) `single.webp` を `decode` で読める（拡張機能に依らない）、を置く。
- Risks: 動かない絵 1 枚ごとに先頭 12 バイトの読みが 1 回増える（`probe_animation` の見出しの読みと同じ大きさ・WIC の復号より小さい）。

### 検体と試験

#### WebpBalloonFixture

| Field | Detail |
|---|---|
| Intent | `.webp` の名前のバルーンを本物の読み手で読み込み、面として出ることを確かめる |
| Requirements | 1.5, 1.6, 1.8, 6.1, 6.2 |

**Responsibilities & Constraints**
- 検体 `crates/areka-emo-present/tests/fixtures/webp-names/balloon/` は素の検体のバイト列の写しだけで作る（第三者の著作物 0・`README.md` に写し元と役）。descript は置かない（`animated-playback/balloon` と同じ）。
- 試験 `balloon_webp_tests.rs` は `with_com_initialized` の中で `WicDecoderArm` を作り、`resolve_balloon_faces` → `build_balloon_target_from_faces` で読む。
  - 面は 0〜3 の 4 つ。面 0 は `balloons0.webp`（面 0 が `.webp` だけでも `NoFace0` にならない＝1.5）、面 2 は `balloons2.png`（`BALLOONS2.WEBP` に勝つ＝2.1・2.2・6.2）、面 3 は `balloons3.webp`（中身は PNG のまま読める＝1.8）。
  - 焼いた表で `balloons1.webp` が 3 コマ・待ち時間 100・0・70・合計 3 回（1.6）、`balloons0.webp` は動かない 8×8 で、同じ画素の PNG を写した `balloons2.png` と焼いた絵が同じ（6.1）、焼きの失敗 0。
  - 印: 一時のフォルダ（`TempDir`・ワークツリーの `target\test-roots` の下）に `alpha.webp` を `arrow0.webp` として写し、`resolve_marker_pair` が動きの 1 枚目と同じ 8×8 の動かない絵を返す（3.5）。
- 本物の読み手を通るが、動かない WebP は WIC へ行かず、動く WebP は今も `image` で読むので、Windows の WebP の拡張機能の有無に依らずに通る（6.1）。

#### SampleBake（`samples_e2e_tests.rs`）
- 焼く検体に `single.webp`・`still_alpha.webp` を足す。どちらも element として 1 枚の絵に焼け、`still_alpha.webp` は `still_alpha.png` を同じ形で焼いた絵と同じ画素（4.6・element定義が `.webp` を名指す道。element定義の名前は parser が加工しないことは既存の `animated-playback/shell` の試験が通している）。
- `//!` の「`single.webp` はここに入れない」を直す。

#### 検体の作り手（`gen_animated_samples.rs`）
- `still_alpha.webp`: 8×8・左半分が赤（255,0,0,255）・右半分の上 2 行が半透明の緑（0,255,0,128）・残りが透明、を可逆の書き手（`Rgba8`）で書いた出力そのもの（RIFF＋`VP8L`）。
- `still_alpha.png`: 同じ画素の RGBA 8 ビット PNG（今の `encode_png`）。
- `still_rgb.webp`: 8×8・左半分が白・右半分が青を可逆の書き手（`Rgb8`）で書いた出力（α の印なし）。
- 画素の具体値は実装で README の表と合わせて決めてよい（約束は「半透明の画素を含む」「旗なしの絵は左上の色が右下と違う」の 2 つ）。

### 文書

#### Docs

| Field | Detail |
|---|---|
| Intent | 利用者と保守者へ、`.webp` の名前の受け付けと SSP との違い、見え方の変わり得る所を伝える |
| Requirements | 7.1, 7.2, 7.3, 7.4, 7.5 |

- `dist/README.txt`: 「■ ゴーストのフォルダの中のバルーン（ゴーストの作者の方へ）」の直後に新しい節「■ バルーンの絵を WebP で置く（バルーンの作者の方へ）」。中身は (1) 面の絵と印の絵（矢印・行の中の印）は `.webp` の名前でも置け、同じ面に `.png` と両方在れば `.png` を使い、`.webp` の名前の絵だけのバルーンは SSP では出ない、の 1 行（7.1）、(2) 前の版から変わる所 2 つ（動かない WebP は Windows の WebP の拡張機能が無くても出る・透明度の旗を持たない動かない WebP は `use_self_alpha` が 1 なら左上の色が抜ける・非可逆の WebP は色がわずかにずれることがある）（7.4）。
- `doc/COMPAT_ARCHITECTURE.md` §8 の表: 既存の行「バルーン**面 ID 判定の厳格化**」の直後に新しい 2 行を挿す（C31 の他の spec が末尾へ足す行と離す）。
  - 行 1（7.2）: バルーンの面と印の族の名前に `.webp` を受け、同じ接頭辞・同じ番号に両方在れば `.png`（連鎖の順が先・大小に依らない）。シェルの面は `.png` だけ。SSP では `.webp` の名前の絵だけのバルーンは出ない。出典 spec `balloon-webp-names`。
  - 行 2（7.4）: 動かない WebP は Windows の WebP の読み手でなく `image` で読み、読めなければ WIC へ回さず今の読めない絵と同じ扱い。見え方の変わり得る所（旗なし＋`use_self_alpha=1` で抜き色が効く・非可逆は色が 1〜数段ずれ得る・リポジトリと同梱の `.nar` の該当 0 枚）。
- 同じ §8 の節「動く絵（APNG・動く WebP）の読み込み」の「残る場合」の 1 文（7.5）: 2 段目の 1 枚読みでも中身が WebP なら WicArmDispatch が `image` へ回すので、WIC へ落ちるのは APNG だけになる。WebP について書いた部分（「透明度の旗を持たない WebP は抜き色が効かず」「WebP は Windows の拡張機能が無ければ今までどおり読めない絵」）を、「WebP は 2 段目も `image` で読み、それも読めなければその絵だけ表に載らない」に直す。APNG の部分と `warn!` の回数の記述は変えない。
- `doc/ukadoc-coverage/ledger/assets.toml`（7.3）: 状態と担当は動かさない。
  - `ukadoc:manual_balloon`: `note` に「バルーンの面の絵（`balloons*`・`balloonk*`・`balloonp{n}def*`）の名前に `.webp` も受ける（areka の拡張・同じ面に `.png` と両方在れば `.png`・balloon-webp-names）。」を足す。
  - `arrow.filename`・`marker.filename`: `note` の「拡張子 .png だけを探す（.webp などを受けるのは balloon-webp-names の持ち分）」「番号の無い .png を…照らす」を、その場で「`.png` と `.webp` を探す（同じ名前・番号に両方在れば `.png`・areka の拡張・balloon-webp-names）」の形に書き直す（担当の spec は完了済みで、同じウェーブの並走の spec はこの行に触らない）。

## Data Models

### Domain Model
- 新しい型は作らない。選びの鍵が `(u32, usize)` から `(u32, usize, usize)` へ広がるだけ（関数の中の一時値）。
- `DecodedImage`（`width`・`height`・`stride`・`bgra`・`has_alpha`）は変えない。動かない WebP の `has_alpha` は `image` の `color_type().has_alpha()`。

## Error Handling

### Error Strategy
- 新しいエラーの型は作らない。動かない WebP の失敗は `DecodeError::Decode { path, source }`（`source` は `image` の失敗の文か寸法の上限の文）で、今の読めない PNG と同じ道を通る。
- 失敗の記録（log-first）は今の呼び手のまま: 焼き → `BakeError::Decode` を集める → バルーンの面は `error!` の後 `BalloonLoadError::Bake`（読み込みの失敗）・シェルはその絵だけ表に載らない・印は `warn!`（パスと理由）でその印だけ `None`。どれもゴーストを止めない。
- 中身が WebP の絵は失敗しても WIC へ回さない（WIC の結果が機械ごとに違う道を作らない）。
- 名前の判定は失敗の概念を持たない（面でない名前は `None` で黙って飛ばす＝今のまま。拡張子の並びの外の名前も同じ）。

### Monitoring
- 新しい記録の行は足さない。`balloon_marker` の `debug!`（印を解いた行）は実ファイル名を出すので、`.webp` を採ったことは今の行で見える。

## Testing Strategy

### Unit Tests（決定論・fs に依らない）
- `image_name_tests.rs`: `face_digits_of` が `PNG_OR_WEBP` で `balloons0.webp`→(`"0"`, 1)・`BALLOONS0.WEBP`→(`"0"`, 1)・`balloons0.png`→(`"0"`, 0)、`PNG_ONLY` で `.webp` は `None`、`.apng`・`.gif`・`.avif`・`.jxl`・`.pna`・`balloons+0.webp`・`balloons0.png.webp`・`balloons.webp` は `None`。`plain_image_rank` の同じ表（1.2・1.3・1.7・3.1）。
- `balloon_series_tests.rs`: `select_faces` の勝ち負け（`.png` が先・入力の順と大小に依らない・連鎖の順が先・同じ拡張子は辞書順最小）と、`.webp` の名前の面の番号・接頭辞・`override_file_name`（1.1・1.4・2.1〜2.5）。
- `balloon_marker_tests.rs`: 矢印・クリック待ち・行の中の印の `.webp`・`.png` が先・書いた名前の `.webp`（3.3・3.4・6.4）。
- `shell_target_names_tests.rs`: `surface{数字}.webp` を採らない（3.2・6.3）。
- `image_arm_tests.rs`: `read_still_webp` の `None`（PNG）・`has_alpha`（旗あり・旗なし）・`single.webp`・寸法の上限（4.1・4.4）。

### Integration Tests（本物の読み手）
- `wic_arm_webp_tests.rs`: α 付き可逆 WebP と同じ画素の PNG の答えが乗算済み・乗算しないの両方で一致（4.3・6.5）／旗なしの WebP の抜き色（`On` で抜ける・`Full` で抜けない＝4.4・6.6）／壊れた WebP は `image` の理由で失敗し WIC へ回らない（4.5）／`single.webp` を読む（4.1）。
- `balloon_webp_tests.rs`: `.webp` の名前のバルーンの検体を読み込み、面 0〜3 の採用・動く面のコマ・動かない面の画素・`.png` が勝つ・中身が PNG の `.webp` を確かめる（1.5・1.6・1.8・6.1・6.2）。動く WebP の矢印が動きの 1 枚目の動かない絵になる（3.5）。
- `samples_e2e_tests.rs`: `single.webp`・`still_alpha.webp` を element として焼く（4.6）。

### Regression（今の見え方を変えない）
- 既存の `balloon_target_tests.rs` の神託（emo2 の実資産で、前の版の決まりと同じ面の集まりと同じアトラス）と、`shell_target_animated_fixture_tests.rs`・`film_playback_e2e_tests.rs`・`wic_arm*_tests.rs`・emo2 の golden が変わらず通る（5.1・5.3）。
- 既存の `balloon_marker_tests.rs`・`balloon_marker_load_tests.rs` が変わらず通る（5.2）。
- 静的な証跡（`research.md` 3 節）: リポジトリと同梱の `.nar` の中に、新しく拾われる名前（`balloon*.webp`・`arrow*.webp`・`marker*.webp`）も、名前が `.png` で中身が動かない WebP の絵も 0 枚（5.1）。
- 動く GIF・`.pna`・上限の試験は触らない（5.4）。

## Security Considerations
- 新しく読む入力は利用者が置いたバルーンの絵（今の PNG と同じ信頼の度合い）。寸法は読む前に `pixel_len` で断り、`image` の読み手の失敗は `Err` で返す（panic しない）。新しい依存は無い。

## 設計討議の決定（2026-12-03・全議題を推奨案で一括承認）
1. **`face_id_of` の戻り**: `Option<(u32, usize)>` に変え、既存の試験の照合 11 か所は照らす番号を変えずに機械的に直す（Modified Files）。
2. **台帳の印の行の古い言い回し**（7.3）: その場で今の事実に書き直す（Docs）。要件 7.3 も「同じウェーブで並走する spec の行は書き換えない」に直した。
3. **説明書の置き場**（7.1・7.4）: 新しい短い節「■ バルーンの絵を WebP で置く（バルーンの作者の方へ）」を「■ ゴーストのフォルダの中のバルーン」の直後に置き、7.1 の 1 行と 7.4 の変わる所を一緒に書く。
4. **`wic_arm.rs` と emo-present の `lib.rs` がロードマップの C31 の列に無い**: 本書の境界に書くだけで、`roadmap.md` の列は直さない（列は `/kiro-next` の持ち物・C31 の他の 5 本はどちらのファイルにも触らない）。

## Risks
- Risk: 先頭 12 バイトの読みが動かない絵 1 枚ごとに増える（P2・計測の必要が出たら `tools/perf`）。
- Risk: `windows-rs-migration` が振り分けを落とす（P1・Revalidation Triggers とテストで縛る）。
