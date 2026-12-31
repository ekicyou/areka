# ギャップ分析: dressup-change-events

> 2026-12-23 作成。対象は `main` の `e5017874f`。要件（`requirements.md`・未承認）と今のコードの差を調べ、進め方の案を並べる。決めは要件の討議と設計で行う。
> コードを読んだだけで、ビルド・テスト・SSP の測りは行っていない（Linux）。SSP に頼る値は、すべて要件の M1〜M10 のまま「未確認」である。
> パスの `kanade/`・`seriko/`・`runtime/`・`session/` は、それぞれ `crates/areka-kanade/src/`・`crates/areka-seriko/src/`・`crates/areka-runtime/src/`・`crates/areka-session/src/` を指す。

## 1. 要約

- **着せ替えの結果は seriko の中で消えている**。`on_bind` は、命令に書かれたパーツごとの結果を記録に出すだけで、排他で脱げたパーツも、結果を外へ返す道も無い。
- **台本の終わりに合わせる土台は在る**。トークの受け口は、終わりの知らせ（`TalkDone`）より前に落ち、そのとき `SerikoMsg::TalkEnded` が必ず 1 回、合図の後ろに並ぶ。ここでまとめれば、最後の `\![bind]` を取りこぼさない（要件 3.3）。
- **「何も流れていない」は kanade だけが知っている**（`Phase::Steady { talk: None }`）。待つ所は kanade に置くのが自然で、手本（待ちの列・出口の規則）も在る。
- **一覧の材料はほぼ揃っている**。サムネイルは構文解析の結果に在るが、seriko の名前表へ写す時に落ちる。
- **要件の直しが要る所**: 要件 8.6 の「期限切れでも残りを送る」は、今のコードの決まり（通信の失敗はゴーストを降ろす）と合わない。要件 4.4 は `composite-shell` の設計の型では書けない。要件 2.4・7.3 は、使い道に比べて仕組みが重い。
- 規模は **L**（1〜2 週間）、リスクは **Medium**。

## 2. 今のコード

### 2.1 着せ替え（seriko）

| 所 | 今 | この spec に効くこと |
|---|---|---|
| `seriko/actor_bind.rs` `on_bind`（123 行） | `bind` と `bind-noevent` を同じに当て、記録の `name` だけを変える。全部のパーツを当てた後に絵を 1 回出す | 結果を外へ返さない。命令の前後を比べる場所はここ |
| `seriko/bind.rs` `apply_bind_directive` → `apply_named_bind` | 結果は `Applied`（`Changed`／`StateOnly`／`Unchanged`）・`NoNamespace`・`NotFound`・`MustSelectKept` | 排他で脱げたパーツは結果に出ない。`Changed` と `StateOnly` の差は「画面に出ているか」だけなので、要件 2.5 は `worn_binds` の前後の比べで満たせる |
| `seriko/state.rs`（919 行）`worn_binds`・`current_binds` | 着ている組と、当たり判定の分を足した見た目の組が分かれている | 要件 6.4 は `worn_binds` を使うだけで満たせる |
| `seriko/state_hover.rs` `WornBinds` | 着ている組の写しを、ほかのスレッドが読める置き場に出している（`SerikoSink::worn_binds`） | 「seriko が書き、ほかが読む」置き場の手本 |
| `seriko/looper_bind.rs` `before_dressing`・`note_dressed` | 1 つの命令の途中で外れてまた入った番号は、付け外しが無かったものとして扱う | 命令の前後だけを比べる要件 2.3 と同じ考え方。これはアニメのコマの控えなので、知らせの材料には使えない |
| `seriko/actor.rs`（791 行）`SerikoMsg::Replace` | シェルの差し替えで `rebase_shell` を呼び、着せ替えを新しい既定に戻す | 要件 5.5・6.3 の時点 |

`BindResolver` は、書かれた順の表（`written`）と `mustselect`・`multiple` の集合を別々に持つ。同じ名前の定義が 2 つ以上あると、番号は後の定義が勝ち、`written` には両方の行が残る。

### 2.2 台本の終わりの順

1. 合図は、トークごとの `SerikoSink` の複製から seriko の受信箱へ、届いた順に入る。
2. トークが終わる・中断されると、`areka-sakura/src/drive.rs` の `settle_after_tick`・`on_close` が、受け口を落としてから `TalkDone` を送る。落ちた複製は `TalkEnded` を 1 回送る（`seriko/actor_sink.rs` の `Drop`）。
3. 台本の置き換えでは、dispatcher が前のトークを閉じて終わりを待ってから、次を起こす。前の `TalkEnded` が、次のトークの合図より先に並ぶ。

`TalkDone` と seriko の結果は別のスレッドを通るので、**kanade に着く順は決まらない**。`TalkDone` が先に着いても動く作りにする必要がある。命令ごとに結果を送ると、最後の命令の分だけが遅れて着き、知らせの組が 2 つに割れることがある（要件 3.3 に反する）。`TalkEnded` でまとめて 1 件にすれば割れない。

### 2.3 UI の側から kanade へ渡す道

> 今の形: `SessionHooks` と `hooks.rs` は無い。席の値は `areka-interface` の `seat_ghost`（`seat_kanade` ほか）と `swap_board`（`withholds_events`）から読み、席の値の書き換えは `areka-runtime` の `frame/switch.rs`、記憶の投函は `last_skin.rs`。

- `areka-seriko` と `areka-kanade` は互いに依存しない。両方を知るのは `areka-runtime` から後ろのクレートである。
- 手本は 2 つ在る。
  - UI のフレームから席の kanade へ送る: `runtime/frame/move_complete.rs` の `send_move_finished`。`SessionHooks` の `events_withheld`（隠れた席）と `kanade`（席の今の送り手）を使う。
  - トークのスレッドから直に送る: `areka-ghost/src/script_raise_sink.rs`。台本の中身は分かるが、着せ替えの結果は知らない。
- SHIORI だけの読み直しでは、窓と seriko が残り、kanade だけが入れ替わる（`session/ghost_session_runtime.rs` の `rebuild_runtime_in_place`）。seriko が kanade の送り手を直に握ると、ここで差し替えが要る。

### 2.4 kanade の送り方

