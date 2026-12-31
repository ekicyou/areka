# Design Document: surface-restore-event

## Overview

トークが終わり、バルーンが 1 つも出ていない状態が 15 秒続いたら、`OnSurfaceRestore` を GET で 1 回送る。返った台本は、ほかのイベントの返事と同じに再生する。使うのは、この返事で普段の表情へ戻すゴーストの作者と、その利用者である。

あわせて、パッシブモードとインダクションモード（まとめて「制限モード」）を作る。台本が `\![enter,passivemode]` を再生すると、抜けるまで、割り込む雑談・時間切れ・ゴーストの切り替え・終了などが止まる。モードの間は `OnSurfaceRestore` も送らない。

画面の側は、「どのトークのバルーンが、いつ出て、いつ消えたか」「トークがいつ終わったか」「今のサーフェスの番号」「ゴーストの窓が隠れているか」を 1 件の知らせ `StageFacts` にまとめ、変わったときだけ kanade（運行表のクレート `areka-kanade`）へ送る。送るかどうかは kanade が決め、毎秒の `OnSecondChange` が 204 で返った直後に送る。

制限モードは、ゴーストの実行系ごとに 1 つの共有の置き場 `RestrictionCell` に持つ。台本のスレッドが書き、kanade と画面の側が読む。読む側は旗を直に見ず、「終了を断るか」「時間切れを止めるか」のような問いの関数だけを使う。

SSP で測る値（M1〜M17）は、どれもまだ確かめていない。この設計は仮の答えで組み、外れたときに直す所を「測る値と、外れたら直す所」に書く。この文書を書いた環境（Linux）では、ビルドもテストも実行していない。順序の競合も、コードから読み取ったものである。

### Goals

- 待ちの始まりから 15 秒で 1 回送る。遅れは 1 秒まで。
- 知らせがどの順で届いても、送るかどうかの答えが同じになる。
- 測った値が仮の答えと違っても、判断の表の行か、問いの関数 1 つを直すだけで済む。
- 台本がモードを抜け忘れても、利用者が必ず終了できる。メニューが出ないゴーストと、窓もアイコンも無いゴーストでも同じにする。
- モードに入らないゴーストの動きを 1 つも変えない。

### Non-Goals

- areka が自分で既定のサーフェスへ戻すこと。`OnSurfaceChange`。
- バルーンを隠す時点・喋りタイムアウトの既定値・`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` の送り方の変更。
- 喋りタイムアウトの本体設定と、開発者用機能の本体設定を作ること。
- 正典の制限のうち、areka に止める相手が無い 7 個（最小化・nar のダブルクリックなど）の相手の機能を作ること。

## Boundary Commitments

### This Spec Owns

- `OnSurfaceRestore` を送る・送らない・取り消す判断と、その帳簿（`schedule/surface_restore.rs`）。
- 知らせの型 `StageFacts` と、画面の側でそれを作る相（`frame/stage_facts.rs`）。
- `OnSurfaceRestore` の Reference の組み立てと、記録の語 2 つ。
- 文字の層が最後に全消しを当てた時刻の読み口（`TextLayerRuntime::last_clear_all_at`）。
- 席の窓が隠れているかを画面の側が読むこと。答えは今ある `areka_interface::swap_board::is_hidden` が持ち、新しい型も関数も足さない。
- 制限モードの状態・寿命・問いの関数（`areka-kanade/src/restriction.rs`）と、4 つの綴りの受け口（`areka-ghost/src/restriction_sink.rs`）。
- 「トークを再生できるか」の値 `ExecutionSnapshot::talk_playable`。GET と NOTIFY の別・Reference3・`minute-hour-events` の判定は、どれもこの 1 つを読む。
- 利用者の操作を断る判定と記録（`areka-session/src/restriction.rs`）と、「制限モード強制解除」の項目。
- 「すべて終了」で、パッシブモードの席を残す分け方。
- 交代モードで、表示中の席が制限モードの間だけ、待ち行列による切り替えを待たせる決まり（10.8）。

### Out of Boundary

- `schedule/balloon_events.rs` と `State.shown`（3 つのイベントの判断）。読みも書きもしない。
- 見えているバルーンの組 `ExecutionStateUpdate::Balloons` と、`passive`・`induction` のほかの `Status` の語。
- 返事の台本の再生（`steady.rs` の応答の腕）・翻訳・台本の待ち行列。
- 交代モードのうち、10.8 のほかの順番・占有の時間・名指しの切り替え・隠れたゴーストの台本を待たせる決まり。
- `currentghost.scope(ID).surface.num` の答え（`currentghost-property-others`）。
- `\t` の区間（`sakura-time-critical`）と `\![enter,nouserbreakmode]` の旗。どちらも制限モードとは別に数える。
- 台本の指令・MCP・SHIORI の post からの頼み。モードの判定をどこにも置かない（7.8）。
- 更新・インストール・切り替えの手続きの中身。止めるのは利用者が頼む入口だけで、始まった手続きには触らない（10.6）。

### Allowed Dependencies

- 向きは `areka-kanade`（型と判断）→ `areka-runtime`（事実を作る）→ `areka-session`。逆向きの参照は作らない。席が隠れているかと、通知領域の土台が使えるかは、どの層も引ける `areka-interface` の状態を読む。
- `areka-kanade` の新しい型が使うのは `areka-talk` の `TalkId`・`dola` の `TimePoint`・`std` だけ。`areka-seriko` へは依存しない。
- 制限モードの向きは `areka-kanade`（型）→ `areka-ghost`（書く）→ `areka-runtime`（席から引く）→ `areka-input`・`areka-session`・`areka`（操作を断る）。`status.rs` は `std` だけに依存する決まりなので、真偽 2 つだけを受け取る。
- 外部のクレートも、クレートの間の依存も足さない。`Cargo.toml` は変えない。

### Revalidation Triggers

- トークの始まりが `Action::StartTalk` を通らなくなる。
- 台本の先頭に全消しの合図を付ける決まり（`areka-sakura/src/compile.rs:490-498`）か、`TalkLifecycleSignal` の種類が変わる。
- `OnSecondChange` の後に続けて送るイベントが増える（`minute-hour-events`）。
- 切り替えか終了を途中でやめて定常へ戻る道が増える。
- 制限モードへ、台本の 4 つの綴りと強制解除のほかに出入りする道ができる。
- 利用者が終了・切り替え・更新・インストールを頼む入口が増える（`UserOperation` に行を足すか決める）。
- 「トークを再生できるか」を `talk_playable` を通さずに決める所ができる。
- 交代モードのほかに、ゴーストの窓を隠す機能ができる。

## Architecture

### 今の作りで守ること

- kanade の判断は純粋関数 `step` が持ち、時計を読まない。時刻は `Tick`（毎秒）と、知らせが運ぶ値だけから得る。
- 殻は 1 つの一括のうち最後の往復の返事だけを入れ直す（`actor.rs` の `execute_batch`）。1 つの一括に GET を 2 本並べない。
- 往復の間、kanade は次のメッセージを読まない。1 つの `Tick` から始まる往復が全部済んでから、マウスや画面の知らせを処理する。
- 画面の側の台帳は、前と違うときだけ送る。変わらないフレームでは何も確保しない（確保を数えるテストが在る）。
- Rust のファイルは 1,000 行まで。`events.rs` は 1,000 行、`actor.rs` は 988 行、`balloon_visibility_phase.rs` は 973 行である。
- 定常で送った NOTIFY の返事は、`on_shiori_reply`（`schedule/mod.rs:707`）が先に受けて何も返さない。204 の腕は通らない。
- 台本の途中の指令は、台本のスレッドが時刻どおりに受け口へ配る。受け口は、トークごとに作った複製である。

### 流れ

```mermaid
graph LR
    Life[talk lifecycle signals] --> Vis[balloon visibility state]
    Text[text layer] --> Phase[stage facts phase]
    Vis --> Phase
    Present[emo presenter] --> Phase
    Swap[ghost swap] --> Board[SwapBoard in interface] --> Phase
    Phase -->|StageFacts| Ledger[surface restore ledger]
    Start[start talk at step exit] --> Ledger
    Tick[second change 204] --> Judge[surface restore judge]
    Ledger --> Judge
    Judge -->|GET| Shiori[SHIORI]
```

### 制限モードの流れ

```mermaid
graph LR
    Script[enter and leave tags] --> Sink[restriction sink]
    Menu[forced leave item] --> Cell[restriction cell]
    Down[runtime shutdown] --> Cell
    Sink --> Cell
    Cell --> Shell[kanade shell copies per message]
    Shell --> Step[second change, drag, other ghost, choice, restore]
    Cell --> Wiring[runtime wiring of the seat]
    Wiring --> Input[user break and balloon timeout]
    Wiring --> Ops[menu, drop, close]
```

### 決めたこと

| 決めること | 決定 | 理由 |
| --- | --- | --- |
| 知らせの形 | 1 件にまとめ、増分でなく「今の状態」を運ぶ | 1 件が落ちても、次の知らせで正しくなる。別々に送ると、組み合わせの順が増える |
| 知らせの道 | `KanadeMsg::Stage` を新しく作る | `ExecutionStateUpdate` に足すと、`std` だけに依存する決まりの `status.rs` が `TalkId` と `TimePoint` に依存する。新しい道で `actor.rs` に増えるのは 1 行 |
| 待ちの始まりの時刻 | 画面の側が運ぶ「消えた時刻」と「トークの終わりの時刻」の遅い方 | `TalkDone` は時刻を運ばない。`TalkLifecycleSignal::TalkEnded { at }` は止まった瞬間の時刻を既に運んでいる |
| このトークのバルーンか | 文字の層が当てた全消しの時刻が、トークの始まりの時刻以後か | 次の節 |
| 送る所 | `OnSecondChange` が 204 で返った腕 | `OnSecondChange` を 1 秒も休ませない。YAYA の標準の枠は、秒数が一致した 1 秒だけ動く |
| 取り消す所 | `step` の出口 | どのトークも `Action::StartTalk` になってここを通る |
| サーフェスの番号を読む所 | 画面の側 | kanade に依存を足さず、読み元の差し替えも 1 か所で済む |
| モードの置き場 | 実行系ごとの共有の置き場 1 つ | 知らせのメッセージで運ぶと、kanade が知るまでに `OnSecondChange` が GET で 1 回出て、返事の雑談が割り込みうる。画面の表に持つと、SHIORI だけの読み直しで残る |
| 置き場を作る人 | `KanadeConfig` の既定値。`areka-ghost` の `boot_wired` が複製を受け口と `GhostRuntime` へ渡す | `GhostBootOptions` に欄を足すと、全部の欄を書いて組む所を本番とテストで全部直すことになる。実行系を起こすたびに新品になる |
| モードの見せ方 | 問いの関数。旗は非公開 | M10・M13・M14 が外れても、直す所が 1 つで済む |
| 交代を待たせる所 | 順番の状態機械 `Board::turn_due`。進行役が、表示中の席のモードを毎回写す | 門（dispatcher のスレッド）も同じ関数で番の変化を見る。進行役の `blocked` だけに足すと、列の先頭がほかの席の間、表示中の席の台本も出られない |
| 終了を断る所 | `request_close` の先頭 1 か所。「すべて終了」は `request_close_all` の中で席を分ける | メニューの「終了」と Alt+F4 が同じ関数を通る。台本・OS の終了・強制退避・SHIORI の失敗は通らないので、断りようがない |
| 選択肢の期限の数え直し | 抜けた時刻を置き場に残し、「今の期限」と「抜けた時刻＋待ち時間」の遅い方を採る | 状態を持たず、何度計算しても同じ答えになる |
| 「出さない」項目 | 供給関数が「無し」を返せる登記の口を 1 つ足す | 今の供給関数は必ず項目を返す。今の呼び手は変えない |

**「このトークのバルーン」の見分け方**: 前のバルーンが出ている間に表情だけのトークが始まると、始まりの知らせと全消しの合図は別の道で UI へ届く。フレームの途中に届くと、始まりの知らせだけが先に効き、前のバルーンが新しいトークの物に見えるフレームが 1 つできうる。そのまま知らせると要件 2.2 を破る。全消しの合図はトークの最初の合図なので、その発火時刻は `TalkStarted { at }` と必ず同じである。両方を比べれば、時間の幅を仮定せずに見分けられる。追記の台本（`\C`）は全消しを持たず、前のバルーンを引き継ぐので、始まった時点からこのトークの物とする。追記の始まりの取り違えを時刻で防ぐ今の作り（`BalloonVisibilityState::is_unannounced_append`）と同じ考え方である。

### Technology Stack

今ある Rust（2024 edition）のクレート・bevy_ecs・tracing だけを使う。依存と版は変えない。

## 測る値と、外れたら直す所

**M1〜M8 を SSP で測ることが前半の最初のタスク、M9〜M17 を測ることが後半の最初のタスクである**（5.1）。結果は、SSP の版・設定・手順と一緒に、このフォルダの `ssp-measurements.md` へ書く。測れなかった項目は「未確認」と書く（5.4）。違いが見つかったら `requirements.md` の該当の要件と表、この節を直す（5.2）。正典の記述と違うか、2.3 を外すと同じ返事が繰り返されるときは、決める前に開発者へ報告する（5.3）。

**M12・M15・M16 は、正典が書いていない点を読んだ値である。測った値が違えば、要件と設計を SSP に合わせて直す。** areka の仮の答えを残さない。

測り方の共通: 台本を 1 本返した後は 204 だけを返す検体を使い、`ssp_shiori_log.txt` に出る `OnSurfaceRestore` の時刻と Reference を見る。喋りタイムアウトの設定値も書く。

