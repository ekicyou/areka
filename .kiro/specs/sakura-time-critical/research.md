# ギャップ分析: sakura-time-critical

対象は `requirements.md`（2026-12-23 の下書き・未承認）と、`main` 取り込み後のブランチのソース（HEAD `e66aa09`）。行番号はこの時点の値である。Linux の環境でソースを読んだだけで、ビルドもテストも実行していない。SSP の振る舞いも測っていない。

## 1. まとめ

- 足りないものは 4 つある。`\t` の読み取り、区間の状態、マウスのイベントの抑止、ほかのゴーストへの断りの理由である。`Status` の語 `timecritical` と並び順は `status.rs` に既にあり、導出表の 1 行を埋めれば載る。
- **台本の先頭の `\t` には、合図が届く前にマウスのイベントが送られる隙間が確実にある**。再生は kanade とは別のスレッドで始まり、最初の合図が出るのは次の刻み（既定 50ms）である。合図だけに頼る作りでは要件 1.3 を満たせない。
- **`nouserbreakmode` と同じ UI 経由の旗をそのまま写すと、前の台本の旗が次の台本に残る**。要件 2.7・7.4・8.1 に反する。旗にトークの番号を付ければ、残った旗は効かなくなる。
- マウスのイベントが kanade へ入る口は 1 つ、ほかのゴーストのイベントが入る口も 1 つなので、抑止の判定を置く場所は 2 か所で済む。
- 規模は M（3〜7 日）、リスクは低〜中。要件 5 を含めて 10〜11 タスクで、見立ての 8〜11 に収まる。

## 2. 今のコード

### 2.1 `\t` の読み取り

| 段 | 今の動き | 場所 |
|---|---|---|
| 字句 | `t` は引数を取らないタグとして登録済み。`\t[注]` の `[注]` は本文になる | `crates/areka-parsers/src/sakura/lexer.rs:99-102` |
| 意味 | `decode_bare` に腕が無く、`other => decode_passthrough_bare` で `Raw` と「知らないタグ」の印になる | `crates/areka-parsers/src/sakura/decode.rs:247-287` |
| 合図への変換 | `Raw` は合図を作らず、`raw_ignored` の `warn!` を 1 件残す | `crates/areka-sakura/src/compile.rs:445-453` |

`\v` が先例になる。`decode.rs:281-284` で運搬名 `RAISE_TAG_CARRIER`（`model.rs:112`）の `GenericCommand` に写し、`compile.rs:299-307` がそのまま合図にする。同じ形なら `compile.rs` は変えずに済む。

**空の台本の扱いが変わる**: 今の `\t\e` は合図が 0 個なので、再生せずに終わる（`crates/areka-sakura/src/drive.rs:298-303`）。`\t` を合図にすると合図が 1 個になり、再生が始まる。`compile.rs:440-442` は、`\*` を合図にしない理由として「`\*\e` だけの台本が前の台詞を消してしまう」と書いている。`\t` も同じことになる。要件 1.5 の「変えずに読む」に触れるので、設計で決める（7 節の 9）。

### 2.2 台本の検査・台帳・既存のテスト

- `check_script` は、読み取りの印（`check_script_judge.rs` の `for note in &read.notes`）から `\t` を「知らないタグ」と報告する。合図に写した後は `judges.command_handled` が `consumer_ledger.rs` の `CANONICAL_ROWS` を引くので、行を足さないと「担当の無い命令」に変わるだけである。要件 8.4 には**読み取りの腕と台帳の行の両方**が要る。
- 網羅の台帳の `\t` は `status = "absent"`（`doc/ukadoc-coverage/ledger/sakura-script.toml:5539-5540`）。`Status` の行は残りの宛先として `timecritical→sakura-time-critical` を書いている（`ledger/shiori.toml:16042`）。
- **`\t` を「知らないタグ」や `Raw` と断定する既存のテストは見つからなかった**。`check_script_judge_tests.rs:89-92` の例は `\x`、`parse_bare_tag_tests.rs:31` からの一覧は `\_` で始まる綴りだけである。`t` が出るのは字句のテスト（`lexer_word_boundary_tests.rs:52-55`・`:198-202`）で、字句を変えなければそのまま通る。`shiori2_tests.rs:97`・`:220`・`:307`・`:313` は SHIORI/2 の通信の文字列で、台本を読まない。

`\t` と関係の無い所で、既存のテストに手を入れる必要が出る。

