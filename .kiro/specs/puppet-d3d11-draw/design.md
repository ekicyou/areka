# Design Document: puppet-d3d11-draw

## Overview

**Purpose**: この spec は、`nicxlive` が渡す 1 フレームの命令を D3D11 で 1 枚のテクスチャへ描き、その絵を wintf の描画の木の 1 つの節に載せる。新しいクレート `areka-puppet-draw` を 1 つ作り、`nicxlive-sys` と `nicxlive` に読み口を 1 つ足す。wintf は変えない。

**Users**: 下流の `puppet-shell`・`puppet-blend-full`・`puppet-hit-id` を回すセッションが使う。この spec の間の使い手は、テストと確かめ用のプログラムである。

**Impact**: リポジトリに初めて D3D11 の描画の呼び出しと HLSL が入る。areka の実行ファイルはこのクレートに依存しないので、今の利用者の画面と配布物は変わらない。

この設計は Linux のコンテナで書いた。**Windows も GPU も使っていない。** Windows でしか測れない値は「Windows で測る値」の表に仮の答えと外れたときに直す所を書いた。一方、命令の意味（描き先の上下・マスクの補正の式・属するかの見分け）は、固定したコミット `b406be4` の nicxlive を Linux でビルドし、自作のソフトウェアの描き手で Midori・Aka・Arch-chan と自作のモデルを描いて確かめた。確かめ方と数字は `research.md` 9 節に在る。

`nicxlive-rs` は承認済みだが未実装である。この設計の `nicxlive` の名前は `nicxlive-rs/design.md` から取った。着地した後に、名前と形を突き合わせてから実装を始める。

### Goals

- 命令 7 種・ブレンド 4 種・ステンシルのマスク・DynamicComposite（入れ子を含む）を描く。
- 合成の外のパーツをマスクの元にする区間を正しい位置で切る。補正は 1 ファイルにまとめる。
- できあがった絵を `VisualDrawContent` の中身にする。`u8` と `f16` の両方で、画像の節と同じ色に出す。
- 小さい命令の列のテストを、nicxlive を動かさずに WARP で回す。
- 装置を失った後と、描画が途中で止まった後に、呼び手が Renderer を作り直せば元の絵に戻る。

### Non-Goals

- 残りのブレンド・多段・emission と bump・Mask の種類と dodge のマスク（`puppet-blend-full`）。
- シェルの読み込み・`\s[N]`・Tick の回し方・窓の大きさ（`puppet-shell`）。パーツごとの当たり（`puppet-hit-id`）。
- 頂点の変わった所だけの更新・多重サンプリング・専用のスワップチェーンや Visual・CPU での描画。
- 上流への issue の投稿と、nicxlive のソースの変更。

## Boundary Commitments

### This Spec Owns

- クレート `areka-puppet-draw`（`publish = false`）: テクスチャの表・描き手・マスクの補正・節へ載せる口・確かめ用のプログラム・参照の絵との照合。
- `nicxlive-sys` の関数 `nicx_frame_mask_source_outside` と、`nicxlive` の `ApplyMask::outside_matrix`。足すだけで、今ある口は変えない。着地した `nicxlive` に無ければ、`TextureHandle::new` と `get` も足す。
- Midori の 3 状態の値と参照の絵（`crates/areka-puppet-draw/tests/midori/`）。
- 上流への issue の下書き（`.kiro/specs/puppet-d3d11-draw/upstream-issue.md`）。
- `tech.md` と `structure.md` への追記（文面は「steering に足す文」）。

### Out of Boundary

- nicxlive の Tick・変形・命令の作り方と、`nicxlive` の今ある口の形（`nicxlive-rs`）。
- wintf の描画の木・合成・当たり判定・自動の上げ下げ・装置の作り直し（wintf。使うだけ）。
- どのパペットをいつ描くか、節をどこに置くか、パラメータの値の入れ直し（`puppet-shell`）。
- 補正の後の頂点の位置を外へ出す口（`puppet-hit-id` が要るときに足す）。

### Allowed Dependencies

- 本番: `nicxlive`・`wintf`・`bevy_ecs`・`windows-core`・`windows-numerics`・`thiserror`・`tracing` と、自分の非公開の束縛。新しい外のクレートは足さない。
- テストと例: `image`（0.25.10・`png` だけ。ワークスペースで使用中の版）・`log-capture-kit`・`dola`・`tracing-subscriber`。
- 向き: `areka-puppet-draw` → `nicxlive` と `wintf`。`wintf`・`nicxlive`・areka のほかのクレートはこのクレートに依存しない。
- クレートの中の向き: `input` ← `gpu` ← `textures` ← `mask_place` ← `painter` ← `convert`・`host`・`present` ← `view`。`nicxlive` を参照してよいのは `convert`・`host`・`view`・`error` だけで、`input`・`textures`・`gpu`・`mask_place`・`painter`・`present` は参照しない。

### Revalidation Triggers

- `PuppetView` の公開の口と `PuppetError` の種類の変更 → `puppet-shell`。
- `input.rs` の型・`shader.hlsl`・`TextureTable` の変更 → `puppet-blend-full`。
- `mask_place.rs` の式と `outside_matrix` の意味の変更 → `puppet-hit-id`。
- 固定した nicxlive のコミットの引き上げ → 補正のテスト（`upstream_mask_test`）と照合を回し直す。
- wintf の `VisualDrawContent`・`degamma_image`・`GraphicsCore` の公開の口の変更 → この spec の `present.rs` と `view.rs`。

## Architecture

### Existing Architecture Analysis

- 節の中身 `VisualDrawContent` は、局所の外接矩形と閉じた D2D の命令の列を持つ公開の型である（`crates/wintf/src/ecs/graphics/visual/draw_content.rs:37`）。中身の変化の印が立つと節の版が上がり、その範囲が描き直される（同じフォルダの `world_visual.rs:375-380`・`:451-453`）。
- `GraphicsCore` は D3D11 の装置・D2D の工場と装置と DC を公開の口で出す（`crates/wintf/src/ecs/graphics/core.rs`）。工場は `MULTI_THREADED`、装置は `BGRA_SUPPORT` で、機能の水準は指定していない。
- 装置が失われると、wintf はすべての `VisualDrawContent` を外す（`systems/window_pos.rs:127-172`）。
- 束縛はクレートごとに非公開で、`crates/tool-bindings/src/<package>.txt` から作る。クレートをまたぐ COM は `wintf::com::shared` の包む型で渡す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph PuppetDraw[areka-puppet-draw]
        View[view PuppetView]
        Host[host D3dHost]
        Convert[convert]
        Present[present]
        Painter[painter]
        MaskPlace[mask_place]
        Gpu[gpu]
        Textures[textures TextureTable]
        Input[input]
    end
    subgraph Upstream[nicxlive と nicxlive-sys]
        Safe[Renderer と Frame]
        Reader[outside_matrix]
        Shim[nicx_frame_mask_source_outside]
    end
    subgraph Wintf[wintf 変更なし]
        Core[GraphicsCore]
        Node[VisualDrawContent]
        Degamma[degamma_image]
    end
    Caller[呼び手] --> View
    View --> Safe
    View --> Present
    View --> Convert
    Host --> Textures
    Safe --> Host
    Convert --> Safe
    Convert --> Reader
    Reader --> Shim
    Convert --> Painter
    Painter --> MaskPlace
    Painter --> Gpu
    Painter --> Textures
    Painter --> Input
    Present --> Textures
    Present --> Node
    Present --> Degamma
    View --> Core
