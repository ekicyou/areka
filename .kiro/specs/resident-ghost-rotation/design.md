# Design Document: resident-ghost-rotation

## Overview

**Purpose**: 何体ものゴーストを起こしている利用者へ、画面を 1 体ぶんだけ使いながら、どのゴーストの時報や雑談も順番に聞ける「交代モード」を届ける。

**Users**: 利用者は右クリックのメニューの項目 1 つで入り切りする。ゴーストの作者は、隠れている間も時刻のイベントが普通に届き、順番待ちの間は「話せない」形（`OnSecondChange` の NOTIFY・Reference3＝0）で伝わることに頼れる。自動試験の書き手は MCP から全員の様子を見られる。

**Impact**: 複数のゴーストを並べて出す今の作り（席・SHIORI・kanade・時計・窓・記憶）はそのまま使い、差は 2 点だけに絞る。

1. 表示中の 1 体のほかの席の窓を、OS の水準で隠す（窓は壊さない・作り直さない）。
2. 各ゴーストの再生の開始を、dispatcher の入口に置いた門が「通す／持つ」に振り分け、ゴーストをまたぐ 1 本の待ち行列で順番を決める。

窓の無い席・受け口の付け替え・窓の作り直しは作らない。交代モードでない間は、門は全部の開始をそのまま通し、窓を隠す印はどこにも付かない。

### Goals

- 表示中のゴーストの再生中のトークを、ほかのゴーストの台本や表示の切り替えで止めない・置き換えない・遅らせない（5.11）。
- 台本の順番を、どのゴーストの開始も通る 1 か所（門と、門が引く 1 つの錠）で決め、出来事を遅らせて順番を作る所を持たない（12.4）。
- 占有の時間（15 秒）を dola の時刻で数え、「今」を差し込める形にして決定論テストで進める（12.1）。
- 交代モードでない間の振る舞いを変えない（10.1・10.2）。

### Non-Goals

- 置き場のゴーストを交代モードのために起こすこと、体数の上限や選ぶ画面。
- 入れ替わりの見た目の効果（フェードなど）。表示の切り替えは同じフレームの「隠す＋出す」で行う。
- 隠れているゴーストの窓・絵の置き場・SERIKO の動きを畳むこと（隠れている間も普通のモードと同じに持つ）。
- 起動オプション・設定画面からの入り切り。
- ゴースト同士の掛け合い（`other-ghost-talk`）。

## Boundary Commitments

### This Spec Owns

- 交代モードの状態（入り切り・表示中のゴースト・待ち行列・占有の時刻・切り替えと「呼ぶ」の予約）と、その正本 `areka_session::ghost_swap`。
- 再生の開始の門の口（`areka_ghost::talk_gate`）と、dispatcher の「持つ・放す・捨てる」。門の口は交代モードを知らない汎用の口として `areka-ghost` に置く。
- 再生の開始の種類の印（`areka_talk::StartKind`）と、kanade がそれを押す 2 か所。
- 窓を隠す印（`wintf::ecs::WindowHidden`）と、その反映（生成のときに出さない・隠す・出す・出したときの重なりの直しの頼み）。
- 入口の枝: 宛先の省略（`orderless_target_seat`・`lead_seat`・MCP）・切り替え・「呼ぶ」・全員の終了・席が居なくなった後の表示中の選び。
- メニューの枠「交代モード」と、入り切りの記憶の鍵 `areka.ghost_swap.mode`。
- `dist/README.txt` の交代モードの説明と項目数、`doc/COMPAT_ARCHITECTURE.md` §8 の行。

### Out of Boundary

- 席の表・席の識別子・1 体の終了と `OnCloseAll`・異常のときに既定のゴーストへ戻す決まりそのもの（`multi-ghost-runtime`・`multi-ghost-closing`）。本 spec は判断の枝を足すだけで、決まりは書き換えない。
- 「呼ぶ」の手順とイベントそのもの（`ghost-call`）。
- kanade の運行表の規則（GET／NOTIFY の別・置き換えるかの述語・1 体の中の待ちの列・切れ目の見張り）。印を押す 2 行のほかは変えない。
- 重なりの順の決まり（組・鎖・常に手前）。隠した窓の頼みを見送る 1 枝と、出したときの頼み 1 つだけを足す。
- バルーンの時間切れの計り方・`OnBalloonTimeout` の判断。
- 入力欄。今の areka に無いので、表示の切り替えを待たせる判定に項目だけ用意する（Revalidation Triggers）。

### Allowed Dependencies

- 依存の向きは今のまま: `areka-talk` → `areka-kanade` → `areka-ghost` → `areka-runtime` → `areka-input` → `areka-session` → `areka`。`wintf` は `areka-placement` より下。
- `areka_session::ghost_swap` が使ってよい物: `areka_ghost`（門の口・`DispatcherMsg`）・`areka_runtime::talk_clock::TalkClock`・`areka_placement::seat`／`seat_windows`・`areka_input`（`hold::is_held`・`MouseWiring`）・`wintf::ecs`（`WindowHidden`・`TickWaker`）・`areka_actor::delivered`・`areka_sylphya::persist`。
- `areka-ghost`・`areka-kanade`・`areka-talk`・`wintf` は `ghost_swap` を知らない（上向きの参照を作らない）。
- 依存のクレートを足さない。`Cargo.toml`・`Cargo.lock` に触れない。Windows の束縛は `wintf` に既に在る名前（`ShowWindow`・`SW_HIDE`・`SW_SHOWNA`＝`crates/tool-bindings/src/wintf.txt:431-454`・`SWP_HIDEWINDOW`・`SWP_SHOWWINDOW`）だけを使う。

### Revalidation Triggers

- `StartTalk` の欄・`StartKind` の語・`events::value_replaces_active_talk` の中身が変わる（門の振り分けの前提）。
- kanade が再生の開始を出した時点で自分を再生中にする決まり（`schedule/mod.rs:148-166`）、再生中の刻みを NOTIFY で送る決まり（`steady.rs:694-725`）が変わる。
- 1 体の中の待ちの列に入る場面が増える（`wait_queue.rs` の入れ手）。
- 席を据える・降ろす口（`put_session`・`unseat`・席の消し方の登録）の形が変わる。
- 窓を作る所（`spawn_ghost_windows`・`window_factory.rs`）が変わる、または窓を OS の水準で隠す別の使い手が現れる。
- 入力欄が入る（表示の切り替えを待たせる判定へ足す）。`other-ghost-talk` が `other_ghost_notice.rs` の送り口を足す（順番待ちの相手へ送らない判定を同じ所で通す）。
- メニューの枠の並び・記憶の鍵の表の行数を固定しているテストの数字（`mod_registry_tests.rs`・`captions_tests.rs`・`keytable_tests.rs:66-76`）。

## Architecture

### Existing Architecture Analysis

行番号は今の作業ツリーのもの。

- **再生の開始は 1 本の線で dispatcher へ着く**。kanade の `TalkCommand` の線は start-relay を通って dispatcher の単一の inbox へ入る（`crates/areka-ghost/src/runtime.rs:714`・`801-808`、`dispatcher.rs:62-72`）。開始の受け手は `on_start`（`dispatcher.rs:283-317`）、完了の受け手は `on_done`（`326-345`）で、どちらも同じスレッドが順に処理する。
- **kanade は開始を出した時点で自分を再生中にする**（`crates/areka-kanade/src/schedule/mod.rs:148-166`）。再生中の刻みは `OnSecondChange` を NOTIFY・Reference3＝0 で送り、話していなければ GET・Reference3＝1 で送る（`steady.rs:694-725`・`types.rs:333-342`）。確かめた結果: dispatcher が開始を持ったままにすると、kanade は完了が届くまで NOTIFY を送り続ける。運行表の規則は変えなくてよい（3.2・3.3・5.8）。
- **置き換えるかの述語は 1 か所**。再生中に届いた返事の台本を置き換えるかは `events::value_replaces_active_talk`（`events.rs:323-328`）が決め、`OnSecondChange` と倍率の 2 語だけが置き換えない。話していないときの返事（`steady.rs:796-799`）と 1 体の中の列の先頭（`wait_queue.rs:66-88`・`post_settle.rs:64-75`）は、どちらも「話していないときにだけ始まる」開始である。今の `StartTalk`（`crates/areka-talk/src/lib.rs:32-39`）はこの別を運んでいない。
- **持っている台本を捨てる道は在る**。dispatcher が「中断で終わった」完了を kanade へ送れば、kanade は定常へ戻り、終了の保留が在れば握手を始める（`schedule/mod.rs:550-557`・`steady.rs:847-861`）。握手の指示は再生中なら保留になる（`steady.rs:871-881`）ので、持ったままでは全員の終了が進まない。
- **席は窓を持つ普通の席**。席の窓はスコープごとにキャラクターの窓とバルーンの窓で、どれも `GhostWindowMarker { seat }` を持ち（`crates/areka-placement/src/spawn.rs:495-531`）、`seat_window_entities`（`seat_windows.rs:149-156`）で席から引ける。窓のスタイルは `WS_POPUP | WS_VISIBLE` と `WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_ACCEPTFILES`（`spawn.rs:627-632`）で、タスクバーのボタンを持たない。タスクバーのボタンはアプリに 1 つの別の窓（`crates/areka/src/taskbar_button.rs:132-144`）。
- **wintf に窓を隠す口は無い**。生成の後に必ず `ShowWindow` を呼び（`crates/wintf/src/runtime/window_factory.rs:171-178`）、スタイルは生成のときにだけ読む（`130-133`・`211`）。`WindowPos` の `show_window`／`hide_window`（`window_pos/mod.rs:82-83`）は `SetWindowPos` の呼び出しごとの旗で、本番の使い手は無い。指令の列は表示の旗つきの指令をまとめない作りになっている（`ecs/window/command.rs:542`）。
- **重なりの直しは頼まれたときだけ走る**。頼み `ReassertZOrder` の本番の入れ手は窓の生成の直後の 1 か所（`zorder_pair_establish.rs:219-226`）で、実測は見えない窓を読み飛ばす（`zorder_pair.rs:553-560`）。隠したまま作った窓の組は、頼みが実測の照合で必ず食い違い、error の記録が 1 件出る。見送りの理由に「隠れている」は無い（`zorder_pair.rs:228-242`）。
- **窓を隠してもバルーンの知らせは出ない**。時間切れは表示の層の見え方で判断し、窓の見え方を読まない（`crates/areka-runtime/src/balloon_visibility_phase.rs:341`・`balloon_visibility_wait.rs:163-261`）。一方、カーソルの下の窓を隠すと OS が窓の外へ出た知らせを出し、見張り（`crates/areka-input/src/char_watch.rs`）が `OnMouseLeave` を送る。マウスの知らせは全部 `MouseWiring::send_mouse`（`crates/areka-input/src/lib.rs:304`）を通り、メニューの間は門 `hold` で止めている（`305-308`）。
- **宛先の決まりは「起きた順」**。`orderless_target_seat` は起きた順の先頭（`crates/areka-session/src/ghost_seats.rs:108-113`）、`lead_seat` は終わりを起こした席か起きた順の先頭（`ghost_seats_shutdown.rs:54-59`）、MCP の省略は最も後に起きた席（`crates/areka/src/mcp/resolve.rs:216`）。
- **切り替えと「呼ぶ」は、ほかの席で動いている相手を断る**（`ghost_switch_entry.rs:163-167`・`213-224`、`ghost_call.rs:138-150`・`290`、メニューは `crates/areka/src/menu/call_ghost_frame.rs:46-51`）。切り替えの入口は、インストールの上書きと更新の後の読み直しが「同じフォルダへの切り替え」として使う手段でもある（`crates/areka/src/install/overwrite.rs:104-112`・`update/desk.rs:193-204`）。
- **UI スレッドは起こされたときだけ回る**。別のスレッドは `areka_actor::delivered()`（`crates/areka-actor/src/delivery.rs:30`）で次の刻みを起こし、期限は `TickWaker::wake_at`（`crates/wintf/src/ecs/world/tick_waker.rs:46`）で預ける。預かるのは最も早い 1 つだけで、鳴ったら消える。
- **行数の縛り**: `steady.rs` 924・`runtime.rs` 885・`main.rs` 703・`ghost_session.rs` 717。足す論理は新しいファイルへ置き、これらへは呼び出しの 1〜数行だけを足す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph GhostThreads
        Kanade[kanade]
        Dispatcher[dispatcher]
        Gate[SeatGate]
    end
    subgraph Shared
        Board[Board in one mutex]
    end
    subgraph UiThread
        Director[ghost_swap director]
        Windows[ghost_swap windows]
        Entries[entry branches]
        Menu[ghost_swap menu frame]
    end
    subgraph Wintf
        Hidden[WindowHidden marker]
    end
    Kanade -->|StartTalk with kind| Dispatcher
    Dispatcher -->|admit and ended| Gate
    Gate --> Board
    Gate -->|delivered wake| Director
    Director --> Board
    Director -->|ReleaseHeld DropHeld| Dispatcher
    Director --> Windows
    Windows --> Hidden
    Entries --> Board
    Entries --> Director
    Menu --> Entries
