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

## 15. 設計の話し合いの決めと、その根拠

- 14 章と違う所は、この章が今の決めである。パスは `crates/` からの相対で、行番号はこのブランチの今のコード（`crates/` の下は main `56ceff094` と同じ）。
- 各項は、決め・コードの根拠・選ばなかった案の順に書く。

### 15.1 席のゴーストの値は 1 つの型で、置き場も 1 つ

- **決め**: 実行系・kanade の送り手・seriko の送り手・ゴーストの根を `SeatGhost` にまとめる。読み口は `SeatGhost` だけが持つ。areka-session のセッションは、席に据えていない間の全体 `GhostSession`（`SeatGhost` と残り）と、席に据えている間に `GhostSeats` に在る残り `SeatedSession` の 2 つの型に分ける。席の表へ入れる関数と取り出す関数は 1 つずつで、`GhostSeats::take`・`put` はモジュールの私有にする。要件 4.4 の例から「実行系の取っ手」を外した。
- **根拠**:
  - 今の読み口は `GhostSession` に在る（`areka-session/src/ghost_session_handle.rs:8-124,180`）。席から読む所の例は `ghost_seats.rs:152-168,228-241`・`areka/src/install/names.rs:69-74`。
  - `GhostSeats::take`・`put` は `pub` で（`ghost_seats.rs:33-40`）、本番の取り出しは 4 か所（`ghost_seats.rs:260,303`・`ghost_seats_shutdown.rs:79`・`ghost_switch_boot.rs:330`）、入れる所は 1 か所（`ghost_seats.rs:253`）。テストは areka-session と本体で 20 か所余りが直接呼ぶ（検索）。
  - 実行系は下の層が使う。シェルの層の付け替えを `OnShellChanged` より前に行う（`areka-ghost/src/runtime.rs:264-279`・`areka-runtime/src/frame/switch.rs:796-812`）。
  - 降ろす手順は、セッションを消費して実行系と kanade を `SessionRemains` へ渡す（`ghost_session_handle.rs:245-272`）。`SeatGhost::into_parts` で同じ行に合わせられる。
  - 読み口を呼ぶ所の数（本番 69・テストを含めて 216）は検証の時の数で、この章では数え直していない。
- **選ばなかった案**:
  - `GhostSession` に `Option<SeatGhost>` の欄を持たせ、席に居る間は `None` にする形。席に居るセッションの欄を読むと、黙って `None` が返る書き方が残る。型を 2 つに分けると、その書き方ができない。
  - 4 つの値を別々の席の表に置く形。落とす時点を 4 か所でそろえることになる。
  - 実行系を降ろさず、シェルの層の付け替えを知らせにする形。`OnShellChanged` より後になり、SHIORI が古い値を読みうる。

### 15.2 状態の型は型ごと降ろす

- **決め**: `SwitchInFlight`・`SeatClosing`・`ReloadInFlight`・`BootContext`・`GhostSeatCurrent` と、名指す型を、型ごと降ろす。要件に 4.11 を足した。
- **根拠**:
  - どの型も、スレッドの取っ手と窓の取っ手を持たない（`ghost_switch.rs:94-141`・`seat_closing.rs:67-74`・`reload.rs:102-131`・`boot_config.rs:173-186`）。
  - 受信端を持つ型が 2 つ在る。`SwitchCopy::Running(Receiver<PathBuf>)`（`switch_copy.rs:29`）と、`ReloadStage::AwaitingDestroy { gap: ReplyReceiver<TalkGap> }`（`reload.rs:113`）である。どちらも型の段の中身で、作る所と読む所は areka-session に在る。要件 4.4 は「席のゴーストの値」に限る文にし、4.11 に「型が自分の段の中に持つ答えの受信端は、型と一緒に動く」と書いた。
- **選ばなかった案**: 下の層が読む欄（有無・予約の鍵・済んだ印・根の並び）だけを別の値として降ろす形。1 つの事実が 2 か所に在ることになり（4.1）、消す時点を 2 か所でそろえることになる。

### 15.3 知らせにしないもの

- **決め**: 下の層と同じクレートへの呼び出しは直接呼ぶ。窓を隠す印は、窓を足した系がその場で付ける。置換語は、areka-session が結線の位置で載せる。
- **根拠（直接呼ぶ）**: 窓を作る閉包は areka-session に在り、areka-input の差し込みと `sync_seat` を呼んでいる（`ghost_session.rs:301-302,331-336`）。本体の関数は、areka-input の差し込みと違う型の部品を差す（`areka/src/menu/mod.rs:406-427`・`areka/src/file_drop.rs:32`・`areka/src/menu/shortcut.rs:110`・`areka-input/src/lib.rs:431-441`）。差す順を変えても、互いを置き換えない。
- **根拠（隠す印）**:
  - `sync_seat` は、盤と席の窓のほかに、areka-input の `MouseWiring::set_muted` と `user_break::fold_balloons` を使う（`areka-session/src/ghost_swap/windows.rs:3,44-60,85-89`）。areka-input は areka-runtime の上に在るので、関数の全部を areka-runtime へ移すことはできない。
  - そこで、盤を読んで窓へ `WindowHidden` を付け外しする部分だけを `areka-runtime/src/seat_hidden.rs` へ移す。「話すときに手前に出る」の相が読むのは、この印である（`areka-runtime/src/frame/raise_on_talk.rs:169`）。
  - スコープの窓を足す所は 3 つ（`areka-runtime/src/frame/scope_add.rs:215,434,528`）。足した窓は OS の窓になる前なので、`sync_seat` の「OS の窓になっている窓が在ればバルーンを畳む」の枝には入らない（`windows.rs:45-51`）。マウスの知らせを閉じることは席の単位で、席を隠した時に済んでいる（`ghost_swap/director.rs:188-190`・`ghost_swap/gate.rs:149`）。
- **根拠（置換語）**: `reseed` は、起こしたゴーストの sylphya へ 2 つの語を載せる（`areka/src/install/names.rs:54-66,77-95`）。今は結線と同じ同期の処理の中で呼ばれる（`areka-session/src/ghost_session_runtime.rs:43`・`areka/src/main.rs:475`）。知らせにすると、起動の台本の処理と前後しうる。値の型は `LastNameWords` として降ろし、areka-session が同じ位置で載せる。記録 `install_names_reseeded` の出所は、今のモジュールの道 `areka::install::names` を `target:` で保つ。
- **知らせの中身**: 本体の `wire_body_after_runtime` が実行系から使うのは、kanade の送り手と、置換語のための記憶の書き手・SHIORI のフォルダである（`areka/src/main.rs:459-476`）。置換語を外すと、`RuntimeWired` が運ぶのは起動の鍵と kanade の送り手だけになる。
- **選ばなかった案**:
  - `sync_seat` の全部を areka-runtime へ移す形。上の理由で組めない。
  - 隠す印の同期を知らせだけにする形。同じ `frame_system` の後ろの相が、印の無い窓を読む。
  - 置換語を `RuntimeWired` の受け手が載せる形。切替で起こしたとき、取り出しまで遅れる。

### 15.4 取り出しの位置と守り

- **決め**: 取り出しを回す系を、`Input` の頭・`Update` の `frame_system` の前・`frame_system` の後の 3 か所に置く。刻みの頭で、前の刻みより前に送った知らせが残っていたら誤りとして記録する。刻みが走っている間と、取り出しの最中の `drain_layer_notices` は何もしない。回し直しは 8 回まで。OS のセッションの終了では、終わる相の直後と、土台を止める前に取り出す。
- **根拠（位置）**:
  - 段の最初は `Input` で、その最初の系は `drain_task_pool_commands` である（`wintf/src/ecs/world/mod.rs:197-208,635`）。窓を作る閉包はこの系の中で走る。
  - `ghost_quit_system` は `frame_system` の前に在る（`areka-session/src/ghost_quit.rs:115-119`）。`frame_system` の前に取り出すと、`Input` と終わる相で送った知らせを、今の同期の呼び出しと同じに、毎フレームの相より前に処理できる。
- **根拠（刻みが走っているかの決め方）**:
  - wintf は刻みの頭で `FrameCount` を進める（`wintf/src/ecs/world/mod.rs:597-599`）。段を回すのはその後である（`:635-659`）。`FrameFinalize` の系が「終えた刻みの番号」を控えれば、番号の違いで「走っている」を決められる。wintf は変えない。
  - `Input` の系には、順を名前で決めていないもの（`areka/src/menu/mod.rs:387-389` の `poll_reset_raise`・`areka/src/install/mod.rs:154-157`）と、`dispatch_pointer_events` の前とだけ決めたもの（`areka-input/src/user_break.rs:243-246`）が在る。`Input` の頭に置いた系が旗を立てる形だと、先に走った系からは「走っていない」に見える。
- **根拠（残りの見分け方）**: 送った時の `FrameCount` を控えると、「この刻みが始まる前に送って、取り出されていない知らせ」だけを誤りにできる。刻みの頭で数だけを比べる形は、頭の系より先に走った `Input` の系の知らせを残りと数える。知らせが 1 刻み残ったかを後から調べる形は、`frame_system` の前の取り出しが先に処理してしまうので、見つけられない。
- **根拠（刻みの中から呼ばれる関数）**: `on_taskbar_close` は窓の手続き（`areka/src/taskbar_button.rs:149`）と、`Input` の系（`areka/src/reactor/icon_actions.rs:69`・登録は `areka/src/menu/mod.rs:396-399`）の両方から呼ばれる。
- **根拠（OS のセッションの終了）**: 今は `run_ghost_quit_phase` の中で、本体の窓口が定常到達と切替の終わりを受ける（`areka-session/src/session_end.rs:120`）。その後に `quit_app`（`:121`）・全部の席の取り出し（`:124`）・背景の仕事の待ち（`:176`）・土台の停止（`:177`）が続く。
- **刻みの外で World を借りて呼ばれる関数**: wintf の窓の手続きが呼ぶ型は 5 つ（`wintf/src/ecs/window_proc/lifecycle.rs:100,154`・`drop_files.rs:146`・`keyboard.rs:121`・`iconic_thumbnail.rs:40`）。差す所は `areka-session/src/app_exit.rs:382-383`・`areka/src/taskbar_button.rs:149-151`・`areka/src/file_drop.rs:32`・`areka/src/menu/shortcut.rs:110`。`OnDrag*` は `Input` の `dispatch_drag_events` が呼ぶ（`wintf/src/ecs/world/mod.rs:211-215`）。`OnTooltip` を呼ぶ所（`wintf/src/ecs/tooltip/system.rs:257-259`）が刻みの中だけかは、確かめていない。
- **選ばなかった案**:
  - 取り出しを `frame_system` の後の 1 か所だけにする形。`Input` で送った知らせの受け手が書く状態を、毎フレームの相が古いまま読む。
  - wintf に、刻みの始まりと終わりを告げる仕組みを足す形。wintf の中の構成は、この spec の範囲の外である。`FrameCount` で足りる。
  - 取り出しを忘れた道を、送り口が次の刻みを起こすことで救うだけの形。1 刻みの遅れが、記録なしで残る。

### 15.5 台本の指令の受け口は、元になる受け口の複製（採用）

- **決め**: 機能は、元になる受け口を `ScriptCueSinks` へ 1 つ登録する。areka-session は起こすたびに `clone_box` で複製し、`bind_boot` で起動の鍵を渡して、自分の受け口の後ろに並べる。機能の受け端は全部の席に 1 つで、要求は鍵を運ぶ。機能は `SeatBound` から鍵と席の対応を作る。説明書と設定の窓の綴りも、本体の受け口が同じ形で受ける。
- **組めるかの確かめ**:
  - 配送はトークごとに `clone_box` で複製する（`areka-ghost/src/sink.rs` の `BootCueSink` の説明）。インストールと更新の受け口は `Clone` を持たず、`clone_box` を自分で書いている（`areka/src/install/install_cue.rs`・`areka/src/update/update_cue.rs` の `impl BootCueSink`）。鍵を欄に持ち、`clone_box` で写せる。
  - 複製が「どの起動のものか」を知る道は、今のメソッドには無い。`begin_talk`・`begin_flow` が受ける `TalkMeta`・`ScriptOrigin` は、実行するゴーストの名前と置き場までである（`areka-talk/src/meta.rs:13-23,43-50`）。`bind_release_line` が運ぶのは、区切りを解く送り口である。
  - そこで、`BootCueSink` に既定のあるメソッド `bind_boot` を 1 つ足す。呼ぶのは areka-session で、配送は変えない。1 回だけ渡した値を複製へ写す形は、`bind_release_line` と同じである。
  - 鍵の型 `BootKey` は areka-ghost に置く。`areka-interface` は areka-ghost に依存するので、`areka-interface` に置くと `BootCueSink` から名指せない。
  - 受け口の並びは `runtime_sinks` が決める（`areka-session/src/runtime_boot.rs:69-121`）。インストールと更新は 9・10 番目から後ろへ、説明書と設定の窓の綴りは 6 番目の受け口から後ろの受け口へ動く。重なりから後ろは、名前と第 1 引数で自分宛だけを拾う（`runtime_boot.rs:66-67`）。
- **届く順**:
  - 今は、席の順に、席の中は届いた順で取り出す（`areka/src/seat_cues.rs:99-117`。席の表は席の番号の順に並ぶ `BTreeMap` である。`areka-placement/src/seat.rs:131,156-158`）。
  - 受け端が 1 つだと届いた順になる。1 回に取り出した分を席の順に安定に並べ替えると、窓口へ渡る順は今と同じになる（`areka/src/install/desk.rs:144-148`・`areka/src/update/desk.rs:126`）。
- **席が決まる前の要求**:
  - 今は、受け端を席を据えるまで預かるので、要求は受け端の中で待つ（`seat_cues.rs:33,44-58,60-83`）。
  - 置き換えた後は、鍵がどの席にも当たらない要求を、届いた順のまま待たせる。取り出しの関数が、先に自分の知らせの受信端で `SeatBound` を読む。取り出しの段を待たないので、今より遅れない。
  - 起動は「起こす → 結線 → 席を据える」を 1 つの同期の処理で終える（`ghost_seats.rs:173-202,243-254`・`ghost_session_runtime.rs:215-243`）。areka-session と areka-input の 1 件だけの預かり（`readme.rs:78-108`・`areka-input/src/seat_route.rs:74`・`switch_seat.rs:44`・`ghost_swap/gate.rs:140`）が、すでにこの順に頼っている。当てた鍵より新しい鍵の要求は、起こしている最中の起動のものと決められる。
  - 実行系だけを組み直す道も、結線の移しを呼ぶ（`ghost_session_runtime.rs:236`）。この位置でも `SeatBound` を送る。
- **捨てる要求**: 据え直しで残った要求は、今と同じ警告を残して捨てる（`seat_cues.rs:66-81`）。メニューの選ぶ画面は、席の送り口を背景のスレッドへ持ち出す（`areka/src/install/desk.rs:267-269`）。送り口が席の値の生き死にを見るので、据え直した後の送信は今と同じに失敗する（`desk.rs:357-371` の `install_pick_send_failed`）。
- **説明書と設定の窓**: 今の受け口は、説明書・設定の窓・外を開く綴りを 1 つの線で送る（`areka-session/src/readme/readme_cue.rs`・`readme.rs:22-40`）。説明書と設定の窓を本体の受け口へ分けると、同じ刻みに届いた外を開く綴りとの処理の順が変わりうる。どちらも開く処理を別のスレッドか窓へ渡すだけで、SHIORI へは何も返さない。
- **SHIORI から見た動き**: 受け口は台本の再生を止めず、返事も返さない。並びと受け端の数を変えても、SHIORI へ送るイベントの順と中身は変わらない。
- **選ばなかった案**:
  - 起動 1 回ぶんの受け口を作る元（工場）のトレイトを `areka-interface` に置く形。受け端を鍵つきで預かって席へ移す仕組みが残り、areka-session が上の層のトレイトの箱を起こすたびに呼ぶ。
  - トークの付帯情報の、実行するゴーストの置き場で席を引く形。同じフォルダのゴーストを起こし直した前後を見分けられない。
  - `bind_boot` の引数を `u64` にして、鍵の型を `areka-interface` に置く形。受け口と知らせで、同じ値に 2 つの型を使うことになる。

### 15.6 起こすのを待たせる条件（振る舞いの直し）

- **決め**: 切り替える席の切替先のフォルダと、印のフォルダ・印の席で決める。要件に 5.13 を足し、5.1 の例外にした。
- **根拠**: 今の `run_between` は、頼んだ席（`requested_seat`。`areka/src/install/overwrite.rs:328-337`）の予約の切替先を読み（`:156-159`）、預かった宛先と同じなら「降ろした」を返して待たせる（`:175-204`）。呼ばれるのは、どの席の切替でも、降ろして窓を閉じた直後である（`areka-session/src/ghost_switch_boot.rs:91-95`）。頼んだ席でない席が先にここへ着くと、その席が待たされ、頼んだ席のゴーストが動いたまま展開が始まる。
- **選ばなかった案**: 今の条件のまま写す形。知らせにすると「どの席の切替か」を印の側で持てるので、誤りを残す理由が無い。

### 15.7 小さい決め

- **知らせの型の名前**: `LayerNotice`。`areka_reactor::Notice`（`areka-reactor/src/api.rs:269`。本体は `areka/src/reactor/icon_actions.rs:8` で引く）と、flele の `Notice`（`flele/src/types.rs:216`）が在る。
- **テストだけの差し替え口**:
  - `ScopeMonitorReadSeam`（`areka-session/src/ghost_session_scope_monitor.rs:28`）と `ScopeRectReadSeam`（`ghost_session_scope_rect.rs:100`）は、本番では据えない（読む所は `ghost_session_scope_monitor.rs:37-40`・`ghost_session_scope_rect.rs:116-119`）。
  - 据えるのは、areka-session のテスト（`ghost_session_scope_monitor_tests.rs:504-505`・`ghost_session_scope_rect_tests.rs:479,540`）と、本体のテスト（`areka/src/mcp/get_property_tests.rs:254,433`・`areka/src/session_tests/ghost_session_scope_rect_boot_tests.rs:37,169`）である。本体はテストの依存で areka-session の `test-support` を付けている（`areka-session/Cargo.toml:13-16`）。
  - `crate-survey` は `any(test, feature = "test-support")` の付いた部分をテストに数える（`doc/crate-survey.md:65-67`）。今の測りでは、背骨の 4 クレートの束は、消す 4 つとこの 2 つだけである（`crate-survey measure` の `hook_bundles`）。
  - 選ばなかった案: areka-session の行を束ごとの行にして、消す束だけを 0 で見張る形。差し替え口が増えても門が気付かない。
