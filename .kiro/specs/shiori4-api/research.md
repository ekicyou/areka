# ギャップ分析: shiori4-api

> 調べた日: 2026-11-29（本ブランチ・main `5abebc96` の上）。コードは読んだだけ（建てても動かしてもいない）。
> 上流 shiori4 はローカルの `C:\home\maz\git\shiori4`（タグ `v0.1.1`・`c988bc1`）を読んだ。crates.io の 0.1.1 と同じ版の番号。
> コードは「何の定義か」（型名・関数名＋ファイルパス）で指す。
> 本書は情報と選べる道を並べるもので、決めは要件討議と設計で行う。

## 1. まとめ

- **土台はほぼ揃っている**: helper の起こし方（`process_host.rs` の `spawn`・カレントディレクトリ・`job.rs`・`terminator.rs`）、親と helper の往復（`shiori-host32-ipc` の `send_request`・`ResponseSlot`）、版ごとの組み立てと読み分けの分かれ目（`client.rs` の `encode_for`／`parse_for` が `ShioriVersion` で分かれる）、`load` のパスの形（`shiori_wiring.rs` の `helper_load_dir`＝絶対・`\`・末尾に `\`）、配布物の機械の種類の確かめ（`package.ps1` の `check static linking` の段）がもうある。
- **無いもの**: shiori4 の 3 クレートへの依存、helper の中の中継の `Host`・`GhostRuntime` の置き場、IPC の札（問い合わせ・答え・post・log）、親の窓が helper からの札を受けて本体の受け側へ渡す口、DLL の候補と機械の種類からの helper の選び分け、x64・arm64 の helper の建て方と置き場、試験用の v4 DLL、helper の中身を試験のプロセスで回す切り出し。
- **上流の形から来る縛り**: `machine_matches` は x64・arm64 しか確かめられない（x86 は areka が自分で読む）。`load_ghost_with` は自分でライブラリを開き、依存の DLL の探し方が今の helper と違う。`V3Runtime` は要求も応答も UTF-8 の文字列だけ。`libloading`（ISC）が依存に入り、今のライセンスの許可の表（`deny.toml`・`about.toml`）に ISC が無い。
- **一番の山**: 親が SHIORI の応答を待つ間に問い合わせへ答える入れ子の往復。親の窓の今の決まり「窓の手続きの中から相手のプロセスへ送らない」（`parent_window.rs` の責務 3）を崩すか、往復の形を変えるかを設計の最初に決める。もう 1 つ、post・log のように SHIORI の呼び出しの外で届く札は、親が手空きの間は最大 500ms（`IDLE_INTERVAL`）待たされる。
- **見立て**: 規模 L（12〜15 タスクの見立てのまま）。危うさ 中＝入れ子の往復と非同期の札の届き方は新しい形だが、今の往復の型の延長で作れる。

## 2. 今あるもの

### 2.1 helper と IPC

| 置き場 | 中身 | 本 spec との関わり |
|---|---|---|
| `crates/shiori-host32-ipc/src/lib.rs`（603 行） | `MsgTag`＝Hello 1・Load 2・Request 3・Response 4・Unload 5。`try_from_u32` は知らない値を `Err(raw)` で返す。`send_copydata`（要求の向き・`SMTO_ABORTIFHUNG`）と `send_copydata_response`（応答の向き・旗なし）。`send_request`＝`slot.clear → 送る → slot.take` の 1 往復。 | 札を足す所。知らない札を捨てる形（要件 5.8）は今の `IgnoreBad` の型をそのまま使える。 |
| `crates/shiori-host32-helper/src/main.rs`（617 行・bin だけ） | 窓の手続き `handle_message` が LOAD・REQUEST・UNLOAD を受け、REQUEST はその場で `ShioriByteProxy::request` を呼び、`Response` を 1 通だけ返して戻る。`in_dll_call` で呼び出し中の UNLOAD を後回しにする。`wake_self`（自窓へ `PostMessageW(WM_NULL)`）がある。load-ack は 1 バイト（1＝成功・0＝失敗）。`[helper]` の行は標準エラーへ書く。 | v4 の `Host::wake` は `wake_self` と同じ形で作れる。load-ack は読んだ口の種類を運べない（§4 の新しい議題 2）。lib が無いので、試験のプロセスで回すには切り出しが要る（要件 10.2）。 |
| `crates/shiori-host32-helper/src/shiori_proxy.rs`（520 行） | `LoadLibraryExW(dll, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR \| LOAD_LIBRARY_SEARCH_DEFAULT_DIRS)`、読む間だけエラーの窓を止める、`loadu` → `load` の選び分け、`load` に CP_ACP のパス、BOOL は下位 1 バイトで読む。 | 依存の DLL を DLL の置き場から探す。shiori4_host の口（`libloading::Library::new`）はこの探し方をしない（§4 の新しい議題 4）。 |
| `crates/shiori-host32-host/src/parent_window.rs`（463 行） | `classify_inbound` が Hello→記録・Response→受け皿・ほかの既知の札→`IgnoreKnown`（warn）・壊れた札→`IgnoreBad`（warn）。**Response は受け皿に入れてすぐ戻る＝窓の手続きから相手のプロセスへ送らない**のが止まらない形の芯と書いてある。定常時は呼び手が `pump_pending_messages` を周期で呼ぶ。 | 問い合わせ・post・log の札を受ける所。問い合わせに答えるには、この芯を崩すか往復の形を変える（§3 の D2）。 |
| `crates/shiori-host32-host/src/client.rs`（421 行） | `Shiori3Client`。`encode_for`／`parse_for` が `ShioriVersion`（Shiori3・Shiori2）で組み立てと読み分けを分ける。`probe_version` が SHIORI/2.x を見分ける GET Version を 1 往復送る。冒頭の `//!` と `Shiori3Client` の doc と末尾の `// --- 型シーム` に `IShiori` への写像点の注釈が残る（要件 9.4）。 | v4 は `ShioriVersion` に 1 つ足せば kanade を触らずに分けられる（要件 3.5）。 |
| `crates/shiori-host32-host/src/shiori3.rs`・`request_headers.rs` | `build_request` が開始行・`Charset` 行・ID・Reference・ヘッダを組む。`request_of` は 32bit の道と同じプロセスの道が共に使う組み立て。 | v4 は「開始行と Charset を外す」（要件 3.2）。今の `build_request` を割って共通の本体を取り出す形が近い。 |
| `crates/shiori-host32-host/src/process_host.rs`（591 行） | `spawn(helper_exe, load_dir, shiori_name, parent_hwnd)`・`current_dir(load_dir)`・`classify_helper_image`（MZ・PE・機械の種類 0x014c を読む）と `check_helper_image`（i686 でなければ `helper_not_i686` を error!）。`REQUEST_TIMEOUT` 60s・`LOAD_ACK_TIMEOUT` 30s。標準エラーの行は `decode_ansi` で読んで warn へ。 | 機械の種類を読む型がもうある＝DLL の x86 の判定（§2.4）に広げられる。i686 決め打ちの確かめは arch ごとに直す。 |

### 2.2 kanade と結線

- `crates/areka-kanade/src/shiori/real.rs` の `ShioriBackend` と `ShioriConnection { window, helper, negotiator, version }`。`client()` が版を `Shiori3Client::with_version` に渡す 1 か所。`on_idle` が `pump_pending_messages` を呼び、手空きの判定は `IDLE_INTERVAL`＝500ms の `recv_timeout`。
- `crates/areka-ghost/src/shiori_wiring.rs` の `real_connect`: 窓を作る → `spawn` → HELLO → LOAD の ack `[1]` → `probe_version` → `ShioriConnection`。`initial_charset` が descript の `shiori.encoding`・`shiori.forceencoding` から交渉の初期値を決める。`helper_load_dir` は v4 の `load` の形（絶対・OS の区切り・末尾に区切り）をもう満たす。残るのは UTF-8 で渡すことだけで、shiori4_host の `normalize_dir` が UTF-8 でないパスを `InvalidPath` で断る。
- `crates/areka-session/src/boot_config.rs` の `default_helper_exe_path`＝exe の隣の `shiori-host32-helper.exe` 1 つ。`BootConfig.helper_exe` も `ShioriWiring::Helper { helper_exe }` も 1 本のパス。
- `crates/areka-parsers/src/package/model.rs` の `ShioriMount { dir, file, encoding, force_encoding }`。`file` は descript の `shiori` の生の値。
- `ShioriBackend` を実装するのは kanade の `ShioriConnection` のほか、`areka-ghost` の `shiori_inproc.rs`（COM・③ で消す）と `EmptyShiori`。

### 2.3 失敗の伝え方

- 接続の失敗は `real_connect` の `Err(String)` → kanade の `ShioriDown` → `ShioriFault`。
- 切り替えの迎え入れで失敗したら `ghost_switch.rs` の `on_ghost_stopped` が既定のゴースト（`DEFAULT_GHOST_FOLDER`＝emo2）へ 1 回だけ戻す。
- **最初の起動で失敗したとき**は `alert.rs` の `AlertScene::ShioriFault`（タスクダイアログ）＋終了コード 1。要件 1.4・2.3 の「既定のゴーストの台詞で伝える（メッセージボックスは出さない）」と食い違う（§4 の新しい議題 5）。

### 2.4 上流 shiori4 v0.1.1（`shiori4_host`）