```

- **形**: 1 本道の変換（命令の列 → 自前の入力の型 → D3D11 の呼び出し → 節の中身）。
- **境目**: 描く部分は nicxlive の型を知らない。テストは `input.rs` の型で命令の列を直に組む。
- **クレートは 1 つ**: 描き手とホストを 2 つに分けると、描き手のテストに C++ のビルドが要らなくなる。しかし全体テストは `nicxlive` をどのみちビルドし、2 つ目の使い手も居ないので、分けない。

### 設計で決めたこと（`research.md` 7.2 の 11 項目）

| # | 項目 | 決めたこと | 理由 |
|---|---|---|---|
| 1 | 進め方とクレート | 案 B。wintf は変えず、`areka-puppet-draw` を 1 つ作る | wintf の公開の口だけで足りる |
| 2 | 入力の型 | F1。`input.rs` に借用の型を置き、`convert.rs` の 1 か所で写す | `nicxlive` の API が変わっても直す所が 1 つで済む |
| 3 | HLSL の組み方 | H1。`shader.hlsl` を `include_str!` で埋め込み、プロセスで 1 回 `D3DCompile` する | シェーダーは 3 つだけで、道具も生成物も増えない。H3 は組む道具と食い違いの検査が要る。`d3dcompiler_47.dll` は Windows 10 と 11 に入っている |
| 4 | 即時の文脈の守り方 | S2。`SwapDeviceContextState` で描き手だけの状態へ入れ替え、終わりに `ClearState` してから戻す。全体を `ID2D1Multithread` の `Enter`／`Leave` で囲む。戻す処理は 1 つの `Drop` の番人（`ContextGuard`）が行う | D2D の状態を読み書きしない。途中で戻っても元の状態に戻る |
| 5 | 描く時点 | 呼び手が `Update` の係で呼ぶ。描いた中身を `PreRenderSurface` が拾う | wintf のスケジュールに係を足さない |
| 6 | メインの描き先 | nicxlive が作らせる `render_targets().render` を使う。予備は作らない | 失敗しうる処理（バッファの確保と `Map`）を全部、描き先を消す前に済ませるので、失敗しても前の絵が残る |
| 7 | 頂点の流し込み | 共有バッファ 3 本を毎フレーム丸ごと上げ、x と y を別の入力スロット（`R32_FLOAT` × 6）で読む。インデックスは描く命令の分だけを 1 本に詰める | 共有バッファを詰め直さずに済む（WebGL の参照のホストと同じ） |
| 8 | 倍率 | 命令の列の描く矩形を `幅 / 倍率`・`高さ / 倍率` の DIP にする | 節に変形を足さない。wintf の根の倍率と打ち消し合い、1 画素が 1 物理ピクセルになる |
| 9 | 機能の水準 | 読み込みの始めに 10_0 以上を確かめ、低ければ `PuppetError::FeatureLevel` を返す | シェーダーモデル 4.0 が要る |
| 10 | 照合の道具 | `surface-compare` に足さず、テストの中に比べる関数を 1 つ書く | 「差が 8 以下の割合」を使うのはこのテストだけである |
| 11 | 上流の直しを知らせるテスト | Midori の実際の命令で、上流の行列と補正の行列の差を数で確かめる（`upstream_mask_test`） | 直れば差が 0 になり、赤になる |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 描画 | Direct3D 11（機能の水準 10_0 以上） | パペットを描く | `GraphicsCore` の装置を使う。`ID3D11Device1` と `ID3D11DeviceContext1` は Windows 8 以降に在る |
| シェーダー | HLSL・シェーダーモデル 4.0（`vs_4_0`・`ps_4_0`） | 頂点 1 つ・画素 2 つ | 実行時に組む |
| 合成 | Direct2D 1.1・wintf | テクスチャを節に載せる | `CreateBitmapFromDxgiSurface` と `DrawBitmap` |
| 上流 | `nicxlive`・`nicxlive-sys` | 命令の列とテクスチャの求め | `nicxlive-rs` の着地が前提 |
| 束縛 | `windows-bindgen`（`tool-bindings`） | 非公開の `bindings.rs` | 指示書 2 枚を足す |

### Windows で測る値（タスクの先頭で測る）

| # | 測ること | 仮の答え | 外れたときに直す所 |
|---|---|---|---|
| W1 | 閉じた命令の列を 1 つだけ作り、下のテクスチャを描き直して中身の印だけを立てたとき、木の答えが新しい絵になるか。`u8` と `f16`（`degamma_image` を通す）の両方を、先に WARP、次に実の GPU で見る | なる（D2D の文書は、命令の列がビットマップを参照で持つと書く） | 「命令の列の使い回しが成り立たないとき」の節 |
| W2 | パペットを描く前と後で、同じ窓の文字と画像の画素が 1 バイトも変わらないか | 変わらない | `gpu.rs` の番人。`Enter` の前に D2D の DC の `Flush` を足す |
| W3 | `B8G8R8A8_UNORM` の描き先と `D24_UNORM_S8_UINT` の組、`R8_UNORM` と `R8G8B8A8_UNORM` の `GenerateMips` が、WARP と実の GPU で動くか | 動く | `textures.rs` の形式の表。1 チャネルを 4 チャネルへ広げる |
| W4 | 倍率 1.25・1.5・1.75・2.0 で、不透明な画素がメインの描き先と ±1 で合うか | 合う | `present.rs` の補間を `NEAREST_NEIGHBOR` にする |
| W5 | 3 つのシェーダーを組む時間 | 1 回 100 ms 以下 | 1 秒を超えるなら H3（組んだバイト列をコミットする）へ替える。変わるのは `gpu.rs` と道具 1 つ |
| W6 | `aarch64-pc-windows-msvc` のリンク | 通る | `Cargo.toml` か束縛の指示書 |
| W7 | 参照の絵との差（要件 13.2 の仮の値） | 差 8 以下が 99% 以上 | `src/model_tests/midori_reference_test.rs` の定数。直した理由を `research.md` に書く |

W1 が WARP で赤なら、代わりの形へ切り替えてから先へ進む。代わりの形も赤なら、止めて開発者へ報告する（骨組みが変わるため）。

## File Structure Plan

### Directory Structure

```
crates/areka-puppet-draw/
├── Cargo.toml                 # publish = false # areka 本体の部品
├── src/
│   ├── lib.rs                 # クレートの文書・mod・公開の出し直し
│   ├── bindings.rs            # 生成物（指示書 areka-puppet-draw.txt）
│   ├── error.rs               # PuppetError
│   ├── input.rs               # 描き手の入力の型（nicxlive に依らない）
│   ├── textures.rs            # TextureTable: 作成・更新・解放・形式・ミップ
│   ├── shader.hlsl            # 頂点 1 つ・画素 2 つ
│   ├── gpu.rs                 # シェーダー・固定の状態・バッファ・文脈の番人
│   ├── mask_place.rs          # マスクの補正（上流が直ったらこのファイルを消す）
│   ├── painter.rs             # 命令の列をたどって描く・代わりの描き方の記録
│   ├── convert.rs             # nicxlive の Frame → input の型
│   ├── host.rs                # TextureHost の実装（TextureTable へ渡すだけ）
│   ├── present.rs             # テクスチャ → VisualDrawContent
│   ├── view.rs                # PuppetView（公開の口）
│   ├── test_support.rs        # cfg(test): WARP の装置・見本のテクスチャ・読み戻し
│   ├── textures_tests.rs
│   ├── painter_tests.rs       # 頂点・UV・ブレンド・代わりの描き方
│   ├── painter_mask_tests.rs  # マスクと合成・入れ子・対の合わない命令
│   ├── mask_place_tests.rs    # 補正の式（GPU なし）
│   ├── present_tests.rs       # 節・u8 と f16・倍率・使い回し・D2D との共存
│   └── model_tests/           # モデルを読むテスト（cfg(test)・非公開の型に触るので src の中に置く）
│       ├── mod.rs             # 直列の錠・モデルの置き場・実の GPU・画面の外での読み戻し・画素の比べ
│       ├── midori_reference_test.rs  # 3 状態の照合・記録が 0 件
│       ├── other_models_test.rs      # Aka の 5 フレーム・Aka と Arch-chan の既定
│       ├── small_models_test.rs      # 自作の小さい INX: 入れ子・合成の子・合成の四角形をマスクの元にする形
│       ├── lifecycle_test.rs         # 2 体・大きさの変更・大きさ 0・装置の失い・後始末
│       ├── upstream_mask_test.rs     # 補正を外す時期を赤で知らせる
│       └── measure_tests.rs          # #[ignore] の計測（CPU と GPU の時間・テクスチャの量）
├── tests/
│   ├── midori/
│   │   ├── README.md          # クレジット（CC BY 4.0）・作り方・置き換え方
│   │   ├── states.rs          # 3 状態のパラメータ・大きさ・拡大率・Tick の回数と経過秒
│   │   └── default.png・eyes-closed.png・pose.png
│   └── support/bindings.rs    # 生成物（指示書 areka-puppet-draw.dev.txt）。例が使う窓の様式の定数
└── examples/
    └── puppet-window.rs       # 確かめ用のプログラム

crates/nicxlive/tests/
├── mask_source.rs             # 新しい読み口のテスト（別の実行ファイル・1 つの錠で直列）
└── support/small_inx.rs       # 小さい INX の組み立て（クレートの型に依らない。areka-puppet-draw のテストも #[path] で読む）

.kiro/specs/puppet-d3d11-draw/
└── upstream-issue.md          # 上流への issue の下書き（英語・投稿しない）
```

手で書く `.rs` はどれも 600 行以下に収める見込みで、1,000 行の見張りに掛からない。生成物は見張りが測らない。

### Modified Files

- `crates/nicxlive-sys/shim/nicx_shim.h`・`nicx_shim.cpp` — 関数 `nicx_frame_mask_source_outside` を 1 つ足す。
- `crates/nicxlive-sys/src/raw.rs` — `tools/nicxlive-bindings.ps1` で作り直す（手で直さない）。
- `crates/nicxlive/src/renderer.rs` — `with_commands` で `Frame` を作るときに読み口を呼び、答えを控える。
- `crates/nicxlive/src/frame.rs` — `ApplyMask::outside_matrix` を足し、`OwnedFrame` の写しに答えを含める。
- `crates/nicxlive/src/host.rs` — `TextureHandle` を作る口が着地した `nicxlive` に無い場合だけ、`new` と `get` を足す。
- `crates/tool-bindings/src/areka-puppet-draw.txt`・`areka-puppet-draw.dev.txt` — 新しい指示書。
- `crates/tool-bindings/src/main.rs` — `INSTRUCTIONS` に 2 つを足す。
- `Cargo.lock` — `areka-puppet-draw` の 1 件が加わる。外のクレートは増えないので、`THIRD-PARTY-NOTICES.md` は変わらない見込みである。
- `.kiro/steering/tech.md`・`.kiro/steering/structure.md` — 「steering に足す文」のとおり。

根の `Cargo.toml` は `members = ["crates/*"]` なので変えない。`nicxlive` は `path` で引く。

## System Flows

### 1 フレーム

```mermaid
sequenceDiagram
    participant C as 呼び手
    participant V as PuppetView
    participant N as nicxlive Renderer
    participant H as D3dHost
    participant P as Painter
    participant W as World の節
    C->>V: advance(core, 大きさ, 経過秒)
    V->>V: 装置が読み込みのときと同じかを見る
    V->>N: begin_frame と tick
    N->>H: 描き先の作り直し（大きさが変わったとき）
    V->>N: with_commands
    N->>H: 合成の描き先の作成と解放
    N->>P: convert した FrameInput
    P->>P: 文脈の番人を取り バッファを上げる（失敗はここで返る）
    P->>P: 描いて 状態を戻す
    N-->>V: Flush の後に結果
    C->>V: show(world, 節, 倍率, 色空間)
    V->>W: 中身を置くか 変化の印だけを立てる
