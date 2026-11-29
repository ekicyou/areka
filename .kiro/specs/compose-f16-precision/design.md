# 設計: compose-f16-precision

## Overview

**目的**: wintf の Direct2D の合成を f16 を土台にした形へ移す。途中の入れ物を `R16G16B16A16_FLOAT`・α 掛け済みにして合成の途中で 256 段へ丸め直さないようにし、WUC の描画面を f16 の scRGB（線形）にして、HDR の画面と将来の 3D の描画を受ける出口にする。

**使う人**: ゴーストの作者と利用者（重ねても半透明でも縞やにじみが積もらない・HDR の画面でも白が SDR の白の明るさで出る）。当たり判定・MCP の画像出力・テストの読み手は、今と同じ 8 ビット BGRA の値を受け取る。areka 向けにシェルを作る作者は、シェルの `descript.txt` の areka 専用の鍵で `linear`（線形の値で混ぜる）を宣言できる。

**変わること**: 今 `B8G8R8A8_UNORM` で固定している途中の入れ物 5 か所と描画面 1 か所の形式を、wintf の 1 か所（新しい `color.rs`）で決める値へ替える。描画面へ写す 1 回に色の変換（ガンマの値→scRGB・SDR の白の明るさの倍率）を入れ、読み戻しは途中の入れ物を CPU で 8 ビットへ直して返す。合成の手順（描く順・重ね方・描き直しの範囲）は変えない。

### Goals

- 途中の入れ物（合成の入れ物・まとめの作業用の絵・文字を焼く絵・D2D の内部の途中）を f16 で持ち、8 ビットへの丸めを画面の出口と読み戻しの 1 回だけにする。
- 宣言の無いシェルとバルーンの見え方を今と同じにする（ガンマの値のまま混ぜる）。
- 描画面を f16 scRGB にし、HDR の画面では SDR の白の明るさで写し、明るさの変化を OS の通知で受けて描き直す。
- `linear` を宣言したシェルの面を、線形の値で混ぜて正しく写し、正しく読み戻す。
- f16 で差が出る場面を、8 ビットの見本の離れと並べて決定論のテストで示す。

### Non-Goals

- 3D の描画とそのスワップチェーン（出口の形式と色の尺度を 1 か所で決めるだけ）。
- HDR の明るさ（1.0 を超える値）で描くこと・トーンマップ・広い色域。
- 宣言の無いシェル・バルーンを線形で混ぜること。バルーンの宣言の口・ゴーストの `descript.txt` の宣言・利用者の設定の口。
- 画像を 16 ビットのまま読むこと。画像の頁（`gpu_atlas.rs`）・当たりの ID の描き先（`id_target.rs` の形式と答え）・当たり判定の作り。

## Boundary Commitments

### This Spec Owns

- 途中の入れ物と描画面の**形式と色の尺度の決め**（wintf `ecs/graphics/color.rs` の定数）と、D2D の描く口（device context）に途中の精度を設定する口。
- 途中の入れ物から描画面へ写す 1 回の**色の変換**（ガンマの値→scRGB・白の倍率）。
- 読み戻し（1 画素・全体・積んで後で受け取る読み）で **f16 を 8 ビット BGRA のガンマの値へ直す**こと。
- 描画面の木ごとの**混ぜる尺度**（`BlendSpace`）を wintf の Visual の根に持たせて描画面へ届けること、`linear` の木の節の絵のガンマを外すこと。
- 窓のある画面の **SDR の白の明るさと HDR かどうかの読み**と、変化の通知を受けて描画面を写し直すこと。
- シェルの `descript.txt` の鍵 `areka.blendspace` の読みと、その値を shell の emo-surface の根へ載せる道。

### Out of Boundary

- 描く順・重ね方・描き直しの範囲の決め方（`draw-methods-canon`・`draw-methods-blend`・`wintf-d2d-composite-rules` の決めのまま）。
- 画像の頁の形式（8 ビット sRGB のまま）。当たりの ID の描き先の形式と答え（8 ビットのまま。作る口の呼び出しを合わせるだけ）。
- 当たり判定の閾値 128・`1-(1-a)(1-b)` の重ね方の作り（8 ビットの値のまま今と同じ）。
- フェードの働き（`text-reveal-fade`・`balloon-scroll-fade`・`element-animation-easing` が後で同じ口を使う）。
- 3D のスワップチェーンを作ること。

### Allowed Dependencies

- windows 0.62.2 の今の機能（`Win32_Graphics_Direct2D`〔`Direct2D_Common` が含む〕・`Win32_Graphics_Dxgi_Common`・`Graphics_DirectX`・`UI_Composition`）。D2D の組み込みの効果 `CLSID_D2D1ColorManagement`・`CLSID_D2D1WhiteLevelAdjustment`・`CLSID_D2D12DAffineTransform` と `ID2D1DeviceContext5::CreateColorContextFromDxgiColorSpace`。
- 追加で要る機能は 1 つ: `Win32_Devices_Display`（`DisplayConfigGetDeviceInfo` の SDR の白の明るさと Advanced Color の状態）。**workspace の `Cargo.toml` の windows の機能の行に語を足す（依存の crate は増えず `Cargo.lock` は変わらない）。ウェーブの約束で触らないとした `Cargo.toml` にかかるので、タスクの最初に滑り棒の通知を実機で測って足す語（`Win32_Devices_Display` だけか、`Graphics_Display` も要るか）を決め、そのうえで workspace の `Cargo.toml` を触る同じウェーブの `shiori4-api` のセッションと 1 回だけ相談して触る順を決める**（決め済み・下の「通知の源」）。
- 依存の向き: `areka` / `areka-runtime` → `areka-emo-present` → `areka-emo-compose`・`areka-emo-text` → `wintf`。wintf は emo の crate を知らない。混ぜる尺度は emo-compose の値として運び、emo-present が wintf の `BlendSpace` へ写す。

### Revalidation Triggers

- `color.rs` の形式・色の尺度・`BlendSpace` の語が変わるとき（将来の 3D の spec と、フェードの 3 本が引く）。
- 読み戻しの返す形（`[u8; 4]`・1 行＝幅×4 バイトの BGRA のガンマの値）が変わるとき（当たり判定・MCP・WARP の画素の檻）。
- `SurfaceComposite::copy_to`／`copy_rect_to`／`new` の形が変わるとき（`render.rs` が呼ぶ）。
- `areka.blendspace` の名前と値が変わるとき（`doc/COMPAT_ARCHITECTURE.md`・シェルの作者）。

## Architecture

### Existing Architecture Analysis

- `render.rs`（触らない）は毎回 `SurfaceComposite::new(&shared_dc, size)`→`note_composite_created()`→`compose_planned(...)`→WUC の `BeginDraw`→`copy_to`／`copy_rect_to`→`EndDraw`→`mark_presented()` の順で呼ぶ。描き直しの合図は `Changed<SurfaceGraphicsDirty>` だけで、`damage::plan` は根・拡大・節が同じで `presented` が真なら `Skip`、`presented` が偽なら写しだけ（PresentOnly）を返す。
- `render.rs` は形式を知らない。形式は `composite.rs` の `create_bitmap`（ID の描き先・読み戻しと共用）・`emit.rs` の `GroupWork::take`・`readback.rs` の D3D11 のテクスチャ・`systems/surface.rs` の `CreateDrawingSurface`・emo-text の `target_props` に散っている。
- `CopyFromBitmap`（`shift`・`copy_area`・`read_pixel`・`read_all`）は形式が同じ絵の間でしか通らない。`DrawImage` は形式をまたいで描ける。
- 描き先に途中の精度の設定（`SetRenderingControls`）は 0 件。DC は共有の DC（`core.rs`）・まとめの作業用の DC（`emit.rs`）・画面の外の DC（`offscreen.rs`）・読み戻しの DC（`readback.rs`・`composite.rs` の `read_all`）・文字の DC（`viewbox_draw.rs`）・WUC の `BeginDraw` の DC がある。
- 描画面の木: `OwnSurface` を持つ Visual（emo-present の `mount.rs` が作る `emo-surface`）が根。自動で上げた子孫は根の `update_draw_trees` の中で組まれ、別の描画面になる。バルーンは別の窓の下の別の木。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph areka_side
        ShellDescript[シェルの descript txt]
        BlendReader[emo present blend_space]
        EmoWorld[emo compose EmoWorld]
        Mount[emo present mount]
        Snapshot[emo present snapshot と offscreen]
    end
    subgraph wintf_graphics
        Color[color 形式 色の尺度 変換]
        Tone[surface_tone 尺度と白の倍率]
        DisplayCfg[com display_config]
        Composite[composite 入れ物]
        Emit[emit 節の絵]
        Effects[color_effects 効果の列]
        Readback[readback と read_pixel read_all]
        Surface[systems surface 描画面]
        Render[render 触らない]
    end
    ShellDescript --> BlendReader --> EmoWorld --> Mount
    EmoWorld --> Snapshot
    Mount --> Tone
    DisplayCfg --> Tone
    Tone --> Composite
    Render --> Composite
    Composite --> Emit
    Emit --> Effects
    Composite --> Effects
    Composite --> Readback
    Color --> Composite
    Color --> Emit
    Color --> Readback
    Color --> Surface
    Color --> Effects
