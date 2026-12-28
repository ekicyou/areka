# Requirements Document

## Project Description (Input)
**誰が困っているか**: 音声に WMA のファイルを使うゴーストの作者と、`flele` を組み込む開発者。正典（ukadoc）の `\_v[ファイル名]` は、wave・mp3・wma を再生すると書いている。

**今の状況**: `flele` は wav・Ogg Vorbis・FLAC・MP3 の 4 形式を読む。WMA のファイルは「形式を読めない」の失敗になる。デコードに使っている symphonia は WMA を読めないが、Windows の Media Foundation は読める。ただし N エディションには、Media Feature Pack を入れるまで Media Foundation が無い。

**何を変えるか**: `flele` に WMA の読み手を足し、ほかの形式と同じ口で鳴らせるようにする。Windows に WMA を読む機能が無いときは、WMA のファイルだけを失敗にする。Cargo の機能 `wma` で入り切りできるようにする。詳細は `brief.md` に書いた。

## Introduction
この spec は、`flele` の要件 2.1・2.8・15.12・15.13・16.5 のうち、WMA の分を受け継ぐ。`flele` の公開の API は変えない。areka はまだ `flele` を呼んでいないので、この spec だけでは areka の動きは変わらない。`\_v` で WMA が鳴るのは、`sound-canon-tags` がタグを `flele` につないだ後である。

語は `flele` の要件（`.kiro/specs/completed/flele/requirements.md`）と同じ意味で使う。この文書で足す語は次の 2 つである。

- **WMA のファイル**: Windows Media Audio の音声を 1 本だけ持ち、映像を持たない ASF のファイル。形式は拡張子でなく、ファイルの頭の並びで見分ける。
- **WMA を読む機能**: Windows が持つ Media Foundation と WMA のデコーダー。どちらかが無い状態を「WMA を読む機能が無い」と書く。

「（仮）」を付けた基準は、`brief.md` だけでは決まらなかったので、末尾の「未決の項目」の仮定で書いた。

## Boundary Context
- **In scope**:
  - WMA のファイルの読み取りと再生。
  - WMA を読む機能が無い Windows での扱い。
  - Cargo の機能 `wma`。
  - 検体とテスト、README の WMA の条件。
- **Out of scope**:
  - AAC・Apple Lossless・AIFF・Opus（`flele-music-formats`）。
  - 正典のタグとプロパティ（`sound-canon-tags`）。
  - DRM つきのファイルを解くこと。
  - 映像つきのファイル（`.wmv`）の再生、曲名などのタグの読み出し。
  - 公開の API・ループ・フェード・出力など、形式によらない働きの変更。
- **Adjacent expectations**:
  - `sound-canon-tags` は、正典の wma の約束をこの spec で満たされたものとして使う。
  - `flele-music-formats` は、Media Foundation で読む案を選んだときに、この spec の仕組みを使う。
  - 触るのは `crates/flele/` と、`crates/tool-bindings/src/` の `main.rs`・`flele.wma.txt` だけにする。

## Requirements

### Requirement 1: WMA の読み込みと再生
**Objective:** As a ゴーストの作者, I want WMA のファイルがほかの形式と同じに鳴ること, so that 手元の素材を変換せずに使える

#### Acceptance Criteria
1. When 呼び手が WMA のファイルを鳴らすよう頼んだとき, the flele shall ほかの形式と同じ公開の API のまま、そのファイルを読んで鳴らす。
2. The flele shall WMA のファイルを、拡張子によらずファイルの頭の並びで見分ける。
3. The flele shall ループ・ループの区間・シーク・フェード・再生速度・一時停止・知らせを、WMA の音でもほかの形式の音と同じに働かせる。
4. The flele shall WMA のファイルも流しながら読み、音声の最初の部分をデコードできた時点で鳴らし始める。音 1 つが抱えるデコード済みの音声は、音声の長さによらない量に収める。
5. When WMA の音が終わる、または止められたとき, the flele shall その音を読むために使った資源を解放し、開いている別の WMA の音を鳴らし続ける。
6. The flele shall WMA でも、ほかの形式と同じ範囲のチャンネルの数（1〜8）とサンプリング周波数（1,000〜200,000 Hz）を受け、範囲の外のファイルを Requirement 3 の基準 1 のとおりに扱う。
7. The flele shall WMA を読む機能がデコードできる種類の WMA（Standard・Professional・Lossless・Voice）を、種類で断らずに鳴らす（仮・未決 4）。

### Requirement 2: 位置と長さ
**Objective:** As a ゲームの作者, I want WMA の曲でもループの区間とシークが指定した位置で働くこと, so that つなぎ目で音が飛んだり重なったりしない

