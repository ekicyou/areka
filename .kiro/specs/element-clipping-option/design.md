# 設計書: element-clipping-option

## Overview

**目的**: シェルの `surfaces.txt` の element定義のオプション `--clipping,左,上,右,下` を、ukadoc の定義どおりに描く。`--clipping` の element定義は、画像の切り抜きの矩形だけを element定義の X・Y に描き、動く絵（APNG・動く WebP）を指すときはどのコマも同じ矩形で切り抜いて、元の動く絵と同じコマの順と待ち時間で動かす。読めない値と、areka がまだ描画に映さないオプションは、読み込み 1 回につき 1 件ずつ記録する。

**利用者**: シェルの作者（1 枚の大きな画像から部品を切り抜いて並べる）と、そのシェルを使う利用者。

**今からの変化**: 読み手（`areka-parsers`）が座標の後ろの欄の原文から `--clipping` の 4 つの値を型つきで読み、崩れを `ShellIssue` で返す。焼く段（`areka-emo-atlas`）が、親の絵の頁の画素を共有したまま `uv_rect` を狭めた「切り抜いた絵のエントリ」をアトラスの表の末尾に足す。親が動く絵なら、コマごとに同じ矩形で切り抜いたエントリを作り、0 番のコマの切り抜いた絵に親と同じ枚数・待ち時間の `Animation` を登記するので、今の動く絵の分解（`film::decompose`）がそのまま切り抜いた動く絵を動かす。合成（`areka-emo-compose`）は `--clipping` の element定義をそのエントリへ束縛し、位置をはみ出しの分だけずらす。計画・外形・`replace` の範囲・差分の描き直しは、切り抜いた絵を「1 枚の元画像」として今の形のまま扱う。表示（`areka-emo-present`）は、切り抜いた絵のエントリの葉だけを D2D の Crop 効果で記録し、拡大の下でも矩形の外の画素を出さない。

### Goals

- `--clipping` の element定義は、切り抜きの矩形の左上を X・Y に合わせ、矩形と画像が重なる部分だけを描く（全部の描画メソッドで同じ規則・SSP の測り〔`research.md` §8〕と同じ答え）。
- 切り抜いた絵は 1 枚の元画像として振る舞う（`reduce` などの範囲を持たない重ね方・`replace` の範囲・外形が、切り抜いた大きさの画像ファイルを置いたときと同じ）。
- `--clipping` の element定義が動く絵を指すときは、どのコマも同じ矩形で切り抜き、元の動く絵と同じコマの順と待ち時間で動かす（正典の「アニメーション読み込みは無効」は SSP のつくりの説明と読む・要件の討議の結論 7）。同じ絵を切り抜き無し・`import` で使う側は今までどおり全体が動く。
- オプションの無いシェル（`emo2` を含む）の焼いた表と合成の答えはバイトで変わらない。

### Non-Goals

- `--alpha`・`--source`・`--scaling` を描画に映すこと（原文を運び、6.1 の記録を出すところまで）。
- さくらスクリプト `\_b[...]` の `--clipping=左 上 右 下`。
- 入れ子の面（ファイル名の欄がサーフェスの番号の element定義）を切り抜くこと。
- 描画メソッドを新しく描けるようにすること・動く絵の再生・`import`・`always` の仕組み。
- 差分の描き直しの範囲の手当て（完了 `wintf-visual-damage-redraw` が持つ）。

## Boundary Commitments

### This Spec Owns

- `ElementOptions` から `--clipping` を読む規則（欄の区切り・名前の比べ方・値の数・数でない値・重複・空の矩形・入れ子の面）と、その崩れの `ShellIssue`（`ElementOption` の variant と `ElementOptionFault`）。
- 型 `ElementClip`（切り抜きの矩形の 4 つの値）と `ElementOptions::clipping()`。
- アトラスの表の「切り抜いた絵のエントリ」（親の絵の頁の画素を共有し `uv_rect` を狭めたエントリ）の作り方・番号の振り方・引き方（`AtlasTable::clipped`・`AtlasTable::is_clipped_view`）。
- 親が動く絵のときの、コマごとの切り抜いた絵のエントリと、0 番のコマの切り抜いた絵に登記する `Animation`（親のコマの順・待ち時間・繰り返し回数の写し）。
- 切り抜きの矩形が画像と重ならないときの `warn!`（3.6）。
- `NormalizedElement.clip` と、`--clipping` の element定義の位置のずれ（`max(0, −左)`・`max(0, −上)`）。
- 切り抜いた絵のエントリを束縛する手順（`bind_atlas` の中の分岐・`asis` 用の切り抜いた絵の対応）。
- 切り抜いた絵のエントリの葉の記録（`gpu_atlas.rs` の Crop 効果の分岐）。
- 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `element*` の行の注記と、`doc/COMPAT_ARCHITECTURE.md` §8 の 1 節と既存の 1 行の書き改め。

- `surface.append*`ブレスの画像の element定義を焼く一覧へ入れること（AppendBake・`shell_target.rs` の焼く一覧を組む数行）。今は `surface*`ブレスの絵だけが焼かれ、`surface.append*`ブレスにだけ出る画像は描かれない既存の穴で、`surface.append*`ブレスの `--clipping` も切り抜いた絵が作られず消える。根から直す（設計の討議の決め 2）。

### Out of Boundary

- 描く計画（`plan.rs`・`plan_mix.rs`・`plan_extent.rs`・`plan_bounds.rs`・`draw_plan.rs`・`plan_always.rs`）と表示の節（`draw_nodes.rs` の本体）の形。切り抜いた絵は束縛した `ElementId` を通して今の形のまま流れる。
- 動く絵の分解（`film.rs`）と `import`（`import.rs`）。切り抜いた動く絵は 0 番のコマの切り抜いた絵が自分の `animation` を持つので、`decompose` の今の `atlas.animation(束縛した番号)` で分解される。`import` は `atlas.resolve`（親）で引くので切り抜かずに動く。
- 動く絵の読み込み（`animated.rs`）。上限の判定・全コマの読み・1 枚へ縮める道は今のまま。
- 読み込みの入口 `crates/areka-emo-present/src/shell_target.rs` の記録の繰り返し（今ある `issues` の繰り返しが 1 回 1 件で出す。触らない）。焼く一覧を組む数行だけは本仕様が触る（AppendBake・This Spec Owns）。
- `crates/areka-emo-compose/src/nesting.rs`・`plan_issues.rs`・seriko の `table.rs`（並走の `seriko-trigger-lottery-gaps` の持ち物）。
- 当たり判定（`collision*`・`collisionex*`）の範囲。

### Allowed Dependencies

- 依存の向き: `areka-parsers` → `areka-emo-atlas` → `areka-emo-compose` → `areka-emo-present`（今のまま・逆向きを足さない）。
- `areka-emo-atlas` と `areka-emo-compose` は `areka_parsers::shell::ElementClip` と `ElementOptions::clipping()` を使ってよい（どちらも既に `areka-parsers` に依存している）。
- `areka-emo-compose` は `crate::nesting::element_kind`（読むだけ）を使ってよい。
- `areka-emo-present` の `gpu_atlas.rs` は D2D の組み込みの Crop 効果（`CLSID_D2D1Crop`）を使ってよい。新しいクレートは足さない。

### Revalidation Triggers

- `ShellIssue` に variant が増える（`#[non_exhaustive]` を付けない enum）。parsers の外で網羅の `match` を書く側は直しが要る（今は parsers の中だけ）。
- `AtlasTable` の番号の並び: 通常の絵 → `asis` 用の絵 → 動く絵の 2 枚目以降のコマ → **切り抜いた絵**（`(親, 矩形)` ごとに 0 番のコマの切り抜いた絵、続けて 1 番以降のコマの切り抜いた絵）の順になる。表の長さを数える側・末尾のコマを数える側は確かめ直す。
- `AtlasTable::animation` が、`resolve` の答えでない番号（切り抜いた動く絵の 0 番のコマ）にも `Some` を返す。`animation` を引く今の側（`film.rs`・`import.rs`・`atlas_bind.rs`）はどれも束縛か `resolve` の番号で引くので変わらないが、「`animation` の鍵は `resolve` の答え」を前提にする側を足すときは確かめ直す。
- `NormalizedElement` に `clip` の欄が増える（構造体の字面で作る側は直しが要る）。
- 近く入る element ごとの行列の変換（`--scaling` ほか）: 切り抜いた絵のエントリの `original` を「元画像」の大きさとして使う前提を引き継ぐ。

