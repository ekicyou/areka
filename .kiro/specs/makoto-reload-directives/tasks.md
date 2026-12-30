# Implementation Plan

> **実装を始める前に**
> 1. 上流の `makoto-dll-host` が `main` に着地していることを確かめる。まだなら始めない。
> 2. 網羅台帳の 3 つの命令の行の `owner` を `makoto-reload-directives` に直し、`doc/ukadoc-coverage/roadmap-draft.md` にこの spec の行を足す。この spec と `makoto-dll-host` の `owner_count` は、台帳の行を数え直して書く。ずれると `ukadoc-survey` のテストが赤になる。
> 3. `/kiro-validate-design makoto-reload-directives` で、設計と着地したコードのずれを確かめて直す。設計は 2026-12-30 に、上流のコードが無い状態で書いた。
> 4. `consumer_ledger.rs` を変える別の spec と同じウェーブで実装しない。
>
> **全体に効く約束**
> - どのタスクの終わりでもワークスペースがビルドでき、触ったクレートのテストが緑であること。後のタスクで使う部品の「未使用」の警告は、使うタスクまで `#[cfg_attr(not(test), expect(dead_code, reason = "…"))]` で抑え、使うタスクで外す。
> - 触らないファイル: `crates/areka-runtime/src/frame/switch.rs`、`crates/areka-session/src/shell_balloon_switch.rs`、`makoto_peer.rs`、`helper_launch.rs`、`areka-shiori-makoto-testdll`、`areka-kanade`、`areka-update`、上流の spec の文書。
> - 1,000 行の番人がある。`runtime.rs` は 2.1 で分けてから足し、`reload.rs`（847 行）に足すのは 60 行までにする。
> - 決定論のテストは時計を待たない形で書く。上限 0 で「期限が来た」を、上限 60 秒と偽の相手の合図で「降ろしの途中」を作る。
> - 5.1 が済んでから 5.2 が済むまでは、シェルの切り替えの途中などで台本の命令が断られる。この間の状態は利用者に届けない（全部を 1 つの PR で着地させる）。

- [ ] 1. 作り始めてよいかを確かめる
- [ ] 1.1 着地した上流のコードを、設計が前提にした形と突き合わせる
  - 設計の「上流のコードの広げ直し」の U1〜U7 の「上流の形」の列を、1 行ずつ実際のコードと比べる。「Revalidation Triggers」の 4 項目と、`runtime.rs` の今の行数、上流が既に分けたかも見る
  - 上流の実装が先に広げた項目は「済み」と書き、2.2〜3.4 で省く部分を示す
  - 名前や引数だけの違いは、対応を書いて先へ進む。状態の持ち主・待つ場所・終わりの順が設計と違うなら、止めて開発者に報告する
  - 完了の状態: `research.md` に、U1〜U7 と 4 項目のそれぞれについて、コードの場所・一致か違いか・どのタスクで直すかが日付つきで書かれている
  - _Boundary: research.md（読むだけ・本番のコードは変えない）_
  - _Dispatch: standard — 比べる項目は設計が挙げるが、違いが骨組みに響くかを判断する_
  - _Requirements: 2.5, 2.7, 5.4, 5.6, 6.3_

- [ ] 1.2 Windows で、読み込み中の `makoto.dll` を移せるかを先に測り、続けて降ろしと載せ直しの時間を測る
  - 最初に、補助のプロセスが読み込んでいる `makoto.dll` を、更新のコードと同じ手順で同じボリュームの別の場所へ `rename` する。空いた名前に新しい DLL を置けることも見る
  - **移せなければ、ここで実装を止め、何も作らずに開発者へ報告する。** 更新の側に手が要り、この spec の範囲を超える。報告には、上流が起動時に DLL を読み込むようになった時点から在る問題で、この spec が作るものではないことを書く
  - 移せたら、残りの 3 つを 10 回ずつ測る。⑴ DLL の降ろしの時間（上流のタスク 1.2 に本物の DLL の値があれば、それを使う）、⑵ 補助のプロセスを終わらせた直後に、同じフォルダの DLL を新しいプロセスで読めるか、⑶ 両側の `descript.txt` を読んで使う DLL を決めるのにかかる時間
  - 仮の答えから外れたら、設計の「Windows で測る値」の「外れたら直す所」に従う。上限の 1 秒を変えるなら要件 6.3 に響くので、止めて報告する
  - 計測のための試し書きはコミットしない
  - 完了の状態: `research.md` に、測った日付・機械・回数・値と、4 つの仮の答えに合うかが書かれている
  - _Boundary: research.md（計測だけ・本番のコードは変えない）_
  - _Dispatch: standard — 測る項目は設計が挙げるが、試し書きの作りと結果の読みを新しく決める_
  - _Requirements: 1.7, 3.1, 5.6, 6.3_

