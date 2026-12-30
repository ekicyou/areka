# Design Document: ghost-fmo

> Windows の組み立て・テスト・SSP の測りは、どれも動かしていない。コードを読んで決めた。行数は 2026-12-23 の作業木（ソースは `main` と同じ）の値で、「→」の右は見込みである。

## Overview

**Purpose**: areka のゴーストを、YAYA の標準の辞書と外のアプリから見つけられるようにする。起動中のゴーストの一覧を FMO（名前つきの共有メモリ）に正典の形で載せ、各ゴーストには自分の窓の番号を `hwnd` で知らせる。

**Users**: 2 体以上を並べる利用者は、クローディアのメニューから会話を始められる。FMO を読む道具の利用者は、areka のゴーストも SSP のゴーストと同じに見つけられる。

**Impact**: areka に書き手のスレッドが 1 本増える。kanade には通知の控えが 1 つ、UI への知らせが 1 種類増える。`--fmo-name` は「対応しない」から「効く」に変わる。起動と終了のイベントの並びは変えない。ただし OS のセッションの終了では、先頭に `hwnd` が 1 つ増える。

### Goals
- SSP やほかの areka と同じ FMO を分け合い、よその組を 1 バイトも変えない。
- 自分の番号を知らない SHIORI に、自分の入った一覧を覚えさせない。
- 排他の鍵の待ちで、描画・入力・台詞を止めない。
- SSP の測りが外れたときに直す所を、決まった関数の中に収める。

### Non-Goals
- Direct SSTP の受け取りと、SSP のゴーストへの送信（`direct-sstp`）。
- SSTP の受け口（`sstp-receive`）・FMO を読んで areka の働きに使うこと。
- `ssp`・`sakura` の Mutex・「FMOの整理／更新」のメニュー項目・FMO の名前を変える設定の項目。

## Boundary Commitments

### This Spec Owns
- FMO と排他の鍵の名前・作成・書き込み・片付け（`session/fmo/`）。
- 1 組の書き方と識別 ID、よその組を残す入れ替え、残った組の判定。
- 通知 `hwnd` の組み立て（`kanade/windows.rs`）と、送る時点（`kanade/schedule/windows.rs`）、伝え終えた知らせ `KanadeNotice::WindowsTold`。
- SHIORI の読み込みごとに増える番号 `load`（窓の番号の表 `ScopeRectWiring` に置く）。
- 起動オプション `--fmo-name` の働きと、本物の areka を起こすテストの既定の名前。
- 台帳・COMPAT・説明書の該当の行。

### Out of Boundary
- 顔ぶれの変化の口 `ghost_lineup::changed` の形と `otherghostname`（`ghost-communicate`）。1 行を足すだけにする。
- 今のサーフェスの表 `ShownSurfaces`（`currentghost-property-others`）。読むだけにする。
- `modulestate` の MAKOTO の語（`makoto-dll-host`）。
- 窓に届く `WM_COPYDATA` の扱い（`direct-sstp`）。今のまま `DefWindowProcW` が 0 を返す。

### Allowed Dependencies
- 向きは `areka-kanade` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`。kanade は FMO を知らず、`areka-session` は起動オプションを知らない。
- `unsafe` は `session/fmo/win32.rs` だけに置く。束縛の型と生のポインタを、このファイルの外へ出さない。
- 新しい外部クレートは足さない。
- **先に着地していること**: `ghost-communicate`（同 spec が待つ `currentghost-property-others` を含む）。

### Revalidation Triggers
- `ghost_lineup::changed` を呼ぶ所か `LineupChange` の種類が変わる。
- `ScopeRectWiring` を作り直す所（`wire`）か、表を差し替える系が変わる。
- kanade の一括の決まり（往復は 1 つの知らせの中で順に終わる・定常の NOTIFY の答えは `Notified`）が変わる。
- `quit_app`・`exit_wait::begin_close`・`end_session_from`・`run()` の後の順が変わる。
- SSP の測りが仮の答えと違う。

## Architecture

パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`session/`＝`crates/areka-session/src/`、`cli/`＝`crates/areka/src/cli/`。「新」は今のコードに無いもの。

### Existing Architecture Analysis

- 席ごとの「スコープ → 窓の番号」の表は `ScopeRectWiring`（`session/ghost_session_scope_rect.rs`）に在る。`FrameFinalize` の系が、窓が増減したときだけ差し替える。実行系を起こし直すと `wire` が部品ごと作り直す。
- kanade は 1 つの知らせを処理し終えるまで受信箱を見ない。定常の NOTIFY の答え `Notified` は、`on_shiori_reply` が何もせずに終える（`kanade/schedule/mod.rs:707`）。NOTIFY へのエラー応答も `Notified` に写る。
- `KanadeNotice` は席の受信端に入り、`Update` の `run_ghost_quit_phase` が捌く。送り端が起床の口を呼ぶので、tick は必ず回る（`kanade/actor_stop.rs` の `send_notice`）。
- `Update` は `FrameFinalize` より先に走る。伝え終えた知らせを捌いた tick の終わりに、FMO へ書く頼みを出せる。
- 終わりは 2 つの道を通る。`quit_app` で `run()` を戻す道と、`end_session_from` が窓の手続きの中で済ませる道である。どちらも `quit_app` を必ず呼ぶ。`quit_app` の後は `FrameFinalize` を当てにできない。どちらも `exit_wait::begin_close` を、ゴーストを降ろす前に 1 回通る。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Table[scope window table] --> Desk[session fmo desk]
    Lineup[ghost lineup changed] --> Desk
    Shown[ShownSurfaces] --> Desk
    Desk -->|Windows message| Kanade[kanade schedule windows]
    Kanade -->|NOTIFY hwnd| Shiori[SHIORI]
    Kanade -->|WindowsTold notice| Desk
    Desk -->|latest rows| Writer[fmo writer thread]
    Writer --> Body[fmo body pure]
    Writer --> Os[FmoOs win32]
    Os --> Shared[Sakura and SakuraUnicode]
```

**主な決め**（番号は `research.md` 6 章）

