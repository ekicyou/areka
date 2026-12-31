# 設計の検証: tasktray-minimize

- 実施日: 2026-12-30（対象は `design.md`。要件は `requirements.md`、調べは `research.md`）
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 強み → GO/NO-GO）。対話なしで判定した。
- この環境は Linux なので、組み立て・テスト・実測はしていない。下の判断は、コードと文書を読んだ結果である。パスは、断りが無ければ `crates/` からの相対で書く。
- 判定: **GO**（重大な指摘 2 件を設計に反映してからタスクを作る）

## まとめ

設計は要件 1〜13 の全部を部品とテストに割り当てている。状態を席の部品に置き、判断を 1 つのモジュールに集める形は、今の層の向きに合う。設計が根拠に挙げた行のうち危険の大きいものは、実物と合っていた。重大な指摘は、前面を渡す先に「閉じると全部のゴーストが終わる窓」が入ることと、アイコンが「出ていない」と決める数え方が時間と結び付いていないことの 2 件である。どちらも骨組みを変えずに直せる。

## 重大な指摘

### 🔴 重大な指摘 1: 前面を渡す先に、タスクバーのボタンの窓が選ばれる

- **懸念**: `can_take_foreground` は、見えていて、最小化も覆い隠しもされず、`WS_EX_TOOLWINDOW`・`WS_EX_NOACTIVATE` の無い窓を通す。areka 自身のタスクバーのボタンの窓は `WS_POPUP|WS_SYSMENU`・`WS_EX_APPWINDOW`・0×0 で、OS の上では表示されている（`areka/src/taskbar_button.rs:122-149`）。だから条件を全部満たす。設計が除いているのは、ほかのゴーストの窓と Windows のタスクバーだけである。
- **影響**: ほかの普通の窓が無いか全部最小化されているとき、または起動してからほかの窓を前へ出していないときは、この窓が最初の候補になりうる。そこで Alt+F4 を押すと `on_taskbar_close` が「すべて終了」を始める（`areka-session/src/app_exit.rs:351-371`、`completed/taskbar-button/design.md:304` も同じことを書いている）。隠した 1 体が終わるのを防ぐ処理のせいで、全部のゴーストが終わる。
- **提案**: 渡す先から、自分のプロセスの窓を全部除く。同じ判定が `wintf/src/ecs/window/window_band.rs:374` の `os_is_ours` に在るので、`HeirFacts` に `ours: bool` を足して使う。`foreground_release_tests.rs` に「自分のプロセスの、道具の窓でない見える窓を飛ばす」を足す。あわせて、アイコンから Windows の標準のメニューへ逃げた道も書く。この道はボタンの窓を前面にしたまま戻さない（`areka/src/menu/trigger.rs:73-83`・`menu/win32.rs:49`）ので、前面が隠した窓でなくても同じことが起きる。アイコン化した刻みに限り、ボタンの窓が前面のときも渡すと決める。
- **つながる要件**: 1.6
- **根拠**: design.md「foreground_release」、D7、「Windows でしか測れない値」の R2

### 🔴 重大な指摘 2: 「続けて 5 回断られた」が約 10 秒にならず、エクスプローラーの立ち上げ直しの途中で自動の戻しが働く

- **懸念**: 設計は、試し直しが 2 秒ごとなので 5 回を約 10 秒と見て、`TaskbarCreated` が来るまで登録を呼ばないので回数は進まないとしている。実物の `refusals` は、時計の試し直しだけでなく、アイコンを送るたびに増える（`areka-reactor/src/reactor_thread/tray.rs` の `set` → `refresh` → `apply`）。アイコン化の出入りも、台本の `\![set,tasktrayicon,…]` もアイコンを送る。1 回断られると `pending` が立ち、2 秒ごとの試し直しも始まる。
- **影響**: `tasktray-ghost-icon` は、台本が毎秒差し替えることを想定している（同 design.md の D6）。後の `tasktray-icon-animation` は、こまの差し替えに同じ `set_icon` を使う（同 brief.md:91）。50 ミリ秒ごとのこまなら 5 回は 0.25 秒で届き、立ち上げ直しの途中で `Gone` になってゴーストが勝手に戻る。逆に時間切れで断られるときは、1 回の試し直しで 1 個しか当てない（同ファイルの `round`）ので、アイコンの数だけ遅れる。
- **提案**: `refusals` とは別の数を `Slot` に持つ。`RetryDue` の 1 回が済んだ時に、まだ `pending` のアイコン全部で 1 ずつ増やし、当たったときと `ShellRestarted` を受けたときに 0 に戻す。`set` では増やさない。`tray_placed_tests.rs` に「断られている間に `Set` を 10 回送っても偽が出ない」「時間切れが続く 2 個のアイコンが、同じ回に偽になる」を足す。R7 の説明と「仮に決めたこと」の 1 も、この数え方に直す。
- **つながる要件**: 8.4・8.1・7.9
- **根拠**: design.md「アイコンが使えるか」、「areka-reactor」、R7、「仮に決めたこと」の 1

## 設計の強み

1. **イベントと `Status` の順が、新しい仕組みなしで決まる**。`RaiseEvent` と `ExecutionState` は同じ `KanadeMsg` の受信箱に入り、kanade は 1 通の処理を応答まで済ませてから次を読む（`areka-kanade/src/actor.rs:137-260`）。同じスレッドから順に送るだけで、6.4 と 6.5 が両立する。
2. **9.1 と 9.2 の区別が、1 か所の呼び出しで付く**。`reseat_session` は、切り替え・ゴーストの読み直し・既定への戻しが通り、シェルやバルーンの切り替えと SHIORI だけの読み直しは通らない。窓を作る `commit_ghost_windows` はその後に呼ばれる（`areka-session/src/ghost_switch_boot.rs:437-438`）。

