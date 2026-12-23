# 設計の検証: timer-raise-directives

- 日付: 2026-12-23
- 対象: `design.md`（要件は `requirements.md`、調べは `research.md`）
- 方法: 設計の主張を、ブランチ `claude/kiro-start-timer-raise-directives`（`8630dce`）のコードと突き合わせて読んだ。ビルド・テスト・SSP での測定はしていない。
- 質問なしで進めたので、判断が要る点は推奨案を付けて残す。
- パスの省略は `design.md` と同じ。

## 設計レビューの要約

**判定は GO**。UI を起こす道・時計・席の実行系を降ろす道・札の落ちる時点は、どれも今のコードと合い、要件の全項目に受け持つ部品が在る。タスクに進む前に直しておきたい点が 2 つ在る。前のゴーストが止まった後も他ゴースト宛ての予約が起きる時間が在ることと、UI が止まった直後に他ゴースト宛ての繰り返しを余分に 1 回飛ばすことである。どちらも数行の追記で済み、部品の分け方は変わらない。

## 重大な問題（2 件・どちらも着手は止めない）

### 🔴 1. 写し待ちの間、止まったゴーストの他ゴースト宛ての予約が起きる

- **問題**: 設計は、`take_down` が呼ばれるまで表を消さない。切り替え先のフォルダを背景で写している間は、`switch_to` が `boot_dir` の `None` を受けて `take_down` の前に戻り、段が `CopyWait` になる。このとき前のゴーストの kanade はもう止まっているが、席・`GhostSession`・予約の表は残る。`Restart::Switch`・`ReloadGhost`・`SameGhost` は `keeps_timers` が偽なので控えの対象にもならず、`fire_due_timers` が時刻の来た予約を取り出す。
- **影響**: 他ゴースト宛ての予約は `on_send` が宛先の kanade へ送るだけなので、終わったゴーストのイベントがほかのゴーストに届く。要件 6.1（終了か切り替えの後は起こさない）に反する。要件 2.9 が送ると決めたのは「待っている間」で、kanade が止まった後は当たらない。自分宛ての予約は届かず、`raise_timer_send_failed` の `warn!` だけが残る。写しが要る切り替えでしか起きず、時間も写しの間に限られる。
- **提案**: `is_held` の条件に「`SwitchInFlight` の段が `CopyWait`」を足し、`keeps_timers` に関係なく取り出さない。残すか消すかは、続きの `switch_to` が `take_down` を通るときに今の表で決まる。写し待ちの間に席を閉じたときは、席の消し方が消す。`raise_timer_restart_tests.rs` に、写し待ちの間に時刻が来た他ゴースト宛ての予約を送らないテストを 1 件足す。
- **対応する要件**: 6.1・2.9
- **根拠**: 設計の「読み直しと予約」の「控えるとき」。`session/ghost_switch_boot.rs:29-31`（写し中は降ろさずに戻る）・`:73`（`take_down`）、`session/switch_copy.rs:119-127`（`CopyWait` にする）、`session/ghost_switch_notice.rs:41-44`（kanade の停止通知を受けて `switch_to` を呼ぶ）、`session/other_ghost_raise.rs:53-94`（送り手の kanade を見ない）。

### 🔴 2. UI が止まった直後、他ゴースト宛ての繰り返しを余分に 1 回飛ばす

- **問題**: 他ゴースト宛ての札は送り手の席の `PendingTag` が持ち、落ちるのは UI スレッドの `poll` が返事を読んだときである。`poll` は `drain_other_ghost_lines` の最後でだけ走り、設計は `fire_due_timers` をその前に置く。返事がもう届いていても、読む前に `take_due` が札を見るので「前の回が済んでいない」と判定する。
- **影響**: ふだんは、返信端が落ちると UI が起きて（`areka-actor` の配送の知らせ）すぐに読むので、余分に飛ぶのは返事と次の時刻が同じ画面更新に重なったときに限られる。起きやすいのは、返事を待っている間に、ほかの席の切り替えで UI が数秒止まった場面である。止まっていた間に届いた返事は未読のままなので、その間に次の時刻も過ぎていれば、動き出した最初の回が飛ぶ。設計の「戻った後に、過ぎた回をまとめて 1 回送る」と要件 4.4 が、この場面の他ゴースト宛てでは成り立たない。
- **提案**: `fire_due_with` が時刻の来た分を取り出す前に、`other_ghost_raise::poll` を 1 回呼ぶ。後ろの `poll` も、送れない宛先の失敗を同じ回に片付けるために残す。`poll` は決まった控えを取り出すだけなので、2 回呼んでも時間なしのタグの結果は変わらない。失敗のイベントを送った後の札は、この直しの後も返事が来るまで残り、要件 4.6 のとおりになる。`raise_timer_tests.rs` に「返事が届いた後、`poll` を挟まずに次の時刻が来ても飛ばさない」を足す。
- **対応する要件**: 4.4・4.6
- **根拠**: 設計の「予約してから起こすまで」と「前の回が済むまで」。`session/other_ghost_line.rs:86-97`（汲んだ後に `poll`）、`session/other_ghost_raise.rs:159-178`、`crates/areka-actor/src/reply.rs:44-48`、`areka/tick_gate_config.rs:61`。