#### Acceptance Criteria
1. The flele shall WMA の位置を、Windows がデコードした最初のサンプルを 0 として、ファイルのサンプリング周波数で数える（仮・未決 5）。
2. When WMA の音にシークを頼まれたとき、または始まりの位置を渡されたとき, the flele shall 指定した番号のサンプルちょうどから鳴らす（仮・未決 3）。
3. When WMA の音がループの区間の終わりに着いたとき, the flele shall 区間の終わりの直前のサンプルの次に、区間の始まりのサンプルを鳴らす。
4. The flele shall WMA の長さを「分からない」として扱い、状態の読み出しでも長さを返さない。
5. If シークの位置が WMA の音声の終わり以降にあるとき, the flele shall 位置を変えず、範囲の外の誤りを呼び手に返し、記録を 1 行残す。
6. If 始まりの位置が WMA の音声の終わり以降にあるとき, the flele shall その音を鳴らさず、終わりの知らせを「失敗（渡された値が音声の外）」で出し、記録を 1 行残す。
7. Where 長さの分からない WMA をループするよう頼まれ、区間を省かれたとき, the flele shall ファイルの終わりまで鳴らしてから先頭へ戻り、止められるまで繰り返す。
8. If ループの区間の終わりに着く前に WMA のファイルが終わったとき, the flele shall その音を止め、終わりの知らせを「失敗（途中で読めなくなった）」で出し、記録を 1 行残す。
9. Where ループの区間を「ファイルのタグから読む」よう頼まれたとき, the flele shall WMA のタグを読まず、ファイルの全体を区間として扱い、記録を 1 行残す。

### Requirement 3: 読めないファイルと、WMA を読む機能が無い Windows
**Objective:** As a flele を組み込む開発者, I want WMA を読めない環境でもアプリが起動し、ほかの音が鳴ること, so that N エディションの利用者にも同じ実行ファイルを配れる

#### Acceptance Criteria
1. If WMA の頭の並びを持つファイルの中身を読めない（DRM つき・壊れている・デコーダーの無い種類）とき, the flele shall その音だけを鳴らさず、終わりの知らせを「失敗（形式を読めない）」で出し、ファイル名と理由の記録を 1 行残し、ほかの音を鳴らし続ける。
2. If ASF のファイルが映像を持つ、音声を持たない、または音声を 2 本以上持つとき, the flele shall 基準 1 のとおりに扱う（仮・未決 1）。
3. If WMA を読む機能が無い Windows で WMA のファイルを鳴らすよう頼まれたとき, the flele shall 基準 1 のとおりに扱い、説明の文に、Windows に WMA を読む機能が無いことを書く。
4. While Windows に WMA を読む機能が無い間, the flele を使う実行ファイル shall 起動し、WMA のほかの形式を鳴らす。
5. If WMA のファイルが無い、または開けないとき, the flele shall 終わりの知らせを、ほかの形式と同じ「失敗（開けない）」で出し、記録を 1 行残す。
6. If 鳴らしている途中で WMA の読み取りが誤りを返したとき, the flele shall その音を止め、終わりの知らせを「失敗（途中で読めなくなった）」で出し、記録を 1 行残す。
7. If 途中で切れた WMA のファイルが、読み取りの誤りを出さずに終わったとき, the flele shall そこを音声の終わりとして扱い、終わりの知らせを「最後まで鳴った」で出す（仮・未決 2）。
8. The flele shall WMA のどの失敗でも panic せず、メッセージボックスを出さない。

### Requirement 4: Cargo の機能 `wma`
**Objective:** As a flele を組み込む開発者, I want WMA の読み取りを組み立てのときに外せること, so that 使わない Windows の機能を呼ぶコードを持たずに済む

#### Acceptance Criteria
1. The flele shall WMA の読み取りを Cargo の機能 `wma` で入り切りできるようにし、既定では `wav`・`vorbis`・`flac`・`mp3`・`wma` の 5 つ全部を入れる。
2. Where 機能 `wma` が切られているとき, the flele shall Media Foundation を呼ぶコードを組み込まない。
3. Where 機能 `wma` が切られているとき, the flele shall WMA のファイルを Requirement 3 の基準 1 のとおりに扱い、説明の文に、機能 `wma` が切られていることを書く。
4. Where 機能 `wma` だけが入っているとき, the flele shall symphonia を組み込まずに WMA のファイルを鳴らす。
5. The flele の作業 shall 既定の形・機能を全部切った形・`wma` だけを入れた形・`wma` だけを切った形のそれぞれで、組み立てが通ることを確かめる。
6. The flele shall 機能 `wma` を入れた形で、x64 と arm64 の Windows 向けに組み立てられる。
7. The flele shall 新しい外部クレートを足さず、`Cargo.lock` を変えない。
8. The flele shall 束縛の型を公開の API に出さない（`tools/bindings-api-guard.ps1` が成功する）。

### Requirement 5: 検体とテスト
**Objective:** As a flele を直す開発者, I want WMA の読み取りを音を出さずに確かめられること, so that 直しで壊れた所がすぐ分かる

