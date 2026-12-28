# Implementation Plan

> 完了の条件に書くテストは、触ったクレートの範囲だけである。全体テストは `/kiro-complete` の 1 回だけ走らせる。
> コードのコメントとテストの名前に、spec の名前と要件の番号を書かない。`unsafe` には必ず `// SAFETY:` を書く。`Cargo.lock` は変えない。
> `ffmpeg` 9.1 は PATH に無い。winget のフォルダ（`%LOCALAPPDATA%\Microsoft\WinGet\Packages\Gyan.FFmpeg_*\ffmpeg-9.1-full_build\bin\ffmpeg.exe`）に在る。

- [x] 1. 土台: 移し替えと束縛
- [x] 1.1 WMA の読み手と共用する物を、動きを変えずに移す
  - スレッドの COM の出入りの番人を、XAudio2 の出力から独立したモジュールへ移し、記録の頭を `[com]` に変える。`// SAFETY:` は設計の「ComGuard」の節の文に書き直す
  - チャンネルの数とサンプリング周波数の範囲の検査を、symphonia の読み手から読み手の選択の側へ移す。誤りの文は変えない。この段では、今の 4 つの機能のどれかが入っているときだけ組み込む
  - 読み手の口から `Send` の条件を外す。DLL を手放せなかったときの記録の頭を `[dynlib]` に変える
  - 既定の形と `--no-default-features` の `cargo check -p flele --all-targets --locked` が警告 0 で通り、`cargo test -p flele --locked` が、期待値を変えずに通る。テストで直してよいのは、移した物に合わせる `use` と、記録の頭を見る所だけである
  - _Dispatch: mechanical — 移す物と新しい文を設計が与える_
  - _Requirements: 1.5, 1.6_

- [x] 1.2 機能 `wma` と、Media Foundation の束縛を足す
  - 機能 `wma` を、ほかのクレートを引かない形で足し、既定に入れる
  - 束縛の指示書に、設計の「束縛」の節のメソッド・型・定数だけを書き、生成の一覧に足して生成物をコミットする。関数は書かない。束縛のモジュールは非公開で、機能 `wma` が入っているときだけ組み込む
  - 指示書の数を固定したテストの数を 1 増やす。始める前に今の数を確かめ、取り込んだ `main` で変わっていれば、その数に 1 を足す
  - 生成物に `link!` が無く、`cargo run -p tool-bindings -- --check`・`tools/bindings-api-guard.ps1 -Package flele`・`cargo test -p log-capture-kit --locked`・`cargo test -p tool-bindings --locked`・`cargo check -p flele --all-targets --locked` が通り、`Cargo.lock` に差分が無い。まだ使わない束縛の警告は 3.1 まで残ってよい。警告を消すための `allow(dead_code)` は書かない
  - _Boundary: 束縛, tool-bindings の一覧, log-capture-kit の指示書の数_
  - _Dispatch: standard — 指示書に要る名前を、生成器の出力で詰める_
  - _Requirements: 3.4, 4.1, 4.2, 4.7, 4.8_

- [x] 2. 読み手: 開く・先頭から読む・失敗を分ける
- [x] 2.1 開いたファイルを Media Foundation に読ませる、読み取り専用のストリームを作る
  - WMA の読み手のモジュールを、機能 `wma` が入っているときだけ組み込む形で足し、その中に置く
  - 設計の「FileStream」の節のとおりに、読む・移る・大きさを答える、の 3 つだけを実装し、ほかは「実装なし」を返す。インターフェースの表は、XAPO の実装と同じ書き方で手書きする
  - 位置はストリームごとに持ち、同じファイルを 2 つのストリームで読んでも混ざらない。複数のスレッドから呼ばれても壊れない
  - 結果を受け取るポインターが空でも、負の位置を頼まれても、panic せずに決まった値を返す
  - テストで、終わりをまたぐ読み取りが読めた分と `S_FALSE` を返すこと、2 つのストリームの位置が混ざらないこと、空のポインターと負の位置の扱いを確かめ、`cargo test -p flele --lib reader` が通る。まだ使わない物の警告は 3.1 まで残ってよい。警告を消すための `allow(dead_code)` は書かない
  - _Boundary: FileStream_
  - _Dispatch: standard — COM の口の約束を、手書きの表の上で守る_
  - _Requirements: 1.4, 3.8, 3.9_

