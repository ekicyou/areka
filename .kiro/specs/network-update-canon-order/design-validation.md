# 設計の検証レポート: network-update-canon-order

> 2026-12-23・ブランチ `claude/festive-babbage-yo7thv`。`/kiro-validate-design` を対話なしで行った。
> 入力は `spec.json`・`requirements.md`（10 要件・118 基準）・`design.md`・`research.md`・`.kiro/steering/` の `product.md`・`tech.md`・`structure.md`・`logging.md` である。
> 設計の主張は、文書どうしだけでなくコードと突き合わせた。読んだのは `crates/areka/src/update/`・`crates/areka-update/src/`・`crates/areka-session/src/`（`reload.rs`・`exit_wait.rs`・`ghost_switch_*.rs`・`shell_balloon_switch.rs`・`body_systems.rs`・`boot_resolve.rs`・`ghost_swap/`）・`crates/areka-kanade/src/`（`actor.rs`・`schedule/talk_gap.rs`・`boot.rs`・`steady.rs`・`post_settle.rs`・`talk_record.rs`）・`crates/areka/src/settings/`・`crates/areka/src/main.rs` である。
> Linux のクラウドで読んだだけで、組み立てとテストは走らせていない。「合う見込み」と書いた点は、読んだ上での判断である。

## 検証のまとめ

設計は、今の作り（口で外を切った直列の手続き・UI 側の窓口・読み直しの窓口）の上に無理なく乗っており、118 基準はすべて対応表に載っている。順の約束で費用の大きい所（読み直しの往復・読み直した後のゴーストへの送り・kanade を変えずに待つこと）は、コードと合っていた。
直す所は 3 つ在る。終了の見分け方が要件 2.11 の一部しか受けていないこと、自動更新の取りやめ（要件 9.20）の結線に穴が在ること、組み立ての順の表と文書の段がそのままではタスクへ渡せないことである。どれも設計の討議の中で直せる。

## 判定

**GO（条件つき）**。作りの向きを変える指摘は無い。下の 3 件を設計の討議で決めて design.md に書き足してから、タスク分解へ進む。

## 重大な指摘（3 件）

### 🔴 指摘 1: メニューの「終了」は「終了が始まった」と見分けられず、要件 2.11 の「何も書かず」が効かない

- **懸念**: 設計は「終了が始まった」を終了の門（`WorkGate`）が閉じたことで見分ける（Flow 2 の表の 4 行目）。門が閉じるのは、OS のセッションの終了（`session_end.rs:107`）と、メッセージループを抜けた後（`main.rs:282` の `app.run()` の後の `main.rs:293`）だけである。利用者がメニューで「終了」を選ぶと、先に席の kanade へ終了の指示が届く。台詞の再生中なら終了は保留になり（`steady.rs:888`）、切れ目の見張りはその場で `Left` を返す（`talk_gap.rs:215`）。このとき門はまだ開いているので、設計の表では `GhostGone` になる。背景スレッドは待ちをやめてエンジンを最後まで回す。残りの取得が、別れの台詞が終わってメッセージループを抜けるより先に済めば、対象のフォルダは置き換わる。
- **影響**: 更新の待ちの間に areka を終えるという、いちばん普通の終え方で、要件 2.11 の「まだ置き換えていない対象のフォルダには何も書かず」が成り立たない場合が在る。待ちを足すと更新は台詞の長さだけ長くなるので、更新の途中で終える場面は今より増える。置き換えの途中でメッセージループを抜けると、終了は 3 秒だけ待って打ち切る（`exit_wait.rs`）。打ち切られた対象は、一部のファイルだけが置き換わったまま残りうる（今も在る危険で、要件 6.9 にかかわる）。Testing Strategy は「門を閉じる」場合だけを判定し、「席へ終了の指示を送る」場合を持たない。
- **提案**: 次のどちらかを討議で決め、Flow 2 の表と Error Handling の表に行を足す。⑴ 今の設計のままにし、「要件 2.11 が効くのは門が閉じた後だけで、メニューの終了は要件 2.12 の道に入る」と書く。⑵ kanade の答えが終了（`GapLeft::Closing`・終了の保留）のときは `Proceed::Stop` に写し、切替（`GhostChange`）だけを「最後まで進める」に残す。⑵ は要件 2.12 の「ゴーストを閉じる」の扱いを改めるので、要件の文も直す。推奨は ⑵ である（終了の途中に置き換えを始めないので、3 秒の打ち切りに当たる場面が減る）。どちらでも、`worker_path_tests.rs` に「待ちの間に席へ終了の指示を送る」場合を足す。
- **要件**: 2.11・2.12・6.9・9.18・8.2
- **根拠**: design.md「Flow 2: 待ちの終わり方と、その後の進み方」・「WorkerPorts」の `wait_gap` と `run_engine`・「Error Categories and Responses」の「待ちの途中で終了」の行・「Testing Strategy」の `procedure_wait_tests.rs` と `worker_tests.rs`

