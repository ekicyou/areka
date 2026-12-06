## 状態
- goal: idle-cpu-load
- iteration: 7
- phase: FINAL
- pending_run: -
- streak_no_gain: 0
- best_idle_cpu_pct: 3.43
- baseline_idle_cpu_pct: 6.45
- started_at: 2026-12-05T09:50:57Z
- run: 46098416
- capabilities: elevated:false;xperf:true;pdb:true;function_stage:UNAVAILABLE;reason:not_elevated;judge:0.6.0;python:3.13.17;pwsh:7.7.0;checkin_min:30;selftest:ok
- previous_phase: RECORD
- toolfix_used: 0
- not_quiet_retries: 0

## 周 1 — 2026-12-05T10:42:02Z
- hypothesis: 何もしない tick の固定費は多スレッドの実行器で回る 7 本（約 467µs/tick・全体の 84%）と毎 tick 840 回のワーカー起床（task_pool 3.22%）にある。13 本すべてを SingleThreadedExecutor にして起床と待ちを無くす（120Hz は保つ）
- candidate: stage=thread rank=2 item=compute_pool share=27.5% catalog=C17（idle-cpu-load の F2）
- files_changed: crates/wintf/src/ecs/world/mod.rs, crates/wintf/src/ecs/world/schedule_labels.rs, crates/wintf/src/ecs/world/world_schedule_tests.rs, crates/wintf/src/ecs/window/transition_diag_tests.rs, crates/wintf/src/ecs/layout/systems/monitor_systems_transition_tests.rs, crates/wintf/src/ecs/layout/systems/monitor_systems.rs
- runs: -
- before_idle_cpu_pct: -
- after_idle_cpu_pct: -
- delta_pct: -
- noise_pct: -
- secondary: -
- tests: review_rejected (cargo test -p wintf は 2,155 passed だが、書き直したテストが 7 回中 2 回赤で揺れた)
- followup: -
- verdict: TESTS_RED
- commit: -
- skipped_candidates: ui(main)=no_signal(段③ not_elevated); actor:seriko/cursor_monitor/ticker_loop/unregistered_rest/vblank/ticker_dispatcher_kanade/ghost-dispatcher=no_signal(各 2.1% 以下); phase update/draw/layout/input/framefinalize/postlayout=no_signal(実行器の配り直しと待ちを含み係の費用と分けられない・この周の後に測り直す); prerender/render/graphicssetup/composition=no_signal(単スレッドで小さい); tick門(F1)=out_of_scope(開発者の順の指示で順 2); compose/blit(F5)=out_of_scope(0.08%); ui_outside_tick(F6)=no_signal(0.48%); logging(F7)=no_signal(内数)
- duration_min: 40
- reason: review_rejected: transition_diag_tests の world_stamps_match_frame_count_under_a_multi_threaded_executor が 7 回中 2 回赤（libtest の別のテストのスレッドが共有の ComputeTaskPool の観測の係を走らせ、from_mirror=2 になる）; 戻した（crates/ の 6 ファイルを HEAD の中身へ）; direction=developer-2026-12-05:120Hz を保って何もしない tick を軽くするのが先・間引き（F1）は届かないときだけ; judge=0.6.0（窓 C に条件 5・BASELINE の前に直した）; handoff:tick-gate-adoption:crates/wintf/src/ecs/world/mod.rs（実行器の設定だけ引き取る・門には触らない）; risk:draw-load-parity 周 3 で同趣旨が alloc_count で WORSE

