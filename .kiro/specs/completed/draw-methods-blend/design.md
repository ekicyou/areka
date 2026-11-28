# 設計書: draw-methods-blend

## Overview

**Purpose**: シェルの `surfaces.txt` の描画メソッドに、D2D の合成の規則（重ね方 13 種・ブレンド 26 種・ブレンドを `SOURCE_ATOP` で閉じる組 25）を正規の名 `d2d-*` で足し、ukadoc の `blend-*`（新書式・`-fast` 付き・旧い別名）と今の重ね方の語をその別名として、element定義・pattern定義・着せ替え・入れ子の面で GPU（D2D）で描く。

**Users**: ゴーストの作者と利用者。`blend-*` で書いた部品・コマ・着せ替えが消えずに描かれ、D2D の合成を名前のとおりに使える。開発者は、語ごとの画素が決定論のテストで固定され、台帳と §8 が今の働きに合う。

**Impact**: 描く道の 3 段（語 → 計画の重ね方 `Mix` → 描画の木の節の `MixMode` → wintf が GPU で描く）の形は変えず、各段の値の種類を広げる。`-source-atop` の語のために、wintf に「描き先の今の画素を読んで混ぜる」描き方（`MixMode::BlendAtop`）を 1 つ足す。今の重ね方の語と `base` だけのシェルの画素は変えない。

### Goals

- 正規の名 64 綴りと別名 59 綴り（`blend-*` 53・今の重ね方の語 6）を、語の表の 1 か所で規則と組へ解く（1.1〜1.7）。
- 39 の規則と 25 の組を、計画 → 節 → wintf の 1 本の道で描き、見え方を D2D の定義に揃える（2・3・4）。
- 自前の効果（pixel shader）を後で足すとき、今の腕・別名の表・「描けるか」の 1 か所の門を作り直さずに済む形にする（5.4）。
- 画面・クリックの透過・当たり判定・`dump_surface`・範囲だけの描き直しが同じ答えを使う（8）。
- 語ごとの画素を WARP の檻で固定し、台帳・§8・説明を今の働きに合わせ、実機で確かめる（9・10）。

### Non-Goals

- 光る 2 種（`blend-add-glow`・`blend-color-dodge-glow` と `-fast` 付き）を描くこと・自前の効果を作ること（`draw-methods-glow`）。
- `asis`・`base`・`auto`・`move`・element定義のオプション・外形の求め方・合成の精度（f16）・α の宣言の読み方。
- 計画の項の形（`PlanItem`）・節の形（`shape()`）・「描けるか」の門の呼び手の形を変えること。

## Boundary Commitments

### This Spec Owns

- 合成の規則の語彙: `CompositeRule`（13）・`BlendKind`（26・D2D の名に改める）・`BlendMode { kind, source_atop }`、正規の名の綴りの規則、別名 → 正規の名の表（emo-compose の `method.rs` の 1 か所）。
- 「描けるか」の答え（`ComposeMethod::is_implemented`・`is_implemented_name`）が新しい語でも同じ表から出ること。
- 計画の重ね方 `Mix` の形（重ね方 13 種とブレンドの 2 つの腕）と、語 → `Mix` の写し `mix_of`。
- `Mix` → wintf の `MixMode` の写し（emo-present の `draw_nodes.rs` の `mix_mode_of`・1 か所）。
- wintf の `MixMode::BlendAtop` の働き（描き先の画素を読んで D2D のブレンドを `SOURCE_ATOP` で閉じる）と、その描き方が層の中でも同じ答えになる規則、ブレンドの口を持たない Windows での落とし先。
- 読み手の語の表 `element_method_words.rs` の `D2D_ELEMENT_WORDS`（64 綴り）。
- 語ごとの画素の WARP の檻・語の表のテスト・網羅台帳の 57 行（＋今の重ね方の語の行の正規の名）・§8 の行・説明の直し・実機の確かめ。

### Out of Boundary

- 光る 2 種の描き方・自前の効果の登録と shader（`draw-methods-glow`）。この spec は余地（腕を足せる形）だけを残す。
- 読み手の `decode.rs`・`model.rs`（`ghost-alias-file` の持ち分）・emo-present の `shell_target.rs`（触らない・`warn!` は門の答えに従って自然に減る）・`mount.rs`（`balloon-text-visual-tree` の持ち分）。
- 外形の式（`plan_bounds.rs`・`plan_extent.rs`＝`extent-element-offset`）・`plan.rs`・`nesting.rs`・`plan_always.rs`・`plan_cap.rs`・`bind_steps.rs`（門の答えが広がるだけで、コードは変えない）。
- `ComposeMethod` の今の重ね方の語の腕（`Overlay`・`OverlayFast`・`Interpolate`・`Replace`・`Reduce`・`Asis`・`Base`）の名前の付け替え（本番の使い手が seriko・runtime・compose の 6 ファイルに在り、どれも描く答えに関わらない）。
- 入れ物の形式・読み戻しの答えの形・自動の昇格の規則（wintf の既存の決め）。

### Allowed Dependencies

- 依存の向き: `areka-parsers`（語の綴り）→ `areka-emo-compose`（語の意味・規則・計画）→ `areka-emo-present`（計画 → 節・D2D の値への写し）→ `wintf`（描く）。逆向きの参照を足さない。emo-compose は `windows` を使わない（D2D の値への写しは emo-present の 1 か所）。
- D2D の組み込みの口だけ: `ID2D1DeviceContext::DrawImage`（重ね方 13 種）・`ID2D1DeviceContext6::BlendImage`（ブレンド 26 種）・`ID2D1Bitmap::CopyFromBitmap`・`ID2D1DeviceContext::DrawBitmap`・層（`PushLayer`）。新しい依存・features・外部クレートのフォークや `[patch]` は足さない（`windows` 0.62.2 のまま）。
- 描く答えは GPU（D2D）だけで作る。CPU の合成の道は作らない（テストの見本の計算は CPU で行ってよい）。

### Revalidation Triggers

- `Mix`・`MixMode` の腕の追加・形の変更（`draw-methods-glow`・`compose-f16-precision`・`element-clipping-option` が見る）。
- 別名の表の綴りの増減（`draw-methods-glow` が光る 2 種を足す・`animated-image-import` が `method.rs` を触る）。
- `MixMode::BlendAtop` の「描き先を読む」規則（層・まとめ・範囲だけの描き直しの扱い）の変更。element ごとの行列の変換が入ったとき（描き先の写しは物理の画素で取るので式は変わらないが、範囲の求め方を見直す）。
- 入れ物の形式の変更（f16 化で `CopyFromBitmap` の形式の一致が要る）。

## Architecture

### Existing Architecture Analysis

- 描く道は 3 段（完了 `draw-methods-canon`）: ⑴ emo-compose が面ごとの描く計画 `DrawPlan`（`PlanItem::Image`・`Fill`・`GroupBegin`/`GroupEnd`）を作る。語 → 重ね方は `draw_plan.rs` の `mix_of` の 1 か所、命令の段 → 項は `plan_mix.rs`。⑵ emo-present の `DrawNodes` が項を wintf の節（`VisualDrawContent`・`VisualGroup`・切り抜きの節）へ写す。`Mix` → D2D は `mix_mode_of` の 1 か所。⑶ wintf が入れ物（`SurfaceComposite`・wintf が持つ D2D の絵）へ合成し、描画面へ写す。
- 「描けるか」の 1 か所: `ComposeMethod::is_implemented`・`is_implemented_name`（確保しない・`DRAWABLE_WORDS` 9 綴り）。呼び手（`bind_steps`・`nesting`・`plan`・`plan_always`・`plan_bounds`・`plan_cap`・`plan_issues`・emo-present の `shell_target`）は答えに従うだけ。
- wintf の `MixMode { Composite, Blend }` は既に重ね方 13 種（`DrawImage`）とブレンド 26 種（`BlendImage`）を描く。まとめは作業用の絵（同じ装置の別の DC）か、`SOURCE_OVER` で整数の平行移動なら透明から始まる層で描く。範囲だけの描き直しは `diff.rs` の `hash_mix`・`unbounded` で決まる。
- 欠けている芯: 計画の `Mix` に重ね方の 5 つしか無くブレンドの腕が無い。`-source-atop` の組（合成の後の α をベースのまま保つブレンド）を描く口が wintf に無い。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Reader[parsers 語の表] --> Vocab[compose 語彙と別名の表]
    Vocab --> Gate[描けるかの門]
    Vocab --> MixOf[mix_of]
    Gate --> PlanCallers[計画の呼び手]
    MixOf --> PlanMix[plan_mix 項の列]
    PlanMix --> Nodes[present DrawNodes]
    Nodes --> MixModeOf[mix_mode_of]
    MixModeOf --> Emit[wintf emit]
    Emit --> DrawImage[DrawImage 重ね方]
    Emit --> BlendImage[BlendImage ブレンド]
    Emit --> ReadDest[描き先を読む描き方]
    ReadDest --> BlendImage
    ReadDest --> DrawImage