| 口 | 形 | 帰結 |
|---|---|---|
| `Host` trait | `Send + Sync + 'static`。`request(&self, &str) -> ShioriResponse`（SHIORI のスレッド・既定は 400）・`accept_post`（任意のスレッド・既定 true）・`on_post(Post)`（pump の中）・`log(i32, &str)`（任意のスレッド）・`wake`（任意のスレッド）。任意のスレッドから呼ばれる口は `GhostRuntime` を落とすスレッドを同期で待たないこと（規約 4）。 | 中継の `Host` の `request` は helper のメインスレッドで動き、親へ同期で聞いてよい。`log` を任意のスレッドから親へ同期で送るのは規約 4 の外れに近い（§3 の D5）。 |
| `GhostRuntime` | `!Send`。`from_library(lib, dir, host)`・`request(&str) -> Result<ShioriOwnedResponse, ShioriStatus>`・`notify`・`pump`。応答は `status` と `body`（バイト列・`as_str` は失敗しうる）。 | 応答の状態とヘッダを親へ運ぶ形は設計で決める（§3 の D7）。UTF-8 でない応答は helper で見分けられる（議題 5）。 |
| `V3Runtime` | `request(&str) -> Result<String, ShioriStatus>`。応答が UTF-8 でなければ `SHIORI_E_INVALID_UTF8`。 | v3 互換モードは要求も応答も UTF-8 だけ（C ヘッダの版 2「文字コードは UTF-8 固定（Charset: UTF-8）」）。今の交渉の初期値（既定 Shift_JIS）のままでは載らない（§4 の新しい議題 1）。 |
| `Post`・`Completer` | `Completer::complete_with(delivery, headers)` は同じインスタンスへイベントを積むだけ（`EventSender` の写し）。 | OnHostComplete は親から普通の要求として送っても同じ働きになる。helper に完了の札を足すかは議題（§4 の新しい議題 3）。 |
| `load_ghost_with(path, dir, host, allowed)` | 自分でライブラリを開く（x86 は `legacy::open_library`＝絶対パスの確かめ＋`Library::new`、ほかは `Library::new`）。V4 → V3 → Loadu → Load。Legacy は呼ばずにライブラリを返す。 | 開き方を選べない。今の helper の `LoadLibraryExW` の旗を保つなら、helper が自分で開いて `GhostRuntime::from_library` → `V3Runtime::from_library` → 従来の口の有無、と同じ順を組む（§3 の D8）。 |
| `shiori_file_candidates(name, os, arch, can_spawn_x64)` | Windows x64 → `x.x64.dll`・`x.dll`。arm64 → `x.arm64.dll`・（`can_spawn_x64` なら）`x.x64.dll`・`x.dll`。ディレクトリの部分は前に残す。 | 要件 1.1・1.2 をそのまま満たす。areka は arm64 で `can_spawn_x64 = true`。 |
| `machine_matches(path, TargetArch)` | `TargetArch` は `X64`・`Arm64` だけ（「x86 は表に無い」）。結果は bool。ARM64EC は x64 に、ARM64X は arm64 に合うと出る。 | **x86 を見分けられない**。要件 1.3・1.4 の「x64・arm64・x86 のどれでもない」を分けるには、areka の `classify_helper_image` と同じ読み方を DLL に当てる（§3 の D9）。 |
| `LegacyRuntime`（x86 の Windows だけ） | `from_library`・`request(&[u8]) -> Vec<u8>`（バイトの芯）・`dir_lossy`。BOOL は 32bit の int で読む。 | 議題 3 の材料（§5）。 |
| 依存 | `shiori4_host` → `shiori4` → `shiori4_abi`・`libloading` 0.8（ISC）・`windows-link`。 | `deny.toml` の `allow` と `about.toml` の `accepted` に ISC が無い＝そのままでは許可の検査が赤（§4 の新しい議題 6）。 |

### 2.5 建て方・配布・試験の道具

- `tools/package.ps1`: helper は i686 だけを建てる（`build i686 helper`）。`ARCHS`（x64・arm64）は本体と中継だけ。`check static linking` の段が exe ごとに期待する機械の種類を照らす＝要件 7.3 は表を広げれば足りる。arm64 の zip は起動を確かめない（既存の決まり）。
- `tools/test-all.ps1`: i686 の helper と偽の DLL 2 つを先に建て、i686 の段で `shiori-host32-helper`・`-ipc` の試験を回す。最後の段 `tools/sync-i686-helper.ps1` が `target\debug\areka.exe` の隣の `shiori-host32-helper.exe` を i686 版に揃える（ワークスペースの建てで x64 版が同じ名前で上書きするため）。
- 試験用の cdylib の探し方: `areka-ghost/tests/ghost/inproc_fixture.rs` が `cargo test --workspace` の建てた `shiori4_testdll.dll` を `deps`／`out` から探す型がある＝試験用の v4 DLL も同じ型で探せる。
- 試験用の COM の DLL の crate 名は `shiori4-testdll`（lib 名 `shiori4_testdll`・③ で消す）。新しい試験用の v4 DLL はこれと名前も出力の DLL 名もぶつからないものにする。

## 3. 要件と今あるものの対応（足りない所）

印: **有**＝今あるものを使う／**欠**＝無い／**調**＝設計の段で調べる／**縛**＝今の作りや上流から来る縛り。

| 要件 | 今あるもの | 足りない所 |
|---|---|---|
| 1.1・1.2 候補の並び | 有: `shiori_file_candidates` | 欠: 呼ぶ所（`real_connect` の `spawn` の前）。`ShioriMount.file` の値を渡す。 |
| 1.3 機械の種類で helper を選ぶ | 有: `machine_matches`（x64・arm64）・`classify_helper_image`（PE を読む型） | 縛: 上流は x86 を判定しない。欠: DLL の機械の種類を x64・arm64・x86・そのほかに分ける純粋な関数（D9）。 |
| 1.4 読めないときの扱い | 有: `Err(String)` → `ShioriDown`・切り替え時は既定へ戻す | 縛: 最初の起動ではタスクダイアログ（§2.3・新しい議題 5）。欠: helper が配布物に無いときの判定と記録。 |
| 1.5 本体で DLL を読まない | 有: 候補と機械の種類はファイルを読むだけ | ― |
| 1.6 32bit の接尾辞なしは今どおり | 有: 今の道 | 縛: i686 の helper の名前と置き場を変えるなら、開発の置き方（`sync-i686-helper.ps1`）と `default_helper_exe_path` が追随する（D10）。 |
| 2.1・2.2 1 つの exe で発見の順 | 有: `load_ghost_with` の順・`ShioriByteProxy` | 欠: helper の中の読み分け。調: 自分で開いて `from_library` で順を組むか、`load_ghost_with` を使うか（D8）。`LoadedGhost::Legacy` で返るライブラリを `ShioriByteProxy` へ渡す口（今は自分で開く口しか無い）。 |
| 2.3 `shiori_get_api` を持つ DLL の失敗で戻らない | 有: `from_library` が `LoadFailed` でライブラリを返さない | 欠: helper の記録と load-ack。 |
| 2.4・2.5 arch ごとの許す口 | 有: `EntryKind` | 欠: arch で許す集合を変える所（`cfg(target_arch)`）。 |
| 2.6 v3 互換モードを 3.0 のテキストの道へ | 有: 3.0 の道 | 縛: `V3Runtime` は UTF-8 の `&str` だけ。今の交渉の初期値が Shift_JIS のゴーストでは要求が UTF-8 にならない（新しい議題 1）。 |
| 2.7 0.0.2 以前を扱わない | ― | 依存の版を 0.1 にするだけ。 |
| 3.1・3.2 同じイベント・開始行と Charset を外す | 有: `build_request`・`request_of`・`encode_for` | 欠: v4 の組み立て（`build_request` の本体を共有して開始行と Charset だけ外す）。縛: `probe_version` の GET Version（SHIORI/2.x の見分け）は v4・v3 互換モードでは送らないのが筋（v3 互換モードの SHIORI は 2.x の要求に 400。新しい議題 2）。 |
| 3.3 応答を 3.0 と同じ意味で | 有: `parse_response`・`map_get_reply` | 欠: helper が状態と本文を親へ運ぶ形（D7）。 |
| 3.4 UTF-8 でない応答 | 有: `ShioriOwnedBytes::as_str` が失敗を返す | 縛: 今の 3.0 の道は読めない字を置き換えて読み、置き換えを記録する（壊れた応答として捨てない）。議題 5（§5）。 |
| 3.5 kanade に分岐を足さない | 有: `ShioriVersion` が `client()` 1 か所で効く | 欠: `ShioriVersion` に v4 を足す（D6）。 |
| 4.1・4.2 別プロセス・同じ環境 | 有: `spawn`・`job.rs`・`terminator.rs` | 調: 依存の DLL の探し方を 3.0 の道とそろえるか（新しい議題 4）。 |
| 4.3 load のパスの形 | 有: `helper_load_dir` が形を満たす | 欠: helper が UTF-8 で `from_library` に渡す（`Path` のまま渡せば上流が整える）。 |
| 4.4 入れた直後に検体で確かめる | 有: 検体の実走の道具 | 3.0 の道のバイト列は `shiori2-protocol` で変えた後で、本 spec では変わらない見込み。 |
| 4.5 1 つの決まったスレッドから | 有: helper は 1 スレッドの窓の輪 | `GhostRuntime` をメインスレッドに置けば満たす。 |
| 5.1・5.2 同期の問い合わせを親へ | 有: `send_request` の入れ子の受け方（REQUEST の待ちの間に RESPONSE を受ける） | 欠: 札・親の窓の受け口・答えを返す道。調: 入れ子の往復の形（D2）。 |
| 5.3 答える間に新しい要求を送らない | 有: 1 往復ずつ（single-in-flight） | 受け側に `ShioriBackend` を渡さなければ形で守れる（D3）。 |
| 5.4 post を非同期に | 有: `wake_self`・`pump` | 欠: post の札。縛: 親は手空きの間 500ms ごとにしかメッセージを取り出さない＝helper のメインスレッドが `SendMessageTimeoutW` で最大 500ms 止まる（D4）。 |
| 5.5 log | 有: `[helper]` の行（標準エラー → warn） | 欠: log の札か、標準エラーの行の形（D5）。 |
| 5.6 受け側の口を 1 か所 | ― | 欠: 口の型と置き場（D3）。 |
| 5.7 ② までの既定 | 有: `Host::request` の既定は Reason の無い 400・`protocol::rejection_response(Some(REASON_FORBIDDEN))` がある | 欠: 既定の受け側。議題 1（§5）。 |
| 5.8 壊れた札を捨てる | 有: `IgnoreBad`・`IgnoreKnown` | 新しい札にも同じ扱い。 |
| 5.9 3.0 と v3 互換モードには口を開かない | 有: `V3Runtime` は host を渡さない | ― |
| 6.1〜6.4 終わらせる | 有: `request_clean_shutdown`・`in_dll_call` の後回し・`terminator` | 欠: v4 の UNLOAD で `GhostRuntime` を落とす（未配送の post は上流が捨てる）。応答の解放の順の縛りは 0.1 で無い。 |
| 7.1・7.2 3 つの arch の helper | 有: `ARCHS`・`HELPER_TARGET` | 欠: x64・arm64 の helper の建てと zip への同梱。議題 4（§5）。 |
| 7.3 機械の種類の確かめ | 有: `check static linking` の段 | 表を広げる。 |
| 7.4 置き場と名前 | 有: exe の隣に 1 つ | 欠: arch ごとの名前と見つけ方（D10）。 |
| 8.1 依存を 1 か所 | 有: `[workspace.dependencies]` | 足す。 |
| 8.3 ライセンスの表記 | 有: `THIRD-PARTY-NOTICES.md`（cargo-about）・`deny.toml` | 縛: `libloading` が ISC（新しい議題 6）。 |
| 9.1〜9.3 壊さない | 有: 今の道の試験 | 3.0 の道のバイト列・`ShioriByteProxy` を変えない範囲で作る。 |
| 9.4 `client.rs` の注釈 | 有: 冒頭の `//!` の「型シーム」節・`Shiori3Client` の doc・末尾の `// --- 型シーム` | 書き直す（`shiori3.rs` の `Method` の doc にも「IShiori Get / Notify」の語がある＝範囲に入れるかは設計で見る）。 |
| 10.1 試験用の v4 DLL | 有: cdylib を探す型（`inproc_fixture.rs`） | 欠: 新しい crate（名前は `shiori4-testdll` と別）。 |
| 10.2 helper の中身を試験のプロセスで | 有: helper の crate の中の窓の試験（`main_loopback_tests.rs`） | 欠: lib への切り出し（bin と lib の 2 つにする・D11）。 |
| 10.3・10.4 実プロセスの往復と入れ子 | 有: `real_helper_test.rs`（i686 の helper） | 欠: x64 の helper と v4 DLL の往復。x64 の helper は `cargo build --workspace` で建つので i686 の先建ては要らない。 |
| 10.5 DLL を読まない判定の試験 | ― | 純粋な関数（候補・機械の種類・発見の順の分類）にすれば固定できる。 |
| 10.6 arm64 の確かめ | 有: arm64 の zip は起動を確かめない前例 | 議題 6（§5）。 |

