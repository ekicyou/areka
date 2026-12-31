# ギャップ分析: backlog-marks-rollback

- 分析日: 2026-12-30
- 基準: `5859a0e`（spec の初期化のコミット）
- 入力: `requirements.md`（未承認の下書き）、`brief.md`、`backlog-canon-store` の要件・設計・タスク（`main` に在る。実装は無い）、暫定設計 `doc/ideas/novel-redesign-2026-11-20/03-mark-backlog.md`、steering、pasta の章「ベースウェアとの取り決め」（2026-12-30 に GitHub の `main` から読んだ）。
- やり方: コードと文書を読んだだけである。この環境は Linux なので、ビルド、テスト、実機の確かめはしていない。
- 採る案は決めない。推す形は、理由をつけて書く。
- 2026-12-30 の要件の討議で、8 章の 11 件は全部 `requirements.md` に反映した。この文書の「仮定 n」は、`requirements.md` の「決定 n」に当たる。12 章の 11 は「`check_script` では知らせない」に決まった。

## 1. 要約

- **目印のイベントは、今の `\![raise]` の道をそのままでは通れない。** 目印を書いた 1 本が別の 1 本に置き換わっていると、`script_raise.rs` が捨てる。番号を照合しない頼み方が要る。設計済みの `timer-raise-directives` が、同じ理由で頼みの出どころの型（`RaiseSource`）を足す。
- **「送れないなら捨てない」（要件 2.5）を守るには、項目を捨てる場所が UI では足りない。** 送れるかどうかを知っているのは kanade だけである。kanade が送ると決めた時に、その場で捨てる形が要る。
- **トークの番号で「ここまでは貯めない」を決めるのが確実である。** ただし、番号は SHIORI だけの読み直しで 1 に戻る。置き場は残るので、読み直しの時に境の番号も戻す必要がある。
- **受け取り手の表は「1 つの命令に担当は 1 つ」だが、この spec の実装を止めない。** 本番のコードは担当が居るかだけを見る。表に 1 行だけ載せて、2 つ以上の受け口が拾っている前例もある。
- **パラレルの読み捨て（要件 1.10・5.8・7.6）は、今のコードで満たされている。** 足すのはテストだけである。
- **要件の文を直したい所が 11 件ある**（8 章）。重いのは、目印の大きさの上限に抜け道があること（1.9）、命令だけの 1 本が前の台詞を消すこと（7.2）、ウィンドウモードを出る命令の順番が守れないこと（5.6）の 3 つである。

規模は **M**、リスクは**中**。

## 2. 今の資産

### 2.1 `\![raise]` の道

| 段 | 場所 | 今の動き | この spec での扱い |
|---|---|---|---|
| 受け口 | `crates/areka-ghost/src/script_raise_sink.rs:70-108` | 名前と Reference を検査し、台本の安全度を決めて kanade へ頼む | 検査（`validate_notify`）と安全度の決め方を使い回す |
| 相と保留の判定 | `crates/areka-kanade/src/schedule/script_raise.rs:25`、`schedule/change.rs:108-118` の `drop_reason` | 定常でない、終了の保留、切り替えの保留のどれかなら、警告を出して捨てる | そのまま使える |
| **番号の照合** | `script_raise.rs:29-34` | 再生中のトークの番号が、頼んだ台本の番号と違えば、`info!` を出して捨てる。再生中のトークが無ければ送る | **要件 3.3 とぶつかる** |
| 名前と Reference の検査 | `script_raise.rs:35`、`actor.rs:792` | 空と改行と NUL だけを断る。許可の表は引かない | 要件 1.5・1.6・3.2 と同じ |
| 札 | `request_origin.rs:81-84` | `ScriptOrigin::RAISE.lowered_by(level)`。返事の台本の基本の出どころも同じ値になる | 要件 3.7・3.8 と同じ |
| 空の返事 | `schedule/mod.rs:287-290` | 値が空の 200 では何もしない | 要件 3.5 と同じ |
| 台本の返事 | `schedule/steady.rs` の `on_reply` | 再生中のトークを置き換える。先頭が `\![parallel]` の台本だけは置き換えない（`:807-809`） | 要件 3.4 は後半に触れていない |

演劇のゴーストでは、遊ぶ人が行を選ぶ時に、たいてい別の 1 本が続きを待っている。番号の照合は、一番よくある使い方で目印のイベントを捨てる。

SHIORI の呼び出しの失敗は 2 種類に分かれる。

- **エラー応答（400・500 など）**: `crates/areka-kanade/src/actor_sstp.rs:24-52` の `fold_error_response` が 204 と同じ扱いに直す。会話は続く。
- **通信の失敗（接続・期限切れ・通信・内部）**: `schedule/mod.rs:701-705` が終了の手順へ進める。ゴーストは降り、置き場も一緒に無くなる。

### 2.2 選ぶ操作の知らせを kanade が受ける道

- UI の押下を kanade が受ける前例は、アンカー（`schedule/anchor.rs:53-93`）と選択肢である。どちらも UI は送るだけで、受けるかは kanade が決める。
- kanade の殻が、`step` を呼ぶ前に今の状態で受け付けを決める前例が在る（`actor.rs:214-232`。SSTP の SEND と NOTIFY）。
- `KanadeMsg`（`msg.rs:230`）は `Clone` も `Debug` も持たないので、関数を載せた伝言を足せる。`Input` と `step` は純粋なままにできる。
- UI からは `GhostSession::kanade()`（`crates/areka-session/src/ghost_session_handle.rs:28`）で送り口を引ける。置き場は `backlog-canon-store` の `GhostSession::backlog()` で引ける。
- `areka-ghost` は `areka-kanade` に依存し、逆は無い。kanade は置き場の型を知ることができない。

### 2.3 トークの番号と、1 本の始まり

