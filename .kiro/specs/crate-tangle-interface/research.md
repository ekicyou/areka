# ギャップ分析: crate-tangle-interface

- 測った版: main `56ceff094` に棚卸の文書の変更（`4100ca319`）が載った作業ブランチ。
- 数は `cargo run -p crate-survey -- measure` で取り直した。口の数・依存の行・重複した依存の数は、requirements.md の表と一致した。
- この文書は調べた事実と選び方を並べる。決めるのは要件の話し合いと設計である。
- パスは `crates/` からの相対で書く。`runtime`・`session` は、それぞれ `areka-runtime/src`・`areka-session/src` の略である。
- 要件の番号には R を付ける（R2.6 など）。R の無い「3.5」などは、この文書の節の番号である。

## 1. 要点

1. **「メッセージに置き換える」7 口のうち、bevy の `Message`（ためて後で読む形）で順と時点を保てる口は無い。** `open_readme`・`open_settings` は同じフレームに収められるが、まとめて届いた求めの順が変わる。残る 5 口は、呼んだその場で処理が終わることを後続の処理が前提にしている。その場で動く形（オブザーバーのイベント）なら候補になるが、要件はどちらを指すかを書いていない。
2. **「残す」とした `SessionHooks` の 4 口（`set_shell_dir`・`set_current_balloon`・`record_last_skin`・`reload_skin_applied`）は、状態を読み書きするだけなので消せる見込みがある。** 答えをその場で使うことは、World を直接読み書きする妨げにならない。
3. **「状態を降ろす」とした `update_busy`・`install_busy`・`events_withheld` は、値ではなく計算した答えである。** 真偽の値だけを降ろすと、R2.6 が禁じる写しになる。
4. **残す口のフィールドの渡し忘れは、今もコンパイルの誤りになる。** 見つからないのは「束が World に無い」ことだけである。
5. **`Cargo.toml` から消える通常の依存の行は 0 の見込みで、あっても 1〜2 行である。** 口のためだけに在る行が無い。背骨の 4 クレートには、インターフェースのクレートを指す行が 1 つずつ増える。

## 2. 今のコードの形

### 2.1 束の据え方と読み方

| 束 | 定義 | 据える所 | 無いとき |
|---|---|---|---|
| `SessionHooks`（14） | `runtime/session_hooks.rs:21` | `session/hooks.rs:23`（`session/ghost_session.rs:63` から） | `session_hooks_missing` を記録し、`NO_BODY`（`:69`）で続ける |
| `BodySystems`（16） | `session/body_systems.rs:12` | 値は `areka/src/main.rs:410`、`register_systems(world, body)` の引数で渡す（`main.rs:222`） | `body_systems_missing` を記録し、`NO_BODY` で続ける |
| `InputHooks`（1） | `areka-input/src/hooks.rs` | `session/app_exit.rs:151` | `input_hooks_missing` を記録し、終了だけを指示する |
| `TooltipPort`（4） | `areka-input/src/tooltip_port.rs:51` | `areka/src/reactor/tooltip.rs`（`main.rs:299`。最初のゴーストを起こした後） | 「使えない」として扱う |

3 つの束は `register_systems` の中で据える。`BodySystems` は引数、`SessionHooks` と `InputHooks` は全部のフィールドを書いた値なので、フィールドを 1 つ落とすとコンパイルが通らない。

### 2.2 使える仕組み

- **席ごとの入れ物**: `areka-placement/src/seat.rs` の `GhostSeatMap<T>` と `in_seat_map`・`in_seat_map_mut`・`take_from_seat_map`・`forget_in_seat_map` が、型を問わず使える。降ろした状態はこれに載せられる。
- **席の名前**: 同じファイルの `GhostSeatNames` と `seat_ghost_name` が、席の名前をすでに持つ。
- **上の層への知らせ**: 今の書き方はオブザーバーである。`areka-emo-present/src/presenter/picture_changed.rs:16` が `world.trigger(ShownPictureChanged { .. })` を呼び、本体の `areka/src/taskbar_button/thumbnail.rs:315-337` が受ける。
- **bevy の `Message`**: ワークスペースに使用例が 1 件も無い。

### 2.3 bevy 0.20.1 で確かめた制約

- `World::trigger` は、呼んだその場でオブザーバーを走らせる。
- `&mut World` を取る系は、オブザーバーにできない（`observer/distributed_storage.rs:474` の assert で止まる）。
- オブザーバーが `Commands` に積んだ処理は、`trigger` が戻っても終わっていない。`observer/runner.rs:122` は World の列へ積むだけで、`trigger_ref_with_caller`（`observer/mod.rs:101-112`）は列を流さない。**その場で終わらせるには、呼ぶ側が続けて `world.flush()` を呼ぶ必要がある。** このとき、先に積まれていた無関係な処理も一緒に流れる。
- 上の層の関数の多くは `&mut World` を取るので、「`Commands` に積み、呼ぶ側が流す」形になる。

## 3. 口ごとの調べ

「降ろす」は状態を降ろして口を消すこと、「移す」は処理ごと下の層へ移すことを指す。

### 3.1 SessionHooks（14）