### 🔴 指摘 2: 自動更新の取りやめ（要件 9.20）の結線に穴が在る

- **懸念**: 3 点在る。⑴ 取りやめの口 `update_blocks` を呼ぶのは「シェル・バルーンの切替の入口と、メニューからのゴースト切替の入口」だけである。台本からのゴースト切替は、今も更新の窓口に尋ねない（`ghost_switch_entry.rs:145` は `ChangeOrigin::Manual` のときだけ尋ねる）。要件 9.20 は「利用者または台本が」と書いているが、台本からのゴースト切替では掛け金が取りやめにならない。背景スレッドは確かめを続け、差分が在れば `engage` に成功して確かめた日時を書き、その後で「ゴーストが居なくなった」道に入る。日時が残るので、要件 9.20 の「次にそのゴーストを起こしたときにもう一度確かめる」と合わない。⑵ `update_blocks` は「更新が切替を止めるか」の問いなのに、答える途中で自動更新を取りやめる。シェル・バルーンの切替の入口は、この問いの後で切替先を解いて断ることが在る（`shell_balloon_switch.rs:185` の後に文脈・候補の判定が続く）。断られた切替でも自動更新は取りやめになる。口は席を受け取らないので、別の席の切替でも取りやめになる。⑶ 「切替の入口は `World` を書き換えられない」という前提は、新しく足す口には当たらない。2 つの入口はどちらも `&mut World` と席を持っている（`request_skin_switch_with`・`request_ghost_switch_with`）。今の口 `update_busy` の型が `fn(&World) -> bool` であるだけである。
- **影響**: ⑴ は要件 9.20 と 9.14 の食い違いとして残り、差分が在るのに間隔の日数だけ確かめない場合が出る。⑵ は、何もしなかった操作で自動更新が次の起動まで延びる。⑶ の前提のために、「取りやめた後も段が `AutoProbing` のまま残る」「`is_busy` が掛け金を見て偽を返す」という分かれ目が増えている。
- **提案**: 新しい口を `fn(&mut World, GhostSeatId) -> bool` にし、入口が受理を決めた所（ほかの断りの判定の後）で呼ぶ。取りやめたら、窓口が段と依頼の番号をその場で直す（受付 `judge` と同じ扱い）。掛け金は、背景スレッドと同じ瞬間に決める場合のためにだけ残す。台本からのゴースト切替でも、段が `AutoProbing` の間だけ同じ口を呼ぶ（`Running` の間は今のとおり止めない）。別の席の切替で取りやめるかどうかも、討議で 1 行に決める。`auto_tests.rs` に「台本からのゴースト切替」「断られた切替では取りやめない」「別の席の切替」の 3 場合を足す。
- **要件**: 9.20・9.21・9.14・9.18・2.10・8.12 ⑼
- **根拠**: design.md「UpdateDesk」の `blocks_switch`・「BodyPorts」の `update_blocks`・「Flow 3: 窓口の段」の 2 つ目と 3 つ目の箇条・research.md 13.4「自動更新の取りやめを掛け金 1 つで決める」

### 🔴 指摘 3: 組み立ての順の表と文書の段に、タスクへそのまま渡せない穴が在る

> 今の形: `BodySystems` の口は、知らせ（`LayerNotice`）・印 `BUSY_UPDATE_RUNNING`・`ghost_switch::yield_auto_update` で組む。中身は `design.md` が正本。