## 周 2 — 2026-12-05T13:17:14Z
- hypothesis: 何もしない tick の固定費は多スレッドの実行器で回る 7 本（約 467µs/tick・全体の 84%）と毎 tick 840 回のワーカー起床（task_pool 3.22%）にある。13 本すべてを SingleThreadedExecutor にして起床と待ちを無くす（120Hz は保つ）。周 1 と同じ変更で、揺れたテストを別スレッドへ隔離して直した
- candidate: stage=thread rank=2 item=compute_pool share=27.5% catalog=C17（idle-cpu-load の F2・周 1 の再挑戦）
- files_changed: crates/wintf/src/ecs/world/mod.rs, crates/wintf/src/ecs/world/schedule_labels.rs, crates/wintf/src/ecs/world/world_schedule_tests.rs, crates/wintf/src/ecs/window/transition_diag.rs, crates/wintf/src/ecs/window/transition_diag_tests.rs, crates/wintf/src/ecs/layout/systems/monitor_systems_transition_tests.rs, crates/wintf/src/ecs/layout/systems/monitor_systems.rs
- runs: A1=iter-2\A1(14.63) B1=iter-2\B1(3.69) A2=iter-2\A2(16.45) B2=iter-2\B2(3.82)
- before_idle_cpu_pct: 15.54
- after_idle_cpu_pct: 3.75
- delta_pct: -11.79
- noise_pct: 1.82
- secondary: p95_ms=163.673/164.368, catchup=0/0, allocs=0/0
- tests: green (1 回目 code=101 は areka-ghost の検体 id・5038aec99 で直した; 絞った回し直し 33 パッケージ 11,710 passed 0 failed code=0)
- followup: PASS clickthrough=PASS drag=PASS dpi=PASS balloon_follow=PASS（B 実行体 sha 9fb8ac4b…・HEAD 5038aec99）
- verdict: ADOPTED
- commit: 2a9b11ec5
- skipped_candidates: ui(main)=no_signal(段③ not_elevated); actor:seriko/cursor_monitor/ticker_loop/unregistered_rest/vblank/ticker_dispatcher_kanade/ghost-dispatcher=no_signal(各 2.1% 以下); phase update/draw/layout/input/framefinalize/postlayout=no_signal(実行器の配り直しと待ちを含み係の費用と分けられない・この周の後に測り直す); prerender/render/graphicssetup/composition=no_signal(単スレッドで小さい); tick門(F1)=out_of_scope(開発者の順の指示で順 2); compose/blit(F5)=out_of_scope(0.08%); ui_outside_tick(F6)=no_signal(0.48%); logging(F7)=no_signal(内数)
- duration_min: 330
- reason: retry_of:周 1（TESTS_RED の原因＝テストの揺れを直した）; rank_reused: baseline-20261205\rank（周 1 は何も採らず crates/ は HEAD と同じ）; bin_a_reused: iter-1\bin-A（HEAD 5c16f634c のまま）; test_isolation: 刻印の 2 本のテストを使い捨ての std::thread::scope の単スレッド実行で回す（大域の ComputeTaskPool は tree_system の TaskPool::scope を呼ぶ別のテストのスレッドがタスクを拾い、写しの値が定まらない）・観測は必ず別のスレッドに載り写し 0 を毎回確かめる; direction=developer-2026-12-05:120Hz を保って何もしない tick を軽くするのが先・間引き（F1）は届かないときだけ; judge=0.6.0; handoff:tick-gate-adoption:crates/wintf/src/ecs/world/mod.rs（実行器の設定だけ引き取る・門には触らない）; risk:draw-load-parity 周 3 で同趣旨が alloc_count・catchup で WORSE（tick の壁時計が伸びる筋）→ 本周の A/B の catchup_count・frame_interval_p95_ms・alloc_count（must_not_regress）で見る; head_moved: 5c16f634c→5038aec99（areka-ghost のテスト 1 ファイルだけ・emo2 の id 宣言に追随。bin-A は有効）; tests_first_run: code=101（areka-ghost の catalog テスト 1 件・変更と無関係・--no-fail-fast で回し直す）; tests_narrowed(開発者の指示): 全体の --no-fail-fast は途中で止め（workspace-2-aborted.log）、1 回目で走らなかった 33 パッケージだけを -p で回す（1 回目で緑＝areka・areka-actor・areka-emo-atlas・areka-emo-compose・areka-emo-present・areka-emo-text・doc-tests は未実行、areka-ghost は直したテストが緑なので外す）; compare: 差 -11.79 ≤ −ばらつき 1.82 で、副指標に悪化が無い; ab_condition: A/B は marks-on（BASELINE の release 走行は marks-off）＝A 15.54 は BASELINE 6.45 と比べない; breakdown(A→B): task_pool 7.07→0.08, tick_fixed 6.67→2.28, ui_outside_tick 0.73→0.41, clickthrough 0.34→0.24, seriko 0.52→0.48; req7: catchup 0/0・p95 163.673/164.368・allocs 0/0（draw-load-parity 周 3 の悪化は出ず）・入力は MT でも tick の間 UI スレッドが scope で待つので新しい塞ぎは無い; commits: tools=71b6ef1fd（判定 0.6.0・-OneRun）, change=2a9b11ec5

