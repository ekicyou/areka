# 設計の検証: ghost-fmo

- 検証した日: 2026-12-23
- 対象: `requirements.md`・`design.md`・`research.md`・`brief.md`。あわせて `ghost-communicate` と `currentghost-property-others` の設計のうち分け合う所
- 調べ方: 今のコードと検体の辞書を読み、YAYA の文書を引いた。Linux のコンテナなので、ビルド・テスト・SSP の測りは実行していない。上流の 2 つの spec は未実装なので、その部分は設計の文とだけ比べた
- パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`session/`＝`crates/areka-session/src/`

## 設計レビューの要約

判定は **条件つきの GO** である。伝え終えてから載せる順、読み込みごとに変わる識別 ID、よその組を残す入れ替えは、コードと検体の辞書に照らして成り立つ。タスク分解の前に重大な問題の 3 件を `design.md` に反映する。1 は記憶を失う範囲が設計の見積もりより広く、2 は最初のタスクが書いてあるとおりには作れない。

## 重大な問題

### 🔴 1. OS の終了で 1 体が待ち合うと、ほかのゴーストの記憶も失われうる

- **問題**: 決め 10 は、互いに待つ場合を 3 秒の見張りに任せる。「残る弱さ」は、失うのを「そのゴースト」の記憶だけと書く。
- **根拠**:
  - YAYA の文書は、`DIRECTSSTP` が失敗する条件を「送信先が5秒以内に応答しなかった」と書く（yaya-docs `functions/DIRECTSSTP`）。上限の 3 秒（`session/session_end.rs` の `SESSION_END_SHIORI_LIMIT`）が必ず先に来る。
  - `shutdown_all_seats` は席を 1 つずつ降ろし、全部の席に同じ予算を渡す（`session/ghost_seats_shutdown.rs:86` からの説明と本体）。見張りの待ちは `limit - started.elapsed()` なので（`kanade/shiori/probe.rs:151`）、1 体目が使い切ると、2 体目からは待ち 0 で打ち切られる。
  - 強制終了の `OnClose` は NOTIFY でも辞書の処理が走る。その中で `GET_PROPERTY` を呼ぶ辞書が当たる。今は番号が 0 なので、送信はすぐ -1 で戻る。
- **影響**: `hwnd` を送り始めると、OS の終了で関係の無いゴーストまで記憶を書けず、起動中の印が残る。次の起動は「前回落ちた」扱いになる。要件 4 の目的「FMO を使わないゴーストの動きが今と変わらない」に反する。
- **直し方**: 強制終了の理由が `SystemAll` で、`hwnd` を伝え終えているとき、通知の列の先頭に、番号を全部 0 にした NOTIFY `hwnd` を足す。
  - 足す所は `kanade/schedule/mod.rs` の `force_quit`（`close_all::force_quit_calls` の結果の前）。`execute_batch` は一括の往復を順に全部行うので、相を問わず `OnClose` より先に届く。
  - `SystemAll` を渡す本番の所は `session_end.rs:130` だけなので、ふつうの終わりには影響しない。
  - 検体の `On_hwnd` は 0 を「窓が無くなった」と読み、`HWnd[0]` を 0 に戻す（クローディアの `shiori3.dic` 2051〜2089 行）。その後の `DIRECTSSTP` は、宛先が 0 なのですぐ -1 で戻る。
  - `WindowsState` に「伝え終えた」の印を足し、`windows_tests.rs` に「`SystemAll` では 0 の `hwnd` → `OnCloseAll` → `OnClose` の順」を足す。要件 5.5 か 5.8 に、この 1 件を書く。
- **残るもの**: 終了が始まった時に送信の途中だった SHIORI と、番号を自分で控える SHIORI では、今の案と同じく見張りが切る。「残る弱さ」はこの 2 つに書き直す。
- **採らない案**: 窓を先に壊す案は、`WM_ENDSESSION` を処理中の窓を壊せない。待つ間に送信を配る案は、「配らない」を固定するテスト（`session_end_sync_send_tests.rs`）と食い違い、World の借用中に窓の手続きへ入り直す。
- **要件**: 4（目的）・5.5・5.8　**設計の場所**: 「主な決め」10・「残る弱さ」・「WindowsNotice」

### 🔴 2. 最初のタスクの測りの道具が、書いてある形では作れない