| 口 | 本番の呼び出し元 | 答えの使い方 | 触る状態と、その型が名指すクレート | 実現できるか |
|---|---|---|---|---|
| `kanade` | `runtime/balloon_visibility_phase.rs:896`、`runtime/frame/`: `default_pos_query.rs:160`・`move_complete.rs:73`・`scale_notice.rs:97`・`status_report.rs:321`・`switch.rs:354,922` | その場で送る | `Sender<KanadeMsg>`（areka-actor・areka-kanade） | 降ろせる。落とす道が複数ある（3.5） |
| `seriko_sink` | `areka-input/src/char_watch.rs:224`、`runtime/frame/`: `attach.rs:363`・`scope_add.rs:468,624`・`status_report.rs:208`・`switch.rs:471,714`、`runtime/shell_carry.rs:288,353,381`・`shell_carry_dress.rs:77` | その場で送る | `SerikoSink`（areka-seriko） | 降ろせる。落とす時点が最も厳しい（3.5） |
| `ghost_ref_name` | `runtime/frame/switch.rs:810` | その場で使う | 名前の文字列 | 降ろす型は要らない。`seat_ghost_name` で足りる。ただし descript の名前が空のとき、口は空文字を返し、`GhostSeatNames` はフォルダ名を持つ。この差を決める必要がある（R4.1） |
| `ghost_folder` | `runtime/frame/window_state.rs:222` | 記録にだけ使う | `GhostSeatCurrent` の `CurrentGhost`（`session/boot_config.rs:15,188`・`boot_resolve.rs:40-87`）。中身は `PathBuf`・`String`・列挙だけ | 降ろせる |
| `set_shell_dir` | `switch.rs:796` | 偽なら warn | `GhostRuntime`（areka-ghost）・`BootContext.roots`・`shell_memory::layer_root` | `GhostRuntime` に下の層から届けば消せる。`layer_root` はディスクからシェルの番号を読むので、R1.2 によりインターフェースのクレートには置けない。areka-runtime へ移すことになる |
| `set_current_balloon` | `switch.rs:874` | 偽なら warn | `GhostSeatCurrent`・`GhostRuntime`・引数の `SkinCandidate`（areka-runtime） | 同上。`SkinCandidate` の置き場も動く |
| `record_last_skin` | `switch.rs:902` | 偽なら warn | `SylphyaPublisher`（areka-sylphya）へ書き込みを頼む（`session/boot_resolve.rs:656,671`） | 送り手に届けば消せる。記録の出所に注意が要る（3.6） |
| `reload_skin_applied` | `switch.rs:806,870` | 真偽で早く戻る | `ReloadInFlight`（`session/reload.rs:762,769`）。`ReloadTarget`・`SkinKind`（areka-runtime）と `ReplyReceiver<TalkGap>` を名指す | 値の読み書きだけなので降ろせる。areka-runtime の 2 つの型も一緒に降ろす必要がある |
| `ghost_switch_in_flight` | `switch.rs:395`、`areka-input/src/tooltip_turn.rs:109` | その場で判定 | `SwitchInFlight`（`session/ghost_switch.rs:133`）。`SwitchCopy` を含め、標準ライブラリの型だけ | 降ろせる |
| `events_withheld` | `runtime/frame/move_complete.rs:46`・`scale_notice.rs:83` | その場で判定 | `GhostSwap` の `Arc<Mutex<Board>>`（`session/ghost_swap/mod.rs:79`・`board.rs`）から計算する。配送のスレッドが `SeatGate` を通して `Board` を書き換える。`GhostSwap` は `TalkClock`（areka-runtime）も持つ | 真偽だけを降ろすと写しになる。`Board` ごと移すか、残すかの 2 択（議題 5） |
| `seat_leaving` | `areka-input/src/tooltip_turn.rs:109` | その場で判定 | `SeatClosing`（`session/seat_closing.rs`）。標準の型だけで、フィールドは非公開 | 降ろせる。読み書きの関数を公開する |
| `menu_open` | `runtime/frame/raise_on_talk.rs:208` | その場で判定 | `areka-input/src/hold.rs` のスレッドごとの変数。World に無い | `hold.rs` を areka-runtime へ移せば、口は消えて下の層が直接読める。World の資源にする形は、`HoldGuard` の `Drop` が World に触れないので難しい |
| `skin_phase_ended` | `switch.rs:100` | 答えなし | `reload.rs:780` が次の切り替えを受理し、kanade へ送る | `Message` では不可。1 つの排他の系 `frame_system`（`runtime/frame.rs:195`）が席ごとに全部の相を回すので、次の系まで待つと後の相とほかの席より遅れる。オブザーバーと `flush` なら、その場で終えられる |
| `scope_windows_changed` | `runtime/frame/scope_add.rs:215,434,528` | 答えなし | 受け手の差し込み・入力の控えの忘れ・隠す印の同期 | `Message` では不可。`:434` は、同じ関数が続けて行う装着と預かった表示の指令より先に終わる必要がある。オブザーバーと `flush` なら候補になる |

### 3.2 BodySystems（16）

| 口 | 本番の呼び出し元 | 中身と時点 | 実現できるか |
|---|---|---|---|
| `menu_poll`・`after_input` | `session/ghost_session.rs:79,85` | 起動時に系を登録するだけ | 口でなくてよい。`register_systems` を段に分け、本体が段の間で自分の登録を呼べば消える |
| `after_char_pointer`・`after_balloon_pointer` | `ghost_session.rs:333,335` | 窓に受け手を差し込む。窓を作る時と `scope_windows_changed` の中から呼ぶ | 残す。オブザーバーも候補だが、キャラ窓の差し込み → 本体 → バルーン窓の差し込み → 本体の順をテストが固定している（`session/body_systems_tests.rs`） |
| `after_runtime_wired` | `session/ghost_session_runtime.rs:43` | `&GhostRuntime` を借りる。`wire_mouse_input` と `on_boot_ok` の間 | 残す。`GhostRuntime` を席の入れ物へ出せば、イベントの候補になる |
| `bind_seat` | `body_systems.rs:61`（`put_session` から） | 席の結線。input → readme → 本体の順 | 残す。その場で動くイベントも候補になる |
| `forget_seat` | `body_systems.rs:68` | `GhostSeatForgetters` に登録済み | 本体が `GhostSeatForgetters` へ直接登録すれば消える。登録の列での順が変わらないようにする。この入れ物は対象外の口なので、R2.5 の数え方を決める必要がある |
| `on_switch_end`・`on_steady` | `session/ghost_switch_notice.rs:159,173,190` | 答えなし。席ごとの知らせの繰り返しの中で、次の席より先に動く | `Message` では不可。知らせを回す `run_ghost_quit_phase`（`session/ghost_quit.rs:43`）は、OS の終了の窓の手続き（`session/session_end.rs:120`）からも呼ばれる。その後に系が回る保証が無いので、ためたメッセージは読まれない。加えて `install::desk::on_steady` は、その中で次の切り替えを頼むことがある |
| `overwrite_between` | `session/ghost_switch_boot.rs:95` | 降ろした後・起こす前。待ちの印を立てることがある | 残す |
| `update_busy` | `session/ghost_swap/director.rs:139`・`ghost_switch_entry.rs:148`・`reload.rs:339`・`shell_balloon_switch.rs:186` | `stage != Idle` か `after_switch` が在る（`areka/src/update/desk.rs:613`） | 計算した答え。議題 6 |
| `install_busy` | `director.rs:138`・`reload.rs:342`・`shell_balloon_switch.rs:197` | `busy`・待ちの列・上書きの預かりのどれかが在る（`areka/src/install/desk.rs:199`）。預かりは `NarArchive` を持つ（`overwrite.rs:27-47`） | 計算した答え。型ごと降ろすと、インターフェースのクレートが areka-nar を名指す。議題 6 |
| `cue_sinks` | `session/runtime_boot.rs:89` | 作った箱をその場で組み込む | 残す |
| `stop_reactor` | `session/session_end.rs:177` | OS の終了の窓の手続きの中。残り時間を受け取り、終わりの記録より先に済ませる | 残す。戻った後にプロセスが止められることがある |
| `open_readme`・`open_settings` | `session/readme.rs:327,337` | 答えなし。`Input` の系が、開く求めを届いた順に処理する途中で呼ぶ | `Message` なら同じフレームに収まるが、`ReadmeRequest::Open` との順が変わる。順を保つなら、オブザーバーと `flush` にするか、本体が受け口を持つ |

### 3.3 InputHooks（1）と TooltipPort（4）