| テスト | 理由 | 期待値 |
|---|---|---|
| `crates/areka-kanade/src/status_derive_tests.rs:99` | `ExecutionSnapshot` の全部の欄を書いているので、欄を足すとコンパイルできない | 変わらない（新しい欄に `false` を入れる） |
| `crates/areka/src/mcp/get_status_tests.rs:69` | 同じ | 変わらない |
| `crates/areka-kanade/src/schedule/external_state_tests.rs:96`・`:133`・`:163` | `ExternalStates` の全部の欄を書いている。**旗をこの型に足す案だけ**で要る | 変わらない |
| `crates/areka/src/runtime_tests/zorder_wiring_tests.rs:49-51` | `runtime_sinks` の受け口の並びを逐語で比べている。**受け口をそこへ足す案だけ**で要る | **変わる** |
| `consumer_ledger_test_support.rs` の見本・本体の `consumer_ledger_agreement_tests.rs` の `match` | 台帳の行と担当の種類が増える | 見本と腕を足すだけ |

要件 8.2 は「期待値を変えずに」なので、案 C（4 節）なら満たせる。`brief.md` の「既存テストは 1 本も変えない」（60 行目）は、文字どおりには満たせない。

### 2.3 マウスのイベントの入口

利用者のポインターの操作は、必ず次の 1 本道を通る。

1. `MouseWiring::send_mouse`（`crates/areka-input/src/lib.rs:332-360`）が `KanadeMsg::Mouse` を送る。出入りと止まりも同じ関数を通る（`char_watch.rs:73-82`）。
2. `actor.rs:167` が `Input::Mouse` に写す。
3. `schedule/mod.rs:292-304` が相を見る。**`Steady` 以外は捨てる**（`mouse_input_ignored`）。起動の挨拶（`BootVersion`）・終了の挨拶・切り替えの台詞の間は、今もマウスのイベントは送られない。
4. `steady.rs:79-97` の `on_mouse` が、終了の保留（`pending_close`）と切り替えの保留（`pending_change`）の間は捨てる。
5. 移動・ダブルクリック・ドラッグの 4 種はここで GET を組む。解放・ホイール・出入りの 3 種は `mouse_events.rs:75` へ渡す。

要件の「この文書で使う語」が挙げる 14 語は、`events.rs:147-284` の許可表の `OnMouse*` と一致する。

**ボタンを離した後の続きの段**: `OnMouseUp` の後の `OnMouseClick` は `mouse_events.rs:153` の `on_click_reply` が送り、`Input::Mouse` を通らない。ただし 1 段目を送らなければ 2 段目は無い。また、1 段目の応答から 2 段目までは 1 つのメッセージの処理の中で進む（`actor.rs:357-408`）ので、途中に区間の始まりは割り込めない。要件 3.2 は入口の抑止だけで満たせる。

**要件 3.3（区間の前に送ったイベントの返事）**: 同じ理由で、GET の返事は kanade が次のメッセージを読む前に処理される。区間の始まりが GET と返事の間に入ることは無く、要件は追加の実装なしで満たされる。

**名前だけ同じイベント**: `\![raise,OnMouseMove]` は `Input::ScriptRaise`、MCP と post は `Input::SstpNotify` を通る。入口が別なので、要件 4.4 も追加の実装なしで満たされる。

**区間の後の出入り**: ポインターの位置の記憶は入力の側（`hover_region.rs:45-` の `plan_hover`）にあり、kanade が捨てても進む。要件 3.4〜3.7 も、kanade の側で捨てれば満たされる。区間の間に入った当たり判定からは、`OnMouseEnter` を送らないまま、後で `OnMouseLeave` だけが送られることがある（要件 3.6 の文のとおりの動き）。

### 2.4 ほかのゴーストのイベントの入口

1. 送り手の側 `crates/areka-session/src/other_ghost_raise.rs:96-148` が、受け手の kanade へ `KanadeMsg::OtherGhostEvent` を返信端つきで送る。
2. 受け手の `actor.rs:238-242` → `mod.rs:406-410` → `other_ghost.rs:22-51` の `on_event`。`drop_reason`（`change.rs:108-118`）が、定常以外・終了の保留・切り替えの保留を断る。
3. SHIORI への往復が無ければ、`actor_other_ghost.rs:40-42` が `NotAccepted` を返す。
4. 送り手の側の `other_ghost_failure.rs:31` の `reason_of` が `NotAccepted` を `notfound` にする。

足りないのは次の 2 つである。

- **断った理由を運ぶ値**。`OtherGhostOutcome`（`crates/areka-kanade/src/other_ghost.rs:23-32`）と `FailureReason`（`other_ghost_failure.rs:9-12`）に `timecritical` が無い。今の作りは「往復が無い＝`NotAccepted`」と見るので、`on_event` で断るだけでは `notfound` になる。`actor.rs:212` は `step` の前に受け付けの可否を控えており、同じ形で理由を控えられる。
- **`OnOtherGhostTalk` との区別**。`OnOtherGhostTalk` も**同じメッセージ**で届く（`other_ghost_talk.rs:48`）。区別は `from` が `None` か `Some` か（`other_ghost.rs:14-16`）。要件 4.5 は送り、要件 5.1 は断るので、判定に `from` を含める。

