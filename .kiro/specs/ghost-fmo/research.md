# ギャップ分析: ghost-fmo

> 2026-12-23。作業木 `4a31007` のソース（`crates/` の最後の変更は `7bf38fb`）と、まだ実装の無い上流の設計を読んだ。Linux なので、Windows の組み立て・テスト・SSP の測りはどれも動かしていない。「見込み」と書いた所は確かめていない。
>
> パスの省略: `session/`＝`crates/areka-session/src/`、`kanade/`＝`crates/areka-kanade/src/`、`cli/`＝`crates/areka/src/cli/`、`client/`＝`crates/areka-shiori-client/src/`。

## 1. 要点

- **材料はほぼ在る。** スコープ → 窓の番号の表は `session/ghost_session_scope_rect.rs` に在り、変わったときだけ組み直される。足りないのは、共有メモリの書き手・中身の組み立てと読み直し・`hwnd` を送る道・サーフェスの変化の拾い方・終わりの片付けである。
- **要件どうしがぶつかる所が 1 つ在る。** `hwnd` は起動が済むまで送れない（5.5）のに、FMO へは窓ができた時に足し（1.2）、しかも `hwnd` の後に書く（5.4）。窓は起動の途中にできるので、3 つを同時には満たせない。「今の SHIORI に `hwnd` を伝え終えた席だけを載せる」に揃えると解ける（6 章の議題 1）。
- **SHIORI だけの読み直しに、要件 5.4 が防げない競り合いが在る。** 窓の番号が変わらないので FMO の中身も変わらず、`hwnd` の前に読んだ辞書は自分自身を相手に残し続ける（4.1）。
- **`hwnd` を送ると、今は眠っている輪が起きうる。** YAYA の `GET_PROPERTY` は自分の窓へ Direct SSTP を同期に送る。OS のセッションの終了で UI スレッドが SHIORI を待つ間に呼ばれると互いに待つ（4.4）。
- 推す形は案 C（中身は純粋な関数・OS の口は `session/fmo/`・書くのは専用のスレッド・`hwnd` は kanade の `lineup` と同じ形）。規模は L（16〜18 タスク）、リスクは中〜高。リスクの大半は、SSP の書き方が分かっていないことにある。

## 2. 今のコードで分かったこと

### 2.1 窓の番号をいつ知るか

> 今の形: `quit_app`・`close_windows_for_restart` は `areka-runtime/src/app_exit.rs`、`FirstExit` は `areka-interface/src/exit.rs`。

| 問い | 答え | 場所 |
|---|---|---|
| どこに在るか | 席の entity の部品 `ScopeRectWiring` の `ScopeWindowTable`（スコープ → キャラクターとバルーンの `WindowKey(isize)`）。HWND の値だけを持つので、スレッドをまたげる | `session/ghost_session_scope_rect.rs:23`・`:57`・`:91` |
| いつ組み直すか | `sync_scope_window_table`（`FrameFinalize`）。`GhostWindows` の変化か `WindowHandle` の付け外しが在ったときだけ組み、違うときだけ差し替える。`FrameFinalize` に `register` 1 か所で載る | 同 `:156`・`:197` |
| 差し替えた後に知らせるか | 知らせない。`debug!(scope_rect_table_updated)` だけである。ここに口を足せる | 同 `:185` |
| 実行系を組み直したとき | `wire` が表を作り直す（SHIORI だけの読み直しもここを通る。窓は同じなので値も同じ） | `session/ghost_session_runtime.rs:52` |
| 窓ができる時 | 投函した閉包が次の `Input` で entity を作り、`UISetup` の `create_windows` が HWND を作る。同じ tick の `FrameFinalize` で表に載る。その席の全スコープが 1 度に載る見込み | `session/ghost_session.rs` の `commit_ghost_windows`、`crates/wintf/src/ecs/world/mod.rs:229` |
| スコープの増減 | `add_scope_windows`・`remove_scope_windows` が `GhostWindows` を変えるので、表も直る | `crates/areka-placement/src/scope_add.rs:75`・`:263` |
| シェル・バルーンの切り替え | 窓は作り直さない。スコープの集まりの差分だけを足し引きする。**集まりが同じなら番号は変わらない** | `crates/areka-runtime/src/frame/scope_add.rs:1` |
| ゴーストの切り替え・読み直し | 窓を閉じて作り直すので番号が変わる | `session/app_exit.rs` の `close_windows_for_restart` |
| 交代モードで隠れた席 | `WindowHidden` を付けるだけで HWND は残る | `session/ghost_swap/windows.rs` の `sync_seat` |

**`OnBoot` は窓より前に出うる。**`main` は `boot_first_ghost` で kanade を起こし（`crates/areka-ghost/src/runtime.rs:830` が `KanadeMsg::Boot` を送る）、その後で `commit_ghost_windows` を呼び、`app.run()` に入ってから窓ができる（`crates/areka/src/main.rs:265`〜`282`）。SHIORI の答えが遅ければ、逆に窓が先になる。どちらの順も起きる。

