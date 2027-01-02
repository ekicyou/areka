# 設計の検証: double-boot-guard

- 日付: 2026-12-23
- 対象: `design.md`（`76ae8ed`）・`requirements.md`（承認済み）・`research.md`
- 進め方: `kiro-validate-design` の手順（分析 → 重大な指摘 → 良い点 → GO／NO-GO）。対話なしで判定まで出した。
- 確かめ方: Linux でコードと文書を読んで突き合わせた。ビルドもテストも走らせていない。Windows の動きは 1 つも確かめていない。
- パスの省略: `session/`＝`crates/areka-session/src/`、`areka/`＝`crates/areka/src/`、`kanade/`＝`crates/areka-kanade/src/`

## 設計の検証の要約

見張りと待ちの判断を World と Win32 から離し、受けた頼みを今ある入口へ渡す設計は、今の crate の分け方と依存の向きに合う。要件 1〜10 の全項目に部品かテストが結び付き、名指しされた関数・行の位置・終了の入口も実物と合う。重大な指摘は 3 件ある。どれも骨組みを変えずに直せる。

## 重大な指摘（3 件）

### 🔴 重大な指摘 1: 固まった 1 つ目にも「受け取った」と答えるので、利用者には何も起きない

- **懸念**: 受け口のスレッドは、UI のスレッドが動いているかを見ずに `Accepted` を答える。1 つ目の UI が固まっていても、2 つ目は終了コード 0 で黙って終わる。
- **影響**: 6.3 の「答えが無ければ 10 秒」と 6.5 の告知は、固まった areka ではほぼ働かない。「議論で決めたこと」の 4 は、固まった areka を待つ時間を理由に 10 秒を選んでいる。何度起こしても窓も告知も出ず、この spec が無くしたい「何も起きないように見える」形が残る。
- **提案**: 箱に「UI が 1 回でも頼みを取り出しに来たか」を持たせる。来る前（起動の途中）は、今の設計どおりすぐ `Accepted` を答える（6.1）。来た後は、列に入れてから UI が取り出すのを約 1.5 秒まで待つ。取り出されたら `Accepted` を答える。取り出されなければ、同じ錠の中で列と番号の覚えから外し、答えずに切る。2 つ目は「答えなし」として送り直し、10 秒で告知する。`inbox_tests` と `door_tests` に、取り出されない筋書きを足す。採らないなら、固まった areka では告知が出ないことを「残るリスク」に書き、開発者の承認を得る。
- **追跡**: 要件 6.3・6.5・6.1、「議論で決めたこと」の 4
- **根拠**: design.md「1 つの接続」の 5・6、「Inbox」、「決め事」の表の「受け渡し」

### 🔴 重大な指摘 2: 別の席の定常到達を「待ち終わり」と数え、起動の途中に受けた `--ghost` が失われる

> 今の形: `BodySystems` は無い。上の層へは知らせ `LayerNotice`・印・`ScriptCueSinks` への登録で伝える（`structure.md`）。定常の知らせは `LayerNotice::SeatSteady`。

- **懸念**: 「定常を待つ」は、プロセスで最初の `on_steady` を 1 回見たら終わる。`BodySystems::on_steady` は `fn(&mut World)` で、どの席が定常に入ったかを渡さない（`session/body_systems.rs` 30 行目、`session/ghost_switch_notice.rs` 173 行目）。起動では、前回の並びの残りのゴーストも `boot_restored` が続けて起こす（`main.rs` の 265 行目の後）。
- **影響**: 2 体目の SHIORI が先に読み終わると、先頭の席はまだ定常でない。そこから呼ぶと `talk_gap::begin` が `NotSteady` を返し（`kanade/schedule/talk_gap.rs` の `begin`）、`ghost_call_cancelled` を残して取りやめになる。2 つ目はもう終了コード 0 で終わっているので、頼んだゴーストは来ない。前回 2 体以上で終えた利用者に起きる。
- **提案**: 定常に入ったかを席ごとに持つ。`on_notice` の `KanadeNotice::Steady` の腕は席を知っているので、そこで席の entity に印を付け、その席でゴーストを起こし直すときに外す。進め役は、呼び手に選んだ席の印を見る。印を `areka-session` に置けば、`BodySystems` の形は変わらない。`desk_tests` に「2 体目だけが先に定常に入る」筋書きを足す。
- **追跡**: 要件 6.1・3.2
- **根拠**: design.md「頼みを扱う順」の「定常を待つ」、「HandoffDesk」の `steady_seen`

### 🔴 重大な指摘 3: 背景で降ろし中の席を待ちきれなかったときも、見張りを放してしまう