宛先が複数のときは宛先ごとに控えがあり（`PendingTag::slots`）、要件 5.3 はそのまま満たせる。失敗の Reference1 の名前は、`notfound` が書かれたゴースト名、状態の番号が受け手の本体側名である（`other_ghost_raise.rs:226-236`）。`timecritical` がどちらに従うかは要件に無い。

完了 `other-ghost-talk` の `design.md:789` は「`FailureReason` に腕を足し、`reason_of` の前に受け手の状態を見る 1 か所を足す」と申し送っている。送り手の側（UI のスレッド）で受け手の区間を知るには旗を UI にも持つ必要があり、送ってから届くまでに区間が始まると漏れる。受け手の kanade が判断するほうが確実である。

### 2.5 `Status` を組む場所

- 導出表は `status.rs:183-190`。`timecritical` は 186 行目の空き。並び順は `canonical_index`（同 45-54 行目）が決めるので、要件 7.1 の順は自動で守られる。
- 材料は `State::snapshot_with_choice`（`schedule/types.rs:363-372`）と `snapshot_without_talk`（同 376-384）が作る。後者は `nouserbreak` と同じく常に偽にすればよい。
- MCP の `get_status` は同じ `State::snapshot` を読む（`status_query.rs:53`）ので、要件 7.5 は追加の実装なしで満たされる。

## 3. 確かめた論点

### 3.1 台本の先頭の `\t` に隙間はあるか

**ある。** 根拠は順に次のとおり。

1. kanade は再生の開始を送ると同時に、`start_talk`（`mod.rs:178-187`）で相を `Steady{talk: Some}` にする。この時点からマウスのイベントは「話の最中」として GET になる。
2. SHIORI との往復の間、kanade はほかのメッセージを読まない（同期の往復・`actor.rs:357-408`）。体のダブルクリックの返事を待つ間に起きたマウスの移動は、受信箱に溜まる。
3. dispatcher の `play`（`crates/areka-ghost/src/dispatcher.rs:436-467`）はトークのスレッドに `Start` を渡すだけで、最初の合図は**次の `Tick`** で出る（`drive.rs:336-377`）。刻みの周期は既定 50ms（`crates/areka-ghost/src/ticker.rs` の `TickerConfig::default`）。
4. したがって、溜まっていた分と、次の刻みまでに起きた分は、どんな合図の経路でも合図より先に処理される。UI を経由する経路では、入力の段で取り出すまで（`user_break.rs:169-214`・`:241-246`）さらに 1 巡遅れる。

交代モードでは、開始の門（`dispatcher_hold.rs:28` の `admit`）が再生の開始を持つことがある。その間は隙間が 50ms より長くなる。

要件 1.3 を満たすには、kanade が再生を始める時点で台本の先頭を読む必要がある。先例は `KanadeConfig::read_append`（`msg.rs:700`）である。kanade は台本の読み取りのクレートに依存しないので、`fn(&str) -> …` を `areka-ghost` の `config.rs:33` から渡し、`choice_carry::settle`（`choice_carry.rs:12-52`）が出口で呼ぶ。`\t` も同じ形にできる。

**呼ぶ時点は翻訳の後でなければならない**。`OnTranslate` は台本を差し替える（`translate.rs:311-325`）。`choice_carry::settle` は `state.translate.is_some()` の間は待つので、同じ位置に置けば最終の台本を読む。列から始まる台本（`post_settle`）も、この位置より前に一括へ入るので漏れない（`mod.rs:236-238`）。

### 3.2 台本の終わりに旗が残るか

**UI を経由する旗は残る。**

- 自然な終わり: トークのスレッドは受け口を落としてから `TalkDone` を送る（`drive.rs:414-423`）。しかし旗は UI のスレッドを回り、`TalkDone` は dispatcher から kanade へ直接届く。`TalkDone` が先に着けば、その間に始まった次の台本に前の旗が付く。
- 置き換え: kanade は `start_talk` で新しいトークに替えた後も、前のトークが閉じて旗が下りるまで真の旗を持つ。**`OnTranslate` の要求の `Status`**（`translate.rs:225`）は新しいトークの最初の要求で、ここにも前の `timecritical` が載る。要件 7.4 に反する。
- 前の台本の「入る」の合図が、置き換えの後に着くこともある。

今の `nouserbreak` は、`types.rs:361-362` が「写しは UI の旗を遅れて追う鏡」と書くとおり、`talk_active` との積だけで守っている。話が続けて始まる場合は守れない。`Status` の 1 語が遅れるだけなら害は小さいが、`\t` の旗はイベントを捨てるので、`\t` の無い台本でなでなでの反応が消える。

