# ギャップ分析: nicxlive-rs

> この文書は、`requirements.md`（生成済み・未承認）と、今のコード（`main` から分かれた枝の `a88dc46`）と、上流 nicxlive の 2 つのコミット（`5308152`・`b406be4`）を突き合わせた結果である。決めるための材料と選択肢を書き、決定は書かない。調べた日は 2026-12-23。
>
> 調べた場所は Linux のクラウドのコンテナである。**MSVC のビルド（3 つの的）は 1 度も動かしていない。** 上流のソースは作業用のフォルダ（リポジトリの外）へ取り寄せ、g++ 13.3 と Boost 1.90.0 のヘッダーでコンパイルとリンクと短い実行までを試した。本文では、確かめ方を「コードで確認」「Linux で実行して確認」「未検証」の 3 つで区別する。

## 0. 分析の要約

- **作る物はほぼ全部が新規である。** areka が直に C/C++ をビルドした前例は無く、cmake・bindgen・libclang を使うクレートも無い。ただし `rusqlite` の `bundled` が `cc` クレートで SQLite（C）をビルドしているので、MSVC の C コンパイラを x64 と ARM64 で呼ぶ道は、開発の機械でも `release.yml` でも既に通っている（1.3）。
- **上流の C API を包むだけでは、要件の 2 つを満たせない。** メモリからの読み込み（要件 5.13・6.3）と、読み込みの直後のパーツの表（要件 10.2）は、`unity_native.cpp` のファイルの中だけで見える状態（`gPuppets`・`RendererCtx`）に届かないと作れない。shim の作りを 3 案に分けて 4.3 に書いた。
- **nicxlive は大域の状態を多く持つ。** 共有バッファ（頂点・UV・deform）はプロセスに 1 組で、Renderer ごとに分かれていない。今の描画の先（current render backend）・viewport・時計も大域である。要件 6.8 の「1 つの Renderer を 2 つのスレッドから使わせない」だけでは、2 つの Renderer を別々のスレッドで使う競合を防げない（2.4）。
- **brief の「まだ確かめていないこと」の大半は、コードを読んで仮の答えを出せた。** 共有バッファは x の列と y の列を続けて並べた形で、位置と間隔の単位は浮動小数点数の個数である。`format` は今のところチャネルの数と同じ値しか渡らない。範囲の外の値は `value` にそのまま残り、キーの補間のときだけ 0〜1 に丸まる（2.3）。
- **進め方の候補**: ビルドは「cmake クレート＋上流の `CMakeLists.txt`」「`cc` クレートでファイルの一覧を自分で持つ」「自前の `CMakeLists.txt`」の 3 案、束縛は「ビルドのたびに作る」「作って置く」の 2 案がある。規模は L〜XL、リスクは High と見る（5 節）。

## 1. 現状調査（今のコードと運用）

### 1.1 ワークスペースと crates.io への公開

- 根の `Cargo.toml` の `members` は `crates/*` の 1 段だけで、`crates/` には 43 のフォルダがある。版は `[workspace.package]` の `version`（今は 0.3.0）を各クレートが `version.workspace = true` で受け継ぐ。
- `publish = true` のクレートは `dola`・`wintf`・`wintf-winmsg-executor` の 3 つである。ほかは `publish = false # 理由` の行を持ち、行が無いと `tools/crates-io.ps1` の判定「理由」が止める。
- `tools/crates-io.ps1` は、公開する一覧を冒頭の `$PUBLISH` の 1 か所で持つ。一覧に 2 つを足すと、同じファイルの較正の見本（`$good`。3 つのクレートと `areka` だけを持つ JSON）も直さないと、較正「list・good sample」が「一覧に在るが出せない」で落ちる（コードで確認）。
- `-Pending` は一覧の順に crates.io の索引を読み、**404（1 つも版が無い）のクレートに当たると、その場で失敗して終わる**（`Test-Index`）。`nicxlive`・`nicxlive-sys` は 2026-12-23 の時点で索引が 404 である（名前は空いている）。
  - 一覧に足した後の最初のリリースでは、公開の段（`crates-io.yml`）の段「残りの判定」が必ず 1 度止まり、その回は既存の 3 クレートも上がらない。`doc/crates-io-publish.md` の 6 節は、この止まり方を新しいクレートの最初の版を手元から出すきっかけとして書いている。要件の前提 Q13 はこの流れと合うが、「次のリリースが 1 度止まる」ことは要件に書かれていない。
- 公開の段は `windows-latest` で動き、段「公開前の確認」（`cargo publish --dry-run`・制限 30 分）が包みの中身だけからクレートを組み立てる。2 クレートを足すと、この段が C++ をビルドする。`target/crates-io` は別の出力の置き場なので、手元の `-Verify` でも C++ を最初からビルドする。
- 版を上げる手順（`.claude/skills/release/procedure.md`）は「根の `Cargo.toml` の 3 行」を前提にしている。`nicxlive` が `nicxlive-sys` に版つきで依存すると 4 行目が増える。手順書の末尾は「4 行目が増えたら段 1.3・2.1・3.2・5.1 と再開の表を直す」と、直す場所を挙げている。
- 既に出しているクレートの形: README は英語（`dola`・`wintf-winmsg-executor`）。`dola` は `[package.metadata.docs.rs]` で `default-target = "x86_64-pc-windows-msvc"` を指定している。`wintf` はテスト用の kit（`crash-report-kit`）を path だけの dev-dependencies で持つ（版の無い path の dev-dependencies は、包むときに cargo が外す）。

### 1.2 全体テストと GitHub Actions

- `tools/test-all.ps1` は `cargo test --workspace --no-run -j 4` と `cargo test --workspace` を回す。2 クレートがワークスペースの一員なら、全体テストを回す機械はどれも C++ をビルドする。`cargo fmt --all` と `cargo fmt --all -- --check` も 2 クレートに掛かるので、リポジトリに置く生成物（束縛）は rustfmt を通した形でないと赤になる。
- `release.yml`（`windows-2025-vs2026`・Rust 1.99.0 に固定）は `tools/package.ps1 -Arch all` を呼ぶ。ビルドは `cargo build -p areka -p areka-mcp-bridge` と `-p areka-shiori-host` だけである。**下流の spec が `areka` から `nicxlive` に依存するまで、`release.yml` は 2 クレートをビルドしない。** 要件の Boundary Context は「2 クレートが一員になると `release.yml` が C++ のビルドを含む」と読めるが、含むのは `cargo about generate --workspace`（ライセンスの表示の生成）だけである。
- `tech.md` の方針は「テストの門は手元の全体テスト。GitHub Actions はビルドと配布だけ（タグの push のときだけ）」である。PR で走る workflow は今 1 つも無い。要件 15.6 が最初の例になる。
- `tools/encoding-check.ps1` は `.github/workflows/*.yml` の `run:` の本文も見る（端末へ出す文は ASCII だけ、など）。新しい workflow もこの決まりに従う。
- 実行環境のイメージ（`windows-2025-vs2026`・版 20261213.340.1・公開の一覧で確認）: Visual Studio Enterprise 2026 18.13・CMake 4.5.0・LLVM 20.1.8・Ninja 1.13.2・vcpkg・`VC.Tools.ARM64` が入っている。`crates-io.yml` が使う `windows-latest` の中身は確かめていない。

### 1.3 C/C++ のビルドと束縛の前例

- 直に `cc`・`cmake`・`bindgen` を引くクレートは無い（`crates/*/Cargo.toml` を検索して 0 件）。
- 間接には在る。`Cargo.lock` に `cc 1.13.0`・`find-msvc-tools 0.1.17`・`libsqlite3-sys 0.40.0` が入っており、`rusqlite` の `bundled` が SQLite（C）を MSVC でビルドしている。`areka` はこれに依存するので、x64 と ARM64 の C のビルドは `release.yml` で毎回通っている。C++（`/std:c++20`・例外・標準ライブラリ）と CMake と libclang は初めてである。i686 で C をビルドした前例があるかは確かめていない。
- 束縛の前例は Windows の API の束縛である。`crates/tool-bindings` が指示書から束縛を作り、生成物をリポジトリに置き、全体テストの段 `bindings drift check` が作り直して比べる。生成器（`windows-bindgen`）は Rust だけで動くので、どの機械でも比べられる。bindgen は libclang が要るので、同じ形の比べ方をすると全体テストを回す機械に libclang が要る。

### 1.4 ワークスペース全体の見張り（新しいクレートにも掛かる）

`crates/log-capture-kit/tests/` の見張りは `crates/**/*.rs` を走査する。2 クレートを `crates/` に置くと、次の 4 つが掛かる（コードで確認）。

| 見張り | 中身 | 2 クレートへの影響 |
|---|---|---|
| `bindings_visibility_guard_test` | 裸の `pub mod bindings` と、`bindings` の道を含む裸の `pub use` を 1 件でも見つけると赤 | `-sys` クレートは生の束縛を公開するのが役目なので、モジュールの名前を `bindings` にして公開の道で出すと赤になる。別の名前にするか、見張りに例外を足す |
| `file_length_guard_test` | `.rs` は 1 ファイル 1,000 行まで。生成した束縛の例外は `tool-bindings` の指示書が指すファイルだけ | bindgen の生成物をリポジトリに置き、1,000 行を超えると赤になる |
| `temp_path_guard_test` | 標準ライブラリの一時フォルダの関数への言及を、例外の表の外で 1 件でも見つけると赤 | テストは `temp-path-kit` を使うか、cargo が結合テストに渡す `CARGO_TARGET_TMPDIR` を使う。要件 1.2 は kit への依存をどの種類でも禁じている |
| `doc_tree_guard_test` | `doc/` の実物と `doc/README.md` の表が食い違うと赤 | モデルの出どころの文書（要件 14.8）を `doc/` に足すなら表も直す |
| `with_default_guard_test`（2026-12-23 の設計の検証で追記） | `tracing` の受け手を差す呼び出しが、`log-capture-kit` の外に在ると、例外の表に無い限り赤 | ログのテスト（要件 12.4〜12.7）が受け手を差す。2 クレートは kit に依存できないので、例外の表に 1 件足すか、受け手なしで確かめる |