| 番号 | 決め | 理由 | 採らなかった案 |
|---|---|---|---|
| 1・2 | 今の SHIORI が `hwnd` を受け取り終えた席だけを載せる。伝え終えたことは `KanadeNotice::WindowsTold` で UI が知る | 送り出しただけで載せると、受信箱に在る間に先のイベントの辞書が FMO を読める | kanade から書き手へ直に知らせる案は、書き手が席の名前を持たない |
| 3 | 識別 ID は `areka_fmo_head_{プロセス番号}_{load}`。`load` は SHIORI の読み込みごとに増える | SHIORI だけの読み直しでは窓の番号が変わらない。`load` が変われば FMO の全文が必ず変わり、YAYA の辞書が一覧を作り直す | 窓の番号を使う案は、全文が前と同じになり、自分を相手に選び続ける |
| 4 | 残った組は、`hwnd` の行の窓を持つプロセスの番号が、識別 ID の番号と違えば消す | プロセスの番号が別のアプリに使い回されても間違えない。権限も要らない | `OpenProcess` の案は、使い回しを見分けられない |
| 5 | 消された組の書き戻しは、次に書く時に行う。読み直しの間隔は定数 `RECHECK` で持ち、既定は「しない」 | SSP がよその組を残すなら要らない。待機中にスレッドを起こさない | 初めから数秒おきに読む案は、要ると分かるまで無駄になる |
| 6 | 放棄された鍵は取れたとみなす。全部 0 の FMO は空の一覧とみなす。読めない中身は触らず、次に書く時にもう一度見る | 要件 3.3・3.6 | — |
| 7 | 鍵の待ちは 1 回 100 ミリ秒、取れなければ 1 秒後にもう一度。終わりの待ちは 500 ミリ秒まで | 書き手のスレッドの中の待ちなので、UI は止まらない | — |
| 8 | サーフェスは `FrameFinalize` の系で前の値と比べる | サーフェスが変わる tick は必ず回る（`research.md` 2.2）。`ShownSurfaces` の形を変えずに済む | 表に版の番号を足す案は、上流の設計を変える |
| 9 | 出口の並びは `hwnd` を `otherghostname` より先にする | 辞書が一覧を作る前に自分の番号を知る | — |
| 10 | OS のセッションの終了では、終了の通知の前に、番号を全部 0 にした `hwnd` を 1 度送る | この終わりでは UI スレッドが SHIORI を待つ。その SHIORI が自分の窓へ同期に送ると互いに待ち、全部のゴーストが分け合う 3 秒を 1 体が使い切る。後のゴーストは記憶を書けない。番号が 0 なら、検体の辞書の送信はすぐ失敗で戻る | 3 秒の見張りに任せる案は、関係の無いゴーストの記憶も失う。窓を先に壊す案は、その窓自身の手続きの中で壊すことになる。待つ間に送信を配る案は、今のテストが固定している決まりに反する |
| 11 | 入りきらないときは、起きた順に入るものを載せる | 先に居たゴーストが後のゴーストのために消えない | — |

### Technology Stack

今のワークスペースのクレートだけを使う。足す Win32 の API は `CreateFileMappingW`・`MapViewOfFile`・`UnmapViewOfFile`・`CreateMutexW`・`WaitForSingleObject`・`ReleaseMutex`・`CloseHandle`・`WideCharToMultiByte`・`GetWindowThreadProcessId`。束縛は `crates/tool-bindings/src/areka-session.txt` に足して作り直す。生成器でどれも引けるかは確かめていない。

## 測る値と仮の答え

どれも Windows と SSP が要り、**まだ測っていない**。測ることをタスクの先頭に置き、結果は `research.md` に書く。番号は要件の「確かめていない事」と同じである。

**2・8・9 は止まる条件である。**SSP が areka の組を消す（消し合いになる）・areka が動いていると SSP が起動できない・後から起きた SSP が中身を空に戻す、のどれかなら、ほかのタスクへ進まず開発者に報告する。

| 番号 | 測る値 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | SSP の FMO の全文（キーの順・相方側の無いゴースト・消えている側・交代モードで隠れた側・本体側名の無いゴースト・`path`・`hwndlist` の並び） | 正典の例の並びの後に `fullname`・`modulestate`。無い窓は 0、消えている側は -1。`hwndlist` はキャラクターの窓、バルーンの窓の順 | `session/fmo/body.rs` の `write_row` だけ。本体側名の無いゴーストを載せるなら `session/fmo/mod.rs` の `row_of` と要件 1.6 |
| 2 | SSP がよその組を残して書くか。終わるときに何を残すか | 残す | **止めて報告する。**続ける場合の受け皿は `session/fmo/writer.rs` の `RECHECK` |
| 3 | SSP が `hwnd` を送る時点・窓の無いスコープの値・スコープが増えたとき | 起動の通知の並びの中。0。送り直す | 値は `kanade/windows.rs` の `references`。時点は、起動の台本の前に要ると分かれば開発者に報告する |
| 4 | `--fmo-name` のときの UTF-8 の側と鍵の名前 | `<名前>Unicode`・`<名前>FMO`・`<名前>UnicodeFMO` | `session/fmo/names.rs` の `FmoNames::custom` |
| 5 | SSP がサーフェスの番号を書き直す時点 | 変わるたび | `session/fmo/mod.rs` の比べる所。要件 2.4 |
| 6 | 32bit の補助プロセスの YAYA が、areka の書いた FMO を `READFMO` で読めるか | 読める（名前はログオンの画面の中で共通） | `session/fmo/win32.rs` の開き方。読めなければ報告する |
| 7 | SSP が管理者のとき、ふつうの権限の areka が開けるか | 開けない。記録して続ける | 直す所は無い（要件 4.3）。説明書に書くかを決める |
| 8 | SSP が FMO の有無を二重起動の判定に使うか | 使わない | **止めて報告する** |
| 9 | 後から起きた SSP が、在る中身を空に戻すか | 戻さない | **止めて報告する。**続ける場合の受け皿は 2 と同じ |
| 10 | YAYA の `DIRECTSSTP` の待つ長さと、0 を返す窓への結果 | 答えない窓からもすぐ戻り、値は空（YAYA の文書では、応答が無いと 5 秒で失敗） | すぐ戻らないなら、番号を知らせると辞書が遅くなるので開発者に報告する |

測り方: PowerShell の道具 `tools/fmo-probe.ps1` を作る。.NET の `MemoryMappedFile` と `Mutex` を使うので、束縛もビルドも要らない。動きは 3 つ: 鍵を取って全文を写す／見本の組を足す／終えるまで FMO と鍵の取っ手を持ち続ける。2・8・9 の「よその組」と「areka が先に居る」は、この道具で作る。SSP の版も書く。

## File Structure Plan

### 新しいファイル