| 口 | 本番の呼び出し元 | 実現できるか |
|---|---|---|
| `escape` | `areka-input/src/lib.rs:597`（ポインタの受け手の中） | `Message` では不可。窓が残ったまま、ほかの受け手と系が走る。中身の `quit_app`（`session/app_exit.rs:112`）が使うのは placement・runtime・wintf の物で、`app_exit.rs` 全体では kanade・sylphya・`MouseWiring` も名指す。終了の部品を areka-input へ移せば、口は消えて直接呼べる |
| `ready`・`show`・`progress`・`hide` | `areka-input/src/tooltip_turn.rs:132`・`:328`・`:239,272`・`:382` | `ready` と `show` の答えはその場で使う。areka-input が areka-reactor（段 2・areka-actor だけに依存）に依存し、ツールチップの実装と土台の取っ手を下へ移せば、4 口とも消えて同じ呼び方のまま残る。代わりに windows-reactor への依存が areka-input まで届く |

### 3.4 要件の案と調べの差

| | 要件の案 | 調べの結果 |
|---|---|---|
| 状態を降ろす | 10 | 確実に降ろせるのは 7（`kanade`・`seriko_sink`・`ghost_ref_name`・`ghost_folder`・`ghost_switch_in_flight`・`seat_leaving`・`menu_open`）。`events_withheld`・`update_busy`・`install_busy` は議題 |
| メッセージ | 7 | `Message` の形なら 0。その場で動くイベントの形なら最大 6。`escape` は処理を下へ移す道が合う |
| 残す | 18 | このうち 4（切り替えの後始末）は状態として消せる見込み。3（`menu_poll`・`after_input`・`forget_seat`）は流れを直せば消せる。4（`TooltipPort`）は実装を下へ移せば消せる。残るのは 7 |

**最も理想に寄せた形で残る口は 7**（`after_char_pointer`・`after_balloon_pointer`・`after_runtime_wired`・`bind_seat`・`overwrite_between`・`cue_sinks`・`stop_reactor`）である。`events_withheld`・`update_busy`・`install_busy` を残す決めにすると 10 になる。

### 3.5 送り手を落とす道

`kanade` と `seriko_sink` を `GhostSession` から席の入れ物へ出すと、次の道のすべてで、今と同じ時点に落とす必要がある。

- `GhostSeats::take` を使う道: `session/ghost_seats.rs:259,302`・`ghost_switch_boot.rs:329`・`ghost_seats_shutdown.rs:79`
- 実行系だけを差し替える道: `split_runtime`・`attach_runtime`（`session/ghost_session_handle.rs:87,94`）
- 終了の段で先に落とす道: `detach_for_reap`

seriko の送り手が 1 つでも残ると、seriko のスレッドの終わりを待つ所が止まる。送り手は `CueSinkSources` の中にも在る。R2.7 は最初の段だけを例に挙げているので、設計では全部の道を表にする必要がある。

別の形として、`GhostRuntime`（areka-ghost）を `GhostSession` から出し、それだけの席の入れ物に置く道がある。areka-runtime と areka-input はすでに areka-ghost に依存しているので、送り手・名前・`set_shell_dir`・`set_balloon_dir`・`sylphya_publisher` に下の層から直接届く。代わりに、実行系なしで送り手だけを差すテスト（`for_test`・`with_seriko_sink`）の組み方と、終了のときの持ち主を直すことになる。

### 3.6 記録の出所

`tracing` の出所は、書かなければモジュールの道になる。関数を別のクレートへ移すと、`RUST_LOG` で選ぶ名前が変わる。

**影響は `RUST_LOG` だけではない。** MCP の `get_log` は、出所の前方一致で記録を種別に分ける。`areka_session::boot_resolve`・`boot_config`・`ghost_session`・`ghost_switch`・`readme` は `status` になる（`doc/ssp-mcp/log-convention.md:53-59`。同じ規則を `session/log_history.rs` の `RULES` が持ち、`log_history_convention_tests.rs` が一致を見る）。たとえば `record_last_shell` の `last_shell_recorded` を移すと、`get_log` の `status` から消える。移す記録には `target:` で今の名前を明示する必要がある。`areka_session::app_exit` も `doc/testing.md:47` が名指している。

## 4. インターフェースのクレートの段と輪

- `GhostSeatId`（areka-placement・段 4）を名指すので段 5 になる。areka-runtime 6・areka-input 7・areka-session 8・areka 9 で、段の数は 9 から 10 になる。
- areka-kanade・areka-seriko・areka-ghost・areka-sylphya・areka-talk・areka-actor を名指しても輪にならない。areka-talk を取り込むと輪になる（areka-kanade・areka-sakura・areka-ghost が使う）。仮 2 は正しい。
- **`SkinKind`・`SkinCandidate`・`ReloadTarget`・`TalkClock` は areka-runtime が定義している。** これらを名指す型（`ReloadInFlight`・`GhostSwap` など）をそのまま降ろすと、インターフェースのクレートが areka-runtime に依存し、R1.3 に反して輪になる。先に areka-runtime の型も降ろすか、名指さない形に分ける必要がある。R1.1 は「降ろす型」とだけ書くので、上の層の型に加えて areka-runtime の型も動くことを明示したほうがよい。
- 型を areka-placement に置いて段を増やさない道は、areka-ghost の型を名指す場合に使えない。許す値の表が、placement から areka-ghost への依存を禁じている。

## 5. 残す口の据え忘れをコンパイルで見つける形

| 形 | 良い点 | 弱い点 |
|---|---|---|
| 起動の引数（今の `BodySystems` の形）を全部の束に広げ、読む側は無条件に引く | 今の形の延長で済む。フィールドの渡し忘れはすでに誤りになる | 起動の関数を呼ばずに World を組んだ場合は、コンパイルでは見つからない（読んだ時に panic する） |
| 据えたことの証の値を、最初のゴーストを起こす関数の引数に取る | 「登録せずに起動する」書き方もコンパイルで落ちる | 証の値を起動の道に通す手間がある |
| トレイト | 実装し忘れがコンパイルで落ちる | 箱に入れると World の資源になり、据え忘れの問題が戻る。`crate-survey` が数えない形にもなる（R2.5） |
| 型の引数 `register_systems::<B>()` | World に置く物が無い | 型の引数が系・閉包・箱の中まで広がる |

- `..NO_BODY` で埋める書き方が本番から使えると、渡し忘れが隠れる。`SessionHooks::NO_BODY` は公開なので、テストの支えへ移す必要がある。
- `TooltipPort` は最初のゴーストを起こした後に据わる。R3.2 の「起動してから終わるまで」を満たすには、据える時点を早めて中で「使えない」を返すか、実装を下へ移すことになる。
- `NO_BODY` を使うテストは 35 ファイル 83 か所ある。空の束をテストの支えに置けば、`..NO_BODY` の書き方は名前の変更で済む。
- **束を据えずに World を組んでいるテストは、今は黙って `NO_BODY` を得ている**（`cfg(test)` では記録も出ない）。無条件に引く形にすると、これらは panic する。静的な検索では数えられないので、実装の最初に「引けなければ panic」に変えて赤の数を測る必要がある。【要調査】

