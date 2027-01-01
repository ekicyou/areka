# ギャップ分析: spine-gpu-device-release

調べた日: 2027-01-01。調べた `main`: d206c1c90。コードを読んだだけで、ビルドも走りもしていない。測った数はすべて `brief.md` の最後の節から引いた。要件はまだ承認されていない。

行番号は上のコミットの物である。クレートの名前から始まる道は `crates/` の下を指す。

## 1. 要点

- 足場の直しは小さい。`shutdown_bounded` で送信端が全部落ちた後に UI のループを 1 回回せば、受け取りの仕事は終わる。仕事の `JoinHandle` は future なので、回した後に 1 回 poll すれば、終わらなかったことも分かる。
- 仕事を取り消す直し方（`areka-actor`・実行器）だけでは足りない。使っている `async-task` は、取り消した仕事を捨てるときも実行器へ 1 回積む。ループを回さなければ捨てられない。
- 足場のほかに、コードの上で装置を残すテストの支えが 5 つある。`LapRig`・`GpuRig`・`same_script_test_support.rs` の `Frontend`・`link_press_balloon_tests.rs` の `Rig`・`areka-emo-text` の `actor_lookahead_tests.rs` の `Rig` である。`LapRig` と `GpuRig` は `spawn_emo_text` を直に呼ばず、本番の `prepare_runtime` を通して起こす。名前の検索だけでは見つからない。
- 本番のゴーストの切り替えは、コードの上では漏れない。終了では仕事が残るが、待つ所が無いので終了は止まらない。どちらも測っていない。
- `keyframe-script-control` を待つファイルの上の理由は在る（`CueSinkSources` に欄を足すので、足場のファイルの 562 行目の組み立ても直る）。この spec が直す 741〜788 行とは離れている。

## 2. 今の形

### 仕事が残る仕組み

1. `spawn_emo_text` は `areka_actor::spawn_ui` を呼び、`Rc<RefCell<TextLayerRuntime>>` を持つ受け手を渡す（`areka-emo-text/src/actor.rs:746-749`）。
2. `spawn_ui` の仕事が終わる道は 2 つだけである。受け手が `Break` を返すか、送信端が全部落ちるか（`areka-actor/src/ui.rs` の `spawn_ui`）。文字の層では、`EmoTextSink::close()` が送る `TextMsg::Close` が `Break` になる（`areka-emo-text/src/sink.rs:119`）。
3. どちらの道でも、仕事を進めるのは実行器の窓へ投函されたメッセージである（`wintf-winmsg-executor/src/lib.rs` の `spawn_unchecked_lifetime` と `EXECUTOR_WINDOW`）。ループを回さなければ、仕事は進まない。
4. `JoinHandle` を捨てると仕事は切り離される（同ファイルの `Drop for JoinHandle`）。止まりはしない。

装置を握るのは `TextLayerRuntime` の `surfaces`（場所ごとの `ActorRender`）である。字を描いたときに初めて作られる（`areka-emo-text/src/actor.rs:276`）。

### 送信端は `shutdown_bounded` で全部落ちるか

落ちる。足場の `EmoTextSink` は次の 2 か所にしか渡らない。

| 送信端 | 渡す所（`areka-session/src/spine_harness_test_support.rs`） | 落ちる所 |
|---|---|---|
| 主のトークの受け口 | 582 行目の `Box::new(emo_text_sink)` | dispatcher のスレッドの終わり |
| パラレルの流れの受け口 | 562 行目の `parallel_sinks`（中で `for_parallel()` の複製を作る。`areka-session/src/runtime_boot.rs:133`） | 同上 |

`GhostRuntime::shutdown` は dispatcher の join を待ってから戻る（`areka-ghost/src/runtime.rs:398`）。`shutdown_bounded` はこれを最初に呼ぶ。したがって、741 行目からの手順のうち、`ghost.shutdown` より後ならどこで回しても仕事は終わる。

装置まで放すには、`drop(wiring)`（780 行目）・`drop(world)`・`drop(runtime)` の後で回すのが分かりやすい。許可を返す `drop(gpu)`（787 行目）より前に回せば、Requirement 1 の 4 の順も満たす。`brief.md` の実測（回した後の D2D が 1）とも合う。

