# Design Document: makoto-dll-host

> 2026-12-23 に Linux の環境で、コードを読んで書いた。ビルド・テスト・実機の確認は 1 つもしていない。Windows でしか分からない値は「Windows で測る値」に仮の答えを置いた。
> コードは関数名・型名とファイルの場所で指す。調べた経緯と比べた案は `research.md` にある。

## Overview

**Purpose**: ゴーストの起動時に、ゴースト側とシェル側の MAKOTO/2.0 の DLL を見つけて補助のプロセスで動かし、SHIORI の台詞を表示の直前に通す。DLL の失敗や無応答は、元の台詞で進むことで吸収する。

**Users**: MAKOTO で口調やタグを書き換えるゴーストとシェルの利用者と作者が使う。後続の `makoto-reload-directives` は、ここで作る鎖の入れ物を使って付け外しを作る。

**Impact**: 今は `boot_wired`（`crates/areka-ghost/src/runtime.rs`）が渡す素通しの閉包を、鎖の入れ物を呼ぶ閉包に替える。SHIORI の見張り（`ShioriProbe`）は変えない。kanade には、片付けのときに溜まった通知を捨てるための口を 1 つ足す。終了の手順には、MAKOTO の待ちだけを切る手を足す。

### Goals
- DLL が 0 本のゴーストでは、台詞・プロセスの数・起動の手順を今と同じに保つ。
- 終わりに入ってから MAKOTO の応答を待つ時間を 1 秒までに抑え、SHIORI の終了と起動中の印に影響を与えない。
- 判断の分かれ目を、補助のプロセスを使わない決定論のテストで固定する。

### Non-Goals
- `\![load,makoto]`・`\![unload,makoto]`・`\![reload,makoto]`、シェルを切り替えた後の付け直し（`makoto-reload-directives`）。
- MAKOTO/1.0、SHIORI4 の口の MAKOTO、64 ビットの MAKOTO、`alias.txt` の `makoto,`。
- SHIORI の終わり方・上限・見張りの改善。

## Boundary Commitments

### This Spec Owns
- `descript.txt` の `makoto,` の読みと、使う DLL の決め方。
- MAKOTO/2.0 の要求の組み立てと応答の読み。
- MAKOTO の補助のプロセスの一生（起こす・待つ・外す・降ろす・終わらせる）と、DLL ごとの文字コードの状態。
- 鎖の入れ物 `MakotoHost` と、その入れ替えの口。
- 終わりに入ったときに MAKOTO の待ちを切る決まりと、その値。
- MAKOTO を待つ間に kanade の受信箱に溜まった通知を、片付けのときに捨てる決まり。
- 試験用の DLL `areka-shiori-makoto-testdll`。
- FMO の `modulestate` の MAKOTO の 2 語と、設定ファイルの鍵 `makoto` の登録（どちらも、相手の spec が先に着地していたときだけ。「ほかの spec との順」）。

### Out of Boundary
- SHIORI の見張り `ShioriProbe`・`ShioriCut`・`WaitBudget` の意味と実装。
- 補助のプロセスの exe（`areka-shiori-host`）、通信の書き方（`areka-shiori-host-ipc`）、`shiori3.rs`、`client.rs`。例外として、上限なしの指定で送信がすぐ失敗する不具合だけは `areka-shiori-host-ipc` で直した（「Modified Files」）。
- 入れ替えの口を呼ぶ側（台本の命令・MCP・シェルの切り替え）。
- `GhostBootOptions`、`boot_config.rs`、根の `Cargo.toml`、`MountModel`。

### Allowed Dependencies
- `areka-parsers`: `charset::decode`・`kv::parse_kv_lowercased`。
- `areka-shiori-client`: `Charset`・`CharsetNegotiator`・`CharsetPolicy`・`HelperSet`・`read_image_machine`・`spawn`・`ParentMessageWindow`・`HelperLifecycle`・`HelperTerminator`・`request_timeout_from_env`。
- `areka-actor::spawn_actor`、`areka-kanade` の `TranslateSeams`・`WaitBudget`・`IDLE_INTERVAL`・`HELPER_EXIT_GRACE`。
- 向きは `areka-parsers`・`areka-shiori-client` → `areka-ghost` → `areka-session`。`areka-kanade` は MAKOTO の型を知らない。
- 新しい外部の依存は無い。試験用の DLL は、ワークスペースに既にある `encoding_rs` と `windows-core` を引く。

### Revalidation Triggers
- `MakotoHost::swap`・`plan_side` の形が変わる（`makoto-reload-directives` が使う）。
- `launch_helper` の手順が変わる（SHIORI と MAKOTO の両方が通る）。
- `SESSION_END_SHIORI_LIMIT` か `EXIT_WAIT_LIMIT` が 1 秒以下に近づく（MAKOTO の猶予と競う）。
- `CharsetNegotiator` の採用の決まりが変わる。
- OS の終了の後始末（`end_session_from` と、本体の `end_session` が `SessionEndDone::done` を呼ぶまで）の順が変わる。

## Architecture

### 今のコードから決まること

- 差し込み口の閉包は kanade のスレッドで同期に呼ばれ、返るまで kanade は次のメッセージを読まない（`actor_translate.rs` の `run_translate`）。
- 親の窓 `ParentMessageWindow` は作ったスレッドでしか使えず、待ちの外でも定期的にメッセージを取り出す必要がある。よって、窓を持つ専用のスレッドが要る。
- `ShioriProbe` は期限で SHIORI の補助のプロセスだけを終わらせる。kanade が MAKOTO を待っている間、SHIORI は待っていない（`idle`）ように見える。
- OS の終了では `shutdown_all_seats` が全部の席を順に降ろし、1 つの 3 秒を分け合う。その後に背景で降ろし中の席を待ち（`wait_reaping`）、起動中の印を書く（`session_end.rs`）。
- 根の `Cargo.toml` の `members` は `crates/*` で、除外の一覧は無い。クレートのフォルダを足すだけでワークスペースに入る。**根の `Cargo.toml` には触らずに済む。**
- `shiori_wiring.rs` の `real_connect` の並びは、本文を文字列で調べるテスト 3 本（`shiori_wiring_version_tests.rs`）が固定している。握手を切り出すと、この 3 本の見る先を直す必要がある。4 本目の `shiori_wiring_charset_tests.rs` は `CharsetNegotiator::new` が `shiori_wiring.rs` に 2 か所あることを数える。`decide_charset` は交渉の状態を作らず、MAKOTO の `CharsetNegotiator` は `makoto_wiring.rs` で組むので、このテストは変えない。

### 採る形

`research.md` の案 C を採る。通信の書き方は `areka-shiori-client/src/makoto.rs`、接続のスレッドと鎖は `areka-ghost`、`real_connect` の「起こす → 握手 → LOAD の返事」だけを関数 `launch_helper` に切り出して両方から呼ぶ。`shiori3.rs`・`client.rs` は変えない。`parse_response_with` は同じクレートの中で呼べるので、応答の読みに使う。

切り出すのは、HELLO の送り手を子のプロセスに縛る順（`expect_helper_pid` を握手の前に呼ぶ）を 2 か所に写さないため。写すと、片方だけ順が崩れても気付けない。

```mermaid
graph TB
    Kanade[kanade thread] --> Host[MakotoHost]
    Runtime[GhostRuntime] --> Host
    Session[areka-session teardown] --> Host
    Host --> GhostSide[ghost side links]
    Host --> ShellSide[shell side links]
    GhostSide --> LinkA[link thread 1]
    ShellSide --> LinkB[link thread 2]
    LinkA --> Codec[makoto codec]
    LinkB --> Codec
    LinkA --> PeerA[HelperPeer]
    LinkB --> PeerB[HelperPeer]
    PeerA --> Launch[launch_helper]
    PeerB --> Launch
    Shiori[real_connect] --> Launch
    PeerA --> HelperA[x86 helper process 1]
    PeerB --> HelperB[x86 helper process 2]
    Wiring[makoto_wiring] --> Host
    Wiring --> Decl[read_makoto_decl]
```

主な決定:

- **スレッドは DLL ごとに 1 本**（名前は `makoto-ghost-1` など、`spawn_actor` で起こす）。スレッドを起こせないときに panic するのは kanade や SHIORI のスレッドと同じで、この場合はゴーストの起動も成り立たないので、要件 6.1 の失敗には数えない。読み込みと降ろしが並んで進み、1 本が止まってもほかの窓の保守が続く。
- **kanade は DLL への送信を自分では待たず、入れ物の中の条件変数で結果を待つ。** 補助のプロセスを終わらせる前でも、終わらせるのに失敗しても、期限で kanade を放せる。
- **起動は待たない。** `boot_wired` は `descript.txt` の読みとファイルの有無の確かめ、スレッドを起こすところまでを行い、すぐ戻る。DLL の見出しの確かめ・握手・読み込みは接続のスレッドで行う。最初の台詞が鎖に来たとき、まだ読み込み中の DLL を順に待つ。読み込みは並んで進むので、待つのは最も遅い DLL の分になる。
- **SHIORI の見張りには手を入れない。** MAKOTO の待ちが見張りの期限より 2 秒早く終わり、待つ間に溜まった通知を捨てることで、SHIORI の終わりを見張りの時間に収める。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 本体 | Rust edition 2024・`std::sync::{Mutex, Condvar, mpsc}` | 入れ物・待ち・スレッドへの仕事 | 新しい依存なし |
| 補助のプロセス | `areka-shiori-host.x86.exe` | MAKOTO の DLL を読む | 変更なし |
| 文字コード | `encoding_rs` 0.8 | `Charset` 経由で使う | 既存 |
| 試験用の DLL | cdylib・`i686-pc-windows-msvc` | 通しのテスト | 新しいクレート。`Cargo.lock` が動く |

## File Structure Plan

