# Requirements Document

## Project Description (Input)
困っているのは areka の開発者である。nijilive 形式のパペット（`.inp`・`.inx`）をシェルに使いたいが、読み込みと変形を受け持つ C++ のライブラリ nicxlive（nijilive の C++ 移植・BSD-2-Clause）を Rust から呼ぶ道が無い。nicxlive の C API（`core/unity_native.hpp` の `njg*`）は `extern "C"` の中で `enum class` と C++ の型（`Vec2`・`Mat4`）を使うので、bindgen にそのまま通らない。Rust の既存の選択肢（`inox2d`）は MeshGroup・アニメーション・nijilive の拡張を読めない見込みで、nijilive の Rust の束縛は無い。areka には C/C++ をビルドする前例も無い（cc・cmake・bindgen の使用 0）。

変えたいこと: areka に依存しない 2 つのクレート `nicxlive-sys`（C++ のビルド・純粋な C の包み〔shim〕・生の束縛）と `nicxlive`（安全な API）を areka のリポジトリの中に作り、`dola` と同じくリリースのたびに crates.io へ出せる形にする。`cargo build` だけで nicxlive の C++ がビルドされてリンクされ、x64 と ARM64 の 2 つの MSVC の的でビルドが通ることを CI で確かめる。Rust から、パペットを読み、パラメータを名前で動かし、Tick し、描画の命令と共有バッファをフレームの窓の中で借りられる。テスト用のモデルで、開発者が測った数（命令・頂点など）が再現する。絵を描くこと・当たり判定・シェルとしての読み込み・キーフレームは下流の spec（`puppet-*`）が受け持つ。詳細は `brief.md`。

## Introduction
この spec は、パペットのシェルの一揃い（`puppet-d3d11-draw`・`puppet-shell`・`puppet-hit-id`・`puppet-keyframe-param`・`puppet-sample-shell`）がいちばん先に使う土台を作る。作る物は、nicxlive を Rust から使うための 2 つのクレートと、それを 2 つの的でビルドして確かめる CI と、crates.io へ出すための手順である。読み手は開発者と、下流の `puppet-*` を回すセッションと、crates.io からこのクレートを使う人である。

areka が C++ をビルドするのも、crates.io に C++ を含むクレートを出すのも、これが初めてである。草案が置いた前提は 2026-12-23 の要件の討議で決め、結果を末尾の「討議で決めたこと」に書いた。

この文書で使う言葉:

- **nicxlive**: 上流の C++ のライブラリ（https://github.com/nijigenerate/nicxlive ）。
- **shim**: nicxlive の口を純粋な C の形で出し直す薄い包み（`nicxlive-sys` の中に在る C++ のコードと C のヘッダー）。
- **生の束縛**: shim のヘッダーから作った Rust の `extern "C"` の宣言（`nicxlive-sys` が出す）。
- **安全な API**: `nicxlive` クレートが出す、`unsafe` を書かずに使える API。
- **ホスト**: 安全な API を使う側のプログラム。テクスチャを実際に作る。
- **的**: Rust のビルドの相手（target）。この spec では `x86_64-pc-windows-msvc` と `aarch64-pc-windows-msvc` の 2 つを「2 つの的」と呼ぶ。
- **命令の窓**: 1 フレームの中で、描画の命令を取り出してから Flush するまでの区間。命令と共有バッファはこの区間でだけ読める。
- **固定したコミット**: `nicxlive-sys` がビルドする nicxlive の 1 つのコミット。実装を始める時点の、上流の `main` の最新のコミットにする。

## Boundary Context
- **In scope**:
  - 2 つのクレート `nicxlive-sys`・`nicxlive` と、そのビルド（`build.rs`）・shim・生の束縛・安全な API。
  - nicxlive のソースと Boost のヘッダーの持ち方（固定・同梱・照合）。
  - 安全な API の範囲: 実行時の初期化と終了・Renderer・パペットの読み込み（ファイルとメモリ）・パラメータの表と更新・Tick・描画の命令と共有バッファの読み取り・描き先の情報・パーツの識別・テクスチャのホスト・誤りとログ。
  - brief の「まだ確かめていないこと」を確かめて、クレートの文書に書くこと。
  - テスト用のモデル 5 つでの読み込みと数の照合、モデルのライセンスの扱い。
  - 2 つの MSVC の的と `x86_64-unknown-linux-gnu` のビルドを確かめる CI と、その緑を待つための `/kiro-complete` の手順の直し（PR の使い回しと、的のビルドの CI の緑待ち）。
  - crates.io への公開の段への追加（`tools/crates-io.ps1`・`.github/workflows/crates-io.yml`・`doc/crates-io-publish.md`・`release` スキルの公開の段の手順・`tech.md` の「crates.io への公開」）。
  - ライセンスと著作権の表示（BSD-2-Clause ほか・`THIRD-PARTY-NOTICES.md`）。
- **Out of scope**:
  - 絵を描くこと（D3D11 などでの描画・D2D の描画の木への合成）。`puppet-d3d11-draw` が受け持つ。
  - 描画の命令の意味づけ（ブレンドの種類ごとの係数・マスクのステンシル・DynamicComposite の行列の補正）。描く側が受け持つ。
  - 当たり判定の計算（`puppet-hit-id`）。この spec はパーツを見分ける番号と名前を出すところまで。
  - シェルとしての読み込みと `\s[N]` での切り替え（`puppet-shell`）。
  - キーフレームでパラメータを動かすこと（`puppet-keyframe-param`）。
  - nicxlive の内蔵アニメーション（上流に中身が無い）。再生・一時停止・停止・シークの口は shim にも安全な API にも出さない。
  - nicxlive の上流の直し・フォーク・差し替え。上流への issue の下書きは `puppet-d3d11-draw` が作る。
  - areka のほかのクレートから `nicxlive` を使うこと。使い始めるのは下流の spec である。
  - crates.io の Trusted Publishing の設定と、最初の版を出す操作そのもの（開発者のログインが要る。手順書に書き、開発者に頼む）。
  - 2 つの MSVC の的と `x86_64-unknown-linux-gnu` のほかの的（i686 の Windows・macOS・Windows の gnu・Linux のほかの CPU）での動きの約束。
- **Adjacent expectations**:
  - 下流の `puppet-d3d11-draw` は、この spec の安全な API から描画の命令・共有バッファ・描き先の情報を読み、テクスチャのホストを実装する。命令をどう描くかはこの spec が決めない。
  - 下流の `puppet-shell` と `puppet-keyframe-param` は、パラメータを名前で引く表を使う。`puppet-keyframe-param` は 2 軸のパラメータを軸ごとに動かすので、安全な API は片方の軸だけの更新を受ける。範囲の外の値の扱いは、この spec が確かめて文書に書いた結果に下流が合わせる。
  - 下流の `puppet-hit-id` は、描画の命令ごとのパーツの番号と、番号から名前を引く表を使う。
  - 下流の `puppet-sample-shell` は、この spec のテストと同じモデル Midori を使う。大きいモデルの置き方はこの spec が決め、`puppet-sample-shell` がそれに揃える。
  - crates.io の公開の段は今 `wintf`・`dola`・`wintf-winmsg-executor` の 3 つを出している。この spec は一覧に 2 つを足すだけで、認証の形（Trusted Publishing だけ）と、ほかの 3 つの出し方は変えない。
  - 全体テスト（`tools/test-all.ps1`）は、2 クレートがワークスペースの一員になると C++ のビルドを含むようになる。Release を作る CI（`release.yml`）は `areka`・`areka-mcp-bridge`・`areka-shiori-host` だけをビルドするので、下流の spec が `areka` から `nicxlive` に依存するまで C++ をビルドしない。要る道具が増えるなら、この spec がその道具を文書に書く。