## Architecture

### Existing Architecture Analysis

- 読み手は座標の後ろの欄を `,` でつないだ原文 `ElementOptions(String)` で運ぶ（`decode.rs` の `decode_elements`）。意味はどこも読まない。
- 焼く段は `(組, 相対パス, PictureKind)` の鍵ごとに絵を読み、切り詰め・詰めの後、`ElementId` の密な列 `AtlasTable` を作る。動く絵の 2 枚目以降のコマは「親と同じ `AtlasKey` を持って表の末尾に並ぶ」（`table.rs`・前例）。
- 合成は束縛（`atlas_bind.rs`）で element定義を `ElementId` に解き、以後は `atlas.entry(id).original` と `placement` だけを読む（`plan_mix.rs` の `replace` の範囲・`plan_extent.rs` と `plan_bounds.rs` の外形・`plan_cap.rs` の画素の数え）。
- 表示は `ElementId` ごとに葉（command list）を 1 度だけ記録する（`gpu_atlas.rs` の `leaf_with`・`DrawBitmap` で頁の `uv_rect` を `trim_offset` に描く）。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Parsers[parsers decode] -->|ElementOptions clipping| Atlas[atlas bake]
    Parsers -->|ShellIssue ElementOption| Loader[shell_target issues loop]
    Parsers -->|ElementOptions clipping| Fold[compose fold]
    Atlas -->|AtlasTable clipped views| Bind[compose bind_atlas]
    Fold -->|NormalizedElement clip and shifted transform| Bind
    Bind -->|ElementId of view| Plan[plan and extent unchanged]
    Plan --> Present[present gpu_atlas leaf]
    Atlas -->|is_clipped_view| Present
```

**Architecture Integration**:

- **選んだ形**: `research.md` §4 の案 A（アトラスに切り抜いた絵のエントリを足す）。SSP の測りの面 13（`reduce` が切り抜いた絵の外まで効く）と面 16（`replace` ははみ出した帯を置き換えない）は「切り抜いた絵＝1 枚の元画像」の答えで、案 A・C が出す答え。案 C より案 A を選ぶのは、切り抜いた絵が自分の `ElementId` と `original` を持つことで、計画・外形・`replace` の範囲・画素の数え・差分の描き直しの範囲・`asis`・近く入る行列の変換が、どれも「別の 1 枚の画像」と同じ道を通るため（形の必然。触るファイルの数では選んでいない）。
- **案 A の弱みの手当て**:
  - 鍵の形を変えない: 動く絵のコマと同じく、切り抜いた絵のエントリは親の `AtlasKey` を持って表の末尾に並び、別の索引 `(親の ElementId, ElementClip) → ElementId` で引く。`resolve` は今どおり親（最小の番号）を返す。
  - アトラスが持つ意味を幾何に限る: オプションの綴りの読みは読み手が持ち、アトラスは型つきの矩形と画像の大きさの交わりだけを計算する（`asis` 用の絵を `PictureKind` で作り分けるのと同じ段の仕事）。
  - はみ出した帯を元画像に含めない: エントリの `original` は「切り抜きの矩形と画像の交わり」の大きさにし、交わりの左上と矩形の左上のずれ（`max(0, −左)`・`max(0, −上)`）は合成が element定義の位置に足す。
  - 拡大の下の縁のにじみ: 表示が切り抜いた絵のエントリの葉だけを Crop 効果（縁は透明）で記録する。切り抜いた大きさの画像ファイルを置いたときと同じく、縁の外は透明として補間される。
- **保つ前例**: `ShellIssue` で読み込み 1 回 1 件の記録（`collisionex` の前例）・末尾に並ぶ追加のエントリ（動く絵のコマの前例）・動く絵の登記（`with_frames` の契約: 0 番のコマが自分自身・2 枚以上・待ち時間と同じ数・表の内）・動く GIF は 1 枚目だけで描く（`is_animated_gif` の前例・切り抜いても静止画）。
- **steering との整合**: 描画は GPU（D2D）だけ。画素を CPU で切り出した別の絵は作らない（エントリは頁の画素を共有する）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 読み手 | `areka-parsers`（Rust・既存） | `--clipping` の綴りの読みと崩れ | 新しい依存なし |
| 素材 | `areka-emo-atlas`（既存） | 切り抜いた絵のエントリ（動く絵はコマごと）とその `Animation` | 頁の画素は共有 |
| 合成 | `areka-emo-compose`（既存・bevy_ecs） | 束縛と位置のずれ | 計画の形は変えない |
| 表示 | `areka-emo-present`（既存・Direct2D） | 切り抜いた絵の葉を Crop 効果で記録 | `CLSID_D2D1Crop`・`D2D1_BORDER_MODE_SOFT` |

## File Structure Plan

### Directory Structure

```
crates/areka-parsers/src/shell/
├── element_options.rs          # 新: ElementClip・ElementOptions::clipping・オプションの並びの読み（read_options）
└── element_options_tests.rs    # 新: 1.1〜1.3・2.1〜2.7・6.1・6.2 の読みと崩れの値
crates/areka-emo-atlas/src/
├── clip.rs                     # 新: 切り抜きの使い場所の収集・切り抜いた絵のエントリ（動く絵はコマごと）の算出と追加・その Animation・3.6 の記録
└── clip_tests.rs               # 新: エントリの算術・番号の並び・重複の共有・切り抜いた動く絵のコマと待ち時間・記録（対照つきの捕捉）
crates/areka-emo-compose/src/
└── clip_bind_tests.rs          # 新: 束縛・位置のずれ・外形・動く絵の使い分け・asis・replace の範囲
crates/areka-emo-present/src/
└── clip_warp_tests.rs          # 新: WARP の画素で 3.1〜3.5・拡大の下の縁・切り抜いた動く絵のコマを固める
```

### Modified Files

- `crates/areka-parsers/src/shell/model.rs` — `ShellIssue::ElementOption { heading, element, text, fault }` と `ElementOptionFault` を足し、`severity`（全部 `WARN`）と `message_in` の枝を足す（457 行 → 約 495 行）。
- `crates/areka-parsers/src/shell/decode.rs` — `decode_elements` で element定義を積んだ後に `Reading::element_options` を呼び、崩れを積む（771 行 → 約 790 行）。入れ子の面の判定（空でない半角の数字だけ）をここで見る。
- `crates/areka-parsers/src/shell/mod.rs` — `mod element_options;`・テストの登録・`pub use element_options::ElementClip`・`pub use model::ElementOptionFault`。
- `crates/areka-emo-atlas/src/table.rs` — `clipped`（索引）と `views`（番号の集合・コマの切り抜いた絵を含む）の欄・`with_clips`・`clipped()`・`is_clipped_view()`（412 行 → 約 450 行）。
- `crates/areka-emo-atlas/src/lib.rs` — `bake_core` でエントリを作った後に `clip::append_views` を呼び、返った切り抜いた動く絵の `Animation` を動く絵のコマの `Animation` に続けて `with_frames` へ渡し、表に `with_clips` を付ける（`mod clip;`・テストの登録）（377 行 → 約 400 行）。
- `crates/areka-emo-compose/src/normalized.rs` — `NormalizedElement.clip: Option<ElementClip>`。
- `crates/areka-emo-compose/src/fold.rs` — `normalize_element` で画像の element定義だけ `clip` を読み、位置にずれを足す。
- `crates/areka-emo-compose/src/base_image.rs` — `NormalizedElement` の字面に `clip: None`。
- `crates/areka-emo-compose/src/atlas_bind.rs` — `clip` が在れば `atlas.clipped` で切り抜いた絵のエントリへ束縛し、`asis` 用の切り抜いた絵を `AsisPictures` へ足す（テストの登録）。
- `crates/areka-emo-present/src/gpu_atlas.rs` — `leaf_with` で `is_clipped_view` の絵だけ Crop 効果で記録する（459 行 → 約 490 行）。
- `crates/areka-emo-present/src/draw_nodes.rs` — `clip_warp_tests.rs` の登録だけ（2 行）。
- `crates/areka-emo-present/src/shell_target.rs` — 焼く一覧 `surfaces` に、`shell.appends` の画像の element定義（数字だけの入れ子の面は今の `retain` と同じ規則で外す）を、焼く一覧用の `Surface` に写して足す（AppendBake・数行）。`manifest.rs` は相対パスで重複を除くので、`surface*` と同じ画像は鍵も番号も変わらない。
- `doc/ukadoc-coverage/ledger/assets.toml` — `element*` の行の注記。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に 1 節・「動く絵と `always` の再生」の節の `--clipping` の行を書き改める。

brief の「2026-12-03 棚卸㊼の再測定」の触るファイルの一覧より多いファイル（parsers の `model.rs`・`decode.rs`・`mod.rs`、compose の `normalized.rs`・`fold.rs`・`base_image.rs`）は、どれも C31 のほかの 5 本が触らない（設計の検証 `design-validation.md` で確かめた）。

触らないファイル（並走の約束と形の必然）: `plan.rs`（883 行）・`plan_mix.rs`・`plan_extent.rs`・`plan_bounds.rs`・`plan_always.rs`・`draw_plan.rs`・`film.rs`・`import.rs`・`nesting.rs`・`plan_issues.rs`・atlas の `animated.rs`・`manifest.rs`・`emo2_golden.rs`・seriko の `table.rs`。`shell_target.rs` は焼く一覧を組む数行（608〜620 行のあたり）だけを触り、記録の繰り返しは触らない（並走の `balloon-webp-names` も同じファイルを触るので、触る行をそのセッションへ知らせて調整する）。

## System Flows

```mermaid
sequenceDiagram
    participant Load as shell_target
    participant Parse as parsers parse_all
    participant Bake as atlas bake_core
    participant World as compose bind_atlas
    participant Gpu as present gpu_atlas
    Load->>Parse: surfaces.txt の文面
    Parse-->>Load: Shell と issues（ElementOption を含む）
    Load->>Load: issues を 1 件ずつ warn
    Load->>Bake: surface の行（画像の element定義だけ）
    Bake->>Bake: 鍵ごとに今どおり読む（動く絵は全コマ・上限で 1 枚へ縮める判定も今どおり）
    Bake->>Bake: append_views で切り抜いた絵のエントリ（動く絵はコマごと）を末尾へ
    Bake-->>Load: AtlasTable（clipped 索引・切り抜いた動く絵の Animation つき）
    Load->>World: take_world で束縛
    World->>World: clip が在れば clipped で引く
    World->>World: film decompose が animation(切り抜いた絵) で分解
    World->>Gpu: 計画（ElementId は切り抜いた絵・そのコマのエントリ）
    Gpu->>Gpu: is_clipped_view なら Crop 効果で葉を記録