| 番号 | 測る台本・操作 | 仮の答え | 外れたら直す所 |
| --- | --- | --- | --- |
| M1 | `\![set,balloontimeout,3000]` を付けた台詞 | 消えた 15 秒後 | `wait_start` の `Gone` の行を「`ended_at`＋既定の待ち時間」と「消えた時刻」の遅い方へ替える。既定の待ち時間は M2 の `default_timeout` と同じ欄で運ぶ |
| M2 | 表情だけの台本（`\0\s[5]\e`）と `\e` だけの台本 | 届かない | 下の「M2 が『届く』だったとき」 |
| M3 | 返事に台詞を含める。返事の末尾に `\![raise,…]` を付け、続きが台詞を出す | どちらの返事の後も届かない。続きのトークの後は、ふつうのトークとして届く | 開発者へ報告してから直す。返事の後にも届くなら、`settle` の表の `restore_reply` の行を消す。続きの後に届かないなら、`RestoreLedger` に「返事から続いている」の印を足し、`settle` で `ActiveTalk.origin` が `SCRIPT_RAISE_ORIGIN` の間は引き継ぐ |
| M4 | 読み終えたバルーンと、話の途中のバルーンをダブルクリック | 閉じた 15 秒後 | 届かないなら、`RestoreLedger` に「利用者が閉じた」の印を足して `user_break::on_user_break` で立て、`judge` に「送らない」の行を足す（交代モードの畳みは kanade の中断を通らないので混ざらない）。起点が違うなら `wait_start` の `Gone` の行 |
| M5 | `\![set,balloontimeout,0]` と `-1` を付けた台詞を置いたままにする。バルーンが残るかも見る | 出ている間は届かない | 届くなら、`BalloonTalk` に待ち時間の欄（M2 と同じ）を足し、`wait_start` の `Showing` の行に「待ち時間がなしのとき」を足す。**返事の後もバルーンが残るなら**、返事の再生の決まり（4.1）に関わるので、直す前に開発者へ報告する |
| M6 | `\1\s[-1]` の後と、相方の居ないゴースト | `-1` | `references` の `None` の行。隠れているのと居ないので答えが違うなら、`StageFacts::surfaces` の要素を 3 つの場合を持つ列挙へ替える |
| M7 | 15 秒をまたいでドラッグし続ける。右クリックのメニューを開いたままにする | どちらの間も届く | `StageFacts` に「操作中」の欄を足し、`judge` の「窓が隠れている」の行に並べる。値は、ドラッグは可視性の相の `observe_dragging`、メニューは `areka-runtime` の `hold::is_held` を直に読む |
| M8 | `OnSecondChange` に毎秒 `200` と空の `Value` を返す | 届かない | `settle` の「再生の開始」の行に「台本が空なら、前のトークの帳簿を残す」を足す。このゴーストには 204 の腕が来ないので、`after_idle_second` の手順 2 と 3 を別の関数に分け、`on_talk_done`（`schedule/mod.rs`）で空の台本のトークが完了したときにも呼ぶ。呼ぶのは `balloon_events::after_talk_done` の後で、一括に往復がまだ無いときだけとする（GET を 2 本並べない）。空の台本は画面の側の事実を変えないので、知らせは直さない |

どの場合も、変わるのは表の行・知らせと帳簿の欄・判断を呼ぶ所までである。`StageFacts` → 帳簿 → `OnSecondChange` の 204 の後に送る、という骨組みは変わらない（M8 が外れたときだけ、呼ぶ所が 1 つ増える）。M5 で「バルーンが残る」と分かった場合だけは、この spec の外の再生に触れうるので、そこで止めて報告する。

### 制限モードの測り（M9〜M17）

測り方の共通: 台本を外から送れる検体で、`\![enter,…]` を含む台本を 1 本送ってから操作する。`ssp_shiori_log.txt` で、イベントの名前・GET と NOTIFY の別・`Status`・Reference を見る。抜けられなくなったら、SSP の開発者用機能をオンにして「制限モード強制解除」を選ぶ。

| 番号 | 測る台本・操作 | 仮の答え | 外れたら直す所 |
| --- | --- | --- | --- |
| M9 | `\0文字\_w[5000]\![enter,passivemode]\_w[5000]\e` を再生し、前と後の待ちの間の `Status` とメニューを見る。タグの前で話を止めた場合も見る | タグの位置に来た時点 | 「台本の終わり」なら、`RestrictionCueSink` が合図を複製の中に控え、複製が落ちるときに書く（先例は `user_break_cue.rs` の `Drop`）。置き場と読む側は変わらない |
| M10 | インダクションモードだけに入り、バルーンが消えて 15 秒待つ。窓をドラッグする | `OnSurfaceRestore` もドラッグの 2 つも届かない | `restore_withheld_at` か `withholds_drag` から、インダクションモードを外す。要件 2.8・8.4 も直す |
| M11 | パッシブモードで話し終えて待ち時間を過ぎてから、強制解除する。選択肢の待ちの間でも同じことをする | 抜けた時点から、待ち時間の全部を数え直す | 「残りから続ける」なら、モードに居た長さを期限へ足す（置き場に入った時刻を足す）。「すぐ消える」なら、選択肢は `recount_choice` を呼ばず、バルーンは抑止が解けたときの数え直しから制限モードを外す |
| M12 | パッシブモードで話し終えたバルーンをダブルクリックする | 閉じて `OnBalloonClose` が届く | 閉じないなら、`user_break.rs` の「話している間だけ」の条件を外す。**要件 9.2 と設計を直す** |
| M13 | `\![set,balloontimeout,3000]` と `\![set,choicetimeout,3000]` を付けた台本を、パッシブモードで流す | どちらも時間切れにならない | 台本の指定が効くなら、`holds_timeouts` に「台本が時間を指定したか」の引数を足す。呼ぶのは選択肢とバルーンの 2 か所だけである。要件 9.3・9.4 も直す |
| M14 | 2 つに入り、`Status` を見る。片方だけ抜けて、もう一度見る。`\t` の間に別のゴーストから `\![raiseother]` を送る | 別々に数え、パッシブモードの制限が勝つ。理由は `timecritical`・`passivemode`・`inductionmode` の順 | 「後の方だけが残る」なら `RestrictionCell::enter` が相手を下ろす。順が違うなら `other_ghost_refusal` と、`\t` の判定と並べる順を直す |
| M15 | モードごとに、メニューの全部の項目の灰色を書き出す。Alt+F4 と、別のゴーストからの「全て終了」を試す | 要件 10.1 の項目だけが灰色。Alt+F4 は効かない。パッシブモードのゴーストだけが残り、ほかのゴーストには `OnClose` が届く | `UserOperation` に行を足すか消し、当たる項目の供給関数と動作で呼ぶ。Alt+F4 が効くなら `request_close` の判定をメニューの動作へ移す。「全て終了」で全員が終わるなら、`request_close_all` の分け方を外す。ほかのゴーストに `OnCloseAll` が届くか、次の起動で起きるなら、分けた道の理由と名簿の書き方を直す。**要件 10.1・10.4・10.5 と設計を直す** |
| M16 | パッシブモードで、クリック・なで・ホイールをする。ドラッグの途中で出入りする。別のゴーストを起こして終わらせる | クリックなどと `OnOtherGhostBooted`・`OnOtherGhostClosed` は GET で届く。ドラッグは、起きた時点のモードで決まる | クリックなども届かないなら、`withholds_drag` を `withholds_mouse(種類)` へ広げる。開始と終了を組で扱うなら、「開始を抑えたか」の印を kanade の `State` に足す。areka から送るほかのイベントが届かないなら、`change.rs` の `on_raise_event` で断る名前を決める。**要件 8.4・8.5・8.8 と設計を直す**。クリックに返事ができないと、モードを抜けられない辞書が出る（`あやりりす`）ので、そのときは直す前に開発者へ報告する |
| M17 | 入ってから `\![reload,shiori]` と `\![reload,ghost]` を再生する | 残らない | 残るなら、降ろす前の状態を新しい置き場へ写す。写す所は SHIORI だけの読み直し（`rebuild_runtime_in_place`）とゴーストの読み直しの 2 か所である。要件 7.4 も直す |

どの答えでも、「置き場 1 つと、問いの関数」という骨組みは変わらない。

### M2 が「届く」だったとき

要件 2.2 を「トークが終わってから、喋りタイムアウトの時間＋15 秒で送る」へ変える。直す所は次の 4 つである。

| 所 | 直し |
| --- | --- |
| `StageFacts` | `default_timeout: TimeSpan` を足す。画面の側が `balloon_visibility::configured_timeout()`（既定 30 秒か環境変数）を入れる |
| `BalloonTalk` | `timeout: Option<TimeSpan>` を足す。値は `balloon_visibility_wait.rs` の `talk_timeout(state.talk_timeout, configured_timeout())`。台本の `\![set,balloontimeout,…]` を反映し、「タイムアウトなし」は `None` になる。`BalloonVisibilityState::talk_view` が一緒に返す |
| `wait_start` | バルーンを出さなかったトーク（`NotShown` と、事実のトークが帳簿と違う場合）の行を、下の式にする |
| `judge` の `no_balloon` の行 | 「タイムアウトなし」のトークのときだけに狭め、理由の語を `no_timeout` にする |

```text
終わり   = 事実が同じトークなら ended_at、違うなら idle_from（終わった後の最初の Tick）
待ち時間 = 事実が同じトークなら timeout、違うなら default_timeout
始まり   = 終わり ＋ 待ち時間。ほかのトークのバルーンが出ている間は始めず、消えていればその時刻との遅い方
```

`\e` だけの台本は合図を 1 つも出さず、画面の側に届かないので、`default_timeout` と `idle_from` を使う。返事のトーク（2.3）は帳簿を作らないので、この直しの後も繰り返さない。

## File Structure Plan

行数は 2026-12-23 の作業木で数えた。

### 新しいファイル

```
crates/areka-kanade/src/
├── stage_facts.rs                       # StageFacts・BalloonTalk・BalloonStage（型と silent_since だけ）
├── restriction.rs                       # モードの型・置き場 RestrictionCell・問いの関数・出入りの記録（約 190 行）
├── restriction_tests.rs                 # 出入り・重なり・問いの表・終わり
├── actor_sync.rs                        # 殻がメッセージごとに写す物（actor.rs から移す sync_online と、モードの写し。約 35 行）
└── schedule/
    ├── surface_restore.rs               # 帳簿・出口の処理・判断・Reference・GET の組み立て・記録
    ├── surface_restore_tests.rs         # 送る時点・Reference・順の入れ替え
    ├── surface_restore_cancel_tests.rs  # 取り消し・送らない場面・記録
    ├── restriction.rs                   # ドラッグの抑え・ほかのゴーストへの断り・選択肢の期限の数え直し（約 110 行）
    ├── restriction_tests.rs             # Status・GET と NOTIFY・ドラッグ・断り
    └── restriction_wait_tests.rs        # 選択肢の時間切れと数え直し・OnSurfaceRestore を捨てる
crates/areka-ghost/src/
├── restriction_sink.rs                  # 4 つの綴りの受け口（約 90 行）
└── restriction_sink_tests.rs
crates/areka-ghost/tests/ghost/
└── restriction_e2e_test.rs              # 台本から SHIORI の要求までの通し
crates/areka-runtime/src/balloon_visibility_restricted_tests.rs   # 時間切れの見送りと数え直し
crates/areka-input/src/user_break_restricted_tests.rs             # 中断（user_break_tests.rs は 972 行で足せない）
crates/areka-runtime/src/frame/
├── stage_facts.rs                       # 事実を集め、変わったときだけ送る
└── stage_facts_tests.rs                 # 純関数 track と、送る・見送る
crates/areka/src/runtime_tests/
└── frame_stage_facts_e2e_tests.rs       # 実フレームで、トークの番号とバルーンの出入り（Windows・GPU。
                                         # frame_visibility_integration_tests.rs の子として登録する）
crates/areka-session/src/
├── restriction.rs                       # UserOperation・断る判定と記録・強制解除（約 120 行）
├── restriction_tests.rs                 # 操作ごと・モードごとの表
├── restriction_escape_tests.rs          # 抜け出す道（終了の制限より先に書く）
├── seat_closing_restricted_tests.rs     # Alt+F4・「すべて終了」・タスクバー
└── ghost_swap/
    ├── board_restricted_tests.rs        # 置き場は `crates/areka-interface/src/swap_board/`（`board.rs` の隣）。待たせる・自分の台本を先に放す・名指しは通す
    └── director_restricted_tests.rs     # 進行役がモードを写す・隠れてもモードが続く
crates/areka/src/menu/
├── leave_restriction_frame.rs           # 「制限モード強制解除」の枠（約 50 行）
├── leave_restriction_frame_tests.rs
└── restricted_items_tests.rs            # 灰色の項目と、開いた後の変化
.kiro/specs/surface-restore-event/
├── ssp-measurements.md                  # M1〜M17 の測り
└── real-machine.md                      # クローディアと制限モードの実機の確かめ
```

`schedule/events_allowed.rs` は、無ければ作る（「ほかの spec との順」）。

### 変えるファイル

