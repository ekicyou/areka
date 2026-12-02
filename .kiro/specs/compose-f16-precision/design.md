# 設計: compose-f16-precision

## Overview

**目的**: wintf の Direct2D の合成に、ゴーストごとに選ぶ合成の色空間（`ComposeMode`＝`U8`／`F16`）を一番上の 1 か所に置く。既定の `U8` は今の 8 ビットの道そのまま（文字を含め今と同じ答え）。`F16` は途中の入れ物を `R16G16B16A16_FLOAT`・α 掛け済みにし、D2D の決まりどおり線形の値（scRGB）で混ぜる拡張の道。WUC の描画面はどちらでも f16 の scRGB にして、HDR の画面と将来の 3D の描画を受ける出口にする。

**使う人**: ゴーストの作者と利用者（宣言の無いゴーストは今と同じ・`f16` を選んだゴーストは重ねても半透明でも縞やにじみが積もらない・HDR の画面でも白が SDR の白の明るさで出る）。当たり判定・MCP の画像出力・テストの読み手は、今と同じ 8 ビット BGRA の値を受け取る。areka 向けの作者は、ゴーストの `descript.txt` の `areka.compose` で合成の色空間を、シェルとバルーンの `descript.txt` の `areka.colorspace` で絵の素材の色空間（`AssetColorSpace`＝`Srgb`／`Linear`）を宣言できる。

**変わること**: 途中の入れ物の形式と D2D の途中の精度は、wintf の `color.rs` の「合成の色空間から形式を引く」1 つの関数で決まる。合成の色空間は wintf の描画面の木の根に付く component で、emo-surface と、その兄弟の文字の根（文字の差し込み口・箱の文字・矢印の印の面）のどれにも、そのゴーストの同じ値が付く。素材の色空間は、読み込みの一番手前（`gpu_atlas` が頁から等倍で記録する leaf）で 1 回だけ合成の色空間へ直す。描画面へ写す 1 回に色の変換（`U8` ならガンマの値→線形、どちらも白の倍率）を入れ、読み戻しは `U8` ならそのまま、`F16` ならガンマをかけて 8 ビットへ直して返す。合成の手順（描く順・重ね方・描き直しの範囲）は変えない。

**この形を選んだ理由（測りから）**: research.md §12.3・§12.11 で、f16 の的では D2D が字の覆いを線形の的として補正し、ガンマの値を入れても線形の色を入れても焼いた α が最大 70 段ずれ、描画の設定でも戻せないと分かった。この補正は線形の値で混ぜることを前提にしていると読める。f16 にガンマの値を入れて今の見え方を保つ形は、D2D の決まり（f16＝scRGB）に反し、α のずれがそのまま字の太さに出る（§12.13 で太さの比は k=1.5 で白い字 0.82・黒い字 1.22）。線形の値で混ぜる形は、字の色と背景によって太くも細くもなる（§12.13。`U8` に近い組と遠い組があり、最大の差は 21 組のうち 12 組でガンマの値の形の方が小さい）ので、`U8` に近いことは理由にせず、D2D の決まりに沿うことを理由にする。そこで既定は今の 8 ビットの道を残してバイトで同じにし、f16 は D2D の決まりどおり線形の値だけを持つ拡張の道として、ゴーストが選ぶ形にした。

### Goals

- 宣言の無いゴースト（`U8`）の答えを、文字を含め今とバイトで同じにする。
- `F16` のゴーストでは、途中の入れ物（合成の入れ物・まとめの作業用の絵・文字を焼く絵・読み戻しの一時の絵・D2D の内部の途中）を f16 の線形の値で持ち、8 ビットへの丸めを画面の出口と読み戻しの 1 回だけにする。
- 形式を切り替えるのは合成の色空間の 1 か所だけ。ひとつのゴーストのすべての木が同じ形式で描く。
- シェルとバルーンの素材の色空間を、読み込みの一番手前で 1 回だけ合成の色空間へ直す。
- 描画面をどちらでも f16 scRGB にし、HDR の画面では SDR の白の明るさで写し、明るさの変化を OS の通知で受けて描き直す。
- `F16` で差が出る場面を、8 ビットの見本の離れと並べて決定論のテストで示す。

### Non-Goals

- 3D の描画とそのスワップチェーン（出口の形式と色の尺度を 1 か所で決めるだけ）。
- 劇（play 層）ごとの合成の色空間（後の spec がこの 1 か所を広げる）。
- HDR の明るさ（1.0 を超える値）で描くこと・トーンマップ・広い色域。利用者の設定の口。
- `F16` の字の太さを `U8` へ寄せる手当て（違いの向きと大きさは字の色と背景で変わる・research.md §12.13）。
- 画像を 16 ビットのまま読むこと。画像の頁の形式・当たりの ID の描き先（`id_target.rs` の形式と答え）・当たり判定の作り。

## Boundary Commitments

### This Spec Owns

- **合成の色空間**（`ComposeMode`）と、そこから途中の入れ物の形式・D2D の途中の精度を引く 1 か所（wintf `ecs/graphics/color.rs`）。描画面の形式と色の尺度の定数。
- 合成の色空間を Visual の根から描画面へ届けること（`surface_tone`）。
- 途中の入れ物から描画面へ写す 1 回の**色の変換**（`U8` はガンマの値→scRGB、どちらも白の倍率）。
- 読み戻し（1 画素・全体・積んで後で受け取る読み）で、合成の色空間に応じて**今と同じ 8 ビット BGRA のガンマの値**を返すこと。
- 素材の色空間（`AssetColorSpace`）の、読み込みの一番手前での**合成の色空間への 1 回の直し**（`gpu_atlas` の leaf と塗り）と、書き手が数で与える色の直し（`F16` のとき）。
- 窓のある画面の **SDR の白の明るさと HDR かどうかの読み**と、変化の通知を受けて描画面を写し直すこと。
- ゴーストの `descript.txt` の `areka.compose` と、シェルとバルーンの `descript.txt` の `areka.colorspace` の読みと、その値をゴーストの木の根・emo の世界へ載せる道。

### Out of Boundary

- 描く順・重ね方・描き直しの範囲の決め方（`draw-methods-canon`・`draw-methods-blend`・`wintf-d2d-composite-rules` の決めのまま）。
- 画像の頁の形式（8 ビットのまま）。当たりの ID の描き先の形式と答え（8 ビットのまま。作る口の呼び出しを合わせるだけ）。
- 当たり判定の閾値 128・`1-(1-a)(1-b)` の重ね方の作り（8 ビットの値のまま今と同じ）。
- フェードの働き（`text-reveal-fade`・`balloon-scroll-fade`・`element-animation-easing` が後で同じ口を使う）。
- 3D のスワップチェーンを作ること。劇ごとの合成の色空間。

### Allowed Dependencies

- windows 0.62.2 の今の機能（`Win32_Graphics_Direct2D`〔`Direct2D_Common` が含む〕・`Win32_Graphics_Dxgi_Common`・`Graphics_DirectX`・`UI_Composition`）。D2D の組み込みの効果 `CLSID_D2D1ColorManagement`・`CLSID_D2D1WhiteLevelAdjustment` と `ID2D1DeviceContext5::CreateColorContextFromDxgiColorSpace`。
- 足した機能の語: `Win32_Devices_Display`（`DisplayConfigGetDeviceInfo`）と `Graphics_Display`（`DisplayInformation` の `AdvancedColorInfoChanged`）。workspace の `Cargo.toml` の windows の機能の行に足し済み（依存の crate は増えず `Cargo.lock` は変わらない・research.md §12.9）。
- 依存の向き（`Cargo.toml` の実際の辺）: `areka` / `areka-session` / `areka-runtime` → `areka-emo-text` → `areka-emo-present` → `areka-emo-compose`。`areka-emo-present` と `areka-emo-text` はそれぞれ `wintf` に直に依存する。`areka-emo-present` は `areka-emo-text` を知らない。wintf は emo の crate を知らない。合成の色空間と素材の色空間は emo-compose の値として `EmoWorld` で運び、emo-present が合成の色空間を wintf の `ComposeMode` へ写す。

### Revalidation Triggers

- `color.rs` の形式・色の尺度・`ComposeMode` の語が変わるとき（将来の 3D の spec・play 層の spec・フェードの 3 本が引く）。
- 読み戻しの返す形（`[u8; 4]`・1 行＝幅×4 バイトの BGRA のガンマの値）が変わるとき（当たり判定・MCP・WARP の画素の檻）。
- `SurfaceComposite::copy_to`／`copy_rect_to`／`new` の形が変わるとき（`render.rs` が呼ぶ）。
- `areka.compose`・`areka.colorspace` の名前と値が変わるとき（`doc/COMPAT_ARCHITECTURE.md`・作者）。

## Architecture

### Existing Architecture Analysis

