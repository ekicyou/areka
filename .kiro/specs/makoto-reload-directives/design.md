# Design Document: makoto-reload-directives

> 2026-12-30 に Linux の環境で、コードと上流の設計を読んで書いた。ビルド・テスト・実機の確認は 1 つもしていない。Windows でしか分からない値は「Windows で測る値」に仮の答えを置いた。
> 層をまたぐ所の置き場と行数は今のコードのもの、ほかの行番号は `720551e` の時点のもの。上流（`makoto-dll-host`）の部品はコードにまだ無く、同 spec の `design.md` の形を前提にする。比べた案と経緯は `research.md` にある。

## Overview

**Purpose**: ゴーストを起こした後に、台本の 3 つの命令と MCP の `reload` で MAKOTO の DLL を付け外しできるようにする。シェルが替わったら、シェル側の DLL を新しいシェルのものに替える。

**Users**: 口調の変換を台本で切り替えるゴーストの作者、シェルごとに MAKOTO を置くシェルの作者、辞書を書き換えて確かめる作者と AI エージェント。

**Impact**: 上流が作る鎖の入れ物 `MakotoHost` の持ち主に、状態と命令の列を持つ部品 `MakotoControl` を足す。命令は今の読み直しの入口 `request_reload` を通るが、印 `ReloadInFlight` は置かない。

### Goals
- 鎖の最後の中身を、いつも「付いているか」と「今のシェル」だけで決まるようにする。命令とシェルの切り替えがどの順で済んでも変わらない。
- 待ちのためのスレッドと鍵を増やさない。UI のスレッドは待たない。
- ほかの操作との重なりを 1 つの表で決め、表の全部の欄をテストで固定する。

### Non-Goals
- DLL の決め方・通信・待つ上限の変更（上流）。
- 片側だけの付け外し、MCP からの `load`・`unload`、パラレルの流れの中の命令。
- `\![load,shiori]`・`\![unload,shiori]`・`\![reload,aigraph]`。
- 更新の後にゴーストやシェルが読み直されない場合の付け直し。

## Boundary Commitments

### This Spec Owns
- 「付いている・外してある」の状態、命令の列、降ろし終えてから載せる順（`MakotoControl`）。
- 3 つの命令と MCP の `target: "makoto"` の受け付けと断り、ほかの操作との重なりの表。
- シェルの切り替えと読み直しの後の付け直し。
- 操作の始めと終わり、ゴースト名つきの失敗の記録。
- 上流が作ったコードのうち「上流のコードの広げ直し」の表に挙げた所。

### Out of Boundary
- `MakotoHost::translate` の鎖の順、`MakotoLink` の往復、`HelperPeer`、`launch_helper`、試験用の DLL の働き。
- 上流の片付けの順と値（`begin_teardown`・`wait_unloaded`・`MAKOTO_TEARDOWN_GRACE`）。
- `crates/areka-runtime/src/frame/switch.rs` の差し替えの手順と `shell_balloon_switch.rs`。`switch.rs` に足すのは、`set_shell_dir` の末尾の付け直しの呼び出しだけとする。
- `request_reload` のほかの対象の判定・記録・送るイベント。
- 上流の spec の文書。

### Allowed Dependencies
- 向きは `areka-parsers`・`areka-shiori-client` → `areka-ghost` → `areka-interface` → `areka-runtime` → `areka-session` → `areka`。今の向きのままで、新しい依存は無い。
- `areka-ghost` は `areka-session` の `TARGET_ERROR` と wintf を知らない。画面更新を起こすのは、命令では `areka-session` の `makoto_ops`、シェルの付け直しでは `areka-runtime` の `makoto_reattach` が行う。ゴースト名つきの失敗を書くのは `areka-session` が行う。
- `areka-ghost` の Cargo の機能 `test-support` を足す。`areka-session` の `test-support` が引く。`Cargo.lock` は動かない見込み。

### Revalidation Triggers
- 上流の `MakotoHost::swap`・`RetiredLinks`・`plan_side`・`MakotoWiring`・DLL の状態の図の形が、上流の設計と違って実装された。
- `finish_shell` が `set_shell_dir` を呼ぶ位置が、`OnShellChanged` を送る後へ動く。
- `ReloadInFlight`・`SwitchInFlight`・`SkinSwitchInFlight` の置く時と消す時が変わる。
- `MAKOTO_UNLOAD_LIMIT` が変わる。

## Architecture

### 今のコードから決まること

- 台本の命令・MCP の要求・シェルの差し替えの後始末は、どれも UI のスレッドで `World` を借りて走る。
- シェルの差し替えと読み直しは、成功したときだけ `finish_shell` に着く。そこで同じファイルの `set_shell_dir` を呼び（`frame/switch.rs:803`）、その後で `OnShellChanged` を送る（`:816-823`）。バルーンはここを通らない。
- `set_shell_dir` の中では、読み直しの印がまだ残っている。`areka_interface::reload_in_flight::skin_is_reload` で、切り替えか読み直しかを見分けられる。
- 付け直しに要る物は、どれも `areka-runtime` より下に在る。`MakotoControl` は `GhostRuntime`（`areka-ghost`）の欄、席のゴースト `SeatGhost` と読み直しの印は `areka-interface`、`TickWaker` は wintf である。だから `areka-runtime` は、上の層へ伝えずに `MakotoControl` を直接呼べる。
- 上の層への知らせ（`LayerNotice`）では間に合わない。知らせを汲むのは `OnShellChanged` を送った後なので、その返事に前のシェルの DLL が使われうる（要件 4.2）。
- UI には、待ちの返事を毎回覗く形が既にある（`reload.rs:193` の `poll_destroy`）。`TickWaker::wake_after` で、次に覗く時刻を預けられる（`ghost_swap/director.rs:84`）。
- `request_reload` は受理のときに `drop_own_held` を呼び、交代モードで再生を待つ台本を捨てる（`reload.rs:315`）。MAKOTO の命令では呼ばない。

### 採る形

`research.md` の案 C を採る。状態と順は `areka-ghost` の `MakotoControl` が持ち、受け付けの判定は `request_reload` で行う。

```mermaid
graph TB
    Script[ReloadCueSink] --> Gate[request_reload]
    Mcp[MCP reload] --> Gate
    Gate --> Ops[makoto_ops]
    Shell[set_shell_dir] --> Reattach[makoto_reattach]
    Reattach --> Control
    Drain[reload drain] --> Ops
    Status[MCP get_status] --> Ops
    Ops --> Control[MakotoControl]
    Control --> Host[MakotoHost]
    Control --> Planner[MakotoPlanner]
    Planner --> Plan[plan_side]
    Kanade[kanade thread] --> Host
```

### 待つ場所: UI のスレッドで毎回覗く

降ろし終わりと読み込みの終わりは、UI の入力の段で `MakotoControl::poll` が覗く。操作の途中だけ `TickWaker::wake_after` で次に覗く時刻を預ける。降ろしを待つ間は 20 ミリ秒、読み込みだけを待つ間は 100 ミリ秒とする。画面更新の門は垂直同期ごとに時刻を見るので、画面が止まっていても覗く手は起きる。