- **本体の系の位置**:
  - 本体の登録は、areka-session の登録の途中の 2 か所で呼ばれる（`areka-session/src/ghost_session.rs:78-85`）。
  - 1 つ目の位置の 5 つの系のうち 3 つ（`poll_menu_outcome`・`icon_actions::run`・`thumbnail::follow`）は `.after(ReactorPumped)` である（`areka/src/menu/mod.rs:390-403`）。汲む系は 2 つ目の位置で登録される（`areka/src/main.rs:430-438`・`areka/src/reactor/desk.rs:62-65`）。
  - そのため、1 つ目の位置の組を「バルーンの離脱の前」と決め、5 つを全部入れると、汲む系との間で輪になる。組へ入れるのは、汲む系に頼らない 2 つ（`poll_menu_query`・`poll_reset_raise`）にした。残りの 3 つは 2 つ目の組へ入れる。
  - 2 つ目の位置で登録する関数が足す系は、`Input` のものと、`frame_system` の後と名前で決めた 1 つだけである（`areka/src/install/mod.rs:153-157`・`update/mod.rs:259`・`mcp/mod.rs:63`・`reactor/desk.rs:62-65`・`reactor/tooltip.rs:61`・`menu/readme_window.rs:278`・`settings/mod.rs:415-416`）。`FrameFinalize` へ足す系との前後は、段が違うので関わらない。
  - 名前で決めていない系が登録した順で走ることは、コードを読んだだけで、走らせて測っていない（design.md の Risks 8）。

### 15.8 決めの外で見つけたこと

- `GhostBootInputsSource`（`areka-session/src/ghost_session.rs:446`）は、`insert_non_send` で入れる、クロージャの箱を持つ構造体である。本体が据え（`areka/src/main.rs:524-534`）、areka-session が切替と組み直しで呼ぶ（`ghost_session_runtime.rs:208`）。`Resource` でないので口の定義に入らず、`crate-survey` も数えない。要件 6.1 の「上の層の関数を、関数ポインタでも、トレイトの箱でも呼ばない」には、文の上で当たる。本番のクロージャは、areka-session の `GhostBootInputs::production` を、値（helper の場所・記憶の置き場・モジュールの指定）で閉じただけである。扱いは決まっていない（design.md の Risks 9）。

## 16. 実装の記録

パスは `crates/` からの相対で、`src/` を省いて書く（`areka-runtime/frame/switch.rs` は `crates/areka-runtime/src/frame/switch.rs`）。

### 16.1 着手の前の測り（タスク 1.1）

- 測った日: 2026-12-29。測った版: `5420cc648`。`crates/` の中身は、`origin/main` の `3029473a1` とも、設計が使った `56ceff094` とも同じである（`crates` の tree がどれも `8a039913d`）。設計の行番号はそのまま使える。
- 測り方: `cargo run -p crate-survey -- measure --out target/crate-survey/before.json`。このファイルはリポジトリに入れない。消えたときは、上の版で測り直せば同じものになる。
- `crate-survey gate` は、着手の前の 5 行で超過 0。

**全体の数**

| 数 | 前の値 |
|---|---|
| `crates` | 45 |
| `dep_levels`（依存の段） | 9 |
| `internal_deps` | 132 |
| `redundant_deps` | 79 |
| `reexports_prod` / `reexports_test` | 21 / 7 |
| `reexported_items` | 29 |
| `non_owner_route_items` | 16 |
| `undecided_uses` | 29 |
| `hook_bundles` / `hooks` | 10 / 41 |
| `test_trees` / `test_tree_lines` | 4 / 44,487 |
| `src_root_files_prod` / `src_root_files_test` | 712 / 1,446 |

**口の束（10 束・41 口）**

| 束 | クレート | 口の数 | この spec での扱い |
|---|---|---|---|
| `SessionHooks` | areka-runtime | 14 | 対象 |
| `BodySystems` | areka-session | 16 | 対象 |
| `InputHooks` | areka-input | 1 | 対象 |
| `TooltipPort` | areka-input | 4 | 対象 |
| `ScopeMonitorReadSeam` | areka-session | 1 | テストだけの差し替え口（2.12） |
| `ScopeRectReadSeam` | areka-session | 1 | テストだけの差し替え口（2.12） |
| `GhostSeatForgetters` | areka-placement | 1 | 対象でない（背骨の外・形を変えない） |
| `CursorQuery`・`OutputProbe`・`BandCeiling` | wintf | 1 ずつ | 対象でない（背骨の外） |

**背骨の 4 クレート**

| クレート | 段 | 通常の内部依存 | うち重複 | テストの内部依存 | 任意の内部依存 | 再公開（本番 / テスト） | 口 |
|---|---|---|---|---|---|---|---|
| areka | 8 | 23 | 18 | 13 | 0 | 0 / 0 | 0 |
| areka-session | 7 | 14 | 13 | 11 | 2 | 7 / 1 | 18 |
| areka-input | 6 | 12 | 11 | 8 | 0 | 1 / 0 | 5 |
| areka-runtime | 5 | 15 | 11 | 10 | 3 | 3 / 6 | 14 |

4 クレートの通常の内部依存は合わせて 64、うち重複は 53。

### 16.2 置き換えの表（タスク 1.1）

対象の口は 35（`SessionHooks` 14・`BodySystems` 16・`TooltipPort` 4・`InputHooks` 1）で、数も名前も設計の表と同じである。どの形にも当てはまらない口は 0。形の番号は要件の番号である。

| 束 | 口 | 本番で呼ぶ所 | 形 | 置き換えた後 | 移し先 |
|---|---|---|---|---|---|
| `SessionHooks` | `kanade` | `areka-runtime/balloon_visibility_phase.rs:896`・`areka-runtime/frame/`: `default_pos_query.rs:161`・`move_complete.rs:73`・`scale_notice.rs:97`・`status_report.rs:321`・`switch.rs:354,922` | 2.2 状態 | `seat_kanade` | areka-interface `seat_ghost` |
| | `seriko_sink` | `areka-input/char_watch.rs:224`・`areka-runtime/frame/`: `attach.rs:363`・`scope_add.rs:468,624`・`status_report.rs:208`・`switch.rs:471,714`・`areka-runtime/shell_carry.rs:288,353,381`・`areka-runtime/shell_carry_dress.rs:77` | 2.2 状態 | `seat_seriko` | areka-interface `seat_ghost` |
| | `ghost_ref_name` | `areka-runtime/frame/switch.rs:810` | 2.2 状態 | `seat_ref_name` | areka-interface `seat_ghost` |
| | `ghost_folder` | `areka-runtime/frame/window_state.rs:222` | 2.2 状態 | `GhostSeatCurrent` を読む | areka-interface `seat_current` |
| | `set_shell_dir` | `areka-runtime/frame/switch.rs:796` | 2.2 状態 | `SeatGhost::set_shell_dir`。`layer_root` は下へ移す | areka-interface `seat_ghost`・areka-runtime `shell_memory` |
| | `set_current_balloon` | `areka-runtime/frame/switch.rs:874` | 2.2 状態 | `GhostSeatCurrent` と `SeatGhost` を書く | areka-interface `seat_current`・areka-runtime `frame/switch.rs` |
| | `record_last_skin` | `areka-runtime/frame/switch.rs:902` | 2.2 状態 | `SeatGhost::memory_publisher` を使い、下の層が投函する | areka-runtime `last_skin` |
| | `ghost_switch_in_flight` | `areka-input/tooltip_turn.rs:109`・`areka-runtime/frame/switch.rs:395` | 2.2 状態 | `SwitchInFlight` の有無を読む | areka-interface `switch_in_flight` |
| | `reload_skin_applied` | `areka-runtime/frame/switch.rs:806,870` | 2.2 状態 | `ReloadInFlight` を読み、済んだ印を書く | areka-interface `reload_in_flight` |
| | `events_withheld` | `areka-runtime/frame/move_complete.rs:46`・`areka-runtime/frame/scale_notice.rs:83` | 2.2 状態 | `withholds_events` | areka-interface `swap_board` |
| | `seat_leaving` | `areka-input/tooltip_turn.rs:109` | 2.2 状態 | `SeatClosing` を読む | areka-interface `seat_closing` |
| | `skin_phase_ended` | `areka-runtime/frame/switch.rs:100` | 2.4 知らせ | `LayerNotice::SkinPhaseEnded` | areka-interface `layer_notice` |
| | `scope_windows_changed` | `areka-runtime/frame/scope_add.rs:215,434,528` | 2.4 知らせ＋2.6 移動 | `LayerNotice::SeatWindowsChanged`。隠す印は `sync_seat_windows` をその場で呼ぶ | areka-interface `layer_notice`・areka-runtime `seat_hidden` |
| | `menu_open` | `areka-runtime/frame/raise_on_talk.rs:208` | 2.6 移動 | 入力の門を直接読む | areka-runtime `hold` |
| `BodySystems` | `menu_poll` | `areka-session/ghost_session.rs:79` | 2.5 自分で登録 | `InputSlot` の 2 つの組へ系を入れる | areka-input `input_slot`（登録は本体） |
| | `after_input` | `areka-session/ghost_session.rs:85` | 2.5 自分で登録 | `InputSlot::AfterInput` へ系を入れる | areka-input `input_slot`（登録は本体） |
| | `after_char_pointer` | `areka-session/ghost_session.rs:333` | 2.4 知らせ | `LayerNotice::SeatWindowsChanged` | areka-interface `layer_notice` |
| | `after_balloon_pointer` | `areka-session/ghost_session.rs:335` | 2.4 知らせ | `LayerNotice::SeatWindowsChanged` | areka-interface `layer_notice` |
| | `after_runtime_wired` | `areka-session/ghost_session_runtime.rs:43` | 2.4 知らせ＋2.2 状態 | `LayerNotice::RuntimeWired`。置換語は `LastNameWords` を areka-session がその場で載せる | areka-interface `layer_notice`・`last_name_words` |
| | `bind_seat` | `areka-session/body_systems.rs:62` | 2.4 知らせ | `LayerNotice::SeatBound` | areka-interface `layer_notice` |
| | `forget_seat` | `areka-session/body_systems.rs:69` | 2.5 自分で登録 | `GhostSeatForgetters` へ登録する | areka-placement（今ある列・登録は本体） |
| | `on_switch_end` | `areka-session/ghost_switch_notice.rs:159,190` | 2.4 知らせ | `LayerNotice::SwitchEnded` | areka-interface `layer_notice` |
| | `on_steady` | `areka-session/ghost_switch_notice.rs:173` | 2.4 知らせ | `LayerNotice::SeatSteady` | areka-interface `layer_notice` |
| | `overwrite_between` | `areka-session/ghost_switch_boot.rs:95` | 2.3 印＋2.4 知らせ | `BootHold` と `LayerNotice::SwitchBootHeld` | areka-interface `marks`・`layer_notice` |
| | `update_busy` | `areka-session/ghost_swap/director.rs:139`・`areka-session/ghost_switch_entry.rs:148`・`areka-session/reload.rs:339`・`areka-session/shell_balloon_switch.rs:186` | 2.3 印 | `BusyMarks` の `update` | areka-interface `marks` |
| | `install_busy` | `areka-session/ghost_swap/director.rs:138`・`areka-session/reload.rs:342`・`areka-session/shell_balloon_switch.rs:197` | 2.3 印 | `BusyMarks` の `install` | areka-interface `marks` |
| | `cue_sinks` | `areka-session/runtime_boot.rs:89` | 2.5 自分で登録 | `ScriptCueSinks` へ元になる受け口を登録する | areka-interface `cue_sinks`（登録は本体） |
| | `stop_reactor` | `areka-session/session_end.rs:177` | 2.7 順を上で組む | 本体の受け手が、後始末の後に土台を止める | areka `session_end_body` |
| | `open_readme` | `areka-session/readme.rs:327` | 2.5 自分で登録 | 本体の受け口が綴りを直接受ける | areka `window_open_cue` |
| | `open_settings` | `areka-session/readme.rs:338` | 2.5 自分で登録 | 本体の受け口が綴りを直接受ける | areka `window_open_cue` |
| `InputHooks` | `escape` | `areka-input/lib.rs:597`（`areka-input/hooks.rs:14` を通る） | 2.6 移動 | `quit_app` を直接呼ぶ | areka-runtime `app_exit` |
| `TooltipPort` | `ready` | `areka-input/tooltip_turn.rs:132` | 2.3 印 | `TooltipAvailability` | areka-interface `tooltip` |
| | `show` | `areka-input/tooltip_turn.rs:328` | 2.4 知らせ | `TooltipOrder::Show` | areka-interface `tooltip` |
| | `hide` | `areka-input/tooltip_turn.rs:382` | 2.4 知らせ | `TooltipOrder::Hide` | areka-interface `tooltip` |
| | `progress` | `areka-input/tooltip_turn.rs:239,272` | 2.4 知らせ | `TooltipReport` | areka-interface `tooltip` |

主な形ごとの数は、2.2 が 11・2.3 が 4・2.4 が 11・2.5 が 6・2.6 が 2・2.7 が 1（合わせて 35）。「＋」の付いた口は、先に書いた形で 1 回だけ数えた。

### 16.3 4 つの束のほかに見つけた、上の層の関数を呼ぶ所（タスク 1.1）

`crate-survey` の束のほかに、数えない形（`Resource` の中の別の構造体が持つ関数・`insert_non_send` の構造体・関数の引数）を、背骨の本番のソースの `fn(`・`dyn Fn`・`insert_non_send`・`insert_resource`・`Box<dyn …>` の検索で調べた。上の層の関数を呼ぶものは 3 つ在る。**あとの 2 つは、要件・設計・タスクのどこにも書いていない。**

| 所 | 今の形 | 据える上の層 | 口の定義に入るか | 当てはまる形 |
|---|---|---|---|---|
| `GhostBootInputsSource`（`areka-session/ghost_session.rs:446`） | `insert_non_send` のクロージャの箱 | 本体 | 入らない | 2.12。設計に在る |
| 終了の門の片付け `GateEntry::on_close`（`areka-session/exit_wait.rs:89`。列は `ExitGates`・`:94`） | `Resource` の中の `Vec` の、別の構造体が持つ `fn(&mut World)` | 本体のインストール（`areka/install/mod.rs:158`）・更新（`areka/update/mod.rs:260`）・OS の通知（`areka/os_notification/mod.rs:113`）。`areka/install/mod.rs:159` の片付けは空 | `crate-survey` は数えない（「`Resource` の中の別の構造体が持つ関数」）。2.9 の「関数の列」と 6.1 には、文の上で当たる | 2.4（下の案） |
| `wire_runtime` の引数 `BootRuntimeFn`（`areka-runtime/lib.rs:247,504`） | 関数ポインタの引数 | areka-session（`ghost_session.rs:690` が `runtime_boot::boot_runtime` を渡す） | 入らない（World に据えない）。6.1 には、文の上で当たる | 2.7（下の案） |

- **終了の門**: 片付けを呼ぶのは `begin_close`（`exit_wait.rs:124`）で、areka-session の `session_end.rs:107` と本体の `main.rs:314` が呼ぶ。areka-session が登録する 3 つ（`reload.rs:148`・`shell_balloon_switch.rs:70`・`ghost_call_progress.rs:40`）は同じ層なので、対象でない。
  - 案（推す）: `ExitGates` は門だけの列にして `on_close` を消す。「終了が始まった」の知らせを `LayerNotice` に 1 つ足し、本体の 3 つの機能が受けて、今の片付けを行う。`begin_close` の 2 つの呼び手は、直後に `drain_layer_notices` を呼ぶ。areka-session の 3 つの片付けは、`begin_close` が直接呼ぶ。確かめる点は 2 つで、片付けの順が登録の順から「areka-session → 本体」に変わることと、`main.rs:314` の時点で刻みが走っていない扱いになること（走っている扱いだと、取り出しは何もせずに戻る）である。
  - 別の案: 上の層が自分で登録する列として残す。登録が 0 件でも `begin_close` は正しく動くので 2.9 の条件に合うが、2.9 と 6.1 の除くものの一覧に足す、要件の直しが要る。
- **`wire_runtime` の引数**: 案は、`wire_runtime` を「実行系を起こす前」と「起こした後」の 2 つに分け、areka-session がその間で自分の `boot_runtime` を呼ぶ形である。別の案は、呼び手が渡した関数をその呼び出しの中で呼ぶだけの引数を、6.1 の決まりから除くと要件に書くこと。
- どちらも、決まれば設計とタスクへの足しが要る。終了の門を知らせにするなら、知らせの型を作るタスク 3.2（`LayerNotice` は 7 変種）より前に決める必要がある。
- 上の層の関数を呼ばないので外したもの: `MouseWiring` の `now_ms`・`hover_ms`・`buttons_held`（areka-input が自分で据える）、`ScopeBuilder`（areka-runtime）、`PrepareGhost` と `pick`（本体が渡すのは areka-session の `writable_ghost` と `pick_index`）、`TalkClock`・`ResolveRoots`・`PreparedWindows::spawn`（同じ層が作る）。wintf の受け手（`OnCloseRequest` ほか）は範囲の外である。型の引数で受けるクロージャは、関数ポインタでもトレイトの箱でもないので数えていない。

### 16.4 未完了の spec の一覧（タスク 1.1）

