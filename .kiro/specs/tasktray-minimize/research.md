# ギャップ分析: tasktray-minimize

- 実施日: 2026-12-30（`main` 51b6da6 の内容）
- 対象: `requirements.md`（未承認）と今のコード。`requirements.md` と `spec.json` は変えていない。
- 方法: ソース・ほかの spec の文書・検体（`vendors/sample_ghost/*.nar` を展開して読んだ）・ukadoc の MCP を読んだ。**ビルド・テスト・実機の確かめはしていない。** 「見込み」と書いたことは、コードを読んだだけの見立てである。
- この文書は選択肢と見立てを並べるもので、決めるのは要件と設計の話し合いである。

パスは、断りが無ければ `crates/` からの相対で書く。

## 1. まとめ

- **窓を隠す部品は在る。** wintf の印 `WindowHidden` は、交代モードで実機の確かめまで済んでいる。ただし、理由は 1 つしか持てず、付け外しする `sync_seat` は隠すときにバルーンを畳む。そのまま使うと要件 2.7・5.6 を満たせない。
- **新しく作るのは「席ごとのアイコン化の状態」と、4 つの入口をつなぐ所である。** 4 つは、メニュー・台本・アイコンのクリック・アイコンが使えなくなったときを指す。
- **Q1 は (b) を推す。** 正典の `OnSecondChange` の決まりに合い、里々の検体が見えない所で話し続けるのを止められる。費用は、GET か NOTIFY かを決める条件が 1 つ増えるだけである（5 章）。
- **要件の直しが要る所が 11 件ある**（8 章）。大きいのは、アイコン 1 個ずつの登録の失敗を主スレッドが知る道が無いこと（8.1・8.4）と、隠した後のキーの行き先（1.6）である。
- 先に着地が要るのは `tasktray-ghost-icon` だけである。見込みは 20〜24 タスクで、上限の 30 に収まる。

## 2. 今のコード

### 2.1 `WindowHidden` と使い手

> 今の形: `sync_seat` は `areka-session` の `ghost_swap/windows.rs` に在り、窓の増減では知らせ `LayerNotice::SeatWindowsChanged` を受けて呼ばれる。隠す印を付け外しするのは `areka-runtime` の `seat_hidden.rs` である。`hooks.rs` は無い。

| 確かめたこと | 答え | 根拠 |
| --- | --- | --- |
| 印の形 | 値を持たない部品。付くと `SWP_HIDEWINDOW`、外れると `SWP_SHOWWINDOW` を指令の列へ積む | `wintf/src/ecs/window/window_hidden.rs:18-19`・`:96-112` |
| 付ける人 | 本番では `sync_seat` だけ。見るのは交代モードの `Board::is_hidden` だけ | `areka-session/src/ghost_swap/windows.rs:16-63`・`board.rs:503` |
| **理由を 2 つ持てるか** | **持てない。** 印は在るか無いかだけで、`sync_seat` は「交代モードで隠すか」と違えば外す。別の所がアイコン化のために付けても、`sync_seat` が次に呼ばれたときに外れる | `windows.rs:20-42` |
| `sync_seat` が呼ばれる時 | 席の窓を作った直後・スコープの窓の増減・鍵を席に結んだとき・表示の切り替え・交代モードの入り切り | `ghost_session.rs:302`・`hooks.rs:136`・`gate.rs:149`・`director.rs:188-190`・`ghost_swap/mod.rs:205,228` |
| 隠れている間に作る窓 | `WS_VISIBLE` を外して作るので、一瞬も出ない。要件 1.3 の土台になる | `wintf/src/runtime/window_factory.rs:153-156` |
| 位置 | 指令は `SWP_NOMOVE`・`SWP_NOSIZE`・`SWP_NOZORDER` つき。隠しても位置は変わらない | `window_hidden.rs:105` |
| 拡大率 | 隠れた窓にも `WM_DPICHANGED` が届き、大きさが直った（実機で確認済み）。バルーンの窓の大きさは、次にバルーンが出るときに直った | `completed/resident-ghost-rotation/real-machine.md` の表 |
| 常に手前・`\v` | 帯の書き込みは窓の見え方を見ず、表示の旗も立てない。隠れたまま順と帯だけが変わるので、要件 1.4 は今のコードで満たせる見込み | `wintf/src/ecs/window/window_band.rs:166-189`・`:386-391` |
| 組の前後 | 組のどちらかが隠れていると直しを見送り、出した次の回に頼み直す | `zorder_pair_maintain.rs:341-343`・`window_hidden.rs:59-66` |
| お座り | 隠れていた窓が出たら確かめ直す | `window_beside.rs:116-123` |
| 話すときに手前に出る | 隠れた窓を数えないので、話しても働かない。戻した後もその台本の字が出ていれば、そのとき 1 回働く | `areka-runtime/src/frame/raise_on_talk.rs:168-185` |
| ツールチップ | 隠れた窓を指していれば閉じる。要件 1.5 は今のコードで満たせる | `wintf/src/ecs/tooltip/system.rs:514-518`・`areka-input/src/tooltip_turn.rs:168` |
| タスクバーの縮小表示 | 宛先のゴーストの本体側の窓が隠れていれば空の絵にする。**ほかの見えているゴーストへは移らない** | `areka/src/taskbar_button/thumbnail.rs:38-53` |
| マウスの知らせ | 印とは別に `MouseWiring::set_muted` で止める。止めても「終了」の送りは通る | `areka-input/src/lib.rs:315-331` |

**戻した最初のフレームに古い絵が出るか。** 隠れていても SERIKO と描画は止まらない（`completed/resident-ghost-rotation/design.md:899`）。そのため、絵は隠れている間も新しくなり、描き直しを待つ必要は無い見込みである。例外は起きたばかりのゴーストで、窓が出てから絵が付くまで約 38〜67 ms かかった（`real-machine.md`）。これは起動の話で、戻すときには当たらない。残る不安は、同じ刻みに「絵の差し替え」と「窓を出す」が重なったときの順で、実機で確かめる（R1）。

**バルーン。** バルーンの出し入れは表示の層が持ち（`EmoPresenter::target_visible`）、OS の窓の見え方とは別である。印だけを付ければ、開いているバルーンは内側では開いたまま残り、戻すと出る。要件 2.7・5.6 に要る動きだが、`sync_seat` は隠すときに `fold_balloons` を呼ぶ（`windows.rs:44-51`）。畳むのは交代モードの理由のときだけにする必要がある。

