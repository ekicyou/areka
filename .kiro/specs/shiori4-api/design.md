# Design Document: shiori4-api

> 実物の確認は 2026-11-29・本ブランチ（main `5abebc96` の上）。コードは「何の定義か」（型名・関数名＋ファイルパス）で指す。
> SHIORI4 の ABI・host-protocol・DLL の名前の決まりの正本は上流 `ekicyou/shiori4`（v0.1.1）。本書は語を写さず、規約の番号と文書の節で参照する（要件 8.2）。
> 調べた中身と比べた案の詳しくは `research.md` の「設計の段の調査と決定」。本書だけで決めと契約が読めるように書く。

## Overview

**Purpose**: areka が SHIORI4（shiori4 の C ABI）の DLL を、今の SHIORI/3.0 の道と同じ「別プロセスの helper」で読めるようにする。対象はゴーストの作者（x64・arm64 の SHIORI を同梱したい人・SHIORI からベースウェアへ問い合わせたい人）と、プロセス全体の状態を持つランタイムを抱えた SHIORI を書く第三者。

**Users**: ゴーストの作者は descript.txt を書き換えずに `pasta.x64.dll`・`pasta.arm64.dll` を同梱する。areka の開発者（`shiori4-host-requests`＝以下 ②）は、本 spec が作る「本体の受け側の口」に中身を書く。

**Impact**: 1 種類の helper の exe が、shiori4 の発見の順で v4・v3 互換モード・SHIORI/3.0 の書き出しを読み分ける。親と helper の間の札に 4 つ（同期の問い合わせ・その答え・post・log）を足し、親の側に SHIORI からの札だけを受ける専用の窓とスレッドを足す。kanade の窓口 `ShioriBackend` と SHIORI/3.0 の道のバイト列は変えない。

### Goals
- descript.txt の `shiori` から、shiori4 の配布の決まりの候補の順で DLL を選び、ファイルのヘッダの機械の種類で helper（x86・x64・arm64）を決めて起こす。
- helper が v4・v3 互換モード・`loadu`・`load` を発見の順で読み分け、どの口で読んだかを親へ知らせる。
- v4 の要求を SHIORI/3.0 の組み立てと共有して作り、応答を SHIORI/3.0 と同じ意味で読む。
- `host.request`・`host.post`・`host.log` を、互いに待って止まらない形で親へ運び、1 か所の受け側の口へ渡す。
- 3 つの arch の helper を建てて両方の配布物に入れる。
- 上の全部を、DLL を読まない純粋な判定の試験・試験のプロセスの中で回す試験・実際の helper のプロセスの試験で固定する。

### Non-Goals
- 問い合わせ・post・log に答える中身、kanade の待ちの列、OnHostComplete（②）。
- COM の面・`ShioriWiring::InProc`・試験用の COM の DLL の撤去、封筒と文書の書き直し（`shiori4-com-retire`＝以下 ③）。
- 従来の書き出しの道を shiori4 の `LegacyRuntime` へ乗り換えること。SHIORI/3.0 の道の要求・応答・`load` のバイト列を変えること。
- 最初の起動で SHIORI を読めなかったときに既定のゴーストへ戻すこと（今の失敗の道に乗る）。
- 同じプロセスで SHIORI を動かす製品の道。`shiori4-testhost` の取り込み。

## Boundary Commitments

### This Spec Owns
- 親と helper の間の札の規約（`MsgTag` の 6〜9・LOAD の中身・load-ack の値・v4 の要求と応答の枠）。`property-ipc-transport` はこの番号と枠を使う。
- helper の中の読み分け（発見の順・arch ごとに許す口）と、v4・v3 互換モードの SHIORI を回す働き、SHIORI からの札を親へ運ぶ働き。
- 親の側の「SHIORI からの札の受信窓」（専用スレッド）と、本体の受け側の口の型 `HostRequestSink`、② が着くまでの既定の受け側。
- DLL の候補・機械の種類・helper の選び分け（純粋な関数と、それを呼ぶ結線）。helper の置き場と名前の決まりと、それを本体へ渡す起動の設定の形（helper のフォルダ 1 つ）。開発の `target` の下で各 arch の helper を建てて置く道具。
- v4 の要求の組み立てと応答の読み（`ShioriVersion::Shiori4`）。
- x64・arm64・i686 の helper の建て方と配布物への同梱、その機械の種類の確かめ。
- 試験用の v4 DLL と、helper の中身を試験のプロセスで回す入口。

### Out of Boundary
- 受け側の口の中身（プロパティ・SEND／NOTIFY・完了・安全度のヘッダ）＝②。本 spec は口へ渡すところまで。
- kanade の `ShioriBackend` の形と `run_shiori_loop`（触らない）。`ShioriConnection` に持ち物を 1 つ足すだけ。
- SHIORI/3.0 の書き出しの DLL の開き方・呼び方（`ShioriByteProxy` の働きは変えず、開いた取っ手を受け取る入口だけ足す）。
- `crates/shiori-abi/`・`crates/shiori4-testdll/`・`shiori_inproc*.rs`（消さない・触らない）。

### Allowed Dependencies
- `shiori4_abi`・`shiori4`・`shiori4_host`（crates.io・0.1 系・ワークスペースで 1 か所にピン）。フォークも `[patch]` もしない。
- `shiori-host32-helper` → `shiori-host32-ipc`・`shiori4_host`。`shiori-host32-host` へは依存しない（今の向きのまま）。
- `shiori-host32-host` → `shiori-host32-ipc`・`shiori4_host`（候補の並びと host-protocol の語の組み立てだけ。親のプロセスでは DLL を開く口を呼ばない）。
- `areka-ghost` → `shiori-host32-host`（今のまま）。`areka-kanade` の `shiori/real.rs` だけが host32 の型を import する決まりを保つ。
- 試験用の v4 DLL → `shiori4`（高水準層）。
- 受け側の口の型に `ShioriBackend`・kanade の型を持ち込まない（口から SHIORI を呼び返せない形を型で保つ）。

### Revalidation Triggers
- `MsgTag` の番号・各札の枠・load-ack の値を変えたとき（② と `property-ipc-transport` が確かめ直す）。
- `HostRequestSink` のメソッド・呼ばれるスレッド・入れ子で呼ばれうる決まり・問い合わせの締め切りの決め方（`QUERY_TIMEOUT`・枠に載せる締め切り）を変えたとき（②）。
- helper の置き場と名前の決まりを変えたとき（`HelperSet::in_dir`・`tools/package.ps1`・`tools/test-all.ps1`・`tools/sync-helpers.ps1`・`tools/perf`・`real-run-kit`・文書）。
- shiori4 の版を 0.1 系の外へ上げたとき（二進互換と発見の順の確かめ直し）。
- `ShioriConnection` の持ち物の並びを変えたとき（kanade の実 helper の試験）。

## Architecture

### Existing Architecture Analysis
- 親の往復は、shiori アクターのスレッドが `ParentMessageWindow::send_request` で `SendMessageTimeoutW` に入り、待つ間に helper の RESPONSE が同じ窓の手続きへ配られる形（`parent_window.rs` の責務 3・4）。窓の手続きは受け皿へ入れてすぐ戻り、相手のプロセスへは送らない。
- helper は REQUEST を窓の手続きの中で処理し、RESPONSE を 1 通だけ返して戻る。`in_dll_call` の間に来た REQUEST は 500、UNLOAD は後回し（`shiori-host32-helper/src/main.rs`）。
- 親の shiori アクターは手空きの間 `IDLE_INTERVAL`（500ms）ごとにしかメッセージを取り出さない（`run_shiori_loop`）。往復の外で helper が親のこの窓へ送ると、最大 500ms 待たされる。
- 版ごとの組み立てと読みは `client.rs` の `encode_for`／`parse_for` の 2 か所だけで分かれる。kanade は `ShioriConnection.version` を渡すだけ。
- helper の機械の種類の確かめ（`process_host.rs` の `classify_helper_image`）は i686 決め打ちで、合わなくても記録だけして起こす。
- helper の実行ファイルは `areka.exe` の隣の決まった名前 1 つで、起動の設定（`BootConfig.helper_exe`・`default_helper_exe_path`）は 1 本のパスを運ぶ。開発の `target/debug` では、全体の建てが同じ名前で今の機械の arch 版を作り、道具（`tools/sync-i686-helper.ps1`・`real-run-kit`）が i686 版で上書きする。上書きの後は cargo が建て直しは要らないと見るので、そのファイルの中身は名前から分からない。

### Architecture Pattern & Boundary Map

**選んだ形**: 今の往復（REQUEST／RESPONSE）は 1 バイトも変えずに残し、**SHIORI からの札（問い合わせ・post・log）は、親の側の専用のスレッドが持つ別の窓で受ける**。helper の側は、同期の問い合わせを SHIORI のスレッドから直に送り、post と log は送り専用のスレッドから送る。

```mermaid
graph LR
  subgraph Parent[areka 本体のプロセス]
    K[kanade] --> A[shiori アクターのスレッド A<br/>ParentMessageWindow]
    I[受信スレッド I<br/>HostInbox の窓] --> SINK[HostRequestSink<br/>受け側の口]
    SINK -.② が中身を書く.-> BODY[sylphya / kanade / tracing]
  end
  subgraph Helper[helper のプロセス x86 / x64 / arm64]
    M[メインスレッド M<br/>helper の窓 + ShioriEngine]
    S[送りのスレッド S<br/>Uplink]
    X[SHIORI のワーカースレッド]
    DLL[SHIORI の DLL]
    M --- DLL
    X -. post / log .-> Q[(送りの列)]
    M -. on_post / log .-> Q
    Q --> S
  end
  A -- LOAD / REQUEST / UNLOAD --> M
  M -- HELLO / RESPONSE --> A
  M -- HOST_REQUEST --> I
  I -- HOST_RESPONSE --> M
  S -- HOST_POST / HOST_LOG --> I
```

**Architecture Integration**:
- 選んだ理由: 変わった時点（SHIORI が札を出した時点）は helper が知っているので、親が取りに行かず helper が押す。受ける側がいつもメッセージを取り出しているスレッドなら、押した札はすぐ配られる。shiori アクターのスレッドは往復の外では取り出さないので、そこへ届けると遅れるか、kanade の待ち方を変えることになる。
- 責務の分かれ目: A は「SHIORI を呼ぶ往復」だけ、I は「SHIORI から呼ばれる札」だけ。M は SHIORI を呼ぶ唯一のスレッド、S は非同期の札を送るだけ。
- 保つもの: 往復は 1 つずつ・窓の手続きは A の窓では相手へ送らない・送りは全部上限時間つき・壊れた札は記録して捨てる・`ShioriBackend` の形。
- 新しく要るもの: 受信スレッド I（往復の外でも札を受ける者が要る）・送りのスレッド S（shiori4 のスレッド規約 4＝post と log は写してすぐ返る）・`ShioriEngine`（3 種類の口の持ち分け）。
- steering との整合: kanade に helper のための分岐を足さない・1 フレーム待ちや周期の取り出しで解かない・記録の無い失敗の道を作らない・外部クレートはそのまま使う。

### 止まらないことの根拠（往復の形）

スレッドと「誰が誰を待つか」は次の 7 本だけ。どれも上限時間つき（送りは `SendMessageTimeoutW`・スレッドの待ちは上限つきの待ち）。

| 待つ側 → 待たれる側 | 札 | 上限 | 待たれる側が配れる理由 |
|---|---|---|---|
| A → M | LOAD／REQUEST／UNLOAD | 30s／60s／30s（今のまま） | M はメッセージの輪か、送りの待ちの中 |
| M → A | RESPONSE（load-ack・unload-ack を含む） | 5s（今のまま） | A は自分の送りの待ちの中で、届いた送りを配る |
| M → I | HOST_REQUEST | 問い合わせの上限（製品は `QUERY_TIMEOUT`＝10s） | I はいつも `GetMessage` の輪にいる |
| I → M | HOST_RESPONSE | 枠の締め切りまでの残り（締め切りを過ぎたら送らない） | M は HOST_REQUEST の送りの待ちの中で、届いた送りを配る |
| S → I | HOST_POST／HOST_LOG | 問い合わせの上限＋5s（製品は 15s） | I はいつも輪にいる。I が 1 つの問い合わせに使う時間（締め切りまで）より長く待つ |
| M → S | load-ack・unload-ack の前の流し切り待ち／`Uplink` を落とすときの待ち | 2s／1s | S は列を空にして合図を返すだけ。間に合わなければ M は列を閉じて先へ進む |
| A → I | `HostInbox` を落とすときのスレッドの待ち | 5s | 過ぎたら A は error で記録して待つのをやめる |