### 1.5 ライセンスの検査

- `deny.toml` の `allow` と `about.toml` の `accepted` は同じ 9 つ（MIT・Apache-2.0・Apache-2.0 WITH LLVM-exception・Unlicense・Zlib・0BSD・BSD-3-Clause・Unicode-3.0・ISC）で、`BSD-2-Clause` と `BSL-1.0` は無い。
- `THIRD-PARTY-NOTICES.md` は `cargo about generate --workspace` が作る。ワークスペースのクレート自身（`areka 0.3.0` など）も、ビルド用の依存（`cc`・`windows-bindgen` など）も載っている。`nicxlive-sys` の `license` を `MIT AND BSD-2-Clause AND BSL-1.0` にすると、`cargo deny` と `cargo about` の両方が 2 つのライセンスを求める。
- `tech.md` は「cargo の依存でない資産は `THIRD-PARTY-NOTICES.md` に載らない」と書いている。同梱する nicxlive・Boost・stb_image は cargo の依存ではない。要件 17.4 の「著作権の表示（Inochi2D Project・nijigenerate Project）を載せる」には、`cargo about` にクレートの中のライセンスのファイルを読ませる設定が要る見込みである（未検証）。

### 1.6 検体の取り寄せと、バイトを保つフォルダ

- `tools/sample-fetch.ps1` は、開発者が管理する URL と、隣に公開した `<URL>.sha256` を使う。毎回ハッシュのファイルを取り、いつも最新の版を置く（登記は版もハッシュも持たない）。登記の一覧は `sample-ghost-kit` の `nar-sample-path --fetch-list` が出し、相手は `.nar` の書庫である。
- 要件 14.10 は「決めた URL から SHA-256 を確かめて取り寄せる」で、ハッシュをリポジトリの側で固定する読みになる。今の仕組みとは、ハッシュの持ち主（取り寄せ先か、リポジトリか）が違う。
- 根の `.gitattributes` は `* text=auto eol=lf` である。バイトを 1 つも変えたくないフォルダは、その下に `* -text` の `.gitattributes` を置く前例がある（`vendors/sample_ghost/`・`crates/tool-bindings/winmd/`）。

### 1.7 前提の道具の文書

- 根の `README.md` の「ビルド > 前提」は、Rust・Visual Studio Build Tools・PowerShell 7・i686 の的・ARM64 の部品を挙げている。CMake と libclang は無い。

## 2. 上流 nicxlive を読んで分かったこと

断りが無ければ `5308152` の話である。行の番号はそのコミットの物である。

### 2.1 ビルドの形

| 項目 | `5308152`（2026-10-24） | `b406be4`（2026-12-19） |
|---|---|---|
| ライブラリ | 静的ライブラリ 1 つ（`nicxlive`） | 静的ライブラリ 3 つ（`nicxlive`・`nicxlive_common`・`nicxlive_imagefmt`） |
| ビルドするソース | `.cpp` 35 本（`core`・`fmt`・`utils` で 93 ファイル・1.08 MB） | `.cpp` 69 本（同じ 3 フォルダで 239 ファイル・2.46 MB） |
| `find_package` | `Boost 1.70`（ヘッダーだけ） | `Boost 1.90 COMPONENTS json`・`ZLIB`・`Threads` |
| ソースが読む Boost | `property_tree`（2 か所）と `qvm`（2 か所） | 同じ。`boost/json` の読み込みは 0 件 |
| zlib | 使わない | `core/imagefmt/png.cpp`・`png_reader.cpp` が `zlib.h` を読む（リンクが要る） |
| ファイルごとの指定 | 無い | 9 本のソースと `nicxlive_imagefmt` の全体に `/fp:strict`（MSVC）を付ける |
| C API のヘッダーの差 | − | `njgGetGcHeapSize` が消えただけ。`unity_native.cpp` の差は 39 行 |

- どちらのコミットも `install()` を持たず、`CMAKE_MSVC_RUNTIME_LIBRARY` も指定しない。`NICXLIVE_BUILD_SHARED` と `NICXLIVE_BUILD_TESTS` は既定が ON なので、OFF を渡す（要件 3.6）。
- `b406be4` の `Boost::json` は `CMakeLists.txt` の中だけの要求である。ソースは `boost/json` を読まないので、上流の `CMakeLists.txt` を使わなければ、Boost はヘッダーだけで足りる（Linux の g++ で 69 本の構文の検査が通った）。zlib は実際に要る。**要件の Q1 の「代わりの案」は Boost の json だけを挙げているが、zlib のリンクも増える。**
- `unity_native.cpp` は Windows で `windows.h`・`psapi.h` を読み、`#pragma comment(lib, "Psapi.lib")` を持つ（14〜18 行）。
- 17 本のソースが ASCII でないバイト（UTF-8 の注釈）を含む。上流の `BUILD.md` は、コードページ 932 の機械で C4819 の警告が出ると書いている。開発者の PC が日本語の Windows なら、`/utf-8` を渡す必要がある（ソースは変えない）。
- CPU ごとの分岐は `core/math/veca.hpp` の 2 か所（14 行・405 行）だけで、`_M_X64`・`_M_IX86_FP` で SSE を選ぶ。ARM64 ではスカラーの道になる。AVX2 は `NICXLIVE_ENABLE_AVX2`（既定 OFF）でコンパイラの指定を足すだけで、ソースに AVX2 の分岐は見つからなかった。**MSVC の ARM64 と i686 で通るかは未検証である。**
- 改行は全ファイル LF である（`git ls-files --eol` で 95 件とも `i/lf w/lf`）。同梱しても根の `.gitattributes` で中身は変わらない。

### 2.2 Linux で実際に試したこと

- `5308152` の 35 本を g++ 13.3（`-std=c++20`）と Boost 1.90.0 のヘッダーでコンパイルし、静的ライブラリにして、短い試しのプログラムとリンクして動かした。未解決のシンボルは無く、`njg*` の関数は 26 個が出ている。
- ビルドの時間は `-O0`・4 並列で 28 秒だった（MSVC での時間は未検証）。
- 試しのプログラムで確かめたこと: Renderer を 2 つ作れる。`njgBeginFrame` が描き先のテクスチャを 2 枚作る（幅と高さは viewport・チャネル 4・ミップ 1・`format` 4・描き先の印あり）。知らないハンドルは `InvalidArgument`、無いファイルは `Failure` が返る。`njgEmitCommands` の後、`getCurrentRenderBackend()` はその Renderer の `QueueRenderBackend` を返す。Renderer の破棄で 2 枚が解放され、作成と解放の数が合う。
- **Boost の同梱の大きさ**（コンパイラの依存の出力から、実際に読まれたヘッダーを数えた）:

  | 持ち方 | 本数 | 大きさ | gzip |
  |---|---|---|---|
  | 読まれたヘッダーだけ（g++ での値） | 708 | 4.1 MB | 0.51 MB |
  | 読まれたヘッダーの在る 23 フォルダを丸ごと | 約 2,500 | 21.5 MB | 2.0 MB |
  | nicxlive の `core`・`fmt`・`utils`（`5308152`） | 93 | 1.08 MB | 0.23 MB |

  要件の Q4 の見積もり（約 1,000 本・12 MB）より、最小の形は小さい。ただし Boost.MPL などはコンパイラごとに読むファイルが違うので、**MSVC で読まれるヘッダーは g++ の 708 本と同じにならない**（未検証）。どちらの持ち方でも、包みは 10 MB の上限に収まる見込みである。

### 2.3 C API の中身と、brief の「まだ確かめていないこと」への仮の答え

どれもコードを読んで出した答えである。テストでの確かめは実装の段に残る（要件 13）。

| 項目 | 仮の答え | 根拠 |
|---|---|---|
| ⑴ 命令の列が有効な期間 | `RendererCtx::queued` を指す。`njgBeginFrame`・`njgEmitCommands`・`njgFlushCommandBuffer`・`njgUnloadPuppet` で消える | `unity_native.cpp` 988・444・1141・961 行 |
| ⑴ インデックスが有効な期間 | backend のインデックスの表か、ノードのメッシュを指す。Flush では消えず、パペットの後始末かメッシュの入れ直しで消える | `unity_native.cpp` 334〜343 行・`backend_queue.cpp` 13〜17 行 |
| ⑴ 共有バッファが有効な期間 | `Vec2Array::rawStorage()` が、大域のアトラスの中の作業用の配列へ写して、その先頭を返す。**次の `njgGetSharedBuffers`（どの Renderer の呼び出しでも）で書き換わり**、読み込みと後始末でアトラスが組み直される。Flush では消えない | `veca.hpp` 326〜337 行・`shared_deform_buffer.cpp` 108〜150 行 |
| ⑵ `format` の値 | 3 か所の呼び出しのどれも、チャネルの数と同じ値を渡す（パペットのテクスチャ・DynamicComposite の描き先・フレームの描き先は 4）。ミップの段数はいつも 1 | `unity_native.cpp` 235・266・1001・1008 行 |
| ⑵ 作成の失敗の扱い | ホストが 0 を返しても、nicxlive は誤りにしない。パペットのテクスチャは黙って飛ばす。DynamicComposite の描き先は、**ホストのハンドルの代わりに内部の番号を命令に入れる**。フレームの描き先は、0 でも作成の数を 1 つ増やす | `unity_native.cpp` 235〜245・266〜269・1000〜1013 行 |
| ⑶ 位置と間隔の単位 | 共有バッファは長さ 2n の浮動小数点数の列で、前半が x、後半が y である。頂点 i は `data[offset + i]` と `data[stride + offset + i]`。`stride` はアトラスの要素の数 n で、**単位は浮動小数点数の個数**（バイトではない） | `veca.hpp` 326〜337 行・`part.cpp` 599〜601 行 |
| ⑷ 範囲の外の値 | `njgUpdateParameters` は丸めずに `value` へ入れる。キーの間の補間に使う正規化の値だけが 0〜1 に丸まる。読み返す `value` は外の値のままである。知らない UUID は黙って捨てる | `unity_native.cpp` 767〜776 行・`binding_impl.hpp` 885〜893 行 |
| ⑸ `latestInternal` | `Parameter::update()`（Tick の中）で `(value + 足し算の合計) × 掛け算の平均` に変わる | `binding_impl.hpp` 871〜879 行 |
| ⑹ 2 つ以上の Renderer | 作れる。ただし共有バッファは Renderer ごとでなくプロセスに 1 組で、全 Renderer の全パペットが同じアトラスに入る。`njgGetSharedBuffers` は Renderer の在る無しを見るだけである | `unity_native.cpp` 1101〜1109 行・`shared_deform_buffer.cpp` 165〜167 行 |
| ⑺ 1 つの Renderer に 2 つ以上の Puppet | 読める。`njgEmitCommands` は読み込んだ順に全パペットを 1 本の列へ描く。**パペットの境目の印は無い** | `unity_native.cpp` 1063〜1071 行 |

