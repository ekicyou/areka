---
inclusion: always
updated_at: 2026-12-31
---

# Project Structure

## Organization Philosophy

**責務ごとのクレート分割** - wintfがWindows向けUI基盤、dolaが演出データモデル、arekaがアプリ統合を担う。脳（SHIORI）とは shiori4 の C ABI で話し、実体は別プロセスの helper（`areka-shiori-host`）が抱える。wintf内ではCOMラッパー、ECSサブシステム、Win32メッセージ境界を分け、dolaは定義層から実行時層までを段階的なモジュールで構成する。

## Directory Patterns

### Workspace Root
**Location**: `/`  
**Purpose**: Cargoワークスペース設定、横断ドキュメント、開発ルール  
**Example**: `Cargo.toml`, `README.md`, `doc/`, `.kiro/steering/`
**文書の置き場**: 文書の置き場は `doc/` だけ。置き場と名前の決まりの正本は `doc/README.md`
- **利用者向けの説明**: `book/src/` のマニュアルの章に書く（文書の置き場は `doc/` だけという決まりの例外）。
  - 利用者に見える動きを変える spec は、着地までに章を直す。`dist/README.txt` に残る起動・終了・最初の手当て・起動オプションの 1 行・記憶の置き場・同梱物に関わるときは、その行も直す。
  - まだ公開していない機能には版の印を付ける。付け方は `book/AUTHORING.md`。出す版の予定を動かした spec か棚卸は、印も直す。
  - 未着手の spec の文書に「`dist/README.txt` に書く」とあれば、「マニュアルの章に書く」と読み替える。

**その他の最上位**: `tools/`＝開発用スクリプト（`test-all.ps1`＝フルテスト・完了ゲートの正本〔`tech.md` の Testing〕／`store-submit.ps1`＝ストアへ提出する道具〔`-SelfTest`＝全体テストの段 `store submit check`〕／`winget-pr.ps1`＝winget-pkgs へ PR を出す道具〔`-DryRun`＝外へ書かない検査・`-SelfTest`＝全体テストの段 `winget pr check`〕／`package.ps1`＝配布物の zip（名前に版が入る）と SHA256 を x64 と arm64 で組んで中身を判定し、`-Check` で展開して起動を確かめる・`-Msix` を付けると MSIX〔`.msix`・束・ストアへ出す `.msixupload`〕も組む。手順は `doc/msix-packaging.md`／`package-common.ps1`＝zip・PE・起動の記録を読む関数〔`.` で読み込む〕／`msix-common.ps1`＝MSIX の版の変換・マニフェスト・中身の判定の関数〔`.` で読み込む〕／`msix-local.ps1`＝手元用の MSIX の署名・入れる・外す・Windows Sandbox・WACK・証明書の片付け／`msix-sandbox-guest.ps1`＝Sandbox の中で回すスクリプト〔この PC で直に回さない・終わりに機械を停止する〕／`msix.selftest.ps1`＝MSIX の判定の自分の検査〔`package.selftest.ps1` が読み込む〕／`crates-io.ps1`＝crates.io への公開前の確認〔引数なし＝ネットを使わず包むだけ・全体テストの段・`-Verify`＝組み立てまで・`-Pending`＝まだ出ていないクレート〕／`utf8-child.ps1`＝子のプロセスの出力を端末を通さず UTF-8 で読む関数 `Invoke-Utf8Child`（`.` で読み込む・単独では何もしない）／`tool-common.ps1`＝道具の下回り（字を ASCII へ直す・版の読み・`PATH` の手当て・`utf8-child.ps1` を読み込む・`.` で読み込む・単独では何もしない）／`exe-install.ps1`＝机へ置く道具 2 本の手順（確かめてから置く・古い写しの掃除・状態の確かめの判断・`tool-common.ps1` を読み込む）／`exe-install.selftest.ps1`＝その手順の自分の検査〔全体テストの段 `exe install check`〕／`package.selftest.ps1`＝配布物の判定の自分の検査〔`package.ps1 -SelfTest` が読み込む・全体テストの段 `package check`〕／`encoding-check.ps1`＝道具と workflow の文字コードの判定〔較正→本文の判定→932 の子の判定・全体テストの段 `encoding check`〕／`release-notes.ps1`＝リリースの見どころのファイルの形の検査（`-Check`）と、詳しいリリースノート（`-Notes`）・Release の本文（`-Body`）を作る道具〔定型文は `release-notes.strings.json`・見本は `release-notes-fixture/`・`-SelfTest` が全体テストの段 `release notes check`〕／俯瞰の HTML の道具は 2026-10-16 にスキル `/kiro-next` の中（`.claude/skills/kiro-next/overview/`）へ移した＝`roadmap-overview.ps1` が `.kiro/steering/roadmap.md` を読んで版の段ごとの帯と spec のカードの 1 枚の HTML（既定は `doc/roadmap-overview-{updated_at}.html`・`-OutFile` で書く先を選ぶ）を作る（`-Open`＝書けたら既定のアプリで開く）〔文言は `roadmap-overview.strings.json`・ひな形は `roadmap-overview.template.html`・見本は `roadmap-overview-fixture/`・`-SelfTest` が全体テストの段 `roadmap overview check`・根はスクリプトから上へ辿って `.kiro` の在るフォルダ・`tools/` の関数には頼らない〕／`app-icon.ps1`＝`crates/areka/icon/` の寸法ごとの PNG 16 枚から `app.ico`・`tray.ico`・`icons.res` を作り直す道具〔引数なし＝組む・`-Seed`＝原画から無い寸法の PNG だけを縮めて書く・`-SelfTest`＝本物のフォルダを書かずに道具を確かめる〕／`cursor-art.ps1`＝`crates/areka-input/cursor/` の SVG から `hand.cur`・`grip.cur` を作り直す道具〔`-SelfTest`＝全体テストの段 `cursor art check`〕／`impl-watch-install.ps1`＝机の貸し出しのアプリ `areka-impl-watch.exe` をこの作業木のソースから組み、環境変数 `AREKA_IMPL_WATCH_HOME` の置き場所へ置く道具（手順書は `doc/impl-watch.md` の 2 節・3 節）／`mcp-bridge-install.ps1`＝Claude 向けの中継 `areka-mcp-bridge.exe` をこの作業木のソースから組み、環境変数 `AREKA_MCP_HOME` の置き場所へ置く道具（いつ呼ぶかは下の「MCP Bridge Crate」の規律 ⑹）／`sync-helpers.ps1`＝明示のターゲットで建てた arch ごとの helper を `target\debug\areka-shiori-host.<arch>.exe` へ写す道具〔全体テストの段 `helper sync check`（`-SelfTest`）・`helpers beside areka.exe`〕／`load-flake.ps1`＝CPU に負荷をかけて areka のテストを回し、回ごとの赤を記録する道具（`tech.md` の Testing「許す赤」の物差し）／`mouse-input.ps1`＝`SendInput` のマウス操作と画面の写し〔押す相手のプロセスの確かめ・画面の無い所を通る道筋の拒否・`-SelfTest`〕／`real-run.ps1`＝マウスかキーボードを奪う走り 1 本を、机と「触らないで」の帯で包む〔使い方は `doc/testing.md`〕／`real-run-banner.ps1`＝その帯／`real-run.selftest.ps1`＝帯と包みの自己検査／`impl-check-break.ps1`＝ソースを 1 か所壊して指定のテストが赤になるかを見て、元のバイト列へ戻す道具／`impl-check-warnings.ps1`＝生成された束縛のファイルの外に出た `cargo check` の警告を数えて場所を出す道具／`impl-check-rerun.ps1`＝全体テストの記録で赤になったテストを、建て済みの実行ファイルで回し直す道具〔この 3 本の呼び方は `doc/testing.md`〕／`impl-check-common.ps1`＝その 3 本が共有する関数（引数・記録のフォルダ・子の起動と停止・テストの出力の読み取り・出力。`.` で読み込む・単独では何もしない）／`impl-check.selftest.ps1`＝その 3 本の自己検査〔引数 `break`・`warnings`・`rerun`＝全体テストの段 `impl check break`・`impl check warnings`・`impl check rerun`〕／`sample-fetch.ps1`＝検体の URL の行の取り寄せの段（`nar-sample-path --fetch-list` から行を読み、毎回 `<URL>.sha256` を取って、置き場の書庫が合わなければ書庫を取り直し、合ったバイト列だけを `<target>\nar-samples\fetched\` に置く・ワークツリーごとに 1 回・`-SelfTest`＝通信せずに道具を確かめる・手順は `vendors/sample_ghost/README.md`）／`puppet-model-fetch.ps1`＝テスト用のパペットのモデルを `vendors/puppet_models/models.tsv` の行から `target/puppet-models/` へ取り寄せる道具〔全体テストの段 `puppet model fetch`・`-SelfTest`＝段 `puppet model fetch check`〕／`nicxlive-vendor.ps1`＝`crates/nicxlive-sys/vendor/` に同梱した nicxlive と Boost を照合し、新しいコミットへ入れ替える道具〔引数なしか `-Check`＝ネットを使わない照合・全体テストの段 `nicxlive vendor check`・`-Verify`＝固定したコミットと Boost の書庫を取り寄せて表と照合・`-Update -Commit <sha>`＝入れ替え・`-SelfTest`＝道具の自分の検査〕／`nicxlive-bindings.ps1`＝`nicx_shim.h` から bindgen で `crates/nicxlive-sys/src/raw.rs` を作る道具〔`-Check`＝書かずに照合〕／`perf/`＝性能改善ループ）・`.github/`＝GitHub Actions の定義（`workflows/release.yml`＝タグ `v*` で動くリリース。zip と SHA256 と詳しいリリースノートを作って GitHub Release を公開する。本文はその版の見どころ・添付は 5 つ（zip 2 つ・`.sha256` 2 つ・`release-notes-v{版}.md`）／`workflows/crates-io.yml`＝`wintf`・`dola`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` を crates.io へ出す公開の段。タグ `v*` の push で起き、release の成功を待って出す＋やり直しの `workflow_dispatch`・手順書は `doc/crates-io-publish.md`／`workflows/store-winget.yml`＝`release.yml` の成功の後にストアへの提出（変数 `STORE_SUBMIT` が `on` のときだけ）と winget の PR を行う／`workflows/pr-check.yml`＝`main` への PR でビルドと winget のマニフェストの検査を確かめる（公開しない）／`workflows/manual.yml`＝マニュアル（`book/`）を組んで検査し、`main` への push では GitHub Pages へ公開する／`workflows/nicxlive-targets.yml`＝`nicxlive-sys` と `nicxlive` を的ごとにビルドしてテストする CI（公開しない・`tech.md` の Testing））・`doc/release-flow.md`＝タグの push から公開までの流れとやり直し方・`doc/store/`＝ストアの掲載文・認定の注意書き・開発者のチェックリスト・画像・`doc/release-notes/`＝リリースの見どころ（`README.md`＝書き方の決まりの正本／`v{版}.md`＝版ごとの見どころ。版上げの PR で 1 つ足し、Release の本文になる）・`vendors/`＝検体 `.nar`（`sample_ghost/`）・テスト用のパペットのモデル（`puppet_models/`）・調査資料のサブモジュール（`pasta/`）・`assets/`＝UI 資産・`dist/`＝配布物へそのまま入れる文書（第三者向け `README.txt`）と、`msix/`＝MSIX のマニフェストの雛形と絵の索引の設定、`winget/`＝winget へ提出するマニフェストの雛形（初回に出した版の写し・配布 zip には入らない）

### Library Crate
**Location**: `/crates/wintf/`  
**Purpose**: メインライブラリの実装  
**Structure**:
- `src/` - ライブラリソースコード
- `examples/` - 手動検証用サンプルアプリケーション
- `tests/` - ドメイン別に整理された統合テスト

### COM Wrapper Layer
**Location**: `/crates/wintf/src/com/`  
**Purpose**: Windows COMインターフェイスのRustラッパー  
**Contains**:
- `shared.rs` - crate をまたいで長く持つ・共有する COM の包む構造体（`wintf::com::shared`・`D2D1Device`・`Compositor`・`Visual` ほか）
- `wuc.rs` - Windows.UI.Composition interop（`Compositor`/`DesktopWindowTarget`・旧 `dcomp.rs` は撤去済み）
- `d3d11.rs` - Direct3D11 API
- `dwrite.rs` - DirectWrite API（縦書き対応）
- `display_config.rs`・`display_info.rs` - 画面の SDR の白の明るさと HDR かどうかの読みと、その変化の通知
- `wic.rs` - Windows Imaging Component
- `d2d/` - Direct2D関連

> **合成層の現況（2026-07-05 更新）**: 合成バックエンドは **Windows.UI.Composition（WUC）へ移行完了**（`com/wuc.rs` interop＋`ecs/graphics/wuc_resource.rs`・旧 `com/dcomp.rs`／`dcomp_resource.rs` は撤去済み・`wintf-dcomp-to-wuc-migration` 完了）。WUC はスレッド親和ゆえ WUC を触る graphics schedule は UI スレッド固定。**ULW は `wintf-ulw-removal`（2026-07-05 完了）で撤去済み**: `com/ulw.rs`・`ecs/graphics/compositor.rs`（`WindowD3D11Compositor`）・`compositor_systems/` を削除、`CompositionMode` enum も collapse して **GPU 合成（WUC）単独**へ。別プロセス透過は `WS_EX_TRANSPARENT` 動的トグル方式（`wintf-clickthrough-alpha-toggle` 完了）に一本化。完了 specs: `completed/wintf-ulw-removal`／`completed/wintf-clickthrough-alpha-toggle`。正本は `roadmap.md`／`doc/compat-architecture.md`。

### ECS Component Layer
**Location**: `/crates/wintf/src/ecs/`  
**Purpose**: ECSアーキテクチャのコンポーネント定義  
**Structure**:
- `common/` - 共通インフラ（階層伝播システム）
- `window/` - ウィンドウ管理とWin32状態同期
- `graphics/` - グラフィックスリソースと描画システム
- `layout/` - taffy統合、配置計算、ヒット判定
- `widget/` - UIウィジェット、テキスト、画像、ブラシ
- `pointer/` - ポインター入力のバッファリングと配信
- `drag/` - ドラッグ状態管理とディスパッチ
- `clickthrough/` - 別プロセスへのクリック透過（`WS_EX_TRANSPARENT` 動的トグル＋当たり判定の α〔αマスクか描画面の入れ物の 1 画素〕）
- `cursor/` - マウスカーソルの形（窓の手続きが形を問い合わせる材料と答え・`.cur` の読み。どの形を出すかは使う側が決める）
- `tooltip/` - マウスが止まったことの検出と標準のツールチップ（範囲の登録・出す番の状態機械・OS の境界〔`unsafe` は `os.rs` だけ〕・画面更新の末尾の判定。`completed/areka-P0-wintf-tooltip`）
- `graphics/visual/` - Visual の描画内容・変換・クリップ・更新版の追跡。描画の道は 2 本に分かれる: 命令の列（`GraphicsCommandList`）1 本の道は持ち主の命令の列をそのまま描き、描画の木（`DrawTree`・`graphics/visual/draw/`）の道は木の各 Visual を描画面の持ち主の下へ畳んだ列を描く。描画面の持ち主になるのは、命令の列を持つ Visual・目印 `OwnSurface` を持つ Visual・`WorldVisual` を持たないただの Visual で（規則は `wants_own_surface` の 1 か所）、`VisualDrawContent` か `VisualTransform` を持って `WorldVisual` が付いた Visual は節になり、描画面を持たずに持ち主の描画面へ描く。描画面の持ち主は節の下にも置け（部分木を切らず、WUC の木は最も近い祖先の持ち主を親にして節を通り抜けた前順で子を並べ、祖先の節の位置・可視・不透明度の積・矩形の切り抜きを効かせる）、持ち主の `VisualTransform` は WUC の変形に写る。更新が頻繁な節は wintf が自動で描画面の持ち主へ上げ、落ち着いたら節へ戻す（判断の純粋な規則 `graphics/visual/promotion.rs`・上げてよい形の見分け `promotion_shape.rs`・1 回の判断 `promotion_round.rs`・置き場 `placement.rs`。画素は全部を節にした形と一致させ、自動で上げた部分木は親の描画面の読み戻しに載らない。詳細は `graphics/visual/draw/README.md`）。どちらの道も WUC の描画面へ直に描かず、描画面ごとの入れ物（`graphics/composite.rs` の `SurfaceComposite`・GPU の上の D2D のビットマップ・`SurfaceGraphics` が持つ）へ命令の列と畳んだ列を合成してから描画面へ写す（`graphics/systems/render.rs`）。描画の木の道は合成の前に、前の合成の描く列と今の列を比べの項の列で比べ（`graphics/visual/draw/diff.rs`）、描画面 1 枚の計画（`graphics/damage.rs`・何もしない・写すだけ・全部・範囲だけ）を立て、範囲だけの回は変わった範囲だけを入れ物の中で描き直す（矩形の切り抜きの中の整数の平行移動は入れ物の中の写しと露出した帯の描き直し）。記録は target `wintf::damage` の 1 行。合成し終えた入れ物の画素は、読み戻しの口 `SurfaceReadback`（`graphics/readback.rs`・1 画素の `read_pixel` と全体の `read_all`・答えは `PixelRead`／`SurfaceImage`）で同期に読める
- `dola/` - DolaRuntimeのECS Component化
- `world/` - schedule labels、vsync、フレーム進行
- `app.rs` - アプリケーション状態管理（ウィンドウカウント、ディスプレイ構成変更）
- `window_proc/` - Win32メッセージ種別ごとのECSブリッジ
- `types.rs` - 共通幾何プリミティブ型（`Point`/`Size`/`Rect` 等）の唯一の定義箇所。`#[repr(C)]` でWin32/D2D1型とゼロコスト相互変換

#### ECS機能グループ詳細

**1. Common Infrastructure** (`common/`)
- 責務: ECS階層システムの汎用的な伝播ロジック
- 代表的な関数: `sync_simple_transforms<L,G,M>()`, `propagate_parent_transforms<L,G,M>()`
- 特徴: 完全ジェネリック化、`Arrangement`/`Transform`両対応

**2. Window Management** (`window/`, `window_proc/`)
- 責務: Win32ウィンドウのライフサイクル管理とECS統合
- 代表的なコンポーネント: `Window`, `WindowHandle`, `WindowPos`, `WindowStyle`, `ZOrder`
- 特徴: HWNDとEntityの双方向マッピング、マルチスレッド対応

**3. Graphics Resources** (`graphics/`)
- 責務: Direct2D/WUC（Windows.UI.Composition）リソースのライフサイクル管理
- 代表的なコンポーネント: `GraphicsCore`, `WindowGraphics`, `Visual`, `Surface`
- サブモジュール: `wuc_resource.rs`（WUC リソース・UI スレッド固定）, `visual_manager.rs`（Visualの挿入・管理API）, `command_list.rs`（D2Dコマンドリスト）
- 特徴: デバイスロスト対応、遅延初期化、階層的描画

**4. Layout System** (`layout/`)
- 責務: taffyレイアウトエンジン統合と配置計算
- サブモジュール: `taffy.rs`, `metrics.rs`, `arrangement.rs`, `rect.rs`, `systems/`, `hit_test/`, `hit_region/`
- 代表的なコンポーネント: `TaffyStyle`, `TaffyComputedLayout`, `Arrangement`, `GlobalArrangement`, `Size`, `Offset`
- 特徴: 軸平行変換最適化、Common Infrastructure活用、Surface生成最適化

**5. Input Systems** (`pointer/`, `drag/`)
- 責務: ポインターイベントの収集、ヒットテスト、ドラッグ状態遷移
- 代表的な型: ポインターバッファー、ドラッグコンテキスト、キャプチャガード
- 特徴: Win32メッセージ境界とECSイベント処理を分離

> **cue の ECS 統合レイヤーは撤去済み（2026-07-17）**: 旧 `ecs/cue/`（`CueQueue`／`dispatch_pending_cue_sheets`／`CueSheetTracker`／`EntityRegistry`）は**旧世代**（生きた App へ未配線）ゆえ `completed/areka-P0-cue-playback-duration` で削除した。cue 再生の制御（変換・状態機械・完了 horizon・バリア・broadcast）は **dola `cue` モジュールが単一の住処**（`CuePlayer` 受動ランタイム＋`CueSink` 単一トレイト＋`to_talk_schedule` 変換1本）。将来 wintf 側で cue を要する場合も**別 cue エンジンを新設せず** `dola::cue::CueSink` を実装すれば足りる。

**6. Dola Animator** (`dola/`)
- 責務: `DolaRuntime` のエンティティごとのECS Component化
- 代表的なコンポーネント: `DolaAnimator`（`DolaRuntime` を内部所有、`unsafe impl Send + Sync`）
- 主要システム: `tick_dola_animators`（`Query<&mut DolaAnimator>` + `Res<FrameTime>` で全エンティティ一括tick）
- フレームの途中の刻み: `tick_dola_animators_in_world(&mut World)`（直の遷移の要求の後・値の書き込みの前に置く。システム版と同じ刻みを共有）
- 直の遷移の口: `start_direct`／`conclude_tagged`／`stop_variable`／`value`（DolaRuntime へ委譲し、要求の結果に関わらず `ANIM` の起床を立てる）
- 安全性保証: `Query<&mut>` の排他アクセスにより1 tick 1回・単一スレッドでの更新を型レベルで保証
- 消費パターン: 後続システムが `Query<&mut DolaAnimator>` の `last_result()` で `UpdateResult` を読み取る（読む口は `&mut self`・`Query<&DolaAnimator>` では組み立たない・返す値の中の `Rc` を外へ持ち出さない）

**7. World Scheduling** (`world/`)
- 責務: schedule label、vsync、フレーム時間管理
- 特徴: グラフィックス更新、入力処理、アニメーション処理順序を明示する

**8. Application State** (`app.rs`)
- 責務: アプリケーション全体の状態管理
- 代表的な構造体: `App`（ウィンドウカウント、ディスプレイ構成変更検出、メッセージウィンドウ管理）
- 特徴: ECS Resourceとしてワールドに導入、ウィンドウの作成・破棄を追跡

### UI スレッド基盤 / Message Handling
**Location**: `/crates/wintf/src/runtime/`（新 facade）＋ `/crates/wintf/src/`（ルート補助）  
**Purpose**: UI スレッド基盤（メッセージループ・ウィンドウ生成・UI スレッド async・60Hz tick・終了規律）  
**Contains（runtime/ = 新 facade `WinApp`・spec `wintf-winmsg-executor` でクレ化完了・クレの置き場は spec `wintf-winmsg-executor-import` で木の中の `/crates/wintf-winmsg-executor/` へ移した）**:
- `runtime/mod.rs` - 公開 facade `WinApp`（`new`/`world`/`run`）。COM/DPI 初期化・World 所有・全結線
- `runtime/message_loop.rs` - `AppExit`（終了の受け口）＋ `ShutdownPolicy`（`block_on` へ渡す shutdown future・`event_listener::Event` 終了規律）
- `runtime/tick_bridge.rs` - `VsyncEventBridge`（DwmFlush→event_listener notify）＋ `run_async_tick`（vblank 駆動の 13 schedule tick タスク）
- `runtime/wndproc_bridge.rs` - `WndState`/`make_wndproc`（ライブラリ `Window::new_ex` クロージャ→`dispatch_window_message` 配送・GWLP 不使用。画面更新の最中で World を借りられないメッセージは捨てるが、ドラッグを終える 5 種〔ESC の押下・`WM_CANCELMODE`・非活性化・`WM_CAPTURECHANGED`・`WM_LBUTTONUP`〕だけは World を使わない `ecs/drag/reentry.rs` へ渡す）
- `runtime/window_registry.rs` - `WindowRegistry`（NonSend・`Window<S>` 所有・reconcile で寿命/終了管理）
- `runtime/window_factory.rs` - `EcsWindowFactory`（`util::Window::new_ex` 生成・style/pos/title 反映）