## 6. 要件と資産の対応

| 要件 | 使える資産 | 差（区分） |
|---|---|---|
| R1 クレート | `GhostSeatMap<T>`・`crate-survey` の許す値の表 | クレートが無い（Missing）。areka-runtime の型が輪を作る（Constraint） |
| R2 仕分け | オブザーバーの前例 | 「メッセージ」の意味が決まっていない（Unknown）。計算した答えの扱い（Constraint） |
| R3 据え忘れ | `register_systems` の引数 | World に無い場合の確かめ（Missing）。受け手の無いイベントは対象になっていない（Missing） |
| R4 振る舞い | 順を固定するテスト（`body_systems_tests.rs` ほか） | 記録の出所が動く（Constraint）。OS の終了の道の順は、降ろす道ごとに確かめが要る（Unknown） |
| R5 依存 | `crate-survey` の `files_prod` | 消える行はほぼ無い（Constraint） |
| R6 数 | `crate-survey measure`・`gate` | イベントの受け手の数は数えられない（Missing） |
| R7 文書 | 名前の検索 | 一覧に 3 本足す（下の 7） |
| R8 steering | `structure.md:305,347,364,503` | 書き直しだけ |
| R9 進め方 | 束ごとの段 | 30 タスクの上限に近い（Constraint） |

## 7. 要件と食い違う所・足りない所

| 要件 | 内容 |
|---|---|
| R2.2 と仕分けの表 | `set_shell_dir`・`set_current_balloon`・`record_last_skin`・`reload_skin_applied` は状態の口の定義に当たる。表は「残す」に入れている |
| R2.3・R4.2 | `Message` では、7 口のどれも「同じフレーム・同じ順」を満たさない。その場で動くイベントを含むのかを書く必要がある |
| R2.5 | 数えない形の例に、オブザーバーが無い。イベントへ置き換えた口を「消した」と数えるかが決まらない |
| R2.6 と仕分けの表 | `update_busy`・`install_busy`・`events_withheld` は計算した答えで、真偽だけを降ろすと写しになる |
| R1.2 | `menu_open` のスレッドごとの変数、`layer_root` のディスクの読み取り、`record_last_skin` の送信と記録は、インターフェースのクレートに置けない。置き場は areka-runtime になる |
| R1.1・R1.3 | areka-runtime の `SkinKind`・`SkinCandidate`・`ReloadTarget`・`TalkClock` を降ろすことが、輪を避ける条件になりうる |
| R2.7 | 例が最初の段だけである。落とす道は複数ある（3.5） |
| R3.1 | フィールドの渡し忘れは今も誤りになる。足りないのは「束が World に無い」ことの確かめである。R3.5 の確かめ方も、この場合を対象にする必要がある |
| R3 全体 | イベントに置き換えると、受け手の登録し忘れは記録も残らず、口のときより見つけにくくなる。この場合の決まりが無い |
| R3.2・R3.6 | `TooltipPort` は起動の途中で据わる |
| R4.1 | `ghost_ref_name` を `GhostSeatNames` に替えると、descript の名前が空のゴーストで答えが変わる |
| R4.3 | 「`RUST_LOG` で選ぶ道」だけでなく、`get_log` の種別も変わる（3.6） |
| R5.1・R5.3 | 満たせるが、消える行は 0 の見込みである。口のためだけに在る行が無い。使うファイルが最も少ないのは areka-input の actor・ghost・seriko・talk（各 1）、areka-session の sakura（1）、areka の mcp-bridge（1） |
| R7.1 と調べの表 | research.md だけが名指す `check-script-arg-checks`・`crate-tangle-src-folders`・`dressup-change-events` が一覧に無い。設計が `BodySystems` を名指す `double-boot-guard`・`timer-raise-directives` は、席の忘れの登録の数（今は 13）の前提も確かめる必要がある |

## 8. 進め方の選び方

### A. 今のクレートを広げる（新しいクレートを作らない）
状態の型を areka-runtime か areka-placement に置く。
- 良い点: 段が増えず、`SkinKind` などを動かさずに済む。
- 弱い点: brief は、状態を areka-runtime に持たせる案を退けている。やり取りの型が 1 か所に集まらず、R1 の目的を満たさない。

### B. インターフェースのクレートを作り、要件の仕分けの案どおりに進める
- 良い点: 今の要件に沿う。残す口の形は今の引数の延長で済む。
- 弱い点: 「メッセージ」の 7 口は R2.4 により残すほうへ移るので、実際に消えるのは 7〜10 口になる。切り替えの流れ（`switch.rs`）は、4 口のために上の層を呼び返し続ける。

### C. インターフェースのクレートに、流れの組み替えを合わせる（理想の形）
B に次を足す。
1. `GhostRuntime` か送り手を席の入れ物へ出し、切り替えの後始末の 4 口を消す。
2. 登録を段に分け、`menu_poll`・`after_input`・`forget_seat` を消す。
3. 終了の部品を areka-input へ、`hold.rs` を areka-runtime へ移し、`escape`・`menu_open` を消す。
4. その場で終わる知らせを、イベントと `flush` にする。
5. ツールチップの実装を areka-input へ移し、`TooltipPort` を消す。

- 良い点: 35 口が 7〜10 口まで減る。残る口は、本体の処理をその場で走らせるものだけになる。
- 弱い点: 終了と切り替えの持ち主が変わるので、確かめる範囲が広い。イベントは受け手の登録し忘れを見つけられない。windows-reactor への依存が areka-input まで届く。

**設計への勧め**: C を目標の形とし、1〜3 を採る。4 と 5 は良い点と弱い点が釣り合うので、議題 1 と 9 で決めてから入れる。1〜3 は呼び方が同期のままなので、順と時点を保つ根拠を示しやすい。1〜3 だけなら残る口は 20（計算した答えの 3 口も消せば 17）で、4 で 6 口、5 で 4 口がさらに減る。

## 9. 影響の広さと見積もり

| 対象 | 本番のファイル | テストのファイル |
|---|---:|---:|
| `SessionHooks` を名指す | 17 | 23 |
| `BodySystems` | 14 | 14 |
| `InputHooks` | 3 | 1 |
| `TooltipPort` | 3 | 2 |

型を動かす場合の目安（名前の検索による概数。本番とテストの合計）は、`GhostSeats` 86・`SwitchInFlight` 84・`ReloadInFlight` 24・`SeatClosing` 22・`GhostSeatCurrent` 11 である。据え忘れだけを確かめるテストは、`areka/src/session_tests/body_systems_tests.rs` の `missing_body_systems_logs_and_answers_idle`・`register_systems_installs_body_systems` と、`areka-input/src/hooks_tests.rs` の `escape_without_hooks_logs_and_still_requests_exit` の 3 本である。

