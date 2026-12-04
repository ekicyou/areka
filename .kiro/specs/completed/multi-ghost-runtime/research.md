# ギャップ分析: multi-ghost-runtime

- 測った基準: ブランチ `claude/kiro-start-multi-ghost-runtime-b18f57`（`495c961f2`・main `d16eee65` の上）
- 入力: `requirements.md`（未承認）・`brief.md`（「棚卸㊼の分割」「棚卸㊽の再測定」の節を優先）・steering（`product.md`・`tech.md`・`structure.md`・`logging.md`・`roadmap.md` の C32 の行）
- 同じウェーブの約束: `crates/areka-ghost/src/runtime.rs`・`crates/areka-session/src/boot_config_ghost_wiring_tests.rs`・`crates/areka/src/session_tests/boot_config_module_policy_tests.rs` に触らない。下の案はどれもこの 3 つに触らない形で比べる（触る形は「不可」と書く）。
- この文書は分析と選択肢だけを書く。決めは要件ディスカッションと設計の段で行う。

## 1. 要約

- **今の作りは「World に 1 つ」の置き場が深く広い**。ゴーストの箱 `GhostSlot` のほかに、毎フレームの相が読む `RuntimeWiring`（本番 16 ファイル 20 か所）、窓の正本 `GhostWindows`（本番 26 ファイル 45 か所）、起動の文脈 `BootContext.current`（本番 20 ファイル）、本体の口の束 `SessionHooks`（10 本の関数がどれも「置き場のゴースト」を読む）、配置の一度きりの資源（`ChainFinalized`・`DefaultPlacementBasis`・`RestoredPositionsClamped` ほか）、wintf の重なりの鎖 `ZOrderChainPlan`（1 本だけ）がある。brief の一覧（`GhostSlot`・各 Wiring・窓の印・`KanadeNoticeRx`）より広い。
- **使える型がもうある**。`frame_system` は `RuntimeWiring` を `remove_non_send` で取り出して相を回し戻す形なので、席の数だけ回す形へ素直に広げられる。`MouseWiring` は押下・出入り・ホイールの状態を窓の entity を鍵に持っており、窓の区別は既にある（足りないのは kanade の送り口が 1 本なこと）。kanade・SHIORI・sylphya・seriko・loop ticker・時刻のイベントの刻みは起動ごとに作られ、ゴーストごとに独立している（要件 5.4 は今の作りで満たす）。
- **kanade の知らせの送り主は `runtime.rs` と kanade に触らずに付けられる**。送り口 `Sender<KanadeNotice>` は本体の `main.rs` が作り、`GhostBootInputsSource` の閉包 → `boot_ghost` → `wire_runtime` → `runtime_boot::boot_runtime` → `boot_with_balloon` と渡るだけなので、ゴーストごとに channel を作って受信端を席が持てば、送り主は構造で決まる。kanade の型に識別子を持たせる形は `KanadeConfig` を組む `runtime.rs` に触るので、このウェーブでは不可。
- **見つけた食い違い**: ⑴ 要件 7.3 の仮定「ほかのゴーストへ `OnClose` を送らない」は、今ある唯一の降ろし方（`GhostSession::shutdown` → `GhostRuntime::shutdown` → `KanadeMsg::ForceQuit`）が必ず `OnClose` の NOTIFY を送るので、`runtime.rs` に触らずには満たせない。⑵ 要件 1.3「ゴーストに関わる記録に識別子と名前」は、kanade・SHIORI・sylphya のスレッドの記録まで含めると `runtime.rs` に触る。⑶ 要件 3.3（鎖をゴーストごとに独立）は wintf の `ZOrderChainPlan`（鎖 1 本前提・後押しの根と錨も 1 本前提）を変えないと満たせず、`zorder_chain_apply.rs` は 897 行。
- **規模と危うさ**: 規模 XL・危うさ High（World の単体の置き場を席の表へ移す建て付けの変更で、読み手が 3 クレート＋本体に広く、wintf の鎖にも及ぶ）。brief の 12〜15 タスクの見込みは、読み手の数から見て下回る見込みが高い（分割の提案ではなく、設計の段で測り直す材料として書く）。

## 2. 今の作り（調べた事実）

### 2.1 ゴーストの箱と起動

| 物 | 場所（行数） | 今の形 |
|---|---|---|
| `GhostSlot(pub Option<GhostSession>)` | `crates/areka-session/src/ghost_session.rs`（646） | World の NonSend・プロセスに 1 つ。`main::boot_first_ghost`（`crates/areka/src/main.rs` 624）が入れ、`ghost_switch.rs`（970）が入れ替え、`main::after_run`・`session_end.rs`（192）が取り出して降ろす。本番で読むファイル 23（areka-session 9・本体 14）、テストで `GhostSlot(` を組む所 68 か所・46 ファイル |
| `GhostSession` | 同上・手続きは `ghost_session_handle.rs`（251） | 1 体の実行系・seriko・loop ticker・seriko の送り手・受け口の束・kanade の送り口の写し・根・倒れた印・合成の色空間 |
| `boot_ghost`／`boot_ghost_strict`／`boot_wired` | `ghost_session.rs` | 結線ありの腕は `areka_runtime::wire_runtime`（`crates/areka-runtime/src/lib.rs` 698）を呼び、`rewire_runtime_consumers`（`ghost_session_runtime.rs` 164）と `areka_input::balloon::wire_balloon_choice` が窓側の結線を `insert_non_send` で**置き換える**。2 体目をこの道で起こすと 1 体目の結線を上書きする |
| 起動窓 | `ghost_session.rs` の `prepare_ghost_windows`／`open_ghost_windows` | 窓を作る閉包が task pool で走り、`MonitorSnapshot`・`dpi_table`・`RestoredPositionsClamped`・`DefaultPlacementBasis` を `insert_resource`、`GhostWindows` を差し込む（`areka-placement/src/spawn.rs` 791）。閉じた回数 `app_exit::WindowsEpoch` で古い閉包を止める |
| 起動の記憶 | `boot_seam.rs`（181）の `on_boot_ok` → `record_last_used_at_boot` | 経路が `Switched` でなければ `LastGhost`（App）・`LastBalloon`／`LastShell`（Ghost）を書く。2 体目の起動でも今は `LastGhost` を書いてしまう（要件 2.6 の手当てが要る） |
| 起動の文脈 | `boot_config.rs`（775）の `BootContext.current: CurrentGhost` | 1 体ぶん。メニュー（`menu/ghost_frame.rs`・`balloon_frame.rs`）・インストール（`install/desk.rs` 701・`install/overwrite.rs`）・更新（`update/desk.rs` 739・`update/mod.rs`）・切替（`ghost_switch.rs`）・`after_run` が読む |

### 2.2 World に 1 つの結線（ゴーストごとに差し替わるもの）

`insert_non_send` で置き換わるもの（本番）: `RuntimeWiring`（`areka-runtime/src/frame/wiring.rs` 363）・`MouseWiring`（`areka-input/src/lib.rs` 580）・`BalloonWiring`／`BalloonHover`／`ChoiceSelectionInbox`／`ShellBoxHover`（`areka-input/src/balloon.rs` 460）・`ChoiceForwarder`（`choice_drain.rs` 496）・`UserBreakWiring`（`user_break.rs` 404）・`CharCursors`（`cursor_answer.rs`）・`MenuWiring`（`crates/areka/src/menu/mod.rs` 387）・`PersistWiring`（`areka-placement/src/persist_save.rs` 431）・`ReadmeWiring`（`readme.rs` 236）・`ChangeRx`（`ghost_switch.rs`）・`SwitchRx`（`shell_balloon_switch.rs` 391）・`ReloadRx`（`areka-runtime/src/reload_cue.rs`）。予約（in-flight）も 1 つずつ: `SwitchInFlight`・`SkinSwitchInFlight`・`ReloadInFlight`（`reload.rs` 758）・`ReloadGate`（Resource）。

