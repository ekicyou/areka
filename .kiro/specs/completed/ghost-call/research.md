# ギャップ分析: ghost-call

- 対象: `.kiro/specs/completed/ghost-call/requirements.md`（要件 1〜13・未決の点 1〜13）
- 基準: ワークツリーの `main` 相当（`28f5e9e06` の上の `a6fd638ad`）
- 調べ方: 既存コードを Grep/Read で読み、ukadoc は MCP（`list_shiori_event`・`list_sakura_script`）で引き直した。SSP の測りはしていない（★の議題は要件討議の前に SSP/2.9.42 の MCP で測る前提のまま）。

## 1. 要約

- **土台は揃っている**: 2 体目を起こす口 `boot_extra_seat`（`crates/areka-session/src/ghost_seat_extra.rs`）、席の表と由来（`ghost_seats.rs` の `GhostSeats`・`GhostSeatOrigin`）、名前の解決（`crates/areka-runtime/src/special_name.rs` の `resolve_special_name` と `ghost_switch_entry.rs` の `resolve_switch_target`）、起動の根の表（`crates/areka-kanade/src/schedule/boot.rs` の `boot_root`・BootType の 204 → `OnBoot` の腕は根を問わず効く）、台詞の切れ目の口（`KanadeMsg::AwaitTalkGap`＋`GapRaise`・`OnShellChanging` が手本）、汎用の通知の入口（`KanadeMsg::RaiseEvent`）、メニューの項目の `enabled`／`checked`。
- **足りないもの**: `\![call,ghost]` の受け口と台帳の行、メニューの 14 番目の枠、kanade の起動の由来「呼ばれた」、呼び出しの途中を持つ席ごとの予約（`SwitchInFlight` に当たるもの）、6 つのイベントの許可表の行、**台本の文字列を UI へ返す道**（`OnGhostCalled` の Ref1・`OnGhostCallComplete`／`OnOtherGhostBooted` の Ref1・`OnOtherGhostChanged` の Ref3・`OnOtherGhostClosed` の Ref1 の材料が今の UI に届かない）、件 1 の共有の判定。
- **件 1 の実態**: 「行き先はほかの席に居るか」の判定は 3 か所で、**見る物も比べ方もばらばら**（2 か所はセッションの表を絶対パスで、1 か所は席の今の決めをフォルダ名で比べる）。どれも `SwitchInFlight.target` を見ない。ブリーフの記述どおりの競合に加え、パスで比べる 2 か所はユーザーの置き場への写し（`writable_copy`）で同じゴーストを取り逃す恐れがある（要確認）。
- **ウェーブの約束との衝突**: 6 つのイベントと `OnGhostCalling` の印は kanade の `schedule/events.rs` の `ALLOWED_EVENT_IDS`、項目名は `schedule/resources.rs` の `ALLOWED_RESOURCE_IDS` に行を足す要がある（約束の「kanade は `change.rs`・`schedule/boot.rs` だけ」の外）。台本の文字列を返す道を kanade に足すなら `schedule/talk_gap.rs`・`msg.rs`（`KanadeStopped`）にも及ぶ。`--option callghost` を「起動の後に呼ぶ」へ移すと、起動の順を持つ本体の `main.rs`（238〜239 行）に触れたくなる。
- **要件 9.5 の仮定は前例と逆向き**: `doc/COMPAT_ARCHITECTURE.md` §8 の 2 行（切替の失敗・シェル／バルーンの切替の失敗）は「areka 独自のイベントを作っても受ける辞書がどのゴーストにも無い」を理由に**失敗の新しいイベントを作らない**と決めている。今の areka に「呼んだゴーストへ失敗を伝える」仕組みは無い。

## 2. 今の姿（調べた資産）

### 2.1 2 体目を起こす口と席

| 資産 | 場所 | 中身と本 spec への効き |
|---|---|---|
| `boot_extra_seat(world, ghost_dir, origin)` | `areka-session/src/ghost_seat_extra.rs` | 同じフォルダの席が在れば `DuplicateGhost`・フォルダが無ければ `NotFound`・バルーン／窓が読めなければ `Unreadable`・起こせなければ `BootFailed`。断るときは記録してから `Err`、席も窓も残さない（要件 9.3 の形はほぼこのまま）。**kanade への起動の由来は `BootOrigin::Plain` に固定**（呼び出しには引数化が要る）。`origin.writes_app_scope()` なら名簿へ `add`、失敗で `withdraw`（要件 11.1・11.2 の形）。 |
| 呼び手 | `areka/src/seat_extra_boot.rs` | `boot_extras`（`--test-extra-ghost`・由来 `TestEntry`）と `boot_restored`（前回の並び・由来 `Startup`）。本体の `main.rs` 238〜239 行が 1 体目の直後に呼ぶ。 |
| `GhostSeatOrigin` | `areka-session/src/ghost_seats.rs` | `Startup`・`TestEntry` の 2 種。`writes_app_scope()` は `Startup` だけ真。呼ばれた席の由来（`Called` を足すか `Startup` を使うか）が要る。 |
| `GhostSeats::seat_of_folder` | 同上 | セッションの居る席だけを**絶対パスの文字列**で比べる。切替の途中で `take` されたセッションの席は見えない。 |
| `seat_current` / `GhostSeatCurrent` | 同上 | 席の今の決め（ゴースト・バルーン）。切替では `reseat_session`（起こし終えた後）で書き換わる＝受け付けから起動までは前のゴーストのまま。 |
| `seat_session` | 同上 | 席を据え、App の範囲を書く由来なら名簿へ結び、起動できていれば `running` を書く。 |

### 2.2 切替の流れ（件 1 と `OnOtherGhostChanged` の起点）

- 入口 `request_ghost_switch_with`（`ghost_switch_entry.rs`）: 予約 → 更新中 → 文脈 → 特別な名前（候補は `other_seat_of` で絞る）→ 目録の突き合わせ → `other_seat_of` で断る → `accept_switch` が kanade へ `ChangeGhost` を送り、席に `SwitchInFlight { target, prev, stage: SendOff, … }` を立てる。
- 送り出しの握手が終わると `on_ghost_stopped` → `switch_to`（`ghost_switch_boot.rs`）: 写し待ちなら `CopyWait`、そうでなければ `take_down` → 名簿の `replace` → 窓を閉じる → `overwrite_between`（`hold_between` で保留しうる）→ `boot_into`（同期）→ 段 `Welcoming`。
- 定常到達は `on_notice(Steady)` → `record_steady_memory` → `end_switch`。ここが「切り替え先が起き終えた」の今の唯一の目印だが、kanade の `Steady` は **basewareversion の完了で出る＝起動の台詞の再生の完了ではない**（`boot.rs` の `to_baseware_version` は挨拶を「fire-and-forget」で始める）。
- 既定へ戻す `switch_to_default`: `is_closing` → `default_elsewhere`（ほかの席に既定が居れば降ろす）→ 既定のフォルダを `writable_copy` → `take_down` → `boot_into`。
- `ChangeHandoff.script`（`OnGhostChanging` の台本）は `switch_to` で `BootOrigin::ChangedFrom.script` に載る＝`OnOtherGhostChanged` の Ref2 の材料は在る（予約へ控える要がある）。

### 2.3 席を降ろす流れ（`OnOtherGhostClosed` の起点）

