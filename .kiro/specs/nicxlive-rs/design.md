# Design Document: nicxlive-rs

## Overview

**Purpose**: この spec は、nijilive 形式のパペット（`.inp`・`.inx`）を Rust から読んで動かすための 2 つのクレートを作る。`nicxlive-sys` は上流の C++ のライブラリ nicxlive を `cargo build` だけでビルドし、純粋な C の包み（shim）と生の束縛を出す。`nicxlive` は、その上に `unsafe` を書かずに使える API を出す。

**Users**: areka の開発者と下流の `puppet-*` の spec を回すセッションが、パペットの読み込み・パラメータの更新・Tick・描画の命令の読み取りに使う。crates.io からこのクレートを使う人も同じ API を使う。

**Impact**: areka のリポジトリが初めて C++ をビルドする。ワークスペースに 2 クレートが加わり、全体テストを回す机は C++20 のコンパイラで nicxlive を 1 回ビルドする。crates.io へ出すクレートが 3 つから 5 つになり、PR で 2 クレートのテストを回す CI が 1 つ入る。

設計は上流の `main` の `b406be421253b13792c6d5b8e4af2347d5fc9931`（2026-12-19）を読んで書いた。この文書が「上流」「固定したコミット」と書くときは、断りが無ければこのコミットを指す。実装を始めるときに上流の最新を確かめ、進んでいれば「固定したコミットを上げる手順」の差の確かめを先に回す。

この設計は Linux のコンテナで書いた。**MSVC のビルドは 1 度も動かしていない。** MSVC でしか測れない値は「MSVC で測る値」の表に仮の答えと、外れたときに直す所を書いた。測る作業はタスクの先頭に置く。

### Goals

- `cargo build` だけで nicxlive と shim をビルドし、利用者の成果物へ静的にリンクする。利用者に求める道具は C++20 のコンパイラだけにする。
- 2 つの MSVC の的と `x86_64-unknown-linux-gnu` で、同じソース・同じ生の束縛を使う。
- Renderer・Puppet・1 フレームの手順・命令の窓・テクスチャのホスト・誤りを、`unsafe` を書かない利用者が破れない形で出す。
- 2 つ以上の Renderer にそれぞれ 1 体を読んだとき、1 体だけのときと同じ命令と値を返す。
- 5 つのテスト用のモデルで、表の数（1 フレーム目）を再現する。
- 2 クレートを crates.io の公開の段へ足し、最初の版の出し方を手順書に書く。

### Non-Goals

- 絵を描くこと・描画の命令の意味づけ・当たり判定・シェルとしての読み込み・キーフレーム（下流の `puppet-*`）。
- nicxlive の内蔵アニメーションと拡張データ（`njgGetPuppetExtData`）の口。
- nicxlive のソースの書き換え・フォーク・`[patch]`。
- 1 つの Renderer に 2 つ以上の Puppet を読むこと（誤りで断る）。
- 2 つ以上のスレッドから nicxlive を同時に使うこと（2 つ目のスレッドを誤りで断る）。
- crates.io へ版を出す操作と Trusted Publishing の設定（開発者に頼む）。
- 3 つの的のほかの的での動きの約束。

## Boundary Commitments

### This Spec Owns

- クレート `nicxlive-sys`: 同梱した上流のソース・`build.rs`・shim（`nicx_shim.h`・`nicx_shim.cpp`）・生の束縛（`src/raw.rs`）・同梱の照合の表。
- クレート `nicxlive`: 安全な API（`Renderer`・`Puppet`・`Frame`・`TextureHost`・`Error`）と、そのクレートの文書。
- shim の C の口の形（関数の名前・引数・構造体の配置・結果の値）。下流は安全な API だけを使い、shim の口には頼らない。
- 道具 3 本: 同梱の照合（`tools/nicxlive-vendor.ps1`）・束縛の作り直し（`tools/nicxlive-bindings.ps1`）・モデルの取り寄せ（`tools/puppet-model-fetch.ps1`）。
- テスト用のモデルの置き場（`vendors/puppet_models/`）: 一覧・出どころの文書・`empty08.inx`。
- 的のビルドの CI（`.github/workflows/nicxlive-targets.yml`）。
- 上流の動きを確かめた記録（要件 13 の 7 項目）と、その結果を書いたクレートの文書。
- 公開の段・ライセンスの検査・手順書・`release` スキル・steering（`tech.md`・`structure.md`）・根の `README.md` の「前提」・全体テストへの、2 クレートを足すぶんの直し。
- `/kiro-complete` の手順（`kiro-complete/SKILL.md`・`workflow.md`）の、PR の使い回しと、的のビルドの CI の緑待ちの足し。`tracing` の受け手の見張りの例外の 1 件。

### Out of Boundary

- 描画の命令の実行と GPU の資源。`nicxlive` は命令とバッファを読ませるだけで、何も描かない。
- ブレンドの種類の読み方・マスクのステンシル・DynamicComposite の行列の補正。値は nicxlive のまま渡す。
- パーツの番号から当たり判定を作ること。番号と名前の表を出すところまでを受け持つ。
- areka のほかのクレートから `nicxlive` を使うこと。この spec はどのクレートの依存にも 2 クレートを足さない。
- 上流の不具合の直しと上流への issue。
- モデルを areka の配布物へ入れること。置き場と取り寄せ方だけを決め、同梱は `puppet-sample-shell` が決める。

### Allowed Dependencies

- `nicxlive-sys` の依存: `libz-sys`（機能 `static` だけ・zlib を取り寄せなしでリンクする）。ビルド用の依存: `cc`（機能 `parallel`）。
- `nicxlive` の依存: `nicxlive-sys`・`thiserror`・`tracing`。テスト用の依存は crates.io のクレートだけにする。
- areka のワークスペースのクレート（`wintf`・`dola`・`areka-*`・`*-kit`）への依存は、通常・ビルド用・テスト用のどれにも持たない。
- 依存の向きは `nicxlive` → `nicxlive-sys` → 同梱の C++ の一方向だけにする。`nicxlive` は nicxlive のネイティブのコードを `nicxlive_sys` の口だけを通して呼ぶ。
- shim は、上流の `core/unity_native.cpp` を自分の翻訳単位へ取り込み、そのファイルの中の名前（「shim が頼る上流の名前」の表）を使ってよい。ほかの上流のソースは、公開のヘッダーの名前だけを使う。
- bindgen と libclang は、束縛を作り直す人と Linux の CI のジョブだけが使う。`build.rs` は使わない。

### Revalidation Triggers

次の変更は、下流の `puppet-*` と公開の段に確かめ直しを求める。

- 安全な API の公開の型と関数の形の変更（`Frame`・`Command`・`DrawPart`・`TextureHost`・`Error` の欄と意味）。
- 共有バッファの並び・位置と間隔の単位・命令の窓の決まりの変更。
- 固定したコミットを上げること。命令の数・deform の値・テクスチャの作成の回数が変わりうる（`5308152` と `b406be4` の間で実際に変わった）。
- スレッドの決まり（実行時を持てるスレッドは 1 つ）と、Renderer と Puppet の数の決まりの変更。
- 前提の道具の変更（C++ のコンパイラのほかに道具が要るようになる）。
- shim の構造体の配置の変更（`NICX_SHIM_ABI_VERSION` を上げる）。
- モデルの一覧（URL・SHA-256）と置き場の変更。

## Architecture

### Existing Architecture Analysis

- ワークスペースは `crates/*` の 1 段で、版は `[workspace.package]` の `version` を全クレートが受け継ぐ。2 クレートは `crates/nicxlive-sys/` と `crates/nicxlive/` に置けば、根の `members` を変えずに一員になる。
- areka は C/C++ を直にビルドしていない。ただし `rusqlite` の `bundled` が `cc` クレートで SQLite を x64 と ARM64 でビルドしており、`cc` と `find-msvc-tools` は `Cargo.lock` に在る。この spec は同じ道（`cc`）で C++ をビルドする。
- ワークスペース全体の見張り（`crates/log-capture-kit/tests/`）が 2 クレートにも掛かる。裸の `pub mod bindings` と、`bindings` の道を含む `pub use` は赤になる。`.rs` は 1 ファイル 1,000 行までである。標準ライブラリの一時フォルダの関数は使えない。
- 生成した束縛をリポジトリに置き、検査で食い違いを見る前例が在る（`crates/tool-bindings`）。その生成器は Rust だけで動く。bindgen は libclang が要るので、同じ形の検査は全体テストに入れられない。
- crates.io の公開は `tools/crates-io.ps1` の `$PUBLISH` の 1 か所と、較正の見本で決まる。公開する一覧に足したクレートが crates.io に 1 つも版を持たないと、公開の段の「残りの判定」が止まる。
- 検体の取り寄せ（`tools/sample-fetch.ps1`）は Windows の `curl.exe` と `sample-ghost-kit` の登記に結び付いている。2 クレートは `sample-ghost-kit` に依存できないので、モデルの取り寄せは別の道具にする。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Downstream
        Host[ホストのプログラム]
    end
    subgraph NicxliveCrate
        Renderer[Renderer]
        Puppet[Puppet]
        Frame[Frame]
        HostBridge[HostBridge]
        Gate[RuntimeGate]
        ErrLog[Error と Log]
    end
    subgraph NicxliveSysCrate
        Raw[RawBindings]
        Shim[Shim]
        Build[BuildScript]
        Vendor[VendorTree]
    end
    subgraph Upstream
        Unity[unity_native.cpp]
        Core[nicxlive core]
        Boost[Boost headers]
    end
    Zlib[libz-sys]
    Host --> Renderer
    Host --> Puppet
    Host --> Frame
    Renderer --> Gate
    Renderer --> HostBridge
    Renderer --> Raw
    Puppet --> Raw
    Frame --> Raw
    HostBridge --> Host
    Raw --> Shim
    Shim --> Unity
    Unity --> Core
    Core --> Boost
    Core --> Zlib
    Build --> Vendor
    Build --> Shim
```

**Architecture Integration**:

- 選んだ形: 層を 3 つ重ねる（同梱の C++ → shim と生の束縛 → 安全な API）。`-sys` と安全なクレートを分ける Rust の慣習に合わせた。
- 境目: `nicxlive-sys` は「ビルドできて、C の口で呼べる」までを受け持つ。呼ぶ順・スレッド・寿命・誤りの型は `nicxlive` が受け持つ。shim は呼ぶ順を強制しない（引数とハンドルの検査だけ行う）。
- 保つ前例: `cc` でのネイティブのビルド、生成物をリポジトリに置く束縛、`thiserror` の誤りの型、`tracing` のログ、`target` の下だけに作る一時のファイル。
- 新しい部品の理由: shim は、上流の口が C のコンパイラで読めないことと、メモリからの読み込み・パーツの表・片方の軸の更新が上流の口に無いことを埋める。RuntimeGate は、上流の大域の状態を安全な API の外へ漏らさないために要る。

### 設計で決めたこと（`research.md` 9.2 の 12 項目）

| # | 項目 | 決めたこと | 理由 |
|---|---|---|---|
| 1 | C++ のビルドの細部 | `cc` で 68 本と shim をビルドし、1 つの静的ライブラリにまとめる。指定は `/std:c++20`・`/EHs`・`/utf-8`・`/bigobj`（MSVC）、`-std=c++20`（GCC・Clang）。18 本に `/fp:strict`（MSVC）か `-ffp-contract=off -fno-fast-math` を付ける。`NDEBUG` をいつも定義する。cargo の最適化が 0 のときは C++ を `/O2`（`-O2`）でビルドし、デバッグ情報を付けない。ソースの一覧は `build/sources.rs` に持ち、テストが上流の `CMakeLists.txt` と突き合わせる | 上流の Release の構成に合わせる。`NDEBUG` が無いと C の `assert` がプロセスを落とす（上流に 31 か所）。代わりに、上流の `#ifndef NDEBUG` の検査（80 か所。多くは添え字と長さを確かめて例外を投げる）が消え、`#ifdef NDEBUG` の 3 か所は `std::abort()` になる。意味だけを壊した Aka を 12 種読ませたが、落ちた物は無かった（5 種は失敗を返し、7 種は読めた。`design-validation.md`）。Linux の実測で、最適化なしはテストの時間が約 6 倍・ライブラリが 208 MB になった |
| 2 | Boost の持ち方 | ライブラリ（`boost/` の直下のフォルダ）の単位で持つ。nicxlive が読む 4 つのヘッダーから、条件つきの読み込みも全部たどって届く 26 フォルダと直下の 24 ファイルを丸ごと置く（2,682 本・22.3 MB） | 読まれるヘッダーはコンパイラと版で変わる。ファイル単位だと、crates.io の利用者のコンパイラ（Clang・別の版の MSVC）で足りないヘッダーが出うる |
| 3 | shim の作り | S2: shim の翻訳単位が上流の `core/unity_native.cpp` を `#include` で取り込む。`unity_native.cpp` はビルドの一覧から外す | メモリからの読み込み・読み込みの直後のパーツの表・片方の軸の更新が、ファイルの中の名前に届かないと作れない。S3（同じ役目を書き直す）は約 1,200 行を上流に追従させ続ける |
| 4 | プロセス全体の排他 | 実行時を 1 つのスレッドに縛る。型は `!Send`・`!Sync` にする。別のスレッドが Renderer を持っている間の生成は誤りで断る。同じスレッドの中の呼び直しは、スレッドごとの印で断る | 上流の時計・UUID の表・テクスチャの束縛がスレッドごとの変数で、別のスレッドからの Tick は `bad_function_call` の例外になった（Linux で実行して確認） |
| 5 | 束縛を置くときの細部 | shim の構造体を幅の決まった型だけで作り、3 つの的で同じ配置にする。bindgen（`bindgen-cli` 0.73.2）の出力は 3 つの的で 1 字違わず同じになる。モジュールの名前は `raw`。食い違いは、ヘッダーの指紋のコンパイル時の照合と、Linux の CI の作り直しで見る | 下書きのヘッダーで実際に bindgen を回し、3 つの的の出力が同じ（488 行）と確かめた |
| 6 | ファイルからの読み込み | 安全な API は Rust でファイルを読み、メモリからの読み込みへ渡す。拡張子は見ず、先頭のマジックで形式を見る。shim にはファイルからの読み込みの口も出す | MSVC の `std::ifstream(std::string)` は日本語のパスを開けない見込み。上流のファイルの読み込みも、中身を読んでからメモリの読み込みを呼んでいる |
| 7 | 的のビルドの CI | `windows-2025` で 2 つの MSVC の的 × 2 つの CRT、`windows-11-arm` で ARM64 のテストの実行 × 2 つの CRT、`ubuntu-24.04` で Linux。Rust の版は `release.yml` と同じ値に固定する | ARM64 の道具が入っているイメージが `release.yml` で確かめてある |
| 8 | `cargo about` | 同梱物のライセンスの全文を `crates/nicxlive-sys/licenses/` に置き、`about.toml` の `clarify` でそのファイルを指す。載らないと分かったら `about.hbs` に固定の節を足す | `cargo about` は cargo の依存でない物を自分では拾わない。`clarify` の動きは未検証 |
| 9 | docs.rs | 環境変数 `DOCS_RS` が在るとき、`build.rs` は C++ をビルドしない。docs.rs の的は `x86_64-unknown-linux-gnu` の 1 つにする | 文書の生成はリンクしない。束縛はリポジトリに在るので、C++ が無くても文書は作れる |
| 10 | 片方の軸の更新と今の値 | shim に、添え字でパラメータを指す更新（軸の指定つき）と読み出しを出す。安全な API は値を控えず、読むたびに nicxlive から取る | 物理のドライバが `value` を書き換える（Aka は 34 件のうち 16 件が 120 回の Tick で変わった） |
| 11 | モデルの取り寄せ | 新しい道具 `tools/puppet-model-fetch.ps1` を作る。一覧・出どころの文書・`empty08.inx` は `vendors/puppet_models/` に置く。取り寄せた物は `target/puppet-models/` に置く | 今の取り寄せは `.nar` と `sample-ghost-kit` に結び付いている。置き場を 2 クレートの外にすると、下流の `puppet-sample-shell` も同じ一覧を使える |
| 12 | 実装で測る物 | 3 つとも Linux で測った。2 体のときの時計は結果を変えなかった（180 フレームが 1 体のときと同じ）。物理は `value` を書き換える。5 つのモデルは全ノードが UUID を持ち、読み直しても同じだった。MSVC での測り直しは実装で行う | 「Testing Strategy」の表に、測り直すテストを書いた |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 上流のソース | nicxlive `b406be4`（2026-12-19・BSD-2-Clause） | パペットの読み込みと変形 | `core`・`fmt`・`utils` の 239 ファイル（2.46 MB）と `CMakeLists.txt`・`cmake/`・`LICENSE` を書き換えずに同梱する |
| 同梱のヘッダー | Boost 1.90.0（BSL-1.0） | `property_tree` と `qvm` | `boost-1.90.0-b2-nodocs.tar.xz`（51,942,532 バイト・SHA-256 `9e6bee9ab529fb2b0733049692d57d10a72202af085e553539a05b4204211a6f`）から取る |
| C++ のビルド | `cc` 1.x（機能 `parallel`） | 68 本と shim のコンパイルと、静的ライブラリの作成 | `Cargo.lock` に在る 1.13.0 を使う。機能 `parallel` で `jobserver` が増える |
| zlib | `libz-sys` 1.1（機能 `static`・既定の機能なし） | 上流の PNG の読み書きが使う zlib | `DEP_Z_INCLUDE` で `zlib.h` の置き場を受け取る。新しい依存 |
| 生の束縛 | `bindgen-cli` 0.73.2（作り直す人だけ） | `nicx_shim.h` から `src/raw.rs` を作る | ビルドでは回さない。版は道具の中に固定する |
| 安全な API | Rust 2024・`thiserror` 2・`tracing` 0.1 | 誤りの型とログ | どちらもワークスペースの表に在る |
| 道具 | PowerShell 7 | 同梱の照合・束縛の作り直し・モデルの取り寄せ | Windows と Linux の両方で動く書き方にする。クラウドの Linux のセッションで回すときは、環境の準備で `pwsh` を入れる |
| CI | GitHub Actions（`windows-2025`・`windows-11-arm`・`ubuntu-24.04`） | 3 つの的のビルドとテスト | PR では `pr-check.yml`（配布物と winget の検査）と `manual.yml` も走る |

