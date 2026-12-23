# Requirements Document

## Project Description (Input)
困っているのは areka の開発者である。nijilive 形式のパペット（`.inp`・`.inx`）をシェルに使いたいが、読み込みと変形を受け持つ C++ のライブラリ nicxlive（nijilive の C++ 移植・BSD-2-Clause）を Rust から呼ぶ道が無い。nicxlive の C API（`core/unity_native.hpp` の `njg*`）は `extern "C"` の中で `enum class` と C++ の型（`Vec2`・`Mat4`）を使うので、bindgen にそのまま通らない。Rust の既存の選択肢（`inox2d`）は MeshGroup・アニメーション・nijilive の拡張を読めない見込みで、nijilive の Rust の束縛は無い。areka には C/C++ をビルドする前例も無い（cc・cmake・bindgen の使用 0）。

変えたいこと: areka に依存しない 2 つのクレート `nicxlive-sys`（C++ のビルド・純粋な C の包み〔shim〕・生の束縛）と `nicxlive`（安全な API）を areka のリポジトリの中に作り、`dola` と同じくリリースのたびに crates.io へ出せる形にする。`cargo build` だけで nicxlive の C++ がビルドされてリンクされ、x64・ARM64・i686 の 3 つの MSVC の的でビルドが通ることを CI で確かめる。Rust から、パペットを読み、パラメータを名前で動かし、Tick し、描画の命令と共有バッファをフレームの窓の中で借りられる。テスト用のモデルで、開発者が測った数（命令・頂点など）が再現する。絵を描くこと・当たり判定・シェルとしての読み込み・キーフレームは下流の spec（`puppet-*`）が受け持つ。詳細は `brief.md`。

## Introduction
この spec は、パペットのシェルの一揃い（`puppet-d3d11-draw`・`puppet-shell`・`puppet-hit-id`・`puppet-keyframe-param`・`puppet-sample-shell`）がいちばん先に使う土台を作る。作る物は、nicxlive を Rust から使うための 2 つのクレートと、それを 3 つの的でビルドして確かめる CI と、crates.io へ出すための手順である。読み手は開発者と、下流の `puppet-*` を回すセッションと、crates.io からこのクレートを使う人である。

areka が C++ をビルドするのも、crates.io に C++ を含むクレートを出すのも、これが初めてである。この草案は開発者と話す前に書いたので、brief だけでは決まらない点に前提を置いた。前提を置いた箇所には「【前提 Qn】」の印を付け、末尾の「前提と未決の事項」に、置いた前提・理由・代わりの案を番号ごとに書いた。要件の討議でこの番号を使って決める。

この文書で使う言葉:

- **nicxlive**: 上流の C++ のライブラリ（https://github.com/nijigenerate/nicxlive ）。
- **shim**: nicxlive の口を純粋な C の形で出し直す薄い包み（`nicxlive-sys` の中に在る C++ のコードと C のヘッダー）。
- **生の束縛**: shim のヘッダーから作った Rust の `extern "C"` の宣言（`nicxlive-sys` が出す）。
- **安全な API**: `nicxlive` クレートが出す、`unsafe` を書かずに使える API。
- **ホスト**: 安全な API を使う側のプログラム。テクスチャを実際に作る。
- **的**: Rust のビルドの相手（target）。この spec では `x86_64-pc-windows-msvc`・`aarch64-pc-windows-msvc`・`i686-pc-windows-msvc` の 3 つを「3 つの的」と呼ぶ。
- **命令の窓**: 1 フレームの中で、描画の命令を取り出してから Flush するまでの区間。命令と共有バッファはこの区間でだけ読める。
- **固定したコミット**: `nicxlive-sys` がビルドする nicxlive の 1 つのコミット【前提 Q1】。

## Boundary Context
- **In scope**:
  - 2 つのクレート `nicxlive-sys`・`nicxlive` と、そのビルド（`build.rs`）・shim・生の束縛・安全な API。
  - nicxlive のソースと Boost のヘッダーの持ち方（固定・同梱・照合）。
  - 安全な API の範囲: 実行時の初期化と終了・Renderer・パペットの読み込み（ファイルとメモリ）・パラメータの表と更新・Tick・描画の命令と共有バッファの読み取り・描き先の情報・パーツの識別・テクスチャのホスト・誤りとログ。
  - brief の「まだ確かめていないこと」を確かめて、クレートの文書に書くこと。
  - テスト用のモデル 5 つでの読み込みと数の照合、モデルのライセンスの扱い。
  - 3 つの的のビルドを確かめる CI。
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
  - crates.io の Trusted Publishing の設定と、最初の版を出す操作そのもの（開発者のログインが要る。手順書に書き、開発者に頼む）【前提 Q13】。
  - MSVC でない的（Linux・macOS・Windows の gnu）での動きの約束【前提 Q6】。
- **Adjacent expectations**:
  - 下流の `puppet-d3d11-draw` は、この spec の安全な API から描画の命令・共有バッファ・描き先の情報を読み、テクスチャのホストを実装する。命令をどう描くかはこの spec が決めない。
  - 下流の `puppet-shell` と `puppet-keyframe-param` は、パラメータを名前で引く表を使う。`puppet-keyframe-param` は 2 軸のパラメータを軸ごとに動かすので、安全な API は片方の軸だけの更新を受ける。範囲の外の値の扱いは、この spec が確かめて文書に書いた結果に下流が合わせる。
  - 下流の `puppet-hit-id` は、描画の命令ごとのパーツの番号と、番号から名前を引く表を使う。
  - 下流の `puppet-sample-shell` は、この spec のテストと同じモデル Midori を使う。大きいモデルの置き方はこの spec が決め、`puppet-sample-shell` がそれに揃える【前提 Q11】。
  - crates.io の公開の段は今 `wintf`・`dola`・`wintf-winmsg-executor` の 3 つを出している。この spec は一覧に 2 つを足すだけで、認証の形（Trusted Publishing だけ）と、ほかの 3 つの出し方は変えない。
  - 全体テスト（`tools/test-all.ps1`）は、2 クレートがワークスペースの一員になると C++ のビルドを含むようになる【前提 Q2】。Release を作る CI（`release.yml`）は `areka`・`areka-mcp-bridge`・`areka-shiori-host` だけをビルドするので、下流の spec が `areka` から `nicxlive` に依存するまで C++ をビルドしない。要る道具が増えるなら、この spec がその道具を文書に書く。

