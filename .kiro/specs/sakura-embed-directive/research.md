# ギャップ分析: sakura-embed-directive

- 作成日: 2026-12-30
- 対象: `requirements.md`（下書き・未承認）と、ブランチ `claude/kiro-start-sakura-embed-directive` の今のコード
- 調べ方: Linux のクラウドのセッションで、ソースを読んだだけである。Windows のビルドとテストは走らせていない。SSP の実機も測っていない。外部の資料は調べていない（ukadoc の文は要件の引用のまま使った）。
- この文書は選択肢と材料を並べる。決めるのは要件の討議と設計である。

## 1. 要約

- **待ちと往復の部品は在る。** 外から解くまで再生を止める区切り（`BarrierKind::WaitForRelease`）、解いた時刻に合わせて後ろの時刻をずらす口（`CuePlayer::resolve_release`）、往復の後に解く形（`actor_move_complete.rs`）、台本からイベントを送る受け口（`script_raise_sink.rs`）、出どころの語 `SenderWord::Embed` が main に在る。要件 3.4（待った時間を後ろへずらす）は、今の `resolve_release` の振る舞いのままで満たせる。
- **無いのは「走っている再生へ台本を足す口」である。** dola の時刻の表には、途中へ項目を足して後ろをずらす口も、占有の終わり（horizon）を延ばす口も無い。先渡し（`CueSink::preview`）は登録の時の 1 回だけである。台本のコンパイルは台本の全体を 1 回で読む作りで、終わり方・到達の印・strict の控え・パラレルの区間をその時に決める。
- **要件 2.4（差し込んだ台本が変えた状態を後ろへ引き継ぐ）が作りを決める。** 合図はコンパイルの時にスコープを焼き込む。そのため、タグの後ろを先にコンパイルしておく作りでは、差し込んだ台本が `\1` を書いた時に後ろのスコープが合わない。後ろを返事の後にコンパイルする作り（案 B）が要件に合う。
- **要件が前提にする物のうち 2 つは、今のコードに無い。** `\__w[時間]` は網羅台帳で `absent`・持ち主なしで、`talk-flow-tags` が持つ（要件 3.5）。トークの途中で安全度を下げる口は無い（要件 6.6）。
- **kanade の SHIORI の往復は同期である。** 往復の間、kanade は次の伝言を読まない。利用者の中断もマウスのイベントも kanade を通るので、返事が届いた後に順に扱われる。要件 5 の「待ちの間の中断・置き換え」は、今の作りでは起きる道が限られる。SHIORI の往復には既定 60 秒の上限がもう在る（要件 3.8 の「上限を設けない」と食い違う）。
- 規模は M〜L（12〜18 タスク）、リスクは高。理由は 6 章に書く。

## 2. 今のコードで分かったこと

### 2.1 `\![embed]` の今の道

| 段 | 場所 | 今の振る舞い |
|---|---|---|
| 字句・変換 | `crates/areka-parsers/src/sakura/` | `Instruction::GenericCommand { name: "embed", raw_args }` になる |
| コンパイル | `crates/areka-sakura/src/compile.rs:444` | 汎用の運び手（`CueCommand::command_carrier`）へ写す。長さは 0。待ちを置くのは `timed::timed_directive_of` が読む 4 つの指令だけ |
| パラレル | `crates/areka-sakura/src/parallel.rs`・`parallel_tests.rs:129` | パラレルの流れの中の `\![embed,OnX]` は `Discard(Tag)`。要件 7.5 はもう満たしていて、テストも在る |
| 配送 | `crates/dola/src/cue/runtime.rs` | 全部の受け口へ配る。拾う受け口は無い |
| 命令の表 | `crates/areka-runtime/src/consumer_ledger.rs` | `embed` の行は無い。`check_script` は `unknown_command` と答える |
| 影響の段 | `crates/areka-runtime/src/impact_table.rs:298-299` | `embed`・`embedrestart` とも「低」の行がもう在る |
| 出どころの語 | `crates/areka-talk/src/origin.rs:68` | `SenderWord::Embed`（`"embed"`）は在る。`ScriptOrigin::EMBED` の定数は無い（`RAISE`・`PROPERTY` は在る。`script_impact_tests.rs:13` がテストの中で自分で組んでいる） |
| 網羅台帳 | `doc/ukadoc-coverage/ledger/sakura-script.toml:982` | `vocabulary-only`・持ち主は本 spec。`\![embedrestart]` の行は無い |
| 互換の文書 | `doc/compat-architecture.md:130` | 「compile 側時間指令 allowlist」の行が `embed` を名指しし、「M1 は非実導出」と書く |

### 2.2 使える部品

| 部品 | 場所 | 使い方の見込み |
|---|---|---|
| 解きを待つ区切り | `dola::cue::BarrierKind::WaitForRelease`（`command.rs:102`）・`CuePlayerState::WaitingForRelease` | `\![embed]` の合図の直後に置けば、後ろは配られない（要件 3.1） |
| 解きと時刻のずらし | `CuePlayer::resolve_release(at)`（`runtime.rs:369`）→ `release` → `reanchor` | 区切りの台本の時刻が `at` に当たるよう起点を置き直し、`origin_set` を全部の受け口へ配る。待った時間が後ろへそのまま乗る（要件 3.4）。区切りより先に届いた解きも 1 つ覚える |
| 解く指示の道 | `areka_talk::ReleaseLine`・`ReleaseHandle`（`areka-talk/src/lib.rs:100-160`）→ `DispatcherMsg::ReleaseWait` → `Playback::release` → `drive.rs:695 release_wait` | 番号の違うトークへの解きは `release_wait_stale` として捨てる（要件 5.2 の半分） |
| 往復の後に解く形 | `crates/areka-kanade/src/actor_move_complete.rs`（`input_of`・`finish`） | 伝言を入力へ写し、取っ手を控えに移し、往復が済んだ後（送らなかった時・失敗の時も）に解く。要件 7.6（待ちを残さない）の形がそのまま在る |
| 台本からイベントを送る受け口 | `crates/areka-ghost/src/script_raise_sink.rs`（136 行） | 名前の空・改行と NUL の検査（`validate_notify`）・トークの番号・安全度の決め方が要件 1.2・1.3・6.2・6.4・7.1・7.2 と同じ |
| kanade の判断 | `crates/areka-kanade/src/schedule/script_raise.rs` | 「相と終了・切替の保留 → 今のトークの番号 → 検査」の順で止める（要件 7.3）。起動の挨拶は断らない（要件 7.4） |
| 札の決め方 | `crates/areka-kanade/src/request_origin.rs:66-97`（`of_event`） | `EventId` の種類ごとに出どころを決める。既定の腕が無いので、種類を足すとコンパイラが全部の腕を求める |
| 返事の再生前の処理 | `Action::Translate`・`actor_translate.rs` | 返事の台本に `OnTranslate` を掛ける道（要件 2.8） |
| 追記の先渡し | `crates/areka-emo-text/src/actor.rs:569 preview_talk`・`lookahead.hold_append` | 前の字を残したまま 2 つ目の先渡しを受ける先例（`\C`）。差し込みの後の先渡しの手本になりうる |
| 時刻つきの指令の読み手 | `crates/areka-sakura/src/timed.rs`（`holds_for_release`） | コンパイルが「この命令の後ろに解きを待つ区切りを置く」を決める所 |

### 2.3 無い物

