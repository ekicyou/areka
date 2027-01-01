# Implementation Plan

> **実装を始める前に**: `/kiro-validate-design nicxlive-rs` を回し、今のコードとのずれを確かめて設計を直す（文書だけのウェーブの約束）。この計画は Linux のコンテナで書いた。MSVC のビルドは 1 度も動かしていない。実装は Windows の PC で行う。
>
> - **並べ方**: 設計の「実装の順」のとおりに並べた（上流の確かめ → 同梱とビルドと最小の shim と CI → MSVC で測る → shim の全部と生の束縛 → 安全な API → モデルでの照合 → 公開の段・ライセンス・文書）。1 つだけ前に出した。モデルの置き場と取り寄せ（群 4）は、shim と安全な API のテストがモデルを読むので、設計の順の 5 から、MSVC で測る群 3 の直後へ移した。
> - **場所**: どのタスクにも「場所:」の行を書いた。「Windows（MSVC）だけ」は Windows の PC でしか確かめられない。「Linux でも確かめられる」は `x86_64-unknown-linux-gnu` でも同じ確かめができる（道具は PowerShell 7 で動かす。クラウドの Linux のセッションでは、環境の準備で `pwsh` を入れる）。「GitHub Actions」はブランチの push が要る。
> - **止まる所**: 1.1（上流の差が設計の骨組みを変える）・3.1 と 3.2（M1 か M2 が直せない）・7.3 と 7.6（2 体のパペットが混ざる）・2.1 と 8.1（承認していないライセンス）。止まったら後のタスクへ進まず、開発者へ報告する。
> - **ライセンスの承認**: 開発者が 2026-12-23 に承認したのは `BSD-2-Clause` と `BSL-1.0` の 2 つである（要件 17.5）。2026-12-31 に `HPND-sell-variant` を `nicxlive-sys` に限って足した。依存を足すタスク（2.1。`deny.toml` と `about.toml` の許可の一覧もここで直す）と、`about.toml` の `clarify` と `THIRD-PARTY-NOTICES.md` を直すタスク（8.1）は、この承認の範囲で進める。ほかのライセンスで検査が止まったら、一覧を広げずに開発者へ示す（要件 17.9）。
> - **記録**: 測った値・止めた理由・上流の差・確かめ方は、この文書の末尾の「Implementation Notes」に足す。
> - **しないこと**: crates.io へ版を出さない（要件 16.8）。上流のソースを書き換えない。全体テスト（`tools/test-all.ps1 -Format -License`）は `/kiro-complete` の 1 回だけで、タスクでは触ったクレートのテストと、名指した検査を回す。
> - **数の読み方**: ソースの本数・フォルダの数・モデルの数は `b406be4` の値である。1.1 で固定したコミットが進んでいれば、実物の数に読み替える。

- [x] 1. 上流を固定し、書き換えずに同梱する
- [x] 1.1 上流の最新のコミットを確かめ、固定するコミットを決める
  - 上流（`nijigenerate/nicxlive`）の `main` の先頭を確かめ、設計が読んだ `b406be4`（2026-12-19。番号は `design.md` の Overview に在る）から進んでいるかを見る
  - 進んでいれば、差を 5 つの見方で確かめる: ビルドするソース（`CMakeLists.txt` と `cmake/*.cmake` の `.cpp`）・依存（Boost の版と `find_package` の行）・C API（`core/unity_native.hpp`）・shim が頼る上流の名前（設計の表）・`njgLoadPuppet` の本体
  - 差が設計の骨組みを変えるとき（Boost のヘッダー・stb_image・zlib のほかのライブラリが要る、shim が頼る名前が無くなった、など）は、固定せずに差を開発者へ報告して止まる
  - 固定するコミットの番号と日付、差の確かめの結果（進んでいなければ「差なし」）が Implementation Notes に在る
  - 場所: Linux でも確かめられる（ネットを使う）
  - _Dispatch: standard — 差が在れば上流のコードを読んで設計と突き合わせる_
  - _Requirements: 2.1, 2.12, 2.13_

- [x] 1.2 同梱の照合の道具を作る
  - `tools/nicxlive-vendor.ps1` に 3 つの形を作る。`-Check`（既定・ネットを使わない）は、同梱の実物と 2 つの照合の表を比べ、違うファイル・表に無いファイル・欠けたファイル・100 字を超える相対パス・README と `PIN.toml` の食い違いを名前つきで示し、1 つでもあれば終了コード 1 で終わる
  - `-Verify` は、`PIN.toml` のコミットの上流と Boost の書庫を `target/nicxlive-vendor/` へ取り寄せ、書庫の SHA-256 を確かめてから、2 つの表が上流の実物と同じかを示す。追跡されたファイルは書き換えない
  - `-Update -Commit <番号>` は、上流のソース・Boost のヘッダー・2 つの表・`PIN.toml` を入れ替える。同じ引数なら同じ結果になる
  - Boost の範囲は設計の決め方（nicxlive が読む 4 つのヘッダーから、`#include` の行と文字列の中のパスを条件によらず全部たどる）で求め、改行が LF の tar の書庫（`boost-1.90.0-b2-nodocs.tar.xz`・SHA-256 は設計の Technology Stack）から取る
  - Windows と Linux の PowerShell 7 の両方で動く。端末へ出す文は ASCII だけにし、`tools/encoding-check.ps1` が緑になる
  - `target/` の下に作った見本で、1 字変えたファイルを `-Check` が名前つきで赤にし、変えていない見本を緑にする（較正）
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 新しい道具の 3 つの形と較正を、設計の契約から組む_
  - _Requirements: 2.8, 2.9_

- [x] 1.3 `nicxlive-sys` の入れ物を作り、上流のソースと Boost を同梱する
  - `crates/nicxlive-sys/` に manifest を置く（ワークスペースの版・`license`（8.1 で 6 つに直した）・`description`・`repository`・`publish = true`・包みに入れるファイルの `include`・docs.rs の的の指定）。`include` にテスト用のモデルは入れない
  - 空の `src/lib.rs`・`LICENSE-MIT`・固定したコミットと Boost の版だけを書いた README の下書きを置く（本文は 9.1 で書く）
  - `vendor/.gitattributes`（`* -text`）を先に置き、道具の `-Update -Commit <1.1 で決めた番号>` で、上流の `CMakeLists.txt`・`cmake/`・`core/`・`fmt/`・`utils/`・`LICENSE` と、Boost の `LICENSE_1_0.txt`・26 フォルダ・直下の 24 ファイル、2 つの照合の表、`PIN.toml` を作る。同梱したファイルは 1 字も書き換えない
  - `tools/nicxlive-vendor.ps1 -Check` と `-Verify` が緑になり、`cargo metadata` が `nicxlive-sys` をワークスペースの一員として返す
  - `cargo test -p log-capture-kit` が緑のまま（同梱の木がワークスペースの見張りに掛からない）
  - 場所: Linux でも確かめられる（ネットを使う）
  - _Dispatch: mechanical — 道具の出力と設計の一覧どおりに置く_
  - _Requirements: 1.1, 1.5, 1.6, 2.1, 2.3, 2.4, 2.7_

- [x] 2. `cargo build` で C++ をビルドし、最小の shim と CI の最初の形を作る
- [x] 2.1 ビルドするソースの一覧と、コンパイルとリンクの届け出を作る
  - 依存を足す: `libz-sys`（機能 `static` だけ・既定の機能なし）と、ビルド用の `cc`（機能 `parallel`）。`Cargo.lock` に `libz-sys` と `jobserver` が加わる。manifest に `links = "nicxlive"` を書く
  - `deny.toml` の `allow` と `about.toml` の `accepted` に `BSD-2-Clause` と `BSL-1.0` を足す（2026-12-23 に開発者が承認・要件 17.5。`pr-check.yml` が下書きの PR でもライセンスを検査するので、依存と一緒に足す）
  - `cargo deny check licenses` が緑になり、`cargo about generate --workspace` が `target` の下への出力で通る。ほかのライセンスで止まったら、一覧を広げずにライセンスの名と持ち主を開発者へ示して止まる
  - ビルドの一覧を 3 つ作る: ビルドする 68 本・浮動小数点の指定を付ける 18 本・shim が取り込む 1 本（`core/unity_native.cpp`）
  - `build.rs` は、18 本を浮動小数点の指定つきで中間のファイルまでコンパイルし、残りのソースと shim を合わせて静的ライブラリ `nicxlive` を 1 つ作る。指定は C++20・`NDEBUG`・MSVC の `/utf-8` と `/bigobj`。AVX2 向けの指定はどの的でも付けない。出力は `OUT_DIR` だけに置き、ネットへ出ない。zlib のヘッダーは `libz-sys` が渡す置き場から読む
  - この段の shim は、`core/unity_native.cpp` を取り込み、`nicx_shim_abi_version` だけを出す翻訳単位にする（中身は 2.3 と群 5 で足す）
  - `source_list_test` が 3 つを確かめる: 一覧の合計が上流の `CMakeLists.txt` と `cmake/*.cmake` の `.cpp` と同じ・浮動小数点の 18 本が上流の指定と `core/imagefmt/` と同じ・同梱の木の `.cpp` が全部どれかの一覧に在る
  - Linux で `cargo test -p nicxlive-sys --test source_list_test` が緑になり、ビルドの後も `git status` に `target` の外の新しいファイルが出ない
  - 場所: Linux でも確かめられる（MSVC の 3 つの的は 3.1 で測る）
  - _Dispatch: standard, effort high — リポジトリで初めての C++ のビルドを、設計の指定から組む_
  - _Requirements: 1.4, 2.5, 2.11, 3.1, 3.4, 3.6, 3.7, 3.9, 4.2, 17.5, 17.9_

- [x] 2.2 ビルドの周りの決まり（最適化・作り直し・docs.rs・足りない道具の文・指定の記録）を足す
  - cargo の最適化が 0 のときは C++ を 2 でビルドし、1 以上・`s`・`z` はそのまま使う。デバッグ情報は付けない。CRT は `cc` の既定（`crt-static` を見て選ぶ・デバッグ用の CRT を選ばない）に任せる
  - 作り直しの条件を `build.rs`・`build/`・`shim/`・`vendor/` と `DOCS_RS` に限る
  - `PIN.toml` のコミットの番号と Boost の版を、クレートの定数（`NICXLIVE_COMMIT`・`BOOST_VERSION`）として出す
  - `DOCS_RS` が在るときは、定数だけを出して終わる（C++ をビルドせず、リンクも届け出ない）
  - コンパイラが見つからないときは、「nicxlive-sys needs a C++20 compiler」と、的ごとの道具の名前（MSVC の的は Visual Studio 2022 以降の C++ のビルドの道具・ARM64 は部品 `VC.Tools.ARM64`、Linux は g++ 11 以降）を足して失敗させる
  - 2 つのビルドのコンパイラの指定を、`nicxlive-sys: flags:` で始まる行で出す（CI の AVX2 の検査が読む）
  - 2 回目の `cargo build -p nicxlive-sys` が C++ を作り直さない。`DOCS_RS=1 cargo doc -p nicxlive-sys` が C++ をビルドせずに通る。ビルドの出力のファイルに指定の行が在り、`arch:AVX2` も `mavx2` も含まない。在りえないコンパイラを指した回が、上の文を出して失敗する
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 設計が挙げた決まりを build.rs の分かれ道に足す_
  - _Requirements: 2.2, 3.2, 3.3, 3.5, 3.7, 3.8, 18.7_

- [x] 2.3 最小の shim（ヘッダーの構造体・配置を返す関数・コンパイル時の照合）を作る
  - shim のヘッダーを、設計の下書き（Supporting References）のとおりに作る。読むのは `<stddef.h>` と `<stdint.h>` だけで、構造体の欄は幅の決まった整数・`float`・その配列だけにする。結果の値・命令の種類・印の定数、不透明なハンドル、呼び返しの型、`NICX_SHIM_ABI_VERSION` を持つ
  - 構造体 1 つの大きさ・整列・欄ごとの位置を返す関数（`nicx_layout`）を出す
  - 9 つの構造体の大きさと欄ごとの位置を、shim のソースの `static_assert` で照合する。数は的に依らない 1 組にする（大きさは設計の Physical Data Model の表）
  - shim の翻訳単位が `core/unity_native.cpp` を取り込んだまま、shim が頼る上流の名前（設計の表）を参照してコンパイルできる（M2 を測るため）
  - リンクを確かめる `layout_test` の最初の形を置く: テストの中の宣言で `nicx_shim_abi_version` と `nicx_layout` を呼び、9 つの構造体の大きさが設計の表と同じことを見る（5.1 で生の束縛の宣言に置き換える）
  - ヘッダーが C のコンパイラ（`-x c -std=c11`）で読め、Linux で `cargo test -p nicxlive-sys` が緑になる
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 設計の下書きのヘッダーを実物にし、照合の数を起こす_
  - _Requirements: 5.1, 5.2, 5.7, 5.9_

- [x] 2.4 的のビルドの CI の最初の形を作る
  - `.github/workflows/nicxlive-targets.yml` を作る。きっかけは、設計の 7 つの `paths` に当たる `pull_request` と、手での起動（`workflow_dispatch`）。権限は `contents: read` だけで、秘密の値を読まず、crates.io へ何も出さない
  - ジョブは設計の表の 7 つ: `windows-2025` で 3 つの MSVC の的 × 動的な CRT と静的な CRT、`ubuntu-24.04` で Linux。Rust の版は `release.yml` の `RUST_TOOLCHAIN` と同じ値に固定する
  - x64 と i686 のジョブはビルドしてテストを実行する。ARM64 のジョブは、テストの実行ファイルのリンク（`cargo test --no-run`）までを確かめる
  - `arm64-md` に AVX2 の検査を置く: ビルドの出力の `nicxlive-sys: flags:` の行を `build/` の下から探し（場所と名前は cargo の版で変わるので決め打ちにしない）、行が無ければ赤、`arch:AVX2` か `mavx2` を含めば赤にする
  - 静的な CRT の 3 つのジョブに取り込み表の検査を置く: テストの実行ファイルを `dumpbin /dependents` で読み、`tools/package.ps1` の拒否表と同じ名前（VC++ の実行時の DLL）が在れば赤にする
  - Linux のジョブは、同梱の照合 → ビルド → テスト → `DOCS_RS=1 cargo doc` を回す
  - この時点のビルドとテストは `-p nicxlive-sys` だけを相手にする。モデルの取り寄せと束縛の検査の段は 5.7 で、`-p nicxlive` は 6.1 で足す
  - 書き方は `pr-check.yml` に揃える: 外部の action をコミットの番号で固定し、ジョブに `timeout-minutes` を付け、同じ PR の古い走りを `concurrency` で取りやめる
  - ジョブの名前が的と CRT を、段の名前が失敗した段を示す。`run:` の本文は ASCII だけで、`tools/encoding-check.ps1` が緑になる
  - 場所: 定義は Linux でも書ける。走らせて確かめるのは 3.2
  - _Dispatch: standard — 新しい workflow を、設計のジョブの表から組む_
  - _Requirements: 3.10, 15.1, 15.2, 15.3, 15.4, 15.5, 15.6, 15.7, 15.8, 15.10, 15.11_

- [x] 3. MSVC でしか測れない値を先に測る（通るまで群 4 から後へ進まない）
- [x] 3.1 開発者の PC で、3 つの MSVC の的と 2 つの CRT のビルドとリンクを測る
  - 机の前提を確かめる: Visual Studio の C++ のビルドの道具（ARM64 は部品 `VC.Tools.ARM64`）と、rustup の 3 つの的。無ければ、足りない物の名前を開発者へ示して入れてもらう
  - x64 の机から、`x86_64-pc-windows-msvc`・`i686-pc-windows-msvc`・`aarch64-pc-windows-msvc` × 動的な CRT・静的な CRT（`RUSTFLAGS=-C target-feature=+crt-static`）の 6 通りで、`nicxlive-sys` のビルドとテストの実行ファイルのリンクを通す。x64 と i686 はテストも実行する
  - 設計の表「MSVC で測る値」の M1〜M7 と M10 を測る: 68 本と shim のコンパイルとリンク（M1）・`unity_native.cpp` を取り込んだ翻訳単位（M2）・Boost のヘッダーが同梱の範囲に収まるか（M3）・構造体の配置の `static_assert`（M4）・x64 のビルドの時間（M5）・静的な CRT の実行ファイルが VC++ の実行時の DLL を読まないか（M6）・リンクに要るライブラリ（M7）・警告 D9025 など（M10）
  - 外れた値は、表の「外れたときに直す所」のとおりに `build.rs`・同梱の範囲・shim の書き方で直す。上流のソースは変えない
  - **M1 か M2 を直せないときは、ここで止める。** 的・誤りの文・試した直し方（M2 は、shim の作りを S3 に替える話になること）を開発者へ報告し、後のタスクへ進まない。前提の道具を C++ のコンパイラだけにしたままではビルドできない的が在るときも、同じく止めて報告する
  - 6 通りがビルドとリンクを通り、M1〜M7 と M10 の測った値（仮の答えと合ったか・直した所）が Implementation Notes に在る
  - 場所: Windows（MSVC）だけ
  - _Dispatch: judgment — MSVC で初めて動かし、外れた値を build.rs・shim・同梱のどこで直すか、止めるかを決める_
  - _Requirements: 3.1, 3.5, 3.10, 3.11, 4.1, 4.2, 4.3, 4.4, 4.5_