- **問題**: FMO を写す道具を `crates/areka-session/examples/fmo_dump.rs` に置く。例は別のクレートとして組まれるので、`pub(crate)` の `fmo` と、非公開の `mod bindings`（`session/lib.rs:11`）を使えない。道具に束縛と `unsafe` を書けば、「`unsafe` は `session/fmo/win32.rs` だけに置く」に反する。
- **問題の 2 つ目**: 「書く物は要らない（読むだけ）」と「同じ道具に見本の組を書かせて作る」が食い違う。2・9 を測るには、見本の側が FMO と鍵の取っ手を持ち続ける必要も在る。
- **影響**: この測りは止まる条件（2・8・9）を決める先頭のタスクである。ここが作れないと、後のタスクを始められない。
- **直し方**: PowerShell の `tools/fmo-probe.ps1` に替える。.NET の `MemoryMappedFile` と `Mutex` で足り、束縛もビルドも要らない。動きは、⑴ 鍵を取って全文を写す、⑵ 見本の組を足す、⑶ 終えるまで取っ手を持ち続ける、の 3 つにする。
- **測りの 10**: 文書から「5 秒で失敗・答えない窓には空の文字列」と分かる。実機では、答えない窓からすぐ戻るかだけを見る。
- **要件**: 8.3　**設計の場所**: 「測る値と仮の答え」・「File Structure Plan」・「タスクの順」1

### 🔴 3. SHIORI だけの読み直しで、組を外す時点が決まっていない

- **問題**: `withdraw` は「席の組を外す」と書くが、書き手へ渡すのは `FrameFinalize` の系の 3 だけである。`rebuild_runtime_in_place` は、降ろすことから新しい SHIORI を起こして結線し直すまでを、1 回の呼び出しで行う（`session/ghost_session_runtime.rs:78`〜`201`）。印を立てるだけの `withdraw` では、頼みが出るのは新しい SHIORI が起き始めた後になる。
- **影響**: 要件 5.4 の「SHIORI を読み直す間は組を外しておく」を満たさない。識別 ID が変わるので自分を覚え続けることは無いが、要件 8.2 のテスト（答えの前に組が載らない）は、書き方しだいで失敗する。
- **直し方**: 「`withdraw` は `told` を空にし、その場で残りの席の `Rows` を書き手へ渡す」と書く。系の 3 と同じ関数を呼べばよい。`desk_tests.rs` では、新しい実行系が起きる前に、その席の無い `Rows` が出たことを確かめる。
- **要件**: 5.4・8.2　**設計の場所**: 「FmoDesk」・「席の状態」

## 軽い指摘

> 今の形: `quit_app`・`close_windows_for_restart` は `areka-runtime/src/app_exit.rs`、`FirstExit` は `areka-interface/src/exit.rs`。消す頼みは `quit_app` からでなく `exit_wait::begin_close` から出す。中身は `design.md` が正本。

| 番号 | 問題と根拠 | 直し方 |
|---|---|---|
| 1 | 系は「番号が全部 0」のときだけ外す。本体側の窓より先にほかの窓ができると、`hwnd` が 0 の組が載る。要件 1.2 と合わず、ほかの areka は「窓が無い組」として消す | `row_of` は `characters[0]` が 0 なら `None` を返す |
| 2 | `on_notified` は「最初の `Notified`」で見分ける。`steady_notify_reply` の腕には `origin` が在る（`kanade/schedule/mod.rs:707`） | `in_flight` が在り、`origin` が `"hwnd"` のときだけ知らせを返す |
| 3 | `KanadeNotice` を漏れなく書く本番の `match` がもう 1 つ在る（`session/ghost_session_handle.rs:275` の `notice_kind`） | 変えるファイルの表に足す |
| 4 | `tools/package.ps1:719` も本物の areka を起こす。名前を渡さないと利用者の FMO に書く（要件 8.6） | `--fmo-name` を渡す。表に足す |
| 5 | `quit_app` は、受け口が無いと途中で戻る（`session/app_exit.rs:135`）。`begin_clear` をその後に置くと頼みが出ない | `despawn_app_windows` の直後に置く。`take_closer` も、頼みが未送信なら出す |
| 6 | `Clear` に期限の欄が無い。書き手は「残り時間の中で」消せない | `Clear { deadline, done }` にする |
| 7 | `Clear` の後の `Rows` は送信に失敗し、「スレッドが落ちた」の `fmo_unavailable` が残る | 机に「閉じた」の印を持ち、以後は送らない |
| 8 | `open` も鍵を待つが、取れないときのやり直しは次の `Rows` まで無い。要件 3.3 に反する | `OpenError` の「鍵が取れない」は `RETRY` の対象にする |
| 9 | 全部 0 の FMO を開いたとき、大きさの欄を書く所が無い（書くのは新しく作ったときだけ） | 空とみなした回は、組が 0 でも欄に `0x00010000` を書く |
| 10 | 系が排他かどうかを書いていない。`GhostSeats` と `lineup(&World)` を読むので、排他の系になる。毎回 `world.query()` を呼ぶと確保が起きる | 「排他の系・`QueryState` を引数で持つ」と書く |
| 11 | `alloc_idle_tests.rs` が回すのは `frame_system` だけで（269 行）、`FrameFinalize` は回らない。机を据えても新しい系を数えない | 新しい系を直に回して数える区間を足す |
| 12 | `SeatWindowsTold` に、最後に送った番号の組の欄が無い。前との比べと、`WindowsTold` が届いた時の確定に要る | 「送った値（`load`・番号の組・通し番号）」を欄に足す |
| 13 | 倒れ先で席に据え直す `reseat_session` は `wire` を呼ばない（`session/ghost_seats.rs:205`）。`load` が前のまま残る | `reseat_session` でも `load` を進める |
| 14 | 要件 8.1 の「置き換える文字」、1.8、7.2 の「サーフェスだけなら `info` を出さない」を確かめるテストが無い | `encode_ansi` のテストは OS の口に置き、要件 8.1 の文を合わせる。1.8 は起動の試験、7.2 は書き手のテストに足す |
| 15 | `spawn_actor` は、スレッドを起こせないと panic する（`crates/areka-actor/src/spawn.rs`）。要件 4.3 の「起動を続ける」に反する | ほかのアクターと同じ扱いにするなら「残る弱さ」に書く |
| 16 | `makoto-dll-host` の文書に `modulestate` の語が無く、`property-ipc-transport` の brief に `hwnd` が無い。頼んだ仕事が相手に書かれていない | 2 つの brief に 1 行ずつ申し送る |