### 2.2 サーフェスの変化の拾い方

- `ShownSurfaces`（`currentghost-property-others` の設計 515〜545 行）は、読む口 `surface(scope)` だけを持つ。変化を知らせる口は無い。
- 表は台本のスレッドが合図を送る直前に直す。その後 seriko が表示の指令を UI へ送り、受け口 `crates/areka-runtime/src/adapter.rs` が起床の旗を立てる（旗の生産者の表は `crates/areka/src/tick_gate_config_producers_tests.rs:71`）。このため、**サーフェスが変われば tick が 1 回は回り、その時には表が新しい。**
- tick の門（`crates/wintf/src/ecs/world/tick_gate.rs:154`）は、旗・期限・心拍（30 回に 1 回）で回す。旗を立て忘れても心拍が拾う。
- したがって、`FrameFinalize` の系で席ごとに `surface(0)`・`surface(1)` を前の値と比べればよい。新しい起床も時計も要らない。費用は回った tick ごとに席 1 つあたり読みの鍵 2 回である。変化が無いときは文字列を組まない（`crates/areka/src/runtime_tests/alloc_idle_tests.rs` が、待機中の確保を見張る）。

### 2.3 kanade から `hwnd` を送る道

| 問い | 答え | 場所 |
|---|---|---|
| 今の汎用の入口で送れるか | `KanadeMsg::RaiseEvent` は許可の表に在る名前だけを通し、定常のほかでは捨てる。覚えて後で送る働きが無いので、5.5 を満たせない | `kanade/msg.rs:292` |
| 許可の表 | `ALLOWED_EVENT_IDS` に `hwnd` が無く、今送ると `event_id_not_allowed` で失敗し、ゴーストが故障で降りる。`ghost-communicate` が作る `kanade/schedule/events_allowed.rs` に 1 行足す | `kanade/actor.rs:769`・`kanade/schedule/events.rs:128` |
| 上流と並ぶか | `LineupState::settle` は「一括に往復が無いときだけ、末尾に 1 つ足す」。NOTIFY の答え（`Notified`）は `step` へ戻るので、`hwnd` は次の一括で送れる。2 つの控えが同時に在っても、1 つの知らせの処理の中で両方が出終わる。上流の不変条件「処理が終わって定常なら控えは空」は、控えが 2 つでも保てる | `kanade/schedule/mod.rs:707`、`ghost-communicate` の設計の LineupNotice |
| 順 | `hwnd` を `otherghostname` より先に出すと、辞書が一覧を読む前に自分の番号を知る。`settle` の中の順を決めておく | — |
| 起動の並びに入れるか | 起動は 1 つの知らせとして処理され、途中で受信箱を見ない。窓が起動より後になることも多い。起動の相を足すより、定常に入った時に送る方が確か。相の数も既存の並びも変わらず、5.8 を守れる | `kanade/actor.rs:380` 付近 |
| 2.x | `route` は `basewareversion` のほかの NOTIFY を `GET Sentence SHIORI/2.2` にする。足す行は無い | `client/shiori2.rs:100` |
| バイト値 1 | `clean_references` が除くのは CR・LF・NUL だけ（`LINE_BREAKERS`）。3.0・2.x・SHIORI4 の組み立ても値をそのまま書く。通る | `kanade/actor.rs:833`・`client/shiori3.rs:116`・`client/shiori4.rs:9` |
| 送れたことを UI が知る道 | 今は無い。`KanadeNotice`（`kanade/change.rs`）に 1 種足せば、送った後の tick で UI が受け取れる（`send_notice` が起床の口を呼ぶ） | `kanade/actor_stop.rs:116` |

SHIORI だけの読み直しは `rebuild_runtime_in_place`（`session/ghost_session_runtime.rs:78`）が実行系だけを作り直す。前の kanade が覚えていた番号は消えるので、**番号が変わらなくても、新しい kanade へ今の表を渡す**呼び出しが要る。`wire` の後か、`KanadeConfig` の欄で渡す。

### 2.4 終わりの道

> 今の形: `quit_app`・`close_windows_for_restart` は `areka-runtime/src/app_exit.rs`、`FirstExit` は `areka-interface/src/exit.rs`。消す頼みは `quit_app` からでなく `exit_wait::begin_close` から出す。中身は `design.md` が正本。

| 終わり方 | 窓と席 | FMO でいること |
|---|---|---|
| 1 体だけ終わる | `take_down_seat` → `unseat`（`session/seat_closing.rs:441`）。残りは `SeatReaper` が背景で降ろす | 上流の `ghost_lineup::changed(Left)` で組を消す。背景の降ろしを待たない |
| 最後の席・強制退避・煙の終了など | `quit_app`（`session/app_exit.rs:112`）が全部の窓を閉じて `run()` を戻す。`take_down_seat` は通らない | **`changed` も `FrameFinalize` も当てにできない。**`main` の `run()` の後で、明示して全部を消す |
| OS のセッションの終了 | `end_session_from`（`session/session_end.rs:91`）が窓の手続きの中で 3 秒の予算を使い、戻った直後に終わらされうる | この中で消す。tick はもう回らない |
| 異常終了・`taskkill /F` | 何も走らない | 残った組の片付け（3.5）に任せる |