| 案 | 採らなかった理由 |
|---|---|
| ゴーストごとに 1 本のスレッド | シェルの切り替えは UI で起きるので、鎖を書き換える者が 2 つになる。鍵と世代の番号が要り、古いシェルの列を後から入れる競合を防ぐ手当ても要る。`Arc<MakotoHost>` をスレッドから外す手当ても増える |
| 操作のたびに短いスレッド | 上に加えて、続けて来た命令の順を別に守る必要がある |
| **UI で覗く（採用）** | 書き手が UI のスレッドだけになり、鍵・世代の番号・スレッドがどれも要らない。DLL が 0 本のゴーストでは何も起きない |

- **UI は待たない。** 覗く手は、鍵を短く取って状態を見るだけである。期限が来たときの `TerminateProcess` も終わりを待たない。載せるときは `descript.txt` を読み、DLL の有無を見る。同じ読み方を `reload_names` が今も UI で行っている（`reload.rs:695`）。
- **UI の画面更新が止まる間は、操作も進まない。** 降ろしの頼みは済んでいるので、台詞は素通しで流れる。遅れるのは、載せ始める時刻と、1 秒で終わらせる時刻だけである。ほかの席の切り替えは最長 2 秒 UI を止める（上流の設計）。

### 状態の持ち方

`MakotoControl` は `GhostRuntime` の欄で、`Arc` も鍵も持たせない。ゴーストを起こし直すと、部品ごと新しくなる（要件 5.6・決定 8）。2 体のゴーストの状態は混ざらない（要件 1.3）。

`Arc<MakotoHost>` を持つのは、上流が決めた者と `MakotoControl` だけである。`MakotoControl` は `GhostRuntime` と一緒に落ちるので、終わりの後に残らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 本体 | Rust edition 2024・標準ライブラリ | 状態と列 | 新しい依存なし |
| 画面更新 | wintf の `TickWaker` | 操作の途中だけ次に覗く時刻を預ける | 既存 |

## File Structure Plan

### 新しいファイル

```
crates/
├── areka-ghost/src/
│   ├── makoto_control.rs            # 状態・命令の列・降ろしてから載せる順
│   ├── makoto_control_tests.rs      # 2 状態 × 3 命令・順・上限・失敗・取りやめ
│   ├── makoto_control_shell_tests.rs # 付け直しと、操作の途中のシェルの切り替え
│   └── runtime_shutdown.rs          # runtime.rs から移す終わりの手順（下の節）
├── areka-ghost/tests/ghost/
│   └── makoto_reload_e2e_test.rs    # 本物の補助のプロセスの通しのテスト
├── areka-runtime/src/
│   └── makoto_reattach.rs           # シェルが替わった席の MakotoControl を呼ぶ
├── areka-session/src/
│   ├── makoto_ops.rs                # 席の MakotoControl へ命令を渡す・覗く・記録する
│   └── makoto_ops_tests.rs          # 本物のシェルの差し替えを通す付け直し・2 体の分離
└── areka/src/session_tests/
    └── makoto_gate_tests.rs         # 重なりの表の全欄（更新とインストールの机を使うので本体に置く）
```

### Modified Files

| ファイル（今の行数） | 変えること |
|---|---|
| `crates/areka-ghost/src/runtime.rs`（940） | 先に分割する。`makoto_control` の欄、読み口 2 つ、`boot_wired` の組み立て |
| `crates/areka-ghost/src/{lib.rs, Cargo.toml}` | モジュールの宣言と公開、機能 `test-support` |
| `crates/areka-ghost/src/{makoto_chain, makoto_link, makoto_wiring, makoto_test_support}.rs` と上流のテスト | 「上流のコードの広げ直し」の表のとおり |
| `crates/areka-parsers/src/package/{makoto.rs, makoto_tests.rs, mod.rs}` | `read_shiori_encodings` |
| `crates/areka-ghost/tests/ghost.rs` | 通しのテストの宣言 |
| `crates/areka-interface/src/reload_in_flight.rs`（101） | `ReloadTarget::Makoto(MakotoCommand)` |
| `crates/areka-interface/src/seat_ghost.rs`（234） | `SeatGhost::makoto_control`・`makoto_control_mut`。実行系へ委ね、実行系が無ければ `None` |
| `crates/areka-runtime/src/reload_args.rs`（121） | `load`・`unload`・`reload` の綴り |
| `crates/areka-runtime/src/frame/switch.rs`（988）・`lib.rs` | `set_shell_dir` の書き換えが成功した後に `makoto_reattach::shell_replaced` を呼ぶ（足すのは 4 行まで）。モジュールの宣言 |
| `crates/areka-runtime/src/reload_cue.rs`（107） | 壊れた荷物の警告の対象に `load`・`unload` は足さない（`shiori` 宛てと見分けられないため）。説明の文だけ直す |
| `crates/areka-runtime/src/consumer_ledger.rs`（468）・`consumer_ledger_test_support.rs`（197） | 3 行と見本 3 組。`TODO` のコメントを消す |
| `crates/areka-session/src/reload.rs`（789） | `ReloadTarget` の新しい腕、判定、`drain` から `makoto_ops::poll` を呼ぶ。足すのは 60 行まで |
| `crates/areka-session/src/{lib.rs, Cargo.toml, makoto_test_support.rs}` | 宣言、機能の引き継ぎ、偽の相手を `areka` のテストへ公開 |
| `crates/areka/src/mcp/reload.rs`（72）・`get_status.rs`（57） | `makoto` を窓口へ渡す。MCP の操作の間の答え |
| `crates/areka/src/session_tests/mod.rs` | テストの宣言 |
| 期待が変わる今のテスト 8 本 | 「書き換える今のテスト」の節 |
| `doc/ukadoc-coverage/ledger/{sakura-script,assets}.toml`・`doc/ukadoc-coverage/roadmap-draft.md`・`doc/compat-architecture.md`・`.kiro/steering/structure.md` | 「文書の更新」の節 |

### `runtime.rs` を先に分ける

上流が 60 行まで足すと 1,000 行ちょうどになり、この spec が足す余地が無い。**最初の実装タスクで分け、動きは変えない。** 上流の実装が先に分けていれば、その形に合わせてこのタスクを省く。

- 移す先は `runtime_shutdown.rs`。`runtime.rs` の子のモジュール（`#[path]`）にするので、`GhostRuntime` の欄を公開せずに済む。
- 移すもの: `GhostHandles`・`GhostParts`・`GhostShutdownError`（169〜217 行）と、`shutdown_within`・`shutdown`・本体の `shutdown_waiting`・`into_parts`（317〜550 行）。上流が足す `shutdown_leaving_makoto` も移す。
- 公開の名前は `runtime.rs` から `pub use` で保つ。
- `target: "ghost-shutdown"` の字面も移る。`crates/areka/src/session_tests/log_history_convention_body_tests.rs` の `locate` は、この字面を `runtime.rs` だけで探すので、`runtime_shutdown.rs` も見るように直す。
- 約 280 行が移り、`runtime.rs` は上流とこの spec の分を足しても 760 行ほどに収まる見込みである。`switch.rs`（988）は 1,000 行に近いので、付け直しの中身は `makoto_reattach.rs` に置き、呼び出しだけを足す。ほかに 1,000 行へ近づくファイルは無い。

## System Flows

### 1 回の `poll` が行うこと

`MakotoControl::poll` は、次の 4 段を、進めなくなるまで繰り返す。