- **輪になるのは M と I の 1 組だけ**で、形は今の A と M の組（REQUEST の待ちの中で RESPONSE を受ける）と同じ。Windows は、送りの待ちに入っているスレッドへ届いた送り（キューを通らないメッセージ）を、その待ちの中で窓の手続きへ配る。今の RESPONSE の受け方が頼っているのと同じ働き。
- **I は A も S も待たない**。I が待つのは受け側の口の戻りと、HOST_RESPONSE の送り（締め切りまで）だけ。受け側の口は「A（shiori アクター）とそれを待つ者を同期で待たない」ことを契約にする（`HostRequestSink` の節）。契約が破られても止まり続けない: M の送りは問い合わせの上限で戻って SHIORI に 500 が返り、S の送りも上限で戻り、接続を落とす A の待ち（`HostInbox` の `Drop`）も 5s で切り上げる。
- **A は I も S も待たない**。A の往復の時間は、SHIORI が出した問い合わせの時間を含む（今の `REQUEST_TIMEOUT` の中に入る）。
- **任意のスレッドからの post・log は誰も待たない**（列に積むだけ）。unload が実行中の post・log の戻りを待っても、M を待つ者がいないので互いに待たない（スレッド規約 4）。
- **旗**: 新しい 4 つの札は全部、今の応答の向きの送り（`send_copydata_response`＝`SMTO_NORMAL`・上限時間だけ）で送る。M は SHIORI の呼び出しの間メッセージを取り出さず、I も受け側の口の中では取り出さないので、「応答なし」の打ち切り（`SMTO_ABORTIFHUNG`）はどちらの向きでも誤って切るだけになる。
- **上限で戻った送りのうち、受け手が手を付けた後のものは遅れて読まれる**: 別のスレッドへの `SendMessageTimeoutW` が上限で戻ったとき、受け手がまだ窓の手続きへ配っていない札は OS が取り消し、受け手には一度も届かない（実装の段で測った。締め切り切れの問い合わせは、ふつう受信窓に届かないまま SHIORI に 500 が返る）。配り始めた後に上限が来た札だけは、送り手が戻った後も受け手が中身を読み続ける。また、締め切り（上限−100ms）を過ぎてから上限までの隙間に配られた問い合わせは、締め切り切れのまま受信窓に届く。これを 3 つの決まりで受ける。
  1. **締め切りを枠に載せる**: HOST_REQUEST の枠に、通し番号と締め切り（`GetTickCount64` の値＝機械全体で同じ時計。送った時刻＋問い合わせの上限−100ms）を載せる。I は、受け取った時点で締め切りを過ぎている問い合わせを受け側の口へ渡さず、warn で記録して捨てる。口が戻った時点で締め切りを過ぎていれば答えを送らず error で記録する。helper は待っている番号の答えだけを受け取る。締め切りは helper が決めて枠で運ぶので、親の側に「上限の定数」は要らず、helper の上限（試験で短くできる）と親の線がずれない。
  2. **送りのスレッドの上限は問い合わせの上限より長い**（＋5s）。I が 1 つの問い合わせにかかりきりの間に出た post・log を、S が「失敗」と書いた後で届く、という食い違いを通常の道で起こさない。それでも上限で戻ったら、記録の文は「届いたか分からない（後で配られることがある）」にする。
  3. **上限で戻った送りの枠と中身は解放しない**: 新しい 4 つの札は `send_copydata_detached` で送る。`COPYDATASTRUCT` と中身をヒープに置き、上限で戻ったときは解放せずに手放す（漏らす）。別のプロセスへの送りでは OS がもう写しているので害が無く、同じプロセスの中の送り（試験のプロセスで helper を回す道。WM_COPYDATA は写されずポインタがそのまま渡る）では、後から配られても読む先が生きている。漏れるのは上限で戻った送り 1 通ぶん（枠 1 つと中身）で、起きたら記録に残す。

### 順の約束

- **G1**: 1 回の SHIORI の呼び出し（load・request・notify）の中の問い合わせは、SHIORI が出した順に 1 つずつ、答えか 500 が返り、全部がその呼び出しの RESPONSE より前に終わる。受け側の口が呼ばれるのは、その問い合わせの締め切りの前だけ（待ち行列で締め切りを過ぎた問い合わせは口へ渡らない＝「SHIORI に 500 を返した後で口が呼ばれる」は無い）。口が締め切りの前に呼ばれ、締め切りを過ぎて戻った場合だけは、SHIORI に 500 が返り、口の中の働きは済んでいることがある（口の契約の違反・error で記録）。
- **G2**: post どうしは SHIORI が出した順（受け付けた順）で受け側の口に届く。同じスレッドが出した log どうしも出した順で届く。
- **G3**: post と log の間の順・post／log と RESPONSE の間の順は約束しない（post は shiori4 の決まりで、出した呼び出しの外＝`pump` で届く。RESPONSE は A へ、post と log は I へ届き、スレッドが違う）。② はこの前提で書く。
- **G4**: 受け側の口の `request` が呼ばれる時点で、M はその問い合わせの送りの待ちの中にいて、SHIORI は呼び出しの中にいる（問い合わせは SHIORI の呼び出しの中でしか出ない＝shiori4 の芯が、呼び出しの外・別スレッドからの `host.request` を `SHIORI_E_WRONG_THREAD` で返す。口が呼ばれるのは締め切りの前だけ＝G1）。その間 A は往復の待ちの中にいる。受け側の口は `ShioriBackend` を受け取らないので、口から新しい要求は送れない。例外は A の往復そのものが上限（今の 60s）で戻った後で、このとき A は次の要求を送りうるが、helper は `in_dll_call` の間の REQUEST を SHIORI へ渡さず 500 で返す（今の決まり）＝その SHIORI が入れ子で呼ばれることは無い。
- **G5**: 接続（`ShioriConnection`）を落とした後に、受け側の口が新しく呼ばれることは無い（`HostInbox` の `Drop` が止める印を立て、それより後に届いた札は口へ渡さない。落とす時点で口の中にいた呼び出し 1 つは、戻るまで続きうる）。通常の道では、helper は load-ack・unload-ack の前に送りの列を流し切るので、ack より後に札は届かない。ack の後にも札が届きうるのは 2 つの道だけ: ⒜ SHIORI の呼び出しの最中に UNLOAD が来た道（今の決まりで ack を先に返し、後始末は呼び出しが戻ってから。それまで SHIORI は問い合わせ・log を出せる）、⒝ 流し切りが上限に間に合わなかった道（列を閉じ、捨てた数を記録する。送りかけの 1 通は後で届きうる）。② は「unload の ack の後は来ない」を前提にせず、この G5 を前提にする。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| SHIORI4 の ABI と芯 | `shiori4_abi`・`shiori4`・`shiori4_host` 0.1（crates.io） | helper の中で v4・v3 互換モードを読む・候補の並び・host-protocol の語の組み立て | 3 つとも `[workspace.dependencies]` に同じ版で書く。0.0.x を混ぜない |
| DLL の開き方 | `shiori4_host::libloading`（0.8・再輸出）の Windows の型 | helper が今の旗で開いた取っ手を `GhostRuntime::from_library` へ渡す | `libloading` を直には依存に足さない。ISC を許可の表に足す。`os::windows::Library::from_raw`／`into_raw` は 0.8.9 に在り、取っ手の型は `isize`（`windows` クレートの `HMODULE` とは別の型）なので、`h.0 as isize`・`HMODULE(raw as *mut c_void)` の写しが要る |
| 親と helper の通信 | WM_COPYDATA（`shiori-host32-ipc`） | 札 6〜9 と枠の足し | Windows だけ（範囲外の変更なし） |
| 窓とメッセージの輪 | `wintf-winmsg-executor`（今のまま） | 受信スレッド I の窓 | 新しい依存なし |
| 試験用の DLL | `shiori4::Ghost`・`shiori4::Adapter` | 起動・挨拶・終了と問い合わせ・post・log | 新しい crate |
| 配布と試験の道具 | PowerShell（`tools/*.ps1`） | 3 つの arch の helper の建て・同梱・確かめ | 端末へ出す文は ASCII のまま |

## File Structure Plan

### Directory Structure
```
crates/
├── shiori-host32-ipc/src/
│   ├── lib.rs                  # MsgTag に 6〜9 を足す・frames の公開
│   ├── frames.rs               # 新: 札の中身の枠（LoadAck・LoadParams・V4Call・V4Reply・HostQuery・HostReply・HostLogFrame）と QUERY_TIMEOUT・上限で戻っても解放しない送り send_copydata_detached
│   └── frames_tests.rs         # 新: 枠の組み立てと読みの往復・壊れた枠
├── shiori-host32-helper/
│   ├── Cargo.toml              # [lib] と [[bin]] の 2 つ・shiori4_host を足す
│   └── src/
│       ├── lib.rs              # 新: run(HelperParams) -> 終了コード・モジュールの宣言
│       ├── main.rs             # 引数と環境の読み→ run を呼ぶだけに痩せる
│       ├── log.rs              # 新: helper_log（main.rs から移す）
│       ├── window.rs           # 新: HelperShared・handle_message・HelperMessageWindow（main.rs から移す）＋ HOST_RESPONSE の腕・pump
│       ├── window_*_tests.rs   # main_*_tests.rs の 6 つを名前を変えて移す（中身は今のまま＋v4 の分）
│       ├── discover.rs         # 新: 発見の順の純粋な判定と、arch ごとに許す口
│       ├── discover_tests.rs   # 新
│       ├── engine.rs           # 新: ShioriEngine（V4／V3／Legacy の持ち分け・読み込み・要求・pump・閉じる）
│       ├── engine_tests.rs     # 新: 試験用の v4 DLL を直に読む試験（x64 と i686 の両方で走る）
│       ├── relay_host.rs       # 新: RelayHost（shiori4_host::Host の実装）と QuerySlot
│       ├── uplink.rs           # 新: Uplink（送りの列と送りのスレッド S）
│       ├── uplink_tests.rs     # 新
│       └── shiori_proxy.rs     # open と from_module に割る（load は 2 つを続けて呼ぶ・働きは変えない）
├── shiori-host32-host/
│   ├── Cargo.toml              # shiori4_host を足す・dev に helper の lib と試験用の v4 DLL
│   ├── src/
│   │   ├── helper_select.rs    # 新: 候補・機械の種類・HelperArch・HelperSet・select
│   │   ├── helper_select_tests.rs
│   │   ├── host_sink.rs        # 新: HostRequestSink・HostAnswer・RejectingHostSink
│   │   ├── host_sink_tests.rs
│   │   ├── host_inbox.rs       # 新: HostInbox（受信スレッド I と窓）
│   │   ├── host_inbox_tests.rs
│   │   ├── shiori4.rs          # 新: v4 の要求の組み立てと応答の読み
│   │   └── shiori4_tests.rs
│   └── tests/v4_inproc.rs      # 新: helper の中身を試験のプロセスのスレッドで回す往復（入れ子の問い合わせ・post・log・unload）
├── shiori-host32-testdll-v4/   # 新 crate: 試験用の v4 DLL（lib 名 shiori_v4・cdylib＋rlib）
│   ├── Cargo.toml
│   └── src/lib.rs
└── areka-ghost/tests/ghost/
    ├── shiori4_fixture.rs      # 新: 試験用の v4 DLL を置いたゴーストの組み立てと helper の場所
    └── shiori4_helper_e2e_test.rs  # 新: 実際の helper のプロセスで起動〜挨拶〜終了・受け側の口まで
```

### Modified Files
- `Cargo.toml`（根）— `[workspace.dependencies]` に shiori4 の 3 クレート・`members` に試験用の v4 DLL。`Cargo.lock` が動く（ウェーブの席）。
- `deny.toml`・`about.toml` — 許すライセンスに `ISC`。`THIRD-PARTY-NOTICES.md` — 作り直し。
- `crates/shiori-host32-host/src/shiori3.rs` — `build_request` から「開始行と Charset の後のヘッダの並び」を関数に取り出し、v4 と共有する。応答のヘッダの読みも関数に取り出す。出るバイト列は変えない。
- `crates/shiori-host32-host/src/shiori2.rs` — `ShioriVersion` に `Shiori4` を足す（`as_str` の腕）。型の置き場は動かさない。
- `crates/shiori-host32-host/src/client.rs` — `encode_for`／`parse_for` に v4 の腕。冒頭の `//!` の「型シーム」節・`Shiori3Client` の doc の型シームの節・末尾の `// --- 型シーム` の 2 行を、今の道（kanade の窓口と helper の道・版で分かれる 2 か所）の言葉に書き直す。
- `crates/shiori-host32-ipc/src/lib.rs` — `MsgTag` に 6〜9。中の試験 `framing_tests::msgtag_unknown_is_err` は 6 を「知らない札」に使っているので、値を 10 以上へ替える。
- `crates/shiori-host32-host/src/error.rs` — `ShioriError::Abi { status: i32 }` を足す。
- `crates/shiori-host32-host/src/process_host.rs` — i686 決め打ちの `classify_helper_image`・`report_helper_image`・`check_helper_image` と `process_host_image_tests.rs` を消す（機械の種類の確かめは `helper_select.rs` が起こす前に行い、合わなければ起こさない）。`spawn` の形は変えない。
- `crates/shiori-host32-host/src/lib.rs` — 新しい型の公開。
- `crates/areka-kanade/src/shiori/real.rs` — `ShioriConnection` に `host_inbox: Option<HostInbox>` を最後の持ち物として足す。ほかは触らない。
- `crates/areka-kanade/tests/kanade/real_helper_test.rs` ほか `ShioriConnection` を組む試験 — 持ち物 1 つ分の追随。
- `crates/areka-ghost/src/shiori_wiring.rs` — `real_connect` に選び分け・受信窓・load-ack の読み分け・v4／v3 互換モードの文字コードの固定を入れる。引数の形と手順が変わるので、次を追随させる: 同じファイルの中の試験（`nonexistent_helper_exe_fails_via_spawn_step` は文「i686 helper の spawn に失敗」を見ている。選び分けが起こす前に helper の無いことを見つけるので、見る文と試験の名前を選び分けの失敗へ直す）・`shiori_wiring_charset_tests.rs`・`shiori_wiring_handshake_tests.rs`（`whoami.exe` を helper に、無い `whatever.dll` を渡している。選び分けが先に失敗して握手まで届かなくなるので、在る DLL の見出しと `HelperSet::explicit` で握手まで届く形に組み直す）・`shiori_wiring_version_tests.rs`（本番の本文の字面 `spawn(&helper_exe, &helper_dir,` と `probe_version(` の位置を読んでいる。`spawn` の字面は変わり、`probe_version` は従来の口の腕の中へ移るので、読む字面と順の決まりを直す）。
- `crates/areka-ghost/tests/ghost/snapshot_capture_test.rs`・`crates/areka-ghost/tests/real_pasta_online.rs` — どちらも `real_connect(helper_exe, …)` を呼ぶ。`HelperSet::explicit`（cargo が建てた置き場）と既定の受け側を渡す形へ。
- `crates/areka-ghost/src/runtime.rs` — `ShioriWiring::Helper { helper_exe }` を `ShioriWiring::Helper { helper_dir }`（helper を置いたフォルダ）に替え、その腕で `HelperSet::in_dir(&helper_dir)` と既定の受け側を渡す（受け側を組む 1 か所）。
- `crates/shiori-host32-host/src/shiori3.rs` の `Method` の説明 — 「IShiori Get / Notify の wire 表現」の語を今の道の言葉に直す（要件 9.4）。
- `tools/package.ps1`・`tools/package.selftest.ps1` — 3 つの arch の helper を建て、接尾辞つきの名前で両方の zip に入れる。機械の種類の表・許す実行ファイルの一覧・zip の中身の検査から接尾辞なしの名前を外す。
- `tools/test-all.ps1` — i686 の成果物に試験用の v4 DLL を足す・今の機械の arch の helper を明示のターゲットで建てる段を足す・最後の段の名前と呼ぶ道具を替える。
- `tools/sync-i686-helper.ps1` → **`tools/sync-helpers.ps1` に名前を変えて作り直す**（下の「開発の置き方」）。冒頭の説明が名指す `classify_helper_image`（本 spec で消える）を `helper_select::image_machine` に直す。自分の検査（`-SelfTest`）も追随させる。