## Requirements

### Requirement 1: クレートの構成と独立性
**Objective:** As a nijilive のパペットを Rust から使いたい開発者, I want nicxlive の包みが areka から独立した 2 つのクレートで在ること, so that areka の外でも使え、生の束縛と安全な API を分けて選べる

#### Acceptance Criteria
1. The areka のリポジトリ shall クレート `nicxlive-sys`（ビルド・shim・生の束縛）と `nicxlive`（安全な API）を持つ。
2. The `nicxlive-sys` と `nicxlive` shall crates.io に出る形で、areka のワークスペースのほかのクレート（`wintf`・`dola`・`areka-*`・テスト用の `*-kit`）への依存を、どの種類の依存にも持たない。
3. The `nicxlive` shall nicxlive のネイティブのコードを `nicxlive-sys` だけを通して使う。
4. The `nicxlive-sys` shall ネイティブのライブラリの名前 `nicxlive` を cargo に届け出て、同じライブラリをリンクする別のクレートが同じ依存の木に入ったときに cargo がビルドを断るようにする。
5. The areka のワークスペース shall 2 クレートを一員として組み、版としてワークスペースの版を使わせる【前提 Q2】。
6. The 2 クレート shall `crates/nicxlive-sys/` と `crates/nicxlive/` に在る【前提 Q3】。
7. The この spec shall areka のほかのクレートの依存に `nicxlive-sys`・`nicxlive` を足さない。
8. The この spec shall 外部のクレートとライブラリをフォークせず、`[patch]` も使わない。

### Requirement 2: 上流のソースの固定と同梱
**Objective:** As a このクレートを使う人, I want どの nicxlive をビルドしているかが 1 つに決まり、取り寄せが要らないこと, so that 同じ版のクレートからいつも同じ物ができ、ネットの無い所でもビルドできる

#### Acceptance Criteria
1. The `nicxlive-sys` shall nicxlive の 1 つのコミットに固定したソースをビルドする【前提 Q1: コミット `5308152`】。
2. The `nicxlive-sys` shall 固定したコミットの番号と、同梱した Boost の版を、README とクレートの文書に書く。
3. The `nicxlive-sys` shall nicxlive のソースを、固定したコミットの物と 1 字違わないまま使う（書き換えない・パッチを当てない）。
4. The `nicxlive-sys` の包み（crates.io に出る `.crate`） shall ビルドに要る nicxlive のソース・Boost のヘッダー・nicxlive が同梱する stb_image を含む【前提 Q4】。
5. While `nicxlive-sys` をビルドしている間, the `nicxlive-sys` shall ネットへ出ない。
6. The `nicxlive-sys` と `nicxlive` の包み shall それぞれ圧縮後 10 MB（crates.io の上限）以下に収まる。
7. The `nicxlive-sys` と `nicxlive` の包み shall テスト用のモデルを含まない。
8. When 開発者が同梱の照合を回すとき, the 照合 shall 同梱した nicxlive のソースが固定したコミットの物と、同梱した Boost のヘッダーが決めた版の物と 1 字違わないことを確かめ、違うファイルが在れば名前を示して赤にする。
9. The 同梱の照合 shall 全体テストに入れるときは、ネットを使わない形で回る。
10. The `nicxlive-sys` の文書 shall 固定したコミットを上げる手順（ソースの入れ替え・同梱の照合・テスト用のモデルの数の数え直し）を書く。

### Requirement 3: `cargo build` でのビルドとリンク
**Objective:** As a このクレートを使う人, I want `cargo build` だけで C++ がビルドされてリンクされること, so that C++ のビルドの手順を自分で踏まなくてよい

#### Acceptance Criteria
1. When 利用者が前提の道具のそろった機械で、`nicxlive` に依存するクレートを `cargo build` するとき, the `nicxlive-sys` shall nicxlive と shim をビルドし、利用者の成果物へ静的にリンクする。利用者にほかの手作業を求めない。
2. The `nicxlive-sys` shall 前提の道具の名前と要る版を README に書く。Boost は前提の道具に入れない【前提 Q4】。libclang を入れるかは【前提 Q5】で決める。
3. If 前提の道具が見つからない, then the `nicxlive-sys` shall 足りない道具の名前を示してビルドを失敗させる。
4. The `nicxlive` を使ってビルドした実行ファイル shall 実行時に nicxlive の DLL を要らない。
5. The `nicxlive-sys` shall C++ の側の CRT を、Rust の MSVC の的の既定（動的にリンクするリリース版の CRT）にそろえ、cargo のプロファイルがデバッグでもリリースでも同じ CRT を使う。
6. The `nicxlive-sys` shall nicxlive の側のテストの実行ファイルと共有ライブラリを作らない。
7. The `nicxlive-sys` shall どの的でも、AVX2 向けのコンパイルの指定を付けない【前提 Q15】。
8. When ソースもビルドの設定も変わっていない状態でもう一度 `cargo build` するとき, the `nicxlive-sys` shall C++ を作り直さない。
9. The `nicxlive-sys` shall ビルドの生成物と中間のファイルを cargo の出力の置き場（`target` の下）だけに置き、ソースの木には書かない。

### Requirement 4: 3 つの的とクロスコンパイル
**Objective:** As a areka の開発者, I want 2 クレートが areka の配る的のすべてでビルドできること, so that 下流の spec が x64 でも ARM64 でも i686 の補助の exe でも同じクレートを使える