**ルート補助モジュール**:
- `win_style.rs` - ウィンドウスタイル定義
- `api.rs` - Windows API safeラッパー
- `numerics/` - 2D の数値の型（`point2.rs`・`aabb.rs`・`matrix3x2.rs`・`transform2d.rs`・`calc_hash.rs`・2026-08-19 追加）

> **注意**: 旧 deprecated モジュール（`winproc.rs` / `win_message_handler.rs` / `win_thread_mgr.rs` / `process_singleton.rs`）は spec `wintf-winmsg-executor` の完了に伴い**撤去済み**。メッセージ配送は `ecs/window_proc/` 配下の `dispatch_window_message` ＋ 種別別ハンドラ、UI スレッド基盤は `runtime/` の `WinApp` facade を用いること。クラス登録・HINSTANCE はライブラリ（`wintf-winmsg-executor`）が担う。

## Naming Conventions

- **Files**: `snake_case.rs`（Rust標準）
- **Modules**: `snake_case`
- **Types**: `PascalCase` (structs, enums, traits)
- **Functions**: `snake_case`
- **Constants**: `SCREAMING_SNAKE_CASE`

### Test Naming Conventions

#### Integration Tests (`tests/` directory)
- **File name**: `{feature}_{type}_test.rs` or `{feature}_test.rs`
- **Entry point**: `tests/{domain}.rs` — `#[path]` による `mod` 宣言のみ、テストロジックは含まない
- **Common helpers**: `tests/{domain}/common/mod.rs`
- **Domain prefix removal**: ドメインサブディレクトリに配置する際、ドメイン名と重複するプレフィックスを除去する
  - 例: `compile_error_test.rs` → `compile/error_test.rs`
  - 例: `visual_child_order_test.rs` → `visual/child_order_test.rs`
  - ただし `taffy_` のようなサブドメインプレフィックスは維持する
- **パス属性で読み込まれたファイルの子モジュール解決**: `#[path]` で読み込まれたファイルの子モジュールは、**そのファイル自身のディレクトリ**を基準に解決される（`<stem>/` サブディレクトリは探さない）。したがって `tests/dom/a.rs` の中の素の `mod sub;` は `tests/dom/sub.rs` を探し、`tests/dom/a/sub.rs` は探さない——歴史的形式の `{module}/tests.rs` を素の `mod tests;` で引こうとすると **E0583** になるのはこのためである。**下のテスト分離の命名規約はファイル名を `<stem>_<モジュール名>.rs` と定めるので、素の `mod` では決して届かず、`#[path]` の明示が必須になる。**
- **テスト分離の接続規約は `src/` と同一**（下の Unit Tests を参照）。統合テストのファイルが肥大化した場合も、同じ `<stem>_<モジュール名>.rs` ＋ `#[cfg(test)] #[path = "…"] mod <モジュール名>;` の形でテーマ分割する。`tests/` ツリーは既に `#[cfg(test)]` 相当の文脈だが、**接続宣言の `#[cfg(test)]` は冗長でも付ける**（`src/` と同一形にして規約を 1 本に保つため）。

#### Unit Tests (in-source `#[cfg(test)]`)

**新規のテストモジュールは本番ファイルの中に本体を書かない。** 同一ディレクトリの兄弟ファイルへ置き、本番ファイル側にはパス属性つきの接続宣言だけを残す。

```rust
// 本番ファイル側（末尾に置く）
#[cfg(test)]
#[path = "<stem>_<モジュール名>.rs"]
mod <モジュール名>;
```

- **ファイル名の導出規則**: `<stem>_<モジュール名>.rs`。`<stem>` は次のとおり読み替える。
  | 本番ファイル | `<stem>` | 例 |
  |---|---|---|
  | 通常のファイル `foo.rs` | `foo`（basename） | `foo_tests.rs` |
  | `bar/mod.rs` | `bar`（**親ディレクトリ名**） | `bar/bar_tests.rs` |
  | `main.rs` / `lib.rs` | そのまま | `main_tests.rs` / `lib_tests.rs` |

  **逆向き（テストファイル → 本番ファイル）の曖昧さを断つ 2 つの規則**——同一ディレクトリに `foo.rs` と `foo_bar.rs` の両方が在ると、`foo_bar_baz_tests.rs` は「`foo` ＋ `bar_baz_tests`」とも「`foo_bar` ＋ `baz_tests`」とも読めてしまう（実在例: `areka-emo-text/src/` の `viewbox.rs` と `viewbox_draw.rs`）。

  1. **最長 stem 優先**: 候補が複数あるときは、同一ディレクトリに実在する**接続宣言を持ちうるファイル**のうち **stem が最も長いもの**を採る。上の例では `viewbox_draw.rs` が勝ち、`viewbox_draw_test_support.rs` は `viewbox_draw` の `test_support` と読む。

     **「接続宣言を持ちうるファイル」を「本番ファイル」と読み替えないこと。** 候補集合は次のとおりで、`src/` でも本番ファイルには限らない。
     - `src/`: 本番ファイル、**および歴史的形式で既に分離されているテストファイル**（親が `#[cfg(test)] mod X;` で宣言しているもの。例 `areka-parsers/src/shell/decode_tests.rs`・`areka-emo-compose/src/golden_tests.rs`・`areka-runtime/src/spine.rs`）。これらもテーマ分割の親になりうるので候補である
     - `tests/`: 統合テストのファイル
     - `examples/`: サンプルのルートファイル

     候補を本番ファイルだけに絞ると `decode_tests_alias_tests.rs` が「`decode.rs` ＋ `tests_alias_tests`」と誤解決する（`decode_tests.rs` が候補から落ちるため）。正しくは最長 stem の `decode_tests` ＋ `alias_tests` である。
  2. **前向きの衝突禁止**: テーマ名を選ぶとき、`<stem>_<テーマ名>.rs` が**同一ディレクトリの別の本番ファイルから導出しうる名前と衝突してはならない**。上の例なら `viewbox.rs` にテーマ名 `draw_test_support` を付けてはいけない。

  この 2 つを守る限り導出は双方向に一意である。
- **1 モジュール 1 ファイル**: テストモジュール 1 つにつきテストファイル 1 本。1 つのファイルに複数のテストモジュールを詰めない。
- **複数のクレートにまたがるテストの置き場**:
  1. 試す物の持ち主のクレートに置く。
  2. 持ち主から引けない物を使うなら、使う物のうち最も上の層のクレートに置く。
  3. 支えは、使うクレートのうち最も下に 1 つだけ置く。検体と記録の捕捉は呼ぶ側が渡す。
  4. `<クレートの名前>_tests` のフォルダを作らない。`crates/crate-survey/limits.toml` の `test_tree_lines` の上限 0 が見張る（`crate-survey gate` を手で走らせる。`tools/test-all.ps1` はこれを走らせない）。
- **1 ファイル 1,000 行以下の目安は本番ファイル・テストファイルの双方に適用する。** 超える場合はテーマ単位の複数モジュールへ分割し、それぞれを別の接続宣言で繋ぐ。テーマ間で共有するヘルパは `<stem>_test_support.rs` へ集約する（項目が 1 件でも集約する——複製は本文の同一性を壊す）。
- **テストモジュール以外に付いた `#[cfg(test)]`**（テスト専用のメソッド・定数・`impl` 内の項目など）は**本番ファイルに残す**。移送対象は `#[cfg(test)] mod X { … }` の本体だけである。
- **`mod` 宣言に付いた `///` doc コメントは接続宣言側に残す**（`mod` 項目への doc 属性であり、移動には `///` → `//!` の書き換えが要るため）。
- **共有ヘルパ名の衝突**: 親モジュールに既存の `test_support`（歴史的形式の分離済みファイル等）がある場合、同じモジュール名を二度宣言すると **E0428** になる。モジュール名を変えて回避すること（例: `shared_test_support` → ファイル名は規則どおり `<stem>_shared_test_support.rs`）。導出規則の一意性は保たれる。
- **共有ヘルパが本番項目と同名のときは明示 import で受ける。** `use super::*;` と `use super::test_support::*;` の両方が同じ名前を供給すると **E0659（曖昧）** になる。明示 import はグロブより優先されるので、影付け（shadow）の解決順が移設前と一致する。
- **`include_str!` で本番ファイル本文を読む構造テスト**（層規律の検査など）は、**兄弟テストファイル `<stem>_*.rs` も走査対象に列挙する**。列挙しないと、テストを外へ出した分だけ被覆が黙って縮む。
- **Separated (historical)**: `{module}/tests.rs` — ディレクトリモジュール化パターン（`bitmap_source/` を参照）。**既存のものは歴史的形式としてそのまま維持するが、新規には使わない。**
- **本ワークスペースの `crates/*` に `benches/` は現状 0 件。組み立ての前に走る `build.rs` は 4 つ**（`vendors/` は対象外）: `crates/areka/build.rs`（`areka.exe` にだけ、comctl32 の版 6 のマニフェストと `icon/icons.res` のアイコンを埋める）・`crates/wintf/build.rs`（wintf のサンプルの exe にだけ、同じマニフェストを埋める）・`crates/areka-session/build.rs`（`areka-session` のテストの exe にだけ、本体と同じマニフェストを埋める）・`crates/nicxlive-sys/build.rs`（同梱の C++ をビルドする。`DOCS_RS` が在ればビルドしない）。`crates/ukadoc-survey/src/catalog/build.rs` は名前が同じだけの普通のモジュール。どれを足すときも同じ配置規律を適用する。

### Component Naming Conventions

COMオブジェクトをラップするECSコンポーネントは、以下の命名規則に従う：

#### GPUリソース (`XxxGraphics`)
- **特性**: Direct3D/Direct2D/WUC（Windows.UI.Composition）デバイスに依存
- **デバイスロスト対応**: `invalidate()`（または中身を空にする口）と`is_valid()`を実装する。装置が無効になった回、`GraphicsSetup` の先頭の `invalidate_dependent_components` が有効な `WindowGraphics`・`VisualGraphics`・`SurfaceGraphics`・`BitmapSourceGraphics` を倒し、`GraphicsCommandList` を全部外し、最後に `WucGraphicsResource` を倒す。続く `init_graphics_core` → `init_wuc_resource` → `init_window_graphics`（同じ単一スレッドのスケジュール）と後段の作る係が `!is_valid()` を見て作り直す。新しい `XxxGraphics` を足すときは、この無効化の係に倒す行を足す。窓の部品は作り直しの回数を `generation` で数える
- **下流の控え**: 装置に結びつく控えを wintf の部品の外に持つ側は、`Res<GraphicsCore>` の変化の印（作り直しと失いのとき立つ）を合図に控えを捨て、`is_valid()` の間だけ作り直す。`HasGraphicsResources` の変化は窓が出るたびにも立つので合図にしない
- **命名**: `XxxGraphics`サフィックス
- **例**:
  - `WindowGraphics` - ウィンドウレベルGPU資源
  - `VisualGraphics` - ウィジェットレベルGPU資源
  - `SurfaceGraphics` - ウィジェットレベルGPU資源
  - 将来: `BrushGraphics`, `BitmapGraphics`

#### CPUリソース (`XxxResource`)
- **特性**: デバイス非依存、永続的
- **デバイスロスト対応**: 不要（通常の参照カウント管理のみ）
- **命名**: `XxxResource`サフィックス
- **例**:
  - `BitmapSourceResource` - WIC で解読済みの画像（D2D の画像はデバイスに依存する `BitmapSourceGraphics` の側で作る）
  - 将来: `TextFormatResource`, `PathGeometryResource`

#### レベル分類
- **ウィンドウレベル**: Windowエンティティに配置（例: `WindowGraphics`）
- **ウィジェットレベル**: 個別ウィジェットエンティティに配置（例: `VisualGraphics`, `BitmapSourceResource`）
- **共有リソース**: 複数ウィジェットで再利用（例: 将来の`BrushGraphics`、`GeometryResource`）

#### 非COMコンポーネント
- **論理コンポーネント**: サフィックスなし（例: `Label`, `Rectangle`, `Button`）
- **マーカーコンポーネント**: 用途に応じた名前（例: `HasGraphicsResources`）

#### COMの持ち方と束縛
- 束縛（Win32・COM・WinRT の型）は各 crate の非公開の module `bindings`（`src/bindings.rs`・試験と例の側は `tests/support/bindings.rs`）に閉じる。作り方は `tech.md` の「Windows の API の束縛」。crate の外へは束縛の型を出さない
- crate をまたいで長く持つ・共有する COM は `wintf::com::shared`（`crates/wintf/src/com/shared.rs`）の包む構造体（`D2D1Device`・`D2D1DeviceContext`・`Compositor`・`Visual` ほか）で持つ。中のインターフェース 1 つだけを持つ `#[repr(transparent)]` で、描画の一族は同じ型を使い、crate ごとに同じインターフェースの包みを作らない。その場で借りるだけの COM は `<T: Interface>(&T)` で受ける
- 取っ手は `wintf` の `WindowHandle` ほかの包み型（`crates/wintf/src/ecs/window/window_handle.rs`）、Win32 の構造体は自前の値の型で渡す

#### COMアクセスメソッド命名
COMリソースコンポーネント内部のアクセスメソッドは、COM/WinRT インターフェイス型に対応（例は命名パターンを示す。DComp→WUC 移行済みのため実際の戻り型は WUC 系＝`Compositor`/`SpriteVisual`/`CompositionDrawingSurface` 等）：
- `WindowGraphics::target()` → 合成ターゲット型
- `VisualGraphics::visual()` → visual 型
- `SurfaceGraphics::surface()` → surface 型
- `BitmapSourceResource::source()` → `&IWICBitmapSource`

### UI Thread Foundation Crate（wintf-winmsg-executor）
**Location**: `/crates/wintf-winmsg-executor/`  
**Purpose**: `wintf` の土台。メッセージループ・ウィンドウ生成・UI スレッド async（`MessageLoop`・`block_on`・`spawn_local`・`util::Window<S>`）。共有ウィンドウクラスに `CS_DBLCLKS` ＋既定カーソルを内蔵  
**公開**: crates.io へ出す（`publish = true`）。版はワークスペースの版で、根の `[workspace.dependencies]` は `dola` と同じ「版＋path」の依存  
**ライセンス**: `MIT OR Apache-2.0`（ワークスペースの `MIT` を受け継がない・`LICENSE-MIT` と `LICENSE-APACHE` を同梱）  
**edition**: 2021（ワークスペースの 2024 を受け継がない）  
**由来**: `ekicyou/wintf-winmsg-executor` の `4f20275` の写し（2026-11-14 の spec `wintf-winmsg-executor-import`）。`src`・`examples`・`README.md`・ライセンスの 2 つは整形のほかは写したままで、manifest だけを areka の決まりに合わせた  
**Dependencies**: `async-task`（4.7.1・既定の機能なし）＋ `windows-core`（0.101）と非公開の束縛（`src/bindings.rs`・指示書 `wintf-winmsg-executor.txt`）

### Animation Definition Crate
**Location**: `/crates/dola/`  
**Purpose**: 宣言的アニメーション定義フォーマット（Declarative Orchestration for Live Animation）  
**Structure**:
- `src/` - ライブラリソースコード
  - `document.rs` - ルートドキュメント定義
  - `storyboard.rs` - ストーリーボード定義
  - `transition.rs` - トランジション定義
  - `easing.rs` - イージング関数
  - `css_easing/` - CSS の形のイージング（キーワード・`cubic-bezier`・`steps`・`linear()`）の読みと評価
  - `variable.rs` - アニメーション変数定義
  - `value.rs` - 動的値
  - `builder.rs` - Builder API
  - `time/` - 時刻の土台。`point.rs`（`TimePoint`＝時計の上の 1 点）／`span.rs`（`TimeSpan`＝負にならない長さ）／`delta.rs`（`TimeDelta`＝符号つきの差）／`scale.rs`（`TimeScale`＝再生の倍率）／`convert.rs`（作者の単位〔ミリ秒・`Duration`・秒の実数〕からの変換と丸め・`TimeRangeError`）／`text.rs`（秒の小数 7 桁の文字の形・`TimeParseError`）／`clock.rs`（`dola::now()`＝`QueryUnbiasedInterruptTimePrecise`・Windows の時だけ）／`serde_secs.rs`（storyboard の欄＝秒・文書の値の上限は 100ns の数の絶対値が 2^51 未満）／`serde_ticks.rs`（cue の欄＝100ns の整数）／`testing.rs`（機能 `test-support`・テスト用の組み立て）。単位は全部 100ns の整数
  - `validate/` - バリデーション（`rules.rs` 等）
  - `error.rs` - エラー型
  - `compile/` - 解決・型変換（`resolve.rs`, `types.rs`）
  - `cue/` - **cue 再生の唯一のエンジン**。`command.rs`（`Cue` envelope＝`duration: TimeSpan`・`CueCommand`・配送エンベロープ `TalkCue`＝発火時刻 `fire_time: TimePoint` と起点からの隔たり `at: TimeSpan`・`TalkCue::scheduled` が手で組む唯一の入口）／`sheet.rs`（`CueSheet`＝`absolute_start_time: Option<TimePoint>` の起点＋起点からの隔たりの台本・canonical 変換 `to_talk_schedule` **1 本**）／`schedule.rs`＋`schedule/`（`TimedSchedule`＝起点を置き直せる時刻の表・占有 horizon・`is_completed` は項目の枯渇 **かつ** horizon 到達）／`runtime.rs`（**`CuePlayer`**＝受動的注入時刻ランタイム・`tick(TimePoint)`・状態機械・バリア seam・Choice 先積み・**broadcast fan-out**・起点が押されていない台本は `CueError::OriginNotStamped`）／`sink.rs`（**`CueSink`** 単一出力契約＋`cue_target_of` relevance 単一権威）／`test_support.rs`（機能 `test-support`）。**受動ライブラリ**（スレッド/channel を持たず、時刻は呼び手が注入する。アクター化は上流 sakura の領分）
  - `runtime/` - 実行系。ファサード、インスタンス管理、補間、購読管理、タイムライン、ループ制御をサブディレクトリモジュールに分割（`instance_manager/`, `interpolator/`, `subscription_manager/`, `timeline_manager/`, `loop_controller/` 等）
- `tests/` - テスト

> **モジュール分割パターン**: 600行リファクタ（`oversized-file-refactor`）以降、肥大化したファイルは `{module}/mod.rs` + サブモジュールのディレクトリ形式へ分割する方針。dola `runtime/` がその代表例。**なお「600行」は当時の spec 名であって現行の閾値ではない——今の目安は上の Unit Tests に記した 1 ファイル 1,000 行以下であり、本番ファイル・テストファイルの双方に適用する。**
>
> **ファサード形式も可**（`areka-P0-file-slimming` で追加）: 元ファイル `foo.rs` をファサードとして残し、本番項目を `foo/` 配下のサブモジュールへ純移動して `pub use` で再輸出する形でもよい。**呼び出し側を 1 箇所も変えずに済み、公開 API が完全に不変**なので、外部参照の多いファイルにはこちらが向く。代表例は `crates/areka-placement/src/follow.rs`（**2,032 → 122 行**）と `crates/areka-runtime/src/frame.rs`（**1,532 → 201 行**。どちらも分割時点の行数で、その後の spec で増えている）——いずれもファサード分割そのものによる減少である。`follow.rs` はこれとは別に、先行するテスト分離（同 spec のテーマ分割）で 8,472 → 2,032 行まで減っている。**2 つの機構の効果を足し合わせて 1 つの数字として語らないこと。**
>
> ファサード分割で踏む固有の注意点:
> - **サブモジュールは私有 `mod` で宣言する**。`pub mod` にすると `foo::bar::X` という新しい公開パスが生えて公開面が変わる。
> - **サブモジュールから見た `super` はファサード自身**であって親モジュールではない。兄弟モジュールへの `use super::sibling::…` は壊れる。ファサード側にその `use` 束縛を残し、子は `super::sibling` で辿るのが素直（`super::super::` でも通るが読みにくい）。
> - **テストモジュールが参照していた私有項目はファサードで再束縛する**。可視性キーワード無しの素の `use` で足りる（`pub` へ格上げしないこと）。子孫モジュールからは従来どおり見える。
> - **ファサードの `pub use` 再輸出は `unused_imports` を出しうる**。消費者が `#[cfg(test)]` のテストモジュールや examples しか無い項目は、非 test ビルド単位で未使用と判定されるため。**lib ターゲットの有無で決まるのではない**——決めるのは「その再輸出に非 test ビルドの消費者が居るか」だけである。区別すべき 2 種類がある:
>   - **内向き**（子モジュール同士が親の束縛を引く）——**子が `use super::{…}` でファサード経由に統一すれば 0 件に抑えられる**。この形は lib ターゲットを持たないサンプルバイナリでも 3 度成功している。
>   - **外向き**（テスト・examples など、クレート外あるいは非 test ビルドに現れない消費者のための再輸出）——**内向きの形では消えない。** `#[allow(unused_imports)]` で抑えてよいが、**死んだ再輸出を握り潰していないことを `cargo rustc -p <crate> --bin <bin> -- --force-warn unused_imports`（lib があれば `--lib --profile test` も）で確認し、属性のコメントには実際に未使用な名前だけを書く**こと。実例は `crates/areka-placement/src/follow.rs` の `#[allow(unused_imports)]` 付きの再輸出で、子はすべて `use super::{…}` を使っているにもかかわらず残っている。
> - **`super::`／相対の intra-doc リンクは指す先が変わる**。doc コメントは項目本文の内側にあるため、直すと「本文がバイト単位で不変」という純移動の証明が崩れる。`cargo doc` はゲートではないので**一律未修正が正解**。
> - **純移動であることは機械的に証明できる**——移設前ファイルを `git show <base>:<path>` で取り出し、属性と先行コメント塊つきの最上位項目へ括弧の釣り合いで分解して、移設後の連結と 1 対 1 突合する。許容してよい差分は「クレート内可視性キーワードの付与」と「意味の変わらない整形の折り返し」だけである。

**Dependencies**: `serde` ＋任意の機能 `toml`（`toml`） ＋ `thiserror`, `interpolation`, `rand`（`windows-core` と非公開の束縛は Windows ターゲットだけ・`time/clock.rs`）