**区間を「トークの番号」で持てば解決する**。今のトークの番号（`current_talk_id`）と一致するときだけ区間とみなす。要件 2.1・2.7・2.8・2.10 の終わりは、旗を下ろす処理を書かなくても成り立つ。`ScriptRaise` が番号を運び、置き換え済みなら捨てる先例がある（`script_raise.rs:29-34`）。

### 3.3 kanade の中で区間を終える必要があるのはどれか

番号で持つ前提での結果。

| 終わり方 | 番号だけで終わるか | 根拠と必要な処理 |
|---|---|---|
| `\e`・末尾（2.1） | 終わる | `on_talk_done` で相が `Steady{None}` になる（`steady.rs:856-874`） |
| 選択の受理（2.3・7.3） | **終わらない** | `OnChoiceSelectEx` を送る時点で、今のトークは元のまま。`Status` の材料を取る `steady.rs:338` より前に終える処理が要る。`script:` の選択肢は新しい番号になるので自動で終わる |
| バルーンのダブルクリック（2.4） | **すぐには終わらない** | 受理（`user_break.rs:90-97`）から `TalkDone` までの間は元のトークのまま。受理の時点で終える処理が要る。`OnBalloonBreak` は完了の後に送るので `timecritical` は載らない |
| 中断の無効化（2.5） | 続く | UI の側が断り、kanade へ何も送らない（`areka-input/src/user_break.rs:139-140`）。処理は要らない |
| 時間切れ（2.6） | 終わる | 台本の返事は `start_talk`、204 は `CancelChoice` → `TalkDone`（`steady.rs:617-674`）。`OnChoiceTimeout` の `Status` には載る |
| 置き換え・`\![raise]`（2.7・2.8） | 終わる | 番号が替わる。`\![raise]` の返事は置き換える側に入る（`events.rs:333-342`） |
| `\![raise]` の空の返事（2.9） | 続く | `script_raise.rs:59-62` は何も変えない |
| 終了・切り替え（2.10） | 終わる | `TalkDone` を経て別の相へ進む。強制終了でも `current_talk_id` が無くなる |
| ゴーストの読み直し（2.10） | 終わる | `State` はゴーストごとに新品で（`types.rs:281`）、受け口は古い kanade の送出端を持ったまま捨てられる |

**一度終えた区間が戻らないようにする必要がある**。中断を受理した直後に、同じトークの `\t` の合図が遅れて届くことがある。番号だけの記憶では区間に入り直してしまうので、「このトークの区間は終えた」という印も要る。

### 3.4 1,000 行の目安に近いファイル

`structure.md:184` は、本番とテストの両方で 1 ファイル 1,000 行以下とする。

| ファイル | 行数 | 本 spec で触るか |
|---|---|---|
| `kanade/src/schedule/events.rs` | **1,000** | 触らない。許可表も置き換えの述語も変えない。1 行でも足すと超える |
| `kanade/src/actor.rs` | **988** | 新しいメッセージの腕（1〜3 行）と、断りの理由の控え。残りは 12 行なので、処理は `actor_other_ghost.rs`（69）へ置く |
| `kanade/src/schedule/steady.rs` | 935 | 選択の受理に 1〜2 行 |
| `ghost/src/runtime.rs` | 891 | 受け口の登録に 1〜2 行（案 C） |
| `kanade/src/schedule/mod.rs` | 823 | `Input::Mouse` の腕と新しい腕で 10 行ほど |
| `sakura/src/drive.rs` | 794 | 触らない |
| `kanade/src/schedule/steady_choice_timeout_tests.rs` | 782 | テストは新しいファイルへ置く |
| `kanade/src/msg.rs` | 740 | 注入する関数の欄とメッセージで 10 行ほど |

`decode.rs`（494）・`status.rs`（387）・`user_break.rs`（125）・`consumer_ledger.rs`（462）には余裕がある。

## 4. 実装の案

### 案 A: 今の部品を広げる（UI 経由の旗・`brief.md` の見立て）

`NoUserBreakCueSink` を写した受け口を `runtime_sinks` に足し、UI の入力の段で畳んで `KanadeMsg::ExecutionState` で送る。

- ✅ 先例と同じ形で、`actor.rs` を変えずに済む
- ❌ 要件 1.3 を満たせない（3.1）
- ❌ 番号を付けないと要件 2.7・7.4・8.1 に反する（3.2）
- ❌ kanade だけが使う旗のために、UI の持ち物・取り出しの系・席への据え付けを足す。`zorder_wiring_tests.rs` の期待値も変わる

### 案 B: kanade が台本の文字列だけで決める

`ActiveTalk::script`（`types.rs:199`）に最終の台本があるので、注入した関数で `\t` の有無と位置を読む。