- `render.rs`（触らない）は毎回 `SurfaceComposite::new(&shared_dc, size)`→`note_composite_created()`→`compose_planned(...)`→WUC の `BeginDraw`→`copy_to`／`copy_rect_to`→`EndDraw`→`mark_presented()` の順で呼ぶ。描き直しの合図は `Changed<SurfaceGraphicsDirty>` だけで、`damage::plan` は根・拡大・節が同じで `presented` が真なら `Skip`、`presented` が偽なら写しだけ（PresentOnly）を返す。
- `render.rs` は形式を知らない。`SurfaceComposite::new` の形を変えずに形式を決めるため、`note_composite_created` が `SurfaceGraphics.tone` の合成の色空間を見て、形式が違えば入れ物を作り直させる（下の「作る回の形式」）。
- `CopyFromBitmap`（`shift`・`copy_area`・`read_pixel`・`read_all`）は形式が同じ絵の間でしか通らない。`DrawImage` は形式をまたいで描ける。
- 共有の DC（`core.rs`）はゴーストをまたいで共有される。`SetRenderingControls` の設定は DC に残る（research.md §12.7 で WUC の `BeginDraw` の DC にも残ると見た）。そのため精度の設定は DC を作るときの 1 回ではなく、描く回の始めに合成の色空間で掛ける。
- 描画面の木: `OwnSurface` を持つ Visual（emo-present の `mount.rs` が作る `emo-surface` と、emo-text が窓の下に置く文字の差し込み口・箱の文字・矢印の印の面）が根。自動で上げた子孫は根の `update_draw_trees` の中で組まれ、別の描画面になる。バルーンは別の窓の下の別の木。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph areka_side
        GhostDescript[ゴーストの descript txt]
        AssetDescript[シェルとバルーンの descript txt]
        ModeReader[emo present compose_mode]
        SpaceReader[emo present asset_space]
        EmoWorld[emo compose EmoWorld]
        Atlas[emo present gpu_atlas と draw_nodes]
        Mount[emo present mount]
        Text[emo text 文字を焼く絵]
        Snapshot[emo present snapshot と offscreen]
    end
    subgraph wintf_graphics
        Color[color 形式 色の尺度 変換]
        Tone[surface_tone 合成の色空間と白の倍率]
        DisplayCfg[com display_config]
        Composite[composite 入れ物]
        Emit[emit 節の絵]
        Effects[color_effects 効果の列]
        Readback[readback と read_pixel read_all]
        Surface[systems surface 描画面]
        Render[render 触らない]
    end
    GhostDescript --> ModeReader --> EmoWorld
    AssetDescript --> SpaceReader --> EmoWorld
    EmoWorld --> Atlas
    EmoWorld --> Mount
    EmoWorld --> Text
    EmoWorld --> Snapshot
    Atlas --> Effects
    Mount --> Tone
    DisplayCfg --> Tone
    Tone --> Composite
    Render --> Composite
    Composite --> Emit
    Composite --> Effects
    Composite --> Readback
    Color --> Composite
    Color --> Emit
    Color --> Readback
    Color --> Surface
    Color --> Effects
    Color --> Text
```

- **選んだ形**: 今ある口を広げる形に、形式と色の尺度の決めを `color.rs` の 1 か所へ集める形を重ねる（research の案 B）。形式の分かれ道は `color::intermediate_format(mode)` と `color::prepare_dc(dc, mode)` の 2 つの関数の中だけに置き、ほかのファイルは合成の色空間を受けてこの 2 つを呼ぶだけにする（節ごと・面の種類ごとの分かれ道を持たない）。
- **境界の分け方**: 形式・変換・精度の設定は `color.rs`、効果の列は `color_effects.rs`、合成の色空間と白の倍率を描画面へ届ける係は `systems/surface_tone.rs`、OS から明るさを読む係は `com/display_config.rs`。`composite.rs` はそれらを使って描き・写し・読むだけ。素材の色空間の直しは `gpu_atlas.rs` の leaf と塗りの所だけ。
- **守る今の形**: `render.rs` が呼ぶ口の形を変えない。読み戻しの返す型（`PixelRead::Pixel([u8; 4])`・`SurfaceImage::Pixels`・`OffscreenImage`）を変えない。
- **steering との合い方**: GPU（D2D）で描く。色の変換は D2D の組み込みの効果で行い、自前の shader を足さない。読み戻しの 8 ビットへの直しだけ CPU（読み手が CPU で受ける値なので、ここで直すのが一次）。明るさの変化はプッシュ（OS の通知）で受け、毎フレーム問い合わせない。状態（合成の色空間）は宣言から決まり、ベースウェアの判断を足さない。失敗は `error!`／`warn!` を残す。

### 選ばなかった形

- **f16 にガンマの値を入れて今の混ぜ方を保つ形**（前の設計・タスク 1.1〜4.2 の実装の形）: D2D は f16 の的を scRGB（線形）として扱い、字の覆いを線形の的として補正する。ガンマの値を入れると焼いた α が最大 70 段ずれ、描画の設定でも戻せなかった（research.md §12.3）。ガンマの値のまま混ぜるので、ずれがそのまま字の太さに出る（太さの比は k=1.5 で白い字 0.82・黒い字 1.22・§12.13）。D2D の決まりに反する値を持つ形は、後の効果（色の効果・3D の受け）とも食い違う。
- **シェルだけ線形を宣言する形**（`areka.blendspace` をシェルの木ごとに持つ形）: 同じゴーストのシェルの木とバルーンの木で形式と尺度が分かれ、劇（play 層）でシェルとバルーンを並べて描くときに混ざる。合成の色空間はゴーストの 1 か所に置き、素材の色空間は読み込みの手前で直す属性に分けた。
- **`f16` のゴーストでも文字だけ `u8` で焼く形**（バルーンの素材の色空間が `srgb` のときに文字を 8 ビットのまま焼いて、焼いた字の絵を今と同じに保つ案）: 採らない。後のバルーンの文字の動き（フェード・文字ごとの変換）は、文字の絵を木のほかの節と同じ途中の入れ物の上で重ね、変換して描く。文字だけが別の形式と色の尺度に残ると、その重ねと変換の所で形式と尺度の境目ができ、動きの途中で値を直す所が増えて壊れる。形式の決めは合成の色空間の 1 か所だけにする。
- **文字の濃さを計算し直して `u8` の太さへ寄せる形**: 描画の設定の組で寄せても、焼いた α と色の差は 54 段より良くならなかった（research.md §12.11）。小細工で寄せず、`f16` の字の太さ（線形の値で混ぜ終えた見えは字の色と背景で変わる・§12.13）は拡張の道の見え方として受け入れる。

### Technology Stack

| 層 | 選んだもの | この spec での役 | メモ |
|---|---|---|---|
| 描画 | Direct2D 1.1〜（windows 0.62.2） | `F16` の途中の入れ物・`SetRenderingControls` の 16BPC_FLOAT | 今の依存のまま |
| 色の変換 | D2D の Color management 効果（品質 BEST・DXGI の色空間の color context） | `U8` の写しでガンマの値→scRGB、素材の直し（ガンマを外す・かける） | `CreateColorContextFromDxgiColorSpace` は Windows 10 1703 から |
| 白の倍率 | D2D の White level adjustment 効果 | HDR の画面で SDR の白の明るさ÷80 nit を掛ける | 性質の組は入力 80×倍率・出力 80（research.md §12.4） |
| 画面 | WUC `CreateDrawingSurface(R16G16B16A16Float, Premultiplied)` | f16 scRGB の描画面（どちらの合成の色空間でも） | 実 GPU で確かめ済み（research.md §12.7・§12.8） |
| 明るさの読み | `QueryDisplayConfig`＋`DisplayConfigGetDeviceInfo` | 窓のある画面の SDR の白の明るさと HDR かどうか | 実装済み（research.md §12.10） |
| 明るさの通知 | `WM_DISPLAYCHANGE`・`WM_DPICHANGED`・画面の移り・`DisplayInformation.AdvancedColorInfoChanged` | 読み直しの印 | 明るさの変化は WinRT の通知でしか届かない（research.md §12.9） |

## File Structure Plan

### Directory Structure

```
crates/wintf/src/
├── com/
│   ├── display_config.rs        # 済: HMONITOR から SDR の白の明るさ(nit)と HDR かどうかを読む
│   ├── display_config_tests.rs
│   └── display_info.rs          # 5.2: IDisplayInformationStaticsInterop の自前の宣言と AdvancedColorInfoChanged の受け
├── ecs/window_proc/
│   └── lifecycle_tests.rs       # 新: 出口の明るさを読み直す印の答え
└── ecs/graphics/
    ├── color.rs                 # 済→直す: ComposeMode・形式を引く関数・SurfaceTone{mode, white_scale}・変換・8 ビットへの直し・prepare_dc(mode)
    ├── color_tests.rs
    ├── color_effects.rs         # 済→直す: 写しの列を ComposeMode で・degamma_image と regamma_image
    ├── color_effects_tests.rs
    ├── composite_damage_bitmap_tests.rs # 新: composite_damage_tests.rs から分けた、絵の件の変形と補間の答え
    ├── composite_tone_tests.rs  # 新: 合成の色空間ごとの入れ物の答え
    ├── format_tests.rs          # 新: 合成の色空間ごとの形式・描画面・ID の描き先を読む
    ├── readback_f16_tests.rs    # 済→直す: 両方の合成の色空間で 3 つの読みが同じ値・控え・HDR に依らない
    ├── systems/
    │   ├── surface_tone.rs      # 新: OutputMonitor・根の ComposeMode を描画面へ届ける・白の明るさの変化で写し直しを頼む
    │   └── surface_tone_tests.rs
    └── visual/draw/
        └── emit_precision_tests.rs # 新: F16 で差が出る場面と 8 ビットの見本の離れ・U8 との違い