| 仕組み | 今の決まり | この spec に効くこと |
|---|---|---|
| `KanadeMsg::RaiseEvent` → `change::on_raise_event` | 定常で、終了・切り替えの控えが無いときだけ送る。だめなら捨てて `warn!`。待たない | 「台本の終わりまで待つ」には使えない。シェルの切り替えの後の知らせには使える |
| 起動 | `Boot` の 1 通の処理の中で、起動の往復が全部済む | 起動の後に積んだ `RaiseEvent` は、定常になってから処理される。起動の台詞より前に送るには、起動の並びの中へ入れるしかない |
| 一括（`actor.rs` の `execute_batch`） | 行動を先頭から全部実行し、最後の往復の返事だけを状態機械へ戻す | ［NOTIFY…, GET］を 1 つの一括にできる。途中の返事は記録に残るだけになる |
| 出口の規則（`schedule/post_settle.rs`） | 一括に往復が無く、トークが無く、控えも切れ目の見張りも無いときに、待ちの列の先頭を始める | 「何も流れていないときに送る」の条件がそのまま手本になる |
| 段の控え（`State::anchor`・`mouse_click`） | 前の返事を受けてから次の GET を送る | `OnDressupChanged` の返事の後に `OnNotifyDressupInfo` を送る手本 |
| 台本の返事 | `value_replaces_active_talk` が偽を返す 5 語のほかは、再生中の台詞を置き換える | Q4 の仮の決めは、何も足さずに成り立つ |
| NOTIFY の返事 | 型の上で台本を運べない | 要件 8.4 は満たされている |
| 失敗 | SHIORI のエラー応答（400・500 など）は「返事なし」に直して続ける。**期限切れ・通信の断は `Unloading{Fault}` へ進み、ゴーストを降ろす**（選択肢・アンカー・クリックの応答待ちだけが例外） | 要件 8.6 とぶつかる（6 章の 1） |
| Reference の掃除（`clean_references`） | 取り除くのは CR・LF・NUL だけ | バイト値 1 はそのまま届く。`OnTranslate` の Reference3 が先に使っている。ただし Reference3 は元のイベントの Reference をバイト値 1 でつなぐので、`OnNotifyDressupInfo` の返事を翻訳へ回すと、項目の区切りと欄の区切りが見分けられなくなる |

`schedule/events.rs` は 1,000 行ちょうど、`actor.rs` は 988 行、`schedule/steady.rs` は 935 行である。

### 2.5 起動・読み直し・シェルの切り替え

| 場面 | 今の順 | 一覧をいつ作れるか |
|---|---|---|
| ふつうの起動・切り替え・呼び出し・更新 | 窓の側（seriko を含む）を組む → 実行系を起こす（`OnInitialize` → `username` → 既定位置の語 → `OnBoot` など → `basewareversion`） | 実行系より先に seriko と定義が在る。既定の着せ替えで作れる |
| SHIORI だけの読み直し | 窓と seriko は残る。起動の台詞のイベントは送らない | 今の着せ替えで作れる |
| ゴーストの読み直し | 実行系が起きて成功した後に控えを渡し（`hand_over`）、窓への装着の相で戻す（`shell_carry::replay`） | **起動の並びの時点では、まだ戻っていない** |
| シェルの切り替え・読み直し | 台詞の切れ目を待つ → seriko へ差し替えを頼む → 窓の置き換えがそろう → `finish_shell` → 切り替えだけ `OnShellChanged` | `finish_shell` の時点で seriko は新しい定義になっている。読み直しは `OnShellChanged` の手前で戻る（`runtime/frame/switch.rs` の `reload_skin_applied` の行） |
| 窓の結線に失敗した起動 | `LogSink` だけで実行系を起こす（`session/ghost_session.rs` の `boot_ghost`） | シェルの定義が無いので作れない |

### 2.6 一覧の材料

- `areka-parsers` の `BindGroupName` が、番号・カテゴリ・パーツ・サムネイル・行の番号を持つ。カテゴリ名かパーツ名の無い行は、読むときに `warn!` を残して落ちる（要件 4.6 の前半は済んでいる）。
- `ScopeNames::read` は**サムネイルを写さない**。シェルのフォルダも seriko には渡っていない。
- `bindoption*.group` の値は `+` 区切りで、`mustselect`・`multiple` のほかの語は捨てる。書かれた順も残らない。要件 4.4 は順を決め打ちしているので困らない。
- `addid` は読んでいない（要件どおり範囲の外）。
- 検体（`vendors/sample_ghost/`）で名前つきの着せ替えを持つのは `emo2`（33 個）と `emily4`（1 個）で、`addid` は 0、サムネイルの欄まで書いた行も 0 だった。サムネイルのテストには作り物の `descript.txt` が要る。

## 3. 要件と今の資産の対応

印: 済＝今のままで満たす／欠＝作る／制＝今の作りの制約／未＝調べが要る。