- ✅ 先頭の `\t` に隙間が無い。旗の配線が要らない
- ❌ 途中の `\t` にいつ達したかを kanade は知らない。再生の位置は、刻み・システム変数の展開・時間つきの移動の待ちで決まり、トークのスレッドだけが知る。単独では要件 1.1・1.2 を満たせない

### 案 C: 組み合わせ（番号つきの合図を kanade へ直接送る＋先頭だけ kanade が読む）

1. `\t` を運搬名の `GenericCommand` に写す。
2. `areka-ghost` に受け口を足し、`\t` の合図で**トークの番号つき**のメッセージを kanade へ直接送る。`ScriptRaiseCueSink`（`script_raise_sink.rs`・登録は `runtime.rs:804`）が先例。
3. `KanadeConfig` に「先頭が `\t` か」を読む関数を足し、`choice_carry::settle` と同じ位置で呼ぶ。
4. 区間の記憶は `State` の 1 欄（番号と、終えた印）。始める・終える・区間の間かの 3 つを新しい `schedule/time_critical.rs` に置く。先頭の読みと合図の両方が同じ番号で始めるので、2 回目は何も変えない。
5. 抑止は `Input::Mouse` の腕か `on_mouse` の先頭、断りは `other_ghost::on_event` の `drop_reason` の後に置く。

- ✅ 3 節の論点が全部解ける。UI の側は変えない。`runtime_sinks` の並びも変わらない
- ✅ 途中の `\t` の遅れは、トークのスレッドから kanade の受信箱までだけになる
- ❌ 始まりの入口が 2 つある。先頭の読みと実際の再生で「先頭」の解釈がずれないよう、同じ命令の列から判定する必要がある
- ❌ `KanadeMsg` の種類が 1 つ増え、988 行の `actor.rs` に触る

### 比べ方

| 観点 | A | A＋番号 | B | C |
|---|---|---|---|---|
| 1.1・1.2 途中の `\t` | ○（1 巡の遅れ） | ○（1 巡の遅れ） | × | ○ |
| 1.3 先頭の `\t` | × | × | ○ | ○ |
| 2.7・7.4・8.1 残った旗 | × | ○ | ○ | ○ |
| 触るクレート | parsers・runtime・input・session・kanade | 同じ | parsers・sakura・ghost・kanade | parsers・sakura・ghost・runtime（台帳の行）・kanade・session（要件 5） |
| 期待値の変わる既存のテスト | 1 本 | 1 本 | 無し | 無し |

設計では案 C を先に検討することを勧める。要件 1.3 を外す場合に限り、案 C の 2・4・5 だけの形も成り立つ。

ほかに、選択待ちの知らせと同じ完了の通り道（`drive.rs:496`）へ `\t` の知らせを足す形もある。`TalkDone` との順が保たれる利点はあるが、番号で持てば順に頼らずに済む。`drive.rs` の型の条件（`D: From<TalkDone> + From<ChoiceWaiting>`）とそのテストに広く触るので、利点が小さい。

## 5. 要件と資産の対応

「不足」は新しく作るもの、「確認だけ」は実装が要らずテストで固定するもの、「未決」は設計で決めるもの。

| 要件 | 使える資産 | 状態 |
|---|---|---|
| 1.1・1.2・1.4 | `\v` の写し方・`ScriptRaiseCueSink` | 不足 |
| 1.3 | `read_append` の注入 | 不足・未決（「先頭」の範囲） |
| 1.5 | `GenericCommand` は 0 秒の合図 | 未決（`\t` だけの台本） |
| 1.6 | 出どころの止めは `script_restriction.rs` の表に行があるものだけ | 確認だけ（表に足さない） |
| 2.1・2.6〜2.10 | 番号と `current_talk_id` の照合 | 不足（1 か所）と確認だけ |
| 2.2 | 選択待ちの間も今のトークは同じ | 確認だけ。クリック待ちは**今の areka に無い**（6 節） |
| 2.3・2.4・7.3 | `on_choice`・`on_user_break` | 不足（終える処理） |
| 2.5 | UI の側の判定 | 確認だけ |
| 3.1・3.8 | `on_mouse` の保留の守りと同じ形 | 不足 |
| 3.2〜3.7 | 1 つの入口・`plan_hover` | 確認だけ |
| 4.1〜4.5 | 入口が別 | 確認だけ（4.5 は `from` の区別が要る） |
| 5.1〜5.3 | `on_event`・宛先ごとの控え | 不足 |
| 5.4 | kanade はゴーストごと | 確認だけ |
| 6.1・6.2 | 無し。`parallel-visual-script` は `brief.md` と仮の設計だけ | 条件付き。先に着地するなら実装なし |
| 7.1・7.2・7.4・7.5 | `status.rs`・`types.rs`・`status_query.rs` | 不足（1 行と 1 欄） |
| 8.1〜8.3 | `schedule` の純粋な `step` のテスト群 | 不足（テスト） |
| 8.4 | 台帳の行と読み取りの腕 | 不足 |
| 8.5・8.6 | 直す行は 2.2 節と下の一覧 | 不足（文書） |