### 2.2 今は無いもの

1. **隠した窓の前面を手放す道。** `SWP_NOACTIVATE` つきで隠した窓は前面のまま残り、Alt+F4 を受け続ける（`window_hidden.rs:28-29`・`real-machine.md`「悪かった所」）。今の直しは、同じ回に出す組が在るときだけ前面を渡す。アイコン化では出す組が無く、`:89-91` の「前面を渡さない」に落ちる。**要件 1.6 は今のままでは破れる。**
2. **隠れたときにポインターの滞在を消す道。** バルーンの上にポインターが在る間、時間切れは止まる（`areka-runtime/src/balloon_visibility.rs:175-187`）。滞在の記録は、表示の層がバルーンを隠したときにだけ消える（`balloon_visibility_phase.rs:153`・`:693-708`）。交代モードは畳むので当たらないが、アイコン化は畳まない。滞在が残ると、時間切れが来ず、要件 5.5 を破る。
3. **メニューとドラッグが済むのを待つ所。** 判定は `director.rs` の `blocked`・`operation`・`dragging`（`:129-162`）に在るが、交代モードの番だけが使う。
4. **アイコン 1 個ずつの登録の失敗を主スレッドへ知らせる道。** 2.4 に書く。

### 2.3 台本の受け口

> 今の形: `SessionHooks` は無い。`areka-runtime` が受けた頼みは、知らせ `LayerNotice` で `areka-session` へ伝える。

- `areka-runtime/src/window_state_cue.rs` の `parse_window_state`（`:68-93`）は、`minimize` を `Unrecognized` にして警告を残す。`WindowStateDirective` に 1 つ足せば、同じ線で `stayontop`・`\v` と届いた順のまま運べる。
- 汲む側は `run_window_state_phase`（`frame/window_state.rs:81-100`）。席の窓が無い間は汲まないので、起動の台本の指令も落ちない。
- 汲む側のクレート（`areka-runtime`）は、`areka-session` の交代モードも `areka` の通知領域の土台も引けない。`SessionHooks`（`session_hooks.rs:21-50`）に口を足すか、頼みを World に置いて `areka-session` の系が処理する形が要る。
- 担当の表は `("set", Some("windowstate"))` までで、第 2 引数を見ない（`consumer_ledger.rs:186-191`・`:409`）。受け口の数は増えず、数を固定したテストも変わらない。

### 2.4 通知領域のアイコン

- 左クリックは `IconActivated` → `raise_seat_windows`（`areka/src/reactor/icon_actions.rs:47`・`:125-146`）。`visible_windows`（`:149-170`）は、印の付いた窓と OS で見えない窓を除く。戻すときは、印を外しても OS の窓が出るのは刻みの後なので、この関数を呼ぶと「見える窓が無い」で終わる。**見え方を問わずに `BandOp::Raise` を積む道が要る。** 帯の書き込みは刻みの中、表示の指令は刻みの後に流れるので、手前へ上げてから出る順になる見込み（R1）。
- アイコンの組み立ては `seat_icons.rs:58-109`。`TrayIconKeys` には `icon` と `icon.interval` の 2 欄しか無い（`areka-ghost/src/catalog.rs:389-402`）。`icon.minimize`・`icon.minimize.interval` の 2 欄を足す。
- `icon` のファイルが使えないとき、`seat_icons.rs:84-102` は警告を残して標準のアイコンにする。要件 7.2 は「`icon.minimize` → `icon` → 標準」の 2 段になるので、`resolve` を 2 回試す形になる。
- **絵として読めないファイルは、reactor のスレッドで分かり、主スレッドへ返らない**（`tasktray-ghost-icon/design.md` の「今の作り」）。`icon.minimize` が壊れた絵のとき、今のままでは `icon` へ進まず標準のアイコンになる。`tasktray-ghost-icon` が足す `probe_icon` を使えば、送る前に分かる。
- 土台の状態は `FoundationState` の 4 つ（`areka-reactor/src/api.rs:10-15`）で、`EndedWhileRunning` も在る。`watch_foundation`（`icon_actions.rs:77-97`）が「使える → 使えない」の移りを 1 回だけ見つけるので、要件 8.4 の自動の戻しはここへつなげる。
- **アイコン 1 個の登録が断られたことは、reactor のスレッドの記録（`tray_icon_refused`）と試し直しで閉じている**（`areka-reactor/src/reactor_thread/tray.rs:377-400`）。`Notice`（`api.rs:269-280`）に種類が無い。
- `foundation_state` は `&mut World` を受ける（`menu/reactor_show.rs:131`）。メニューの供給関数は `&World` なので、読むだけの口が要る。

### 2.5 メニュー

> 今の形: 枠の登記は `main.rs` でなく、`menu/mod.rs` の `wire_runtime_menu` に在る。

- 枠は 17 種（`areka/src/menu/mod.rs:122`）。足す所は、`Frame` と `Frame::ALL`・`layout.rs` の `SECTIONS`（「情報」は 4 つ目のまとまりの末尾）・`captions.rs` の `FRAME_CAPTIONS`・`icons.rs` の図形・新しい `hide_frame.rs`・`main.rs` の登記である。
- 印と選べない状態は `MenuItem::checked`・`enabled` で出せる。手本は `ghost_swap_frame.rs:19-31`。WinUI3 と Win32 のメニューは同じ計画（`plan.rs`）を読むので、要件 3.6 のために足すコードは無い見込み。
- 項目名の置き場は `menu/captions.rs` である。**`menu/text.rs` というファイルは無い。** `hidebutton.caption` は `areka-kanade/src/schedule/resources.rs:43` の `ALLOWED_RESOURCE_IDS` に無いので、足さないと SHIORI へ送られない。
- 新しい図形の原本は `menu-icons/README.md` の手順で作る。

### 2.6 kanade（SHIORI へ送る側）

