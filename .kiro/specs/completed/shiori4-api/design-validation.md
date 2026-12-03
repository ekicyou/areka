# 設計の検証レポート: shiori4-api

> 検証日: 2026-11-29・本ブランチ（main `5abebc96` の上）。対話なしで行った。
> 読んだもの: `requirements.md`・`design.md`・`research.md`・`.kiro/steering/`、実物のコード（`crates/shiori-host32-ipc/src/lib.rs`・`crates/shiori-host32-helper/src/main.rs`・`crates/shiori-host32-host/src/{parent_window,lifecycle,client,process_host}.rs`・`crates/areka-kanade/src/shiori/real.rs`・`crates/areka-ghost/src/shiori_wiring.rs` とその試験）、上流 `C:\home\maz\git\shiori4`（v0.1.1・`shiori4_host/src/{lib,dist,discover,v3}.rs`）、`libloading` 0.8.9 のソース（`c:\rust\cargo\registry\src\index.crates.io-1949cf8c6b5b557f\libloading-0.8.9`）。
> 建てても動かしてもいない（読んで照らしただけ）。入れ子の往復の試作も動かしていない。

## 検証のまとめ

設計の芯（往復は変えず、SHIORI からの札を親の専用スレッドの窓 `HostInbox` で受ける）は、今のコードと Windows の送りの働きに照らして成り立つ。通常の道で互いに待って止まる輪は見つからなかった。上流の口（`GhostRuntime::from_library`・`V3Runtime::from_library`・`FromLibraryError::into_parts`・`Host`・`EntryKind`・`shiori_file_candidates`・`protocol::rejection_response`）と `libloading` の `from_raw`／`into_raw` は実物に在る。
残るのは「上限時間で戻った後」と「終わりの道」の 3 点で、どれも形を変えずに設計の中で直せる。判定は **GO**（下の 3 点を設計討議で決める）。

## 確かめたこと（実物との照らし）

### 止まらないことの根拠
- **A → M → I → M の入れ子**: helper の `handle_message` は A からの REQUEST を窓の手続きの中で処理する（`main.rs` の `InboundAction::Reply` の腕）。その中から M が I へ `SendMessageTimeoutW` を出すと、M は送りの待ちの中で届いた送り（HOST_RESPONSE）を窓の手続きへ配る。これは今 A が `ParentMessageWindow::send_request` の待ちの中で RESPONSE を受けているのと同じ働き（`parent_window.rs` の `StoreResponse` の腕）。I は A と別のスレッドで、往復の待ちに入らないので、M の送りはすぐ配られる。
- **旗**: `send_copydata_response` は `SMTO_NORMAL`（`ipc/lib.rs` の `send_flags`）。M は SHIORI の呼び出しの間メッセージを取り出さないので、I → M に `SMTO_ABORTIFHUNG` を付けると誤って切れる。設計の「新しい 4 つの札は全部、応答の向きで送る」は正しい。
- **kanade の側**: `run_shiori_loop` は `recv_timeout` で受け、往復の結果を `reply.send` で返す。kanade は A を同期で待たない。受け側の口が A を待たない限り、G4 の前提（問い合わせに答える間 A は往復の待ちの中）は通常の道で成り立つ。
- **スレッドの規約**: 上流の `Bridge::request` は持ち主のスレッドかつ呼び出しの中でなければ `SHIORI_E_WRONG_THREAD` を返す（`shiori4_host/src/lib.rs`）。`GhostRuntime` を M で作り M だけが触る設計は規約に合う。`Host::log`・`wake` は任意のスレッドから呼ばれ、`GhostRuntime` を落とすスレッドを同期で待ってはならない。`RelayHost::log` は列に積むだけ、`wake` は `PostMessageW` だけなので合う。
- **unload**: `GhostRuntime` の `Drop` は「受付を閉じる → 未配送を捨てる → unload → ライブラリを最後に外す」。設計の `close_posts → close → flush` と要件 6.2 に合う。

### `libloading` 0.8 の口（設計は手元にソースが無いまま書かれた）
- `libloading::os::windows::Library::from_raw(handle)`（unsafe）と `into_raw(self)` は 0.8.6・0.8.9 の両方に在る。`libloading::Library` との行き来は `From` が両向きに在る（`src/safe.rs`）。`shiori4_host` は `pub use libloading;` で再輸出している。
- 取っ手の型は `isize`（`type HMODULE = isize;`・0.8.6 と 0.8.9 で同じ）。`windows` クレートの `HMODULE`（ポインタを包んだ型）とは型が違うので、`from_raw(h.0 as isize)`・`HMODULE(raw as *mut c_void)` の写しが要る。設計の形はそのまま通る。
- shiori4 の `Cargo.lock` は 0.8.9。areka の `Cargo.lock` には今 `libloading` が無い（新しく入る）。

## 重大な論点（3 件）