### 新しいファイル
```
crates/
├── areka-parsers/src/package/
│   ├── makoto.rs                 # 片側のフォルダの descript.txt から makoto と charset を読む
│   └── makoto_tests.rs
├── areka-shiori-client/src/
│   ├── makoto.rs                 # MAKOTO/2.0 の要求の組み立てと応答の読み（純粋）
│   └── makoto_tests.rs
├── areka-ghost/src/
│   ├── helper_launch.rs          # 補助のプロセスを起こす → 握手 → LOAD の返事（SHIORI と共用）
│   ├── helper_launch_tests.rs    # 起こせないときの誤り
│   ├── shiori_wiring_decide_charset_tests.rs  # 最初の文字コードの優先順
│   ├── makoto_wiring.rs          # 使う DLL と最初の文字コードを決め、本番の接続を作る
│   ├── makoto_wiring_tests.rs
│   ├── makoto_peer.rs            # MakotoPeer の本物（補助のプロセスとの往復・降ろし・終わらせる手）
│   ├── makoto_link.rs            # DLL 1 本のスレッドの本体（読み込み・往復・記録・保守）
│   ├── makoto_peer_tests.rs      # 起こす前に決まる段
│   ├── makoto_link_tests.rs      # 読み込み・降ろし・切るときの状態と記録
│   ├── makoto_link_execute_tests.rs  # 台詞 1 つの往復の結果・状態・記録・文字コード
│   ├── makoto_test_support.rs    # 偽の相手（areka-ghost の兄弟テストが共有する）
│   ├── makoto_chain.rs           # MakotoHost（鎖・待ち・入れ替え・片付け）
│   ├── makoto_chain_tests.rs     # 順序・失敗・入れ替え
│   ├── makoto_chain_teardown_tests.rs  # 片付けと競合
│   ├── runtime_shutdown.rs       # 終了の手順（`runtime.rs` から移す。子のモジュール）
│   └── runtime_makoto_tests.rs   # 起動と終了への結線
├── areka-kanade/src/
│   ├── actor_backlog.rs          # 片付けのときに溜まった通知を捨てる
│   └── actor_backlog_tests.rs
├── areka-ghost/tests/ghost/
│   ├── makoto_fixture.rs         # 試験用の DLL と設定ファイルを置いたゴースト
│   └── makoto_helper_e2e_test.rs # 本物の補助のプロセスの通しのテスト
├── areka-shiori-makoto-testdll/
│   ├── Cargo.toml                # [lib] name = "makoto"・crate-type = ["cdylib"]
│   └── src/{lib.rs, lib_tests.rs, config.rs, config_tests.rs, bindings.rs}
├── areka-session/src/
│   ├── session_end_makoto_tests.rs   # OS の終了で席をまたぐ順・時間・印
│   ├── makoto_test_support.rs        # 席のテストが使う偽の相手
│   └── seat_reaper_makoto_tests.rs   # 背景の席の期限を縮める
├── areka/tests/makoto_real_run.rs    # 本物の areka での実機の確かめ
└── tool-bindings/src/areka-shiori-makoto-testdll.txt
```

### Modified Files

| ファイル | 変えること |
|---|---|
| `crates/areka-parsers/src/package/mod.rs` | `makoto` の宣言と公開 |
| `crates/areka-shiori-client/src/lib.rs` | `pub mod makoto` |
| `crates/areka-shiori-host-ipc/src/lib.rs`・`send_timeout_tests.rs` | `timeout_millis` の頭打ちを `i32::MAX` ミリ秒（約 24.8 日）に下げる。`SendMessageTimeoutW` は 0x80000000 ミリ秒以上を渡すとすぐ期限切れで戻るので、上限なしの指定では、正常な SHIORI も MAKOTO の DLL も最初の要求で失敗していた |
| `crates/areka-shiori-client/src/client.rs` | 上の頭打ちの値を書いた説明のコメントだけ |
| `crates/areka-kanade/src/translate.rs`・`actor_translate_tests.rs` | `TranslateSeams` に `discard_backlog`。素通しは偽 |
| `crates/areka-kanade/src/actor.rs`（968 行）・`lib.rs` | `actor_backlog` を呼ぶ数行と宣言。1,000 行の番人に触れない |
| `crates/areka-ghost/src/lib.rs` | モジュールの宣言と公開 |
| `crates/areka-ghost/src/shiori_wiring.rs` | `launch_helper` を呼ぶ。文字コードの優先順の決定を純粋な関数 `decide_charset` に分ける。記録と誤りの文は同じ |
| `crates/areka-ghost/src/shiori_wiring_version_tests.rs` | 本文を調べるテスト 3 本の見る先を `helper_launch.rs` と分ける。見る順は同じ |
| `crates/areka-ghost/src/runtime.rs`（940 行） | 先に終了の手順を `runtime_shutdown.rs` へ移す（残りは 660 行ほど）。その後で、`GhostRuntime` に `makoto` の欄と読み口、`boot_wired` の結線を足す |
| `crates/areka/src/body_rule_tests/log_history_convention_body_tests.rs` | `locate` が `target: "ghost-shutdown"` を探すファイルに `runtime_shutdown.rs` を足す |
| `crates/areka-ghost/src/runtime_gate.rs` | 起動の派生の差し込みを束ねる `BootHooks` と、それを受ける入口 `boot_with_hooks`。`boot_with_gate` はその派生になる |
| `crates/areka-ghost/tests/ghost.rs`・`tests/ghost/shiori4_fixture.rs` | テストの宣言。成果物を探す関数を同じテストの中へ公開 |
| `crates/areka-session/src/ghost_seats_shutdown.rs`（160 行） | 席の `MakotoHost` を集める。期限つきなら `SeatsDown` に載せて返し、期限なしなら最後にまとめて待つ |
| `crates/areka-session/src/ghost_session_handle.rs`（227 行） | 「MAKOTO の降ろしを待たずに降ろす」口を、`GhostSession` から `GhostRuntime::shutdown_leaving_makoto` まで通す |
| `crates/areka-session/src/session_end.rs`（204 行） | `SessionEndDone` に鎖の入れ物と待つ期限を持たせ、`done` が終わりの記録の直前に MAKOTO の降ろしを待つ |
| `crates/areka-session/src/seat_reaper.rs`（257 行） | 背景で降ろし中の席の `MakotoHost` を持ち、待つ前に期限を縮める。`SessionRemains` に、MAKOTO の降ろしを待たない降ろし方を足す（上の行の口が通る） |
| `crates/areka-session/src/lib.rs` | テスト支援 `makoto_test_support` の宣言 |
| `crates/log-capture-kit/tests/workspace_scan/mod.rs` | 生成した束縛のファイルの数（36 → 37） |
| `crates/tool-bindings/src/main.rs` | `INSTRUCTIONS` に `areka-shiori-makoto-testdll` |
| `tools/bindings_api_guard.py` | `C_VOID_ALLOWLIST` に試験用の DLL の `load`・`request`（HGLOBAL の値を渡す口） |
| `tools/test-all.ps1` | 「build i686 artifacts」の段に `-p areka-shiori-makoto-testdll`。冒頭の説明の DLL の数 |
| `Cargo.lock` | 新しいクレートの 1 項目 |
| `THIRD-PARTY-NOTICES.md` | 作り直す（試験用の DLL の名前も並ぶ） |
| `doc/compat-architecture.md`・`doc/ukadoc-coverage/ledger/{assets,shiori}.toml` | 要件 10.4・10.5 |
| `doc/ukadoc-coverage/` の `briefing.md`・`briefing-assets.md`・`briefing-shiori.md`・`linkage.md`・`roadmap-draft.md`・`report/{assets,summary}.md` | 台帳に合わせた件数と文 |
| `doc/testing.md` | 実機の確かめ `makoto_real_run.rs` の回し方 |
| `doc/ssp-mcp/log-convention.md` | `ghost-shutdown` を書くファイルの名前 |
| `.kiro/steering/structure.md`・`crates/areka-shiori-client/README.md` | 試験用の DLL の一覧と建て方 |
| `.claude/skills/kiro-complete/SKILL.md`・`.claude/skills/release/procedure.md` | i686 の成果物を建てるコマンドに試験用の DLL を足す |

`boot_config.rs`（811 行）と `model.rs` は変えない。brief はどちらも触る先に挙げていたが、鎖は `ShioriWiring::Helper` の腕で組めばよく、`makoto,` の読みは鎖を組むときに 1 回読めば足りる。`resolve_with_shell` に入れると、1 回の起動で 3 回以上読まれ、警告も重なる。

## System Flows

### 起動から最初の台詞まで

```mermaid
sequenceDiagram
    participant UI as UI thread
    participant K as kanade
    participant H as MakotoHost
    participant L as link thread
    participant P as x86 helper
    UI->>H: plan both sides and spawn links
    UI->>K: spawn and Boot
    UI-->>UI: return without waiting
    L->>L: check file and PE machine
    L->>P: spawn
    L->>H: install kill handle
    P->>L: HELLO
    L->>P: LOAD
    P->>L: ack Legacy
    L->>H: state Ready
    K->>H: translate first script
    H->>H: wait while Loading
    H->>L: job execute
    L->>P: REQUEST
    P->>L: RESPONSE
    L->>H: result
    H->>K: translated script
```

### DLL 1 本の状態

```mermaid
stateDiagram-v2
    [*] --> Loading
    Loading --> Ready: load ok
    Loading --> Disabled: load failed
    Ready --> Calling: job sent
    Calling --> Ready: any reply
    Calling --> Disabled: exit or timeout or broken transport
    Ready --> Disabled: exit seen while idle
    Ready --> Unloading: unload requested
    Loading --> Abandoned: deadline
    Calling --> Abandoned: deadline
    Unloading --> Abandoned: deadline
    Ready --> Abandoned: deadline
    Disabled --> Gone
    Abandoned --> Gone
    Unloading --> Gone
    Loading --> Gone: thread panicked
    Ready --> Gone: thread panicked
    Calling --> Gone: thread panicked
    Gone --> [*]
```

- 状態の書き換えは、入れ物の 1 つの鍵の下で行う。**先に書いた側が決め、負けた側は `debug` だけを書く。** 記録が 1 件に保たれるのはこの決まりによる。
- 鍵を持ったまま、送信・ログ・プロセスの終了を行わない。
- 降ろしの頼み（送り端を全部落とすこと）は、読み込み中や往復中の DLL では、それが終わるまで効かない。読み込みか往復が終わってから `Unloading` になり、期限が先に来れば `Abandoned` になる。台詞が列にあるか送り端が落ちていて、スレッドがまだ気付いていない `Ready` の間に期限が来たときも同じ。
- `Gone` は、補助のプロセスと窓を落とし終えてスレッドが終わる直前に書く。DLL のファイルが放された合図になる。スレッドが panic しても書かれるよう、落ちるときに書く番人の値で行う。

## 終わるときの設計

この章は要件 6.6・7.1〜7.5 を満たす手順を決める。SHIORI の見張りと同じ時間を使うので、この spec で最も危険が大きい。

### 値

| 名前 | 仮の値 | 意味 |
|---|---|---|
| `MAKOTO_TEARDOWN_GRACE` | 1 秒 | 片付けに入ってから、MAKOTO の応答か読み込みを待ってよい時間 |
| `MAKOTO_UNLOAD_LIMIT` | 1 秒 | 期限の無い終わり方で、ほかの後始末が済んでから、降ろしの終わりを待つ時間 |

合計は 2 秒で、Windows が窓を「応答なし」とみなす 5 秒より短い。アプリの終了では全部の席でまとめて 1 回だけ待つので、席が増えても延びない。`areka-session` のテストで `MAKOTO_TEARDOWN_GRACE` が `SESSION_END_SHIORI_LIMIT`（3 秒）と `EXIT_WAIT_LIMIT`（3 秒）の半分以下であることを固定する。

### 誰が「片付けに入った」と決めるか