文書で直す行: `doc/ssp-mcp/get-status-diff-areka.md:11` と、旗の出る条件を並べた行／`doc/ssp-mcp/kanade-tools-diff-areka.md:16`（`\t` の最中に届いた台本）／`ledger/sakura-script.toml:5539-`／`ledger/shiori.toml:16042`／`doc/COMPAT_ARCHITECTURE.md` §8（新しい行）。

## 6. 要件の文で直しを検討する所

1. **2.2 のクリック待ち**: areka には `\x` が無い。`decode_bare` に腕が無く、`check_script_judge_tests.rs:89-92` は `\x` を知らないタグの例に使う。受け持ちの `click-wait-tag` は `brief.md` だけである。今は確かめられないので、「クリック待ちがある場合」の条件付きにするか、隣の spec への申し送りに移す。
2. **1.3 の「文字も待ちも無い」**: 展開すると空になる `%` の変数、`\_w[0]`、待つ形の `\![move]`、`\t` より前の `\![raise]` をどう数えるかが決まっていない。
3. **1.3 と 5.1 の組み合わせ**: 交代モードで再生の開始を門が持つ間も、「再生の開始と同時」に区間が始まると読める。隠れて順番を待つゴーストが、始まっていない台本の `\t` を理由に、ほかのゴーストの話しかけを断ることになる。`doc/COMPAT_ARCHITECTURE.md:579` は、順番待ちのゴーストへも送ると決めている。
4. **5.2 の名前**: Reference0 だけを定め、Reference1（ゴースト名か本体側名）を定めていない。
5. **3.3・3.2・4.4**: 矛盾は無い。kanade の作りから追加の実装なしで満たされるので、テストで固定するだけになる。
6. **`brief.md` との食い違い**: 「既存テストは 1 本も変えない」は 2.2 節の理由で文字どおりには守れない。要件 8.2 の「期待値を変えずに」が実態に合う。
7. **終了・切り替えの保留との重なり**: 区間の間に終了の保留もあるとき、5.2 の理由が `timecritical` か、今の `notfound` かが決まっていない。

正典の引用（正典 1〜7）は、2026-12-23 に ukadoc の MCP で引いた文と一致した。

## 7. 設計で決めること

1. 区間の始まりの経路（案 A＋番号・案 C）。
2. 旗を置く場所（`State` の新しい欄か `ExternalStates`）。後者は `external_state_tests.rs` の 3 か所に触る。
3. 先頭の `\t` とみなす範囲と、読む関数の置き場（`areka-sakura` の `append.rs` の隣など）。
4. 再生の開始を門が持つ間の扱い。
5. 終えた区間に戻らないための印の持ち方。
6. 抑止の判定を置く位置（保留の守りの前か後）。後から入るパッシブモードの抑え（`steady.rs:117-119` の `SEAM`）と並べられる形にするか。
7. 送らなかった記録の詳しさ。移動は回数が多い。今の保留の守りは `trace!`、`logging.md:29` も高い頻度の出来事を `trace!` とする。クリックだけ `debug!` 以上にするかを決める。
8. 断った理由を返す道（`OtherGhostOutcome` の新しい値と、`step` の前に控えるか、`State` に置くか）と、Reference1 の名前、保留と重なったときの優先順位。
9. `\t` だけの台本（`\t\e`）が前の台詞を消してよいか。よくなければ、先頭の `\t` は合図を作らない、などの形が要る。
10. 台帳の担当の種類（受け口が `areka-runtime` の外なら、`ScriptRaise` と同じ「runtime の外の担当」）。
11. MCP の `wait_user_response` の記録。`areka-input/src/lib.rs:358` は kanade が捨てるかを知らずに、マウスの操作を利用者の反応として残す。今の終了の保留でも同じなので、変えない選択もある。

12. 「先頭の `\t`」の判定で、展開すると空になる `%` の変数・`\_w[0]`・待つ形の `\![move]`・`\t` より前の `\![raise]` を文字や待ちに数えるか（要件 1.3）。
13. 要件 1.3 の「再生の開始」を、交代モードの門が開いた時点と読むための作り。先頭の読みはマウスの抑止だけに使い、断りと `Status` は再生の合図で始める形なら、kanade が門の状態を知らずに済む。

要件の精査（2026-12-23）で要件 2.2・5.2 を直し、5.4 を足した。6 節の 1・4・7 は解決済みである。元の 5.4（ゴーストごとの区間）は 5.5 に移った。議論で 1.4（交代モードの順番待ち）を足したので、元の 1.4〜1.6 は 1.5〜1.7 に移った。1〜6 節の要件の番号は精査の前のものである。

