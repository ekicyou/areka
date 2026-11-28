# 設計: extent-element-offset

## Overview

**目的**: 面ごとの外形（合成した絵の大きさ＝それを受け取る描画面と窓の大きさ）が、画像の element定義と動く絵の子の element定義の X,Y を数えるようにする。これで、描く命令が絵を置く範囲と外形が食い違わなくなり、ベースの外へはみ出す絵が記録なしに D2D の描き先の大きさで切られる不具合が無くなる。

**利用者**: シェルの作者と利用者。element定義でベースの外へはみ出す位置に置いた絵が、そのまま描かれる。

**変わること**: `crates/areka-emo-compose/src/plan_extent.rs` の `compute_extent_limited` の中で、画像と動く絵の子の寄与を数える 1 行が element定義の X,Y を足すようになる。子のサーフェスの element定義・pattern定義の X,Y・シェル全体の外形・描く命令・窓の側は変えない。規則は `doc/COMPAT_ARCHITECTURE.md` §8 に 1 行で書き、決定論テストで固定し、検体の窓の大きさを実際の外形の算出で測り直して記録する。

### Goals

- 外形の規則を「element定義と、`always`・純 `bind` の pattern定義について、描く命令が絵を置く範囲を外形が数える」の 1 文にそろえ、§8 に書き残す（1.1〜1.6）。
- 画像の element定義・入れ子の子の中の element定義・動く絵の子の element定義の X,Y を外形に数える（2.1〜2.3）。
- 描く命令の置く範囲の右端・下端が外形の内に収まることを決定論テストで固定する（2.4・6.4）。
- 検体での外形の変化を本物の算出の道で測り、期待値の書き換えの理由とともに記録する（5.1〜5.4）。
- 表示の側の GPU のテストの全透明の敷き物を外し、同じ画素の答えになることを確かめ直す（6.6）。

### Non-Goals

- 描く命令の位置（`plan.rs` の `push_static_element_ops`）。今のまま正しく、`plan.rs` には触らない。
- 描画メソッド・element定義のオプション（`--clipping` は `element-clipping-option`、`--scaling` の描画は範囲外）・動く絵の再生・`import` の画像（`animated-image-import`）。
- 外形の原点と窓の位置の決め方（外形の左上は段の原点 (0,0) に固定のまま）・当たり判定の領域（collision定義）・シェル全体の外形（`plan_bounds.rs`）。
- 原点より左上で切る分の記録（2026-11-28 の裁定で足さない）。
- 行列の変換の外接矩形の算出（後の spec。今は平行移動しか作らない）。

## Boundary Commitments

### This Spec Owns

- 面ごとの外形（`compute_extent_limited`・`build_extents`）が、画像の element定義と動く絵の子の element定義の X,Y をどう数えるかの規則と、その 1 行の実装。
- その規則の文（`doc/COMPAT_ARCHITECTURE.md` §8 の本 spec の行）と、上流の完了 spec の要件の読みの整理（同じ行の中）。
- 規則を固定する決定論テスト（新しいテストのファイル 1 本）と、規則のために動く既存の期待値の書き換え（`plan_extent_film_tests.rs` の 1 か所）。
- 表示の側の GPU のテスト `screen_offscreen_gpu_tests.rs` の敷き物の除去。
- 検体の外形の測り直しと期待値の書き換えの記録（本 spec の `research.md`）。

### Out of Boundary

- `plan.rs`（命令の側・`Extent` の型と説明・`build_plan` の失敗の分類）。`Extent` の説明は既に「配置オフセット＋原寸」と書いてあり、直す要が無い。
- `plan_bounds.rs`（シェル全体の外形。既に element定義の X,Y を数えている）・`outline_walk.rs`（走査の型。累積・循環・予算・覚えはそのまま使う）。
- `plan_test_support.rs`・`log_firing_tests.rs`（C29 の約束で触らない。前者は使うだけで、`FoldSnapshot` は使わない）。
- 表示（`areka-emo-present` の `presenter/show.rs`・`offscreen.rs`）・配置の採寸（`areka-placement` の `measure.rs`）・オフラインの書き出し（`crates/areka/src/offline_dump/`）の本番のコード。どれも `DrawPlan.extent` を受け取るだけで、自分で外形を計算し直さない。
- 外形の上限 `MAX_EXTENT`・`MAX_AREA` の値。
- 完了 spec の文書（`.kiro/specs/completed/` の下）。上書きの記録は §8 の行に置く（OPEN QUESTION 4）。

### Allowed Dependencies