- `seat_closing.rs` の `on_seat_stopped` が「1 体の終了の握手（`Handshake`）・台本の `\-`（`ScriptEnd`）・SHIORI の失敗（`Fault`）・強制（`Forced`）」を振り分け、ほかの席が在れば `take_down_seat`、無ければ `quit_without_reservation`。失敗で既定がほかの席に居なければ `fall_back_seat`。既定へ戻せなければ `on_seat_lost` → `take_down_seat(StopHow::Lost)`。
- 「すべて終了」は `request_close_all` が `SeatClosing.all` を立てる・`app_ending` も旗が在る＝要件 7.3（全員が止まる場面で送らない）の判定材料は揃っている。
- **終わったゴーストの最後の台本は UI に届かない**（`KanadeStopped` は `cause` と `handoff` だけ・`msg.rs`）。

### 2.4 kanade

| 資産 | 場所 | 効き |
|---|---|---|
| `BootOrigin` | `areka-kanade/src/change.rs` | `Plain`・`ChangedFrom`・`Halted`・`Updated{id,references}`・`Reloaded`。「呼ばれた」は無い。`Updated` は形が近いが「204 でも `OnBoot` へ続けない」で逆。 |
| `boot_root` | `schedule/boot.rs` | `first_boot` が最優先（要件 5.4 の形はそのまま）。根を返せば BootType で待ち、`NoContent` は `Updated` を除き `OnBoot` へ落ちる＝**`OnGhostCalled` の 204 → `OnBoot` は根の行を足すだけで入る**。根の組み立ては `events::raise(id, refs, Get, snapshot)` で許可表を通さない（`Updated` が前例）。 |
| `KanadeNotice::Steady` | `change.rs` | 中身なし。起動の台本も持たない。 |
| `KanadeMsg::RaiseEvent` | `msg.rs` | 許可表 `ALLOWED_EVENT_IDS` に在る名前だけ・定常でだけ送る。返事は `RaiseOutcome`（`Script`／`NoReply` 等）で**台本の文字列は返らない**。 |
| `KanadeMsg::AwaitTalkGap { raise: Option<GapRaise>, reply }` | `msg.rs`・`schedule/talk_gap.rs` | 印のイベントを送ってその台詞の終わり（`MarkedEnd::Completed`／`Replaced`／`NoTalk`）か利用者の中断（`CancelledByUser`）を 1 回返す。印は許可表の名前に限る。**見張りは kanade ごとに高々 1 つ**（次の依頼で古い返信端を捨てる）＝シェル切替・読み直しと同じ席で重なると片方が落ちる。台本の文字列は返らない。 |
| `ALLOWED_EVENT_IDS` | `schedule/events.rs` | 6 つのイベントは無い。areka だけのイベントも 1 つも無い。 |
| `ALLOWED_RESOURCE_IDS` | `schedule/resources.rs` | `callghostrootbutton.caption` は無い（語彙は `areka-sylphya/src/vocab/shiori_resource.rs` 120 行に在る）。 |

### 2.5 台本の受け口と台帳

- `areka-runtime/src/change_cue.rs` の `ChangeCueSink` が `("change","ghost")` だけを自己選別し、名前・`raise_event` を `ChangeRequestRaw` で送り、送れたら `TickWaker::new().wake()`（要件 2.6 の手本）。空の名前・知らない option の記録の形も同じ（要件 2.4・2.5 の手本）。
- `consumer_ledger.rs`（404 行）の表に `("call", Some("ghost"), …)` の行が無い＝`check_script` は知らない命令と答える。見本は `consumer_ledger_agreement_tests.rs`・`consumer_ledger_test_support.rs`。
- `script_restriction.rs` に `call,ghost` の行は無い（要件 2.7「出どころで断らない」は行を足さなければ満たす）。
- 結線は `areka-session/src/runtime_boot.rs` の `runtime_sinks`（チャンネルを作り sink を並べる）と `switch_seat.rs` の `hold_switch_lines`／`bind_pending_switch_lines`（席を据えるときに受信端を席の表へ）。

### 2.6 メニュー

- `menu/mod.rs` の `Frame`（13 種・宣言順＝並び順・`ORDER`）、`menu/captions.rs` の表（リソース名・枠・既定の名前）、`menu/ghost_frame.rs`（目録 `list_ghosts` の並びで子を作り、`seat_current` のフォルダに `checked`）。`MenuItem` は `enabled` と `checked` を持ち、`win32.rs` が `MF_GRAYED` と印を出す＝「印を付けて選べない」は今の語彙で書ける。
- 枠の登録は本体の `main.rs` 383〜391 行に並ぶ（約束どおり `ghost_frame::register` の中から足すことはできる）。

### 2.7 `--option callghost`

- `areka/src/install/startup.rs` の `decide_call_ghost` → `CallGhost::Choose { folder }` が起動するゴーストの選びへ流れる（161〜163 行）。切替も 2 体目の起動もしない（`dist/README.txt` 44・75 行）。
- 起動の順は本体の `main.rs`（`boot_first_ghost` → `boot_restored` → `boot_extras`）。

### 2.8 文書と台帳

- 網羅台帳: `doc/ukadoc-coverage/ledger/sakura-script.toml` 749 行（`call,ghost`・`absent`・D1）、`shiori.toml` の 6 行（3038・3062・3086・4675・4697・4719 行・どれも `absent`）。
- `doc/COMPAT_ARCHITECTURE.md` §8: 「起動の根は常に 1 つ」（308 行・「範囲外の根（`OnGhostCalled`・`OnVanished`）は表に行を足すだけで入る」と明記）、「切替に失敗したことの知らせ方」（319 行）、「シェル・バルーンの切替の途中で失敗したとき」（362 行）。
- `doc/shiori/fragments/events/01.lifecycle.toml` に `OnGhostCalled`・`OnOtherGhostClosed` などの解説の項が在る（実装の状態を書く欄が在るかは要確認・要件 12 の一覧に無い）。

## 3. 要件と資産の対応

