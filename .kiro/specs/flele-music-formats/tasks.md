# Implementation Plan

> 完了の条件に書くテストは、触ったクレートの範囲だけである。全体テストは `/kiro-complete` の 1 回だけ走らせる。
> コードのコメントとテストの名前に、spec の名前と要件の番号を書かない。
> 範囲は「symphonia 0.6.1 がそのまま読める物」だけである。MP4 の箱とタグの自前の解析、文字コードの推定、換算は足さない。足りないと分かったら、足さずに開発者へ報告する。
> 設計の値はどれも Linux の試作で測った物で、Windows では何も測っていない。試作はリポジトリに無い。実装は Windows の PC で行う。
> `ffmpeg` 9.1 は PATH に無い。winget のフォルダ（`%LOCALAPPDATA%\Microsoft\WinGet\Packages\Gyan.FFmpeg_*\ffmpeg-9.1-full_build\bin\ffmpeg.exe`）に在る。

- [ ] 1. 土台: Windows での測定と、機能・依存・検体
- [ ] 1.1 機能 `aac`・`alac`・`aiff` と依存を足し、Windows で組み立てとライセンスを測る
  - 始める前に、今の `cargo test -p flele --locked` が Windows で通ることを確かめ、結果を `research.md` に書く
  - 設計の「機能」の節のとおりに、機能を足して 3 つとも既定に入れ、`"dep:symphonia"` を消し、形式の並びの `cfg` を置き換える。`mp3` に `symphonia/id3v1` を足す
  - `Cargo.lock` に増える symphonia の一族が、`symphonia-codec-aac`・`symphonia-codec-alac`・`symphonia-format-isomp4` の 3 つだけであることを確かめる。`deny.toml` と `about.toml` に、クレートごとの MPL-2.0 の許可を足し、`cargo about generate --workspace about.hbs -o THIRD-PARTY-NOTICES.md` で作り直す
  - `tech.md` の symphonia の項を、設計の「Modified Files」のとおりに直す（クレートの数と名前・承認の日付・読む形式・機能）
  - 次が Windows で通り、今のテストの期待値を変えていない: `cargo test -p flele --locked`、`--no-default-features` の形と `aac`・`alac`・`aiff` を 1 つずつ入れた形の `cargo check -p flele --all-targets --locked`、`cargo check -p flele --all-targets --locked --target aarch64-pc-windows-msvc`、`cargo deny check`。`cargo tree -p flele -e normal` に、切った機能だけが使うクレートが出ない
  - 測った結果が設計の「最初のタスクで測ること」の仮の答えと違えば、同じ表の「違ったら直す所」を直し、`design.md` にも書く
  - _Boundary: 機能（Cargo.toml）, reader の cfg, 依存とライセンスの記録_
  - _Dispatch: mechanical — 書く中身を設計が与える_
  - _Requirements: 1.9, 4.1, 4.2, 4.4, 4.5, 5.1, 5.2, 5.3, 5.4_

- [ ] 1.2 (P) 検体 20 個を作り、作り直す手順を書く
  - `research.md` の 15 節「検体を作った命令」を、頭の注意書きに在る `ffmpeg` 9.1 で走らせる。最後の命令が作る `tags-with-art.ogg` で `tags.ogg` を置き換え、`cover.png` と `ch.txt` は置かない。Ogg の画像の値の作り方も、検体の README に書く
  - 検体の README に、設計の「検体」の表・命令・新しい上限（1 つ 20 KB 未満、README を除いた合計は 240,000 バイト以下）を書く
  - 出来た物が設計の前提に合うかを見る: `tone.m4a` の `moov` が音声より後ろに在る、`chapter-full.m4a`・`chapter-short.m4a` に章のトラックが 1 本在る、`fragments.m4a` が断片に分かれている、`tone.m4a` に並び `12 10 56 E5 00` が 1 つ在る、`tags.ogg` に画像が在る。違えば、命令かテストの道具の前提を直して `design.md` に書く
  - 20 個が置かれ、どれも 20 KB 未満で、合計が 240,000 バイト以下である。超えるときは `alac.m4a` と `pcm.aiff` を 0.25 秒に縮める
  - _Boundary: 検体_
  - _Dispatch: mechanical — 命令と書く中身が決まっている_
  - _Requirements: 6.1, 6.6_

- [ ] 2. 読み手: 開く・読む・シーク・余分
- [ ] 2.1 M4A・ADTS・AIFF を見分けて開き、先頭から最後まで読む
  - 設計の「形式の見分け」のとおりに、3 形式の頭の並びと、ID3 の後ろの ADTS を見分ける。切った機能の名前は文に書く。`Format` のタグの入り口は、使う 3.1 で足す
  - 設計の「開く処理」のうち、音声のトラックを 1 本選ぶこと・切った機能の名前・番号 0 と長さ（`iTunSMPB` は 2.4）・断片と ADTS の長さを足す
  - 設計の「期待値が変わる今のテスト」の 3 つを直す。ほかの今のテストの期待値は変えない
  - 新しいテストのファイルに、形式ごとの音の中身と長さ・位置 0 の位相・受けるチャンネル数・章のトラックの在る物・タグと画像の在る物を鳴らすテストを置く
  - `cargo test -p flele --lib --locked reader` が、既定の形と、`aac`・`alac`・`aiff` を 1 つずつ入れた形と、`--no-default-features` で通る
  - _Depends: 1.1, 1.2_
  - _Boundary: 形式の見分け, 開く処理_
  - _Dispatch: standard — 決まりは設計に在り、枝を組む_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.7, 1.8, 1.10, 2.1, 2.3, 2.4, 3.5, 3.9, 3.10, 4.3, 6.2, 6.5_