- **手間**: B は L（1〜2 週）、C は XL（2 週超）。C は持ち主の組み替えと、束ごとの段の確かめを含むため。
- **危うさ**: B は中。型の引っ越しが主で、落とす道は数えられるため。C は高。seriko の終わり待ちで止まる・OS の終了の道で処理が落ちる、という 2 つの壊れ方が、普段の操作では表に出にくいため。
- **タスクの数**（見立て。根拠は束と段の数だけ）: B は 24〜30、C は 30 を超える見込みで、R9.3 の手続きに当たる。分ける場合、要件の境目（`SessionHooks` と `InputHooks`／`BodySystems` と `TooltipPort`）は依存の向きと合う。

## 10. 話し合いと設計で決めること

1. **「メッセージ」の意味。** `Message`（ためて読む）か、その場で動くイベントか。イベントを使うなら、`flush` を呼ぶ決まり、受け手の登録し忘れの見つけ方、「消した」と数えるかも決める。
2. **切り替えの後始末の 4 口**を、状態の口として消すか。
3. **送り手の置き方。** 送り手だけを出すか、`GhostRuntime` ごと席の入れ物へ出すか。
4. **areka-runtime の型**（`SkinKind`・`SkinCandidate`・`ReloadTarget`・`TalkClock`）も、インターフェースのクレートへ降ろすか。
5. **`events_withheld`**: `Board` ごと移すか、残すか。
6. **`update_busy`・`install_busy`**: 窓口の段の型ごと降ろすか、残すか。「忙しい」を 1 つの値として持ち直し、窓口がそれを更新する形は、R2.6 の写しに当たるかの判断が要る。
7. **`menu_open`**: `hold.rs` を areka-runtime へ移すか。
8. **登録の段分け**（`menu_poll`・`after_input`・`forget_seat`）を範囲に入れ、消した口と数えるか。
9. **`TooltipPort`**: 実装を areka-input へ移して windows-reactor への依存を許すか、口を残すか。
10. **`escape`**: 終了の部品を areka-input へ移すか、口を残すか。
11. **残す口の形**（5 の表）と、束を据えないテストの直し方。
12. **移した記録の出所**を `target:` で今の名前に保つか。R4.3 に `get_log` の種別を加えるか。
13. **`ghost_ref_name`** の、名前が空のときの答え。
14. **依存の行**の見込み（ほぼ減らない）を受け入れるか。brief の「依存の行を消す」の読み方が変わる。
15. **spec の分け方。** C を採ると 30 タスクを超える見込みなので、R9.3 をいつ行うか。

### 10.1 分け方

- **要件の話し合いで決める**: 1・2・5・6・8・9・10・14・15 と、11 のうち記録と空の束の扱い。
- **設計で決める**: 3（送り手の置き方）・4（areka-runtime の型の動かし方。輪を作らないことは R1.1 と R1.3 が求める）・7（`hold.rs` の置き場）・11 の具体的な形・12（`target:` の付け方。R4.3 が種別を保つことを求める）・13（R4.1 により、名前が空のときも今と同じ答えにする）。
- **5 と 6 の追加の調べ**: `events_withheld` の答えの元の `Board`（`session/ghost_swap/board.rs`）は、台本の受理と順番を決める規則そのものを持つ。型を降ろすと R1.2（値を読み書きするだけ）に合わない。`UpdateDesk`・`InstallDesk` は non-send の資源で、背景のスレッドとのやり取りを持つ。

## 11. 設計の段へ持ち越す調べ【要調査】

- 束を据えずに World を組んでいるテストの数（5 の測り方）。
- `world.flush()` を足す所で、先に積まれている処理の有無。`frame_system` の途中で流すと、その処理の時点が早まる。
- `quit_app` と `despawn_app_windows` が使う補助の関数を、全部 areka-input へ移せるか。`use` の一覧だけを見て、関数ごとには追っていない。
- `detach_for_reap` と `CueSinkSources` に残る seriko の送り手の複製の数。
- `ReactorDesk` から土台の取っ手だけを切り離せるか。トレイの絵の部品は本体に残す必要がある。

## 12. 再検討: 全体の形から決め直す

10 章までは、口を 1 つずつ見て「今の形のまま消せるか」を判定した。この章は、背骨の全体の形を先に決め、口をその形に当てはめ直す。開発者の指示は 2 つである。効果があるものは全部行う。タスクの数は判断に使わない。

### 12.1 口が在る本当の理由

口は、次の 3 つのどれかが足りないために在る。

| 足りないもの | 起きていること | 例 |
|---|---|---|
| 下の層から名指せる状態の型 | 状態の型を上の層が持つので、下の層は読むたびに上の層へ聞く | `kanade`・`ghost_folder`・`seat_leaving` |
| 下の層から呼べる置き場 | 処理が使う物は全部下の層に在るのに、処理そのものが上の層に置いてある | `escape`（`quit_app` が使うのは placement・runtime・wintf の物だけ） |
| 起きた事を告げる語彙 | 下の層が、上の層の機能を名前で呼ぶしかない | `update_busy`・`install_busy`・`on_steady`・`cue_sinks` |

3 つ目が、拡張を重くしている。`BodySystems` は「更新」「インストール」という本体の機能の名前を、下の層の型のフィールドとして持つ。機能を 1 つ足すたびに、下の層の束・上の層の中身・何もしない束（`NO_BODY`）・テストの支えの 4 か所を直すことになる。

実装を待つ spec の設計は、すでにこの形で口を足す計画になっている。

| spec | 足す計画の口 |
|---|---|
| `balloon-delete` | `BodySystems::balloon_being_deleted` |
| `network-update-canon-order` | `BodySystems` の `on_update_reload_end`・`on_boot_talk_ended`・`update_refuses_switch`・`update_yield` |
| `surface-restore-event` | `SessionHooks::seat_hidden`・`BodySystems::leave_reachable` |
| `tasktray-balloon`・`tasktray-ghost-icon` | `cue_sinks` の長さを 2 → 3 → 4 |

束の形を残すかぎり、口は増え続ける。

### 12.2 数で見た今の形

- 本体（areka）の本番のソースは約 3 万行で、合成の根ではなく機能の層である（menu 5,557・install 4,752・mcp 3,461・update 2,583・reactor 1,631・settings 1,493 行ほか）。背骨は実質 5 段（本体の機能 → session → input → runtime）で、上向きの口は runtime → session 13・runtime → input 1（`menu_open`。session の束を通る）・input → session 1・input → 本体 4・session → 本体 16 である。
- 持ち主でないクレートに置いたテストは 44,487 行ある（`test_tree_lines`）。本体の `runtime_tests/` は 79 ファイルで、うち 33 ファイルが areka-session を名指す。最も多い名指しは `areka_session::hooks::install`（18 か所）である。runtime のテストが session の状態を要るので、テストが本体まで上がっている。状態の型が下に在れば、この理由は消える。
- 重複した依存（`redundant_deps` 79）は、絡まりの物差しにならない。`crate-tangle-owners` の決まり（型は持ち主から直接引く）に従うと、型を名指すクレートは必ず直接の依存を持つ。背骨の 4 クレートのどの行にも、使う本番のファイルが在る（areka → areka-session は 71 ファイル）。
- 何もしない束 `NO_BODY` を使うテストは 35 ファイル 83 か所ある。