| 要件 | 使える資産 | ギャップ | 区分 |
|---|---|---|---|
| 1.1〜1.3 メニューの一覧・印・選べない | `ghost_frame.rs` の作り・`MenuItem.enabled/checked` | 新しい枠（`Frame` に 1 種・`ORDER`・`captions` の行）。「途中の行き先も動いている」を引く共有の判定（件 1 と同じ） | Missing |
| 1.4 `callghostrootbutton.caption` | `captions.rs` の表・照会の仕組み | kanade の `ALLOWED_RESOURCE_IDS` に 1 行（約束の外） | Missing / Constraint |
| 1.5・4.1〜4.4 `OnGhostCalling` と台詞を待つ | `AwaitTalkGap`＋`GapRaise`（`OnShellChanging` の前例・`shell_balloon_switch.rs`） | 許可表に `OnGhostCalling`。台本の文字列（`OnGhostCalled` の Ref1）が返らない。見張りが 1 つ＝同じ席のシェル切替・読み直しと重なると落ちる | Missing / Unknown |
| 4.5 呼ぶ側が止まりかけ・切替中なら断る | `is_closing`・`switch_in_flight` | 呼び出しの入口に判定を足すだけ | Missing（小） |
| 2.1〜2.7 `\![call,ghost]` | `ChangeCueSink` の形・`TickWaker` | 新しい受け口（`change_cue.rs` に触らない約束）・台帳の行・結線（`runtime_boot.rs`・`switch_seat.rs`）・取り出しの系 | Missing |
| 3.1〜3.5 名前の解決 | `resolve_switch_target`・`resolve_special_name`・`LastInstalledGhost` | `random` の候補から「動いている＋途中の行き先」を外す前処理。`resolve_special_name` は `sequential` を特別扱いするので、要件 3.5 の「特別扱いしない」は呼ぶ側で `sequential` を素通しにする分岐が要る。`resolve_switch_target` は `pub(crate)`＝同じ crate からは使える | Missing（小） |
| 5.1〜5.5 `OnGhostCalled` と 204 → `OnBoot` | `boot_root` の表・BootType の腕 | `BootOrigin` に 1 種（`change.rs`）＋`boot_root` に 1 行（`boot.rs`）。`boot_extra_seat` の起動の由来の引数化 | Missing（約束の中） |
| 5.6 窓とバルーンの置き場所 | `boot_extra_seat` の `prepare_ghost_windows`／`commit_ghost_windows` | なし | — |
| 6.1〜6.6 `OnGhostCallComplete`・`OnOtherGhostBooted` | `RaiseEvent`・`in_boot_order`・`Steady` の通知 | 呼び出しの途中を持つ席ごとの予約。「起動の台詞の終わり」の目印（`Steady` の後に `AwaitTalkGap` で待つ形が候補）。起動の台本の文字列（Ref1）が UI に無い。許可表に 2 行 | Missing / Unknown |
| 7.1〜7.4 `OnOtherGhostClosed` | `take_down_seat`・`SeatClosing.all`・`app_ending` | 送り先の列挙と送らない場面の判定。終わったゴーストの最後の台本（Ref1）が UI に無い。許可表に 1 行 | Missing / Unknown |
| 8.1〜8.4 `OnOtherGhostChanged` | `on_notice(Steady)` の `end_switch`・`ChangeHandoff.script` | `SwitchInFlight` へ前のゴーストの名前・シェル名・台本を控える。切り替え先の起動の台本（Ref3）が UI に無い。「起動の台詞を終えたとき」の目印。許可表に 1 行 | Missing / Unknown |
| 9.1〜9.4・9.6 呼べなかった | `ExtraSeatRefusal`・`NameResolution::Unresolved` の記録 | 呼び出しの入口の記録の語彙をそろえる | Missing（小） |
| 9.5 呼んだゴーストへ失敗を知らせる | なし | 仕組みが無い。§8 の前例（失敗の新しいイベントを作らない）と逆向き | Missing / Constraint |
| 10.1〜10.8 件 1 | 3 か所の判定・`SwitchInFlight` | 共有の判定 1 つ（動いている席＋途中の行き先・同じ比べ方）と当てはめ。決定論テスト | Missing |
| 11.1〜11.3 記憶 | `writes_app_scope`・名簿の `add`／`withdraw`・`seat_session` | 呼ばれた席の由来が名簿を書くか（`Startup` を使う／`Called` を足して真にする） | Missing（小） |
| 11.4・11.5 `--option callghost` | `decide_call_ghost`・`boot_restored` の位置 | 「起動の後に呼ぶ」口。今の起動の順は `main.rs` が持つ | Missing / Constraint |
| 12.1〜12.4 道具と文書 | 台帳・§8・説明書 | 行の書き換え | Missing（小） |
| 13.1〜13.4 1 体のとき・記録・テスト・MCP | 席の表・`get_active_ghost_list` | MCP は席の表から引くので追加の作業は無い見込み | — |

## 4. 件 1（席の行き先の判定の競合）の詳細

### 4.1 今の 3 か所

| 判定 | 場所 | 見る物 | 比べ方 | 途中の行き先 |
|---|---|---|---|---|
| `other_seat_of` | `ghost_switch_entry.rs` 末尾（受け付けと `random`・`lastinstalled` の候補の絞り） | `GhostSeats`（セッションの居る席） | 絶対パスの文字列（`same_folder`） | 見ない |
| `default_elsewhere` | `seat_closing.rs` 391 行（`switch_to_default` と `on_seat_stopped` の失敗の戻し） | `GhostSeatIndex` の席の `seat_current().ghost.folder` | フォルダ名（`same_folder_name`） | 見ない（途中の席は前のゴーストのまま数える） |
| `DuplicateGhost` | `ghost_seat_extra.rs`（`boot_extra_seat`） | `GhostSeats::seat_of_folder` | 絶対パスの文字列 | 見ない |

- 途中の行き先は席ごとの `SwitchInFlight.target`（`dir`・`folder`）に在る。予約の段は `SendOff`・`CopyWait`・`Welcoming{Target|Default}`。`fall_back_seat` も `Welcoming{Default}` の予約を立ててから既定を起こす。
- 窓が開く時間: 受け付け（`SendOff`）から `boot_into` が `reseat_session` するまで。`OnGhostChanging` の台詞・`OnClose` の握手・写し（`CopyWait`）・`hold_between`（インストールの上書き）の間は数フレームから数秒に及びうる。台本の取り出しは同じ系の中で席を順に回すので、同じフレームの中でも 2 つの席の要求が続けて受け付けられうる。
- `take_down` の後から `reseat_session` まで席の表にセッションが無い（`boot_into` は同期なので、ふつうは同じ関数の中で閉じる。`hold_between` のときだけ外へ漏れる）。
- 比べ方の食い違い: パスで比べる 2 か所は、同じゴーストがユーザーの置き場への写し（`writable_copy`・`switch_copy`）と元の置き場の 2 か所に在るとき、目録の項目のパスと席のセッションのパスがずれて「居ない」と見る恐れがある（目録 `list_ghosts` が同じフォルダ名をどちらの置き場で返すかによる＝**要確認**）。フォルダ名で比べる `default_elsewhere` とは結果が分かれうる。

### 4.2 直し方の比べ（議題 4）

| 観点 | (i) 途中の行き先も「居る」と数える | (ii) `boot_into` の時点で確かめ直す |
|---|---|---|
| 判定の置き場 | 受け付けの時点で 1 回（共有の関数が `GhostSeats`／`seat_current` と全席の `SwitchInFlight.target` を見る） | 受け付けに加え `switch_to`／`switch_to_default`／`boot_extra_seat` の起こす直前 |
| 受け付けた要求の結果 | 変わらない（後から来た方が受け付けで断られる） | 後から変わる（受け付け済みの切替が起動の直前で断られる・行き先を変える） |
| 断られた後の席 | 受け付けで断るので席は前のゴーストのまま | 前のゴーストは降ろし済み＝既定へ戻すか降ろすかが要る（新しい分岐） |
| 既定へ戻す処理 | 既定がほかの席の途中の行き先に居れば戻せず降ろす（要件 10.5） | 起こす直前に既定がほかの席に居れば降ろす（今と同じ） |
| 1 フレーム遅らせない | 満たす（状態の持ち方で決まる） | 満たす |
| テスト | 受け付けの組み合わせを並べるだけで決定論になる | 段（`SendOff`／`CopyWait`／`hold_between`）ごとの組み合わせが要る |