```

- **選んだ形**: 今ある口を広げる形に、形式と色の尺度の決めを `color.rs` の 1 か所へ集める形を重ねる（research の案 B）。emo-text は wintf の公開の口（`color.rs` の定数と `prepare_dc`）を使う。
- **境界の分け方**: 形式・変換・精度の設定は `color.rs`、効果の列は `color_effects.rs`、尺度と白の倍率を描画面へ届ける係は `systems/surface_tone.rs`、OS から明るさを読む係は `com/display_config.rs`。`composite.rs` はそれらを使って描き・写し・読むだけ。
- **守る今の形**: `render.rs` が呼ぶ口の形（`new(&dc, size)`・`compose_planned` の 7 つの引数・`copy_to(&dc, POINT)`・`copy_rect_to(&dc, PxRect, POINT)`・`note_composite_created`・`presented`・`mark_presented`）を変えない。読み戻しの返す型（`PixelRead::Pixel([u8; 4])`・`SurfaceImage::Pixels`・`OffscreenImage`）を変えない。
- **steering との合い方**: GPU（D2D）で描く。色の変換は D2D の組み込みの効果で行い、自前の shader を足さない。読み戻しの 8 ビットへの直しだけ CPU（読み手が CPU で受ける値なので、ここで直すのが一次）。明るさの変化はプッシュ（OS の通知）で受け、毎フレーム問い合わせない。失敗は `error!`／`warn!` を残す。

### Technology Stack

| 層 | 選んだもの | この spec での役 | メモ |
|---|---|---|---|
| 描画 | Direct2D 1.1〜（windows 0.62.2） | 途中の入れ物 f16・`SetRenderingControls` の 16BPC_FLOAT | 今の依存のまま |
| 色の変換 | D2D の Color management 効果（品質 BEST・DXGI の色空間の color context） | ガンマの値→scRGB、`linear` の木の節の絵のガンマを外す | `CreateColorContextFromDxgiColorSpace` は Windows 10 1703 から。tech.md の下限 1903 の内 |
| 白の倍率 | D2D の White level adjustment 効果 | HDR の画面で SDR の白の明るさ÷80 nit を掛ける | Windows 10 1809 から |
| 拡大 | D2D の 2D affine transform 効果 | `linear` の木で、ガンマを外した後に拡大する | Windows 8 から |
| 画面 | WUC `CreateDrawingSurface(R16G16B16A16Float, Premultiplied)` | f16 scRGB の描画面 | DWM は f16 の面を scRGB（1.0＝80 nit）として読む。DWM は 8 ビットの面にしか SDR の白を自動で掛けない |
| 明るさの読み | `QueryDisplayConfig`＋`DisplayConfigGetDeviceInfo`（SDR の白・Advanced Color の状態） | 窓のある画面の SDR の白の明るさと HDR かどうか | `Win32_Devices_Display` の機能が要る（`Cargo.toml` の 1 回の相談） |

## File Structure Plan

### Directory Structure

```
crates/wintf/src/
├── com/
│   └── display_config.rs        # 新: HMONITOR から SDR の白の明るさ(nit)と HDR かどうかを読む（Win32 の呼び出しだけ）
└── ecs/graphics/
    ├── color.rs                 # 新: 形式と色の尺度の 1 か所・BlendSpace・SurfaceTone・sRGB の変換・f16 の読み解き・8 ビットへの直し・prepare_dc
    ├── color_tests.rs           # 新: 変換の 256 段の往復・白の倍率・f16 の読み解き・8 ビットへの直し（GPU なし）
    ├── color_effects.rs         # 新: 写しの効果の列（ガンマ→線形→白の倍率）と linear の節の絵の列（ガンマを外す→拡大）
    ├── color_effects_tests.rs   # 新: WARP で効果の列の出力を color.rs の計算と比べる
    ├── format_tests.rs          # 新: 途中の入れ物・作業用の絵・文字の絵の形式（f16）と ID の描き先（8 ビット）を読む
    ├── readback_f16_tests.rs    # 新: 1 画素・全体・積んで後で受け取る読みが同じ 8 ビットの値を返す・控え・HDR に依らない
    ├── systems/
    │   ├── surface_tone.rs      # 新: OutputMonitor・根の BlendSpace を描画面へ届ける・白の明るさの変化で写し直しを頼む
    │   └── surface_tone_tests.rs# 新: 尺度の届き・白の変化で PresentOnly になる・読めないとき warn と 1.0
    └── visual/draw/
        ├── emit_precision_tests.rs # 新: f16 で差が出る場面（srgb）と 8 ビットの見本の離れ
        └── emit_linear_tests.rs    # 新: 同じ場面の linear と srgb の違い