```
crates/areka-kanade/src/
├── windows.rs                    # 窓の番号の型と、hwnd の Reference の組み立て
├── windows_tests.rs
└── schedule/
    ├── windows.rs                # 控えと、送る・伝え終えたの判定
    └── windows_tests.rs
crates/areka-session/src/fmo/
├── mod.rs                        # 席から材料を集める系・伝え終えた知らせ・片付けの入口
├── names.rs                      # FMO と鍵の名前・--fmo-name の値の検査
├── body.rs                       # 中身の組み立てと読み直し（純粋）
├── writer.rs                     # 書き手のスレッド・再試行・記録
├── win32.rs                      # OS の口（unsafe はここだけ）
├── desk_tests.rs
├── names_tests.rs
├── body_tests.rs
├── writer_tests.rs
└── win32_tests.rs
tools/fmo-probe.ps1                # 測りの道具（写す・見本の組を足す・取っ手を持ち続ける）
```

### 変えるファイル（本番）

| ファイル | 変えること | 行数 |
|---|---|---|
| `kanade/msg.rs` | `KanadeMsg::Windows(WindowsUpdate)` | 740（上流の後 778）→ +4 |
| `kanade/change.rs` | `KanadeNotice::WindowsTold { serial }` | 198 → +4 |
| `kanade/actor.rs` | `KanadeMsg::Windows` の腕。古い知らせは `step` へ入れずに捨てる（`Lineup` と同じ形） | 988（上流の後 約 910）→ +8 |
| `kanade/schedule/types.rs` | `Input::Windows`・`State::windows` | 481 → +6 |
| `kanade/schedule/mod.rs` | 宣言・`route` の 1 腕・`steady_notify_reply` の腕で `on_notified` を呼ぶ・出口の並びに `windows::settle`・`force_quit` の通知の先頭に `windows::farewell` | 823 → +13 |
| `kanade/schedule/events_allowed.rs` | `hwnd` の行（URL つき） | +2 |
| `kanade/lib.rs` | 宣言と公開 | +3 |
| `session/ghost_session_scope_rect.rs` | `ScopeRectWiring` に `load` を足す。差し替えたときだけ部品の変化の印を立てる。表から `WindowNumbers` を作る | 357 → 385 |
| `session/ghost_session_runtime.rs` | 実行系を降ろす前に `fmo::withdraw` | 218 → 219 |
| `session/ghost_lineup.rs`（上流が作る） | `changed` の先頭で `fmo::mark_dirty`（配らない条件より前） | +1 |
| `session/ghost_switch_notice.rs` | `WindowsTold` の腕 | 289（上流の後 292）→ +1 |
| `session/ghost_session_handle.rs` | 知らせの種類の名前（`notice_kind`）に 1 腕 | 299（上流の後 300）→ +1 |
| `session/ghost_seats.rs` | `reseat_session` で `load` を進める（倒れ先の起動は `wire` を通らない） | 318（上流の後 328）→ +2 |
| `session/exit_wait.rs` | `begin_close` の `ghost_call_progress::discard_for_exit` の直後で `fmo::begin_clear` | 200 → 201 |
| `session/session_end.rs` | `closing.wait` の後で `fmo::finish`。互いに待つ場合の doc コメントを直す | 202 → 206 |
| `session/ghost_session.rs` | 系の登録 | 763 → 764 |
| `session/lib.rs` | 宣言 | +2 |
| `session/bindings.rs`・`crates/tool-bindings/src/areka-session.txt` | API を足して作り直す | 生成物 |
| `cli/parse.rs`・`cli/mod.rs` | `fmo-name` の種類と `StartupOptions::fmo_name` | 709 → 725・75 → 78 |
| `crates/areka/src/main.rs` | 起動の文脈を据えた直後に `fmo::start`。`run()` の後で片付けの待ちを取り出し、`closing.wait` の後で待つ | 726 → 735 |
| `crates/areka/src/thread_roles.rs` | 書き手のスレッドの役割の名前 | +2 |
| `crates/real-run-kit/src/launch.rs` | 子に既定の `--fmo-name` を渡す | 440 → 448 |
| `tools/perf/invoke-perf-run.ps1`・`tools/perf/invoke-followup-checks.ps1`・`tools/package.ps1` | 本物の areka を起こす所で名前を渡す | 各 +2 |

### 変えるファイル（テスト）

- `cli/parse_tests.rs` の 3 か所（136・139〜141・303〜305 行）は `fmo-name` を「対応しない」と期待する。見本を `ssf` に替え、`fmo-name` は新しいテストで確かめる。
- `crates/real-run-kit/src/launch_tests.rs` の引数の並びのテスト。
- `KanadeNotice` と `KanadeMsg` を漏れなく書く `match`（偽の kanade を持つ `areka-session` と `areka` のテスト）に腕を足す。
- 2 体以上の席のテストで、届いた知らせの数を数えるもの。World に FMO の机が無くても `hwnd` は送るので、窓の印を付けるテストでは `KanadeMsg::Windows` が 1 件増える。直す数は数えていない。

### 変えるファイル（文書・実装のときだけ）

`research.md` 9 章のとおり。加えて `doc/compat-architecture.md` §8 に次の 4 つを書く。`ssp`・`sakura` の Mutex を作らない理由／`--fmo-name` に対応すると改めたこと／`hwnd` が起動の台本の後に届くこと／本体側名の無いゴーストを載せないこと。

## System Flows

### 起動から載るまで

```mermaid
sequenceDiagram
    participant U as session desk
    participant K as kanade
    participant S as SHIORI
    participant W as writer
    U->>K: Windows numbers with serial
    Note over K: boot goes on, keep in inbox
    K->>S: boot events
    K->>S: NOTIFY hwnd when steady
    S-->>K: reply
    K->>U: WindowsTold serial
    Note over U: seat is now told
    U->>W: latest rows of all told seats
    W->>W: lock, read, replace own rows, write, unlock
```

`KanadeMsg::Windows` は起動が終わるまで受信箱に残る。起動の間に何度変わっても、`latest` を見て最新の 1 つだけを扱う。

### 席の状態

| 出来事 | `told` | 一覧 |
|---|---|---|
| 窓の表が変わった（`load` は同じ） | 前の値を保つ | 前の番号のまま。`WindowsTold` が届いたら新しい番号に替わる |
| 実行系が起きた（`load` が増えた） | 空にする | 外れる。`WindowsTold` が届いたら、新しい識別 ID で載る |
| SHIORI だけの読み直しを始める | 空にする（`withdraw`） | 外れる |
| 切り替え・終了で窓が無くなった | 空にする | 外れる |
| `WindowsTold` の番号が、最後に送った番号と違う | 変えない | 変わらない（後のものが届く） |