```

- 読み込みの記録（2.x・6.x）は読み手の値で返り、入口の今の繰り返しが 1 回 1 件で出す。3.6 は画像を読んだ後でないと決まらないので、焼く段（読み込みにつき 1 回・`Records::Emit` のときだけ）が出す。
- 束縛は面の表を組むたびに走るが記録を出さない（失敗はどれも読み込みで記録済み・`debug!` だけ）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 欄を順と原文のまま保つ | ElementOptions（既存）・OptionReader | `ElementOptions::as_str` | 読み |
| 1.2 | オプション無しの読みを変えない | OptionReader | `read_options("")` は崩れ 0・`clipping()` は `None` | 読み |
| 1.3 | 名前を ASCII の大小を区別せず比べる | OptionReader | `eq_ignore_ascii_case("--clipping")` | 読み |
| 2.1 | 4 つの整数を左・上・右・下 | OptionReader | `ElementClip` | 読み |
| 2.2 | 続くオプションと取り違えない | OptionReader | 値は次の `--` の欄の手前まで | 読み |
| 2.3 | 右・下の端を含まない | ClipViewBuilder | `view_entry`（幅＝右−左） | 焼く |
| 2.4 | 値の不足は書かれていない扱い＋warn | OptionReader・ElementOptionIssue | `ElementOptionFault::ClipTooFew` | 読み |
| 2.5 | 左≥右・上≥下は描かない＋warn | OptionReader・ClipViewBuilder・ClipBinder | `ClipEmpty`・`ElementClip::is_empty` | 読み・焼く・束縛 |
| 2.6 | 重複は最後を使う＋warn | OptionReader | `ClipRepeated` | 読み |
| 2.7 | 数でない値は 0＋warn | OptionReader | `ClipNotInteger` | 読み |
| 3.1 | 矩形の外を出さない | ClipViewBuilder・ClipLeaf | `view_entry`・Crop 効果 | 焼く・表示 |
| 3.2 | 矩形の左上を X・Y に | ClipViewBuilder・ClipShift | `trim_offset` の算出・`NormalizedElement.transform` | 焼く・畳み込み |
| 3.3 | 全部の描画メソッドで 1 枚の元画像 | ClipBinder（計画は既存のまま） | `ElementId` を通した既存の計画 | 束縛 |
| 3.4 | `replace` の範囲は切り抜いた絵の範囲 | ClipViewBuilder（`original`）・既存の `plan_mix` | `AtlasEntry.original` | 計画 |
| 3.5 | はみ出しは重なる部分だけを位置を保って | ClipViewBuilder・ClipShift | 交わり・`max(0, −左)` | 焼く・畳み込み |
| 3.6 | 重ならないなら描かない＋warn | ClipViewBuilder・ClipBinder | エントリを作らない・`warn!` | 焼く |
| 3.7 | element の番号の順を変えない | 既存の `push_static_element_ops` | 変更なし | 計画 |
| 4.1 | どのコマも同じ矩形で切り抜き、同じ順と待ち時間で動かす | ClipViewBuilder・ClipTable・ClipBinder・既存の `film::decompose` | コマごとの `view_entry`・`animation(切り抜いた絵)`（待ち時間・繰り返し回数の写し） | 焼く・束縛・分解 |
| 4.2 | 動く GIF は 1 枚目を切り抜く | ClipViewBuilder | 親＝1 枚目（既存・`animation` を持たない）なので切り抜いた絵も静止画 | 焼く |
| 4.3 | 切り抜き無しの側は全体が動く | ClipBinder・既存の `film::decompose` | 親の `ElementId` と `animation(親)` は今どおり | 束縛 |
| 4.4 | `import` の側は切り抜かずに動く | 既存の `import.rs` | `atlas.resolve` は親・`animation(親)` | 束縛 |
| 4.5 | 切り抜き違いはそれぞれ | ClipViewBuilder | `(親, ElementClip)` ごとのエントリ（とそのコマ） | 焼く |
| 4.6 | 重ならないコマは全透明のコマで順と待ち時間を保つ | ClipViewBuilder | そのコマの切り抜いた絵は `placement = None`・`original` は交わり（どのコマも同じ） | 焼く |
| 4.7 | 上限の判定は元の動く絵で・縮めたら 1 枚を切り抜く | 既存の `animated::load`・ClipViewBuilder | 縮めた親は `animation` を持たないので切り抜いた絵も静止画 | 焼く |
| 5.1 | 外形は切り抜いた絵の範囲 | ClipViewBuilder・ClipShift・既存の `plan_extent` | `original`・ずれた位置 | 束縛の外形 |
| 5.2 | 重ならない・空は外形に数えない | ClipBinder | 束縛 `None` | 束縛の外形 |
| 5.3 | 当たり判定を変えない | （変更なし） | `collisions` は転記のまま | — |
| 5.4 | クリックの透過・`dump_surface` は合成の答え | （変更なし） | GPU の答えを読む今の道 | — |
| 6.1 | 映さないオプションの warn | OptionReader・ElementOptionIssue | `ElementOptionFault::NotDrawn` | 読み |
| 6.2 | 入れ子の面の `--clipping` は使わず warn | ElementOptionIssue・ClipShift | `NestedSurface`・`clip` は画像だけ | 読み・畳み込み |
| 6.3 | 記録しても描画を止めない | 全部 | 崩れは値・焼くと束縛は続ける | — |
| 7.1 | オプション無しはバイトで同じ（append だけの画像は描かれる例外） | 全部・AppendBake | 切り抜いた絵のエントリ 0 件・ずれ 0 | — |
| 7.2 | 決定論のテスト | テスト 4 本 | — | — |
| 7.3 | 合成の答えの画素で確かめる | `clip_warp_tests.rs` | WARP | 表示 |
| 7.4 | 対照つきの記録の捕捉 | `clip_tests.rs` | atlas の `log_capture` | 焼く |
| 8.1 | 台帳の注記（読む・切り抜いたまま動かす・古い注記） | 文書 | `assets.toml` | — |
| 8.2 | 台帳の注記（`--alpha` ほかは記録だけ） | 文書 | `assets.toml` | — |
| 8.3 | §8 に裁量の 1 節 | 文書 | `COMPAT_ARCHITECTURE.md` | — |
| 8.4 | §8 の既存の行の書き改め | 文書 | `COMPAT_ARCHITECTURE.md` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| OptionReader | parsers `element_options.rs` | オプションの並びから `--clipping` と使わない欄を読む | 1.1〜1.3, 2.1, 2.2, 2.4〜2.7, 6.1 | なし | Service |
| ElementOptionIssue | parsers `model.rs`・`decode.rs` | 崩れを `ShellIssue` で返す（見出し・element の番号・原文つき） | 2.4〜2.7, 6.1〜6.3 | OptionReader (P0) | State |
| ClipViewBuilder | atlas `clip.rs`・`lib.rs` | 切り抜いた絵のエントリ（動く絵はコマごと）と `Animation` を作って表の末尾へ足す・3.6 の記録 | 2.3, 2.5, 3.1, 3.2, 3.5, 3.6, 4.1, 4.2, 4.5, 4.6, 4.7, 5.1 | OptionReader (P0) | Service |
| ClipTable | atlas `table.rs` | 切り抜いた絵のエントリの索引と、コマを含む切り抜いた絵の番号の集合 | 3.3, 4.1, 4.5 | ClipViewBuilder (P0) | Service |
| ClipShift | compose `normalized.rs`・`fold.rs` | `NormalizedElement.clip` と位置のずれ | 3.2, 3.5, 5.1, 6.2 | OptionReader (P0)・`element_kind` (P1) | State |
| ClipBinder | compose `atlas_bind.rs` | `--clipping` の element定義を切り抜いた絵のエントリへ束縛 | 2.5, 3.3, 3.6, 4.1, 4.3, 4.4, 5.2 | ClipTable (P0) | Service |
| ClipLeaf | present `gpu_atlas.rs` | 切り抜いた絵（コマを含む）のエントリの葉を Crop 効果で記録 | 3.1, 4.1 | ClipTable (P0)・D2D Crop (P0) | Service |
| ClipDocs | `doc/` | 台帳と §8 | 8.1〜8.4 | — | — |

### 読み手（areka-parsers）

#### OptionReader

| Field | Detail |
|-------|--------|
| Intent | `ElementOptions` の原文から `--clipping` の値と、使わない欄を読む（純粋・失敗しない） |
| Requirements | 1.1, 1.2, 1.3, 2.1, 2.2, 2.4, 2.5, 2.6, 2.7, 6.1 |

**Responsibilities & Constraints**

- 原文を `,` で欄に分ける（欄は字句の段で前後の空白を切った後の原文・1.1）。`ElementOptions` の原文は変えない。
- `--` で始まる欄をオプションの名前とする。`--clipping` は ASCII の大文字小文字を区別しない完全一致で見分ける（1.3）。`-5` のような `-` 1 つで始まる欄は値。
- `--clipping` の値は直後に続く、`--` で始まらない欄の先頭から 4 つ（2.2）。4 つに足りなければその `--clipping` は書かれていないもの（`ClipTooFew`・2.4）。
- 値は `i64` として読み、読めない欄は 0（`ClipNotInteger`・2.7）。
- 4 つそろった `--clipping` が 2 つ以上なら最後のものを使う（`ClipRepeated`・2.6）。
- 使う矩形が空（左 ≥ 右・上 ≥ 下）なら `ClipEmpty`（2.5）。`clipping()` は空の矩形も `Some` で返し、描かない判断は下流がする（エントリを作らない・束縛しない）。
- `--clipping` とその 4 つの値でない欄（ほかのオプションの名前と値・どの名前にも続かない欄・4 つの後ろの余り）は `NotDrawn` として 1 行 1 件にまとめる（6.1）。
- 読みは意味の段（描くか・どこへ置くか）を持たない。綴りを型に起こす段で、`collisionex` の読みと同じ層の仕事（parser を転記層とする決まりの前例どおり）。

**Contracts**: Service [x]

##### Service Interface

```rust
/// element定義の `--clipping` の 4 つの値（画像の座標・左上を含み右下を含まない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementClip {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

