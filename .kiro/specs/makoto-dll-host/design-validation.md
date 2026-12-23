# 設計の検証: makoto-dll-host

- 対象: `design.md`（2026-12-23）、`requirements.md`、`research.md`、main `4a5ba9dd` 相当のコード。後続の `makoto-reload-directives/brief.md` も読んだ。
- 調べ方: コードを読んで設計と突き合わせた。Linux の環境なので、ビルド・テスト・実機の確認はしていない。時間の見積もりは計算で、測った値ではない。
- 開発者への質問はせずに検証した。決める必要がある点は、設計討議の議題になる形で書いた。

## 要約

設計は今のコードと合っている。窓を持つスレッド、SHIORI の見張り、席をまたぐ予算の扱いに、組み直しが必要な食い違いは無い。直すべき重大な点は 2 つで、どちらも終わりの手順にある。1 つは、MAKOTO を待つ間に溜まったメッセージが SHIORI の時間を使う点である。もう 1 つは、窓が出たままの切り替えと読み直しで、要件より長く UI のスレッドが止まる点である。

**判定: GO**（重大な点 2 つを設計討議で決め、タスクを作る前に `design.md` へ書くことが条件）

## 重大な点

### 重大 1: 溜まったメッセージの処理で SHIORI の時間が尽き、見張りが SHIORI を終わらせうる

- **問題**: 設計は「kanade は残りの約 2 秒で SHIORI を閉じる」とし、見張りは働かないと書いている。しかし `ForceQuit` は受信箱の最後尾に入る（`crates/areka-ghost/src/runtime.rs:357`）。kanade は受信箱を先頭から順に処理するので（`crates/areka-kanade/src/actor.rs:138`）、待つ間に溜まったメッセージを全部さばくまで `ForceQuit` に届かない。
  - `Tick` は 1 秒に 1 通溜まり、まとめられない（`crates/areka-ghost/src/ticker.rs` の `spawn_ticker`）。マウスの移動は、キャラごとに最短 100 ミリ秒おきに溜まる（`crates/areka-input/src/throttle.rs:30`）。
  - 1 通ごとに SHIORI と 1 往復する。台詞が返れば `OnTranslate` でもう 1 往復する。競合の表の 6 番が防ぐのは DLL の呼び出しだけで、この往復は残る。
  - DLL が 60 秒止まり、その間マウスを動かし続けたなら、`Tick` が 60 通、移動が最大 600 通ほど溜まる。1 往復を 5 ミリ秒とすると約 3 秒かかり、残りの 2 秒を超える。
- **影響**: SHIORI は `OnClose` も `unload` も受けずに終わらされ、記憶を保存できない。`ShioriCut` が返り、次の起動は前回の異常終了として扱われる。要件 7.3 が禁じる結果になる。今のテスト計画には、溜まったメッセージがある場合が無いので、この誤りは見つからない。
- **提案**: 次のどちらかを決める。勧めは ⒜。
  - ⒜ kanade に「MAKOTO の待ちを片付けで切った」旗を渡す。旗が立っている間は、`ForceQuit` が届くまで `Tick`・`Mouse`・`ChoiceTimeoutDue` を処理せずに捨て、件数を `debug` で 1 件書く。返事を待つ相手がいるメッセージは捨てない。旗は待ちを切ったときだけ立てるので、DLL が 0 本のゴーストの動きは変わらない（要件 8.1・8.2）。`TranslateSeams` か `spawn_kanade_translating` に受け渡しの口が要るので、「kanade の型は変えない」の記述と変更ファイルの表も直す。
  - ⒝ kanade を変えず、「残る限り」にこの場合を書き、要件 7.3 の文をゆるめる。
  - ⒜ と ⒝ のどちらでも、`Tick` と `Mouse` を 100 通以上溜めてから `shutdown_within` を呼ぶテストを `runtime_makoto_tests.rs` に足す。
- **要件**: 7.3、7.5、8.2
- **根拠**: `design.md`「SHIORI の見張りが誤って働かない理由」「競合の場合」の 6 番、「決定論のテスト」の `runtime_makoto_tests.rs` の行

### 重大 2: 窓が出たままの切り替えと読み直しで、UI のスレッドが 3 秒以上止まりうる