crates/areka-emo-present/src/
├── compose_mode.rs              # 新: ゴーストの descript.txt の areka.compose を読む
├── compose_mode_tests.rs
├── asset_space.rs               # blend_space.rs を置き換える: シェルとバルーンの descript.txt の areka.colorspace を読む
├── asset_space_tests.rs
├── draw_nodes_tone_tests.rs     # 新: 素材の直し（LeafTone）ごとの節の答え
└── presenter_compose_mode_tests.rs # 新: presenter が合成の色空間を根へ付ける答え
crates/areka-runtime/src/
└── assets_compose_tests.rs      # 新: 印の絵が持ち主の areka.colorspace を持つ答え
crates/areka/src/offline_dump/
└── offline_dump_compose_tests.rs # 新: 書き出しが合成の色空間を渡す答え
```

### Modified Files

wintf:
- `ecs/graphics/mod.rs` — 公開（`color` の定数・`ComposeMode`・`intermediate_format`・`prepare_dc`・`degamma_image`／`regamma_image`）。`BlendSpace` の公開を外す。
- `ecs/graphics/composite.rs` — `SurfaceComposite` が `tone.mode` で入れ物・1×1 と全体の写し先・平行移動の作業用の絵の形式を引く。`compose`／`compose_partial` の始めに `prepare_dc(dc, mode)`。`copy_to`／`copy_rect_to` は `present_image(mode, white_scale)` を通す。`read_pixel`／`read_all` は `U8` なら 8 ビットをそのまま、`F16` なら `to_bgra8` で直す。
- `ecs/graphics/components.rs` — `SurfaceGraphics.tone` の合成の色空間と、作りたての入れ物の形式が違えば作り直させる（下の「作る回の形式」）。
- `ecs/graphics/visual/draw/emit.rs` — `GroupWork::take` が描き先の入れ物の合成の色空間で形式を引き、作った DC に `prepare_dc(dc, mode)`。
- `ecs/graphics/readback.rs` — 的と staging のテクスチャと一時の絵を、基の入れ物の合成の色空間の形式で作る。受け取りで `U8` はそのまま詰め、`F16` は `rows_to_bgra8` で直す。
- `ecs/graphics/offscreen.rs` — `render_tree_offscreen` が根の `ComposeMode` を読んで入れ物へ渡す。
- `ecs/graphics/id_target.rs`・`id_target_tests.rs` — `ID_FORMAT` の明示（済）。
- `ecs/graphics/systems/surface.rs` — 描画面の形式は `SURFACE_FORMAT`（済）。
- `ecs/graphics/visual/mod.rs` — `ComposeMode` を Visual の根の component として公開。
- `ecs/app.rs`・`ecs/window_proc/lifecycle.rs`・`ecs/window_proc/window_pos.rs` — 出口の明るさを読み直す印（5.2 で作業中）。
- `ecs/world/mod.rs` — `surface_tone` の系を `PreRenderSurface` に並べる。
- テストの足場: `visual/draw/emit_test_support.rs`・`emit_group_work_tests.rs`・`emit_read_tests.rs` の自前の的と写し先を合成の色空間で選べる形にし、今の檻は `U8` で回す。`crates/wintf/tests/graphics/composite_systems_test.rs` の `read_wuc_surface` は f16 の描画面を読む形（済）。
- 文書: `visual/draw/README.md` と `composite.rs` の doc の形式の記述。

emo の側:
- `areka-emo-compose/src/world.rs`・`lib.rs` — `EmoWorld` の `BlendSpace` の欄を、`ComposeMode`（`U8` 既定・`F16`）と `AssetColorSpace`（`Srgb` 既定・`Linear`）の 2 つの欄へ置き換える。
- `areka-emo-present/src/shell_target.rs` — `read_blend_space` を `asset_space::read_asset_space` に替え、読み込みの口が受けたゴーストの `ComposeMode` と一緒に、作る `EmoWorld` へ載せる。
- `areka-emo-present/src/balloon.rs` — 基層 `descript.txt` から同じ `read_asset_space` で読み、バルーンの `EmoWorld` へ載せる。読み込みの口がゴーストの `ComposeMode` を受けて載せる。
- `areka-emo-present/src/gpu_atlas.rs` — leaf と塗りの直し（`LeafTone`＝素材と合成の組から決まる `None`／`Degamma`／`Regamma`）。今の `linear_leaf`／`linear_fill` は `Degamma` の場合になる。
- `areka-emo-present/src/draw_nodes.rs` — `sync` が `BlendSpace` の代わりに `LeafTone` を受ける（作業中の差分の形を引き継ぐ）。
- `areka-emo-present/src/mount.rs`・`presenter/show.rs` — `emo-surface` を作るとき `EmoWorld` の合成の色空間を wintf の `ComposeMode` として根に付け、`sync`／`prepare` に `LeafTone` を渡す。
- `areka-emo-present/src/offscreen.rs`・`presenter/snapshot.rs` — `render_plan` が `EmoWorld` の 2 つの値を受け、使い捨ての根に `ComposeMode` を付け、`LeafTone` で節を組む。
- `areka-emo-present/src/lib.rs` — `compose_mode`・`asset_space` の宣言（`blend_space` を外す）。
- `areka-emo-text/src/viewbox_draw_record.rs`・`viewbox_draw.rs` — 文字を焼く絵の形式を `intermediate_format(mode)` で引き、DC に `prepare_dc(dc, mode)`。`F16` のときは筆の色を `srgb_to_linear` で線形の値にする。
- `areka-emo-text/src/viewbox_draw_glyphs.rs`（新） — `F16` の行の字を走りの順に描く受け手（単色は f16 へ直に・色つきの字形は絵として取り込む）。テストは `viewbox_draw_glyphs_tests.rs`（WARP）。
- `areka-emo-text/src/surface.rs`・`surface_window_child.rs`・`marker_surface.rs`・`actor_present.rs` — 文字の根に合成の色空間を付けて控え、違えば描き手ごと作り直す。`marker_bitmap` が `LeafTone` を通す。
- `areka-emo-text/tests/compose_tone_test.rs`（新） — 本番の装着の道で、窓の下の描画面の色空間と、字・矢印・印・色つきの字形の画素（WARP）。
- `areka-emo-present/src/balloon_marker.rs`・`balloon_definitions.rs`、`areka-runtime/src/shell_box_assets.rs`・`assets.rs` — 印の絵に、持ち主の `areka.colorspace` を持たせる（`MarkerImage.asset`）。
- ゴーストを起こす・読み込み直す・着せ替える所（`areka-session` の起動の準備・本体の `offline_dump/mod.rs`・MCP の解決の手前）— ゴーストの `ghost/master/descript.txt` から `compose_mode::read_compose_mode` を呼び、シェルとバルーンの読み込みの口へ渡す。触らない `mcp/dump_surface.rs`・`mcp/dump_balloon.rs` はこの道の先にあり、渡された `EmoWorld` を使うだけ。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に `areka.compose` と `areka.colorspace` の行。

触らないファイル（ウェーブの約束）: `crates/wintf/src/ecs/graphics/systems/render.rs`・`crates/areka/src/mcp/dump_surface.rs`・`crates/areka/src/mcp/dump_balloon.rs`・`crates/areka-parsers/src/shell/{model,decode}.rs`・`crates/areka-emo-atlas/src/manifest.rs`。`gpu_atlas.rs`・`draw_nodes.rs` は素材の色空間の直しの所としてだけ触る（今のウェーブで走っている兄弟は触らない）。`.kiro/steering/roadmap.md` の約束の行は着地（`/kiro-complete`）のときに直す。

## System Flows

### 描く・写す・読む

```mermaid
sequenceDiagram
    participant R as render
    participant SG as SurfaceGraphics
    participant C as SurfaceComposite
    participant E as emit
    participant W as WUC 描画面
    participant RB as 読み手
    R->>C: new dc size
    R->>SG: note_composite_created
    SG->>C: tone を写す 合成の色空間と白の倍率 形式が違えば作り直し
    R->>C: compose_planned
    C->>E: prepare_dc mode のうえで節を描く 節の葉は読み込みの手前で直し済み
    R->>W: BeginDraw
    R->>C: copy_to
    C->>W: U8 ならガンマ→線形 そして白の倍率 F16 なら白の倍率だけ
    RB->>C: read_pixel read_all enqueue
    C->>RB: U8 はそのまま F16 はガンマをかけて 1 回だけ丸め
```

- 色の尺度を直すのは、読み込みの一番手前の 1 回（素材→合成）と、描画面へ写す 1 回（合成→scRGB）だけ。途中の入れ物どうしの写し（`shift`・`copy_area`・まとめ）は値を変えない（1.6）。
- 読み戻しは描画面を読まない（4.3）。

### 作る回の形式

- `render.rs` は `SurfaceComposite::new(&dc, size)` を呼ぶだけで合成の色空間を渡さない。`new` は既定の `U8` で作る。`note_composite_created` が `SurfaceGraphics.tone` を写すとき、`tone.mode` が `F16` なら、同じ呼び出しの中で入れ物と 1×1 の写し先を `F16` の形式で作り直す（`compose_planned` の前なので、作った回から正しい形式で描く・1 フレーム遅らせない）。作り直しに失敗したときは今の作る口の失敗の道（`error!` と入れ物を捨てる・1.8）。
- 合成の色空間が変わる（ゴーストを読み込み直す）ときは、emo-surface の木ごと作り直されるので、入れ物は新しい値で作られる。文字の根（差し込み口・箱の文字・印の面）は、装着先の値が控えた値と違えば emo-text が文字の面と印の面を描き手ごと作り直す。`surface_tone` が根の値の変化を見つけたときも入れ物を捨てて全部描き直す（違う尺度の値を混ぜない）。

### 明るさの変化と読み込み直し

```mermaid
graph TB
    Notice[WM_DISPLAYCHANGE WM_DPICHANGED 画面の移り AdvancedColorInfoChanged] --> Mark[出口の明るさを読み直す印]
    Mark --> Read[display_config で SDR の白と HDR を読む]
    Read --> Same{前と同じ}
    Same -->|同じ| Done[何もしない]
    Same -->|違う| Push[窓の下の描画面の tone を替える]
    Push --> Present[request_present と dirty]
    Present --> Copy[次の描く回で写しだけ]
    Reload[ゴーストを起こす 読み込み直す] --> ReadMode[areka.compose を読む]
    ReadMode --> Worlds[シェルとバルーンの EmoWorld に載せる]
    Switch[着せ替え] --> ReadSpace[areka.colorspace を読む]
    ReadSpace --> Worlds
    Worlds --> Respawn[emo-surface を作り直す 根に ComposeMode]
    Respawn --> Fresh[新しい入れ物で全部描く]