- 番号を振るのは kanade である（`schedule/mod.rs:155-159` の `take_talk_id`）。1 から始まり、増えるだけである（`schedule/types.rs:315`）。
- 開始は、中継のスレッドを通って dispatcher に着く。dispatcher の `play`（`crates/areka-ghost/src/dispatcher.rs:390-407`）が受け口を複製し、直後に `begin_talk` で番号と出どころを渡す。
- **kanade が開始を送ってから受け口ができるまでに、間がある。** ゴーストの切り替えの門が開始を預かることもある（`dispatcher.rs:319`・`dispatcher_hold.rs:36`）。「受け口ができた時の置き場の世代」で古い 1 本を見分けると、この間に巻き戻しが起きた 1 本を新しい 1 本と取り違える。
- SHIORI だけの読み直しは実行系を作り直す（`crates/areka-session/src/ghost_session_runtime.rs:179-222`）。番号は 1 に戻り、置き場は残る。

### 2.4 組み立て（`compile.rs`）

- 知らない `\![…]` も含めて、`GenericCommand` は全部合図になる。長さは、時間つきの指令（`\![move,…]` など）のほかは 0 である（`crates/areka-sakura/src/compile.rs:444-456`）。`\![play,mark,…]` などは、今も合図として全部の受け口に届いている。**読む段と組み立ての段を変えなくても、受け口は拾える。**
- 合図が 1 つでもあれば、頭に全消し（`ClearAll`）が入る（`compile.rs:680`）。`\![play,unmark]\e` だけの 1 本は、前の台詞を消す。`\![raise,…]\e` も同じである。
- 合図の `actor` は、書かれた時のスコープになる。`backlog-canon-store` の受け口は `ScopeGate` に包まれるので、上限を越えるスコープで書いた命令は `debug!` だけを残して消える（`crates/areka-runtime/src/scope_cue.rs:130-142`）。`\__v` は、同じ理由で `actor` をいつも 0 にする設計になっている。
- `compile.rs` は 922 行である。

### 2.5 パラレル

- 流れで当てる命令の表は `crates/areka-sakura/src/parallel.rs:41-68` の `APPLIED_COMMANDS` である。`play` の行は `pos`・`zorder`・`scale`・`alpha`・`crop`・`sound,fade`・`fastforward`・`fastmode` だけで、`mark`・`clearlog`・`unmark`・`again` は無い。
- 表に無い命令は、警告 `parallel_tag_discarded` を 1 行出して読み捨てる。`check_script` も同じ関数で診る（`crates/areka/src/mcp/check_script_judge.rs` の `read_all`）。
- 流れの受け口の列（`crates/areka-session/src/runtime_boot.rs:126-138`）に、バックログの受け口は入らない設計である。

### 2.6 受け取り手の表（`consumer_ledger.rs`）

| 決まり | 場所 |
|---|---|
| 同じ（名前, 第 1 引数）の 2 度目の登記を断る。担当が違っても断る | `crates/areka-runtime/src/consumer_ledger.rs:279-284` |
| 同じ名前で、第 1 引数の有る行と無い行を一緒に置けない | 同 `:285-300` |
| 本番の呼び手は、担当が居るかだけを見る | `crates/areka-runtime/src/strict_judges.rs:31` の 1 か所。`check_script` もこれを通る |
| 一致のテストは、本体の 13 の受け口だけを見る。`areka-ghost` の受け口は「外の担当」になる | `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` の `runtime_sink_of` |

**表の 1 行を 2 つ以上の受け口が読む前例がある。** 追記の合図（`APPEND_TAG_CARRIER`）の担当は `TextLayer` の 1 行だが（`:371`）、`BalloonLifecycleSink`（`talk_lifecycle.rs:332`）と seriko（`looper_trigger.rs:301`）も同じ合図を読む。表の説明は「1 つの出現に担当は 1 つまで」と書いていて、この前例とは合っていない。

## 3. `backlog-canon-store` の設計の上に足す物

`backlog-canon-store` はまだ実装が無い。次は、その設計が決めたファイルと型のうち、この spec が広げる物である。

| 設計の物 | 広げ方 | 設計の決まりとの関係 |
|---|---|---|
| `areka-ghost/src/backlog_store.rs` の `BacklogItem` | 目印の欄を足す。読み手には「付いているか」だけを見せる | `#[non_exhaustive]` なので、外の読み手は壊れない |
| 同 `BacklogStore` | 目印を付ける、全部外す、空にする、ある項目から後ろを捨てる、「ここまでは貯めない」番号の 5 つを足す | 新しい口だけで済む |
| 同 `BacklogRevision` | 目印が付いた時と外れた時にも変える | **設計の「字が足された時と行が捨てられた時に変わる」を広げる。** 同設計の「見直しのきっかけ」に当たる |
| 同 `OpenLine` | 項目が消えた後の扱いを足す（下の ①） | **設計に決まりが無い** |
| `areka-ghost/src/backlog_sink.rs` の `BacklogCueSink` | `play` の 4 つを拾う。`begin_talk` で番号と出どころも受け取る | 設計の合図の表は「ほかは何もしない」。腕を足す |
| `areka-session/src/backlog_boot.rs` の `sink_for`・`offer` | 上限を越えるスコープの扱い（下の ②）と、番号の境を戻す所（下の ③） | 下を参照 |
| `areka-session/src/ghost_session_handle.rs` の `GhostSession::backlog` | 隣に、項目を選ぶ口を足す | 新しい口 |
| `areka-runtime/src/consumer_ledger.rs` の `CommandConsumer::BacklogSink` | 行を足す。担当の種類は増やさない | 設計の行 `(VOICE_TAG_CARRIER, None, BacklogSink)` の隣 |

### 設計とぶつかる要件