| ファイル | 今の行数 → 見込み | 変えること |
| --- | --- | --- |
| `areka-kanade/src/lib.rs` | 127 → 133 | `stage_facts`・`restriction`・`actor_sync` の宣言と再公開 |
| `areka-kanade/src/msg.rs` | 740 → 746 | `KanadeMsg::Stage(StageFacts)`、`KanadeConfig::restriction`（既定は新品の置き場） |
| `areka-kanade/src/actor.rs` | 988 → 979 | `sync_online` を `actor_sync.rs` へ移し（10 行減る）、呼ぶ 1 行を `sync_external(&config, &mut state)` に替える。`KanadeMsg::Stage` を `Input::Stage` へ写す 1 行。ほかのゴーストの入口は、同じ行の引数を増やすだけ |
| `areka-kanade/src/schedule/types.rs` | 481 → 495 | `Input::Stage`、`State::restore`・`State::restriction`、2 つのスナップショットへの写し |
| `areka-kanade/src/schedule/mod.rs` | 823 → 832 | モジュールの宣言、`route` の 1 行、`step_with` の `balloon_events::settle` の次の 1 行と、先頭・末尾の `recount_choice` の 2 行 |
| `areka-kanade/src/schedule/steady.rs` | 935 → 947 | `on_reply` の `Steady{talk: None}` の `NoContent` の腕が `surface_restore::after_idle_second` を呼ぶ（行の置き換え）。`on_mouse` のドラッグの抑え（`:117-119` の目印と入れ替え）、`fire_choice_timeout_if_due` の先頭の判定、`on_tick` の `discard_in_mode` |
| `areka-kanade/src/status.rs` | 387 → 402 | `ExecutionSnapshot` に `passive`・`induction`、`derive` の 2 行、`talk_playable`。導出表の注釈（184〜185・251 行）の 2 語を、「出どころ未着地」から、欄を写す行へ直す |
| `areka-kanade/src/schedule/other_ghost.rs`・`actor_other_ghost.rs`・`other_ghost.rs` | 119・69・46 → 127・80・49 | 断りの判定・控えと答え・`OtherGhostOutcome::Restricted` |
| `areka-kanade/src/schedule/resources.rs` | 339 → 342 | 許す名前に `leavepassivebutton.caption`（説明の数も直す） |
| `areka-kanade/src/schedule/events.rs` | 1,000 → 減る | 許す名前の表を移した後、冒頭の Reference の表に 1 行。`on_second_change` の `:523` を `snapshot.talk_playable()` に置き換え、説明の文も直す |
| `areka-kanade/src/schedule/events_tests.rs` | 762 → 763 | 許す名前の等値の一覧に 1 語 |
| `areka-ghost/src/runtime.rs`・`lib.rs`（と `tests/ghost.rs` の宣言） | 891・85 → 900・86 | 置き場の複製を受け口と `GhostRuntime` へ渡す。読み口 `restriction()`。`shutdown` の dispatcher の join の後で `end()` |
| `areka-emo-text/src/actor.rs` | 888 → 898 | 最後に当てた全消しの時刻の欄と `last_clear_all_at` |
| `areka-runtime/src/balloon_visibility.rs` | 580 → 605 | 欄 `talk_appended` と読み口 `talk_view` |
| `areka-runtime/src/balloon_visibility_decision.rs` | 311 → 313 | 始まりの信号の腕で `talk_appended` を入れる |
| `areka-runtime/src/frame/status_report.rs` | 356 → 370 | `report_balloons` が「1 つでも出ているか」を返し、続けて `stage_facts::report` を呼ぶ |
| `areka-runtime/src/frame/wiring.rs` | 451 → 480 | 台帳の欄と `restart_stage_facts`。置き場の欄と、`attach_restriction`・`restriction`・`restriction_cell` |
| `areka-runtime/src/balloon_visibility_wait.rs` | 320 → 338 | 抑止に「制限モード」を足す |
| `areka-runtime/src/balloon_visibility_phase.rs` | 973 → 982 | 観測に 1 欄を入れる 1 行と、記録の腕 1 つ |
| `areka-runtime/src/consumer_ledger.rs` | 462 → 474 | 担当 `Restriction` と 4 行 |
| `areka-runtime/src/frame.rs` | 623 → 624 | モジュールの宣言 |
| `areka-session/src/seat_closing.rs` | 591 → 654 | `request_close` の判定と中身の切り出し、`request_close_all` の分け方、`close_hidden` に終わり方の引数 |
| `areka-interface/src/swap_board/board.rs`・`areka-session/src/ghost_swap/director.rs` | 613・256 → 640・279 | 待たせる旗と `turn_due` の選び方・旗の写しと記録 |
| `tool-bindings/src/areka-session.txt`・`areka-session/src/bindings.rs` | 105 → 106・生成物 | `leave_reachable` が使う `IsWindowVisible` |
| `areka-session/src/ghost_session.rs`・`lib.rs` | 763・181 → 768・182 | 起動した実行系の置き場を `RuntimeWiring` へ据える。宣言 |
| `areka-session/src/other_ghost_failure.rs`・`other_ghost_raise.rs` | 56・299 → 60・300 | `FailureReason::Restricted` と、名前に本体側名を使う腕 |
| `areka-input/src/user_break.rs` | 459 → 480 | 話している間の中断を、モードの間も断る（窓と箱の 2 つの入口） |
| `areka/src/menu/mod.rs` | 588 → 609 | `Frame::LeaveRestriction` と宣言、`register_optional`、`leave_restriction_frame::register` を呼ぶ 1 行、「終了」の `enabled` |
| `areka/src/menu/layout.rs`・`captions.rs`・`icons.rs` | 56・361・77 → 57・366・78 | 並び・項目名・絵の 1 行ずつ |
| `areka/src/menu/ghost_frame.rs`・`update_frame.rs`・`install_frame.rs`・`close_all_frame.rs` | 102・38・37・29 → 各 +4〜6 | `enabled` と、動作の先頭の判定 |
| `areka/src/file_drop.rs` | 357 → 361 | 席を引いた直後の判定 |
| `areka/src/menu/trigger.rs` | 746 → 752 | `ask` が、モードの間にアイコンを使えなければ表示可否を問い合わせない |
| `areka-session/src/ghost_session_runtime.rs` | 218 → 226 | SHIORI だけの読み直しで、古い実行系を降ろした後・`boot_runtime` の前に `restart_stage_facts` を呼ぶ（後に呼ぶと、新しい kanade の最初のトークまで見送ってしまう）。`boot_runtime` の後に、新しい置き場を据える |
| `areka-runtime/src/spine.rs` | 362 → 363 | 偽の SHIORI が、台本に無い `OnSurfaceRestore` へ `OnBalloonTimeout` と同じに 204 で答える |
| `areka/src/runtime_tests/spine_conformance_judge.rs` | — | 照合の例外の説明に `OnSurfaceRestore` を足す |
| `areka/src/runtime_tests/` の 3 本（`frame/status_report_tests.rs`・`frame_visibility_integration_tests.rs`・`frame_balloon_timeout_notice_e2e_tests.rs`） | — | ほかの知らせで失敗にする `match` に、`KanadeMsg::Stage` を読み捨てる腕を足す。主張は変えない |
| 項目や担当の数を固定するテスト（`menu/layout_tests.rs`・`captions_tests.rs`・`mod_registry_tests.rs`・`consumer_ledger_test_support.rs`・`script_restriction_tests.rs`・`runtime_tests/consumer_ledger_agreement_tests.rs`・`status_derive_tests.rs`・`session_tests/ghost_session_restart_tests.rs` の 2 か所・`session_tests/ghost_session_switch_tests.rs`） | — | 枠 1 つ・担当 1 つ・欄の分を足す。今の行の期待値は変えない |
| 網羅台帳・`briefing.md`・`report/`・`doc/compat-architecture.md` §8・`doc/ssp-mcp/get-status-diff-areka.md` | — | 「文書」の節 |

`actor.rs` には、ほかの設計も行を足す（`ondestroy-on-exit` 2・`currentghost-property-others` 2・`timer-raise-directives` 5・`makoto-dll-host` 数行・`sakura-time-critical` 1）。この spec が先に写しを外へ移すので、全部を足しても 990 行台前半に収まる。`sakura-time-critical` の 1 行は `actor_sync.rs` に書ける。

## System Flows

### 送るまで

```mermaid
sequenceDiagram
    participant UI as stage facts phase
    participant K as kanade
    participant S as SHIORI
    K->>K: StartTalk N, new watch N
    UI->>K: N Showing
    UI->>K: N Showing, ended at t1
    K->>K: TalkDone N
    UI->>K: N Gone at t2, ended at t1
    loop every second
        K->>S: GET OnSecondChange
        S-->>K: 204
        K->>K: judge with start max of t1 and t2
    end
    K->>S: GET OnSurfaceRestore
    S-->>K: script
    K->>K: StartTalk R, no watch because restore reply
```

### 帳簿の状態

```mermaid
stateDiagram-v2
    [*] --> NoWatch
    NoWatch --> Playing: start talk
    Playing --> Playing: next talk replaces
    Playing --> Over: no current talk
    Over --> Waiting: facts say Gone and ended
    Waiting --> Over: balloon shown again
    Waiting --> NoWatch: sent
    Waiting --> Playing: next talk, log cancelled
    Waiting --> NoWatch: close change reload, log cancelled
    Over --> NoWatch: 15 seconds without balloon, log
    Waiting --> NoWatch: 15 seconds in restricted mode, log
    Over --> Playing: next talk
    Playing --> NoWatch: close or change
```

`Waiting` は状態として覚えない。毎回、最後に届いた `StageFacts` から求める。このため、`TalkDone` と画面の知らせがどの順で届いても同じ答えになる。

### 知らせの順と答え

`D`＝`TalkDone(N)`、`出`＝「N・出ている」、`終`＝「N の終わりの時刻」、`消`＝「N・消えた」、`次`＝次のトークの開始。

| 届く順 | 答え |
| --- | --- |
| 出 → 終 → D → 消（時間切れ） | 消えた時刻から数える（1.2） |
| 出 → 消 → 終 → D（台本が途中で消した） | 終わりの時刻から数える（1.4） |
| 出 → 消 → D → 終、出 → 消 → 終 → D（利用者が途中で閉じた） | 止まった時刻から数える（1.3）。閉じた操作との差は、中断が台本のスレッドに届くまでの分だけ |
| D → 出 → 終 → 消（一瞬で終わる台本） | 1 行目と同じ。`D` の時点では何も決めない |
| D だけ・N の知らせが来ない（合図の無い台本・交代モードで捨てられた台本） | 送らない（2.2） |
| D → 「N・出していない」→ 前のバルーンはこのフレームで消える | 送らない（2.2） |
| D → 「前の M・消えた」（`\e` だけの台本の後） | 帳簿は N、事実は M なので送らない（2.2） |
| … → 消 → 次 | 取り消す（2.1） |
| 次 → 消（前のトークの遅れた知らせ） | 帳簿は次のトークなので、効かない |
| 時間切れの知らせ → `OnBalloonTimeout` の返事のトーク → 消 | 同上。返事のトークが始まった時点で `next_talk_started` を 1 回記録する |

### 往復の間に起きること

- `OnSecondChange` の往復の間に届いたクリックは、受信箱で待つ。同じ `Tick` で `OnSurfaceRestore` を送ると決めれば、先に送る。返った台本のトークが始まり、その後でクリックの返事が、今の決まりどおりそのトークを置き換える。クリックの後に `OnSurfaceRestore` の返事が割り込むことは無い。
- `OnSecondChange` が台本を返したら、そのトークが待ちを取り消す。`OnSurfaceRestore` は送らない。
- `OnSurfaceRestore` を送った時点で帳簿は空になる。204・エラー応答・往復の失敗のどれでも送り直さない（4.2）。

### 制限モードの出入り

2 つのモードは別々に出入りし、4 つの状態（どちらも無し・パッシブ・インダクション・両方）のどれにもなる。

| 場面 | 結果 |
| --- | --- |
| 入る台本が、タグの前で置き換わった・中断された・交代モードで捨てられた | 入らない。受け口に合図が届かないため |
| 入る台本に文字が無い（`\![enter,passivemode]\e`） | 入る。文字の有無は見ない |
| 入る台本が交代モードの門で待たされた | 放されて、再生がタグに来た時点で入る |
| 表示中のゴーストが入った（交代モード） | 待ち行列による切り替えは待つ。名指しの切り替えと、「交代モード」を切ることはできる（下の「交代モード」） |
| 入ったゴーストが、名指しの切り替えか、別の席からの「交代モード」の入りで隠れた | モードは続く。自分の雑談では戻れない。戻るのは、名指しで選ばれたとき・post か MCP から頼んだ台本が順番を得たとき・表示中の席が空いたとき・交代モードを切ったときである。通知領域のアイコンから強制解除すれば、雑談が戻り、ふつうの順番で画面に出る |
| 抜ける台本が、タグの前で中断・置き換えになった | 抜けない。話している間はモードが利用者の中断を断るので、置き換えと、交代モードで隠すための中断のときだけ起きる。強制解除で抜けられる |
| 台本が入ったまま終わった | 続く。次の `Tick` は NOTIFY になる。置き場は `TalkDone` より先に書かれるので、間に GET は出ない |
| `OnSecondChange` の GET の返事が、入る台本だった | その返事は再生する（入る前に送った要求である）。入った後の刻みから NOTIFY になる |
| 強制解除と、台本の `enter` がほぼ同時 | 錠を取った順に効き、後の方が勝つ。解除の後に台本が `enter` へ来れば、また入る。台本を止めない（11.2）ための結果で、もう一度解除できる |
| 終了の手順に入った後の `enter` | 状態は変わるが、受け付けた終了は最後まで進む（10.6） |
| 実行系を降ろした後に届いた `enter` | 効かない。`end()` の後の書き込みは捨てる |

## Requirements Traceability

| 要件 | 実現する所 |
| --- | --- |
| 1.1 | `after_idle_second`・`judge`（`RESTORE_WAIT`・`DUE_SLACK`） |
| 1.2, 1.3, 1.4 | `BalloonTalk::silent_since`・`track` |
| 1.5 | `wait_start` の `Showing` の行 |
| 1.6 | 送ると帳簿を空にする |
| 1.7 | `settle` が出口で `Action::StartTalk` を全部拾う |
| 2.1 | `settle` の「再生の開始」の行 |
| 2.2 | `track` の `NotShown`・`judge` の `no_balloon` の行 |
| 2.3 | `settle` の `restore_reply` の行 |
| 2.4 | `halt_reason`。シェルとバルーンの切り替えは当たらない。Reference は最後に届いた `StageFacts` から作る |
| 2.5 | 足すコードなし。`Tick` は画面の操作で止まらない |
| 2.6, 2.7 | `StageFacts::hidden`・`swap_board::is_hidden`・`judge` の「窓が隠れている」の行 |
| 2.8 | `judge` の「制限モード」の行・`discard_in_mode`・`RestrictionState::restore_withheld_at` |
| 3.1, 3.2, 3.3 | `StageFacts::surfaces`・`references` |
| 4.1 | `steady.rs` の今の応答の腕。`value_replaces_active_talk` に足さない |
| 4.2 | 送ると帳簿を空にする。エラー応答は殻が 204 に写す（`actor.rs` の `round_trip_folding`） |
| 4.3, 4.4, 4.5 | 「記録」の表 |
| 5.1, 5.2, 5.3, 5.4 | 「測る値と、外れたら直す所」・最初のタスク |
| 6.1, 6.2, 6.3 | Testing Strategy |
| 6.4, 6.5 | 「文書」 |
| 7.1, 7.2 | `RestrictionCueSink`・`RestrictionCell::enter`・`leave` |
| 7.3 | 置き場はトークにも交代モードにも属さない。足すコードなし |
| 7.4 | 置き場を実行系ごとに作る・`GhostRuntime::shutdown` の `end()`・`attach_restriction`。シェルとバルーンの切り替えは実行系を替えない |
| 7.5, 7.6 | `enter`・`leave` は変わったときだけ真を返す。`RestrictionState::mode` がパッシブを先に答える |
| 7.7 | 置き場は `KanadeConfig` ごと。画面の側は席の `RuntimeWiring` から引く |
| 7.8 | 台本・MCP・post の道に判定を置かない。`script_restriction.rs` に行を足さない |
| 8.1, 8.2 | `ExecutionSnapshot::talk_playable` |
| 8.3, 8.7 | `ExecutionSnapshot::passive`・`induction`、`ExecutionStatus::derive` |
| 8.4, 8.5 | `schedule/restriction.rs` の `withholds_drag`。ドラッグの 2 語だけを見て、ほかは足すコードなし |
| 8.6 | `other_ghost_refusal`・`OtherGhostOutcome::Restricted`・`FailureReason::Restricted` |
| 8.8 | 判定を置かない。足すコードなし |
| 9.1, 9.2 | `user_break.rs` の「話している間」の条件 |
| 9.3, 9.4 | `fire_choice_timeout_if_due` の判定・`VisibilityObservations::timeouts_held` |
| 9.5 | `recount_choice` と、バルーンの抑止が解けたときの数え直し |
| 9.6 | `holds_timeouts` はパッシブだけで真 |
| 10.1, 10.2 | 4 つの枠と「終了」の `enabled`・同じ項目の動作の先頭の `refuse` |
| 10.3, 10.4 | `on_ghost_files_dropped` と `request_close` の判定 |
| 10.5 | `request_close_all` の席の分け方 |
| 10.6, 10.7 | 判定は頼みの入口だけに置く・`refuse` の記録 |
| 10.8 | `Board::hold_queue_switch`・`turn_due`・`director::advance` |
| 10.9 | `request_close_all` の「残す」の条件と `restriction::leave_reachable` |
| 11.1, 11.2, 11.3 | `Frame::LeaveRestriction`・`force_leave`・`leavepassivebutton.caption` |
| 11.4, 11.5, 11.6 | 判定を通らない道。足すコードなし。`restriction_escape_tests.rs` で固定する |
| 11.7 | `trigger.rs` の `ask` |
| 12.1 | `RestrictionCell` の記録 |
| 12.2, 12.3 | Testing Strategy の「モードの外が変わらないこと」・「抜け出す道」 |
| 12.4 | `CANONICAL_ROWS` の 4 行 |
| 12.5, 12.6 | 「実機」・「文書」 |

