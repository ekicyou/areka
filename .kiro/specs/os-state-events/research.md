# ギャップ分析: os-state-events

2026-12-23・`main` `e501787` の作業木で調べた。要件（`requirements.md`）は未承認の下書きである。この文書は選べる案と材料を並べるもので、決めるのは要件の話し合いと設計の段である。

この環境（Linux）では Windows も SSP も動かしていない。「未確認」と書いたものは、文書にもコードにも根拠が見つからなかったものである。

## 1. 要約

- 送る道はすでに在る。`KanadeMsg::RaiseEvent` に名前と Reference を渡せば、GET も NOTIFY も送れ、GET の返事は再生される。足りないのは、OS の知らせを受ける所・変化の判定・全席への配り・起動の `OnBatteryNotify`・許す名前 14 行である。
- **働きの前提は `system-property-values`（38 タスク・未実装）**。ただし、向こうの設計どおりに作っても足りない登録が 4 つある（スリープと復帰・残量・電源の種類・節約機能）。
- **モダンスタンバイの PC では、`RegisterSuspendResumeNotification` で登録したプロセスにだけ `PBT_APMSUSPEND` が届く**と Microsoft の文書（Windows 8 のころのもの。今も同じかは未確認）が書いている。最上位の窓を持つだけでは足りない。
- **1 秒の待ちは作れる**。待つ所は知らせのスレッドで、UI スレッドは待たせない。`system-property-values` の「窓の手続きは待たない」の例外になるので、向こうの設計との合わせが要る。
- 規模は 17〜20 タスクの見込み。上限の 20 に近い。スクリーンセーバーを切り出すと 2〜3 減る。

## 2. 今のコード

### 2.1 アプリの出来事が全ゴーストの kanade へ届くまで

> 今の形: 交代モードの盤は `areka-interface/src/swap_board/board.rs`（`Board`・`admit`・`turn_due`）。

使える手本は、周りのゴーストへの知らせ（`OnOtherGhostBooted` など）である。

| 段 | 所 | すること |
| --- | --- | --- |
| 受け手を選ぶ | `areka-session/src/other_ghost_notice.rs` の `recipients` | `GhostSeats` を起きた順に並べ、止まりかけ（`is_closing`）・切り替え中（`switch_in_flight`）・呼び出しの起動の途中（`is_call_booting`）を除く |
| 1 席へ送る | 同 `send_get` | `ghost_swap::withhold_event` で順番待ちの席を除き（`info!` が 1 行残る）、`KanadeMsg::RaiseEvent` を GET・返信端なしで送る |
| 全席へ送る | 同 `send_to_recipients` | 1 席で失敗しても次の席へ続ける |
| kanade が受ける | `areka-kanade/src/actor.rs`（988 行）→ `schedule/change.rs` の `on_raise_event`（452 行） | 許可表と定常を確かめ、`events::raise` で組み立てる。定常以外と、終了・切り替えの保留中は `warn!` を残して捨てる |
| 返事を扱う | `schedule/steady.rs` の `on_reply`（935 行） | 台本なら再生する。話していれば今の台詞と置き換える |
| NOTIFY の返事 | `schedule/mod.rs` の `on_shiori_reply` | 何もしない（再生しない） |

この道について分かったこと:

- `send_get` は GET に固定で、記録の名前も「他のゴースト」用である。`OnSysSuspend` と `OnScreenSaverStart` は NOTIFY なので、そのままでは使えない。
- `recipients` は、**ふつうの起動の途中の席を除かない**。起動の SHIORI の往復は `Boot` の 1 通の処理の中で続けて行われるので、その間に送った `RaiseEvent` は断られず、起動が終わった後に送られる。要件 1.6 に反する。`key-press-event` が設計した `ghost_swap::is_booting(world, seat)`（今ある `Board::is_booting` を席から引く）で除ける。残る穴は、起動の挨拶が始まってから `basewareversion` の往復が終わるまでの短い間だけで、`key-press-event` はそれを許している。
- 隠れているゴーストは `GhostSeats` に残っているので、特別な扱いなしで届く。返った台本は、交代モードの門（`ghost_swap/board.rs` の `admit`）が待ち行列へ入れる。
- `withhold_event` は送る時点の状態を見る。1 回の変化で 2〜3 個の GET を続けて送ると、1 つ目の返事が順番待ちに入る前に残りも送り終える。残りも SHIORI へ届き、後の台本が前の台本と置き換わる。要件 1.5 の文どおりにはならない（議題 6）。
- `GhostSeats` は UI スレッドの `World` にだけ在る（NonSend）。知らせのスレッドからは直接読めない。

### 2.2 知らせのスレッドから UI スレッドへ渡す道