型の制約（案の比べに効く）:

- `RuntimeWiring` は `Rc<RefCell<TextLayerRuntime>>` と `EmoPresenter`（UI スレッド専有）を持つ＝`!Send`。
- `MouseWiring` は `Box<dyn FnMut() -> u64>` を持つ＝`!Send`。受信端を持つ置き場（`ChoiceSelectionInbox`・`ChangeRx`・`SwitchRx`・`ReloadRx`・`KanadeNoticeRx`）は `Receiver` が `!Sync`。
- bevy_ecs の `Component`／`Resource` は `Send + Sync` を要る。よって**上の結線は ECS の部品（Component）にはできない**（包んで `Sync` にしても `Rc` を持つ `RuntimeWiring` は `Send` にならない）。部品にできるのは窓の印・`GhostWindows`（`BTreeMap<usize, ScopeWindows>`・Entity と座標だけ）など窓の側の値だけ。

### 2.3 窓と重なりの順

- 窓の印 `CharWindowMarker{scope}`・`BalloonWindowMarker{scope}`・`GhostWindowMarker`（`spawn.rs`）はゴーストを持たない。印で窓を数える Query は本番 9 ファイル（`app_exit.rs` 2・`spawn.rs` 2・`areka-input` の `lib.rs`／`balloon.rs`・`balloon_visibility_phase.rs`・`work_area_sync.rs`・`shell_cursor_assets.rs`・本体の `file_drop.rs`／`menu/mod.rs`／`menu/shortcut.rs`）。
- `GhostWindows` は Resource 1 つ。`GhostWindowMarker` の `on_remove` の hook が項目を落とす（窓が消える所が唯一の掃除の点）。
- 配置の側の World に 1 つの資源: `StickyGroupLedger`・`BalloonLockLedger`・`ChainRealignPending`・`CharDragSession`・`DefaultPlacementBasis`・`RestoredPositionsClamped`・`BalloonSyncScaleState`・`ChainFinalized`（`run_if(resource_added::<ChainFinalized>)` で一度だけ走る系がある＝2 体目の起動が 1 体目の判定し直しも起こす）・`ScopeRectWiring`・`LastInstalledShell`／`LastInstalledBalloon`。モニタの写し（`MonitorSnapshot`・`dpi_table`・`MonitorWatch`）はプロセスに 1 つでよい。
- 重なりの鎖: グループの台帳 `ZOrderGroupLedger` は `RuntimeWiring` の中（ゴーストごとに分かれる）。合成した鎖は `areka-placement/src/zorder_chain_compose.rs`（251）の `publish_chain_plan` が wintf の `ZOrderChainPlan { chain: Option<ChainPlan> }`（`crates/wintf/src/ecs/window/zorder_chain.rs` 615）へ 1 本だけ書く。適用系 `zorder_chain_apply.rs`（897）と後押し（`nudge_round`・鎖の根 `members.last()` と錨 `members[len-2]`）は鎖 1 本を前提にしている。

### 2.4 kanade の知らせと止まる流れ

- `main.rs` が `channel::<KanadeNotice>()` を 1 本作り、受信端を `register_systems` → `ghost_quit::wire_kanade_stop` が `KanadeNoticeRx`（`ghost_quit.rs` 123）へ据え、送出端は `install_boot_context` の閉包（`GhostBootInputsSource`）が起動ごとに複製する。
- `run_ghost_quit_phase` は届いた順に捌き、予約（`SwitchInFlight`）が無い停止の 1 件目で `quit_app`。コメントは「受け口はプロセスに 1 つで FIFO・切替先は取り出した後に起こす」に頼る。
- 送り主を付ける場所の候補: `runtime_boot.rs`（214）の `boot_runtime` は送出端をそのまま `boot_with_balloon` へ渡すだけ、`boot_ghost` の倒れ先の腕も同じ。ここまでは `runtime.rs` に触らずに変えられる。
- 降ろし方: `GhostSession::shutdown(reason)` → `GhostRuntime::shutdown`（`runtime.rs`・**触らない**）→ `KanadeMsg::ForceQuit { reason }` → kanade の `schedule/mod.rs::force_quit` が `OnClose` の NOTIFY（Ref0＝`user`／`system`）を best-effort で積む。`OnClose` を送らずに降ろす道は今は無い。
- 終了の後: `main::after_run` が `GhostSlot` を 1 つ取り出して `finish_after_run` で降ろす。`session_end.rs` も 1 つを期限つき（`shutdown_within`）で降ろす。

### 2.5 本体の口の束（`SessionHooks`）

`crates/areka-runtime/src/session_hooks.rs`（75）。`kanade`・`seriko_sink`・`ghost_ref_name`・`ghost_folder`・`set_shell_dir`・`set_current_balloon`・`record_last_skin`・`ghost_switch_in_flight`・`reload_skin_applied`・`skin_phase_ended` の 10 本がどれも引数にゴーストを取らず「置き場のゴースト」を読む（`fn(&World) -> …`）。areka-runtime は本体と areka-session に依存できないので、ここが runtime の側から席を引く唯一の口になる。

### 2.6 MCP

- `crates/areka/src/mcp/resolve.rs`（173）の `active(world) -> Option<ActiveGhost>` と `resolve(active, ghost_name, omitted)` は 1 体前提（`Option<&ActiveGhost>`）。`ask_kanade` も `GhostSlot` から送り口を引く。
- `get_active_ghost_list.rs`（14）は 1 行・末尾の改行なし。
- `doc/ssp-mcp/survey.md` は SSP の複数体の形を「1 行 1 体と推定・多重起動は未確認」と書く（要件の未決事項 8 の測りはまだ無い）。

### 2.7 `\![move]` の基準

- `crates/areka-runtime/src/move_cue_args.rs`（249）の `read_base` が、正典の語でも数でもない基準を `MoveBase::Scope(0)` へ置き換え `MoveNote::OtherGhostBase { name }` を積む（読みの段で名前を捨てている）。
- 基準の窓は `move_cue_place.rs`（230）の `window_rect`／`apply_move_directive` が `GhostWindows` から引く。他のゴーストの窓を引くには、areka-runtime から「本体側名 → 席の窓」を引く口が要る（`SessionHooks` に足すか、配置の側に名前つきの窓の表を置く）。
- `doc/COMPAT_ARCHITECTURE.md` §8 の `\![move]` の行（138 行目）に「他のゴーストの窓をまだ解けないのでスコープ 0」とある（要件 11.5 の直す相手）。

### 2.8 検査用の入口の手がかり

- 起動オプションは `crates/areka/src/cli/parse.rs`（681）。`--offline-dump` など利用者向けの文書（`dist/README.txt`）に載るものが並ぶ。載せない起動の引数の前例は見当たらない。
- 本番の環境変数は `AREKA_` 冠（`structure.md`）。
- テストの支えは `areka-session` の `test-support` feature（`GhostSession::for_test`・`shell_balloon_switch_session_lap_test_support.rs` ほか）。

## 3. 要件と今の資産の対応