| 要件 | 印 | 使える物・足りない物 |
|---|---|---|
| 1.1〜1.3, 1.6 | 欠 | 組み立てとイベントの名前。3 つの形は `apply_bind_directive` に集まるので、比べる所は 1 か所で済む |
| 1.4 | 済に近い | seriko はトークの出どころを知らないので、区別しないほうが安い（Q8） |
| 1.5, 8.8 | 欠 | 数を見て省くだけ |
| 2.1, 2.2, 2.5, 2.7 | 欠 | 命令の前後の `worn_binds` の差を、名前へ直す |
| 2.3, 2.6 | 欠 | 項目ごとに「最初に変わる前の値」を控える表 |
| 2.4 | 欠 | 上の表に、変わった順の番号を足す（6 章の 4） |
| 3.1, 3.2, 3.5 | 欠 | kanade に待つ場所。条件は `post_settle` の `start_queued` と同じ |
| 3.3 | 制 | `TalkEnded` でまとめる（2.2） |
| 3.4 | 欠 | 段の控えか、出口の規則 |
| 3.6 | 欠・制 | 終了・切り替えは kanade が知っている。シェルの切り替えは、切れ目の見張り（`State::talk_gap`）でしか分からない（6 章の 6） |
| 4.1〜4.3, 4.6, 4.7 | 欠 | `written` の順と名前表。同じ名前の行をまとめる |
| 4.4 | 制 | `composite-shell` の `DressItem` では表せない（6 章の 2） |
| 4.5 | 欠・未 | サムネイルとシェルのフォルダを一覧まで運ぶ。道の形は M7 |
| 4.8 | 制 | 待っている間も `bind-noevent` で変わる。送る時の値を引ける形が要る（11 章の D3） |
| 4.9 | 制 | `composite-shell` の `dress_list` を使う |
| 5.1, 5.2 | 欠 | 知らせの組の後半 |
| 5.3, 5.8 | 欠 | 起動の並びへ 1 件足す（4.3） |
| 5.4 | 欠・制 | SHIORI だけの読み直しとゴーストの読み直しで、送る所が違う |
| 5.5〜5.7 | 欠 | `finish_shell` の `OnShellChanged` の前。切り替えの失敗は 6 章の 7 |
| 6.1〜6.3, 6.5 | 欠（小） | `shell_carry.rs` 416 行目の `BIND_COMMAND` を `BIND_NOEVENT_COMMAND` に替える。当て方は同じなので姿は変わらない |
| 6.4 | 済 | `worn_binds` は当たり判定の分を含まない |
| 7.1, 7.2 | 欠 | 結果に「誰が変えたか」の欄を持たせる |
| 7.3 | 欠 | 呼び手が無い（6 章の 5） |
| 7.4 | 済 | メニューに触らない |
| 8.1〜8.4, 8.9, 8.10 | 済 | ふだんの道を通せば満たす |
| 8.5 | 済 | 何も足さない（Q7） |
| 8.6 | 制 | 6 章の 1 |
| 8.7 | 済に近い | `drop_reason` と同じ形の `warn!` |
| 9 | 未 | Windows の PC で測る |
| 10.1〜10.4 | 欠 | 8 章 |
| 10.5, 10.6 | 欠 | 台帳の 4 行と §8。`doc/ukadoc-coverage/` の件数の文と生成物も直す |

## 4. 進め方の案

### 4.1 全体

**案 A: 今の口だけで組む**。seriko の結果を UI が受け、`RaiseEvent` を必要な数だけ積む。

- ✅ kanade にほとんど触らない。受信箱は届いた順なので、送る順も返事を待つことも守れる。
- ❌ UI は「何も流れていない」を知らない。`AwaitTalkGap` は見張りを 1 つしか持てず、次の依頼が前を消すので、シェルの切り替え・読み直し・ゴーストの呼び出しとぶつかる。
- ❌ 台本の途中で送ると、返事が流れている台詞を消す。要件 3 を満たせない。
- 規模 M・リスク High。

**案 B: 全部を新しい部品にする**。起動・切り替え・読み直しも含めて、着せ替え専用の通知を kanade に作る。

- ✅ 決まりが 1 か所に集まる。
- ❌ 起動とシェルの切り替えに、今の口（起動の一括・`RaiseEvent`）と同じ働きを二重に作る。
- 規模 L・リスク Medium。

**案 C: 混ぜる（推奨）**。台本による変化だけに新しい入力と待つ場所を作り、起動は起動の一括へ 1 件、シェルの切り替えは `RaiseEvent` で送る。

- ✅ 新しい判断は「まとめる・待つ・送る列を作る」だけで、kanade の純粋な関数として確かめられる。
- ✅ 上限に近いファイルは、呼び出しの行を足すだけで済む。
- ❌ 送る所が 3 つに分かれる。一覧の綴りは 1 つの関数に集めて、ずれを防ぐ。
- 規模 L・リスク Medium。

### 4.2 案 C の中の分かれ道

**比べる所とまとめる所**

| 案 | 中身 | 得失 |
|---|---|---|
| 甲（推奨） | seriko は命令の前後の差を控え、`TalkEnded` で 1 件にして渡す。kanade が項目ごとの表に重ね、送る時に差を取る | まとめ方が kanade の純粋な関数になる。`bind-noevent` の分も渡す必要がある |
| 乙 | seriko が全部を控え、kanade が「今だ」と頼んだら返す | 返るまでの間に次の台本が始まると、控えを戻す手順が要る |
| 丙 | 命令ごとに kanade へ渡す | 最後の命令の分が別の組に割れることがある（2.2） |

要件 2.3 と 2.6 は、「`bind` が最初に触れたときの値を控え、`bind-noevent` が触れたらその項目の控えを消す」だけで満たせる。

**seriko から kanade への道**

| 案 | 得失 |
|---|---|
| UI のフレームを通す（推奨） | 席の今の kanade を引くので、SHIORI だけの読み直しで差し替えが要らない。隠れた席の門も通せる。1 フレーム遅れるので、毎秒の `OnSecondChange` が先に台詞を始めることがまれにある。そのときはその台詞の終わりまで待つ（要件 3.2 のとおり） |
| 送り手を差し替えられる置き場で直に渡す | 遅れがほぼ無い。置き場と、読み直しのたびの差し替えが要る |

**kanade の送り方**

1. 新しいファイル（例 `schedule/dressup.rs`）に、控えと出口の規則を置く。呼ぶのは `step_with` の `post_settle` の後の 1 行とする。
2. トークが無く、終了・切り替えの控えも切れ目の見張りも無ければ、［NOTIFY…, 最後の GET］を 1 つの一括で返す。
3. その返事の処理（台詞の開始と翻訳の往復を含む）が済み、一括に往復が無い時に、`OnNotifyDressupInfo` を 1 件足す。

待ちの列の台本が残っていれば、列が先に始まる。要件 3.2 の「続けて流れる台本があればその終わりまで待つ」と合う。

### 4.3 起動の一覧

| 案 | 中身 | 得失 |
|---|---|---|
| 一括に足す（推奨） | `on_prefetch_reply` が返す一括の、既定位置の語（`BootDefaultPositions`）と起動の根の間に NOTIFY を 1 件置く | 相が増えない。NOTIFY の失敗は状態機械へ戻らないが、線が切れていれば直後の根が失敗し、同じ終わり方になる。期限切れなら、降りるまでの待ちが最長で 1 回分（既定 60 秒）延びる |
| 相を足す | `shiori-capability-notify` の `BootCapability` と同じ形 | 失敗がすぐ分かる。相を並べるテストを全部直す。`awaits_reply` の足し忘れはコンパイルで見つからない |

一覧は `KanadeConfig` に欄を足して渡す（既定は「無し」＝送らない）。既定を「無し」にすれば、kanade の今のテストの期待は変わらない。窓の側から組むテスト（`areka/src/runtime_tests/`・`session/` の切り替えのテスト）は、起動の並びに 1 件増える。