- 「途中の行き先」に数える範囲の細目（`Welcoming` で起こし終えた後は席の表と重なる・`Welcoming{Default}` の既定・`CopyWait`・読み直しの自分自身への切替〔同じフォルダ〕）は設計で決める。読み直しは同じ席の同じフォルダなので、共有の判定は「自分の席を除く」を保てば影響しない見込み。
- 呼び出しの途中（`OnGhostCalling` の台詞を待っている間の呼ばれる側）も同じ規則で「居る」に数える要がある（要件 1.3・3.3・9.2 の「呼び出しの途中の行き先」）。呼び出しの予約を `SwitchInFlight` と別の席の表に持つなら、共有の判定は両方を見る。

## 5. 実装の進め方の案

### 案 A: 既存の部品に足す（切替の入口と予約を広げる）

- `SwitchInFlight` の仲間として呼び出しも入口 `ghost_switch` に入れる（`GhostSpec`・判定・予約を共用し、`SwitchRequest` に「切替か呼び出しか」を足す）。kanade 側は `ChangeGhost` を流用せず、呼ぶ側には `AwaitTalkGap`、呼ばれる側は `boot_extra_seat`。
- 利点: 名前の解決・断りの記録・予約の判定が 1 本の入口に集まり、件 1 の共有の判定が自然に 1 か所になる。
- 欠点: `ghost_switch_entry.rs`（342 行）・`ghost_switch.rs` の意味が「切替」から広がり、`SwitchStage`（送り出しの握手を前提にした段）と呼び出しの段（呼ぶ側は止まらない）が噛み合わない。`end_switch` が読み直しの窓口へ告げる約束（`reload::on_switch_end`）に呼び出しを混ぜない工夫が要る。

### 案 B: 呼び出しを新しい部品として作る

- areka-session に呼び出しの入口と席ごとの予約（例: `ghost_call.rs`・`CallInFlight`）、6 つのイベントの配り役（例: `ghost_call_notice.rs`・周りへの列挙と送らない場面の判定）、件 1 の共有の判定（`ghost_seats.rs` か新しいファイル）を新しく置く。areka-runtime に `\![call,ghost]` の受け口の新しいファイル。本体に「他のゴーストを呼ぶ」枠の新しいファイル。
- 利点: 切替の段の作りに触れずに済む。テストを呼び出しだけで組める。
- 欠点: 名前の解決（`random` の候補の絞り・`lastinstalled`）と断りの記録を切替と二重に持つ恐れ。共有の判定を両方の入口から呼ぶ配線が要る。

### 案 C: 混ぜる（推す形の候補）

- 新しく作る: 呼び出しの入口と `CallInFlight`、周りへの知らせの配り役、`\![call,ghost]` の受け口、メニューの枠。
- 既存へ足す: 共有の判定（`ghost_seats.rs` に 1 つ・3 か所と呼び出しの入口が呼ぶ）、名前の解決は `resolve_switch_target`／`resolve_special_name` を呼ぶ（候補の前処理だけ呼び出し側）、`boot_extra_seat` に起動の由来の引数、`BootOrigin` に 1 種と `boot_root` に 1 行、`SwitchInFlight` に `OnOtherGhostChanged` の材料（前のゴーストの名前・シェル名・`OnGhostChanging` の台本）、`take_down_seat` の手前で `OnOtherGhostClosed`。
- 段取り: ①件 1 の共有の判定と 3 か所への当てはめ・決定論テスト → ②kanade の由来と根・許可表 → ③呼び出しの入口と予約・メニュー・受け口 → ④周りへの知らせ → ⑤`--option callghost`・文書・台帳。①は他から独立して先に着地できる。

## 6. 調べが要る点（Research Needed）

1. **台本の文字列を UI へ返す道**: `OnGhostCalled` の Ref1（`OnGhostCalling` の台本）・`OnGhostCallComplete`／`OnOtherGhostBooted` の Ref1 と `OnOtherGhostChanged` の Ref3（起動の台本）・`OnOtherGhostClosed` の Ref1（最後の台本）。候補＝(a) kanade の `MarkedEnd` に台本を載せる（型は `change.rs`・組み立ては `talk_gap.rs`）、(b) 起動の台本を `Steady` の通知か新しい通知に載せる（`change.rs`・`boot.rs`＝約束の中・ただし `KanadeNotice` の形を変えると UI 側の照合が広く動く）、(c) 終わりの台本を `KanadeStopped` に載せる（`msg.rs`＝約束の外）、(d) Reference を空で送り §8 に登記する。
2. **「起動の台詞を終えたとき」の目印**: `Steady` は挨拶の再生の完了ではない。`Steady` の後に印なしの `AwaitTalkGap` で待つ形が候補。見張りが 1 つなので、同じ席でシェル切替・読み直し・`OnGhostCalling` の印と重なったときの扱いを決める。
3. **同じゴーストの比べ方**: 目録の項目・席のセッション・写しのフォルダが同じゴーストを別のパスで指す場合があるか（`list_ghosts` が同じフォルダ名をどう返すか・`writable_copy` の行き先）。共有の判定をフォルダ名で比べるか絶対パスで比べるか。
4. **呼ばれたゴーストのフォルダの写し**: 切替は `switch_copy`（背景で写す）、既定へ戻すときは `writable_copy`（同期）を通すが、`boot_extra_seat` は渡されたフォルダをそのまま使う。呼び出しでユーザーの置き場への写しを通すか。
5. **SSP の振る舞い（★）**: 未決の点 1・2・5・7・8・10・11 は SSP/2.9.42 の MCP と `ssp_shiori_log.txt` で測る。とくに `OnGhostCalling` の Ref0・2・3 が呼ばれる側を指すか、`OnGhostCalling` の台詞を待ってから呼ぶか、もう動いているゴーストを呼んだときに何が起きるか、失敗のときに呼んだゴーストへ何か届くか。
6. **`--option callghost` の差し込み口**: 起動の順を持つ `main.rs` に触らずに「1 体目と前回の並びの後に呼ぶ」を入れる場所（`seat_extra_boot.rs` の `boot_restored` の末尾・最初のフレームで 1 回だけ動く系・起動の後の口など）。
7. **ウェーブの兄弟の触る行**: `mcp-ssp-catch-up` の brief は kanade の `schedule/events.rs`・`resources.rs`・`talk_gap.rs` を挙げていない（重なり 0 の見込み）。約束の文言との整合だけが残る。

## 7. 規模と危うさ

- **規模: L（1〜2 週）** — 新しい部品（呼び出しの入口と予約・周りへの配り役・受け口・メニューの枠）に加え、kanade の由来と許可表、件 1 の共有の判定と決定論テスト、台本の文字列の道の決めが要る。タスクはブリーフの 14〜20 に収まる見込み（台本の文字列の道を kanade に足すと +2〜3）。上限 30 の内。
- **危うさ: 中〜高** — 前例は揃っている（起こす口・根の表・切れ目の口）が、(1) 台本の文字列が UI に届かない、(2) 切れ目の口の見張りが 1 つ、(3) 比べ方の食い違い、(4) ウェーブの約束の外のファイル、の 4 つが設計の段で決めを要する。1 体のときの振る舞い（要件 13.1）は、呼び出しを使わなければ新しい道を通らない作りにすれば守れる。

## 8. 設計の段への申し送り

