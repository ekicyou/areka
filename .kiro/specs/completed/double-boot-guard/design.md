# Design Document: double-boot-guard

## Overview
**Purpose**: 同じ記憶の置き場で areka をもう 1 度起こしたとき、2 つ目を立てずに終わらせ、頼み（ゴーストの指定・NAR）を動いている areka に渡し、動いているゴーストを手前に出す。

**Users**: ゴーストが隠れているのに気付かずもう 1 度起こした利用者、ショートカットやコマンドでゴーストや NAR を渡す利用者、2 つ目を立てて試す開発者。

**Impact**: `main` の `readonly::engage` と `log_file::start` の間に見張りの確かめを足す。見張りを取れた areka は、今の起動・動作・終了の道をそのまま通り、受け口のスレッドが 1 本増える。新しい外部クレートは無い。

この文書は Linux で書いた。Windows での動きは 1 つも走らせていない。実機でしか決まらない値は「実機の測り」に、仮の答えと、外れたら直す所を並べた。

### Goals
- 見張りと待ちの判断を、World と Win32 を知らない純粋な部品にし、2 つのプロセスを起こさずに確かめられる（10.2）。
- 「受け取った」と答えた頼みを、記録なしに失わない（6.8）。
- 見張りの失敗で、今より起動しにくくならない（7.1・7.2）。

### Non-Goals
- 別の利用者・別のログオンの画面・違う置き場の areka との調整、SSTP の受け口。
- 起動中の印の決まり、ゴーストの呼び出しとインストールの手続きの中身。

## Boundary Commitments

### This Spec Owns
- 置き場から決めるミューテックスとパイプの名前、見張りを取る・放す時点。
- areka どうしの頼みの形（版 1）、答えの語、待つ上限。
- 受け取った頼みを、届いた順に今の入口（ゴーストを呼ぶ・`.nar` を入れる・窓を手前に出す）へ渡す進め役。
- `--option` の `bootunlock`・`standalone` の働き。
- 「動いている areka が答えない」の告知の場面。
- 上の動きの記録と説明。

### Out of Boundary
- 置き場の決め方（`areka-user-data`・`msix-app-identity`）。見張りは `default_app_profile_dir()` の値を読むだけ。
- `--ghost` の値の読み方と、名前からゴーストを探す決まり（`ghost-uuid`）。同じ関数を呼ぶだけ。
- 書庫を消してよいかの判断の中身（`install-package-type`）。`sources_to_delete` を呼ぶだけ。
- 終了の手順の中身（`ondestroy-on-exit`）。始まりと終わりを見るだけ。
- MCP の番号の決め方。

### Allowed Dependencies
- `areka-session` の `boot_guard/` は `std`・`tracing`・`areka-actor`・`windows-core` と crate の束縛、起床の口 `wintf::ecs::world::TickWaker`、パスを揃える `areka-user-data` の手順だけを使う。World・ゴースト・`cli`・`install` を知らない。
- `areka-session` の `boot_handoff.rs` は World を見る側で、`boot_guard` と `ghost_call`・`ghost_swap`・`seat_closing` を使う。
- `areka` の `boot_handoff/` は `areka-session` の 2 つと、本体の `install`・`cli` を使う。`install` と `cli` は `boot_handoff` を知らない。
- 新しいクレートは足さない。`tokio` は `areka-mcp` の外へ出さない（`tech.md` の決まり）。

### Revalidation Triggers
- `main.rs` の `readonly::engage` から `log_file::start` までの並びが変わる。
- `app.run()` の後の後始末の並びと、`exit_wait::begin_close`・`ClosingWaits::wait` の役目が変わる。
- `InstallOrigin`・`sources_to_delete`・`decide_call_ghost` の形が変わる。
- `resolve_switch_target`・`CallRequest`・`CallVerdict` の形が変わる（`ghost-uuid`）。
- 告知の画面を起動か終了に足す。足す所は、画面の前に `ProcessHold::let_go` を呼ぶ。
- 頼みの形を変える。版を 1 つ上げ、名前と頭の 12 バイトは変えない。

## Architecture

### Existing Architecture Analysis
- `main` は `readonly::engage`（176 行）→ `write_failure::check_user_root`（178）→ `log_file::start`（179）→ `resolve_boot`（203）→ MCP（220）→ `WinApp`（237）→ 最初のゴースト（308）→ `run()`（327）と進む。`log_file::start` までの記録は溜まっているだけで、置き場へは書かれない。
- `run()` は別れの台詞が終わるまで戻らない（上限 30 秒）。最後のゴーストの終了を受け付けた時点は `areka-session` の `seat_closing` にある。
- MCP の受け口が、別のスレッドの要求を UI のスレッドへ渡す形の先例になる。違いは、起動の途中（UI がまだ回らない間）にも答えること。
- ゴーストを呼ぶときの `OnGhostCalling` は、呼ぶ側が定常に入る前だと取りやめになる（`areka-kanade` の `talk_gap::begin` が `NotSteady` を返す）。起動の途中に受けた頼みは、定常を待ってから呼ぶ。
- インストールの窓口は、依頼の終わりの結果を捨てている（`install/worker.rs` の `DeskAsk::OrderDone`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Second
        Cli2[cli options] --> Ask[ask builder]
        Ask --> Enter2[enter loop]
    end
    subgraph Session_boot_guard
        Policy[policy and patience]
        Wire[wire]
        Name[name]
        Os[win32 port]
        Door[door thread]
        Inbox[inbox]
    end
    Enter2 --> Policy
    Enter2 --> Wire
    Enter2 --> Os
    Name --> Os
    Os --> Door
    Door --> Wire
    Door --> Inbox
    subgraph First
        Closing[seat closing and exit wait] --> Inbox
        Inbox --> Desk[handoff desk]
        Desk --> Install[install desk]
        Desk --> Call[ghost call]
        Desk --> Raise[window band raise]
        Hold[process hold] --> Door
        Hold --> Os
    end
```

**依存の向き**: `boot_guard`（世界を知らない）→ `areka-session` の `boot_handoff` → `areka` の `boot_handoff`。左の物は右の物を知らない。`seat_closing`・`exit_wait`・`write_failure` は `areka-session` の `boot_handoff` の関数 1 つだけを呼ぶ。`quit_app` は下のクレート `areka-runtime` に在るので、ここからは呼ばない。

**主な決め事**（比べた案は research.md の 4 節と 11 節）:

| 決め事 | 選んだ形 | 理由 |
|---|---|---|
| 見張り | `Local\` のミューテックスを取って持つ（A1） | 落ちれば OS が空ける。同じログオンの画面の中だけで効く。置き場に何も作らない |
| 受け渡し | 名前つきパイプ。許すのは自分の SID だけ（B1） | 窓も `WinApp` も要らず、起動の途中から答えられる |
| パイプの入出力 | 束縛で直に、非同期の入出力とイベントで上限を付ける | `tokio` を `areka-mcp` の外へ出さない決まりを守る |
| 名前の材料 | SID と、置き場の揃えたパス | 同じ画面で別の利用者として起こした areka を、同じ物と数えない |
| 終わりの結果を運ぶ道 | 出どころの語に札を持たせる `InstallOrigin::Handoff { ticket, delete_source }` | `InstallOrder` に欄を足す案（C1）は、欄を埋めるために今あるテストを 10 か所以上直すことになり、10.1 に反する。運ぶ中身は C1 と同じ |
| 「終わる途中」への切り替え | 最後のゴーストの終了を受け付けた関数の中で、同じスレッドのまま切り替える | 刻みごとに見るだけだと、受け付けてから次の刻みまでの間に頼みを受けてしまう |
| 見張りを放す所 | `closing.wait` の直後。WinUI を止めるのと告知の画面より前 | 記憶の書き込みはここで終わる。次の起動を最大 3 秒早く通せる |
| 書き終わりを待ちきれなかったとき | 放さず、プロセスの終わりまで持つ | 書きかけのインストールと次の areka が重なるのを防ぐ。6.7 は「書き込みを終えたうえで」放すことを求める |
| 管理者の areka へ、ふつうの areka から | 通さない（6.5 で終わる） | ふつうの権限のプログラムが、管理者の areka に NAR を入れさせられるようになる |
| 前面の権利 | NAR があるときだけ、2 つ目が 1 つ目に譲る | 利用条件の画面が入力先を取るときだけ要る。窓を手前に出すだけなら要らない |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| OS の口 | `kernel32`・`advapi32`・`user32` の関数（下の BootGuardOs） | 見張り・パイプ・権限の記述子 | `crates/tool-bindings/src/areka-session.txt` に足して `bindings.rs` を作り直す。0.103 で束縛を作れることは research.md の 2.7 で確認済み |
| スレッド | `areka-actor` の `spawn_actor`（`boot-door`） | 受け口 | スレッド名簿に役割名が載る |
| 起床 | `wintf` の `TickWaker` | 届いた頼みで次の刻みを起こす | MCP と同じ |
| 記録・告知 | `tracing`・`areka-session` の `alert` | 記録と 6.5 の画面 | 場面を 1 つ足す |

## File Structure Plan

### 新しいファイル
```
crates/areka-session/src/
├── boot_guard/
│   ├── mod.rs            # 公開の型と BootGuard（持つ・受け口を開ける・放す）（255 行）
│   ├── name.rs           # パスを揃える・FNV-1a・2 つの名前（38）
│   ├── policy.rs         # GuardWords・見張りの扱い方・待つ上限（78）
│   ├── wire.rs           # BootAsk・頭と本文の読み書き（235）
│   ├── inbox.rs          # 受け口のスレッドと UI が共有する箱（187）
│   ├── door.rs           # 1 接続の扱いと、受け口のスレッドの回し（279）
│   ├── enter.rs          # 起動の入口のくり返し（203）
│   ├── win32.rs          # この部品の unsafe の全部（675）
│   ├── facts.rs          # 実機の測りの道具へ見せる 4 つの動き（文書に載せない）（238）
│   └── *_tests.rs        # 上の 7 つと mod.rs（boot_guard_tests.rs）の 8 本
├── boot_handoff.rs       # World の側: 箱の資源・終わりの始まりの判定・ゴーストの指定を扱う（202）
├── boot_handoff_tests.rs / boot_handoff_ghost_tests.rs
└── alert_boot_unanswered_tests.rs / ghost_switch_steady_tests.rs
crates/areka-session/examples/guard_facts.rs   # 実機の測りの道具（52）
crates/areka/src/
├── boot_handoff/
│   ├── mod.rs            # 入口・World への据え付け・系の登録（177）
│   ├── ask.rs            # 起動オプションから BootAsk を組む（89）
│   ├── hold.rs           # ProcessHold（見張りと MCP の取っ手を、告知の前に放す）（90）
│   ├── desk.rs           # 届いた順に扱う進め役（532）
│   └── ask_tests.rs / hold_tests.rs / desk_tests.rs / desk_install_tests.rs / desk_exit_tests.rs / boot_handoff_tests.rs
├── seat_raise.rs         # 見えている窓を集めて 1 回で手前に出す（80）
├── seat_raise_tests.rs
├── cli/parse_guard_tests.rs
├── install/startup_handover_tests.rs / ticket_tests.rs
└── body_rule_tests/boot_guard_body_tests.rs   # main.rs の並びと、告知の前に放す所の固定
crates/areka/tests/boot_handoff_real_run.rs    # 本物の areka を 2 つ起こす 1 本
.kiro/specs/completed/double-boot-guard/verification/{measure.md,real-machine.md}
```

### 変えるファイル

| ファイル（今の行数） | 変えること | 後の見込み |
|---|---|---|
| `crates/areka/src/main.rs`（702） | 入口・受け口を開ける・MCP の取っ手を預ける・告知の前に放す 5 か所・据え付け・系の登録（`body_register.rs` の `register_body` の後） | 736 |
| `crates/areka/src/cli/mod.rs`（77）・`parse.rs`（733） | `StartupOptions::guard: GuardWords`。2 語を効く語の枝へ移す | 82・739 |
| `crates/areka/src/install/mod.rs`（207） | `InstallOrigin::Handoff`・`TicketState`・`ticket_state` | 240 |
| `crates/areka/src/install/worker.rs`（594） | 引き渡しの依頼のときだけ、消してから `DeskAsk::OrderEnds` を送る | 614 |
| `crates/areka/src/install/desk.rs`（861） | 終わりの結果を 1 件預かる欄と、扱っている依頼の札 | 886 |
| `crates/areka/src/install/startup.rs`（584） | `StartupInstall` に「見せる」「引き渡した」の 2 つ、`delete_sources` と `end_word` を `pub(crate)`、`decide_call_ghost` を判断と記録に分ける | 616 |
| `crates/areka/src/install/startup_call.rs`（58） | 呼ぶ部分を `call_installed(world, caller, folder)` に切り出す | 65 |
| `crates/areka/src/reactor/icon_actions.rs`（180） | 窓を集める部分を `seat_raise.rs` から使う。`raise_where` は名前も動きも残す | 151 |
| `crates/areka-session/src/alert.rs`（558） | `AlertScene::BootUnanswered` と文 | 597 |
| `crates/areka-session/src/exit_wait.rs`（200） | `ClosingWaits::wait` が、全部書き終えたかを `bool` で返す。`begin_close` が、門を閉じた後・知らせ `ExitStarted` を送る前に `sync_door` を呼ぶ 1 行 | 206 |
| `crates/areka-session/src/seat_closing.rs`（596） | `whole_app_ending`・`sync_door` を呼ぶ 4 行・`wait_reaping` が打ち切った席の有無を `SeatClosing` に覚え、`reaping_cut(world) -> bool` で答える（`wait_reaping` の答えの型は変えない） | 629 |
| `crates/areka-interface/src/seat_closing.rs` | `SeatClosing` に、席の待ちを打ち切ったかの欄と読み書きの関数を足す | +12 |
| `crates/areka-session/src/ghost_switch_notice.rs` | `SteadySeat` を付ける 1 行 | +5 |
| `crates/areka-session/src/write_failure.rs`（288） | `fatal` が `quit_app` の直後に `sync_door` を呼ぶ 1 行 | 289 |
| `crates/areka-session/src/ghost_seats.rs` | `front_seat`（終わりかけを除いた先頭の席）・`is_steady`・`bind_seat_wiring` で `SteadySeat` を外す 1 行（SHIORI だけの読み直しは `reseat_session` を通らないので、どの道も通るここに置く） | +22 |
| `crates/areka-user-data/src/within.rs`（55）・`lib.rs` | パスを揃える `resolved` と、大文字と小文字をそろえる手順を公開する。動きは変えない | +5 |
| `crates/areka-session/src/lib.rs` | `pub mod boot_guard;`・`pub mod boot_handoff;` | +2 |
| `crates/tool-bindings/src/areka-session.txt`・`crates/areka-session/src/bindings.rs` | 束縛を足す（生成物） | — |
| `crates/areka/src/cli/parse_tests.rs`・`mod_tests.rs` | 2 語を「何もしない語」とした行だけ | — |
| `tools/perf/invoke-perf-run.ps1`・`invoke-followup-checks.ps1` | 起動に `--option bootunlock,standalone` を足す | — |
| `dist/README.txt`・`book/src/options.md`・`book/src/usage.md`・`book/src/trouble.md`・`doc/settings-map.md`・`doc/compat-architecture.md`・`.kiro/steering/structure.md` | 説明（下の UserGuide） | — |

1,000 行を超えるファイルは出ない。`desk.rs` に足すのは 25 行ほどで収まる。

## System Flows

### 起動の入口

```mermaid
sequenceDiagram
    participant M as main second
    participant E as enter
    participant G as mutex
    participant D as door first
    M->>M: engage and check_user_root
    M->>E: enter
    E->>G: try take 0 ms
    alt taken
        E-->>M: Boot with guard
        M->>M: log_file start and open door
    else held and policy asks
        loop until taken or accepted or deadline
            E->>D: request
            D-->>E: Accepted or Closing or none
            E->>G: wait 200 ms
        end
        E-->>M: Boot or Leave
        M->>M: log_file start then finish
    end