ゴーストの読み直しだけは、この場所では戻す前の値になる。戻した後に、seriko の受信箱へ「今の一覧を知らせる」依頼を積み、UI から NOTIFY で送る形が要る。

## 5. 決める所（Q1〜Q8）の実現のしやすさ

| 番号 | 仮の決めの費用 | 別の案と費用 | コードから言えること |
|---|---|---|---|
| Q1 前後だけを比べる | 小。項目ごとの表 1 つ | 途中の付け外しも数える: 列に足すだけでさらに小さい | 途中も数えると、毎回全部を脱がせるゴーストでは、台本のたびに何十回も NOTIFY が飛び、100 個の上限にも近づく。`note_dressed` の「途中で外れてまた入ったら無かったこと」とも揃う。**仮の決めを推す** |
| Q2 変わらなければ `OnNotifyDressupInfo` も送らない | 0 | 送る: 「`bind` が在った」の印を 1 つ運ぶだけ | 費用に差は無い。送ると、ぱすたのようなゴーストでは台詞のたびに一覧の GET が 1 回増え、返事を書いた辞書は台詞のたびに喋る。正典の `\![bind]` の文だけを読めば送るとも読めるので、M1 で確かめる。**仮の決めを推す**（外れても直しは小さい） |
| Q3 次の台本も終わるまで待つ | 小。出口の規則の条件そのもの | すぐ送る: 置き換えの時点で送る枝を足す。返事が始まったばかりの台詞を消す | 待つほうが今の作りに合う。外からの台本が続く間は、いつまでも届かない。待つ上限は無い。**仮の決めを推す** |
| Q4 後の台本が置き換える | 0 | ⑴ 再生中なら `OnNotifyDressupInfo` の台本を捨てる: 述語に 1 語。⑵ 待ちの列へ入れて順に流す: `OnRaiseOtherFailure` と同じ形で小 | 仮の決めでは、両方に返事を書いたゴーストの `OnDressupChanged` の台詞は、始まってすぐ消えるので事実上見えない。⑵ なら両方見えるが、SSP と違う恐れがある。**M5 を測るまでは仮の決め**でよい |
| Q5 起動の台詞の前 | 小（4.3） | 後: 起動の後に `RaiseEvent` を積むだけでさらに小さい | 後だと、`OnBoot` の返事を組む時に着せ替えを知らない。起動の台詞の再生中に届くが、NOTIFY なので台詞は消えない。**仮の決めを推す** |
| Q6 シェルの切り替え・読み直しの後も送る | 小。`finish_shell` に 1 か所 | 送らない: 0。SHIORI が消えた名前を持ち続ける | 読み直しは SSP の測りと同じである（SSP は `OnNotifySelfInfo`・`OnNotifyShellInfo` も送るが、areka は送らない）。**仮の決めを推す** |
| Q7 繰り返しを止めない | 0 | 止める: 返事のトークから始まった変化かを運び、回数を数える。中くらい | 止めない形では、着せ替えだけを反対にする短い台本が、再生の刻みの速さで回り続け、そのたびに GET が 2 回飛ぶ。間に何も挟まらない。せめて「続いていること」の記録を残すかは議題になる |
| Q8 外から来た台本でも送る・`script` | 0 | 区別する: seriko がトークの出どころを受け取る口が要る。小〜中 | Reference4 とは別に、要求の `SecurityLevel` をどうするかが決まっていない（6 章の 8） |

## 6. 要件の矛盾・コードとの食い違い・重い要件

1. **8.6 は今の失敗の決まりとぶつかる**。エラー応答（400・500）なら「返事なし」になって続くので、残りは送られる。期限切れは、定常では必ずゴーストを降ろす。
   - 直す案 a（推奨）: 「エラーの応答を返したら、記録に残して残りを送る。期限切れと通信の失敗は、ほかのイベントと同じに扱う」と書く。追加の仕組みは要らない。
   - 案 b: 選択肢と同じ免除を足す。応答しない SHIORI へ残りを送ると、1 件ごとに最長 60 秒待つので、99 件では kanade が長く止まる。
   - 案 a でも、途中の NOTIFY が期限切れになると、一括の残りは順に実行される。設計で、一括を途中で止めるか、NOTIFY を 1 件ずつ送るかを選ぶ。
2. **4.4 は `composite-shell` の型で書けない**。`DressItem` の `policy` は 3 値で、両方書かれたカテゴリは `Multiple` になり、`mustselect` が消える。しかも**サムネイルの欄が無い**（4.5）。4.9 が従うと書いた相手の型に足りないので、欄を足すことを両方の spec で約束する。
3. **4.5 の「シェルのフォルダ」は合成シェルで一意でない**。相手から借りた着せ替えのサムネイルは、相手のフォルダに在る。「その着せ替えを定義したシェルのフォルダ」と書けば両方に当てはまる。
4. **2.4 の並べ方は重い**。「最後に変わった順」には、項目ごとに順の番号を持つ必要がある。根拠は areka の案だけで、M2 を測れば変わりうる。
   - 簡単な案: 脱いだ項目を先、着た項目を後にし、それぞれを一覧の順（要件 4.3）に並べる。Introduction の例はこの順でも同じになる。最後の 1 件だけが GET なので、着た項目が在れば必ずそれが GET になり、返事も書きやすい。
5. **7.3 は使い手が居ない**。メニューはまだ無いのに、台本の終わりを待たずに送る枝と、待っている分と混ぜない決まりが要る。しかも、待っている項目を利用者が変えた場合（台本の後にその項目をもう 1 度知らせるのか）が書かれていない。
   - 簡単な案: この spec は 7.1・7.2（誰が変えたかの欄と `user` の値）だけにし、7.3 は `popup-menu-shell-look` へ申し送る。M9 もそちらで測る。残すなら、「利用者が変えた項目は、`bind-noevent` と同じに、待っている控えから外す」と書き足す。