- `wintf::ecs::world::waking_channel`（`WakingSender`）は、どのスレッドから送っても次の tick を起こす。`TickWaker::wake_after` は「2 秒後に起こす」に使える。新しい部品は要らない。
- tick は画面の更新に合わせて回る。消灯・ロック・リモートで `DwmFlush` が待たずに戻るときも、約 16 ミリ秒ごとに回る（`wintf/src/runtime/tick_bridge.rs`）。画面が消えていても配れる見込みである（実機は未確認）。
- UI スレッドが別の仕事で塞がっている間（ゴーストの起動・切り替えなど）は配れない。スリープの 1 秒の待ちはその間も減る。

### 2.3 起動の並び

今の順は `OnInitialize`（`BootInit`）→ `username`（`BootPrefetch`）→ 既定の位置の問い合わせ → 起動の根か `OnBoot` → `basewareversion` → 定常である（`schedule/boot.rs`・364 行）。`shiori-capability-notify` は `OnInitialize` の直後に相 `BootCapability` を足す。

- 読み直し（`BootOrigin::Reloaded`）は `on_prefetch_reply` で `basewareversion` へ直行する。`username` より前に置けば、読み直しも同じ 1 か所で済む。
- 1 つの束に 2 つの往復を並べると、状態機械へ戻るのは最後の結果だけなので、前の失敗が消える。相を足すなら `awaits_reply`（`schedule/mod.rs`）にも足す。足し忘れてもコンパイルは通り、通信の失敗で起動が止まったままになる。
- SHIORI/2.x の相手へは、`shiori2.rs` の `route` が `basewareversion` のほかの NOTIFY を全部送る。`OnBatteryNotify` も届く。要件に決めは無い。
- `KanadeConfig` は値のほかに関数も持てる（`boot_record`・`choice_wake`）。どれも既定は「無し」で、`KanadeConfig::new` を使うテストは影響を受けない。

### 2.4 行数

| ファイル | 今 | 見込み |
| --- | --- | --- |
| `areka-kanade/src/schedule/events.rs` | 1,000（上限） | 足さない。14 行は `key-press-event` が作る `schedule/events_allowed.rs` へ置く |
| `areka-kanade/src/actor.rs` | 988 | 足さない（`RaiseEvent` をそのまま使う） |
| `areka-kanade/src/schedule/steady.rs` | 935 | 置き換えの決まりを変えなければ触らない |
| `areka-kanade/src/schedule/mod.rs` | 823 | 相を 1 つ足すと数行 |
| `areka-kanade/src/msg.rs` | 740 | 欄を 1 つ足すと数行 |
| `areka-ghost/src/runtime.rs` | 891 | 起動の束に関数を 1 つ足すと数行。`system-property-values` も同じ所を触る |
| `areka-session/src/other_ghost_notice.rs` | 約 140（本番の分） | 送り方の引数を足すなら数行 |

`events_allowed.rs` は今は無い。足す行の URL は、網羅台帳の検査が証拠として拾う形（`https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#<名前>:1`）で書く。許可の表の写しを持つ `events_tests.rs`（762 行）にも 14 語が要る。`system-property-values` が作る新しいファイルの行数は、まだ無いので数えられない。

## 3. 隣の設計との突き合わせ

### 3.1 `system-property-values` の知らせの窓

持っているもの:

| 項目 | 向こうの設計 |
| --- | --- |
| スレッドと窓 | `system-notify` スレッドの、表示しない最上位の窓（`WindowType::TopLevel`） |
| 登録 | `RegisterPowerSettingNotification`（`GUID_SESSION_DISPLAY_STATUS` だけ）・`WTSRegisterSessionNotification(NOTIFY_FOR_THIS_SESSION)`・ごみ箱・IP Helper |
| 値の型 | `OsNotice::DisplayPower`・`Session`・`Wallpaper`・`RecycleBin`・`Network`・`InteractionMode` |
| 渡し先 | `NoticeDesk::on_notice`（1 か所）。説明に「待たない」と書いている |
| 待たない理由 | 窓の手続きが止まると、ほかのアプリの一斉の知らせも待たせるため。`SlowPort` も呼ばない |
| 後の spec の使い方 | 窓の手続きに腕、`OsNotice` に変種を足し、`on_notice` から自分の送り先へ渡す。値は `InstantPort` の `power` などを使う |
| 立て直し | 失敗した登録を 60 秒ごとに試し直す。成功したら初めの値から始める |

本 spec が足すもの:

| 要るもの | 理由 | 要件 |
| --- | --- | --- |
| `RegisterSuspendResumeNotification`（窓の取っ手で登録） | モダンスタンバイの PC では、登録したプロセスにだけ届く（4.2） | 2.1〜2.7 |
| `GUID_BATTERY_PERCENTAGE_REMAINING`・`GUID_ACDC_POWER_SOURCE`・`GUID_POWER_SAVING_STATUS` の登録 | 向こうは消灯の知らせしか登録しない | 3.2, 8.4 |
| `PBT_APMSUSPEND`・`PBT_APMRESUMEAUTOMATIC`・`PBT_APMRESUMESUSPEND`・`PBT_APMPOWERSTATUSCHANGE` の腕と、`OsNotice` の変種 | 向こうの表に無い | 2・3 |
| 足した登録を、立て直しと取り消しの対象に入れる | 向こうの一覧は「電源・セッション・ごみ箱・IP Helper」 | 8.2, 8.6 |
| 5 秒の刻みで動作中かを調べて渡す口 | `screensaver_running` は、読まれた時に聞くだけである | 5・8.5 |
| スクリーンセーバーのパスと待ち時間を読む口 | `InstantPort` に無い | 5.3 |