`.kiro/specs/` の直下（`completed/` とこの spec を除く）の全部の `.md` を、4 つの束の名前・`BODY_SYSTEMS`・`NO_BODY`・`session_hooks`・`body_systems`・`tooltip_port` と、口の名前 30 で検索した（語の単位の一致）。`kanade`・`escape`・`ready`・`show`・`hide`・`progress` は普通の語と区別できないので、口の名前では引かず、束の名前で拾った。名指すのは 18 本、束のファイル `hooks.rs` だけを名指すのが 1 本（`master-folder-resolve`）で、合わせて **19 本**。設計の表と同じ顔ぶれである。

どの spec も `tasks.md` は名前を書いていない。名前なしで「口を足す」と書くタスクが在るので、表の右の欄に行を挙げた。段 8 では、ここも直す。

| spec | 段 | 名指す文書（当たった行の数） | 名前なしで口に触れるタスク |
|---|---|---|---|
| `balloon-delete` | タスク承認済み | brief 3・design 15・research 14・design-validation 3 | `tasks.md:93` |
| `balloon-link-hover` | brief だけ | brief 4 | — |
| `check-script-arg-checks` | タスク承認済み | research 1 | 無い |
| `crate-tangle-src-folders` | タスク承認済み | research 1 | 無い |
| `currentghost-property-others` | タスク承認済み | design 4・research 1・design-validation 1 | 無い |
| `double-boot-guard` | タスク承認済み | design 1・design-validation 2 | 無い |
| `dressup-change-events` | タスク承認済み | design 3・research 5 | 無い |
| `dressup-state-save` | タスク承認済み | design 6・research 3 | `tasks.md:108` |
| `file-watch-directives` | タスク承認済み | research 1 | `tasks.md:156`（受け口の数） |
| `makoto-dll-host` | タスク承認済み | research 1 | 無い（`tasks.md:76` の「翻訳の口の束」は別の物） |
| `master-folder-resolve` | タスク承認済み | design・design-validation・research の `hooks.rs`（`layer_root` の呼び出し） | 無い |
| `network-update-canon-order` | タスク承認済み | brief 1・design 24・research 16・design-validation 7 | `tasks.md:64-70,96,301` |
| `overlap-offscreen-events` | タスク承認済み | design 6・research 4 | 無い |
| `property-catalog-lists` | タスク承認済み | design 1・research 1 | 無い |
| `shell-companion-balloon` | タスク承認済み | brief 1・design 9・research 5 | 無い |
| `surface-restore-event` | タスク承認済み | design 12・research 4 | `tasks.md:77,231` |
| `tasktray-balloon` | タスク承認済み | design 3・research 1 | `tasks.md:97,100` |
| `tasktray-ghost-icon` | タスク承認済み | brief 2・design 5・research 4・design-validation 1 | `tasks.md:5,80` |
| `timer-raise-directives` | タスク承認済み | research 1 | `tasks.md:66`（席の消し方の数 13 → 14） |

束も口も名指さないが、着地で中身がずれうるもの:

- **受け口の数や並び**（起動の列は 17）を書いているもの: `backlog-canon-store`・`click-wait-tag`・`sakura-time-critical`・`sound-canon-tags` と、上の表の `file-watch-directives`・`tasktray-balloon`・`tasktray-ghost-icon`・`timer-raise-directives`。
- **終了の門**（`exit_wait`・`register_gate`）を名指すもの: `balloon-delete`・`double-boot-guard`・`ghost-fmo`・`install-live-target-hazards`・`install-package-type`・`network-update-canon-order`・`system-property-values`。16.3 の案を採るときだけ直す。

### 16.5 走っているほかの spec との重なり（タスク 1.1）

**触るファイルの重なりは 0。** 走っているほかの spec は見つからなかった。調べた時点は 2026-12-29、`git fetch` の後。

| 見た所 | 結果 |
|---|---|
| 開いている PR（`gh pr list --state open`） | 0 件 |
| `origin` の枝で、`origin/main` に無いコミットを持つもの | `crates/` を変えているのは 2 本。`kiro-impl-shell-tooltip-700afa` は PR #820 でマージ済み。`blissful-curie-u0xglu` は `areka-impl-watch` だけを変え、その spec（`impl-watch-desk-before-stop`）は `completed/` に在る |
| ほかのワークツリー | 本体の `main` のほかに 5 つ。どれも未コミットの変更は無い。枝の先がマージ済みの物か、`crates/` を変えない文書だけの物である |

`origin` へ送られていない別の PC の作業は、この方法では見えない。

### 16.6 文書コメントのリンクと、何もしない束（タスク 1.1）

`cargo doc -p <クレート> --no-deps` の `unresolved link` の警告を数えた。比べるときは同じ命令で測る。

| クレート | 解けないリンク | 参考: 非公開の項目へのリンクの警告 |
|---|---|---|
| areka-runtime | 25 | 20 |
| areka-input | 0 | 0 |
| areka-session | 1 | 62 |
| areka | 2 | 0 |
| areka-ghost | 1 | 5 |
| 合計 | **29** | 87 |

何もしない束 `NO_BODY` を名指す所は **37 ファイル 89 か所**（定義と `use` を含む）で、設計の数と同じである。

| クレート | ファイル | か所 |
|---|---|---|
| areka-session | 24 | 59 |
| areka-runtime | 11 | 24 |
| areka-input | 2 | 6 |
| areka | 0 | 0 |

束と記録の名前を名指す所（`crates/` の `.rs`・本番とテスト）: `SessionHooks` 40 ファイル 101 か所、`BodySystems` 28 ファイル 72 か所、`BODY_SYSTEMS` 19 ファイル 25 か所、`InputHooks` 4 ファイル 6 か所、`TooltipPort` 5 ファイル 16 か所、`session_hooks_missing` 3 か所、`body_systems_missing` 5 か所、`input_hooks_missing` 3 か所、`tooltip_port_missing` 1 か所、`settings_open_skipped` 2 か所。

### 16.7 コードを読んで確かめた 3 つの答え（タスク 1.2）

設計の Risks 1・2・7 を、本番のソースの呼び出しをたどって確かめた。ビルドとテストは動かしていない。場所は `crates/` からの道で、フォルダ名の後の `src/` を省く。

| Risks | 問い | 答え |
|---|---|---|
| 1 | `Input` で席を据えた後の系が、席のメニューの結線を読むか | **読む系が 1 つ在る。** 通知領域のアイコンの右クリックを受ける `icon_actions::run` |
| 2 | 差し替えの相の後の相が、読み直しの印を読むか | **読む相は無い** |
| 7 | ツールチップの窓の関数が、刻みの外から呼ばれるか | **areka では呼ばれない。** ただし、刻みの外で席を起こしうる手続きが、設計の表のほかに 1 つ在る（Win32 のメニューの `finish`） |

**Risks 1: 席のメニューの結線（`MenuWiring`）**

`Input` で席を据える道は 5 つ在る。

| 系 | 据える席 | 順の決まり |
|---|---|---|
| `drain_change_requests`（`areka-session/ghost_switch_entry.rs:26`） | 今ある席（切替・読み直し）。交代モードで眠っているゴーストが切替先なら新しい席（`to_sleeping`） | `dispatch_pointer_events` の後 |
| `drain_call_requests`（`areka-session/ghost_call_progress.rs:36`） | 新しい席 | 同上 |
| インストールの `desk::drain`（`areka/install/mod.rs:153`。`overwrite.rs:225,236` の `resume_between`） | 今ある席 | 同上 |
| `startup_call::run`（`areka/install/mod.rs:156`） | 新しい席 | 決まりが無い |
| `poll_menu_outcome`（`areka/menu/reactor_show.rs:262`）。`settle` → `act` → `ghost_frame` の項目の動作 → `request_ghost_switch` → `to_sleeping` → `start_call` → `advance` → `boot_extra_seat_with` | 新しい席（交代モードで眠っているゴーストを選び、写しを待たないとき） | `poll_menu_query` の後 |

`MenuWiring` を読む所と、影響:

| 読む所 | 呼ぶ系 | 影響 |
|---|---|---|
| `handle_release`（`areka/menu/trigger.rs:269,300`）と、そこから呼ぶ `ask`（`:323`） | `dispatch_pointer_events` | 無い。今ある席を据える系は、どれもこの後に走る |
| `open_from_tray` の `refusal`（`areka/menu/tray_open.rs:67`）と、そこから呼ぶ `ask` | `icon_actions::run`（`areka/menu/mod.rs:396-399`。`poll_menu_outcome` の後） | **在る。** 席を据える系との順は決まっておらず、後に走りうる |

- 設計が例に挙げた `poll_menu_query` は `MenuWiring` を読まない。受け付けた時の写し（`MenuDesk.pending`）を使う。`poll_menu_outcome`・`thumbnail::follow`・`poll_reset_raise` も読まない。
- 直さないと、席を据え直したのと同じ刻みにアイコンの右クリックが届いたとき、`ask` が前のゴーストの kanade へ項目名を聞く。前の kanade は止まっているので送れず、メニューは既定の項目名で出る。今は新しいゴーストへ聞くので、5.1 と 5.3 に反する。
- 新しい席はアイコンがまだ無いので、当たらない。

**Risks 2: 読み直しの印（`ReloadInFlight`）**

- `run_switch_phase`（`areka-runtime/frame/switch.rs:78-102`）の後に走る相（`areka-runtime/frame.rs` の `run_seat_phases`）が呼ぶ束の口は、`kanade`・`seriko_sink`・`events_withheld`・`menu_open`・`ghost_folder`・`scope_windows_changed` である。どれも `ReloadInFlight` を読まない。
- `reload.rs` の外で読む所は 5 つで、どれも別の時に走る: `ghost_call.rs:159`（呼び出しの入口）、`ghost_swap/director.rs:146`（`Update` の `frame_system` の前）、`switch_seat.rs:90`（席の忘れ）、`areka/mcp/get_status.rs:45` と `mcp/resolve.rs:82`（`Input`）。
- `skin_phase_ended`（`areka-session/reload.rs:780`）は、次の段が在れば `SkinSwitchInFlight` も新しく置く。段は `Waiting` である。後の相でこれを読むのは `scope_add::switch_committed`（`areka-runtime/frame/scope_add.rs:288`）だけで、`Committed` のときだけ真を返す。印が無くても `Waiting` でも偽なので、答えは変わらない。
- **5.1 の実装で分かった訂正:** 次の段が在る読み直し（`descript` のシェルの後にバルーン）は、この spec の前の `main` では途中で失敗していた。`run_switch_phase` は `for_each_wired_seat` が `RuntimeWiring` を取り出している間に `skin_phase_ended` を呼ぶので、`SwitchContext::read` が `skin_switch_no_context`（`reason=wiring`）を記録し、`reload_failed`（`no_context`）で終わって、バルーンは読み直されなかった。やり直す道は無い。元のコードを読み、結線を取り出した状態で関数を呼んで確かめた（前の版を実機では走らせていない）。知らせにすると、受け手は結線が戻った後に走るので、次の段が同じ刻みで始まり、読み直しが最後まで済む。次の行は、次の段が始まる場合の話として読む。
- 変わる点が 1 つ在る。次の段が在る読み直し（シェルの後にバルーン）では、kanade への「台詞の切れ目の待ち」の頼みが、同じフレームの後の相が送る知らせ（倍率の変わり・移動の終わりなど）より後になる。この頼みは印が無く（`raise` は無し）、kanade は切れ目を見張り始めるだけでイベントを送らない（`areka-kanade/schedule/talk_gap.rs` の `begin`）。同じフレームの後の相が送ったイベントに台詞が在れば、見張りがその台詞の後の切れ目を待ち、次の差し替えが遅くなることがありうる。

**Risks 7: ツールチップと、刻みの外で World を借りる関数**

- `OnTooltip` を呼ぶのは `apply_with`（`wintf/ecs/tooltip/system.rs:257-259`）だけである。入口は、`FrameFinalize` の系 `tooltip_frame` と、公開の関数 `tooltip::unregister` の 2 つ。後の関数は刻みの外からも呼べるが、areka のクレートは `OnTooltip` を差さず、wintf のツールチップの関数も呼ばない。使うのは wintf の例とテストだけである。
- `TooltipPort` の 4 つの口を呼ぶのは `areka-input/tooltip_turn.rs` だけで、そこへ来る道は `Input` の系 `char_watch`（`char_watch.rs:102,437,560`）だけである。いつも刻みの中で走る。
- 後で areka が `OnTooltip` を使うときは注意が要る。`FrameFinalize` は `frame_system` の後の取り出しより後なので、そこで送った知らせは次の刻みの頭まで残り、`layer_notice_left_undrained` になる。

数え直した、刻みの外で World を借りて呼ばれる関数:

| 種類 | 関数 | 取り出し |
|---|---|---|
| 窓の手続きが呼ぶ型（`&mut World`） | `OnCloseRequest`・`OnSessionEnd`・`OnFilesDropped`・`OnKeyDown`・`OnIconicThumbnail` の **5 種**。設計と同じ | 設計の表のとおり |
| 窓の手続きとクリック透過の判定が呼ぶ型（`&World`） | `CursorQuery`（`wintf/ecs/cursor/mod.rs:53`。areka の関数は `areka-input/cursor_answer.rs:76,157`）。**設計に無い 1 種** | 要らない。World を書き換えられない |
| `spawn_local` の仕事 | Win32 のメニューの `finish`（`areka/menu/trigger.rs:604`） | **要る。設計の表に無い** |
| `spawn_local` の仕事 | 自動終了（`areka-session/smoke_exit.rs:22`） | 要らない。`quit_app` を呼ぶだけで、知らせを送らない |

- Win32 のメニューは、WinUI3 のメニューを出せないときに使う。`finish` は表示が閉じた後に World を借り、選ばれた項目の動作を呼ぶ（`act`）。
- その場で席を起こす項目が在る。交代モードの間に「ゴースト」から眠っているゴーストを選ぶと、`request_ghost_switch` → `to_sleeping` → `start_call`（`raise_event` は偽）→ `advance` と進み、写しを待たなければその場で新しい席を起こす（`areka-session/ghost_swap/handover.rs:89-101`・`ghost_call.rs:285-292`）。「すべて終了」も、隠れた席をその場で降ろす（`seat_closing.rs` の `close_hidden`）。
- 取り出しを呼ばないと、窓への受け手の差し込みと結線が次の刻みまで遅れ、3.5 に反する。

**答えで決まる、後のタスクのすること**

| タスク | すること |
|---|---|
| 5.1 | 読み直しの印をその場で書く部分は**作らない**。`reload::skin_phase_ended` の全部を、areka-session の `SkinPhaseEnded` の受け手で行う。差し替えの相の中で書く `reload_skin_applied` は、この知らせに含めない（5.2 で直接の読み書きにする） |
| 7.2 | ① メニューの受信端から知らせを取り出して処理する関数を 1 つ作り、取り出しの段の系と、`open_from_tray` の先頭（`refusal` より前）の両方から呼ぶ。`handle_release` と `poll_menu_query` は直さない。② Win32 のメニューの `finish` で、`act` の後に `drain_layer_notices` を呼ぶ。③ テストを 2 つ足す: 席を据え直した後、取り出しの前に `open_from_tray` を呼ぶと、新しい結線で聞く。`finish` から席が起きたら、戻る前に受け手が済んでいる |
| 8.2 | 刻みの外の取り出しは**足さない**。注文と報告は `Input` の系の間だけでやり取りする |

### 16.8 `Input` の系が走る順の測り（タスク 1.3）

設計の Risks 8 の答え: **今の走る順は、登録した順と違う。** 名前で順を決めていない系は、`dispatch_pointer_events` の後では登録の**逆順**で走る。design.md の `input_slot` の節は登録順に走る前提で組の位置を決めているので、そのまま作ると今の順が変わる。

**測り方**

- 束の口を消す前のコード（`a96e148cb`）に一時的なテストを足し、本番と同じ登録をした World で `Input` を 1 回回した。登録したのは `EcsWorld::new`・`register_systems`（本体の束つき）・置き場の追加・Windows の通知・ツールチップの系である。窓は作らず、部品の土台のスレッドも起こしていない。
- 走った順は、各系の「最後に走った時の番号」（bevy の `System::get_last_run`。系が 1 つ走るたびに進む）で並べた。記録の系を間に足すと順の決まり（グラフ）が変わり、測る相手の順を動かしうるので、足さなかった。`startup_call::run` は条件が偽で走らないので、実行の列の中の位置を見た。
- 名前で決めていない所の順がビルドで変わらないかを見るため、3 つのビルドで測った: 今のまま、束の登録に決まりの無い空の組を足した形、wintf だけ `debug_assertions` を切った形（本番と同じく `debug_pointer_*` の 2 つが無い。空の組も入ったまま）。2 つ目のビルドでは続けて 3 回回し、3 回とも同じ順だった。ほかの 2 つは 1 回ずつである。リリースのビルドそのものでは測っていない。

**測った順**

3 つのビルドで同じだったのは、段 1〜9 の順と、段 3〜9 の中の順である。例外は「入れ替わる」と書いた 2 組。

| 段 | 系（走った順） | 登録した所 |
|---|---|---|
| 1 | `poll_reset_raise`・`drain_no_user_break_signals`・`balloon_wheel`・`char_watch`・`startup_call::run`（5 つの中の順はビルドで変わる） | 1 つ目の位置・入力・入力・入力・2 つ目の位置 |
| 2 | `drain_task_pool_commands` → `dispatch_pointer_events` | wintf |
| 3 | `os_notification::handle_deliveries` → `roots::desk::drain` | `main.rs`（`register_systems` の後） |
| 4 | `settings::collect_written` → `reactor::desk::pump` → `readme_window::drain_readme_loads`・`tooltip::wake_on_change`（この 2 つは入れ替わる）→ `mcp::drain` → `update::desk::drain` → `install::desk::drain` | 2 つ目の位置（`after_input`）。`wake_on_change` だけは `reactor::install` |
| 5 | `drain_choice_selections` → `clear_box_hover_on_leave` → `clear_balloon_hover_on_leave` | 入力 |
| 6 | `poll_menu_query` → `poll_menu_outcome` → `icon_actions::run`・`thumbnail::follow`（この 2 つは入れ替わる） | 1 つ目の位置（`menu_poll`） |
| 7 | `drain_other_ghost_lines` → `drain_call_requests` → `reload::drain` → `drain_switch_requests` → `drain_change_requests` → `drain_readme_requests` | areka-session |
| 8 | `debug_pointer_leave` → `debug_pointer_state_changes`（デバッグのビルドだけ） | wintf |
| 9 | `dispatch_drag_events` | wintf |