### Audio Crate（flele）
**Location**: `/crates/flele/`  
**Purpose**: XAudio2 で音を鳴らす汎用のライブラリ。BGM・ボイス・効果音・環境音の 4 系統とマスターを持ち、ループ・フェード・ダッキングを行う。音ごとの加工（定位・EQ・プリアンプ・こもらせるフィルタ・音量の測定）、系統ごとのリバーブ、マスターのリミッターも持つ。さくらスクリプトのタグの解釈と areka への接続は持たない  
**機能（feature）**: `wav`・`vorbis`・`flac`・`mp3`・`wma`・`aac`・`alac`・`aiff`。読める形式を 1 つずつ入り切りする（既定は 8 つ全部）。`wma` だけは symphonia でなく、Windows の Media Foundation で読む（`reader/wma/`）  
**名前**: `flele` を使うのは、クレート名・フォルダ名・束縛の指示書の名前・README だけ。型・関数・記録の文・設定のキーには入れない  
**公開**: areka の外でも使える形で作る。開発者が最初の版を手で crates.io へ出すまでは `publish = false`。本番の依存に `publish = false` のクレートを入れない  
**加工**: 計算は `dsp/`（デバイスも時計も使わない）、XAudio2 に挿す XAPO の殻は `output/xaudio/effect.rs`、命令と移りは `engine/`。XAPO とリバーブの型は bindgen のメタデータに無いので、`output/xaudio/xapo.rs` に手で書く  
**使用許諾**: `MIT AND Zlib`（リバーブのプリセットの値と換算を FAudio から移した `dsp/reverb_preset.rs` が zlib）  
**Dependencies**: `dola`（時刻は `dola::now()` から読む）＋ `thiserror`・`tracing`・`windows-core` ＋任意の `symphonia`（MPL-2.0・`tech.md` の symphonia の項）

### Puppet Runtime Crates（nicxlive-sys・nicxlive）
**Location**: `/crates/nicxlive-sys/`・`/crates/nicxlive/`  
**Purpose**: nijilive 形式のパペットを動かす C++ のライブラリ nicxlive を Rust から使う汎用のライブラリ。絵は描かず、描く命令と頂点を呼ぶ側へ渡す。`nicxlive-sys` は同梱の nicxlive と Boost（`vendor/`）・C の口の shim（`shim/`）・生の束縛（`src/raw.rs`）、`nicxlive` は安全な API  
**公開**: 2 つとも crates.io へ出す（`publish = true`・`tech.md`「crates.io への公開」）。`areka` はまだ依存していない  
**同梱物**: 固定したコミットは `vendor/PIN.toml`。`vendor/` は手で直さず、`tools/nicxlive-vendor.ps1` で写して照合する。束縛は `tools/nicxlive-bindings.ps1` が作る。同梱物のライセンスの全文は `licenses/`  
**ビルドと的**: `cc` が C++20 でビルドする。的は x64・ARM64 の MSVC と Linux x64（i686 は的でない）。PR の確かめは的のビルドの CI（`tech.md` の Testing）  
**Dependencies**: `nicxlive-sys`＝`libz-sys`（ビルドは `cc`）。`nicxlive`＝`nicxlive-sys`・`thiserror`・`tracing`。ワークスペースのほかのクレートには依存しない

### Application Binary Crate
**Location**: `/crates/areka/`  
**Purpose**: デスクトップマスコット・プラットフォーム本体  
**Status**: M1 完成（2026-09-11）・α（M2）完成（2026-10-02）。`areka.exe <ghost root> [<balloon root>]` の位置引数で実ゴーストを起動する（構成入力の解決は `areka-session` の `boot_config.rs`・本番 env は `AREKA_` 冠）。SSP と同じ書き方の起動オプション（`--ghost`・`--random`・`--option`・`--sstp-listen`・`--help`）も読む（`areka-P0-startup-options-core` 2026-10-19）。  
**Modules（役割のパターン）**:
- `body_switch_tests/` - テスト専用（`main.rs` が `#[cfg(test)]` の下で宣言）。本体の系を登録した World で、切替・起動・読み直しを通すテストの置き場
- `body_rule_tests/` - テスト専用（同上）。本体のソースと書き込みの口が決まりを守っているかを調べるテストの置き場
- `talk_alloc_tests/` - テスト専用（同上）。台詞を流す間の確保を数える 3 組（`alloc_talk_tests`・`alloc_talk_shiori_tests`・`alloc_talk_ways_tests`）とその支えの置き場
- `main.rs` - 入口だけ（モジュールの宣言＋ `fn main`・`finish_after_run`・`after_run`/`AfterRun`・`install_boot_context`・`first_boot_origin`・`boot_first_ghost`）。起動と終了の中身は `areka-session` へ集める（`session-module-gather`）。`register_systems`（`areka_session::ghost_session`）の直後に `body_register.rs` の `register_body` を呼び、本体の系・知らせの受け手・台本の受け口を本体が自分で登録する
- 入力（ポインタ入力 → SHIORI マウスイベント／メニューの引き金）は crate `areka-input`（下の「Input Crate」）へ移った。本体は出し直さず、使う側が `areka_input` を直に引く（`session-module-gather`）。キーの近道 `menu/shortcut.rs`（ゴーストの窓の `OnKeyDown` の受け手）・近道に当たらない押下を正典の `OnKeyPress` で SHIORI へ送る `key_press/`（`names.rs`＝キー名の表・`run.rs`＝押しっぱなしを送るかの判断）・窓への投げ込み `file_drop.rs` は本体に残る
- `menu/` - 右クリックメニュー（`areka-P0-popup-menu-minimal` 2026-09-19）。**枠 18 種に供給関数を登記する口**（`MenuRegistry`）を持ち、列挙・切替・インストール・更新の各 spec は**メニュー本体を触らず自分の枠へ登記して**項目を足している（登記者は `*_frame.rs`）。`layout`（並び・まとめの見出し・区切り線の表。画面の並びはここだけで決める）／`icons`（固定の項目と見出しに当てる図形の表。原本は `crates/areka/menu-icons/`）／`plan`（並びの表を読んで構造を計算する・純粋）／`captions`（項目名の SHIORI リソース照会）／`trigger`（引き金と段取り）／`describe`（計画を WinUI3 の記述へ写す・項目名の `&` の読み解き）／`reactor_show`（WinUI3 の道か Win32 の道かの分かれ道と、失敗・使えないときの出し直し）／`version_info`（バージョン情報の窓に出す文章を組む）／`readme_window`（説明書の窓を開く道。窓・OS の関連付け・記録だけを決め、読み込んだ説明書を窓へ渡す）／`readme_load`（読み込みのスレッドで説明書を読んで文字コードを解き、窓の記述を組む。`.md`・`.markdown` は下の `markdown/` で塊の列にする）／`info_frame`（「情報」の枠と「バージョン情報」の動作）／`thumbnail`（指している行のサムネイル。子の `load` が裏で探して読み、`place` が位置と大きさ、`film` が動く絵のコマ、`window` が前面を取らずクリックを素通しにする窓を受け持つ）／`runtime_guide`（Windows App Runtime が無いか古い機械で Win32 のメニューの先頭に足す案内の項目・選ぶとダイアログを出し Microsoft のダウンロードのページを開く）／`win32`（`TrackPopupMenuEx`＝Win32 標準の出し方・逃げ道・自前窓なし。何も選ばれずに閉じたら、残った左押下を取り除く）／`link_menu`（バルーンのリンクの右クリックで出すコピーのメニュー）／`clipboard`（Unicode の文字をクリップボードへ書く）。本番の **`unsafe` は `win32`・`clipboard`・`runtime_guide` の 3 つに閉じる**
- `markdown/` - Markdown の文を、文章の窓に出す塊の列へ直す（説明書に限らず、入力は文と画像の基準のフォルダだけ）。`mod.rs`（上限の定数と入口 `convert`）／`builder`（塊を組む）／`links`・`html`・`images`（リンク・HTML のタグ・画像の絞り）
- `areka-session` の `readme.rs` ＋ `readme/` - 説明書を既定アプリで開く葉 module（メニューにも入力配線にも依存しない）。`readme/` は開く系の要求の置き場（`areka-P0-open-external-tags` 2026-10-06＝`\j`・`\![open,…]`）で、開く処理の 1 か所 `opener.rs`（`submit`・説明書もここを通る）・OS の口 `os_port.rs`。説明書の窓で押したリンクも `open_link` からここを通る。窓を使えないときは、説明書の既定の名前のうち Markdown でないものを先に渡す
- `areka-session` の `roots/` ＋ 本体の `roots.rs` ＋ `roots/` - ベースウェアの根（ゴースト・バルーン・最上位のシェルの置き場）の並び（`areka-P0-baseware-root-list` 2026-10-16）。芯は `areka-session` の `roots/`＝起動時の並びの決め方 `resolve.rs`（純粋）・記録 `report.rs`。書ける根を使う形と写す判断 `user_root.rs` は `areka-P0-user-data-root` 2026-10-17（下の「User Data Crate」）。最上位の `roots.rs` は UI 側の子 `roots/`＝追加／外す／先頭へ動かすの判断 `edit.rs`（純粋）・フォルダを選ぶ画面 `pick.rs`（OS 標準のフォルダ選択）とその受け口 `desk.rs`（短命のスレッドで出し UI スレッドを塞がない）だけを宣言する
- 起動と終了のファイル（主なもの・すべて `crates/areka-session/src/` の下）: `boot_config.rs`（構成入力の解決）／`boot_request.rs`（`cli` が組む起動の求め `BootRequest`。SHIORI の読み方の指定 `ModulePolicy` は `areka-interface` の `boot_context.rs`）／`boot_seam.rs`（起動窓と起動の直後の結線）／`boot_resolve.rs`（起動するゴーストとバルーンの純粋な判断）と `alert.rs`（起動を止める場面の告知）＝`areka-P0-baseware-root-layout` 2026-09-24／`app_exit.rs`（窓への閉鎖要求の受け手。終了の統合操作 `quit_app` は `areka-runtime` の `app_exit.rs`・`areka-P0-app-lifetime-separation` 2026-09-23）／`ghost_session.rs`（同じプロセスでゴーストを降ろして起こし直す単位・`areka-P0-ghost-restart-unit` 2026-09-26）／`session_end.rs`（OS のセッションの終了の後始末 `end_session_from`。受け手 `on_os_session_end` は本体の `session_end_body.rs`・`areka-P0-ghost-shell-balloon-switch` 2026-09-27）／`exit_wait.rs`（終了の後始末が背景の仕事を上限つきで待つ口・`areka-P0-ghost-install` 2026-09-29）／`write_failure.rs`（記憶を書けない失敗を 1 つの道へ集める・`areka-P0-write-failure-notice` 2026-10-17）
- `cli/`（最上位のまま）- 起動オプションの読み取り（`areka-P0-startup-options-core` 2026-10-19）。`parse.rs`（名前と値の読み方・純粋）／`listen.rs`（`--sstp-listen` から MCP の待受を決める）／`help.rs`（`--help` で説明書を開く）／`bridge.rs`（中継の引数 `--mcp-bridge` の見分けと中継の起動。`fn main()` が最初に呼び、引数が在れば記録の用意より前に分かれて、中継（下の「MCP Bridge Crate」）だけを動かして終わる）。中継でない起動では、`fn main()` が記録の初期化の後に起動オプションを 1 回だけ読み、結果を `areka-session` の `boot_config.rs`・`boot_resolve.rs` へ渡す。`--ghost` の絶対パスの親は、その起動のあいだだけの一時の置き場（`areka-ghost` の `RootMark::Temporary`）として並びの先頭に足す。`--offline-dump` と `--dump-*` の 7 つも読み、値の欄を `OfflineDumpRequest` に入れて `offline_dump` へ渡す（`areka-P0-offline-surface-dump`）。後に続く起動オプションの spec（`readonly-mode`・`startup-install-option`）もここへ足す
- `offline_dump/` - `--offline-dump` の面の書き出し（`areka-P0-offline-surface-dump`）。`fn main()` が窓・SHIORI・MCP を作る前に `offline_dump::run(&OfflineDumpRequest) -> i32` を呼び、その終了コードで終える。`mod.rs`（走り・面の段）／`surface_list.rs`（`--dump-surface-list` の読みと展開）／`bind_spec.rs`（`--dump-bind`）／`render.rs`（面を組んでシェル全体の下地に置き PNG に書く）／`report.rs`（CSV と終了コード）。書き出しの記録は `log_history` の写しの窓で集める。**使ってよいもの**: `cli`（`OfflineDumpRequest` の型だけ）・`log_history`（写しの窓）・`png_image`・`runtime::shell_balloon_resolve`（純粋な名前の突き合わせだけ。`shell_candidates` は内側で `areka-ghost` の catalog を読むが、シェルのフォルダを読むだけで書かない）・`areka-parsers`・`areka-sakura`（`ActorKey` の型だけ）・`areka-emo-present`（`load_shell_target`・`ShellTarget`）・`areka-emo-atlas`（`WicDecoderArm`）・`areka-emo-compose`（`Composer`・`shell_bounds`・`BindSet`）・`areka-seriko`（`settle_surface`・`settle_time`・`AnimationTable`・`DefaultBinds`・`BindResolver`・`ScopeStates`・`apply_named_bind`）・`windows-core` と本体の非公開の束縛（`crate::bindings`・COM の初期化と現地時刻）・`std`。**使ってはならないもの**: `runtime` のほかの部品（結線・`assets.rs`・`spine`）・`boot_resolve`・`boot_config`・`ghost_session`・`session_end`・`write_failure`・`mcp`・`install`・`update`・`areka-user-data`・`wintf`・`areka-kanade`・`areka-ghost`（直に）。これが「記憶・置き場・ゴーストのフォルダに書かない」の構造の上の担保
- `install/` - `.nar` のインストールの結線（`areka-P0-ghost-install` 2026-09-29・窓への投げ込みは本体の `file_drop.rs`＝`areka-P0-file-drop`）。UI 側の窓口 `desk.rs`・背景スレッド `worker.rs`・純粋な手続き `procedure.rs`（書庫 1 本の進め方）と `content.rs`（中身 1 つの照合から展開まで・単体の書庫と `type,package` の中身が同じ道を通る）・パッケージ `package.rs`（中身を順に入れる）と `package_notice.rs`（警告の文）・最初に起こすゴースト `bootghost.rs`・終わり方の型 `ends.rs`・行き先の判断 `judge.rs`・利用条件 `terms.rs`・ファイルを選ぶ画面 `pick.rs`・起動中のゴーストへの上書き `overwrite.rs`・台本の指示で取ってくる `fetch_url.rs`・置換語の値 `names.rs`。エンジンは `areka-nar`
- `update/` - ネットワーク更新の結線（`areka-P0-network-update` 2026-09-30）。`install/` と同じ形＝UI 側の窓口 `desk.rs`（受付・段・預かり 1 枠・対象の解決・読み直しと後送りの列）・背景スレッド `worker.rs`（本物の口・門）・純粋な手続き `procedure.rs`（口 `UpdatePorts`・偽の口で決定論テスト）・写し `refs.rs`（イベント名 19 語・Reference・失敗の語）。エンジンは `areka-update`。成功の `OnUpdateComplete` と総括は再起動の後の新しいゴーストへ（kanade `BootOrigin::Updated`）
- `mcp/` - MCP のツールの結線（`areka-P0-mcp-tool-entrances` 2026-10-03）。`fn main()` が受け口を `install`／`close` し、`Input` 段の汲む系（`drain`）が要求を毎フレーム取り出して `ghost_name` を解決（`resolve.rs`）してからツールごとのファイルの `handle` へ振り分ける。UI スレッドで待たない＝別スレッドに問うツールは `later` に預けて毎フレーム覗く。重い仕事を抱えるツールは、UI スレッドでは写しまでにして別のスレッドから `ReplyTo` で直接答える（`dump_surface`／`dump_balloon` の PNG の符号化・`areka-P0-mcp-dump-images` 2026-10-05）。台本の検査 `check_script`（areka 独自のツール・`areka-P0-mcp-author-tools` 2026-10-08）は `check_script.rs`（処理）と `check_script_judge.rs`（読み取りの列と事実から診断を決める純粋な判断）と `check_script_impact.rs`（影響の段が中と高のタグの行を作る純粋な関数）。`sakurascript`／`raise_event`（`areka-P0-mcp-kanade-tools` 2026-10-19）と `reload`（台本の `\![reload,…]` と同じ入口 `request_reload`・`areka-P0-mcp-reload` 2026-10-22）も同じ形でツールごとのファイルに置く。3 段目の spec は自分のツールのファイルだけを書き換える（独自のツールを足す spec は `doc/ssp-mcp/areka-tools.md` の「⑹ あとからツールを 1 本足す手順」のファイルも触る）
- `reactor/` - WinUI3 の部品の土台 `areka-reactor`（下の「Reactor Crate」）を本体につなぐ窓口。`mod.rs`（`install`・`register`・`stop`）／`desk.rs`（`ReactorDesk`＝World の `NonSend` の資源でプロセスに 1 つ・席にもゴーストにも結ばない。`install` が `fn main` の `app.run()` の直前で土台を起こして待たない・`register` が汲む系 `pump` を `Input` 段へ足す・`stop` が終了の 2 本の道から土台を止める。定数 `START_LIMIT`＝10 秒・`STOP_LIMIT`＝3 秒）／`tooltip.rs`（`areka-input` の注文 `TooltipOrder` を土台の仕事に移し、進み具合の報告と使えるかの印を書く）／`env.rs`（確かめの走りの環境変数 `AREKA_REACTOR_RUNTIME`・`AREKA_REACTOR_TRIAL` の読み。`read()` が環境を 1 回だけ読み、値の読み解き `resolve` は環境に触れない純粋な関数）／`trial.rs`（最小の消費者＝確かめの走りでだけ起き、項目 1 つのメニューの形の部品を橋を通して開いて閉じ、結果を記録する。筋書き `cycle`・`block`・`pick`・`probe`・`info`・`readme`・`settings`・`tooltip`・`tooltip-cycle`）。席ごとの通知領域のアイコンは `seat_icons.rs`（ゴーストの名前と descript の `icon` から組み、土台へ送る）が持つ。台本の `\![set,tasktrayicon]` は、`tray_icon_sink.rs`（受け口・読み取りは `areka-runtime` の `tray_icon_cue.rs`）→ `tray_script.rs`（`Input` 段でファイルを確かめて当てる）→ `icon_override.rs`（差し替えの値と、自前の値との重ね合わせ・据え直しで捨てる）の順に通る。右クリックメニュー（`menu/`）はこの窓口の橋を通して WinUI3 の `MenuFlyout` で出し、土台が使えないときは Win32 のメニューで出す
- `settings/` - 設定の窓の窓口（`reactor-settings-window` 2026-12-20）。`mod.rs`（World の `NonSend` の資源 `SettingsDesk`＝プロセスに 1 つ。メニューと台本から開く `open_from_menu`・`open_from_script`、窓からの知らせの口 `on_notice`、書けた結果を毎刻み汲む `collect_written` と、値が効いた後に窓へ答える `answer_written`、席の移り変わりの observer を据える `register`）／`model.rs`（記述を組む純粋な関数・ページと項目の名前と単位・台本の ID とページの写し）／`apply.rs`（窓からの値の検査と書きの仕事・表示倍率の畳んだ 1 行の記録）／`log_keep.rs`（記録を残す日数の、窓に出す値と書き）／`limits_memory.rs`（動く絵の上限の覚えた値の起動の前の読みと書きの仕事）。書きは共有の書きの列（`write_queue.rs`）で行う
- `os_notification/` - ほかのアプリが出した Windows の通知を拾い、`OnOSNotification` で起きているゴーストの全員へ送る（`msix-notification-listener` 2026-12-28）。`mod.rs`（UI スレッドの窓口＝World の `NonSend` の資源 `Desk`。`install` が据えて裏のスレッド `os-notification` を起こし、メニューの項目 `menu/os_notification_frame.rs` が `is_on`・`toggle` を呼ぶ。選択の保存・同意の求め・終了の片付けもここ）／`watcher.rs`（裏のスレッドの判断 `Watcher`＝許可の確かめ・拾い方・新しい通知の見分け。Windows の口は trait `Port` の向こうに置き、テストは偽の口を渡す。Windows の束縛も World も使わない）／`windows_port.rs`（`Port` の本物 `WindowsPort`・同意の求め・Windows の設定を開く）／`event.rs`（Reference の組み立てと打ち消し・純粋）。MSIX 版は Windows からの知らせ、zip 版は 5 秒ごとの読み取りで拾う。通知の中身は私信なので、記録に書かず、中身を持つ型に `Debug` を付けない
- `start_menu.rs` - 利用者のスタートメニューの `areka.lnk` を登録・解除・書き替えする部品（`start-menu-entry` 2027-01-01）。`fn main()` の `install` が、プログラムのフォルダと今の `areka.exe` の場所を World の資源 `StartMenuLink` に据え、メニューの項目 `menu/start_menu_frame.rs` が `state`・`choose` を呼ぶ。本番の COM は短命の STA スレッドの上で呼ぶ。テストで本物の場所を据えると本物のスタートメニューに触れるので、`install` を呼ぶのは `fn main()` だけ
- `write_queue.rs` - 記憶の書きを積んだ順に 1 本のスレッド（`areka-write-queue`）で行う共有の列（MCP の `set_property` と設定の窓が使う）
- `boot_handoff/` - 2 つ目の areka からの引き渡し（`double-boot-guard`）。`mod.rs`（`fn main()` がログのファイルを始める前に呼ぶ入口 `enter`＝起動するか終わるかを決める・2 つ目の終わり方 `Leave::finish`・系と届いた頼みの箱を据える `install`）／`ask.rs`（起動オプションから頼み `BootAsk` を組む）／`hold.rs`（見張りと MCP の待受の取っ手 `ProcessHold`。告知の画面の前と終了の後始末で放す）／`desk.rs`（届いた頼みを順に扱う進め役＝窓を手前に出し、NAR を入れ、ゴーストを呼ぶ）。見張りそのものは `areka-session` の `boot_guard/`
- `seat_raise.rs` - 席の見えている窓（キャラクターとバルーン）を集め、1 つの指令で手前へ出す。引き渡しの進め役と、通知領域のアイコンの左クリック（`reactor/icon_actions.rs`）が使う
- `taskbar_button.rs` - タスクバーのボタンを持つ見えない窓（`taskbar-button` 2026-12-11）。areka 全体で 1 枚（型 `WS_POPUP|WS_SYSMENU`・拡張 `WS_EX_APPWINDOW`・0×0・題「areka」）で、ゴーストの切り替えでは消えない。前面を取らずに出す（wintf の `ShowWithoutActivation`）。閉鎖要求は `areka_session::app_exit::on_taskbar_close` が受けて全部の席に別れの台詞を頼み、OS のセッションの終わりは `on_os_session_end` が受ける。ボタンのアイコンはアプリ用のアイコンを窓の DPI で付ける。
- `areka-session` の `log_history.rs` - `get_log` の履歴の層（`areka-P0-mcp-log-history` 2026-10-05）。`main.rs` の `log_history::init()` の 1 行で tracing に差し込み、info 以上の出来事を `RUST_LOG` と独立に 5 種別へ積む。出す側との取り決めの正本は `doc/ssp-mcp/log-convention.md`
- `areka-session` の `log_file.rs`・`log_file/` - 1 日 1 ファイルのログの層（`log-file-retention` 2026-12-23）。同じ `log_history::init()` が差し込み、置き場と読み取りだけかが決まるまで記録を溜めてから、記憶の置き場の `logs\areka-日付.log` へ書く。`log_file/retention.rs` が残す日数（`areka.log.keepdays`・既定 7）を読み、古いファイルを起動のときと日付が変わったときに消す。書き方の決まりは `.kiro/steering/logging.md`
**ソースの外**: `icon/`＝アプリ用（組 1）と通知領域用（組 2）のアイコン（`areka-P0-app-icon` 2026-10-16）。寸法ごとの PNG 16 枚と、そこから組んだ `app.ico`・`tray.ico`・`icons.res`（どれもコミット済み・作り直しは `tools/app-icon.ps1`）。資源の番号の表と絵の出どころ・権利は `icon/README.md`。`build.rs` は `icons.res` をリンカへ渡すだけで、組み立ての依存は無い
**Dependencies**: wintf, ワークスペースの areka 系（`areka-actor`・`areka-parsers`・`areka-sylphya`・`areka-ghost`・`areka-kanade`・`areka-sakura`・`areka-seriko`・`areka-emo-atlas`・`areka-emo-compose`・`areka-emo-present`・`areka-emo-text`・`areka-talk`・`areka-nar`・`areka-update`・`areka-mcp`・`areka-mcp-bridge`・`areka-reactor`・`areka-placement`・`areka-interface`・`areka-runtime`・`areka-input`・`areka-session`）, dola, thiserror, tracing, bevy_ecs, miniz_oxide, pulldown-cmark, windows-core, windows-collections, windows-future, windows-time と非公開の束縛（`src/bindings.rs`・指示書 `areka.txt`）。テストだけが使う `[dev-dependencies]` は `dola`（`test-support`）・`areka-user-data`・`tracing-subscriber`・`areka-shiori-client`・`areka-placement`／`areka-runtime`／`areka-input`／`areka-session`（`test-support`）・`image`・`tokio`・`serde_json`・`httparse` とテストの道具の crate