## 周 3 — 2026-12-05T15:02:30Z
- hypothesis: F2 の後も PostLayout の propagate_parent_transforms（roots.par_iter_mut）と sync_simple_transforms（par_iter_mut）と末尾の ComputeTaskPool::scope が毎 tick プールのスコープを作りワーカーを起こす（compute_pool 0.156 cpu_s/60s・PostLayout 23.8µs/tick）。UI スレッドでの順番の歩きへ替え、毎 tick の起床とスコープの待ちを無くす（120Hz は保つ）
- candidate: stage=phase rank=4 item=postlayout share=9.0% catalog=C17（F2 の残り・tree_system.rs）
- files_changed: crates/wintf/src/ecs/common/tree_system.rs, crates/wintf/src/ecs/common/tree_system_tests.rs(new)
- runs: A1=iter-3\A1(6.41) B1=iter-3\B1(5.76) A2=iter-3\A2(4.47) B2=iter-3\B2(5.90)
- before_idle_cpu_pct: 5.44
- after_idle_cpu_pct: 5.83
- delta_pct: 0.39
- noise_pct: 1.94
- secondary: p95_ms=162.875/158.935, catchup=0/0, allocs=0/0
- tests: green (cargo test --workspace --no-fail-fast code=0・16,331 passed 0 failed 80 ignored・183 スイート)
- followup: PASS clickthrough=PASS drag=PASS dpi=PASS balloon_follow=PASS（target\release\areka.exe・作業ツリーの変更込み・sha 36e2aca3…）
- verdict: NO_DIFF
- commit: -
- skipped_candidates: ui(main)=no_signal(段③ not_elevated); update(33.5%)=no_signal(係ごとの所要が無く 1 つの直しに絞れない); input(13.4%)=no_signal(空振りで軽い); prerendersurface(12.2%)=no_signal(所要が測れていない・作り替えは 1 時間に収まらない); rendersurface/framefinalize/graphicssetup/composition/layout/draw=no_signal(各 20µs 以下); vblank(8.9%)=out_of_scope(tick の駆動＝F1 系・開発者の順 2); seriko/ticker(F4)=out_of_scope(時間の枠と開発者の順); cursor_monitor(F3)=no_signal(9µs); ui_outside_tick(F6)=no_signal; tick門(F1)=out_of_scope(開発者の順 2); compose/present/apply(F5)=out_of_scope(0.12%); logging(F7)=no_signal; F2 実行器=already_tried(周 2 ADOPTED)
- duration_min: 105
- reason: deadline:2026-12-06T06:00+09:00（開発者の指示: 「FINALまでの判断を、％から時刻にしますか？３％を切っても切らなくても、明日朝６時を超えたタイミングでFINALに移行してください。朝７時には終わってる感じが良いね。」・06:00 より後の最初の境で deadline・FINAL は 06:20 ごろまでに始める・05:10 より後は新しい交互を始めない・⑷a 不合格は STOPPED reason=deadline で登記）; direction=developer-2026-12-05:120Hz を保って何もしない tick を軽くするのが先・間引き（F1）は届かないときだけ; judge=0.6.0; rank: iter-3\rank（採った 2a9b11ec5 の上・marks-on・steady 3.89%・tick_fixed 2.09・task_pool 0.08・tick 平均 263µs）; bin_a_reused: iter-2\bin-B（2a9b11ec5・その後のコミットは tools/ と skill だけ）; next_if_rejected: 毎 tick QueryState を作り直す所を使い回しに替える / compare: 差 +0.39 はばらつき 1.94 の内側 / 条件: 周 3 の 4 走行はすべて見た目の追随（followup）のドラッグ検査の後にカーソルがキャラ窓の不透明部 (2526,1694) に載ったまま走った。カーソルが窓に載っている間は毎 tick 当たり判定を解き直し、marks-on では [hit_region_client] の DEBUG 行が毎秒約 120 行出る（各走行 48,467〜50,348 行・周 2 の B1/B2 は 0 行）。このため周 3 の水準（A 平均 5.44）は周 2 の B（3.69/3.82・カーソルは窓の外）と比べられない。A と B は同じ条件なので周の中の比べは成り立つ。 / 内訳の比べ: tick_fixed 3.42→2.94（−0.48）・task_pool 0.11→0.00（−0.11）・ほかは ±0.11 以内。差はばらつきの内側。 / 測り直し（recheck_noise_pct=1.0 ≦ noise 1.94）はしない: カーソルの条件が混ざった周なので long 水準で採り直しても条件は直らず、期限の内で道具の直し（カーソルを窓の外に固定）を先にする、と進行役が決めた。 / 次: 道具の直し（走行の前にカーソルを窓の外の定位置へ・run-meta に記録・followup は元の位置へ戻す）→ 周 4 は rank-run から（新しい基準の水準）・候補は「カーソルが動いたか当たりの領域が変わったときだけ当たり判定を解く（カーソル移動の通知でプッシュ）」。

