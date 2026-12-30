# Requirements Document

## Project Description (Input)

- **困っている人**:
  - スリープからの復帰・電池の残り・スクリーンセーバー・画面のロックに触れる台詞を書いたゴーストの作者。areka ではその台詞が 1 度も呼ばれない。
  - そのゴーストの利用者。PC を起こしても、電池が切れかけても、ゴーストが何も言わない。
- **今の状況**（2026-12-22・main `779b57e8e`）:
  - 下の 14 のイベントを送る所は無い。網羅台帳の 14 行は `absent`・持ち主なし。
  - 決まった名前のイベントを Reference の並びつきで SHIORI へ送り、返った台本を再生する道は、すでに在る。
- **変えたいこと**:
  - 14 のイベントが、起きたときに、起きているゴーストの SHIORI へ正典の Reference で届く。
  - 返った台本が、ふつうの返事と同じに再生される。
  - 電池の無い PC で誤った知らせが出ない。
  - OS への登録に失敗したら記録が残り、残りのイベントは動き続ける。
- 詳細は同じフォルダの `brief.md`。

## Introduction

正典（ukadoc）は、PC のスリープ・電池・スクリーンセーバー・モニターの電源・画面のロック・利用者の切り替えを知らせるイベントを 14 決めている。areka はこれを送り、何を話すかは SHIORI の返事に任せる。

例を 3 つ挙げる。

- 利用者が PC をスリープから起こすと、検体 `emo2` の「おかえり。スリープ明けだよ。」が再生される。今は何も起きない。
- 電池の残りが 30% になると、里々の検体の「バッテリが残り 30％です。」が再生される。
- 画面をロックして 10 分後に戻ると、検体 `claudia` が離れていた長さに合わせた台詞を話す。

### 正典

2026-12-23 に 14 のイベントを引き直した。どのイベントも[正典の一覧](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html)に在る。

| イベント | 送り方 | 正典の記述（Reference と条件） |
| --- | --- | --- |
| `OnSysSuspend` | NOTIFY | サスペンド（スリープ・休止の両方）開始。Reference なし |
| `OnSysResume` | GET | サスペンド解除。Reference0＝「通常normal、システムのスケジュールによる自動解除時auto、バッテリー切れで非常停止した場合critical（Windows Vista以降廃止）」 |
| `OnBatteryNotify` | 「起動時のみ[NOTIFY]で通知され、他はGET」 | Reference0＝残り％・1＝残り時間（不明は -1）・2＝`offline`／`online`／`backup`・3＝`high`（2/3 以上）・`low`（1/3 以下）・`critical`（5％以下）・`charging`・`no_battery`・`power_saving` のカンマ区切り |
| `OnBatteryLow` | GET | 「Reference3がlow以下になった場合、OnBatteryNotifyが発生後に本イベントも発生する」。Reference は `OnBatteryNotify` と同じ |
| `OnBatteryCritical` | GET | 「Reference3がcriticalになった場合、OnBatteryNotifyが発生後に本イベントも発生する」。Reference は同じ |
| `OnBatteryChargingStart` | GET | 充電を開始した。Reference は同じ |
| `OnBatteryChargingStop` | GET | 充電を停止した。「満充電になった時とは限らない」。Reference は同じ |
| `OnScreenSaverStart` | NOTIFY | Reference0＝名前・1＝実行ファイルのパス・2＝「実行までの待ち時間(秒)」 |
| `OnScreenSaverEnd` | GET | Reference は `OnScreenSaverStart` と同じ |
| `OnDisplayPowerStatus` | GET | モニターの電源。「ノート型で蓋を閉じた時も対象」。Reference0＝1（ON）／0（OFF） |
| `OnSessionLock` | GET | ロック画面に戻った。「NOTIFYではないが、当然何を実行してもユーザーには見えない」。Reference なし |
| `OnSessionUnlock` | GET | ロック画面から通常の操作に戻った。Reference なし |
| `OnSessionDisconnect` | GET | 簡易ユーザー切り替えでほかの利用者へ移った。Windows では `OnSessionLock` と組で通知される。Reference なし |
| `OnSessionReconnect` | GET | 戻ってきた。Windows では `OnSessionUnlock` と組で通知される。Reference なし |

「GET」のうち、`OnBatteryNotify` と `OnSessionLock` は正典が明記し、ほかは [NOTIFY] の印が無いことから読んだ。