### MSVC で測る値（タスクの先頭で測る）

| # | 測る値 | 仮の答え | 外れたときに直す所 |
|---|---|---|---|
| M1 | 2 つの的で 68 本と shim がコンパイルとリンクを通るか | 通る | `build.rs` の指定を足す。それでも通らなければ、先へ進まずに的・誤りの文・試した直し方を報告する |
| M2 | `unity_native.cpp` を取り込んだ shim の翻訳単位が MSVC で通るか | 通る | shim の側の書き方を直す。通らなければ S3 に替える（shim の作りが変わる。「設計の討議で決めたこと」1） |
| M3 | MSVC が読む Boost のヘッダーが、同梱の 26 フォルダに収まるか | 収まる | 足りないフォルダを足し、照合の表を作り直す |
| M4 | shim の構造体の配置が 3 つの的で同じか | 同じ（Clang の MSVC 互換の配置で確認） | 欄の型か詰め物を直す。食い違いは `static_assert` がビルドを止める |
| M5 | C++ のビルドの時間（x64 の机・`-j 4`） | 2〜4 分（Linux の 4 コアで 123 秒） | 最適化を `/O1` に下げる。公開前の確認の制限（60 分）を延ばす |
| M6 | `crt-static` のビルドが VC++ の実行時の DLL を読まないか | 読まない（`cc` が `/MT` を選ぶ） | `cc` の `static_crt` を明示する |
| M7 | Windows のリンクに要るライブラリ | `Psapi` だけ（上流の `#pragma comment`）。`bcrypt` は実行時に引く | `cargo:rustc-link-lib` を足す |
| M8 | 5 つのモデルの数と、2 体・3 体の照合が MSVC でも Linux と同じか | 同じ | 数が違えば差し替えて報告する。2 体が混ざれば止めて報告する |
| M9 | `windows-latest`（公開の段）のイメージが、的のビルドの CI を通した `windows-2025` と同じか（走りの記録の「Set up job」の `Image:`） | 同じ（2026-12-29 の走りは、どちらも Visual Studio 2026 のイメージ） | 公開の段の名札を `windows-2025` に替える |
| M10 | 警告 D9025（`/O2` の重なり）などが出ないか | 出ない | 指定の順を直す |

M1 と M2 が外れると spec が止まるか shim の作りが変わる。ほかは `build.rs`・同梱の範囲・CI の設定の直しで済む。

### 実装の順

安全な API を作る前に、2 つの的のビルドとリンクを確かめる。タスクは次の順に並べる。

1. 上流の最新のコミットを確かめる。`b406be4` から進んでいれば、差（ビルドするソース・依存・C API・shim が頼る名前）を確かめてから固定する。
2. 同梱（VendorTree）・`build.rs`・最小の shim（`nicx_shim_abi_version` と `nicx_layout`）・的のビルドの CI を作る。2 つの MSVC の的（動的な CRT と静的な CRT）は、まず開発者の PC でビルドとリンクを通す（M1〜M7。x64 の机から ARM64 をクロスコンパイルする）。Linux と、CI の機械でしか測れない物（`windows-2025` の道具と、`windows-latest` のイメージ・M9）は、ワークツリーのブランチを push して下書きの PR を 1 つ開き、的のビルドの CI で回す。通らなければ、ここで止めて報告する。
3. shim の全部と生の束縛を作り、`nicxlive-sys` のテストを 3 つの的で通す。
4. 安全な API（RuntimeGate → HostBridge → Renderer → Puppet → Frame）を作る。
5. モデルの置き場と取り寄せ、数の照合と 2 体の照合のテストを作る（M8）。
6. 公開の段・ライセンス・文書・steering を直す。

## File Structure Plan

### Directory Structure

```
crates/nicxlive-sys/
├── Cargo.toml                  # links = "nicxlive"・license = "MIT AND Apache-2.0 AND BSD-2-Clause AND BSD-3-Clause AND BSL-1.0 AND HPND-sell-variant"・include の一覧
├── README.md                   # 英語。役割・前提の道具・対応する的・固定したコミット・コミットを上げる手順
├── LICENSE-MIT
├── build.rs                    # C++ のビルドとリンクの届け出。DOCS_RS のときは何もしない
├── build/
│   ├── settings.rs             # 最適化の段・PIN.toml の値・要るコンパイラの名前。build.rs とテストが読む
│   └── sources.rs              # ビルドするソースの一覧（SOURCES・FP_STRICT・TAKEN_BY_SHIM）。build.rs とテストが読む
├── licenses/                   # 同梱物のライセンスの全文（nicxlive・Boost・stb_image・imagefmt・上流の core/licenses の写し）
├── shim/
│   ├── nicx_shim.h             # C で読めるヘッダー。束縛のもと
│   └── nicx_shim.cpp           # unity_native.cpp を取り込み、nicx_* を実装する
├── src/
│   ├── lib.rs                  # raw を公開し直す。固定したコミットの定数。ヘッダーの指紋の照合
│   └── raw.rs                  # bindgen の出力（リポジトリに置く・手で直さない）
├── tests/
│   ├── build_settings_test.rs  # settings.rs の単体テスト
│   ├── layout_test.rs          # nicx_layout の値と Rust の配置の照合
│   ├── source_list_test.rs     # sources.rs と上流の CMakeLists.txt・同梱の木の突き合わせ
│   └── smoke_test/             # 生の束縛の口ごとのテスト（main・runtime・renderer・puppet・tables・frame・support）
└── vendor/
    ├── .gitattributes          # * -text（バイトを変えない）
    ├── PIN.toml                # 固定したコミット・Boost の版・書庫の URL と SHA-256
    ├── MANIFEST.nicxlive.tsv   # 同梱した上流のファイルごとの SHA-256
    ├── MANIFEST.boost.tsv      # 同梱した Boost のファイルごとの SHA-256
    ├── nicxlive/               # 上流の CMakeLists.txt・cmake/・core/・fmt/・utils/・LICENSE（書き換えない）
    └── boost/                  # LICENSE_1_0.txt と boost/ の 26 フォルダ・24 ファイル（書き換えない）

crates/nicxlive/
├── Cargo.toml                  # license = "MIT"・include の一覧（src・README・LICENSE-MIT）
├── README.md                   # 英語。役割・最小の例・絵は描かないこと・ライセンス
├── LICENSE-MIT
├── src/
│   ├── lib.rs                  # クレートの文書（1 フレームの手順・窓・ホスト・スレッド・上流の動き）と公開の出し直し
│   ├── gate.rs                 # RuntimeGate: 実行時の持ち主のスレッド・呼び直しの印・後回しの後始末
│   ├── error.rs                # Error・Result・shim の結果の値からの変換
│   ├── log.rs                  # ログの呼び返しの中継と tracing への出力
│   ├── host.rs                 # TextureHost・TextureDesc・TextureHandle・TextureStats・HostBridge（中継）
│   ├── renderer.rs             # Renderer・RendererConfig・フレームの状態・命令の窓
│   ├── puppet.rs               # Puppet の実体（非公開）・PuppetRef・PuppetMut・パラメータの表・パーツの表・拡大率と平行移動
│   ├── frame.rs                # Frame・Command・DrawPart・MaskDraw・DynamicPass・SharedBuffer・OwnedFrame
│   ├── test_model.rs           # 単体テスト用の手作りのモデル
│   └── *_tests.rs              # 隣のファイルごとの単体テスト
└── tests/
    ├── puppet.rs               # 入口（#[path] の mod の宣言だけ）
    └── puppet/
        ├── common/mod.rs       # モデルの置き場・直列の錠・数えるホスト
        ├── common/raw.rs       # 生の束縛を直に呼ぶ照合の道具
        ├── lifecycle_test.rs   # 生成・読み込み・後始末・スレッド・Puppet の数
        ├── param_test.rs       # パラメータの表と更新
        ├── frame_test.rs       # フレームの順・命令の窓・写し
        ├── host_test.rs        # ホストの失敗・panic・呼び直し・統計
        ├── model_count_test.rs # 5 つのモデルの数の照合
        ├── multi_renderer_test.rs # 2 つ・3 つの Renderer の照合
        ├── part_test.rs        # パーツの番号と表
        ├── command_test.rs     # 命令の種類と中身・頂点ごとの読み口・描き先の情報
        ├── error_test.rs       # 誤りの種類
        ├── log_test.rs         # ログと失敗の文が tracing へ届くこと
        ├── upstream_facts_test.rs # 要件 13 の 7 項目のうちテストで確かめる物
        └── manifest_test.rs    # 2 クレートの Cargo.toml に、ワークスペースのクレートへの依存が無いこと

vendors/puppet_models/
├── .gitattributes              # * -text
├── README.md                   # モデルごとの出どころ・ライセンス・クレジット（1 つの文書）
├── models.tsv                  # 名前・バイト数・SHA-256・URL（取り寄せる 4 つ）
└── empty08.inx                 # git に置く唯一のモデル（702 バイト）

tools/
├── nicxlive-vendor.ps1         # 同梱の照合（ネットなし）・上流との照合と入れ替え（ネットあり）
├── nicxlive-bindings.ps1       # raw.rs の作り直しと -Check
└── puppet-model-fetch.ps1      # models.tsv を読んで取り寄せる。-SelfTest つき

.github/workflows/nicxlive-targets.yml   # 的のビルドの CI
```

### Modified Files

- `Cargo.toml`（根） — `[workspace.dependencies]` に `nicxlive-sys = { version = "=<今の版>", path = "crates/nicxlive-sys" }` を足す。版上げで動かす行が 4 行になる。
- `Cargo.lock` — `nicxlive-sys`・`nicxlive`・`libz-sys`・`jobserver` が加わる。
- `deny.toml`・`about.toml` — 許可の一覧に `BSD-2-Clause` と `BSL-1.0` を足す（依存を足すタスクで行う。`pr-check.yml` が配布物を作る途中でライセンスを検査するため）。`about.toml` に `nicxlive-sys` の `clarify` を足す。
- `THIRD-PARTY-NOTICES.md` — `cargo about generate` で作り直す。
- `tools/crates-io.ps1` — `$PUBLISH` に 2 つを足し、較正の見本（`$good`）を 5 つに合わせる。
- `tools/test-all.ps1` — 段 `puppet model fetch`（`sample fetch` の直後）と、検査の組の `nicxlive vendor check`・`puppet model fetch check` を足す。取り寄せが赤のときは、`sample fetch` が赤のときと同じ段を回さない。
- `.github/workflows/crates-io.yml` — 冒頭の注記を 5 つに直し、段「公開前の確認」の制限を 60 分に、ジョブ全体の制限を 210 分にする（release を待つ 120 分と、後の段の上限 85 分）。
- `doc/crates-io-publish.md` — 出すクレートを 5 つにし、2 クレートの最初の版の出し方・Trusted Publishing の設定・公開の段の機械に要る道具を書く。
- `.claude/skills/release/procedure.md`・`SKILL.md` — 版の行を 4 行にし、公開の段と公開後の確かめを 5 つにする（段 1.3・2.1・3.2・5.1・再開の表と、出し直しの節）。
- `doc/release-flow.md`・`doc/README.md`・根の `README.md` の crates.io の段落・`.claude/skills/update/SKILL.md` — 出すクレートを 5 つに、触らない版の行に `nicxlive-sys` を足す。`release-flow.md` の「タグの前に行う確かめ」には的のビルドの CI も書く。
- `.kiro/steering/tech.md` — 「crates.io への公開」（出すクレートと版の 4 行）・「Testing」（PR で 2 クレートのテストを回す CI がこの 1 つであることと、走る条件・新しい段）・「Required Tools」（C++ のビルドの道具）。
- `.kiro/steering/structure.md` — 2 クレートと `vendors/puppet_models/` の項を足す。
- `README.md`（根）の「前提」 — Visual Studio の C++ のビルドの道具（MSVC・C++20）が要ることを書く。
- `.claude/skills/kiro-complete/SKILL.md`・`.kiro/steering/workflow.md` — PR の使い回しと、的のビルドの CI の緑を待ってからマージする手順を足す（TargetCi の Implementation Notes）。`kiro-complete/SKILL.md` の全体テストの段の一覧に、新しい段と検査も足す。
- `crates/log-capture-kit/tests/with_default_guard_test.rs` — 例外の表に `crates/nicxlive/tests/puppet/log_test.rs` と `crates/nicxlive/src/renderer_tests.rs` の 2 件を理由つきで足し、件数の定数を直す。

## System Flows

### 1 フレームの流れ

```mermaid
sequenceDiagram
    participant U as 利用者
    participant R as Renderer
    participant G as RuntimeGate
    participant S as Shim
    participant N as nicxlive
    participant H as TextureHost
    U->>R: begin_frame
    R->>G: enter
    R->>S: nicx_frame_begin
    S->>N: njgBeginFrame
    N-->>H: create 描き先 2 枚
    R->>G: leave
    U->>R: puppet_mut set
    R->>S: nicx_puppet_param_set
    U->>R: tick
    R->>S: nicx_puppet_tick
    S->>N: 描き先と viewport を入れ直して njgTickPuppet
    U->>R: with_commands
    R->>G: open window
    R->>S: nicx_frame_emit
    S->>N: njgEmitCommands と njgGetSharedBuffers
    N-->>H: create と release
    S-->>R: 命令と共有バッファ
    R->>U: 関数を呼ぶ Frame と host を借用で渡す
    U-->>R: 戻る か panic
    R->>S: nicx_frame_flush
    R->>G: close window と後回しの後始末
```

- 窓を開いている間、RuntimeGate の状態は「窓の中」になる。同じスレッドからの API の呼び出しは、どの Renderer と Puppet に対しても `Error::Reentrant` で断る。値の Drop は後回しの列に入り、窓が閉じた直後に実行する。
- Flush は Drop を持つ見張りが呼ぶ。利用者の関数が panic しても、巻き戻しの途中で Flush と窓の後始末が済む。
- ホストの呼び返しは shim の呼び出しの中で起きる。その間の状態は「呼び出しの中」で、呼び返しの中からの API の呼び出しも `Error::Reentrant` で断る。

### Renderer のフレームの状態

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Begun: begin_frame
    Begun --> Begun: begin_frame
    Ticked --> Begun: begin_frame
    Begun --> Ticked: tick
    Ticked --> Idle: with_commands
    Begun --> Idle: load か unload
    Ticked --> Idle: load か unload
    Idle --> Poisoned: ホストの失敗か panic
    Begun --> Poisoned: ホストの失敗か panicか、Tick の例外
    Ticked --> Poisoned: ホストの失敗か panicか、取り出しの例外
    Poisoned --> [*]: drop か close
```

- `tick` は `Begun` でだけ、`with_commands` は `Ticked` でだけ受ける。ほかの状態では nicxlive を呼ばずに `Error::CallOrder` を返す。Puppet が無い Renderer でも同じ 3 段を踏む（`tick` は何もせずに状態だけ進める）。
- `begin_frame` はどの状態からでも受ける。途中で止めたフレームを捨てて、次のフレームを始められる。
- パラメータの更新・拡大率・平行移動は、窓の外ならどの状態でも受ける。値は次の `tick` から効く。拡大率と平行移動は、安全な API が値を預かり、次の `tick` が上流を呼ぶ直前に shim へ渡す。上流は Tick の後の取り出しでも今の拡大率と平行移動を読むので、`Ticked` で直に渡すと、1 フレームの中に古い値と新しい値の行列が混ざる（`Arch Chan Model.inp` で、DrawPart 39 件のうち 23 件の行列が変わった）。
- ホストの失敗・ホストの panic・Tick か取り出しの中の C++ の例外の後は `Poisoned` になる。フレームの開始の例外は誤りを返すだけで、状態は変わらない（上流の開始は Puppet に触らず、次の開始が描き先を作り直す）。`Poisoned` では、手放すこと・`close`・統計とホストの読み出し・表の読み出しのほかの操作を `Error::Poisoned` で断る。

### 実行時の持ち主

```mermaid
stateDiagram-v2
    [*] --> Free
    Free --> Owned: 最初の Renderer を作る
    Owned --> Owned: 同じスレッドで Renderer を作るか手放す
    Owned --> Free: 最後の Renderer の後始末が済む
    Owned --> Owned: 別のスレッドからの生成は OtherThread で断る