**crate と実行ファイルの名前を `areka-shiori-` にそろえる**（32bit だけを指す `host32` の語を外し、`areka-shiori` の 1 語で一揃いを検索できるようにする）:

| 前の名前 | 新しい名前 |
|---|---|
| crate `shiori-host32-helper`（bin `shiori-host32-helper`） | crate・bin とも `areka-shiori-host`（lib `areka_shiori_host`） |
| crate `shiori-host32-ipc` | `areka-shiori-host-ipc` |
| crate `shiori-host32-host`（親の側） | `areka-shiori-client` |
| crate `shiori-host32-testdll`・`-testdll-loadu`・`-testdll-v4` | `areka-shiori-testdll`・`-testdll-loadu`・`-testdll-v4`（lib 名と DLL の出力名は変えない） |
| 記録の target `shiori-host32` | `areka-shiori-host` |
| 配布の helper `shiori-host32-helper.<arch>.exe` | `areka-shiori-host.<arch>.exe` |

- フォルダは `git mv` で移す。`shiori-abi`・`shiori4-testdll`（COM の道）は対象の外で変えない。
- 本文の以下の節が前の crate 名で書いている所は、この表で読み替える。

**helper の名前を接尾辞つきにそろえることの追随**（接尾辞なしの名前 `shiori-host32-helper.exe` を字面で持つ所・起動の設定の `helper_exe` を持つ所の全部）:
- 本体の設定: `crates/areka-session/src/boot_config.rs`（`BootConfig.helper_exe` → `helper_dir`・`default_helper_exe_path` → `default_helper_dir`・`ghost_boot_options`／`shiori_wiring_for` の引数）・`crates/areka-session/src/ghost_session.rs`・`crates/areka/src/main.rs`・`crates/areka-runtime/src/lib.rs`（説明の行）・`crates/shiori-host32-host/src/process_host.rs`（説明の行）。
- 実機の試験の窓口: `crates/real-run-kit/src/i686.rs`（`areka.exe` の隣へ揃える先の名前を `areka-shiori-host.x86.exe` に。写し元は cargo が建てた名前のまま）。
- 設定の名前の追随だけの試験（`helper_exe` → `helper_dir`・偽の値はフォルダに）: `crates/areka-session/src/{boot_config_ghost_wiring_tests,ghost_switch_fallback_tests,ghost_switch_test_support,reload_test_support,runtime_boot_tests}.rs`・`crates/areka/src/main_session_mark_tests.rs`・`crates/areka/src/menu/{roots_frame_tests,update_frame_tests}.rs`・`crates/areka/src/runtime_tests/frame/{switch_finish_tests,window_state_tests}.rs`・`crates/areka/src/session_tests/{boot_config_module_policy_tests,ghost_session_strict_tests,ghost_session_switch_tests,session_end_tests,shell_balloon_switch_tests}.rs`・`crates/areka-runtime/src/wire_tests.rs`。
- helper の場所を探す試験の道具と説明: `crates/areka-ghost/tests/ghost.rs`・`crates/areka-ghost/tests/ghost/{common,real_pasta_test}.rs`（`resolve_helper_exe` を、cargo が建てた置き場から `HelperSet::explicit` を返す形へ）・`crates/areka-runtime/src/placement_tests/transition_judge_offset_signoff_tests.rs`（説明の中の置き方の手順）・`crates/areka/tests/{emo2_real_run,smoke_boot_loop_exit}.rs`（説明の行）。
- 道具: `tools/perf/invoke-perf-run.ps1`（実行体の隣の helper の名前）・`tools/perf/perf-loop.measure.ps1`（`MEASURE_HELPER_EXE`。cargo が建てる名前と、隣へ置く名前の 2 つに分ける）・`tools/perf/perf-loop.ps1`（説明の `bin-A` の中身）・`tools/perf/README.md`。端末へ出す文を別の道具が字面で読んでいないかを先に確かめる。
- 文書: `README.md`・`dist/README.txt`・`doc/testing.md`・`doc/pasta-real-run.md`・`crates/shiori-host32-host/README.md`・`.claude/skills/kiro-complete/SKILL.md`（全体の試験の段の名前の一覧）。steering（`tech.md`・`structure.md`）は完了の段で追随する。
- 変えないもの: 過去の記録（`doc/release-notes/v0.0.2.md`・`doc/v0.1.0-gate-real-run.md`）。cargo が建てた置き場のパス（`target/<ターゲット>/{debug,release}/areka-shiori-host.exe`）だけを持つ試験（`crates/areka-kanade/tests/kanade/real_helper_test.rs`・`crates/shiori-host32-host/tests/` の下）は、bin の名前を `areka-shiori-host` に変えるので、その置き場のパスの名前だけを追随させる。

## System Flows

### 起動（選び分け → 読み込み → 版の決め）

```mermaid
sequenceDiagram
  participant A as 親 A（real_connect）
  participant I as 親 I（HostInbox）
  participant M as helper M
  A->>A: select（候補の並び→使える最初の候補→機械の種類→helper）
  Note over A: 飛ばした候補は warn で記録。使える候補が無ければ helper を起こさず Err（理由を error で記録）
  A->>I: HostInbox::start（受け側の口を渡す）
  A->>M: spawn（選んだ helper・選んだ DLL の名前）
  M->>A: HELLO
  A->>I: bind_helper（helper の窓）
  A->>M: LOAD（受信窓の HWND）
  M->>M: ShioriEngine::load（発見の順）
  opt v4 の load の中の host.request / log
    M->>I: HOST_REQUEST / HOST_LOG
  end
  M->>A: load-ack（0 失敗・1 従来の口・3 v3 互換モード・4 v4）
  alt 4
    A->>A: 版 = Shiori4・文字コード UTF-8 固定・受信窓を接続が持つ
  else 3
    A->>A: 版 = Shiori3・文字コード UTF-8 固定・受信窓を捨てる
  else 1
    A->>A: 今の GET Version の確かめ・受信窓を捨てる
  else 0
    A->>A: Err（読めなかったゴースト）
  end
```

- 受信窓は LOAD の前に要る（v4 の SHIORI は load の中から問い合わせと log を出せる）。親は読んだ口を LOAD の後でしか知らないので、いつも作り、v4 でなければ捨てる。SHIORI/3.0 と v3 互換モードの SHIORI は helper の中で口を持たないので、札は出ない。

### 往復の中の同期の問い合わせ

```mermaid
sequenceDiagram
  participant A as 親 A
  participant M as helper M
  participant G as SHIORI（v4）
  participant I as 親 I
  participant K as 受け側の口
  A->>M: REQUEST（v4 の枠）
  M->>G: request
  G->>M: host.request
  M->>I: HOST_REQUEST（番号 n）
  I->>K: request
  K-->>I: HostAnswer
  I->>M: HOST_RESPONSE（番号 n）
  Note over M: 送りの待ちの中で受け皿に入る
  I-->>M: （HOST_REQUEST の送りが戻る）
  M-->>G: 答え
  G-->>M: 応答
  M->>A: RESPONSE（v4 の枠）
```

- 送りが失敗した・上限を超えた・番号の合う答えが無いときは、helper が `[helper]` の行に残し、SHIORI へ 500 を返す（host-protocol の「ホストの中の失敗」の決まり）。
- HOST_REQUEST は締め切りを運ぶ。I は締め切りを過ぎた問い合わせを受け側の口へ渡さず、締め切りを過ぎた答えも送らない（「止まらないことの根拠」の「上限で戻った送りのうち、受け手が手を付けた後のものは遅れて読まれる」）。

### post・log と終わり

```mermaid
sequenceDiagram
  participant X as SHIORI の任意のスレッド
  participant M as helper M
  participant S as helper S
  participant I as 親 I
  participant A as 親 A
  X->>M: host.post（芯が列に積み wake）
  M->>M: pump → on_post → 送りの列へ
  X->>S: host.log → 送りの列へ
  S->>I: HOST_POST / HOST_LOG
  I->>I: 受け側の口 post / log
  A->>M: UNLOAD
  M->>M: post の受付を閉じる → GhostRuntime を落とす（unload）
  M->>S: 流し切り（残った post は捨てる・log は送る・2s まで）
  Note over M,S: 間に合わなければ列を閉じ、捨てた数を記録する
  M->>S: Uplink を落とす（S を終わらせる）
  M->>A: unload-ack
```

- 流し切りは load-ack（成功でも失敗でも）と unload-ack の前に必ず行う。v4 の load の失敗の理由は SHIORI の log（HOST_LOG）でしか親に届かないので、ack 0 より前に送り切る。
- SHIORI の呼び出しの最中に UNLOAD が来た道だけは、今の決まりのまま ack を先に返し、呼び出しが戻ってから同じ後始末（受付を閉じる → unload → 流し切り → `Uplink` を落とす）を行う（G5 の ⒜）。