- [x] 3.2 下書きの PR を開き、Linux と CI の機械の値を測る
  - ワークツリーのブランチを push し、下書きの PR を 1 つ開く（`workflow.md` が認める、CI のための push である。この PR は完了まで使い回す）
  - 的のビルドの CI の 7 つのジョブを走らせ、緑にする（`windows-2025` の道具での 6 通りと、`ubuntu-24.04` の Linux）
  - M9 を見る: 緑になった `windows-2025` のジョブと、直近の `crates-io.yml`（`windows-latest`）の走りの記録の `Image:` が同じかを比べる。違っていたら、8.2 で公開の段の名札を `windows-2025` に替える。臨時のジョブは足さない
  - 同じ PR で走る `pr-check.yml` も見る。赤なら、この spec の変更が原因かを確かめて直す
  - 赤のジョブは 3.1 と同じ決まりで直す。M1 か M2 に当たる赤を直せないときは、ここで止めて報告する
  - 7 つのジョブが緑で終わった回の URL と、M9 の結果が Implementation Notes に在る
  - 場所: GitHub Actions（ブランチの push が要る）
  - _Dispatch: standard — CI の結果を読み、設計の表の直し方を当てる_
  - _Requirements: 4.3, 4.5, 4.7, 15.5, 15.6, 15.11, 16.7_

- [x] 4. テスト用のモデルの置き場と取り寄せを作る
- [x] 4.1 モデルの置き場（一覧・出どころの文書・`empty08.inx`）を作る
  - `vendors/puppet_models/` に、`.gitattributes`（`* -text`）・`empty08.inx`（702 バイト・git に置く唯一のモデル）・取り寄せる 4 つのモデルの一覧（名前・バイト数・SHA-256・コミットを固定した https の URL）・出どころの文書を置く。値は設計の ModelShelf の表を使う
  - 出どころの文書は、5 つのモデルごとに出どころ・ライセンス・クレジットを書く 1 つの文書にする。Aka と Midori に CC BY 4.0 のクレジット（Design & Rigging: seagetch）を書く。`ada-static.inx` はテストだけに使い、2 クレートの包みにも areka の配布物にも入れないと書く
  - 5 つの出どころ（URL と SHA-256）とライセンスを、置く時点でもう 1 度確かめる。確かめられないモデルが在れば、一覧にも置き場にも入れずに開発者へ報告する
  - `empty08.inx` の SHA-256 が設計の表と同じで、一覧に 4 行が在り、文書が 5 つのモデルを挙げている
  - 場所: Linux でも確かめられる（ネットを使う）
  - _Dispatch: mechanical — 設計の表の値をそのまま置く_
  - _Requirements: 14.8, 14.9, 14.10, 14.14, 14.15_

- [x] 4.2 モデルの取り寄せの道具を作る
  - `tools/puppet-model-fetch.ps1` が一覧を読み、`target/puppet-models/<名前>` へ取り寄せる。https の URL だけを許す
  - 置き場の物の SHA-256 が一覧と同じなら取り寄せない。取り寄せた物は SHA-256 が合ったときだけ置く。途中のファイルは成功したとき以外は消す。何度回しても同じ結果になる
  - 行ごとに `present`・`fetched`・`FAILED` を出し、1 つでも失敗すれば終了コード 1 で終わる
  - `-SelfTest` は、ネットを使わずに偽の一覧で 4 つの分かれ道（在る・取り寄せた・SHA-256 が違う・URL が https でない）を確かめる。作業の物は `target/puppet-model-fetch-selftest/` の下に置く
  - Windows と Linux の PowerShell 7 の両方で動く。端末へ出す文は ASCII だけにし、`tools/encoding-check.ps1` が緑になる
  - `-SelfTest` が緑になる。実の取り寄せの 1 回目が 4 行とも `fetched`、2 回目が 4 行とも `present` を出す
  - 場所: Linux でも確かめられる（実の取り寄せはネットを使う）
  - _Dispatch: standard — 新しい道具を設計の契約から組む_
  - _Requirements: 14.10, 14.12_

- [x] 5. shim の全部と生の束縛を作る
- [x] 5.1 束縛を作り直す道具と生の束縛、ヘッダーの指紋の照合を作る
  - 束縛を作り直す机に `bindgen-cli` 0.73.2 と libclang を入れる。道具は版を確かめ、無ければ入れ方の 1 行を出して失敗する
  - `tools/nicxlive-bindings.ps1` が、shim のヘッダーから生の束縛（`src/raw.rs`）を、設計の RawBindings の指定（的を `x86_64-pc-windows-msvc` に固定した C11 の読み）で作る。先頭にヘッダーの指紋（FNV-1a 64 ビット）の定数を書き、1,000 行を超えたら失敗する。`-Check` は作り直して今の束縛と比べる
  - `nicxlive-sys` は束縛を `raw` の名前のモジュールで公開し、ヘッダーの指紋をコンパイルの時点で計算して、束縛の定数と違えばコンパイルを失敗させる。`build.rs` は bindgen を呼ばず、依存にも bindgen を足さない
  - `layout_test` を、束縛の構造体と shim の返す値（大きさ・整列・欄ごとの位置）を全部の構造体と欄で比べる形に書き直す
  - ヘッダーを 1 字変えて束縛を作り直さない状態が、コンパイルの失敗になる（確かめたら戻す）。`-Check` と `layout_test` が緑になり、`cargo test -p log-capture-kit` が緑のまま
  - これより後の shim のタスクは、ヘッダーを直すたびにこの道具で束縛を作り直す
  - 場所: Linux でも確かめられる（libclang が要る）
  - _Dispatch: standard — 新しい道具と、コンパイル時の指紋の照合を組む_
  - _Requirements: 5.8, 5.14, 5.15, 5.16_

- [x] 5.2 shim の土台（結果の値・例外の受け止め・ハンドルの表・実行時・ログの呼び返し）を作る
  - どの関数も、成功・引数の誤り・失敗・例外の 4 つの結果の値を返す。本体を `try` で包み、`std::exception` とそれ以外の型の例外を受け止めて、文をスレッドごとの「最後の誤りの文」に入れる
  - 最後の誤りの文を呼び手のバッファへ写す口を出す。バッファが短いときは外へ書かず、要る長さを返す
  - ハンドルは shim が持つ表に載っている物だけを受ける。NULL と表に無い値は引数の誤りを返し、プロセスを落とさない
  - 実行時の初期化（上流の初期化の後で時計を 1 回入れ直す）と終了、ログの呼び返しの設定（NULL で外す）を出す
  - `smoke_test` の最初の部分が Linux で緑になる: 初期化と終了が成功を返し、NULL と shim が渡していないハンドルが引数の誤りを返し、短いバッファに要る長さが返ってバッファの外が書き換わらない
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 設計の決まりを shim の共通の部品として組む_
  - _Requirements: 5.4, 5.5, 5.6, 5.13, 12.5_

- [x] 5.3 Renderer の口と、テクスチャの呼び返しの中継を出す
  - Renderer の生成（viewport の大きさ・利用者のデータ・作成と更新と解放の呼び返し）と破棄を出す。破棄は、残った Puppet を先に後始末する
  - 呼び返しは shim の中継を通し、テクスチャの説明を shim の構造体へ写して渡す。上流の構造体は外へ出さない
  - 描き先の情報（3 つのハンドルと viewport）と、上流が数えたテクスチャの統計を出す
  - Renderer ごとの控え（上流のハンドル・ホストの呼び返し・viewport・Puppet・命令とインデックスの配列）を持つ
  - `smoke_test` で、Renderer の生成と破棄・描き先の情報・統計が成功を返し、破棄した後のハンドルが引数の誤りを返す
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 上流の口を shim の構造体へ写す_
  - _Requirements: 5.2, 5.3, 5.13_

- [x] 5.4 パペットの読み込み（ファイルとメモリ）と後始末を出す
  - ファイルからの読み込みは上流の道のまま出す。メモリからの読み込みは、先頭のマジックが合わなければ失敗を返し、合えば上流のメモリの読み込みの後で、`njgLoadPuppet` の後半と同じ手順を同じ順で行う
  - 読み込みの中の例外は、上流と同じく失敗として返す。`std::exception` でない型の例外も受け止める
  - 1 つの Renderer に読める Puppet は 1 つで、2 つ目は引数の誤りを返す。Puppet の後始末を出し、後始末した Renderer にもう 1 度読める
  - `smoke_test` で、`empty08.inx` がファイルからもメモリからも読め、でたらめな 12 バイトが失敗と誤りの文を返し、2 つ目の読み込みが引数の誤りを返し、後始末の後の読み直しが成功する
  - 場所: Linux でも確かめられる
  - _Dispatch: standard, effort high — 上流の読み込みの後半を、ファイルの中の名前を使って同じ順で写す_
  - _Requirements: 5.4, 5.6, 5.13_

- [x] 5.5 パラメータとパーツの口、拡大率と平行移動を出す
  - パラメータの数と、添え字ごとの情報（UUID・軸の数・最小・最大・既定）を出す。名前は呼び手のバッファへ写し、長さを返す。バッファが短いときは外へ書かず、要る長さを返す
  - 添え字での読み出し（今の値と `latestInternal`）と、軸の指定つきの更新を出す。指した軸だけを書き、1 軸のパラメータに Y を指すと引数の誤りを返す
  - パーツの数と、添え字ごとの番号（上流のノードの UUID）と名前を、木をたどる順で出す。同じ名前のパーツも別々の行で出す
  - パペットの拡大率と平行移動を出す
  - `smoke_test` に、取り寄せた `Arch Chan Model.inp` を読む場合を足す（`empty08.inx` にはパラメータもパーツも無いため。モデルが無ければ、取り寄せのコマンドを示して失敗する）: パラメータが 19 件・短いバッファに要る長さが返って外が書き換わらない・X だけの更新で Y が変わらない・パーツの番号が全部 0 でなく互いに違う・範囲の外の添え字が引数の誤りを返す
  - 場所: Linux でも確かめられる
  - _Depends: 4.2_
  - _Dispatch: standard — 上流のパラメータとノードの読み書きを shim の口へ写す_
  - _Requirements: 5.10, 5.11, 5.13, 7.5, 7.11, 10.2, 10.6_

- [x] 5.6 フレームの口（開始・Tick・取り出し・読み取り・Flush）と命令の写しを出す
  - フレームの開始・Tick・命令の取り出し・Flush を出す。Tick と取り出しは、上流を呼ぶ前に、その Renderer の描き先と viewport を入れ直す
  - 取り出しは、上流の命令を shim の命令の構造体へ写して Renderer ごとの配列に持つ。インデックスは 1 フレームぶんを 1 本の配列へ写し、命令は位置と数で指す。配列は容量を保つ
  - 命令ごとのパーツの番号を、上流の描画の列の同じ添え字のノードから読む。上流のソースは変えない。ブレンドの種類は上流の整数のまま渡す
  - 直前の取り出しの結果（命令の列・インデックスの列・3 本の共有バッファ）を指すポインタと数を返す読み取りの口を出す
  - shim は呼ぶ順を強制しない
  - `smoke_test` で、`empty08.inx` の 1 フレームが成功と 0 件の命令を返し、`Arch Chan Model.inp` の 1 フレーム目の命令の数が 49 件で、DrawPart の番号が全部パーツの一覧に在る
  - 場所: Linux でも確かめられる
  - _Dispatch: standard, effort high — 上流の命令を shim の構造体へ写し、Renderer ごとに大域の値を入れ直す_
  - _Requirements: 5.3, 5.12, 5.13, 10.1, 10.7_

- [x] 5.7 CI に取り寄せと束縛の検査を足し、`nicxlive-sys` のテストを 4 つの的で通す
  - テストを実行する 5 つのジョブ（x64 と i686 の 2 つの CRT・Linux）の先頭に、モデルの取り寄せの段を足す。全体テストと同じコマンドを使い、取り寄せた物は `actions/cache`（鍵は一覧の SHA-256）で持つ
  - Linux のジョブに、束縛の検査（`tools/nicxlive-bindings.ps1 -Check`）の段を足す。ジョブの中で、道具が固定した版の `bindgen-cli` と libclang を入れる
  - Windows の PC で、x64 と i686 の `cargo test -p nicxlive-sys`（`layout_test`・`source_list_test`・`smoke_test`）を緑にする。実の MSVC でも構造体の配置が同じ（M4）ことが、ここで確かまる
  - ブランチを push し、下書きの PR の 7 つのジョブを緑にする。ARM64 はリンクまで、ほかの的はテストの実行までが通る
  - 緑で終わった回の URL が Implementation Notes に在る
  - 場所: Windows（MSVC）だけ。CI は GitHub Actions（ブランチの push が要る）
  - _Dispatch: standard — CI の段を足し、赤を設計の決まりで直す_
  - _Requirements: 4.1, 4.7, 5.8, 5.14, 14.12, 15.2, 15.3_

- [x] 6. 安全な API（`nicxlive`）を作る
- [x] 6.1 `nicxlive` の入れ物を作り、依存の向きをテストで固める
  - `crates/nicxlive/` に manifest（ワークスペースの版・`license = "MIT"`・`description`・`repository`・`publish = true`・`include`・docs.rs の的の指定）、`LICENSE-MIT`、README の下書きを置く。依存は `nicxlive-sys`・`thiserror`・`tracing` だけで、テスト用の依存は crates.io のクレートだけにする
  - 根の `Cargo.toml` の `[workspace.dependencies]` に `nicxlive-sys`（版と path。`dola` と同じ形）を足す。`Cargo.lock` に 2 クレートが加わる
  - テストの入口（`tests/puppet.rs`）を作り、`manifest_test` が、2 クレートの manifest に `nicxlive-sys` のほかの path の依存が無いことを確かめる
  - 根の `Cargo.toml` に `[patch]` が無く、areka のほかのクレートの依存に 2 クレートが無い（`cargo tree -i nicxlive-sys` に出るのが `nicxlive` だけ）
  - 的のビルドの CI のビルドとテストの相手に `-p nicxlive` を足す
  - Linux で `cargo test -p nicxlive --test puppet` の `manifest_test` と、`cargo check --workspace --all-targets` が緑になる
  - 場所: Linux でも確かめられる
  - _Dispatch: mechanical — `dola` の manifest の形と、設計が値を決めたテストを置く_
  - _Requirements: 1.1, 1.2, 1.3, 1.5, 1.6, 1.7, 1.8_

- [x] 6.2 誤りの型とログの中継（ErrorLog）を作る
  - 誤りの型を設計の 10 種類で作り、引数の誤り・nicxlive の失敗・C++ の例外・ホストの失敗・呼ぶ順の誤り・表に無い名前を型で区別できるようにする
  - shim の結果の値を誤りへ写す。失敗と例外のときは、最後の誤りの文を取って誤りに入れ、同じ文を出所 `nicxlive::native` の `tracing` へ流す（失敗は `warn!`、例外は `error!`）
  - ログの呼び返しの中継を作る。文は UTF-8 として読めないバイトを置き換え文字にして読み、`debug!` で流す。中継の本体から panic を外へ出さない
  - 単体テストで、結果の値の 4 つが決めた誤りの種類になり、UTF-8 でないバイトを含む文が置き換え文字つきで読める。受け手を差して `tracing` へ届くことを見るテストは 8.4 で書く（ワークスペースの見張りの例外と一緒に入れるため）
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 設計の誤りの型と中継を起こす_
  - _Requirements: 12.1, 12.2, 12.3, 12.4, 12.5, 12.6, 12.7_