1. **時刻の表へ途中で項目を足す口。** `TimedSchedule`（`crates/dola/src/cue/schedule.rs`）は `insert_each` を持つが、占有の終わり（`horizon`）は作る時に 1 回決めるだけで、延ばす口が無い。後ろの項目を相対の時刻でずらす口も無い（`reanchor`・`shift_origin` は起点を動かすだけ）。
2. **先渡しの渡し直し。** `CuePlayer::register_sink` が登録の時に `preview` を 1 回呼ぶだけである。受け手は emo-text（`sink.rs:183`）・`scope_cue.rs:176`・`strict_tap.rs:122`。
3. **続きのコンパイル。** `compile::scan` は台本の全体を 1 回で読む。途中から始める口は無い。持ち越す状態は、スコープ・時刻・開いたアンカー・選択肢の有無と待ち時間・直前が字か・語の字数である。先頭の全消し（`ClearAll`）を置かない形は、追記（`\C`）とパラレルに在る。
4. **トークの単位で 1 回決める物の付け足し。** `CompiledTalk` の `end`（終わり方）・`marks`（到達の印＝`break_position` の材料）・`sections`（パラレルの区間）、strict の控え（`compile_strict` の `cue_spans`）は、台本の全体から作る。差し込んだ台本の `\e`・`\-`・`\![parallel]`・選択肢は、これらを変える。
5. **再生の側へ返事の台本を届ける伝言。** `TalkCommand`（`areka-talk/src/lib.rs`）は `Start`・`StartParallel`・`ResolveChoice`・`CancelChoice` の 4 つ。`ReleaseLine` は流れと時刻しか運ばない。
6. **kanade の種類と入力。** `KanadeMsg`・`EventId`・`Input` に `\![embed]` の物が無い。`EventId` を足すと、`actor.rs:556-580`（返事の名札）・`actor.rs:790-810`（送ってよいかの検査）・`request_origin.rs` の 3 か所が腕を求める。
7. **トークの途中で安全度を下げる口。** 受け口は `BootCueSink::begin_talk(talk_id, origin, meta)` で出どころを 1 回受ける（`script_raise_sink`・`other_ghost_cue`・`user_break_cue`・`scope_cue`・`readme_cue`・`update_cue`・`install_cue`・`script_impact` ほか）。途中で変える口は無い。
8. **`\__w[時間]`。** 台帳の行は `absent`・持ち主なし。`decode_passthrough_tag` へ落ちて捨てられる。持つのは `talk-flow-tags`（未着地）。

### 2.4 作りの制約

- **kanade の SHIORI の往復は同期。** `actor.rs:686 round_trip_folding` → `round_trip_raw` は返事が来るまで戻らない。その間、kanade は受け箱を読まない。利用者の中断（`schedule/user_break.rs`）もマウスのイベントも kanade の入力なので、往復の後に順に扱われる。再生の側（dispatcher・ticker）は別のスレッドで動き続けるので、サーフェスのアニメーションと窓の操作は止まらない（要件 3.2 は今の作りで満たせる見込み。実機では確かめていない）。
- **SHIORI の往復の上限は既定 60 秒。** `crates/areka-shiori-client/src/client.rs:327-335`（`REQUEST_TIMEOUT`・環境変数 `AREKA_SHIORI_REQUEST_TIMEOUT_MS` で変えられる）。切れると `ShioriFailure::Timeout` になる。
- **行数の上限 1,000 行。** `areka-kanade/src/actor.rs` 968 行・`schedule/steady.rs` 954 行・`schedule/mod.rs` 831 行・`msg.rs` 770 行・`areka-sakura/src/compile.rs` 922 行・`drive.rs` 820 行・`areka-ghost/src/dispatcher.rs` 730 行・`areka-emo-text/src/actor.rs` 952 行。`actor.rs` と `compile.rs` には、ほぼ足せない。brief の再測定（12-23）の行数（`compile.rs` 667・`drive.rs` 794・`dispatcher.rs` 658）は、`parallel-visual-script` の着地で古くなった。
- **emo-text に新しいソースファイルを足す spec は、実装の時に 1 ウェーブに 1 本。** 先渡しの渡し直しを新しいファイルに書くと、この席を使う。
- **`\!` の名前を足す spec は互いに直列**（`consumer_ledger.rs` と `consumer_ledger_agreement_tests.rs`）。

## 3. 要件と今の資産の対応

印: **有**＝今の部品で足りる／**足**＝今の部品に足す／**無**＝新しく作る／**不明**＝調べが要る／**制約**＝今の作りが要件を縛る

| 要件 | 要るもの | 今の資産 | 印 |
|---|---|---|---|
| 1.1 GET を 1 回・Reference0 から | 受け口・kanade の入力・`EventId` | `script_raise_sink.rs`・`schedule/script_raise.rs` が手本 | 足 |
| 1.2 許可の表に無い名前も送る | 検査だけで通す腕 | `actor.rs:790-797` の `ScriptRaise` の腕 | 足 |
| 1.3 引数の解き方 | `as_command_carrier` の列 | `\![raise]` と同じ列をそのまま使える | 有 |
| 1.4・1.6 着いてから送る | 再生が配った時に受け口が送る | `CueSink::emit` は配られた時に呼ばれる | 有 |
| 1.5 前の返事を済ませてから次 | 区切りで止まる | `WaitForRelease` | 有 |
| 2.1 差し込みと続き | 走っている再生へ台本を足す口 | 無い（2.3 の 1・3・5） | 無 |
| 2.2 返事なし | 解くだけ | `actor_move_complete::finish` の形 | 足 |
| 2.3 済んだ表示を変えない | 先渡しの渡し直しで前の行を動かさない | `hold_append` の先例。差し込みでは未検証 | 不明 |
| 2.4 状態の引き継ぎ（両方向） | 続きのコンパイルに状態を渡す | 受け口の側の状態（フォントなど）は同じトークなら残る。コンパイルの側のスコープは焼き込み | 無・制約 |
| 2.5 同じ決まりで再生 | 同じ `scan` を通す | `scan` | 足 |
| 2.6 差し込んだ `\e` | 残りを捨て、終わり方を付け直す | `end` はコンパイルの時に 1 回決まる | 無 |
| 2.7 再生の終わり | 占有の終わりを延ばす | `horizon` を延ばす口が無い。`ChoiceWaiting.display_end`・バルーンの寿命（`talk_lifecycle.rs`）が読む | 無 |
| 2.8 `OnTranslate` | 返事を翻訳へ回す | `Action::Translate`。往復が 1 回増える | 足 |
| 3.1 後ろを実行しない | 区切り | `WaitForRelease` | 有 |
| 3.2 アニメーションと窓を止めない | 再生と UI は別のスレッド | 今の作り。実機は未確認 | 有（未確認） |
| 3.3 印を出さない | 受け口が区切りを見ない | `WaitForRelease` は受け口へ配られない。`choice_wait_began` のような知らせも無い | 有 |
| 3.4 待った時間を後ろへ | `resolve_release` | `runtime.rs:369-389` | 有 |
| 3.5 `\__w` の基準 | `\__w[時間]` の実装 | 無い。`talk-flow-tags` が持つ | 制約 |
| 3.6 1 フレーム遅らせない | 解いた伝言の中で続きを配る | `Playback::release` の後に刻みを呼ぶかは `playback.rs:209` の周りの確かめが要る | 不明 |
| 3.7 失敗は返事なしと同じ | 往復の後に必ず解く | `finish` の形 | 足 |
| 3.8 上限なし | — | SHIORI の往復の 60 秒が先に切れる | 制約 |
| 4.1・4.2 入れ子 | 差し込んだ台本の中の `\![embed]` で同じ道を通る | 案 B なら追加なしで成り立つ | 無 |
| 4.3・4.4 上限なしと中断 | くり返しの間も kanade が入力を読む | 往復と往復の間に受け箱を読む。待ちの無いループでは再生の側が刻みの中で回り続けるかが論点 | 不明 |
| 5.1・5.2 捨てる | 番号の照合 | `release_wait_stale`・`script_raise_replaced` の形 | 足 |
| 5.3 ほかのイベント | — | 往復が同期なので、返事の後に扱われる | 制約 |
| 5.4 切り替えと終了 | 待ちを解く | `Close` は再生機を落とす。往復の途中の kanade は 60 秒まで戻らない | 制約 |
| 5.5 先へ進める操作 | 待ちを解かない | 今は `\![embed]` の待ちを解く操作が無い。`talk-fast-forward` が足す操作と分け合う | 足 |
| 5.6 捨てた返事の中のイベント | 捨てた台本をコンパイルしない | 案 B なら追加なし | 有 |
| 6.1 `internal,embed` | `ScriptOrigin::EMBED` | `SenderWord::Embed` は在る。定数を足す | 足 |
| 6.2〜6.5 | `lowered_by`・`is_external_treated` | `script_raise_sink.rs:71-75`・`request_origin.rs:81-84` | 有 |
| 6.6 途中で下げる | 受け口へ出どころを渡し直す口 | 無い（2.3 の 7） | 無 |
| 7.1〜7.4 | 検査と相の判断 | `script_raise_sink`・`on_script_raise` | 足 |
| 7.5 パラレル | 読み捨て | `parallel.rs`・テスト在り | 有 |
| 7.6 待ちを残さない | 送らない道でも解く | 受け口が送らないと決めた時は、区切りを自分で解く道が要る | 足 |
| 7.7 記録 | `tracing` | `logging.md` の決まり | 足 |
| 8.1・8.2 `check_script` と表 | `consumer_ledger.rs` の行・`CommandConsumer` の変種・一致のテスト 2 本 | `("raise", None, ScriptRaise)` の行が手本 | 足 |
| 8.3〜8.5 文書 | 台帳 1 行・§8・`areka-tools.md` | `areka-tools.md` に `embed` の記述は無い（`unknown_command` の例にも無い）。直す所は設計で探す | 足 |
| 9.5 決定論のテスト | 手で刻む時刻 | `drive_release_tests.rs`・`dispatcher_release_tests.rs`・`runtime_test_release_barrier_tests.rs`・`script_raise_tests.rs` | 足 |