- **懸念**: 「どの段も、終えた時点で組み立てと既存のテストが通る」「段 1・2・3 は触るファイルが重ならない」という 2 つの約束が、次の所で実物と合わない。
  - 段 3 は、`BodySystems` の新しい口を「何もしない関数」に結ぶと書く。同じ段で、2 つの切替の入口は問いを `update_blocks` へ付け替える（File Structure Plan の `shell_balloon_switch.rs`・`ghost_switch_entry.rs`。この 2 ファイルを触る段はほかに無い）。`update_blocks` が偽を返すと、段 3 から段 9 までの間、更新中の切替が断られなくなる。`crates/areka/src/session_tests/shell_balloon_switch_tests.rs` の `refusals_in_order_leave_one_warning_each_and_send_nothing` は、本番の口の束 `BODY_SYSTEMS` と走っている窓口を据えて `SkinVerdict::Updating` を判定するので、赤になる見込みである。`crates/areka-session/src/body_systems_tests.rs` の `update_busy` を数える判定も、同じ段で書き換えないと赤になる。
  - 段 1 は「触る境界」を `crates/areka-update/` とし、呼び手は `worker.rs` を型に合わせるだけと書く。`Progress::CommitBegin` と `UpdateOutcome::Stopped` を足すと、`update/refs.rs` の `progress_events`・`complete_refs` と `update/procedure.rs` の `run_target` の網羅の `match` も直さないと組み立たない。`crates/areka-update/src/lib.rs` の文書の例（`run` の呼び方）も同じ段で直す。
  - 段 2 と段 3 は、どちらも `crates/areka/src/main.rs` を触る（設定の起動の読みと `BODY_SYSTEMS`）。段 1 が触る `worker.rs`・`procedure.rs`・`refs.rs` は、段 4 が動かすファイルである（段 4 の前提は「なし」と書いてある）。段 7 のファイルの一覧に `update/mod.rs` が無い（`SummaryKind` と `UpdateOrder::ghost_folder` を外す所）。段 9 の前提に段 8 が無い（要件 9.6 は自動更新の対象に紐づくバルーンを含む）。
  - 1 ファイル 1,000 行の目安はテストファイルにも当たる（`structure.md`）。書き足す `update/worker_tests.rs` は今 974 行、`settings/apply_tests.rs` は今 934 行である。分け方が File Structure Plan に無い。
  - 文書の段（段 10）に中身が無い。対応表は要件 7.4〜7.10 を部品「Docs」に当てるが、Components and Interfaces に Docs の節が無い。`doc/compat-architecture.md` §8 の「更新の進捗の知らせの返事どうしの台詞の置き換え」の行（367 行目）は「areka は再生の終わりを待ってから次を送ることはしない」と書いており、新しい流れと逆である。この行は、要件 7.4 が挙げる 3 行にも design.md にも無い。
- **影響**: この spec は文書だけのウェーブで、実装は後で別のセッションが Windows で行う。段の表がそのままタスクの前提と並行の印になるので、表の誤りは、赤いテストとファイルの取り合いとして実装の時に出る。文書の行が残ると、次の作業（`update-check-options`）が古い決まりを読む。
- **提案**: ⑴ 段 3 では `update_blocks` を足した時点で `update::desk::is_busy` に結ぶ（または入口の付け替えを段 9 へ移す）。⑵ 段 1 の「触る境界」に `update/{refs, procedure}.rs` と `lib.rs` の文書の例を足す。⑶ 並べて進められる段を、触るファイルから数え直す（段 2 と段 3 の `main.rs`・段 1 と段 4 の順・段 7 の `mod.rs`・段 9 の前提）。⑷ `worker_tests.rs` と `apply_tests.rs` の分け方を File Structure Plan に足す。⑸ Components and Interfaces に Docs の節を足し、書き換える行・台帳の行・説明の章を名指しする。「返事どうしの台詞の置き換え」の行を、書き換える行に加える。要件 7.4 の文にもこの行を足すかは、討議で決める。
- **要件**: 8.7・8.8・7.4・7.5・7.6・7.10、`structure.md` の 1 ファイル 1,000 行の目安
- **根拠**: design.md「組み立ての順（タスクの段）」の表と前書き・「File Structure Plan」・「Requirements Traceability」の 7.4〜7.10 の行・「Components and Interfaces」の表

## 設計の良い点

- **更新の読み直しを、読み直しの窓口の道に乗せたこと**。コードと合っていた。`reload.rs` の `start_switch` は席の今のゴーストから切替先を組むので、引数で起こしたゴーストも通る（要件 3.20）。窓口自身の予約なら `carries_shell_state` が真になり、面が出し直される（要件 5.1）。`reload::on_switch_end` は席と終わり方を持って全部の出口で呼ばれるので、席を運ばない今の口の弱点も消える。kanade の起動は、`OnUpdateComplete` の台詞を再生中として持ったまま定常へ入り、その後で定常を知らせる（`boot.rs` の `to_baseware_version` と `BootVersion` の腕）。読み直した後の締めの待ち（要件 2.7）は、kanade を変えずに働く。
- **順を決める所を 1 本の直列の手続きに保ったこと**。待ちも読み直しも「口を呼んで答えを待つ」1 行になり、偽の口のテスト一式を引き継げる。門の書く段へ入る合図（`CommitBegin`）は、門の「閉じた」と同じ鍵の下で判定される（`exit_wait.rs` の `enter_write`）ので、門が閉じた後に置き換えを始めることは無い。確かめていない点を「確かめていないこと」に分けて書いてあり、見込みと事実が混ざっていない。