- [ ] 2.2 読めないファイルを断り、切れたファイルを見分ける
  - 設計の「トラックの選び方」の残りの断り方（映像・2 本以上の音声・DRM・ほかのコーデック・チャンネルの超過）と、時間の単位の検査・HE-AAC の比較を足す。文は設計の「Error Handling」に合わせる
  - フレームの途中で切れた ADTS を「途中で読めなくなった」にする。今の 5 形式の終わりの判定は変えない
  - M4A の箱を書き換えるテストの道具を作り、検体にしない物（DRM・HE-AAC の 2 つの書き方・時間の単位・jpeg のトラック）をテストの中で作る。`moov` が前の切れた M4A は、`tone.m4a` の `moov` を `mdat` の前へ移し、`stco` の位置に `moov` の大きさを足してから切る
  - テストで、`requirements.md` の 3 の基準 2〜8 を 1 つずつ見る。種類と、文に入る語を確かめる。切れたファイルは、M4A の 2 通り・AIFF・ADTS の 2 通り（フレームの途中と切れ目）を見る
  - `cargo test -p flele --lib --locked reader` が、既定の形と、`aac`・`alac`・`aiff` を 1 つずつ入れた形で通る
  - _Boundary: 開く処理_
  - _Dispatch: standard — 断り方は設計に在り、テストの道具を組む_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.11, 3.12, 6.2, 6.4_

- [ ] 2.3 足した形式でシークとループを働かせる
  - 設計の「シーク」の表の 4 行（ADTS・M4A・トラックが 2 本以上の M4A・AIFF）を、今のシークの決まりに足す。新しい仕組みは作らない
  - テストで、41 か所へのシークを形式ごとに見る。M4A は、終わりまで読んだ後にも行う。`chapter-full.m4a`（章が音声の全体を覆う）と `chapter-short.m4a`（章が音声より短い）の両方で行う
  - テストで、音を出さずに読み手のスレッドを通し、M4A・ADTS・AIFF・章つきの 2 つのループのつなぎ目を見る。`chapter-short.m4a` は、章の終わりより後ろの区間で見る。終わり以降の始まり・長さの分からない音の終わり以降へのシーク・ループのタグを頼まれたときの全体のループも見る
  - `cargo test -p flele --lib --locked` が通る
  - _Boundary: 開く処理（seek_rule）_
  - _Dispatch: standard — 決まりの値は設計に在り、位置を確かめるテストを組む_
  - _Requirements: 1.6, 2.5, 2.6, 2.7, 2.8, 2.9, 3.5, 6.2_

- [ ] 2.4 `iTunSMPB` に書かれた前後の余分を除く
  - 設計の「番号 0 と長さ」のとおりに、値を読み、合う条件を満たすときだけ番号 0 と長さに使う。合わない値は、書かれていない物として扱い、曲は鳴らす
  - テストで、合う値（後ろの余分が 0 の物と 956 の物）の長さ・番号 0 の位相・シーク・全体のループのつなぎ目と、合わない値（大きすぎる・小さすぎる・16 進数でない）を確かめる
  - `cargo test -p flele --lib --locked reader` が通る
  - _Boundary: 開く処理（余分）_
  - _Dispatch: standard — 条件は設計に在り、壊れた値の扱いを組む_
  - _Requirements: 2.2, 2.3, 2.4, 2.6, 6.3_

- [ ] 2.5 実物の曲と検体を、Windows で音を出して確かめる
  - `tone.m4a`・`alac.m4a`・`pcm.aiff` を XAudio2 で鳴らす。鳴らすプログラムは使い捨てで、コミットしない
  - 開発者に、次の文で曲を頼む:「iTunes か iPhone で作った、DRM の無い曲を 2 曲用意してください。AAC（普通の `.m4a`）を 1 曲と、Apple Lossless を 1 曲です。曲はリポジトリに入れません。Windows の PC で鳴らして、次の 4 つを見てください。(1) 鳴ること。(2) 先頭と末尾で、音が欠けたり余分な無音が入ったりしないこと。(3) 曲の全体をループしたときのつなぎ目。(4) 曲名などのタグ。鳴らないときは、記録に出た理由の文を教えてください。」
  - (4) は 3.2 の後に同じ曲で見る。このタスクは、(4) が済むまで未完了のまま残す。待つ間は 3.1・3.2・4.2 を先に進めてよい（4.1 はこのタスクの後）
  - 外れた前提が在れば、設計の「実物の曲で外れたら直す所」の 1 か所を直し、同じ形の値のテストを足す
  - 普通の iTunes の曲が時間の単位の違いで断られたら、断ったままにしない。換算を足す案（読む側とシークの両方で時刻をサンプルの番号に直す）と、その費用を添えて開発者へ報告し、答えを待つ
  - 2 曲の (1)〜(4) の結果と、`ffprobe -show_streams -show_format` で見た値（周波数・長さ・時間の単位・`iTunSMPB` の有無）が `research.md` に在る。flele に記録は足さない。曲名などの、曲が分かる情報は書かない
  - _Dispatch: standard — 聞いて確かめるのは開発者で、外れたときの直しを組む_
  - _Requirements: 1.1, 1.5, 1.6, 6.7_