- `plan_extent.rs` は今の依存（`outline_walk::{walk, Outline, Step}`・`NormalizedElement.transform.offset()`・`AtlasTable::entry(..).original`・`EmoWorld::film_sheet(..).original`）だけを使う。新しい依存も新しい型も足さない。
- 新しいテストのファイルは `plan_test_support.rs` の既存の公開の支え（`elem`・`surface`・`surface_with_anims`・`bind_anim`・`shell_of`・`bound_world`・`bake_gray`・`bake_atlas_sized`・`ops_and_extent`・`insert_stills`・`insert_film`・`bake_films_and_bind`・`solid`）と `super::*` を使うだけ。
- 検体の測り直しは `sample-ghost-kit`（emo-present の dev-dependency に既にある）と emo-present の公開の口（`load_shell_target`・`ShellTarget`）と emo-compose の公開の口（`Composer::plan` → `DrawPlan.extent`）だけを使う。

### Revalidation Triggers

- 外形の規則の文（§8 の本 spec の行）が変わるとき: 下流の `animated-image-import`・`element-clipping-option`・`seriko-interval-combinations` は同じ規則の上に乗るので確かめ直す。
- element定義ごとの行列の変換が入るとき: 外形・シェルの外形（`plan_bounds.rs`）・当たりの取り込み（`hit_import.rs`）が同じ所で `offset()` から変換の外接矩形へ移る。そのとき、新しいテストのファイルの「命令の置く範囲」の助け（平行移動であることを確かめてから offset＋原寸を取る）が赤になるので、助けを外接矩形へ直す。
- 外形を受け取る側（表示の窓・描画面・配置の採寸・オフラインの書き出し）が外形を自分で計算し直すようになるとき。

## Architecture

### Existing Architecture Analysis

- 外形は束縛のとき（`EmoWorld::bind_atlas` の最後）に `build_extents` が全部の面について 1 度だけ求め、面の表（`SurfaceExtents`）に置く。合成のたびの `build_plan` はその値を引くだけで、`DrawPlan.extent` にそのまま入る。
- 走査は `outline_walk::walk` をシェル全体の外形（`plan_bounds.rs`）と共有する。段の答えは「その面の原点からの相対の右下」で、段が終わると親の原点へ (x,y) ずらして重ねる（`Outline::merge`）。根では右下を `max(0)` で切り、原点 (0,0) を左上に固定する。
- 今の食い違い（`plan_extent.rs` 166〜168 行目）: 画像と動く絵の子の寄与だけが `Outline::merge(&mut max, Some((w, h)), 0, 0)` で X,Y を渡していない。同じ関数の子のサーフェスの枝（142〜150 行目）と pattern定義の枝（206〜211 行目）、シェル全体の外形（`plan_bounds.rs` 126・146 行目）、描く命令（`plan.rs` 267〜271 行目）は、どれも `element.transform.offset()`（または pattern の x,y）を足している。

### Architecture Pattern & Boundary Map

```mermaid
flowchart LR
    Fold[fold 面の表] --> Bind[bind_atlas]
    Bind --> Extents[build_extents plan_extent.rs]
    Extents --> Table[SurfaceExtents]
    Table --> Plan[build_plan plan.rs]
    Ops[push_static_element_ops plan.rs] --> Plan
    Plan --> DrawPlan[DrawPlan.extent]
    DrawPlan --> Present[表示 窓と描画面]
    DrawPlan --> Placement[配置の採寸]
    DrawPlan --> Dump[オフラインの書き出し]
```

- 本 spec が変えるのは `build_extents`（`plan_extent.rs`）の中の 1 行だけ。命令の側（`push_static_element_ops`）と受け取る側は変えない。
- 変えた後は、外形と命令が同じ式（段の原点＋element定義の X,Y＋原寸）で絵の範囲を数える。
- 既存の型（`Outline`・`Step`・`ExtentMemo`・`Extent`）と走査の仕組み（累積・循環の検出・予算・覚え）をそのまま使う。新しい部品は無い。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 合成（emo-compose） | Rust・今の crate | 外形の算出の 1 行と決定論テスト | 新しい依存なし |
| 表示（emo-present） | Rust・D2D（実 GPU のテスト） | 敷き物の除去・検体の測り直しの一時の道具 | WARP にしない。新しい依存なし |
| 文書 | `doc/COMPAT_ARCHITECTURE.md` §8 | 規則の文・ukadoc の読み・SSP の見え方・上書きの記録 | 本 spec の行を 1 行足す |

## File Structure Plan

### Directory Structure

```
crates/areka-emo-compose/src/
├── plan_extent.rs                 # 外形の算出（1 行の直し・説明の文の直し・新しいテストのファイルの宣言）
├── plan_extent_offset_tests.rs    # 新規: element定義の X,Y を外形に数える規則の決定論テスト
└── plan_extent_film_tests.rs      # 期待値の書き換え 1 か所（30×20 → 35×27）
crates/areka-emo-present/src/
└── screen_offscreen_gpu_tests.rs  # 全透明の敷き物 c.png を外す
crates/areka-emo-present/tests/
└── extent_sample_probe.rs         # 一時の道具（コミットしない）: 検体の全部の面の外形を書き出す
doc/
└── COMPAT_ARCHITECTURE.md         # §8 に本 spec の行を 1 行足す
.kiro/specs/extent-element-offset/
└── research.md                    # 検体の測り直しの結果と期待値の書き換えの記録
```

