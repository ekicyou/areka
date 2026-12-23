# 設計の検証: parallel-visual-script（2026-12-23）

- 検証した物: 同じフォルダの `design.md`（コミット `b85aba9dd`）。`requirements.md`・`research.md`・`brief.md` と、steering の `product.md`・`tech.md`・`structure.md` を併せて読んだ。
- 確かめ方: コードを読んだだけである。ビルドとテストは回していない。実行して確かめた物は 0 件である。
- コードの位置は `ファイル:行` で書く。行は、このブランチの今のコードの物である。`balloon-append-tags` の着地の後の形は、ブランチ `claude/kiro-start-balloon-append-tags-f3ee44`（`b1d701c2e`）で読んだ。
- 設計のファイルは直していない。

## 1. 判定

**GO（条件 3 つ）。**

骨格は、今のコードの上で成り立つ。dispatcher のスレッドが `Playback` を持ち、主のトークと全部の流れを「次に配る時刻がいちばん早い物を 1 件進める」で合流する形である。要件 5 の順は、合図を送るスレッドが 1 本であることと、並びの鍵（時刻・主が先・始まった時刻と通し番号）から決まる。65 個の受け入れ基準は全部、対応の表に在る。

次の 3 つは、設計の討議で決めて `design.md` に書き足す。どれも骨格を替えずに直せる。

1. 合流の手が、再生の完了（占有の終わり）へ着く決まりを書いていない（2 章の問題 1）。
2. 台本の読みと compile を dispatcher のスレッドで行う決めを、実装の測りへ回している（問題 2）。
3. `balloon-append-tags` が作った待ちの引き継ぎを、`Playback` の口と dispatcher の表が受けていない（問題 3）。

## 2. 重大な問題

### 問題 1: 合流の手が、再生の完了へ着く決まりを書いていない

- **気がかり**:
  - `CuePlayer` が完了（`Completed`）へ移るのは、`step(now)` が「取り出す項目が無く、`now` が占有の終わりに届いている」と見た時だけである（`crates/dola/src/cue/runtime.rs:245-250`）。主のトークの `TalkDone` は、この状態を読んで送る（`crates/areka-sakura/src/drive.rs:384-393`）。今は `tick` が `step` を `Delivered` でなくなるまで呼ぶので、最後の 1 回が完了を決めている。
  - 設計の `next_due` は「項目が残っていない時は `None`」と答える。進める手の 2 は、`next_due() <= now` の物にだけ `step` を呼ぶ。最後の合図を配った再生機は候補に入らないので、書いてあるとおりに作ると `step` が呼ばれず、主のトークも流れも完了しない。字のように長さの在る合図で終わる台本は、最後の合図を配った刻みより後の刻みで完了する。だから「配った直後に 1 回確かめる」でも足りない。
  - 設計は、主のトークの終わりの知らせ（受け手の複製が落ちる時の知らせ）を、その刻みの合図を全部配った後（進める手の 4）に出すと書く。この形では、主のトークの占有の終わりより後の時刻の流れの合図が、刻み 10 ミリ秒では終わりの知らせの後に、刻み 200 ミリ秒では前に並ぶ。
- **影響**: 完了が決まらないと、印の無い台本の `TalkDone`・流れの終わり・`ParallelDone` が出ない。実装すればすぐ気付くが、直し方が 2 つ在り、選び方で受け手に届く順が変わる。トークの終わりを読む受け手が在る（位置の指令の預かりの `talk_ends`・`crates/areka-runtime/src/frame/move_hold.rs:400`）。終わりの知らせと流れの合図の順が刻みの間隔で替わると、刻み 10・50・200 ミリ秒で同じ順を固定する試験に穴が残る。
- **直す向き**: 完了を「時刻の在る 1 件」として合流に入れる。
  - `next_due` は、項目を配り終えて区切りで止まっていない間、占有の終わりの時刻を答える。
  - その `step` が `Completed` を返したら、その場で後始末（受け手を落とす → `TalkDone`／`ParallelDone`）を行う。
  - こうすると、主のトークの終わりの知らせも、時刻の順（同じ時刻なら主が先）の決まった位置に並び、刻みの間隔で替わらない。
  - 別の形（刻みの終わりに、候補に入らなかった再生機へ `step(now)` を 1 回ずつ呼ぶ）を取るなら、終わりの知らせの順が刻みの間隔で替わることを設計に書き、要件 5.7 の外と決める。
  - どちらの形でも、`playback_tests.rs` に「主のトークが終わる刻みに、それより後の時刻の流れの合図が在る」場合を足す。