`GhostRuntime` の `shutdown`・`shutdown_within`・`shutdown_leaving_makoto` が、最初の一手として `MakotoHost::begin_teardown(期限)` を呼ぶ。アプリの終了では、`shutdown_all_seats` が 1 つ目の席を降ろす前に、全部の席へ同じ期限で先に呼ぶ（2 回目は早い方の期限が残る）。別れの挨拶の翻訳は、この前に起きる（終了の握手では kanade が先に自分で止まり、その後で `shutdown` が呼ばれる）ので切られない。

| 終わり方 | 応答を待つ期限 | 降ろしを待つ期限 | 降ろしを待つ場所 |
|---|---|---|---|
| `shutdown`（切り替え・読み直し・背景の席） | 今 + 1 秒 | ほかの後始末が済んだ時 + 1 秒 | `shutdown` の最後 |
| アプリの終了（`shutdown_all_seats` の `budget` が無いとき） | 全部の席で、降ろし始める前の時刻 + 1 秒 | 最後の席を降ろした時 + 1 秒 | `shutdown_all_seats` の最後に 1 回 |
| `shutdown_within`（OS の終了） | 予算の開始 + 1 秒（予算の終わりを超えない） | 予算の終わりの 0.2 秒前（終わらせる手間を上限の中に収める） | `SessionEndDone::done` の中。終わりの記録の直前 |
| 背景で降ろし中の席を、アプリか OS の終了が待つとき | 予算の開始 + 1 秒まで縮める | 予算の開始 + 2 秒まで縮める | `SeatReaper::wait` が待つ前に縮める |

OS の終了では、猶予を席ごとに数えない。全部の席が「予算の開始 + 1 秒」を分け合う。席ごとに 1 秒を使うと、3 体が待っているだけで後の席の SHIORI の時間が無くなる。

### 手順

```mermaid
sequenceDiagram
    participant E as end_session
    participant R as GhostRuntime
    participant H as MakotoHost
    participant W as SHIORI watchdog
    participant K as kanade
    participant S as SHIORI helper
    participant L as link thread
    participant M as MAKOTO helper
    K->>H: translate and wait
    E->>R: shutdown_within budget
    R->>H: begin_teardown started plus 1 s
    H->>K: wake and recompute deadline
    R->>W: arm at started plus 3 s
    R->>K: ForceQuit queued
    Note over K,M: grace runs out without a reply
    K->>H: mark link Abandoned
    K->>M: terminate
    K->>K: return original script and skip the rest
    K->>S: OnClose NOTIFY then Unload
    S->>K: unloaded
    K-->>R: kanade joined
    R->>H: start_unload for remaining links
    L->>M: UNLOAD in parallel per DLL
    R->>W: finish with no cut
    R-->>E: result and no ShioriCut
    E->>E: next seat and reaping seats and session mark
    E->>E: background work then reactor stop
    E->>H: wait_unloaded until just before budget end
    H->>M: terminate what is left
```

`shutdown` は同じ並びから見張りと最後の `end_session` の段を除き、`sylphya` を閉じた後に自分で `wait_unloaded` を呼ぶ。

kanade の待ちは、起きるたびに次の順で判断する。

1. この呼び出しの結果が届いていれば、それを使う（期限を過ぎて届いていても使う）。
2. DLL が `Disabled`・`Unloading`・`Gone` なら、元の台詞にして次の DLL へ進む。
3. 片付けの期限を過ぎていれば `Abandoned` と書いて鍵を放し、補助のプロセスを終わらせ、`warn` を 1 件書き、鎖の残りを呼ばずに元の台詞を返す。
4. どれでもなければ、片付けの期限まで（片付け前なら期限なしで）待つ。

片付け前に期限なしで待ってよいのは、接続のスレッドが必ず結果を書くからである（`AREKA_SHIORI_REQUEST_TIMEOUT_MS=0` を指定したときだけは、SHIORI と同じく上限なしで待つ）。往復は `MakotoLimits::request_timeout`、読み込みは握手 5 秒と LOAD の返事 30 秒で戻り、panic しても `Gone` が書かれる。

### SHIORI の見張りが誤って働かない理由

- **1 体のとき**: MAKOTO の待ちは開始 + 1 秒で終わり、kanade は残りの約 2 秒で SHIORI を閉じる。見張りは開始 + 3 秒まで働かない。待つ間に溜まった通知は、次の節の決まりで捨てる。`begin_teardown` を見張りを張る前に呼ぶので、期限を知らない待ちが残ったまま見張りだけが動く瞬間は無い。
- **MAKOTO の降ろしが止まったとき**: 降ろしは待たずに始め、全部の席の SHIORI を閉じ、印を書いた後で待つ。次の席の SHIORI の時間は減らない。
- **背景の席**: 期限を縮めてから待つので、MAKOTO の降ろしが止まった席が「期限までに降ろせなかった席」として印に残らない。
- **結果の型**: `ShioriCut` は今までどおり見張りだけが作る。MAKOTO を切ったことは `ShioriCut` にも `GhostShutdownError` にも載せない。

残る限り: 複数の席を降ろす OS の終了では、MAKOTO の待ちが最大で 1 秒を使う。SHIORI の側が残りの 2 秒で終わらなければ、今までどおり見張りが切る。決定 9 が猶予を認めているので、この 1 秒は許す。

### 残る限り

- 長い待ちが終わった直後で、kanade が溜まった通知をまだ処理している間に片付けに入ると、旗は立たず、通知は捨てられない。上限に達した DLL はもう呼ばないので、同じ DLL では 1 回しか起きない。
- アプリの終了は、背景で降ろし中の席を待ってから残りの席を降ろす。両方に止まった DLL があると、MAKOTO の待ちは合わせて最長 4 秒ほどになる（計算で、測っていない）。このとき窓は閉じている。
- 同じ場合に、書いている最中の背景の仕事を待つ 3 秒（`EXIT_WAIT_LIMIT`）も使い切ることがある。この 3 秒は、背景の席を待ち始めた時から数えるためである。
- リンクの滞在の通知 `OnChoiceHover`・`OnAnchorHover`（`crates/areka-input/src/link_hover.rs`）は `RaiseEvent` で送られるので、溜まっていても捨てられず、SHIORI と往復する。カーソルがリンクに 1 回とどまるごとに 1 通なので、影響は小さい。

### 溜まった通知を捨てる

`ForceQuit` は受信箱の最後尾に入る。kanade が DLL を待つ間に `Tick`（1 秒に 1 通）とマウスの移動（キャラごとに最短 100 ミリ秒おき）が溜まると、1 通ごとに SHIORI と 1〜2 往復するので、待ちを切った後の約 2 秒を使い切りうる。60 秒の待ちで最大約 660 通、1 往復 5 ミリ秒とすると約 3 秒になる（計算で、測っていない）。

- `begin_teardown` は、その時点で `translate` が動いていれば、入れ物に「溜まった通知を捨てる」旗を立てる。旗は下ろさない。応答が猶予の中で間に合った場合も、溜まった通知は同じだけあるので立てたままにする。
- kanade は `TranslateSeams` の新しい口 `discard_backlog: Box<dyn Fn() -> bool + Send>` を、メッセージを 1 通受けるたびに呼ぶ。真なら `Tick`・`Mouse`・`ChoiceTimeoutDue` を処理せずに捨てる。ほかのメッセージは今までどおり処理する。返事を待つ相手がいるものと、`ForceQuit`・`Close`・`TalkDone`・`ShioriDown` を失わないためである。
- 捨てた数は、kanade が止まるときに `debug` で 1 件書く（`event="backlog_discarded"`・0 件なら書かない）。
- `TranslateSeams::passthrough` の口はいつも偽を返す。DLL が 0 本のゴーストでは `translate` の中で待たないので旗は立たず、動きは変わらない（要件 8.1・8.2）。

判定と数えるところは新しいファイル `crates/areka-kanade/src/actor_backlog.rs` に置く。`actor.rs` は 968 行あり、足せるのは呼び出しの数行だけである。

### 競合の場合

| 番号 | 起きること | 決まり | 結果 |
|---|---|---|---|
| 1 | 応答と期限が同時 | 結果を先に見る | 応答を使う。期限を過ぎているので次の DLL は呼ばない |
| 2 | 切った後に応答か失敗が届く | 状態が `Abandoned` なら捨てる | `debug` 1 件。`error` は出ない |
| 3 | 読み込みの途中で、まだプロセスが無いときに切る | 終わらせる手を据えるとき、鍵の下で `Abandoned` を確かめる | 据える側が、起こしたばかりのプロセスをその場で終わらせる |
| 4 | 握手の途中で切る | プロセスは終わるが、握手の輪は最長 5 秒続く | kanade はすぐ戻る。スレッドは後から終わる。`wait_unloaded` は期限で待つのをやめる |
| 5 | 片付けに入った後、猶予の中で新しい台詞が来る | 残りの猶予だけ待つ | 応答が間に合えば使う |
| 6 | 猶予を過ぎた後、溜まった `Tick` やマウスの台詞が次々に来る | 期限を先に確かめる | DLL を呼ばずに素通し。溜まった数だけ待つことはない |
| 7 | 待っている間に `Tick` とマウスの通知が何百通も溜まり、片付けに入る | 溜まった通知を捨てる旗を立てる | SHIORI と往復せずに `ForceQuit` へ届く |
| 8 | 後の席の番になったとき、開始 + 1 秒を過ぎている | 期限が過去でも受ける | その席の待ちはすぐ切れる |
| 9 | 予算を使い切ってから席の番が来る | 見張りは張った瞬間に働く | MAKOTO が無くても同じ。今の動きのまま |
| 10 | 待っている間に補助のプロセスが落ちる | 往復の失敗の直後に終わりを確かめる。上限より前の失敗なら 5 秒まで、上限に達していれば 100 ミリ秒まで待つ | `exited` として外す。期限切れと書かない |
| 11 | 入れ替えと片付けが重なる | 片付けに入った後の `swap` は断る | 新しいプロセスを残さない |
| 12 | 入れ替えの間に翻訳が動いている | 翻訳は始めに両側の写しを取る | その台詞は前の鎖のまま。降ろしの頼みは往復の後に処理される |
| 13 | `begin_teardown`・`hurry` が 2 回来る | 期限は早い方だけを残す | 延びることはない |
| 14 | 入れ替えで外した DLL の降ろしが終わらないうちに片付けに入る | 外した DLL も片付けの対象に含める | `wait_unloaded` が期限で終わらせる |
| 15 | `shutdown` を通らずに `GhostRuntime` が落ちる | 入れ物が落ちると仕事の送り端が切れる（kanade が止まって、差し込み口の写しを手放した後） | スレッドが自分で降ろして終わる。kanade が止まらなければ、areka の終わりと一緒に終わる |