- **イベントの送り**: `KanadeMsg::RaiseEvent`（`msg.rs`・`schedule/change.rs:88-104`）に名前・Reference・GET か NOTIFY かを渡せばよい。`events_allowed.rs` の表に 2 行と、集合を固定したテスト（`events_tests.rs:187` から）に 2 語を足す。組み立ての関数は要らない。
- **送られない場面**: 起動の途中・終了や切り替えの保留中は、警告を残して捨てる（`change.rs:108-118`）。
- **返事**: `OnWindowStateRestore` の返事は、再生中の台本を置き換える（`events.rs:143-152`）。
- **`Status`**: 語 `minimizing` と順番は在り、出どころが無い（`status.rs:29`・`:183`）。足すのは、`ExecutionStateUpdate` の種類・`ExternalStates` の欄・`ExecutionSnapshot` の欄・`derive` の 1 行・`types.rs:346-385` の 2 か所。終了や切り替えの要求にも載せるには、`snapshot_without_talk` にも写す。
- **`get_status`** は同じ `State::snapshot` から作る（`status_query.rs:52-59`）。`Status` に載せれば、要件 6.6 は足すコード無しで満たせる。
- **順番だけで要件 6.5 を満たせる。** 同じ線に「最小化のイベント → `minimizing` を立てる」「`minimizing` を下ろす → 復帰のイベント」の順で送る。`online` のように共有の値を毎回読む形にすると、イベントに `minimizing` が載りうる。
- **SHIORI だけの読み直しで `minimizing` が消える。** `rebuild_runtime_in_place`（`areka-session/src/ghost_session_runtime.rs:137`）は kanade を作り直し、写しは空から始まる。要件 9.2 と 6.4 を両方満たすには、読み直しの後に送り直す。

### 2.7 行数と brief の記述の古い所

`schedule/events.rs` は 815 行になっていて、許す名前の表は `events_allowed.rs`（200 行）へ移してある。brief の「1,000 行ちょうど」は古い。

| ファイル | 今の行数 | 見込み |
| --- | --- | --- |
| `areka-kanade/src/actor.rs` | 968 | 触らずに済む見込み。足すなら別ファイル |
| `areka-kanade/src/schedule/steady.rs` | 954 | Q1 の (a)・(b) では触らない。(c) では分けてから |
| `areka-runtime/src/balloon_visibility_phase.rs` | 974 | 滞在を消す口を足すなら別ファイル |
| `areka/src/menu/mod.rs` | 520 | 約 525 |
| `areka/src/menu/captions_tests.rs`・`mod_wiring_tests.rs` | 663・710 | 数行 |
| `areka-kanade/src/schedule/events_tests.rs` | 764 | 2 行 |
| `areka-session/src/ghost_session.rs` | 792 | 触らないか数行 |
| `areka-ghost/src/catalog.rs` | 702 | 約 706 |
| `areka/src/main.rs` | 753 | 1〜2 行 |

### 2.8 「最小化は無い」と確かめているテスト

| テスト | 中身 | 直し |
| --- | --- | --- |
| `areka-runtime/src/window_state_cue_tests.rs:61-108`・`:205` | `minimize` は読めない値 | 期待を替える |
| `areka-runtime/src/zorder_wiring_tests.rs:102`・`:162` | 読めない値の見本に `minimize` を使う | 別の語へ替える |
| `areka-runtime/src/placement_tests/spawn_zorder_pair_deferred_tests.rs:55-68` | 受け口の本番コードに `minimize` の語が無い | **必ず赤くなる。** 対照を別の語かファイルへ替える |
| `wintf/src/ecs/window/zorder_pair_deferred_vocabulary_tests.rs:107-125`・`areka-placement/src/test_support.rs:476-` | 重なりの順の本番ファイル（`zorder_*`・`spawn.rs`・`diag.rs`）に `minimize`・`onwindowstate`・`taskbar` などが無い | 赤くならない。「まだ先送り」という説明だけが古くなる。これらのファイルに語を足さない |
| `areka/src/menu/layout_tests.rs:185-186`・`captions_tests.rs`・`mod_registry_tests.rs`・`icons_tests.rs`・`plan_tests.rs` | 枠の数 17 と並び | 18 にする |

## 3. 要件と部品の対応

「在る」＝今のコードで足りる見込み、「足す」＝今の形に足す、「無い」＝新しく作る、「制約」＝ほかの決まりに縛られる。

| 要件 | 状態 | 足りないもの |
| --- | --- | --- |
| 1.1・1.2 | 足す | 席ごとの状態と、隠す理由の合わせ方 |
| 1.3 | 足す | `sync_seat` が 2 つの理由を見れば、作る窓も隠れる |
| 1.4・1.5 | 在る | 確かめるテストだけ |
| 1.6 | **無い** | 隠した窓の前面を手放す（R2） |
| 1.7 | 在る | 2 体のうち片方だけを隠したときの縮小表示は決めが要る（D9） |
| 1.8 | 足す | 頼みを預かり、メニューとドラッグが済んだら行う |
| 1.9 | 足す | `set_muted` を使う。バルーンは畳まない |
| 2.1・2.2・2.8 | 足す | クリックの振り分け。2 回目の知らせはアイコン化していないので、手前へ出すだけになる |
| 2.3・2.4 | 在る | 実機の確かめ |
| 2.5 | 足す | 見え方を問わない `Raise` |
| 2.6 | 不明 | R1 |
| 2.7・5.6 | 足す | 畳まない道と、滞在の記録の始末 |
| 3.1〜3.6 | 足す | 枠 1 つ・許す資源名 1 つ・図形 1 つ |
| 3.7・3.8・4.7 | 制約 | `surface-restore-event` が後なら、向こうがつなぐ |
| 4.1〜4.6 | 足す | 指令 1 つ |
| 4.8 | 足す | 8 章の 6 |
| 4.9 | 在る | 8 章の 3 |
| 5.1・5.3・5.4 | 在る | 何も止めなければ満たす |
| 5.2 | Q1 で変わる | 5 章 |
| 5.5 | 足す | 滞在の記録（2.2 の 2） |
| 5.7 | 在る | 描画を止めない |
| 6.1〜6.6 | 足す | 2.6 |
| 6.7 | 足す | 6 章 |
| 7.1〜7.9 | 足す | descript の 2 欄・元の値の差し替え・文言 |
| 8.1〜8.3 | 足す | 土台の状態を読むだけの口と、預かり |
| 8.4 | 一部**無い** | 土台の終わりは分かる。1 個ずつの失敗は分からない |
| 9.1・9.2 | 足す | 状態の寿命の決め（D3） |
| 9.7・9.8・9.10 | 足す | 2 つの状態の合わせ方と、切り替えの相手を戻す所 |
| 10・11・12 | 足す | テスト・文書 |