```

**Architecture Integration**:

- **採る形**: 「1 つの錠の中の状態機械（`Board`）＋ゴーストごとの門（`SeatGate`）＋UI スレッドの進行役（director）」。順番の判断は全部 `Board` の中で、錠を取った順に決まる。窓の操作と dispatcher への「放す・捨てる」は、判断を錠の中で確定させた後に UI スレッドが行う。
- **責務の分け方**:
  - `Board` は純粋な状態機械（World も窓もスレッドも知らない・時刻は引数）。順番・占有・予約の規則はここだけに在る。
  - `SeatGate` はゴーストのスレッドから `Board` を引く薄い口。
  - director は `Board` の決めを窓と dispatcher へ写すだけで、順番を自分で決めない。
  - 入口の枝（切り替え・「呼ぶ」・終了・宛先）は、今の入口の関数の中の短い分かれ道として置き、名前の解き方などの今の決まりを二重に持たない。
- **守る今の形**: 席の表・起こす手順・降ろす手順・記憶の書き手・`SessionHooks`／`BodySystems` の口の束・「席を据える所が預かり物を席へ移す」形（`ghost_seats.rs:246` の `bind_pending_switch_lines` と同じ形で門の鍵を移す）。
- **新しい部品の理由**: 門は「開始と完了を順に見る唯一の所」＝dispatcher に置く。`Board` を席の表と別の共有物にするのは、開始の判断がゴーストのスレッドで要り、UI スレッドの World を待てないため。`WindowHidden` は、生成のときから隠す・位置の書き手と独立に保つ、の 2 つを `WindowPos` の旗では満たせないため。
- **steering との整合**: 1 フレーム遅らせる解を取らない／dola の時刻と差し込める「今」／ログ無しの失敗経路を作らない／終了は正規の道／1 ファイル 1,000 行／依存を足さない。

### 決め a: 門の置き場と、門を通る開始

**門は dispatcher の `on_start` の入口に置く**（`dispatcher.rs:283`）。dispatcher は開始（`Start`）と完了（`Done`）を同じ inbox で順に受ける唯一の所なので、「そのゴーストが今再生中か」を取り違えずに門へ伝えられる。start-relay の位置に置くと完了を別の線で汲むことになり、開始と完了の前後が門から見えなくなる。

門の答えは `Pass`（今の道でそのまま再生する）か `Hold`（開始を dispatcher が持つ）の 2 つ。振り分けは `Board::admit` の表のとおり。

| 交代モード | 開始を出したゴースト | 開始の種類・状況 | 答え |
|---|---|---|---|
| 切・全員の終了の最中 | 誰でも | すべて | `Pass` |
| 入 | 止まりかけ（1 体の終了を受け付けた後） | すべて | `Pass`（別れの台詞を持たない） |
| 入 | 誰でも | 0 文字の台本 | `Pass`（占有を始めない・表示を替えない） |
| 入 | 隠れている・席に結ぶ前 | すべて（きっかけを問わない） | `Hold`・待ち行列の末尾（5.2・6.5） |
| 入 | 表示中 | `Replacing`（今のトークを置き換える扱い） | `Pass`（5.7・5.11）。自分の順番待ちの台本が在れば、それは置き換えられたものとして外す |
| 入 | 表示中 | `WhenIdle` で、待ち行列が空・切り替えの予約も無い（起動の途中の相手への予約は、無いのと同じに数える） | `Pass`（普通のモードと同じ） |
| 入 | 表示中 | `WhenIdle` で、待ち行列か、起動を終えた相手への切り替えの予約が在る | `Hold`・待ち行列の末尾（5.6） |

- **開始の種類は kanade が押す**。`StartTalk` に `kind: StartKind` を足し、kanade が 2 か所で `WhenIdle` を押す: 話していないときの返事のうち `value_replaces_active_talk` が偽の出どころ（今は `OnSecondChange` と倍率の 2 語・`steady.rs:796-799` の腕）と、1 体の中の列の先頭（`wait_queue.rs:66-88`）。ほかは既定の `Replacing`。種類を運行表の述語から導くので、「置き換える扱い」の定義は今の 1 か所のまま。
- **「届いた順」は、開始が門に着いて錠を取った順**（要件ディスカッションから回った B1 の決め）。どのゴーストの開始も同じ錠の中で待ち行列の末尾へ入るので、ゴーストをまたぐ全順序になる。表示中のゴースト自身の「後で再生する扱い」の台本は、kanade の 1 体の中の列に入った時点ではなく、今のトークが終わって kanade が始めようとした時点で並ぶ。列に入った時点で場所を取る形は、まだ門に渡っていない台本の予約を待ち行列に持つことになり、kanade が列を捨てる場面（終了・切り替えの始まり・`post_settle.rs:134-137`）で宙に浮く予約が生まれるので採らない。
- **1 体 1 本**（5.8）: kanade の再生の枠は 1 つで、持っている間は NOTIFY なので次の返事は生まれない。別のイベントの返事で kanade が枠を置き換えたとき（止めそこねた 1 件）は、新しい開始が同じ場所で古い開始と入れ替わる（待ち行列の順は動かさない・記録を残す）。

**R1（切れ目から切り替えまでの間）に穴が残らない理由**: 表示の切り替えを決めるのは kanade の「切れ目に達した」返事ではなく、`Board` が持つ「表示中のゴーストは再生中か」である。この値は、そのゴーストの dispatcher が `admit`（通した時）と `ended`（完了を受けた時）で、順番の判断と同じ錠の中で書く。表示中のゴーストの次の開始は必ず `admit` を通るので、起こりうるのは次の 2 つだけになる。

1. 開始の `admit` が先に錠を取る → 表示中のゴーストは再生中になり、進行役の `take_turn` は切り替えない。
2. 進行役の `take_turn` が先に錠を取る → 表示中のゴーストはその場で入れ替わる。前のゴーストの開始は「隠れているゴーストの開始」として持たれる。

「切り替えを決めた後に、前のゴーストのトークが始まる」並びは状態の上で作れない。どちらの場合も出来事を遅らせていない。切れ目の見張り（kanade に 1 つ）を使わないので、着替え・読み直し・「呼ぶ」と見張りを取り合うことも無い（B2）。

### 決め b: 占有の数え方と、切れた時に進行役を起こす物

- `Board` はゴーストごとに「再生中のトークの番号」と「最後に再生が終わった時刻」を持つ。`ended` が再生中を外して時刻を書く。占有の終わりは「再生中でない」かつ「終わった時刻＋15 秒 ≦ 今」。15 秒は `Board` の定数 `OCCUPANCY: TimeSpan`（値は実機で確かめる）。
- 置き換えのトーク（`Replacing` の `Pass`）は再生中の番号を書き換えるので、占有はその新しいトークの終わりから数え直しになる（5.12）。選択肢の答えを待つ間は再生機が完了を出さない（`crates/areka-sakura/src/drive.rs:372-374`）ので、再生中のまま＝占有は終わらない。待った長さで打ち切る所は無い（5.9）。
- 0 文字の台本は再生中にせず、時刻も書かない（毎秒 0 文字の返事を返す SHIORI が占有を延ばし続けない）。再生中のトークを 0 文字の台本が置き換えたときだけ、その時点を終わりの時刻として書く。
- 再生中のトークが在るゴーストの開始を `Hold` にするときも、その時点で再生中を外して終わりの時刻を書く。dispatcher は答えに関わらず先に今のトークを閉じ、古い完了では `ended` を呼ばないので、外せるのは `admit` だけである（外さないと、そのゴーストがいつまでも「再生中」に見えて番が止まる）。
- **起動の途中の相手への予約は、まだ番が来ない**（4.5・7.5）: 実行系を起こす呼び出しは kanade へ起動を頼んだ所で返り、SHIORI の読み込みと `OnBoot` の返事は別のスレッドで後から届く。シェルは最初の `\s` まで見えない。そのため `Board` は鍵ごとに「起動を終えたか」（`booted`）を持ち、次のどちらかで立てる: ⑴ その鍵が 0 文字でない台本の開始を門へ渡した時（`admit`。起動の台本は隠れている間 `Hold` になり、門が進行役を起こす）。⑵ kanade の「起動の台詞を終えた」知らせ `BootTalkEnded` が届いた時（`OnBoot` が台本を返さないゴースト）。起動の途中に入った切替が中止されると `BootTalkEnded` は来ないので、`ChangeCancelled` でも立てる（理由が `Rejected`＝起動の途中の席が切替の要求を受けなかった時は除く。起動は続き、`BootTalkEnded` が後から届く）。⑵ は `ghost_swap::boot_ended` が受けて進行役を起こす。
  - 立つまでの間、予約が在っても `turn_due` は `Idle` を返す（時間で見直さない）。待ち行列の台本は予約を追い越さずに待つ（7.2）。表示中のゴーストの `WhenIdle` は、待ち行列が空なら持たずに通す（相手の起動が長くても、表示中のゴーストは普段どおり話せる）。待ち行列に台本が在る間は今の決めのまま後ろに並ぶ（待つ長さの上限は SHIORI の読み込みと応答の打ち切り＝`LOAD_ACK_TIMEOUT` 30 秒・`REQUEST_TIMEOUT` 60 秒で、打ち切られれば下のとおり予約が外れる）。
  - 相手の SHIORI が起動の途中で止まると、鍵が退いて予約も外れ、表示中のゴーストは出たままになる（「呼ぶ」は相手の席ごと降りる・切り替えは相手の席に既定のゴーストが隠れたまま起きる）。
  - 起こしたばかりの相手だけでなく、起動の並びや同じ席での起こし直しで起動の途中に在る席も、同じ印で待つ。
- 時刻は dola の `TimePoint`／`TimeSpan`。「今」は `areka_runtime::talk_clock::TalkClock`（`talk_clock.rs:14-28`・本番は `dola::now`）から読み、門と進行役が同じ時計を使う。テストは時計を差し替えて進める。`Instant` は使わない。
- **起こす物**: 進行役は、待ち行列に台本が在って占有の終わりが先のとき、`TickWaker::wake_at(占有の終わり)` を預ける（走るたびに預け直す＝`balloon_visibility_phase.rs:121-133` と同じ作法）。毎フレームの見張りは置かない。予約の相手の起動の待ちにも期限を預けない（起動の台本は門が、台本なしの起動の終わりは `boot_ended` が起こす）。門は、`Board` を「進行役の番」に変えたとき（再生が終わった等）と、開始を `Hold` にしたとき（種類を問わず、番が変わらなくても。持ち主の操作と待ち合う開始を進行役が捨てるため）に、`areka_actor::delivered()` で次の刻みを 1 回起こす。
- 表示の切り替えが 4.7 の操作で塞がっている間だけ、`wake_after(100 ms)` を預け直して見直す。塞がりはどれも UI スレッドの刻みの中で解けるが、同じ刻みの中で進行役が先に走ると「塞がっている」と読んだまま次の刻みが起きないので、番が来ていて塞がっているときに限って預ける（番が来ていない間は預けない）。

### 決め c: 窓の隠し方・出し方（R12）

**隠す口は wintf の新しい印 `WindowHidden`**。窓の entity に付いている間、その HWND は隠れている。

- 生成: `WindowHidden` の付いた窓は、スタイルから `WS_VISIBLE` を外して作り、生成の後の `ShowWindow` を呼ばない（`window_factory.rs:130-133` が `StayOnTop`・`ShowWithoutActivation` を読むのと同じ所で読む）。隠した状態で起こす席（1.5・7.4・8.6）の窓が 1 フレームも出ない。
- 付けた時: 表示の旗だけの指令（`SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE`）を今の指令の列へ積む。
- 外した時: `SWP_SHOWWINDOW` と同じ 4 つの旗の指令を積み、組の宣言を持つ窓へ `ReassertZOrder` を入れる（`zorder_pair_establish.rs:221-224` が「再表示」として予告している入れ手）。前面は取らない（隠す窓が前面のときだけ、出す側へ渡す＝`WindowHidden` の節）。
- `WindowPos` の旗（`hide_window`・`show_window`）を使わない理由: 生成のときに効かない／位置の書き込みのたびに付いて回る旗で、見え方という状態を表さない／位置の書き手と同じ部品を取り合う。

席の水準では `ghost_swap::windows::sync_seat(world, seat)` が、`Board` の今の状態に合わせてその席の窓へ印を付け外しする（何度呼んでも同じ）。呼ぶ所は 4 つ: 席を据えた時（`put_session`）・窓を作った直後（`ghost_session.rs:261` の隣）・スコープの窓が増減した時（`hooks.rs:118-121`）・進行役が表示を替えた時。窓を作り直す道（読み直し・異常の後の既定のゴースト）も同じ所を通るので、隠れている席は隠れたまま起きる。

隠している間に起きること（今のコードの事実と、足す手当て）:

| 観点 | 今の作り | 交代モードでの帰結・手当て |
|---|---|---|
| DPI の追従 | `WM_DPICHANGED` と画面の構成の変わりの処理は窓の見え方を見ない（`window_proc/window_pos.rs:333`・`392-394`、`layout/systems/monitor_systems.rs:184-224`、`areka-runtime/src/frame/dpi.rs:294`） | 手当てなし。隠した窓へ OS が `WM_DPICHANGED` を届けるかは実機で確かめる（届かなくても、画面の構成の変わりの道が全部の窓の DPI を引き直す） |
| 位置 | 位置の正本は `WindowPos`。配置は隠れている間も同じ道で書き、表示の旗を付けない（`follow/window_move.rs:672-696`）。出すときは位置を動かさない指令 | 出す側は自分の位置に出る（4.4・2.3・9.2） |
| 重なりの順 | 直しは頼みが在るときだけ。見えない窓は実測に現れない | 維持の系に見送りの理由 `Hidden` を 1 つ足し、隠れている窓の頼みは記録して落とす。出した時に頼みを入れ直す。常に手前の帯は見え方に依らない（`window_band.rs:111-134`） |
| SERIKO・毎フレームの相 | 刻み役は無条件に回る（`areka-runtime/src/lib.rs:712-720`） | 手当てなし（隠れている間も普通のモードと同じに持つ） |
| タスクバー | ゴーストの窓は `WS_EX_TOOLWINDOW` | 手当てなし（2.4） |
| バルーンの知らせ | 時間切れは表示の層の見え方で判断 | 窓を隠すことでは出ない（2.5）。隠す時にその席のバルーンを畳み、畳んだことの知らせ（`OnBalloonTimeout`・`OnBalloonClose`）は送らない。隠れている間はバルーンが出ていないので、時間切れの知らせも起きない（バルーンの知らせは画面のイベント＝3.4）。出し直しはいつも空のバルーンから始まる |
| マウスの出入り | 窓を隠すと窓の外へ出た知らせが出て `OnMouseLeave` になる | 隠す前に席の `MouseWiring` を閉じ、出した後に開く。閉じている間の知らせは記録して捨てる（2.5・3.4） |
| クリック透過の見張り | 隠れた窓も当たりを見るが、イベントは作らない（`clickthrough/controller.rs:119-195`） | 手当てなし |

表示の切り替えは、隠す側の印を付け、出す側の印を外すことを、進行役の同じ呼び出しの中で行う。既に起きている相手には用意の待ちが無い。起きていない相手（7.4・7.6）は隠した状態で起こし、起動の台本が門に届くか、台本なしで起動を終えてから替えるので、それまで表示中のゴーストは出たまま（4.5・決め b）。

### 決め d: イベントを止める所（R14）

**隠れているゴーストへの画面のイベント**（3.4）: 隠れた HWND へ OS はマウス・投げ込みの知らせを出さず、メニューも選択肢もアンカーも窓からしか起きない。残るのは隠した瞬間の出入りの知らせだけで、上の `MouseWiring` の閉じで止める。

**台本が順番待ちの隠れているゴーストへの、時刻のほかのイベント**（3.6）: 判定は 1 つの問い `ghost_swap::withholds_events(world, seat)`（交代モードが入・その席が表示中でない・その席の台本が待ち行列に在る）。UI スレッドの送り手のうち、隠れているゴーストへ届きうる所だけで問う。

| 送り手 | 場所 | 止めた時 |
|---|---|---|
| ほかのゴーストの知らせ・`OnGhostCallComplete` | `other_ghost_notice::send_get`（`other_ghost_notice.rs:76-113`・この種の知らせの唯一の送り口） | 送らず `ghost_swap_event_withheld` を記録 |
| MCP の `sakurascript`・`raise_event`（名前で宛てたもの） | `mcp/mod.rs` の振り分け（`89-104` の宛先の解決の直後） | `NG:` と今ある文言 `the ghost cannot accept a script now`（`mcp/sakurascript.rs:14`）で答え、記録 |
| 倍率の変わりの知らせ | `areka-runtime/src/frame/scale_notice.rs:52-66`。`SessionHooks` に口 `events_withheld` を 1 つ足して問う | 表は書き、イベントは送らず記録 |
| バルーンの時間切れ | kanade の今の判断（`balloon_events.rs:224-227`） | `balloon_event_not_sent` が今のまま残る |
| 時刻のイベント | 実行系の中の時計 | 止めない。持っている間は NOTIFY・Reference3＝0（3.3） |
| そのゴースト自身が頼んだ操作の続き（更新・インストールの `OnUpdate*`・`OnInstall*`、着替えの後の `OnShellChanged`・`OnBalloonChange`、SHIORI 自身の post） | `update/worker.rs`・`update/desk.rs`・`install/desk.rs`・`frame/switch.rs`・`HostPost` | 止めない。外から宛てられたイベントではなく、返事を待つ手続きの途中なので、止めると操作が終わらない。操作の間は番が塞がり、受け付けで待ちを捨てる（4.7・決め e）ので、待っている間に届くのは操作の最中に交代モードへ入った時だけ |

止めている間のイベントは溜めず、後から送らない。MCP の読むだけの道具（`get_status`・`get_property`・`dump_*`・`get_active_ghost_list`）はイベントでないので止めない（6.4）。止めそこねた 1 件が返事の台本を生んでも、門が同じ場所で入れ替えるので順番は崩れない。

### 決め e: 入口の枝

| 入口 | 場所 | 交代モードの間の枝 |
|---|---|---|
| 席を持たない注文の宛先 | `ghost_seats.rs:108-113` | 表示中の席を返す。無ければ今の決まり（6.2・6.6） |
| 後始末が名前を読む席 | `ghost_seats_shutdown.rs:54-59` | 終わりを起こした席 → 表示中の席 → 起きた順の先頭 |
| MCP の `ghost_name` の省略 | `mcp/resolve.rs:216` | 表示中の席のゴーストを返す（6.3）。一覧は変えない（6.4） |
| 切り替え（別のゴーストへ） | `ghost_switch_entry.rs:163-167`・`213-224`・`227` | 特別な名前の候補から隠れているゴーストを外さない（7.3）。相手がほかの席で動いていれば、断らずに表示の切り替えを予約する（7.1）。相手が起きていなければ、「呼ぶ」の起こす手順で隠した状態で起こしてから予約する（7.4）。kanade へ切替の要求を送らない |
| 切り替え（同じゴーストへ＝読み直しの手段） | 同上 | 枝に入らない。普通のモードの道のまま、その席で降ろして起こし直す（インストールの上書き・更新の後の読み直し） |
| 「呼ぶ」 | `ghost_call.rs:138-150`・`290`、`ghost_call_progress.rs:173-196`、`menu/call_ghost_frame.rs:46-51` | 相手が隠れて動いていれば、断らずに表示の切り替えを予約する（7.7）。起きていなければ普通の手順とイベントで起こし（隠した状態）、起こした直後に表示の切り替えを予約する（7.6。番が来るのは相手が起動の台本を返すか起動を終えてから）。`random`・`sequential` の候補は呼ぶ側のほかの全部（7.3）。メニューは隠れているゴーストを選べる形で出す（7.8） |
| 全員の終了 | `seat_closing.rs:132`（「すべて終了」・タスクバーの閉じる）・`177`（OS のセッションの終了） | 終了の指示を送る前に `ghost_swap::suspend` を呼ぶ: 門を「全部通す」にし、待ち行列の台本を全部捨てて記録する（R15）。別れの台詞を再生するのは表示中のゴーストだけ。隠れているゴーストは窓を出さず、終了のイベントを通知で送って、返った台本は再生しない |
| 1 体の終了 | `seat_closing.rs:76-112`（`request_close`） | 終了の指示を送る前に `ghost_swap::mark_closing` を呼ぶ: その席を「止まりかけ」にし、その席の持っている開始を捨てて記録する。止まりかけの席の開始はいつも通り、表示中の席が止まりかけの間は表示を替えない（8.1・8.4）。席が降りた時に下の「席が居なくなった」が次の 1 体を出す |
| トークの完了を待つ操作を席で受け付けた（隠れている席も） | 着替え（`shell_balloon_switch.rs`）・読み直し（`reload.rs`）・同じゴーストへの切り替え（`ghost_switch_entry.rs`）・「呼ぶ」（`ghost_call.rs`）の受け付けの所 | `ghost_swap::drop_own_held` を呼ぶ: その席の持っている開始を捨てて記録する（`reason="operation_started"`）。kanade は中断の完了で定常へ戻り、切れ目の見張りと保留は今の決まりのまま進む。捨てないと、操作は持っている開始の完了を待ち、進行役は操作の終わりを待って、どちらも進まなくなる |
| 席が居なくなった | 席の消し方の登録（`ghost_seats.rs:281-294`） | 表示中の席だったら、切り替え・「呼ぶ」の予約の相手、無ければ待ち行列の先頭の持ち主、無ければ起きた順の先頭を表示中にする（8.4・8.7）。予約の相手が起動の途中なら、相手は出しても最初の台本まで見えないので、起動を終えているゴーストを 8.4 の順（待ち行列の先頭の持ち主、無ければ起きた順の先頭）で選んで出す。このとき台本は放さず、予約を残す（相手が起動を終えた所で、待ち行列より先に相手へ替わる。間に出たゴーストの待っている台本は、その後に届いた順で出る）。起動を終えているゴーストがほかに居なければ、相手をそのまま表示中にして予約を済ませる。どの席でも、降りたその場で先に `Board::vacate` を呼んで台本と予約を外す（5.10）。実行系の後始末は背景のスレッドで後から終わるので、門が落ちるのを待つと、降りた席を次の 1 体に選びうる |
| 起動 | `main.rs:251-262` | 記憶を読んで交代モードを据えてから 1 体目を起こす。交代モードの間に最初に席へ結ばれたゴーストが表示中になり、並びの残りは今の手順のまま起きて隠れる（1.5） |

- **切り替え・「呼ぶ」の予約は待ち行列より先**（7.2）。`Board` は予約を 1 つ持ち、表示中のゴーストが再生中でなくなった時点（＝トークの切れ目）で進行役が替える。占有の 15 秒は待たない。相手が起動の途中なら、起動の台本が届くか起動を終えるまで番は来ない（決め b）。番の来うる予約が在る間、表示中のゴーストの `WhenIdle` の開始は持たれる。
- 予約で表示中になった相手が自分の台本を待ち行列に持っていれば、表示の切り替えと同時にその台本を再生する。持っていなければ、切り替えの時点を「再生の終わり」とみなして占有の時間を数える（待ち行列の先頭に直ちに替えられて一瞬で消えないため）。要件 7.2 に同じ決めを書いてある。
- **R15（全員の終了）の順**: ⑴ `suspend` が錠の中でモードを「全員の終了の最中」にし、持っている開始の一覧を取り出す。⑵ 進行役が各 dispatcher へ `DropHeld` を送る。dispatcher は持っている開始を捨て、kanade へ「中断で終わった」完了を送る。⑶ 今の道が終了の指示を送る。kanade に ⑵ と ⑶ がどちらの順で着いても終了は進む（完了が先なら定常から即・指示が先なら保留が完了で消化される＝`steady.rs:847-861`・`871-881`）。⑶ の指示は席で分ける: 表示中の席へは今の握手の道（`OnCloseAll`・`OnClose` の GET と別れの台詞）、隠れている席へは握手をしない降ろしの道を、終了の理由を「すべて」にして使う（`OnCloseAll` と `OnClose` が NOTIFY で届き、返事の台本は再生しない。今、マウスの結線の無い席と OS のセッションの終了が使っている道＝`seat_closing.rs:364-387`・`schedule/close_all.rs:45-60`）。隠れていた窓は出さない。終了が体数ぶん長引かず、見えるのは表示中のゴーストの別れだけになる（8.2）。OS のセッションの終了は今の道のまま（全員が通知）。
- **異常**（8.6）: 今の振り分け（`seat_closing.rs:230-253`）を変えない。その席に既定のゴーストが起きるときは席が残るので、表示中の席なら表示中のまま、隠れていた席なら隠れたまま起き、起動の台本は門が待ち行列へ入れる。席が降りるときは上の「席が居なくなった」の枝が次の 1 体を出す。

### 決め f: メニューの枠と記憶

- **枠**: `Frame::GhostSwap` を 1 つ足す（15 番目）。並びは「他のゴーストを呼ぶ」の次（ゴーストの出し方に関わる項目をまとめる）。文言は「交代モード」で、SHIORI の資源名は持たない。項目は印つきの 1 つ（`MenuItem::checked`＝`Some(入っているか)`）で、選ぶと `ghost_swap::toggle(world, ctx.seat)` を呼ぶ。印は WinUI3 と Win32 の両方の道が今の作りで描く。
- **記憶**: 記憶の鍵 `PersistKey::GhostSwapMode`（正規名 `areka.ghost_swap.mode`・App の範囲・値は入＝`on`／切＝空文字）。起動のとき、アクターの前の直読み（`boot_resolve.rs:358-371` と同じ `load_scope`）で読む。入り切りのたびに、App の範囲の書き手の席の送り口で書く（`crates/areka/src/roots/edit.rs:293-303` と同じ道）。
- **読み取りだけの起動**: 書き込みは記憶の置き場の書き手が 1 か所で留める（`areka-sylphya/src/store/write.rs:89-91`）ので、入り切りは走っている間だけ効き、記憶には残らない（1.6）。

### 名前の表

語幹は `ghost_swap`。利用者向けの呼び名は「交代モード」。

| 物 | 名前 |
|---|---|
| 本体のモジュール | `areka_session::ghost_swap`（`board`・`gate`・`director`・`windows`・`handover`・`memory`） |
| 記録の `event` | `ghost_swap_entered`・`ghost_swap_left`・`ghost_swap_queued`・`ghost_swap_released`・`ghost_swap_dropped`・`ghost_swap_superseded`・`ghost_swap_switched`・`ghost_swap_switch_reserved`・`ghost_swap_switch_refused`・`ghost_swap_turn_blocked`・`ghost_swap_event_withheld`・`ghost_swap_suspended`・`ghost_swap_release_undelivered`・`ghost_swap_seat_kept_shown`・`ghost_swap_remembered`・`ghost_swap_memory_unknown`・`ghost_swap_memory_unused`・`ghost_swap_memory_unwritten`（文の頭は `[ghost_swap]`） |
| メニュー | `Frame::GhostSwap`・`crates/areka/src/menu/ghost_swap_frame.rs` |
| 記憶の鍵 | `PersistKey::GhostSwapMode`／`areka.ghost_swap.mode` |
| 交代モードを知らない汎用の口 | `areka_ghost::talk_gate`（`TalkGate`・`Admission`）・`areka_talk::StartKind`・`wintf::ecs::WindowHidden` |

汎用の口に語幹を付けないのは、それらが交代モードの外でも意味を持つ部品だからである。語幹 `ghost_swap` は、今ある `ghost_switch`（SHIORI を降ろして入れ替える）・`ghost_call`（呼ぶ）と同じ頭で並び、`git grep ghost_swap` で交代モードだけが引ける（`swap` 単独は `SwapChain` などと、`rotation` は描画の回転と字面が重なるので採らない）。`ghost_switch` と 1 語違いなので、「switch は降ろして入れ替える・swap は表示だけ入れ替える」と読み分ける。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 時刻 | dola（`TimePoint`・`TimeSpan`・`dola::now`） | 占有の時刻 | `TalkClock` 経由で差し込む |
| UI スレッドの起こし | wintf `TickWaker`・`areka_actor::delivered` | 期限と門からの知らせ | 今ある口 |
| 窓 | wintf（`SetWindowPosCommand`・新しい印 `WindowHidden`） | 隠す・出す | 束縛の追加なし |
| 記憶 | areka-sylphya（`PersistKey`・鍵の表） | 入り切り | 行を 1 つ足す |
| 依存 | 追加なし | — | `Cargo.toml`・`Cargo.lock` に触れない |

## File Structure Plan

### Directory Structure

```
crates/areka-talk/src/
└── lib.rs                         # StartKind と StartTalk.kind を足す