#### Acceptance Criteria
1. The `nicxlive-sys` と `nicxlive` shall `x86_64-pc-windows-msvc`・`aarch64-pc-windows-msvc`・`i686-pc-windows-msvc` の 3 つの的で、ビルドとリンクが通る。
2. When 利用者が x64 の機械で `--target aarch64-pc-windows-msvc` か `--target i686-pc-windows-msvc` を指定してビルドするとき, the `nicxlive-sys` shall C++ を指定の的に向けてビルドし、リンクする。
3. The この spec の実装 shall 3 つの的でのビルドとリンクの確かめを、安全な API を作る作業より前に行う。
4. If 3 つの的のどれかがビルドかリンクに失敗した, then the この spec の実装 shall ビルドの設定か shim の側で直し方を探し、nicxlive のソースは変えない。
5. If 3 つの的のどれかが nicxlive のソースを変えずには通らないと分かった, then the この spec の実装 shall 先へ進まずに、的・誤りの文・試した直し方を開発者へ報告する。
6. The `nicxlive-sys` と `nicxlive` の README shall 対応する的が 3 つの MSVC の的であることと、ほかの的の扱いを書く【前提 Q6】。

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
13. The shim shall 次の操作の口を出す: 実行時の初期化と終了・Renderer の生成と破棄・パペットのファイルからの読み込み・パペットのメモリからの読み込み・パペットの後始末・パラメータの一覧・パラメータの更新・パペットの拡大率と平行移動・フレームの開始・Tick・描画の命令の取り出し・共有バッファの取り出し・描き先の情報・Flush・テクスチャの統計・ログの呼び返しの設定・パーツの一覧【前提 Q7・Q9】。
14. The 生の束縛 shall shim のヘッダーから bindgen で作った物で、ヘッダーと食い違えば検査かビルドが失敗する【前提 Q5】。

### Requirement 6: Renderer と Puppet の寿命
**Objective:** As a 安全な API を使う開発者, I want Renderer と Puppet が値を手放すだけで後始末されること, so that 後始末の呼び忘れと順の誤りでプロセスが落ちない

#### Acceptance Criteria
1. When 利用者が viewport の大きさとテクスチャのホストを渡して Renderer を作るとき, the 安全な API shall nicxlive の実行時を初期化済みにしたうえで Renderer を返す。
2. When 利用者がファイルのパスを渡してパペット（`.inp`・`.inx`）を読むとき, the 安全な API shall 読み込んだ Puppet を返す。
3. When 利用者がパペットのファイルの中身のバイト列を渡して読むとき, the 安全な API shall 読み込んだ Puppet を返す【前提 Q7】。
4. When パペットのファイルのパスに ASCII でない文字（日本語のフォルダ名など）が含まれるとき, the 安全な API shall そのパペットを読める。
5. If パペットを読めない（ファイルが無い・中身が壊れている・対応しない形式）, then the 安全な API shall 誤りを返し、panic せず、その読み込みの途中でホストに作らせたテクスチャをすべて解放させる。
6. When 利用者が Puppet か Renderer を手放すとき, the 安全な API shall 利用者が後始末の関数を呼ばなくても、nicxlive の側を後始末する。
7. The 安全な API shall Puppet → Renderer → 実行時の終了の順で後始末し、利用者がどの順で値を手放してもこの順を保つ（順を破るコードがコンパイルできない形でもよい）。
8. The 安全な API shall Renderer とそれに属する Puppet を 2 つのスレッドから同時に使うコードを、コンパイルできなくする。
9. When Renderer の後始末が終わったとき, the 安全な API shall その Renderer がホストに作らせたテクスチャをすべて解放させ終えている。
10. Where nicxlive が 2 つ以上の Renderer を同時に持てる作りである, the 安全な API shall Renderer どうしの命令・共有バッファ・テクスチャを混ぜない。
11. If nicxlive の作りで 2 つの Renderer が共有のバッファを取り合うと分かった, then the 安全な API shall 2 つ目の Renderer の生成を誤りで断り、その制限をクレートの文書に書く。
12. If Renderer の生成で渡された viewport の幅か高さが 1 より小さい, then the 安全な API shall 誤りを返し、Renderer を作らない。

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
8. If 渡された値が有限でない（NaN・無限大）, then the 安全な API shall 誤りを返し、その値を nicxlive へ渡さない【前提 Q15】。
9. When 渡された値が最小値から最大値の範囲の外に在るとき, the 安全な API shall 値を自分では丸めずに nicxlive へ渡し、nicxlive がその値をどう扱うかをクレートの文書に書く【前提 Q10】。
10. When 利用者が 1 つのフレームの中で同じパラメータを 2 回以上動かすとき, the 安全な API shall 最後の値を Tick に反映する。
11. When 利用者がパラメータの今の値を読むとき, the 安全な API shall nicxlive の持つ値を返し、その値が変わる時点をクレートの文書に書く。
12. If 1 つのモデルに同じ名前のパラメータが 2 つ以上在る, then the 安全な API shall 名前での更新を nicxlive が先に返した方へ当て、すべてのパラメータを列挙と鍵で扱えるままにする【前提 Q15】。

### Requirement 8: フレームの進行と命令の窓
**Objective:** As a 安全な API を使う開発者, I want 1 フレームの手順を誤らずに踏めること, so that 命令と共有バッファを、nicxlive が有効と保証する間だけ読める

#### Acceptance Criteria
1. The 安全な API shall 1 フレームを「フレームの開始（viewport の大きさ）→ パラメータの更新（0 回以上）→ Tick（経過秒）→ 描画の命令の取り出し → 命令と共有バッファの読み取り → Flush」の順で進める口を出す。
2. If 利用者がこの順を外して呼んだ, then the 安全な API shall nicxlive を呼ばずに誤りを返す（順を外すコードがコンパイルできない形でもよい）。
3. If フレームの開始で渡された viewport の幅か高さが 1 より小さい, then the 安全な API shall 誤りを返す。
4. If Tick に渡された経過秒が負か、有限でない, then the 安全な API shall 誤りを返し、パペットを進めない。
5. When 利用者が命令の窓を開くとき, the 安全な API shall 描画の命令の列と共有バッファを借用で渡し、窓を閉じるときに Flush する【前提 Q8: 利用者の関数を呼ぶ形】。
6. The 安全な API shall 命令の列と共有バッファの借用を命令の窓の外へ持ち出すコードを、コンパイルできなくする。
7. While 命令の窓が開いている間, the 安全な API shall その Renderer と Puppet へのパラメータの更新・Tick・読み込み・後始末を受け付けない（コンパイルできない形でもよい）。
8. If 命令の窓の中で利用者のコードが panic した, then the 安全な API shall Flush を済ませてから panic を呼び手へ伝える。
9. Where 利用者が命令の窓の外でも命令と共有バッファを使いたい, the 安全な API shall 窓の中で写しを作る口を出す。
10. When 利用者がパペットの拡大率か平行移動を設定するとき, the 安全な API shall その値を次の Tick から後の描画の命令に反映する【前提 Q9】。