### Modified Files

- `crates/areka-emo-compose/src/plan_extent.rs` — `let (ex, ey) = element.transform.offset();` を element の輪の頭へ出し（子のサーフェスの枝と共有する）、画像と動く絵の子の寄与を `Outline::merge(&mut max, Some((w as i64, h as i64)), ex, ey)` にする。古い規則を書いた説明の文（`compute_extent` の `///` の 25〜30 行目の式・`compute_extent_limited` の `///` の 111〜113 行目・152〜155 行目と 166〜167 行目の `//`）を新しい規則に合わせて直す（spec や要件の番号は書かない）。末尾に `#[cfg(test)] #[path = "plan_extent_offset_tests.rs"] mod offset_tests;` を足す。
- `crates/areka-emo-compose/src/plan_extent_film_tests.rs` — `film_element_extent_equals_same_sized_still` の `Extent { w: 30, h: 20 }` を `Extent { w: 35, h: 27 }` にする（理由は `research.md` に記録）。「動く絵と静止画で外形が同じ」の主張はそのまま。
- `crates/areka-emo-present/src/screen_offscreen_gpu_tests.rs` — `build_assets` の面 `SEAM_ID` から `elem("c.png", 0, 0)` の element と、絵の表の `("c.png", bw, bh, …)` の行を外す。`build_assets` の `///` から「外形は element の位置を足さないので、全透明の原寸の絵を最初に敷く」の句を外す。`l.png`・`r.png` の layer（1・2）はそのまま。
- `doc/COMPAT_ARCHITECTURE.md` — §8 の表の「入れ子の `asis` の黒」の行の後に本 spec の行を 1 行足す（中身は「Components and Interfaces」の「§8 の行」）。546 行目の古い名前 `flatten_extent` の扱いは OPEN QUESTION 2。
- `.kiro/specs/extent-element-offset/research.md` — 「検体の実測」と「期待値の書き換え」の節を足す。

### 触らないファイル（境界の確かめ）

- `crates/areka-emo-compose/src/plan.rs`・`plan_bounds.rs`・`outline_walk.rs`・`plan_test_support.rs`・`log_firing_tests.rs`・`plan_extent_tests.rs`・`plan_nesting_extent_tests.rs`・`golden_tests_frame_extent_tests.rs`。
- `crates/areka-emo-present/src/presenter/`・`offscreen.rs`・`shell_target*.rs`、`crates/areka-placement/src/`、`crates/areka/src/offline_dump/`。
- `crates/areka/tests/offline_dump_exe_test/dump_success_test.rs` の検体は、面 1 の `red.png` を (16,0) に置き、今は外形の外で切られている。直した後は赤が描かれるが、テストは PNG の大きさ（下地の 24×8）だけを見るので期待値は動かない。書き換えず、中身が変わることを `research.md` の「期待値の書き換え」に記録する（5.3）。
- 見積もりで期待値が動かないテスト（`shell_target_emo2_tests.rs`・`measure_*_tests.rs` ほか）は、実装の最後の全体テストで動かないことを確かめる。動いたら、そのテストの期待値の書き換えとその理由を `research.md` に足す（5.3・5.4）。

## System Flows

```mermaid
sequenceDiagram
    participant W as walk 走査
    participant S as 段 面の行
    participant R as 根の後始末
    W->>S: 面に入る 原点 ox oy
    S->>S: 画像と動く絵の子 X Y を足して 右下を重ねる
    S->>W: 子のサーフェス X Y を足して積む
    S->>W: pattern定義 x y を足して積む
    W->>W: 段の答えを親の原点へずらして重ねる
    W->>R: 根の右下
    R->>R: max 0 で切り u32 へ飽和で写す
```