## Requirements

### Requirement 1: クレートの構成と独立性
**Objective:** As a nijilive のパペットを Rust から使いたい開発者, I want nicxlive の包みが areka から独立した 2 つのクレートで在ること, so that areka の外でも使え、生の束縛と安全な API を分けて選べる

#### Acceptance Criteria
1. The areka のリポジトリ shall クレート `nicxlive-sys`（ビルド・shim・生の束縛）と `nicxlive`（安全な API）を持つ。
2. The `nicxlive-sys` と `nicxlive` shall crates.io に出る形で、areka のワークスペースのほかのクレート（`wintf`・`dola`・`areka-*`・テスト用の `*-kit`）への依存を、どの種類の依存にも持たない。
3. The `nicxlive` shall nicxlive のネイティブのコードを `nicxlive-sys` だけを通して使う。
4. The `nicxlive-sys` shall ネイティブのライブラリの名前 `nicxlive` を cargo に届け出て、同じライブラリをリンクする別のクレートが同じ依存の木に入ったときに cargo がビルドを断るようにする。
5. The areka のワークスペース shall 2 クレートを一員として組み、版としてワークスペースの版を使わせる。`nicxlive` には、ちょうど同じ版の `nicxlive-sys` を求めさせる。
6. The 2 クレート shall `crates/nicxlive-sys/` と `crates/nicxlive/` に在る。
7. The この spec shall areka のほかのクレートの依存に `nicxlive-sys`・`nicxlive` を足さない。
8. The この spec shall 外部のクレートとライブラリをフォークせず、`[patch]` も使わない。

### Requirement 2: 上流のソースの固定と同梱
**Objective:** As a このクレートを使う人, I want どの nicxlive をビルドしているかが 1 つに決まり、取り寄せが要らないこと, so that 同じ版のクレートからいつも同じ物ができ、ネットの無い所でもビルドできる

#### Acceptance Criteria
1. The `nicxlive-sys` shall nicxlive の 1 つのコミットに固定したソースをビルドする。固定するコミットは、実装を始める時点の上流の `main` の最新のコミットにする。
2. The `nicxlive-sys` shall 固定したコミットの番号と、同梱した Boost の版を、README とクレートの文書に書く。
3. The `nicxlive-sys` shall nicxlive のソースを、固定したコミットの物と 1 字違わないまま使う（書き換えない・パッチを当てない）。
4. The `nicxlive-sys` の包み（crates.io に出る `.crate`） shall ビルドに要る nicxlive のソース・Boost のヘッダー・nicxlive が同梱する stb_image を含む。
5. While `nicxlive-sys` をビルドしている間, the `nicxlive-sys` shall ネットへ出ない。
6. The `nicxlive-sys` と `nicxlive` の包み shall それぞれ圧縮後 10 MB（crates.io の上限）以下に収まる。
7. The `nicxlive-sys` と `nicxlive` の包み shall テスト用のモデルを含まない。
8. When 開発者が同梱の照合を回すとき, the 照合 shall 同梱した nicxlive のソースが固定したコミットの物と、同梱した Boost のヘッダーが決めた版の物と 1 字違わないことを確かめ、違うファイルが在れば名前を示して赤にする。
9. The 同梱の照合 shall 全体テストに入れるときは、ネットを使わない形で回る。
10. The `nicxlive-sys` の文書 shall 固定したコミットを上げる手順（ソースの入れ替え・同梱の照合・テスト用のモデルの数の数え直し）を書く。
11. If 固定したコミットが Boost のヘッダーと stb_image のほかのライブラリを要る（2026-12-19 の `b406be4` では zlib）, then the `nicxlive-sys` shall そのライブラリを同梱するか cargo の依存で引き、利用者に別の導入を求めない。
12. The この spec の設計 shall 設計を書く時点の上流の最新のコミットを読んで書き、読んだコミットの番号を設計に書く。
13. When 実装を始めるとき, the この spec の実装 shall 上流の最新のコミットを確かめ、設計が読んだコミットから進んでいれば、差（ビルドするソース・依存・C API・shim が頼る nicxlive の中の名前）を確かめてから固定する。

### Requirement 3: `cargo build` でのビルドとリンク
**Objective:** As a このクレートを使う人, I want `cargo build` だけで C++ がビルドされてリンクされること, so that C++ のビルドの手順を自分で踏まなくてよい

#### Acceptance Criteria
1. When 利用者が前提の道具のそろった機械で、`nicxlive` に依存するクレートを `cargo build` するとき, the `nicxlive-sys` shall nicxlive と shim をビルドし、利用者の成果物へ静的にリンクする。利用者にほかの手作業を求めない。
2. The `nicxlive-sys` shall 前提の道具を、的に合った C++20 のコンパイラ（MSVC の的では Visual Studio の C++ のビルドの道具）だけにし、名前と要る版を README に書く。CMake・libclang・Boost を利用者に求めない。
3. If 前提の道具が見つからない, then the `nicxlive-sys` shall 足りない道具の名前を示してビルドを失敗させる。
4. The `nicxlive` を使ってビルドした実行ファイル shall 実行時に nicxlive の DLL を要らない。
5. The `nicxlive-sys` shall C++ の側の CRT を Rust の側の指定に合わせる。既定では動的にリンクするリリース版の CRT を、`crt-static` を指定したビルドでは静的にリンクするリリース版の CRT を使い、cargo のプロファイルがデバッグでもリリースでも同じにする。
6. The `nicxlive-sys` shall nicxlive の側のテストの実行ファイルと共有ライブラリを作らない。
7. The `nicxlive-sys` shall どの的でも、AVX2 向けのコンパイルの指定を付けない。
8. When ソースもビルドの設定も変わっていない状態でもう一度 `cargo build` するとき, the `nicxlive-sys` shall C++ を作り直さない。
9. The `nicxlive-sys` shall ビルドの生成物と中間のファイルを cargo の出力の置き場（`target` の下）だけに置き、ソースの木には書かない。
10. When 利用者が `crt-static` を指定して、`nicxlive` を使う実行ファイルを MSVC の的でビルドするとき, the 実行ファイル shall VC++ の実行時の DLL（`VCRUNTIME140.dll`・`MSVCP140.dll` など）を読まない。
11. If 前提の道具を C++ のコンパイラだけにしたままでは、どれかの的でビルドできないと分かった, then the この spec の実装 shall 先へ進まずに、的・誤りの文・足りない道具を開発者へ報告する。

### Requirement 4: 2 つの的とクロスコンパイル
**Objective:** As a areka の開発者, I want 2 クレートが areka の本体を配る的のすべてで動くこと, so that 下流の spec が x64 でも ARM64 でも同じクレートを使える