| # | 要件 | ぶつかる所 | 直し方の案 |
|---|---|---|---|
| ① | 5.2（空にした後の字を新しい項目に貯める） | `OpenLine` は、書きかけの項目の値、保留中の改行、`clipped` を台本の終わりまで持つ。空にした後もそのままだと、保留の改行が残る。1 行が 256 KiB を超えて `clipped` が立っていると、空にした後の字が全部捨てられる | 足す時に、書きかけの項目が置き場に無ければ `OpenLine` を初めの状態へ戻す |
| ② | 7.4（効かなかった命令を警告に残す）、5.1・5.3 | `BacklogCueSink` は `ScopeGate` に包まれるので、`\p[3000000000]\![play,clearlog]` は `debug!` だけを残して消える | 組み立てで `actor` を 0 にする（`\__v` と同じ形）か、命令の合図だけを包みの外で受ける |
| ③ | 2.6 と 6.5 の組み合わせ | 置き場は SHIORI だけの読み直しをまたいで残り、番号は 1 に戻る。「N 番までは貯めない」を残すと、読み直しの後の 1 本が貯まらない | `rebuild_runtime_in_place` が置き場を預ける時に、番号の境を戻す。古い台本のスレッドは、その前に止まって合流している |
| ④ | 1.9 と、設計の「確保量は 1 MiB 以下」 | 設計のメモリの見積もりに、目印の分が無い。Reference を 1 つずつ `String` で持つと、字のバイト数の上限だけでは確保量を抑えられない（8 章の 1） | 個数の上限を足すか、全部を 1 本の文字列にして持つ |
| ⑤ | 6.2（目印の変化を知れる） | 上の `BacklogRevision` の行のとおり | 印の意味を広げ、`backlog-viewer` へ伝える |

要件 6.4（上限で頭の行から捨てる間も目印を残す）は、設計の捨て方（行の無くなった項目だけを無くす）のままで満たせる。要件 4.3（サーフェスを覚える）も、`note_surface` と `append` が別の口なので、`append` だけを呼ばなければ満たせる。

## 4. 要件と資産の対応

「無し」は作る物、「制約」は今の作りに合わせる物、「済み」は今のコードか `backlog-canon-store` の設計のままで満たせる物を指す。

| 要件 | 今の資産 | 区分 | 注 |
|---|---|---|---|
| 1.1・1.2・1.3・1.8 | 合図は届いている。受け口は台本ごとに複製される | 無し | 受け口が目印を覚え、項目を作る時か、在ればその場で付ける |
| 1.4・1.5・1.6・1.7 | `raw_args` と `validate_notify` | 済み（使い回す） | イベント名は 2 つ目の引数、Reference0 は 3 つ目からになる |
| 1.9 | 無し | 無し | 抜け道がある（8 章の 1） |
| 1.10・5.8 | `parallel.rs:41-68`・`:155` | 済み | 読み捨ての見本に 4 つを足す |
| 2.1〜2.4 | 無し | 無し | 置き場の 1 つの操作で「在るか・目印があるか・捨てる・目印を返す」を済ませる |
| 2.5 | `drop_reason` | 制約 | 5 章 |
| 2.6・2.7 | `begin_talk` が番号を渡す | 制約 | 2.3 節と 3 章の ③ |
| 2.8 | GET を送るだけでは再生は止まらない | 済み | `\![raise]` と同じ |
| 3.1・3.2・3.4・3.5・3.7・3.8 | `EventId::ScriptRaise` と名札 `SCRIPT_RAISE_ORIGIN` | 済み（使い回す） | — |
| 3.3 | `script_raise.rs:29-34` が捨てる | **制約** | 5 章 |
| 3.6 | 2.1 節の 2 種類 | 済み | 文を分けたい（8 章の 4） |
| 4.1〜4.4 | 無し | 無し | 6 章 |
| 4.5 | 無し | 無し | 6 章。記録を 1 回にする所を決める |
| 5.1〜5.3・5.7 | 無し | 無し | 3 章の ① |
| 5.4〜5.6 | `play,stage` を読むコードは `crates/` に 0 件 | 無し・**未確定** | 順番の約束が要る（7 章の仮定 9・11） |
| 6.1・6.3〜6.6 | `backlog-canon-store` の寿命と読む口 | 済み | 置き場は 1 体に 1 つ |
| 6.2 | `BacklogRevision` | 制約 | 3 章の ⑤ |
| 7.1 | 命令を足すだけ | 済み | — |
| 7.2 | `compile.rs:680` | **制約** | 命令だけの 1 本で崩れる（8 章の 2） |
| 7.3 | `script_raise_sent` は `debug!` で、捨てた数が無い | 無し | 記録を 1 行足す |
| 7.4 | — | 制約 | 3 章の ② |
| 7.5 | 表に行が無いので、今は `unknown_command` が出る | 無し | 4 行を足す |
| 7.6 | `check_script_judge.rs` の `read_all` | 済み | テストだけを足す |
| 7.7・7.8 | `script_raise_tests.rs`（`step` を直に動かす）、`script_raise_e2e_test.rs`（`areka-ghost` の通し） | 使い回す | 通しのテストは Windows だけで動く |

## 5. 目印のイベントの送り方（要件 2.5・3.3）

### 5.1 番号の照合をどう外すか

| 案 | 中身 | 良い所 | 困る所 |
|---|---|---|---|
| **㋐ `RaiseSource` に乗る** | 設計済みの `timer-raise-directives` は、`ScriptRaise::talk_id` を `source: RaiseSource`（`Talk`／`Timer`）に替える（同 `design.md` の KanadeRaise）。ここに目印の種類を 1 つ足す | 判定、検査、札、返事の扱いが全部同じ道を通る。取り決めの「正典の `\![raise]` と同じ道」に合う | どちらが先に着地するかで、足す人が変わる。`Timer` は 1 回ぶんの札（`RaiseRound`）を持つので、そのままは使えない |
| ㋑ 今のトークの番号を書く | 殻が、受けた時の今の番号を `talk_id` に入れる | 型を変えない | 番号が「書いた台本」を指さなくなり、記録が誤る。`RaiseSource` が入ったら直すことになる |
| ㋒ 別のイベントの種類を作る | `EventId` と `KanadeMsg` に目印の専用の種類を足す | 記録と札を分けられる | `EventId` の網羅の `match`（`request_origin.rs`・`actor.rs` の 2 か所・`msg.rs`）と、空の返事の腕を全部足す。得る物が少ない |