印: **既存**＝今の作りで満たす／**欠落**＝作る物が無い／**制約**＝作りや約束が形を縛る／**不明**＝設計の前に調べる

| 要件 | 今の資産 | 印 | 書き添え |
|---|---|---|---|
| 1.1 席を 2 つ以上 | `GhostSlot(Option<…>)` | 欠落 | 集まりと識別子の型が無い |
| 1.2 識別子 | 無し | 欠落 | 切替（1 体のとき）で席の識別子を保つか新しくするかは設計の決め |
| 1.3 記録に識別子と名前 | `log-convention.md` の `ghost` 欄（取り決めの target だけ） | 制約 | UI スレッドの記録は足せる。kanade・SHIORI・sylphya のスレッドの記録は `runtime.rs` がスレッドを起こすので、このウェーブでは足せない（→ 6 章 2） |
| 1.4 2 体目で 1 体目を止めない | `boot_wired` は結線を置き換え、窓の閉包は全体の資源を書く | 欠落 | 起動の道を席の中だけに閉じる |
| 1.5 失敗で席を残さない | `boot_ghost` は倒れ先（LogSink）へ倒れる・`boot_ghost_strict` は `Err` | 制約 | 2 体目は厳格な入口（倒れ先なし）が要件に合う |
| 1.6 同じゴーストの二重起動を断る | `GhostSession::ghost_dir` | 欠落 | 比べ方（`absolute`・大小）は MCP の `same_path` と揃えられる |
| 1.7 部品を共有しない | 起動ごとに作られる | 既存 | 例外: pasta のゴーストのデバッグの口（127.0.0.1:9276）はプロセスの外で共有される（→ 5 章 R4） |
| 2.1〜2.4 検査用の入口 | `cli/parse.rs`・`test-support` | 欠落 | 形は 4.4 の比べ |
| 2.5 起動のイベント | `BootOrigin::Plain`／`Halted` | 既存 | 2 体目は `Plain` で足りる |
| 2.6 App の記憶を書かない | `record_last_used_at_boot`（`Switched` だけ書かない） | 欠落 | 経路の値（`GhostRoute`）に「足した席」を足すか、2 体目は `record_last_used` を呼ばない。`LastBalloon`・`LastShell` は Ghost の範囲なので書いてよい |
| 2.7 見つからない・読めない | `boot_resolve.rs`（774）の判断 | 既存＋欠落 | 判断は流用・記録と断りは新しい |
| 3.1 窓の取り違え | 窓の印にゴーストが無い | 欠落 | |
| 3.2 ほかの窓を消さない | `app_exit::close_windows_for_restart`（全部の窓） | 欠落 | 切替・読み直しの閉じ方を席に閉じる |
| 3.3 鎖をゴーストごと | wintf の鎖は 1 本 | 制約 | wintf の変更が要る（4.3） |
| 3.4 位置の記憶 | `PersistWiring { publisher }` はゴーストの sylphya | 既存＋欠落 | 置き場を席ごとにすれば満たす |
| 3.5 DPI の追従 | `run_dpi_phase`（`RuntimeWiring` ごと）・モニタの写しは全体 | 既存＋欠落 | 席ごとに相を回す |
| 3.6 常に手前 | `StayOnTopState` は `RuntimeWiring` の中 | 既存 | 相を席ごとに回せば満たす |
| 4.1 マウス | `MouseWiring`（状態は窓の entity が鍵・送り口 1 本） | 欠落 | 窓 → 席 → 送り口の引き |
| 4.2 選択肢・アンカー | `BalloonWiring`・`ChoiceSelectionInbox`・`ChoiceForwarder` | 欠落 | |
| 4.3 中断 | `UserBreakWiring`・`lifecycle_tx` | 欠落 | |
| 4.4 メニュー | `MenuWiring`・`BootContext.current` | 欠落 | メニューの印は席の「今の」シェル・バルーン・ゴーストを読む |
| 4.5 ドロップとインストール | `file_drop.rs`（349）・`install/desk.rs` | 欠落 | `install/desk.rs` は次のウェーブの `background-result-tick-wake` と重なる（C32 では本 spec の持ち物） |
| 4.6 readme・自分の更新 | `readme/opener.rs`（424）・`update/desk.rs` | 欠落 | |
| 4.7 「今のゴースト」を読む所 | `SessionHooks` 10 本・`BootContext.current`・`GhostSlot` の読み手 23 ファイル | 欠落 | 操作を起こした席をどう渡すかが設計の芯（4.1） |
| 5.1〜5.3 再生とアニメーション | `RuntimeWiring`・seriko は起動ごと | 既存＋欠落 | `frame_system` を席ごとに回す |
| 5.4 時刻のイベント | loop ticker と SHIORI の刻みは起動ごと | 既存 | 確かめのテストだけ |
| 6.1〜6.3 知らせの送り主 | 受け口 1 本・FIFO 前提 | 欠落 | 4.2 の比べ |
| 6.4〜6.6 切替・読み直し | `SwitchRx`・`ReloadRx`・予約 3 つ・`ReloadGate` | 欠落 | 予約を席ごとに |
| 6.7〜6.8 ゴーストの切替 | `drain_change_requests` が kanade へ `ChangeGhost` を送る前に UI で判断する | 既存＋欠落 | UI の判断の段で断れる（kanade に触らない） |
| 7.1 終了でアプリを終える | `run_ghost_quit_phase` → `quit_app` | 既存 | |
| 7.2 全部の席を降ろす | `after_run`・`session_end.rs` は 1 体 | 欠落 | brief は止まる流れを `multi-ghost-closing` へ移したが、この繰り返しだけは本 spec に要る（→ 6 章 3） |
| 7.3 ほかのゴーストへイベントを送らない | 降ろし方は `ForceQuit`＝`OnClose` の NOTIFY | 制約 | `runtime.rs` に触らずには満たせない（→ 6 章 1） |
| 7.4 握手の取り違え | 受け口 1 本・FIFO | 欠落 | 席ごとの受信端なら構造で防げる |
| 8.1〜8.6 MCP | `resolve.rs` は 1 体 | 欠落＋不明 | 複数行の形は SSP で未測定（R1） |
| 9.1〜9.5 `\![move]` の他のゴースト | 読みの段で名前を捨てる | 欠落 | 名前を残す読みと、席の窓を引く口 |
| 10.1〜10.2 1 体の互換 | 既存テスト一式 | 制約 | テストの組み立て（`GhostSlot(Some(…))` 68 か所）の書き直しの量が API の形で大きく変わる |
| 10.3 README を変えない | `dist/README.txt` 391 行目 | 既存 | |
| 11.1 漏れの決定論テスト | 偽の SHIORI・偽の窓の支え | 欠落 | 2 体を組む支えが無い |
| 11.2 黙って捨てない | `logging.md`・log-first | 制約 | |
| 11.3 1 フレーム遅らせない | — | 制約 | 中継スレッドの案（4.2 の N2）は同じ巡に届かないことがある |
| 11.4 1,000 行 | 7 章の表 | 制約 | `ghost_switch.rs` 970・`zorder_chain_apply.rs` 897・`placement/lib.rs` 915 |
| 11.5 §8 の行 | `COMPAT_ARCHITECTURE.md` 138 行目 | 既存 | 同じウェーブの `shiori4-com-retire` は §5、割り込みは §8 の別の行（許す重なり） |

## 4. 実装の選択肢

### 4.1 席と結線の持ち方（設計の芯）

**案 A: 識別子つきの表（NonSend の席の表）**