- **懸念**: 放すかどうかは `closing.wait` の答えだけで決まる。1 体だけを終わらせた席は `SeatReaper` の背景のスレッドが降ろし、`wait_reaping` が 3 秒で打ち切る（`seat_down_cut`・`session/seat_reaper.rs` の `wait`）。このスレッドは `exit_wait` の門に載っていないので、打ち切っても `closing.wait` は「書き終えた」になる。
- **影響**: 降ろす途中のゴーストの実行系は、記憶の書き出しをまだ終えていないことがある。SHIORI の unload は 30 秒まで待つので、3 秒は超えうる。放した後に告知の画面が出ていると、プロセスは残り、次の areka と同じ記憶を同時に書く。6.6 の「記憶の書き込みを終えるまで手放さない」に反する。
- **提案**: `wait_reaping` の答えに、打ち切った席があるかを足す（今は名簿を書けなかった失敗だけを返す）。`closing.wait` の答えと合わせ、どちらかが待ちきれなければ `keep_until_exit` へ進む。`session_end.rs` の呼び手は足した値を使わない。`wait_reaping` を直に呼ぶのは `main.rs` と `session_end.rs` だけなので、今あるテストは直さずに済む。`hold_tests` に筋書きを足す。
- **追跡**: 要件 6.6・6.7
- **根拠**: design.md「終了と、見張りを放す順」の 1・2、「決め事」の表の「書き終わりを待ちきれなかったとき」

## 小さな指摘（明らかな直しの候補）

1. **1 つ目が落ちた直後に、次の areka が受け口を作れないことがある**。`open_door` は 1 回だけ試し、失敗すれば error を残して口なしで動き続ける。落ちたときと `keep_until_exit` のときは、OS がミューテックスとパイプを片付ける順をこの設計では決められない。ミューテックスが先に空くと、`FILE_FLAG_FIRST_PIPE_INSTANCE` が `ERROR_ACCESS_DENIED` を返す（順は未検証）。
   - 直し: 受け口のスレッドの中で、2 秒ほど作り直しを試してから `boot_door_unavailable` を残す。「最初の測り」の W1 で、`crash` の直後にパイプも作れるかを見る。
2. **「終わる途中」への切り替えの 4 か所に、席が減って残りが全部止まりかけになる道が無い**。A が開いていて B が別れの台詞の間に、A が台本の `\-` で止まると、`take_down_seat` が A を降ろし、残りは止まりかけの B だけになる（`session/seat_closing.rs` の `on_seat_stopped`）。進め役の系が次の刻みで直すまで、箱は「受ける」のままである。この間の頼みは、受け取ったと答えた後に捨てられる。
   - 直し: `take_down_seat` で席を外した後にも `sync_door` を呼び、表を 5 か所にする。
3. **捨てた頼みの番号に「受け取った」と答える**。「覚えた番号は、閉じた後でも『受け取った』と答える」ので、2 つ目が答えを読めないうちに 1 つ目が終わり始めて頼みを捨てると、送り直した 2 つ目は `Accepted` を読んで終わる。頼みは誰も扱わない。
   - 直し: 扱わずに捨てた頼みは番号の覚えから外し、`Closing` を答える。2 つ目は見張りが空くのを待ち、自分で起動して扱う（6.4）。`maybe_accepted` を `Closing` で下ろす決まりとも合う。
4. **待ちを進める刻みを誰が起こすかが書かれていない**。刻みの門が有効だと、旗の無い画面更新では刻みを省く（`wintf` の `ecs/world/tick_waker.rs` の冒頭）。進め役の `Input` の系がインストールの `drain` より先に走ると、`OrderEnds` を次の刻みまで見つけない。定常到達は `Update` の段で届くので、これも同じである。頼みは失われないが、心拍まで遅れうる。
   - 直し: 系を `install::desk::drain` の後に置く。定常到達で先頭の `Work` が進めるようになったら `TickWaker` で起こす。
5. **交代モードで表示中の席が止まりかけのとき、隠れた席が「先頭」になる**。`front_seat` は「表示中の席、無ければ最も先に起きた席」なので、隠れた席を返しうる。その席からの `request_ghost_call` は `NotDisplayed` で断られ（`session/ghost_call.rs` の `refuse_hidden`）、頼みは warn だけで終わる。要件の語の定めでも、交代モードの先頭は表示中のゴーストだけである。
   - 直し: 交代モードが入の間は隠れた席を返さず、次のゴーストが表示されるまで待つ。`boot_handoff_tests` に 1 件足す。
6. **`install-package-type` が先に着地したときの `ends` の扱いが 1 か所抜けている**。設計は「`ends` を読むのは `judge_call_ghost` と `sources_to_delete` だけ」と書くが、`boot_request_install_done` も「NAR ごとの終わり方の語」を載せる。
   - 直し: 記録には今の `end_word`（`areka/install/startup.rs`）を使うと書く。`ArchiveEnd::Package` が増えたときの語は、その 1 か所で決まる。
7. **`Shut` のときの答えが書かれていない**。`Phase` は 3 つあるが、`is_closing` が `Shut` を含むか、`begin_close` の後から `let_go` までの受け口が何と答えるかが読み取れない。版が違う頼みの扱いも `is_closing` に依る。
   - 直し: 「`Shut` も `Closing` と答える。`is_closing` は両方で真」と書き、`door_tests` に足す。

## 良い点