```

- `with_commands` の中の失敗は、描き手の戻り値として窓の外へ運ぶ。窓は必ず閉じるので、借用は外へ出ない。
- `advance` は画面に出すかどうかを知らない。呼び手が窓を隠している間も `advance` を呼べば、合成の描き先は最新のまま保たれる。

### PuppetView の状態

```mermaid
stateDiagram-v2
    [*] --> Live: load
    Live --> Live: advance が成功
    Live --> Dead: 装置の失いか 装置の入れ替わり
    Live --> Dead: nicxlive かホストの失敗
    Live --> Dead: 命令を受け取った後の描画の失敗
    Dead --> Dead: advance は NeedsReload（装置が無い間は NoDevice）を返す
    Dead --> [*]: 呼び手が捨てて load し直す
```

- `Dead` に移るとき、`Renderer`・テクスチャの表・描き手を手放し、理由を 1 回だけ記録に残す。`Dead` の間は記録を増やさない。
- 節の中身は `Dead` になっても外さない。中身が持つビットマップがテクスチャの参照を持つので、前に描けた絵が残る。装置を失ったときは wintf が中身を外す。

### マスクの区間の状態（描き先ごとに 1 つ）

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> Collecting: BeginMask でステンシルを消す
    Collecting --> Collecting: ApplyMask
    Collecting --> Inside: BeginMaskContent
    Inside --> Off: EndMask
```

`Collecting` と `Inside` は、区間の扱い（`Stencil`・`Unmasked`・`Skip`）を 1 つ持つ。描けない種類の相手が来れば `Unmasked`、補正の行列を作れなければ `Skip` に変わり、`Skip` が `Unmasked` より優先する。図に無い命令（`Off` での `BeginMaskContent` など）は記録を残して飛ばす。BeginDynamicComposite は今の状態を積み、新しい描き先を `Off` で始める。EndDynamicComposite は積んだ状態へ戻す。

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| MaskScopeReader | nicxlive-sys・nicxlive | マスクの元の行列が今の描き先に合わないとき、メインでの行列を返す | 6.2, 6.3, 6.8, 6.9, 6.10 | 上流のノード (P0) | Service |
| Input（`input.rs`） | 描き手 | 命令の列の自前の型 | 13.7, 11.5 | なし | Service |
| TextureTable（`textures.rs`） | GPU | テクスチャの作成・更新・解放 | 7.1〜7.5, 7.7, 7.8, 2.8, 8.1 | D3D11 (P0) | Service, State |
| Gpu（`gpu.rs`・`shader.hlsl`） | GPU | シェーダー・状態・バッファ・文脈の番人 | 2.1〜2.4, 2.7, 3.1〜3.4, 11.2 | D3D11・D3DCompile (P0) | Service |
| MaskPlace（`mask_place.rs`） | 描き手 | 補正の行列 | 6.1, 6.4, 6.6 | Input (P0) | Service |
| Painter（`painter.rs`） | 描き手 | 命令をたどって描く | 2.5, 2.6, 3.5, 4.x, 5.1〜5.5, 6.3, 9.x | Gpu・TextureTable・MaskPlace (P0) | Service, State |
| Convert（`convert.rs`）・Host（`host.rs`） | つなぎ | nicxlive の型との写し | 7.1〜7.5, 9.3 | nicxlive (P0) | Service |
| Present（`present.rs`） | wintf との境目 | 節の中身を作る | 1.1〜1.7, 8.2〜8.4, 8.6, 10.1, 10.2 | wintf (P0) | Service |
| PuppetView（`view.rs`・`error.rs`） | 公開の口 | 1 体の寿命と 1 フレームの手順 | 5.7, 5.8, 10.3, 12.x | 上の全部 | Service, State |
| Verification（`tests/`・例・計測） | 確かめ | 照合・計測・目で見る確かめ | 13.x, 11.7, 15.6 | `nicxlive-rs` のモデルの置き場 (P0) | — |

### nicxlive-sys・nicxlive

#### MaskScopeReader

| Field | Detail |
|---|---|
| Intent | ApplyMask のマスクの元の行列が今の描き先に合わないとき、メインの描き先での行列を返す |
| Requirements | 6.2, 6.3, 6.8, 6.9, 6.10 |

**真偽だけでなく行列を返す理由**: 合成の中で出てくる上流の行列は、マスクの元がどの合成の子かによって意味が変わる（合成用のカメラ・外側の合成の専用の行列・通常の行列の 3 通り）。真偽だけでは、入れ子の合成で外側の子をマスクの元にした区間を正しく置けない。属さないときに「メインへ描くならこの行列」を 1 つ渡せば、描き手は場合分けをせずに済む。

##### Service Interface（shim）

```c
/* 直前の nicx_frame_emit の command_index 番目の命令が ApplyMask で、次のどちらかのとき、
   *out_outside に 1 を入れる。
     - 合成を描いている間で、マスクの元の Part がその合成に属さない
     - メインを描いている間で、マスクの元の Part が合成の子である（ignorePuppet が真）
   あわせて、その Part をメインの描き先へ置く行列（renderMatrix × modelMatrix・行ごとに 4 つ）を out_matrix に書く。
   それ以外の命令と場合は *out_outside に 0 を入れ、out_matrix に触らない。 */
NicxResult nicx_frame_mask_source_outside(NicxRenderer* renderer, size_t command_index,
                                          uint32_t* out_outside, float* out_matrix);
```

- Preconditions: 直前の nicxlive の呼び出しが、同じ Renderer の `nicx_frame_emit` か読み取りの関数である。`out_matrix` は `float` 16 個ぶんの場所を指す。
- 範囲の外の添え字と NULL は `NICX_INVALID_ARGUMENT`、例外は `NICX_EXCEPTION` を返す（shim の今の決まりと同じ）。

##### Service Interface（安全な API）

```rust
impl<'a> ApplyMask<'a> {
    /// マスクの元の行列が今の描き先に合わないとき、その元をメインの描き先へ置く行列
    /// （`render_matrix × model_matrix`・行ごとに 4 つ）を返す。
    ///
    /// 合わないのは、今の合成に属さないときと、メインの描き先で合成の子を元にするときである。
    /// 合うときと、相手が `Mask` のときは `None`。
    pub fn outside_matrix(&self) -> Option<&'a [f32; 16]>;
}
```

`ApplyMask` の欄は増やさない（`Part { dodge, part }` の形で受けているコードが壊れるため）。答えは `DrawPart` の非公開の欄に持つ。

**shim の見分け方**（`b406be4` のコードを読み、Linux で動かして確かめた）:

1. `backend->queue` を先頭から `command_index` までたどり、BeginDynamicComposite で `dynamicPass.surface` を積み、EndDynamicComposite で降ろす。積んだ物が無ければメインである。このとき、ノードの `ignorePuppet` が偽なら 0 を返し、真なら 4 へ進む。
2. ApplyMask の `partPacket.node` からノードを取り、`parentPtr()` で親をたどって、最初の `Projectable` を探す。
3. その `Projectable` の `offscreenSurface` が 1 の一番上と同じで、`subParts` にそのノードが在れば「属する」とする。上流が専用の行列を置くのは `subParts` の子だけである（`core/nodes/projectable.cpp:695-725`・`composite.cpp:559-580`）。無効な節の下に在って `subParts` に入らない子は「属さない」になる。
4. 属さないか、メインで合成の子を元にしていれば、Renderer の描き先と viewport を入れ直し（`nicx_frame_emit` と同じ手当て）、`makePartDrawPacket(part, true)` をもう 1 度呼んで行列を作る。取り出しが済んだ時点では、合成用のカメラと viewport は戻っており（`core/render/command_emitter.cpp` の `endDynamicComposite`）、子の専用の行列も消えている（`projectable.cpp` の `popDynamicComposite` に渡す関数）。だから、この行列は「メインへ描くとき」の値になる。
5. ノードの `ignorePuppet` が真のときは、`renderMatrix` の代わりに `カメラの行列 × パペットの行列` を使う。`njgLoadPuppet` は合成の子の全部にこの印を立てるので、使わないとパペットの拡大率と移動が落ちる。

使う上流の名前が増える（すべて公開のヘッダーに在る）: `Projectable::offscreenSurface`・`Projectable::subParts`・`Node::parentPtr`・`render::makePartDrawPacket`・`inGetCamera`・`Puppet::transform`・`Part::ignorePuppet`。`nicx_shim.cpp` の `#include` に `nodes/projectable.hpp` と `render/commands.hpp` を足す。上流のソースは変えない。

**`nicxlive-rs` の受け入れのテストが書き換えなしで緑のままである理由**:

| 見張り | 影響 |
|---|---|
| `layout_test` と shim の `static_assert`（9 つの構造体の大きさと位置） | 構造体を足さず、欄も変えないので同じ値のまま。`NICX_SHIM_ABI_VERSION` は構造体の配置を変えたときに上げる番号なので、上げない |
| `lib.rs` のヘッダーの指紋（コンパイル時） | ヘッダーを直すと必ず赤になる。`tools/nicxlive-bindings.ps1` で `raw.rs` を作り直すと緑に戻る |
| `tools/nicxlive-bindings.ps1 -Check`（CI の Linux のジョブ） | 作り直した `raw.rs` をコミットするので差が出ない。関数 1 つの宣言なので 1,000 行の上限にも余りがある |
| 口の一覧 | 関数の数を固定するテストや書き出しの一覧は、`nicxlive-rs` の設計とタスクに無い。静的ライブラリなので `.def` も無い |
| `nicxlive` の `tests/puppet/` | 今ある読み口の形と値を変えない。新しいテストは別の実行ファイル `tests/mask_source.rs` に置き、`tests/puppet.rs` に触らない |
| `source_list_test`・同梱の照合・`manifest_test` | 上流のソースと依存を変えないので影響しない |