1. **降ろし**: 外した DLL の組ごとに `RetiredLinks::poll(期限)` を呼び、終わった組を忘れる。
2. **載せる**: 命令で載せるときは、**降ろしが 1 つも残っていなければ**、両側の DLL を `MakotoPlanner` で決めてから、続けて `swap` で入れる。付け直しで載せるときは、同じフォルダの降ろしが残っていなければ、シェル側だけを入れる。命令の載せる待ちがある間は、付け直しは単独で載せず、その命令と一緒に載せる。フォルダはこのときの値を読む。
3. **終わり**: 降ろし・載せる待ち・読み込み中の DLL がどれも無ければ、途中の操作を全部閉じ、結果を返す。各操作の失敗は、その操作が載せた側の分だけを数える。
4. **次の命令**: 降ろしと載せる待ちが無ければ、列の先頭の命令を始める。読み込みの終わりは待たない。

ある側を外すときは、その直前に、その側の読み込みの失敗を、載せた操作へ書き写す。外した後の鎖からは失敗を読めないためである。起動のときの失敗や、操作が触らなかった側の失敗は、どの操作にも数えない。

4 が読み込みを待たないのは、`\![load,makoto]\![unload,makoto]` の `unload` を、壊れた DLL の読み込み（最長 35 秒）で遅らせないためである。

### 読み直し

```mermaid
sequenceDiagram
    participant UI as UI thread
    participant C as MakotoControl
    participant H as MakotoHost
    participant K as kanade
    UI->>C: request Reload
    UI->>C: poll
    C->>H: swap both sides with empty
    H-->>C: RetiredLinks
    K->>H: translate
    H-->>K: script unchanged
    UI->>C: poll every 20 ms
    C->>H: RetiredLinks poll
    H-->>C: finished or cut at 1 s
    C->>C: read descript and plan both sides
    C->>H: swap both sides with plans
    K->>H: translate waits while loading
    UI->>C: poll until loaded
    C-->>UI: finished with links and failures
```

### 操作の途中でシェルが替わったとき

書き手は UI のスレッドだけで、載せるフォルダは載せる時に読む。古いシェルの DLL を後から入れる道は無いので、世代の番号は置かない。

`shell_replaced` が呼ばれた時点の状態ごとに、次のとおり動く。

| 番号 | その時点の状態 | 行うこと | 最後の中身 |
|---|---|---|---|
| S1 | 付いている・操作なし・別のフォルダ | 前のシェルを外し、同じ呼び出しの中で新しいシェルを入れる。前の DLL の降ろしは待たない | ゴースト側 + 新しいシェル |
| S2 | 付いている・操作なし・同じフォルダ | 外し、降ろし終わりを待ってから入れる | ゴースト側 + 同じシェル |
| S3 | 外してある（`unload` の降ろしの途中を含む） | 今のフォルダだけを書き換える | 素通し |
| S4 | `reload` の降ろしの途中 | シェル側は既に空なので、フォルダだけを書き換える。両側とも、降ろしが全部終わってから載せる | ゴースト側 + 新しいシェル |
| S5 | `load`・`reload` の読み込みの途中 | 読み込み中の前のシェルを外し、S1 か S2 と同じ | ゴースト側 + 新しいシェル |
| S6 | `unload` が列で待っている | S1 か S2。その後で `unload` が両側を外す | 素通し |
| S7 | `load` が列で待っている（外してある） | フォルダだけを書き換え、`load` が新しいシェルを載せる | ゴースト側 + 新しいシェル |
| S8 | A → B → A と 1 秒以内に戻った | A の前の降ろしが残っていれば、終わるまで A を入れない | ゴースト側 + A |

- S1 では `finish_shell` が `OnShellChanged` を送る前に入れ替えが済むので、その返事は新しいシェルの DLL を通る（要件 4.2）。
- S4 と S8 では、前の DLL の降ろしが終わるまで、`OnShellChanged` の返事にシェル側の翻訳が付かない（要件 4.2 の例外）。長さは最長 1 秒で、上限で切った後の後始末が残ればその分延びる。前の DLL が保存を終える前に同じ DLL を載せないことを優先する（決定 5）。
- `\![change,shell,X]\![unload,makoto]` は、2 つの取り出しの系の順が決まっていない（`reload.rs:147`・`shell_balloon_switch.rs:69`）。どちらが先でも S3 か S6 に当たり、結果は素通しになる。順は固定しない。

### 終わりと重なったとき

- `GhostRuntime` の終わりの 3 つの口は、`begin_teardown` より前に `MakotoControl::cancel` を呼ぶ。残りの命令と途中の操作を捨て、捨てたものがあれば `info` を 1 件書く。`GhostRuntime` は終わりの口が受け取り済みなので、以後 `poll` を呼ぶ者は居ない。
- 降ろしの途中の DLL は、上流の決まりで入れ物が覚えている。`wait_unloaded` が終わらせるので、上流の待つ時間は延びない。
- 終わりの口を通らない道（`into_parts` など）では、`Drop` が同じ `cancel` を呼ぶ。

## ほかの操作との重なり

### 4 つの印の関係

MAKOTO だけの印は、`MakotoControl` の「途中の操作と列」である。`World` には置かない。

| 印 | 持ち主 | 立っている間 | MAKOTO の受け付けが読むか | ほかの受け付けが読むか |
|---|---|---|---|---|
| MAKOTO の印（`MakotoControl::busy`） | 実行系 | 命令を受けるか付け直しを始めてから、結果を `poll` が返すまで | MCP だけが読み、断る | **読まない** |
| MAKOTO の MCP の印（`busy_from_mcp`） | 実行系 | 同じ。きっかけが MCP の操作だけを数える | 読まない | `get_status` だけが読む |
| `ReloadInFlight`（`ghost`・`shiori`） | 席の表 | 受理から、切り替えの終わりまで | 両方が読み、断る。台本は迎え入れの段では読まない | 今のまま |
| `ReloadInFlight`（`shell`・`balloon`・`descript`） | 席の表 | 受理から、最後の段の終わりまで | MCP だけが読み、断る | 今のまま |
| `SwitchInFlight` | 席の表 | 受理から、迎えたゴーストが定常に入るまで | 両方が読み、断る。台本は迎え入れの段では断らない | 今のまま |
| `SkinSwitchInFlight` | 席の表 | 受理から、差し替えの終わりまで | MCP だけが読み、断る | 今のまま |

MAKOTO の操作は、`ReloadInFlight` を置かず、消さない。シェルの読み直しの後では、`ReloadInFlight` が先に消え、付け直しの MAKOTO の印だけが残ることがある。

### MAKOTO の命令が来たとき

判定の順は次のとおり。最初に当たったもので決まる。

1. アプリの終わり（G1a）、席の終わり（G1b）。
2. 出どころが台本で、`SwitchInFlight` の段が `SwitchStage::Welcoming` なら、`ReloadInFlight` と `SwitchInFlight` の判定を飛ばす（G6a・G6b）。
3. `ReloadInFlight`（G2〜G4）、`SwitchInFlight`（G5・MCP の G6a）、`SkinSwitchInFlight`（G7）、更新とインストール（G8・G9）、MAKOTO の印（G10・G11）。どの印を読むかは、下の表の「行う」と「断る」による。
4. 実行系と起動の文脈（G12）。2 で飛ばしたときも必ず見る。

迎え入れの段は、新しい実行系を席に据えた後に置かれる（`ghost_switch_boot.rs` の `set_stage`）。席の受信端も据え直しのときに作り直すので、前のゴーストが送った命令は新しいゴーストに届かない（`switch_seat.rs:63`・`123`）。この段だけで行うと決めるので、kanade の定常の知らせが先に着いても後に着いても、起動の台詞の中の命令は行われる。

