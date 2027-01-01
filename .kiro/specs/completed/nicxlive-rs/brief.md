# Brief: nicxlive-rs

> 区分 D（夢）。パペットのシェル（`puppet-*` の 5 本）の最上流。areka に依存しない独立したクレートを 2 つ作り、crates.io に出す。

## Problem

- **areka の開発者**: nijilive 形式のパペット（`.inp`・`.inx`）をシェルに使いたい。読み込みと変形は C++ の nicxlive（nijilive の C++ 移植・BSD-2-Clause）が受け持つが、Rust から呼ぶ道が無い。
- nicxlive の C API（`core/unity_native.hpp` の `njg*`）は純粋な C ではない。`extern "C"` の中で `enum class` と C++ の型（`Vec2`・`Mat4`）を使い、C++ のヘッダーを読み込んでいるので、bindgen にそのまま通らない。
- Rust の既存の選択肢は合わない。`inox2d` は試作の段階で、MeshGroup とアニメーションに未対応、nijilive の拡張（DynamicComposite・Grid／Path の deformer）も読めない見込み。nijilive の Rust の束縛は無い。

## Current State

- areka には C/C++ をビルドする前例が無い（cc・cmake・bindgen の使用 0）。DLL は SHIORI の手伝いの exe が別プロセスで読むだけ。
- CI は `windows-2025-vs2026` で MSVC がある。本体は `x86_64-pc-windows-msvc` と `aarch64-pc-windows-msvc`、手伝いは i686 も作る（`tools/package.ps1`）。
- crates.io に出しているのは `wintf`・`dola`・`wintf-winmsg-executor` の 3 つ。リリースのたびに `.github/workflows/crates-io.yml` が同じ版で出す（`doc/crates-io-publish.md`）。
- crates.io の `nicxlive`・`nicxlive-sys` の名前は空いている（2026-12-15 に確かめた）。

nicxlive について一次資料で確かめたこと（2026-12-15・HEAD `5308152`）:

- https://github.com/nijigenerate/nicxlive 。保守は seagetch のほぼ 1 人。版の番号つきのリリースは無く、タグは `nightly` だけ。D 版の nijilive を正として 1:1 で写す方針（`doc/AGENTS.md`）。
- C++20、CMake 3.20 以上。依存は Boost のヘッダー（property_tree と qvm）だけで、stb_image は同梱。オプション `NICXLIVE_BUILD_SHARED`・`NICXLIVE_BUILD_TESTS`。静的ライブラリは常に作られる。
- MSVC の手順（VS2022＋vcpkg の `boost-headers:x64-windows`）は `BUILD.md` にあるが、x64 だけ。ARM64 と i686 は文書にも CI にも無い。CI は ubuntu の WASM だけ。
- nicxlive は絵を描かない。読み込み・パラメータと経過時間による変形・描画の命令の列と共有バッファの受け渡しまで。テクスチャはホストの呼び返し（`createTexture`・`updateTexture`・`releaseTexture`）で作る。
- 描画の命令は 7 種（`DrawPart`・`BeginDynamicComposite`・`EndDynamicComposite`・`BeginMask`・`ApplyMask`・`BeginMaskContent`・`EndMask`）。
- 1 フレームの流れ: `njgBeginFrame` → `njgUpdateParameters`（何度でも）→ `njgTickPuppet` → `njgEmitCommands` → `njgGetSharedBuffers`・`njgGetRenderTargets` → ホストが命令を実行 → `njgFlushCommandBuffer`。
- パラメータは名前でなく UUID で更新する。値はいつも `Vec2` で、スカラーは x だけを使う。名前は長さつきで来る（NUL で終わるとは限らない）。
- 全 API は 1 本の mutex で直列になる。テクスチャの呼び返しはその mutex の中から呼ばれうる。
- 内蔵アニメーションは API の枠だけで中身が無い（`njgPlayAnimation` はフレームを数えるだけ）。当たり判定の API も無い。メモリからの読み込みは C API に無い（内部の `fmt::inLoadPuppetFromMemory` はある）。
- DLL の書き出しは `CMAKE_WINDOWS_EXPORT_ALL_SYMBOLS` 頼み。

開発者の側で実測済みのこと（Linux でのビルド・Midori のダンプとソフトウェアの描画で確かめた）:

| モデル | パラメータ | 命令の数 | DrawPart | 頂点 | インデックス | マスク区間 | DynamicComposite |
|---|---|---|---|---|---|---|---|
| empty08.inx | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| ada-static.inx | 0 | 1 | 1 | 4 | 6 | 0 | 0 |
| Arch Chan Model.inp | 19 | 49 | 39 | 1,974 | 9,741 | 1 | 3 |
| Aka.inx | 34 | 210 | 92 | 3,439 | 18,471 | 28 | 3 |
| Midori.inx | 35 | 220 | 97 | 6,050 | 30,831 | 29 | 3 |