### Placement Crate（areka-placement）
**Location**: `/crates/areka-placement/`
**Purpose**: 窓の生成・既定位置・ドラッグ・バルーン追従・DPI 追従（本体の `placement/` から分けた・`placement-crate-split` 2026-11-06）。ゴースト定義（shell dir＋ghost／shell descript の KV）からキャラ窓・バルーン窓の配置を解決し、窓 entity を組み立てる。座標・寸法はすべて物理 px。`publish = false`
**Modules（役割のパターン）**: 依存の向きは `config` ← `resolver` ← `measure` ← `spawn`／`follow`（同じ段どうしは引き合ってよい）← 本体のシーム。`diag` は最下流（配置のモジュールを引かない・出所は `areka_placement::diag`）。失敗の型 `PlacementError` は `error.rs` に置き根から出し直す。正本は `lib.rs` の頭の説明。`follow.rs` はファサード形式の代表例（上の「モジュール分割パターン」）
**ほかのアプリの窓へのお座り**: 層を 3 つに分ける。⑴ wintf の `ecs/window/`＝`other_window.rs`（窓の事実を値で読む口 `OtherWindows`）・`other_window_watch.rs`（変化の知らせを受けて刻みを起こす）・`window_beside.rs`（一式を相手の手前か奥へ並べる）。席・スコープ・お座りの語を持ち込まない。⑵ `areka-placement` の `follow/osuwari_*.rs`＝相手選び（`_target`）・見張り（`_watch`）・位置の幾何（`_geometry`・純粋）・席の状態と書き込み（`_seat`）。⑶ `areka-runtime` の `frame/osuwari_follow.rs`＝毎フレームの相への組み込み。本物の口 `OtherWindows::win32()` を据えるのは本体の `main.rs` だけで、テストは `test_support` の `other_windows` の偽の口を使う
**余白つきの窓と立つ矩形**: `WindowPos` は常に「立つ矩形」（余白を含まない）で、配置・記憶・吸い付きは余白を知らない。余白は wintf の `ecs/window/window_insets.rs` が OS との境目だけで足し引きし、窓の部品 `WindowInsets`（窓）と `SurfaceInsets`（描画面）が運ぶ。DPI とモニタは `standing_monitor.rs` が立つ矩形で決める。ほかのモジュールで OS の窓の矩形を読むときは `standing_rect` を通す
**拡大率の処理を待つ間のバルーン**: 拡大率の相は、窓ごとに別のフレームで進むことがある。標準の位置は、窓の `DPI` でなく `layout_basis.rs` の反映ずみの拡大率（`layout_dpi`）と大きさ（`layout_size`）で解く。待ちの間に届いた操作（台本の命令・初期化・面・シェル）は `waiting_balloon_ops.rs` の列へ預け、待ちの終わりに届いた順で当てる。台本のバルーンは、`script_balloon_rescale.rs` が標準の位置と利用者のずらしに分けて組み直す。利用者がドラッグ中かは、`WindowDragging` を直に見ず `balloon_lock.rs` の `balloon_dragged` で見る（動かせない指定で効かないドラッグを除くため）
**Features**: `test-support`（テストだけが使う支えを開ける・本番のビルドには付かない）。付けるのは `areka`・`areka-interface`・`areka-runtime`・`areka-input`・`areka-session` の `[dev-dependencies]` と、`areka-runtime`・`areka-input`・`areka-session` 自身の `test-support`（どれも `areka-placement/test-support` へ連ねる）
**Examples**: `examples/window-placement.rs`（crate の公開面だけで実ゴーストの窓を立てる）
**Dependencies**: wintf, areka-parsers, emo 3 段（`areka-emo-atlas`・`areka-emo-compose`・`areka-emo-present`）, areka-sylphya, areka-user-data, bevy_ecs, thiserror, tracing, windows-core。**本体（`areka`）には依存しない**。**`areka-ghost` に依存しない**
**Consumers**: `areka`・`areka-session`・`areka-runtime`・`areka-input`・`areka-interface`（どれも本番と、`test-support` つきの `[dev-dependencies]`）

### Interface Crate（areka-interface）
**Location**: `/crates/areka-interface/`  
**Purpose**: 背骨の 4 本（`areka`・`areka-session`・`areka-input`・`areka-runtime`）の間で受け渡す型。`publish = false`。使う側はこのクレートから直接引く  
**置くもの**: 層の間の状態・印・知らせ・受け口の列の型と、その値を読み書きする関数  
**置かないもの**: 系の登録・ファイルの読み書き・窓の操作・スレッドの起動・ほかのクレートの型の再公開  
**Modules**: 状態＝`boot_context.rs`・`seat_current.rs`・`seat_ghost.rs`・`seat_closing.rs`・`switch_in_flight.rs`・`reload_in_flight.rs`・`exit.rs`・`skin.rs`・`last_name_words.rs`・`swap_board.rs`（状態機械は `swap_board/board.rs`）／印＝`marks.rs`／知らせ＝`layer_notice.rs`／注文と報告＝`tooltip.rs`／受け口の列＝`cue_sinks.rs`  
**Features**: `test-support`（テストが状態を組む関数を開ける）  
**Dependencies**: wintf, dola, `areka-actor`・`areka-ghost`・`areka-kanade`・`areka-parsers`・`areka-placement`・`areka-seriko`・`areka-sylphya`・`areka-talk`, bevy_ecs。**背骨の 4 本には依存しない**  
**Consumers**: 背骨の 4 本

### Runtime Crate（areka-runtime）
**Location**: `/crates/areka-runtime/`
**Purpose**: 統合の背骨＝実行系（エンジン群の実 sink 差し替え・窓装着・毎フレーム駆動・起動〜終了）。本体の `runtime/` から分けた（`runtime-crate-split` 2026-11・旧名 `emo2_boot/`＝`runtime-module-untangle` 2026-11 で改名）。`publish = false`。出所の名前は `areka_runtime`（`RUST_LOG` は `areka_runtime::<道>=debug`）
**Contains**: `lib.rs`（宣言と結線。実行系を起こす前の `prepare_runtime` と、後の `PreparedRuntime::finish`。間の起動は `areka-session` の `boot_runtime`）・`frame/` と `frame_*.rs`（毎フレームの組み立て。キーフレームの動きの相 `frame/keyframe_motion.rs` は席ごとに、お座りの `publish_beside` の後・文字の拡大率の相の前で、余白と動きの値を表示の層へ渡し、次に起きる時刻を頼む）・`spine*.rs`（起動〜終了・待ちの部品 `spine_wait.rs`）・`app_exit.rs`（終了の統合操作 `quit_app`）・`link_destination.rs`（開く系のタグの行き先・種類・断りを決める純粋な規則。`areka-session` の `readme/` とコピーのメニューが使う）・`link_text.rs`（リンクの右クリックでコピーする文字列を決める）・`last_skin.rs`（最後に使ったシェルとバルーンの記録）・`hold.rs`（メニューが開いている間の押しとキーの門）・`transition_judge_tests/`（遷移の観測ログの判定器 `transition_judge*`・`transition_signoff*` ほか）・`examples/`（`collision-probe`）・`test-support` で開く支え（`*_test_support.rs`・上の層のテストが引く私有の項目の口）
**Features**: `test-support`（上の層のテストが使う支えを開ける・使う側は `[dev-dependencies]` か自分の `test-support` でだけ付ける。台本の SHIORI と待ちの部品 `spine`、別のクレートのファイルを読むマクロ `crate_source!`、`*_test_support` の部品）
**cue の受け口は `*_cue.rs` の同型**（`zorder_cue`／`move_cue`／`switch_cue`・`reload_cue`・`change_cue`・`user_break_cue`、上の層に頼る受け口は持ち主の側に本体の `install/install_cue.rs`・`update/update_cue.rs` と `areka-session` の `readme/readme_cue.rs`）: 台本の cue は全員へ配られるので、受け口は ⑴ **自己選別**（自分の担当のコマンド名だけ受理・他は良性の読み飛ばし）と ⑵ **送り出し**（UI 側へ要求を運ぶだけ）に限る。担当の重複・取りこぼしは `consumer_ledger.rs`（消費者台帳）が見張る。担当外の cue の記録には `cue.command.kind()`（種類の名前）だけを書く。cue は台詞の文字を運ぶので、丸ごと書くと台詞が記録に残る（`log-capture-kit/tests/cue_command_log_guard_test.rs` が見張る）。影響の段（`areka-runtime` の `impact_table.rs`・決まりは `doc/impact-tiers.md`）が中か高のタグの受け口は、`BootCueSink` を自分で実装して `begin_talk` で `ImpactCaller` を控え、⑶ 送れた後に `script_impact::record_command` で影響の記録を 1 件残す（開く系は要求に段と出どころを載せ、`opener.rs` が残す）。新しい `\!` コマンドの消費者を足すときはこの型に倣う
**Dependencies**: wintf, dola, areka-interface, areka-placement, areka 系のエンジン（`areka-actor`・`areka-parsers`・`areka-sylphya`・`areka-ghost`・`areka-kanade`・`areka-sakura`・`areka-talk`・`areka-seriko`・emo 4 段）, bevy_ecs, thiserror, tracing, windows-core。`areka-shiori-client`・`crash-report-kit`・`areka-user-data` は `test-support` のときだけ付く optional の依存
**本体を引かない約束**: **本番は本体（`areka`）に依存せず、本体の項目を引かない**。上の層を呼び返さず、上の層の事情は `areka-interface` の状態と印で読み、起きた事は知らせで送る。本体を引くテストは本体に置く（置き場は上の「複数のクレートにまたがるテストの置き場」）
**Consumers**: `areka`・`areka-input`・`areka-session`（どれも本番と、`test-support` つきの `[dev-dependencies]`。`areka-session` は自身の `test-support` からも連ねる）

### Input Crate（areka-input）
**Location**: `/crates/areka-input/`
**Purpose**: ポインタ・ホイール・クリックの入力の出来事を kanade へ運ぶ層（本体の `input_events/` から分けた・`input-crate-split` 2026-11）。`publish = false`。出所の名前は `areka_input`（`RUST_LOG` は `areka_input::<道>=debug`）。木の根は `src/lib.rs`（本体から移した入力の木の旧 `mod.rs`）で、モジュールは `src/<name>.rs`（例 `areka_input::char_watch::cursor_answer`・`areka_input::hover_region::cursor_pick`）
**Features**: `test-support`（上の層のテストが使う支えを開ける・使う側は `[dev-dependencies]` でだけ付ける）
**Modules（一部）**: `user_response.rs`＝利用者の応答の履歴（選択肢・アンカーの答えと送れたマウスの操作を種別ごとに最大 256 件・256 KiB で積み、MCP の `wait_user_response` が読む）・`tooltip_turn.rs`＝ツールチップを出して消す番（文字の決め手・ゴーストへの問い合わせ・避ける矩形）・`input_slot.rs`＝上の層の系が `Input` に入る位置 `InputSlot`
**Cursor**: `cursor/`＝同梱のカーソルの絵（`hand.cur`・`grip.cur` と元の SVG・出どころは `cursor/README.md`）
**Tests**: 入力の中の `#[cfg(test)]` の子ファイル（`*_tests.rs`・`spawn_assembly_tests.rs`・`crash_report_tests.rs` ほか）。集めた層を引くテストだけは `areka-session` に置く（強制退避の枝の `crates/areka-session/src/app_exit_escape_tests.rs`）
**Dependencies**: wintf, dola, areka-interface, areka-runtime, areka-placement, `areka-actor`・`areka-emo-compose`・`areka-emo-present`・`areka-emo-text`・`areka-ghost`・`areka-kanade`・`areka-talk`, bevy_ecs, tracing, windows-core。`[dev-dependencies]` は `areka-seriko`・`log-capture-kit` と、`test-support` つきの `areka-interface`・`areka-runtime`・`areka-placement`・`dola`・`wintf` ほか。**本体（`areka`）には依存しない**（入力は実行系と配置の上に乗る）
**Consumers**: `areka`・`areka-session`（どちらも本番と、`test-support` つきの `[dev-dependencies]`）

### Session Crate（areka-session）
**Location**: `/crates/areka-session/`
**Purpose**: 切替・読み直し・起動・終わる相の層（本体の `session/` から分けた・`session-crate-split` 2026-11）。`publish = false`。出所の名前は `areka_session`（`RUST_LOG` は `areka_session::<道>=debug`）。木の根は `src/lib.rs` で、モジュールは `src/<name>.rs`・`src/roots/`・`src/readme/`。ゴーストの切替 `ghost_switch.rs`・読み直し `reload.rs`・起動 `boot_config.rs`・`boot_resolve.rs`・`boot_seam.rs`・同じプロセスでの起こし直しの単位 `ghost_session.rs`・終わる相 `ghost_quit.rs`・`app_exit.rs`・`session_end.rs`・記憶を書けない失敗 `write_failure.rs`（起動の前に置き場が使えるかを見る `check_user_root` もここ）・package identity の判定を覚えて配る `package.rs`（`run`・`is_msix`・入れ先を守るかの `InstallSide`・起動用の別名の場所 `alias_path`）・ログの履歴 `log_history.rs`・ログのファイル `log_file.rs`・根の並び `roots/`・交代モード `ghost_swap/`（1 体だけ窓を出し、ほかは窓を隠して動かす。順番を決める純粋な状態機械は `areka-interface` の `swap_board/board.rs`・再生の開始の門 `gate.rs`・番を窓と再生へ写す `director.rs`・窓の印 `windows.rs`・切り替えと「呼ぶ」の予約 `handover.rs`・入り切りの記憶 `memory.rs`。記録は `git grep ghost_swap` で引ける）・説明書 `readme/`
**入れ先の守り**: MSIX 版の起動（読み取りだけを除く）では、入れ先の中のフォルダを使う答えを断る。判断は `roots/user_root.rs` の `refuses_install_folder` の 1 か所で、呼び方は 3 つある。直に呼ぶのは、呼び出し（`ghost_seat_extra.rs`）・入れる行き先（`areka` の `install/destination.rs`）・更新の対象のゴースト（`areka` の `update/worker.rs`）。`copy_or_refuse`（写しの答えに掛ける）を通すのは、起動と切替のゴースト・更新の対象のバルーンとシェル（`update/worker.rs`）。`refuse_unless_outside`（写さずに掛ける）を通すのは、起動で決まったゴーストの最後の確かめ（`areka` の `install/startup.rs`）。`AREKA_ROOT` で渡した置き場の並びは、書ける根の印が無いので断らない。`main` が起動で `package::install` を 1 回呼んで World に据え、World の中の呼び手は `package::side_of` で読む
**二重起動の見張り**: `src/boot_guard/` は、記憶の置き場ごとに areka を 1 つにする（`double-boot-guard`）。`mod.rs`（起動の入口 `enter` と、取れた見張り `BootGuard`・受け口のスレッド `boot-door`）／`name.rs`（置き場からミューテックスとパイプの名前を作る）／`policy.rs`（`--option` の語ごとの扱いと待つ上限・純粋）／`enter.rs`（取る・頼む・待つのくり返し・OS と時計は口の向こう）／`wire.rs`（頼みと答えの形）／`inbox.rs`（受け口と UI スレッドが共有する箱）／`door.rs`（1 接続の扱い）／`win32.rs`（この部品の `unsafe` はここだけ）／`facts.rs`（実機の測りの道具 `examples/guard_facts.rs` に見せる口）。World の側は `src/boot_handoff.rs`（箱の資源 `BootDoor`・終わりの始まりを箱へ写す `sync_door`・引き渡されたゴーストの指定を動いている席か呼び出しへ結び付ける `serve_ghost_point`）。頼みを組んで扱う側は本体の `boot_handoff/`
**本体の系と知らせ**: 集めた層は本体の項目を引かない。本体の系は本体の `body_register.rs` が登録し、本体が集めた層の出来事（切替の終わり・定常到達・終了の始まりなど）を受けるのは知らせ `LayerNotice` の受け手で行う
**Features**: `test-support`（本体のテストが使う支えを開ける・本体は `[dev-dependencies]` でだけ付ける。切替の足場 `ghost_switch_test_support`、背骨の足場 `SpineHarness`〔`spine_harness_test_support`〕、席を組む `ghost_seats_*_test_support` ほか）
**Tests**: 集めた層の中の `#[cfg(test)]` の子ファイル（`*_tests.rs`）。`SpineHarness` の上のテストは `spine_tests/`、席にゴーストを据えて `areka-runtime` の相を回すテストは `seated_frame_tests/` に置く
**Dependencies**: wintf, dola, areka-interface, areka-runtime, areka-placement, areka-input, areka-user-data, `areka-ghost`・`areka-kanade`・`areka-talk`・`areka-sakura`・`areka-sylphya`・`areka-parsers`・`areka-actor`, bevy_ecs, thiserror, tracing, tracing-core, tracing-subscriber, async-io, windows-core と非公開の束縛（`src/bindings.rs`・指示書 `areka-session.txt`）。`areka-shiori-client`・`areka-emo-present`・`areka-seriko`・`areka-emo-compose`・`areka-emo-text` は `test-support` のときだけ付く optional の依存。`[dev-dependencies]` は `log-capture-kit`・`temp-path-kit`・`sample-ghost-kit`・`alloc-count-kit`・`areka-emo-atlas` と、`test-support` つきの `areka-interface`・`areka-runtime`・`areka-placement`・`areka-input`・`dola`・`wintf` ほか。**本体（`areka`）には依存しない**（集めた層は配置・実行系・入力の上に乗る）
**Consumers**: `areka`（本番と、`test-support` つきの `[dev-dependencies]`）

### Parser Crate
**Location**: `/crates/areka-parsers/`
**Purpose**: 伺か資産（さくらスクリプト / surfaces.txt / balloon descript / ghost descript.txt）の**純粋パーサ群**（M1 の②parsers トラック・**2026-07-02 全モジュール実装完了**）。UI・COM 非依存。
**Modules**（foundation 2 ＋ parser 4）:
- `charset/` - **共通基盤**: BOM 読飛→冒頭 ASCII プリスキャン→charset 宣言/既定 encoding_rs 再デコード（全パーサー共通の入口）。説明書だけは `readme.rs` の `decode_readme` が読む（1 行目の `charset,` の指定を文字コードにし、文から除く）
- `kv/` - **共通基盤**: KV 読み込み（素朴 BTreeMap・後勝ち・trim）
- `sakura/` - さくらスクリプト emo2 subset→token（パターン確立元）
- `shell/` - surfaces.txt→SERIKO/2.0 subset 型付きモデル（四層 model←lexer←decode←parse）。分けた `surfaces***.txt` は `parse_files` が渡した順に 1 つの `Shell` へ続けて読む（ファイルを選んで開くのは `areka-emo-present` の `shell_target_surfaces_files.rs`）。別の型を返す読み手として、シェル内バルーンの箱 `parse_boxes`（`boxes.rs`）と `surfacetable.txt` の転記 `parse_surfacetable`（`surfacetable.rs`・`areka-P0-mcp-expression-table` 2026-10-04・MCP の `get_expression_table` が使う）
- `balloon/` - balloon descript→幾何＋フォント型付きモデル（descript＋画像別の後勝ち2層マージ）
- `package/` - `ghost/master/descript.txt` 起点の SHIORI/shell 2点マウント解決（`install.txt` は NAR 配置マニフェスト＝起動時不使用でスコープ外）。`readme_names.rs` は説明書のファイル名の候補と探す順（descript の `readme` の値の後に 9 つ）を持つ
**Pattern**:
- API: `pub fn parse(&str) -> Model`（**`Result` 無しの寛容パース**・未知は passthrough/`Raw` へ吸収）。**例外**: `package` は致命失敗3種（起点不在/読取不能/shell 不在）を `MountError` で観測可能化
- **parse は忠実な転記層**（範囲非展開・記述子保持）＝展開・実ツリー構築は下流のエンジン構築側
- 値型: NewType＋opaque inner＋read-only accessor、enum は `#[non_exhaustive]`（拡張シームのみ）、未指定は `Option`（`None` と `Some(0)` を区別）
- テスト: in-source `#[cfg(test)]`、ukadoc 準拠自前テスト主軸＋emo2 実 fixture スモーク・**過剰実装禁止**（emo2 使用分のみ）
**Dependencies**: `tracing`＋`encoding_rs`（意図的追加・承認済。外部パーサ非依存）

