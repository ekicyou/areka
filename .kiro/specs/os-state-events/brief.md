# Brief: os-state-events

> 2026-12-22 `/kiro-discovery` で起票。ukadoc の網羅台帳のうち、持ち主のいない項目を数え直して選んだ 4 本の 2 本目。開発者が 4 本の起票を承認した。

## Problem

- **ゴーストの作者**: スリープからの復帰・電池の残り・スクリーンセーバー・画面のロックに触れる台詞を書いても、areka では呼ばれない。
- **利用者**: PC を起こしても、電池が切れかけても、ゴーストが何も言わない。網羅調査の段階 C「察してくれる」のうち、バッテリー・スクリーンセーバー・スリープ復帰の 3 つの束は、実装済みが 0 件のまま残っている。
- 里々の標準テンプレートは `OnBatteryLow`・`OnBatteryCritical` を、YAYA の標準テンプレートは `OnScreenSaverStart`・`OnScreenSaverEnd` を書いている（`doc/ukadoc-coverage/briefing.md` 5-1）。

## Current State

起票のときの実測（main `779b57e8e`）:

- 下の 14 項目は、網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` で全部 `absent`・持ち主なし。`crates/areka-kanade/src/schedule/events.rs` の `ALLOWED_EVENT_IDS` にも名前が無い。
- OS の知らせを受ける窓の手続きは `crates/wintf/src/ecs/window_proc/{mod,lifecycle}.rs` に在り、`WM_ENDSESSION`・`WM_DISPLAYCHANGE`・`WM_SETTINGCHANGE` の腕を持つ。`WM_POWERBROADCAST` と `WM_WTSSESSION_CHANGE` は、`crates/` を grep して 0 件。
- `WM_ENDSESSION` は窓から `crates/areka-session/src/session_end.rs` へ渡している。窓が複数あっても 1 回だけ扱う決まりも持つ。同じ渡し方を使える見込み。
- Win32 の関数と定数は `crates/tool-bindings` の一覧から作る。電源とセッションの分は一覧に足す必要がある。
- `schedule/events.rs` はちょうど 1,000 行（`minute-hour-events` が減らす）。

正典（ukadoc を 2026-12-22 に引いた・要旨。頁は https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html ）:

| イベント | 送り方と Reference |
|---|---|
| `OnSysSuspend` | スリープ・休止の開始。NOTIFY |
| `OnSysResume` | スリープ・休止の解除。Reference0＝`normal`／`auto`／`critical`（`critical` は Windows Vista 以降廃止） |
| `OnBatteryNotify` | 起動のときだけ NOTIFY、ほかは GET。Reference0＝残り %・1＝残り時間（不明は -1）・2＝`offline`／`online`／`backup`・3＝`high`・`low`・`critical`・`charging`・`no_battery`・`power_saving` のカンマ区切り |
| `OnBatteryLow`・`OnBatteryCritical` | 残りが 1/3 以下・5% 以下。`OnBatteryNotify` の後に、同じ Reference で発生 |
| `OnBatteryChargingStart`・`OnBatteryChargingStop` | 充電の開始と停止。Reference は `OnBatteryNotify` と同じ |
| `OnScreenSaverStart`・`OnScreenSaverEnd` | 開始は NOTIFY。Reference0＝名前・1＝実行ファイルのパス・2＝起動までの秒数 |
| `OnDisplayPowerStatus` | モニタの電源。Reference0＝1（ON）／0（OFF） |
| `OnSessionLock`・`OnSessionUnlock` | 画面のロックと解除。ロックは NOTIFY でない |
| `OnSessionDisconnect`・`OnSessionReconnect` | 利用者の切り替え。Windows ではロックと解除のイベントと組で発生 |

## Desired Outcome

- 上の 14 のイベントが、起きたときに、起きているゴーストの SHIORI へ正典の Reference で 1 回ずつ届く。
- 返った台本が、ふつうの返事と同じに再生される。
- 電池の無い PC でも誤った知らせが出ない。
- OS への登録に失敗したら記録が残り、残りのイベントは動き続ける。

## Approach

- OS の知らせは、窓の手続きで受ける（電源＝`WM_POWERBROADCAST`、モニタと電池＝電源設定の通知の登録、ロックと切り替え＝`WM_WTSSESSION_CHANGE`）。変わった時点を OS が知らせるので、電池と画面を周期で見に行かない。
- スクリーンセーバーの開始と終了を知らせる OS の通知は見当たらないので、動いているかどうかの問い合わせを低い頻度で行う案を推す。頻度は要件で決める。
- 窓は知らせを「OS の様子」の値に直して 1 か所へ渡し、そこから起きているゴースト全部へ配る。窓の数だけ重ねて送らない。
- kanade は値からイベントを組み立てる。OS を直接読まないので、偽の値でテストできる。

採らなかった分け方: 電源・セッション・スクリーンセーバーの 3 本に分ける。どれも同じ受け口・同じ配り先・同じ許可の表を触るので、並べて進められない。

## Scope

- **In**: 上の 14 のイベント・OS への登録と解除・ゴーストへの配り・許可の表の行・起動のときの `OnBatteryNotify`・網羅台帳の 14 行と `doc/compat-architecture.md` §8 の行・決定論のテスト。
- **Out**（どれも網羅台帳では持ち主なしのまま残る）: `OnDarkTheme`・`OnDisplayChange`・`OnDisplayChangeEx`・`OnDisplayHandover`・CPU とメモリの負荷・ネットワーク・機器の抜き差し・ごみ箱・壁紙・予定表・`OnNotifyOSInfo`。

## Boundary Candidates

- OS の知らせを受けて値に直す所（wintf と結線）。
- 変化の判定（前の値と比べて、どのイベントを送るかを決める純粋な関数）。
- イベントの組み立てと送り方（kanade）。

## Out of Boundary

- `system.*` のプロパティ（電源・モニタの照会）は `system-property-values` が持つ。値の取り方を分け合えるなら、先に着地した側の関数を使う。
- 切断・復帰のときの強制の最小化と `OnWindowStateMinimize`・`OnWindowStateRestore` は `tasktray-minimize` が持つ。
- 終了（`WM_ENDSESSION`）の扱いは変えない。

## Upstream / Downstream

- **Upstream**: `minute-hour-events`（`events.rs` の行数を減らす。働きの依存ではなく、ファイルの順）。
- **Downstream**: `desktop-change-events`（`OnDisplayChange`・`OnDisplayChangeEx`・機器の抜き差し・壁紙）と `now-playing-events`（再生中の曲と動画）。どちらもこの spec の受け口と配りを使う。Out に挙げた残りの OS のイベントも同じ。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `system-property-values`・`tasktray-minimize`・`key-press-event`・`overlap-offscreen-events`・`dressup-change-events`（後の 3 本は `ALLOWED_EVENT_IDS` に行を足す＝同じウェーブに置かない）。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M〜L（14〜20 タスク）。要件定義は Opus。20 を超えたら、スクリーンセーバーの 2 つを切り出す。
- `unsafe` には不変条件を書く。登録した通知は、窓を壊すときに必ず外す。
- スリープ・ロック・電池の実機の確かめは、開発者の手が要る。

## 要件の段で決めること（議題の候補）

1. `OnBatteryNotify` を送る細かさ（1% ごとか、状態の語が変わったときだけか）。ukadoc に書いていないので、SSP の MCP で測れるかを先に確かめる。
2. ロック中に返った台本を、その場で再生するか、解除まで待たせるか。
3. スリープの直前の NOTIFY を、OS が止まる前にどこまで待つか。
4. 復帰のときに `OnSysResume` と `OnSessionUnlock` が続けて来たときの順。
5. 交代モードで隠れているゴーストに送るか。