- 置き場所: 消す頼みは `quit_app` の直後に送り、待つのは最後にする。ゴーストを降ろす待ちと並んで進む。OS の終了では `closing.wait` の隣で同じ予算の残りから待ち、ふつうの終わりでは `exit_wait` の後で待つ。待つ長さは新しい上限（500 ミリ秒ほど）と予算の残りの短い方がよい。
- `exit_wait::register_gate`（`session/exit_wait.rs:97`）は、書いていない仕事を捨てる口なので、最後に必ず書きたい FMO には合わない。予算の数え方だけを倣う。
- `KanadeNotice` で知らせを受ける形にしても、終わりの道では待たない。

### 2.5 窓に届く `WM_COPYDATA`

- wintf の配送表に無いので `None` になり、`DefWindowProcW` が 0 を返す（`crates/wintf/src/ecs/window_proc/mod.rs:113`）。受けた側は何もせず、すぐ戻る。**案 2 の前提は成り立つ。**
- 副作用として、表に無いメッセージは `FORCE` の旗を立て、tick を 1 回回す（`crates/wintf/src/ecs/world/tick_wake.rs:343`）。外のアプリが送り続けると待機中の CPU が上がる。`WM_COPYDATA` を「起こさない」表に足すかは、`direct-sstp` に任せてよい。
- YAYA の `DIRECTSSTP` は、相手が答えない窓なら空の文字列、失敗なら -1 を返す（yaya-docs）。`GET_PROPERTY` はどちらでも空を返す読みなので、辞書から見た値は変わらない見込みである。

### 2.6 起動オプション

- 表の `fmo-name` は `Arity::One`・`Kind::Unsupported`（`cli/parse.rs:99`）。短い形 `/f` と `-f` はもう読める。種類を足し、`StartupOptions`（`cli/mod.rs`）に `Option<String>` を足して、`main` が FMO の書き手を起こすときに渡す。`parse.rs` は 709 行で余りが在る。
- 値を読んだら `seen(&mut others, …)` にも入れる。`--offline-dump` と一緒のときに「効かせない」記録を出すためである。`--offline-dump` は FMO を作る前に終わるので、実害は無い。
- `--option readonly` は記憶とフォルダへの書き込みを止める旗で、FMO には触れない。要件にも書かれていない（7 章の問題 9）。
- 今の決めを固定しているテスト: `cli/parse_tests.rs:136`・`:139`〜`141`・`:303`〜`305`。3 つとも `unsupported("fmo-name")` を期待する。1 つは `--ssf` などへ書き換えないと、「扱わない名前」のテストの例が減る。

### 2.7 テストが利用者の FMO に触れない形

- `crates/real-run-kit/src/launch.rs` の `child_command` が、子へ渡す値を 1 か所で組む。ここで既定の `--fmo-name` を足せば、今在る実機の試験も全部が分かれる。並びを確かめるテスト（`launch_tests.rs:114` 付近）を一緒に直す。**要件 8.6 は「足すテスト」だけを指すので、今在る試験が漏れる**（7 章の問題 8）。
- `tools/perf/invoke-perf-run.ps1:848` も本物の areka を起こす。計測に FMO の書き込みを含めるかと合わせて、名前を渡す。
- 単体テストの多くは `register_systems` を通る。**書き手は `main` だけが起こし、World に資源が無ければ何もしない**形にしないと、`cargo test` が利用者の `Sakura` に書く。

### 2.8 倣える部品と守る決まり

| 部品 | 使い方 |
|---|---|
| `areka_actor::spawn_actor`（`crates/areka-actor/src/spawn.rs`） | 書き手のスレッド。名前を付ければ `crates/areka/src/thread_roles.rs` の写像が `actor:<名前>` で名簿に載せる。`ActorHandle::join` に期限は無いので、終わりは「済んだ」の線を `recv_timeout` で待ち、join しない（`session/seat_reaper.rs` の `wait` と同じ） |
| `crates/areka/src/write_queue.rs`・`session/log_file.rs:224` | 1 本のスレッドが順に書く先例 |
| 束縛 | `crates/tool-bindings/src/areka-session.txt` に足して作り直す。`cargo check` で使わない名前の警告が 0 になること。生成器は Linux でも動く見込みだが、確かめていない |
| `unsafe` | OS のファイル 1 つに集め、どのブロックにも `// SAFETY:` を書く。公開の口に束縛の型と `*mut c_void` を出さない（`bindings api guard`） |
| 1 ファイル 1,000 行 | `kanade/actor.rs` 988 行・`kanade/schedule/events.rs` 1,000 行・`session/reload.rs` 847 行・`runtime.rs` 891 行。kanade の 2 つは、上流が中身を移した後でないと足せない |