**新しいテスト**（`crates/nicxlive/tests/mask_source.rs`）: 公開の 3 モデルには「属する」元が 1 件も無い（Midori と Aka は 12 件とも外の `Face`、Arch-chan は合成の中のマスクが 0 件）。そこで、テクスチャを持たない小さい INX をテストの中の JSON から組み立て、⑴ 属する元 → `None`、⑵ 合成の外の元 → `Some`、⑶ 入れ子の内側から見た外側の子 → `Some`、⑷ 合成と関係の無い元のメインのマスク → `None`、⑸ 合成の子を元にしたメインのマスク → 拡大率と移動の入った `Some`、⑹ 別の合成の四角形そのものを元にしたマスク（合成の中とメインの両方）→ 合成の節をただの節に替えたモデルと同じ位置になる答え、を確かめる。拡大率を 0.8 にし、⑶ の行列に拡大率が入っていることも見る。⑴〜⑷ の形のモデルが読めて 7 件の答えが合うことは、Linux で確かめた。⑸ と ⑹ は動かしていない。⑹ が成り立たなければ、止めて開発者へ報告する。

読み口のテストは行列だけを見る。描いた絵は、同じモデルに不透明な小さいテクスチャを埋め込み、`src/model_tests/small_models_test.rs` が実の GPU で描き、合成の節をただの節に替えたモデルと、縁から 1 画素以上離れた画素で比べる（±1）。

**Implementation Notes**

- 前提: `nicxlive-rs` の着地。着地で `with_commands` の作りや `ApplyMask` の形が変わっていれば、置き場をそれに合わせる。変えてはならないのは「属するかを上流のノードから決める」ことと、上の表の見張りである。
- `nicxlive-sys` を触るので、PR で的のビルドの CI（7 つのジョブ）が走る。緑にしてからマージする。

### areka-puppet-draw

#### Input

| Field | Detail |
|---|---|
| Intent | 描き手が受け取る 1 フレームを、nicxlive に依らない借用で表す |
| Requirements | 11.5, 13.7 |

```rust
/// テクスチャの表の鍵。0 は使わない。1 度使った値は使い回さない。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct TextureKey(pub usize);

/// 共有バッファの中の x の列と y の列の先頭（f32 の個数）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lanes { pub x: u32, pub y: u32 }

#[derive(Clone, Copy, Debug)]
pub(crate) struct Part<'a> {
    /// renderMatrix × modelMatrix（行ごとに 4 つ）
    pub mvp: [f32; 16],
    pub origin: [f32; 2],
    pub vertices: Lanes,
    pub uvs: Lanes,
    pub deforms: Lanes,
    pub vertex_count: u32,
    pub indices: &'a [u16],
    pub textures: [Option<TextureKey>; 3],
    pub tint: [f32; 3],
    pub screen_tint: [f32; 3],
    pub opacity: f32,
    pub mask_threshold: f32,
    pub blend: i32,
    pub multistage: bool,
    pub renderable: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Cmd<'a> {
    Draw(Part<'a>),
    BeginComposite { target: TextureKey, stencil: Option<TextureKey> },
    EndComposite,
    BeginMask { uses_stencil: bool },
    ApplyMask { part: Part<'a>, dodge: bool, outside: Option<[f32; 16]> },
    /// Mask の種類の相手（この spec では描けない）
    ApplyShape { dodge: bool },
    BeginContent,
    EndMask,
}

pub(crate) struct FrameInput<'a> {
    pub target: TextureKey,
    pub vertices: &'a [f32],
    pub uvs: &'a [f32],
    pub deforms: &'a [f32],
    pub commands: &'a [Cmd<'a>],
}
```

`convert.rs` は `Frame` から `Vec<Cmd>` を組む（窓の中だけで生きる）。`Lanes` は `BufferRange` の `offset` と `stride + offset` から作る。描き先のハンドルが `None` の合成は `TextureKey(0)` で渡す。描き手はこれを表に無い鍵として扱い、対の End まで描かない。

#### TextureTable

| Field | Detail |
|---|---|
| Intent | ハンドルと GPU の資源の対応を持つ |
| Requirements | 2.8, 7.1, 7.2, 7.3, 7.4, 7.5, 7.7, 7.8, 8.1 |

| 用途 | 形式 | 結び方 | ミップ |
|---|---|---|---|
| モデルの絵・4 チャネルか 3 チャネル | `R8G8B8A8_UNORM`（3 チャネルは α=255 を足す） | 読み元＋描き先（`GenerateMips` に要る） | 全段 |
| モデルの絵・1 チャネル | `R8_UNORM`（D3D11 が緑と青を 0、α を 1 で補う） | 同上 | 全段 |
| 描き先（メインと合成） | `B8G8R8A8_UNORM` | 読み元＋描き先 | 1 段 |
| ステンシル | `D24_UNORM_S8_UINT` | 深度とステンシル | 1 段 |

```rust
impl TextureTable {
    pub fn new(context: GpuContext) -> Self;
    pub fn create(&mut self, width: u32, height: u32, channels: u32, render_target: bool, stencil: bool)
        -> windows_core::Result<TextureKey>;
    pub fn update(&mut self, key: TextureKey, pixels: &[u8]) -> windows_core::Result<()>;
    pub fn release(&mut self, key: TextureKey);
    pub fn get(&self, key: TextureKey) -> Option<&Texture>;
    pub fn len(&self) -> usize;
    pub fn bytes(&self) -> u64;
}
```

- モデルの絵は、`MipLevels = 0`（全段）と `D3D11_RESOURCE_MISC_GENERATE_MIPS` を付けて作る。中身は α 掛け済みなので（Midori の絵を抜き取って確かめた）、縮めても縁に色がにじまない。
- 描き先の形式を BGRA にするのは、D2D のビットマップと入れ物の形式に合わせるためである。シェーダーから見た成分の並びはどちらの形式でも同じなので、描く側に影響しない。描き先への更新が来たら、赤と青を入れ替えて書く。
- 更新は渡されたバイト列の長さが `幅 × 高さ × チャネル` と同じことを確かめてから書く。書いた後、モデルの絵だけ `GenerateMips` を呼ぶ。`_SRGB` の形式は使わない。
- ステンシルへの更新は何もせずに成功を返す。1・3・4 でないチャネルの数は誤りにする。
- ミップはいつも作る。使わない設定は、サンプラーの `MaxLOD` を 0 にして効かせる。

`host.rs` の `D3dHost { textures: TextureTable }` が `TextureHost` を実装し、失敗を「大きさ・チャネルの数・HRESULT」を含む文の `HostError` にして `warn!` を 1 回残す。

#### Gpu

| Field | Detail |
|---|---|
| Intent | シェーダー・固定の状態・フレームごとのバッファと、即時の文脈の出入り |
| Requirements | 2.1, 2.2, 2.3, 2.4, 2.7, 2.9, 3.1, 3.2, 3.3, 3.4, 11.1, 11.2, 11.6 |

シェーダーの中身（`shader.hlsl`）:

```hlsl
cbuffer Draw : register(b0) {
    float4 row0;            // mvp の 1 行目の (x, y, 平行移動, 0)
    float4 row1;            // mvp の 2 行目。合成の描き先では符号を反転して渡す
    float2 origin; float opacity; float threshold;
    float3 tint; float pad0;
    float3 screen_tint; float pad1;
};
Texture2D albedo : register(t0);
SamplerState linear_clamp : register(s0);

struct V { float4 pos : SV_Position; float2 uv : TEXCOORD0; };

V vs_part(float vx : VX, float vy : VY, float ux : UX, float uy : UY, float dx : DX, float dy : DY) {
    float3 p = float3(vx + dx - origin.x, vy + dy - origin.y, 1);
    V o;
    o.pos = float4(dot(row0.xyz, p), dot(row1.xyz, p), 0, 1);
    o.uv = float2(ux, uy);
    return o;
}
float4 fetch(float2 uv) {
    float4 t = albedo.Sample(linear_clamp, uv);
    return (all(uv >= 0) && all(uv <= 1)) ? t : float4(0, 0, 0, 0);
}
float4 ps_part(V i) : SV_Target {
    float4 t = fetch(i.uv);
    float3 c = 1 - (1 - t.rgb) * (1 - screen_tint * t.a);
    return float4(c * tint, t.a) * opacity;
}
void ps_mask(V i) { clip(fetch(i.uv).a > threshold ? 1 : -1); }
```

- 行列は平行移動を含むアフィンで、4 行目は (0, 0, 0, 1) である（上流の正射影のカメラとパーツの変形から作るため）。z と w は使わない。

ブレンドの状態（色は元の係数／先の係数、演算は加算）:

| 番号 | 種類 | 色 | α |
|---|---|---|---|
| 0 とほかの全部 | Normal | `ONE` / `INV_SRC_ALPHA` | `ONE` / `INV_SRC_ALPHA` |
| 1 | Multiply | `DEST_COLOR` / `INV_SRC_ALPHA` | `DEST_ALPHA` / `INV_SRC_ALPHA` |
| 7 | LinearDodge | `ONE` / `INV_SRC_COLOR` | `ONE` / `INV_SRC_ALPHA` |
| 17 | ClipToLower | `DEST_ALPHA` / `INV_SRC_ALPHA` | `DEST_ALPHA` / `INV_SRC_ALPHA` |
| — | マスクの元 | 書き込みの印 0 | 書き込みの印 0 |