- 変わるのは「画像と動く絵の子」の段の中の 1 手だけ。負の X,Y で右下が負になった段の答えはそのまま親へ重なり、根の `max(0)` で原点より左上の分が外れる（2.5）。すべての絵が左上へ出た面は幅か高さが 0 になり、`build_plan` の今の分類で `EmptyComposition`（`error!`＋`Err`）になる（2.6）。
- 外形が上限を越える面は、`build_plan` の今の分類で `ExtentTooLarge`（`error!`＋`Err`・絵を確保しない）になる（3.1）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 規則を 1 文で §8 に | §8 の行 | — | — |
| 1.2 | ukadoc の読みと SSP の見え方を出どころつきで | §8 の行 | — | — |
| 1.3 | 平行移動か行列かに依らない文 | §8 の行 | — | — |
| 1.4 | 上流の要件の上書きの記録 | §8 の行 | — | — |
| 1.5 | ほかのアニメーションのコマは数えない | §8 の行・`compute_extent_limited`（変えない） | — | — |
| 1.6 | 負の X,Y の左上は描かない | §8 の行 | — | 根の後始末 |
| 2.1 | 画像の X,Y を数える | `compute_extent_limited` | `Outline::merge(.., ex, ey)` | 段の中の 1 手 |
| 2.2 | 入れ子の子の中の画像 | `compute_extent_limited`・`walk`（変えない） | 同上 | 段の答えを親へずらす |
| 2.3 | 動く絵の子 | `compute_extent_limited` | 同上 | 段の中の 1 手 |
| 2.4 | 命令の右端・下端が外形の内 | `compute_extent_limited`・`push_static_element_ops`（変えない） | — | — |
| 2.5 | 負の X,Y・原点 (0,0) を保つ | 根の後始末（変えない） | — | 根の後始末 |
| 2.6 | 全部が左上へ出た面は空の合成 | `build_plan`（変えない） | `ComposeError::EmptyComposition` | — |
| 2.7 | 全透明の絵も数える | `compute_extent_limited`（`placement` を見ない今のまま） | — | — |
| 2.8 | 原寸の分からない element は数えない | `compute_extent_limited`（束縛 `None` で `continue` の今のまま） | — | — |
| 2.9 | bind の組に依らない | `build_extents`（変えない） | — | — |
| 2.10 | 子と pattern の X,Y の数え方は変えない | `compute_extent_limited`（その 2 枝は変えない） | — | — |
| 3.1 | 上限を越えたら今の失敗 | `build_plan`（変えない） | `ComposeError::ExtentTooLarge` | — |
| 3.2 | 上限の値を変えない | `MAX_EXTENT`・`MAX_AREA`（変えない） | — | — |
| 4.1 | 窓と採寸が新しい外形どおり | 受け取る側（変えない） | `DrawPlan.extent` | 受け取る側へ |
| 4.2 | 原点と窓の位置の決め方を変えない | 根の後始末・受け取る側（変えない） | — | — |
| 4.3 | 当たり判定の領域を変えない | collision定義の経路（触らない） | — | — |
| 4.4 | はみ出しの無い面は前と同じ | `compute_extent_limited`（`max` の性質） | — | — |
| 5.1 | 検体で変わる面を列挙して記録 | 検体の測り直し・`research.md` | `load_shell_target`・`Composer::plan` | — |
| 5.2 | 変わる面が 0 の検体も明示 | 検体の測り直し・`research.md` | — | — |
| 5.3 | 書き換えた期待値ごとの理由 | `research.md`・`plan_extent_film_tests.rs` | — | — |
| 5.4 | 理由なしに書き換えない | `research.md` | — | — |
| 6.1 | X,Y が 0 でない画像のテスト | `plan_extent_offset_tests.rs` | — | — |
| 6.2 | 入れ子の子の中の画像のテスト | `plan_extent_offset_tests.rs` | — | — |
| 6.3 | 動く絵の子のテスト | `plan_extent_film_tests.rs`（書き換え）・`plan_extent_offset_tests.rs` | — | — |
| 6.4 | 命令の範囲が外形の内のテスト | `plan_extent_offset_tests.rs` | `ops_and_extent` | — |
| 6.5 | 負の X,Y・空・全透明のテスト | `plan_extent_offset_tests.rs` | `ops_and_extent` | — |
| 6.6 | GPU のテストの敷き物を外す | `screen_offscreen_gpu_tests.rs` | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| 外形の算出（`compute_extent_limited`） | emo-compose | 画像と動く絵の子の寄与に element定義の X,Y を足す | 2.1〜2.10, 3.1, 3.2, 4.4 | `outline_walk::walk`（P0） | State |
| 規則の決定論テスト（`plan_extent_offset_tests.rs`） | emo-compose のテスト | 規則と「命令の範囲 ⊆ 外形」を固定する | 6.1〜6.5, 2.4〜2.8, 3.1 | `plan_test_support`（P0・使うだけ） | — |
| 動く絵の外形の期待値（`plan_extent_film_tests.rs`） | emo-compose のテスト | 動く絵の子の X,Y を数えた値に直す | 6.3, 5.3 | — | — |
| 敷き物の除去（`screen_offscreen_gpu_tests.rs`） | emo-present のテスト | 敷き物なしで同じ画素になることを実 GPU で確かめる | 6.6, 4.1 | 実 GPU（P0） | — |
| §8 の行 | 文書 | 規則・ukadoc の読み・SSP の見え方・上書きを 1 行に | 1.1〜1.6, 4.3 | — | — |
| 検体の測り直し（一時の道具＋`research.md`） | 測定 | 検体の全部の面の外形を直す前と後で比べる | 5.1, 5.2, 4.4 | `sample-ghost-kit`・`load_shell_target`・`Composer::plan`（P0） | Batch |