### 12.3 置き換える 4 つの形

| 形 | 中身 | 下の層が知るもの |
|---|---|---|
| ① 状態を降ろす | 状態の型をインターフェースのクレートに置く。書くのは持ち主の層、読むのは誰でもよい。上の層の機能が「今は切り替えを断ってほしい」を伝える印も、この形で置く | 型だけ |
| ② 処理を下へ移す | 使う物が全部下に在る処理は、その層へ移して直接呼ぶ | 自分より下の関数 |
| ③ 知らせ | 下の層が「起きた事」を型で告げる。受け手は 0 個でも何個でもよく、告げたその場で順に動く。告げる側は受け手を知らない | 知らせの型だけ |
| ④ 登録の列 | 台本の受け口の列や、系の順の名前のように、上の層が自分を足す場所を下の層が公開する | 列の型だけ |

③ は呼び返しであることに変わりはない。変わるのは、下の層が上の層の機能の名前を持たなくなること、受け手を足すときに下の層を直さなくてよくなることである。ためて後で読む形（bevy の `Message`）は使わない。順と時点を保てないためである（2.3・3 章）。その場で届ける仕組みは、bevy のオブザーバーと、インターフェースのクレートが持つ型つきの受け手の列（前例は `GhostSeatForgetters`。今は 13 の登録が在る）の 2 つが候補で、設計で選ぶ。

### 12.4 口ごとの当てはめ（35 口の全部）

| 束 | 口 | 形 | 置き換えた後 |
|---|---|---|---|
| `SessionHooks` | `kanade`・`seriko_sink` | ① | 席ごとの送り手を降ろす |
| | `ghost_ref_name`・`ghost_folder` | ① | 席の今のゴーストの決め（`GhostSeatCurrent`）を降ろす |
| | `set_shell_dir`・`set_current_balloon`・`record_last_skin` | ①② | 実行系と記憶の書き手に下から届くようにし、runtime が自分で書く。`shell_memory::layer_root` と `record_last_shell`・`record_last_balloon` を下へ移す |
| | `ghost_switch_in_flight`・`seat_leaving` | ① | `SwitchInFlight`・`SeatClosing` を降ろす |
| | `reload_skin_applied` | ① | `ReloadInFlight` を降ろし、runtime が印を書く |
| | `skin_phase_ended` | ③ | 「席の差し替えの相が終わった」の知らせ。読み直しの窓口が受ける |
| | `scope_windows_changed` | ③ | 「席の窓が増減した」の知らせ。input・session・本体がそれぞれ受ける |
| | `events_withheld` | ① | 交代モードの盤（`Board`）を降ろす。配送のスレッドが書き換えるので、変わった時点は主スレッドから分からない。値を写して持つ形は取れない |
| | `menu_open` | ① | 入力の門の印（`hold.rs` のスレッドごとの変数）を降ろす |
| `BodySystems` | `menu_poll`・`after_input` | ④ | 系の順の名前を input が公開し、本体が自分の系を自分で登録する |
| | `after_char_pointer`・`after_balloon_pointer` | ③ | 「席の窓が増減した」の知らせを本体が受ける |
| | `after_runtime_wired` | ③ | 「実行系の結線が済んだ」の知らせ |
| | `bind_seat`・`forget_seat` | ③ | 「席を据えた」「席を忘れる」の知らせ。忘れるほうは今ある `GhostSeatForgetters` に合わせる |
| | `on_switch_end`・`on_steady` | ③ | 「切替が終わった」「定常に入った」の知らせ |
| | `overwrite_between` | ③① | 「降ろした後・起こす前」の知らせ。起こすのを待たせる印（今の `hold_between`）は状態として置く |
| | `update_busy`・`install_busy` | ① | 窓口が、忙しくなった時と空いた時に印を書く。断る理由の語（`install`・`update`）は印が持つ |
| | `cue_sinks` | ④ | 受け口を作る関数の列。機能が自分の受け口を足す |
| | `stop_reactor` | ② | WinUI3 の土台の取っ手を areka-reactor へ移し、session が直接呼ぶ |
| | `open_readme`・`open_settings` | ③ | 「説明書を開く」「設定の窓を開く」の知らせ。届いた順はそのまま保つ |
| `InputHooks` | `escape` | ② | 終了の統合操作（`quit_app`）を areka-runtime へ移し、input が直接呼ぶ |
| `TooltipPort` | `ready`・`show`・`hide`・`progress` | ② | ツールチップの中身と土台の取っ手を areka-reactor へ移し、input が直接呼ぶ |

形ごとの数は、① 14（うち ② を伴うもの 3）・② 6・③ 12（うち ① を伴うもの 1）・④ 3 である。名前の付いた口は 0 になる。

### 12.5 得るものと失うもの

得るもの:
- 下の層が上の層の機能の名前を持たなくなる。実装を待つ spec の新しい口（12.1 の表）は、①か③で足せる。
- `NO_BODY` と、据え忘れの記録 3 種と、束が無いときの分かれ道が、種類ごと無くなる。
- runtime と session のテストを、自分のクレートの中で組める（後続の `crate-tangle-tests-home` の前提）。
- `quit_app`・ツールチップ・土台の停止は、ふつうの関数の呼び出しになり、据え忘れがコンパイルで見つかる。

失うもの:
- ③ の受け手の登録し忘れは、コンパイルでは見つからない。今の束は、フィールドを 1 つ落とすとコンパイルが通らない（R3.1 が求める確かめは、③ には当てはまらない）。代わりに、各クレートが「登録の関数を呼ぶと受け手が在る」ことを自分のテストで確かめる。
- 依存の行は減らない。インターフェースのクレートへの行が 4 つ増え、areka-input と areka-session から areka-reactor への行が増える。areka-reactor は今 bevy_ecs に依存していないので、取っ手を World の資源として持たせるなら、その依存も増える。

### 12.6 設計で確かめること

10 章と 11 章に加えて、次を確かめる。

