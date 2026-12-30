# Requirements Document

## Project Description (Input)
**誰が困っているか**: iTunes や iPhone で貯めた曲（`.m4a`）を、ゴーストの音楽プレイヤーの機能で鳴らしたい利用者とゴーストの作者。

**今の状況**: `flele` は wav・Ogg Vorbis・FLAC・MP3・WMA の 5 形式を読む。`.m4a` のファイルは「形式を読めない」の失敗になる。areka はまだ `flele` を呼んでいない。

**何を変えるか**: 音楽プレイヤーで使う一般的な形式を `flele` に足し、今の 5 形式と同じ口で鳴らせるようにする。形式ごとに Cargo の機能で入り切りできるようにする。DRM つきなどの読めないファイルは「形式を読めない」の失敗にする。詳細は `brief.md` に書いた。

## Introduction
この spec は `flele` の要件 2.13（形式を足しても呼び手の口を変えない）と 15.12・15.13（形式ごとの機能）に沿って、読める形式を足す。`flele` の公開の API は変えない。areka は `flele` を呼んでいないので、この spec だけでは areka の動きは変わらない。

討議の前の下書きなので、`brief.md` で決まっていない点は仮定を置いて書いた。仮定に頼る所には「（仮定 n）」と付け、末尾の「未決の項目」の番号と対応させた。

語は `flele` の要件（`.kiro/specs/completed/flele/requirements.md`）と同じ意味で使う。この文書で足す語は次のとおりである。

- **M4A のファイル**: MP4 の入れ物に音声を入れたファイル。拡張子は `.m4a`・`.m4r`・`.mp4` などで、中身は AAC か ALAC が多い。
- **AAC-LC**: iTunes の曲で普通に使われる AAC の種類。
- **HE-AAC**: 低いビットレート向けの AAC の種類。AAC-LC の音に、高い音を補うデータ（SBR）などを足して持つ。
- **ALAC**: Apple Lossless。
- **足す形式**: AAC・ALAC・AIFF・Opus の 4 つ（仮定 1）。
- **前後の余分**: エンコーダーが音の先頭と末尾に足す、元の音に無いサンプル。

## Boundary Context
- **In scope**:
  - 足す形式の読み取りと再生（仮定 1）。
  - 前後の余分・位置・長さの扱い。
  - 読めないファイル（DRM つき・対象の外の形式・壊れたファイル）の失敗。
  - 形式ごとの Cargo の機能。
  - 検体とテスト、README、足した依存とライセンスの記録。
- **Out of scope**:
  - 今の 5 形式の読み取りの変更。
  - DRM を解くこと、動画の音、音楽 CD、MIDI。
  - CAF・MKV／WebM の入れ物（仮定 6）。
  - 曲名・歌手名などのタグの読み出し（仮定 10）。
  - 正典のタグとプロパティ（`sound-canon-tags`）、OS の「再生中のメディア」（`now-playing-events`）、定位とエフェクト（`flele-spatial-effects`）。
  - 曲の一覧・プレイリスト・ライブラリの管理（ゴーストと SHIORI が持つ）。
  - 公開の API・フェード・出力など、形式によらない働きの変更。
- **Adjacent expectations**:
  - 拡張子とタグをどの系統に入れるかは `sound-canon-tags` が決める。この spec はどの系統でも同じに鳴ることだけを約束する。
  - SSP の対応形式には合わせない（開発者が決めた）。

## Requirements

### Requirement 1: 足す形式の読み込みと再生
**Objective:** As a ゴーストの作者, I want iTunes や iPhone の曲がほかの形式と同じに鳴ること, so that 利用者が手元の曲を変換せずに使える

#### Acceptance Criteria
1. When 呼び手が AAC-LC か ALAC の音声を持つ M4A のファイルを鳴らすよう頼んだとき, the flele shall 今の 5 形式と同じ公開の API のまま、そのファイルを読んで鳴らす。
2. When 呼び手が ADTS の AAC-LC のファイル（`.aac`）を鳴らすよう頼んだとき, the flele shall そのファイルを読んで鳴らす。先頭に ID3 のタグが在るファイルも同じに扱う（仮定 7）。
3. When 呼び手が圧縮していない AIFF か AIFF-C のファイルを鳴らすよう頼んだとき, the flele shall そのファイルを読んで鳴らす。
4. When 呼び手が Ogg に入った Opus のファイル（`.opus`・`.ogg`）を鳴らすよう頼んだとき, the flele shall そのファイルを読んで鳴らす（仮定 1）。
5. The flele shall 足す形式を、拡張子によらずファイルの中身で見分ける。着信音（`.m4r`）とボイスメモ（`.m4a`）も、中身が基準 1 に合えば鳴らす。
6. The flele shall ループ・ループの区間・シーク・フェード・再生速度・一時停止・知らせを、足す形式の音でも、4 系統のどれでも、今の 5 形式と同じに働かせる。
7. The flele shall 足す形式のファイルも流しながら読み、音声の最初の部分をデコードできた時点で鳴らし始める。音 1 つが抱えるデコード済みの音声は、音声の長さによらない量に収める。
8. The flele shall ALAC と AIFF では 1〜8 チャンネル、AAC と Opus では 1〜2 チャンネルのファイルを受け、周波数は今の 5 形式と同じ範囲（1,000〜200,000 Hz）を受ける（仮定 3）。
9. The flele shall 足す形式を、Media Foundation の無い Windows（Media Feature Pack を入れていない N エディション）でも鳴らす（仮定 11）。
10. The flele shall ジャケットの画像や曲名などのタグを持つファイルを、それを理由に断らない。