#### Acceptance Criteria
1. The `nicxlive-sys` と `nicxlive` shall `x86_64-pc-windows-msvc` と `aarch64-pc-windows-msvc` の 2 つの的で、ビルドとリンクが通り、テストが緑で終わる。
2. When 利用者が x64 の機械で `--target aarch64-pc-windows-msvc` を指定してビルドするとき, the `nicxlive-sys` shall C++ を指定の的に向けてビルドし、リンクする。
3. The この spec の実装 shall 2 つの的でのビルドとリンクの確かめを、安全な API を作る作業より前に行う。
4. If 2 つの的のどれかがビルドかリンクに失敗した, then the この spec の実装 shall ビルドの設定か shim の側で直し方を探し、nicxlive のソースは変えない。
5. If 2 つの的のどれかが nicxlive のソースを変えずには通らないと分かった, then the この spec の実装 shall 先へ進まずに、的・誤りの文・試した直し方を開発者へ報告する。
6. The `nicxlive-sys` と `nicxlive` の README shall 対応する的が 2 つの MSVC の的と `x86_64-unknown-linux-gnu` であることと、ほかの的の動きは約束しないことを書く。
7. The `nicxlive-sys` と `nicxlive` shall `x86_64-unknown-linux-gnu` でも、ビルドとリンクが通り、テストが緑で終わる。

### Requirement 5: shim と生の束縛
**Objective:** As a 生の束縛を使う開発者, I want nicxlive の口が純粋な C の形で出ていること, so that C++ の型と例外を気にせずに Rust から呼べる

#### Acceptance Criteria
1. The shim のヘッダー shall C のコンパイラで読める形で、C++ の型・`enum class`・C++ のヘッダーの読み込みを含まない。
2. The shim shall 構造体を POD だけで出し、ハンドルを不透明なポインタで、文字列をポインタと長さの組で受け渡す。
3. The shim shall nicxlive の中の構造体をそのまま出さず、shim の構造体へ写して出す。
4. If shim の関数の中で C++ の例外が起きた, then the shim shall 例外を呼び手へ出さず、例外を表す結果の値を返す。
5. The shim shall 結果の値として、成功・引数の誤り・失敗・例外の 4 つを区別して返す。
6. If shim の関数に NULL か、shim が渡していないハンドルが渡された, then the shim shall 引数の誤りを返し、プロセスを落とさない。
7. The shim shall 出している構造体それぞれの大きさと欄の位置を返す関数を出す。
8. When `nicxlive-sys` のテストが回るとき, the テスト shall Rust の側の構造体の大きさと欄の位置が shim の返す値と同じことを確かめ、違えば落ちる。
9. The shim shall 構造体の大きさと欄の位置をコンパイルの時点でも照合し、テストを動かせない的でも食い違いをビルドの失敗にする。
10. When 呼び手がパラメータの名前を求めるとき, the shim shall 名前を呼び手のバッファへ写し、名前の長さを返す。
11. If 呼び手のバッファが名前より短い, then the shim shall バッファの外へ書かずに、要る長さを返す。
12. The shim shall ブレンドの種類を nicxlive の整数の値のまま渡す。
13. The shim shall 次の操作の口を出す: 実行時の初期化と終了・Renderer の生成と破棄・パペットのファイルからの読み込み・パペットのメモリからの読み込み・パペットの後始末・パラメータの一覧・パラメータの更新・パペットの拡大率と平行移動・フレームの開始・Tick・描画の命令の取り出し・共有バッファの取り出し・描き先の情報・Flush・テクスチャの統計・ログの呼び返しの設定・パーツの一覧。
14. The 生の束縛 shall shim のヘッダーから bindgen で作ってリポジトリに置いた物で、2 つの MSVC の的と `x86_64-unknown-linux-gnu` で同じ物を使える。
15. When 開発者が全体テストを回すとき, the 束縛の検査 shall libclang の無い机でも、束縛が shim のヘッダーと食い違っていれば赤にする。
16. The `nicxlive-sys` shall ビルドのときに bindgen を回さない。

### Requirement 6: Renderer と Puppet の寿命
**Objective:** As a 安全な API を使う開発者, I want Renderer と Puppet が値を手放すだけで後始末されること, so that 後始末の呼び忘れと順の誤りでプロセスが落ちない

#### Acceptance Criteria
1. When 利用者が viewport の大きさとテクスチャのホストを渡して Renderer を作るとき, the 安全な API shall nicxlive の実行時を初期化済みにしたうえで Renderer を返す。
2. When 利用者がファイルのパスを渡してパペット（`.inp`・`.inx`）を読むとき, the 安全な API shall 読み込んだ Puppet を返す。
3. When 利用者がパペットのファイルの中身のバイト列を渡して読むとき, the 安全な API shall 読み込んだ Puppet を返す。
4. When パペットのファイルのパスに ASCII でない文字（日本語のフォルダ名など）が含まれるとき, the 安全な API shall そのパペットを読める。
5. If パペットを読めない（ファイルが無い・中身が壊れている・対応しない形式）, then the 安全な API shall 誤りを返し、panic せず、その読み込みの途中でホストに作らせたテクスチャをすべて解放させる。
6. When 利用者が Puppet か Renderer を手放すとき, the 安全な API shall 利用者が後始末の関数を呼ばなくても、nicxlive の側を後始末する。
7. The 安全な API shall Puppet → Renderer → 実行時の終了の順で後始末し、利用者がどの順で値を手放してもこの順を保つ（順を破るコードがコンパイルできない形でもよい）。
8. The 安全な API shall プロセスの中で nicxlive を 2 つのスレッドから同時に呼ばせない。Renderer とそれに属する Puppet を別のスレッドへ動かすコードをコンパイルできなくし、あるスレッドが Renderer を持っている間の、別のスレッドからの Renderer の生成を誤りで断る。守る範囲はプロセスの全体で、`unsafe` を書かない利用者のコードではこの決まりを破れない。
9. When Renderer の後始末が終わったとき, the 安全な API shall その Renderer がホストに作らせたテクスチャをすべて解放させ終えている。
10. The 安全な API shall 2 つ以上の Renderer を同時に持てるようにし、Renderer どうしの命令・テクスチャ・パラメータを混ぜない。
11. If 利用者が、Puppet を 1 つ持っている Renderer に 2 つ目の Puppet を読もうとした, then the 安全な API shall nicxlive を呼ばずに誤りを返す。この制限と、2 体以上を扱うときは Puppet ごとに Renderer を作ることを、クレートの文書に書く。
12. If Renderer の生成で渡された viewport の幅か高さが 1 より小さい, then the 安全な API shall 誤りを返し、Renderer を作らない。
13. When 利用者が Renderer を明示して閉じるとき, the 安全な API shall 後始末を済ませて、ホストと最後のテクスチャの統計を返す。

### Requirement 7: パラメータの表と更新
**Objective:** As a 安全な API を使う開発者, I want パラメータを名前で引いて動かせること, so that nicxlive の UUID を自分で調べずにモデルを動かせる

#### Acceptance Criteria
1. When パペットの読み込みが終わったとき, the 安全な API shall パラメータの表（名前・識別の番号・軸の数・最小値・最大値・既定値）を作り終えている。
2. When 利用者がパラメータの表を列挙するとき, the 安全な API shall モデルのすべてのパラメータを、nicxlive が返した順で返す。
3. When 利用者が名前と値を渡してパラメータを動かすとき, the 安全な API shall その値を次の Tick に反映する。
4. The 安全な API shall 1 軸のパラメータを値 1 つで、2 軸のパラメータを値 2 つで受ける。
5. When 利用者が 2 軸のパラメータの片方の軸だけを動かすとき, the 安全な API shall もう片方の軸を今の値のままにする。
6. If 利用者が表に無い名前を渡した, then the 安全な API shall その名前を含む誤りを返し、どのパラメータも動かさない。
7. When 利用者が名前から引いたパラメータの鍵を保っているとき, the 安全な API shall その鍵での更新を、名前の照合をくり返さずに受ける。
8. If 渡された値が有限でない（NaN・無限大）, then the 安全な API shall 誤りを返し、その値を nicxlive へ渡さない。
9. When 渡された値が最小値から最大値の範囲の外に在るとき, the 安全な API shall 値を自分では丸めずに nicxlive へ渡し、nicxlive がその値をどう扱うかをクレートの文書に書く。
10. When 利用者が 1 つのフレームの中で同じパラメータを 2 回以上動かすとき, the 安全な API shall 最後の値を Tick に反映する。
11. When 利用者がパラメータの今の値を読むとき, the 安全な API shall nicxlive の持つ値を返し、その値が変わる時点をクレートの文書に書く。
12. If 1 つのモデルに同じ名前のパラメータが 2 つ以上在る, then the 安全な API shall 名前での更新を nicxlive が先に返した方へ当て、すべてのパラメータを列挙と鍵で扱えるままにする。