推す形は ㋐ である。この spec が先に着地するなら、`RaiseSource` を `timer-raise-directives` の設計の形で先に作り、`Timer` は足さない。

`click-wait-tag` は、続きの頼みを `KanadeMsg::PlayNext` にし、`RaiseSource` に種類を足さないと決めている。目印は待ちの後始末を持たないので、同じ形にする理由は無い。

### 5.2 どこで項目を捨てるか

| 案 | 流れ | 要件 2.5 | 要件 2.6 |
|---|---|---|---|
| **K1 kanade が決めた時に捨てる** | UI が「項目の見分けの値と、捨てる関数」を kanade へ送る。kanade の殻が `drop_reason` を見て、送れるなら関数を呼ぶ。関数は置き場の鍵の中で、在るかと目印を見て、捨てて、目印を返す。kanade は続けて GET を送る | 守れる | 守れる。kanade は最後に振った番号を知っていて、関数に渡せる |
| K2 UI が捨ててから送る（暫定設計の形） | 置き場で捨て、目印を kanade へ送る | **守れない**。切り替えの保留の間は、行だけが消える | 番号の境を「最後に始まった番号」で決めるので、送ったばかりでまだ始まっていない 1 本が漏れる |
| K3 UI が先に状態を尋ねる | `StatusQuery` の答えを見て捨てる | 答えの後に状態が変わると守れない | K2 と同じ |
| K4 kanade が受けたと答えてから UI が捨てる | GET の後に UI が捨てる | 守れる | 返事の 1 本が先に始まりうる。新しい項目まで消える |

推す形は K1 である。

- 関数を渡す形なら、kanade は置き場の型を知らなくて済む。`KanadeConfig::boot_record`（`msg.rs:734`）に、関数を受け取る前例がある。
- 連打の 2 回目は、項目がもう無いので何も起きない（要件 2.4・3.1）。
- 「選ばれた」時点は、クリックした時ではなく、kanade が受けた時になる。kanade が SHIORI の返事を待っている間のクリックは、返事の処理の後に扱われる。
- 選ぶ口は、すぐには結果を返せない。一覧の窓は、変化の印を見て描き直す。
- kanade が止まっている時は、伝言を送れないので何も捨てられない。

## 6. 出し直しの印（要件 4・仮定 8）

### 6.1 「先頭か」をどこで見るか

| 案 | 中身 | 良い所 | 困る所 |
|---|---|---|---|
| **A 組み立てで見る** | `compile` が先頭の印だけを合図にする。先頭でない印は、警告を 1 行出して合図にしない | 判断と警告が 1 か所になる。受け口は、合図が来たら効かせるだけでよい。音や字を受け持つ後の spec も同じ合図を読める | `compile.rs`（922 行）に触る。中身は新しいファイルに置き、足すのは数行にする必要がある |
| B バックログの受け口で見る | 字と待ちの合図がまだ届いていないかを見る | 組み立てに触らない | 警告が受け口ごとに出る。`talk-fast-forward` は字の時刻を組み立てで決めるので、同じ判断をもう一度書くことになる |

要件の Adjacent expectations は「先に着地した方が作り、記録も 1 か所で出す」と書いているので、A が合う。A なら、合図の `actor` を 0 にする所（3 章の ②）も同じ場所に置ける。

「最初の字と待ち」に何を含めるかは決まっていない。取り決めが待ちとして名を挙げるのは `\w` と `\_w` である。選択肢の表示の文、`%username`、待つ形の `\![move,…]`（`timed_directive_of`）、`\x` を含めるかを設計で決める。

### 6.2 表をどう書くか（`\![play,again]` を 3 本が拾う件）

| 案 | 中身 | 注 |
|---|---|---|
| **甲 1 行だけ載せる** | 最初に着地した spec が `("play", Some("again"), …)` を載せる。後の spec は行を足さず、受け口で合図を読む | 追記の合図と同じ形。表の説明に「担当は代表で、ほかの受け口も読むことがある」と書き足す。後の spec が 2 行目を足すと、表を組む時に panic するので、気づかずに重ねることは無い |
| 乙 担当を並びにする | 表の値を担当の並びに替える（暫定設計の 5.9 節。`00-architecture.md` の 3 章もこの向き） | 一致のテスト、見本、網羅の `match` に波及する。`brief.md` の見立てで ＋2〜3 タスク。本番の呼び手は在るかしか見ないので、動きは変わらない |

案 A を採るなら、担当は `ScriptCompile`（`set,choicetimeout` と同じ）と書ける。案 B なら `BacklogSink` になる。`sound-canon-tags` の暫定設計は「音の層は `play` の命令を自分では読まない」と書いているので、実際に読む受け口は、当面この spec と `talk-fast-forward` の 2 つの見込みである。

## 7. 「仮定」の表と今のコード