## Components and Interfaces

| Component | 層 | 役割 | 要件 | 主な依存 | Contracts |
| --- | --- | --- | --- | --- | --- |
| `StageFacts` | kanade の型 | 画面の事実 1 件 | 1.2–1.5, 2.2, 2.6, 3.1–3.3 | `TalkId`・`TimePoint`（P0） | Event |
| `surface_restore` | kanade の運行表 | 帳簿・判断・送出・記録 | 1.1–1.7, 2.1–2.8, 3.1–3.3, 4.2–4.5 | `StageFacts`・`step` の出口（P0） | Service, State |
| `frame::stage_facts` | 画面の側 | 事実を作って送る | 1.2–1.5, 2.2, 2.6, 2.7, 3.1–3.3 | `BalloonVisibilityState`・`TextLayerRuntime`・`EmoPresenter`（P0） | Event, State |
| 読み口 3 つ | 文字の層・可視性・`areka-interface` の `SwapBoard`（既存） | 全消しの時刻・今のトーク・隠れているか | 2.2, 2.6 | — | Service |
| `RestrictionCell`・`RestrictionState` | kanade の型 | モードの置き場と問いの関数 | 2.8, 7.1–7.7, 12.1 | `TimePoint`（P0） | State |
| `RestrictionCueSink` | 台本のスレッド | 4 つの綴りを置き場へ書く | 7.1, 7.2, 7.5, 12.4 | `RestrictionCell`（P0） | Event |
| `schedule::restriction`・`talk_playable` | kanade の運行表 | イベントの抑え・断り・期限の数え直し | 8.1–8.7, 9.3, 9.5, 9.6 | `State::restriction`（P0） | Service |
| `RuntimeWiring::restriction`・抑止 | 画面の側 | 席の今のモードを答える。バルーンの時間切れと中断を止める | 9.1, 9.2, 9.4–9.6 | `RestrictionCell`（P0） | State |
| `session::restriction`・`seat_closing` | 席の操作 | 操作を断るか決めて記録する。残す席を分ける。強制解除 | 10.1–10.7, 10.9, 11.2 | `RuntimeWiring`・`TooltipAvailability`・`seat_windows`（P0） | Service |
| `ghost_swap` の `Board`・`director` | 交代モード | 表示中の席がモードの間、列の切り替えを待たせる | 10.8 | `RuntimeWiring`（P0） | State |
| `LeaveRestriction` の枠・`trigger.rs` | メニュー | 強制解除の項目。アイコンを使えないときの表示可否 | 11.1–11.3, 11.7 | `session::restriction`（P0） | Service |

### kanade

#### StageFacts

```rust
/// 画面の側から届く、今の舞台の事実（増分でなく今の状態）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StageFacts {
    /// 最後に画面へ触れたトークと、そのバルーン。まだ無ければ None。
    pub talk: Option<BalloonTalk>,
    /// スコープ 0 と 1 の今のサーフェス。隠れている・まだ出ていない・スコープが無いは None。
    pub surfaces: [Option<u32>; 2],
    /// 交代モードで、ゴーストの窓が隠れているか。
    pub hidden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalloonTalk {
    pub talk_id: TalkId,
    pub balloon: BalloonStage,
    /// トークが止まった時刻。続いている間は None。
    pub ended_at: Option<TimePoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalloonStage {
    /// このトークは、まだバルーンを出していない。
    NotShown,
    Showing,
    /// 出した後で、1 つも出ていない状態になった。
    Gone { at: TimePoint },
}

impl BalloonTalk {
    /// トークが終わっていて、出したバルーンが全部消えた時刻。
    pub fn silent_since(&self) -> Option<TimePoint>;
}
```

- `silent_since` は、`Gone { at }` で `ended_at` があるときだけ、2 つの遅い方を返す。
- 送り手は画面の側の 1 か所だけ。欄のどれかが変わったフレームで 1 件送る。順は受信箱の順で、`BalloonTimeout` と `ExecutionState` との前後には頼らない。
- 時刻の軸は `Tick` と同じ `dola::now` である。

#### surface_restore

| Field | Detail |
| --- | --- |
| Intent | 送るかどうかを決め、送り、理由を残す |
| Requirements | 1.1–1.7, 2.1–2.8, 3.1–3.3, 4.2–4.5 |

```rust
const RESTORE_WAIT: TimeSpan = TimeSpan::from_millis(15_000);
const DUE_SLACK: TimeSpan = TimeSpan::from_millis(100);

/// State::restore。ゴーストごとに新品。
#[derive(Default)]
pub(crate) struct RestoreLedger {
    facts: StageFacts,
    watch: Option<Watch>,
    /// 直前の答えが no_balloon だったか（続く分の記録を debug! に下げる）。
    last_no_balloon: bool,
}

struct Watch {
    talk_id: TalkId,
    /// 再生中のトークが無い状態で step を出たか。
    over: bool,
    /// 終わった後の最初の Tick の時刻。
    idle_from: Option<TimePoint>,
}

enum Verdict {
    /// まだ決まらない（出ている・待っている・窓が隠れている）。
    Pending,
    /// バルーンを出さなかったと決めた。
    NoBalloon,
    Due { start: TimePoint },
    /// 15 秒たった時点で、制限モードに居た。
    Restricted(RestrictionMode),
}

pub(super) fn on_stage(state: State, facts: StageFacts) -> (State, Vec<Action>);
pub(super) fn settle(state: &mut State, actions: &[Action]);
pub(super) fn after_idle_second(state: State, origin: &'static str) -> (State, Vec<Action>);
fn wait_start(watch: &Watch, facts: &StageFacts) -> Option<TimePoint>;
/// 制限モードの間の Tick。送らずに待ちを終えるだけで、GET は返さない。
pub(super) fn discard_in_mode(state: &mut State);
fn judge(
    watch: &Watch,
    facts: &StageFacts,
    restriction: &RestrictionState,
    now: TimePoint,
) -> Verdict;
fn halt_reason(state: &State, actions: &[Action]) -> Option<&'static str>;
fn references(facts: &StageFacts) -> Vec<String>;
```

- **`on_stage`**: 事実を写すだけで、行動を返さない。どの相でも受ける。
- **`wait_start`**: 事実のトークが帳簿と同じなら `BalloonTalk::silent_since` の答え。違えば `None`。
- **`references`**: スコープ 0 と 1 の番号を 10 進で並べる。`None` は `-1`。GET は `EventId::Static("OnSurfaceRestore")` で、このファイルの中で組み立てる。

**`settle`**（`step` の出口で 1 回・上から順に全部見る）

| 順 | 条件 | すること |
| --- | --- | --- |
| 1 | 帳簿があり、再生中のトークが無い | `over` を立てる |
| 2 | 帳簿があり、`halt_reason` が理由を返す | 記録して（下の「閉じるときの記録」）帳簿を空にする |
| 3 | 一括に `Action::StartTalk` がある | 前の帳簿があれば `next_talk_started` で閉じ、新しいトークの帳簿を作る |
| 4 | 3 のトークが `ActiveTalk.origin == "OnSurfaceRestore"` | `restore_reply` を記録し、帳簿を作らない |

- 閉じるときの記録: `over` でなければ（再生中に置き換えられた）書かない。`over` で、事実のトークが帳簿と違うか `NotShown` なら `no_balloon` を書く。それ以外は渡された理由を書く。`Showing` のままでも `ended_at` が無くても書くのは、`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` の返事が次のトークを始める時点では、「消えた」の知らせがまだ受信箱に在るためである（時間切れの知らせは `StageFacts` より先に送られ、kanade は返事の再生の開始まで続けて処理する）。読みかけのバルーンが出ている間に次のトークが始まったときも同じ理由が残るが、そのトークの分を送らないと決めたことに変わりはない。
- 台本が名前を書いた `\![raise,OnSurfaceRestore]`・MCP の `raise_event`・ほかのゴーストからのイベントは、`origin` が別の固定の語になる（`actor.rs:544-560`）ので 4 に当たらない（2.3）。
- 翻訳を待つ間は `StartTalk` が一括に無い。翻訳の結果は同じメッセージの処理の中で戻るので、間に `Tick` は入らない。

**`halt_reason`**（上から最初に当たったもの）

| 条件 | 理由 |
| --- | --- |
| 切り替えの相で、再生中のトークが帳簿のトークと同じ（送り出しの台詞そのもの） | なし（帳簿を残す） |
| `pending_close` がある、または相が `ClosePending`・`CloseTalkWait` | `close_started` |
| `pending_change` か `State::change` がある、または切り替えの 4 つの相 | `change_started` |
| 相が `Unloading`・`Stopped` | `unloading` |
| 一括に `OnDestroy` の NOTIFY がある（SHIORI だけの読み直しの始まり） | `reload_started` |

- 起動の相は当たらない。起動の挨拶の帳簿は残る（1.7）。
- ゴーストの読み直しは切り替えとして始まるので、`change_started` になる。
- `pending_close`・`pending_change` は、今の台詞の終わりを待つ終了と切り替えである。控えた時点で帳簿を空にするので、台詞が終わっても送らない（2.4）。
- シェルとバルーンだけの切り替えは、どの行にも当たらない。待ちは続く。
- **切り替えを利用者が中止した後**: 前のトークの待ちは、切り替えが始まった時点で消えている。送り出しの台詞は画面に出たトークなので、帳簿を残し、定常へ戻った後はふつうのトークとして扱う。利用者がバルーンを閉じて止めたのだから、その 15 秒後に送る（1.3）。中止した後に別れの表情のまま残らない。

**`after_idle_second`**（定常で話していないときに 204 が返った腕）

1. `origin` が `OnSecondChange` でない、`last_now` か帳簿が無い → 何もしない。
2. `idle_from` が空なら `last_now` を入れる。
3. `judge` の答えで分ける。`Pending` は何もしない。`NoBalloon` と `Restricted` は記録して帳簿を空にする。`Due` は、帳簿を空にし、送った記録を残し、GET を 1 本返す。

**`discard_in_mode`**（2.8）: 制限モードの間は `OnSecondChange` が NOTIFY になり、204 の腕を通らない。そこで、`on_tick` が `OnSecondChange` を組む直前に、毎秒これを呼ぶ。

1. 制限モードに居ない、帳簿が無い、`over` でない → 何もしない。
2. `idle_from` が空なら `last_now` を入れ、`judge` を呼ぶ。`Restricted` と `NoBalloon` は記録して帳簿を空にする。`Pending` は残す。モードに居る間、`Due` にはならない。

15 秒たつ前に抜ければ帳簿は残っているので、残りを待って 204 の腕から送る。15 秒たった後、次の `Tick` までの 1 秒の間に抜けた場合は、`judge` が抜けた時刻を見て `Restricted` と答える。どちらの場合も、抜けた後に送り直さない。

**`judge`**（上から最初に当たったもの。`now` は `last_now`）

| 条件 | 答え |
| --- | --- |
| 事実のトークが帳簿と違う、または `NotShown` で、`now` が `idle_from + RESTORE_WAIT` 以後 | `NoBalloon` |
| 同上で、まだ 15 秒たっていない | `Pending` |
| `Showing`、または `ended_at` が無い | `Pending` |
| `now + DUE_SLACK` が `start + RESTORE_WAIT` より前 | `Pending` |
| `start + RESTORE_WAIT` の時点か、その後に制限モードに居た（`restore_withheld_at` が答える） | `Restricted` |
| 窓が隠れている | `Pending`（帳簿を残し、また出た後の最初の秒で送る） |
| 上のどれでもない | `Due` |

「制限モード」の行を「隠れている」より上に置く。交代モードで隠れている間に、モードの中で 15 秒たったら、窓が出た後にも送らない。

**時刻の誤差**: `Tick` は秒の境目を過ぎてから届く。揺れを足すと、境目で比べるだけでは遅れが 1 秒を少し超える。`DUE_SLACK` を引くので、揺れと往復を除いた遅れは 0.9 秒までになり、合わせて 0.1 秒まで 1.1 を守れる。代わりに、最大 0.1 秒早く送りうる。kanade が長く止まって `Tick` が飛んだときは、この上限を守れない。

**待ちの間にバルーンがまた出たとき**: 事実が `Showing` に戻り、待ちも消える。次に消えた時刻から数え直す。シェルの差し替えなどでバルーンが一瞬だけ消えて見えても、出ているバルーンの上で送ることは無い（1.5）。

**記録**（`target: "kanade"`・`info!`）

| `event` | 欄 | 出す時 |
| --- | --- | --- |
| `surface_restore_sent` | `talk_id`・`reference0`・`reference1`・`waited` | 送るとき 1 回（4.3） |
| `surface_restore_not_sent` | `talk_id`・`reason`・`phase` | 1 本のトークにつき高々 1 回（4.4）。`no_balloon` が続くときは、2 本目からを `debug!` で書く |

`reason` は `next_talk_started`・`close_started`・`change_started`・`unloading`・`reload_started`・`no_balloon`・`restore_reply`・`passivemode`・`inductionmode` の 9 つ。`no_balloon` は、トークの終わりの時点では決められない（一瞬で終わる台本では、文字が出る前に `TalkDone` が届く）ので、次のトークが始まったときか、15 秒たったときの早い方で書く。待っている間は何も書かない（4.5）。毎秒台本を返すゴーストでは `no_balloon` が毎秒 1 回起きるので、直前の答えも `no_balloon` だったときは `debug!` に下げる（`RestoreLedger::last_no_balloon` で覚え、ほかの答えが出たら下ろす）。