補助のプロセスを終わらせると同期の送信が戻ることは、`terminator_tests.rs` の `terminate_mid_send_releases_synchronous_send` が Windows の実測つきで固定している。戻り方は期限切れと同じ形なので、終わり方の判定は往復の誤りの種類でなくプロセスの状態で行う。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | ゴーストの `makoto,` | MakotoDecl・makoto_wiring | `read_makoto_decl` | 起動 |
| 1.2 | シェルの `makoto,` | MakotoDecl・makoto_wiring | `read_makoto_decl` | 起動 |
| 1.3 | 既定の `makoto.dll` | makoto_wiring | `plan_side` | DLL の決め方の表 |
| 1.4 | 無ければ 0 本 | makoto_wiring | `plan_side` | DLL の決め方の表 |
| 1.5 | 外を指す値 | MakotoDecl | `read_makoto_decl` | 記録の表 |
| 1.6 | `[a.dll,b.dll]` | MakotoDecl | `read_makoto_decl` | DLL の決め方の表 |
| 1.7 | `alias.txt` を読まない | makoto_wiring | 読む口を作らない | — |
| 1.8 | シェルの descript が読めない | MakotoDecl | `read_makoto_decl` | DLL の決め方の表 |
| 1.9 | 鍵の大小と文字コード | MakotoDecl | `parse_kv_lowercased`・`decode` | — |
| 2.1 | 要求の並び | MakotoCodec | `build_execute` | — |
| 2.2 | 200 の読み | MakotoCodec | `parse_reply` | 応答の表 |
| 2.3 | 204 | MakotoCodec・MakotoLink | `MakotoOutcome::NoContent` | 応答の表 |
| 2.4 | ほかの応答 | MakotoCodec・MakotoLink | `MakotoOutcome::Unusable` | 応答の表 |
| 2.5 | CR・LF・NUL | MakotoCodec・MakotoLink | `EncodedExecute::removed` | — |
| 2.6 | 版を問い合わせない | HelperPeer・launch_helper | LOAD の返事で終わる | 起動 |
| 2.7 | 見出しの読み方 | MakotoCodec | `parse_reply` | — |
| 3.1 | 最初の文字コード | makoto_wiring | `decide_charset` | 文字コードの表 |
| 3.2 | 応答の `Charset` | MakotoCodec・MakotoLink | `CharsetNegotiator::note_response` | — |
| 3.3 | 無い・読めない `Charset` | MakotoCodec・MakotoLink | `CharsetPolicy::Negotiate` | — |
| 3.4 | 強制 | makoto_wiring・MakotoLink | `CharsetPolicy::Force` | 文字コードの表 |
| 3.5 | 表せない文字 | MakotoCodec・MakotoLink | `Unencodable` | — |
| 3.6 | 壊れた並び | MakotoLink | `CharsetNegotiator::note_response` | — |
| 3.7 | DLL ごとの状態 | MakotoLink | 接続のスレッドが持つ | — |
| 3.8 | 扱う文字コード | MakotoCodec | `Charset` | — |
| 4.1 | 1 本に 1 プロセス | HelperPeer・MakotoHost | `launch_helper` | 起動 |
| 4.2 | 32 ビット・接尾辞なし | HelperPeer | `read_image_machine` | 読み込みの段の表 |
| 4.3 | 渡すフォルダ | HelperPeer | `helper_load_dir` | 起動 |
| 4.4 | 0 本なら起こさない | makoto_wiring・MakotoHost | `plan_side` | — |
| 4.5 | ゴーストごと | GhostRuntime | `makoto` の欄 | — |
| 4.6 | `dontloadmodule` | boot_wired | `MakotoWiring::Production` | — |
| 4.7 | 読み込めた記録 | MakotoLink | `makoto_loaded` | 記録の表 |
| 4.8 | メモリの解放 | areka-shiori-host（変更なし） | — | — |
| 5.1 | 側の順 | MakotoHost | `translate` | — |
| 5.2 | 結果を次へ | MakotoHost | `translate` | — |
| 5.3 | 途中の失敗 | MakotoHost | `translate` | — |
| 5.4 | 空になったら止める | MakotoHost | `translate` | — |
| 5.5 | 挨拶から効く | MakotoHost・boot_wired | `translate` が読み込みを待つ | 起動 |
| 5.6 | 中身の入れ替え | MakotoHost | `swap` | 競合 11・12 |
| 5.7 | 起こし直し | GhostRuntime・boot_wired | `shutdown`・`boot_wired` | 終わるとき |
| 6.1 | 読み込めない DLL | HelperPeer・MakotoLink | `LoadStage` | 読み込みの段の表 |
| 6.2 | ほかの DLL は使う | MakotoHost・MakotoLink | DLL ごとのスレッド | — |
| 6.3 | 途中で落ちた | MakotoLink・HelperPeer | `ExchangeFailure::Exited` | 競合 10 |
| 6.4 | 待つ上限 | MakotoLimits | `request_timeout_from_env` | — |
| 6.5 | 上限・送れない | MakotoLink・HelperPeer | `ExchangeFailure` | 状態の図 |
| 6.6 | 窓を止めない | MakotoHost・boot_wired | kanade だけが待つ | 終わるとき |
| 6.7 | SHIORI の故障にしない | MakotoLink | `KanadeMsg` を送らない | 記録の表 |
| 7.1 | 降ろす | MakotoHost・GhostRuntime | `start_unload` | 終わるとき |
| 7.2 | 降ろしの失敗 | MakotoLink・MakotoHost | `makoto_unload_failed` | 記録の表 |
| 7.3 | OS の終了の上限 | MakotoHost・GhostRuntime・session_end・SeatReaper・kanade | `begin_teardown`・`hurry`・`wait_unloaded`・`discard_backlog` | 終わるとき |
| 7.4 | 本体の異常終了 | HelperPeer | `spawn` の Job Object（変更なし） | — |
| 7.5 | 猶予の後に切る | MakotoHost・GhostRuntime | `begin_teardown` | 終わるとき |
| 8.1 | 0 本なら同じ台詞 | MakotoHost | `translate` | — |
| 8.2 | SHIORI を変えない | launch_helper・decide_charset | 文・記録・順を保つ | — |
| 8.3 | 検体では起こさない | makoto_wiring | `plan_side` | — |
| 9.1 | 決定論のテスト | テストの章 | `MakotoPeer` の偽物 | — |
| 9.2 | 順序のテスト | makoto_chain_tests | `translate` | — |
| 9.3 | 試験用の DLL | makoto-testdll | 設定ファイル | — |
| 9.4 | 通しのテスト | makoto_helper_e2e_test | `boot_with_hooks` | — |
| 9.5 | 配布物に入れない | `tools/package.ps1`（変更なし） | 許した exe と DLL の一覧 | — |
| 9.6 | 32 ビット版を先に建てる | `tools/test-all.ps1` | build i686 artifacts | — |
| 10.1 | YAYA での確認 | 実機の確認 | — | — |
| 10.2 | Shift_JIS での確認 | 実機の確認 | 試験用の DLL | — |
| 10.3 | 配布物を含めない | 実機の確認 | 版と置き方の記録だけ | — |
| 10.4 | COMPAT | 文書 | §5・§8 | — |
| 10.5 | 網羅台帳 | 文書 | `assets.toml`・`shiori.toml` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| MakotoDecl | areka-parsers | 片側の宣言を読む | 1.1, 1.2, 1.5, 1.6, 1.8, 1.9 | `decode`（P0） | Service |
| MakotoCodec | areka-shiori-client | 要求と応答の書き方 | 2.1–2.5, 2.7, 3.2, 3.3, 3.5, 3.8 | `Charset`（P0） | Service |
| launch_helper | areka-ghost | 起こす → 握手 → LOAD | 2.6, 4.1, 8.2 | `ParentMessageWindow`（P0） | Service |
| makoto_wiring | areka-ghost | DLL と文字コードを決める | 1.3, 1.4, 1.7, 3.1, 3.4, 4.4, 8.3 | MakotoDecl（P0） | Service |
| HelperPeer | areka-ghost | 補助のプロセスの相手 | 4.1–4.3, 6.1, 6.3–6.5, 7.4 | launch_helper（P0） | Service |
| MakotoLink | areka-ghost | DLL 1 本のスレッド | 2.3–2.5, 3.2–3.7, 4.7, 6.1–6.5, 6.7, 7.2 | MakotoCodec・MakotoPeer（P0） | State |
| MakotoHost | areka-ghost | 鎖・待ち・入れ替え・片付け | 5.1–5.6, 6.6, 7.1–7.3, 7.5, 8.1 | MakotoLink（P0） | Service, State |
| GhostRuntime の結線 | areka-ghost | 起動と終了へつなぐ | 4.5, 4.6, 5.5, 5.7, 7.1, 7.3, 7.5 | MakotoHost（P0） | Service |
| 席の片付け | areka-session | 席をまたぐ順と期限 | 6.6, 7.1, 7.3 | MakotoHost（P0） | Service |
| makoto-testdll | 試験 | 働きを選べる DLL | 9.3–9.6, 10.2 | `encoding_rs`（P1） | Service |

### areka-parsers

#### MakotoDecl（`package/makoto.rs`）

```rust
/// 片側（ghost/master か シェルのフォルダ）の descript.txt の宣言。
pub struct MakotoDecl {
    /// 書かれた順の DLL の名前。空は「書かれていない」。
    pub files: Vec<String>,
    /// `charset` の生の値。
    pub charset: Option<String>,
}

pub fn read_makoto_decl(side_dir: &Path, default_encoding: DefaultEncoding) -> MakotoDecl;
```

- 失敗しない。`descript.txt` が無ければ黙って空、読めなければ `warn` を 1 件書いて空を返す。
- 値が `[` で始まり `]` で終わるときだけ、中を `,` で分け、前後の空白を除き、空の要素を捨てる。閉じていない `[a.dll` は、そのままファイル名として扱う。
- フォルダの外を指す要素ごとに `warn` を 1 件書き、値は変えない。
- 鎖を組むときに片側につき 1 回だけ呼ぶので、記録は重ならない。ゴースト側の `descript.txt` は `resolve_with_shell` と合わせて 2 回読まれる。

### areka-shiori-client

#### MakotoCodec（`makoto.rs`）

```rust
pub struct EncodedExecute {
    pub bytes: Vec<u8>,
    /// 除いた CR・LF・NUL の数。
    pub removed: usize,
}

/// 送る文字コードで表せない文字があった（数）。
pub struct Unencodable(pub usize);

pub fn build_execute(sender: &str, script: &str, charset: Charset)
    -> Result<EncodedExecute, Unencodable>;

pub enum MakotoOutcome {
    Translated(String),
    NoContent,
    Unusable(UnusableReason),
}

pub enum UnusableReason {
    /// 1 行目が `MAKOTO/` で始まらないか、状態の番号が無い。
    NotMakoto,
    Status(u16),
    /// 200 だが `String` が無い。
    NoString,
}

pub struct MakotoReply {
    pub outcome: MakotoOutcome,
    /// 交渉へ渡す生の値。`NotMakoto` のときは常に `None`。
    pub charset_header: Option<String>,
    pub decode_had_errors: bool,
}

pub fn parse_reply(bytes: &[u8], policy: CharsetPolicy) -> MakotoReply;
```