- **頼みを失わない決まりが、作りで守られている**。「受けるか」の判定と列への追加を同じ錠の中で行い、終了の受け付けと同じスレッドで切り替える。上の指摘を除けば、残る隙間は 5.4 の節に起きる条件まで書いてある。
- **確かめられる単位に分かれている**。OS と時計を `EntryPorts` と `Connection` の裏に置くので、待ちの状態機械も接続の失敗も、2 つのプロセスを起こさずに試せる（10.2）。測りの表は、外れたときに直す所を 1 つずつ示している。

## 判定

**GO（条件つき）**

根拠: 今の作りとの食い違いは無く、実装の道筋も見える。重大な指摘の 3 件は、箱の状態 1 つ・席の印 1 つ・放す条件 1 つを足せば閉じ、部品の分け方・頼みの形・依存の向きは変わらない。3 件とも、タスクを作る前に `design.md` へ入れる。

次にすること:
1. 設計の話し合いで、重大な指摘 1〜3 と「未決」の 3 つを決める。指摘 1 は要件 6.3 の読み方に触れるので、開発者に聞く。
2. 小さな指摘 1〜7 を `design.md` に反映する。
3. `/kiro-spec-tasks double-boot-guard` を実行する。W10 の測りは、ほかの実装より先に置く。

## 実物との突き合わせ

> 今の形: `body_systems_tests` は無い。

| 設計の主張 | 確かめた物 | 結果 |
|---|---|---|
| `main` の並びと行（143・144・168・185・198・265・282） | `areka/main.rs` | 合う。`--help` と `--offline-dump` は、どちらも 143 行目より前で終わる |
| 告知を出す所は、起動の途中の 4 か所と `tell_at_close` | 同じファイルの 171・177・249・273・369 | 合う。`WinApp` を作れない道は告知を出さず `?` で抜け、`Drop` が放す |
| 終わりの入口は 4 つの関数で足りる | `quit_app`・`begin_app_ending`・`begin_close` の全検索 | ほぼ合う。SHIORI の失敗・最後の席の止まり・記憶を書けない・自動終了・強制退避は、どれも `quit_app` を通る。OS のセッションの終了は `begin_app_ending` を通り、同じ関数の中で `begin_close` も呼ぶ。漏れは小さな指摘 2 の 1 つ |
| `begin_close` に登記した片付けが、2 つの終わり方の両方で動く | `session/exit_wait.rs`・`session/session_end.rs` | 合う |
| 記憶の書き込みは `closing.wait` で終わる | `main.rs`・`seat_reaper.rs`・`areka/write_queue.rs` | 一部違う（重大な指摘 3）。`write_queue` の仕事は席の書き手を通すと読んだ。席が降りた後の動きまでは追っていない |
| MCP は `Drop` で畳み、上限は 2 秒 | `crates/areka-mcp/src/server.rs` の `SHUTDOWN_WAIT` | 合う |
| 依頼の終わりの結果を捨てている | `areka/install/worker.rs` の `spawn_worker` | 合う。`DeskAsk::OrderDone` は中身を持たない |
| `InstallOrigin` に値を足しても今の道は変わらない | `remove_downloaded`・`install_orders` | 合う。どちらも `==` か `!=` で比べる。新しい値は「台本」にも「起動の引数」にも当たらない |
| 利用条件の画面は UI を塞がない | `worker.rs` の `ask_terms` | 合う。背景のスレッドで出す |
| 名前の探し方は起動と同じ関数で済む | `session/ghost_switch_entry.rs` の `resolve_switch_target`、`session/boot_config.rs` の `point_ghost` | 合う。`pub(crate)` なので、`boot_handoff.rs` を `areka-session` に置く形で呼べる |
| `BandOp::Raise` は奥の窓から当て、並びを残す | `crates/wintf/src/ecs/window/window_band.rs` | 合う。指令は積んだ順に当たり、順位は指令ごとに測り直す |
| 依存の向き | `crates/areka-session/Cargo.toml` | 合う。要る crate はもう依存に在り、`areka-session` は本体を知らない |
| 今ある見張りのテスト | 同期の送信・束縛の公開・`readonly_body_tests`・`session_end_deadline_body_tests`・`body_systems_tests`・`main_winapp_log_tests` | 読んだ範囲では、どれも変えずに通る見込み。パイプの道は同期の送信の表に触れない |
| 1,000 行を超えるファイルは出ない | 今の行数（`desk.rs` 795・`main.rs` 726・`parse.rs` 709 ほか） | 今の行数は表と合う |
| `msix-app-identity` と合う | 同 `design.md` 658・682 行目 | 合う。並びのテストは、間に見張りが入っても通る |
| `ghost-uuid` と合う | 同 `design.md` 392・512 行目 | 合う。UUID は `resolve_switch_target` の `Name` の枝で読まれる |
| `install-package-type` と合う | 同 `design.md` 402・406 行目 | 合う。`sources_to_delete` に出どころの引数が増える。小さな指摘 6 だけが残る |
| `ondestroy-on-exit` と合う | 同 `design.md` 508 行目 | 合う。終了が延びることは「残るリスク」に書いてある |