### 正典のほかから分かっていること

SSP ヘルプ・里々・YAYA・pasta の文書を引いたが、`OnBatteryNotify` を送る細かさと、スクリーンセーバーの見つけ方の記述は無かった。代わりに次の手がかりがある。この文書を書いた環境（Linux）では、SSP も Windows も測っていない。

| 手がかり | 出どころ |
| --- | --- |
| SSP の起動の順は `OnInitialize` → `ownerghostname` → `basewareversion` → `capability` → `otherghostname` → `OnBatteryNotify` → … → `OnGhostCalled`（204 なら `OnBoot`） | SSP の実測（`.kiro/specs/completed/ghost-call/research.md` 9.1） |
| 「SSP はバッテリーの様子が変わるたびにこれらのイベントを送るので、残量が 1％減るだけでも OnBatteryLow が飛んでくる」。`OnBatteryLow` の中で、充電中と `critical` のときを除いている | 検体 `claudia` の辞書 `yaya_etc.dic` の注釈（作者の記述で、測定の記録ではない） |
| 起動の台詞に、`OnBatteryNotify` で受けた残量を使う。残量が負なら「状態不明」、残り時間は秒として扱う | SSP に付属するゴーストから作った検体 `emily4` の辞書 `aya_battery.dic` |
| `OnSysResume` は、Reference0 が `auto` なら黙り、`normal` なら迎える。ロックの後に復帰したときは、`OnSessionUnlock` で迎える | 検体 `emo2`・`claudia` の辞書 |
| `OnScreenSaverStart` に台詞を返す（正典では NOTIFY なので再生されない） | 検体「紺野ややめ」・`claudia` の辞書 |
| OS は復帰のたびにまず「自動の復帰」を知らせ、利用者の操作による復帰か、後で操作があったときに、続けてもう 1 つ知らせる。スリープの前にアプリへ与える時間は約 2 秒 | Microsoft の文書（`MicrosoftDocs/win32` の `Power/`） |
| 電池の残りの知らせは、いちばん細かくて 1% ごと | 同上 |

### 用語

- **起きているゴースト**: SHIORI を読み込み、起動の手順を終え、終了や切り替えに入っていないゴースト。隠れているゴーストを含む。
- **隠れているゴースト・順番待ち**: 完了した spec `resident-ghost-rotation` の用語。交代モードで窓を隠しているゴーストと、そのゴーストの台本が再生の番を待っていること。
- **電池の値**: `OnBatteryNotify` の Reference0〜3 の組。

### 仮の答え（測って確かめる）

次の値は**どれも確かめていない**。各要件では【仮 M1】のように印を付ける。

| 番号 | 測ること | 仮の答え | 根拠 |
| --- | --- | --- | --- |
| M1 | SSP が起動の後に `OnBatteryNotify` を送るきっかけ。残り時間だけが変わったときも送るか | 残量の 1%・電源の種類・状態の語のどれかが変わるたび。残り時間だけでは送らない | `claudia` の注釈。残り時間は細かく揺れると見込む |
| M2 | SSP の `OnBatteryLow`・`OnBatteryCritical` は、境目を越えた 1 回か、`OnBatteryNotify` のたびか。5% 以下のとき両方送るか | たびに送る。5% 以下では `OnBatteryLow`、`OnBatteryCritical` の順に両方送る | 正典の「low以下」の字義・`claudia` の注釈 |
| M3 | 1 回の変化で起きるイベントの順 | `OnBatteryNotify` → `OnBatteryChargingStart`／`Stop` → `OnBatteryLow` → `OnBatteryCritical` | 正典が決めるのは `OnBatteryNotify` が先であることだけ |
| M4 | 電池の無い PC で、起動の `OnBatteryNotify` を送るか。その値 | 送る。`-1`・`-1`・`online`・`no_battery` | 正典の `no_battery`・`emily4` の辞書・`system-property-values` の決め |
| M5 | `OnSysResume` の Reference0 の決め方と、`auto` の後に利用者が戻ったときの 2 回目 | 復帰から 2 秒以内に利用者の操作の知らせが来れば `normal`、来なければ `auto`。`auto` の後に来れば `normal` をもう 1 回送る | OS の知らせの順・`emo2` と `claudia` の辞書 |
| M6 | スリープの直前の `OnSysSuspend` が SHIORI に届き終える時間 | 1 秒以内 | OS が与える約 2 秒の半分 |
| M7 | 画面だけを消して眠る形のスリープ（モダンスタンバイ）で、スリープと復帰の知らせが来るか | 来る | 根拠は弱い。来なければ台帳に書き、代わりの方法を開発者に聞く |
| M8 | スクリーンセーバーの名前とパスの形・設定が無いときの値 | 名前は実行ファイルの名前から拡張子を除いたもの・パスは絶対パス・取れなければ空 | 正典は形を書いていない |
| M9 | 復帰・ロック・切り替えのときに OS が知らせる順 | 切り替えは `Disconnect` と `Lock` の組。どちらが先でも、来た順に送る | 正典の「セットで通知」 |
| M10 | スクリーンセーバーが動いているかを、パスワードつきのときも areka から見分けられるか | 見分けられる | Microsoft の文書は、同じ利用者の画面なら分かると書く |

