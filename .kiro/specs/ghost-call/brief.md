# Brief: ghost-call

> **0.1.0 の段**（2026-10-15 `/kiro-discovery`「版の段」）。開発者「複数ゴーストの同時起動→アプリ設計として可能だが、まだ出来ていない」。roadmap の「予約」の「多重ゴースト」を、土台の `multi-ghost-runtime` と本 spec の 2 本に分けた。本 spec は、利用者と台本が他のゴーストを**呼ぶ**働きと、呼ぶ・呼ばれる・周りへの知らせのイベントを持つ。下の「推す形」と「議題」は、要件の段で覆してよい。

## Problem

- `multi-ghost-runtime` が入っても、利用者が 2 体目を起こす手段が無い。SSP の利用者は、メニューの「他のゴーストを呼ぶ」で並べる。
- 台本の `\![call,ghost,…]` で相方のゴーストを呼ぶゴーストがある（ukadoc の記述例は `\![call,ghost,Emily/Phase4.5]`）。今の areka は `\![call,ghost]` を知らない命令として扱う。
- 呼ばれたゴーストは `OnGhostCalled` で、呼んだゴーストは `OnGhostCallComplete` で、ほかのゴーストは `OnOtherGhostBooted`・`OnOtherGhostClosed`・`OnOtherGhostChanged` で、互いの出入りを知る。今はどれも送らない。

## Current State（main `46123b00`・起票時の調べ）

- **`\![call,ghost]`**: `crates/areka/src/emo2_boot/consumer_ledger.rs`（943 行）に `("change","ghost")` → `ChangeSink` と、シェル・バルーンの着替えの行は在るが、`("call","ghost")` の行は無い。`emo2_boot/change_cue.rs`（119 行）は change/ghost だけを拾う。`check_script` は表に無い `\!` の名前を「知らない命令」と答える（roadmap「`\!` の名前を足す spec の共有の席」＝表に行を足し `consumer_ledger_agreement_tests.rs` に見本を足す）。
- **名前の解決**: 完了 `ghost-change-name-resolution` が `\![change,ghost,…]` のゴースト名（`lastinstalled`・`random` を含む）を解決する。同 spec の要件は `\![call,ghost,…]` を「多重ゴースト・α 後」として範囲外にした＝解決の関数を使い回せる見込み。
- **イベント**: `OnGhostCalling`・`OnGhostCalled`・`OnGhostCallComplete`・`OnOtherGhostTalk` は本番のコードに無い。`OnOtherGhostBooted` は `crates/areka/src/reference_brain.rs` に文字列で出るだけ。kanade が持つのは切り替えの `OnGhostChanging`／`OnGhostChanged`（`areka-ghost/src/runtime.rs`）。
- **メニュー**: `menu/ghost_frame.rs`（74 行）が切り替えの一覧を作る（チェックは `BootContext.current`）。`crates/areka-sylphya/src/vocab/shiori_resource.rs` に `callghosthistorybutton.caption`・`callghostrootbutton.caption` の語彙だけが在る。
- **MCP**: `get_active_ghost_list` は `multi-ghost-runtime` が全員を返す形にする。

### ukadoc（正典）

- `\![call,ghost,ゴースト名(,--option=raise-event)]`: ゴースト名のゴーストを呼ぶ。`lastinstalled`・`random` も可。`--option=raise-event` を付けると、メニューからの操作と同じく `OnGhostCalling` が通知される（付けなければ通知しない・SSP 2.4.74 以降）。
- `OnGhostCalling`（呼ぶ側・呼ぶ指示のとき）: Reference0＝呼ぶゴーストの本体側の名前・1＝`manual`／`automatic`・2＝ゴースト名・3＝パス。
- `OnGhostCalled`（呼ばれた側）: Reference0＝呼んだゴーストの本体側の名前・1＝呼び出し時のスクリプト・2＝名前・3＝パス・7＝呼ばれたゴーストのシェル名。SSP では 204 なら続けて `OnBoot`。
- `OnGhostCallComplete`（呼んだ側・呼ばれたゴーストが起動スクリプトを終えた後）: Reference0・1・2・7。
- `OnOtherGhostBooted`（無関係なゴースト・`OnGhostCallComplete` と同じとき）・`OnOtherGhostClosed`（複数起動中に他が終了）・`OnOtherGhostChanged`（他のゴーストの間で切り替わった）。

## Desired Outcome