- [ ] 2. 土台を整える
- [ ] 2.1 `runtime.rs` から終わりの手順を切り出す（上流が既に分けていれば省く）
  - 設計の「`runtime.rs` を先に分ける」が挙げる型と関数を、`runtime.rs` の子のモジュール `runtime_shutdown.rs` へ移す。上流が足した `shutdown_leaving_makoto` も移す。欄は公開せず、公開の名前は `pub use` で保つ
  - `target: "ghost-shutdown"` の字面も新しいファイルへ移る。この字面を `runtime.rs` だけで探すテスト（`crates/areka/src/session_tests/log_history_convention_body_tests.rs` の `locate`）を、2 つのファイルを見るように直す
  - 動きと記録は変えない
  - 完了の状態: areka-ghost と areka のテストが、`locate` のほかは変えないまま緑で、`runtime.rs` が 800 行以下
  - _Boundary: GhostRuntime（終わりの手順の移動）_
  - _Dispatch: mechanical — 移すものと移す先を設計が全部挙げている_
  - _Requirements: 5.4, 8.2_

- [ ] 2.2 (P) 外した DLL の終わりを待たずに尋ねる口と、読み込みの進みを読む口を足す（U1〜U3）
  - U1: `RetiredLinks` の `wait` を消し、待たない `poll` に置き換える。期限を過ぎていれば残りを終わらせ、DLL ごとに `warn` を 1 件書いて真を返す。`wait` を使う上流のテストも直す
  - U2: 応答待ちの DLL を `poll` が切ったら、`translate` は元の台詞で次の DLL へ進む。片付けで切ったときは、今までどおり残りの DLL を呼ばない
  - U3: 側ごとに、読み込み中の本数と、読み込めなかった DLL（名前と失敗の段）を返す。新しく公開する型を `lib.rs` へ足すのはこのタスクで行う
  - 上流の兄弟テストに、設計のテストの表の U1〜U3 の場合を足す。二重に `poll` しても終わらせる手が 1 回であることも固定する
  - 完了の状態: `makoto_chain_tests.rs`・`makoto_chain_teardown_tests.rs`・`makoto_link_tests.rs` が緑で、`RetiredLinks::wait` がコードに無い
  - _Boundary: MakotoHost・MakotoLink_
  - _Dispatch: standard, effort high — 形は設計が与えるが、2 つのスレッドが状態を書き合う順が込み入る_
  - _Requirements: 3.3, 3.4, 6.1, 6.2, 6.3, 9.1_

- [ ] 2.3 (P) 呼ぶたびに `descript.txt` を読み直して、使う DLL を決める手を作る（U7）
  - `areka-parsers` に、ゴーストの `shiori.encoding` と `shiori.forceencoding` だけを読む関数を足す。読めなければ値なしを返し、記録は書かない
  - 片側とフォルダを受けて DLL の列を返す閉包の型と、本番の閉包を `makoto_wiring.rs` に置く。閉包が補助のプロセスの置き場・上限・既定の文字コードを持ち、文字コードの 2 つの鍵を読み直してから、上流の決め方を呼ぶ。シェル側だけを決めるときもゴーストの `descript.txt` を読む
  - 読めないときは起動のときの値を使って `makoto_encoding_unreadable` を、知らない名前なら `makoto_encoding_unknown` を、`warn` で書く
  - `lib.rs` には触らない。公開は 3.4 で行う
  - 兄弟テストで、`makoto,` と 2 つの鍵を書き換えてから呼ぶと新しい値で決まること（両側・シェル側だけ）、読めない場合、知らない名前の場合を固定する
  - 完了の状態: areka-parsers のテストと `makoto_wiring_tests.rs` が緑
  - _Boundary: MakotoPlanner・read_shiori_encodings_
  - _Dispatch: standard — 形は設計が与えるが、読み直しと失敗の扱いを新しく書く_
  - _Requirements: 2.2, 2.7, 9.1_