## 周 4 — 2026-12-05T17:26:39Z
- hypothesis: 何も変わらないフレームでも文字の相（26.5µs/run・frame_system の 36%）は場所ごとの render_styled で全部の行のはみ出し（line_overhang）を測り直し、行ごとに String・Vec・行の表の引き当て・COM の AddRef/Release を作り直す。FrameMemo が当たり（キャンバスが同じ）・行の表の revision と k が同じなら測った値は前のフレームと同じなので、覚えて使い回す（描く時刻・回数・画素・当たり行・記録の道は変えない）
- candidate: stage=phase rank=1 item=text share=36.2% catalog=C18（文字の層の提示を変化時のみに）・frame_phase の出所は iter-4\rank（6598e58b8・[frame_cost] 入り）
- files_changed: crates/areka-emo-text/src/draw_line_store.rs, crates/areka-emo-text/src/draw_line_store_tests.rs, crates/areka-emo-text/src/viewbox_draw.rs, crates/areka-emo-text/src/viewbox_draw_render.rs, crates/areka-emo-text/src/viewbox_draw_render_tests.rs(new), crates/areka-emo-text/src/actor_present.rs, crates/areka-emo-text/src/actor_frame_memo_tests.rs, crates/areka-emo-text/src/lib.rs
- runs: A1=iter-4\A1(5.63) B1=iter-4\B1(7.39) A2=iter-4\A2(6.87) B2=iter-4\B2(6.29)
- before_idle_cpu_pct: 6.25
- after_idle_cpu_pct: 6.84
- delta_pct: 0.59
- noise_pct: 1.24
- secondary: p95_ms=166.704/167.288, catchup=0/0, allocs=0/0
- tests: green (16,336 passed, 0 failed, 80 ignored; fmt ok)
- followup: PASS clickthrough=PASS drag=PASS dpi=PASS balloon_follow=PASS
- verdict: NO_DIFF
- commit: -
- skipped_candidates: stage=phase rank=2 item=balloon_visibility share=20.5% reason=not_reached（重い 1 か所が無く小さな費用が散る: 場所ごとの to_string・PlaceKey の写し・観測の Vec と BTreeMap・observe_dragging の毎フレームの QueryState）; stage=phase rank=3 item=text_scale share=11.2% reason=not_reached（doc が第 2 の決めを断る・残るのは to_string・BalloonModel の深い比べ・sync_boxes の写し）; stage=phase item=drain/move_drain/status_report/reconcile_sizes/resnap_shell reason=no_signal（各 4.8µs 以下）; stage=phase rank=2 item=input(止まったカーソルの毎 tick の当たり判定) reason=deferred（iter-4\deferred-hit-test）; ui(main)=no_signal(段③ not_elevated); actor:seriko/ticker_loop(F4)=out_of_scope(開発者の順); cursor_monitor(F3)=out_of_scope; compute_pool(F2)=already_tried(周 2 ADOPTED); postlayout=already_tried(周 3 NO_DIFF); compose/present/apply(F5)=out_of_scope; tick門(F1)=out_of_scope(開発者の順 2)
- duration_min: 85
- reason: NO_DIFF: Δ +0.59 はばらつき 1.24 の内（採否は工程の CPU のまま）; recheck_skipped: ばらつき 1.24 ≧ recheck_noise_pct 1.0 なので long（25 分）の測り直しが要るが、期限の内に収まらない（A/B 4 本で約 40 分のところ long は 4 本で約 1 時間 50 分。06:00 の期限と 05:10 より後は新しい交互を始めない決めのもとで、残りの時間を次の候補選びに使う）ので測り直さない; rank_used: iter-4\rank（6598e58b8・[frame_cost] 入り・カーソル退避 8,8・定常 3.50%）; secondary_frame_cost(µs/run, A 平均→B 平均): text 28.65→22.90（−5.75・−20%）・frame_system 計 75.45→70.70（−4.75）・balloon_visibility 14.40→14.95・text_scale 8.00→8.05; secondary_tick: avg_tick_wall_us A 270.8/283.3 → B 272.0/284.3（+1.1・雑音の内）・ticks/s 120.03 で同じ; dashboard: SSP CPU A1 2.27 B1 1.62 A2 1.68 B2 1.23・SSP WS 約 78.3〜78.9MB・areka WS 約 278.5〜279.2MB; kept: 直しとテストは iter-4\nodiff-overhang-memo（change.diff と 8 ファイル）・HEAD へ byte で戻した; rank_retaken: SELECT から RANK へ戻し、[frame_cost] 入りの 6598e58b8 で順位付けを採り直した（前の rank は iter-4\rank-reused-before-frame-cost・bin-A も 6598e58b8 で作り直し、前の bin-A は bin-A-reused-pre-frame-cost）; direction=coordinator: 文字・可視性・文字の拡大率の何もしない仕事（約 50µs/idle tick）を入力が変わらない間は省く・採否は今の規則（工程の CPU）のまま・NO_DIFF も正直に記録し frame_phase と [tick] wall_us の差を副の証拠に; expected=NO_DIFF on process CPU（A/B の雑音の床は約 160µs/tick）; deferred_earlier: deferred_candidate: 止まったカーソルの当たり判定（実装・316 本緑・変異の確かめ・perf-review APPROVED の後に、進行役の決め (c) で見送り・HEAD へ戻した）; direction=coordinator+developer: 何もしない tick を軽くする・ポインタをゴーストの上に置いたままの実際のアイドルの形; rank: iter-4\rank-reused-before-frame-cost（当時の iter-4\rank・カーソル退避 8,8・hit_region_client 0 行・6.35%）; level_drift: 同じコードで周 2 の B 3.69/3.82・周 3 の rank 3.89・周 4 の rank 6.35。周 4 の rank は 15:16:30 を境に 9〜10% から 0〜1.5% へ割れ、tick の壁時計は変わらない（% Processor Time は 1.5625% 刻み＝15.6ms の時計割り込みの抜き取り）→ 採否は周の中の交互の 4 本だけで決める; ab_needs: 道具はカーソルを (8,8) に置くので、この候補の差を見るには A/B の走りでカーソルをキャラ窓の上へ置く手段が要る; gate_effect: ⑷a の FINAL はカーソル退避で測るので、採ってもゲートの数字は動かない; handoff: mouse-hover-event / shell-hover-animation（crates/areka-input/src/lib.rs）; next_if_rejected: Update 相の係ごとの所要を出し、毎 tick QueryState を作り直す所を使い回す形へ; breakdown(A→B): tick_fixed 3.72→5.02, ui_outside_tick 0.79→1.00, seriko 0.54→0.61, task_pool 0.23→0.24, clickthrough 0.32→0.33, other 0.17→0.15