- `textureCount` は全 DrawPart で 3 と返るが、実のハンドルは `[0]` だけ。`textureHandles[1..2]` が 0 かで判定する。3 枚の内訳は albedo・emissive・bump。
- Arch-chan は `.inp` を使う（同じフォルダの `Arch Chan Model0.inx` はパラメータが 5 件しか返らない）。

## Desired Outcome

- `nicxlive-sys` と `nicxlive` の 2 クレートが crates.io に出ている。areka のクレートに依存しない。
- `cargo build` 一発で nicxlive の C++ がビルドされ、リンクされる。x64・ARM64・i686 の 3 つの MSVC の的でビルドが通ることを CI で確かめている。
- Rust から、パペットを読み、パラメータを名前で動かし、Tick し、描画の命令と共有バッファをフレームの窓の中で借りられる。
- テスト用のモデルで、上の表の数（命令の数・頂点の数など）が再現する。パラメータを動かすと deform が変わる。

## Approach

### 2 つのクレート

| クレート | 中身 |
|---|---|
| `nicxlive-sys` | `build.rs` で nicxlive を静的ライブラリとしてビルドする（cmake クレート）。純粋な C の薄い包み（shim: `njg_shim.h` と `njg_shim.cpp`）を同じくビルドし、bindgen で生の束縛を作る。`links = "nicxlive"` で二重のリンクを防ぐ |
| `nicxlive` | `nicxlive-sys` の上の安全な API |

置き場所は areka のリポジトリの中（例: `crates/nicxlive-rs/sys/` と `crates/nicxlive-rs/nicxlive/`）。`dola` と同じく、リリースのたびに公開の段で出す。areka の他のクレートには依存しない。

### shim（純粋な C の包み）

- POD の構造体だけを出す。ハンドルは不透明なポインタ、文字列はポインタと長さ。
- nicxlive の中の構造体はそのまま出さず、shim の平らな構造体へ写す。
- C++ の例外は全部 shim で受け止め、結果の値（例: `OK`・`INVALID_ARGUMENT`・`FAILURE`・`EXCEPTION`）に直す。
- 構造体の大きさと位置を返す関数を出し、Rust の `#[repr(C)]` と照合する（`njgGetWasmLayout` に倣う）。shim の側にも `static_assert` を並べる。
- パラメータの名前は呼び手のバッファへ写して返す（足りなければ要る長さを返す）。
- 下流の spec が要る物の口を用意する: 描画のパケットごとのパーツの識別（番号か名前・`puppet-hit-id` が使う）、メモリからの読み込み。どこまで出すかは要件の段で決める。
- ブレンドの種類は整数のまま運ぶ。読み方は使う側に置く。

### 安全な API

- `Renderer` と `Puppet` は Drop で後始末する型。後始末の順は Puppet → Renderer → RuntimeTerm。Renderer はまず 1 スレッドが持つ（`!Sync`）。
- `NjgResult` を `Result` に直す。詳しい理由はログの呼び返しから `tracing` へ流す。
- 読み込みの直後にパラメータの表（名前 → UUID と範囲・既定値）を作る。
- 描画の命令と共有バッファの借用は、Emit から Flush までの窓に閉じ込める（クロージャの形か写しの形かは要件の段で決め、理由を書く）。
- テクスチャの呼び返しは `extern "C"` の中継で受け、`catch_unwind` で panic を C++ へ越えさせない。呼び返しの中から nicxlive を呼び直さない。

### クロスコンパイルの試し

- 開発者の見込みでは ARM64 でもビルドできる。spec の中で確かめ、門にする。
- `x86_64-pc-windows-msvc`・`aarch64-pc-windows-msvc`・`i686-pc-windows-msvc` の 3 つで `nicxlive-sys` と `nicxlive` のビルドを CI で回す。x64 の機械から ARM64・i686 を作るクロスコンパイルを含める。
- 動かす試し（モデルの読み込み）は、その的で動かせる所で回す。動かせない的はビルドとリンクまでを門にする。
- ARM64 で `NICXLIVE_ENABLE_AVX2` が外れることを確かめる。
- 通らない的が出たら、直し方（cmake の設定・shim の側の回避）をこの spec の中で探す。nicxlive はフォークも差し替えもしない。

## Scope

- **In**: 2 クレート・`build.rs`・shim・bindgen・安全な API・テスト用モデルでの読み込みと数の照合・3 つの的のビルドの CI・crates.io への公開の段への追加・BSD-2 の著作権の表示。
- **Out**: D3D11 などで絵を描くこと（`puppet-d3d11-draw`）・当たり判定の計算（`puppet-hit-id`）・シェルとしての読み込み（`puppet-shell`）・キーフレーム（`puppet-keyframe-param`）・nicxlive の内蔵アニメーションの実装。

## Boundary Candidates

- ビルドと shim と生の束縛（`nicxlive-sys`）
- 安全な API（`nicxlive`）
- 3 つの的のビルドの CI と公開の段

## Out of Boundary

- 描画の命令の意味（ブレンドの係数・マスクのステンシル・DynamicComposite の行列の補正）。これは描く側の仕事。
- nicxlive の上流の直し。issue の下書きは `puppet-d3d11-draw` が作る。