### Requirement 9: 描画の命令と共有バッファの中身
**Objective:** As a 描く側を作る開発者, I want nicxlive が出した命令とバッファを欠けなく読めること, so that 描画の命令を実行する側（`puppet-d3d11-draw`）が nicxlive の中を読まずに描ける

#### Acceptance Criteria
1. The 安全な API shall 描画の命令を、7 種類（DrawPart・BeginDynamicComposite・EndDynamicComposite・BeginMask・ApplyMask・BeginMaskContent・EndMask）を区別して、nicxlive が出した順のまま返す。
2. The 安全な API shall DrawPart の命令ごとに、モデルの行列・描画の行列・回転・色（tint と screen）・不透明度・emission の強さ・マスクのしきい値・ブレンドの種類・多段のブレンドの印・emission か bump を持つ印・マスクとして描く印・描ける印・テクスチャの 3 つの枠（albedo・emissive・bump）・原点・頂点と UV と deform の位置・インデックスの列・頂点の数を返す。
3. If テクスチャの枠に実のハンドルが無い（nicxlive の値が 0）, then the 安全な API shall その枠を「無い」として返し、0 を有効なハンドルとして返さない。
4. The 安全な API shall ApplyMask の命令ごとに、相手の種類（Part か Mask）・dodge の印・相手の描画の中身を返し、BeginMask の命令ごとにステンシルを使う印を返す。
5. The 安全な API shall BeginDynamicComposite の命令ごとに、描き先のテクスチャ・ステンシル・拡大率・回転・自動の拡大の印・元の描き先・元の viewport・描き先の数を返す。
6. The 安全な API shall 共有バッファ（頂点・UV・deform の 3 本）を、単精度の浮動小数点数の列と要素の数で返す。
7. When 利用者が 1 つの命令の頂点・UV・deform を読むとき, the 安全な API shall 位置と間隔の単位を利用者が知らなくても、頂点ごとの値を返す口を出す。
8. The 安全な API の文書 shall 共有バッファの中の位置と間隔の単位を書き、共有バッファをまとめて GPU へ送る利用者が自分で位置を計算できるようにする。
9. When 利用者が描き先の情報を求めるとき, the 安全な API shall 描き先・合成・ブレンドの 3 つのハンドルと viewport の大きさを返し、nicxlive の値が 0 のハンドルを「無い」として返す（固定したコミットでは、ブレンドのハンドルはいつも 0 である）。
10. The 安全な API shall ブレンドの種類を整数のまま返し、種類の読み方を自分では決めない。
11. The 安全な API shall 描画の命令を自分では実行せず、GPU の資源も作らない。

### Requirement 10: パーツの識別
**Objective:** As a 当たり判定を作る開発者, I want 描画の命令がどのパーツの物かを見分けられること, so that `puppet-hit-id` がパーツごとの ID を描き、`surfaces.txt` に書いたパーツの名前と対応づけられる

#### Acceptance Criteria
1. The 安全な API shall DrawPart の命令ごとに、出どころのパーツの番号を返す【前提 Q7】。
2. When パペットの読み込みが終わったとき, the 安全な API shall パーツの表（番号と名前）を作り終えている。
3. When 利用者がパーツの番号を渡すとき, the 安全な API shall そのパーツの名前を返す。
4. The 安全な API shall パーツの番号を、Puppet の読み込みから後始末まで変えない。
5. When 同じモデルのファイルを読み直すとき, the 安全な API shall 同じパーツに同じ番号を返す。
6. If 1 つのモデルに同じ名前のパーツが 2 つ以上在る, then the 安全な API shall パーツの表にそのすべてを、別々の番号で載せる。
7. The shim shall パーツの番号を、nicxlive のソースを変えずに取り出す。

### Requirement 11: テクスチャのホスト
**Objective:** As a 描く側を作る開発者, I want テクスチャの作成・更新・解放を自分の実装で受けられること, so that nicxlive のテクスチャを自分の GPU の資源として持てる

#### Acceptance Criteria
1. The 安全な API shall テクスチャの作成・更新・解放を、利用者が Renderer の生成のときに渡したホストへ頼む。
2. When nicxlive がテクスチャの作成を求めたとき, the 安全な API shall 幅・高さ・チャネルの数・ミップの段数・format の値・描き先に使う印・ステンシルに使う印をホストへ渡し、ホストが返したハンドルを nicxlive へ返す。
3. When nicxlive がテクスチャの更新を求めたとき, the 安全な API shall ハンドル・画素のバイト列・幅・高さ・チャネルの数をホストへ渡す。
4. When nicxlive がテクスチャの解放を求めたとき, the 安全な API shall ハンドルをホストへ渡す。
5. If ホストがテクスチャの作成に失敗したと返した, then the 安全な API shall きっかけになった操作（パペットの読み込み・フレームの開始）から誤りを返す。
6. If ホストの呼び返しの中で panic が起きた, then the 安全な API shall panic を C++ の側へ越えさせず、きっかけになった操作が nicxlive から戻った後で同じ panic を呼び手へ伝える【前提 Q15】。
7. If ホストの呼び返しの中から、同じスレッドで安全な API が呼ばれた, then the 安全な API shall nicxlive を呼ばずに誤りを返し、デッドロックしない（呼び直すコードがコンパイルできない形でもよい）。
8. The 安全な API の文書 shall ホストが受け取る format の値の範囲・チャネルの数との関係・呼び返しが呼ばれる時点を書く。
9. When 利用者がテクスチャの統計を求めるとき, the 安全な API shall 作成した数・解放した数・今在る数を返す【前提 Q9】。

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