1. 右クリックメニューに「他のゴーストを呼ぶ」の一覧が出て、選ぶと、そのゴーストが今のゴーストの隣で起動する。もう動いているゴーストは選べない（または印が付く・議題 1）。
2. 台本の `\![call,ghost,名前]`（`lastinstalled`・`random` を含む）で同じことが起き、`--option=raise-event` の有無で `OnGhostCalling` の通知が ukadoc どおりに分かれる。
3. 呼ぶ・呼ばれる・周りへの 6 つのイベント（`OnGhostCalling`・`OnGhostCalled`・`OnGhostCallComplete`・`OnOtherGhostBooted`・`OnOtherGhostClosed`・`OnOtherGhostChanged`）が、ukadoc の Reference の並びで届く。`OnGhostCalled` が 204 なら `OnBoot` に落ちる。
4. 呼べなかったとき（名前が無い・SHIORI が起きない）は、呼んだゴーストの台詞で伝わる（メッセージボックスを出さない・既定の失敗の伝え方に揃える）。
5. `check_script` が `\![call,ghost]` を知っている命令として答える。

## Approach

**推す形**（要件の段で覆してよい）: `multi-ghost-runtime` の「席を 1 つ足して起こす」口の上に、メニューと台本の入口を載せる。名前の解決は完了 `ghost-change-name-resolution` の関数を使い回す。周りへの知らせは、席の集まりを回して 1 体ずつ送る（送る順は議題 2）。

## Scope

- **In**: メニューの「他のゴーストを呼ぶ」／`\![call,ghost,…]` と `--option=raise-event`／6 つのイベント／呼べなかったときの伝え方／`check_script` の表と見本／網羅台帳の行（`sakura-script.toml`・`shiori-events` の該当行）・`doc/COMPAT_ARCHITECTURE.md` §8。
- **Out**: 複数の席の持ち方と 1 体の終了・すべて終了（`multi-ghost-runtime`）／`OnOtherGhostTalk`・`\![set,otherghosttalk]`・`\![raiseother]`（0.3.0 の覚え書き「ゴースト同士の掛け合い」）／`OnOtherGhostVanished`（消滅は予約）／呼んだ履歴のメニュー（`callghosthistorybutton`・議題 3）／`activeghostlist` のプロパティ（`property-catalog-lists`）。

## Boundary Candidates

- 呼ぶ入口（メニューの枠・台本の受け取り手）。
- 名前の解決（使い回し）。
- イベントの組み立てと配り先（呼ぶ側・呼ばれる側・周り）。

## Out of Boundary

- 席の集まり・止まる流れ・記憶（`multi-ghost-runtime`）。
- 他のゴーストの台詞を聞く・他のゴーストへイベントを投げる働き。

## Upstream / Downstream

- **Upstream**: `multi-ghost-runtime`（先に着地）・完了 `ghost-change-name-resolution`・完了 `mcp-author-tools`（`check_script` の表）。
- **Downstream**: 0.3.0 の覚え書き「ゴースト同士の掛け合い」・`property-catalog-lists`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `\![…]` の名前を足す spec（`consumer_ledger.rs` の共有の席・互いに直列）・`mcp-reload`（`consumer_ledger.rs`）・タスクトレイの 3 本（windows-reactor 待ち・同じ表に行を足す）。

## Constraints

- `consumer_ledger.rs` は 943 行＝足す前に中のテスト（約 500 行）を兄弟のファイルへ出す（roadmap の上限の欄）。
- メッセージボックスを出さない。失敗は既定の伝え方（ゴーストの台詞）に揃える。
- 決定論テスト網羅・ログ無し失敗経路の禁止。

## 議題（要件の段で決める）

1. もう動いているゴーストをメニューでどう見せるか（出さない・選べない・印を付ける）。
2. 周りへの知らせの順（呼んだ側の `OnGhostCallComplete` と、無関係なゴーストの `OnOtherGhostBooted` は「同じとき」＝どちらを先に送るか）。
3. 呼んだ履歴のメニュー（`callghosthistorybutton`）を本 spec に入れるか。
4. 件 1 の直し方（(i) 途中の行き先も「居る」と数える／(ii) `boot_into` の時点で確かめ直す）。

## 件 1: 席の行き先の判定の競合（2026-12-06 棚卸㊿の後に `seat-switch-target-race` からまとめた・区分 B）