```

- 印が立ったときと窓が作られたときだけ読む（7.5・7.6）。毎フレーム読まない。
- 白だけが変わったときは合成し直さず写しだけ。合成の色空間が変わったときは入れ物を捨てて全部描き直す。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 合成の入れ物を合成の色空間の形式で | composite・color | `intermediate_format(mode)` | 作る回の形式 |
| 1.2 | まとめの作業用の絵も同じ | emit `GroupWork` | `GroupWork::take` | 描く |
| 1.3 | 文字を焼く絵も同じ | emo-text | `target_props` | 描く |
| 1.4 | F16 は D2D の内部の途中を f16・U8 は今のまま | color `prepare_dc(dc, mode)` | `prepare_dc` | 描く |
| 1.5 | 切り替えは一番上の 1 か所だけ | color の 2 つの関数・根の `ComposeMode` | — | — |
| 1.6 | F16 の丸めは出口と読み戻しだけ | composite・emit・color_effects | `copy_to` | 描く |
| 1.7 | 装置を失った後も同じ形式 | 作る口が `tone.mode` を引く | — | — |
| 1.8 | f16 を作れないときは今の失敗の道 | composite・emit・readback・surface | 作る口の `Err` | エラー処理 |
| 1.9 | f16 は線形の値だけ | gpu_atlas の直し・emo-text の筆の色 | `LeafTone` | 描く |
| 2.1 | 宣言なしは U8 | compose_mode | `read_compose_mode` | 読み込み |
| 2.2 | U8 の形式・精度・重ね方は今と同じ | color・emit（変更なし） | — | 描く |
| 2.3 | U8 の読み戻しはバイトで同じ | composite・readback | `read_pixel` | 読む |
| 2.4 | U8 の文字はバイトで同じ | emo-text（U8 は今のまま） | — | 描く |
| 2.5 | U8 の混ざり方を変えない | emit（変更なし） | — | — |
| 3.1〜3.6 | F16 の場面 A〜C と見本 | `emit_precision_tests` | `render_tree_offscreen` | テスト |
| 3.7 | F16 の丸めの起きない描き方はバイトで同じ | color `to_bgra8`・degamma の往復 | — | 読む |
| 3.8 | F16 の半透明は 1 段以内 | f16 の入れ物 | — | 読む |
| 3.9 | 変換の下の補間は線形の値の上 | gpu_atlas の leaf の直し（research.md §12.2） | — | テスト |
| 4.1〜4.3 | 読み戻しの形と読む物 | composite・readback | — | 読む |
| 4.4 | U8 はそのまま | composite・readback | — | 読む |
| 4.5 | F16 はガンマをかけて 1 回丸め | color `to_bgra8` | — | 読む |
| 4.6 | 3 つの読みで同じ値 | composite・readback | — | 読む |
| 4.7 | 閾値と α の重ね方は 8 ビット | readback `surface_alpha_at`（変更なし） | — | 読む |
| 4.8 | 控えを返す | composite `PixelReadState` | — | 読む |
| 4.9 | MCP の画像の形 | readback・offscreen（読み手は触らない） | — | 読む |
| 4.10 | 読み戻しは HDR に依らない | 白の倍率は写しだけ | — | 読む |
| 5.1 | 今の檻を U8 で今のまま | 今の WARP の檻 | — | テスト |
| 5.2 | F16 の檻は線形の正確な値で | `emit_precision_tests`・F16 の檻 | — | テスト |
| 5.3・5.4 | 差分と上げ下げの一致を両方で | 今のテストを合成の色空間で回す | — | テスト |
| 5.5 | 形式のテストを合成の色空間ごとに | `format_tests` | — | テスト |
| 5.6 | WARP と実 GPU の分け方 | テストの置き場 | — | テスト |
| 5.7 | ID の描き先は完全一致 | id_target（`ID_FORMAT`） | — | テスト |
| 6.1〜6.3 | 入れ物の数・大きさ・形式のテスト | composite・readback・`format_tests` | — | — |
| 7.1 | 描画面はどちらでも f16 scRGB | systems surface・color | `SURFACE_FORMAT` | 写す |
| 7.2 | U8 は写す 1 回でガンマ→線形・F16 はそのまま | color_effects `present_image(mode)` | `copy_to` | 写す |
| 7.3 | SDR の画面では白＝1.0 | surface_tone・color_effects | — | 写す |
| 7.4 | HDR の画面では SDR の白÷80 | display_config・surface_tone | — | 明るさ |
| 7.5・7.6 | 通知で受ける・画面の移り | app・lifecycle・window_pos・display_info・surface_tone | 印 | 明るさ |
| 7.7 | 読めないとき warn と 1.0 | surface_tone | — | エラー処理 |
| 7.8 | 形式と色の尺度は 1 か所 | color `SURFACE_FORMAT` | — | — |
| 7.9 | 変換の決定論のテスト | `color_tests`・`color_effects_tests` | — | テスト |
| 7.10 | 描画面が実 GPU で出る | `composite_systems_test` | `read_wuc_surface` | テスト |
| 8.1〜8.2 | `areka.compose` の読み | compose_mode | `read_compose_mode` | 読み込み |
| 8.3 | ゴーストのすべての木と画面の外の道へ | EmoWorld・mount・offscreen・snapshot | — | 読み込み |
| 8.4 | 起こす・読み込み直すで読み直す | ゴーストを起こす所 | — | 読み込み |
| 8.5〜8.8 | `areka.colorspace` の読み | asset_space | `read_asset_space` | 読み込み |
| 8.9 | 読み込みの手前で 1 回だけ直す | gpu_atlas `LeafTone` | `degamma_image`・`regamma_image` | 描く |
| 8.10 | 数の色は sRGB・F16 では筆を作る所で線形へ | color `brush_color`・emo-text・gpu_atlas の塗り | `brush_color` | 描く |
| 8.11 | 頁は 8 ビットのまま | 頁は今のまま・直しは leaf の列 | — | 描く |
| 8.12 | 着せ替えで描き直す | mount（作り直し） | — | 着せ替え |
| 8.13 | 対応表に記録 | `doc/COMPAT_ARCHITECTURE.md` | — | — |
| 8.14 | 鍵・組・届きのテスト | `compose_mode_tests`・`asset_space_tests`・`gpu_atlas_tests`・`surface_tone_tests` | — | テスト |

## Components and Interfaces

| 部品 | 層 | 役 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| color | wintf graphics | 合成の色空間・形式・変換・8 ビットへの直し・精度の設定 | 1.4, 1.5, 1.7, 1.9, 4.5, 6.2, 7.8, 7.9 | windows（P0） | Service, State |
| color_effects | wintf graphics | 写しの効果の列・素材の直しの列 | 1.6, 7.2, 7.3, 7.4, 8.9 | color（P0）・D2D の効果（P0） | Service |
| SurfaceComposite の変更 | wintf graphics | 合成の色空間の入れ物・tone を持って写す・読み戻し | 1.1, 1.6, 1.8, 2.3, 4.1〜4.10, 6.1 | color・color_effects（P0） | Service, State |
| GroupWork と emit の変更 | wintf draw | 合成の色空間の作業用の絵 | 1.2, 1.4, 2.2 | color（P0） | Service |
| readback の変更 | wintf graphics | 積んで後で受け取る読み | 4.3〜4.6, 4.9 | color（P0） | Batch |
| surface_tone | wintf systems | 合成の色空間を根から描画面へ・白の変化で写し直し | 1.5, 7.3〜7.7, 8.3 | display_config（P0）・app の印（P1） | State, Event |
| display_config・display_info | wintf com | 画面の SDR の白と HDR・色の情報の変化の通知 | 7.4〜7.7 | `Win32_Devices_Display`・`Graphics_Display`（P0） | Service, Event |
| compose_mode | emo-present | `areka.compose` を読む | 2.1, 8.1, 8.2, 8.8 | areka-parsers `parse_kv`（P2） | Service |
| asset_space | emo-present | `areka.colorspace` を読む | 8.5〜8.8 | areka-parsers `parse_kv`（P2） | Service |
| 素材の直し | emo-present gpu_atlas・draw_nodes | leaf と塗りを合成の色空間へ 1 回だけ直す | 1.9, 3.9, 8.9, 8.10, 8.11 | wintf `degamma_image`・`regamma_image`（P0） | Service |
| 値の運び | emo-compose・emo-present・ゴーストを起こす所 | 2 つの値を EmoWorld から根と画面の外の道へ | 8.3, 8.4, 8.12 | wintf `ComposeMode`（P0） | State |
| 文字を焼く絵の変更 | emo-text | 合成の色空間の焼く絵・DC の精度・筆の色 | 1.3, 1.4, 2.4, 8.10 | wintf color（P0） | — |

### wintf graphics

#### color（`crates/wintf/src/ecs/graphics/color.rs`）

| 項 | 中身 |
|---|---|
| 役 | 合成の色空間から途中の入れ物の形式と精度を引く 1 か所。描画面の形式と色の尺度の定数・色の変換・8 ビットへの直し |
| 要件 | 1.4, 1.5, 1.7, 1.9, 4.5, 6.2, 7.8, 7.9 |

**責務と制約**
- 形式の値はここにしか書かない。ほかのファイルは `intermediate_format(mode)` と定数を引く（書き漏れは `format_tests` が捕まえる）。
- 形式と精度の分かれ道は `intermediate_format` と `prepare_dc` の中だけ。合成の色空間のほかの条件（面の数・フェード・HDR・素材の色空間・面の種類）で形式を変える関数を持たない（1.5）。
- 変換は sRGB の決まり（IEC 61966-2-1 の区分の式）。CPU の側の正本で、GPU の効果の答えを確かめる見本にもなる。

**契約**: Service [x] / State [x]

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Component)]
pub enum ComposeMode { #[default] U8, F16 }               // Visual の根に付ける

pub fn intermediate_format(mode: ComposeMode) -> DXGI_FORMAT; // U8: B8G8R8A8_UNORM / F16: R16G16B16A16_FLOAT
pub const ID_FORMAT: DXGI_FORMAT;                        // B8G8R8A8_UNORM（当たりの ID の描き先だけ）
pub struct SurfaceFormat { pub dxgi, pub wuc, pub alpha, pub color_space }
pub const SURFACE_FORMAT: SurfaceFormat;                 // R16G16B16A16_FLOAT・Premultiplied・RGB_FULL_G10_NONE_P709（どちらの合成の色空間でも）
pub const SCENE_WHITE_NITS: f32 = 80.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SurfaceTone { pub mode: ComposeMode, pub white_scale: f32 } // 既定 { U8, 1.0 }

pub fn srgb_to_linear(v: f32) -> f32;
pub fn linear_to_srgb(v: f32) -> f32;
pub fn white_scale(hdr: bool, sdr_white_nits: f32) -> f32;
pub fn f16_to_f32(bits: u16) -> f32;
pub fn to_bgra8(pixel: [u16; 4]) -> [u8; 4];             // F16 の線形の値（α 掛け済み）→ BGRA 8 ビット・ガンマの値・α 掛け済み
pub fn rows_to_bgra8(mapped: &[u8], pitch: u32, size: (u32, u32), mode: ComposeMode) -> Vec<u8>; // U8 は行を詰めるだけ・F16 は to_bgra8
pub fn brush_color(srgb: D2D1_COLOR_F, mode: ComposeMode) -> D2D1_COLOR_F; // 数の色（sRGB）を合成の色空間へ: U8 はそのまま / F16 は r・g・b を srgb_to_linear（α は変えない）
pub fn prepare_dc(dc: &ID2D1DeviceContext, mode: ComposeMode); // U8: bufferPrecision = UNKNOWN（今の既定）/ F16: 16BPC_FLOAT。tileSize は今の値のまま
```