- [x] 2.2 (P) WMA の検体 3 つを作り、作り直す手順を書く
  - 頭の注意書きに在る `ffmpeg` で、次の命令から作る。音声の元は、3 秒・22,050 Hz の基準の音（`tone.wma`）と、1 秒・22,050 Hz の基準の音（ほかの 2 つ）である
    - `tone.wma`: `-f lavfi -i "$tone" -c:a wmav2 -b:a 32k -bitexact`
    - `two-audio.wma`: `-f lavfi -i "$tone" -t 0.1 -map 0 -map 0 -c:a wmav2 -b:a 32k -packet_size 1024 -bitexact`
    - `video.wma`: `-f lavfi -i "$tone" -f lavfi -i color=size=16x16:rate=10 -t 0.1 -c:a wmav2 -b:a 32k -c:v wmv2 -packet_size 1024 -bitexact`
  - 検体の README に、3 つの行・この命令・新しい上限（WMA は 1 つ 20 KB 未満、README を除いた合計は 120,000 バイト未満）を書く
  - 3 つの大きさが 16,444・2,662・1,819 バイトで、README を除いた合計が 117,153 バイトになっている。違う大きさになったら、上限の内かを確かめて README に合わせる
  - _Boundary: 検体_
  - _Dispatch: mechanical — 命令と大きさと書く中身が決まっている_
  - _Requirements: 5.1, 5.7_

- [x] 2.3 Media Foundation を使うときに読み、WMA のファイルを開く
  - DLL の関数 5 つを名前で引き、全部引けたときだけ DLL をプロセスの終わりまで残す。Media Foundation の起動と停止を音ごとに対にし、開く途中で失敗しても、読み手 → 停止 → COM から出る、の順で片付ける
  - 設計の「開く処理」の 6 つの手順のとおりに開く。音声が 1 本でないファイルと映像を持つファイルを断り、範囲の検査を通し、長さとループのタグは「無い」とする。範囲の検査は、機能 `wma` だけの形でも組み込む
  - 失敗の種類と説明の文は、設計の「Error Handling」の表に合わせる
  - WMA のテストを飛ばす条件は、設計の「飛ばす条件」の 4 つの DLL が System32 に在るかだけで決める。飛ばしたことは標準エラーに書く
  - テストで、`tone.wma` の情報、断るファイル 4 種（ヘッダーの途中で切れた物・後ろがでたらめな物・`two-audio.wma`・`video.wma`）、無い DLL の名前を 1 つ目と 2 つ目に渡したときの「機能が無い」の文を確かめ、`cargo test -p flele --lib reader` が通る。まだ使わない物の警告は 3.1 まで残ってよい
  - _Depends: 1.2, 2.1, 2.2_
  - _Boundary: Functions・Session, WmaReader, 読み手の選択（範囲の検査の `#[cfg]` だけ）_
  - _Dispatch: standard — 手順と失敗の表は設計に在り、呼び出しと片付けの順を組む_
  - _Requirements: 1.5, 1.6, 1.7, 2.4, 2.9, 3.1, 3.2, 3.3, 3.4, 3.9, 5.2, 5.3, 5.4, 5.5_

- [x] 2.4 WMA を先頭から読み、途中で切れたファイルを見分ける
  - 設計の「`read`」の節のとおりにブロックを返す。端数のあるバッファー・読み取りの誤り・形式の変化は、途中の失敗にする
  - 終わりの印が来たら、ヘッダーの時間より 1 秒以上手前かを、最初のサンプルの時刻を含めた式で判定し、手前なら途中の失敗にする
  - シークは、この段では読み手を作り直して先頭から読み捨てる形だけにする。どの種類でも正しい位置に着き、終わり以降は断る。手前へ移る速い形は 3.1 で足す
  - 2 つの読み手のテストが使う音の強さの測り方を、共用の場所へ移す
  - テストで次を確かめ、`cargo test -p flele --lib --locked reader` が通る: 左右の音の強さと位相・半分に切ったファイルの失敗・ヘッダーの時間を 0 に書き換えたファイルの終わりとシーク・読んでいる間の書き込みと名前の付け替えと削除・片方を捨てた後のもう片方・切れた判定の数だけの表
  - まだ使わない物の警告は 3.1 まで残ってよい
  - _Boundary: WmaReader_
  - _Dispatch: standard — 読み取りの枝と判定は設計に在り、コードを組む_
  - _Requirements: 1.3, 1.4, 1.5, 2.1, 3.6, 3.7, 3.8, 3.9, 5.2_

- [x] 2.5 WMA の読み手を、読み手の選択につなぐ
  - 頭の並びの見分けに ASF を足し、形式ごとに開き手を返す形に直す。機能 `wma` が切られているときは、今の文で断る
  - テストで、見分けの表と切った機能の表に WMA を足し、「知らない形式」の表から外す。拡張子が違う WMA のファイルを、読み手の選択から開いて読めることも確かめる
  - 既定の形の `cargo test -p flele --locked` と、`--no-default-features` と `--no-default-features --features wma` の 2 つの形の `cargo test -p flele --lib --locked reader` が通る。4 つの機能の形の `cargo check -p flele --all-targets --locked` も通る。警告は 3.1 で使う物の分だけが残ってよい
  - _Boundary: 読み手の選択_
  - _Dispatch: mechanical — 新しい口の形とテストの表を設計が与える_
  - _Requirements: 1.1, 1.2, 3.5, 4.2, 4.3, 4.4, 5.6_