```

**Architecture Integration**:
- 選んだ形: 既存の 3 段の各段で値の種類を広げ、wintf に「描き先を読む」描き方を 1 つ足す（research.md §11.3 の道 B）。計画は 1 項 1 節のまま、ベースの絵の作り方を知らない。
- 境界: 語の意味と規則は emo-compose、D2D の値は emo-present の 1 か所、描き先の読み方は wintf の中で閉じる。
- 保つ型: `PlanItem` の形・`DrawNodes::sync` の差し替え（`shape()` は種類と切り抜きの有無だけを見る）・まとめの規則・`first`（層の最初の描く項を `SOURCE_OVER` に読み替える）・`NestWord`。
- steering の順守: GPU（D2D）だけ・依存を足さない・1 ファイル 1,000 行・テストは兄弟のファイル・失敗は `error!`・1 フレーム遅らせない・WARP は合成の答えの画素だけ（tech.md Testing）。

### Technology Stack

| 層 | 選んだもの / 版 | この spec での役目 | 備考 |
|----|----|----|----|
| 描画 | Direct2D 1.1〜（`DrawImage`・`CopyFromBitmap`・`DrawBitmap`・層）＋ `ID2D1DeviceContext6::BlendImage`（Windows 10 1903〜） | 重ね方 13 種・ブレンド 26 種・`-source-atop` の組 | `windows` 0.62.2・新しい依存なし |
| 型 | Rust 2024・emo-compose（`windows` 非依存） | 規則の語彙・別名の表・計画 | — |
| テスト | WARP（`D3D_DRIVER_TYPE_WARP`）の画面の外の描き手 | 語ごとの画素（±1）・範囲だけの描き直し（バイト） | tech.md Testing の例外の範囲 |

## File Structure Plan

### Directory Structure

```
crates/
├── areka-parsers/src/shell/
│   ├── element_method_words.rs        # 変: D2D_ELEMENT_WORDS（64）・is_image_element_method・説明
│   ├── element_method_words_tests.rs  # 変: 64 綴りが画像の element になる・綴りの数
│   └── mod.rs                         # 変: 再公開の 1 行に D2D_ELEMENT_WORDS を足す（75 行目だけ）
├── areka-emo-compose/src/
│   ├── method.rs                      # 変: CompositeRule・BlendKind(26)・BlendMode{source_atop}・語の表・門・説明
│   ├── method_words_tests.rs          # 新: 正規の名 64・別名 59・描けない語・表の一意・読み手の表との一致
│   ├── draw_plan.rs                   # 変: Mix の形・mix_of・正規の名の表示・同じファイルのテスト
│   ├── draw_plan_tests.rs             # 変: 描けない語の例を光る語へ
│   ├── plan_mix.rs                    # 変: Mix の名の追随（SOURCE_OVER・BoundedSourceCopy）・NestWord の説明
│   ├── plan_mix_tests.rs              # 変: 名の追随・ブレンドの入れ子・最初の項の読み替え
│   ├── log_firing_tests.rs            # 変: 描けない語の例を Unknown（光る語）へ（197〜221 行目）
│   ├── plan_issues_tests.rs           # 変: 描けない語の例を光る語へ・描ける語で warn 0
│   └── lib.rs                         # 変: 再公開の 1 行に CompositeRule を足す
├── areka-emo-present/src/
│   ├── draw_nodes.rs                  # 変: mix_mode_of を MixMode 返しへ・13＋26 の D2D の値の表・新しい檻の宣言
│   ├── draw_nodes_tests.rs            # 変: mix_mode_of の期待
│   ├── draw_methods_blend_warp_tests.rs     # 新: ブレンド 26・-source-atop 25・d2d-dissolve の画素（WARP）
│   ├── draw_methods_composite_warp_tests.rs # 新: 重ね方 13・別名の画素の同一・入れ子・最初の element（WARP）
│   ├── shell_target_element_base_tests.rs   # 変: blend-multiply の行は warn 0・光る語の行は 1 行 1 件
│   └── presenter/timing.rs            # 変: hash_frame の Blend の欄の名（source_atop）と Composite の腕
│       presenter/timing_tests.rs      # 変: BlendMode::atop の名
├── areka-seriko/src/table.rs          # 変: テストの期待 1 か所（blend-multiply のコマは描ける）
└── wintf/src/ecs/graphics/
    ├── visual/draw_content.rs         # 変: MixMode::BlendAtop・説明
    ├── visual/draw/emit.rs            # 変: DrawMethod の腕・落とし先・層とまとめで描き先を読む件の振り分け
    ├── visual/draw/emit_read.rs       # 新: 描き先を読む描き方（写し・ブレンド・SOURCE_ATOP で閉じる・層を作業用の絵で描く）
    ├── visual/draw/emit_read_tests.rs # 新: BlendAtop の画素・層の中・まとめの中・落とし先（WARP と純粋なテスト）
    ├── visual/draw/mod.rs             # 変: emit_read と兄弟のテストの宣言
    ├── visual/draw/builder.rs         # 変: hash_draw の腕（種類 2）
    ├── visual/draw/diff.rs            # 変: hash_mix の腕（種類 2）
    ├── visual/draw/emit_blend_tests.rs # 変: draw_method の期待（落とし先の値）
    ├── composite_read_damage_tests.rs # 新: 範囲だけの描き直しと全部の描き直しのバイト一致（BlendAtop・DISSOLVE・範囲の外へ効く重ね方）
    └── mod.rs                         # 変: composite_read_damage_tests の宣言
doc/
├── ukadoc-coverage/ledger/assets.toml # 変: blend-* 55 行・旧い別名 2 行・今の重ね方の語の行の正規の名
└── COMPAT_ARCHITECTURE.md             # 変: §8 に行を足す（別々の行だけ）
.kiro/steering/tech.md                 # 変: 1903 より前の行（-source-atop の語は SOURCE_ATOP で描く）
```

### Modified Files（補足）

- `world_visual.rs`・`promotion_shape.rs`（wintf）と `mount.rs`（emo-present）は `MixMode::default()` と比べるだけで、腕を足しても変えない（research.md §11.2 の R7）。`BlendAtop` は既定でないので自動の昇格の候補から外れ、親の描画面の画素を読む形が保たれる。
- `fold_method_tests.rs`・`timing_tests.rs` の `BlendMode::new(BlendKind::Multiply)`・`Screen` は名が変わらないので直さない（`BlendMode::fast` を使う 1 か所だけ `BlendMode::atop` へ）。
- `doc/ukadoc-coverage/briefing-assets.md`・`report/assets.md` は `ukadoc-survey -- report` の生成物なので手で直さず、台帳を直した後に生成し直す。
- C29 のウェーブの表（roadmap.md の ②）に名の無い、触るファイル（どれも 1〜数行・同じウェーブの兄弟の持ち分ではない）: parsers の `shell/mod.rs`（再公開の 1 行・モジュールが非公開なので要る）・emo-compose の `lib.rs`（再公開の 1 行・`ghost-alias-file` も新しい 2 行を足すが別の行）・`plan_issues_tests.rs`・emo-present の `presenter/timing.rs`・`presenter/timing_tests.rs`・wintf の `draw/builder.rs`・`draw/diff.rs`・`draw/mod.rs`・`graphics/mod.rs`・新しい `composite_read_damage_tests.rs`・`.kiro/steering/tech.md`。

## System Flows

### 語から画素まで

```mermaid
sequenceDiagram
    participant Row as 行の語
    participant Table as 語の表
    participant Plan as plan_mix
    participant Nodes as DrawNodes
    participant Emit as wintf emit
    Row->>Table: from_name または is_implemented_name
    Table-->>Plan: ComposeMethod と mix_of の Mix
    Plan->>Plan: 層の最初の項なら SOURCE_OVER へ読み替え
    Plan->>Nodes: PlanItem Image または GroupBegin
    Nodes->>Nodes: mix_mode_of で MixMode へ
    Nodes->>Emit: VisualDrawContent または VisualGroup
    Emit->>Emit: draw_method で描き方を決める
    Emit-->>Row: DrawImage か BlendImage か描き先を読む描き方