- **問題**: 要件 6.6 は、片付けの間に窓が止まる時間を要件 7.5 の猶予（約 1 秒）で抑えると定める。設計の `shutdown` は、猶予の 1 秒に加えて降ろしを最長 3 秒待つ。設計はこれを「未決の点」の 1 番に挙げているが、本文は要件に合わない値のまま書かれている。
  - ゴーストの切り替え（`crates/areka-session/src/ghost_switch_boot.rs:304` の `take_down`）と、shiori だけの読み直し（`ghost_session_runtime.rs:130`）は、UI のスレッドで `shutdown` を呼ぶ。このとき窓はまだ出ている。切り替えの握手で kanade が先に止まっていれば猶予は使わず最長 3 秒、待ちの途中で降ろされれば最長 4 秒になる。
  - 「合計 4 秒は、応答なしとみなされる 5 秒より短い」が成り立つのは席が 1 つのときだけである。上限の無いアプリの終了では席を順に降ろすので（`ghost_seats_shutdown.rs` の `shutdown_all_seats`）、2 体なら 8 秒になりうる。この場面では窓は閉じているが、プロセスの終わりが遅れる。
- **影響**: `unload` が止まる DLL を 1 本入れると、切り替えと読み直しのたびに全部のゴーストの描画とクリックが約 3 秒止まる。
- **提案**: 次のどちらかを決め、「値」の表、「誰が片付けに入ったと決めるか」の表、要件 6.6 の 3 つを同じ内容にそろえる。勧めは ⒜。
  - ⒜ `MAKOTO_UNLOAD_LIMIT` を 1 秒へ縮め、アプリの終了では、OS の終了と同じく全部の席の降ろしを始めてからまとめて待つ。1 つの切り替えで止まる時間は、猶予と降ろしを合わせて最長 2 秒になる。要件 6.6 には「降ろしを待つ時間は別に 1 秒まで」と書き足す。
  - ⒝ 3 秒のまま残し、DLL の保存を優先すると決めて、要件 6.6 に「降ろしは別に 3 秒まで待つ」と書く。
- **要件**: 6.6、7.1、7.5
- **根拠**: `design.md`「値」の表、「誰が『片付けに入った』と決めるか」の表、「未決の点」の 1 番

## 良い点

1. **MAKOTO の待ちを、補助のプロセスの終わりに頼らず条件変数で切る。** 握手の輪は相手が終わっても最長 5 秒続くが（`parent_window.rs` の `pump_until_hello_or`）、kanade はそれを待たずに戻れる。終わらせるのに失敗したときも戻れる。
2. **席をまたぐ順まで調べてある。** 降ろしは待たずに始め、起動中の印を書いた後で待つ。そのため、1 体目の `unload` が止まっても 2 体目の SHIORI の時間は減らない。`session_end.rs`・`seat_reaper.rs`・`seat_closing.rs` の実際の順とも合っている。

## 軽い点

実装の前か途中で直せばよく、判定には影響しない。