要る API: `CreateFileMappingW`・`MapViewOfFile`・`UnmapViewOfFile`・`CreateMutexW`・`ReleaseMutex`・`WaitForSingleObject`・`CloseHandle`・`WideCharToMultiByte`・`GetACP`・`GetWindowThreadProcessId`・`GetCurrentProcessId`（最後は `std::process::id` でよい）。`areka-session.txt` には今どれも無い。`CreateMutexW`・`WaitForSingleObject`・`CloseHandle` は `double-boot-guard` も足すので、後の側は合わせるだけになる。

- areka のマニフェスト（`crates/areka/areka.manifest`）は文字コードを UTF-8 に変えていない。`GetACP` は OS の既定を返すので、`Sakura` の側にそのまま使える。
- `encoding_rs` の Shift_JIS は、表せない文字を `&#…;` に置き換える。OS の `WideCharToMultiByte` は既定で `?` になる。要件 2.6 の「OS の既定の文字コード」には後者が合う。OS が UTF-8 を既定にしている PC（65001）では、置き換えの引数を渡せない点に注意する。
- 決定論のテスト（8.1）では、文字の変換を関数で受け取る。Shift_JIS の 2 バイト目は 0x40 以上なので、`.`・バイト値 1・CR・LF と取り違えない。よその組はバイトのまま扱い、文字に直さない。

## 3. 要件と資産の対応

| 要件 | 在るもの | 足りないもの |
|---|---|---|
| 1.1 | — | **Missing**: 共有メモリの口。**Constraint**: 起動の途中は組が 0 でも FMO を持つか（「出して動いている間」の始まり） |
| 1.2・1.3 | 窓の表・`ghost_lineup::lineup` | **Missing**: 差し替えの知らせ。**Constraint**: 5.4・5.5 とぶつかる |
| 1.4〜1.6 | 上流の `changed`（席が切り替えの途中なら `otherghostname` は配らないが、口は呼ばれる） | FMO は切り替えの途中でも前の組を消してよい。配らない条件の中に FMO の行を入れないこと |
| 1.7 | `quit_app`・`end_session_from`・`main` | **Missing**: 明示の片付けと、上限つきの待ち |
| 2.1〜2.5 | 名前は `GhostNames`（`crates/areka-parsers/src/package/model.rs:96`）、フォルダは `GhostSession::ghost_dir` | **Missing**: 組み立て。**Unknown**: キーの順と、値が無いときの SSP の書き方 |
| 2.6 | — | **Missing**: OS の文字コードへの変換 |
| 3.1〜3.6 | — | **Missing**: 中身の読み直し・入れ替え・再試行・残った組の判定 |
| 3.7 | — | **Unknown**: SSP が終わるときの動き。**areka だけでは約束できない**（4.3） |
| 4.1〜4.4 | — | **Missing** |
| 5.1〜5.8 | 上流の `LineupNotice` の形・線の層 | **Missing**: `kanade/schedule/` の新しい控え 1 つ・知らせ 1 種・許可の行 |
| 6.1〜6.4 | 表の行・短い形 | **Missing**: 種類・値の検査・渡す道 |
| 7.1〜7.4 | `tracing` | 同じ理由をくり返さない控え |
| 8.1〜8.7 | 偽の SHIORI・`real-run-kit` | **Unknown**: SSP の測り 7 件 |

## 4. 競り合いと落とし穴

### 4.1 YAYA の覚え書きと `hwnd` の順

`RefreshFMOTable` は、FMO の全文が前と同じなら何もせずに戻る（クローディアの `optional.dic` 150 行）。自分を除くのは作り直したときだけである（227 行）。

| 場面 | 起きること | 防ぎ方 |
|---|---|---|
| ふつうの起動 | 窓が先にでき、起動の途中に自分の組が載ると、`OnBoot` の辞書が自分入りの一覧を覚える | `hwnd` を伝え終えてから載せる |
| `hwnd` を kanade の受信箱へ入れただけで載せる | 受信箱に在る間に、先のイベントの辞書が FMO を読める。**要件 5.4 の「出す」を、投函ではなく「SHIORI の答えが返った」と読む必要が在る** | 送り終えた知らせを UI が受けてから書く |
| SHIORI だけの読み直し | 組は載ったまま、新しい辞書の番号は 0 に戻る。`hwnd` の前に読むと自分を覚え、`hwnd` の後も全文が同じなので直らない | 実行系を外す時に組を消し、伝え終えてから載せる。さらに識別 ID を読み込みごとに変えると、書き手のスレッドが途中の「消す」を省いても全文が変わる |
| 切り替え | 窓も番号も変わる | 上と同じ決まりで足りる |