```

- 別名と正規の名は語の表で同じ値になり、その後の段は語を見ない（1.3・1.4）。
- 入れ子の面をこの spec の語で指すと `NestWord::Mix(mix)` が `SOURCE_OVER` でないので `GroupBegin { mix }` のまとめになり、wintf は 1 枚の絵（作業用の絵）をその規則で重ねる（6.3）。
- 最初の element は今の `first` の読み替えで `SOURCE_OVER` になる（6.4）。

### 描き先を読む描き方（`MixMode::BlendAtop`）

```mermaid
flowchart TD
    Start[BlendAtop の件] --> Dc6{DC6 が在る}
    Dc6 -- no --> Fallback[DrawImage SOURCE_ATOP と error 1 度]
    Dc6 -- yes --> Area[範囲 R を物理の整数の矩形で求める]
    Area --> Empty{R が空}
    Empty -- yes --> Skip[描かない]
    Empty -- no --> Copy[作業用の絵へ描き先の R を CopyFromBitmap]
    Copy --> Blend[作業用の絵の上に S を BlendImage]
    Blend --> Close[描き先へ作業用の絵を R の左上に SOURCE_ATOP で描く]
```

- 範囲 R: 件の世界の外接矩形を物理へ写して外向きに丸め、補間が最近傍でなければ `item_bounds` と同じにじみの余白（`ceil(2 × s)`）を足し、描き先の絵の大きさで切る。まとめの件は 1 枚（`local_aabb`）を節の変換で写した矩形。
- 作業用の絵の中は物理の画素の格子（DPI 96・1 画素＝1 画素）。S は `world_mat * root * 平行移動(−R の左上)` で描く。描き先の写しは格子が同じなので補間しない。
- 閉じる描き方は恒等の変換・整数の平行移動・`NEAREST_NEIGHBOR`。R の外は作業用の絵が無い（D2D は透明として広げる）ので `SOURCE_ATOP` で描き先は変わらない。R の中で S の外は写した画素そのままで、`SOURCE_ATOP` は描き先の値を返す。
- `CopyFromBitmap` は WARP で描き先の未処理の命令を流さず、写しが透明になる（実測）。写しの前に描き先の DC を `Flush` する。描き先の絵の写しは `BeginDraw` の中で行ってよい。

### 層の中で描き先を読む件

`PushLayer` で積んだ層の中で描き先の絵（入れ物・まとめの作業用の絵）から何が読めるかは、D2D の文書が約束しない（`CopyFromRenderTarget` は層を積んだままの読み取りを断る。WARP では層の中身が読めたが、実装の都合で約束ではない）。そこで、描き先を読む件（`BlendAtop` の描く件か、`BlendAtop` で重ねるまとめ）を中に持つ層は、層を使わずに作業用の絵で描く。

| 層 | 今の描き方 | 中に描き先を読む件があるとき |
|---|---|---|
| `SOURCE_OVER` で整数の平行移動のまとめ | 透明から始まる不透明度 1 の層 | 作業用の絵のまとめ（今のほかのまとめと同じ道・答えは同じ＝完了 `wintf-d2d-composite-rules` の決め） |
| 不透明度の層 | 透明から始まる層 | 物理の画素の作業用の絵（透明から）に中身を描き、`DrawBitmap`（不透明度・最近傍・整数の位置）で重ねる |
| 図形の切り抜きの層 | 背景の写しから始まる層 | 作業用の絵へ背景を `CopyFromBitmap` し、中身を描き、同じ図形の層（積む時点の基本の混ぜ方 `COPY`）の中へ `SOURCE_COPY` で戻す |
| 軸に沿う矩形の切り抜き | 切り抜き（層ではない） | そのまま（描き先の絵は切り抜きの中も今の画素を持つ） |

- 判定は「層の命令の対の間に、`MixMode::BlendAtop` の `Draw` か、`mix` が `BlendAtop` の `PushGroup` が在るか」。入れ子の `PushGroup` の中身は数えない（まとめの中身は自分の作業用の絵を読み、外の層の描き先を読まない）。まとめは自身の `mix` だけを数える。在れば上の表の右の道。無ければ今のまま（今のシェルの画素と描く手順は変わらない＝6.6）。
- 図形の切り抜きの層を作業用の絵の道で描くときは、作業用の絵の矩形を層の `contentBounds` と同じにする（戻すときの `SOURCE_COPY` は層の `contentBounds` の中で範囲の外へも効くため）。
- 図形の切り抜きの層は `element-clipping-option`（C31）が着地すると areka の計画からも出るので、この道はそのときに areka の答えにも効く。
- areka の計画が作るのは表の 1 行目（入れ子の面のまとめ）だけ。2・3 行目は wintf の公開の口（`MixMode`）の約束「層の中では、同じ層の中で先に描いた画素に効く」（`command.rs` の説明）を新しい腕でも守るための道。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 規則は 13＋26 ちょうど | MethodVocabulary | `CompositeRule`・`BlendKind` | — |
| 1.2 | 正規の名の綴りと使い方 | MethodVocabulary・PlanMix | `CompositeRule::name`・`BlendKind::name`・`Mix` の表示 | — |
| 1.3 | 別名を正規の名として解く | MethodVocabulary | 語の表・`from_name` | 語から画素まで |
| 1.4 | 正規の名を element・pattern で描く | ReaderWords・MethodVocabulary | `D2D_ELEMENT_WORDS`・語の表 | 語から画素まで |
| 1.5 | `blend-dither-fast` は未知 | MethodVocabulary・ReaderWords | 表に無い綴り | — |
| 1.6 | 当たらない `blend*`／`d2d*` は未知 | MethodVocabulary | 表に無い綴りは `Unknown` | — |
| 1.7 | 比べ方を保つ | ReaderWords・MethodVocabulary | 完全一致・`canonical_method_name` と同じ規則 | — |
| 2.1 | 重ね方は D2D の定義・§8 | DrawNodes・Docs | `MixMode::Composite`・§8 の行 | — |
| 2.2 | 別名の無い重ね方は範囲の外も D2D どおり | PlanMix・DrawNodes | `Mix::Composite`（範囲の切り抜きを付けない） | — |
| 2.3 | 今の重ね方の語の画素を保つ | PlanMix・DrawNodes | `Mix::SOURCE_OVER` ほかの写し・`replace` の範囲 | — |
| 3.1 | ブレンドは D2D の定義・§8 | DrawNodes・Docs | `MixMode::Blend` | — |
| 3.2 | 不透明どうしの色 | DrawNodes・wintf emit | `BlendImage` | — |
| 3.3 | ベース透明で overlay と同じ | wintf emit | `BlendImage` の式 | — |
| 3.4 | 新規透明・範囲の外は不変 | wintf emit | `BlendImage` は絵の外を変えない | — |
| 3.5 | 半透明の α は overlay と同じ | wintf emit | D2D の α の式 | — |
| 3.6 | `d2d-dissolve` の決定論 | DrawNodes・wintf emit | `MixMode::Blend(DISSOLVE)` | 範囲だけの描き直し |
| 3.7 | どこでも同じ規則 | PlanMix | `mix_of` の 1 か所 | 語から画素まで |
| 4.1 | `-source-atop` は F2・§8 | ReadDestination・Docs | `MixMode::BlendAtop` | 描き先を読む描き方 |
| 4.2 | ベース不透明でブレンドと同じ色 | ReadDestination | 写し → `BlendImage` → `SOURCE_ATOP` | 描き先を読む描き方 |
| 4.3 | ベース透明で何も載らない | ReadDestination | `SOURCE_ATOP` | 描き先を読む描き方 |
| 4.4 | α はベースのまま | ReadDestination | `SOURCE_ATOP` | 描き先を読む描き方 |
| 4.5 | 新規の薄さで薄く・透明と範囲の外は不変 | ReadDestination | `BlendImage` の式・R の外は描かない | 描き先を読む描き方 |
| 4.6 | 組み込みの合成だけで描く | ReadDestination | `CopyFromBitmap`・`BlendImage`・`DrawImage` | 描き先を読む描き方 |
| 5.1 | 光る 2 種は描かず warn | MethodVocabulary | 表に入れない（`Unknown`）・入口の `warn!` は今のまま | — |
| 5.2 | 近い規則へ読み替えない | MethodVocabulary | 表に入れない | — |
| 5.3 | 光る 2 種の台帳と §8 | Docs | 台帳 4 行・§8 の行 | — |
| 5.4 | 自前の効果の腕の余地 | MethodVocabulary・PlanMix・DrawNodes・ReadDestination | 足す腕だけで済む列挙・描き先を読む道の共有 | 描き先を読む描き方 |
| 5.5 | `draw-methods-glow` の brief と roadmap を PR へ | Docs | 起票済みのファイルを同じ PR に含める | — |
| 6.1 | element定義の順のベース | PlanMix | 今の `push_items` | 語から画素まで |
| 6.2 | コマ・着せ替えのベース | PlanMix | 今の `push_items` | 語から画素まで |
| 6.3 | 入れ子の面を 1 枚の絵として | PlanMix・DrawNodes・wintf emit | `NestWord::Mix`・`GroupBegin`・`VisualGroup.mix` | 語から画素まで・層の中 |
| 6.4 | 最初の element は写す | PlanMix | `first` の読み替え | 語から画素まで |
| 6.5 | はみ出しと外形は今のまま | （変えない） | `plan_bounds`・`plan_extent` | — |
| 6.6 | 今の語だけのシェルの画素を保つ | PlanMix・DrawNodes・ReadDestination | 写しの値・層の振り分けは描き先を読む件があるときだけ | 層の中 |
| 7.1 | 描ける語の行で記録を出さない | MethodVocabulary | `is_implemented_name` | — |
| 7.2 | 未知の語は 1 行 1 件 | MethodVocabulary | 表に無い綴り・今の入口 | — |
| 7.3 | 門は 1 か所 | MethodVocabulary | 語の表から `is_implemented`・`is_implemented_name` | — |
| 7.4 | ブレンドの口が無い Windows | wintf emit | `DrawMethod::BlendUnavailable(落とし先)` | 描き先を読む描き方 |
| 7.5 | 出し直さない | wintf emit・PlanMix | `report_once`・`debug!` | — |
| 8.1 | クリックの透過は合成の答え | （変えない） | 入れ物の読み戻し | — |
| 8.2 | 当たり判定と同じ答え | （変えない） | 入れ物の読み戻し | — |
| 8.3 | `dump_surface`・`--offline-dump` | （変えない） | 同じ `compose` | — |
| 8.4 | 範囲だけの描き直しのバイト一致 | wintf diff・ReadDestination | `hash_mix`・`unbounded`・R の決め方 | 範囲だけの描き直し |
| 8.5 | 1 フレーム遅らせない | ReadDestination | 合成の回の中で同期に描く | 描き先を読む描き方 |
| 9.1 | ブレンド・組の画素 | Tests | `draw_methods_blend_warp_tests` | — |
| 9.2 | 重ね方の画素 | Tests | `draw_methods_composite_warp_tests` | — |
| 9.3 | WARP ±1・描き直しはバイト | Tests | 檻の比べ方 | — |
| 9.4 | 綴りの解き | Tests | `method_words_tests`・`element_method_words_tests` | — |
| 9.5 | 入れ子と最初の element の画素 | Tests | `draw_methods_composite_warp_tests` | — |
| 9.6 | 例として使うテストの書き直し | Tests | 一覧の 8 か所 | — |
| 9.7 | 記録の数 | Tests | `shell_target_element_base_tests`・`plan_issues_tests` | — |
| 10.1 | 台帳 | Docs | `assets.toml` | — |
| 10.2 | §8 | Docs | `COMPAT_ARCHITECTURE.md` | — |
| 10.3 | 一覧と説明 | MethodVocabulary・ReaderWords・Docs | 各ファイルの頭の説明・tech.md | — |
| 10.4 | 実機 | Tests | `target\` の下の試験用のシェル・MCP の `dump_surface` | — |

## Components and Interfaces

| 部品 | 層 | 役目 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| MethodVocabulary | emo-compose `method.rs` | 規則の語彙・別名の表・門 | 1.1〜1.7, 5.1, 5.2, 5.4, 7.1〜7.3, 10.3 | parsers の正規化の規則 (P0) | Service, State |
| ReaderWords | parsers `element_method_words.rs` | element定義で画像にする綴り | 1.4, 1.5, 1.7 | なし | State |
| PlanMix | emo-compose `draw_plan.rs`・`plan_mix.rs` | 語 → `Mix`・項の列 | 1.2, 2.2, 2.3, 3.7, 6.1〜6.4, 6.6 | MethodVocabulary (P0) | Service |
| DrawNodes | emo-present `draw_nodes.rs` | `Mix` → `MixMode` | 2.1, 3.1, 3.6, 4.1, 5.4, 6.3 | PlanMix (P0)・wintf (P0) | Service |
| WintfMix | wintf `draw_content.rs`・`emit.rs`・`builder.rs`・`diff.rs` | 腕・描き方の決め・落とし先・同一性 | 3.2〜3.6, 7.4, 7.5, 8.4 | D2D (P0) | State |
| ReadDestination | wintf `emit_read.rs` | 描き先を読む描き方・層の振り分け | 4.1〜4.6, 5.4, 6.3, 6.6, 8.4, 8.5 | D2D (P0)・GroupWork (P1) | Service |
| Docs | 台帳・§8・tech.md | 今の働きの記述 | 2.1, 3.1, 4.1, 5.3, 5.5, 10.1〜10.3 | — | — |

### emo-compose

#### MethodVocabulary（`method.rs`）

| 欄 | 中身 |
|---|---|
| Intent | 書かれた語を、正規の名の規則（重ね方 13・ブレンド 26・組 25）か今の重ね方の語の意味へ 1 つの表で解き、「描けるか」を同じ表から答える |
| Requirements | 1.1〜1.7, 5.1, 5.2, 5.4, 7.1〜7.3, 10.3 |

**Responsibilities & Constraints**
- 規則の列挙は D2D の列挙の順に並べ、変種の名は D2D の列挙値の名（接頭辞を外した形）にする。`name()` が正規の名の後ろ（`source-over`・`linear-dodge`）を返す。`BlendKind` は 19 種から 26 種へ（`Add` → `LinearDodge`・`Divide` → `Division` に改め、`Dissolve`・`LinearBurn`・`SoftLight`・`VividLight`・`LinearLight`・`PinLight`・`Subtract` を足す）。光る 2 種は D2D の規則でないので入れない。
- `BlendKind` と `CompositeRule` は `#[non_exhaustive]` にしない（D2D の列挙は閉じていて、emo-present の写しの網羅 match が抜けを見つける）。`ComposeMethod` は今のまま `#[non_exhaustive]`。
- 語の表は 1 つの静的な表で、綴りを 1 回だけ書く（正規の名は `d2d-` ＋ `name()` ＋ 要れば `-source-atop` の規則で作り、ukadoc の別名は ukadoc の種類の綴りと `BlendKind` の組の並びから作る＝`element_method_words.rs` と同じ「種類の並びを 1 回だけ書く」形）。
- 比べ方: pattern定義は `canonical_method_name` と同じ規則（空白を落とし、小文字、`-`・`_` を除く）を語と表の両側に当てて比べる（確保しない）。element定義の完全一致は読み手の表が先に行う（1.7）。
- 表に無い綴り（`blend-dither-fast`・`d2d-dissolve-source-atop`・光る 2 種・`blend-nonsense`・`d2d-nonsense`）は `ComposeMethod::Unknown(原文)`（1.5・1.6・5.1・5.2）。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
/// D2D の重ね方 13 種（D2D1_COMPOSITE_MODE の順）。正規の名は `d2d-<name()>`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompositeRule {
    SourceOver, DestinationOver, SourceIn, DestinationIn, SourceOut, DestinationOut,
    SourceAtop, DestinationAtop, Xor, Plus, SourceCopy, BoundedSourceCopy, MaskInvert,
}