### この要件で決めたこと

`brief.md` の「要件の段で決めること」への答え。2026-12-23 の要件の話し合いで、開発者がどれも承認した。

| 議題 | 決め | 理由 | 要件 |
| --- | --- | --- | --- |
| 1. `OnBatteryNotify` の細かさ | 1% ごと。電源の種類と状態の語の変化でも送る | M1 の根拠 | 3.2 |
| 2. ロック中に返った台本 | 待たせずに、その場で再生する | 正典が「何を実行してもユーザーには見えない」と書き、待たせるとは書いていない。待たせると、解除のときに古い台詞と `OnSessionUnlock` の台詞が重なる | 7.3 |
| 3. スリープの直前に待つ時間 | 全部のゴーストで合わせて 1 秒まで | OS が与える約 2 秒に収める。待たないと、眠った時刻を辞書が覚える前に止まりうる | 2.2 |
| 4. `OnSysResume` と `OnSessionUnlock` の順 | OS が知らせた順に送る。`normal` か `auto` かを待つ間に解除が来たら、`OnSysResume` を先に送る | `claudia` の辞書は、復帰・解除の順に届くことを前提にしている | 2.6・7.4 |
| 5. 隠れているゴースト | 送る。順番待ちの間は送らない | `resident-ghost-rotation` の要件 3.5・3.6 の決まり | 1.4・1.5 |

## Boundary Context

- **In scope**:
  - 14 のイベントを、起きているゴースト全部へ送ることと、返った台本の再生。
  - 起動のときの `OnBatteryNotify`。
  - OS の知らせを受けられないときの記録と、終わるときの片付け。
  - 仮の答え（M1〜M10）の測りと直し。
  - 決定論のテスト・網羅台帳の 14 行・`doc/compat-architecture.md` §8 の行（台帳と §8 に書くのは実装の段）。
- **Out of scope**（網羅台帳ではどれも今のまま）:
  - `OnDarkTheme`・`OnTabletMode`・`OnDisplayHandover`・CPU とメモリの負荷・ネットワーク・ごみ箱・予定表・`OnNotifyOSInfo`。
  - `OnDisplayChange`・`OnDisplayChangeEx`・機器の抜き差し・壁紙（`desktop-change-events`）と、再生中の曲と動画（`now-playing-events`）。
  - 外部アプリ「きのこ」が送る同じ名前の `OnBatteryLow`・`OnBatteryCritical`（しきい値と Reference が違う別の項目）。
  - スリープ・ロック・消灯の間に台本の再生や時刻のイベントを止めること。
  - Windows の終了のときの扱い。今のまま変えない。