- **当たる要件**: 5.7・6.1・6.8・7.11・8.1
- **設計の所**: 「NextDue」・「Playback」の「進める手（`tick`）」の 2 と 4・同じ節の Implementation Notes の「危うい所」

### 問題 2: 読みと compile を dispatcher のスレッドで行う決めを、実装の測りへ回している

- **気がかり**:
  - 今は、台本の読みと compile をトークのスレッドが行う（`crates/areka-sakura/src/drive.rs:243-294`）。dispatcher は、開始を渡した後すぐ次の伝言を扱う。
  - 設計の形では、読みと compile の間、dispatcher の受け箱の全部が待つ。待つのは、刻み・流れの合図・押下の選択の取り次ぎ（`crates/areka-ghost/src/dispatcher.rs:146-157`）・門が持っている開始の放し（`:158-159`）である。
  - 設計は所要を測っていない。「実装のタスクで 1 回測り、既定の刻み（50 ミリ秒）を超えるなら、compile を別のスレッドへ出す形を決め直す」と書き、決め直した後の形は書いていない。
- **影響**: 測った結果が 50 ミリ秒を超えると、タスクを承認した後で、骨格の一部（どのスレッドが組むか・組んだ表を渡す伝言・その間に届いた刻みの扱い）を決め直す。パラレルの流れは、長い台本が届くたびに止まり、ホバーの演出の途切れとして作者に見える。印の無い台本でも、選択の取り次ぎが読みと compile の間だけ遅れる。
- **直す向き**:
  - 測りを、タスクの生成の前に行うか、タスクの先頭（骨格のタスクより前）に置く。数万字の台本 1 本の読みと compile の所要は、`areka-sakura` の試験 1 本で測れる。
  - 超えた時の形を、今の設計に 1 つ書いておく。例: dispatcher が持つ使い回しのスレッド（`ActorCarriers`）で読みと compile だけを行い、組んだ表を dispatcher の受け箱へ伝言で返す。合図を送るのは dispatcher だけのままなので、順の決まりは変わらない。strict の覆いは dispatcher の側で作る。
  - 測りが刻み 1 回より十分に短ければ、この形は使わないと書いて閉じる。
- **当たる要件**: 3.5・5.1・8.1
- **設計の所**: 「骨格の決め」の「失う物と手当て」・「Performance & Scalability」・「Open Questions」の 1 と 2

### 問題 3: `balloon-append-tags` の待ちの引き継ぎを、`Playback` の口と dispatcher の表が受けていない

- **気がかり**:
  - 設計が前提にした `balloon-append-tags` は、main にまだ無い。同 spec のブランチは、設計を書いた日にも動いている（最後のコミット `b1d701c2e` は 12-23 03:34、設計のコミットは 03:48）。
  - 同ブランチの dispatcher の `on_start` は、道が 2 つに分かれる。待ちを引き継ぐ開始は、今のトークへ `SakuraMsg::KeepChoiceWait` を送ってから閉じ、残った選択肢を次の開始へ渡す（`keep_choice_wait`・残りは `wait_kept` に覚える）。引き継がない開始は、閉じた後に `drop_kept_wait` で受け手へ `choice_wait_dropped` を配る。門が持っている間の指示は、`TalkHold::remember` が `SakuraMsg` の形で覚える。
  - 設計の dispatcher の表の `Start` の行は「今のまま: 主のトークを閉じる（`close_main`）→ 開始の門 → …」だけで、この分かれ道が無い。`Playback` の口にも、待ちを残して閉じる口と、引き継いだ選択肢を受けて始める口が無い。設計は「形はその着地に合わせる」と書くだけである。`wait_kept`・`choice_wait_dropped`・覚えた指示の型は、設計に出てこない。