- `GhostSlot` を「識別子 → 席」の表（起きた順を保つ）にし、`!Send` の結線（`RuntimeWiring`・`MouseWiring`・`BalloonWiring` ほか・受信端・予約）を席の欄へ移す。読み手は識別子を引数に取る。
- 窓の印に識別子を持たせ、入力のハンドラは「窓の entity → 印の識別子 → 席」で引く。
- `frame_system` は席を順に取り出して相を回す（今の `remove_non_send` の形を席の数だけ）。モニタの同期は巡に 1 回。
- `SessionHooks` の関数は識別子を引数に取る形へ変える。
- ✅ 取り違えが型で防げる（識別子を渡さないと引けない）。`multi-ghost-closing` が席ごとに止める形にそのまま乗る。
- ❌ 読み手が広い（`RuntimeWiring` 16 ファイル・`GhostWindows` 26 ファイル・`GhostSlot` 23 ファイル・`BootContext.current` 20 ファイル・テストの組み立て 46 ファイル）。`ghost_session.rs`・`main.rs` など行数の多いファイルに欄と手続きが足される。

**案 B: ECS の部品（ゴーストごとの entity に Component）**

- 席を entity にし、結線を Component として付ける。
- ❌ 2.2 のとおり `RuntimeWiring`（`Rc`）・`MouseWiring`（`Box<dyn FnMut>`）・受信端（`!Sync`）は Component にできない。全面の採用は不可。
- 窓の側（窓の印・`GhostWindows`・配置の台帳のうち Entity と座標だけのもの）に限れば使える。窓の entity に識別子の Component を付ける形は、bevy の Query で「このゴーストの窓」を絞れる。

**案 C: 席の差し替え（今の単体の置き場を残し、処理の前後で入れ替える）**

- 今の NonSend／Resource の名前と読み手をそのまま残し、ゴーストごとの処理の入口で「その席の中身を World へ入れ、終わったら席へ戻す」。
- ✅ 読み手のファイルをほとんど変えない。
- ❌ 入口が多い: 毎フレームの相・wintf が配る入力のハンドラ（areka の外の系から呼ばれる）・メニューの系・MCP の各道具・インストールと更新の机・切替と読み直しの取り出しの系。どれか 1 つで入れ替えを忘れると、別のゴーストの結線を読む（漏れを型で防げない）。入れ替えを忘れた入口は「置き場が無い」の無操作の枝へ黙って落ちうる（log-first に反しやすい）。入力のハンドラは wintf の系の中で走るので、入れ替えの前後を差し込む所が areka に無い。

**案 D: 組み合わせ（A と B の部分）**

- 窓の側は B（窓の entity に識別子の Component・`GhostWindows` と配置の台帳は識別子つきの Resource の表か、席の entity の Component）、`!Send` の結線は A（席の NonSend の表）、`SessionHooks` は識別子を引数に。
- 「操作を起こした席」を渡す口（要件 4.7）は、入口で識別子を取って下へ渡す。World の Resource に「今処理中の席」を置いて読み手が引く形（暗黙の現在値）は、案 C と同じ漏れの危うさを持つ。
- ✅ 型の制約（2.2）に合い、取り違えを型で防げる。窓の Query は Component で絞れる。
- ❌ 規模は案 A とほぼ同じ。

### 4.2 kanade の知らせの送り主

**N1: ゴーストごとの channel（受信端を席が持つ）**

- `boot_ghost`／`boot_ghost_strict` で起動ごとに `channel::<KanadeNotice>()` を作り、送出端を `wire_runtime`・倒れ先の `boot_with_balloon` へ、受信端を席へ置く。終わる相は席を順に汲み、席の識別子を付けて捌く。
- ✅ 送り主は構造で決まる（届いた順に頼らない・要件 6.3）。スレッドが増えない。同じ巡に届いた分は同じ巡で捌ける（要件 11.3）。`runtime.rs`・kanade に触らない。席を降ろすと受信端も落ちる＝降ろした後に届いた知らせは送れずに消える（要件 6.2 の「捨てたことを記録」は、席を降ろす時に受信端に溜まっている分を汲んで記録する手当てが要る）。
- ❌ `main.rs` の channel 1 本・`install_boot_context` の閉包・`register_systems` の引数・`GhostBootInputs::kanade_stop` の欄の出所が変わる。`KanadeNoticeRx` を前提にしたテスト（12 ファイル）が書き直しになる。
- 切替（1 体）の互換: 今の「止まった旧ゴーストの知らせを汲んでから切替先を起こす」順は、旧の席の受信端を汲み切ってから新しい受信端に替えれば保てる。

**N2: 送り主を付ける中継（ゴーストごとの channel → 中継スレッド → 1 本の受け口へ `(識別子, 知らせ)`）**

- ✅ 受け口 1 本の形を保つ（`KanadeNoticeRx` の型だけが変わる）。
- ❌ ゴーストごとにスレッドが 1 本増え、降ろす時の join が要る。中継を通る分だけ同じ巡に届かないことがあり、決定論テストに待ちが入る（11.3 の「1 フレーム遅らせない」とぶつかりうる）。

**N3: kanade の `KanadeNotice`／`KanadeStopped` に識別子を持たせる**

- ❌ kanade に識別子を渡すには `KanadeConfig` を組む `areka-ghost` の `runtime.rs` に触る。このウェーブでは不可。

### 4.3 重なりの鎖（要件 3.3）

**Z1: wintf の `ZOrderChainPlan` を複数の鎖（鍵つき）にする**

- 鍵は wintf が意味を知らない値（`u64` など）にし、areka が席の識別子を入れる（`wintf → areka` の import 禁止を守る）。適用系・後押し・帳簿 `CrossOwnerLink` の区間の記録を鎖ごとにする。
- ✅ 要件 3.3 の仮定（ゴーストをまたぐ前後は OS の窓の順のまま）に合う。
- ❌ `zorder_chain_apply.rs` 897 行を先に役目で割る必要がある。wintf の鎖の試験（`zorder_chain_*_tests.rs` 9 本）に及ぶ。

**Z2: areka の側で全部の席の鎖を 1 本へ連結する**

- ❌ 後押しが `members` 全体を 1 本の鎖として根と錨を決めるので、ゴーストをまたいで前後が固定される。境に横断の繋ぎを張らなくても要件 3.3 の仮定に反する。

**Z3: 鎖を持てるのは 1 つの席だけ（最後に求めた席など）**

- ❌ 要件 3.3 に反する（もう一方の鎖が外れる）。

### 4.4 検査用の入口（要件 2）

決定論テスト: `areka-session` の `test-support` に「偽の SHIORI と偽の窓で 2 体目の席を組む」支えを置く形で、案の差は小さい。

実機の確かめ:

- **T1: 起動の引数（文書に載せない）** — `cli/parse.rs` に足し、1 体目の起動の直後に 2 体目を厳格な入口で起こす。要件 2.4「実行ファイルを起動する操作だけで」に字面で合う。`--help` の文書・`dist/README.txt` に出さない約束は試験で固定できる（説明書の本文に語が無いこと）。
- **T2: 環境変数（`AREKA_` 冠）** — 起動の前に環境変数を据える操作が要り、要件 2.4 の字面に合うかは議題。
- **T3: areka だけの MCP の道具** — 要件 2.2 の禁止の一覧に MCP は無いが、MCP の道具は `tools/list` に出て AI の利用者に見える。`ghost-call` の働きを前倒しする形にも近い。