呼び手が `SeatChoices::extra_sinks` に文字の受け口の複製を入れると、この前提は崩れる。今の呼び手には無い。

### 足場をほどいて使うテスト

| ファイル | 片付け | ループを回すことの影響 |
|---|---|---|
| `areka-session/src/spine_tests/alloc_idle_tests.rs`（352 行でほどき、430 行で組み直す） | 最後に `shutdown_bounded` を呼ぶ | 無い。数える区間は `window_with_sites` の中だけで、片付けは区間の外である |
| `areka/src/talk_alloc_tests/alloc_talk_test_support.rs`（394 行でほどき、749 行からの `shutdown` で組み直す） | 同上 | 無い。750 行目で数えを止めてから片付ける |

手で片付けをくり返すコードは無い。どちらも `shutdown_bounded` を通るので、直しは 1 か所で済む。足場の欄を増やすと、この 2 か所の組み立ても直すことになる。

## 3. 直す場所の案

### 案 A: 足場の片付けでループを回し、仕事の終わりを確かめる

`shutdown_bounded` の `drop(text_pump)` の代わりに、`pump_until_idle()`（`areka-runtime/src/spine.rs:340`）を呼び、続けて `text_pump` を 1 回 poll する。終わっていなければ記録を残して panic する。「回して poll する」手順は、ほかの支えも使えるように `areka-runtime` の `spine` へ小さな関数として置ける。ただし `areka-emo-text` は `areka-runtime` の下の層なので、そこからは引けない（自分の `pump_until_idle` を `src/actor_test_support.rs:83` に持つ）。

- ✅ 本番のコードに触らない。要る部品は全部在る。
- ✅ 待ち続けない。`pump_until_idle` は積まれた伝言が尽きたら抜ける（Requirement 1 の 5）。
- ❌ 足場を通らない支え（4 章）は、別に直す。
- 注意: `block_on(text_pump)` は使えない。送信端が 1 つ残ると戻らない。
- 注意: 実行器の `poll_ready` は非公開である。`std::task::Waker::noop()` で同じことを書ける。

送信端が残っていても終わらせる変形もある。足場が `EmoTextSink` の複製を 1 つ持ち、片付けで `close()` を呼んでから回す。ただし、送信端の落とし忘れをテストが見逃すようになる。

### 案 B: `spawn_ui` か `JoinHandle` に取り消しを足す

- `async-task` 4.7.1 の `set_canceled` は、止まっている仕事を「future を実行器に捨てさせるため」もう 1 回積む（同クレートの `src/task.rs:183-228`）。つまり、取り消してもループを回す必要が残る。
- `JoinHandle` を捨てたら取り消す形へ変えると、手を放して仕事を続けさせている本番（`areka-runtime/src/lib.rs:542` の `_emo_text_join`）が壊れる。
- 公開クレートの口が増える。案 A に足して得る物は、送信端が残るときの打ち切りだけである。

### 案 C: スレッドの終わりに実行器が残りを捨てる

- 実行器の窓はスレッドローカルに在り、スレッドの終わりに `DestroyWindow` される（`wintf-winmsg-executor/src/util/window.rs:69`）。積まれたメッセージはそのとき失われ、`lparam` の中の仕事は漏れる。捨てる処理を足す場所は在る。
- ❌ スレッドローカルの後始末は、テストの本体が戻った後に走る。装置は許可を返した後に放されるので、Requirement 1 の 1 と 4 を満たせない。
- ❌ スレッドの後始末の中で COM と D2D を放すと、ほかのスレッドローカルが先に消えている場合や、ローダーの錠を取ったまま描画ドライバーを呼ぶ場合がある。止まる危険は測らないと分からない。
- ❌ 本番の実行器が変わる。

### 案 D: 装置の許可を返すときにループを回す

`GpuPermit` の `Drop`（`areka-runtime/src/spine_wait.rs:702`）の頭で `pump_until_idle()` を呼ぶ。許可は「装置より後に捨てる」決まりで、`LapRig`・`GpuRig`・`link_press_balloon_tests.rs` の `Rig` は最後の欄に置いている。許可を使う支えには、1 か所の直しで効く。