### Requirement 13: 上流の動きの確かめと文書化
**Objective:** As a 下流の spec を回すセッション, I want brief が「まだ確かめていない」とした nicxlive の動きが確かめてあること, so that 下流が推測でなく確かめた結果に合わせて作れる

#### Acceptance Criteria
1. The この spec shall 次の 7 つを、固定したコミットの nicxlive のコードを読むかテストを書いて確かめ、結果を `nicxlive` のクレートの文書に書く: ⑴ 共有バッファと命令の列のポインタが有効な期間 ⑵ テクスチャの作成で渡る format の値の範囲と、作成の失敗を nicxlive がどう扱うか ⑶ 共有バッファの中の位置と間隔の単位（浮動小数点数の数かバイトか） ⑷ パラメータの範囲の外の値の扱い ⑸ パラメータの `latestInternal` が変わる時点 ⑹ 2 つ以上の Renderer を同時に持ったときに共有のバッファがぶつかるか ⑺ 1 つの Renderer に 2 つ以上の Puppet を読んだときの命令の並び。
2. The この spec shall 確かめた項目ごとに、確かめ方（読んだファイルと行、または書いたテストの名前）を spec の記録に残す。
3. If 確かめた結果が、この要件の安全な API の約束（命令の窓・誤りの扱い・Renderer の数）と合わない, then the この spec の実装 shall 安全な API を結果に合わせ、要件と食い違う点を開発者へ報告する。
4. If ⑺ で 1 つの Renderer に 2 つ以上の Puppet を読めないと分かった, then the 安全な API shall 2 つ目の読み込みを誤りで断り、その制限をクレートの文書に書く。

### Requirement 14: テスト用のモデルでの照合
**Objective:** As a areka の開発者, I want 開発者が測った数がこのクレートでも再現すること, so that 包みが nicxlive の出す物を欠かさず渡していると分かる

#### Acceptance Criteria
1. When テストが下の表のモデルを読み、パラメータを既定値のまま 1 フレーム進めて命令の窓を開くとき, the 安全な API shall 表のとおりの数を返す【前提 Q10】。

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
6. The テスト shall 表の数を、固定したコミットで測った値として持ち、固定したコミットを上げたときは数え直した値に差し替える。
7. The テスト shall 一時のファイルをワークツリーの `target` の下だけに作る。
8. The リポジトリ shall テスト用のモデルごとに、出どころ・ライセンス・クレジットを 1 つの文書に書く。Midori と Aka には CC BY 4.0 のクレジット（Design & Rigging: seagetch）を書く。
9. The リポジトリ shall `ada-static.inx` をテストだけに使い、crates.io の包みにも areka の配布物にも入れない。
10. The リポジトリ shall 大きいモデル（Arch-chan・Aka・Midori）を git に置かず、決めた URL から SHA-256 を確かめて `target` の下へ取り寄せる【前提 Q11】。
11. If 取り寄せが要るモデルが手元に無い, then the そのモデルを使うテスト shall 黙って飛ばさずに、取り寄せ方を示して失敗する【前提 Q11】。
12. The モデルの取り寄せ shall 全体テストの取り寄せの段と、的のビルドの CI の両方から同じ手順で回せる【前提 Q11】。
13. When 開発者が全体テスト（`tools/test-all.ps1 -Format -License`）を回すとき, the areka のワークスペース shall 2 クレートのテストを含めて緑で終わる【前提 Q2】。

### Requirement 15: 3 つの的のビルドの CI
**Objective:** As a areka の開発者, I want 3 つの的のビルドが CI で確かめられること, so that 手元に ARM64 の道具が無いセッションの変更でも、通らない的にすぐ気づける

#### Acceptance Criteria
1. The 的のビルドの CI shall x64 の機械で、3 つの的のそれぞれについて `nicxlive-sys` と `nicxlive` をビルドし、テストの実行ファイルをリンクするところまで進める。
2. When 的が x64 の機械で動かせる（`x86_64-pc-windows-msvc`・`i686-pc-windows-msvc`）とき, the 的のビルドの CI shall 2 クレートのテスト（構造体の照合・モデルの読み込みと数の照合）を実行する。
3. When 的が x64 の機械で動かせない（`aarch64-pc-windows-msvc`）とき, the 的のビルドの CI shall ビルドとリンクが通ることまでを門にする。
4. When 的が `aarch64-pc-windows-msvc` のとき, the 的のビルドの CI shall C++ のコンパイルに AVX2 向けの指定が付いていないことを確かめ、付いていれば赤にする。
5. If どれかの的でビルド・リンク・テストのどれかが失敗した, then the 的のビルドの CI shall 赤で終わり、失敗した的と段を示す。
6. When 2 クレートのファイルか、的のビルドの CI の定義を変える PR が開かれるか更新されたとき, the 的のビルドの CI shall 走る【前提 Q12】。
7. When 開発者が GitHub の Actions の画面から手で起動したとき, the 的のビルドの CI shall 走る。
8. The 的のビルドの CI shall crates.io へ何も出さず、リポジトリへ書き込む権限を持たない。
9. The この spec shall 的のビルドの CI が 3 つの的で緑に終わったことを、完了の条件にする。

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
8. The この spec shall spec の間に crates.io へ版を出さず、組み立てまでの確かめに留める【前提 Q13】。
9. The 手順書（`doc/crates-io-publish.md`） shall 出すクレートが 5 つであること・2 クレートの最初の版の出し方・2 クレートの Trusted Publishing の設定・公開の段の機械に要る前提の道具を書く。
10. The `release` スキルの手順 shall 公開の段と公開後の確かめで 5 つのクレートを扱い、版上げで動かす行が増えるならその行を挙げる。
11. The `.kiro/steering/tech.md` の「crates.io への公開」 shall 出すクレートに 2 つを加え、版上げで動かす行の説明を今の形に合わせる。
12. When 開発者が全体テストを回すとき, the 公開前の確認の段（ネットを使わない形） shall 5 つのクレートで緑になる。