### 4.5 MCP（要件 8）

- `active(world)` を「起きた順の全員」を返す形にし、`resolve` を一覧から選ぶ純粋な判断にする。`ask_kanade` は解いた席の送り口を引く。既存の純粋な判断の試験（`resolve_tests.rs` 474 行）の形をそのまま広げられる。
- 省いたときの宛先（要件 8.5）・同じ名前が 2 体（8.6）は純粋な判断の分岐として固定できる。

### 4.6 `\![move]` の他のゴースト（要件 9）

- 読みの段で名前と ID を捨てず `MoveBase::OtherGhost { name, scope }` のような値に残し、解く段（`move_cue_place.rs`）で「本体側名 → 走っている席 → その席の窓」を引く。引く口は `SessionHooks` に足すか、配置の側（`areka-placement`）に席の識別子と本体側名つきの窓の表を置く。areka-runtime は areka-session に依存できないので、どちらかの口が要る。
- 当たらない・窓が無い・自分自身の名前の 3 つの枝（9.2〜9.4）は解く段の純粋な判断で固定できる。

## 5. 調べが要るもの（設計の前・設計の段）

- **R1 SSP の `get_active_ghost_list` の複数体の形**（行の区切り・順）。`doc/ssp-mcp/survey.md` は未確認と書く。測るには SSP でゴーストを呼ぶ操作が要る（開発者の許可）。
  - 2026-12-04 要件ディスカッションで測った（requirements.md の確定事項 9・10）: 起きた順の 1 体 1 行・`ghost_name` を省くと最も後に起きたゴースト。残り＝改行の字と末尾の改行・手前の窓で宛先が替わるか。
- **R2 配置の一度きりの資源の棚卸**: `ChainFinalized`（`resource_added` で走る系）・`DefaultPlacementBasis`・`RestoredPositionsClamped`・`StickyGroupLedger`・`BalloonLockLedger`・`ChainRealignPending`・`CharDragSession`・`BalloonSyncScaleState`・`ScopeRectWiring`・`LastInstalledShell`／`LastInstalledBalloon`・`CharCursors`・`WindowsEpoch` を、ゴーストごとか全体かに分ける。どれを席へ移すかで `areka-placement` の読み手（`chain_realign.rs`・`chain_rule.rs`・`follow/*`・`persist_save.rs`・`reset_pos.rs`・`script_balloon.rs` ほか）の範囲が決まる。
- **R3 App の範囲の書き手が 2 つの sylphya になる**: 2 体目の sylphya も App の範囲の置き場を持つ。2 体目は `LastGhost`・`LastRunning` を書かない（要件 2.6）が、ほかに App の範囲を書く道（`BootCount`・`BasewareRoots`・MCP の `set_property`・降ろす時の書き出し）が 2 体目から走るかを確かめる。走るなら同じファイルを 2 つの actor が読んで直して書く競合になる（集める仕事は `multi-ghost-closing` の持ち物だが、本 spec の 2 体目が起こしうるかは本 spec で判定が要る）。
- **R4 pasta のゴーストのデバッグの口**: pasta のゴーストは 127.0.0.1:9276 を握るので、pasta のゴーストを 2 体起こすと 2 体目の LOAD が落ちる。実機の確かめの 2 体目は pasta でないゴーストを選ぶか、落ちる枝（要件 1.5）の確かめとして使う。
- **R5 `\![move]` の基準の書き方**: 「本体側名/ID」の `/` を含む語を `read_base` が今どう読むか（旧書式・`--base` の新書式の両方）と、本体側名に `/` や `,` が入るときの切り方を ukadoc で確かめる。
- **R6 記録の欄**: UI の側の記録に席の識別子と名前を載せる形（行ごとの欄か、席の処理を囲む tracing の span か）。`log_history`（`get_log` の履歴）は取り決めの target の `ghost` 欄だけを読むので、span の欄が `get_log` の絞り込みに効くかを確かめる。
- **R7 wintf の鎖を複数にする時の後押しと帳簿**: 鎖ごとの根と錨・`CrossOwnerLink` の区間・組の結び目を外す判定（`pair_released_by_chain`）が鎖をまたいで干渉しないか。
- **R8 窓を作る閉包の非同期**: 2 体目の窓を作る閉包が task pool で走る間に 1 体目の切替・読み直しで `WindowsEpoch` が進むと、2 体目の窓まで作られなくなる。閉じた回数を席ごとに持つ必要があるか。

## 6. 要件に食い違う・直す方がよい所

1. **要件 7.3（仮定）**: 「ほかのゴーストへは `OnClose`・`OnCloseAll` を送らない」は、今ある降ろし方が `GhostRuntime::shutdown`（`runtime.rs`）で `KanadeMsg::ForceQuit` を送り、kanade の `force_quit` が `OnClose` の NOTIFY（Ref0 だけ・best-effort）を必ず積むため、`runtime.rs` に触らずには満たせない。OS のセッションの終了（`session_end.rs`・`CloseReason::System`）と切替の降ろし（`ghost_switch::take_down`）も同じ道で、今も `OnClose` の NOTIFY を送っている。直す案: 「ほかのゴーストは今の強制終了の道で降ろす（`OnClose` の NOTIFY が best-effort で届く）。`OnCloseAll` と、GET の `OnClose` と台詞の再生の順は `multi-ghost-closing`」と書き換える。
2. **要件 1.3**: 「ゴーストに関わる記録」に kanade・SHIORI・sylphya のスレッドの記録まで含めると、スレッドを起こす `runtime.rs` に触る（tracing の span は起こしたスレッドへ自動では渡らない）。直す案: 範囲を本体の側（`areka-session`・`areka-input`・`areka-placement`・`areka-runtime`・本体）の記録に絞るか、スレッドの記録は次のウェーブ以降（`runtime.rs` の約束が解けた後）と書く。
3. **要件 7.2・7.3 と brief の境界**: 全部の席を降ろすには `main::after_run`・`finish_after_run`・`session_end.rs` の「1 体を降ろす」所を繰り返しへ変える必要がある。brief は `session_end.rs`・`app_exit.rs` の止まる流れを `multi-ghost-closing` へ移している。直す案: Boundary Context に「全部の席を降ろす繰り返し（順と握手の決め以外）は本 spec」と書き、`multi-ghost-closing` の brief と揃える。
4. **要件 3.3**: 満たすには wintf の `ZOrderChainPlan` を複数の鎖にする必要があり（4.3）、Boundary Context の範囲の説明と brief の「触るファイル」に wintf が無い。直す案: 範囲に wintf の鎖の受け口（`zorder_chain.rs`・`zorder_chain_apply.rs`）を加えるか、要件 3.3 を「ゴーストをまたいだ鎖は持たない（鎖は 1 体ぶんだけを適用し、ほかの席の鎖の扱いは後の spec）」へ緩めるかを決める。
5. **要件 2.6**: 「App の範囲の記憶」として `areka.last.ghost`・`areka.last.running` の 2 つを挙げるが、`LastBalloon`・`LastShell` は Ghost の範囲なので 2 体目でも書いてよい（今の `record_last_used` はこの 3 つを 1 回で書く）。要件の字面は今のままで合うが、設計で「`LastGhost` だけを外す」と分かるよう、書いてよいものも並べる方が読み違いが無い。
6. **要件 6.2**: 「席を降ろした後に届いた知らせを捨てて記録」は、ゴーストごとの channel（4.2 の N1）なら受信端が席と一緒に落ちるので「届く」こと自体が起きず、記録する点が無い。中継（N2）なら記録の点がある。直す案: 「席を降ろす時に受信端に残っていた知らせを、捨てたこととして記録する」と、どちらの形でも確かめられる書き方にする。