### 画面の側

#### frame::stage_facts

| Field | Detail |
| --- | --- |
| Intent | そのフレームの最後の姿から `StageFacts` を作り、前と違えば送る |
| Requirements | 1.2–1.5, 2.2, 2.6, 2.7, 3.1–3.3 |

```rust
#[derive(Default)]
pub struct StageFactsLedger {
    talk: Option<TrackedTalk>,
    last_sent: Option<StageFacts>,
    /// これ以前に始まったトークは、新しい kanade へ持ち越さない。
    skip_until: Option<TimePoint>,
}

struct TrackedTalk {
    started_at: TimePoint,
    owned: bool,
    fact: BalloonTalk,
}

fn track(
    prev: Option<TrackedTalk>,
    view: Option<TalkView>,
    head_at: Option<TimePoint>,
    showing: bool,
    now: TimePoint,
) -> Option<TrackedTalk>;
```

**`track`**

| 順 | 条件 | すること |
| --- | --- | --- |
| 1 | `view` が無い（まだ何も再生していない・番号が無い） | `None` |
| 2 | 始まりの時刻か番号が前と違う | `NotShown`・`owned = false` から始める |
| 3 | `view.appended`、または `head_at >= view.started_at` | `owned` を立てる（1 度立てたら下ろさない） |
| 4 | `owned` で `showing` | `Showing` |
| 5 | 前が `Showing` で、`showing` でない | `Gone { at: now }` |
| 6 | それ以外 | 前のまま |
| 7 | いつも | `ended_at` に `view.ended_at` を写す |

- `showing` は、見えているバルーンの組が空でないこと。組は `report_balloons` が作った物をそのまま使うので、シェルの中の箱・`\b[-1]`・時間切れ・利用者の中断・交代モードの畳みが、今と同じに反映される。
- 番号だけでなく始まりの時刻でも見分けるのは、SHIORI だけの読み直しの後に番号が 1 から振り直されるためである。
- `hidden` は `areka_interface::swap_board::is_hidden(world, 席)`、`surfaces` は `current_surface_id(shell_target(0・1))` から取る（`ShownSurfaces` が在るときは「ほかの spec との順」）。
- 呼ぶ所は `report_scopes` の最後、文字の層を借りている間である。借りられないフレーム・`FrameTime` の無い World では作らず、次のフレームへ回す。
- 置き場にゴーストが無いフレームは、`last_sent` を変えずに見送る。受け手が消えていたら `error!(stage_facts_send_failed)` を 1 回出し、`last_sent` を進める。送れたら `debug!(stage_facts_reported)`。
- 交代の瞬間は、窓を隠してからフレームの終わりまで、kanade はまだ隠れたと知らない。この間に送っても、返った台本は交代モードの門が待たせるので、隠れた窓は動かない。

**SHIORI だけの読み直し**: `RuntimeWiring` は残り、kanade だけが新しくなる。`restart_stage_facts` は `last_sent` と `talk` を空にし、古い kanade と台本のスレッドを降ろした後の `dola::now()` を `skip_until` に入れる。古いトークの始まりの知らせが受信端に残っていても、必ずこの時刻より前になる。`skip_until` 以前に始まったトークは `view` が無いのと同じに扱う。新しい kanade は次のフレームでサーフェスと隠れているかを受け取り、前の kanade のトークを自分のトークと取り違えない。ゴーストの切り替えでは `RuntimeWiring` ごと新しくなる。

#### 読み口

```rust
// areka-emo-text: TextLayerRuntime
/// 最後に当てた全消しの合図の発火時刻（1 度も無ければ None）。
pub fn last_clear_all_at(&self) -> Option<TimePoint>;

// areka-runtime: BalloonVisibilityState
pub(crate) struct TalkView {
    pub talk_id: TalkId,
    pub started_at: TimePoint,
    pub appended: bool,
    pub ended_at: Option<TimePoint>,
}
pub(crate) fn talk_view(&self) -> Option<TalkView>;

// areka-interface: swap_board（今ある関数をそのまま使う）
/// 交代モードで、席の窓を隠しているか。門の無い席は偽。
pub fn is_hidden(world: &World, seat: GhostSeatId) -> bool;
```

全消しの時刻は `apply_cue` の `CueCommand::ClearAll` の腕で入れる。空回しの写しと等値を比べる `TextLayerState` には置かない。

### 制限モード: 型と置き場（`areka-kanade/src/restriction.rs`）

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestrictionMode { Passive, Induction }
impl RestrictionMode {
    /// "passivemode"・"inductionmode"（綴りの第 1 引数・失敗の理由・記録で同じ語を使う）。
    pub fn word(self) -> &'static str;
}

/// ある時点のモードの写し（既定は、どちらにも入っていない）。欄は非公開。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RestrictionState { passive: Span, induction: Span }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Span { active: bool, left_at: Option<TimePoint> }

/// 実行系ごとの置き場（複製は同じ中身を指す）。
#[derive(Debug, Clone, Default)]
pub struct RestrictionCell(Arc<Mutex<Inner>>);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestrictionCause { Script(TalkId), Forced, GhostEnd }

impl RestrictionCell {
    pub fn get(&self) -> RestrictionState;
    /// 変わったら真。入っているモードへの enter と、入っていないモードの leave は何もしない。
    pub fn enter(&self, mode: RestrictionMode, talk: TalkId) -> bool;
    pub fn leave(&self, mode: RestrictionMode, at: TimePoint, talk: TalkId) -> bool;
    /// 2 つとも抜ける（強制解除）。
    pub fn leave_all(&self, at: TimePoint) -> bool;
    /// 実行系の終わり。2 つとも抜け、以後の書き込みを捨てる。
    pub fn end(&self, at: TimePoint);
}
```

**問いの関数**（`RestrictionState` のメソッド）。読む側はこれだけを使う。

| 関数 | 真か値になる条件 | 使う所 |
| --- | --- | --- |
| `mode() -> Option<RestrictionMode>` | どちらかに居る。両方ならパッシブ（7.6） | 断った記録・強制解除の項目を出すか |
| `is_in(mode) -> bool` | そのモードに居る | `Status` の 2 つの欄だけ |
| `limits_operation() -> Option<RestrictionMode>` | どちらかに居る | 切り替え・更新・インストール・ドロップ |
| `refuses_exit() -> bool` | パッシブに居る | 終了・すべて終了 |
| `holds_rotation() -> Option<RestrictionMode>` | どちらかに居る | 交代モードの列の切り替え |
| `refuses_break() -> Option<RestrictionMode>` | どちらかに居る | 利用者の中断 |
| `holds_timeouts() -> bool` | パッシブに居る | 選択肢・バルーン |
| `timeouts_released_at() -> Option<TimePoint>` | パッシブに居らず、抜けたことがある | 選択肢の期限の数え直し |
| `withholds_drag() -> Option<RestrictionMode>` | どちらかに居る【仮 M10】 | ドラッグの 2 つのイベント |
| `other_ghost_refusal() -> Option<RestrictionMode>` | `mode` と同じ | ほかのゴーストのイベント |
| `restore_withheld_at(due) -> Option<RestrictionMode>` | どちらかに居るか、`due` 以後に抜けた【仮 M10】 | `OnSurfaceRestore` |

- 時刻は、台本では合図の発火時刻、強制解除では席の `RuntimeWiring` の時計、終わりでは `dola::now()`。どれも `Tick` と同じ軸である。
- **記録**（12.1）: 変わったときだけ、置き場が `info!` で 1 行出す。`restriction_entered`（`mode`・`talk_id`）と `restriction_left`（`mode`・`cause`＝`script`・`forced`・`ghost_end`・`talk_id`）。両方に居て一度に抜けるときは、モードごとに 1 行になる。

**誰がいつ読み書きするか**: 書くのは、台本のスレッド（タグの合図の発火）・強制解除・`GhostRuntime::shutdown`（dispatcher の join の後。台本のスレッドはもう居ない）の 3 つである。kanade の殻は、メッセージを 1 件処理する前に `actor_sync::sync_external` で、通信中の数の次に `state.restriction = config.restriction.get();` と写す。`get_status` もこの後で答える（8.7）。画面の側は、使うたびに席の `RuntimeWiring` から引く。

**寿命**（7.3・7.4）

| 場面 | 置き場 |
| --- | --- |
| トークの終わり・置き換え・交代モードで隠れる | そのまま |
| シェルとバルーンの切り替え・読み直し | そのまま（実行系を替えない） |
| ゴーストの終了・切り替え・ゴーストの読み直し・既定のゴーストへの戻し | 実行系も `RuntimeWiring` も新しくなる。前の置き場は `end()` で終わる |
| SHIORI だけの読み直し | `RuntimeWiring` は残る。`rebuild_runtime_in_place` が、`boot_runtime` の後に `attach_restriction(runtime.restriction().clone())` で差し替える。それまでは終わった置き場を指すので、「入っていない」と答える |

### 制限モード: 受け口（`areka-ghost/src/restriction_sink.rs`）

`RestrictionCueSink::new(cell: RestrictionCell)` で作る。持つのは置き場と、`begin_talk` で受けたトークの番号だけである。

- 名前（`enter`・`leave`）と第 1 引数（`passivemode`・`inductionmode`）の 4 つの組だけを拾い、ほかは `debug!` で読み飛ばす。`Clone` は持たず、`clone_box` は番号の無い新品を返す（先例 `ScriptRaiseCueSink`）。番号を受ける前に届いたら `warn!`（`restriction_no_talk`）を残し、何も書かない。
- 登録は `areka-ghost/src/runtime.rs:804` の `ScriptRaiseCueSink` の隣。`config.restriction.clone()` を、`spawn_kanade_translating` へ `config` を渡す前に取る。
- 出どころで分けない。外のツールから届いた台本も入れる（7.8）。
- 担当の表は `CommandConsumer::Restriction` を足し、`("enter"・"leave", "passivemode"・"inductionmode")` の 4 行を登記する。`check_script` はこの表を引くので、4 つの綴りを担当の無い命令として報告しなくなる（12.4）。根拠の注釈 `// ukadoc: …` は、綴りの定数に付ける。

### 制限モード: kanade の運行

```rust
// status.rs（ExecutionSnapshot に pub passive: bool・pub induction: bool を足す）
impl ExecutionSnapshot {
    /// 今、トークを始められるか（GET と NOTIFY の別・Reference3・分と時報の判定が読む唯一の値）。
    pub fn talk_playable(&self) -> bool; // !(talk_active || passive || induction)
}
// schedule/restriction.rs
pub(super) fn withholds_drag(state: &State, kind: MouseEventKind) -> bool;
pub(crate) fn other_ghost_refusal(state: &State, from: Option<&Arc<str>>) -> Option<OtherGhostOutcome>;
pub(super) fn recount_choice(state: &mut State, config: &KanadeConfig) -> Option<Action>;
```

- **`OnSecondChange`**（8.1）: `on_second_change` の `:523` を `snapshot.talk_playable()` に替える。モードの間は話していなくても NOTIFY・Reference3＝`0` になり、返事は捨てられる。`talk_active` は変えないので、`Status` に `talking` は載らない（8.3）。
- **`Status`**（8.3）: `snapshot_with_choice` と `snapshot_without_talk` の両方が 2 つの欄を写す。起動・切り替え・終了の握手で送る要求にも載る。並びは `canonical_index` が決めるので変えない。
- **ドラッグ**（8.4）: `on_mouse` の、終了と切り替えの保留の守りの次で見る。真なら状態を変えずに空の一括を返す。`debug!(mouse_restricted)` に、イベントの名前とモードを残す。溜めないので、抜けた後にも届かない。ほかの種類は素通りする（8.5）。
- **ほかのゴースト**（8.6）: 終了か切り替えの保留（`drop_reason`）があれば `None` で、理由は今の `notfound` のままになる。`from` が無い知らせ（`OnOtherGhostTalk`）も `None` で、今までどおり送る。それ以外で `state.restriction.other_ghost_refusal()` が在れば `OtherGhostOutcome::Restricted(mode)` を返す。
  - `on_event` は `drop_reason` の次にこれを見て、`info!(other_ghost_event_not_accepted, reason = モードの語)` を残し、何も送らない。
  - 殻の側は `input_of(event, &state)` の形にし、`step` の前に同じ関数の答えを `OtherGhostReply` に控える。`answer` は控えが在ればそれを返す。
  - `areka-session` は `FailureReason::Restricted(mode)` に写し、Reference0 に `passivemode` か `inductionmode`、Reference1 に受け手の本体側名を入れる。宛先が複数なら、当たる受け手の分だけがこの理由になる。
- **選択肢の時間切れ**（9.3・9.6）: `fire_choice_timeout_if_due` の先頭で `holds_timeouts()` なら `None` を返す。毎秒の `Tick` と `ChoiceTimeoutDue` の両方が、この関数を通る。
- **選択肢の数え直し**（9.5）: `step_with` の先頭で `recount_choice` を呼び、返った頼みを出口で一括の末尾に足す。先に数え直すので、抜けた直後の `Tick` が古い期限で時間切れにすることは無い。
  - 当たるのは、区切りに着いた（`reached`）待ち（`Waiting`）で、`timeouts_released_at` が在るときだけ。引き継いだばかりで期限を持たない帳簿には触らない。
  - `次 = choice_deadline(抜けた時刻, 帳簿の timeout_directive, 既定)`。今の期限より後なら置き換え、`Action::ArmChoiceWake(次)` を返す。「タイムアウトなし」は `None` になるので、抜けた後も時間切れにならない。
  - 待ちが始まる前に抜けていれば、今の期限の方が後なので何も変わらない。同じ計算を何度しても答えは変わらない。
  - モードの間に来た `ChoiceTimeoutDue` は捨ててよい。抜けた後の最初のメッセージ（遅くとも次の `Tick`）で頼み直す。待ち時間が 1 秒より短いと、最大 1 秒遅れる。
- **areka から送るほかの GET**（8.8）: `KanadeMsg::RaiseEvent` の道に判定を置かない。返った台本が場面の台詞を置き換えることもある（`events.rs:333`）。M16 で一緒に見て、§8 に書く。
- **`OnSurfaceRestore`**（2.8）: `on_tick` が、保留の終了を見た後・`OnSecondChange` を組む前に `surface_restore::discard_in_mode` を呼ぶ。`minute-hour-events` が `Steady` の腕を替えても、この位置は変わらない。

### 制限モード: 画面の側

