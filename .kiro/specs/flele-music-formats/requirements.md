# Requirements Document

## Project Description (Input)
**誰が困っているか**: iTunes や iPhone で貯めた曲（`.m4a`）を、ゴーストの音楽プレイヤーの機能で鳴らしたい利用者とゴーストの作者。

**今の状況**: `flele` は wav・Ogg Vorbis・FLAC・MP3・WMA の 5 形式を読む。`.m4a` のファイルは「形式を読めない」の失敗になる。areka はまだ `flele` を呼んでいない。

**何を変えるか**: 音楽プレイヤーで使う一般的な形式を `flele` に足し、今の 5 形式と同じ口で鳴らせるようにする。形式ごとに Cargo の機能で入り切りできるようにする。DRM つきなどの読めないファイルは「形式を読めない」の失敗にする。詳細は `brief.md` に書いた。

## Introduction
この spec は `flele` の要件 2.13（形式を足しても呼び手の口を変えない）と 15.12・15.13（形式ごとの機能）に沿って、読める形式を足す。あわせて、曲名などのタグを読む関数を 1 つ足す。`flele` の今の公開の型と関数は変えない。areka は `flele` を呼んでいないので、この spec だけでは areka の動きは変わらない。

要件の討議（2026-12-30）で決めたことは「決まっていること」に書いた。答えを待っている 1 件には「保留 A」と書き、末尾の「保留の項目」と対応させた。

語は `flele` の要件（`.kiro/specs/completed/flele/requirements.md`）と同じ意味で使う。この文書で足す語は次のとおりである。

- **M4A のファイル**: MP4 の入れ物に音声を入れたファイル。拡張子は `.m4a`・`.m4r`・`.mp4` などで、中身は AAC か ALAC が多い。
- **AAC-LC**: iTunes の曲で普通に使われる AAC の種類。
- **HE-AAC**: 低いビットレート向けの AAC の種類。AAC-LC の音に、高い音を補うデータ（SBR）などを足して持つ。
- **ALAC**: Apple Lossless。
- **足す形式**: AAC・ALAC・AIFF・Opus の 4 つ。
- **前後の余分**: エンコーダーが音の先頭と末尾に足す、元の音に無いサンプル。
- **章のトラック**: M4A で、章の名前か章の画像として音声のトラックから指されているトラック。
- **曲のタグ**: 題名・歌手・アルバムの歌手・アルバム・ジャンル・年・曲番号・表紙の画像の 8 つ。正典のプロパティ `currentghost.sound(…).meta.*` の 8 葉にあたる。

## Boundary Context
- **In scope**:
  - 足す形式の読み取りと再生。
  - 曲のタグの読み出し（今の 5 形式も含む）。
  - 前後の余分・位置・長さの扱い。
  - 読めないファイル（DRM つき・対象の外の形式・壊れたファイル）の失敗。
  - 形式ごとの Cargo の機能。
  - 検体とテスト、README、足した依存とライセンスの記録。
- **Out of scope**:
  - 今の 5 形式の読み取りの変更。
  - DRM を解くこと、動画の音、音楽 CD、MIDI。
  - CAF・MKV／WebM の入れ物。
  - 曲のタグを `meta.*` の 8 葉につなぐことと、表紙の画像をファイルに書き出して消すこと（`sound-canon-tags`）。
  - 正典の音のタグとプロパティ（`sound-canon-tags`）、OS の「再生中のメディア」（`now-playing-events`）、定位とエフェクト（`flele-spatial-effects`）。
  - 曲の一覧・プレイリスト・ライブラリの管理（ゴーストと SHIORI が持つ）。
  - 公開の API・フェード・出力など、形式によらない働きの変更。
- **Adjacent expectations**:
  - 拡張子とタグをどの系統に入れるかは `sound-canon-tags` が決める。この spec はどの系統でも同じに鳴ることだけを約束する。
  - `meta.*` の 8 葉へのつなぎは `sound-canon-tags` が持つ。着地の順は、この spec を先にする。`sound-canon-tags` が先に着地したときは、この spec の最後のタスクでつなぐ。
  - SSP の対応形式には合わせない（開発者が決めた）。

## Requirements

### Requirement 1: 足す形式の読み込みと再生
**Objective:** As a ゴーストの作者, I want iTunes や iPhone の曲がほかの形式と同じに鳴ること, so that 利用者が手元の曲を変換せずに使える