### Unified Property System Crate（sylphya）
**Location**: `/crates/areka-sylphya/`
**Purpose**: 「名前で引ける値」の**唯一の解決機構**（`areka-P0-sylphya` 2026-07-24 完了）。%フラット名前空間と点付きプロパティ木を**単一名前空間の 2 つの窓**として提供し、%環境変数解決器／専用永続ストア／`ShioriHostSink` プロパティストアの 3 箱分裂を解消した。
**Architecture**: **鍵の表が住み場所を決める KVS の口＋番人のアクター** — 鍵の表（`keytable.rs`）が鍵ごとに住み場所（速い値・メモリーの sqlite・ファイルの sqlite）を 1 つ決める。ファイルの sqlite は層（App／Ghost／Shell／Balloon）の置き場ごとに 1 つ（`sylphya.sqlite`）で、重ね読みはバルーン→シェル→ゴースト→アプリの順。接続は番人のアクターが 1 本だけ持ち、読みも書きも番人への問い合わせで通る。速い値だけは登録した取っ手から番人を通らずに読める（毎フレームの読みはここ）。番人のほかのアクターへ、同期の読みの経路から問い合わせる形は禁止（`PullSource` は待たない読み手に限る）。
**Modules**:
- `key.rs` - 正準 key `PropPath`／セレクタ 5 形パーサ（正準文字列化 `to_canonical_string()` が**唯一の権威**）
- `vocab/` - 語彙台帳（`flat.rs` 26 トークン／`dotted.rs` ルート枝 10＋汎用名 17＋SET 意味論＋記録用のサウンドプロパティ名 18（書き込みの仕分けは読まない）／`shiori_resource.rs` 159 項目）＝**完全語彙を第一級保持**し未導出は縮退シームで管理
- `keytable.rs` / `kvs.rs` / `fast.rs` - 鍵の表（`KEY_TABLE`・`rule_of`・`validate`）／KVS の口（`Kvs`・`KvsDirect`・`WriteOutcome`）／速い住み場所（`FastTable`・`FastValue`・`FastHome`・登録の表）
- `reader.rs` / `value.rs` / `asker.rs` - `SylphyaReader`（`resolve_flat`／`resolve_dotted`／`talk_snapshot`）と、問い合わせ元コンテキスト第一級
- `pull.rs` - 動く値の口（`PullShape`・`PullSource`・`SylphyaReader::register_pull`）。ほかのどの住み場所にも無い点付きの名前だけを、外から名前の形に登録した読み手に読まれた時に聞く。読み手は待たない・遅れない読み取りに限る（`mcp-scope-rect-property` 2026-10-23。窓の矩形の読み手は `crates/areka-session/src/ghost_session_scope_rect.rs`）
- `set_handler.rs` - 名前での書きを受け手へ渡す口（`SetHandler`・`SylphyaReader::register_set`）。名前の形に登録した受け手を、番人が鍵の表より先に呼ぶ。ゴーストの層のほかへの書きは受け手を呼ばずに断る。受け手は番人のスレッドで動くので、ほかのスレッドを待たず、sylphya を呼び戻さない（ツールチップの文字の受け手は `crates/areka-session/src/ghost_session_shell_tooltips.rs`）
- `guardian.rs` / `actor.rs` - 番人のアクターの受信の輪（起動・保留の列・失敗の中継）／`SylphyaMsg` envelope・**純関数中核 `apply`**（判断分岐を集約）・`spawn_sylphya`／`SylphyaPublisher`（`barrier()` で反映フェンス）
- `store/` - 層の記憶の sqlite（`backend.rs` の `StoreBackend`・`fs_backend()`／`locate.rs` 置き場→ファイルの名前／`schema.rs` 表の形と形の版／`read.rs` 重ね読み／`write.rs` 1 層 1 トランザクションの書き／`import.rs` 古い `sylphya.toml` の一度だけの取り込み）。**`rusqlite` を綴るのはここだけ**
- `persist/` - 型（`PersistScope`・`PersistKey`・`PersistFailure`・`PersistOutcome`）と型つきの包み・`format.rs`（取り込み用の TOML の読みだけ）・`withhold.rs`（読み取り専用の走りで書くのを控える旗）
**Dependencies**: **std・thiserror・tracing・toml（取り込みの読みだけ）・rusqlite・areka-actor のみ**（上流 areka クレートへの依存は**禁止**＝最下層規律。「消費者は backing を知らない」はこの依存方向から自動帰結）
**Consumers**: `areka-ghost`（結線・静的構成 publish・provider `SystemVarWiring::FromSylphya`）／`crates/areka` bin。`areka-kanade` は **sylphya へ依存しない**（`ResourceSink` クロージャで疎結合）

### Actor Convention Crate（areka-actor）
**Location**: `/crates/areka-actor/`
**Purpose**: エンジン非依存のアクター規約と薄いヘルパ群（**規約正本**）。並行モデル「機構=areka-actor／経路=kanade／結線=ghost」の**機構**。全エンジン（kanade/sakura/seriko/emo 等）が共有するアクター通信の原語を提供し、特定エンジンの知識を持たない。提供物は「規約＋薄いヘルパ＋UI 配送ブリッジ」までに限定し、共通トレイトによる actor framework 化（過剰抽象）は行わない。
**記録の捕捉の引き継ぎ**: `spawn_actor` は、親のスレッドで log-capture-kit の捕捉の窓が開いているときだけ、その窓（Dispatch）を子のアクターのスレッドへ引き継ぐ（印の型 `CaptureWindowMarker` を `downcast_raw` で問う・窓の外では何もしない＝本番の記録は変わらない）。log-capture-kit は `[dev-dependencies]` だけに置き、`[dependencies]` には置かない（`actor-thread-log-capture` 2026-10-31）。

### Engine Crates（⓪③④⑤＋talk 契約・固有名は roadmap のエンジン表参照）
- **`areka-ghost`（⓪・結線層）**: descript.txt 起点のマウント解決（`areka_parsers::package::resolve_with_shell`）を入力に、shiori 通信層（host-32 経由）・kanade・sakura・ticker を起動順に結線し、終了時は逆順で統括する最上位 owner。SHIORI4 の問い合わせ（`getproperty`／`setproperty`）・post・log の受け側 `GhostHostSink`（`host_request_sink.rs`）を持ち、SHIORI を止める手順で送り口を閉じる（`shiori4-host-requests` 2026-12-03）。シェルを探す決まり（エイリアス → ゴーストの中 → 最上位の `shell/`）は `catalog_shells.rs`、シェルの識別子と記憶のフォルダ名は `shell_id.rs` の 1 か所ずつに置き、記憶の置き場は `areka-runtime` の `shell_memory.rs` が決める（書式の基準は `doc/freeshell.md`）。台詞を MAKOTO の DLL へ通す鎖は、`makoto_wiring.rs`（使う DLL と文字コードの決め方・起動での組み立て）／`makoto_chain.rs`（ゴースト側 → シェル側の順に通す入れ物 `MakotoHost`・入れ替え・片付け）／`makoto_link.rs`（DLL 1 本のスレッドと状態）／`makoto_peer.rs`（相手の補助のプロセスとの往復）。補助のプロセスを起こす手順は `helper_launch.rs` に在り、SHIORI と MAKOTO の両方が通る。起動に差し込むものは `runtime_gate.rs` の `BootHooks` に欄を足す。
- **`areka-kanade`（③・conductor）**: **運行表（scheduling state machine）の正本**。ghost の boot/steady/close 各フェーズの運行判断。純粋状態機械＋アクターシェル＋メッセージ境界差し替えの三層構造。**sylphya へ依存しない**（`ResourceSink` クロージャで疎結合）。UI（右クリックメニュー）からの複数件の SHIORI リソース照会（`KanadeMsg::ResourceQuery`）は**運行状態機械を経ずにアクターの殻で答える**（`actor_resources.rs`）——会話できる状態（`Phase::Steady`）のときだけ往復し、起動・終了系列の固定の呼出順へ割り込まない。送出の許可表は 1 か所のまま。外からの台本とイベント（MCP の `sakurascript`・`raise_event`）は SSTP の 2 つの入口 `KanadeMsg::SstpSend`／`KanadeMsg::SstpNotify` で受け、運行表の `schedule/sstp.rs` が受け付けを決める。外から頼まれたイベントの名前（`EventId::Sstp`）は許可表を通らない（`areka-P0-mcp-kanade-tools` 2026-10-19）。SHIORI4 の post（`KanadeMsg::HostPost`）も殻が同じ 2 つの腕へ写す。`nobreak` の台本は待ちの列（`schedule/wait_queue.rs`）へ入り、今のトークの後に順に始まる。`Tag` 付きの post の結果は `OnHostComplete` で SHIORI へ知らせ、順の正本は出口の規則（`schedule/post_settle.rs`）（`shiori4-host-requests` 2026-12-03）。
- **`areka-sakura`（④・さくらスクリプト再生）**: SHIORI が返す Value を時間軸上で再生するエンジン＝`areka_parsers::sakura::parse` の `Instruction` 列から dola `CueSheet` へのコンパイラと、主のトークとパラレルの流れ（`\![parallel…]`）を時刻の順に進める置き場 `Playback`（`playback.rs`）。置き場は `areka-ghost` の配送（dispatcher）のスレッドで動き、トークごとのスレッドは持たない。途中で止めたときの中断位置（台本の先頭からの文字数）は `break_position.rs` が求め、`TalkDone::break_position` で渡す。再生制御そのもの（状態機械・horizon・broadcast）は **dola `cue` が唯一のエンジン**（dola 節参照）。
- **`areka-seriko`（⑤・SERIKO アニメ）**: サーフェス解決・状態・発行・構築・アクターを責務別モジュールへ分割。部品（element定義の子・pattern定義の先）の時計は `parts.rs` の `PartClocks`（スコープ × 部品の番号 × animation の番号・一番上の切り替えでは捨てない）で、コマは `PatternState` の部品の欄で運ぶ。interval の 3 語（`talk,数値`・`runonce`・`periodic,数値`）は抽選せず、「始めるか・何時に始まったことにするか」だけを `trigger.rs` の `Armed`（純関数と小さな状態）が決める（一番上の配線は `looper_trigger.rs`・部品は `parts_trigger.rs`。「再生中か」は開始の時刻で測る）。`+` でつないだ interval は、読み手（`areka-parsers` の `shell/interval.rs`）が始める語と印へ読み、表の 1 行の印 2 つ（`needs_bind`＝着せ替えが有効な間だけ・`once_first`＝先に 1 回）で同じ仕組みに乗せる（`table_combination.rs`）。着せ替えが有効になった時刻の控え・始め直し・命令の途中で消えたコマの戻しは `looper_bind.rs`、部品の門と時計を捨てる処理は `parts_drop.rs`（`seriko-interval-combinations` 2026-12-12）。文字が現れる時刻は、文字の層と同じ 1 本の関数（`areka_sakura::reveal::chunk_reveal_offsets`）で場所ごとに求め、字の行き先は文字の層と同じ型（`areka_emo_compose::TextRoute`）で決める。時計も起点も持たない。依存の向きは `table.rs` → `timeline.rs`／`trigger.rs`／`talk.rs` → `looper.rs`／`parts.rs` → `actor.rs`（2026-10-10・`areka-P0-seriko-trigger-intervals`）。pattern定義でアニメーションを呼ぶ語（start・stop・insert・alternativestart／alternativestop・parallelstart／parallelstop）は重ねず再生の働きとして受ける＝再生表のコマを描くコマと働きのコマに分けるのは `table_calls.rs`、働きのコマを予定の時刻の順に当てる純粋な係は `calls.rs`、その配線は一番上が `looper_calls.rs`・部品が `parts_calls.rs`（語の見分けの正本は emo-compose の `pattern_word.rs`・`seriko-pattern-calls` 2026-10-31）。公開 API は crate root の `pub use` re-export に集約（唯一の公開面）。
- **`areka-talk`（talk 契約 leaf）**: talk 授受契約の**物理正本**（`TalkId`／`StartTalk`／`TalkDone`／`TalkEndReason`／`TalkCommand`／`ChoiceWaiting`）。kanade（③）⇄ sakura（④）間契約の唯一の物理定義。**依存は `dola` だけ**・エンジン知識を持ち込まない。

### emo Render Engine Crates（⑥・三段直列＋テキスト層）
**Location**: `/crates/areka-emo-atlas/`・`/crates/areka-emo-compose/`・`/crates/areka-emo-present/`・`/crates/areka-emo-text/`
**Pattern**（三段直列チェーン・入力=(surface id, BindSet)・compose は描く計画を作り、絵を重ねるのは wintf の GPU（D2D）だけ）:
- **`areka-emo-atlas`（1/3・pure）**: 素材基盤層＝bake パイプライン。アトラス正本（premultiplied BGRA・`Placement` 解決済み `AtlasTable`）。**動く絵**（`areka-P0-animated-image-decode` 2026-10-05）: 静止画は `decode/wic_arm.rs`、APNG・動く WebP は `decode/image_arm.rs`（`image` クレートを使う唯一のファイル）。3 つの上限は `limits.rs`、上限越えを 1 枚へ縮める 3 段は `animated.rs`、2 枚目以降のコマは `AtlasTable::animation` で引く。アトラスに入れずに絵 1 枚を読む口は `load_picture`（メニューのサムネイルが使う・動く絵の上限は同じ）。
- **`areka-emo-compose`（2/3・pure）**: `areka-parsers::shell` の忠実転記モデル＋`AtlasTable` を入力に、面ごとの描く計画 `DrawPlan`（描く順の項 `PlanItem`・重ね方 `Mix`・`replace` の範囲・入れ子の面のまとめ）を作る純粋層（画素は持たない）。語 → 重ね方の写しは `draw_plan.rs` の `mix_of`、命令の段 → 項は `plan_mix.rs`。`base_image.rs` は**ファイル名の慣習だけで置かれた面の画像を「層 0 が空いているときだけ」土台として足す**（畳み込み `fold` の後に判定・新しい層の型は足さない）。**element定義の入れ子**（`areka-P0-surface-element-nesting` 2026-10-05）: 数字だけの欄の読み分け（`element_kind`）・参照の表（`NestTable`・今の絵に出ている部品を求める `visible_parts` は合成の再帰と同じ辺をたどる）・無い番号と循環の報告（`NestReport`）は `nesting.rs` の 1 か所、子の当たり判定の持ち込み（`HitRegions`）は `hit_import.rs`。pattern定義の描画メソッドの 8 語（アニメーションを呼ぶ 7 語と `move`）の見分けと相手の欄の読みは `pattern_word.rs` の 1 か所（emo-atlas の `manifest.rs` だけが語の写しを持つ）、着せ替え（`bind` 種）の描く手順を読み込みのときに 1 度だけ作るのは `bind_steps.rs`（`seriko-pattern-calls` 2026-10-31）。**大きさと不透明度**（`element-transform-draw` 2026-12-23）: `--scaling` の大きさと裏返しは `fit.rs` の `Fit` 1 つを外形・計画・当たりが共に使い（当たりの形の計算は `hit_map.rs`）、描いた絵の出どころと道筋は `origin.rs`、後から当てる変形・透過度・切り抜きは `look.rs` の `Look`、それを計画に当てる純粋な関数は `look_apply.rs`。**借り口**（`composite-shell` 2026-12-28）: 借りたサーフェスの持ち主と着せ替えの鍵の対応は `lenders.rs`、`\s` の鍵の表は `lent_keys.rs`、読み直しと切り替えの前後の番号の対応は `surface_renumber.rs`。割り当てた番号は読み込みのたびに変わるので、控えて持ち越すときは必ず `SurfaceRenumber` を通す。**キーフレーム**（`keyframe-definition` 2026-12-31）: `surfaces.txt` のキーフレームの行は `areka-parsers::shell` が `KeyframeText` に文字のまま転記し、値にするのは `keyframe/`（公開の口 `areka_emo_compose::keyframe`）。数・時間は `number.rs`、`target` と値は `values.rs`、再生のオプションと変形の中心は `play.rs`、定義は `definition.rs`、名前の表 `KeyframeTable`（合成を含む）は `table.rs`、行の参照を定義に解くのは `applied.rs`、サーフェスへの割り当ては `fold.rs`、記録の種類は `issue.rs`。使う側が受け取るのは `ShellKeyframes` で、`areka-emo-present` の `ShellTarget::keyframes()` か `EmoWorld::keyframes()` から引く。`surface(id)` が返す `SurfaceKeyframes` は `own`・`elements`・`animations` を持ち、当てる定義の並び `TargetKeyframes` の 1 件（`AppliedKeyframe`）が `KeyframeDef` と `PlayOptions` を持つ。**キーフレームの動き**（`element-keyframe-motion`・2027-01-02）: 置き場は `motion/`（公開の口 `areka_emo_compose::motion`）。席の動きの全部を持つ `ShellMotions`（中はスコープごとの台帳）は `ledger.rs`、dola の `DolaRuntime` を使う再生は `playback.rs`、値の重ね方は `layer.rs`、相手の見分けと変形の中心は `place.rs`、余白の見積もりは `margin.rs` と `span.rs`、描き直す時刻を選ぶための見え方の変わりの見積もりは `sight.rs`、使えない値の記録は `issue.rs`。時計は読まず、時刻・1em・絵が見えているかは呼び手が引数で渡す。
- **`areka-emo-present`（3/3・提示段）**: `DrawPlan` を `draw_nodes.rs` の `DrawNodes` で wintf の節（`VisualDrawContent`・まとめの `VisualGroup`・矩形の切り抜き）へ写し、GPU が描く。頁の絵は `gpu_atlas.rs` の `GpuAtlas` が装置ごとに 1 度だけ上げる。当たりは描画面の入れ物の 1 画素の α を読む（`HitTest::surface_alpha()`・128 未満は当たらない）。画面の外で原寸に描く口（`--offline-dump`・`dump_surface`・WARP のテスト）は `offscreen.rs` の `OffscreenRenderer` で、答えは `ComposedSurface`（乗算済み BGRA）。`presenter/show.rs` の `apply_show` が単一漏斗（k 導出・計画/キャッシュ・節の同期・当たりの ID の描き先・可視化）。後から当てる値だけが変わったときは、`presenter/looks.rs` の `set_target_looks` が表示中の計画に値を当てて節だけを写し直す。外形からはみ出した絵を見せる余白は `presenter/overflow.rs` の `set_target_overflow` で渡す（上限に収めた値が返る・渡さなければ 0）。**`shell_target.rs` がシェルのフォルダの読み込みの権威**（`areka-P0-shell-implicit-surface` 2026-09-20）: `surface<数字>.png` の名前判定はバルーンの面と**同じ 1 つの実装**（`image_name::face_digits_of`・拡張子の並びを呼び手が渡す＝シェルは `.png` だけ・バルーンの面と印は `.png` と `.webp`）を接頭辞違いで呼ぶ。fs を触るのは `load_shell_target` だけで、核 `build_shell_target` はメモリ上で通せる。 **合成シェル**（`composite-shell` 2026-12-28・書き方は `doc/composite-shell.md`）: `surfaces.txt` がほかのシェルを借りるときだけ、`shell_weave.rs` とその子（読む `_read`・番号 `_number`・写す `_copy`・上書き `_override`・画像 `_picture`・表 `_tables`・絵の組 `_sets`・記録 `_log`）が、読み込みの中で借りたサーフェスを 1 つのシェルへ写す。相手のフォルダは `shell_locator.rs` の `ShellLocator` に尋ねる（実装は `areka-runtime` の `shell_locator.rs`、探す決まりは `areka-ghost` の `catalog_lender.rs`）。 **バルーンの印**（`balloon-scroll-arrows` 2026-10-31）: `balloon_marker.rs` が印の族（スクロールの矢印・クリック待ち）の名前の連鎖と番号ごとの絵の選びを持ち、`balloon_definitions.rs` が読み込みの時に 1 度だけ、スコープのバルーンの面ごとの定義（面の設定ファイルを重ねたモデルと矢印の絵）を束ねる。
- **記録を出す場所の型（emo 三段共通）**: 純粋な核（名前判定・土台の決定・核の組み立て）は fs にも記録にも触れず、**事実を戻り値（`…Report`）に載せるだけ**。`info!`／`warn!`／`error!` を出すのは **fs を触る入口 1 か所**で、読み込み 1 回につき 1 度だけ出す。
- **`areka-emo-text`（テキスト層）**: バルーン文字レンダリング（spec 名は `areka-P0-emo-text-layer`・atlas/compose/present の単一トークン命名に倣う）。
  **主要ファイルと接続**（`areka-P0-text-decoration-canon` 2026-09-13 と `areka-P0-emo-text-file-split` 2026-10-03 の分割後・接続はいずれも親ファイル内の `#[path = "…"] mod` 宣言＝`lib.rs` の `pub mod` は親だけを並べる）:
  - `draw.rs`（COM 層のファサード＝`ResolvedFont`／`DirectionRecipe`／`create_text_format`）＋ `draw_metrics.rs`（文字送り幅の計測 `DWriteMetrics`）／`draw_line_store.rs`（行レイアウトの保持庫 `LineLayoutStore`）／`draw_catalog.rs`（フォント候補列の解決 `FontCatalog`）
  - `layout.rs`（配置の入口 `LayoutEngine`・公開の型・見える範囲 `visible_window`）＋ `layout_line_ops.rs`（行を閉じる・区間の送り幅合計・カーソル座標の解決）／`layout_styled.rs`（装飾込みの配置の入口・行内最大の大きさ）／`layout_scan.rs`（走査の本体 `layout_inner`・走査の状態 `Scan` と改行・`\_l`・最終行の腕・行を閉じる仕上げ）／`layout_scan_glyph.rs`（`layout_scan` の子・文字の配置の腕）／`layout_scan_typeset.rs`（`layout_scan` の子・禁則の計画に従う配置の腕）
  - `viewbox.rs`（送りの計画 `ScrollPlanner` と描き直しの型）＋ `viewbox_diff.rs`（描き直す範囲の導出）
  - `state.rs`（表示状態 `TextLayerState`・スコープの状態 `ActorTextState` の型定義）＋ `state_decoration.rs`（両者の装飾まわりの実装＝所有外キーの保持 `unowned_vocab`・戻す操作 `reset_decoration`）
  - `viewbox_draw.rs`（描画実行 `ViewboxExecutor`）＋ `viewbox_draw_plan.rs`（縮退判定・全域更新・計画の不整合報告）／`viewbox_draw_decoration.rs`（装飾の区間切り出しと範囲指定 `apply_font_ranges`）／`viewbox_draw_render.rs`（装飾つきの描画 `render_styled` と描画の補助）
  - `actor.rs`（アクターシェル＝型・指令の振り分け `apply_cue`・読み口・起動）＋ `actor_decoration.rs`（背景色の受け口・2 層の差し込み）／`actor_attach.rs`（登録と再追従）／`actor_present.rs`（1 コマの描画の流れ `present_frame`）／`actor_arrange.rs`（折り返しの道を選び、字を行に並べる `arrange_lines`）
  - 禁則とぶら下げ（`text-typesetting` 2026-12-27・バルーンのキー `line_break`・`hanging_punctuation`・どちらも既定は無効）: 純粋な `kinsoku.rs`（字の分類と切れ目の表）＋ `typeset_plan.rs`（字の列から単位と文節の列を作る計画 `TypesetPlan`）。`TextItem` の種類を足す spec は `typeset_plan.rs` の `collect_run` に腕を足す
  - 字の現れ方（フェード）: `reveal_fade.rs`（現れ方 `RevealMode` と台本・キーの読み・純粋・`lib.rs` の `pub mod`）＋ `state_reveal_fade.rs`（字ごとの現れ方と不透明度 `RevealSchedule::fading`／`opacity_of`・`state.rs` の子）／`viewbox_fade.rs`（行の鍵の不透明度の欄・`viewbox.rs` の子）／`actor_fade.rs`（場所ごとの既定と行ごとの不透明度・起こしの口 `gate_time`・`actor_present.rs` の子）／`viewbox_draw_fade.rs`（見分けの筆・焼き分けと絵の覚え・`viewbox_draw.rs` の子）
  - 新規の純粋モジュール `look.rs`（1 文字に効く見た目 `TextLook`・2 層 `LookLayers`・装飾の表・`\f` の値の状態機械）／`color.rs`（色指定の解析と無効表示の混色）
  - スクロールの矢印と手動の送り（`balloon-scroll-arrows` 2026-10-31）: 純粋な `scroll_marker.rs`（場所ごとの手動の位置 `PlaceScroll` と送りの規則・見える範囲 `window_for`・矢印の出る条件と置き場）＋ `actor_scroll.rs`（actor の子・実行時の口 `scroll_manual_at`／`wheel_at`／`has_hidden_lines_at`／`forget_manual_at`／`forget_manual_of`・描き直しはせず次のフレームの提示に任せる・記録の出所は `areka_emo_text::actor::scroll`）＋ `marker_surface.rs`（actor の子・印の面を窓の子として文字の面の手前に挿し、矢印を描いて当たりのマスクを焼く・Windows の束縛を使うので純粋層の外）
  - 押し出される行の薄れ（`balloon-scroll-fade` 2026-12-11・バルーンのキー `text_scroll_out`・既定は無効）: 純粋な `scroll_fade.rs`（キーの読み・不透明度・送りの段 `PushStep`／押し出しの許し `PushPermit`／`ScrollOutFrame`・押し出しの時刻 `push_cause`）＋ `viewbox_draw_scroll_fade.rs`（薄れの台帳 `ScrollFades`・押し出された行の節を命令の列ごと凍らせて節の不透明度だけで薄れさせる・`viewbox_draw.rs` の子）＋ `actor_scroll_fade.rs`（actor の子・前のフレームの控えと許し・全部の放しの事実を作り、提示の場所ごとに同期へ渡す）。行の節の同期 `viewbox_draw_nodes.rs` が台帳を持ち、起こしの口 `actor_fade.rs` の `gate_time` が台帳を直に読む
  - 絵の使い回し（`emo-text-color-glyph-reuse` 2026-12-25）: `viewbox_draw_pictures.rs`（World に 1 つの置き場 `PictureStore`。字の絵の覚え・行やフェードの絵の控え・字形の種類の表と、全部の場所の合計の上限。描き手は場所ごとの取っ手 `LayerPictures` で借りる）＋ `viewbox_draw_glyph_reuse.rs`（色つきの字形の鍵・インクの測り・焼き・置いてよいかの判定・`viewbox_draw_glyphs.rs` の子）。命令の列が参照する控えの絵は、節の部品が札を持つ間は貸さない。**行の見た目を変える入力を足すときは `LineKey` に、縁の画素が描き先の寸で変わる描きを足すときは `LineDraw::needs_exact` に入れる**
  - 純粋層の字面検査（`windows` 系 crate 非依存）の走査対象は `lib.rs` の `PURE_SOURCES`、`@` 前置禁止の走査対象は `draw_format_metrics_tests.rs` の `DRAW_FACADE_SOURCES`——どちらも手保守の一覧だが、**`src/*.rs` の実ファイル集合と突き合わせる検査が両方に付いている**（`lib.rs::every_source_file_is_either_scanned_or_explicitly_excluded` と `draw_format_metrics_tests.rs::draw_facade_sources_cover_every_draw_production_file`）。新設したファイルはどちらかの一覧（純粋層なら `PURE_SOURCES`、そうでなければ `SOURCES_OUTSIDE_THE_PURE_SCAN`）へ載せるまで赤になる。