- ✅ 変更が一番少ない。今後、許可を使う支えにも効く。
- ❌ 終わらなかった仕事を見つける手が無い（`JoinHandle` を持たない）。Requirement 1 の 5 は別に要る。
- ❌ 許可の役目が増える。許可の「仕組み」の見直しは範囲外と書いてあるので、当たるかどうかの判断が要る。
- ❌ 巻き戻りの途中でも回る。受け手が panic すると二重の panic になり、プロセスが落ちる。`std::thread::panicking()` のときは回さない、などの手当てが要る。
- ❌ `areka-emo-text` のテストは許可を使わないので効かない。`actor_lookahead_tests.rs` の `Rig` は別に直すことになる。

### 比べ

| | 本番に触る | 仕事の残りを見つける | ほかの支えに効く | 装置 → 許可の順 |
|---|---|---|---|---|
| A | しない | できる | 支えごとに 1 行 | 守れる |
| B | する | できる | 支えごとに直す | ループも回せば守れる |
| C | する | できない | 効く | 守れない |
| D | しない | できない | 許可を使う物だけ | 守れる |

足場は案 A が要件に合う。ほかの支えは、案 A の関数を支えごとに呼ぶ形と、案 D の形から選べる。

支えごとに呼ぶ形では、呼ぶ時点で `World` と送信端が落ちている必要がある。`impl Drop` は欄より先に走るので、支えの型へ `Drop` を足すだけでは早すぎる。「捨てるときにループを回すだけの小さな型」を、装置と送信端の欄の後・許可の欄の前に置けば、順が合う。送信端をテストの側の変数が持っている場合（`actor_lookahead_tests.rs` の `Talk` は受け口の複製を持つ）は、その変数が `Rig` より先に落ちることも確かめる。

## 4. ほかの呼び手の表

「回す」は、最後の送信端が落ちるか `close()` が呼ばれた後に、同じスレッドでループを回すことを指す。判定はコードを読んだ結果で、測っていない。

### GPU の装置で描く物

| ファイル | 起こし方 | 回すか | 判定 |
|---|---|---|---|
| `areka-session/src/spine_harness_test_support.rs`（足場） | `spawn_emo_text` | 回さない | **残る**（実測あり） |
| `areka-session/src/shell_balloon_switch_session_lap_test_support.rs`（`LapRig`。使うのは `areka-session` の 3 ファイルと、本体の `body_switch_tests/shell_balloon_switch_session_update_tests.rs`） | `boot_ghost` → `prepare_runtime` | 走りの途中だけ。最後の `rig.shutdown()` の後は回さない | **残る見込み・要計測** |
| `areka/src/mcp/dump_surface_gpu_test_support.rs`（`GpuRig`。使うのは `mcp/` の 4 ファイルと `settings/answer_order_gpu_tests.rs`） | 同上 | 同上（340 行目の `shutdown`） | **残る見込み・要計測** |
| `areka-runtime/src/same_script_test_support.rs`（`Frontend`）のうち、`drawn()` を呼ぶ `receivers_follow_tests.rs:458` の 1 本 | `spawn_emo_text`（243 行）と `another_text_sink`（294 行） | 回さない | **残る見込み・要計測**（1 本の中で `Frontend` を 3 回作る） |
| `Frontend` を使うほかのテスト（`receivers_follow_tests.rs`・`same_script_append_tests.rs`・`same_script_everywhere_tests.rs`） | 同上 | 回さない | 仕事は残る。文字の相（`run_text_phase`）を回さないので、装置は握らない見込み。要計測 |
| `areka-input/src/link_press_balloon_tests.rs`（`Rig`・12 本） | `spawn_emo_text`（55 行） | 回さない | **残る見込み・要計測**（`gpu_balloon_world` が `present_frame` で描く。`balloon_test_support.rs:356`） |
| `areka-input/src/balloon_choice_settle_tests.rs` の最後の 1 本 | `spawn_emo_text`（37 行） | 回さない | **残る見込み・要計測**（185 行で `gpu_balloon_world` へ渡して描く。設計の検証で見つけた） |
| `areka-emo-text/src/actor_lookahead_tests.rs`（`Rig`）のうち、世界を `com_world()`（実 GPU）へ差し替えて `present_frame` で描く 3 ファイル: `actor_choice_marker_tests.rs`（9 本。`c2eb114ce` から、同じ `Scene` を使う子のファイル `actor_anchor_marker_tests.rs` と `actor_anchor_marker_pixels_tests.rs` が加わった）・`actor_reveal_motion_margin_tests.rs`（12 本）・`actor_typeset_choice_tests.rs`（6 本） | `spawn_emo_text` | 台本の途中だけ。`Rig` と `Talk` が落ちた後は回さない | **残る見込み・要計測**。描かないテストも中に在る |
| `areka-emo-text/tests/attach_wiring_test.rs`・`draw_readback_test.rs`（2 本）・`typeset_drop_space_readback_test.rs`・`viewbox_scroll_test.rs` | `spawn_emo_text` | **`close()` の後に回す** | 残らない。途中で失敗したときだけ残る |