- [x] 6.3 実行時の持ち主と呼び直しの見張り（RuntimeGate）を作る
  - プロセスに 1 つの持ち主（スレッドの番号と、生きている Renderer の数）を、短い区間だけ取る錠の中に持つ。持ち主が居ないときに最初の Renderer を作るスレッドが持ち主になり、実行時を初期化してログの呼び返しを設定する
  - 持ち主でないスレッドからの生成は `OtherThread` で断る。最後の Renderer の後始末が済むと、ログの呼び返しを外して実行時を終え、持ち主を空にする
  - スレッドごとの印（何もしていない・呼び出しの中・命令の窓の中）を持つ。nicxlive を呼ぶ入口は、印が「何もしていない」でなければ nicxlive を呼ばずに `Reentrant` を返す
  - 印が「何もしていない」でないときに手放された値の後始末を、スレッドごとの後回しの列に入れ、印が戻る所で実行する
  - 単体テストで、印が立っている間の入口が `Reentrant` を返し、後回しの列が印の戻りで空になり、別のスレッドからの生成が `OtherThread` になり、持ち主が空になった後は別のスレッドが持ち主になれる。実行時を取り合うテストは、共通の錠で直列に回す
  - 場所: Linux でも確かめられる
  - _Dispatch: standard, effort high — スレッドの持ち主・呼び直しの印・後回しの後始末を、設計の状態の図から組む_
  - _Requirements: 6.1, 6.7, 6.8, 8.7, 11.7_

- [x] 6.4 テクスチャのホストと中継（HostBridge）を作る
  - 利用者が実装するホストの口（作成・更新・解放）と、テクスチャの説明・ハンドル（0 を持たない型）・統計の型を作る
  - Renderer ごとの中継を、番地が変わらない箱に入れて shim へ渡す。中継は、幅・高さ・チャネルの数・ミップの段数・format の値・描き先とステンシルの印をホストへ渡し、ホストが返したハンドルを返す。更新はハンドル・画素のバイト列・幅・高さ・チャネルの数を、解放はハンドルを渡す
  - 中継の本体で panic を受け止め、中身を控える。作成でホストが誤りを返したら最初の誤りを控えて 0 を返す。失敗か panic を控えた後の作成と更新はホストを呼ばず、解放はホストへ届ける
  - 統計は自分で数える: 作成はホストが成功を返した回数、解放はホストへ届けた回数、今在る数はその差
  - 単体テストで、中継を直に呼んで、説明の欄がホストへ届き、誤りと panic が控えられて 0 が返り、控えた後の作成がホストを呼ばず、解放が届いて統計が合う
  - 場所: Linux でも確かめられる
  - _Dispatch: standard, effort high — C++ から呼ばれる中継で、panic と失敗を持ち帰る_
  - _Requirements: 11.1, 11.2, 11.3, 11.4, 11.6, 11.9_

- [x] 6.5 Renderer の寿命（生成・後始末・`close`・描き先の情報）を作る
  - 生成は、viewport の幅と高さが 1 以上であることを確かめ（違えば引数の誤りを返して作らない）、RuntimeGate で持ち主を確かめ、HostBridge を作って shim の Renderer を作る
  - Renderer とその読み口を、別のスレッドへ動かせない型にする。動かすコードがコンパイルできないことを、文書の中の `compile_fail` のテストで確かめる
  - 手放すときと `close` は、Puppet の後始末 → Renderer の破棄 → 持ち主の数を減らす、の順で行う。`close` はホストと最後のテクスチャの統計を返す。後始末の中の shim の失敗は `error!` で流して続ける
  - 描き先の情報（3 つのハンドルと viewport。0 のハンドルは「無い」）・テクスチャの統計・ホストの借用を出す。Renderer どうしは、ホスト・命令の配列・状態を別々に持つ
  - テストの共通の部品（モデルの置き場の引き方・直列の錠・数えるホスト）を作る。一時のファイルは `CARGO_TARGET_TMPDIR` の下だけに作る。モデルが無いかバイト数が一覧と違うときは、取り寄せのコマンドを示して失敗させる（黙って飛ばさない）
  - `lifecycle_test` の最初の部分が緑になる: 生成と後始末・viewport の検査・2 つの Renderer を同時に持てること・別のスレッドからの生成の拒否・`close` がホストと統計を返すこと・後始末の後に作成と解放の数が同じこと
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 設計の Renderer の寿命を、Gate と HostBridge の上に組む_
  - _Requirements: 6.1, 6.6, 6.7, 6.8, 6.9, 6.10, 6.12, 6.13, 9.9, 11.9, 14.7, 14.11_

- [x] 6.6 パペットの読み込みと、パラメータの表・パーツの表を作る
  - ファイルからの読み込みは、Rust でファイルを読んでメモリからの読み込みへ渡す（拡張子は見ない・読めなければ入出力の誤り）。メモリからの読み込みは shim のメモリの読み込みを呼ぶ
  - Puppet の実体は Renderer の非公開の欄に置き、利用者には借用の読み口（読むだけ・書ける）を渡す。Puppet を持っている Renderer への 2 つ目の読み込みは、nicxlive を呼ばずに呼ぶ順の誤りを返す。後始末の口を出し、別のモデルを読み直せる
  - 読み込みの直後に、パラメータの表（名前・鍵・軸の数・最小・最大・既定を nicxlive が返した順で）とパーツの表（番号と名前を木をたどる順で）を作り、後始末まで変えない。名前から引く表は、同じ名前が 2 つ以上在れば先に出た方を指す
  - 表の列挙・名前から鍵を引く口（表に無い名前は、その名前を含む誤り）・番号からパーツの名前を引く口を出す。同じ名前が 2 つ在る表（手で組んだ見本）で、名前が先の方を指し、後の方も列挙と鍵で扱えることを単体テストで確かめる
  - `lifecycle_test` の残りが緑になる: バイト列からの読み込み・日本語のフォルダへ写した `empty08.inx` の読み込み・壊れたバイト列（先頭の 12 バイト・半分に切った Aka）が panic せずに誤りを返すこと・2 つ目の Puppet の拒否・読み直し。ホストの失敗の持ち帰りは 6.10 で足す
  - 場所: Linux でも確かめられる
  - _Depends: 4.2_
  - _Dispatch: standard — 読み込みと 2 つの表を、設計の借用の読み口の形で組む_
  - _Requirements: 6.2, 6.3, 6.4, 6.5, 6.11, 7.1, 7.2, 7.12, 10.2, 10.3, 10.4, 10.6_

- [x] 6.7 パラメータの更新と読み出し、拡大率と平行移動を作る
  - 鍵での更新（値 1 つ・値 2 つ・X だけ・Y だけ）と、名前での更新を出す。鍵での更新は名前の照合をしない。別の Puppet の鍵は引数の誤りにする
  - 値の検査: NaN と無限大は引数の誤りを返して nicxlive へ渡さない。1 軸のパラメータは値 1 つと X だけを、2 軸のパラメータは値 2 つと X・Y を受け、種類が合わなければ引数の誤りを返す。範囲の外の値は丸めずに渡す
  - 表に無い名前は、その名前を含む誤りを返し、どのパラメータも動かさない
  - 今の値の読み出しは、読むたびに nicxlive から取る（値を控えない）
  - 拡大率と平行移動の設定を出し、有限でない値を引数の誤りで断る。値は預かり、次の Tick の直前に shim へ渡す（Tick と取り出しの間に渡すと、そのフレームの命令の一部だけが変わる）
  - `param_test` の、Tick の要らない部分が緑になる: 表の順・名前と鍵での更新の読み返し・片方の軸だけの更新でもう片方が変わらないこと・表に無い名前・NaN と無限大・軸の数に合わない値・別の Puppet の鍵
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 設計の検査と更新の口を起こす_
  - _Requirements: 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9, 7.11, 7.12, 8.10_

- [x] 6.8 命令と共有バッファの読み口（Frame）を作る
  - 命令の列・インデックスの列・3 本の共有バッファを借用で持つ読み口を作る。読み取りは nicxlive を呼ばず、何も描かず、GPU の資源も作らない
  - 命令を 7 種類の列挙で区別し、受け取った順のまま返す。DrawPart・マスクの描画・DynamicComposite（開始と終了の両方）・ApplyMask（相手の種類と dodge）・BeginMask（ステンシルを使う印）の読み口を、設計の一覧の欄で出す
  - テクスチャのハンドルは 0 を「無い」にして返す。ブレンドの種類は整数のまま返す。DrawPart と、相手がパーツの ApplyMask にパーツの番号を付ける
  - 共有バッファを、単精度の浮動小数点数の列と頂点の数で返す。命令ごとに、頂点・UV・deform を頂点ごとの値で返す口と、位置と間隔を返す口を出す
  - 窓の外へ持ち出せる写しを作る口を出す。写しは同じ読み口を返し、別のスレッドへ送れる型にする
  - 単体テストで、手で組んだ命令と配列を読ませて、7 種類が順のまま返り、0 のハンドルが「無い」になり、頂点ごとの値が位置と間隔から自分で引いた値と同じで、写しの中身が借用と同じになる
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — shim の構造体から、設計の読み口の一覧を起こす_
  - _Requirements: 8.9, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 9.7, 9.10, 9.11, 10.1_

- [x] 6.9 フレームの進行と命令の窓を作る
  - フレームの開始・Tick・命令の窓を、設計の状態の図のとおりに進める。順を外した呼び出しは nicxlive を呼ばずに呼ぶ順の誤りを返す。フレームの開始はどの状態からでも受ける。Puppet の無い Renderer も同じ 3 段を踏める
  - フレームの開始は viewport の幅か高さが 1 より小さいとき、Tick は経過秒が負か有限でないときに、nicxlive を呼ばずに引数の誤りを返す
  - 命令の窓は、印を「命令の窓の中」にして命令を取り出し、利用者の関数に読み口とホストを借用で渡し、戻ったら Flush する。Flush は手放すときに働く見張りが呼び、利用者の関数が panic しても済ませてから panic を伝える。窓が閉じた直後に、後回しの後始末を実行する
  - 読み口を作るときに、命令ごとの位置と数が共有バッファとインデックスの配列に収まることと、インデックスの値がその命令の頂点の数より小さいことを確かめる。収まらない命令が在れば、利用者の関数を呼ばずに Flush して nicxlive の失敗を返す
  - Tick か取り出しの中の C++ の例外の後は、その Renderer を「後始末だけ受ける」状態にし、ほかの操作を誤りで断る
  - 借用を窓の外へ持ち出すコードがコンパイルできないことを、文書の中の `compile_fail` のテストで確かめる
  - `frame_test` が緑になる: 順を外した呼び出しの誤り・経過秒の検査・窓の中の panic の後で次のフレームが進むこと・窓の中から別の Renderer を呼ぶと `Reentrant`・窓の中で手放した Renderer が窓の後で後始末されること・写しの中身が借用と同じこと・拡大率と平行移動が次の Tick の行列に効き、Tick と命令の窓の間に設定してもそのフレームの行列が変わらないこと
  - `param_test` の残りが緑になる: 1 フレームに 2 回の更新で最後の値が効くこと・既定値から動かすと deform が変わること・ファイルからの読み込み（上流の道。生の束縛で直に呼ぶ）とメモリからの読み込みの結果が同じこと（`memory_load_matches_file_load`）
  - 場所: Linux でも確かめられる
  - _Dispatch: standard, effort high — 借用の寿命・panic をまたぐ Flush・状態の移りを、設計の図から組む_
  - _Requirements: 7.3, 7.10, 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.8, 8.9, 8.10, 12.8, 14.3_

- [x] 6.10 ホストの失敗・panic・呼び直しを Renderer の操作へつなぐ
  - shim の呼び出しから戻った所で、HostBridge の控えを見る。panic が在れば Renderer を「後始末だけ受ける」状態にして同じ panic を続け、失敗が在れば同じ状態にしてホストの失敗の誤りを返す。きっかけの操作は、パペットの読み込み・フレームの開始・命令の窓の 3 つ
  - パペットの後始末（`unload`）の中でホストが panic したときも、同じ状態にして同じ panic を続ける。shim の失敗も同時に起きたら panic を先にし、そのことをテストで固める
  - 読み込みの途中でホストが失敗したら、Puppet を後始末して、作らせたテクスチャを全部解放させる
  - 「後始末だけ受ける」状態では、手放すこと・`close`・統計とホストの読み出しのほかを誤りで断る
  - ホストの呼び返しの中から同じスレッドで安全な API を呼ぶと、nicxlive を呼ばずに `Reentrant` が返り、デッドロックしない
  - `host_test` が緑になる: DrawPart の albedo の枠がホストの返したハンドルであること・0 の枠が「無い」・作成の n 回目で失敗するホストでの誤りとその後の拒否・更新の失敗も同じ扱いになること・読み込みの途中の失敗で作成と解放の数が合うこと・呼び返しの中の panic の持ち帰り・呼び返しの中からの呼び直しの誤り・後始末の後に作成と解放の数が同じこと
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — HostBridge の控えを、Renderer の 3 つの操作の戻りへつなぐ_
  - _Requirements: 6.5, 6.9, 9.3, 11.5, 11.6, 11.7, 11.10, 14.4, 14.5_

- [x] 7. 実物のモデルで照合し、上流の動きを確かめる
- [x] 7.1 命令の中身とパーツの表を、実物のモデルで確かめる
  - `command_test`: 命令が 7 種類に分かれて上流が出した順のまま届く。DrawPart の欄（行列・色・不透明度・整数のままのブレンドの種類・テクスチャの 3 つの枠。albedo の枠がホストの返したハンドルであることも、実物のモデルで見る）、ApplyMask の相手の種類と dodge、BeginMask のステンシルの印、DynamicComposite の開始と終了の欄が読める
  - 頂点ごとの読み口の値が、共有バッファを位置と間隔から自分で引いた値と同じになる。共有バッファが 3 本とも、単精度の浮動小数点数の列と頂点の数で返る
  - 描き先の情報が 2 つのハンドルと viewport を返し、0 のハンドル（固定したコミットではブレンド）が「無い」になる
  - `part_test`: DrawPart と、相手がパーツの ApplyMask の番号が全部パーツの表に在り、番号から名前を引ける。同じ名前のパーツ（Arch-chan に 6 組）が別々の番号で載る。同じファイルを読み直すと同じ番号になり、番号が読み込みから後始末まで変わらない
  - テストの入口を分け合うので、群 7 のテストのタスクは並べて走らせない
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 設計が挙げた確かめを、実物のモデルの値で起こす_
  - _Requirements: 9.1, 9.2, 9.4, 9.5, 9.6, 9.7, 9.9, 9.10, 10.1, 10.2, 10.3, 10.4, 10.5, 10.6_

- [x] 7.2 5 つのモデルの数を照合する
  - 固定したコミットが `b406be4` から進んでいれば、先に 5 つのモデルの数を数え直す。要件 14 の表と違う値は差し替え、違いを Implementation Notes に書いて開発者へ報告する
  - `model_count_test` が、5 つのモデルを 1 つずつ読み、パラメータを既定値のまま経過秒 1/60 で 1 フレーム進めて、パラメータ・命令・DrawPart・頂点（共有バッファの頂点の数）・インデックス・マスクの区間・DynamicComposite の数を表と照合する。表の数は、固定したコミットで測った値として持つ
  - `empty08.inx` が誤りを返さず、0 件の命令を返す
  - Linux で `model_count_test` が 5 つとも緑になる
  - 場所: Linux でも確かめられる（MSVC での照合は 7.6）
  - _Dispatch: mechanical — 設計と要件が値を決めたテストを置く_
  - _Requirements: 14.1, 14.2, 14.6_

- [x] 7.3 2 つと 3 つの Renderer の照合を作る
  - `multi_renderer_test`: 2 つの Renderer（Aka と Midori・別々の viewport）を 1 つずつ順に 6 フレーム進め、どちらも、命令の数と、DrawPart ごとの頂点と deform の値が、1 体だけで進めたときと同じになる。照合は命令ごとの値で行う（共有バッファの頂点の数は合計になるため）
  - 片方の Puppet のパラメータを動かして両方を進めても、動かしていない方の deform が変わらない
  - 3 つの Renderer にそれぞれモデルを読んで順に進め、どの Renderer も 1 体だけのときと同じ数の命令を返す。フレームを交互に進めても同じになる
  - **2 体のどちらかが 1 体だけのときと違う値を返したら、先へ進まずに開発者へ報告する**（伺かは 2 体を同時に表示するので、パペットのシェルの一揃いが成り立たなくなる）
  - shim が Puppet ごとに時刻を持ち、Tick の直前に上流の時計をその Puppet の値へ合わせる（上流のソースは変えない）。どの Puppet も、並べた数によらず 1 体だけのときと同じ `currentTime()` と `deltaTime()` で進む
  - sine の自動の動きを持つように書き換えたモデルをほかの Puppet と並べても、deform が 1 体だけのときと同じになる（直す前の shim では赤になる）
  - Linux で `multi_renderer_test` が緑になる
  - 場所: Linux でも確かめられる（MSVC での照合は 7.6）
  - _Dispatch: standard — 1 体だけの基準と比べる照合を、命令ごとの値で組む_
  - _Requirements: 6.10, 13.4, 14.16, 14.17, 14.18_