- **土台の取っ手の分け方。** `ReactorDesk`（`areka/src/reactor/desk.rs`）から、スレッドと橋渡しの取っ手だけを areka-reactor へ移せるか。通知領域の絵の部品は本体に残す。移せないなら、ツールチップと土台の停止は「名前の付いた口」としてインターフェースのクレートに残し、据え忘れがコンパイルで見つかる形にする。
- **忙しさの印がずれないこと。** `InstallDesk` の忙しさは 3 つの値（`busy`・待ちの列・上書きの預かり）から決まる。値を変える所を 1 つの関数に集め、そこで印を書く形にできるか。
- **盤を降ろしたときの残り。** `Board` は標準の型と areka-talk・dola・areka-placement の型だけを名指し、World に触らない。受理の規則のメソッドは型と一緒に動く。`GhostSwap` が持つ `TalkClock`（areka-runtime）の置き場も決める。
- **窓の受け手の順。** 今は、キャラ窓の受け手（input → 本体）、バルーン窓の受け手（input → 本体）の順で付ける。知らせにすると input の 2 つが先、本体の 2 つが後になる。窓ごとの順は変わらないが、テスト（`body_systems_tests.rs`）が全体の順を固定しているので、順に意味が在るかを確かめる。
- **`quit_app` の置き場。** `ExitOrigin` は記憶の書き込みの失敗などの値を持つ。型をインターフェースのクレートへ降ろしたとき、名指す型が輪を作らないか。

### 12.7 範囲の外に置く提案

本体は 3 万行の機能の層で、23 のクレートを直接名指す。機能（menu・install・update・mcp・settings）をクレートに分けると、機能ごとの依存が `Cargo.toml` に現れる。この spec で機能が session の内側ではなくインターフェースのクレートの型を読むようになると、分ける前提が整う。分けること自体はこの spec に入れず、別の spec の候補として開発者に諮る。

## 13. 再検討 2: 知らせをアクターの形にする

12 章の形 ③（知らせ）は、告げたその場で受け手を呼ぶ形だった。これは呼び返しのままで、流れは今と同じに層を上下する。たとえば session が kanade の知らせを処理している途中で本体の `install::desk::on_steady` を呼び、その中から次の切り替えが session へ頼まれることがある。開発者の指摘は、アクターの形を使えていないことである。

### 13.1 今ある形

- 並行モデルの決め: エンジンの境界はアクターの境界で、やり取りの契約はチャンネルのメッセージの型である。機構は areka-actor、経路は kanade、結線は ghost が持つ。
- 主スレッドの側にも、同じ形がすでに在る。台本の指令は、受け口（`BootCueSink`）が自分宛だけを選んでチャンネルへ送り、`Input` の系が取り出す（`runtime_boot.rs` の `readme_rx`・`change_rx`・`switch_rx`・`reload_rx` ほか）。本体のインストールと更新の窓口も、自分の受け口と受信端を持つ。
- kanade の知らせ（`KanadeNotice`）は、席が受信端を 1 本だけ持ち、session が取り出す（`ghost_quit.rs:49`）。本体の窓口は kanade の知らせを直接受け取れないので、session が口で本体を呼んでいる。
- 口は、この形から外れた所である。

### 13.2 形 ③ の改め

知らせは、型つきのメッセージとしてチャンネルへ送る。受け手は自分の受信端を持ち、自分の系で取り出す。告げる側は送ったら先へ進み、受け手の処理を待たない。

- 語彙（知らせの型と、受け口の型）はインターフェースのクレートに置く。受け口は台本の指令と同じに、自分宛だけを選ぶ。
- 受け手の系は、告げた系より後の、同じフレームの中に置く。フレームの外（OS の終了の窓の手続き）で告げた分は、その手続きが終わる前に取り出す決まりを設計で置く。
- 流れは入れ子にならない。受け手が次の操作を頼むときも、メッセージで頼む。

### 13.3 口ごとの当てはめ直し（形 ③ の 12 口と、関わる 4 口）

| 口 | 形 | 告げる側が結果を待つか | 当てはめ |
|---|---|---|---|
| `on_steady` | メッセージ | 待たない | 定常に入った知らせを、インストールと更新の窓口が自分の受信端で受ける |
| `on_switch_end` | メッセージ | 待たない | 切替が終わった知らせ |
| `skin_phase_ended` | メッセージ | 待たない（`switch.rs:100` は関数の最後） | 差し替えの相が終わった知らせを、読み直しの窓口が受ける |
| `bind_seat` | メッセージ | 待たない | 席を据えた知らせ |
| `forget_seat` | 自分で登録 | — | 本体が、今ある席の消し方の列（`GhostSeatForgetters`）へ自分の消し方を登録する。席を忘れた後に古い値が残らないよう、その場で消す形のままにする |
| `after_runtime_wired` | メッセージ | 待たない | 実行系の結線が済んだ知らせ。kanade の送り手など、本体が要る値は所有の値として載せる |
| `scope_windows_changed`・`after_char_pointer`・`after_balloon_pointer` | メッセージ | 待たない。ただし描く前に済む必要がある | 席の窓が増減した知らせ。input は受け手を付け、session は隠す印を合わせ、本体は自分の受け手を付ける。受け手の系は、毎フレームの相の後・描画の前に置く |
| `open_readme`・`open_settings` | 受け口 | 待たない | 今も台本の指令はチャンネルで届く。本体が自分の受け口を持ち、session を通さずに受ける |
| `cue_sinks` | 受け口の登録 | — | 機能が自分の受け口を列に足す |
| `overwrite_between` | 状態とメッセージ | 今は待つ（その場で「起こすのを待て」と答える） | インストールの窓口は、書庫を預かった時に「この宛先への切替は待たせる」印を置く。session は印を読んで待ち、降ろした知らせを送る。展開が済んだら、窓口が再開を頼む |
| `update_busy`・`install_busy` | 状態 | 待つ（その場で断る） | 12 章のとおり、印を読む |
| `stop_reactor` | 呼ぶ順を上で組む | 待つ（戻った後にプロセスが止められうる） | OS の終了の受け手は、本体も自分の窓に付けている（`areka/src/taskbar_button.rs:150`）。本体が「session の後始末 → 土台を止める」の順に呼べば、上向きの呼び出しは要らない |
| `escape` | 処理を下へ移す | 待つ | 12 章のとおり |
| `TooltipPort` の 4 口 | メッセージ | 今は `ready` と `show` の答えをその場で使う | 土台はすでに専用のスレッド（`actor:reactor`）で動く。input は出す・消すを送り、進み具合を自分の受信端で受ける。番号は送る側が振る |

### 13.4 変わること

- **フレームの中の順。** 今は告げたその場で受け手が動く。メッセージにすると、受け手は同じフレームの後ろの系で動く。フレームは変わらないが、記録の行の順と、受け手が見る World の状態（告げた後に進んだ分）が変わりうる。R4.2 の「今と同じ順」は、「今と同じフレーム」へ改める必要がある（brief の制約は同じフレームで届くこと）。
- **ツールチップの記録の時点。** 今は出す機会の時に「土台が起動中」「使えない」を記録する。メッセージにすると、答えが届いた時に記録する。
- **依存。** ツールチップをメッセージにすると、areka-input は areka-reactor に依存しなくて済む（12 章の案は依存を足していた）。土台の取っ手を本体から切り離す調べも要らなくなる。

### 13.5 設計で確かめること