impl ElementClip {
    /// 幅か高さが 0 以下。
    pub fn is_empty(&self) -> bool;
}

impl ElementOptions {
    /// 使う `--clipping`（4 つそろった最後のもの）。無ければ `None`。
    pub fn clipping(&self) -> Option<ElementClip>;
}

pub(crate) struct OptionReading {
    pub(crate) clip: Option<ElementClip>,
    /// 崩れと、その崩れで名指す原文（`NotDrawn` は使わない欄、ほかはオプションの並び全体）。
    pub(crate) faults: Vec<(ElementOptionFault, String)>,
}

pub(crate) fn read_options(text: &str) -> OptionReading;
```

- 事前条件: なし（どんな文字列でも読む）。
- 事後条件: `text` が空なら `clip == None`・`faults` は空（1.2）。同じ入力に同じ答え。
- 不変: `clipping()` は `read_options(as_str()).clip` と同じ。

**Implementation Notes**

- 欄を `,` で分け直すので、`[`〜`]` の中の `,` を字句の段が区切らなかった欄は分け直したときに 2 つになる。element定義のオプションにその書き方は無いので扱わない（`research.md` に記す）。

#### ElementOptionIssue

| Field | Detail |
|-------|--------|
| Intent | オプションの崩れを、見出し・element の番号・原文つきの `ShellIssue` で返す |
| Requirements | 2.4, 2.5, 2.6, 2.7, 6.1, 6.2, 6.3 |

**Responsibilities & Constraints**

- `decode_elements` が画像の element定義を 1 行積むたびに、オプションの原文が空でなければ `read_options` を通し、崩れを `Reading` の今の見出しで `ShellIssue::ElementOption` に起こす。`surface*` と `surface.append*` の両方の行が通る。
- ファイル名の欄が空でない半角の数字だけ（入れ子の面）で `--clipping` が在れば、`NestedSurface` を 1 件足す（6.2）。判定は `nesting.rs` の `element_kind` と同じ規則を読み手の側に持つ（`nesting.rs` は触らない）。
- 記録の重さは全部 `WARN`。記録を出すのは入口の今の繰り返し（`shell_target.rs` の `issues`）で、読み込み 1 回につき 1 件ずつ出る。崩れは値なので、描画は止まらない（6.3）。

**Contracts**: State [x]

##### State Management

```rust
pub enum ShellIssue {
    // 既存の variant …
    /// element定義のオプションの崩れ。`element` は element の番号、`text` は名指す原文。
    ElementOption {
        heading: String,
        element: u32,
        text: String,
        fault: ElementOptionFault,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementOptionFault {
    /// `--clipping` の値が 4 つに足りない（書かれていないものとして扱う）。
    ClipTooFew,
    /// `--clipping` の値に整数として読めない欄がある（0 として読む）。
    ClipNotInteger,
    /// 使う矩形の幅か高さが 0 以下（描かない）。
    ClipEmpty,
    /// `--clipping` が 2 つ以上（最後のものを使う）。
    ClipRepeated,
    /// サーフェスを置く element定義の `--clipping`（使わずに置く）。
    NestedSurface,
    /// areka が描画に映さない欄（使わない）。
    NotDrawn,
}
```

- 文言（`message_in(file)`）は「shell: {file} のブレス `{heading}` の element{element} のオプション `{text}` は{理由}ので{結果}」の形。

### 素材（areka-emo-atlas）

#### ClipViewBuilder

| Field | Detail |
|-------|--------|
| Intent | 切り抜いた絵のエントリ（親が動く絵ならコマごと）を、親の絵の頁の画素を共有したまま作り、表の末尾へ足す |
| Requirements | 2.3, 2.5, 3.1, 3.2, 3.5, 3.6, 4.1, 4.2, 4.5, 4.6, 4.7, 5.1 |

**Responsibilities & Constraints**

- `clip_uses(sets)`: 全部の組の全部の面の element定義のうち `clipping()` が空でない矩形を持つ行を、`(組, 相対パス, ElementClip, 見出し, element の番号)` の使い場所として並べる（空の矩形は 2.5 で読み手が記録済みなので数えない）。見出しは `surface` に面の記述子（`AppendTarget`）を `,` でつないだもの。
- `append_views`: 全部の鍵のエントリと置き場が決まった後に呼ぶ。使い場所の `(組, 相対パス, ElementClip)` の重複を除き、`(親の ElementId, ElementClip)` の昇順に、`PictureKind::Normal` の親と、在れば `PictureKind::Asis` の親の両方へエントリを作る。番号は表の末尾（動く絵のコマの後ろ）から、`(親, 矩形)` ごとに 0 番のコマの切り抜いた絵、続けて 1 番以降のコマの切り抜いた絵の順に振る。鍵の欄は親の `AtlasKey` を写す（コマの前例と同じ・`resolve` は親を返す）。
- エントリの算術（`view_entry(parent, clip)`・親の原寸 `W×H`・置き場 `p`）:
  - 交わり `I = [max(左,0), min(右,W)) × [max(上,0), min(下,H))`（右・下の端を含まない・2.3・3.5）。空なら `None`（エントリを作らない・3.6）。
  - `original = (I の幅, I の高さ)`（はみ出した帯を含まない・3.5・5.1）。
  - 親の `p` が在れば、親の切り詰めた範囲 `B = [tx, tx+uw) × [ty, ty+uh)` と `I` の交わり `V` を取る。`V` が空なら `placement = None`（全透明の切り抜いた絵・外形には数える）。在れば `placement = { page: p.page, uv_rect: (uv.x + V.x0 − tx, uv.y + V.y0 − ty, V の幅, V の高さ), trim_offset: (V.x0 − I.x0, V.y0 − I.y0) }`（画素は写さない・3.1・3.2）。
- 動く絵の親（`animations` に親の `Animation` が在る・0 番のコマが親）の切り抜き（4.1・4.6）:
  - `Animation.frames` の k 番のコマのエントリそれぞれに、同じ矩形で `view_entry` を当てる（k 番のコマの切り抜いた絵は k 番のコマの `placement` から作る）。コマは `animated::load` が見出しと同じ寸法であることを確かめて通すので（寸法の違うコマが在れば動く絵として読まずに 1 枚へ縮める）、どのコマの `original` も同じ `W×H` で、交わり `I` と切り抜いた絵の `original` はどのコマも同じになる。ゆえに `I` が空ならどのコマも空（その使い場所はエントリを作らない・3.6）、空でなければどのコマにもエントリができ、コマの枚数は親と同じになる。
  - k 番のコマの描く範囲が `I` と重ならないときは、そのコマの切り抜いた絵を `placement = None`（全透明のコマ）にし、順と待ち時間を保つ（4.6）。動く絵の透明なコマを正当な 1 コマとする今の前例と同じで、記録は出さない。
  - 0 番のコマの切り抜いた絵に、`Animation { frames: [0 番の切り抜いた絵, 1 番の切り抜いた絵, …], delays_ms: 親の写し, loop_count: 親の写し }` を登記する（`with_frames` の契約: 0 番のコマが自分自身・2 枚以上・待ち時間と同じ数・表の内）。`film::check` の「どのコマの原寸も 0 番と同じ」も構造の上で満たす。
  - `asis` 用の親が動く絵なら、`asis` 用の親にも同じ形で作る（`asis` 用の絵のコマは `PendingFrames` で同じく末尾に並ぶ・今の前例）。
- 動く GIF の親は今までどおり 1 枚目だけで、`animation` を持たないので、切り抜いた絵も静止画（4.2）。上限を越えて 1 枚へ縮めた動く絵の親も `animation` を持たないので、縮めた 1 枚を切り抜いた静止画になる（4.7）。上限の判定は今どおり鍵ごとに元の動く絵で行い（`animated::load`・触らない）、切り抜いた絵のエントリは画素を持たないので使った量に足さない。
- 記録（`Records::Emit` のときだけ・焼くのは読み込みにつき 1 回）:
  - 交わりが空の使い場所ごとに `warn!`（`dir`＝組の基準のフォルダ・`heading`・`element`・`clip`・`image_w`・`image_h`・文言は「surfaces.txt の…切り抜きの矩形が画像と重ならないので描かない」）（3.6）。動く絵でも `I` はどのコマも同じなので、使い場所ごとに 1 件（コマごとには出さない）。
  - 親が焼けていない（読めずに脱落した）使い場所は何もしない（脱落は既に `error!` で記録される）。
- 見出しの組み立て: `AppendTarget` は `#[non_exhaustive]` なので、知らない形は `Debug` の綴りで書く枝を持つ（`Single`→`N`・`Range`→`a-b`・`Exclude`→`!N`・`ExcludeRange`→`!a-b`）。原文の空白は再現しない（設計の討議の決め 4）。

**Contracts**: Service [x]

```rust
pub(crate) struct ClipUse<'a> {
    pub(crate) set: u32,
    pub(crate) rel_path: &'a str,
    pub(crate) clip: ElementClip,
    pub(crate) heading: String,
    pub(crate) element: u32,
}

pub(crate) fn clip_uses<'a>(sets: &'a [SurfaceSet<'a>]) -> Vec<ClipUse<'a>>;

/// 親のエントリから切り抜いた絵のエントリ。交わりが空なら `None`。
pub(crate) fn view_entry(parent: &AtlasEntry, clip: ElementClip) -> Option<AtlasEntry>;

pub(crate) struct ClipViews {
    /// `(親, 矩形) → 0 番のコマの切り抜いた絵`（静止画の親ならその切り抜いた絵）。
    pub(crate) index: Vec<((ElementId, ElementClip), ElementId)>,
    /// 切り抜いた動く絵の `Animation`（鍵は 0 番のコマの切り抜いた絵）。
    pub(crate) animations: Vec<(ElementId, Animation)>,
}

/// 切り抜いた絵のエントリ（動く絵はコマごと）を `keys`・`entries` の末尾へ足す。
/// `animations` は `append_frames` が返した動く絵の親の並び。
pub(crate) fn append_views(
    sets: &[SurfaceSet<'_>],
    uses: &[ClipUse<'_>],
    keys: &mut Vec<AtlasKey>,
    entries: &mut Vec<AtlasEntry>,
    animations: &[(ElementId, Animation)],
    records: Records,
) -> ClipViews;
```

- 事後条件: 使い場所が 0 件なら `keys`・`entries` は変わらず、返す `index`・`animations` は空（7.1）。同じ入力に同じ番号（決定論）。
- `bake_core` は `ClipViews.animations` を動く絵のコマの `Animation` に続けて `with_frames` へ渡し（`with_frames` の今の `assert!` がそのまま契約を確かめる）、`index` を `with_clips` へ渡す。

#### ClipTable

| Field | Detail |
|-------|--------|
| Intent | `(親の ElementId, ElementClip)` から切り抜いた絵のエントリを引く索引と、コマを含む切り抜いた絵の番号の集合 |
| Requirements | 3.3, 4.1, 4.5 |

**Contracts**: Service [x]

```rust
impl AtlasTable {
    /// 切り抜いた絵のエントリの索引を足す（`bake` の入口・テストの入口）。
    /// 切り抜いた動く絵の `Animation` は先に `with_frames` で登記しておく。
    pub fn with_clips(self, views: Vec<((ElementId, ElementClip), ElementId)>) -> Self;
    /// 【構築時のみ】親 `parent` を `clip` で切り抜いた絵（動く絵なら 0 番のコマの切り抜いた絵）。
    /// 重ならない・作っていないなら `None`。
    pub fn clipped(&self, parent: ElementId, clip: ElementClip) -> Option<ElementId>;
    /// 切り抜いた絵のエントリか（コマの切り抜いた絵を含む・表示が葉の記録を分ける）。
    pub fn is_clipped_view(&self, id: ElementId) -> bool;
}
```

- 欄 `clipped: Arc<HashMap<(ElementId, ElementClip), ElementId>>` と `views: Arc<HashSet<ElementId>>` を持つ（既定は空・`Clone` は `Arc` の写しのまま）。
- `views` は索引の答えと、その答えの `animation` の全部のコマ（`with_frames` で登記済み）の和。`with_clips` が表から組むので、引数は索引だけで足りる。
- 切り抜いた動く絵の `Animation` は動く絵のコマと同じ `animations` の欄に入る。`animation(id)` は 0 番のコマの切り抜いた絵に `Some`、1 番以降のコマの切り抜いた絵に `None` を返す（親とそのコマの今の答えと同じ形）。
- `with_clips` は番号が表の内であることを `assert!` する（コマの前例と同じ契約違反の扱い）。

### 合成（areka-emo-compose）

#### ClipShift

| Field | Detail |
|-------|--------|
| Intent | 正規化した element定義に切り抜きの矩形を持たせ、はみ出しのずれを位置に足す |
| Requirements | 3.2, 3.5, 5.1, 6.2 |

**Responsibilities & Constraints**

- `NormalizedElement.clip: Option<ElementClip>`。`normalize_element` は `element_kind(&path) == ElementKind::Image` のときだけ `element.options.clipping()` を入れる（入れ子の面は `None`・6.2）。
- 位置: `clip` が在れば `Transform::translate(X + max(0, −左), Y + max(0, −上))`（`0.saturating_sub(左).max(0)` と飽和の足し算・`i64::MIN` でも溢れない）。切り抜いた絵の左上は交わりの左上なので、この位置で画像の座標 `(左, 上)` が X・Y に来る（3.2・3.5）。無ければ今どおり `(X, Y)`（7.1）。
- `base_image.rs` の土台の絵は `clip: None`。

**Contracts**: State [x]

```rust
pub struct NormalizedElement {
    pub layer: u32,
    pub path: ElementPath,
    pub transform: Transform,
    pub method: ComposeMethod,
    pub kind: ElementKind,
    /// `--clipping` の矩形（画像の element定義だけ）。
    pub clip: Option<ElementClip>,
}
```

#### ClipBinder

| Field | Detail |
|-------|--------|
| Intent | `clip` を持つ element定義を、切り抜いた絵のエントリへ束縛する |
| Requirements | 2.5, 3.3, 3.6, 4.1, 4.3, 4.4, 5.2 |

**Responsibilities & Constraints**

- `bind_atlas` の画像の枝: 親 `id = atlas.resolve(set, path)` を引いた後、`clip` が在れば `atlas.clipped(id, clip)` を束縛にする。`None`（空の矩形・重ならない）なら束縛は `None` で、`debug!`（「切り抜いた絵が無い・読み込みで記録済み」）を残す。
- `asis` 用の絵: `atlas.resolve_asis(set, path)` が在れば `atlas.clipped(asis_id, clip)` を引き、`AsisPictures` に `切り抜いた絵 → asis 用の切り抜いた絵` を足す。両方が `animation` を持つときは、今の親の前例と同じく、コマの切り抜いた絵どうしを `zip` で対応に足す（片方が 1 枚へ縮んでいれば足さない・今の前例のまま）。
- 束縛が切り抜いた絵のエントリなので、計画（`original` と `placement`）・外形（`original`）・`replace` の範囲（`original`）・画素の数え（`plan_cap.rs`）は今の形のまま「1 枚の元画像」として扱う（3.3・3.4・5.1）。束縛が `None` の element定義は描かれず外形に数えない（5.2）。
- 切り抜いた動く絵: 束縛の後に走る `film::decompose`（`film.rs`・触らない）は `atlas.animation(束縛した番号)` を引くので、0 番のコマの切り抜いた絵の `Animation` を見つけ、その element定義を子（`FilmId` は切り抜いた絵の番号）へ替える。子の原寸は切り抜いた絵の `original`、コマは切り抜いた絵の番号の列、待ち時間と繰り返し回数は親の写しなので、切り抜いた絵が元の動く絵と同じ順と待ち時間で動く（4.1）。
- 同じ絵を切り抜き無しで指す element定義と `import`（`import.rs` は `atlas.resolve` で親を引く）は親へ束縛するので、今までどおり全体が切り抜かずに動く（4.3・4.4）。親の子と切り抜いた絵の子は `FilmId` が違う別の子になる。

**Contracts**: Service [x]（既存の `pub(crate) fn bind_atlas(world: &mut World, atlas: &AtlasTable, set: SetId)` の中の分岐。署名は変えない）

### 表示（areka-emo-present）

#### ClipLeaf

| Field | Detail |
|-------|--------|
| Intent | 切り抜いた絵のエントリ（コマの切り抜いた絵を含む）の葉を、縁の外を透明として補間する形で記録する |
| Requirements | 3.1, 4.1 |

**Responsibilities & Constraints**

- `leaf_with`: `atlas.is_clipped_view(element)` のとき（切り抜いた動く絵のどのコマも含む）だけ、頁の絵を入力にした Crop 効果（`D2D1_CROP_PROP_RECT`＝`uv_rect`・`D2D1_CROP_PROP_BORDER_MODE`＝`D2D1_BORDER_MODE_SOFT`）の出力を、`trim_offset − uv の左上` だけずらして `DrawImage`（`LINEAR`・`SOURCE_OVER`）で記録する。ほかの絵は今の `DrawBitmap` のまま（7.1）。
- 理由: `DrawBitmap` の元の矩形は拡大の下で矩形の外の画素も補間に使う。通常のエントリは詰めの透明の余白が受けるが、切り抜いた絵のエントリは同じ絵の矩形の外の画素が隣にあるので、125%・150% の拡大で矩形の外の色が縁に出る（3.1 に反する）。Crop 効果の柔らかい縁は外を透明として扱うので、切り抜いた大きさの画像ファイルを置いたときと同じ縁になる。
- `placement` が `None` の切り抜いた絵（重ならないコマ・4.6）は、今の `leaf_with` の早い戻りのまま空の葉になる。
- 葉は今までどおり `ElementId` ごとに 1 度だけ記録し、直した葉（`toned_leaf`）も同じ葉から作る。
- 失敗（効果を作れない）は今の記録の失敗と同じく `device_err` で `Err` を返す（黙らない）。

## Data Models

### Domain Model

- **ElementClip**（値）: 画像の座標の矩形。左・上を含み右・下を含まない。空は描かない。
- **切り抜いた絵のエントリ**（`AtlasEntry`）: 親の絵の頁の画素を共有し、`original` は交わりの大きさ、`placement` は交わりの中の切り詰めた範囲。親とは `(親の ElementId, ElementClip)` で 1 対 1。
- **切り抜いた動く絵**: 親が動く絵なら、親の k 番のコマを同じ矩形で切り抜いたエントリが k 番のコマになり、0 番のコマの切り抜いた絵が `Animation`（待ち時間・繰り返し回数は親の写し）を持つ。
- 不変:
  - 切り抜いた絵のエントリが `animation` を持つのは、親が `animation` を持つときの 0 番のコマの切り抜いた絵だけ。そのコマの枚数・待ち時間・繰り返し回数は親と同じ。
  - 1 つの切り抜いた動く絵のどのコマの `original` も同じ（交わりの大きさ）。`placement` はコマごとで、重ならないコマは `None`。
  - 切り抜いた絵のエントリの `AtlasKey` は親と同じで、番号は親より大きい（`resolve` は親を返す）。
  - オプションの無いシェルでは切り抜いた絵のエントリは 0 件。

### Logical Data Model

```mermaid
graph LR
    Key[AtlasKey set rel_path kind] --> Parent[parent ElementId]
    Parent --> Frames[frames tail]
    Parent --> View[clipped view ElementId]
    Clip[ElementClip] --> View
    Frames --> ViewFrames[clipped frame views tail]
    View --> ViewFrames
    View --> Page[shared page pixels]
    Parent --> Page
```

- 表の番号の並び: 通常の絵（組・相対パスの昇順）→ `asis` 用の絵 → 動く絵の 2 枚目以降のコマ → 切り抜いた絵（親の番号・矩形の昇順。`(親, 矩形)` ごとに 0 番のコマの切り抜いた絵、続けて 1 番以降のコマの切り抜いた絵）。

## Error Handling

### Error Strategy

| 場面 | 扱い | 記録 | 出す所 |
|------|------|------|--------|
| 値が 4 つに足りない（2.4） | `--clipping` を書かれていないものとする | `warn!` 1 件 | 入口の `issues`（読み手の値） |
| 数でない値（2.7） | 0 として読む | `warn!` 1 件 | 同上 |
| 空の矩形（2.5） | 描かない・外形に数えない | `warn!` 1 件 | 同上 |
| 重複（2.6） | 最後のものを使う | `warn!` 1 件 | 同上 |
| 入れ子の面（6.2） | 切り抜かずに置く | `warn!` 1 件 | 同上 |
| 映さない欄（6.1） | 使わない | `warn!` 1 行 1 件 | 同上 |
| 画像と重ならない（3.6） | 描かない・外形に数えない | `warn!` 使い場所ごとに 1 件 | 焼く段（`Records::Emit`） |
| 切り抜いた動く絵のコマが矩形と重ならない（4.6） | 全透明のコマとして順と待ち時間を保つ | なし（動く絵の透明なコマは正当な 1 コマ・今の前例） | — |
| 動く絵が上限で 1 枚へ縮んだ（4.7） | 縮めた 1 枚を切り抜いた静止画 | 既存の `bake: 動く絵が上限を超えたので 1 枚だけ読みます` の `warn!` | 焼く段（既存） |
| 切り抜いた動く絵を分解しない（待ち時間の合計 0 など・親と同じ答え） | 0 番のコマの切り抜いた絵の静止画 | 既存の seriko の分解しなかった絵の `warn!`（設計の討議の決め 5） | seriko の表（既存） |
| 親が焼けていない | 描かない | 既存の脱落の `error!` | 入口（既存） |
| 束縛で切り抜いた絵が無い | 描かない | `debug!`（記録済みの再掲） | 束縛 |
| Crop 効果を作れない | その葉の記録を失敗にする | 既存の `device_err` | 表示 |

- どの崩れでも、ほかの element定義と面の描画は止めない（6.3）。

## Testing Strategy

### Unit Tests（決定論）

- `element_options_tests.rs`（parsers）:
  - 1.1・1.2: `--clipping,10,10,50,50,--alpha,128` の原文が `ElementOptions` に残る・空の並びは崩れ 0 で `clipping()` が `None`。
  - 1.3: `--Clipping`・`--CLIPPING` が `--clipping` と同じ矩形になり、崩れを出さない。
  - 2.1・2.2: `--clipping,100,100,300,300,--alpha,128` は矩形 (100,100,300,300) と `NotDrawn`（`--alpha,128`）。
  - 2.4: `--clipping,100,100,300` は `clipping()` が `None` と `ClipTooFew`。`--clipping,100,100,300,--alpha,128` も不足。
  - 2.5・2.6・2.7: `300,100,100,300` は `ClipEmpty`・2 つの `--clipping` は後のものと `ClipRepeated`・`100,a,300,300` は (100,0,300,300) と `ClipNotInteger`。
  - 6.1: `--clipping,1,2,3,4,5` の余り `5`、`--source,x`、未知の `--foo` が `NotDrawn` の 1 件の原文に入る。
  - 6.2: ファイル名の欄が `20` の行の `--clipping` は `NestedSurface`。
  - `parse_all` を通して、`ShellIssue::ElementOption` の見出し・element の番号・原文が行のとおり（`surface0,1` と `surface.append5` の両方）。
- `clip_tests.rs`（atlas）:
  - `view_entry` の算術: 切り詰めの無い親・切り詰めた親（`trim_offset` が在る）・右下のはみ出し（SSP の面 2 の 300..500 on 400 → 100×100）・左上のはみ出し（負の左・上）・重ならない（`None`）・交わりが全透明（`placement == None`・`original` は在る）・`asis` の親（2.3・3.5・3.6）。
  - `bake` に `MemoryDecoder` を渡し、切り抜いた絵のエントリが表の末尾にコマの後ろで並び、同じ `(絵, 矩形)` は 1 つに共有され、矩形違いは別の番号になる（4.5）。
  - 切り抜いた動く絵（4.1）: N コマの APNG を `--clipping` で使うと、`animation(切り抜いた絵)` が N コマで、待ち時間と繰り返し回数が親と同じ、k 番のコマが親の k 番のコマを同じ矩形で `view_entry` した答えと一致し、どのコマの `original` も同じ。`animation(親)` は今のまま（切り抜き無しの使い方の答えは変わらない）。
  - 重ならないコマ（4.6）: 1 番のコマだけ矩形の外に描く画素を置いた APNG で、1 番のコマの切り抜いた絵が `placement == None`・`original` は交わりの大きさで、コマの順と待ち時間が保たれる。
  - 動く GIF と上限（4.2・4.7）: 動く GIF の切り抜いた絵は `animation` が `None`。`AnimationLimits` を小さくして親を 1 枚へ縮めた APNG の切り抜いた絵は `animation` が `None` で、縮めた 1 枚を切り抜いた答えになる。
  - `asis` の親が動く絵なら `asis` 用の切り抜いた絵も同じ枚数の `animation` を持つ。
  - 7.1: 切り抜きの無い入力で、表の長さ・鍵・エントリが変わらない（既存の `emo2_golden.rs` はそのまま緑）。

### Integration Tests（決定論）

- `clip_bind_tests.rs`（compose・`plan_test_support` の `bake_atlas` で焼いた表）:
  - 束縛が切り抜いた絵のエントリで、`transform` が `(X + max(0,−左), Y + max(0,−上))`（3.2・3.5）。
  - 外形: 600×600 の土台なしで `q.png`（400×400）を `--clipping,100,100,300,300` で (0,0) に置いた面の外形が 200×200、重ならない矩形と空の矩形の element定義は外形に数えない（5.1・5.2）。
  - 切り抜いた動く絵（4.1）: `--clipping` の element定義が `Film` に替わり、その子の `FilmSheet` のコマが切り抜いた絵の番号の列・待ち時間が親と同じ・原寸が交わりの大きさ。
  - 同じ APNG を切り抜き無しの element定義と `--clipping` の element定義が指す面で、両方が `Film` に替わり、前者の子は親の全体（親の番号の列・原寸は元の大きさ）、後者の子は切り抜いた絵で、`FilmId` が違う（4.3）。`import` の行は親の動く絵の列（切り抜かない）へ解ける（4.4）。
  - 動く GIF・上限で縮めた APNG の `--clipping` の element定義は `Film` に替わらず、切り抜いた静止画に束縛される（4.2・4.7）。
  - `replace` の `--clipping` の element定義の計画の項の範囲が `(X, Y, 交わりの大きさ)`（3.4・SSP の面 16）。
  - `asis` の `--clipping` の element定義が `asis` 用の切り抜いた絵で描かれる。動く絵なら `AsisPictures` がコマの切り抜いた絵どうしを対応させる。
  - 入れ子の面の element定義の `clip` は `None`（6.2）。
- 記録（7.4・atlas の `log_capture`）: 重ならない矩形の `warn!` が使い場所ごとに 1 件（動く絵でもコマごとには出ない）。対照として同じ捕捉で既存の `bake:` の `warn!`（全透明の絵）が 1 件出ることを同時に確かめ、「出ていない」の主張（切り抜きの無い入力では 0 件）が捕捉 0 件で緑にならないようにする。

### 画素の檻（WARP・`clip_warp_tests.rs`）

- 3.1・3.2・7.3: `q.png`（赤・緑・青・黄の 4 区画）を `--clipping,100,100,300,300` で (100,100) に置いた合成の答えの画素が、(100..300, 100..300) にだけ在り、色の区画の位置が SSP の面 1 と同じ。
- 3.3: 同じ答えが、切り抜いた絵と同じ大きさの画像ファイルを (100,100) に置いた合成の答えとバイトで一致する（`overlay`・`reduce`〔SSP の面 13〕・`replace`・`asis`・`blend-multiply` の 5 語・拡大 1.0）。
- 3.5: 右下のはみ出し（面 2）と左上のはみ出しで、重なる部分だけが位置を保って出る。
- 3.1（拡大）: 矩形の外の隣を純な緑、矩形の中を純な赤にした絵を 1.25・1.5 で描き、緑の成分を持つ画素が 0 であること（Crop 効果の縁）。対照として同じ絵を切り抜き無しで描くと緑の画素が在ること。
- 4.1: 0 番と 1 番のコマで矩形の中の色が違う 2 コマの APNG を `--clipping` で置き、子のコマを 0 番と 1 番に合わせた（`presenter_test_support` の今の `set_film` の形）合成の答えが、それぞれのコマを切り抜いた期待の画素（矩形の中のそのコマの色が X・Y に出て、矩形の外は出ない）と一致する。

## Performance & Scalability

- 切り抜いた絵のエントリは画素を持たない（頁は共有）。詰めと頁の数は変わらない。エントリの数は `(組, 相対パス, 矩形)` の種類の数×親の種類（最大 2）×コマの枚数（静止画は 1）。
- 切り抜いた動く絵は画素を持たないので、動く絵の画素の上限の判定（元の動く絵の全コマで数える・今のまま）は変わらない。表示の葉はコマの切り抜いた絵ごとに 1 度だけ記録する（親のコマと同じ数）。
- 差分の描き直しの範囲は、絵の節の大きさが切り抜いた大きさになる（大きな 1 枚から部品を多く切るシェルでも、描き直しは部品の大きさで済む）。

## Risks

- **Crop 効果と `DrawBitmap` の等倍の答え**: 3.3 の檻は、切り抜いた絵（Crop 効果の道）と、同じ大きさの画像ファイル（`DrawBitmap` の道）の答えを拡大 1.0 でバイトで比べる。整数の位置の等倍ではどちらも画素の写しになる見込みだが、効果の道が途中の面を挟んで丸めが変わるときは、檻を「3.1・3.2 の画素の位置と色の一致」へ落とし、差を `research.md` に記す（実装の最初のタスクで WARP で確かめる）。
- **合成の色空間 F16**: 直した葉（`toned_leaf`）は葉の command list を効果に通すので、Crop 効果を含む葉も同じ道を通る。F16 の WARP の檻を 1 つ足して確かめる。
- **拡大の下の縁（Crop 効果）**: 葉は 96 DPI の command list に記録され、拡大は wintf の Visual の描画でかかる。D2D が世界の変換を入力の頁の絵の側で当てると、LINEAR の補間で矩形の外の画素が混ざってから Crop が切るので、`D2D1_BORDER_MODE_SOFT` でも縁に外の色が残るおそれがある（設計の検証の重大な指摘 1）。手当て: 表示の最初のタスクで WARP の檻（1.25・1.5 の拡大で矩形の外の色が 0・対照つき、1.0 で同じ大きさの画像ファイルとバイトで一致、動く絵はコマごと）を先に立てる。檻が赤なら、切り抜いた絵ごとに GPU の `CopyFromBitmap` で透明の余白つきの専用のビットマップを作る形へ替え、差と理由を `research.md` に記す（CPU で画素を切り出す形は採らない）。

## 設計の討議の決め（2026-12-03・開発者が承認）

1. **拡大の下の縁**: Risks の「拡大の下の縁（Crop 効果）」のとおり、WARP の檻を先に立て、赤なら GPU の専用ビットマップへ替える。
2. **`surface.append*`ブレス**: 焼く一覧に `surface.append*`ブレスの画像の element定義を足す（AppendBake・`shell_target.rs` の数行）。`surface.append*`ブレスの `--clipping` も切り抜いて描き、`surface.append*`ブレスにだけ出る画像が描かれない既存の穴も一緒に直す。要件 7.1 に「`surface.append*`ブレスにだけ出る画像は描かれるようになる」例外を足した。並走の `balloon-webp-names` へ触る行を知らせて調整する。
3. **最後の `--clipping` の値が足りないとき**: 足りない `--clipping` は書かれていないもの（2.4）として扱い、その前の 4 つそろった `--clipping` を使い、足りない方に `ClipTooFew` を出す。`ClipRepeated` は 4 つそろった `--clipping` が 2 つ以上のときだけ出す。SSP では測っていない（`research.md` に記す）。
4. **焼く段の記録（3.6）の見出し**: 面の記述子から `surface0,1` の形に組み立て、ファイルは文言の `surfaces.txt` と組の基準のフォルダ（`dir`）で示す。原文の空白は再現しない。
5. **分解されない切り抜いた動く絵の `warn!` が子ごとに出ること**: 受け入れる（子 1 つに 1 件・黙る道は無い）。`film.rs` でまとめる案と、切り抜いた動く絵の `Animation` を登記しない案は採らない。

### 決めの前の記録（Open Questions）


1. **最後の `--clipping` の値が足りないとき**。仮定: 足りない `--clipping` は書かれていないもの（2.4）なので、その前の 4 つそろった `--clipping` を使い、足りない方に `ClipTooFew` を出す。2.6 の `ClipRepeated` は 4 つそろった `--clipping` が 2 つ以上のときだけ出す。SSP では測っていない。
2. **`surface.append*` の行の `--clipping`**（設計の討議の決め 2 で置き換えた・以下は決めの前の仮定）。今の入口（`shell_target.rs`・触らない）は `surface*` の行の絵だけを焼く一覧に渡すので、`surface.append*` だけに在る絵は切り抜きの有無にかかわらず焼かれない（既存の穴）。仮定: 本仕様の境界の外とし、切り抜いた絵のエントリは焼く一覧に在る行からだけ作る。`surface.append*` だけに在る `(絵, 矩形)` の element定義は束縛で `debug!` を残して描かない。焼く一覧に `surface.append*` の行を足す直しは別に起票する（`/kiro-discovery`）。
3. **焼く段の記録（3.6）の「見出し」と「ファイル」**。焼く段は原文の見出しを持たないので、面の記述子から `surface0,1` の形に組み立て、ファイルは文言の `surfaces.txt` と組の基準のフォルダ（`dir`）で示す。仮定: これで要件の「シェルのファイル・サーフェスの見出し」を満たすとする（原文の空白は再現しない）。
4. **同じ動く絵を切り抜き無しと `--clipping` の両方で使い、その動く絵が分解されない（待ち時間の合計 0 など）とき、seriko の「動く絵を分解しないので動かさない」の `warn!` が同じ相対パスで 2 件以上（親と、切り抜きの矩形ごとに 1 件）出る**。切り抜いた動く絵は親と別の子（`FilmId` が違う）なので、`film::decompose` の分解しなかった絵の一覧に親と切り抜いた絵（矩形ごと）が 1 件ずつ載り、seriko の表（`table.rs`・並走の持ち物で触らない）が 1 件ごとに出す。待ち時間と原寸の検査の答えは親と切り抜いた絵で必ず同じ。仮定: 受け入れる（子 1 つに 1 件で、黙る道は無い）。`film.rs` で相対パスごとに 1 件へまとめる案は、`film.rs` を触らない境界を崩すので採らない。切り抜いた動く絵の `Animation` を登記しない案は、切り抜きだけで使うときに記録が 1 件も出なくなる（ログの無い失敗の経路）ので採らない。
