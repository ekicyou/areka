# 設計の検証レポート: sakura-embed-directive

- 検証した日: 2026-12-30（対話なしの実行）
- 読んだ物: `spec.json`・`requirements.md`・`design.md`・`research.md`（見出しと 12.3 の一部だけ）、`.kiro/specs/click-wait-tag/design.md`、`.kiro/steering/` の `structure.md`・`logging.md`（関わる所だけ）、`668cbf4` のソース
- 判定: **GO（条件つき）**。下の 3 件を設計の討議で決めてから、タスクの分解へ進む

## Design Review Summary

設計は「`\![embed]` で台本を切り、続きを新しいトークとして始める」形で一貫している。走っている時刻の表へ合図を足す所は無く、dola の時刻の表と再生機の進め方も変えない。設計がコードについて書いた主な前提（文字の層の追記の扱い・`ShownTalk::script`・選択肢の引き継ぎの道・往復が同期であること・開始は次の刻み）は、ソースを読んで合っていると確かめた。

直す所は 3 つある。⑴ タグの前の選択肢を続きへ渡す決めが、「文字の層を変えない」決めと両立しない。⑵ 土台にする `click-wait-tag` は未実装で、本設計はその約束を 4 点変えている。⑶ 続きの始まりを次の刻みにする決めが、要件 3.5 の文面と合わず、待ちの無いくり返しの上限もこの決めに頼っている。どれも骨組みを変えずに直せる。

## Critical Issues

### 🔴 Critical Issue 1: タグの前の選択肢は、文字の層を変えない限り継ぎ目で押せなくなる。引き継ぐ物が原則に要る分より多い

**Concern**: 設計は、タグの前の選択肢を続きへ渡し（設計で決めたこと・討議へ出す点 10、`SeamHandover::choices`）、`areka-emo-text` は変えないとしている。ソースではこの 2 つが両立しない。

- 区切りのトーク N は選択待ちの区切りを置かないので、文字の層の `choice_wait` は `Closed` のままである。
- `hand_over_seam` が今の道（`announce_choice_wait_kept`）で知らせても、`note_choice_wait_kept` は `Closed` で何もしない（`actor_choice_wait.rs:60-62`）。
- 続き N+1 の先渡しで `next_talk_choice_wait(append = true)` が呼ばれ、`Closed` は最後の腕に落ちて `close_choice_wait` → `settle_all_choices` になる（`actor_choice_wait.rs:89-99`・`121-124`）。N で出した選択肢は、ここで済みになる。
- 最後の続きが `WaitForChoice` に入っても、再生の側は選択肢を持ち、画面の側には押せる選択肢が無い。

設計の「残らない物 4 種類」には、`EmoTextSink` と `SerikoSink` が落ちる時に送る終わりの知らせ（`sink.rs:88-94`・`actor_sink.rs:57-65`）が入っていない。`SerikoMsg::TalkEnded` は受け箱の容量を返すだけで害は無いが、`TextMsg::TalkEnded` は上の道に関わる。

開いたままのアンカーの引き継ぎ（`OpenAnchor`・`pair_anchors_between`・開きの出し直し・strict の例外）も、要件 2.5 が挙げる状態（現スコープ・フォント・文字の待ち）に無い。どちらも SSP の測り（6・7）の仮の答えを先に作り込んでいる。

**Impact**: 選択肢の引き継ぎは、書いたとおりに実装すると動かない。原則（台本＝時計が一意に決まる範囲。`\![embed]` で台本は終わり、続きは新しいトーク）に要るのは、続きの組み立てが始まる時のスコープだけである。選択肢とアンカーを足すと、`SeamState` の 2 欄・`anchor_pair.rs`・`dispatcher` の腕・strict の扱いが増え、継ぎ目のテストの組み合わせも増える。

**Suggestion**: 次のどちらかを討議で決める。勧めは A。