## 4. 実装の案

### 案 A: 全体を先にコンパイルし、返事を別にコンパイルして表へ差し込む

- **変える所**: `compile.rs`（`embed` の後ろに区切り）・dola の `schedule.rs`・`runtime.rs`（区切りの位置へ項目を足し、後ろを足した長さだけずらし、horizon を延ばす）・`drive.rs`（差し込みの口）。
- **良い点**: `\![embed]` を含まない台本と、返事なしの道は、今と同じ表のまま動く。`end`・`marks`・strict の控えは、返事が無ければ変わらない。
- **悪い点**: 後ろの合図はスコープを焼き込み済みなので、差し込んだ台本が `\1`・`\p[n]` を書くと後ろのスコープが合わない（要件 2.4）。差し込んだ台本の `\e`・`\-`・選択肢・開いたアンカー・パラレルの区間は、後ろの表を直す処理（残りを捨てる・区切りを移す・閉じを移す）を個別に要る。直す処理が増えるほど、今の `scan` と二重の実装になる。

### 案 B: `\![embed]` で台本を切り、後ろは返事が届いてからコンパイルする

- **作り**: コンパイルは最初の `\![embed]` までを表にし、区切りを置き、後ろの命令の列（未コンパイル）と走査の状態を再生の側に残す。返事が届いたら、返事の命令の列と残りの命令の列をつなぎ、残した状態から続きをコンパイルし、区切りの時刻を始まりとして表へ足して解く。返事が無ければ、残りだけをコンパイルする。入れ子とくり返しは、続きの中の次の `\![embed]` でまた切るだけである。
- **変える所**: `compile.rs`（切る・続きから始める口。922 行なので、新しいファイル〔例: `compile_embed.rs` か `segment.rs`〕へ書く）・`drive.rs`／`playback.rs`（残りの保持・足す口・`end` と `marks` の付け足し）・dola の `schedule.rs`・`runtime.rs`（末尾へ足す・horizon を延ばす・先渡しの渡し直し）・受け口の `preview`（2 回目を受ける）。
- **良い点**: 要件 2.4・2.5・2.6・4.1・4.2・5.6 が、同じ `scan` を通すだけで成り立つ。後ろを直す個別の処理が要らない。捨てた返事はコンパイルしないので、中のイベントは送られない。
- **悪い点**: `\![embed]` を含む台本では、台本の終わり方・占有の終わり・先渡しが、最初は「タグまで」しか分からない。`ChoiceWaiting.display_end`・バルーンの寿命・`break_position`・strict の控え・`check_script` の診断が、台本の全体を前提にしていないかを 1 つずつ確かめる必要がある。最初の先渡しがタグまでだと、emo-text の先読み（区間の全文で行を決める）が後ろの字を知らずに行を組む。2 回目の先渡しで、出した行を動かさない約束（要件 2.3）を守れるかが設計の中心になる。
- **変種 B'**: 最初の先渡しにだけ、タグの後ろの字を「仮の続き」として見せる（返事なしなら当たる）。行の見積もりは良くなるが、差し込みがあると外れる。

### 案 C: 2 本のトークに分ける（タグまでで 1 本を終え、返事＋残りを追記の台本として始める）

- **作り**: kanade がタグまでの再生の完了を受けて往復を回し、返事と残りをつないだ台本を、全消しを置かない新しいトーク（`\C` と選択肢の引き継ぎの先例）として始める。
- **良い点**: dola と再生の側をほとんど変えない。先渡し・終わり方・strict の控えは、トークごとの今の作りのまま使える。
- **悪い点**: 正典の「スクリプトが1つなので…持続する」に反する見え方が出る。トークの番号が変わるので、`TalkDone`・トークの終わりの通知・バルーンの寿命の数え始め・`OnBalloonBreak`／`OnBalloonClose`・スクリプトログ・`talking` の状態が、差し込みごとに 1 回ずつ増える。フォントなどの受け口の側の状態が `\C` をまたいで残るかは未確認である。待った時間を後ろへずらす処理（要件 3.4）と `\__w` の基準（3.5）は、トークをまたぐ形で作り直す。要件 2.7・9.3 と合わない所が多い。

### 3 案の比べ

| 観点 | 案 A | 案 B | 案 C |
|---|---|---|---|
| 要件 2.4（状態の引き継ぎ） | 個別の直しが要る | そのまま成り立つ | 受け口の側は未確認 |
| 差し込んだ `\e`・選択肢・アンカー | 個別の直し | そのまま | そのまま |
| 入れ子・くり返し | 差し込みのたびに直し | そのまま | トークが増える |
| `\![embed]` の無い台本への影響 | 無い | 無い（切る所が無ければ今の 1 回のコンパイル） | 無い |
| dola の変更 | 途中へ足す・ずらす | 末尾へ足す・延ばす・先渡し | ほぼ無い |
| 先渡しと行の約束 | 渡し直しが要る | 渡し直しが要る（最初はタグまで） | 今のまま |
| トークの単位の物（終わり・印・控え） | 返事があれば直す | 付け足す | 今のまま |
| 正典の「1 本の台本」 | 守る | 守る | 見え方が崩れる |

### 往復と返事の届け方（3 案に共通の選択）

- **受け口**: `script_raise_sink.rs` に `embed` の名前を足すか、新しい `script_embed_sink.rs` を作る。`\![embed]` だけが「送らないと決めた時に自分で区切りを解く」を要るので、分けた方が読みやすい。`consumer_ledger.rs` の担当の変種も分かれる。
- **返事を再生の側へ届ける道**:
  - ⑴ `TalkCommand` に変種を足す（例: 差し込み `{ talk_id, script, origin, at }`）。`Start` と同じ 1 本の線を通るので、置き換えとの順が保たれる（`TalkCommand` の順の約束）。`areka-talk/src/lib.rs`・`dispatcher.rs`・`playback.rs`・`drive.rs` に腕が増える。
  - ⑵ `ReleaseLine` を広げて台本を運ぶ。kanade の線を通らず、ほかの命令との順を約束しない（`ReleaseHandle` の説明のとおり）。置き換えと行き違う。