#### Acceptance Criteria
1. When 呼び手が AAC-LC か ALAC の音声を持つ M4A のファイルを鳴らすよう頼んだとき, the flele shall 今の 5 形式と同じ公開の API のまま、そのファイルを読んで鳴らす。
2. When 呼び手が ADTS の AAC-LC のファイル（`.aac`）を鳴らすよう頼んだとき, the flele shall そのファイルを読んで鳴らす。先頭に ID3 のタグが在るファイルも同じに扱う。
3. When 呼び手がAIFF か、中身が PCM・μ-law・A-law のどれかである AIFF-C のファイルを鳴らすよう頼んだとき, the flele shall そのファイルを読んで鳴らす。
4. When 呼び手が Ogg に入った Opus のファイル（`.opus`・`.ogg`）を鳴らすよう頼んだとき, the flele shall そのファイルを読んで鳴らす。
5. The flele shall 足す形式を、拡張子によらずファイルの中身で見分ける。着信音（`.m4r`）とボイスメモ（`.m4a`）も、中身が基準 1 に合えば鳴らす。
6. The flele shall ループ・ループの区間・シーク・フェード・再生速度・一時停止・知らせを、足す形式の音でも、4 系統のどれでも、今の 5 形式と同じに働かせる。
7. The flele shall 足す形式のファイルも流しながら読み、音声の最初の部分をデコードできた時点で鳴らし始める。音 1 つが抱えるデコード済みの音声は、音声の長さによらない量に収める。
8. The flele shall ALAC と AIFF では 1〜8 チャンネル、AAC と Opus では 1〜2 チャンネルのファイルを受け、周波数は今の 5 形式と同じ範囲（1,000〜200,000 Hz）を受ける。ALAC の各チャンネルは、ファイルに書かれた位置のとおりに左右へ混ぜる。
9. The flele shall 足す形式を、Media Foundation の無い Windows（Media Feature Pack を入れていない N エディション）でも鳴らす。
10. The flele shall ジャケットの画像や曲名などのタグを持つファイルを、それを理由に断らない。

### Requirement 2: 位置と長さ
**Objective:** As a ゲームの作者, I want 足した形式の曲でもループの区間とシークが指定した位置で働くこと, so that つなぎ目で音が飛んだり重なったりしない

#### Acceptance Criteria
1. The flele shall 足す形式の位置を、ファイルのサンプリング周波数で数える。Opus の位置は 48,000 Hz で数える。
2. Where ファイルに前後の余分の長さが書かれているとき, the flele shall その余分を鳴らさず、位置と長さにも数えない。M4A では `iTunSMPB` を使い、無ければ編集リストを使う。書かれた値がファイルの音声の長さと合わないときは、書かれていないものとして扱う。
3. Where ファイルに前後の余分の長さが書かれていないとき, the flele shall 余分を推測して除かず、デコードした最初のサンプルを位置 0 とする。
4. The flele shall 足す形式の長さを、鳴るサンプルの数と一致すると分かるときだけ返し、見積もりしか無いときは「分からない」として扱う。
5. When 足す形式の音にシークを頼まれたとき、または始まりの位置を渡されたとき, the flele shall 指定した番号のサンプルちょうどから鳴らす。波形の値が先頭から続けて読んだときと同じになることは求めない。
6. When 足す形式の音がループの区間の終わりに着いたとき, the flele shall 区間の終わりの直前のサンプルの次に、区間の始まりのサンプルを鳴らす。
7. If 長さの分からない足す形式の音で、シークの位置が音声の終わり以降にあるとき, the flele shall 位置を変えず、範囲の外の誤りを呼び手に返し、記録を 1 行残す。
8. If 始まりの位置が足す形式の音声の終わり以降にあるとき, the flele shall その音を鳴らさず、終わりの知らせを「失敗（渡された値が音声の外）」で出し、記録を 1 行残す。
9. Where ループの区間を「ファイルのタグから読む」よう頼まれたとき, the flele shall Opus では Ogg Vorbis と同じコメント（`LOOPSTART` と、`LOOPLENGTH` または `LOOPEND`）を区間として使い、M4A・ADTS・AIFF ではファイルの全体を区間として扱って記録を 1 行残す。

### Requirement 3: 読めないファイル
**Objective:** As a flele を組み込む開発者, I want 読めない曲が在ってもアプリが続き、鳴らない理由が分かること, so that 利用者に理由を伝えられる