### Requirement 8: フレームの進行と命令の窓
**Objective:** As a 安全な API を使う開発者, I want 1 フレームの手順を誤らずに踏めること, so that 命令と共有バッファを、nicxlive が有効と保証する間だけ読める

#### Acceptance Criteria
1. The 安全な API shall 1 フレームを「フレームの開始（viewport の大きさ）→ パラメータの更新（0 回以上）→ Tick（経過秒）→ 描画の命令の取り出し → 命令と共有バッファの読み取り → Flush」の順で進める口を出す。
2. If 利用者がこの順を外して呼んだ, then the 安全な API shall nicxlive を呼ばずに誤りを返す（順を外すコードがコンパイルできない形でもよい）。
3. If フレームの開始で渡された viewport の幅か高さが 1 より小さい, then the 安全な API shall 誤りを返す。
4. If Tick に渡された経過秒が負か、有限でない, then the 安全な API shall 誤りを返し、パペットを進めない。
5. When 利用者が命令の窓を開くとき, the 安全な API shall 利用者が渡した関数を呼び、描画の命令の列と共有バッファを借用で渡して、その関数から戻ったら Flush する。
6. The 安全な API shall 命令の列と共有バッファの借用を命令の窓の外へ持ち出すコードを、コンパイルできなくする。
7. While 命令の窓が開いている間, the 安全な API shall プロセスの中のどの Renderer と Puppet へも、パラメータの更新・Tick・読み込み・後始末と、別の命令の窓を受け付けない（コンパイルできない形でもよい）。
8. If 命令の窓の中で利用者のコードが panic した, then the 安全な API shall Flush を済ませてから panic を呼び手へ伝える。
9. Where 利用者が命令の窓の外でも命令と共有バッファを使いたい, the 安全な API shall 窓の中で写しを作る口を出す。
10. When 利用者がパペットの拡大率か平行移動を設定するとき, the 安全な API shall その値を次の Tick から後の描画の命令に反映する。

### Requirement 9: 描画の命令と共有バッファの中身
**Objective:** As a 描く側を作る開発者, I want nicxlive が出した命令とバッファを欠けなく読めること, so that 描画の命令を実行する側（`puppet-d3d11-draw`）が nicxlive の中を読まずに描ける

#### Acceptance Criteria
1. The 安全な API shall 描画の命令を、7 種類（DrawPart・BeginDynamicComposite・EndDynamicComposite・BeginMask・ApplyMask・BeginMaskContent・EndMask）を区別して、nicxlive が出した順のまま返す。
2. The 安全な API shall DrawPart の命令ごとに、モデルの行列・描画の行列・回転・色（tint と screen）・不透明度・emission の強さ・マスクのしきい値・ブレンドの種類・多段のブレンドの印・emission か bump を持つ印・マスクとして描く印・描ける印・テクスチャの 3 つの枠（albedo・emissive・bump）・原点・頂点と UV と deform の位置・インデックスの列・頂点の数を返す。
3. If テクスチャの枠に実のハンドルが無い（nicxlive の値が 0）, then the 安全な API shall その枠を「無い」として返し、0 を有効なハンドルとして返さない。
4. The 安全な API shall ApplyMask の命令ごとに、相手の種類（Part か Mask）・dodge の印・相手の描画の中身を返し、BeginMask の命令ごとにステンシルを使う印を返す。
5. The 安全な API shall BeginDynamicComposite と EndDynamicComposite の命令ごとに、描き先のテクスチャ・ステンシル・拡大率・回転・自動の拡大の印・元の描き先・元の viewport・描き先の数を返す。
6. The 安全な API shall 共有バッファ（頂点・UV・deform の 3 本）を、単精度の浮動小数点数の列と要素の数で返す。
7. When 利用者が 1 つの命令の頂点・UV・deform を読むとき, the 安全な API shall 位置と間隔の単位を利用者が知らなくても、頂点ごとの値を返す口を出す。
8. The 安全な API の文書 shall 共有バッファの中の位置と間隔の単位を書き、共有バッファをまとめて GPU へ送る利用者が自分で位置を計算できるようにする。
9. When 利用者が描き先の情報を求めるとき, the 安全な API shall 描き先・合成・ブレンドの 3 つのハンドルと viewport の大きさを返し、nicxlive の値が 0 のハンドルを「無い」として返す（固定したコミットでは、ブレンドのハンドルはいつも 0 である）。
10. The 安全な API shall ブレンドの種類を整数のまま返し、種類の読み方を自分では決めない。
11. The 安全な API shall 描画の命令を自分では実行せず、GPU の資源も作らない。

### Requirement 10: パーツの識別
**Objective:** As a 当たり判定を作る開発者, I want 描画の命令がどのパーツの物かを見分けられること, so that `puppet-hit-id` がパーツごとの ID を描き、`surfaces.txt` に書いたパーツの名前と対応づけられる

#### Acceptance Criteria
1. The 安全な API shall DrawPart の命令と、相手がパーツである ApplyMask の命令ごとに、出どころのパーツの番号を返す。
2. When パペットの読み込みが終わったとき, the 安全な API shall パーツの表（番号と名前）を作り終えている。
3. When 利用者がパーツの番号を渡すとき, the 安全な API shall そのパーツの名前を返す。
4. The 安全な API shall パーツの番号を、Puppet の読み込みから後始末まで変えない。
5. When モデルのファイルが全部のノードに UUID を持ち、同じファイルを読み直すとき, the 安全な API shall 同じパーツに同じ番号を返す。
6. If 1 つのモデルに同じ名前のパーツが 2 つ以上在る, then the 安全な API shall パーツの表にそのすべてを、別々の番号で載せる。
7. The shim shall パーツの番号を、nicxlive のソースを変えずに取り出す。
8. The `nicxlive` のクレートの文書 shall `uuid` の欄が無いノードを持つファイルは nicxlive が読み込みを断ることと、欄が数でない（`null` など）ときはノードの種類によって読み込みを断るか、読み込みのたびに変わる番号を付けることを書く。

### Requirement 11: テクスチャのホスト
**Objective:** As a 描く側を作る開発者, I want テクスチャの作成・更新・解放を自分の実装で受けられること, so that nicxlive のテクスチャを自分の GPU の資源として持てる