`withdraw` は `told` を空にし、その場で残りの席の組を書き手へ渡す。`rebuild_runtime_in_place` は降ろすことから起こし直すまでを 1 回で行うので、系を待つと、頼みが出るのは新しい SHIORI が起きた後になる。それでも書き込みは別のスレッドで進むので、新しい SHIORI が前の組を読む隙は残る。読まれても、次に載る組は識別 ID が違うので全文が変わり、辞書は一覧を作り直す。**自分を覚え続けないことは、この全文の違いが保証する。**

### 終わり

```mermaid
sequenceDiagram
    participant Q as exit_wait begin_close
    participant W as writer
    participant M as main or session_end
    Q->>W: Clear
    par
        W->>W: remove own rows, close handles
    and
        M->>M: shut ghosts down, settle marks
    end
    M->>W: wait up to 500 ms or budget rest
    W-->>M: done
```

`Clear` の後に届く頼みは捨てる。待つのは印の始末の後なので、OS に終わらされても記憶は済んでいる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1 | 2 つの FMO を持つ | FmoWriter, FmoOs | `start`。組が 0 の間も持つ |
| 1.2, 1.3 | 伝え終えたら載せ、隠れても残す | FmoDesk | 席の状態 |
| 1.4, 1.5 | 終了と切り替え | FmoDesk | `mark_dirty`・席の状態 |
| 1.6 | 顔ぶれをそろえる | FmoDesk | `ghost_lineup::lineup` を使う・`row_of` |
| 1.7 | 終わりで消す | FmoDesk, FmoWriter | 終わり |
| 1.8 | `readonly`・`--help`・`--offline-dump` | FmoStart | `main` の置き場所 |
| 2.1, 2.2 | 行と 11 のキー | FmoBody | `write_row` |
| 2.3 | 識別 ID | FmoBody | `RowId` |
| 2.4 | 変わったら書き直す | FmoDesk, FmoWriter | 比べる系・最新だけを取る |
| 2.5, 2.6 | 値の掃除と文字コード | FmoBody, FmoOs | `clean`・`encode_ansi` |
| 3.1, 3.3 | 鍵を取る・後でもう一度 | FmoWriter | `try_write` |
| 3.2, 3.5, 3.6 | よその組・残った組・読めない中身 | FmoBody | `replace_own` |
| 3.4 | 止めない | FmoWriter | 別のスレッド |
| 3.7 | 書き戻す | FmoWriter | `RECHECK` |
| 4.1, 4.2 | 入りきらないとき | FmoBody | `replace_own` の `skipped` |
| 4.3, 4.4 | 使えないとき | FmoWriter | FMO ごとの状態 |
| 5.1, 5.2 | `hwnd` を送る時 | FmoDesk, WindowsNotice | 部品の変化の印 |
| 5.3 | Reference の書き方 | WindowNumbers | `references` |
| 5.4 | 伝え終えてから載せる | WindowsNotice, FmoDesk | `WindowsTold` |
| 5.5 | 最新だけを覚える | WindowsNotice | `is_stale`・`settle` |
| 5.6 | 応答を使わない | WindowsNotice | NOTIFY |
| 5.7 | 隠れている・2.x | WindowsNotice | 今の線の層のまま |
| 5.8 | 並びを変えない | WindowsNotice | 起動の相を足さない |
| 5.9 | OS の終了で 0 を送る | WindowsNotice | `farewell` |
| 6.1, 6.2, 6.3 | `--fmo-name` | FmoNames | `custom` |
| 6.4 | 記録から外す | FmoNames | `cli/parse.rs` |
| 7.1, 7.2, 7.3, 7.4 | 記録 | FmoWriter | 記録の表 |
| 8.1, 8.2 | 決定論のテスト | （テスト） | Testing Strategy |
| 8.3 | 測り | （測り） | 測る値と仮の答え |
| 8.4, 8.5 | 実機 | （実機） | 実機の確かめ |
| 8.6 | 利用者の FMO に書かない | FmoStart, real-run-kit | 既定の名前 |
| 8.7 | 文書 | （文書） | 変えるファイル（文書） |

## Components and Interfaces

| Component | 置き場 | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| WindowNumbers | `kanade/windows.rs` | 番号の組と Reference | 5.3 | なし | Service |
| WindowsNotice | `kanade/schedule/windows.rs` | `hwnd` を送り、伝え終えたと知らせる | 5.1〜5.9 | LineupNotice の出口の並び (P0) | State, Event |
| FmoNames | `session/fmo/names.rs`・`cli/` | 名前と、値の検査 | 6.1〜6.4 | なし | Service |
| FmoBody | `session/fmo/body.rs` | 中身の組み立てと入れ替え | 2.1〜2.6, 3.2, 3.5, 3.6, 4.1, 4.2 | なし | Service |
| FmoOs | `session/fmo/win32.rs` | 共有メモリ・鍵・文字の変換 | 1.1, 2.6, 3.1 | Win32 (P0) | Service |
| FmoWriter | `session/fmo/writer.rs` | 書き手のスレッド | 1.7, 3.1, 3.3, 3.4, 3.7, 4.3, 4.4, 7.1〜7.4 | FmoBody, FmoOs (P0) | State |
| FmoDesk | `session/fmo/mod.rs` | 席から材料を集める | 1.2〜1.7, 2.4, 5.1, 5.2 | GhostLineup, ShownSurfaces, ScopeRectWiring (P0) | State |
| FmoStart | `crates/areka/src/main.rs`・`real-run-kit` | 書き手を起こす・待つ | 1.1, 1.7, 1.8, 8.6 | FmoDesk (P0) | — |

### 進行の層

#### WindowNumbers

```rust
/// 1 体分の窓の番号（添字＝スコープ・窓の無い所は 0）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowNumbers {
    pub characters: Vec<u32>,
    pub balloons: Vec<u32>,
}

/// `hwnd` の Reference0・1（10 進・バイト値 1 区切り）。
pub fn references(numbers: &WindowNumbers) -> Vec<String>;

/// UI から kanade へ渡す、今の窓の番号。
#[derive(Debug, Clone)]
pub struct WindowsUpdate {
    pub numbers: WindowNumbers,
    pub serial: u64,
    latest: Arc<AtomicU64>,
}
impl WindowsUpdate {
    pub fn next(latest: &Arc<AtomicU64>, numbers: WindowNumbers) -> Self;
    pub fn is_stale(&self) -> bool;
}
```

- 2 つの並びの長さは、在るスコープの最大の番号 + 1 にそろえる。
- HWND の意味のある桁は 32 ビットなので、`u32` で持ち、符号なしの 10 進で書く。
- `latest` の使い方は、上流の `LineupUpdate` と同じにする。同じ仕組みを 2 つ書かないよう、番号の部分は上流の型から取り出して分け合う。