段 1 と段 2 の前後も、`startup_call::run` と `poll_reset_raise` については名前で決まっていない。

**組の置き場**

今の順を保つ位置は次のとおり。設計とは 2 つの組の前後が逆になる。

| 組 | 設計の位置 | 今の順に合う位置 | 入れる系 |
|---|---|---|---|
| `AfterInput` | 入力の 5 つの系の後 | `dispatch_pointer_events` の**後**、`drain_choice_selections`・`clear_box_hover_on_leave`・`clear_balloon_hover_on_leave` の**前** | `install::desk::drain`・`update::desk::drain`・`mcp::drain`・`reactor::desk::pump`・`drain_readme_loads`・`collect_written` |
| `AfterUserBreak` | 中断を禁じる旗の取り出しの後、バルーンの離脱の前 | 上の 3 つの入力の系の**後**（areka-session の段 7 の系の前） | `poll_menu_query`・`poll_menu_outcome`・`icon_actions::run`・`thumbnail::follow` |
| どちらにも入れない | `poll_reset_raise` は `AfterUserBreak`、`startup_call::run` は `AfterInput` | `dispatch_pointer_events` の前（今と同じく組も順も付けない） | `poll_reset_raise`・`startup_call::run` |

- `poll_menu_outcome` ほか 2 つを `AfterUserBreak` へ入れても輪にならない。汲む系の入る `AfterInput` が先に走るからである。
- 2 つの組の名前は、この位置に合わない（`AfterInput` が入力の 3 つの系の前になる）。名前は 7.1 で付け直すのがよい。

**置き場を試した結果**

一時的に 2 つの組を作り、本体の系の登録を `register_systems` の末尾へ寄せて、同じテストで測った。

| 置き方 | 今の順との違い |
|---|---|
| 上の表の置き方 | 段の順と、段 5〜9 の中の順は今と同じ（`debug_assertions` を切った形でも同じ）。違いは `handle_deliveries` が段 4 の後、段 5 の前へ動くことだけ。段 1 の中は、今もビルドで変わる |
| 上の表で、`poll_reset_raise` と `startup_call::run` も組へ入れる | さらに、この 2 つが `dispatch_pointer_events` の後へ動く |
| 設計の置き方 | `poll_menu_query` が段 5 の前へ、段 4 の 6 つと `wake_on_change` が段 5 の後へ、`startup_call::run` が `dispatch_pointer_events` の後へ動く。段 4 の中の順も逆になる（インストール → 更新 → MCP → 汲む系 → `collect_written`） |

- `handle_deliveries` も今の位置に保つなら、`.before(InputSlot::AfterInput)` を付ける（この形は試していない）。
- `AfterUserBreak` が段 7 より前に来るのは、名前で決めたからではなく、本体の登録が areka-session の登録より後だからである。名前で決めるなら、areka-session の 6 つの系に `.after(InputSlot::AfterUserBreak)` を付ける（この形も試していない）。

**ほかの節への影響**

- design.md の `input_slot` の節（組の説明・組の順・系の振り分け）と、tasks.md の 7.1 の「2 つの系は `AfterUserBreak`、残りは `AfterInput`」は、上の表と合わない。7.1 の前に直す必要がある。
- 16.7 の Risks 1: `icon_actions::run` は、測った順では `drain_change_requests`・`drain_call_requests` の前、`install::desk::drain`・`startup_call::run` の後に走る。前の結線を読みうるのは、今ある席をインストールの取り出しが据え直した刻みである。7.2 の直しは今も要る。
- テスト `after_input_registers_install_update_mcp_in_order` が固定しているのは登録の並びで、走る順はその逆（MCP → 更新 → インストール）である。

測りのコードは全部消した。

### 16.9 消したテストと、移したテスト

消したテスト:

| タスク | テスト | 場所 | 理由 |
|---|---|---|---|
| 5.2 | `menu_open_hook_is_true_only_while_the_menu_gate_is_closed` | `areka-session/src/hooks_seat_tests.rs` | 束の欄 `menu_open` が門の開け閉めを返すことを確かめていた。欄は無くなり、話し始めの相が `hold::is_held` を直接読む。代わりに `areka-runtime/src/frame/raise_on_talk_tests.rs` の `the_frame_does_not_raise_while_the_menu_gate_is_closed` が、門が閉じている間は手前に出さず `menu_open` の理由を記録し、開いていれば手前に出すことを、毎フレームの処理を通して確かめる |
| 5.4 | `boots_twice_in_one_process_without_double_registration` の、束が在ることの確かめ（テストは残る） | `areka/src/session_tests/ghost_session_restart_tests.rs` | 束 `SessionHooks` が在ることだけの確かめ。束の型を消した。2 回の起動で系が二重に登録されない確かめは残る |
| 6 | `escape_without_hooks_logs_and_still_requests_exit` | `areka-input/src/hooks_tests.rs` | 据え忘れの動き（`input_hooks_missing` を残して終了だけを指示する）。束 `InputHooks` を消し、`hooks.rs` ごと消した |
| 6 | `register_systems_installs_the_escape_hook` の、束が在ることの確かめ（テストは名前を替えて残る） | `areka-session/src/app_exit_escape_tests.rs` | 束が在ることだけの確かめ。押した処理の中で全部の窓が閉じ、終了を指示する確かめは残り、直接の呼び出しを通る |
| 7.1 | `menu_poll_and_after_input_sit_in_the_registration_order` | `areka-session/src/body_systems_tests.rs` | 束の欄 `menu_poll`・`after_input` を登録の途中のどこで呼ぶかを確かめていた。欄は無くなった。代わりに `areka-input/src/input_slot_tests.rs` の `slot_systems_run_around_the_three_input_systems` と、`areka/src/session_tests/body_systems_tests.rs` の `body_systems_run_in_their_input_slots` が、組の位置と走る順を確かめる |
| 7.2 | `window_slots_sit_between_the_input_attachments` | `areka-session/src/body_systems_tests.rs` | 束の欄 `after_char_pointer`・`after_balloon_pointer` を、入力の差し込みの間のどこで呼ぶかをソースの字面で確かめていた。欄は無くなった。代わりに `areka/src/body_register_tests.rs` の `register_body_attaches_the_three_receivers_to_the_seat_windows` が、窓の知らせ 1 件で 3 つの受け手が付くことを確かめる |
| 7.2 | `added_window_gets_receivers_and_its_click_reaches_only_its_seat`・`a_notice_before_input_wiring_and_repeated_notices_are_harmless`・`registering_the_systems_seats_the_input_and_session_receivers` の、束の口を呼んだ席と回数の確かめ（テストは残る） | `areka-session/src/session_notices_tests.rs` | areka-session の受け手が束の口を呼ぶことを確かめていた。仮の呼び出しを消した。本体の受け手が付く確かめは上の `areka/src/body_register_tests.rs` へ、areka-session の受け手が据わる確かめは、3 つめのテストの中の `SkinPhaseEnded` で読み直しが終わることへ替えた |
| 7.4 | `notices_and_body_slots_follow_the_boot_and_switch_order` の、切替の要求が束の欄 `update_busy` を 1 回読む確かめ（テストは残る） | `areka-session/src/body_systems_tests.rs` | 欄を消した。切替の入口が更新の印を読むことは `areka-session/src/ghost_switch_tests.rs` の `updating_refuses_menu_requests_only` が、印を立てて確かめる |
| 7.4 | `missing_body_systems_logs_and_answers_idle` の、束が無いときに 2 つの欄が偽と答える確かめ（テストは名前を替えて残る） | `areka/src/session_tests/body_systems_tests.rs` | 欄を消した。印が 1 つも無ければ断らないことは、下の `busy_marks_refuse_update_first` が確かめる |
| 7.5 | `switch_to_boots_at_once_without_a_hold_from_the_hook` の、材料の無い待ちの印が前から残っていても起こす確かめ（テストは名前を替えて残る） | `areka-session/src/ghost_switch_between_tests.rs` | 待ちは起こす材料を預けた時だけ在る形にしたので、材料の無い印は作れない |
| 7.6 | `the_boot_wires_the_channel_the_sink_and_the_handoff` の中の、`seat_cues.rs` が 2 つの受け口をインストール → 更新の順に作る行の照合（テストは残る） | `areka/src/runtime_tests/zorder_wiring_tests.rs` | 受け口を作る関数 `seat_cues::cue_sinks` が無くなった。並びは `areka/src/seat_cues_tests.rs` の全部のテストが、`register_body` の後の列をインストール・更新の順に受け取って確かめる。列が areka-session の受け口の後ろに付くことは、同じテストの残る字面と、`areka-session/src/runtime_boot_tests.rs` の `registered_sinks_follow_the_own_sinks_with_the_boot_key` が確かめる |
| 7.6 | `registration_registers_one_seat_forgetter_per_seat_store` の数のうち、本体の受け端を消す 1 つ（13 → 12。テストは残る） | `areka-session/src/body_systems_tests.rs` | 束の欄 `forget_seat` を呼ぶ消し方が無くなった。`seat_cues::forget` の登録は `areka/src/body_register_tests.rs` の `register_body_registers_one_seat_forgetter_per_feature`（3 → 4）が数える |
| 7.6 | `the_areka_table_lists_every_file_that_wakes_the_tick` ほかが読む表 `AREKA_PRODUCERS` の、`install_cue.rs`・`update_cue.rs` の 2 行（テストは残る） | `areka/src/tick_gate_config_producers_tests.rs` | 2 つの受け口は、起こす送り口を直接持たず `seat_cues.rs` の `BootSender` を通して送る。起こす口の行は `areka/seat_cues.rs` に在る |
| 7.7 | `no_body_open_settings_only_records_a_debug_line` | `areka-session/src/readme_tests.rs` | 何もしない束の中身（記録 `settings_open_skipped`）を確かめていた。束の欄 `open_settings` と記録を消した |
| 7.7 | `no_body_open_readme_hands_the_file_to_the_opener` | 同じファイル | 何もしない束の中身を確かめていた。束の欄 `open_readme` を消した。開く処理へ 1 件渡すことは、同じファイルの `open_from_world_hands_the_absolute_readme_path_to_the_opener` が確かめる |
| 7.7 | `drain_hands_readme_and_open_requests_over_in_arrival_order` の、説明書と外を開く要求が届いた順に混ざって渡る確かめ（テストは `drain_hands_open_requests_over_in_arrival_order` として残る） | 同じファイル | 取り出す系が 2 つに分かれ、同じ刻みに届くと説明書と設定の窓が先になる（要件 5.2）。外を開く要求どうしの順の確かめは残る |
| 7.7 | `every_readme_cue_line_carries_the_prefix_and_an_event` の、引数付きの説明書の綴りの 1 行（8 → 7。テストは残る） | `areka-session/src/readme/readme_cue_tests.rs` | 警告を出す受け口が本体へ移った。`areka/src/window_open_cue_tests.rs` の `a_readme_with_arguments_warns_once_and_opens_nothing` が、出所・水準・引数・回数を確かめる |
| 7.8 | `attach_os_close_request_puts_both_receivers_on_ghost_windows` の、OS のセッションの終了の受け手も付く確かめ（テストは `attach_os_close_request_puts_only_the_close_receiver_on_ghost_windows` として残る） | `areka-session/src/app_exit_tests.rs` | 差す所が本体へ移った。代わりに `areka/src/session_end_body_tests.rs` の `every_ghost_window_gets_the_receiver_in_the_frame_its_handle_appears` が、起動の窓・HWND が後から付いた窓・後で足した窓に付くことを確かめる。残ったテストは、areka-session が差さないこと（2 か所で差さない）を確かめる |
| 7.10 | `register_systems_installs_body_systems` | `areka/src/session_tests/body_systems_tests.rs` | 束 `BodySystems` が資源として据わることだけの確かめ。束の型を消した |
| 7.10 | `missing_body_systems_logs_one_error` | 同じファイル | 据え忘れの動き（記録 `body_systems_missing`）。束・記録・`BodySystems::of` を消し、登録の入口は束を受け取らないので据え忘れが起きない |
| 7.11 | `begin_close_runs_registered_cleanup` | `areka-session/src/exit_wait_tests.rs` | 登記した片付けの関数を `begin_close` が呼ぶ形が無くなった。代わりに同じファイルの `begin_close_delivers_exit_started_once_before_returning` が、刻みを 1 回回した後の `begin_close` が戻る前に、門を閉じた後の `ExitStarted` が 1 件だけ届き、2 回目の `begin_close` では届かないことを確かめる。本体の 2 つの窓口を空にする順と回数は `areka/src/install/desk_notice_tests.rs` の `the_exit_start_empties_the_install_desk_then_the_update_desk_once` が確かめる |

移したテストと、名前を替えたテスト（確かめる値は同じ）:

| タスク | 前 | 後 |
|---|---|---|
| 5.2 | `areka-session/src/hooks_seat_tests.rs` の `hooks_read_the_given_seat_not_the_first_one` | `areka-interface/src/seat_ghost_tests.rs` の `the_seat_readers_read_the_given_seat_not_the_first_one` |
| 5.2 | `areka-session/src/ghost_swap/withhold_tests.rs` の `only_the_hidden_ghost_with_a_waiting_script_is_withheld_through_the_hook` | 同じファイルの `only_the_hidden_ghost_with_a_waiting_script_is_withheld` |
| 5.2 | `areka-runtime/src/frame/scale_notice_tests.rs` の `scale_event_is_withheld_when_the_hook_says_so` | 同じファイルの `scale_event_is_withheld_while_the_hidden_seat_has_a_waiting_script` |
| 5.2 | 同じファイルの `scale_event_is_sent_when_the_hook_does_not_withhold` | 同じファイルの `scale_event_is_sent_to_a_seat_that_is_not_withheld` |
| 5.3 | `areka-input/src/char_watch_anim_tests.rs` の `real_sink_is_looked_up_through_the_session_hooks` | 同じファイルの `real_sink_is_looked_up_in_the_seat_ghost` |
| 5.3 | `areka-session/src/seat_closing_tests.rs` の `the_seat_leaving_hook_is_true_for_each_of_the_three_endings`（何もしない束の答えの確かめは消した） | 同じファイルの `seat_leaving_is_true_for_each_of_the_three_endings` |
| 6 | `areka-session/src/app_exit_escape_tests.rs` の `register_systems_installs_the_escape_hook` | 同じファイルの `escape_closes_every_window_after_register_systems` |
| 7.1 | `areka/src/session_tests/body_systems_tests.rs` の `after_input_registers_install_update_mcp_in_order` | 同じファイルの `register_body_registers_install_update_mcp_in_order` |
| 7.1 | 同じファイルの `after_input_registers_the_readme_load_drain` | 同じファイルの `register_body_registers_the_readme_load_drain` |
| 7.2 | `areka-session/src/body_systems_tests.rs` の `body_slots_follow_the_boot_and_switch_order` | 同じファイルの `notices_and_body_slots_follow_the_boot_and_switch_order`（消えた 3 つの欄の代わりに、届いた知らせの列・回数・席・起動の鍵を確かめる。残る欄の並びは同じ） |
| 7.2 | `areka-session/src/hooks_scope_windows_tests.rs` の `hook_before_input_wiring_and_repeated_calls_are_harmless` | `areka-session/src/session_notices_tests.rs` の `a_notice_before_input_wiring_and_repeated_notices_are_harmless`（束の口でなく、窓の知らせを送る。期待は同じ。束の口を呼んだ回数の確かめは、上の表のとおり消した） |
| 7.2 | `areka/src/install/names_tests.rs` の `reboot_reseeds_the_values_into_the_new_ghost` | `areka-session/src/ghost_session_runtime_tests.rs` の同じ名前（値を書くのは `update` でなく `LastNameWords` の直書き。記録の出所と、sylphya へ載った 2 つの語の確かめを足した。`update` が今のゴーストへ載せた印 `published=true` は、元のファイルの新しいテスト `an_install_while_a_ghost_runs_publishes_to_that_ghost` が確かめる） |
| 7.3 | `areka-session/src/body_systems_tests.rs` の `notices_and_body_slots_follow_the_boot_and_switch_order` の、束の欄 `on_steady`・`on_switch_end(true)` の確かめ | 同じテストの、届いた知らせ `SeatSteady`・`SwitchEnded`（切替先に着いた）の確かめ（並びと回数は同じ） |
| 7.4 | `areka-session/src/body_systems_tests.rs` の `busy_slots_are_asked_update_first`（問われた欄の並びを確かめる） | 同じファイルの `busy_marks_refuse_update_first`（印の 4 通りの立て方で、読み直しとシェルの切替の断りの語を確かめる。切替の出どころは、インストールの印も読むメニューに替えた。台本の要求がインストールの印で断られないことは `installing_refuses_menu_requests_only` が確かめる） |
| 7.4 | `areka/src/session_tests/body_systems_tests.rs` の `missing_body_systems_logs_and_answers_idle` | 同じファイルの `missing_body_systems_logs_one_error` |
| 7.5 | `areka-session/src/ghost_switch_between_tests.rs` の `switch_to_waits_after_closing_windows_when_the_hook_holds`・`switch_to_boots_at_once_without_a_hold_from_the_hook` | 同じファイルの `switch_to_waits_after_closing_windows_when_the_mark_holds`・`switch_to_boots_at_once_without_a_mark`（待たせるのは束の口でなく印 `BootHold`） |
| 7.5 | `areka-session/src/body_systems_tests.rs` の `notices_and_body_slots_follow_the_boot_and_switch_order` の、束の欄 `overwrite_between` の位置の確かめ | 同じテストの、知らせ `SwitchBootHeld` の位置の確かめ（並びは同じ。受け手がその場で続きを起こす） |
| 7.5 | `areka/src/install/desk_tests.rs` の `run_between_answers_down_only_on_the_switch_to_the_held_destination`（窓口の口を直接呼ぶ） | 同じ名前（切替先を比べる所が areka-session へ移ったので、`switch_to` を通して確かめる。期待は同じ） |
| 7.6 | `areka/src/seat_cues_tests.rs` の 4 本（`each_boot_binds_its_sinks_to_the_seat_seated_after_it`・`a_forgotten_seat_has_no_inbox`・`rebinding_a_leaves_b_requests_on_b`・`rebinding_a_seat_with_unread_requests_logs_what_it_drops`） | 同じ名前（受け口は `register_body` が登録した列から鍵つきで複製し、席は知らせ `SeatBound` で据える。期待は同じ） |
| 7.6 | `areka-session/src/runtime_boot_tests.rs` の `sinks_are_seventeen_ending_with_reload_window_state_call_balloon_face_and_other_ghost` | 同じファイルの `own_sinks_are_fifteen_ending_with_reload_window_state_call_balloon_face_and_other_ghost`（areka-session の受け口だけを数える。17 → 15。どの受け口がどの線へ送るかの期待は同じ） |
| 7.6 | `areka-session/src/body_systems_tests.rs` の `notices_and_body_slots_follow_the_boot_and_switch_order` の、束の欄 `cue_sinks` の位置の確かめ | 同じテストの、登録した受け口が鍵を受けた位置の確かめ（並びは同じ。鍵が同じ起動の結線の知らせの鍵と同じことも足した） |
| 7.6 | `areka-session/src/ghost_seats_sender_drop_tests.rs` の `a_failed_boot_leaves_no_sender`（束の欄 `cue_sinks` の中で起動の起点を消す） | 同じ名前（登録した受け口が鍵を受けたときに消す。期待は同じ） |
| 7.6 | `areka/src/install/install_cue_tests.rs` の、台本の文字列を窓口まで通す 3 本（受け口へ窓口の生の送り口を渡す） | 同じ名前（受け口の要求を、テストが窓口の生の送り口へ渡す。期待は同じ。本番の道は `areka/src/seat_cues_tests.rs` の `a_boot_script_request_reaches_the_desk_once_across_a_runtime_rebuild` が通す） |
| 7.7 | `areka-session/src/readme/readme_cue_tests.rs` の `bare_open_readme_sends_exactly_one_request`・`configurationdialog_sends_a_settings_request_with_the_optional_id` | 綴りの読み分けは同じファイルの `classify_window_open_reads_the_two_spellings`、1 回だけ届くことは `areka/src/window_open_cue_tests.rs` の `both_spellings_open_once_on_the_seat_of_the_script` |
| 7.7 | `areka-session/src/readme_tests.rs` の `drain_hands_the_script_readme_request_to_the_body`・`drain_hands_the_settings_request_to_the_body` と、`areka/src/session_tests/body_systems_tests.rs` の `script_readme_goes_through_the_readme_window_path` | `areka/src/window_open_cue_tests.rs` の `both_spellings_open_once_on_the_seat_of_the_script`（束の欄でなく、登録した受け口から窓の道まで通す） |
| 7.7 | `areka-session/src/readme_tests.rs` の `set_path_makes_the_drain_open_the_new_readme` | 同じファイルの `set_path_makes_the_new_readme_open`（説明書は `open_from_world` を直接呼ぶ。`drain_builds_script_context_from_the_runner_and_readme_from_the_displayed_ghost` と `readme_seat_pair_tests.rs` の `each_seat_opens_its_own_readme_with_its_own_ghost` も、名前は同じまま同じ呼び方に替えた） |
| 7.7 | `areka-session/src/readme_script_e2e_tests.rs` の `script_open_readme_reaches_the_fake_os_exactly_once`・`script_open_readme_without_the_file_warns_once_and_opens_nothing` | 同じファイルの `script_open_and_the_booted_readme_reach_the_fake_os_exactly_once`・`the_booted_readme_without_the_file_warns_once_and_opens_nothing`（台本の要求は外を開く綴りで通し、説明書は `open_from_world` で開く）。台本の説明書の綴りを起動から窓まで通す確かめは、`areka/src/window_open_cue_tests.rs` の `a_boot_script_opens_the_readme_window_once` |
| 7.8 | `areka-session/src/session_end_tests.rs` の `session_end_stops_reactor_once_after_background_wait_with_same_budget`・`session_end_stops_reactor_even_after_budget_is_spent` | `areka/src/session_end_body_tests.rs` の同じ名前（束の欄でなく、受け手の中身へ渡す関数で記録する。後始末の残りが送った知らせを土台の停止より前に渡す確かめを足した） |
| 7.8 | `areka-session/src/seat_closing_taskbar_tests.rs` の `os_session_end_on_the_taskbar_window_and_a_ghost_window_cleans_up_once`（関数を直接呼ぶ） | `areka/src/session_end_body_tests.rs` の同じ名前（2 種の窓に付いた受け手を窓から取り出して呼ぶ。同じ関数が付くことも確かめる） |
| 7.8 | `areka/src/taskbar_button_tests.rs` の `the_close_and_session_end_hooks_are_the_session_crate_ones` | 同じファイルの `the_close_and_session_end_hooks_are_the_shared_ones`（終了の受け手は本体の関数） |
| 7.8 | `areka/src/session_tests/session_end_deadline_body_tests.rs` の許可表の `end_session_within(world, SESSION_END_SHIORI_LIMIT)` の 1 行 | 同じ表の 3 行（上限の定数で予算を作る・`reactor::stop` を渡す・`end_session_from` を呼ぶ） |
| 7.10 | `areka-session/src/body_systems_tests.rs` の `busy_marks_refuse_update_first`・`registration_registers_one_seat_forgetter_per_seat_store`・`notices_and_body_slots_follow_the_boot_and_switch_order` | `areka-session/src/boot_switch_notices_tests.rs` の同じ 2 本と `notices_and_key_binding_follow_the_boot_and_switch_order`（束を渡す引数を外した。期待は同じ） |
| 7.10 | `areka/src/session_tests/body_systems_tests.rs` の `register_body_registers_install_update_mcp_in_order`・`register_body_registers_the_readme_load_drain`・`body_systems_run_in_their_input_slots` | `areka/src/session_tests/register_body_order_tests.rs` の同じ名前（束を渡す引数を外した。期待は同じ） |
| 7.12 | `areka-runtime/src/wire_tests.rs` の `wire_runtime_falls_back_to_unwired_on_missing_ghost_root` | 同じファイルの `prepare_runtime_returns_none_on_missing_ghost_root`（起動の関数が引数でなくなったので、`prepare_runtime` が `None` を返すことを見る。実行系と seriko を起こさない確かめは、起点の不在の警告が 1 件だけ残り、乱数の種の記録が無いことに替えた） |
| 7.12 | 同じファイルの `boot_balloon_faces_reach_seriko_before_the_first_script`・`a_composite_boot_hands_the_borrowed_first_surfaces_to_naming`（起動の関数の中で台本を流し、失敗を返す） | 同じ名前（`prepared.sources()` へ台本を流して落とす。期待する記録は同じ）。1 本目に在った、起動の関数が失敗すると結線も不成立になる確かめは、`areka-session/src/ghost_seats_sender_drop_tests.rs` の `a_failed_boot_leaves_no_sender` が、本番の起動の入口を通して見る |
| 7.12 | `areka/src/runtime_tests/zorder_wiring_tests.rs` の 2 本（結線の行の字面） | 同じ名前（`finish` の呼び出しと、`RuntimeWiring::new` の引数の並びを探す） |
| 8.2 | `areka/src/reactor/tooltip_tests.rs` の `ready_answers_each_foundation_state`・`a_world_whose_foundation_was_taken_out_answers_unavailable` | 同じファイルの `the_mark_is_written_for_each_foundation_state_at_the_install`・`a_world_whose_foundation_was_taken_out_is_marked_unavailable`（口の答えでなく印を見る。期待は同じ。汲む系の末尾と止めた所で書くことは `reactor/desk_tests.rs` の `the_tooltip_mark_follows_the_install_the_pump_and_the_stop`） |
| 8.2 | 同じファイルの `each_reason_for_being_unusable_is_warned_once` のうち、使える・起動の途中では記録しない確かめ | `areka-input/src/tooltip_turn_state_tests.rs` の `an_unusable_or_starting_foundation_neither_asks_nor_shows_later`（その 2 つでは `Declined` を送らない） |
| 8.2 | 同じファイルの `show_sends_the_text_the_point_and_the_avoided_range_as_they_are`・`what_uses_the_foundation_is_attached_with_the_port` | 同じファイルの `an_order_opens_in_its_own_tick_with_the_text_the_point_and_the_avoided_range_as_they_are`・`what_uses_the_foundation_is_attached_together`（期待は同じ。前者は、注文を送った刻みのうちに開くことを足した） |
| 8.2 | 同じファイルの `progress_goes_from_opening_to_shown_to_closed_and_repeats_its_answer`・`a_failed_result_keeps_its_reason_however_often_it_is_read` | 同じファイルの `opening_and_closing_are_each_reported_once`・`a_failed_result_is_reported_once_with_its_reason`（何度読んでも同じ答えを返す口が無くなったので、変わり目に 1 回だけ報告することを見る） |
| 8.2 | 同じファイルの `a_new_request_closes_the_previous_one_first_and_the_earlier_id_no_longer_acts` のうち、前の番号の進み具合が `Closed` になる確かめ | `areka-input/src/tooltip_turn_state_tests.rs` の `a_report_about_an_earlier_tooltip_is_dropped`（前の番号の報告は、番が読み捨てる） |

7.3 で消したテストは無い。

### 16.10 2 つの窓口が `SwitchEnded` と `SeatSteady` を受ける順（タスク 7.3）

design.md の Risks 3 を、2 つの窓口を据えた World で確かめた。受け手を窓口ごとの 2 つの系に分けると、今の順と結果が変わる。

- 場面: 更新の読み直しの切替の最中に、インストールの窓口が同じゴーストへ入れる書庫を預かり、切替が終わるのを待っている。
- 今の順（更新の切替の終わり → インストールの定常 → 更新の定常）で kanade へ送る依頼は、`OnUpdateResult` → 切替の要求 → `homeurl` の照会である。
- 受け手を 2 つに分けた順（インストールの定常 → 更新の切替の終わり → 更新の定常）では、切替の要求が `OnUpdateResult` より先になる。kanade は切替を受けた後のイベントを捨てる（`areka-kanade/src/schedule/change.rs` の `drop_reason`）ので、更新の後送りのイベントが SHIORI へ届かなくなる。

そのため、Risks 3 の決めのとおり、2 つの受け手を 1 つの系 `areka/src/desk_notices.rs` にまとめた。この系は、知らせを届いた順に渡す。`SwitchEnded` は更新の窓口へ、`SeatSteady` はインストール → 更新の順に渡す。

知らせを取り出すのは、終わる相 `run_ghost_quit_phase`（`areka-session/src/ghost_quit.rs`）が kanade の通知を 1 件捌くたびである。`ghost_switch::on_notice` が戻った直後に `drain_before_frame` を呼ぶ。最初の実装では、同じ刻みに届いた通知を全部捌いてからまとめて取り出したので、窓口を呼び返しで直に呼んでいた時（7.3 の前）と、次の順が違っていた。1 件ごとに取り出す形にして、どれも前と同じ順に戻した。

| 同じ刻みに届く通知 | まとめて取り出した時の違い | 今 |
|---|---|---|
| 同じ席の `Steady` と `Stopped` | 席を降ろした後（最後の席なら終了を指示した後）に、窓口が定常到達を受けた | 無い。窓口が受けてから `Stopped` を捌く |
| 同じ席の `Steady` と `BootTalkEnded`（起動の挨拶が無いゴーストで起きる） | ほかのゴーストへ、`homeurl` の照会より先に `OnOtherGhostBooted`・`OnOtherGhostChanged`・`OnGhostCallComplete` を送った | 無い。照会が先に届く |
| 同じ 2 つの通知で、窓口が定常到達で切替を頼むとき | 切替の予約がまだ無いので、これから切り替わる席も `recipients`（`other_ghost_notice.rs`）の受け手に入った | 無い。予約が入ってから受け手を選ぶ |
| 先に起きた席の `Steady` と、切替を終える席の `Steady` | インストールの窓口が、切替の要求を更新の `OnUpdateResult` より先に送りえた。最初の実装は、受け手が `SwitchEnded` を先に選り分けて防いだ | 無い。先の席の `Steady` を渡す時はまだ切替の予約が在るので、窓口は切替を頼まない。選り分けは消した |

1 回の取り出しに入るこの 2 種の知らせは、通知 1 件の分（`SwitchEnded` → `SeatSteady`）だけになる。毎フレームの相の前の取り出しは残した。`Stopped` の処理が次のゴーストを起こして送る知らせ（`RuntimeWired`・`SeatBound`）と、`Input` で送った知らせ（`SeatWindowsChanged` など）を受け手へ渡すためである。`session_end.rs` の取り出しも残した。今はそこへ残る知らせが無いので、念のための 1 回である。これらの知らせは、後ろに別の通知が続くと、その通知を捌いた直後の取り出しで、前より早く届く。受け手がするのは、窓の受け手の付け直し・席の窓の見え隠れの合わせ・メニューの結線だけなので、kanade へ送る依頼の順は変わらない。

`areka/src/install/desk_notice_tests.rs` の次のテストが確かめる。下の 2 つは、1 件ごとの取り出しを外すと赤になる。

- `the_notices_leave_both_desks_as_the_direct_calls_did`: 窓口の段と送る依頼が、直接呼んだ時と同じになる。
- `an_earlier_steady_of_another_seat_does_not_put_the_switch_before_the_tail`: 表の 4 行目。
- `another_ghost_is_asked_for_its_homeurl_before_it_hears_of_the_boot`: 表の 2 行目。

### 16.11 起こすのを待たせる条件（タスク 7.5）

降ろして窓を閉じた後に、起こすのを待たせて「降ろした」を返す条件を、前と今で比べる。「頼んだ席」は、インストールの窓口が切替を頼んだ席である。

| 場面 | 前 | 今 |
|---|---|---|
| 頼んだ席が、預かった宛先へ切り替える | 待たせる | 同じ |
| 頼んだ席が、別のゴーストへ切り替える | 待たせない。`install_overwrite_skipped` を残す | 同じ |
| 頼んだ席でない席が先に降ろし終え、頼んだ席は宛先への切替の途中 | 待たせて「降ろした」を返す（誤り） | 待たせない。知らせも送らない。`install_overwrite_skipped`（デバッグ）を残す（5.13） |
| 頼んだ席でない席が降ろし終え、頼んだ席の切替は中止されている | 待たせない | 同じ |
| 頼んだ席が決まっていない | 注文の席の切替先で決める | 切り替える席の切替先だけで決める。切替は席が決まっていなければ頼めないので、本番では起きない |
| 預かりの段が「切替を頼んだ」でない | 待たせない。記録も無い | 同じ（印が無い） |
| 起動の文脈が無い・背景のスレッドが答えを待っていない | 待たせずに起こす | いったん預けて知らせ、受け手が `resume_between` で起こす。どちらも `switch_to` が戻る前に済む |

知らせは、`switch_to` の中で送った直後に `drain_before_frame` で取り出す。前は束の口を同期で呼んでいたので、同じ刻みに続くほかの席の通知（終わる相）や入力の処理（写し待ちの続きは `Input` の系から `switch_to` を呼ぶ）より先に「降ろした」が返る。取り出しを `switch_to` の外に置くと、呼ぶ所ごとに要る。OS のセッションの終了では、終わる相の前に切替の予約を全部下ろすので、この知らせは送られない。

記録 `install_overwrite_skipped` は、切替先が違うときは areka-session が、起動の文脈が無いときは窓口が残す。文と出所（`areka::install::desk::overwrite`）は同じである。

### 16.12 `FrameFinalize` の系が走る順（タスク 7.8）

受け手を差す系 `attach_session_end` を足す前後で、本番と同じ登録をした World の `FrameFinalize` の実行の列を比べた（測りのコードは消した）。名前で順を決めていない系の順は、系を 1 つ足すだけで組み変わる。

- 足した後の順は、`close_tick` も `attach_session_end` も無い時（ブランチの前の `main` と同じ登録）の順とほぼ同じである。違いは隣どうしの 2 組だけで、`on_taskbar_window_events` と `on_thumbnail_window_created`、`register_ghost_windows_click_through` と `rejudge_balloons_after_chain_finalize` が入れ替わる。どちらの組も触る状態が重ならない。
- `close_tick` を足してからこのタスクまでの間は、`tooltip_frame` と `rejudge_balloons_after_chain_finalize` が重なりの順の系（`apply_zorder_chain` ほか）の後に走っていた。今は `main` と同じく前に走る。
- `attach_session_end` を `register_ghost_windows_click_through` などの前後に名前で決めても、ほかの系の順は変わらなかった。受け手はどの順でもこの段の終わりに付くので、名前は付けない。

### 16.13 ツールチップの注文を取り出す位置と、`Input` の順（タスク 8.2）

本体が注文を取り出す系 `take_orders` は、汲む系の後（design.md の「出す・消す」）でなく、`char_watch` の後・`dispatch_pointer_events` の前に置いた。組 `InputSlot::AfterCharWatch` がこの位置を決める。口が在った時は、番が `char_watch` の中で土台の仕事をその場で送っていた。汲む系の後に置くと、次の 2 つが変わる。

