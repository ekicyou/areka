# ギャップ分析: parallel-visual-script

- 日付: 2026-12-22。基にしたコミット: `a566f13bd`（ブランチ `claude/parallel-visual-script-a675c0`）。
- 対象: 同じフォルダの `requirements.md`（下書き・未承認）と `brief.md`。背景として `provisional-design.md`・`provisional-design-validation.md`・`doc/ideas/novel-redesign-2026-11-20/02-parallel.md`（以下「骨組み」）を読んだ。
- 確かめ方: コードを読んだだけである。ビルドとテストは回していない。SSP の読み方（仮定 11）は進行役が測り、10 章に書いた。
- コードの位置は `ファイル:行` で書く。行は上のコミットの物である。
- この文書は案と事実を並べる。決めは要件の討議と設計の段で行う。

## 1. 概要

- **今あるもの**: 台本を主のトークとして始める手は kanade の `start_talk` 1 つで、枠は `Phase::Steady{talk}` の 1 つである。再生の側も dispatcher の `active` 1 つで、新しい開始は必ず古い 1 本を閉じてから始まる。`\![parallel…]` は、今は受け手の無い `Custom` の合図として全部の受け手へ配られる。
- **足りないもの**: 印で分ける入口（kanade の 13 か所）・枠に触らない開始の命令・区間を別の表へ切り出す compile・パラレルの流れの置き場と「時刻の早い順に全部の流れを進める手」・流れごとの受け手の複製の決まり・流れの番号で区切りを解く道・検出点。dola には「次に配る合図の時刻」を答える口が無い。
- **いちばん重い制約**: 受け手のうち 5 つが「複製の最初の合図＝トークの始まり・複製が落ちる＝トークの終わり」として働く。流れに全部の受け手を複製すると、主のトークの始まりと終わりの知らせが化ける（4 章の a）。再生機 `CuePlayer` はスレッドをまたげない型である（5 章の案 B の制約）。
- **要件の下書きと食い違う求め**: pasta は、トークの最中の `OnSecondChange` の返事のパラレルの 1 本を再生したい。今は NOTIFY の返事を 1 バイトも読まない（4 章の g）。要件 7 の 4（仮定 7）は「読まない」と置いている。要件の討議で決め直す（8 章の論点 1）。
- **案**: A（流れごとにトークのスレッド）・B（置き場を dispatcher と主のトークのスレッドが分け持つ）・C（ゴーストに 1 本の再生のスレッド）の 3 つを 5 章に並べた。A は要件 5（当てる順）を満たせない。B と C のどちらを取るかは設計の段で決める。

## 2. 今の作り（確かめた事実）

### 2.1 返事からトークを始めるまで（kanade）

- 台本を主のトークとして始める共通の手は `crates/areka-kanade/src/schedule/mod.rs:155-173` の `start_talk` である。番号を取り（`take_talk_id`・`:144-148`）、前の番号を `prev_talk` に控え、枠 `Phase::Steady{talk: Some(..)}` を上書きし、`Action::StartTalk` を返す。
- `start_talk` の呼び手は 8 か所在る。
  - `steady.rs:409`（選択肢のイベントの返事）・`:619`（選択肢の時間切れの返事）・`:797`（話していない時の返事）・`:816`（話している最中の置き換え）
  - `sstp.rs:135`（外からの台本と SHIORI の post の SEND）・`:300`（外から頼まれたイベントの返事）
  - `steady_choice_script.rs:40`（選択肢の `script:`）
  - `wait_queue.rs:69`（待ちの列の先頭）