`on_notice` は、自分の状態を書き換えてから本 spec の送り先へ渡す必要がある。逆だと、イベントを受けたゴーストが `system.*` を読んだとき古い値が返りうる（要件 1.9）。

### 3.2 `key-press-event`

許す名前の表を `schedule/events_allowed.rs` へ丸ごと移し、後の spec は末尾に行を足すと決めている。`is_booting` もそこで公開される。本 spec が先に着地するなら、同じ形で 2 つとも作る。

### 3.3 `shiori-capability-notify`

`BootCapability` の応答の腕で `username` を問う設計である。`OnBatteryNotify` をその間に入れると、この腕の行き先が変わる。向こうの設計は、起動の並びを変えると約 20 のテストのファイルに手が入ると数えている。6.3 の案 A なら、この手直しは避けられる。

## 4. OS の仕組み

引いた文書は、GitHub の `MicrosoftDocs/win32` と `MicrosoftDocs/sdk-api`（2026-12-23）である。`learn.microsoft.com` へはこの環境からつながらず、「Prepare software for modern standby」は読めていない。

### 4.1 message-only の窓に届くか

| 知らせ | 文書の記述 | 判断 |
| --- | --- | --- |
| `WM_POWERBROADCAST` のうち一斉に送られるもの（スリープ・復帰・電源の変化） | message-only の窓は「does not receive broadcast messages」（[Window Features](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/winmsg/window-features.md)）。復帰の知らせは「broadcast」と書かれている | **届かない**と読める |
| `RegisterPowerSettingNotification`・`RegisterSuspendResumeNotification` で窓を名指した知らせ | 名指した窓へ送るとだけ書き、窓の種類には触れない | **未確認** |
| `WM_WTSSESSION_CHANGE` | 「sent only to the windows that have registered」（[WTSRegisterSessionNotification](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/wtsapi32/nf-wtsapi32-wtsregistersessionnotification.md)） | 名指しなので届く見込みだが、**未確認** |

`system-property-values` は最上位の窓を選んでいるので、この不明点は設計を止めない。見えない最上位の窓に届くかは向こうの M18 が測る。

### 4.2 スリープの前に OS が与える時間

- `PBT_APMSUSPEND`: 「The system allows approximately two seconds for an application to handle this notification」。過ぎると「the system may interrupt the application」（[PBT_APMSUSPEND](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/Power/pbt-apmsuspend.md)）。窓の手続きの中で待つことには文書の裏付けがある。
- モダンスタンバイ（文書では connected standby）: 画面が消えると、OS がデスクトップのアプリのスレッドを全部止める。止める前に、**登録して受け取ると申し出たプロセスへ** `WM_POWERBROADCAST` を送り、「After a few seconds delay」で止める。待ちの上限は「global, not per process」で、ほかのアプリと分け合う（[Desktop Activity Moderator](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/w8cookbook/desktop-activity-moderator.md)・Windows 8 のころの文書）。今の Windows 11 でも同じかは未確認。
- 同じ文書は、復帰の知らせが届く時機を「not guaranteed」とする。`PBT_APMRESUMEAUTOMATIC` と `PBT_APMRESUMESUSPEND` の 2 つに分かれて来るかも、モダンスタンバイでは未確認（M5・M7）。
- 電池切れなどの緊急のスリープでは、事前の知らせが来ない（[System Power Management Events](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/Power/system-power-management-events.md)）。`PBT_APMRESUMESUSPEND` も、`PBT_APMSUSPEND` を受けたアプリにだけ来る。
- Windows 10 1507 以降では、スリープから起きてすぐ休止に入るとき、`PBT_APMRESUMEAUTOMATIC` が来ない。
- 登録した窓に、一斉の知らせと登録の知らせが二重に来るかは未確認。1.8 の「状態が変わった最初の 1 回だけ」で吸収できる。

### 4.3 電池

- `BatteryFlag` は `high`＝66% より多い・`low`＝33% **より少ない**・`critical`＝5% **より少ない**（[SYSTEM_POWER_STATUS](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/winbase/ns-winbase-system_power_status.md)）。正典は「1/3 以下」「5％以下」なので、**ちょうど 33% と 5% で食い違う**。`critical` のとき `low` の印も立つかは未確認。
- `GUID_BATTERY_PERCENTAGE_REMAINING` の細かさは「the finest granularity is 1 percent」。PC によっては粗い。
- `PBT_APMPOWERSTATUSCHANGE` は登録なしで来るが、「3 percent」ごとなど粗い。
- **充電の印だけが変わったことを知らせる GUID は、文書の一覧に見当たらない**。電源をつないだ知らせの時点で、`charging` の印がもう立っているかも未確認。遅れて立つなら、`OnBatteryChargingStart` は次の 1% の変化まで遅れる。
- 登録した直後に今の値が届くことは、`PowerSettingRegisterNotification` の文書には書かれているが、`RegisterPowerSettingNotification` の文書には無い。要件 6.4 と 1.10 は、届いても届かなくても成り立つ形で作る。