- **kanade の側**: 新しい `schedule/embed.rs`（判断）と `actor_embed.rs`（往復の後の始末）を作る。`actor.rs`（968 行）には腕を 3 か所足すだけにする。それでも 1,000 行に近いので、先頭のタスクで分割が要るかを設計で数える。
- **`EventId`**: `ScriptRaise(name, level)` を使い回すと、札が `internal,raise` になる。`SenderType: internal,embed`（要件 6.1）のためには、`EventId::ScriptEmbed(name, level)` と `ScriptOrigin::EMBED` を足す。

## 5. ほかの spec と重なるファイル

同じ仕様2（文書だけのウェーブ）と、走っている spec のうち、本 spec が触る見込みのファイルを触る物を挙げる。相手の 22 本のうち、このブランチに在る文書は brief だけの物が多い（`sakura-time-directives`・`talk-fast-forward`・`sound-canon-tags` の 3 本は `provisional-design.md` も在る）。相手の要件と設計は別のセッションで進んでいるので、下の表は brief と仮の設計から読んだ見込みである。文書だけのウェーブはソースに触らないので、重なりが効くのは実装の順である。

本 spec が触る見込みのファイル（案 B・届け方 ⑴ の場合）:

- `crates/areka-sakura/src/{compile.rs, timed.rs か新しいファイル, drive.rs, playback.rs, contract.rs}`
- `crates/dola/src/cue/{schedule.rs, runtime.rs, sink.rs}`
- `crates/areka-talk/src/{lib.rs, origin.rs}`
- `crates/areka-ghost/src/{dispatcher.rs, 新しい script_embed_sink.rs, runtime.rs（受け口の登録）}`
- `crates/areka-kanade/src/{msg.rs, actor.rs, request_origin.rs, lib.rs, 新しい actor_embed.rs, schedule/mod.rs, schedule/types.rs, 新しい schedule/embed.rs}`
- `crates/areka-emo-text/src/{sink.rs, actor.rs, lookahead の所}`・`crates/areka-runtime/src/{scope_cue.rs, talk_lifecycle.rs}`・`crates/areka-seriko/src/actor_sink.rs`（先渡しと占有の終わりを受ける所）
- `crates/areka-runtime/src/{consumer_ledger.rs, consumer_ledger_agreement_tests.rs}`・`crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`・`crates/areka/src/mcp/check_script*_tests.rs`
- `doc/ukadoc-coverage/ledger/sakura-script.toml`（1 行）・`doc/compat-architecture.md` §8・`doc/ssp-mcp/areka-tools.md`

| 相手の spec | 重なるファイル | 重なりの中身 |
|---|---|---|
| `sakura-time-directives` | `compile.rs`・`drive.rs`・dola の `cue/{schedule,runtime,command}.rs`・`dispatcher.rs`・`consumer_ledger.rs` と一致のテスト・`talk_lifecycle.rs`・emo-text の `state.rs`・台帳・§8（`embed` を名指す「compile 側時間指令 allowlist」の行） | 同じ列（台本のコンパイル）。§8 の同じ行を 2 本が直す。台帳の `\![embed]` の行の注は「2 本の着地を要る」と書く。**重なりが最も大きい** |
| `talk-fast-forward` | dola の `cue/` の 5 ファイル全部・`drive.rs`・`compile.rs`・`contract.rs`・`dispatcher.rs`・`areka-talk/src/lib.rs`・`playback.rs`・kanade の `schedule/mod.rs`・`consumer_ledger.rs` | 区切りの型と、区切りの後ろの時刻の付け替えを足す。「先へ進める操作」を足す（要件 5.5 の相手）。**同じ時に実装できない** |
| `sound-canon-tags` | dola の `cue/{runtime,sink,schedule,command}.rs`・`compile.rs`・`drive.rs`・`dispatcher.rs`・`areka-ghost/src/{sink,runtime}.rs`・`areka-talk/src/origin.rs`・`consumer_ledger.rs` と一致のテスト・台帳・§8 | `\![sound,wait]`・`\_V` の待ちに、外から解く区切りを使う。仮の設計は「途中の区切りの後ろの時刻の付け替え」を `talk-fast-forward` と分け合うと書く。本 spec も同じ部品を使う |
| `anim-script-control` | `dola/src/cue/command.rs`・`compile.rs`（台本のコンパイルの列）・`consumer_ledger.rs`・台帳・§8 | `\i[ID,wait]`・`\__w[animation,ID]` の待ち。区切りの使い方が重なる見込み |
| `text-ruby` | `compile.rs`・`consumer_ledger.rs`・emo-text の `actor.rs`・`lookahead`・§8 | emo-text の先読みと `actor.rs`（952 行）。本 spec が先渡しの渡し直しで同じ所を触る |
| `text-align-shadow-canon` | emo-text の `lookahead.rs`・`check_script_judge_tests`・台帳・§8 | 先読みの所 |
| `anchor-style-canon` | emo-text の `actor.rs`・台帳・§8 | `actor.rs` に足す余地が小さい |
| `link-context-copy` | emo-text の `actor.rs`・§8 | 同上 |
| `sstp-receive` | kanade の `msg.rs`・`request_origin.rs`・`consumer_ledger.rs` | `request_origin.rs` の `of_event` の腕と、`msg.rs` の `EventId` |
| `makoto-reload-directives` | `consumer_ledger.rs`・一致のテスト 2 本・`areka-ghost/src/runtime.rs`・台帳 | `\!` の名前を足す spec の直列の席 |
| `update-check-options` | kanade の `schedule/steady.rs`・台帳 | 本 spec が `steady.rs` に触らなければ重ならない（新しい `schedule/embed.rs` へ書く） |
| `tasktray-minimize`・`popup-menu-shell-look`・`backlog-marks-rollback` | `consumer_ledger.rs` | 行を足すだけ。直列の席 |
| `desktop-change-events`・`now-playing-events`・`text-reveal-keyframe` | §8 だけ（表の末尾への追記＝許された重なり） | 重なりとして数えない |
| `element-keyframe-motion`・`tasktray-icon-animation`・`puppet-d3d11-draw`・`start-menu-entry`・`flele-music-formats` | 見つからない | brief に本 spec のファイルの記述が無い |

`roadmap.md` の「直列の列」との対応:

- **台本のコンパイルの列**（`compile.rs`）: `range-choice-tag` → `talk-fast-forward` → `sakura-time-directives`。`talk-flow-tags`・`anim-script-control` もこの列。本 spec は列の並びに名前が無い。`compile.rs` に触るので、この列に入る。
- **kanade の進行の列**（`msg.rs`・`actor.rs`・`schedule/mod.rs`）: 本 spec は台帳で「kanade の列の後」。`sakura-time-critical`・`minute-hour-events` → `os-state-events` → `desktop-change-events`・`now-playing-events` と同じ列。
- **`\!` の名前を足す spec の共有の席**（`consumer_ledger.rs`）: 本 spec は名指しで入っている。互いに直列。
- **dola の `cue/`**: 列としては書かれていないが、`talk-fast-forward`・`sound-canon-tags`・`sakura-time-directives`・`anim-script-control`・本 spec の 5 本が同じ 3 ファイルに区切りと時刻の付け替えを足す。文書だけのウェーブの約束 ⑷（先に設計が `main` に入った方の決めに従う）が効く所である。

## 6. 規模とリスク

- **規模: M〜L（12〜18 タスク）。** 受け口・kanade の往復・札・命令の表・文書は `\![raise]` と `\![move,--event=]` の写しで済む（S）。台本を切って続きをコンパイルし、走っている再生へ足し、先渡しを渡し直す部分は先例が無い（L）。brief の見積もり（12〜16）の上の方か、少し超える。
- **リスク: 高。** 理由は 3 つ。⑴ トークの単位で 1 回決める物（終わり方・占有の終わり・到達の印・strict の控え・先渡し）を途中で付け足す作りに先例が無い。⑵ dola の `cue/` と `drive.rs` を、ほかの 4 本の spec が同じ時期に設計している。⑶ SSP の実機の振る舞いを測っていない（待つ間の見え方・`SenderType` の綴り・返事の中の `\e`）。