`RuntimeWiring` に `attach_restriction(&mut self, RestrictionCell)`・`restriction(&self) -> RestrictionState`・`restriction_cell(&self) -> &RestrictionCell` を足す。起動では、`ghost_session.rs` の `boot_wired` が、`boot_runtime` の返した `GhostRuntime` と、`PreparedRuntime::finish` の返した `RuntimeWiring` の両方を持つので、`rewire_runtime_consumers` の前に据える。据える前の既定は、どこにもつながらない新品である。

**利用者の中断**（9.1・9.2）: `press_with_visibility` と `on_box_press` が、判断の純関数へ渡す「中断を禁じる区間か」を次に替える。純関数は変えない。

```text
no_user_break || (refuses_break() が在る && wiring.talking)
```

- `talking` はトークの最初の合図から終わりまで真で、選択肢の待ちの間も真である。話し終えると偽になるので、読み終えたバルーンは今までどおり閉じて `OnBalloonClose` が届く。
- 断った記録は、今の `balloon_break_rejected`・`box_break_rejected` の `reason` にモードの語を入れる。
- 席の `RuntimeWiring` は、`UserBreakWiring` を可変で借りる前に読む（`shown_talk_id` と同じ順）。

**バルーンの時間切れ**（9.4〜9.6）: `VisibilityObservations` に `timeouts_held: bool` を足し、相が `wiring.restriction().holds_timeouts()` を入れる。`decide_visible_timeout` の抑止を `suppression.any() || obs.timeouts_held` にする。

- 今のドラッグと滞在の抑止と同じに働く。計測は立ったまま満了だけを見送り、抑止が全部解けたフレームで、今の時刻＋このトークの待ち時間へ数え直す。「タイムアウトなし」のトークは計測を持たないので変わらない。
- `SuppressionKinds` には足さない（今のテストが全部の欄を書いている）。見送りの記録は、ほかの抑止が無いときだけ、新しい事象 `TimeoutHeldByMode` を 1 回出す。
- **1 フレームのうちに入って抜ける場合**: 数え直しは要らない。計測はトークが終わらないと立たず、台本の `enter` と `leave` が来るのはトークの再生中だけだからである。計測が立っている間にモードを抜けさせるのは強制解除と SHIORI だけの読み直しで、どちらも入った後のフレームが済んでいる。選択肢の待ちの間も同じで、台本は区切りで止まっている。
- 画面の更新は、仕事が無いと眠る。抑止の間は次の起床を預けないので、強制解除は書いた後に `TickWaker::new().wake()` を呼ぶ。
- 時間切れの知らせを送った直後にモードへ入ることは無い。入る台本は別のトークで、始まると前のバルーンの番号は古くなり、kanade が知らせを捨てる。

### 制限モード: 操作を断る（`areka-session/src/restriction.rs`）

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserOperation { ChangeGhost, Update, Install, FileDrop, Close, CloseAll }

/// 断るなら、そのモード（記録なし・メニューの灰色が使う）。
pub fn refused(world: &World, seat: GhostSeatId, op: UserOperation) -> Option<RestrictionMode>;
/// 断るなら記録して真（動作の先頭と、入口が使う）。
pub fn refuse(world: &World, seat: GhostSeatId, op: UserOperation) -> bool;
/// 「制限モード強制解除」。
pub fn force_leave(world: &mut World, seat: GhostSeatId);
/// 利用者が強制解除へ届く道が在るか（キャラクターの窓が見えているか、通知領域の土台が使える）。
pub fn leave_reachable(world: &World, seat: GhostSeatId) -> bool;
```

- `Close` と `CloseAll` は `refuses_exit()`、ほかの 4 つは `limits_operation()` で決める。
- 記録は `info!(restricted_operation_refused)` に `operation`・`mode`・`seat`・`ghost`（10.7）。灰色で出しただけでは記録しない。

| 操作 | 灰色にする所（10.1） | 実行を断る所（10.2） |
| --- | --- | --- |
| 「ゴースト」 | `ghost_frame_item` の見出しの `enabled` | 子の動作の先頭 |
| 「ネットワーク更新」・「インストール…」 | `update_item`・`install_item` の `enabled` に「かつ」で足す | 動作の先頭 |
| 「終了」 | `close_item` の `enabled` | `seat_closing::request_close` の先頭。Alt+F4（`on_ghost_os_close`）も同じ関数を通るので、10.4 もここで済む |
| 「すべて終了」 | `close_all_item` の `enabled` | `close_all_frame.rs` の動作の先頭。`request_close_all` の中には置かない（タスクバーからの要求が、先頭の席のモードで止まってしまう） |
| ファイルとフォルダのドロップ | — | `on_ghost_files_dropped` の、席を引いた直後。振り分けも、書庫の目次の読みもしない（10.3） |

通知領域のアイコンのメニューも同じ供給関数と動作を使うので、足すコードは無い。モードの前に「インストール…」でファイルを選ぶ画面を開いていたら、受け付けた頼みとして最後まで進む（10.6）。

**「すべて終了」とタスクバー**（10.5）: `request_close_all` は、重なりの確かめの後、全員の終了の印（`SeatClosing::all`）を立てる**前**に、止まりかけでない席を「残す」と「終える」に分ける。「残す」は、`refuses_exit()` が真で、`restriction::leave_reachable(world, 席)` も真の席である。

`leave_reachable` は、利用者が強制解除へ届く道が在るかを、`areka-session` の中で答える。その席のキャラクターの窓が 1 枚でも見えているか、通知領域の土台が使えるなら真。土台が使えるかは、`areka-interface` の状態 `TooltipAvailability` が `Ready` かで見る（資源が無ければ使えない）。この値は、通知領域のアイコンとツールチップが共に使う 1 つの土台の状態の写しで、書くのは本体の `reactor/tooltip.rs` の `mark_availability` だけである。土台の状態が変わる所（据えた・汲んだ・止めた）でその場で書くので、`foundation_state` が `Usable` であることと、いつも同じ答えになる。窓の見え方は、`seat_windows` のキャラクターの窓を、今の `icon_actions.rs` の `visible_windows` と同じ判定（`WindowHidden` と `IsWindowVisible`）で見る。`IsWindowVisible` は `areka-session` の束縛に足す。OS に聞く所は引数で差し替えられる形にし、テストは窓を作らずに答えを決める。バルーンの窓は数えない。メニューも強制退避も、受けるのはキャラクターの窓だからである。どちらの道も無い席は「終える」に入れ、`warn!(restricted_seat_unreachable)` を 1 行残す（10.9）。交代モードで隠れている席も、窓が見えないので、土台を使えなければ「終える」に入る。

| 分けた結果 | すること |
| --- | --- |
| 残す席が無い | 今の処理をそのまま行う。順も記録も変えない |
| 残す席だけ | 席ごとに断った記録を 1 行残して戻る |
| 両方在る | 残す席の記録を残し、終える席を 1 体ずつ「終了」と同じに終わらせる【仮 M15】。`SeatClosing::all` は立てず、交代モードも止めない |

- **両方在るときの順**: ⑴ 終える席の全部を、先に止まりかけにする。結線が在って隠れていない席へは、終了の指示を送って止まりかけに数える。隠れた席と結線の無い席は、数えるだけにする。⑵ その後で、隠れた席を `close_hidden`、結線の無い席を `close_unwired` で降ろす。周りへの `OnOtherGhostClosed` は止まりかけの席へ届かないので（`other_ghost_notice.rs` の `recipients`）、これから終わる席が感想を話し始めることは無い。
- ⑴ の指示は、`request_close` から先頭の判定を除いた中身（`close_one`）を呼ぶ。10.9 の席はパッシブモードなので、`request_close` では断られるためである。
- `close_hidden` は終わり方 `CloseScope` を引数で受ける。今は理由に `CloseReason::UserAll` を直に書いているので、`One` なら `CloseReason::User { scope }` にする。理由が `UserAll` のままだと、kanade が `OnCloseAll` の NOTIFY を送る（`schedule/close_all.rs` の `force_quit_calls`）。`close_unwired` は、もう `User` を渡している。
- 残る席が在るので、届くのは `OnClose` で、アプリは終わらない。`OnCloseAll` は送らない。正典が「SSP自体が終了する際に発生」と書くからである。
- 印を立てないので、後でモードを抜けた席を、「終了」や次の「すべて終了」で終わらせられる。立てたままにすると、`refusal_all` が以後の頼みを全部捨て、終了できなくなる。
- 交代モードを止めないので、表示中の席が終わると、残った席が今の決まり（空いた番の埋め方）で画面に出る。
- 分けた後にモードへ入った席の終了は、受け付けた頼みとして進む（10.6）。

### 制限モード: 交代モード（`areka-interface/src/swap_board/board.rs`・`areka-session/src/ghost_swap/`）

表示中の席が制限モードの間、待ち行列による切り替え（`Turn::Switch` の `SwitchCause::Queue`）だけを待たせる（10.8）。**2 つのモードの両方に当てる**。どちらのモードでも `OnSecondChange` が NOTIFY になり（8.1）、隠れたゴーストは自分の台本で画面へ戻れないからである。

```rust
// areka-interface の swap_board/board.rs（Board に queue_switch_held: bool を足す）
/// 表示中の席の都合で、待ち行列による切り替えを待たせるか（進行役が番を読む前に写す）。
pub fn hold_queue_switch(&mut self, held: bool);
```

- **写す所**: `director::advance` のくり返しの先頭。表示中の席の `RuntimeWiring::restriction().holds_rotation()` を読み、`turn_due` を呼ぶのと同じ錠の中で写す。くり返しごとに写すので、表示が替わった直後は新しい席のモードで決まる。
- **`turn_due` の変え方**: 再生中・止まりかけ・名指しの予約（`handover`）の判定は、今のまま先に見る。名指しの切り替えはここで通る。その次の「列の先頭」を選ぶ所で、待たせている間は `held_by(表示中の鍵)`、つまり表示中の席の開始だけを見る。
  - 在れば、占有の 15 秒を待たずに `PlayOwn` を返す。占有は、表示がすぐ替わるのを防ぐ時間で、この間は替わらない。
  - 無ければ `Idle` を返す。ほかの席の開始は列に残り、順も変わらない。
- **自分の台本を先に放す理由**: 列から始まる台本（`wait_queue.rs:74`）と雑談は `StartKind::WhenIdle` なので、ほかの席が待っていると `admit` が後ろに並べる。切り替えだけを止めると、この台本も出られず、`\![leave,…]` が在っても抜けられない（7.8）。`admit` は変えない。門で並んだ開始は、次の `advance` がすぐに放す。
- **抜けた後に動くこと**: 台本で抜けたときは、そのトークの終わりで門が番の変化（`Playing` から変わる）を見つけ、進行役を起こす。強制解除は `TickWaker` で起こす。次の `advance` が旗を下ろし、占有の残りを待ってから、列の先頭へ替わる。
- **変えない所**: 居なくなった席の埋め方（`fill_vacancy`）・交代モードの入り切り・`blocked` の理由（メニュー・ドラッグなど）。`PlayOwn` も `blocked` の間は今どおり待つ。
- 待たせ始めたときに、`ghost_swap_turn_blocked` の記録を理由 `restricted` で 1 行出す。待っている間、隠れたゴーストの台本はモードが続くだけ待つ。強制解除・名指しの切り替え・交代モードを切ることで進む。

### 制限モード: 強制解除の項目（`areka/src/menu/leave_restriction_frame.rs`）

- `Frame::LeaveRestriction` を「情報」と「終了」の判別値の間に足す（`ALL` は 17 個）。並びは最後のまとまりの先頭で、「終了」のすぐ上に出る。登記は、`menu/mod.rs` の `close_all_frame::register` の隣から呼ぶ。項目名は `(Some("leavepassivebutton.caption"), …, "制限モード強制解除")`。kanade の許す名前（`ALLOWED_RESOURCE_IDS`）にも同じ名前を足す（11.3）。
- モードの外では供給関数が `None` を返し、枠そのものが並びに出ない（11.1）。`MenuRegistry` の置き場の型を「`Option<MenuItem>` を返す関数」に替える。今の `register` は受け取った供給関数を `Some` で包み、新しい `register_optional` はそのまま入れる。今の呼び手は変えない。出ないときは `leavepassivebutton.caption` も問い合わせない。
- 動作は `force_leave` で、`leave_all` と `TickWaker` の起床だけを行う。台本は止めず、送るイベントも無い（11.2）。開いた後にモードが終わっていれば何も起きない。
- **メニューが出ないゴースト**（11.7）: `trigger.rs` の `ask` は、写しに `Frame::LeaveRestriction` が在り、`foundation_state` が `Usable` でなければ、表示可否（`popupmenu.visible`）を問い合わせない。答えに名前が無ければ `interpret` は「出す」と答えるので、ほかの所は変えない。土台が使えるときは作者の `0` に従う。アイコンのメニューから解除できるからである。

**抜け出す道**（11.4〜11.6）: OS のセッションの終了（本体の `session_end_body.rs` の `on_os_session_end`）・Ctrl+Shift+左ダブルクリック（`areka-input/src/lib.rs:588`。中断の判定より前に見る）・SHIORI の失敗（`on_seat_stopped`）・台本の `\-`（kanade の中）は、どれも `request_close` を通らない。足すコードは無く、テストで固定する。

## ほかの spec との順

最初のタスクで、下の「在るか」を見て行を選ぶ。

| 相手 | 在るとき | 無いとき |
| --- | --- | --- |
| `key-press-event`（`events_allowed.rs`） | 末尾に URL と `"OnSurfaceRestore"` の 2 行を足す | `key-press-event/design.md` の「許す名前の表」のとおりに表を移してから 2 行を足す。後に着地する側は、移す作業を省く |
| `shiori-capability-notify` | 許す名前の表が `events.rs` に残っているので、上の「無いとき」を行う。足された `capability` の行も一緒に移す | 後に着地する側は、`events_allowed.rs` の末尾に足す。表を移した後は `baseware_version` を外す必要が無いが、外しても困らない |
| `currentghost-property-others`（`ShownSurfaces`） | `areka_interface::seat_ghost::seat_seriko` で席の `SerikoSink` を引き、`shown_surfaces().surface(0・1)` を読む | `current_surface_id` を読む。向こうが着地するときに、`frame/stage_facts.rs` の読み元を差し替える（下の「相手の設計へ書き足す文」）。この spec が `main` に入る前に向こうが着地したら、この spec が替える |
| `minute-hour-events`（送る所） | 向こうの設計では、時報 → 分 → 秒の順に、前の返事を受けてから次を送る。`OnSecondChange` は必ず最後なので、その 204 の腕から呼ぶこの設計のままで「どれも台本を返さなかったときだけ、最後に送る」になる。時報か分が台本を返した刻みの `OnSecondChange` は NOTIFY で届くので、この腕は通らない | 同じ腕から呼ぶ。向こうが後に着地しても、呼ぶ所は動かさない |
| `minute-hour-events`（話せるか） | `time_events::begin` の「話していれば `Busy`」を `!snapshot.talk_playable()` に替え、`events_time.rs` の `on_second_change` と `OnMinuteChange` も同じ関数を読む。これで分は 8.2 のとおり NOTIFY になり、時報はモードを抜けるまで待つ（向こうの「再生できるまで待つ」の決まり）。モードの間のテストを足す | 向こうが `talk_playable` を読む（下の「相手の設計へ書き足す文」） |
| `sakura-time-critical`（制限モード） | `on_mouse` の `withholds_mouse` の次にドラッグの抑えを並べる。`on_event` と `input_of` では `timecritical` を先に見て、次に `other_ghost_refusal` を見る（8.6 の順）。`FailureReason` と `OtherGhostOutcome` には、向こうの行の隣に足す。`\t` の区間はトークの再生中にしか無いので、`talk_playable` に足す物は無い | `input_of` に `&State` を渡す形・断った結果の控え・理由の腕を、この spec が作る。向こうは `timecritical` の行を先頭に足す。`steady.rs:117-119` の目印は、この spec が消す |
| `tasktray-minimize`（`brief.md` だけ） | 下の「止める相手が後からできるとき」のとおり、この spec がつなぐ | 向こうがつなぐ。向こうへ渡す文は下の表 |
| `double-boot-guard`（設計済み） | この spec がつなぐ（下の箇条）。`seat_closing.rs` では、`request_close` の末尾の `sync_door` を、切り出した `close_one` の側に置く | 向こうがつなぐ。向こうへ渡す文は下の表 |
| `ghost-communicate`（設計済み） | この spec がつなぐ。ほかのゴーストのイベントと同じ断り（`other_ghost_refusal`）を、受け手が制限モードの間のコミュニケートにも当て、送り手の側の `poll` に理由を足す。届くか断るかは、向こうの「測る値」の 7 の結果に従う | 向こうがつなぐ（向こうの「ほかの spec との順」の表に書いてある） |
| `sakura-time-critical`（`OnSurfaceRestore`）・`ondestroy-on-exit` | ぶつからない。出口の処理は `balloon_events::settle` の次に置き、`StartTalk` を読むだけである。終了の `OnDestroy` は降ろす相で出るので `unloading` が先に当たる | 同左 |

**許す名前の表**には、`key-press-event`・`minute-hour-events`・`os-state-events`・`tasktray-balloon` も行を足す。どれも置き場は同じ `events_allowed.rs` で、最初に着地した側が表を移し、後の側は末尾に足す。

**止める相手が後からできるとき**: 後に着地した側が、次をつなぐ。

- `tasktray-minimize`: `UserOperation` に「最小化」を足し、パッシブモードの間だけ断る（`refuses_exit` と同じ条件）。利用者の最小化の入口で `refuse` を呼ぶ。台本の `\![set,windowstate,minimize]` は止めない。
- `double-boot-guard`: 向こうの `HandoffDesk` は、引き渡された NAR を `seat: front_seat`・`origin: InstallOrigin::Handoff` の 1 つの `InstallOrder` で出す。NAR は制限モードでも入れる。止めるのはイベントだけなので、席は変えず、`install/desk.rs` の `send_held` で断る。扱っている依頼が `Handoff` で `refused(席, FileDrop)` が在れば、kanade へ送らず、控えの返信端へ `RaiseOutcome::NoReply` を返す。返信端を捨てると、手続きが「閉じた」と読んで止まる。`front_seat` から席を外す形は採らない。席が無いと起動の席へ当たり、同じゴーストへ届きうる。
  - 渡されたゴーストの指定（`serve_ghost_point`）と `callghost`・窓を手前に出すことは止めない。「他のゴーストを呼ぶ」と同じく、制限の相手でない。

**相手の設計へ書き足す文**: 文書だけのウェーブでは自分のフォルダの外を触れないので、ここに置く。次の棚卸で相手へ渡す。渡っていなければ、この spec の実装に着手するときに、最初のタスクで相手の設計を直す。

| 相手 | 直す所 | 書き足す文 |
| --- | --- | --- |
| `currentghost-property-others` | `design.md` の隣の spec の表の「`surface-restore-event`」の行 | 向こうが先に着地していたら、本 spec の実装で `areka-runtime` の `frame/stage_facts.rs` の読み元を `current_surface_id` から `ShownSurfaces::surface` へ替える（描けない面の答えを `surface.num` と揃えるため）。 |
| `minute-hour-events` | `design.md` の `begin` の手順 3 | 話せるかどうかの値は 1 つの関数から読む。後に実装する側がつなぐ（`surface-restore-event` が足すパッシブモードとインダクションモードでは、話していなくても話せない）。 |
| `sakura-time-critical` | `design.md` の「後から来るパッシブモードの抑えは」の箇条 | パッシブモードは `surface-restore-event` が作る。話せるかどうかの値は 1 つの関数から読む。後に実装する側がつなぐ。`TalkProgressCell` を写す 1 行は `actor_sync.rs` の `sync_external` に書く。 |
| `tasktray-minimize` | `brief.md` の範囲 | 利用者の最小化は、`surface-restore-event` のパッシブモードの間だけ断る。台本の指令は止めない。後に着地した側がつなぐ。 |
| `double-boot-guard` | `design.md` の `HandoffDesk` の「NAR」の箇条 | 注文の席が `surface-restore-event` の制限モードの間は、`Handoff` の依頼のイベントを送らず、`install/desk.rs` の `send_held` が `RaiseOutcome::NoReply` を返す。NAR は入れる。`sync_door` は、`request_close` から切り出される `close_one` の末尾で呼ぶ。後に着地した側がつなぐ。 |

この 4 つの spec（`currentghost-property-others` を除く）と `ghost-communicate` とのつなぎは、実装の終わりに在るかどうかを見て行う（「タスクの順」）。

URL は、網羅台帳の検査が証拠として拾う形（`// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnSurfaceRestore:1`）で書く。