- [ ] 3. 状態と順を持つ部品を作る（areka-ghost）
- [ ] 3.1 3 つの命令を書かれた順に行い、降ろし終えてから載せる
  - 状態・命令の列・載せる待ち・降ろしの途中の組を持つ `MakotoControl` を作り、設計の命令の表（2 状態 × 3 命令）と「1 回の `poll` が行うこと」の 4 段を書く。`poll` は待たない
  - 命令で載せるのは、降ろしが 1 つも残っていないときだけにする。両側の DLL を決めてから、入れ替えを続けて 2 回呼ぶ。次の命令は読み込みの終わりを待たずに始める
  - DLL を決める手が無い状態（`dontloadmodule`）では、入れ替えを呼ばずに `info` を書き、状態だけを変える
  - 始めと終わりの `info`、何もしない命令の `debug` を、設計の記録の表の欄で書く
  - `makoto_control_tests.rs` で、命令の表の 6 欄、`unload,load,unload` の順、`load` の読み込みが止まっていても次の `unload` が始まること、片側の降ろしが残る間はどちらの側の DLL も決めないこと、上限 0 で終わらせてから載ること、DLL が 0 本の `load` で警告が出ないことを固定する
  - 完了の状態: 上のテストが緑で、降ろしの途中の台詞が素通しになる
  - _Boundary: MakotoControl_
  - _Depends: 2.2, 2.3_
  - _Dispatch: standard, effort high — 表と 4 段は設計が与えるが、列・降ろし・読み込みの組み合わせが多い_
  - _Requirements: 1.2, 1.4, 1.5, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 3.1, 3.2, 3.3, 5.1, 6.3, 6.4, 8.1, 9.1_

- [ ] 3.2 読み込みの失敗を載せた操作ごとに数え、途中の印と取りやめを足す
  - 操作ごとに載せた側を覚える。失敗は、操作を閉じるときと、その側を次に外す直前の 2 か所で、その側を載せた操作へ書き写す。起動のときの失敗と、操作が触らなかった側の失敗は数えない
  - 途中かどうか、MCP から始めた操作の途中かどうか、次に覗くまでの時間（降ろしの途中は 20 ミリ秒・読み込みだけなら 100 ミリ秒・途中でなければ無し）を読む口を足す
  - 取りやめは、残りの命令と途中の操作を捨てて `info` を 1 件書く。鎖には触らない。2 回目と `Drop` では、捨てるものが無ければ書かない。入れ替えが「片付けに入った」と断ったときも、取りやめを呼ぶ
  - `makoto_control_tests.rs` に、失敗した DLL が次の `reload` で使えること、1 本が失敗しもう 1 本が読み込み中のうちに `unload` が来ても前の操作の結果に失敗が残ること、降ろしが失敗を返しても続けて載ること、取りやめの記録の件数を足す
  - 完了の状態: `makoto_control_tests.rs` が全部緑で、設計のテストの表の行に抜けが無い
  - _Boundary: MakotoControl_
  - _Dispatch: standard — 数え方と記録は設計が与えるが、書き写す時点を 3.1 の段に組み込む_
  - _Requirements: 3.4, 5.4, 6.1, 6.2, 6.4, 7.6, 9.1_