| 番号 | 途中の操作 | 台本の 3 命令 | MCP の `makoto` |
|---|---|---|---|
| G1a | アプリの終わり | 始めない。`debug` | 始めない。`debug`・返事を落とす（今のまま） |
| G1b | その席だけの終わり | 始めない。`debug` | 断る `seat_closing`・`NG:Cannot reload now…` |
| G2 | `\![reload,ghost]`（送り出し・写しの待ち） | 断る `reload_in_flight` | 断る `reload_in_flight` |
| G3 | `\![reload,shiori]`（切れ目の待ち・組み直しまで） | 断る `reload_in_flight` | 断る `reload_in_flight` |
| G4 | `shell`・`balloon`・`descript` の読み直し | **行う** | 断る `reload_in_flight` |
| G5 | ゴーストの切り替え（送り出し・写しの待ち・更新の後の読み直し） | 断る `ghost_switching` | 断る `ghost_switching` |
| G6a | ゴーストの切り替えの迎え入れの段（`Welcoming`・起動の台詞の間） | **行う** | 断る `ghost_switching` |
| G6b | `\![reload,ghost]`・`\![reload,shiori]` の迎え入れの段（同じ段。`ReloadInFlight` も残っている） | **行う** | 断る `reload_in_flight` |
| G7 | シェルかバルーンの切り替え | **行う** | 断る `skin_switching` |
| G8 | 更新 | **行う** | 断る `updating` |
| G9 | インストール | **行う** | 断る `installing` |
| G10 | MAKOTO の命令の操作 | **列に並べて行う** | 断る `makoto_in_flight` |
| G11 | シェルの付け直しの続き | **列に並べて行う** | 断る `makoto_in_flight` |
| G12 | 実行系か起動の文脈が無い | 始めない。`error` | 始めない。`error`・`NG:Cannot reload now…` |
| G13 | どれでもない | 行う | 行う。`OK:reload requested…` |

- G2〜G11 の断りは、今の `warn!(reload_refused)` を 1 件書く。`target` の欄に命令が、`reason` の欄に理由が入る。
- G1b は `seat_closing::seat_leaving` で見る。この条件は MAKOTO の命令だけに足す。理由 `RefusedReason::SeatClosing` を足す。アプリは動き続けるので、MCP の返事を落とさずに断りを返す。
- G12 は要件 6.5 のとおり `error!(makoto_op_not_started)` とし、`reload_refused` は書かない。

### MAKOTO の操作の途中にほかの操作が来たとき

どの判定も MAKOTO の印を読まないので、答えと記録は今と同じである。MAKOTO の側の結果だけを挙げる。

| 番号 | 来た操作 | 受け付け | MAKOTO の側 |
|---|---|---|---|
| R1 | `\![reload,ghost]`・`\![reload,shiori]`・ゴーストの切り替え | 今のまま行う | 実行系を降ろすまで続き、残りを捨てる。新しい実行系は「付いている」で始まる |
| R2 | `\![reload,shell]`・`\![reloadsurface]`・`ghost` か `shell` を含む `\![reload,descript]` | 今のまま行う | 済んだ時点の状態で S2〜S7 |
| R3 | `\![reload,balloon]`・バルーンの切り替え | 今のまま行う | 変わらない |
| R4 | シェルの切り替え | 今のまま行う | 済んだ時点の状態で S1〜S8 |
| R5 | MCP のほかの `target` | 今のまま `OK:` | R1〜R3 と同じ |
| R6 | `get_status` | MCP から始めた操作の間だけ `scriptbusy`。ほかは今のまま | 変わらない |
| R7 | 更新・インストール・ゴーストの呼び出し | 今のまま行う | 変わらない |

## Requirements Traceability

| Requirement | Summary | Components | Flows |
|---|---|---|---|
| 1.1 | 3 つの命令 | parse_script・makoto_ops・MakotoControl | G13 |
| 1.2 | 両側に効く | MakotoControl | `poll` |
| 1.3 | 再生中のゴーストだけ | 席ごとの受信端・GhostRuntime の欄 | — |
| 1.4 | 台詞の終わりを待たない | makoto_ops | `poll` |
| 1.5 | 後の台詞から効く | 上流の `translate`・`swap` | 読み直し |
| 1.6 | イベントを送らない | makoto_ops（`KanadeMsg` を送らない） | — |
| 1.7 | 窓を止めない | MakotoControl・`RetiredLinks::poll` | 待つ場所 |
| 2.1 | `unload` | MakotoControl | 命令の表 |
| 2.2 | `load` | MakotoControl・MakotoPlanner | 命令の表 |
| 2.3 | 付いている `load` | MakotoControl | 命令の表 |
| 2.4 | 外してある `unload` | MakotoControl | 命令の表 |
| 2.5 | `dontloadmodule` | MakotoPlanner が無い状態 | 命令の表 |
| 2.6 | 0 本の付け外し | MakotoControl・`plan_side` | 命令の表 |
| 2.7 | 文字コードの指定 | MakotoPlanner・`read_shiori_encodings` | `poll` の 2 |
| 3.1 | 降ろし終えてから載せる | MakotoControl | 読み直し |
| 3.2 | 外してある `reload` | MakotoControl | 命令の表 |
| 3.3 | 間は素通し | 空の `swap` | 読み直し |
| 3.4 | 失敗した DLL も載せ直す | MakotoControl・MakotoPlanner | 読み直し |
| 4.1 | 付け直し | makoto_reattach・makoto_ops・MakotoControl | S1 |
| 4.2 | `OnShellChanged` の返事 | makoto_reattach・MakotoControl | S1・S2 |
| 4.3 | ゴースト側はそのまま | MakotoControl | S1・S2 |
| 4.4 | 外してある間 | MakotoControl | S3・S7 |
| 4.5 | シェルの読み直し | makoto_reattach | S2 |
| 4.6 | 取りやめと失敗 | makoto_reattach（`finish_shell` に着かないので呼ばれない） | — |
| 4.7 | 使う DLL が無いシェル | MakotoControl・`plan_side` | S1 |
| 4.8 | 同じフォルダ | MakotoControl | S2 |
| 4.9 | バルーン | makoto_reattach（呼ばれない） | R3 |
| 5.1 | 続けて来た命令 | MakotoControl の列 | G10 |
| 5.2 | 実行系の作り直しの途中 | request_reload | G2・G3・G5・G6a・G6b |
| 5.3 | シェルとバルーンとの重なり | request_reload・MakotoControl | G4・G7・S1〜S8 |
| 5.4 | 終わりとの重なり | MakotoControl の `cancel` | 終わり |
| 5.5 | 終了の途中 | request_reload | G1 |
| 5.6 | 起こし直し | GhostRuntime・`boot_wired` | R1 |
| 5.7 | ほかの操作を断らない | request_reload | R1〜R5 |
| 5.8 | 更新とインストール | request_reload | G8・G9 |
| 5.9 | 起動の台詞の中の命令 | request_reload | G6a・G6b |
| 6.1 | 読み込みの失敗 | 上流の MakotoLink・makoto_ops | 記録の表 |
| 6.2 | 降ろしの失敗 | 上流の MakotoLink・MakotoControl | `poll` の 1 |
| 6.3 | 上限の 1 秒 | `RetiredLinks::poll` | `poll` の 1 |
| 6.4 | 始めと終わりの記録 | MakotoControl | 記録の表 |
| 6.5 | 始められない | makoto_ops | G12 |
| 7.1 | MCP の読み直し | mcp/reload・request_reload | G13 |
| 7.2 | 待たずに答える | mcp/reload | G13 |
| 7.3 | MCP の断り | request_reload | G2〜G11 |
| 7.4 | 失敗を `get_log` で読む | makoto_ops | 記録の表 |
| 7.5 | 古い答えを消す | mcp/reload | — |
| 7.6 | `get_status` | mcp/get_status・makoto_ops | R6 |
| 8.1 | 0 本では変えない | MakotoControl・`plan_side` | 待つ場所 |
| 8.2 | ほかの命令を変えない | request_reload | R1〜R7 |
| 8.3 | 拾わない綴り | parse_script | — |
| 9.1 | 決定論のテスト | テストの章 | — |
| 9.2 | 前のシェルを使うと赤 | makoto_ops_tests | S1 |
| 9.3 | 2 体の分離 | makoto_ops_tests | — |
| 9.4 | 通しのテスト | makoto_reload_e2e_test | 読み直し |
| 10.1 | `check_script` | consumer_ledger | — |
| 10.2 | 台本の台帳 | 文書 | — |
| 10.3 | トランスレータの台帳 | 文書 | — |
| 10.4 | COMPAT §8 | 文書 | — |
| 10.5 | 実機の確認 | 実機の確認 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| MakotoControl | areka-ghost | 状態と順 | 1.2, 2.1–2.7, 3.1–3.4, 4.1–4.8, 5.1, 5.3, 5.4, 6.2–6.4, 8.1 | MakotoHost・MakotoPlanner（P0） | Service, State |
| MakotoPlanner | areka-ghost | 片側のフォルダから DLL を決める | 2.2, 2.5, 2.7, 3.4 | `plan_side`（P0） | Service |
| makoto_reattach | areka-runtime | シェルが替わった席の付け直しを始める | 4.1, 4.2, 4.5, 4.6, 4.9 | MakotoControl（P0）・`TickWaker`（P0） | Service |
| makoto_ops | areka-session | 席へ命令を渡す・覗く・記録する | 1.1, 1.4, 1.6, 4.1, 6.5, 7.4, 7.6 | MakotoControl（P0）・`TickWaker`（P0） | Service |
| request_reload・parse_script | areka-session・areka-runtime | 綴りと断り | 1.1, 5.2, 5.5, 5.7, 5.8, 7.3, 8.2, 8.3 | 3 つの印（P0） | Service |
| mcp/reload・mcp/get_status | areka | MCP の答え | 7.1–7.3, 7.5, 7.6 | request_reload（P0） | API |