`areka-emo-text` のほかの GPU のテストは、仕事を起こさずに `TextLayerRuntime` を直に使う。`actor_fade_tests.rs` と `actor_reveal_motion_tests.rs` は `Rig` も使うが、描くテストでは `Rig` でなく別の `TextLayerRuntime` を使う。どちらにもこの形の漏れは無い。

### GPU の装置で描かない物

| ファイル | 回すか | 仕事が残るか |
|---|---|---|
| `areka-emo-text/src/actor_runtime_frame_tests.rs`（3 か所） | `close()` か送信端の落ちの後に回す | 残らない（`Rc::strong_count` が 1 になることまで見ている） |
| `areka-emo-text/tests/pipeline_test.rs` | 同上 | 残らない |
| `areka-emo-text/src/actor_lookahead_tests.rs`（`Rig`）を GPU 無しで使うテスト・`actor_tests.rs`・`sink_probe_tests.rs`・`sink_parallel_tests.rs`・`sink_talk_end_tests.rs` | 最後には回さない | 残る |
| `areka-emo-text/src/actor_test_support.rs:544`・`src/sink.rs:324` | テストによる | 一部で残る |
| `areka-input/src/balloon_choice_settle_tests.rs` の GPU を使わないテスト | 回さない | 残る |
| `areka-runtime/src/frame_receiver_wake_tests.rs`（4 か所）・`receivers_follow_tests.rs` と `receivers_follow_place_tests.rs` の `TextOnly` | 最後には回さない | 残る |
| `areka-runtime/src/frame_text_advance_tests.rs`・`strict_judges_tests.rs` | `strict_judges_tests.rs` は送信端の落ちの後に回す。`frame_text_advance_tests.rs` の `queue_text` は送信端が関数の終わりまで生きるので、回した後に落ちる | 前者は残る。後者は残らない |
| `areka-runtime/src/wire_tests.rs`（`prepare_runtime`） | 回さない | 残る |
| `areka-session/src/runtime_boot_tests.rs`・`runtime_boot_consumer_ledger_tests.rs` | 一部だけ回す（`runtime_boot_parallel_tests.rs` の `stopped_rig` は `close()` の後に回す） | 大半で残る |
| `areka-session/src/strict_replay_test_support.rs` | 送信端の落ちの後に回す | 残らない |
| `SwitchRig`（`ghost_switch_test_support.rs`）を GPU 無しで使うテスト | 回さない | 残る。数が多い |
| `areka-actor/tests/toy_ui_pump_test.rs`・`ui_span_test.rs` | 実行器の挙動のテスト。文字の層は無い | 対象外 |

GPU の装置を作るテストはほかにもある（`frame_attach_tests.rs` など）。受け取りの仕事は起こさないので、この形の漏れは無い。

## 5. 本番の片付け

### ゴーストの切り替え