- 推す形の候補は案 C（呼び出しは新しい部品・共有の判定と起動の由来は既存へ足す）。件 1 の共有の判定は他から独立して先に入れられる。
- 決めが要る点（要件討議の議題に足すもの）:
  1. 要件 9.5 の知らせのイベントは §8 の前例（失敗の新しいイベントを作らない）と逆向き。記録だけにするか、areka だけのイベントを作るか（作るなら名前・Reference・§8 の書き方）。
  2. 台本の文字列の Reference（6 の 1）を本 spec で埋めるか、空で送って §8 に登記するか。埋めるなら kanade のどのファイルに足すか（約束の広げ方）。
  3. 共有の判定の比べ方（フォルダ名か絶対パスか）。
  4. 約束の外のファイル（`schedule/events.rs`・`schedule/resources.rs`、要るなら `talk_gap.rs`・`msg.rs`、`--option callghost` の差し込みで `main.rs`）をどう扱うか。


### 8.1 要件討議で設計の段へ回した事項（2026-12-06）

1. 台本の文字列を UI へ返す道を kanade のどこに通すか（`MarkedEnd`・起動の通知・止まりの通知のどれに載せるか）。
2. 「起動の台詞を終えた」の目印の取り方と、切れ目の口の見張りが kanade ごとに 1 つであることの扱い（同じ席のシェル切替・読み直し・`OnGhostCalling` の印と重なったとき）。
3. 件 1 の共有の判定で「同じゴースト」をどう比べるか（フォルダ名か絶対パスか・ユーザーの置き場への写しとの関係）と、「途中の行き先」に数える段の細目（`Welcoming{Default}`・`CopyWait`・呼び出しの途中）。
4. 呼ばれたゴーストのフォルダをユーザーの置き場へ写してから起こすか（切替の `switch_copy`・既定への戻しの `writable_copy` との揃え方）。
5. 呼び出しの入口と席ごとの予約の作り（案 C の `CallInFlight` か、`SwitchInFlight` を広げるか）。
6. `--option callghost` を本体の `main.rs` に触らずに「起動の後に呼ぶ」へ差し込む場所。
8. 件 1 は要件討議で「起こされる側が起きる時点で確かめて失敗させる」に決まった（4.2 の (i)／(ii) のどちらでもない形・開発者の案）。設計では、起こす口（`boot_into`・`switch_to_default` の起動・`boot_extra_seat`）が共有する 1 つの判定の置き場と、切り替え先の二重起動を「切り替え先が起動できなかった」の今の道（既定へ 1 回戻す・戻せなければ降ろす）へ流す継ぎ目、`hold_between` で起動が後へずれる場合の確かめの時点を決める。
9. `doc/shiori/fragments/events/01.lifecycle.toml` は生成物で実装の状態の欄を持たない＝要件 12 の書き直す文書に入れない（6 の 8 の確かめの結論）。

## 9. SSP/2.9.42 の測り（2026-12-06）

測り方: SSP/2.9.42（2.9.42.3000）を起こし、SSP の MCP の `sakurascript` で動いているゴーストに台本を流し、`ghost\master\ssp_shiori_log.txt`（`．さくら`＝dot_sakura・華和梨・SHIORI/2.x、`Emily/Phase4.5`＝emily4・AYA・SHIORI/3.0 の 2 体だけが持つ）の流す前のバイト位置からの差分を読んだ。時刻はログの値（ミリ秒）。空の Reference は書いていない。長い Reference は頭の約 80 字に切り、長さを（字数）で添える。呼ばれる側の候補で記録の無いものは hello-pasta（本体側 `女の子`）を使った。

- 起こしたときの並び: `えも？？`（emo2）1 体。測りの間は `えも？？` に `\![change,ghost,．さくら]` を流して `．さくら` 1 体から始めた。終わりに `えも？？` 1 体へ戻し、`えも？？` の `\-` で SSP を落とした（ssp.exe が無いことを確かめた）。
- 華和梨・AYA とも、測った呼び出しのイベントには 204 か台本を返すだけで、SSP の動きを変える返し方はしていない。

### 9.1 呼ぶ側の記録（`--option=raise-event` つき）

台本（`．さくら` 1 体のとき、`．さくら` に流す）: `\![call,ghost,Emily/Phase4.5,--option=raise-event]\e`

- `．さくら` 15:26:00.245 `OnGhostCalling`（BaseEvent: OnGhostChanging）→ 204
  - Reference0: `Emily` / Reference1: `automatic` / Reference2: `Emily/Phase4.5` / Reference3: `C:/wintools/ssp/ghost/emily4/`
- `Emily/Phase4.5` 15:26:00.360 読み込み開始（load）→ 01.080 load 完了 → OnInitialize ほか → 15:26:01.264 `OnGhostCalled` → 200（起動の台本を返した）
  - Reference0: `さくら` / Reference1: （空）/ Reference2: `．さくら` / Reference3: `C:/wintools/ssp/ghost/dot_sakura/` / Reference7: `Phase4.5[新]`
  - 200 を返したので `OnBoot` は来なかった。
- `．さくら` 15:26:10.080 `OnGhostCallComplete` → 204（`OnGhostCalled` の約 8.8 秒後＝起動の台本を流し終えた後）
  - Reference0: `Emily` / Reference1: `\p2\s[-1]\p3\s[-1]\p[4]\s[700]\0\![set,trayicon,img/batt_online_10.ico,"Emily/Phase4.5\n▲AC - 78％"]…`（249 字＝`OnGhostCalled` の返した台本と一字一句同じ）/ Reference2: `Emily/Phase4.5` / Reference7: `Phase4.5[新]`（呼ばれた側のシェル名）

呼ぶ側を入れ替えた測り（`Emily/Phase4.5` 1 体のとき、`Emily/Phase4.5` に流す）: `\![call,ghost,．さくら,--option=raise-event]\e`

- `Emily/Phase4.5` 15:33:01.380 `OnGhostCalling` → 204（AYA の辞書は名前ごとの台詞が無い相手には空を返す）
  - Reference0: `さくら` / Reference1: `automatic` / Reference2: `．さくら` / Reference3: `C:/wintools/ssp/ghost/dot_sakura/`
- `．さくら` 15:33:01.402 load 開始 → 15:33:01.567 `OnGhostCalled`（BaseEvent: OnGhostChanged,OnBoot）→ 204
  - Reference0: `Emily` / Reference1: （空）/ Reference2: `Emily/Phase4.5` / Reference3: `C:/wintools/ssp/ghost/emily4/` / Reference7: `master`
- `．さくら` 15:33:01.570 `OnBoot` → 200（Reference0: `master`）＝`OnGhostCalled` が 204 なら続けて `OnBoot`（BaseEvent に `OnGhostChanged,OnBoot` と出る）
- `Emily/Phase4.5` 15:33:10.336 `OnGhostCallComplete` → 204
  - Reference0: `さくら` / Reference1: `\t\h\s[0]やっと逢えたね。\w8私が居ない間に、ユーザーさんに素敵な女性が現れたらと思うと‥‥…`（142 字）/ Reference2: `．さくら` / Reference7: `master`
  - `OnBoot` の返した台本は `%username` を含み、Reference1 では `ユーザーさん` に置き換わっていた＝**流した後の台本（環境変数を展開した形）**が入る。