- 要求は全体を 1 度に符号化し、`Charset::encode` が返す置換の数が 0 でなければ `Unencodable` を返す。置き換えた綴りは送らない。
- 状態の番号・`Charset`・復号の誤りは `parse_response_with(bytes, policy, "String")` で得る。この関数は値の先頭の空白とタブを全部落とすので、`String` の値は同じ文字コードで読み直し、`:` の直後の半角の空白を 1 つだけ除く。同じ見出しが 2 つあれば後ろを使う（SHIORI の読みと同じ）。
- 補助のプロセスは、DLL を呼べないときに `SHIORI/3.0 500` を返す。これは `NotMakoto` になり、交渉の状態を変えない。

### areka-ghost

#### launch_helper（`helper_launch.rs`）

```rust
pub(crate) struct HelperLaunch<'a> {
    pub helper_exe: &'a Path,
    pub load_dir: &'a Path,
    pub dll_name: &'a str,
    pub load_params: &'a [u8],
}

pub(crate) enum LaunchError {
    Spawn(SpawnError),
    Handshake { exit: Option<ExitKind> },
    LoadRoundTrip(SendError),
    LoadRefused(Vec<u8>),
}

pub(crate) fn launch_helper(
    window: &ParentMessageWindow,
    launch: HelperLaunch<'_>,
    on_spawned: impl FnOnce(&HelperHandle),
    on_hello: impl FnOnce(u32),
) -> Result<(HelperHandle, LoadAck), LaunchError>;
```

- 順は、起こす → 子のプロセス番号を窓に縛る → `on_spawned` → HELLO を 5 秒まで待つ → `on_hello` → LOAD を送り 30 秒まで待つ → 返事を読む。
- SHIORI は `on_hello` で受信窓を縛り、`on_spawned` では何もしない。`LaunchError` を今の `real_connect` と同じ文字列へ写すのは `shiori_wiring.rs` の側で行う。
- MAKOTO は `on_spawned` で終わらせる手を据える。`load_params` は空（受信窓なし）とする。
- 版の問い合わせは含めない。SHIORI の側だけが `launch_helper` の後に行う。

#### makoto_wiring（`makoto_wiring.rs`）

```rust
pub enum MakotoSide { Ghost, Shell }

/// 起こす DLL 1 本の材料。
pub struct LinkPlan {
    /// ゴーストの名前（記録に使う）。
    pub ghost: String,
    pub side: MakotoSide,
    /// 鎖の中の順番（1 から。記録に使う）。
    pub order: usize,
    pub dll: String,
    /// DLL のパス（読み込みの失敗の記録に使う）。
    pub dll_path: PathBuf,
    pub negotiator: CharsetNegotiator,
    pub charset_source: &'static str,
    pub connect: MakotoConnector,
}

pub struct SideSource<'a> {
    pub side: MakotoSide,
    pub dir: &'a Path,
    pub shiori: &'a ShioriMount,
    pub default_encoding: DefaultEncoding,
    pub helpers: &'a HelperSet,
    pub limits: MakotoLimits,
    pub first_order: usize,
}

pub fn plan_side(source: SideSource<'_>) -> Vec<LinkPlan>;

pub struct MakotoLimits {
    pub request_timeout: Duration,
    pub teardown_grace: Duration,
    pub unload_limit: Duration,
}

pub const MAKOTO_TEARDOWN_GRACE: Duration = Duration::from_secs(1);
pub const MAKOTO_UNLOAD_LIMIT: Duration = Duration::from_secs(1);

impl MakotoLimits { pub fn production() -> Self; }

/// 鎖の作り方（起こす入口の引数）。
pub enum MakotoWiring {
    /// `ShioriWiring::Helper` のときだけ、同じ置き場の補助のプロセスで組む。ほかは 0 本。
    Production,
    /// SHIORI の結線に依らず、渡した置き場と上限で組む（通しのテスト）。
    Helpers { helpers: HelperSet, limits: MakotoLimits },
    /// 偽の相手で組む（決定論のテスト）。
    Custom { plans: Vec<LinkPlan>, limits: MakotoLimits },
}
```

**DLL の決め方**（片側ごと）:

| `makoto,` | フォルダ | 使う DLL | 記録 |
|---|---|---|---|
| 無い・空・`[]` | `makoto.dll` がある | `makoto.dll` | なし |
| 無い・空・`[]` | `makoto.dll` が無い | 0 本 | なし |
| 無い・空・`[]` | `makoto.dll` の有無を調べられない（権限など） | `makoto.dll` | 読み込みの段で `error` |
| `a.dll` | ファイルの有無によらない | `a.dll` | 無ければ読み込みの段で `error` |
| `[a.dll,b.dll]` | 同上 | `a.dll`、`b.dll` の順 | 同上 |
| フォルダの外を指す | 同上 | 書かれたまま | `warn` |
| `descript.txt` が無い | 1〜3 行目と同じ | 同左 | なし |
| `descript.txt` が読めない | 1〜3 行目と同じ | 同左 | `warn` |

- 使われなかった `makoto.x64.dll` には何も書かない。`alias.txt` は開かない。
- 同じ名前が 2 回書かれていれば、2 本として起こす。

**最初の文字コード**: `shiori_wiring.rs` の `initial_charset` から、優先順の決定だけを純粋な関数に分けて使う。

```rust
pub(crate) struct CharsetCandidate<'a> { pub key: &'static str, pub label: Option<&'a str>, pub forced: bool }
pub(crate) struct CharsetDecision<'a> {
    pub charset: Charset,
    pub forced: bool,
    /// 採った鍵。既定値なら "default"。SHIORI の側は、今の記録の語（`forceencoding`・`encoding`）へ写して書く。
    pub source: &'static str,
    pub rejected: Vec<(&'static str, &'a str, &'static str)>,
}
pub(crate) fn decide_charset<'a>(candidates: &[CharsetCandidate<'a>], default: DefaultEncoding) -> CharsetDecision<'a>;
```

| 順 | 鍵 | 強制 | 読めないとき |
|---|---|---|---|
| 1 | `shiori.forceencoding`（ゴースト） | あり | 次へ。`warn` は SHIORI の側が同じ起動で書くので重ねない |
| 2 | `shiori.encoding`（ゴースト） | なし | 同上 |
| 3 | `charset`（DLL を置いた側） | なし | 次へ。`makoto_charset_unresolved` の `warn` を片側につき 1 件 |
| 4 | 既定値（`default_charset`・本番は Shift_JIS） | なし | — |

シェルの `descript.txt` に `charset` が無いとき、ゴースト側の `charset` へは戻らず既定値を使う（決定 5 の順のとおり）。

#### HelperPeer（`makoto_peer.rs`）

```rust
/// DLL 1 本の相手。接続のスレッドの上だけで生きる（`Send` を要求しない）。
pub trait MakotoPeer {
    fn exchange(&mut self, request: &[u8]) -> Result<Vec<u8>, ExchangeFailure>;
    /// 終わっているか（待たない・一度真になったら戻らない）。
    fn exited(&mut self) -> bool;
    fn unload(&mut self) -> Result<(), String>;
    fn on_idle(&mut self) {}
}

pub enum ExchangeFailure { Exited, TimedOut, Broken(String) }

pub type KillPeer = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// 外から終わらせる手の置き場。
pub struct KillSlot { /* 入れ物の状態への参照 */ }
impl KillSlot {
    /// 既に切られていれば `Err`（呼び手はすぐ終わらせて `Err` を返す）。
    pub fn install(&self, kill: KillPeer) -> Result<(), AlreadyAbandoned>;
}

pub type MakotoConnector =
    Box<dyn FnOnce(&KillSlot) -> Result<Box<dyn MakotoPeer>, MakotoLoadFailure> + Send>;

pub struct MakotoLoadFailure { pub stage: LoadStage, pub detail: String }
```

**読み込みの段**（`LoadStage`。記録の `stage` の語）:

| 語 | 起きたこと | 確かめ方 |
|---|---|---|
| `file_missing` | ファイルが無い | `read_image_machine` が `NotFound` |
| `file_unreadable` | 読めない・途中で切れている | 同じくほかの誤り |
| `not_a_dll` | PE でない | `ImageMachine::NotPe` |
| `not_32bit` | x64・arm64・ほか | `ImageMachine::X86` 以外。種類を `detail` に書く |
| `helper_missing` | x86 の補助の exe が無いか、種類が違う | `HelperSet::path_for(X86)` と `read_image_machine` |
| `window` | 親の窓かフォルダのパスを作れない | `ParentMessageWindow::create`・`helper_load_dir` |
| `spawn` | プロセスを起こせない | `LaunchError::Spawn` |
| `handshake` | 5 秒の中で HELLO が来ない | `LaunchError::Handshake` |
| `load_no_reply` | LOAD の返事が来ない | `LaunchError::LoadRoundTrip` |
| `load_refused` | DLL を読めない・`load` が偽・`request` などが無い（MAKOTO/1.0 を含む） | `LoadAck::Failed` か読めない返事 |
| `not_legacy_entry` | SHIORI4 か SHIORI/3 の新しい口で応じた | `LoadAck::V4`・`LoadAck::V3Compat` |

- DLL を選ぶのに `helper_select::select` は使わない。64 ビット用の名前を先に探すため。
- 32 ビットの判定は、起こす前に DLL の見出しだけを読んで行う。DLL は本体のプロセスに読み込まない。
- `not_legacy_entry` では、`unload` を送らずに補助のプロセスを終わらせる。会話に使わなかった DLL の保存は期待しない。
- 往復の失敗では、まずプロセスの終わりを確かめる。終わっていれば `Exited`、動いていれば `TimedOut` か `Broken` にする。
  - 終わりかけのプロセスへの送信は、窓が消えた時点で、期限切れと同じ `Ipc(Timeout)` で戻る。プロセスの終わりはその後になり、機械が忙しいほど遅れる（`measurements.md` の測定 D）。
  - 待つ長さは、失敗した時点での上限までの残りで決める。`HELPER_EXIT_GRACE`（100 ミリ秒・SHIORI と同じ定数）を下限、5 秒を上限とする。上限に達した往復は 100 ミリ秒しか延びず、どの失敗でも、応答の上限を 100 ミリ秒より長くは超えない。
  - 待っても動いているとき、`Ipc(Timeout)` は、残りが 100 ミリ秒以下なら `TimedOut`、それより長ければ `Broken` にする。ほかの誤りは `Broken` にする。動いているのに送信がすぐ失敗した相手は、最長 5 秒待ってから `Broken` になる。
  - この待ちの間も、片付けの期限が来れば kanade は待ちを切れる。kanade が待つのは入れ物の状態で、接続のスレッドではない。切ればプロセスも終わるので、接続のスレッドの待ちも終わる。