> ⑺ の追記（2026-12-23）: Linux で実行すると、1 つの Renderer に 2 つの Puppet を読んだときに出る命令は、後から読んだ Puppet の分だけだった。コードの読みと合わない。9.3 を見ること。

要件に関わる、ほかの読み取り:

- **例外**: `try` で受けるのは `njgLoadPuppet` だけである。Tick・Emit・後始末の中の例外は C API の外へ出る。shim で受ける必要がある（要件 5.4 のとおり）。
- **ファイルのパス**: `fmt::inLoadPuppet` は `std::ifstream(std::string)` で開く（`fmt/fmt.hpp` 145 行）。MSVC の実装は、この形のパスを UTF-8 でなく ANSI のコードページで読むので、**日本語を含むパスは開けない見込みである**（未検証）。拡張子は小文字の `.inp`・`.inx` だけを通す。
- **メモリからの読み込み**: `fmt::inLoadPuppetFromMemory` はヘッダーのテンプレートで、shim から呼べる。先頭がマジックのバイトでないと、中身を JSON として読もうとして例外を投げる（Linux で実行して確認）。読んだ Puppet を Renderer に結ぶ処理は `njgLoadPuppet` の中にしか無い。
- **Tick**: 経過秒が正でないか有限でないとき、nicxlive は時計を進めないが、パペットの更新は行う（1039〜1043 行）。要件 8.4 は呼ぶ前に断るので、この動きには当たらない。
- **時計**: `gUnityTimeTicker` は大域で、`njgTickPuppet` を呼ぶたびに経過秒を足す。パペットが 2 つあって両方を Tick すると、時計は 1 フレームに 2 回進む。物理の動きへの影響は確かめていない。
- **描き先の情報**: `njgGetRenderTargets` の `blendFramebuffer` はいつも 0 である（1118〜1128 行）。要件 9.9 の「3 つのハンドル」のうち 1 つは、今の上流では「無い」になる。
- **ログ**: 呼び返しへ出るのは、読み込みの例外と、アニメーションの名前の誤りだけである。`NJCX_PROFILE=1` のときの計測の行は、呼び返しを通らずに標準エラーへ出る。
- **パラメータの名前**: `njgGetParameters` が返す名前のポインタは、スレッドごとの作業用の配列を指し、同じスレッドの次の呼び出しまで有効である（694 行）。値の読み出しは、全パラメータの一括の口しか無い。

### 2.4 スレッドと大域の状態

- `unity_native.cpp` の mutex（`gMutex`）は 1 本で、再帰しない `std::mutex` である。テクスチャの呼び返しは、`njgBeginFrame`・`njgEmitCommands`・`njgLoadPuppet`・`njgUnloadPuppet`・`njgDestroyRenderer` の中で、この mutex を持ったまま呼ばれる。呼び返しの中から nicxlive を呼ぶと、**別の Renderer への呼び出しでも**止まる。
- brief は「全 API は 1 本の mutex で直列になる」と書くが、mutex が守るのはハンドルの表の出し入れである。`njgCreateRenderer` の本体・`njgLoadPuppet` の読み込み・`njgUpdateParameters` の書き込み・`njgSetPuppetScale` などは mutex の外で動く。
- mutex の外にある大域の状態: 今の描画の先（`render/common.cpp` 6 行の `gCurrentBackend`。`5308152` ではスレッドごとでない）・共有バッファの 3 つのアトラス・viewport・INP の形式の印（`fmt.hpp` の `inpModeFlag`）・時計。
- このため、**2 つの Renderer を別々のスレッドで同時に使うと、データの競合が起きうる**。要件 6.8 は「Renderer とそれに属する Puppet」の同時の使用だけを断っている。Renderer が `Send` で `!Sync` の型だと、この競合はコンパイルで防げない。
- 共有バッファがプロセスに 1 組なので、Renderer A の命令の窓が開いている間に Renderer B が共有バッファを取り出すと、A が借りている列の中身が書き換わる。1 つのスレッドの中でも起きる。

### 2.5 shim から nicxlive の中へ届く道

- `RendererCtx`・`PuppetCtx`・`gRenderers`・`gPuppets` は、`unity_native.cpp` の無名の名前空間とファイルの中の変数である。別のファイルの shim からは見えない。Renderer と Puppet のハンドルは、この見えない型へのポインタである。
- 公開のヘッダーから届く物: `getCurrentRenderBackend()`・`QueueRenderBackend::queue`（公開のメンバー）・`PartDrawPacket::node`（出どころの Part への弱い参照）・`Node::uuid`・`Node::name`・`Node::puppetRef()`・`Puppet::getAllParts()`・`Puppet::findParameter()`。
- `njgEmitCommands` が作る命令の列は、`backend->queue` と同じ順で 1 対 1 に対応する（`packQueuedCommands`）。Emit の後に `getCurrentRenderBackend()` から `queue` を読めば、命令ごとの出どころの Part が分かる。ノードの UUID はモデルのファイルから読むので、読み直しても同じ値になる見込みである（`node.cpp` 1088 行。ファイルに UUID が無いモデルでの値は未確認）。
- `unity_native.cpp` を shim の翻訳単位へ `#include` で取り込むと、ファイルの中の名前が shim から見える。Linux では、取り込んだ shim と、同じ `unity_native.cpp` を含む静的ライブラリを一緒にリンクしても、二重の定義にならなかった（リンカが、要るシンボルの無いメンバーを取り出さないため）。MSVC のリンカでの動きは未検証である。

## 3. 要件 → 資産の対応表

印の読み方: **Missing**＝今のコードに無く、作る物。**Constraint**＝今のコードか上流の作りが、やり方を縛る。**Unknown**＝確かめていない。

| 要件 | 今ある資産 | ギャップ |
|---|---|---|
| 1 クレートの構成 | `members = crates/*`・`publish` の行の決まり・`dola` の `Cargo.toml` の形 | **Missing**: 2 クレート。**Constraint**: 1.4 の見張り。`links = "nicxlive"` の前例は無い。要件 1.2 の「dev の依存も 0」は、`wintf` の前例（kit を dev で持つ）より厳しい |
| 2 ソースの固定と同梱 | `* -text` の `.gitattributes` の前例 | **Missing**: 同梱・照合の道具・上げる手順。**Constraint**: リポジトリが 5〜23 MB 増える。**Unknown**: MSVC で読まれる Boost のヘッダーの範囲 |
| 3 `cargo build` でのビルド | `cc` が間接に入っている。README の「前提」 | **Missing**: `build.rs`。**Constraint**: CRT（4.2）・`/utf-8`・`install()` が無い。**Unknown**: MSVC でのビルドの時間、深いフォルダでのパスの長さ |
| 4 3 つの的 | x64・ARM64 の C のビルドは通っている | **Unknown**: C++ が ARM64 と i686 で通るか（最初のタスクで確かめる・要件 4.3） |
| 5 shim と生の束縛 | 上流の `njgGetWasmLayout`（一部の欄だけ） | **Missing**: shim の全部。**Constraint**: メモリからの読み込みとパーツの一覧は、C API を包むだけでは作れない（2.5）。`size_t`・ポインタ・`bool` を持つ構造体は、的ごとに配置が違う |
| 6 Renderer と Puppet の寿命 | − | **Missing**。**Constraint**: 大域の状態（2.4）。`njgRuntimeTerm` は表を消すだけで、テクスチャの解放を呼ばない。**Unknown**: 日本語のパス（MSVC） |
| 7 パラメータ | − | **Missing**。**Constraint**: 上流の更新は 2 軸をまとめて書く。値の読み出しは一括だけ。**Unknown**: 物理のドライバが `value` を書き換えるか |
| 8 フレームと命令の窓 | − | **Missing**。**Constraint**: 上流は順を守らせない。窓の排他は Renderer ごとでは足りない（2.4） |
| 9 命令と共有バッファ | − | **Missing**。上流の構造体に要る欄はそろっている。`blend` のハンドルはいつも 0 |
| 10 パーツの識別 | − | **Missing**。**Constraint**: C API に無い。届く道は 2.5 |
| 11 テクスチャのホスト | − | **Missing**。**Constraint**: 失敗（0）を nicxlive が誤りにしない。要件 11.5 と 11.6 は Rust の中継の側で作る。失敗の後、nicxlive の状態は「テクスチャが欠けたまま」になる |
| 12 誤りとログ | `tracing`（ワークスペースの依存）・`logging.md` | **Missing**。**Constraint**: ログの呼び返しはプロセスに 1 つ。例外の文を運ぶ口は shim に作る |
| 13 上流の動きの確かめ | 2.3 の仮の答え | テストでの確かめが残る。⑹ と ⑺ は要件の約束に関わる（6 節 D5・D6） |
| 14 モデルでの照合 | `sample-fetch.ps1`・`sample-ghost-kit`（`.nar` 用） | **Missing**: モデルの取り寄せ・出どころの文書。**Constraint**: 今の取り寄せは「取り寄せ先の隣の `.sha256`」の形。**Unknown**: Arch-chan・`empty08`・`ada-static` の出どころとライセンス、表の数を測った条件 |
| 15 的のビルドの CI | `release.yml`（ARM64 の道具の調べ方・Rust の固定） | **Missing**: workflow。**Constraint**: PR で走る CI は初めて。`encoding check` の決まり |
| 16 公開の段 | `crates-io.ps1`・`crates-io.yml`・手順書・`release` スキル | 一覧と較正の見本と文書を直す。**Constraint**: 最初のリリースは `-Pending` で 1 度止まる（1.1）。4 行目 |
| 17 ライセンス | `deny.toml`・`about.toml` | **Constraint**: 許可の一覧に 2 つ無い（開発者の承認）。**Unknown**: `cargo about` に同梱物の著作権の行を載せる方法 |
| 18 クレートの文書 | `dola` の README と docs.rs の指定 | **Missing**。**Unknown**: docs.rs でビルドが通るか（`build.rs` がネイティブのビルドをする） |