- [ ] 3.3 シェルが替わったときに、シェル側だけを付け直す
  - 設計の S1〜S8 のとおり、呼ばれた時点の状態ごとに動く口を足す。違うフォルダなら同じ呼び出しの中で新しいシェルを入れ、同じフォルダの降ろしが残っていれば終わるまで入れない。フォルダは今ある `same_root` で比べる
  - 命令の載せる待ちがある間は単独で載せず、その命令と一緒に載せる。外してある間はフォルダだけを書き換え、`debug` を書く
  - `makoto_control_shell_tests.rs` で S1〜S8 の全行を最後の台詞で確かめる。加えて、S1 と S2 でゴースト側の降ろしが 0 回、起動で失敗したゴースト側が付け直しの結果に入らないこと、新しいシェルが 0 本、0 本から 0 本で起こした接続の数が 0、大文字と小文字だけが違うフォルダを固定する
  - 完了の状態: `makoto_control_shell_tests.rs` が緑
  - _Boundary: MakotoControl_
  - _Dispatch: standard — 8 つの場合の動きを設計が与えるが、3.1 の段との重なりを新しく書く_
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 4.7, 4.8, 5.3, 8.1, 9.1_

- [ ] 3.4 ゴーストの起動と終わりに `MakotoControl` をつなぐ（U4〜U6）
  - U4: 偽の相手で組む鎖の作り方を、固定の列から「DLL を決める手」に変え、これを組む全部のテストを同じタスクで直す。固定の列を 1 回だけ返す手は `makoto_test_support.rs` に置く
  - U5: 起動が `MakotoControl` を組み、最初の鎖もその「載せる」を通す。本番と置き場を渡す形は本番の手、偽の SHIORI と `dontloadmodule` は手なしにする。起動の鎖は操作として数えず、新しい記録も書かない
  - U6: 終わりの 3 つの口は、片付けの期限を置く前に取りやめを呼ぶ。3 つを通らない道は `Drop` が受け持つ
  - `GhostRuntime` の読み口 2 つを足し、2.3 と 3.1〜3.3 の部品を `lib.rs` から公開して `expect(dead_code)` を外す
  - `runtime_makoto_tests.rs` に、偽の SHIORI の本番の形では手が無いこと、操作の途中で 3 つの終わり方と `into_parts` を呼んでも上流の期限のまま戻り残りを捨てること、戻った後に鎖の入れ物の強い参照が残らないこと、起こし直すと「付いている」で始まることを足す
  - 完了の状態: areka-ghost・areka-session・areka のテストが緑で、起動の鎖の中身と記録を固定する上流のテストが、組み方のほかは変えないまま通る
  - _Boundary: GhostRuntime の結線（boot_wired・runtime_shutdown・makoto_wiring・lib.rs）_
  - _Dispatch: standard — 結線の形は設計が与えるが、起動と終わりの両方をまたいでつなぐ_
  - _Requirements: 2.5, 4.1, 5.4, 5.6, 8.1, 9.1_