- [x] 7.4 誤りの種類ごとのテストを作る
  - `error_test`: 誤りの種類ごとに 1 件ずつ起こし、型で区別できる（引数の誤り・nicxlive の失敗・ホストの失敗・呼ぶ順の誤り・表に無い名前・呼び直し・別のスレッド・後始末だけ受ける状態）
  - 壊れたバイト列の読み込みが、panic せずに誤りを返す。失敗しうる操作の結果がどれも `Result` で返る
  - Linux で `error_test` が緑になる
  - 場所: Linux でも確かめられる
  - _Dispatch: mechanical — 設計が種類と起こし方を決めたテストを置く_
  - _Requirements: 12.1, 12.2, 12.3_

- [x] 7.5 上流の動きの 7 項目を確かめ、確かめ方を記録する
  - `upstream_facts_test` に、設計の表「上流の動き」の右の列のテストを書く: 命令の窓の間はポインタが変わらない・`format` が `channels` と同じ値（1〜4）・ホストの失敗の後は Renderer が後始末だけ受ける・共有バッファが x の列と y の列の 2 本・範囲の外の値が丸められずに残る・`latestInternal` が Tick で変わる・2 つ目の Puppet が断られる
  - 物理が今の値を書き換えることと、実行時を作り直した後の最初のフレームが 1 回目と同じ値になることも確かめる
  - コードを読んで確かめる項目は、固定したコミットの行で読み直す（設計の行の番号は `b406be4` の物）
  - 7 項目ごとに、確かめ方（読んだファイルと行、または書いたテストの名前）を Implementation Notes に残す
  - 結果が安全な API の約束（命令の窓・誤りの扱い・Renderer の数）と合わなければ、安全な API を結果に合わせ、要件と食い違う点を開発者へ報告する
  - Linux で `upstream_facts_test` が緑になり、7 項目の答えと確かめ方が Implementation Notes に在る（クレートの文書へ書くのは 9.2）
  - 場所: Linux でも確かめられる
  - _Dispatch: standard — 上流のコードを読み、設計の答えをテストで確かめ直す_
  - _Requirements: 7.9, 7.11, 13.1, 13.2, 13.3_

- [x] 7.6 MSVC で数と 2 体・3 体を照合する（M8）
  - Windows の PC で、x64 の `cargo test -p nicxlive-sys -p nicxlive` を回す。5 つのモデルの数と、2 体・3 体の照合が Linux と同じになる（M8）
  - 数が違えば、テストの表を差し替えて開発者へ報告する。**2 体の照合が赤になったら、先へ進まずに開発者へ報告する**
  - ブランチを push し、下書きの PR の 7 つのジョブを緑にする（x64 と ARM64 は 2 つの CRT でテストの実行まで、x64 の機械から作る ARM64 はリンクまで、Linux はテストの実行まで）
  - 3 つの的の C++ のビルドの時間と、Midori の 1 フレーム（Tick と取り出し）の時間を測る
  - M8 の結果・測った時間・緑で終わった回の URL が Implementation Notes に在る
  - 場所: Windows（MSVC）だけ。CI は GitHub Actions（ブランチの push が要る）
  - _Dispatch: standard — MSVC の結果を Linux の値と比べ、違いを設計の決まりで扱う_
  - _Requirements: 4.1, 4.7, 13.4, 14.1, 14.6, 14.16, 14.17, 14.18, 15.2, 15.3, 15.10, 15.11_

- [x] 7.7 CI から i686 を外し、ARM64 のテストを ARM64 の機械で走らせる
  - 7.3 の後、7.4 より前に行う（ARM64 で動くかを早く知るため）
  - `.github/workflows/nicxlive-targets.yml` の `x86-md`・`x86-mt` を消し、`windows-11-arm` で動く `arm64-run-md`・`arm64-run-mt` を足す。取り寄せ・ビルド・テストを、x64 のジョブと同じ段で回す。x64 の機械から作る `arm64-md`・`arm64-mt` は残す（配布物と同じ作り方なので）
  - ARM64 の機械に C++ の道具と `pwsh` が無いか、テストが赤なら、的・誤りの文・試した直し方を開発者へ報告する
  - 7 つのジョブが緑で終わった回の URL が Implementation Notes に在る
  - 場所: GitHub Actions（ブランチの push が要る）
  - _Dispatch: standard — 今のジョブの段を、別の機械へ写して確かめる_
  - _Requirements: 4.1, 15.1, 15.2, 15.3, 15.10_

- [x] 8. ライセンス・公開の段・全体テストへ 2 クレートを足す
- [x] 8.1 同梱物のライセンスの全文と、ライセンスの検査の設定を足す
  - `crates/nicxlive-sys/licenses/` に、nicxlive の `LICENSE`（BSD-2-Clause・Inochi2D Project と nijigenerate Project の著作権の表示）・Boost の `LICENSE_1_0.txt`・stb_image の表示・上流の imagefmt の `LICENSE`・上流の `core/licenses/` の 16 ファイルを置き、包みの `include` に入れる
  - `license` の欄が、`nicxlive-sys` は `MIT AND Apache-2.0 AND BSD-2-Clause AND BSD-3-Clause AND BSL-1.0 AND HPND-sell-variant`、`nicxlive` は `MIT` である
  - 許可の一覧の 2 つは 2.1 で足してある。`about.toml` の `clarify` で、`nicxlive-sys` のライセンスのファイルと SHA-256 を指す
  - 2026-12-31 に開発者が承認した追加: Hewlett-Packard と Silicon Graphics の許諾文・mir-algorithm の `LICENSE` と `NOTICE` と Apache-2.0 の全文・FGHJ の著作権の表示を `licenses/` に足し、`THIRD-PARTY-NOTICES.md` に載せる。`HPND-sell-variant` は `nicxlive-sys` に限って許可する（`deny.toml` の `exceptions` と `about.toml` のクレートごとの `accepted`）
  - `cargo deny check` が緑になる。ほかのライセンスで止まったら、一覧を広げずにライセンスの名と持ち主を開発者へ示して止まる
  - `cargo about generate` で `THIRD-PARTY-NOTICES.md` を作り直す。「Inochi2D Project」「nijigenerate Project」「Boost Software License」「stb_image」の字が載る。載らなければ、`about.hbs` に同梱物の固定の節を足して作り直す
  - 場所: Windows の PC（全体テストと同じ道具 `cargo-deny`・`cargo-about` を使う）
  - _Dispatch: standard — `clarify` が未検証で、載らないときの直し方を選ぶ_
  - _Requirements: 17.1, 17.2, 17.3, 17.4, 17.5, 17.6, 17.8, 17.9_