#### Acceptance Criteria
1. If 足す形式のファイルの中身を読めないとき, the flele shall その音だけを鳴らさず、終わりの知らせを「失敗（形式を読めない）」で出し、ファイル名と理由の記録を 1 行残し、ほかの音を鳴らし続ける。
2. If M4A のファイルに DRM の印（`.m4p` や Apple Music のダウンロードなど）が在るとき, the flele shall 基準 1 のとおりに扱い、説明の文に、DRM つきで読めないことを書く。
3. If MP4 の入れ物の音声が AAC でも ALAC でもないとき（Opus・MP3 など、ほかの入れ物なら読める形式も含む）, the flele shall 基準 1 のとおりに扱う。
4. If MP4 の入れ物が映像を持つ、音声を持たない、または音声を 2 本以上持つとき, the flele shall 基準 1 のとおりに扱う。章のトラックは、この映像にも音声にも数えない。
5. Where M4A のファイルが、1 本の音声のほかに章のトラック（文字でも画像でも）か文字のトラックだけを持つとき, the flele shall それらを読まずに音声を鳴らし、章の長さによらず、音声のどの位置へもシークできるようにする。
6. If AAC のファイルのヘッダーに HE-AAC と書かれているとき（AAC-LC の設定の後ろに HE-AAC の印を書き足した形も含む）, the flele shall 基準 1 のとおりに扱い、説明の文に HE-AAC を読めないことを書く。
7. If AAC か Opus の音声が 3 チャンネル以上であるとき, the flele shall 基準 1 のとおりに扱う。
8. If AIFF-C の音声が PCM・μ-law・A-law のどれでもないとき, the flele shall 基準 1 のとおりに扱う。
9. If ファイルが MIDI・CAF・MKV／WebM であるとき, the flele shall 今と同じに「失敗（形式を読めない）」で終わらせる。
10. If 足す形式のファイルが無い、または開けないとき, the flele shall 終わりの知らせを、今の 5 形式と同じ「失敗（開けない）」で出し、記録を 1 行残す。
11. If 読み手がファイルを開けた後に、長さの分かる足す形式の音声がその長さより手前で終わる、または読み取りが誤りを返したとき, the flele shall その音を止め、終わりの知らせを「失敗（途中で読めなくなった）」で出し、記録を 1 行残す。途中で切れたことを開くときに見つけた場合（切れた AIFF など）は、基準 1 のとおりに扱う。
12. The flele shall 足す形式のどの失敗でも、アプリを落とさず、メッセージボックスを出さない。

### Requirement 4: 形式ごとの Cargo の機能
**Objective:** As a flele を組み込む開発者, I want 足した形式を組み立てのときに 1 つずつ外せること, so that 使わない形式の依存とライセンスを持たずに済む

#### Acceptance Criteria
1. The flele shall 足す形式のそれぞれを、Cargo の機能 `aac`・`alac`・`aiff`・`opus` で 1 つずつ入り切りできるようにし、`aac`・`alac`・`aiff` を既定で入れる。`opus` を既定で入れるかは保留 A の答えに合わせる。
2. Where 足す形式の機能が切られているとき, the flele shall その形式の読み取りと、それだけが使う依存を組み込まない。
3. Where 足す形式の機能が切られているとき, the flele shall その形式のファイルを Requirement 3 の基準 1 のとおりに扱い、説明の文に、切られている機能の名前を書く。M4A では、中身が AAC なら `aac`、ALAC なら `alac` を書く。
4. Where Ogg のファイルの中身が Opus で、機能 `opus` が切られているとき, the flele shall 説明の文に `vorbis` でなく `opus` を書く。
5. The flele の作業 shall 既定の形・機能を全部切った形・足した機能を 1 つだけ入れた形のそれぞれで、組み立てが通ることを確かめる。
6. The flele shall 足した機能を入れた形で、x64 と arm64 の Windows 向けに組み立てられる。

### Requirement 5: 依存とライセンスの記録
**Objective:** As a リリースをする開発者, I want 足した依存のライセンスが配布物の一覧に載ること, so that MIT の配布を続けられる

#### Acceptance Criteria
1. Where 新しい外部クレートを足したとき, the flele の作業 shall そのクレートと承認の日付を `tech.md` の依存の一覧に書く。
2. Where 足したクレートが MPL-2.0 であるとき, the flele の作業 shall そのクレートに限った許可を `deny.toml` と `about.toml` の両方に足す（Opus のデコーダーは保留 A）。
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
6. The flele の作業 shall 足す検体を 1 つ 20 KB 未満にし、README を除いた検体の合計の上限を 240,000 バイトに改めて、検体の README に書く。
7. The flele の作業 shall 完了の前に、iTunes か iPhone で作った DRM の無い AAC と ALAC の曲を Windows の実機で 1 曲ずつ鳴らして確かめる。曲はリポジトリに入れず、開発者に頼む。確かめる点は、鳴ること・先頭と末尾で音が欠けたり余分が入ったりしないこと・ファイル全体のループのつなぎ目・曲のタグの 4 つとする。
8. The flele の作業 shall 曲のタグについて、次を確かめるテストを持つ: 形式ごとの 8 項目、文字コードの指定が無い UTF-8 と Shift_JIS、複数の値、タグの無いファイル、途中で切れたファイルと長さの値が壊れたファイル。