```

- `Free` から `Owned` へ移るときに `nicx_runtime_init` を呼び、ログの呼び返しを設定する。`Owned` から `Free` へ移るときにログの呼び返しを外し、`nicx_runtime_term` を呼ぶ。
- 後始末の順は、Renderer の中で Puppet の後始末 → Renderer の破棄、最後の Renderer の後で実行時の終了になる。Puppet の実体は Renderer の非公開の欄に在り、利用者には借用の読み口（`PuppetRef`・`PuppetMut`）だけを渡す。読み口を入れ替えても指す先は入れ替わらないので、利用者はこの順を破るコードを書けない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.5, 1.6 | 2 クレートとワークスペースの一員 | File Structure | 2 つの `Cargo.toml`（`version.workspace = true`） | — |
| 1.2, 1.3, 1.7, 1.8 | 依存の向きと独立 | Allowed Dependencies・`manifest_test` | `Cargo.toml` の依存の節 | — |
| 1.4 | ネイティブのライブラリの届け出 | BuildScript | `links = "nicxlive"` | — |
| 2.1, 2.2, 2.12, 2.13 | 固定したコミットと記録 | VendorTree | `vendor/PIN.toml`・`NICXLIVE_COMMIT`・README | コミットを上げる手順 |
| 2.3, 2.8, 2.9 | 書き換えない同梱と照合 | VendorTree | `tools/nicxlive-vendor.ps1`（`-Check`・`-Verify`） | — |
| 2.4, 2.6, 2.7 | 包みの中身と大きさ | VendorTree・PublishStage | `Cargo.toml` の `include`・`tools/crates-io.ps1` の判定「大きさ」 | — |
| 2.5, 2.11 | ネットへ出ないビルドと zlib | BuildScript | `libz-sys`（`static`）・`DEP_Z_INCLUDE` | — |
| 2.10 | コミットを上げる手順 | VendorTree・CrateDocs | `nicxlive-sys` の README | コミットを上げる手順 |
| 3.1, 3.4, 3.6, 3.9 | 静的なリンクと出力の置き場 | BuildScript | `cargo:rustc-link-lib=static=nicxlive`・`OUT_DIR` | — |
| 3.2, 3.3, 3.11 | 前提の道具と足りないときの文 | BuildScript・CrateDocs | `build.rs` の誤りの文・README | MSVC で測る値 M1 |
| 3.5, 3.10 | CRT | BuildScript・TargetCi | `cc` の CRT の選び方・取り込み表の検査 | M6 |
| 3.7 | AVX2 を付けない | BuildScript・TargetCi | `build.rs` が出す指定の行 | — |
| 3.8 | 作り直さない | BuildScript | `cargo:rerun-if-changed` | — |
| 4.1, 4.2, 4.3, 4.4, 4.5 | 2 つの的とクロスコンパイル | BuildScript・TargetCi | `cc` の的の選び方 | 実装の順・M1・M2 |
| 4.6, 4.7 | 対応する的の文書と Linux | CrateDocs・TargetCi | README・ジョブ `linux-x64` | — |
| 5.1, 5.2, 5.3, 5.12 | C の口の形 | Shim | `nicx_shim.h` | — |
| 5.4, 5.5, 5.6 | 例外と結果の値とハンドルの検査 | Shim | 例外の受け止め・`NicxResult`・ハンドルの表 | — |
| 5.7, 5.8, 5.9 | 配置の照合 | Shim・RawBindings | `nicx_layout`・`static_assert`・`raw.rs` の配置の照合・`layout_test` | — |
| 5.10, 5.11 | 名前の受け渡し | Shim | `nicx_puppet_param_info`・`nicx_puppet_part_info` | — |
| 5.13 | shim の口の一覧 | Shim | 「shim の関数」の表 | — |
| 5.14, 5.15, 5.16 | 生の束縛 | RawBindings | `src/raw.rs`・ヘッダーの指紋・`tools/nicxlive-bindings.ps1` | — |
| 6.1, 6.12 | Renderer の生成 | Renderer・RuntimeGate | `Renderer::new` | 実行時の持ち主 |
| 6.2, 6.3, 6.4, 6.5 | 読み込み | Renderer・Puppet | `load_file`・`load_bytes` | — |
| 6.6, 6.7, 6.9, 6.13 | 後始末の順と `close` | Renderer・RuntimeGate・HostBridge | `Drop`・`close` | 実行時の持ち主 |
| 6.8 | プロセス全体の排他 | RuntimeGate | `!Send`・持ち主のスレッド | 実行時の持ち主 |
| 6.10, 6.11 | Renderer と Puppet の数 | Renderer | `Renderer::new`・`load_*` | — |
| 7.1, 7.2, 7.12 | パラメータの表 | Puppet | `params`・`param_key` | — |
| 7.3, 7.4, 7.5, 7.6, 7.7, 7.10 | 更新 | Puppet・Shim | `set`・`set_x`・`set_y`・`set_by_name`・`nicx_puppet_param_set` | 1 フレームの流れ |
| 7.8, 7.9 | 値の検査 | Puppet・UpstreamFacts | `set` の検査・クレートの文書 | — |
| 7.11 | 今の値 | Puppet・Shim | `value`・`nicx_puppet_param_get` | — |
| 8.1, 8.2, 8.3, 8.4 | フレームの順 | Renderer | `begin_frame`・`tick`・`with_commands` | Renderer のフレームの状態 |
| 8.5, 8.6, 8.8, 8.9 | 命令の窓 | Renderer・Frame | `with_commands`・`Frame::to_owned` | 1 フレームの流れ |
| 8.7 | 窓の間の排他 | RuntimeGate | 呼び直しの印・後回しの後始末 | 1 フレームの流れ |
| 8.10 | 拡大率と平行移動 | Puppet | `set_scale`・`set_translation` | — |
| 9.1, 9.2, 9.3, 9.4, 9.5 | 命令の中身 | Frame・Shim | `Command`・`DrawPart`・`ApplyMask`・`DynamicPass`・`NicxCommand` | — |
| 9.6, 9.7, 9.8 | 共有バッファ | Frame・CrateDocs | `SharedBuffer`・`DrawPart::positions` | — |
| 9.9 | 描き先の情報 | Renderer | `render_targets` | — |
| 9.10, 9.11 | 意味づけをしない | Frame | `DrawPart::blend_mode`（`i32`） | — |
| 10.1, 10.7 | 命令のパーツの番号 | Shim・Frame | `NicxPartPacket::part_id`・`DrawPart::part_id` | — |
| 10.2, 10.3, 10.4, 10.5, 10.6 | パーツの表 | Puppet・Shim | `parts`・`part_name`・`nicx_puppet_part_info` | — |
| 10.8 | UUID の無いノードの番号の文書 | CrateDocs | `nicxlive/src/lib.rs` と `PartId` の文書 | — |
| 11.1, 11.2, 11.3, 11.4, 11.8 | ホストへの頼み | HostBridge・CrateDocs | `TextureHost` | 1 フレームの流れ |
| 11.5, 11.10 | ホストの失敗 | HostBridge・Renderer | `Error::Host`・`Error::Poisoned` | Renderer のフレームの状態 |
| 11.6, 11.7 | panic と呼び直し | HostBridge・RuntimeGate | `catch_unwind`・`Error::Reentrant` | 1 フレームの流れ |
| 11.9 | 統計 | HostBridge | `texture_stats`・`close` | — |
| 12.1, 12.2, 12.3 | 誤りの型 | ErrorLog | `Error` | — |
| 12.8 | 例外の後は後始末だけ受ける | Renderer・ErrorLog | `Error::Exception`・`Error::Poisoned` | Renderer のフレームの状態 |
| 12.4, 12.5, 12.6, 12.7 | ログ | ErrorLog・Shim | `nicx_set_log_callback`・`nicx_last_error_message`・`tracing` の出所 `nicxlive::native` | — |
| 13.1, 13.2, 13.3, 13.4 | 上流の動きの確かめ | UpstreamFacts | 「上流の動き」の表・`upstream_facts_test` | — |
| 14.1, 14.2, 14.3, 14.4, 14.5, 14.6 | 数の照合 | ModelShelf・テスト | `model_count_test`・`host_test` | — |
| 14.7, 14.11 | テストの置き場と欠けたモデル | テストの `common` | `CARGO_TARGET_TMPDIR`・失敗の文 | — |
| 14.8, 14.9, 14.10, 14.12, 14.14, 14.15 | モデルの出どころと取り寄せ | ModelShelf | `vendors/puppet_models/`・`tools/puppet-model-fetch.ps1` | — |
| 14.13 | 全体テスト | ModelShelf・テスト | `tools/test-all.ps1` の新しい段 | — |
| 14.16, 14.17, 14.18 | 2 体と 3 体の照合 | テスト | `multi_renderer_test` | — |
| 15.1, 15.2, 15.3, 15.4, 15.5, 15.10, 15.11 | CI のジョブ | TargetCi | ジョブの表 | — |
| 15.6, 15.7, 15.8, 15.9 | CI のきっかけと権限 | TargetCi | `on:`・`permissions:` | — |
| 15.12 | 方針の文書 | CrateDocs | `tech.md` の Testing | — |
| 15.13, 15.14 | 完了の手順（PR の使い回しと緑待ち） | TargetCi | `kiro-complete/SKILL.md`・`workflow.md` | — |
| 16.1, 16.2, 16.3, 16.4, 16.5, 16.12 | 公開前の確認の道具 | PublishStage | `tools/crates-io.ps1` の `$PUBLISH` と較正の見本 | — |
| 16.6, 16.7 | 公開の段 | PublishStage | `.github/workflows/crates-io.yml` | M9 |
| 16.8, 16.13, 16.14 | 最初の版 | PublishStage | `doc/crates-io-publish.md` | — |
| 16.9, 16.10, 16.11 | 手順書とスキルと steering | PublishStage | `doc/crates-io-publish.md`・`procedure.md`・`tech.md` | — |
| 17.1, 17.2, 17.3, 17.8 | 包みのライセンス | LicenseSet | `licenses/`・`license` の欄 | — |
| 17.4, 17.5, 17.6, 17.9 | ライセンスの検査 | LicenseSet | `deny.toml`・`about.toml`・`THIRD-PARTY-NOTICES.md` | — |
| 17.7 | 名前と URL | CrateDocs | 2 つの README | — |
| 18.1, 18.2, 18.4, 18.6 | README | CrateDocs | 2 つの README・README の例の doctest | — |
| 18.3, 18.5 | クレートの文書 | CrateDocs | `nicxlive/src/lib.rs` と公開の型の文書 | — |
| 18.7 | docs.rs | BuildScript・CrateDocs | `DOCS_RS`・`[package.metadata.docs.rs]` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| VendorTree | nicxlive-sys | 上流のソースと Boost を書き換えずに持ち、照合する | 2.1〜2.4, 2.6〜2.10, 2.12, 2.13 | 上流のリポジトリ (P0)・Boost の書庫 (P0) | Batch |
| BuildScript | nicxlive-sys | C++ をビルドし、リンクを届け出る | 1.4, 2.5, 2.11, 3.1〜3.11, 4.1〜4.5, 18.7 | `cc` (P0)・`libz-sys` (P0)・VendorTree (P0) | Batch |
| Shim | nicxlive-sys | nicxlive の口を C の形で出し直す | 5.1〜5.13, 7.5, 7.11, 10.1〜10.7, 12.5 | `unity_native.cpp` (P0) | Service, State |
| RawBindings | nicxlive-sys | shim の口の Rust の宣言と、ヘッダーとの食い違いの検査 | 5.7〜5.9, 5.14〜5.16 | Shim (P0)・bindgen (P1) | Service |
| RuntimeGate | nicxlive | 実行時の持ち主のスレッド・呼び直しの検知・後回しの後始末 | 6.1, 6.7, 6.8, 8.7, 11.7 | RawBindings (P0) | State |
| Renderer | nicxlive | Renderer の寿命・フレームの状態・命令の窓 | 6.1〜6.13, 8.1〜8.9, 9.9, 12.8 | RuntimeGate (P0)・HostBridge (P0) | Service, State |
| Puppet | nicxlive | パラメータの表と更新・パーツの表 | 7.1〜7.12, 8.10, 10.2〜10.6 | RawBindings (P0) | Service |
| Frame | nicxlive | 命令と共有バッファの読み口 | 8.6, 8.9, 9.1〜9.8, 9.10, 9.11, 10.1 | RawBindings (P0) | Service |
| HostBridge | nicxlive | テクスチャの呼び返しを利用者のホストへ中継する | 11.1〜11.10, 6.9 | RuntimeGate (P0) | Service, State |
| ErrorLog | nicxlive | 誤りの型とログ | 12.1〜12.8 | `thiserror` (P0)・`tracing` (P0) | Service |
| UpstreamFacts | 文書とテスト | 上流の動きの確かめと記録 | 13.1〜13.4 | Shim (P0) | — |
| ModelShelf | リポジトリ | テスト用のモデルの一覧・文書・取り寄せ | 14.7〜14.15 | GitHub の配信 (P1) | Batch |
| TargetCi | CI | 3 つの的のビルドとテスト | 15.1〜15.14, 3.10, 4.7 | GitHub Actions (P0) | Batch |
| PublishStage | 道具と文書 | crates.io の公開の段に 2 クレートを足す | 16.1〜16.14 | `tools/crates-io.ps1` (P0) | Batch |
| LicenseSet | 道具と文書 | ライセンスの全文と検査の設定 | 17.1〜17.9 | `cargo deny`・`cargo about` (P0) | — |
| CrateDocs | 文書 | README とクレートの文書 | 2.2, 2.10, 3.2, 4.6, 10.8, 15.12, 17.7, 18.1〜18.7 | — | — |

要件 1.1〜1.3・1.5〜1.8 は File Structure Plan と Allowed Dependencies（と `manifest_test`）が、14.1〜14.6・14.16〜14.18 は Testing Strategy のテストが受ける。部品ごとの対応は Requirements Traceability の表に在る。

### nicxlive-sys

#### VendorTree

| Field | Detail |
|-------|--------|
| Intent | 上流のソースと Boost のヘッダーを、決めた出どころと 1 字違わないまま持つ |
| Requirements | 2.1, 2.2, 2.3, 2.4, 2.6, 2.7, 2.8, 2.9, 2.10, 2.12, 2.13 |

**Responsibilities & Constraints**

- `vendor/nicxlive/` に、固定したコミットの `CMakeLists.txt`・`cmake/`・`core/`・`fmt/`・`utils/`・`LICENSE` を置く。`CMakeLists.txt` と `cmake/` はビルドに使わず、ソースの一覧の突き合わせに使う。
- `vendor/boost/` に、Boost 1.90.0 の `LICENSE_1_0.txt` と、`boost/` の 26 フォルダと直下の 24 ファイルを置く。範囲は「nicxlive が読む 4 つのヘッダー（`property_tree/ptree.hpp`・`property_tree/json_parser.hpp`・`qvm/mat.hpp`・`qvm/mat_operations.hpp`）から、`#include` の行と文字列の中のパスを条件によらず全部たどり、届いたヘッダーの在るフォルダと直下のファイル」と決める。この決め方はコンパイラに依らない。
- `vendor/PIN.toml` が、固定したコミットの番号と日付・Boost の版・書庫の URL と SHA-256 を持つ。`build.rs` がこれを読んで環境変数 `NICXLIVE_SYS_COMMIT` と `NICXLIVE_SYS_BOOST_VERSION` で渡し、`lib.rs` の定数 `NICXLIVE_COMMIT` と `BOOST_VERSION` になる。README の値は照合の道具が `PIN.toml` と比べる。
- 2 つの照合の表は、ファイルごとの相対パスと SHA-256 を持つ。上流の表は固定したコミットの `git ls-tree` の順で、Boost の表は書庫の中身から作る。
- 同梱の相対パスは最長 71 字である。照合の道具は、`vendor/` からの相対パスが 100 字を超えるファイルを赤にする。
- 包み（`.crate`）には `vendor/` の全部を入れる。大きさは圧縮後 3.4 MB を下回る見込みで（34 フォルダで測った Boost の 2.9 MB と nicxlive の 0.5 MB の和）、10 MB の上限に収まる。

**Contracts**: Batch [x]

##### Batch / Job Contract（`tools/nicxlive-vendor.ps1`）

| 形 | Trigger | Input / validation | Output | Idempotency |
|---|---|---|---|---|
| `-Check`（既定） | 全体テストの検査の組・手で | `vendor/` の実物と 2 つの表。ネットを使わない | 違うファイル・表に無いファイル・欠けたファイル・長すぎるパス・README と `PIN.toml` の食い違いを名前つきで示し、1 つでもあれば終了コード 1 | 何も書かない |
| `-Verify` | 開発者が手で | `PIN.toml` のコミットの上流と Boost の書庫を `target/nicxlive-vendor/` へ取り寄せ、書庫の SHA-256 を確かめる | 2 つの表が上流の実物と同じかを示す | 追跡されたファイルを書き換えない |
| `-Update -Commit <番号>` | コミットを上げるとき | 上流のコミットと Boost の版 | `vendor/nicxlive/`・`vendor/boost/`・2 つの表・`PIN.toml` を入れ替える | 同じ引数なら同じ結果 |

**固定したコミットを上げる手順**（`nicxlive-sys` の README に書く）:

1. `tools/nicxlive-vendor.ps1 -Update -Commit <番号>` でソースと表を入れ替え、`-Check` を緑にする。
2. 差を確かめる。⑴ ビルドするソース（`source_list_test` が上流の `CMakeLists.txt` と一覧の食い違いを示す）。⑵ 依存（Boost の版・`find_package` の行）。⑶ C API（`core/unity_native.hpp`）。⑷ shim が頼る上流の名前（shim がコンパイルできるか）。⑸ `njgLoadPuppet` の本体（shim のメモリからの読み込みが写している手順）。
3. 3 つの的でビルドとテストを回す。モデルの数（要件 14 の表）を数え直し、違う値は差し替えて開発者へ報告する。
4. README とクレートの文書のコミットの番号を直す（`PIN.toml` と食い違うと `-Check` が赤になる）。