- 同じ刻みで土台が終わったとき、失敗の理由の文が変わる。前は、送った仕事に帳簿が `reactor のスレッドが終わった` と答えた。汲んだ後なら、送る前に断って `EndedWhileRunning` と答える。
- 同じ刻みで、押しがツールチップを消し、離しがメニューを開くとき、土台へ届く順が「閉じる → 開く」から「開く → 閉じる」に変わる。

報告は、設計のとおり汲む系の後で送る。止めた所でも 1 回だけ報告を送る。前は、止めた後の刻みの番が、口を通して止めた結果をその場で読めたからである。

`take_orders` を足す前後で、本番と同じ登録をした World の `Input` の実行の列を比べた（デバッグのビルド。測りのコードは消した。足した後は 2 回、足す前は 1 回走らせた）。輪は無い。

- 足す前: `char_watch` → `drain_no_user_break_signals` → （ほかの系 1 つ）→ `poll_reset_raise` → `balloon_wheel` → （ほかの系 1 つ）→ `dispatch_pointer_events`
- 足した後: `char_watch` → `balloon_wheel` → `drain_no_user_break_signals` → `take_orders` → （同じ系）→ `poll_reset_raise` → （同じ系）→ `dispatch_pointer_events`
- 変わったのは `balloon_wheel` の位置だけで、`dispatch_pointer_events` から後ろは同じである。`balloon_wheel` はバルーンの文字の送りだけを動かし、前後が入れ替わった 2 つの系（中断を禁じる旗の取り出し・「シェル位置初期化」の答えの見張り）と触る状態が重ならないので、名前は付けない。

### 16.14 コメントの直しと、文書コメントのリンク（タスク 9.3）

探した名前は、`main` との分かれ目に在って今は無い項目 121 個（`pub`・`pub(crate)` の項目、モジュール、束の欄、テストの補助）と、移したファイルのパスである。`crates/` と `tools/` のコメント・文書コメント・文字列を探し、当たりを 1 つずつコードと照らした。直したのは 34 ファイルのコメントだけである。

| 探した語 | 直した所 | 残した所と理由 |
|---|---|---|
| `wire_runtime` | 40 行。指す仕事ごとに `prepare_runtime`・`boot_runtime`・`PreparedRuntime::finish`・席を据える所へ書き分けた | 0 |
| `areka_session::hooks` | 1 か所（`runtime_tests/spine.rs`） | 0 |
| `SessionHooks`・`BodySystems`・`InputHooks`・`TooltipPort`・`NO_BODY`・`BootRuntimeFn`・`TooltipReady`・`tooltip_port`・`*_missing`・`settings_open_skipped` | 0 | 0（ソースに当たりが無い） |
| `menu_open`・`escape`・`install_busy`・`update_busy`・`stop_reactor`・`PORT` | 0 | 同じ綴りの別の物（記録の理由の語、キーの名前、テストの型の欄、引数、文字列 `IM-PORT`） |
| `begin_close`・`on_close`・`on_switch_end`・`skin_phase_ended`・`set_current_balloon` | 0 | 今も在る関数やイベントを正しく指す |
| 「本体の系の登録の口」 | 11 か所。呼び手は `areka_session::ghost_session::register_systems` | 0 |
| 「本体が呼ぶ」「本体の層」「口が据わっていない」「結線の束」の類 | 10 か所（areka-input 4・areka-runtime 4・areka-session 1・areka 1）。呼び手や置き場を今のクレートの名前にした | 今の席の表・知らせ・受け口の束 `CueSinkSources` を指す所は正しい |
| 移したファイルのパス | 1 か所（`areka-placement` の `config.rs`。`wire_runtime` の行と同じ） | 0 |

`areka-interface` の `//!` の見出しは、どれも今の中身と合っていた。`lib.rs` の見出しだけ、2 行に割れていた最初の文を 1 行にした。

文書コメントのリンクは 16.6 と同じ命令で数えた。

| クレート | 解けないリンク（前 → 後） | 参考: 非公開の項目へのリンク（前 → 後） |
|---|---|---|
| areka-runtime | 25 → 25 | 20 → 23 |
| areka-input | 0 → 0 | 0 → 0 |
| areka-session | 1 → 0 | 62 → 49 |
| areka | 2 → 2 | 0 → 0 |
| areka-ghost | 1 → 1 | 5 → 5 |
| areka-interface（新しいクレート） | — → 0 | — → 0 |
| 合計 | **29 → 28** | 87 → 77 |

直す前の areka-runtime は 26 で、増えた 1 は `wire_runtime` へのリンクだった。areka-runtime の非公開の項目へのリンクが 3 増えたのは、`app_exit` が areka-session から移ったためである。

### 16.15 新しい口を足す設計の spec の直し（タスク 9.5）

消えた束へ口か受け口を足す設計を持つ spec は 6 本だった。口ごとに、今ある形のどれかへ書き直した。消えた束へ足す口で、直せずに残したものは 0。背骨の層で上の層の関数を下の層へ渡す形は、`dressup-state-save` の `DressReader` の 1 つで、値を渡す形に直した。残りは 0。どの spec も、要件と `spec.json` は変えていない。表のタスクの番号は、`main` でタスク分解をやり直した後（`6c11c5803`）の番号である。

| spec | 口 | 新しい形 | 直した所 |
|---|---|---|---|
| `balloon-delete` | `BodySystems::balloon_being_deleted` | 印。`areka-interface` の `marks.rs` に `BarredBalloon` を足す。書くのは削除の窓口だけで、断る側は `barred_balloon` をその場で読む | design・tasks 4.1〜4.6・5.1・5.4・5.5・7.1・brief |
| `balloon-delete` | `update_yield` を使う所 | 印 `BUSY_UPDATE_RUNNING` を見てから、`ghost_switch::yield_auto_update` を呼ぶ（次の spec が作る） | design |
| `network-update-canon-order` | `update_yield` | `areka-session` の関数 `ghost_switch::yield_auto_update`。`areka-interface` の状態 `ProbeLatchSlot` の掛け金で取りやめを決め、答えをその場で返す。窓口の片付けは知らせ `AutoUpdateCancelled` で行う | design・tasks 4・4.1・10.2・10.7 |
| `network-update-canon-order` | `update_refuses_switch` | 印 `BUSY_UPDATE_RUNNING` | design・tasks 4.2 |
| `network-update-canon-order` | `on_update_reload_end`・`on_boot_talk_ended`・`on_switch_end` の削除 | 知らせ `UpdateReloadEnded`・`FreshBootTalkEnded` を足し、`SwitchEnded` を消す。受け手は `desk_notices.rs` | design・tasks 4.4・4.5・8.2・8.8・10.8 |
| `surface-restore-event` | `SessionHooks::seat_hidden` | 今ある状態。`areka-runtime` が `swap_board::is_hidden` を直に読む。足す物は無い | design・tasks 2.2 |
| `surface-restore-event` | `BodySystems::leave_reachable` | `areka-session` の関数 `restriction::leave_reachable`。窓の見え方は自分で OS に聞き、通知領域の土台が使えるかは今ある状態 `TooltipAvailability` を読む | design・tasks 10.3・11・13.2 |
| `dressup-state-save` | `SessionHooks::boot_dress` | 上の層が順に呼ぶ。`prepare_runtime` を、資産を作る関数と seriko を起こす関数に分け、`boot_wired` が間で `dress_memory::boot_dress` を呼んで値で渡す | design・tasks 5.5・5.8 |
| `dressup-state-save` | 差し替えの依頼 `SwitchBuildRequest::Shell` に載せる関数 `DressReader` | 値。依頼は置き場 `DressPlace` を運び、`areka-runtime` の `dress_read::read_memory` が、今と同じ背景のスレッドで、資産ができた後に読む。書けるかの確かめ `probe_dir` は `areka-user-data` へ移す | design・tasks 5.1〜5.3・5.9・5.10 |
| `tasktray-balloon` | `BodySystems::cue_sinks` の 3 本目 | 自分での登録。`seat_cues::open` で受け端を開き、受け口を `ScriptCueSinks` へ登録する | design・tasks 3.3・3.4・4.5 |
| `tasktray-ghost-icon` | `BodySystems::cue_sinks` の 3 本目 | 同じ。受け口は `BootSender` を持つので本体に置き、読み分けは `areka-runtime` に残す | design・tasks 2.1・2.2・3.1・3.2・3.4・3.5・brief |

`research.md` と `design-validation.md` は記録なので、当たる章の頭に、今の形を 1 行ずつ書いた。

`dressup-state-save` のタスク 5.1 は、依存と `probe_dir` の移し・`areka-runtime` の読み・`areka-session` の置き場という、別々に確かめられる結果を 3 つ持つので、5.1〜5.3 に分けた。元の 5.2〜5.8 は 5.4〜5.10 になる。

判断の要った所:

- `update_yield` の答えは、手続きの戻り値でその場に返る。取りやめた自動更新は、窓口の片付けが同じ刻みの後ろになるので、片付けの前でも「更新していない」と数える。
- `leave_reachable` の `TooltipAvailability` は、本体が土台の状態の変わる所（据えた・汲んだ・止めた）で書くので、`foundation_state` を読むのと同じ答えになる。`areka-session` の束縛に `IsWindowVisible` を足す。
- `boot_dress` は、置き場の字をそろえる資源と持ち越しの資源を `areka-session` が持つので、`areka-runtime` へ降ろさない。降ろすのは、置き場の値だけで働く読みと書けるかの確かめである。いつも付く依存が 2 本増える。`areka-session` → `areka-seriko`（記録の型）と、`areka-runtime` → `areka-user-data`（書けるかの確かめ）。
- 要件 1.8 は、型とフィールドの名前の決まりである。型の名前 `UpdateProbe` と `BalloonBeingDeleted` は上の層の機能の名前を含むので、`ProbeLatchSlot` と `BarredBalloon` に替えた。知らせの変種 `UpdateReloadEnded`・`AutoUpdateCancelled` は残した。変種は型でもフィールドでもなく、起きた事を表す値（要件 3.8）で、今ある `ReloadOrigin::Mcp` と同じ使い方だからである。
- `yield_auto_update` は、メニューの選択から刻みの外でも呼ばれる。その知らせは、`menu/trigger.rs` の `finish` が戻る前に呼ぶ `drain_layer_notices` で届くので、呼ぶ所は足さない。

6 本の設計から、上のクレートが下のクレートへ渡す関数の値・クロージャ・トレイトの箱を探した。台本の受け口（`ScriptCueSinks`）と、今ある席の消し方の列（`GhostSeatForgetters`。`tasktray-balloon` が 1 つ登録する）を除くと、背骨の 4 層の間には残っていない。背骨の層の下のクレートへ渡す物は次の 3 つで、どれも直していない。

| spec | 形 | 直さない理由 |
|---|---|---|
| `dressup-state-save` | `DressReporter`（`areka-runtime` → `areka-seriko`・`Box<dyn Fn(DressWrite) + Send>`） | 中身は `WakingSender` で送るだけである。送り口を値で渡すと、`areka-seriko` に `wintf` への依存が要る。素の `Sender` では、隠れたキャラクターの操作で次の刻みが起きない |
| `network-update-canon-order` | `areka_update::run` の `&dyn Fetch` と観測者の `&mut dyn FnMut`（`areka` → `areka-update`） | 今ある引数で、呼んでいる間だけ借りる。変えるのは観測者の答えの型だけ |
| `tasktray-ghost-icon` | `probe_icon` の `decode: fn(&Path) -> …`（`areka` → `areka-reactor`） | 今ある `TraySource` の欄 `decode` と同じ関数を、同じ型で渡す |

`balloon-delete` の `RecyclePort`、`network-update-canon-order` の `UpdatePorts` と `Clock`、`tasktray-ghost-icon` の `exists`・`probe` は、`areka` の中だけで使う。

ほかの未完了の spec は、口を足さない。9.6 で名前と数だけを直す。`shell-companion-balloon` の設計で直す所は、`update_yield`（653・817 行）・`update_refuses_switch` と `update_busy`（818 行）・`main.rs` の「口の束」（175 行）・`session/hooks.rs`（156・348 行）・`runtime/session_hooks.rs`（161 行）・`SessionHooks`（358・565 行）である。

| spec | 口を足さない理由 |
|---|---|
| `balloon-link-hover` | 今ある `TooltipPort` を使うと書くだけ（brief だけの spec） |
| `shell-companion-balloon` | 今ある `record_last_skin` の引数を変える。今は `areka-runtime` の `last_skin.rs` の関数 |
| `overlap-offscreen-events`・`double-boot-guard` | 今ある束を使うか、変えないと書くだけ |
| `currentghost-property-others`・`master-folder-resolve`・`property-catalog-lists` | `hooks.rs` の中の処理を名指すだけ |
| `dressup-change-events`・`check-script-arg-checks` | `research.md` などで束の名前を挙げるだけ |
| `file-watch-directives`・`timer-raise-directives` | 席の消し方と受け口を自分で登録する。数だけがずれる |
| `makoto-dll-host` | 「翻訳の口の束」は kanade の中の別の物 |
| `crate-tangle-src-folders` | ファイルの数だけ |

「口を足す」「口の束」で当たったほかの spec は、1 つのクレートの中の関数か、下の層の関数を足すもので、消えた束に触れない。`main` と一緒に届いた spec の口は 16.16 に書く。

### 16.16 残りの未完了の spec の文書の名前の直し（タスク 9.6）

`.kiro/specs/` の直下から、完了した spec・この spec・9.5 の 6 本と、下の「`main` と一緒に届いた spec」に書く 26 本を除いた 93 本を、口と束の名前、merge-base からファイルかクレートを移った名前（ファイルと名前の組で照合）、受け口・席の消し方の数で検索した。要件・`spec.json`・タスクの数は変えていない。`research.md` と `design-validation.md` は、当たった章の頭に「今の形」の行を足した。

| spec | 古かった所 | 今の形 | 直した所 |
|---|---|---|---|
| `backlog-canon-store` | `wire_runtime`・`BootRuntimeFn`・起動の列 17 | `prepare_runtime` の後に `boot_runtime`・15。置き場の欄と読む口は `SeatedSession` | design・tasks・記録 |
| `balloon-canon-residue` | `wire_runtime` | `prepare_runtime`（`wire_tests.rs` で呼ぶ所は 2 つ） | design・記録 |
| `balloon-font-file` | `wire_runtime` | 同上 | 記録 |
| `balloon-link-hover` | `TooltipPort` の 4 口 | 印 `TooltipAvailability`・注文 `TooltipOrder`・報告 `TooltipReport` | brief |
| `check-script-arg-checks` | `BodySystems` | 知らせ・印・自分での登録 | 記録 |
| `click-wait-tag` | 盤と `hold.rs` の置き場・起動の列 17 | `swap_board/board.rs`・`areka-runtime/src/hold.rs`・15 | brief・design・tasks・記録 |
| `clippy-199-lints` | `wire_runtime` の指摘 | `prepare_runtime`・`finish`（測り直す） | brief |
| `crate-tangle-src-folders` | 無くなったファイル | 無い | 記録 |
| `currentghost-property-others` | `wire_runtime`・`hooks.rs` | `prepare_runtime`・`frame/switch.rs` | design・記録 |
| `double-boot-guard` | `BodySystems`・`register_gate` の片付けの引数・`quit_app` からの `sync_door` | 知らせ `ExitStarted` の受け手・下の表 | design・tasks・記録 |
| `dressup-state-save`・`tasktray-ghost-icon` | 記録の中の `wire_runtime`・`cue_sinks` | `prepare_runtime` の後に `boot_runtime`・`ScriptCueSinks` | 記録 |
| `dressup-change-events` | `events_withheld` | `withholds_events` | design・記録 |
| `file-watch-directives` | 起動の列 17 → 18・`GhostSession::home` | 15 → 16・`SeatGhost::home` | design・tasks・記録 |
| `ghost-communicate` | 盤の置き場 | `areka-interface` の `swap_board/board.rs` | design・記録 |
| `ghost-fmo` | `quit_app` からの `begin_clear`・`GhostSession::names` | 下の表・`SeatGhost` | design・tasks・記録 |
| `install-package-type` | 記録の中の `app_ending` の置き場 | `areka-interface` | 記録 |
| `ghost-uuid` | `SkinCandidate` の置き場・`wire_runtime`・`GhostSession` の欄 | `areka-interface/src/skin.rs`・`prepare_runtime`・`SeatedSession` の欄 | design・記録 |
| `install-live-target-hazards` | OS の終了の受け手と `app_exit.rs` の置き場 | `areka/src/session_end_body.rs`・`areka-runtime/src/app_exit.rs` | brief |
| `master-folder-resolve` | `ConfigInputs`・`GhostSession` の `ghost_dir` と `home`・`hooks.rs` | `seat_current.rs`・`SeatGhost`・`frame/switch.rs` と `shell_memory.rs` | design・tasks・記録 |
| `os-state-events` | `app_ending` の置き場 | `areka-interface`（公開済み） | design・記録 |
| `overlap-offscreen-events` | `SessionHooks::kanade`・`events_withheld`・`session_hooks.rs` | `seat_kanade`・`withholds_events` | design・記録 |
| `property-catalog-lists` | `hooks.rs`・`BootContext` | `frame/switch.rs`・`boot_context.rs`・下の表 | design・tasks・記録 |
| `reactor-popup-menu-followup` | `areka_input::hold` | `areka_runtime::hold` | brief |
| `sakura-time-critical` | 盤の置き場 | `swap_board/board.rs` | design |
| `shell-companion-balloon` | `record_last_skin`・`SessionHooks`・`hooks.rs`・`session_hooks.rs`・`update_yield` ほか | `record_memory` と `last_skin.rs`・`SeatGhost`・`yield_auto_update`・印 `BUSY_UPDATE_RUNNING`。`record_chosen_balloon` は `last_skin.rs` に置く | design・記録 |
| `timer-raise-directives` | 起動の列 17 → 18・席の消し方 13 → 14・`body_systems_tests.rs` | 15 → 16・12 → 13（`boot_switch_notices_tests.rs`） | brief・design・tasks・記録 |
| `zorder-front-back`・`zorder-property` | `wire_runtime` | `zorder_descript` は今は `finish` の引数。`zorder-property` が `prepare_runtime` へ移す（下の表） | design・tasks・記録 |