起動の順（呼ばれる側）: load → `version`（SHIORI/3.0 の GET）→ `enable_debug`（AYA だけ）→ `OnLanguageChange` → `OnInitialize` → `ownerghostname` → `basewareversion` → `capability` → `otherghostname` → `OnBatteryNotify` → `OnScheduleTodayNotify` → `OnGhostCalled`（204 なら `OnBoot`）。

結論: `OnGhostCalling` の Reference0・2・3 は**呼ばれる側**を指し、Reference1 は台本の呼び出しで `automatic`（ukadoc の「システムにより切り替えられた場合」）。`OnGhostCalled` の Reference7 は呼ばれた側自身のシェル名、`OnGhostCallComplete` は呼ばれた側の起動の台本を流し終えた後に来て Reference1 はその台本（展開後）。**`OnGhostCalling` の台詞を待ってから呼ぶかは測れなかった**（記録を持つ 2 体とも `OnGhostCalling` に 204 を返した。204 の後は 0.02〜0.12 秒で呼ばれる側の load が始まった）。

### 9.2 `--option=raise-event` なし

台本（`．さくら` と `Emily/Phase4.5` のとき、`．さくら` に流す）: `\![call,ghost,hello-pasta]\e` ／ 台本（`Emily/Phase4.5` 1 体のとき、`Emily/Phase4.5` に流す）: `\![call,ghost,．さくら]\e`

- どちらも呼ぶ側に `OnGhostCalling` は来なかった（差分に無い）。
- `．さくら` 15:34:20.048 `OnGhostCalled`（BaseEvent: OnGhostChanged,OnBoot）→ 204 → 15:34:20.050 `OnBoot`
  - Reference0: `Emily` / Reference1: `\![call,ghost,．さくら]\e` / Reference2: `Emily/Phase4.5` / Reference3: `C:/wintools/ssp/ghost/emily4/` / Reference7: `master`
- `Emily/Phase4.5` 15:34:28.815 `OnGhostCallComplete`（Reference は 9.1 の 2 つ目と同じ形）

結論: raise-event なしでは `OnGhostCalling` は送られず、`OnGhostCalled` の Reference1 は**呼び出しのタグを含む流していた台本そのもの**（`OnGhostChanged` の Reference1 と同じ扱い）。raise-event つきなら Reference1 は `OnGhostCalling` の台本で、204 なら空。`OnGhostCallComplete` は raise-event の有無にかかわらず来る。

### 9.3 `OnGhostCallComplete` と `OnOtherGhostBooted` の順

台本（`．さくら` と `Emily/Phase4.5` のとき、`．さくら` に流す）: `\![call,ghost,hello-pasta]\e`

- hello-pasta が `otherghostname` に現れたのが 15:27:18.722（`Emily/Phase4.5` 側）
- `．さくら` 15:27:22.002 `OnGhostCallComplete` → 204
  - Reference0: `女の子` / Reference1: `\p[0]いらっしゃいませ！\_w[450]　本日のおすすめは、\_w[450]わたしです。\_w[950]\e` / Reference2: `hello-pasta` / Reference7: `master`
- `Emily/Phase4.5` 15:27:22.003 `OnOtherGhostBooted` → 204
  - Reference0: `女の子` / Reference1: （上と同じ台本）/ Reference2: `hello-pasta` / Reference7: `master`
- `sequential` で呼んだとき（9.8）も 15:29:39.641 `OnGhostCallComplete` → 39.642 `OnOtherGhostBooted` の順。

結論: 呼んだゴーストへの `OnGhostCallComplete` が先、その 1 ms 後に他のゴーストへ `OnOtherGhostBooted`。どちらも呼ばれた側の起動の台本を流し終えた後で、Reference の形（0＝本体側の名前・1＝起動の台本・2＝ゴースト名・7＝シェル名）も同じ。呼んだゴーストには `OnOtherGhostBooted` は来なかった。

### 9.4 1 体だけ閉じる

台本（`．さくら`・`Emily/Phase4.5`・hello-pasta のとき、hello-pasta に流す）: `\0さようなら\-`

- `．さくら` 15:27:47.041 `OnOtherGhostClosed` → 204 ／ `Emily/Phase4.5` 15:27:47.043 `OnOtherGhostClosed` → 200（`\u\s[10]\h\s[5]女の子さん、\w5おつかれさま～。\e`）
  - どちらも Reference0: `女の子` / Reference1: `\0さようなら\-` / Reference2: `hello-pasta` / Reference7: `master`
- 2 体の `otherghostname` から hello-pasta が消えたのは 15:27:47.710。

台本（`．さくら` と `Emily/Phase4.5` のとき、`．さくら` に流す）: `\-`

- `Emily/Phase4.5` 15:32:46.732 `OnOtherGhostClosed` → 200（Reference0: `さくら` / Reference1: `\-` / Reference2: `．さくら` / Reference7: `master`）
- `．さくら` 15:32:47.262 `OnDestroy` → unload。台本の `\-` で閉じたので `．さくら` に `OnClose` は来なかった。

結論: `OnOtherGhostClosed` は閉じるゴーストの最後の台本（`\-` を含む・流した形）を Reference1 に載せ、閉じるゴーストの `OnDestroy`／unload より**前**に残りの全員へ送られる（送る順は並びの順・差 2 ms）。

**全部が終わるときの `OnOtherGhostClosed` は測れなかった**: SSP の MCP には「すべて終了」を指示する道が無い（`\-` は流したゴーストだけを閉じ、最後の 1 体の `\-` は `OnCloseAll` の側）。最後の落としは `えも？？` 1 体の `\-` で、記録を持つ 2 体はその時点で動いていなかった。

### 9.5 切替のときの `OnOtherGhostChanged`

台本（`．さくら` と `Emily/Phase4.5` のとき、`Emily/Phase4.5` に流す）: `\![change,ghost,hello-pasta]\e`

- `Emily/Phase4.5` 15:31:54.482 台本の翻訳 → 15:31:55.046 `OnDestroy` → unload（raise-event なしなので `OnGhostChanging`・`OnClose` は来ない）
- hello-pasta が `．さくら` の `OtherGhostName` に現れたのが 15:31:55.244
- `．さくら` 15:31:59.676 `OnOtherGhostChanged` → 204
  - Reference0: `Emily` / Reference1: `女の子` / Reference2: `\![change,ghost,hello-pasta]\e` / Reference3: `\p[0]\s[0]Emilyさんから、\_w[450]お席を引き継ぎました！\_w[450]\p[1]\s[10]ご注文は、\_w[450]ぼくたちがうかがうよ。\_w[950]\e`（新しいゴーストの `OnGhostChanged` の台本）/ Reference4: `Emily/Phase4.5` / Reference5: `hello-pasta` / Reference14: `Phase4.5[新]` / Reference15: `master`

戻し（hello-pasta に流す）: `\![change,ghost,Emily/Phase4.5]\e`

- `Emily/Phase4.5` 15:32:22.430 `OnGhostChanged` → 200（Reference0: `女の子` / Reference1: `\![change,ghost,Emily/Phase4.5]\e` / Reference2: `hello-pasta` / Reference3: `C:/wintools/ssp/ghost/hello-pasta/` / Reference7: `Phase4.5[新]`）
- `．さくら` 15:32:31.251 `OnOtherGhostChanged` → 204（`OnGhostChanged` の約 8.8 秒後）
  - Reference0: `女の子` / Reference1: `Emily` / Reference2: `\![change,ghost,Emily/Phase4.5]\e` / Reference3: `\p2\s[-1]\p3\s[-1]\p[4]\s[700]\0\![set,trayicon,img/batt_online_11.ico,…`（249 字）/ Reference4: `hello-pasta` / Reference5: `Emily/Phase4.5` / Reference14: `master` / Reference15: `Phase4.5[新]`

