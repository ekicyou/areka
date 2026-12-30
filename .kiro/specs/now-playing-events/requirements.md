# Requirements Document

## Project Description (Input)

- **困っている人**:
  - 音楽をかけている利用者。areka のゴーストは曲に触れない。SSP では、検体 `claudia` が曲名と歌手名を挙げて感想を言う。
  - 辞書に `OnMusicPlay` の返事を書いたゴーストの作者。areka では 1 度も呼ばれない。
- **今の状況**（2026-12-30・main `51b6da6` で測り直した）: 3 つのイベントを送る所は無い。詳しくは「今の areka」に書く。
- **変えたいこと**:
  - 曲が変わると `OnMusicPlayEx`（返事が無ければ `OnMusicPlay`）、動画とブラウザの再生では `OnVideoPlayEx` が届く。同じ曲の一時停止・再開・再生位置の移動では、重ねて届かない。
  - OS の仕組みが使えない環境では、記録を 1 回残し、ほかの動きに影響しない。
- 詳細は同じフォルダの `brief.md`。

## Introduction

正典（ukadoc）は、再生中の曲と動画をゴーストに知らせるイベントを 3 つ決めている。areka は、Windows が持つ「再生中のメディア」の情報をもとにこれを送り、何を話すかは SHIORI の返事に任せる。

例を 2 つ挙げる。

- 利用者が設定を入れて再生アプリで曲をかけると、検体 `claudia` が「（歌手）の「（曲名）」ですのね。」などと話す。`claudia` は `OnMusicPlayEx` の返事を持たないので、`OnMusicPlay` で届く。
- ブラウザで音楽の動画を流すと、`OnVideoPlayEx` が届く。このイベントに別のイベントで送り直す決まりは無い。リポジトリの検体に `OnVideoPlayEx` の返事を持つ物は無いので、どの検体も話さない。

### 正典

2026-12-30 に引き直した。

| イベント | 正典の記述（原文） | 対応 |
| --- | --- | --- |
| [`OnMusicPlayEx`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMusicPlayEx) | 「Windows標準のメディアプレイヤーアプリなど、対応した音楽再生ソフトで再生中の曲情報をゴーストに通知する。」「このイベントに反応しない場合はOnMusicPlayにフォールバックする。」「ブラウザでの動画・音楽再生は全部OnVideoPlayEx扱いになるので注意。」Reference0＝「曲タイトル」・1＝「アーティスト名」・2 以降＝「拡張情報名[バイト値1]拡張情報の内容」 | SSP 2.7.55 |
| [`OnMusicPlay`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMusicPlay) | 1 文目は `OnMusicPlayEx` と同じ。Reference0＝「曲タイトル」・1＝「アーティスト名」 | SSP 2.7.55 |
| [`OnVideoPlayEx`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnVideoPlayEx) | 「…対応した音楽再生ソフトで再生中の動画情報をゴーストに通知する。」Reference は「OnMusicPlayExと同じ」。フォールバックの記述は無い | SSP 2.7.59 |