### 4.2 2 つの書き手と、残った組

- **放棄された鍵**: 持ち主のスレッドが放さずに終わると、次の `WaitForSingleObject` は `WAIT_ABANDONED` を返し、所有権も移る。取れたとみなすが、中身は書きかけかもしれない。形を確かめてから書く。要件にはこの場合が無い。
- **鍵はスレッドが持つ**: 取る・書く・放すを、同じ書き手のスレッドで行う。
- **作るときの順**: 鍵を取る → FMO を作るか開く → 新しければ大きさの欄を書く。先に FMO を作ると、よそが大きさ 0 の中身を見る。
- **よそが作った直後の、全部 0 の FMO**: 正典の例は、鍵を使わない古いベースウェアを認めている。大きさの欄が 0 で本体も空なら「まだ書かれていない」であり、要件 3.6 の「読めない」に入れると、その回は書けない。後で書き直す決まりも 3.6 には無い。
- **動いていない areka の組（3.5）**: プロセスの番号だけで見ると、同じ番号を別のアプリが使ったときに「動いている」と誤る。窓の番号も持っているので、`GetWindowThreadProcessId(hwnd)` の答えが組のプロセスの番号と同じかで見る方が確かで、`OpenProcess` の権限も要らない。終わりの途中の areka は窓を先に失うので、先に消してしまうことが在るが、どのみち消す組なので害は無い。自分と同じプロセスの番号の組は、前の回の残りなので消してよい。
- **組が残る条件**: FMO は最後の取っ手が閉じると消える。残った組が問題になるのは、SSP かほかの areka が取っ手を持っているときだけである。
- **SSP の残った組**: 消さない（3.2 のとおり）。
- **書き方**: 本体 65,532 バイトを手元で組み、鍵の中で 1 度に写す。前の長い中身が終端の後ろに残らないよう、残りを 0 で埋める。中身が今と同じなら書かない。
- **鍵を取れない間の再試行（3.3）**: 書き手のスレッドの `recv_timeout` で待つ。UI の tick は使わない。例は 1 回 100 ミリ秒・間隔 1 秒。

### 4.3 SSP が後から起きる・先に終わる

- SSP が後から起きたとき、在る FMO を開くか、中身を 0 に戻すかは分からない。先に終わるとき、全体を空にするかも分からない。
- SSP が areka の組を消しても、OS はそれを知らせない。**要件 3.7 を守るには、areka が時々読み直すしかない。**書き手のスレッドが 5〜10 秒に 1 度読み、自分の組が無ければ書く形なら、UI の tick は起きない。ただし待機中もスレッドが起きる。SSP がよその組を残すと分かれば要らない。
- SSP と areka が互いに相手の組を消す場合は、書き合いが続く。測りの 2 でそう分かったら、要件のとおり止めて報告する。
- SSP が FMO の有無を二重起動の判定に使うかも分からない。使うなら、areka が動いている間 SSP が起動できなくなる。確かめていない事に足す。

### 4.4 `hwnd` を知った SHIORI が、自分の窓へ同期に送る

- クローディアと紺野ややめの辞書は `GET_PROPERTY`・`SET_PROPERTY` の中で `DIRECTSSTP(TOINT(SHIORI3FW.HWnd[0]), …)` を呼ぶ（`shiori3.dic` 1618・1687 行）。今は番号が 0 なので、送っても失敗する。`hwnd` を受けた後は、補助プロセスの SHIORI のスレッドから areka の UI スレッドの窓へ同期に送るようになる。
- ふだんは UI スレッドが空いているので、すぐ戻る。
- **窓が残ったまま UI スレッドが SHIORI を待つと、互いに待つ。**当たるのは OS のセッションの終了である。`quit_app` は entity を消すが、HWND を壊す `reconcile_window_registry` は `FrameFinalize` に在り（`crates/wintf/src/runtime/mod.rs:269`）、もう回らない。その後で `OnClose` を送って待つ（`session/session_end.rs` の `shutdown_all_seats`）。3 秒の見張りが補助プロセスを終わらせて切るが、そのゴーストは「きれいに終わらなかった」扱いになる。
- `session/session_end.rs` の doc コメントは、この輪を「理屈の上で残る唯一の輪」と書いている。実装の後は実際に起きうるので、コメントを直し、`session_end_sync_send_tests.rs` に倣ったテストを足す。終わりの始まりに `hwnd` を 0 で送り直せば断てるが、5.5 と 5.8 に触れる。
- ほかの道では起きない見込みである。ゴーストの切り替えと SHIORI だけの読み直しは、kanade が止まった知らせ（SHIORI を降ろした後に出る）を受けてから `switch_to` に入る（`session/ghost_switch_notice.rs:41`）ので、UI スレッドが待つ時に SHIORI はもう動いていない。ふつうの終わりは `run()` が窓を壊してから戻るので、送りは失敗してすぐ返る。