結論: `OnOtherGhostChanged` は新しいゴーストの起動の台本を流し終えた後に周りへ届く。Reference は 0＝前の本体側の名前・1＝新しい本体側の名前・2＝前のゴーストの最後の台本（切替のタグを含む）・3＝新しいゴーストの起動の台本・4＝前のゴースト名・5＝新しいゴースト名・14＝前のシェル名・15＝新しいシェル名。切替のときに周りへ `OnOtherGhostClosed`／`OnOtherGhostBooted` は来なかった。

### 9.6 もう動いているゴースト・自分自身を呼ぶ

台本（`．さくら` と `Emily/Phase4.5` のとき、`．さくら` に流す）: `\![call,ghost,Emily/Phase4.5]\e` → `\![call,ghost,．さくら]\e` → `\![call,ghost,Emily/Phase4.5,--option=raise-event]\e` → `\![call,ghost,．さくら,--option=raise-event]\e`

- 4 つとも 2 体の記録に呼び出しのイベント（`OnGhostCalling`・`OnGhostCalled`・`OnGhostCallComplete`・`OnOtherGhost*`）は無く、`get_log` の error にも何も出ず、並びも変わらなかった（台本は流れた・script の記録に残る）。

結論: 動いているゴースト（自分を含む）を呼ぶと、raise-event の有無にかかわらず何も起きず、何も知らされない（`OnGhostCalling` も送られない）。

### 9.7 無いゴーストを呼ぶ

台本（`．さくら` と `Emily/Phase4.5` のとき、`．さくら` に流す）: `\![call,ghost,NoSuchGhostXYZ]\e` ／ `\![call,ghost,NoSuchGhostXYZ,--option=raise-event]\e`

- 差分の全部（雑音のイベントを含めて数えた）は `OnSecondChange`・`OnSurfaceChange`・`OtherGhostName`／`otherghostname`・`OnMinuteChange`・`OnBatteryNotify`・`rateofusegraph`・`OnTranslate` だけ。`get_log` の error と status にも新しい行は無く、ダイアログ・バルーンの知らせも無かった。

結論: 無い名前の呼び出しは raise-event の有無にかかわらず黙って無視され、呼んだゴーストへイベントは来ない（`OnGhostCalling` も送られない＝名前の解決が先）。

### 9.8 `sequential`・`random`・`lastinstalled`

台本（`．さくら` と `Emily/Phase4.5` のとき、`．さくら` に流す）

- `\![call,ghost,sequential]\e` 2 回（間に呼ばれた側を `\-` で閉じた）: 2 回とも hello-pasta が呼ばれた（15:29:39.641・15:30:09.602 の `OnGhostCallComplete` の Reference2: `hello-pasta`）。フォルダ名の順で `dot_sakura` の次は `doudemoiiyone` なので、フォルダ名の順ではない。どの並びの「次」かは決められなかった。
- `\![call,ghost,random]\e` 2 回: 1 回目 `Ｒポストと狛犬`（R_POST_and_KOMAINU・初回起動の台詞「はじめまして。」）、2 回目 `強いドラゴン`（Snako）。どちらも動いていないゴーストで、もう動いている 2 体は選ばれなかった（試行が 2 回なので、動いているゴーストを除くとまでは言えない）。
- `\![call,ghost,lastinstalled]\e`: 何も起きなかった（この起動中にインストールしていないので無効・イベントも error も無し）。

結論: 特別な名前は呼び出しでも切替と同じく解決され、`OnGhostCallComplete`／`OnOtherGhostBooted` は解決後のゴーストで来る。`lastinstalled` は SSP を起こしてからインストールが無ければ黙って無視。

### 9.9 起動の時の復元（2 体以上）

測っていない。起こしたときの並びは `えも？？` 1 体で、2 体以上の復元は起きなかった。2 体を残して SSP を落とすには「すべて終了」が要るが、SSP の MCP からは指示できない（ゴーストごとの `\-` では最後に 1 体だけが残る）ため、きれいに測れる形が無く、行わなかった。

### 9.10 申し送り（要件討議へ）

- 決まったこと: Reference の中身（9.1〜9.5 の各節の結論）、`OnGhostCallComplete` → `OnOtherGhostBooted` の順（9.3）、`OnOtherGhostClosed` は閉じる前に送る（9.4）、動いている・無いゴーストの呼び出しは黙って無視（9.6・9.7）。
- 決まらなかったこと: `OnGhostCalling` の台詞を待つか（9.1）、全部が終わるときの `OnOtherGhostClosed`（9.4）、`sequential` の順（9.8）、起動の時の復元での `OnOtherGhostBooted`／`OnGhostCalled`（9.9）。いずれも ukadoc の字面で決めるか、`OnGhostCalling` に台詞を返すゴーストで測り直す。
- 副作用: `random` で `Ｒポストと狛犬`（初回起動の台詞が出た）と `強いドラゴン` が起動され、それぞれの保存データに起動の記録が残った。

## 10. 設計の段の調べと決め（2026-12-06・`/kiro-spec-design`）

- 調べの種別: light（既存の席・切り替え・kanade の起動の上に足す拡張）。新しい外部の依存は無い（WebSearch は使っていない）。
- 使ったスキルと手引き: `kiro-spec-design` の `rules/`（design-principles・design-discovery-light・design-synthesis・design-review-gate）と `.kiro/settings/templates/specs/design.md`。コードは Explore の下請け 2 本（areka-session の席と切り替えの流れ・runtime の受け口とメニューと起動オプション）と、kanade の `change.rs`・`schedule/boot.rs`・`schedule/talk_gap.rs`・`schedule/mod.rs` の `on_talk_done`・`schedule/types.rs` の `ActiveTalk`・`msg.rs` の `KanadeStopped` を直に読んだ。

### 10.1 設計の前に分かったこと