#### Acceptance Criteria
1. The 安全な API shall テクスチャの作成・更新・解放を、利用者が Renderer の生成のときに渡したホストへ頼む。
2. When nicxlive がテクスチャの作成を求めたとき, the 安全な API shall 幅・高さ・チャネルの数・ミップの段数・format の値・描き先に使う印・ステンシルに使う印をホストへ渡し、ホストが返したハンドルを nicxlive へ返す。
3. When nicxlive がテクスチャの更新を求めたとき, the 安全な API shall ハンドル・画素のバイト列・幅・高さ・チャネルの数をホストへ渡す。
4. When nicxlive がテクスチャの解放を求めたとき, the 安全な API shall ハンドルをホストへ渡す。
5. If ホストがテクスチャの作成か更新に失敗したと返した, then the 安全な API shall きっかけになった操作（パペットの読み込み・フレームの開始・命令の取り出し）から誤りを返す。
6. If ホストの呼び返しの中で panic が起きた, then the 安全な API shall panic を C++ の側へ越えさせず、きっかけになった操作が nicxlive から戻った後で同じ panic を呼び手へ伝える。
7. If ホストの呼び返しの中から、同じスレッドで安全な API が呼ばれた, then the 安全な API shall nicxlive を呼ばずに誤りを返し、デッドロックしない（呼び直すコードがコンパイルできない形でもよい）。
8. The 安全な API の文書 shall ホストが受け取る format の値の範囲・チャネルの数との関係・呼び返しが呼ばれる時点を書く。
9. When 利用者がテクスチャの統計を求めるとき, the 安全な API shall 作成した数・解放した数・今在る数を返す。
10. When ホストがテクスチャの作成か更新に失敗したと返した後, the 安全な API shall その Renderer とそれに属する Puppet への操作を、後始末を除いて誤りで断る。

### Requirement 12: 誤りとログ
**Objective:** As a 安全な API を使う開発者, I want 失敗が `Result` で返り、理由をログで追えること, so that nicxlive の中の失敗でプロセスが落ちず、原因を調べられる

#### Acceptance Criteria
1. The 安全な API shall 失敗しうる操作の結果を `Result` で返す。
2. The 安全な API shall 誤りの種類として、引数の誤り・nicxlive の失敗・C++ の例外・ホストの失敗・呼ぶ順の誤り・表に無い名前を区別できる誤りの型を出す。
3. If nicxlive か shim が失敗を返した, then the 安全な API shall panic せずに誤りを返す。
4. When nicxlive がログの文を出したとき, the 安全な API shall その文を `tracing` の出来事として、決まった出所の名前で流す。
5. When shim が C++ の例外を受け止めたとき, the 安全な API shall 例外の文を `tracing` へ流す。
6. If ログの文が UTF-8 として読めないバイトを含む, then the 安全な API shall 読めないバイトを置き換え文字にして流し、panic しない。
7. While `tracing` の受け手が 1 つも登録されていない間, the 安全な API shall ログを捨て、ほかの動きを変えない。
8. When Tick か命令の取り出しの中で C++ の例外が起きた後, the 安全な API shall その Renderer とそれに属する Puppet への操作を、後始末を除いて誤りで断る。

### Requirement 13: 上流の動きの確かめと文書化
**Objective:** As a 下流の spec を回すセッション, I want brief が「まだ確かめていない」とした nicxlive の動きが確かめてあること, so that 下流が推測でなく確かめた結果に合わせて作れる

#### Acceptance Criteria
1. The この spec shall 次の 7 つを、固定したコミットの nicxlive のコードを読むかテストを書いて確かめ、結果を `nicxlive` のクレートの文書に書く: ⑴ 共有バッファと命令の列のポインタが有効な期間 ⑵ テクスチャの作成で渡る format の値の範囲と、作成の失敗を nicxlive がどう扱うか ⑶ 共有バッファの中の位置と間隔の単位（浮動小数点数の数かバイトか） ⑷ パラメータの範囲の外の値の扱い ⑸ パラメータの `latestInternal` が変わる時点 ⑹ 2 つ以上の Renderer を同時に持ったときに共有のバッファがぶつかるか ⑺ 1 つの Renderer に 2 つ以上の Puppet を読んだときの命令の並び。
2. The この spec shall 確かめた項目ごとに、確かめ方（読んだファイルと行、または書いたテストの名前）を spec の記録に残す。
3. If 確かめた結果が、この要件の安全な API の約束（命令の窓・誤りの扱い・Renderer の数）と合わない, then the この spec の実装 shall 安全な API を結果に合わせ、要件と食い違う点を開発者へ報告する。
4. If ⑹ で、2 つの Renderer にそれぞれ Puppet を読んで順に進めたときに、どちらかの命令・頂点・deform が 1 体だけで進めたときと違うと分かった, then the この spec の実装 shall 先へ進まずに開発者へ報告する（伺かは 2 体を同時に表示するので、パペットのシェルの一揃いが成り立たなくなる）。

### Requirement 14: テスト用のモデルでの照合
**Objective:** As a areka の開発者, I want 開発者が測った数がこのクレートでも再現すること, so that 包みが nicxlive の出す物を欠かさず渡していると分かる

#### Acceptance Criteria
1. When テストが下の表のモデルを読み、パラメータを既定値のまま 1 フレーム進めて命令の窓を開くとき, the 安全な API shall 表のとおりの数を返す。数え方は次のとおり: 「命令」は命令の列の長さ、「DrawPart」「マスクの区間」「DynamicComposite」は DrawPart・BeginMask・BeginDynamicComposite の命令の数、「頂点」は共有バッファの頂点の数、「インデックス」は DrawPart の命令のインデックスの数の合計。

   | モデル | パラメータ | 命令 | DrawPart | 頂点 | インデックス | マスクの区間 | DynamicComposite |
   |---|---|---|---|---|---|---|---|
   | `empty08.inx` | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
   | `ada-static.inx` | 0 | 1 | 1 | 4 | 6 | 0 | 0 |
   | `Arch Chan Model.inp` | 19 | 49 | 39 | 1,974 | 9,741 | 1 | 3 |
   | `Aka.inx` | 34 | 210 | 92 | 3,439 | 18,471 | 28 | 3 |
   | `Midori.inx` | 35 | 220 | 97 | 6,050 | 30,831 | 29 | 3 |

2. When テストが `empty08.inx` を読んで 1 フレーム進めるとき, the 安全な API shall 誤りを返さず、0 件の命令を返す。
3. When テストがパラメータを持つモデルの 1 つのパラメータを既定値から動かして Tick するとき, the 安全な API shall 既定値のままのフレームと違う deform を共有バッファに返す。
4. When テストが DrawPart の命令のテクスチャの枠を読むとき, the 安全な API shall albedo の枠にホストが返したハンドルを返す。
5. When テストがモデルを読んで Renderer を後始末し終えたとき, the テクスチャの統計 shall 作成した数と解放した数が同じである。
6. The テスト shall 表の数を、固定したコミットで測った値として持つ。上の表は `5308152` で測った値なので、実装を始めるときに固定したコミットで数え直し、違う値は差し替えて開発者へ報告する。
7. The テスト shall 一時のファイルをワークツリーの `target` の下だけに作る。
8. The リポジトリ shall テスト用のモデルごとに、出どころ・ライセンス・クレジットを 1 つの文書に書く。Midori と Aka には CC BY 4.0 のクレジット（Design & Rigging: seagetch）を書く。
9. The リポジトリ shall `ada-static.inx` をテストだけに使い、crates.io の包みにも areka の配布物にも入れない。
10. The リポジトリ shall `empty08.inx` だけを git に置き、ほかのモデルは git に置かずに、決めた URL から SHA-256 を確かめて `target` の下へ取り寄せる。SHA-256 はリポジトリの側に固定する。
11. If 取り寄せが要るモデルが手元に無い, then the そのモデルを使うテスト shall 黙って飛ばさずに、取り寄せ方を示して失敗する。
12. The モデルの取り寄せ shall 全体テストの取り寄せの段と、的のビルドの CI の両方から同じ手順で回せる。
13. When 開発者が全体テスト（`tools/test-all.ps1 -Format -License`）を回すとき, the areka のワークスペース shall 2 クレートのテストを含めて緑で終わる。
14. The この spec の設計 shall Arch-chan・`empty08`・`ada-static` の出どころ（URL）とライセンスを確かめて書く。Aka と Midori は `Inochi2D/example-models` から取り寄せる。
15. If 出どころかライセンスを確かめられないモデルが残った, then the この spec shall そのモデルをリポジトリにも取り寄せの一覧にも入れず、開発者へ報告する。
16. When テストが 2 つの Renderer にそれぞれモデルを読み、Renderer を 1 つずつ順に 1 フレーム進めるとき, the 安全な API shall どちらの Renderer にも、1 体だけで進めたときと同じ数の命令と、同じ頂点と deform の値を返す。
17. When テストが 2 つの Renderer の片方の Puppet のパラメータを動かして両方を進めるとき, the 安全な API shall 動かしていない方の Puppet に、動かす前の進め方と同じ deform を返す。
18. When テストが 3 つの Renderer にそれぞれモデルを読んで順に進めるとき, the 安全な API shall どの Renderer にも、1 体だけで進めたときと同じ数の命令を返す。