```

`main` の並びは次で固定する。`log_file::start` の呼び出しは今と同じく 1 か所のまま。

```rust
readonly::engage(opts.readonly);
write_failure::check_user_root().map_err(write_failure::stop_boot)?;
let entered = boot_handoff::enter(&opts, &mut startup_install);
log_file::start();
let mut hold = match entered {
    Entered::Boot(hold) => hold,
    Entered::Leave(leave) => return leave.finish(),
};
// … thread_roles::install() の後
hold.open_door();
```

- 今の `StartupInstall::new(opts.install)` は欄を移すので、後で `&opts` を渡せない。`opts.install.clone()` を渡す形に替える。`enter` は NAR を `startup_install` から読み、`opts.install` は読まない。
- `check_user_root` が起動を止めるときは、見張りをまだ取っていないので、放す物は無い。
- 受け口は `thread_roles::install()` の直後に開ける。前の areka が落ちた直後は、OS がパイプを片付け終えていないことがあるので、受け口のスレッドの中で 2 秒まで作り直しを試し、だめなら 7.2 の error を残す。ミューテックスを取ってからの数ミリ秒は受け口が無いが、2 つ目は「答えなし」として 200 ミリ秒後にもう 1 度送る。
- 待っている間の記録はメモリに溜まり、最後にログのファイルへ入る。待つ間に強制終了された 2 つ目の記録は残らない。

### 起動オプションと見張りの扱い（純粋な表）

| 語 | 頼み（`--ghost`・位置のゴースト・`--install`） | 空いているとき | 1 つ目が居るとき | Req |
|---|---|---|---|---|
| `readonly`（ほかの語に関わらず） | — | 調べずに起動 | 調べずに起動 | 5.5・5.6 |
| `standalone`（`bootunlock` の有無を問わない） | — | 取って起動 | 送らずに起動 | 5.1・5.2・5.7 |
| `bootunlock` だけ | 無し | 取って起動 | 送らずに起動 | 5.3・5.7 |
| `bootunlock` だけ | 有り | 取って起動 | 頼む。だめなら自分で起動 | 5.4 |
| 無し | — | 取って起動 | 頼む。だめなら告知して終わる | 1.2・6.5 |

見張りを持たずに起動するときは、`readonly` を除き warn `boot_guard_shared_profile` を 1 件残す（5.8）。

### 待ちの状態機械（純粋）

```mermaid
stateDiagram-v2
    [*] --> Trying
    Trying --> Boot: mutex taken
    Trying --> Boot: guard unusable
    Trying --> Leave: Accepted
    Trying --> GiveUp: Refused
    Trying --> Waiting: Closing or Silent
    Waiting --> Boot: mutex taken
    Waiting --> Trying: 200 ms passed
    Waiting --> GiveUp: deadline
    GiveUp --> Boot: bootunlock only
    GiveUp --> [*]: alert and exit 1
    Leave --> [*]: exit 0
    Boot --> [*]
```

- 期限は `min(起動 + 40 秒, 最後の「終わる途中」の答え + 10 秒)`。答えが一度も無ければ `起動 + 10 秒`。「終わる途中」が続く間は 2 つ目の項が伸び続けるので、40 秒の方が効く（6.3）。
- 「起動」は `enter` に入った時刻とする。プロセスが起きてからそこまでは、起動オプションを読むだけである。
- 1 回のやり取りの上限は 2 秒。期限までの残りが 2 秒より短ければ新しいやり取りを始めず、期限までミューテックスだけを待つ。途中で打ち切ると、`NotPicked` が届く直前に「答えを読めなかった」ことになり、告知の理由が変わるため。あきらめる理由には、最後のやり取りの答えを使う。合計は 40 秒を超えない。
- `Refused`（長すぎる・形が読めない・版が違う）は、待っても変わらないので、その場で終わりへ進む（7.4・7.6）。`bootunlock` だけのときは、その場で自分で起動する。
- 期限の直前にもミューテックスを見るので、空いた瞬間に期限が来ても起動を取る。
- 待っている 2 つ目が 2 つ以上あっても、1 つが見張りを取り、残りは次の回でその areka へ頼む。

### 1 つの接続（受け口のスレッド）

```mermaid
sequenceDiagram
    participant C as second
    participant D as door
    participant I as inbox
    C->>D: head 12 bytes and body
    D->>D: check head and version then decode
    D->>D: is the client still connected
    D->>I: offer
    I-->>D: picked or closing or not picked
    D-->>C: head only answer
    C->>D: close
    D->>D: disconnect and listen again