- **Adjacent expectations**:
  - `system-property-values`（タスク分解まで済み・未実装）: OS の知らせを受ける所と、電池・モニター・セッション・スクリーンセーバーの値を読む所を持つ。本 spec はそれを使い、自分では作らない。このため**向こうの実装が先に要る**。`brief.md` の「窓の手続きで受ける」（ゴーストの窓で受ける案）は、向こうの設計「後の spec の使い方」に置き換わった。向こうが答える `system.power.*`・`system.monitor.power`・`system.session.state`・`system.screensaver.state` と、本 spec のイベントは食い違わない。スクリーンセーバーは、向こうの 5 秒ごとの測りと同じ時に調べる（5.1・5.2 の 6 秒と 8.5 の根拠）。
  - `key-press-event`（着地済み）: 送ってよいイベント名の表を、`events.rs` から別のファイルへ移した。本 spec は移った後の表に 14 の名前を足し、`events.rs` の行を増やさない。
  - `minute-hour-events`（タスク分解まで済み・未実装）: 本 spec の `brief.md` は先に要るとしていたが、理由は `events.rs` の行数だけだった。上の決めにより、働きのうえでは待たない。
  - `shiori-capability-notify`（タスク分解まで済み・未実装）: 起動の `capability` を `OnInitialize` の直後に送る。本 spec の起動の `OnBatteryNotify` はその後に置き、ほかのイベントどうしの順を変えない。
  - `ondestroy-on-exit`・`tasktray-ghost-icon`: 終了の手順と通知領域のアイコンは変えない。`emily4` は電池の残りを通知領域のアイコンで見せるので、アイコンが替わるには `tasktray-ghost-icon` の実装も要る。
  - `tasktray-minimize`（タスク分解まで済み・未実装）: 利用者の切り替えのときの強制の最小化と、`OnWindowStateMinimize`・`OnWindowStateRestore` を持つ。本 spec は送らない。
  - `desktop-change-events`・`now-playing-events`（どちらもタスク分解まで済み・未実装）: 起きているゴースト全部へ配る本 spec の道を使う。

## Requirements

### Requirement 1: 起きているゴースト全部へ知らせる

**Objective:** As a ゴーストの作者, I want PC の様子の変化がどのゴーストにも同じ決まりで届くこと, so that ほかのイベントと同じ書き方で返事を用意できる

#### Acceptance Criteria

1. When Requirement 2〜7 の出来事が起きた, the areka shall そのイベントを、起きているゴーストの全部へ、起きた順に 1 体につき 1 回ずつ送る
2. When SHIORI が GET のイベントに台本を返した, the areka shall マウスのイベントの返事と同じ決まりで再生する（台詞の最中なら今の台詞を置き換える）
3. When NOTIFY のイベントに SHIORI が台本を返した, the areka shall その台本を再生しない
4. While 交代モードの間, the areka shall 隠れているゴーストへも同じイベントを送り、返った台本を交代モードの待ち行列の決まりで再生する
5. While 隠れているゴーストの台本が順番待ちの間, the areka shall そのゴーストへ本書のイベントを送らず、送らなかったことを記録し、後から送り直さない。順番待ちかどうかは 1 つの変化の送り始めに 1 回だけ見て、その変化から起きるイベントは、途中で順番待ちに入っても最後まで送る
6. While ゴーストが起動・終了・切り替えの途中（終了と切り替えの前に今の台詞の終わりを待つ間を含む）である, the areka shall そのゴーストへ本書のイベント（3.1 の起動の知らせを除く）を送らず、送らなかったことを記録し、後から送り直さない。起動の途中に変わった電池の値も同じ扱いとする。例外として、起動の挨拶が始まってから起動の手順が終わるまでと、簡易の起動の途中は、起動の後に届くことを許す
7. If 1 体のゴーストへ送れなかった, then the areka shall 残りのゴーストへの送りを続ける
8. When OS が同じ状態を続けて知らせた, the areka shall 状態が変わった最初の 1 回だけイベントを送る
9. When 本書のイベントを受けたゴーストが、対応する `system.*` の値を読んだ, the areka shall その変化より前の値を返さない
10. The areka shall 起動した時点の PC の様子を初めの状態とし、起動の後に変化が無ければ本書のイベントを送らない（3.1 の起動の知らせを除く）

### Requirement 2: スリープと復帰

**Objective:** As a 利用者, I want PC を眠らせたことと起こしたことがゴーストに伝わること, so that 戻ったときに「おかえり」と迎えてもらえる

#### Acceptance Criteria