## 4. 作り方の案

> 今の形: `BodySystems` と `SessionHooks` は無い。本体が知っている状態を `areka-session` が読むときは、型を `areka-interface` に置き、本体が書く。

### 案 A: 交代モードの `Board` に足す

`Board` に「アイコン化した席」を足し、`is_hidden` の答えに混ぜる。

- 良い点: `sync_seat` の変更が小さい。
- 悪い点: `is_hidden` は、終了の握手を省く判断（`seat_closing.rs:167`）・切り替えの断り（`handover.rs:136`）・イベントを止める判断（`ghost_swap/mod.rs:80-90`）も使っている。混ぜると、アイコン化したゴーストが別れの台詞なしで閉じ、要件 9.3 を破る。門の無い席は隠せない（`windows.rs:33`）。10.2 の「交代モードは変えない」も確かめにくい。

### 案 B: wintf の印に理由を持たせる

`WindowHidden` を、理由の集合を持つ部品に替える。

- 良い点: 2 つの持ち主が互いを知らずに付け外しできる。
- 悪い点: 印を見る所が、本番だけで、wintf のほかに 4 つのクレートに在る（`contains::<WindowHidden>`・`With<WindowHidden>`・付け外しの observer）。理由の一部だけを外したときに「外れた」と見なさない仕組みも要る。汎用の wintf に areka の都合が入る。

### 案 C: `areka-session` に状態を置き、`sync_seat` で合わせる（推し）

- 新しい `areka-session/src/iconify.rs`（名前は仮）が、席の entity の部品として「アイコン化しているか・理由」を持つ。入る・出る・断る・預かるを 1 つの入口に集める。
- `sync_seat` は「交代モードで隠す **または** アイコン化している」で印を決め、畳むのは交代モードの理由のときだけにする。
- `Board::is_hidden` の意味は変えない。
- 本体（`areka`）は、メニューの枠・クリック・アイコンの絵を足し、土台が使えるかを `areka-session` の口（`BodySystems` と同じ形）で答える。
- 良い点: 今の部品の形を変えず、10.1・10.2 をテストで固定しやすい。
- 悪い点: クレートを 5 つまたぐ（`areka-runtime` → `areka-session` → `areka`、`areka-kanade`・`areka-ghost`）。

**規模と危険**: L（1〜2 週間）。4 つの入口・2 つの隠す理由・席の寿命が掛け合わさるため。危険は中。隠す部品と交代モードの前例が在り、分からない点は前面の扱いと最初のフレームの 2 つに絞れている。

## 5. Q1: アイコン化の間の話と時計

### 5.1 検体は何を見て黙るか

「(a) で話すか」は、`Status` に `minimizing` を載せ、`OnWindowStateMinimize` を送ることを前提にした。

| 検体 | `OnSecondChange` の返事で話すか | `Status` を見るか | Reference3 を見るか | (a) で話すか |
| --- | --- | --- | --- | --- |
| emo2・pasta-in-windows（pasta） | 話す（雑談と時報） | 見る。`minimizing` を含めば何も出さず、解けた最初の秒に時報を出す | 文書に記述が無い | 話さない |
| claudia（YAYA） | 話す（雑談・砂時計・返事待ちの知らせ） | 雑談だけ見る（`shiori3.dic` の `CanTalk`・`ControlAITalk`） | 雑談と砂時計が見る（`ControlAITalk` の先頭・`yaya_aitalk.dic` の `OnSecondChange`） | 雑談は話さない。**砂時計の知らせは、見えないまま流れて消える** |
| konnoyayame・emily4（YAYA） | 話す（雑談。遅れて話す予約も） | 雑談だけ見る | 雑談と予約が見る | 雑談は話さない。**予約した台詞は流れる** |
| R_POST_and_KOMAINU（里々） | 話す（雑談・タイマ） | 文書に記述が無い | 見る。0 なら雑談を出さず、タイマは待つ | **話す** |
| dot_sakura（華和梨） | 話す（雑談） | 見ない | 見ない | `OnWindowStateMinimize` で `freeze` を立て、立っている間は話さない（`dict-keeps.txt:221`・`:524`）。NOTIFY でもこの行が働くかは未確認（R4） |

pasta と里々の「見る」は、それぞれの文書（「仮想ディスパッチャ」「ランダムトークとタイマ」）による。同梱の DLL では確かめていない。

正典の `OnSecondChange` は「トーク再生不能な時は、Reference3が0になった上でNOTIFYでイベント通知される。返されたスクリプトは無視される。」と書く。

### 5.2 案ごとの費用と見え方

| 案 | 要るもの | 利用者とゴーストの作者に見えること |
| --- | --- | --- |
| **(a) 話も時計も今のまま** | kanade は `Status` の分だけ | 里々のゴーストが見えない所で雑談し、音も鳴る。砂時計と予約の台詞は、流れて消える。戻すと、途中の台詞が出ていることがある。`surface-restore-event` が後で入ると、見えないまま `OnSurfaceRestore` が届くので、向こうの `seat_hidden` に手を入れる |
| **(b) 時計は進め、`OnSecondChange` を NOTIFY・Reference3＝0** | (a) に加えて、`events::on_second_change`（`events.rs:332-356`）の「話せるか」の条件に 1 語。先に `surface-restore-event` が着地していれば、その `talk_playable()` に 1 語。要件 5.2 と互換の記録の直し。タスクはほぼ増えない | どの系統も自分から話さない。里々のタイマ・砂時計・予約は待ち、戻した後に出る。時報は pasta なら戻した直後に 1 回。始まっていた台本・MCP からの台本・マウス以外のイベントの返事は、今までどおり流れる |
| **(c) 再生も止め、戻したら再開** | 再生・SERIKO・文字の出し方・選択肢とバルーンの時間切れ・交代モードの占有の全部に、止めて再開する時刻の決まりが要る。今、再生を途中で止める指示は `DispatcherMsg`（`areka-ghost/src/dispatcher.rs:40-`）に無い。`steady.rs`（954 行）の分割も要る。10〜15 タスク増え、30 を超える見込み。設計は Fable | 戻すと台詞が続きから出る。片付けた間に届いた台本の扱いを決める必要がある |

### 5.3 見立て: (b) を推す