- [x] 8.2 公開前の確認の道具と公開の段に 2 クレートを足す
  - `tools/crates-io.ps1` の公開する一覧を `dola`・`wintf`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` の 5 つにし、較正の見本に 2 クレートを足す。出す順は手で並べず、cargo に決めさせる今の形を保つ
  - `.github/workflows/crates-io.yml` の冒頭の注記を 5 つに直し、段「公開前の確認」の制限を 60 分に、ジョブ全体の制限（`timeout-minutes`）を 210 分にする。認証は Trusted Publishing だけのまま変えない。M9 で `windows-latest` のイメージが違うと分かっていれば、名札を `windows-2025` に替える
  - 引数なしの `tools/crates-io.ps1`（包むだけ・ネットを使わない）が、較正と、2 クレートの判定「一覧」「欄」「版」「大きさ」を緑で通す
  - `-Verify` を手で 1 回回し、2 クレートが包みの中身だけから組み立てられる（C++ のビルドを含む）ことを確かめる。crates.io へは何も出さない
  - 2 つの包みがそれぞれ圧縮後 10 MB 以下で、`nicxlive-sys` の包みが上流のソース・Boost のヘッダー・stb_image・ライセンスの全文を含み、どちらの包みもテスト用のモデルを含まない（`cargo package --list` で見る）
  - 場所: Windows（MSVC）だけ（公開の段と同じ OS で、`-Verify` が C++ をビルドする）
  - _Depends: 3.2_
  - _Dispatch: mechanical — 今の一覧と較正の見本に 2 つを足す_
  - _Requirements: 2.4, 2.6, 2.7, 14.9, 16.1, 16.2, 16.3, 16.4, 16.5, 16.6, 16.7, 16.8_

- [x] 8.3 全体テストに、モデルの取り寄せと 2 つの検査を足す
  - `tools/test-all.ps1` に、段 `puppet model fetch` を `sample fetch` の直後に足す。取り寄せが赤のときは、`sample fetch` が赤のときと同じ段を回さない。CI と同じコマンド（`pwsh -NoProfile -File tools/puppet-model-fetch.ps1`）を使う
  - 検査の組に `nicxlive vendor check`（同梱の照合・ネットを使わない）と `puppet model fetch check`（取り寄せの道具の `-SelfTest`）を足す。冒頭の説明の段の一覧も直す
  - 検査の組だけの形（`tools/test-all.ps1 -ChecksOnly -License`）が緑になる: 足した 2 つの検査・公開前の確認（5 つのクレート・ネットを使わない）・`cargo deny check`・`cargo about generate`（`THIRD-PARTY-NOTICES.md` に差が出ない）
  - 段の並びと、取り寄せが赤のときに飛ばす段は、`sample fetch` の今の書き方と同じ形にする。2 クレートのテストを含む全体の 1 回（`-Format -License`）は、`/kiro-complete` が回す
  - 場所: Windows（MSVC）だけ
  - _Dispatch: mechanical — 今の段と検査の並びに、同じ形で足す_
  - _Requirements: 2.9, 14.12, 14.13, 16.12, 17.6_

- [x] 8.4 ログが `tracing` へ届くことのテストと、見張りの例外を足す
  - `log_test`: 壊れたバイト列を読ませて上流のログと失敗の文を出させ、出所 `nicxlive::native` の出来事として届くことを確かめる。shim が受け止めた例外の文も届く。UTF-8 でないバイトを含む文が、置き換え文字つきで届く。受け手が無いときも、読み込みの結果が変わらない
  - テストは `tracing` の受け手を直に差す。2 クレートは `log-capture-kit` に依存できないためである
  - ワークスペースの見張り（`crates/log-capture-kit/tests/with_default_guard_test.rs`）の例外の表に、`crates/nicxlive/tests/puppet/log_test.rs` と `crates/nicxlive/src/renderer_tests.rs` の 2 件を理由つきで足し、件数の定数を 2 つ増やす（2 クレートの外のファイルを直す、境界をまたぐ作業である）
  - `cargo test -p nicxlive --test puppet` と `cargo test -p log-capture-kit` が緑になる
  - 場所: Linux でも確かめられる
  - _Depends: 6.2_
  - _Dispatch: standard — 受け手を差すテストと、見張りの例外の表を一緒に直す_
  - _Requirements: 1.2, 12.4, 12.5, 12.6, 12.7_

- [x] 9. 文書と手順を直す
- [x] 9.1 (P) `nicxlive-sys` の README とクレートの文書を書く
  - README を英語で書く: クレートの役割・前提の道具（C++20 のコンパイラ。MSVC の的は Visual Studio 2022 以降の C++ のビルドの道具、Linux は g++ 11 以降。CMake・libclang・Boost は要らない）・対応する的（2 つの MSVC の的〔x64・ARM64〕と `x86_64-unknown-linux-gnu`。ほかの的の動きは約束しない）・固定したコミットと Boost の版・安全な API は `nicxlive` に在ること・nicxlive と nijilive と Inochi2D の名前と元の場所の URL
  - 前提の道具の節に、C のコンパイラも無いときの見え方を書く: `libz-sys` が先に `cc-rs` の誤り（`failed to find tool` など）で止まる。入れる物は同じで、ARM64 は部品 `VC.Tools.ARM64`
  - 固定したコミットを上げる手順（ソースの入れ替え・同梱の照合・5 つの差の確かめ・3 つの的のビルドとテスト・モデルの数の数え直し・番号の書き直し）を README に書く
  - クレートの文書に、固定したコミットの番号と Boost の版を書く。公開の定数に文書のコメントを付ける（1 行目は日本語、続きは英語）
  - `nicx_shim.h` の `nicx_puppet_param_set` の説明に、物理・ほかのパラメータ・自動の動きが動かすパラメータは Tick が値を書き換えうることを足し、`raw.rs` を作り直す
  - README の番号が `PIN.toml` と同じで、`tools/nicxlive-vendor.ps1 -Check` が緑になる
  - 場所: Linux でも確かめられる
  - _Boundary: CrateDocs（nicxlive-sys）_
  - _Depends: 1.3_
  - _Dispatch: standard — 設計が挙げた項目から英語の README を書く_
  - _Requirements: 2.2, 2.10, 3.2, 4.6, 17.7, 18.1, 18.5, 18.6_

- [x] 9.2 (P) `nicxlive` の README とクレートの文書を書く
  - README を英語で書く: クレートの役割・最小の例（Renderer を作り、モデルを読み、1 フレーム進めて命令を数える）・絵は描かないこと・対応する的・ライセンス・nicxlive と nijilive と Inochi2D の名前と URL。クレートの文書が README を取り込み、例のコンパイルを文書のテスト（`no_run`）で確かめる
  - クレートの文書に書く: 1 フレームの手順・命令の窓の決まり・テクスチャのホストの決まり（`format` の値の範囲とチャネルの数との関係・呼び返しが呼ばれる時点・呼び返しの中から安全な API を呼び直せないこと・ホストを Renderer の間で入れ替えないこと）・スレッドの決まり・Renderer と Puppet の数（1 つの Renderer に 1 体。2 体以上は Puppet ごとに Renderer を作る）・共有バッファの並びと、位置と間隔の単位
  - 7.5 で確かめた上流の動きの 7 項目の答えを書く。範囲の外の値を nicxlive がどう扱うか・今の値が変わる時点・`uuid` の欄が無いか数でないノードの扱い（要件 10.8）・命令の数はフレームごとに変わり、中身の変わらない動的な合成は描き直しの命令が出ないので、合成の描き先のテクスチャをフレームをまたいで持ち続けること・信頼できないモデルを読むときの限界・上流の計測の行（`NJCX_PROFILE=1`）が `tracing` を通らないことも書く
  - 公開の型と関数の全部に文書のコメントを付ける（1 行目は日本語、続きは英語）
  - `cargo test -p nicxlive --doc` が緑になり、文書のコメントの無い公開の項目が 0 件で、`DOCS_RS=1 cargo doc -p nicxlive-sys -p nicxlive` が通る
  - 場所: Linux でも確かめられる
  - _Boundary: CrateDocs（nicxlive）_
  - _Depends: 7.5_
  - _Dispatch: standard — 設計が挙げた決まりと、確かめた答えから文書を書く_
  - _Requirements: 4.6, 6.11, 7.9, 7.11, 9.8, 10.8, 11.8, 13.1, 17.7, 18.2, 18.3, 18.4, 18.5, 18.6, 18.7_

- [x] 9.3 (P) crates.io の手順書と `release` スキルの手順を 5 つのクレートに直す
  - `doc/crates-io-publish.md` に書く: 出すクレートは 5 つ・2 クレートの最初の版は、この spec が `main` に入った後、次のリリースの前に、開発者が手元から出すこと（出すコミットは `main` の先頭・版は 0.0.1（2027-01-01 に改めた）・出す前に手元で 2 クレートの `cargo publish --dry-run` を緑にする）・最初の版を出した後の 2 クレートの Trusted Publishing の設定・出さないまま次のリリースを打つと公開の段が 1 度止まり、その回はほかの 3 クレートも上がらないこと・公開の段の機械に要る前提の道具（C++ のコンパイラ）
  - `release` スキルの手順（`procedure.md` と `SKILL.md`）を直す: 版上げで動かす根の `Cargo.toml` の行を 4 行にし（段 1.3・2.1・3.2・5.1・再開の表と、出し直しの節）、公開の段と公開後の確かめで 5 つのクレートを扱う
  - `doc/release-flow.md`（公開の段の表と「タグの前に行う確かめ」）・`doc/README.md`・`.claude/skills/update/SKILL.md` も、5 つのクレートと 4 行に合わせる
  - 直した文書に、公開するクレートが 3 つ・版の行が 3 行という古い記述が残らない
  - 場所: Linux でも確かめられる
  - _Boundary: PublishStage（手順書と release スキル）_
  - _Depends: 8.2_
  - _Dispatch: mechanical — 設計が挙げた行と項目を、今の文書の形に合わせて直す_
  - _Requirements: 16.9, 16.10, 16.13_

- [x] 9.4 (P) steering と根の README に 2 クレートを書く
  - `.kiro/steering/tech.md` の「crates.io への公開」: 出すクレートに 2 つを加え、版上げで動かす行の説明を 4 行に合わせる
  - `tech.md` の「Testing」: PR で 2 クレートのテストを回す CI が的のビルドの CI の 1 つであること・走る条件（7 つの `paths` と手での起動）・この CI が赤の PR はマージしないこと・全体テストの新しい段と検査を書く。「Required Tools」に C++ のビルドの道具を書く
  - `.kiro/steering/structure.md` に、2 クレートと `vendors/puppet_models/` の項を足す
  - 根の `README.md` の「前提」に、Visual Studio の C++ のビルドの道具（MSVC・C++20）が要ることを書く。crates.io に出しているライブラリの段落も 5 つに直す（2 クレートの最初の版は `main` に入った後に出すと分かる文にする）
  - 4 つの節と 2 つの項を読めば、出すクレートが 5 つ・版の行が 4 行・PR で 2 クレートのテストを回す CI が 1 つと分かる
  - 場所: Linux でも確かめられる
  - _Boundary: steering（tech.md・structure.md）と根の README_
  - _Dispatch: mechanical — 設計が挙げた節に、決まった内容を足す_
  - _Requirements: 15.12, 16.11_

- [x] 9.5 (P) `/kiro-complete` の手順に、PR の使い回しと、的のビルドの CI の緑待ちを足す
  - `.claude/skills/kiro-complete/SKILL.md` と `.kiro/steering/workflow.md` に 3 つを足す: 今のブランチの PR が既に在れば、新しく作らずに使い回す（下書きなら、マージの前に下書きを外す）・その PR で的のビルドの CI（`nicxlive-targets.yml`）が走っていれば、そのジョブの全部が緑になるのを待ってからマージする（`pr-check.yml` と `manual.yml` は待つ相手にしない）・緑を待つ間もマージの机を持つ
  - 的のビルドの CI が赤で終わったら、マージせずに止まり、赤のジョブを報告する手順にする
  - 的のビルドの CI が走らない PR（2 クレートに触らない spec）の手順が今のまま変わらない
  - `kiro-complete/SKILL.md` の全体テストの段の一覧に、8.3 で足した段と 2 つの検査を足し、公開前の確認のクレートを 5 つに直す
  - 2 つの文書を読めば、PR が在るときの分かれ道と、赤のときの止まり方が分かる
  - 場所: Linux でも確かめられる
  - _Boundary: 完了の手順（kiro-complete の SKILL.md・workflow.md）_
  - _Dispatch: standard — 今の完了の手順に、PR と CI の分かれ道を足す_
  - _Requirements: 15.9, 15.13, 15.14_

- [x] 10. 完了の前の確かめと申し送りを整える
- [x] 10.1 最後の形の 2 クレートで、3 つの的の CI を緑にする
  - Windows の PC で、`cargo test -p nicxlive-sys -p nicxlive`・`cargo check --workspace --all-targets`・`cargo fmt --all -- --check`・`cargo test -p log-capture-kit`・`tools/nicxlive-vendor.ps1 -Check` を緑にする
  - ブランチを push し、下書きの PR の先頭のコミットで、的のビルドの CI の 7 つのジョブが全部緑で終わる。赤のジョブが在れば、失敗した的と段を読んで直す
  - 完了のマージは、この PR を使い回し、7 つのジョブの緑を待ってから行う（9.5 で直した `/kiro-complete` の手順）
  - 緑で終わった回の URL が Implementation Notes に在る
  - 場所: Windows（MSVC）だけ。CI は GitHub Actions（ブランチの push が要る）
  - _Dispatch: standard — 最後の差分で出た赤を、的と段から直す_
  - _Requirements: 4.1, 4.7, 15.1, 15.5, 15.9_

- [x] 10.2 完了の報告の申し送りを整える
  - 報告で開発者に頼むことを書く: 2 クレートの最初の版の公開（`main` に入った後・次のリリースの前・手元から）と、2 クレートの Trusted Publishing の設定
  - 報告に入れる: この spec の間は crates.io へ何も出していないこと・MSVC で測った値（M1〜M10）と直した所・要件 14 の表と違った数・上流の動きの確かめが要件の約束と食い違った点
  - 申し送りの文が Implementation Notes に在り、`/kiro-complete` の報告へそのまま写せる
  - 場所: Linux でも確かめられる
  - _Dispatch: mechanical — 記録した値を、決まった項目へ並べる_
  - _Requirements: 13.3, 14.6, 16.8, 16.14_

## Implementation Notes

- （実装の記録をここへ足す: 固定したコミットと上流の差・MSVC で測った値 M1〜M10・緑で終わった CI の回の URL・要件 13 の 7 項目の確かめ方・要件 14 の表と違った数・完了の報告の申し送り）
- **1.1 固定するコミット**: `b406be421253b13792c6d5b8e4af2347d5fc9931`（2026-12-19）。2026-12-30 に `git ls-remote` と GitHub の compare で見て、`main` の先頭と同じ。差なし。
- **Boost の範囲の数**: 設計の決め方（4 つのヘッダーから全部たどる）を実物で回すと、26 フォルダ・直下の 24 ファイル（`LICENSE_1_0.txt` を入れて 2,682 本・22.3 MB）になった。設計の段の 34 フォルダ・27 ファイルは、`boost/json.hpp` も出発点に入れたときの数である。上流のソースは `boost/json` を読まないので、決め方は変えず、`design.md` の数を直した。`research.md` の表は設計の段の記録として残す。MSVC で足りるかは 3.1 の M3 で測る。
- **8.2 まで赤になる検査**: `nicxlive-sys` を `publish = true` で足したので、`tools/crates-io.ps1`（公開前の確認）は 8.2 で一覧へ足すまで「publishable but not in the list」で赤になる。`cargo deny check licenses` の赤は 2.1 で解ける。
- **2.1 x64 の最初の MSVC のビルド**（VS 2026・MSVC 14.52）: 68 本と shim が同梱のまま通り、リンクして `nicx_shim_abi_version` が 1 を返した。リンクに足りないライブラリは無かった（`Psapi` は上流の `#pragma comment`）。D9025 も出ない。ビルドの時間は sccache が効くので、3.1 で sccache を外して測る。
- **`libz-sys` は名前を使わないとリンクから落ちる**: `src/lib.rs` の `use libz_sys as _;` を消すと `inflate*`・`deflate*` が LNK2019 になる。
- **2.1・2.2・2.3 の Linux の確かめは 3.2 に残る**: この PC に Linux が無いので、タスクの文の「Linux で緑」は 3.2 の CI の Linux のジョブで確かめる。それまで Windows の x64 で同じ確かめをする。
- **2.2 足りない道具の文が出ない場合**（要件 3.3）: C のコンパイラも無いと、先に `libz-sys` が止まり、`nicxlive-sys` の文は出ない。`build.rs` からは直せないので、9.1 の README に書く。
- **2.2 最適化の指定の受け渡しにはテストが無い**: `cpp_opt_level` の判断はテストで固め、`build.rs` が `cc` へ渡す所は手で確かめた（0 → `-O2`・1/s/z → `-O1`・2/3 → `-O2`。`cc` の MSVC の対応）。
- **2.3 ヘッダーの宣言は本体と一緒に足す**: `nicx_shim.h` に書いてあるのは、本体の在る関数だけである。群 5 は宣言と本体を同じタスクで足す。`NICX_AXIS_X`・`NICX_AXIS_Y` は 5.5 で足す。`nicx_layout` の `which` は `NICX_LAYOUT_*`（0〜8・大きさの表の順）。`nicx_shim.cpp` の `upstream_names` は M2 を測るための参照で、群 5 の実物が名前を使ったら消す。ヘッダーのコメントは、どの文字コードの C コンパイラでも読めるように ASCII の英語で書く。
- **C のヘッダーの確かめ**: g++ が無い PC では `cl /TC /std:c11 /W4 /WX /Zs` で見た。`-x c -std=c11` は CI の Linux のジョブで見る（2.4 で段を置く）。
- **3.1 MSVC の 3 つの的 × 2 つの CRT**（開発者の PC・VS 2026 の MSVC 14.52.37025・rustc 1.101.0・`CARGO_BUILD_JOBS=4`・sccache を外した新しい target）: 6 通りとも `cargo build` と `cargo test`（ARM64 は `--no-run`）が通り、x64 と i686 はテスト 11 件が緑。コードは直していない。
  - M1: 通る。`nicxlive.lib` の 69 個のオブジェクトを `/WHOLEARCHIVE` で全部リンクしても、未解決のシンボルは 6 通りとも 0。
  - M2: `unity_native.cpp` を取り込んだ `nicx_shim.cpp` が 6 通りで通る。
  - M3: `-showIncludes` で数えると、3 つの的とも Boost のヘッダーは 685 本で同じ集合。全部が `vendor/boost` の中（26 フォルダのうち 23 と、直下の 22 ファイル）。
  - M4: `static_assert` が 3 つの的で通り、`layout_test` が x64 と i686 で緑。
  - M5: x64・動的な CRT・`-j 4` で 285 秒（1 回。CPU の使用率が 8 割を超える机で、静かな机の計測ではない）。仮の答え（2〜4 分）を 45 秒超えたが、公開前の確認の制限（8.2 で 60 分）に収まるので、最適化は `/O2` のまま。
  - M6: 静的な CRT のテストの exe は、3 つの的とも VC++ の実行時の DLL を読まない。
  - M7: `build.rs` が足すリンクの届け出は無い（`static=nicxlive` と、`libz-sys` が出す `static=z` で足りる）。オブジェクトが名指しするのは、CRT のほかに `Psapi.lib` と `uuid.lib`（Windows SDK の静的ライブラリ）。`bcrypt` は実行時に引く。
  - M10: D9025 は 0。コマンドラインの警告（D 系）は `build.rs` の指定からは出ない（コンパイルの警告は `-W0` で切ってあるので数えていない）。最適化の指定は `-O2` が 1 つだけ。AVX の指定は無い。
  - M3・M6・M7 の生の出力は残していない。レビューが ARM64・静的な CRT で取り直し、同じ値を得た。
  - VS 2022 の道具（MSVC 14.44.35207）でも、x64・動的な CRT のビルドとテストが通った。
  - 測りの注意: Git Bash から cl の `/` で始まる指定を環境変数で渡すと、パスに化ける。`-` で書く。
- **3.2 緑で終わった CI の回**: <https://github.com/ekicyou/areka/actions/runs/52804846328>（`nicxlive-targets`・先頭 `3ea8d05a2`）。7 つのジョブが 1 回目で全部緑。コードも CI の定義も直していない。`cargo test` はテスト 11 件が x64・i686・Linux で緑。ARM64 はテストの実行ファイルのリンクまで。ジョブの所要は 2 分 44 秒〜4 分 51 秒。同じ先頭の `pr-check`（回 52804846145）も緑。
  - 走りが取り出したのは PR と `main`（`7a7107b6d`）のマージ `efab760` で、中身（tree）は `main` を取り込んだ後の `f437f70e7` と同じである。取り込みの後の状態も、この回で緑。
  - 2.1・2.2・2.3 に残していた Linux の確かめと、C のヘッダーの `gcc -x c -std=c11` の確かめは、この回の `linux-x64` で済んだ。
  - 回は、GitHub Actions の割り当ての遅れ（GitHub の障害）で約 5 時間、開始待ちだった。
  - **M9: 同じ**。`windows-2025` の 6 ジョブと、直近の `crates-io.yml`（`windows-latest`・v0.4.3・回 52438203092）は、どちらも `Image: windows-2025-vs2026`・`Version: 20261213.340.1`。8.2 で公開の段の名札は替えない。
- **4.1 モデルの一覧の形**: `models.tsv` は見出し行の無い 4 行で、列（名前・バイト数・SHA-256・URL）はタブで区切る。`Arch Chan Model.inp` は名前に空白を含む。5 つのモデルのライセンスは 2026-12-31 に出どころで読み直した。`ada-static.inx` の根拠は、設計のとおりリポジトリ全体の BSD-2-Clause だけである。
- **4.2 取り寄せの道具で残る確かめ**: Linux では、CI の `linux-x64` に取り寄せの段を足した回で初めて走る（`-SelfTest` もそこで回せる）。https から http への転送の拒否は curl の指定だけで守り、本物の転送では試していない。SHA-256 が合ってもバイト数が一覧と違えば、一覧の誤りとして `FAILED` にする。取り寄せた 4 つは `target/puppet-models/` に在る。
- **5.1 束縛の道具の動かし方**（この PC）: 道具は `target/` の下だけに在る。プロセスの環境だけで、`PATH` の先頭に `<ワークツリー>\target\bindgen-tool\bin`、`LIBCLANG_PATH` に `<ワークツリー>\target\libclang\lib`（絶対パス）を置いて `tools/nicxlive-bindings.ps1` を回す。
  - 設計の指定だけでは bindgen 0.73.2 が 2024 edition を断るので、`--rust-target 1.85` を足した（`design.md` も直した）。
  - Windows のヘッダーを使わずに作っても出力は同じだった。Linux と rustfmt 1.99.0 での一致は 5.7 で確かめる。
  - 5.7 の Linux のジョブは Rust を `--profile minimal` で入れるので、`rustfmt` も足す。
  - ヘッダーに構造体を足したら、`nicx_layout` と `layout_test` の両方へ足す。どちらにも足し忘れると、テストは気づかない。
- **5.2 MSVC の例外の指定は `/EHs`**: `/EHsc` は `extern "C"` の関数が例外を投げないとみなすので、上流の `njg*` から出た例外で、プロセスが落ちるか、上流の `gMutex` が取られたまま残る（独立の小さなプログラムで、x64 と i686 で確かめた）。`build.rs` と `design.md` を直した。
  - **5.6 で足すテスト**: この指定を固定するテストがまだ無い（`/EHsc` に戻しても 5.2 のテストは緑のまま）。別のスレッドから `nicx_puppet_tick` を呼ぶと、上流が `gMutex` を持ったまま例外を投げる。`NICX_EXCEPTION` が返り、その後に元のスレッドの呼び出しが成功することを見る。`/EHsc` で赤になることも確かめる。
  - `nicx_renderer_destroy` は 5.2 で本体まで足した。成功する道は 5.3、Puppet が残っている道は 5.4 で確かめる。
  - 上流の `njgRuntimeTerm` は、残った Renderer と Puppet を、テクスチャの解放の呼び返しを呼ばずに捨てる。先に Renderer を破棄する。
  - ログの呼び返しは、読み込みの間はロックの外で呼ばれる。中から API を呼ばず、巻き戻しも外へ出さない。
  - 時計を入れ直す `inUpdate` の効き目（同じスレッドで作り直した後の最初の Tick が負にならない）は、5.6 で確かめる。
  - `smoke_test` の Linux での緑は 5.7 の CI で確かめる。
- **5.3 Renderer の破棄**: 上流は Puppet の後始末の途中で例外を投げると、その Puppet を二度と後始末できない。`nicx_renderer_destroy` は後始末を 1 回だけ試し、失敗しても Renderer を破棄する（テクスチャは上流の破棄が解放する）。結果の値に関係なく、ハンドルは使えなくなる。Puppet が残っている道は 5.4 でテストする。
  - 呼び返しの 3 つのどれかが NULL、または viewport の辺が 1 より小さければ、引数の誤りを返す。最初のフレームの前の描き先の情報は、上流と同じく全部 0 である。
  - 5.3 のテストは、上流のハンドルを `NicxRenderer` の先頭の欄から読み、`njgLoadPuppet`・`njgBeginFrame` を直に呼ぶ。5.4 と 5.6 で shim の口に置き換え、この読み方を消す。
  - 5.6 の `nicx_frame_begin` は、`NicxRenderer` の `viewport_width`・`viewport_height` を更新する。