### 4.4 スクリーンセーバー

- 動作中か: `SPI_GETSCREENSAVERRUNNING`。始まりと終わりを知らせる OS の通知は、引いた範囲に見当たらない。
- 待ち時間: `SPI_GETSCREENSAVETIMEOUT`（秒）。
- 実行ファイル: レジストリの `HKCU\Control Panel\Desktop` の `SCRNSAVE.EXE` から読むのが通例である（知識・未確認）。短い名前（8.3 形式）で入っていることがあり、絶対パスへ直す処理が要る（同じく未確認・M8）。
- 今どきの PC では既定で「なし」になっていることが多いと見込む（未確認）。使われる場面は、14 のイベントの中で最も少ない見込みである。

### 4.5 束縛・依存・ライセンス

- このリポジトリは `windows` クレートを使わず、`tool-bindings` の指示書から束縛を作る。クレートの機能の追加は無い。
- 使う名前 36 個を `windows-bindgen` 0.103.1 で 1 つずつ生成し、全部在ることを確かめた（`RegisterSuspendResumeNotification`・3 つの GUID・`PBT_*`・`WTS_*`・`SPI_GETSCREENSAVETIMEOUT`・`RegGetValueW`・`PowerRegisterSuspendResumeNotification` など）。向こうの指示書 `areka-session.system_env.txt` に足せばよい。
- 新しい外部クレートは要らない。`Cargo.lock`・`THIRD-PARTY-NOTICES.md` は変わらない見込みである。「依存を足す spec は 1 ウェーブに 1 本」の席も使わない。

## 5. 要件と今あるものの対応

「無い」＝新しく作る。「制約」＝今の作りか隣の設計が縛る。「未確認」＝測るまで決まらない。

| 要件 | 使えるもの | 足りないもの | 種別 |
| --- | --- | --- | --- |
| 1.1〜1.4, 1.7 | `recipients`・`RaiseEvent`・`on_reply`・交代モードの門 | NOTIFY も送れる配りの口・知らせのスレッドからの受け渡し | 無い |
| 1.5 | `withhold_event` | 続けて送る GET の途中で順番待ちに入ったときの扱い | 制約 |
| 1.6 | `is_closing`・`switch_in_flight`・kanade の `drop_reason` | `is_booting`（`key-press-event`） | 制約 |
| 1.8, 1.10 | 無し | 前の値と比べる純粋な関数 | 無い |
| 1.9 | `NoticeDesk` の状態（未実装） | 状態を先に書いてから渡す順 | 制約 |
| 2.1〜2.3 | `RaiseEvent` の返信端（NOTIFY は往復が済むと `NoReply` を返す）・`ReplyReceiver::recv_timeout` | 登録・1 秒の待ち | 無い・制約 |
| 2.4〜2.8 | `TickWaker::wake_after` | 復帰の状態の移り方と、待つ間の列 | 無い・未確認（M5・M7） |
| 3.1 | 起動の相の仕組み | 相 1 つと、電池の値を kanade へ渡す口 | 無い |
| 3.2〜3.9, 4 | `InstantPort::power`・`value/power.rs`（未実装） | 登録・差の判定・Reference の組み立て | 無い・未確認（M1〜M4） |
| 5 | `InstantPort::screensaver_running`・5 秒の刻み（未実装） | 刻みからの渡し・名前とパスと待ち時間 | 無い・未確認（M8・M10） |
| 6 | `OsNotice::DisplayPower` | 送り先だけ | 無い（小） |
| 7 | `OsNotice::Session` | 送り先だけ | 無い（小）・未確認（M9） |
| 8.1, 8.2, 8.6 | 向こうの `Registration`・立て直し・`stop` | 足した登録の分 | 制約 |
| 8.3 | kanade と SHIORI は席ごとのスレッド | 無し（UI スレッドで返事を待たなければ満たす） | — |
| 8.4 | — | 充電の印の変化を見つける手段 | 未確認 |
| 8.7 | `SessionEnded`・`take_seats_for_exit`（席が無くなるので受け手が 0 になる） | 「途中」の始まりの決め | 制約 |
| 10 | 2 席のテストの支え・`fake_test_support`（未実装） | 偽の知らせと時計の通しのテスト | 無い |

## 6. 進め方の案

### 6.1 全体の置き場