1. `take_down`（`areka-session/src/ghost_switch_boot.rs:327`）がセッションを取り出し、`shutdown` を呼ぶ。
2. `detach_for_reap`（`ghost_session_handle.rs:166`）が戻るときに、受け口の束 `seated.sinks` が UI スレッドで落ちる。中に文字の送信端が 1 つ在る。
3. 続く `SessionRemains::finish` が実行系を降ろし、dispatcher の join を待つ。残りの送信端もここで落ちる。
4. 前のゴーストの `RuntimeWiring` は席の表に残っている。次のゴーストを据える `put_session`（`ghost_seats.rs:238`）が入れ替えたときに落ちる。1 体だけを閉じるときは、`unseat` の中の `forget_in_seat_map::<RuntimeWiring>`（同 323 行の登録）で落ちる。
5. 閉じる席の後始末は背景のスレッドで走る（`seat_closing.rs:460`）。送信端が背景で落ちても、起こしのメッセージは UI スレッドの窓へ投函される。
6. UI のループは回り続けるので（`wintf/src/runtime/mod.rs:374` の `block_on`）、次に回ったときに仕事が終わり、`Rc` の最後の 1 つが落ちる。

本番で `TextLayerRuntime` の `Rc` を長く持つのは、`RuntimeWiring`（`areka-runtime/src/frame/wiring.rs:109`）と受け取りの仕事の 2 つだけである。ほかの複製は、関数の中で使い終わる。

SHIORI だけの読み直しは、束も仕事も使い回す（`ghost_session_runtime.rs:204` の `sink_sources().cloned()` は関数の中で落ちる）。仕事の数は増えない。

### アプリの終了

- `app.run()` が戻った後に `shutdown_all_seats` を呼ぶ（`areka/src/main.rs:323`・`374`）。その後にループを回す所は無い。残っている席の仕事と描画資源は、プロセスの終わりまで残る。
- 終了が止まる理由は、コードの上では見つからない。本番は `_emo_text_join` を `prepare_runtime` の中で捨てていて、仕事の終わりを待つ所が無い。

### 分かったことと、測る必要があること

| 点 | コードで言えること | 測ること |
|---|---|---|
| 切り替えの後に仕事が終わる | 送信端が全部落ち、ループも回り続ける | 前の `TextLayerRuntime` が本当に落ちるか |
| 切り替えで D2D の参照が増えない | 握る物は上の 2 つだけ | 切り替えの回数ごとの D2D の参照の数 |
| 終了が止まらない | 待つ所が無い | 終了の所要と、プロセスが残らないこと |

### 切り替えを窓なしで測れるか

今のテストには、D2D の参照を数える物は無い。組み合わせに使える部品は在る。

- `SwitchRig`（GPU 無し）は、本番の `boot_ghost` と切り替えの手順（`take_down`・`boot_into`）を通す。ただし、ループを回さない。
- `LapRig` は `SwitchRig` に実 GPU と偽の窓を足し、フレームごとに `pump_messages` でループを回す。今はシェルとバルーンの切り替えに使っている。

`LapRig` の形で A → B → A とゴーストを切り替え、同じ状態に落ち着いた時点で D2D の参照を比べれば、窓を出さずに測れる見込みである。切り替えで新しく生える窓へ偽の `WindowHandle` と `DPI` を付け直す手間（今は `spawn_windows` が最初の 1 回だけ付ける）は、確かめていない。仕事の終わりだけなら、`RuntimeWiring::runtime()` の `Rc` から `Weak` を取り、切り替えの後に `upgrade()` が `None` になることで見られる。

生きているゴーストが装置を使うので、切り替えの後の参照は 1 にならない。くり返しの前後で比べる。

## 6. 要件と今のコードの対応