| # | 仮定 | コードとの照合 |
|---|---|---|
| 1 | 英数字でない Reference を断らない | **合う。** `validate_notify` は改行と NUL だけを断る。欠番の印と同じ値だけは、送る時に空へ替わる（`actor.rs:832`）。`\![raise]` も同じである |
| 2 | 2 つ目の目印で置き換える | 合う。妨げる物は無い |
| 3 | 1 つ 1,024 バイト。合計は約 100 KiB | **合わない所がある。** 空の Reference は 0 バイトなので、いくつでも書ける。1 字ずつの Reference を 1,000 個並べた目印も通り、入れ物の分で合計は数 MB になる（8 章の 1） |
| 4 | 起動の前と、終了・切り替えの途中は、捨てず送らない | **合う。** `drop_reason` が 3 つの場合を見分ける。切り替えの台詞を遊ぶ人が中断すると、切り替えは取りやめになり、定常へ戻る（`change_cancel_tests.rs:25`）。ただし、UI で捨てる形では守れない（5.2 節） |
| 5 | 巻き戻しの前に始まった 1 本の、後の字を貯めない | できる。番号の境が要る（2.3 節、3 章の ③） |
| 6 | 送った後の失敗は `\![raise]` と同じ | 合う。中身は 2 種類で、エラー応答では会話が続き、通信の失敗ではゴーストが降りる（2.1 節） |
| 7 | 札は `internal,raise`。外から来た 1 本の目印は `external` | **札は合う。「外から来た」の言い方が合わない。** MCP の `sakurascript` と SHIORI の post は `Owned`・`local` で（`crates/areka-talk/src/origin.rs:138-150`）、`local` で送られる。`external` になるのは `is_external_treated`（`:192`）が真の台本だけである。`\![play,clearlog]` などを出どころで止める行は、`script_restriction.rs` に無い |
| 8 | 出し直しの印の確かめを、先に着地した方が作る | できる。組み立てに置けば、後の spec も同じ合図を読める（6 章） |
| 9 | `play,stage` は読まない。`shell-multi-compose` が働きを呼ぶ | 読むコードは 0 件で、合う。**ただし、呼び方しだいで仮定 11 が崩れる**（下の行） |
| 10 | 空にした後の字と目印を新しい項目に貯める | できる。`OpenLine` を戻す決まりが要る（3 章の ①） |
| 11 | 目印 → 出る命令 → 字、の順なら目印を残す | **順番の約束が無いと守れない。** `shell-multi-compose` の暫定設計は、舞台の命令を UI のスレッドへ送る。UI が後から「全部外す」を呼ぶと、その間に出た字で項目ができていて、その目印も外れる。`\![play,unmark]` は台本のスレッドで順に効くので、問題は無い |
| 12 | パラレルの流れの 2 つの命令を読み捨てる | **済んでいる。** 取り決めの表にも `APPLIED_COMMANDS` にも無い |

仮定 11 の直し方は 3 つある。① バックログの受け口が `\![play,stage,0]` を自分で拾い、開いているかと劇の中かを共有の印で見る。② 舞台の受け口が、台本のスレッドで効くかを決め、その場で「全部外す」を呼ぶ。③ 「全部外す」に「この見分けの値より前の項目だけ」という引数を持たせる。舞台の側の設計がまだ無いので、この spec は②と③のどちらでも呼べる口を用意するのが安全である。

## 8. コードから見て、直したい要件

| # | 要件 | 根拠 | 直し方の案 |
|---|---|---|---|
| 1 | 1.9・仮定 3 | 上限はバイト数だけで、空の Reference を数えない。Reference を `String` で 1 つずつ持つと、空でも 24 バイトずつ要る | Reference の個数にも上限を置く（例: 64 個）。または「区切りも 1 バイトと数える」と書く |
| 2 | 7.2 | `compile.rs:680`。合図が在ると頭に全消しが入るので、`\![play,unmark]\e` だけの 1 本は、書かない時と違って前の台詞を消す。`\![raise]` も同じである | 「字か、画面を変えるタグの在る 1 本では」と条件を付け、命令だけの 1 本は `\![raise,…]` だけの 1 本と同じとする。`\__v` の「合図を空にする」形は使えない（命令が受け口に届かなくなる） |
| 3 | 5.4・5.6 | 7 章の仮定 11 | 5.6 を「書かれた順に効く」と言い直し、守る約束を Adjacent expectations の `shell-multi-compose` の行に書く |
| 4 | 3.6・3.5 | `actor_sstp.rs:24-52`・`schedule/mod.rs:701-705` | エラー応答は 3.5 の「返事なし」に入れ、3.6 は通信の失敗だけにする。通信の失敗ではゴーストごと降りるので「捨てた項目を戻さない」は意味を持たない |
| 5 | 仮定 7・3.7 | `origin.rs:138-150`・`:192` | 「外から来た 1 本」を「外から来たと扱う 1 本（`is_external_treated`）」に直す |
| 6 | 2.5 | `schedule/change.rs:108-118`、`ghost_session_runtime.rs:179-222` | 「SHIORI を読み直している間と、止まった後」を足す。「起動が済んでいない」は、`\![raise]` が断る相と同じと書く。起動の挨拶の途中は、定常に入っていれば送られる |
| 7 | 3.4 | `schedule/steady.rs:807-809`、取り決めの「待ちの間のクリックと入力」 | 「先頭が `\![parallel]` の台本は置き換えず、再生中の 1 本を続ける」を足す。この時、続いた 1 本の字は 2.6 により貯まらない |
| 8 | 5.2 と 5.3 | 目印 → 字 → `unmark` → `clearlog` → 字、の順だと、外した目印が 5.2 によって新しい項目に戻る | `unmark` に着いた時に項目がもう在れば、その 1 本が覚えている目印も捨てる、と書く |
| 9 | 2.6 | 5.2 節。クリックした時と kanade が受けた時がずれる | 「選ばれた」を「areka がイベントを送ると決めた時」と定義する |
| 10 | 4.5・7.5 | 表は位置を見ないので、行を足すと、先頭でない印も `check_script` で何も出ない（`check_script_judge.rs:78`） | 先頭でない印を知らせるかを決めて書く。知らせるなら、検出点を 1 つ足す（`strict.rs`・`check_script_judge.rs`・`areka-tools.md` の表） |
| 11 | 4.1 | 6.1 節の終わり | 「最初の字と待ち」に入る物を並べる |