### 設計までに調べること

- 台本の先頭の運搬の合図が、バルーンと文字の層で前の台詞を消す条件（論点 9）。
- 開始の門が持つ間に、そのゴーストへ届くイベントの種類（論点 4）。
- SSP の振る舞い（区間の間のアンカー・`OnMouseLeave`・`\t` だけの台本）。測れなければ、要件 8.6 のとおり「測っていない」と記録する。

## 8. 規模とリスク

- **規模: M（3〜7 日）**。触るクレートは 6 つあるが、どれも先例のある小さな変更である。
- **リスク: 低〜中**。新しい技術は無い。始まりの順の扱いを誤ると、`\t` の無い台本の反応まで止まる。

案 C でのタスクの見積もり:

| 番号 | 内容 |
|---|---|
| 1 | `\t` の読み取り・運搬名・台帳の行・`check_script` のテスト |
| 2 | 先頭の `\t` を読む関数と、`KanadeConfig` への注入 |
| 3 | 区間の状態（`time_critical.rs`）と始まり |
| 4 | 選択の受理と中断での終わり |
| 5 | マウスのイベントの抑止と記録 |
| 6 | `Status` の `timecritical`（`get_status` を含む） |
| 7 | `areka-ghost` の受け口と登録 |
| 8 | 受け手の kanade の断りと理由の値（要件 5） |
| 9 | 送り手の側の理由の写し（要件 5） |
| 10 | 通しのテスト（終わり方・複数の宛先・先頭の隙間） |
| 11 | 台帳・差の表・互換の記録 |

要件 5 が増やすのは 8・9 の 2 つで、まとめれば 10 になる。**8〜11 に収まるが、上限に近い**。`parallel-visual-script` が先に着地して要件 6 の実装が要る場合は、1 つ増えて 11〜12 になる。要件 5 を外せば 9 前後になる。

Windows でのビルド、全体のテスト、実機での確認は、この分析では済んでいない。

## 9. 設計の調査と決定（2026-12-23）

### 9.1 要約

- **種類**: 既存の作りの拡張（軽い調査）。外部の依存と新しい技術は無いので、Web の調査はしていない。
- **使った手引き**: `kiro-spec-design` の `design-discovery-light`・`design-synthesis`・`design-review-gate`・`design-principles` と、`japanese-writing`（日本語の書き方）。
- **一番大きい結果**: ギャップ分析が候補にした形（合図をメッセージで送り、先頭の読みはマウスの抑止だけに使う）は、要件 1.3・7.1・1.4 を文のとおりに満たさない。再生の進み具合を共有の置き場に書く形へ替えた。
- 1〜8 節の主張のうち設計が使うものは、ソースを読み直して確かめた。ビルドとテストは実行していない。

### 9.2 調べたこと

| 問い | 分かったこと | 根拠 | 設計への影響 |
|---|---|---|---|
| 候補の形は、待たないゴーストで 7.1 と 1.3 を満たすか | 満たさない。最初の合図は開始の次の刻み（既定 50ms）で出るので、その間は `Status` に載らず、ほかのゴーストも断らない | `drive.rs:336-377`・`ticker.rs:66-75` | 合図だけに頼らない |
| 候補の形は、待つゴーストで 1.4 を満たすか | 満たさない。隠れたゴーストは窓の側でマウスが止まっているが（`ghost_swap/windows.rs:44`）、**表示中のゴースト**も話していないときの台本は待つ。その間マウスのイベントが止まり続ける | `ghost_swap/board.rs:316-319`・`areka-input/src/lib.rs:338-347` | 門の答えを kanade が知る必要がある |
| 再生の開始を、門の答えの後・最初の刻みの前に知る口はあるか | ある。`play` が受け口の `begin_talk` を、トークのスレッドを起こす前に呼ぶ。放した開始も `play` を通る | `dispatcher.rs:405-420`・`:436-467` | `begin_talk` で書く |
| 置き場の書く順は入れ替わらないか | 入れ替わらない。次の開始を門に問う前に、古いトークを join する | `dispatcher.rs:347-358`・`:525-` | 順の番号は要らない |
| 共有の値を kanade が読む先例はあるか | ある。通信中の数をメッセージごとに写す | `actor.rs:143-144` | 同じ所で写す |
| 中断を受けたことを表す控えはあるか | ある。`user_break_talk` は受理から完了まで立つ | `user_break.rs:90`・`:105-110` | 中断の終わりは、この控えを見るだけで足りる |
| 運搬の合図が前の台詞を消す条件 | 合図が 1 つでもあれば、`compile` が先頭に `ClearAll` を置く | `compile.rs` の走査の後の `if !append && !cues.is_empty()` | `\t` だけの台本は合図を外す |
| `\t` の合図でほかの受け口が何かするか | しない。`\v` と同じく、名前の合わない運搬の合図は読み飛ばす | `areka-emo-text/src/state.rs:625-642`・`areka-seriko/src/looper_trigger.rs` の最後の腕 | 受け口の側は変えない |
| `parallel-visual-script` とぶつかるか | ぶつからない。仮の設計は、パラレルの受け口の並びを主と分け、書けない運搬の合図を `warn!` で捨てる | `provisional-design.md:140-142`・`:178` | 後に着地する側がすることを 3 つに絞った |