| 番号 | 場所 | 問題 | 提案 |
|---|---|---|---|
| 1 | `design.md`「誰が『片付けに入った』と決めるか」の 3 行目、`crates/areka/src/main.rs:289-298`、`crates/areka-session/src/seat_reaper.rs:221` の `wait` | `hurry` は応答と降ろしの期限を両方「開始 + 1 秒」に縮める。背景の席の SHIORI が降りるのに 1.2 秒かかると、`start_unload` の時点で期限が過ぎており、正常な DLL も `unload` を受けずに終わらされる。予算はまだ 1.8 秒残っている（要件 7.1） | `hurry(reply_until, unload_until)` の 2 つに分け、降ろしの期限は開始 + 2 秒など、予算の終わりより手前に置く |
| 2 | `design.md`「KillSlot」「MakotoHost」、競合の表の 13 番 | 接続のスレッドが `Arc<MakotoHost>` を持つと、入れ物の中の送り端が落ちない。`shutdown` を通らない経路（`into_parts`・`attach_runtime`）で、スレッドと補助のプロセスが残る | スレッドには `Weak` か、送り端を含まない状態だけの `Arc` を渡すと書く |
| 3 | `design.md`「GhostRuntime の結線」、`crates/areka-ghost/src/runtime.rs:627` | `boot_wired` の引数は今 7 個で、`MakotoWiring` を足すと 8 個になる。clippy の `too_many_arguments` の既定の上限 7 を超える。`boot_with_makoto` も同じ | 引数を 1 つの構造体に束ねるか、`#[allow]` を付けると決める |
| 4 | `design.md`「今のコードから決まること」、`crates/areka-ghost/src/shiori_wiring_charset_tests.rs:386` | `shiori_wiring.rs` の本文を調べるテストは 3 本でなく 4 本ある。4 本目は `CharsetNegotiator::new` の出現が 2 か所であることを数える。`decide_charset` が交渉の状態を作らなければ緑のまま | 4 本目を書き足し、`CharsetNegotiator` は `makoto_wiring.rs` の側で組むと明記する |
| 5 | `design.md`「MakotoHost」の `swap` と `wait_unloaded` | 入れ替えで外した DLL を `start_unload`・`wait_unloaded` が扱うか書かれていない。扱わないと、入れ替えの直後に終わるとき、止まった DLL が Job Object に片付けられるまで残る。この spec の本番では起きず、`makoto-reload-directives` で起きる（要件 7.3） | 外した DLL も入れ物が覚え、片付けの対象に含める。競合の表に 1 行とテストを足す |
| 6 | `design.md`「Modified Files」、`THIRD-PARTY-NOTICES.md:3272-3274` | この文書は試験用の DLL の名前も並べており、クレートを足すと `cargo about generate` の結果が変わる（`tools/test-all.ps1:118`）。変更ファイルの表に無い | 表に足す |
| 7 | `design.md`「DLL 1 本の状態」 | 接続のスレッドが鍵を持ったまま panic すると、鍵が毒された状態になる。kanade が `unwrap` すれば一緒に落ち、`Gone` を書く番人も落ちる（要件 6.7） | `probe.rs` の `lock` と同じく、毒された鍵も中身を取り出して続けると書く |
| 8 | `design.md`「主な決定」、`crates/areka-actor/src/spawn.rs` の `spawn_actor` | スレッドを起こせないと panic する。`boot_wired` の中なので起動が止まり、要件 6.1 の「鎖から外して起動を続ける」にならない | 今の kanade や shiori と同じ扱いで許すと書くか、`std::thread::Builder` で起こして `error` にする |
| 9 | `design.md`「MakotoLink」 | 記録にはスレッドの名前が付くが、`makoto-ghost-1` は 2 体で同じになる。`note_response` の `warn` がどちらのゴーストの物か分からない | 接続のスレッドの span か各行に、ゴーストのフォルダ名を足す |
| 10 | `design.md`「誰が『片付けに入った』と決めるか」 | 利用者が終了を選んでも、kanade が止まるまでは片付けに入らない。止まった DLL を待っている最中なら、終わり始めるまで最長 60 秒かかる。要件 7.5 の文には反しないが、書かれていない | 「失敗の扱いの要約」と COMPAT §5 に 1 行足す |

## 確かめた範囲

| 確かめたこと | 結果 |
|---|---|
| 引用された関数と行数 | `runtime.rs` 891、`ghost_seats_shutdown.rs` 163、`session_end.rs` 202、`seat_reaper.rs` 257、`boot_config.rs` 811。どれも一致。`parse_response_with` は `pub(crate)`、`points_outside` は非公開で、設計の扱いで足りる |
| 窓を持つスレッド | `ParentMessageWindow` は `!Send`。接続のスレッドで作って使い切るので合う。外からの操作は `Send` の `HelperTerminator` だけ |
| 見張りとの競い | `begin_teardown` を見張りより先に呼ぶ順は正しい。見張りが切らないのは `Unloaded` の後だけで、`Idle` では SHIORI を終わらせる（`probe.rs` の `try_fire`）。残る危険は重大 1 |
| 行き止まり（互いに待つ状態） | 見つからない。鍵を持ったまま送信・プロセスの終了・記録をしない決まりで、鍵は 1 つ。接続のスレッドは UI も kanade も待たない |
| 読み込みの途中の片付け、待っている間の入れ替え | 競合の表の 3・4・10・11 番で足りる。外した DLL の扱いだけが軽い点 5 に残る |
| `launch_helper` の切り出し | 子のプロセス番号を縛る順、受信窓を縛る順、失敗したときに落ちる順（補助のプロセス → 窓）を保てる。空の `load_params` は「受信窓なし」と読まれる（`frames.rs` の `encode_load_params`） |
| 1,000 行の番人 | `runtime.rs` は 60 行足しても 951 行で収まる |
| クレートの依存の向き | 新しい向きは無い。`areka-session` のテストは `areka-shiori-client` を既に引いており、`LinkPlan` を組める |
| 受け入れ基準 | 番号はすべて追跡の表にある。満たさないおそれがあるのは 6.6（重大 2）と 7.3（重大 1）。7.1 は軽い点 1 の場合だけ欠ける |

## 次の手順

1. `/kiro-design-discussion makoto-dll-host` で重大 1・2 を決め、`design.md` を直す。重大 2 は、どちらの案でも要件 6.6 の文が変わる。
2. 軽い点 1〜6 を、同じ機会に `design.md` へ書き足す。
3. その後に `/kiro-spec-tasks makoto-dll-host` へ進む。骨組みは変わらないので、設計を作り直す必要はない。