### Requirement 2: 位置と長さ
**Objective:** As a ゲームの作者, I want 足した形式の曲でもループの区間とシークが指定した位置で働くこと, so that つなぎ目で音が飛んだり重なったりしない

#### Acceptance Criteria
1. The flele shall 足す形式の位置を、ファイルのサンプリング周波数で数える。Opus の位置は 48,000 Hz で数える。
2. Where ファイルに前後の余分の長さが書かれているとき, the flele shall その余分を鳴らさず、位置と長さにも数えない（仮定 4）。
3. Where ファイルに前後の余分の長さが書かれていないとき, the flele shall 余分を推測して除かず、デコードした最初のサンプルを位置 0 とする（仮定 4）。
4. The flele shall 足す形式の長さを、鳴るサンプルの数と一致すると分かるときだけ返し、見積もりしか無いときは「分からない」として扱う。
5. When 足す形式の音にシークを頼まれたとき、または始まりの位置を渡されたとき, the flele shall 指定した番号のサンプルちょうどから鳴らす。波形の値が先頭から続けて読んだときと同じになることは求めない。
6. When 足す形式の音がループの区間の終わりに着いたとき, the flele shall 区間の終わりの直前のサンプルの次に、区間の始まりのサンプルを鳴らす。
7. If 長さの分からない足す形式の音で、シークの位置が音声の終わり以降にあるとき, the flele shall 位置を変えず、範囲の外の誤りを呼び手に返し、記録を 1 行残す。
8. If 始まりの位置が足す形式の音声の終わり以降にあるとき, the flele shall その音を鳴らさず、終わりの知らせを「失敗（渡された値が音声の外）」で出し、記録を 1 行残す。
9. Where ループの区間を「ファイルのタグから読む」よう頼まれたとき, the flele shall Opus では Ogg Vorbis と同じコメント（`LOOPSTART` と、`LOOPLENGTH` または `LOOPEND`）を区間として使い、M4A・ADTS・AIFF ではファイルの全体を区間として扱って記録を 1 行残す（仮定 8）。

### Requirement 3: 読めないファイル
**Objective:** As a flele を組み込む開発者, I want 読めない曲が在ってもアプリが続き、鳴らない理由が分かること, so that 利用者に理由を伝えられる

#### Acceptance Criteria
1. If 足す形式のファイルの中身を読めないとき, the flele shall その音だけを鳴らさず、終わりの知らせを「失敗（形式を読めない）」で出し、ファイル名と理由の記録を 1 行残し、ほかの音を鳴らし続ける。
2. If M4A のファイルに DRM の印（`.m4p` や Apple Music のダウンロードなど）が在るとき, the flele shall 基準 1 のとおりに扱い、説明の文に、DRM つきで読めないことを書く。
3. If MP4 の入れ物の音声が AAC でも ALAC でもないとき（Opus・MP3 など、ほかの入れ物なら読める形式も含む）, the flele shall 基準 1 のとおりに扱う。
4. If MP4 の入れ物が映像を持つ、音声を持たない、または音声を 2 本以上持つとき, the flele shall 基準 1 のとおりに扱う（仮定 5）。
5. Where M4A のファイルが、1 本の音声のほかに章の名前などの文字のトラックだけを持つとき, the flele shall 文字のトラックを読まずに音声を鳴らす（仮定 5）。
6. If AAC のファイルのヘッダーに HE-AAC と書かれているとき（AAC-LC の設定の後ろに HE-AAC の印を書き足した形も含む）, the flele shall 基準 1 のとおりに扱い、説明の文に HE-AAC を読めないことを書く（仮定 2）。
7. If AAC か Opus の音声が 3 チャンネル以上であるとき, the flele shall 基準 1 のとおりに扱う（仮定 3）。
8. If AIFF-C の音声が圧縮されているとき, the flele shall 基準 1 のとおりに扱う。
9. If ファイルが MIDI・CAF・MKV／WebM であるとき, the flele shall 今と同じに「失敗（形式を読めない）」で終わらせる（仮定 6）。
10. If 足す形式のファイルが無い、または開けないとき, the flele shall 終わりの知らせを、今の 5 形式と同じ「失敗（開けない）」で出し、記録を 1 行残す。
11. If 読み手がファイルを開けた後に、長さの分かる足す形式の音声がその長さより手前で終わる、または読み取りが誤りを返したとき, the flele shall その音を止め、終わりの知らせを「失敗（途中で読めなくなった）」で出し、記録を 1 行残す。途中で切れたことを開くときに見つけた場合（切れた AIFF など）は、基準 1 のとおりに扱う。
12. The flele shall 足す形式のどの失敗でも、アプリを落とさず、メッセージボックスを出さない。