- `to_bgra8`: α が 0 なら 0、そうでなければ `c / a` を `linear_to_srgb` に通し、`a` を掛けてから四捨五入（α 掛け済みの関係を保つ）。α は `round(a × 255)`（4.5）。今の `BlendSpace::Linear` の枝がこれになる。今の `BlendSpace::Srgb` の枝（f16 にガンマの値を入れる前提）は消す（1.9）。
- `brush_color` は数で与える色を筆や色にする所のすべてが通る 1 つの口（下の「数の色」）。数の色はいつも sRGB として受け、素材の色空間（`areka.colorspace`）を見ない（8.10）。
- `prepare_dc` は描く回の始めに掛ける（共有の DC は合成の入れ物の `compose`／`compose_partial`、まとめの DC は `GroupWork::take`、画面の外・読み戻し・全体の読みの DC はその回、文字の DC は焼く回）。WUC の `BeginDraw` の DC は描画面がいつも f16 なので、`copy_to` で `prepare_dc(dc, F16)`。`U8` で `UNKNOWN` に戻すのは、DC に前の回の設定が残る（research.md §12.7）ため（2.2）。
- 研究の R1（research.md §12.1）: 層の中の入れ物は的の形式に従う。`U8` の的は層の有無・精度の設定に依らず 8 ビットで、今と同じ。

**実装メモ**
- 統合: `wintf::ecs::color` として公開（emo-text・emo-present が使う）。`ComposeMode` は `visual/mod.rs` から Visual の根の component として公開する。
- 検証: `color_tests.rs`（GPU なし）。

#### color_effects（`crates/wintf/src/ecs/graphics/color_effects.rs`）

| 項 | 中身 |
|---|---|
| 役 | D2D の組み込みの効果で、写しの色の変換と、素材の直しの列を作る |
| 要件 | 1.6, 7.2, 7.3, 7.4, 8.9 |

**契約**: Service [x]

```rust
/// 描画面へ写す絵: U8 なら ColorManagement(G22_P709 → G10_P709・BEST・PREMULTIPLIED) → WhiteLevelAdjustment、
/// F16 なら WhiteLevelAdjustment だけ。white_scale が 1.0 のときも同じ列を通す。
pub(crate) fn present_image(dc: &ID2D1DeviceContext, source: &ID2D1Bitmap1, tone: SurfaceTone) -> Result<ID2D1Image>;

/// ガンマを外した絵: ColorManagement(G22_P709 → G10_P709・BEST・PREMULTIPLIED)。srgb の素材を F16 へ。
pub fn degamma_image(dc: &ID2D1DeviceContext, image: &ID2D1Image) -> Result<ID2D1Image>;

/// ガンマをかけた絵: ColorManagement(G10_P709 → G22_P709・BEST・PREMULTIPLIED)。linear の素材を U8 へ。
pub fn regamma_image(dc: &ID2D1DeviceContext, image: &ID2D1Image) -> Result<ID2D1Image>;
```

- 今の `present_image` の `Srgb` の列が `U8`、`Linear` の列が `F16` になる（列の中身は変えない）。
- 白の効果の性質は `Input = 80 × white_scale`・`Output = 80`（research.md §12.4）。
- 研究の R6（research.md §12.7）: 効果は WUC の `BeginDraw` の DC の上で作って描ける。写すたびに作る（`shortcut: 写すたびに効果を作る、写しの時間が測りで目立ったら同じ装置の DC で使い回せるか確かめて入れ物に控える`）。
- 精度（research.md §12.6・§12.8）: WARP の Color management 効果は表で近似し、線形の値の絶対差は倍率 1 で 4.79e-4。実 GPU では 1.384e-3。どちらも 8 ビットへ戻すと α 1 の全 256 段が元の段とバイトで同じ・α 0.5 で最大 1 段。WARP のテストは絶対差の上限 `1e-3 × white_scale`（α 0.5 の帯は `5e-4`）と 8 ビットの往復で、実 GPU のテストは 8 ビットへ戻した ±1 段だけで確かめる。白の効果だけの列は f16 の 1 ULP の幅。
- `regamma_image` の精度は 4.1 のテストに足す（G10→G22 は research.md §12.11 で 8 ビットで最大 1 段と見た）。
- 失敗: `copy_to` は値を返さない（`render.rs` の口）。効果を作れないときは `error!`（入れ物の大きさと世代・段・HRESULT）を残し、更新の範囲を透明で `Clear` してから終え、写しを失った印（`Cell<bool>`）を立てる。`presented()` はこの印が立っていれば偽を返し、`surface_tone` の係（`retry_lost_present`）が次の回に `SurfaceGraphicsDirty` を変えて写し直す（済）。

#### SurfaceComposite の変更（`composite.rs`）

| 項 | 中身 |
|---|---|
| 役 | 合成の色空間の入れ物で合成し、tone を持って描画面へ写し、読み戻しを 8 ビットで返す |
| 要件 | 1.1, 1.6, 1.8, 2.3, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.8, 4.10, 6.1 |

**契約**: Service [x] / State [x]

```rust
impl SurfaceComposite {
    pub(crate) fn new(dc: &ID2D1DeviceContext, size: (u32, u32)) -> Result<Self>; // 形は今のまま・U8 で作る
    pub(crate) fn tone(&self) -> SurfaceTone;
    pub(crate) fn set_tone(&mut self, dc: &ID2D1DeviceContext, tone: SurfaceTone) -> Result<()>; // mode が違えば入れ物と 1×1 を作り直す
    pub(crate) fn request_present(&mut self);
    pub(crate) fn copy_to(&self, dst: &ID2D1DeviceContext, offset: POINT);            // present_image(tone) を通す
    pub(crate) fn copy_rect_to(&self, dst: &ID2D1DeviceContext, rect: PxRect, offset: POINT);
    pub(crate) fn draw_intermediate(&self, dst: &ID2D1DeviceContext, offset: POINT); // 値を変えずに描く（読み戻し用）
    pub(crate) fn read_pixel(&self, x: u32, y: u32) -> Result<[u8; 4]>;  // U8: 8 ビットの 1×1 をそのまま / F16: to_bgra8
    pub(crate) fn read_all(&self, device: &ID2D1Device) -> Result<Vec<u8>>; // rows_to_bgra8(.., tone.mode)
}
```

- 状態: `tone`（既定 `{U8, 1.0}`）・写しを失った印。`note_composite_created` が作りたての入れ物へ `SurfaceGraphics.tone` を `set_tone` で写す（作る回の形式）。
- 入れ物の数: 入れ物 1 枚と 1×1 の写し先は今のまま（形式は合成の色空間から）。平行移動の作業用の絵と全体の読みの写し先は呼び出しの間だけ（6.1）。
- 控え: `PixelReadState.last` は返す `[u8; 4]` を `(x, y, generation)` で持つ（4.8）。
- 白の倍率は `copy_to` の中だけで掛かる。読み戻しは掛けない（4.10）。
- 研究の R5（research.md §12.5）: f16 の `CPU_READ | CANNOT_DRAW` の写し先を D2D が作れて `Map` できる。

#### GroupWork と emit の変更（`visual/draw/emit.rs`）

- `GroupWork::take` は描き先の入れ物の合成の色空間で `intermediate_format(mode)` を引いて絵を作り、作った DC に `prepare_dc(dc, mode)` を掛ける。描き先を読む描き方（`copy_area` の `CopyFromBitmap`）は、作業用の絵と描き先の形式がいつも同じなので通る。
- emit は合成の色空間で描き方の分かれ道を持たない。`F16` の木の節の `command_list` は読み込みの手前で直した値（線形の値）なので、今と同じ重ね方（`SOURCE_OVER`・`BlendImage`・`draw_blend_atop`）で描けば線形の値で混ざる。研究の R2（research.md §12.2）で、D2D は変換を効果の手前へ押し下げず、k=1.5 と回転の下でも補間は線形の値の上で起きると分かったので、変換の効果を通す分かれ道は足さない。