- [ ] 4. シェルの切り替えと読み直しの後に、席の MAKOTO を付け直す（areka-session）
  - `makoto_ops.rs` に、シェルの差し替えの後始末から渡す口と、全部の席を進める口を作る。席の実行系を書き換えられる形で渡す口も足す。途中の席があるときだけ、3.2 の時間で次の画面更新を預ける
  - `hooks::set_shell_dir` は、書き換えに成功した後で付け直しを呼ぶ。切り替えか読み直しかは、書き換えの前に読む。進める口は、台本の要求を渡す取り出しの系の最後で呼ぶ
  - 終わった操作に失敗した DLL があれば、ゴーストの一覧の名前を付けた `makoto_op_load_failed` を `error` で 1 件書く
  - `areka-ghost` に機能 `test-support` を足して偽の相手を公開し、`areka-session` の `test-support` と dev-dependencies から引く。`areka-session` の `makoto_test_support.rs` も `areka` のテストへ公開する。`Cargo.lock` が動かないことを確かめる
  - `MakotoControl` に、DLL を決める手と上限を差し替える試験用の口を足す（`#[cfg(any(test, feature = "test-support"))]`）。席は本番の入口と偽の SHIORI で起きるので、差し替えないと手が無く、付け直しも載せる命令も DLL を読み込まない。試験は席を起こした後に、この口で偽の手を入れる。5.1〜5.4 と 6.1 も使う
  - `makoto_ops_tests.rs` で、本物の差し替えの相を通して別のシェルへ切り替えた後、`OnShellChanged` の返事に新しいシェルの語だけが付くことを固定する。前のシェルの語が付くと赤になる。途中の席が無ければ時刻を預けないことと、`makoto_op_load_failed` の欄と件数も固定する
  - 完了の状態: 上のテストと、シェルの切り替えと読み直しの今のテストが緑で、`frame/switch.rs` と `shell_balloon_switch.rs` に差分が無い
  - _Boundary: makoto_ops・hooks・reload の drain・ghost_session_handle・MakotoControl（試験用の口だけ）（席へつなぐ統合のタスク）_
  - _Depends: 3.4_
  - _Dispatch: standard — 呼ぶ所と順は設計が決めるが、席へ渡す口と試験の仕掛けを新しく書く_
  - _Requirements: 1.7, 4.1, 4.2, 4.3, 4.5, 4.6, 4.9, 6.1, 8.1, 9.2_

- [ ] 5. 台本と MCP の命令を受け付ける
- [ ] 5.1 3 つの綴りと MCP の `makoto` を、読み直しの入口から `MakotoControl` まで通す
  - `ReloadTarget` に `Makoto` の変種を足し、`McpTarget::Makoto` の腕を消す。同じタスクで、2 つの型を全部の腕で分けている所（`reload.rs` の始め方と段の列、`mcp/reload.rs` の答え）を直す。`NG:Reloading makoto is not supported yet` の定数と記録も消す
  - 台本の `load`・`unload`・`reload` の第 1 引数 `makoto` を拾う。`reload,aigraph`・`load,shiori`・`unload,shiori` は拾わない。`reload_cue.rs` は説明の文だけを直す
  - 消費者の台帳に 3 行と見本 3 組を足し、`TODO` を消す。綴りと台帳の片方だけを変えると、突き合わせのテストが赤になる
  - 受理した `Makoto` は、`reload_started` を書かず、`drop_own_held` も `ReloadInFlight` も使わずに席の列へ置き、次の画面更新を頼む。判定は今のままにし、5.2 で直す
  - 設計の「書き換える今のテスト」の 8 本を、表の新しい期待へ直す。`makoto_ops_tests.rs` に、台本の `\![unload,makoto]` を受信端から通すと次の台詞が素通しになるテストを 1 本足す
  - 完了の状態: areka-runtime・areka-session・areka のテストが緑で、`check_script` が 3 つの命令を知らない命令と答えない
  - _Boundary: parse_script・McpTarget・consumer_ledger・request_reload・mcp/reload（変種を足す統合のタスク）_
  - _Dispatch: standard — 腕と期待は設計が挙げるが、3 つのクレートを一度に直す_
  - _Requirements: 1.1, 1.4, 1.6, 7.1, 7.2, 7.5, 8.2, 8.3, 9.1, 10.1_