1. When PC がスリープか休止に入ることを OS が知らせた, the areka shall `OnSysSuspend` を NOTIFY・Reference なしで送る
2. When `OnSysSuspend` を送った, the areka shall どのゴーストの SHIORI も知らせを処理し終える（NOTIFY の応答が戻る）まで、OS への返事を遅らせる。遅らせる時間は、ゴーストの数によらず合わせて 1 秒までとする【仮 M6】
3. If 1 秒を過ぎても処理し終えないゴーストが居る, then the areka shall 待つのをやめて記録を残し、スリープを妨げない。送りかけの `OnSysSuspend` は取り消さず、復帰の後に届くことを許す
4. When PC がスリープか休止から戻り、利用者の操作による復帰だと 2 秒以内に OS が知らせた, the areka shall `OnSysResume` を GET・Reference0＝`normal` で 1 回送る【仮 M5】
5. If 復帰から 2 秒が過ぎても利用者の操作の知らせが無い, then the areka shall `OnSysResume` を GET・Reference0＝`auto` で 1 回送る【仮 M5】
6. If `normal` か `auto` かを待つ間に画面のロックが解除された, then the areka shall 利用者の操作による復帰とみなし、`OnSysResume`（`normal`）を送ってから `OnSessionUnlock` を送る【仮 M5】
7. When `auto` を送った後、次にスリープへ入る前に、利用者の操作があったことを OS が知らせた, the areka shall `OnSysResume` を Reference0＝`normal` でもう 1 回だけ送る【仮 M5】
8. While `normal` か `auto` かを待っている, the areka shall その間に起きた本書のほかのイベントを、`OnSysResume` の後に、起きた順で送る
9. The areka shall Reference0 に `critical` を入れない（正典が「Windows Vista以降廃止」とする値）
10. When スリープの知らせを受けないまま復帰の知らせだけが来た（電池切れによる緊急のスリープなど）, the areka shall `OnSysSuspend` を後から送らず、`OnSysResume` だけを 2.4〜2.8 の決まりで送る。areka が起動してから `OnSysResume` をまだ 1 度も送っていないときに、自動の復帰の知らせも無く利用者の操作の知らせだけが来た場合は、待たずに `normal` を 1 回送る
11. If `normal` か `auto` かを待つ間に、またスリープか休止に入ることを OS が知らせた, then the areka shall `OnSysResume`（`auto`）、待たせていたほかのイベント、`OnSysSuspend` の順に送る【仮 M5】
12. If `normal` か `auto` かを待つ間に areka が終わる, then the areka shall 待っていた `OnSysResume` とほかのイベントを送らず、終了を遅らせない

### Requirement 3: 電池の残りの知らせ

**Objective:** As a ゴーストの作者, I want 電池の残りと電源の様子が、起動のときと変わったときに届くこと, so that 残りを台詞や通知領域の絵に映せる

#### Acceptance Criteria

1. When ゴーストの SHIORI が読み込まれた（ふつうの起動・切り替え・呼び出し・ネットワーク更新の後の起動・ゴーストと SHIORI の読み直し）, the areka shall 起動の台詞を求めるイベントより前、`capability` より後に、`OnBatteryNotify` を NOTIFY でそのゴーストへ 1 回送る。SHIORI/2.x のゴーストへも送る
2. When 起動の後に残量の％・電源の種類・状態の語のどれかが変わった, the areka shall `OnBatteryNotify` を GET で送る【仮 M1】
3. When 残り時間だけが変わった, the areka shall `OnBatteryNotify` を送らない【仮 M1】
4. The areka shall Reference0 に残量の％を整数で、Reference1 に残り時間を秒で入れ、分からないものには `-1` を入れる
5. The areka shall Reference2 に、電池で動いていれば `offline`、電源につながっていれば `online` を入れ、OS から分からなければ空の文字列を入れる。UPS は見分けず、`backup` を使わない
6. The areka shall Reference3 に、当たる状態の語を `high`・`low`・`critical`・`charging`・`no_battery`・`power_saving` の順に空白なしのカンマ区切りで入れ、同じ時点の `system.power.battery.flag` と同じ値にする。`high`・`low`・`critical` は OS の判定に従い、残量の％から計算し直さない（OS の文書では `low` は 33% 未満、`critical` は 5% 未満なので、ちょうど 33% と 5% は正典の「1/3 以下」「5％以下」とずれうる）
7. While PC に電池が無い, the areka shall 起動の `OnBatteryNotify` を Reference0＝`-1`・1＝`-1`・3＝`no_battery` を含む値（節約機能が入っていれば `no_battery,power_saving`。3.6 と同じ値）で送る。その後は、電池が付くか電源の種類が変わるまで、電池のイベントを 1 つも送らない【仮 M4】
8. If 電池の値を OS から 1 つも取れない, then the areka shall 電池のイベントを送らず、最初の 1 回だけ警告の記録を残し、ゴーストの起動を続ける
9. When PC がスリープから戻った後に、眠る前と電池の値が違っていた, the areka shall 今の値の `OnBatteryNotify` を 1 回だけ送り、眠っていた間の変化を 1 つずつ送らない