1. 正典の「再生不能な時」の決まりと、華和梨の文書の説明に合う。
2. (a) では里々の検体が見えないまま話し続ける。`Status` を見る検体は、(a) でも (b) でも同じに黙る。
3. claudia の砂時計のように「話せないなら待つ」と書いた辞書は、Reference3 を見ている。(a) だとその知らせを利用者が受け取れない。
4. NOTIFY の返事は型の上で台本を運べない（`msg.rs` の「GET／NOTIFY の型区別」）ので、捨てる処理を書かずに済む。止めて再開する決まりも要らない。
5. 交代モードと組み合わせたとき、アイコン化したゴーストが雑談で順番を取らない。「誰も見えない時間」（Q14）が減る。
6. `surface-restore-event` は、`OnSecondChange` の 204 の後に `OnSurfaceRestore` を判断する。(b) なら NOTIFY なので、アイコン化の間は判断に進まず、つなぎが要らない。

(b) の弱い点は 2 つある。交代モードで隠れて待っていないゴーストは GET・Reference3＝1 のまま（`completed/resident-ghost-rotation/requirements.md:86`）なので、2 つの「隠れている」で答えが違う。交代モードは話せば出てこられるが、アイコン化は出てこられない、という違いで説明できる。もう 1 つは、NOTIFY でも回数や時刻を進める辞書（claudia の返事待ちの知らせなど）は、その 1 回を失うことである。SSP でも同じになる。

(b) を選んだときに直す要件は 5.2 だけである。5.1・5.3・5.5 は残せる。

## 6. Q10: `\![raiseother]`・`\![notifyother]` の `minimized`

- 今の失敗の理由は `notfound` と状態の番号だけ（`areka-session/src/other_ghost_failure.rs:8-23`）。受け手の kanade が受けない相なら `NotAccepted` を返し、`notfound` になる（`:32-40`）。
- `timecritical`・`passivemode`・`inductionmode` は今は無く、`sakura-time-critical` と `surface-restore-event` が kanade の `on_event` に足す設計である。
- 案 1（推し）: kanade の `schedule/other_ghost.rs` の `on_event` で、写しの `minimizing` を見て断り、`OtherGhostOutcome` に 1 種類足す。ほかの 3 つの理由と同じ所で順番を決められる。送り手の名前が無い知らせ（`OnOtherGhostTalk`）は断らない（`surface-restore-event/design.md` と同じ）。
- 案 2: `areka-session` の `send_to`（`other_ghost_raise.rs:96`）で送る前に断る。変更は小さいが、kanade が決める 3 つの理由より先に当たり、要件 6.7 の順を守れない。
- Reference1 は「ゴースト名または\0名」。今の実装は、見つからないときは書かれた名前、状態の番号のときは本体側の名前を入れる。`minimized` は後者に揃えるのが自然である。
- 費用はテスト込みで 1 タスク。

## 7. Q12: 終了・切り替え・読み直し

- **切り替え・ゴーストの読み直し・代わりの起動**: 席の部品 `GhostSeatCurrent` が入れ直される（`areka-session/src/ghost_seats.rs:184,218`）。`tasktray-ghost-icon` は同じ時点で台本の差し替えを捨てる設計なので、アイコン化も同じ時点で消せば、要件 9.1 の理由（同じ時点で消える）が実物になる。
- 窓を作る閉包（`ghost_session.rs:302`）が `sync_seat` を呼ぶ前に消えている必要がある。入れ直しと窓を作る順は、設計で 1 本のテストに固定する（R5）。
- **SHIORI だけの読み直し・シェル・バルーン・descript**: 入れ直しが無いので、アイコン化は残る（要件 9.2）。`minimizing` だけは送り直しが要る（2.6）。
- **終了**: 1 体の「終了」は普段の握手を通る。「すべて終了」は `ghost_swap::is_hidden` の席だけを別れの台詞なしで閉じる（`seat_closing.rs:167`）。案 C なら、アイコン化した席は普段の道を通り、要件 9.3 を満たす。見えない台詞が終わるまで終了が待たされる時間は残る。
- **(d) 別れの台詞を再生せずに閉じる**を選ぶなら、`close_hidden`（`seat_closing.rs:392`）が使える。ただし「すべて終了」用に作ってあり、`OnClose` は NOTIFY になる。
- **要件 9.4 の「途中」**: `director.rs:143-153` の `operation` と `is_closing` を合わせれば判定できる。

## 8. 要件の問題

| # | 要件 | 問題 | 直しの案 |
| --- | --- | --- | --- |
| 1 | 8.1・8.4 | 「登録を断られている」を、アイコン 1 個ずつには主スレッドが知れない（2.4）。分かるのは、土台の全体が使えないときだけ | 「土台が使えない間」に絞るか、`Notice` に「当てきれない・当たった」を足すと決める。後者は `tray.rs`（793 行）と `tray_tests.rs`（918 行）を触り、`tasktray-icon-animation`・`tasktray-balloon` と重なる |
| 2 | 1.6 | 満たす部品が無い。交代モードの直しは、出す組が在るときだけ働く | 要件は正しい。設計で R2 を先に確かめる |
| 3 | 4.9 | 今も満たしている。担当の表は `minimize` を担当ありと数える（`consumer_ledger.rs:187-189`）。新しい働きのように読める | 「`check-script-arg-checks` が先に着地していたら、未対応の語から `minimize` を外す」と書く。隣の spec の節の文と揃える |
| 4 | 5.2 と 6.4 | `Status` で「最小化中」と言いながら、Reference3 で「話せる」と言う。1 つの要求の中で食い違い、正典の「再生不能な時」にも合わない | Q1 を (b) にすれば消える。(a) のままなら、食い違いを互換の記録に書く |
| 5 | 2.8 と互換の記録 | 要件 12.2 は `compat-architecture.md:573` の行だけを挙げる。`:576`「窓を見せていないゴーストのアイコン」も「左クリックは隠れている窓を出さず」と書いている | 12.2 に `:576` の行を足す |
| 6 | 4.8 と 6.1 | 挨拶の台本が `basewareversion` の返事より先にタグへ達すると、`RaiseEvent` は「定常でない」で捨てられ、`OnWindowStateMinimize` が届かない（`change.rs:109`・`boot.rs:263-`）。1 往復の間だけだが、起こりうる | 「起動が済んでからアイコン化する」と書くか、設計で預かる |
| 7 | 6.1 | 「窓を消す前に送る」は、列へ積む順なら確かめられる。SHIORI が受け取る順は、別のスレッドなので約束できない | 「送る指示を出してから消す」と読めるように直す |
| 8 | 7.2 | 「そのファイルが使えないとき」が、見つからないときと絵として読めないときの両方を指す。後者は今、主スレッドで分からない | `tasktray-ghost-icon` の `probe_icon` を前提にすると書く |
| 9 | 1.7 | 2 体のうち、縮小表示の宛先のゴーストだけがアイコン化したとき、空の絵になる。ほかのゴーストを出すかを決めていない | D9 で決める |
| 10 | 9.4 | イベントの依頼が捨てられる場面は、シェルやバルーンの切り替えを含まない。「切り替えか終了の途中」がゴーストの切り替えだけなのかを読み取れない | 「ゴーストの切り替え・読み直し・終了」と書く。シェルとバルーンは 9.2 に従う |
| 11 | 「正典と検体で確かめたこと」 | pasta・里々・華和梨が何を見て黙るかが無い。Q1 の理由の「それを見ない辞書」は、検体では里々に当たる | 5.1 の表を反映する |