- A（勧め）: 本 spec では選択肢とアンカーを継ぎ目で引き継がない。`SeamState` は `scope` だけにする（速さの状態は `sakura-time-directives` が足す）。タグの前の選択肢は続きの始まりで済みになり、開いたアンカーは継ぎ目で閉じる。この 2 点を §8 に違いとして書く。SSP の測り 6・7 が「続く」と出たら、その時に欄を足す（設計の Revalidation Triggers に欄を足す手順が在る）。
- B: 引き継ぐ。その場合は `areka-emo-text` を変える（`Closed` からでも待ちを残せる口、または続きの先渡しで済みにしない条件）。File Structure Plan と Out of Boundary を直し、文字の層のテストを足す。

どちらでも、落ちる時に境界を知らせる受け口の一覧（`EmoTextSink`・`SerikoSink`・`MoveCueSink`〔流れだけ〕・`OtherGhostCueSink`・`NoUserBreakCueSink`・`BalloonLifecycleSink`）を設計に書き、1 つずつ「継ぎ目で何が起きるか」を決める。

**Traceability**: 2.4・2.5・2.8・9.4、SSP の測り 6・7

**Evidence**: design.md「Existing Architecture Analysis」の 2 点目、「設計で決めたこと」5・6、「SeamCompile」「SeamHandover」、「討議へ出す点」4・10、Out of Boundary の文字の層の行

### 🔴 Critical Issue 2: `click-wait-tag` の土台は定義されているが未実装で、本設計はその約束を 4 点変えている

**Concern**: `click-wait-tag` の設計（承認済み・`tasks.md` も承認済み・ソースには `follows_up`・`FollowBegan`・`actor_replies.rs` のどれも無い）は、本設計が使う物を全部定義している: `TalkMeta::follows_up`（540 行）、`Follow { from, to, stage }` と `FollowStage`（724-725 行）、`TalkWaitMsg::FollowBegan`（688 行）、出口の規則 3（338 行）、`TalkLifecycleSignal::FollowsUp`（762 行）、`actor_replies.rs` と `AfterTrip`（159 行）。名前と使い方は合っている。ただし次の 4 点は、あちらの約束と違う。

1. `names_current` の照らし方を「`from` と同じ」から「`from` 以上 `to` 未満」に広げる（あちらは 736 行で「押された番号が `follow.from` で、今のトークが `follow.to`」）。
2. `Follow` を続きの列で使い回す（`from` を固定し `to` だけ進める）。あちらの `stage` は `Asked → Began → Stopped` の 1 回きりで、次の続きで `Asked` に戻すかを本設計は書いていない。戻さないと、2 つ目以降の続きでは規則 3 が働かない。
3. `follows_up` を立てる所が、あちらの `stamp`（続きの応答を待つ印を置き、次の応答で取り出す）でなく `on_reply` である。あちらの Revalidation Triggers（60 行）は「`follows_up` を立てる条件が変わるとき」を挙げている。
4. 続きの頭の印 `WaitMark::FollowUp` の位置。あちらは「追記の台本では 2 番目」（676 行）で、追記かどうかを台本の頭の `\C` で見る。本設計の続きは `\C` を書かずに追記の合図を置くので、あちらの差し込みの条件を「`meta.seam` が在る時も」に広げる必要がある。

本 spec が先になる場合の「タスクが 3 つ増える」も少なく見える。`FollowBegan` を出すには、あちらの `TalkWaitNoticeSink`・`WaitMark`・`talk_wait::settle`・`stop_reason`・寿命の判断の掛け金までが要る。この場合のファイルと要件の対応は、本設計に無い。

**Impact**: 2 本を別々のウェーブで実装すると、同じ欄を 2 回作るか、片方の約束が黙って変わる。要件 4.5・5.1・5.4（くり返しの間の中断と終了）は、この土台だけで成り立っている。

**Suggestion**: `click-wait-tag` の実装を本 spec の前提にし（設計の勧めのとおり）、「本 spec が先になる場合」の道を設計から外す。上の 4 点は「ほかの spec とのつなぎ方」に書き、`click-wait-tag` の持ち主へ申し送る。2 については、続きを始めるたびに `stage` を `Asked` に戻すと書く。

**Traceability**: 4.5・5.1・5.4・2.8