### 設計で決めること（要件討議へ渡す項目）

- **D1 札の番号と形**: 問い合わせ 6・答え 7・post 8・log 9 のように続けるか。load-ack に読んだ口の種類を載せるか（新しい議題 2）。`property-ipc-transport` が後でこの札を使う（先に決めた方が決める約束）。
- **D2 入れ子の往復の形**: ⒜ 今の形の延長＝helper は REQUEST の窓の手続きの中で SHIORI を呼び、SHIORI の `host.request` で問い合わせを `SendMessageTimeoutW` で送る。親は REQUEST の送りの中で問い合わせを受け、窓の手続きの中で答えを作り、答えの札を応答の向き（旗なし）で送り返す。helper は問い合わせの送りの中で答えを受け皿に受ける。親の窓の「手続きから相手へ送らない」の芯を、答えの札に限って外す（両方が送りの中で待つので、届いた送りは配られる）。⒝ 往復の形を変える＝REQUEST をすぐ返させ、両方が自分のメッセージの輪で答えを待つ。受け側の中身を窓の手続きの外で動かせるが、今の 3.0 の道の往復の形（要件 9.1）も変わる。⒜ が小さい。どちらも上限時間の重ね方（問い合わせの上限 < 要求の上限）を決める。
- **D3 受け側の口の形と置き場**: 親の窓（SHIORI のアクターのスレッド）で同期に呼ばれる口。② の中身がほかのアクターへ聞いて待つとき、そのアクターが kanade → SHIORI を待っていれば互いに待つ。口の型は `shiori-host32-host` に置き、`real_connect` で渡す形が依存の向きに合う。`ShioriBackend` を口に渡さなければ要件 5.3 は形で守れる。
- **D4 非同期の札の届き方**: post・log は SHIORI の呼び出しの外でも届く。親は手空きの間 `IDLE_INTERVAL`（500ms）ごとにしか取り出さない。⒜ helper に送りの列を持ち、メインスレッドで送る（最大 500ms 止まる・その間 SHIORI へ次の要求が来ても輪が止まる）。⒝ helper に送り専用のスレッドを置く（メインスレッドを止めない）。⒞ 親の待ちを `MsgWaitForMultipleObjects` 型にして窓のメッセージで起きる（kanade の `run_shiori_loop` を触る）。⒟ 次の往復に載せて親が取りに来る。値の出し方の方針（変わった時点が helper に分かる＝プッシュ）からは ⒜〜⒞。
- **D5 log の運び方**: ⒜ 札を足す（D4 と同じ届き方の問題を持つ）。⒝ 今の標準エラーの行に形を決めて載せる（任意のスレッドから書けて待たない・規約 4 に素直。ただし親の読み手は `decode_ansi` で読むので、v4 の行は UTF-8 で読み分ける必要がある）。
- **D6 v4 の `ShioriBackend`**: ⒜ `ShioriVersion` に v4 を足し、`client.rs` の `encode_for`／`parse_for` で分ける（kanade は版を渡すだけで変わらない）。⒝ 新しい `ShioriBackend` の実装を `areka-ghost` に置く。⒜ が要件 3.5 に素直。`ShioriVersion` は今 `shiori2.rs` にあり、置き場を移すかも決める。
- **D7 v4 の応答を親へ運ぶ形**: ⒜ helper が `SHIORI/3.0 <状態>` の開始行を付けて 3.0 の応答の形に組み直し、親は `parse_response` をそのまま使う。⒝ 状態をバイトで前に置く専用の形。⒜ なら親の読み分けは今のまま。
- **D8 helper の中の読み分け**: ⒜ helper が `LoadLibraryExW`（今の旗・エラーの窓を止める）で開き、`libloading` の Windows の型を通して `GhostRuntime::from_library` → `V3Runtime::from_library` → `loadu`／`load` の有無の順を自分で組む。従来の口なら開いた取っ手を `ShioriByteProxy` へ渡す口を足す。⒝ `load_ghost_with` を使う（開き方が上流のもの＝依存の DLL の探し方が変わる・`Legacy` のライブラリを `ShioriByteProxy` へ渡す口は同じく要る）。
- **D9 DLL の機械の種類**: `machine_matches` で x64・arm64 を見て、どちらでもなければ areka の PE の読み手で 0x014c かを見る。または初めから areka の読み手 1 つで 3 つに分ける（`classify_helper_image` を広げる）。前者は上流の正本を使い、後者は 1 回の読みで済む。
- **D10 helper の名前・置き場・開発の置き方**: cargo の bin の名前は建てる先に依らず 1 つ。arch ごとの名前（例 `shiori-host32-helper.x64.exe`）にするなら配布の段で名前を付け直すか、置き場をフォルダで分ける。開発の `target\debug` では x64 版が今の名前で建ち、`sync-i686-helper.ps1` が隣を i686 に揃えている。どの名前を本体が探すかで、この道具と `default_helper_exe_path`・`BootConfig.helper_exe`（1 本のパス）の形が変わる。crate 名の `host32` はもう 32bit だけではないが、名前を変えるのは本 spec の外に置くのが小さい。
- **D11 試験の形**: helper の crate を lib と bin に分ける。試験用の v4 DLL の crate 名と出力の DLL 名（`shiori4_testdll.dll` と別）。`shiori4::Ghost` の `export_ghost!` で作る。
- **D12 道具**: `package.ps1` に x64・arm64 の helper の建てと `check static linking` の表、`test-all.ps1` の段（x64 の helper と v4 DLL はワークスペースの建てで建つので、新しい段は要らない見込み）。
- **D13 上限時間**: 問い合わせの上限（helper 側）、親が答えを作る時間を要求の上限（既定 60s）に含めるか、load の間の問い合わせと `LOAD_ACK_TIMEOUT`（30s）。
- **D14 終わらせ方**: UNLOAD を受けたら `GhostRuntime` を落とす。問い合わせの入れ子の中に UNLOAD は来ない（親は 1 往復ずつ）が、`terminator` の強制終了は来うる。
- **D15 x86 の helper の上流の口**: i686 の helper で `load_ghost_with` を使うと、x86 では `legacy::open_library` が絶対パスを求める（今の helper は `load_dir.join(shiori_name)` で絶対になる）。