| 案 | 中身 | 良い点 | 悪い点 |
| --- | --- | --- | --- |
| A: 今あるものを広げる | `NoticeDesk` の中に差の判定を書き、`other_ghost_notice.rs` を NOTIFY も送れるように広げる | 新しいファイルが少ない | `NoticeDesk` が「値を持つ」と「イベントを決める」の 2 つを持つ。後の 2 本（`desktop-change-events`・`now-playing-events`）でさらに太る |
| B: 全部を新しく作る | 本 spec だけの窓・スレッド・配りを持つ | 向こうの実装を待たない | 窓と登録が 2 組になり、向こうの設計と食い違う。値の時点もずれ、要件 1.9 を保てない |
| **C: 混ぜる（推す）** | 登録と窓の腕は `system_env/os/notify.rs`・`notice.rs` に足す。差の判定（純粋）と配りは `areka-session/src/os_events/` に新しく作る。受け手の絞りは `recipients` を使い回す | 判定を偽の値だけでテストできる。後の 2 本が配りの口を使える | 向こうの実装が先に要る |

C の流れ:

```
知らせのスレッド（on_notice）→ 状態を更新 → WakingSender
5 秒の刻み（スクリーンセーバー）→ 同じ WakingSender
UI スレッドの系 → 差の判定 → 受け手を選ぶ → 席ごとに RaiseEvent
```

送り口を 1 本にすると、列に入った順がそのまま送る順になる（要件 1.1・7.4・7.7）。電池の値は知らせの時点で 1 回だけ読んで運ぶ。

`system-property-values` を待たないために、窓・電源・セッションの部分だけを先に別のタスクとして切り出す手もある。向こうの「先に着地した側に合わせる」の決まりには反しないが、向こうの設計とタスクの直しが要る。

### 6.2 スリープの直前の待ち（要件 2.2 と向こうの「待たない」）

| 案 | 待つ所 | 評価 |
| --- | --- | --- |
| **W1: 知らせのスレッドの窓の手続きで待つ（推す）** | UI スレッドが席ごとの `ReplyReceiver` をまとめて返し、窓の手続きが残り時間つきの `recv_timeout` で待つ | OS が約 2 秒を与えることに文書の裏付けがある。スリープの知らせのときだけ、最大 1 秒の例外を `on_notice` の外に置く。その間は、ほかのアプリの一斉の知らせも最大 1 秒待つ |
| W2: `PowerRegisterSuspendResumeNotification` の呼び戻しで待つ | OS が呼ぶスレッド | 窓の手続きは待たないので、向こうの決まりをそのまま守れる。**OS が呼び戻しの終わりを待つかは文書に無い（未確認）**。窓への知らせとの順も決まらない |
| W3: 待たない | — | 最も簡単。往復は数ミリ秒〜数十ミリ秒と見込むので、届くことが多いと思われる（未確認）。届く保証は無い |
| W4: ゴーストの窓で受けて UI スレッドで待つ（`WM_ENDSESSION` と同じ形） | UI スレッド | 描画と入力が止まり、要件 8.3 に反する。採れない |

W1 で止まり合いが起きないかを確かめた。知らせのスレッドが待つ相手は、UI スレッド → kanade → SHIORI のスレッドの順である。areka のスレッドは窓へ同期に送らない決まりで（`session_end.rs` の説明と、`log-capture-kit` の `sync_send_guard_test.rs` の許可表）、この 3 つが知らせの窓を待つことは無い。SHIORI の中から areka の最上位の窓すべてへ同期に送られた場合だけ輪になりうるが、1 秒で切れる。

待つ時間の内訳で効くのは、UI スレッドの次の tick（ふつう約 16 ミリ秒）と、kanade が別の往復の最中かどうかである。1 秒を過ぎた NOTIFY は受信箱に残り、復帰の後に送られる。取り消す口は無い。

### 6.3 起動の `OnBatteryNotify`

| 案 | 中身 | 評価 |
| --- | --- | --- |
| **A: `KanadeConfig` に値を返す関数を足す（推す）** | 既定は「無し」。相 `BootBattery` を `BootCapability` と `BootPrefetch` の間に足し、関数が無いか値が取れなければ相を飛ばす | 今ある起動のテストはどれも変わらない。kanade は OS を知らないまま。値は送る直前に読む。関数は `areka-ghost` の起動の束（向こうが作る `BootHooks`）で渡す |
| B: `KanadeConfig` に値を持つ | 起動を始める時点で読んで渡す | 型は単純。SHIORI の読み込みに時間がかかると値が古くなる |
| C: 起動の後に UI から NOTIFY を送る | `RaiseEvent` を使う | 起動の台詞より後になり、要件 3.1 に反する |

`username` より前（A の位置）と後（起動の根の直前）のどちらでも要件 3.1 は満たす。前なら読み直しも同じ 1 か所で済む。後なら、`username` の答えが先に返るという今の順を保てる。SSP の実測には `username` の位置が載っていない。

### 6.4 充電の印の変化