- [x] 3. 位置: 速いシークとループのつなぎ目
- [x] 3.1 Standard と Professional で、1 秒手前へ移るシークを足す
  - 設計の「シーク」の図と「番号の決め方」のとおりに、読み手を作り直した直後に 1 秒手前へ移り、着いたブロックの番号を 512 の倍数に丸めて確かめる。確かでないときと、目標より後ろに着いたときは、先頭から読み直す
  - 読んだ後の読み手で位置を移さない。移すと読み取りが返らなくなることがある、という理由をコメントに書く
  - 計算が収まらない番号と、Windows が範囲の外と答えた位置は、先頭から読まずに断る
  - テストで、先頭から続けて読んだ値と、途中・先頭・最後のフレームへ移った後の値が一致することを、速い形と先頭からの形の両方で確かめる。終わりちょうど・1 フレーム後ろ・1 秒後ろ・`u64::MAX` を断ることと、番号の丸めの表（±1 ミリ秒のずれを直し、離れた値を断る）も確かめ、`cargo test -p flele --lib --locked reader` が通る
  - 4 つの機能の形の `cargo check -p flele --all-targets --locked` が警告 0 で通る。使わない束縛が残っていたら、指示書から除いて生成し直し、`cargo run -p tool-bindings -- --check` を通す
  - _Boundary: WmaReader, 束縛_
  - _Dispatch: standard, effort high — 位置の計算は決まっているが、枝の取り違えがテストに出にくい_
  - _Requirements: 2.2, 2.5, 2.6, 5.2_

- [x] 3.2 WMA のループのつなぎ目を、音を流すスレッドを通して確かめる
  - 流すスレッドから `tone.wma` を区間つきのループで開き、ブロックをつなげた値が「区間の終わりまで」と「区間の始まりから」の並びと一致することを確かめる。ファイル全体のループでも確かめる
  - 始まりの位置が終わり以降のときに、終わりの知らせが「渡された値が音声の外」になることと、半分に切ったファイルを全体でループしたときに「途中で読めなくなった」で終わることを確かめる
  - 流す側の動きは変えない。流す側を直さないと通らないと分かったら、止まって報告する
  - 上のテストを含む `cargo test -p flele --locked` が通る
  - _Boundary: WmaReader のテスト_
  - _Dispatch: mechanical — 期待する並びと失敗の種類が決まっている_
  - _Requirements: 1.1, 1.3, 2.3, 2.6, 2.7, 2.8, 5.2_

- [x] 4. 仕上げ
- [x] 4.1 README に WMA の条件を書く
  - 設計の「README」の節の 7 項目を、今の README と同じ英語の文体で書く。N エディション・位置と長さ・DRM と映像と音声の本数・確かめた種類・音が途切れる場合・License の節の文を含む
  - 形式の表・既定の機能の数・読めない形式の一覧が、実際の機能と合っている。README の例を含む `cargo test -p flele --doc --locked` が通る
  - _Boundary: README_
  - _Dispatch: mechanical — 書く中身を設計が与える_
  - _Requirements: 6.1, 6.2, 6.3, 6.4, 6.5, 6.6_

- [x] 4.2 機能の 4 つの形・arm64・束縛・依存を確かめる
  - 設計の「確かめる命令」を全部走らせ、落ちた物は `crates/flele/` と束縛の指示書の中で直す
  - `wma` だけの形の `cargo tree -p flele --no-default-features --features wma` に symphonia が出ない
  - 4 つの形と arm64 の `cargo check` が警告 0 で通り、束縛の照合・公開の API の番人・指示書の数のテスト・`cargo test -p flele --locked` が成功し、`Cargo.lock` に差分が無い。走らせた命令と結果を Implementation Notes に残す
  - _Boundary: flele の組み立て_
  - _Dispatch: mechanical — 走らせる命令と通る条件が決まっている_
  - _Requirements: 4.1, 4.2, 4.4, 4.5, 4.6, 4.7, 4.8, 5.4, 5.5_

## Implementation Notes