crates/areka-kanade/src/schedule/
├── start_kind.rs                  # 新: 返事の出どころから開始の種類を決めて押す
├── steady.rs                      # 話していないときの返事の腕で押す（1 行）
└── wait_queue.rs                  # 列の先頭の開始に WhenIdle を押す（1 行）

crates/areka-ghost/src/
├── talk_gate.rs                   # 新: 門の口（TalkGate・Admission）
├── dispatcher_hold.rs             # 新: 持つ・放す・捨てる・入れ替えの扱い
├── dispatcher.rs                  # DispatcherMsg に ReleaseHeld・DropHeld、on_start／on_done／on_close から呼ぶ
├── runtime_gate.rs                # 新: 派生の入口 boot_with_gate（runtime.rs は 885 行なので足さない）
└── runtime.rs                     # boot_with_balloon が門なしで共通の中身を呼ぶ形へ（行は増やさない）

crates/areka-sakura/src/
└── drive.rs                       # StartTalk の欄を書き下ろして受ける所（249-257）に kind を足す

crates/wintf/src/
├── ecs/window/window_hidden.rs    # 新: 印 WindowHidden と、付け外しを指令へ写す系
├── ecs/window/zorder_pair.rs      # SkipReason::Hidden
├── ecs/window/zorder_pair_diag.rs # 見送りの理由の語 hidden
├── ecs/window/zorder_pair_maintain.rs  # 隠れている窓の頼みを見送る枝
└── runtime/window_factory.rs      # 印が在れば WS_VISIBLE を外し、ShowWindow を呼ばない