### 4.5 小さな食い違い

- **読まれ方**: 検体の辞書は、組をいったん `,` と `|` の区切りの文字列にする（195〜227 行）。名前に `,` か `|` が在ると、その相手だけ読み違える。SSP でも同じなので直さない。
- **名前の空いた組**: 本体側名の無いゴーストの組も載せると、クローディアの相手の一覧に空の名前が入り、それを選ぶと「誰もいませんわね。」になりうる。
- **名前つきの物は種類をまたいで名前を分け合う**: `Sakura` という FMO と同じ名前のイベントなどが在ると、開けずに `ERROR_INVALID_HANDLE` になる。4.3（要件）の「使えない」に入る。
- **`--fmo-name` の値**: `\` を含む名前は OS が断る。`Global\` で始まる名前は通るが、ふつうの権限では FMO を作れない。大文字と小文字は区別される。
- **番号の飛んだスコープ**: `\p[500]` だけを足すと、`hwnd` の Reference に 0 が 498 個並ぶ。上限は `MAX_WINDOW_SCOPE` で決まるので、そのままでよい。

## 5. 実装の案

| | 案 A: 今の部品を広げる | 案 B: 新しいクレート `areka-fmo` | 案 C: `session/fmo/` に新設し、上流の口につなぐ |
|---|---|---|---|
| 形 | `ghost_session_scope_rect.rs` と `ghost_lineup.rs` に書き込みを足し、UI スレッドで鍵を短く待つ | 組み立てと OS の口を独立させる | `session/fmo/` に `body.rs`（純粋: 組み立て・読み直し・入れ替え）・`win32.rs`（`unsafe` はここだけ）・`writer.rs`（スレッド・再試行）・`mod.rs`（席から材料を集める系と片付け）。`hwnd` は `kanade/schedule/windows.rs` |
| 良い点 | ファイルが少ない | 窓も席も知らないので、試験が軽い | 束縛・席・終わりの道がどれも同じクレートに在る。純粋な部分は Linux でも読める形になる |
| 悪い点 | 鍵の待ちが描画を止め、3.4 に反する。鍵の持ち主と再試行も扱いにくい | 束縛の指示書・公開の口の見張り・`structure.md`・依存の表が増える。使うのは `areka-session` だけ | `areka-session` がまた大きくなる |
| 規模・リスク | M・高 | L・中 | L・中 |

**推す案は C である。**組み立ての関数は値だけを受け取る形にする。後で `direct-sstp` が FMO を読むときに、クレートへ取り出せる。

案 C の流れ:

1. 窓の表が変わるか実行系が替わると、UI が kanade へ窓の番号と通し番号を送る。
2. kanade は最新だけを覚え、定常で `hwnd` を送り、答えの後に「この通し番号まで伝えた」と知らせる。
3. UI の系は、伝え終えた席だけを一覧に入れ、名前・サーフェス・窓の番号を集めて、前と違えば書き手へ渡す。
4. 書き手は溜まった頼みの最後だけを取り、FMO ごとに鍵を取って入れ替える。
5. 終わりは「全部消して閉じる」を渡し、上限まで待つ。

`hwnd` の往復が失敗すれば、ほかの NOTIFY と同じにゴーストが降りるので、組は載らない。`--option dontloadmodule` では空の SHIORI が答えるので、同じ道を通る見込みである。窓に結べなかったときの倒れ先（LogSink の起動）にも kanade と SHIORI は在る。ただし seriko が無く、サーフェスは -1 になる。

### 規模の見積もり

16〜18 タスク（測り 2・中身 3・OS の口と書き手 3・kanade 2・席の系と読み直し 2・終わりの片付け 1・`--fmo-name` と実機の試験の窓口 2・文書と実機の確かめ 2〜3）。定期の読み直し（議題 5）を入れると 1 増える。20 を超えないので、分けなくてよい。

- **努力**: L。スレッド 1 本・OS の新しい口・kanade の控え・席の系・終わりの 2 つの道に触る。
- **リスク**: 中〜高。SSP の書き方が仮の答えと違うと、分け合う形そのものが変わる。測りを先頭に置く。

## 6. 設計で決めること

1. **組を載せる条件**: 「今の SHIORI に `hwnd` を伝え終えた席」に揃える（推奨）。1.2・1.3・1.6・5.4 の文を直す。
2. **伝え終えたことの知らせ方**: `KanadeNotice` に 1 種足す（推奨）。kanade から書き手へ直に送る案は、書き手が席の材料を持たないので採りにくい。
3. **識別 ID の後ろ 8 桁**: 窓の番号か、読み込みごとに増える番号か。4.1 の競り合いを根から断つのは後者（推奨）。残った組の判定には `hwnd` の行の値を使う。
4. **残った組の見分け方**: `GetWindowThreadProcessId` で窓とプロセスの組を見る（推奨）か、`OpenProcess` か。
5. **組が消されたときの書き戻し**: 測りの 2 の結果で決める。SSP がよその組を残せば何もしない。残さなければ、書き手のスレッドで 5〜10 秒に 1 度読み直すか、開発者に報告して分け合う形を変える。
6. **放棄された鍵・全部 0 の FMO・読めない中身**: それぞれ、取れたとみなす・空とみなす・書かずに次の変化でもう一度見る（推奨）。
7. **待ちの長さ**: 鍵の 1 回の待ち・再試行の間・終わりの上限。例は 100 ミリ秒・1 秒・500 ミリ秒。
8. **サーフェスの拾い方**: `FrameFinalize` の比べ（推奨。上流の設計を変えない）か、`ShownSurfaces` に版の番号を足すか。
9. **`hwnd` と `otherghostname` の控えの順**: `hwnd` を先にする（推奨）。
10. **OS の終了のときの輪**（4.4）: 3 秒の見張りに任せるか、終わりの始まりに窓を先に壊すか。前者なら変えるのはコメントとテストだけである。
11. **よその組が多くて入りきらないとき、どの席から載せるか**: 起きた順（推奨）。

## 7. 要件の食い違いと足りない点

1. **1.2・1.3 と 5.4・5.5 がぶつかる。**直し: 1.2 を「本体側の窓ができ、`hwnd` を伝え終えたとき」に、1.3 に「伝え終えた後は」を足す。1.6 の除く相手に「`hwnd` を伝え終える前のゴースト」を足す。案 9 も同じに直す。
2. **5.4 の「出す」があいまい。**直し: 「SHIORI が `hwnd` を受け取り終えてから FMO に書く」。
3. **SHIORI だけの読み直しの競り合いが無い。**直し: 5.4 に「SHIORI を読み直す間は組を外し、`hwnd` を伝え終えてから、前と違う中身で載せる」を足す。2.4 の「SHIORI の状態の変化」とも合わせる。
4. **3.7 は areka だけでは約束できない。**直し: 「areka は、SSP の組を消さず、自分の組が消えていたら書き戻す。書き戻す時点は測りの後に決める」。
5. **3.6 に、まだ書かれていない FMO とやり直しが無い。**直し: 全部 0 の中身は空とみなす。読めないときも、次に書く時にもう一度見る。
6. **放棄された鍵が無い。**直し: 3.3 の隣に「持ち主が放さずに終わった鍵は取れたとみなし、3.6 の確かめをしてから書く」を足す。
7. **「隠れている」が 2 つの意味になる。**2.2 の表の「-1（隠れている…）」は `\s[-1]` を指すが、用語の「隠れているゴースト」は交代モードを指す。`ghost-communicate` は、交代モードで隠れた席の番号をそのまま送る。直し: 表を「`\s[-1]` で消えている」にし、交代モードの席は持っている番号を書くと足す。
8. **8.6 が今在る実機の試験を含まない。**直し: 「本物の areka を起こす自動テストは、すべて」。`tools/perf` も同じにする。
9. **`--option readonly` のときが無い。**直し: 「読み取りだけの起動でも FMO は書く（ファイルではない）」と 6 に足す。`--help`・`--offline-dump` では作らないことも書く。
10. **1.7 と終わりの上限。**鍵を取れないまま終わると、組は残る。直し: 「決めた時間のうちに消せなければ、記録して終わる」を足す。
11. **本体側名の無いゴースト。**1.6 は比べる対象から除くだけで、組を載せるかが読み取れない。載せると検体の辞書が空の名前を選びうる。直し: 載せないか、測りの 1 で決めると書く。
12. **5.2 の例「シェルの切り替え」。**スコープの集まりが同じなら番号は変わらず、送らない。直し: 例を「スコープの増減（シェルの切り替えで増減する場合を含む）」にする。
13. **6.3 の「使えない」の中身が無い。**直し: `\` を含む・長すぎる名前と書く。文字は通るが OS が断る名前は、4.3 の扱い（もとの名前へは戻さない）にする。もとの名前へ戻すと、利用者の一覧に混ざる。
14. **テストで確かめにくい所。**3.4・4.3・4.4 は「確かめ」に受け皿が無い。直し: 8.1 に、鍵が取れない・片方だけ使えない・残った組を、偽の OS の口で確かめる分を足す。8.2 に「SHIORI だけの読み直しで、`hwnd` の答えの前に組が載らない」を足す。
15. **確かめていない事に足す分。**⑧ SSP が FMO の有無を二重起動の判定に使うか。⑨ 後から起きた SSP が、在る中身を 0 に戻すか。⑩ YAYA の `DIRECTSSTP` の待つ長さと、答えない窓へ送った後の `GET_PROPERTY` の値。
16. **案 7 と SSP の記録の差。**SSP は `hwnd` を起動の通知の並びの中で送る記録だが、areka では `OnBoot` と `basewareversion` の後になる。起動の台本を作る辞書は番号を使えない。`doc/compat-architecture.md` に、この差を書くと決めておく。

## 8. 同じ所に触る spec

| spec | 重なる所 | 扱い |
|---|---|---|
| `ghost-communicate` | `kanade/schedule/{mod,types}.rs`・`events_allowed.rs`・`msg.rs`・`change.rs`・`ghost_lineup.rs` | 先に着地していること（要件どおり） |
| `currentghost-property-others` | `ShownSurfaces`（読むだけ） | 同上 |
| `property-catalog-lists` | `session/ghost_seats.rs`・`seat_closing.rs`・`ghost_session_runtime.rs` | 同時に実装しない |
| `makoto-dll-host` | `modulestate` の語・`session_end.rs`・降ろしの待ち | 後の側が語を足す。`modulestate` は語の並びから組む関数にする |
| `shiori-capability-notify` | 起動の並び | 本 spec は起動の並びに足さないので、行の近さだけ |
| `ghost-uuid` | `cli/parse.rs`・`ghost_seats.rs` の `put_session` | 要件どおり同時に実装しない |
| `ghost-material-metadata` | descript の読み | 読む値は `GhostNames` だけで足りる |
| `double-boot-guard` | `areka-session.txt`・`cli/`・`main.rs`・`session_end.rs` | 名前つきの物の名前は重ならない。束縛は後の側が作り直す |

`direct-sstp` という spec は今は無い。`sstp-receive` は brief だけで、Direct SSTP を「分けて起票する候補」に置いている。

## 9. 実装のときに直す文書

- `doc/ukadoc-coverage/ledger/shiori.toml`: `hwnd`（7843 行）・`updatefmobutton.caption`（15161 行）・`spec_fmo_mutex` の 6 行（15421〜15539 行）と、冒頭の群の説明（196・502〜507 行）。
- 数え直す生成物と本文: `doc/ukadoc-coverage/report/`・`briefing.md`・`briefing-shiori.md`（537〜542 行の「`crates/` に無い」）・`linkage.md`（1858 行からの FMO の束）。`ukadoc-survey` の `check` と一致のテストを通す。
- `dist/README.txt` 69 行（扱わない例から外す）と「効く起動オプション（11 個）」の数。
- `doc/settings-map.md` 623 行。N63（573 行）の「持たない」は設定の項目の話なので残し、起動オプションでは変えられると添える。
- `doc/compat-architecture.md`: 決めの表・2.x の節（994 行付近）。
- `doc/testing.md` の「実機の試験」・`.kiro/steering/structure.md` の `areka-session` の節・`session/session_end.rs` の doc コメント。

## 10. 設計へ持ち越す調べもの

- SSP の測り 7 件と、7 章の 15 の 3 件（Windows と SSP が要る）。
- `--option dontloadmodule` の空の SHIORI が、NOTIFY に成功で答えるか（答えが失敗なら、組が載らない）。
- `end_session_from` の中で HWND を壊せるか（議題 10）。
- 束縛の生成器が、上に挙げた API の名前を全部引けるか。

## 11. 設計の段で決めたことと、直したこと

> 今の形: 消す頼みは、2 つの終わりの道がどちらも通る `exit_wait::begin_close` から出す。中身は `design.md` が正本。

- 6 章の議題は、推奨どおりに決めた（`design.md`「主な決め」）。議題 5 は、定数 `RECHECK` を「しない」で置き、測りの後に決める。議題 10 は、3 秒の見張りに任せる形で書き、話し合いで確かめる。検体の辞書の `GET_PROPERTY` は関数の定義だけで、終了の処理からは呼ばれていない。
- **表の差し替えの拾い方**: 表は `RwLock` の中で差し替わるので、ECS の変化の印が立たない。`sync_scope_window_table` が差し替えたときに `set_changed` を呼ぶ形にした。実行系の組み直しは部品ごとの入れ直しなので、そのまま印が立つ。
- **SHIORI の読み直しの見分け**: `ScopeRectWiring` に、`wire` のたびに増える番号 `load` を持たせた。識別 ID にも同じ番号を使う。
- **`hwnd` の答えの見分け**: `on_shiori_reply` の定常の `Notified` の腕は、どの NOTIFY の答えかを見ていない。`hwnd` は一括の最後の往復で、往復は同時に 1 つなので、待っている間に来る最初の `Notified` で見分けられる。
- **片付けの頼み**: `quit_app` は、2 つの終わりの道のどちらからも必ず呼ばれるので、ここに 1 行置けば足りる。待つ所だけが 2 つに分かれる。
- **一般化**: 古い知らせを捨てる通し番号は、上流の `LineupUpdate` と同じ仕組みなので分け合う。FMO の中身の関数は値だけを受け取る形にし、`direct-sstp` が後で使えるようにした。
- **作らないもの**: 新しいクレート・`ShownSurfaces` の版の番号・起動の相・定期の読み直し。