**Evidence**: design.md「ほかの spec とのつなぎ方」1 行目、「SeamNotes」、「待ちの間の順」、「討議へ出す点」2・6。`.kiro/specs/click-wait-tag/design.md` 60・159・338・345・540・676・688・724-737・762 行

### 🔴 Critical Issue 3: 続きの始まりが次の刻み（最大 50 ミリ秒）で、要件 3.5 の文面と合わない。くり返しの上限と記録の量もこの決めに頼っている

**Concern**: 要件 3.5 は「待ちのほかに遅れを足さずに続きを始める（続きの開始を 1 フレーム遅らせる作りにしない）」である。設計は、続きをふつうの開始と同じ道に通すので、最初の合図は次の刻みに出る（`playback.rs:184-188` の `tick` → `begin`、`ticker.rs:70` の 50 ミリ秒）。設計は討議へ出す点 1 に挙げているが、要件の文面は変えていない。

待ちの無い自分呼びのくり返しについて、机上で次を確かめた。

- 中断・終了・置き換えが効く理由は、kanade と dispatcher の受け箱が入れた順に読まれることと、往復が 1 件の伝言の処理の中で閉じること（`actor.rs:265-290`・`348-`）で、筋は通っている。
- 1 秒 20 周の上限は、「続きは次の刻み」の決めだけが支えている。続きをすぐ始める形に変えると、上限が無くなる。
- 持ち続ける物は増えない（kanade は `shown` と今のトークの台本を置き換える。`push_seam` は字が無ければ項目を足さない）。ただし `embed_loop_tests.rs` が数えるのは kanade の `State` だけで、dispatcher・再生機・文字の層の側を数えるテストが無い。
- 記録は周ごとに出る。設計の `script_embed_continued`・`script_embed_no_reply` は info で、1 秒 20 行、1 時間で 72,000 行になる。`logging.md` は高頻度の記録を `trace!` としている。メモリは増えないが、ログのファイルが増え続ける。

**Impact**: 要件と設計が食い違ったままタスクへ進むと、実装の検証（要件 3.5）で止まる。一定の間隔で刻むくり返し（正典が想定する使い方）では、継ぎ目ごとに 0〜50 ミリ秒の遅れが足される。

**Suggestion**: 次の刻みで始める決めを採り（原則に合う。続きは新しいトークで、時計も新しい）、要件 3.5 を「続きはふつうの台本の開始と同じ時機で始め、ほかに遅れを足さない」に直して §8 に書く、を勧める。合わせて、周ごとの記録を `debug!` 以下に下げ、e2e のくり返しのテストに「再生機が 1 つ・文字の層の項目の数が増えない」を足す。すぐ始める形を選ぶなら、合図を 1 つも進めずに次の `\![embed]` に着いた周だけ次の刻みへ回す決まりが要る。

**Traceability**: 3.5・4.3・4.4・4.5・9.5

**Evidence**: design.md「設計で決めたこと」8、「待ちの無い自分呼びのくり返し」、「Error Handling」の記録の表、「Testing Strategy」の `embed_loop_tests.rs`、「討議へ出す点」1

## Design Strengths

- **原則どおりの切り方である。** `\![embed]` より後ろを組まず、kanade が知らせを受けた時に最終の台本から後ろを切り出す。再生の前に預かる状態が無いので、区切りに着く前に止まった台本では捨てる処理が要らない（要件 1.6・7.6）。`ShownTalk::script` が翻訳の後の最終の台本であること（`balloon_events.rs:24-27`・`72-83`）と、再生の側が同じ文字列を `parse_noted` へ渡すこと（`drive.rs:353`）を確かめた。`read_embed` を `read_append` と同じ関数の欄で渡す形も、今の依存の向きを保つ。
- **今ある部品で組んでいる。** 区切りの型（`WaitForRelease`）、解く取っ手、追記の合図、往復の後に解く形（`actor_move_complete::finish`）をそのまま使う。追記の合図で文字の層が戻す物と戻さない物の読みは、ソースと合っている（装飾を戻すのは `ClearAll` だけ: `state.rs:568-582`。追記は字を切り、開いているアンカーの印を下ろす: `state_append.rs:83-103`）。SSP の測りと実機の確かめの表に「外れたら直す所」が書いてあり、仮定が外れた時の手当てが決まっている。