## 軽い指摘

> 今の形: `crate-tangle-interface` は着地済みで、`design.md` に読み替えの表は無い。先に要る spec は `tasktray-ghost-icon` だけである。

| # | 指摘 | 直し方 |
| --- | --- | --- |
| 1 | `tasktray-ghost-icon` を「先に要る唯一の spec」と書く一方、重なりの表と「残る危険」では `crate-tangle-interface` の着地を待つと書いていて、食い違う | 「Allowed Dependencies」に `crate-tangle-interface` も先に要ると書く |
| 2 | `crate-tangle-interface` の読み替えの表は、在る行は向こうの設計と合うが、足りない行が在る。`areka_input::hold` は `areka-runtime` へ移り、席の実行系と kanade の送り手は `SeatGhost`（`seat_ghost(world, seat)`）から読む形になる。向こうの `HiddenPlan` は `hidden` を 1 つしか返さない | 3 行を足す。畳む条件に要る `by_swap` は、`HiddenPlan` ではなく `SwapBoard` の `is_hidden` と `is_gated` から求めると書く |
| 3 | 「イベントを送れる」の意味は冒頭に在るが、部品の節に `Facts.events_ready` の求め方が無い。席の覚え `IconifyDesk.events_ready` は、SHIORI だけの読み直しの送り出しの間も真のままである（下ろすのは `rebuild_runtime_in_place` の中）。覚えだけを見ると、kanade が `change_pending` でイベントを捨て（`areka-kanade/src/schedule/change.rs:110-121`）、`minimizing` だけが立つ | 「覚えが真・`switch_in_flight` が無い・`seat_leaving` が偽」の 3 つの積と書き、`drive` の手順 2 と `restore` も同じ関数を読む。`iconify_seat_tests.rs` に送り出しの間の頼みと戻しを足す |
| 4 | 8.4 は戻した理由の記録を求めるが、`iconify_left` には `icon_lost` までしか無く、`refused`・`ended` などの理由が残らない | `iconify_left` に欄 `why`（`IconPresence::Gone` の語）を足す |
| 5 | `icon_presence::on_placed` が覚える「出た・出ていない」の置き場が、Data Models の表に無い | 席の部品として 1 行足す（書き手と読み手は `icon_presence`） |
| 6 | 迎え入れの段（切り替え先の起動の途中）の頼みは、判断の表では 6 に当たって預かる。9.4 は「切り替えの途中は断る」と書くので、読み手が迷う | 「断るのは前のゴーストの送り出しと写しの待ちまでで、迎え入れは 4.8 の起動と同じに預かる」と 1 文足す |
| 7 | 9.10 は、交代モードで隠れている席のメニューから頼んだときには当たらない。`to_running` が `NotDisplayed` で断る（`areka-session/src/ghost_swap/handover.rs:37-38`）ので、`director.rs` の `take` まで届かない | 今の断りのままにすると書き、相手のアイコンのクリックで戻せることを添える |
| 8 | 預かりの間に利用者が取り消す道が書かれていない。アイコンをクリックすると窓が手前に出るが、預かりは残り、後から消える | 取り消せないと書くか、アイコンのクリックで預かりを捨てると決める。後の方が利用者の意図に合う |
| 9 | 「話すときに手前に出る」は、隠れている間は字を見えない物と数え、働くのを待ち続ける（`areka-runtime/src/frame/raise_on_talk.rs:97-102,168-187`）。戻した刻みの後でもう 1 回手前へ出る | `restore` も手前へ出すので結果は同じと書き、1.4 のテストに 1 例足す |

## 減らせる所

- **`folds_for_swap` と `folded_for_swap`**: 表示中の席が交代モードで隠れるのは、`director.rs` の `take` の `from` と、交代モードに入るときの `sync_all` の 2 つである。この 2 か所で、アイコン化している席だけ `fold_balloons` を直に呼べば、覚えと、読み取りの名前で書き込む関数が要らなくなる。
- ほかに外せる部品は見つからなかった。`on_session_connection` は呼び手がまだ無いが、要件 13 と 11.3 のテストに要る。

## ほかの spec との食い違い

- `tasktray-ghost-icon`: 無い。`SeatIcon`・`OwnIcon`・`compose`・`send_current`・`probe_icon` の名前と、元の値だけを替える約束が一致する。
- `os-state-events`: 無い。`broadcast` の直後は向こうの手順 ⑷ の中で、終了の途中に何もしない手順 ⑴ より後である。
- `surface-restore-event`: 無い。`talk_playable` と `other_ghost_refusal(state, from)` の形が一致する。
- `crate-tangle-interface`: 上の軽い指摘 1・2 のとおり、足りない行が在る。

## 最終判断

**GO**。土台の向き・状態の置き場・イベントの順に食い違いは無く、重大な指摘は 2 件とも、1 つの部品の中の条件と数え方を直せば済む。

次にすること:
1. 設計の話し合いで、重大な指摘 1・2 と軽い指摘を `design.md` に反映する。
2. 反映した後に `/kiro-spec-tasks tasktray-minimize` でタスクを作る。
3. 実装は、`tasktray-ghost-icon` と `crate-tangle-interface` の着地の後に始める。

確かめていないこと: Windows での前面の移り方・戻した最初のフレーム・エクスプローラーの立ち上げ直しに掛かる時間（R1・R2・R7）と、SSP の実物（R6）。
