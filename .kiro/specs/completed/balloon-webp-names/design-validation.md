# 設計の検証: balloon-webp-names

- 対象: `.kiro/specs/balloon-webp-names/design.md`（requirements.md・research.md・steering と突き合わせ）
- 実施: 2026-12-03（kiro-validate-design・非対話）
- 判定: **GO**

## 設計の検証の要約

名前の判定を純粋な兄弟のモジュール `image_name.rs` へ移して拡張子の並びを呼び手から渡す形と、1 枚読みの入口 `WicDecoderArm::read` で中身が WebP の絵だけを `image` へ回す形は、今の層（純核＋兄弟の `*_tests.rs`・署名で読み手を選ぶ・log-first の失敗）にそのまま乗り、要件 1〜7 の全項目が部品と試験へ引けている。設計の主張は実際のコードで確かめ、食い違いは無かった。実装の前に直したいのは、既存の試験の書き換えが変更の一覧から漏れている点と、台帳に古い言い回しを残す前提 A の 2 点で、どちらも設計の骨格には触らない。

### コードで確かめた主張

| 主張 | 確かめた所 | 結果 |
|---|---|---|
| 名前の判定は `balloon.rs::face_digits_of` 1 本（拡張子は `FRAME_SUFFIX = ".png"`） | `balloon.rs:37・239` | 合う |
| 矢印（バルーンのフォルダとシェルのフォルダの箱）は `select_marker_names` を通る | `balloon_definitions.rs:113` → `resolve_marker_pair_listed`、`areka-runtime/src/shell_box_assets.rs:104` → `resolve_marker_pair` → `resolve_marker_pair_listed` → `select_marker_names`（`balloon_marker.rs:172`） | 合う（`shell_box_assets.rs` は触らずに `.webp` を拾う） |
| クリック待ちは名前の表と選びだけで、絵は読まない | `CLICKWAIT_FAMILY` は `balloon_marker.rs:26` と試験だけで使われる | 合う |
| 番号の無い印は `format!("{}.png", …)` を手で 2 か所書く | `balloon_marker.rs:288・326` | 合う |
| 本番の 1 枚読みはすべて `WicDecoderArm::read` を通る（焼き・印・当たり判定・採寸） | 焼き `animated.rs:125 still`・印 `balloon_marker.rs load_marker_image`・当たり判定 `emo-compose/src/hit_mask.rs:83`・採寸 `areka-placement/src/measure_first_frame.rs:30-31`（`FirstFrameDecoder` は内側の decoder へ委ねる）。本番の `ElementDecoder` の実装は `WicDecoderArm` だけ（他は試験の偽物）。`wintf::com::wic::load_bitmap_source` は別の道だがバルーン・シェルの絵は読まない | 合う |
| `image` の `WebPDecoder::read_image` は動きの旗つきでコマ 1 枚の WebP（`single.webp`）でも 1 枚目を返す | `image-0.25.10/src/codecs/webp/decoder.rs:56`（`inner.read_image`）→ `image-webp-0.2.5/src/decoder.rs:669-680`（動く絵は `read_frame` で 1 枚目・注釈「For animated images, this is the first frame」）。`into_frames`（今の `read_first_frame`）も同じ `read_frame` を通り、背景色は `set_background_color` を呼ばない限り透明 | 合う（印の 1 枚目と `read_first_frame` の 0 番のコマは同じ絵になる） |
| `sniff` は `VP8X` の動きの旗＋コマ 2 枚以上だけを動く絵とする | `sniff.rs:73・107`（`frames >= 2`） | 合う（`single.webp` は 1 枚読みの道へ来る） |
| 旗なしの絵の抜き色は `has_alpha` で決まる | `normalize.rs:71-74`（`On` で α なし → 左上の色・`Full` は抜かない） | 合う |
| 可逆の書き手は透明な画素の色を変えず、`Rgb8` では α の印を立てない | `image-webp-0.2.5/src/encoder.rs:242` ほか | 合う |
| 行数（900 行の上限） | `balloon.rs` 867・`balloon_marker.rs` 399・`shell_target.rs` 973・`wic_arm.rs` 320・`image_arm.rs` 172・`balloon_series_tests.rs` 612・`balloon_marker_tests.rs` 287・`image_arm_tests.rs` 361 | 合う。`balloon.rs` は減り、900 を越える `shell_target.rs` は 1 行の置き換えだけ。新しい中身は兄弟のファイル（`image_name.rs`・`*_tests.rs`）へ置く |
| C31 の約束 ⑷（emo-present の `draw_nodes.rs`・`gpu_atlas.rs`、emo-atlas の `lib.rs`・`table.rs` に触らない） | 変更の一覧に 4 ファイルは無い。emo-present の `lib.rs`（1 行）は emo-atlas の `lib.rs` と別。`element-clipping-option` の emo-atlas の列（`manifest.rs`・`lib.rs`・`table.rs`・`emo2_golden.rs`）と、本 spec の `wic_arm.rs`・`image_arm.rs`・`samples_e2e_tests.rs`・`examples/gen_animated_samples.rs`・`testdata/animated/` は重ならない | 守られる |
| 文書の差し込み先 | `doc/COMPAT_ARCHITECTURE.md:169`（面 ID 判定の厳格化の行）・`:542`（残る場合）・`dist/README.txt:232`（ゴーストのフォルダの中のバルーン）・`assets.toml` の `manual_balloon`・`arrow.filename`・`marker.filename` の項 | 在る |

## 重要な指摘（2 件）