- 受け手の系を置く場所。告げる系が `Update` の `frame_system` のとき、受け手は `frame_system` の後・描画の前に要る。
- 窓の隠す印を合わせるのが描画より前に済むこと（遅れると、隠れているゴーストの窓が 1 回見える）。
- OS の終了の窓の手続きの中で告げた知らせを、誰がいつ取り出すか。
- 知らせの配り方。kanade の知らせを kanade が受け手ごとに配るか、主スレッドの配る所を 1 つ置くか。

## 14. 設計の段の調べ（発見・統合・決め）

- 調べの種類: 全体（今ある系の作り替え）。使った手引きは `kiro-spec-design` の規則 5 本と `japanese-writing`。外部の資料は調べていない（外のクレートを足さず、bevy の新しい仕組みも使わないため）。
- 12 章・13 章と違う所は、この章が今の決めである。

### 14.1 コードで確かめた事実

| 事柄 | 事実 | 場所 |
|---|---|---|
| 刻みの段 | 13 本を `Input` → `Update` → … → `FrameFinalize` の順に回す。窓を作るのは `UISetup` | `wintf/src/ecs/world/mod.rs:635-659`・`schedule_labels.rs` |
| 刻みの外 | 窓の手続きから World を借りて呼ぶ関数は 4 種（`OnCloseRequest`・`OnSessionEnd`・`OnFilesDropped`・`OnKeyDown`） | `wintf/src/ecs/window/components.rs:139-194` |
| 口の数え方 | `Resource` の中の `Vec<fn>` も口に数える。自前のトレイトの箱は数えない | `doc/crate-survey.md` |
| OS の終了の受け手 | ゴーストの窓へは areka-session が、タスクバーの窓へは本体が差している | `areka-session/src/app_exit.rs:383`・`areka/src/taskbar_button.rs:150` |
| kanade の送り手 | 降ろす手順では `SessionRemains` が最後まで持つ。seriko の送り手は手順の ① で落ちる | `areka-session/src/ghost_session_handle.rs:245-268` |
| シェルの付け替え | `GhostRuntime::set_shell_dir` は実行系の中の欄を書き換え、sylphya の層を付け替える | `areka-ghost/src/runtime.rs:264-279` |
| 差し替えの後始末の順 | 層の付け替え → 読み直しかの判定 → 記憶の投函 → `OnShellChanged` | `areka-runtime/src/frame/switch.rs:796-812` |
| ツールチップ | 使えないとき、SHIORI へ `tooltip` を聞かない | `areka-input/src/tooltip_turn.rs:129-136` |
| 受け口の預かり | 本体の預かりは 1 件だけで、次の起動が上書きする | `areka/src/seat_cues.rs:33,44-58` |
| 本体の系の順 | `dispatch_pointer_events`・`ReactorPumped` の名前で決めている。登録の時点には頼らない | `areka/src/menu/mod.rs:382-404` |
| 隠す印の同期 | 「`UISetup` より前に呼ぶ」決まり | `areka-session/src/ghost_swap/windows.rs` の `sync_seat` |
| 忙しいかの式 | インストールは 3 つの値、更新は 2 つの値から決まる | `areka/src/install/desk.rs:199`・`areka/src/update/desk.rs:613` |
| 何もしない束 | 37 ファイル 89 か所（定義と `use` を含む）。上書きの多い口は `seriko_sink` 7・`kanade` 4・`update_busy` 4・`overwrite_between` 4 | 検索 |
| 据え忘れの記録 | `tooltip_port_missing` は文書コメントだけで、記録としては出ていない | `areka-input/src/tooltip_port.rs:4` |
| 出所に頼る所 | 実機の走りの道具が `areka_session::app_exit` を使う。`log_history_tests.rs:752,776` は型のモジュールの道から出所を求める | `real-run-kit/src/launch.rs:389` |
| 未完了の spec | 束か口を名指すのは 19 本 | 検索（design.md の表） |

### 14.2 統合（3 つの見方）

- **まとめられるもの**: 上へ伝える 12 口は、1 つの列挙型 `Notice` と 1 つの送り口の列にまとめた。窓の増減の 3 口は 1 つの知らせになる。刻みの外の取り出しは、OS の終了だけの特別な道にせず、取り出しの段を回す 1 つの関数にした。
- **作るか、今あるものを使うか**: 席の表（`GhostSeatMap`）・席の消し方の列・受け口（`BootCueSink`）・起こす送り口（`WakingSender`）は、今あるものを使う。bevy の `Message` とオブザーバーは使わない（ワークスペースに使用例が無く、開発者の決めはチャンネルの形である）。
- **削ったもの**: `TalkClock` は降ろさない（盤だけを資源に分けると、下の層は時計を読まない）。受け手ごとの受け口のトレイトは作らない（送り口の列で足りる）。系の順の名前は新しく作らない（今の名前で足りる）。

### 14.3 決め

#### 知らせは 1 つの型と、取り出しの段
- **選ばなかった案**: 知らせの型ごとの列（受け手の中で、種類の違う知らせの順が失われる）。受け手ごとに `Update` へ系を足すだけの形（刻みの外で取り出せない）。告げたその場で受け手を呼ぶ形（開発者の決めに反する）。
- **決め**: `NoticeDrain` の段に各層の受け手の系を置き、areka-runtime の `drain_notices` が `Update` の `frame_system` の後と、刻みの外の手続きの末尾で回す。
- **引き換え**: 刻みの外の手続きは、`drain_notices` を呼ぶ決まりを守る必要がある。忘れても、送り口が次の刻みを起こす。

#### 使えるか・忙しいか・待たせるかは印
- ツールチップの「使えるか」をメッセージで聞くと、SHIORI へ聞く前に答えが届かない。印なら、今と同じ時点で判定できる。
- 忙しさの印は、窓口の出入りを 1 つの関数（`with_desk`）に通して書く。書く所が 1 つなので、式と印が食い違わない。

#### 差し替えの後始末は同期のまま
- 層の付け替えと記憶の投函を知らせにすると、`OnShellChanged` の送信より後になる。SHIORI がイベントの処理の中で読む値が変わりうるので、下の層が直接書く形にした。そのために実行系を席の表へ出す（design.md の Open Questions 1）。

#### 受け口の元は起動の鍵で照らす
- 知らせにすると、席を据える処理が同じフレームの後ろへ動く。預かりが 1 件のままだと、2 つの席が同じフレームで起きたときに受け端を取り違える。

### 14.4 危うい所

- 送り手の落ちる時点（seriko のスレッドの終わり待ちが止まる）。道ごとのテストを design.md に置いた。
- OS のセッションの終了の受け手を差す所が、areka-session から本体へ動く。本体が差し忘れると、ゴーストの窓が受けたときに後始末が走らない。本体のテストで、ゴーストの窓とタスクバーの窓の両方に同じ関数が付くことを確かめる。
- 名前で決めていない系どうしの順は、登録の時点が動くと変わりうる。