- **出どころ**: `multi-ghost-closing` の完了の棚卸で別の spec（`seat-switch-target-race`）として起票し、棚卸㊿の後に開発者の決め（「まとめましょう」）でこの spec の件にした。2 体目を起こすこの spec の入口が同じ判定を使い、触る場所も同じため。
- **問題**: 2 体以上のゴーストが動いているとき、ある席の切り替え（または既定のゴーストへの戻し）を受け付けてから、切り替え先を実際に起こす（`boot_into`）までの間がある。その間にほかの席が同じ既定・同じ切り替え先への切り替えを受け付けると、同じゴーストが 2 つの席で二重に起きうる。例＝席 A でぱすたへの切り替えを受け付け、ぱすたが起きる前に席 B でもぱすたへの切り替えを受け付けると、どちらの確かめにも「ぱすたはどこにも居ない」と見えて 2 体起きる。細い競合で、実機ではまだ見ていない。
- **今の形**（main `a03fe3d2`）: 「行き先はほかの席に居るか」の判定は 3 か所で、どれも動いている席しか見ない＝`crates/areka-session/src/ghost_switch_entry.rs` の `other_seat_of`（受け付けと、`random`・`lastinstalled` の候補の絞り）・`seat_closing.rs` の `default_elsewhere`（`ghost_switch_boot.rs` の既定へ戻すときと `seat_closing.rs` の中）・`ghost_seat_extra.rs` の `boot_extra_seat` の `DuplicateGhost`（`ghost_seats.rs` の `GhostSeats::seat_of_folder`）。切り替えの途中の行き先は席ごとの予約 `SwitchInFlight`（`ghost_switch.rs`）に在る。`boot_into`（`ghost_switch_boot.rs`）は確かめ直さない。
- **望む形**: 同じゴーストが 2 つの席で同時に起きることが無い。受け付けの入口・既定へ戻す処理・2 体目を起こす口（この spec の新しい入口を含む）が、1 か所にまとめた同じ規則で判定する。判定の分かれ目は決定論のテストで固める。
- **直し方は 2 通り**（振る舞いが違う＝議題 4）: (i) 切り替えの途中の行き先も「居る」と数える。相手の切り替えが失敗すると、落ちた席は既定へ戻れずに降ろされる。(ii) `boot_into` の時点で確かめ直し、後から来た方を断るか、行き先を変える。受け付け済みの切り替えの結果が変わる。
- **範囲**: In＝3 か所の判定を共有の 1 つにそろえること・二重起動の競合を再現する決定論のテスト。Out＝1 体だけのときの振る舞い・席の結線や窓の作りかた（`multi-ghost-runtime` の持ち物）・止まり方と記憶（`multi-ghost-closing` の持ち物）。
- **触るファイル**: `ghost_switch_entry.rs`・`seat_closing.rs`・`ghost_seat_extra.rs`・共有の判定の置き場（`ghost_seats.rs` か `ghost_switch.rs`）・(ii) なら `ghost_switch_boot.rs`・決定論テストの新しいファイル。`ghost_switch_notice.rs` は判定を持たない（`has_other_seat` だけ）。
- **規模**: 4〜6 タスク（この spec の 14〜20 に含む）。
- **決まり**: 1 フレーム遅らせる解は取らない（状態の持ち方で 0 フレームで解く）。ベースウェアに判断やモードを足さない（イベントを投げ、台本を再生する仕組みのまま直す）。