### areka-ghost

#### MakotoControl（`makoto_control.rs`）

```rust
pub enum MakotoCommand { Load, Unload, Reload }

/// 操作のきっかけ（記録の欄）。
pub enum MakotoTrigger { Script, Mcp, ShellSwitched, ShellReloaded }

pub enum MakotoOp { Command(MakotoCommand), Reattach }

/// 終わった操作 1 つ。
pub struct MakotoFinished {
    pub op: MakotoOp,
    pub trigger: MakotoTrigger,
    /// 操作が鎖に入れた DLL の本数。
    pub links: usize,
    /// この操作が載せた DLL のうち、読み込めなかったもの。後の操作が外した分も残る。
    pub failed: Vec<FailedLoad>,
}

pub struct MakotoControl { /* 下の表 */ }

impl MakotoControl {
    /// 命令を列の後ろに置く。鎖にはまだ触らない。
    pub fn request(&mut self, command: MakotoCommand, trigger: MakotoTrigger);
    /// シェルが替わったか読み直された。外すことと、待ちの要らない載せるまでを、この呼び出しの中で済ませる。
    pub fn shell_replaced(&mut self, dir: PathBuf, trigger: MakotoTrigger);
    /// 進められるところまで進め、終わった操作を返す。待たない。
    pub fn poll(&mut self) -> Vec<MakotoFinished>;
    pub fn busy(&self) -> bool;
    pub fn busy_from_mcp(&self) -> bool;
    /// 次に覗くまでの時間。降ろしの途中は 20 ミリ秒、読み込みだけなら 100 ミリ秒。途中でなければ `None`。
    pub fn next_poll_after(&self) -> Option<Duration>;
    /// 残りの命令と途中の操作を捨てる。鎖には触らない。2 回目は何もしない。
    pub(crate) fn cancel(&mut self);
}

impl Drop for MakotoControl { /* cancel を呼ぶ */ }

impl GhostRuntime {
    pub fn makoto_control(&self) -> &MakotoControl;
    pub fn makoto_control_mut(&mut self) -> &mut MakotoControl;
}
```

持つ値:

| 値 | 意味 |
|---|---|
| `host: Arc<MakotoHost>`・`planner: Option<MakotoPlanner>` | 鎖の入れ物と DLL の決め方。`planner` が無いのは `dontloadmodule` と偽の SHIORI |
| `limits: MakotoLimits` | 降ろしの期限は、外した時 + `unload_limit` |
| `ghost_dir`・`shell_dir` | 載せるフォルダ。`shell_dir` は `shell_replaced` だけが書く |
| `attached: bool` | 付いているか。起動の直後は真 |
| `pending: [bool; 2]` | 載せるのを待っている側 |
| `draining: Vec<(PathBuf, RetiredLinks, Instant)>` | 降ろしの途中の組と、そのフォルダと期限 |
| `queue: VecDeque<(MakotoCommand, MakotoTrigger)>` | まだ始めていない命令 |
| `running: Vec<…>` | 終わりをまだ書いていない操作。操作ごとに、載せた側と、書き写した失敗を持つ |

命令を列から取り出したときの動き:

| 状態 | `Load` | `Unload` | `Reload` |
|---|---|---|---|
| 付いている | 何もしない。`debug` | 両側を外す → 外してある | 両側を外し、両側を載せる待ちにする |
| 外してある | 両側を載せる待ちにする → 付いている | 何もしない。`debug` | `Load` と同じ |

- 両側を載せるときは、先に両側の DLL を決めてから、`swap` を続けて 2 回呼ぶ。`descript.txt` の読みを 2 回の `swap` の間に挟まない。
- 載せる段で `planner` が無ければ、`swap` を呼ばずに `info!(makoto_load_skipped)` を書く。状態は変わる。
- 何もしない命令では、始めと終わりの `info` を書かない。
- 同じフォルダかどうかは、今ある `catalog_roots::same_root` で比べる。大文字と小文字だけが違う綴りも同じフォルダとみなす。
- `swap` が `TeardownBegun` を返したら、`cancel` を呼ぶ。
- 起動の鎖もこの部品の「載せる」を通す。操作としては数えず、始めと終わりも `makoto_load_skipped` も書かない。起動の記録は上流のままになる。
- 列の長さに上限は置かない。今の `ReloadRx` にも上限が無く、要件 5.1 は全部の命令を求める。

#### MakotoPlanner（`makoto_wiring.rs`）

```rust
pub struct PlanRequest<'a> { pub side: MakotoSide, pub dir: &'a Path, pub first_order: usize }
pub type MakotoPlanner = Box<dyn FnMut(PlanRequest<'_>) -> Vec<LinkPlan> + Send>;

/// 本番の決め方。呼ぶたびに `descript.txt` を読み直す。
pub(crate) fn production_planner(
    helpers: HelperSet, shiori: ShioriMount, default_encoding: DefaultEncoding, limits: MakotoLimits,
) -> MakotoPlanner;
```