### Requirement 17: ライセンスと著作権の表示
**Objective:** As a このクレートを使う人, I want 同梱された物のライセンスと著作権の表示がクレートに入っていること, so that 再配布の条件を守れる

#### Acceptance Criteria
1. The `nicxlive-sys` の包み shall nicxlive の BSD-2-Clause の全文と著作権の表示（Inochi2D Project・nijigenerate Project）を含む。
2. The `nicxlive-sys` の包み shall 同梱した Boost のヘッダーのライセンス（Boost Software License 1.0）の全文と、同梱した stb_image のライセンスの表示を含む。
3. The `nicxlive-sys` と `nicxlive` の `license` の欄 shall 包みに入る物のライセンスを表す【前提 Q14】。
4. The `THIRD-PARTY-NOTICES.md` shall nicxlive・Boost・stb_image の著作権の表示とライセンスを載せる。
5. If ライセンスの検査（`cargo deny check`・`cargo about generate`）が、許可の一覧に無いライセンスで止まる, then the この spec の実装 shall 一覧を自分では広げず、ライセンスの名と持ち主を開発者へ示して承認を得る【前提 Q14】。
6. When 開発者が全体テストを `-License` 付きで回すとき, the ライセンスの段 shall 緑で終わる。
7. The `nicxlive-sys` と `nicxlive` の README shall nicxlive・nijilive・Inochi2D の名前と、元の場所の URL を書く。

### Requirement 18: クレートの文書
**Objective:** As a crates.io からこのクレートを使う人, I want README とクレートの文書だけで使い始められること, so that areka のリポジトリの中を読まなくてよい

#### Acceptance Criteria
1. The `nicxlive-sys` の README shall クレートの役割・前提の道具・対応する的・固定したコミット・安全な API は `nicxlive` に在ることを書く。
2. The `nicxlive` の README shall クレートの役割・パペットを読んで 1 フレーム進めて命令を読むまでの最小の例・絵は描かないこと・ライセンスを書く。
3. The `nicxlive` のクレートの文書 shall 1 フレームの手順・命令の窓の決まり・テクスチャのホストの決まり（呼び返しの中から安全な API を呼び直せないこと）・スレッドの決まりを書く。
4. The `nicxlive` の README の例 shall コンパイルが通ることをテストで確かめてある。
5. The `nicxlive` の公開の型と関数 shall それぞれ文書のコメントを持つ。

## 前提と未決の事項（要件の討議で決める）

この草案が置いた前提を番号ごとに書く。本文の「【前提 Qn】」はこの番号を指す。

### Q1. 固定するコミット
- **前提**: `5308152`（2026-10-24）に固定する。
- **理由**: brief の実測の表と確かめた事実はこのコミットの物である。このコミットは Boost のヘッダー（1.70 以上）だけで足りる。
- **代わりの案**: 新しい `main`（`b406be4`・2026-12-19）。`CMakeLists.txt` が Boost 1.90 以上・ビルド済みの `Boost::json`・ZLIB・Threads を要る。zlib は PNG の読み込み（`core/imagefmt/png.cpp`）が実際に使うので、リンクが増える。ビルドするソースは 35 本から 69 本に、静的ライブラリは 1 つから 3 つに増える。`5308152` との差は 244 ファイル（+33,017 行・−3,733 行）で、寿命・テクスチャ・MeshGroup の変形の直しを含む。選ぶなら表の数を数え直す。
- **この草案を書くときに確かめたこと（2026-12-23）**: `b406be4` の木を「boost json」（大文字と小文字を区別しない）で探すと、当たるのは `CMakeLists.txt` だけで、ソースとヘッダーには `Boost.JSON` の読み込みが見つからなかった。Boost の読み込みは 2 つのコミットとも `property_tree`（2 か所）と `qvm`（2 か所）だけである。設計の段でもう一度確かめる。C API のヘッダーの差は `njgGetGcHeapSize` が消えた 1 か所で、この spec は使わない。

### Q2. areka のワークスペースの一員にするか
- **前提**: 一員にする。
- **理由**: brief の「触るファイル」が根の `Cargo.lock` と `THIRD-PARTY-NOTICES.md` を挙げている。公開前の確認の道具（`cargo metadata --no-deps` でワークスペースを読む）・ワークスペースの版・ライセンスの検査は、ワークスペースの一員を相手にしている（`dola` と同じ扱い）。下流の `puppet-*` が areka から `nicxlive` に依存すれば、areka をビルドする机はどのみち C++ をビルドする。
- **代わりの案**: ワークスペースの外に置く（根の `exclude`）。全体テストは C++ をビルドしないが、公開前の確認の道具・版の同期・ライセンスの検査を 2 クレートのために別に作ることになる。
- **一員にしたときに要る物**: 全体テストを回すすべての机に、Q5 で決まる前提の道具が要る。`release.yml` の機械は、下流の spec が `areka` から `nicxlive` に依存した時点で要るようになる。ワークツリーごとに `target` が別なので、新しいワークツリーの最初のビルドで C++ を 1 回ビルドする。

### Q3. 置き場
- **前提**: `crates/nicxlive-sys/` と `crates/nicxlive/`（1 段に並べる）。
- **理由**: 根の `Cargo.toml` の `members` は `crates/*` の 1 段だけなので、この置き場なら `members` を変えずに一員になる。
- **代わりの案**: `crates/nicxlive-rs/sys/` と `crates/nicxlive-rs/nicxlive/` に置き、`members` に行を足す。