**2 つの読み元の違い**: 幅か高さが 0 の描けない面では、`current_surface_id` は `None`、`ShownSurfaces` は番号を返す。要件が揃える相手は `surface.num` なので、答えは番号の方とする。`ShownSurfaces` が無い間だけは `-1` になり、その間の違いを §8 に書く。無い番号を `\s` で指したときは、どちらも前の番号のままである（`presenter/show.rs` は合成の失敗で表示も番号も変えない）。

## Error Handling

| 起きること | 扱い |
| --- | --- |
| SHIORI がエラー応答を返す | 殻が `warn!(shiori_error_response)` を出し、204 と同じに扱う。送り直さない |
| 往復そのものが失敗する | 今のほかの GET と同じに終了系列へ進む |
| 画面の知らせが 1 件も届かない | 帳簿と事実のトークが一致しないので送らず、`no_balloon` を記録する |
| トークの終わりの知らせが届かない | 送らない。バルーンの時間切れも同じ信号に頼っており、今もバルーンが残る場面である |
| 置き場の錠が毒された | 中身を取り出して続ける |
| 席の `RuntimeWiring` が無い（結線の前・毎フレームの相の途中） | モードの外と答える。操作を断る側へ倒すと、起動に失敗したゴーストを閉じられない |
| 台本のスレッドが、モードに入ったまま異常終了した | モードは残る。強制解除・Ctrl+Shift+左ダブルクリック・OS の終了で抜けられる |
| 作者が `popupmenu.visible` に `0` を返し、キャラクターの右クリックでメニューが出ない | 通知領域のアイコンのメニューから解除できる（表示可否を問わない）。アイコンを使えないときは、モードの間だけ右クリックでもメニューを出す（11.7） |
| 台本がキャラクターを全部隠し、通知領域の土台も使えない（Windows App Runtime が無いなど） | 「すべて終了」とタスクバーから終わらせる（10.9） |

## Testing Strategy

どのテストも時刻を注入し、実際の時間を待たない（6.1）。制限モードのテストは、置き場か `State::restriction` を直接書いてモードを決める。`surface_restore_*` は最上位の `step` へ入力を順に入れ、`Tick` と 204 の応答で秒を進める。

**`surface_restore_tests.rs`**

1. 時間切れ・`\b[-1]`・利用者の中断（途中と読み終えた後）の 4 つで、待ちの始まりから 14.8 秒の `Tick` では送らず、15 秒を過ぎた最初の `Tick` で 1 回だけ送る。その後 60 秒進めても 2 回目が無い（1.1–1.4, 1.6）。
2. 始まりの時刻を 1 秒の中で 0.1 秒ずつずらし、`Tick` に 0〜100 ミリ秒の揺れを足しても、送る時刻が 14.9〜16.0 秒に収まる（1.1）。
3. 「知らせの順と答え」の表の順を全部入れ、同じ始まりの組では送る `Tick` が同じになる（1.2–1.4, 2.2）。
4. `Showing` のまま 10 分進めても送らない。消えて、出て、また消えたら、最後に消えた時刻から数える（1.5）。
5. 起動の挨拶と、`SstpSend` の台本の後に送る（1.7）。
6. Reference が `["0","10"]`、`None` が `-1`、待ちの間に番号が変われば送る時点の番号になる（3.1–3.3, 2.4）。
7. 返事の台本が再生され、204 とエラー応答では何も始まらず、送り直さない（4.1, 4.2）。
8. 1 つの一括に GET が 1 本だけで、`OnSecondChange` が毎秒 1 回ずつ欠けずに出る。送った ID が `is_allowed_event_id` を満たす。

**`surface_restore_cancel_tests.rs`**

1. 待つ間に、表情だけ・空・`\e` だけの台本が始まると送らず、`next_talk_started` が 1 回（2.1, 4.4）。
2. バルーンを出さないトークの後は送らず、次のトークか 15 秒で `no_balloon` が 1 回。前のトークの「消えた」が後から届いても送らない（2.2）。
3. 台詞を含む `OnSurfaceRestore` の返事の後に送らず、`restore_reply` が 1 回。`\![raise,OnSurfaceRestore]` と `SstpNotify` の返事の後は送る。返事から `\![raise]` で続いたトークの後も送る（2.3）。
4. 終了・切り替え・`OnDestroy` の印の 3 つで、待っている間に始まれば理由が 1 回残る。再生中に控えた終了と切り替えでは、台詞が終わっても送らない（2.4）。
5. 送り出しの台詞を中断して定常へ戻ると、その 15 秒後に送る。切り替えの前のトークの分は送らない（1.3, 2.4）。
6. `hidden` の間は 15 秒を過ぎても送らず、`false` になった次の `Tick` で 1 回送る。隠れている間に次のトークが始まれば送らない（2.6, 2.7, 2.1）。
7. 待つ 15 秒の間、記録が 0 行（4.5）。送った記録が 1 行で、番号を持つ（4.3）。
8. `Showing` のまま `BalloonTimeout` が届き、返事の台本が始まると、送らずに `next_talk_started` が 1 回。`OnBalloonBreak` の返事でも同じ（2.1, 4.4）。
9. 空の台本が毎秒返ると、`no_balloon` の `info!` は最初の 1 回だけで、続きは `debug!` になる（4.4）。

**制限モード: `areka-kanade`**

1. `restriction_tests.rs`: 出入りの表（重ねて入る・入っていないのに抜ける・両方から片方だけ抜ける）と、4 つの状態のそれぞれで問いの関数の答えが表と一致する（7.1, 7.2, 7.5, 7.6）。`end()` の後の `enter` が効かない（7.4）。出入りの記録が変わったときだけ 1 行で、きっかけの語が合う（12.1）。
2. `schedule/restriction_tests.rs`: 話していないときもモードの間は `OnSecondChange` が NOTIFY・Reference3＝`0` で、`talking` が載らず、返事の台本が始まらない（8.1, 8.3）。`Status` の並び（8.3）。トークの終わりと置き換えの後も続く（7.3）。
3. 同: ドラッグの 2 つだけが送られず、抜けた後にも出ない。開始の後に入ると終了だけが出ず、開始を抑えた後に抜けると終了だけが出る（8.4）。ほかのマウスのイベント・選択肢・アンカーと `OnOtherGhostClosed` は GET で出て、返事が再生される（8.5, 8.8）。
4. 同: `\![raiseother]`・`\![notifyother]` を断り、答えがモードごとに合う。終了の保留が在れば今の答えのまま。`from` の無い知らせは送る（8.6）。
5. `schedule/restriction_wait_tests.rs`: パッシブモードの間は、台本が時間を指定した選択肢も、期限の知らせと `Tick` の両方で時間切れにならない。抜けると、抜けた時刻＋待ち時間ちょうどで `OnChoiceTimeout` が 1 回出て、`ArmChoiceWake` が 1 回だけ頼まれる。「タイムアウトなし」と、引き継いだばかりの帳簿は変わらない。インダクションモードだけなら今までどおり（9.3, 9.5, 9.6）。
6. 同: 2 つのモードのそれぞれで、15 秒たつと送らずに理由が 1 回残り、抜けた後の 60 秒に送らない。10 秒で抜ければ 15 秒で送る。15 秒と次の `Tick` の間に抜けても送らない。隠れている間に 15 秒たち、窓が出ても送らない（2.8, 4.4）。
7. 殻を通して、置き場へ書いた次のメッセージから効き、`get_status` が同じ語を返す（8.7）。

**制限モード: `areka-ghost`・`areka-runtime`・`areka-input`**: 4 つの綴りだけを拾い、担当の表の 4 行と一致する（7.1, 7.2）。4 つの綴りを含む台本を `check_script_judge_tests.rs` で `diagnose` へ渡し、担当の無い命令が 0 件になる（12.4）。通しでは、台本の途中の `enter` の後の要求から `Status` に載り、`leave` で消える。2 体を並べ、片方のモードがもう片方に効かない（7.7）。`\![enter,passivemode]` を含む台本の `\-`・`\![change,ghost]` が通る（7.8）。バルーンは、計測が立った後も時間切れにならず、抜けたフレームから数え直す。インダクションモードでは時間切れになる（9.4〜9.6）。話している間のダブルクリックでは窓も箱も止まらず、話し終えた後は閉じて `OnBalloonClose` が 1 回出る（9.1, 9.2）。SHIORI だけの読み直しの後は入っていないと答え、シェルの切り替えの後は続く（7.4）。