```

1. 頭の 12 バイトを読む。目印が違えば `Malformed`、長さが上限を超えれば本文を読まずに `TooLong` を答える。
2. 本文を読み切る。読まずに答えると、送り終えていない 2 つ目が答えを読めないため。
3. 版が違えば、箱が「終わる途中」なら `Closing`、そうでなければ `VersionMismatch` を答える。版の違う 2 つ目も、空くのを待てるようにするため。
4. 本文を解く。読めなければ `Malformed`。
5. **箱に入れる直前に、相手がまだつながっているかを見る**（`PeekNamedPipe`）。切れていれば warn `boot_request_abandoned` を残して捨てる。1 つ目が長く止まっていた後で、とっくにあきらめた 2 つ目の頼みを扱うのを防ぐ。
6. 列に入れた後、UI がその頼みを取り出すのを `PICKUP_LIMIT`（1.5 秒）まで待つ。取り出されたら `Accepted`、別れが始まって捨てられたら `Closing`、取り出されなければ、同じ錠の中で列と番号の覚えから外して `NotPicked` を答える。UI が 1 度も取り出しに来ていない間（起動の途中）は、待たずに `Accepted` を答える（6.1）。固まった 1 つ目に頼みを預けたまま、2 つ目が黙って終わるのを防ぐ。
7. 答えを書き、相手が閉じるのを待ってから切る。`DisconnectNamedPipe` は読まれていない答えを捨てるため（Microsoft の文書で確認）。

1〜7 の全体に 2 秒の上限を付ける。過ぎれば warn を残して切り、次の接続を待つ（7.5）。6 の待ちは、1.5 秒と「残りから答えを書く 100 ミリ秒を引いた時間」の短い方とする。どちらで終わっても、頼みを列から外してから答える。

### 終わりかけの切り替えと、頼みを失わない順

「終わる途中」に切り替えるのは UI のスレッドだけで、次の 5 つの時点で `boot_handoff::sync_door(world)` を呼ぶ。

| 所 | 時点 |
|---|---|
| `seat_closing::request_close` の末尾 | 最後のゴーストの「終了」を受け付けた＝別れの台詞の始まり（6.2） |
| `seat_closing::request_close_all` で `all` を立てた直後 | 「すべて終了」 |
| `seat_closing::begin_app_ending` の末尾 | OS のセッションの終了 |
| `seat_closing::take_down_seat` で席を外した後 | 台本の `\-` などで 1 体が止まり、残りが別れの途中のゴーストだけになった |
| `exit_wait::begin_close` で門を閉じた直後（記憶を書けない失敗だけは、`write_failure::fatal` で `quit_app` を呼んだ直後にも） | 台本の `\-`・強制退避・自動終了・失敗など、上を通らない終わり |

`sync_door` は `whole_app_ending(world)` を読んで箱へ書く。進め役の系も刻みの頭で 1 回呼ぶ。別れの間に別の席が増えて終了が続かなくなったときに「受ける」へ戻すためで、今のコードでは起きない見込みである。知らせ `ExitStarted` の受け手の片付けが動いた後は、二度と戻さない。

`quit_app` から `begin_close` までの間に届いた頼みにも、受け取ったとは答えない（要件 6.2）。
- 進め役は頼みを取り出す前に `sync_door` を呼び、`whole_app_ending` は `FirstExit` を見て真になる。だから、`quit_app` の後に頼みが取り出されることは無い。同じ刻みで進め役がこれから走るなら、そこで閉じる。`quit_app` の後に次の刻みが回るとは限らないので、残りは `begin_close` が閉じる。
- この間に届いた頼みは列で待ち、`begin_close` の `sync_door` が外して `Closing` を答える。
- UI が 1 度も取り出しに来ていない間は、列に入れただけで `Accepted` を答える。最初の刻みより前に `quit_app` を呼ぶのは、2 体目以降の起動で記憶を書けなかった `write_failure::fatal` なので、そこではその場で閉じる。
- この間の長さは測っていない。`PICKUP_LIMIT` を超えれば、2 つ目は `Closing` でなく `NotPicked` を受け取り、200 ミリ秒後に送り直して `Closing` を受け取る。

失わないことは、次の 3 つで守る。
- 「受けるか」の判定と列への追加を、同じ錠の下で 1 回に行う。切り替えの後に列へ入る頼みは無い。
- 切り替えの前に列へ入った頼みは、切り替えと同じ錠の中で外し、`sync_door` が warn `boot_request_dropped` に中身を残す。受け口は `Closing` を答える。もう取り出していた頼みは、進め役が次の刻みで同じ記録を残して捨て、番号を忘れさせる。UI が回らないまま終わる道では、片付けか `let_go` が残す。
- 2 つ目が終了コード 0 で終わるのは、列へ入った後の答え `Accepted` を読んだときだけ。

2 つ目が答えを読めなかったときは、同じ番号の頼みを送り直す。箱は番号を覚えていて、2 回目には列へ足さずに `Accepted` を答える。

### 頼みを扱う順

```mermaid
flowchart TB
    Tick[tick] --> Take[take all asks]
    Take --> RaiseNow[raise all seats once per ask]
    RaiseNow --> Queue[append works in order]
    Queue --> Head{head work}
    Head -->|archives left| Busy{install desk busy}
    Busy -->|no| Submit[submit one order with ticket]
    Busy -->|yes| Later[next tick]
    Submit --> Wait{ticket state}
    Wait -->|Waiting| Later
    Wait -->|Finished or Lost| CallGhost[callghost or ghost point]
    Head -->|no archives| CallGhost
    CallGhost --> Steady{caller seat steady}
    Steady -->|no| Later
    Steady -->|yes| Serve[serve then next work]
```

- 窓を手前に出すのは、頼みを取り出した刻みにすぐ行う。前の頼みの NAR が利用条件の画面で止まっていても、もう 1 度起こした利用者にはすぐゴーストが見える。
- NAR とゴーストは、届いた順に 1 件ずつ扱う（6.1）。1 件の中では、NAR を全部扱い終えてからゴーストへ進む（4.6）。
- もう動いているゴーストの指定は、列の先頭に来た刻みに `running_seat`（`areka-session` の `boot_handoff.rs`・`serve_ghost_point` と同じ探し方・記録なし）で 1 回だけ見分ける。見えていれば待たずに手前へ出す。交代モードで隠れていれば、先頭の席が無い間と、呼び出しや切り替えの途中だけ待つ（定常は待たない）。 ただし、隠れたゴーストが読み直しの途中で門を付け替えている間は、理由 `running_seat_busy` で待つ。
- 「定常を待つ」のは、`OnGhostCalling` を送るゴーストの指定だけ。呼び手に選んだ席の印 `SteadySeat` を見る。前回の並びの 2 体目が先に定常に入っても、先頭の席の印が付くまで待つ。先頭の席に kanade への送出端が無い（SHIORI なしの倒れ）ときも待たない。このときは断りの記録になる。
- 窓口が空くのを待ってから出すので、出した依頼が列に残るのは次の刻みの `drain` まで。その間に席が降りれば依頼は捨てられ、`Lost` として warn を残して次へ進む。

### 終了と、見張りを放す順

`finish_after_run` へ渡す閉包の中で、今の並びに 1 段を挟む。

1. 降ろし中の席を待つ（`wait_reaping`）→ 残りの席を降ろす → 起動中の印の始末 → `closing.wait`（今のまま）
2. `reaping_cut`（`wait_reaping` の直後、閉包へ入る前に読んでおく）が偽で、`closing.wait` も書き終えていれば `hold.let_go()`、どちらかが待ちきれなければ `hold.keep_until_exit()`。OS のセッションの終了の後（World に `SessionEnded` が在る。これも閉包へ入る前に読む）も `keep_until_exit()` とする。その道は自分の待ちの答えを残さず、ここの `closing.wait` は門が無くていつも真と答えるため。打ち切られた席は SHIORI を降ろした後に記憶を書くので、放すと次の areka の書き込みと重なる
3. `ReactorDesk::stop` → `tell_at_close`（告知の画面）→ 今のまま

`let_go` は次の順で行う。

1. 箱を閉じ切る。残っていた頼みを記録して捨てる。
2. MCP の待受を畳む（今の `McpServer` の `Drop`・上限 2 秒）。先に畳まないと、次の areka の MCP の番号が隣へずれる。
3. 受け口のスレッドを止め、パイプを閉じる（上限 1 秒）。ミューテックスより先に閉じる。逆だと、次の areka がパイプを作れず、7.2 の「口だけ開けない」になる。
4. ミューテックスを放して閉じる。

`let_go` は 2 回目からは何もしない。`Drop` も同じ順で放すので、`?` で抜ける道（`WinApp` を作れないなど）でも残らない。

起動の途中で告知を出す所は、画面の前に `let_go` を呼ぶ。

| `main.rs` の所 | 告知 |
|---|---|
| `resolve_boot` の `Err`（205 行） | 場面の告知 |
| `check_boot` の失敗（211） | `stop_boot` |
| `prepare_ghost_windows` の失敗（291） | 起動窓を開けない |
| `boot_first_ghost` の失敗（316） | `stop_boot` |
| `run()` の後の `tell_at_close`（414） | 上の 2 段目で放し済み |

`resolve_boot` の中の利用条件と警告の画面は、起動が続くので放さない（6.1）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.6 | 取って起動・落ちたら空く | BootGuardOs, EnterLoop | `try_take`（`WAIT_ABANDONED` も取れた） | 起動の入口 |
| 1.2 | 2 つ目は立たない | HandoffMain | `Entered::Leave` | 起動の入口 |
| 1.3, 1.4, 1.5 | 置き場ごと・綴りの違い・無い置き場 | GuardName | `settle`, `guard_names` | — |
| 1.7 | 書く前に確かめる | HandoffMain | `main` の並び | 起動の入口 |
| 1.8 | `--help`・`--offline-dump` | HandoffMain | 早い戻りの後に置く | — |
| 2.1, 2.2, 2.3 | 全部を 1 回で手前に | SeatRaise, HandoffDesk | `raise_all`, `raise_seat` | 頼みを扱う順 |
| 2.4 | 黙って 0 で終わる | HandoffMain | `Leave::finish` | 待ちの状態機械 |
| 2.5 | 頼みが無ければ何も送らない | HandoffDesk | `BootAsk::ghost` が無い枝 | 頼みを扱う順 |
| 3.1, 3.6, 3.8 | 指定を渡す・絶対に直す・使わない指定 | AskBuilder | `build_ask` | — |
| 3.2, 3.3, 3.4, 3.5, 3.7 | 呼ぶ・手前・探し方・呼べない | GhostPointServer | `serve_ghost_point` | 頼みを扱う順 |
| 4.1, 4.2 | NAR を全部渡す | AskBuilder | `StartupInstall::request` | — |
| 4.3, 4.7 | 窓へ落としたときと同じ手続き | HandoffDesk | `install::submit` | 頼みを扱う順 |
| 4.4 | 入った NAR だけ消す | InstallTicket | `sources_to_delete` | — |
| 4.5, 4.6 | `callghost`・NAR の後にゴースト | HandoffDesk, InstallTicket | `judge_call_ghost`, `call_installed` | 頼みを扱う順 |
| 4.8 | `initial_install.nar` に触らない | AskBuilder | `run_before_boot` を呼ばない | — |
| 4.9 | `bootghost` を使わない | HandoffDesk | `bootghost` を読むのは起動の前の道だけ | — |
| 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7 | 語の働き | GuardPolicy, EnterLoop | `plan_for` | 扱いの表 |
| 5.8 | 同じ記憶を書く warn | EnterLoop | 記録 `boot_guard_shared_profile` | — |
| 5.9 | 効いた語 | CliWords | `Summary::effective` | — |
| 6.1 | 起動の途中も受ける | Door, Inbox, HandoffDesk | `offer` | 1 つの接続・頼みを扱う順 |
| 6.2 | 終わる途中 | ClosingSwitch, Inbox | `sync_door`, `whole_app_ending` | 終わりかけの切り替え |
| 6.3, 6.4 | 待つ上限・空いたら起動 | GuardPolicy, EnterLoop | `Patience` | 待ちの状態機械 |
| 6.5 | 告知して 1 で終わる | UnansweredAlert, HandoffMain | `AlertScene::BootUnanswered` | — |
| 6.6, 6.7 | 放す所 | ProcessHold | `let_go`, `keep_until_exit` | 終了と、放す順 |
| 6.8 | 扱わなかった頼みの記録 | Inbox, HandoffDesk, ProcessHold | 記録 `boot_request_dropped` | 終わりかけの切り替え |
| 7.1 | 使えなければ見張りなし・開けなければ居る | BootGuardOs, EnterLoop | `Take::Unusable`, `Take::Denied` | — |
| 7.2 | 口だけ開けない | BootGuard | `open_door` | — |
| 7.3 | 同じ利用者だけ | BootGuardOs | 権限の記述子 | — |
| 7.4, 7.6 | 長さ・形・版 | Wire, Door | `decode`, 答えの語 | 1 つの接続 |
| 7.5 | 止まる相手 | Door | 2 秒の上限 | 1 つの接続 |
| 8.1, 8.2, 8.3, 8.4 | 記録 | 全部 | 「記録」の表 | — |
| 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 9.7, 9.8 | 説明 | UserGuide | — | — |
| 10.1, 10.2, 10.3, 10.4 | テストと実機 | Testing Strategy | — | — |

## Components and Interfaces

| Component | 置き場 | Intent | Req | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| GuardName | `boot_guard/name.rs` | 置き場から名前を作る | 1.3–1.5 | areka-user-data (P0) | Service |
| GuardPolicy | `boot_guard/policy.rs` | 語の組み合わせと待つ上限 | 5.1–5.7, 6.3 | — | Service |
| Wire | `boot_guard/wire.rs` | 頼みと答えの形 | 7.4, 7.6 | — | Service |
| Inbox | `boot_guard/inbox.rs` | 受ける・閉じるの共有 | 6.1, 6.2, 6.8 | TickWaker (P1) | State |
| Door | `boot_guard/door.rs` | 接続を 1 本ずつ扱う | 6.1, 7.4–7.6 | Wire, Inbox (P0) | Service |
| EnterLoop | `boot_guard/enter.rs` | 取る・頼む・待つ | 1.1, 5.4, 6.3–6.5, 7.1 | GuardPolicy (P0) | Service |
| BootGuardOs | `boot_guard/win32.rs` | ミューテックス・パイプ・SID | 1.1, 1.6, 7.1, 7.3 | kernel32 (P0) | Service |
| BootGuard | `boot_guard/mod.rs` | 持っている権利 | 6.6, 7.2 | BootGuardOs (P0) | State |
| ClosingSwitch・GhostPointServer | `areka-session` の `boot_handoff.rs` | 終わりの始まり・ゴーストの指定 | 6.2, 3.2–3.7 | seat_closing, ghost_call (P0) | Service, State |
| UnansweredAlert | `alert.rs` | 6.5 の告知 | 6.5 | — | Service |
| AskBuilder | `areka` の `boot_handoff/ask.rs` | 頼みを組む | 3.1, 3.6, 3.8, 4.1, 4.2 | cli, install (P0) | Service |
| HandoffMain | `areka` の `boot_handoff/mod.rs` | `main` からの入口 | 1.2, 1.7, 2.4 | EnterLoop (P0) | Service |
| ProcessHold | `areka` の `boot_handoff/hold.rs` | 告知の前に放す | 6.6–6.8 | BootGuard, McpServer (P0) | State |
| HandoffDesk | `areka` の `boot_handoff/desk.rs` | 届いた順に扱う | 2.1, 2.5, 4.3–4.9, 6.1 | install, GhostPointServer (P0) | State |
| InstallTicket | `install/` の 4 ファイル | 終わりの結果を返す | 4.4–4.6 | — | Service |
| SeatRaise | `areka` の `seat_raise.rs` | 1 回で手前に出す | 2.1–2.3 | WindowBandQueue (P0) | Service |
| CliWords | `cli/` | 2 語を読む | 5.9 | GuardWords (P0) | Service |
| UserGuide | 文書 7 つ | 説明 | 9.1–9.8 | — | — |

### areka-session: `boot_guard/`

#### GuardName

```rust
/// 綴りの違いを揃えたパス（在らない所も扱う）。
pub fn settle(path: &Path) -> PathBuf;
pub(crate) struct GuardNames { pub mutex: String, pub pipe: String }
/// 純粋。`settled` は settle の答え。
pub(crate) fn guard_names(sid: &str, session_id: u32, settled: &Path) -> GuardNames;
```

- `settle` の手順: 絶対にする → 在るいちばん深い親を `std::fs::canonicalize` し、残りの部品をつなぐ → 頭の `\\?\` を外す（`\\?\UNC\` は `\\`）→ 末尾の区切りを外す。`canonicalize` に失敗した親は飛ばして 1 つ上を試し、全部失敗したら絶対にした綴りで続ける。普通のファイルでも通る（1.5）。
- 名前の材料は `<SID>` + 改行 + `settle` の答えの大文字と小文字をそろえた綴り。そろえ方は、`areka-user-data` の `within.rs` がフォルダを比べるときと同じで、1 字を 1 字の大文字へ替える（NTFS と同じ。`to_lowercase` は語末の Σ を別の字にするので使わない）。この手順も公開して呼ぶ。UTF-8 のバイト列を 64 ビットの FNV-1a（初期値 `0xcbf29ce484222325`・乗数 `0x100000001b3`）に掛け、16 桁の小文字の 16 進で書く。`std` の `DefaultHasher` は版で変わりうるので使わない。検算の値: `foobar` → `85944171f73967e8`。
- ミューテックス: `Local\areka-boot-guard-<16 桁>`。パイプ: `\\.\pipe\areka-boot-request-<ログオンの画面の番号>-<16 桁>`。パイプの名前は PC 全体で 1 つなので、画面の番号を入れる。**この 2 つの名前は、頼みの版が上がっても変えない**。変えると、版の違う areka が互いを見つけられずに 2 つ立つ。
- パスを揃える手順は、着地した `msix-app-identity` の `within.rs` の `resolved` に在る。これを `areka-user-data` から公開し、`settle` はそれを呼んだ後に末尾の区切りを外す。`resolved` は、在るフォルダには末尾の区切りを付け、まだ無いフォルダには付けない見込みである（Linux で見た動き）。外さないと、初めての起動と次の起動で名前が違い、2 つ立つ。

#### GuardPolicy

```rust
/// `--option` の 2 語。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GuardWords { pub boot_unlock: bool, pub standalone: bool }