- 載せ直しの材料（置き場・上限・既定の文字コード）は、この閉包が持つ。`GhostRuntime` に材料の欄を別に作らない。
- 呼ぶたびに `read_shiori_encodings` で `shiori.encoding`・`shiori.forceencoding` を読み、写しの `ShioriMount` に書いてから `plan_side` を呼ぶ。シェル側だけを載せるときも、ゴーストの `descript.txt` を読む。`GhostRuntime::mount` は書き換えない。
- `descript.txt` を読めなければ、起動のときの値を使い、`warn!(makoto_encoding_unreadable)` を書く。
- 閉包の型は、決定論のテストが何度も鎖を作るためにも使う。
- `first_order` は記録だけに使う番号である。シェル側は、今のゴースト側の本数の次から数える。

#### 上流のコードの広げ直し

上流の文書は直さない。上流の実装が着地した後に、この spec のタスクで次を変える。

| 番号 | 上流の形 | この spec の形 | 呼ぶ者 | 今ある呼び手への影響 |
|---|---|---|---|---|
| U1 | `RetiredLinks::wait(self, until: Instant)`（戻り値なし・期限の後の扱いは未定） | `RetiredLinks::poll(&mut self, until: Instant) -> bool`。待たない。全部が `Gone` なら真。期限を過ぎていれば、残りに `Abandoned` を書き、終わらせ、`makoto_unload_cut` の `warn` を DLL ごとに書いて真 | MakotoControl | 上流の本番に `wait` の呼び手は無い。`wait` は消し、使っている上流のテストは `poll` に直す |
| U2 | `translate` の待ちは、`Disabled`・`Unloading`・`Gone` なら元の台詞にして次の DLL へ進む | `Abandoned` も同じに扱う。片付けで kanade 自身が書いた `Abandoned` は、今までどおり鎖の残りを呼ばない | kanade | 上流では、kanade の待ちの最中にほかの者が `Abandoned` を書く道が無い |
| U3 | 読み込みの途中かどうかと、失敗の段は、外から読めない | `MakotoHost::load_progress(&self, side: MakotoSide) -> LoadProgress { loading: usize, failed: Vec<FailedLoad> }`。その側の今の鎖だけを数える。DLL の状態に失敗の段を残す | MakotoControl | 足すだけ |
| U4 | `MakotoWiring::Custom { plans: Vec<LinkPlan>, limits }`（1 回しか使えない） | `Custom { planner: MakotoPlanner, limits }` | `boot_with_makoto` を呼ぶテスト | 上流のテストを直す。固定の列を 1 回だけ返す手は `makoto_test_support.rs` に置く |
| U5 | `boot_wired` が `plan_side` と `swap` を直に呼び、材料を捨てる | `MakotoControl` を組み、その「載せる」を通す。`Helper` と `Helpers` は本番の `planner`、`Custom` は渡された `planner`、SHIORI が `Custom` の `Production` は `None` | `boot_wired` | 起動の鎖の中身と記録は同じ。ゴーストの `descript.txt` を読む回数が 2 回増える |
| U6 | 終わりの 3 つの口の最初の一手は `begin_teardown` | その前に `MakotoControl::cancel` を呼ぶ | 終わりの手順 | 待つ時間は変わらない |
| U7 | `read_makoto_decl` だけがある | `read_shiori_encodings(master_dir: &Path, default_encoding: DefaultEncoding) -> Option<ShioriEncodings>` を `areka-parsers` に足す。読めなければ `None`。記録は書かない | MakotoPlanner | 足すだけ。鍵の読みは `resolve_shell.rs:183-185` と同じ |

`makoto_load_failed` の宛先と欄は変えない。ゴースト名で引けない点は、`makoto_ops` が別の 1 件を書いて補う。

### areka-runtime

`parse_script` は `reload,makoto`・`load,makoto`・`unload,makoto` を `ReloadTarget::Makoto(…)` に写す。3 番目より後の引数は、今の `\![reload,shell]` と同じく見ない。`load,shiori`・`unload,shiori`・`reload,aigraph` は今と同じく `None` を返す。`ScriptReload`・`ReloadRx`・受け口の型は変えない。

`McpTarget::parse` は `makoto` を `Target(ReloadTarget::Makoto(MakotoCommand::Reload))` に写し、`McpTarget::Makoto` の腕を消す。`mcp/reload.rs` の答えは、ほかの `target` と同じ腕を通る。

#### makoto_reattach（`makoto_reattach.rs`）

```rust
/// 席のシェルが替わったか読み直された。席の MakotoControl の付け直しを始める。
pub(crate) fn shell_replaced(world: &mut World, seat: GhostSeatId, dir: PathBuf);
```

- 呼ぶのは `frame/switch.rs` の `set_shell_dir` だけで、今のシェルのフォルダの書き換えに成功した後に呼ぶ。`OnShellChanged` を送るより前に終わる。
- きっかけは `skin_is_reload(world, seat, SkinKind::Shell, &dir)` で決める。真なら `ShellReloaded`、偽なら `ShellSwitched` とする。この印は差し替えの相の終わりまで残るので、書き換えの後に読んでよい。
- `SeatGhost::makoto_control_mut` で引いた部品の `MakotoControl::shell_replaced` を呼び、`TickWaker::wake` で次の画面更新を頼む。続きは `makoto_ops::poll` が進める。

### areka-session

#### request_reload（`reload.rs`）

- `overlap_or_context` に対象を渡す。対象が `Makoto` で出どころが台本なら、まず迎え入れの段かを見て、そうなら `ReloadInFlight` と `SwitchInFlight` を読まない。それ以外では、`ReloadInFlight` は `Ghost`・`Shiori` のときだけ断る。`SkinSwitchInFlight` は読まない。
- 出どころが MCP で対象が `Makoto` のとき、インストールの判定の後に `makoto_ops::busy` を読む。理由 `RefusedReason::MakotoInFlight`（語は `makoto_in_flight`）を足す。
- `Makoto` を受理したら、`reload_started` を書かず、`drop_own_held` も呼ばずに `makoto_ops::request` へ渡し、真なら `Accepted`、偽なら `Refused(NoContext)` を返す。
- `drain` は、台本の要求を渡し、`poll_destroy` を呼んだ後に `makoto_ops::poll` を呼ぶ。受け取った命令は、同じ画面更新のうちに始まる。

#### makoto_ops（`makoto_ops.rs`）

```rust
/// 席の列へ置く。実行系が無ければ `error` を書いて偽。
pub(crate) fn request(world: &mut World, seat: GhostSeatId, command: MakotoCommand, origin: ReloadOrigin) -> bool;
/// 全部の席を進め、失敗を記録し、途中の席があれば次に覗く時刻を預ける。
pub(crate) fn poll(world: &mut World);
pub(crate) fn busy(world: &World, seat: GhostSeatId) -> bool;
/// `get_status` が使う。
pub fn busy_from_mcp(world: &World, seat: GhostSeatId) -> bool;
```

- `request` は `TickWaker::wake` で次の画面更新を頼む。
- 席の `MakotoControl` は `SeatGhost::makoto_control`・`makoto_control_mut` で引く。
- 途中の席が無ければ、`poll` は席を見て回るだけで、時刻も預けない。