## 7. 設計へ持ち越す調べ

1. emo-text の先読み（`lookahead.install`・`hold_append`）が、再生の途中の 2 回目の先渡しで、出した行を動かさずに続きを組めるか。
2. `Playback::release`（`playback.rs:209`）の後、同じ伝言の中で続きを配るか、次の刻み（ticker の 50ms）まで待つか（要件 3.6）。
3. `ChoiceWaiting.display_end`・バルーンの寿命（`talk_lifecycle.rs`）・seriko が、占有の終わりを延ばした時に正しく読み直すか（`origin_set` で足りるか、別の知らせが要るか）。
4. strict のトーク（MCP の `strict` 真）と `break_position` が、続きの付け足しでどう番号を振るか。差し込んだ台本には元の台本の位置が無い。
5. `check_script` が `\![embed]` の後ろをどう診断するか（後ろの診断は、差し込みで状態が変わると当たらなくなる）。
6. 待ちの無い自分呼びのループ（返事が `\![embed,OnX]` だけ）で、再生の側と kanade がほかの伝言を読めるか（要件 4.4）。往復 1 回ごとに kanade は受け箱へ戻るが、`ScriptEmbed` の伝言が続けて積まれる順を確かめる。
7. ゴーストの終了・切り替えが、`\![embed]` の往復の途中の kanade を待つ長さ（要件 5.4。今の SHIORI の往復の途中の終了と同じか）。
8. SSP の実機での測り（要件の未決の点 9）。Linux のクラウドのセッションからは測れない。
9. `\C` をまたいで受け口の側の状態（フォント・文字の待ち）が残るか（案 C を残す場合だけ）。

## 8. 要件の討議へ出す点

要件の「未決の点」1〜10 に足す物と、今のコードから分かった材料を並べる。

1. **要件 3.5（`\__w` の基準）は、今は確かめられない。** `\__w[時間]` は未実装で、`talk-flow-tags` が持つ。選べる道: ⑴ 3.5 を「`talk-flow-tags` が着地した後に成り立つ約束」として残し、テストは相手の spec へ申し送る。⑵ 3.5 を外し、相手の spec の要件に「`\![embed]` の待ちをまたいで基準を保つ」を書いてもらう。⑶ 本 spec を `talk-flow-tags` の後に置く。
2. **要件 3.8（上限なし）は、SHIORI の往復の既定 60 秒と食い違う。** 今のままなら、60 秒で失敗になり、3.7 の道（返事なしと同じに続ける）へ入る。3.8 の文を「SHIORI の往復の上限に従う」に直すか、`\![embed]` だけ上限を外すかを決める（未決の点 3 の材料）。
3. **要件 5.1〜5.3 の「待ちの間」は、今の作りではほとんど起きない。** kanade の往復が同期なので、中断もマウスの返事も、`\![embed]` の返事の後に扱われる。順は「返事が届く → 差し込む → 中断を扱う」になる。選べる道: ⑴ この順を認め、5.1・5.2 を「差し込みの後に、ふつうの再生中と同じに止まる・置き換わる」と書き直す。捨てる道は、再生の側が先に置き換わっていた時（番号の不一致）と終了だけに残る。⑵ 待ちの間も kanade が入力を読めるよう、`\![embed]` の往復だけ非同期にする。kanade の作りを大きく変え、規模が L を超える。
4. **要件 6.6（返事が安全度を下げる）は、トークの途中で出どころを変える口が要る。** 出どころを控えている受け口は 8 つほど在る。選べる道: ⑴ 口を足す（`BootCueSink` に 1 つ）。⑵ 安全度を下げる返事は差し込まずに捨てる（返事なしと同じに続け、記録する）。⑶ SSP の実機で、SHIORI の返事の `SecurityLevel` が `\![embed]` で効くかを測ってから決める。
5. **要件 2.4 は案 B を前提にする。** 「差し込んだ台本が変えたスコープを後ろへ引き継ぐ」を残すなら、後ろを先にコンパイルしておく案 A は合わない。この項を外すと案 A も選べるが、正典の「置き換えられた文字列の1文字目からスクリプト実行を続行する」の読みからは外れる。
6. **要件 2.3 と先読み。** 案 B では、最初の先渡しがタグまでになる。バルーンの行の組み方が、タグの後ろの字を知らずに決まる。「差し込みの前に出した行は動かさない。後ろの字は、差し込みの後に組む」を要件に書くかを決める。
7. **`check_script` の答え（要件 8.1）。** `\![embed]` の後ろの診断は、差し込みで状態が変わると外れうる。「`\![embed]` の後ろは、差し込みが無い場合として診断する」と書くかを決める。
8. **`SenderType` の綴り（未決の点 9）。** `internal,embed` には、`EventId` の種類と `ScriptOrigin::EMBED` を足す。`internal,raise` のままなら、`EventId::ScriptRaise` を使い回せて腕が 3 か所減る。SSP の実機の値で決めるのが筋だが、この環境では測れない。
9. **`\![embedrestart]`（未決の点 1）。** `impact_table.rs` にはもう行が在る。網羅台帳に行が無いので、範囲に入れるなら台帳の行を足す作業が増える（`ukadoc-catalog-refresh` の持ち場と重なる）。
10. **`sakura-time-directives` との §8 と台帳の分け方。** 台帳の `\![embed]` の行の注は「2 本の着地を要る」と書くが、コンパイルの側で読むのは区切りを置くことだけで、本 spec が 1 本で持てる。相手の brief の C 群から `embed` は移してあるので、「本 spec の着地で `implemented` にする。§8 の `embed` の記述も本 spec が直す」と決めてよいかを確かめる。
11. **実装の順。** dola の `cue/` の付け替えの部品を、`talk-fast-forward`・`sound-canon-tags`・本 spec のどれが作るか。先に設計が `main` に入った方の決めに従う約束なので、本 spec の設計は、書く時に相手の設計が `main` に在るかを確かめる。

## 9. 設計の段への勧め

- 案 B を軸に、先読みの調べ（7 章の 1）を設計の最初に済ませる。そこで行の約束が守れないと分かったら、変種 B' か要件 2.3 の書き直しを討議へ戻す。
- 返事の届け方は ⑴（`TalkCommand` に足す）が、置き換えとの順を今の約束のまま保てる。
- `compile.rs`・`actor.rs` へは足さず、新しいファイルへ書く。emo-text に新しいファイルを足すかは、1 ウェーブに 1 本の席を使うので、設計で数える。
- Windows でしか測れない値（待つ間の見え方・1 フレームの遅れ・SSP の実機）は、文書だけのウェーブの約束 ⑶ のとおり、仮の答えと「外れたら直す所」を設計に書き、測ることを最初のタスクに置く。

## 10. この分析でしなかったこと

- 網羅台帳の `owner` の登記と `roadmap-draft.md` の `owner_count` の更新（文書だけのウェーブの約束で、実装を始める時に行う。台帳の `\![embed]` の行の `owner` は、もう本 spec である）。
- Windows のビルド・テスト・実機の起動。SSP の実機の測り。
- ほかの 22 本の spec の、別のセッションで進んでいる要件と設計の読み取り（このブランチに無い）。
- emo-text の先読み・seriko・`talk_lifecycle.rs` の中身の精読（口の在りかだけを確かめた）。

## 11. 要件討議の後の読みの変更（2026-12-30）

開発者の決め: `\![embed]` に着いた時点で、その台本の再生はそこで終わったと扱う。後ろの台本は読み解かないまま預かり、返事とつないで続きの台本として再生する。4 章の案 C に近い形を取り、案 A・案 B（走っている再生へ台本を足す）は取らない。