crates/areka-input/src/
├── lib.rs                         # MouseWiring の閉じ開け（send_mouse の入口で見る）
└── user_break.rs                  # 席のバルーンを、kanade へ知らせずに畳む口（今の「隠せ」の送り口だけを使う）

crates/areka-runtime/src/
├── session_hooks.rs               # 口 events_withheld
└── frame/scale_notice.rs          # 送る前に口を問う

crates/areka-session/src/ghost_swap/
├── mod.rs                         # 新: World の置き場 GhostSwap と公開の問い・操作
├── board.rs                       # 新: 純粋な状態機械（順番・占有・予約）
├── gate.rs                        # 新: SeatGate（TalkGate の実装）・鍵の発行・席への結び
├── director.rs                    # 新: UI スレッドの系（番を進める・期限・塞がり・放す／捨てる）
├── windows.rs                     # 新: 席の窓の印と MouseWiring を Board に合わせる
├── handover.rs                    # 新: 切り替え・「呼ぶ」の予約と、居なくなった後の選び
└── memory.rs                      # 新: 入り切りの記憶の読み書き

crates/areka/src/menu/
└── ghost_swap_frame.rs              # 新: 枠「交代モード」
```

テストは各ファイルの隣の `*_tests.rs` に置く（Testing Strategy）。

### Modified Files

- `crates/areka-session/src/lib.rs` — `pub mod ghost_swap;`。
- `crates/areka-session/src/ghost_session.rs` — `register_systems`（`56-62`）で `ghost_swap::install`、窓を作った直後（`261` の隣）で `windows::sync_seat`。
- `crates/areka-session/src/ghost_seats.rs` — `orderless_target_seat` の枝、`put_session`（`246` の隣）で門の鍵を席へ結ぶ、`install`（`281-294`）へ席の消し方を 1 つ登録。
- `crates/areka-session/src/ghost_seats_shutdown.rs` — `lead_seat` の枝。
- `crates/areka-session/src/runtime_boot.rs` — `boot_runtime`（`140`）で鍵を発行し、門つきで起こす。失敗を返す道で、預かった鍵を捨てる。
- `crates/areka-session/src/ghost_session_runtime.rs` — shiori だけの読み直し `rebuild_runtime_in_place`（`168`）が預かり物を直に結ぶ所（`189-190`）で、門の鍵も席へ結ぶ。
- `crates/areka-session/src/shell_balloon_switch.rs`・`reload.rs` — 受け付けの所で `ghost_swap::drop_own_held`。
- `crates/areka-session/src/hooks.rs` — `scope_windows_changed` で `sync_seat`、口 `events_withheld`。
- `crates/areka-session/src/seat_closing.rs` — `request_close_all`（`132`）と `begin_app_ending`（`177`）で `ghost_swap::suspend`、`request_close`（`76-112`）で `ghost_swap::mark_closing`。
- `crates/areka-session/src/ghost_switch_entry.rs`・`ghost_switch.rs` — 3 つの枝と `SwitchVerdict::DisplaySwitched`。
- `crates/areka-session/src/ghost_call.rs`・`ghost_call_progress.rs`・`seat_arrival.rs` — 「呼ぶ」の枝、起こす手順の用途（`CallPurpose`）、`CallVerdict::DisplaySwitched`、起き終わりの控え `ArrivalPending::Booted`。
- `crates/areka-session/src/ghost_switch_notice.rs` — `BootTalkEnded`・`ChangeCancelled` で `ghost_swap::boot_ended`。
- `crates/areka-session/src/boot_resolve.rs` — 記憶を読む 2 つの関数（`read_last`・`app_roots`）を `ghost_swap/memory.rs` から呼べる公開範囲に広げる。
- `crates/wintf/src/ecs/world/mod.rs` — `apply_window_hidden` を `UISetup` へ登録する。
- `crates/wintf/src/ecs/window/transition_diag.rs` — 表示の旗だけの指令の出どころの語 `window-hidden`。
- `crates/areka-session/src/other_ghost_notice.rs` — `send_get` で順番待ちの相手へ送らない。
- `crates/areka-session/src/alert.rs` — 記憶の鍵の語の 1 行。
- `crates/areka-sylphya/src/persist/mod.rs`・`crates/areka-sylphya/src/keytable.rs` — 鍵と行（`shell-balloon-scale-setting` と同じ 2 ファイル・別々の行）。
- `crates/areka/src/menu/mod.rs`・`captions.rs`・`call_ghost_frame.rs` — 枠と文言の行、呼ぶ枠の選べる形（`tasktray-icon` と `menu/mod.rs` を分け合う・別々の行）。
- `crates/areka/src/main.rs` — 記憶の読みと据え付け（`251` の前）、枠の登記（`420-432`）。
- `crates/areka/src/mcp/resolve.rs`・`mod.rs` — 省略の宛先と、順番待ちの相手への断り。
- `crates/areka/src/install/overwrite.rs` ほか — `SwitchVerdict`・`CallVerdict` の新しい腕を受ける網羅の `match`。席を持たない注文の上書きは、切替を頼んだ席を段 `Requested` が持つ（途中の入り切りで注文の宛先が替わっても、頼んだ席の切替を見続ける）。
- `dist/README.txt`・`doc/COMPAT_ARCHITECTURE.md` §8。
- 中身の意図を変えずに書き直すテスト: `StartTalk` の構造体の書き下ろし（30 か所）・枠の並びと数（`mod_registry_tests.rs`・`captions_tests.rs`・`reset_balloon_pos_frame_tests.rs:127`）・鍵の表の行数（`keytable_tests.rs:66-76`）・見送りの理由の一覧（`zorder_pair_record_tests.rs:47`）。

**同じウェーブとの重なり**: `menu/mod.rs` は `tasktray-icon` と、`persist/mod.rs`・`keytable.rs` は `shell-balloon-scale-setting` と重なる。どちらも列挙・表への行の追加で、相手の行と別の行に足す。メニューの結線は `tasktray-icon` の着地の後に書く。鍵の表の行数を固定する数字（`keytable_tests.rs` の 15）は両方の spec が同じ値へ書き換えうるので、後に着地する側が取り込みの後に数え直す。行数の見張りの例外表には触れない。

## System Flows

### 隠れているゴーストの台本が出てくるまで

```mermaid
sequenceDiagram
    participant KA as kanade A hidden
    participant DA as dispatcher A
    participant B as Board
    participant UI as director
    participant DD as dispatcher D displayed
    KA->>DA: StartTalk
    DA->>B: admit
    B-->>DA: Hold queued
    DA->>UI: delivered wake
    Note over KA: ticks become NOTIFY Reference3 0
    DD->>B: ended talk of D
    DD->>UI: delivered wake
    UI->>B: take_turn before lapse
    B-->>UI: wait until end plus 15s
    UI->>UI: wake_at deadline
    UI->>B: take_turn at deadline
    B-->>UI: switch D to A release talk
    UI->>UI: hide D windows show A windows
    UI->>DA: ReleaseHeld
    DA->>DA: play in A windows
```

表示中のゴーストが占有しておらず待ち行列も空なら、最初の `take_turn` がそのまま切り替えを返す（5.4）。`take_turn` が切り替えを返した時点で `Board` の表示中は A に替わっているので、その後に D が出す開始は持たれる。

### Board の状態

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> On: enter with displayed ghost
    On --> Off: leave releases all held
    On --> Suspended: suspend drops all held
    Off --> Suspended: suspend
    Suspended --> [*]
    state On {
        [*] --> Showing
        Showing --> Showing: admit Pass or Hold
        Showing --> Showing: ended sets rest time
        Showing --> Showing: take_turn switches displayed
    }
```