## 最終の判定

- **判定**: GO（条件つき）
- **理由**: 層の向き（`areka` → `areka-session` → ほか・`areka-update` は独り立ち）は守られ、全 118 基準に受け持ちが在る。指摘は、分かれ目の決めと表の直しで済む。
- **次にすること**:
  1. 設計の討議で、指摘 1〜3 と、design.md の Open Questions 1〜10 を決める。
  2. 決めた内容を design.md に書き足す（Flow 2 の表・`update_blocks` の型と呼ぶ所・組み立ての順の表・Docs の節）。要件の文を直す場合（2.11・2.12・7.1・7.4・9.20）は requirements.md も合わせる。
  3. その後で `/kiro-spec-tasks network-update-canon-order` へ進む。

## 設計の討議へ渡すほかの論点

1. **要件 7.1 と記録の食い違い**（design.md の Open Questions 1）。要件は 6 つの終わり方を記録に残すと書くが、設計の `update_wait` は 4 つと `scripted` だけを残す。要件の文を直すか、設計を直すかを決めないと、要件を満たさないまま実装へ進む。
2. **再生の待ちの列についての見込みが、コードと合わない**。design.md「持ち越し項目への答え」と research.md 13.2 は「列の先頭は切れ目の見極めより前に始まる」と書く。実物は、切れ目の見張りが在る間は列を始めない（`crates/areka-kanade/src/schedule/post_settle.rs:68` の `state.talk_gap.is_some()`）。更新が待っている間、外からの台本（SSTP の `nobreak`・SHIORI4 の post）は始まらず、先に切れ目が `Reached` になる。その後で始まった台本は、更新の次のイベントの台詞に置き換わりうる。要件 2.4 の文には反しないが、見込みの文を直す。
3. **見張りを取られた後の扱い**（Open Questions 2）。`Unwatched` の後は要求の残りで待たないので、台詞は今と同じに置き換わる（要件 2.1 を満たさない場合が残る）。更新が相手の見張りを奪うと、`\![reload,shiori]` は `reload_failed(kanade_gone)` の `error!` を残す（`reload.rs:222`）。理由の語が実際と合わない。
4. **取りやめた自動更新が、次の手の更新を待たせる長さ**（Open Questions 6）。設計は取得 1 件の時間切れを挙げるが、背景スレッドが最初に行う起動の台詞の待ち（`wait_gap`・上限なし）も同じに待たせる。選択肢で止まった台詞の間にメニューの「ネットワーク更新」を選ぶと、選ぶまで更新が始まらない。
5. **自動更新での写し**。`prepare_target` は対象を扱う直前に同梱のシェル・バルーンを書ける置き場へ写す。自動更新では、差分の有無が分かる前（差分 0 件・取りやめた場合を含む）に写すことになる。要件 6.8・10.9 の文どおりだが、「確かめるだけで写す」でよいかを確かめる。
6. **交代モード**（Open Questions 7・確かめていないこと 3）。進行役は `update_busy` が真の間、表示の切り替えを止める（`ghost_swap/director.rs` の `blocked`）。`AutoProbing` の間も真なので、差分を確かめている間（つながらない PC では取得の時間切れまで）番が替わらない。
7. **`DeskAsk` の型**。今は `Clone`・`PartialEq`・`Eq` を持ち（`worker.rs:48`）、窓口は `==` で比べ、テストも値で比べる。返信端を載せるとこの 3 つは持てない。段 7 の書き換えに入れる。
8. **初回の起動の記録が無いゴースト**（要件 5.4）。`reload_ghost` は `Done`（送り済み）を返すが、実際に届くのは `OnFirstBoot` である。手続きの記録が「`OnUpdateComplete` を送った」と残らないようにする。
9. **記録の量**。`update_wait` は待つ所ごとに `info!` を 1 件残す。ファイルが 100 件なら対象 1 つで 100 件を超え、`get_log` の履歴（`update` の種別）を押し出す。水準を `debug!` にするか、履歴の上限と合わせて確かめる。
10. **網羅台帳の備考**。`OnUpdateCheck*` の 4 行は「エンジンに途中で止める口が無いため α 後へ回した」と書く（`doc/ukadoc-coverage/ledger/shiori.toml` の 6628 行目ほか）。段 1 で止める口が入ると、この文は古くなる。要件 7.5 の「流れが変わるイベントの行」に入れるかを決める。
11. **エンジンの記録の水準の欄**（Open Questions 4）。要件の Boundary Context の 1 文を超える。欄を足す代わりに、確かめる前の失敗の `error!` を呼び手へ移す案とも比べる。