6. **3.6 のシェルの切り替えは、始まりの時点が決まっていない**。切り替えは、`OnShellChanging` を送り、その台詞の切れ目を待ってから進む。台本が終わった瞬間に、知らせの組と切り替えの両方が動ける。「切り替えの要求が出たら捨てる」のか「シェルが替わる時に残っていれば捨てる」のかを書く。後者なら、切れ目の見張りの間は送らずに待ち、新しい一覧を送る時に捨てる形で作れる。切り替えが中止・失敗したときは、待っていた分を送ることになる。
7. **5.7 の「元のシェルのまま」は、失敗の段によって成り立たない**。seriko へ差し替えを頼む前の失敗なら元のままである。頼んだ後に窓の置き換えが失敗すると、seriko は新しい定義、画面は途中の状態で残る（`step_committed` の `stage = "attach"`）。このとき一覧を送らないと、SHIORI は古い一覧を持つ。まれなので「送らない」でもよいが、書き分けるかを決める。
8. **外から来た台本の要求の出どころが書かれていない**。`\![raise]` は、外から来た台本なら `SecurityLevel: external` で送る。`EventId::Static` で組む `OnDressupChanged` は、いつも `local` になる。外の台本が、着せ替えを通して `local` のイベントを起こせることになる。1.4 は Reference4 しか書いていないので、合わせて決める。
9. **一覧を作れない起動が書かれていない**。窓の結線に失敗した起動では、シェルの定義が無い。4.7 の「1 つも無いとき」と見分けられるように、「シェルを読めていなければ送らない」と書くのがよい。
10. **5.3 と 5.4 の境**: 「ネットワーク更新の後の起動」は 5.3、読み直しは 5.4 で、コードの分け方（`BootOrigin::Updated`・`Reloaded`）と合う。更新の後は着せ替えを持ち越さないので、5.3 の値は既定になる。矛盾は無い。
11. **2.7 と合成シェル**: 一覧に載る範囲は、出ているサーフェスで変わる（`composite-shell` の 9.4）。変わった時と送る時で範囲が違うときに、どちらで絞るかが決まっていない。送る時の一覧で絞れば、`OnDressupChanged` と `OnNotifyDressupInfo` の中身が揃う。

ほかに、要件 2.2 の「書き方が壊れている」・5.6・8.3・8.4 は、作りの上で自然に満たされる。テストは要るが、専用の仕組みは要らない。

## 7. 同じウェーブの設計との突き合わせ

どれも設計とタスクが `main` に入っている。

| spec | 重なる所 | 合わせること |
|---|---|---|
| `composite-shell` | `seriko/bind_list.rs` の `dress_list`・`DressItem`、`bind.rs`・`actor_bind.rs`・`shell_carry.rs` | 一覧の値は `dress_list` を使う。先に実装する側が `bind_list.rs` を作る。**足りない欄**（サムネイルと、`mustselect`・`multiple` を別々に見る値）を足す。並びは「今の借り口の表の書かれた順、続けて自前の残り」で、ふつうのシェルでは要件 4.3 と同じ。着せ替えの番号は借り口ごとに違うので、**差は番号でなく名前で比べる**。読み直しは、ふつうのシェルが今の合図の道、合成シェルが `send_dress_restore` を通る。どちらも知らせない側に入れる。`ScopeDress`・`Lenders` の形が変われば、この spec を見直すと向こうが書いている |
| `shiori-capability-notify` | `schedule/boot.rs`・`types.rs`・`mod.rs`・`events.rs` | `capability` は `OnInitialize` の直後、この spec の一覧は `username` と既定位置の語の後なので、順はぶつからない。起動の並びを書くテストを両方が直す。後から実装する側が件数を数え直す。`baseware_version` が `events_baseware.rs` へ移り、`events.rs` は 10 行ほど減る |
| `key-press-event` | 許す名前の表 | 表は `schedule/events_allowed.rs` へ丸ごと移り、**後の spec はその末尾に行を足す**と決まっている。2 語をそこへ足す。説明の URL は `// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnDressupChanged:1` の形（台帳の検査が拾う形）にする。向こうの実装が後なら、この spec が同じ形で移す。`events_tests.rs` の等値の一覧にも 2 語を足す |
| `ondestroy-on-exit` | `schedule/mod.rs`・`close.rs`・`change.rs`・`actor.rs` | 降ろす入口が `schedule/unloading.rs` の `enter` に集まる。待っている分を捨てて記録する所（3.6）は、そこではなく「生きている相から出た時」に置けば、別れの台詞の前でも働き、向こうの行とぶつからない。`actor.rs` は 990 行になるので、この spec は足す行を最小にする |
| `sakura-time-critical` | `schedule/mod.rs`・`steady.rs`・`types.rs` | 出口の規則に 1 行足す所が近い（`choice_carry::settle` の次）。`steady.rs` は 941 行になる。この spec は `steady.rs` に足さない |
| `currentghost-property-others` | `bind.menu` の読み書き、seriko の写しの置き場 | 着せ替えの状態は持たない。`*.menu` で隠したカテゴリも一覧に載せるかは、正典に書かれていない。要件は「全部」なので載る |
| `seriko-missing-surface-default` | `seriko/actor.rs` の面の腕 | 着せ替えの腕には触らない。`actor.rs` に足す行だけ気を付ける |
| `shell-surfaces-split-files` | `surfaces*.txt` の読み | `descript.txt` の着せ替えの読みには触らない。重なりは無い |

まだ設計の無い spec では、`actor-enter`（入れ替えで知らせない）が `bind-noevent` と同じ側に入る。`popup-menu-shell-look` は「誰が変えたか」の欄に `user` を入れて使う。`minute-hour-events`・`os-state-events`・`surface-restore-event` は、同じ許す名前の表に行を足す。

## 8. テストの足場

| 確かめること | 使える物 |
|---|---|
| 命令の前後の差・排他で脱げたパーツ・3 つの形・隠れたスコープ・壊れた命令 | `seriko/bind_named_tests.rs`・`bind_forms_tests.rs`・`actor_bind_noevent_tests.rs` の形。`handle_message` に合図を直に渡す |
| `TalkEnded` でまとまること | `actor_inbox_capacity_tests.rs` が、合図の後に `TalkEnded` が 1 回並ぶことを確かめている |
| まとめ方・待ち・捨て・99 と 100・GET と NOTIFY の並び | kanade の `step` を直に呼ぶ形（`post_settle_idle_tests.rs`・`raise_event_tests.rs`）。画面も時計も要らない |
| `TalkDone` が先に着く順と後に着く順 | 同じく `step` に 2 つの順で渡す |
| 読み直しで知らせないこと・姿が同じこと | `runtime/shell_carry_tests.rs`・`areka/src/runtime_tests/frame_attach_carry_tests.rs`。合図の名前を直に確かめるテストは無いので、足す |
| 起動・切り替えの並び | `boot_sequence_tests.rs`・`boot_reload_tests.rs`・`session/ghost_switch_test_support.rs` |
| 端から端まで | `runtime/spine.rs`（時計なし・偽の SHIORI）と `areka/src/runtime_tests/` |