`Off` と `Suspended` では `admit` はいつも `Pass`。`Suspended` はアプリが終わるまで続く。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | メニューの項目と印 | ghost_swap_frame | `Frame::GhostSwap`・`MenuItem::checked` | 決め f |
| 1.2 | 入れる: 操作したゴーストを表示中に・ほかを隠し、隠す側の再生中のトークを中断 | ghost_swap mod・Board・windows | `toggle`・`Board::enter`（中断する一覧を返す）・`sync_seat` | 決め c |
| 1.3 | 切る: 全員を出し、待っていた台本を再生 | Board・director | `Board::leave`・`ReleaseHeld` | Board の状態 |
| 1.4 | 入り切りを覚える | memory | `PersistKey::GhostSwapMode` | 決め f |
| 1.5 | 覚えた状態で起動 | memory・gate・windows | `set_remembered`・`Board::bind`・`sync_seat` | 決め e |
| 1.6 | 読み取りだけでは書かない | memory | 記憶の置き場の書き手の留め | 決め f |
| 2.1 | 表示中の 1 体だけ窓を出す | windows・WindowHidden | `sync_seat` | 決め c |
| 2.2 | 起きているゴーストだけが対象 | Board | `bind` は席を据えた実行系だけ | 決め e |
| 2.3 | SHIORI・時計・記憶・位置を保つ | （変えない）・windows | 印の付け外しだけ | 決め c |
| 2.4 | タスクバーに出さない | （今の窓のスタイル） | `WS_EX_TOOLWINDOW` | 決め c |
| 2.5 | 隠す時にバルーンを畳み、隠すことを理由にしたイベントを送らない | windows・MouseWiring | `set_muted`・知らせを出さないバルーンの畳み | 決め c |
| 2.6 | 1 体だけなら普通に出す | Board | `bind`・`fill_vacancy` の不変条件 | 決め e |
| 3.1 | 時刻のイベントを同じ刻みで | （変えない） | 実行系の時計 | — |
| 3.2 | 待ちも再生も無ければ GET・Reference3＝1 | （kanade の今の作り） | `steady.rs:694-725` | 決め a |
| 3.3 | 返してから終わるまで NOTIFY・Reference3＝0 | dispatcher_hold | 開始を持つ | 決め a |
| 3.4 | 画面のイベントを隠れているゴーストへ送らない | WindowHidden・MouseWiring | OS の水準＋`set_muted` | 決め d |
| 3.5 | ほかのイベントは普通の決まりで・台本は待ち行列へ | Board | `admit` | 決め a・d |
| 3.6 | 順番待ちの相手へ時刻のほかを止める | ghost_swap mod・other_ghost_notice・mcp・scale_notice | `withholds_events` | 決め d |
| 3.7 | 表示の切り替えで周りへ知らせない | director | 知らせを送る所を持たない | 決め e |
| 4.1 | 番が来たら持ち主を出して再生 | Board・director・windows | `take_turn`・`ReleaseHeld` | 流れ 1 |
| 4.2 | SHIORI を降ろさない | director | 窓の印だけを替える | 流れ 1 |
| 4.3 | 起動・終了・切り替えのイベントを送らない | director・ghost_switch_entry | kanade へ切替の要求を送らない | 決め e |
| 4.4 | 自分の位置に出す | windows | 位置を動かさない指令 | 決め c |
| 4.5 | 用意ができるまで出したまま | Board・director・handover | 同じ呼び出しで隠す＋出す・起動の途中の相手への予約は番が来ない（`booted`） | 決め b・c |
| 4.6 | 最後に話したゴーストが出たまま | Board | 表示中は替える時だけ動く | — |
| 4.7 | 操作の間は替えない | director | `blocked` | 決め b |
| 5.1 | 1 本の待ち行列・受け取った順 | Board | `admit` の末尾への追加 | 決め a |
| 5.2 | 占有の間は末尾へ | Board | `admit` | 決め a |
| 5.3 | 占有が終わったら先頭を再生 | Board・director | `take_turn` | 流れ 1 |
| 5.4 | 占有も待ちも無ければ待たせない | Board・director | `take_turn` | 流れ 1 |
| 5.5 | 順を入れ替えない | Board | 末尾への追加・先頭からの取り出しだけ | 決め a |
| 5.6 | 表示中の `WhenIdle` も同じ列へ | Board・StartKind | `admit` | 決め a |
| 5.7 | 置き換える扱いはその場で | Board・StartKind | `admit` は `Pass` | 決め a |
| 5.8 | 時刻の返事は 1 体 1 本 | dispatcher_hold・Board | 持つ間は NOTIFY・同じ場所で入れ替え | 決め a |
| 5.9 | 選択肢の待ちで占有を終わらせない | Board | 再生中は完了まで | 決め b |
| 5.10 | 止まったゴーストの台本を外す | Board・handover | `retire`・`vacate` | 決め e |
| 5.11 | 表示中のトークを止めない | Board | 再生中は `take_turn` が替えない | 決め a |
| 5.12 | 置き換えで占有を数え直す | Board | `admit`・`ended` | 決め b |
| 6.1 | 表示中へは全部のイベント | （変えない） | — | — |
| 6.2 | 本体の操作の宛先 | ghost_seats・ghost_seats_shutdown | `orderless_target_seat`・`lead_seat` | 決め e |
| 6.3 | MCP の省略の宛先 | mcp resolve | `resolve` | 決め e |
| 6.4 | 一覧は全員 | （変えない） | `active` | — |
| 6.5 | 名前で隠れているゴーストへ | （変えない）・Board | `admit` | 決め a |
| 6.6 | 替わった後の宛先 | ghost_swap mod | `displayed_seat` をその都度読む | 決め e |
| 7.1 | 切り替えは切れ目で表示を替える | ghost_switch_entry・handover・Board | `request_handover` | 決め e |
| 7.2 | 切り替え・「呼ぶ」は待ち行列より先 | Board | 予約を先に見る | 決め e |
| 7.3 | 名前の解決に隠れているゴーストを入れる | ghost_switch_entry・ghost_call | 候補の絞りの枝 | 決め e |
| 7.4 | 起きていない切り替え先を起こす | handover・ghost_call_progress | `CallPurpose::GhostSwap` | 決め e |
| 7.5 | 見つからない・起こせない | ghost_switch_entry・ghost_call | 今の断りの記録・表示を替えない・席ができた後に止まった相手の予約は鍵と一緒に外れる | 決め b・Error Handling |
| 7.6 | 起きていない相手を呼ぶ | ghost_call_progress・handover | 起こした直後に予約 | 決め e |
| 7.7 | 隠れている相手を呼ぶ | ghost_call・handover | `CallVerdict::DisplaySwitched` | 決め e |
| 7.8 | 呼ぶ枠で選べる | call_ghost_frame | `enabled` の枝 | 決め e |
| 8.1 | 終了の操作は普通と同じ意味 | Board・seat_closing | 隠れている席も数える今の判定（`seat_closing.rs:90-108`）・`mark_closing`（別れの台詞を持たない・止まりかけの間は表示を替えない） | 決め e |
| 8.2 | 全員の終了を長引かせない | Board・seat_closing | `suspend` | 決め e |
| 8.3 | 残った台本を捨てて記録 | Board・director・dispatcher_hold | `suspend`・`DropHeld` | 決め e |
| 8.4 | 表示中だけが終わったら次を出す | handover・Board | `fill_vacancy` | 決め e |
| 8.5 | 中継のプロセスを残さない | （変えない） | 今の降ろしの道 | — |
| 8.6 | 異常は普通の決まり・隠れた席は隠れたまま | windows・gate | `sync_seat`・`bind` の付け替え | 決め e |
| 8.7 | 表示中が異常で降りたら次を出す | handover | `fill_vacancy` | 決め e |
| 9.1 | 並び・前回のゴースト・印は普通と同じ | （変えない） | 名簿 | — |
| 9.2 | ゴーストごとの記憶を変えない | （変えない） | — | 決め c |
| 10.1 | 切の間は今と同じ | Board・WindowHidden | `Off` はいつも `Pass`・印が付かない | — |
| 10.2 | 今のテストを落とさない | 全部 | 置き場が無ければ門なし | Testing |
| 11.1 | 説明書 | README | — | — |
| 11.2 | 裁量の表 | COMPAT §8 | — | — |
| 12.1 | 決定論テスト | Testing Strategy | — | — |
| 12.2 | 捨てる・断るは理由つきで記録 | Board・director・dispatcher_hold | Error Handling の表 | — |
| 12.3 | 切り替えと出し入れを欄つきで記録 | director・gate | `seat`・`ghost` の欄 | Monitoring |
| 12.4 | 1 フレーム遅らせない | Board | 錠の中で確定 | 決め a |
| 12.5 | 1,000 行 | File Structure Plan | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| StartKind | areka-talk・areka-kanade | 開始の種類を運ぶ | 5.6, 5.7 | `value_replaces_active_talk`（P0） | State |
| TalkGate・dispatcher_hold | areka-ghost | 開始を通す／持つ／放す／捨てる | 3.3, 5.8, 8.3 | dispatcher（P0） | Service, Event |
| WindowHidden | wintf | 窓を OS の水準で隠す | 2.1, 2.4, 4.4 | 指令の列・窓の生成（P0） | State |
| Board | areka-session ghost_swap | 順番・占有・予約の状態機械 | 5.1–5.12, 7.2, 8.2–8.4 | なし（純粋） | Service, State |
| SeatGate | areka-session ghost_swap | 門の実装と席への結び | 1.5, 2.2, 8.6 | Board（P0）・TalkClock（P0） | Service |
| director | areka-session ghost_swap | Board の決めを窓と dispatcher へ写す | 4.1–4.7, 3.7 | Board・windows（P0）・TickWaker（P1） | Batch |
| windows | areka-session ghost_swap | 席の窓の印とマウスの口 | 2.1, 2.5, 3.4 | WindowHidden・MouseWiring（P0） | Service |
| handover | areka-session ghost_swap | 切り替え・「呼ぶ」の予約と次の 1 体 | 7.1–7.8, 8.4, 8.7 | Board・ghost_call（P0） | Service |
| memory | areka-session ghost_swap | 入り切りの記憶 | 1.4–1.6 | areka-sylphya（P0） | State |
| ghost_swap_frame | areka menu | 入り切りの項目 | 1.1 | menu の登記（P0） | — |
| 入口の枝 | areka-session・areka | 宛先・終了・MCP | 6.2, 6.3, 3.6, 8.2 | ghost_swap の問い（P0） | — |

### areka-talk・areka-kanade

#### StartKind

| Field | Detail |
|-------|--------|
| Intent | 再生の開始が「置き換える扱い」か「話していないときだけ始まる」かを運ぶ |
| Requirements | 5.6, 5.7 |

**Responsibilities & Constraints**
- 決めるのは kanade、再生の層は運ぶだけで解釈しない。門だけが読む。
- 既定は `Replacing`。`WhenIdle` を押すのは 2 か所だけ。

**Contracts**: State [x]

```rust
/// 再生の開始の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartKind {
    /// 再生中のトークが在れば置き換える。
    #[default]
    Replacing,
    /// 話していないときにだけ始める（置き換えない出どころの返事・1 体の中の列の先頭）。
    WhenIdle,
}

pub struct StartTalk {
    pub talk_id: TalkId,
    pub script: String,
    pub origin: ScriptOrigin,
    pub strict: bool,
    pub meta: TalkMeta,
    pub kind: StartKind,
}
```

- Invariants: `WhenIdle` の開始は、kanade の枠が空のときにしか出ない。翻訳へ預けた開始も、預ける前に押した種類のまま出る（押すのは開始を作る所）。

**Implementation Notes**
- `schedule/start_kind.rs` に `of_reply(origin: &str) -> StartKind`（`value_replaces_active_talk` の否定）を置き、`steady.rs:796-799` の腕が呼ぶ。列の先頭（`wait_queue.rs` の `start_next`）は出どころを問わず `WhenIdle` を直に入れる。
- `StartTalk` を構造体の書き下ろしで作る所（本番は `schedule/boot.rs:284`、ほかはテスト）へ `kind` を足す。

### areka-ghost

#### TalkGate と dispatcher の「持つ」

| Field | Detail |
|-------|--------|
| Intent | 再生の開始を通すか持つかを外へ問い、持った開始を放す・捨てる |
| Requirements | 3.3, 5.8, 8.3, 12.2 |

**Responsibilities & Constraints**
- dispatcher は門の答えに従うだけで、順番を知らない。門が無い構築（`None`）は今と同じ動き。
- 持てる開始は 1 つ。持っている間に新しい開始が着いたら、古い開始は置き換えられたものとして落とす（kanade の枠は既に新しいトークになっている）。
- 再生中のトークが在る状態で開始が着いたら、門の答えに関わらず今までどおり先に閉じる（kanade が置き換えた後だから）。

**Contracts**: Service [x] / Event [x]

```rust
/// 再生の開始の門の答え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    Pass,
    Hold,
}

/// 再生の開始の門（dispatcher のスレッドから呼ばれる）。
pub trait TalkGate: Send {
    /// 開始を通すか持つかを決める。
    fn admit(&self, start: &StartTalk) -> Admission;
    /// 通した開始のトークが終わった（古いトークの遅れた完了では呼ばれない）。
    fn ended(&self, talk_id: TalkId);
}

pub enum DispatcherMsg {
    // 今の腕に加えて
    /// 持っている開始を再生する。`talk_id` が持っている開始と違えば記録して捨てる。
    ReleaseHeld { talk_id: TalkId },
    /// 持っている開始を捨て、kanade へ中断の完了を送る。`talk_id` が違えば記録して捨てる。
    DropHeld { talk_id: TalkId, reason: &'static str },
}

pub fn boot_with_gate(
    options: GhostBootOptions,
    kanade_stop: Option<Sender<KanadeNotice>>,
    origin: BootOrigin,
    shell: Option<&str>,
    balloon_dir: Option<&Path>,
    persist_failures: Option<Sender<areka_sylphya::PersistFailure>>,
    gate: Option<Box<dyn TalkGate>>,
) -> Result<GhostRuntime, GhostBootError>;
```