**Implementation Notes**

- Integration: `vendor/.gitattributes` に `* -text` を置き、根の `* text=auto eol=lf` がバイトを変えないようにする。Boost は改行が LF の tar の書庫から取る（zip は CRLF である）。
- Risks: リポジトリが約 25 MB 増える（「設計の討議で決めたこと」3）。MSVC が 26 フォルダの外のヘッダーを読むと分かったら、範囲の決め方に測った一覧を足す（M3）。

#### BuildScript

| Field | Detail |
|-------|--------|
| Intent | `cargo build` の中で nicxlive と shim をビルドし、静的なリンクを届け出る |
| Requirements | 1.4, 2.5, 2.11, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 3.10, 3.11, 4.1, 4.2, 4.3, 4.4, 4.5, 18.7 |

**Responsibilities & Constraints**

- ビルドするソースは `build/sources.rs` の 3 つの一覧で決まる。`SOURCES` は 68 本（上流の 69 本から `core/unity_native.cpp` を除いた物）、`FP_STRICT` は 18 本（上流が浮動小数点の指定を付ける 9 本と `core/imagefmt/` の 9 本）、`TAKEN_BY_SHIM` は shim が取り込む 1 本である。上流のテストと共有ライブラリは一覧に無いので作らない。
- 2 つの `cc::Build` を使う。1 つ目が `FP_STRICT` を浮動小数点の指定つきで中間のファイルまでコンパイルする。2 つ目が残りのソースと `shim/nicx_shim.cpp` をコンパイルし、1 つ目の中間のファイルと合わせて、静的ライブラリ `nicxlive` を 1 つ作る。ライブラリを 1 つにするので、リンクの順の問題が起きない。
- include の道は `vendor/nicxlive/core`・`vendor/nicxlive/core/third_party`・`vendor/nicxlive`・`vendor/boost`・`shim`・`DEP_Z_INCLUDE` である。
- 指定: C++20。MSVC では `/EHs`（`cc` 1.13.0 は付けないので `build.rs` が渡す。`/EHsc` は `extern "C"` の関数が例外を投げないとみなすので、上流の `njg*` から出た例外を shim の `catch` が受け止められず、プロセスが落ちる）・`/utf-8`・`/bigobj`。定義は `NDEBUG` だけを足す。警告は出さない。AVX2 向けの指定は、どの的でも付けない。
- 最適化: cargo の `OPT_LEVEL` が 0 のときは 2 にする。1 以上・`s`・`z` はそのまま使う。デバッグ情報は付けない。
- CRT: `cc` は cargo の `crt-static` を見て `/MT` か `/MD` を選び、デバッグ用の CRT を選ばない。この既定に任せる。
- リンクの届け出: `cargo:rustc-link-lib=static=nicxlive`（`cc` が出す）。GNU の的では `cc` が C++ の標準ライブラリを足す。Linux では `pthread` を足す。zlib は `libz-sys` が届け出る。
- 作り直しの条件: `cargo:rerun-if-changed` を `build.rs`・`build/`・`shim/`・`vendor/` に出す。環境変数は `cc` が届け出る物と `DOCS_RS` を見る。
- 出力は `OUT_DIR` だけに置く。ネットへ出ない。
- `DOCS_RS` が在るときは、定数の環境変数だけを出して終わる（C++ をビルドせず、リンクも届け出ない）。
- コンパイラが見つからないときは、`cc` の誤りに「nicxlive-sys needs a C++20 compiler」と、的ごとの道具の名前（MSVC の的: Visual Studio 2022 以降の C++ のビルドの道具、ARM64 は部品 `VC.Tools.ARM64`。Linux: g++ 11 以降か、それに当たる Clang）を足して失敗させる。C のコンパイラも無い機（Visual Studio が無い・ARM64 の部品が無い）では、cargo が先にビルドする `libz-sys` が `cc` の誤りで止まり、この文は出ない。`build.rs` からは直せないので、README にその誤りの文と入れる物を書く。
- 指定の記録: 2 つのビルドのコンパイラの指定を、`nicxlive-sys: flags:` で始まる行で標準出力へ出す。cargo はこの行を `target/<的>/<プロファイル>/build/` の下に残す。ファイルの場所と名前は cargo の版で変わる（1.101.0 は `nicxlive-sys/<番号>/run/stdout`）。CI の AVX2 の検査がこの行を読む。

**Dependencies**

- Outbound: VendorTree — ソースとヘッダー (P0)
- External: `cc` — コンパイラの検出・的と CRT の指定 (P0)。`libz-sys` — zlib のビルドと include の道 (P0)

**Contracts**: Batch [x]

##### Batch / Job Contract

- Trigger: `cargo build`（`nicxlive-sys` をビルドするとき）。
- Input / validation: 一覧のソースが全部在ること（無ければファイルの名前を示して失敗）。
- Output: `OUT_DIR` の静的ライブラリと、cargo への届け出の行。
- Idempotency: 入力が変わらなければ、cargo はこのスクリプトを回し直さない。

**Implementation Notes**

- Validation: `source_list_test` が、⑴ `SOURCES` と `TAKEN_BY_SHIM` を合わせた物が、上流の `CMakeLists.txt` と `cmake/*.cmake` の `.cpp` の集まりと同じ、⑵ `FP_STRICT` が、上流の浮動小数点の指定の付いたソースと `core/imagefmt/` のソースの集まりと同じ、⑶ 同梱の木の `.cpp` が全部どれかの一覧に在る、の 3 つを確かめる。上流がソースを足したのに一覧へ写し忘れると、このテストが赤になる。
- Risks: MSVC の 2 つの的でコンパイルできるかは未検証である（M1・M2）。ビルドの時間は Linux の 4 コアで 123 秒だった（`-O2`）。

#### Shim

| Field | Detail |
|-------|--------|
| Intent | nicxlive の口を C のコンパイラで読める形で出し直し、上流の口に無い操作を足す |
| Requirements | 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.9, 5.10, 5.11, 5.12, 5.13, 7.5, 7.11, 10.1, 10.2, 10.6, 10.7, 12.5 |

**Responsibilities & Constraints**

- `nicx_shim.h` は `<stddef.h>` と `<stdint.h>` だけを読む。構造体の欄は `int32_t`・`uint32_t`・`uint64_t`・`float` とその配列だけで、ポインタ・`size_t`・`bool` を欄に持たない。ポインタと長さは関数の引数で渡す。この形で、3 つの的の配置が同じになる。
- ハンドルは不透明なポインタ（`NicxRenderer*`・`NicxPuppet*`）で、shim が持つ表に載っている物だけを受ける。NULL と表に無い値は `NICX_INVALID_ARGUMENT` を返す。
- どの関数も本体を `try` で包む。`std::exception` と、それ以外の例外（上流は D の実行時を写した型も投げる）を受け止め、文をスレッドごとの「最後の誤りの文」に入れて `NICX_EXCEPTION` を返す。読み込みの中の例外だけは、上流の `njgLoadPuppet` と同じく `NICX_FAILURE` にする。
- 上流の構造体（`NjgQueuedCommand` など）は外へ出さない。`nicx_frame_emit` が、Renderer ごとの作業用の配列へ `NicxCommand` として写す。インデックスは 1 フレームぶんを 1 本の配列へ写し、命令は位置と数で指す。配列は容量を保つので、慣らした後は確保が起きない。
- パーツの番号は上流のノードの UUID（`uint32_t`）である。`nicx_frame_emit` が、上流の `backend->queue` の同じ添え字の `PartDrawPacket::node` から読む。上流のソースは変えない。
- `nicx_puppet_tick` と `nicx_frame_emit` は、上流を呼ぶ前に、その Renderer の描き先（`setCurrentRenderBackend`）と viewport（`inSetViewport`）を入れ直す。2 つの Renderer のフレームを交互に進めても、ほかの Renderer の大域の値が残らない。
- 上流の時計はプロセスに 1 つで、どの Puppet の Tick でも進む。shim は Puppet ごとに時刻を持ち、上流の時計（`gUnityTimeTicker`）か「前の時刻」（`lastTime()`）がその値と違うときは、Tick の直前に合わせてから `njgTickPuppet` を呼ぶ。失敗した Tick は時刻を進めない。合わせないと、Puppet が N 体のとき `currentTime()` が N 倍の速さで進み、sine の自動の動きが 1 体だけのときと変わる。
- `nicx_runtime_init` は `njgRuntimeInit` の後で `inUpdate` を 1 回呼ぶ。始まっている実行時をほかのスレッドから始めると、上流は黙って受ける。この呼び出しが例外になり、`NICX_EXCEPTION` で断れる。
- shim は 1 つの Renderer に 1 つの Puppet だけを受ける（2 つ目は `NICX_INVALID_ARGUMENT`）。Renderer を破棄するときに Puppet が残っていれば、先に後始末する。
- shim は呼ぶ順（フレームの開始 → Tick → 取り出し）を強制しない。

**shim が頼る上流の名前**（`core/unity_native.cpp` のファイルの中の名前。変わればコンパイルが落ちる）

| 名前 | 使う所 |
|---|---|
| `gMutex`・`gRenderers`・`gPuppets` | ハンドルから `RendererCtx`・`Puppet` を引く。読み込みの結び付け |
| `RendererCtx::backend`・`puppetHandles` | 描き先の入れ直し・命令ごとのパーツの番号・Puppet の数の検査 |
| `PuppetCtx::puppet` | パラメータの添え字での読み書き・パーツの表 |
| `ensurePuppetTextures`・`applyTextureCommands` | メモリからの読み込みの後半（上流の `njgLoadPuppet` と同じ順） |
| `unityLog`・`gLogCallback`・`gLogUserData` | メモリからの読み込みのログ。ファイルからの読み込みの誤りの文（上流はログにだけ出す）の控え |

公開のヘッダーから使う名前: `fmt::inLoadPuppetFromMemory`・`fmt::inVerifyMagicBytes`・`Puppet::getAllParts`・`Puppet::parameters`・`Node::uuid`・`Node::name`・`PartDrawPacket::node`・`QueueRenderBackend::queue`・`setCurrentRenderBackend`・`getCurrentRenderBackend`・`inSetViewport`・`inViewportWidth`・`inPopViewport`・`inUpdate`・`inDrainPendingTextureDisposals`。

**Contracts**: Service [x] / State [x]

##### Service Interface（shim の関数）

どの関数も `NicxResult`（`uint32_t`。`NICX_OK` 0・`NICX_INVALID_ARGUMENT` 1・`NICX_FAILURE` 2・`NICX_EXCEPTION` 3）を返す。例外は `nicx_shim_abi_version` だけである。構造体の定義は「Supporting References」に在る。

| 関数 | 役目 | 上流の何を使うか |
|---|---|---|
| `nicx_shim_abi_version()` | `NICX_SHIM_ABI_VERSION` を返す | — |
| `nicx_layout(which, out_values, capacity, out_count)` | 構造体 1 つの大きさ・整列・欄ごとの位置を返す | `sizeof`・`offsetof` |
| `nicx_last_error_message(buffer, capacity, out_length)` | このスレッドの最後の誤りの文を写す | — |
| `nicx_runtime_init()`・`nicx_runtime_term()` | 実行時の初期化と終了 | `njgRuntimeInit`＋`inUpdate`・`njgRuntimeTerm` |
| `nicx_set_log_callback(callback, user_data)` | ログの呼び返しを設定する（NULL で外す） | `njgSetLogCallback` |
| `nicx_renderer_create(w, h, user_data, create, update, release, out)` | Renderer を作る。呼び返しは shim の中継を通る | `njgCreateRenderer` |
| `nicx_renderer_destroy(renderer)` | 残った Puppet を後始末してから破棄する | `njgUnloadPuppet`・`njgDestroyRenderer` |
| `nicx_renderer_render_targets(renderer, out)` | 描き先の情報 | `njgGetRenderTargets` |
| `nicx_renderer_texture_stats(renderer, out)` | 上流が数えたテクスチャの統計 | `njgGetTextureStats` |
| `nicx_puppet_load_file(renderer, path, path_length, out)` | ファイルからの読み込み（上流の道のまま） | `njgLoadPuppet` |
| `nicx_puppet_load_memory(renderer, data, length, out)` | メモリからの読み込み。先頭のマジックが合わなければ `NICX_FAILURE` | `inLoadPuppetFromMemory` と、`njgLoadPuppet` の後半と同じ手順 |
| `nicx_puppet_unload(puppet)` | Puppet の後始末 | `njgUnloadPuppet` |
| `nicx_puppet_param_count(puppet, out)`・`nicx_puppet_param_info(puppet, index, out_info, name_buffer, name_capacity, out_name_length)` | パラメータの一覧。名前は呼び手のバッファへ写し、長さを返す | `Puppet::parameters` |
| `nicx_puppet_param_get(puppet, index, out_value)` | 今の値と `latestInternal` | 同上 |
| `nicx_puppet_param_set(puppet, index, axes, x, y)` | `axes` の軸だけを書く（`NICX_AXIS_X` 1・`NICX_AXIS_Y` 2）。1 軸のパラメータに Y を指すと `NICX_INVALID_ARGUMENT` | 同上 |
| `nicx_puppet_part_count(puppet, out)`・`nicx_puppet_part_info(puppet, index, out_part_id, name_buffer, name_capacity, out_name_length)` | パーツの一覧（木をたどる順） | `Puppet::getAllParts` |
| `nicx_puppet_set_scale(puppet, sx, sy)`・`nicx_puppet_set_translation(puppet, tx, ty)` | 拡大率と平行移動 | `njgSetPuppetScale`・`njgSetPuppetTranslation` |
| `nicx_frame_begin(renderer, w, h)` | フレームの開始 | `njgBeginFrame` |
| `nicx_puppet_tick(puppet, delta_seconds)` | Tick | `njgTickPuppet` |
| `nicx_frame_emit(renderer, out_command_count)` | 命令の取り出し・共有バッファの取り出し・`NicxCommand` への写し | `njgEmitCommands`・`njgGetSharedBuffers` |
| `nicx_frame_commands(renderer, out_commands, out_count)`・`nicx_frame_indices(renderer, out_indices, out_count)`・`nicx_frame_shared_buffer(renderer, which, out_data, out_vertex_count)` | 直前の `nicx_frame_emit` の結果を指すポインタと数を返す | shim の作業用の配列 |
| `nicx_frame_flush(renderer)` | Flush | `njgFlushCommandBuffer` |

- Preconditions: ハンドルは shim が返した物で、まだ破棄していない。出力のポインタは NULL でない。
- Postconditions: 名前のバッファが短いとき、shim はバッファの外へ書かず、要る長さを返す（結果は `NICX_OK`）。`nicx_frame_*` の読み取りが結果を返すのは、最後に取り出した Renderer だけである。どの Renderer のでも、次のフレームの開始・Tick・取り出し・Flush・読み込み・後始末・破棄か、実行時の終了までが有効で、その後と、失敗した取り出しの後は NULL と 0 を `NICX_OK` で返す（共有バッファはプロセスに 1 組で、中身が動くため）。取り出しは Tick 1 回につき 1 回だけ行う。Tick をせずに 2 回目を取り出すと、上流は命令の一部を出さない。
- Invariants: shim の関数から例外は出ない。構造体の大きさと欄の位置は、`nicx_shim.cpp` の `static_assert` の数と同じである。

##### State Management

- State model: shim は、Renderer ごとの控え（上流のハンドル・ホストの呼び返し・フレームの viewport・Puppet・`NicxCommand` の配列・インデックスの配列・共有バッファのポインタ）と、Puppet ごとの控え（上流のハンドル・持ち主の Renderer）を持つ。
- Concurrency strategy: shim は自分の排他を持たない。呼び手が 1 つのスレッドからだけ呼ぶ（安全な API の RuntimeGate が守る）。

**Implementation Notes**

- Integration: メモリからの読み込みは、上流の `njgLoadPuppet` の後半（Part のテクスチャの結び直し・Projectable の印・`rescanNodes`・`build`・表への登録・テクスチャの作成）を同じ順で行う。上流がこの手順を変えると食い違うので、テスト `memory_load_matches_file_load` が、ファイルからの読み込み（上流の道）とメモリからの読み込みの結果（パラメータ・パーツ・命令・頂点と deform の値）が同じことを確かめる。
- Validation: `nicx_shim.cpp` に、構造体ごとの大きさと欄ごとの位置の `static_assert` を置く。数は的に依らない 1 組である。
- Risks: 上流がファイルの中の名前を変えると shim がコンパイルできなくなる。コミットを上げるときに気づける。
- 命令の写し: ノードが NULL の命令のパーツの番号は 0 にする。知らない種類・32 ビットに収まらない大きさ・上流の列との数の食い違いは、例外でなく `NICX_FAILURE` にする。Tick か取り出しの途中の例外の後は、前の描き先に戻し、上流に残った viewport とカメラも取り除く。
- 命令の数はフレームごとに変わる: 上流は、中身の変わらない動的な合成を描き直す命令を出さない（`Arch Chan Model.inp` は 1 フレーム目が 49 件で、次からは減る）。描く側は、合成の描き先のテクスチャをフレームをまたいで持ち続ける。

#### RawBindings

| Field | Detail |
|-------|--------|
| Intent | shim の口の Rust の宣言を、3 つの的で同じ 1 つのファイルとして出す |
| Requirements | 5.7, 5.8, 5.9, 5.14, 5.15, 5.16 |

**Responsibilities & Constraints**