## Final Assessment

**Decision**: GO（条件つき）

**Rationale**: 骨組みは開発者の原則と承認済みの要件に合い、コードについての主な前提もソースで確かめられた。3 件は骨組みを変えずに、引き継ぐ物を減らす・前提の順を決める・要件の 1 文を直す、で片づく。

**Next Steps**:

1. 設計の討議で、Issue 1（A か B）・Issue 2（前提にするか）・Issue 3（要件 3.5 の文面）を決める。
2. 決めを `design.md` に入れ、Issue 3 は `requirements.md` も直す。
3. `/kiro-spec-tasks sakura-embed-directive` へ進む。最初のタスクは SSP の測りのままにする。

小さい指摘（討議に出すほどではない）:

- `SeamState` を「組み立て → 古い再生機 → dispatcher → 続きの組み立て」で運ぶ根拠（kanade が読み直すと警告が 2 回出る）は弱い。`read_embed` は記録を出さずに同じ台本をもう 1 度読んでいる。Issue 1 で A を選べば運ぶ物はスコープ 1 つになるので、道を短くできるかを実装の時に見直す。
- `finish`（`actor_embed.rs`）は、先例の `actor_move_complete::finish` と違って条件つきで解く。「続きを始めた時は解かない」をテストの名前で固定する。

## 確かめた事と、確かめていない事

| 設計の前提 | 結果 | 見た所 |
|---|---|---|
| `click-wait-tag` が続きの 1 本の土台を定義している | 定義している。未実装。約束の違い 4 点（Issue 2） | あちらの `design.md`・`spec.json`、`crates/` の検索 |
| 追記の継ぎ目で装飾と行の位置が残る | 合っている | `state.rs:568-582`・`state_append.rs:1-5`・`83-121` |
| 残らない物は 4 種類 | 足りない。`EmoTextSink`・`SerikoSink` の終わりの知らせと、選択待ちの状態（Issue 1） | `sink.rs:88-94`・`actor_held.rs:81-84`・`actor_choice_wait.rs` |
| kanade が最終の台本を `ShownTalk::script` に持つ | 合っている | `balloon_events.rs:24-27`・`72-83` |
| 選択肢の引き継ぎの道（`on_start`・`keep_choice_wait`・`on_done`） | 合っている | `dispatcher.rs:312-346`・`444-458` |
| 往復が同期で、往復の後に取っ手で解く先例が在る | 合っている | `actor.rs:265-290`・`actor_move_complete.rs` |
| 新しいトークの最初の合図は次の刻み | 合っている | `playback.rs:184-188`・`283-288`・`ticker.rs:70` |
| 寿命の受け口が落ちる時に `TalkEnded` を送り、`TalkAppended` は待ち時間の指定を引き継ぐ | 合っている | `talk_lifecycle.rs:312-320`・`balloon_visibility_decision.rs:117-121` |

確かめていない事:

- Windows のビルドとテストは実行していない（Linux のコンテナ）。テストは 1 本も走らせていない。
- SSP の実機の動き（設計の 10 点）は測っていない。
- 「`TalkEnded` を送ると、返事が待ち時間より遅い時にバルーンが閉じる」（設計で決めたこと 7 の根拠）は、寿命の判断の式まで読んでいない。
- 交代モードの門（`Board::admit`）が続きの開始を通すこと、`translate::before` の 1 つの判定で翻訳の 3 つの扱いが外れることは、設計の記述のままで、ソースで追っていない。
- `click-wait-tag` は未実装なので、その土台の動き（規則 3・`FollowBegan` の順）は設計の文書どうしを照らしただけである。
- steering は `structure.md` と `logging.md` の関わる行だけを読んだ。`product.md`・`tech.md` の全文は読んでいない。

---

# 2 回目の検証（2026-12-30・討議の後に変えた 3 か所）