## コードと突き合わせた設計の主張

| 設計の主張 | 結果 | 根拠 |
|---|---|---|
| イベントの返事が届いた時点で、返った台本は kanade の「再生中」に入っている | 合う | `areka-kanade/src/actor.rs` は、往復と応答の入れ直しを終えてから返事を送る |
| 印なしの `AwaitTalkGap` は、再生中の台詞が無ければその場で `Reached` を返す | 合う | `schedule/talk_gap.rs` の `begin`・`decide` |
| 見張りは 1 つで、後の依頼が前の返信端を捨てる | 合う | `actor.rs` の `hold_gap_reply` |
| 読み直した後のゴーストは、定常の知らせの時点で `OnUpdateComplete` の台詞を再生中として持つ | 合う | `schedule/boot.rs` の `to_baseware_version`・`BootVersion` → `Steady { talk }` |
| `OnUpdateComplete` に返事が無くても `OnBoot` へ続けない | 合う | `schedule/boot.rs` の `BootType` の腕 |
| 「終了が始まった」は門で分かる | 一部だけ合う | 指摘 1 |
| 門が閉じた後は書く段へ入れない | 合う | `areka-session/src/exit_wait.rs` の `enter_write` |
| 作業場所の残りは次の走行が消す | 合う | `areka-update/src/work.rs` の `WorkArea::create`。消すのは、次の走行に差分が在るときである |
| 再生の待ちの列の先頭は、切れ目の見極めより前に始まる | 合わない | ほかの論点 2 |
| 切替の入口は `World` を書き換えられない | 合わない | 指摘 2 の ⑶ |
| 更新の読み直しで、台本と MCP だけが受ける断り（更新中・インストール中）は掛からない | 合う | `reload.rs` の `overlap_or_context` |
| 起動の鎖の段 3・4 は、入力だけで決まり切り出せる | 合う | `boot_resolve.rs` の `resolve_balloon` |
| バルーンの読み直しの後で、席の決めのフォルダを session の側で替えられる | 合う見込み | `areka-runtime/src/frame/switch.rs` の `finish_balloon` が session の口 `reload_skin_applied` を呼ぶ |
| 記憶の口 `Kvs` を背景スレッドから呼べる | 合う見込み | `Kvs` は複製でき、`write_queue.rs` の仕事が別のスレッドで `put` を呼んでいる。番人が止まっていれば `Failed(Stopped)` が返る |
| `desk.rs` は 600 行前後になる | 合う見込み | 今 839 行。対象の解決が約 135 行、読み直しと後送りが約 200 行出る |

## 要件の網羅

- 118 基準（要件 1〜10）は、すべて「Requirements Traceability」の表に載っている（機械的に数えた）。
- 部品の節の「Requirements」の行に 1 度も現れない基準は 23 個在る。6.1・6.2・6.6（部品を持たない「変えないこと」）、7.4〜7.10（部品「Docs」・節が無い）、8.1〜8.13（「Testing Strategy」）である。7.4〜7.10 は指摘 3 に入れた。
- 要件の文と設計が食い違う基準は、2.11（指摘 1）・9.20（指摘 2）・7.1（ほかの論点 1）の 3 つである。

## この検証で確かめていないこと

- 組み立てとテストは走らせていない。型と関数の名前が設計の案のとおりに組めるかは見ていない。
- 交代モードの門が更新のイベントの台詞を持つ場合の運行は、`ghost_swap/board.rs` の `admit` と `director.rs` を読んだだけである。
- SSP の動きは測っていない。正典の文は、requirements.md が引いた原文で読んだ。
- `GhostSession` を組む 3 か所（design.md の「確かめていないこと」4）と、設定の窓がページ 3 つを描けるか（同 6）は、設計と同じく見ていない。