| 要件 | 在る物 | 足りない物 |
|---|---|---|
| 1 の 1〜4 | `pump_until_idle`・片付けの順 | 【不足】片付けで回す 1 段 |
| 1 の 5 | `JoinHandle` が future | 【不足】終わりの確かめと記録 |
| 1 の 6 | `brief.md` の走りの結果 | 【不足】くり返しの走りの手順。ほかのテストの装置が混ざらないよう、1 本だけを走らせる |
| 2 | 足場・`GraphicsCore::d2d_device()` | 【不足】参照を数える関数（3 つのクレートから引ける物は無い。先例は `areka-emo-text/src/viewbox_draw_pictures_tests.rs` の `holders`）とテスト |
| 3 | 4 章の表 | 【不明】「残る見込み」の 5 つの支えの実測と直し |
| 4 | `SwitchRig`・`LapRig` | 【不明】切り替えの実測 |
| 5 | `full-test-speedup` の記録では、`areka-session` は 358 秒 | 【不足】最大のスレッドの数とメモリを採る手順。10 分に収まる見込み |
| 6 | 今のテスト | 【制約】許可の数（4）と実 GPU は変えない |

参照の数は、COM の `Release` の戻り値で読める。数える関数には `unsafe` が要るので、`// SAFETY:` を書く。

数えるために装置の複製を持つと、その間は装置が生きる。足場の外で片付けの後に数えると、複製を捨てるまで、許可を返した後も装置が残る。足場の中で許可を返す前に数えれば、この重なりは無い。

## 7. ほかの spec との重なり

| spec | 重なる所 | 程度 |
|---|---|---|
| `keyframe-script-control`（実装の順 19・この spec の待つ相手） | `CueSinkSources` に欄を足す（設計 251 行）。足場のファイルの 562 行目、`runtime_boot_tests.rs:81`、`runtime_boot_consumer_ledger_tests.rs:71` の組み立ても直ることになる。`areka-runtime/src/lib.rs` と `areka-session/src/ghost_session_runtime.rs` も触る | 同じファイル・離れた行。下に書く |
| `range-choice-tag`（28・この spec を待つ） | 設計は移る前の `runtime_tests/spine.rs` へのテストの登録と `areka-emo-text/src/actor.rs` を挙げる | 小さい。今の登録先は `areka-session/src/spine_tests/mod.rs` である |
| `balloon-font-file`（31・この spec を待つ） | 足場の `BootAssets` のほどきと組み立て、`areka-input/src/balloon_test_support.rs`、`areka-runtime/src/lib.rs` | 同じファイル・離れた行 |
| `alloc-talk-cage-flakes`（16） | `alloc_talk_test_support.rs`。区間の境の待ちを触る見込み | この spec は `shutdown_bounded` の中だけを直すので、ファイルは重ならない |
| `areka-test-parallel-flakes`（18） | `mcp/dump_balloon_gpu_tests.rs` と、`areka-session` の `shell_balloon_switch` のテスト | `GpuRig`・`LapRig` を直すと、赤になる条件の 1 つ（メモリとスレッドの混み）が変わる。着地の順を問わず、申し送りが要る |
| `text-reveal-keyframe`（20）・`element-keyframe-motion`（1） | 設計は足場を挙げていない。`areka-emo-text/src/actor.rs`・`areka-runtime/src/lib.rs` は触る | 案 A・D なら重ならない |
| `talk-flow-tags` | `range-choice-tag` と同じ（移る前の `spine.rs` への登録と `actor.rs`） | 小さい |
| `full-test-speedup` | この spec の着地の後に測る | ファイルの重なり無し |

### `keyframe-script-control` を待つ理由は在るか

同じファイルを触るという理由は在る。ただし、触る所は 562 行目の辺りと 741〜788 行で離れている。欄が増えても、この spec の直しの形は変わらない。足場と支えだけを直すなら、先に着地しても、後の側が組み立てに 1 欄を足すだけで済む。本番の片付けに直しが要ると分かったときは、`lib.rs` と `ghost_session_runtime.rs` で重なりが増える。

## 8. 規模と危険

- **規模: S〜M（2〜4 日）**。足場の直しとテストは小さい。5 つの支えの計測と、切り替えの計測が大半を占める。
- **危険: 低〜中**。案 A は在る部品だけで足り、実測の裏付けもある。分からないのは、切り替えを窓なしで測れるかと、`LapRig`・`GpuRig` に文字の層のほかの持ち主が居るかである。

## 9. 設計で決めること