## 4. 実装の進め方の案

### 4.1 全体の形

2 クレートは新しく作るしかない（案 B）。公開の段・全体テスト・ライセンスの検査・文書は、今ある物に足す（案 A）。全体は 2 つを合わせた形（案 C）になり、ここに選ぶ余地は無い。選ぶ余地があるのは、4.2〜4.6 の 5 つである。

### 4.2 C++ をビルドする道具

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **B1** cmake クレート＋上流の `CMakeLists.txt` | brief の Approach のとおり。`Boost_INCLUDE_DIR` で同梱の Boost を渡し、`NICXLIVE_BUILD_SHARED`・`NICXLIVE_BUILD_TESTS` を OFF にし、ターゲット `nicxlive` だけをビルドする | ソースの一覧とコンパイラの指定を上流が持つ。固定したコミットを上げるときに追う物が少ない | 利用者と全部の機械に CMake が要る。cargo のデバッグのプロファイルでは CMake が `/MDd` を選びうるので、`CMAKE_MSVC_RUNTIME_LIBRARY` などで `/MD` にそろえる。`b406be4` では `Boost::json` のライブラリと `ZLIB` を `find_package` に見つけさせる必要がある。**Unknown**: cmake クレート 0.1.58 が Visual Studio 2026 を扱えるか、CMake 4.5 で `CMP0167 OLD`（FindBoost）が動くか、ARM64 と i686 の指定の渡り方 |
| **B2** `cc` クレートで、ソースの一覧を `build.rs` が持つ | 上流の `CMakeLists.txt` を使わず、`.cpp` の一覧と include の道を自分で書く | CMake が要らない。`cc` は MSVC を探す道が x64 と ARM64 で既に通っている。`cc` は CRT に `/MD`（`crt-static` のときは `/MT`）だけを使い、デバッグ用の CRT を選ばないので、Rust とそろう。`unity_native.cpp` を一覧から外して shim だけに取り込める（4.3 の S2）。`b406be4` でも Boost の json が要らない | 一覧と指定を自分で持つ。固定を上げるたびに、上流の `CMakeLists.txt` との差（追加のソース・`/fp:strict` の指定）を写す。写し漏れを見つける検査が要る。brief の「cmake クレート」と違う |
| **B3** cmake クレート＋自前の `CMakeLists.txt` | `nicxlive-sys` に自前の `CMakeLists.txt` を置き、同梱のソースと shim を 1 つにビルドする | CRT と指定を 1 か所で決められる。shim も同じ仕組みでビルドできる | CMake が要るうえに、一覧も自分で持つ（B1 と B2 の悪い点の両方） |

`5308152` ではファイルごとの指定が無いので、B2 で写す物は 35 本の名前と include の道 3 つで済む。`b406be4` 以降は写す物が増える。

### 4.3 shim の作り

| 案 | 中身 | 作れる物 | 上流への寄りかかり |
|---|---|---|---|
| **S1** `njg*` を包むだけ | shim は別のファイルで、`unity_native.hpp` と公開のヘッダーだけを使う | 要件 5.13 のうち、メモリからの読み込み以外。パーツの番号は、Emit の後に `getCurrentRenderBackend()` の `queue` から読む。**パーツの表は、最初のフレームの命令に出た Part からしか作れない**（要件 10.2 の「読み込みが終わったとき」に合わない） | 小さい。`getCurrentRenderBackend()` が Emit の後もその Renderer を指す、という動きに頼る |
| **S2** `unity_native.cpp` を shim の翻訳単位へ取り込む | shim の `.cpp` が上流の `unity_native.cpp` を `#include` する。ソースは変えない | 全部。メモリからの読み込みは、`njgLoadPuppet` の後半（Puppet を表と Renderer に結ぶ処理）を shim の中で同じ順に行う。パーツの表は `gPuppets` から Puppet を引いて作る。パペットごとの命令の区切りも作れる | 中くらい。ファイルの中の名前（`gPuppets`・`RendererCtx` の欄）に頼る。名前が変わればコンパイルが落ちるので、固定を上げるときに気づける。B1 と組むときは、静的ライブラリの中の同じ定義とぶつからないことを MSVC で確かめる（Linux では確認済み） |
| **S3** `unity_native.cpp` を使わず、同じ役目を shim に書く | `QueueRenderBackend`・`Puppet` などの中の API の上に、約 1,200 行の橋を自分で書く | 全部。口の形を自由に決められる | 大きい。中の API は 2 か月で 228 ファイルが変わった。固定を上げるたびに橋を直す。上流の直し（寿命・テクスチャ）を自分で追う |

### 4.4 生の束縛を作る時点（要件の Q5）

| 案 | 中身 | 要る物 | 注意 |
|---|---|---|---|
| **A** ビルドのたびに bindgen | `build.rs` が shim のヘッダーから束縛を作る | 利用者と全部の機械に libclang | bindgen が的ごとの配置の検査を束縛に入れるので、要件 5.9（コンパイルの時点の照合）が付いてくる。生成物は `OUT_DIR` に出るので 1.4 の見張りに掛からない。bindgen とその依存がビルド用の依存に入り、`THIRD-PARTY-NOTICES.md` に載る |
| **B** 作ってリポジトリに置く | 束縛を作り直す人だけが bindgen を回す | 利用者は C++ のコンパイラ（と B1 なら CMake）だけ | 3 つの的で 1 つの束縛を使うには、**shim の構造体を的によらない配置にする**（`size_t`・ポインタ・`bool` を使わず、幅の決まった整数にする）か、的ごとに束縛を持つ。食い違いの検査を全体テストに入れるなら、libclang を使わない形（ヘッダーのハッシュを束縛に書いて比べる、など）を選ぶ。1,000 行の見張りと `pub mod bindings` の見張りに掛かる |
| **C** bindgen を使わず手で書く | shim のヘッダーは自分で書く小さい物（関数 20 前後・構造体 10 前後）なので、`extern "C"` も手で書く | 同上 | 要件 5.14（bindgen で作る）を変えることになる。配置の照合（要件 5.7〜5.9）が食い違いを止める唯一の仕組みになる |

### 4.5 ワークスペースへの入れ方（要件の Q2）

- **M1 一員にする**（要件の前提）: 公開の道具・版・ライセンスの検査がそのまま効く。全体テストを回す機械はどれも C++ をビルドし、4.2 と 4.4 で決まる道具が要る。1.4 の見張りが掛かる。`release.yml` は下流が依存するまでビルドしない（1.2）。
- **M2 外に置く**: 根の `exclude` に入れ、2 クレートで別のワークスペースにする。独立したワークスペースの前例は `crates/pilot/examples/pilot-windows-rs-next/` にある。全体テストは C++ をビルドしないが、`crates-io.ps1`（`cargo metadata` でワークスペースを読む）・版の同期・`cargo deny`・`cargo about` を 2 クレートのために別に回す仕組みを作る。下流が `areka` から依存した時点で、どのみち全部の機械が C++ をビルドする。

### 4.6 テスト用のモデルの置き方（要件の Q11）

- **G1 git に置く**: 取り寄せが要らない。Midori は約 20 MB で、今の検体の合計（16 MB）より大きい。
- **G2 ハッシュをリポジトリに固定して取り寄せる**（要件の前提）: 取り寄せ先は第三者の場所でもよい。`sample-fetch.ps1` に新しい形（固定のハッシュ）を足すか、別の道具を作る。Aka と Midori の今の置き場は `Inochi2D/example-models`（Git LFS・CC BY 4.0・Design and Rigging: seagetch）である。
- **G3 開発者の場所に置き、今の取り寄せの形を使う**: 開発者が管理する URL にモデルと `.sha256` を置く。今の `sample-fetch.ps1` の流れに近いが、登記の一覧は `.nar` 用（`sample-ghost-kit`）なので、モデルの行を足す場所を決める。CC BY 4.0 の再配布にはクレジットが要る。`ada-static` は再配布の条件が分からない。
- **G4 Git LFS**: areka は今 LFS を使っていない。

どの案でも、2 クレートは `sample-ghost-kit` に依存できない（要件 1.2）。テストは「`target` の下の決まった置き場」を読むだけの形になる。

## 5. 規模とリスク

- **規模: L〜XL**（brief の見積もりは 18〜26 タスク）。新しいクレート 2 つ・C++ の shim・`build.rs`・同梱と照合・安全な API（要件 6〜12）・モデルの取り寄せ・新しい workflow・公開の段と文書 4 つの直し、と作る物の種類が多い。shim を S3 にすると XL に寄る。
- **リスク: High**。理由は次の 4 つである。
  1. MSVC の 3 つの的で C++ が通るかを、この環境では確かめられない。ARM64 と i686 は上流の文書にも CI にも無い。
  2. 上流は版を付けずに速く動く（2 か月で 244 ファイル・3 万行）。固定を上げるたびに、shim とビルドの設定と表の数を見直す。
  3. 大域の状態（2.4）のため、安全な API の約束（スレッド・Renderer の数・命令の窓）を誤ると、`unsafe` を書かない利用者のコードで未定義の動きが起きる。
  4. 道具が増える（CMake・libclang）と、全体テストを回す全部の機械と 2 つの workflow に影響する。

個別のリスクと、設計で確かめること:

- Windows のパスの長さ。ワークツリーの下の `target\<的>\debug\build\nicxlive-sys-<ハッシュ>\out\...` に、Boost の深いフォルダか CMake の中間のファイルが入る。260 字を超えるとビルドが落ちる（未検証）。
- 動的な CRT にそろえると、実行ファイルは C++ の実行時の DLL（`MSVCP140.dll` など）を新しく要る見込みである（未検証）。この spec は実行ファイルを配らないが、下流が `areka.exe` に結ぶと配布物の前提が変わる。
- ホストがテクスチャの作成に失敗した後、nicxlive は続けて動き、命令にホストの物でないハンドルが入りうる（2.3 の ⑵）。
- docs.rs は Linux の機械で、指定した的の文書を作る。`build.rs` が MSVC のビルドを始めると失敗する見込みである（未検証）。

## 6. 要件の討議に上げる事項

要件の「前提と未決の事項」の番号（Qn）と対応づけて書く。この分析で新しく出た物には「新」と書いた。

1. **D1（Q1）固定するコミット**: `b406be4` を選ぶと、上流の `CMakeLists.txt` は Boost の json に加えて **ZLIB** も求める（Q1 に書かれていない）。ソースは Boost の json を使わないので、4.2 の B2 なら Boost はヘッダーだけで足りるが、zlib のリンクは残る。`5308152` は表の数を測ったコミットで、依存が最も少ない。`b406be4` は寿命とテクスチャの直しを含む。
2. **D2（新・Q4 と Q5 に関わる）C++ をビルドする道具**: 4.2 の B1・B2・B3。利用者の前提の道具に CMake を入れるかが決まる。brief は cmake クレートと書いている。
3. **D3（Q4）Boost の持ち方の細かさ**: 読まれたヘッダーだけ（MSVC で測り直し、3 つの的の和を取る）か、フォルダ単位（約 2,500 本・21.5 MB）か。どちらも包みは 10 MB に収まる見込みで、違いは areka のリポジトリの増え方と、照合と入れ替えの手間である。
4. **D4（新・Q7 に関わる）shim の作り**: 4.3 の S1・S2・S3。S1 では、メモリからの読み込みと「読み込みの直後のパーツの表」を作れない。S2 と S3 は上流のファイルの中の名前か、中の API に頼る。要件 10.7（ソースを変えずに取り出す）はどの案でも守れる。
5. **D5（新・要件 6.8・6.10・6.11・8.7）スレッドと Renderer の数の約束**: 大域の状態のため、守る範囲は「Renderer ごと」でなく「プロセス全体」になる。案は 3 つある。⑴ 実行時を表す値を 1 つのスレッドに縛り、Renderer と Puppet をそこから作る。⑵ 安全な API がプロセスに 1 つの錠を持ち、どの口もそれを取る。⑶ Renderer をプロセスに 1 つに限る（要件 6.11 の形）。共有バッファがプロセスに 1 組なので、⑴ と ⑵ でも「命令の窓はプロセスで同時に 1 つ」の決まりが要る。
6. **D6（新・要件 13 の ⑺）1 つの Renderer に 2 つ以上の Puppet**: 命令は読み込んだ順に 1 本の列になり、境目の印が無い。下流が sakura と kero を別の窓に描くなら、パペットごとの区切りが要る。区切りを安全な API が出すか（S2・S3 なら作れる）、パペットごとに Renderer を分けさせるか（D5 と合わせて決める）。時計がパペットの数だけ進む点（2.3）は、実装の段で確かめる。
7. **D7（Q5）束縛を作る時点**: 4.4 の A・B・C。B を選ぶなら、shim の構造体を的によらない配置にするかと、食い違いの検査の形と、1.4 の見張りの扱い（モジュールの名前・行数）を合わせて決める。
8. **D8（Q2）ワークスペースの一員にするか**: 4.5 の M1・M2。Q2 に足す事実は 2 つである。`release.yml` は下流が依存するまで 2 クレートをビルドしない。一員にすると 1.4 の 4 つの見張りが掛かる。
9. **D9（新・要件 11.5）ホストの失敗の後の Renderer**: nicxlive は失敗を誤りにしないので、安全な API が誤りを返した後も、Renderer の中にはテクスチャの欠けた状態が残る。失敗の後は後始末しか受け付けない形にするか、続けて使わせるか。
10. **D10（新・要件 6.4）ファイルからの読み込みの道**: 日本語のパスは上流の読み込みでは開けない見込みなので、安全な API が Rust でファイルを読み、メモリからの読み込みへ渡す形が候補になる。その形では、拡張子でなく中身の先頭で形式を見分ける（先頭が合わないと JSON として読んで失敗する）。拡張子の検査を安全な API に残すかを決める。
11. **D11（Q11）モデルの置き方と出どころ**: 4.6 の G1〜G4。今の取り寄せの仕組みは、要件 14.10 の「ハッシュを固定する」形と違う。Arch-chan・`empty08`・`ada-static` の出どころとライセンスは、開発者に聞く必要がある。
12. **D12（Q12）的のビルドの CI**: PR で走る workflow は初めてで、`tech.md` の「GitHub Actions はビルドと配布だけ」に 1 行足すことになる。使うイメージ（`windows-2025-vs2026` か `windows-latest` か）も決める。ARM64 のテストを GitHub の ARM64 の機械で動かすかは Q12 のとおり。
13. **D13（Q13）最初の公開の時点**: 一覧に足した後の最初のリリースで、公開の段は `-Pending` の 404 で 1 度止まり、その回は既存の 3 クレートも上がらない。開発者が手元から 2 クレートの最初の版を出すには、手元で C++ のビルドが通る必要がある。リリースの前に最初の版を出しておく案もある。
14. **D14（Q14）ライセンス**: `BSD-2-Clause` と `BSL-1.0` を `deny.toml` と `about.toml` の両方に足す承認が要る。4.4 の A を選ぶと、bindgen とその依存も `THIRD-PARTY-NOTICES.md` に載る（BSD-3-Clause・Apache-2.0・MIT・ISC で、今の一覧に収まる見込み。`cargo deny` は回していない）。
15. **D15（Q6）Linux と docs.rs**: `5308152` は Linux の g++ でコンパイル・リンク・短い実行まで通った。Linux を門に入れるなら、回す場所は GitHub Actions になる（全体テストは Windows で動く）。docs.rs については、環境変数 `DOCS_RS` が在るときにネイティブのビルドを飛ばす形が候補になる（束縛をリポジトリに置く案 B と組む）。
16. **D16（Q15 の CRT）C++ の実行時の DLL**: 動的な CRT だけに対応すると、下流の実行ファイルが `MSVCP140.dll` などを要る見込みである。`crt-static` にも対応するかを、配布物を持つ下流の都合と合わせて決める。
17. **D17（新・要件 1.2）dev の依存も 0 にするか**: `wintf` は kit を path の dev-dependencies で持ち、包むときに cargo が外している。同じ形を許せば `temp-path-kit` を使える。許さないなら、テストの一時のファイルは `CARGO_TARGET_TMPDIR` で `target` の下に置く。
18. **D18（新・要件 7.5・7.11）片方の軸の更新と、今の値の読み出し**: 上流の更新は 2 軸をまとめて書き、読み出しは全パラメータの一括しか無い。shim に 1 件ずつの口を足すか（S2・S3）、安全な API が最後に書いた値を控えるか。物理のドライバが `value` を書き換えるなら、控えは古くなる。
19. **D19（新・要件 18）README と文書の言葉**: 既に出しているクレートの README は英語である。コードの文書のコメントは、リポジトリの決まりで 1 行目が日本語になる。crates.io の利用者に向けた README を英語にするかを決める。
20. **D20（新・要件 9.9・12.4）要件の文の小さな直し**: `blend` のハンドルは今の上流ではいつも 0 である。ログは読み込みの例外など数種類しか出ない。Boundary Context の「`release.yml` が C++ のビルドを含む」は、下流が依存した後の話である。

## 7. 設計の段で調べること（Research Needed）

MSVC が要る物は、設計では仮の答えと「外れたら直す所」を書き、タスクの先頭で測る。

- **MSVC の 3 つの的でのビルド**: `5308152`（と、選ぶなら `b406be4`）が x64・ARM64・i686 でコンパイルとリンクを通るか。要る指定（`/utf-8`・`/EHsc`・`/std:c++20`・`/bigobj` が要るか）。ビルドの時間。
- **B1 を選ぶ場合**: cmake クレートが Visual Studio 2026 の生成器を選べるか。CMake 4.5 で `CMP0167 OLD` が動くか。デバッグのプロファイルで `/MD` になる指定。`--target` ごとの生成器への渡り方。パスの長さ。
- **S2 を選ぶ場合**: MSVC のリンカで、shim の中の定義と静的ライブラリの中の同じ定義がぶつからないか（B2 なら、一覧から外せば起きない）。
- **MSVC で読まれる Boost のヘッダーの一覧**（`/showIncludes`）と、3 つの的の和。
- **日本語のパス**: `std::ifstream(std::string)` が MSVC で開けないことの確認。
- **構造体の配置**: 3 つの的での大きさと欄の位置。`bool`・`size_t`・ポインタを避けた形にしたときの大きさ。
- **表の数を測った条件**（Q10）: 何フレーム目か・Tick の秒数・viewport。開発者に聞くか、Linux のビルドで数え直す。
- **モデルの出どころ**: Arch-chan・`empty08`・`ada-static` の URL とライセンス。Aka と Midori の大きさと、LFS の実体の URL。
- **`cargo about`**: `nicxlive-sys` の中のライセンスのファイル（nicxlive の BSD-2-Clause・Boost の BSL-1.0）を拾わせる設定と、著作権の行が `THIRD-PARTY-NOTICES.md` に出るか。
- **docs.rs**: `build.rs` を持つ `-sys` クレートで、Windows の的の文書を作れる形。
- **`windows-latest` の中身**: 公開の段が使うイメージに、選んだ道具（CMake・libclang）が在るか。
- **物理と時計**: パペットが 2 つのときの時計の進み方と、ドライバがパラメータの `value` を書き換えるか。
- **ファイルに UUID の無いノード**: 読み直しても同じ番号になるか（要件 10.5）。

## 8. 参照