crates/areka-emo-present/src/
├── blend_space.rs               # 新: シェルの descript.txt の areka.blendspace を読む（self_alpha.rs と同じ形）
└── blend_space_tests.rs         # 新: 宣言あり・なし・知らない値・着せ替えで根へ届く
```

### Modified Files

wintf:
- `crates/wintf/src/ecs/graphics/mod.rs` — 新しいモジュールの宣言と公開（`color` の公開の定数・`BlendSpace`・`prepare_dc`）。
- `crates/wintf/src/ecs/graphics/core.rs` — `create_on` で共有の DC に `prepare_dc` を掛ける（装置を失って作り直すときも同じ道）。
- `crates/wintf/src/ecs/graphics/composite.rs` — `create_bitmap` に形式の引数を足す。入れ物・1×1 と全体の写し先・平行移動の作業用の絵を f16 に。`SurfaceComposite` に `tone: SurfaceTone` を持たせ、`compose`／`compose_partial` で `GroupWork` へ混ぜる尺度を渡す。`copy_to`／`copy_rect_to` は `color_effects` の写しの列を通す。読み戻し用に色を変えずに描く `draw_intermediate` を足す。`read_pixel`／`read_all` は f16 の写し先を読み `color::to_bgra8` で直す。写し直しを頼む `request_present` を足す。
- `crates/wintf/src/ecs/graphics/components.rs` — `SurfaceGraphics` に `tone: SurfaceTone` を持たせ、`note_composite_created` が作りたての入れ物へ写す（作った回から正しい尺度と白で描く・1 フレームの遅れを作らない）。
- `crates/wintf/src/ecs/graphics/visual/draw/emit.rs` — `GroupWork::take` の絵を `color::INTERMEDIATE_FORMAT` に、作る DC に `prepare_dc`。`GroupWork` に混ぜる尺度を持たせ、`draw_image` で `linear` のとき節の絵を `color_effects` の列に通す。
- `crates/wintf/src/ecs/graphics/readback.rs` — `enqueue_in` のテクスチャと絵を f16 に、層を `draw_intermediate` で描き、受け取りで `color::to_bgra8` で直す。DC に `prepare_dc`。
- `crates/wintf/src/ecs/graphics/offscreen.rs` — DC に `prepare_dc`。`render_tree_offscreen` は根の `BlendSpace` を読んで入れ物へ渡す。
- `crates/wintf/src/ecs/graphics/id_target.rs`・`id_target_tests.rs` — `create_bitmap` の呼び出しに `color::ID_FORMAT`（`B8G8R8A8_UNORM`）を明示（形式と答えは変えない）。
- `crates/wintf/src/ecs/graphics/systems/surface.rs` — `CreateDrawingSurface` の形式を `color::SURFACE_FORMAT` から引く。
- `crates/wintf/src/ecs/graphics/visual/mod.rs` — `BlendSpace` を Visual の根に付ける component として公開（中身の型は `color.rs`）。
- `crates/wintf/src/ecs/app.rs`・`ecs/window_proc/lifecycle.rs`・`ecs/window_proc/window_pos.rs` — `WM_DISPLAYCHANGE`・`WM_SETTINGCHANGE`・窓の画面の移り（`WM_WINDOWPOSCHANGED` で `MonitorFromWindow` が前と違う）で「出口の明るさを読み直す」印を立てる。
- `crates/wintf/src/ecs/world/mod.rs` — `surface_tone` の系を `PreRenderSurface` に並べる（`deferred_surface_creation_system` の後・`RenderSurface` の前）。
- `crates/wintf/src/com/mod.rs` — `display_config` の宣言。
- テストの足場: `visual/draw/emit_test_support.rs`・`emit_group_work_tests.rs`・`emit_read_tests.rs` の自前の的と写し先を f16 にし、読みを `color::to_bgra8` に通す。`crates/wintf/tests/graphics/composite_systems_test.rs` の `read_wuc_surface` を f16 の描画面を読める形にする。
- 文書: `crates/wintf/src/ecs/graphics/visual/draw/README.md`（作業用の絵の形式・ID の描き先・読み戻し）と `composite.rs` の doc の「8 ビット BGRA」を直す。

emo の側:
- `crates/areka-emo-compose/src/world.rs` — `EmoWorld` に混ぜる尺度（emo-compose の `BlendSpace`＝`Srgb`／`Linear`・既定 `Srgb`）の欄と読み書きの口。
- `crates/areka-emo-present/src/shell_target.rs` — `descript.txt` を読んでいる所（390〜411 行）で `blend_space::read_blend_space` を呼び、作った `EmoWorld` に載せる。
- `crates/areka-emo-present/src/mount.rs`・`presenter/show.rs` — `emo-surface` を作るとき `EmoWorld` の尺度を wintf の `BlendSpace` として付ける（バルーンの `EmoWorld` は既定の `Srgb`）。
- `crates/areka-emo-present/src/offscreen.rs`・`presenter/snapshot.rs` — `render_plan` が尺度を受け、使い捨ての根に付ける（MCP の `dump_surface` と表示の写しが同じ混ぜ方で描く）。
- `crates/areka-emo-present/src/lib.rs` — `blend_space` のモジュールの宣言。
- `crates/areka/src/offline_dump/render.rs` — `render_plan` に `ShellTarget` の尺度を渡す。
- `crates/areka-emo-text/src/viewbox_draw_record.rs` — `target_props` の形式を `wintf::ecs::color::INTERMEDIATE_FORMAT` に。
- `crates/areka-emo-text/src/viewbox_draw.rs` — 自前の DC に `prepare_dc`。
- `crates/areka-emo-present/src/gpu_atlas.rs` — 頁の絵（`leaf`＝頁から等倍で記録した命令の列）の隣に、ガンマを外した列（`linear_leaf(element)`＝`leaf` を Color management の効果に通して等倍で記録した列）を作って控える口。`fill` の塗りも同じ形の口（`linear_fill`）。
- `crates/areka-emo-present/src/draw_nodes.rs` — `sync` が混ぜる尺度を受け、`Linear` のときだけ `image_parts`・`fill_content` が `linear_leaf`／`linear_fill` を節の `command_list` に載せる。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に `areka.blendspace` の行（許す重なり）。

触らないファイル（ウェーブの約束）: `crates/wintf/src/ecs/graphics/systems/render.rs`・`crates/areka/src/mcp/dump_surface.rs`・`crates/areka/src/mcp/dump_balloon.rs`・`crates/areka-parsers/src/shell/{model,decode}.rs`・`crates/areka-emo-atlas/src/manifest.rs`。`Cargo.toml` は windows の機能の語だけ（相談の後）。

ウェーブの約束で触らないとしていた `gpu_atlas.rs`・`draw_nodes.rs` は、`linear` のガンマを外す所として触る。約束の相手は次のウェーブ以降の spec（`element-clipping-option`）で、今のウェーブで走っている `shiori4-api`・`animated-image-import` はどちらも触らないので、走っている兄弟とは重ならない。`.kiro/steering/roadmap.md` の約束の行は、この spec の着地（`/kiro-complete`）のときに直す。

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
    R->>C: new dc size で f16 の入れ物
    R->>SG: note_composite_created
    SG->>C: tone を写す 尺度と白の倍率
    R->>C: compose_planned
    C->>E: 節を描く linear なら節の絵のガンマを外す
    R->>W: BeginDraw
    R->>C: copy_to
    C->>W: srgb ならガンマ→線形 そして白の倍率
    RB->>C: read_pixel read_all enqueue
    C->>RB: f16 を CPU で 8 ビット BGRA へ 1 回だけ丸め
```

- 色を直すのは描画面へ写す 1 回だけ（7.2）。途中の入れ物どうしの写し（`shift`・`copy_area`・まとめ）は f16 のまま色を変えない（1.6）。
- 読み戻しは描画面を読まない（4.3）。`linear` の木は直す前にガンマをかける（8.6）。

### 明るさの変化と着せ替え

```mermaid
graph TB
    Notice[WM_DISPLAYCHANGE WM_SETTINGCHANGE 画面の移り] --> Mark[出口の明るさを読み直す印]
    Mark --> Read[display_config で SDR の白と HDR を読む]
    Read --> Same{前と同じ}
    Same -->|同じ| Done[何もしない]
    Same -->|違う| Push[窓の下の描画面の tone を替える]
    Push --> Present[request_present と dirty]
    Present --> Copy[次の描く回で写しだけ]
    Switch[着せ替え] --> Respawn[emo-surface を作り直す]
    Respawn --> Resolve[根の BlendSpace を描画面へ]
    Resolve --> Fresh[新しい入れ物で全部描く]
```