## 4. 新しい議題（要件で決める必要があるもの）

1. **v4 と v3 互換モードの文字コード**
   - 背景: C ヘッダは v4 も v3 互換モードも UTF-8 固定と決めている。`V3Runtime::request` は `&str` しか受けず、応答も UTF-8 でなければ `SHIORI_E_INVALID_UTF8`。areka は今、descript の `shiori.encoding`・`shiori.forceencoding` から交渉の初期値を決め、何も無ければ Shift_JIS で送る（`shiori_wiring.rs` の `initial_charset`）。
   - 具体例: `shiori,pasta.dll` だけを書いたゴーストの `pasta.x64.dll` が v3 互換モードなら、今の初期値の Shift_JIS で `Charset: Shift_JIS` の要求が組まれ、helper はそれを `&str` にできない（日本語の Reference で壊れる）。`shiori.forceencoding,Shift_JIS` を書いた v4 のゴーストも同じ。
   - 選べる形: ⒜ v4・v3 互換モードでは descript の 2 つのキーを使わず UTF-8 に固定し、キーがあれば無視したことを記録に残す。⒝ キーが UTF-8 以外なら読めなかったゴーストにする。⒞ helper が文字コードを写し替える。
   - 推奨: ⒜。理由: 正本の ABI が UTF-8 固定で、キーは SHIORI/3.0 の書き出しの DLL のためのもの。同じ descript で SSP 向けの 32bit 版（Shift_JIS を名乗りうる）と同梱するので、⒝ だと同梱できない。

2. **読んだ口の種類を親へ知らせることと、SHIORI/2.x の版の確かめ**
   - 背景: 親は LOAD の ack が `[1]` かどうかしか見ず、そのあと `probe_version` で GET Version を送って SHIORI/2.x かを見分ける。helper の発見の結果（v4・v3 互換モード・`loadu`・`load`）は親に届かない。v3 互換モードの SHIORI は SHIORI/2.x の要求に 400 を返す決まり。
   - 具体例: v4 の DLL を読んだのに親がそれを知らないと、要求を 3.0 の形（開始行つき）で組んでしまう。親が版を知る道が要る。
   - 選べる形: ⒜ load-ack の 1 バイトの値で口の種類を分ける（0＝失敗・1＝従来の口・3＝v3 互換モード・4＝v4 など）。⒝ 別の札で知らせる。⒞ 親が要求を送って応答の形から推す。
   - 推奨: ⒜、そして v4・v3 互換モードでは版の確かめ（GET Version）を送らない、と要件に書く。理由: 発見の結果は helper が確かに知っていて、推す必要が無い（プッシュ）。今の `[1]` は従来の口の成功と同じ値に残せるので、3.0 の道のバイト列は変わらない。

3. **post の完了（OnHostComplete）の帰り道**
   - 背景: `shiori4_host` の完了の口 `Completer::complete_with` は、同じインスタンスへイベントを積むだけ。② は「SEND の完了は再生が終わった時に出す」を書く。① の札の一覧（問い合わせ・答え・post・log）には親 → helper の完了の札が無い。
   - 具体例: SHIORI が `Tag: abc` つきの SEND を post し、② が再生の終わりに `OnHostComplete` を返したい。親から普通の要求（`ShioriBackend` の GET）として `ID: OnHostComplete` を送れば、SHIORI は同じものを受け取る。
   - 選べる形: ⒜ 完了は普通の要求として親から送る（helper は `Completer` を使わず捨てる・① は札を足さない）。⒝ 親 → helper の「イベントを積む」札を足し、helper が `EventSender` で積む。
   - 推奨: ⒜。理由: 往復の道が 1 本で済み、応答の台本も今の要求と同じ道で返る（⒝ だと pump の中で出た応答を親へ別に運ぶ札が要る）。要件の Boundary に「完了は ② が普通の要求として送る」と書けば ② が乗れる。

4. **依存の DLL の探し方を SHIORI/3.0 の道とそろえるか**
   - 背景: 今の helper は `LoadLibraryExW` に `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS` を付け、SHIORI が頼る DLL を SHIORI の置き場から探す。`shiori4_host` の `load_ghost_with`・`GhostRuntime::load` は `Library::new`（OS の既定の順）で開き、「探索の場所は変えない」と書いている。
   - 具体例: Python を抱えた v4 の SHIORI が `ghost/master` に `python312.dll` を置く。既定の順でもカレントディレクトリ（`ghost/master`）は探されるが、順は System32 などの後で、同じ名前の DLL が PATH にあればそちらを拾いうる。
   - 選べる形: ⒜ helper が今の旗で開き、`from_library` に渡す（D8 の ⒜）。⒝ 上流の開き方に任せる。
   - 推奨: ⒜。理由: 要件 4.2「SHIORI/3.0 の helper と同じ環境」の狙いそのもので、要件に「依存の DLL の探し方も 3.0 の道と同じ」と足せば設計の選択が固まる。

5. **最初の起動で SHIORI が読めなかったときの伝え方**
   - 背景: 要件 1.4・2.3 は「既定のゴーストの台詞で伝える（メッセージボックスは出さない）」。今は、切り替えの迎え入れの失敗なら既定のゴーストへ戻す（`ghost_switch.rs`）が、最初の起動の失敗はタスクダイアログ（`alert.rs` の `AlertScene::ShioriFault`）＋終了コード 1。
   - 具体例: 前回 `pasta.x64.dll` 入りのゴーストで終わり、次の起動でその DLL が壊れていた（機械の種類が合わない）。今の道ではダイアログが出て終わる。
   - 選べる形: ⒜ 本 spec は今の失敗の道に乗るだけ（切り替えなら既定へ戻る・最初の起動は今のダイアログ）と要件に書き、最初の起動で既定へ戻すことは別の spec にする。⒝ 本 spec で最初の起動の失敗も既定のゴーストへ戻す。
   - 推奨: ⒜。理由: 最初の起動の失敗の扱いは SHIORI の版に依らない話で、v4 だけに入れると 3.0 の道と食い違う。ただし「メッセージボックスは出さない」の方針と食い違う所なので、残すなら `/kiro-discovery` で起票する。

6. **`libloading` の ISC ライセンスを許可の表に足すか**
   - 背景: `shiori4_host` は `libloading` 0.8 に依存し、そのライセンスは ISC（shiori4 自身の `deny.toml` が ISC を許している）。areka の `deny.toml` の `allow` と `about.toml` の `accepted` は MIT・Apache-2.0・Unlicense・Zlib・0BSD・BSD-3-Clause・Unicode-3.0 で、ISC が無い。
   - 具体例: 依存を足しただけで `cargo deny check licenses` が赤になり、`THIRD-PARTY-NOTICES.md` も作れない。
   - 選べる形: ⒜ ISC を 2 つの表に足す（MIT と同じく許しの広いライセンス）。⒝ `shiori4_host` を使わず `shiori4_abi` だけで自前に組む（brief の「自前で ABI を持たない」に反する）。
   - 推奨: ⒜。要件 8.3 に「許可の表に ISC を足す」を書くと、設計とタスクで漏れない。

## 5. 仮置きの議題 1〜6 のコードの根拠