`backlog-canon-store` は「行の値で選ぶ」口を持たない。要件 2.2（どれか 1 行を選ぶ）は、`backlog-viewer` が行の属する項目の見分けの値を渡せば満たせる。直す必要は無い。

## 9. 実装の案

| 案 | 中身 | 良い所 | 困る所 |
|---|---|---|---|
| A 今の（設計済みの）ファイルに足す | 目印と操作を `backlog_store.rs`・`backlog_sink.rs` に、選ぶ腕を `actor.rs` に足す | 新しいファイルが少ない | `backlog_store.rs` は見込み 340 行から約 480 行になる。`actor.rs` は 968 行で余裕が 32 行しか無い |
| B 目印の置き場を別に作る | 見分けの値 → 目印の表を、置き場の外に持つ | `backlog-canon-store` の型に触らない | 上限で捨てる、空にする、変化の印の 3 つを 2 つの置き場でそろえる必要がある。鍵も 2 つになり、2.1 と 6.3 を一度に守れない |
| **C 混ぜる** | 目印は項目の欄に入れる。目印の読み、選ぶ伝言の処理、出し直しの印の判断は、それぞれ新しいファイルに置く | 鍵は 1 つで済む。上限に近いファイルに足すのは数行になる | ファイルが 3〜4 個増える |

推す形は C である。

### 触るファイル（案 C・5 章の ㋐ と K1・6 章の A と甲を採った時）

行数は 2026-12-30 の実測。「設計」は `backlog-canon-store` が作るファイルの見込みの行数である。

| ファイル | 今 | 足す物 |
|---|---|---|
| `crates/areka-ghost/src/backlog_store.rs` | 設計 340 | 目印の欄と 5 つの操作 |
| `crates/areka-ghost/src/backlog_sink.rs` | 設計 190 | `play` の腕、番号と出どころ |
| `crates/areka-ghost/src/backlog_mark.rs`（新） | — | 目印の型、読み、上限 |
| `crates/areka-ghost/src/lib.rs` | 90 | 宣言 |
| `crates/areka-ghost/src/script_raise_sink.rs` | 136 | 安全度を決める式を関数に出す（`click-wait-tag` も同じ直しをする）。`source` の追従 |
| `crates/areka-kanade/src/msg.rs` | 770 | 選ぶ伝言と `RaiseSource` |
| `crates/areka-kanade/src/actor_mark_select.rs`（新） | — | 受け付けの判断と、捨てる関数の呼び出し |
| `crates/areka-kanade/src/actor.rs` | **968** | 腕を数行 |
| `crates/areka-kanade/src/lib.rs` | 128 | 公開 |
| `crates/areka-kanade/src/schedule/script_raise.rs` | 66 | 番号を照合しない種類 |
| `crates/areka-sakura/src/play_again.rs`（新） | — | 先頭の判断と警告 |
| `crates/areka-sakura/src/compile.rs` | **922** | 呼び出しと、`play` の命令の `actor` |
| `crates/areka-runtime/src/consumer_ledger.rs` | 467 | 行を 4 つと説明 |
| `crates/areka-session/src/ghost_session_handle.rs` | 299 | 項目を選ぶ口 |
| `crates/areka-session/src/backlog_boot.rs`・`ghost_session_runtime.rs` | 設計 80・265 | 読み直しの時に番号の境を戻す |
| テスト | — | 上の新しいファイルの兄弟、`backlog_*_tests.rs`、`script_raise_tests.rs`（255）、`consumer_ledger_test_support.rs`（197）の見本 4 つ、`parallel_tests.rs`（230）、`check_script_judge_tests.rs`（627）、`check_script_parallel_tests.rs`（393）、`areka-ghost/tests/ghost/` の通し |
| 文書 | — | `doc/compat-architecture.md`（areka 独自の命令の節。`actor,enter` の節が前例）。ukadoc に無い命令なので、網羅台帳の行は要らない見込み |

触らずに済む物: `decode.rs`（508）、`parallel.rs`（238）、`schedule/mod.rs`（831）、`schedule/steady.rs`（954）、`areka-ghost/src/runtime.rs`（940）、`dispatcher.rs`（730）、`runtime_boot.rs`（264）、`check_script_judge.rs`（187。8 章の 10 で知らせると決めたら触る）。担当の種類を増やさないので、`script_restriction_tests.rs` と一致のテストの網羅の `match` も変わらない。`impact_table.rs` と `doc/impact-tiers.md` の行は**要る**（担当の在る命令に段の行が無いとテストが赤になる。設計の検証で見つけて直した）。

### 1,000 行の上限

見張りは `crates/log-capture-kit/tests/file_length_guard_test.rs` で、`.rs` のファイルに掛かる。

- **`compile.rs`（922）**: `backlog-canon-store` の設計が約 38 行、`click-wait-tag` の設計が約 58 行を足す。両方が着くと 1,000 行を超える計算になる。どちらの設計も 667 行の時の見積もりなので、実装の前に数え直しが要る。この spec は中身を新しいファイルに置く。
- **`actor.rs`（968）**: `click-wait-tag` が返信の関数を別のファイルへ出して減らす。`timer-raise-directives` は 5 行足す。この spec が先でも、腕の数行なら収まる。
- ほかに、この spec で上限に届くファイルは無い。

## 10. ほかの spec との重なり

> 今の形: `crate-tangle-interface` は着地済みで、場所と行数は `design.md` の表が今の物である。

`roadmap.md` の「直列の列」の表（338 行から）に、この spec の名前は無い。触るファイルで見ると、**台本のコンパイル**の列と **kanade の進行**の列、それに `consumer_ledger.rs` へ行を足す群れに入る。設計済みでない spec は brief と暫定設計から拾ったので、要件か設計ができたら変わりうる。