- 深度とステンシルの状態は 3 つ: 使わない・書く（いつも通し、参照の値 1 で `REPLACE`）・試す（`EQUAL` 1、書かない）。深度の試験はどれも切る。
- ラスタライザーは、裏面を捨てず、多重サンプリングとはさみの矩形を使わない。
- サンプラーは双線形（ミップの間も線形）・縁は `CLAMP`。
- バッファ: 頂点は動的なバッファ 1 本（頂点・UV・deform を続けて置く）、インデックスは動的なバッファ 1 本（`R16_UINT`）。足りなければ大きく作り直す。定数は既定のバッファ 1 つを `UpdateSubresource` で書き換える。`UpdateSubresource` は失敗を返さないので、描き始めた後に失敗する処理が無くなる。

文脈の番人:

```rust
/// 装置・即時の文脈・ID2D1Multithread・描き手の状態の組。COM の参照だけなので安く写せる。
#[derive(Clone)]
pub(crate) struct GpuContext { /* 非公開 */ }
/// 即時の文脈を描き手の状態に入れ替えている間の印。捨てると ClearState → 元の状態 → Leave の順で戻す。
/// COM の参照を自分で持ち、`Gpu` も `GpuContext` も借りない。
pub(crate) struct ContextGuard { /* 非公開 */ }
impl GpuContext {
    pub fn new(core: &GraphicsCore) -> Result<Self, PuppetError>;
    pub fn enter(&self) -> ContextGuard;
}
impl Gpu {
    pub fn new(core: &GraphicsCore, context: GpuContext, mips: bool) -> Result<Self, PuppetError>;
}
```

- `TextureTable` の更新と `Painter` の `Map` と描画は、必ず `enter` の中で即時の文脈に触る。`TextureTable` は自分の `GpuContext` の写しで入る。描いている間にテクスチャの求めは来ないので、番人は入れ子にならない。
- 状態の物は `CreateDeviceContextState` で作る。機能の水準の並びには装置の `GetFeatureLevel` の値を 1 つだけ渡し（装置の水準を上げないため）、まねる口は `ID3D11Device1` にする。

#### MaskPlace

| Field | Detail |
|---|---|
| Intent | 合成に属さないマスクの元を、今の描き先の中の正しい位置へ置く行列を作る |
| Requirements | 6.1, 6.3, 6.4, 6.6 |

**座標の決まり**: nicxlive のクリップの空間を使う。合成の描き先では、テクスチャの v=0 の行がクリップの y=-1、v=1 の行が y=+1 に当たる。よって UV からクリップの座標への写しは `n(u, v) = (2u - 1, 2v - 1)` である。D3D11 は y=+1 をテクスチャの先頭の行へ描くので、`Painter` は合成の描き先へ描くときだけ `row1` の符号を反転する。補正の計算は反転の前の座標で行う。

**式**: 今の合成を外側から順に 1, 2, …, n とし、合成 i の四角形を親の描き先へ描くときの写しを `A_i`（合成 i のクリップの座標 → 親のクリップの座標）とする。`M` は `outside_matrix` が返すメインでの行列である。

```
mask_mvp = A_n⁻¹ · … · A_2⁻¹ · A_1⁻¹ · M
```

メインの描き先では n = 0 なので、`mask_mvp = M` になる（合成の子を元にしたメインのマスク）。

`A_i⁻¹` は、合成 i の四角形の 3 頂点から求める。

1. End の後で、albedo が合成 i の描き先である最初の Draw を四角形とする（四角形自身のマスクの命令が間に入ってよい）。
2. 四角形の頂点から、`u + v` が最小の a、`u - v` が最大の b、`v - u` が最大の c を選ぶ。4 隅の四角形では (0,0)・(1,0)・(0,1) になる。
3. 頂点の親のクリップの座標を `p = mvp · (頂点 + deform - origin)` で求める。
4. `E = [p_b - p_a, p_c - p_a]`、`N = [n_b - n_a, n_c - n_a]`（どちらも 2×2）として、`A_i⁻¹(x) = n_a + N · E⁻¹ · (x - p_a)`。

**作れない場合**: 四角形が無い、`|det E| × 親の描き先の幅 × 高さ / 4` が 0.001 画素²未満、`|det N|` が 1e-6 未満、値が有限でない、のどれかなら `None` を返す。`Painter` はその区間の中身を描かない。

```rust
/// 命令の列を先に 1 回たどり、BeginComposite の添え字ごとに四角形の添え字を控える。
pub(crate) fn find_quads(commands: &[Cmd<'_>]) -> Vec<Option<usize>>;
/// 四角形から、親のクリップの座標 → 合成のクリップの座標のアフィン（行ごとに 3 つ・2 行）を作る。
pub(crate) fn into_composite(input: &FrameInput<'_>, quad: &Part<'_>, parent_size: (u32, u32)) -> Option<[f32; 6]>;
/// 外側から順に掛けた補正の行列。
pub(crate) fn place(outside: &[f32; 16], chain: &[Option<[f32; 6]>]) -> Option<[f32; 16]>;
```

**確かめた範囲**: `Composite` どうしの入れ子（回転と拡大を含む）と、`DynamicComposite` を含む入れ子（回転と拡大なし）で、合成を使わないモデルの絵と縁の画素を除いて同じになった（Linux のソフトウェアの描き手・目で見た範囲）。四角形が平行四辺形でないときは、3 頂点で決めたアフィンの近似になる。

**外し方**（6.6）: 上流が合成の中のずれを直したら、`mask_place.rs` とそのテストと `lib.rs` の `mod` の行を消し、`Painter` の ApplyMask の枝で、合成の中のときに `outside` を見る分岐を消す。メインの描き先のときに `outside` の行列をそのまま使う分岐（合成の子を元にする形・要件 6.3）は、上流の 2 つ目の不具合も直るまで残す。ほかの描き方は変わらない。

#### Painter

| Field | Detail |
|---|---|
| Intent | 命令の列を順にたどって描く |
| Requirements | 2.5, 2.6, 3.5, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 5.1, 5.2, 5.3, 5.4, 5.5, 6.3, 7.8, 8.5, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 9.7 |

```rust
impl Painter {
    pub fn new(mips: bool) -> Self;
    /// `Err` は描き先に触る前にだけ返る。
    pub fn paint(&mut self, gpu: &mut Gpu, textures: &TextureTable, input: &FrameInput<'_>)
        -> Result<(), PuppetError>;
}
```

手順:

1. `GpuContext::enter` を取る。描く命令とマスクの元のインデックスを 1 本に詰め、2 本のバッファを上げる。メインのステンシル（メインと同じ大きさ・描き手が持つ）を用意する。失敗はここで返す（番人が状態を戻す）。
2. 固定の状態を置き、メインの色と α を 0、ステンシルを 0 にする。
3. 命令を順にたどる。描き先の積み重ね（描き先・ステンシル・大きさ・マスクの状態・合成かどうか）を持つ。

| 命令 | すること |
|---|---|
| Draw | `renderable`・albedo・インデックスのどれかが無ければ飛ばす（記録なし）。表に無い鍵と、今の描き先を読む物は記録して飛ばす。`Inside` で `Stencil` なら試す状態、`Skip` なら飛ばす、ほかは使わない状態で描く |
| BeginComposite | 積んで描き先を替え、色・α・ステンシルを 0 にし、ビューポートを描き先の大きさにする。鍵が表に無ければ記録し、対の End まで描かない |
| EndComposite | 1 つ前へ戻す。対が無ければ記録して飛ばす |
| BeginMask | 今の描き先のステンシルを 0 にして `Collecting` へ。`uses_stencil` が偽なら `Unmasked`。描き先にステンシルが無いときも記録して `Unmasked` |
| ApplyMask | 色を書かずにステンシルへ 1 を書く。`renderable` は見ない。`outside` が在れば `place` の行列で描き、作れなければ `Skip`。`dodge` と `ApplyShape` は `Unmasked` |
| BeginContent・EndMask | 状態を進める |

- 同じパーツが続けて来ても除かない。
- 記録は `warn!` で、`(機能, 値)` の組ごとに 1 回だけ出す。組の控えは `Painter` が持つので、読み込みごとに 1 回になる。機能は `blend`（番号）・`multistage`（番号）・`emissive`・`bump`・`mask-shape`・`mask-dodge`・`mask-no-stencil`・`unbalanced`（命令の種類）・`unknown-texture`・`self-read` である。

#### Present

| Field | Detail |
|---|---|
| Intent | メインの描き先を節の中身にする |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.7, 8.2, 8.3, 8.4, 8.6, 10.1, 10.2 |

- 控えるのは「節・テクスチャの鍵・大きさ・倍率・色空間」だけで、COM の物は持たない。ビットマップと命令の列を持つのは節の `VisualDrawContent` だけなので、節が木から消えれば一緒に解放される。
- 控えが今回の値と同じで、節に中身が在れば、前の `show` の後に新しい絵を描けたときだけ、`get_mut` で変化の印を立てる。描けていなければ何もしない。違うか中身が無ければ、作り直して `insert` する。
- 命令の列は、`Gpu` が読み込みのときに `GraphicsCore` の D2D の装置から作った自分の DC で記録する。wintf の共有の DC の状態には触らない。
- 作り方: テクスチャを `IDXGISurface` へ cast し、`CreateBitmapFromDxgiSurface`（`B8G8R8A8_UNORM`・α 掛け済み・96 DPI）でビットマップにする。`幅 / 倍率`・`高さ / 倍率` の矩形へ `DrawBitmap`（線形）を 1 つ記録して閉じる。`F16` のときは、その列を `degamma_image` に通した絵を `DrawImage` で記録した列にする（`gpu_atlas.rs` の `retone` と同じ作り）。
- 外接矩形は `(0, 0, 幅 / 倍率, 高さ / 倍率)`、混ぜ方は既定（`SOURCE_OVER`）。位置・切り抜き・不透明度は、呼び手が節の wintf の部品で指定する。`DrawRangeIndependent` は付けない。