## 7. 触る見込みのファイルの行数（今の値・上限 1,000）

| ファイル | 行数 | 書き添え |
|---|---|---|
| `crates/areka-session/src/ghost_switch.rs` | 970 | 最初に役目で割る（brief どおり） |
| `crates/areka-placement/src/lib.rs` | 915 | 足すなら先に割るか兄弟へ |
| `crates/wintf/src/ecs/window/zorder_chain_apply.rs` | 897 | 4.3 の Z1 を採るなら先に割る |
| `crates/areka-ghost/src/runtime.rs` | 880 | **触らない**（ウェーブの約束） |
| `crates/areka-session/src/boot_config.rs` | 775 | `BootContext.current` を席へ移すなら |
| `crates/areka-session/src/boot_resolve.rs` | 774 | 2 体目の経路の値 |
| `crates/areka-session/src/reload.rs` | 758 | 予約・`ReloadGate` を席ごとに |
| `crates/areka-runtime/src/frame/switch.rs` | 747 | 差し替えの相が `GhostWindows` を読む |
| `crates/areka/src/update/desk.rs` | 739 | 次のウェーブの `background-result-tick-wake` と重なる |
| `crates/areka/src/install/desk.rs` | 701 | 同上 |
| `crates/areka-runtime/src/lib.rs` | 698 | `wire_runtime` の挿入先 |
| `crates/areka/src/cli/parse.rs` | 681 | 4.4 の T1 を採るなら |
| `crates/areka-placement/src/persist.rs` | 676 | |
| `crates/areka-session/src/ghost_session.rs` | 646 | 席の型・起動の道 |
| `crates/areka/src/main.rs` | 624 | channel・閉包・`after_run` |
| `crates/areka-kanade/src/msg.rs` | 623 | N1 なら触らない |
| `crates/wintf/src/ecs/window/zorder_chain.rs` | 615 | Z1 なら |
| `crates/areka-input/src/lib.rs` | 580 | `MouseWiring` |
| `crates/areka-input/src/choice_drain.rs` | 496 | |
| `crates/areka-runtime/src/frame.rs` | 469 | `frame_system` を席ごとに |
| `crates/areka-input/src/balloon.rs` | 460 | |
| `crates/areka-placement/src/persist_save.rs` | 431 | `PersistWiring` |
| `crates/areka-session/src/readme/opener.rs` | 424 | |
| `crates/areka-input/src/user_break.rs` | 404 | |
| `crates/areka-runtime/src/shell_carry.rs` | 399 | |
| `crates/areka-session/src/shell_balloon_switch.rs` | 391 | |
| `crates/areka/src/menu/mod.rs` | 387 | |
| `crates/areka-runtime/src/frame/zorder_drain.rs` | 368 | |
| `crates/areka-runtime/src/frame/wiring.rs` | 363 | |
| `crates/areka/src/file_drop.rs` | 349 | |
| `crates/areka-session/src/app_exit.rs` | 331 | 窓の閉じ方を席に（止まる流れの決めは次の spec） |
| `crates/areka-session/src/ghost_session_scope_rect.rs` | 284 | |
| `crates/areka-session/src/ghost_session_handle.rs` | 251 | |
| `crates/areka-placement/src/zorder_chain_compose.rs` | 251 | |
| `crates/areka-runtime/src/move_cue_args.rs` | 249 | |
| `crates/areka-session/src/readme.rs` | 236 | |
| `crates/areka-runtime/src/move_cue_place.rs` | 230 | |
| `crates/areka-session/src/runtime_boot.rs` | 214 | |
| `crates/areka-session/src/session_end.rs` | 192 | 全部の席を降ろす繰り返し |
| `crates/areka-kanade/src/change.rs` | 188 | N1 なら触らない |
| `crates/areka/src/mcp/resolve.rs` | 173 | |
| `crates/areka-session/src/ghost_session_runtime.rs` | 164 | |
| `crates/areka-session/src/ghost_quit.rs` | 123 | 終わる相を席ごとに |
| `crates/areka-runtime/src/session_hooks.rs` | 75 | 口に識別子 |
| `crates/areka/src/mcp/get_active_ghost_list.rs` | 14 | |

読み手の広さ（本番）: `RuntimeWiring` 16 ファイル 20 か所・`GhostWindows` 26 ファイル 45 か所・`GhostSlot` 23 ファイル・`BootContext` 20 ファイル・`MouseWiring` 14 ファイル・窓の印の Query 9 ファイル・`ZOrderChainPlan` 8 ファイル（wintf 4・areka 4）。

## 8. 規模と危うさ

- **規模: XL** — World の単体の置き場を席の表へ移す建て付けの変更で、areka-session・areka-runtime・areka-placement・areka-input・本体・wintf にまたがり、既存テストの組み立ての書き直しも広い。
- **危うさ: High** — 読み手の取りこぼしが「別のゴーストへ漏れる」か「置き場が無い無操作の枝へ黙って落ちる」形で現れ、1 体のときには出ない。wintf の鎖の後押しは実機の OS の振る舞いに依る。

## 9. 設計の段への申し送り

- 推しの組み立ての候補（決めではない）: 席の持ち方は案 D（窓の側は識別子の Component、`!Send` の結線は席の NonSend の表、`SessionHooks` は識別子を引数に）、知らせは N1（ゴーストごとの channel・受信端は席）。どちらも型の制約（2.2）とウェーブの約束（`runtime.rs` に触らない）から来る。
- 先に決めること: 要件の食い違い 6 章の 1〜6、議題（下の 10 章）。
- 調べること: 5 章の R1〜R8。
- 最初のタスクの候補: `ghost_switch.rs`（970）を役目で割る。案 Z1 を採るなら `zorder_chain_apply.rs`（897）も先に割る。`placement/lib.rs`（915）に足すなら同じ。

## 10. 要件ディスカッションへの議題

> 要件ディスカッションでの振り分け: 1・2・5・6・8 と 5 章の R2〜R8 は設計の段（`/kiro-design`）で決める。3・7 は要件の議案にした。4 は議案（実機の入口の形）にした。6 章の 3・5・6 は要件の直し（自明）として反映済み、1・2・4 は議案にした。

1. 席の持ち方（案 A／C／D）と、「操作を起こした席」を下へ渡す形（引数で渡すか、World の現在値か）。
2. 知らせの送り主の付け方（N1／N2）。N1 なら `KanadeNoticeRx` の型と `register_systems` の引数が変わる。
3. 重なりの鎖を wintf で複数にするか（Z1）、要件 3.3 を緩めるか（6 章 4）。
4. 検査用の実機の入口の形（T1／T2／T3）。
5. 席の識別子を、1 体のときのゴーストの切替で保つか新しくするか（`multi-ghost-closing` の席ごとの切替の作り方に効く）。
6. `BootContext.current` を席へ移すか（メニュー・インストール・更新・切替の読み手 20 ファイル）、`BootContext` には根と置き場だけを残すか。
7. 要件 7.3 の書き換え（6 章 1）と要件 1.3 の範囲（6 章 2）。
8. 2 体以上での終了で全部の席を降ろす順（起きた順か逆か）と、OS のセッションの終了の期限を席でどう分けるか（期限は 1 つ・`shutdown_within` を順に呼ぶと後の席の持ち分が減る）。