- Preconditions: 門は dispatcher を起こす時に渡す（後から差し込むと、起動の台本が門より先に着きうる）。
- Postconditions: `Hold` の開始は `ReleaseHeld`・`DropHeld`・新しい開始・`Close` のどれかで必ず手放される。`DropHeld` は `TalkDone { reason: Interrupted, quit_reserved: false }` を kanade へ送る。`Close` で手放すときは記録だけ残す（降ろしの最中）。
- Invariants: システム変数の写しと sink の `begin_talk` は放した時点で取る（今の `on_start` の後半をそのまま使う）。
- Ordering: `ReleaseHeld`・`DropHeld` は dispatcher の同じ inbox に並ぶ。

**Implementation Notes**
- 記録: `talk_start_held`・`talk_held_released`・`talk_held_dropped`（`reason`）・`talk_held_superseded`・古い指示の `talk_held_stale`。どれも `talk_id` と `ghost`（`start.meta.runner.name`）の欄を持つ。
- `boot_with_gate` と `spawn_dispatcher` は今の関数を残し、門つきの派生を足す（`boot_with_origin` → `boot_with_balloon` と同じ作法）。

### wintf

#### WindowHidden

| Field | Detail |
|-------|--------|
| Intent | 窓の entity に付いている間、その HWND を隠す |
| Requirements | 2.1, 2.4, 4.4 |

**Contracts**: State [x]

```rust
/// 付いている間、窓を OS の水準で隠す印。生成の前に付いていれば、隠した状態で作る。
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct WindowHidden;
```

- State model: 印あり＝隠れている／印なし＝出ている。反映は `Added<WindowHidden>`（ハンドルの在る窓）と印の外れを見る 1 つの系で、指令の列へ表示の旗だけの指令を積む。
- 出したとき、`KeepDirectlyAbove` を持つ窓へ `ReassertZOrder` を入れる。入れるのは、出す指令が OS に流れた後の次の回（同じ回だと、まだ見えていない窓を飛ばした並びで判断する）。窓を出す時刻は遅れない。
- 重なりの維持の系は、組のどちらかに印が在る頼みを `SkipReason::Hidden` で落とす（指令を積まない・記録 1 件）。

**Implementation Notes**
- 位置・大きさ・重なり・前面は変えない（`SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE`）。
- 例外は 1 つ: 隠す窓が前面の窓のときだけ、同じ回に出す組のキャラクターの窓の指令から `SWP_NOACTIVATE` を外し、前面を渡す。`SWP_NOACTIVATE` つきで隠した窓は前面のまま残り、見えない窓が Alt＋F4 などのキーを受け続けるためである（実機で確かめた＝`real-machine.md`）。ほかの窓が前面なら前面は動かない。
- Risks: 隠した窓への `WM_DPICHANGED` の届き方は OS の振る舞いで、コードからは決まらない（実機で確かめる）。

### areka-session ghost_swap

#### Board

| Field | Detail |
|-------|--------|
| Intent | 交代モードの順番・占有・予約を 1 つの錠の中で決める純粋な状態機械 |
| Requirements | 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 5.10, 5.11, 5.12, 7.2, 8.2, 8.3, 8.4, 2.6 |

**Responsibilities & Constraints**
- World・窓・スレッド・時計を知らない。時刻は引数で受ける。
- 交代モードが入で、席に結ばれたゴーストが 1 体でも居れば、表示中はちょうど 1 体。
- 再生中のトークの番号と終わった時刻は、交代モードが切の間も追う（トークの最中に交代モードへ入っても、表示中のゴーストの占有を正しく数えるため）。切の間に変わるのはこの 2 つの値だけで、答えはいつも `Pass`。
- 待ち行列は末尾への追加と先頭からの取り出しだけ。例外は次の 4 つで、どれも記録する: 持ち主が居なくなった台本を外す／1 体の終了を受け付けた席の台本を外す／完了を待つ操作を受け付けた席の台本を外す／切り替え・「呼ぶ」で表示中になった相手の台本を、その表示の切り替えと一緒に出す。

**Contracts**: Service [x] / State [x]

```rust
/// 実行系 1 つにつき 1 つの鍵。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct GateKey(u64);

pub(crate) enum Mode { Off, On, Suspended }

/// 進行役へ返す番。
pub(crate) enum Turn {
    /// することが無い。
    Idle,
    /// 表示中のゴーストが再生中（完了が起こす）。
    Playing,
    /// 占有の終わりを待つ（期限を預ける）。
    Until(TimePoint),
    /// 表示を替える。`release` が在ればその開始を放す。
    Switch { from: Option<GateKey>, to: GateKey, release: Option<TalkId>, cause: SwitchCause },
    /// 表示中のゴースト自身の順番待ちの台本を放す。
    PlayOwn { key: GateKey, talk_id: TalkId },
}

pub(crate) enum SwitchCause { Queue, GhostSwitch, GhostCall, Vacancy }

impl Board {
    pub(crate) fn enroll(&mut self) -> GateKey;
    /// 鍵を席へ結ぶ。その席の前の鍵は退かせ、表示中だった席なら表示中を引き継ぐ。
    pub(crate) fn bind(&mut self, key: GateKey, seat: GhostSeatId) -> Bound;
    /// 実行系が止まった（2 度目は何もしない）。表示中の席は動かさない。
    pub(crate) fn retire(&mut self, key: GateKey) -> Retired;
    /// 席が降りた。その席の鍵を退かせ、表示中の席だったら表示中を空ける。
    pub(crate) fn vacate(&mut self, seat: GhostSeatId) -> Retired;
    pub(crate) fn admit(&mut self, key: GateKey, start: &StartTalk, now: TimePoint) -> Admitted;
    pub(crate) fn ended(&mut self, key: GateKey, talk_id: TalkId, now: TimePoint) -> bool;
    /// 交代モードに入る。隠す側で再生中だったトークの一覧を返す（呼び手が中断する）。
    pub(crate) fn enter(&mut self, displayed: GateKey) -> Vec<(GateKey, TalkId)>;
    pub(crate) fn leave(&mut self) -> Vec<Held>;
    pub(crate) fn suspend(&mut self) -> Vec<Held>;
    /// 起動を終えた（`BootTalkEnded`・`ChangeCancelled`）。0 文字でない台本の `admit` でも同じ印が立つ。
    pub(crate) fn booted(&mut self, key: GateKey);
    /// 起動の途中で、まだ台本も渡していないか。
    pub(crate) fn is_booting(&self, key: GateKey) -> bool;
    /// 起動の途中の相手へは、`is_booting` が偽になるまで番が来ない。
    pub(crate) fn request_handover(&mut self, to: GateKey, cause: SwitchCause) -> Result<(), HandoverRefusal>;
    /// その鍵を「止まりかけ」にし、持っていた開始が在れば返す（呼び手が捨てて記録する）。
    pub(crate) fn mark_closing(&mut self, key: GateKey) -> Option<Held>;
    /// その鍵の持っている開始を待ち行列から外して返す（操作を受け付けた時）。
    pub(crate) fn drop_held(&mut self, key: GateKey) -> Option<Held>;
    /// 番が来ているか（錠の中の読みだけ）。
    pub(crate) fn turn_due(&self, now: TimePoint) -> Turn;
    /// 番を確定する（表示中・待ち行列・再生中を書き換える）。
    pub(crate) fn take_turn(&mut self, now: TimePoint) -> Turn;
    /// 表示中が居ないとき、予約の相手・待ち行列の先頭の持ち主・`boot_order`（起きた順）の先頭の順に選んで
    /// 表示中にする。予約の相手が起動の途中なら、起動を終えたゴーストを後ろの 2 つの順で選び、台本を放さず、
    /// 予約を残す。ほかに出せるゴーストが居なければ相手を出す。
    pub(crate) fn fill_vacancy(
        &mut self,
        boot_order: impl IntoIterator<Item = GateKey>,
        now: TimePoint,
    ) -> Turn;
}
```

- Preconditions: `take_turn` は、進行役が 4.7 の塞がりが無いと確かめた後にだけ呼ぶ。
- Postconditions:
  - `take_turn` が `Switch` を返した時点で、表示中は `to`、`release` のトークは「再生中」になっている。
  - `leave`・`suspend` は待ち行列を空にし、持っていた開始の一覧を届いた順で返す。
  - `retire` は、その鍵の順番待ちの台本・予約を外し、外した物を返す（呼び手が記録する）。表示中の席は動かさない（読み直し・同じ席での起こし直しは、古い鍵が退いてから新しい鍵が結ばれる順になるので、ここで表示中を空けると途中で別のゴーストが出る）。
  - 表示中を空けるのは `vacate`（席が降りた時）だけ。`suspend` の後も、入だったか・表示中の席・隠れている席の答えは変えない。
- Invariants: 「決め a」の表、「決め b」の占有の式。`ended` は、その鍵の再生中の番号と同じ番号のときだけ効く。止まりかけの鍵の `admit` はいつも `Pass`。表示中の鍵が止まりかけの間、`turn_due`・`take_turn` は `Switch` を返さない（席が降りた後の `fill_vacancy` が次を出す）。止まりかけは戻らない（その実行系が落ちるまで続く）。

##### State Management
- State model: `mode`（`Suspended` は入だったかを持つ）・`displayed: Option<GhostSeatId>`（席で覚える）・鍵ごとの `seat`／`playing: Option<TalkId>`／`rested_at: Option<TimePoint>`／`held: Option<(TalkId, StartKind)>`／`closing: bool`／`booted: bool`・`queue: VecDeque<GateKey>`・`handover: Option<(GateKey, SwitchCause)>`。
- Concurrency strategy: `Arc<Mutex<Board>>` 1 つ。錠の中で World・チャンネル・窓に触れない。錠を 2 つ重ねて取る所を作らない。

#### SeatGate と席への結び

| Field | Detail |
|-------|--------|
| Intent | ゴーストのスレッドから Board を引き、進行役を起こす |
| Requirements | 1.5, 2.2, 8.6 |

**Contracts**: Service [x]

```rust
pub(crate) struct SeatGate {
    board: Arc<Mutex<Board>>,
    key: GateKey,
    clock: TalkClock,
}
impl areka_ghost::TalkGate for SeatGate { /* admit・ended で錠を取り、番が変わるか、開始を持てば delivered() */ }

/// 実行系を起こす前に呼ぶ。置き場が無ければ `None`（門なしで起きる）。
pub(crate) fn enroll(world: &mut World) -> Option<Box<dyn areka_ghost::TalkGate>>;
/// 席を据える所から呼ぶ。預かった鍵をその席へ結び、窓を今の状態に合わせる。
pub(crate) fn bind_pending(world: &mut World, seat: GhostSeatId);
```

**Implementation Notes**
- 鍵は実行系を起こす前に発行し、席を据える所まで World に預ける（`switch_seat::hold_switch_lines`・`runtime_boot.rs:213` と同じ形）。結ぶ前の開始は「隠れているゴーストの開始」として持たれるので、起動の台本が門をすり抜けない。
- **結ぶ所は 2 つ**: 預かり物を席へ移す `bind_pending_switch_lines` を呼ぶ所と同じ 2 か所＝`put_session`（`ghost_seats.rs:246`）と、shiori だけの読み直し `rebuild_runtime_in_place`（`ghost_session_runtime.rs:189-190`）。後者を落とすと、読み直した実行系の開始が全部「席に結ぶ前」として持たれ、待ち行列が進まなくなる。
- **鍵の片付けは門の持ち主に結ぶ**: `SeatGate` が落ちる時（dispatcher が終わる時）に `Board::retire(key)` を呼ぶ。席を手がかりにしないので、起動の失敗・席に据えない降ろし・読み直しで降ろした古い実行系を 1 か所で覆う。外した台本と予約は `retire` の戻りから記録する（`reason="owner_stopped"`）。`boot_runtime` が失敗を返す道では、World に預けた鍵も捨てる。
- 窓の無い倒れ先の起動（`ghost_session.rs:482`）は門を持たせない。交代の相手に選ばず、今と同じに記録へ再生する。

#### director

| Field | Detail |
|-------|--------|
| Intent | Board の番を窓と dispatcher へ写す UI スレッドの系 |
| Requirements | 3.7, 4.1, 4.2, 4.3, 4.5, 4.6, 4.7, 12.3 |

**Contracts**: Batch [x]