### NAR Container Crate（areka-nar）
**Location**: `/crates/areka-nar/`
**Purpose**: `.nar`（ゴースト／バルーンの配布アーカイブ）を読んでベースウェアの根へ入れる**本番**クレート（`areka-P0-nar-install` 2026-09-18）。コンテナ読取・エントリ名の検証と復号・`install.txt` の解釈・原子的な展開と拒否語彙。
**Modules**: `container.rs`（EOCD と中央ディレクトリの読取・伸長）／`crc32.rs`／`names.rs`（汎用目的ビット 11 による復号とパス安全性）／`manifest.rs`（`install.txt`）／`plan.rs`・`install.rs`（作業フォルダで組んでから入れ替える 2 段）／`error.rs`（拒否語彙）
**Dependencies**: `areka-parsers`（`install.txt` の文字コード判定と行分解）・`encoding_rs`・`miniz_oxide`（伸長のみ）・`thiserror`・`tracing`
**規律**: 書き込み側（圧縮）の API は呼ばない——`src/lib_tests.rs` が本番ソースの字面で見張る（`tech.md` の `miniz_oxide` 登記を参照）。

### Update Engine Crate（areka-update）
**Location**: `/crates/areka-update/`
**Purpose**: ネットワーク更新の**本番**クレート（`areka-P0-update-engine` 2026-09-23）。更新定義ファイル（`updates2.dau`／`updates.txt`）を読み、ローカルの木との差分を MD5 で導き、要るファイルだけを取得・照合してファイル単位で置き換える（失敗したら置いた分を元へ戻す）。`delete.txt` による削除も同じ一周で行う。入口は `run` 1 つで、呼び出し側（`areka-P0-network-update`）は `run`・`WinHttpFetch`・`Progress`・`UpdateOutcome`・`UpdateError` だけを使う。
**Modules**: `lib.rs`（入口と記録）／`error.rs`・`outcome.rs`（失敗と結果の語彙）／`fetch.rs`（取得口の trait）・`winhttp.rs`（その本物の実装）／`urlpath.rs`（パスのパーセント符号化の判定・復号・符号化）・`paths.rs`（定義の相対パスとローカルパスの橋渡し）／`md5.rs`（CNG で MD5）／`manifest.rs`（定義ファイルの読み手）・`diff.rs`（差分）／`work.rs`（作業フォルダ）・`commit.rs`（確定と戻し）・`delete.rs`（`delete.txt`）。テストは各ファイルの隣の `*_tests.rs`（`testkit.rs` はテスト専用の部品）
**Dependencies**: `encoding_rs`・`thiserror`・`tracing`・`windows-core`（Win32 の WinHttp・Cryptography は自分の非公開の束縛で呼ぶ）。外部クレートの追加は 0（`tech.md` の登記を参照）。`areka-nar` の部品は使わない（考え方と語彙だけを写す）
**規律**: 本番ソースで記録（`tracing::`）を綴るのは `lib.rs` だけ・失敗の記録（`tracing::error!`）は 1 か所、WinHTTP の API を綴るのは `winhttp.rs` だけ、`unsafe` を綴るのは `winhttp.rs` と `md5.rs` だけ——`src/lib_tests.rs` が本番ソースの字面で見張る。本物のネットワークを通すテストは `#[ignore]`（`winhttp_real_tests.rs`）で、常時テストは偽の取得口で回す。

### MCP Server Crate（areka-mcp）
**Location**: `/crates/areka-mcp/`
**Purpose**: MCP サーバの受け口の**本番**クレート（`areka-P0-mcp-server-core` 2026-10-03）。`127.0.0.1` の 1 ポート（環境変数 `AREKA_MCP_PORT`・未設定は 9801 → 9821 の早い者勝ち、どちらも使用中なら隣の 9802 → 9822 … 9810 → 9830 の計 20 候補で最初に束ねた 1 つ・番号を指定したらその 1 つだけ・`0` は待ち受けない）で Streamable HTTP（`/api/mcp/v1`）と登録案内（`/api/mcp/help`）を待ち受け、JSON-RPC の解釈は rmcp に任せる。areka が持つのは待受・`Origin`／`Host` の検査・振り分け・help・ツールの登録口と、SSP 2.9.05 と同じツール 10 本の入り口（`areka-P0-mcp-tool-entrances` 2026-10-03＝定義の逐語・引数の検査・アプリ本体への橋）と、その後ろに続ける areka 独自のツール（`areka-P0-mcp-author-tools` 2026-10-08＝`check_script`・約束の正本は `doc/ssp-mcp/areka-tools.md`）・`set_property`・`wait_user_response`（利用者の応答の履歴を読む・同じ正本）・`query_shiori`（`X-MCP-PassThru-*` のヘッダを付けてイベントを送り、応答の同じ名前のヘッダを返す・同じ正本）。`fn main()` が `areka_mcp::tools::all_entrances(REPLY_WAIT)` で組んだ 14 本の登録表を `areka_mcp::start(…)` へ渡して取っ手を持ち、`Drop` で畳む。ツールの中身はアプリ本体の `crates/areka/src/mcp/`（毎フレーム汲む系・`ghost_name` の解決・ツールごとの処理）が持つ。
**Modules**: `lib.rs`（公開面の re-export）／`port.rs`（ポートの候補の列＝`DEFAULT_PORTS`・`FALLBACK_STEPS`・`candidates_from_env_value`・`read_port_candidates`）／`gate.rs`（`Origin`／`Host` の検査・純粋）／`help.rs`（案内のページ）／`registry.rs`（ツールの登録口 `ToolRegistry`・rmcp の型を含まない）／`handler.rs`（rmcp の `ServerHandler`・引数の検査を呼んで `-32602` に・形の合わない `params` を `-32602` に・`tools/list` は登録順）／`check.rs`（inputSchema に照らした引数の検査・純粋）／`tools/`（`mod.rs`＝10 本の表 `TABLE`〔SSP の並び〕・独自のツールの表 `OWN_TABLE`・`ToolCall`・`entrances`（10 本）・`all_entrances`（10 本＋独自）・1 行を登録する `register_row`・`REPLY_WAIT`、`bridge.rs`＝`ToolRequest`・`ReplyTo`・`Pending`・送って待つ `call`、`outcome.rs`＝結果の 4 つの形、ツールごとの 10 ファイル＝定義の逐語 `DEFINITION`・`Args`・`parse`、独自のツールの `check_script.rs`＝定義・help の 1 行 `SUMMARY_JA`・診断の種類 `Kind`・`Diagnostic`・結果の組み立て `render`、`set_property.rs`・`wait_user_response.rs`＝同じく独自のツールの定義・引数の検査、`query_shiori.rs`＝定義・引数の読み取り・答えの本文 `render`）／`dispatch.rs`（HTTP の振り分け）／`server.rs`（待受と取っ手 `McpServer`）。テストは隣の `*_tests.rs`（`port_tests.rs`・`gate_tests.rs`・`help_tests.rs`・`registry_tests.rs` と、実ソケットの `server_tests.rs`・`server_protocol_tests.rs`・`server_gate_help_tests.rs`）。`testkit.rs` はテスト専用の部品（手書きの HTTP/1.1 クライアント）
**Dependencies**: `areka-actor`（ワークスペース内はこれだけ＝wintf・kanade・ghost を知らない葉）・`rmcp`・`tokio`・`tokio-util`・`hyper`・`hyper-util`・`http-body-util`・`tower-service`・`serde_json`・`tracing`（`tech.md` の登記を参照）。依存の向きは `areka` → `areka-mcp`、`areka` → `areka-mcp-bridge`、中継 `areka-mcp-bridge` → `areka-mcp`（定数と表を読むだけ＝`SERVER_NAME`・`SERVER_VERSION`・`INSTRUCTIONS`・`tools::all_specs` など。下の「MCP Bridge Crate」）
**規律**: 公開面（`lib.rs`）に rmcp・tokio・hyper の型を出さない。tokio は `spawn_actor("mcp", …)` のスレッドの中の `current_thread` 1 本だけ。rmcp の `ServerHandler`／`ToolRouter` を使うのは `handler.rs` だけ、HTTP の状態コード（`StatusCode`）と rmcp の `StreamableHttpService` を使うのは `dispatch.rs` だけ。本番のツールは `tools::all_entrances` の 14 本（SSP と同じ 10 本＋`check_script`・`set_property`・`wait_user_response`・`query_shiori`）。`entrances` は 10 本のまま変えない。SSP と同じ 10 本の中身を作る spec は `tools/` と `crates/areka/src/mcp/` の自分のツールのファイルだけを書き換え、共有ファイル（`handler.rs`・`check.rs`・`tools/{mod,bridge,outcome}.rs`・`mcp/{mod,resolve}.rs`）は触らない。独自のツールを足す spec は `doc/ssp-mcp/areka-tools.md` の「⑹」の手順のファイル（`tools/mod.rs`・`handler.rs`・`mcp/mod.rs` を含む）を触るので、互いに同じウェーブに置かない（roadmap の「MCP の 3 段目の約束」）。`log-capture-kit` は `[dev-dependencies]` だけ。テストは OS が選んだ番号（`start(&[0], …)`・先に占めた番号の次に 0 を置く `start(&[taken, 0], …)`、または `127.0.0.1:0` で先に占めた番号）か空の列 `start(&[], …)` だけを使い、既定の 9801・9821（と隣の候補）を掴まない。