- **5.4 読み込み**: メモリからの読み込みは、上流の `njgLoadPuppet` の後半と同じ手順・同じロックの区切りにした（実装とレビューが別々に 1 行ずつ見比べた）。取り寄せた 4 つのモデルで、ファイルからの読み込みとテクスチャの呼び返し・ログ・統計が同じ。
  - メモリの道から手順が 1 つ抜けても、`smoke_test` は気づかない（`empty08.inx` にパーツが無いため）。後のタスクの `memory_load_matches_file_load` は、パーツの在るモデルで比べる。
  - 上流のファイルからの読み込みは、Windows では UTF-8 でないコードページのとき、ASCII でない名前のファイルを開けない。安全な API は Rust で読んでメモリから渡すので、影響しない。ヘッダーにも書いた。
  - 上流に登録した後で読み込みが失敗すると、上流の表に Puppet が残る。shim は、自分の表に無い上流の Puppet を後始末する。だから、shim と並べて `njgLoadPuppet` を直に呼んではいけない。この道は一時的に例外を仕込んで確かめたが、常設のテストは無い。
  - `NicxPuppet` の先頭の欄から上流のハンドルを読む補助（`unload_behind_the_shim`）は、後始末の失敗を起こすために 5.6 の後も残す。5.6 で消すのは、`njgBeginFrame` を直に呼ぶ所だけである。
- **5.5 拡大率と平行移動は Tick の前に渡す**: Tick と取り出しの間に shim へ渡すと、そのフレームの命令の一部だけが変わる（`Arch Chan Model.inp` で DrawPart 39 件のうち 23 件の行列が変わった）。安全な API は値を預かり、次の Tick の直前に渡す。`design.md`・6.7・`frame_test` の文を直した。
  - パラメータの更新は、Tick と取り出しの間に渡してもそのフレームを変えず、次の Tick から効く（`Arch Chan Model.inp` と `Aka.inx` で、行列・頂点・deform を比べて確かめた）。預からずにすぐ渡してよい。
  - パーツの表は `Part` とその派生（`Composite` を含む）である。`Arch Chan Model.inp` の 33 件は `Part` 30 件と `Composite` 3 件。取り寄せた 4 つのモデルで、DrawPart と ApplyMask の番号は全部この表に在った。
  - パーツの名前は上流が最初の NUL で切る。パラメータの名前は切らない。
  - `smoke_test` の 6 件は `Arch Chan Model.inp` を使うので、CI は 5.7 で取り寄せの段を足すまで赤になる。それまで push しない。
  - 拡大率と平行移動のテストは、上流の命令の構造体を位置で読む。5.6 で shim の口に置き換える。
- **5.6 フレームの口**: 結果が読めるのは最後に取り出した Renderer だけで、次に shim を進めるまでである。取り出しは Tick 1 回につき 1 回だけ行う。どちらも `design.md` に書いた。
  - 命令の数はフレームごとに変わる。`Arch Chan Model.inp` は 1 フレーム目が 49 件で、経過秒が正なら 2 フレーム目から 39 件（経過秒 0 の Tick を続けると 49・39・33・27・27）。
  - `/EHs` は `frame` のテストが固定する。`/EHsc` に戻すと上流のロックが残って次の呼び出しが止まり、60 秒の見張りがテストを落とす。
  - 5.7 の Linux で 1 画素ずれうる値: Tick の前の描き先の入れ直しのテストの、合成の描き先の大きさ 133x107。赤になったら大きさは固めず、古いテクスチャ 2 枚が自分のホストへ返ることと、もう片方のホストに何も届かないことを残す。
  - 常設のテストで固定できていない所（コードは上流と欄ごとに見比べて正しい）: 取り出しの途中の例外の後始末・ノードが NULL の命令・`texture_count` と `auto_scaled` の取り違え・頂点と UV と deform の位置と間隔どうしの取り違え・マスクの `origin` の 2 成分。手元のモデルでは値が同じか、起こせない。
  - `smoke_test` は、テクスチャ 3 枚を小さな画像に替えたモデルを使う（1 回の読み込みが約 0.5 秒から 0.03 秒）。本物のモデルは 2 つのテストだけが読む。
- **5.7 CI の取り寄せと束縛の検査**: 先頭 `d3c403bae` で 7 つのジョブが 1 回目で緑（https://github.com/ekicyou/areka/actions/runs/52884375452 ）、`pr-check` も緑。Linux の `smoke_test` は 32 件すべて緑で、5.6 で心配した描き先の大きさ 133x107 もずれなかった。`raw.rs` は Linux の libclang 18 と rustfmt 1.99.0 でも同じ 491 行になった。
  - その前の回（`195d44058`）は Linux だけが赤だった。取り寄せの道具の自己検査が使う `file:///` の URL が、Linux で空になっていた。取り寄せの本体の誤りではない。
  - モデルと `bindgen-cli` の控えは PR ごとに分かれるので、新しい PR の初回は取り寄せと `bindgen-cli` のビルドが走る。Linux のジョブは控えが無い回で 5 分 15 秒だった。
- **6.1 `nicxlive` の入れ物**: 2 クレートを公開用にまとめ、まとめた中身からビルドできた（`nicxlive-sys` は約 2.5 MB）。`cargo` が使っていない依存の警告を 3 件出すが、落とす段は無く、6.2 から先で使えば消える見込み。
  - `manifest_test` が見るのは設計どおり path の依存だけである。ワークスペースのクレートを版だけで足した依存は見つけない。
  - Linux と、2 クレートに広げた CI の定義は、次の push で初めて走る。`tools/crates-io.ps1` は 8.2 まで 2 クレートとも赤。
- **6.2 誤りの型とログの中継**: `check` は shim の呼び出しの直後、同じスレッドで、印を戻す前に呼ぶ。印を戻すときの後回しの後始末が、最後の誤りの文を置き換えうる。
  - `check` の中で `tracing` の受け手が panic すると、その後のコードは走らない。6.5 の `Poisoned` は、それでも立つ所で立てる。`Drop` からは panic を外へ出さない。
  - 引数の誤りは操作の名前だけを持ち、shim の詳しい文は利用者へ渡らない（設計の型が決まった文しか持たないため）。
  - 捕まえた panic の中身を捨てるときの `Drop` がまた panic すると、プロセスが止まる。C++ へは漏れない。6.4 のホストの中継は中身を持ち続けるので、そこで扱いを決める。（完了の棚卸で改めた）
  - 8.4 のテストは、出所の名前に加えて段階（ログは `debug!`・失敗は `warn!`・例外は `error!`）も見る。今のテストは段階を変えても赤にならない。
- **6.3 RuntimeGate**: 入口は `gate::enter`、窓は `Call::window`、Renderer 1 つ分の持ち分は `RuntimeShare`、手放した値の後始末は `gate::clean_up`。実行時を取る単体テストは `gate::tests::runtime_lock()` を先に取る。
  - 6.5 の `new` は `enter` → `RuntimeShare::acquire` の順に呼ぶ（持ち分が `Call` の中で先に手放される）。
  - 6.5 の後始末は、途中の `check` が panic しても `nicx_renderer_destroy` を必ず呼び、その後で持ち分を手放す。`nicx_renderer_destroy` は Puppet の後始末もするので、破棄 1 回と `check` 1 回が一番簡単で安全。先にホストの箱が消えると、上流が消えた番地を指す。
  - `clean_up` は panic を外へ出さない。ホストの panic を呼び手へ届ける `close` と `unload` は `clean_up` を通さず、自分の `Call` の中で後始末する。`close` が `Reentrant` のときは、`self` を手放して後回しにする。
  - `Drop` の後始末の間にホストが panic したら、控えた中身を `error!` で明示して流す（gate が見るのは、自分に届いた panic だけ）。`check` は失敗を `warn!` で流すので、後始末の失敗を `error!` にする手当ても要る。
  - テストで固定できていない所: ログの呼び返しの付け外しと、`check` を錠の外で呼ぶこと。8.4 の `log_test` で見る。
  - 持ち主のスレッドが Renderer を手放さずに終わると、そのプロセスでは、ほかのスレッドは `OtherThread` を受け続ける。9.2 の文書に書く。
- **6.4 HostBridge**: 中継の実体は生のポインタで持つ。Renderer が守る決まりは 2 つで、型では守れないので 6.5 と 6.9 のレビューで確かめる。⑴ shim の Renderer を破棄してから中継を手放す。⑵ `host()`・`host_mut()` の借用を、呼び返しの起きる shim の呼び出しの間に生かさない。
  - 失敗か panic を控えた後は、`take_failure` で取り出しても、作成と更新を断り続ける。
  - 誤りの後に panic も控えたときは panic を返す。捨てる誤りは 6.5 で `error!` に流す。
  - 6.10 は、読み込みの失敗の後の後始末で解放が新しく panic しうるので、後始末の後でもう一度 `take_failure` を見る。
  - 中継の `Drop` は、ホストか控えた中身の `Drop` の panic を通しうる。後始末の中では `gate::clean_up` の内側で手放す。
  - `miri` は入れていないので、ポインタの扱いは読んで確かめただけである。
- **6.5 Renderer の寿命**: 後始末は `Native::destroy` の 1 本だけで、`close` と `Drop` の両方が使う。欄の並び（`bridge`・`_share`）が、途中の panic のときに手放す順になる。
  - `lifecycle_test` の「作成と解放の数が同じ」は、モデルを読めるまで 0 と 0 の比べである。6.6 で本物の数にする。本物の数の確かめは、今は `renderer_tests.rs` に在る。
  - 後始末のログ（段階と文）を見るテストは無い。8.4 の `log_test` に入れる。
  - 8.4 の受け手が panic したときも、ホストと実行時は手放される（レビューが写しで確かめた）。
- **6.6 読み込みと 2 つの表**: `unload` が shim で失敗しても Puppet は手放し、誤りを返す。同じ Renderer で読み直せる（ヘッダーの約束）。
  - 6.10 まで残る動き: 読み込みの途中でホストが失敗しても `Ok` が返り、失敗は中継に残る。直す所は `Native::load` の shim の呼び出しの直後と、表の失敗の後始末の後。
  - 6.7 で固める: `ParamKey` の添え字と UUID を 0 に変えても、今のテストは緑のまま。先頭でないパラメータを鍵で動かして読み返すことと、添え字が範囲の中の別の Puppet の鍵を断ることを見る。
  - 表を読めない失敗のログの途中で `tracing` の受け手が panic すると、shim の Puppet は Renderer を手放すまで残り、次の読み込みは引数の誤りになる。壊れはしないので、手当てはしない。（完了の棚卸で改めた）
  - パーツの表は、パーツ 1 つごとに木を 2 回たどるので、読み込みの時間がノードの数の 2 乗で伸びる。shim の `shortcut:` のコメントのとおりで、測ってはいない。
- **6.7 パラメータの更新と読み出し**: 拡大率と平行移動は `Puppet::scale`・`Puppet::translation`（`Option`・`None` は未設定）に預かる。6.9 の `tick` が shim の Tick の直前に渡す。後始末で消え、次の Puppet は未設定から始まる。
  - Tick がパラメータの `value` を書き換えるのは 3 つだけである（同梱のソースで確認）: 物理・つながれた別のパラメータ（どちらも、いつも）と、自動の動き（パラメータの混ぜ方が `Forced` のときだけ）。9.2 のクレートの文書にも 3 つとも書く。手元の 4 つのモデルには、パラメータどうしのつながりが無い。
  - 鍵は添え字と UUID だけを比べるので、同じファイルを 2 回読んだ Puppet は互いの鍵を受ける。UUID の無いパラメータを持つファイルは、読み込みが失敗する。
  - 6.9 と 6.10 の `Poisoned`: `Puppet` に印を 1 つ持たせ、`enter` の後で印を見る `Puppet` の関数を 1 つ作り、`puppet.rs` の 7 か所の `enter` を置き換えるのが一番小さい。`PuppetRef`・`PuppetMut` の形は変えなくてよい。
  - 6.9 の `param_test` で足せる確かめ: 物理が片方の軸を動かした後に、もう片方だけを更新しても、動いた値が残ること。
- **6.8 命令の読み口（Frame）**: 範囲の確かめは `Frame::new(commands, indices, [vertices, uvs, deform])` が全部持つ。6.9 はこれを呼び、断られたら Flush して誤りを返すだけでよい。
  - 断った誤りのログは `Frame::new` が `warn!` で 1 回出す。6.9 で二重に出さない。`error::check` のログに在る `op` の欄が無いので、6.9 で足す。`expect(dead_code)` も 6.9 で外す。
  - shim は、空のバッファを NULL と 0 で返す。6.9 は `&[]` にして渡す。
  - 頂点かインデックスの無いパーツも DrawPart で出る（`renderable` は偽）。正常なので受ける。範囲の外を指すパーツが 1 つでも在れば、描かれないパーツでもフレーム全体を断る。
  - 反復子の型は `+ use<'a>`。edition 2024 の `+ 'a` は `&self` の寿命も捕まえ、読み口を手放した後に使えない。
  - 9.2 の文書に書く: UV が頂点より少ないパーツは、隣のパーツの UV を読むか、バッファの最後に在ればフレーム全体が断られる。`orig_buffer()` は、ふつう `None` になる（元の描き先を戻すのに頼れない）。
  - 8.4 の `log_test` で見る: `Frame::new` が断ったときの `warn!`（消しても今のテストは緑のまま）。
- **6.9 フレームの進行と命令の窓**: 状態は `Native::stage`、`Poisoned` への移りは `Native::poison()` の 1 か所（Renderer と Puppet の両方に印を付ける）。`tracing` の受け手が panic しうるので、`poison()` は `error::check` より先に呼ぶ。
  - 窓の順は、入口の印 → 取り出し → `Frame::new` → 利用者の関数 → Flush → 印を外して後回しの後始末。Flush の失敗は、関数が普通に戻ったときは誤りとして返し（関数の戻り値は失われる）、panic の途中では `error!` のログだけにする。
  - 関数の panic の後は `Idle` に戻り、次のフレームを始められる。フレームの開始の C++ の例外では `Poisoned` にしない。
  - `Poisoned` のテストは、shim の `NicxRenderer` の先頭の欄を NULL にして、本物の例外を起こす。例外を起こす本物のモデルは無い。
  - 6.10 で直す: `without_upstream` は、`work` が panic しても上流のハンドルを戻す・`close` の `# Errors` に命令の窓を足す・`with_commands` の「次のフレームを始めればよい」は `Exception` に当てはまらない・`Renderer` の文書の `Poisoned` の原因にホストの失敗と panic を足す。
  - 6.10 で足すテスト: 受け手が panic しても `Poisoned` になること・後回しの後始末が Flush の後に済むこと。
  - 8.4 の `log_test` で見る: `Frame::new` のログの `op` の欄・Flush の失敗のログ。
- **6.10 ホストの失敗と panic**: shim から戻った直後に中継の控えを見るのは、読み込み・後始末・フレームの開始・取り出し・破棄。上流がホストを呼ぶのはこの 5 つだけである（同梱のソースで確認）。Tick は解放を列に積むだけなので見ない。固定するコミットを進めたら、ここを確かめ直す。
  - ホストの失敗と shim の失敗が同時に起きたら、ホストを先に返し、shim の方はログに残す。panic は最初の 1 つが届く。解放の panic は、先に起きたホストの失敗の誤りより優先する。
  - `host_test` は手で組んだ小さい Puppet（`src/test_model.rs`・テストだけがコンパイルする）を使う。レビューでは、Midori と Arch-chan でも、作成を n 回目ごとに失敗と panic にして、どのハンドルも 1 回だけ解放されることを確かめた（テストには残していない）。
  - 8.4 の `log_test` で見る: 読み込みの後始末が shim でも失敗し、ログの受け手も panic するときに、ホストの失敗が返ること（`Native::load` の `contain` を外しても、今のテストは緑のまま）。