- 知らせだけに頼る: 要件 8.4 の文のまま。印が遅れて立つと、`OnBatteryChargingStart` が次の 1% の変化まで遅れる。
- 電源の種類が変わった後だけ、数秒後に 1〜2 回読み直す: 決まった間隔で調べることには当たらないと読める。先に実機で要るかを測る。
- 5 秒の刻みで一緒に読む: 起きる回数は増えないが、8.4 の文に反する。採るなら要件を直す。

## 7. 設計の段へ渡す議題

1. スリープの直前の待ちを W1〜W3 のどれにするか。W1 なら `system-property-values` の「待たない」に例外を書き足す必要がある（この spec からは触れない）。
2. `RegisterSuspendResumeNotification` を必ず登録すると決めるか。決めるなら、向こうの登録の表・立て直し・取り消しに 1 行足す。
3. 起動の `OnBatteryNotify` の置き場（6.3 の案と、`username` の前か後か）。
4. 配りの口の形。`desktop-change-events`・`now-playing-events` も使うので、名前・Reference・GET か NOTIFY か・返信端の有無を引数に取る 1 つの口にするか。
5. 充電の印の変化の見つけ方（6.4）。
6. 1 回の変化で GET が 2 つ以上あるときの送り方。続けて送るか、前の返事が済んでから次を送るか。続けて送ると、**後の台本が前の台本をすぐに置き換える**（`OnBatteryNotify` の台詞は、`OnBatteryLow` が台詞を返せば読まれないうちに消える）。順番待ちに入った後のイベントも届く（2.1）。
7. 復帰の直後に重なる台詞の扱い。`OnSysResume`・`OnDisplayPowerStatus`・`OnBatteryNotify`・`OnSessionUnlock` が続けて届くと、最後に台本を返したものだけが残る。
8. 仮の答えのうち、外れると作りが変わるもの: M5・M7（復帰の知らせが分かれて来ない）と M6（1 秒で足りない）。ほかは値か条件の直しで済む。
9. 向こうの実装を待つか、窓の部分だけを先に切り出すか（6.1）。

### 調べ残し（測るしかないもの）

- モダンスタンバイでのスリープ・復帰の知らせの有無・順・間隔（登録あり・なしの両方）。
- 電源をつないだ知らせと `charging` の印の時間差、`critical` のときの `low` の印、33% と 5% ちょうどの印。
- 登録した窓に知らせが二重に来るか。
- 2 秒の見分けの時計。復帰の前後で `dola::now()`（眠りの間は進まない）を使えば、眠った時間を 2 秒に数えない見込み。

## 8. 要件で気づいた点

| # | 要件 | 気づいた点 | 直し方の候補 |
| --- | --- | --- | --- |
| 1 | 3.6・4.1・4.2・10.2 | 3.6 は OS の印（33%・5% より少ない）にそろえ、正典の表と 10.2 は「1/3 以下」「5％以下」で読める。33% と 5% ちょうどでどちらが正しいか決まらない | OS の印に従うと書き、10.2 の期待を「印が立った回」で書く |
| 2 | 1.5 と 4.7 | 1 回の変化で 2 つ以上送るとき、途中で順番待ちに入ったら残りを送るかが決まっていない | 「1 回の変化の分はまとめて送る。待っているかは送り始めに見る」と書くか、途中で止めると書く |
| 3 | 2.4〜2.8 | `normal` か `auto` かを待つ 2 秒の間に、また眠りに入ったとき・アプリが終わるときの決めが無い | 眠りに入る前に `auto` を送り、続けて `OnSysSuspend` を送る、など |
| 4 | 2.1・2.4〜2.7 | `OnSysSuspend` を送っていない復帰（緊急のスリープ・areka が知らせを受け損ねた）と、復帰の知らせが来ない場合の決めが無い | 前者は `OnSysResume` だけを送る、後者は送らない、など |
| 5 | 8.4 | 充電の印だけの変化を知らせる通知が見当たらない。「決まった間隔で調べない」と 4.3・4.4 が両立しない PC がありうる | 測ってから決める。許すなら「電源の変化の後の読み直しを除く」と足す |
| 6 | 2.2・2.3 | 「受け取り終える」が、SHIORI の処理が済んだことか、送り終えたことかが読み取れない。1 秒を過ぎた NOTIFY が復帰の後に届くことにも触れていない | 「NOTIFY の往復が済む」と書き、遅れた分は取り消さないと書く |
| 7 | 8.7 | 「途中」がいつ始まるか（終了してよいかの問い合わせか、終了の決定か）が無い。問い合わせの後に利用者が終了を取りやめることがある | 「終了が決まってから」と書く（今のコードが動く時点と同じ） |
| 8 | 1.2 | 台詞の最中に 1% 減るたびに今の台詞が切られうる。話しすぎは「決まっていないこと」の 1 に在るが、台詞が切れることは書いていない | 話し合いで例を出して確かめる。SSP の振る舞いを M の項目に足す |
| 9 | 1.6・1.10・3.1 | 起動の `OnBatteryNotify` を読んだ後、起動が終わるまでに電池の値が変わると、そのゴーストには届かない。文のとおりだが、意図した結果かが書かれていない | 許すと明記する |
| 10 | 1.9 | 「変化を映した後の値」は、送った後にもう一度変われば別の値になる。文のままでは厳密に確かめられない | 「変化より前の値を返さない」と書く |
| 11 | 5.1・5.2・8.5 | 6 秒は「5 秒の刻み＋余裕」という作り方から来ている。8.5 は隣の spec の測りの間隔も書いている | 6 秒は残し、8.5 の括弧は境界の節へ移す |
| 12 | 2.2・8.1・8.8・9.1・10.6 | 「OS への返事を遅らせる」・記録の段（debug）・実装の担当者の手順は、振る舞いではなく作り方か進め方である | リポジトリのほかの spec にも在る書き方なので、残すかどうかだけ確かめる |
| 13 | 9.1・10.5 | M1〜M4 には電池のある PC と SSP、M7 にはモダンスタンバイの PC、M9 には 2 人目の利用者が要る。全部そろわないと 9.1 の「作る前に測る」で止まる | 9.4 の「未確認」のまま進めてよい項目を先に決める |
| 14 | 3.1 | SHIORI/2.x の相手に送るかの決めが無い。今の作りでは届く | 送ると明記する |
| 15 | 7.5・7.6 | リモートで同じ画面へつなぎ替えたとき、`Disconnect` の直後に `Reconnect` が来る見込み（未確認）。両方送るかが読み取れない | 「来た順に両方送る」なら 7.7 に足す |