### 9.3 まとめて考えたこと（synthesis）

- **一般化**: マウスの抑止・`Status`・ほかのゴーストへの断りは、どれも「今のトークが区間の間か」を問う。判定を 1 つの関数 `stage` にまとめた。置き場は「再生の進み具合」という一般の値にしたが、段は今の要件が使う 3 つだけにした。
- **作るか使うか**: 新しい部品は使わない。`\v` の写し方・`begin_talk`・`choice_wait_dropped` の配り方・`read_append` の渡し方・`sync_online`・`sstp::accepts` の控え方を、それぞれ先例として使う。
- **減らしたもの**: `KanadeMsg` の新しい種類、`TalkMeta` の新しい欄、`user_break.rs` への変更、パッシブモードと共通の抑止の仕組み。

### 9.4 決めたこと

7 節の番号に対応する。

| 7 節 | 決め | 理由 |
|---|---|---|
| 1 | 共有の置き場＋先頭の読み | 9.2 の 1〜3 行目。比べた表は `design.md` の Architecture にある |
| 2 | `State` の新しい 1 欄。`ExternalStates` には足さない | `ExternalStates` は UI が送る写しで、書き手が違う。`external_state_tests.rs` にも触らずに済む |
| 3・12 | 「再生の起点と同じ時刻に `\t` へ達する台本」を先頭とみなす。読む関数は `areka-sakura/src/time_critical.rs` | `compile` の時刻と突き合わせて確かめられる。`\_w[0]`・`\![raise]`・`\q` は時間を使わないので先を読む。`%` の変数は値を知らないので文字とみなす |
| 4・13 | 門が待たせたことを `start_held` で書き、放して始まるまで区間にしない | 要件 1.4 の文のとおりになる |
| 5 | 選択は `ended` の番号、中断は `user_break_talk` | どちらも置き場より先に見るので、遅れた `\t` で戻らない |
| 6 | 終了と切り替えの保留の守りの次。パッシブモードの抑えは隣に並べる | 抑える語が違うので、共通の仕組みにすると分岐が増えるだけになる |
| 7 | `OnMouseMove` は `trace!`、ほかは `debug!` | 送ったときの記録の詳しさにそろえた |
| 8 | `OtherGhostOutcome::TimeCritical`。殻が `step` の前に控える。Reference1 は本体側名、保留があれば今の理由 | 要件 5.2・5.4。控え方は `sstp::accepts` と同じ |
| 9 | 前の台詞を消さない。`compile` で合図を外す | 要件 1.6。今の動きも変わらない |
| 10 | 担当 `TimeCritical` を新しく足す | `\t` は SHIORI へ送らないので、`ScriptRaise` の説明に合わない |
| 11 | 変えない | 今の終了の保留でも、kanade が捨てるかを見ずに残している |

採らなかった形: 門の答えを kanade が同期で待つ形は、kanade と dispatcher の間に新しい往復が要るので採らない。`compile` を kanade の側で呼んで先頭を読む形は、同じ警告の記録が 2 回出るので採らない。

### 9.5 リスクと備え

| リスク | 備え |
|---|---|
| 再生を頼んでから dispatcher が答えを書くまでの間、門が待たせる開始でもマウスのイベントが止まる | スレッドの受け渡しと、古いトークの join の間だけである。`design.md` の「仮の決め」の 1 に挙げた |
| 後から `StartTalk` を主でないトークに使うと、先頭の控えが上書きされる | Revalidation Triggers に書いた。仮の設計は別の指示 `StartParallel` を使う |
| `actor.rs` が 989 行になる | 殻のテストは `tests/kanade/` に置き、`actor.rs` にテストの宣言を足さない |
| SSP の振る舞いは測っていない | 要件 8.6 のとおり、そのことを §8 に書く |

### 9.6 設計の見直しの結果

- 機械の確認: 要件の 48 個の番号は、すべて対応の表にある。境界の 4 節と、ファイルの計画は埋まっている。
- 1 回目で直した所: 先頭の読みと `compile` の時刻を突き合わせるテスト（H1）で、知らせを待つ長さ 0 の `\![move]` が例外になることを書き足した。行番号のずれも直した。
- 2 回目は直す所が無かった。