- **統合テストの時間**: `nicxlive` の `tests/puppet` は dev のビルドで約 50 秒かかる。実物のモデルの読み込みが 1 回 1 秒あまりで、C++ は既に `/O2` でビルドしている。群 7 では、主張が変わらない所で小さいモデルを使う。
- **7.1 実物のモデルでの命令とパーツの表**: 命令は、同じモデルを生の束縛で別に進めた値と 1 欄ずつ比べる（`tests/puppet/common/raw.rs`）。パーツの表は、モデルのファイルの JSON と比べる。
  - 実物のモデルの最初のフレームに出ない値のうち、dodge・相手がマスクの ApplyMask・ステンシルを使わない BeginMask・既定と違う色合い・発光・しきい値・原点は、手で組んだ小さいモデルで C++ から通して確かめた。
  - 段階を分けたブレンド・0 でない描画時の回転・合成の拡大率と回転・`auto_scaled` と `has_stencil` の偽・在る `orig_buffer`・2 つ以上の描き先は、`src/frame_tests.rs` の手で組んだ命令でだけ確かめている。
  - 名前は、上流が最初の NUL で切る（`core/nodes/node.cpp` の `SourceCString`）。Arch-chan の同じ名前の 6 組のうち 1 組は、切った後に同じになる。切れるのは末尾の NUL の詰め物だけで、見える文字は失わない。
- **7.2 の前の確かめ**: 上流の `main` の先頭は、固定したコミット `b406be4` のまま（2026-12-31）。要件 14 の表の数え直しは要らない。
- **7.2 5 つのモデルの数**: 要件 14 の表の 35 個の数が、Linux x64・Windows の x64 と i686（動的と静的の CRT）で全部同じだった（CI の run 52922722630・1 回目で緑）。表の差し替えは無い。
- **7.3 2 体と 3 体の照合**: 実物の 3 つのモデルでは、2 体でも 3 体でも、命令の数・頂点・deform が 1 体だけのときとビットまで同じ（x64 と i686）。
  - 食い違いが 1 つ見つかった: 上流の時計（`unity_native.cpp` の `gUnityTimeTicker`）はプロセスに 1 つで、どの Puppet の Tick でも進む。Puppet が N 体なら `currentTime()` は N 倍の速さで進む。経過秒（`deltaTime()`）は正しい。
  - 今の時刻を読むのは自動の動きの sine だけ（`core/automation/sine.hpp`）。物理は経過秒だけを読む。Aka に sine を足したモデルを ada-static と並べると、フレーム 1 から deform が 1 体だけのときと違った。
  - 今の固定したコミットでは、普通の形のファイル（`"axis":0,"range":[..]`）の sine は読み込みが失敗する（`core/automation/package.cpp` が `range` を `axis` の欄から読むため）。食い違いが出たのは、上流の書き出さない形に書き換えたモデルだけである。
  - 決め（開発者の承認済み）: 時計を Puppet ごとに分けて直す。shim が Puppet ごとに時刻を持ち、Tick の直前に `gUnityTimeTicker` をその値に戻して `inUpdate` を呼ぶ。shim は `unity_native.cpp` を取り込んでいるので、上流のソースは変えない。
  - 直した結果（x64）: sine を足したモデルをほかの 1 体・2 体と並べても、後から読み直しても、1 体だけのときとビットまで同じ。直す前の shim では 3 本が赤になる。レビュー承認。Linux でも緑（CI の run 52938145163・7 ジョブとも 1 回目）。ARM64 の実行は 7.7 で見る。
  - 時計を合わせるのは、時計か「前の時刻」が違うときだけにする。いつも `inUpdate` を呼ぶと、ほかのスレッドの Tick の例外が上流の錠の外で起き、`/EHs` を確かめるテストが効かなくなる。
  - 値を覚えない変異を赤にするのは `sine_follows_the_seconds_of_its_own_puppet_and_moves_the_deform` だけなので、テストを減らすときも残す。
  - 9.1 への申し送り: `nicx_shim.h` の `nicx_puppet_tick` の説明に「時計は Puppet ごとに在り、読み込みで 0 から始まり、成功した自分の Tick でだけ進む」と書く。
- **的から i686 を外し、ARM64 のテストを実行する（2026-12-31・開発者の承認済み）**: areka で 32 ビットなのは古い SHIORI の DLL を動かす補助の exe だけで、パペットを使わない。以後のタスクの確かめは x64（手元）・ARM64 と Linux（CI）で行う。完了したタスクの文と、上の記録の i686 の値は、その時点の記録として残す。
- **7.7 ARM64 の機械でのテスト**: <https://github.com/ekicyou/areka/actions/runs/52939800818>（先頭 `731a31e26`）で、7 つのジョブが 1 回目で全部緑。`arm64-run-md`・`arm64-run-mt` は `windows-11-arm`（イメージ `windows-11-vs2026-arm64` 20261213.244.1）で、ビルドもテストもその機械で行った。5 つのモデルの数・2 体と 3 体の照合・sine の時計・例外の後の錠も緑で、単体 63・統合 51・smoke 32 の本数は x64 と同じ。
  - actions/runner-images の 15328 番（未解決）に、このイメージの MSVC 14.52 が別のプロジェクトのビルドで C1001 で落ちるという報告がある。この 2 クレートでは起きなかった。後で `arm64-run-*` のビルドが赤になったら、まずこれを疑う。
- **7.4 誤りの種類ごとのテスト**: `error_test` の 8 本。Linux と ARM64 でも緑（CI の run 52942930788・7 ジョブとも 1 回目）。`Error::Exception` は公開の API から起こす道が見つからないので、ここには無い。対応づけは `src/error_tests.rs`、実際の C++ の例外は `src/renderer_tests.rs` の `exception_in_a_tick_or_an_emit_leaves_only_the_clean_up` が確かめる。
  - 上流は JSON を読む前にテクスチャの節を切り出す。JSON の読み取りの失敗を起こす検体には、空のテクスチャの節（`TEX_SECT` と 0 個）を付ける。
- **7.5 上流の動きの 7 項目**: Linux と ARM64 でも緑（CI の run 52950810640・7 ジョブとも 1 回目）。安全な API の約束（命令の窓・誤りの扱い・Renderer の数）と食い違う結果は無い。設計と違ったのは ⑵ の `format` の範囲だけで、設計を直した。行の番号は `b406be4` の物で、番号だけの行は `core/unity_native.cpp`、ほかは `core/` の下。
  - ⑴ ポインタの有効な期間: 命令の列は `queued` を指し、取り出し・後始末・開始・Flush で消える（445・973・1000・1153 行）。shim は命令とインデックスを写して渡す。共有バッファは大域の記憶を直に指す（1116〜1118 行・`math/veca.hpp` 617〜626 行）。Tick は中身を書き換え、読み込みは組み直し、後始末の後は次に読むときに組み直す（`render/shared_deform_buffer.cpp` 114〜149 行）。命令の窓の間は Tick が断られ、中身が変わらない。テスト: `buffers_stay_valid_inside_the_window`・`shared_buffers_are_rewritten_by_a_tick_and_rebuilt_by_a_load`。
  - ⑵ `format` と作成の失敗: `format` は `channels` と同じ値で、1〜4 のどれか。灰色とアルファの絵は 2 のまま届く（236・267 行・`texture.cpp` 234〜235 行・`imagefmt/png_reader.cpp` 78 行）。`nicxlive` のコードは範囲を決めていないので、直しは要らない。上流は作成の失敗を誤りにしない（238・268〜269・1013〜1024 行）。テスト: `format_equals_channels`。失敗の後に後始末だけ受けることは、`host_test` の `failure_of_each_creation_and_update_comes_back_from_its_step` と `error_test` の `only_the_clean_up_is_left_after_a_failure_of_the_host`。
  - ⑶ 位置と間隔の単位: `f32` の個数。長さは 2n で、前半が x、後半が y、間隔は n（`math/veca.hpp` 301〜304 行）。テスト: `shared_buffer_is_two_lanes`。
  - ⑷ 範囲の外の値: 丸めずに `value` と `latestInternal` に残る。変形だけは範囲の端の値と同じになる（`param/parameter.hpp` 368〜372 行）。テスト: `out_of_range_value_is_kept`。
  - ⑸ `latestInternal` が変わる時点: Tick の中だけ（`param/binding_impl.hpp` 1353 行）。最初の Tick までは 0 で、既定値が 0 でないパラメータでは `value` と違う（9.2 に書く）。テスト: `latest_internal_changes_at_tick`。
  - ⑹ 2 つ以上の Renderer: ぶつからない。共有バッファの頂点の数だけは合計になる。テスト: `two_renderers_match_solo`・`three_renderers_match_solo`・`shared_buffers_are_rewritten_by_a_tick_and_rebuilt_by_a_load`。
  - ⑺ 1 つの Renderer に 2 つ以上の Puppet: 後から読んだ Puppet の命令だけが出る（1079 行・`puppet.cpp` 538 行・`render/command_emitter.cpp` 87 行。コードを読んで確かめた）。後の Puppet に描く物が無いときは、列が空にならない。安全な API が断ることは `second_puppet_is_refused`。
  - 物理は Tick の中で `value` を書き換える（`nodes/simple_physics_driver.cpp` 941 行・`param/parameter.hpp` 493〜495 行）。テスト: `param_test` の `axis_that_physics_moved_stays_when_the_other_is_updated`。
  - 実行時を作り直した後の最初のフレームは 1 回目と同じ。テスト: `nicxlive-sys` の `smoke_test` の `first_tick_after_a_restart_is_like_the_very_first`。
  - **`puppet-d3d11-draw` への申し送り**: あちらの要件（139 行「1・3・4 チャネルのテクスチャを受ける」）・設計（444〜445・465 行「1・3・4 でないチャネルの数は誤りにする」）・タスク（53 行）は、この spec の元の答えを写している。そのまま作ると、灰色とアルファの絵を持つモデルの読み込みがホストの失敗になる。実装の前に、2 チャネルを受けるようにする。バイトの並びは 1 つ目が灰色、2 つ目がアルファ。上流の参照のホスト（WebGL と Unity）は、入れ替えの指定なしで 2 チャネルの形式へ上げるので、灰色が赤、アルファが緑に入り、青は 0、アルファは 1 になる（コードを読んだだけ）。これに合わせるか、灰色とアルファとして描くかは、あちらで実装の前に決める。
- **7.6 M8: 同じ**。開発者の PC の x64 で `cargo test -p nicxlive-sys -p nicxlive` が緑（先頭 `5f7413f99`）。5 つのモデルの数と、2 体・3 体の照合は Linux と同じで、表の差し替えは無い。7 つのジョブが 1 回目で全部緑の回: <https://github.com/ekicyou/areka/actions/runs/52950810640>（同じ先頭）。
  - C++ のビルドの時間（CI の run 52942930788〔`070f350e4`。`nicxlive-sys` は `5f7413f99` でも同じ〕・`dev`・C++ は `/O2`、Linux は `-O2`・控えなし・各 1 回）: x64 は 146 秒（動的な CRT）と 139 秒（静的な CRT）、x64 の機械から作る ARM64 は 152 秒と 165 秒、ARM64 の機械では 131 秒と 141 秒、Linux は 192 秒。ログの `Compiling nicxlive-sys` から `Compiling nicxlive` までの時間で、`build.rs` 自身のビルドと、初めの数秒に並んで走るほかのクレートのビルドを含む。C++ だけの時間はログに出ない。手元の値は 3.1 の M5。
  - Midori の 1 フレーム（x64・Core Ultra 9 185H・ほかのセッションを止めて 1 回・最初の 20 フレームを捨てた後の 200 フレームの中央値／95% の値／最大・描き先は 400×800・ミリ秒・テクスチャの中身は捨てるホスト）。取り出しは、命令の窓を開き、全部の DrawPart の頂点と deform を 1 回ずつ読むまで。頭のパラメータを毎フレーム動かしたとき:

    | 設定 | 体数 | Tick | 取り出し | 1 フレームの合計 |
    |---|---|---|---|---|
    | areka の release と同じ（`'z'`・C++ は `/O1`） | 1 | 3.4／4.3／5.6 | 0.7／0.9／3.1 | 4.1／5.1／8.1 |
    | 同上 | 2 | 11.7／17.2／31.9 | 2.0／2.6／6.8 | 13.7／19.8／38.8 |
    | `opt-level = 3`（C++ は `/O2`） | 1 | 3.2／4.8／14.4 | 0.4／0.7／3.1 | 3.7／5.5／15.3 |
    | 同上 | 2 | 11.7／16.8／28.8 | 1.3／2.2／8.7 | 13.0／19.4／31.9 |

  - 動かさないときの合計の中央値は、1 体が 3.8（`/O1`）と 3.2（`/O2`）、2 体が 9.5 と 10.2。
  - 読み取れること: areka の `[profile.release]` は `opt-level = 'z'` なので、配布物では nicxlive の C++ も `/O1` になる。1 体では `/O2` のほうが 1 割ほど速いが、2 体では差がはっきりしない。C++ だけを `/O2` に上げる直しは要らない（測った設定は Rust も一緒に上げている）。
  - 2 体の合計は 1 体の 2 倍を超える（1 体 4.1 に対して 13.7）。原因は調べていない。中央値は 60 fps の 16.7 ミリ秒に収まるが、95% の値（19.8）は描く前から超える。絵を描く spec（`puppet-d3d11-draw`・`puppet-shell`）で、2 体のときの時間を早めに測る。
  - 手がかり（コードを読んだだけ・未計測）: 変形の共有バッファは全部の Puppet で 1 つで（`core/render/shared_deform_buffer.cpp` 175〜184 行）、描くたびに全体を写す（`core/render/backend_queue.cpp` 76〜78 行）。2 体なら写す量は 4 倍になる。ただしこれは取り出しの時間に入り、増えた分の大半を占める Tick の説明にはならない。
- **8.1 ライセンス**: 全文 20 個・`about.toml` の `clarify`・`THIRD-PARTY-NOTICES.md` は入れた。`cargo deny check` は緑、レビュー承認。同梱物に、今の `license` の欄（`MIT AND BSD-2-Clause AND BSL-1.0`）に無い物が 3 つ見つかった。2026-12-31 に開発者が、許諾文と表示を足し、`license` の欄に 3 つの名前を足し、`HPND-sell-variant` を `nicxlive-sys` に限って許可することを承認した。
  - Boost の `multi_index/detail/ord_index_{impl,node,ops}.hpp`（組み込まれる）と `detail/{algorithm,binary_search}.hpp`（包みに入るだけ）に、Hewlett-Packard（1994）と Silicon Graphics（1996〜1997）の許諾文が在る。SPDX の名前でいちばん近いのは `HPND-sell-variant` で、許可の一覧に無い。
  - `core/compat/default_random.cpp` の MT19937 は BSD-3-Clause（Makoto Matsumoto・Takuji Nishimura）。全文は入れてある。許可の一覧には在る。
  - `core/serde_source_exceptions.hpp` は「Source: mir-algorithm 3.22.4 and FGHJ 1.0.2 (MIT)」と書くが、全文も著作権者も同梱されていない。公開元では、mir-algorithm 3.22.4 は Apache-2.0（Ilia Ki・Kaleidic Associates Advisory Limited・Symmetry Investments、2020）、FGHJ 1.0.2 は `LICENSE.md` と `dub.sdl` が BSL-1.0（Tamedia Digital、2016。公開元は `Inochi2D/fghj`）で、全文は Boost の `LICENSE_1_0.txt` と同じ。ただし FGHJ の `source/fghj/jsonparser.d` の見出しは「License: MIT」「Tamedia Digital, 2016-2017」と書く。BSL-1.0 として載せる（MIT も許可済みで、`license` の欄に在る）。
  - 取り寄せた文書は `target/m81-licenses/` に在る。包みに入るだけで組み込まれない `iterator/shared_container_iterator.hpp`（Ronald Garcia 2002）は、許諾文がヘッダー自身に在るので足さない。
  - `clarify` の SHA-256 が合わないと、`cargo about` は警告だけで終了コード 0 になり、stb_image の表示が消える。8.3 で、この警告が出たら段を赤にする。
  - 追加の 3 ファイル（`boost-hp-sgi.txt`・`mir-algorithm.txt`・`fghj.txt`）もレビュー承認。Apache-2.0 の全文は、手元の cargo の置き場の標準の文から写した。`phobos-default-random.txt` は、`about.toml` の `start`／`end` で BSL-1.0 と BSD-3-Clause の 2 つに分けた（SHA-256 は切り出した範囲だけに効く）。`HPND-sell-variant` の許可は、外しても別のクレートに付けても `cargo deny check` が赤になる。
  - `licenses/` と `vendor/` が同じことを見る検査は無い。同梱物を新しくするときは、手で写し直す（9.1 の手順に書く）。