1. 足場の直しに案 A を採るか。終わりの確かめを poll で行うか、`Weak` で行うか。
2. ほかの 5 つの支えを、支えごとに直すか（案 A の関数と、回すだけの欄）、許可を返すときにまとめて回すか（案 D。`areka-emo-text` の `Rig` には効かない）。案 D が「許可の仕組みの見直し」に当たるか。
3. D2D の参照をどこで数えるか。戻りを防ぐテスト 1 本だけか、`shutdown_bounded` の中で毎回か。毎回なら、足場を使う全部のテストが見張りになる。一方で、テストが描画の資源を手元に残していると赤になるので、先に全部を走らせて確かめる。
4. 参照を数える関数の置き場。`areka-runtime` の `test-support` なら、`areka-input`・`areka-session`・本体から引ける。
5. 切り替えの常設のテストを `LapRig` の形で組めるか（常設にすることは、要件の討議で決めた）。
6. 決定済み: `keyframe-script-control` を待たない（要件の討議）。

## 10. 設計の前か最初のタスクで調べること

- `LapRig`・`GpuRig`・`Frontend`・`link_press_balloon_tests.rs` の `Rig`・`actor_lookahead_tests.rs` の `Rig` の、片付けの後の D2D の参照の数と、ループを回した後の数。回しても 1 にならなければ、別の持ち主が居る。
- ゴーストの切り替えで生える窓に、偽の `WindowHandle` と `DPI` を付けられるか。
- 直しの後の `cargo test -p areka-session` で、スレッドとメモリの最大がどこまで下がるか。`LapRig` も同じ実行ファイルに在るので、足場だけを直しても一部は残る見込みである。

## 11. 要件で直した方がよい所

| 要件 | 気付いたこと |
|---|---|
| 3 の 1 | 「受け取りの仕事を起こすテスト」に、本番の起動（`boot_ghost`・`prepare_runtime`）を通して起こす物も含むと書いた方がよい。`LapRig` と `GpuRig` は `spawn_emo_text` の検索では出ない |
| 3 の 4 | GPU で描かない仕事の残りは多い（`SwitchRig` を使うテストの大半）。「件数」をテストの本数で数えるか、起こす所の数で数えるかを決めた方がよい。起こす所の数で足りる |
| 2 の 1 と 1 の 4 | 片付けの後に数えるには装置の複製を持つので、許可を返した後も装置が 1 つ残る。数える間を例外とするか、足場の中で数えるかを決める |
| 4 の 2 | 生きているゴーストも参照を持つ。「同じ状態で比べる」と書かないと、数の揺れを漏れと誤って読める |
| 5 の 1 と仮定 4 | `GpuRig` を使うテストは本体に在り、`brief.md` の 6.5 GB も `cargo test -p areka` の数である。本体も測らないと、`GpuRig` の直しの効き目は見えない。`areka-emo-text` の `Rig` も同じで、`areka-session` の走りには出ない。本体の確保を数える 3 つの組は、今の走りでも `--skip` で外している |
| Adjacent expectations | 足場のファイルを触る `keyframe-script-control` が挙がっていない |
| 過剰な要件 | 見当たらない。4 の 3 は、コードの上ではすでに満たしている（確かめだけが残る） |

---

# 設計の段の調べ（2027-01-01）

調べの種類: 今あるコードへの小さな追加（軽い調べ）。コードを読んだだけで、ビルドも走りもしていない。`origin/main` は d206c1c90 のまま。
見たスキル: `kiro-spec-design`・`japanese-writing`。

## 分かったこと