## 良い所

- **載せる条件と識別 ID の組み合わせ**: 検体の辞書は、全文が前と同じなら一覧を作り直さない。`load` を識別 ID に入れると、窓の番号が同じでも全文が必ず変わるので、書き込みの順に頼らず自分を除ける。
- **書き手の分け方**: 中身の組み立てを純粋な関数にし、OS の口と鍵を 1 本のスレッドに閉じている。SSP の測りが外れたときに直す所も、関数の名前まで決まっている。

## 重点の確かめ

問題が見つからなかった所を書く。

| 場面 | たどった結果 |
|---|---|
| 前の実行系の古い `WindowsTold` | 受信端は起動ごとに新しい。読み直しでは `drain_notices_on_remove` が捨てる（`session/ghost_session_runtime.rs:194`）。同じ回に取り出した分は停止の知らせより前に捌かれ、その後で `told` が空になる |
| 答えの取り違え | `hwnd` を足すのは往復の無い一括だけなので、その一括の往復は 1 つである。`sstp_notify`・`awaiting`・選択・クリックの応答待ちは、どれも往復と一緒に置かれるので、`hwnd` と同時に待たない |
| 2 つの控えと「定常なら空」 | 往復の無い一括が出るたびに 1 つずつ減り、`drive_translating` は往復が無くなるまで回る。`hwnd` → `otherghostname` の順で両方が出終わる |
| 変化の印 | 表は `Arc<RwLock>` の中で変わるので、`Mut` で受けても読むだけでは印は立たない。`set_changed` を呼ぶ形は成り立つ。`wire` は部品ごと入れ直す |
| 切り替え | `reseat_session` までに前の窓は閉じ、その tick の終わりに `told` が空になる。新しい窓は次の tick からなので、前の番号は残らない |
| 起動の失敗 | `boot_first_ghost` が失敗すると `main` は早く戻る。`hwnd` を伝え終えた席は無いので、消す組も無い。取っ手は OS が閉じる |
| 最後の席・強制退避 | どちらも `quit_app` を通る。`request_exit` を呼ぶ本番の所は、ほかに受け口が据えられていないときの逃げ道だけである |
| よその行 | 行を CR+LF で切ってバイトのまま残すので、内容と並びは変わらない。Shift_JIS の 2 バイト目は CR・LF・0 にならない |
| 大きさ | 65,536 − 4 − 終端の 1 で 65,531 バイトとなり、正典 3 と合う |
| 残った組の誤判定 | ほかの areka が窓を作り直す間は、その組が消されうる。その組は持ち主も外す所なので、害は無い |
| 鍵を持つ時間 | 中で行うのは 64KB の読み書き・文字の変換・窓の持ち主の問い合わせだけで、窓への送信は無い |
| `--option dontloadmodule` と 2.x | 空の SHIORI は NOTIFY に成功で答える（`crates/areka-ghost/src/shiori_wiring.rs:376`）。2.x は `basewareversion` のほかを送る。どちらも `Notified` になる |
| 行数 | 表の「今」の値は実際と一致した。どのファイルも 1,000 行を超えない見込みである |

## 最終判定

**条件つきの GO。**層の向き・上流の口・スレッドの分け方は今の作りに合い、要件のどれにも担当の部品が在る。重大な 3 件はどれも、設計の形を変えずに直せる。

次にすること:

1. 設計の話し合いで、重大な 1（`hwnd` を 0 で送り直す）を採るかを決める。採るなら要件 5.5 か 5.8 も直す。
2. 重大な 2・3 と軽い指摘を `design.md` に反映する。
3. `/kiro-spec-tasks ghost-fmo` へ進む。SSP の測り 2・8・9 は、実装の先頭で止まる条件として残す。