- 印が立ったときと窓が作られたときだけ読む（7.5・7.6）。毎フレーム読まない。
- 白だけが変わったときは合成し直さず写しだけ（`presented` を偽にして `damage::plan` が PresentOnly を返す）。尺度が変わったときは入れ物を捨てて全部描き直す（尺度の違う値を混ぜない・8.8）。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 合成の入れ物を f16 | composite・color | `create_bitmap(..., INTERMEDIATE_FORMAT, ...)` | 描く |
| 1.2 | まとめの作業用の絵を f16 | emit `GroupWork` | `GroupWork::take` | 描く |
| 1.3 | 文字を焼く絵を f16 | emo-text `viewbox_draw_record` | `target_props` | 描く |
| 1.4 | D2D の内部の途中を f16 | color `prepare_dc` を全部の DC へ | `prepare_dc` | 描く |
| 1.5 | 条件で形式を切り替えない | color の定数だけを引く | 定数 | — |
| 1.6 | 丸めは出口と読み戻しだけ | composite・emit・color_effects | `copy_to`・`draw_intermediate` | 描く |
| 1.7 | 装置を失った後も同じ形式 | core `create_on`・作る口が定数を引く | `prepare_dc` | — |
| 1.8 | f16 を作れないときは今の失敗の道 | composite・emit・readback・surface | 作る口の `Err` | エラー処理 |
| 2.1 | 既定はガンマの値を入れる | color `BlendSpace::Srgb`・emit | `draw_image` | 描く |
| 2.2 | 既定の重ね方はガンマのまま | emit（変更なし） | — | 描く |
| 2.3 | 不透明はバイトで同じ | color `to_bgra8` | `to_bgra8` | 読む |
| 2.4 | 丸めの起きない重ね方はバイトで同じ | color `to_bgra8` | `to_bgra8` | 読む |
| 2.5 | 半透明は 1 段以内 | f16 の入れ物 | — | 読む |
| 2.6 | 既定の混ざり方を独自に変えない | emit（変更なし） | — | — |
| 3.1 | 薄い半透明を多数枚 | `emit_precision_tests` 場面 A | `render_tree_offscreen` | テスト |
| 3.2 | 不透明度の細かい段を入れ子で | `emit_precision_tests` 場面 B | `render_tree_offscreen` | テスト |
| 3.3 | k≠1 で重ねる | `emit_precision_tests` 場面 C | `render_tree_offscreen` | テスト |
| 3.4 | 丸めがつながる場面と 8 ビットの見本 | `emit_precision_tests` の見本の計算と番 | — | テスト |
| 3.5 | 決定論 | WARP・時刻と乱数と窓に依らない | — | テスト |
| 3.6 | 測った値を出す | `emit_precision_tests` の ASCII の 1 行 | — | テスト |
| 4.1 | 1 画素は今の形 | composite `read_pixel` | `[u8; 4]` | 読む |
| 4.2 | 全体は今の形 | composite `read_all` | `Vec<u8>` | 読む |
| 4.3 | 読み戻しは途中の入れ物を読む | composite・readback | `draw_intermediate` | 読む |
| 4.4 | 1 回だけ丸め・3 つの読みで同じ値 | color `to_bgra8` を 3 つの読みが共用 | `to_bgra8` | 読む |
| 4.5 | 閾値と α の重ね方は 8 ビット | readback `surface_alpha_at`（変更なし） | — | 読む |
| 4.6 | 控えを返す | composite `PixelReadState` | — | 読む |
| 4.7 | MCP の画像の形 | readback・offscreen（読み手は触らない） | — | 読む |
| 4.8 | 読み戻しは HDR に依らない | 読みは入れ物だけ・白の倍率は写しだけ | — | 読む |
| 5.1 | 今の画素の檻を ±1 のまま | 今の WARP の檻 | — | テスト |
| 5.2 | 離れたら見本を計算し直す | 今の WARP の檻の見本 | — | テスト |
| 5.3 | 差分の描き直しはバイトで一致 | 今の差分の描き直しのテスト | — | テスト |
| 5.4 | 上げ下げの形の一致 | 今の上げ下げのテスト | — | テスト |
| 5.5 | 8 ビット固定のテストを直す | テストの足場 | — | テスト |
| 5.6 | WARP と実 GPU の分け方 | テストの置き場 | — | テスト |
| 5.7 | ID の描き先は完全一致 | id_target（`ID_FORMAT`） | — | テスト |
| 6.1 | 持ち続ける入れ物の数を増やさない | composite・readback | — | — |
| 6.2 | 大きくなるのは途中の入れ物と描画面だけ | color の定数・id_target・画像の頁 | — | — |
| 6.3 | 形式を読むテスト | `format_tests` | `GetPixelFormat` | テスト |
| 7.1 | 描画面を f16 scRGB | systems surface・color | `SURFACE_FORMAT` | 写す |
| 7.2 | 写す 1 回でガンマ→線形 | color_effects 写しの列 | `copy_to` | 写す |
| 7.3 | SDR の画面では白＝1.0 | surface_tone・color_effects | 白の倍率 1.0 | 写す |
| 7.4 | HDR の画面では SDR の白÷80 | display_config・surface_tone | 白の倍率 | 明るさ |
| 7.5 | 変化を OS の通知で受ける | app・lifecycle・surface_tone | 印 | 明るさ |
| 7.6 | 別の画面へ移ったとき | window_pos・surface_tone | 印 | 明るさ |
| 7.7 | 読めないとき warn と 1.0 | surface_tone | — | エラー処理 |
| 7.8 | 形式と色の尺度は 1 か所 | color `SURFACE_FORMAT` | 定数 | — |
| 7.9 | 変換の決定論のテスト | `color_tests`・`color_effects_tests` | — | テスト |
| 7.10 | 描画面が実 GPU で出る | `composite_systems_test` | `read_wuc_surface` | テスト |
| 8.1 | シェルの鍵で宣言 | emo-present `blend_space` | `read_blend_space` | 着せ替え |
| 8.2 | 宣言なしは srgb | `blend_space` | — | — |
| 8.3 | 知らない値は warn と srgb | `blend_space` | — | エラー処理 |
| 8.4 | linear は節の絵のガンマを外して線形で混ぜる | gpu_atlas `linear_leaf`・draw_nodes・color_effects `degamma_image` | `degamma_image` | 描く |
| 8.5 | linear はガンマを直さず写す | color_effects 写しの列 | `copy_to` | 写す |
| 8.6 | linear の読み戻しはガンマをかけて 1 回丸め | color `to_bgra8` | `to_bgra8` | 読む |
| 8.7 | 着せ替えで描き直す | mount（作り直し）・surface_tone | — | 着せ替え |
| 8.8 | 尺度は描画面の木ごと・バルーンは srgb | visual `BlendSpace`・surface_tone | — | 着せ替え |
| 8.9 | 画像の頁は 8 ビット sRGB のまま | 頁は今のまま・ガンマを外した列は頁から等倍で記録した命令の列 | — | 描く |
| 8.10 | 対応表に記録 | `doc/COMPAT_ARCHITECTURE.md` | — | — |
| 8.11 | linear の場面の確かめ | `emit_linear_tests` | — | テスト |
| 8.12 | 鍵の読みと届きのテスト | `blend_space_tests` | — | テスト |

## Components and Interfaces

| 部品 | 層 | 役 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| color | wintf graphics | 形式・色の尺度・変換・8 ビットへの直し・精度の設定 | 1.4, 1.5, 1.7, 2.3, 2.4, 4.4, 6.2, 7.8, 7.9, 8.6 | windows（P0） | Service, State |
| color_effects | wintf graphics | 写しの効果の列・linear の節の列 | 1.6, 7.2, 7.3, 7.4, 8.4, 8.5 | color（P0）・D2D の効果（P0） | Service |
| SurfaceComposite の変更 | wintf graphics | f16 の入れ物・tone を持って写す・読み戻しを直す | 1.1, 1.6, 1.8, 4.1〜4.8, 6.1 | color・color_effects（P0） | Service, State |
| GroupWork と emit の変更 | wintf draw | f16 の作業用の絵 | 1.2, 1.4, 2.1, 2.2 | color（P0） | Service |
| linear の頁の列 | emo-present gpu_atlas・draw_nodes | ガンマを外した列を記録して linear の木の節に載せる | 8.4, 8.9 | wintf `degamma_image`（P0） | Service |
| readback の変更 | wintf graphics | 積んで後で受け取る読みを f16 で | 4.3, 4.4, 4.7 | color（P0） | Batch |
| surface_tone | wintf systems | 尺度を根から描画面へ・白の変化で写し直し | 7.3〜7.7, 8.7, 8.8 | display_config（P0）・app の印（P1） | State, Event |
| display_config | wintf com | 画面の SDR の白と HDR かどうかを読む | 7.4, 7.7 | `Win32_Devices_Display`（P0） | Service |
| blend_space（emo-present） | emo-present | 鍵を読む | 8.1, 8.2, 8.3, 8.12 | areka-parsers `parse_kv`（P2） | Service |
| 尺度の運び | emo-compose・emo-present | `EmoWorld` から emo-surface の根へ | 8.7, 8.8 | wintf `BlendSpace`（P0） | State |
| 文字を焼く絵の変更 | emo-text | f16 の焼く絵・DC の精度 | 1.3, 1.4 | wintf color（P0） | — |

### wintf graphics

#### color（`crates/wintf/src/ecs/graphics/color.rs`）

| 項 | 中身 |
|---|---|
| 役 | 途中の入れ物と描画面の形式・色の尺度を 1 か所で決め、色の変換と 8 ビットへの直しを持つ |
| 要件 | 1.4, 1.5, 1.7, 2.3, 2.4, 4.4, 6.2, 7.8, 7.9, 8.6 |

**責務と制約**
- 形式の値はここにしか書かない。ほかのファイルは定数を引く（書き漏れは `format_tests` が捕まえる）。
- 条件（面の数・フェード・HDR・尺度）で形式を変える関数を持たない（1.5）。
- 変換は sRGB の決まり（IEC 61966-2-1 の区分の式）。CPU の側の正本で、GPU の効果の答えを確かめる見本にもなる。

**契約**: Service [x] / State [x]

```rust
pub const INTERMEDIATE_FORMAT: DXGI_FORMAT;              // DXGI_FORMAT_R16G16B16A16_FLOAT
pub const ID_FORMAT: DXGI_FORMAT;                        // DXGI_FORMAT_B8G8R8A8_UNORM（当たりの ID の描き先だけ）
pub struct SurfaceFormat {
    pub dxgi: DXGI_FORMAT,                               // R16G16B16A16_FLOAT
    pub wuc: DirectXPixelFormat,                         // R16G16B16A16Float
    pub alpha: DirectXAlphaMode,                         // Premultiplied
    pub color_space: DXGI_COLOR_SPACE_TYPE,              // RGB_FULL_G10_NONE_P709（scRGB）
}
pub const SURFACE_FORMAT: SurfaceFormat;                 // 描画面と将来の 3D のスワップチェーンが引く値
pub const SCENE_WHITE_NITS: f32 = 80.0;                  // scRGB の 1.0

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Component)]
pub enum BlendSpace { #[default] Srgb, Linear }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SurfaceTone { pub blend: BlendSpace, pub white_scale: f32 } // 既定 { Srgb, 1.0 }

pub fn srgb_to_linear(v: f32) -> f32;
pub fn linear_to_srgb(v: f32) -> f32;
pub fn white_scale(hdr: bool, sdr_white_nits: f32) -> f32; // HDR でなければ 1.0・HDR なら nits / 80
pub fn f16_to_f32(bits: u16) -> f32;                       // 依存を足さない短い読み解き
pub fn to_bgra8(pixel: [u16; 4], blend: BlendSpace) -> [u8; 4]; // RGBA の f16（α 掛け済み）→ BGRA 8 ビット・ガンマの値・α 掛け済み
pub fn rows_to_bgra8(mapped: &[u8], pitch: u32, size: (u32, u32), blend: BlendSpace) -> Vec<u8>; // 1 行＝幅×4 バイトに詰める
pub fn prepare_dc(dc: &ID2D1DeviceContext);               // SetRenderingControls(bufferPrecision = 16BPC_FLOAT, tileSize は今の値のまま)
```