このほか、範囲の外の行に「簡易ユーザー切り替えの最小化は持ち主が居ない」ことを書き足すとよい。`os-state-events` は brief だけでなく、承認済みの `requirements.md:120` でも `tasktray-minimize` が持つと書いている。Q9 を「しない」にすると、どの spec も作らない。

## 9. ほかの spec との順と重なり

### 9.1 承認済みで実装前の spec

| spec | つながる所 | 順 |
| --- | --- | --- |
| `tasktray-ghost-icon` | 席の部品 `SeatIcon` の元の値（`OwnIcon`）を、アイコン化の間だけ `icon.minimize` の絵と文言に替えて `compose` に渡す約束が書いてある（`design.md:519`）。`probe_icon` も使う | **先に着地が要る** |
| `tasktray-balloon` | 通知を押しても `IconActivated` は届かない（`design.md:735`）。働きは混ざらない | どちらが先でもよい。`icon_actions.rs`・`events_allowed.rs` が重なるので 1 本ずつ |
| `surface-restore-event` | パッシブモードの断り（`UserOperation` に「最小化」）・`talk_playable()`・失敗の理由の置き場・`seat_hidden`。「交代モードのほかに窓を隠す機能ができる」を見直しのきっかけに挙げている（`design.md:72`） | どちらが先でもよい。後の側がつなぐ。向こうが先だと、Q1 の (b) と Q10 が 1 行ずつで済む |
| `os-state-events` | 簡易ユーザー切り替えの最小化（Q9）。`events_allowed.rs` | 順の決まりは無い。持ち主の食い違いを棚卸で直す |
| `minute-hour-events` | 時報と分のイベントも `talk_active` で GET か NOTIFY かを決める設計（`design.md:388`）。(b) なら `minimizing` も見る | 後の側がつなぐ |
| `check-script-arg-checks` | 未対応の語 `UNSUPPORTED_WINDOW_STATE`＝`minimize`（`design.md:333`） | 後の側が外す |

推す順は、`tasktray-ghost-icon` → `surface-restore-event`（間に合えば）→ この spec → `tasktray-icon-animation` である。

### 9.2 同じウェーブの spec とのファイルの重なり

相手はどれも brief か仮の設計だけなので、ファイルは brief の記述からの見込みである。

| spec | 重なる見込みのファイル | 重さ |
| --- | --- | --- |
| `tasktray-icon-animation` | `areka/src/reactor/seat_icons.rs`・`areka-ghost/src/catalog.rs`（`TrayIconKeys`）。8 章の 1 で `Notice` を足すなら `tray.rs`・`tray_tests.rs` も | 重い。直列 |
| `popup-menu-shell-look` | `areka/src/menu/{mod,layout,icons,captions}.rs`・枠の数のテスト・`assets.toml` | 重い。直列 |
| `start-menu-entry` | `areka/src/menu/{mod,layout,icons,captions}.rs`・`mod_registry_tests.rs`・`captions_tests.rs`・`layout_tests.rs`・`dist/README.txt` | 重い。直列 |
| `desktop-change-events` | `areka-kanade/src/schedule/{events_allowed,events_tests}.rs`・`shiori.toml` | 軽い（末尾に行を足す） |
| `now-playing-events` | 同上 | 軽い |
| `update-check-options` | `events_allowed.rs`・`events_tests.rs`・`resources.rs`・`shiori.toml`・`sakura-script.toml`・`dist/README.txt` | 中 |
| `link-context-copy` | ソースは見当たらない（`menu/trigger.rs`・`reactor_show.rs` は、この spec では読むだけにできる）。`compat-architecture.md` | 軽い |
| `sakura-time-directives` | 見当たらない。`consumer_ledger.rs` は、この spec では説明の文だけ | 軽い |
| `talk-fast-forward` | Q1 が (a)・(b) なら見当たらない。(c) なら再生の側の全部 | 軽い（(c) は重い） |

どの spec とも、文書だけのウェーブの間は重ならない。

## 10. 設計で決めること

> 今の形: D4 は、頼みを `LayerNotice` で `areka-session` へ伝える形で決まっている（`design.md`）。

1. **D1 状態の置き場**: 案 A・B・C のどれか（推し C）。
2. **D2 隠す理由の合わせ方**: `sync_seat` を 2 つの理由で書き、畳むのは交代モードだけにする。アイコン化の間に交代モードでも隠れたら畳むか。
3. **D3 状態の寿命**: `GhostSeatCurrent` の入れ直しで消すか、切り替えの手順の中で消すか。
4. **D4 台本からの頼みの道**: `SessionHooks` の口で直に行うか、頼みを置いて `areka-session` の系が行うか。1.8・8.3 の預かりが要るので、後者が合う。
5. **D5 `Status` の運び方**: 順番の守れる知らせ（推し）か、共有の値か。知らせなら、SHIORI だけの読み直しの後の送り直しをどこで行うか。
6. **D6 Q1 の条件の置き場**: `on_second_change` の中か、`talk_playable()` を先に作るか。`surface-restore-event` と同じ名前・同じ意味にすれば、後の側が楽になる。
7. **D7 前面の手放し方**: 次の窓へ渡すか、OS に選ばせるか（R2 の結果で決める）。
8. **D8 戻すときの順**: 手前へ上げるのと出すのを同じ刻みで行い、間に見えるフレームを作らない。
9. **D9 縮小表示**: 宛先のゴーストがアイコン化したら空にするか、見えている別のゴーストにするか。
10. **D10 滞在の記録の始末**: 隠すときに `BalloonHover` と箱の滞在を消す口を、どのクレートに置くか。
11. **D11 アイコンが使えるかの判定**: 土台の状態だけか、1 個ずつの知らせを足すか（8 章の 1）。
12. **D12 `minimized` を返す所**: kanade（推し）か `areka-session` か。
13. **D13 交代モードの切り替えの相手を戻す時点**: 予約を受けた時か、表示が替わる時（`director.rs` の `take`）か。後者だと、`minimizing` は替わるまで続く。
14. **D14 文言と絵の元の値**: `sync_seat`（アイコン）が毎回選ぶか、アイコン化の出入りで `OwnIcon` を入れ替えるか。