- [ ] 5.2 ほかの操作との重なりの判定を、設計の表のとおりにする
  - `request_reload` の判定に対象を渡し、設計の順で見る: アプリの終わり → 席の終わり → 台本なら迎え入れの段で `ReloadInFlight` と `SwitchInFlight` を飛ばす → `ReloadInFlight` → `SwitchInFlight` → `SkinSwitchInFlight` → 更新とインストール → MAKOTO の印 → 実行系と文脈。どの印で断るかは、台本と MCP の欄に従う。`Makoto` でない対象の判定は変えない
  - 断る理由 `seat_closing` と `makoto_in_flight` を足す。実行系か文脈が無いときは `reload_refused` でなく `makoto_op_not_started` を `error` で 1 件書く
  - `crates/areka/src/session_tests/makoto_gate_tests.rs` に、G1a・G1b・G2〜G5・G6a・G6b・G7〜G13 の全行 × 台本と MCP の 2 列を 1 つの表で回すテストを書く。欄ごとに、判定・記録の件数と段と理由・列に入ったか・鎖と状態が変わらないこと・`drop_own_held` が呼ばれないことを比べる。G2〜G5 は、括弧の中の場合ごとに行を分ける
  - 判定の順を、2 つの印が同時に立つ行（G6b、G1b と G2、G4 と MAKOTO の印）で固定する
  - 完了の状態: `makoto_gate_tests.rs` の G の表が緑で、`reload.rs` の増えた行が 4 と 5.1 と合わせて 60 行以内
  - _Boundary: request_reload_
  - _Dispatch: standard, effort high — 表と順は設計が与えるが、印の組み合わせが多い_
  - _Requirements: 5.1, 5.2, 5.3, 5.5, 5.8, 5.9, 6.5, 7.3, 8.2, 9.1_

- [ ] 5.3 MCP から始めた操作の終わりと失敗を、`get_status` と `get_log` で分かるようにする
  - `get_status` は、MCP から始めた MAKOTO の操作の間だけ `scriptbusy` で答える。台本から始めた操作とシェルの付け直しの間は、今の答えのままにする
  - `get_status_reload_tests.rs` に上の 2 つの場合を足す。`mcp/reload_tests.rs` に、読み込みに失敗した MCP の操作の後、受理の答えの `since_id` を使った `get_log`（`log_type=error`）に失敗が出ることを、`ghost_name` の有る場合と無い場合で足す
  - 完了の状態: 2 つのテストのファイルが緑で、`get_status` が普段の答えに戻った時点で失敗の記録が在る
  - _Boundary: mcp/get_status・makoto_ops（MCP の印の読み口）_
  - _Dispatch: mechanical — 今の読み直しの印の覆いに条件を 1 つ足し、期待は設計が挙げている_
  - _Requirements: 7.4, 7.6, 9.1_

- [ ] 5.4 MAKOTO の操作がほかの操作を変えないことと、起動の台詞の中の命令を固定する
  - `makoto_gate_tests.rs` に R1〜R7 を足す。MAKOTO の操作の途中と操作なしで同じ要求を出し、判定・答え・記録が同じことを比べる。R1 では、新しい実行系が「付いている」で始まることも見る
  - 切り替え・`\![reload,ghost]`・`\![reload,shiori]` で迎えたゴーストの `OnBoot` の先頭の `\![unload,makoto]` が、定常の知らせが着く前と後の両方で行われ、素通しになることを固定する
  - 完了の状態: `makoto_gate_tests.rs` が全部緑
  - _Boundary: makoto_gate_tests_
  - _Depends: 5.2, 5.3_
  - _Dispatch: standard — 期待は設計が挙げるが、切り替えの段を止めて並べる仕掛けを新しく書く_
  - _Requirements: 5.2, 5.6, 5.7, 5.8, 5.9, 8.2, 9.1_

- [ ] 6. 確かめと記録
- [ ] 6.1 (P) 席とシェルをまたぐ動きを、本物の差し替えの相で固定する
  - `makoto_ops_tests.rs` に次を足す。⑴ `\![reload,shell]` と `\![reload,descript,ghost]` で付け直す。⑵ 取りやめ・失敗・バルーンの切り替えと読み直しでは、DLL を決める手が呼ばれない。⑶ `\![change,shell,X]` と `\![unload,makoto]` を、取り出しの順を両方にしても素通しになる
  - ⑷ 2 体の片方にだけ命令を送り、もう片方の鎖と台詞が変わらない。⑸ 命令と付け直しで、SHIORI に新しいイベントが届かない。⑹ 命令を書いた台本の再生が止まらず、終わりを待たずに操作が始まる
  - 完了の状態: `makoto_ops_tests.rs` が全部緑
  - _Boundary: makoto_ops_tests_
  - _Depends: 4, 5.2_
  - _Dispatch: standard — 期待は設計が挙げるが、2 体と差し替えの相を組む仕掛けを新しく書く_
  - _Requirements: 1.1, 1.3, 1.4, 1.6, 4.5, 4.6, 4.9, 5.3, 9.1, 9.3_