- 案 C の「悪い点」のうち、台本の終わりの通知とバルーンの寿命が区切りごとに増える点は、要件 2.8（区切りでは外へ見せない）で止める。
- 8 章の 1（`\__w`）は「継ぎ目で振り出しに戻る」、3（中断の順）は ⑴、4（安全度）は「続きを下げて再生」、5（要件 2.4）は「区切りの状態を続きへ引き継ぐ」に決まった。
- 5 章の重なりのうち、dola の `cue/` と `drive.rs` は、触らないか小さく済む見込みに変わる。設計で数え直す。
- 7 章の 9（`\C` をまたいで受け口の側の状態が残るか）が、設計の最初の調べになる。

## 12. 設計の調べと決め（2026-12-30）

- 調べ方: 拡張の型の軽い調べ（light discovery）。Linux のコンテナでソースと、`main` に在るほかの spec の設計を読んだ。Windows のビルド・テスト・SSP の測りはしていない。外部の資料は調べていない。
- 使ったスキルと指針: `kiro-spec-design`（境界を先に決める・設計の関門）、`japanese-writing`（文書の言葉の決まり）。

### 12.1 調べた事

**`\C` の継ぎ目で受け口の側の状態は残るか（7 章の 9・設計の最初の調べ）**

- 見た所: `areka-emo-text/src/{state.rs, state_append.rs, state_decoration.rs, state_anchor.rs, state_reveal_fade.rs, actor_append.rs, lookahead.rs}`、`areka-runtime/src/{talk_lifecycle.rs, user_break_cue.rs, other_ghost_cue.rs, balloon_visibility_decision.rs}`、`areka-sakura/src/compile.rs`。
- 分かった事:
  - 文字の層がトークの頭で戻すのは `ClearAll` だけ。追記の合図では、字と字にそろえた並びだけを切る。装飾（フォント）・行き先・現れ方の指示・送りの位置は残る。届いた字は前の折り返しのまま残り、続きはその直後から足される（`TextItem::Seam`）。
  - 残らない物は 4 種類。⑴ `scan` のローカル変数（スコープ・開いたアンカー・選択肢の待ち時間の指定。`sakura-time-directives` が入れば速さの状態も）。⑵ 再生機の残っている選択肢。⑶ 追記で文字の層が下ろす印（アンカーの開きの印。`sakura-time-directives` が入れば瞬間表示の区間の印）。⑷ トークごとに複製される受け口の境界の合図（`NoUserBreakCueSink`・`OtherGhostCueSink`・`BalloonLifecycleSink`）。
  - バルーンの待ち時間の指定は `TalkAppended` で引き継がれる。
- 設計への効き: 引き継ぐ物を `SeamCarry`（`TalkMeta::seam`）の 1 つにまとめる。⑴⑶ は組み立てが受け取って合図を出し直す。⑵ は選択肢の引き継ぎの今の道。⑷ は `begin_talk` の `meta.seam` と、dola の `CueSink::talk_continues` で止める。文字の層は変えない。

**止めて次のトークへ渡す先例**

- 選択肢の待ち: 区切りで止まったトークを次の開始が置き換え、dispatcher が古い再生機から残っている選択肢を受け取って渡す。置き換えられたトークの完了は dispatcher が捨てる。
- `click-wait-tag` の設計（`main` に在る・未実装）: `\![play,next,…]` が同じ骨組み（合図の直後に `WaitForRelease`・後ろを読まない・取っ手つきの頼み・往復の後に今のトークなら解く・続きの 1 本に `follows_up`）。待ちの間の中断・終了・UI の掛け金の扱いも決めている。
- 設計への効き: 同じ形に従い、続きの 1 本の土台は `click-wait-tag` の物を使う。実装の順は `click-wait-tag` を先にするのを勧める（`roadmap.md` への前提の登記は、文書だけのウェーブでは行っていない）。

**開始から最初の合図まで**

- `Playback::start_main` は台本を組んで待ち、次の刻み（既定 50 ミリ秒）で起点を押す。`Playback::release` は、解いた後を最後の刻みの時刻まですぐ配る。
- 設計への効き: 続きの始まりは次の刻みになる。要件 3.5 の読みを討議へ出す。

**kanade の出口の規則**

- `step_with` は、返事の入力に対して、出どころの付け替え（`talk_origin::stamp`）・元のイベントの付け替え・翻訳の預け（`translate::capture`）を、腕の後に掛ける。どれも `translate::before` が取り出した「台詞の応答」を材料にする。
- 定常の SHIORI の失敗は、免除された往復（選択肢・アンカー・クリックの段）を除いて終了系列へ進む。
- トークの番号を持つ控えは `completes.playing`・`talk_record.boot`・`talk_gap` の印・`user_break_talk`・`choice`・`shown`・`spoken`。
- 設計への効き: `\![embed]` の返事は `before` で「台詞の応答」から外す。失敗は `route` の先の腕で受ける。番号の控えは `carry_notes` で付け替える。

**`check_script`**

- `diagnose` は台本の全体を命令の順に診て、`\e` でも止まらない。受け手の表に行が在れば、`\![embed]` を知っている命令と答え、後ろを書かれたとおりに診る。`check_script_judge.rs` の変更は要らない。

### 12.2 形の比べ

| 形 | 中身 | 良い点 | 悪い点 | 決め |
|---|---|---|---|---|
| 区切りで止め、次のトークが置き換える | N は `WaitForRelease` で止まり、N+1（新しい番号）が追記として始まる | 先例が 2 つ在る。受け口が出どころを受け直す。dola の進め方を変えない | 番号の控えの付け替えと、受け口の境界の合図を止める口が要る | 採る |
| 区切りで `TalkDone` を送って終える | kanade が完了を受けて往復し、次を始める | kanade の道が 1 本 | 継ぎ目で話していない状態になり、寿命・完了の通知・待ちの列が動く | 採らない |
| 同じ番号のトークで次の台本を再生する | 受け口と番号をそのまま使う口を足す | 番号の控えも境界の合図も変えずに済む | 受け口が出どころを受け直せない。安全度を下げる返事（要件 6.6）を、出どころを持つ受け口の全部へ別に配る必要があり、足し忘れが権限の残りになる。strict の控えの付け直しも要る | 採らない |
| 走っている時刻の表へ足す（4 章の案 A・B） | — | — | 開発者が退けた | 採らない |

### 12.3 まとめ直し（synthesis）

- **広げた所**: 継ぎ目で引き継ぐ物を `SeamState` の 1 つの型にし、欄を足せる形にした。実装は今の要件が求める 3 欄だけにする。速さの状態と `\t` の区間は、相手の spec が入った時に欄を足す。
- **作らずに使う物**: 区切りの型 `WaitForRelease`、解く取っ手 `ReleaseHandle`、追記の合図、選択肢の引き継ぎ、`read_append` と同じ関数の欄、`\![raise]` の検査と判断の順、`click-wait-tag` の続きの 1 本の土台。
- **削った物**: 再生の前に後ろを切って預かる状態（知らせを受けた時に最終の台本から切り出す）。続き専用の合図（追記の合図を使う）。`TalkCommand` の新しい種類（ふつうの開始を使う）。`check_script` の変更。文字の層の変更。

### 12.4 リスク

- `click-wait-tag` が先に入らないと、続きの 1 本の土台を本 spec が作ることになり、タスクが 3 つ増える。
- 文字の層の見立て（継ぎ目で字が動かない）は机上である。外れると要件 2.4 に戻る。実機の確かめの 2 番で見る。
- kanade の `State` の番号の控えは、ほかの spec が足すたびに増える。`carry_notes` に足し忘れると、その控えだけ継ぎ目で「置き換えられた」と読まれる。実装の時に欄を数え直す。
- `compile.rs` は 922 行で、設計済みの spec が 4 本以上足す。着手の時に測り、要れば先に分ける。
- 交代モードの門が続きの開始を持つ場面は、机上では無い。テストで確かめる。

### 12.5 ほかの spec へ伝える事（このウェーブでは相手の文書を変えていない）