**命令の列の使い回しが成り立たないとき（W1 の代わりの形）**:

1. `present.rs` の比べる 1 行を外し、`show` のたびにビットマップと命令の列を作り直す。変わるのは `present.rs` と `present_tests.rs`（使い回しを確かめる 1 件を、作り直しを確かめる形に替える）だけである。
2. それでも前の絵が出るなら、描き先を 2 枚で交互に使う。2 枚目には nicxlive が作らせて使っていない `render_targets().composite` を使う。変わるのは `view.rs`（描き先の選び）と `present.rs` だけである。
3. 2 でも赤なら、止めて開発者へ報告する。

#### PuppetView

| Field | Detail |
|---|---|
| Intent | パペット 1 体の読み込み・1 フレーム・節への載せ・失敗の知らせ |
| Requirements | 1.6, 5.6, 5.7, 5.8, 7.5, 7.6, 7.7, 10.3, 11.1, 11.3, 11.4, 12.1, 12.2, 12.3, 12.4, 12.5, 12.6, 12.7, 15.1 |

```rust
#[derive(Clone, Copy, Debug)]
pub struct PuppetOptions {
    /// モデルの絵を縮めて描くときにミップを使う。参照の絵との照合だけが false にする。
    pub mips: bool,
}
impl Default for PuppetOptions { /* mips: true */ }

/// パペット 1 体。UI スレッドだけで使う（!Send）。bevy では NonSend の資源に置く。
pub struct PuppetView { /* 非公開 */ }

impl PuppetView {
    pub fn load(core: &GraphicsCore, model: &[u8], options: PuppetOptions) -> Result<Self, PuppetError>;
    pub fn puppet(&self) -> Option<nicxlive::PuppetRef<'_>>;
    pub fn puppet_mut(&mut self) -> Option<nicxlive::PuppetMut<'_>>;
    /// 1 フレーム進めて描く。`size` は物理ピクセル、`delta_seconds` は実際の経過秒。
    pub fn advance(&mut self, core: &GraphicsCore, size: (u32, u32), delta_seconds: f64)
        -> Result<(), PuppetError>;
    /// 最後に描けた絵を `node` の中身にする。`scale` は窓の DPI の倍率、`mode` は窓の合成の色空間。
    pub fn show(&mut self, world: &mut World, node: Entity, scale: f32, mode: ComposeMode)
        -> Result<(), PuppetError>;
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PuppetError {
    /// 描画の装置が今は無い。装置ができてから呼び直す。
    #[error("no graphics device")]
    NoDevice,
    /// 機能の水準が 10_0 より低い。
    #[error("feature level {0:#x} is below 10_0")]
    FeatureLevel(i32),
    /// Renderer の作り直しとモデルの読み直しが要る。`load` し直す。
    #[error("the puppet must be loaded again")]
    NeedsReload,
    #[error("nicxlive failed")]
    Nicxlive(#[from] nicxlive::Error),
    #[error("{step} failed")]
    Graphics { step: &'static str, #[source] source: windows_core::Error },
}
```

- `load`: 装置と機能の水準を確かめ、`Gpu`・`D3dHost`・`Renderer`（viewport は 1×1 で始め、最初の `advance` が実の大きさにする）・`Painter` を作り、`load_bytes` で読む。
- `advance` は次の順で動く。
  1. `core` に装置が無ければ、持っている資源を全部手放して `Dead` になり、`NoDevice` を返す（`Dead` になった後の呼び出しでも同じ）。
  2. `Dead` なら `NeedsReload` を返す。装置が読み込みのときと違うか、`GetDeviceRemovedReason` が失いを示せば、同じく手放して `NeedsReload` を返す。
  3. 幅か高さが 0 なら、nicxlive を呼ばずに「空」の印を立てて `Ok` を返す。
  4. `begin_frame` → `tick` → `with_commands` の中で `convert` と `paint`。失敗したら `Dead` になり、その回は失敗の中身を返す。
- 途中で止まったフレームは nicxlive の側では描けたことになっており、合成の描き先が古いまま残る。だから 4 の失敗はどれも作り直しを求める。
- `show` は `&mut World` を取るので、`PuppetView` を NonSend の資源に置いた呼び手は、`World::remove_non_send` で取り出し、呼んだ後に `insert_non_send` で戻す。例もこの形で書く。
- `show` に渡す節を替えたとき、前の節の中身を外すのは呼び手である。`PuppetView` は渡された節にだけ触る。
- `show`: 「空」なら節の中身を外す。`Dead` なら節に触らず `NeedsReload` を返す。中身を作れない失敗は、続く間は 1 回だけ記録し、前の中身を残す。
- 機能の水準が足りない記録は、プロセスで 1 回だけ残す（`std::sync::Once`）。
- `PuppetView` を捨てると `Renderer` が後始末され、テクスチャの表が空になる。表が空でなければ `debug_assert!` で知らせる。
- 2 体は `PuppetView` を 2 つ作る。どちらも同じ装置を使い、状態の物・バッファ・表を別に持つ。
- ほかの節への影響: `PuppetView` は渡された節の `VisualDrawContent` だけを書くので、描けなくてもほかの節は変わらない。

### 確かめ

#### 参照の絵との照合

- `tests/midori/states.rs` が 3 状態（`default`・`eyes-closed`・`pose`）の値を 1 つの表に持つ: パラメータの名前と値・大きさ・拡大率・平行移動・Tick の回数・1 回の経過秒・PNG の名前。
- 描き方: 実の GPU の `GraphicsCore::new()`、`mips: false`、使い捨ての World の節へ `show`（倍率 1・`U8`）し、`render_tree_offscreen` で読み戻す。窓は出さない。
- 比べ方: 参照の PNG を α 掛け済みに直し、4 チャネルの差がどれも 8 以下の画素の割合を数える。99% 未満なら赤。PNG は α を掛けていない形と仮定する（届いた絵で確かめる）。
- どの走りでも、描いた絵を `target/puppet-draw/<状態>.png` に書き出す。開発者が並べて見るのに使う。参照の絵を作り直すとき（13.10）は、開発者が認めたこの絵を `tests/midori/` へ写す。
- **足りない物**: モデルが `target/puppet-models/` に無ければ、名前と `pwsh -NoProfile -File tools/puppet-model-fetch.ps1` を示して失敗する。PNG が無ければ、名前と「開発者から受け取るか、`target/puppet-draw/` の絵を認めて写す」を示して失敗する。どちらも黙って飛ばさない。

#### 補正を外す時期の知らせ

`upstream_mask_test` は、Midori の既定の状態の 1 フレーム目を `nicxlive` から直に読む。合成の中（BeginDynamicComposite から End まで）の ApplyMask のうち `outside_matrix` が `Some` の物が 1 件以上在り、その全部で、上流の行列（`render_matrix × model_matrix`）で置いた頂点と補正した頂点のクリップの y の差の最大が 0.05 を超えることを確かめる。直った上流では差が 0 になって赤になり、失敗の文が「上流が直った。`mask_place.rs` の外し方のとおりに補正を外す」と示す。拡大率 0.15・大きさ 700×1000 では、Linux の実測で差は約 0.80 だった。

#### 確かめ用のプログラム

`examples/puppet-window.rs` は、枠の無い窓 1 つに、パペットの節と、手前に重ねた文字つきの角丸の節（バルーンに当たる物）を置く。`FrameTime` の差を丸めずに `advance` へ渡し、`TickWaker` で次の回を起こす。窓は `HitTest::surface_alpha()` でクリック透過にし、つかんで動かせる。倍率が変わったら、大きさと拡大率を掛け直して描く。引数はモデルの道・拡大率・`--f16`・`--two`（2 体を交互に描く）。装置を失ったときは、バイト列から読み直す。

```powershell
pwsh -NoProfile -File tools/real-run.ps1 -Desk "puppet-window" -- cargo run -p areka-puppet-draw --example puppet-window -- target/puppet-models/Midori.inx
```

#### 計測

`measure_tests.rs` の `#[ignore]` のテスト 1 件が、実の GPU で Midori を 600 フレーム描き、1 フレームの CPU の時間（Tick・取り出し・描画に分ける）・GPU の時間（`D3D11_QUERY_TIMESTAMP`）・`TextureTable::bytes()` を印字する。本番のコードに計測の口は足さない。結果は機械の名前と大きさとともに `research.md` に残す。

## Data Models

永続するデータは無い。GPU の資源の持ち主と寿命だけを決める。

| 資源 | 持ち主 | 消える時 |
|---|---|---|
| モデルの絵・描き先・合成のステンシル | `TextureTable`（nicxlive の求めで作る） | `release` の呼び返し。遅くとも `PuppetView` を捨てたとき |
| メインのステンシル・バッファ・状態の物 | `Painter`・`Gpu` | `PuppetView` を捨てたとき、`Dead` になったとき |
| ビットマップ・命令の列 | 節の `VisualDrawContent` | 節が消えたとき、作り直したとき、wintf が外したとき |

## Error Handling