1. **② までの既定の扱い**（要件 5.7）: `Host::request` の上流の既定は Reason の無い 400（`ShioriResponse::bad_request`）で、host-protocol の拒否の形は `protocol::rejection_response(Some(protocol::REASON_FORBIDDEN))` で組める。`accept_post` の既定は全部受け付ける。親の窓は知らない・想定外の札を warn で捨てる型（`IgnoreKnown`・`IgnoreBad`）を持つ。仮置きの「問い合わせは 400＋`Reason: forbidden`・post は記録して捨てる・log は記録」は、この型と上流の口で作れる。post を受け付けて捨てると、完了を待つ SHIORI には完了が来ない（Reason の無い 400 で断る道もある）。どちらにするかは SHIORI の作者から見た違いで決める。
2. **`shiori4-testhost` を CI に入れるか**: testhost は `shiori4_host` の example（`shiori4_host/examples/shiori4-testhost.rs`）で、依存に足しても建たない。使うなら `cargo install` か shiori4 の取り寄せが要り、steering（tech.md）の「テストは通信しない・取り寄せは `sample fetch` の段だけ」に新しい取り寄せを足すことになる。areka の試験は自前の v4 DLL と実の helper で同じ往復を固められる（要件 10.3）。仮置き（入れない）を支える。
3. **従来の道を `LegacyRuntime` へ乗り換えるか**: v0.1.1 の `LegacyRuntime` は x86 の Windows だけ・`request(&[u8]) -> Vec<u8>` のバイトの芯（areka が頼んだ形）・`from_library` を持つ。違い: 開き方が `Library::new`（依存の DLL の探し方が今の helper と違う＝議題 4）、BOOL を 32bit で読む（今の helper は下位 1 バイト。brief のとおり pasta の Rust の `bool` の戻り値で振る舞いが変わりうる）、`load` のパスの扱い（`dir_lossy`）。乗り換えると要件 9.1（バイト列・文字コードの扱いを変えない）の確かめが大きくなる。ただし乗り換えなくても、helper の発見の順で従来の口と分かった後に、開いた取っ手を `ShioriByteProxy` へ渡す口は要る（DLL を 2 回開かないため）。仮置き（乗り換えない）を支える。
4. **配布物の helper の組**（要件 7.2）: `shiori_file_candidates` は x64 の Windows で `.x64.dll` と接尾辞なしだけを並べ、arm64 は出さない＝x64 の zip に arm64 の helper は要らない。arm64 では `can_spawn_x64 = true` で `.x64.dll` を並べるので、arm64 の zip に x64 の helper が要る。接尾辞なしの 32bit の DLL はどちらでも i686 の helper が要る。仮置きの組と合う。
5. **UTF-8 でない v4 の応答**（要件 3.4）: helper は `ShioriOwnedBytes::as_str` の失敗で見分けられる。`V3Runtime` は同じ場合に `SHIORI_E_INVALID_UTF8` を返す（上流の芯は「壊れた文字列は作らない」）。一方、今の 3.0 の道（`parse_response`）は読めない字を置き換えて読み、置き換えを記録して台本を使う。仮置き（捨てる）は上流の v3 互換モードと同じで、3.0 の道とは違う。「SHIORI/3.0 の DLL が同じ応答を返したときと同じ」（要件 3.3）との食い違いをどちらに倒すかが論点。ABI は UTF-8 を規約にしているので、破ったのは SHIORI の側。
6. **arm64 の helper の確かめ**（要件 10.6）: `package.ps1` は arm64 の zip を建てても起動を確かめない（「the launch check covers the x64 zip only」）前例がある。`check static linking` の段が機械の種類を照らす。試験の機械は x64。仮置き（機械の種類を確かめるだけ）を支える。

## 6. 実装の道の候補

### 道 A: 今の helper と host を広げる（推奨の筋）
- helper の crate を lib と bin に分け、lib に「SHIORI を回す中身」（発見の順・中継の `Host`・`GhostRuntime`／`V3Runtime`／`ShioriByteProxy` の持ち分け）を置く。bin は今の `main` のまま。
- `shiori-host32-ipc` の `MsgTag` に札を足し、`parent_window.rs` の `classify_inbound` に腕を足して受け側の口へ渡す。
- `client.rs` の `ShioriVersion` に v4 を足し、`shiori3.rs` の `build_request` の本体を v4 と共有する。
- `real_connect` の `spawn` の前で候補と機械の種類を見て helper を選ぶ。
- ✅ 今の起こし方・終わらせ方・記録・試験の型をそのまま使える。kanade はほぼ触らない。
- ❌ `parent_window.rs` の「窓の手続きから送らない」の芯を答えの札で外す（D2 ⒜）。helper の lib の切り出しで `main.rs` の兄弟の試験のファイル（`main_*_tests.rs` 6 つ）の置き場が動く。

### 道 B: v4 専用の helper と host の型を新しく作る
- v4 だけの新しい crate（helper の lib と親の客）を作り、3.0 の道には触らない。
- ✅ 3.0 の道を壊す危うさが小さい。
- ❌ 開発者の決定 4「helper の exe は 1 つ」に反する（exe を分けないなら同じ crate に入れる）。起こし方・札の読み手が二重になる。

### 道 C: 混ぜる
- 札・起こし方・`ShioriVersion` は道 A で今のものを広げ、helper の中の v4 の部分（中継の `Host`・`GhostRuntime` の持ち方）は helper の crate の中の新しいファイルに分ける。
- ✅ 道 A の再利用を保ち、`main.rs`（617 行）を太らせない。
- ❌ ファイルの境目の決めが要る。

## 7. 規模と危うさ

- 規模: **L**（12〜15 タスク）。札・親の受け口・helper の中身・選び分け・arch の建て・試験用の DLL・試験の各塊が中くらい。
- 危うさ: **中**。新しいのは入れ子の往復（D2）と非同期の札の届き方（D4）。どちらも今の往復の型（送りの間に届いた送りが配られる）の上で作れるが、止まらないことを試験で先に固める必要がある（brief の「設計の段で最初に確かめる」）。

## 8. 設計の段で調べること

- 入れ子の往復で、親が問い合わせの答えを応答の向きで送り返すとき、helper が問い合わせの送りの中で確かに受けられるか（`SMTO_ABORTIFHUNG` の旗の向き・上限時間）。小さな試作で止まらないことを確かめる。
- `libloading` の Windows の型と `HMODULE` の行き来（今の旗で開いた取っ手を `libloading::Library` にする道・`Legacy` で返るライブラリを `ShioriByteProxy` へ渡す道）。
- 親が手空きの間の post・log の届く遅れ（500ms）と helper のメインスレッドの止まりの、どれを許すか（D4）。
- `shiori4::Ghost`・`export_ghost!` で作る試験用の DLL が、問い合わせ・post・log を出す働きを持てるか（`shiori4::protocol::Properties`・post の口）。
- 開発の `target\debug` の helper の名前（D10）と `sync-i686-helper.ps1` の扱い。
- `shiori3.rs` の `Method` の doc など、`client.rs` の外にある `IShiori` の語を要件 9.4 の範囲に入れるか。

---

# 設計の段の調査と決定

> 調べた日: 2026-11-29（本ブランチ・main `5abebc96` の上）。読んだだけで、建てても動かしてもいない（入れ子の往復の試作も動かしていない＝下の「危うさ」の 1）。
> 上の §1〜§8（ギャップ分析）はそのまま残す。ここからは設計の段で足した分。決めの本文は `design.md`。

## 9. まとめ

- **Feature**: `shiori4-api`
- **Discovery Scope**: Extension（今の helper の道を広げる）。ただし §8 の 6 項目は上流と今のコードを読んで 1 つずつ確かめた。
- **Key Findings**:
  - 今の往復が止まらないのは「送りの待ちに入っているスレッドへ届いた送りは、その待ちの中で配られる」働きに頼っている。同期の問い合わせも同じ働きで作れる。親の側で受けるスレッドを shiori アクターから分ければ、shiori アクターの窓の「手続きから相手へ送らない」の決まりも、kanade の待ち方も変えずに済む。
  - 親の shiori アクターは手空きの間 500ms ごとにしかメッセージを取り出さない。往復の外で届く post・log をこの窓へ送ると遅れる。専用の受信スレッドならいつも輪にいるので、押した札がすぐ配られる。
  - 上流の `pump` は、`Completer` を使わなければ SHIORI を呼ばない（post を `on_post` へ渡すだけ）。完了を ② が普通の要求として送る決め（要件の Boundary）と合わせると、helper の輪の中で SHIORI が呼ばれるのは親の REQUEST のときだけになる。
  - 上流の `load_ghost_with` は自分でライブラリを開くので、依存の DLL の探し方が今の helper と変わる。`from_library` と `libloading` の Windows の型（`from_raw`／`into_raw`）で、今の開き方を保ったまま発見の順を組める。
  - 機械の種類の読み手は、記録に値を残すためにも x86 を見分けるためにも areka の側に要る（上流の `machine_matches` は x64・arm64 の真偽だけ）。

## 10. 調べたこと（§8 の項目ごと）

### 10.1 入れ子の往復が止まらないか
- **Context**: brief の Constraints「設計の段で最初に確かめる」。
- **Sources Consulted**: `crates/shiori-host32-ipc/src/lib.rs`（`send_flags`・`send_request`・`ResponseSlot`）、`crates/shiori-host32-host/src/parent_window.rs`（責務 3〜5）、`crates/shiori-host32-helper/src/main.rs`（`handle_message`・`in_dll_call`・`finish_deferred_unload`）、`crates/areka-kanade/src/shiori/real.rs`（`run_shiori_loop`・`IDLE_INTERVAL`・`on_idle`）、`crates/shiori-host32-helper/src/main_response_flavor_hung_cage_tests.rs`（応答の向きの旗の檻）。
- **Findings**:
  - helper は REQUEST を窓の手続きの中で処理し、その中から RESPONSE を親へ送る。親は REQUEST の送りの待ちの中で RESPONSE を受ける。つまり「送りの待ちの中で、届いた送りを配る」は今の本番の道がもう使っている。
  - helper が SHIORI の呼び出しの中から親へ送ると、helper のスレッドは送りの待ちに入り、その間に届いた送り（答え）を配れる。
  - 「応答なし」の打ち切りの旗（`SMTO_ABORTIFHUNG`）は、相手が自分の送りの待ちや長い処理の中にいると誤って切る。今の RESPONSE がこの旗を外しているのと同じ理由で、新しい 4 つの札も旗を外して送る必要がある。
  - 親の shiori アクターの窓で問い合わせを受ける形（ギャップ分析の D2 ⒜）でも止まらないが、受け側の口が窓の手続きの入れ子の中で動き、往復の外の札は 500ms 遅れる。
