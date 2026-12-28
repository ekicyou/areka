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

要件討議（2026-12-28）で決めたことは、末尾の「要件討議で決めたこと」にまとめた。測った結果は `research.md` に書いた。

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
  - 触るのは `crates/flele/` と、`crates/tool-bindings/src/` の `main.rs`・`flele.wma.txt` と、`crates/log-capture-kit/tests/workspace_scan/mod.rs` の指示書の数だけにする。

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
7. The flele shall WMA を読む機能がデコードできる WMA を、種類（Standard・Professional・Lossless・Voice）を理由に断らず鳴らす。

### Requirement 2: 位置と長さ
**Objective:** As a ゲームの作者, I want WMA の曲でもループの区間とシークが指定した位置で働くこと, so that つなぎ目で音が飛んだり重なったりしない

#### Acceptance Criteria
1. The flele shall WMA の位置を、Windows がデコードした最初のサンプルを 0 として、ファイルのサンプリング周波数で数え、末尾にエンコーダーが足した余分を取り除かない。
2. When WMA の音にシークを頼まれたとき、または始まりの位置を渡されたとき, the flele shall 種類によらず、指定した番号のサンプルちょうどから鳴らす。波形の値が、先頭から続けて読んだときと同じになることは求めない。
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
2. If ASF のファイルが映像を持つ、音声を持たない、または音声を 2 本以上持つとき, the flele shall 基準 1 のとおりに扱う。
3. If WMA を読む機能が無い Windows で WMA のファイルを鳴らすよう頼まれたとき, the flele shall 基準 1 のとおりに扱い、説明の文に、Windows に WMA を読む機能が無いことを書く。
4. While Windows に WMA を読む機能が無い間, the flele を使う実行ファイル shall 起動し、WMA のほかの形式を鳴らす。
5. If WMA のファイルが無い、または開けないとき, the flele shall 終わりの知らせを、ほかの形式と同じ「失敗（開けない）」で出し、記録を 1 行残す。
6. If 鳴らしている途中で WMA の読み取りが誤りを返したとき, the flele shall その音を止め、終わりの知らせを「失敗（途中で読めなくなった）」で出し、記録を 1 行残す。
7. If WMA の音声が、ファイルのヘッダーに書かれた時間より 1 秒以上手前で終わったとき, the flele shall 途中で切れたか壊れたファイルとみなし、基準 6 のとおりに扱う。ヘッダーに時間が無いファイルでは、この基準を使わない。
8. While WMA の音を鳴らしている間, the flele shall ほかのプログラムによるそのファイルの名前の付け替え・削除・書き込みで開くことを、ほかの形式と同じに妨げない。
9. The flele shall WMA のどの失敗でも panic せず、メッセージボックスを出さない。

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
2. The flele の作業 shall 検体を使って、少なくとも次を確かめるテストを持つ: 音の中身（周波数・チャンネルの数・左右の音）、途中へシークした先の位置、ループのつなぎ目、終わりより後ろへのシークを断ること、壊れたファイルを断ること、途中で切れたファイルを失敗にすること。
3. The flele の作業 shall WMA を読む機能が無い場合の扱い（Requirement 3 の基準 3）を、WMA を読む機能が在る機械でも確かめられるテストを持つ。
4. If テストを走らせた機械に WMA を読む機能が無いとき, the WMA のテスト shall 飛ばしたことを出力に示して成功で終わる。
5. If WMA を読む機能が在る機械で検体を読めないとき, the WMA のテスト shall 飛ばさずに失敗する。
6. Where 機能 `wma` が切られているとき, the flele のテスト shall WMA の頭の並びを断り、説明の文に `wma` が入ることを確かめる。
7. The flele の作業 shall WMA の検体を 1 つ 20 KB 未満にし、README を除いた検体の合計の上限を 120 KB に改めて、検体の README に書く。

### Requirement 6: README
**Objective:** As a flele を使う開発者, I want WMA が鳴る条件と位置の数え方を README で読めること, so that 鳴らないときの理由が分かる

#### Acceptance Criteria
1. The flele の README shall 形式の表に WMA と機能 `wma` を載せ、読めない形式の一覧から WMA を除き、既定の機能の数を実際に合わせる。
2. The flele の README shall N エディションの Windows では Media Feature Pack を入れるまで WMA だけが失敗になることを書く。
3. The flele の README shall WMA の位置の数え方と、長さが分からないものとして扱われることと、ファイル全体のループではつなぎ目に末尾の余分が入る場合があることを書く。
4. The flele の README shall DRM つきのファイルを読まないことを書く。
5. The flele の README shall 鳴ることを確かめた WMA の種類を書き、確かめていない種類をそれと分かるように書く。
6. The flele の README shall Standard と Professional のほかの WMA、ヘッダーに時間の無い WMA、音声が遅れて始まる WMA では、長い曲の後ろへ戻るループとシークで音が途切れる場合があることを書く。

## 決まっていること（`flele` の要件と設計の討議で承認済み・2026-12-23）

| 決めたこと | 効く要件 |
|---|---|
| 読み手は Media Foundation の `IMFSourceReader`。DLL は使うときに動的に読む | 3.3・3.4・4.2 |
| 機能の名前は `wma` で、既定に入れる。切った形の失敗の説明の文には、機能が切られていることを書く | 4.1〜4.3 |
| 呼び手の口（公開の API）は変えない | 1.1 |
| WMA を読む機能が無い機械では、WMA のテストは飛ばしたことを出力に示して成功で終わる | 5.4 |
| 検体は、合成した短い音を変換した小さなファイルをリポジトリに置く。外の素材は使わない | 5.1 |

## 要件討議で決めたこと（2026-12-28 承認）

| 議題 | 決めたこと | 理由 | 効く要件 |
|---|---|---|---|
| シークの正確さ | 位置は必ずちょうどにする。Standard と Professional は、手前へ移って時刻を丸め、読み捨てて合わせる。ほかの種類と、位置に確信が持てないときは、先頭から読み直す。波形の値の一致は求めない | 丸める方法は、測った 4,200 回すべてで正しかった。先頭からの読み直しは長い曲で遅い | 2.2・2.3・6.6 |
| 途中で切れたファイル | ヘッダーの時間より 1 秒以上手前で終わったら失敗にする | 切れたファイルも誤りを出さずに終わる。正常なファイルのずれは最大約 45 ミリ秒だった。ほかの形式も、長さが分かれば失敗にしている | 3.7・5.2 |
| 鳴らしている間のファイル | ほかの形式とそろえ、書き込みで開くことも妨げない | WMA だけの制限を作らない | 3.8 |
| 映像つき・音声 2 本以上 | 「形式を読めない」の失敗にする | 正典に在るのは wma だけで、2 本以上のストリームを持つ Ogg も断っている | 3.2 |
| WMA の種類 | 種類を理由に断らない。README には確かめた種類を書く | Lossless は検体を作れず、確かめられなかった | 1.7・6.5 |
| 末尾の余分 | 取り除かず、README に書く | 正しい終わりを知る手段が無い。測った余分は最大 33 ミリ秒で、先頭には無かった | 2.1・2.7・6.3 |
| 検体の大きさ | 1 つ 20 KB 未満、README を除いた合計 120 KB 未満 | 途中へのシークを確かめるには、1 秒より長い音が要る | 5.1・5.7 |