- **影響**: 2 つの spec が同じ所（dispatcher の開始の道と `TalkDriver`）を作り替える。要件 8.1 の「足す前と同じ」は、`balloon-append-tags` の着地の後の振る舞い（`\C` の追記と待ちの引き継ぎ）が基準になる。口が決まらないままタスクを切ると、主のトークの駆動を `Playback` へ移すタスクの大きさと、試験の範囲を見積もれない。
- **直す向き**: 設計に在る引き直し（「着地の後、タスクの生成の前に、行数と名前を引き直す」）を、次の 4 項目を確かめる関門にする。
  1. `balloon-append-tags` が main に着地し、このブランチを main へ rebase した後で、タスクを生成する。
  2. dispatcher の表の `Start` の行を、着地した 2 つの道（引き継ぐ・引き継がない）で書き直す。
  3. `Playback` の口に、待ちを残して主のトークを閉じる口（戻り値は残った選択肢）と、引き継いだ選択肢つきの開始を足す。`TalkHold::remember` が覚える指示の型をどう替えるかも決める。
  4. 「Modified Files」の行数を引き直す。
- **当たる要件**: 7.8・8.1・Boundary Context の Adjacent expectations（`balloon-append-tags`）
- **設計の所**: 「Playback」の Service Interface の末尾の行・「Dispatcher」の伝言の表・「前提と申し送り」

## 3. 良い所

1. **順が作りで決まる。** 合図を受け手の線へ送るスレッドが 1 本になり、主のトークと流れの順が、鍵や受け渡しの決まりに依らない。流れが `CuePlayer` をそのまま使うので、区切りを解く道・起点の置き直し・strict が、主のトークと同じコードで働く。暫定の検証（`provisional-design-validation.md` の 2 章 A）が挙げた「同じ刻みの中で順が決まらない」「区間の合図が刻み 1 回ぶん遅れる」は、この骨格で両方とも無くなる。
2. **書き忘れが、害の無い側へ倒れる。** 開始を `Action::StartParallel` の別の腕にし、流れに複製する受け手を並び `parallel_sinks` で名指し、当てるタグの表を列挙子を全部並べて書く。主のトークを数える決まり（喋った中身の封・バルーンのイベントの控え・完了の札）と、複製の寿命を数える受け手 4 つへ、パラレルの流れが黙って入る道が型の上で無い。足し忘れは「そのタグが流れで効かない」になり、突き合わせの試験で見つかる。

## 4. 見る点ごとの結果