- [ ] 6.2 (P) 本物の補助のプロセスで、外す・載せる・読み直すを通す
  - `makoto_reload_e2e_test.rs` に、上流の `makoto_fixture.rs` を使う通しのテストを 1 本書く。両側に語を足す DLL を置いて起こし、設計の 4 つの段を順に確かめる: `unload` の後の素通しと両側の印のファイル、`load` の後の両側の語、`.testcfg` を書き換えて `reload` した後の新しい語、降ろしで止まる DLL を上限で終わらせて次の DLL を使うこと
  - どの段の後も、前の補助のプロセスが残らないことを、プロセスの番号で確かめる
  - i686 の成果物が無いときは、建て方を書いて失敗させる
  - 完了の状態: x64 の areka-ghost のテストの中でこの 1 本が緑
  - _Boundary: makoto_reload_e2e_test_
  - _Depends: 3.4_
  - _Dispatch: standard — 筋書きは設計が与えるが、残ったプロセスの観測を新しく書く_
  - _Requirements: 2.1, 2.2, 3.1, 3.3, 6.3, 9.4_

- [ ] 6.3 実機で、3 つの命令・シェルの切り替え・MCP・更新の後を確かめる（開発者の立ち会いが要る）
  - 試験用の DLL か YAYA as MAKOTO を置いたゴーストの写しで、要件 10.5 の 5 点を確かめる: ⑴ 3 つの命令の後の台詞、⑵ MAKOTO の違う 2 つのシェルの切り替え、⑶ 辞書を書き換えた後の MCP の `reload`、⑷ 更新の後の読み直し、⑸ 前の補助のプロセスが残らないこと
  - ⑷ は、MAKOTO を読み込んだまま `makoto.dll` を含む更新を当て、置き換えが成功することも見る。操作の間に窓の描画とマウスの操作が止まらないことも見る
  - 要件と違う所は、直せるものはここで直して確かめ直す。設計を変えないと直せないものは、結果を添えて止める
  - 完了の状態: `research.md` に、5 点それぞれの結果・使った版・置き方・記録の行が日付つきであり、配布物はリポジトリに入っていない
  - _Boundary: 実機の確認・research.md_
  - _Depends: 5.4, 6.1, 6.2_
  - _Dispatch: standard — 項目は要件が挙げるが、結果を見て直すかを決める_
  - _Requirements: 1.7, 5.6, 10.5_

- [ ] 6.4 網羅台帳・互換の記録・構成の文書を、実装に合わせる
  - `sakura-script.toml` の 3 つの命令の行を実装済みにし、説明を直す。`assets.toml` の「トランスレータ」の行の説明を、付け外しまで実装済みに直す。台帳から作る報告を作り直す。`owner` と `owner_count` が「実装を始める前に」の 2 のとおりかを確かめ、まだなら、ここで直す
  - `doc/compat-architecture.md` の §8 に、要件 10.4 の点を 1 つの見出しの下に書く。加えて、降ろしの途中は `OnShellChanged` の返事に間に合わない例外、起動の台詞の中の命令は行うこと、付いている `load` の本文の読み方の理由を書く。6.3 で分かった SSP との違いも足す
  - `structure.md` に、`runtime_shutdown.rs` と `makoto_control.rs` の役目を足す
  - 要件 10.2〜10.4 が文書を求めるので、コードの外でもタスクに置く
  - 完了の状態: 要件 10.4 の点が全部 §8 にあり、`cargo run -p ukadoc-survey -- check` と `cargo test -p ukadoc-survey` が緑
  - _Boundary: 文書_
  - _Depends: 6.3_
  - _Dispatch: standard — 書く項目は設計と要件が挙げるが、文は実装と実機の結果から起こす_
  - _Requirements: 10.2, 10.3, 10.4_