- `to_bgra8` の `Srgb`: 各成分を `round(clamp(v, 0, 1) × 255)` にする（四捨五入・1 回だけ）。`Linear`: α が 0 なら 0、そうでなければ `c / a` を `linear_to_srgb` に通し、`a` を掛けてから四捨五入（α 掛け済みの関係を保つ）。α はどちらも `round(a × 255)`（尺度に依らない・8.6）。
- 事前条件: `pixel` は D2D が書いた f16（NaN を含まない）。事後条件: `Srgb` で 8 ビットの値 v を f16 に入れた値を渡すと v が返る（f16 の誤差は 0.124 段以下・2.3・2.4）。
- `prepare_dc` は、作る所ごと（共有の DC・まとめの DC・画面の外の DC・読み戻しの DC・文字の DC）と、`copy_to` が受けた WUC の DC に掛ける。精度が装置で使えないときは D2D が描く回（`EndDraw`）に断る＝今の描く失敗の道に乗る（1.8）。

**実装メモ**
- 統合: `ecs/graphics/mod.rs` から `wintf::ecs::color` として公開（emo-text が使う）。`BlendSpace` は `visual/mod.rs` から Visual の根の component として公開する。
- 検証: `color_tests.rs`（GPU なし）。
- 危険: Rust の `f16` の型の安定版での可否は調べない（使わない）。

#### color_effects（`crates/wintf/src/ecs/graphics/color_effects.rs`）

| 項 | 中身 |
|---|---|
| 役 | D2D の組み込みの効果で、写しの色の変換と `linear` の節の絵のガンマを外す列を作る |
| 要件 | 1.6, 7.2, 7.3, 7.4, 8.4, 8.5 |

**契約**: Service [x]

```rust
/// 描画面へ写す絵: Srgb なら ColorManagement(G22_P709 → G10_P709・BEST・PREMULTIPLIED) → WhiteLevelAdjustment、
/// Linear なら WhiteLevelAdjustment だけ。white_scale が 1.0 のときも同じ列を通す（分かれ道を作らない）。
pub(crate) fn present_image(dc: &ID2D1DeviceContext, source: &ID2D1Bitmap1, tone: SurfaceTone) -> Result<ID2D1Image>;

/// 元の絵のガンマを外した絵: ColorManagement(G22_P709 → G10_P709・BEST・PREMULTIPLIED)。
/// emo-present の gpu_atlas が、頁から等倍で記録した leaf をこれに通して linear 用の列を記録する（公開の口）。
pub fn degamma_image(dc: &ID2D1DeviceContext, image: &ID2D1Image) -> Result<ID2D1Image>;
```

- ガンマを外すのは、頁の画素を拾う一番手前（頁から等倍で記録した `leaf`）の 1 回だけ。節の置き場所・拡大・将来の要素ごとの変換は、その後に線形の値の上で 1 回だけ掛かる（今の描画の形に合わせた仕組みにしない）。
- 研究の R2（改め）: ガンマを外した列を k=1.5 と任意の 2 次元の変換の下で描いたとき、補間が線形の値の上で起きる（D2D が変換を効果の手前へ押し下げて元のガンマの値を拾わない）ことを WARP で、線形の値で計算した見本と比べて確かめる。押し下げが起きると分かったら、`linear` の木の節だけ、emit が世界の変換を単位にして 2D affine transform の効果で節の変換を掛ける形に替える（ガンマを外すのは同じく頁の手前の 1 回）。

- 事前条件: `dc` は `ID2D1DeviceContext5` に cast できる（color context を DXGI の色空間から作る）。cast できない・効果を作れないときは `Err`。
- 白の効果の性質（`InputWhiteLevel`・`OutputWhiteLevel`）は、出力が入力の `white_scale` 倍になる組で設定する（出力＝入力×`InputWhiteLevel`÷`OutputWhiteLevel` と測れたので `Input = 80 × white_scale`・`Output = 80`。`color_effects_tests` で倍率を確かめる・研究の R4）。
- 不変: 色を直すのはこの列だけ。途中の入れ物どうしの写しはこの列を通さない。

**実装メモ**
- 統合: `present_image` は `copy_to`／`copy_rect_to` が `DrawImage(effect の出力, offset, src_rect, NEAREST_NEIGHBOR, SOURCE_OVER)` で描く。効果はその DC の上で写すたびに作る（WUC の DC は回ごとに受け取るため。`shortcut: 写すたびに効果を作る、写しの時間が測りで目立ったら同じ装置の DC で使い回せるか確かめて入れ物に控える`）。
- 失敗: `copy_to` は値を返さない（`render.rs` の口）。効果を作れないときは `error!`（面の名前・段・HRESULT）を残し、`BeginDraw` で受けた更新の範囲を透明で `Clear` してから終え（`BeginDraw` の後の範囲の中身は決まっていないため）、入れ物の「写しを失った」印（`Cell<bool>`）を立てる。`presented()` はこの印が立っていれば偽を返す。`render.rs` は `Changed<SurfaceGraphicsDirty>` でしか動かず、自分では描き直しを頼まないので、`surface_tone.rs` の係（`retry_lost_present`）が次の回に印の立った入れ物の `SurfaceGraphicsDirty` を変え、写し直しを起こす（黙って捨てない・透明のまま残さない）。この道は `surface_tone_tests.rs` で確かめる。
- 危険: BEST の品質は機能レベル 10_0 以上と浮動小数の途中を要る。満たさない装置では描く回に断られ、今の描く失敗の道に入る。

#### SurfaceComposite の変更（`composite.rs`）

| 項 | 中身 |
|---|---|
| 役 | f16 の入れ物で合成し、tone を持って描画面へ写し、読み戻しを 8 ビットへ直す |
| 要件 | 1.1, 1.6, 1.8, 4.1, 4.2, 4.3, 4.4, 4.6, 4.8, 6.1 |

**契約**: Service [x] / State [x]

```rust
pub(crate) fn create_bitmap(dc: &ID2D1DeviceContext, size: (u32, u32), format: DXGI_FORMAT,
                            options: D2D1_BITMAP_OPTIONS) -> Result<ID2D1Bitmap1>;

impl SurfaceComposite {
    pub(crate) fn new(dc: &ID2D1DeviceContext, size: (u32, u32)) -> Result<Self>; // 形は今のまま・中身は f16
    pub(crate) fn tone(&self) -> SurfaceTone;
    pub(crate) fn set_tone(&mut self, tone: SurfaceTone);          // 尺度が変わるときは呼ばない（入れ物を捨てる）
    pub(crate) fn request_present(&mut self);                      // presented を偽に（白だけが変わったとき）
    pub(crate) fn copy_to(&self, dst: &ID2D1DeviceContext, offset: POINT);            // 形は今のまま・present_image を通す
    pub(crate) fn copy_rect_to(&self, dst: &ID2D1DeviceContext, rect: PxRect, offset: POINT); // 同上
    pub(crate) fn draw_intermediate(&self, dst: &ID2D1DeviceContext, offset: POINT); // 色を変えずに描く（読み戻し用）
    pub(crate) fn read_pixel(&self, x: u32, y: u32) -> Result<[u8; 4]>;  // f16 の 1×1 の写し先 → to_bgra8(tone.blend)
    pub(crate) fn read_all(&self, device: &ID2D1Device) -> Result<Vec<u8>>; // f16 の写し先 → rows_to_bgra8(tone.blend)
}
```