#### WindowsNotice

```rust
/// `State::windows`。
#[derive(Default)]
pub(crate) struct WindowsState {
    waiting: Option<(WindowNumbers, u64)>,
    /// 答えを待っている `hwnd` の番号。
    in_flight: Option<u64>,
    /// 伝え終えた組の長さ（`farewell` が同じ長さの 0 を作る）。
    told: Option<(usize, usize)>,
}
pub(super) fn on_windows(state: State, numbers: WindowNumbers, serial: u64) -> (State, Vec<Action>);
pub(super) fn settle(state: &mut State, actions: &mut Vec<Action>);
/// 定常の NOTIFY の答えが来たとき。`hwnd` の答えなら知らせを 1 つ返す。
pub(super) fn on_notified(state: &mut State, origin: &str) -> Option<Action>;
/// OS のセッションの終了の通知の前に送る、番号が全部 0 の `hwnd`。
pub(super) fn farewell(state: &State) -> Option<Action>;
```

- **`settle`**: 相が `Steady` で、`waiting` が在り、一括に往復が無いときだけ、末尾に NOTIFY `hwnd` を 1 つ足し、`in_flight` へ移す。往復かどうかは、上流と同じ `is_round_trip` で見る。
- **出口の並び**: `post_settle::settle` → （`dressup::settle`）→ `windows::settle` → `lineup::settle` → `note_last_round_trip`。`hwnd` を足した一括には往復が在るので、`lineup` は次の一括まで待つ。
- **`on_notified`**: 往復は同時に 1 つで、`hwnd` は一括の最後に在る。このため、`in_flight` が在る間に最初に届く `Notified` は `hwnd` の答えである。念のため `origin` が `hwnd` であることも見る。`Action::Notice(WindowsTold)` を返し、同じ `step` の出口で `lineup::settle` が続けて動く。
- **不変条件**: 1 つの知らせの処理が終わって相が `Steady` なら、`waiting` も `in_flight` も空である。依頼の返事に `hwnd` が混ざらない理由は、上流の `LineupState` と同じである。
- **`farewell`**: `force_quit` の理由が `SystemAll` で、`hwnd` を 1 度でも伝え終えていれば、番号を全部 0 にした NOTIFY `hwnd` を返す。`force_quit` がこれを通知の列の先頭に置くので、`OnCloseAll`・`OnClose` より先に届く。本番で `SystemAll` を渡すのは `session/session_end.rs` だけなので、ふつうの終わりの並びは変わらない。
- 往復の失敗は今の道で `Unloading{Fault}` へ進む。知らせは出ないので、そのゴーストは載らない。
- 2.x の相手では、線の層が `GET Sentence` に組み替え、答えは同じ `Notified` になる。

### FMO の層

#### FmoNames

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FmoNames { pub ansi: String, pub utf8: String }
impl Default for FmoNames { /* Sakura・SakuraUnicode */ }
impl FmoNames {
    /// `--fmo-name` の値。空・`\` を含む・240 字を超える値は理由を返す。
    pub fn custom(value: &str) -> Result<Self, FmoNameError>;
}
/// 排他の鍵の名前（FMO の名前に `FMO` を付ける）。
pub(crate) fn mutex_name(fmo: &str) -> String;
```

- 長さは UTF-16 の単位で数える。OS の上限 260 から、後ろに付く `UnicodeFMO` と余りを引いた。
- `cli/parse.rs` は値をそのまま `StartupOptions::fmo_name` に入れる。`main` が `custom` を呼び、断られたら `fmo_name_rejected` を警告で残して既定の名前で始める。
- 形は正しいが OS が断った名前では、既定の名前へ戻さない。

#### FmoBody

```rust
/// 1 組の値（文字はどれも生のまま。掃除は書くときに行う）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FmoRow {
    pub load: u32,
    pub numbers: WindowNumbers,
    pub sakura_name: String,
    pub kero_name: String,
    pub full_name: String,
    pub surfaces: SurfacePair,
    pub ghost_path: String,
    pub modules: Vec<&'static str>,
}

/// 入れ替えの結果。
pub(crate) enum Replaced {
    /// 書く中身（終端の 0 を含み、65,532 バイト以下）。今と同じなら `None`。
    Body { bytes: Option<Vec<u8>>, skipped: Vec<u32>, removed_dead: usize },
    /// 読めない（大きさの欄が違う・終端が無い）。
    Unreadable(UnreadableWhy),
}