- 1.2: 束縛の `MF_VERSION`・`MFSTARTUP_LITE`・`MF_SOURCE_READER_*`・`MF_SOURCE_READERF_*` は `i32` で出る。`u32` を受ける口へ渡すときは変換が要る。
- 1.2: `S_FALSE` は束縛に無い。使う所で `HRESULT(1)` を定数にする（`output/xaudio/mod_tests.rs` と同じ形）。
- 1.2: 使わない束縛の警告が 40 件残る。3.1 で 0 にする（使わない名前は指示書から除いて生成し直す）。
- 2.3: `open`（`Box<dyn Reader>` を返す口・DLL の名前は `mfplat.dll` と `mfreadwrite.dll`）はまだ無い。2.4 で `Reader` の実装と一緒に足す。ブロックを読む部分（`read_block`・`copy_samples`）は 2.3 で在るので、2.4 は使い回す。
- 2.3: `tone.wma` にはチャンネルの配置（channel mask）の属性が無く、`None` になる。
- 2.4: 途中で切れた WMA は、同じプロセスのほかの読み手と同時に読むと、MF が 0x80070057 を不規則に返した。ASF の Data Object の大きさがファイルの終わりを超えることが原因で、`FileStream` がその 8 バイトを実際の大きさに直して見せる。1 回の緑では見つからないので、切れたファイルに触るテストは繰り返して確かめる。
- 2.4: `tone.wma` をデコードすると 65,536 フレーム（2.97 秒）である。66,150 ではない。
- 2.4: 切れたファイルでは、`SetCurrentPosition` が頼んだ位置よりかなり手前に着く（5 分の曲の前半分で、75 秒を頼むと 37 秒）。目標より後ろに着いた例は無い。断ったシークは位置を変えない（成功したときだけ状態を差し替える）。3.1 でも保つ。
- 3.1: 速いシークの後の波形の値は、22,050 Hz の `tone.wma` では先頭から読んだ値とビットまで同じである。11,025 Hz の wmav2 では、位置は正しいが値が最大 0.0019 ずれる（要件 2.2 の範囲）。値の一致を見るテストは `tone.wma` で書く。
- 4.2: 走らせた命令と結果（2026-12-28・x64 の機械。直した物は無い）:
  - `cargo check -p flele --all-targets --locked` に、何も付けない・`--no-default-features`・`--no-default-features --features wma`・`--no-default-features --features wav,vorbis,flac,mp3` → 4 つとも成功・警告 0
  - `cargo check -p flele --locked --target aarch64-pc-windows-msvc` → 成功・警告 0（組み立てだけ。arm64 の機械では動かしていない）
  - `cargo tree -p flele --no-default-features --features wma --locked` → symphonia は 0 件
  - `cargo test -p flele --locked` → 608・3・3・2 件が成功、失敗 0、除外（ignored）1
  - `cargo test -p flele --lib --locked --no-default-features --features wma reader` → 40 件が成功
  - `cargo run -p tool-bindings --locked -- --check` → 指示書 37 本、食い違い 0
  - `tools/bindings-api-guard.ps1 -Package flele` → 緑
  - `cargo test -p log-capture-kit -p tool-bindings --locked` → 失敗 0
  - `cargo clippy -p flele --all-targets --locked` は警告 0、`cargo fmt --all -- --check` は成功、`Cargo.lock` は `origin/main` と差分 0
  - full suite: left to /kiro-complete
- 検証: 公開の口（`Mixer`）から XAudio2 まで、音量 0% で検体を流す使い捨てのテストを 1 回走らせた。再生の終わり・区間のループ 3 周・終わりより後ろへのシーク・映像つき・音声 2 本・無いファイル・終わりちょうどからの始まりの、知らせと誤りの種類が要件どおりだった。
- `/kiro-complete` への申し送り: `.kiro/steering/structure.md` の `flele` の機能の説明に `wma` を足して 5 つに直す。`tech.md` に、WMA は `mfplat.dll`・`mfreadwrite.dll` を使うときに読むことを足す。`roadmap.md` の `flele-wma-decode` の行を完了に直す。
- `/kiro-complete` への申し送り: `sound-canon-tags` の brief は WMA を「足す予定」と書いているので直す。長さの分からない形式（WMA を含む）では、シークのときのファイルの読み取りの失敗も「範囲の外」で返る（`stream/` の前からの決まり。記録には本当の理由が出る）ことも伝える。
- `/kiro-complete` への申し送り: `flele-music-formats` の brief も同じ所を直し、Media Foundation で読むなら「シークの前に読み手を作り直す」「途中で切れた ASF は大きさを直して見せる」が要ることを伝える。
- 確かめていないこと: DRM つきのファイル、Lossless、N エディション、arm64 の機械での動き、鳴っている途中で `ReadSample` が誤りを返す場合。
- 完了時の棚卸: その場で解決 1 件（`design.md` の生成物の行数を実際の 1,091 に直した）・申し送り 2 件（`sound-canon-tags`・`flele-music-formats` の brief）・起票 0 件。