### Requirement 15: 2 つの的のビルドの CI
**Objective:** As a areka の開発者, I want 2 つの的のビルドが CI で確かめられること, so that 手元に ARM64 の道具が無いセッションの変更でも、通らない的にすぐ気づける

#### Acceptance Criteria
1. The 的のビルドの CI shall x64 の機械で、2 つの的のそれぞれについて `nicxlive-sys` と `nicxlive` をビルドし、テストの実行ファイルをリンクするところまで進める。
2. The 的のビルドの CI shall `x86_64-pc-windows-msvc` の 2 クレートのテスト（構造体の照合・モデルの読み込みと数の照合）を x64 の機械で実行する。
3. The 的のビルドの CI shall `aarch64-pc-windows-msvc` の 2 クレートを ARM64 の Windows の機械でもビルドし、同じテストを実行する。
4. When 的が `aarch64-pc-windows-msvc` のとき, the 的のビルドの CI shall C++ のコンパイルに AVX2 向けの指定が付いていないことを確かめ、付いていれば赤にする。
5. If どれかの的でビルド・リンク・テストのどれかが失敗した, then the 的のビルドの CI shall 赤で終わり、失敗した的と段を示す。
6. When 2 クレートのファイルか、的のビルドの CI の定義を変える PR が開かれるか更新されたとき, the 的のビルドの CI shall 走る。
7. When 開発者が GitHub の Actions の画面から手で起動したとき, the 的のビルドの CI shall 走る。
8. The 的のビルドの CI shall crates.io へ何も出さず、リポジトリへ書き込む権限を持たない。
9. The この spec shall 的のビルドの CI のすべてのジョブが緑で終わったことを完了の条件にし、完了のマージはその緑を待つ。
10. The 的のビルドの CI shall 2 つの MSVC の的のそれぞれで、`crt-static` を指定したビルドとリンクも確かめる。
11. The 的のビルドの CI shall Linux の機械で `x86_64-unknown-linux-gnu` の 2 クレートをビルドし、テストを実行する。
12. The `.kiro/steering/tech.md` の GitHub Actions の方針 shall PR で 2 クレートのテストを回す CI がこの 1 つであることと、走る条件を書く。
13. The `/kiro-complete` の手順（`.claude/skills/kiro-complete/SKILL.md` と `.kiro/steering/workflow.md`） shall 今のブランチの PR が既に在れば使い回し、その PR で的のビルドの CI が走っていれば、そのジョブの全部が緑になるまでマージしない。ほかの CI（`pr-check.yml`・`manual.yml`）は待つ相手にしない。
14. If 完了の PR の的のビルドの CI が赤で終わった, then the `/kiro-complete` の手順 shall マージせずに止まり、赤のジョブを報告する。

### Requirement 16: crates.io への公開の段への追加
**Objective:** As a areka の開発者, I want リリースのたびに 2 クレートがほかのライブラリと一緒に crates.io へ出ること, so that 手元から版を出す手間が増えない