### emo-compose

#### 外形の算出（`compute_extent_limited`）

| Field | Detail |
|-------|--------|
| Intent | 面ごとの外形が、描く命令が絵を置く範囲（段の原点＋element定義の X,Y＋原寸）を数える |
| Requirements | 2.1, 2.2, 2.3, 2.5, 2.6, 2.7, 2.8, 2.9, 2.10, 3.1, 3.2, 4.4 |

**Responsibilities & Constraints**

- 画像の element定義（束縛した絵の原寸）と動く絵の子（`FilmSheet::original`）は、同じ 1 行で、element定義の X,Y だけずらして段の右下へ重ねる。
- 子のサーフェスの element定義（`Step::Enter` に X,Y を渡す）と pattern定義（`pattern.x, pattern.y`）の数え方は変えない（2.10）。
- 全透明（`placement: None`）の絵も原寸で数え、束縛が `None`（原寸の分からない）の element は数えない今のままとする（2.7・2.8）。
- 母集合（全部の element・全部の bind と `always` の描くコマ・`bind+random` は番号の最小の 1 つ）は変えない。外形は有効な bind の組にもコマにも依らない（2.9・1.5）。
- 原点は (0,0) 固定のまま。根の `max(0)` が原点より左上の分を外す（2.5）。幅か高さが 0 の面と上限を越える面の分類は `build_plan` の今のまま（2.6・3.1）。

**Contracts**: State [x]

##### State Management

- 状態: 外形の表 `SurfaceExtents`（束縛のときに 1 度だけ作る・合成のたびには作らない）。型と作る時機は変えない。
- 不変条件（本 spec で足す）: 同じ面・同じ bind の組で、コマを空（既定の `PatternState`）にして作った描く命令の列（＝element定義と、`always`・純 `bind` の pattern定義から来る命令だけ。`random`・`sometimes` ほかのコマと `bind+random` の番号が最小でないコマは外形に数えない規則なので、この不変条件の外）の、どの命令の置く範囲も、右端 `max(0, x + w) <= extent.w`・下端 `max(0, y + h) <= extent.h` を満たす（x,y は命令の位置・w,h はその絵の原寸）。
- 覚え（`ExtentMemo`）は段の原点からの相対の右下を持つので、段の中で X,Y をずらしても覚えの形は変わらない。

**Implementation Notes**

- 直しは `element.transform.offset()` を輪の頭で 1 度取り、子のサーフェスの枝と画像の枝の両方で使う形にする（今は子の枝の中で取っている）。
- `Outline::merge` は `saturating_add` で足すので、大きな X,Y でも桁があふれず、根の `to_u32` の飽和を経て `ExtentTooLarge` に落ちる（3.1）。
- 今は `Transform::translate` しか作らないので `offset()` で足りる。行列の変換が入るときは、命令・シェルの外形・当たりの取り込みと同じ所で外接矩形へ移る（Revalidation Triggers）。この spec では平行移動に寄りかかる特別な枝を足さない。

#### 規則の決定論テスト（`plan_extent_offset_tests.rs`）

| Field | Detail |
|-------|--------|
| Intent | element定義の X,Y を外形に数える規則と、命令の範囲が外形の内に収まることを固定する |
| Requirements | 6.1, 6.2, 6.3, 6.4, 6.5, 2.4, 2.5, 2.6, 2.7, 2.8, 3.1 |

**Responsibilities & Constraints**

- `plan_extent.rs` から `#[path]` で宣言する兄弟のテストのファイル（既存の 3 本と同じ形）。`plan_test_support.rs` の支えは使うだけで、`FoldSnapshot` は使わない。記録（ログ）の検査は足さない（本 spec は記録を足さない）。
- 面の外形は `compute_extent` で、命令と外形の組は `ops_and_extent`（本番の `build_plan` と同じ道）で取る。
- テストの名前とコメントに spec 名・要件の番号を書かない。

**テストの組**（寸法は例。全部の絵は `bake_gray`／`bake_atlas_sized` の灰色か全透明）