### 文書だけのウェーブの兄弟（仕様2）

| spec | 重なるファイル |
|---|---|
| `talk-fast-forward` | `compile.rs`・`consumer_ledger.rs`・`msg.rs`・`actor.rs`（・`dispatcher.rs`・`drive.rs` は相手だけ）。出し直しの印も分け合う |
| `sakura-time-directives` | `compile.rs`・`consumer_ledger.rs`。`\_q` の範囲を `BacklogCueSink` へ知らせる約束があるので、`backlog_sink.rs` も |
| `sakura-embed-directive` | `compile.rs`・`msg.rs`・`actor.rs`・`consumer_ledger.rs`・`script_raise_sink.rs`（手本として挙げている） |
| `sound-canon-tags` | `compile.rs`・`consumer_ledger.rs`。`\![play,again]` で音を止める |
| `text-ruby` | `compile.rs`・`consumer_ledger.rs` と見本 |
| `anim-script-control` | `consumer_ledger.rs`。`roadmap.md` は台本のコンパイルの列にも挙げている |
| `makoto-reload-directives` | `consumer_ledger.rs` とテスト。読み直しの道（`areka-session`）は別の関数の見込み |
| `tasktray-minimize` | `consumer_ledger.rs`。kanade は `schedule/events*.rs` で、重ならない |
| `sstp-receive` | `msg.rs`・`request_origin.rs`（この spec は後者を読むだけ） |
| `text-align-shadow-canon` | `check_script_judge_tests.rs` だけ |
| `desktop-change-events`・`now-playing-events` | brief にファイルの一覧が無い。kanade の列に居て、`events_allowed.rs` に行を足す見込み。この spec は触らない |
| `update-check-options` | kanade の `schedule/events.rs`・`resources.rs`。重ならない |
| `link-context-copy` | kanade の `lib.rs` を触る場合だけ |
| `anchor-style-canon`・`text-reveal-keyframe`・`element-keyframe-motion`・`tasktray-icon-animation`・`puppet-d3d11-draw`・`start-menu-entry`・`flele-music-formats`・`popup-menu-shell-look` | brief を読んだ範囲では、重なりは見つからなかった。`doc/compat-architecture.md` は末尾への追記だけなら許されている |

`consumer_ledger.rs` に行を足す spec は、`roadmap.md` の決まりで互いに直列になる。

### 設計済みで、まだ実装の無い spec

| spec | 重なるファイル | 合わせること |
|---|---|---|
| `backlog-canon-store` | `backlog_*.rs`・`compile.rs`・`consumer_ledger.rs`・`ghost_session_handle.rs`・`ghost_session_runtime.rs` | この spec はその着地の後に実装する |
| `timer-raise-directives` | `msg.rs`・`actor.rs`・`script_raise.rs`・`script_raise_sink.rs`・`consumer_ledger.rs` | `RaiseSource` の形 |
| `click-wait-tag` | 上と同じ 5 つと `compile.rs` | `(play, next)` の行は選別子つきなので、この spec の行と一緒に置ける。安全度の式を出す関数を 1 つにする |
| `talk-flow-tags`・`range-choice-tag`・`seriko-script-triggers`・`balloon-inline-image`・`sakura-time-critical` | `compile.rs`。`range-choice-tag` のほかは `consumer_ledger.rs` も | 同じウェーブに置かない |
| `balloon-markers`・`tasktray-balloon`・`tasktray-ghost-icon`・`file-watch-directives`・`surface-restore-event` | `consumer_ledger.rs` | 同上 |
| `ghost-communicate`・`os-state-events` | `msg.rs`・`actor.rs` | 同上 |

走っている `crate-tangle-interface` は `areka-runtime`・`areka-session`・`areka-ghost` を触る。着地の後は、上の表の場所と行数を引き直す必要がある。

## 11. 規模とリスク

- **規模 M（3〜7 日）**: 新しい仕組みは「kanade が捨てる関数を呼ぶ」形だけで、ほかは前例がある。`brief.md` の 8〜11 タスクの見立てと合う。表の値を並びにする案（6.2 節の乙）を採ると 2〜3 タスク増える。
- **リスク 中**: `backlog-canon-store` の実装がまだ無く、その設計は SSP の測りの結果で変わりうる（同要件 8.3）。項目の分け方が変わると、目印の付き方も見直しになる。`compile.rs`・`actor.rs`・`consumer_ledger.rs` は触る spec が多く、着地の順で直す量が変わる。

## 12. 設計への申し送り

### 決めること

1. 項目を捨てる場所と、選ぶ伝言の形（5.2 節。推す形は K1）。
2. 番号の照合の外し方と、`RaiseSource` をどちらの spec が作るか（5.1 節。推す形は ㋐）。
3. 「ここまでは貯めない」番号の持ち方と、SHIORI だけの読み直しで戻す所（2.3 節、3 章の ③）。
4. 目印の上限の数え方と、持ち方（8 章の 1）。`backlog-canon-store` の「確保量は 1 MiB 以下」のテストに目印を含める。
5. 出し直しの印の「先頭」を見る場所と、「字と待ち」に入る物（6.1 節。推す形は組み立て）。
6. `\![play,again]` の表の書き方（6.2 節。推す形は甲）。
7. 上限を越えるスコープで書いた `play` の命令の扱い（3 章の ②）。
8. 空にした後の `OpenLine` の戻し方と、直近のサーフェスを残すか（3 章の ①）。要件は、サーフェスについて書いていない。暫定設計は残す。
9. ウィンドウモードを出る時の「全部外す」の口の形（7 章の仮定 11）。
10. 変化の印の意味を広げることと、`backlog-viewer` への伝え方（3 章の ⑤）。
11. 先頭でない出し直しの印と、読めない目印を、`check_script` で知らせるか（8 章の 10）。`\![raise]` は、イベント名が空でも知らせない。

### 調べが要ること