**抜け出す道**（12.3・`restriction_escape_tests.rs`。**終了の制限より先に書く**）: パッシブモードの席で、⑴ 強制解除の後に「終了」が通る ⑵ `on_os_session_end` が席を降ろす ⑶ 強制退避の口が全部の窓を閉じる ⑷ SHIORI の失敗と、手伝いのプロセスが死んだ知らせ（`ShioriDown`）の両方で、既定へ戻すか降ろす ⑸ 台本の `\-` で終わる。⑴ は 2 つのモードに居る場合も見て、再生中の台本が続くことも確かめる（11.2, 11.4〜11.6）。

**操作の制限**: `restriction_tests.rs` で、6 つの操作 × 4 つの状態の表（10.1, 10.7）と、`leave_reachable` の答えの 4 通り（窓の有無 × `TooltipAvailability` が `Ready` か。10.9）。`restricted_items_tests.rs` で、灰色の項目がモードごとに合い、ほかの項目は選べる。開いた後に入ると実行せずに記録が 1 行、開いた後に抜けると、灰色で出した項目は選べないままで害が無い（10.1, 10.2）。強制解除の項目が、モードの間だけ「終了」のすぐ上に出て、作者の文言が載る（11.1, 11.3）。ドロップでイベントも書庫の依頼も出ない（10.3）。`seat_closing_restricted_tests.rs` で、Alt+F4 では何も送らない（10.4）。「すべて終了」とタスクバーでは、残す席だけが残り、全員の終了の印が立たず、交代モードが続き、隠れた席も終わる。その後に強制解除して「終了」すると、アプリが終わる（10.5）。隠れた席 2 つと結線の在る席 1 つを終わらせ、隠れた席への通知が `OnClose` だけであることと、終わる席のどれにも `OnOtherGhostClosed` が届かないことを見る（10.5）。`leave_reachable` を偽にすると、パッシブモードの席も終わり、ほかの席が残らなければアプリが終わる（10.9）。受け付けた終了・切り替え・更新は、途中で入っても最後まで進み、「インストール…」で選ぶ画面を開いた後に入っても、選んだ書庫が入る（10.6）。`trigger` のテストで、モードの間に土台が使えなければ `popupmenu.visible` を問わずにメニューが出て、使えるとき・モードの外では今どおり問う（11.7）。

**交代モード**: `board_restricted_tests.rs` で、待たせている間に ⑴ ほかの席の開始が列の先頭でも `Idle` ⑵ 表示中の席の開始が後ろに在れば、占有の途中でも `PlayOwn` ⑶ 名指しの予約は `Switch` ⑷ 旗を下ろすと元の順で切り替わる ⑸ 旗を立てなければ今のテストの答えと同じ（10.8）。`director_restricted_tests.rs` で、2 つのモードのそれぞれで表示が替わらず、列に並んだ `\![leave,passivemode]` の台本が再生されて抜け、次の番で替わる。強制解除の後にも替わる。モードの席を名指しで隠しても置き場は変わらず、窓がまた出た後も続く（7.3, 10.8）。

**モードの外が変わらないこと**（12.2, 6.2）: `steady_*`・`mouse_events`・`other_ghost`・`user_break`・`seat_closing_*`・`menu` の今のテストを、期待値を変えずに通す。足すのは、上の「数を固定するテスト」の新しい行だけである。加えて、2 のテストと同じ入力の列をモードなしで流し、要求の列が今と同じことを 1 本で確かめる。

**`stage_facts_tests.rs`**: `track` の表の各行。前のバルーンが残るフレームで始まりの知らせだけが届いた場合に `Showing` にならない（2.2）。追記は始まりから `Showing`。同じ番号で始まりの時刻が違えば作り直す。`restart_stage_facts` の後は前のトークを載せず、サーフェスと隠れているかを送り直す。同じ事実を 2 回送らない。`hidden` と番号だけの変化で送る。

**`areka-emo-text`**: `ClearAll` で時刻が進み、`Clear` と追記では進まない。**席が隠れているか**: `StageFacts::hidden` が、`SwapBoard` を置いた World で、交代モードの隠れた席で真、門の無い席と表示中の席で偽。

**実フレーム（Windows・GPU）**: 台詞のバルーンが出ている間に表情だけのトークを流し、`NotShown` のまま終わる。シェルの中の箱・交代の畳みで `Gone` になる。変わらないフレームで確保が増えない。

**変えないことの確かめ**（6.2）: `balloon_events_*_tests.rs` の 5 本と、`areka-runtime` の `balloon_visibility_*` のテストを、中身を変えずに通す。バルーンが時間切れで隠れる時刻を固定する今の通しのテストも、知らせを読み捨てる腕のほかは変えない。

**実機**（6.3, 12.5）: クローディアを動かし、怒った顔で話し終えた後に普段の表情へ戻ること、30 分で同じトークの分が 2 回届かないことを、記録と一緒に `real-machine.md` へ残す。交代モードで隠して戻す場面も見る。

制限モードは、`\![enter,passivemode]` を含む台本を MCP から送って確かめる。見るのは、灰色の項目・Alt+F4 で終わらないこと・バルーンと選択肢が残ること・「すべて終了」でそのゴーストだけが残ること・強制解除の後に「終了」できること・交代モードで表示が替わらないこと・アイコンの土台が無い環境で右クリックのメニューが出ることである。インダクションモードでは、終了できることと時間切れになることを見る。

毎秒の判断は値を比べるだけで、毎フレームの相も `Copy` の値を 1 回比べるだけである。性能の目標は別に置かない。

## 文書

- **網羅台帳**: `shiori.toml` の `OnSurfaceRestore` の行を、実装済みの状態・担当・根拠（URL のある行）に直す。`owner` と、`roadmap-draft.md` の `owner_count` は、実装を始めるときに登記する。`briefing.md` の実装済みと未対応の件数を直し、`report`・`report-summary`・`check` の後に `cargo test -p ukadoc-survey --test consistency` を通す（6.4）。
- **網羅台帳（制限モード）**: `sakura-script.toml` の 4 つの綴りと、`shiori.toml` の `leavepassivebutton.caption` を実装済みにする。`Status`・`OnMouseDragStart`・`OnMouseDragEnd`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure`・`OnSecondChange` の行の説明に、制限モードの扱いを足す。4 行と `Status` の行に残る「次の持ち主: 候補 `areka-P0-passive-mode-states`」を消す。止める相手が無い 7 個の制限は、`enter,passivemode` の行の説明に並べる（12.6）。
- **`doc/ssp-mcp/get-status-diff-areka.md`**: 「出さない」旗の行から `induction` と `passive` を外し、「各旗の出る条件」の行に、モードの間は話していなくても載ることを書く（12.6）。
- **`doc/compat-architecture.md` §8**: M1〜M17 の決めと測った値（未確認ならそう書く）、交代モードで隠れている間の扱い、中止した切り替えの後、描けない面の番号、最大 0.1 秒早く送ることを書く。制限モードの分は、出入りの時点、2 つが重なったとき、15 秒たった待ちを捨てること、抜けた後の数え直し、「すべて終了」で残すゴーストとほかのゴーストの終わり方、強制解除をいつも出すこと、読み直しで消えること、交代モードの列を待たせること、窓もアイコンも無いゴーストを「すべて終了」で終わらせること、アイコンを使えないときに `popupmenu.visible` を問わないこと、areka から送るほかの GET が届くこと（M16 で見た結果）を書く。パッシブモードの選択肢は時間切れにならないので、その間に選んだシェルやバルーンが、利用者が答えるまで替わらないことがあることも 1 行書く。喋りタイムアウトの既定値の行（188 行目）が `OnSurfaceRestore` に触れているので、合わせて直す（6.5）。 通知領域のアイコンが使えない機械では、キャラクターの窓が 1 枚も見えないパッシブモードのゴースト（交代モードで隠れたゴーストを含む）が「すべて終了」とタスクバーで終わることと、表示中のゴーストがモードから抜けない間は隠れたゴーストの台本が待ち続けること（強制解除・名指しの切り替え・交代モードを切ると進む）も書く。

## タスクの順

2 つの塊に分ける。前半は `OnSurfaceRestore` で、これだけで動かして確かめられる。後半は制限モードである。1 本ずつの分け方は `tasks.md` に従う（下の番号は `tasks.md` の番号とは違う）。

**前半: `OnSurfaceRestore`**

1. **測りと準備**: M1〜M8 を SSP で測り、外れた分を直す。「ほかの spec との順」の「在るか」を見て、網羅台帳の `owner` と `owner_count` を登記する。「相手の設計へ書き足す文」が届いているかを見て、無ければ直す。
2. **土台**: 許す名前の表。`actor_sync.rs` への移しと、`StageFacts`・`KanadeMsg::Stage`。
3. **判断**: `surface_restore.rs` の帳簿と判断。取り消しと記録。
4. **画面の側**: 読み口 3 つ。`frame/stage_facts.rs`。読み直しの送り直し・今のテストの `match` の腕・偽の SHIORI。
5. **実フレームの通しのテスト**。
6. **仕上げ**: 台帳と §8。クローディアの実機。

**後半: 制限モード**

7. **測り**: M9〜M17。M12・M15・M16 は SSP に合わせて直す。
8. **型と置き場**。
9. **運行**: 受け口と担当の表。殻の写しと `Status`・`talk_playable`。ドラッグ。ほかのゴースト（kanade と `areka-session`）。選択肢の時間切れ。待ちを捨てる処理。
10. **画面の側**: 置き場の据え付けと読み直し。利用者の中断。バルーンの時間切れ。
11. **操作**: 断る判定と強制解除の項目 → メニューが出ないときの道（11.7）と `leave_reachable` → **抜け出す道のテスト** → メニューの灰色と動作の判定 → ドロップ → 「終了」と Alt+F4 → 「すべて終了」とタスクバー。終了を断る変更は、抜け出す道のテストが通ってから入れる。
12. **交代モード**: 列の切り替えを待たせる。
13. **通しのテスト**: `areka-ghost` の通し。モードなしの比べ。
14. **つなぎ**: `minute-hour-events`・`sakura-time-critical`・`tasktray-minimize`・`double-boot-guard`・`ghost-communicate` のうち、先に着地した物とつなぐ。まだの物は、後の側が行うことが向こうの文書に書いてあるかを確かめる。
15. **仕上げ**: 台帳・§8・`get-status-diff-areka.md`。制限モードの実機。**実装の最後の報告には、「すべて終了」で一部を残すときの扱い（決まったことの 11）が仮の答えのままか、M15 で確かめたかを必ず書く。**

**後半が前半に頼る所**は 3 つある。待ちを捨てる処理（9）は 3 の帳簿と判断が要る。殻の写し（9）は 2 の `actor_sync.rs` に 1 行足す。1 の準備は 1 回だけ行う。ほかは独立していて、前半の 2 が済めば並べて進められる。前半を終えた時点では、`judge` の「制限モード」の行、要件 2.8・7〜12 と、4.4・5・6.1・6.5 のうち制限モードの分が残る。逆に、後半だけでは待ちを捨てる処理が作れない。

規模は L。開発者は 2026-12-23 に、spec を分けずに 1 本で進めると決めた。測りと実機の待ち時間は含めていない。

## 設計の議論で決まったこと

2026-12-23 の設計の議論で次のとおり決まった。6 は開発者の決めで、ほかは、開発者が判断を任せた親セッション（`/kiro-wave`）が承認した。8 からが、制限モードを足した設計の分である。

1. **最大 0.1 秒早く送る**（`DUE_SLACK`）。0 にすると早くは送らないが、`Tick` の揺れの分だけ遅れが 1 秒を超える。
2. **待ちの間にバルーンがまた出たら数え直す**。要件の用語「初めてなった時点」を、「最後に出た後で初めて」と読んだ。文字どおり最初の時点を保つと、出ているバルーンの上で送りうる。
3. **中止した切り替えの送り出しの台詞は、ふつうのトークとして数える**。数えないと、中止した後に別れの表情のまま残る。
4. **描けない面の番号は `surface.num` に合わせる**。`ShownSurfaces` が着地するまでは `-1` になる。差し替えは `currentghost-property-others` が受け持つ。ただし、この spec が `main` に入る前に向こうが着地したら、この spec が替える。
5. **同じ秒では最後に送る**。`minute-hour-events` は `OnSecondChange` を最後に送る設計なので、どちらが先に着地しても直す所は無い。SSP の測りで向こうの順が変わり、`OnSecondChange` が最後でなくなったら、後に着地した側が「連なりの最後の 204」から呼ぶように直す。
6. **パッシブモードとインダクションモードは、この spec が作る**。はじめに決めた「目印だけを置く」は取り消した。
7. **M5 で「届いて、バルーンが残る」と測れたら、実装を止めて開発者へ報告する**。ほかの測りの外れは、この設計の表の行で直せる。
8. **`actor.rs` の行は、この spec が空ける**。土台のタスクで `sync_online` を `actor_sync.rs` へ移し、モードの写しもそこに置く。
9. **交代モードでは、表示中のゴーストが制限モードの間、列による切り替えだけを待たせる**（10.8）。要件の議論の「制限モードでも止めない」を取り消した。隠れた制限モードのゴーストは、自分では画面へ戻れない。
10. **抜け出す道を 2 つ足す**。アイコンを使えないときは、モードの間だけ `popupmenu.visible` を問わない（11.7）。窓もアイコンも無いゴーストは、パッシブモードでも「すべて終了」とタスクバーで終わる（10.9）。
11. **「すべて終了」で残す席が在るとき、ほかの席は 1 体ずつの「終了」として扱う**。届くのは `OnClose` で、次の起動では起きない。**M15 で測るまでの仮の答えで、実装の最後の報告に載せる。** アプリは終わらないので、`OnCloseAll` は正典の説明に合わない。
12. **強制解除と台本の `enter` は、後の方が勝つ**。解除したトークの続きの `enter` を無視すると、モードに入り直したい台本を壊す。
13. **交代モードで隠れている間に 15 秒たった待ちも、モードの中なら捨てる**。要件 2.8 を 2.7 より優先する。
14. **強制解除の後、選択肢の期限は、次のメッセージか `Tick` の時点で数え直す**。起点は解除した時刻なので、待ち時間が 1 秒以上なら遅れない。
15. **「ゴースト」は、見出しを灰色にして子を開けなくする**。WinUI3 のメニューで見出しが開かないことは、実機で見る（未確認）。
16. **外のツールから届いた台本も、モードに入れる**。出どころで分けない。強制解除で抜けられる。
17. **`OnOtherGhostClosed` のように areka が自分から送るほかの GET は、モードの間も送る**（8.8）。M16 で一緒に見て、§8 に書く。