| 起きること | 返す物 | 記録 | 画面 |
|---|---|---|---|
| 装置が無い | `NoDevice` | なし（wintf が残す） | wintf が中身を外す |
| 装置が替わった・失われた | `NeedsReload` | `info!` 1 回 | 読み直すまで空 |
| 機能の水準が低い | `FeatureLevel` | `error!` プロセスで 1 回 | 空 |
| テクスチャの作成か更新の失敗 | `Nicxlive(Error::Host)` | `warn!` 1 回（大きさと理由） | 前の絵 |
| 読めないモデル・nicxlive の失敗 | `Nicxlive` | `warn!` 1 回 | 前の絵 |
| バッファの確保か `Map` の失敗 | `Graphics` | `error!` 1 回 | 前の絵 |
| まだ描けない描き方・対の合わない命令・無いハンドル | `Ok` | `warn!` 組ごとに 1 回 | 代わりの描き方 |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces・確かめ |
|---|---|---|---|
| 1.1, 1.2 | 絵を節の中身にし、更新で出す | Painter・Present | `show`・`present_tests` |
| 1.3, 1.4 | 重なり・位置・切り抜き・不透明度 | Present（wintf の木をそのまま使う） | `present_tests` |
| 1.5 | Visual を増やさない | Present | wintf を変えず、節に中身を置くだけ |
| 1.6 | 変わらなければ描かない | PuppetView | `advance` を呼んだときだけ描く |
| 1.7 | 節が消えたら解放する | Present | 節だけがビットマップと列を持つ |
| 2.1, 2.2 | 頂点・順・深度なし・裏面 | Gpu・Painter | `vs_part`・固定の状態・`painter_tests` |
| 2.3, 2.4 | 画素の式・UV の外 | Gpu | `ps_part`・`fetch`・`painter_tests` |
| 2.5, 2.6 | 2 回描く・飛ばす条件 | Painter | Draw の行・`painter_tests` |
| 2.7 | 多重サンプリングなし | Gpu | ラスタライザーの状態 |
| 2.8, 2.9 | ミップと使わない設定 | TextureTable・Gpu | `GenerateMips`・`PuppetOptions::mips`・`textures_tests` |
| 3.1, 3.2, 3.3, 3.4 | ブレンド 4 種 | Gpu | ブレンドの表 |
| 3.5 | 合成の中の値だけを使う | Painter | 描き先の切り替え・`painter_mask_tests` |
| 3.6 | 式の値と ±1 | Verification | `painter_tests`（4 種 × 下地 3 種・WARP） |
| 4.1, 4.2, 4.3, 4.4, 4.5 | マスクの区間 | Painter・Gpu | 区間の状態・ステンシルの状態・`painter_mask_tests` |
| 4.6, 4.7, 4.8 | しきい値・描ける印・両方の描き先 | Painter | ApplyMask の行・`painter_mask_tests` |
| 5.1, 5.2, 5.5 | 切り替え・戻し・入れ子 | Painter | 描き先の積み重ね・`painter_mask_tests` |
| 5.3 | 合成の描き先の上下 | Painter・MaskPlace | 「座標の決まり」と `row1` の反転・`painter_mask_tests` |
| 5.4 | 四角形を同じ決まりで描く | Painter | Draw の行 |
| 5.6 | 合成の中身を保つ | TextureTable | `release` まで消さない |
| 5.7 | 1 フレームも飛ばさない | PuppetView | `advance` は必ず描く |
| 5.8 | 途中で止まったら知らせる | PuppetView | `Dead` と `NeedsReload` |
| 5.9 | Aka の 5 フレーム | Verification | `other_models_test`（経過秒 0） |
| 6.1, 6.4 | 置き直しと、作れない場合 | MaskPlace・Painter | 式・`Skip`・`mask_place_tests` |
| 6.2, 6.9 | 属するかの読み口 | MaskScopeReader | `outside_matrix`・`mask_source.rs` |
| 6.3 | メインは置き直さず、合成の子だけ拡大率と移動を補う | MaskScopeReader・Painter | メインでは `None`、合成の子なら `Some`・`mask_source.rs`・`small_models_test` |
| 6.5 | 髪の影が出て帯が出ない | MaskPlace | `midori_reference_test` |
| 6.6 | 補正だけを外せる | MaskPlace | 「外し方」 |
| 6.7 | 上流の直しを赤で知らせる | Verification | `upstream_mask_test` |
| 6.8 | 上流のソースを変えない | MaskScopeReader | shim だけに足す・同梱の照合 |
| 6.10 | 受け入れのテストが緑のまま | MaskScopeReader | 見張りの表 |
| 7.1, 7.2, 7.3, 7.4 | 作成・更新・チャネル・解放 | TextureTable・Host | 形式の表・`textures_tests` |
| 7.5 | 作れないとき | Host・PuppetView | `HostError`・`Dead` |
| 7.6 | 大きさの変更 | PuppetView | `begin_frame`・`lifecycle_test` |
| 7.7 | 後始末で 0 枚 | TextureTable | `len()`・`lifecycle_test` |
| 7.8 | 無いハンドル | Painter | `unknown-texture`・`painter_tests` |
| 8.1 | 値のまま混ぜる | TextureTable・Gpu | `_SRGB` を使わない |
| 8.2, 8.3, 8.4, 8.6 | 載せ方と色空間 | Present | `present_tests`（`U8` と `F16`） |
| 8.5 | 描かれない画素は 0 | Painter | 描き始めの消去 |
| 9.1, 9.2, 9.3, 9.4 | 代わりの描き方 | Painter・Convert | `painter_tests`・`painter_mask_tests` |
| 9.5, 9.6 | 記録と、合わない命令 | Painter | 組の控え・区間の状態 |
| 9.7 | Midori は記録 0 件 | Verification | `midori_reference_test`（`log-capture-kit`） |
| 10.1, 10.2 | 1 画素 1 物理ピクセル・倍率の変更 | Present | 倍率の割り戻し・`present_tests`（W4） |
| 10.3 | 大きさ 0 | PuppetView | 「空」の印・`lifecycle_test` |
| 10.4, 10.5 | 当たりと読み戻し | Present（wintf の合成をそのまま使う） | 例での確かめ・`present_tests` の読み戻し |
| 10.6 | パーツの名前を渡さない | PuppetView | 公開の口に無い |
| 11.1, 11.6 | 装置を共有し GPU だけで描く | Gpu・PuppetView | `GraphicsCore` の装置 |
| 11.2 | D2D と奪い合わない | Gpu | `ContextGuard`・`present_tests`（W2） |
| 11.3, 11.4 | 2 体と 2 つの節 | PuppetView | 別の `PuppetView`・`lifecycle_test` |
| 11.5 | 借用を持ち出さない | Input・Convert | `with_commands` の中だけ |
| 11.7 | 計測の記録 | Verification | `measure_tests`・`research.md` |
| 12.1, 12.2, 12.4 | 装置の失い | PuppetView | 状態の図・`lifecycle_test` |
| 12.3 | 作り直して同じ絵 | PuppetView | `lifecycle_test` |
| 12.5, 12.6 | ほかの失敗とほかの節 | PuppetView・Painter | 描き先に触る前に失敗を返す |
| 12.7 | 機能の水準 | PuppetView・Gpu | `FeatureLevel` |
| 13.1, 13.2, 13.3 | 3 状態の照合 | Verification | `midori_reference_test`・`states.rs` |
| 13.4 | Aka と Arch-chan | Verification | `other_models_test`・開発者の目 |
| 13.5, 13.6 | モデルの置き場と足りない物 | Verification | `src/model_tests/mod.rs` |
| 13.7 | モデルの要らないテスト | Verification | `src/*_tests.rs` |
| 13.8 | クレジット | Verification | `tests/midori/README.md` |
| 13.9 | 確かめ用のプログラム | Verification | `puppet-window` |
| 13.10 | 参照の絵が無いとき | Verification | 書き出した絵を認めて写す |
| 14.1, 14.2, 14.3, 14.4, 14.5 | issue の下書き | 下書き | `upstream-issue.md` |
| 15.1, 15.2 | 今の動きを変えない | 全体 | areka は依存しない |
| 15.3 | wintf に依存を足さない | 全体 | wintf を変えない |
| 15.4 | x64 と ARM64 | 全体 | W6 |
| 15.5 | 全体テスト | 全体 | `/kiro-complete` |
| 15.6 | 窓なしのテストと WARP | Verification | WARP は `src/*_tests.rs` だけ（`src/model_tests/` は実の GPU） |
| 15.7 | steering | steering に足す文 | 下の 2 つの文 |

## Testing Strategy

### Unit Tests（`src/*_tests.rs`・WARP・モデル不要・±1）

- `painter_tests`: 4 種のブレンドを `dα` = 0・0.5・1 の下地で描き、式の値と比べる。色付け（tint・screen tint・不透明度）・UV の外・裏返った三角形・同じパーツの 2 回・飛ばす 3 条件・描けないブレンドが Normal になり記録が 1 回だけ残ること。
- `painter_mask_tests`: しきい値の前後の画素・2 つの元の合わせ・EndMask の後・合成の中のマスク・入れ子 2 段の切り替えと戻し・合成の描き先の上下（上半分だけを塗った合成が上に出る。向きが逆なら赤になる 1 件を固定する）・BeginMask の無い BeginMaskContent で前の区間のステンシルが残っていても中身が全部出ること・今の描き先を読む Draw が飛ぶこと。
- `mask_place_tests`（GPU なし）: 1 段と 2 段の補正が、手で計算した位置と 1e-5 で合う。間に四角形自身のマスクが入る列・四角形の無い列・潰れた四角形。
- `textures_tests`: 1・3・4 チャネルの読み・先頭の行が v=0・ステンシルへの更新が成功を返す・解放の後の `get` が `None`・縮めて描くとミップの設定で画素が変わる。
- `present_tests`: 同じ命令の列のままの描き直し（W1）・画像の節との重なりと切り抜きと不透明度・`F16` で同じ画素の画像の節と同じ色・4 つの倍率（W4）・パペットを描く前後で文字と画像の画素がバイトで同じ（W2）・節を消すと中身が解放されること。

### Integration Tests（`src/model_tests/`・実の GPU・窓なし）

nicxlive の実行時は 1 つのスレッドが持つので、全部のテストを 1 つの錠で直列に回す。