- 5 つの支えの欄の順と、最後の送信端が落ちる時を、コードで確かめた。表は `design.md` の「5 つの支え」に在る。
- `actor_choice_marker_tests.rs` の `Scene` は `rig` を `talk` より前に宣言している。`Rig` の中でループを回すだけでは、`Talk` の送信端が残る。欄の順を入れ替える必要が在る。4 章ではこの点を挙げていなかった。
- 足場の片付けの前の D2D の数は、起動だけで 9、装着で 23、字を描いて 29 だった（調べの走り）。「1 より大きい」だけでは、字を描いた証拠にならない。戻りを防ぐテストは、文字の面が在ることも確かめる。
- `areka_runtime::bindings::ID2D1Device` は `D2D1Device::as_interface` にそのまま渡せる（`gpu_on` が使っている）。参照を数える口のために、型を新しく定義しなくてよい。
- 切り替えで生える窓: `commit_ghost_windows` が、窓を作る閉包を `WintfTaskPool` へ積む。本番では `Input` の段の `drain_task_pool_commands` が当てる。この関数は公開で、テストから `&mut World` で呼べる（`areka/src/mcp/set_property_raise_on_talk_tests.rs:277` に例が在る）。
- 偽の窓: `areka_placement::test_support::give_fake_handles` が `WindowHandle` を付ける。`WindowHandle` のフックが `DPI` を後から書くので、`world.flush()` の後に `DPI` を入れる（`spawn_windows` と同じ順）。
- `LapRig` の上のゴーストの切り替えは、`shell_balloon_switch_session_abort_tests.rs` の `rig_ab` に例が在る。ただし、切り替え先の窓と描画までは見ていない。
- `lap_rig_of` は `ghost_session.rs` の下のモジュールからだけ見える。切り替えのテストは `ghost_session.rs` から接続する。
- `tools/` に、テストのプロセスのスレッドの数とメモリを採る物は無い。実機の走りの帯と机は `tools/real-run.ps1 -Desk` が持つ。

## 9 章の問いへの答え

| 問い | 決め |
|---|---|
| 1. 足場の直し | 案 A。終わりは poll で確かめる |
| 2. 5 つの支え | 捨てるときにループを回す欄 `PumpOnDrop`。案 D は採らない |
| 3. どこで数えるか | 戻りを防ぐテストと切り替えのテストだけ。足場の中では毎回数えない（仕事の終わりは毎回確かめる） |
| 4. 置き場 | `areka-runtime/src/spine.rs`。`areka-emo-text` は自分の支えに小さな型を持つ |
| 5. 切り替えのテスト | `LapRig` の部品で組む。組み方は書けたが、走らせていない |

## まとめ方の見直し

- **共通にする**: 5 つの支えは「送信端が落ちた後に 1 回回す」で同じである。型を 1 つにした。`areka-emo-text` だけは層の都合で 2 つ目を持つ。
- **作るか、在る物を使うか**: `pump_until_idle`・`give_fake_handles`・`drain_task_pool_commands`・`LapRig`・`tools/real-run.ps1` を使う。新しく作るのは 3 つの支えだけである。
- **減らす**: 取り消しの口、計測の道具、許可の変更、足場の中で毎回数える仕組みは作らない。

## 危険

- 切り替えのテストで、比べる 2 つの時点の数がそろわない恐れが在る。もう 1 周した数と比べて原因を分ける。
- 支えの外に描画の資源を持つテストが在ると、ループを回しても 1 に戻らない。支えごとの計測で見つける。
- 直しの前の計測を忘れると、後から取り直すのに作業を戻すことになる。コードを変える前のタスクに置く。

## 設計の討議で決めたこと（2027-01-01）

| 決めたこと | 根拠 |
|---|---|
| 切り替えのテストは A → B → A → B → A とし、2 回目と 3 回目の A を比べる（要件 4 の 6 も直した） | 最初の A だけ窓の作り方が違い、漏れが無くても赤になるか、漏れが隠れる |
| 5 つの支えでは仕事の終わりを確かめず、直しの前と後に数を測って記録する | 片付けの関数を持たない支えがあり、確かめを入れると支えの作りまで変わる |
| 足場の片付けのたびに確かめるのは仕事の終わりだけで、D2D の数は常設のテスト 2 本で見る | 描画の資源を手元に残すテストを赤にしない |
| 終わらなかった仕事の記録は、テストの失敗の文だけにする | テストの出力に必ず出て、呼び出しの場所も分かる |
| 本体の計測は `alloc_talk` の 3 組を外し、前と後を同じ条件で測る | 全体テストでも別のプロセスに分けている |
| 実機の終了の確かめは 1 回にする | コードの上では終了を待たせる所が無い |
| 着地後の設計の確かめは、差分の突き合わせにする | 設計は、まだ `main` に無いコードに頼らない |