今の数: 起動の列は `areka-session` の 15 本の後ろに、`ScriptCueSinks` への登録（インストール・更新・窓を開く要求）が並ぶ。担当の受け口は 13。席の消し方は `areka-session` の分が 12、本体の分が 4。

未完了の spec が 1 本だけ着地したときの数（2 本目からは、後に着地する側が数え直す）:

| spec | 起動の列（15） | 本体の登録（3） | 担当の受け口（13） | 席の消し方 |
|---|---|---|---|---|
| `timer-raise-directives` | 16 | 3 | 14 | `areka-session` の分 13 |
| `file-watch-directives` | 16 | 3 | 14 | `areka-session` の分 13 |
| `click-wait-tag` | 16 | 3 | 設計に数が無い（担当 `PlayNext` は 1 つ増える） | 変わらない |
| `tasktray-balloon` | 15 | 4 | 14 | 本体の分 5 |
| `tasktray-ghost-icon` | 15 | 4 | 14 | 変わらない |

当たったが直さなかった spec と理由:

| spec | 理由 |
|---|---|
| `makoto-dll-host` | 「翻訳の口の束」は kanade の中の別の物 |
| `shell-multi-compose`・`system-property-values` | 「受け口の束」と `rewire_runtime_consumers` が検索に当たっただけで、どちらも今も在る |
| `areka-test-parallel-flakes` | 当たったのはテストの関数名で、束の名前でない |
| 数の語だけが当たった spec（`direct-sstp`・`inputbox-user-input`・`fullscreen-consent` など） | 「受け口」と数が、タスクの見込みや別の受け口を指す |

呼ぶ向きが今の依存と合わないので、呼ぶ所か置き場所を替えた所（どの spec も要件は変わらない）:

| spec | 今の形 | 理由 |
|---|---|---|
| `property-catalog-lists` | 写し `GhostLists` と `folder_key` を `areka-runtime/src/ghost_lists.rs` に置き、`frame/switch.rs` の `set_current_balloon`・`reload_skin_applied` から直に `refresh_balloon` を呼ぶ。`find`・`reader`・`boot` は `areka-session` に残す | SHIORI が読む値は、`OnBalloonChange` を送る前にその場で書く。知らせで上へ伝えると遅れる |
| `double-boot-guard` | `sync_door` を、`quit_app` でなく `exit_wait::begin_close` で門を閉じた直後に呼ぶ。`write_failure::fatal` の `quit_app` の直後にも呼ぶ | 2 つの終わりの道がどちらも `begin_close` を通る。その前に届いた頼みは取り出されずに列で待ち、`begin_close` が `Closing` を答える。最初の刻みより前は列に入れただけで `Accepted` を答えるので、起動の途中に `quit_app` を呼ぶ `fatal` だけはその場で閉じる |
| `ghost-fmo` | `fmo::begin_clear` を、`exit_wait::begin_close` の `ghost_call_progress::discard_for_exit` の直後に呼ぶ | 2 つの終わりの道がどちらも、ゴーストを降ろす前に 1 回通る |
| `zorder-property` | `zorder_descript` を `prepare_runtime` の引数へ移し、`prepare_runtime` の中で組を据える。字面のテストは `prepare_runtime` の本文だけを見る | `boot_runtime` は `prepare_runtime` が返した束を受け取るので、据えるのは必ず起動より前になる |
| `backlog-canon-store` | 置き場を `World` に預ける形のまま | `boot_runtime` を引数で受ける形にもできるが、今の設計で動く |

#### `main` と一緒に届いた spec

`main`（`7a7107b6d`）の取り込みで設計とタスクが届いた spec も、同じ検索と、意味での検索（上の層が下の層に据える関数・`main.rs` での登録・下の層から上の層への呼び出し）で見た。どの spec も、要件と `spec.json` は変えていない。「`crate-tangle-interface` が着地していれば」の分かれ目は、着地した側だけを残した。

| spec | 古かった所 | 今の形 | 直した所 |
|---|---|---|---|
| `anchor-style-canon` | `wire_runtime`・着地を待つ記述 | `prepare_runtime` | design・tasks・記録 |
| `backlog-marks-rollback` | `GhostSession` から引く kanade の送り手・着地の前後の読み替え | `areka-session` の関数 `select_backlog_item`。`SeatedSession::backlog` と `seat_kanade` を使う | design・tasks 5.2・記録 |
| `element-keyframe-motion`・`update-check-options` | 着地を待つ記述 | 無い | design・`update-check-options` の tasks・記録 |
| `now-playing-events` | `register_gate` に渡す片付けの関数 | 終わりの片付けは、知らせ `ExitStarted` を受けて行う。門の登録は残す | design・tasks 5.1・記録 |
| `tasktray-minimize` | `SessionHooks`・`BodySystems` の読み替えの表・台本の頼み `IconifyRequested` | 下の表 | design・tasks 3.1・4.1・4.2・4.4・記録 |
| `link-context-copy` | `areka_input::hold`・`BodySystems` の側の分かれ目 | `areka_runtime::hold`・`SeatWindowsChanged` を受けて付ける | design・tasks・記録 |
| `start-menu-entry` | `main.rs` の `wire_body_after_runtime`・`BODY_SYSTEMS` | `menu/mod.rs` の `wire_runtime_menu`・`register_body` | design・tasks 4.1・記録 |
| `popup-menu-shell-look` | `SessionHooks::seriko_sink`・枠の登記の場所 | `seat_seriko`・`wire_runtime_menu` | design・記録 |
| `sstp-receive` | 着地の前の名前との対応表・`register_body_after_input`・`parse_tray_icon` の公開の範囲 | 引く名前の置き場の表・`register_body`・`pub` | design・tasks・記録 |
| `sound-canon-tags` | `body_systems.rs` の `DiscardSink`・着地を待つ記述 | 無い | design・記録 |
| `sakura-embed-directive` | `Board::admit` の置き場 | `areka-interface` の `swap_board/board.rs` | design |
| `makoto-reload-directives` | `hooks::set_shell_dir`・`GhostSession` の `runtime_mut`・`ReloadInFlight` ほか 2 つの型の置き場 | 下の表・`areka-interface/src/reload_in_flight.rs` | brief・design・tasks 4.1・4.2・5.4・記録 |
| `anim-script-control`・`desktop-change-events`・`sakura-time-directives`・`tasktray-icon-animation` | 記録の中の `body_systems.rs`・着地を待つ記述・`set_names` の置き場 | 無い・`SeatGhost::set_names` | 記録 |

検索に当たらず、直す所の無かった spec: `talk-fast-forward`・`text-reveal-keyframe`（`switch.rs` の行数だけ直した）・`text-align-shadow-canon`・`text-ruby`・`flele-music-formats`・`puppet-d3d11-draw`。

下の層から上の層へ伝えるか、置き場を替えた所:

| spec | 今の形 | 理由 |
|---|---|---|
| `tasktray-minimize` | 台本の頼みは、知らせ `LayerNotice::MinimizeAsked` を足して伝える。`areka-runtime` の `run_window_state_phase` が送り、`areka-session` の `session_notices.rs` が受けて `iconify::asked_by_script` を呼ぶ | 上の層へ伝える道は知らせである。頼みを `World` に置いて待つ形は要らない |
| `tasktray-minimize` | 型 `Iconified`・`IconifyReason`・`IconPresence` を `areka-interface/src/iconified.rs` に置く。隠すかは `areka-runtime` の `seat_hidden` が読んで決める | `areka-runtime` が読む値の型は、上の層に置けない。名前は `TooltipAvailability` と同じに席の状態を表し、上の層の機能の名前ではない（要件 1.8） |
| `makoto-reload-directives` | シェルが替わったときの付け直しは、`areka-runtime` の `makoto_reattach.rs` が、`frame/switch.rs` の `set_shell_dir` から直に呼ばれて行う。席の `MakotoControl` は `SeatGhost` から引く | `MakotoControl` は `areka-ghost` に在り、下への呼び出しで足りる。知らせで上へ伝えると、`OnShellChanged` の返事に前のシェルの DLL が使われうる |

`areka-runtime/src/frame/switch.rs` は 988 行である。行を足す未完了の spec（`overlap-offscreen-events`・`seriko-script-triggers`・`makoto-reload-directives` など）が続けて着地すると 1,000 行を超えるので、着手のときに数え直す。

別のセッションで進んでいるので直していない spec は、`keyframe-definition`・`choice-marker-styling`・`nicxlive-rs` の 3 本である。

### 16.17 着地の後の測りと確かめ（タスク 10）

- 測った日: 2026-12-31。測った版: `d2a034aee`。比べる相手は 16.1 の `before.json`（`5420cc648`）である。
- `main` から来た差は 0。`main` をもう 1 回取り込んだ（`c150b8f5b`）が、取り込んだ `main`（`51b6da6e`）の `crates/` の tree は `5420cc648` と同じ `8a039913d` である。`51b6da6e` から今の `origin/main`（`93b12462e`）までも、`crates/` と `Cargo.lock` を変えるコミットは無い。下の表の差は全部この spec による。

#### 数の前後

`cargo run -p crate-survey -- measure --baseline target/crate-survey/before.json` の要約:

| 数 | 前 | 後 | 差 | 差の中身 |
|---|---|---|---|---|
| `crates` | 45 | 46 | +1 | `areka-interface` |
| `dep_levels`（依存の段） | 9 | 10 | +1 | `areka-interface` が段 5 に入り、背骨の 4 クレートが 1 段ずつ上がった |
| `internal_deps` | 132 | 144 | +12 | `areka-interface` の依存 10、背骨の 4 クレートから `areka-interface` への依存 4、`areka-seriko` への依存を外した分 −2（`areka-input`・`areka-session`） |
| `redundant_deps` | 79 | 90 | +11 | `areka-interface` の中の 7、`areka` から `areka-interface` への 1、`areka-runtime` の 3（下の説明） |
| `reexports_prod` / `reexports_test` | 21 / 7 | 20 / 7 | −1 / 0 | `areka-session` が `SkinKind` を再公開していた 1 件が消えた |
| `reexported_items` | 29 | 28 | −1 | 同じ `SkinKind` |
| `non_owner_route_items` | 16 | 15 | −1 | 同じ `SkinKind` |
| `undecided_uses` | 29 | 28 | −1 | `boot_config_module_policy_tests.rs` の `*` の `use` が、項目を名指す形に変わった |
| `hook_bundles` / `hooks` | 10 / 41 | 4 / 4 | −6 / −37 | 下の「口の束」 |
| `test_trees` / `test_tree_lines` | 4 / 44,487 | 4 / 44,688 | 0 / +201 | 本体の `session_tests` +132・`runtime_tests` +69。クレートを足したためではなく、受け手と印を確かめるテストを足した分 |
| `src_root_files_prod` | 712 | 733 | +21 | `areka-interface` 15・`areka-runtime` 5・`areka` 4・`areka-input` −2・`areka-session` −1 |
| `src_root_files_test` | 1,446 | 1,460 | +14 | `areka-interface` 7・`areka-runtime` 5・`areka` 3・`areka-input` −1 |

増えた数のうち、依存の段と依存の行は全部 `areka-interface` を足したためである（要件 7.3）。`areka-runtime` の重複した依存の 3（`areka-ghost`・`areka-placement`・`areka-seriko`）は、前から在る行が、`areka-interface` を通しても届くようになって重複に数えられたものである。行は足していない。`src/` の直下のファイルのうち `areka-interface` でない分は、下へ移した処理（`app_exit`・`hold` など）と、本体に作った受け手のファイルである。

背骨の 4 クレートと `areka-interface`（「前 → 後」）:

| クレート | 段 | 通常の内部依存 | うち重複 | テストの内部依存 | 任意の内部依存 | 再公開（本番 / テスト） | 口 |
|---|---|---|---|---|---|---|---|
| areka | 8 → 9 | 23 → 24 | 18 → 19 | 13 → 13 | 0 → 0 | 0/0 → 0/0 | 0 → 0 |
| areka-session | 7 → 8 | 14 → 14 | 13 → 13 | 11 → 13 | 2 → 3 | 7/1 → 6/1 | 18 → 0 |
| areka-input | 6 → 7 | 12 → 12 | 11 → 11 | 8 → 10 | 0 → 0 | 1/0 → 1/0 | 5 → 0 |
| areka-runtime | 5 → 6 | 15 → 16 | 11 → 14 | 10 → 11 | 3 → 3 | 3/6 → 3/6 | 14 → 0 |
| areka-interface | 5（新設） | 10 | 7 | 4 | 0 | 0/0 | 0 |

4 クレートの通常の内部依存は 64 → 66、うち重複は 53 → 57。`Cargo.lock` に足したのは `areka-interface` の 1 つだけで、ワークスペースの外のクレートは足しておらず、版も変えていない。

`crate-survey gate` の答え（終了コード 0）: `gate: 23 limits, 0 over, 0 can be lowered, 0 not in source`

#### 口の束

| 束 | 前 | 後 |
|---|---|---|
| `SessionHooks` | 14 | 無い |
| `BodySystems` | 16 | 無い |
| `InputHooks` | 1 | 無い |
| `TooltipPort` | 4 | 無い |
| `ScopeMonitorReadSeam`・`ScopeRectReadSeam` | 1 ずつ | 本番には無い（`test-support` の下） |
| `GhostSeatForgetters`（areka-placement） | 1 | 1（上の層が自分で登録する列。形は変えない） |
| `CursorQuery`・`OutputProbe`・`BandCeiling`（wintf） | 1 ずつ | 1 ずつ（対象でない） |

対象の口 35 の置き換え先（形の番号は要件の番号・パスは `crates/` からの相対で `src/` を省く）:

| 束 | 口 | 形 | 今の物と、在る所 |
|---|---|---|---|
| `SessionHooks` | `kanade`・`seriko_sink`・`ghost_ref_name` | 2.2 | `seat_kanade`・`seat_seriko`・`seat_ref_name`（`areka-interface/seat_ghost.rs`） |
| | `ghost_folder` | 2.2 | `GhostSeatCurrent`（`areka-interface/seat_current.rs`） |
| | `set_shell_dir` | 2.2 | `SeatGhost::set_shell_dir`（`areka-interface/seat_ghost.rs`）。書く手順は `areka-runtime/frame/switch.rs` の同じ名前の関数、`layer_root` は `areka-runtime/shell_memory.rs` |
| | `set_current_balloon` | 2.2 | `GhostSeatCurrent` と `SeatGhost` を、`areka-runtime/frame/switch.rs` の同じ名前の関数が書く |
| | `record_last_skin` | 2.2 | `SeatGhost::memory_publisher`（`areka-interface/seat_ghost.rs`）と、`record_last_shell`・`record_last_balloon`（`areka-runtime/last_skin.rs`） |
| | `ghost_switch_in_flight` | 2.2 | `SwitchInFlight`（`areka-interface/switch_in_flight.rs`） |
| | `reload_skin_applied` | 2.2 | `ReloadInFlight`（`areka-interface/reload_in_flight.rs`）を、`areka-runtime/frame/switch.rs` の同じ名前の関数が読んで書く |
| | `events_withheld` | 2.2 | `withholds_events`（`areka-interface/swap_board.rs`） |
| | `seat_leaving` | 2.2 | `SeatClosing` と `seat_leaving`（`areka-interface/seat_closing.rs`） |
| | `skin_phase_ended` | 2.4 | `LayerNotice::SkinPhaseEnded`（`areka-interface/layer_notice.rs`） |
| | `scope_windows_changed` | 2.4＋2.6 | `LayerNotice::SeatWindowsChanged` と、直接呼ぶ `sync_seat_windows`（`areka-runtime/seat_hidden.rs`） |
| | `menu_open` | 2.6 | `hold::is_held`（`areka-runtime/hold.rs`） |
| `BodySystems` | `menu_poll` | 2.5 | `InputSlot::AfterBalloonLeave` ほかの組（`areka-input/input_slot.rs`）へ、本体が系を登録する |
| | `after_input` | 2.5 | `InputSlot::BeforeChoiceDrain`（同じファイル）へ、本体が系を登録する |
| | `after_char_pointer`・`after_balloon_pointer` | 2.4 | `LayerNotice::SeatWindowsChanged` |
| | `after_runtime_wired` | 2.4＋2.2 | `LayerNotice::RuntimeWired` と `LastNameWords`（`areka-interface/last_name_words.rs`） |
| | `bind_seat` | 2.4 | `LayerNotice::SeatBound` |
| | `forget_seat` | 2.5 | `GhostSeatForgetters`（`areka-placement/seat.rs`）へ、本体の機能が登録する |
| | `on_switch_end`・`on_steady` | 2.4 | `LayerNotice::SwitchEnded`・`LayerNotice::SeatSteady` |
| | `overwrite_between` | 2.3＋2.4 | `BootHold`（`areka-interface/marks.rs`）と `LayerNotice::SwitchBootHeld` |
| | `update_busy`・`install_busy` | 2.3 | `BusyMarks`（`areka-interface/marks.rs`） |
| | `cue_sinks` | 2.5 | `ScriptCueSinks`（`areka-interface/cue_sinks.rs`）へ、本体の機能が登録する |
| | `stop_reactor` | 2.7 | 本体の `areka/session_end_body.rs` が、`end_session_from`（`areka-session/session_end.rs`）の後に土台を止める |
| | `open_readme`・`open_settings` | 2.5 | 本体の受け口 `areka/window_open_cue.rs`。綴りは `classify_window_open`（`areka-session/readme/readme_cue.rs`）で読む |
| `InputHooks` | `escape` | 2.6 | `quit_app`（`areka-runtime/app_exit.rs`）を直接呼ぶ |
| `TooltipPort` | `ready` | 2.3 | `TooltipAvailability`（`areka-interface/tooltip.rs`） |
| | `show`・`hide` | 2.4 | `TooltipOrder`（同じファイル）。本体の `areka/reactor/tooltip.rs` が取り出す |
| | `progress` | 2.4 | `TooltipReport`（同じファイル）。`areka-input/tooltip_turn.rs` が取り出す |