| 組 | 面の形 | 期待する外形 | 対応 |
|---|---|---|---|
| X,Y が 0 でない画像 | 土台 10×10 を (0,0)、30×20 を (5,7) | 35×27 | 6.1・2.1 |
| 片方の軸だけはみ出す | 土台 10×10、40×5 を (0,3)／5×50 を (2,0) | 40×10／10×50 | 6.1・2.1 |
| はみ出さない画像 | 土台 10×14、4×4 を (3,5) | 10×14（前と同じ） | 4.4 |
| 入れ子の子の中の画像 | 親: 土台 10×10 と子のサーフェスを (20,10)。子: 土台 10×10 と 8×8 を (6,4) | 子 14×12・親 34×22 | 6.2・2.2 |
| bind の先の面の中の画像 | 親: 土台 40×30 と bind の pattern で子を (5,7)。子: 土台 10×10 と 20×20 を (30,0) | 55×30（bind の組を替えても同じ） | 2.2・2.9 |
| 負の X,Y の一部 | 土台なし、30×30 を (-10,-10) だけ | 20×20 | 6.5・2.5 |
| 負の X,Y と土台 | 土台 10×10、30×30 を (-5,-5) | 25×25 | 6.5・2.5 |
| すべて左上へ出る | 30×20 を (-50,0) だけ | 外形の幅 0・`build_plan` は `Err(EmptyComposition)` | 6.5・2.6 |
| 全透明の絵 | 土台 20×20 不透明、300×300 全透明を (10,20) | 310×320（命令は土台の 1 つだけ） | 6.5・2.7 |
| 入れ子の `asis` の子の中の画像 | 親: 土台 10×10 と子のサーフェスを `asis` で (20,10)。子: 土台 10×10 と 8×8 を (6,4) | 子 14×12・親 34×22・合成の計画の `asis` の黒の塗り（`plan_mix.rs` が子の外形から作る）の範囲が 14×12 | 6.2・2.2・2.4 |
| 原寸の分からない絵 | 土台 10×10、焼いていない名前の絵を (100,100) | 10×10 | 2.8 |
| 上限を越える | 土台 10×10、10×10 を (`MAX_EXTENT` as i64, 0) | `build_plan` は `Err(ExtentTooLarge)` | 3.1 |

- 動く絵の子（6.3・2.3）は、既存の `plan_extent_film_tests.rs` の `film_element_extent_equals_same_sized_still` の期待値を 35×27 に直して固定する（静止画と同じ外形・(5,7) を数えた値）。新しいテストのファイルでは、入れ子の子の中に動く絵の子を置く組を 1 つ足し、動く絵も入れ子の累積の原点に X,Y を足して数えることを確かめる（例: 親は土台 10×10 と子のサーフェスを (20,10)、子は土台 10×10 と 30×20 の動く絵を (6,4) → 子 36×24・親 56×34。文面から組むので `insert_stills`・`insert_film`・`bake_films_and_bind` を使う）。
- 命令の範囲（6.4・2.4）: 上の組のうち `build_plan` が `Ok` になる全部の面と、bind を有効にした組について、`ops_and_extent` の命令のどれも上の不変条件を満たすことを、ファイルの中の 1 つの助けで確かめる。命令はコマを空（既定の `PatternState`）にして作る（不変条件の範囲と同じ）。入れ子の `asis` の黒の塗りと `replace` の写しの範囲は平らな命令に出ないので、上の `asis` の組で合成の計画の項目（`plan_mix_tests.rs` と同じ取り方）から直に確かめる。助けは命令の `transform.is_translation()` を確かめてから `offset()`＋`atlas.entry(op.element).original` を範囲とする（行列の変換が入ったときに黙って誤らず赤になる）。

#### 動く絵の外形の期待値（`plan_extent_film_tests.rs`）

- `film_element_extent_equals_same_sized_still` の期待値 30×20 を 35×27 にする。土台 `body.png` 10×10 を (0,0)、30×20 の `film.apng`（比べる相手は同じ寸法の `still.png`）を (5,7) に置く面で、今までは動く絵の子の X,Y を数えず 30×20 だった。書き換えの理由は `research.md` の「期待値の書き換え」に記録する（5.3）。

### emo-present

#### 敷き物の除去（`screen_offscreen_gpu_tests.rs`）

| Field | Detail |
|-------|--------|
| Intent | 外形の穴を避けるために敷いていた全透明の原寸の絵を外し、敷かずに同じ画素の答えになることを確かめ直す |
| Requirements | 6.6, 4.1 |

- 面 `SEAM_ID` は `l.png`（7×12）を (0,0)、`r.png`（9×12）を (7,0) に置く。敷き物 `c.png`（16×12・全透明）を外すと、外形は今までの 16×12 から `max(7, 7+9)`×12＝16×12 で同じになる（直す前に外すと、`r.png` を原点に数えた `max(7, 9)`＝9×12 になり、右の絵の右 7 列が描き先の外で切られてテストが赤になる）。
- テストの比べ方（入れ物と書き出しのバイト一致・k＝1.25 の答えとのバイト一致・コマ替え）は変えない。実 GPU のテスト（WARP にしない）で、負荷テストの机の決まりに従って回す。

### 文書

#### §8 の行（`doc/COMPAT_ARCHITECTURE.md`）

§8 の表（項目｜裁量｜根拠｜出典 spec）に 1 行足す。置き場は「入れ子の `asis` の黒」の行の後（element定義の行の並び）。中身:

- **項目**: 面ごとの外形（合成した絵と、それを受け取る描画面と窓の大きさ）が element定義の X,Y をどう数えるか。ukadoc の element定義・ベースサーフェス・`base` の項は合成した絵の大きさを定めていない。
- **裁量**:
  - 規則の 1 文: element定義と、`always`・純 `bind` の pattern定義について、描く命令が絵を置く範囲を外形が数える。左上は段の原点 (0,0) に固定する（1.1・1.3）。
  - 今の置き方では、範囲は「段の原点＋element定義の X,Y（pattern定義は x,y）＋原寸」で、画像の element定義・動く絵の子・子のサーフェスの element定義・入れ子の子の中の element定義に同じに当てる。全透明の絵も原寸で数え、画像の解決に失敗した element定義は数えない。
  - `random`・`sometimes` ほかのアニメーションのコマと、`bind+random` の番号が最小でないコマは外形に数えず、外形の外へ出る部分は描かない（1.5）。
  - X,Y が負で原点より左上へ出る部分は外形に含めず描かない。記録は足さない。そのため外形が前より小さくなる面がありうる。すべての絵が左上へ出て外形が空になる面は、空の合成として記録を出して合成を失敗にする（1.6）。
  - 外形が上限を越える面は今の上限越えの失敗のまま。当たり判定の領域（collision定義）は変わらない。外形が広がった面では、新しく描かれた画素が窓の α でマウスに当たる（4.3）。入れ子の `asis` の黒の範囲は子の外形に従うので、子の外形が広がればその範囲も広がる。
  - 定義点は `crates/areka-emo-compose/src/plan_extent.rs` の `compute_extent_limited`。
- **根拠**:
  - ukadoc の読み（1.2）: element定義の項「複数の画像を合成し、その合成結果をベースサーフェスとして一枚の画像のように扱う仕組み。」・ベースサーフェスの項は element1 以降が「積み重なる形で順次合成され、最終的な合成結果がベースサーフェスとして扱われる」・`base` の項「ベースサーフェスを新規レイヤで完全に置き換える。」は置き換えの決まりで、大きさを element0 で切る文ではない。シェルの作成の element合成編は X,Y を「ベース画像に対してどれだけずらして合成するか」と書く。どの文も外形を定めていない（URL は `research.md` 4.5 の 4 つ）。
  - SSP の見え方（1.2）: 開発ゴースト「窓際のぱすたさん」（`ghost_dev` の `6c8ead9`・2026-10-19）の作者が SSP の実機で見た結果として、element定義の X,Y を足した和集合で窓が出ていた（surface1000 が 554×684）。測った SSP の版の扱いは OPEN QUESTION 3。
  - 同じ element定義の項に `--scaling`（SSP 2.8.73〜）があり、置く範囲は平行移動だけではないので、規則を「描く命令が絵を置く範囲」で書く。
  - 判定のテスト: `plan_extent_offset_tests.rs` の各テスト・`plan_extent_film_tests.rs` の `film_element_extent_equals_same_sized_still`・`screen_offscreen_gpu_tests.rs`（敷き物なしで同じ画素）。
- **出典 spec**: `extent-element-offset`／上書き: `areka-P0-surface-element-nesting`（要件 7.1・はみ出す画像を持つ入れ子の無いシェルは外形が変わる）。`areka-P0-emo-compose` の要件 6.5（「配置オフセット＋原寸」の和集合）は字面どおりで上書きではなく、実装を字面に合わせた、と書き添える（1.4）。

### 測定

#### 検体の測り直し（一時の道具＋`research.md`）

| Field | Detail |
|-------|--------|
| Intent | `vendors/sample_ghost/` の全部のゴーストの全部のシェルの全部の面の外形を、本物の読み込みと算出の道で直す前と後に測り比べる |
| Requirements | 5.1, 5.2, 4.4 |

**Contracts**: Batch [x]

##### Batch / Job Contract