### 調べること

- **R1（実機）**: 戻した最初のフレーム。隠れている間に表情・大きさ・拡大率が替わった場合と、バルーンが開いたままの場合。手前へ上げてから出る順になっているか。
- **R2（実機）**: 前面の窓を隠した後、キーがどこへ届くか。`SWP_NOACTIVATE` を外して隠す・見えている次の窓を前面にする・今ある `release_foreground`（`menu/reactor_show.rs:152`）を使う、の 3 つを比べる。
- **R3（実機）**: 隠した窓に `WM_MOUSELEAVE` が届くか。届かなければ D10 が必ず要る。
- **R4（実機）**: `dot_sakura` が NOTIFY の `OnWindowStateMinimize` で `freeze` を立てるか。立てなければ、Reference3 も `Status` も見ないので、(a) では話し続ける。(b) なら返事が捨てられる。
- **R5（コード）**: 席の入れ直しと、窓を作る閉包の順。
- **R6（SSP）**: 2 つのイベントの `Status` に `minimizing` が載るか、`OnWindowStateMinimize` が GET か NOTIFY か（Q2・Q6）。

## 11. タスク数の見込み

| まとまり | 本数 |
| --- | --- |
| 受け口と、「最小化は無い」と確かめるテストの直し | 1〜2 |
| 状態・入口・隠す理由の合わせ方・断りと預かり | 4 |
| 前面・滞在の記録・戻すときの順 | 2〜3 |
| kanade（イベント・`Status`・Q1・送り直し） | 3 |
| ほかのゴーストへの `minimized` | 1 |
| メニューの枠・項目名・図形 | 2 |
| アイコンの絵と文言 | 2 |
| 交代モード・切り替え・終了・読み直し | 2 |
| 2 体の通しのテスト | 1 |
| 説明書・互換の記録・網羅台帳 | 1〜2 |
| 実機の確かめ | 1〜2 |
| **合計** | **20〜24** |

Q1 で (c) を選ぶと 30 を超える見込みである。Q2 で (b)（台詞を見せてから消す）を選ぶと 2〜3 本増える。分けるかどうかは、この文書では扱わない。

## 12. 設計へ渡すこと

- 進め方の推しは案 C。Q1 は (b)。
- 8 章の 1・4・6・8 は、要件の話し合いで直してから設計へ進むと手戻りが少ない。
- R2 と R3 は、部品の形を左右する。設計の早い段で実機の小さな確かめを行うとよい。

## 13. 要件の話し合いの前に直したこと

- 8 章の 3・5・6・7・8・9・10・11 は `requirements.md` に反映した。9（縮小表示）は、交代モードと同じに空の絵にすると書いたので、D9 は決まった。
- 8 章の 1・4 と Q9 は、話し合いの議題に入れた。2 は要件が正しいので、設計で R2 を先に確かめる。
- `icon.minimize.interval` は、`tasktray-icon-animation` とこの spec のうち、後に着地する側が結ぶ（要件 7.8）。

## 14. 要件の話し合いの結果（2026-12-30）

議題 14 件は全部、推奨案で決まった。答えと理由は `requirements.md` の「決めたこと」に在る。この文書の見立てと変わったのは次の点である。

- Q1 は (b)。brief の推しとは違う。
- Q9 は「この spec で作る」（要件 13）。`os-state-events` の設計は変えず、向こうが受け取った知らせに、後に着地した側がつなぐ。
- 8 章の 1 は、アイコン 1 個ずつの登録の失敗も主スレッドへ知らせる形で解く。したがって D11 は「1 個ずつの知らせを足す」に決まり、`tray.rs`・`tray_tests.rs` を触る。
- R6（SSP の実物の測り）は、実装の最初のタスクに置く。
- タスク数の見込みは、要件 13 の分で 1〜2 増える。

## 15. 設計の段の調べ（2026-12-30）

- **種類**: 今の仕組みへの足し込み（Extension）。調べ方は `design-discovery-light.md` に従い、組み込む所と前例を読んだ。新しいクレートは使わない。
- **使った手引き**: `kiro-spec-design`（調べ・まとめ・関門の決まり）、`japanese-writing`（文章の決まり）、`docs-only.md`（Windows でしか測れない値の書き方）。
- **確かめていないこと**: ビルド・テスト・実機。前の章と同じである。

### 15.1 前の章の見立てから変わったこと

> 今の形: `crate-tangle-interface` は着地済みである。台本の頼みは `LayerNotice` で伝え、アイコンの状態の型は `areka-interface` に置く（`design.md`）。