討議の後に変えた ⑴ 続きをすぐ始める道と歯止め、⑵ 選択肢とアンカーの引き継ぎ、⑶ `SerikoSink` の扱いを、別の係が今のコードと突き合わせた。読んだだけで、ビルドもテストもしていない。

**結果**: 検証した時点では NO-GO。指摘 5 件は全部、骨組み（区切りで止めて次のトークへ渡す）を変えない直しで済む。5 件とも元のコードで確かめ直し、`design.md` と `tasks.md` に入れた。直した後の所を同じ係がもう 1 度見て、GO になった（条件の 1 件は下の N1 で、入れた）。タスクの点検で見つかった 2 件（N2・N3）も入れた。

| # | 指摘 | 起きる台本 | 直し（`design.md` の場所） |
|---|---|---|---|
| D1 | 合図の無い続きが空の表になり、どの受け口も終わりを知らせない。バルーンの寿命が始まらない。始まる前に閉じた続きも同じ（`drive.rs:374-380`・`:628`、`talk_lifecycle.rs` の `Drop`） | `こんにちは\![embed,OnX]\e` に 204 | 追記の合図を 1 つ残す（SeamCompile）。始まる前に閉じる時は、終わりを補う（SeamHandover） |
| D2 | タグが台本の最後に在り、返事も無いと、タグの前の選択肢が選べないまま終わる（`actor_choice_wait.rs:79-86`） | `\q[A,OnA]\q[B,OnB]\![embed,OnX]` に 204 | 解きを待つ区切りの後ろに、選択待ちの区切りを置く（SeamCompile） |
| D3 | 起点を最後の刻みの時刻にすると、刻みの揺れと端数が周ごとに積もる。刻みの時刻は格子の値でなく時計の読みである（`ticker.rs:201-212`） | `\w2\![embed,OnX]` のくり返し | 起点を「区切りの合図の時刻 ＋ 刻みが待った長さ」にする。歯止めは、起点でなく始まった刻みで比べる（「続きの始まる時刻」の節） |
| D4 | 選択待ちへの追記の途中で選ばれた選択肢が、区切りで忘れられる（`drive.rs:645-653`・`:524-528`） | `\C…\![embed,OnY]…` の途中で前の選択肢を押す | 選ばれた ID も渡す（SeamHandover） |
| D5 | kanade の帳簿の引き継ぎは台本の頭の `\C` を見るので、続きでは帳簿が捨てられる（`choice_carry.rs:19-26`） | 同じ台本で、継ぎ目の後に前の選択肢を押す | 続きも帳簿を移す（SeamNotes の表） |
| N1 | 追記が引き継いだ待ち時間の指定が、継ぎ目で落ちる（`compile.rs:668-669` は区切りを置く時だけ引き継ぎを見る） | `\*` の待ちへの追記の中の `\![embed]` | `SeamState` に、引き継いだ指定も入れる |
| N2 | kanade の帳簿の候補が、くり返しの周ごとに増える（`append.rs:24-41` はタグの後ろの選択肢も読む） | `\C\![embed,OnX]\q[C,OnC]` のくり返し | まだ無い ID だけを足す |
| N3 | D1 で補う「待ちの終わり」が、次の追記へ引き継ぐ選択肢まで済みにする | 次の刻みへ回した続きを `\C` の台本が置き換える | 引き継ぐ時は、待ちの終わりを知らせない |

小さい直し: 1 つの刻みの中の往復は 2 回になりうる（周が違う刻みで始まることは変わらない）。`state.rs` が直すファイルの表に無かった。渡して閉じる時は `TalkDone` を送らない（周ごとの `info` の記録を防ぐ）。

コードを読んで合っていると分かった事: 継ぎ目で字が切られず、選択肢の通し番号が変わらない。古いトークの合図 →「続く」→ 先渡し → 続きの合図の順が保たれる。開始の中で合図を配れる。落ちる時に何かを送る受け口は 6 つで全部である。`SerikoSink` の終わりの知らせは受け箱の容量を返すだけなので、今のままでよい。

確かめていない事: 交代モードの門が続きを持つ場面の有無、SSP と Windows の実機の動き。