### Requirement 4: 形式ごとの Cargo の機能
**Objective:** As a flele を組み込む開発者, I want 足した形式を組み立てのときに 1 つずつ外せること, so that 使わない形式の依存とライセンスを持たずに済む

#### Acceptance Criteria
1. The flele shall 足す形式のそれぞれを、Cargo の機能 `aac`・`alac`・`aiff`・`opus` で 1 つずつ入り切りできるようにし、既定で全部を入れる（仮定 9）。
2. Where 足す形式の機能が切られているとき, the flele shall その形式の読み取りと、それだけが使う依存を組み込まない。
3. Where 足す形式の機能が切られているとき, the flele shall その形式のファイルを Requirement 3 の基準 1 のとおりに扱い、説明の文に、切られている機能の名前を書く。M4A では、中身が AAC なら `aac`、ALAC なら `alac` を書く。
4. Where Ogg のファイルの中身が Opus で、機能 `opus` が切られているとき, the flele shall 説明の文に `vorbis` でなく `opus` を書く。
5. The flele の作業 shall 既定の形・機能を全部切った形・足した機能を 1 つだけ入れた形のそれぞれで、組み立てが通ることを確かめる。
6. The flele shall 足した機能を入れた形で、x64 と arm64 の Windows 向けに組み立てられる。

### Requirement 5: 依存とライセンスの記録
**Objective:** As a リリースをする開発者, I want 足した依存のライセンスが配布物の一覧に載ること, so that MIT の配布を続けられる

#### Acceptance Criteria
1. Where 新しい外部クレートを足したとき, the flele の作業 shall そのクレートと承認の日付を `tech.md` の依存の一覧に書く。
2. Where 足したクレートが MPL-2.0 であるとき, the flele の作業 shall そのクレートに限った許可を `deny.toml` と `about.toml` の両方に足す。
3. When ライセンスの検査（`cargo deny check`）と第三者のライセンスの一覧の生成（`cargo about generate`）を走らせたとき, the 依存の確認 shall 成功し、`THIRD-PARTY-NOTICES.md` に足したクレートが載る。
4. The flele の作業 shall 外部のクレートを、フォークも `[patch]` もせずに使う。

### Requirement 6: 検体とテスト
**Objective:** As a flele を直す開発者, I want 足した形式の読み取りを音を出さずに確かめられること, so that 直しで壊れた所がすぐ分かる

#### Acceptance Criteria
1. The flele の作業 shall 足す形式の検体を、合成した短い音から作った小さなファイルとしてリポジトリに置き、外の素材を使わず、作り直す手順を検体の README に書く。
2. The flele の作業 shall 足す形式ごとに、少なくとも次を確かめるテストを持つ: 音の中身（周波数・チャンネルの数・左右の音）、長さ、途中へシークした先の位置、ループのつなぎ目、壊れたファイルと途中で切れたファイル。シークの先の値が続けて読んだときと一致しない形式（Opus など）では、検体の正弦波の位相で位置を確かめる。
3. The flele の作業 shall 前後の余分の長さが書かれた M4A と、書かれていない AAC のそれぞれで、位置 0 と長さを確かめるテストを持つ。
4. The flele の作業 shall Requirement 3 の基準 2〜8 の断るファイルと鳴らすファイルを、それぞれ確かめるテストを持つ。DRM つきの検体は合成した M4A の印だけを書き換えて作り、HE-AAC の検体は合成した音から作ってヘッダーの 2 つの書き方を両方試す。
5. Where 足す形式の機能が切られているとき, the flele のテスト shall その形式のファイルを断り、説明の文に機能の名前が入ることを確かめる。
6. The flele の作業 shall 足す検体を 1 つ 20 KB 未満にし、README を除いた検体の合計の上限を 240,000 バイトに改めて、検体の README に書く（仮定 12）。
7. The flele の作業 shall 完了の前に、iTunes か iPhone で作った DRM の無い AAC と ALAC の曲を Windows の実機で 1 曲ずつ鳴らして確かめる。曲はリポジトリに入れず、開発者に頼む（仮定 12）。