- Trigger: `Update` の系（終了相の後・毎フレームの相の前）。走るのは、門の `delivered()`・預けた期限・UI スレッドの操作（入り切り・予約・席の出入り）が刻みを起こしたとき。
- 手順: ⑴ 表示中の席が空いていれば（席が降りた時だけ）`fill_vacancy`。⑵ `turn_due` が `Switch`／`PlayOwn` を返し、塞がりが無ければ `take_turn` で確定する。⑶ `Switch` なら隠す側と出す側の `sync_seat`、`release` が在れば出す側の dispatcher へ `ReleaseHeld`。⑷ `Until(t)` で待ち行列が空でなければ `wake_at(t)`。⑸ 番が来ているのに塞がっていれば `wake_after(100 ms)`。⑹ 塞がりが表示中の席自身の着替え・読み直し・切り替え・「呼ぶ」で、その席が `WhenIdle` の開始を持っていれば、`drop_own_held` と同じ捨て方で捨てる（席に結ぶ前に持たれた起動の台本は `Replacing` なので捨てず、操作の後に放す。受け付けの時に `OnSecondChange` の返事が途中だと、後から開始が着いて持たれ、操作と進行役が互いに待ち合う）。切り替えの送り出しの段（`SwitchStage::SendOff`）に在る席は、隠れている席でも、持っている開始を種類を問わず捨てる（更新・インストールの上書きの読み直しは注文した席で走り、その間は更新・インストールの塞がりが番を止めるので、捨てないと互いに待ち合う。起こし直した実行系の起動の台本は `Welcoming` の段なので当たらない）。隠れた席の送り出しの台詞を捨てると、その切り替えは中止になる（入れた時に再生中だった送り出しの台詞を止めるのと同じ）。
- 塞がりの判定 `blocked(world, 表示中の席) -> Option<&'static str>`: メニューが開いている（`areka_input::hold::is_held()`）／その席の窓のドラッグ（`CharDragSession`）／その席の着替え（`SkinSwitchInFlight`）・読み直し（`ReloadInFlight`）・切り替えの予約（`switch_in_flight`）・「呼ぶ」の控え（`CallInFlight`）／インストール・ネットワーク更新（`BodySystems` の `install_busy`・`update_busy`）。入力欄は今は無い。予約の相手が起動の途中であることは、塞がりではなく `Board` の番（`Idle`）で待つ（塞がりにすると、表示中のゴーストの `WhenIdle` が予約のために持たれ続けて黙る）。
- Idempotency & recovery: 写す先（窓の印・dispatcher）は Board の状態から導けるので、`sync_seat` は何度呼んでも同じ。dispatcher が古い `ReleaseHeld` を受けたら記録して捨てる。

#### windows・handover・memory・公開の口

```rust
// ghost_swap/mod.rs
pub fn install(world: &mut World);                       // 置き場と系の登録（切で始まる）
pub fn set_remembered(world: &mut World, on: bool);      // 起動のとき、1 体目を起こす前に
pub fn read_remembered(app_profile_dir: &Path) -> bool;
pub fn toggle(world: &mut World, operated: GhostSeatId) -> bool;   // 入ったら真
pub fn is_on(world: &World) -> bool;
pub fn displayed_seat(world: &World) -> Option<GhostSeatId>;       // 入の間と、入から全員の終了に入った後だけ Some
pub fn is_hidden(world: &World, seat: GhostSeatId) -> bool;
pub fn withholds_events(world: &World, seat: GhostSeatId) -> bool;
pub(crate) fn suspend(world: &mut World, why: &'static str);
pub(crate) fn mark_closing(world: &mut World, seat: GhostSeatId);            // 1 体の終了を受け付けた時
pub(crate) fn drop_own_held(world: &mut World, seat: GhostSeatId, why: &'static str); // 完了を待つ操作を受け付けた時

// ghost_swap/windows.rs
pub(crate) fn sync_seat(world: &mut World, seat: GhostSeatId);
pub(crate) fn sync_all(world: &mut World);

// ghost_swap/handover.rs
pub(crate) fn to_running(world: &mut World, from: GhostSeatId, to: GhostSeatId, cause: SwitchCause)
    -> Result<(), HandoverRefusal>;
pub(crate) fn forget_seat(world: &mut World, seat: GhostSeatId);   // 席の消し方として登録

// areka-input
impl MouseWiring { pub fn set_muted(&mut self, muted: bool); }
```

- `toggle`: 入れるときは `Board::enter(操作した席の鍵)` → 隠す側で再生中だったトークを中断（`enter` が返す一覧の dispatcher へ、利用者の中断と同じ完了 `Interrupted` で止める・記録 `ghost_swap_dropped` の `reason="hidden_on_enter"`）→ `sync_all` → 記憶。表示中のゴーストのトークは止めない。隠れているゴーストは必ず「話していない」状態から始まる。切るときは `Board::leave` → `sync_all` → 返った開始を届いた順に `ReleaseHeld` → 記憶。全員の終了の最中は断って記録する。
- `handover::to_running`: 表示中でない席からの求めは `not_displayed` で断る。同じ相手への重ねた予約は置き換える。
- 起きていない切り替え先（7.4）: 「呼ぶ」の入口を用途 `CallPurpose::GhostSwap` で使う。写しを待ち、`boot_extra_seat_with`（席の由来 `Startup`・kanade への由来 `BootOrigin::Plain`）で隠した状態で起こし、起き終わりの控え `ArrivalPending::Booted`（周りへ `OnOtherGhostBooted`・呼んだ側への `OnGhostCallComplete` は無し）を置いてから予約する。
- `withholds_events` は `Board` の錠を短く取って読む。

## Data Models

### Logical Data Model

- **記憶の鍵**: `areka.ghost_swap.mode`（App の範囲・固定の書き手だけが書ける行＝`file(...)`）。値は `on` か空文字。知らない値は切として読み、警告を 1 件残す。
- **Board**: プロセスの中だけの状態で、記憶しない。表示中のゴーストは覚えず、起動のたびに 1 体目から始める（1.5）。
- **並びの記憶**: 変えない。隠れているゴーストも普通の席なので名簿に載る（9.1）。7.4 で起こした席は由来 `Startup` で名簿に載る。

## Error Handling

### Error Strategy

捨てる・断る・見送るは、どれも理由つきの記録を 1 件残して続ける。panic の道は足さない。

### Error Categories and Responses

| 場面 | 振る舞い | 記録 |
|---|---|---|
| 待ち行列の台本の持ち主が止まった | 台本を外す・再生しない | `ghost_swap_dropped`（`reason="owner_stopped"`） |
| 全員の終了・アプリの終わり | 待ち行列を全部捨てる | `ghost_swap_suspended`（件数）と、1 件ごとの `ghost_swap_dropped`（`reason="close_all"`／`"app_ending"`） |
| 1 体の終了を受け付けた席が、開始を持っていた | その開始を捨て、別れの台詞は持たずに通す | `ghost_swap_dropped`（`reason="closing"`） |
| 完了を待つ操作（着替え・読み直し・同じゴーストへの切り替え・「呼ぶ」）を受け付けた席が、開始を持っていた | その開始を捨てる | `ghost_swap_dropped`（`reason="operation_started"`・操作の名前） |
| 持っている開始が新しい開始に置き換えられた | 同じ場所で入れ替える | `ghost_swap_superseded`・`talk_held_superseded` |
| 古い `ReleaseHeld`・`DropHeld` | 何もしない | `talk_held_stale` |
| 表示中でない席からの切り替え・「呼ぶ」の求め | 断る・表示を替えない | `ghost_swap_switch_refused`（`reason="not_displayed"`） |
| 切り替え先・呼ぶ相手が見つからない・起こせない | 表示を替えない・表示中のゴーストは動き続ける | 今の `ghost_switch_unknown`・`ghost_call_unknown`・`ghost_call_failed`・`extra_seat_*`（7.5） |
| 予約の相手がもう表示中 | 断る | `ghost_swap_switch_refused`（`reason="already_displayed"`） |
| 起きていない相手を起こすのを待つ間に、モードが切れた・表示中でなくなった・終了に入った | 切り替えを取りやめる | `ghost_call_cancelled`（`purpose=GhostSwap`・`reason="mode_left"`／`"not_displayed"`／`"closing"`） |
| 起きていない相手を起こすのを待つ間に、次の切り替えの求めが来た | 重ねずに断る | `ghost_switch_busy`（`reason="call_in_flight"`） |
| 予約の相手が起動の途中 | 表示を替えずに待つ・表示中のゴーストは話し続けられる | `ghost_swap_switch_reserved`（`booting=true`・info） |
| 予約の相手が起動の途中に、表示中の席が降りた | 起動を終えているゴーストを出し、予約を残す（居なければ相手を出す） | `ghost_swap_switched`（`cause=Vacancy`）。相手へ替わる時にもう 1 件（`cause` は予約のきっかけ） |
| 予約の相手が、席ができた後に起動に失敗した（SHIORI の読み込みの失敗など） | 予約を外す・表示を替えない（「呼ぶ」は相手の席を降ろす・切り替えは相手の席に既定のゴーストが隠れたまま起きる） | `ghost_swap_switch_refused`（`reason="target_stopped"`）と、「呼ぶ」は `ghost_call_failed`（`reason="stopped_before_boot_talk_end"`）・切り替えは `seat_fault_fall_back` |
| 予約の相手が切り替えの前に止まった | 予約を外す | `ghost_swap_switch_refused`（`reason="target_stopped"`） |
| 予約が新しい予約に置き換えられた | 前の予約を外す | `ghost_swap_switch_refused`（`reason="replaced"`） |
| 表示中の席に門が無い（倒れ先の起動）時の予約 | 断る（番が来ないため） | `ghost_swap_switch_refused`（`reason="no_gate"`） |
| 順番待ちの相手へのイベント | 送らない | `ghost_swap_event_withheld`（`seat`・`ghost`・イベントの名前） |
| 全員の終了の最中の入り切り | 断る | `ghost_swap_switch_refused`（`reason="closing"`） |
| 門の無い席（倒れ先の起動）からの入り | 断る | `ghost_swap_switch_refused`（`reason="no_gate"`） |
| 切った時に予約が残っていた | 予約を外す | `ghost_swap_switch_refused`（`reason="mode_left"`） |
| 全員の終了・アプリの終わりに予約が残っていた | 予約を外す | `ghost_swap_switch_refused`（`reason="close_all"`／`"app_ending"`） |
| 放す相手の実行系が無い | 再生されない（門が落ちて鍵が退く） | `ghost_swap_release_undelivered`（warn） |
| 入った時に、隠す側が再生中だったトーク | 中断する | `ghost_swap_dropped`（`reason="hidden_on_enter"`） |
| 交代モードの置き場が無い時の入り切り | 断る | `ghost_swap_switch_refused`（`reason="not_installed"`） |
| 門の無い席（倒れ先の起動）を隠す番になった | 隠さない | `ghost_swap_seat_kept_shown`（`reason="no_gate"`・debug） |
| 隠す席のバルーンを畳む指示を渡せない | 畳まずに隠す | `balloon_fold_send_failed`（error）・結線の前は `balloon_fold_no_wiring`（debug） |
| 「すべて終了」の時に隠れていた席 | 別れの台詞なしで降ろす | `close_hidden` |
| 隠した席のマウスの知らせ | 捨てる | `mouse_muted`（trace） |
| 入り切りの記憶を書けない | 今の書き手の失敗の道（告知して終わる） | 今の記録 |
| 入り切りの記憶が知らない値 | 切として起きる | `ghost_swap_memory_unknown`（warn） |
| 記憶を使えない・書かない走り | 今の状態のまま進む | `ghost_swap_memory_unused`（warn）・`ghost_swap_memory_unwritten`（debug） |
| 番が来ているが塞がっている | 待つ | `ghost_swap_turn_blocked`（理由が変わった時だけ・debug） |

### Monitoring

- 予約: `ghost_swap_switch_reserved`（`seat`・`ghost`・`to_seat`・`to_ghost`・`cause`・`booting`）を info で。
- 表示の切り替え: `ghost_swap_switched`（`from_seat`・`from_ghost`・`to_seat`・`to_ghost`・`cause`）を info で 1 件（12.3）。
- 待ち行列の出し入れ: `ghost_swap_queued`（`seat`・`ghost`・`talk_id`・`position`）と `ghost_swap_released`（同じ欄）を info で。門はゴーストのスレッドから、ゴーストの名前（`start.meta.runner.name`）つきで出す。
- 入り切り: `ghost_swap_entered`（表示中の席・隠した席の数）・`ghost_swap_left`（放した台本の数）・`ghost_swap_remembered`（覚えていた入で起動した）。

## Testing Strategy

テストの名前とモジュールの説明に、spec の名前・要件の番号・タスクの番号を書かない。どれも実際の窓や外部のプロセスを使わない（wintf の窓の生成のテストだけは今ある実窓の足場を使う）。

### 要件 12.1 の 9 項目と、確かめるテスト