### Requirement 7: README
**Objective:** As a flele を使う開発者, I want 足した形式の条件と読めないものを README で読めること, so that 鳴らないときの理由が分かる

#### Acceptance Criteria
1. The flele の README shall 形式の表に足す形式と機能の名前を載せ、読めない形式の一覧と既定の機能の数を実際に合わせる。
2. The flele の README shall DRM つきのファイル・MIDI・HE-AAC・3 チャンネル以上の AAC と Opus を読まないことを書く。
3. The flele の README shall ヘッダーに HE-AAC と書かれていない HE-AAC のファイルが、高い音の欠けた音で鳴る場合があることを書く。
4. The flele の README shall 足す形式の位置の数え方と、長さが分からないものとして扱われる場合と、ファイル全体のループのつなぎ目に前後の余分が入る場合があることを書く。
5. The flele の README shall 次の 2 つを見分けられず、正常な終わりとして扱うことを書く: フレームの切れ目で切れた ADTS、最後のページが欠けた Opus。
6. The flele の README shall 曲のタグの読める項目の表と、文字コードの推定が外れる場合があることを書く。
7. The flele の README shall 確かめていない環境（arm64 の実機など）を、それと分かるように書く。

### Requirement 8: 曲のタグ
**Objective:** As a flele を組み込む開発者, I want 曲名や歌手名を音を鳴らさずに読めること, so that ゴーストが今の曲や手元の曲を紹介できる

#### Acceptance Criteria
1. When 呼び手がファイルのパスを渡して曲のタグを頼んだとき, the flele shall 音を鳴らさずに、8 つの項目のうちファイルに書かれている物を返す。`Mixer` を作っていなくても働く。
2. The flele shall 機能の入っている全部の形式（今の 5 形式と足す形式）で、下の「形式ごとの読める項目」の表のとおりに読む。
3. The flele shall 書かれていない項目を、空の文字列でなく「無い」として返す。タグが 1 つも無いファイルは誤りにしない。
4. The flele shall 歌手・アルバムの歌手・ジャンルに値が複数在るとき、`; `（セミコロンと半角の空白）でつないで返す。
5. The flele shall 年を先頭の 4 桁の西暦で、曲番号を総数を除いた整数で返す（`3/12` なら 3）。その形に直せない値は「無い」として扱う。
6. The flele shall 表紙の画像を、画像の種類とバイトの列で返す。画像が複数在るときは表紙と書かれた物を選び、無ければ最初の 1 枚を選ぶ。
7. Where タグに文字コードの指定が無いとき（ID3v1・ID3v2 の ISO-8859-1・WAV の INFO）, the flele shall UTF-8、Shift_JIS、設計で決める 3 番目の文字コードの順に推定する。
8. If ファイルを開けない、または形式を読めない（機能を切った形式を含む）とき, the flele shall 誤りを呼び手に返す。
9. If タグの一部が壊れているとき, the flele shall 読めた項目だけを返し、アプリを落とさない。
10. The flele shall 呼んだスレッドの中で読み終え、返る前にファイルを閉じる。鳴っている音には影響を与えない。
11. The flele shall タグが示す長さをそのまま信じてメモリーを取らず、読む量に上限を置く。
12. The flele shall 曲のタグを、Media Foundation の無い Windows でも WMA を含めて読む。

#### 形式ごとの読める項目

`meta.*` の葉との対応も兼ねる。「○」は読む、「—」はその書き方に置き場が無いことを表す。値が取れるのは、ファイルに書かれているときだけである。