16.3 で見つけた 3 つも残っていない。`GhostBootInputsSource` の本番の値は、関数を持たない `Production` だけである（差し替えの箱は `test-support` の下）。`ExitGates` は門の値 `Arc<WorkGate>` と名前だけの列で、関数を持たない。`wire_runtime` は `prepare_runtime` と `finish` に分かれ、起動の関数を引数で受けない（`BootRuntimeFn` は無い）。

#### 残りが無いことの検索

消えた名前の検索:

```
rg -l 'SessionHooks|BodySystems|BODY_SYSTEMS|InputHooks|TooltipPort|NO_BODY|session_hooks|body_systems_missing|input_hooks|tooltip_port|settings_open_skipped|BootRuntimeFn' crates tools doc .kiro/steering
```

当たったのは `.kiro/steering/roadmap.md` と `roadmap-history.md` の 2 つだけである。前者は棚卸の時点の測りの記録、後者は履歴なので直さない。`crates/`・`tools/`・`doc/` は 0 件。

関数を値に持つ所の検索（本番のファイルだけ。`bindings.rs` の COM の関数の表と、コメントを除いて読んだ）:

```
rg -n 'fn\(|dyn ' crates/<クレート>/src -g '!*test*' -g '!*_tests/**'
rg -n 'insert_non_send|init_non_send' （同じ範囲）
rg -n '^\s*(pub(\([^)]*\))? )?static ' （同じ範囲・`bindings.rs` を除く）
```

`Resource`・`Component`・`NonSend`・`static`・チャンネルのメッセージ・登録の列に関数を置く所を、全部仕分けた。下の層が、上の層の関数を持つ所は 0 件である。

| 所 | 持つ関数 | 仕分け |
|---|---|---|
| `ScriptCueSinks`（`areka-interface/cue_sinks.rs`）と、起動が作る受け口の列（`areka-session/runtime_boot.rs`・`areka-runtime/scope_cue.rs` の `ScopeGate`） | `Box<dyn BootCueSink>` | 除かれる（2.9・6.1）。登録が 0 件でも起動は進む |
| `GhostSeatForgetters`（`areka-placement/seat.rs`） | `fn(&mut World, GhostSeatId)` | 除かれる（2.9） |
| `areka-input` の `MouseWiring` | `now_ms`・`hover_ms`・`buttons_held` | 同じ層。`areka-input` が自分の関数を据える |
| `areka-input` の `RegionSource::Mock` | 当たりの写像 | テスト専用の値。本番は `Presenter` を使い、関数を持たない |
| `areka-runtime` の `TalkClock` | 時刻の読み口 | 同じ層と、下のクレート（`dola::now`） |
| `areka-runtime` の `ScopeBuilder`・`ShellLocator` の `ResolveRoots`・`StrictJudges` | 資産の組み立て・根の決め・字面の判定 | 同じ層が作る。`StrictJudges` は下の `areka-sakura` へ渡す |
| `areka-session` の `PreparedWindows::spawn` | 窓を作る閉包 | 同じ層が作り、下の wintf の作業プールへ渡す |
| `areka-session` の `MonitorOfRectFn`・`WindowRectFn` | OS の読み取り | 同じ層。sylphya（下のクレート）へ登録する読み手が持つ |
| `areka-session` の `ghost_swap/gate.rs` の門 | `Box<dyn TalkGate>` | 同じ層が作り、下の `areka-ghost` へ渡す |
| `areka-session` の `GhostBootInputsSource::Replaced`・`ScopeMonitorReadSeam`・`ScopeRectReadSeam` | 差し替え | `test-support` の下だけ（2.12） |
| `areka` の `write_queue`・`mcp`（`Job`・`Reader`・`Work`・`Poll`）・`menu`（`Supplier`・`MenuAction`・`ToScreen`・`SpawnWin32`）・`install/fetch_url.rs`・`update/worker.rs`・`os_notification` | 本体の仕事・メニューの項目・通信の作り口 | 同じ層。本体の中だけで据えて呼ぶ |
| `OnCloseRequest`・`OnSessionEnd`・`OnPointerPressed`・`OnDragStart`・`OnKeyDown`・`OnFilesDropped`・`OnIconicThumbnail` など | 窓の受け手 | wintf の口（範囲の外） |

- 関数の引数で受けて、その呼び出しの中で呼ぶだけの物（`PrepareGhost`・`pick`・`in_flight`・`observe` など）は、どこにも据えないので数えない。`PrepareGhost` と `pick` に本体が渡すのは、`areka-session` の `writable_ghost` と `pick_index` である。
- `static` に関数を置く所は無い。
- 関数を値に持つ行で、前の版に無くて今在るものは、`ScriptCueSinks` と、`GhostBootInputsSource` の差し替え（`test-support` の下）と、本体の受け口 `window_open_cue.rs` の 3 つだけである（`git diff -U0 51b6da6e HEAD -- crates` の足した行で確かめた）。
- 上の層が自分で登録する列は 3 つで、知らせの送り口の列 `LayerNoticeSubscribers`（`Sender` の列で、関数を持たない）・受け口の列 `ScriptCueSinks`・席の消し方の列 `GhostSeatForgetters` である。

#### 知らせの送り手と受け手

`LayerNotice` の 8 変種は、どれも送り手と受け手を持つ。受け手の登録（`subscribe`）は 10 か所で、どれも送られる変種を受ける。

| 変種 | 送る所 | 受ける所 |
|---|---|---|
| `SkinPhaseEnded` | `areka-runtime/frame/switch.rs` | `areka-session/session_notices.rs` |
| `SeatWindowsChanged` | `areka-runtime/frame/scope_add.rs`・`areka-session/ghost_session.rs` | `areka-input/seat_route.rs`・`areka-session/session_notices.rs`・本体の `file_drop.rs`・`menu/shortcut.rs`・`menu/mod.rs` |
| `RuntimeWired` | `areka-session/ghost_session_runtime.rs` | 本体の `menu/mod.rs` |
| `SeatBound` | `areka-session/ghost_seats.rs` | 本体の `seat_cues.rs`・`menu/mod.rs` |
| `SwitchEnded` | `areka-session/ghost_switch_notice.rs`（2 か所） | 本体の `desk_notices.rs` |
| `SeatSteady` | `areka-session/ghost_switch_notice.rs` | 本体の `desk_notices.rs` |
| `SwitchBootHeld` | `areka-session/ghost_switch_between.rs` | 本体の `install/mod.rs` |
| `ExitStarted` | `areka-session/exit_wait.rs` | 本体の `install/mod.rs`・`update/mod.rs`・`os_notification/mod.rs` |

ツールチップの線も両端が在る。`TooltipOrder` は `areka-input/tooltip_turn.rs` が 3 変種（`Show`・`Hide`・`Declined`）を送り、本体の `reactor/tooltip.rs` が 3 つとも受ける。`TooltipReport` は本体の `reactor/tooltip.rs` が送り、`areka-input/tooltip_turn.rs` が受ける。

#### 組み立て

| コマンド | 終了コード | `bindings.rs` の外の警告 |
|---|---|---|
| `cargo check --workspace --all-targets`（例も組む） | 0 | 0 |
| 同じ物に `--features areka-session/test-support,areka-runtime/test-support,areka-input/test-support` | 0 | 0 |
| `cargo check -p areka` | 0 | 0 |
| `cargo clippy --workspace --all-targets --no-deps` | 0 | 179 か所。このブランチが書いた行に当たるのは 7 か所で、どれも前の版の同じ行に在った指摘である（`session_for_test(&world)` を `ghost_for_test(&world)` に替えた 6 か所と、移したファイル `app_exit_seat_tests.rs` の型 1 つ）。新しい指摘は 0 |
| `cargo fmt --all -- --check` | 0 | — |

`bindings.rs` の警告（使っていない生成物）は、この spec の前から在る。

#### テスト

このブランチが触ったクレートは `areka`・`areka-session`・`areka-runtime`・`areka-input`・`areka-interface`・`areka-placement`・`areka-ghost`・`wintf`（コメント 1 行）・`real-run-kit`・`crate-survey` で、`ukadoc-survey` も加えて回した。全体テストは回していない（`/kiro-complete` で 1 回）。

独立した部分に分けて、同時に 5 つまでのプロセスで 1 回ずつ回した。本体のテストの実行ファイルは 4 つに分け、足した数が全部の数（2,467）と同じことを確かめた。

| クレート | 通った | 赤 | 飛ばした（`#[ignore]`） |
|---|---|---|---|
| areka | 2,704 | 2 | 21 |
| areka-session | 1,206 | 0 | 5 |
| areka-runtime | 2,009 | 0 | 3 |
| areka-input | 460 | 0 | 0 |
| areka-interface | 82 | 0 | 0 |
| areka-placement | 1,657 | 0 | 0 |
| areka-ghost | 515 | 0 | 0 |
| wintf | 2,504 | 0 | 52 |
| real-run-kit | 94 | 0 | 0 |
| crate-survey | 353 | 0 | 0 |
| ukadoc-survey | 636 | 0 | 0 |

文書コメントの例（`cargo test --doc`）も、ライブラリを持つ 10 クレートで赤 0。飛ばした `gui_` のテストと、環境変数で有効にする実機の走りは回していない。

赤の 2 本は、揺れが知られている `alloc_talk` の組（`alloc-talk-cage-flakes` の brief）である。1 本だけで 1 回ずつ回し直すと、2 本とも緑だった。

| テスト（`alloc_talk_shiori_tests`） | 並べた走り | 1 本だけの走り |
|---|---|---|
| `a_second_emo2_talk_through_shiori_leaves_no_live_bytes` | 赤。残り −32（期待 0。確保 3,811 回・解放 3,811 回） | 緑（0） |
| `one_allocation_carried_out_of_the_second_talk_through_shiori_turns_its_cage_red` | 赤。残り −124（期待 40。確保 891 回・解放 895 回） | 緑（40） |

2 本目の差 −164（回数の差 4）は、brief の表の `real-run-parts` の行と同じ大きさである。1 本目は回数が同じで量だけが違い、`script-impact-tiers` の行と同じ形だが、32 という大きさは brief に無い。どちらも負で、残った確保は無い。原因は確かめていない。

書いてあるテストの数（`#[test]` の数（`#[tokio::test]` を含む）。同じ数え方で前後を数えた）:

| クレート | 前 | 後 | 差 |
|---|---|---|---|
| areka | 2,655 | 2,701 | +46 |
| areka-session | 1,270 | 1,211 | −59 |
| areka-runtime | 1,978 | 2,015 | +37 |
| areka-input | 465 | 460 | −5 |
| areka-interface | 0 | 82 | +82 |
| ほかの全部のクレート | 変わらない | 変わらない | 0 |
| 合計 | 24,496 | 24,597 | +101 |

`git` の `51b6da6e` と `HEAD` の全部の `#[test]` の名前と場所を比べた。

- 前に在って、同じファイルの同じ名前では無くなったテストは 131。うち 89 は、同じ名前で別のファイルに在る。残りの 42 は、名前が無くなった。
- 42 のうち 33 は、名前を替えたか、同じことを確かめる別のテストに置き換えた。9 は消した: `menu_open_hook_is_true_only_while_the_menu_gate_is_closed`・`escape_without_hooks_logs_and_still_requests_exit`・`menu_poll_and_after_input_sit_in_the_registration_order`・`window_slots_sit_between_the_input_attachments`・`no_body_open_settings_only_records_a_debug_line`・`no_body_open_readme_hands_the_file_to_the_opener`・`register_systems_installs_body_systems`・`missing_body_systems_logs_and_answers_idle`・`begin_close_runs_registered_cleanup`。どれも 16.9 に理由が在る。
- 16.9 に書いていなかったのは、名前を替えた 1 本（`hook_before_input_wiring_and_repeated_calls_are_harmless`）だけだったので、16.9 に行を足した。
- 新しい名前のテストは 143。

同じ名前のままファイルだけを移したテスト（中の変更は、型の道と `EXPECTED_TARGET` の確かめの追加だけ）は、16.9 に 1 本ずつは書いていない:

| 前 | 後 | 数 |
|---|---|---|
| `areka-input/hold_tests.rs` | `areka-runtime/hold_tests.rs` | 9 |
| `areka-session/app_exit_tests.rs`・`app_exit_seat_tests.rs` の一部 | `areka-runtime` の同じ名前のファイル | 8・4 |
| `areka-session/ghost_swap/board_{answer,handover,mode,occupancy,order,seat}_tests.rs` | `areka-interface/swap_board/` の同じ名前のファイル | 60 |
| `areka-session/ghost_swap/windows_tests.rs` の `seat_without_a_gate_is_never_hidden` | `areka-runtime/seat_hidden_tests.rs`（記録の確かめを足した） | 1 |
| `areka-session/hooks_scope_windows_tests.rs` | `areka-session/session_notices_tests.rs` | 2 |

残りの 5 本（`names_tests.rs`・`body_systems_tests.rs`・`seat_closing_taskbar_tests.rs`・`session_end_tests.rs` から移した物）は 16.9 に在る。

#### 記録と SHIORI のイベントの順

テストの本体の比べ: 空白とコメントを除いて前後を比べると、前に在った 24,496 のうち 24,175 は同じ、278 は変わり、43 は名前が無くなったか対が 1 つに決まらない。変わった 278 のうち、確かめる行か文字列に差が在るのは 46 で、全部読んだ。期待する値を緩めたものは無い。差は、型の道と組み立て方、16.9 に書いた確かめの置き換え、系の数の 2 か所（`the_registration_lands_the_frame_system_in_update_only` の `Update` 1 → 3・`FrameFinalize` 6 → 7。知らせの取り出しの系が増えた分）である。テストの支えの中の確かめも比べ、減ったものは無い。

記録の比べ: `areka`・`areka-session`・`areka-runtime`・`areka-input`・`areka-interface`・`areka-ghost`・`areka-placement` の本番のソースの記録のマクロを全部取り出し、水準・出所（`target:` の指定か、モジュールの道）・文字列の組を前後で比べた（1,663 → 1,666）。文か出所が変わった記録は 0 である。

| 差 | 記録 |
|---|---|
| 消えた 4 | `session_hooks_missing`・`body_systems_missing`・`input_hooks_missing`・`settings_open_skipped`（要件 5.5） |
| 同じ文と同じ出所で、書く所が 2 か所になった 3 | `install_overwrite_skipped`・`readme_requests_dropped`・`readme_cue_send_failed`。処理を 2 つの層に分けた分 |
| 足した 4 | `layer_notice_drain_not_settled`・`layer_notice_left_undrained`・`seat_tables_disagree`・`seat_cue_no_boot_key`。どれも結線の誤りの時だけ出る `error!` で、正しく動いている間は出ない |

記録の文か出所を固定するテストのうち、置き場が動いた記録に関わる物:

- `areka` の `every_rule_target_names_a_module_or_literal_that_exists`（種別の決まりが名指す出所が在る。変更なし）と、`areka-session` の `module_paths_of_session_types_classify_to_expected_kinds`（出所から `get_log` の種別を決める。型が降りた 3 つは、型から道を作らずに、前と同じ出所の文字列で書く。期待する種別は同じ）
- `real-run-kit` の `relied_targets_name_the_modules_that_emit_the_relied_lines`（実機の走りの道具が頼る行の出所。移した行に `target:` の指定が在ることまで見る形に強めた）
- `areka-runtime` の `app_exit_tests.rs` の `quit_app_keeps_the_first_origin_and_logs_the_second_as_again` と `close_windows_for_restart_closes_all_windows_without_requesting_exit`（出所 `areka_session::app_exit` の確かめを足した）、`seat_hidden_tests.rs` の `seat_without_a_gate_is_never_hidden`（出所 `areka_session::ghost_swap::windows` の確かめを足した）

SHIORI へ送るイベントの順を固定するテスト。`areka-kanade` のテストと、`areka/runtime_tests/spine_conformance*.rs` は、このブランチで 1 行も変えていない。

| 場面 | テスト | このブランチの変更 |
|---|---|---|
| 起動から終了までの一周 | `conformance_lap_walks_every_stage_to_its_completion` | 無い |
| ゴーストの呼び出し | `a_raised_call_reaches_the_called_seat_then_the_caller_then_the_others_in_order`・`a_called_seat_tells_the_caller_first_then_the_others_in_boot_order` | 無い |
| ほかのゴーストへの通知 | `notices_go_to_each_recipient_as_get_in_boot_order`・`missing_204_and_delivered_make_one_failure_event_in_written_order` | 無い |
| 1 体の終了 | `a_handshake_tells_the_rest_with_the_farewell_before_the_seat_is_unseated` | 無い |
| 全部の終了 | `each_seat_gets_on_close_all_then_on_close_in_order_and_the_mark_is_cleared` | 後始末を呼ぶ関数の名前だけ |
| シェルの切替・SHIORI の読み直し | `menu_shell_request_raises_on_shell_changing_with_the_current_shell_as_ref1`・`shiori_reload_raises_on_destroy_and_reached_reserves_the_switch` | 無い |
| 更新と、その後の切替 | `a_changed_round_reaches_shiori_in_order_and_reboots_the_same_ghost_with_the_tail`・`a_reload_of_the_running_ghost_boots_with_the_tail_head_and_sends_the_rest_after_the_switch` | 前者は送り手の取り出し方だけ。後者は無い |

要件 5.13 と 5.14 の、変わる動きの確かめは 16.11 と 16.7 に在る。5.14 を固定するテストは `crates/areka-session/src/reload_skin_tests.rs` の `the_next_step_starts_in_the_cycle_whose_frame_phase_ends` である。