- `src/raw.rs` は `tools/nicxlive-bindings.ps1` が `bindgen-cli`（版を道具の中に固定）で作る。指定は `--use-core`・`--allowlist-function 'nicx_.*'`・`--allowlist-type 'Nicx.*'`・`--allowlist-var 'NICX_.*'`・`--no-doc-comments`・`--merge-extern-blocks`・`--rust-edition 2024`・`--rust-target 1.85`（bindgen の既定の的 1.82 には 2024 edition が無い）と、Clang への `-x c -std=c11 --target=x86_64-pc-windows-msvc -ffreestanding` である。的を固定するので、Windows でも Linux でも同じ出力になる。
- bindgen は、構造体ごとの大きさ・整列・欄ごとの位置の照合を定数の式として出す。構造体の配置が的に依らないので、この照合は 3 つの的のどれでもコンパイルの時点で効く。
- 道具は `raw.rs` の先頭に、ヘッダーの指紋（`nicx_shim.h` のバイト列の FNV-1a 64 ビット）の定数を書く。`lib.rs` は、`include_bytes!` で読んだヘッダーの指紋をコンパイルの時点で計算し、定数と違えばコンパイルを失敗させる。libclang の無い机でも、ヘッダーを直して束縛を作り直していない状態は赤になる。
- `lib.rs` は `mod raw;` と `pub use raw::*;` で口を出す。モジュールの名前に `bindings` を使わない。`raw.rs` は 1,000 行に収める（下書きのヘッダーで 488 行）。道具は、超えたら失敗する。
- `build.rs` は bindgen を呼ばない。`nicxlive-sys` の依存に bindgen は無い。

**Contracts**: Service [x]

##### Service Interface

```rust
// crates/nicxlive-sys/src/lib.rs
mod raw;
pub use raw::*;

/// 固定したコミット（vendor/PIN.toml の値）。
pub const NICXLIVE_COMMIT: &str = env!("NICXLIVE_SYS_COMMIT");
/// 同梱した Boost の版。
pub const BOOST_VERSION: &str = env!("NICXLIVE_SYS_BOOST_VERSION");
```

**Implementation Notes**

- Validation: `layout_test` が、`nicx_layout` の返す値（C++ のコンパイラが計算した大きさと位置）と、Rust の `size_of`・`align_of`・`offset_of!` を、全部の構造体と欄で比べる。Linux の CI のジョブが `tools/nicxlive-bindings.ps1 -Check`（作り直して `raw.rs` と比べる）を回す。
- Risks: 手で `raw.rs` だけを直すと、指紋の照合では見つからない。Linux の CI の `-Check` が見つける。

### nicxlive

公開の API の全体を先に示す。型の欄と細かい決まりは、後の部品ごとの節に書く。

```rust
pub type Result<T> = core::result::Result<T, Error>;

pub struct RendererConfig { pub viewport_width: u32, pub viewport_height: u32 }

pub struct Renderer<H: TextureHost + 'static> { /* !Send・!Sync */ }

impl<H: TextureHost + 'static> Renderer<H> {
    pub fn new(config: RendererConfig, host: H) -> Result<Self>;
    pub fn load_file(&mut self, path: impl AsRef<std::path::Path>) -> Result<PuppetMut<'_>>;
    pub fn load_bytes(&mut self, bytes: &[u8]) -> Result<PuppetMut<'_>>;
    pub fn unload(&mut self) -> Result<()>;
    pub fn puppet(&self) -> Option<PuppetRef<'_>>;
    pub fn puppet_mut(&mut self) -> Option<PuppetMut<'_>>;
    pub fn begin_frame(&mut self, viewport_width: u32, viewport_height: u32) -> Result<()>;
    pub fn tick(&mut self, delta_seconds: f64) -> Result<()>;
    pub fn with_commands<R>(&mut self, f: impl FnOnce(&Frame<'_>, &mut H) -> R) -> Result<R>;
    pub fn render_targets(&self) -> Result<RenderTargets>;
    pub fn texture_stats(&self) -> TextureStats;
    pub fn host(&self) -> &H;
    pub fn host_mut(&mut self) -> &mut H;
    pub fn close(self) -> Result<(H, TextureStats)>;
}

/// Renderer が持つ Puppet の、読むだけの借用。実体は Renderer の非公開の欄に在る。
#[derive(Clone, Copy)]
pub struct PuppetRef<'a> { /* !Send・!Sync */ }

impl<'a> PuppetRef<'a> {
    pub fn params(&self) -> &'a [ParamInfo];
    pub fn param_key(&self, name: &str) -> Result<ParamKey>;
    pub fn value(&self, key: ParamKey) -> Result<ParamState>;
    pub fn parts(&self) -> &'a [PartInfo];
    pub fn part_name(&self, id: PartId) -> Option<&'a str>;
}

/// Renderer が持つ Puppet の、書ける借用。
pub struct PuppetMut<'a> { /* !Send・!Sync */ }

impl<'a> PuppetMut<'a> {
    pub fn as_ref(&self) -> PuppetRef<'_>;
    pub fn set(&mut self, key: ParamKey, value: ParamValue) -> Result<()>;
    pub fn set_x(&mut self, key: ParamKey, x: f32) -> Result<()>;
    pub fn set_y(&mut self, key: ParamKey, y: f32) -> Result<()>;
    pub fn set_by_name(&mut self, name: &str, value: ParamValue) -> Result<()>;
    pub fn set_scale(&mut self, sx: f32, sy: f32) -> Result<()>;
    pub fn set_translation(&mut self, tx: f32, ty: f32) -> Result<()>;
}

pub trait TextureHost {
    fn create(&mut self, desc: &TextureDesc) -> core::result::Result<TextureHandle, HostError>;
    fn update(&mut self, handle: TextureHandle, pixels: &[u8], width: u32, height: u32, channels: u32)
        -> core::result::Result<(), HostError>;
    fn release(&mut self, handle: TextureHandle);
}
```

#### RuntimeGate

| Field | Detail |
|-------|--------|
| Intent | nicxlive を 1 つのスレッドからだけ呼ばせ、呼び出しの途中と窓の中からの呼び直しを断る |
| Requirements | 6.1, 6.7, 6.8, 8.7, 11.7 |

**Responsibilities & Constraints**

- プロセスに 1 つの「持ち主」（スレッドの番号と、生きている Renderer の数）を、短い区間だけ取る錠の中に持つ。持ち主が居ないときに `Renderer::new` を呼んだスレッドが持ち主になり、`nicx_runtime_init` を呼んでログの呼び返しを設定する。持ち主のスレッドからの生成は数を増やす。ほかのスレッドからの生成は `Error::OtherThread` を返す。
- `Renderer` と `Puppet` は `!Send`・`!Sync` である。作ったスレッドの外へ動かせないので、nicxlive は持ち主のスレッドからしか呼ばれない。`unsafe` を書かない利用者はこの決まりを破れない。
- 最後の Renderer の後始末が済むと、ログの呼び返しを外して `nicx_runtime_term` を呼び、持ち主を空にする。その後は、どのスレッドも新しく持ち主になれる（Linux で、終了の後に別のスレッドで実行時を作り直し、30 フレームが同じ値になることを確かめた）。
- スレッドごとの印（`Idle`・`InCall`・`InWindow`）を持つ。nicxlive を呼ぶ公開の関数は、入口で印が `Idle` であることを確かめ、違えば nicxlive を呼ばずに `Error::Reentrant` を返す。shim の呼び出しの間は `InCall`、命令の窓の間は `InWindow` にする。
- 印が `Idle` でないときに Renderer が Drop されたら、後始末をスレッドごとの後回しの列に入れる。印が `Idle` に戻る所で列を空にし、後始末を実行する。窓の中やホストの呼び返しの中で値を手放しても、nicxlive は窓の外で呼ばれる。

**Contracts**: State [x]

##### State Management

- State model: 持ち主（プロセスに 1 つ）・印（スレッドごと）・後回しの列（スレッドごと）。
- Concurrency strategy: 持ち主の読み書きだけを錠で守る。錠を持ったまま呼ぶ shim の関数は、初期化・終了・ログの呼び返しの設定の 3 つだけである。`tracing` へ流すのは錠を放した後にする。

**Implementation Notes**

- Risks: 別のスレッドからの生成は、並べて待たせずに誤りで断る（要件 6.8・「設計の討議で決めたこと」2）。上流の時計がスレッドごとの変数なので、生きている Renderer をほかのスレッドから使う形は作れない。下流は、プロセスの全部のパペットを 1 本のスレッドで読んで進める。別のスレッドで描くときは `OwnedFrame` を送る。

#### Renderer

| Field | Detail |
|-------|--------|
| Intent | Renderer の寿命と、1 フレームの手順と、命令の窓を受け持つ |
| Requirements | 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.9, 6.10, 6.11, 6.12, 6.13, 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.8, 8.9, 9.9, 12.8 |

**Responsibilities & Constraints**

- `new`: viewport の幅と高さが 1 以上で `i32` に収まることを確かめる（違えば `Error::InvalidArgument`）。RuntimeGate で持ち主を確かめ、HostBridge を作り、`nicx_renderer_create` を呼ぶ。
- `load_file`: Rust の `std::fs::read` でファイルを読み、`load_bytes` と同じ道へ渡す。拡張子は見ない。読めないときは `Error::Io` を返す。日本語を含むパスも、OS の口で開くので読める。
- `load_bytes`: Puppet を持っていれば、nicxlive を呼ばずに `Error::CallOrder` を返す。`nicx_puppet_load_memory` の後で、パラメータの表とパーツの表を作る。読めないときは `Error::Native` を返す。読み込みの途中でホストが失敗したら、Puppet を後始末し（作らせたテクスチャが解放される）、`Error::Host` を返して Renderer を `Poisoned` にする。
- `unload`: Puppet を後始末する。Puppet が無ければ何もしない。別のモデルを同じ Renderer に読み直せる。
- `begin_frame`・`tick`・`with_commands` は「Renderer のフレームの状態」の図のとおりに進む。`begin_frame` は viewport の幅か高さが 1 より小さいときに、`tick` は経過秒が負か有限でないときに、nicxlive を呼ばずに `Error::InvalidArgument` を返す。
- `with_commands`: 窓を開き、`nicx_frame_emit` と読み取りの 3 つの関数で `Frame` を作り、利用者の関数に `&Frame` と `&mut H` を渡す。戻ったら Flush する。`Frame` を作るときに、命令ごとの位置と数（頂点・UV・deform・インデックス）が共有バッファとインデックスの配列に収まることと、インデックスの値がその命令の頂点の数より小さいことを確かめる。収まらない命令が在れば（壊れたモデルで起きる。インデックスに 60000 を入れたモデルが読めた）、利用者の関数を呼ばずに Flush し、`Error::Native` を返す。読み口は確かめた範囲だけを読むので、panic しない。関数は `Frame` の寿命がどれであっても受ける型（`FnOnce(&Frame<'_>, &mut H) -> R`）なので、借用を戻り値にするコードはコンパイルできない。
- `render_targets`: 描き先・合成・ブレンドの 3 つのハンドル（0 は `None`）と viewport の大きさを返す。固定したコミットでは、ブレンドはいつも `None` である。
- `Drop` と `close`: Puppet の後始末 → `nicx_renderer_destroy` → 持ち主の数を減らす、の順で行う。`close` はホストと最後の統計を返す。後始末の中の shim の失敗とホストの誤りは `error!` で流し、`close` は成功を返す。ホストの panic は、後始末を全部済ませた後で呼び手へ続ける。印が `Idle` でないときの `close` は、`Error::Reentrant` を返し、Renderer は後回しの列で後始末される。
- Renderer どうしは、ホスト・命令の配列・Puppet・状態を別々に持つ。

**Dependencies**