- `click-wait-tag`: `names_current` の照らし方を「`from` 以上 `to` 未満」に広げる。
- `sakura-time-directives`: 速さの状態を `SeamState` に足し、続きの組み立てで受け取る。
- `sakura-time-critical`: 区間の控えを `carry_notes` で付け替える。
- `talk-fast-forward`: 進める操作は `\![embed]` の区切りを解かない。
- `roadmap.md`: 本 spec の前提に `click-wait-tag` を足す（次の棚卸）。網羅台帳の `owner` と `owner_count` の登記は行っていない。

## 13. 設計の討議の後の変更（2026-12-30）

設計の検証（`design-validation.md`）と討議の決めを `design.md` に入れた。12 章の次の記述は、この章で置き換わる。12 章の本文は、調べた時点の記録として直していない。

| 12 章の記述 | 今の決め |
|---|---|
| 12.1「文字の層は変えない」、12.3「削った物: 文字の層の変更」 | 文字の層に継ぎ目の印（`actor_seam.rs`）を足す。タグの前の選択肢は継ぎ目の後も選べ、開いたアンカーは 1 つの範囲・1 つの ID のまま続く（開発者が、検証レポートの案 A を退けて決めた） |
| 12.1「残らない物は 4 種類」 | 5 種類。文字の層の選択待ちの状態と、`EmoTextSink`・`SerikoSink` が落ちる時に送る終わりの知らせが抜けていた |
| 12.1「⑴⑶ は組み立てが受け取って合図を出し直す」 | アンカーは出し直さない。区切りのトークが閉じを補わず、文字の層が印を保つ。瞬間表示の区間（`sakura-time-directives`）は、出し直すままである |
| 12.1「続きの始まりは次の刻みになる」 | 次の刻みを待たない（開発者がじかに決めた）。起点は最後の刻みの時刻で、`Playback::resolve_choice`・`release` と同じく `advance_to_last_tick` で配る。時刻が進まない周の続きだけ、次の刻みへ回す |
| 12.3「実装は今の要件が求める 3 欄だけ」 | 3 欄のまま。アンカーの欄は ID と引数でなく、開いたままかの真偽になった |
| 12.4「`click-wait-tag` が先に入らないと…タスクが 3 つ増える」、12.1「先にするのを勧める」 | `click-wait-tag` の実装は前提である。本 spec が土台を作る道は外した |
| 12.5 の `click-wait-tag` への申し送り（1 点） | 4 点（`design.md`「`click-wait-tag` の約束を変える 4 点」） |

討議の後に読んだソース（机上。ビルドもテストもしていない）:

- `areka-emo-text` の `actor_choice_wait.rs`・`actor_held.rs`・`actor_append.rs`・`state_append.rs`・`state_anchor.rs`・`sink.rs`・`actor.rs`（先渡しと追記の始まり）: 選択肢が済みになる道と、アンカーの印が下りる道を確かめた。`TextMsg::TalkEnded` は選択待ちを閉じるほかに `release_talk`（作業の入れ物を戻す）を呼ぶ。
- `areka-seriko` の `actor_sink.rs`・`actor.rs`: `SerikoMsg::TalkEnded` は受け箱の容量を返すだけである。
- `areka-sakura` の `playback.rs`（`tick`・`resolve_choice`・`release`・`begin`・`advance_to_last_tick`・`close_main_keeping_choices`）: 解いた続きを最後の刻みまですぐ配る道と、選択肢の引き継ぎで流れが残ることを確かめた。
- `impl Drop` と `impl CueSink` の全部（`crates/` を検索）: 落ちる時に何かを送る受け口は 6 つ。受け口を包む `StrictTap`・`ScopeGate` は、選択待ちの知らせを内側へ渡している。

確かめていない事: 寿命の判断の式、交代モードの門、`translate::before`、kanade の選択待ちの帳簿が「選択待ちへの追記の中の `\![embed]`」で保たれること、続きをすぐ始めた時に文字の層が字を切らないこと。どれも設計に「机上」と書いた。

## 14. タスク分解で守る条件

> タスク分解の時の 2 回目の検証（`design-validation.md` の末尾）で、14.4 と 14.8 の「起点は最後の刻みの時刻」と、歯止めの比べ方が改まった。今の決めは `design.md` の「続きの始まる時刻と、待ちの無い自分呼びのくり返し」に在る。14.9 の「30 を越えたら止める」は、開発者が 2026-12-30 に外した（親セッション経由。「タスクは３０超えててもよいですよ」）。

`/kiro-spec-tasks sakura-embed-directive` を走らせる人（別のモデルでもよい）への条件。この章だけで読めるように書く。詳しい中身は `design.md` の同じ名前の節に在る。

### 14.1 前提

- **`click-wait-tag` の実装が `main` に入っていること。** 入っていなければ、本 spec の実装のタスクを始めない。本 spec は、続きの 1 本の土台（`TalkMeta::follows_up`・`Follow`・`FollowStage`・`TalkWaitMsg::FollowBegan`・出口の規則 3・`TalkLifecycleSignal::FollowsUp`・`actor_replies.rs` の `AfterTrip`・`WaitMark::FollowUp`）を作らない。土台を作るタスクを足してはいけない。
- 設計の討議は済んでいて、決まっていない点は無い。
- この文書だけのウェーブでは、Windows のビルド・テスト・SSP の測りを 1 つもしていない。設計の「机上」は、コードを読んだだけの推論である。

### 14.2 最初のタスク: SSP の実機の測り

実装のタスクより前に置く。同じタスクで、着手の時の測り直し（下の 14.5 の行数、`sakura-time-directives`・`sakura-time-critical` が入っているか）も行う。

| # | 測る項目 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | 返事の末尾の `\e` の後、タグの後ろが出るか | 出ない | `on_reply` でつなぐ前に返事の末尾の `\e` を外す。要件 2.7・§8 |
| 2 | 返事に `OnTranslate` が掛かるか | 掛からない | `on_reply` の前に返事だけを翻訳へ回す。要件 2.9・§8 |
| 3 | `SenderType` の綴り | `internal,embed` | `ScriptOrigin::EMBED`。要件 6.1 |
| 4 | 待つ間の見え方と、待ちの間のクリック | 印なし・表示を保つ・クリックは解かない | 要件 3.3・5.5・§8 |
| 5 | 返事の `SecurityLevel: external` が効くか | 続きを下げる | 要件 6.6・§8（上がる向きには直さない） |
| 6 | 継ぎ目をまたいで続く効果（`\f`・スコープ・`\_a`〔範囲と ID が 1 つのままか〕・`\_q`・`balloonwait`・`nouserbreakmode`・`\![set,balloontimeout]`） | 全部続く。アンカーは 1 つの範囲のまま | **直さない。止めて報告する** |
| 7 | タグの前の選択肢は、タグの後ろが済んだ後に選べるか。待ちはいつ始まるか | 選べる。待ちは最後の続きの終わりで始まる | **直さない。止めて報告する** |
| 8 | タグの後ろに `\-` が在る台本を、タグより前で中断した時に終了するか | 終了しない | 終わりの理由を台本の全体から読む |
| 9 | `OnBalloonBreak`・`OnBalloonClose`・`OnBalloonTimeout` の中断位置と `Reference0` は、返事で置き換えた後の全体か | areka は最後の続きの台本（返事 ＋ 後ろ）が基準 | §8 の行だけ |
| 10 | 待ちの無い自分呼びのくり返しの速さ | 測るだけ | §8 の「1 刻みに 1 周」の行に SSP の値を書き添える |

- **6 と 7 の決まり**: SSP の答えが仮の答えと違ったら、設計を SSP に合わせて直さない。測った結果を開発者に報告して、決めを待つ。選択肢とアンカーが「じかに書いた時と同じに動く」ことは、開発者が決めた働きである。待つ間、6・7 に関わらないタスク（型・読み・受け口・kanade の判断）は進めてよい。
- 骨組み（区切りで止めて次のトークへ渡す）が変わる答えが出た時も、止めて報告する。
- 1〜5・8〜10 が外れた時は、表の右の所を直すタスクを足す。