- [ ] 3. 曲のタグ
- [ ] 3.1 symphonia が渡すタグを 8 つの項目にする
  - 公開の型 `Tags`・`Artwork` と、公開にする `OpenError` を、設計の「公開の口」のとおりに置く
  - 設計の「タグの取り出し」の決まり（後の物を優先・`; ` でつなぐ・文字化けを捨てる・年・0 の曲番号を捨てる・表紙の選び方）を組む。WAV と WMA はいつも「無い」を返し、WMA のために Media Foundation を呼ばない
  - 鳴らせないファイルは、鳴らすときと同じ誤りにする
  - `src/reader/tags_tests.rs` に、設計の「`reader/tags_tests.rs`」の節のテストを置く。AIFF の画像は、塊をテストの中で足して確かめる。読めなければ、読む処理を足さずに `requirements.md` の表の AIFF の画像を「無い」に直し、開発者へ報告する
  - `cargo test -p flele --lib --locked` が、既定の形と、機能を 1 つずつ入れた形で通る
  - _Boundary: タグの取り出し, 公開の口（型）_
  - _Dispatch: standard — 決まりは設計に在り、形式ごとの値の違いを組む_
  - _Requirements: 6.8, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.8, 8.9_

- [ ] 3.2 曲のタグを読む公開の関数を足す
  - 設計の「公開の口」のとおりに、`read_tags` を公開する。panic を受け止めて誤りにし、記録を 1 行残す。panic の理由の取り出しは、読み手のスレッドと共用にし、そちらの動きは変えない
  - `src/tags_tests.rs` のテストで、`Mixer` を作らずに読めること、読んだ後にファイルを消せること、無いファイル・切った機能・DRM が誤りになることを確かめる
  - 今の公開の型と関数に差分が無く、`cargo test -p flele --locked` と `cargo doc -p flele --no-deps` が警告 0 で通る
  - _Boundary: 公開の口, reader と stream の panic の理由の取り出し_
  - _Dispatch: mechanical — 署名と扱いを設計が与える_
  - _Requirements: 6.8, 8.1, 8.8, 8.9, 8.10_

- [ ] 4. 仕上げ
- [ ] 4.1 (P) README と steering を、出来た物に合わせる
  - `crates/flele/README.md` を、設計の「README」の節のとおりに直す: 形式の表と既定の数・読まない物・M4A と AAC の節・タグの節・ライセンス・確かめた環境と確かめていない環境
  - `structure.md` の flele の「機能」の行に、3 つの機能を足す
  - README のタグの例が、公開した関数と型の名前に合う。ファイルが要るので `no_run` にする。2.5 で前提を直したときは、その結果にも合わせる
  - `requirements.md` の 7 の 7 つの基準の中身が、README のどこに在るかを 1 つずつ指せ、`cargo test -p flele --doc --locked` と `cargo doc -p flele --no-deps` が通る
  - _Depends: 2.5, 3.2_
  - _Boundary: README, steering_
  - _Dispatch: mechanical — 書く中身を設計が与える_
  - _Requirements: 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7_

- [ ] 4.2 `meta.*` へのつなぎの持ち主を確かめる
  - `main` で `sound-canon-tags` が着地しているかを見る
  - まだなら、つながない。`sound-canon-tags` の brief か要件に、設計の「`sound-canon-tags` との約束」の節への参照が在るかを確かめ、無ければ開発者へ報告する
  - 着地していて、`meta.` の葉がまだ値を返さないなら、同じ節の表のとおりにつなぐ。音を開いたときに別のスレッドで読んで結果を持ち、プロパティを答える処理から直に読まない。表紙の画像のファイルの場所と消す時機は、着地した `sound-canon-tags` の設計に合わせる。決まっていなければ、案を添えて開発者へ聞く。触ったクレートのテストに、8 つの葉の値と、読めない曲で「プロパティが無い」になることを足す
  - 「つながない」と判断した根拠か、8 つの葉が値を返すテストのどちらかが在る
  - _Depends: 3.2_
  - _Dispatch: standard — つなぐ場合は、着地した側の形に合わせて組む_
  - _Requirements: 8.1, 8.3_