### MCP Bridge Crate（areka-mcp-bridge）
**Location**: `/crates/areka-mcp-bridge/`（SSP の `mcp.exe` との差の記録は `/doc/ssp-mcp/bridge-diff-areka.md`・開発者の机へ置く道具は `/tools/mcp-bridge-install.ps1`）
**Purpose**: Claude Desktop 向けの**中継の exe**（`areka-P0-mcp-stdio-bridge` 2026-10-11・SSP の `mcp.exe` 相当）。中継の exe `areka-mcp-bridge.exe` と `areka.exe --mcp-bridge` は同じ中継（`areka_mcp_bridge::exe`）を呼ぶ。Claude Desktop は設定に `command` で起こすサーバーしか書けないので、Desktop が子プロセスとして起こし、標準入力の 1 行 1 要求を 127.0.0.1 で待ち受ける areka の MCP の受け口（`/api/mcp/v1`）へ中身のまま届け、答えを標準出力の 1 行で返す。areka は候補 20 個（受け口と同じ並び）から名乗り `areka-mcp-server` で見つける（SSP などほかの相手は飛ばす）。`AREKA_MCP_PORT` で 1 つに絞れ、`0` は「探さずにエラーで答える」。areka が居ないときの最初の問い合わせと `tools/list` は、控え（前に areka から受け取った答えの写し）→ 組み込みの答え（`areka-mcp` と同じ表から組む）の順で答え、ツールの呼び出しだけエラー。要求のたびに探し直す。**lib と bin を持ち、本体 `crates/areka` は `src/cli/bridge.rs` から lib の `exe` を呼ぶ**・`publish = false`。中継の exe は配布 zip の最上位に `areka.exe` と並べて入れ、MSIX には入れない（`tools/package.ps1`。MSIX 版では起動用の別名 `areka.exe` に `--mcp-bridge` を付けて起こす）。記録は標準エラーだけ（標準出力は MCP の行だけ）・窓は出さない（`windows_subsystem = "windows"`）。
**Modules**: `main.rs`（exe の入口。`exe::init_log` と `exe::run` を呼ぶだけ）／`exe.rs`（中継のプロセスの外側＝`init_log`・`run`。`current_thread` の tokio 1 本・記録の絞りの既定 `info,rmcp=error`・標準入力が閉じて 6 秒で見切る）／`config.rs`（`AREKA_MCP_PORT` と控えの置き場＝`AREKA_PROFILE_DIR` が在ればその下、`areka.exe` が隣に在れば areka の記憶の置き場の下の `mcp-bridge`〔zip の形は隣の `profile\areka\mcp-bridge`・書ける根を使う形は `<書ける根>\profile\areka\mcp-bridge`〕、無ければ `%LOCALAPPDATA%\areka\mcp-bridge`。`areka-P0-user-data-root` 2026-10-17。中継は置き場を決めるだけで、作らず写さない＝`bridge-store-user-root` 2026-10-30: 環境を読むのは `from_env` の 1 か所〔`LOCALAPPDATA` も 1 回だけ読む・隣に `areka.exe` が在るときだけ `probe`〕→ `Config::from_inputs` が `areka_user_data::locate_app_profile` の答え `AppProfile`〔`Ready`／`RootMissing`／`MigrationPending`／`Unlocatable`〕を取る → `from_values`〔I/O なし・控えを置くのは `Ready` の置き場の下だけ。ほかの 3 つは控えなしで動き、その理由を 1 件記録する〕→ 最後に `redirect::report(redirect::observe(..))` が `%LOCALAPPDATA%` の下への書き込みが Store 版のアプリの箱へ回されているかを 1 回だけ記録する）／`redirect.rs`（箱へ回されているかの見立て＝控えのフォルダの最終の場所を OS に尋ね、本当の `LOCALAPPDATA` の下に解けるかで決める・何も作らず書かない・回されていれば 1 件、分からなければ 1 件、回されていなければ 0 件）／`stdio.rs`（1 行 1 要求の輸送 `LineTransport`・行の形のエラー `-32700`／`-32600`）／`http.rs`（rmcp の `StreamableHttpClient` を満たす自前の HTTP の送り手 `OwnHttp`・接続ごとに名乗りを確かめる・書く前か後かの読み分け）／`scan.rs`（候補を順に確かめて `Link` を立てる）／`cache.rs`（控えの読み書き・一時ファイルからの置き換え）／`errors.rs`（Desktop へ返すエラーの文）／`service.rs`（rmcp の `Service<RoleServer>`＝届ける・居ないときの答え `Bridge::absent`〔`ping` → 控え → 組み込み → エラー〕・送る前の失敗の 1 回だけの送り直し）。テストは隣の `*_tests.rs`（置き場を決める道を本物のフォルダで確かめる `config_prepare_tests.rs`・箱の見立ての `redirect_tests.rs` を含む）と、建った exe を通す `tests/exe_test.rs`（中身は `tests/common/exe_cases.rs`。`areka.exe --mcp-bridge` を通す `crates/areka/tests/mcp_bridge_exe_test.rs` も同じファイルを読む）、本物の受け口と突き合わせる `tests/real_receiver_test.rs`。偽の受け口は `tests/common/fake_server.rs`（`lib.rs` の `cfg(test)`・`exe_cases.rs`・`real_receiver_test.rs` が同じ 1 ファイルを読む）
**Dependencies**: `areka-mcp`（定数と表を読むだけ＝`PORT_ENV`・`candidates_from_env_value`・`SERVER_NAME`・`SERVER_VERSION`・`INSTRUCTIONS`・`MCP_PATH`・`tools::all_specs`。受け口を起こす `start` は本番では呼ばない）・`areka-user-data`（控えの置き場を areka と同じ判断で決める＝`probe`・`locate_app_profile`・`AppProfile`。作る・写す `establish` は呼ばない。環境変数の名前 `AREKA_PROFILE_DIR` は中継が自前の同名の定数 `PROFILE_DIR_ENV` で持つ。下の「User Data Crate」）・`rmcp`（受け口と同じ `=` の版・機能は `server`・`client`・`transport-streamable-http-client`）・`tokio`・`futures`・`http`・`httparse`・`sse-stream`・`serde_json`・`thiserror`・`tracing`・`tracing-subscriber`（`tech.md` の登記を参照。どれも `Cargo.lock` に既に在った版）
**規律**: ⑴ テストは机の本物の番号（9801〜9830）と `%LOCALAPPDATA%` に触れない。exe を起こす口は番号（0 か自分で取った番号）と控えの置き場（`target\` の下）を必須の引数に取る。⑵ 受け口の最初の答え（`initialize` の結果）に「できること」や欄を足す spec は、中継の `service.rs` の `builtin_info` にも足す（足し忘れは `real_receiver_test.rs` の `built_in_answers_equal_the_answers_of_the_real_receiver_in_all_five_versions` が赤にする）。ツールを足す・定義を変えるだけなら中継のコードは直さない（同じ表から組む。ただし配った後の机では、中継の exe を入れ替えるまで古い一覧のまま）。⑶ areka の受け口が応答を SSE で返すようになる spec は、`OwnHttp` を SSE に対応させる（今は「JSON でない応答」のエラーにする）。areka が取り消しを聞くようになったら、Desktop の番号を `Link` の番号に直して届ける（今は `notifications/cancelled` を届けない）。⑷ `areka_mcp::tools::REPLY_WAIT` より長く待つツールを足すときは、中継の応答の上限も見直す（比べるテストが赤になる）。⑸ rmcp の版を上げるときは、中継のテストも全部通す（`tech.md`）。Claude Desktop の側の振る舞い（窓を閉じても終了しない・中継を 2 つ起こす・Store 版は控えを自分のパッケージのフォルダへ回す）は `completed/areka-P0-mcp-stdio-bridge/verification/signoff.md`。⑹ 中継の exe が変わる変更（このクレート・依存先の `areka-mcp`／`areka-user-data`・rmcp の版）を入れてビルドし直したら、そのたびに `tools/mcp-bridge-install.ps1` で開発者の机の `AREKA_MCP_HOME` へ置き直す（`tech.md` の rmcp の項）

### User Data Crate（areka-user-data）
**Location**: `/crates/areka-user-data/`
**Purpose**: 書ける根（利用者ごとの置き場・既定 `%LOCALAPPDATA%\areka\`・`AREKA_USER_ROOT` で替えられる）を使う形の判断・場所・areka の記憶の置き場と、ゴースト・シェル・バルーンの記憶の根の組み立て（`profile_areka_root`）と、その手続き（書ける根を作る・隣の記憶の引き継ぎ・木を半端なく写す）を、areka 本体と中継 `areka-mcp-bridge` が共有する**葉の本番クレート**（`areka-P0-user-data-root` 2026-10-17）。プロセスが MSIX 版の起動かの判定（自分のパッケージの package identity を持つか）もここで行う。MSIX 版の起動の形は、絶対パスの `AREKA_USER_ROOT` → パッケージ専用のフォルダ（`LocalState`）→ 使えない（起動を止める）の順で決まり、控えと書けるかは見ない。zip 版の起動の形は `AREKA_USER_ROOT` → winget の控え（入れ先の `Areka.Areka.Portable_<出どころ>.db`）→ 実行ファイルのフォルダに書けない、の順で決まる。プロセスに 1 つの形を覚える・並びへ差し込む（`AREKA_ROOT` の扱いを含む）・写す判断は areka の側（`crates/areka-session/src/roots/user_root.rs`）が持つ。
**Modules**: `lib.rs`（定数・型・形の判断 `decide`〔純粋〕・記憶の置き場 `app_profile_dir`〔純粋〕・記憶の根の組み立て `profile_areka_root`〔純粋・フォルダを作らない〕）／`establish.rs`（見分け `probe`〔薄い I/O〕・1 プロセス 1 回の準備と引き継ぎ `establish`・記憶の置き場を作らず写さずに見つけるだけの `locate_app_profile`〔答えは `AppProfile`・中継が使う・`bridge-store-user-root` 2026-10-30〕・書けるかの確かめの唯一の部品 `open_dir_for_add`〔「物を足す」権限でハンドルを開いて閉じるだけ・何も作らない・`areka-P0-write-failure-notice`〔2026-10-17 着地〕の `crates/areka-session/src/write_failure.rs` も自前の確かめを作らずこれを呼ぶ〕）／`copy.rs`（`copy_tree_atomic`＝`.copy-work` の作業フォルダで組んで `rename`・半端を残さない）／`package.rs`（package identity を OS に聞く・判定して記録する・専用のフォルダの場所を組む）／`within.rs`（「同じか、その下か」の比べ）／`bindings.rs`（非公開の生成物・指示書は `crates/tool-bindings/src/areka-user-data.txt`）。テストは隣の `lib_tests.rs`・`establish_tests.rs`・`establish_readonly_tests.rs`・`establish_locate_tests.rs`・`establish_package_tests.rs`・`package_tests.rs`・`within_tests.rs`・`copy_tests.rs`。実機で判定の事実を並べて出す道具は `examples/package_facts.rs`
**Public API**: 定数 `USER_ROOT_ENV`・`PROFILE_DIR_ENV`・`WINGET_MARKER_PREFIX`・`USER_ROOT_DIR_NAME`・`COPY_WORK`／型 `Writability`・`Signals`・`UserRootOrigin`・`UserRoot`・`Reason`・`Unlocatable`・`UnusableRoot`・`Decision`・`Layout`・`AppProfile`・`PackageRun`・`ZipWhy`・`PackageIdentity`・`IdentityAnswer`・`CopyStats`・`CopyError`・`CopyDone`／関数 `decide`・`app_profile_dir`・`profile_areka_root`・`probe`・`establish`・`establish_readonly`・`establish_readonly_from`・`locate_app_profile`・`readonly_app_profile_dir`・`usable_profile_env`・`open_dir_for_add`・`copy_tree_atomic`・`detect_package_run`・`read_identity`・`package_data_dir`・`is_same_or_below`
**Dependencies**: `std`・`tracing`・`windows-core` と非公開の束縛だけ（記録の文は ASCII＝中継が標準エラーへ出すため）・`publish = false`。dev は `temp-path-kit`・`log-capture-kit`。ワークスペース内の本番 crate への依存は 0。依存の向きは主に `areka-user-data` → `areka_session::roots::user_root` → 呼び手（`boot_config`・`roots`・`menu`・`install`・`update`・`session`）で、`areka-session` の `boot_config.rs`（`app_profile_dir`・`PROFILE_DIR_ENV`）と `areka-session` の `roots/resolve.rs`（型 `UserRoot`・`UserRootOrigin`）は `areka-user-data` を直に使う。中継は `areka-mcp-bridge` → `areka-user-data`。記憶の根は `areka-placement`・`areka-ghost`・`areka-session`（本番）と `areka-runtime`（`test-support` とテスト）が `profile_areka_root` を直に使う
**規律**: テストはプロセスの形（`areka_session::roots::user_root::layout()`）や本物の `%LOCALAPPDATA%` に頼らず、値を組んで判断の関数を直接呼ぶ（写しと引き継ぎの根は `target\` の下）。

### areka-shiori Crates（SHIORI DLL を別プロセスで抱えるブリッジ・3クレート＋試験用 DLL）
**Location**: `/crates/areka-shiori-host-ipc/`・`/crates/areka-shiori-client/`・`/crates/areka-shiori-host/`
**Purpose**: x64/arm64 の areka から SHIORI DLL（emo2 の 32bit `pasta.dll`・x64／arm64 の DLL）を別プロセスの helper で駆動するブリッジ。descript.txt の `shiori` から接尾辞つきの DLL（`.x64.dll`・`.arm64.dll`）を先に選び、その機械の種類の helper（`areka-shiori-host.{x86,x64,arm64}.exe`・`HelperSet` が名前を持つ）で読む。`shiori_get_api` を持つ DLL は SHIORI4 の C ABI（v4）か v3 互換で読む（`shiori4-api` 2026-12-03 完了。M1 ①shiori トラック・`areka-P0-host32-ipc` 2026-07-02 完了）。
**Pattern**（ターゲットを **crate 境界で分離**＝`cfg` 分岐回避）:
- `areka-shiori-host-ipc` - プロトコル定義（bytes-over-wire・両側共有）
- `areka-shiori-client` - x64＋arm64 側ホスト。`shiori2.rs` が SHIORI/2.x の書き方（読み込みの直後の版の確かめ・2.x の要求への組み替え・`Sentence`／`String` の答えの読み）を持ち、`Shiori3Client` が接続の版で書き方を選ぶ（`shiori2-protocol` 2026-10-24 完了・表は `doc/compat-architecture.md` §8）。`makoto.rs` が MAKOTO/2.0 の要求の組み立てと応答の読みを持つ
- `areka-shiori-host` - helper 実行体（x86・x64・arm64 で建つ・`wintf-winmsg-executor` の message pump 上）。lib の `run` で試験のプロセスからも回せる
- `areka-shiori-testdll`・`-loadu`・`-v4` - 試験用の SHIORI DLL（出力は `shiori.dll`・`shiori_loadu.dll`・`shiori_v4.dll`）
- `areka-shiori-makoto-testdll` - 試験用の MAKOTO DLL（出力は `makoto.dll`）
- トランスポートは **WM_COPYDATA 一本化＋再入 RESPONSE**（named pipe 不要）。x64⟷x86 を跨ぐのは生バイト列のみ
- 下流ユニット（shiori-load／request／lifecycle）はこの seam の上に増分

### Test DLL Fixture Crates（areka-shiori-testdll ほか）
**Location**: `/crates/areka-shiori-testdll/`
**Purpose**: 実 SHIORI・MAKOTO 境界を踏む決定論テストの fixture DLL 群（いずれも cdylib・テスト専用）:
- **`areka-shiori-testdll`**: 最小 SHIORI DLL fixture（出力名 `shiori.dll`・**i686**）。pasta 非依存の決定的 LOAD／request E2E を成立させる host-32 トラック所有の最小実装（flat-C の `load`/`unload`/`request` 3 エクスポート・署名正確源は `vendors/pasta` の windows.rs）。
- **`areka-shiori-testdll-loadu`**（`/crates/areka-shiori-testdll-loadu/`）: 2 本目の最小 SHIORI DLL fixture（出力名 `shiori_loadu.dll`・**i686**）。flat-C の `loadu`/`load`/`unload`/`request` 4 エクスポートで、初期化の入口のどちらが呼ばれ何を受け取ったかを env `AREKA_SHIORI_TESTDLL_LOADU_RECORD` のファイルへ記録し、`AREKA_SHIORI_TESTDLL_LOADU_FAIL=1` で `loadu` が偽を返す。helper の i686 限定テスト（`crates/areka-shiori-host/src/shiori_proxy_loadu_tests.rs`）だけが読む（所在は env `AREKA_SHIORI_TESTDLL_LOADU_DLL` で上書き可）。既存の `areka-shiori-testdll` は無改変のまま並べる（`areka-P0-shiori-loadu`）。
- **`areka-shiori-testdll-v4`**（`/crates/areka-shiori-testdll-v4/`）: SHIORI4 の C ABI（`shiori_get_api`）を持つ試験用の DLL（出力名 `shiori_v4.dll`）。ファイル名の幹で働きが変わり、`_v3` で終われば v3 互換だけ、`_loadfail` で終われば v4 の load が失敗する。helper（`areka-shiori-host`）・`areka-shiori-client`・`areka-ghost`・`areka` の v4 のテストが読む
- **`areka-shiori-makoto-testdll`**（`/crates/areka-shiori-makoto-testdll/`）: MAKOTO/2.0 の試験用の DLL（出力名 `makoto.dll`・**i686**）。受けた台詞をそのまま 200 で返す。DLL の隣に `<DLL の幹>.testcfg` を置くと、語の追加・応答の文字コード・状態の番号・失敗・戻らない・途中の終了・降ろした印を選べる

### Pilot (Two-Tunnel Knowledge) Crate
**Location**: `/crates/pilot/`
**Purpose**: 二坑モデルの**先進坑（pilot・使い捨て）知見クレート**。**空（最小）`lib.rs` ＋ 探索コードは `examples/<spec-name>/` のみ**という構造で葉ノード隔離を担保（出荷グラフから被依存しない＝可逆性の構造的担保）。完了 pilot はここへ隔離保全（例: `examples/pilot-clickthrough-alpha-toggle/`・`examples/shiori-host-32/`。後者と `examples/wintf-winmsg-executor/` は `pilot-` 接頭辞の規約〔two-tunnel.md〕より前の名前で、改名はしない）。規律の正本は `.kiro/steering/two-tunnel.md`。

### Reactor Crate（areka-reactor）
**Location**: `/crates/areka-reactor/`
**Purpose**: WinUI3 で描く部品の土台（`reactor-foundation`）。外部のクレート `windows-reactor` を 1 本の専用スレッド（reactor のスレッド・STA・役割名 `actor:reactor`）に閉じ、主スレッドへは値の線だけを見せる（`areka-mcp` と同じ型）。持つのは、reactor のスレッドの起動と停止・主スレッドとの橋（送った仕事に結果をちょうど 1 回返す帳簿と、メニューが開いた知らせ＝`PendingOutcome::opened()`・読むのは本体の `reactor/tooltip.rs` と実機の確かめの筋書き）・Windows App Runtime の在否の確かめ・XAML の土台の窓（プロセスに 1 つ・利用者に見えずタスクバーにも Alt+Tab にも出ず、マウスは取らない・前面はメニューが開いている間だけ取り、閉じたら戻す）・メニューの形の部品（項目・サブメニュー・区切り線の木の記述。項目ごとのチェック・使えない印・アクセスキー・絵、ポップアップを収める範囲〔作業領域かモニター〕を持つ）・ツールチップの形の部品（文字と、避ける矩形を受けて出す。同時に 1 つ。`tooltip.rs`）・文章の窓（記述が渡すタブの並び〔写すボタンはタブごとの任意〕を持ち、窓は鍵ごとに 1 つ。`window/text.rs`）・通知領域の areka のアイコン 1 つ（`tray.ico` と固定の文言「areka」・クリックには何もしない）・WinUI3 の非公開の束縛（`src/bindings.rs`・指示書 `crates/tool-bindings/src/areka-reactor.txt`・入力の winmd は `crates/tool-bindings/winmd/winui/`）。`publish = false`
**Boundary（描くことだけ）**: 記述を受けて描き、結果（選ばれた項目の id・何も選ばれなかった・失敗・使えない〔理由つき〕・止まった）だけを返す。id の意味は解釈せず、メニューの並べ方・押した後の動き・ゴースト・SHIORI・台本・設定の値・ベースウェアの上位の crate は知らない（依存しない）。公開の口に束縛の型と `windows-reactor` の型を出さず（窓と COM は生の取っ手の値と `IUnknown` で渡す）、メッセージボックスも告知も出さない（失敗は結果と `error!`／`warn!` の記録で返す）。WinUI3 の型を呼ぶコードはこの crate の中だけ、`windows_reactor` の名前を綴るのは宣言のファイル `reactor_thread/app.rs` と窓の区画 `reactor_thread/window/` の中だけ。土台の窓は外からの `WM_CLOSE` を受け流してアプリの窓へ回し、寿命は reactor の停止だけが決める。土台の状態は「起動中」「使える」「使えない」「止まった」。使えないとき（Windows App Runtime が無い・版が足りない・起こせなかった・途中で終わった）も areka の今の機能は今までどおり動き、土台は記録だけを残す
**Modules**: `api.rs`（公開の型）／`bridge.rs`（線を渡る型）／`ledger.rs`（橋の帳簿・純粋・決定論テストで状態の移り変わりを固定）／`runtime_check.rs`（在否の確かめ）／`foundation.rs`（主スレッドの側の取っ手 `Foundation`）／`reactor_thread/`（スレッドの本体・`notify_icon`・`host`・`menu`・`menu_row`〔メニューの 1 行の組み立てと行の寸法〕・`menu_picture`〔一覧の絵を別のスレッドで読み、控えて行へ渡す〕・`tooltip`〔ツールチップの部品と、出ている窓を別のスレッドへ知らせる `tooltip_window`〕・`tooltip_place`〔ツールチップの場所の純関数〕・`pointed`〔カーソルとキーボードから、今指している行を 1 つに決めて主スレッドへ知らせる〕・`app`・`metrics`〔WinUI3 の画面が共に使う寸法の表と、窓の大きさの計算。寸法は窓に直書きせずここに足す〕・`window/`〔文章の窓 `text.rs`・塊の列を描く `blocks.rs`・設定の窓 `settings.rs`・その行と見出しと注の部品 `rows.rs`・2 つの窓を作業域に収め、小さくできる限りを答え、`WM_CLOSE` を受けた窓に閉じ始めの印を付ける `bounds.rs`・閉じた文章の窓の記述を手放してよいかを決める `held.rs`。`mod.rs` の `whole_window` は、題の帯を押した後も Esc が届くように、窓の中身の全体を包む〕）／`bindings.rs`（生成物・コミット）／`lib_tests.rs`（綴りの在りか・依存の在りか・指示書の在りか・上流の定数の字面の検査）／`examples/`（窓の開閉をくり返す、メモリの増えの測りの相手。上流だけの `window_reopen.rs` と、土台を通す `foundation_reopen.rs`）
**Dependencies**: `areka-actor`・`windows-reactor`（`=0.101.0`・版と確かめは `tech.md`）・`windows-core`・`windows-collections`・`tracing`。dev は `log-capture-kit`・`temp-path-kit`。`wintf`・`dola`・`bevy_ecs` と、ゴースト・SHIORI・セッション系の crate（`areka-session`・`areka-runtime`・`areka-input`・`areka-ghost`・`areka-kanade`・`areka-sylphya`・`areka-sakura`・`areka-seriko`・`areka-shiori-*`・`areka-user-data`・本体）には依存しない。`windows-reactor` を依存に書く `Cargo.toml` はこの crate の 1 つだけ
**Consumers**: `areka`（本体の `reactor/`）だけ。`areka-reactor` を依存に書く `Cargo.toml` は本体の 1 つだけで、補助の exe と中継の木には入らない。`areka-session` は知らず、終了のときは本体が止める（`main.rs` は `ReactorDesk` を World から取り出して `ReactorDesk::stop` を呼び、`session_end_body.rs` は `reactor::stop` を呼ぶ）
**終了の位置と上限**: 終了の 2 本の道（`app.run()` が戻った後の `finish_after_run` の後始末と、OS のセッションの終了で窓の手続きの中から走る `areka_session::session_end::end_session_from`）の両方で、同じ位置＝「席を降ろす → 起動中の印の始末 → 背景の書き込みの待ち」の直後・告知の前の 1 か所で、`stop` を 1 回呼ぶ。待ちの上限は 3 秒（通常の道は `STOP_LIMIT`、OS のセッションの終了の道は後始末に入った時点からの 3 秒の予算の残りで、SHIORI の待ちと分け合い、後始末の全体で 3 秒を越えない）。上限までに止まらなければ `error!` を残して終了を続け、終了コードも起動中の印の始末も変えない。止める相手が無い（使えない・起動中）ときは待たない。止まるときは開いている部品を閉じ、結果を返していない仕事の全部に「止まった」を返し、通知領域のアイコンを消す。終了の順の文は `main.rs` と `session_end.rs` の頭書きにも在る
**確かめの走り**: 環境変数の入口 2 つは `tech.md` の「環境変数と開発者の机の道具」。本物の土台の実機の確かめは `crates/areka/tests/reactor_real_run.rs`（`AREKA_REACTOR_REAL_RUN`・排他テストの机・手順は `doc/testing.md`）と、上限いっぱいの説明書を開く `crates/areka/tests/readme_markdown_real_run.rs`（検体を作るのは `readme_markdown_real_run/specimen.rs`）と、窓の開閉をくり返して 1 回あたりの private とハンドルの増えを測る `crates/areka/tests/window_reopen_real_run.rs`（`AREKA_WINDOW_REOPEN`＝開閉の回数・部品は `window_reopen_real_run/`）。子の areka は既定で土台を「使えない」で走らせ、常時テストに本物の入口を呼ばせない

### Tool Bindings Crate（tool-bindings）
**Location**: `/crates/tool-bindings/`（指示書は `/crates/tool-bindings/src/*.txt`）
**Purpose**: crate ごとの Windows の束縛を指示書（`<package>.txt`・`<package>.dev.txt`・`<package>.<名>.txt`）から `windows-bindgen` で作り直し、`--check` で作業木の束縛との食い違いを確かめる**開発の道具**（`publish = false`・areka 本体の部品ではない）。`cargo run -p tool-bindings`（全部）／`-- <名>`（名指し）／`-- --check`（全体テストの段 `bindings drift check`）。`windows-bindgen` を引くのはこの crate だけ。端末へ出す文は ASCII だけ
**Modules**: `main.rs`（指示書の名の一覧 `INSTRUCTIONS`・作り直し・`--check`）＋ `main_tests.rs`
**`winmd/`**（`/crates/tool-bindings/winmd/`）: WinUI3 の束縛（`areka-reactor`）の入力になる WinUI のメタデータの置き場。`winui/` は上流 `microsoft/windows-rs` のコミットの `crates/tools/reactor-metadata/winmd` の 27 ファイルをそのまま写したもの（手で直さない・`.winmd` 以外を置かない・`.gitattributes` の `*.winmd -text` でバイトを保つ）で、出どころ（リポジトリ・コミット・木のハッシュ・元の Windows App SDK の版）とライセンス（`MIT OR Apache-2.0`）・対応する `windows-reactor` の版・版を上げるときの写し直しの手順は隣の `README.md`。読むのは `tool-bindings` だけで、ビルドもテストも読まず、配布 zip へは入れない。例外の理由は `tech.md` の「Windows の API の束縛」
**公開の口の見張り**: `tools/bindings-api-guard.ps1`（束縛の型が公開の口に出ていないかを rustdoc の JSON で歩く・較正の検体 `tools/bindings-api-guard-fixture`・全体テストの段 `bindings api guard`）。作法は `tech.md` の「Windows の API の束縛」

### Alloc Count Kit Crate（alloc-count-kit）
**Location**: `/crates/alloc-count-kit/`
**Purpose**: テストのバイナリの中だけで、印を付けたスレッドの確保と解放を区間ごとに数えるテスト専用の crate（`publish = false`）

### Log Capture Kit Crate（log-capture-kit）
**Location**: `/crates/log-capture-kit/`
**Purpose**: ログ捕捉テストの**硬化機構**（`tracing` の有効判定はプロセス共有で先着が焼き付くため、後続の捕捉テストがイベントを 1 件も観測できなくなる。それを捕捉窓の内側で構造的に防ぐ仕組み）を**ワークスペースで唯一定義する**テスト専用 leaf（`areka-P0-test-cage-determinism` 2026-08-27）。定義箇所が 1 つなので「どの流儀が正しいか」を crate ごとに判断し直す必要が無い。**「`with_default` はスレッドローカルゆえ並行実行でも干渉しない」は誤り**——スレッド局所なのは捕捉先の差し替えだけで、有効判定のキャッシュはプロセス共有である。
**Modules**: `probe.rs`（常駐の仕掛けの確立）／`capture.rs`（捕捉窓。窓の内側で対照イベントを発行し、その捕捉を要求して落ちる＝**不在主張が捕捉 0 件のまま静かに緑にならない**。窓は `WindowSubscriber` で包み、開いている間だけ印 `CaptureWindowMarker` に答える＝閉じた後の記録は窓へ入らない。`areka-actor` の `spawn_actor` がこの印を見て窓を子のスレッドへ引き継ぐので、窓には背景のアクターの記録も入る・`actor-thread-log-capture` 2026-10-31）／`event.rs`（正準イベント型と既存の文字列形の再現）／`filter.rs`（`env-filter` feature・濾過指示つき捕捉。有効にしてよいのは `wintf` のみ）／`global.rs`（全スレッド横断の一回限り捕捉。既定 API と混同させないため別窓口とし、両立条件を明記）／`read.rs`（捕捉した記録を `event` 欄や水準で読む関数 `events_named`・`warn_or_worse`・`levels_of` ほかと、行で捕まえる `capture_logs`）／`expect.rs`（捕捉したイベントの判定の補助 `ExpectField`・`expect_one`・`events_containing`。配置の crate と、`areka-runtime` などほかの crate のテストが共に使う・`placement-crate-split` 2026-11-06）
**Tests（`tests/`）**: **ワークスペース全体の見張りの置き場である**（設計判断・ログ捕捉に限らない）。共有機構の迂回検知（`with_default_guard_test.rs`）・**1 ファイル 1,000 行の番人**（`file_length_guard_test.rs`。目安の正本は本文書 Test Naming Conventions の「1 ファイル 1,000 行以下の目安」の項）・**テスト用一時パスの窓口の迂回検知**（`temp_path_guard_test.rs`）・**検体ゴースト／バルーンの窓口の迂回検知**（`sample_path_guard_test.rs`。旧置き場・展開形の検体フォルダ・展開先の名前空間・同梱バルーンのパス組みの 4 形を、区切りが `/` のほか生の `\` と逃がしの `\\` の綴りも含めて、走査語を `sample-ghost-kit` の登記表 `SAMPLES` から組み立てて見張る。`sample-ghost-kit` が本番依存に現れないことも同じ見張りが判定する）・**文書の置き場の照合**（`doc_tree_guard_test.rs`）・**本番ソースの同期の送信の許可表**（`sync_send_guard_test.rs`）・**読み取り専用の走りで永続化を全部止める口の呼び手の許可表**（`readonly_withhold_guard_test.rs`）・**再公開と配置の依存の見張り**（`owner_path_guard_test.rs`。決まりは「Import Organization」の項）・**合図（`CueCommand`）を丸ごと記録へ書く行の許可表**（`cue_command_log_guard_test.rs`。書いてよいのは、自分宛の命令の誤りを知らせる記録だけ）が、走査部品 `workspace_scan/mod.rs`（ファイル列挙・コメント除去・語の走査）を共有する。**見張りを別 crate へ分けると走査器が複製される**ため、crate 名がログ捕捉だけを名乗る点との食い違いを承知でこの配置を採っている。較正 `capture_calibration_test.rs` は**わざと硬化なしの直接呼出を使う**ので迂回検知の例外表に載る（外すと較正が空振りする）。各見張りは例外表の件数を別の定数に逐語で持ち、**項目の追加は複数箇所の明示的な編集としてのみ許す**（暗黙に増えない）。
**Dependencies**: `tracing`（必須）＋ `tracing-subscriber`（`env-filter` feature 時のみの任意依存・既定 off）。**ワークスペース内 crate への依存は 0**（leaf・依存方向の規律＝`wintf` から引いても上位 crate を持ち込まない）・`publish = false`
**Consumers**: テスト専用（`[dev-dependencies]` のパス依存 1 行）で 26 crate（`areka`・`areka-input`・`areka-session`・`areka-placement`・`areka-runtime`・`wintf`・`areka-actor`・`areka-ghost`・`areka-kanade`・`areka-parsers`・`areka-sakura`・`areka-seriko`・`areka-sylphya`・`areka-emo-atlas`・`areka-emo-compose`・`areka-emo-present`・`areka-emo-text`・`areka-nar`・`areka-update`・`areka-mcp`・`areka-mcp-bridge`・`areka-user-data`・`areka-shiori-client`・`alloc-count-kit`・`areka-reactor`・`flele`）。**`[dependencies]` へは決して置かない**（製品側依存に現れたら `with_default_guard_test.rs` が赤にする）

### Temp Path Kit Crate（temp-path-kit）
**Location**: `/crates/temp-path-kit/`
**Purpose**: テスト用の一時パスを**プロセス間で一意**に組み立てる窓口を**唯一定義する**テスト専用 leaf（`areka-P0-test-cage-determinism` 2026-08-27）。同じテストを複数プロセスで同時に走らせたとき、固定名の一時パスが互いの前提ファイルを消し合って赤になる形を消す（是正前は同時 4 プロセス × 40 反復で 30.0% が赤）。**発明ではなく移植**——既に正しく書けていた型（連番＋プロセス識別子＋破棄時の再帰削除）を crate をまたいで引ける位置へ出したもの。
**Pattern**: 名前は `areka-{札}-{プロセス識別子}-{連番}` を組む内部関数 1 つで作り、実際に作る入口がその関数を通る。**一意性と後始末は別の性質**で、識別子があっても破棄が無ければ `%TEMP%` に積み上がる（実例あり）ので、破棄は型が持つ。宛先の種類は増やさず、単一ファイルはディレクトリの下に取る。入口は 2 つ＝`TempPath::new` と `TempPath::under_target`（2026-10-07 `areka-P0-ghost-standard-balloon`）で、置き場はどちらもワークツリーの `target\test-roots\`（`CARGO_MANIFEST_DIR` の 2 つ上から求める・2026-11-01 `test-roots-under-target` で `new` も OS の一時フォルダから移した）。名前・一意性・破棄・置き場はどちらも同じ内部関数を通る。見張りは窓口の中も走査し、入口の呼び出しが 0 件であることを確かめる。見張りの例外表に残るのは、OS の一時フォルダを本番で使うファイルと、実機の測りの道具 `package_facts.rs` の計 4 ファイルだけ。
**Modules**: `lib.rs`（入口・名前組立・破棄）＋ `lib_tests.rs`（自己テスト）
**Dependencies**: **依存 0**（`[dependencies]` 節そのものが無く std のみ）・`publish = false`
**Consumers**: `[dev-dependencies]` で引くのが `areka`・`areka-emo-present`・`areka-ghost`・`areka-impl-watch`・`areka-mcp`・`areka-mcp-bridge`・`areka-parsers`・`areka-placement`・`areka-reactor`・`areka-runtime`・`areka-session`・`areka-sylphya`・`areka-user-data`・`crate-survey`・`flele`・`surface-compare`、`[dependencies]` で引くのが `real-run-kit`（回の置き場を作る道具の crate）。**迂回の検知は本 crate ではなく `log-capture-kit/tests/temp_path_guard_test.rs` にある**（走査部品を複製しないため。**窓口と見張りが別 crate に分かれるのは意図的な設計**）

### Crash Report Kit Crate（crash-report-kit）
**Location**: `/crates/crash-report-kit/`
**Purpose**: テストの実行ファイルが落ちたときの報告（受け手・プロセスの寿命の MTA・報告の行・許可の持ち手の表）を**ワークスペースで唯一定義する**テスト専用 leaf。据え付けの `.CRT$XCU` の静的変数は上流の rlib に置くとリンクに入らないので、使い手の各テストの実行ファイルの根の crate に 1 つずつ置く。
**Modules**: `lib.rs`（本体と公開の入口 `install`・`installed`・`hold`・`release`・較正の口 `crash_on_an_unnamed_thread`）＋ `lib_tests.rs`（自分の据え付けと檻・装置なしの較正）
**Dependencies**: `windows-core` だけ（ワークスペースの表）と自分の非公開の束縛・ワークスペース内 crate への依存は 0・`publish = false`
**Consumers**: `[dev-dependencies]` で `wintf`・`areka-placement`、`areka-runtime` は `test-support` の任意の依存と `[dev-dependencies]`。`areka-input`・`areka-session` と本体は `areka_runtime::crash_report_test_support` を通る。報告の行（`AREKA-CRASH`）は `tools/load-flake.ps1` が字面で拾う。

### Sample Ghost Kit Crate（sample-ghost-kit）
**Location**: `/crates/sample-ghost-kit/`
**Purpose**: 検体ゴースト／バルーンを**名前で引く窓口をワークスペースで唯一定義する**テスト専用 leaf（`areka-P0-nar-install` 2026-09-18）。検体の書庫は配布形 `.nar` だけで、在処は登記の行の形で 2 つ＝**今の行**はリポジトリの `/vendors/sample_ghost/<名>.nar`、**URL の行**（`areka-P0-sample-url-fetch` 2026-10-19）は取り寄せの段 `tools/sample-fetch.ps1` が開発者の管理する取り寄せ先から取って置く `<target>\nar-samples\fetched\<名>.nar` と隣のハッシュのファイル `<名>.nar.sha256`（追跡しない・いつも最新の版）。消費形は窓口が `target/` の下に展開して配る。窓口は通信せず、URL の行は置き場の書庫が置き場のハッシュのファイルと合うときだけ使う。テストが在処を自分で綴らなくなるので、置き場を動かしても直すのは登記表 1 か所になる。
**検体の顔ぶれ**（正本は `vendors/sample_ghost/README.md`）: 11 本＝ゴースト 7 体（`emo2`〔pasta〕・`R_POST_and_KOMAINU`〔里々標準テンプレート〕・`konnoyayame`〔YAYA 標準テンプレート「紺野ややめ」〕・`claudia`〔YAYA・同梱バルーン 2 つ〕・`emily4`〔YAYA 32bit・SSP 同梱〕・`pasta-in-windows`〔窓際のぱすたさん・URL の行〕・`dot_sakura`〔華和梨 32bit・同梱バルーン `bottle`〕）＋バルーン 4 本（`emo2-kakukaku-offsetdpi`・`emo2-kakukaku-wplimit`・`StayseeBalloon`＝配布物に同梱する選べるバルーン・CC0・2026-10 までの既定・`areka-balloon`＝areka の既定バルーン「areka バルーン」・開発者が作った・CC0・道具 `crates/areka-emo-atlas/examples/gen_default_balloon/` が書く）。**SHIORI 4 系統**（pasta・里々・YAYA・華和梨）を揃える。`konnoyayame`・`claudia`・`emily4`・`dot_sakura` は**受け取ったバイト列そのまま**（畳み直さない・`konnoyayame` と `emily4` と `dot_sakura` は areka の配布物へ同梱しない）。
**Pattern**: 登記表 `SAMPLES`（行の出どころは `SampleSource`＝`Vendored`／`Fetched { url }`。検体を足す作業はどちらの形も 2 手で終わる＝今の行は `.nar` を 1 つ置いて登記表に 1 行、URL の行は書庫の隣に `<URL>.sha256` を公開する取り寄せ先を決めて登記表に URL を持つ 1 行〔ハッシュも大きさも登記しない〕・取り寄せの段で確かめる。手順は `vendors/sample_ghost/README.md`）と `SampleRoot`（原本は刻印つきで作り、配るのは複製・複製は札ファイルを開いている間だけ生き `Drop` で消える）。
**Modules**: `devroot.rs`（窓口の本体）／`emo2.rs`（emo2 検体の新品の複製を背骨のテストへ配る `acquire_emo2` ほか・道は `sample_ghost_kit::emo2`）／`fetched.rs`（URL の行の置き場 `fetched\` の名前を持つ唯一の所と、置き場の書庫とハッシュのファイルの照合・通信しない）／`sha256.rs`（標準ライブラリだけの SHA-256・照合に使う）／`nar_writer.rs`（決定論テストの固定入力を組む＝圧縮側を使う唯一の場所）／`src/bin/nar-sample-path.rs`（実機運転用に検体の絶対パスを印字する bin。呼ぶたびに `manual/<検体>/` を作り直す。`--fetch-list` は取り寄せの段へ URL の行の一覧〔URL・ハッシュの URL・置き場の 2 つのパス〕を渡す。URL の行の置き場の失敗は終了コード 3）
**Dependencies**: `areka-nar`（展開器）・`miniz_oxide`・`thiserror`・`publish = false`
**Consumers**: テスト専用（`[dev-dependencies]`）。**`[dependencies]` へは決して置かない**（`log-capture-kit/tests/sample_path_guard_test.rs` が赤にする）。**迂回の検知が別 crate にあるのは `temp-path-kit` と同じ意図的な設計**（走査部品を複製しないため）

### Real Run Kit Crate（real-run-kit）
**Location**: `/crates/real-run-kit/`
**Purpose**: 実機の試験の窓口を**ワークスペースで唯一定義する**テスト専用のクレート（`areka-P0-real-run-mcp-kit` 2026-10-19）。本物の areka を子として立てる（`Launch` の 5 通り＝検体・任意のゴースト・検体の根・任意の根・空の根）・出力を待つ・MCP のツールを呼ぶ（`call`・`call_until`）・利用者と同じ閉じ方で閉じる（`close`）か自分で終わるのを待つ（`wait_exit`）・落ちた回の証拠を `target\test-roots\areka-rr-…` に残す、を 1 か所で持つ。32bit の仲介の判定と揃え方・空いた番号の選び方・子の番犬もここだけにある。使い方の正本は `doc/testing.md` の「実機の試験」の節。
**Pattern**: 起動の指定 `RealRun`（組み立て → `spawn`）と走りの取っ手 `Run`。落ちたかは取っ手の破棄の時の panic の有無で決める（試験は `Result` でなく panic で落とす）。MCP は公式 SDK `rmcp` の呼び手の側で話し、tokio の器は呼ぶ間だけ回して呼び手に見せない。窓口自身の試験は偽の子 `src/bin/real-run-fake-areka.rs` と本物の受け口で、窓・GPU・SHIORI を使わずに決定論で回す。
**Modules**: `launch.rs`（起動の指定・子へ渡す形を綴る唯一の場所）／`run.rs`（取っ手・既定の時間 `Limits`・破棄の順）／`output.rs`（出力の待ち）／`mcp.rs`（MCP の呼び出しと失敗の見分け）／`close.rs`（閉じ方と終わり方の読み分け）／`evidence.rs`（回の置き場と証拠）／`i686.rs`（32bit の仲介）
**Dependencies**: `sample-ghost-kit`・`temp-path-kit`・`areka-mcp-bridge`・`areka-mcp`（偽の子だけが使う）・`areka-user-data`・`rmcp`（`client`）・`tokio`・`serde_json`・`windows-core`・`tracing`・`tracing-subscriber`（新しい外の依存 0）・`publish = false`
**Consumers**: テスト専用（`[dev-dependencies]`）で `areka`。**`[dependencies]` へは決して置かない**（`log-capture-kit/tests/sample_path_guard_test.rs` が、`sample-ghost-kit` を引く例外の 1 件として載せたうえで、このクレートがどの本番の依存にも現れないことを判定する＝間接の道も赤にする）

### Surface Compare Crate（surface-compare）
**Location**: `/crates/surface-compare/`
**Purpose**: SSP の `--offline-dump` と areka の `--offline-dump` が書き出した 2 つのフォルダの、同じ名前の PNG を画素で比べ、違いの数を返す**開発の道具**（`areka-P0-offline-surface-dump` 要件 13）。合否は決めない（許す違いの大きさは使う試験が決める）。SSP を起こさず、SSP のフォルダには読むだけで書かない。**areka の実行時コードからは 1 行も参照されない leaf**・配布物に入れない。
**Pattern**: 判断はライブラリ（`lib.rs` の `compare_dirs`・`parse_args`・`report`）、exe（`main.rs`・`surface-compare <ssp-dir> <areka-dir>`）は出すだけ。両方のフォルダの直下の `*.png` を名前（大文字小文字を区別しない）で組にし、組ごとに `Same`・`SizeDiffers`・`PixelsDiffer { count, max_color, max_alpha }`・`OnlyIn(Side)`・`Unreadable { side, message }` を返す。exe は 1 組 1 行の ASCII と件数のまとめ 1 行を出し、比べ終えたら 0、フォルダが読めなければ 2 で終える。
**Tests**: 兄弟の `lib_tests.rs`（同じ・大きさ違い・画素違い・片方だけ・読めない）。
**Dependencies**: `image`（0.25.10・`png` の機能だけ・`areka-emo-atlas` と同じ版）。dev は `temp-path-kit`。ワークスペース内の本番 crate への依存は 0・`publish = false`

### ukadoc Survey Toolkit Crate（ukadoc-survey）
**Location**: `/crates/ukadoc-survey/`（データは `/doc/ukadoc-coverage/`）
**Purpose**: ukadoc（SSP 公式仕様書）の項目について「正典の写し（カタログ）」と「areka の判定（台帳）」を建て、その整合を常時走るテスト（`tests/consistency.rs`）で守る**調査道具**（`areka-P0-ukadoc-survey-toolkit`）。**areka の実行時コードからは 1 行も参照されない leaf**・`publish = false`。
**Pattern**: 純粋層（文字列と値だけ）と入出力層（`io`・判断を持たない）の 2 層。入口は実行ファイル（`cli`）と常時テストの 2 つで、判定の実体は純粋層に 1 つ。互換機能を着地させた spec は、同じ PR で `doc/ukadoc-coverage/ledger/*.toml` の該当項目の判定も更新している（実例: PR#159・PR#162）。
**Dependencies**: `toml`（読み取りのみ・書き出しは自前 `tomlout.rs`）・`thiserror`・`serde_json`
**SSP の BTS の要望**: SSP の課題管理（BTS・https://bts.shillest.net/ ）の要望を調べるときは `.kiro/specs/completed/areka-P0-ssp-bts-salvage/bts-ledger.md` を読む（1 回きりの調査の台帳・いつどこまで見たかは台帳の先頭）。

### Crate Survey Crate（crate-survey）
**Location**: `/crates/crate-survey/`（許す値の表は `limits.toml`・使い方は `/doc/crate-survey.md`）
**Purpose**: ワークスペースのクレートの構成（依存の段と重複・型の入口・上向きの口・テストの置き場・`src/` の直下）を数え、前の値との差と、許す値の表の上限を確かめる**開発の道具**（`crate-tangle-survey`）。**areka の実行時コードからは 1 行も参照されない leaf**・配布物に入れない・`publish = false`。
**Pattern**: 入出力を端に置き、数える部分は読み込み済みの値だけを受け取る。ソースは手書きの字句の読み手で読み（`syn` は使わない）、コンパイルもネットワークも使わない。副手続きは `measure`（細部のファイルと要約）と `gate`（表と比べる・ファイルを書かない）。終了コードは 0 成功／1 上限を超えた／2 使い方の誤り／3 計測か表の誤り。`gate` は `tools/test-all.ps1` の段に入れず、手で回す。数の定義か細部のファイルの形を変えたら版（`FORMAT_VERSION`）を上げる。
**Modules**: `error`・`ascii` → `io` → `source/`・`workspace` → `modules` → `names` → `resolve` → `report` → `count/`（`deps`・`entries`・`hooks`・`test_trees`・`src_root`。互いに参照しない）→ `diff`・`limits` → `gate`・`summary` → `cli` → `main`
**Tests**: 兄弟のファイル（手作りの小さなワークスペースを `lib_test_support.rs` の `Fixture` で書く）と、実行ファイルを通す `tests/cli_run.rs`。今のワークスペースの数は期待値にしない。
**Dependencies**: `serde`・`serde_json`・`toml`・`thiserror`。dev は `temp-path-kit`。ワークスペース内の本番 crate への依存は 0。

### Impl Watch Crate（areka-impl-watch）
**Location**: `/crates/areka-impl-watch/`（手順書は `/doc/impl-watch.md`・呼ぶスキルは `/.claude/skills/kiro-impl/`・`/.claude/skills/kiro-complete/`・`/.claude/skills/kiro-next/`・`/.claude/skills/release/`・`/.claude/skills/kiro-watch-clear/`・置き方の道具は `/tools/impl-watch-install.ps1`）
**Purpose**: 並んで走る実装セッション（Claude のセッション）へ、3 種類の机を貸し出す**開発の道具**（`areka-P0-impl-watch` 2026-10-10・机を 3 種類に組み直したのは `areka-P0-impl-watch-test-desk` 2026-10-19）。「実装の机」（マシンに 1 つ・何人でも乗れ、負荷テストがひとり占めできる）・「排他テストの机」（マシンに 1 つ・全体テストと実機の UI テストを 1 度に 1 人・停止要請を出さないので、ほかの実装は止まらない）・「マージの机」（リポジトリごとに 1 つ）。申し込みは `request --desk test|sole|test,sole`（負荷テストの `test,sole` は、申込者が排他テストの机を先に取り、ほかの参加者が全員止まったところでひとり占めを受けて始まる）、返しは `return [--desk]`、マージの机は `merge`／`merged`（areka の完了はマージの机を持ったまま `request --desk test` を足す）。前の `loadtest`／`loaddone` は無くなった。机の決まりと呼び方の正本は `doc/impl-watch.md`。各セッションが Bash から実行ファイルを直に呼び、待ちは「番が来たら終わるコマンド」。**areka の実行時コードからは 1 行も参照されない leaf の bin**・`publish = false`・配布物に入れない。
**Pattern**: 判断の核と薄い口。`plan::apply(state, cmd, caller, now, alive)`（回収 → コマンド → 番の決め直し）は純粋で、`std::fs`・時計・`tracing` を綴らない（構造テスト `main_layering_tests.rs` が見張る）。口は置き場所（環境変数 `AREKA_IMPL_WATCH_HOME`・絶対パスだけ）・居る印（`alive/<識別>.<種類>.lock` を握りっぱなしにする）・`state.json`（`state.lock` の排他＋一時ファイルからの置き換え書き・版 2＝版の合わないファイルは形を読まずに失敗にする・版 1 からは入れ直した後に 1 度 `clear`）・読み物 `status.md`・`impl-watch.log`。終了コードは 0 済み／1 失敗／2 使い方の誤り／3 当てはまらない・消えた。端末へ出す文は ASCII だけ。
**Modules**: 層の順に `error` → `state` → `plan`（子の `plan_turns.rs`＝机の申し込み・返し・番の決め直し）→ `home`／`presence`／`status` → `store` → `wait` → `cli`（子の `cli_args.rs`＝引数の表・`--help`）→ `main`
**Tests**: 常時テストは兄弟のファイル（`*_tests.rs`・`*_test_support.rs`）。本物の実行ファイルを通す実機テストは `tests/real.rs`（`#[ignore]`・`cargo test -p areka-impl-watch --test real -- --ignored`・約 30 秒）で、全体テストには入らない。**子プロセスを立てるときは、置き場所を必ずワークツリーの `target\` の下の Windows 形の絶対パスで上書きする**（開発者の機械には本物の置き場所が環境変数に設定されている）。
**Dependencies**: `serde`・`serde_json`・`thiserror`・`tracing`・`tracing-subscriber`（どれもワークスペースに既に在る版）。dev は `temp-path-kit`。ワークスペース内の本番 crate への依存は 0。

### Vendored: pasta DSL Engine
**Location**: `/vendors/pasta/`（git サブモジュール）  
**Repository**: [https://github.com/ekicyou/pasta](https://github.com/ekicyou/pasta)  
**Purpose**: 里々インスパイアの会話記述DSLスクリプトエンジン  
**Integration**: **ビルド依存なし＝調査資料として最新に保つだけ**（2026-09-20・#166 で `pasta_core` 依存と `[patch.crates-io]` を撤去）。ビルドにもテストにもサブモジュールの取得は要らず、ワークスペースの走査（`log-capture-kit`・`ukadoc-survey`）も `vendors/` を除外する

### Vendored: テスト用のパペットのモデル
**Location**: `/vendors/puppet_models/`  
**Purpose**: `nicxlive-sys` と `nicxlive` のテストが読むモデルの一覧と、出どころ・ライセンス・クレジット（`README.md`）  
**置き方**: git に置くモデルは `empty08.inx` だけ。ほかは `models.tsv` の URL から `tools/puppet-model-fetch.ps1` が `target/puppet-models/` へ取り寄せる。どのモデルも crates.io の包みと areka の配布物には入れない

## Import Organization

```rust
// 標準ライブラリ
use std::sync::Arc;

// 外部クレート（アルファベット順）
use bevy_ecs::prelude::*;
use windows_core::Interface;

// 内部モジュール（相対パス）
use crate::bindings::*;
use crate::com::wuc::*;
use crate::ecs::window::*;
```

別のクレートの型・関数・定数は、定義しているクレートから直接引く。areka-sakura・areka-kanade・areka-ghost では、ほかのワークスペースのクレートの物を `pub use` しない（`log-capture-kit/tests/owner_path_guard_test.rs` が見張る）。

## Code Organization Principles

- **レイヤー分離**: COM→ECS→Message Handlingの依存方向を厳守
- **COMライフタイム**: `windows-core` の COM のインターフェース（参照の数は `Clone`／`Drop`）で管理し、crate をまたぐ長い持ちは `wintf::com::shared` の包む構造体で持つ
- **unsafe隔離**: `unsafe`ブロックはCOMラッパー層に集約し、安全なAPIを上位層に提供
- **モジュール独立性**: 各モジュールは独立してテスト可能な単位として設計
- **テスト入口の固定化**: `tests/{domain}.rs` は束ね役に留め、実テストはドメイン配下へ寄せる
- **背骨の層の間のやり取り**（下から `areka-runtime` → `areka-input` → `areka-session` → `areka`。型は `areka-interface`）:
  - 下の層が上の層の値を使うときは、型を `areka-interface` に置く。
  - 上の層へ伝えるときは、知らせ（`LayerNotice`・受け手は `subscribe` して `LayerNoticeDrain` の段に系を置く）か印（`marks.rs`）を使う。ツールチップだけは注文と報告の 2 本の線（`TooltipLines`）も使う。上の層を呼び返す口は足さない。
  - 上の層が自分で登録する列は、知らせの受け手（`LayerNoticeSubscribers`）・台本の受け口（`ScriptCueSinks`）・終了で閉じる背景の仕事の門（`exit_wait.rs` の `register_gate`。値だけを持つ）・席の消し方（`GhostSeatForgetters`）の 4 つ。列は、登録が 1 つも無くても下の層が正しく動くものに限る。関数の列は席の消し方だけで、新しい関数の列は足さない。
  - `Input` に系を足すときは、`InputSlot` の位置のどれかに入れるか、どれかの前か後と順を決める。
  - 下の層と同じクレートへは直接呼び、知らせにしない。同じフレームの後ろの相が読む状態と、SHIORI が読む値は、その場で書く。
  - 知らせを送る系は、`frame_system` の後の取り出しより前に置く（`FrameFinalize` の系からは送らない）。刻みの外で知らせを送りうる手続きは、戻る前に `drain_layer_notices` を呼ぶ。
  - テストだけが据える差し替え口は、`test-support` の下に置く。

---
Workspace構成により将来的な機能拡張（別クレート追加）が容易。