## Upstream / Downstream

- **Upstream**: nicxlive（`5308152` 以降）・Boost のヘッダー・cmake・bindgen（libclang）
- **Downstream**: `puppet-d3d11-draw`・`puppet-shell`・`puppet-hit-id`・`puppet-keyframe-param`

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: crates.io の公開の段（`doc/crates-io-publish.md`・`.github/workflows/crates-io.yml`）に 2 クレートを足す。`release` スキルの公開の段の手順も合わせて直す。

## Constraints

- 外部のクレートとライブラリはフォークも `[patch]` もしない。shim は nicxlive の中を読んでも、nicxlive のソースは変えない。
- nicxlive のソースと Boost のヘッダーの取り寄せ方（git の submodule のコミット固定・vendoring・vcpkg など）は、要件の段で上流のやり方を一次資料で調べ、軽い方を選ぶ。crates.io に出す以上、パッケージの大きさの上限（10 MB）に収まる形にする。
- CRT をそろえる（Rust の既定の `/MD` と、C++ の側）。
- テスト用のモデルのライセンスを守る: Midori・Aka は CC BY 4.0（Design & Rigging: seagetch・クレジット必須）、Arch-chan は CC0、empty08 は BSD-2、ada-static はテストだけに使い成果物に入れない。大きいモデル（Midori 約 20 MB）をリポジトリに置くかは要件の段で決める。
- テストの根と一時のファイルはワークツリーの `target\` の下だけ。
- まだ確かめていないこと（要件の段か実装の早い段で実測かコードで確かめる）: 共有バッファのポインタの有効な期間・`createTexture` の `format` の値の範囲と失敗の扱い・stride の単位（float の数かバイトか）・パラメータの範囲の外の値の扱い・`latestInternal` の更新の時点・複数の Renderer で共有のアトラスがぶつかるか。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 前提の変化: 上流の `main` は `5308152` から進んだ（`b406be4`・2026-12-19 付け）。新しい `CMakeLists.txt` は Boost 1.90 以上と、ビルド済みの `Boost::json` のライブラリを必須にしている。Current State の「依存は Boost のヘッダーだけ」が当たるのは `5308152`（Boost 1.70 以上・ヘッダーだけ）まで。C API のヘッダーの差は `njgGetGcHeapSize` が消えた 1 か所だけ。
- 要件の段で決めることの追加: ⑴ 固定するコミットを `5308152` にするか、新しい `main` にして Boost の json もビルドするか。実測の表の数は `5308152` の頃の物なので、新しい方を選ぶなら数え直す。⑵ areka のワークスペースの一員にするか。一員にすると `tools/test-all.ps1` の `cargo test --workspace` が毎回 C++ をビルドし、開発者の PC と CI の全部に cmake・libclang・Boost が要る。
- 置き場所: 根の `Cargo.toml` の members は `crates/*` の 1 段だけなので、Approach の例の `crates/nicxlive-rs/sys/` は当たらない。1 段に並べるか、members に行を足す。
- 触るファイル: 新しい 2 クレート・`Cargo.lock`・`THIRD-PARTY-NOTICES.md`・`.github/workflows/`（ビルドの CI と `crates-io.yml`）・`doc/crates-io-publish.md`・`release` スキルの公開の段。
- 規模: 18〜26 タスク。分割の案: なし。先に要るもの: 無し。
- 優先度の区分: D。要件定義のモデル: Fable（C++ との境目と、crates.io に出す公開の API を、前例の無いところから決める）。
- クラウドでできること: 上流のソースは取り寄せて読めるので、「まだ確かめていないこと」は設計の段でコードから確かめる。MSVC の 3 つの的のビルドだけは CI か開発者の PC が要るので、最初のタスクに置く。

## 申し送り（`msix-store-release` より）

- **ランナーの名札**: 名札 `windows-2025-vs2026` は廃止に向かう（actions/runner-images の課題 15373）。`release.yml`・`pr-check.yml`・`store-winget.yml` は `windows-2025` に替えた。この spec の brief・設計・タスク（決定 7・技術の表・M9・的のビルドの CI のタスク）は古い名札のままなので、使う名札を見直す。2026-12-28 の走りでは、`windows-2025` に Visual Studio 2026 のイメージが割り当てられた。割り当てが Visual Studio 2027 に替わった後のビルドは、確かめていない。
- **PR で走るワークフロー**: 設計は、自分のワークフローを「PR で走る初めての workflow」と書いている。先に `.github/workflows/pr-check.yml` が入った（配布物を作れることと、winget のマニフェストの検査。必須の条件ではない）。文書だけの PR を外すパスの書き方・同時の走りの取りやめ・時間の上限は、このファイルに前例が在る。`tech.md` の GitHub Actions の行も書き替わっている。
- 参照先: `.kiro/specs/completed/msix-store-release/` の `design.md` と、`verification.md` の 2.7（試しの走り）と 3.2（まだ確かめていないこと）。