#### readback の変更（`readback.rs`）

**契約**: Batch [x]
- 起こり: `enqueue_surface_read(world, owner)`（形は今のまま）。
- 中身: 的と staging の D3D11 のテクスチャと上げた子孫の一時の絵を、基の入れ物の `intermediate_format(tone.mode)` で作り、DC に `prepare_dc(dc, mode)`。基の入れ物を `draw_intermediate`、上げた子孫を一時の絵へ `draw_intermediate` してから `DrawImage(SOURCE_OVER)` で重ねる。上げた子孫は同じ木なので同じ合成の色空間（1.5）。
- 受け取り: `PendingSurfaceRead::finish` が `rows_to_bgra8(mapped, pitch, size, mode)` で 1 行＝幅×4 バイトの BGRA にする。`U8` は今と同じバイト（4.4）。
- 当たり判定の `surface_alpha_at`・`over` は 8 ビットの `read_pixel` の値を受けるので変えない（4.7）。

#### systems/surface_tone（`systems/surface_tone.rs`）

| 項 | 中身 |
|---|---|
| 役 | 根の `ComposeMode` と窓の画面の白の倍率を、木の描画面へ届ける |
| 要件 | 1.5, 7.3, 7.4, 7.5, 7.6, 7.7, 8.3 |

**契約**: State [x] / Event [x]

- 合成の色空間の解決（`resolve_compose_mode`）: `Added<SurfaceGraphics>` か、祖先の `Changed<ComposeMode>` のある描画面について、自分から根へ上って最初に見つかる `ComposeMode`（無ければ `U8`）を `SurfaceGraphics.tone.mode` に書く。自動で上げた子孫も根の値を受ける。入れ物があり値が違うときは入れ物を捨て、`SurfaceGraphicsDirty` を変える（全部描き直す）。
- 白の倍率（`update_output_white`）: 窓に `OutputMonitor { hmonitor, white_scale }` を持たせる。窓ができたとき、または `App` の「出口の明るさを読み直す」印が立ったとき、窓の `MonitorFromWindow` から `display_config::read` で読み、`white_scale(hdr, nits)` を出す。前と違えば、その窓の下の描画面の `tone.white_scale` と入れ物を替え、`request_present` と `SurfaceGraphicsDirty` を変える（合成し直さず写しだけ）。`info!`（窓・HMONITOR・HDR・nit・倍率）を 1 行残す。
- 読めないとき: `warn!`（窓・HMONITOR・HRESULT）を残し、`white_scale = 1.0` で描き続ける（7.7）。
- 写し直し（`retry_lost_present`）: 写しを失った印の立った入れ物を持つ描画面の `SurfaceGraphicsDirty` を変える。
- 並び: `PreRenderSurface` で `deferred_surface_creation_system` の後、`RenderSurface` の前。

**イベント**（research.md §12.9 の測りで決め済み）
- 受ける通知: `WM_DISPLAYCHANGE`（HDR の入り切り）、`WM_DPICHANGED` と `WM_WINDOWPOSCHANGED` で `MonitorFromWindow` が前と違う（画面の移り）、`DisplayInformation`（`IDisplayInformationStaticsInterop::GetForWindow`・IID `7449121C-382B-4705-8DA7-A795BA482013` を自前で宣言）の `AdvancedColorInfoChanged`（明るさの変化はこれでしか届かない）。どれも `App` の印を立てるだけ。`AdvancedColorInfoChanged` を受けるには窓のスレッドに `DispatcherQueue` が要る。
- Windows 11 22621 より古い Windows では `DisplayInformation` の通知を使わず、ほかの通知で読み直す（滑り棒の変化は次にそのどれかが届いたときに写る）。その道に入ったことを `info!` で 1 回残す。

#### display_config（`com/display_config.rs`・済）

```rust
pub struct MonitorOutput { pub hdr: bool, pub sdr_white_nits: f32 }
pub fn read(monitor: HMONITOR) -> windows::core::Result<MonitorOutput>;
```

- `GetMonitorInfoW` の `szDevice` と `QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS)` の経路を突き合わせ、Advanced Color の状態と SDR の白（`SDRWhiteLevel / 1000 × 80` nit）を読む。実機で HDR の画面と SDR の画面の値を確かめ済み（research.md §12.10）。

### emo の側

#### compose_mode（`crates/areka-emo-present/src/compose_mode.rs`）

```rust
pub const COMPOSE_MODE_KEY: &str = "areka.compose";
pub fn read_compose_mode(ghost_master_dir: &Path, descript: Option<&str>, records: LoadRecords) -> areka_emo_compose::ComposeMode;
```

- 値は前後の空白を除いて ASCII の大文字小文字を区別せずに `u8`／`f16` と比べる。鍵が無ければ `U8`（記録なし）。どちらでもなければ `warn!`（鍵・値・ゴーストのフォルダ）を残して `U8`（8.2）。`LoadRecords::Quiet` では `warn!` を出さない（8.8）。
- fs に触らない（呼ぶ側が読んだ `ghost/master/descript.txt` の本文を受ける）。`self_alpha.rs`・今の `blend_space.rs` と同じ形。
- 呼ぶ所: ゴーストのシェルとバルーンを読み込む入口（起動の準備・読み込み直し・ゴーストの切り替え・オフラインの書き出し・MCP の解決）。どの入口も、ゴーストのフォルダの `descript.txt` を読む所の隣で 1 回呼び、得た値をシェルとバルーンの読み込みの口へ渡す。入口の一覧はタスク 8.7 の最初に `grep` で引いて確かめる。

#### asset_space（`crates/areka-emo-present/src/asset_space.rs`・`blend_space.rs` を置き換える）

```rust
pub(crate) const ASSET_SPACE_KEY: &str = "areka.colorspace";
pub(crate) fn read_asset_space(dir: &Path, descript: Option<&str>, records: LoadRecords) -> areka_emo_compose::AssetColorSpace;
```

- 値は `srgb`／`linear`。読みの決まりは compose_mode と同じ（鍵なしは `Srgb`・知らない値は `warn!`〔鍵・値・フォルダ〕と `Srgb`・Quiet は黙る）。
- シェル: `shell_target.rs` が `descript.txt` を読んでいる所（今の `read_blend_space` の呼び出し）。バルーン: `balloon.rs` の基層 `descript.txt` を読む所（`read_descript_layer`）。同じ関数を呼ぶ（シェルとバルーンを同じに扱う・8.5）。
- 鍵の名前は ukadoc の `descript.txt` の `カテゴリ.名前` の形に倣い、areka 専用であることが分かるよう `areka.` を頭に置く。

#### 値の運び（emo-compose `world.rs`・emo-present `shell_target.rs`・`balloon.rs`・`presenter/show.rs`・`mount.rs`・`offscreen.rs`・`presenter/snapshot.rs`・本体 `offline_dump/render.rs`）

- `EmoWorld` の欄: `compose_mode()`／`asset_space()` と設定の口（既定 `U8`／`Srgb`）。今の `blend_space` の欄を置き換える。
- シェルとバルーンの読み込みの口は、ゴーストの `ComposeMode` を受けて、作るどの `EmoWorld` にも載せる（1 回読んだ値を配るだけ・ひとつのゴーストで混ざらない・8.3）。
- 合成の色空間はゴーストの単位の値で、ゴーストを起こす・読み込み直す（`\![reload,ghost]`）ときに読む。シェル・バルーンの切り替えと `\![reload,descript,ghost]` は読み直さず、その値を使い回す（8.3・8.4）。
- `presenter/show.rs` が `VisualMount::attach` に `EmoWorld` の合成の色空間を渡し、`mount.rs` が `emo-surface` の束に wintf の `ComposeMode` を入れる。シェルの木もバルーンの木も同じ（8.3）。窓の entity と、emo-present が作る空の差し込み口には付けない。着せ替え・読み込み直しは `emo-surface` を作り直すので、新しい根は最初から新しい値を持つ（8.4・8.12）。
- 文字の根（差し込み口 `emo-text-layer-slot`・箱の文字 `emo-text-box-surface:*`・矢印の印の面 `emo-text-marker-surface`）は `emo-surface` の兄弟で、その値を継がない。emo-text が装着するとき、文字を焼くのと同じ値（`TextSlotBinding.compose`）を根に付ける。`TextSurface`／`MarkerSurface` は付けた値を控え、行と矢印はその値で焼く。装着先の値が変わったら描き手（文字の面と印の面）ごと作り直す。外すときは差し込み口からこの値も外す。
- `OffscreenRenderer::render_plan` は `EmoWorld` の 2 つの値を受け、使い捨ての根に `ComposeMode` を付け、`LeafTone` で節を組む。MCP の `dump_surface.rs`・`dump_balloon.rs` はこの道の先にあり、触らない（4.9）。

#### 素材の直し（`gpu_atlas.rs`・`draw_nodes.rs`）

```rust
pub enum LeafTone { AsIs, Degamma, Regamma }
impl LeafTone {
    pub fn of_root(asset: AssetColorSpace, mode: wintf::ecs::color::ComposeMode) -> Self;
    pub fn image(self, dc: &ID2D1DeviceContext, image: &ID2D1Image) -> Result<ID2D1Image>; // 効果に通した絵
    pub(crate) fn of(asset: AssetColorSpace, mode: ComposeMode) -> Self; // (Srgb,U8)→AsIs (Srgb,F16)→Degamma (Linear,U8)→Regamma (Linear,F16)→AsIs
}
```