- 状態: `tone`（既定 `{Srgb, 1.0}`）・写しを失った印。`note_composite_created` が作りたての入れ物へ `SurfaceGraphics.tone` を写す。
- 入れ物の数: 入れ物 1 枚と 1×1 の写し先は今のまま（形式だけ f16）。平行移動の作業用の絵と全体の読みの写し先は今どおり呼び出しの間だけ（6.1）。
- 控え: `PixelReadState.last` は直した後の `[u8; 4]` を `(x, y, generation)` で持つ（4.6）。
- 白の倍率は `copy_to` の中だけで掛かる。読み戻しは掛けない（4.8）。

**実装メモ**
- 研究の R5: f16 の `CPU_READ | CANNOT_DRAW` の写し先を D2D が作れて `Map` できることを最初に WARP で確かめる。作れない装置があれば、`enqueue_in` と同じ D3D11 の f16 の staging のテクスチャで読む形に替える（どちらでも `to_bgra8` を通る）。
- `composite.rs` は 490 行。効果の列は `color_effects.rs`、変換は `color.rs` に置き、1,000 行を越えない。

#### GroupWork と emit の変更（`visual/draw/emit.rs`）

| 項 | 中身 |
|---|---|
| 役 | 作業用の絵を f16 で作る |
| 要件 | 1.2, 1.4, 2.1, 2.2 |

- `GroupWork::take` は `INTERMEDIATE_FORMAT` で絵を作り、作った DC に `prepare_dc` を掛ける。形式はいつも f16（描き先の形式に合わせる分かれ道を作らない・1.5）。描き先を読む描き方（`copy_area` の `CopyFromBitmap`）は、製品の描き先がいつも f16 なので通る。テストの足場の自前の的も f16 にする（5.5）。
- emit は混ぜる尺度で分かれ道を持たない。`linear` の木では、節の `command_list` が最初からガンマを外した列（emo-present の `draw_nodes.rs` が載せる）なので、今と同じ重ね方（`SOURCE_OVER`・`BlendImage`・`draw_blend_atop`）で描けば線形の値で混ざる（8.4）。研究の R2 で押し下げが分かったときだけ、`linear` の木の節に変換の効果を通す分かれ道を足す。
- まとめの絵・層・描き先を読む描き方は値をそのまま運ぶ（`linear` の木では線形の値・`srgb` の木ではガンマの値）。画像の頁は 8 ビットの sRGB のまま（8.9）。

**実装メモ**
- `emit.rs` は 552 行。分かれ道は `draw_image` の中の数行で済み、列は `color_effects.rs` に置く。

#### readback の変更（`readback.rs`）

| 項 | 中身 |
|---|---|
| 役 | 積んで後で受け取る読みを f16 のまま重ね、受け取るときに 8 ビットへ直す |
| 要件 | 4.3, 4.4, 4.5, 4.7 |

**契約**: Batch [x]
- 起こり: `enqueue_surface_read(world, owner)`（形は今のまま）。
- 中身: 的と staging の D3D11 のテクスチャを `INTERMEDIATE_FORMAT` で作り、DC に `prepare_dc`。基の入れ物を `draw_intermediate`、上げた子孫は `create_bitmap(INTERMEDIATE_FORMAT)` の一時の絵へ `draw_intermediate` してから `DrawImage(SOURCE_OVER)` で重ねる（f16 のまま重ねる）。
- 受け取り: `PendingSurfaceRead::finish` が `rows_to_bgra8(mapped, pitch, size, base.tone().blend)` で 1 行＝幅×4 バイトの BGRA にする。
- 4.4 の読み方: 上げた子孫が無い面では、3 つの読みが同じ入れ物の同じ f16 を同じ `to_bgra8` に通すので同じ値になる。上げた子孫を重ねた全体の読みは、重ねた結果を 1 回だけ丸める。
- 当たり判定の `surface_alpha_at`・`over` は 8 ビットの `read_pixel` の値を受けるので変えない（4.5）。

#### systems/surface_tone（`systems/surface_tone.rs`）

| 項 | 中身 |
|---|---|
| 役 | 根の `BlendSpace` と窓の画面の白の倍率を、木の描画面へ届ける |
| 要件 | 7.3, 7.4, 7.5, 7.6, 7.7, 8.7, 8.8 |

**契約**: State [x] / Event [x]

- 尺度の解決（`resolve_blend_space`）: `Added<SurfaceGraphics>` か、祖先の `Changed<BlendSpace>` のある描画面について、自分から根へ上って最初に見つかる `BlendSpace`（無ければ `Srgb`）を `SurfaceGraphics.tone.blend` に書く。自動で上げた子孫も根の値を受ける（ひとつの木で混ぜない・8.8）。入れ物があり尺度が違うときは入れ物を捨て、`SurfaceGraphicsDirty` を変える（全部描き直す）。
- 白の倍率（`update_output_white`）: 窓に `OutputMonitor { hmonitor, white_scale }` を持たせる。窓ができたとき、または `App` の「出口の明るさを読み直す」印が立ったとき、窓の `MonitorFromWindow` から `display_config::read` で読み、`white_scale(hdr, nits)` を出す。前と違えば、その窓の下の描画面の `SurfaceGraphics.tone.white_scale` と入れ物の `set_tone` を替え、`request_present` と `SurfaceGraphicsDirty` を変える（合成し直さず写しだけ）。
- 読めないとき: `warn!`（窓・HMONITOR・HRESULT）を残し、`white_scale = 1.0` で描き続ける（7.7）。
- 写し直し（`retry_lost_present`）: 写しを失った印の立った入れ物を持つ描画面の `SurfaceGraphicsDirty` を変える（`copy_to` の失敗の後の写し直し・1.8・7.2）。
- 並び: `PreRenderSurface` で `deferred_surface_creation_system` の後、`RenderSurface` の前。作った回の入れ物は `note_composite_created` が `SurfaceGraphics.tone` を写すので、最初の回から正しい（1 フレーム遅らせない）。

**イベント**
- 受ける通知: `WM_DISPLAYCHANGE`（HDR の入り切り・画面の構成）、`WM_SETTINGCHANGE`、`WM_WINDOWPOSCHANGED` で `MonitorFromWindow` が前と違う（別の画面へ移った・7.6）。どれも `App` の印を立てるだけ。印は `surface_tone` が読んで下ろす（`detect_display_change_system` の印とは別の印）。
- 通知の源（決め済み）: SDR の白の明るさの滑り棒を動かしたときに届く通知は文書に無い。タスクの最初に、実機の HDR の画面で滑り棒を動かしたときに届く通知を測る。上の 3 つのどれかが届けばそれで足り、`Win32_Devices_Display` の 1 語だけを足す。どれも届かなければ、Windows 11 22621 からの `DisplayInformation`（`IDisplayInformationStaticsInterop::GetForWindow` の `AdvancedColorInfoChanged`）を通知の源に足し、`Graphics_Display` の語も同じ 1 回の相談で足す。22621 より古い Windows では `DisplayInformation` の通知を使わず、上の 3 つの通知で読み直す形にとどめる（滑り棒の変化は次にそのどれかが届いたときに写る・描画は止まらない）。その道に入ったことを `info!` で 1 回残す。

#### display_config（`com/display_config.rs`）

| 項 | 中身 |
|---|---|
| 役 | HMONITOR の画面の SDR の白の明るさと HDR かどうかを OS から読む |
| 要件 | 7.4, 7.7 |

**契約**: Service [x]

```rust
pub struct MonitorOutput { pub hdr: bool, pub sdr_white_nits: f32 }
pub fn read(monitor: HMONITOR) -> windows::core::Result<MonitorOutput>;
```

- 中身: `GetMonitorInfoW` の `szDevice` と `QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS)` の経路の `DISPLAYCONFIG_SOURCE_DEVICE_NAME.viewGdiDeviceName` を突き合わせ、その経路の対象に `DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO`（HDR が入っているか）と `DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL`（`SDRWhiteLevel / 1000 × 80` nit）を読む。
- 一次情報源は OS の表示の構成（DWM が SDR の内容に使う値と同じ所）。DXGI の出力（`IDXGIOutput6`）は使わない（HDR かどうかしか分からず、2 つの道になる）。
- 依存: windows の `Win32_Devices_Display` の機能（`Cargo.toml` の 1 回の相談）。

### emo の側

#### blend_space（`crates/areka-emo-present/src/blend_space.rs`）

| 項 | 中身 |
|---|---|
| 役 | シェルの `descript.txt` の本文から `areka.blendspace` を読む |
| 要件 | 8.1, 8.2, 8.3, 8.12 |