- `pump` は、自窓への `WM_NULL`（`wake`）を輪が受けたときと、REQUEST・LOAD の応答を送り終えたときに呼ぶ。SHIORI の呼び出しの中（`in_dll_call`）では呼ばない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 接尾辞つきの候補を先に・使える最初の候補 | helper_select | `dll_candidates`・`select` | 起動 |
| 1.2 | arm64 では arm64 → x64 → 接尾辞なし | helper_select | `dll_candidates`（`can_spawn_x64 = true`） | 起動 |
| 1.3 | ヘッダの機械の種類で helper を決める | helper_select | `image_machine`・`HelperArch` | 起動 |
| 1.4 | 使える候補が無い・helper が無いなら起こさず記録して失敗 | helper_select・real_connect | `SelectError`・`shiori_dll_unselectable` | 起動 |
| 1.5 | 本体で DLL を読み込まない | helper_select | ファイルの先頭を読むだけ | 起動 |
| 1.6 | 接尾辞なしの 32bit だけなら今どおり | helper_select・HelperSet | 機械の種類 x86 → x86 の helper（同じ実行ファイル・同じ起こし方） | 起動 |
| 1.7 | 読めない・知らない・動かせない候補を警告で記録して飛ばす | helper_select・real_connect | `Skipped`・`shiori_dll_candidate_skipped` | 起動 |
| 2.1 | 1 種類の exe・SHIORI 1 つに 1 プロセス | helper の lib と bin・ShioriEngine | `run` | 起動 |
| 2.2 | 発見の順 | discover・ShioriEngine | `after_v4`・`after_v3`・`legacy_entry` | 起動 |
| 2.3 | `shiori_get_api` を持つ DLL の失敗で戻らない | discover・window（load-ack の前の流し切り） | `Step::Fail`・失敗の理由の log を ack 0 より前に送り切る | 起動 |
| 2.4 | x64・arm64 は v4 と v3 だけ | discover | `allowed_entries` | 起動 |
| 2.5 | i686 は 4 つ全部 | discover | `allowed_entries` | 起動 |
| 2.6 | v3 互換モードは 3.0 のテキストの道 | ShioriEngine::V3・real_connect | 版 `Shiori3`＋UTF-8 固定 | 起動 |
| 2.7 | v4・v3 互換モードに GET Version を送らない | frames::LoadAck・real_connect | load-ack の値 | 起動 |
| 2.8 | 0.0.2 以前の手当てを持たない | 依存のピン | `shiori4_host = "0.1"` | — |
| 3.1 | 同じイベント・Reference・ヘッダ | shiori3・shiori4 | `push_header_lines` の共有 | 往復 |
| 3.2 | 開始行と Charset を外した形・3.0 は変えない | shiori4 | `shiori4::build_request` | 往復 |
| 3.3 | 状態とヘッダを同じ意味で読む | shiori4・client | `shiori4::parse_response`→`ParsedResponse` | 往復 |
| 3.4 | UTF-8 でない応答は壊れた応答 | shiori4・client | `ShioriError::Parse`＋`shiori_response_unreadable` | 往復 |
| 3.5 | kanade に分岐を足さない | client・real.rs | `ShioriVersion::Shiori4` | 往復 |
| 3.6 | 文字コードの指定にかかわらず UTF-8・記録 | real_connect | `charset_fixed_utf8` | 起動 |
| 4.1 | v4 も helper のプロセスで読む | ShioriEngine・helper_select | — | 起動 |
| 4.2 | 同じ環境・依存の DLL を同じ順で探す | process_host（変えない）・shiori_proxy::open | 今の `LoadLibraryExW` の旗 | 起動 |
| 4.3 | load のパスの形 | real_connect の `helper_load_dir`・ShioriEngine | `from_library(lib, load_dir, host)` | 起動 |
| 4.4 | 入れた直後に検体と試験用の DLL で確かめる | 試験 | 実機の起動の試験・`OnTestDir` | — |
| 4.5 | 1 つの決まったスレッドから呼ぶ | window・ShioriEngine | M だけが engine を持つ | 往復 |
| 5.1 | 同期の問い合わせを運び答えを返す | RelayHost・HostInbox・frames | HOST_REQUEST（番号と締め切り）／HOST_RESPONSE | 問い合わせ |
| 5.2 | 応答を待つ間に受けて答える・止まらない | HostInbox（スレッド I） | 「止まらないことの根拠」（7 本の待ち・全部に上限） | 問い合わせ |
| 5.3 | 答える間に新しい要求を送らない | HostRequestSink の形・HostInbox（締め切り）・window（`in_dll_call`） | G1・G4 | 問い合わせ |
| 5.4 | post を非同期に・SHIORI は待たない | RelayHost・Uplink・HostInbox | HOST_POST・`send_copydata_detached` | post・log |
| 5.5 | log を運ぶ | RelayHost・Uplink・HostInbox | HOST_LOG・ack の前の流し切り | post・log |
| 5.6 | 受け側の口を 1 か所 | host_sink・runtime.rs | `HostRequestSink` | — |
| 5.7 | ② までの既定 | RejectingHostSink | 400＋拒否の理由・post と log の記録 | — |
| 5.8 | 壊れた札・知らない札を捨てて記録 | HostInbox・window | `InboxAction::Ignore*` | — |
| 5.9 | 3.0 と v3 互換モードには口を開かない | ShioriEngine・real_connect | 受信窓を捨てる・RelayHost は V4 だけ | 起動 |
| 6.1 | 同じ順と待ち時間で unload | window・ShioriEngine::close・Uplink・HostInbox | 今の `request_clean_shutdown`・流し切り 2s・`HostInbox` の `Drop` の待ち 5s（どれも今の ack の上限 30s の内側） | 終わり |
| 6.2 | 未配送の post を捨てる | Uplink・GhostRuntime の Drop | `close_posts`・`flush` の `Dropped` | 終わり |
| 6.3 | 同じ強制終了と失敗の扱い | lifecycle・terminator（変えない）・HostInbox | 終了コード 3・受け側の口が戻らなくても `Drop` は 5s で切り上げる | 終わり |
| 6.4 | 応答を SHIORI を外した後に捨てても落ちない順 | ShioriEngine | 応答は写してから運ぶ | 終わり |
| 7.1 | 3 つの arch で建てる | tools/package.ps1 | `HELPERS` の表 | — |
| 7.2 | 両方の配布物に 3 つ | tools/package.ps1 | 同梱の一覧 | — |
| 7.3 | 機械の種類が合わなければ作らない | tools/package.ps1 | `check static linking`・zip の検査 | — |
| 7.4 | 決まった置き場と名前 | HelperSet・起動の設定 | `HelperSet::in_dir`・`BootConfig.helper_dir` | — |
| 8.1 | 3 クレートを同じ版で 1 か所 | 根の Cargo.toml | `[workspace.dependencies]` | — |
| 8.2 | 語を写さず正本を参照 | host_sink・shiori4・helper_select | `shiori4_host::protocol`・`shiori_file_candidates` | — |
| 8.3 | ライセンスの表記と許可の表 | deny.toml・about.toml・THIRD-PARTY-NOTICES.md | `ISC` | — |
| 9.1 | 3.0 の道のバイト列を変えない | shiori3・shiori_proxy | 今の檻の試験が緑のまま | — |
| 9.2 | 検体のゴーストが今までどおり | 試験 | 実機の起動の試験 | — |
| 9.3 | InProc・COM を消さない | — | `runtime.rs` の `InProc` の腕は触らない | — |
| 9.4 | client.rs の注釈と shiori3.rs の `Method` の説明の書き直し | client・shiori3 | 注釈だけ | — |
| 10.1 | 試験用の v4 DLL | shiori-host32-testdll-v4 | `shiori4::Ghost` | — |
| 10.2 | helper の中身を試験のプロセスで | helper の lib・frames | `run(HelperParams)`・`send_copydata_detached`（同じプロセスの中の遅れた配りでも読む先が生きている）・`run` が戻るときに `Uplink` を落とす | — |
| 10.3 | 実プロセスで往復と受け側の口まで | shiori4_helper_e2e_test | 実際の helper | — |
| 10.4 | 待つ間の問い合わせで止まらない | v4_inproc・e2e | `OnTestQuery`・上限超え・締め切り切れの 3 本 | 問い合わせ |
| 10.5 | DLL を読まない判定の試験 | helper_select_tests・discover_tests | 純粋な関数 | — |
| 10.6 | 動かせない arch は機械の種類の確かめで足りる | tools/package.ps1 | arm64 の helper の機械の種類 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| frames | ipc | 札の中身の枠の組み立てと読み・上限で戻っても解放しない送り | 2.7, 5.1, 5.3, 5.4, 5.5, 5.8, 10.2 | — | Service |
| helper_select | host | DLL と helper の選び分け | 1.1〜1.7, 4.1, 7.4 | shiori4_host（P0） | Service |
| HostRequestSink／RejectingHostSink | host | 本体の受け側の口と既定 | 5.3, 5.6, 5.7, 8.2 | shiori4_host::protocol（P0） | Service |
| HostInbox | host | SHIORI からの札の受信窓とスレッド | 5.1, 5.2, 5.3, 5.4, 5.5, 5.8, 6.1, 6.3 | frames（P0）・HostRequestSink（P0） | Service, State |
| shiori4（v4 の線の形） | host | v4 の要求と応答 | 3.1〜3.4 | shiori3（P0）・frames（P0） | Service |
| client／ShioriVersion | host | 版で分かれる 2 か所に v4 を足す | 3.5, 9.4 | shiori4（P0） | Service |
| real_connect | areka-ghost | 選び分けから接続までの結線 | 1.4, 1.7, 2.6, 2.7, 3.6, 4.3, 5.9 | helper_select・HostInbox（P0） | Service |
| discover | helper | 発見の順の純粋な判定 | 2.2〜2.5 | — | Service |
| ShioriEngine | helper | 3 種類の口の持ち分け | 2.1, 2.6, 4.2, 4.3, 4.5, 6.1, 6.4 | shiori4_host（P0）・ShioriByteProxy（P0） | Service, State |
| RelayHost | helper | SHIORI からの札の中継 | 5.1, 5.4, 5.5, 5.9 | Uplink・QuerySlot（P0） | Service |
| Uplink | helper | 送りの列と送りのスレッド | 2.3, 5.4, 5.5, 6.1, 6.2, 10.2 | frames（P0） | State |
| helper の窓と `run` | helper | 札の受け口・輪・試験の入口 | 2.1, 4.5, 6.1, 6.3, 10.2 | ShioriEngine（P0） | Service, State |
| 試験用の v4 DLL | 試験 | 起動・挨拶・終了と札を出す働き | 10.1 | shiori4（P0） | — |
| 配布と試験の道具 | tools | 3 つの arch の建て・同梱・確かめ | 7.1〜7.3, 8.3, 10.6 | — | Batch |

### ipc

#### frames（`crates/shiori-host32-ipc/src/frames.rs`）

| Field | Detail |
|-------|--------|
| Intent | 札の中身の形を親と helper の 1 か所の正本にする |
| Requirements | 2.7, 5.1, 5.4, 5.5, 5.8 |

**札の表**（`MsgTag`・`lib.rs`）。1〜5 は今のまま。

| 値 | 名前 | 向き | 中身 |
|---|---|---|---|
| 2 | Load | A → M | 0 バイト（受信窓なし）か 4 バイト（受信窓の HWND・u32 LE）。ほかの長さは受信窓なしとして読み、`[helper]` の行に残す |
| 4 | Response（load-ack） | M → A | 1 バイト: 0 失敗・1 従来の口（`loadu`／`load`）・3 v3 互換モード・4 v4。unload-ack は今の `[1]` のまま |
| 3 | Request（v4 のとき） | A → M | 先頭 1 バイトが呼び方（0＝request・1＝notify）、続きがヘッダ部分（UTF-8）。3.0・2.x・v3 互換モードのときは今のまま全文のバイト列 |
| 4 | Response（v4 のとき） | M → A | 先頭 4 バイトが状態（i32 LE）、続きが応答の本文（バイト列のまま） |
| 6 | HostRequest | M → I | 通し番号（u32 LE）・締め切り（u64 LE・`GetTickCount64` の値）・要求の原文（UTF-8） |
| 7 | HostResponse | I → M | 通し番号（u32 LE）・状態（i32 LE）・本文（UTF-8） |
| 8 | HostPost | S → I | post の原文（UTF-8） |
| 9 | HostLog | S → I | 段階（i32 LE）・文（UTF-8） |

```rust
/// load-ack の 1 バイト。
pub enum LoadAck { Failed = 0, Legacy = 1, V3Compat = 3, V4 = 4 }
impl LoadAck {
    pub const fn as_byte(self) -> u8;
    pub fn from_frame(frame: &[u8]) -> Result<LoadAck, FrameError>;
}

/// v4 の呼び方。
pub enum V4Method { Request = 0, Notify = 1 }

pub fn encode_load_params(inbox_hwnd: Option<u32>) -> Vec<u8>;
pub fn decode_load_params(frame: &[u8]) -> Result<Option<u32>, FrameError>;
pub fn encode_v4_call(method: V4Method, headers: &str) -> Vec<u8>;
pub fn decode_v4_call(frame: &[u8]) -> Result<(V4Method, &str), FrameError>;
pub fn encode_v4_reply(status: i32, body: &[u8]) -> Vec<u8>;
pub fn decode_v4_reply(frame: &[u8]) -> Result<(i32, &[u8]), FrameError>;
pub fn encode_host_query(seq: u32, deadline_tick: u64, text: &str) -> Vec<u8>;
pub fn decode_host_query(frame: &[u8]) -> Result<(u32, u64, &str), FrameError>;
pub fn encode_host_reply(seq: u32, status: i32, body: &str) -> Vec<u8>;
pub fn decode_host_reply(frame: &[u8]) -> Result<(u32, i32, &str), FrameError>;
pub fn encode_host_log(level: i32, text: &str) -> Vec<u8>;
pub fn decode_host_log(frame: &[u8]) -> Result<(i32, &str), FrameError>;

pub enum FrameError { TooShort { need: usize, actual: usize }, UnknownValue(u8), InvalidUtf8 }

/// 同期の問い合わせ 1 つの上限の製品の値（helper が使う。親はこの定数を見ず、枠の締め切りに従う）。
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(10);
/// 枠の締め切りを、helper の送りの上限より手前に置く幅（親が先にやめる）。
pub const QUERY_GUARD: Duration = Duration::from_millis(100);
/// 純粋: 今の時刻（`GetTickCount64`）と上限から枠の締め切りを決める。
pub fn query_deadline(now_tick: u64, timeout: Duration) -> u64;
/// 純粋: 締め切りまでの残り。過ぎていれば None。
pub fn remaining(now_tick: u64, deadline_tick: u64) -> Option<Duration>;

/// 上限で戻っても枠と中身を解放しない送り（応答の向きの旗・新しい 4 つの札が使う）。
/// `Err(IpcError::Timeout)` のとき、札は後で配られることがある。
pub fn send_copydata_detached(
    target: HWND, self_hwnd: HWND, tag: MsgTag, payload: Vec<u8>, timeout: Duration,
) -> Result<(), IpcError>;
```
- Preconditions: なし（純粋な関数）。
- Postconditions: `decode(encode(x)) == x`。短い・知らない値・UTF-8 でない枠は `Err`（呼び手が記録して捨てる）。
- Invariants: 境界を越えるのはバイト列だけ。数は全部リトルエンディアンの固定の幅。
- `send_copydata_detached`: `COPYDATASTRUCT` と中身を 1 つのヒープの値にして送り、上限で戻ったとき（`ERROR_TIMEOUT`）だけ解放せずに手放す。ほかの戻り（成功・宛先の窓が無いなどの失敗）では解放する。今ある 5 つの札の送り（`send_copydata`・`send_copydata_response`）は変えない。

**Implementation Notes**
- `lib.rs` の `MsgTag::try_from_u32` に 6〜9 の腕を足す。親の `parent_window.rs` は今の `IgnoreKnown` の腕が新しい札をそのまま受けて記録するので、変えない。
- `SendFlavor::Response` の doc を「相手が『応答なし』に見えても時間だけで待つ向き」に広げる（新しい 4 つの札が使う）。
- 時計は `GetTickCount64`（機械全体で同じ値・プロセスをまたいで比べられる）。枠の関数は時刻を引数で受けるので、試験は時計を呼ばずに締め切りの前後を作れる。