- 直すのは、頁の画素を拾う一番手前（頁から等倍で記録した `leaf`）の 1 回だけ。`Degamma`／`Regamma` の列は、`leaf` を `degamma_image`／`regamma_image` に通して等倍で記録した列で、頁ごとの控えに足す（今の作業中の `linear_leaf` が `Degamma` の場合）。節の置き場所・拡大・将来の要素ごとの変換は、その後に合成の色空間の値の上で掛かる（今の描画の形に合わせた仕組みにしない）。
- 塗り（`fill`）: 数の色なので `LeafTone` を通さず、色を作る所で `color::brush_color(色, mode)` を通す（下の「数の色」）。
- `DrawNodes::sync` と `GpuAtlas::prepare` は `BlendSpace` の代わりに `LeafTone`（と塗りのための `ComposeMode`）を受ける。値が前と違えば残す節の葉も差し替える（作業中の差分の形を引き継ぐ）。
- 頁は 8 ビットのまま（8.11）。同じ頁を違う組の面で共有しても、頁は変わらず、組ごとの列が控えに足されるだけ。
- `(Linear, U8)` の精度: 8 ビットの線形の元の絵は暗い所の段が粗く、8 ビットにした時に失った段は戻らないので、`U8` でも `F16` でも粗い（`F16` は読み込んだ段をそのまま持つだけで増やさない）。`(Linear, U8)` では、ガンマをかけて 8 ビットの入れ物へ描く所の丸めがさらに 1 回加わる。宣言した組の性質として受け入れ、テストは `regamma` の 8 ビットの値（CPU の `linear_to_srgb` で丸めた値）から 1 段以内で確かめる。

#### 文字を焼く絵の変更（emo-text `viewbox_draw_record.rs`・`viewbox_draw.rs`）

- `target_props` の形式を `intermediate_format(mode)` で引き、自前の DC に `prepare_dc(dc, mode)`（1.3・1.4）。`mode` はバルーンの `EmoWorld` の合成の色空間を、文字を焼く口へ渡す。
- `U8`: 形式・設定・筆の色とも今のまま（今の文字とバイトで同じ・2.4）。
- `F16`: 筆の色を `color::brush_color` に通した色（各成分 `srgb_to_linear`・α そのまま）にする（f16 は線形の値だけ・1.9・8.10）。字の覆いの濃さは D2D が f16 の的に焼く形のまま（research.md §12.11 の案 3。§12.3 の形と比べて α のずれは小さくならない。線形の値で混ぜ終えた字の太さは `U8` と違い、向きと大きさは字の色と背景で変わる（§12.13）。これを拡張の道の見え方として受け入れる）。
- 矢印の絵と行の中の印の絵は、絵を持つフォルダ（バルーンの絵はバルーン・箱の絵はシェル、箱に足りずにバルーンから借りた絵はバルーン）の `areka.colorspace` を `MarkerImage.asset` に持つ。`marker_bitmap` が `LeafTone::of_root(asset, mode)` の直しを 1 回通し、合成の色空間の形式の絵にして置く（`AsIs` は読んだ 8 ビットの絵のまま）。効果の途中は f16 の精度で計算する。直しの表は `LeafTone` の 1 つだけ。
- 文字だけを別の形式で焼く分かれ道を持たない（「選ばなかった形」の 3 つ目）。
- 色つきの字形は、書体が持つ sRGB の絵として扱う（`viewbox_draw_glyphs.rs`）。合成の色空間が `F16` で、かつ色つきの字の描画が有効（`D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT`）な行だけ、`DrawTextLayout` の代わりに受け手（`IDWriteTextRenderer1`）で字形の走りを順に描く。それ以外（`U8`、または色つきの字の描画が無効）は今の `DrawTextLayout` のまま。単色の字と打ち消し線は f16 の行の絵へ直に描く（`DrawTextLayout` とバイトで同じ）。色つきの字形（COLRv0・COLRv1・SVG・PNG ほかの絵の形）は、続きごとに行の絵と同じ寸の 8 ビットの透明な絵へ描き、`degamma_image` を通して f16 の行の絵へ重ねる。単色の字と色つきの字形の重なりは走りの順のまま。COLR の前景色の層（`0xFFFF`）と SVG の既定の色は、線形の筆の色を sRGB へ戻して描く。
- 分かれ道になるもの・ならないもの: 文字は、色つきの字形のある行も無い行も、`F16` では f16 で焼き、持つ行の絵も f16 のまま（文字の別の形式ではない）。8 ビットの絵は焼く間だけの取り込みの元で、`gpu_atlas` の頁や矢印の絵と同じ「素材」の扱い（1.6 が 8 ビットへ丸めるなと言う途中の入れ物ではない。読み込みの一番手前の 1 回の直しに当たり、取り込んだ後は f16 のまま）。`U8` は `DrawTextLayout` のまま（受け手を通らない）。
- 塗りの木（COLRv1）は `IDWriteFactory8`・`ID2D1DeviceContext7` のある OS（Windows 11 22H2 から）だけで描き、無い OS は COLRv0 の層で描く。SVG と PNG ほかの絵の形の字形、`IDWriteFactory8` の無い OS は静的な証跡（呼ぶ口と分かれ道の読み）だけで、実物では描いていない（COLRv0 の層の道は口を使わない形にして WARP で描いた）。受け手が失敗したら行の記録の失敗（`error!`・次のフレームで記録し直し）。

#### 数の色（`color::brush_color` を通す所）

| 項 | 中身 |
|---|---|
| 役 | 数で与える色を、筆や色を作る所で 1 回だけ合成の色空間へ入れる |
| 要件 | 1.9, 8.10 |

- 数の色: バルーンの `descript.txt` の色（`font.color`・影・アンカーやカーソルの色など）・さくらスクリプトの色のタグ（`\f[color,…]`・`\f[shadowcolor,…]` など）・そのほか中身が数で与える色。ukadoc の意味どおり sRGB のガンマの値として受ける。
- 決まり: 筆や色（`CreateSolidColorBrush` に渡す `D2D1_COLOR_F`・効果の色の性質）を作る所で `brush_color(色, mode)` を 1 回だけ通す。`U8` はそのまま（今とバイトで同じ）、`F16` は r・g・b を `srgb_to_linear`、α はそのまま。シェルとバルーンの `areka.colorspace` に依らない（同じ台本がどのシェル・バルーンでも同じ色に出る）。色を値として運ぶ所では sRGB のまま運び、筆にする所でだけ直す（2 回通さない）。
- 通す所（今のコードで筆を作る所・タスクで洗い直す）: emo-text の `viewbox_draw.rs`・`viewbox_draw_render.rs`・`viewbox_draw_decoration.rs`（文字・影・飾り）、emo-present の `gpu_atlas.rs`（塗り）。wintf の `com/d2d/mod.rs`・`ecs/widget/brushes.rs`・`ecs/widget/record.rs` の筆の口は、ゴーストの木の節に色を描く所があれば同じ口を通す（ゴーストの木の外だけで使われるなら通さない）。当たりの ID の描き先（`id_target.rs`）は ID の値なので通さない。
- テスト: `F16` で #808080 の文字（不透明な字の中の画素）と塗りが、読み戻しのガンマのかけ直しで 128 に戻る（±1）。`U8` では今の答えのまま。`brush_color` の単体のテスト（`U8` は同じ値・`F16` は `srgb_to_linear` と同じ値・α が変わらない）。

## Data Models

### Domain Model

- `ComposeMode`（wintf）: 描画面の木の根の component。`U8`（既定）／`F16`。根から上げた子孫まで同じ値。ひとつのゴーストのシェルの木・バルーンの木・文字の根（差し込み口・箱の文字・印の面）に同じ値。
- `SurfaceTone`（wintf）: 描画面ごとの `{ mode, white_scale }`。`SurfaceGraphics` が持ち、作った入れ物へ写す。
- `OutputMonitor`（wintf）: 窓の component。今の HMONITOR と白の倍率。
- `ComposeMode`・`AssetColorSpace`（emo-compose）: `EmoWorld` の欄。emo-present が `ComposeMode` を wintf の値へ写し、2 つから `LeafTone` を決める（emo-compose は wintf を知らない）。
- `LeafTone`（emo-present）: leaf と塗りの直し方。

不変:
- ひとつのゴーストの途中の入れ物は、どれも同じ形式と同じ尺度の値を持つ。
- `F16` の途中の入れ物は線形の値だけを持つ。`U8` の途中の入れ物はガンマの値だけを持つ。
- 途中の入れ物の値は scRGB の白の倍率を含まない（倍率は写しだけ）。
- 読み戻しの値は `tone.mode` だけで決まり、`white_scale` に依らない。

### Data Contracts & Integration

- 途中の入れ物の画素: `U8` は `B8G8R8A8_UNORM`・α 掛け済み・ガンマの値。`F16` は `R16G16B16A16_FLOAT`・α 掛け済み・線形の値（0〜1）。
- 描画面の画素: `R16G16B16A16_FLOAT`・α 掛け済み・scRGB（線形・P709 の原色）。白＝`white_scale`。
- 読み戻しの画素: 今と同じ。BGRA 8 ビット・α 掛け済み・ガンマの値・1 行＝幅×4 バイト。

## Error Handling

| 失敗 | 扱い | 記録 |
|---|---|---|
| `F16` の入れ物・作業用の絵・焼く絵・描画面を作れない | 今の作る口の失敗の道（`render.rs` の `STAGE_CREATE`・`GroupWork` の `error!`・文字の `device_err`・`deferred_surface_creation_system` の失敗・`set_tone` の `Err` で入れ物を捨てる）。8 ビットへ替える分かれ道は書かない（1.8） | 今の `error!` |
| D2D の精度・BEST の品質を装置が受けない | 描く回（`EndDraw`）に断られ、今の描く失敗の道 | 今の `error!` |
| 写しの効果の列を作れない | 更新の範囲を透明で `Clear` して終え、写しを失った印を立てる。次の回に写し直す | `error!` |
| 素材の直しの効果を作れない | 今の葉の記録の失敗と同じ（`PresentError` でその回の表示を断る） | `error!` |
| f16 の写し先を作れない・`Map` できない | `read_pixel`／`read_all`／`finish` が `Err` | 今の `error!` |
| SDR の白・HDR を読めない | `white_scale = 1.0` で描き続ける（7.7） | `warn!` |
| `areka.compose` の値が知らない語 | `U8`（8.2） | `warn!`（鍵・値・ゴーストのフォルダ） |
| `areka.colorspace` の値が知らない語 | `Srgb`（8.7） | `warn!`（鍵・値・フォルダ） |