| 調べること | Windows が要るか |
|---|---|
| `backlog-canon-store` の SSP の測り（1 本 = 1 項目が保たれるか） | **要る**（同 spec の最初のタスク） |
| 上限いっぱいの目印を持つ置き場の確保量と、写しの時間 | テストは **要る**（`areka-ghost` は Windows だけで組み立てられる） |
| 目印を選んでから次の 1 本が出るまでの通し（要件 7.8） | **要る** |
| 仮定 11（目印が残る順番）についての pasta の考え | 要らない。取り決めの文だけでは決まらない |
| `crate-tangle-interface` の着地の後のファイルの場所 | 要らない |

### 確かめていないこと

- ビルドとテストは 1 件も動かしていない。1 章からの「できる」「合う」は、コードを読んだ結果である。
- `backlog-canon-store`・`timer-raise-directives`・`click-wait-tag` の設計の文は、実装で変わりうる。
- 目印の合計が「数 MB」になる見積もりは、`String` 1 つを 24 バイトとヒープの最小の区画（16〜32 バイト）で数えた机の上の計算である。

## 13. 設計での調べと決めたこと（2026-12-30）

> 今の形: kanade の送り手は `areka-interface` の `seat_ghost::seat_kanade` で引く。選ぶ関数 `select_backlog_item` だけがこれを使う。

### 13.1 進め方

- 種類は、今の仕組みへの追加（軽い調べ）である。新しい外部の依存は無いので、外の調べはしていない。
- 使ったスキル: `kiro-spec-design`（手順と規則）、`japanese-writing`（文の書き方）。
- 読み直したコード: `script_raise.rs`・`script_raise_sink.rs`・`change.rs` の `drop_reason`・`actor.rs` の殻・`msg.rs`・`compile.rs`・`parallel.rs`・`timed.rs`・`drive.rs`・`consumer_ledger.rs`・`scope_cue.rs`・`ghost_session_runtime.rs`・`ghost_session_handle.rs`・`dispatcher.rs` の `play`・`wait_queue.rs`。突き合わせた設計は `backlog-canon-store`・`timer-raise-directives`・`click-wait-tag`・`crate-tangle-interface`。

### 13.2 1〜12 章に足す事実

- 番号を振るのは `take_talk_id` だけで、待ちの列の台本も、始める時に番号を受ける。「最後に振った番号」より大きい番号は、必ず選ばれた後に始まった 1 本である。
- `compile` を本番で呼ぶのは `drive.rs` の 1 か所で、台本 1 本につき 1 回である。`check_script` は呼ばない。組み立てで出す警告は、1 つの印につき 1 行になる。
- `\x` は、今の読み手では `Raw` になり、再生を止めない。要件の「先頭」は `\x` を挙げているので、綴りで見分ける。
- `script_raise_sent` は `debug!` で、既定の絞り込み（`info`）では見えない。
- `crate-tangle-interface` が着地すると、kanade の送り手は `GhostSession` から `SeatGhost` へ移る。変わるのは選ぶ口 1 つだけである。

### 13.3 決めたこと（12 章の番号順）

| 12 章 | 決めたこと | 採らなかった形と理由 |
|---|---|---|
| 1 | K1。関数の戻り値は `ScriptRaise` にする | 目印の専用の型を kanade に足す形は、欄が `ScriptRaise` と同じなので作らない |
| 2 | `RaiseSource` に `Mark { dropped }` を足す | 捨てた数を別の欄で運ぶと、`\![raise]` の時に意味の無い欄が残る |
| 3 | 置き場が境の番号を 1 つ持つ。戻すのは `offer` | 受け口ができた時の世代で見分ける形は、開始を送ってから受け口ができるまでの間に取り違える |
| 4 | 1,024 バイトと 64 個。`String` と `Vec<String>` のまま持つ | 1 本の文字列につなぐ形は、測って 1 MiB を超えた時に採る |
| 5 | 組み立ての前の先読み `head_len` 1 つ | 走査の途中で決める形は、字の時刻を頭から変える `talk-fast-forward` が使えない |
| 6 | 甲。担当は `ScriptCompile` | — |
| 7 | 組み立てで `actor` を 0 にする | 包みの外で受ける形は、受け口が 2 つに分かれる |
| 8 | `append` の時に、書きかけの項目が置き場に無ければ戻す。サーフェスは残す | `clear` の時に戻す形では、選ばれて捨てられた時の分を別に書くことになる |
| 9 | `unmark(as_of: BacklogRevision)`。目印に、付いた時の変化の印を持たせる | 項目の見分けの値を境にする形は、着いた後に古い項目へ付いた目印まで外す |
| 10 | 変化の印の意味を広げる。`backlog-viewer` の要件の段で伝える | — |
| 11 | 知らせない（要件 4.5） | — |

### 13.4 まとめ・使い回し・削った物

- **まとめ**: 「外れた目印は戻さない」「空にした後に付け直す」「書きかけの目印は外さない」の 3 つは、目印をいつも 1 か所（書きかけか項目）に置く形 1 つで済む。別の旗は要らない。
- **使い回し**: 検査は `validate_notify`、判断と札と返事は `\![raise]` の道、目印を外す境は `BacklogRevision` をそのまま使う。
- **削った物**: 選んだ結果を UI へ返す口、ウィンドウモードの専用の口、受け取り手の表の値を並びにすること、目印の中身を読み手へ見せること、呼ばれずに落ちた選択の見張り。

### 13.5 設計の見直し

1 回目の見直しで、依存の向きの書き方（`areka-sakura` と `areka-kanade` は互いに依存しない）、`areka-kanade` のテストが動く所、先頭でない印の後に合図が残らない場合の説明を直した。2 回目で、要件の番号 54 個が全部対応の表に在ることと、部品とファイルの対応を確かめた。要件の食い違いは見つからなかった。