- Inbound: ホストのプログラム — 全部の操作 (P0)
- Outbound: RuntimeGate — 持ち主と印 (P0)。HostBridge — 呼び返しの中継 (P0)。RawBindings — shim の関数 (P0)

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
pub struct RenderTargets {
    pub render: Option<TextureHandle>,
    pub composite: Option<TextureHandle>,
    pub blend: Option<TextureHandle>,
    pub viewport_width: u32,
    pub viewport_height: u32,
}
```

- Preconditions: 印が `Idle`。`Poisoned` でない（`drop`・`close`・`texture_stats`・`host` を除く）。
- Postconditions: `with_commands` から戻った時点で Flush が済んでいる（利用者の関数が panic した場合も、巻き戻しの途中で済む）。後始末が済んだ時点で、その Renderer がホストに作らせたテクスチャは全部解放されている。
- Invariants: 1 つの Renderer が持つ Puppet は 0 か 1。

**Implementation Notes**

- Integration: 下流は窓ごとに Renderer を 1 つ持ち、`with_commands` の中でホスト（GPU の資源の持ち主）と命令を使って描く。
- Risks: Puppet を Renderer が持つ形にした。要件 6.2 の「読み込んだ Puppet を返す」は、借用の読み口 `PuppetMut` を返す形で満たす。`&mut Puppet` を返す形は採らない。`std::mem::swap` で 2 つの Renderer の Puppet を入れ替えるコードが `unsafe` なしで書け、後始末の順と Renderer どうしの分かれ目を破れるためである（「設計の討議で決めたこと」4）。

#### Puppet

| Field | Detail |
|-------|--------|
| Intent | パラメータを名前と鍵で動かし、パーツの番号から名前を引く |
| Requirements | 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9, 7.10, 7.11, 7.12, 8.10, 10.2, 10.3, 10.4, 10.5, 10.6 |

**Responsibilities & Constraints**

- 読み込みの直後に、パラメータの表（nicxlive が返した順）とパーツの表（木をたどる順）を作り、後始末まで変えない。
- 名前から添え字を引く表は、同じ名前が 2 つ以上あるとき、先に出た方を指す。後の方は、列挙と鍵で扱える。
- `ParamKey` は添え字と UUID の組である。鍵での更新は名前の照合をしない。表の添え字の UUID が鍵の UUID と違えば（別の Puppet の鍵）、`Error::InvalidArgument` を返す。
- 値の検査: NaN と無限大は `Error::InvalidArgument` を返し、nicxlive へ渡さない。1 軸のパラメータは `ParamValue::Scalar` と `set_x` だけを、2 軸のパラメータは `ParamValue::Vec2`・`set_x`・`set_y` を受ける。種類が合わなければ `Error::InvalidArgument` を返す。範囲の外の値は丸めずに渡す。
- 更新は nicxlive の `value` へすぐ書く。1 フレームに 2 回以上書けば、最後の値が次の Tick に使われる。
- `value` は、読むたびに nicxlive から取る。安全な API は値を控えない。
- `set_scale`・`set_translation` は、有限でない値を `Error::InvalidArgument` で断る。受けた値は預かり、次の `tick` の直前に shim へ渡す（「Renderer のフレームの状態」）。
- パーツの番号 `PartId` は nicxlive のノードの UUID である。モデルのファイルが全ノードに UUID を持つとき、読み直しても同じ番号になる。`uuid` の欄が無いノードを持つファイルは、上流が読み込みを断る。欄が数でない（`null` など）ときは、ノードの種類によって、読み込みを断るか（Composite など）、読み込みのたびに乱数で番号を振る（Part・Mask・DynamicComposite）。このことをクレートの文書と `PartId` の文書に書く（要件 10.8）。同じ名前のパーツは、別々の番号で表に載る。

**Contracts**: Service [x]

##### Service Interface

```rust
pub struct ParamInfo {
    pub name: String,
    pub key: ParamKey,
    pub axes: ParamAxes,          // One | Two
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub default: [f32; 2],
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ParamKey { /* 添え字と UUID */ }
pub enum ParamValue { Scalar(f32), Vec2([f32; 2]) }
pub struct ParamState { pub value: [f32; 2], pub latest_internal: [f32; 2] }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PartId(pub u32);
pub struct PartInfo { pub id: PartId, pub name: String }
```

- Preconditions: 印が `Idle`。Renderer が `Poisoned` でない。
- Postconditions: `param_key` と `set_by_name` は、表に無い名前で `Error::UnknownParameter { name }` を返し、どのパラメータも動かさない。
- Invariants: 表の順と中身は、Puppet の寿命の間変わらない。

**Implementation Notes**

- Risks: `uuid` の欄が数でない Part・Mask・DynamicComposite が在るモデルでは、上流が読み込みのたびに乱数で番号を振る（コードと手作りのモデルで確認）。その場合、読み直しで番号が変わる（「設計の討議で決めたこと」5）。

#### Frame

| Field | Detail |
|-------|--------|
| Intent | 命令の列と共有バッファを、命令の窓の中の借用として読ませる |
| Requirements | 8.6, 8.9, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 9.7, 9.8, 9.10, 9.11, 10.1 |

**Responsibilities & Constraints**

- `Frame<'a>` は、`NicxCommand` の列・インデックスの列・3 本の共有バッファを借用で持つ。読み取りの関数は nicxlive を呼ばない。
- 命令は 7 種類を列挙の型で区別し、nicxlive が出した順のまま返す。
- テクスチャのハンドルは、0 を `None` にして返す。ブレンドの種類は `i32` のまま返す。
- `OwnedFrame` は `Frame` の写し（命令・インデックス・3 本のバッファ）で、窓の外へ持ち出せる。`OwnedFrame` は `Send` で、これを公開の約束にする。実行時は 1 つのスレッドに縛られるので、別のスレッドで描く利用者は写しを送る。`OwnedFrame::frame` が同じ読み口（`Frame`）を返す。

**Contracts**: Service [x]

##### Service Interface

```rust
pub struct Frame<'a> { /* 借用 */ }
impl<'a> Frame<'a> {
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn commands(&self) -> impl ExactSizeIterator<Item = Command<'a>> + use<'a>;
    pub fn vertices(&self) -> SharedBuffer<'a>;
    pub fn uvs(&self) -> SharedBuffer<'a>;
    pub fn deform(&self) -> SharedBuffer<'a>;
    pub fn indices(&self) -> &'a [u16];
    pub fn to_owned(&self) -> OwnedFrame;
}

#[non_exhaustive]
pub enum Command<'a> {
    DrawPart(DrawPart<'a>),
    BeginDynamicComposite(DynamicPass<'a>),
    EndDynamicComposite(DynamicPass<'a>),
    BeginMask { uses_stencil: bool },
    ApplyMask(ApplyMask<'a>),
    BeginMaskContent,
    EndMask,
}
pub enum ApplyMask<'a> {
    Part { dodge: bool, part: DrawPart<'a> },
    Mask { dodge: bool, mask: MaskDraw<'a> },
}

#[derive(Clone, Copy)]
pub struct SharedBuffer<'a> { /* data: &'a [f32]（長さ 2n）と n */ }
impl<'a> SharedBuffer<'a> {
    pub fn vertex_count(&self) -> usize;
    pub fn as_slice(&self) -> &'a [f32];
    pub fn xs(&self) -> &'a [f32];
    pub fn ys(&self) -> &'a [f32];
}

pub struct BufferRange { pub offset: u32, pub stride: u32 }
```

`DrawPart<'a>` の読み口: `part_id()`・`model_matrix()`・`render_matrix()`（どちらも `&[f32; 16]`。nicxlive の `Mat4` の並びのまま＝行ごとに 4 つ）・`render_rotation()`・`tint()`・`screen_tint()`・`opacity()`・`emission_strength()`・`mask_threshold()`・`blend_mode()`・`multistage_blend()`・`has_emission_or_bump()`・`is_mask()`・`renderable()`・`textures()`（`[Option<TextureHandle>; 3]`。albedo・emissive・bump の順）・`origin()`・`vertex_count()`・`positions()`・`uvs()`・`deforms()`（頂点ごとの `[f32; 2]` を返す反復子）・`indices()`（`&[u16]`）・`index_handle()`・`vertex_range()`・`uv_range()`・`deform_range()`（`BufferRange`）。

`MaskDraw<'a>` の読み口: `model_matrix()`・`mvp()`・`origin()`・`vertex_count()`・`positions()`・`deforms()`・`indices()`・`index_handle()`・`vertex_range()`・`deform_range()`。

`DynamicPass<'a>` の読み口: `textures()`（`[Option<TextureHandle>; 3]`）・`texture_count()`・`stencil()`・`scale()`・`rotation_z()`・`auto_scaled()`・`orig_buffer()`・`orig_viewport()`（`[i32; 4]`）・`draw_buffer_count()`・`has_stencil()`。

- Postconditions: 共有バッファは長さ 2n の `f32` の列で、前半の n 個が x、後半の n 個が y である。命令の `offset` と `stride` の単位は `f32` の個数で、頂点 i の値は `data[offset + i]` と `data[stride + offset + i]` に在る。この決まりをクレートの文書に書く。
- Invariants: `Frame` の借用は命令の窓より長く生きない（コンパイラが保つ）。

**Implementation Notes**

- Integration: 上流は EndDynamicComposite にも、Begin と同じ描き先の情報を入れる。描く側が元の描き先と viewport を戻すのに使えるので、End にも同じ読み口を付ける（要件 9.5）。
- Risks: `shared.vertex_count()` はプロセスの全部の Renderer の Puppet の頂点の合計である（共有バッファがプロセスに 1 組のため）。要件 14.1 の表の「頂点」は、プロセスに Renderer が 1 つのときの値である。

#### HostBridge

| Field | Detail |
|-------|--------|
| Intent | shim の呼び返しを利用者の `TextureHost` へ中継し、失敗と panic を持ち帰る |
| Requirements | 6.9, 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7, 11.8, 11.9, 11.10 |

**Responsibilities & Constraints**

- Renderer ごとに 1 つ作り、ホスト・統計・「最初の失敗」・「panic の中身」を持つ。番地を変えないように箱に入れ、shim へ `user_data` として渡す。
- 中継の 3 つの関数は `extern "C"` で、本体を `catch_unwind` で包む。panic は中身を控え、C++ へは 0（作成）か何もせず（更新・解放）に戻る。
- 作成でホストが誤りを返したら、最初の誤りを控えて 0 を返す。失敗か panic を控えた後の作成と更新は、ホストを呼ばずに戻る。解放はホストへ届ける（作らせたテクスチャを残さないため）。
- shim の呼び出しから戻った所で、Renderer が控えを見る。panic が在れば Renderer を `Poisoned` にして同じ panic を続ける。失敗が在れば `Poisoned` にして `Error::Host` を返す。
- 統計は自分で数える: 作成はホストが成功を返した回数、解放はホストへ届けた回数、今在る数はその差である。上流の統計は、失敗した描き先の作成も数える（Linux で実行して確認）ので使わない。
- 呼び返しの中では印が `InCall` なので、ホストが同じスレッドで安全な API を呼ぶと `Error::Reentrant` が返る。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
pub struct TextureDesc {
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    pub mip_levels: u32,
    pub format: i32,
    pub render_target: bool,
    pub stencil: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextureHandle(core::num::NonZeroUsize);
impl TextureHandle {
    pub const fn new(value: core::num::NonZeroUsize) -> Self;
    pub const fn get(self) -> core::num::NonZeroUsize;
}
pub type HostError = Box<dyn std::error::Error + Send + Sync + 'static>;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TextureStats { pub created: u64, pub released: u64, pub current: u64 }
```

- Preconditions: ホストは、返したハンドルを `release` が来るまで有効に保つ。
- Postconditions: Renderer の後始末が済んだ時点で、`created == released` である（ホストが失敗した場合も、成功したぶんは全部解放される）。
- Invariants: panic は C++ の側へ越えない。

**クレートの文書に書く決まり**（要件 11.8。固定したコミットのコードと Linux の実行で確かめた値）:

- `format` はいつも `channels` と同じ値で、1〜4 のどれかである。2 は灰色とアルファの絵で、変換されずに届く。`mip_levels` はいつも 1 である。
- 呼び返しが呼ばれる時点: 作成と更新は `load_*`（モデルのテクスチャ）・`begin_frame`（描き先の 2 枚。viewport が変わると作り直す）・`with_commands`（DynamicComposite の描き先とステンシル）。解放は `with_commands`・`unload`・`begin_frame`（作り直し）・後始末。
- 呼び返しの中から安全な API を呼び直せない。
- 同じ型のホストを 2 つの Renderer の間で入れ替えない（`host_mut` と `std::mem::swap` で書ける）。入れ替えると、解放が別のホストへ届く。記憶の安全は破れないが、テクスチャが残る。

**Implementation Notes**

- Integration: `update` も誤りを返せる。作成の失敗と同じ道（`Error::Host` と `Poisoned`）で扱う（要件 11.5・11.10）。
- Risks: ホストが失敗した後、上流は続けて動き、命令にホストの物でないハンドル（上流の内部の番号）を入れる（Linux で実行して確認）。だから失敗の後は後始末だけを受ける。

#### ErrorLog

| Field | Detail |
|-------|--------|
| Intent | 失敗を型で区別して返し、nicxlive のログと例外の文を `tracing` へ流す |
| Requirements | 12.1, 12.2, 12.3, 12.4, 12.5, 12.6, 12.7, 12.8 |

**Contracts**: Service [x]

##### Service Interface

```rust
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// 引数の誤り（安全な API の検査か、shim の NICX_INVALID_ARGUMENT）
    InvalidArgument { what: &'static str },
    /// nicxlive の失敗（NICX_FAILURE）
    Native { op: &'static str, message: String },
    /// C++ の例外（NICX_EXCEPTION）
    Exception { op: &'static str, message: String },
    /// ホストの失敗
    Host(#[source] HostError),
    /// 呼ぶ順の誤り
    CallOrder { op: &'static str, state: &'static str },
    /// 表に無い名前
    UnknownParameter { name: String },
    /// 呼び返しの中か命令の窓の中からの呼び直し
    Reentrant { op: &'static str },
    /// 別のスレッドが実行時を持っている
    OtherThread,
    /// ホストの失敗・panic・C++ の例外の後で、後始末のほかを断った
    Poisoned,
    /// ファイルを読めない
    Io(#[from] std::io::Error),
}
```

- shim が `NICX_FAILURE` か `NICX_EXCEPTION` を返したら、`nicx_last_error_message` で文を取り、`Error` に入れる。同じ文を `tracing` へ流す（失敗は `warn!`、例外は `error!`）。
- ログの呼び返しは実行時の初期化のときに 1 つ設定する。中継は文を `String::from_utf8_lossy` で読み（読めないバイトは置き換え文字になる）、`debug!` で流す。中継の本体も `catch_unwind` で包む。
- `tracing` の出所（target）は、どちらも `nicxlive::native` に決める。受け手が登録されていなければ、`tracing` が出来事を捨てる。
- 後始末（`Drop`）の中の shim の失敗は、`error!` で流して続ける。panic しない。

### 道具・CI・文書

#### ModelShelf

| Field | Detail |
|-------|--------|
| Intent | テスト用のモデルの出どころを 1 か所に書き、SHA-256 を確かめて取り寄せる |
| Requirements | 14.7, 14.8, 14.9, 14.10, 14.11, 14.12, 14.14, 14.15 |

**モデルの一覧**（2026-12-23 に URL・大きさ・SHA-256 を確かめた。Linux で 5 つとも読み、表の数が再現した）

| モデル | 置き方 | 出どころ（コミットを固定した URL） | バイト数 | SHA-256 | ライセンス |
|---|---|---|---|---|---|
| `empty08.inx` | git | `Inochi2D/inochi2d` の `08aa172c65b2f908aa8393301ce6fa85415da4d7` の `examples/empty08.inx` | 702 | `b56a0377034fed6bf658820b1a009252605c1c47ffbb58168d011dc129d330fd` | BSD-2-Clause（Inochi2D Project・Kitsunebi Games） |
| `ada-static.inx` | 取り寄せ | `https://raw.githubusercontent.com/Inochi2D/inochi2d/08aa172c65b2f908aa8393301ce6fa85415da4d7/examples/ada-static.inx` | 7,123,901 | `8821f5d8de9f225cbafa3d496de93633d77c84dd95e6bc702a3d23739e238f93` | リポジトリは BSD-2-Clause。絵の条件の別記は見つからない。テストだけに使う |
| `Arch Chan Model.inp` | 取り寄せ | `https://raw.githubusercontent.com/Speykious/arch-chan/ed43dcf7e88d56f79d2e42fecb084bf6923f44e0/Inochi2D/Arch%20Chan%20Model.inp` | 10,503,568 | `56a32525d1205a4f548ab27bc158379aa0d2122cf822ee28f8ec01c16205f00c` | CC0 1.0（`LICENSE.md` と README） |
| `Aka.inx` | 取り寄せ | `https://media.githubusercontent.com/media/Inochi2D/example-models/cd95dd00ddff63b1f7d2b84a19914c3c70d05945/Aka.inx` | 17,731,911 | `dbf82ffb86d1c761bca883ad37ec1c47487a447f8104290b459ce60aaee81e0f` | CC BY 4.0（Design & Rigging: seagetch） |
| `Midori.inx` | 取り寄せ | 同じリポジトリとコミットの `Midori.inx` | 20,585,829 | `bfa33997dad3b7b94bca3a0dc61241fd5f2464ed9e3d28381bafc8ad5fcc870a` | CC BY 4.0（Design & Rigging: seagetch） |

**Contracts**: Batch [x]

##### Batch / Job Contract（`tools/puppet-model-fetch.ps1`）

- Trigger: 全体テストの段 `puppet model fetch`・的のビルドの CI の段・手で。3 つとも同じコマンド（`pwsh -NoProfile -File tools/puppet-model-fetch.ps1`）を使う。
- Input / validation: `vendors/puppet_models/models.tsv`（名前・バイト数・SHA-256・URL）。https だけを許す。
- Output: `target/puppet-models/<名前>`。置き場の物の SHA-256 が一覧と同じなら取り寄せない。取り寄せた物は、SHA-256 が合ったときだけ置く。行ごとに `present`・`fetched`・`FAILED` を出し、1 つでも失敗すれば終了コード 1。
- Idempotency: 何度回しても同じ結果になる。途中のファイルは `<名前>.part-<pid>` で、成功したとき以外は消す。
- `-SelfTest`: ネットを使わずに、偽の一覧（`file:///`）で「在る・取り寄せた・SHA-256 が違う・URL が https でない」の分かれ道を確かめる。作業の物は `target/puppet-model-fetch-selftest/` の下に置く。

**Implementation Notes**

- Integration: `nicxlive` のテストは、環境変数 `NICXLIVE_TEST_MODELS` が在ればその置き場を、無ければ `CARGO_MANIFEST_DIR` から 2 段上の `target/puppet-models/`（取り寄せの道具が書く所と同じ）を読む。cargo の出力の置き場を変えた机でも、道具とテストが同じ所を見る。モデルが無いか、バイト数が一覧と違えば、取り寄せのコマンドを示して失敗する（黙って飛ばさない）。`empty08.inx` は `CARGO_MANIFEST_DIR` から `vendors/puppet_models/` を引く。 `nicxlive-sys` の `smoke_test` は、いつも `target/puppet-models/` を読む。
- Integration: `vendors/puppet_models/README.md` が、モデルごとの出どころ・ライセンス・クレジットを書く 1 つの文書になる。`ada-static.inx` は 2 クレートの包みにも areka の配布物にも入れないと書く。2 クレートの `include` はモデルを含まない。
- Risks: 取り寄せ先は第三者の場所である。消えたら取り寄せが赤になり、モデルを使うテストは回らない。

#### TargetCi

| Field | Detail |
|-------|--------|
| Intent | 3 つの的で 2 クレートのビルド・リンク・テストを確かめる |
| Requirements | 3.10, 4.7, 15.1, 15.2, 15.3, 15.4, 15.5, 15.6, 15.7, 15.8, 15.9, 15.10, 15.11, 15.12, 15.13, 15.14 |

**Contracts**: Batch [x]

##### Batch / Job Contract（`.github/workflows/nicxlive-targets.yml`）

- Trigger: `pull_request`（`paths` が `crates/nicxlive-sys/**`・`crates/nicxlive/**`・`.github/workflows/nicxlive-targets.yml`・`vendors/puppet_models/**`・`tools/puppet-model-fetch.ps1`・`tools/nicxlive-vendor.ps1`・`tools/nicxlive-bindings.ps1` のどれかに当たるとき）と `workflow_dispatch`。
- 権限: `permissions: contents: read` だけ。秘密の値を読まない。crates.io へ何も出さない。
- ジョブ（1 つでも赤なら workflow が赤。ジョブの名前が的と CRT を、段の名前が失敗した段を示す）:

| ジョブ | 機械 | 的 | CRT | 段 |
|---|---|---|---|---|
| `x64-md` | `windows-2025` | `x86_64-pc-windows-msvc` | 動的 | 取り寄せ → ビルド → テスト |
| `x64-mt` | 同上 | 同上 | 静的（`RUSTFLAGS=-C target-feature=+crt-static`） | 取り寄せ → ビルド → テスト → 取り込み表の検査 |
| `arm64-md` | 同上 | `aarch64-pc-windows-msvc` | 動的 | ビルド → テストの実行ファイルのリンク（`cargo test --no-run`）→ AVX2 の検査 |
| `arm64-mt` | 同上 | 同上 | 静的 | ビルド → リンク → 取り込み表の検査 |
| `arm64-run-md` | `windows-11-arm` | `aarch64-pc-windows-msvc` | 動的 | 取り寄せ → ビルド → テスト |
| `arm64-run-mt` | 同上 | 同上 | 静的 | 取り寄せ → ビルド → テスト |
| `linux-x64` | `ubuntu-24.04` | `x86_64-unknown-linux-gnu` | — | 取り寄せ → 同梱の照合 → ビルド → テスト → 束縛の `-Check` → `DOCS_RS=1 cargo doc` |

- ビルドとテストは `-p nicxlive-sys -p nicxlive --target <的>` で回す。
- 取り寄せたモデルは `actions/cache` で持つ（鍵は `models.tsv` の SHA-256）。Aka と Midori の取り寄せ先は Git LFS の配信で、ジョブごとに 38 MB を取ると相手の転送量の枠を使うためである。
- AVX2 の検査: ビルドの出力（`build/` の下を行で探す。場所を決め打ちにしない）の `nicxlive-sys: flags:` の行を読み、行が無ければ赤、`arch:AVX2`・`mavx2` を含めば赤にする。
- 取り込み表の検査: テストの実行ファイルの取り込み表を `dumpbin /dependents` で読み、`tools/package.ps1` の拒否表と同じ名前（VC++ の実行時の DLL）が在れば赤にする。
- Rust の版は `release.yml` の `RUST_TOOLCHAIN` と同じ値に固定する。`run:` の本文は `tools/encoding-check.ps1` の決まり（端末へ出す文は ASCII だけ）に従う。

**Implementation Notes**

- Integration: この spec の完了の PR は 2 クレートのファイルを含むので、この CI が走る。完了のマージは全ジョブの緑を待つ。今の `/kiro-complete` は、PR を完了のときに 1 回だけ作ってすぐマージするので、次の 3 つを `.claude/skills/kiro-complete/SKILL.md` と `.kiro/steering/workflow.md` に足す。⑴ 今のブランチの PR が既に在れば、新しく作らずに使い回す（下書きなら、マージの前に下書きを外す）。⑵ その PR で的のビルドの CI が走っていれば、そのジョブの全部が緑になるのを待ってからマージする。`pr-check.yml` と `manual.yml` は待つ相手にしない（`pr-check.yml` はマージの必須の条件にしないと決めてある）。赤ならマージせずに止まり、赤のジョブを報告する。⑶ 緑を待つ間もマージの机を持つ（当たるのは `paths` に触る PR だけである）。
- Integration: `tech.md` の Testing の節に、PR で 2 クレートのテストを回す CI がこの 1 つであること・走る条件・この CI が赤の PR はマージしないことを書く。
- Integration: 書き方は `pr-check.yml` に揃える。外部の action はコミットの番号で固定し、ジョブに `timeout-minutes` を付け、同じ PR の古い走りは `concurrency` で取りやめる。
- Risks: C++ のビルドを 7 つのジョブで回すので時間が掛かる。走る範囲を `paths` で 2 クレートに絞る。

#### PublishStage

| Field | Detail |
|-------|--------|
| Intent | 公開の段と公開前の確認に 2 クレートを足す |
| Requirements | 16.1, 16.2, 16.3, 16.4, 16.5, 16.6, 16.7, 16.8, 16.9, 16.10, 16.11, 16.12, 16.13, 16.14 |

**Responsibilities & Constraints**

- `tools/crates-io.ps1` の `$PUBLISH` を `dola`・`wintf`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` にする。較正の見本（`$good`）に 2 クレートを足し、較正を緑に保つ。出す順は今のとおり cargo が決める（`nicxlive` が `nicxlive-sys` に依存するので、cargo が `nicxlive-sys` を先にする）。
- 2 クレートの `Cargo.toml` は `publish = true`・`description`・`license`・`repository` を持ち、判定「一覧」「欄」「版」「大きさ」を通る。
- `-Verify` は包みの中身だけから 2 クレートを組み立てる（C++ のビルドを含む）。公開の段の段「公開前の確認」の制限を 30 分から 60 分に、ジョブ全体の制限を 150 分から 210 分に延ばす。
- 公開の段の機械（`windows-latest`）には、`windows-2025` と同じイメージが割り当てられ、Visual Studio の C++ の道具が入っている見込みである（M9）。認証は Trusted Publishing だけのまま変えない。
- この spec の間は crates.io へ版を出さない。確かめは `-Verify`（組み立てまで）に留める。
- 手順書に書くこと: ⑴ 出すクレートは 5 つ。⑵ 2 クレートの最初の版は、この spec が `main` に入った後、次のリリースの前に、開発者が手元から出す。出すコミットは `main` の先頭で、版は 0.0.1 である（2 クレートの版だけを手元で書き換え、コミットしない）。出す前に手元で、2 クレートの `cargo publish --dry-run` を緑にする。⑶ 最初の版を出した後、2 クレートの Trusted Publishing を設定する。⑷ 出さないまま次のリリースを打つと、公開の段が 1 度止まり、その回はほかの 3 クレートも上がらない。⑸ 公開の段の機械に要る道具（C++ のコンパイラ）。
- `release` スキルの手順（`procedure.md`）を、版の 4 行（段 1.3・2.1・3.2・5.1・再開の表と、出し直しの節）と 5 つのクレート（公開の段と公開後の確かめ）に直す。`tech.md` の「crates.io への公開」も、出すクレートと版の行の説明を同じに直す。
- 完了の報告で、2 クレートの最初の版の公開と Trusted Publishing の設定を開発者に頼む。

#### LicenseSet

| Field | Detail |
|-------|--------|
| Intent | 同梱物のライセンスと著作権の表示を、包みと `THIRD-PARTY-NOTICES.md` に入れる |
| Requirements | 17.1, 17.2, 17.3, 17.4, 17.5, 17.6, 17.8, 17.9 |

**Responsibilities & Constraints**

- `crates/nicxlive-sys/licenses/` に置く物: nicxlive の `LICENSE`（BSD-2-Clause・Copyright (c) 2020, Inochi2D Project／Copyright (c) 2024, nijigenerate Project）・Boost の `LICENSE_1_0.txt`・stb_image の表示・上流の `core/imagefmt/LICENSE.imagefmt`（BSD-2-Clause）・上流の `core/licenses/` の 16 ファイル（D の実行時と Phobos から写した部分＝BSL-1.0 が 14、inmath＝MIT、nijilive＝BSD-2-Clause）。
- `license` の欄: `nicxlive-sys` は `MIT AND Apache-2.0 AND BSD-2-Clause AND BSD-3-Clause AND BSL-1.0 AND HPND-sell-variant`（足した 3 つの持ち主は次の項目）、`nicxlive` は `MIT`。zlib は cargo の依存（`libz-sys`）で引くので、式に足さない。
- `deny.toml` の `allow` と `about.toml` の `accepted` に `BSD-2-Clause` と `BSL-1.0` を足す。足すのは、依存を足すタスク（2.1）で行う。`HPND-sell-variant` は、`deny.toml` の `exceptions` と `about.toml` の `[nicxlive-sys] accepted` に書き、`nicxlive-sys` に限って許可する（全体の一覧は広げない）。
- 上流の `core/licenses/` に全文の無い物と、今の式に名前の無かった物: Boost の `multi_index/detail/ord_index_{impl,node,ops}.hpp` と `detail/{algorithm,binary_search}.hpp`（Hewlett-Packard 1994・Silicon Graphics 1996〜1997。`HPND-sell-variant` にいちばん近い）、`core/compat/default_random.cpp`（Makoto Matsumoto・Takuji Nishimura。BSD-3-Clause）、`core/serde_source_exceptions.hpp` ほかの元である mir-algorithm 3.22.4（Apache-2.0・Ilia Ki, Kaleidic Associates Advisory Limited, Symmetry Investments）と FGHJ 1.0.2（BSL-1.0・Tamedia Digital）。許諾文と著作権の表示を `licenses/` に置き、`THIRD-PARTY-NOTICES.md` にも載せる。
- `about.toml` の `clarify` で、`nicxlive-sys` のライセンスのファイル（`licenses/` の下）と SHA-256 を指す。作り直した `THIRD-PARTY-NOTICES.md` に「Inochi2D Project」「nijigenerate Project」「Boost Software License」「stb_image」の字が在ることを、実装のタスクで確かめる。載らなければ、`about.hbs` に同梱物の固定の節を足す。
- 検査がこの 2 つのほかのライセンスで止まったら、一覧を広げずに、ライセンスの名と持ち主を開発者へ示す。

#### CrateDocs

| Field | Detail |
|-------|--------|
| Intent | README とクレートの文書だけで使い始められるようにする |
| Requirements | 2.2, 2.10, 3.2, 4.6, 10.8, 15.12, 17.7, 18.1, 18.2, 18.3, 18.4, 18.5, 18.6, 18.7 |

- `nicxlive-sys` の README（英語）: 役割・前提の道具（C++20 のコンパイラ。MSVC の的は Visual Studio 2022 以降の C++ のビルドの道具、Linux は g++ 11 以降。CMake・libclang・Boost は要らない）・対応する的（2 つの MSVC の的と `x86_64-unknown-linux-gnu`。ほかは約束しない）・固定したコミットと Boost の版・安全な API は `nicxlive` に在ること・コミットを上げる手順・nicxlive と nijilive と Inochi2D の名前と URL。
- `nicxlive` の README（英語）: 役割・最小の例（Renderer を作り、モデルを読み、1 フレーム進めて命令を数える）・絵は描かないこと・対応する的・ライセンス・名前と URL。`lib.rs` が README を文書として取り込み、例は doctest（`no_run`）でコンパイルを確かめる。
- `nicxlive` のクレートの文書: 1 フレームの手順・命令の窓の決まり・テクスチャのホストの決まり・スレッドの決まり（実行時は 1 つのスレッドが持つ。別のスレッドは `OtherThread`。Renderer はスレッドが終わる前に手放す。`thread_local!` に置いたままスレッドを終えない）・Renderer と Puppet の数（2 体以上は Puppet ごとに Renderer を作る）・共有バッファの並び・「上流の動き」の表の答え。
- 公開の型と関数は文書のコメントを持つ。1 行目は日本語（リポジトリの決まり）、続きは英語で書く。
- docs.rs: 2 クレートとも `[package.metadata.docs.rs]` で `default-target = "x86_64-unknown-linux-gnu"`・`targets = []` を指定する。

#### UpstreamFacts

| Field | Detail |
|-------|--------|
| Intent | 要件 13 の 7 項目の答えと確かめ方を残す |
| Requirements | 13.1, 13.2, 13.3, 13.4 |

固定したコミット（`b406be4`）で確かめた答え。行の番号は `core/unity_native.cpp` の物である。「実行」は Linux（g++ 13.3・`-O2 -DNDEBUG`）で動かした結果で、MSVC では未検証である。実装のタスクが、右の列のテストで同じことを確かめ直す。

| # | 項目 | 答え | 確かめ方 | 実装で書くテスト |
|---|---|---|---|---|
| ⑴ | 命令の列と共有バッファのポインタが有効な期間 | 命令の列は `RendererCtx::queued` を指し、BeginFrame・Emit・Flush・Unload で消える。共有バッファは大域のアトラスの記憶を直に指し、Tick が中身を書き換え、読み込みと後始末が組み直す。どちらも命令の窓の間は変わらない | コード（445・973・1000・1153 行、`core/math/veca.hpp` 617〜626 行） | `buffers_stay_valid_inside_the_window` |
| ⑵ | `format` の範囲と、作成の失敗の扱い | `format` は `channels` と同じ値（1〜4。灰色とアルファの絵は 2 のまま届く）。上流は失敗を誤りにしない。モデルのテクスチャは飛ばし、DynamicComposite の描き先は内部の番号を命令に入れ、フレームの描き先は 0 のまま統計だけ増やす | コード（236・261〜269・1014・1021 行）と実行 | `format_equals_channels`・`host_test` の `failure_of_each_creation_and_update_comes_back_from_its_step` |
| ⑶ | 位置と間隔の単位 | `f32` の個数。バッファは長さ 2n で、前半が x、後半が y | コード（`core/math/veca.hpp` 302〜304 行。x の列の後ろ、`stride` の位置から y の列が始まる）と実行（長さが 2n で、命令の `stride` が n と同じ） | `shared_buffer_is_two_lanes` |
| ⑷ | 範囲の外の値 | 丸めずに `value` に残る。読み返しも外の値のまま（最大 1 のパラメータに 6 を入れると、`value` も `latestInternal` も 6） | コード（shim が `param.value` へ直に書く）と実行 | `out_of_range_value_is_kept` |
| ⑸ | `latestInternal` が変わる時点 | Tick の中（`core/param/binding_impl.hpp` 1353 行）。更新だけでは変わらない | コードと実行 | `latest_internal_changes_at_tick` |
| ⑹ | 2 つ以上の Renderer | ぶつからない。2 つと 3 つの Renderer で、命令の数・頂点と deform の値が 1 体だけのときと同じ（180 フレーム・パラメータを動かしながら）。共有バッファの頂点の数だけは合計になる | 実行 | `two_renderers_match_solo`・`three_renderers_match_solo` |
| ⑺ | 1 つの Renderer に 2 つ以上の Puppet | 後から読んだ Puppet の命令だけが出る。Puppet ごとの描画が、先頭で命令の列を空にするため（`core/render/command_emitter.cpp` 75〜87 行） | コードと実行 | `lifecycle_test` の `second_puppet_is_refused`（安全な API が断ることを確かめる） |

- 結果が安全な API の約束と合わなければ、安全な API を結果に合わせ、食い違う点を開発者へ報告する。
- ⑹ で、MSVC の 2 体の照合（`two_renderers_match_solo`）が赤になったら、先へ進まずに開発者へ報告する。

## Data Models

### Logical Data Model

- **Renderer 1 — 0..1 Puppet**。Puppet は Renderer が持ち、Renderer より先に後始末される。
- **Puppet 1 — n ParamInfo / n PartInfo**。読み込みのときに作り、変えない。
- **Renderer 1 — 1 TextureHost**。ホストが作ったテクスチャは、その Renderer の命令にだけ現れる。
- **プロセス 1 — 0..1 持ち主のスレッド**。共有バッファ（頂点・UV・deform）はプロセスに 1 組で、命令は `offset` と `stride` で自分の範囲を指す。

### Physical Data Model（shim の構造体の配置）

どの的でも同じ大きさと整列になる（Clang の 3 つの的の配置で確かめた。実の MSVC は M4）。

| 構造体 | 大きさ | 整列 | 主な欄 |
|---|---|---|---|
| `NicxTextureDesc` | 28 | 4 | 幅・高さ・チャネル・ミップ・`format`・描き先の印・ステンシルの印 |
| `NicxParamInfo` | 32 | 4 | UUID・2 軸の印・最小・最大・既定 |
| `NicxParamValue` | 16 | 4 | `value`・`latest_internal` |
| `NicxPartPacket` | 264 | 8 | 行列 2 つ・色・ブレンド・印・パーツの番号・テクスチャ 3 つ・位置と間隔・インデックスの位置と数 |
| `NicxMaskPacket` | 176 | 8 | 行列 2 つ・原点・位置と間隔・インデックスの位置と数 |
| `NicxDynamicPass` | 88 | 8 | テクスチャ 3 つ・ステンシル・元の描き先・拡大率・回転・元の viewport |
| `NicxCommand` | 544 | 8 | 種類・ステンシルの印・マスクの相手・dodge・`part`・`mask`・`dynamic_pass` |
| `NicxRenderTargets` | 32 | 8 | 3 つのハンドル・viewport |
| `NicxTextureStats` | 24 | 8 | 作成・解放・今在る数 |

- `NicxCommand::part` は、DrawPart の命令ではその描画の中身を、相手がパーツの ApplyMask ではマスクのパーツの中身を持つ。上流は 2 つを別の欄に持つが、命令の種類ごとに意味を持つのは片方だけである。
- ホストのハンドル（上流は `size_t`）は、構造体の中では `uint64_t` に広げて持つ。呼び返しの引数は `size_t` のままである。
- 1 フレームの写しの大きさは、Midori で命令 220 × 544 バイト＝約 120 KB と、インデックス 30,831 × 2 バイト＝約 62 KB である。

## Error Handling

### Error Strategy

- 入口で断る物（nicxlive を呼ばない）: 引数の検査・呼ぶ順・呼び直し・別のスレッド・`Poisoned`。
- shim の結果を写す物: `NICX_INVALID_ARGUMENT` → `InvalidArgument`、`NICX_FAILURE` → `Native`、`NICX_EXCEPTION` → `Exception`。文は `nicx_last_error_message` から取る。
- ホストから持ち帰る物: 失敗は `Host`、panic は同じ panic を続ける。どちらも Renderer を `Poisoned` にする。
- panic しない所: 公開の関数はどれも panic しない（ホストの panic の持ち帰りと、利用者の関数の panic の伝え直しを除く）。`Drop` は失敗をログへ流して続ける。

### Error Categories and Responses

| 起きること | 返す物 | その後の状態 |
|---|---|---|
| viewport が 1 より小さい・経過秒が負か有限でない・値が NaN か無限大 | `InvalidArgument` | 変わらない |
| 表に無い名前 | `UnknownParameter` | 変わらない |
| `tick` の前に `with_commands`、Puppet を持つ Renderer に `load_*` | `CallOrder` | 変わらない |
| 窓の中か呼び返しの中からの呼び出し | `Reentrant` | 変わらない |
| 別のスレッドが Renderer を持っている間の生成 | `OtherThread` | 変わらない |
| ファイルが無い | `Io` | Puppet は無いまま |
| 中身が壊れている・マジックが合わない | `Native` | Puppet は無いまま。Renderer は使える |
| 命令の位置か数が共有バッファに収まらない・インデックスの値が頂点の数以上（壊れたモデル） | `Native` | 変わらない。そのフレームは Flush して捨てる |
| Tick や Emit の中の C++ の例外 | `Exception` | Renderer を `Poisoned` にする（上流の状態が途中で止まっているため） |
| ホストの作成か更新の失敗 | `Host` | `Poisoned`。読み込みの途中なら、作らせたテクスチャを解放させる |
| ホストの panic | 同じ panic | `Poisoned` |

### Monitoring

- 出所 `nicxlive::native` の `tracing` の出来事: 上流のログ（`debug!`）・失敗の文（`warn!`）・例外の文（`error!`）・後始末の失敗（`error!`）。
- 上流は `NJCX_PROFILE=1` のときだけ、計測の行を標準エラーへ直に出す。この行は `tracing` を通らない（クレートの文書に書く）。

## Testing Strategy

テストは 2 クレートの中に置き、一時のファイルは `CARGO_TARGET_TMPDIR`（`target` の下）だけに作る。nicxlive を使うテストは 1 つの実行ファイル（`tests/puppet.rs`）にまとめ、テストごとに共通の錠を取って直列に回す（実行時は 1 つのスレッドが持つので、並べて回すと `OtherThread` になる）。

### Unit Tests

- `layout_test::every_struct_matches_the_shim`（`nicxlive-sys`）: `nicx_layout` の値と Rust の配置が、9 つの構造体の全部の欄で同じ（5.7・5.8）。
- `source_list_test::lists_match_the_upstream_cmake`: ビルドの一覧と上流の `CMakeLists.txt`・同梱の木が同じ（2.3・3.6）。
- `smoke_test::empty_puppet_runs_one_frame_through_the_raw_api`: 生の束縛で `empty08.inx` を読み、0 件の命令を得る。NULL と知らないハンドルの `NICX_INVALID_ARGUMENT` と、短いバッファで要る長さが返ることは、同じフォルダの口ごとのテストで見る（5.6・5.10・5.11）。
- `manifest_test::no_workspace_crate_dependency`: 2 クレートの `Cargo.toml` に、`nicxlive-sys` のほかの path の依存が無い（1.2・1.3）。
- `gate` の単体テスト: 印が `Idle` でないときの入口が `Reentrant` を返し、後回しの列が印の戻りで空になる（8.7・11.7）。

### Integration Tests（`crates/nicxlive/tests/puppet/`）

- `model_count_test`: 5 つのモデルを 1 つずつ読み、既定値のまま経過秒 1/60 で 1 フレーム進めて、表の数（パラメータ・命令・DrawPart・頂点・インデックス・マスクの区間・DynamicComposite）と照合する。表の数は固定したコミットで測った値として持つ。`b406be4` では Linux で 5 つとも要件 14 の表と同じだった（14.1・14.2・14.6）。
- `lifecycle_test`: 生成と後始末・viewport の検査・メモリからの読み込み・日本語のフォルダへ写した `empty08.inx` の読み込み・壊れたバイト列（先頭の 12 バイト・半分に切った Aka）での誤り・2 つ目の Puppet の拒否・読み直し・別のスレッドからの生成の拒否（6.1〜6.5・6.8・6.10〜6.12）。
- `param_test`: 表の順・名前と鍵での更新・片方の軸・表に無い名前・NaN・1 フレームに 2 回の更新・既定値から動かすと deform が変わること・`memory_load_matches_file_load`（7.1〜7.12・14.3）。
- `frame_test`: 順を外した呼び出しの誤り・経過秒の検査・窓の中の panic の後で次のフレームが進むこと・窓の中から別の Renderer を呼ぶと `Reentrant`・窓の中で手放した Renderer が窓の後で後始末されること・`to_owned` の中身が借用と同じこと・拡大率と平行移動が次の Tick の行列に効き、Tick と命令の窓の間に設定してもそのフレームの行列が変わらないこと（8.1〜8.10）。
- `host_test`: albedo の枠がホストの返したハンドルであること・0 の枠が `None`・作成の n 回目で失敗するホストでの `Error::Host` と `Poisoned`・読み込みの途中の失敗で作成と解放の数が合うこと・呼び返しの中の panic の持ち帰り・呼び返しの中からの呼び直しの誤り・後始末の後の `created == released`（9.3・11.1〜11.10・14.4・14.5・6.5・6.9）。
- `multi_renderer_test`: 2 つの Renderer（Aka と Midori・別々の viewport）を順に 6 フレーム進め、命令の数と、DrawPart ごとの頂点と deform の値が 1 体だけのときと同じ。片方のパラメータを動かしても、もう片方の deform が変わらない。3 つの Renderer で命令の数が同じ。フレームを交互に進めても同じ（14.16〜14.18・13.4）。照合は命令ごとの値で行う（共有バッファの頂点の数は合計になるため）。
- `part_test`: DrawPart と、相手がパーツの ApplyMask の番号が、どれもパーツの表に在る。番号から名前を引ける。同じ名前のパーツ（Arch-chan に 6 組）が別々の番号で載る。同じファイルを読み直すと同じ番号になる。番号が読み込みから後始末まで変わらない（10.1〜10.7）。
- `command_test`: 命令が 7 種類に分かれ、上流が出した順のまま届く。DrawPart の欄（行列・色・不透明度・ブレンドの種類が整数のまま・テクスチャの 3 つの枠）が読める。ApplyMask の相手の種類と dodge、BeginMask のステンシルの印、BeginDynamicComposite の欄が読める。頂点ごとの読み口の値が、共有バッファを位置と間隔から自分で引いた値と同じ。`render_targets` が 2 つのハンドルと viewport を返し、0 のハンドルが `None` になる（9.1〜9.11）。
- `error_test`: 誤りの種類ごとに 1 件ずつ起こし、型で区別できる（引数・nicxlive の失敗・ホストの失敗・呼ぶ順・表に無い名前・呼び直し・別のスレッド・`Poisoned`）。壊れたバイト列の読み込みが panic せずに誤りを返す（12.1〜12.3）。
- `log_test`: 壊れたバイト列を読ませて上流のログと失敗の文を出させ、出所 `nicxlive::native` の出来事として届く。UTF-8 でないバイトを含む文が、置き換え文字つきで届く。受け手が無いときも、読み込みの結果が変わらない（12.4〜12.7）。受け手の差し方は「設計の討議で決めたこと」15。
- `upstream_facts_test`: 「上流の動き」の表の右の列のテスト（13.1・13.2）。物理が `value` を書き換えること、実行時を作り直した後の最初のフレームが 1 回目と同じ値になること（時計の入れ直し）は、`param_test` と `nicxlive-sys` の `smoke_test` が確かめる。

### E2E（CI と道具）

- 的のビルドの CI の 7 つのジョブ（15.1〜15.11）。この spec の完了の PR で緑にする。
- `tools/test-all.ps1 -Format -License`: 2 クレートのテスト・同梱の照合・モデルの取り寄せ・公開前の確認（5 クレート・ネットなし）・ライセンスの 2 段が緑（14.13・16.12・17.6・2.9）。
- `tools/crates-io.ps1 -Verify`: 2 クレートが包みの中身だけから組み立てられる（16.5・2.4・2.6）。
- `tools/puppet-model-fetch.ps1 -SelfTest`・`tools/nicxlive-vendor.ps1 -Check` と `-SelfTest`（1 字変えたファイルを赤にする較正）。

### Performance

- 目標は置かない。測って文書に残す値: 3 つの的の C++ のビルドの時間（M5）と、Midori の 1 フレーム（Tick と取り出し）の時間。Linux（`-O2`）では、Midori の読み込み 2 回と 4 フレームが 1.1 秒だった。

## Security Considerations

- モデルのファイルは信頼できない入力である。読み込みは C++ の解析器（上流と stb_image と zlib）が行う。shim は例外を受け止めるが、上流の中の記憶の誤りは防げない。下流は、利用者が入れたモデルを読む前提でこの限界を知っておく必要がある（クレートの文書に書く）。
- ビルドはネットへ出ない。取り寄せるのはテスト用のモデルだけで、SHA-256 をリポジトリに固定し、https だけを許す。
- CI は読み取りの権限だけを持ち、秘密の値を読まない。

## 設計の討議で決めたこと（2026-12-23）

設計の草案が置いた前提と、設計の検証（`design-validation.md`）の指摘を、設計の討議で決めた。決めた内容は本文に反映してある。

1. **shim の作り（S2）**: `unity_native.cpp` を shim の翻訳単位へ取り込む。MSVC で通る前提で、通らなければ S3 に替え、shim の作りとタスクの数が変わる（M2）。これは MSVC で測るまで前提のままである。
2. **別のスレッドは誤りで断る**: 1 つの Renderer を 2 つのスレッドで使うコードをコンパイルできなくし、別のスレッドでの生成を `OtherThread` で断る。上流の時計がスレッドごとの変数なので、順に並べる形は作れない。要件 6.8 の文をこの形に直した。下流は、プロセスの全部のパペットを 1 本のスレッドで読んで進める。
3. **Boost の同梱の範囲**: ライブラリのフォルダの単位（26 フォルダ・22.3 MB）にする。リポジトリが約 25 MB 増える。足りないヘッダーは crates.io の利用者の手元で初めて分かるので、決め方がコンパイラに依らない方を採った。g++ が読んだヘッダーだけ（4.1 MB）の形は、コンパイラと版ごとに測り直しが要る。
4. **Puppet の渡し方**: Puppet の実体は Renderer の非公開の欄に置き、利用者には借用の読み口（`PuppetRef`・`PuppetMut`）を渡す。草案の `&mut Puppet` を返す形は、`std::mem::swap` で 2 つの Renderer の Puppet を入れ替えられ、後始末の順と Renderer どうしの分かれ目を破れるので採らない（設計の検証の指摘 1）。操作を全部 `Renderer` のメソッドにする案は、口が増えるので採らなかった。同じ型のホストの入れ替えは防がず、文書に書く。
5. **パーツの番号は UUID**: 上流のノードの UUID を番号にする。`uuid` の欄が数でないノードは読み直しで番号が変わりうるので、要件 10.5 を「全部のノードが UUID を持つとき」に直し、10.8（文書に書く）を足した。表の添え字を番号にする案は、上流が木のたどり方を変えると番号がずれるので採らなかった。
6. **`NDEBUG` と最適化**: C++ はいつも `NDEBUG` つき、dev のプロファイルでも `/O2` でビルドし、デバッグ情報を付けない。上流が試している構成（Release）に合わせる。`NDEBUG` を外すと添え字の検査 80 か所が働くが、プロセスを落とす `assert` 31 か所も働く。壊れたモデルへの備えは、命令の範囲とインデックスの値の確かめ（Renderer の `with_commands`）と、文書の注意書きで持つ。
7. **`ada-static.inx`**: 取り寄せの一覧に入れ、テストだけに使う。リポジトリは BSD-2-Clause で、絵そのものの条件の別記は見つからなかった。areka は再配布せず、元の場所から取り寄せるだけである。
8. **モデルの置き場**: 一覧・出どころの文書・`empty08.inx` を `vendors/puppet_models/` に置く。下流の `puppet-sample-shell` が同じ一覧を使える。
9. **道具は PowerShell 7**: `tools/*.ps1` の決まりに合わせる。クラウドの Linux のセッションで回すときは、環境の準備で `pwsh` を入れる。
10. **最初の版**: `main` の先頭から、名前を取るための 0.0.1 で、開発者が手元から出す。中身は空にしない。次のリリースからは、公開の段がワークスペースの版を出す。タグのコミットから出す今の予備の手順とは別の節として、手順書に書く。2 クレートが入る前のタグからは出せないためである。
11. **CI と PR の手順**: ⑴ 2 つの MSVC の的は、まず開発者の PC で測る。Linux と CI の機械でしか測れない物は、ブランチを push して下書きの PR で回す。⑵ `/kiro-complete` を「PR が既に在れば使い回す。その PR で的のビルドの CI が走っていれば緑を待ってからマージする」に直す。⑶ 緑を待つ間もマージの机を持つ。⑷ この spec の後も、的のビルドの CI が赤の PR はマージしない（設計の検証の指摘 2・要件 15.13・15.14）。きっかけの `paths` には、2 クレートと workflow のほかに、モデルの一覧と 3 本の道具も入れる。静的な CRT のジョブでも、動かせる的ではテストを回す。
12. **要件より広げた所**: `TextureHost::update` が誤りを返せる（要件 11.5・11.10）。EndDynamicComposite に描き先の情報を付ける（9.5）。`Renderer::close` がホストと最後の統計を返す（6.13）。Tick と取り出しの中の C++ の例外の後は、後始末だけを受ける（12.8）。4 つとも要件に書き足した。
13. **版の行が 4 行になる**: `[workspace.dependencies]` に `nicxlive-sys` の行が増える。版の指定には `=` を付ける。C の口は細かい版でも変わりうるので、古い `nicxlive` に新しい `nicxlive-sys` が組み合わさるのを防ぐ。`release` スキルの手順を直す。
14. **文書のコメントの言葉**: 1 行目を日本語、続きを英語にする。README は英語にする。
15. **ログのテストの受け手**: `log_test` は `tracing` の受け手を差す。ワークスペースの見張り（`crates/log-capture-kit/tests/with_default_guard_test.rs`）の例外の表に、`log_test.rs` と、ログの中で panic する受け手を差す `src/renderer_tests.rs` の 2 件を理由つきで足す。2 クレートは kit に依存できない（要件 1.2）ためである。
16. **`pub use raw::*`**: `nicxlive-sys` は生の束縛を公開するのが役目なので、束縛のモジュールを `raw` の名前で公開する。見張り `bindings_visibility_guard_test` には掛からない。
17. **zlib**: 新しい依存 `libz-sys`（機能 `static`）で引く。同梱する案は、同梱とライセンスの式が増えるので採らなかった。
18. **`cargo about`**: `about.toml` の `clarify` で同梱物のライセンスのファイルを指す。この設定は未検証で、載らなければ `about.hbs` に固定の節を足す。実装のタスクで確かめる。

## 実装前の突き合わせで決めたこと（2026-12-30）

`main` の `51b6da6e5` と突き合わせた。上流の `main` は `b406be4` のままで、差は 0 件だった。設計の後に `pr-check.yml` などが入ったので、次を直した。本文に反映してある。

1. **待つ CI の範囲**: `/kiro-complete` が緑を待つのは、的のビルドの CI が走った PR だけで、待つ相手もその CI だけにする（要件 15.13・15.14）。全部の CI を待つ案は、2 クレートに触らないコードの PR も `pr-check.yml`（約 10 分）を待ち、その間マージの机を持ち続けるので採らない。
2. **ライセンスの許可の一覧**: `BSD-2-Clause` と `BSL-1.0` を足す作業を、依存を足すタスク（2.1）へ移す。後で足すと、下書きの PR の `pr-check.yml` がそれまで赤になり、本物の失敗と見分けられない。
3. **機械の名札**: `windows-2025-vs2026` は廃止に向かうので `windows-2025` を使う。`windows-latest` を測る臨時のジョブは作らず、イメージが同じことを走りの記録で見る。
4. **公開の段の制限**: ジョブ全体を 210 分にする。

## Supporting References

### shim のヘッダーの構造体（`nicx_shim.h`）

設計の時点の下書きである。Clang の 3 つの的で詰め物の警告が出ず、bindgen の出力が 3 つの的で同じになることを確かめた。

```c
typedef uint32_t NicxResult;            /* NICX_OK 0 / NICX_INVALID_ARGUMENT 1 / NICX_FAILURE 2 / NICX_EXCEPTION 3 */
typedef struct NicxRenderer NicxRenderer;   /* 不透明 */
typedef struct NicxPuppet NicxPuppet;       /* 不透明 */

/* 命令の種類: NICX_CMD_DRAW_PART 0 / BEGIN_DYNAMIC_COMPOSITE 1 / END_DYNAMIC_COMPOSITE 2 /
   BEGIN_MASK 3 / APPLY_MASK 4 / BEGIN_MASK_CONTENT 5 / END_MASK 6
   マスクの相手: NICX_MASK_SOURCE_PART 0 / NICX_MASK_SOURCE_MASK 1
   NicxPartPacket::flags: NICX_PART_IS_MASK 1 / RENDERABLE 2 / MULTISTAGE_BLEND 4 / EMISSION_OR_BUMP 8
   共有バッファ: NICX_BUFFER_VERTICES 0 / NICX_BUFFER_UVS 1 / NICX_BUFFER_DEFORM 2 */

typedef struct NicxTextureDesc {
    int32_t width, height, channels, mip_levels, format;
    uint32_t render_target, stencil;
} NicxTextureDesc;

typedef size_t (*NicxCreateTextureFn)(void* user_data, const NicxTextureDesc* desc);
typedef void (*NicxUpdateTextureFn)(void* user_data, size_t handle, const uint8_t* data, size_t data_length,
                                    int32_t width, int32_t height, int32_t channels);
typedef void (*NicxReleaseTextureFn)(void* user_data, size_t handle);
typedef void (*NicxLogFn)(void* user_data, const char* message, size_t length);

typedef struct NicxParamInfo { uint32_t uuid, is_vec2; float min[2], max[2], defaults[2]; } NicxParamInfo;
typedef struct NicxParamValue { float value[2], latest_internal[2]; } NicxParamValue;

typedef struct NicxPartPacket {
    float model_matrix[16], render_matrix[16];
    float render_rotation, tint[3], screen_tint[3], opacity, emission_strength, mask_threshold;
    int32_t blend_mode;
    uint32_t flags, part_id, texture_count;
    uint64_t texture_handles[3];        /* albedo / emissive / bump。0 は無い */
    float origin[2];
    uint32_t vertex_offset, vertex_stride, uv_offset, uv_stride, deform_offset, deform_stride;
    uint32_t vertex_count, index_offset, index_count, reserved;
    uint64_t index_handle;
} NicxPartPacket;

typedef struct NicxMaskPacket {
    float model_matrix[16], mvp[16], origin[2];
    uint32_t vertex_offset, vertex_stride, deform_offset, deform_stride;
    uint32_t vertex_count, index_offset, index_count, reserved;
    uint64_t index_handle;
} NicxMaskPacket;

typedef struct NicxDynamicPass {
    uint64_t textures[3], stencil, orig_buffer;
    uint32_t texture_count, auto_scaled;
    float scale[2], rotation_z;
    int32_t orig_viewport[4], draw_buffer_count;
    uint32_t has_stencil, reserved;
} NicxDynamicPass;

typedef struct NicxCommand {
    uint32_t kind, uses_stencil, mask_source, mask_is_dodge;
    NicxPartPacket part;
    NicxMaskPacket mask;
    NicxDynamicPass dynamic_pass;
} NicxCommand;

typedef struct NicxRenderTargets { uint64_t render, composite, blend; int32_t viewport_width, viewport_height; } NicxRenderTargets;
typedef struct NicxTextureStats { uint64_t created, released, current; } NicxTextureStats;
```

### 調べた記録

設計の段の調査（Linux での実測・却下した案・出どころ）は `research.md` の 10 節に在る。