### 🔴 論点 1: 上限時間で戻った送りは取り消されない
**懸念**: `SendMessageTimeoutW` が上限で戻っても、札は受け手の待ち行列に残り、受け手が手空きになった時に配られる。設計はこれを「遅れた答え」（通し番号）でしか扱っていない。
- HOST_REQUEST が I の待ち行列で待たされたまま M が `QUERY_TIMEOUT` で戻ると、SHIORI には 500 が返る。その後 I がその札を配り、受け側の口の `request` を呼ぶ。I が測るのは口の中の時間だけなので止められない。② の `setproperty` なら「SHIORI には失敗と答えたのに書き込まれる」になり、呼ばれる時点では往復が終わっていて A が次の要求を送っていることもある（G1・G4 と要件 5.3 が崩れる）。
- 送りのスレッド S の上限は 5 秒、問い合わせの上限は 10 秒。口が 5 秒を超えて答えを考えている間に出た post・log は、S が「送りの失敗」と記録するが、実際には後で届く（記録が事実と食い違う）。
- 試験のプロセスの中で回す道（要件 10.2）では、同じプロセスのスレッド間の WM_COPYDATA は写されず、`COPYDATASTRUCT` のポインタがそのまま渡る。上限で戻った後に配られると、`read_copydata` が解放済みのメモリを読む。
**影響**: ② と `property-ipc-transport` が頼る順の約束と、札の枠（本 spec が番号と枠の持ち主）に関わる。後から枠を変えると Revalidation Triggers に当たる。
**提案**: HOST_REQUEST の枠に送った時刻（`GetTickCount64`・機械全体で同じ時計）か期限を載せ、I は期限を過ぎた問い合わせを口へ渡さずに記録して捨てる。S の上限を `QUERY_TIMEOUT` より長くし、上限で戻ったときの記録を「届いたか分からない」の文にする。試験のプロセスの中の道では「まだ配られていない札を上限で見捨てない」ことを試験の組み方の決まりとして書く。
**Traceability**: 要件 5.1・5.2・5.3・5.4・10.2・10.4
**Evidence**: design.md「止まらないことの根拠」の「遅れた答え」・「順の約束」G1／G4・「frames」の札の表・「HostInbox」・「Uplink」／`crates/shiori-host32-ipc/src/lib.rs` の `send_copydata_with`・`read_copydata`

### 🔴 論点 2: 終わりの道で G5 が成り立たず、load の失敗の理由が落ちうる
**懸念**:
- G5（unload-ack の後は I へ札が来ない）は 2 つの道で成り立たない。⒜ SHIORI の呼び出しの最中に UNLOAD が来た道（今の `TriggerUnload` の腕は ack `[1]` を先に返し、後始末を呼び出しが戻ってから行う）。ack の後も SHIORI は動いていて、問い合わせ・log を出せる。⒝ `flush(2s)` が間に合わなかった道。S の 1 通の上限（5 秒）の方が長く、ack の後に S の送りが届く。
- v4 の load の失敗の理由は HostLog でしか親に届かない（Error Handling の表）。HostLog は S の列を通るが、LOAD の腕は流し切らずに ack 0 を返す。親は ack 0 で `Err` を返して helper と受信窓を落とすので、理由の行が届く前に消えうる（上流の load の規約 3 の「理由は log に届いている」が親の記録に残らない）。
- `Uplink` の止め方（スレッド S をいつ終わらせ、いつ待つか）が書かれていない。従来の口・v3 互換モードと決まった後も S が残る。試験のプロセスで回す `run` が戻った後に S が生きていると、次の試験の受信窓へ札が届く。
**影響**: ② は G5 を前提に書かれる。読めなかったゴーストの理由が記録に残らないのは「記録の無い失敗の道を作らない」に反する。
**提案**: load-ack（成功・失敗とも）と unload-ack の前に必ず流し切る。流し切りが間に合わなければ列を閉じ、捨てた数を `[helper]` の行に残す。G5 は「接続を落とした後は受け側の口は呼ばれない」（`HostInbox` の `Drop` がスレッドを待つ）に言い直し、呼び出しの最中の UNLOAD の道を例外として書く。`Uplink` の `Drop`（列を閉じてスレッドを待つ）を契約に足す。
**Traceability**: 要件 5.5・6.1・6.2・2.3・10.2
**Evidence**: design.md「順の約束」G5・「post・log と終わり」・「Uplink」・「helper の窓と run」の LOAD／UNLOAD の腕・Error Handling の表／`crates/shiori-host32-helper/src/main.rs` の `TriggerUnload` の腕と `finish_deferred_unload`