## 11. 設計の段の調べ（2026-12-04・`/kiro-design` の設計生成）

- **Discovery Scope**: Complex Integration（既存の 1 体前提の置き場を N へ広げる・wintf に及ぶ）。外の新しいライブラリは無いので、調べは木の中のコードの読みだけ（下請け 4 本・読みだけ）。
- **使った skill と案内**: `kiro-spec-design`（rules の design-principles・design-discovery-light（拡張として）・design-synthesis・design-review-gate）。ドメインの skill（pasta 系・comment-cleanup）は本設計の範囲外。

### 11.1 調べの記録

#### R7 wintf の鎖を複数にする（`zorder_chain.rs` 615・`zorder_chain_apply.rs` 897）
- 帳簿 `CrossOwnerLink` は鍵を持たず、適用は「World の全部の帳簿」と 1 本の望む鎖を比べる。鍵ごとに今の手続きを素直に回すと、鍵 A の回しが鍵 B の結び目を全部外す（Teardown）。→ `CrossOwnerLink.key` を足し、比べを鍵で絞る。鍵が表から消えた帳簿は切り離せるので、鍵を外すのに墓標は要らない。
- 組の結び目の外れの判定 `pair_released_by_chain(Option<&ChainPlan>, …)` は apply・establish・maintain・sink の 4 か所で 1 本の鎖を見る。1 本で見ると、B の鎖が外した組を A の回しが戻し、往復になる。→ 4 か所を「どれかの鎖が外す」で揃える。
- 後押し（`nudge_command`）は自分の鎖の窓だけを名指しし `SWP_NOACTIVATE`。鎖をまたいでは干渉しない（B の窓が A の積みの間にあれば OS の順で押し出されるだけ・要件 3.3 の決めの範囲）。遅らせた窓の位置の束は apply では積まない（試験で固定済み）。
- 同じ窓が 2 つの鍵に出ると、2 つ目の持ち主の書き込みが 1 つ目を黙って上書きする。席は窓を共有しないので本番では起きないが、wintf の側で小さい鍵が勝つ純粋な関数で決める。記録を足すと `zorder_chain_tests.rs` の記録の数の固定（7 debug／3 error）を数え直す。
- 1 巡の順: 離れる窓の切り離し（全体 1 回）→ 全部の鍵の切り離し → 組の操作（全体 1 回）→ 全部の鍵の付け → 動いた鍵ごとの後押し。
- 分割の案: ファサード＋`_exec`・`_pair`・`_nudge`・`_os` の 4 本（`#[path]` の子）。`zorder_chain_apply_tests.rs` の `include_str!` の構造テストは兄弟ファイルも走査し、差し替えの目印を `_os.rs` へ移す（直さないと赤か、何も確かめずに緑になる）。

#### R2 配置の一度きりの資源 と R8 窓を作る閉包
- 席ごとにするもの: `ChainFinalized`（`resource_added` で一度だけ走る判定し直しがある）・`ChainFinalizeStall`・`ChainRealignPending`・`DefaultPlacementBasis`・`BalloonSyncScaleState`・`RestoredPositionsClamped`・`StickyGroupLedger`・`BalloonLockLedger`・`ZOrderChainPlan`（鍵へ）・`ZOrderAbsentReports`・`ScopeRectWiring`・`WindowsEpoch`・`PersistWiring`・`ShellCursorAssets`・`BootShellChoice`・`GhostWindows`。
- プロセスに 1 つでよいもの: モニタの写し 3 つ（窓を作る閉包は無いときだけ入れる）・`CharCursors`（窓の entity が鍵）・`LastInstalled*`・`BalloonHover`／`ShellBoxHover`・`CharDragSession`（ドラッグは 1 つ・席を持たせ閉じる席のときだけ消す）。
- 全部の窓を回して他の席を触ってしまう所: `sticky_follow.rs` の相手の窓をスコープ番号で探す 2 か所（最も危ない）・`balloon_lock.rs`・`sticky_group_ledger.rs`・`balloon_visibility_phase.rs`・`shell_cursor_assets.rs`・ハンドラを付ける 5 つの手続き（2 体目の閉包が 1 体目の窓にも付け直す）。
- 閉じた回数は `despawn_app_windows` だけが進め、`close_windows_for_restart`（切り替えの 2 か所）と `quit_app` から来る。席ごとにしないと、B の切り替えが A の窓を消し、A の作りかけの閉包も古い扱いで捨てる。読み直し（SHIORI だけ）は窓を閉じない。
- `GhostWindows` の読み手は本番 31 ファイル。全部のスコープを回す読み手と 1 つのスコープを引く読み手があり、どちらも席の entity の Component の読みへ揃える。
- `areka-placement/src/lib.rs`（915）は scope の windowposition（550〜779）とバルーンのずらしの作者倍率（449〜549）を外へ出せば約 585 行。

#### 起動の道と知らせ・終わり（R3 を含む）
- `GhostBootInputs`（`ghost_session.rs`）の `kanade_stop` は `boot_ghost`／`boot_ghost_strict`／`rebuild_runtime_in_place` の 3 か所でだけ使う。ここで起動ごとに channel を作れば `runtime.rs` は変えずに送り主が構造で決まる（`boot_with_balloon` は `Option<Sender<KanadeNotice>>` を受ける）。
- 約束の試験ファイル 2 本が固定するもの: `boot_config_module_policy_tests.rs` は `install_boot_context(&mut world, ctx, tx, policy)` の 4 引数・`BootContext { roots, roots_origin, app_profile_dir, helper_dir, argv_session, current }` ほかの組み立て。`boot_config_ghost_wiring_tests.rs` は `boot_config` の起動の選択肢の関数だけで、知らせ・`GhostBootInputs`・`GhostSlot` に触れない。
- 終わりの相 `run_ghost_quit_phase`（`ghost_quit.rs`）は `Update` の頭（`frame_system` の前）で走り、止まりの 1 件目で `quit_app`。FIFO の約束は「止まった kanade は止まりの後に何も出さない・切替先は汲み終えてから起こす」。`FirstExit` は席を持たない。
- 降ろし方: `GhostSession::shutdown_impl` → `GhostRuntime::shutdown`（`ForceQuit` を送り join・止まっていれば無害）。先に全部へ `ForceQuit` を送ってから待つと、降ろし途中の kanade が `force_quit` に入り直して `OnClose` を 2 度送る。→ 席を順に `shutdown_within`、期限は 1 つの始まりを共有。
- R3（App の範囲の書き手）: `LastGhost` は起動の `on_boot_ok` → `record_last_used_at_boot`・落ち着いたときの `record_steady_memory`・降ろした後の `write_switch_drop`（読み直しのゴースト・descript でも走る）。`LastRunning` は 1 体目の起動の前と同じ 3 か所。`BasewareRoots` は `roots/edit.rs` が置き場の publisher で書く。MCP の `set_property` の App の層は宛先のゴーストの actor が書く。書き込みは鍵ごとの SQLite の取引で待ち直しがあるので、2 つの actor が書いてもファイルは壊れない。`BootCount` は Ghost の範囲。→ 2 体目（由来 `TestEntry`）は App の範囲を書かない。
- `BootContext.current` の読み手は本番 20 ファイル・書き手は 3 か所（起動・`boot_into`・`set_current_balloon`）。
- `ghost_switch.rs`（970）の分け方: ファサード（型・`end_switch`）／`_entry`（受け口・求め・`reserved`・`accept_switch`）／`_notice`（止まり・知らせ・落ち着いた記憶）／`_boot`（`switch_to`・`take_down`・`boot_into`・`fatal`）。2 体以上の間のゴーストの切り替えを断る所は `request_ghost_switch_with` の `reserved` の直後（メニュー・台本・インストール・更新が全部通る・読み直しの道は `accept_switch` から入るので通らない）。