/// D2D のブレンド 26 種（D2D1_BLEND_MODE の順）。正規の名は `d2d-<name()>`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendKind {
    Multiply, Screen, Darken, Lighten, Dissolve, ColorBurn, LinearBurn, DarkerColor,
    LighterColor, ColorDodge, LinearDodge, Overlay, SoftLight, HardLight, VividLight,
    LinearLight, PinLight, HardMix, Difference, Exclusion, Hue, Saturation, Color,
    Luminosity, Subtract, Division,
}

/// ブレンド 1 つと、D2D の SOURCE_ATOP で閉じるか（正規の名 `d2d-<kind>-source-atop`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlendMode { pub kind: BlendKind, pub source_atop: bool }

impl CompositeRule { pub const ALL: [Self; 13]; pub const fn name(self) -> &'static str; }
impl BlendKind { pub const ALL: [Self; 26]; pub const fn name(self) -> &'static str; }
impl BlendMode {
    pub const fn new(kind: BlendKind) -> Self;   // source_atop: false
    pub const fn atop(kind: BlendKind) -> Self;  // source_atop: true（Dissolve は描けない値）
}

#[non_exhaustive]
pub enum ComposeMethod {
    Overlay, OverlayFast, Interpolate, Replace, Asis, Base, Reduce, // 今の重ね方の語（腕は保つ）
    Blend(BlendMode),               // ブレンドの正規の名と ukadoc の blend-*・旧い別名
    Composite(CompositeRule),       // 重ね方の正規の名（d2d-source-over ほか 13）
    Auto,
    Unknown(Box<str>),
}

impl ComposeMethod {
    pub fn from_name(name: &str) -> ComposeMethod;   // 表で引く・無ければ debug! と Unknown
    pub fn is_implemented(&self) -> bool;            // crate::draw_plan::mix_of(self).is_some()
}
pub fn is_implemented_name(name: &str) -> bool;      // 表の「描ける」綴りと確保せずに比べる
pub(crate) fn is_known_name(name: &str) -> bool;     // 表に在るか（Auto を含む）
```

- 事前条件: なし（どの文字列も受ける）。
- 事後条件: `is_implemented_name(w) == ComposeMethod::from_name(w).is_implemented()`（全部の綴り・大小・区切り・空白の揺れで）。`from_name(alias) == from_name(canonical)`（別名の表の全行。今の重ね方の語は Introduction の表の正規の名と同じ `Mix` へ写る）。
- 不変条件: 表の綴りは正規化して互いに異なる。正規の名は 64・ブレンドの別名は 53・今の重ね方の語は 9 綴り（`overlay`・`add`・`bind`・`overlayfast`・`interpolate`・`replace`・`asis`・`base`・`reduce`）と `auto`。`BlendMode::atop(Dissolve)` は表から作られず、`mix_of` は `None` を返す。

##### State Management

- 表は不変の静的な値。合成のたびに引かれる `is_implemented_name` は確保しない（今の約束のまま）。

**Implementation Notes**
- 名前と正規の名: `ComposeMethod` の今の重ね方の語の腕は「書かれた語の意味」の層として名を保つ。合成の規則を指す型（`CompositeRule`・`BlendKind`・`BlendMode`・計画の `Mix`）と記録・台帳・文書は正規の名で語る（1.2・設計の討議で決めたこと 6）。
- ファイルの頭の説明（「`blend-*` 群と `auto` は口だけ」）・`BlendKind` の「19 種」の説明を今の働きに直す（10.3）。
- 余地（5.4）: 自前の効果を足すときは `ComposeMethod` と `Mix` に腕を 1 本ずつ足し、表に行を足すだけで、今の腕・表の形・門の形は変えない（`#[non_exhaustive]` の `ComposeMethod` は下流の網羅 match を持たない）。

#### PlanMix（`draw_plan.rs`・`plan_mix.rs`）

| 欄 | 中身 |
|---|---|
| Intent | 語 → 計画の重ね方 `Mix` の 1 か所の写しと、項の列（層の最初の項・`replace` の範囲・まとめ） |
| Requirements | 1.2, 2.2, 2.3, 3.7, 6.1〜6.4, 6.6 |

**Contracts**: Service [x]

```rust
/// 計画の重ね方（D2D の値への写しは emo-present の 1 か所）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mix {
    Composite(CompositeRule),
    Blend(BlendMode),
}
impl Mix {
    pub const SOURCE_OVER: Mix = Mix::Composite(CompositeRule::SourceOver);
}
impl std::fmt::Display for Mix { /* 正規の名 d2d-… を書く */ }

pub(crate) fn mix_of(method: &ComposeMethod) -> Option<Mix>;
```

- 写しの表（`mix_of`）:

| 語の意味 | `Mix` |
|---|---|
| `Overlay`（`overlay`・`add`・`bind`）・`Asis`・`Base` | `Composite(SourceOver)` |
| `OverlayFast` | `Composite(SourceAtop)` |
| `Interpolate` | `Composite(DestinationOver)` |
| `Replace` | `Composite(BoundedSourceCopy)` |
| `Reduce` | `Composite(DestinationIn)` |
| `Composite(c)` | `Composite(c)` |
| `Blend(m)`（`m.kind == Dissolve && m.source_atop` を除く） | `Blend(m)` |
| `Auto`・`Unknown`・`Blend(atop(Dissolve))` | `None`（描けない） |

- `plan_mix.rs` は名の追随だけ: `Mix::SourceOver` → `Mix::SOURCE_OVER`、`Mix::Copy` → `Mix::Composite(BoundedSourceCopy)`（`replace` の範囲は `BoundedSourceCopy` のときだけ付ける・`d2d-source-copy` には付けない＝2.2）。`first` の読み替え・`not_over`・まとめの開閉は変えない。
- `NestWord::of` の「描けない語で指された子の面は平らに重ねる」は、`auto`・未知の語・光る 2 種だけに当たるようになる（6.3）。説明の文をそれに合わせる。
- `Display` は正規の名の綴りを返し、テストで「正規の名 → `from_name` → `mix_of` → `Display` が元の綴り」を 64 綴り全部で確かめる（1.2）。

### emo-present

#### DrawNodes（`draw_nodes.rs`）

| 欄 | 中身 |
|---|---|
| Intent | `Mix` を wintf の `MixMode` へ写す 1 か所 |
| Requirements | 2.1, 3.1, 3.6, 4.1, 5.4, 6.3 |

**Contracts**: Service [x]

```rust
pub(crate) fn mix_mode_of(mix: Mix) -> MixMode;
// Composite(c)                      → MixMode::Composite(D2D1_COMPOSITE_MODE_<c>)
// Blend(BlendMode { source_atop: false, kind }) → MixMode::Blend(D2D1_BLEND_MODE_<kind>)
// Blend(BlendMode { source_atop: true,  kind }) → MixMode::BlendAtop(D2D1_BLEND_MODE_<kind>)
```

- 13 と 26 の D2D の値は網羅 match で書く（別名も既定の腕も置かない）。テストで、13 の値が 0〜12 を、26 の値が 0〜25 をちょうど 1 回ずつ覆い、`ALL` の順の添字と D2D の値が一致することを確かめる（名の対応は網羅 match の行が正本）。
- 絵の葉は `VisualDrawContent` の欄 `mix_mode` に `mix_mode_of(mix)` を入れる（公開の欄なので新しい作り口は足さない）。まとめは `VisualGroup { mix: mix_mode_of(mix) }`。黒の塗りは今のまま `SOURCE_OVER`。
- 新しい WARP の檻 2 本は `draw_nodes.rs` の末尾から `#[cfg(test)] #[path = …]` で宣言する（ウェーブの約束・`shell_target.rs`・`offscreen.rs` に触らない）。

#### PresenterTiming（`presenter/timing.rs`・要約）

- `hash_frame` の `Blend` の腕を `mode.source_atop` に追随し、`Composite(rule)` の腕を足す（`d2d-xor` と `d2d-plus` のコマが同じ鍵に潰れないため・今の `Blend` の腕と同じ理由）。

### wintf

#### WintfMix（`draw_content.rs`・`emit.rs`・`builder.rs`・`diff.rs`）

| 欄 | 中身 |
|---|---|
| Intent | 混ぜ方の腕 `BlendAtop` と、描き方の決め・落とし先・同一性 |
| Requirements | 3.2〜3.6, 7.4, 7.5, 8.4 |

**Contracts**: State [x]

```rust
pub enum MixMode {
    Composite(D2D1_COMPOSITE_MODE),
    Blend(D2D1_BLEND_MODE),
    /// 下の画素とこのブレンドで混ぜた答えを、下の画素へ SOURCE_ATOP で閉じる。
    /// 合成の後の α は下の画素のまま。描く時点の下の画素（同じ層の中で先に描いた画素）を読む。
    BlendAtop(D2D1_BLEND_MODE),
}

pub(crate) enum DrawMethod {
    Image(D2D1_COMPOSITE_MODE),
    Blend(D2D1_BLEND_MODE),
    BlendAtop(D2D1_BLEND_MODE),
    /// ブレンドの描き方が無い。この重ね方で描く（Blend は SOURCE_OVER・BlendAtop は SOURCE_ATOP）。
    BlendUnavailable(D2D1_COMPOSITE_MODE),
    OutOfRange,
}
```

- `draw_method`: `BlendAtop(b)` は `b` が 0〜25 なら DC6 の有無で `BlendAtop(b)` か `BlendUnavailable(SOURCE_ATOP)`、範囲の外は `OutOfRange`（範囲の確かめが先＝今の順）。`BlendUnavailable` の `error!` は今の 1 つの印（プロセスで 1 度）を共有する（7.4・7.5）。
- 同一性: `builder.rs` の `hash_draw` と `diff.rs` の `hash_mix` に種類 `2u8` の腕を足す（重ね方・ブレンドと同じ数値でも別の鍵）。
- 範囲だけの描き直し: `unbounded` は `draw_method` が `Image` で `SOURCE_OVER` でないときだけ真のまま。`BlendAtop` は R の外を変えないので範囲を持つ件（`item_bounds` の `SOURCE_OVER` と同じ範囲）として扱う（8.4）。
- 全面の写し（`damage.rs` の `scroll_check`・前の画素を整数の差で写して描き直しを省く）: `Blend` と `BlendAtop` は今の `Blend` と同じく下の画素を読む件で、写しの候補から外さない。`DISSOLVE`（`Blend` と `BlendAtop` のどちらでも）は模様が描き先の座標で決まり、写して動かした画素と描き直した画素が一致しないので、写しの候補から外す。印は `diff.rs` の件の欄（`scroll_check` が見る `EntryKind::Draw` の欄）で付け、`damage.rs`（`balloon-text-visual-tree` が直す）には触らない形を先に取る。`damage.rs` に触らずに済まないと分かったら、実装の前にそのセッションと相談する。`composite_read_damage_tests.rs` に「`DISSOLVE` の件を含む部分木が整数で動いたとき、写しの道を取らず全部の描き直しとバイトで一致する」件を足す。
- `world_visual.rs`・`promotion_shape.rs` は既定と比べるだけで変えない（`BlendAtop` の件とまとめは自動の昇格の候補にならず、親の描画面に描く）。

#### ReadDestination（`emit_read.rs`）

| 欄 | 中身 |
|---|---|
| Intent | 描き先の今の画素を作業用の絵に写し、その上で混ぜてから描き先へ閉じる描き方と、層の中でもそれが同じ答えになる振り分け |
| Requirements | 4.1〜4.6, 5.4, 6.3, 6.6, 8.4, 8.5 |

**Responsibilities & Constraints**
- 描き先は `dc.GetTarget()` を `ID2D1Bitmap1` として読む（入れ物・まとめの作業用の絵・画面の外の描き手の絵はどれも wintf が持つ B8G8R8A8・α 掛け済みの絵）。
- 1 件の描き方は「System Flows の描き先を読む描き方」のとおり。作業用の絵と DC は `GroupWork` の控えを使い回し、控えの鍵は「節の実体と用途（まとめの中身・描き先の写し・不透明度の層の中身・図形の切り抜きの層の中身）」の組にする（`BlendAtop` で重ねるまとめは同じ実体で中身の絵と写しの絵の両方を持つため）。
- 層の振り分けは「層の中で描き先を読む件」の表のとおり。判定は `play` の中で層の命令の対の範囲を一度見るだけで、描き先を読む件が無い列の描く手順は今と同じ。
- 自前の効果の余地（5.4）: 「写す → 作業用の絵の上で混ぜる → 閉じる」の中の「混ぜる」を差し替え可能な 1 段にする（今は `BlendImage` だけ）。自前の効果（2 入力＝写した描き先と新規レイヤ）を足すときは、この段に腕を 1 本足し、閉じる重ね方（`SOURCE_ATOP` か、範囲の中を写す）を選ぶだけで済む。

**Contracts**: Service [x]

```rust
/// `image` を今の DC の変換 `to_px`（局所 → 物理）で、描き先の画素と `blend` で混ぜ、SOURCE_ATOP で閉じる。
/// `area` は描き先の物理の整数の矩形（空なら何もしない）。
/// # Safety
/// 呼び手が `dc` の BeginDraw の中で呼ぶ。`dc` と描き先の間に積んだ層が無い（play が振り分ける）。
pub(super) unsafe fn draw_blend_atop(
    dc: &ID2D1DeviceContext,
    dc6: &ID2D1DeviceContext6,
    image: &ID2D1Image,
    to_px: Matrix3x2,
    interpolation: D2D1_INTERPOLATION_MODE,
    blend: D2D1_BLEND_MODE,
    area: PxRect,
    work: &mut GroupWork,
    key: Entity,
) -> windows::core::Result<()>;

/// 命令の範囲に、描き先を読む件（BlendAtop の Draw か、mix が BlendAtop の PushGroup）が在るか。入れ子のまとめの中身は数えない。
pub(super) fn reads_destination(commands: &[DrawCommand]) -> bool;
```

- 事前条件: `dc` の的が `ID2D1Bitmap1`。`area` は的の大きさの中。
- 事後条件: `area` の外の描き先の画素は変わらない。`area` の中の答えは F2（research.md §4.3）＝ `N = BlendImage(S を D の上に)`・`結果 = N を D の上へ SOURCE_ATOP`。
- 失敗: 的が絵でない・作業用の絵を作れない・写しに失敗したときは、種類ごとにプロセスで 1 度 `error!`（実体・HRESULT・段）を残し、その件を `DrawImage(SOURCE_ATOP)` で描く（ブレンドの口が無い Windows と同じ見え方＝7.4 の落とし先にそろえる）。

**Implementation Notes**
- Integration: `emit.rs` の `draw_image` は `DrawMethod::BlendAtop` で `draw_blend_atop` を呼ぶ。`draw_group` の層の近道は `!reads_destination(inner)` を条件に足す。`play` の `PushOpacity`・`PushClipGeometry` は対の範囲に描き先を読む件があれば作業用の絵の道へ渡す。
- Validation: `emit_read_tests.rs`（WARP）で、`BlendAtop` の答えが「同じ下の画素の上に D の写し・`BlendImage`・`SOURCE_ATOP` を D2D で直に組んだ答え」と ±1、層の中（不透明度・図形・近道のまとめ）の答えが層を使わない同じ並びの答えと ±1、描き先を読む件の無い層の答えが今とバイトで一致することを固める。
- Risks: 件ごとに描き先の写しと命令の束の流し出し（flush）が入る（性能の節）。f16 の入れ物になれば作業用の絵も同じ形式にする（`compose-f16-precision` の再確認の印）。

### Docs（要約）

- 網羅台帳 `assets.toml`: `blend-*` の 55 行と旧い別名 2 行を、今の描く道（計画 → 描画の木の節 → GPU）とその語が写る正規の名で書き直す。`status` は描ける 51 行（新書式 26・`-fast` 付き 25）を `implemented` にし、旧い別名 2 行は `alias` のまま本文を直し、光る 2 種の 4 行は描かないまま（`vocabulary-only`）で「D2D に無い ukadoc 独自の合成で、この spec では描かない・描く spec は `draw-methods-glow`」と書く。`blend-dither-fast` は ukadoc に見出しが無いので行は無い。今の重ね方の語の行（`overlay`・`overlay-fast`・`interpolate`・`replace`・`reduce`）に写る正規の名を足す。外れた CPU の転写の名指し（`plan::flatten_surface`・`blit::execute`・「`overlay` だけを実装済み」）を残さない（10.1・5.3）。
- §8 の行（10.2・別々の行だけ足す）: ⑴ 重ね方とブレンドの見え方は D2D の定義に従う ⑵ 正規の名 `d2d-*` は areka の語で SSP は知らない（書いたシェルは SSP では描かれない） ⑶ `-fast` は D2D のブレンドを D2D の `SOURCE_ATOP` で閉じる組（式 F2・ベースが半透明の所で F1 と違う） ⑷ `blend-dither`＝`d2d-dissolve`（座標の取り方は描き先の画素の座標） ⑸ `replace`＝`d2d-bounded-source-copy` ⑹ ukadoc に無い D2D の重ね方は範囲の外にも D2D どおりに効く ⑺ 光る 2 種は描かない（`draw-methods-glow`） ⑻ 入れ子の面は 1 枚の絵として規則で重ね、最初の element は正規の名も別名も写す ⑼ ブレンドの口を持たない Windows では `-source-atop` でない語は `d2d-source-over`、`-source-atop` の語は `d2d-source-atop` で描く。
- 説明の直し: `method.rs` の頭と `BlendKind` の説明・`element_method_words.rs` の頭と `is_image_element_method` の説明・tech.md の 1903 の行（10.3）。
- `draw-methods-glow` の brief と roadmap の行（起票済み）をこの spec の PR に含める（5.5）。

## Data Models

### 語・意味・規則の対応

| 層 | 型 | 値の数 | 持ち主 |
|---|---|---|---|
| 書かれた綴り（element定義） | `&str` の完全一致 | 今の 8＋`BLEND_ELEMENT_WORDS` 57＋`D2D_ELEMENT_WORDS` 64 | parsers |
| 語の意味 | `ComposeMethod` | 今の重ね方の語 7・`Blend`・`Composite`・`Auto`・`Unknown` | emo-compose `method.rs` |
| 規則（正規の名） | `CompositeRule`・`BlendKind`・`BlendMode` | 13＋26＋25＝64 | emo-compose `method.rs` |
| 計画の重ね方 | `Mix` | 64（`Composite` 13・`Blend` 51） | emo-compose `draw_plan.rs` |
| 節の混ぜ方 | wintf `MixMode` | `Composite` 13・`Blend` 26・`BlendAtop` 25 | wintf |

- 正規の名の綴りの規則: `d2d-` ＋ 列挙値の名から接頭辞を外し小文字・`_` を `-`（`CompositeRule::name`・`BlendKind::name` が後ろを返す）。組は `d2d-<blend>-source-atop`。
- 別名の対応は requirements.md の Introduction の 2 つの表のとおり（`blend-add`→`d2d-linear-dodge`・`blend-divide`→`d2d-division`・`blend-dither`→`d2d-dissolve`・`blend-<k>-fast`→`d2d-<k'>-source-atop`・`overlaymultiply`→`d2d-multiply-source-atop`・`overlayscreen`→`d2d-screen-source-atop`・今の重ね方の語は決め 2）。

## Error Handling

### Error Strategy

| 起きること | 扱い | 記録 |
|---|---|---|
| 表に無い語（未知・`blend-dither-fast`・光る 2 種） | 描かない・読み込みは失敗にしない | 今のまま: 読み込みの入口の 1 行 1 件の `warn!`（element）／`plan_issues` の 1 件 1 行（pattern）・計画は `debug!` |
| DC6 が無い（1903 より前） | `Blend` は `SOURCE_OVER`・`BlendAtop` は `SOURCE_ATOP` で描く | `error!` をプロセスで 1 度（今の印を共有） |
| 混ぜ方の値が範囲の外 | `SOURCE_OVER` | `error!` を 1 度（今のまま） |
| 描き先を読めない（的が絵でない・作業用の絵を作れない・写しの失敗） | その件を `SOURCE_ATOP` で描く | `error!` を 1 度（実体・HRESULT・段） |
| 装置の失い | 今の `EndDraw` と `note_draw_failure` の道に乗る | 今のまま |

- panic にしない。合成のたびや `always` の周ごとに `warn!` 以上を出し直さない（7.5）。

## Testing Strategy

見本の色と下の画素は wintf の `emit_blend_tests.rs` と同じ値（F＝RGB(51,102,204)・B1＝不透明 RGB(153,77,179)・B2＝α 128 の RGB(77,230,102)）を使い、種類ごとの `f(F, B)` はその見本（D2D の Blend effect の文書の式で手計算した値）から引く。α の式（D2D の基本の式と F2）はテストの中で計算する。比べ方は乗算済みの各成分 ±1、範囲だけの描き直しはバイト一致（tech.md Testing）。

### Unit Tests

- `method_words_tests.rs`: 正規の名 64 綴りがそれぞれ期待の規則と組へ解け、`Mix` の `Display` が元の綴りに戻る。別名 59 綴りが表のとおりの正規の名と同じ値になる。`blend-dither-fast`・`d2d-dissolve-source-atop`・光る 2 種の 4 綴り・`blend-nonsense`・`d2d-nonsense`・`d2d-` が `Unknown` で描けない。表の綴りが正規化して一意。`is_implemented_name` と `from_name().is_implemented()` が全部の綴りと揺れ（大小・`-`・`_`・空白）で一致。parsers の `BLEND_ELEMENT_WORDS`・`D2D_ELEMENT_WORDS` の各綴りが、光る 2 種を除いて描ける語になる（1.1〜1.7・9.4）。
- `element_method_words_tests.rs`: `D2D_ELEMENT_WORDS` が 64 綴りで、どれも画像の element。大文字の綴り・`d2d-dissolve-source-atop` は画像の element にならない（1.4・1.7）。
- `draw_plan.rs`（同じファイルのテスト）・`draw_nodes_tests.rs`: 写しの表の各行・`mix_of` が在るのは描ける語のときちょうど・`mix_mode_of` の 13 と 26 が D2D の値を 1 回ずつ覆う（2.1・3.1・5.4）。
- `emit_blend_tests.rs`: `draw_method` の `BlendAtop` の範囲・DC6 の有無・落とし先の値（7.4）。

### Integration Tests（WARP）

- `draw_methods_blend_warp_tests.rs`: シェル（`surfaces.txt` の element定義）を画面の外の描き手で組み、ブレンド 26 種と `-source-atop` 25 のそれぞれで、ベース不透明・半透明・全透明、新規半透明・全透明、新規レイヤの範囲の外の 6 点を固める（3.2〜3.5・4.2〜4.5・9.1）。`d2d-dissolve` は同じ入力で 2 回描いた画素の一致と、新規不透明・全透明の所の画素を固める（3.6）。
- `draw_methods_composite_warp_tests.rs`: 重ね方 13 種の 6 点と範囲の外（2.1・2.2・9.2）。今の重ね方の語の別名と正規の名が同じ画素（`overlay`＝`d2d-source-over` ほか 6 組・`replace` と D2D の `BOUNDED_SOURCE_COPY` を直に描いた答えの一致＝2.3）。入れ子の面をブレンドと `-source-atop` の語で指したときの画素（6.3・9.5）。最初の element が `-source-atop` の語・`d2d-source-atop`・`d2d-source-in` のときに写す（6.4・9.5）。コマ（pattern定義）と着せ替えで同じ語が同じ規則で描かれる（3.7・6.2）。
- `emit_read_tests.rs`（wintf）: `BlendAtop` の答え・層の中（不透明度・図形の切り抜き・近道のまとめ）・描き先を読む件の無い層の今との一致（4.1・6.6）。
- `composite_read_damage_tests.rs`（wintf）: `BlendAtop` の件・`DISSOLVE` の件・範囲の外へ効く重ね方（`SOURCE_IN`・`SOURCE_COPY`）の件・不透明度の層／図形の切り抜きの層／近道のまとめの中の `BlendAtop` の件・`BlendAtop` で重ねるまとめの件で、範囲だけの描き直しと全部の描き直しがバイト一致（8.4・9.3）。`reads_destination` が入れ子のまとめの中身を数えないことは純粋なテストで固める。
- 今の画素を保つことの檻（2.3・6.6）: 完了 `draw-methods-canon` の `draw_methods_warp_tests.rs` の期待は変えず、そのまま今の重ね方の語の画素の檻にする（別名と正規の名の一致は同じ `Mix` へ写るので檻にならない）。`replace` は拡大 1.0・1.25・1.5 で「今の `SOURCE_COPY`＋範囲の切り抜き」と「`BOUNDED_SOURCE_COPY`＋範囲の切り抜き」を描き比べ、バイトで一致することを固める（設計の討議で決めたこと 5）。
- 記録: `shell_target_element_base_tests.rs` で `blend-multiply`・`d2d-multiply` の行は描けない描画メソッドの `warn!` が 0、光る語の行は 1 行 1 件。`plan_issues_tests.rs` で描ける語の面を何度組んでも warn 0（7.1・7.2・9.7）。

### 書き直す今のテスト（9.6・research.md §2.7）

| ファイル | 直し |
|---|---|
| `method.rs` の `seven_meanings_are_implemented`・`blend_kind_is_fully_enumerated` | `Blend` が描けることへ・26 種の網羅 |
| `draw_plan.rs` の `blend_spellings_stay_undrawable`・`mix_exists_exactly_when_drawable` | 光る 2 種だけが描けない・`blend-add` は描ける |
| `draw_plan_tests.rs` の `BLEND_ELEMENT_WORDS[0]` | 光る語（`blend-add-glow`）へ |
| `log_firing_tests.rs` の `Blend(Multiply)` の例 | `Unknown("blend-add-glow")` へ（記録の確かめは同じ） |
| `plan_issues_tests.rs` の `blend-multiply` の例 | 光る語へ |
| `shell_target_element_base_tests.rs` の `blend-multiply` の行 | warn 0 へ反転・光る語の行で 1 件 |
| seriko `table.rs` の `frames[2]` | `is_implemented()` が真へ（期待 1 か所） |

### 実機（10.4）

- ワークツリーの `target\` の下に試験用のシェル（ブレンド・`-source-atop`・重ね方の代表と、入れ子・最初の element・着せ替え）を置き、実機の areka で表示して MCP の `dump_surface` の画素を WARP の見本と見比べる。読み込みの記録で描ける語の `warn!` が 0 件であることを確かめる。SSP の環境は変えない（決め 7）。

## Performance & Scalability

- `-source-atop` でない語と重ね方の語は今の 1 回の `DrawImage`／`BlendImage` のまま。
- `-source-atop` の語 1 件ごとに、R の大きさの GPU の写し 1 回・作業用の DC の `BeginDraw`/`EndDraw` 1 回・命令の束の流し出し 1 回が増える。作業用の絵は実体と大きさが同じ間は使い回す（`GroupWork` の控え）。範囲だけの描き直しでは R を描く矩形と交わる件だけが描かれる（`emit_within` の今の間引き）。
- 層の振り分けは、描き先を読む件を中に持つ層だけに効く（無い列の手順と性能は今のまま）。

## 設計の討議で決めたこと

2026-11-28 の設計の討議で、6 件とも推奨のとおりに決めた。

1. **`-source-atop` は wintf の「描き先を読む」描き方で作る（道 B）**: 計画は 1 項 1 節のままで、ベースの絵の作り方を知らない。描き先の写しは物理の画素の格子で取るので、element ごとの行列の変換が入っても式が崩れない。自前の効果（2 入力）も同じ道に乗る。道 A（計画がベースの項を写し直してまとめを `SOURCE_ATOP` で閉じる）は採らない。
2. **wintf の腕は `MixMode::BlendAtop(D2D1_BLEND_MODE)`**: 要件が要るのは `SOURCE_ATOP` で閉じる形だけ。自前の効果を足すときは腕を 1 本足し、今の腕は変えない。一般の形 `BlendClosed { blend, close }` は採らない。
3. **不透明度の層・図形の切り抜きの層の中の描き先を読む件も、作業用の絵で描いて同じ答えを守る**: 「層の中では同じ層で先に描いた画素に効く」は wintf の公開の口の約束で、図形の切り抜きの層は `element-clipping-option` の着地で areka の計画からも出る。
4. **`d2d-dissolve` の擬似乱数の座標は描き先の画素の座標と仮定する**: 範囲だけの描き直しのバイト一致（`composite_read_damage_tests.rs`）で確かめ、崩れたら `DISSOLVE` の件も描き先を読む描き方（R の作業用の絵の上で混ぜて範囲の中を写す）へ回す。
5. **`replace` は、拡大 1.0・1.25・1.5 で今の `SOURCE_COPY`＋範囲の切り抜きとバイトで一致すれば、D2D の `BOUNDED_SOURCE_COPY` の値で描く（範囲の切り抜きの節も残す）**: 一致しなければ今の `SOURCE_COPY`＋切り抜きのまま描き、`replace` を `d2d-bounded-source-copy` の別名から外す。そのときは要件の決め 2 に戻って開発者に報告する。
6. **`ComposeMethod` の今の重ね方の語の腕（`Overlay` ほか）は名を保ち、規則を指す型（`CompositeRule`・`BlendKind`・`BlendMode`・`Mix`）だけを正規の名にする**: 腕は「書かれた語の意味」の層で、描く答えに関わらない seriko・runtime・compose の使い手まで名の付け替えを届かせない。`BlendMode` の欄を `source_atop` に改めるため、emo-present の `presenter/timing.rs` と `timing_tests.rs` を直す。