## 周 6 — 2026-12-05T23:46:24Z
- hypothesis: 刻みを省く門（F1）を既定で入れる前の準備。毎画面更新に 1 回 tick が回ることを前提にする所を全部挙げ、門で問題が出ない所は決定論テストで固め、穴は門の周で直す一覧にする（CPU は変えない）
- candidate: prep=F1（開発者の前提・requirements.md の改訂欄 2026-12-06）
- files_changed: crates/wintf/src/ecs/dola/mod.rs, crates/wintf/src/ecs/dola/anim_wake_tests.rs(new), crates/wintf/src/ecs/world/world_tick_gate_tests.rs, crates/wintf/src/ecs/world/tick_gate_tests.rs, .kiro/specs/idle-cpu-load/verification.md
- runs: -
- before_idle_cpu_pct: -
- after_idle_cpu_pct: -
- delta_pct: -
- noise_pct: -
- secondary: -
- tests: green (cargo test -p wintf・lib 1,791 passed 0 failed 22 ignored; 新しい 3 本: a_running_animator_marks_the_anim_wake・removals_made_during_skipped_frames_are_seen_by_the_next_run・tooltip_arms_the_deadline; 振る舞いの 2 本は壊すと赤を確かめた; fmt ok)
- followup: -
- verdict: NA
- commit: -
- skipped_candidates: -
- duration_min: -
- reason: prep_no_measurement: 計測なしの準備の周（製品のコードは変えずテストだけ）; reopened: FINAL（STOPPED reason=deadline）から set-phase IMPLEMENT --iteration 6（周 5 は SELECT から期限で FINAL へ進み記録なし・作業場 iter-5 と分ける）; enumeration: verification.md §6 周 6（回数 N・時刻 T・変化 C・入力 I・描画 P・背景の結果 B・診断 D と付録の 370 か所の洗い出し）; review: 3 回目で APPROVED（1・2 回目は P5〜P7・P8〜P12 の抜けで差し戻し）; gaps_for_gate_iter: N2・T8・T11・C3・P3・P5・P6・P8・P10・P11・P13・B1〜B25（T6 は扱いを決める）; next: AREKA_TICK_GATE=1 の rank 1 本で省略率 → 穴の直しと決定論テスト → 門を既定で入れる → A/B → FINAL; takeover: tick-gate-adoption・background-result-tick-wake の範囲を本 spec で行う（要件 8.1〜8.3）