#### 入力・メニュー・MCP・`\![move]`・記録（R5・R6 を含む）
- 入力のハンドラは wintf の窓ごとの手続きで窓の entity を受ける。`MouseWiring.throttle`（スコープ鍵）・`BalloonWiring.hover`（スコープ鍵）・`BalloonHover`（スコープの集まり）は 2 体だと衝突する。押下・出入り・ホイール・`CharCursors` は entity 鍵で衝突しない。
- メニューの `MenuContext` はスコープだけ・保留の問い合わせは 1 つ。印は `BootContext.current` と `GhostSlot` から読む。ドロップは entity を持つが、インストールの注文 `InstallOrder` は席を持たない。更新の注文はゴーストのフォルダの写しと kanade を持つ。
- MCP: `active` は `GhostSlot` を読む 1 体前提。`ask_kanade`・`get_property`・`set_property`・`get_expression_table`・`check_script`・`dump_balloon`・`dump_surface` が単体の置き場を読む。`GhostSlot` を読む本番のファイルは本体 14・areka-session 8 前後。
- R5（`\![move]` の基準の書き方）: 旧い位置の形（4 つ目）と `--base=` の新しい形は同じ `read_base` を通る。今は `/` で切らず、正典の語でも数でもない基準は全部 `OtherGhostBase` の記録とスコープ 0。→ 最後の `/` の後ろが数なら ID、でなければ全体を本体側名。
- R6（記録の欄）: `get_log` の履歴の層は行そのものの欄だけを読み、span の欄を読まない。`ghost` の欄は台本と誤りの target でだけ読む。→ 行ごとの欄 `seat`・`ghost`。
- 起動の引数は表で読む（`cli/parse.rs`）。`--help` は README を開くだけで本文を作らない。README と表を突き合わせる試験は無い。文書に載せない引数の前例は無く、近いのは試験用の環境変数（`AREKA_APP_SMOKE_EXIT_MS` ほか）。
- 2 体の World の支え: `GhostSession::for_test`・`SwitchRig`（偽の SHIORI）・`RegionSource::Mock`・`MouseWiring::with_clock`・`MenuWiring::with_to_screen`。`GhostSlot(Some(` の組み立ては 51 か所・40 ファイル。

### 11.2 形の比べ（設計の段の決め）

| 案 | 中身 | 決め |
|---|---|---|
| A 席の表だけ | `!Send` も窓の側も全部 NonSend の表 | 採らない: `Added<ChainFinalized>` のような変化の検出が席ごとに効かない・席を降ろすときの消し漏れが増える |
| B ECS の部品だけ | 全部を Component | 不可: `RuntimeWiring`（`Rc`）・`MouseWiring`（`Box<dyn FnMut>`）・受信端は Component にできない |
| C 席の差し替え | 処理の前後で World の単体の置き場を入れ替える | 採らない: wintf のハンドラの前後に差し込む所が無い・入れ替え忘れが別の席を読む形で黙って出る |
| D 組み合わせ | 窓の側＝席の entity の Component・`!Send`＝`GhostSeatMap<T>`・窓の印に席・席の識別子を引数で渡す | **採る** |
| 現在値の cursor | `SessionHooks` は `fn(&World)` のまま、World に「今処理中の席」を置く | 採らない: C と同じ漏れ方（入口を 1 つ忘れると別の席）。`SessionHooks` に席の引数を足す |
| N1 席ごとの channel | 起動ごとに channel・受信端は席 | **採る**（送り主が構造で決まる・同じ巡で捌ける・`runtime.rs` に触らない） |
| N2 中継スレッド | 席ごとの channel → 中継 → 1 本 | 採らない: 同じ巡に届かないことがある（1 フレーム遅らせない決まり）・スレッドが増える |
| Z1 鍵つきの複数の鎖 | wintf の `ZOrderChainPlan` を鍵ごと | **採る**（要件の確定事項 4） |
| T1 起動の引数 | `--test-extra-ghost`（文書に載せない） | **採る**（要件の確定事項 2）・本番の関数 `boot_extra_seat` を試験と共有 |

### 11.3 合成（design-synthesis）

- **一般化**: 「1 つだけの置き場を N に」は 15 種の結線と 16 種の窓の側の状態で同じ問題。器を 2 つ（`GhostSeatMap<T>` と席の entity の Component）に絞り、型ごとの専用の表を作らない。消し方の登録 `GhostSeatForgetters` で、クレートをまたいだ器の掃除を 1 つの手順にする。鎖の鍵も席の識別子から作る（wintf は意味を知らない `u64`）。
- **作るか借りるか**: bevy_ecs の Component・Added・hook と std の mpsc で足りる。外のクレートは足さない。
- **簡素化**: 席の識別子は 1 つの型（`GhostSeatId`）で、窓の印・席の表・鎖の鍵・記録の欄・MCP の宛先・`\![move]` の解きの全部が同じ値を使う。「今処理中の席」の暗黙の現在値・中継スレッド・席ごとの World は作らない。席の識別子を Entity で代用しない（Entity の番号は使い回される）。

### 11.4 危うさと手当て

- 器の消し漏れ → `forget_seat` の試験と、各クレートの登録した消し方の数の固定。
- 組の結び目の判定の 1 本の鎖の読み残り → 4 か所を `pair_released_by_any_chain` に揃え、2 つの鍵の往復が起きない試験。
- 全部の窓を回す読み手の絞り漏れ → 2 体の World の漏れの試験（特に `sticky_follow.rs` の相手探し）。
- 1 体の互換 → 組み立てを補助 1 つへ寄せてから型を変える・各段で全部のテストを緑。
- 実機の確かめの道具が字面で読む記録の行 → 欄を足す前に `signoff-scan.ps1` と `tools/perf` の `.ps1` の読みを確かめる。
- 実機で pasta のゴーストを 2 体起こすとデバッグの口（9276）で 2 体目が落ちる → 2 体目は pasta でないゴースト。

## 12. 設計の議論の決め（2026-12-04・全議題を推奨案で確定）

- 同じウェーブの約束: `boot_config_module_policy_tests.rs` は送り口の引数を外す 1 か所と `BootContext` の欄の名前の 1 か所だけを変え、`shiori4-com-retire` の着地の後に直す（両セッションで合意）。根拠: 使い道の無い送り口を残すと届かない口が残る。
- `BootContext.current` → `BootContext.startup`（起動の決め）。根拠: 正本が席の `GhostSeatCurrent` に移り、名前と中身が合わなくなる。
- 席の識別子はゴーストの切り替えで保つ・ほかの席の `OnClose` の理由は終了の理由と同じ種類・`--test-extra-ghost`・`TestEntry` の席の `set_property` は通す・記録の欄は `seat`／`ghost`。
- SSP の測り（同日・排他テストの机を取って実施）: Emily を呼んだ状態でぱすたさんの \0 の窓を SendInput で 1 回左クリック（押す前に窓の下の pid が SSP であることを確かめた）。手前の窓は SSP に移らず、`ghost_name` を省いた `currentghost.name` は Emily のまま＝利用者のクリックでは省いた宛先は替わらない。