```rust
pub(crate) const BLEND_SPACE_KEY: &str = "areka.blendspace";
pub(crate) fn read_blend_space(shell_dir: &Path, descript: Option<&str>, records: LoadRecords) -> areka_emo_compose::BlendSpace;
```

- 値は前後の空白を除いて ASCII の大文字小文字を区別せずに `srgb`／`linear` と比べる。鍵が無ければ `Srgb`（記録なし）。どちらでもなければ `warn!`（鍵・値・シェルのフォルダ）を残して `Srgb`（8.3）。記録を出さない読み込み（`LoadRecords::Quiet`）では `warn!` も出さない（戻り値は同じ）。
- `self_alpha.rs` と同じく fs に触らない（`shell_target.rs` が読んだ本文を受ける）。`parse_kv` は `areka-parsers` の `kv/parse.rs`（`shell/{model,decode}.rs` は surfaces.txt の読みで、触らない）。
- 鍵の名前は ukadoc の `descript.txt` の `カテゴリ.名前` の形（`seriko.use_self_alpha` など）に倣い、areka 専用であることが名前で分かるよう `areka.` を頭に置く（決め済み。後の areka 専用の鍵もこの頭に揃える）。

#### 尺度の運び（emo-compose `world.rs`・emo-present `shell_target.rs`・`presenter/show.rs`・`mount.rs`・`offscreen.rs`・`presenter/snapshot.rs`・本体 `offline_dump/render.rs`）

| 項 | 中身 |
|---|---|
| 役 | シェルの尺度を、そのシェルの面の描画面の木の根（`emo-surface`）と、画面の外で描く根へ載せる |
| 要件 | 8.7, 8.8 |

- `EmoWorld` に `blend_space()`／`set_blend_space()` の欄を足す（既定 `Srgb`）。`shell_target.rs` が `EmoWorld` を作る所で読んだ値を載せる。バルーンの `EmoWorld`（`balloon.rs`）は載せない＝いつも `Srgb`（8.8）。
- `presenter/show.rs` が `VisualMount::attach` に `EmoWorld` の尺度を渡し、`mount.rs` が `emo-surface` の束に wintf の `BlendSpace` を入れる。着せ替えは `emo-surface` を作り直すので、新しい根は最初から新しい尺度を持つ（8.7）。
- `OffscreenRenderer::render_plan` は尺度を受けて使い捨ての根に付ける。`presenter/snapshot.rs` は target の `EmoWorld` の尺度を渡し、`offline_dump/render.rs` は `ShellTarget` の尺度を渡す。MCP の `dump_surface.rs` はこの道の先にあり、触らない（4.7）。
- 窓の entity には付けない（窓の下の文字の描画面は別の根で、シェルの面だけを `linear` にする）。
- 描く計画を wintf の節にする所（`draw_nodes.rs` の `sync` を呼ぶ presenter と画面の外の道）は `EmoWorld` の尺度を `sync` に渡す。`Linear` のとき `draw_nodes.rs` は `gpu_atlas.rs` の `linear_leaf`／`linear_fill` を節に載せる（頁は 8 ビットのまま・ガンマを外した列は頁ごとの控えに足すだけ）。

#### 文字を焼く絵の変更（emo-text `viewbox_draw_record.rs`・`viewbox_draw.rs`）

- `target_props` の形式を `wintf::ecs::color::INTERMEDIATE_FORMAT` にする（1.3）。`viewbox_draw.rs` の自前の DC に `prepare_dc`（1.4）。焼いた絵は命令の列を通って入れ物へ `DrawImage` で描かれるので、読み手は変わらない。
- 研究の R3: 透明の的のグレースケールの文字のぼかしが f16 の的で 8 ビットの的と 1 段以内で同じかを、今の文字の檻（emo-text の WARP の読み戻しのテスト群）で確かめる。離れるなら 5.2 の手順で見本を計算し直す。

## Data Models

### Domain Model

- `BlendSpace`（wintf）: 描画面の木の根の component。`Srgb`（既定）／`Linear`。根から上げた子孫まで同じ値。
- `SurfaceTone`（wintf）: 描画面ごとの `{ blend, white_scale }`。`SurfaceGraphics` が持ち、作った入れ物へ写す。`white_scale` は SDR の画面で 1.0、HDR の画面で SDR の白の明るさ÷80。
- `OutputMonitor`（wintf）: 窓の component。今の HMONITOR と白の倍率（読み直しの比べに使う）。
- `BlendSpace`（emo-compose）: `EmoWorld` の欄。emo-present が wintf の値へ写す（emo-compose は wintf を知らない）。

不変:
- ひとつの描画面の木の中の入れ物は、どれも同じ尺度の値を持つ。
- 途中の入れ物の値は scRGB の白の倍率を含まない（倍率は写しだけ）。
- 読み戻しの値は `tone.blend` だけで決まり、`white_scale` に依らない。

### Data Contracts & Integration

- 途中の入れ物の画素: `R16G16B16A16_FLOAT`・α 掛け済み。`Srgb` の木はガンマの値（0〜1）、`Linear` の木は線形の値（0〜1）。
- 描画面の画素: `R16G16B16A16_FLOAT`・α 掛け済み・scRGB（線形・P709 の原色）。白＝`white_scale`。
- 読み戻しの画素: 今と同じ。BGRA 8 ビット・α 掛け済み・ガンマの値・1 行＝幅×4 バイト。

## Error Handling

### Error Strategy

| 失敗 | 扱い | 記録 |
|---|---|---|
| f16 の入れ物・作業用の絵・焼く絵・描画面を作れない | 今の作る口の失敗の道（`render.rs` の `STAGE_CREATE`・`GroupWork` の `error!`・文字の `device_err`・`deferred_surface_creation_system` の失敗）。8 ビットへ替える分かれ道は書かない（1.8） | 今の `error!` |
| D2D の精度・BEST の品質を装置が受けない | 描く回（`EndDraw`）に断られ、今の描く失敗の道 | 今の `error!` |
| 写しの効果の列を作れない | 更新の範囲を透明で `Clear` して終え、写しを失った印を立てる。`surface_tone` の係が次の回に `SurfaceGraphicsDirty` を変えて写し直す | `error!`（面・段・HRESULT） |
| linear の節の効果を作れない | `emit` の今の節の失敗と同じ（その回の合成を `Err` にして入れ物を捨てる） | `error!` |
| f16 の写し先を作れない・`Map` できない | `read_pixel`／`read_all`／`finish` が `Err`（今の読み戻しの失敗の道） | 今の `error!` |
| SDR の白・HDR を読めない | `white_scale = 1.0` で描き続ける（7.7） | `warn!` |
| 鍵の値が知らない語 | `Srgb` として扱う（8.3） | `warn!`（鍵・値・フォルダ） |

### Monitoring

- 白の倍率が変わったときに `info!`（窓・HMONITOR・HDR・nit・倍率）を 1 行残す（実機で通知が届いたことを読める）。
- 尺度の解決で `Linear` を根に見つけたときに `debug!`（根の名前）。

## Testing Strategy

GPU のテストの置き場は tech.md の Testing のとおり: 合成の答えの画素は WARP（画面に出さない）、描画面が画面に出ることは実 GPU。新しい確かめのために、ほかの GPU のテストを WARP へ替えない（5.6）。どのテストも時刻・乱数・画面・窓に依らない（3.5）。

### 単体（GPU なし）

- `color_tests.rs`: `srgb_to_linear`→`linear_to_srgb` を 8 ビットの全 256 段で往復し、8 ビットへ丸めた値が元の段とバイトで同じ（7.9）。`white_scale(false, *) = 1.0`・`white_scale(true, 80) = 1.0`・`white_scale(true, 240) = 3.0`（7.3・7.4・7.9）。`f16_to_f32` の代表値（0・1・0.5・非正規化数・255 段の全値）。`to_bgra8` の `Srgb` で全 256 段の f16 がもとの段に戻る（2.3・2.4）。`to_bgra8` の `Linear` で、線形の値をガンマへ戻してから丸め、α は尺度に依らない（8.6）。
- `blend_space_tests.rs`: 鍵あり（`srgb`・`linear`・大文字と空白）・鍵なし・知らない値（`warn!` と `Srgb`）（8.1〜8.3・8.12）。
- `surface_tone_tests.rs`（World だけ）: 根の `BlendSpace` が根と上げた子孫の `SurfaceGraphics.tone` に届く・付けていない木は `Srgb`（8.8）。白の倍率が変わると入れ物が `presented == false` になり `SurfaceGraphicsDirty` が変わる（7.5）。読めないときに `warn!` と 1.0（7.7）。印が無い回は読みに行かない（毎フレーム読まない・7.5）。