- 降ろしは、`UNLOAD` を送って返事が 1 バイトの 1 であることを確かめ、`status_within` で終わりを待つ。`request_clean_shutdown` は失敗のたびに `error` を書き、要件 7.2 の `warn` と合わないので使わない。返事と終わりの上限は同じ定数（30 秒と 10 秒）とし、実際には入れ物の期限が先に切る。
- 手空きのときは `pump_pending_messages` を呼ぶ。周期は SHIORI と同じ `areka_kanade::shiori::real::IDLE_INTERVAL`（500 ミリ秒）を使う。

#### MakotoLink（`makoto_link.rs`）

接続のスレッドの本体で、`CharsetNegotiator` と相手を持つ。仕事は台詞 1 つ（`LinkJob { seq, script, source_id }`）だけで、降ろしの頼みは仕事の送り端を全部落とすことで表す。翻訳の最中の台詞は送り端の写しを持つので、終わるまで降ろしは始まらない。

1 回の `Execute` の扱い:

| 起きたこと | kanade へ返す結果 | DLL の状態 | 記録 |
|---|---|---|---|
| CR・LF・NUL を除いた | 続ける | 変わらない | `debug` |
| 表せない文字がある | 元の台詞（送らない） | `Ready` | `warn` |
| 200 と `String` | その値（空も使う） | `Ready` | なし |
| 204 | 元の台詞 | `Ready` | `debug` |
| 200 でも 204 でもない・`String` が無い・読めない | 元の台詞 | `Ready` | `warn` |
| プロセスが終わった | 元の台詞 | `Disabled` | `error` |
| 上限に達した・送れない・受け取れない | 元の台詞 | `Disabled`。プロセスを終わらせる | `error` |

- 「元の台詞」は、CR・LF・NUL を除く前の台詞を指す。
- 読めた応答では、結果の種類によらず `note_response` を呼ぶ。壊れた並びと解決できない `Charset` の `warn` はこの関数が書く（同じ種類の 2 回目からは `debug`）。スレッドの名前は 2 体のゴーストで同じになるので、接続のスレッドは全体を `ghost`（ゴーストのフォルダ名）・`side`・`dll` を持つ span で包み、どの行にも付ける。
- `note_request` は呼ばない。「置換して送る」と書く関数で、ここでは送らないため。
- 手空きの間に終わりを見つけたら、次の台詞を待たずに `Disabled` にする。

#### MakotoHost（`makoto_chain.rs`）

```rust
/// 1 体のゴーストの鎖。`Arc` で kanade の閉包・`GhostRuntime`・片付けの手が共有する。
pub struct MakotoHost { /* ゴースト側・シェル側・片付けの期限・条件変数 */ }

impl MakotoHost {
    pub fn new(limits: MakotoLimits) -> Arc<Self>;
    /// 渡された上限（片付けの呼び手が猶予と降ろしの上限を読む）。
    pub fn limits(&self) -> MakotoLimits;

    /// 台詞を鎖へ通す。kanade のスレッドだけが呼ぶ。
    pub fn translate(&self, script: &str, source_id: &str) -> String;

    /// 片側の中身を入れ替え、前の中身の降ろしを始める。待たずに戻る。
    pub fn swap(self: &Arc<Self>, side: MakotoSide, plans: Vec<LinkPlan>)
        -> Result<RetiredLinks, TeardownBegun>;

    /// 片付けに入った。応答と読み込みを待つ期限を置く。
    pub fn begin_teardown(&self, until: Instant);
    /// 片付けに入ったとき翻訳が動いていたか（真なら kanade が溜まった通知を捨てる）。
    pub fn discard_backlog(&self) -> bool;
    /// 残っている全部の DLL の降ろしを始める。待たずに戻る。
    pub fn start_unload(&self);
    /// 応答の期限と降ろしの期限を、それぞれ今より早い方へ縮める。
    pub fn hurry(&self, reply_until: Instant, unload_until: Instant);
    /// 全部の DLL が終わるのを待ち、期限が来たら残りを終わらせる。
    pub fn wait_unloaded(&self, until: Instant);
}

/// 入れ替えで外した DLL。落としても降ろしは続く。
pub struct RetiredLinks { /* … */ }
impl RetiredLinks { pub fn wait(self, until: Instant); }
```

`translate` の決まり:

- 始めに両側の写しを取り、ゴースト側、シェル側の順に通す。写しを取った後は鍵を持ち続けない。
- 台詞が空なら、残りの DLL を呼ばずに空を返す。最初から空の台詞も同じ。
- DLL の結果が「元の台詞」なら、渡した台詞をそのまま次へ渡す。
- 片付けの期限を過ぎていれば、DLL を呼ばずに今の台詞を返す。
- 両側が 0 本なら、渡された台詞をそのまま返す。

持ち方の決まり:

- 接続のスレッドと `KillSlot` は `Arc<MakotoHost>` を持たない。仕事の送り端を含まない状態（鍵と条件変数）だけを `Arc` で持つ。`MakotoHost` を持つと送り端が落ちず、`shutdown` を通らない経路（`into_parts` など）でスレッドと補助のプロセスが残る。
- 入れ替えで外した DLL も入れ物が覚え、`start_unload`・`hurry`・`wait_unloaded` の対象に含める。`Gone` になったら忘れる。
- 鍵は、持ったまま panic したスレッドがあっても中身を取り出して使い続ける（`areka-kanade` の `shiori/probe.rs` の `lock` と同じ）。

**`makoto-reload-directives` が使う形**:

| 後続の操作 | 呼び方 |
|---|---|
| シェルを切り替えた後の付け直し | `plan_side` を新しいシェルのフォルダで呼び、`swap(Shell, plans)` |
| 全部を降ろす | `swap(Ghost, 空)` と `swap(Shell, 空)` |
| 載せる | 両側で `plan_side` と `swap` |
| 降ろしてから載せる | 空で `swap`、`RetiredLinks::wait` を UI でないスレッドで待ち、`plan_side` と `swap` |

「載っているか」の状態は後続が持つ。この spec はゴーストの起動で 1 回だけ `swap` を使い、同じ道を通る。`plan_side` に要る材料（`HelperSet`・上限・既定の文字コード）は `GhostRuntime` に残さない。後続が、シェルの切り替えの道から渡すか `GhostRuntime` に持たせるかを決める。

#### GhostRuntime の結線（`runtime.rs`・`runtime_shutdown.rs`・`runtime_gate.rs`）

結線の前に、終了の手順を `runtime_shutdown.rs` へ移す。動きは変えない。

- `runtime.rs` の子のモジュール（`#[path]`）にするので、`GhostRuntime` の欄を公開せずに済む。
- 移すもの: `GhostHandles`・`GhostParts`・`GhostShutdownError`・`shutdown_within`・`shutdown`・`shutdown_waiting`・`into_parts`。公開の名前は `runtime.rs` から `pub use` で保つ。
- 切り方は `makoto-reload-directives` の設計と同じで、相手はこの分割のタスクを省ける。`shutdown_leaving_makoto` もここに置く。

```rust
impl GhostRuntime {
    /// 鎖の入れ物（片付けの手と、後からの入れ替えの口）。
    pub fn makoto(&self) -> &Arc<MakotoHost>;
    /// `shutdown` と同じ手順で降ろし、MAKOTO の降ろしは始めるだけで待たない（呼び手が後でまとめて待つ）。
    pub fn shutdown_leaving_makoto(self, reason: CloseReason) -> Result<(), GhostShutdownError>;
}

/// 起動の派生が差し込むもの。既定は、門なし・本番の鎖。
#[derive(Default)]
pub struct BootHooks {
    pub gate: Option<Box<dyn TalkGate>>,
    /// 既定は `MakotoWiring::Production`。
    pub makoto: MakotoWiring,
}

/// `boot_with_gate` の `gate` を `BootHooks` に替えた入口。
pub fn boot_with_hooks(
    options: GhostBootOptions,
    kanade_stop: Option<Sender<KanadeNotice>>,
    origin: BootOrigin,
    shell: BootShell<'_>,
    balloon_dir: Option<&Path>,
    persist_failures: Option<Sender<areka_sylphya::PersistFailure>>,
    hooks: BootHooks,
) -> Result<GhostRuntime, GhostBootError>;
```

- `boot_wired` の引数は今 7 個で、足すと clippy の `too_many_arguments` の上限を超える。最後の `gate` を `BootHooks` に替え、7 個のまま保つ。
- `boot_with_gate` は `boot_with_hooks` の派生として残し、今の呼び手を変えない。ほかの入口は `BootHooks::default()` を渡す。
- `BootHooks` は、起動に差し込みを足すほかの spec（`system-property-values` など）と共用する。着手のときに `main` に在れば、作らずに `makoto` の欄だけを足す。
- `Production` は `ShioriWiring::Helper` の腕でだけ鎖を組む。`dontloadmodule` と偽の SHIORI は `Custom` なので 0 本になる。
- `TranslateSeams.discard_backlog` は `MakotoHost::discard_backlog` を呼ぶ閉包とする。
- `TranslateSeams.makoto` は、いつも `MakotoHost::translate` を呼ぶ閉包とする。0 本でも同じ閉包を渡すので、後から載せても差し込み口を作り直さない。
- 今の `shutdown` の本体は、内側の関数へ名前だけ替えて移し、kanade の join の直後に `start_unload` を足す。`shutdown_leaving_makoto` は「`begin_teardown` → 本体」、`shutdown` はその後に `wait_unloaded`、`shutdown_within` は「`begin_teardown` → 見張りを張る → 本体 → 見張りを止める」とする。
- `shutdown_within` は MAKOTO の降ろしを待たずに戻る。呼び手が `makoto()` の写しを先に取り、最後に待つ。待たない呼び手でも、プロセスは入れ物の送り端が落ちて降りるか、areka の終わりに Job Object が終わらせる。
- `into_parts` は入れ物の写しを捨てる。kanade の閉包が落ちたときに、スレッドが自分で降りる。

### areka-session

- `shutdown_all_seats`: 降ろす前に、全部の席の `session.ghost.runtime()` から `MakotoHost` の写しを取る。実行系が無い席（`None`）は飛ばす。
  - `budget` があるとき（OS の終了）: 写しを `SeatsDown` の新しい欄 `makoto: Vec<Arc<MakotoHost>>` に載せて返し、待つのは `SessionEndDone::done` に任せる。
  - `budget` が無いとき（アプリの終了）: 全部の席へ `begin_teardown(今 + 1 秒)` を呼び、席ごとに `shutdown_leaving_makoto` で降ろし、最後に全部の写しへ同じ期限で `wait_unloaded(今 + MAKOTO_UNLOAD_LIMIT)` を呼ぶ。この腕の本体は、猶予と降ろしの上限を引数で受ける crate 内の関数に分け、試験は上限 0 で呼ぶ。`makoto` の欄は空で返す。