### Requirement 7: README
**Objective:** As a flele を使う開発者, I want 足した形式の条件と読めないものを README で読めること, so that 鳴らないときの理由が分かる

#### Acceptance Criteria
1. The flele の README shall 形式の表に足す形式と機能の名前を載せ、読めない形式の一覧と既定の機能の数を実際に合わせる。
2. The flele の README shall DRM つきのファイル・MIDI・HE-AAC・3 チャンネル以上の AAC と Opus を読まないことを書く。
3. The flele の README shall ヘッダーに HE-AAC と書かれていない HE-AAC のファイルが、高い音の欠けた音で鳴る場合があることを書く（仮定 2）。
4. The flele の README shall 足す形式の位置の数え方と、長さが分からないものとして扱われる場合と、ファイル全体のループのつなぎ目に前後の余分が入る場合があることを書く。
5. The flele の README shall 確かめていない環境（arm64 の実機など）を、それと分かるように書く。

## 決まっていること

| 決めたこと | 出どころ | 効く要件 |
|---|---|---|
| 音楽プレイヤーで使う一般的な形式を足し、iPod／iPhone の曲を意識する。SSP には無理に合わせない | 開発者（2026-12-23・`brief.md`） | 1 |
| 形式ごとの Cargo の機能として足す | 開発者（2026-12-23・`brief.md`）・`flele` の議 18 | 4 |
| 呼び手の口（公開の API）は変えない | `flele` の要件 2.13 | 1.1 |
| 読めない形式は「失敗（形式を読めない）」で終わりを知らせる | `flele` の要件 2.7・6.2 | 3 |
| 検体は合成した短い音から作り、外の素材を持ち込まない | `flele` の要件 16.4 | 6.1 |

下の 2 つは着地したコードを読んで確かめ直した（2026-12-30）。

- 形式ごとの読み手は公開の API から切り離されている。読み手の口 `Reader`（`crates/flele/src/reader/mod.rs` 60 行）は `pub(crate)` で、`lib.rs` の `pub use` に出ていない。
- 知らない形式と機能を切った形式は、どちらも `FailureKind::Unsupported` になり、`stream/mod.rs` が記録を 1 行残す。

## 要件の段で確かめた事実

2026-12-30 に Linux で確かめた。「測った」は、symphonia 0.6.1 を使う使い捨てのプログラムに、ffmpeg 6.1.1 で合成した検体を読ませた結果である。**Windows では何も測っていない。**

| 事実 | 根拠 |
|---|---|
| symphonia は、AAC-LC の M4A と ADTS（先頭に ID3 が在る物も）・ALAC の M4A（6 チャンネルも）・16 ビット PCM の AIFF と AIFF-C を最後まで読めた | 測った |
| symphonia の AAC は LC だけで、ヘッダーに SBR と書かれた HE-AAC と 3 チャンネル以上を断る。ヘッダーに書かれていない SBR は読み飛ばすので、高い音が欠けて鳴る見込み | 6 チャンネルは測った。HE-AAC は `research.md` の 6 節で測った。AAC-LC の後ろに書き足した形は断られず、途中で読めなくなる |
| symphonia は、M4A の先頭の余分（ffmpeg の検体では 1,024 サンプル）を除かず、余分の長さも渡さない。長さは 45,124 と返ったが、読めたのは 46,080 サンプルだった（元の音は 44,100） | 測った |
| symphonia は、600 秒の ADTS の長さを 26,569,728 サンプルと返したが、読めたのは 26,461,184 だった。断片に分けた MP4 の長さは 0 と返った。どちらもそのままでは長さに使えない | 測った |
| DRM の印（`drms`）に書き換えた M4A は、読める音声が無いファイルとして扱われた。DRM の印は、そのままでは説明の文に出ない | 測った |
| 章の付いた M4A はトラックが 2 本になる。今の `flele` は 2 本以上を断る（`reader/symphonia.rs` 77〜80 行）。画像つきの M4A は 1 本のままだった | 測った・コード |
| symphonia は Ogg の Opus の入れ物を読めるが、デコーダーを持たない | 測った |
| Opus のデコーダーのクレートは在る。例は `opus-decoder` 0.1.1（MIT OR Apache-2.0）・`opus-pure` 0.2.7（BSD-3-Clause）・`opus` 0.4.0（MIT/Apache-2.0・libopus を呼ぶ）。動かした結果は `research.md` の 4 節に在り、`opus-decoder` は遅く音も違うので候補から外れた | crates.io・測った |
| symphonia で AAC・ALAC・AIFF を足すと、MPL-2.0 のクレートが 3 つ増える（`symphonia-codec-aac`・`symphonia-codec-alac`・`symphonia-format-isomp4`）。AIFF は、今引いている `symphonia-format-riff` に入っている | 測った（`Cargo.lock`） |
| Microsoft の文書「Supported codecs」は、Windows に入っているコーデックの表に、MP4 と ADTS の HE-AAC、MP4 の ALAC を載せている。AIFF と Opus は載っていない。N エディションと arm64 の違いは、この文書に書かれていない | 文書 |
| 今の見分けは、頭の 16 バイトだけを見る。M4A の AAC と ALAC、Ogg の Vorbis と Opus は、この範囲では区別できない。機能 `vorbis` を切ると、Opus のファイルの説明の文にも `vorbis` と出る。先頭に ID3 の在る ADTS は `mp3` と見分けられる | コード（`reader/mod.rs` 125〜178 行） |
| 今の検体は README を除いて 117,153 バイトで、上限の 120,000 バイトまで 2,847 バイトしか残っていない | 測った |