### Q4. nicxlive のソースと Boost のヘッダーの持ち方
- **前提**: 固定したコミットの nicxlive のソース（ビルドに要るフォルダだけ）と、Boost のヘッダーのうち nicxlive が読む部分を、書き換えずに `nicxlive-sys` のフォルダへ写して置く。git の submodule は使わない。利用者は Boost を別に入れなくてよい。
- **理由**:
  - 上流のやり方（一次資料）: 上流は Boost を同梱せず、機械に入っている Boost を CMake の `find_package` で探す。Windows は vcpkg の `boost-headers:x64-windows`（`BUILD.md`）、CI は apt の `libboost-all-dev` を `Boost_INCLUDE_DIR` で渡す（`.github/workflows/nightly-wasm.yml`）。上流に版の番号つきのリリースは無く、タグは動く `nightly` だけなので、固定はコミットの番号でしかできない。stb_image は上流の木に同梱されている。
  - crates.io の包みはそれだけでビルドできなければならず、Desired Outcome は「`cargo build` 一発」である。利用者に vcpkg を求める形はこれに合わない。
  - areka は 2026-09-20 に submodule へのビルドの依存を外し、submodule を取り寄せていない作業木でも `cargo` が通るようにした（`vendors/pasta`・`tech.md`）。この草案を書いたクラウドのセッションの作業木でも `vendors/pasta` は空だった。submodule に頼ると、取り寄せていない作業木では 2 クレートを含むワークスペースがビルドできなくなる。
  - 大きさ（2026-12-23 の見積もり）: `5308152` の `core`・`fmt`・`utils` は約 100 ファイル・1.2 MB（gzip で約 0.22 MB）。Boost 1.90.0 のヘッダー全体は 185 MB である。g++ 13.3 が実際に読んだヘッダーは 708 本・4.1 MB（gzip で 0.51 MB）で、そのヘッダーの在る 23 フォルダを丸ごと持つと約 2,500 本・21.5 MB（gzip で 2.0 MB）になる（`research.md` の 2.2）。MSVC が読むヘッダーは g++ と同じにならないので、3 つの的で測り直す。どちらの持ち方でも 10 MB の上限に収まる見込みである。
- **代わりの案**: ⑴ nicxlive を git の submodule でコミットに固定する（リポジトリは軽いが、ワークツリーごとに取り寄せが要る）。⑵ Boost を利用者に入れてもらい、環境変数で場所を受ける（リポジトリは軽いが、「`cargo build` 一発」でなくなる）。

### Q5. bindgen を回す時点（libclang が要る人の範囲）
- **前提**: 要件は「生の束縛は shim のヘッダーから bindgen で作る」までを決め、回す時点は設計で決める。
- **案 A（brief の Approach の読み）**: ビルドのたびに `build.rs` が bindgen を回す。crates.io の利用者と、全体テストを回すすべての机に libclang が要る。
- **案 B（この草案の推奨）**: 束縛を作ってリポジトリに置き、検査でヘッダーとの食い違いを確かめる（areka の Windows の束縛と同じ流儀）。libclang は束縛を作り直す人だけが要る。構造体の大きさと欄の位置は、Requirement 5 の照合が的ごとに守る。
- **決めること**: A か B か。B なら、利用者の前提の道具は C++20 のコンパイラと CMake だけになる。

### Q6. MSVC でない的の扱い
- **前提**: 動きを約束するのは 3 つの MSVC の的だけにする。Linux などは門にせず、README に「約束しない」と書く。
- **理由**: brief の門は 3 つの MSVC の的である。開発者は Linux でビルドして数を測っているが、それを保つ約束は brief に無い。
- **代わりの案**: `x86_64-unknown-linux-gnu` もビルドの門に入れる。クラウドのセッション（Linux）が 2 クレートのテストを回せるようになり、docs.rs（Linux でビルドする）で文書が作られることも確かめられる。
- **決めること**: Linux を門に入れるか。入れないなら、docs.rs で文書が作れなくてもよいか。

### Q7. 下流のための口をどこまで出すか（パーツの識別・メモリからの読み込み）
- **前提**: ⑴ DrawPart の命令ごとにパーツの番号（nicxlive のノードの UUID）を出し、番号から名前を引く表を読み込みの直後に作る。⑵ メモリからの読み込みを shim と安全な API の両方に出す。
- **理由**: `puppet-hit-id` は ID を GPU へ描くので番号が要り、`surfaces.txt` との対応づけに名前が要る。命令ごとに名前の文字列を運ぶと、毎フレームの確保が増える。nicxlive の中の描画のパケットは出どころのパーツへの参照を持つので（`core/render/part_draw_packet.hpp`）、ソースを変えずに取り出せる見込みである。メモリからの読み込みは、ASCII でないパスのファイルを Rust の側で読んで渡す道にも使える。
- **決めること**: 番号だけ・名前だけ・両方のどれにするか。マスクの命令にも番号を出すか（この草案は DrawPart だけ）。

### Q8. 命令と共有バッファの借り方
- **前提**: 利用者の関数を呼ぶ形（クロージャ）で借用を渡し、関数から戻ったら Flush する。窓の外で使いたい利用者には、窓の中で写しを作る口を出す。
- **理由**: Midori では 1 フレームに頂点 6,050・インデックス 30,831・命令 220 が出る。毎フレーム写すと、確保と写しが毎フレーム起きる。借用なら、窓の外への持ち出しをコンパイルの時点で断れる。Flush の呼び忘れも起きない。
- **代わりの案**: 写しを返す形だけにする（使い方は単純だが、毎フレームの確保が増える）。
- **決めること**: この形でよいか。共有バッファのポインタが有効な期間（Requirement 13 の ⑴）の結果で形が変わりうる。

### Q9. C API の残りの口
- **前提**: パペットの拡大率と平行移動・テクスチャの統計・描き先の情報は出す。パペットの拡張データ（`njgGetPuppetExtData`）と内蔵アニメーションは出さない。
- **理由**: `puppet-shell` は窓の大きさと原点を扱うので、拡大率と平行移動を使う見込みがある。テクスチャの統計は解放の漏れのテストに使う。拡張データを使う下流の spec は無い。
- **決めること**: この線引きでよいか。

### Q10. 表の数を測った条件と、範囲の外の値
- **前提**: 表の数は「パラメータを既定値のまま、1 フレーム目に取り出した命令」の数とする。「頂点」と「インデックス」は DrawPart の命令の頂点の数とインデックスの数の合計、「マスクの区間」は BeginMask の数、「DynamicComposite」は BeginDynamicComposite の数とする。範囲の外の値は、安全な API では丸めずに nicxlive へ渡す。
- **決めること**: 開発者が測ったときの条件（何フレーム目か・Tick の秒数・viewport の大きさ・「頂点」と「インデックス」の数え方）。条件が違えば、要件の表の読み方を合わせる。