- `start_talk` を通らずに `Action::StartTalk` を組む所が 5 か所在る: `boot.rs:284`・`close.rs:112`・`close.rs:313`・`change.rs:263`・`change.rs:416`。どれも番号を取った後、その番号の `TalkDone` を待つ相（`BootVersion`・`CloseTalkWait`・`ChangeTalkWait`・`ChangeCloseTalkWait`）へ進む。
- 置き換えるかの判断は `schedule/events.rs:333-342` の `value_replaces_active_talk` である。`OnSecondChange`・`OnShellScaling`・`OnBalloonScaling`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure` 以外の返事は置き換える。
- `step` の出口の決まりは `mod.rs:197-230` に並ぶ。`Action::StartTalk` を見る決まりは次のとおり。
  - 翻訳（`translate.rs:182-236`・`:285-328`）: 一括を預けて `OnTranslate` を 1 往復し、返った台本で差し替える。
  - 出どころ（`talk_origin.rs`）・送り手と実行役（`talk_meta.rs`・`other_ghost.rs:82`）・台本の記録（`script_log.rs:46-51`）
  - 喋った中身の封（`talk_spoken.rs:50-68`）: 空でない台本の `StartTalk` 全部に `SpokenTalk` を付ける。
  - バルーンのイベントの控え（`balloon_events.rs:72`）・台詞の切れ目の見極め（`talk_gap.rs`）
- `TalkDone` は今のトークの番号とだけ突き合わせる（`mod.rs:561-628`）。知らない番号は `error!`（`unknown_talk_done`・`:624`）で捨てる。
- kanade は台本の読み手に依存しない（依存は `areka-actor`・`areka-talk`）。再生の側への命令は `TalkCommand` の 3 つ（`crates/areka-talk/src/lib.rs:83-95`）で、1 本の線を順に流れる。
- 開始の種類の旗 `StartKind`（`Replacing`・`WhenIdle`）がもう在る（`areka-talk/src/lib.rs:33-39`）。決めるのは kanade で、再生の層は運ぶだけである。
- SHIORI からの post（SHIORI が自分から台本やイベントを送る口）が在る。`KanadeMsg::HostPost` → `Input::SstpSend`／`Input::SstpNotify`（`actor_host_post.rs:8-31`）で、外からの台本と同じ腕 `sstp::on_send`（`sstp.rs:123-156`）を通る。`nobreak` は待ちの列へ入る（`:124-126`）。`Tag` つきの post は、再生したトークの `TalkDone` を待って `OnHostComplete` を送る（`host_complete.rs:52-63` の `playing`）。
- 外からの台本は「普段の状態」（相が `Steady`・起動の挨拶でない・終了と切り替えの保留なし）でだけ受け付ける（`sstp.rs:105-113` の `accepts`）。

### 2.2 再生の枠（dispatcher とトークのスレッド）

- `crates/areka-ghost/src/dispatcher.rs:117-118` の `active: Option<ActiveTalk>` が単一の枠である。
- `on_start`（`:327-333`）は、まず `close_active_if_any`（`:449-465`。`Close` を送って join する）で古い 1 本を閉じ、次に開始の門 `TalkHold::admit`（`dispatcher_hold.rs:25-55`。交代モードの順番）へ問い、通った開始だけを `play`（`:358-389`）する。
- `play` は、登録した受け手を 1 つずつ `clone_box` し、`begin_talk(番号, 出どころ, 付帯情報)` を呼んでから `spawn_talk_on` へ渡す。
- `on_tick`（`:427-437`）は、`active` の 1 本にだけ `SakuraMsg::Tick` を送る。配り終わるのを待たない。`active` が無ければ何もしない。
- dispatcher は時計を持たない。時刻は ticker の刻み（既定 50 ミリ秒・`ticker.rs:66-75`）で届くだけである。
- トークのスレッド（`crates/areka-sakura/src/drive.rs`）は、`Start` で台本を読んで compile し（`:243-294`）、**最初の刻みの時刻を起点に押す**（`:318-357`）。主のトークの頭の合図は、開始から最大で刻み 1 回ぶん（50 ミリ秒）後に配られる。
- 区切りを解く指示は `DispatcherMsg::ReleaseWait{talk_id, at}` で届き、`on_release_wait`（`dispatcher.rs:231-255`）が番号を見ずに `active` の 1 本へ中継する。トークのスレッドが自分の番号と比べ、違えば捨てる（`drive.rs:596-643`）。
- ゴーストを降ろす時と SHIORI の読み直しの時は、実行系を `shutdown` して作り直す（`crates/areka-session/src/ghost_session_runtime.rs:78-130`）。dispatcher は `Close` で止まる（`dispatcher.rs:441-445`）。dispatcher の持ち物は、この時に必ず落ちる。

### 2.3 台本を合図の列に直す所（読み手と compile）

- 読み手 `crates/areka-parsers/src/sakura/decode.rs` が作る命令の型は `model.rs:22-77` の `Instruction` である。腕の在るタグは次のとおり。
  - 角括弧なし（`decode.rs:247-283`）: `\e`・`\c`・`\-`・`\n`・`\0`・`\h`・`\1`・`\u`・`\f`・`\+`・`\_+`・`\_a`・`\v`
  - 角括弧つき（`:288-349`）: `\_w`・`\n`・`\p`・`\s`・`\b`・`\_l`・`\q`・`\!`・`\f`・`\j`・`\_a`、それに `\_u`・`\_m`
  - 短縮形（`:211-226`）: `\wN`・`\bN`・`\pN`
- 腕の無いタグは全部 `Instruction::Raw(綴りのおおよその組み直し)` になり、印 `ReadNote::UnknownTag` が付く（`:446-453`・`:474-477`）。
- `\![名前,引数…]` は、名前を問わず `GenericCommand{name, raw_args}` になる（`:462-467`）。読み手は名前を 1 つも見分けない。
- compile の走査は `crates/areka-sakura/src/compile.rs:128-490` の `scan` 1 つである。
  - 時刻は `offset`（`:133`）、スコープは `scope`（`:134`）で持つ。合図を組むのは `emit(scope, offset, …)`（`:515-522`）だけで、合図 1 つずつにその時のスコープが書き込まれる。
  - 時刻を進めるのは、待ち（`:168-173`）・字（`:192-196`）・システム変数の字（`:325-333`）・時間つきの `\!`（`:283-292`）である。
  - `GenericCommand` は名前を見ずに `Custom` の運び手の合図へ写す（`:286-291`）。compile が名前を読むのは、時間つきの 4 つの指令（`timed.rs:80-89`）と `set,choicetimeout`（`:302-319`）だけである。
  - `--event=` つきの同期の `\![move]` の直後に `BarrierKind::WaitForRelease` の区切りを置く（`:293-301`）。
  - `Raw` は合図を作らず、`warn!`（`raw_ignored`・綴りの頭 64 字つき）を 1 件残す（`:423-431`）。
  - `\e` と `\-` は走査を打ち切る（`:267-275`）。
  - 合図が 1 つでも在れば、頭に `ClearAll` を 1 つ置く（`:472-484`）。`balloon-append-tags`（未着手）がこの行の条件を変える。
- strict の控えは、命令の添字と「sink へ配られる合図の通し番号」の 1 本の列を前提にしている（`Tracer`・`compile.rs:78-125`・`:478-483`）。

### 2.4 dola の再生機

- `CuePlayer::step`（`crates/dola/src/cue/runtime.rs:203-252`）は、届いた項目を **1 件だけ**進める。`tick`（`:255-257`）は `step` を `Delivered` の間くり返す。合図は、取り出した時に、登録順で全部の受け手へ配る。
- 区切りの口は 3 つ在る: `resolve_click`（`:303-308`）・`resolve_choice`（`:317-329`）・`resolve_release`（`:338-358`。区切りより先に届いた解きは 1 つだけ覚え、解いた時刻が遅ければ起点を置き直す）。
- 受け手の登録（`register_sink`・`:171-182`）の時に、最初の起点の知らせ `origin_set` と、これから届く合図の全部 `preview` を渡す。
- `TimedSchedule`（`schedule.rs`）の取り出し口は `pop_due` 1 本である（`:130-152`）。**次に配る項目の時刻を答える口は無い。** まだ配っていない列を返す `pending_payloads` は `pub(crate)` である（`:212`）。
- `CuePlayer` は受け手を `Vec<Box<dyn CueSink>>` で持つ（`runtime.rs:114`）。`Send` の縛りが無いので、`CuePlayer` はスレッドをまたいで渡せない。今は、トークのスレッドの中で作り、同じスレッドで落とす。
- `BarrierKind::WaitForInput`（`\x` の受け皿）は dola に在る（`command.rs:85`）が、compile はまだ出さない。

### 2.5 受け手と、複製の寿命に乗っている働き

- 登録する受け手は 21 個である。`crates/areka-session/src/runtime_boot.rs:91-109` の 17 個に、`crates/areka-ghost/src/runtime.rs:786-795` の 4 個（プロパティの書き込み 2 つ・プロパティの読み・`\![raise]`）が足される。
- 約束は `BootCueSink`（`crates/areka-ghost/src/sink.rs:36-49`）の `clone_box`・`begin_talk`・`bind_release_line` である。
- **複製の寿命をトークの始まりと終わりとして数える受け手が 5 つ在る。**

| 受け手 | 始まり | 終わり | 読む所 |
| --- | --- | --- | --- |
| `BalloonLifecycleSink`（`areka-runtime/src/talk_lifecycle.rs`） | 複製の最初の `emit`（合図の種類を問わない）で `TalkStarted`（`:301-307`） | 複製が落ちる時に `TalkEnded`（`:287-295`） | バルーンの出し入れの状態を作り直す（`balloon_visibility_decision.rs:115-131`）。トークの終わりの通し番号 `talk_ends` を進める（`balloon_visibility_phase.rs:108-110`） |
| `NoUserBreakCueSink`（`user_break_cue.rs`） | 最初の `emit` で `TalkStarted`（`:166-169`） | 落ちる時に `TalkEnded`（`:148-154`） | UI の「話している最中か」（`areka-input/src/shell_box.rs:139-145`・`user_break.rs:180`）。バルーンの押下の扱いが読む（`balloon_pressed.rs:155-157`） |
| `EmoTextSink`（`areka-emo-text/src/sink.rs`） | 登録の時に `Upcoming`（`:151-158`） | 合図を送った複製が落ちる時に `TalkEnded`（`:77-83`） | 文字の層 |
| `SerikoSink`（`areka-seriko/src/actor_sink.rs`） | — | 合図を送った複製が落ちる時に `TalkEnded`（`:54-62`） | inbox のトークの列の容量を返す（`actor.rs:370-382`） |
| `OtherGhostCueSink`（`areka-runtime/src/other_ghost_cue.rs`） | `begin_talk` で、封が在れば `Began`（`:127-141`） | 落ちる時に `Ended`（`:144-150`） | ほかのゴーストへの `OnOtherGhostTalk` |

- トークの番号を `begin_talk` で受けて使う受け手は次のとおり。
  - `MoveCueSink`（`move_cue.rs:414-416`）: 合図の印 `CueStamp{fire_time, talk}`（`:159-162`）と、区切りを解く札 `ReleaseToken`（`:182-250`）に番号を入れる。
  - `ScriptRaiseCueSink`（`areka-ghost/src/script_raise_sink.rs:129-131`）: `\![raise]` に番号を添える。kanade は、今のトークと違う番号の `\![raise]` を送らない（`schedule/script_raise.rs:29-34`）。
  - `OtherGhostCueSink`・`NoUserBreakCueSink`・`BalloonLifecycleSink`（記録と突き合わせ）
- 利用者の中断は、その時のトークの番号を持つ時間つきの窓の動きを終わりの値へ飛ばす（`areka-runtime/src/frame/timed_window.rs:177-186` の `conclude_talk`）。
- seriko は、届いた合図を届いた順に当てる。`\s` は字の行き先も動かす（`looper_trigger.rs:279-286`）。`ClearAll`／`Clear` で字の列を引き直す（`:297-306`）。起点の見積もりはしない（置き直しの知らせ `OriginSet` だけを受ける・`actor.rs:467-470`）。
- 「どの `\!` をどの受け手が拾うか」の表は `crates/areka-runtime/src/consumer_ledger.rs:351-431` の `CANONICAL_ROWS`（58 行）である。鍵は（名前, 第 1 引数）である。受け手は表を引かず、自分で選り分ける。表を引くのは strict の判定と `check_script` だけである。

### 2.6 検出点と `check_script`

- 検出点は `crates/areka-sakura/src/strict.rs:40-57` の `DetectionPoint`（16 個）で、種類の綴り（`unknown_tag`・`unknown_command`・`ignored` ほか）は MCP の `check_script` の公開の値である（`:107-120`）。
- `\!` が「知らない命令」になるのは、`StrictJudges::command_handled(名前, 第 1 引数)` が偽の時である（`strict.rs:236-243`）。答えは台帳を引く（`areka-runtime/src/strict_judges.rs:30-32`）。`parallel` の行は台帳に無いので、今は `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` の全部が `unknown_command` になる。
- `check_script` の判断は `crates/areka/src/mcp/check_script_judge.rs:20-113` の `diagnose` で、命令を 1 つずつ見る。`\e` で打ち切らない。スコープは自分で数える（`:31`・`:47`）。

### 2.7 骨組み（02-parallel.md）を書いた時から変わった所

骨組みのコードの行は古い。作りも次の点が変わっている。

- dola の再生機は 1 件ずつ進める `step` を持つ。骨組みの「`ready` が残る」「生涯 1 回の門を流れの側に持つ」は当たらない。`pending_payloads` と「次の時刻」の口が無い点は変わらない。
- 起点の置き直し（`reanchor`・`OriginNotice`）・先渡し（`preview`）・解きを待つ区切り（`WaitForRelease`）が足された。
- 受け手は 13 個から 21 個に増えた。複製の寿命を数える受け手は 2 つから 5 つに増えた。
- seriko は起点の見積もりをやめた。骨組みの 6.8 の「seriko の複製に印を付けて見積もりへ渡さない」は要らない。代わりに、置き直しの知らせと `TalkEnded` をどう扱うかが残る。
- kanade に、待ちの列（`wait_queue.rs`）・開始の種類（`StartKind`）・喋った中身の封（`talk_spoken.rs`）・SHIORI の post・移動の終わりの知らせ（`move_complete.rs`）が足された。dispatcher に開始の門（`dispatcher_hold.rs`）が足された。
- `schedule/events.rs` は 1,000 行ちょうどである。

## 3. 要件と今の資産の対応

印: **無**＝今のコードに無い。**縛**＝今の作りが縛る。**未**＝調べが要る。

| 要件 | 使える資産 | 足りない物・縛り |
| --- | --- | --- |
| 1（1 本まるごと） | `StartKind` の旗の先例。`start_talk` が入口の大半を束ねている。番号の数え手 `take_talk_id` | **無**: 先頭の印の判定・枠に触らない開始の出口・dispatcher の「閉じずに始める」道・流れの置き場。**縛**: 入口が 13 か所に散り、うち 5 か所は `TalkDone` を待つ相へ進む。`on_start` は必ず先に古い 1 本を閉じる。**縛**: 受け手 5 つが複製の寿命を数える（1.2〜1.4 に当たる） |
| 2（区間） | `scan` がスコープと時刻を 1 か所で持つ。`step` が 1 件ずつ配る | **無**: 区間を別の表へ切り出す走査・開く印の位置で流れを始める手・区間の流れの番号。**縛**: strict の控えが合図の通し番号 1 本を前提にする。`\e` は走査の全部を打ち切る（2.3 の読み方に当たる） |
| 3（書ける物） | 表の 13 行は受け手が在る（`MoveSink`・`ZOrderSink`・`WindowStateSink`・seriko）。`\s`・スコープ・待ちは型の在る命令 | **無**: `\i`・`\_v`・`\_V`・`\8` は今 `Raw`（腕が無い）。`\![anim]`・`\![sound]`・`\![play,…]` は受け手が無い。**縛**: 区切りを解く道が今のトークにしか届かない（3.6。4 章の f）。出どころの決まり（3.8）は受け手が `begin_talk` の出どころで判定するので、流れにも出どころを渡す |
| 4（読み捨て） | `raw_ignored` の `warn!`・`DetectionPoint`・`check_script` の `diagnose` | **無**: 選り分けの表・読み捨ての検出点・印の書き誤りの検出点・台帳の `parallel` の行。**縛**: `check_script` の種類の綴りは公開の値（足すか、今の `ignored` に乗せるか） |
| 5（順と時刻） | 合図の時刻は 100 ナノ秒の刻みで正確に持つ。`step`。受け手の受け箱は FIFO | **無**: dola の「次に配る時刻」の口・全部の流れを時刻の順に進める手。**縛**: dispatcher は時計を持たない。主のトークは最初の刻みを待って始まる（5.2 は主のトークより厳しい）。スレッドをまたぐ配りは順が決まらない |
| 6（終わりと止め） | 実行系の作り直しで dispatcher が必ず落ちる。利用者の中断は kanade の `CancelChoice` 経由で主の 1 本だけを閉じる | **無**: 「全部止める」口。**縛**: 利用者の中断は番号で時間つきの窓の動きを飛ばす（区間が主と同じ番号だと 6.2 に反する）。位置の指令の預かりは `talk_ends` を読む |
| 7（入口と SHIORI） | 翻訳・出どころ・記録の出口の決まり。交代モードの門 | **無**: 13 か所の腕の分け方（返事は在ったと数える・主へは置かない）。**縛**: NOTIFY の返事は型の上で台本を運べない（7.4。4 章の g）。`Tag` つきの post は `TalkDone` を待つ。外からの台本は「普段の状態」でだけ受ける。**未**: 入口の一覧に SHIORI の post が無い |
| 8（変えないこと・文書・テスト） | 時刻を外から与える試験の足場（`talk_handler`・`drive.rs:138-149`、dola の `test-support`）。記録を捕まえる `log-capture-kit` | **無**: 文書 2 つ。SSP の読み方（仮定 11）は 10 章で測った |

## 4. 追加で確かめた点（a〜h）

### a. パラレルの流れだけが走っている間に、`Status` が `talking` になる所

- `Status` の `talking` の出どころは 1 つである。`talk_active_of(&state.phase)`（`schedule/mod.rs:447-449`）＝今の相からトークの番号が引けるか（`current_talk_id`・`:761-776`）。これを `State::snapshot_with_choice`（`types.rs:354-363`）が写し、`ExecutionStatus::derive`（`status.rs:168-204`）が語にする。`OnSecondChange` の GET／NOTIFY の別と Reference3 も同じ写しから決まる（`events.rs:522-546`）。MCP の `get_status` も同じ写しを読む（`status_query.rs`）。
- だから、パラレルの 1 本が `start_talk` を通らなければ（相を書かなければ）、kanade の `talking` は立たない。変える所は「枠に触らない出口を作る」だけである。
- ただし、「話している最中」を別に持つ所が UI の側に在る（2.5 の表）。流れに受け手を全部複製すると、次が起きる。
  - `NoUserBreakCueSink` の複製の最初の合図で UI の「話している最中」が立ち、複製が落ちると倒れる。主のトークがまだ話していても倒れる。
  - `BalloonLifecycleSink` の複製の最初の合図で、バルーンの出し入れの状態が新しいトークとして作り直される。落ちる時に `talk_ends` が進む。
  - 文字の層は、先渡しと `TalkEnded` を受ける。
  - 喋った中身の封が付いていれば、ほかのゴーストへ `OnOtherGhostTalk` が出る。
- 変える所: パラレルの流れには、この 5 つの受け手のうち要らない物を複製しない（文字・バルーンの寿命・中断の無効化）。seriko と他のゴーストの受け手は、流れの複製で終わりの知らせを送らない形にする。kanade は、パラレルの開始に封をしない（`talk_spoken::seal` の対象から外す）。

### b. 待っている主の台本（選択肢の待ち・クリック待ち）の間に、SHIORI がパラレルの台本を返した時

今は、次の道で主の台本が置き換わる。

1. マウスのイベント（`OnMouseMove`・`OnMouseEnter` ほか）は、話している最中も GET で送る（`steady.rs:77-144`）。
2. 返事の台本は `on_reply` へ届く。選択肢の帳簿が `Waiting` なら帳簿を戻して下の腕へ進む（`steady.rs:785-787`）。
3. `Phase::Steady{talk: Some}` の腕で、`value_replaces_active_talk(origin)` が真なので `start_talk` を呼ぶ（`:811-822`）。番号を取り、枠を上書きし、**選択肢の帳簿を消す**（`clear_choice_ledger`・`:820`）。`Status` の `choosing` が落ちる。
4. `Action::StartTalk` は翻訳（`OnTranslate` の 1 往復）を通って dispatcher へ届く。
5. dispatcher の `on_start` が古い 1 本を閉じる（`dispatcher.rs:327-333`・`:449-465`）。トークのスレッドは再生機を落とし、選択待ちの区切りも残りの合図も捨てる（`drive.rs:485-502`）。受け手の複製が落ち、終わりの知らせが出る。
6. 新しい 1 本の頭の `ClearAll`（`compile.rs:472-476`）が、バルーンの字と選択肢を消す。

ほかに同じ結果になる道: アンカーとクリックの段の返事の台本（`steady.rs:750-761` から同じ腕へ）・外からの台本と post の SEND（`sstp.rs:133-135`。帳簿を消してから `start_talk`）・選択肢の `script:`。

- トークの最中の `OnSecondChange` は NOTIFY で送るので、返事は読まれない（g）。選択肢の待ちの間も枠は埋まっているので NOTIFY である（`steady.rs:707-712`）。
- クリック待ち（`\x`）は、今の areka に無い。`\x` は腕の無いタグで `Raw` になり、`raw_ignored` を残して捨てられる。dola の区切り `WaitForInput` を compile が出すようになるのは `talk-fast-forward` の後である。その時も、置き換える道は上と同じである。
- トークが終わってバルーンだけが残っている間（枠は空）に台本が返ると、`Steady{None}` の腕（`steady.rs:791-803`）で新しいトークが始まり、頭の `ClearAll` がバルーンを消す。
- 変える所: 上の 3 より前（`start_talk` を呼ぶ前）で印を見て分ける。分けた先は、枠・帳簿・`prev_talk` に触らず、dispatcher で古い 1 本を閉じず、頭の `ClearAll` を置かず、文字とバルーンの受け手へ配らない。

### c. 区間の頭のスコープ（pasta は開く印より前に `\p[N]` を出す）

- スコープを追う所は compile の `scan` の変数 `scope` 1 つである（`compile.rs:134`）。`SpeakerScope` の腕（`:175-189`）が書き換え、`emit` が合図ごとに写す（`:515-522`）。受け手は「今のスコープ」を持たず、合図に書かれたスコープを読む。
- だから、区間を同じ走査の中で切り出せば、開く印に着いた時の `scope` がそのまま区間の頭のスコープになる。足す物は次の 3 つである。
  1. 開く印で `scope` を控える。
  2. 区間の中の合図を、区間用の列と区間用の時刻（0 から）へ積む。主の `offset` は進めない。
  3. 閉じる印（か走査の終わり）で `scope` を控えた値へ戻す。
- 気を付ける所が 2 つ在る。
  - スコープ 2 以降の `\p[N]` は、名指しの運び手の合図を作る（`:177-188`）。この合図は印より前に在るので主の表に残る。合図には「この後に面の指令が続く」の印が付くことが在る（`surface_follows`・`:493-507`）。先読みは `\!` を読み飛ばすので、`\p[2]\![parallel,1]\s[12]…` では印が付く。seriko は印が在ると既定の面を出さない（`areka-seriko/src/actor_scope.rs:36-38`）。続く `\s[12]` は区間の流れから同じ時刻に届く（要件 5 の 4 の順）。区間が始まらなかった時（要件 2 の 7・8）は、面の指令が届かない。
  - 区間の中の `\p[N]`（N が 2 以降）は、区間の表に名指しの合図を作る。名指しは窓を出す働きを持つ。要件 3 の表の「スコープの切り替え」にこの働きを含めるかは、要件で決める。
- `check_script` はスコープを自分で数える（`check_script_judge.rs:31`・`:47`）。区間の前後の戻しを同じに数える直しが要る。
- パラレルの 1 本の頭のスコープ 0（要件 3 の 4）は、`scan` の初めの値と同じなので、足す物は無い。

### d. 決めの無いタグを、今の読み手と compile がどう扱うか

| タグ | 読み手の結果 | compile と受け手 |
| --- | --- | --- |
| `\e` | `Instruction::End`（`decode.rs:250`） | 走査を打ち切る（`compile.rs:267-270`）。後ろは合図にならない。区間の中に在ると、閉じる印の後ろの主の台本も切れる |
| `\0`・`\1`・`\h`・`\u`・`\p[n]`・`\pN` | `SpeakerScope{n}`（`:223-226`・`:259-261`・`:296-298`） | `scope` を替える。n が 2 以降なら名指しの運び手の合図を作り、`ScopeCueSink` と seriko が拾う |
| `\__w[…]`・`\__w` | `Raw`（腕が無い。語は `__w` と読む） | 合図なし。`raw_ignored` の `warn!` 1 件。待ちは起きない |
| `\_V` | `Raw`（引数を取らないタグの一覧に在る・`lexer.rs:99-102`） | 合図なし。`raw_ignored` 1 件。待ちは起きない |
| `\C` | `Raw` | 合図なし。`raw_ignored` 1 件（`balloon-append-tags` が腕を足す） |
| `\![raise,…]` | `GenericCommand{name:"raise"}` | `Custom` の合図。`ScriptRaiseCueSink` が番号つきで kanade へ送る。kanade は、今のトークと違う番号なら送らない（`script_raise.rs:29-34`）。送った GET の返事の台本は今のトークを置き換える |
| `\![raiseother,…]`・`\![notifyother,…]` | `GenericCommand` | `Custom` の合図。`OtherGhostCueSink` が席の線へ送る（`other_ghost_cue.rs:157-159`）。届かなかった時は自分の SHIORI へ `OnRaiseOtherFailure`／`OnNotifyOtherFailure` が出て、その返事は待ちの列へ入る（`steady.rs:829-832`） |

ほかに、要件の表に名前が在って今は `Raw` のタグ: `\i[ID]`・`\_v[…]`・`\8[…]`（書ける側）、`\x`・`\_q`・`\__v[…]`・`\t`（読み捨てる側）。

パラレルの流れでの扱いを決める時に要る事実は次のとおり。

- `Raw` は、主のトークでもう「合図なし・`warn!` 1 件」である。パラレルの流れで別の扱いにするには、`Raw` の綴り（組み直した文字列）を見分ける表が要る。腕を足す spec（`seriko-script-triggers`・`sound-canon-tags`・`talk-fast-forward`・`balloon-append-tags`・`sakura-time-critical`）が着地すれば、型の在る命令として選り分けられる。
- `\_V` は要件 3 の表（音）に在る。`\__w`（アニメーションの終わりを待つ正典のタグ）はどちらの表にも無い。仮定 2 では読み捨てになる。
- `\![raise]` を当てる側に置くと、流れが主のトークと別の番号を持つ時、kanade の番号の突き合わせで送られない（主のトークが在る間）。当てるなら、この突き合わせに「パラレルの流れから」を通す直しが要る。

### e. 「表に在る物だけ当てる」と「表に在る物だけ捨てる」の比べ

- 選り分けを置ける所は、どちらの既定でも `scan` の命令の腕の手前だけである。理由は 2 つ在る。
  - 字と時間つきの `\!` は、腕の中で時刻を進める。合図にした後で抜くと、読み捨てた字のぶんの時刻が流れに残る。
  - strict の検出点は命令の添字で控える。合図の列からは、台本の位置が引けない。
- 知らない物の形は 2 つである。知らない `\![名前,…]` は `GenericCommand` になり、名前を見ずに `Custom` の合図になる。知らないタグは `Raw` になり、合図にならない。
- 表は、どちらの既定でも `areka-sakura` に置く。`areka-runtime` の台帳は読めない（`areka-runtime` が `areka-sakura` に依存する）。鍵は台帳と同じ（名前, 第 1 引数）にでき、台帳との食い違いは `areka-runtime` の側の試験で固定できる（先例: `consumer_ledger_agreement_tests.rs`）。

| | 表に在る物だけ当てる（要件の下書き・仮定 2） | 表に在る物だけ捨てる（骨組み 6.4） |
| --- | --- | --- |
| 型の在る命令 | 当てる腕 4 つ（スコープ・`\s`・待ち・`\e`）を名指しする。ほかは捨てる | 捨てる腕（字・変数・`\n`・`\c`・`\_l`・`\b`・`\f`・`\q`・`\_a`・`\-` ほか）を名指しする |
| `\!` の行 | 台帳の 58 行のうち、要件 3 の表に当たるのは 13 行。受け手のまだ無い名前（`anim`・`sound`・`play,fastforward`・`play,fastmode`）を足して 17 行ほど | 骨組みの表は 5 行（`*`・`set,choicetimeout`・`set,balloontimeout`・`enter／leave,nouserbreakmode`）。要件 4 の表と同じ結果にするには、さらに 37 行ほど（バルーンの位置 5・`text,reveal`・`raise`・`notify`・`raiseother`・`notifyother`・切り替え 3・読み直し 6・呼び出し・`open` 7・`\j`・インストール・更新 3・プロパティ 3・`set,otherghosttalk`・`\f`）を足す |
| 知らない `\![…]` | 捨てて記録する（主のトークより記録が増える） | `Custom` のまま全部の受け手へ配る（主のトークと同じ） |
| `Raw` | 今のまま（合図なし・`raw_ignored`） | 今のまま |
| 流れに要る受け手 | 5 つで足りる（`ScopeCueSink`・seriko・`MoveCueSink`・`ZOrderCueSink`・`WindowStateCueSink`）。音などの受け手は、作る spec が足す | 文字・バルーンの寿命・中断の無効化を除く 18 個 |
| 新しいタグを足す spec の書き忘れ | そのタグがパラレルの流れで効かない（記録に出る） | そのタグがパラレルの流れで効く（ゴーストの切り替えや外への送りも含む） |
| 公開の約束 | 後から広げられる | 後から狭めると、書いていたゴーストが壊れる |

- 要件 3 の表に名前が無く、扱いが決まらない行が 3 つ在る: `\![bind-noevent,…]`・`\![set,alignmentondesktop,…]`（`alignmenttodesktop` の別の綴り）・`\p[n]` の名指しの運び手。「当てる」の既定では、表に足さなければ捨てられる。
- 「当てる」の既定で `\![move]` と同じ受け手（`MoveCueSink`）が持つバルーンの位置の 5 行は、受け手へ届く前に compile で捨てることになる。受け手の直しは要らない。

### f. パラレルの流れに書いた `--event=` つきの同期の `\![move]`

brief の記述は正しい。道を順に追うと次のとおり。

1. compile が `\![move,…,--event=ID]` の後ろに `WaitForRelease` の区切りを置く（`compile.rs:293-301`）。
2. `MoveCueSink` が、`begin_talk` で受けた番号を、合図の印 `CueStamp.talk` と札 `ReleaseToken` に入れる（`move_cue.rs:414-416`・`:656-674`）。
3. 移動が終わると、UI が `KanadeMsg::MoveFinished{talk, notice, release}` を kanade へ送る（`frame/move_complete.rs:66-70`）。
4. kanade の `on_move_complete` は、同期の移動（札が在る）で `talk` が今のトークの番号でなければ、知らせを送らない（`schedule/move_complete.rs:55-58`・`move_complete_replaced`）。
5. 往復の後（送らなかった時も）、殻が札で区切りを解く指示を出す（`actor_move_complete.rs:34-47`）。指示は `ReleaseLine` で dispatcher の受け箱へ入る（`dispatcher.rs:540-546`）。
6. `on_release_wait` は `active` の 1 本へ中継する（`:231-255`）。トークのスレッドは番号が合う時だけ `resolve_release` を呼ぶ（`drive.rs:596-607`）。

パラレルの流れに当てはめると、次が起きる。

- 流れが主と別の番号を持つ場合（1 本まるごと）: 4 で知らせが送られない。6 で指示が主のトークへ行き、番号が合わずに捨てられる（主が居なければ dispatcher が捨てる）。流れの区切りは解けず、流れが終わらない。
- 流れが主と同じ番号を持つ場合（区間を主の番号で配る作り）: 4 は通る。6 で指示が主の再生機へ届き、主が区切りで待っていなければ「先に届いた解き」として覚えられる（`runtime.rs:342-347`）。主の台本に後で出てくる同期の `\![move]` の区切りが、待たずに解ける。区間の流れは解けない。

番号で引き当てる形に要る物は次のとおり。

- **流れごとの識別**: 1 本まるごとは kanade が番号を取れる。区間は再生の側で生まれるので、kanade の数え手から番号を取れない。主の番号に区間の順番を添える形か、再生の側が別に番号を振る形になる。どちらでも `begin_talk`・`CueStamp`・`ReleaseToken`・`ReleaseHandle`・`ReleaseLine`・`MoveFinished` が運ぶ型が変わる。
- **dispatcher の引き当て**: `on_release_wait` が、主の 1 本と置き場の流れの両方から番号で相手を選ぶ。
- **流れの側の区切り**: 流れが `CuePlayer` を持てば `resolve_release`（先に届いた解きの覚えと起点の置き直しを含む）をそのまま使える。`TimedSchedule` をじかに使う作りでは、同じ働きを書き直す。
- **kanade の知らせの門**: `move_complete.rs:55` の「今のトークの番号か」に、パラレルの流れの移動を通す。kanade は流れを覚えない作りなので、UI から届く `MoveFinished` に「パラレルの流れから」の印を載せる形が素直である。
- **知らせの方式**: 同期の移動の `OnMoveComplete` は NOTIFY で送る（`move_complete.rs:67-72`）。返事は読まれない（g）。
- 利用者の中断も同じ番号を使う（`timed_window.rs:177-186`）。区間の流れが主と同じ番号だと、主の中断で区間の移動も終わりの値へ飛ぶ。要件 6 の 2 に反する。

### g. NOTIFY で送ったイベントの返事（トークの最中の `OnSecondChange`）

- 今は、返事の台本をまったく読まない。確かめた所は 3 段である。
  1. 話している最中の `OnSecondChange` は `ShioriCall::Notify` で組む（`events.rs:522-546`）。
  2. 送り出しは NOTIFY の往復をして `ShioriOutcome::Notified` を返す。この値は中身を持たない（`shiori/real.rs:354-382`）。`msg.rs:19-22` は「NOTIFY の応答からトークを作れないことを型で保証する」と書く。
  3. その下の `Shiori3Client::notify_with_headers` は、応答のバイト列を受け取って捨てる（`crates/areka-shiori-client/src/client.rs:227-248`）。解析しない。
- 運行表は、定常の `Notified` を「何もしない」で終える（`schedule/mod.rs:690-694`）。
- 万一、話している最中に `OnSecondChange` の台本が届いても、`warn!`（`steady_value_during_talk`）で捨てる腕が在る（`steady.rs:836-839`）。
- pasta の求め（パラレルの返事を再生したい）を満たす形は、少なくとも 4 つ考えられる。
  1. **NOTIFY の応答を読む**: 応答を解析する NOTIFY の口を足し（先例: 状態だけを読む `notify_reading_status_with_headers`・`client.rs:258-276`）、`Notified` に台本を持たせ、先頭に印の在る時だけパラレルで流す。型の保証は「パラレルの 1 本だけは作れる」に変わる。正典は NOTIFY の応答の値を使わないので、areka 独自の読み方になる。
  2. **話している最中も GET で送る**: SHIORI から見える方式が変わる（今は NOTIFY）。印の無い台本は今どおり捨てる。`steady.rs:836-839` の `warn!` は、普通に起きる事になるので段を下げる。
  3. **SHIORI の post を使う**: SHIORI が `OnSecondChange` の処理の中で、post の SEND でパラレルの 1 本を送る。NOTIFY の読み方は変えない。post の腕でパラレルを分ければ足りる。pasta が post を使えるかは、pasta の側で確かめる。
  4. **読まない**（要件の下書きのまま）: pasta の求めは満たせない。
- どれを取っても、`\![notify,…]`・同期の移動の `OnMoveComplete`・ほかのゴーストから届いた NOTIFY の返事を同じに扱うかを、併せて決める。

### h. 1 ファイル 1,000 行の上限

触る見込みのファイルの今の行数（`wc -l`）。**空きなし**は 950 行以上、**少**は 900 行以上である。

| ファイル | 行 | 空き |
| --- | --- | --- |
| `crates/areka-kanade/src/schedule/events.rs` | 1,000 | **空きなし**（1 行も足せない） |
| `crates/areka-kanade/src/actor.rs` | 984 | **空きなし**（残り 16） |
| `crates/areka-kanade/src/schedule/steady.rs` | 932 | **少**（残り 68） |
| `crates/areka-seriko/src/looper.rs` | 933 | **少**（残り 67。触るかは決めしだい） |
| `crates/areka-runtime/src/balloon_visibility_phase.rs` | 944 | **少**（触らない見込み） |
| `crates/areka-ghost/src/runtime.rs` | 880 | 120 |
| `crates/areka-kanade/src/schedule/mod.rs` | 807 | 193 |
| `crates/areka-seriko/src/actor.rs` | 791 | 209 |
| `crates/areka-kanade/src/msg.rs` | 737 | 263 |
| `crates/areka-runtime/src/move_cue.rs` | 724 | 276 |
| `crates/areka-sakura/src/drive.rs` | 696 | 304 |
| `crates/areka-sakura/src/compile.rs` | 606 | 394 |
| `crates/areka-kanade/src/schedule/close.rs` | 577 | 423 |
| `crates/areka-ghost/src/dispatcher.rs` | 574 | 426 |
| `crates/areka-emo-text/src/sink.rs` | 545 | 455 |
| `crates/areka-runtime/src/frame/move_hold.rs` | 544 | 456 |
| `crates/areka-kanade/src/schedule/types.rs` | 470 | 530 |
| `crates/areka-runtime/src/consumer_ledger.rs` | 461 | 539 |
| `crates/areka-kanade/src/schedule/change.rs` | 449 | 551 |
| `crates/dola/src/cue/runtime.rs` | 405 | 595 |
| `crates/areka-kanade/src/schedule/boot.rs` | 364 | 636 |
| `crates/areka-kanade/src/schedule/translate.rs` | 357 | 643 |
| `crates/areka-runtime/src/talk_lifecycle.rs` | 355 | 645 |
| `crates/areka-kanade/src/schedule/sstp.rs` | 335 | 665 |
| `crates/areka-ghost/src/sink.rs` | 288 | 712 |
| `crates/dola/src/cue/schedule.rs` | 253 | 747 |
| `crates/areka-sakura/src/strict.rs` | 250 | 750 |
| `crates/areka-runtime/src/user_break_cue.rs` | 225 | 775 |
| `crates/areka-seriko/src/actor_sink.rs` | 212 | 788 |
| `crates/areka-talk/src/lib.rs` | 201 | 799 |
| `crates/areka-runtime/src/other_ghost_cue.rs` | 179 | 821 |
| `crates/areka/src/mcp/check_script_judge.rs` | 153 | 847 |
| `crates/areka-ghost/src/dispatcher_hold.rs` | 118 | 882 |
| `crates/areka-kanade/src/schedule/move_complete.rs` | 85 | 915 |
| `crates/areka-kanade/src/schedule/talk_spoken.rs` | 72 | 928 |

- `events.rs` は触らずに済む。置き換えるかの判断（`value_replaces_active_talk`）より前で分けるからである。
- `actor.rs` は、`Action` を `TalkCommand` へ包む腕（`:522-530`）に 1 腕足すだけでも残りを使う。新しい `Action` を足すなら、包みを別のファイルへ出す。
- `steady.rs` の 4 つの腕の分けは、新しい `schedule/parallel.rs` に本体を置き、腕には呼び出しの数行だけを足す。
- 試験のファイルでは `crates/areka-runtime/src/frame_test_support.rs` が 964 行である。

## 5. 実装の案

どの案でも要る物を先に挙げる。

- `areka-talk`: 先頭の印の判定（文字列の先頭を見るだけ）と、枠に触らない開始を運ぶ形。形は 2 つ考えられる。
  - `StartKind` に 3 つ目の値を足す: `Action::StartTalk` のまま流れるので、翻訳・出どころ・送り手・記録の決まりは直さずに効く。封・バルーンのイベントの控え・台詞の切れ目の見極めに「パラレルを数えない」を足す。
  - `TalkCommand`／`Action` に新しい腕を足す: 数えない決まりは直さずに済む。効かせる決まり（翻訳・出どころ・送り手・記録）に腕を足す。
- kanade: 13 か所の入口の分け（新しい `schedule/parallel.rs`）。`Tag` つきの post・待ちの列・「普段の状態」の門の扱い。
- `areka-sakura`: 区間の切り出しと 1 本まるごとの compile・選り分けの表・検出点（新しい `parallel.rs`）。`CompiledTalk` に区間の表の列を足す。
- dola: 次に配る項目の時刻を答える口（`TimedSchedule`・`CuePlayer`）。読むだけの口で、十数行である。
- 受け手: 流れ用の複製の口（複製しない受け手・終わりの知らせを送らない複製）。流れの識別の受け渡し。
- `areka-runtime`: 台帳に `parallel` の行。選り分けの表と台帳の食い違いを固定する試験。
- `areka` の `check_script`・文書 2 つ。

### 案 A: 流れごとにトークのスレッドを立てる（今の部品を並べる）

- 作り: dispatcher が、パラレルの 1 本ごとに `spawn_talk_on` を呼び、取っ手を列で持つ。刻みを全部の取っ手へ送る。区間は、主のトークのスレッドが開く印に着いた時に、完了の口で dispatcher へ頼む。
- 良い所: `TalkDriver`（再生機・区切り・解く指示・strict）をそのまま使える。足すコードがいちばん少ない。スレッドは使い回しの仕組み（`ActorCarriers`）に乗る。
- 悪い所:
  - 主の流れと各流れを別のスレッドが配るので、受け手の受け箱へ入る順が決まらない。要件 5 の 1・5・7 を満たせず、決定論のテストが書けない（`provisional-design-validation.md` の 2 章 A と同じ問題）。
  - 区間の頭の合図が、開く印と同じ時刻に配れない（dispatcher の受け箱を 1 往復する）。要件 5 の 3・4 を満たせない。
  - 流れの数だけスレッドが要る（本数を縛らない・要件 1 の 6）。
- 見立て: 要件 5 を今の形で置くなら取れない。

### 案 B: 流れの置き場を、dispatcher と主のトークのスレッドが分け持つ（骨組み 6.5）

- 作り: dispatcher が置き場（`Arc<Mutex<…>>`）を持つ。主の 1 本が再生中はトークのスレッドが、無い間は dispatcher が、主の再生機と全部の流れを「次に配る時刻の早い順」に 1 件ずつ進める。主の再生機は `step` で 1 件ずつ進められるので、開く印の合図を配った直後に区間を始めて、区間の頭の合図を先に配れる。
- 良い所: 進めるスレッドがいつも 1 本なので、順が決まりで 1 つに決まる。スレッドは増えない。主のトークの今の作り（トークごとの駆動・閉じて join する順）を残せる。
- 悪い所・縛り:
  - `CuePlayer` はスレッドをまたげない（2.4）。置き場の流れは、`TimedSchedule` と `Send` の受け手の列を自分で持ち、配り・区切り・解き・先渡しを書き直すか、dola の再生機を `Send` にできる形へ直す。strict の覆い `StrictTap` も `Rc` を持ち、スレッドをまたげない（`drive.rs:205`・`:340-348`）。
  - 進める役の受け渡し（トークの始まり・終わり・`Done`・刻みの送りの失敗）で、刻みを落とさない決まりを新しく作る。
  - 1 本まるごとの頭の合図を「次の刻みを待たずに」配る（要件 5 の 2）には、dispatcher に時計を渡すか、主のトークのスレッドへ「今の時刻で 1 回進める」を頼む道が要る。
- 触る所: `dispatcher.rs`・`drive.rs`・新しい `areka-ghost/src/parallel.rs`・`areka-sakura/src/parallel.rs`・dola の 2 ファイル。

### 案 C: ゴーストに 1 本の再生のスレッドを置き、主のトークも流れもそこで進める

- 作り: トークごとに立てている駆動を、ゴーストに 1 つの長く生きる駆動に替える。その駆動が、主の再生機（高々 1 つ）と流れの列を持ち、刻みごとに時刻の順で進める。dispatcher は、枠の番号の管理と中継だけを続ける。
- 良い所: 全部が 1 本のスレッドの上に在るので、`Mutex` も受け渡しも `Send` の直しも要らない。順は作りで決まる。流れは `CuePlayer` をそのまま使えるので、区切りを解く道（f）と strict が主のトークと同じ形で書ける。
- 悪い所:
  - `drive.rs` の駆動の寿命と、dispatcher の「閉じて join してから次を始める」順の約束を作り直す。受け手の終わりの知らせが次の始まりより前に並ぶ約束（`user_break_cue.rs:137-147` ほか）を、1 本のスレッドの中の順で保ち直す。
  - `dispatcher_*_tests`・`drive_*_tests` の多くを書き直す。
  - 主の台本を読んで compile する間（今はトークのスレッドの中）、同じスレッドの流れが止まる。長い台本では流れの合図が遅れる。compile を別の所へ出す手当てが要るかを測る。
- 触る所: `drive.rs`・`dispatcher.rs`・`areka-sakura/src/contract.rs`（`TalkHandle`）と、案 B と同じ新しいファイル。

### 3 つの案の比べ

| | A | B | C |
| --- | --- | --- | --- |
| 要件 5（順と時刻） | 満たせない | 満たせる | 満たせる |
| 今の主のトークの作りへの直し | 小 | 中（進める手を差し替える） | 大（駆動の寿命を替える） |
| 新しい並行の約束 | 無（順が決まらないまま） | `Mutex` と受け渡し | 無 |
| 流れが使える部品 | `TalkDriver` | `TimedSchedule`（配りを書き直す）か、dola の直し | `CuePlayer` |
| スレッド | 流れの数だけ | 増えない | 増えない |
| 区切りを解く道（f） | 主と同じ | 書き直す | 主と同じ |

## 6. 規模とリスク

- **規模: L（1〜2 週間）**。brief の見立て（21〜28 タスク）と合う。入口の 13 か所・compile の区間・進める手・受け手 21 個の複製の決まり・区切りを解く道・検出点・文書 2 つが在る。案 C を取ると、主のトークの試験の書き直しのぶん増える。
- **リスク: 高**。理由は 3 つである。
  - 主のトークと流れを時刻の順に配る約束は、このコードベースに先例が無い。
  - 「複製＝トークの境界」を前提にした受け手が 5 つ在り、1 つでも漏らすと主のトークの `Status`・バルーン・中断の扱いが化ける。
  - `events.rs`（1,000 行）・`actor.rs`（984 行）・`steady.rs`（932 行）に空きが無い。

## 7. 設計の段へ持ち越す調べもの

1. 案 B を取る時の、流れの持ち方。dola の再生機を `Send` にできるか（受け手の箱の型を引数にする・`CueSink` に `Send` を付ける）。strict の覆いの `Rc` をどうするか。
2. 案 C を取る時の、主の台本の compile の時間。長い台本（数万字）で流れがどれだけ止まるかを測る。
3. 「次に配る時刻」の口を、起点の置き直しと区切りの後でも正しく答える形で dola に足す（`TimedSchedule` は末尾の項目の相対の時刻と起点を持つので、読むだけで出せる見込み）。
4. seriko の inbox のトークの列の容量の返し（`actor.rs:370-382`）が、流れの複製の `TalkEnded` で早く返っても害が無いか。流れの複製から届く起点の置き直しの知らせ（`OriginSet`・区切りを解いた流れが出す）が、主のトークの字の時刻を動かさないか（`looper` の `apply_origin_notice` は読んでいない）。
5. 位置の指令の預かり（`frame/move_hold.rs:386-401`）。パラレルの流れが運んだ指令の「運んだトークが終わったか」を何で読むか。バルーンの寿命の受け手を複製しないと、流れの終わりで `talk_ends` は進まない。
6. strict の控え。区間の表の合図の位置をどう控えるか（今は合図の通し番号 1 本）。
7. 交代モードの門（`dispatcher_hold.rs`・`ghost_swap/gate.rs`）。パラレルの開始は門を通さない形にする（仮定 10）。隠れている窓へ合図が当たった時の受け手の動きを確かめる。
8. `tick-gate-adoption`（未着手）が刻みを止める時、流れが残っている間は止めない約束を、どちらの spec が持つか。
9. `check_script` の種類の綴り。読み捨てと印の書き誤りを、今の `ignored`・`unpaired_tag` に乗せるか、新しい綴りを足すか（公開の値）。
10. `balloon-append-tags` が `compile.rs:472` の条件をどう変えるか。着地の後に、区間の表と 1 本まるごとの表に `ClearAll` を置かない形を合わせる。
11. SSP が `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` をどう読むか（仮定 11）。測った結果は 10 章。

## 8. 要件の討議に出す論点

答えで要件の文か作業が変わる物だけを挙げる。

1. **NOTIFY で送ったイベントの返事のパラレルの 1 本を再生するか**（要件 7 の 4・仮定 7）。pasta は、トークの最中の `OnSecondChange` の返事を再生したい。形は 4 章 g の 4 つ（NOTIFY の応答を読む・話している最中も GET で送る・SHIORI の post を使う・読まない）。`\![notify,…]` と同期の移動の `OnMoveComplete` の返事を同じに扱うかも決める。
2. **選り分けの既定**（仮定 2）。「表に在る物だけ当てる」か「表に在る物だけ捨てる」か。4 章 e の比べのとおり、置く所と表の形は同じで、違いは行の数（17 行ほどと、42 行ほど）と、書き忘れた時にどちらへ倒れるかである。
3. **表に名前の無いタグの扱い**。`\__w`（アニメーションの終わりを待つ）・`\![bind-noevent,…]`・`\![set,alignmentondesktop,…]`・`\![set,otherghosttalk,…]`・`\![embed,…]`。当てる側か、読み捨てる側か。
4. **`\![raise,…]`・`\![notify,…]`・`\![raiseother,…]`・`\![notifyother,…]` をパラレルの流れで当てるか**。骨組みは `\![raise]` を当てる側に置いた。要件の下書きは読み捨てる。当てるなら、kanade の番号の突き合わせ（今のトークと違う番号は送らない）を直す。
5. **区間の中の `\e`**。後ろに閉じる印が在る時、区間だけを終えるのか（閉じる印の後ろの主の台本は続く）、台本の全部を終えるのか（今の走査と正典の `\e` はこちら）。要件 2 の 3 と 3 の 7 の読み方が分かれる。
6. **区間の中の `\p[N]`（N が 2 以降）の名指し**。窓を出す働きまで当てるか、スコープの切り替えだけにするか。
7. **1 本まるごとの頭の合図を、次の刻みを待たずに配る**（要件 5 の 2）。今の主のトークは最初の刻み（最大 50 ミリ秒後）で始まる。主のトークより厳しい約束を置くか、「届いた後の最初の刻みで」に緩めるか。置くなら dispatcher に時計を渡す。
8. **`Tag` つきの post の台本がパラレルの 1 本だった時の完了の知らせ**（`OnHostComplete`）。今は再生したトークの終わりを待って送る。パラレルの流れは終わりを知らせない（仮定 9）。すぐ「完了」で返すのか・流れの終わりで返すのか・返さないのか。
9. **外からの台本の受け付けの門**。今は「普段の状態」（起動の挨拶の間・終了と切り替えの保留の間は受けない）でだけ受ける。パラレルの 1 本も同じ門に掛けるか（要件 7 の 1 は「どの入口でも同じ」、6 の 4 は「別れの挨拶の間は止めない」と書く）。
10. **`OnTranslate` をパラレルの 1 本にも掛けるか**（仮定 9）。掛けると、ホバーの返事のたびに SHIORI への往復が 1 回増える。
11. **入口の一覧に SHIORI の post（SEND と NOTIFY）を足す**（要件 7 の 1）。今の一覧に無い。
12. **利用者の中断と、区間が始めた時間つきの窓の動き**。要件 6 の 2 は流れを止めないと書く。今の作りは、中断したトークの番号を持つ動きを終わりの値へ飛ばす。区間の流れに主と別の識別を持たせる前提を、要件に 1 行で書くか（設計の縛りになる）。

## 9. 確かめた物と、確かめていない物

- **実行して確かめた物: 0 件。**
- **コードを読んで確かめた物**: 2 章と 4 章に `ファイル:行` で挙げた所。全文を読んだのは `areka-talk/src/lib.rs`・`areka-ghost/src/{dispatcher, dispatcher_hold, sink, script_raise_sink}.rs`・`areka-sakura/src/{compile, drive}.rs`・`areka-parsers/src/sakura/{model, decode}.rs`・`dola/src/cue/schedule.rs`・`areka-runtime/src/consumer_ledger.rs`・`areka-kanade/src/schedule/{move_complete, script_raise, wait_queue, talk_spoken, start_kind}.rs`・`areka-kanade/src/actor_move_complete.rs`・`areka-seriko/src/actor_sink.rs`・`areka-session/src/ghost_swap/gate.rs` である。ほかは当たった腕の前後を読んだ。
- **読んでいない・見立てだけの物**:
  - 3 つの案の作りは、どれも机の上の見立てである。型が実際に組めるかは試していない。
  - seriko の `looper` の起点の置き直しの中身・文字の層が `Upcoming` と `TalkEnded` で何をするか・交代モードの `board.rs` の中身。
  - kanade の `boot.rs`・`close.rs`・`change.rs` は、`StartTalk` を組む行の前後だけを読んだ。「台本が無かった時の道」へ分けられるかは、設計の段で 1 か所ずつ確かめる。
  - `balloon-append-tags`・`talk-fast-forward`・`sound-canon-tags`・`seriko-script-triggers` の文書は、brief の当たった行だけを読んだ。
  - pasta の依頼書と取り決めの原文は読んでいない（brief の写しに依った）。pasta が SHIORI の post を使えるかは確かめていない。
  - SSP でトークの最中に印つきの 1 本を送った時の割り込み方（10 章）。

## 10. SSP の測り（仮定 11・進行役が 2026-12-22 に測った）

- 測り方: SSP は起きていなかったので進行役が起こし、MCP の `sakurascript`（strict つき）で台本を 3 本送り、`dump_balloon` と `get_log`（error）で読んだ。ゴーストは SSP が起動時に出した 1 体で、測りの後に SSP を落とした。
- 結果:

| 送った台本 | バルーンの見え方 | strict の記録 |
| --- | --- | --- |
| `\![parallel]\0\s[0]ABC\e` | 「ABC」が出る（普通のトーク） | `unknown command (parallel) at position 0` が 1 件 |
| `\0X\![parallel,1]\s[0]Y\![parallel,0]Z\e` | 「XYZ」が出る（区間の中の字も出る） | 同じ記録が 2 件（位置 3 と 23） |
| `\![parallel]\0\s[0]\_w[300]\s[0]\e` | 前の「XYZ」が消えて、字の無いバルーンになる | 同じ記録が 1 件（位置 0） |

- 読み取れること:
  - SSP は `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` を知らない命令として読み飛ばし、ほかのタグと字をそのまま再生する。仮定 11 のとおりである。
  - 印の在る台本は、SSP では普通のトークになる。字の無いパラレルの 1 本でも、SSP では前の台詞を消す。同じ台本を SSP へ流すゴーストは、今の台詞が消えることを見込んで書く（pasta は areka 以外へ印を出さない形にする、と pasta の側が見立てている）。
  - 区間の中のタグは、SSP では主のトークの続きとして順に再生される。区間の中の待ちのぶん、後ろの台詞は遅れる。
- 測っていない物: トークの最中に印つきの 1 本を送った時の割り込み方（SSTP の受け方の話で、印の読まれ方とは別である）。

## 11. 要件の討議の結果

8 章の論点は要件の討議で全部決まった。決めの一覧は `requirements.md` の「討議で決めたこと」の表に在る。本書の中の「仮定 1」〜「仮定 10」は、下書きの時の番号で、今は同じ表の決めを指す。下書きから変わった決めは次の 4 つである。

- パラレルの 1 本は、届いた時点ですぐではなく、主のトークと同じく届いた後の最初の刻みで始める（要件 5 の 2）。
- パラレルの 1 本に `OnTranslate` を掛けない（要件 7 の 7）。
- `Tag` つきで届いたパラレルの 1 本は、流れが終わった時に `OnHostComplete` を送る（要件 7 の 11）。
- 書ける物の表に `\![bind-noevent,…]`・`\![set,alignmentondesktop,…]`・`\__w`・pasta の取り決めの `\![play,pos／zorder／scale／alpha／crop,…]` と `\![play,sound,fade,…]` を足した（要件 3 の 1）。

7 章の設計の段へ回す事項は、そのまま `/kiro-design` で決める。討議で足した次の 2 点も設計の段で決める。

- `OnTranslate` の結果の先頭に `\![parallel]` が付いた台本の扱い（パラレルの 1 本かどうかは `OnTranslate` に掛ける前の台本で決める）。
- `Tag` つきのパラレルの 1 本が、終わる前に止められた時の `OnHostComplete` の扱い。

## 12. 設計の段の調べと決め

- 調べの種類: 今ある作りへの足し込みと作り替え（Complex Integration）。外のクレートと外の API は足さないので、外の文書は引いていない。コードを読み、`balloon-append-tags` の設計と作業場のコード（ブランチ `claude/kiro-start-balloon-append-tags-f3ee44`）を読んだ。ビルドとテストは回していない。
- 使ったスキルと決まり: `kiro-spec-design`（`design-principles.md`・`design-discovery-full.md`・`design-synthesis.md`・`design-review-gate.md`）と `japanese-writing`。
- 決めの中身は `design.md` に書いた。この章は、決めの根拠になった事実と、比べた案を残す。

### 12.1 2 章・4 章の記述を直す事実

- `close.rs:313` は試験のコードである。本番で `Action::StartTalk` をじかに組むのは 4 か所（`boot.rs:284`・`close.rs:112`・`change.rs:263`・`change.rs:416`）。`close.rs:112` の `start_close_talk` は `close.rs:70`（`OnClose` の返事）と `close_all.rs:22`（`OnCloseAll` の返事）から呼ばれる。
- 段の続きのイベントは「台本が空なら次の段」ではなく、返事が `NoContent` の時に送られる。`Value` は、空の文字列でも、段を止めて台本として再生される。台本の空を見るのは、外から頼まれたイベントの返事・選択肢の `script:`・`\![raise]` とほかのゴーストのイベントの返事・翻訳の預けだけである。
- `StartKind` を読むのは交代モードの門（`areka-session/src/ghost_swap/board.rs`）だけで、kanade の中では書くだけである。
- 入口の腕は、翻訳（`OnTranslate`）の往復より前に、相・番号・選択肢の帳簿を決めている（`translate.rs:180-181`）。
- seriko の受け箱に上限は無い（`areka-actor/src/retained.rs`）。「容量を返す」は、伸びた確保分を、積み残しが無い時にだけ返す働きである。`TalkEnded` が合図の流れている最中に届いても、何も失わず、seriko の状態も変わらない。
- seriko の起点の置き直しの知らせ（`OriginSet`）は、流れの識別を持たず、全部のスコープの字の時刻を動かす（`looper.rs:424-429`・`talk.rs:130-144`）。
- seriko は、`\s` と着せ替えを、受け箱に届いた順にその場で当てる。合図の時刻で予約しない。`\s` は、そのスコープの字の行き先も動かす（`looper_trigger.rs` の `follow_surface`）。同じ読みを文字の層も行う。
- 時間つきの窓の変化は、トークの番号を `u64` の札として持ち、利用者の中断はその札の変化だけを終わりへ飛ばす（`frame/timed_core.rs:128`）。番号 0 と番号なしは飛ばさない。
- 利用者の中断が UI へ届く時、トークの番号は付いていない。飛ばす番号は、バルーンの出し入れの状態が `TalkStarted` から覚えた 1 つである。
- 位置の指令の預かりの「運んだトークが終わったか」は、`talk_ends`（届いた `TalkEnded` の数）が指令の届いた時の値より進んだかで読む。区切りを解く札を持つ指令だけは、合図の終わりの時刻で読む（`frame/move_hold.rs:384-401`）。`talk_ends` は `frame/move_base_wait.rs:162` も読む。
- トークのスレッドは、もう dispatcher ごとの使い回しのスレッド（`ActorCarriers`）の上で回っている。トークごとに OS のスレッドは立たない。
- panic の設定は `unwind` である（`Cargo.toml:67`）。トークのスレッドの panic は `catch_unwind` で受けられ、join が `Err` を返す（`areka-actor/src/spawn.rs`）。
- 交代モードは、隠れている席の窓を壊さずに隠す（`ghost_swap/windows.rs:43-60`）。隠れている席の空でない台本の開始は門が持つ。隠れている席への移動の終わりは、知らせを送らずに札をその場で解く（`frame/move_complete.rs:45-65`）。隠れている間に新しく出した窓が見えないかは、読んで確かめられていない。
- `tick-gate-adoption` が省くのは wintf の画面の更新ごとの巡りで、ゴーストの ticker（50 ミリ秒）ではない。ticker に「何か再生中か」の判定は無く、刻みは無条件に出る。受け手は送る時に `TickWaker` で巡りを起こす。
- `check_script` の診断の種類は 7 つで、文面と行の表は `doc/ssp-mcp/areka-tools.md` ⑶ に在り、`crates/areka/src/runtime_tests/strict_judges_tests.rs` が表とコードを突き合わせる。
- `spawn_talk`・`talk_handler` は、ほかのクレートの試験（`areka-seriko/tests/common/mod.rs`・`areka-runtime/src/strict_judges_tests.rs`・`areka/src/runtime_tests/strict_judges_tests.rs`・`areka-sakura/tests/sleep.rs`）が使う。

### 12.2 `balloon-append-tags` の着地の後の形（前提）

- 頭の全消しの条件は「合図が 1 つでも在り、追記の台本でない」の 1 か所。字の無い台本でも全消しは置く。
- `Instruction::Append`（`\C`）・`Instruction::NoChoiceTimeout`（`\*`）が足される。`compile_carrying` が足される。
- kanade の `start_talk` が、枠を替える時に選択肢の帳簿を控えへ移す。出口の決まり `choice_carry::settle` は `Action::StartTalk` を見る。
- dispatcher は、待ちを引き継ぐ開始で、古いトークへ `SakuraMsg::KeepChoiceWait { reply }` と `Close` を送り、join の後に返事を読む。「待ちを残す知らせは、今のトークが自分の受け口から出す。原本の受け口から出すと、別のスレッドで動く今のトークの残りの知らせを追い越す」と書いてある。
- 行数: `dispatcher.rs` 658・`drive.rs` 794・`compile.rs` 667・kanade の `actor.rs` 988・`steady.rs` 935・`mod.rs` 823・`runtime.rs`（dola）433。

### 12.3 骨格の比べ（5 章の案 B と案 C）

| 見る所 | 案 B（置き場を分け持つ） | 案 C・別のスレッド | 案 C・dispatcher のスレッドが兼ねる（採った） |
|---|---|---|---|
| 合図の順 | 鍵の決まりで保つ | 作りで決まる | 作りで決まる |
| 流れの部品 | `CuePlayer` を `Send` にするか、配りを書き直す。strict の覆いを `Arc<Mutex<…>>` へ | `CuePlayer` のまま | `CuePlayer` のまま |
| 進める役 | トークの始まりと終わりで渡す。完了の知らせと刻みの行き違いで、流れが刻みを 1 回落とす場合が残る | 1 本 | 1 本 |
| 古いトークの終わりの知らせと、次のトークの始まりの知らせの順 | join で保つ（今のまま） | 閉じた答えを待つ往復で保つ | 呼び出しの順で保つ |
| 待ちの引き継ぎ（`balloon-append-tags`） | 返事の線（今のまま） | 返事の線 | 関数の戻り値 |
| 区切りを解いた流れをその場で進める | dispatcher と主のトークのスレッドが同時に配らない決まりが要る | 再生のスレッドの中 | 同じスレッドの中 |
| 台本の読みと compile の間 | 主のトークのスレッドが流れも進めるので、流れは待つ | 流れは待つ。dispatcher の中継は待たない | 流れも dispatcher の中継も待つ |
| panic | トークのスレッドで閉じ込める（今のまま） | 再生のスレッドが止まる。起こし直しが要る | `catch_unwind` で包んで作り直す |

- 案 B と案 C・別のスレッドは、どちらも「2 本のスレッドが同じ受け手の線へ送る」形が残る。`balloon-append-tags` の設計が書いている追い越しの注意は、この形から出ている。
- 台本の読みと compile の間に流れが待つ点は、3 つの形で同じである。差は dispatcher の中継（押下の選択を kanade へ取り次ぐ・門の放し）が待つかどうかだけである。

### 12.4 決め

決めの文は `design.md` に在る。ここには、比べた別の形と、選んだ理由だけを書く。

| 決め | 比べた別の形 | 選んだ理由 |
|---|---|---|
| 流れの識別は `FlowId`（主のトーク・パラレルの流れ）と `ParallelId`（1 本・区間） | 主のトークの番号に区間の順番を添えた 1 つの型 | 区間が主のトークと同じ番号を持つと、利用者の中断が区間の窓の動きを飛ばし、区切りの解きが主のトークへ行く（4 章 f）。型で分ければ、kanade は流れを覚えずに「パラレルの流れの移動」を通せる |
| kanade の開始は `Action::StartParallel(StartTalk)`（別の腕） | `StartKind` に 3 つ目の値を足す | 出口の決まりの多くは `Action::StartTalk` を「主のトークの開始」として数える（封・バルーンのイベントの控え・完了の札・待ちの引き継ぎ・交代モードの門・dispatcher の閉じ）。値を足す形では、名指しで外し忘れた決まりが、パラレルの 1 本を主のトークとして黙って数える。別の腕なら、名指しした 4 つの決まりだけが効く |
| 流れに複製する受け手は、登録の所の並び `parallel_sinks` で名指す | 受け手の trait に「流れに加わるか」の口を足す・寿命の受け手だけを除いて全部複製する | 多くの受け手は `Clone` の一括の実装に乗っていて、口を上書きできない。全部複製する形では、寿命を数える受け手を足した spec が除き忘れると、主のトークの始まりと終わりが化ける。並びで名指せば、足し忘れは「そのタグが流れで効かない」側へ倒れ、突き合わせの試験で見つかる |
| 流れ用の受け手の口は `begin_flow`（`begin_talk` と別） | `begin_talk` の番号を `FlowId` へ替える | 別の口なら、主のトークだけの受け手 4 つのファイルを変えずに済み、それらに流れの番号が渡る道が型の上で無い |
| 区間は主の表と別の表にし、主の表に「区間を始める合図」を 1 つ置く | 同じ表に時刻をずらして混ぜる・再生機に「次に配る項目の添字」の口を足して合図を置かない | 同じ表では、主のトークが選択肢で止まると区間も止まる（要件 6.3）。合図は今も `\![parallel,1]` が運び手として配られているので、受け手から見た列は変わらない |
| 読み分けは命令ごとの表 `read_all` を 1 回作り、compile と `check_script` が使う | compile の走査の中に条件を書き、`check_script` は同じ条件を書き写す | `check_script` は `\e` で止まらず、compile は止まる。走査の形が違う 2 つが同じ答えを使うには、走査の外の表が要る。アンカーの対応の判定と名指しの先読みも同じ表を読む |
| 腕の無いタグ（`Raw`）は、流れでも今の `raw_ignored` のまま | 綴りからタグの名前を取り出す表を作り、流れ専用の記録を出す | `Raw` は主のトークでも合図にならない。記録には綴りの頭が載っている。腕ができた時に、列挙子を全部並べた読み分けが、決めを強制する |
| 検出点は今の `kind` の綴り 3 つに乗せる | 新しい綴り（たとえば `parallel_ignored`）を足す | 綴りは MCP の公開の値で、利用者は綴りで分ける。文面で場合を分ければ、今の利用者の分け方が壊れない |
| strict の控えは表ごとに 1 組 | 区間の検出点を、主の表の「区間を始める合図」の順番へ全部結びつける | 表ごとなら、流れが進んだ所までの検出点だけが記録に出て、止められた流れの残りは出ない。主のトークの打ち切りと同じ決まりになる |
| 位置の指令の預かりは、主のトークは通し番号のまま、流れは同じ線の終わりの知らせ | 主のトークも識別で読む・流れも通し番号で読む（流れの終わりで `talk_ends` を進める） | 流れはバルーンの寿命の受け手を複製しないので `talk_ends` は進まない。進めると `move_base_wait.rs` の読みと、主のトークが運んだ指令の判定が流れで変わる。主のトークの判定を識別へ替える形は、印の無い台本の判定を作り替えるので、討議の議題に残した |
| 流れの `\s` は字の行き先を動かさない（`SerikoMsg::ParallelCue`） | 流れの `\s` も字の行き先を動かす | 字の行き先を読むのは文字の層と seriko の字の列で、文字の層は流れの合図を受けない。片方だけが読むと、字の現れる時刻と口パクの時刻がずれる |
| 流れ用の seriko の複製は、起点の置き直しを送らず、容量の返しは送る | どちらも送らない | 置き直しは主のトークの字の時刻を動かす。容量の返しは、積み残しが無い時にだけ働くので害が無く、流れだけが走るゴーストでも確保分が返る |
| 交代モードの門に問わない | 門に「パラレルは通す」を足す | 門は `StartTalk` の `kind` と台本の空を読み、通した開始を「再生中」と数える。問わなければ、順番も「再生中」も変わらない |
| `Tag` つきの 1 本の完了は `ParallelDone` で受け、止められた時と降ろす時は `interrupted` | 止められた時は送らない・`204`（捨てた）で送る | 今の `OnHostComplete` は、再生したが最後まで行かなかった台本に `interrupted` を付ける。同じ語に乗せれば、SHIORI の側の読み方が増えない |
| dola に足すのは `next_due` だけ | `pending_payloads` の公開・`CuePlayer` を `Send` にする | 案 C では、流れが `CuePlayer` をそのまま使うので要らない |

### 12.5 まとめ直し（一般化・作るか使うか・削る）

- **一般化**: 「パラレルの 1 本」と「パラレルの区間」は、受け手・再生機・止め方が同じ「流れ」1 種類にした。違うのは、始まる時刻の決め方（最初の刻み・合図の発火時刻）と、終わりを kanade へ知らせるかだけである。
- **作るか使うか**: 流れの再生は今の `CuePlayer` を使う。時刻の順の合流だけを新しく作る。合流の手は 1 件ずつの線形の探しで、外のクレートは使わない。
- **削った物**:
  - 骨組み（`02-parallel.md`）の置き場の鍵・進める役の受け渡し・`TimedSchedule` の上の配りの書き直し。
  - `pending_payloads` の公開。
  - 流れの専用の「読み捨ての綴りの表」（`Raw` の綴りを見分ける表）。
  - kanade の「走っている流れ」の帳簿。kanade が持つのは `Tag` の札だけである。
  - ゴーストの ticker への「流れが残っているか」の口。ticker は今も止まらない。

### 12.6 危うい所と手当て

- **主のトークの駆動の作り替え**: トークごとのスレッドを本番から外す。手当て: `TalkDriver` の状態機械と完了の口の型は変えず、今の `drive_*_tests` と `dispatcher_*_tests` の確かめる中身を保つ。完了の知らせは今のまま dispatcher の受け箱を通す。
- **compile の間の遅れ**: 測っていない。手当て: 実装で数万字の台本の所要を測る。50 ミリ秒以上は記録に出す。
- **隠れている席の窓**: 流れが隠れている席へ当たる道は新しい。手当て: 実装で確かめる項目に入れた（`design.md` の Open Questions 9）。
- **行数**: kanade の `actor.rs` は残り 12 行、`steady.rs` は残り 65 行、`areka-runtime` の `frame/drain_resnap.rs` は残り 27 行。手当て: 足すのは呼び出しの行だけにし、本体は新しいファイルへ置く。
- **`balloon-append-tags` の着地の形のずれ**: 手当て: 着地の後、タスクの生成の前に 12.2 を引き直す。

### 12.7 7 章の事項の行き先

| 7 章の番号 | 決めの在る所（`design.md`） |
|---|---|
| 1（案 B の流れの持ち方） | 骨格の決め（案 C を取ったので要らない） |
| 2（compile の時間） | Performance & Scalability・Open Questions 2 |
| 3（次に配る時刻の口） | NextDue |
| 4（seriko の容量と起点の置き直し） | SerikoFlow |
| 5（位置の指令の預かり） | MoveFlow・Open Questions 7 |
| 6（strict の控え） | StrictPoints |
| 7（交代モードの門） | Dispatcher・Open Questions 9 |
| 8（刻みを止める spec との約束） | 前提と申し送り |
| 9（`check_script` の綴り） | StrictPoints・Open Questions 3 |
| 10（頭の全消し） | ScriptCompile・前提と申し送り |
| 11（SSP の読み方） | 10 章（測った） |

## 13. 設計の検証の後に確かめた事実

### 13.1 台本の読みと compile の所要

`areka_parsers::sakura::parse` と `areka_sakura::compile` を、字とタグの混ざった台本（台詞 3 つ・`\s`・`\w`・`\_w`・時間つきの `\![move]` を 1 組にして繰り返した物）に当て、5 回のうち最も短い所要を取った。

| 字の数 | 命令の数 | release | debug |
| --- | --- | --- | --- |
| 1 万 | 1,590 | 1.2 ミリ秒 | 10 ミリ秒 |
| 5 万 | 7,905 | 6.2 ミリ秒 | 38 ミリ秒 |
| 20 万 | 31,590 | 25 ミリ秒 | 151 ミリ秒 |
| 100 万 | 157,905 | 126 ミリ秒 | 672 ミリ秒 |

- 所要は字の数にほぼ比例する。release で既定の刻み（50 ミリ秒）を超えるのは約 40 万字からである。
- 測っていない物: strict の道（`parse_noted` と `compile_strict`）・受け手へ配る所要・実際のゴーストの台本。

### 13.2 字の行き先とバルーンの出し入れ

- 普通のバルーンは、そのスコープの窓がいま出している絵に箱が在ると、字の数を 0 と答えて窓を出さない（`crates/areka-emo-text/src/actor_box.rs` の `balloon_shown_glyphs`）。台本の `\s` の受け取りには従わない。
- 字の行き先は、文字の層に届いた `\s` だけで決まる（`crates/areka-emo-compose/src/text_route.rs` の `follow_surface`）。
- だから、絵だけが替わって文字の層に `\s` が届かないと、箱の無い絵から箱の在る絵へ替わった時に、字は普通のバルーン宛てのままバルーンが隠れる。逆向きでは、箱宛てのまま箱が外れる。pasta が出す `\p[0]\![parallel,1]\s[3]\![parallel,0]わっ` の形で当たる。

## 14. 設計の討議の結果

設計の討議の 9 件は、全部を推奨案で決めた。決めの一覧は `design.md` の「討議で決めたこと」の表に在る。下書きから変わった決めは次の 2 つである。

- **流れの `\s` と字の行き先**: 下書きは「流れの `\s` は字の行き先を動かさない」だった。13.2 の事実のとおり、それでは箱の有無が替わる絵で台詞が画面から消える。主のトークに書いた `\s` と同じ決まりで引き直す形へ改めた（要件 3.10・`design.md` の SerikoFlow と TextFlow）。採らなかった形は 2 つ。
  - 絵の番号だけを更新し、行き先はそのスコープに字が無い時と次の台詞の頭でだけ引き直す形。話している最中に一瞬だけ絵を替える演出で字の場所が動かないが、パラレルだけの決まりが 1 つ増え、「主のトークに書いたときと同じ働きで当てる」（要件 3.2）に例外ができる。
  - 下書きのままにして要件 3.2 に例外の文を足す形。絵の番号を覚える所が 2 つに割れる。
- **タスクの生成の時期**: `balloon-append-tags` の着地と main の取り込みの後にする。同 spec の、選択肢の待ちを引き継ぐやりとりの形（開始の 2 つの道と、開始の門が覚える指示の型）を、`Playback` の口と dispatcher の表がまだ受けていないためである。

設計の検証の重大な問題 3 つの扱い:

- 再生の完了へ着く決まり: 完了を、占有の終わりの時刻の 1 件として合流の順に入れる形に直した。
- 読みと compile の置き場: 13.1 の測りで決めた。
- `balloon-append-tags` の待ちの引き継ぎ: タスクの生成の前の引き直し 4 つとして `design.md` の「前提と申し送り」に書いた。