| 確かめること | テスト（ファイル・名前） | 足場 |
|---|---|---|
| 隠れているゴースト複数と表示中のゴーストの台本が届いた順に再生される | `ghost_swap/board_order_tests.rs`: `scripts_from_hidden_and_displayed_ghosts_play_in_arrival_order`・`later_script_never_overtakes_an_earlier_one` | Board だけ（時刻は引数） |
| 占有の間（再生中・終わりから占有の時間が過ぎるまで）に割り込まない | `ghost_swap/board_occupancy_tests.rs`: `no_switch_while_the_displayed_ghost_plays`・`no_switch_before_the_rest_time_passes`・`a_waiting_choice_keeps_the_occupancy` | Board だけ |
| 占有の時間を、注入した時刻で進めて確かめる | `ghost_swap/board_occupancy_tests.rs`: `switch_becomes_due_exactly_at_rest_plus_occupancy`・`a_replacing_talk_restarts_the_count`、`ghost_swap/director_tests.rs`: `director_arms_the_deadline_and_switches_when_the_clock_reaches_it` | `dola::time::testing::at_ms`・差し替えた `TalkClock`・`tick_waker::testing::due_by` |
| 台本が待っている間の `OnSecondChange` の Reference3 と GET・NOTIFY の切り替わり | `areka-ghost/src/runtime_gate_tests.rs`: `held_start_turns_second_change_into_notify_with_reference3_zero`・`release_and_done_bring_back_get_with_reference3_one` | 台本つきの偽の SHIORI・`TickerMode::Disabled`・持つだけの偽の門 |
| 台本が待っている隠れているゴーストへ、時刻のイベントのほかが届かない | `ghost_swap/withhold_tests.rs`: `other_ghost_notice_is_not_sent_to_a_ghost_with_a_waiting_script`、`crates/areka/src/mcp/ghost_swap_tests.rs`: `named_script_to_a_waiting_ghost_is_refused`、`areka-runtime/src/frame/scale_notice_tests.rs`: `scale_event_is_withheld_when_the_hook_says_so` | 2 つの席の足場（`ghost_seats_pair_*_test_support.rs`）・偽の口 |
| 表示の切り替えで SHIORI が降りず、起動・終了・切り替えのイベントが出ない | `ghost_swap/switch_flow_tests.rs`: `display_switch_sends_no_boot_close_or_change_event`・`switch_to_a_hidden_ghost_swaps_the_display_before_the_queue` | `SwitchRig` と `boot_pair`（本物の kanade＋偽の SHIORI の呼び出しの記録） |
| 交代モードを切ったときに待っていた台本が捨てられずに再生される | `ghost_swap/board_mode_tests.rs`: `leaving_returns_every_held_script_in_order`、`ghost_swap/switch_flow_tests.rs`: `leaving_plays_every_waiting_script_in_arrival_order` | Board・`SwitchRig` |
| 全員の終了が順番待ちで長引かない | `ghost_swap/close_all_tests.rs`: `close_all_drops_waiting_scripts_and_plays_only_the_displayed_farewell`・`hidden_windows_stay_hidden_on_close_all` | `SwitchRig` と `boot_pair` |
| 交代モードでない間に宛先と終了の振る舞いが変わらない | `ghost_swap/off_mode_tests.rs`: `every_entrance_stays_normal_and_no_window_is_hidden`・`running_ghosts_are_refused_and_everyone_says_farewell`、今ある宛先・終了のテスト（書き換えない） | Board・2 つの席の足場 |

### Unit Tests

- `areka-kanade/src/schedule/start_kind_tests.rs`: 話していないときの `OnSecondChange`・倍率の 2 語の返事と列の先頭が `WhenIdle`、マウス・`raise_event`・外からの台本・起動の台詞が `Replacing`。翻訳へ預けた開始が種類を保つ。
- `areka-ghost/src/dispatcher_hold_tests.rs`: `Hold` で再生が始まらない／`ReleaseHeld` で再生し、完了で門の `ended` が呼ばれる／`DropHeld` が kanade へ中断の完了を送る／持っている間の新しい開始が古い開始を落とす／古い番号の指示を記録して捨てる／`Close` が持っている開始を記録して手放す。
- `ghost_swap/board_*_tests.rs`: 「決め a」の表の全部の行、0 文字の台本、同じ場所での入れ替え、`retire`（待ち行列・予約・表示中の席は残る・2 度目は何もしない）、`vacate`、`bind` の付け替え、予約が待ち行列より先、予約の相手の台本を一緒に出す、`fill_vacancy` の選び（先頭の持ち主 → 起きた順の先頭・予約の相手が起動の途中なら起動を終えたゴーストを出して予約を残す）、1 体だけのとき。
- `wintf/src/ecs/window/window_hidden_tests.rs`: 印を付けると隠す指令・外すと出す指令と重なりの頼み／印つきの窓は `WS_VISIBLE` なしで作られ `ShowWindow` が呼ばれない／隠れている組の頼みが `Hidden` で落ちて指令が積まれない。
- `ghost_swap/memory_tests.rs`: 値の読み（`on`・空・知らない値）、読み取りだけの起動で書かれない。

### Integration Tests

- `ghost_swap/switch_flow_tests.rs`: 隠れているゴーストの台本 → 表示の切り替え → 再生 → 占有 → 次のゴースト、の一巡。切り替えの塞がり（メニュー・着替え・読み直し・インストール・更新）の間は替わらず、解けたら替わる。
- `ghost_swap/handover_tests.rs`: 切り替え（隠れている相手・起きていない相手・同じゴースト＝普通の道）、「呼ぶ」（隠れている相手・起きていない相手）、特別な名前の候補、予約が待ち行列より先。
- `ghost_swap/handover_boot_tests.rs`: 起きていない相手は、起動の台本が届くか台本なしで起動を終えるまで替わらず、その間も表示中のゴーストは待たされずに話せる（`silent_display_stays_until_the_sleeping_target_answers_its_boot`）／席ができた後に相手の SHIORI が止まっても表示が替わらず記録が残る（`target_failing_after_its_seat_appeared_leaves_the_display_alone`）。切り替えと「呼ぶ」の両方。
- `ghost_swap/vacancy_tests.rs`: 表示中だけの終了・表示中の異常で席が降りたとき次の 1 体が出る／隠れていた席の異常で既定のゴーストが隠れたまま起き、起動の台本が待ち行列に並ぶ。
- `ghost_swap/closing_tests.rs`: 終了を受け付けた後に届いた別れの台詞が持たれない（`farewell_of_a_closing_ghost_is_not_held`）／止まりかけの間は表示が替わらない（`no_switch_while_the_displayed_ghost_is_closing`）。
- `ghost_swap/operation_tests.rs`: 表示中のゴーストが自分の開始を持たれている状態で、着替え・読み直し・同じゴーストへの切り替え・「呼ぶ」・1 体の終了を始めても進む（操作ごとに 1 本・`held_start_is_dropped_so_the_*_proceeds` ほか）。
- `ghost_swap/rebind_tests.rs`: shiori だけの読み直しの後も表示中のままで開始が通る（`reload_keeps_the_gate_bound_to_the_seat`）／起動に失敗した実行系の鍵が待ち行列に残らない（`failed_boot_leaves_no_key_behind`）。
- `ghost_swap/boot_tests.rs`: 覚えた状態の起動で 1 体目が表示中・残りが隠れて起きる。
- `ghost_swap/windows_tests.rs`: 隠した席の窓の全部に印が付く／スコープの窓が増えても隠れたまま／隠す時の出入りの知らせが SHIORI へ行かない／隠す時にバルーンが畳まれ、`OnBalloonTimeout`・`OnBalloonClose` が SHIORI へ行かない。
- `ghost_swap/enter_tests.rs`: 交代モードに入る時、隠す側の再生中のトークが中断され、表示中のゴーストのトークは続く／選択肢の待ちの最中だった隠す側のゴーストが、次の刻みから GET の `OnSecondChange` を受ける。
- `crates/areka/src/menu/ghost_swap_frame_tests.rs`・`mcp/ghost_swap_tests.rs`: 項目の印と入り切り、`ghost_name` の省略が表示中のゴーストを指し、一覧は全員を返す。

### 実機で確かめること

- 占有の 15 秒の見え方。
- 隠した窓への DPI の変わりの届き方と、出したときの位置・大きさ。
- 表示の切り替えの瞬間の見え方（出す側のバルーンに前のトークの文が残っている場合）。
- 出した窓の重なりの順（バルーンがキャラクターのすぐ手前に戻ること）。隠れている席でスコープが増減すると、`[zorder-chain] settled` の記録は宣言と実測が食い違って出る（鎖の実測も見えない窓を読み飛ばすため。動きは変わらない）。
- 利用者が触った直後の窓を隠したときの、前面の移り方（出す側のキャラクターの窓へ渡す）。

## Performance & Scalability

- 交代モードでない間の足し分は、再生の開始 1 回につき錠 1 回（`Off` ですぐ `Pass`）。毎フレームの仕事は足さない。
- 交代モードの間、進行役は起こされた刻みでだけ走る。期限は 1 つだけ預ける。
- 隠れているゴーストの SERIKO と描画は今と同じに動く（畳まない＝範囲の外）。体数ぶんの負荷は普通のモードで並べたときと同じ。

## 設計の討議で決まったこと

1. **「届いた順」を取る時点**: 開始が門に着いた順。表示中のゴーストの「後で再生する扱い」の台本は、今のトークが終わった時点で並ぶ。
2. **切り替え・「呼ぶ」で表示中になった相手**: 相手が自分の台本を待ち行列に持っていれば、表示の切り替えと同時に再生する。持っていなければ、切り替えの時点から占有の時間を数える（出た瞬間に次へ替わって消えない）。
3. **全員の終了**: 別れの台詞を再生するのは表示中のゴーストだけ。隠れているゴーストは窓を出さず、終了のイベントを通知で送り、返った台本は再生しない。
4. **文字を出さない台本**: 0 文字の台本だけは門が通す（表示を替えない）。表情だけ・`\e` だけの台本は台本として待ち行列に並べる。
5. **MCP から名前で宛てた相手が順番待ちのとき**: `NG:` と今ある文言 `the ghost cannot accept a script now`。
6. **起きていない切り替え先を起こしたときの周りへの知らせ**: 起動の台詞の終わりに周りへ `OnOtherGhostBooted` を送り、切り替えを頼んだゴーストへ `OnGhostCallComplete` は送らない。席の由来は `Startup`。
7. **メニューの項目の位置**: 「他のゴーストを呼ぶ」の次（3 番目）。後ろの枠の番号が 1 つずつずれる。
8. **隠したゴーストのバルーン**: 隠す時に畳み、畳んだことの知らせは送らない。
9. **出す側の重なりの順**: 自分の元の高さのまま（隠す側の高さを引き継がない）。
10. **交代モードに入る時に、隠す側が再生中・選択肢の待ちの最中**: 隠す側の再生中のトークを中断する。表示中のゴーストのトークは止めない。
11. **時報を表示中のゴーストだけに絞ること**: 行わない。時報は各 SHIORI が `OnSecondChange` の中で作り、ベースウェアからは時報の台本と雑談の台本を見分けられない（調べと、採らなかった手は `research.md` 9 節）。
12. **語幹**: `ghost_swap`（名前の表）。

## Open Questions

なし。

## Risks

- **持っている台本を捨てたときの起動の記録**: 起動の台本を再生する前に全員の終了で捨てると、起動の台詞の終わりの知らせと起動の記録が出ない（`schedule/talk_record.rs:67-81`）。次の起動が初回の台詞になりうる。実装のときに確かめ、要るなら討議へ戻す。
- **止めそこねたイベント**: 送り手の判定は UI スレッドの読みで、門の書き込みと同時には取れない。門が同じ場所で入れ替えるので順番は崩れないが、順番待ちの台本が置き換わりうる（記録に残る）。
- **同じ数字を両方の枝が書き換える**: 鍵の表の行数・枠の数を固定するテストの数字は、同じウェーブの spec と同じ値に書き換えると黙って通る。着地の順が後の側が数え直す。
- **隠れている体数ぶんの負荷**: SERIKO と描画は止めない。
- **今の口で足りると確かめた 3 点**（タスクの生成の段でコードを読んだ）: ⑴ 知らせなしでバルーンを畳む＝`TalkLifecycleSignal::UserBreak` を席の表示の線へ送るだけでよい（時間切れの知らせを作らず、次の `TalkStarted` で解ける＝`balloon_visibility_decision.rs:124-135`）。送り口は `areka-input` の `UserBreakWiring` の中に在るので、kanade へ送らない口を 1 つ足す。⑵ 再生中のトークを外から中断する＝dispatcher の `CancelChoice { talk_id }`（`dispatcher.rs:223-243`。選択の待ちでなくても効き、kanade には中断の控えが無いので `OnBalloonBreak` は出ない）。⑶ 握手をしない降ろしで `OnCloseAll` を NOTIFY で届ける＝`SeatReaper::reap` へ `CloseReason::UserAll` を渡す（今の `close_unwired` は `User` を渡しているので、隠れている席の道では理由を替える＝`seat_closing.rs:364-387`）。