- **8.2 公開前の確認**: 5 つのクレートで、引数なしと `-Verify` が緑（crates.io へは何も出していない）。圧縮後の大きさは `nicxlive-sys` が 2,510,451 バイト（2,962 ファイル）、`nicxlive` が 44,610 バイト（22 ファイル）で、テスト用のモデルは入らない。`-Verify` は手元で約 13 分（`CARGO_BUILD_JOBS=4`）。
  - 9.3 への申し送り: ⑴ 最初の公開の前にリリースすると、`-Pending` が `nicxlive-sys has no version on crates.io yet` で止まり、5 つとも上がらない。止まるのはタグと GitHub Release が公開された後である。`release` スキルの手順に、タグを打つ前に 5 つとも crates.io に版が在ることを見る段を足す。⑵ この誤りの文は「fallback procedure in the guide」へ案内するので、手順書のそこから最初の公開の節へつなぐ。⑶ `-Verify` が 10 分を超えるので、`release` の段 3.4 と手順書に、裏で走らせると書く。
- **8.3 全体テスト**: 机を取って `tools/test-all.ps1 -ChecksOnly -License` を 1 回回し、検査 23 段が緑（`THIRD-PARTY-NOTICES.md` に差なし）。取り寄せの段を含む通しの 1 回は `/kiro-complete` に残す（full suite: left to /kiro-complete）。`cargo about` の警告 `failed to validate` が出ると段が赤になる（警告の文は cargo-about 0.9.3 で確かめた。文が変わると効かない）。
  - 9.3 への申し送り: `.claude/skills/release/procedure.md` の 3.1 の表は、`areka` が使わないクレートの差なら「検査の組 ＋ `cargo test -p {クレート}`」だけを回す。`nicxlive` はその前に `tools/puppet-model-fetch.ps1` が要る、と 1 行足す。
  - 9.4 への申し送り: `.kiro/steering/tech.md` の 138 行（通信するのは `sample fetch` だけ）・139 行（`skipped (sample fetch failed)` だけ・段と検査の一覧）・153 行（`package check` の位置）が古い。
  - 9.5 への申し送り: `.claude/skills/kiro-complete/SKILL.md` の 438〜439 行（段の一覧・公開前の確認が 3 クレートのまま）が古い。
- **9.4 steering**: `structure.md` の道具と workflow の一覧に、`tools/cursor-art.ps1` と `.github/workflows/manual.yml` が前から載っていない（この spec の範囲の外・完了の棚卸で扱う）。
- **9.5 完了の手順**: 読むだけの部分（PR を探す・CI が要るかの判定・緑と赤の見分け）は、過去の緑の回 `5f7413f99` と赤の回 `195d44058` で確かめた。`gh pr edit`・`gh pr ready`・`gh pr merge --match-head-commit` は本番で動かしておらず、この spec の完了が最初になる。`.claude/settings.json` は `gh pr create` と `gh pr merge` だけを許可しているので、`gh pr edit` と `gh pr ready` で許可を求められるか、止められることがある（許可を広げるのは開発者だけ）。
- **8.4 ログのテスト**: `log_test.rs` に 8 本。レビューは `puppet` の全体を 64 回くり返し、64 回とも緑（73 本・終了コードで判定・全部の出力を残した）。それより前のくり返しで、30 回のうち 3 回の結果を確かめないまま記録を消した。その 3 回が何だったかは分からない。
  - 見張りの例外は 2 件（件数は 14 から 16）。`src/renderer_tests.rs` は、ログの中で panic する受け手を差す（6.10 で足した）。
  - くり返しを並べるときは、exe の写しの中の `\target\tmp` を同じ長さの別の名前へ書き換え、組ごとに置き場を分けた。
  - `param_test::memory_load_matches_file_load` は決まった名前 `target\tmp\memory-load.inp` を使うので、`puppet` を同じ `target` で 2 つ同時に走らせると壊れる（1 つずつなら影響しない）。
  - 試していない所: 読み込みの途中の後始末の失敗（`Native::load` の `contain`・公開の API から起こす道が見つからない）と、持ち主のロックの外で呼ばれる `check`（6.3）。
- **9.2 落としたフレーム**: nicxlive は、動的な合成の絵を Tick の中で「描き終えた」と数える（`projectable.cpp` 819〜825 行）。Tick したフレームは、画面に出さなくても `with_commands` で取り出し、少なくとも BeginDynamicComposite から EndDynamicComposite までを全部描く。1 回落とすと、合成の絵が欠けたままになる（Arch Chan と Aka で確かめた）。確実に戻せるのは `unload` と読み直しだけで、ビューポートの変更では戻らない。`puppet-d3d11-draw` の要件 5 の 7 と設計の `advance` は、この決まりに合っている。
  - `uuid` の欄が無いノードを持つファイルは、読み込みが失敗する。要件 10.8 をこの動きに合わせて直した。
  - `has_emission_or_bump` の上流の条件 `textures.size() > 2` は、配列の大きさが 3 で固定なのでいつも真である。値を決めるのは、発光か凹凸のテクスチャが在るかだけである。
- **10.1 最後の CI**: <https://github.com/ekicyou/areka/actions/runs/52989444689>（先頭 `01a385bd4`）で、7 つのジョブが 1 回目で全部緑。テストを実行する 5 つのジョブ（x64 の 2 つ・ARM64 の機械の 2 つ・Linux）の本数は同じで、`nicxlive` の単体 64・統合 74・文書 16、`nicxlive-sys` の 44。`arm64-md` と `arm64-mt` はテストを実行せず、ビルドとリンクと検査だけをする（`arm64-md` は AVX2 の指定が無いこと、`arm64-mt` は取り込み表に VC++ の実行時の DLL が無いこと）。
  - 手元の x64（Windows）でも、`cargo test -p nicxlive-sys -p nicxlive`・`cargo check --workspace --all-targets`・`cargo fmt --all -- --check`・`cargo test -p log-capture-kit`・`tools/nicxlive-vendor.ps1 -Check` が緑。
- **完了時にその場で解決**（棚卸・2027-01-01）
  - 読み込みの失敗の後始末は、その読み込みが上流に登録した Puppet だけを片付ける。前の後始末の失敗で残った物は巻き込まない（`nicx_shim.cpp` の `discard_failed_load`）。残った物は、上流の実行時を終えるときに消える。
  - 表を読む途中で `tracing` の受け手が panic しても、shim の Puppet を片付けてから panic を呼び手へ返す。同じ Renderer で読み直せる（`Native::load`）。6.6 の「手当てはしない」を改めた。
  - ログの中継は、捕まえた panic の中身を捨てずに忘れる（`log.rs` の `forward`）。中身を捨てるときの `Drop` がまた panic しても、プロセスは止まらない（6.2）。
  - テストの一時ファイルの名前をプロセスごとに変えた。8.4 の、同じ `target` で 2 つ同時に走らせると壊れる件も解けた。
  - `structure.md` の一覧に `tools/cursor-art.ps1` と `.github/workflows/manual.yml` を足した（9.4）。
  - 申し送り 3 本（`puppet-d3d11-draw`・`puppet-shell`・`puppet-keyframe-param` の brief）。起票 0 件。
- **10.2 完了の報告の申し送り**（`/kiro-complete` の報告へそのまま写す。括弧の中の番号は、もとになるこの Implementation Notes の項）
  - **1. 開発者にお願いすること**
    - `nicxlive-sys` と `nicxlive` の最初の版を、名前を取るための 0.0.1 として、手元から crates.io へ出す。時期は、この PR が `main` に入った後で、次のリリースの前。手順は `doc/crates-io-publish.md` の「8. `nicxlive-sys` と `nicxlive` の最初の版 0.0.1 を出す」。出さずに `/release` を打つと、タグを打つ前に止まる。
    - 開発者の希望（2027-01-01）: PR のマージの直後に、実装したセッションで続けて登録する。`/kiro-complete` の後もそのセッションをアーカイブせず、8 節の手順を 1 つずつ案内する。公開のコマンドの実行と Trusted Publishing の設定は開発者が行う。鍵は、開発者の机で `cargo login` 済みの物を使う（2027-01-03 に切れる。新しいクレートを出す権限 publish-new が要る）。
    - 最初の版を出した後、次のリリースのタグより前に、2 クレートの両方に Trusted Publishing を設定する（同じ文書の 2 節と 8 節）。`/release` が見るのは版が在るかだけなので、設定が無くても止まらずにタグを打つ。その後、公開の段が、先の順のクレートを上げた後に設定の無いクレートを断られ、一部だけ上がった状態で止まりうる。そうなったら、設定を足してから、その回を「Re-run」する（同じ文書の 5 節）。
    - 完了の手順で `gh pr edit` と `gh pr ready` を実行するとき、許可を求められるか、止められることがある。`.claude/settings.json` が許可している `gh pr` の操作は `create` と `merge` だけである（9.5）。
  - **2. crates.io へは何も出していない**: この spec の間に回したのは、公開前の確認（`tools/crates-io.ps1`・引数なしと `-Verify`）だけである（8.2）。
  - **3. MSVC で測った値（M1〜M10）**: 項目の定義は `design.md` の表。M1〜M4・M6・M7・M10 は、i686 を的（ビルドの対象の CPU と OS）から外す前の 3 つの的で見た。M5 の手元の値は x64 だけで測った（3.1）。

    | 番号 | 確かめたこと | 結果 |
    |---|---|---|
    | M1 | 上流の 68 本と shim のコンパイルとリンク | 通った。未解決のシンボルは 0 |
    | M2 | `unity_native.cpp` を取り込んだ shim が通るか | 通った |
    | M3 | 読む Boost のヘッダーが同梱の範囲に収まるか | 収まった（685 本） |
    | M4 | shim の構造体の配置が的どうしで同じか | 同じ |
    | M5 | C++ のビルドの時間（x64・`-j 4`） | 285 秒（ほかの負荷がある机で 1 回）。見込みの 2〜4 分を超えたが、公開前の確認の制限に収まるので `/O2` のまま。CI の Windows のジョブでは 131〜165 秒（7.6） |
    | M6 | 静的な CRT の exe が VC++ の実行時の DLL を読まないか | 読まない |
    | M7 | 追加で指定するリンクのライブラリ | 無し |
    | M8 | 5 つのモデルの数と 2 体・3 体の照合が Linux と同じか | 同じ（7.6） |
    | M9 | 公開の段の機械と CI の機械のイメージ | 同じ（3.2） |
    | M10 | D9025 などのコマンドラインの警告 | 0 件 |

    - M1〜M10 の結果を受けて直した所は無い。MSVC で直したのは、測る項目の外で見つけた例外の指定である。`/EHsc` のままだと、上流の例外でプロセスが落ちるかロックが残るので、`/EHs` にした（5.2）。
  - **4. 要件 14 の表と違った数**: 無し。35 個の数は、測った的の全部で表と同じだった（7.2・7.6・7.7）。
  - **5. 上流の動きと、要件や設計との食い違い**
    - 安全な API の約束（命令の窓・誤りの扱い・Renderer の数）と食い違う結果は無い（7.5）。
    - テクスチャの `format` は 1〜4 のどれかで、灰色とアルファの絵は 2 で届く。設計の範囲だけが違ったので、設計を直した（7.5）。
    - 拡大率と平行移動を Tick の後に渡すと、そのフレームの命令の一部だけが変わる。Tick の直前に渡す形にし、設計も直した（5.5）。
    - 上流の時計はプロセスに 1 つで、Puppet が増えると速く進む。開発者の承認を得て、shim が Puppet ごとに時刻を持つようにした。上流のソースは変えていない（7.3）。
    - Tick したフレームを 1 回でも描かないと、合成の絵が欠けたままになる。クレートの文書に書いた（9.2）。
    - `uuid` の欄が無いノードを持つファイルは、読み込みが失敗する。要件 10.8 をこの動きに合わせて直した（9.2）。
    - 開発者の決定で、i686 を的から外し、ARM64 のテストは CI の ARM64 の機械で実行する（2026-12-31）。
  - **6. ほかの spec への申し送り**
    - `puppet-d3d11-draw`（タスクまで承認済み）: チャネル数が 2 のテクスチャを想定していない。`requirements.md` の 139 行は「1・3・4 チャネルのテクスチャを受ける」、`design.md` の 444〜445 行の形式の表は 4・3・1 チャネルだけ、465 行は「1・3・4 でないチャネルの数は誤りにする」、`tasks.md` の 53 行は「1・3・4 チャネルを受ける」である。このまま作ると、灰色とアルファの絵を持つモデルの読み込みがホストの失敗になる。2 チャネルも受けるようにし、どう読むかを、あちらの spec で実装の前に決める。
      - 届くバイトの並びは、1 つ目が灰色、2 つ目がアルファである（7.5）。
      - 上流の参照のホストは、チャネルを入れ替える指定なしで、2 チャネルの形式へそのまま上げる（固定したコミットの `webgl_backend/webgl_backend.js` の 1628・1663 行は `gl.RG`、`unity_backend/unity_backend.cs` の 648〜654 行は `RG16`）。シェーダーが読む値は、赤が灰色、緑がアルファ、青が 0、アルファが 1 になる。コードを読んだだけで、動かしてはいない。
      - 決めるのは、参照のホストと同じ絵にするか、灰色とアルファの絵として描く（赤・緑・青に灰色、アルファにアルファを入れる）かである。
    - `puppet-d3d11-draw`: Tick したフレームは全部描く必要がある。あちらの要件 5 の 7 と設計の `advance` は、すでにこの決まりに合っている（9.2）。
    - `puppet-d3d11-draw` と `puppet-shell`: 2 体の 1 フレーム（Tick と取り出し。絵を描く時間は含まない）は、中央値 13.7 ミリ秒、95% の値 19.8 ミリ秒だった。1 体は 4.1 と 5.1。Midori・頭のパラメータを毎フレーム動かす・areka の release と同じ最適化・x64 で 1 回の計測。60 fps の 16.7 ミリ秒を 95% の値が超える。原因は調べていないので、2 体のときの時間を早めに測る（7.6）。
  - **7. 範囲の外で見つけた物**
    - `.kiro/steering/structure.md` の道具と workflow の一覧に、`tools/cursor-art.ps1` と `.github/workflows/manual.yml` が載っていない（9.4）。完了の棚卸で足した。
    - 上流は、自動の動きの sine を普通の形（`"axis":0,"range":[..]`）で持つファイルの読み込みに失敗する。`core/automation/package.cpp` が `range` を `axis` の欄から読むためである（7.3）。直していない。
    - ARM64 の CI の機械のイメージには、MSVC が C1001 で落ちるという報告がある（actions/runner-images の 15328 番）。この 2 クレートでは起きていない。`arm64-run-*` のビルドが赤になったら、まずこれを疑う（7.7）。
  - **8. 確かめていないこと**
    - `miri` は回していない。ホストの中継のポインタの扱いは、読んで確かめただけである（6.4）。
    - 2 体のときに時間が 1 体の 2 倍を超える原因（7.6）。
    - パーツの表を作る時間は、ノードの数の 2 乗で伸びる。どれだけかかるかは測っていない（6.6）。
    - 読み込みの途中の後始末が失敗する道（`Native::load` の `contain`）と、`check` を持ち主のロックの外で呼ぶことには、テストが無い（6.3・8.4）。
    - 取り出しの途中の例外の後始末など、常設のテストで固定できていない所がある。コードは上流と見比べた（5.6）。
    - 8.4 のくり返しの 30 回のうち 3 回は、結果を確かめずに記録を消した。その後の 64 回は全部緑だった（8.4）。
    - クレートの README の「Linux では既定で `libstdc++.so.6` を使う」という文は、確かめていない。
    - `gh pr edit`・`gh pr ready`・`gh pr merge --match-head-commit` は、本番で実行していない。この spec の完了が最初になる（9.5）。
    - 全文ライセンスの `licenses/` と同梱物の `vendor/` が合っていることを見る検査は無い。同梱物を新しくするときは手で写し直す（8.1）。
    - モデルの取り寄せで https から http への転送を断ることは、本物の転送では試していない（4.2）。
- 完了の全体テスト（`93afa3a3d`）: `alloc_talk_tests` と `alloc_talk_shiori_tests` の 1 件ずつ（+164 バイト・+112 バイト）だけが赤。ほかの段はすべて緑。
  - 単独の 3 回ずつは緑。組ごとの 1 回では、前者がまた赤（−164 バイト）、後者は緑。`areka` は 2 つのクレートに依存しない。起票済みの揺れ（`alloc-talk-cage-flakes`）と同じ形なので、値を同 spec の brief に足した。
  - 開発者の指示（2027-01-01）で、申し送りをもってマージへ進む。赤が残るので、`spec.json` に全体テスト済みの印は書かない。
