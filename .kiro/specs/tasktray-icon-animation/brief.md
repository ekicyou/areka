# Brief: tasktray-icon-animation

> 2026-12-12 起票。`tasktray-icon` の要件の話し合いで、ゴーストのアイコンは動かさずに出すと決め、動かす分をここへ切り出した。正典は ukadoc MCP で引いた（SSP 2.9.40 の形）。着手時に引き直す。

## Problem

ゴーストの作者が、通知領域（タスクトレイ）のアイコンに動く画像を指定しても、areka では 1 コマ目のまま動かない。`icon.interval` や台本の `--interval` で動く時機を決めても働かない。「知らせが在るときだけアイコンを動かす」といった使い方ができない。

## Current State

- 正典（ukadoc・要旨）:
  - descript の `icon,ファイル名`: `.ico` のほか、動く画像（ANI・GIF・APNG・WebP）と静止画（PNG など）を指せる。動く画像は、ファイルの中の各コマの待ち時間とループ回数のとおりに動く（SSP 2.9.40 から）。
  - descript の `icon.interval,再生間隔`: `icon` の動く画像が動く時機。語は台本の `--interval` と同じ。無ければファイルのループ回数に従い、終わったら最後のコマで止まる。台本で指したアイコンには使われない（SSP 2.9.40 から）。
  - descript の `icon.minimize.interval,再生間隔`: 最小化のときのアイコンの同じ指定（SSP 2.9.40 から）。
  - 台本の `\![set,tasktrayicon,ファイル名,テキスト(,--duration=待機時間(,--runcount=繰り返し回数)(,--interval=再生間隔))]`:
    - `--duration`（ミリ秒）: `.ico` では `ファイル名00.ico`・`ファイル名01.ico`…を数字の順に読んで、その間隔で差し替える。動く画像では全コマの待ち時間をその値に替える（下限 50 ミリ秒）。`.ico` は `--duration` が在るときだけ動く。
    - `--runcount`: 繰り返しの回数。無ければファイルのループ回数（ANI は無限・GIF は NETSCAPE 拡張が無ければ 1 回）。連番の `.ico` は無限。
    - `--interval` の語: `always`（止まらない）・`runonce`（1 回）・`runcount,N`（N 回）・`never`（1 コマ目で止まる）・`rarely`（毎秒 1/4）・`sometimes`（毎秒 1/2）・`random,N`（毎秒 1/N・省くと 2）・`periodic,N`（終わってから N 秒ごと・省くと 1）。`--interval=random:5` の綴りも受ける。
    - どれも終わったら最後のコマで止まる。`random`・`periodic`・`rarely`・`sometimes` は最初は 1 コマ目で止まり、再生のたびに 1 コマ目から始まる。
    - `--interval` と `--runcount` が両方在れば `--interval` が勝つ。ただし抽選と周期の語では、`--runcount` を 1 回の再生あたりの回数に使う。
    - 指定は最小化と復帰の後も保たれ、`--reset` で取り消す。
- areka（`tasktray-icon`・`tasktray-ghost-icon` の着地の後の見込み）: descript の `icon` と台本が指す絵を読み、動く画像は 1 コマ目を出す。`icon.interval` は働かせず記録を残す。
- 使える物: GIF・APNG・WebP の全部のコマと待ち時間とループ回数を読む仕組みは `areka-emo-atlas` に在る（シェルの動く画像のために作ったもの）。ANI を読む所は無い。SERIKO の `interval` の語と抽選は `areka-seriko` に在る（語の意味は surfaces.txt と同じ、と ukadoc が書いている）。
- 網羅台帳（`doc/ukadoc-coverage/`）: `icon.interval`・`icon.minimize.interval` の項目が無い（目録が SSP 2.9.40 より前の ukadoc から作られている）。
- BTS の要望 3 件（BTS 0000390・0000416・0000418）が動く絵の話。0000418 は、台本で毎秒差し替えると `OnSurfaceRestore` が届かなくなるという指摘で、SSP は未対応のまま。

## Desired Outcome

- descript の `icon` が動く画像を指すゴーストを起こすと、通知領域のアイコンがファイルの待ち時間と回数のとおりに動く。
- `icon.interval` と台本の `--interval`・`--duration`・`--runcount` が、正典の表のとおりに働く。
- 動いていないアイコン（`never`・再生の終わった後・抽選の待ち）は、通知領域を呼ばない。
- 2 体以上のゴーストのアイコンが、互いに関わりなく動く。
- 網羅台帳の該当の行が実物と合う。

## Approach

`tasktray-icon` が持つ「ゴーストのアイコンの絵を差し替える口」を、こまの時刻が来るたびに呼ぶ。時刻と抽選から「次にどのこまを出すか・いつ起きるか」を決める所は純粋な計算にして、OS の呼び出しから離す。こまのハンドルは読んだときに全部作っておき、動いている間は作らない。

選ばなかった案:

- 毎フレームの描画の刻みに乗せる: 動かない時間も起こされ、待機の負荷が増える。
- 台本の側で毎秒差し替える: 話の再生に割り込み、`OnSurfaceRestore` が届かなくなる（BTS 0000418 の指摘）。

## 議題（要件の段で決める）

1. **待ち時間の下限**。正典の 50 ミリ秒は `--duration` の話。ファイルの中の待ち時間がそれより短いときにどうするか（エクスプローラーへの呼び出しの回数に関わる）。
2. **アイコンが「隠れているインジケーター」の中に在る間**も動かし続けるか（隠れているかを知る手段が在るかを調べてから）。
3. **SERIKO の `interval` の読み手と抽選を使い回すか**。使い回すなら、どのクレートの何を公開するか。
4. **ANI の読み方**（OS に読ませてこまを取り出すか、自前で開くか）。
5. **`icon.minimize.interval`** を、この spec と `tasktray-minimize` のどちらで結ぶか（後に着地する側）。

## Scope

- **In**: 動く画像（ANI・GIF・APNG・WebP）のアイコンの再生／descript の `icon.interval`／台本の `--duration`（連番の `.ico` を含む）・`--runcount`・`--interval`／拡大率が変わったときの作り直し／決定論テスト（注入した時刻と乱数）と実機の確かめ（エクスプローラーの負荷を含む）／網羅台帳の行。
- **Out**: 動かさない絵の読み込みと差し替えの口（`tasktray-icon`）／台本の `\![set,tasktrayicon,…]` の受け口と `--reset`・文言（`tasktray-ghost-icon`）／最小化そのもの（`tasktray-minimize`）／網羅台帳の目録を新しい ukadoc から作り直すこと（`coverage-roadmap-refresh`）。

## Boundary Candidates

- こまの進み方の計算（待ち時間・回数・時機の語 → 次のこまと次に起きる時刻）。
- こまの読み込みと、寸法に合わせたハンドルの組。
- 通知領域への差し替え（`tasktray-icon` の口を使う）。

## Out of Boundary

- シェルのアニメーション（SERIKO）の動き。
- メニュー・クリック・知らせ。

## Upstream / Downstream

- **Upstream**: `tasktray-icon`（アイコンの窓・絵の読み込み・差し替えの口）・`tasktray-ghost-icon`（台本の受け口と引数）。
- **Downstream**: `tasktray-minimize` の `icon.minimize.interval`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `tasktray-minimize`（同じアイコンの差し替え）・`coverage-roadmap-refresh`（台帳の目録）。

## Constraints

- 待機の負荷を増やさない（動かない間は起きない・動いている間もこまごとに確保しない）。
- 差し替えの失敗で areka を止めず、記録を残す。同じ失敗を、こまごとに書き続けない。
- 外部のクレートを改造しない。ハンドルを漏らさない（ゴーストの終了・切り替え・差し替えで片付ける）。

## 規模と区分

- 8〜12 タスクの見込み。区分 A（開発者が起票を頼んだ）。windows-reactor の列で、`tasktray-ghost-icon` の後。着手の席は棚卸で組む。
- 要件定義のモデル: Opus（正典の表が決まっていて、読み手と差し替えの口の先例が在る）。

## 申し送り（tasktray-icon より・2026-12-17 着地）

- 土台の口は `areka_reactor::Foundation::{set_icon, remove_icon, clear_icons}`。アイコンは席の番号を鍵にした `TrayIcon` 1 つで、こまの差し替えも同じ `set_icon` の書き直しで出せる。絵は reactor のスレッドで寸法に合わせて読む（`tray_picture.rs`・読み方は `desk::config` の `TraySource.decode`＝`reactor::icon_image::decode`）。ANI は今は 1 コマ目だけを読む。
- 拡大率が替わっても `TaskbarCreated` は届かない（実機の測り）。届くのは `WM_SETTINGCHANGE` と `WM_DISPLAYCHANGE` で、受ける窓が寸法を測り直し、変わったときだけ全部の絵を読み直して書き直す（`tray_icon_updated why="setting_change"`・同じなら `tray_rescale_skipped`）。寸法はタスクバーの載るモニターの DPI から読む（窓の DPI は知らせの時点でまだ古い）。こまを持つなら、この読み直しで全部のこまを新しい寸法で作り直す必要がある。
- 網羅台帳の descript `icon` の行は `degraded`・担当 `tasktray-icon-animation`。`icon.interval` は今は読んで `tray_icon_interval_ignored`（info）を残すだけ。
- 参照先: `.kiro/specs/completed/tasktray-icon/design.md` の「エクスプローラーの立ち上げ直しと拡大率の変化」・`measurements.md` の 7.3 と 10 節。

## 申し送り（popup-menu-redesign より・2026-12-23 着地）

- 絵のファイルを読む `tray_picture::read_file` は、通知領域のアイコンとメニューのゴーストの一覧の両方が使う。変えるときは両方を確かめる。