- **Implications**: 受ける者を専用のスレッドに分ける（`design.md` の「止まらないことの根拠」）。待つ関係は 7 本・輪は helper のメインスレッドと受信スレッドの 1 組だけ・全部に上限時間。上限で戻った送りは取り消されず後で配られるので、締め切りを枠で運ぶ（§14 の 7）。実装の最初に `v4_inproc` の 3 本（入れ子の問い合わせ・上限超え・締め切り切れ）を通す。

### 10.2 `libloading` と `HMODULE` の行き来
- **Sources Consulted**: 上流の `shiori4_host/src/lib.rs`（`GhostRuntime::from_library`・`FromLibraryError::into_parts`・`pub use libloading`）、`discover.rs`（`load_ghost_with`・`legacy`）、`v3.rs`（`V3Runtime::from_library`）、shiori4 の `Cargo.lock`（`libloading` 0.8.9）。
- **Findings**: `shiori4_host` は `libloading` を再輸出している。`libloading` 0.8.9 の `os::windows::Library` は `from_raw(handle)`（unsafe）と `into_raw(self)` を持ち、`libloading::Library` と両向きの `From` で移れる（設計の検証が実物のソースで確かめた）。取っ手の型は `isize`（`type HMODULE = isize;`）で、`windows` クレートの `HMODULE`（ポインタを包んだ型）とは別の型＝`from_raw(h.0 as isize)`・`HMODULE(raw as *mut c_void)` の写しが要る。areka の `Cargo.lock` には今 `libloading` が無く、新しく入る。`from_library` は `NotShiori4`・`Unsupported`・`InvalidPath` のときライブラリを返し、`LoadFailed` では返さない。
- **Implications**: helper は今の `load_library_quiet` で開いた取っ手を包んで渡し、従来の口と決まったら取っ手に戻して `ShioriByteProxy::from_module` に渡す。`libloading` を直には依存に足さない。

### 10.3 post・log の届く遅れ
- **Findings**: 親の shiori アクターの窓へ往復の外で送ると、最大 `IDLE_INTERVAL`（500ms）待つ。helper のメインスレッドから送れば、その間メインスレッドが止まる。任意のスレッドの `log` から同期で送れば、unload が実行中の `log` の戻りを待つ（スレッド規約 4）ので、親の遅れがそのまま unload の遅れになる。
- **Implications**: 親は専用の受信スレッド、helper は送りの列と送りのスレッド。どちらも周期の取り出しを持たない。

### 10.4 `shiori4::Ghost` で作る試験用の DLL
- **Sources Consulted**: 上流の `shiori4/src/lib.rs`（`Ghost`・`Adapter`・`export_ghost!`・`ShioriHostHandle::request_str`／`post_str`／`log`／`poster`）、`shiori4/src/protocol.rs`（`Properties`・`getproperty_request`・`send_post`・`notify_post`）。
- **Findings**: `Ghost::load` が `Option<ShioriHostHandle>` を受け取り、`request_str`・`post_str`・`log` を呼べる。別スレッドからは `poster()` で post と log を出せる。`export_ghost!` は中で `export_shiori!` を呼ぶだけなので、v3 互換モードだけ・load の失敗の検体には `shiori_get_api` を自分で書き出す必要がある（`ShioriApi::new::<Adapter<G>, { 版 }>()` の static を返す形は上流の doc にある）。
- **Implications**: 試験用の DLL 1 つで、名前を変えた写しで v3 互換モードと load の失敗を作る（`design.md` の「試験用の v4 DLL」）。

### 10.5 開発の `target/debug` の helper の名前
- **Sources Consulted**: `tools/sync-i686-helper.ps1`・`tools/test-all.ps1`・`tools/package.ps1`・`crates/areka-ghost/tests/ghost/common.rs`（`resolve_helper_exe`）・`crates/areka-session/src/boot_config.rs`（`default_helper_exe_path`）・`tools/perf/` の道具・`README.md`・`dist/README.txt`・`doc/testing.md`。
- **Findings**: 全体の建ては `target/debug/shiori-host32-helper.exe` に今の機械の arch の helper を作り、最後の段が i686 版で上書きする。上書きの後は cargo が「建て直しは要らない」と見るので、このファイルを x64 の helper として当てにできない。今の名前 `shiori-host32-helper.exe` は道具と文書の 10 か所あまりが字面で持つ。
- **Implications**: 試験と開発が使う helper は、どの arch も明示のターゲットで建てた置き場（`target/<ターゲット>/debug`）から取る。本体が探す名前は 3 つとも接尾辞つきにし、cargo の出力の名前（接尾辞なし）は cargo の置き場の中だけに残す＝道具が cargo の出力を上書きする所が無くなる（§12 の D10）。

### 10.6 `client.rs` の外の `IShiori` の語
- **Findings**: `crates/shiori-host32-host/src/shiori3.rs` の `Method` の doc に「IShiori Get / Notify の wire 表現」が 1 行ある。要件 9.4 は `client.rs` を名指す。
- **Implications**: 同じファイルを別の理由で触るので、この 1 行も直す（要件 9.4 に入れた）。

## 11. 比べた形

| 案 | 中身 | 良い所 | 危うさ・足りない所 | 判定 |
|---|---|---|---|---|
| 専用の受信スレッド（選んだ） | 親に SHIORI からの札だけを受ける窓とスレッドを足す。往復の窓は変えない | 押した札がすぐ届く・往復の道と shiori アクターの窓の決まりが無傷・kanade を触らない | 接続ごとにスレッドが 1 つ増える・受け側の口が shiori アクターと別のスレッドで呼ばれる | 採る |
| shiori アクターの窓で受ける（D2 ⒜） | REQUEST の待ちの中で問い合わせを受け、窓の手続きから答えを送る | 窓もスレッドも増えない | 往復の外の post・log が最大 500ms 遅れる（helper のスレッドも止まる）・窓の「手続きから送らない」の決まりを崩す | 採らない |
| 往復の形を変える（D2 ⒝） | REQUEST をすぐ返し、両方が輪で答えを待つ | 受け側の口を窓の手続きの外で動かせる | 3.0 の道の往復の形も変わる（要件 9.1） | 採らない |
| 親の待ちを窓のメッセージで起こす（D4 ⒞） | `run_shiori_loop` の待ちを替える | スレッドが増えない | kanade に helper のための待ち方を足す（「疎結合の向きでだけ」に反する） | 採らない |
| log を標準エラーの行に載せる（D5 ⒝） | 今の `[helper]` の行に形を決める | 札が要らない | 段階が落ちる・読み手が ANSI で読む・`[helper]` の行（helper 自身の記録）と混ざる | 採らない |

## 12. 設計の決め（D1〜D15）

- **D1 札の番号と形**: 問い合わせ 6・答え 7・post 8・log 9。load-ack は 0 失敗・1 従来の口・3 v3 互換モード・4 v4。LOAD の中身に受信窓の HWND（4 バイト）。問い合わせと答えに通し番号、問い合わせには締め切り（`GetTickCount64` の値・8 バイト）。新しい 4 つの札は、上限で戻っても枠と中身を解放しない送り（`send_copydata_detached`）で送る。v4 の要求は先頭 1 バイトが呼び方、応答は先頭 4 バイトが状態。全部 `shiori-host32-ipc` の `frames.rs` が正本。
- **D2 入れ子の往復**: 専用の受信スレッド（§11）。
- **D3 受け側の口**: `shiori-host32-host` の `HostRequestSink`（`request`・`post`・`log`）。受信スレッドから呼ぶ。`ShioriBackend` を渡さない。組むのは `areka-ghost` の `runtime.rs` の 1 か所。
- **D4 非同期の札**: helper の送りの列＋送りのスレッド → 親の受信スレッド。
- **D5 log**: 札（HostLog・段階つき）。
- **D6 v4 の `ShioriBackend`**: `ShioriVersion::Shiori4` を足し `encode_for`／`parse_for` で分ける。型の置き場（`shiori2.rs`）は動かさない（動かしても働きが変わらない）。
- **D7 v4 の応答の運び**: 状態を数のまま前に置く枠。helper が「SHIORI/3.0 200 OK」の行を作って付ける形は取らない（v4 の状態は戻り値で、負の値＝ABI のエラーがある。行に直すと helper が状態の読み替えを持つことになる）。
- **D8 読み分け**: helper が今の旗で開き、`from_library` の順を自分で組む。順の判定は純粋な関数（`discover.rs`）。
- **D9 機械の種類**: areka の読み手 1 つ（`helper_select::image_machine`）。helper の実行ファイルの確かめも同じ読み手で、起こす前に行う。在る候補のうち、ヘッダを読めない・機械の種類を知らない・今の機械で動かせないものは warn で記録して飛ばし、次の候補へ進む（上流の配布の決まり 5 と同じ）。使える候補が無いときだけ失敗。
- **D10 名前と置き場**: 3 つとも接尾辞つき（`shiori-host32-helper.x86.exe`・`.x64.exe`・`.arm64.exe`）を `areka.exe` の隣に置く。接尾辞なしの名前の helper は配布物に入れず、本体も探さない。起動の設定は「helper を置いたフォルダ」1 つを運ぶ（`BootConfig.helper_dir`・`ShioriWiring::Helper { helper_dir }`）。名前の決まりは `HelperSet::in_dir` の 1 か所。開発では、どの arch も明示のターゲットで建て、`tools/sync-helpers.ps1` が接尾辞つきの名前で隣へ写す。
- **D11 試験の形**: helper を lib と bin に分け `run(HelperParams)` を出す。試験用の v4 DLL は `shiori-host32-testdll-v4`（`shiori_v4.dll`）。
- **D12 道具**: `package.ps1` に 3 つの arch の建てと表、`test-all.ps1` に試験用の v4 DLL（i686）と今の機械の arch の helper の明示の建て、`sync-i686-helper.ps1` を引数で arch を受ける形へ。
- **D13 上限時間**: 問い合わせ 1 つ 10 秒。枠の締め切りはその 100ms 手前。答えの送りは締め切りまでの残り。post と log の送りは問い合わせの上限＋5 秒（15 秒）。load-ack・unload-ack の前の流し切り 2 秒。`Uplink` を落とす待ち 1 秒。`HostInbox` を落とす待ち 5 秒。要求 60 秒・load 30 秒・unload 30 秒は今のまま（問い合わせの時間を含む）。
- **D14 終わらせ方**: UNLOAD で post の受付を閉じる → `GhostRuntime` を落とす → 流し切り（間に合わなければ列を閉じて捨てた数を記録）→ `Uplink` を落とす → ack。load-ack の前にも（成功でも失敗でも）流し切る。最中の UNLOAD は今の後回しのまま（ack が先）。親の `HostInbox` は落とすときにスレッドを 5 秒まで待ち、過ぎたら記録して置いていく。
- **D15 x86 の上流の口**: `load_ghost_with` を使わないので当たらない（絶対パスは今の `load_dir.join(shiori_name)` が満たす）。