- `midori_reference_test`: 3 状態の照合と、警告の記録が 0 件であること。
- `other_models_test`: Aka を経過秒 0 で 5 フレーム描き、2 フレーム目で命令が減ること（`b406be4` では 210 → 146）と、絵が 1 フレーム目と ±1 で同じこと。Aka と Arch-chan の既定の状態が誤りなく描けること。
- `small_models_test`: 自作の小さい INX（取り寄せは要らない）で、入れ子の合成の中のマスク・合成の子を元にしたメインのマスク・合成の四角形そのものを元にしたマスクの絵が、合成の無いモデルの絵と合う。
- `lifecycle_test`: 2 体を交互に描いた絵が 1 体だけの絵と同じ・大きさの変更・大きさ 0 で中身が外れて次に戻る・別の `GraphicsCore` を渡すと `NeedsReload` になり、読み直すと最初と同じ絵になる・後始末の後に表が空（`Renderer::close` が返すホストの `TextureTable::len` で見る）。
- `upstream_mask_test`: 補正が要る間だけ緑。

### E2E（`tools/real-run.ps1` で包む・開発者が見る）

- `puppet-window` で Midori を 1 分動かし、手前の節との重なり・透明な所のクリックが下の窓へ通ること・倍率の違う画面への移動・`--f16`・`--two` を見る。ディスプレイのドライバの再起動（Win+Ctrl+Shift+B）の後に絵が戻ることも見る。

### Performance

- 合否は置かない。`measure_tests` の値を残す。

## steering に足す文（実装のときに足す）

`tech.md` の「Testing」で、「GPU のテストは実のハードウェア GPU で行う。」で始まる項の次に足す:

> - **パペットの小さい命令の列の画素は WARP で確かめてよい**（`areka-puppet-draw`・許容差 ±1）: 対象は、テストの中で組んだ命令の列を `GraphicsCore::new_warp()` の装置で描き、テクスチャか `render_tree_offscreen` の絵を読み戻すテストだけである。比べる点は、三角形の辺から 1 画素以上離れた画素に限る。モデルを読んで描くテスト（参照の絵との照合を含む）は、実のハードウェア GPU で回す。

同じ「GPU のテストは実のハードウェア GPU で行う。」の項の「例外は合成の答えの画素（…）だけで」は、括弧の中を変えずに「例外の 1 つは合成の答えの画素（…）で」に替える（次の項に例外が 1 つ増えるため）。

`tech.md` の「スレッドを多く作る足場は絞ったまま使う」の項の末尾の「（例外は合成の答えの画素だけ・Testing の節）」を次に替える:

> （例外は Testing の節に挙げた物だけ）

`structure.md` の「emo Render Engine Crates」の節の後に足す:

> ### Puppet Draw Crate（areka-puppet-draw）
> **Location**: `/crates/areka-puppet-draw/`
> **Purpose**: nijilive のパペットを D3D11 で 1 枚のテクスチャへ描き、wintf の描画の木の 1 つの節（`VisualDrawContent`）に載せる。`publish = false`。areka の実行ファイルはまだ依存しない（つなぐのは `puppet-shell`）
> **Pattern**: 公開の口は `PuppetView`（`load`・`advance`・`show`）の 1 つ。`nicxlive` の `Frame` を `convert.rs` が自前の入力の型（`input.rs`）へ写し、`painter.rs` が描く。`nicxlive` を参照してよいのは `convert.rs`・`host.rs`・`view.rs`・`error.rs` だけなので、描き手のテストは nicxlive を動かさずに WARP で回る。D3D11 の即時の文脈には `gpu.rs` の番人（`ContextGuard`）の中でだけ触る。DynamicComposite の中のマスクのずれの補正は `mask_place.rs` の 1 か所に在り、上流が直れば `src/model_tests/upstream_mask_test.rs` が赤になって外す時期を知らせる
> **Dependencies**: `nicxlive`・`wintf`・`bevy_ecs`・`thiserror`・`tracing`・`windows-core`・`windows-numerics` と非公開の束縛（指示書 `areka-puppet-draw.txt`）。`wintf` と `nicxlive` はこのクレートに依存しない

`structure.md` の `log-capture-kit` の「Consumers」の数と一覧にも `areka-puppet-draw` を足す。

## 上流への issue の下書き

- 置き場は `.kiro/specs/puppet-d3d11-draw/upstream-issue.md`（英語）。投稿は、開発者が承認した後に開発者が行う。
- 実装のときに、そのとき固定しているコミットで不具合が残っていることを `upstream_mask_test` で確かめてから書く。直っていれば、合成の中の補正（`mask_place.rs`）と下書きの 1 件目を作らず、直ったコミットの番号を開発者へ報告する。合成の子をメインのマスクの元にする形の直し（要件 6.3）に要る `outside_matrix` は残す。
- 載せる中身: Midori・コミット・大きさと拡大率・マスクの元と中身のクリップの座標・原因（`QueueCommandEmitter::beginDynamicComposite` が置くカメラの位置がいつも (0,0) で、合成の `textureOffset` と四角形の位置を含まない）・直し方の案（合成の子でない相手の行列に、四角形の逆の写しを掛ける）。`b406be4` を Linux で動かした値（700×1000・拡大率 0.15・既定のパラメータ・1/60 秒を 1 回）は、マスクの元 `Face` の y が上流の行列で [-0.934, -0.551]、正しい位置で [-0.137, 0.247] である。

## 実装の順

細かい順は `tasks.md` に従う（W5 の測りは先頭の群、参照の絵との照合は最後のタスクに置いた）。

1. `nicxlive-rs` が `main` に在ることを確かめ、`nicxlive` の名前と形・固定したコミットをこの設計と突き合わせる。同時に、開発者へ参照の絵 3 枚・パラメータの値・大きさ・拡大率・Tick の回数を頼む。
2. クレートの入れ物・束縛・WARP の足場を作り、三角形 1 つを描いたテクスチャで W1・W2・W3 を測る。ここで骨組みが決まる。
3. `textures`・`gpu`・`painter`（ブレンド → マスク → 合成）。並べて、`nicxlive-sys`・`nicxlive` の読み口を作れる。
4. `mask_place`。
5. `convert`・`host`・`view`・`present`。W4・W5 を測る。
6. モデルのテスト・照合・例・計測。W6・W7 を測る。
7. issue の下書き・steering。

## 並べて進めるときの注意

- **`nicxlive-rs`**: 着地の後でなければ始められない。同じウェーブに置かない。`shim/`・`raw.rs`・`frame.rs`・`renderer.rs` に触るので、`nicxlive-rs` の手直しの spec とも並べない。
- **`crate-tangle-*`**: この設計は wintf と背骨の 4 クレートに触らない。重なるのは `Cargo.lock` と `structure.md` だけである。roadmap の「同じウェーブに置かない」は wintf を触る前提の指定なので、見直すかは `/kiro-next` が決める。
- **`Cargo.lock` と `THIRD-PARTY-NOTICES.md` の席**: `Cargo.lock` に 1 件足す。同じウェーブで依存を変える spec は 1 本までにする。
- **`crates/tool-bindings/src/main.rs`**: 新しい束縛を足すほかの spec と、`INSTRUCTIONS` の表で重なる。
- **`tech.md`・`structure.md`**: 着地の順が後の側が取り込み直す。

## 下流への申し送り

- `puppet-shell`: 節は「原寸のまとめの節」の外（描画面の持ち主のすぐ下）に置く。位置は物理ピクセルの整数に乗せる。`NeedsReload` を受けたら `load` し直し、パラメータの値を入れ直す。areka がこのクレートに依存すると、`areka.exe` の取り込み表に `d3dcompiler_47.dll` が加わる。
- `puppet-blend-full`: `painter.rs` の `Unmasked` と Normal への置き換えを本来の描き方に替える。合成の描き先は 4 チャネルの 1 枚ずつで、emission と bump の描き先はまだ作らない。
- `puppet-hit-id`: マスクの元の補正した行列は `mask_place::place` が作る。外へ出す口は無い。

## 設計の討議で決めたこと

2026-12-30 の討議で、6 件を推奨案どおりに決めた。

1. **合成の描き先の上下**: 要件 5.3 の文を「描いた絵の上端（クリップの y=-1 の側）」に直した。向きが逆なら赤になるテストを 1 件固定する。
2. **`TextureHandle` を作る口**: `nicxlive-rs` の設計には、作る口も値を読む口も書かれていない。最初のタスクで着地した `nicxlive` を見る。
   - 在る場合: その口を `host.rs` と `convert.rs` で使う。
   - 無い場合: この spec が `crates/nicxlive/src/host.rs` に `TextureHandle::new(value: NonZeroUsize) -> Self` と `TextureHandle::get(self) -> NonZeroUsize` の 2 つだけを足す。今ある口は変えないので、要件 6.10 を守れる。
3. **読み口が返す物**: 真偽でなく、メインの描き先へ置く行列を返す（要件 6.9 の文も合わせた）。
4. **上流の 2 つ目の不具合**（合成の子をメインのマスクの元にすると、パペットの拡大率と移動が落ちる）: 同じ読み口で直す（要件 6.3）。issue の下書きに 2 件目として書く。合成の四角形そのものを元にする形も自作のモデルで確かめ、成り立たなければ止めて開発者へ報告する。
5. **シェーダー**: プロセスで 1 回 `D3DCompile` で組む。測って 1 秒を超えたら、組んだ物をコミットする形へ替える。
6. **失敗の戻し方**: どれも「読み込みからやり直す」の 1 つの状態にする。

**まだ手元に無い物**: 参照の絵 3 枚と、パラメータの値・大きさ・拡大率・Tick の回数。PNG は α を掛けていない形、背景は透明と仮定した。無い間に止まるのは、参照の絵との照合だけである。