### Requirement 4: 電池の残りが少ないことと、充電

**Objective:** As a 利用者, I want 電池が減ったことと充電の始まり・終わりにゴーストが反応すること, so that 電池が切れる前に気づける

#### Acceptance Criteria

1. When GET で送った `OnBatteryNotify` の Reference3 に `low` か `critical` が含まれる, the areka shall その後に `OnBatteryLow` を GET で送る（境目を越えた 1 回だけでなく、`OnBatteryNotify` を送るたびに送る）【仮 M2】
2. When GET で送った `OnBatteryNotify` の Reference3 に `critical` が含まれる, the areka shall `OnBatteryLow` の後に `OnBatteryCritical` を GET で送る【仮 M2】
3. When 電池が充電中でない状態から充電中に変わった, the areka shall `OnBatteryNotify` の後に `OnBatteryChargingStart` を GET で 1 回送る
4. When 電池が充電中の状態から充電中でない状態に変わった（満充電になって止まった場合を含む）, the areka shall `OnBatteryNotify` の後に `OnBatteryChargingStop` を GET で 1 回送る
5. If 電池が取り外されて充電中でなくなった, then the areka shall `OnBatteryChargingStop` を送らず、`OnBatteryNotify` だけを送る
6. The areka shall 4.1〜4.4 のイベントの Reference0〜3 に、直前に送った `OnBatteryNotify` と同じ値を入れる
7. When 1 回の変化で 4.1〜4.4 のイベントが 2 つ以上起きる, the areka shall 充電の開始か停止、`OnBatteryLow`、`OnBatteryCritical` の順に送る【仮 M3】
8. When 起動の `OnBatteryNotify` を NOTIFY で送った, the areka shall その値が `low`・`critical`・`charging` を含んでいても、`OnBatteryLow`・`OnBatteryCritical`・`OnBatteryChargingStart` を続けて送らない

### Requirement 5: スクリーンセーバー

**Objective:** As a ゴーストの作者, I want スクリーンセーバーの始まりと終わりが届くこと, so that 利用者が戻ってきたときに迎えられる

#### Acceptance Criteria

1. When スクリーンセーバーが始まった, the areka shall 始まってから 6 秒以内に `OnScreenSaverStart` を NOTIFY で送る【仮 M10】
2. When スクリーンセーバーが終わった, the areka shall 終わってから 6 秒以内に `OnScreenSaverEnd` を GET で送る【仮 M10】
3. The areka shall 2 つのイベントの Reference0 にスクリーンセーバーの名前、Reference1 に実行ファイルの絶対パス、Reference2 に始まるまでの待ち時間を秒で入れ、取れないものには空の文字列を入れる【仮 M8】
4. The areka shall `OnScreenSaverEnd` の Reference に、組になる `OnScreenSaverStart` と同じ値を入れる
5. If スクリーンセーバーが始まってから 5 秒たたずに終わり、始まりを見つけられなかった, then the areka shall `OnScreenSaverStart` も `OnScreenSaverEnd` も送らない
6. When areka の起動の前から動いていたスクリーンセーバーが終わった, the areka shall 終わった時点で調べた値を Reference に入れて `OnScreenSaverEnd` を送る

### Requirement 6: モニターの電源

**Objective:** As a ゴーストの作者, I want 画面が消えたことと点いたことが届くこと, so that 誰も見ていない間の振る舞いを変えられる

#### Acceptance Criteria

1. When モニターの電源が切れたことを OS が知らせた（ノート型の蓋を閉じた場合を含む）, the areka shall `OnDisplayPowerStatus` を GET・Reference0＝`0` で送る
2. When モニターの電源が入ったことを OS が知らせた, the areka shall `OnDisplayPowerStatus` を GET・Reference0＝`1` で送る
3. When モニターが減光した、または減光から明るさが戻った, the areka shall `OnDisplayPowerStatus` を送らない（減光は点灯として扱う）
4. When 起動の直後に OS が今のモニターの電源を知らせた, the areka shall それを初めの状態として覚え、`OnDisplayPowerStatus` を送らない

### Requirement 7: 画面のロックと利用者の切り替え

**Objective:** As a ゴーストの作者, I want 画面のロックと利用者の切り替えが届くこと, so that 席を外した利用者が戻ったときに台詞を変えられる