### host（親の側）

#### helper_select（`crates/shiori-host32-host/src/helper_select.rs`）

| Field | Detail |
|-------|--------|
| Intent | descript.txt の `shiori` の値から、読む DLL と起こす helper を決める |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 4.1, 7.4 |

**Responsibilities & Constraints**
- 候補の並びは上流の `shiori4_host::shiori_file_candidates(name, TargetOs::Windows, 今のプロセスの arch, true)` をそのまま使う（名前の決まりを自分で書かない）。
- 機械の種類は areka の読み手 1 つで x86・x64・arm64・そのほか・PE でない、に分ける。上流の `machine_matches` は x64 と arm64 の真偽しか返さず、記録に残す値（要件 1.4 の「機械の種類」）と x86 が取れない。読み方は上流と同じ（先頭の `MZ`・`e_lfanew` の先の `PE\0\0` と 2 バイト。`e_lfanew` の先は seek して読む＝先頭 4KiB の縛りを持たない）。
- DLL も helper も、ファイルの先頭を読むだけ（`LoadLibrary` を呼ばない）。
- helper の実行ファイルの機械の種類も同じ読み手で確かめ、合わなければ起こさない（今の「記録だけして起こす」をやめる）。

```rust
pub enum HelperArch { X86, X64, Arm64 }
pub enum ImageMachine { X86, X64, Arm64, Other(u16), NotPe }

/// 純粋: DOS の見出しと、e_lfanew の先の 6 バイト（読めなければ None）から決める。
pub fn image_machine(dos_head: &[u8], pe_head: Option<[u8; 6]>) -> ImageMachine;
pub fn read_image_machine(path: &Path) -> std::io::Result<ImageMachine>;

/// 純粋: 候補の並び（上流へ委ねる）。`host` は上流の `TargetArch`（X64・Arm64 だけ）。
/// None（areka の本体を x86 で建てたとき。製品では建てない）なら、渡された名前 1 つだけを返す。
pub fn dll_candidates(shiori_value: &str, host: Option<shiori4_host::TargetArch>) -> Vec<String>;
/// 純粋: 今の機械（host）でその arch のプロセスを起こせるか（X64 は x86・x64、Arm64 は 3 つ全部、None は x86 だけ）。
pub const fn can_run(host: Option<shiori4_host::TargetArch>, arch: HelperArch) -> bool;
/// 今のプロセスの arch＝上流の `TargetArch::CURRENT`。x86 は「起こす helper の arch」（`HelperArch`）にだけ現れる。
pub const HOST_ARCH: Option<shiori4_host::TargetArch> = shiori4_host::TargetArch::CURRENT;

/// 3 つの arch の helper の置き場。
pub struct HelperSet { /* x86・x64・arm64 の Option<PathBuf> */ }
impl HelperSet {
    /// 配布と開発の決まり: フォルダの中の `areka-shiori-host.<arch>.exe`（arch は x86・x64・arm64）。
    pub fn in_dir(helper_dir: &Path) -> Self;
    /// arch ごとのファイル名（決まりの 1 か所）。
    pub const fn file_name(arch: HelperArch) -> &'static str;
    /// 試験用: 置き場を 1 つずつ渡す（cargo が建てた置き場をそのまま指す）。
    pub fn explicit(x86: Option<PathBuf>, x64: Option<PathBuf>, arm64: Option<PathBuf>) -> Self;
    pub fn path_for(&self, arch: HelperArch) -> Option<&Path>;
}

/// 飛ばした候補 1 つ。
pub struct Skipped { pub file: PathBuf, pub why: SkipReason }
pub enum SkipReason {
    /// ヘッダを読めない（開けない・途中で切れている）。
    Unreadable(String),
    /// 機械の種類が x86・x64・arm64 のどれでもない（PE でないを含む）。
    UnsupportedMachine(ImageMachine),
    /// 今の機械で起こせない arch（x64 の機械での arm64）。
    CannotRunHere(HelperArch),
}

pub struct Selection {
    pub dll_name: String,
    pub arch: HelperArch,
    pub helper_exe: PathBuf,
    /// 選んだ候補より前に飛ばした候補（呼び手が warn で記録する）。
    pub skipped: Vec<Skipped>,
}

#[derive(thiserror::Error, Debug)]
pub enum SelectError {
    /// 使える候補が 1 つも無い（どれも無い・在るものは全部飛ばした）。
    NoUsableCandidate { tried: Vec<String>, skipped: Vec<Skipped> },
    /// 選んだ DLL に合う arch の helper が置き場に無い。
    HelperMissing { file: PathBuf, arch: HelperArch, helper: Option<PathBuf>, skipped: Vec<Skipped> },
    /// helper の実行ファイルの機械の種類が名前の arch と合わない。
    HelperMachineMismatch { helper: PathBuf, expected: HelperArch, actual: ImageMachine, skipped: Vec<Skipped> },
}

pub fn select(master_dir: &Path, shiori_value: &str, helpers: &HelperSet)
    -> Result<Selection, SelectError>;
```
- Preconditions: `master_dir` はゴーストの `ghost/master`。
- Postconditions: `Ok` なら `dll_name` は `master_dir` に在り、その機械の種類は今の機械で動かせ、`helper_exe` は在って機械の種類が `arch` と合う。`Ok` も `Err` も、飛ばした候補とその理由を全部持つ。`select` 自身は記録を出さない（呼び手の `real_connect` が、飛ばした候補 1 つにつき warn を 1 行、失敗に error を 1 行出す）。
- 候補の扱い（上流の配布の決まりと同じ）: 並びの順に 1 つずつ見る。フォルダに無い → 次へ（記録しない）。在るがヘッダを読めない・機械の種類が x86／x64／arm64 のどれでもない・今の機械で起こせない arch → **飛ばして次へ**（`Skipped` に積む）。使える最初の候補で決める。
- 使える候補が決まった後、その arch の helper が置き場に無い・機械の種類が合わないのは配布物の欠けなので、次の候補へは進まず失敗にする。
- Invariants: DLL も helper も開かない（ファイルの先頭を読むだけ）。

**helper の置き場と名前**（要件 7.4）: 配布物でも開発の `target/debug` でも `areka.exe` の隣。3 つとも arch の接尾辞を持ち、接尾辞なしの名前の helper は配布物に入れず、本体も探さない。

| arch | 名前 |
|---|---|
| x86（i686） | `areka-shiori-host.x86.exe` |
| x64 | `areka-shiori-host.x64.exe` |
| arm64 | `areka-shiori-host.arm64.exe` |

**起動の設定の形**: 決まった名前が 1 つではなくなるので、設定が運ぶのは「helper を置いたフォルダ」1 つにする。
- `areka-session` の `BootConfig.helper_exe: PathBuf` → `BootConfig.helper_dir: PathBuf`。`default_helper_exe_path()` → `default_helper_dir()`（起動した exe の本当の場所の親フォルダ）。
- `areka-ghost` の `ShioriWiring::Helper { helper_exe }` → `ShioriWiring::Helper { helper_dir }`。名前の決まりは `HelperSet::in_dir`／`HelperSet::file_name` の 1 か所だけが持ち、設定の層はファイル名を知らない。
- 置き場を 1 つずつ指したい試験は `ShioriWiring::Custom(real_connect(HelperSet::explicit(..), ..))` を使う（今ある `Custom` の入口）。

**開発の置き方**（上書きの罠を作りの上で無くす）:
- cargo が建てる実行ファイルの名前は建てる先に依らず `areka-shiori-host.exe` の 1 つ（crate `shiori-host32-helper` の `[[bin]]` の名前。crate 名は内部の名前なので変えない）で、建てる先ごとに変えることはできない。この名前は **cargo の出力の置き場（`target/<ターゲット>/{debug,release}/`）の中だけ**に現れ、本体は探さず、配布物にも入らない。
- arch ごとの helper は、明示のターゲットで建てる（`cargo build -p shiori-host32-helper --target i686-pc-windows-msvc`・今の機械の arch は `--target x86_64-pc-windows-msvc` か `aarch64-pc-windows-msvc`）。出力は `target/<ターゲット>/debug/shiori-host32-helper.exe`。
- `tools/sync-helpers.ps1`（`tools/sync-i686-helper.ps1` を名前を変えて作り直す）が、建ててある arch の出力を `target/debug/areka-shiori-host.<arch>.exe` へ写し、写した先の機械の種類が名前の arch と合うことを確かめて合否を返す。写すのは、置き先が無い・大きさか更新の時刻が写し元と違うときだけ。x86 と今の機械の arch は必ず要り（無ければ不合格）、ほかは建ててあれば置く。
- 全体の建てが作る `target/debug/areka-shiori-host.exe`（今の機械の arch）は、誰も読まず、誰も上書きしない。道具が cargo の出力を別の arch で置き換えることが無くなるので、「名前は同じだが中身が違う・cargo は建て直しが要らないと見る」が起きる所が無い。
- 実機の試験の窓口（`real-run-kit`）は今どおり、立てるたびに i686 の出力を `areka.exe` の隣へ揃えるが、揃える先の名前を `areka-shiori-host.x86.exe` にする（cargo の出力には触れない）。
- 試験は `areka.exe` の隣の写しを使わず、cargo の出力の置き場を `HelperSet::explicit` で直に指す。

#### HostRequestSink／RejectingHostSink（`crates/shiori-host32-host/src/host_sink.rs`）

| Field | Detail |
|-------|--------|
| Intent | 親が受けた問い合わせ・post・log を本体へ渡す 1 つの口 |
| Requirements | 5.3, 5.6, 5.7, 8.2 |

```rust
/// 同期の問い合わせの答え。状態は SHIORI/3.0 の状態コード、本文はヘッダ部分（UTF-8）。
pub struct HostAnswer { pub status: i32, pub body: String }

/// 本体の受け側の口。受信スレッド（I）から呼ばれる。
pub trait HostRequestSink: Send + Sync + 'static {
    /// 同期の問い合わせ。`request` は原文（ヘッダ部分）。
    fn request(&self, request: &str) -> HostAnswer;
    /// 受け付け済みの post。`message` は原文。
    fn post(&self, message: String);
    /// SHIORI の log。`level` は shiori4 の段階の値。
    fn log(&self, level: i32, message: &str);
}

/// ② が着くまでの既定の受け側。
pub struct RejectingHostSink;
```
- Preconditions（実装する側＝② の義務）: どのメソッドも、shiori アクター（往復の待ちの中にいる）と、それを同期で待っている者を、同期で待たない。`request` は問い合わせの上限（製品は 10s）より十分短く戻る。`post`・`log` はすぐ戻る（後ろの札を待たせる）。
- 呼ばれ方: 全部のメソッドが受信スレッド I の 1 本から呼ばれ、2 つのメソッドが同時に動くことは無い。ただし「1 つの札の扱いが終わってから次の札」ではない: I が `request` の答えを helper へ送っている間に、届いた post・log（と、前の問い合わせが上限で戻っていれば次の問い合わせ）の呼び出しが入れ子で走る。口は、`request` が戻った直後に別のメソッドが呼ばれても正しく動くこと（メソッドの中で取った錠や借りを、戻った後まで持たない）。
- 接続を落とすとき、口の中にいる呼び出しは 5s まで待たれ、それでも戻らなければ待たれずに置いていかれる（`HostInbox` の `Drop`）。
- Postconditions: `request` の戻りは、締め切りの前ならそのまま SHIORI へ返る（過ぎていれば捨てられ、SHIORI には helper が 500 を返している）。panic は受信スレッドが受け止め、500 を返して error で記録する。
- Invariants: 口は `ShioriBackend` も窓も受け取らない＝口の中から SHIORI へ要求を送る道が型の上で無い（要件 5.3）。

**RejectingHostSink の働き**（要件 5.7）
- `request`: `shiori4_host::protocol::rejection_response(Some(protocol::REASON_FORBIDDEN))` の状態と本文を返す（語は上流の関数が組む）。debug で 1 行記録する。
- `post`: warn で 1 行（`event = "host_post_unhandled"`・原文）。捨てない＝記録に残す。完了は届かない。
- `log`: 段階を tracing の段階へ写して 1 行（1→error・2→warn・3→info・4→debug・ほかは info。`target: "shiori4-host"`）。

**組む 1 か所**: `crates/areka-ghost/src/runtime.rs` の `ShioriWiring::Helper` の腕が `Arc::new(RejectingHostSink)` を `real_connect` に渡す。② はこの 1 行を自分の受け側に差し替える（同じ関数の中に sylphya と kanade への口がある）。

#### HostInbox（`crates/shiori-host32-host/src/host_inbox.rs`）

| Field | Detail |
|-------|--------|
| Intent | SHIORI からの札を、往復と切り離していつでも受ける |
| Requirements | 5.1, 5.2, 5.4, 5.5, 5.8 |