1. **閉じるときの順**: kanade は `OnClose` → 台詞 → SHIORI の unload → `KanadeNotice::Stopped` の順で、UI が席の止まりを知るのは unload の後。閉じるときに `OnDestroy` は送らない（`OnDestroy` は SHIORI の読み直しの印だけ・`reload.rs` 452 行）。`OnOtherGhostClosed` を全部の閉じ方で送れる 1 点は `seat_closing.rs` の `take_down_seat` の先頭（`unseat` の前）。
2. **起動の台詞**: `to_baseware_version`（`boot.rs`）が起動の台本を `ActiveTalk{origin: "boot", script}` として追跡し、`Steady{talk}` へ引き継ぐ。`KanadeNotice::Steady` は `basewareversion` の完了で出るので、起動の台詞の終わりではない。終わりは定常の `on_talk_done`（`schedule/mod.rs` 505 行）か起動中の `boot.rs` の `on_talk_done` で来る。
3. **台本の文字列が UI に無い**: UI は合図（cue）しか見ず、台本の文字列は kanade の `ActiveTalk.script`・`ChangeState.script` にだけある。返る道は `ChangeHandoff.script` だけ。
4. **台詞の切れ目の結果**: `TalkGap::Reached { marked }` を字面で照合するのは `areka-runtime/src/frame/switch.rs` の 3 か所。`reload.rs` は `Reached { .. }` なので形を変えても触らない。
5. **止まりの知らせ**: `KanadeStopped` の構造体の字面は試験を含め約 26 か所。`notify_stop` の呼び手は `actor.rs` 552 行の 1 か所。
6. **2 体目を起こす口**: `boot_extra_seat` はユーザーの置き場への写しを通さず、渡されたパスで二重を絶対パスで比べる＝`--test-extra-ghost` で元の置き場のパスを渡すと、写しで動いている同じゴーストを取り逃す。目録 `list_ghosts` は同じフォルダ名を 1 つに畳む（`fold_key`）。
7. **`--option callghost` の差し込み口**: `main.rs` の順は `resolve_boot`（起動の前の決め）→ `install::startup::install(world, startup_install)`（175 行）→ `boot_first_ghost`・`boot_restored`（228〜239 行）→ 刻みの始まり。`install::register` が `Input` に系を足せる＝`main.rs` に触らずに「起動の席と復元の後」に呼べる。
8. **読むだけで足りるもの**: `SkinSwitchInFlight`（areka-runtime）と `ReloadInFlight`（`reload.rs`）はどちらも `pub` で、席の表から読める（`reload.rs` を直さずに呼ぶ側の先回りの断りが書ける）。

### 10.2 申し送り 8.1 への答え

| 8.1 の項 | 設計の決め（design.md の D 番号） |
|---|---|
| 1 台本の文字列の道 | `OnGhostCalling` の台本＝`TalkGap::Reached.script`（D4）・起動の台本＝`KanadeNotice::BootTalkEnded.script`（D5）・最後の台本＝`KanadeStopped.last_script`（D6）。kanade の `talk_record`（新しいファイル）が最後に始めた台本と起動の台詞の見張りを持つ |
| 2 起動の台詞を終えた目印・見張りが 1 つ | kanade が押し出す `BootTalkEnded`（見張りを使わない）。呼ぶ側の `OnGhostCalling` の見張りだけが残り、シェルの切り替え・読み直しが進んでいれば先回りで断り、置き換えられたら取りやめる（未決の点 2） |
| 3 同じゴーストの比べ方・途中の行き先 | フォルダ名（`same_folder_name`）。「動いている」＝席がセッションを持つ。途中の行き先は数えない（起きる時点で守る）（D1） |
| 4 写し | `switch_copy::start` で背景に写し、答えが揃ってから起こす（D8） |
| 5 呼び出しの控えの作り | 呼ぶ側の席の `CallInFlight`（`SwitchInFlight` と別）（D3） |
| 6 `--option callghost` の差し込み | `StartupCallGhost` の資源と `install::register` の 1 回きりの系。`GhostRoute::CallGhost` は撤去（D11） |
| 8 件 1 の置き場 | `seat_running` 1 関数。`boot_into` と `boot_extra_seat_with` の先頭（窓と SHIORI の前）。切り替え先の二重は `boot_into` が `false` を返し、今の `switch_to_default` の道へ（D2） |

### 10.3 合成（Synthesis）

- **一般化**: (a) 「行き先はほかの席に居るか」の 3 か所＋呼び出し＋メニューの印を `seat_running` 1 つへ。(b) `OnGhostCallComplete`／`OnOtherGhostBooted` と `OnOtherGhostChanged` は「起動の台詞を終えたら周りへ」の同じ形＝起き終わりの控え `ArrivalPending` の 2 種で持つ。(c) 周りへの 5 つのイベントの受け手の絞りと送りを `other_ghost_notice` 1 か所へ（`OnOtherGhostClosed` も同じ受け手の決まり）。
- **作るか使い回すか**: 席を起こす口（`boot_extra_seat` に由来の引数を足す）・名前の解決（`resolve_switch_target`・`resolve_special_name` を候補の前処理だけで使う＝`special_name.rs` は直さない）・写し（`switch_copy::start`）・台詞の切れ目（`AwaitTalkGap`）・汎用の入口（`RaiseEvent`）・終わりの門（`exit_wait`）・席を忘れる口を使い回す。新しく作るのは呼び出しの控え・起き終わりの控え・周りへの知らせ・台本の受け口・メニューの枠・起動の後の 1 回の系・kanade の台本の控え。
- **簡素化**: 呼び出しの段の列挙を作らず、`CallGap`（送らない・待つ・済み）と `SwitchCopy` の 2 つが揃ったら起こす形にした。`OnGhostCalled` は UI から送らず起動の根の 1 行にした。`ChangeOrigin` を `OnGhostCalling` の Ref1 にそのまま使う。`seat_of_folder` は呼び手が無くなるので消す。

### 10.4 退けた案

- **起動の台詞の終わりを印なしの `AwaitTalkGap` で待つ**: 見張りが kanade ごとに 1 つで、呼ばれた席でシェルの切り替え・読み直しが重なると返信端が捨てられ、kanade の止まりと見分けられない。終わりを知る kanade が押し出す方が、値の出し方の決まり（変わった時点が分かるならプッシュ）にも合う。
- **最後の台本を止まる直前の別の知らせで送る**: `msg.rs`・`actor.rs` を避けられるが、2 通の順に頼り、止まりの中身が 2 つの知らせに割れる。
- **`OnOtherGhostClosed` を終了の要求の時点で送る**: 台本の `\-`・SHIORI の失敗・強制の道が通らず、別れの台詞もまだ無い。
- **`--option callghost` を前回の並びの復元の末尾に足す**: `OnGhostCalled` にならず、由来が `Startup` のままになる。
- **呼ばれたゴーストを同期の `writable_copy` で写す**: 大きなゴーストで UI スレッドが止まる。

### 10.5 ウェーブの約束との関係（未決の点 1）

kanade で約束（`change.rs`・`schedule/boot.rs`・`schedule/events.rs`・`schedule/resources.rs`）の外に触るのは `schedule/talk_gap.rs`・`schedule/mod.rs`（2 行）・`schedule/types.rs`（1 欄）・新しい `schedule/talk_record.rs`・`msg.rs`（1 欄）・`actor.rs`（1 行）・`actor_stop.rs`。`msg.rs`・`actor.rs` は約束で `mcp-ssp-catch-up` の持ち場なので、触る行と着地の順をそのセッションと合わせる（設計の討議の議題）。

## 11. 設計討議の決め（2026-12-06）

設計の未決の点 11 件と検証の重大な指摘 2 件を、推奨案で一括して決めた（中身は `design.md` 末尾の「設計討議で決めたこと」）。下書きから変えたのは 3 点。

- 呼ばれた起動の中身は新しい型を作らず既存の `ChangedFrom` を使う（欄と意味が同じ・kanade の `lib.rs` に触らない）。
- `OnOtherGhostClosed` の Ref1 は「最後に始めた台本」から「閉じるきっかけになった台本」へ（`OnClose` の 204 で何分も前のトークを載せない）。`KanadeStopped` の欄の名前も `closing_script` に変えた。
- 呼ばれて起動の台詞を終えていない席への切り替えを `call_booting` で断る（要件 6.7 を足した）。