範囲が広すぎる要件は無い。切り出すなら Requirement 5 で、ほかの要件から切り離せる（6 秒・8.5・M8・M10 も一緒に移る）。

## 9. 規模と危なさ

| まとまり | タスク |
| --- | --- |
| SSP と実機で測り、設計と要件を直す | 2 |
| 登録・窓の腕・`OsNotice` の変種・指示書 | 2 |
| 変化の判定: 電池と充電／モニターとセッション／スリープと復帰 | 3 |
| UI スレッドへの受け渡し・受け手・配り | 2 |
| スリープの直前の待ち | 1 |
| 許す名前 14 行（表が移っていなければ移す） | 1 |
| 起動の `OnBatteryNotify`（kanade の相・`areka-ghost` の束） | 2 |
| スクリーンセーバー（刻みからの渡し・名前とパス・判定） | 2〜3 |
| 通しのテスト（2 体・隠れ・起動と終了の途中・Windows の終了） | 1〜2 |
| 実機の確かめ・台帳・§8 | 1〜2 |
| **合計** | **17〜20** |

- 規模: **L**。新しい OS の知らせと、4 つのクレート（`areka-session`・`areka-kanade`・`areka-ghost`・`tool-bindings`）にまたがる。
- 危なさ: **中**。送る道と再生は今のまま使える。危ないのは、モダンスタンバイの知らせ（M5・M7）と、向こうの実装を待つことの 2 つである。
- `brief.md` の「20 を超えたらスクリーンセーバーを切り出す」には、今の見込みでは当たらない。上端が 20 ちょうどなので、議題 5・6 で作りが増えると超える。切り出すと 15〜17 になる。

## 10. 設計への勧め

- 置き場は 6.1 の C、待ちは 6.2 の W1、起動の知らせは 6.3 の A を軸に比べる。
- 変化の判定は、前の状態・知らせ・時刻を受けて「送るイベントの並びと次の状態」を返す純粋な関数にする。要件 10.1・10.2 をそのまま表のテストにできる。
- `/kiro-design` の前に `git show origin/main:` で `system-property-values`・`key-press-event`・`shiori-capability-notify`・`minute-hour-events` の設計と実装の有無を見直す。

## 11. 要件の話し合いの前の直し（2026-12-23）

8 節のうち 1・4（前半）・6・7・9・10・11・14・15 は要件に反映した。2・3・5・8・13 は話し合いの議題にした。4 の「復帰の知らせが来ない場合」は、送るきっかけが無いので送らない（M7 で測る）。12 はほかの spec と同じ書き方なので残した。

7 節の 1〜9 は設計の段で決める。

## 12. 設計の段の追記（2026-12-23）

### 12.1 調べたこと

> 今の形: `SeatClosing` と `app_ending` は `areka-interface/src/seat_closing.rs`。

- **種類**: 今ある仕組みの拡張（light）。コードと、隣の設計 4 本（`system-property-values`・`key-press-event`・`shiori-capability-notify`・`property-catalog-lists`）を読んだ。Windows では何も動かしていない。
- **使ったスキル**: `kiro-spec-design`（調べ方・まとめ方・見直しの関門）・`japanese-writing`（文章の書き方）。
- **隣の設計の有無**: `origin/main`（`b30a644`）で `minute-hour-events`・`desktop-change-events`・`now-playing-events` は `brief.md` だけ。`tasktray-balloon` も、許す名前の表を `key-press-event` と同じ形で移すと決めている。`property-catalog-lists` も `BootHooks` を作るので、先に在る側へ欄を足す。