| 見る点 | 結果 | 根拠 |
| --- | --- | --- |
| 要件 5 の順（5.1・5.4・5.5・5.7） | 成り立つ（問題 1 の完了の扱いを除く） | 進める手は（時刻・主が先・始まった時刻・通し番号）の鍵での合流で、刻みの時刻は鍵に入らない。区間の頭は、区間を始める合図を配った同じ呼び出しの中で配る。合図は発火時刻を持って受け手へ届く（`crates/dola/src/cue/runtime.rs:214-225`）ので、内側の受け手が区間の起点を読める |
| 要件 5.6（丸めを積み上げない） | 成り立つ | 流れは、起点と表の相対の時刻から発火時刻を決める（`crates/dola/src/cue/schedule.rs:130-152`）。区間の起点は合図の発火時刻で、刻みの時刻ではない |
| トークのスレッドが頼っていた物 | 壊れる物は見つからない | トークのスレッドは受け箱の伝言だけで動き、止まって待つ呼び出しを持たない（`crates/areka-sakura/src/drive.rs:231-239`）。選択肢の待ちと同期の `\![move]` の待ちは dola の区切りである。`\x` は今は腕の無いタグである。利用者の中断は kanade の `CancelChoice` が主のトークだけを閉じる。`nobreak` の待ちの列は kanade の中に在る。流れに複製する 5 つの受け手と seriko の送り口に、返事を待つ呼び出しは無い |
| 印の無い台本（要件 8.1） | 変わるのは 2 点 | ⑴ 読みと compile の間、押下の選択の取り次ぎと門の放しが待つ（問題 2）。⑵ 再生の中で panic した後、今は `TalkDone` が出ずに次の開始まで枠が残るが、設計では `TalkDone{Interrupted}` が出る（失敗の道だけで、良くなる側）。古いトークの完了を捨てる判定と、「古い受け手の終わりの知らせ → 次の始まりの知らせ」の順は、同じスレッドの呼び出しの順で保たれる |
| 要件 3.9（既定のサーフェスを見せない） | 成り立つ。1 フレーム遅らせる形ではない | 名指しの先読み `surface_follows` は `\!` を読み飛ばす（`crates/areka-sakura/src/compile.rs:493-507`）。`\p[2]\![parallel,1]\s[20]…` の名指しには印が付き、seriko は印の在る名指しで既定の面を出さない（`crates/areka-seriko/src/actor_scope.rs:36-39`）。面は、区間の頭の `\s[20]` が届いて初めて出る。状態の持ち方で解いている |
| 寿命の受け手 5 つと `talking`（1.3・1.4・6.8・7.6） | 成り立つ | 落ちる時に終わりを知らせる受け手は 5 つで、設計の挙げた物と一致する（`talk_lifecycle.rs:287`・`user_break_cue.rs:148`・`areka-emo-text/src/sink.rs:77`・`areka-seriko/src/actor_sink.rs:54`・`other_ghost_cue.rs:144`）。seriko を除く 4 つは `parallel_sinks` に入らない。seriko の `TalkEnded` は、受け箱の確保分を返すだけである（`crates/areka-seriko/src/actor.rs:375`・`:419`）。`Status` の `talking` は相だけから決まる（`crates/areka-kanade/src/schedule/mod.rs:447`） |
| 当てるタグと、流れの受け手 5 つ | 足りる | 当てるタグの表の `\!` のうち、台帳に担当の在る行は、`MoveSink`・`ZOrderSink`・`WindowStateSink`・`Seriko` に収まる（`crates/areka-runtime/src/consumer_ledger.rs:351` の `CANONICAL_ROWS`） |
| 要件 3.6（その流れだけを再開する） | 成り立つ | 知らせの門は 1 行（`crates/areka-kanade/src/schedule/move_complete.rs:55`）で、パラレルの流れを通す直しで足りる。区切りを解くのは往復の後（`crates/areka-kanade/src/actor_move_complete.rs:34-47`）で、札が `FlowId` を運べば、その流れだけに届く。使われずに落ちた札の解き（`crates/areka-runtime/src/move_cue.rs:244-250`）も同じ型を運ぶ |
| 受け入れ基準の対応 | 65 個全部が表に在る | 1.1〜1.8・2.1〜2.10・3.1〜3.9・4.1〜4.6・5.1〜5.7・6.1〜6.9・7.1〜7.11・8.1〜8.5 |
| 要件 8.5 の試験 | 14 項目の全部に試験が在る | 足りない試験は 5 章の 3 |
| `balloon-append-tags` への依存 | 前提は明示されている。引き直しの段も在る | 行数は同 spec のブランチと合う。足りない所は問題 3 |
| 行数の空き | 成り立つ | 5 章の 6 |
| プロジェクトの決まり | 反する所は無い | 失敗は全部記録に出る（Error Handling の表）。試験は時刻を外から与える。本数の上限は無い（`Vec`・`BTreeMap`）。`#[non_exhaustive]` は付けない。描画には触らない |

## 5. そのほかの所見（討議で拾う）

1. **流れの `\s` と字の行き先（Open Questions 8）は、要件 3.2 の文と食い違う。** 要件 3.2 は「主のトークに書いたときと同じ働きで当てる」と書く。設計は、流れの `\s` が字の行き先を動かさないと決める。この決めを取るなら、要件 3.2 に例外の 1 行を足す。
2. **panic の後に `Tag` の札が残る。** `Playback` を作り直すと流れは全部落ちるが、`ParallelDone{Stopped}` は出ない。kanade の `completes.parallel` の札は、ゴーストを降ろす時まで残る。dispatcher が、走っているパラレルの 1 本の番号を持ち（`StartParallel` で足し、`ParallelDone` で外す）、作り直した時に番号ごとに `Stopped` を送れば閉じる。
3. **足りない試験が 3 つ在る。**
   - シェル・バルーンの切り替えとサーフェスの読み直しで、流れが止まらないこと（要件 6.6）。
   - `playback_panicked` の後に、次の主のトークが動くこと。
   - 問題 1 の場合（主のトークが終わる刻みに、それより後の時刻の流れの合図が在る）。