### areka（MCP）

`get_status` の覆いに `makoto_ops::busy_from_mcp` を足し、真なら `SCRIPT_BUSY` で答える。MCP の操作の失敗は、操作を閉じるのと同じ `poll` の中で記録する。`get_status` が普段の答えに戻った時には、失敗が必ず `get_log` にある。

答えの `since_id` は受理の直後の番号で、失敗の記録は早くても次の `poll` で書く。番号より前に書かれることは無い。

## Error Handling

### 記録の一覧

`ghost-makoto` 宛ての行は、上流と同じく `ghost`（フォルダ名）を持つ。

| event | 段 | 書く所と宛先 | いつ・欄 |
|---|---|---|---|
| `makoto_op_started` | info | MakotoControl・`ghost-makoto` | 命令を列から取り出したとき、付け直しを始めたとき。`op`・`trigger` |
| `makoto_op_done` | info | 同上 | 操作を閉じるとき。`op`・`trigger`・`links`・`failed`（本数） |
| `makoto_op_noop` | debug | 同上 | 付いている `load`・外してある `unload`・外してある間のシェルの切り替え |
| `makoto_load_skipped` | info | 同上 | 命令か付け直しで載せるときに `planner` が無い |
| `makoto_encoding_unknown` | warn | MakotoPlanner・`ghost-makoto` | 読み直した文字コードの名前を知らない。鍵・値。既定の文字コードを使う |
| `makoto_op_dropped` | info | MakotoControl・`ghost-makoto` | 残りを捨てたとき 1 件。途中の操作と列の数 |
| `makoto_encoding_unreadable` | warn | MakotoPlanner・`ghost-makoto` | ゴーストの `descript.txt` を読めない |
| `makoto_op_load_failed` | error | makoto_ops・`TARGET_ERROR` | 終わった操作に失敗した DLL があるとき 1 件。`ghost` はゴーストの一覧の名前。側・DLL の名前・段の語 |
| `makoto_op_not_started` | error | request_reload・makoto_ops・`TARGET_ERROR` | G12。`op`・`trigger`・`reason` |
| `reload_refused` | warn・debug | request_reload（今のまま） | G1〜G11 |

- DLL の読み込みに失敗すると、上流の `makoto_load_failed`（パスと段）と、この spec の `makoto_op_load_failed`（ゴースト名つき）の 2 件が残る。
- 付け直しでも、0 本から 0 本のときを含め、始めと終わりを 1 件ずつ書く。0 本では同じ画面更新か次の画面更新で閉じる。

### 失敗の扱い

| 失敗 | 動き |
|---|---|
| 降ろしが 1 秒で終わらない | 終わらせて `warn`。続けて載せる。応答待ちの台詞は元の台詞で出る |
| 降ろしが失敗を返した | 上流の `makoto_unload_failed`。`Gone` になるので続けて載せる |
| 読み込めない | その DLL だけ使わない。前の DLL へ戻さない。状態は「付いている」のまま |
| MCP の操作の読み込みが終わらないうちに、台本の `unload` が始まった | 途中の DLL を外し、最長 1 秒で切る。外す前に終わっていた失敗は MCP の操作へ書き写し、`makoto_op_load_failed` に載せる |

## Testing Strategy

テストは Windows でしか走らない。`areka-ghost`・`areka-session`・`areka` は Win32 に依る。

### 決定論のテスト（補助のプロセスを使わない）

偽の相手は、上流の `makoto_test_support.rs`（合図まで止まる・終わらせた回数を数える）を使う。`planner` は、呼ばれた側とフォルダを控え、フォルダの名前を台詞に足す偽の DLL を返す。時計は待たない。上限 0 で「期限が来た」を、上限 60 秒と合図で「降ろしの途中」を作る。

`areka-session` と `areka` のテストの席は、本番の入口と偽の SHIORI で起きるので、`planner` を持たない。席を起こした後に、`MakotoControl` の試験用の口（`test-support`）で `planner` と上限を差し替える。

| ファイル | 確かめること | 要件 |
|---|---|---|
| `makoto_control_tests.rs` | 命令の表の 6 欄の状態・`swap` の中身・記録。`unload` と `load` が両側に効く。`unload,load,unload` の列が順に全部行われる。`load` の読み込みが止まっていても次の `unload` が始まる。降ろしの途中は `planner` が呼ばれず素通し。片側だけ降ろし終わっても、もう片側が残る間はどちらの側の `planner` も呼ばれない。上限 0 で終わらせる手 1 回・`warn` 1 件の後に載る。読み込みの失敗が結果に残り、次の `reload` で使える。1 本が失敗しもう 1 本が読み込み中のうちに `unload` が来ても、失敗が前の操作の結果に残る。`planner` なしで `info`。0 本で `load` しても警告なし。`cancel` で残りを捨てて `info` 1 件・2 回目と `Drop` では書かない | 1.2, 1.5, 2.1–2.6, 3.1–3.4, 5.1, 5.4, 6.1–6.4, 8.1 |
| `makoto_control_shell_tests.rs` | S1〜S8 の全行。どの行も最後の台詞で確かめる。S1 と S2 ではゴースト側の `unload` が 0 回。ゴースト側が起動で失敗していても、付け直しの結果の失敗は 0 本。新しいシェルが 0 本。0 本から 0 本で、起こした接続の数が 0。綴りの大文字と小文字だけが違うフォルダを同じとみなす | 4.1–4.4, 4.7, 4.8, 5.3, 8.1 |
| `makoto_chain_tests.rs`・`makoto_chain_teardown_tests.rs`（上流のファイルに足す） | U1: 期限の前は偽・全部終われば真・期限の後は 1 度だけ終わらせる。U2: 応答待ちの DLL を `poll` が切ると元の台詞になり、次の DLL は呼ばれる。片付けで切ったときは次を呼ばない。U3: 読み込み中の数と失敗の段 | 6.1–6.3 |
| `makoto_wiring_tests.rs`・`makoto_tests.rs`（上流のファイルに足す） | `makoto,`・`shiori.encoding`・`shiori.forceencoding` を書き換えてから呼ぶと、新しい値で決まる。シェル側だけを決めるときも同じ。読めなければ起動のときの値と `warn` | 2.2, 2.7 |
| `runtime_makoto_tests.rs`（上流のファイルに足す） | 偽の SHIORI と `Production` では `planner` が無い。操作の途中で `shutdown`・`shutdown_within`・`into_parts` を呼んでも、上流の期限のまま戻り、残りを捨てる。戻った後に `MakotoHost` の強い参照が残らない。起こし直すと「付いている」で始まる | 2.5, 5.4, 5.6 |
| `makoto_gate_tests.rs`（`areka`） | **G1〜G13 の全行 × 台本と MCP の 2 列**を 1 つの表で回す。欄ごとに、判定・記録の件数と段と理由・列に入ったか・鎖と状態が変わらないこと・`drop_own_held` が呼ばれないことを比べる。G2〜G5 は、括弧の中の場合ごとに行を分ける。判定の順を、2 つの印が同時に立つ行（G6b、G1b と G2、G4 と MAKOTO の印）で固定する。`OnBoot` の台詞の先頭の `\![unload,makoto]` は、定常の知らせが着く前と後の両方で、行われて素通しになる。**R1〜R7** は、MAKOTO の操作の途中と操作なしで同じ要求を出し、判定と記録が同じことを比べる | 5.1–5.3, 5.5, 5.7–5.9, 6.5, 7.3, 7.6, 8.2 |
| `makoto_ops_tests.rs`（`areka-session`） | 本物の差し替えの相を通す: 別のシェルへの切り替えの後、`OnShellChanged` の返事に新しいシェルの語だけが付く（前のシェルの語が付くと赤）。`\![reload,shell]` と `\![reload,descript,ghost]` で付け直す。取りやめ・失敗・バルーンで `planner` が呼ばれない。`\![change,shell,X]` と `\![unload,makoto]` を、取り出しの順を両方にして同じ結果になる。2 体の片方にだけ命令を送る。SHIORI に新しいイベントが届かない | 1.1, 1.3, 1.4, 1.6, 4.1–4.6, 4.9, 5.3, 9.2, 9.3 |
| `reload_args_tests.rs`・`reload_cue_tests.rs`・`mcp/reload_tests.rs`・`mcp/get_status_reload_tests.rs` | 3 つの綴り。`makoto` が大文字と小文字によらず窓口へ渡り、`OK:` で答える。MCP の操作の途中は `scriptbusy`、台本の操作の途中は今のまま。失敗した MCP の操作の後、`since_id` と `ghost_name` を付けた `get_log` に失敗が出る | 1.1, 7.1, 7.2, 7.4–7.6, 8.3 |