#### Acceptance Criteria
1. The flele の作業 shall WMA の検体を、合成した短い音から作った小さなファイルとしてリポジトリに置き、外の素材を使わず、作り直す手順を検体の README に書く。
2. The flele の作業 shall 検体を使って、少なくとも次を確かめるテストを持つ: 音の中身（周波数・チャンネルの数・左右の音）、途中へシークした先の位置、ループのつなぎ目、終わりより後ろへのシークを断ること、壊れたファイルを断ること。
3. The flele の作業 shall WMA を読む機能が無い場合の扱い（Requirement 3 の基準 3）を、WMA を読む機能が在る機械でも確かめられるテストを持つ。
4. If テストを走らせた機械に WMA を読む機能が無いとき, the WMA のテスト shall 飛ばしたことを出力に示して成功で終わる。
5. If WMA を読む機能が在る機械で検体を読めないとき, the WMA のテスト shall 飛ばさずに失敗する。
6. Where 機能 `wma` が切られているとき, the flele のテスト shall WMA の頭の並びを断り、説明の文に `wma` が入ることを確かめる。
7. The 検体の README shall 検体の合計の大きさの上限を、WMA の検体を足した後の値で書く（仮・未決 6）。

### Requirement 6: README
**Objective:** As a flele を使う開発者, I want WMA が鳴る条件と位置の数え方を README で読めること, so that 鳴らないときの理由が分かる

#### Acceptance Criteria
1. The flele の README shall 形式の表に WMA と機能 `wma` を載せ、読めない形式の一覧から WMA を除き、既定の機能の数を実際に合わせる。
2. The flele の README shall N エディションの Windows では Media Feature Pack を入れるまで WMA だけが失敗になることを書く。
3. The flele の README shall WMA の位置の数え方と、長さが分からないものとして扱われることを書く。
4. The flele の README shall DRM つきのファイルを読まないことを書く。
5. While WMA の音を鳴らしている間にファイルの名前の付け替えと削除ができないとき, the flele の README shall そのことと、ほかの形式ではできることを書く（仮・未決 7）。

## 決まっていること（`flele` の要件と設計の討議で承認済み・2026-12-23）

| 決めたこと | 効く要件 |
|---|---|
| 読み手は Media Foundation の `IMFSourceReader`。DLL は使うときに動的に読む | 3.3・3.4・4.2 |
| 機能の名前は `wma` で、既定に入れる。切った形の失敗の説明の文には、機能が切られていることを書く | 4.1〜4.3 |
| 呼び手の口（公開の API）は変えない | 1.1 |
| WMA を読む機能が無い機械では、WMA のテストは飛ばしたことを出力に示して成功で終わる | 5.4 |
| 検体は、合成した短い音を変換した小さなファイルをリポジトリに置く。外の素材は使わない | 5.1 |

## 未決の項目（要件討議で決める）

| 番号 | 決めること | この文書で置いた仮定 | 効く要件 |
|---|---|---|---|
| 未決 1 | 映像つき（`.wmv`）と、音声が 2 本以上の ASF のファイルの扱い。頭の並びは WMA と同じである | 「形式を読めない」の失敗にする。`flele` は、2 本以上のストリームを持つ Ogg も断っている | 3.2 |
| 未決 2 | 途中で切れたファイルの扱い。切れたファイルも壊れたファイルも、読み取りの誤りを出さずに早く終わる（測った）。ヘッダーの時間は元の長さのままなので、比べれば見分けられる | 読み取りの誤りが出なければ「最後まで鳴った」にする。もう 1 つの案は、ヘッダーの時間より大きく手前で終わったら失敗にする | 2.4・3.7 |
| 未決 3 | シークの正確さ。Windows の WMA のシークは、指定した位置より後ろへ移ることがあり、サンプルの時刻はミリ秒の刻みである（測った） | 指定した番号ちょうどを求める。Standard と Professional は、手前へシークして時刻を丸めれば、試した位置のすべてで番号が正しく決まった。Voice はこの方法を使えず、先頭から読み直すことになる | 2.2・2.3 |
| 未決 4 | 鳴らす WMA の種類と、検体で確かめる種類 | Windows がデコードできる種類は全部鳴らす。検体は Standard の 1 種類だけにする | 1.7・5.2 |
| 未決 5 | 先頭と末尾にエンコーダーが足した余分の扱い | 取り除かず、デコードした最初のサンプルを 0 と数える（LAME のタグの無い MP3 と同じ）。測った範囲では先頭の余分は無く、末尾に最大 33 ミリ秒の余分が在った。ファイル全体のループでは、つなぎ目にその分が入ることがある | 2.1・2.7 |
| 未決 6 | 検体の大きさ。今の検体の README は合計を 100 KB 未満と決めていて、今のフォルダは README を含めて 99,304 バイトである | WMA の検体は 1 つで 20 KB 未満にし、合計の上限を 120 KB に改める | 5.1・5.7 |
| 未決 7 | 鳴らしている間のファイルの名前の付け替えと削除。`brief.md` の開き方でもできる（測った）。できないのは、ほかのプログラムが書き込みで開くことで、ほかの形式ではできる | 6.5 の「できないとき」は成り立たない。書き込みで開けないことを受け入れるか、ほかの形式とそろえるかを決める | 6.5 |