### Q11. テスト用のモデルの置き方と出どころ
- **前提**: 小さいモデル（`empty08.inx`・`ada-static.inx`）はリポジトリに置く。大きいモデル（Arch-chan・Aka・Midori）は git に置かず、決めた URL から SHA-256 を確かめて `target` の下へ取り寄せる。手元に無いときは、テストは飛ばさずに取り寄せ方を示して失敗する。
- **理由**: 今リポジトリに在る検体でいちばん大きい物は約 5.4 MB で、Midori は約 20 MB である。大きい書庫をリポジトリに入れずに取り寄せる前例（検体の「URL の行」と `tools/sample-fetch.ps1`）がある。成果物が無いテストを黙って飛ばさないのは、このリポジトリの決まりである。
- **代わりの案**: git にそのまま置く・Git LFS に置く。
- **決めること**: ⑴ 置き方。⑵ モデルごとの取り寄せ先の URL と版（Midori は `puppet-sample-shell` の brief によれば `Inochi2D/example-models`〔Git LFS〕。Aka・Arch-chan・`empty08`・`ada-static` の出どころはこの草案では確かめていない）。⑶ `ada-static.inx` のライセンス（brief は「テストだけに使い成果物に入れない」とだけ書いている）と、リポジトリに置いてよいか。⑷ Arch-chan と Aka の大きさ（小さければリポジトリに置ける）。

### Q12. 的のビルドの CI のきっかけと門の形
- **前提**: 2 クレートのファイルか CI の定義を変える PR と、手での起動で走る。ARM64 は x64 の機械でビルドとリンクまでを確かめ、テストは動かさない。
- **理由**: areka は「テストの門は手元の全体テスト・GitHub Actions はビルドと配布だけ（タグの push のときだけ）」としている。PR で走る CI はこれが初めてになるので、走る範囲を 2 クレートに触る変更に絞った。
- **決めること**: ⑴ PR で走らせてよいか（タグの push や手での起動だけにする案もある）。⑵ `/kiro-complete` の squash マージは、この CI の緑を待つか。⑶ GitHub の ARM64 の Windows の機械を使って、ARM64 でもテストを動かすか。

### Q13. crates.io への最初の公開の時点
- **前提**: この spec の間は出さない。組み立てまでを確かめる。最初の版は、次のリリースで開発者が手順書の予備の手順で出し、続けて Trusted Publishing を設定する。
- **理由**: crates.io に一度出した版は消せない。`doc/crates-io-publish.md` は、crates.io に版が 1 つも無いクレートの最初の版を、開発者が手元から出すと決めている。brief の Desired Outcome「crates.io に出ている」は、次のリリースで満たす。公開する一覧に 2 つを足した後の最初のリリースでは、公開の段が「crates.io に版が 1 つも無い」で 1 度止まり、その回は既存の 3 クレートも上がらない（`research.md` の 1.1）。
- **決めること**: この時点でよいか。名前の確保のために、spec の間に最初の版を出す案もある。

### Q14. `license` の欄と、ライセンスの許可の一覧
- **前提**: `nicxlive-sys` の `license` は、自分のコード（MIT）と同梱する物を合わせた式（例: `MIT AND BSD-2-Clause AND BSL-1.0`）にし、`nicxlive` は `MIT` にする。`deny.toml` と `about.toml` の許可の一覧に `BSD-2-Clause` と `BSL-1.0` は無いので、足すには開発者の承認を得る。
- **理由**: `tech.md` は、許可の一覧に無いライセンスが出たら一覧を広げずに開発者へ示す、と決めている。stb_image は MIT かパブリックドメインを選べるので、MIT で足りる。
- **決めること**: ⑴ `license` の式。⑵ 許可の一覧に `BSD-2-Clause` と `BSL-1.0` を足してよいか。

### Q15. 細かい前提
- **AVX2**: どの的でも付けない（上流の既定と同じ）。brief が確かめると書いているのは ARM64 だけである。x64 で AVX2 を選べる feature は作らない。
- **CRT**: Rust の既定（動的な CRT）だけに対応する。`crt-static` を指定したビルドは約束しない。ただし areka の配布物のビルド（`tools/package.ps1`）は `-C target-feature=+crt-static` を付け、できた exe が VC++ の実行時の DLL を読むと失敗にする。この前提のままだと、下流が `areka.exe` に `nicxlive` を結んだときに配布物が作れない（要件の討議で決め直す）。
- **有限でない値**: NaN と無限大は、パラメータの値でも Tick の経過秒でも誤りにする。
- **同じ名前のパラメータ**: 名前での更新は nicxlive が先に返した方へ当てる。
- **ホストの panic**: C++ へ越えさせずに受け止め、nicxlive から戻った後で同じ panic を続ける。誤りの値に直して返す案もある。

### Q16. brief に無く、この草案が足した基準
brief の Approach を安全な API と運用の形に直すときに、次の基準を足した。要らない物は討議で外す。

- Requirement 2 の 8〜10: 同梱の照合と、固定したコミットを上げる手順。上流は版の番号を付けずに速く動くので（Q1 の差分）、上げる作業がくり返し起きると見た。
- Requirement 3 の 8: 変わっていなければ C++ を作り直さない。ワークスペースの一員にしたとき（Q2）の、全体テストの時間を守るため。
- Requirement 6 の 4: ASCII でない文字を含むパス。ゴーストのフォルダ名に日本語が使われるため。nicxlive がこのパスを読めるかは確かめていない。
- Requirement 7 の 5 と 7: 2 軸のパラメータの片方の軸だけの更新と、鍵での更新。`puppet-keyframe-param` の brief が 2 軸を `-x`・`-y` に分けて毎フレーム動かすと書いているため。
- Requirement 9 の 7: 位置と間隔の単位を知らなくても頂点ごとの値を読める口。
- Requirement 13 の ⑺: 1 つの Renderer に 2 つ以上の Puppet を読んだときの動き。brief の「まだ確かめていないこと」は ⑴〜⑹ の 6 つである。
- Requirement 18 の 4 と 5: README の例のテストと、公開の型と関数の文書のコメント。