## 2026-12-06 棚卸㊿の再測定（main a03fe3d2）
- 前提の変化: ✅ `multi-ghost-closing`（PR#555）が着地した。席ごとの切り替えが入り、2 体以上での `MultipleSeats` の断りは無くなった（`OnOtherGhostChanged` はその上に乗る）。席を降ろすのは `crates/areka-session/src/seat_closing.rs` の `take_down_seat`（`OnOtherGhostClosed` の起点は `ghost_quit.rs` でなくここ）。前回の並びの復元（`seat_extra_boot.rs` の `boot_restored`・由来 `Startup`）と名簿 `seat_roster.rs` が入った＝由来「呼ばれた」が名簿と起動中の印を書くか（`ghost_seats.rs` の `GhostSeatOrigin::writes_app_scope`・今は `Startup` だけ）を決める要がある。✅ `idle-cpu-load`（PR#557）で刻みを省く門が既定で入った＝台本の受け取り手は送った後に `TickWaker::new().wake()` を呼ぶ（`change_cue.rs` 118 行が手本・呼ばないと次の刻みまで待つ）。そのほかは前回のとおり（2 体目を起こす口 `boot_extra_seat`・`--test-extra-ghost`・席を持つメニュー・知らせは今の `KanadeMsg::RaiseEvent`・kanade の `BootOrigin` に「呼ばれた」を 1 種足す）。
- 触るファイル: `crates/areka-runtime/src/{consumer_ledger 404, consumer_ledger_test_support 163, script_restriction 122}.rs` と受け取り手の新しいファイル（`change_cue.rs` 125 には触らない・結線は `areka-session/src/runtime_boot.rs`）・`crates/areka/src/menu/{mod.rs 439, ghost_frame.rs 82}` と新しい枠（枠の登録は今 `main.rs` 383〜387 行に並ぶ＝`main.rs` に足すと `windows-rs-boundary-prep` と重なるので、`ghost_frame::register` の中か `menu/mod.rs` から登録する）・`crates/areka-session/src/{ghost_seat_extra 144, ghost_seats 307（由来）, ghost_switch_notice 275（`Steady`＝`OnGhostCallComplete`・`OnOtherGhostChanged`）, seat_closing 488（`OnOtherGhostClosed`）}.rs`・kanade の `change.rs` 188・`schedule/boot.rs` 357（`OnGhostCalled` が 204 なら `OnBoot`）・`crates/areka/src/install/startup.rs` 478・`dist/README.txt`（75 行の `--option callghost`）・網羅台帳 `sakura-script.toml`・`shiori.toml` の行・`doc/COMPAT_ARCHITECTURE.md` §8。`ghost_quit.rs` は触らない見込み。
- 規模: 14〜20 タスク（本体 10〜14 ＋ 件 1 の 4〜6・上限 20 の際＝設計で越えそうなら件 1 を判定の共有と 3 か所への当てはめに絞る）。件 1 で `ghost_switch_entry.rs`（342）・(ii) なら `ghost_switch_boot.rs`（399）が触るファイルに加わる。
- 先に要るもの: 働きの上では無い（依存の木の先頭）。席の行き先の判定の競合は件 1 として自分で直す。ファイルの重なり: `windows-rs-migration`（全部）だけ。`windows-rs-boundary-prep` とは本体の `main.rs` に触らなければ 0（メニューの枠は `ghost_frame::register` の中か `menu/mod.rs` から登録する）。`mcp-ssp-catch-up` とは、こちらが kanade の `msg.rs`・`actor.rs`・`lib.rs` に、あちらが `schedule/boot.rs`・`change.rs` に触らなければ 0。`idle-memory-growth` とは、あちらの測りの段が `tools/perf/` と診断のファイルだけなら 0。依存の席・emo-text の席は使わない。
- 優先度の区分: A（開発者「複数ゴーストの同時起動→アプリ設計として可能だが、まだ出来ていない」）。
- 要件定義のモデル: Opus のまま（イベントと Reference の並びは ukadoc、名前の解決は完了 `ghost-change-name-resolution` の使い回し、起こす口と席の由来は `multi-ghost-runtime` の前例、起動の出どころの 1 種は `Reloaded`・`Updated` の前例どおり、知らせは今の kanade の行列に乗る）。
- 分割の案: 切らない。`seat-switch-target-race` は件 1 としてまとめた（直し方の (i)／(ii) は議題 4）。
- 見つけた穴・古くなった記述: Current State と Constraints の `emo2_boot/` のパスと行数（`consumer_ledger.rs` 943 行・テストを兄弟へ出す）は古い（今は `crates/areka-runtime/src/consumer_ledger.rs` 404 行）。`reference_brain.rs` は無い。メニューの印は `BootContext.current` でなく席の `seat_current`。Scope の Out と Out of Boundary の「1 体の終了・すべて終了・止まる流れ・記憶（`multi-ghost-runtime`）」は `multi-ghost-closing` の持ち物。下の申し送りの `callghost_request` は無くなり、`--option callghost` は今は「起動するゴーストを選ぶ」だけ（`install/startup.rs` の `CallGhost::Choose`・切り替えも 2 体目の起動もしない＝`dist/README.txt` 75 行目）。2 体目として呼ぶ形へ移すかは要件の段で決める。

## 2026-10-30 `startup-install-option` からの申し送り
- 起動オプション `--option callghost`（`--install` で入れた最後のゴーストを起こす）は、いまはメニューの「ゴースト」と同じ切り替え（`GhostSpec::Folder`・知らせあり・Reference1 `manual`）で今のゴーストと入れ替える（`crates/areka/src/install/startup.rs` の `callghost_request`・要件討議 議題 1）。
- 正典の「呼び出される」は 2 体目として呼ぶ形なので、この spec で 2 体目を呼ぶ働きが着地したら、`callghost` をその形（今のゴーストを残して入れたゴーストを呼ぶ）へ移すこと。移すときは `startup.rs` の `callghost_request` と `decide_call_ghost`、`dist/README.txt` の `--option callghost` の行を直す。