4. **`ScopeGate` は `begin_flow` を内側へ渡す。** `ScopeGate` は `begin_talk` と `bind_release_line` を手で内側へ渡している（`crates/areka-runtime/src/scope_cue.rs:147-153`）。`begin_flow` の既定は「何もしない」なので、渡し忘れてもコンパイルが通り、黙って効かない。「Modified Files」の `scope_cue.rs` の行に、この 1 点を書く。
5. **先頭の判定の綴りを、作者向けの説明に書く。** `is_parallel_script` は文字列の先頭だけを見る。大文字や空白の入った綴り（`\![Parallel]`・`\![parallel ]`）は主のトークとして始まり、今のトークを置き換える。先頭の印は `misplaced` で読み捨てられる。
6. **行数の見立ては成り立つ。**
   - 今の数は設計の記述と合う（`schedule/events.rs` 1,000・kanade の `actor.rs` 984・`schedule/steady.rs` 932・`frame/drain_resnap.rs` 973）。
   - `balloon-append-tags` のブランチの数も合う（`actor.rs` 988・`steady.rs` 935・`dispatcher.rs` 658・`drive.rs` 794・`compile.rs` 667・`schedule/mod.rs` 823・dola の `runtime.rs` 433）。
   - `actor.rs` に足すのは、腕 1 つ（3 行）と伝言の写しの 1 行で、残り 12 行に入る。入らない時の逃がし先（`actor_talk.rs`）も設計に在る。
   - `steady.rs` は、呼び出しを 3 か所（`on_reply`・`on_cascade_reply`・`on_timeout_reply`）に足す。1 か所が 4〜6 行で、残り 65 行に入る。`on_reply` は、選択肢の帳簿の腕（`steady.rs:766`）の後、相の `match`（`:790`）の前の 1 か所で分ける。話している時の腕と話していない時の腕を別々に直さずに済む。
7. **「Modified Files」の数に、今の数が 2 つ混ざっている。** `msg.rs`（737）と `schedule/types.rs`（470）は今の数で、`balloon-append-tags` のブランチでは 740 と 481 である。どちらも空きは大きい。

## 6. 設計が書いた今のコードの事実の確かめ

読んで確かめた記述は次のとおりで、誤りは見つからなかった。

- dispatcher の枠は 1 つで、開始のたびに古い 1 本を閉じて join する（`crates/areka-ghost/src/dispatcher.rs:327-333`・`:449-465`）。
- トークのスレッドは、使い回しのスレッド（`ActorCarriers`）の上で回る（`crates/areka-sakura/src/drive.rs:89-117`）。
- 登録する受け手は 21 個（`crates/areka-session/src/runtime_boot.rs:91-109` の 17 個と、`areka-ghost` の 4 個）。
- `start_talk` の呼び手は 8 か所で、`Action::StartTalk` をじかに組む本番の所は 4 か所である。
- `CuePlayer` は受け手を `Send` の縛りなしで持つ（`crates/dola/src/cue/runtime.rs:114`）。「次に配る項目の時刻」を答える口は無い。
- 区切りを解く線 `ReleaseLine` は、トークの番号 1 つで相手を決める（`crates/areka-talk/src/lib.rs:102-118`）。

設計の中の食い違いは 2 つである。

- 「`TalkDriver` の `on_tick` を分けて出す。まとめて呼べば今と同じ動きである」は、`next_due` の「項目が残っていない時は `None`」と合わせると成り立たない（問題 1）。
- 「Modified Files」の行数の 2 つ（5 章の 7）。

## 7. 次の手

1. 設計の討議（`/kiro-design-discussion parallel-visual-script`）で、問題 1〜3 と 5 章の 1・2 を議題に入れる。設計の Open Questions の 12 個と重なる物は、1（再生のスレッド）・2（compile の間の遅れ）・8（流れの `\s` と字の行き先）・12（panic の閉じ込め）である。
2. タスクの生成（`/kiro-spec-tasks parallel-visual-script`）は、`balloon-append-tags` が main に着地し、このブランチを rebase して、問題 3 の 4 項目を確かめた後に行う。