## 周 7 — 2026-12-06T02:41:24Z
- hypothesis: 何も変わらない画面更新では 13 本のスケジュールを回さない（刻みを省く門・F1）。門は wintf の公開の口（TickWaker・WakingSender・waking_channel・EcsWorld::set_tick_gate）として整え、周 6 で挙げた穴（N2・T8・P3・P5・P6・P8・P10・P11・P13・T11・C3・B1〜B25・T6）を決定論テストつきで直してから、areka で既定で有効にする（AREKA_TICK_GATE は上書きの安全弁）
- candidate: F1（刻みを省く門・開発者の順・requirements.md の改訂欄 2026-12-06）・省略率の測りは iter-7\rank（AREKA_TICK_GATE=1）
- files_changed: commit 3695b2a13 の 132 ファイル（wintf の world/tick_waker.rs(new)・tick_wake.rs（pub(crate)・PRESENT→APP）・typewriter・composite・monitor_systems・drag/reentry・task_pool、areka-actor の delivery.rs(new)・reply.rs（ReplySender の Drop）、kanade・sylphya・mcp の delivered、areka-runtime・areka-placement・areka-emo-text・areka-input・areka-session の結線、areka の tick_gate_config（既定で有効）・install/update/roots/seat_cues の waking_channel・mcp poll_later・menu trigger、各兄弟テスト）と spec の design.md・verification.md
- runs: A1=iter-7\A1(4.73) B1=iter-7\B1(2.20) A2=iter-7\A2(6.87) B2=iter-7\B2(4.66)
- before_idle_cpu_pct: 5.80
- after_idle_cpu_pct: 3.43
- delta_pct: -2.37
- noise_pct: 2.14
- secondary: p95_ms=161.023/161.174, catchup=0/0, allocs=0/0
- tests: green (cargo test --workspace --no-fail-fast 16,366 passed, 0 failed, 80 ignored; fmt ok)
- followup: PASS clickthrough=PASS drag=PASS dpi=PASS balloon_follow=PASS（3695b2a13・gate=true）
- verdict: ADOPTED
- commit: 3695b2a13
- skipped_candidates: -
- duration_min: -
- reason: ADOPTED: Δ −2.37 はばらつき 2.14 の外（PERF-COMPARE RESULT verdict=ADOPTED delta=-2.37 noise=2.14）; A=bin-A aa56e320f（git archive で書き出し・target-A で release＋line-tables-only・32bit helper は経路長の LNK1104 を避けて target\hA で組んだ）・gate=false、B=bin-B 3695b2a13・gate=true（run.log の tick_gate_config 行で確かめた）; skip_ratio: B1 0.936・B2 0.937（回した tick 7.65/7.53 回/秒）・A は 0.000; secondary_tick: avg_tick_wall_us A 278/277 → B 1,099/1,081（回した回だけ・1 秒あたりの壁時計は 33.3/33.3ms → 8.41/8.14ms）; secondary_frame_cost: µs/run A 76.5/73.9 → B 308.7/297.0・1 秒あたり 9.18/8.86ms → 2.36/2.24ms; dashboard: SSP CPU A1 1.88 B1 1.55 A2 1.81 B2 2.27・SSP WS 78.1〜78.5MB・areka WS 277.5〜279.3MB; ws_growth: areka WS は短い走り（約 5 分の窓）の中で両側とも増える（A 0.788/0.772・B 0.462/0.566 MB/分・breakdown の growing=yes）。門より前からある（A 側）・門でおよそ半分になる・原因は未調査; noise_note: A1 と A2 の差 2.14 は tick_fixed（1.46→5.96）にほぼ全部が乗り、tick 数と 1 回の壁時計は同じ（UI スレッドの CPU の割り付けの揺れの見立て・未確かめ）; recheck_skipped: ばらつき 2.14 ≧ recheck_noise_pct 1.0 だが Δ がばらつきの外で採否は変わらないので測り直さない; review: 門の差分は進行役のレビューで APPROVED（part 1 差し戻しの後に 1 つの差分で）; next: メモリの増え（漏れの調べ）を FINAL の前に行うかを開発者に仰ぐ・FINAL の前で止める; breakdown(A→B): tick_fixed 3.71→0.86, task_pool 0.18→0.01, ui_outside_tick 0.78→0.67, clickthrough 0.28→0.36, seriko 0.52→0.63, other 0.18→0.20; takeover: tick-gate-adoption（公開の EcsWorld::set_tick_gate・areka の tick_gate_config で既定で有効・AREKA_TICK_GATE は上書きに残す・穴 T6・C3・P3・P5・N2・P6・P8・P10・P11・P13・T11・T8 の直し）・background-result-tick-wake（TickWaker・WakingSender・waking_channel・areka_actor::delivered と ReplySender の Drop の口・穴 B1〜B25 の直し）