- 上流: https://github.com/nijigenerate/nicxlive （`5308152`＝2026-10-24・`b406be4`＝2026-12-19）。読んだファイルは `CMakeLists.txt`・`cmake/*.cmake`・`BUILD.md`・`core/unity_native.hpp`・`core/unity_native.cpp`・`fmt/fmt.hpp`・`core/render/shared_deform_buffer.cpp`・`core/render/backend_queue.hpp`・`core/render/part_draw_packet.hpp`・`core/render/common.cpp`・`core/math/veca.hpp`・`core/param/binding_impl.hpp`・`core/timing.cpp`・`core/nodes/node.hpp`・`core/puppet.hpp`。
- Boost 1.90.0: https://github.com/boostorg/boost/releases/tag/boost-1.90.0 （ヘッダーの本数と大きさを測るのに使った）。
- モデル: https://github.com/Inochi2D/example-models （`Aka.inx`・`Midori.inx`・CC BY 4.0・Git LFS）。
- 実行環境のイメージ: https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-VS2026-Readme.md
- crates.io の索引: `index.crates.io/ni/cx/nicxlive`・`nicxlive-sys` は 404（2026-12-23）。`cmake` の最新は 0.1.58、`bindgen` の最新は 0.73.2（MSRV 1.71）。
- リポジトリの中: `Cargo.toml`・`tools/crates-io.ps1`・`tools/test-all.ps1`・`tools/package.ps1`・`tools/sample-fetch.ps1`・`.github/workflows/crates-io.yml`・`.github/workflows/release.yml`・`doc/crates-io-publish.md`・`.claude/skills/release/procedure.md`・`deny.toml`・`about.toml`・`.kiro/steering/tech.md`（「crates.io への公開」・Testing）・`crates/log-capture-kit/tests/*_guard_test.rs`・`crates/tool-bindings/`・`README.md`（「前提」）。

## 9. 要件の討議での仕分け（2026-12-23）

6 節の事項を、開発者に聞く物と、設計の段で決める物に分けた。

### 9.1 6 節への追記: 配布物のビルドは静的な CRT を使う

- `tools/package.ps1` は配布物を `RUSTFLAGS=-C target-feature=+crt-static` でビルドし、段「check static linking」で、できた exe が VC++ の実行時の DLL を読むと失敗にする（コードで確認）。
- D16 は「動的な CRT にそろえると `MSVCP140.dll` が要る見込み」と書いたが、配布物は動的な CRT でビルドされない。`nicxlive-sys` が動的な CRT だけに対応すると、下流が `areka.exe` に結んだ時点で、CRT の食い違いでリンクが落ちるか、上の段が失敗する。
- 全体テスト（`tools/test-all.ps1`）は Rust の既定（動的な CRT）でビルドする。2 クレートは両方の CRT でビルドできる必要がある。`cc` クレートは `crt-static` の指定を見て `/MT` と `/MD` を選ぶ。cmake クレートでの渡し方は未検証である。

### 9.2 設計の段で決める事項

開発者に聞かず、`/kiro-design` で決める。

1. C++ のビルドの細部: コンパイラの指定（`/utf-8`・`/EHsc`・`/std:c++20`・`/bigobj` が要るか）、ソースの一覧を自分で持つときの写し漏れの検査、パスの長さ、ビルドの時間（4.2・7 節）。
2. Boost のヘッダーの持ち方の細かさ（D3）。読まれたヘッダーだけか、フォルダ単位か。
3. shim の作り（D4）。メモリからの読み込みと、読み込みの直後のパーツの表を要件が求めるので、S2 か S3 から選ぶ。
4. プロセス全体の排他の作り方（D5）。実行時を表す値を 1 つのスレッドに縛るか、プロセスに 1 つの錠を持つか。
5. 束縛をリポジトリに置くときの細部（D7）。的によらない構造体の配置、libclang を使わない食い違いの検査、1.4 の見張り（モジュールの名前・1,000 行）の通し方。
6. ファイルからの読み込みの道（D10）。Rust でファイルを読んでメモリからの読み込みへ渡すか、拡張子の検査を残すか。
7. 的のビルドの CI の細部（D12）。使うイメージ、的と CRT の組み合わせの表。
8. `cargo about` に同梱物の著作権の行を載せる設定（D14・1.5）。
9. docs.rs で文書を作る形（D15）。`DOCS_RS` が在るときにネイティブのビルドを飛ばすか。
10. 片方の軸の更新と、今の値の読み出しの作り方（D18）。
11. モデルの取り寄せの道具の形（D11）。`tools/sample-fetch.ps1` に固定のハッシュの形を足すか、別の道具にするか。出どころの文書の置き場（`doc/` に置くなら `doc/README.md` の表も直す）。
12. 実装の段で測る物: パペットが 2 つのときの時計の進み方、ファイルに UUID の無いノードの番号、物理のドライバがパラメータの値を書き換えるか（7 節）。

### 9.3 2 体のパペットを同時に扱えるかの実測（2026-12-23）

要件の討議で、開発者が「伺かは通常でも 2 体を表示する。2 体以上の同時の管理は nicxlive の仕組みでできるか」と尋ねた。`5308152` を Linux（g++ 13.3）でビルドした静的ライブラリに、`njg*` を直に呼ぶ試しのプログラムをリンクして測った。モデルは `Inochi2D/example-models` の `Aka.inx` と `Midori.inx` である。MSVC では測っていない。

測り方: 1 フレームを「`njgBeginFrame` → `njgTickPuppet`（1/60 秒）→ `njgEmitCommands` → `njgGetSharedBuffers` → 命令を読む → `njgFlushCommandBuffer`」とし、DrawPart が指す範囲の頂点と deform の値を足し合わせて、フレームごとに比べた。

| 形 | 結果 |
|---|---|
| Renderer 1 つに Puppet 1 つ（基準） | Aka: 命令 210・DrawPart 92・共有バッファの頂点 3,439・インデックス 18,471・BeginMask 28・BeginDynamicComposite 3。Midori: 220・97・6,050・30,831・29・3。brief の表と合う |
| **Renderer 2 つ・それぞれに Puppet 1 つ**（同じプロセス・同じスレッド・Renderer を 1 つずつ順に 1 フレーム回す） | **動く。** 6 フレームとも、どちらの Renderer の命令の数も、頂点と deform の値の合計も、基準と小数点以下 6 桁まで同じだった。viewport は Renderer ごとに別の大きさ（800×1200 と 400×600）で持てた。テクスチャの作成は Renderer ごとのホストへ届き、命令のハンドルはそのホストが返した物だった |
| 上の形で、片方の Puppet のパラメータを 1 つ動かす | 動かした方の deform だけが変わり、もう片方は 1 桁も変わらなかった |
| 上の形で、片方の Puppet と Renderer を後始末する | 残った方は、そのまま次のフレームを出せた。作成と解放の数は、どちらのホストでも合った |
| 同じモデルを 2 つの Renderer に 1 つずつ読む | 動く。2 つとも基準と同じ値だった |
| **Renderer 1 つに Puppet 2 つ** | **使えない。** 共有バッファには 2 体分（頂点 9,489＝3,439＋6,050）が入るが、出た命令は後から読んだ Puppet の 220 件だけで、先に読んだ Puppet の命令は出なかった |

読み取れること:

- 2 体以上を同時に扱うには、Puppet ごとに Renderer を 1 つ作る。この形は、命令・頂点・テクスチャ・パラメータのどれも混ざらずに動いた。
- 時計（`gUnityTimeTicker`）は `njgTickPuppet` のたびに進むが、2 体を回したときの値が 1 体のときと同じだったので、この測り方の範囲では動きに差が出ていない。
- 共有バッファはプロセスに 1 組なので、ある Renderer の命令を読み終える（Flush する）前に、別の Renderer の命令を取り出してはいけない。この測りでは Renderer を 1 つずつ順に回した。
- D6 の「命令は読み込んだ順に 1 本の列になる」は、実行の結果と合わない。1 つの Renderer に 2 つ目の Puppet を読ませる使い方は、安全な API で断る形が候補になる。
- brief の表の「頂点」は、共有バッファの頂点の数である。DrawPart の頂点の数の合計（Aka 3,939・Midori 6,360）とは合わない。

### 9.4 最新のコミット（`b406be4`）での測り直し（2026-12-23）

開発者が「固定するコミットは着手時の最新版」と決めたので、9.3 と同じ試しを `b406be4` でも回した。69 本の `.cpp` を g++ 13.3（`-std=c++20 -O1`）と Boost 1.90.0 のヘッダーでコンパイルし、静的ライブラリ 1 つにまとめ、zlib と pthread をリンクした。上流の `CMakeLists.txt` と Boost の json は使っていない。ファイルごとの浮動小数点の指定（`-ffp-contract=off` など）は付けていない。MSVC では測っていない。

| 形 | 結果 |
|---|---|
| ビルドとリンク | 通った。C API のヘッダーの差は `njgGetGcHeapSize` が消えた 1 か所だけで、9.3 の試しのプログラムをそのまま使えた |
| Renderer 1 つに Puppet 1 つ・1 フレーム目 | Aka と Midori のどちらも、brief の表の数と同じだった（命令 210・220、DrawPart 92・97、共有バッファの頂点 3,439・6,050、インデックス 18,471・30,831、BeginMask 28・29、BeginDynamicComposite 3・3） |
| **Renderer 2 つ・それぞれに Puppet 1 つ** | **動く。** 6 フレームとも、どちらの Renderer も、1 体だけで回したときと同じ命令の数と同じ値の合計を出した。テクスチャの作成と解放の数も、ホストごとに合った |
| Renderer 1 つに Puppet 2 つ | `5308152` と同じく、出た命令は後から読んだ Puppet の分だけだった |

`5308152` と違った点（設計と下流に関わる）:

- **Aka は 2 フレーム目から命令が減る。** 1 体だけで回しても、命令は 210 → 146 → 138 → 130、BeginDynamicComposite は 3 → 2 → 1 → 0 と減った。Midori は 220 と 3 のままだった。`5308152` ではどちらも毎フレーム同じ数だった。DynamicComposite の描き先を、中身が変わらない間は描き直さない作りになったと読める（コードでは確かめていない）。描く側（`puppet-d3d11-draw`）は、DynamicComposite の描き先のテクスチャをフレームをまたいで保つ必要がある。
- 共有バッファの deform の値の合計が、`5308152` と大きく違った（Aka の 1 フレーム目で 74,182 と 4,978）。deform の中身の決まりが変わった見込みである（コードでは確かめていない）。
- Requirement 14 の表の数は 1 フレーム目の値として `b406be4` でも合うが、2 フレーム目から後の数はモデルによって変わる。照合は 1 フレーム目で行う。