**Responsibilities & Constraints**
- `start` が専用のスレッドを起こし、そのスレッドで message-only の窓を作り、`MessageLoop::run` を回す。
- 受けるのは `bind_helper` で伝えられた helper の窓からの HostRequest・HostPost・HostLog だけ。ほかの送り手・ほかの札・壊れた枠は warn で記録して捨てる（`event = "inbox_frame_ignored"`・理由つき）。往復の道には触れない。
- HostRequest: 枠の締め切りを今の時刻（`GetTickCount64`）と比べ、過ぎていれば口を呼ばずに warn で記録して捨てる（`event = "host_query_expired"`・番号・過ぎた時間）。過ぎていなければ口の `request` を呼び、戻った時点で締め切りを過ぎていれば答えを送らず error で記録する（`host_query_failed`・`reason = "overrun"`）。そうでなければ HostResponse を `send_copydata_detached` で helper の窓へ送る（上限は締め切りまでの残り）。送りの失敗と上限は error で記録する。親は上限の定数を持たず、枠の締め切りだけに従う。
- HostPost・HostLog: 口の `post`・`log` を呼んで戻る。
- 止める印が立った後に届いた札は、どれも口へ渡さない（debug で記録して捨てる）。

```rust
pub struct HostInbox { /* スレッドの取っ手・窓の HWND（u32）・止める印 */ }
impl HostInbox {
    pub fn start(sink: Arc<dyn HostRequestSink>) -> Result<Self, WindowCreationError>;
    /// 試験用: 落とすときの待ちの上限を渡す（製品は `INBOX_STOP_TIMEOUT`＝5s）。
    pub(crate) fn start_with(sink: Arc<dyn HostRequestSink>, stop_timeout: Duration)
        -> Result<Self, WindowCreationError>;
    /// LOAD の中身に載せる受信窓の HWND。
    pub fn hwnd_u32(&self) -> u32;
    /// 札を受けてよい送り手（HELLO で確かめた helper の窓）を伝える。LOAD の前に呼ぶ。
    pub fn bind_helper(&self, helper_hwnd: u32);
}
impl Drop for HostInbox { /* 止める印を立て、自窓へ WM_NULL を置き、スレッドを 5s まで待つ */ }
```
- State: 送り手の窓（`AtomicU32`・0＝まだ）と止める印（`AtomicBool`）、口への `Arc`。借りを要る状態（`RefCell`・錠）は持たない。
- Concurrency: 口はスレッド I の 1 本からだけ呼ばれる。窓の手続きは入れ子で入る: I が HostResponse を送っている間（`SMTO_NORMAL` の待ちの中）、届いた送り（S の HostPost／HostLog・次の HostRequest）がその待ちの中で配られ、口の `post`・`log`・`request` が入れ子で呼ばれる。そのため、**窓の状態の借り（`RefCell` の借り・錠）を、相手のプロセスへの送りをまたいで持たない**（今の helper の `HelperShared::proxy` の注釈と同じ決まり）。I の窓の状態は原子的な値（送り手の窓・止める印）と口への `Arc` だけにして、借りそのものを作らない。
- `Drop`: 止める印を立て、自窓へ `WM_NULL` を置き、スレッドが終わるのを **5s まで**待つ（スレッドの取っ手を上限つきで待つ）。過ぎたら error で記録して（`event = "host_inbox_stop_timeout"`）待つのをやめ、スレッドを置いていく（口が戻らない＝② の不具合でも、ゴーストの切り替えと終了は固まらない＝要件 6.1・6.3）。置いていかれたスレッドは、口が戻れば止める印を見て終わる。接続の持ち物の並びで helper が先に落ちる（まだ生きていれば止められる）ので、落とす時点で I が答えを送りかけていても、相手を失ってすぐ戻る。
- 窓の手続きの分類は純粋な関数 `classify_inbox(dw_data, declared_len, data) -> InboxAction` に分け、窓なしで試験する（今の `classify_inbound` と同じ型）。

#### shiori4（`crates/shiori-host32-host/src/shiori4.rs`）と client／ShioriVersion

| Field | Detail |
|-------|--------|
| Intent | v4 の要求を 3.0 と同じ組み立てから作り、応答を同じ意味で読む |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 9.1, 9.4 |

```rust
// shiori3.rs（取り出すだけ・出るバイト列は同じ）
pub(crate) fn push_header_lines(out: &mut String, req: &ShioriRequest<'_>);   // SecurityLevel〜Reference
pub(crate) fn read_header_fields<'a>(lines: impl Iterator<Item = &'a str>, value_header: &str) -> HeaderFields;

// shiori4.rs
/// v4 の要求の枠（呼び方 1 バイト＋ヘッダ部分）。開始行・Charset・終わりの空行を持たない。
pub fn build_request(req: &ShioriRequest<'_>) -> EncodedRequest;   // replaced は必ず 0
/// v4 の応答の枠を読む。
pub fn parse_response(frame: &[u8]) -> Result<ParsedResponse, ShioriError>;
```
- `build_request`: `req.method` を `V4Method` に、`push_header_lines` の結果をヘッダ部分にして `frames::encode_v4_call` で組む。`req.charset` は見ない（UTF-8 固定）。
- `parse_response`: 枠が短い・状態が `u16` に入らない・本文が UTF-8 でない → `ShioriError::Parse`（`parse_for` の今の `shiori_response_unreadable` の error の行が出る＝要件 3.4）。状態が負 → `ShioriError::Abi { status }`。それ以外は本文を `read_header_fields(.., "Value")` で読み、`ParsedResponse`（`charset_header: None`・`decode_had_errors: false`）を返す。後は今の `map_get_result` がそのまま 200・204・400・500・`ErrorLevel` を判定する（要件 3.3）。
- `ShioriVersion::Shiori4`（`as_str` は `"SHIORI4"`）。`client.rs` の `encode_for`／`parse_for` に腕を 1 つずつ足す。`probe_version` は v4・v3 互換モードでは呼ばれない（`real_connect` が呼ばない＝要件 2.7）。
- `client.rs` の注釈（要件 9.4）: 冒頭の「型シーム（実装しない）」の節・`Shiori3Client` の doc の同じ節・末尾の 2 行のコメントを消し、「版で分かれるのは `encode_for`／`parse_for` の 2 か所で、v4 は `shiori4.rs` の枠を使う。kanade は `ShioriBackend` 越しに版を知らずに呼ぶ」と書く。

### areka-ghost・kanade

#### real_connect（`crates/areka-ghost/src/shiori_wiring.rs`）

| Field | Detail |
|-------|--------|
| Intent | 選び分けから接続の成立までを、今の手順に足す |
| Requirements | 1.4, 1.7, 2.6, 2.7, 3.6, 4.3, 5.9 |

```rust
pub fn real_connect(
    helpers: HelperSet,   // 製品は HelperSet::in_dir(&helper_dir)
    shiori: ShioriMount,
    default_encoding: DefaultEncoding,
    sink: Arc<dyn HostRequestSink>,
) -> impl FnOnce() -> Result<Box<dyn ShioriBackend>, String> + Send + 'static;
```
手順（太字が足す所）:
1. `shiori.file` が無ければ今どおり失敗。`helper_load_dir` で load のパスを整える（今のまま＝絶対・OS の区切り・末尾に区切り）。
2. **`helper_select::select(&load_dir, &file, &helpers)`**。飛ばした候補 1 つにつき `warn!`（`target: "ghost-boot"`・`event = "shiori_dll_candidate_skipped"`・ファイル・機械の種類・理由）を出す（`Ok` でも `Err` でも）。`Err` なら `error!`（`event = "shiori_dll_unselectable"`・試した候補・無かった helper）を出して `Err(String)` を返す。窓もプロセスも作らない。
3. 親の窓を作る。**`HostInbox::start(sink)`**。
4. `spawn(&selection.helper_exe, <1 で整えた load のパス>, &selection.dll_name, parent_hwnd)`・HELLO。**`inbox.bind_helper(helper_hwnd)`**。
5. LOAD を **`encode_load_params(Some(inbox.hwnd_u32()))`** で送り、ack を **`LoadAck::from_frame`** で読む。
6. ack で分かれる:
   - `V4`: 版 `Shiori4`・交渉の状態を `CharsetNegotiator::new(Charset::UTF_8, true)` に置き換える・受信窓を接続が持つ。
   - `V3Compat`: 版 `Shiori3`・同じく UTF-8 に固定・受信窓を捨てる。
   - `Legacy`: 今の `probe_version` と `record_version`・受信窓を捨てる。
   - `Failed`・読めない ack: `Err`（今の文のまま）。
7. v4・v3 互換モードで descript.txt に `shiori.encoding`・`shiori.forceencoding` があったら、info で 1 行（`event = "charset_fixed_utf8"`・使わなかったキーと値・読んだ口）を出す（要件 3.6）。読んだ口は info で 1 行（`event = "shiori_entry_resolved"`・ゴースト・DLL の名前・helper の arch・口）。

`ShioriConnection`（`crates/areka-kanade/src/shiori/real.rs`）は `pub host_inbox: Option<HostInbox>` を最後の持ち物として持つだけ（接続と同じ寿命・helper の後に落ちる）。`ShioriBackend` の実装は 1 行も変えない（要件 3.5）。

### helper

#### discover（`crates/shiori-host32-helper/src/discover.rs`）

| Field | Detail |
|-------|--------|
| Intent | 発見の順を、DLL を読まずに確かめられる純粋な判定にする |
| Requirements | 2.2, 2.3, 2.4, 2.5 |

```rust
use shiori4_host::EntryKind;

/// arch ごとに許す口（x86 は 4 つ全部・ほかは V4 と V3）。
pub const fn allowed_entries(is_x86: bool) -> &'static [EntryKind];

/// v4・v3 の読み込みの結果の種類（上流の LoadError を、ライブラリが戻ったかと合わせて写す）。
pub enum Tried { NotShiori4, Unsupported, InvalidPath, LoadFailed }

pub enum Step { TryV3, TryLegacy, Fail(FailReason) }
pub enum FailReason { LoadFailed, InvalidPath, NoAllowedEntry }

pub fn after_v4(tried: Tried, allowed: &[EntryKind]) -> Step;
pub fn after_v3(tried: Tried, allowed: &[EntryKind]) -> Step;
pub fn legacy_entry(has_loadu: bool, has_load: bool, allowed: &[EntryKind]) -> Result<EntryKind, FailReason>;
```
- 表は上流の `load_ghost_with` と同じ: `shiori_get_api` が無い（`NotShiori4`）→ 従来の口へ。v4 が `Unsupported` → v3 へ。v3 も `Unsupported`・どちらかが `LoadFailed` → 失敗で、従来の口へ戻らない（要件 2.3）。従来の口が許されていなければ `NoAllowedEntry`（要件 2.4）。
- 上流の `load_ghost_with` を使わない理由: 自分でライブラリを開くので、SHIORI が頼る DLL の探し方が今の helper と変わる（要件 4.2）。上流はこのために `from_library` を用意している。順の判定だけを純粋な関数に持ち、上流の順と同じことを試験で固定する。

#### ShioriEngine（`crates/shiori-host32-helper/src/engine.rs`）

| Field | Detail |
|-------|--------|
| Intent | 読んだ口ごとの SHIORI を 1 つの型で持ち、要求を回す |
| Requirements | 2.1, 2.6, 4.2, 4.3, 4.5, 6.1, 6.4 |

```rust
pub enum ShioriEngine {
    V4(shiori4_host::GhostRuntime<RelayHost>),
    V3(shiori4_host::V3Runtime),
    Legacy(ShioriByteProxy),
}
impl ShioriEngine {
    /// 今の旗で DLL を開き、発見の順で読む。成功なら読んだ口の ack の値も返す。
    pub fn load(dll_path: &Path, load_dir: &Path, relay: RelayHost) -> Result<(Self, LoadAck), EngineLoadError>;
    /// REQUEST の中身 1 つを回し、RESPONSE の中身を返す（失敗も応答の形にして返す）。
    pub fn request(&mut self, payload: &[u8]) -> Vec<u8>;
    /// 受け付け済みの post を RelayHost::on_post へ流す（V4 だけ・ほかは何もしない）。
    pub fn pump(&mut self);
    /// SHIORI がパニックした後か（V4・V3）。
    pub fn is_poisoned(&self) -> bool;
    /// unload してライブラリを外す。
    pub fn close(self);
}
```
- 開き方: `ShioriByteProxy` の今の開き方（`load_library_quiet`＝`LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`・読む間だけエラーの窓を止める）を `ShioriByteProxy::open(dll_path) -> Result<HMODULE, ProxyError>` に取り出して使う。取っ手を `shiori4_host::libloading::os::windows::Library::from_raw` で包み、`GhostRuntime::from_library` → `V3Runtime::from_library` の順に渡す。従来の口と決まったら、戻ったライブラリを `into_raw` で取っ手に戻し、`ShioriByteProxy::from_module(module, load_dir)` に渡す（DLL を 2 回開かない）。`ShioriByteProxy::load` は `open` と `from_module` を続けて呼ぶだけになり、今の試験はそのまま通る。
- load のパス: `load_dir`（親が整えた形）を `Path` のまま `from_library` に渡す。UTF-8 への直しと検査は上流の芯が行う（要件 4.3）。
- `request`:
  - V4: `frames::decode_v4_call` → `request` か `notify` を呼ぶ → `encode_v4_reply(状態, 本文のバイト列)`。芯が負の状態を返したら、その状態と空の本文を返し、`[helper]` の行に残す。枠が壊れていたら 500 と空の本文。
  - V3: 中身を UTF-8 として読み（読めなければ今の 500 の全文）、`V3Runtime::request` の戻りの全文をバイト列にして返す。芯のエラーは `[helper]` の行に残して今の 500 の全文。
  - Legacy: 今の `ShioriByteProxy::request` のまま。
- 応答は呼び出しの中で `Vec<u8>` に写してから運ぶので、SHIORI を外した後に捨てても落ちない（要件 6.4。0.1 以降は応答のメモリが芯のもので、順の縛りも無い）。
- スレッド: `ShioriEngine` は `!Send`。helper の窓の状態が持ち、M だけが触る（要件 4.5）。