## 設計の良い点

1. **残すか消すかを 1 つの `match` に集めた**。`take_down` が理由を引数で受けるので、理由を渡し忘れるとコンパイルが通らない。SSP で測った結果が仮の答えと違っても、表の行を変えれば済む。切り替え先を起こせなかった直後は段と `boot_event` が更新のまま残るので、`switch_to_default` が `FallBack` を直に渡す決めも正しい。
2. **前の回が済んだことを、札が落ちることで知る**。送れない・受信箱に残ったまま kanade が止まる・宛先が無い・送り手の控えが捨てられる、のどの道でも札が落ちるので、繰り返しが止まったままになる道が見つからなかった。

## コードと突き合わせた結果

| 確かめた点 | 結果 | 根拠 |
|---|---|---|
| `wake_at` の時刻が来ると `Input` の段が回るか | 回る。期限の到来は門の「回す」理由の 1 つで、回すときは `Input` から全部の段を回す。早い時刻に起きた回でも系が自分の時刻を預け直すので、期限は失われない | `crates/wintf/src/ecs/world/tick_gate.rs` の `should_run`、`tick_wake.rs` の `take`、`runtime/tick_bridge.rs` の `tick_one_frame` |
| 合図の時計と表の時計が同じか | 同じ。台本の刻みは `dola::now` を既定の時計に使い、合図の `fire_time` は台本の起点に書かれた位置を足した値である | `ghost/ticker.rs:67-73`、`crates/dola/src/cue/schedule.rs:130-152` |
| `\x` や選択肢の待ちの後の合図 | 待ちが解けると起点が置き直されるので、`fire_time` は待った分だけ後ろへ動く。5 秒の予約が早く起きることは無い | `crates/dola/src/cue/runtime.rs:379-386` |
| 席の実行系を降ろす道 | 設計の 4 か所で全部である。SHIORI の失敗からの復帰（`fall_back_seat`）と、組み直しの失敗は `switch_to_default` を通る。止まりかけ・呼ばれて起動中・既定がほかの席に居るときは、席が降りるかアプリが終わる | `session/ghost_switch_boot.rs:141-245`・`:266-300`、`session/ghost_session_runtime.rs:78-218`、`session/seat_closing.rs:251-280`・`:472` |
| `rebuild_runtime_in_place` の早い戻り | 実行系を降ろす前に戻る道は、呼び手が既定への戻しか致命へ進むので、表は消える | `session/ghost_switch_boot.rs:35-55` |
| 降ろした後に新しい頼みが来ないか | 来ない。dispatcher は止まる前に再生中の台本のスレッドを待ち、`shutdown` は dispatcher を待つ。受信端は降ろした後に取り替わる | `ghost/dispatcher.rs:518-545`、`ghost/runtime.rs:368-380`、`session/switch_seat.rs:44-54` |
| 更新の読み直しだけが `boot_event` を持つか | 持つ。更新の側は総括を列に入れてから頼むので、列が空で `None` になることも無い。ほかの作り手は全部 `None` を渡す | `areka/update/procedure.rs:174`、`areka/update/desk.rs:199-205`、`areka/install/overwrite.rs:113`、`session/reload.rs:417` |
| 控えが解けないまま残るか | 新しく残る道は無い。受理されなかった要求も中止も kanade が必ず知らせ、`SwitchInFlight` が下りる。長くなるのは、更新の読み直しが利用者の操作を待つ台詞の終わりを待つときである | `kanade/schedule/change.rs:43-84`、`session/ghost_switch_notice.rs:139-215` |
| 控えの前に送った自分宛てが捨てられるか | 捨てられない。予約の頼みも切り替えの頼みも UI スレッドから同じ受信箱へ順に入り、切り替えの頼みを送る処理の中で `SwitchInFlight` が立つ | `session/ghost_switch_entry.rs:326-366` |
| 自分宛ての札の落ちる時点 | 合う。返事の再生の指示までを同じ閉包の中で済ませる。`on_script_raise` が送らずに戻る 3 つの道でも、閉包を抜けるときに落ちる | `kanade/actor.rs:237-280`、`kanade/schedule/script_raise.rs:19-39` |
| 宛先が空・送り手の席の項目が無いとき | 札は `on_send` の中で落ちる。次の時刻にまた送る | `session/other_ghost_raise.rs:54-64`・`:84-93` |
| `reply` を付けて失敗のイベントを送る影響 | 運行表へ渡る入力は変わらない。処理の後に返事が 1 回増えるだけである | `kanade/actor.rs:185-200`・`:263-274` |
| 行数 | 今の値は設計の表と一致する。`kanade/actor.rs` は 988 行で、同じ wave の追加と合わせても 1,000 行に届かない見込みである | `wc -l` |
| テストの数（13・17・64） | 今の値は設計のとおり | `consumer_ledger_agreement_tests.rs:195`、`runtime_boot_tests.rs:147`、`tick_gate_config_producers_tests.rs:19` |