## 10. 設計の段の調査と決定（2026-12-23）

設計（`design.md`）を書くときに調べたことと、決めた理由を残す。調べた場所は 9 節と同じ Linux のコンテナ（g++ 13.3・Clang 18・Boost 1.90.0）で、**MSVC では何も動かしていない。** 上流のソースはリポジトリの外の作業用のフォルダに置き、リポジトリへは写していない。使ったスキルは `kiro-spec-design`（調査は full）と `japanese-writing` である。

### 10.1 要約

- **Feature**: `nicxlive-rs`
- **Discovery Scope**: Complex Integration（新しいクレート 2 つ・C++ のビルド・外部のライブラリの包み）
- **Key Findings**:
  - 上流（`b406be4`）はスレッドに縛られている。時計がスレッドごとの変数で、別のスレッドからの Tick は例外になる。排他は「実行時を 1 つのスレッドに縛る」形しか作れない。
  - shim の S2（`unity_native.cpp` の取り込み）で、メモリからの読み込み・パーツの番号・片方の軸の更新が全部作れた。5 つのモデルで、ファイルからの読み込みと同じ結果になった。
  - 2 つと 3 つの Renderer は、180 フレーム・パラメータを動かしながらでも、1 体だけのときと 1 桁も違わなかった。ただし、同じスレッドで実行時を終えて作り直すと、時計を入れ直さない限り最初のフレームから値が狂う。

### 10.2 調べたこと

#### 上流のスレッドごとの変数

- **Context**: 9.2 の 4（排他の作り方）を決めるため。
- **Sources**: `core/timing.cpp` 13〜16 行（`gTimeFunc`・`gCurrentTime`・`gLastTime`・`gDeltaTime` が `thread_local`）・`core/nodes/node.cpp` 35 行（`g_takenUUIDs`）・`core/texture_loading.cpp` 12〜13 行・`core/unity_native.cpp` 549〜556 行（`njgRuntimeInit` は初期化済みなら何もしない）。
- **Findings**:
  - `njgRuntimeInit` は、呼んだスレッドにだけ時計の関数を入れる。別のスレッドで `njgTickPuppet` を呼ぶと `std::bad_function_call` が投げられた（実行して確認）。上流の `njgTickPuppet` は例外を受けない。
  - `njgRuntimeTerm` の後、別のスレッドで `njgRuntimeInit` から始めると、30 フレームが元のスレッドのときと同じ値になった。
  - 同じスレッドで `njgRuntimeTerm` → `njgRuntimeInit` と進むと、`gLastTime` が前の実行時の値のまま残り、最初の Tick の経過秒が負になる。180 フレームの全部で deform が違った（相対の差は最大 124 倍）。`njgRuntimeInit` の直後に `inUpdate` を 1 回呼ぶと、180 フレームが同じ値に戻った。
- **Implications**: 実行時は 1 つのスレッドが持つ。型を `!Send` にし、別のスレッドでの生成は誤りで断る。shim の `nicx_runtime_init` は `inUpdate` を呼ぶ。

#### S2 の試し（`unity_native.cpp` を取り込んだ翻訳単位）

- **Context**: 9.2 の 3・6・10・12。
- **Sources**: 作業用のフォルダの試しのプログラム（`unity_native.cpp` を `#include` し、`njgLoadPuppet` の後半を写したメモリからの読み込みを足した物）。上流の 68 本（`unity_native.cpp` を除く）の静的ライブラリとリンクした。
- **Findings**:
  - コンパイルとリンクが通った（g++・11 秒）。`gPuppets`・`gRenderers`・`RendererCtx::backend`・`ensurePuppetTextures`・`applyTextureCommands` に届く。
  - 5 つのモデルで、ファイルからの読み込みとメモリからの読み込みが、パーツの表・命令の数・頂点と deform の値の合計まで同じだった。
  - 命令ごとのパーツ: DrawPart は全部（Aka 92・Midori 97・Arch-chan 39）、相手がパーツの ApplyMask も全部（28・30・1）で、`backend->queue[i]` の `PartDrawPacket::node` からノードを引けた。番号はパーツの表に全部在った。
  - パーツの表: Aka 79・Midori 84・Arch-chan 33・`ada-static` 1・`empty08` 0。UUID が 0 の物と重なる物は無い。Arch-chan には同じ名前のパーツが 6 組在る。別々に読んだ 2 回で、番号は同じだった。
  - 壊れた入力: 先頭の 12 バイトだけ・半分に切った Aka・空のどれも例外になった。半分に切った Aka は `std::exception` でない型が投げられた。shim は全部の型を受ける必要がある。
  - Puppet を後始末した Renderer に、もう一度読み込めた。Puppet の無い Renderer は 0 件の命令を返した。
- **Implications**: S2 を選ぶ。メモリからの読み込みの手順が上流とずれたら、ファイルからの読み込みと比べるテストが見つける。

#### 2 体・3 体・交互の進め方

- **Sources**: 同じ試しのプログラム。構成は設計のとおり（`-O2 -DNDEBUG`・18 本に `-ffp-contract=off -fno-fast-math`）。
- **Findings**:
  - Renderer 2 つ（Aka と Midori）で、15 フレームごとにパラメータを最小と最大へ動かしながら 180 フレーム進めた。Aka の命令の数・頂点と deform の値の合計は、1 体だけのときと全フレームで同じだった。時計が 1 フレームに 2 回進むことは、結果を変えなかった。
  - Renderer 3 つ（Aka・Midori・Aka）でも同じだった。テクスチャの作成と解放の数は、ホストごとに合った（84・89・84）。
  - フレームを交互に進めても（A の開始 → B の開始 → A の Tick → B の Tick → A の取り出し → B の取り出し）、命令の数と値は同じだった。ただし、取り出しのときの viewport は最後に開始した Renderer の物になる。shim は Tick と取り出しの前に、描き先と viewport を入れ直す。
  - 共有バッファの頂点の数は、プロセスの全部の Renderer の合計になる（Aka を 2 つの Renderer に読むと 6,878）。要件 14 の表の「頂点」は、Renderer が 1 つのときの値である。
- **Implications**: 2 体以上は Puppet ごとに Renderer を作る形で成り立つ。2 体の照合のテストは、命令ごとの値で比べる。

#### パラメータとテクスチャの呼び返し

- **Findings**:
  - 最大 1 のパラメータに 6 を入れると、`value` は 6 のまま、Tick の後の `latestInternal` も 6 だった。更新だけでは `latestInternal` は変わらない。
  - `Parameter::value` の x だけを書くと、y は元のままだった。
  - 物理のドライバは `value` を書き換える。120 回の Tick で、Aka は 34 件のうち 16 件、Arch-chan は 19 件のうち 4 件が、ホストが触っていないのに変わった。安全な API は値を控えない。
  - 作成の呼び返しの `format` はいつも `channels` と同じ（1・3・4）、ミップはいつも 1 だった。Aka は 84 回の作成（モデル 76・フレームの描き先 2・DynamicComposite の描き先 3 とステンシル 3）で、更新は 82 回（フレームの描き先のほか全部）。
  - Arch-chan は、DrawPart の 39 件のうち 36 件で emissive か bump の枠にもハンドルが入る（brief の「実のハンドルは albedo だけ」は Aka と Midori の話である）。
  - ホストが n 回目から 0 を返すと、読み込みは成功のまま、フレームの描き先は 0、DynamicComposite の描き先は上流の内部の番号（85・86 など）になった。上流の統計は、失敗したフレームの描き先も作成に数えた（ホストが作った 10 に対して 12）。
- **Implications**: ホストの失敗の後は後始末だけを受ける。統計は安全な API が自分で数える。

#### `NDEBUG` と最適化

- **Sources**: 上流の `assert(` は 31 か所、`NDEBUG` の分岐は 84 か所。上流の Release は CMake の既定で `NDEBUG` を定義する。
- **Findings**: 最適化なし（`-O0`）は、68 本のビルドが 4 コアで 86 秒・ライブラリが 208 MB、Midori の読み込み 2 回と 4 フレームが 12.0 秒だった。`-O1` は 60 MB・2.1 秒、`-O2 -DNDEBUG` はビルド 123 秒・57 MB・1.1 秒だった。`-O1`（`NDEBUG` なし）と `-O2 -DNDEBUG` で、5 つのモデルの数と deform の値の合計は同じだった。
- **Implications**: `NDEBUG` をいつも定義し、cargo の最適化が 0 のときも C++ は `-O2`（`/O2`）にする。

#### shim の構造体と bindgen

- **Sources**: 下書きのヘッダー（`design.md` の Supporting References）。Clang 18 の `--target`（`x86_64-unknown-linux-gnu`・`x86_64-pc-windows-msvc`・`aarch64-pc-windows-msvc`・`i686-pc-windows-msvc`）と `bindgen-cli` 0.73.2。
- **Findings**:
  - 欄を `int32_t`・`uint32_t`・`uint64_t`・`float` だけにすると、4 つの的で大きさが同じになり（`NicxCommand` 544・`NicxPartPacket` 264 など）、`-Wpadded` が何も出さなかった。
  - bindgen の出力は 4 つの的で 1 字違わず同じだった（488 行・`rustfmt --check` を通る）。出力には、大きさ・整列・欄ごとの位置を定数の式で比べる照合が入る。
  - マクロの定数は `u32` になる。結果の型を `uint32_t` にすると、定数と型がそろう。
- **Implications**: 束縛は 1 つのファイルで 4 つの的に使える。1,000 行の見張りにも掛からない。

#### Boost の範囲