### 書き換える今のテスト

| 場所 | 今の期待 | 新しい期待 |
|---|---|---|
| `reload_args_tests.rs:29` の `mcp_target_six_words` と `:54` の `mcp_target_ignores_ascii_case` | `McpTarget::Makoto` | `McpTarget::Target(ReloadTarget::Makoto(MakotoCommand::Reload))`。腕が消えるので、直さないとコンパイルできない |
| `reload_args_tests.rs:117` `script_not_ours` | `reload,makoto` は `None` | `makoto` の行を拾う側へ移し、`load,shiori`・`unload,shiori` を足す |
| `reload_cue_tests.rs:93` `not_ours_is_benign_skip_without_warning` | `reload,makoto` を送らない | 同上 |
| `consumer_ledger_tests.rs:504` `canonical_registers_reload_rows_and_leaves_makoto_open` | `(reload, makoto)` は担当なし | 3 組を `ReloadSink` の担当とし、名前も直す |
| `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs:278` `reload_makoto_and_aigraph_reach_no_sink` | どの受け口にも届かない | `aigraph` だけを残す |
| `crates/areka/src/mcp/check_script_judge_tests.rs:128` `row05_reload_spellings_are_known_but_makoto_and_aigraph_are_not` | `reload,makoto` は知らない命令 | 3 命令は知っている命令 |
| `crates/areka/src/mcp/reload_tests.rs:64` `makoto_answers_not_supported_yet_with_one_warn` | `NG:Reloading makoto is not supported yet` | 受理なら `OK:`、G12 なら `NG:Cannot reload now…` |

### 通しのテスト（本物の x86 の補助のプロセス）

`makoto_reload_e2e_test.rs` に 1 本置き、上流の `makoto_fixture.rs` と `MakotoWiring::Helpers` を使う。両側に語を足す DLL を置いて起こし、次の順に確かめる（9.4）。

1. `unload` の後の台詞に語が付かない。両側の `unload_mark` が書かれ、前の補助のプロセスが残らない。
2. `load` の後の台詞に両側の語が付く。
3. `.testcfg` の語を書き換えて `reload` した後の台詞に、新しい語が付く。前の補助のプロセスが残らない。
4. `reload` で外した DLL が `hang=unload` のとき、上限で終わらされ、次の DLL が使われる。

### 実機の確認

要件 10.5 の 5 点を確かめ、版・置き方・記録の行を spec のフォルダに残す。

## Windows で測る値

最初のタスクで測る。上流のタスク 1.2 の値があれば、それを使う。

| 値 | 仮の答え | 外れたら直す所 | 骨組みが変わるか |
|---|---|---|---|
| 本物の DLL の降ろしの時間 | 100 ミリ秒まで。上限は 1 秒 | `MAKOTO_UNLOAD_LIMIT`（上流の定数 1 つ）と要件 6.3。この spec の待ちは UI を止めないので、延ばしても窓は動く。上流の終わりの待ちには効く | 変わらない |
| 補助のプロセスが読み込んでいる `makoto.dll` を別の場所へ `rename` できるか | できる。更新のコードは `shiori.dll` で同じ手順を使う（`crates/areka-update/src/commit.rs:110-119`） | できなければ、更新の置き換えの前に全部の席の鎖を外す手が要る | **変わる。** `areka-update` と更新の机に手が入り、この spec の範囲を超える。作る前に実装を止めて開発者に報告する。上流が起動時に DLL を読み込むようになった時点から在る問題で、この spec が新しく作るものではない |
| 終わらせた直後に、同じフォルダの DLL を新しいプロセスで読めるか | 読める | `RetiredLinks::poll` が、終わらせた後も `Gone` を待つ。待ちは最長 5 秒延びる（握手の途中で切ったとき） | 変わらない |
| 載せる段が UI で使う時間 | 2 ミリ秒まで（`descript.txt` 2〜4 回の読み） | 16 ミリ秒を超えるなら、読みを 1 回にまとめる | 変わらない |

## 文書の更新

実装のときに行う。文書だけのウェーブの間は、この spec のフォルダの外に触らない。

- `sakura-script.toml` の 3 行（1712・2768・3692 行目の前後）: 実装済みにし、担当をこの spec に直す。担当を変えると `roadmap-draft.md` の `owner_count` も合わせる必要がある。ずれると `ukadoc-survey` のテストが赤になる。
- `assets.toml` の「トランスレータ」のページの行: 付け外しまで実装済みに直す。
- `doc/compat-architecture.md` §8: 要件 10.4 の点を 1 つの見出しの下に書く。S4 と S8 の例外、起動の台詞の中の命令は行うこと、付いている `load` の読みの理由も書く。
- `structure.md`: `runtime_shutdown.rs`・`makoto_control.rs`・`makoto_reattach.rs` の役目。

## 設計の討議で決めたこと（2026-12-30）

| 番号 | 決めたこと | 理由 |
|---|---|---|
| D1 | 台本の命令は、迎え入れの段に入ったら行う。MCP は切り替えが終わるまで断る（G6a・G6b） | 起動のしかたと処理の間合いで、`OnBoot` に書いた命令の効き目が変わらない |
| D2 | 命令で載せるのは、降ろしが全部終わってから。S4 と S8 を要件 4.2 の例外とする | 前の DLL が保存を終える前に、同じ DLL を載せない |
| D3 | シェルの付け直しの続きの間、MCP の `makoto` は断る（G11） | 要件 7.3 の「MAKOTO の操作の途中」と同じ扱い。呼び直せば通る |
| D4 | 続けて来た命令は、前の降ろしだけを待ち、読み込みは待たない | 壊れた DLL の読み込みで `unload` を遅らせない |
| D5 | 上流の文書は直さず、U1〜U7 を上流の着地の後にこの spec で広げる | 上流はタスクまで承認済み。起動の鎖の働きは変わらない |
| D6 | 読み込み中の `makoto.dll` は `rename` で移せると仮に決め、実装の先頭で測る。移せなければ、作る前に止めて開発者へ報告する | 更新は今も `shiori.dll` を同じ手順で置き換えている |