## 9. ファイルと規模

| 仕事 | 主なファイル（今の行数） | 規模 |
|---|---|---|
| 結果の控えと `TalkEnded` でのまとめ | 新 `seriko/dress_report.rs`、`actor_bind.rs`（123）、`actor.rs`（791）、`output.rs`（222） | S〜M |
| 一覧の値と綴り | 新 `seriko/bind_list.rs`、`bind.rs`（594）、新 `schedule/events_dressup.rs` | S |
| UI を通す道 | `runtime/adapter.rs`（596）か新しい線、`frame/wiring.rs`（451）、`lib.rs`（787） | S〜M |
| 待つ・送る | 新 `schedule/dressup.rs`、`types.rs`（481）、`mod.rs`（823）、`msg.rs`（740）、`actor.rs`（988・入力の写しの数行） | M |
| 起動・読み直し・シェルの切り替え | `boot.rs`（364）、`runtime/frame/switch.rs`（937）、`shell_carry.rs`（441）、`attach.rs`（577）、`areka-ghost/src/runtime.rs`（891） | M |
| 測り・台帳・文書 | — | S〜M |

- **規模 L**: 1 つずつは今の形の延長だが、seriko・UI・kanade・起動の 4 か所をまたぎ、起動の並びのテストも直す。
- **リスク Medium**: スレッドをまたぐ順（2.2）と、SSP で変わりうる値が多いことが理由である。順の問題は `TalkEnded` で避けられ、値の問題は送る前に測ることで避けられる。
- `switch.rs`（937）・`attach.rs` に足すのは呼び出しの行だけにし、中身は新しいファイルに置く。
- 新しい外部クレートは要らない。`areka-seriko` と `areka-kanade` の間に依存を足さず、`areka-runtime` で型を写す。

## 10. 調べ残し

- **R1（Windows・実装の前）**: M1〜M10。骨組みに効くのは M3（まとめて届くか）と M4（時機）で、外れれば 4.2 の「まとめる所」と「待つ所」を見直す。ほかは値か条件の直しで済む。
- **R2（Windows）**: 着せ替えの数が多いシェルで、一覧の 1 回の NOTIFY・GET にかかる時間。`emo2` は 33 個だが、数百個のシェルも在りうる。
- **R3（設計）**: `composite-shell` と、`DressItem` に足す欄の持ち主。

## 11. 次の段への引き継ぎ

> 今の形: `events_withheld` は `areka-interface/src/swap_board.rs` の `withholds_events`。

**要件の討議で決めること**

1. 8.6 の期限切れの扱い（6 章の 1）
2. 7.3 をこの spec に残すか（6 章の 5）
3. 2.4 の並べ方を簡単にするか（6 章の 4）
4. 3.6 のシェルの切り替えの「始まり」（6 章の 6）
5. 4.4・4.5 と `composite-shell` の型の食い違い、合成シェルのサムネイルのフォルダ、範囲の絞り方（6 章の 2・3・11）
6. 外から来た台本の `SecurityLevel`（Q8・6 章の 8）
7. シェルを読めていない起動では送らない（6 章の 9）
8. Q4: 後の台本が置き換える形では、`OnDressupChanged` の台詞が見えなくなること
9. Q7: 止めないなら、続いていることを記録に残すか
10. Q1・Q2・Q3・Q5・Q6: 仮の決めのままでよいかの確認
11. 5.7 の、差し替えを頼んだ後の失敗（6 章の 7）

**設計で決めること**

- D1: seriko から kanade への道（UI のフレームか、差し替えられる送り手か）
- D2: 起動の一覧を一括に足すか、相を足すか
- D3: 要件 4.8 の「送る時点の値」の引き方（結果と一緒に運ぶか、置き場を読むか）。`step` を純粋に保つ形にする
- D4: ［NOTIFY…, GET］を 1 つの一括にするか 1 件ずつにするか（途中の期限切れの止め方）
- D5: ゴーストの読み直しで、戻した後の一覧を知らせる合図の作り
- D6: 許す名前の表を、`key-press-event` より先に実装する場合の移し方
- D7: 隠れた席（交代モード）の `events_withheld` を通すか
- D8: `OnNotifyDressupInfo` の返事を翻訳へ回すときの Reference3（区切りが重なる）を、そのまま送るか。SSP がどう送るかは未確認
- D9: 型の名前とファイルの分け方、記録の `event` の名前

**要件の討議の結果（2026-12-23）**: 11 件とも決まった。決めは `requirements.md` の「決めたこと」の表に在る。この文書の 5 章・6 章・11 章の番号は討議の前の要件を指す。

## 12. 設計の段の調べと決め（2026-12-23）

### 12.1 要約

- **種類**: 今ある仕組みの広げ（Extension）。`design-discovery-light.md` の手順で、つなぐ所と似た作りだけを調べた。外の部品は足さないので、ウェブの調べは行っていない。
- **使ったスキル**: `kiro-spec-design`（手順と 5 つの決まり）、`japanese-writing`（文の書き方）。
- **分かったこと**
  - 4 章で推した「甲（`TalkEnded` ごとに UI を通して渡す）」は、組が 2 つに割れる場面を残す。設計は「切れ目で kanade が引き取る」形に替えた。
  - 切れ目の見張り（`State::talk_gap`）は結果が出るとすぐ消えるので、シェルの切り替えを待つ間の印には使えない。
  - 一括の途中の失敗は状態機械へ戻らない。組は 1 件ずつ、起動の一覧は「失敗したら一括を打ち切る」で扱う。

### 12.2 調べたこと

> 今の形: 起動の結線は `areka_runtime::prepare_runtime` → `areka_session` の `runtime_boot::boot_runtime`（`ghost_session::boot_wired` が直に呼ぶ）→ `PreparedRuntime::finish`。`wire_runtime` と型 `BootRuntimeFn` は無い。

> 今の形: `withholds_events` は `areka-interface/src/swap_board.rs`。