## 未決の項目

番号は本文の「（仮定 n）」に対応する。

1. **足す形式**: AAC・ALAC・AIFF・Opus の 4 つと仮定した（`brief.md` の案）。Opus だけは symphonia で読めず、別のデコーダーの依存が要る。iPhone の曲には要らないので、外すか別の spec に分ける案も在る。
2. **HE-AAC**: 対象から外すと仮定した。ヘッダーで分かる物は失敗にし、分からない物は高い音の欠けた音で鳴るのを受け入れる。鳴らすなら、Rust だけのデコーダー `aac-decoder`（MIT・公開から 1 か月未満の 0.0 版）を足す案が在り、仮定 11 とも両立する（`research.md` の 6 節）。
3. **チャンネルの数**: AAC と Opus は 1〜2 チャンネルだけと仮定した。3 チャンネル以上の曲も対象にするかを決める。
4. **前後の余分**: MP3 と同じ決まり（ファイルに書かれていれば除き、無ければ推測しない）と仮定した。M4A では、iTunes の `iTunSMPB` と、入れ物の編集リストの 2 つの書き方が在る。両方を見るか、食い違うときにどちらを使うかも決める。
5. **2 本以上のトラック**: 映像つきと音声 2 本以上は、WMA と同じに断ると仮定した。章の名前だけのトラックは読み飛ばして鳴らす。章ごとの画像を映像のトラックとして持つポッドキャストは、この仮定では断られる。
6. **CAF**: 対象の案（1）に無いので外すと仮定した。`brief.md` は読み手の案 A に `caf` を挙げている。ffmpeg の ALAC の CAF では、symphonia のシークが誤りになった（測った）。
7. **`.aac`（ADTS）**: 入れると仮定した。全体の長さがファイルに書かれていないので、途中で切れたファイルを失敗にできない場合が在る。
8. **ループのタグ**: Opus は Ogg Vorbis と同じに読み、M4A・ADTS・AIFF では読まないと仮定した。
9. **機能の名前と既定**: `aac`・`alac`・`aiff`・`opus` の 4 つを既定で全部入れると仮定した（`flele` の議 18 にそろえた）。既定に入れると、使い手が何もしなくても依存が増える。
10. **曲名などのタグの読み出し**: この spec に入れず、別の spec で扱うと仮定した。入れると公開の API が変わり、「呼び手の口を変えない」決めと合わない。受け先の spec はまだ無い。
11. **読み手**: 選ぶのは設計の段だが、N エディションでも鳴ること（要件 1.9）を仮定したので、実質は symphonia の案になる。Media Foundation の案は HE-AAC を読める見込みが在る一方、N エディションで鳴らず、文書の表に AIFF と Opus が無い。Windows での測定はしていない。
12. **検体と実機での確認**: 検体の合計の上限は 240,000 バイトと仮定した。iTunes・iPhone が作る M4A は手元で作れない。HE-AAC の検体は `chelys-aac` で合成できた（`research.md` の 10 節）。実物の曲は、開発者が Windows で 1 曲ずつ鳴らして確かめると仮定した。
13. **SSP が再生できる形式**: 測らないと仮定した（SSP には無理に合わせない決めのため）。