pub(crate) enum Plan {
    /// 調べない（readonly）。
    Skip,
    /// 取れなければ、送らずに起動する。
    TakeOrBoot,
    /// 取れなければ頼む。だめだったときに自分で起動するか。
    TakeOrAsk { boot_when_unanswered: bool },
}
pub(crate) fn plan_for(readonly: bool, words: GuardWords, has_payload: bool) -> Plan;

pub(crate) const CLOSING_LIMIT: Duration = Duration::from_secs(40);
pub(crate) const SILENT_LIMIT: Duration = Duration::from_secs(10);
pub(crate) const EXCHANGE_LIMIT: Duration = Duration::from_secs(2);
/// 列に入れた頼みを UI が取り出すのを待つ上限。
pub(crate) const PICKUP_LIMIT: Duration = Duration::from_millis(1500);
pub(crate) const RETRY_SLICE: Duration = Duration::from_millis(200);

/// 待つ上限の計算（時計は引数）。
pub(crate) struct Patience { started: Instant, last_closing: Option<Instant> }
impl Patience {
    pub fn new(started: Instant) -> Self;
    pub fn heard_closing(&mut self, now: Instant);
    pub fn deadline(&self) -> Instant;
}
```

`has_payload` は、`--ghost` の値・位置のゴースト・`--install` のどれかがあるとき真。`--random` と位置のバルーンは数えない（引き渡さない物なので、`bootunlock` だけなら自分で起動して効かせる）。

#### Wire（版 1）

すべてリトルエンディアン。

**頭（12 バイト・版が上がっても変えない）**

| 位置 | 長さ | 中身 |
|---|---|---|
| 0 | 4 | 目印 `ARKB` |
| 4 | 2 | 送り手の頼みの版（今は 1） |
| 6 | 2 | 種類 |
| 8 | 4 | 本文の長さ（バイト） |

| 種類 | 値 | 向き | 本文 |
|---|---|---|---|
| `Request` | `0x0001` | 2 つ目 → 1 つ目 | 下の形 |
| `Accepted` | `0x0101` | 1 つ目 → 2 つ目 | 無し |
| `Closing` | `0x0102` | 同上 | 無し |
| `VersionMismatch` | `0x0103` | 同上 | 無し（頭の版が 1 つ目の版） |
| `TooLong` | `0x0104` | 同上 | 無し |
| `Malformed` | `0x0105` | 同上 | 無し |
| `NotPicked` | `0x0106` | 同上 | 無し（UI が取り出さないので、列から外した） |

**頼みの本文（上限 1 MiB = 1,048,576 バイト）**

| 順 | 形 | 中身 |
|---|---|---|
| 1 | 16 バイト | 頼みの番号: プロセスの番号（u32）・0（u32）・1970 年からのナノ秒の下 64 ビット |
| 2 | u32 | 旗: 1＝`callghost`・2＝`deletesource`。ほかの旗が立っていれば読めない形とする |
| 3 | u8 | ゴーストの指定: 0＝無し・1＝名前・2＝絶対パス。1 と 2 は続けて文字列 |
| 4 | u32 と、その数の文字列 | NAR の絶対パス（書いた順） |

文字列は「UTF-16 の単位の数（u32）」＋単位の列。Windows のパスを失わずに運ぶため UTF-16 にする。解くときは、数を信じて先に領域を取らず、残りの長さと比べてから読む。最後に余りがあれば読めない形とする。Windows のコマンドラインは 32,767 文字までなので、ふつうの頼みは 100 KB ほどに収まる。上限を超えるのは、長い今のフォルダから相対パスの NAR をとても多く渡したときだけ。

```rust
pub struct RequestId([u8; 16]);
pub enum GhostPoint { Name(String), Path(PathBuf) }
pub struct BootAsk {
    pub id: RequestId,
    pub ghost: Option<GhostPoint>,
    pub archives: Vec<PathBuf>,
    pub call_ghost: bool,
    pub delete_source: bool,
}
pub(crate) enum AnswerWord { Accepted, Closing, VersionMismatch, TooLong, Malformed, NotPicked }
/// 頭つきの全体。本文が上限を超えれば長さを返す。
pub(crate) fn encode(ask: &BootAsk) -> Result<Vec<u8>, usize>;
pub(crate) fn read_head(bytes: [u8; 12]) -> Option<Head>;
pub(crate) fn decode(body: &[u8]) -> Result<BootAsk, &'static str>;
```

2 つ目は、知らない種類の答えと目印の違う答えを「版が合わない」と読む。

#### Inbox

```rust
pub(crate) enum Phase { Open, Closing, Shut }
/// 受け口のスレッドと UI のスレッドが Arc で共有する。中身は 1 つの Mutex。
pub struct Inbox { /* phase, ui_started: bool, queue: VecDeque<BootAsk>, seen: VecDeque<RequestId> と Condvar */ }
pub(crate) enum Offer { Queued, AlreadyQueued, Closing }
pub(crate) enum Pickup { Picked, Closing, NotPicked }
impl Inbox {
    pub(crate) fn offer(&self, ask: BootAsk) -> Offer;
    /// `offer` の後に受け口のスレッドが呼ぶ。`ui_started` が偽ならすぐ `Picked`。
    pub(crate) fn wait_picked(&self, id: RequestId, limit: Duration) -> Pickup;
    pub fn is_closing(&self) -> bool;
    /// 閉じるときは、列に残っていた頼みを番号の覚えごと外して返す（呼び手が記録する）。Shut の後は何もしない。
    #[must_use]
    pub fn set_closing(&self, closing: bool) -> Vec<BootAsk>;
    /// 閉じ切る。残っていた頼みの扱いは `set_closing(true)` と同じ。
    #[must_use]
    pub fn shut(&self) -> Vec<BootAsk>;
    /// UI が扱うために取り出す。
    pub fn take_all(&self) -> Vec<BootAsk>;
    /// 取り出した後、扱わずに捨てた頼みの番号を忘れる。
    pub fn forget(&self, id: RequestId);
}
```

- `Shut` のときも `Closing` と答える。`is_closing` は `Closing` と `Shut` の両方で真。
- `offer` は 1 回の錠の中で、番号が覚えの中に在るか → 閉じているか → 列へ足す、の順に見る。覚えた番号は、閉じた後でも「受け取った」と答える。覚えるのは新しい方から 64 件。扱わずに捨てた頼みの番号は覚えから外すので、送り直しには「終わる途中」と答え、2 つ目は空くのを待って自分で起動する。
- 足したら錠を放してから `TickWaker::new().wake()` を呼ぶ。`WinApp` を作る前に呼んでも害が無いことは、同じ形の MCP の口が示している。
- `take_all`・`set_closing`・`shut` は `Condvar` で受け口を起こす。`ui_started` を立てるのは `take_all` だけ。`wait_picked` は、列に在れば待ち、列に無くて番号を覚えていれば `Picked`、覚えていなければ `Closing`（閉じるときに外された）と答える。`wait_picked` の判定（列に残っているか）と取り外しは 1 回の錠の中で行うので、UI が取り出した頼みに `NotPicked` を答えることも、外した頼みを UI が扱うことも無い。`AlreadyQueued` のときも、まだ列に在れば同じに待つ。
- 錠を持ったまま倒れたスレッドが居ても、欄は代入だけなので読み続ける。

#### Door

```rust
pub(crate) trait Connection {
    fn read_exact(&mut self, buf: &mut [u8], deadline: Instant) -> Result<(), ConnError>;
    fn write_all(&mut self, bytes: &[u8], deadline: Instant) -> Result<(), ConnError>;
    fn peer_connected(&mut self) -> bool;
    /// 相手が閉じるか期限まで待ち、待ちが終わった理由を返す。閉じたときは `Broken`。
    fn wait_peer_close(&mut self, deadline: Instant) -> ConnError;
}
pub(crate) enum ConnError { TimedOut, Stopped, Broken(u32) }
/// 1 接続を扱い、記録を残す。
pub(crate) fn serve_connection(conn: &mut impl Connection, inbox: &Inbox, log: &mut DoorLog, now: Instant);
```

スレッドの本体は「接続を待つ → `serve_connection` → 切る」をくり返す。同時に扱う接続は 1 本だけで、その間の 2 つ目は `ERROR_PIPE_BUSY` を受けて「答えなし」として次の回に送り直す。接続を待つこと自体が 5 回続けて失敗したら、error `boot_door_stopped` を 1 件残してスレッドを終える。areka は動き続ける。

#### EnterLoop

```rust
pub(crate) enum Take { Taken, Held, Denied, Unusable { call: &'static str, code: u32 } }
pub(crate) enum Exchange {
    Accepted,
    Closing,
    /// 答えが無い。`sent` は頼みを送り終えた後か。
    Silent { sent: bool, why: SilentWhy },
    Refused(RefusedWhy),
}
pub enum SilentWhy { NoDoor, Busy, Denied, TimedOut, NotPicked, Broken(u32) }
pub enum RefusedWhy { TooLong { bytes: usize }, Malformed, Version { theirs: Option<u16> } }

/// OS と時計の口（本番は win32.rs・テストは台本どおりに答える偽物）。
pub(crate) trait EntryPorts {
    fn now(&self) -> Instant;
    /// 空くのを `wait` まで待つ。開けないとき（Denied）も `wait` だけ待ってから返す。
    fn try_take(&mut self, wait: Duration) -> Take;
    fn exchange(&mut self, frame: &[u8], yield_foreground: bool, deadline: Instant) -> Exchange;
}

pub enum GaveUpWhy { Silent(SilentWhy), StillClosing, Refused(RefusedWhy) }
pub enum Verdict {
    /// 見張りを持って起動する。
    Guarded,
    /// 見張りなしで起動する。
    Unguarded(UnguardedWhy),
    HandedOver,
    GaveUp { why: GaveUpWhy, maybe_accepted: bool },
}
pub enum UnguardedWhy { ReadOnly, AskedByOption, Unusable, Unanswered { why: GaveUpWhy, maybe_accepted: bool } }
pub(crate) fn run(plan: Plan, ask: &BootAsk, ports: &mut impl EntryPorts) -> Verdict;
```

- `Denied`（`ERROR_ACCESS_DENIED`）は `Held` と同じに扱う（7.1 の後半）。`WAIT_ABANDONED` は `Taken`（1.6）。待つ間に `Unusable` になったら、見張りなしで起動する。
- **「受け取られたかもしれない」**: 頼みを送り終えたのに答えが読めなければ `maybe_accepted` を立てる。後の回で `Closing` か `NotPicked` が返れば下ろす。`NotPicked` は列から外した後の答えなので、頼みは残っていない。待ちの計算では「答えなし」に数える（6.3）。番号を覚えていれば `Accepted` が返るはずなので、`Closing` は「受け取っていない」と同じ意味になる。
- **5.4 で自分で起動するとき**: 引き渡せたかは「`Accepted` を読んだか」だけで決める。`maybe_accepted` が立ったまま期限が来ても自分で起動し、warn に `maybe_accepted=true` を残す。起きうるのは、受け口が「相手がつながっているか」を見てから答えを書くまでの間に受け口のスレッドが止まるか、答えを書いた直後につながりが切れ、そのまま期限が来たときだけ。そのときは同じ NAR が 2 回入る（2 回目は上書き）。頼みが失われるより軽い。

#### BootGuardOs（`win32.rs`）
- 自分の SID: `OpenProcessToken` → `GetTokenInformation(TokenUser)` → `ConvertSidToStringSidW`。画面の番号: `ProcessIdToSessionId`。管理者か: `GetTokenInformation(TokenElevation)`。SID か番号が取れなければ `Unusable`。
- ミューテックス: `CreateMutexW` で開き、`WaitForSingleObject` で取る。持ち主はスレッドなので、取っ手は `Send` にしない。放すのも `main` のスレッド。`Held` の間は開いた取っ手を持ち続けて待つ。`Denied` は開くことからやり直す。
- パイプの側（1 つ目）: `CreateNamedPipeW` に `PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED`、`PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_REJECT_REMOTE_CLIENTS`、数の上限 1。どの入出力も、イベントと「止める」のイベントを `WaitForMultipleObjects` で一緒に待ち、期限が来れば `CancelIoEx` して `GetOverlappedResult` で終わりを受けてから、バッファを放す。
- 権限の記述子: `D:P(A;;GA;;;<自分の SID>)`。管理者として動くときは `S:(ML;;NW;;;HI)` を足し、ふつうの権限からの書き込みを断る。足した記述子で作れなければ、口を開けずに 7.2 とする。
- パイプの側（2 つ目）: `CreateFileW` に `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` を付け、相手に自分の権限を使わせない。頼みに NAR があるときだけ、送る前に `GetNamedPipeServerProcessId` の番号へ `AllowSetForegroundWindow` を呼ぶ。失敗は debug に残すだけ。
- `unsafe` はこのファイルだけに置く。

#### BootGuard（`mod.rs`）

```rust
pub struct BootGuard { /* ミューテックス・箱・受け口のスレッドの取っ手 */ }
impl BootGuard {
    /// 受け口のスレッドを起こす。2 秒まで作り直しても開けなければ error `boot_door_unavailable` を残し、見張りは持ち続ける。
    pub fn open_door(&mut self);
    pub fn inbox(&self) -> &Arc<Inbox>;
    /// 箱を閉じ切る → 受け口を止める → ミューテックスを放す。残っていた頼みを返す。
    pub fn release(self) -> Vec<BootAsk>;
}
/// `main` からの 1 回。`profile_dir` は `default_app_profile_dir()`（readonly では何も作られない）。
pub fn enter(readonly: bool, words: GuardWords, profile_dir: &Path, ask: &BootAsk)
    -> (Verdict, Option<BootGuard>);
```

### areka-session: `boot_handoff.rs`

```rust
/// World に置く箱（見張りを持つ areka だけ）。
#[derive(Resource, Clone)]
pub struct BootDoor(pub Arc<Inbox>);
/// 終わりが始まっているかを箱へ写す。箱が無ければ何もしない。
pub fn sync_door(world: &World);

pub enum GhostServed {
    /// もう動いていて見えている。呼び手がこの席を手前に出す。
    Running(GhostSeatId),
    /// 交代モードで隠れていたので、表示の切り替えを頼んだ。
    DisplaySwitched(GhostSeatId),
    /// 呼び出しを受け付けた。
    Called { folder: String },
    NotServed { reason: &'static str },
}
/// 今は呼べないが、待てば呼べる（呼び出しの控えが在る・ゴーストの切り替えか見た目の切り替えか再読み込みの途中）。記録は残さない。
pub fn call_blocked(world: &World) -> bool;
pub fn serve_ghost_point(world: &mut World, point: &GhostPoint) -> GhostServed;
```

- `seat_closing::whole_app_ending(world)` は、`refusal_all` が在るか（`FirstExit` を置いた後もここに入る）、席が 1 つ以上あって全部が止まりかけのとき真。起動の途中（席が 0）は偽。席が 0 で `refusal_all` も無いとき、`sync_door` は「終わる途中」の箱を「受ける」へ戻さない（最後の席を外してから `quit_app` までの間に開かないようにする）。
- `SteadySeat` は席の entity に付ける印。`ghost_switch_notice::on_notice` の `Steady` の腕で付け、その席でゴーストを起こし直すとき（切り替え・再読み込み）に外す。上の層へ渡す知らせは足さない。付けたときに `TickWaker` で次の刻みを起こす。
- `ghost_seats::front_seat(world)` は、交代モードが入なら表示中の席だけ、切なら最も先に起きた席。どちらも止まりかけを除く。交代モードで表示中の席が止まりかけなら `None` を返し、進め役は次のゴーストが表示されるまで待つ。今の `orderless_target_seat` は変えない。
- `serve_ghost_point` の順:
  1. `Path`: 2 つ目の側で `settle` した値が届く。受け取った側はディスクで直さず、動いている席の `ghost_dir` と比べる（大文字と小文字を区別しない）。同じならその席。置き場の外から位置の引数で起こしたゴーストも、ここで見つかる。違えば、並びのゴーストそれぞれのフォルダと比べる（別の場所を登録したゴーストと、フォルダがジャンクションのゴーストは、親が置き場でない）。それも違えば、親が `ghost_stores()` のどれかと同じときだけ、フォルダ名で並びから探す。利用者ごとの置き場へ写したゴーストも、元の置き場のパスで見つかる。
  2. `Name`: 起動の `--ghost` と同じく `resolve_switch_target(並び, GhostSpec::Name)` で探す。特別な名前は読まない（3.4）。`ghost-uuid` が着地すれば、同じ関数の中で UUID も読まれる。
  3. 見つかったフォルダ名が `seat_running` に在れば、動いている席として扱う。止まりかけなら `NotServed("closing")`。交代モードで隠れていれば `handover::to_running` で切り替えを頼み、断られたら理由を返す。
  4. 動いていなければ、`front_seat` から `request_ghost_call` を `GhostSpec::Folder`・`raise_event: true`・`ChangeOrigin::Manual` で呼ぶ。`Accepted`・`Booted` は `Called`、ほかは理由つきの `NotServed`。
- 呼び出しを受け付けた後の取りやめ（利用者の中断など）は、今の `ghost_call_progress` の記録に任せる。

### areka-session: `alert.rs`（UnansweredAlert）

```rust
AlertScene::BootUnanswered { profile_dir: PathBuf, reason: String, maybe_accepted: bool }
```

題名は今の「areka を起動できません」。本文:

```text
もう動いている areka が答えないので、起動をやめました。
記憶の置き場: <パス>
理由: <理由>
直し方: 動いている areka を終了してから、もう 1 度起動してください。見つからないときは、タスク マネージャーで、コマンド ラインに --mcp-bridge の付いていない areka.exe を終了してください。
```

`--mcp-bridge` の付いた行は、Claude Desktop が動かしている中継である。見分ける手順は、マニュアルの `usage.md` に在る。

`maybe_accepted` が真なら、理由の次に「渡した頼みは、動いている areka が後で扱うかもしれません。」を足す。

理由の値（`GaveUpWhy`）から文を作る純粋な関数は `alert.rs` に置く。

| 理由の元 | 理由の文 |
|---|---|
| 答えなし・口が無い | 10 秒待っても、動いている areka から答えがありませんでした。 |
| `NotPicked` | 動いている areka が固まっていて、頼みを受け取れません。 |
| `Denied` | 動いている areka につなげません。管理者として起動した areka が動いているかもしれません。 |
| `StillClosing` | 動いている areka が、40 秒待っても終わりませんでした。 |
| `TooLong` | 渡す頼みが長すぎます（1 MiB まで）。--install の NAR を減らしてください。 |
| `Malformed` | 動いている areka が、頼みを読めませんでした。 |
| `Version` | 動いている areka と版が違うので、頼みを渡せませんでした。 |

出し方は今の `alert::raise(&scene, alert::suppressed())`。`AREKA_NO_ALERT` と `AREKA_APP_SMOKE_EXIT_MS` のどちらかが立てば、画面を出さず記録だけになる。どちらでも終了コードは 1。`AREKA_APP_SMOKE_EXIT_MS` は 2 つ目の待ちを短くしない（計時は `WinApp` の上で動くため）。

### areka: `boot_handoff/`

#### AskBuilder（`ask.rs`）

```rust
// install/startup.rs に置く（`install` は `boot_handoff` を知らない）。絶対に直した NAR と 2 つの語を借りるだけ。
pub(crate) struct InstallRequest<'a> { pub archives: &'a [PathBuf], pub call_ghost: bool, pub delete_source: bool }
// ask.rs
pub(crate) fn build_ask(opts: &StartupOptions, install: InstallRequest<'_>, id: RequestId) -> BootAsk;
/// 引き渡しで使わない指定の名前（3.8）。
pub(crate) fn unused_names(opts: &StartupOptions) -> Vec<&'static str>;
```

- `--ghost` の値は、`Path::is_absolute` が真なら `Path`、ほかは `Name`。値は `cli::parse` が読み終えた物をそのまま使う。
- 位置のゴーストはいつも `Path`。`std::path::absolute` で直し、直せなければ warn を残して書いた綴りのまま渡す（`--install` と同じ）。
- NAR は `StartupInstall` が絶対に直した列を借りる（`StartupInstall::request(&self) -> InstallRequest<'_>`）。
- 使わない指定は `positional_balloon`・`random`・`sstp-listen`・`nobootcheck`・`dontloadmodule`・`test-extra-ghost`。引き渡したときだけ info `boot_request_unused_options` に残す。
- `StartupInstall::handed_over(&mut self)` は `pending` を落とす。引き渡せたときだけ呼ぶので、`Drop` の warn `startup_install_not_submitted` は出ない。引き渡せずに終わるときは呼ばず、今の warn が残る。実際に入れていないので正しい記録になる。

#### HandoffMain（`mod.rs`）と ProcessHold（`hold.rs`）

```rust
pub(crate) enum Entered { Boot(ProcessHold), Leave(Leave) }
pub(crate) fn enter(opts: &StartupOptions, install: &mut StartupInstall) -> Entered;   // mod.rs
impl Leave {
    /// 引き渡せたら記録して Ok（終了コード 0）、だめなら記録と告知の後に E_FAIL（終了コード 1）。
    pub fn finish(self) -> windows_core::Result<()>;
}

pub(crate) struct ProcessHold { mcp: Option<McpServer>, guard: Option<BootGuard> }
impl ProcessHold {
    pub fn open_door(&mut self);
    pub fn keep_mcp(&mut self, mcp: Option<McpServer>);
    pub fn door(&self) -> Option<BootDoor>;
    pub fn let_go(&mut self);
    /// 書き終わりを待ちきれなかったとき。見張りと受け口を OS に任せて残す。
    pub fn keep_until_exit(&mut self);
}
```

`keep_until_exit` は `std::mem::forget` で取っ手を残す。受け口はプロセスの終わりまで「終わる途中」と答え続ける。見張りなしの areka では、どの関数も MCP だけを扱う。

#### HandoffDesk（`desk.rs`）

```rust
pub(crate) struct HandoffDesk {
    works: VecDeque<Work>,
    raises: Vec<RaiseWait>,
    next_ticket: u32,
}
struct Work { ask: BootAsk, stage: Stage }
enum Stage { Fresh, Installing { ticket: u32 }, Ghost { call: Option<String>, until: Instant, running: Option<GhostSeatId> } }
// `id` は頼みの番号（後から残す記録に使う）。
enum RaiseWait { All { id: RequestId, until: Instant }, Folder { id: RequestId, folder: String, until: Instant } }
```

- 系 `run` は `Input` の段で `dispatch_pointer_events` と `install::desk::drain` の後に走る（同じ刻みで届いた `OrderEnds` を見るため）。順は、`sync_door` → 終わりが始まっていれば残りを全部記録して捨てる → 新しい頼みを取り出す → 頼みごとに `raise_all` → 先頭の `Work` を進める → `raises` を見る。1 刻みに進めるのは、待ちに当たるまで。
- **NAR**: 窓口が空いていれば（印 `areka_interface::marks::is_busy(world, BUSY_INSTALL)` が偽。`install::desk::is_busy` はテスト専用なので使わない）、全部の NAR を 1 つの `InstallOrder` で出す。`seat` は `front_seat`、`origin` は `Handoff { ticket, delete_source }`。受付に断られたら warn を残してゴーストの段へ進む。
- **NAR の後**: ゴーストの指定が在ればそれを扱い、`callghost` は使わない。指定が無く `callghost` が在れば、`judge_call_ghost` で最後に入ったゴーストを選び、`startup_call::call_installed(world, front_seat, folder)` で呼ぶ（`OnGhostCalling` なし・もう動いていれば呼ばない）。`boot_target` に渡すのはゴーストの指定の有無だけで、`--random` は数えない。
- **`DisplaySwitched` の後**: 切り替わって見えた窓も、ほかのアプリの後ろに出る（2027-01-02 の実機）。`Called` と同じ `RaiseWait::Folder` を積み、見えた刻みに 1 回手前へ出す（3.3）。
- **`Called` の後**: 起こしたゴーストの窓は、裏のプロセスが開くので、ほかのアプリの後ろに出る見込みである（W7）。`RaiseWait::Folder` を積み、その席に見えている窓ができた刻みに 1 回手前へ出す。上限は 60 秒。`Running` は、その場でその席を手前に出す。見えている窓が 0 枚（起動の途中など）なら、同じ `RaiseWait::Folder` を積む（3.3）。待ちはゴースト 1 体に 1 つで、同じゴーストの頼みがまた届けば置き換え、その場で 1 枚でも出せれば消す。
- **見えている窓が 0 枚のとき**（起動の直後）: `RaiseWait::All` を積み、1 枚でも見えた刻みに出す。上限は 10 秒。台本で全部隠れていれば、期限で debug を残して終わる（2.3）。待ちは 1 つだけで、次の頼みが届けば置き換えるか消す。この 2 つの待ちは刻みを起こさない。窓が出るときには刻みが必ず回るため。
- **2 件続けてゴーストを呼ぶとき**: 前の呼び出しが台詞の切れ目を待っている間と、呼び手のゴーストが切り替えの途中の間は、先頭の `Work` を待たせ、空いてから呼ぶ。先頭の席に `SteadySeat` が付くのを待つ間と、`front_seat` が `None` の間も同じ。この 4 つの待ちを合わせた上限は `Stage::Ghost` に入ってから 60 秒で、過ぎれば 3.7 の「呼べない」として warn を残し、次へ進む。`callghost` のゴーストも同じ。今の入口は断るたびに warn を出すので、呼ぶ前に `boot_handoff::call_blocked` で見る。待つ間も、後から届いた頼みで窓を手前に出すことは止めない。
- 片付け `discard_for_exit` は、知らせ `LayerNotice::ExitStarted` の受け手で行う（`exit_wait::begin_close` が送り、受け手が処理し終えてから戻る）。ふつうの終了と OS のセッションの終了の両方で、`Inbox::shut` と残りの記録が行われる。

#### InstallTicket（`install/`）

```rust
pub(crate) enum InstallOrigin {
    /* 今の 5 つ */
    /// ほかの areka からの引き渡し。`ticket` で終わりの結果を受け取る。
    Handoff { ticket: u32, delete_source: bool },
}
DeskAsk::OrderEnds { ticket: u32, ends: Vec<ArchiveEnd> }   // OrderDone の直前に送る

pub(crate) enum TicketState { Waiting, Finished(Vec<ArchiveEnd>), Lost }
/// 終わっていれば結果を取り出す。
pub(crate) fn ticket_state(world: &mut World, ticket: u32) -> TicketState;
```

- `worker.rs` は `run_order` の後、出どころが `Handoff` のときだけ、`delete_source` なら `delete_sources(origin, &sources_to_delete(…))` を呼び（書庫ごとの結果は使わない）、`OrderEnds` を送る。ほかの出どころでは何も増えない。`OrderDone` の形も変えない。
- `ticket_state` は、預かった結果が在る → `Finished`、列か扱っている最中に同じ札が在る → `Waiting`、どちらでもない → `Lost`。スレッドが倒れたとき・席が降りて捨てられたときの両方が、捨てる側に手を入れずに `Lost` になる。
- `sources_to_delete` は、一部だけ入ったパッケージを `InitialInstall` のときだけ消す。`Handoff` は `StartupArgs` と同じ側（全部入ったときだけ消す）になるので、条件は変えない（4.4 の「起動の途中と同じ決まり」）。`ends` を読むのは `judge_call_ghost`・`sources_to_delete` と、記録の語を作る今の `end_word`（`install/startup.rs`・記録 `boot_request_install_done` で使う）だけで、どれも `ArchiveEnd::Package` を扱う。進め役は種類で分けない。
- `decide_call_ghost` は、純粋な `judge_call_ghost(&CallGhostFacts) -> CallGhost` と記録に分ける。起動の途中の道は今の名前と記録のまま。

#### SeatRaise（`seat_raise.rs`）

```rust
/// 席の列の見えている窓を集める（`WindowHidden` と、OS で見えていない窓を除く）。
pub(crate) fn visible_windows(world: &World, seats: &[GhostSeatId], shown: impl Fn(*mut c_void) -> bool) -> Vec<Entity>;
/// 全部の席の窓を 1 つの指令で積む。積んだ枚数を返す。
pub(crate) fn raise_all(world: &mut World) -> usize;
pub(crate) fn raise_seat(world: &mut World, seat: GhostSeatId) -> usize;
```

- `BandOp::Raise` は、渡した窓を今の奥の窓から順に当てるので、1 つの指令にまとめれば全体の並びが残る。席ごとに積むと、起きた順に並び替わる（2.2 に反する）。
- 名指しのゴーストは、`raise_all` の後に `raise_seat` を積む。同じ刻みに積んだ指令は、積んだ順に当てられる。
- 「見えている窓が無い」の記録は、呼び手ごとに残す。トレイの左クリックの記録 `tray_icon_click_ignored` は、今の所から今と同じに出る。

### CliWords
`parse.rs` の `"nobootcheck" | "dontloadmodule" | …` の枝に 2 語を足し、`options.guard` に入れて `effective` に載せる。`WordNoop` は `layered`・`region`・`dpiaware` のために残す。`BootRequest` は変えないので、`parse_readonly_tests.rs` はそのまま通る。`--offline-dump` と一緒なら、今の決まりで無視の側へ移る。

### UserGuide

| 文書 | 変えること | Req |
|---|---|---|
| `dist/README.txt` 「■ 起動」 | 動いているときにもう 1 度起こすと、2 つ目は立たず、動いているゴーストが手前に出る。答えないときは知らせの画面が出る。記憶の置き場が違う areka（zip 版と winget 版など）は同時に立つ | 9.1, 9.5 |
| 同「■ 起動オプション」と `book/src/options.md` の「受け取るだけで効かない・まだ扱わない」 | `bootunlock`・`standalone` を効く起動オプションに足し、`options.md` の「受け取るだけの語」から外す。2 つ立てると同じ記憶を書き合い、後に書いた方が残ること | 9.2 |
| `dist/README.txt` と `options.md` の `--ghost`・位置の引数・`--install`・`callghost`・`deletesource` | 動いているときは、動いている areka が呼ぶ・入れる。`--random` と位置のバルーンは使われない | 9.3 |
| `options.md`「起動の前に入れる」 | 動いている areka に任せること・SSP には任せないことを書く。`callghost` を使わない条件は今の文のままとし、動いているときは `--random` を数えないことを足す。`initial_install.nar` は、自分で起動した areka だけが入れる（引き渡して終わる 2 つ目は触らない。`standalone` などで自分で起動した 2 つ目は、今までどおり入れる） | 9.3 |
| `options.md`「何も書かずに起動する」 | 「動いている areka や SSP に起動を任せず、いつも自分で起動します」の文を、「ほかの areka が動いていても、確かめずに自分で起動する」に直す | 9.4 |
| `book/src/usage.md`「起動する」 | もう 1 度起こしたときの動きと、置き場が違えば同時に立つこと | 9.1, 9.5, 9.8 |
| `book/src/trouble.md`「「areka を起動できません」と出る」 | 表に、1 行目が「もう動いている areka が答えないので、起動をやめました。」の行と直し方を足す | 9.8 |
| `doc/settings-map.md` 7.5 | 2 語を「1 回の起動だけの操作」の行へ移す | 9.6 |
| `doc/compat-architecture.md` | 4 行を足す: 警告を出さない・見張る単位・片方だけの語・`--random` を引き渡さない。理由も書く | 9.7 |
| `.kiro/steering/structure.md` | Session Crate に `boot_guard/`・`boot_handoff.rs`、本体に `boot_handoff/`・`seat_raise.rs` | — |

細かい決まりはマニュアルに在るので、そこへ書く（9.8）。マニュアルの新しい動きには、`book/AUTHORING.md` の「版の印」のとおり、次に出す予定の版の印（今の予定なら **【0.4.5 から】**）を付ける。

### 測りの道具
`invoke-perf-run.ps1` と `invoke-followup-checks.ps1` は、`AREKA_PROFILE_DIR` が無ければ実行ファイルの隣の置き場を使う。開発者が同じ実行ファイルの areka を開いたまま測ると、測る areka が立たなくなるので、起動の引数の末尾に `--option bootunlock,standalone` を足し、`run-meta.txt` の `command_line` にも載せる。空いていれば見張りを取るので、ふつうの測りの条件は変わらない。

## Error Handling

| 失敗 | 扱い | 利用者に見える物 |
|---|---|---|
| ミューテックス・SID・画面の番号を使えない | error `boot_guard_unusable`・見張りなしで起動 | 無し |
| 見張りは在るが開けない | 1 つ目が居ると数える | 答えが無ければ 6.5 の告知 |
| パイプを作れない | error `boot_door_unavailable`・起動を続ける | 後の 2 つ目が 10 秒後に告知を出す |
| 待っても答えない・版が違う・長すぎる | error `boot_guard_gave_up`・終了コード 1 | 6.5 の告知 |
| 同（`bootunlock` だけ） | warn `boot_guard_shared_profile`・自分で起動 | 無し |
| おかしな頼み・止まる相手 | warn・捨てて次を待つ | 無し |
| ゴーストを呼べない | warn・ほかのゴーストは手前に出ている | 無し |
| 引き渡された NAR を入れられない | 今の失敗のイベントと記録 | 今と同じ |
| 書き終わりを待ちきれない | 見張りを放さない | 次の起動が最長 40 秒待つ |

### 記録

| event | レベル | 出す側 | 欄 | Req |
|---|---|---|---|---|
| `boot_guard_checked` | info（`unusable` は別の error が続く） | 起動ごとに 1 件 | `result`（`taken`／`running`／`skipped`／`unusable`）・`profile` | 8.1 |
| `boot_guard_waited` | info | 待った後に取れた | `ms`・`closing_answers` | 6.4 |
| `boot_guard_shared_profile` | warn | 見張りなしで起動（readonly を除く） | `reason`・`maybe_accepted`・`profile` | 5.4, 5.8 |
| `boot_request_handed_over` | info | 2 つ目 | `ghost`・`archives`・`call_ghost`・`delete_source`・`ms` | 8.2 |
| `boot_guard_gave_up` | error | 2 つ目 | `reason`・頼みの中身・`ms`・`maybe_accepted` | 6.5, 8.2 |
| `boot_request_received` | info | 受け口（`Accepted` を答えると決めたとき・番号ごとに 1 件） | 番号・頼みの中身 | 8.3 |
| `boot_request_not_picked` | 番号ごとの 1 回目は warn、後は debug | 受け口 | 番号・頼みの中身・`ms` | 6.3, 8.3 |
| `boot_request_closing` | 起動ごとの 1 回目は info、後は debug | 受け口 | 番号（版が違えば無し） | 8.3 |
| `boot_request_refused`・`boot_request_abandoned` | warn | 受け口 | `reason`・`bytes`・`version` | 7.4, 7.5 |
| `boot_request_raised` | info | 進め役 | `windows`・`named` | 8.3 |
| `boot_request_raise_expired` | debug | 進め役（窓が現れないまま待ちの期限が過ぎた） | `id`・`named` | 2.3 |
| `boot_request_ghost_served` | info（`NotServed` は warn） | 進め役 | `value`・`result`・`reason` | 3.7, 8.3 |
| `boot_request_install_done` | info（`Lost` と、受付に断られたとき は warn） | 進め役 | NAR ごとの終わり方の語 | 8.3 |
| `boot_request_callghost_skipped` | info | 進め役（`callghost` を使わなかった） | `id`・`reason`（`boot_target_given`・`no_ghost_installed`・`readonly`） | 4.5 |
| `boot_request_dropped` | warn | `sync_door`・進め役・`let_go` | `reason`・頼みの中身・どこまで扱ったか（`progress` = `not_taken`・`waiting`・`installing`・`waiting_ghost`） | 6.8 |
| `install_event_no_kanade` | warn | インストールの窓口 `send_held`（先頭の席に SHIORI の実行部が無く、切り替えや読み直しの途中でもないので、依頼をやめた） | 席・イベント | 4.7 |

2 つ目が書くのは、`log_file::start` を通るログのファイルだけ（8.4）。`readonly` の起動の記録は、今と同じくファイルに残らない。

## Security Considerations
- 頼みを送れるのは、同じ利用者の、同じか上の権限のプログラムだけ。遠くの PC からの接続は断る。同じ利用者のプログラムは今でも areka のファイルを書き換えられるので、新しくできることは増えない。
- 渡るのは名前・パス・2 つの旗だけで、実行する文や台本は受けない。NAR は今の利用条件の画面と検査を通る。
- パイプの名前を別のプログラムが先に取っていれば、`FILE_FLAG_FIRST_PIPE_INSTANCE` で作れず、7.2 になる。偽の受け口が「受け取った」と答えれば 2 つ目は終わってしまうが、見張りが空いていれば頼みを送らないので、1 つ目が動いている間だけの問題に収まる。

## 実機の測り

### 最初のタスク（ほかの実装より先）
束縛・`name.rs`・`wire.rs`・`win32.rs` と `examples/guard_facts.rs` を作る。道具は `hold`（見張りを取り、受け口を開けて待つ。`WinApp` は作らない）・`ask`（頼みを 1 回送って答えと時間を出す）・`crash`（取ってすぐ `abort`）・`name <パス>`（揃えたパスと名前を出す）の 4 つを持つ。`ask` には送ってすぐ閉じる形も付け、`hold` は相手がまだつながっているかを 1 行出す（W11）。道具は別のクレートとして組み立てられるので、4 つの動きだけを `#[doc(hidden)] pub mod facts` で外へ出す。`Connection`・`EntryPorts` と、その答えの型も、この段で `door.rs`・`enter.rs` に先に置く。2 つの端末から起こし、下の表の「先」の行を `verification/measure.md` に埋める。

### 仮の答えと、外れたら直す所

| 番号 | 測ること | いつ | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|---|---|
| W1 | `crash` の後、次が見張りを取れる。その直後にパイプも 2 秒以内に作れる | 先 | 取れる（`WAIT_ABANDONED`） | `win32.rs` のミューテックス。置き場の中の鍵ファイルを他者に開かせない形へ替える。`EntryPorts` の裏で済むが、1.7・8.4 の「何も書かない」に例外が要る | 変わらない |
| W2 | 短い名前・ジャンクション・`subst`・大文字小文字が同じ名前になる | 先 | なる | `name.rs` の `settle`。在る親のボリュームの番号とファイルの番号で比べる | 変わらない |
| W3 | 自分の SID だけのパイプに、同じ利用者のプロセスがつながる | 先 | つながる | 記述子の文字列 | 変わらない |
| W4 | 管理者とふつうの間。管理者が 1 つ目なら、パイプは `ERROR_ACCESS_DENIED`（2027-01-01 の測りで、見張りは開けて「ほかが持つ」になった。扱いは同じ）。ふつうが 1 つ目なら通る。`ML` の行を足した記述子で作れる | 先 | そのとおり | `ML` の行と、`Denied` の文。作れなければ `ML` を外し、受け口で相手の権限を見る | 変わらない |
| W5 | MSIX 版どうしで、ミューテックスとパイプが見える | 後 | 見える | パイプの名前。見えなければ 2 つ立つ形で残るので、開発者に報告する | 変わらない |
| W6 | 2 つ目を起こした後、最大化したほかのアプリより手前に出る。入力先は変わらない | 後 | 出る | `seat_raise.rs`。`AllowSetForegroundWindow` を NAR の無い頼みでも呼ぶ | 変わらない |
| W7 | 呼ばれたゴーストの新しい窓が、ほかのアプリの後ろに出る | 後 | 後ろに出るので、`RaiseWait::Folder` で出す | 自分で手前に出るなら、`Called` の後の `RaiseWait::Folder` だけを消す（`Running` と `DisplaySwitched` は使う） | 変わらない |
| W8 | 引き渡した NAR の利用条件の画面が、手前に見える | 後 | 見える | 前面の権利を譲る所 | 変わらない |
| W9 | 台詞の無い終了の指示から、見張りが空くまで | 後 | 1 秒より短い | `CLOSING_LIMIT`・`SILENT_LIMIT` の値。要件 6.3 の値なので開発者に聞く | 変わらない |
| W10 | `WinApp` の無いプロセスの受け口が答える | 先 | 答える | **下の段落** | **変わる** |
| W11 | 2 つ目が閉じた後、`PeekNamedPipe` が失敗を返す | 先 | 返す | `Connection::peer_connected`。`ReadFile` を 1 バイト、0 ミリ秒の上限で試す形に替える | 変わらない |
| W12 | 1 回のやり取りの時間（取り出しの待ちを除く） | 先 | 50 ミリ秒より短い | `EXCHANGE_LIMIT` | 変わらない |
| W13 | 本物の areka を 2 つ起こし、1 つ目が重い場面（大きな NAR の取り込み・ゴーストの起動と切り替え・右クリックメニューを開いたまま・窓をつかんで動かしている間）で、頼みが取り出されるまでの時間 | 後 | 1.5 秒より短い | `PICKUP_LIMIT` と `EXCHANGE_LIMIT`。10 秒より長く取り出されない場面が在れば、2 つ目が告知を出すので開発者に報告する | 変わらない |

W10 が外れたときは、実装を止めて開発者に報告する。替える形は次のとおり。受け口のスレッドが自分の message-only 窓とメッセージの回し手を持ち、2 つ目は `FindWindowExW` で探して `SendMessageTimeoutW`（`WM_COPYDATA`）で送る。答えは戻り値の語になる。替わるのは `win32.rs` のパイプの部分・`door.rs` の `Connection`・2 つ目の `exchange` で、送り手のプロセスの SID を受け口が比べる 1 段と、`sync_send_guard_test.rs` の許可表の行が増える。`policy.rs`・`wire.rs` の本文・`inbox.rs`・`enter.rs` の回し・World の側は変わらない。

10.4 の 5 項目は、W5〜W9・W13 と合わせて `verification/real-machine.md` に書く。

## Testing Strategy

どのテストも本物のプロセスを 2 つ起こさない（E2E の 1 本を除く）。時計は引数か偽の口で渡し、待たない。

### Unit Tests
- `name_tests`: 大文字小文字・末尾の区切り・`\\?\` 付き・ジャンクション・短い名前（作らないドライブでは飛ばす）が同じ名前。違う置き場・違う SID・違う画面の番号は違う名前。まだ無い置き場と普通のファイルで落ちない。まだ無い置き場の名前は、フォルダを作った後も同じ。大小だけが違う綴りは、語末の Σ を含んでも同じ名前。FNV-1a の検算の値（1.3・1.4・1.5）。
- `policy_tests`: 語 4 通り × 頼みの有無 × `readonly` の全部の組。期限: 答えなしで 10 秒、0〜39 秒の間「終わる途中」が続けば 40 秒、5 秒に最後の答えで 15 秒、35 秒に最後の答えで 40 秒（5.1〜5.7・6.3）。
- `wire_tests`: 書いて読み戻す（空・名前・パス・NAR 複数・対にならないサロゲート）。頭のバイト列を値で固定する。途中で切れた本文を全部の長さで読み、落ちずに断る。知らない旗・余り・大きすぎる数・上限ちょうどと 1 バイト超え（7.4・7.6）。
- `inbox_tests`: 同じ番号は 1 件だけ列に入り、どちらも受け取ったと答える。閉じた後は入らない。閉じる前に入って取り出されていない物は、`set_closing(true)` か `shut` の答えで出て、その後の `take_all` は空になる。`Shut` の後は開かない。2 本のスレッドから足す・閉じるを競わせ、列に入った数が、`take_all` と閉じる側が返した数の合計と一致する。UI が 1 度取り出した後は、取り出されない頼みが列と覚えから消えて `NotPicked` になり、同じ番号の送り直しを新しい頼みとして受ける。1 度も取り出していない間は待たない。待つ間に別れが始まれば `Closing`（6.1・6.2・6.3・6.8）。
- `door_tests`（偽の接続）: 6 つの答え。閉じている間（`Shut` も）は版が違っても `Closing`。捨てた頼みの送り直しは `Closing`。長すぎる頼みの本文を読まない。途中で切れる・止まる相手の後に、次の接続を扱う。送り終えて閉じた相手の頼みは列に入らない（6.2・7.4・7.5・7.6）。
- `enter_tests`（偽の口と時計）: 取れた・使えない・開けない・受け取った・終わる途中から空く・答えなしの期限・40 秒の期限・断り・答えを読めず 2 回目で受け取った・1 回 1.5 秒かかる `NotPicked` が続いて 10 秒で終わり、理由が `NotPicked`・`maybe_accepted` が偽のまま、の筋書き。`bootunlock` だけの引き渡せない道は自分で起動し、`maybe_accepted` が正しく立つ・下りる。どの筋書きも合計が 40 秒を超えない（1.1・1.6・5.4・6.3・6.4・6.5・7.1）。
- `ask_tests`: `--ghost` が位置の引数に勝つ・2 つ目の値を使わない・相対パス・UUID の形と `/` で始まる値が `Name` になる・使わない指定の名前（3.1・3.6・3.8・4.1・4.2）。
- `alert`: 7 つの理由の文と、抑えたときに画面を出さないこと。新しい `alert_boot_unanswered_tests.rs` に置く（6.5）。
- `cli`: 2 語が `guard` と `effective` に入る（5.9）。

### Integration Tests
- `win32_tests`: 1 つのプロセスの中の 2 本のスレッドで、`target\` の下の置き場の名前を使い、取る・取れない・放すと取れる・受け口との 1 往復・受け口を止めると 1 秒以内に終わる・放した直後に作り直せる（1.1・7.2・7.5）。
- `areka-session` の `boot_handoff_tests`: 並びのゴースト・動いているゴースト・置き場の外の動いているゴースト・写したゴーストの元のパス・交代モードで隠れた席・表示中の席が止まりかけのときは隠れた席を選ばない・止まりかけの席・見つからない名前・`random` という名前（3.2〜3.7）。`request_close` が最後の席を受け付けた呼び出しから戻った時点で、箱が閉じている。2 体のうち 1 体の終了では閉じない。1 体が別れの間にもう 1 体が `\-` で止まると閉じる。`request_close_all`・`begin_app_ending`・`write_failure::fatal` と、`quit_app` の後の `exit_wait::begin_close` も同じ（6.2）。`begin_close` は門が 1 つも無い World では何もしないので、テストは門を 1 つ登記する。
- `desk_tests`: 起動の前に届いた 2 件が届いた順に進む。定常の前は呼ばない。2 体目だけが先に定常に入っても呼ばず、先頭の席が入ってから呼ぶ。続けて届いた 2 つのゴーストが、どちらも順に呼ばれる。空かないまま・定常に入らないまま 60 秒が過ぎれば warn を残して次へ進む。頼みの無い引き渡しで kanade へ何も届かない（2.5・6.1）。終わりが始まると残りを中身つきで記録する。知らせ `ExitStarted` の受け手から、OS のセッションの終了でも同じ記録が出る（6.8）。
- `desk_install_tests`: NAR の後にゴースト。`callghost` とゴーストの指定が一緒なら使わない。`deletesource` で入った物だけが消える。スレッドが倒れても次の頼みへ進む。前の頼みの NAR が終わらなくても、次の頼みで窓が手前に出る（2.1・4.3〜4.7）。`bootghost` つきの書庫でも `bootghost` を使わない（4.9）。
- `seat_raise_tests`: 2 体の窓を互い違いに重ね、`raise_all` が指令を 1 つだけ積む。名指しは 2 つ目の指令になる。`WindowHidden` の窓を含まない（2.1〜2.3・3.3）。
- `hold_tests`: 放す順（MCP → 受け口 → ミューテックス）・2 回目は何もしない・残った頼みの記録（6.6〜6.8）。`keep_until_exit` の後は、同じ名前を取れない。降ろし中の席を打ち切ったときも `keep_until_exit` へ進む。
- `StartupInstall`: `handed_over` の後に落としても warn が 0 件。引き渡せなかったときは今の warn が 1 件（4.1・8.2）。
- `boot_guard_body_tests`: `main.rs` の本文で、早い戻り → `engage` → `check_user_root` → `boot_handoff::enter` → `log_file::start` → `resolve_boot` の順と、それぞれ 1 回だけの呼び出し。告知を出す 4 か所と `ReactorDesk` を止める所の前に `let_go` が在ること（1.7・1.8・6.7）。
- `exit_wait_tests` に、書き終えたら真・待ちきれなければ偽を足す（6.6）。

### 今あるテスト
中身を変えるのは、`parse_tests.rs`（2 語を何もしない語とした 3 か所と、記録の値の例 1 か所）と `mod_tests.rs`（`bootunlock` を `layered` に替える）だけ。`parse_readonly_tests.rs`・`readonly_body_tests.rs`・`icon_actions_tests.rs`・`startup_tests.rs`・`worker_tests.rs` は変えずに通す（10.1）。`ClosingWaits::wait` の答えを `#[must_use]` にしないので、今の呼び手はそのまま通る。

### E2E（`boot_handoff_real_run.rs`・1 本・10.3）
1. `target\` の下に、ゴースト 2 体の根と記憶の置き場を 1 つ作り、`RealRun` で 1 つ目を起こす。
2. 試験の窓を最大化して前へ出し、1 つ目の窓より手前に在ることを確かめる。
3. 同じ置き場と、別の空の根で、`--ghost <2 体目の名前>` を付けて 2 つ目を起こし、終わりを待つ。終了コード 0・窓の目印なし・`boot_request_handed_over` が 1 件。
4. 1 つ目の窓が試験の窓より手前に在る。MCP の `get_active_ghost_list` に 2 体目が並ぶ。

全体テストの並べ方は変えない。ほかの実機のテストは置き場が別なので、互いに当たらない。

## 実装の順
1. 最初の測り（束縛・`name.rs`・`wire.rs`・`win32.rs`・`guard_facts`）。W10 の結果で止まるか進むかを決める。
2. `boot_guard/` の残り（`policy`・`inbox`・`door`・`enter`・`mod`）。純粋な部分は 1 を待たずに並べて進められる。
3. 並べて進められる: `areka-session` の `boot_handoff.rs` と終わりの切り替え／`install/` の札／`seat_raise.rs`／`alert.rs`／`cli/`。
4. `areka` の `boot_handoff/` と `main.rs` の結線。
5. E2E・測りの道具・説明・実機の確かめ。

`start-menu-entry` の着地を待ってから始める（`main.rs`・`dist/README.txt`・マニュアル・`doc/settings-map.md`・`structure.md` が重なる）。`ghost-uuid` と、`main.rs` を触る `ghost-material-metadata`・`network-update-canon-order` とは同時に実装しない。後の 2 つは、起動の並びで見張りの前後に置き場へ書く物を足さないので、どちらが先でもよい。`ghost-uuid` も、どちらが先でも、上に書いた合わせ方で着地できる。

## 決めたことと残るリスク

### 議論で決めたこと（2026-12-23）
1. **固まった 1 つ目**: UI が頼みを取り出したのを見てから「受け取った」と答える。取り出されなければ「答えなし」に数え、10 秒で告知する。起動の途中だけは、すぐ答える。
2. **`--random` と `callghost` が一緒に渡されたとき**: 引き渡しでは `--random` を使わないので指定に数えず、`callghost` のゴーストを呼ぶ。
3. **書き終わりを待ちきれなかったとき**: 見張りを放さない。告知の画面が一緒に出ると、閉じるまで次の起動が待たされ、40 秒で 6.5 の告知が出ることがある。
4. **2 件続けて別のゴーストを頼んだとき**: 2 件目を 60 秒まで待たせ、順に呼ぶ。

### 残るリスク
- 起動の途中で固まった 1 つ目は、まだ UI が取り出しに来ていないので「受け取った」と答え、2 つ目は黙って終わる。
- `ondestroy-on-exit` が着地すると、`OnDestroy` に答えない SHIORI で終了が最大 60 秒延び、起こし直した areka が 40 秒で告知を出しうる。上限は要件の値なので、この spec では変えない。
- 見張りを持たない areka が残っている間に 1 つ目が終わると、次の areka は知らせずに立つ（要件の範囲外）。
- 大文字と小文字を区別する設定のフォルダに、綴りの大小だけが違う 2 つの置き場を作ると、同じ置き場と数える。