/// 今の中身（先頭 4 バイトを含む 64KB）から、自分の組だけを入れ替えた中身を作る。
pub(crate) fn replace_own(
    current: &[u8],
    pid: u32,
    base_path: &str,
    rows: &[FmoRow],
    encode: &dyn Fn(&str) -> Vec<u8>,
    window_owner: &dyn Fn(u32) -> Option<u32>,
) -> Replaced;
```

- **読み方**: 先頭 4 バイトが 0 で本体も 0 から始まるなら、空の一覧とみなす。4 バイトが `0x00010000` でないか、65,532 バイトの中に 0 が無ければ `Unreadable`。本体は最初の 0 までを CR+LF で行に分け、文字に直さずバイトのまま扱う。
- **残す行**: `areka_fmo_head_` で始まらない行は、`.` の無い行も含めて、そのまま同じ順に残す。最後の行に CR+LF が無いときだけ、自分の組との間に CR+LF を足す。
- **消す行**: プロセスの番号が自分と同じ組は全部消し、今の組を後ろに書く。別の番号の組は、`hwnd` の行の窓の持ち主がその番号と違うか、窓が無ければ消す。識別 ID が areka の形として読めない組は、よその組として残す。
- **識別 ID**: `areka_fmo_head_{pid:08x}_{load:08x}`（32 バイト）。`.` も、検体の辞書がゴーストでないとみなす語も入らない。
- **キーの順**: `path`・`hwnd`・`name`・`keroname`・`sakura.surface`・`kero.surface`・`kerohwnd`・`hwndlist`・`ghostpath`・`fullname`・`modulestate`。
- **値**: CR・LF・NUL・バイト値 1 を取り除いてから文字コードに直す。`hwndlist` は 0 を除き、キャラクターの窓、バルーンの窓の順に並べる。パスは区切りを `\` にそろえ、末尾に `\` を付ける。`modulestate` は語の並びを `,` でつなぐ。
- **大きさ**: よその行を置いた残りに、起きた順で 1 組ずつ入れる。入らない組は `skipped` に入れ、次の組を試す。

#### FmoOs

```rust
/// 書き手が使う OS の口（テストは偽物を渡す）。
pub(crate) trait FmoOs: Send {
    type Region;
    /// 鍵と FMO を作るか開く。鍵を先に取り、新しい FMO には大きさの欄を書く。
    fn open(&mut self, name: &str, wait: Duration) -> Result<Opened<Self::Region>, OpenError>;
    /// 鍵を取って `f` を呼び、放す。取れなければ `Busy`。
    fn with_lock<R>(&mut self, region: &mut Self::Region, wait: Duration,
        f: impl FnOnce(&mut [u8]) -> R) -> Result<Locked<R>, LockError>;
    fn encode_ansi(&self, text: &str) -> Vec<u8>;
    fn window_owner(&self, window: u32) -> Option<u32>;
}
```

- FMO は 65,536 バイト・読み書き可で作る。大きさの違う FMO が在って写せないときは「使えない」になる。
- 名前に `Local\` は付けない。補助プロセスも外のアプリも同じログオンの画面に居るので、同じ物に届く。
- `Opened` は、新しく作ったか在ったものを開いたかを持つ。`Locked` は、放棄された鍵だったかを持つ。
- 鍵は持ち主のスレッドだけが放せる。`Region` は書き手のスレッドで作り、外へ出さない。
- `encode_ansi` は `WideCharToMultiByte(CP_ACP)` に代わりの文字を指定せずに渡す。OS の既定が UTF-8 の PC でも失敗しない。
- `Drop` で写しを外し、FMO と鍵の取っ手を閉じる。

#### FmoWriter

```rust
pub(crate) enum FmoOrder {
    Rows(Arc<[FmoRow]>),
    Clear { deadline: Instant, done: Sender<bool> },
}
/// 組が消されていないかを読み直す間隔（`None` は読み直さない）。測りの 2・9 で決める。
const RECHECK: Option<Duration> = None;
const LOCK_WAIT: Duration = Duration::from_millis(100);
const RETRY: Duration = Duration::from_secs(1);
```

- 名前つきのスレッド `fmo-writer` を `areka_actor::spawn_actor` で 1 本起こす。溜まった `Rows` は最後の 1 つだけを使う。`Clear` は必ず扱い、扱ったら終わる。
- FMO ごとに「まだ書けていない」の印を持つ。鍵を取れなければ `RETRY` 後に、印の在る方だけをもう一度書く。両方とも済めば、次の頼みまで眠る。
- 鍵のほかの理由で開けなかった FMO は、次の `Rows` が来たときにもう一度開いてみる。
- 書くときは手元で組んだ中身を鍵の中で 1 度に写し、前の中身の残りを 0 で埋める。今と同じなら書かない。
- `Clear` は、`deadline` までに自分の組を消してから取っ手を閉じる。過ぎたら `fmo_not_cleared` を残して閉じる。
- 開くときに鍵を取れなかった FMO も、`RETRY` 後にもう一度開く。
- 空の一覧とみなした FMO には、組が 0 でも大きさの欄を書く。

**記録**

| 出来事 | レベル | 載せる値 | 要件 |
|---|---|---|---|
| `fmo_opened` | info | 名前・新しく作ったか | 7.1 |
| `fmo_unavailable` | warn | 名前・理由・ゴーストがこの一覧に載らないこと | 7.1, 4.3 |
| `fmo_rows_written` | info | 名前・載せたゴーストの名前と識別 ID。顔ぶれか窓の番号が変わったときだけ | 7.2 |
| `fmo_surfaces_written` | trace | 名前 | 7.2 |
| `fmo_row_skipped` | warn | 名前・ゴースト・要る大きさと残り | 7.3, 4.1 |
| `fmo_lock_busy`・`fmo_unreadable` | warn | 名前・理由 | 7.3 |
| `fmo_dead_rows_removed` | info | 名前・組の数 | 7.4 |
| `fmo_not_cleared` | warn | 名前 | 1.7 |
| `fmo_name_rejected` | warn | 値・理由 | 6.3 |

同じ FMO で同じ理由が続く間は、最初の 1 件だけを残す。直った後に同じ理由が起きれば、また 1 件残す。

#### FmoDesk

```rust
/// 書き手を起こし、机を World に据える（`main` だけが呼ぶ）。
pub fn start(world: &mut World, names: FmoNames);
/// 顔ぶれか名前が変わった。
pub(crate) fn mark_dirty(world: &mut World);
/// SHIORI を読み直す前に、席の組を外し、残りの組をその場で書き手へ渡す。
pub(crate) fn withdraw(world: &mut World, seat: GhostSeatId);
/// kanade が `hwnd` を伝え終えた。
pub(crate) fn on_told(world: &mut World, seat: GhostSeatId, serial: u64);
/// 自分の組を消す頼みを出す（2 度目からは何もしない）。
pub(crate) fn begin_clear(world: &mut World);
/// 片付けの待ちを取り出す（消す頼みがまだなら、ここで出す）。
pub fn take_closer(world: &mut World) -> Option<FmoCloser>;
/// OS のセッションの終了で、予算の残りの中で待つ。
pub(crate) fn finish(world: &mut World, budget: WaitBudget);
```

**State Management**

- 机 `FmoDesk`（Resource）は、書き手への送り口・「直す所が在る」の印・前のサーフェスの値・「閉じた」の印を持つ。`begin_clear` の後は「閉じた」になり、何も送らない。`main` が `start` を呼ばない World（単体テスト）には無く、どの関数も FMO には何もしない。**`cargo test` が利用者の FMO に書かないのは、この形による。**`begin_close` は門が 1 つも無い World では何もしないので、終わりのテストは門を 1 つ登記する。
- 席の entity の部品 `SeatWindowsTold` は、通し番号の元・最後に送った値（通し番号・`load`・`WindowNumbers`）・伝え終えた値（`load` と `WindowNumbers`）を持つ。`hwnd` の通知は机が無くても働く。
- `ScopeRectWiring` の `load` は、`wire` がプロセスで 1 つの数から取る。

**系**（`FrameFinalize`・`sync_scope_window_table` の後）。`GhostSeats` と `ghost_lineup::lineup(&World)` を読むので排他の系にし、確保をくり返さないよう `QueryState` を引数で持つ。

1. `ScopeRectWiring` に変化の印が在る席について、表から番号を作る。`load` が増えていれば `told` を空にする。番号が全部 0 なら `told` を空にして送らない。前と違うか `load` が増えていれば、`KanadeMsg::Windows` を送る。
2. 伝え終えた席のサーフェスを、前の値と比べる。違えば印を立てる。変化が無い間は、確保をしない。
3. 印が在れば、`ghost_lineup::lineup` の起きた順に `FmoRow` を集めて書き手へ渡す。

- 表の差し替えは鍵の中で起きるので、今は変化の印が立たない。`sync_scope_window_table` を `Mut` で受け、差し替えたときだけ `set_changed` を呼ぶ。`wire` の入れ直しでは、入れ直しだけで印が立つ。
- `row_of` は、伝え終えていない席・本体側の窓の番号が 0 の席・本体側名の無い席で `None` を返す。名前は `SeatGhost::names`、フォルダは `SeatGhost::ghost_dir` から取る。
- `modules` は、実行系が SHIORI を読み込んでいれば `shiori:running` を入れる。`--option dontloadmodule` では入れない。
- `mark_dirty` は、上流の `changed` が「配らない」と決める前に呼ぶ。「すべて終了」と切り替えの途中でも、組を外すためである。
- kanade への送りが失敗したら（止まった直後）、記録だけを残す。

#### FmoStart

- `main` は、起動の文脈を据えた直後、最初のゴーストを起こす前に `fmo::start` を呼ぶ。`--help` と `--offline-dump` はそれより前に戻るので、FMO を作らない。`--option readonly` は見ない。
- `run()` の後、`reactor_desk` と同じ所で `take_closer` を取り出す。`closing.wait` の後、告知の画面より前に、500 ミリ秒まで待つ。画面を出している間に組が残らない。
- OS のセッションの終了では `finish` が待ちを使い終えるので、後の `take_closer` は `None` になる。
- `real-run-kit` は、呼び手が `--fmo-name` を渡していなければ `areka-real-run-{プロセス番号}-{通し番号}` を渡す。`tools/perf` と `tools/package.ps1` も、それぞれ `areka-perf-`・`areka-package-` とプロセス番号の名前を渡す。

## 残る弱さ

- **起動の台本の中では使えない**: `hwnd` は `OnBoot` の後に届く。`OnBoot` の中で FMO を読む辞書には、自分は見えず、番号は 0 のままである。
- **消されても、すぐには気づかない**: `RECHECK` が「しない」の間、よそに消された組は、顔ぶれかサーフェスが次に変わるまで戻らない。
- **数ミリ秒の抜け**: 窓の番号が変わってから伝え終えるまで、一覧には前の番号が載る。外のアプリがその間に送ると、無い窓への送信になる。
- **スレッドを起こせない**: `spawn_actor` は、OS がスレッドを作れないと panic する。ほかのアクターと同じ扱いのままにする。
- **区切りの字を持つ名前**: 名前に `,` か `|` が在ると、YAYA の辞書はその相手だけ読み違える。SSP でも同じである。
- **OS のセッションの終了での待ち合い**: 終了が始まった時に送信の途中だった SHIORI と、番号を自分で控えて 0 の通知を見ない SHIORI では、互いに待つ。3 秒の見張りが補助プロセスを終わらせ、そのゴーストと、まだ降ろしていないゴーストは記憶を書けないことがある。
- **待機中の CPU**: 外のアプリが窓へ `WM_COPYDATA` を送り続けると、届くたびに tick が 1 回回る。
- **SSP のゴーストを相手に選ぶ**: クローディアは FMO の全員から相手を選ぶ。SSP のゴーストに当たると、台詞は出るが届かない。

## Error Handling

- **FMO の失敗**: どれも書き手のスレッドの中で記録して続ける。起動・ゴースト・画面には出さない。
- **よそが書いた中身**: 長さと終端を確かめてからバイトで扱う。行の中身は信じない。`hwnd` の値が数として読めない areka の組は、窓が無いものとして消す。
- **書き手のスレッドが落ちた**: 送り口への送信が失敗するので、`fmo_unavailable` を 1 件残し、以後は送らない。鍵は放棄され、よそが次に取れる。
- **`hwnd` の通信の失敗**: ほかの NOTIFY と同じ。

## Security Considerations

- FMO には、ゴーストの置き場所のフルパスが載る。読めるのは、同じログオンの画面のアプリである（要件の案 6）。
- 権限は OS の既定のままにする。広げると、別の利用者のプログラムから書ける。
- よそのアプリは FMO に何でも書けるので、areka は自分の組の判定と残った組の判定にしか中身を使わない。

## ほかの spec との順

`ghost-communicate` は先に着地していることを着手の条件にする。ほかは、後に着地する側が次のことをする。

| spec | 分け合う所 | 後に着地する側がすること |
|---|---|---|
| `ghost-communicate` | `ghost_lineup::changed`・`LineupState`・`LineupUpdate` | **必ず先。**本 spec は `changed` の先頭に 1 行足し、出口の並びで `hwnd` を前に置く |
| `currentghost-property-others`・`shell-descript-default-surface` | `ShownSurfaces` | 読むだけ。中の作りが変わっても直さない |
| `surface-restore-event`・`dressup-change-events` | 出口の並び・`is_round_trip`・`KanadeMsg`・`actor.rs` の行数 | `dressup::settle` の後に `windows::settle` を置く。漏れなく書く `match` に互いの腕を足す |
| `makoto-dll-host` | `modules`・`session_end.rs` | `makoto-ghost:running`・`makoto-shell:running` を足す。同 spec が先に着地していれば、本 spec で書く |
| `property-catalog-lists` | `ghost_session_runtime.rs`・`seat_closing.rs` | 行を並べるだけ |
| `shell-companion-balloon`・`balloon-delete` | `ghost_reset` からの読み直し | 直す所は無い。切り替えと同じ道を通るので、`load` が増える |
| `double-boot-guard` | `areka-session.txt`・`cli/`・`main.rs`・`session_end.rs` | 束縛は合わせて作り直す。`fmo::start` は見張りを取った後に置く。見張りを画面の前に手放す所では、FMO の待ちも済ませる |
| `ghost-uuid` | `cli/parse.rs` | 別の行 |
| `shiori-capability-notify`・`os-state-events` | 起動の並び | 直す所は無い（起動の相を足さない） |
| `dressup-state-save`・`zorder-front-back` | `ghost_session.rs` の別の行 | 直す所は無い |
| `direct-sstp` | 窓の受け口・`FmoBody` | よその組を引く関数を `body.rs` に足す |
| `property-ipc-transport` | `hwnd` を知った SHIORI からの同期の読み | 同 spec の調べに、`hwnd` が届くようになったことを材料として使う |

## Testing Strategy

テストの名前とコードのコメントには、spec の名前も要件の番号も書かない。

### Unit Tests
1. **中身**（`fmo/body_tests.rs`）: 見本の 1 組のバイト列の全文。無い相方・消えた側・`hwndlist`・末尾の `\`。よその組の前後と間に自分の組が在っても、よその行が 1 バイトも変わらない。最後に CR+LF が無い一覧。全部 0・大きさの欄の違い・終端なし（2.1〜2.5、3.2、3.6）。
2. **残った組**（同）: 窓の持ち主が同じ番号・違う番号・窓が無い・`hwnd` の行が無い・自分と同じ番号の古い組・識別 ID が areka の形でない組（3.5）。
3. **大きさ**（同）: ちょうど 65,531 バイトは入り、1 バイト超えると組が丸ごと消える。2 番目が入らず 3 番目が入る。文字コードの違いで片方だけ入らない（4.1、4.2）。
4. **YAYA の読み方**（同）: 検体の辞書の手順（CR+LF で分ける・最初の `.` で切る・自分の番号を除く・語で捨てる）をテストの中に写し、書いた中身から相手の名前だけが取れる。読み直しの後の全文が前と違う（2.3、5.4）。
5. **`hwnd` の控え**（`schedule/windows_tests.rs`）: 起動の途中に届いた番号は定常で 1 度だけ出る。`otherghostname` より先に出て、両方が 1 つの処理で終わる。答えの後に `WindowsTold` が 1 度だけ出る。ほかの NOTIFY の答えでは出ない。依頼の返事に混ざらない。切り替えと終了の相では出ない。応答の台本を再生しない。`SystemAll` の強制終了では、0 の `hwnd` → `OnCloseAll` → `OnClose` の順になり、ほかの理由では 0 の `hwnd` が出ない。0 を送った後に続く並びは、送らないときと同じである（5.1〜5.6、5.8、5.9）。
6. **Reference**（`windows_tests.rs`）: 飛んだスコープの 0・2 つの並びの長さ・2.x の要求のバイト列（5.3、5.7）。
7. **名前**（`fmo/names_tests.rs`・`cli/parse_tests.rs`）: 既定・指定・空・`\`・長さの境目。短い形 `/f`（6.1〜6.4）。

### Integration Tests
1. **書き手**（`fmo/writer_tests.rs`・偽の OS）: 鍵が取れない間は書かず、取れたら最新だけを書く。片方だけ使えない。放棄された鍵。開けなかった FMO を次の頼みで開き直す。同じ理由の記録が 1 件。サーフェスだけの変化では `info` が出ない。鍵が取れずに開けなかった FMO が、頼みを待たずに開き直される。全部 0 の FMO に大きさの欄が付く。`Clear` が期限の中で済む・済まない（1.7、3.1、3.3、4.3、4.4、7.1〜7.4）。
2. **席**（`fmo/desk_tests.rs`・偽の SHIORI）: 伝え終える前は載らない。2 体の片方が終わる・切り替わる・「すべて終了」。交代モードで隠れても残る。本体側名の無いゴースト。サーフェスの変化。SHIORI だけの読み直しで、新しい実行系が起きる前にその席の無い頼みが出て、答えの前に組が載らず、識別 ID が変わる。本体側の窓だけがまだ無い席は載らない（1.2〜1.6、2.4、5.4）。
3. **本物の OS**（`fmo/win32_tests.rs`・テストごとに別の名前）: 2 つの書き手が同じ FMO に交互に書いて、互いの組が残る。片方が鍵を持ったまま終わっても続けられる。最後の取っ手が閉じると FMO が消える。OS の既定の文字コードで表せない字が代わりの字になる（1.1、2.6、3.1、3.2）。
4. **待機中に確保しない**: `alloc_idle_tests.rs` は `FrameFinalize` を回さないので、新しい系を直に回して数える区間を足す（2.4）。
5. **起動オプション**: `--option readonly` でも書き手が起き、`--help` と `--offline-dump` では起きない（1.8）。

### 実機の確かめ（Windows・実装の後）
1. クローディアとポストを出し、クローディアのメニューの「他のゴーストと話す」から会話が往復する。何度か選んでも自分を相手に選ばない。クローディアの SHIORI だけを読み直した後も同じ（8.4）。
2. SSP と areka を、起こす順 2 通り × 終える順 2 通りで動かし、どの時点でも残った側の組が在る（8.5）。
3. areka を強制終了し、次に起こした areka が残った組を消す。SSP を動かしたまま行う（3.5）。
4. 実機の自動テストを走らせている間、`Sakura` の中身が変わらない（8.6）。
5. クローディアとポストを出したまま Windows からログオフし、2 体とも記憶が書かれ、次の起動が「前回落ちた」扱いにならない。記録で、0 の `hwnd` が `OnCloseAll`・`OnClose` より前に在り、ほかの並びが今と同じである（5.8、5.9）。

## タスクの順

1. `tools/fmo-probe.ps1` を作り、SSP で 1〜10 を測る。2・8・9 が外れたら開発者に報告する。
2. **塊 A（中身と書き手）**: 名前 → 中身の組み立てと入れ替え → 残った組と大きさ → OS の口と束縛 → 書き手のスレッド。
3. **塊 B（`hwnd`）**: 番号の型と許可の行 → kanade の控えと知らせ。
4. **塊 C（つなぐ）**: 窓の表の `load` と変化の印 → 席の系 → 読み直し・切り替え・終わりの片付け → `--fmo-name` と `main` → 実機の試験と計測の既定の名前。
5. 文書を直し、実機で確かめる。

塊 A と塊 B は、触るファイルが重ならない。`WindowNumbers` は両方が使うので先に作る。見積もりは 20 タスクで、測りの結果で定期の読み直しを入れると 1 増える。

## 決めたこと（2026-12-23 の設計の話し合い）

開発者の指示に基づき、親セッションが 7 件を推奨どおりに承認した。

1. **`modulestate` の MAKOTO の語**: 本 spec と `makoto-dll-host` の、後に着地する側が足す。
2. **OS のセッションの終了**: 終了の通知の前に、番号を全部 0 にした `hwnd` を 1 度送る。後の並びと、ほかのゴーストの記憶の書きが変わらないことを、テストと実機で確かめる。
3. **消された組**: 次に書く時に戻す。数秒おきの読み直しは切っておき、測りの結果で入れる。
4. **`hwnd` の時点**: `OnBoot` の後。起動の相は足さない。
5. **番号だけが変わったとき**: 伝え終えるまで前の番号の組を残す。
6. **`--fmo-name` を OS が断ったとき**: もとの名前へ戻さず、理由と、一覧に載らないことを記録して続ける。
7. **FMO の権限**: OS の既定のまま。開けないときの記録は 6 と同じ。