#### Acceptance Criteria
1. The 公開前の確認の道具（`tools/crates-io.ps1`） shall 公開する一覧を `dola`・`wintf`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` の 5 つにする。
2. The `nicxlive-sys` と `nicxlive` shall 公開前の確認の道具の判定「一覧」「欄」「版」「大きさ」をすべて通る。
3. The 公開前の確認の道具 shall 自分の検査（較正）を、公開する一覧が 5 つになった後も緑で通す。
4. The 公開前の確認の道具 shall 出す順（`nicxlive-sys` を `nicxlive` より前）を手で並べず、cargo に決めさせる今の形を保つ。
5. When 公開前の確認の道具が `-Verify` で回るとき, the 公開前の確認の道具 shall 2 クレートを、包みの中身だけから組み立てられることを確かめる。
6. The 公開の段（`.github/workflows/crates-io.yml`） shall 5 つのクレートを扱い、認証を Trusted Publishing だけにする今の形を保つ。
7. The 公開の段 shall 2 クレートの組み立てに要る前提の道具がその機械に在る状態で回る。
8. The この spec shall spec の間に crates.io へ版を出さず、組み立てまでの確かめに留める。
9. The 手順書（`doc/crates-io-publish.md`） shall 出すクレートが 5 つであること・2 クレートの最初の版の出し方・2 クレートの Trusted Publishing の設定・公開の段の機械に要る前提の道具を書く。
10. The `release` スキルの手順 shall 公開の段と公開後の確かめで 5 つのクレートを扱い、版上げで動かす行が増えるならその行を挙げる。
11. The `.kiro/steering/tech.md` の「crates.io への公開」 shall 出すクレートに 2 つを加え、版上げで動かす行の説明を今の形に合わせる。
12. When 開発者が全体テストを回すとき, the 公開前の確認の段（ネットを使わない形） shall 5 つのクレートで緑になる。
13. The 手順書 shall 2 クレートの最初の版を、この spec が `main` に入った後、次のリリースの前に、開発者が手元から 0.0.1 として出すと書く。
14. When この spec の完了を報告するとき, the 報告 shall 2 クレートの最初の版の公開と Trusted Publishing の設定を開発者に頼む。

### Requirement 17: ライセンスと著作権の表示
**Objective:** As a このクレートを使う人, I want 同梱された物のライセンスと著作権の表示がクレートに入っていること, so that 再配布の条件を守れる

#### Acceptance Criteria
1. The `nicxlive-sys` の包み shall nicxlive の BSD-2-Clause の全文と著作権の表示（Inochi2D Project・nijigenerate Project）を含む。
2. The `nicxlive-sys` の包み shall 同梱した Boost のヘッダーのライセンス（Boost Software License 1.0）の全文と、同梱した stb_image とほかのライブラリのライセンスの表示を含む。
3. The `nicxlive-sys` の `license` の欄 shall 自分のコード（MIT）と同梱した物のライセンスを `AND` でつないだ式にする（`MIT AND Apache-2.0 AND BSD-2-Clause AND BSD-3-Clause AND BSL-1.0 AND HPND-sell-variant`。ほかのライブラリを同梱するなら、そのライセンスも足す）。
4. The `THIRD-PARTY-NOTICES.md` shall nicxlive・Boost・stb_image と、同梱したほかのライブラリの著作権の表示とライセンスを載せる。
5. The この spec shall `deny.toml` と `about.toml` の許可の一覧に `BSD-2-Clause` と `BSL-1.0` を足す（2026-12-23 に開発者が承認した）。`HPND-sell-variant` は、`nicxlive-sys` に限って許可する（2026-12-31 に開発者が承認した）。
6. When 開発者が全体テストを `-License` 付きで回すとき, the ライセンスの段 shall 緑で終わる。
7. The `nicxlive-sys` と `nicxlive` の README shall nicxlive・nijilive・Inochi2D の名前と、元の場所の URL を書く。
8. The `nicxlive` の `license` の欄 shall `MIT` にする。
9. If ライセンスの検査（`cargo deny check`・`cargo about generate`）が、上の 3 つのほかの、許可の一覧に無いライセンスで止まる, then the この spec の実装 shall 一覧を自分では広げず、ライセンスの名と持ち主を開発者へ示して承認を得る。

### Requirement 18: クレートの文書
**Objective:** As a crates.io からこのクレートを使う人, I want README とクレートの文書だけで使い始められること, so that areka のリポジトリの中を読まなくてよい

#### Acceptance Criteria
1. The `nicxlive-sys` の README shall クレートの役割・前提の道具・対応する的・固定したコミット・安全な API は `nicxlive` に在ることを書く。
2. The `nicxlive` の README shall クレートの役割・パペットを読んで 1 フレーム進めて命令を読むまでの最小の例・絵は描かないこと・ライセンスを書く。
3. The `nicxlive` のクレートの文書 shall 1 フレームの手順・命令の窓の決まり・テクスチャのホストの決まり（呼び返しの中から安全な API を呼び直せないこと）・スレッドの決まりを書く。
4. The `nicxlive` の README の例 shall コンパイルが通ることをテストで確かめてある。
5. The `nicxlive` の公開の型と関数 shall それぞれ文書のコメントを持つ。
6. The `nicxlive-sys` と `nicxlive` の README shall 英語で書く。
7. The `nicxlive-sys` と `nicxlive` shall docs.rs で文書が作れる。
## 討議で決めたこと（2026-12-23）

草案が置いた前提を、要件の討議で決めた。決めた内容は本文に反映してある。ここには、決めたことと理由を議題ごとに残す。裏づけの測定とコードの読みは `research.md` に在る。

### 1. 固定するコミット（開発者の指定）
- **決めたこと**: 実装を始める時点の、上流の `main` の最新のコミットに固定する（Requirement 2 の 1・12・13）。草案の前提（`5308152`）は採らない。
- **設計の書き方**: 設計は、設計を書く時点の最新のコミットを読んで書く。2026-12-23 の最新は `b406be4`（2026-12-19）である。
- **分かっていること**: `b406be4` の `CMakeLists.txt` は Boost 1.90 以上・ビルド済みの `Boost::json`・ZLIB・Threads を求める。ソースは `boost/json` を読まないので、上流の `CMakeLists.txt` を使わなければ Boost はヘッダーだけで足りる。zlib は PNG の読み込みが実際に使う。ビルドするソースは 69 本、静的ライブラリは 3 つで、9 本のソースに `/fp:strict` の指定が付く。`b406be4` は Linux で 69 本の構文の検査までを通し、リンクと実行は確かめていない。
- **照合の表**: Requirement 14 の表は `5308152` で測った値である。固定したコミットで数え直す（Requirement 14 の 6）。

### 2. 利用者と机に求める道具
- **決めたこと**: 求めるのは C++20 のコンパイラだけにする。CMake と libclang は求めない（Requirement 3 の 2）。生の束縛は bindgen で作ってリポジトリに置き、検査で食い違いを見る（Requirement 5 の 14〜16）。
- **理由**: brief の「cmake クレート＋ビルドのたびに bindgen」だと、利用者・全体テストを回す机・クラウドのセッションの全部に CMake と libclang が要る。areka は `rusqlite` のために `cc` クレートで C を x64 と ARM64 でビルドしており、同じ道なら机に足す道具が無い。`cc` クレートは `crt-static` の指定を見て CRT を選ぶ。
- **確かめていないこと**: MSVC の 2 つの的で C++ が通るか。最初のタスクで測り、通らなければ止めて報告する（Requirement 3 の 11・Requirement 4 の 3〜5）。
- **引き受けること**: ビルドするソースの一覧とコンパイラの指定を自分で持つ。固定したコミットを上げるたびに、上流の `CMakeLists.txt` と突き合わせる。

### 3. ワークスペースと置き場
- **決めたこと**: areka のワークスペースの一員にし、`crates/nicxlive-sys/` と `crates/nicxlive/` に置く（Requirement 1 の 5・6）。
- **理由**: 公開前の確認の道具・ワークスペースの版・ライセンスの検査がそのまま使える。根の `Cargo.toml` の `members`（`crates/*` の 1 段）を変えずに済む。
- **要る物**: 全体テストを回す机は、新しいワークツリーの最初のビルドで C++ を 1 回ビルドする。`release.yml` は、下流の spec が `areka` から `nicxlive` に依存するまで C++ をビルドしない。

### 4. 上流のソースと Boost の持ち方
- **決めたこと**: 固定したコミットの nicxlive のソース（ビルドに要るフォルダ）と、Boost のヘッダーのうち nicxlive が読む部分を、書き換えずに `nicxlive-sys` のフォルダへ写して置く。git の submodule は使わない（Requirement 2 の 4）。
- **理由**: crates.io の包みはそれだけでビルドできる必要がある。上流は Boost を同梱せず、版の番号つきのリリースも無い。submodule に頼ると、取り寄せていない作業木でワークスペース全体のビルドが止まる。
- **大きさ**: g++ が読んだ Boost のヘッダーは 708 本・4.1 MB、フォルダ単位なら約 2,500 本・21.5 MB である。どちらを選ぶかは設計で決める。

### 5. CRT
- **決めたこと**: Rust の側の指定に合わせ、動的な CRT と静的な CRT の両方でビルドできるようにする（Requirement 3 の 5・10、Requirement 15 の 10）。
- **理由**: 全体テストは Rust の既定（動的な CRT）でビルドする。配布物のビルド（`tools/package.ps1`）は `crt-static` を付け、できた exe が VC++ の実行時の DLL を読むと失敗にする。

### 6. スレッド・Renderer・Puppet の数の約束
- **決めたこと**: ⑴ nicxlive を同時に呼べるスレッドは、プロセスで 1 つ。⑵ Renderer は何個でも作れ、命令の窓はプロセスで同時に 1 つ。⑶ 1 つの Renderer に読める Puppet は 1 つで、2 つ目は誤りで断る（Requirement 6 の 8・10・11、Requirement 8 の 7）。
- **開発者の条件**: 伺かは通常でも 2 体を表示する。2 体以上を同時に扱えないなら、パペットのシェルの一揃いを取り下げる。
- **確かめたこと**: Linux で、`5308152` と `b406be4` の両方について、2 つの Renderer にそれぞれ 1 体を読んで順に進めた。2 体とも、1 体だけで進めたときと同じ命令の数・同じ頂点と deform の値を出した。1 つの Renderer に 2 体を読むと、後から読んだ 1 体の命令しか出なかった（`research.md` の 9.3・9.4）。
- **理由**: 共有バッファ・今の描き先・viewport・時計はプロセスに 1 組で、Renderer ごとの排他では競合を防げない。窓ごとに大きさが違うので、Renderer は窓ごとに分かれる。⑶ の制限は、後で緩めても利用者のコードを壊さない。
- **確かめていないこと**: MSVC での動きと、3 体以上。実装のテストで確かめ、2 体が混ざると分かったら止めて報告する（Requirement 13 の 4、Requirement 14 の 16〜18）。
- **設計で決めたこと（2026-12-23）**: ⑴ は、実行時を 1 つのスレッドに縛る形にした。上流の時計がスレッドごとの変数で、別のスレッドからの Tick は例外になるので、プロセスに 1 つの錠で順に並べる形は作れない。別のスレッドからの Renderer の生成は誤りで断る（Requirement 6 の 8）。

### 7. 命令と共有バッファの借り方
- **決めたこと**: 利用者が渡した関数を呼んで借用を渡し、戻ったら Flush する。窓の外で使う利用者には、窓の中で写しを作る口を出す（Requirement 8 の 5・9）。
- **理由**: Midori は 1 フレームに頂点 6,050・命令 220 を出す。毎フレーム写すと確保が毎フレーム起きる。借用なら、窓の外への持ち出しと Flush の忘れをコンパイルの時点で防げる。

### 8. 下流のための口
- **決めたこと**: DrawPart の命令と、相手がパーツである ApplyMask の命令に、出どころのパーツの番号（nicxlive のノードの UUID）を付ける。番号から名前を引く表を読み込みの直後に作る。メモリからの読み込みを shim と安全な API の両方に出す（Requirement 5 の 13、Requirement 6 の 3、Requirement 10）。
- **理由**: `puppet-hit-id` は番号を GPU へ描き、`surfaces.txt` との対応づけに名前を使う。命令ごとに名前を運ぶと、毎フレームの確保が増える。メモリからの読み込みは、ASCII でないパスのファイルを Rust の側で読んで渡す道にも使える。

### 9. Linux と docs.rs
- **決めたこと**: `x86_64-unknown-linux-gnu` のビルドとテストを CI の門に足す。docs.rs で文書が作れるようにする（Requirement 4 の 6・7、Requirement 15 の 11、Requirement 18 の 7）。
- **理由**: クラウドのセッション（Linux）で 2 クレートのテストを回せる。`5308152` は Linux でビルド・リンク・実行が通ると確かめてある。

### 10. テスト用のモデル
- **決めたこと**: `empty08.inx` だけを git に置く。ほかは URL と SHA-256 をリポジトリに固定して `target` の下へ取り寄せ、無ければテストは失敗する（Requirement 14 の 10〜12）。Arch-chan・`empty08`・`ada-static` の出どころとライセンスは設計で確かめ、確かめられない物は入れずに報告する（Requirement 14 の 14・15）。
- **確かめたこと（2026-12-23）**: Aka と Midori は `Inochi2D/example-models`（Git LFS・CC BY 4.0）に在り、`https://media.githubusercontent.com/media/Inochi2D/example-models/main/<名前>.inx` から取り寄せられる。`Aka.inx` は 17,731,911 バイト（SHA-256 `dbf82ffb86d1c761bca883ad37ec1c47487a447f8104290b459ce60aaee81e0f`）、`Midori.inx` は 20,585,829 バイト（SHA-256 `bfa33997dad3b7b94bca3a0dc61241fd5f2464ed9e3d28381bafc8ad5fcc870a`）。
- **表の数え方**: `5308152` で Aka と Midori を測り、表の数が再現した。「頂点」は共有バッファの頂点の数である（DrawPart の頂点の数の合計は Aka 3,939・Midori 6,360 で、表と合わない）。測った条件は、パラメータを既定値のまま、経過秒 1/60 で 1 フレーム目。

### 11. 的のビルドの CI
- **決めたこと**: 2 クレートのファイルか CI の定義を変える PR と、手での起動で走らせる。ARM64 は、x64 の機械でビルドとリンクを確かめ、ARM64 の機械（`windows-11-arm`）でテストを実行する。i686 は確かめない（areka で 32 ビットなのは古い SHIORI の DLL を動かす補助の exe だけで、パペットを使わない）。完了のマージは緑を待つ（Requirement 15 の 6・7・9・12）。
- **理由**: 新しい workflow は `main` に入るまで手で起動できないので、マージの前に 2 つの的を確かめる道は PR だけである。C++ のビルドは時間が掛かるので、走る範囲を 2 クレートに触る変更に絞る。

### 12. crates.io への最初の公開
- **決めたこと**: この spec の間は出さない。`main` に入った後、次のリリースの前に、開発者が手元から最初の版を出して Trusted Publishing を設定する（Requirement 16 の 8・13・14）。最初の版は名前を取るための 0.0.1 で、中身は `main` の先頭のままにする。その後のリリースからは areka と同じ版を、公開の段が出す（2027-01-01 に開発者が決めた。上流の nicxlive には版の番号が無い）。
- **理由**: crates.io に出した版は消せない。公開する一覧に足したまま何もしないと、次のリリースで公開の段が 1 度止まり、その回は既存の 3 クレートも上がらない。

### 13. ライセンス
- **決めたこと**: `deny.toml` と `about.toml` の許可の一覧に `BSD-2-Clause` と `BSL-1.0` を足す（開発者が承認）。`HPND-sell-variant` は `nicxlive-sys` に限って許す（2026-12-31 に開発者が承認）。`license` の欄は、`nicxlive-sys` を同梱した物を合わせた式に、`nicxlive` を `MIT` にする（Requirement 17 の 3・5・8）。

### 14. 細かい前提
- パペットの拡大率と平行移動・テクスチャの統計・描き先の情報は出す。拡張データ（`njgGetPuppetExtData`）と内蔵アニメーションは出さない。
- AVX2 向けの指定は、どの的でも付けない。
- NaN と無限大は、パラメータの値でも Tick の経過秒でも誤りにする。範囲の外の値は丸めずに nicxlive へ渡す。
- 同じ名前のパラメータは、nicxlive が先に返した方を名前で動かす。
- ホストの panic は C++ へ越えさせずに受け止め、nicxlive から戻った後で同じ panic を続ける。
- ホストがテクスチャの作成に失敗した後、その Renderer は後始末だけを受け付ける（Requirement 11 の 10）。nicxlive は失敗の後も動き続け、命令にホストの物でないハンドルを入れるためである。
- areka のほかのクレートへの依存は、テスト用も含めて 0 にする（Requirement 1 の 2）。
- README は英語で書く（`dola` と同じ）。
- 草案が brief に足した基準は、すべて残す: 同梱の照合と固定したコミットを上げる手順（Requirement 2 の 8〜10）、変わっていなければ C++ を作り直さない（Requirement 3 の 8）、ASCII でないパス（Requirement 6 の 4）、2 軸の片方だけの更新と鍵での更新（Requirement 7 の 5・7）、頂点ごとに読む口（Requirement 9 の 7）、1 つの Renderer に 2 つ以上の Puppet の確かめ（Requirement 13 の ⑺）、README の例のテストと文書のコメント（Requirement 18 の 4・5）。

### 15. 設計の討議で足した基準（2026-12-23）
- 設計の討議で、次の基準を足すか直した。理由は `design.md` の「設計の討議で決めたこと」に在る。
- Requirement 6 の 13（`close` がホストと統計を返す）、Requirement 9 の 5（EndDynamicComposite にも描き先の情報）、Requirement 10 の 5 と 8（UUID の無いノードの番号）、Requirement 11 の 5 と 10（更新の失敗も作成の失敗と同じに扱う）、Requirement 12 の 8（C++ の例外の後は後始末だけ受ける）、Requirement 15 の 13 と 14（完了の手順が PR を使い回し、的のビルドの CI の緑を待つ）。