## 13. まとめ直し（synthesis）

- **広げて 1 つにしたもの**: 機械の種類の読み手（DLL と helper の実行ファイルで 1 つ）。ヘッダの並びの組み立てとヘッダの読み（3.0 と v4 で 1 つ）。札の中身の枠（親と helper で 1 つ・`property-ipc-transport` も使える形）。
- **作らずに使うもの**: 候補の並び（`shiori_file_candidates`）・v4 と v3 互換モードの読み込みと post の列と unload の順（`GhostRuntime`・`V3Runtime`）・拒否の応答の組み立て（`protocol::rejection_response`）・ライブラリの型（`libloading` の再輸出）。
- **自分で持つものと理由**: 発見の順の判定（上流の `load_ghost_with` は開き方を選べない）・機械の種類の読み手（上流は x86 と値を返さない）。
- **削ったもの**: `spawn` の中の i686 決め打ちの確かめ（選び分けが起こす前に確かめるので二重になる）。親 → helper の完了の札（要件の Boundary）。v4 の応答を 3.0 の全文へ組み直す層。

## 14. 危うさと手当て

1. **入れ子の往復を設計の段で動かしていない** — 根拠は今の本番の道が同じ働きに頼っていることと Win32 の決まり。実装の最初に `v4_inproc` の 3 本を通し、通らなければ D2 を見直す。
2. **受け側の口が shiori アクターを待つと、問い合わせが上限まで止まる** — 口の契約に書き、② の設計で確かめる。破っても 10 秒で 500 が返り、接続を落とす待ちも 5 秒で切り上げる（止まり続けない）。口が締め切りの前に呼ばれて締め切りの後に戻った場合だけは、SHIORI に 500 が返ったのに口の中の働きが済んでいることがある（error で記録・② は書き込みを締め切りより十分短く終える）。
7. **上限で戻った送りは取り消されない**（設計の検証の論点 1）— 締め切りを枠に載せて親が締め切り切れを口へ渡さない・送りのスレッドの上限を問い合わせの上限より長くする・上限で戻った送りの枠と中身を解放しない、の 3 つで受ける。今ある 5 つの札の送りは変えないので、同じプロセスの中で回す試験では A の往復を上限で見捨てない組み方を決まりにする。
3. **`libloading` の取っ手の型（`isize`）と `windows` クレートの `HMODULE` の型の違い** — 口の実在は確かめ済み（§10.2）。写しを 1 か所（`engine.rs`）に閉じる。
4. **`ShioriConnection` を組む試験が持ち物 1 つ分ずれる** — 一覧を grep して全部に `host_inbox: None` を足す。
5. **道具が端末へ出す文を別の道具が字面で読んでいる** — `sync-i686-helper.ps1` の文を変える前に読み手を探す。
6. **helper の lib への切り出しで試験のファイルが動く** — `main_*_tests.rs` の 6 つは `git mv` で名前を変え、中身は変えない（i686 の 42 秒の檻は i686 の段だけ、の条件も保つ）。

## 15. 討議で決まったこと

1. **helper の名前と置き場**: 3 つとも arch の接尾辞つき（`.x86.exe`・`.x64.exe`・`.arm64.exe`）で `areka.exe` の隣。接尾辞なしの名前の helper は配布物にも本体の探し先にも無い。名前を字面で持つ道具（`tools/package*.ps1`・`tools/test-all.ps1`・`tools/sync-helpers.ps1`・`tools/perf`）・試験の窓口（`real-run-kit`）・文書・起動の設定（フォルダを運ぶ形）を同時に直す。追随するファイルの一覧は `design.md` の Modified Files。
2. **使えない候補は飛ばす**: 上流の配布の決まりのとおり、ヘッダを読めない・機械の種類を知らない・今の機械で動かせない候補は警告で記録して次の候補へ進む。使える候補が 1 つも無いときだけ失敗（要件 1.1・1.4・1.7）。選んだ候補に合う helper が無いのは配布物の欠けなので、飛ばさず失敗。
3. **受け側の口は専用の受信スレッドから呼ぶ**: 口のメソッドは同時には動かないが、受信スレッドが答えを送っている間に次の札の呼び出しが入れ子で走る。口は shiori アクターとそれを待つ者を同期で待たない。接続を落とすとき、口の中の呼び出しは 5 秒まで待たれ、戻らなければ置いていかれる。これらは `shiori4-host-requests` の義務として `HostRequestSink` の契約に書いた。
4. **同期の問い合わせの上限は 10 秒**: helper が使う 1 つの値。親は枠の締め切り（その 100ms 手前）に従い、送りのスレッドの上限は 15 秒。
5. **SHIORI がパニックしたとき**: その応答を親へ返してから SHIORI を外し、helper は終了コード 3 で終わる。親は「helper が落ちた」の道（`ShioriDown`）で扱う。
6. **`shiori3.rs` の `Method` の説明の `IShiori` の語**: 本 spec で直す（要件 9.4）。

## 16. 読んだもの・使った手引き

- 上流 shiori4（v0.1.1・ローカルの写し）: `shiori4_host/src/{lib,discover,dist,v3}.rs`・`shiori4/src/{lib,protocol}.rs`・`shiori4_abi/src/lib.rs`（状態の定数）・`doc/textbook/rules.md`（スレッド規約 2〜5・戻り値 2・配布の決まり 5）・`doc/host-protocol.md` 7.5。
- areka: `crates/shiori-host32-{ipc,helper,host}/src/`・`crates/areka-kanade/src/shiori/real.rs`・`crates/areka-ghost/src/{shiori_wiring,runtime}.rs`・`tools/{package,test-all,sync-i686-helper}.ps1`・`deny.toml`・`about.toml`・`.kiro/steering/{roadmap,tech}.md`（ウェーブ C30 の約束）。
- 手引き: `kiro-spec-design` の `design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`。設計の検査（review gate）は 1 回の直しで通った（要件の番号 55 個が全部設計に在る・境界の 4 節・ファイルの計画・部品とファイルの対応）。
- 設計の検証（`design-validation.md`）の 3 つの論点と 7 つの小さな点を、実物（`shiori-host32-ipc` の `send_copydata_with`・`read_copydata`、helper の `TriggerUnload` の腕、`areka-ghost` の `shiori_wiring_*_tests.rs`、`framing_tests::msgtag_unknown_is_err`、`tools/sync-i686-helper.ps1` の説明）と照らして確かめ、全部を design.md に入れた。

## 17. 実装の段の確かめ: 道具の文の読み手