#### RelayHost と QuerySlot（`crates/shiori-host32-helper/src/relay_host.rs`）

| Field | Detail |
|-------|--------|
| Intent | SHIORI からの札を受けて親へ運ぶだけの `shiori4_host::Host` |
| Requirements | 5.1, 5.4, 5.5, 5.9 |

```rust
pub struct RelayHost { /* helper の窓と受信窓の HWND（u32）・Arc<QuerySlot>・Option<UplinkSender>・通し番号 */ }
impl shiori4_host::Host for RelayHost {
    fn name(&self) -> &str;                      // "areka"
    fn request(&self, req: &str) -> ShioriResponse;   // M から・同期の問い合わせ
    fn on_post(&self, post: Post);               // M の pump の中・送りの列へ積む
    fn log(&self, level: i32, msg: &str);        // 任意のスレッド・送りの列へ積む
    fn wake(&self);                              // 任意のスレッド・自窓へ WM_NULL を置く
}

/// 待っている問い合わせの番号と、届いた答えの受け皿（M の窓の手続きと RelayHost が共に持つ）。
pub struct QuerySlot { /* Mutex<(Option<u32> 待っている番号, Option<(i32, String)> 答え)> */ }
```
- `request`: 番号を 1 つ進めて受け皿に「待っている」と書く → 締め切り（`frames::query_deadline(今の時刻, 問い合わせの上限)`）を載せた HostRequest を `send_copydata_detached` で受信窓へ送る（上限は `HelperParams::query_timeout`）→ 戻ったら受け皿から答えを取り、「待っている」を消す。送りの失敗・上限・答えなしは `[helper]` の行に残し、500 と空の本文を返す。錠は送りの前に放す（送りの待ちの中で窓の手続きが受け皿に書く）。
- `on_post`: `post.into_parts()` の原文だけを使い、`Completer` は捨てる（完了は ② が普通の要求として送る）。
- `accept_post` は上流の既定（全部受け付ける）のまま。
- 受信窓が無い（LOAD に HWND が載っていない）とき: `request` は 500、post と log は `[helper]` の行に書く（黙って捨てない）。
- V3・Legacy では `RelayHost` を作らない＝口が無い（要件 5.9）。

#### Uplink（`crates/shiori-host32-helper/src/uplink.rs`）

| Field | Detail |
|-------|--------|
| Intent | post と log を、SHIORI のどのスレッドも待たせずに親へ送る |
| Requirements | 5.4, 5.5, 6.2 |

```rust
pub enum Outbound { Post(String), Log(i32, String) }
pub struct Uplink { /* mpsc の送り口・スレッドの取っ手・post を閉じた印・列を閉じた印 */ }
impl Uplink {
    /// `send_timeout` は 1 通の送りの上限（問い合わせの上限＋5s）。
    pub fn start(self_hwnd: u32, inbox_hwnd: u32, send_timeout: Duration) -> Self;
    pub fn sender(&self) -> UplinkSender;        // Clone・Send・Sync。積むだけで待たない
    /// これより後、まだ送っていない post を捨てる（log は送る）。
    pub fn close_posts(&self);
    /// 今の時点で列に在るものを送り切るまで待つ（上限つき）。
    /// 間に合わなければ列を閉じ（以後は積んでも送らない）、送らずに捨てた数を返す。
    pub fn flush(&self, timeout: Duration) -> Result<(), Dropped>;
}
pub struct Dropped { pub count: usize }
impl Drop for Uplink { /* 列を閉じ、S が終わるのを 1s まで待つ。過ぎたら [helper] の行に残して置いていく */ }
```
- スレッド S は列から 1 つずつ取り、HostPost／HostLog を `send_copydata_detached` で受信窓へ送る（上限 `send_timeout`）。やり直さない。記録は 2 つに分ける: 上限で戻ったら「届いたか分からない（後で配られることがある）」、ほかの失敗（宛先の窓が無いなど）は「送れなかった」。どちらも `[helper]` の行（標準エラー）に書き、送りの列には積まない。
- State: 列（順を保つ）・post を閉じた印・列を閉じた印（どちらも `AtomicBool`）。
- **流し切り**（`FLUSH_TIMEOUT`＝2s）は 3 か所で必ず行う: load-ack の前（成功でも失敗でも）・unload-ack の前・パニックの後の終わりの前。`Err(Dropped)` なら捨てた数を `[helper]` の行に残して先へ進む（ack を待たせ続けない）。
- unload: M が `close_posts` → `ShioriEngine::close`（芯がまだ pump していない post を捨てて unload）→ `flush` → `Uplink` を落とす → unload-ack。SHIORI が unload の中で出した log はこの流し切りで届く。
- **S の止め方**（`Drop` の契約）: 列を閉じ、S が終わるのを 1s まで待つ。S が送りの待ちの中にいて終わらなければ、`[helper]` の行に残して置いていく（S は今の 1 通の上限で必ず戻り、列が閉じているのを見て終わる。送りの枠と中身は `send_copydata_detached` が持つので、置いていっても読む先は生きている）。`Uplink` を落とすのは: unload の後始末・load が失敗したとき・load の結果が v3 互換モードか従来の口だったとき（口を開かないので要らない）・`run` が戻るとき（どの道でも。試験のプロセスで回したとき、`run` が戻った後は列が閉じているので、送りかけの 1 通のほかは何も送られない）。製品ではこの後すぐプロセスが終わる。

#### helper の窓と `run`（`crates/shiori-host32-helper/src/window.rs`・`lib.rs`・`main.rs`）

| Field | Detail |
|-------|--------|
| Intent | 札の受け口とメッセージの輪。試験のプロセスからも回せる入口 |
| Requirements | 2.1, 4.5, 6.1, 6.3, 10.2 |

```rust
// lib.rs
pub struct HelperParams {
    pub parent_hwnd: u32,
    pub load_dir: PathBuf,
    pub shiori_name: String,
    /// 同期の問い合わせ 1 つの上限。製品は `frames::QUERY_TIMEOUT`、試験は短い値を渡せる。
    pub query_timeout: Duration,
}
/// 窓を作り HELLO を送り、UNLOAD まで輪を回す。戻りはプロセスの終了コード。
pub fn run(params: HelperParams) -> i32;
```
- `main.rs` は標準の取っ手の受け継ぎを落とし、引数と環境から `HelperParams` を作り、`std::process::exit(run(params))` するだけ。試験は試験のプロセスのスレッドで `run` を呼ぶ（製品の道では使わない＝要件 10.2）。
- 窓の状態: `proxy: RefCell<Option<ShioriByteProxy>>` を `engine: RefCell<Option<ShioriEngine>>` に替え、`loaded: Cell<Option<LoadAck>>`・`query: Arc<QuerySlot>`・`uplink: RefCell<Option<Uplink>>` を足す。
- 札ごとの腕:
  - LOAD: 中身から受信窓を読む → `Uplink::start` と `RelayHost` を組む → `ShioriEngine::load` → `flush`（成功でも失敗でも。v4 の load の失敗の理由の log を ack 0 より前に送り切る）→ 読んだ口が v4 でなければ `Uplink` を落とす → ack（読んだ口の値）。もう読んであれば、読んだときの ack を返す（今の冪等のまま）。
  - REQUEST: 今のまま（`in_dll_call` の見張り・最中の REQUEST は 500）。v4 のとき最中の REQUEST へ返す 500 は v4 の枠にする。応答を送り終えたら `pump`。
  - HOST_RESPONSE（新）: `decode_host_reply` → 待っている番号と合えば受け皿へ、合わなければ `[helper]` の行に残して捨てる。相手へは何も送らない。
  - UNLOAD: 最中でなければ、後始末（`close_posts` → `close` → `flush` → `Uplink` を落とす）の後に ack。最中なら今のまま ack を先に返し、同じ後始末を呼び出しが戻ってから行う（G5 の ⒜）。
- 借りの決まり: 送り（`send_copydata_detached`・`send_copydata_response`）をまたいで `uplink`・`engine` の借りを持たない（送りの待ちの中で窓の手続きが入れ子で入る）。`engine` は SHIORI の呼び出しの間、可変に借りたままになる（`GhostRuntime::request` は `&mut self`）。`in_dll_call` が立っている間、ほかの腕（入れ子で届いた LOAD・UNLOAD・REQUEST・輪の `pump`）は `engine` を借りない。
- 終了コード: 0＝UNLOAD で終わった（今のまま）・2＝起動の失敗（今のまま）・**3＝SHIORI がパニックした**（`is_poisoned`）。パニックの後は、その応答を親へ返してから SHIORI を外し、流し切って `Uplink` を落とし、輪を抜ける。親は今の「helper が途中で落ちた」の道（`helper_exited`→`ShioriDown`）で扱う（要件 6.3・shiori4 の戻り値の決まり 2）。

### 試験

#### 試験用の v4 DLL（`crates/shiori-host32-testdll-v4/`）

| Field | Detail |
|-------|--------|
| Intent | 実際の DLL の境目を越える v4 の相手 |
| Requirements | 10.1 |

- crate 名 `shiori-host32-testdll-v4`・lib 名 `shiori_v4`（出力 `shiori_v4.dll`）・`crate-type = ["cdylib", "rlib"]`。rlib は建てた DLL の場所を返す `locate_built_dll()` と `DLL_FILE_NAME` を持つ（今の `shiori4_testdll::locate_built_dll` と同じ決め方）。`shiori4_testdll.dll`（COM）と名前がぶつからない。
- `shiori4::Ghost` と `shiori4::Adapter` で作り、`shiori_get_api` は自分で書き出す（下の切り替えのため）。
- 働き（イベント名で分かれる。ほかは 204）:

| イベント | 働き |
|---|---|
| `OnBoot`・`OnFirstBoot` | 決まった挨拶の台本を `Value` で返す |
| `OnClose` | 決まった終わりの台本を返す |
| `OnTestDir` | load で受け取った dir をそのまま `Value` で返す（要件 4.4） |
| `OnTestQuery` | `host.request` を Reference0 の原文で呼び、返った状態と本文を `Value` で返す（要件 10.4） |
| `OnTestPost` | Reference0 の原文を呼び出しの中から `host.post` する |
| `OnTestPostFromThread` | 別スレッドから Reference0 を post し、log を 1 行出す |
| `OnTestLog` | Reference0 を `host.log` する |
| `OnTestBadUtf8` | UTF-8 でない本文を返す（要件 3.4） |
| `OnTestPanic` | パニックする（終了コード 3 の道） |

- load の中で log を 1 行出し、`host.request` を 1 回呼ぶ（load の中の問い合わせの道）。
- unload（Drop）の中で log を 1 行出す（unload の中の log の道）。
- 同じプロセスに 2 つ以上のインスタンスを持てる形にする（状態は全部 `Ghost` の値の中に持ち、static を使わない）。`engine_tests`・`v4_inproc` は 1 つの試験のプロセスの中で並んで同じ DLL を読む（上流の `Adapter` は 1 つの表から複数のインスタンスを作れる）。
- 切り替え: DLL 自身のファイル名の幹が `_v3` で終われば `shiori_get_api(4)` は NULL（v3 互換モードだけ）、`_loadfail` で終われば v4 の load が失敗する。試験は同じ DLL を名前を変えて置く（環境変数は試験のプロセスの中で並んで走る試験どうしがぶつかるので使わない）。

## Data Models

持ち続けるデータは無い。境界を越える形は「frames」の札の表が全部。値の形:
- 数は u32／i32 のリトルエンディアン。文は UTF-8。HWND は今の決まりどおり u32。
- v4 の応答の本文だけはバイト列のまま運ぶ（UTF-8 かどうかは親が確かめる＝要件 3.4 の記録を親の記録に残す）。

## Error Handling

### Error Strategy
失敗は全部「記録（error か warn）＋ `Err` か失敗の応答」で表に出す。記録の無い失敗の道を作らない。

| 失敗 | どこで分かるか | 扱い |
|---|---|---|
| 候補のヘッダを読めない・機械の種類を知らない・今の機械で動かせない | `select` | その候補を飛ばし `warn!`（`shiori_dll_candidate_skipped`）・次の候補へ |
| 使える候補が 1 つも無い・helper が無い／合わない | `select` | `error!`（`shiori_dll_unselectable`）＋`Err` → 今の `ShioriDown` の道（最初の起動はダイアログ・切り替えは既定へ戻る） |
| `shiori_get_api` を持つ DLL の load の失敗 | helper の `ShioriEngine::load` | `[helper]` の行＋ack 0 → 親は `Err`。v4 の理由は SHIORI の log（HostLog）でも届く |
| x64・arm64 の helper で従来の口だけの DLL | discover | 同上（`NoAllowedEntry`） |
| v4 の応答が UTF-8 でない・枠が壊れている | 親の `shiori4::parse_response` | `error!`（`shiori_response_unreadable`）＋`ShioriError::Parse` |
| 芯の負の状態（ABI のエラー） | helper → 親 | helper が `[helper]` の行・親は `ShioriError::Abi` |
| SHIORI のパニック | helper | 応答を返した後に SHIORI を外して終了コード 3 → 親の `helper_exited` |
| 問い合わせの送りの失敗・上限・答えなし | helper の `RelayHost::request` | `[helper]` の行＋SHIORI へ 500。上限で戻った送りの枠は解放しない |
| 問い合わせが締め切りを過ぎて届いた | 親の HostInbox | warn（`host_query_expired`）。受け側の口を呼ばない |
| 受け側の口が締め切りを過ぎて戻った・panic した・答えを送れない | 親の HostInbox | `error!`（`host_query_failed`・理由つき）。締め切り過ぎは答えを送らない（口の中の働きは済んでいることがある） |
| post・log の送りが上限で戻った | helper の Uplink | `[helper]` の行「届いたか分からない」（標準エラー → 親の warn）・やり直さない・枠は解放しない |
| post・log を送れなかった（宛先の窓が無いなど） | helper の Uplink | `[helper]` の行「送れなかった」・やり直さない |
| 流し切りが上限に間に合わない | helper の Uplink | 列を閉じ、捨てた数を `[helper]` の行に残して先へ進む |
| 送りのスレッドが止まらない | helper の `Uplink` の `Drop` | 1s 待って `[helper]` の行に残し、置いていく |
| 受け側の口が戻らず受信スレッドが止まらない | 親の `HostInbox` の `Drop` | 5s 待って `error!`（`host_inbox_stop_timeout`）・待つのをやめる |
| 壊れた札・知らない札・ほかの送り手 | 親の HostInbox・helper の窓 | warn で記録して捨てる・往復は続く |
| helper が終わらない・落ちた | 今の lifecycle・terminator | 今のまま |