#### Acceptance Criteria

1. When 画面がロックされた, the areka shall `OnSessionLock` を GET・Reference なしで送る
2. When 画面のロックが解除された, the areka shall `OnSessionUnlock` を GET・Reference なしで送る
3. While 画面がロックされている, the areka shall `OnSessionLock` とほかのイベントに返った台本を、ロックしていないときと同じに再生し、解除まで待たせない
4. When スリープからの復帰とロックの解除が続けて起きた, the areka shall `OnSysResume` と `OnSessionUnlock` を、OS が知らせた順に、どちらも省かずに送る（2.6 の場合は 2.6 の順とする）
5. When 利用者の切り替え、またはリモートの接続の切断で、areka の動いている画面が切り離された, the areka shall `OnSessionDisconnect` を GET・Reference なしで送る
6. When 切り離された画面に利用者が戻った, the areka shall `OnSessionReconnect` を GET・Reference なしで送る
7. When 切り離しとロック、または戻りとロックの解除が組で起きた, the areka shall 両方のイベントを、OS が知らせた順に送る【仮 M9】。切り離しの直後に戻りが来たときも、どちらも省かない
8. The areka shall areka を動かしている利用者の画面に起きた変化だけを送り、同じ PC のほかの利用者のロックや切り替えを送らない

### Requirement 8: 失敗したときと、負担

**Objective:** As a 利用者, I want OS の知らせを受けられない PC でもゴーストがいつもどおり動くこと, so that この機能のために areka が止まったり重くなったりしない

#### Acceptance Criteria

1. If OS の知らせの一部を受けられるようにできなかった, then the areka shall どの種類がなぜ失敗したかを警告の記録に残し、メッセージボックスを出さず、残りの種類のイベントを送り続ける
2. When 失敗した種類の知らせを後から受けられるようになった, the areka shall その時点の PC の様子を初めの状態とし、以後の変化から送る
3. The areka shall 本書のイベントを送ることと返事を待つことを理由に、窓の描画・マウスとキーの応答・ほかのゴーストの台本の再生を止めない
4. The areka shall 電池・モニター・ロックの変化を、OS の知らせをきっかけに見つけ、決まった間隔で調べない。ただし電源の種類が変わった後の数秒の間に限り、充電の状態を 2 回まで読み直してよい（充電の状態だけの変化を知らせる OS の知らせが見当たらないため）
5. The areka shall スクリーンセーバーを調べるために、ほかの目的で起きる回数より多く PC を起こさない
6. When areka が終わるとき, the areka shall OS に頼んだ知らせを全部取り消す。取り消しの途中であることを理由に終了を遅らせない
7. While Windows の終了・再起動・ログオフが決まった後である（終了してよいかの問い合わせの間は含まない）, the areka shall 本書のイベントを送らず、終了のイベントの順と中身を今と変えない
8. When 本書のイベントを送った, the areka shall 送ったことを詳しい記録（debug）にだけ残す

### Requirement 9: 仮の答えの測りと直し

**Objective:** As a areka の開発者, I want 仮の答えを SSP と実機で確かめてから値を決めること, so that 推測のままの値を正典の振る舞いとして公開しない

#### Acceptance Criteria

1. When 実装を始める, the 実装の担当者 shall 送る値と送る場面を作る前に M1〜M10 を測り、SSP と Windows の版・PC の種類・手順・結果を spec のフォルダに記録する
2. If 測った値が仮の答えと違う, then the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す
3. If 測った値が正典の記述と違う, then the 実装の担当者 shall 値を決める前に開発者へ報告する
4. If 電池のある PC が無いなどの理由で測れない項目が残った, then the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わずに実装を進める
5. If 復帰の知らせ（M5）・スリープの直前の時間（M6）・モダンスタンバイ（M7）のどれかを測れない、または仮の答えが外れた, then the 実装の担当者 shall スリープと復帰の部分を作る前に開発者へ報告し、進め方の決めを待つ

### Requirement 10: テストと台帳

**Objective:** As a areka の開発者, I want 送り方がテストと台帳に残ること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria

1. The areka のテスト shall 本物の電源・画面・時計に頼らず、偽の知らせと偽の値と偽の時計で、Requirement 1〜8 の送る場面・送らない場面・順・Reference の値を確かめる
2. The areka のテスト shall 電池の値について、`low` と `critical` の判定がそれぞれ付いた回と付いたまま減った回・どちらも無い状態から一度に `critical` へ移った回・充電の開始と停止・電池の無い PC・値を取れない PC・スリープをまたぐ変化を確かめる
3. The areka のテスト shall ゴーストが 2 体以上居るとき・隠れているとき・順番待ちのとき・起動と終了の途中のそれぞれについて、届くイベントと届かないイベントを確かめる
4. The areka のテスト shall 起動の `OnBatteryNotify` を足した後も、ほかの起動のイベントどうしの順と中身が変わらないことを確かめる
5. When 実機の確かめを行う, the 開発者 shall スリープと復帰・電源の抜き差し・スクリーンセーバー・消灯・ロック・利用者の切り替えを行い、検体の台詞と記録で届いたイベントを見る
6. When 実装を始めるとき, the 実装の担当者 shall 網羅台帳の 14 行の持ち主を本 spec にする（文書だけの段では台帳に触らない）
7. When 実装が終わった, the 網羅台帳 shall 14 行に実装済みの状態と根拠を持つ
8. When 実装が終わった, the `doc/compat-architecture.md` §8 shall 正典が黙る点の決め（M1〜M9・ロック中の再生・スリープの直前の待ち・隠れているゴースト・`backup` を使わないこと）と根拠を持ち、SSP と違う所があれば違いも持つ

## 要件の話し合いで決めたこと

2026-12-23 に、開発者が全部を推奨どおり承認した。測って仮の答えが外れたら、9.2・9.3・9.5 に従う。

| 番号 | 問い | 決め | 要件 |
| --- | --- | --- | --- |
| 1 | `OnBatteryLow`・`OnBatteryCritical` を、`OnBatteryNotify` のたびに送るか、境目を越えた 1 回だけか | たびに送る。SSP の振る舞いに合わせる。話しすぎを抑える仕組みを持たない辞書（里々の検体など）は、1/3 以下で 1% 減るたびに話す。`brief.md` の「1 回ずつ」は、1 つの出来事につき 1 回と読んだ | 4.1・4.2 |
| 2 | `OnBatteryNotify` を 1% ごとに送るか | 送る | 3.2・3.3 |
| 3 | `auto` を送った後に利用者が戻ったとき、`normal` をもう 1 回送るか | 送る。送らないと、`auto` で黙る辞書は利用者を迎えられない | 2.7 |
| 4 | `normal` か `auto` かを見分けるために 2 秒待ってよいか | 待つ | 2.4・2.5 |
| 5 | スリープの直前に 1 秒まで待ってよいか | 待つ。知らせを受ける所を「待たせない」とする `system-property-values` の設計の例外になるので、設計の段で合わせる | 2.2 |
| 6 | 電池の無い PC で、起動の `OnBatteryNotify` を送るか | `no_battery` で送る | 3.7 |
| 7 | UPS を `backup` として見分けるか | 見分けない。`system-property-values` の決めにそろえる | 3.5 |
| 8 | ゴーストと SHIORI の読み直しでも起動の `OnBatteryNotify` を送るか | 送る。辞書が覚えた値は読み直しで消える。`capability` の決めと同じ | 3.1 |
| 9 | スクリーンセーバーの名前は、ファイルの名前か、設定の画面に出る名前か | ファイルの名前 | 5.3 |
| 10 | リモートの接続の切断でも `OnSessionDisconnect` を送るか | 送る。正典のイベントの説明は利用者の切り替えだけを挙げるが、`system.session.state` の説明はリモートの切断でもこのイベントが起きると読める | 7.5 |
| 11 | 1 つの変化で 2 つ以上のイベントを送る途中で、台本が順番待ちに入ったらどうするか | その変化の分は最後まで送る | 1.5 |
| 12 | `normal` か `auto` かを待つ間に、また眠るか areka が終わったらどうするか | 眠るときは `auto` を先に送る。終わるときは送らない | 2.11・2.12 |
| 13 | スクリーンセーバーの 2 つを別の spec に切り出すか | 切り出さない | 5 |
| 14 | 充電の状態だけの変化をどう見つけるか | 電源の種類が変わった後だけ、2 回まで読み直してよい | 8.4 |
| 15 | 機材が無くて測れない項目をどうするか | 「未確認」と書いて進める。M5・M6・M7 だけは開発者に報告して決めを待つ | 9.4・9.5 |