タスク 1.2 の結果。コードは変えていない。探した範囲は `tools/**/*.ps1`・`tools/**/*.py`・`.claude/skills/**`（`SKILL.md`・`procedure.md`・テンプレート・`.ps1`）・`.claude/agents`・`.claude/commands`・`.github/workflows`・`doc`。`` `u{XXXX} ``・`[char]0x..` の逃がしは全 `.ps1` を解いた写しでも照合した（逃がしを使う行は 13 ファイルあるが、どれも日本語の見出し・注釈で、helper・i686・`shiori-host32` を含む行は 0 件。つまり読み手を隠す逃がしは無い）。

探した字面: `shiori-host32-helper`（`.exe` つき・なし）・`MEASURE_HELPER_EXE`・`MEASURE_HELPER_PACKAGE`・`MEASURE_HELPER_TARGET`・`helper.exe`・`placed i686 helper`・`helper is i686`・`cannot place i686 helper`・`helper beside areka.exe`・`i686 helper sync check`・`build i686 artifacts`・`build i686 helper`・`i686 tests (host-32)`・`add i686 target`・`helper=`・`helper_sha256`・`shiori_helper_present`・`32bit SHIORI helper`・`a run without the helper`。

較正: 既知の読み手（kiro-complete が `test-all.ps1` の段名を字面で読む）が下の A-1 として実際に見つかる。検索は 0 件を返す道具ではない。

### 結論

別の道具が端末の文を正規表現・`Select-String`・`-match` で読む読み手は、**「別の `.ps1` が他の道具の端末の文を読む」型では 0 件**。読み手は次の 3 種で、どれも直し先が決まっている。

- 段名・文を文字どおり書き写す文書（スキル・docs）: A・D
- 書き手と同じ `.ps1` が自分の出力を読む自己検査: B・C
- 名前を字面で持つだけの別の `.ps1`（出力は読まない）: E

### A. 8.3（sync の道具・`test-all.ps1` の段）が直す先

| 読み手（ファイル:行） | 字面 | 読む対象 |
| --- | --- | --- |
| A-1 `.claude/skills/kiro-complete/SKILL.md:436` | 段名 `build i686 artifacts`・`i686 tests (host-32)`・`i686 helper sync check`・`i686 helper beside areka.exe`（ほか全段の一覧。目で読む文書で、機械は読まない） | `tools/test-all.ps1` の `Step`／`TestStep` の名前（73・82・87・100 行） |
| A-2 `.claude/skills/kiro-complete/SKILL.md:503` | 段名 `build i686 artifacts` | 同上（赤のときの手当ての案内） |
| A-3 `tools/test-all.ps1:19・29` | 冒頭の段の一覧の文（`sync-i686-helper.ps1`・「隣の helper を i686 版に揃える」） | 書き手と同じファイル |
| A-4 `tools/sync-i686-helper.ps1:3・6・14-17` | 使い方の文と出力の一覧（`placed i686 helper: ` など 5 文） | 同じファイル。道具の名前を変えるなら test-all の段名・`-SelfTest` の呼び出しも揃える |
| A-5 `tools/sync-i686-helper.ps1:129・137・143・149・156・164-165` | `StartsWith('helper is i686: ')`（129）・`StartsWith('placed i686 helper: ')`（137・143）・`StartsWith('cannot place i686 helper: source missing or not i686: ')`（149・156）・`StartsWith('cannot place i686 helper: ')` と `EndsWith('(is areka.exe running?)')`（164-165）（自己検査の `Judge` 6 件） | 同じ道具の自分の出力（書き手は同じファイルの 83 行ほか・一覧は 14-17 行） |
| A-6 `doc/pasta-real-run.md:78` | `helper is i686: ...`・`placed i686 helper: ...`・`sync exit=0` | `sync-i686-helper.ps1` の出力（目で読む文書。これは 9.3 の docs でもある） |

`.ps1` が `sync-i686-helper.ps1` の出力を読む箇所はない。呼ぶ側 `test-all.ps1:87・100` は終了コードだけで判定する（文は読まない）。8.3 は文を変えるなら A-5 の 6 件（129-165 行の `StartsWith`／`EndsWith`）と A-4 の一覧を同時に直し、段名を変えるなら A-1・A-2 を同じ変更で直す。

`StartsWith`・`EndsWith`・`-match`・`-like`・`Select-String`・`Contains`・`-Pattern` と helper・i686・host32 の語が同じ行に並ぶ箇所を `tools`・`.claude`・`.github`・`doc` で引き直した結果は、上の A-5・B-2・B-1・B-4・B-5 と `perf-loop.selftest.ps1:362` だけ。362 の `shared helpers` は perf の道具の共通関数の語で、helper の実行体とは別物（読み手ではない）。

### B. 9.1（`tools/perf`）が直す先

| 読み手（ファイル:行） | 字面 | 読む対象 |
| --- | --- | --- |
| B-1 `tools/perf/perf-loop.measure.ps1:346` | `^\s*shiori_helper_present\s*=\s*(\S+)\s*$` | `invoke-perf-run.ps1:699` が `run-meta.txt` へ書く鍵（別ファイル間の読み書き。鍵名を変えるなら両方） |
| B-2 `tools/perf/perf-loop.build.ps1:74` | `-Pattern '^helper=missing$'` | 同じ `build.ps1:248` が `BUILD.txt` へ書く `helper=` の行 |
| B-3 `tools/perf/perf-loop.build.ps1:267・270` | `$map['helper']` で `BUILD.txt` の `helper` の値を読み戻し（267）、`-eq 'missing'` で A と B を比べる（270）。271 は止めるときの文を組むだけ | 同上 |
| B-4 `tools/perf/perf-loop.selftest2.ps1:671` | `-match 'could not rebuild the 32bit SHIORI helper'` | `perf-loop.build.ps1:102` の警告文 |
| B-5 `tools/perf/perf-loop.selftest2.ps1:644` | `"helper=missing`n"`・`"helper_sha256=-`n"` | `BUILD.txt` の中身 |
| B-6 `tools/perf/perf-loop.selftest.ps1:607・616` | `shiori_helper_present = True`・`shiori_helper_present = true` | B-1 の読み取りの入力の例 |
| B-7 `tools/perf/perf-loop.measure.ps1:71-73`・`perf-loop.build.ps1:23・63・101・223・249`・`perf-loop.selftest.ps1:635-659`・`perf-loop.selftest2.ps1:635-670` | `MEASURE_HELPER_EXE`（`'shiori-host32-helper.exe'`）・`MEASURE_HELPER_PACKAGE`・`MEASURE_HELPER_TARGET` | 値の定義は `measure.ps1:71-73` の 1 か所で、ほかは変数で引く（名前を字面で持つのは定義だけ） |
| B-8 `tools/perf/invoke-perf-run.ps1:665` | `Join-Path $workingDir 'shiori-host32-helper.exe'` | 実行体の隣の helper の有無の判定（名前を字面で持つ。`MEASURE_HELPER_EXE` を使っていない別の持ち方） |
| B-9 `tools/perf/README.md:241・873` | `shiori_helper_present`・`shiori-host32-helper.exe` の語 | 書き写した文書 |
| B-10 `tools/perf/perf-loop.ps1:35` | 使い方の文の `bin-A/{areka.exe, areka.pdb, shiori-host32-helper.exe, BUILD.txt}` | 文書 |

端末の文のうち B-4 だけが「別の読み手」で、他は `run-meta.txt`・`BUILD.txt` の鍵と値。helper の名前を接尾辞つき（`.x86.exe`）にするなら、`MEASURE_HELPER_EXE`（B-7）と B-8 の 2 か所の名前の持ち方を 1 つに寄せるのが本筋。`run-meta.txt` の `shiori_helper_present` と `BUILD.txt` の `helper=` の鍵名は、名前を変えるときだけ B-1〜B-6 を同時に直す（鍵名はそのままにしても読み手は壊れない）。

### C. 9.2（`tools/package*.ps1`）が直す先

| 読み手（ファイル:行） | 字面 | 読む対象 |
| --- | --- | --- |
| C-1 `tools/package.ps1:147・359・366・383` | `'shiori-host32-helper.exe'`（許可する実行体・必須の中身・最上位の並び・機械の種類の表） | 梱包の検査が成果物の名前を字面で持つ |
| C-2 `tools/package.ps1:561・577・586・629` | `$OUT_DIR/$I686/release/shiori-host32-helper.exe`・段名 `build i686 helper` | 書き手の側。3 arch に増やすときに作り直す対象 |
| C-3 `tools/package.selftest.ps1:112` | `'shiori-host32-helper.exe' = $x86` | 偽の梱包の中身の鍵 |

段名 `build i686 helper`（`package.ps1:577`）を字面で読む別の道具・スキル・ワークフローは 0 件（`.claude/skills/release/procedure.md` は道具の引数と終了コードしか読まず、段名・出力文は読まない。`.github/workflows` に helper の語は 0 件）。

### D. 9.3（文書）が直す先

A-6・B-9・B-10 のほか、`.claude/skills/kiro-complete/SKILL.md` の 436・503 行は 8.3 の段名変更と同時に直す（A-1・A-2）。`doc/archive/discussion-260702-m1-roadmap.md` は過去の記録で、読み手ではない（直さない）。

### E. 出力を読まずに名前だけを持つ `.ps1`（直しの漏れ防止）

`tools/app-icon.ps1`・`cursor-art.ps1`・`load-flake.ps1`・`mouse-input.ps1`・`tool-common.ps1` は `helper` の語を含むが、`shiori-host32-helper`・`MEASURE_HELPER*`・`i686` の字面は 0 件（別の意味の語）。`tools/encoding-check.ps1:575` は `test-all.ps1` の関数 `Step` の本体を読むが、段名・helper の語は読まない。

### 後続タスクへの申し送り

- 8.3: 段名を変えるなら A-1・A-2 を同じ変更で。出力の文を変えるなら A-5（`sync-i686-helper.ps1:129-165` の自己検査 6 件すべて: 129・137・143・149・156・164-165 の `StartsWith`／`EndsWith`）と A-4（一覧）を同時に。`.ps1` の呼び出し側は文を読まないので、他の道具は壊れない。
- 9.1: B-1〜B-6 は鍵名・警告文を変えるときだけ同時に直す。名前の持ち方は `MEASURE_HELPER_EXE`（B-7）と `invoke-perf-run.ps1:665`（B-8）の 2 系統あるので、接尾辞つきの名前にするときは両方を直す。
- 9.2: C-1〜C-3 を同時に。段名を読む別の読み手は無い。
- 9.3: A-6・B-9・B-10・D を直す。