### 🔴 論点 3: 受信スレッドの終わらせ方が受け側の口の契約だけに頼っている
**懸念**: 設計は「口の契約が破られても、M の送りが `QUERY_TIMEOUT` で戻るので止まり続けない」と書くが、これは M の側だけの話。`HostInbox` の `Drop` は A（shiori アクターのスレッド）でスレッド I を上限なしに待つ。口が戻らなければ、接続を落とす A が止まり、ゴーストの切り替えと終了が固まる。
加えて、I は HOST_RESPONSE を `SMTO_NORMAL` で送る間、届いた送り（S の HOST_POST／HOST_LOG・次の HOST_REQUEST）を入れ子で配る。「口は 1 つずつ呼ばれる」は窓の手続きが入れ子で入る前提で書き直しが要る（今の helper の `HelperShared::proxy` の注釈にある、送りをまたいで借りを持たない決まりと同じもの）。
**影響**: 要件 6 の「終了・切り替えで固まらない」が、② の実装の正しさに丸ごと乗る。
**提案**: `Drop` の待ちに上限を付ける（スレッドの取っ手を上限つきで待ち、過ぎたら error で記録して待つのをやめる）。`HostInbox` の節に、送りをまたいで窓の状態の借りを持たないことと、口の `post`・`log` が HOST_RESPONSE の送りの中で入れ子に呼ばれうることを書く。
**Traceability**: 要件 6.1・6.3・5.2・5.6
**Evidence**: design.md「止まらないことの根拠」の 2 つ目の項・「HostInbox」の Concurrency・「HostRequestSink」の Preconditions／`crates/areka-kanade/src/shiori/real.rs` の `run_shiori_loop`（`Close` で接続を落とす）

## 設計の良い点

- **往復を 1 バイトも変えない切り分け**: SHIORI からの札を別の窓と別のスレッドに分けたので、`ParentMessageWindow` の「窓の手続きの中から相手へ送らない」と kanade の `ShioriBackend`・`run_shiori_loop` を触らずに済む。A の 500ms の手空きの取り出しにも乗らない。
- **上流をそのまま使う線引き**: 開き方だけ今の helper のもの（`LoadLibraryExW` の旗）を保ち、発見の順・post の列・unload の順は `from_library` に任せる。実物の口と照らして食い違いは無かった。受け側の口が `ShioriBackend` を受け取らない形で要件 5.3 を型で守るのも良い。

## 直せば済む小さな点（開発者の決めは要らない）

1. `research.md` の 10.2 と「危うさ」3: `libloading` の口は実在を確かめた（上の節）。取っ手の型は `isize`。設計の Technology Stack の行に写しが要ることを 1 行足す。
2. `helper_select::dll_candidates(shiori_value, host: HelperArch)`: 上流の `TargetArch` は `X64`・`Arm64` だけで x86 が無い。引数を `TargetArch` にするか、`HelperArch::X86` の扱いを書く。
3. Modified Files に載っていない追随先: `crates/areka-ghost/src/shiori_wiring_handshake_tests.rs`（`whoami.exe` を helper に、無い `whatever.dll` を渡す。選び分けが先に失敗するので握手まで届かない）・`shiori_wiring_version_tests.rs`（本番の本文の字面 `spawn(&helper_exe, &helper_dir,` と `probe_version(` の位置を読む）・`shiori_wiring.rs` の中の `nonexistent_helper_exe_fails_via_spawn_step`（文「i686 helper の spawn に失敗」を見る）・`crates/areka-ghost/tests/ghost/snapshot_capture_test.rs`・`crates/areka-ghost/tests/real_pasta_online.rs`（どちらも `real_connect` を呼ぶ）。
4. `crates/shiori-host32-ipc/src/lib.rs` の `framing_tests::msgtag_unknown_is_err` は 6 を知らない札として使っている。6〜9 を足すと赤になるので値を替える。
5. I が答えを送るのをやめる線は定数 `QUERY_TIMEOUT`、helper の上限は `HelperParams::query_timeout`（試験で短くできる）。2 つがずれることを `HostInbox` の節に書く（論点 1 の期限を枠に載せれば消える）。
6. 試験用の v4 DLL は、同じプロセスに 2 つ以上のインスタンスを持てる形にする（`engine_tests`・`v4_inproc` は 1 つの試験のプロセスの中で並んで同じ DLL を読む。上流の `Adapter` は 1 つの表から複数のインスタンスを作れる）。
7. `tools/sync-i686-helper.ps1` の注釈が `classify_helper_image` を名指している。消すのに合わせて直す。

## 要件の受け持ちの確かめ

要件 1〜10 の全部の受け入れ基準が Requirements Traceability の表に在り、部品と口に結び付いている。抜けは無い。上の論点が関わるのは 5.1〜5.5・6.1〜6.3・10.2・10.4 の「上限と終わりの道」だけ。

## 最終判定

**GO**

- 理由: 通常の道で互いに待って止まる輪は無く、上流と `libloading` の口は実物に在り、今の往復と kanade を変えない。3 つの論点は札の枠に 1 項目足すことと、流し切り・待ちの上限・約束の言い直しで閉じ、形の作り直しは要らない。
- 次の一歩: 設計討議で論点 1〜3 を決めて design.md に入れる（論点 1 は札の枠が変わるので先に）。実装は設計の Migration Strategy のとおり、入れ子の往復と上限超えの 2 本を最初に通す。そのとき「上限で戻った後に札が配られる」場合の試験を 1 本足す。