- **Findings**:

  | 決め方 | 本数 | 大きさ | gzip |
  |---|---|---|---|
  | g++ が読んだヘッダーだけ | 708 | 4.1 MB | 0.51 MB |
  | `#include` と文字列の中のパスを条件によらず全部たどった集まり | 1,215 | 14.4 MB | — |
  | 上の 2 つの和 | 1,269 | 14.5 MB | — |
  | 全部たどって届いたヘッダーの在るフォルダと直下のファイル（34 フォルダ・27 ファイル） | 3,270 | 28.1 MB | 2.87 MB |

  - 全部たどる走査は、g++ が実際に読んだヘッダーのうち 54 本を拾えなかった（マクロで組み立てる `#include`。MPL の前処理済みのヘッダーなど）。ファイル単位の範囲は、走査だけでは決められない。
  - フォルダの単位では、g++ が読んだ 23 フォルダは、全部たどった 34 フォルダに含まれる。34 フォルダには `winapi`・`system`・`predef` など、Windows の分岐で読まれうる物が入る。
  - 同梱の相対パスは最長 73 字である。
  - 出どころは `https://github.com/boostorg/boost/releases/download/boost-1.90.0/boost-1.90.0-b2-nodocs.tar.xz`（51,942,532 バイト・SHA-256 `9e6bee9ab529fb2b0733049692d57d10a72202af085e553539a05b4204211a6f`）。
- **Implications**: フォルダの単位を選ぶ。範囲の決め方がコンパイラに依らない。

#### 上流の同梱物とライセンス

- **Findings**: `core/licenses/` に 16 のファイルが在る（D の実行時と Phobos から写した部分が 14＝Boost Software License 1.0、inmath＝MIT、nijilive＝BSD-2-Clause）。`core/imagefmt/LICENSE.imagefmt` は BSD-2-Clause（Tero Hänninen）。stb_image は MIT かパブリックドメイン。SPDX の式は `MIT AND BSD-2-Clause AND BSL-1.0` で足りる見込みである（`phobos-locale-case.txt` が触れる Unicode の表の条件は、実装で全文を読んで確かめる）。
- **Findings**: Windows では、`core/compat/default_random.cpp` が `bcrypt` を `GetProcAddress` で引き、`core/unity_native.cpp` が `#pragma comment(lib, "Psapi.lib")` を持つ。ASCII でないバイトを含むソースは 28 本である。上流は `<source_location>`・`<span>`・`<bit>`・`<concepts>` を使う。

#### テスト用のモデルの出どころ

- **Sources**: `Inochi2D/inochi2d`（`08aa172c65b2f908aa8393301ce6fa85415da4d7`）・`Speykious/arch-chan`（`ed43dcf7e88d56f79d2e42fecb084bf6923f44e0`）・`Inochi2D/example-models`（`cd95dd00ddff63b1f7d2b84a19914c3c70d05945`）。
- **Findings**:
  - `empty08.inx` と `ada-static.inx` は `Inochi2D/inochi2d` の `examples/` に在る。リポジトリの `LICENSE` は BSD-2-Clause（Inochi2D Project・Kitsunebi Games）である。`examples/` に、絵のライセンスの別記は見つからなかった。
  - `Arch Chan Model.inp` は `Speykious/arch-chan` の `Inochi2D/` に在る。README と `LICENSE.md` が CC0 1.0 と書く。
  - 3 つとも取り寄せて読み、要件 14 の表の数（1 フレーム目）と同じだった。バイト数と SHA-256 は `design.md` の ModelShelf の表に書いた。
  - Aka と Midori は、コミットを固定した URL（`media.githubusercontent.com/media/Inochi2D/example-models/<コミット>/<名前>`）でも同じバイト数で取れる。
  - Arch-chan と Aka は、2 フレーム目から命令が減る（Arch-chan は 49 → 39）。表の照合は 1 フレーム目で行う。

#### `cc` と `libz-sys`

- **Findings**: `cc`（1.13.0 が `Cargo.lock` に在る・最新は 1.15.0）は `compile_intermediates`・`objects`・`static_crt`・`cargo_debug` を持つ。コンパイラの呼び出しの行は、環境変数 `CC_ENABLE_DEBUG_OUTPUT` か `cargo_debug` のときだけ出る。`libz-sys` 1.1.33 は機能 `static` で zlib をソースからビルドし、`cargo:include` を出す（`DEP_Z_INCLUDE`）。MSVC の的ではいつもソースからビルドする。
- **Implications**: 浮動小数点の指定が要る 18 本は別の `cc::Build` で中間のファイルまで作り、もう 1 つの `cc::Build` に足して、静的ライブラリを 1 つにする。AVX2 の検査のために、`build.rs` が自分で指定の行を出す。

### 10.3 形の比べ

| 案 | 中身 | 良い点 | 悪い点 | 結果 |
|---|---|---|---|---|
| 排他 A: スレッドに縛る | 型を `!Send` にし、持ち主のスレッドを 1 つに限る | 上流のスレッドごとの変数と合う。錠を待たない | Renderer をスレッドの間で動かせない | 採る |
| 排他 B: プロセスの錠 | 型を `Send` にし、どの口も錠を取る | スレッドの間で動かせる | 上流の時計がスレッドごとなので、動かした先で Tick が例外になる | 採らない |
| Puppet を Renderer が持つ | `load_*` が `&mut Puppet` を返す | 後始末の順を破れない。総称の引数が Puppet に広がらない | Puppet を別の値として持てない | 採る |
| Puppet を独立した値にする | Renderer と共有の持ち主を使う | 要件の文の「Puppet を返す」に字のとおり合う | Renderer が先に手放された Puppet の状態が増える | 採らない |
| インデックスを 1 本の列へ写す | shim が 1 フレームぶんを写し、命令は位置と数で指す | 構造体にポインタが要らない。寿命が命令の窓と同じになる | 毎フレーム約 62 KB（Midori）を写す | 採る |
| インデックスをポインタのまま渡す | 構造体に `uint64_t` でポインタを入れる | 写さない | 寿命が上流のメッシュに依る | 採らない |
| パーツの番号を UUID にする | 上流のノードの UUID をそのまま出す | 討議の決定のとおり。モデルを作る道具の番号と同じ | UUID の無いノードは読み直しで変わる | 採る（未決の事項 5） |
| zlib を `libz-sys` で引く | cargo の依存 | 同じ zlib をほかのクレートと 1 つにできる（`links = "z"`） | 依存が 1 つ増える | 採る |
| zlib を同梱する | ソースを `vendor/` に置く | 依存が増えない | 同梱とライセンスの式が増える | 採らない |

### 10.4 リスクと手当て

- MSVC の 3 つの的でビルドできるかが未検証である。タスクの先頭で測り、通らなければ止めて報告する（`design.md` の M1・M2）。
- 上流は版を付けずに速く動く。コミットを上げる手順と、3 つの検査（ソースの一覧・メモリからの読み込みとファイルからの読み込みの比べ・モデルの数）で差を見つける。
- 取り寄せ先（GitHub の配信）が消えると、モデルを使うテストが回らない。SHA-256 はリポジトリに在るので、別の置き場へ移せる。
- リポジトリが約 31 MB 増える（Boost 28.1 MB・nicxlive 2.5 MB）。
- 壊れたモデルは C++ の解析器が読む。例外は shim が受けるが、上流の中の記憶の誤りは防げない。

### 10.5 参照（設計の段で足した物）

- 上流 `b406be421253b13792c6d5b8e4af2347d5fc9931`: `core/timing.cpp`・`core/render/common.cpp`・`core/render/command_emitter.cpp`・`core/render/commands.hpp`・`core/render/part_draw_packet.hpp`・`core/math/veca.hpp`・`core/math/mat4.hpp`・`core/puppet.cpp`・`core/nodes/node.cpp`・`fmt/fmt.hpp`・`core/fmt/binfmt.hpp`・`cmake/NicxliveCommon.cmake`・`cmake/NicxliveImagefmt.cmake`・`core/licenses/`。
- https://github.com/Inochi2D/inochi2d （`examples/empty08.inx`・`examples/ada-static.inx`・BSD-2-Clause）
- https://github.com/Speykious/arch-chan （`Inochi2D/Arch Chan Model.inp`・CC0 1.0）
- https://github.com/Inochi2D/example-models （`Aka.inx`・`Midori.inx`・CC BY 4.0）
- https://github.com/boostorg/boost/releases/tag/boost-1.90.0 （`boost-1.90.0-b2-nodocs.tar.xz`）
- crates.io: `cc` 1.15.0・`libz-sys` 1.1.33・`bindgen-cli` 0.73.2（2026-12-23）

### 10.6 設計の討議の結果（2026-12-23）

設計の検証（`design-validation.md`・判定 GO）の指摘 3 件と、草案の未決の事項を、開発者が推奨案のとおり一括で承認した。決めた内容は `design.md` の「設計の討議で決めたこと」に在る。10.3 の表から変わった行は次の 1 つである。

| 案 | 結果 | 理由 |
|---|---|---|
| Puppet を Renderer が持ち、`load_*` が `&mut Puppet` を返す | 採らない | `std::mem::swap` で 2 つの Renderer の Puppet を、`unsafe` なしで入れ替えられる（設計の検証が rustc 1.97 で確かめた）。A の Tick が B の Puppet を進め、A を手放すと B の Puppet が後始末される |
| Puppet の実体を Renderer の非公開の欄に置き、借用の読み口（`PuppetRef`・`PuppetMut`）を渡す | 採る | 読み口を入れ替えても指す先は入れ替わらない。使い方（`renderer.puppet_mut()` から `set`）は変わらない |

設計の検証が足した事実:

- 交互の進め方は、描き先と viewport を入れ直さないと 2 つ目の Renderer が食い違い、入れ直すと 4 フレームとも同じだった。
- 意味だけを壊した Aka 12 種（範囲の外のインデックス・足りない UV・範囲の外のテクスチャの番号など）を `NDEBUG` つきで読ませて、落ちた物は無かった（5 種は失敗を返し、7 種は読めた）。インデックスに 60000 を入れたモデルは読め、そのまま命令に出る。安全な API は、命令の範囲とインデックスの値を読ませる前に確かめる。
- Renderer を `thread_local!` に置いた形を C++ で作って valgrind で見たが、不正な読み書きは出なかった。
- `/kiro-complete` は PR を完了のときに 1 回だけ作ってすぐマージする。PR の CI の緑を待つ手順は無かったので、この spec が足す。