| 葉 | 項目 | FLAC・Ogg Vorbis・Opus | M4A（AAC・ALAC） | ID3v2（MP3・ADTS・AIFF・WAV） | ID3v1（MP3） | WAV の INFO | WMA |
|---|---|---|---|---|---|---|---|
| `meta.title` | 題名 | ○ | ○ | ○ | ○ | ○ | ○ |
| `meta.artist` | 歌手 | ○ | ○ | ○ | ○ | ○ | ○ |
| `meta.albumartist` | アルバムの歌手 | ○ | ○ | ○ | — | — | ○ |
| `meta.album` | アルバム | ○ | ○ | ○ | ○ | ○ | ○ |
| `meta.genre` | ジャンル | ○ | ○ | ○ | ○ | ○ | ○ |
| `meta.year` | 年 | ○ | ○ | ○ | ○ | ○ | ○ |
| `meta.track` | 曲番号 | ○ | ○ | ○ | ○（ID3v1.1） | ○ | ○ |
| `meta.artwork` | 表紙の画像 | ○ | ○ | ○ | — | — | ○ |

- **取れない葉は無い**。8 葉とも、どれかの書き方で読める。
- `meta.artwork` の葉の値は画像のファイルのパスである。flele は画像の中身だけを返し、ファイルに書いてパスを作るのは `sound-canon-tags` である。
- 1 つのファイルに書き方が 2 つ以上在るときは、ID3v2 を先に使い、欠けた項目を ID3v1 か INFO で補う。
- 試しに読めた範囲は `research.md` の 8 節に在る。FLAC・Ogg・WMA の画像と、WMA のアルバムの歌手と年は、まだ試していない。

## 決まっていること

| 決めたこと | 出どころ | 効く要件 |
|---|---|---|
| 音楽プレイヤーで使う一般的な形式を足し、iPod／iPhone の曲を意識する。SSP には無理に合わせない | 開発者（2026-12-23・`brief.md`） | 1 |
| 形式ごとの Cargo の機能として足す | 開発者（2026-12-23・`brief.md`）・`flele` の議 18 | 4 |
| 呼び手の口（公開の API）は変えない | `flele` の要件 2.13 | 1.1 |
| 読めない形式は「失敗（形式を読めない）」で終わりを知らせる | `flele` の要件 2.7・6.2 | 3 |
| 検体は合成した短い音から作り、外の素材を持ち込まない | `flele` の要件 16.4 | 6.1 |
| 足す形式は AAC（M4A・ADTS）・ALAC・AIFF・Opus の 4 つ。CAF・MKV／WebM・MIDI は外す | 要件の討議・議題 1 | 1・3.9 |
| HE-AAC は断り、説明の文に書く | 同・議題 3 | 3.6 |
| AAC と Opus は 1〜2 チャンネル、ALAC と AIFF は 1〜8 チャンネル | 同・議題 4 | 1.8・3.7 |
| 前後の余分は `iTunSMPB`、無ければ編集リスト。合わない値は使わず、推測しない。実物の曲で外れたときに直す所を設計に書く | 同・議題 5 | 2.2・2.3 |
| 章のトラックは文字でも画像でも読み飛ばす。ほかの映像と 2 本以上の音声は断る | 同・議題 6 | 3.4・3.5 |
| AIFF-C は PCM・μ-law・A-law を鳴らす | 同・議題 7 | 1.3・3.8 |
| ループのタグは Opus だけ読む | 同・議題 8 | 2.9 |
| 曲のタグの読み出しをこの spec に入れる。触るのは `crates/flele` の中だけ | 同・議題 10 | 8 |
| `meta.*` へのつなぎは `sound-canon-tags` が持つ | 同・議題 11 | 範囲の外 |
| `aac`・`alac`・`aiff` を既定の機能に入れる。AAC の特許の扱いは調べていない（開発者に伝えた上での許可） | 開発者（2026-12-30・親セッションで回答）・議題 9 | 4.1 |
| 検体の合計の上限を 240,000 バイトにする。iTunes か iPhone の実物の曲での確かめを、完了の前の開発者のタスクに残す。SSP の対応形式は測らない | 同・議題 12 | 6.6・6.7 |
| 見分けられない物（印の無い HE-AAC の ADTS・切れ目で切れた ADTS と Opus・文字コードの推定の外れ・書かれていない余分）は、README に書いて受け入れる | 同 | 7.3〜7.6 |

要件の討議の答えは、開発者から承認を任された `/kiro-wave` の親セッションが 2026-12-30 に返した。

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

## 保留の項目

ライセンスの判断なので、開発者の答えを待っている。答えが出るまで設計を始めない。

- **保留 A: Opus のデコーダーと MPL-2.0 の許可**（要件 4.1・5.2・議題 2）。MPL-2.0 は、symphonia の一族だけに承認されている（2026-12-23）。
  - おすすめは `symphonia-opus`（MPL-2.0）で、許可をこのクレートにも広げる。
  - 広げないなら `opus-pure`（BSD-3-Clause）を使う。symphonia とつなぐ層が 80〜120 行増える。