| 前の章 | 分かったこと | 設計への影響 |
| --- | --- | --- |
| 2.3・10 章の D4（`SessionHooks` に口を足す案） | `crate-tangle-interface`（実装中）が `SessionHooks` と `BodySystems` を無くし、口の数を 0 で見張る。窓を隠す印の付け外しも `areka-runtime` へ移す | 口を足さない。台本の頼みとアイコンの状態は、席の entity の部品で渡す。`Iconified` の型は `areka-runtime` に置く |
| 2.6（読み直しの後に `minimizing` を送り直す） | kanade は起動の往復を全部済ませてから次の知らせを読む（`actor.rs:137-215`・`os-state-events/design.md` の「受信箱に残って定常に入ってから届く」）。送り直しでは `OnInitialize` などに載らず、6.4 を破る | 起動の由来 `BootOrigin::Reloaded` に値を載せる |
| 2.2 の 1（前面） | アイコンのメニューは、選んだ項目の動作の後に、控えた前面の窓へ戻す（`areka/src/menu/reactor_show.rs:281-292`・`areka-reactor/src/reactor_thread/menu.rs:77`）。控えが今隠した窓のことが在り、別のスレッドなので後から届く | 隠す時の 1 回だけでは足りない。アイコン化の間、刻みごとに見る |
| 2.2 の 2（滞在） | 滞在の記録のほかに、選択肢の強調も残る（`areka-input/src/balloon_exit.rs:42-124`） | 記録を消すだけにせず、離脱の始末をそのまま呼ぶ |
| 2.4（登録の失敗） | 試し直しは 2 秒ごとで、終わりが無い（`tray.rs:626`） | 「試し直している途中」と「断られている」の境を決める必要が在る |
| R5（席の入れ直しと閉包の順） | `reseat_session` → `commit_ghost_windows` の順で、閉包は次の `Input` の段で動く（`ghost_switch_boot.rs:437-438`・`ghost_session.rs:349-392`） | 入れ直しの直前に消せば足りる。閉包の側に手を入れない |
| 9.1（`os-state-events`） | 知らせは `os_events.rs` の系の手順 ⑷ で、変化ごとに `broadcast` へ渡る。スリープからの復帰を見分ける間は待たされ、同じ知らせの繰り返しは除かれる | 変化を配った直後につなぐ。OS の知らせに直にはつながない |

### 15.2 外の文書

- [SetForegroundWindow](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setforegroundwindow): 呼べる条件の 1 つは「呼び手が前面のプロセスである」。もう 1 つは「メニューが出ていない」。項目の動作は、メニューが閉じた後に呼ばれる。
- [TrackMouseEvent](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-trackmouseevent): 窓を隠したときに `WM_MOUSELEAVE` が届くかは書かれていない。R3 として残し、どちらでも済む形にした。

## 16. まとめ（設計の前の 3 つの見方）

### 16.1 一般化
- メニュー・台本・クリック・切り離し・アイコンの消失は、どれも「席を入れる」「席を戻す」の 2 つに収まる。違うのは理由ときっかけの語だけなので、関数を 2 つにし、違いは値で渡す。
- 1.8・4.8・8.3・9.4・13.1 は、「頼みを今受けられるか」という 1 つの問いの場合分けである。純粋な関数 `judge` の 1 つの表にした。
- 5.2・6.7 は、`surface-restore-event` と同じ問い（今、話せるか・ほかのゴーストを断るか）なので、同じ名前の関数にした。

### 16.2 作るか、在る物を使うか

| 部品 | 決め | 理由 |
| --- | --- | --- |
| 窓を隠す・出す | 在る `WindowHidden` と `sync_seat` | 実機の確かめが済んでいる |
| 手前へ上げる | 在る `BandOp::Raise` | 隠れた窓でも書ける |
| 待ち | 交代モードの番と同じ形（事実を読み直し、100 ms で起こす） | 前例が在る。仕組みは共有しない（あちらは表示中の席だけを見る） |
| 絵と文言の重ね | `tasktray-ghost-icon` の `compose` | 向こうが約束した形のまま使える |
| 前面を渡す | wintf に新しく作る | 今の 2 つ（出す組へ渡す・メニューの控えへ戻す）は、どちらも相手が居るときの物で、渡す先を選ばない |

### 16.3 削ったもの
- アイコンの状態を聞く口（`BodySystems` の欄）。本体が席に部品を書けば足りる。
- `minimizing` の送り直しの手順。起動の値で足りる。
- 「アイコン化している席」の一覧。席の部品を見れば足りる。
- 理由 `sakuraapi`。来る道が無い。
- `user` の頼みを、アイコンの起動中に預かること。その間は項目が選べない。

## 17. D1〜D14 の答え

答えと理由は `design.md` の「Key Decisions」に在る。ここには、比べて落とした案のうち、そこに書ききれなかったものだけを残す。

- **D3**: `Insert<GhostSeatCurrent>` の observer で消す案は、アイコンの側の observer との順が決まらない。同じクレートなので直に呼ぶ。
- **D7**: `ShowWindow(SW_HIDE)` は「隠して、別の窓を前面にする」と文書に在る。ただし、指令をまとめて流す今の道（`DeferWindowPos`）から外れ、全部の窓を同時に消す（1.1）ことができなくなる。
- **D11**: 断られた 1 回目で知らせ、主スレッドで時間を計る案は、同じ境を別の所に置くだけで、試し直しの回数を知らない分だけ粗くなる。
- **D13**: 予約の時点で戻す案は、返った台詞が待ち行列に入り、表示が替わった後の最初の台詞になる利点が在る。予約の取り消しと置き換えのたびに状態を巻き戻す必要が在り、採らなかった。
- **D14**: 出入りのたびに descript.txt を読む案は、部品の欄が 1 つ減る。読み直していない `icon` の書き換えが効く点で、`tasktray-ghost-icon` の話し合いの決め 1 に反する。

## 18. 設計の関門

- 1 回目: 要件 96 個の全部が、設計の対応表に在ることを機械で確かめた。境界・依存・見直しのきっかけ・ファイルの一覧に空きは無い。直したのは 2 か所である。用語（パッシブモード）を要件に揃え、R2 が外れたときの直しを、交代モードの指令を変えない形に限った。
- 2 回目: 引いた行番号 2 か所（`tray.rs`・`ghost_swap/windows.rs`）を実物に合わせた。要件の大きな欠けは見つからなかった。決めの要る 7 点は `design.md` の「仮に決めたことと、残る危険」に置いた。

## 19. 要件に書き足すとよいこと

設計は仮の答えで進めた。話し合いで決まったら `requirements.md` を直す。

1. **8.1・8.4**: 「断られた登録を試し直している途中」の終わりが無い。「続けて 5 回断られたら、出ていないとみなす」のように境を書く。
2. **6.2**: 別れの台詞や切り替えの送り出しの途中に戻したときは、`OnWindowStateRestore` を送れない。「SHIORI が受け取れるようになってから送り、その前に終わったら送らない」と書く。
3. **8.4 と 13.3**: 切り離しの間にアイコンが使えなくなったときの順を書く。
4. **1.8**: 「そのゴーストのメニュー」を「メニュー」にする（ほかのゴーストのメニューの間も待つ形で進めるとき）。