- 起こし方: 一時の統合テスト `crates/areka-emo-present/tests/extent_sample_probe.rs`（コミットしない）を `cargo test -p areka-emo-present --test extent_sample_probe -- --nocapture` で回す。直しの 1 行を入れる前と後に 1 回ずつ。
- 入力: `sample_ghost_kit::SAMPLES` のうち `vendors/sample_ghost/` に `.nar` のあるゴースト（バルーンだけの書庫と、取り寄せの段が要る検体は除く）。各ゴーストの `shell/*/` の全部のシェル。
- 手順: COM を MTA で初期化し、`load_shell_target`（`WicDecoderArm`）で読み、組んだ面の表に索引表を付け、全部の面の番号について `Composer::plan`（bind の組もコマも空）を回し、`DrawPlan.extent` か失敗の種類を取る。
- 出力: `target\extent-element-offset\probe\{before,after}\<ゴースト>-<シェル>.tsv`（ワークツリーの `target\` の下・1 行 1 面の `面の番号<TAB>幅<TAB>高さ` か `面の番号<TAB>失敗の種類`）。
- 記録: 前と後の差分を、検体ごとに「変わる面の番号・前の外形・後の外形」で `research.md` の「検体の実測」の節に書く。変わる面が無い検体は「変わる面は 0」と書く（5.2）。測った commit と回した日も書く。
- 後始末: 測り終えたら一時の道具を消し、コミットに入れない。道具のやり方は `research.md` に手順として残す（OPEN QUESTION 1）。

## Error Handling

- 新しい失敗も新しい記録も無い。外形が空になる面は `ComposeError::EmptyComposition`、上限を越える面は `ComposeError::ExtentTooLarge` で、どちらも今の `build_plan` が `error!`＋`Err` で扱う（2.6・3.1）。
- 原点より左上で切る分は記録しない（2026-11-28 の裁定・§8 に規則として書く）。

## Testing Strategy

### 単体テスト（emo-compose・決定論）

- `plan_extent_offset_tests.rs` の組（上の表）: X,Y が 0 でない画像・片方の軸・はみ出さない画像・入れ子の子の中の画像と動く絵の子・bind の先の面の中の画像・負の X,Y（一部・土台つき・全部）・全透明・原寸の分からない絵・上限越え。
- 同じファイルの「命令の範囲 ⊆ 外形」: `build_plan` が `Ok` になる全部の組と bind を有効にした組で、`ops_and_extent` の命令の右端・下端が外形の内（2.4・6.4）。
- `plan_extent_film_tests.rs` の `film_element_extent_equals_same_sized_still`: 35×27 と、静止画と同じ外形（2.3・6.3）。
- 既存の外形のテスト（`plan_extent_tests.rs`・`plan_nesting_extent_tests.rs`・`plan_extent_film_tests.rs` のほかの 3 本・`golden_tests_frame_extent_tests.rs`）が書き換えなしで緑のまま（2.9・2.10・4.4）。

### 結合テスト（emo-present・実 GPU）

- `screen_offscreen_gpu_tests.rs`: 敷き物を外して、k＝1・k＝1.25・コマ替えの 3 つのバイト一致が直す前と同じに緑（6.6・4.1）。直しの 1 行の前に敷き物だけを外すと赤になることを、実装の段で 1 度確かめる（敷き物が本当に穴を避けていた証）。

### 全体テスト

- 実装の最後に全体テストを 1 回回し、見積もりで動かないとしたテスト（`shell_target_emo2_tests.rs`・`crates/areka-placement/src/measure_*_tests.rs`・`offline_dump` の各テスト）が緑のままであることを確かめる。動いたテストがあれば、その期待値と理由を `research.md` に足してから書き換える（5.3・5.4）。

### 検体の実測

- 一時の道具で、直す前と後の全部の検体の全部の面の外形を比べ、`research.md` に記録する（5.1・5.2）。静的な見積もり（`research.md` 3 節）では変わる面は 0。

## Open Questions（設計の討議で決める）

1. **検体の測り直しの道具を残すか**（5.1）。仮定: 一時の統合テスト（`crates/areka-emo-present/tests/extent_sample_probe.rs`）を直す前と後に回し、結果と手順を `research.md` に書き、道具はコミットしない。代わりの形は、同じ道具を `#[ignore]` のテストとして残す（いつでも測り直せるが、だれも回さないテストのファイルが 1 本増える）。
2. **§8 の 546 行目の古い名前 `flatten_extent`**。仮定: 546 行目の `flatten_extent` だけを `compute_extent_limited` に直す（その行を持つ C29 の spec は無く、C29 の約束 ⑺「§8 は別々の行だけ」の内）。emo-present のテストのコメント 3 か所（`shell_target_emo2_tests.rs` 15 行目・`shell_target_base_image_tests.rs` 5・70 行目）の同じ名前は、本 spec の差分の外のコメントなので直さない。代わりの形は、546 行目にも触らず本 spec の行だけを足す。
3. **§8 の行に書く SSP の版**（1.2）。仮定: 「`ghost_dev` の `6c8ead9`・2026-10-19 の作者の実機の結果（SSP の版は控えていない）」と書く。代わりの形は、はみ出す element定義を持つ小さなシェルを今の SSP で測り（MCP の `dump_surface`・測るたびに開発者の許可）、測った版を書く。
4. **上流の完了 spec の要件の上書きの記録の置き場**（1.4）。仮定: §8 の行の出典の欄だけに書き、`.kiro/specs/completed/` の下の文書は直さない。代わりの形は、`areka-P0-surface-element-nesting` の requirements.md の要件 7.1 に注記を足す。