🔴 **指摘 1**: 既存の試験の書き換えが変更の一覧に無い
**問題**: 設計は `face_id_of` の戻りを `Option<u32>` から `(番号, 拡張子の位置)` へ変えるが、`balloon_series_tests.rs` の 278〜318 行には `face_id_of` を `Some(0)` などの形で照らす表明が 11 か所ある（`face_id_of_is_strict_three_stage_predicate` ほか）。設計の「Modified Files」は同じファイルに新しい試験を「足す」とだけ書き、既存の表明の書き換えを挙げていない。
**影響**: タスクの段でこの書き換えが数えられず、実装係がコンパイルの失敗で初めて気づく。既存の試験は要件 5.1 の回帰の檻でもあるので、書き換えの範囲が決まっていないと、檻の中身が黙って変わる恐れがある。
**提案**: どちらかを設計に書く。(a) `face_id_of` の形は `Option<u32>` のまま残し、`select_faces` の中で `face_digits_of(…, PNG_OR_WEBP)` から拡張子の位置を直に取る（既存の表明は 1 つも変えない）。(b) 戻りを変えるなら、既存の 11 か所を「番号だけを照らす形（`.map(|(id, _)| id)`）へ機械的に直す・照らす値は変えない」と「Modified Files」と試験の方針に書く。檻を動かさない (a) を推す。
**根拠の要件**: 5.1・2.5
**設計の箇所**: 「File Structure Plan › Modified Files」の `balloon.rs`・`balloon_series_tests.rs` の項／「BalloonFaceSelect › Responsibilities & Constraints」

🔴 **指摘 2**: 台帳の矢印の備考に、この spec の後では偽になる文が残る（前提 A）
**問題**: `assets.toml` の `arrow.filename` の備考（713 行）は「拡張子 .png だけを探す（.webp などを受けるのは balloon-webp-names の持ち分）」と書く。前提 A はこの文を残したまま末尾に「.webp も探す」を足すので、同じ項の中で 2 つの文が食い違う。`marker.filename` の「番号の無い .png を大小を区別せずに照らす」も同じ。
**影響**: 台帳は網羅の調べ（ukadoc の項ごとの今の振る舞い）の正本で、読む人と道具は最初の文を今の決まりとして読む。要件 7.3 の「他の spec の行を書き換えずに」は、並走の spec と行が衝突しないための決まりで、この spec を名指して持ち分を渡した文はこの spec の持ち分と読める（書いた spec は完了済み・C31 の他の spec はこの 2 項に触らない）。
**提案**: 前提 A の代わりの案（古い言い回しをその場で「.png と .webp を探す（同じ名前・番号に両方在れば .png）」へ直す）を推奨にして設計討議の議題にする。要件 7.3 の字面に合わせるなら、少なくとも古い文の後ろに「（2026-12-xx から .webp も探す・下の行）」の形で矛盾を消す。
**根拠の要件**: 7.3
**設計の箇所**: 「Docs」の `assets.toml` の項／「Open Questions / Risks」1

## 小さな指摘（判定に響かない・タスクで拾えばよい）

- 1 枚読みのたびに先頭 12 バイトを読むためにファイルを 1 回余分に開く（焼きは `probe_animation`・振り分け・WIC で 3 回）。設計は P2 の危険として挙げており、WIC の復号より十分小さいので今は測らなくてよい。
- `read_still_webp` の「寸法の上限を越える見出しは確保せず `Err`」の試験は、`VP8X` だけの偽の見出しだと `image-webp` がチャンクの欠けで先に失敗し、上限の分岐を通らないことがある。失敗の文が上限の文であることまで照らすこと。
- 検体の作り手の画素は「実装で決めてよい」とあるが、要件 4.3 の乗算しない読みの一致を確かめるため、透明な画素の色は (0,0,0,0) 以外を 1 つ含めると檻が強くなる（可逆の書き手は透明な画素の色を変えない）。
- `wic_arm.rs` と emo-present の `lib.rs` がロードマップの C31 の「触るファイル」の列に無い点（前提 C）は、C31 の他の 5 本が触らないことを確かめたので、境界節に書くだけで足りる。

## 設計のよい所

- **振り分けを 1 か所に置いた**: 動かない WebP を `WicDecoderArm::read` の入口 1 か所で `image` へ回すので、焼き・印・当たり判定・採寸の呼び手を 1 行も変えずに要件 4.2 を満たす。読めない WebP を WIC へ回さない決まりも同じ所で守られ、壊れた WebP の試験が「失敗の文が `image` のものであること」で WIC を通らないことを機械ごとの差に依らず縛る。
- **勝ち負けを鍵の順そのものにした**: 選びの鍵を `(番号, 連鎖の位置, 拡張子の位置)` にし、同じ鍵の中だけを辞書順最小にしたので、要件 2.1〜2.4（`.png` が先・大小と走査の順に依らない・連鎖の順が拡張子より先）が新しい分岐を作らずに決まる。`.png` だけの入力では拡張子の位置が全部 0 になり、前の版と同じ答えになることが形から言える（要件 5.1）。

## 最終の判定

- **判定**: **GO**
- **理由**: 今の層と並走の約束に食い違いが無く、要件の全項目に部品と試験が引けている。指摘 2 件はどちらも文書と試験の書き方の話で、設計の骨格を変えずに設計討議で決められる。
- **次の手順**:
  1. 設計討議（`/kiro-design-discussion balloon-webp-names`）で指摘 1・2 と Open Questions 1〜3 を議題にする。
  2. 決まった分を design.md へ反映する。
  3. `/kiro-spec-tasks balloon-webp-names` でタスクを作る。