- `end_session_from`: 戻り値の `SessionEndDone` に、`down.makoto` と待つ期限（予算の終わりの 0.2 秒前）を載せる。自分では待たない。
- `SessionEndDone::done`: `os_session_end_done` を書く直前に、載せた入れ物の全部へ `wait_unloaded(期限)` を呼ぶ。本体の `end_session` は `end_session_from` → 土台（reactor）の停止 → `done` の順に呼ぶので、印 → 背景の仕事 → 土台 → DLL の順になる。本体の呼び出しは変えない。`end_session_from` の中で待つと、止まった DLL が土台を止める時間を使う。土台の停止で期限を過ぎていれば、残った DLL はすぐ終わらせる。降ろしは席を降ろした時点で始まっているので、ほとんどの場合すぐ戻る。
- `SeatReaper::reap`: 残りを背景へ渡す前に `MakotoHost` の写しを取り、席ごとに覚える。`SeatReaper::wait` は待つ前に、まだ終わっていない席へ `hurry(budget.started + MAKOTO_TEARDOWN_GRACE, budget.started + budget.limit * 2 / 3)` を呼ぶ。2 つを同じ時刻にすると、SHIORI が降りるのに 1 秒より長くかかった席で、正常な DLL まで `unload` を受けずに終わらされる。`reap_with` の形は変えない（既存のテストが 6 か所で呼ぶ）。

### 試験用の DLL（`areka-shiori-makoto-testdll`）

`load`・`unload`・`request` の 3 つを持つ cdylib で、出力は `makoto.dll`。要求のメモリを自分で解放し、応答は新しく確保する（`areka-shiori-testdll` と同じ）。

働きは、**DLL の隣に置く `<DLL の幹>.testcfg`** で選ぶ。1 体のゴーストから 2 本を同時に読むので、環境変数では DLL ごとに分けられない。ファイル名で選ぶ形（`-v4`）では、足す語や止める時間を書けず、既定の名前 `makoto.dll` も試せない。

| 行 | 働き | 要件 9.3 の項目 |
|---|---|---|
| `append=<語>` | 台詞の末尾に語を足して 200 | 決まった語を足す変換 |
| `reply_charset=<名前>` | 応答をその文字コードで書き、`Charset` に名乗る | Shift_JIS での応答 |
| `status=<番号>` | その番号で答える（`String` なし） | 204 と 200 以外の応答 |
| `load=fail` | `load` が偽を返す | 読み込みの失敗 |
| `hang=request`・`hang=unload` | 戻らない | 応答を返さないこと |
| `exit=request` | 応答の途中でプロセスを終わらせる | 途中で終わること |
| `request_mark=<ファイル名>` | `request` を受けたとき、止まるか終わる前に、`load` が受け取ったフォルダにその名前のファイルを書く。中身は受け取ったパス | 応答を待っている最中であることの観測 |
| `unload_mark=<ファイル名>` | `unload` で、`load` が受け取ったフォルダにその名前のファイルを書く。中身は受け取ったパス | 降ろしと、渡したフォルダの観測 |

設定ファイルが無ければ、受けた台詞をそのまま 200 で返す。設定の読みと応答の組み立ては純粋な関数に分け、x64 の単体テストで確かめる。

## Error Handling

### 記録の一覧

宛先は `ghost-makoto`（宣言の読みだけは `areka-parsers` の今の宛先）。行は `ghost`・`side`・`dll` を持つ。例外は次のとおり。

- `read_makoto_decl` の 2 種は、関数がゴーストと側を受け取らないので、代わりに読んだフォルダ `dir` を持つ。
- `backlog_discarded` は `ghost` だけを持つ。
- 起こした直後のプロセスを終わらせ損ねたときの `makoto_kill_failed`（`hand_over_kill`）と、文字コードの交渉の行（宛先は `shiori-charset`。表には載せない）は、行の欄には 3 つを持たない。接続のスレッドの span `makoto` が 3 つを持つ。

| event | 段 | 書く所 | 1 件に保つ仕組み |
|---|---|---|---|
| `makoto_descript_unreadable` | warn | `read_makoto_decl` | 片側に 1 回だけ読む |
| `makoto_path_outside` | warn | `read_makoto_decl` | 同上・要素ごと |
| `makoto_charset_unresolved` | warn | `plan_side` | 片側に 1 回だけ決める |
| `makoto_loaded` | info | 接続のスレッド | `Loading` → `Ready` を書いた者だけ。`order`・`charset`・`charset_source` を添える |
| `makoto_load_failed` | error | 接続のスレッド | `Loading` → `Disabled` を書いた者だけ。DLL のパスと `stage` を書く |
| `makoto_script_sanitized` | debug | 接続のスレッド | 台詞ごと |
| `makoto_unencodable` | warn | 接続のスレッド | 台詞ごと |
| `makoto_no_content` | debug | 接続のスレッド | 台詞ごと |
| `makoto_reply_unusable` | warn | 接続のスレッド | 台詞ごと。`source_id`（空なら `none`）と `reason` |
| `makoto_dll_disabled` | error | 接続のスレッド | `Ready`・`Calling` → `Disabled` を書いた者だけ。`reason` は `exited`・`timeout`・`transport` |
| `makoto_wait_cut` | warn | kanade のスレッド | `Abandoned` を書いた者だけ。`source_id`・待っていた段（`loading`・`request`）・待った時間 |
| `backlog_discarded` | debug | kanade のスレッド（宛先は `kanade`） | 止まるときに 1 回だけ。`side`・`dll` は付かない |
| `makoto_skipped_in_teardown` | debug | kanade のスレッド | 台詞ごと |
| `makoto_unloaded` | info | 接続のスレッド | DLL ごと |
| `makoto_unload_failed` | warn | 接続のスレッド | 状態が `Abandoned` でないときだけ |
| `makoto_unload_cut` | warn | `wait_unloaded` を呼んだスレッド | `Abandoned` を書いた者だけ |
| `makoto_kill_failed` | warn | 終わらせようとした者 | 手が無い・終わらせられない |
| `makoto_late_result` | debug | 接続のスレッド | 切られた後に届いた結果 |

- `connect_failed`・`helper_exited` は使わない。`tools/package.ps1` の試走が SHIORI の故障と数えるため。`ShioriDown` も送らない。
- 補助のプロセスの標準エラーの行（`helper_stderr`・`warn`）は MAKOTO でもそのまま流れ、文には「SHIORI」と書かれる。読み込めない理由はこの行にしか無い。exe を変えないので文は直さず、COMPAT §5 に読み方を書く。

### 失敗の扱いの要約

| 失敗 | 利用者から見えること | 戻し方 |
|---|---|---|
| 読み込めない | その DLL の変換が効かない | 直してゴーストを起こし直す |
| 応答が使えない | その台詞だけ元のまま | 次の台詞でまた呼ぶ |
| 落ちた・上限に達した | 最長 60 秒会話が止まった後、変換が効かなくなる | ゴーストを起こし直す |
| 片付けの間に切った | 最後の台詞が元のまま | なし |
| 応答を待っている間に、利用者が終了を選んだ | 終了の挨拶は、応答が来るか上限（最長 60 秒）に達した後に始まる。SHIORI が応答しないときと同じ | なし（COMPAT §5 に書く） |

## Testing Strategy

テストは Windows でしか走らない。`areka-shiori-client`・`areka-ghost`・`areka-session` は Win32 に依る。`areka-parsers` は Win32 に依らないが、Linux で走ることは確かめていない。

### 決定論のテスト（補助のプロセスを使わない）

| ファイル | 確かめること | 要件 |
|---|---|---|
| `makoto_tests.rs`（areka-parsers） | 値なし・空・1 つ・`[a,b]`・閉じていない括弧・鍵の大小・Shift_JIS のファイル・外を指す値の `warn` の件数・`descript.txt` なし | 1.1, 1.2, 1.5, 1.6, 1.8, 1.9 |
| `makoto_wiring_tests.rs` | DLL の決め方の表の全行。`alias.txt` と `makoto.x64.dll` を置いても変わらない。文字コードの表の全行（ゴースト側とシェル側で `charset` が違う場合を含む）。検体のゴーストで 0 本 | 1.3, 1.4, 1.7, 3.1, 3.4, 4.4, 8.3 |
| `makoto_tests.rs`（areka-shiori-client） | 要求のバイト列（UTF-8・Shift_JIS・ISO-2022-JP）、改行と NUL、表せない文字。応答の表の全行、空の `String`、先頭の空白 2 つ、見出しの大小と順、壊れた並び、`SHIORI/3.0 500` | 2.1–2.5, 2.7, 3.2, 3.3, 3.5, 3.6, 3.8 |
| `makoto_link_tests.rs` | 偽の相手で、`Execute` の表の全行の結果・状態・記録の件数。応答の `Charset` を次の要求から使う。2 本の DLL の文字コードが混ざらない。落ちた後と上限の後は `exchange` が呼ばれない。読み込みの失敗が 1 件の `error` | 2.3–2.5, 3.2–3.7, 4.7, 6.1–6.3, 6.5 |
| `makoto_chain_tests.rs` | ゴースト側が `A`、シェル側が `B` を足すと `…AB` になる（入れ替えると赤）。途中の失敗で次へ進む。空で止まる。入れ替えの後の台詞から新しい中身。翻訳の最中の入れ替え。0 本で同じ文字列 | 5.1–5.4, 5.6, 6.2, 8.1, 9.2 |
| `makoto_chain_teardown_tests.rs` | 競合の表の 1〜6・8・10〜15 | 6.6, 7.1–7.3, 7.5 |
| `actor_backlog_tests.rs` | 旗が立つと `Tick`・`Mouse`・`ChoiceTimeoutDue` だけを捨て、返事を待つメッセージと `ForceQuit` は処理する。旗が無ければ何も捨てない | 7.3, 8.2 |
| `runtime_makoto_tests.rs` | 偽の SHIORI と偽の MAKOTO で: 読み込みの遅い MAKOTO でも起動の関数はすぐ戻り、挨拶に変換が効く。止まった MAKOTO の下で `shutdown_within` が `ShioriCut` なし・解く手 0 回・SHIORI に `OnClose` と `unload` が届いて戻る。止まっている間に `Tick` と `Mouse` を合わせて 100 通以上溜めても、SHIORI への往復が溜まった数だけ増えず、同じ結果になる。`shutdown` も同じ。偽の SHIORI と `Production` で 0 本 | 4.5, 4.6, 5.5, 5.7, 6.6, 6.7, 7.1, 7.3, 7.5 |
| `session_end_makoto_tests.rs` | 1 体目の降ろしが止まっていても、2 体目の SHIORI が切られず、印が消える。止まった DLL は最後に終わらされる。値の大小の約束。期限の無いアプリの終了で、2 体の降ろしが止まっていても待つのは 1 回だけ | 6.6, 7.1, 7.3 |
| `seat_reaper_makoto_tests.rs` | 背景の席の降ろしが止まっていても、期限の前に降ろし終わり、打ち切った席に数えられない | 7.3 |