### 合成の答え（WARP）

- `emit_precision_tests.rs`（srgb・3.1〜3.6）: どの場面も、テストの中で「重ねるたびに 8 ビットへ丸めたときの値」を計算し、正確な値から 1 段より離れる画素があることを assert してから（場面が弱くないことの番）、`render_tree_offscreen` の読み戻しが正確な値から 1 段以内であることを確かめる。場面ごとに「最大のずれ・8 ビットの見本の最大のずれ」を ASCII の 1 行で出す（通っても落ちても出る・`--nocapture` で読む・3.6）。
  - 場面 A（3.1）: c=a=3/255 の同じ部品を 16 枚 `SOURCE_OVER`（8 ビットの見本は 3 段離れる）。
  - 場面 B（3.2）: 不透明度 o=k/255（k=1〜254 の全段）の列。各段で、場面 A の 16 枚を入れ子のまとめ（作業用の絵）に描き、そのまとめを不透明度 o で親へ描き、上にさらに同じ部品を 4 枚重ねる（丸めが 3 回以上つながる）。
  - 場面 C（3.3）: k=1.5 で c=a=3/255 の部品を 16 枚重ねる。正確な値は k=1.5 の補間の重み（0.5・0.25 など 2 の累乗の分数）で実数で計算する。
  - 8 ビットで描く道は製品のコードに置かない（見本はテストの中の計算だけ・3.4）。
- `emit_linear_tests.rs`（8.11）: 場面 A〜C を `BlendSpace::Linear` の根で描き、正確な値（線形の値で実数で計算し、最後に 1 回だけガンマをかけて丸めた値）から 1 段以内であることと、同じ場面の `Srgb` の答えと違う画素があることを確かめる。k=1 の不透明な部品が元の画素とバイトで同じこと。節に k=1.5 と回転を含む 2 次元の変換を掛けた場面で、補間が線形の値の上で 1 回だけ起きる（線形の値で計算した見本から 1 段以内・研究の R2）。
- `color_effects_tests.rs`（7.2・7.9）: 全 256 段のガンマの値の帯を f16 の的に描き、`present_image` を f16 の的へ描いて読み、`srgb_to_linear(v) × white_scale` と比べる（white_scale は 1.0 と 3.0）。ガンマの値から直す列（srgb の写し・`degamma_image`）は、8 ビットへ戻すと全 256 段が元の段とバイトで同じこと（7.9）と、WARP で線形の値×倍率からの絶対差の上限（`1e-3 × white_scale`）で確かめ、α 掛け済みの帯（α=0.5）を `degamma_image` に通して α が 0.5 のままで色が `srgb_to_linear × 0.5` に近いことも確かめる。WARP の Color management 効果は表で近似するため f16 の 1 ULP より粗い（research.md §12.6）。線形だけの列（`linear` の写し）の許容差は f16 の 1 ULP の幅で、テストの中で計算して出す。
- 今の檻（5.1〜5.4）: emo-present の `draw_methods_warp_tests.rs`・`draw_methods_blend_warp_tests.rs`・`draw_methods_composite_warp_tests.rs`、wintf の `emit_*_tests.rs` を許容差 ±1 のまま回す。1 段より離れる画素が出た見本は、許容差を広げず、正確な値から計算し直す（5.2）。差分の描き直しと全部描いた答えのバイトの一致・上げ下げの一致は今の許容差のまま。
- `readback_f16_tests.rs`（4.1〜4.4・4.6・4.8）: 同じ入れ物を 1 画素・全体・積んで後で受け取る読みで読み、全部の画素で同じ値。同じ座標・同じ世代の 2 回目の 1 画素の読みが GPU を読まない（`gpu_reads` が増えない）。`white_scale` を変えても読み戻しの値が同じ。
- `format_tests.rs`（6.3・1.1〜1.3・1.7・5.7）: 入れ物・1×1 の写し先・作業用の絵・文字を焼く絵が `R16G16B16A16_FLOAT`、当たりの ID の描き先が今の 8 ビットの形式（`GetPixelFormat` で読む）。WARP の `GraphicsCore` を作り直した後も同じ（1.7）。画像の頁の形式は emo-present の既存の頁の口から読み、8 ビットであること（6.2）。
- 当たりの ID の描き先のテスト（`id_target_tests.rs`）は今の完全一致のまま（5.7）。

### 実 GPU

- `crates/wintf/tests/graphics/composite_systems_test.rs`（7.1・7.3・7.10）: 描画面が `R16G16B16A16Float` で作られ、`read_wuc_surface` を f16 の絵へ `CopySurface` して読む形に直し、読んだ scRGB の値を `linear_to_srgb` で 8 ビットに戻すと、同じ面の読み戻しの値と 1 段以内（SDR の画面の白＝1.0）。線形の値の絶対差の上限は置かない（実 GPU の効果は WARP より粗い・research.md §12.8）。

### 実機（開発者の画面）

- HDR を入れた画面での見え方（白が SDR の白の明るさで出る）と、HDR の入り切り・画面をまたぐ移動・SDR の白の滑り棒で `info!` の 1 行が出て描き直されること（7.4〜7.6）。滑り棒の通知はタスクの最初の測りと一緒に行う。

## Performance & Scalability

- メモリ: 入れ物は 1 画素 8 バイト（今の倍）、描画面も 8 バイト。描画面 1 枚あたり 8 → 16 バイト／画素（例: 物理 600×900 の面は 4.3 MB → 8.6 MB・どれも GPU の側）。入れ物の数は変えない（6.1）。画像の頁と ID の描き先は変えない（6.2）。
- 写し: 写すたびに効果の列を作って描く（`shortcut` の注記どおり、目立てば控える）。
- 白の倍率の読み直しは通知のときだけ（毎フレーム読まない）。

## Supporting References

- 研究と測りの記録: `research.md`（ギャップ分析・§10 設計の段の調べと決め）。
- Microsoft Learn: High dynamic range and wide color gamut（Win32）・White level adjustment effect・Color management effect・`ID2D1DeviceContext5::CreateColorContextFromDxgiColorSpace`・`DXGI_COLOR_SPACE_TYPE`・`DISPLAYCONFIG_SDR_WHITE_LEVEL`・`D2D1_RENDERING_CONTROLS`・Precision and clipping in effect graphs（URL は research.md）。

## Open Questions / Risks

1. **`Cargo.toml` の windows の機能の語**（決め済み）: タスクの最初に滑り棒の通知を実機で測って足す語を決め、workspace の `Cargo.toml` を触る `shiori4-api` のセッションと 1 回だけ相談して触る順を決める。22621 より古い Windows の振る舞いは「通知の源」のとおり。
2. **`linear` のガンマを外す所**（決め済み）: 頁から等倍で記録した `leaf` の手前（`gpu_atlas.rs` の `linear_leaf`・`draw_nodes.rs` が載せる）。触らないとしていた 2 つのファイルを触るが、今のウェーブで走っている兄弟は触らない。roadmap の約束の行は着地のときに直す。
3. **`doc/COMPAT_ARCHITECTURE.md` の §8 の行**（決め済み）: §8 の表の末尾への追記はウェーブの約束で許す重なり。後に着地する側が rebase で行を並べる。
4. **鍵の名前**（決め済み）: `areka.blendspace`・値は `srgb`／`linear`。
5. **研究の残り（WARP と実機で最初に測る）**: R1 新しい DC の既定の精度と `PushLayer` の層の途中の精度（`prepare_dc` を掛けたうえで場面 B を層の中で作って確かめる）。R2 ガンマを外した列を変換の下で描いたとき、補間が線形の値の上で起きるか。R3 f16 の的での文字のぼかし。R4 白の効果の性質の組が倍率 `white_scale` を出すか。R5 f16 の `CPU_READ` の写し先。R6 効果を WUC の DC で作って描けるか。R7 DWM が f16 の描画面を scRGB として読み、SDR の画面で今と 1 段以内か（実 GPU のテストで）。R8 滑り棒を動かしたときに届く通知（実機の HDR の画面）。どれも、測りの結果で変わるのはこの設計の中の手段だけで、要件の働きは変わらない。タスクではこれらの測りを最初の段に置き、測りの結果を research.md に書いてから、それに頼る部品を作る。