コードを読んで分かったこと:

| 所 | 分かったこと | 設計への影響 |
|---|---|---|
| `areka-kanade/src/actor.rs` の `RaiseEvent` の返事 | 断った依頼も `NotSteady` をすぐ返す。受け手が消えていれば `debug!` 1 行 | スリープの待ちは、断られた席で時間を使わない。遅い返事は害が無い |
| `wintf-winmsg-executor` の `Window::new_checked_ex` | 窓の手続きの最中に入れ子で届いた知らせは、手続きを飛ばして既定の処理へ回る | 待つ間に知らせを配ってはいけない。`recv_timeout` は配らないので安全 |
| `areka-session` の `seat_closing::app_ending` | `begin_app_ending`（`WM_ENDSESSION`）と `FirstExit`（`quit_app`）で真になる | 2.12 と 8.7 を 1 つの条件で満たせる |
| `other_ghost_notice::recipients` | 除いた席を記録しない | 要件 1.6 の記録のため、理由を返す関数に分ける |
| `ghost_session.rs`・`runtime_boot.rs` | 本番で `boot_with_gate` を呼ぶのはこの 2 か所 | 電池の関数を渡す所も 2 か所 |
| `dola::now()` | 眠りの間は進まない（`QueryUnbiasedInterruptTimePrecise`） | 2 秒の期限に眠った時間が入らない |

### 12.2 まとめ方（synthesis）

- **広げて考える**: 14 のイベントは「知らせ → 変化の判定 → 1 つの変化のイベントの列 → 全席」の同じ形になる。口は「変化 1 つ＝イベントの列」にした。作るのは 14 のイベントの分だけ。
- **作るか使うか**: 列は `waking_channel`、返事は `reply_channel`、時計は `TalkClock`、受け手の絞りは `other_ghost_notice`、再生は `RaiseEvent` をそのまま使う。新しい同期の部品もクレートも要らない。
- **減らす**: 電池の値を知らせで運ぶのをやめ、読む所を 1 つにした。イベント用の知らせの型を別に作らず、`OsNotice` をそのまま列に載せる。返事を待ってから次の GET を送る状態は持たない。

### 12.3 7 節の議題への答え

| 議題 | 答え | 勧めと違う所 |
|---|---|---|
| 1 | W1。待つ口を `on_notice` の外に置く。期限は 1 つで、席ごとに置き直さない。1 回の眠りで待つのは 1 回 | 二重の知らせで合計 2 秒待つ穴を塞いだ |
| 2 | 必ず登録する | — |
| 3 | 案 A・`username` の前。`capability` の応答の腕から呼ぶ 1 つの関数にする | — |
| 4 | 1 つの口 `broadcast`。引数は 1 つでなく、変化 1 つ分のイベントの列 | 1 つずつ送る口では、順番待ちを変化ごとに 1 回だけ見る決まり（1.5）を守れない |
| 5 | 電源の種類が変わった 1 秒後と 3 秒後に読み直す | — |
| 6 | 返事を待たずに続けて送る | — |
| 7 | 特別な扱いをしない | — |
| 8 | M5・M6・M7 を `sleep.rs`・待つ口・登録 1 つに閉じ込め、後から足す | — |
| 9 | 向こうを待つ。先に作るときの範囲と順を設計に書いた | — |

6.1 の案 C は採った。ただし「電池の値は知らせの時点で 1 回だけ読んで運ぶ」は変えた。眠りをまたぐ変化を 1 回にまとめるには、決まった後の今の値が要るため。失うのは、UI スレッドが塞がった間に戻った変化だけである。

### 12.4 危なさ

- **モニターの初めの知らせ**: 登録の直後に今の値が届くかは文書に無い。届かない PC で最初の消灯を捨てないため、「登録から 2 秒」を境にした（A1 で測る）。
- **電池の読みの遅れ**: 残量の知らせの時点で `GetSystemPowerStatus` が古い値を返すと、1% 遅れて送る（A3 で測る）。
- **復帰の知らせが欠ける PC**: `Asleep` から抜けず、次の `OnSysSuspend` が出ない。先回りの決まりは足さず、M7 で当たれば開発者に報告する。
- **止まり合い**: UI スレッドが全部の窓へ同期に送る OS の関数を呼ぶ形（DDE を使う `ShellExecute` など・知識・未確認）でも、1 秒で切れる。

### 12.5 見直しの関門

機械の確かめ: 要件 78 項目が全部対応の表に在る・境界の 4 つの節が埋まっている・部品が全部ファイルの一覧に在る。判断の見直しで、次を直した（1 回目で通した）: スリープの知らせが `on_notice` を通るかの食い違い・復帰を待つ間に登録がやり直されたときの扱い・期限の後に返る券の扱い・`failure_test.rs` の漏れ。