片付けのテストは時計を待たない形で書く。期限を過去にして `begin_teardown` を呼べばすぐ切れ、期限を 60 秒先にして応答を放せば切れない。「止まっている」ことは、偽の相手が送る合図を受けてから次へ進む。`areka-session` のテストは、席を起こした後に `runtime().makoto().swap` で偽の相手を入れ、席をまたぐ順を次の形で確かめる。試験は 2 つに分け、どちらも予算は 60 秒にする。⑴ `end_session_from` を通して `done` を呼び、1 体目の降ろしが止まったまま、2 体目の SHIORI に降ろしが届いて印が消えるのを補助のスレッドが見てから、偽の相手を合図で放す（終わらせる手 0 回・SHIORI の打ち切りなし）。⑵ 席を降ろす関数だけを予算つきで呼び、返った入れ物に過去の期限で `wait_unloaded` を呼ぶ（止まった DLL の終わらせる手 1 回・SHIORI の解く手 0 回）。偽の相手の「止まる」は、合図か終わらせる手が来るまで戻らない形とし、終わらせる手の回数を数える。

`areka-ghost` の既存の SHIORI のテストは、`shiori_wiring_version_tests.rs` の 3 本の見る先を除いて変えない。緑のままであることが要件 8.2 の確かめになる。

### 通しのテスト（本物の x86 の補助のプロセスと i686 の試験用の DLL）

`crates/areka-ghost/tests/ghost/makoto_helper_e2e_test.rs` に置き、`test-all.ps1` の「x64 workspace tests」で走る。テストのプロセスは x64 か arm64、補助のプロセスと DLL は 32 ビットになる。「i686 tests (host-32)」の段には足さない。SHIORI は偽物とし、上限は `MakotoWiring::Helpers` の `limits` で渡す（環境変数はプロセス全体に効き、並んで走るテストを壊す）。

1. 両側に `makoto.dll` を置き、片方ずつ違う語を足す。挨拶に両方の語が順に付き、終了で両方の `unload_mark` がそれぞれの側のフォルダに書かれ、補助のプロセスが残らない（9.4, 5.1, 7.1, 4.3）。
2. Shift_JIS で応答する DLL で、日本語の台詞が化けない（3.2, 10.2 の下調べ）。
3. `hang=request` を上限 500 ミリ秒で呼ぶ。元の台詞が返り、`error` 1 件、次の台詞は待たない（6.4, 6.5）。
4. `hang=request` の最中に `shutdown_within`（猶予 200 ミリ秒・予算 60 秒）。`ShioriCut` なしで戻り、補助のプロセスが残らない（7.3, 7.5）。
5. `exit=request` で、`reason` が `exited` の `error` 1 件（6.3）。
6. `load=fail`・i686 の `shiori_v4.dll`・x64 の DLL・無いファイルを並べ、段の語がそれぞれ `load_refused`・`not_legacy_entry`・`not_32bit`・`file_missing` になり、同じ鎖の正しい DLL は働く（6.1, 6.2, 4.2）。
7. `exit=request` の DLL と語を足す DLL を 1 体の鎖に並べる。先の DLL のプロセスが終わっても、後の DLL が別の補助のプロセスで語を足す（4.1）。
8. 応答を待つ上限を `Duration::MAX` にしても、応答が使われる（6.4）。

判断の網羅は決定論のテストに置き、通しのテストは「本物の境でも同じ形で現れること」だけを見る。

### 実機の確認

検体のゴーストの写しに YAYA as MAKOTO の UTF-8 改良版を置き、要件 10.1 の 3 通りと 10.2 を確かめる。確認に使った版・置き方・記録の行を spec のフォルダに残す。配布物はリポジトリに入れない。

## Windows で測る値

最初のタスクで測る。どれも骨組みを変えず、直す所は表の欄に収まる。

| 値 | 仮の答え | 外れたら直す所 |
|---|---|---|
| 補助のプロセスを 1 体で 3 つ起こしたときの起動の時間とメモリ | 1 つにつき数十ミリ秒・数 MB。並んで進むので挨拶の遅れは 0.2 秒まで | 遅れが 1 秒を超えるなら、COMPAT §5 に書く。スレッドは既に並んでいるので、縮めるには補助の exe の側の仕事が要り、別の spec にする |
| 切ってから kanade が戻るまで | 50 ミリ秒まで | kanade の待ちはプロセスの終わりを待たないので、超えるなら `translate` の待ちの実装を直す |
| 本物の DLL の降ろしの時間 | 100 ミリ秒まで | 1 秒を超えるなら、記録を失うおそれがあるので開発者に報告し、`MAKOTO_UNLOAD_LIMIT` と要件 6.6 を一緒に直す |
| `MAKOTO_TEARDOWN_GRACE` の 1 秒で、ふつうの応答が間に合うか | 間に合う | `MAKOTO_TEARDOWN_GRACE`（1.5 秒まで。それより延ばすと SHIORI の時間が半分を切る） |
| 応答しない DLL が 60 秒より前に送信の失敗で戻る条件（`SMTO_ABORTIFHUNG`） | 14 秒ほどで戻ることがある | 直さない。どちらでも `Disabled` になり、`reason` だけが変わる |
| YAYA as MAKOTO が要求の `Charset` を見るか、204 をどう返すか、呼ぶ関数の名前 | UTF-8 で話し、`charset,UTF-8` の側に置けば最初の台詞から化けない | 化けるなら置き方の説明。決め方を変えるなら要件 3.1 へ戻す |
| `on_os_session_end` 全体の時間 | MAKOTO が止まっていても 3 秒まで | 待ちを切り上げる余り（0.2 秒）か、`SessionEndDone::done` までの待つ順 |

SSP の動き（最初の要求の文字コード、`makoto,` を書かないとき、エラーの応答）も未確認だが、要件で areka の決まりを決めてあるので設計は変わらない。違いが分かれば COMPAT §8 に書く。

## 文書の更新

- `doc/compat-architecture.md` §5: DLL 1 本に補助のプロセス 1 つ、x86 だけ、スレッド、起動を待たないこと、片付けの順と値、補助のプロセスの行の読み方。
- 同 §8: 要件 10.4 が挙げる 10 点を、1 つの見出しの下に置く。
- `assets.toml`: `makoto,` の行を実装済みにし、「トランスレータ」の行は読み込みまで実装済み・付け外しは `makoto-reload-directives` と書いて `owner` を直す。担当の件数が変わるので、`doc/ukadoc-coverage/roadmap-draft.md` の `owner_count` も合わせる。「全体の構成」「ゴースト」「シェル」の行と `shiori.toml` の「DLL共通仕様」の行は、`makoto.dll` を読めないという文だけを直す。
- `structure.md` の試験用の DLL の一覧と `crates/areka-shiori-client/README.md` の建て方に、新しい DLL を足す。

これらは実装のときに行う。文書だけのウェーブの間は、この spec のフォルダの外に触らない。

## ほかの spec との順

次の 2 つは、後に着地する側が行うと、相手の設計（`main` に在る）で決まっている。相手のコードが先に `main` へ入っていれば、この spec が行う。まだなら何もせず、相手が自分の spec の中で行う。

| spec | 相手が先のときに、この spec がすること |
|---|---|
| `ghost-fmo` | FMO の `modulestate` に、`makoto-ghost:running`・`makoto-shell:running` を足す |
| `config-parse-diagnostics` | 鍵 `makoto` を `(Ghost, Shell)` の `Folded` で登録し、`descript.txt` を登録した鍵の表 `Descript` で読む |

**`modulestate` の語**

- その側に、使える DLL（状態が `Ready` か `Calling`）が 1 本でも在る間、その側の語を入れる。読み込み中・外した・降ろし始めた DLL は数えない。0 本の側と `dontloadmodule` では入れない。
- 語の順は、`shiori:running`・`makoto-ghost:running`・`makoto-shell:running` とする。
- `MakotoHost` に `pub fn running(&self, side: MakotoSide) -> bool` を足す。鍵を短く取って状態を見るだけで、待たない。
- 読み込みの完了と、途中で外れることは、FMO の側に知らせが無い。相手の系が、伝え終えた席のサーフェスを前の値と比べる所で、両側の `running` も前の値と比べ、違えば「直す所が在る」の印を立てる。変化が無い間は確保をしない。
- 変化が FMO に載るのは、次に系が走った時になる。tick が眠っている間に DLL が外れると、次に起きるまで前の語が残る。
- OS の終了の後始末に FMO の片付け（`fmo::finish`）が在れば、MAKOTO の降ろしはその後で待つ。片付けが `SessionEndDone::done` より前に在れば、この順になる。先に待つと、止まった DLL が FMO の片付けの時間を使う。

**鍵 `makoto` の登録**

- 登録の 1 行を `keys.rs` に足す。登録が無いと、読み手を組めず、シェルの `makoto,` は知らない鍵として記録される。
- `read_makoto_decl` は `parse_kv_lowercased` の代わりに `read_descript` を使い、`makoto` と `charset` を大小を区別せずに引く。側ごとにファイルの種類が違うので、種類を型引数で受け、`plan_side` が側に合わせて選ぶ。戻り値と、`descript.txt` が無い・読めないときの扱いは変えない。

## 設計討議で決めたこと

1〜4 は 2026-12-23、5〜7 は実装の前の検証を受けて 2027-01-01 に、開発者が一括で承認した。未決の点は残っていない。

| 番号 | 決めたこと | 理由 |
|---|---|---|
| 1 | 片付けに入った時点で MAKOTO を待っていたら、溜まった `Tick`・`Mouse`・`ChoiceTimeoutDue` を kanade が捨てる | 捨てないと SHIORI の終わりが見張りの時間に収まらず、要件 7.3 を破りうる |
| 2 | 期限の無い終わり方で `unload` を待つのは 1 秒まで。アプリの終了では全部の席でまとめて 1 回だけ待つ | 切り替えと読み直しは窓が出たまま UI のスレッドで待つ。要件 6.6 も合わせて直した |
| 3 | OS の終了の猶予は席ごとに数えず、全部の席で「開始 + 1 秒」を分け合う | 席ごとに数えると、後の席の SHIORI の時間が無くなる |
| 4 | 補助のプロセスの行にある「SHIORI」の語は直さず、COMPAT §5 に読み方を書く | 前後に DLL の名前つきの MAKOTO の行がある。SHIORI と共用の exe に触らずに済む |
| 5 | OS の終了で MAKOTO の降ろしを待つのは、`end_session_from` の中でなく `SessionEndDone::done` の中とする | 土台の停止と終わりの記録は、今は `end_session_from` が戻った後にある。中で待つと、土台を止める時間が 0.2 秒まで減りうる |
| 6 | 起動の入口は `BootHooks` と `boot_with_hooks` にする | ロードマップが、先に着地した spec が作って後の spec が欄を足すと定めている。独自の形にすると、後の spec が入口を作り直す |
| 7 | `runtime.rs` の終了の手順を、結線の前に `runtime_shutdown.rs` へ移す | 940 行あり、60 行足すと 1,000 行に達する。分割と動きの変更を別の差分にできる |