### Monitoring

- 白の倍率が変わったときに `info!` を 1 行。
- 窓の画面の白を読み直すたびに `debug!`（`output white re-read`・倍率が変わったかの `changed` つき）を 1 行。
- 合成の色空間の解決で `F16` を根に見つけたときに `debug!`（根の名前）。

## Testing Strategy

GPU のテストの置き場は tech.md の Testing のとおり: 合成の答えの画素は WARP、描画面が画面に出ることは実 GPU。新しい確かめのために、ほかの GPU のテストを WARP へ替えない（5.6）。どのテストも時刻・乱数・画面・窓に依らない（3.5）。

### 単体（GPU なし）

- `color_tests.rs`: 全 256 段の往復・`white_scale` の 3 つの値・`f16_to_f32` の代表値（済）。`intermediate_format` の 2 つの値。`to_bgra8` で線形の値をガンマへ戻してから丸め、α は尺度に依らない。`rows_to_bgra8(U8)` が行を詰めるだけでバイトを変えない。
- `compose_mode_tests.rs`・`asset_space_tests.rs`: 鍵あり（2 つの値・大文字と空白）・鍵なし・知らない値（`warn!` と既定）・Quiet で黙る（8.14）。読み込みで、シェルとバルーンのどの `EmoWorld` にも同じ `ComposeMode` が載り、それぞれの `AssetColorSpace` が載る。
- `LeafTone::of` の 4 つの組（8.9）。
- `surface_tone_tests.rs`（World だけ）: 根の `ComposeMode` が根と上げた子孫に届く・付けていない木は `U8`・値が変わると入れ物を捨てて描き直す。白の倍率の変化で写しだけになる。読めないときに `warn!` と 1.0。印が無い回は読みに行かない。写しを失った印で描き直しの合図。

### 合成の答え（WARP）

- 今の檻（5.1・5.3・5.4）: emo-present の `draw_methods_warp_tests.rs`・`draw_methods_blend_warp_tests.rs`・`draw_methods_composite_warp_tests.rs`、wintf の `emit_*_tests.rs`、emo-text の文字の檻を `U8` で、今の見本と今の許容差のまま回す。f16 の入れ物のために直した足場と見本（タスク 3.2・3.3 の実装メモ）は、`U8` で今の形へ戻す。
- `F16` の檻（5.2）: 差分の描き直しと全部描いた答えのバイトの一致・上げ下げの一致を、`F16` の根でも回す。
- `emit_precision_tests.rs`（3.1〜3.9）: どの場面も `F16`・素材 `Srgb` で描く。テストの中で「線形の値で重ねるたびに 8 ビットへ丸めたときの値」を計算し、正確な値から 1 段より離れる画素があることを assert してから（場面が弱くないことの番）、`render_tree_offscreen` の読み戻しが正確な値（線形の値で実数で計算し、最後に 1 回だけガンマをかけて丸めた値）から 1 段以内であることを確かめる。同じ場面を `U8` で描いた答えと違う画素があることも示す。場面ごとに「最大のずれ・8 ビットの見本の最大のずれ」を ASCII の 1 行で出す（3.6）。
  - 場面 A（3.1）: c=a=3/255 の同じ部品を 16 枚 `SOURCE_OVER`。
  - 場面 B（3.2）: 不透明度 o=k/255（k=1〜254）の各段で、場面 A の 16 枚を入れ子のまとめに描き、不透明度 o で親へ描き、上に 4 枚重ねる（層の中で作る形も 1 つ入れる）。
  - 場面 C（3.3）: k=1.5 で同じ部品を 16 枚重ねる。正確な値は補間の重みで線形の値で計算する。
  - 不透明・全透明・整数の平行移動の写しだけの面がバイトで同じ（3.7）。k=1.5 と回転の節で補間が線形の値の上（3.9・research.md §12.2）。
- `color_effects_tests.rs`（7.2・7.9）: `present_image` の 2 つの列と `degamma_image`（済）に、`regamma_image` の帯（線形の値の帯を通して 8 ビットへ丸めた値が `linear_to_srgb` の丸めから 1 段以内・α 0.5 の帯で α が変わらない）を足す。
- `gpu_atlas_tests.rs`（8.9〜8.11）: 4 つの組の leaf を等倍で描いて読み、`(Srgb,U8)` と `(Linear,F16)` は頁の値そのまま、`(Srgb,F16)` は `srgb_to_linear`、`(Linear,U8)` は `linear_to_srgb` の 8 ビットから 1 段以内。同じ頁を違う組で引いても頁の形式と中身が変わらない。`F16` の塗りの色が線形の値。
- `readback_f16_tests.rs`（4.1〜4.6・4.8・4.10）: `U8` と `F16` の両方で、1 画素・全体・積んで後で受け取る読みが同じ値。控え。`white_scale` を変えても読み戻しの値が同じ。`U8` の読みが入れ物のバイトそのもの。
- `format_tests.rs`（6.3・1.1〜1.3・1.7・5.5・5.7）: 両方の合成の色空間で、入れ物・1×1 の写し先・作業用の絵の形式が `intermediate_format(mode)`、描画面が f16、当たりの ID の描き先が 8 ビット。WARP の `GraphicsCore` を作り直した後も同じ。文字を焼く絵は emo-text の兄弟のテスト、画像の頁は emo-present の兄弟のテストで形式を読む。
- 当たりの ID の描き先のテストは今の完全一致のまま（5.7）。

### 実 GPU

- `crates/wintf/tests/graphics/composite_systems_test.rs`（7.1・7.3・7.10）: 描画面が `R16G16B16A16Float` で作られ、読んだ scRGB の値を `linear_to_srgb` で 8 ビットに戻すと同じ面の読み戻しの値と 1 段以内（済・`U8` の入れ物）。`F16` の入れ物でも同じ確かめを足す。線形の値の絶対差の上限は置かない（research.md §12.8）。

### 実機（開発者の画面）

- `U8` のゴースト（emo2）が SDR の画面で今と同じに見えること。`F16` を宣言した検体のゴーストで、HDR の画面の白が SDR の白の明るさで出ること、HDR の入り切り・画面をまたぐ移動・明るさの変化で `info!` の 1 行が出て描き直されること（7.4〜7.6）。

## Performance & Scalability

- メモリ: 描画面はどちらの合成の色空間でも 1 画素 8 バイト（今の倍）。途中の入れ物は `U8` で今と同じ 4 バイト、`F16` で 8 バイト（例: 物理 600×900 の面は 2.2 MB → 4.3 MB・どれも GPU の側）。入れ物の数は変えない（6.1）。画像の頁と ID の描き先は変えない（6.2）。素材の直しの列は頁ごとの控えに命令の列を足すだけ（画素を持たない）。
- 写し: 写すたびに効果の列を作って描く（`shortcut` の注記どおり、目立てば控える）。`U8` の写しは Color management 効果を 1 つ多く通る。
- 白の倍率の読み直しは通知のときだけ。

## Supporting References

- 研究と測りの記録: `research.md`（ギャップ分析・§10 設計の段の調べと決め・§12 実装の段の測り）。
- Microsoft Learn: High dynamic range and wide color gamut（Win32）・White level adjustment effect・Color management effect・`ID2D1DeviceContext5::CreateColorContextFromDxgiColorSpace`・`DXGI_COLOR_SPACE_TYPE`・`DISPLAYCONFIG_SDR_WHITE_LEVEL`・`D2D1_RENDERING_CONTROLS`・Precision and clipping in effect graphs（URL は research.md）。

## Open Questions / Risks

1. **ゴーストの合成の色空間を読む入口の一覧**: 起動の準備・読み込み直し・ゴーストの切り替え・オフラインの書き出し・MCP の解決の手前で、シェルとバルーンを読み込む口がどこから呼ばれているかを、タスク 8.7 の最初に `grep` で引いて確かめる（漏れた入口は既定の `U8` で描かれ、ひとつのゴーストで混ざりうる）。触らない MCP の 2 つのファイルの中に入口があると分かったときは、境界の約束どおり触る順を相談する。
2. **数の色はいつも sRGB として扱う**（推奨で仮決め・開発者の確かめ待ち）: 数で与える色は、シェルとバルーンの `areka.colorspace` に依らずいつも sRGB として受け、`F16` のときだけ筆を作る所で線形の値へ直す（`areka.colorspace` は画像の画素だけを表す）。同じ台本がどのシェル・バルーンでも同じ色に出るため。別の案（`linear` を宣言したバルーンの数の色を線形の値として読む）は採らない形で書いている。筆を作る所の一覧はタスク 8.10 の最初に `CreateSolidColorBrush` と `D2D1_COLOR_F` を引いて洗い直す。
3. **`F16` の `blend-*` の見え方**: 描画メソッドの `blend-*` は線形の値の上で掛かるので、`U8` と見え方が違う。拡張の道の見え方として受け入れ、`F16` の檻の見本は線形の値で計算する。
4. **`F16` の文字の α と当たり**: `F16` の焼いた字の α は `U8` と違う（最大 70 段・research.md §12.11。混ぜ終えた見えの差は §12.13 で別）ので、バルーンの字の上の当たりの縁が少し変わる。拡張の道の見え方として受け入れる。