### Monitoring
- 親の新しい記録（`target`）: `ghost-boot`＝`shiori_dll_candidate_skipped`・`shiori_dll_unselectable`・`shiori_entry_resolved`・`charset_fixed_utf8`／`areka-shiori-host`＝`inbox_frame_ignored`・`host_query_expired`・`host_query_failed`・`host_inbox_stop_timeout`・`host_sink_panicked`（受け側の口の post・log の panic）／`shiori4-host`＝既定の受け側の `host_post_unhandled` と SHIORI の log。
- helper の行は今どおり標準エラー（親が warn で回す）。v4 の SHIORI の log はこの行に混ぜず、HostLog で運ぶ（段階を保つ・UTF-8 のまま届く）。
- 消える記録: `helper_not_i686`（`helper_select` の `HelperMachineMismatch` が代わりに、起こす前の失敗として出す）。

## Testing Strategy

試験の根と一時フォルダはワークツリーの `target/` の下だけ。実際のプロセスと DLL を使う試験は偽物に替えない。

### 純粋な判定（DLL もプロセスも使わない・要件 10.5）
- `helper_select_tests`: `dll_candidates` が x64 で「`.x64.dll`→接尾辞なし」、arm64 で「`.arm64.dll`→`.x64.dll`→接尾辞なし」を返す（上流の表と同じ）。`image_machine` が 0x014c・0x8664・0xAA64・そのほか・`MZ` なし・短い見出しを分ける。`select` が、作った小さな PE の見出しのファイルで次を返す: 接尾辞つきと接尾辞なしの両方が使えるなら接尾辞つき／機械の種類から helper の arch／候補がどれも無ければ `NoUsableCandidate`／知らない機械の種類・PE でない・途中で切れたファイル・x64 の機械での arm64 の候補は飛ばして次の候補を選び、`skipped` に理由つきで載る／在る候補を全部飛ばしたら `NoUsableCandidate`（`skipped` つき）／使える候補の helper が無い・helper の機械の種類が違うときは次の候補へ進まず失敗。`HelperSet::in_dir` の 3 つの名前（接尾辞なしの名前を返さない）。
- `discover_tests`: `after_v4`・`after_v3`・`legacy_entry` の表の全部の組（`shiori_get_api` を持つ DLL の失敗で従来の口へ戻らない・x64 の許す口では従来の口が `NoAllowedEntry`・x86 では `loadu` が `load` より先）。
- `frames_tests`: 各枠の往復・短い枠・知らない値・UTF-8 でない文。`MsgTag` の 6〜9（今の `msgtag_unknown_is_err` の「知らない札」は 10 以上へ）。`query_deadline`・`remaining` が、渡した時刻で締め切りの前・ちょうど・後を分ける（時計を呼ばない）。
- `shiori4_tests`: `build_request` の出力が、同じ入力の `shiori3::build_request` から開始行・`Charset` の行・終わりの空行を外したものと 1 バイトも違わない。`parse_response` の 200・204・400・500・`ErrorLevel`・負の状態・UTF-8 でない本文・短い枠。3.0 の今の檻（`shiori3_tests`・`shiori3_charset_tests`）が変えずに緑（要件 9.1）。
- `host_sink_tests`: `RejectingHostSink::request` が 400 と上流の拒否の本文を返す・post と log が記録を 1 行ずつ残す（段階の写し）。
- `host_inbox_tests`（窓なし）: `classify_inbox` が 6・8・9 を分け、ほかの札・壊れた枠・UTF-8 でない文を捨てる側に分ける。締め切りを過ぎた問い合わせ（時刻を引数で渡す）が「口を呼ばずに捨てる」に分かれる。
- `host_inbox_tests`（窓あり・同じ crate）: 戻らない受け側の口（合図が来るまで止まる）を呼ばせたまま `HostInbox` を落とすと、5s の上限（試験では短い上限を渡す入口を使う）で戻り、`host_inbox_stop_timeout` が 1 行出る。止める印の後に届いた札では口が呼ばれない。

### 試験のプロセスの中で回す（要件 10.2・10.4）
- `engine_tests`（helper の crate・x64 の全体の試験と i686 の段の両方で走る）: 試験用の v4 DLL を `ShioriEngine::load` で読み、ack が v4・`OnBoot` の往復・notify・`OnTestBadUtf8` の本文がバイト列のまま返ること。名前を `_v3` にした写しで ack が v3 互換モード・全文の往復。`_loadfail` で失敗して従来の口へ進まないこと。今の機械の arch では従来の口だけの DLL（その arch で建てた `shiori-host32-testdll`。置き場は試験の道具が探し、無ければ建て方を書いて panic する）が失敗、x86 では `shiori.dll`・`shiori_loadu.dll` が今どおり読めること（要件 2.4・2.5）。
- `uplink_tests`: 積んだ順に送られる・`close_posts` の後の post は送られず log は送られる・受け手が止まっているとき `flush` が上限で戻って列を閉じ、捨てた数を返す・閉じた後に積んだものは送られない・`Uplink` を落とすと S が終わる（受け手が止まっていても 1s で戻る）・上限で戻った送りの後で受け手が配っても、読んだ中身が送ったものと同じ（同じプロセスの中・`send_copydata_detached`）。
- `crates/shiori-host32-host/tests/v4_inproc.rs`: 親の窓＋`HostInbox`＋記録する受け側の口を作り、別のスレッドで `shiori_host32_helper::run` を回して、
  - LOAD の中の問い合わせと log が受け側の口に届き、ack が v4。log は ack が返る前に口に届いている（流し切り）。
  - `_loadfail` の写し: ack が 0 で返り、その前に SHIORI の失敗の理由の log が口に届いている。`run` を終わらせた後、S が残っていない。
  - `OnTestQuery`: 親が REQUEST の待ちの中にいる間に受け側の口が呼ばれ、答えが SHIORI の応答に入って返る。上限の中で終わる（止まらない）。
  - 上限超え: 受け側の口がわざと helper の側の上限（`HelperParams::query_timeout` で短くする）を超えて寝る場合、SHIORI に 500 が返り、往復は終わり、答えは送られず（`host_query_failed` の `overrun`）、次の往復が通る。
  - 締め切り切れ: 受け側の口の `post` をわざと寝かせて I をふさぎ、その間に `OnTestQuery` を出す。SHIORI に 500 が返り、I が手空きになった後も口の `request` は 1 度も呼ばれず、取り消された問い合わせは受信窓に届かない（`host_query_expired` は 0 行）。締め切りと上限の隙間に届いた問い合わせを捨てる腕は、窓を使わない `classify_inbox` の試験で固める。
  - `OnTestPost`・`OnTestPostFromThread`・`OnTestLog`: 往復の外でも受け側の口に届く（親の A は取り出しを回さない）。post どうしの順。
  - UNLOAD: unload の中の log が ack より前に届く。積んだまま UNLOAD した post は届かない。接続（`HostInbox`）を落とした後は口が呼ばれない。`run` が戻った後、S が残っていない。
  - `OnTestPanic`: 応答が返り、`run` が 3 で戻る。
  - helper の窓へ偽の HOST_RESPONSE（番号違い）・親の受信窓へ別の窓からの札を送っても、往復が続く（要件 5.8）。
  - 試験の組み方の決まり: 今ある 5 つの札（REQUEST など）は枠と中身を送り手のスタックに持つので、同じプロセスの中で回す試験では、helper のスレッドが生きている間に A の往復を上限で見捨てない（上限は十分長く取り、止めるときは UNLOAD か helper のスレッドの終わりを待つ）。新しい 4 つの札はこの決まりに頼らない（`send_copydata_detached`）。

### 実際の helper のプロセス（要件 10.3・4.4・9.2）
- `crates/areka-ghost/tests/ghost/shiori4_helper_e2e_test.rs`: 試験用の v4 DLL を `shiori_v4.x64.dll`（今の機械の arch の接尾辞）として置いたゴーストを、`real_connect`（`HelperSet::explicit`・記録する受け側の口）で起こし、起動〜挨拶〜終了、`OnTestDir` の値が渡した形のパス（絶対・区切り・末尾の区切り）、`OnTestQuery`・`OnTestPost`・`OnTestLog` が受け側の口まで届くこと、descript.txt に `shiori.forceencoding,Shift_JIS` を書いても UTF-8 で通り `charset_fixed_utf8` が出ること。
- 同じ試験の i686 の組: i686 で建てた試験用の v4 DLL を接尾辞なしで置き、i686 の helper が選ばれて v4 で読めること（要件 1.3・2.5）。接尾辞つきと接尾辞なしの両方を置いたとき接尾辞つきが選ばれること。
- 飛ばす道の実機の組: 今の機械の arch の接尾辞つきの名前に壊れたファイル（PE でない）を置き、接尾辞なしに i686 の v4 DLL を置くと、`shiori_dll_candidate_skipped` が 1 行出て i686 の helper で起動する（要件 1.7）。
- helper の場所: x86 は `target/i686-pc-windows-msvc/{debug,release}`、今の機械の arch は `target/<今の機械のターゲット>/{debug,release}`（どちらも明示のターゲットで建てた cargo の出力。無ければ建て方を書いて panic する）。`HelperSet::explicit` で直に指し、`areka.exe` の隣の写しは使わない。
- 今ある試験が緑のまま: kanade の `real_helper_test.rs`（i686 の helper と偽の DLL）・`areka` の実機の起動の試験（emo2 ほか検体・起動・挨拶・終了。窓口が `areka.exe` の隣へ `areka-shiori-host.x86.exe` を揃える）・`shiori_inproc*`（要件 9.2・9.3）。
- 起動の設定: `default_helper_dir` が起動した exe の親フォルダを返す・`shiori_wiring_for` が「読む」で `Helper { helper_dir }` を返す（今の `boot_config_ghost_wiring_tests`・`boot_config_module_policy_tests` を追随させる）。

### 配布（要件 7.3・10.6）
- `tools/package.ps1` の `check static linking` と zip の検査が、3 つの helper（`.x86.exe`・`.x64.exe`・`.arm64.exe`）それぞれの機械の種類（0x014c・0x8664・0xAA64）を照らし、合わなければ止まる。接尾辞なしの名前の helper が zip に在れば止まる（許す実行ファイルの一覧に無い）。arm64 の helper は起こさない（機械の種類だけ）。`tools/package.selftest.ps1` の表を追随させる。

## Optional Sections

### Security Considerations
- 受信窓は、HELLO で確かめた helper の窓を送り手に名乗る札だけを受ける。`wParam` は自己申告で、同じ利用者の別のプロセスの騙りは防げない（今の RESPONSE と同じ線引き。同じ利用者のプロセスはもっと強いことができる）。
- 親は DLL のファイルの先頭を読むだけで、開かない。DLL の初期化のコードが動くのは helper のプロセスの中だけ。
- 既定の受け側は何も許さない（全部の問い合わせを拒否する）。

### Performance & Scalability
- 接続 1 つにつき親のスレッドが 1 つ（受信）、v4 の helper のスレッドが 1 つ（送り）増える。周期の取り出しは足さない。
- 同期の問い合わせ 1 つは、プロセスをまたぐ送りが 2 回（行きと答え）。測って決める的は置かない（shiori4 の規約が「遅くなりうる」と書く範囲）。

### Migration Strategy
- データの移し替えは無い。配布物の helper は `shiori-host32-helper.exe` の 1 つから `areka-shiori-host.x86.exe`・`.x64.exe`・`.arm64.exe` の 3 つになり、前の名前の helper は入らなくなる。前の版の上へ上書きで入れた場合に残る古い `shiori-host32-helper.exe` は、本体が探さないので使われない。
- 開発の作業場: 前の道具が `target/debug/shiori-host32-helper.exe` を i686 版で上書きしたままの作業場でも、本体と試験はそのファイルを読まないので害が無い。
- 実装の順の縛り: 入れ子の問い合わせの往復（`v4_inproc` の `OnTestQuery`・上限超え・締め切り切れの 3 本）を、受け側の口の先や選び分けより前に通す。ここが通らなければ往復の形を見直す（`research.md` の「一番の山」。設計の段では試作を動かしていない）。
- steering（`tech.md` の依存と全体の試験の段・`structure.md` の「i686 専用 helper」の行）は完了の段で追随させる。