**受信箱の順**

- 見た所: `areka-actor/src/retained.rs`（`push`・`pop`・`next_seq`）、`areka-sakura/src/drive.rs` の `settle_after_tick`・`on_close`、`seriko/actor_sink.rs`、`areka-ghost/src/dispatcher.rs`・`dispatcher_hold.rs`。
- 分かったこと: トークの列と定常の列は分かれていても、受ける順は送った順である。受け口を落とした後に `TalkDone` を送るので、`TalkDone` を受けた後に積む依頼は、そのトークの合図より必ず後ろに並ぶ。
- 効くこと: 「引き取りの依頼」だけで、最後の `\![bind]` まで入る（要件 3.3）。数や番号の突き合わせは要らない。

**kanade を seriko の返事まで止めてよいか**

- 見た所: `runtime/adapter.rs` の `PresentBridge`（送るだけで待たない）、`runtime/lib.rs` の `wire_runtime`（seriko を先に起こす）、`session/seat_reaper.rs`（kanade を止めてから seriko を join）、`session/ghost_session_runtime.rs` の `rebuild_runtime_in_place`（受け口の束と seriko は残る）。
- 分かったこと: seriko はほかのスレッドを待たない。kanade の設定が持つ `SerikoSink` は kanade のスレッドと共に落ちるので、seriko の停止を妨げない。
- 効くこと: 翻訳（`Action::Translate`）と同じ「殻が同期に呼び、結果を入力で戻す」形を使える。

**シェルの切り替えの段取り**

- 見た所: `runtime/frame/switch.rs` の `step_waiting`・`await_gap_again`・`run_switch_phase`、`session/shell_balloon_switch.rs` の `accept_skin_with`・`discard_for_exit`、`kanade/schedule/talk_gap.rs` の `take_outcome`。
- 分かったこと: 台詞の切れ目が資産より先に来ると、資産ができるまで見張りの無い時間が続く。相の終わりは `run_switch_phase` の 1 か所を通り、終了のときだけ `discard_for_exit` を通る。
- 効くこと: 始まり 1 か所・終わり 2 か所の合図で、要件 3.7 を満たせる。

**隠れた席**

- 見た所: `session/ghost_swap/mod.rs` の `withholds_events`、`areka-ghost/src/dispatcher_hold.rs`。
- 分かったこと: 門が台本を持っている間も、kanade の相には台本が居る。捨てるときは中断の完了が kanade へ届く。
- 効くこと: 引き取る条件だけで足り、`events_withheld` を通さなくてよい（D7）。

### 12.3 案の比べ

| 案 | 良い所 | 困る所 |
|---|---|---|
| 甲: 台本ごとに UI を通して渡す | まとめ方が kanade の純粋な関数になる | `TalkDone` が先に着くと、届いていない分が在るかを知らない。2 本続いた後に 1 本目の分だけで送ってしまう。`bind-noevent` の結果が遅れて一覧に入る。kanade に重ねる表が要る |
| 甲＋数の突き合わせ | 割れない | 合図を 1 つも送らないトークは `TalkEnded` を送らないので、数が合わない。直すには再生の側に手が入る |
| 乙: UI を通して引き取る | 割れない | 返る前に次の台本が始まりうる。受けた分を戻す手順が要る |
| **乙＋直に引き取る（採用）** | 割れない・遅れない・戻す手順が要らない。重ねる表も UI の線も要らない | kanade が seriko の 1 件分だけ止まる |

4.2 で乙を退けた理由（戻す手順）は、kanade が返事を待つ間に次の知らせを処理しないことで消える。

### 12.4 まとめと削り

> 今の形: `events_withheld` は `areka-interface/src/swap_board.rs` の `withholds_events`。

- **1 つにまとめた**: 起動・読み直し・シェルの切り替え・知らせの組の全部が、同じ `DressSource` から値を取る。一覧の綴りも 1 つの関数になる。
- **今ある物を使った**: 要求の組み立ては `events::raise`、断る条件は `change::drop_reason`、道の綴りは `skin_ref_path`、起動の挟み方は `BootDefaultPositions`、口の形は `BootRecordSink`。
- **削った**: UI のフレームの新しい線、項目ごとの表を kanade に持つこと、起動の新しい相、`OnTranslate` の Reference3 の特別扱い、`events_withheld` の門。
- **残した受け口は要件 7 の分だけ**: `change_by_user`・`DressCause::User`・`ChangedByUser`。

### 12.5 主な決めと、引き換えにしたもの

| 決め | 理由 | 引き換え |
|---|---|---|
| 控えは「最後に知らせた組」の写し 1 つ | 前後だけを比べる要件 2.3 が、引き算 1 回で済む | M3 が外れると、控えの形を列に替える |
| 組は 1 件ずつ往復する | 途中の期限切れで止まる。`Status` も送る時点の値になる | `step` の呼び出しが変化の数だけ増える |
| 起動の一覧は一括の中で失敗を見て打ち切る | 相を足さずに、`OnInitialize` と同じ終わり方になる | `execute_batch` に、途中で戻る腕が 1 つ増える |
| 一覧は組を作る時点の値 | 2 つのイベントの中身が揃う | 最後の返事の台本による変化は、次の組まで載らない |
| `DressSource` は `BootShell` の欄で渡す | `GhostBootOptions` の欄にすると、作る所 40 か所を直すことになる | `BootShell` を直に作る 4 か所を直す |

### 12.6 危うい所

- **互いに待ち合う**: 将来 seriko が kanade か UI を待つようになると止まる。設計の Revalidation Triggers に書いた。
- **`parallel-visual-script`**: 仮の設計は、枠を取らず終わりも知らせない再生を足す。その区間の `\![bind]` は、次のふつうの台本の終わりまで知らされない。向こうの設計が決まったら合わせる。
- **テストの直し**: 起動の並びを書くテストを、`shiori-capability-notify` と両方が直す。後から実装する側が数え直す。
- **測っていないもの**: M1〜M8・M10、引き取りの待ち時間、数百個の一覧の要求の時間。

### 12.7 設計の見直しの門

1 回目で次の 2 つを直し、2 回目で通った。

- 切れ目の見張りだけで要件 3.7 を満たせるとしていた。資産を作っている間が抜けるので、合図を足した。
- 組を 1 つの一括に並べていた。途中の期限切れで残りも送られるので、1 件ずつにした。