### 14.3 最後のタスク: Windows の実機の確かめ

全部の実装と文書の後に置く。`design.md`「実機の確かめ」の 6 点（待つ間にバルーンが閉じない・継ぎ目で字が動かない・くり返しで周の間隔がずれていかない・待ちの間のダブルクリック・待ちの無いくり返しを 10 分・選択肢とアンカーをマウスで）。外れた時の直す所も、その表に在る。

### 14.4 先に書いて、失敗するのを見るテスト

次のテストは、実装より前に書き、失敗する（赤になる）のを見てから実装する。タスクの文に「先にテストを書き、失敗を確かめる」と書く。

| テスト | ファイル | 確かめる事 |
|---|---|---|
| 遅れとずれ | `crates/areka-sakura/src/playback_seam_tests.rs` | 待ちを持つ周を N 周つないだ時、続きの最初の合図が刻みを足さずに配られ、N 周目の合図の時刻が、じかに 1 本に書いた台本と同じである（周ごとに遅れが積もらない） |
| 歯止め | 同じファイル | 時刻が進まない周（返事が `\![embed,OnX]` だけ）の続きは、開始の中で合図を配らず、次の刻みで始まる。刻み 1 回につき、区切りに着く周は 1 つまで。閉じる指示が、次の刻みより前に効く |
| 選択肢（文字の層） | `crates/areka-emo-text/src/actor_seam_tests.rs` | 「続く」の知らせの後、追記の先渡しと合図が届いても、前の選択肢が済みにならず、その後の選択待ちで押せる |
| アンカー（文字の層） | 同じファイル | 開いたまま「続く」→ 追記 → 字 → 閉じ、で範囲が 1 つ・ID が 1 つ・題が前後の字をつないだ物になる |
| 選択肢（端から端まで） | `crates/areka-ghost/tests/script_embed_e2e_test.rs` | `\q[A,OnA]\![embed,OnX]\q[B,OnB]` で、最後の続きの終わりに選択待ちへ入り、A でも B でも選べる |
| アンカー（端から端まで） | 同じファイルか `areka-runtime` の `same_script_everywhere_tests.rs` | `\_a[ID]あ\![embed,OnX]い\_a` で、アンカーが 1 つの ID のまま効く |
| くり返しで増えない | `schedule/embed_loop_tests.rs`・e2e・`same_script_everywhere_tests.rs` | 1,000 周の後に、kanade の `State`・dispatcher・再生機・文字の層が持つ物が 1 周目と同じ |

実時間に頼るテストは作らない。時刻は手で刻み、SHIORI は見本の関数で返す。

### 14.5 ファイルの決まり（1,000 行の目安）

- 新しい処理は新しいファイルに書く: `areka-sakura` の `embed.rs`、`areka-ghost` の `script_embed_sink.rs`、`areka-kanade` の `actor_embed.rs`・`schedule/embed.rs`、`areka-emo-text` の `actor_seam.rs`。今のファイルへは、呼び出し・腕・欄・`mod` の登録だけを足す。
- 着手の時に行数を測る。1,000 行に近いファイルは、最初のタスクで先に分ける:
  - `areka-sakura/src/compile.rs`（922）: 「今の行数 + 30」が 990 を越えるなら、選択肢の待ち時間の読みを `choice_timeout.rs` へ出す（`anim-script-control` の設計が決めた分け方）。
  - `areka-kanade/src/actor.rs`（968。`click-wait-tag` が 48 行を移した後の値を測る）: 990 を越えるなら、返事の名札を決める `match` を `actor_origin.rs` へ出す。
  - `areka-emo-text/src/actor.rs`（952）: 「今の行数 + 10」が 990 を越えるなら、`TextSlotBinding` と `ResolvedBalloonText` を `actor_slot.rs` へ出し、`pub use` する。
- 行数と「1 ウェーブに emo-text の新しいファイル 1 本」の席を理由に、選択肢とアンカーの働きを削らない。席が足りない時は、開発者に諮る。
- `compile.rs`・`consumer_ledger.rs`・kanade の `msg.rs`・`actor.rs`・`schedule/mod.rs`・dola の `cue/`・`areka-emo-text` の `actor*.rs`・`sink.rs` を触るほかの spec とは、同じウェーブで実装しない。

### 14.6 ほかの spec への申し送り

相手の文書は、この文書だけのウェーブでは変えていない。実装のタスクの中に「申し送りを相手の文書か brief に書く」を 1 つ置く。

| 相手 | 伝える事 |
|---|---|
| `click-wait-tag` | 約束を 4 点変える: ⑴ `names_current` を「`from` と同じ」から「`from <= n < to`」に広げる。⑵ `Follow` を続きの列で使い回し、続きを始めるたびに段を `Asked` に戻す。⑶ `follows_up` を `stamp` でなく `on_reply` が立てる（あちらの Revalidation Triggers に当たる）。⑷ `WaitMark::FollowUp` の位置を、台本の頭の `\C` でなく、組んだ列の頭が追記の合図かで決める。`\![play,next]` の動きは変わらない |
| `sakura-time-directives` | 瞬間表示の区間と 1 字の間隔は、継ぎ目で引き継ぐ。`SeamState` に `pace` を足し、続きの組み立てが受け取って `\_q` の知らせを出し直す。本 spec とあちらのうち、後に実装する側が足す |
| `sakura-time-critical` | `\t` の区間は継ぎ目で続く。区間の控えを `carry_notes` で付け替える。後に実装する側が足す |
| `talk-fast-forward` | 進める操作は `\![embed]` の区切りを解かず、返事を待つ。「進める」と「出し直し」の印は続きへ移す。中身は、あちらの設計の「`\![embed]` の継ぎ目」に書いてある（2026-12-30）。区切りの型は `WaitForRelease` のままである。`follows_up` を立てる所が 1 つ増える |
| `talk-flow-tags` | `\__w` の基準の時刻は、続きのトークの始まりで振り出しに戻る。§8 に正典と違う点として書く |
| `talk-linked-voice` | `follows_up` を立てる所が 1 つ増える（`click-wait-tag` の Revalidation Triggers が、伝える相手として挙げている） |

### 14.7 実装の終わりに報告する事

- `roadmap.md` の「台本のコンパイルの列」に本 spec が無い。足す。
- `roadmap.md` の本 spec の前提に `click-wait-tag` を足す。
- 網羅台帳（`doc/ukadoc-coverage/ledger/sakura-script.toml`）に `\![embedrestart]` の行が無い。足すのは `ukadoc-catalog-refresh` の持ち場である。
- 網羅台帳の `owner` の登記と `roadmap-draft.md` の `owner_count` の更新は、この文書だけのウェーブでは行っていない。実装を始める時に行う。
- SSP の測りの結果（10 点）と、外れた点の扱い。
- `SerikoSink` は継ぎ目でも終わりの知らせを送る形にした（討議の決めの文面と違う。`design.md`「SeamAwareSinks」に理由が在る）。

### 14.8 続きの始まる時刻（討議で決まった）

討議の時点では保留だったが、開発者がじかに決めた。タスクへ持ち越す問いは無い。

- 続きは次の刻みを待たずに始める。起点は最後の刻みの時刻で、`Playback::resolve_choice`・`release` と同じく `advance_to_last_tick` で配る。要件 3.5 は直さない。
- 歯止め: 区切りに着いた時刻が、そのトークの起点を押した時刻と同じ（時刻が進んでいない）なら、その続きは次の刻みで始める。判定は `TalkDriver` が持つ 2 つの時刻で行い、実時間を見ない。
- 14.4 の「遅れとずれ」と「歯止め」のテストを、この実装より前に書く。

### 14.9 規模

タスクは 20〜23 個の見込みである（`design.md`「実装の順番と規模」）。30 を越える分解になったら、分解を止めて開発者に報告する。