同じ wave の設計との食い違いは見つからなかった。重なるのは次の所で、後から実装する側が数と行を直せば済む。

- `sakura-time-critical`: `kanade/msg.rs`・`actor.rs`・`other_ghost_raise.rs` の `settle` に 1 行ずつ足す。`ScriptRaise` の形は変えない。
- `tasktray-ghost-icon`: 受け口の列の末尾（17 番）と、受け口の数。
- `ondestroy-on-exit`・`makoto-dll-host`: `ghost_seats_shutdown.rs` と `actor.rs`。`take_seats_for_exit` の始めに 1 行足すこととは重ならない。

## 細かい点

1. **直すテストの一覧に 1 つ足りない**。`runtime/script_restriction_tests.rs:152-184` の `probe_for` は `CommandConsumer` の全部の値を並べた `match` で、既定の腕が無い。`TimerRaiseSink` の腕を足さないと `areka-runtime` のテストがコンパイルできない。「直すファイル（テスト）」に 1 行足す。
2. **席を降ろすときの記録でゴースト名が空になる**。席の消し方が動く時点では席の entity がもう無く、`seat_ghost_name` は空を返す。`raise_timer_cleared` の `ghost` は `unseating_ghost_name` から取ると書く（`crates/areka-placement/src/seat.rs:94-108`、`session/ghost_seats.rs:266-281`）。
3. **`finish` の引数が変わる**。今は `&World` を受けるが、返事を待つ列へ入れるには `&mut World` が要る（`session/other_ghost_raise.rs:240`）。呼び手は `&mut World` を持つので、変えて困る所は無い。
4. **控えの間の見直しの負荷**。時刻の過ぎた予約が在ると、控えが解けるまで UI が毎秒 20 回起きる。更新の読み直しが `\x` の待ちで長引けば、その間ずっと続く。受け入れてよい量だが、「Performance & Scalability」に 1 行書く。
5. **SHIORI の失敗からの復帰のテスト**。更新に失敗したときのテストは在るが、定常の間に SHIORI が失敗して同じ席に既定のゴーストが起きる道（`fall_back_seat`）が一覧に無い。同じ表に 1 件足す。

## 最終判定

**GO**。今の部品との食い違いは無く、要件の全項目に実装の道筋が在る。上の 2 件は起きる場面が限られ、直す所も `session/raise_timer.rs` の中で閉じる。

次の手順:

1. 設計の話し合いで、重大な問題 1・2 の提案と細かい点 1〜5 を `design.md` に反映するかを決める。推奨は全部の反映である。
2. 設計の「Open Questions」7 件を確かめる。コードから見て、仮の決めを変える理由は見つからなかった。
3. `/kiro-spec-tasks timer-raise-directives` へ進む。SSP で測る 1〜7 は、設計のとおり最初のタスクにする。