要件の番号は 66 件とも、設計の対応表に在る。要件の矛盾は見つからなかった。

## 13. 設計の話し合いの後の追補

開発者が 5 つの議題を承認し、`bindgroup*.addid` をこの spec に入れることを決めた後の調べである。決めは要件の Q12〜Q17 と、設計の「決めたことと未決」に在る。Linux で書いたので、ビルド・テスト・SSP の測りはしていない。

### 13.1 取りやめても失わない形（Q13）

- 見た所: `kanade/schedule/change.rs` の `drop_reason`、`types.rs` の `Phase`、`close.rs`・`change.rs`・`mod.rs` の `Unloading` へ入る所。
- 分かったこと: 終了と切り替えの待ちは、`Steady` のまま `pending_close`・`pending_change` を持つ段と、`ClosePending`・`ChangePending` などの相の段に分かれる。どちらも `drop_reason` が理由を返すので、送らない条件はこの 1 つで足りる。
- 決め: 捨てるのは `Unloading` か `Stopped` に入る一歩だけにした。`SendList` は旗を立てるだけにし、送るのは出口の規則 1 か所に集めた。このため、一覧を送るときに控えを消さない頼み方（`List`）と、起動のときに消す頼み方（`FreshList`）に分けた。

### 13.2 連れ（`addid`）

- 見た所: `areka-parsers/src/package/resolve_bind.rs`・`model.rs`、`areka-seriko/src/` の `bind.rs`・`state.rs`・`state_hover.rs`・`table_hover.rs`・`looper_hover.rs`、`areka-runtime/src/shell_carry.rs`。
- 分かったこと:
  - `worn_binds` を読むのは、当て方と、読み直しの持ち越しだけである。描画・ループ・`--dump-bind` は `current_binds` を読む。連れを見た目の側に足せば、描く側は直さなくてよい。
  - 一度も着せ替えていないスコープは計算を通らないので、既定の組にも連れを入れておく必要がある。
  - `looper_hover.rs` は、離れた名前が貸していた番号を `hover_groups` で引く。連れもここで返さないと、離れた後に連れの印が残る。
  - `addid` を書いた検体は無い。網羅台帳の 3 行は、どれも `absent` で持ち主が無い。
- 案の比べ:

| 案 | 良い所 | 困る所 |
|---|---|---|
| **計算で求める（採用）** | 正典の「元が全部脱げるまで」が、数を数えずに満たされる。読み直しで定義が変わっても正しい | 着ている組が 2 種類になる |
| じかに着ている組へ書き込む | 組が 1 種類のまま | 連れて来られた物と、作者が着せた物を見分けられない。M11 の仮の答えを満たせない |
| 元の数を連れごとに数える | 脱ぐ時が速い | 排他・hover・差し替えのたびに数を直す必要があり、ずれると脱げなくなる |

### 13.3 並走の流れ

- 見た所: `doc/ideas/novel-redesign-2026-11-20/02-parallel.md`。`provisional-design.md` は、この文書に置き換わっている。
- 分かったこと: kanade は流れの終わりを知らない。変化の控えは受信箱の順だけに頼るので、並走の分もそのまま入る。足りないのは引き取るきっかけだけで、利用者の操作の合図と同じ物で済む。合図の名前を `DressTouched` にまとめた。

### 13.4 同じウェーブの設計との重なり

新しく `main` に入った設計を見て、起動の並び・出口の並び・`BootHooks`・`actor.rs` の行数・台帳のキーの 5 つで重なりを見つけ、設計の「合わせ方」の表に足した。`balloon-canon-residue` と `ghost-material-metadata` には、重なりが見つからなかった。

### 13.5 着せ替えの保存（この spec の外）

- **受け持つ spec**: `dressup-state-save`（2026-12-23 に開発者の承認で切り出した）。切り出す前には見つからなかった。`.kiro/specs/`・`completed/`・`roadmap.md` を探した。`shell-hover-animation` と `areka-P0-offline-surface-dump` は、無い物か対象外として触れるだけである。`actor-enter` の brief の控えは、ゴーストが降りるまでしか持たない。
- **正典と SSP**: ukadoc は `bindgroup*.default` を初期値と書くだけで、保存には触れない。SSP ヘルプの `--dump-bind` の説明に「ユーザーが最後に着せ替えた状態（shell\profile内の保存値）は使われない」と在るので、SSP は保存している。台本からの変化も保存するかは書かれていない。
- **置き場**: `areka-sylphya` の永続の仕組みの、シェルごとの区画（`PersistScope::Shell`・`<シェル>/profile/areka/`）が使える。鍵は型で決まっているので、1 種類を足す。戻すところは、読み直しの持ち越し（`shell_carry`）と、知らせない復元が使える。保存するのは、じかに着ている組だけでよい。
- **大きさ**: S〜M（5〜8 タスクの見込み）。
- **先に決めること**: 台本の変化も保存するか、`bind-noevent` の変化はどうか、番号と名前のどちらで持つか、合成シェルの借りた分をどう持つか。

### 13.6 設計の見直しの門（2 回目の版）

要件の番号は 87 件とも、設計の対応表に在る。使わない語の検査に掛かる語は無かった。要件の矛盾は見つからなかった。

### 13.7 2 回目の検証の反映

重大な問題 1 件と軽い指摘 7 件を、コードで確かめてから設計へ入れた。誤っていた指摘は無かった。

- テスト 18: `spine_hold_support.rs` の `pass_get` は、放した後に `RequestError::Timeout` を返す。止め具をやめ、最後の `OnDressupChanged` に答える前に着せ替えを変える形にした。
- 終了: `close.rs` に、終了の握手から定常へ戻る道は無い。戻るのは `change.rs` の `cancel_by_user_break` だけである。設計の文を直し、要件 3.7・5.10 は条件の文のまま残した。
- 並走の合図: `areka-ghost/src/runtime.rs` は、kanade を join してから dispatcher へ `Close` を送る。この時の送り損ないは `debug!` でよい。
- `for_scope`: `runtime/frame/attach.rs` が `shell_carry::decide_binds` へ、古い既定と新しい既定の両方をこの関数で渡す。生の既定のままにすると明記した。
- 静かな元と台本の元が同じ連れを持つ場面は、案 A5 の一部として受け入れ、テスト 22 で値を固定する。