[拡張情報](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#caption_musicplayex_codes)のうち SSP が対応する 7 つは、`album`（アルバム名）・`albumartist`（アルバム制作者名）・`subtitle`（サブタイトル）・`source`（再生アプリ情報）・`duration`（曲の長さ(秒)）・`genre`（ジャンル）・`artwork`（アルバムアートワークの画像ファイルパス）である。

正典が書いていないのは、送る時機・同じ曲の扱い・起動の前から鳴っている曲・打ち消し・拡張情報が取れないときの形である。3 つとも [NOTIFY] の印が無く、`OnMusicPlayEx` は返事の有無で次を決めるので、GET と読んだ。

SSP ヘルプの[「設定：ゴースト(1)」](https://ukatech.shillest.net/ukadoc-ssp/config/ghost/)には、利用者が切り替える項目が在る。

> 音楽再生情報をゴーストに通知する
> Windows標準のメディアプレイヤーアプリなど、対応した音楽再生ソフトで再生中の曲情報をゴーストに通知します。対応したゴーストでは、現在再生中の曲名などを喋ったり表示したりすることができます。

同じ頁のほかの項目には「標準では無効」と書いた物があるが、この項目には既定の記述が無い。対応するアプリの一覧も無い。

`brief.md` との違い:

- `brief.md` は SSP の設定の項目に触れていない。上の項目が見つかった。
- 拡張情報の一覧は対応の版を「SSP2.5.75」と書き、イベントの項目の「SSP 2.7.55」と食い違う。動きには影響しない。

### 今の areka

2026-12-30 に main `51b6da6` で測った。

| `brief.md` の記述（main `bd05caa76`） | 今 |
| --- | --- |
| 3 つのイベントは `crates/` に 0 件 | 同じ。許す名前の表 `crates/areka-kanade/src/schedule/events_allowed.rs`（200 行）にも無い |
| 網羅台帳の 3 行は `absent`・担当なし・優先度 E1 | 同じ（`owner = ""`） |
| 「再生中のメディア」を読む仕組みは `crates/` に 0 件 | 同じ。`crates/tool-bindings` の一覧にも `Windows.Media` の名前は無い |
| 先に `minute-hour-events` が要る（`events.rs` の行数を減らすため） | 理由が無くなった。表は `key-press-event` が別のファイルへ移し、`events.rs` は 815 行 |
| 検体の辞書に `OnMusicPlay` の名前がある | リポジトリの検体で確かめた。`claudia`・`R_POST_and_KOMAINU`・`dot_sakura` は `OnMusicPlay`、`emily4` は `OnMusicPlayEx`（`album` などの拡張情報も読む）。手元の SSP の残りの 27 体は、この環境では確かめられない |

`brief.md` の後に、よく似た働きが着地している。

- `OnOSNotification`（`msix-notification-listener`）は、ほかのアプリの Windows の通知を、起きているゴースト全部へ GET で送る。利用者の選択の既定は「受け取らない」で、中身は記録に書かれない。
- 設定の窓が在る（`crates/areka/src/settings/`）。項目の置き場所は `doc/settings-map.md` で決める。N56「音楽再生情報をゴーストに通知する」は、働きが無いことを理由に「持たない」になっている。
- `os-state-events` の配りの道は、設計とタスクだけが main に在り、実装は無い。

### Windows について分かっていること

Microsoft の文書で 2026-12-30 に確かめた。この文書を書いた環境は Linux で、Windows の動きも SSP の動きも測っていない。

| 分かっていること | 出どころ |
| --- | --- |
| ほかのアプリの再生の情報を読む仕組みは Windows 10 1809 から在る。areka は Windows 11 以降だけを対象にするので、版の違いで使えないことは無い | [SessionManager](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager?view=winrt-28000) |
| 読めるのは、OS の再生の操作（`SystemMediaTransportControls`）に対応したアプリの再生だけ | 同上 |
| OS は、利用者が最も操作しそうな再生を 1 つ選び、替わると知らせる | [CurrentSessionChanged](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager.currentsessionchanged?view=winrt-28000) |
| 読める値は、題・歌手・アルバム・アルバムの制作者・副題・ジャンルの一覧・絵・種類など。長さは再生の時刻の情報から分かる | [MediaProperties](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmediaproperties?view=winrt-28000)・[EndTime](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessiontimelineproperties.endtime?view=winrt-28000) |
| 種類は「不明・音楽・動画・画像」の 4 つで、値が無いこともある。再生アプリが自分で申告する | [MediaPlaybackType](https://learn.microsoft.com/uwp/api/windows.media.mediaplaybacktype?view=winrt-28000)・[PlaybackType](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmediaproperties.playbacktype?view=winrt-28000)・[申告の手引き](https://learn.microsoft.com/windows/apps/develop/media-playback/system-media-transport-controls) |
| 再生アプリは識別子（`SourceAppUserModelId`）で分かる。表示の名前ではない | [SourceAppUserModelId](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession.sourceappusermodelid?view=winrt-28000) |
| 再生アプリは、再生の時刻の情報を約 5 秒ごとに更新するよう勧められている | [申告の手引き](https://learn.microsoft.com/windows/apps/develop/media-playback/system-media-transport-controls) |
| この仕組みの頁は、必要な能力に `globalMediaControl` を挙げる。一般の能力で、ストアの個別の承認が要る「制限付きの能力」ではない | [App capability declarations](https://learn.microsoft.com/windows/apps/package-and-deploy/app-capability-declarations) |
| 完全信頼のアプリは、AppContainer 向けの能力（文書の例は `internetClient` など）を宣言しなくても同じことができる。`globalMediaControl` がこれに当たるかは書かれていない | 同上 |

areka の MSIX 版は完全信頼のアプリで、マニフェスト（`dist/msix/AppxManifest.template.xml`）の能力は `userNotificationListener` と `runFullTrust` の 2 つである。

### 用語

- **再生中の物**: OS が「利用者が最も操作しそうな再生」として選んだ 1 つの、再生中の曲か動画。
- **前に知らせた物**: 再生アプリごとに覚える、最後に知らせた曲か動画。areka の起動し直しと、項目を「切」にしたときに忘れる。
- **同じ物**: 題と歌手が、その再生アプリの「前に知らせた物」と同じであること。
- **メディアの中身**: 題・歌手・拡張情報の値。
- **起きているゴースト・隠れているゴースト・順番待ち**: `os-state-events` の要件の用語と同じ。

### 仮の答え（測って確かめる）

次の値は**どれも確かめていない**。各要件では【仮 M1】のように印を付ける。

| 番号 | 測ること | 仮の答え | 根拠 |
| --- | --- | --- | --- |
| M1 | SSP が曲と動画を見分ける方法。ブラウザ・動画のアプリ・種類を申告しないアプリのそれぞれ | ブラウザはいつも動画。ほかは OS の種類に従い、種類が不明か無ければ曲 | 正典の「ブラウザでの動画・音楽再生は全部OnVideoPlayEx扱い」。不明を曲とするのは、送り直しの在る `OnMusicPlay` に届くため |
| M2 | 主なブラウザの識別子と、ブラウザから入れたウェブアプリの識別子 | ブラウザの識別子の一覧で見分けられる。ウェブアプリは測ってから決める | 文書に識別子の一覧は無い |
| M3 | 曲が替わったとき、題・歌手・長さがそろうまでの時間 | 1 秒の間変わらなければ、そろっている | 値は別々に届きうる |
| M4 | SSP が、同じ曲の再開・くり返し再生・停止の後の再生で送るか | どれも送らない | `brief.md` の決め。`claudia` も「同じ曲で繰り返し喋らないよう」題を覚えている（SSP が重ねて送る可能性を示す） |
| M5 | SSP が、起動の前から再生中だった曲を送るか | 送らない | 起動の挨拶が置き換わるのを避ける。`os-state-events` の要件 1.10 と同じ |
| M6 | SSP の `source`・`duration`・`genre` の値の形と、取れない拡張情報の扱い | `source` は OS の識別子のまま・`duration` は秒の整数・`genre` は `, ` でつなぐ・取れない物は項目ごと省く | 正典は形を書いていない。`emily4` は名前で探すので、省いても動く |
| M7 | SSP が題と歌手の `\`・`%`・改行を打ち消すか。`artwork` のパスの `\` はどう渡すか | 正典に記述なし。areka は打ち消す | `R_POST_and_KOMAINU` と `emily4` は、辞書で題をそのまま台詞に入れている |
| M8 | MSIX 版が、能力の宣言の有無のそれぞれで再生の情報を読めるか。zip 版でも読めるか | 宣言があれば読める。zip 版も読める | 文書は必要な能力として挙げる。zip 版には宣言する所が無い |
| M9 | SSP の「音楽再生情報をゴーストに通知する」の既定 | 分からない | ヘルプに記述なし |

## Boundary Context

- **In scope**:
  - 3 つのイベントを、起きているゴースト全部へ送ることと、`OnMusicPlay` への送り直し。
  - SSP が対応する 7 つの拡張情報（`artwork` の絵のファイルの書き出しと片付けを含む）。
  - 利用者がこの知らせを入り切りする設定の項目 1 つ。
  - メディアの中身を記録に残さないこと。
  - MSIX 版のマニフェストの能力の宣言と、プライバシーポリシーなど利用者向けの説明。
  - 仮の答え（M1〜M9）の測りと直し。
  - 決定論のテスト・網羅台帳の 3 行・`doc/compat-architecture.md` §8・`doc/settings-map.md`（どれも書くのは実装の段）。
- **Out of scope**:
  - 設定の窓の「通信とプライバシー」のページに、本 spec の項目のほかを置くこと（「通知を受け取る」は右クリックメニューに残す）。
  - iSing4U だけが対応する拡張情報（`rating`・`playcount`・`composer`・`uniqueid`・`playlist`）。
  - 再生の操作（一時停止・次の曲）と、再生の停止・終わりの知らせ。
  - 外部のアプリやプラグインが送る同名のイベント。SSTP の GIVE の `Song` が起こす `OnMusicPlay` も含む（`sstp-receive`）。
  - areka が自分で鳴らす音（`sound-canon-tags`・`flele`）。
  - OS の再生の操作に対応しない再生アプリ（窓の題から曲名を読むなどの代わりの方法は作らない）。
- **Adjacent expectations**:
  - `os-state-events`（設計済み・未実装）: 起きているゴースト全部へ配る口 `broadcast` を設計している。本 spec は向こうの実装を**待たない**。先に着地していれば `broadcast` を使う（`crates/areka` から呼べるように公開の範囲を広げる手間を含む）。まだなら、着地済みの `send_get_to_all` を使い、後から着地する側が 1 つに寄せる。送る相手の決まりは、どちらでも向こうの要件 1.4〜1.7 と同じにする。
  - `system-property-values`: 本 spec は `system.*` の値を足さず、OS の知らせを受ける向こうの窓も使わない。
  - `msix-package-build`・`msix-store-release`: どちらも完了しているので申し送れない。`brief.md` の「申し送る」に代えて、能力の宣言と説明の直しを本 spec が行う。
  - 許す名前の表に行を足すほかの spec とは、同じウェーブに置かない。

## Requirements

### Requirement 1: 再生中の物が替わったことを知らせる

**Objective:** As a 音楽を聴く利用者, I want 曲や動画が替わったことがゴーストに伝わること, so that 今聴いている物の話をしてもらえる

#### Acceptance Criteria

1. When 再生中の物が替わった, the areka shall 替わった先が曲なら `OnMusicPlayEx`、動画なら `OnVideoPlayEx` を GET で 1 回送る
2. When 一時停止していた物の再生が始まり、それが前に知らせた物と違う, the areka shall 1.1 と同じに送る
3. If 前に知らせた物と同じ物で、一時停止・再開・再生位置の移動・くり返し再生・停止の後の再生が起きた, then the areka shall イベントを送らない【仮 M4】
4. When 同じ再生アプリで別の物を知らせた後に、前の物へ戻った, the areka shall もう 1 度送る
5. When 同じ物のまま拡張情報だけが変わった, the areka shall イベントを送らない
6. When 題か歌手が変わった, the areka shall 題と歌手が 1 秒の間変わらないのを待ってから送る。その間にさらに替わったら、最後の物だけを送る。待つ間に再生中でなくなったら送らず、再開したら待ち直す。送る値は、待ちの後に読み直した物を使う【仮 M3】
7. If 題が空か空白だけである, then the areka shall イベントを送らず、「前に知らせた物」も変えない
8. While 2 つ以上のアプリが再生している, the areka shall OS が選んだ 1 つだけを知らせ、OS の選ぶ再生がアプリの間を行き来しただけでは、同じ物を送り直さない
9. When areka の起動の時点か、設定を入れた時点ですでに再生中の物が在った, the areka shall それを「前に知らせた物」とみなし、イベントを送らない。その時点で題と歌手がそろっていなければ、1.6 の待ちの後に決まった最初の物をそうみなす【仮 M5】
10. The areka shall areka が自分で鳴らす音のイベントを送らない

### Requirement 2: 曲と動画の見分け

**Objective:** As a ゴーストの作者, I want 曲と動画が正典と同じ分け方で届くこと, so that SSP 向けの辞書がそのまま正しい返事をする

#### Acceptance Criteria

1. When 再生アプリがブラウザである, the areka shall OS が返す種類によらず動画として扱う【仮 M2】
2. When 再生アプリがブラウザでなく、OS が返す種類が動画である, the areka shall 動画として扱う【仮 M1】
3. When 再生アプリがブラウザでなく、OS が返す種類が音楽か不明であるか、種類の値が無い, the areka shall 曲として扱う【仮 M1】
4. If 再生アプリがブラウザでなく、OS が返す種類が画像である, then the areka shall イベントを送らず、「前に知らせた物」も変えない

### Requirement 3: イベントの中身

**Objective:** As a ゴーストの作者, I want 曲の情報が正典の並びで届くこと, so that 題や歌手やアルバムに合わせた台詞を書ける

#### Acceptance Criteria

1. The areka shall 3 つのイベントの Reference0 に題、Reference1 に歌手を入れ、歌手が分からなければ空の文字列を入れる
2. The areka shall `OnMusicPlayEx` と `OnVideoPlayEx` の Reference2 以降に、取れた拡張情報を `album`・`albumartist`・`subtitle`・`source`・`duration`・`genre`・`artwork` の順に、「名前・バイト値 1・内容」の形で 1 つずつ入れる
3. If 拡張情報が取れないか空である, then the areka shall その項目を省いて後ろを詰める【仮 M6】
4. The areka shall `source` に OS が返す再生アプリの識別子、`duration` に長さを秒の整数（端数は切り捨て）、`genre` にジャンルを `, ` でつないだ文字列を入れ、長さが 0 なら取れないものとして扱う【仮 M6】
5. The areka shall メディアの中身の値ごとに、改行・タブ・バイト値 1 を半角の空白に、`\` を `\\` に、`%` を `\%` に置き換え、台詞に入れてもさくらスクリプトとして動かないようにする（`OnOSNotification` と同じ決まり）【仮 M7】
6. When 絵が取れた, the areka shall 絵を areka の一時フォルダのファイルに書き、書き終えてから、そのフルパスを `artwork` に入れて送る。パスは areka が決める名前なので、3.5 の置き換えをせず、Windows のパスのまま渡す【仮 M7】
7. If 絵を読めないか書けなかった, then the areka shall `artwork` を省いて、ほかの値を送る
8. The areka shall `OnMusicPlay` に、直前の `OnMusicPlayEx` と同じ Reference0・1 だけを入れる

### Requirement 4: ゴーストへの送り方

**Objective:** As a ゴーストの作者, I want 曲の知らせがほかのイベントと同じ決まりで届くこと, so that 新しい書き方を覚えずに返事を用意できる

#### Acceptance Criteria

1. When Requirement 1 のイベントを送る, the areka shall 起きているゴーストの全部へ、起きた順に 1 体につき 1 回ずつ送る
2. When `OnMusicPlayEx` に台本が返らなかった（204・空の台本・エラー応答）, the areka shall そのゴーストにだけ、続けて `OnMusicPlay` を GET で 1 回送る
3. When `OnMusicPlayEx` に台本が返った, the areka shall そのゴーストへ `OnMusicPlay` を送らない
4. The areka shall `OnVideoPlayEx` に台本が返らなくても、ほかのイベントを代わりに送らない
5. When 3 つのイベントに台本が返った, the areka shall マウスのイベントの返事と同じ決まりで再生する（台詞の最中なら今の台詞を置き換える）
6. While 交代モードの間, the areka shall 隠れているゴーストへも送り、順番待ちのゴーストへは送らない（`os-state-events` の要件 1.4・1.5 と同じ）
7. While ゴーストが起動・終了・切り替えの途中である, the areka shall そのゴーストへ送らず、後から送り直さない。`OnMusicPlayEx` の後で終了か切り替えに入ったときは、`OnMusicPlay` も送らない
8. If 1 体のゴーストへ送れなかった, then the areka shall 残りのゴーストへの送りを続ける
9. If SHIORI への `OnMusicPlayEx` の送信そのものが失敗した, then the areka shall 「台本が返らなかった」とは扱わず、`OnOSNotification` の送信の失敗と同じ決まりに従う

### Requirement 5: 利用者が入り切りする

**Objective:** As a 利用者, I want 聴いている曲や見ている動画をゴーストに知らせるかを自分で決めること, so that 知らないうちに題を読まれない

#### Acceptance Criteria

1. The areka shall 設定の窓の「通信とプライバシー」のページの「ほかのアプリとのやりとり」の見出しに、再生中の曲と動画をゴーストに知らせるかを入り切りする項目を 1 つ置く。このページがまだ窓に無ければ作り、`doc/settings-map.md` 6 節のとおり `network2` でも開けるようにする。値は areka 全体で 1 つとする
2. The areka shall この項目の既定を「切」とする
3. While 項目が「切」である, the areka shall 再生中のメディアの情報を読まず、3 つのイベントを送らない
4. When 利用者が項目を変えた, the areka shall 再起動を待たずに従い、次の起動でも同じ値を使う。「切」にしたら「前に知らせた物」を忘れる
5. If 値を保存できなかった, then the areka shall 理由を警告として記録し、その起動の間は選んだとおりに動く（areka を終わらせない）
6. The areka shall 台本と MCP からこの値を変えさせない
7. While 読み取り専用の起動の間, the areka shall 設定の窓のほかの項目と同じに、この項目を変えさせない

### Requirement 6: メディアの中身を残さない

**Objective:** As a 利用者, I want 何を聴き、何を見たかが areka の記録に残らないこと, so that 記録を人に渡しても行動が知られない

#### Acceptance Criteria

1. The areka shall メディアの中身を、`artwork` の絵のほかはファイルに保存せず、ネットワークへ送らない
2. The areka shall 絵のファイルを今の 1 枚だけにする。次の物を知らせたとき・項目を「切」にしたとき・areka が終わるときに前の絵を消し、消せずに残った絵は次の起動で消す
3. When 3 つのイベントを SHIORI へ送った, the areka shall 最も細かい段の記録にも Reference の値を書かず（`OnTranslate` などで中身を送り直すときも同じ）、イベントの名前と相手のゴーストだけを詳しい記録（debug）に残す
4. When 3 つのイベントの返事の台本を再生した, the areka shall 台本の全文の代わりに、イベントの名前と全文を省いたことを記録する
5. The 利用者向けの説明 shall ゴーストが受け取った中身を自分で保存・送信することと、別の台詞などを通じて記録に残ることは防げないと書く

### Requirement 7: 失敗したときと、負担

**Objective:** As a 利用者, I want 再生の情報を読めない PC でもゴーストがいつもどおり動くこと, so that この機能のために areka が止まったり重くなったりしない

#### Acceptance Criteria

1. If 項目が「入」のときに再生の情報を受けられるようにできなかった, then the areka shall 理由を警告として 1 回だけ記録し、メッセージボックスを出さず、ほかの働きを変えずに続ける
2. If 受けられるようにできなかった, then the areka shall 項目が入れ直されるか次に起動するまで試し直さない
3. If 題か歌手を読むのに失敗した（変化の知らせを受けられるようにできなかったときも含む）, then the areka shall その物を知らせずに飛ばし、次の OS の知らせで読み直す。拡張情報だけの失敗なら、その項目を省いて送る
4. The areka shall 再生中の物の変化を、OS の知らせをきっかけに見つけ、決まった間隔で調べない
5. The areka shall 情報の読み取り・送り・返事を待つことを理由に、窓の描画・マウスとキーの応答・ほかのゴーストの台本の再生を止めない
6. While 1 つの曲の再生が続き、どのゴーストも話していない, the areka shall 項目が「切」のときと比べた CPU 時間の増加を、60 秒の平均で 1 秒あたり 10 ミリ秒以下に収める（実機で測る）
7. When areka が終わる, the areka shall OS に頼んだ知らせを取り消す。読み取りの途中なら、取り消しを待たずに終わる
8. While 終了が決まった後である, the areka shall 3 つのイベントを送らない

### Requirement 8: MSIX 版と利用者向けの説明

**Objective:** As a ストア版の利用者, I want zip 版と同じにゴーストが曲に反応し、読まれる物が説明に書いてあること, so that 納得して設定を入れられる

#### Acceptance Criteria

1. The areka の MSIX 版 shall マニフェストに、再生の情報を読む能力 `globalMediaControl` を宣言する【仮 M8】
2. The areka shall MSIX 版と zip 版で、イベントの名前・Reference・相手・設定の働きを変えない【仮 M8】
3. The プライバシーポリシー shall 読む物（題・歌手・拡張情報）・項目を入れるまで読まないこと・渡す相手・絵の 1 枚のほかは保存せず、どこへも送信しないこと・絵を消す時機・止め方を書く
4. The ストアの認定の注意書き shall `globalMediaControl` を使う理由を、プライバシーポリシーと食い違わない内容で書く
5. The マニュアル shall 項目の場所・再生アプリが OS の再生の操作に対応している必要があること・ブラウザの再生はすべて `OnVideoPlayEx` になることを書く

### Requirement 9: 測りと、テストと、台帳

**Objective:** As a areka の開発者, I want 推測を測って直し、送り方をテストと台帳に残すこと, so that 確かめていない値を正典の振る舞いとして公開しない

#### Acceptance Criteria

1. When 実装を始める, the 実装の担当者 shall 送る値と場面を作る前に M1〜M9 を測り、SSP・Windows・再生アプリの版と手順と結果を spec のフォルダに記録する
2. If 測った値が仮の答えと違う, then the 実装の担当者 shall 該当する要件と仮の答えの表を直す。正典の記述とも違うか、M8 が外れたか、M9 の既定が「入」なら、直す前に開発者へ報告する
3. If 測れない項目が残った, then the 実装の担当者 shall 「未確認」と書き、確かめた値として扱わずに進める
4. The areka のテスト shall 本物の再生アプリと時計に頼らず、偽の知らせと偽の時計で、Requirement 1〜5 と 7 の送る場面・送らない場面・順・Reference の値を確かめる
5. The areka のテスト shall ゴーストが 2 体居て、1 体だけが `OnMusicPlayEx` に台本を返すとき、もう 1 体にだけ `OnMusicPlay` が届くことを確かめる
6. The areka のテスト shall メディアの中身が、最も細かい段の記録にも出ないことを確かめる
7. When 実機の確かめを行う, the 開発者 shall 再生アプリとブラウザで再生・一時停止・曲送りを行い、検体 `claudia`（`OnMusicPlay`）と `emily4`（`OnMusicPlayEx`）の台詞を見る
8. When 実装が終わった, the 網羅台帳 shall 3 行に本 spec の名前・実装済みの状態・根拠を持ち
9. When 実装が終わった, the `doc/compat-architecture.md` §8 と `doc/settings-map.md` shall 正典が黙る点の決めと根拠、設定の項目（N56 から移した行）を持つ

## 話し合いで決めたこと（2026-12-30）

開発者は、要件と設計の承認の判断を `/kiro-wave` の親セッションに任せた。次は、親セッションが承認した決めである。

| 問い | 決め | 理由 | 要件 |
| --- | --- | --- | --- |
| MSIX 版の宣言が要るか | `globalMediaControl` を宣言し、本 spec がマニフェストを直す | 文書が必要な能力に挙げる。申し送り先の spec は完了済み | 8.1 |
| 入り切りの設定 | 設定の窓だけに置く。既定は「切」 | 題は利用者の行動の記録。`OnOSNotification` の既定も「切」 | 5 |
| 曲か動画かの見分け | ブラウザは識別子で見分けていつも動画。ほかは OS の種類。不明は曲 | 正典がブラウザの再生を全部 `OnVideoPlayEx` とする | 2 |
| `artwork` | 入れる。絵は一時フォルダに今の 1 枚だけ置いて消す | SSP が対応する 7 つの 1 つで、受け入れ先の spec が無い（`brief.md` の「後回し」から変えた） | 3.6・3.7・6.2 |
| 起動か「入」の時点で再生中だった物 | 知らせない | 起動の挨拶を置き換えない | 1.9 |
| 2 つのアプリの行き来 | 「前に知らせた物」をアプリごとに覚え、送り直さない | 同じ曲を重ねて届けない | 1.4・1.8 |
| 停止の後や翌日の同じ曲 | 同じアプリで別の物を知らせるまで送らない | 時間で忘れる根拠が無い。M4 で測って直す | 1.3 |
| 値がそろうのを待つ時間 | 1 秒（仮） | M3 で測って直す | 1.6 |
| 題と歌手の打ち消し | 打ち消す | 動画の題は第三者が書く。`claudia` では `\` と `%` の前に `\` が余分に見えうることを受け入れる | 3.5 |
| 記録に中身を残すか | Reference も返事の台本も省く | `OnOSNotification` と同じ | 6.3・6.4 |
| 送り直しの条件 | 204・空の台本・エラー応答なら送る。送信の失敗では送らない。送り直しは kanade の中で行う | 同じ形が選択肢・アンカー・中クリックに在る | 4.2・4.9 |
| `os-state-events` を待つか | 待たない（上の「Adjacent expectations」のとおり） | 技術上の理由が無い | 4 |
| 「通知を受け取る」も窓に出すか | 出さない | 本 spec の目的から外れる | 5.1 |
