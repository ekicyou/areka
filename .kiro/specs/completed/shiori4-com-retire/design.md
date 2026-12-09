# 設計: shiori4-com-retire

> 本書の実物の確認は 2026-12-04・本ブランチ（main `d16eee65` の上）。コードは「何の定義か」（型名・関数名＋ファイルパス）で指す。
> SHIORI4 の ABI と host-protocol の正本は上流 `ekicyou/shiori4`。本書はそれらを写さず、名前で指す。

## Overview

**Purpose**: 本 spec は、本番の経路に現れない COM の SHIORI の面（`shiori-abi`）・試験用の COM の DLL（`shiori4-testdll`）・同じプロセスに SHIORI の DLL を読む結線（`ShioriWiring::InProc` と `InProcHost`）とその試験を消し、JSON-RPC の封筒と COMPAT §5 を shiori4 の C ABI にそろえる。SHIORI4 の正本を shiori4 の C ABI 1 つにし、「SHIORI の実体はどの版でも別プロセスの helper」をコードと文書の両方で 1 通りにする。

**Users**: areka の開発者（使われない COM の定義と二重の正本を保守しなくてよくなる）と、areka 向けに SHIORI を書く第三者（COMPAT §5 と `_shared.toml` を読んで書き方を決められる）。

**Impact**: 新しい働きは足さない。SHIORI の結線の選択肢が 3 つ（`Helper`・`Custom`・`InProc`）から 2 つ（`Helper`・`Custom`）になり、`areka-ghost` から `shiori-abi`・`windows`・`windows-core`・`shiori4-testdll` の依存が抜ける。実採取の emo2 の挨拶の全順序の釘は、DLL の境目に依らない差し替え口の試験として残る。

### Goals
- `shiori-abi`・`shiori4-testdll`・`shiori_inproc*`・`ShioriWiring::InProc`・その試験がワークスペースから無くなり、検査・lint に新しい警告が出ない。
- 消す試験が固めていたことを、消す前に残る道の試験へ対応づける（下の「引き継ぎの表」）。穴だった emo2 の挨拶の全順序（演出の列と交信の列）は差し替え口の試験で固め続ける。
- `_shared.toml` の `[envelope]`・`[meta]`、COMPAT §5・§7・§8 の 1 文、steering・README・台帳の備考・残るコードの注記が、消えたものを今あるものとして述べない。
- 撤去の前に緑だった試験（消したものを除く）が、撤去の後もすべて緑で通る。

### Non-Goals
- v4 の helper・IPC の札・試験用の v4 DLL（`areka-shiori-testdll-v4`）・本体の受け側・kanade の待ちの列を作る・変えること。
- イベントと資源の目録（446 項目）の中身、`_manifest.toml` の並び。
- 同じプロセスで SHIORI を動かす道を設定・descript.txt・環境変数から選べるようにすること（決定 3＝作らない）。
- 履歴の文書・`doc/ideas/`・`crates/pilot/examples/` の測った時点の記録・`doc/ukadoc-coverage/` の調査文書（`briefing.md`・`linkage.md`・`roadmap-draft.md`）の書き換え。
- `.kiro/steering/roadmap.md` の計画の行（ウェーブ編成の表・席・台帳・注で本 spec を名指す行）の書き換え（完了のときのロードマップの更新に任せる）。
- `areka-shiori-client` の公開の口（`map_get_reply`・`request_of`）の出し方を変えること。

## Boundary Commitments

### This Spec Owns
- 次のファイルとフォルダの削除: `crates/shiori-abi/`・`crates/shiori4-testdll/`・`crates/areka-ghost/src/shiori_inproc.rs` と単体試験 4 本・`crates/areka-ghost/tests/ghost/inproc_e2e_test.rs`。
- `ShioriWiring` の腕の削減（`InProc` を消す）と、腕を全部数える試験 2 本の 1 行ずつ。
- `areka-ghost` の依存の整理（`shiori-abi`・`windows`・`windows-core`・dev の `shiori4-testdll` を外す）と、その結果の `Cargo.lock`・`THIRD-PARTY-NOTICES.md`（道具で作り直す）。
- 実採取の emo2 の挨拶の釘の移し替え: `inproc_fixture.rs` を `emo2_greeting_fixture.rs` へ名前を変えて残し、`inproc_e2e_test.rs` の I1・I2 を `emo2_greeting_e2e_test.rs` として差し替え口で回す。凍結した `OnFirstBoot.txt` の置き場を `crates/areka-ghost/tests/ghost/snapshots/` へ移す。
- `snapshot_capture_test.rs` の出力の形の拠り所を、移した凍結ファイルへ向け直す（純関数の試験で照らす）。
- `doc/shiori/fragments/_shared.toml` の `[envelope]`・`[meta]` と冒頭の注、`doc/COMPAT_ARCHITECTURE.md` §5 の全部と §7 の SHIORI の 1 行と §8 の `InProcHost` を名指す 1 文。
- 「今の作り」を述べる文書と注記の直し（下の File Structure Plan の「直す（文書）」「直す（注記）」に挙げたもの）。
- 消す試験の引き継ぎの表（本書の「引き継ぎの表」）。

### Out of Boundary
- `shiori4-api` の持ち物: 試験用の v4 DLL `crates/areka-shiori-testdll-v4/`（`locate_tests.rs` の `shiori_abi` の見本の文字列を含む）・helper・`crates/areka-shiori-client/tests/v4_inproc.rs`。
- `shiori4-host-requests` の持ち物: 本体の受け側（`GhostHostSink`）・kanade の待ちの列。
- `multi-ghost-runtime` のファイル（areka-session の `ghost_switch.rs`・`ghost_session.rs`・`ghost_session_runtime.rs`・`runtime_boot.rs`、placement の `spawn.rs`・`persist.rs`・`lib.rs`、本体の `main.rs`・`menu/mod.rs`・`install/desk.rs`・`update/desk.rs`、areka-input の `balloon.rs`、kanade の `msg.rs`）。
- `coverage-roadmap-refresh` の持ち物（`doc/ukadoc-coverage/` の調査文書の「`IShiori` の in-proc 化」）。完了のときに申し送る。
- 他の spec の brief（`clippy-199-lints` ほか）の直し。完了のときに申し送る。
- workspace の `Cargo.toml`（members は `crates/*`・`[workspace.dependencies]` の `windows-core` は `wintf`・`areka-emo-text` が使い続ける）。

### Allowed Dependencies
- 移した試験が使ってよいのは、`areka-ghost` の試験のバイナリ `ghost` の中に今ある道具だけ: `spine_e2e_test` の `ScriptedShioriBackend`・`RecordingSink`、`recorder` の `Recorder`・`ExchangeRecord`、`common` の `run_bounded_shutdown`、dev の `sample-ghost-kit`・`temp-path-kit`。新しい依存のクレートは足さない。
- 本番のコードは `ShioriWiring::Helper` → `shiori_wiring::real_connect` → 別プロセスの helper の道だけに依る（今のまま）。
- 文書は shiori4 を名前で指すだけで、その中身を写さない。

### Revalidation Triggers
- `ShioriWiring` の腕の集まりの変化: 腕を `match` する試験 2 本（`boot_config_ghost_wiring_tests.rs`・`boot_config_module_policy_tests.rs`）と、`ghost-call`・`multi-ghost-runtime` の結線の作業が前提を確かめ直す。
- `areka-ghost` の依存の変化（`windows`・`windows-core` が抜ける）: `windows-rs-boundary-prep`・`windows-rs-migration` は、`#[implement]`／`#[interface]` と `SetThreadErrorMode` の x64 側の使い手が消えた前提で進む。
- 凍結した `OnFirstBoot.txt` の置き場の変化: 実機の採取（`snapshot_capture_test.rs`）で採った応答を置く先が `crates/areka-ghost/tests/ghost/snapshots/` になる。
- `_shared.toml` の `[envelope]`・`[meta]` の形: 読むコードは 0。読む人（第三者・`doc/shiori/README.md`）の前提が変わる。
- COMPAT §5 の中身: `doc-compat-architecture-rename`（ファイル名の改名）と、§8 に行を足す他の spec は §5 の新しい形の上で書く。

## Architecture

### Existing Architecture Analysis
- `areka-ghost` の `runtime.rs` の `boot` は `ShioriWiring` を網羅して `match` し、腕ごとに connect の閉包を作って shiori のアクターへ渡す。`Helper` は `real_connect`（受け側 `GhostHostSink` もここでだけつなぐ）、`Custom` は渡された閉包をそのまま、`InProc` は `shiori_inproc::inproc_connect`。
- 本番（`areka` 本体・`areka-session`）が選ぶのは `Helper` と（起動の設定で DLL を読まないときの）`Custom` だけ。`InProc` を名指すのは試験 2 本の `match` の 1 行ずつ。
- `areka-ghost` の `windows`（`Win32_System_Diagnostics_Debug`）・`windows-core` は `shiori_inproc.rs` だけが使う（ほかの `windows` の当たりは `std::os::windows`）。
- `doc/shiori/fragments/` を読むコードは無い。守るのはフォルダとファイルの名前（`crates/log-capture-kit/tests/doc_tree_guard_test.rs`）と `_manifest.toml` の並び。`ukadoc-survey` が読むのは `doc/ukadoc-coverage/catalog.toml` と台帳で、台帳の `note` は読んで書き戻すだけ（判定に使わない）。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Boot[boot in areka-ghost runtime] --> Helper[ShioriWiring Helper]
    Boot --> Custom[ShioriWiring Custom]
    Helper --> RealConnect[shiori_wiring real_connect]
    RealConnect --> HelperProc[areka-shiori-host helper process]
    HelperProc --> Dll[SHIORI DLL v4 or 3.0 or 2.x]
    Custom --> Fake[test backend ScriptedShioriBackend]
    Removed[ShioriWiring InProc and InProcHost and shiori-abi] -. removed .-> Boot
```

**Architecture Integration**:
- 選んだ形: 消す＋穴だけを差し替え口で埋める（`research.md` の案 A）。DLL の境目を越えることは helper の道の試験が、境目に依らないこと（台本がどう演出の列と交信の列へ写るか）は差し替え口の試験が固める。
- 守る既存の形: `ShioriWiring::Custom` の差し替え口・`ScriptedShioriBackend`・`Recorder`・`RecordingSink`・共有の錠つきゴースト（`target\test-roots\` の下）。
- 新しい部品は作らない。名前を変えて残すのは試験の道具 1 つ（emo2 のシェルでゴーストを組む部分）だけ。
- steering との整合: 試験の根はワークツリーの `target\` の下・コメントの規律（spec 名・要件番号を書かない）・1,000 行の上限（移す試験は約 870 行）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Backend / Services | Rust 2024（`areka-ghost`・`areka-shiori-client`・`areka-shiori-host`・`areka-kanade` の注記） | 腕と依存の削減・試験の移し替え | 新しい依存なし |
| Data / Storage | TOML（`doc/shiori/fragments/_shared.toml`・台帳） | 封筒と備考の書き換え | 読むコードは 0（台帳の `note` は判定に使わない） |
| Infrastructure / Runtime | cargo（`Cargo.lock` は `cargo check` が書く）・cargo-about（`tools/test-all.ps1 -License` が `THIRD-PARTY-NOTICES.md` を作り直す） | 撤去の結果の固定 | 手で書かない |

## File Structure Plan

### Directory Structure（試験の資料の置き場）
```
crates/areka-ghost/tests/
├── ghost.rs                          # mod 宣言（inproc_* を emo2_greeting_* に差し替え）
└── ghost/
    ├── emo2_greeting_fixture.rs      # inproc_fixture.rs から名前を変えて残す: emo2 のシェルで組む共有ゴースト＋凍結した OnFirstBoot の応答
    ├── emo2_greeting_e2e_test.rs     # inproc_e2e_test.rs の I1・I2 を差し替え口で回す（I3 は消す）
    └── snapshots/
        ├── .gitattributes            # `*.txt -text`（凍結した応答のバイトをそのまま保つ）
        └── OnFirstBoot.txt           # crates/shiori4-testdll/snapshots/ から移す（バイトは変えない）
```

### 消すファイル
- `crates/shiori-abi/`（フォルダごと）
- `crates/shiori4-testdll/`（フォルダごと。`snapshots/OnFirstBoot.txt` は上へ移してから消す）
- `crates/areka-ghost/src/shiori_inproc.rs`・`shiori_inproc_tests.rs`・`shiori_inproc_adapter_tests.rs`・`shiori_inproc_headers_tests.rs`・`shiori_inproc_host_tests.rs`
- `crates/areka-ghost/tests/ghost/inproc_e2e_test.rs`・`inproc_fixture.rs`（中身は上の 2 ファイルへ移す。新しい 2 ファイルを先に作って緑を確かめてから消す）

### 本書の中に置くもの
- `.kiro/specs/completed/shiori4-com-retire/design.md` の「引き継ぎの表」（C9）— 消す試験と、撤去の後に固める試験の対応の正本。

### Modified Files（コード）
- `crates/areka-ghost/Cargo.toml` — `[dependencies]` の `shiori-abi`・`windows`・`windows-core` とその注釈、`[dev-dependencies]` の `shiori4-testdll` とその注釈を外す。
- `crates/areka-ghost/src/lib.rs` — `pub mod shiori_inproc`・`pub use shiori_inproc::inproc_connect` とその注釈、`//!` の構成の行を外す。
- `crates/areka-ghost/src/runtime.rs` — `ShioriWiring::InProc` の腕とその説明、`boot` の `match` の `InProc` の腕を外す。
- `crates/areka-ghost/src/runtime_tests.rs` — InProc の統合試験（`inproc_wiring_boots_drives_and_shuts_down_through_real_test_dll` とその節の注釈）を外す。直前の `use std::sync::Arc;` は後の試験が使うので残す。
- `crates/areka-ghost/tests/ghost.rs` — `inproc_fixture`・`inproc_e2e_test` の mod 宣言と注釈を `emo2_greeting_fixture`・`emo2_greeting_e2e_test` へ差し替え、`recorder` の注釈の使い手の名を直す。
- `crates/areka-ghost/tests/ghost/snapshot_capture_test.rs` — `//!` の「出力の正準形式」の拠り所を移した凍結ファイルへ向け、凍結ファイルと `reconstruct_envelope` の出力が一致することを照らす純関数の試験を 1 本足す。
- `crates/areka-session/src/boot_config_ghost_wiring_tests.rs`・`crates/areka/src/session_tests/boot_config_module_policy_tests.rs` — `ShioriWiring::InProc => "InProc",` の 1 行ずつを外す。
- `Cargo.lock` — `cargo check` が `shiori-abi`・`shiori4-testdll` の 2 項と `areka-ghost` の依存の行を外す（手で書かない）。
- `THIRD-PARTY-NOTICES.md` — `tools/test-all.ps1 -License`（`cargo about generate`）で作り直す（2 項が抜ける）。

### Modified Files（注記・コメントだけ。ロジックは変えない）
- `crates/areka-ghost/src/shiori_wiring.rs` — `helper_load_dir` の説明から「同じプロセス内の道（`inproc_connect`）もこれで整える。」を外す。
- `crates/areka-ghost/tests/ghost/recorder.rs` — `//!` の駆動対象の並びから「InProc 実 DLL backend」を外す。
- `crates/areka-ghost/tests/ghost/spine_e2e_test.rs` — `BOUND` の説明の「兄弟 e2e 規約（inproc/real_pasta/snapshot_capture = 60s）」の `inproc` を `emo2_greeting` に。
- `crates/areka-shiori-client/src/client.rs` — `map_get_reply` の説明から同じプロセスの道の 2 行を外す（`pub` のまま・1 行目は残す）。
- `crates/areka-shiori-client/src/request_headers.rs` — `request_of` の 1 行目を「helper の道の要求の組み立て。」の形へ（「同じプロセスの 2 つの経路」を外す）。
- `crates/areka-shiori-client/src/charset.rs` — `CharsetPolicy::Force` の説明の「（強制・in-proc）」を「（強制）」へ。
- `crates/areka-shiori-host/src/shiori_proxy.rs` — `load_library_quiet` の説明の最後の文「x64 側の `areka-ghost` の `shiori_inproc.rs` と同じ手当て。」を外す。
- `crates/areka-kanade/src/shiori/probe.rs` — 記録の文「外から解く手が無い（接続前か InProc）」を「外から解く手が無い（接続前か、解く手を持たない backend）」へ（`event = "shiori_unblock_unavailable"` は変えない。試験は event 名だけを見る・道具はこの文を読まない）。
- `crates/areka-kanade/src/shiori/real.rs` — `unblock_handle` の説明の「（既定・InProc・多くの偽物）」を「（既定・多くの偽物）」へ。

### Modified Files（文書）
- `doc/shiori/fragments/_shared.toml` — `[envelope]` を v4 のペイロードの記述へ、`[meta]` の `internal_encoding` と説明の UTF-16（HSTRING・shiori-com）の文を直し、冒頭の「Generated deterministically; do not hand-edit.」を手で保守する旨の注へ（下の Data Models）。
- `doc/shiori/README.md` — 7 行の「json-rpc 封筒マッピング」を「v4 のペイロード（正本は shiori4）を指す封筒の記述」へ。
- `doc/README.md` — `doc/shiori/fragments/` の行の「道具が読むデータの目録であるため」から「道具が読む」を外す。
- `doc/COMPAT_ARCHITECTURE.md` — §5 の全部・§7 の SHIORI の 1 行・§8「プロパティの名前の英字の大小」の行の `InProcHost` の 1 文（下の Components の C7）。
- `doc/emo2-conformance-scope.md` — 11 行の「x64 areka では in-proc 不可」を「x64 の areka の本体のプロセスでは読めない」へ（要件 7.7 の検索の当たり・下の前提 A6）。
- `doc/ukadoc-coverage/ledger/assets.toml` — `ukadoc:descript_ghost:shiori_…` の `note` から「と shiori_inproc::inproc_connect」を外す。
- `doc/ukadoc-coverage/ledger/shiori.toml` — 要求の `SecurityLevel` の項の `note` の「32bit の仲介を通る経路と同じプロセスで呼ぶ経路の両方が」を「helper の道の要求は」へ。
- `.kiro/steering/structure.md` — 10 行の「内部唯一ABI は … shiori-abi」の文を shiori4 の C ABI と別プロセスの helper の文へ・「SHIORI ABI Crate」の節を外す・「Test DLL Fixture Crates」の見出しの括弧と Location から `shiori4-testdll` だけを外し、`shiori4-testdll` の項を消す（`areka-shiori-testdll`・`areka-shiori-testdll-loadu` ほかの項は残す）。
- `.kiro/steering/tech.md` — 132 行の「`／shiori-abi`」を外す・174 行の「SHIORIは内部唯一ABI=`IShiori`(COM, HSTRING/UTF-16)、ネイティブ=in-proc COM、」を「SHIORI4 は shiori4 の C ABI・実体はどの版でも別プロセスの helper、」へ。
- `.kiro/steering/logging.md` — 14 行のクレートの並びから `shiori-abi` を外す。
- `.kiro/steering/roadmap.md` — 477 行の「`／shiori-abi`」を外す・184 行の触るファイルの `shiori_inproc.rs` を外す・478 行の括弧書き「2026-10-23 に COM の `IShiori` から移した＝`shiori4-api`」を外し、同じ行の「本番は未配線。」を事実（本番の起動の設定は `ShioriWiring::Helper` を選び、v4 の DLL も helper で読む＝`areka-session` の `boot_config.rs`）に合わせて直す（SHIORI4 は C ABI・実体はどの版でも別プロセスの helper、の 2 つの要の文は変えない）・1504 行の覚え書きの「／`IShiori` in-proc（本番に使うときは `InProc` の SHIORI を外から終わらせる手を決める＝10-05 に覚え書きから移した）」を外す・1530 行の「`IShioriHost` と JSON-RPC の封筒はやめる」を「COM の受け口と JSON-RPC の封筒はやめる」へ（前提 A5）。計画の行（108・112・255・325・352 行）は触らない。
- `README.md` — 102 行の ① shiori の行のクレートから `shiori-abi` を外す。
- `crates/areka-shiori-client/README.md` — 15 行の「`IShiori` ABI の実装本体と、」を外す・83 行と 91 行の「`shiori-abi`／」「`shiori-abi`・」を外す。
- `crates/pilot/README.md` — 6 行の production クレートの並びから `shiori-abi` を外す。

## System Flows

移し替えた emo2 の挨拶の試験（I1・I2）の一周。DLL を読まず、差し替え口に台本の偽の SHIORI を渡す。

```mermaid
sequenceDiagram
    participant Test as emo2 greeting test
    participant Fixture as emo2 greeting fixture
    participant Boot as boot
    participant Kanade as kanade
    participant Fake as ScriptedShioriBackend in Recorder
    participant Sink as RecordingSink surface and text
    Test->>Fixture: shared ghost with lock and frozen OnFirstBoot value
    Test->>Boot: ShioriWiring Custom with scripted fake
    Kanade->>Fake: NOTIFY OnInitialize then GET username
    Kanade->>Fake: GET OnFirstBoot returns frozen value
    Kanade->>Fake: GET OnTranslate returns 204 then NOTIFY basewareversion
    Kanade->>Sink: 118 greeting cues in full order
    Test->>Boot: shutdown
    Kanade->>Fake: NOTIFY OnClose then unload
    Test->>Test: compare exchange list and cue list
```

- 台本に無い呼び出し（例: `OnFirstBoot` が Value を返したのに `OnBoot` が来る）は `ScriptedShioriBackend` が panic し、交信の列の照合も外れる。kanade の初回起動の系列の誤りは黙って緑にならない。
- 時刻は注入した Tick だけが進め、駆動の輪は壁時計の上限で括る（今の I1・I2 のまま）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 2 クレートを持たない | C1 | 削除・`areka-ghost/Cargo.toml` | — |
| 1.2 | `Cargo.lock`・告知に項が無い | C1 | `cargo check`・`tools/test-all.ps1 -License` | — |
| 1.3 | `IShiori*`・`InProcHost` の定義と実装が無い | C1・C2 | 削除 | — |
| 1.4 | 新しい警告が出ない | C1 | 検証フック V1 | — |
| 1.5 | 使われなくなった依存を外す | C1 | `areka-ghost/Cargo.toml` | — |
| 1.6 | workspace の `Cargo.toml` を書き換えない | C1 | — | — |
| 2.1 | 結線は `Helper`・`Custom` の 2 つだけ | C2 | `ShioriWiring` | Boundary Map |
| 2.2 | 同じプロセスを選ぶ設定・項目・環境変数が無い | C2 | 検証フック V3 | — |
| 2.3 | 本体のプロセスは SHIORI の DLL を読まない | C2 | 検証フック V3 | Boundary Map |
| 2.4 | helper と差し替え口の振る舞いを変えない | C2 | `boot` の `match` | — |
| 2.5 | 腕を数える試験 2 本は 2 つだけを数えて緑 | C2 | 2 試験の `match` | — |
| 2.6 | `v4_inproc.rs` を変えない | Out of Boundary | — | — |
| 3.1 | 引き継ぎの表を消す前に作る | C9 | 本書の「引き継ぎの表」 | Migration |
| 3.2 | COM・同じプロセスにしか無いものは「引き継がない」 | C9 | 引き継ぎの表 | — |
| 3.3 | 起動〜挨拶〜終了は v4 DLL と実 helper の試験 | C9 | `shiori4_helper_e2e_test.rs` | — |
| 3.4 | DLL が無い・正しくないイメージの失敗は helper の道の試験 | C9 | 引き継ぎの表の行 1（前提 A3） | — |
| 3.5 | 応答の読み分けは共通の読み手の試験 | C9 | `client_tests.rs`・`shiori3_tests.rs`・`shiori4_tests.rs` | — |
| 3.6 | emo2 の挨拶の全順序（演出・交信）を差し替え口で固め続ける | C3・C4 | `emo2_greeting_fixture`・`emo2_greeting_e2e_test` | System Flows |
| 3.7 | 固める試験が無い項目は先に足す | C4・C9 | Migration の段 1 | Migration |
| 3.8 | 撤去の後の全体の試験が緑 | 全部 | 検証フック V2 | — |
| 4.1 | 採取と純関数の試験は今と同じに動く | C5 | `snapshot_capture_test.rs` | — |
| 4.2 | 凍結ファイルを `tests/ghost/` の下へ移し、両方が指す・印の試験も移す | C3・C5 | `FROZEN_ONFIRSTBOOT`・純関数の照合 | — |
| 4.3 | 消えたファイル・クレートを拠り所として名指さない | C5・C8 | 検証フック V4 | — |
| 5.1 | `[envelope]` を v4 のペイロードの記述へ | C6 | `_shared.toml` | — |
| 5.2 | 細部を写さず shiori4 を名前で指す | C6 | `_shared.toml` | — |
| 5.3 | `[meta]` の COM・UTF-16 の記述を直す | C6 | `_shared.toml` | — |
| 5.4 | 目録・`[mapping]`・`[reserved_headers]`・`silence_ruling`・`_manifest.toml` を変えない | C6 | 検証フック V5 | — |
| 5.5 | ukadoc-survey の結果が同じ | C6・C8 | 検証フック V6（前提 A1） | — |
| 5.6 | フォルダとファイルの名前を変えない | C6 | `doc_tree_guard_test.rs` | — |
| 6.1 | §5 が C ABI・別プロセス・並べる道を述べる | C7 | COMPAT §5 | — |
| 6.2 | §5 が禁止の 4 つを今の作りとして述べない | C7 | COMPAT §5 | — |
| 6.3 | §5 は shiori4 を名前で指す | C7 | COMPAT §5 | — |
| 6.4 | §5 の外は §7 の 1 行と §8 の 1 文だけ | C7 | COMPAT §7・§8 | — |
| 6.5 | COMPAT のファイル名を変えない | C7 | `doc_tree_guard_test.rs` | — |
| 7.1 | roadmap の技術の要約 | C8 | `roadmap.md` 478 行 | — |
| 7.2 | roadmap の今の作りを述べる 3 か所 | C8 | `roadmap.md` 477・184・1504 行 | — |
| 7.3 | steering・README・台帳の備考ほか | C8 | Modified Files（文書） | — |
| 7.4 | 残るコードの注記 | C8 | Modified Files（注記） | — |
| 7.5 | コメントの規律に従う | C8 | CLAUDE.md の `## Comments` | — |
| 7.6 | 履歴・着想・調査文書を書き換えない | C8 | Out of Boundary | — |
| 7.7 | 検索の当たりが例外だけ | C8 | 検証フック V4 | — |
| 8.1 | helper の道の振る舞いを変えない | C2 | 検証フック V2 | — |
| 8.2 | 起動の設定から選ばれる結線を変えない | C2 | 腕を数える試験 2 本 | — |
| 8.3 | `multi-ghost-runtime` のファイルに触らない | Boundary | File Structure Plan | — |
| 8.4 | shiori4・v4 DLL・helper・受け側・kanade の列を変えない | Boundary | 検証フック V2 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| C1 COM の面の撤去 | クレートと依存 | 2 クレートと `areka-ghost` の 4 依存を消す | 1.1〜1.6 | cargo（P0） | — |
| C2 結線の 2 腕化 | `areka-ghost` の `runtime` | `ShioriWiring::InProc` と `shiori_inproc` を消す | 1.3, 2.1〜2.5, 8.1, 8.2 | `boot`（P0） | State |
| C3 emo2 の挨拶の資料 | `areka-ghost` の試験の道具 | emo2 のシェルで組む共有ゴーストと凍結した応答 | 3.6, 4.2 | `sample-ghost-kit`（P0）・`areka-parsers`（P1） | Service |
| C4 emo2 の挨拶の e2e | `areka-ghost` の試験 | I1・I2 を差し替え口で回す | 3.6, 3.7 | C3（P0）・`ScriptedShioriBackend`・`Recorder`（P0） | — |
| C5 採取の道具の拠り所 | `areka-ghost` の試験 | 出力の正準の形を凍結ファイルで照らす | 4.1〜4.3 | C3（P0） | — |
| C6 契約の文書の封筒 | `doc/shiori/fragments/` | `[envelope]`・`[meta]` を v4 に | 5.1〜5.6 | — | — |
| C7 COMPAT §5 | `doc/COMPAT_ARCHITECTURE.md` | SHIORI ホスティングを C ABI と別プロセスで書き直す | 6.1〜6.5 | — | — |
| C8 文書と注記の掃除 | steering・README・台帳・注記 | 消えたものの名指しを外す | 4.3, 5.5, 7.1〜7.7 | — | — |
| C9 引き継ぎの表 | 本書 | 消す試験と後を固める試験の対応 | 3.1〜3.5, 3.7 | — | — |

### クレートと結線

#### C1 COM の面の撤去

| Field | Detail |
|-------|--------|
| Intent | `shiori-abi`・`shiori4-testdll` をワークスペースから消し、`areka-ghost` の依存を整える |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6 |

**Responsibilities & Constraints**
- フォルダごと消す。workspace の `Cargo.toml` は members が `crates/*` なので触らない（1.6）。
- `areka-ghost` の `[dependencies]` から `shiori-abi`・`windows`・`windows-core`、`[dev-dependencies]` から `shiori4-testdll` を、その注釈ごと外す（1.5）。`windows-core` の `[workspace.dependencies]` の項は `wintf`・`areka-emo-text` が使うので残る。
- `Cargo.lock` は `cargo check` の結果をそのまま採る。`THIRD-PARTY-NOTICES.md` は `tools/test-all.ps1 -License` で作り直す（手で消さない・1.2）。

**Implementation Notes**
- Validation: V1（警告 0 の比べ）・V4（検索）。
- Risks: 依存を外し忘れると cargo の未使用依存の警告が新しく出る（1.4・1.5）。

#### C2 結線の 2 腕化

| Field | Detail |
|-------|--------|
| Intent | SHIORI の結線を helper と差し替え口の 2 つだけにする |
| Requirements | 1.3, 2.1, 2.2, 2.3, 2.4, 2.5, 8.1, 8.2 |

**Contracts**: State [x]

##### State Management
撤去の後の結線の選択肢（`crates/areka-ghost/src/runtime.rs`）:
```rust
pub enum ShioriWiring {
    Helper { helper_dir: PathBuf },
    Custom(Box<dyn FnOnce() -> Result<Box<dyn ShioriBackend>, String> + Send>),
}
```
- 不変条件: 本体のプロセスで SHIORI の DLL を `LoadLibrary` する道は、どの腕にも無い（読むのは helper の実行体 `areka-shiori-host` だけ）。
- `Helper` の腕（受け側 `GhostHostSink` の結線を含む）と `Custom` の腕は 1 文字も変えない（2.4・8.1）。
- 腕を数える試験 2 本は `Helper`・`Custom` の 2 行だけで網羅になる（2.5）。起動の設定から選ばれる結線の決め（`boot_config` の側）は触らない（8.2）。

**Implementation Notes**
- Integration: `lib.rs` の `pub mod shiori_inproc`・`pub use shiori_inproc::inproc_connect` を外す（`inproc_connect` を使う外のクレートは無い）。
- Validation: V2（全体の試験）・V3（DLL を読む道の確かめ）。
- Risks: `runtime_tests.rs` の InProc の試験を消すとき、直前の `use std::sync::Arc;` を一緒に消すと後の試験が壊れる。

### 試験の道具と試験

#### C3 emo2 の挨拶の資料（`emo2_greeting_fixture.rs`）

| Field | Detail |
|-------|--------|
| Intent | 実採取の emo2 の初回起動の挨拶を試すための、emo2 の実物のシェルで組んだ共有ゴーストと凍結した応答を配る |
| Requirements | 3.6, 4.2 |

**Responsibilities & Constraints**
- `inproc_fixture.rs` の中身を新しいファイルへ移し、DLL の部分（`locate_built_test_dll`・DLL の配置・DLL の鮮度の判定・`locate_returns_existing_built_dll`）を落とす。残すのは emo2 の `shell/master/` のハードリンクの組み立て・共有の錠・起動記録の消去・鮮度の判定（DLL の条件を除く）。
- descript の `shiori,` 行は DLL の在り処を要らない名前（`shiori,dummy.dll`・spine と同じ形）にする。マウントの解決は名前を写すだけで、`Custom` の腕は DLL を探さない。
- 根は `<ワークスペース>\target\test-roots\areka_emo2_greeting_ghost_shared`（古い `areka_shiori4_test_ghost_shared` を再利用しない名前）。
- 凍結した応答は `snapshots/OnFirstBoot.txt` を `include_str!` で読む。ファイルは CRLF のまま保つ（リポジトリの根の `.gitattributes` は `* text=auto eol=lf` なので、置き場の `.gitattributes` の `*.txt -text` が要る）。`Value` を取り出す読みは行末に依らない（`str::lines`）。

**Contracts**: Service [x]

##### Service Interface
```rust
/// 実採取の emo2 の初回起動の挨拶の応答（SHIORI/3.0 の応答の全文）。
pub const FROZEN_ONFIRSTBOOT: &str = include_str!("snapshots/OnFirstBoot.txt");

/// 凍結した応答の `Value` の値（挨拶のさくらスクリプト）。
pub fn frozen_onfirstboot_value() -> String;

/// 錠を持ったままの共有ゴースト。終了の確かめまで持つ。
pub struct SharedGhost { /* 錠と根 */ }
impl SharedGhost { pub fn root(&self) -> &Path; }

pub fn shared_test_ghost() -> SharedGhost;
pub fn try_shared_test_ghost() -> Option<SharedGhost>;
```
- Preconditions: 検体 `emo2` が `sample-ghost-kit` で引ける。
- Postconditions: `root()` の下に `ghost/master/descript.txt` と `shell/master/`（emo2 の実物）があり、`balloon/` は無く、起動記録 `ghost/master/profile/areka` は消えている。
- Invariants: 凍結した応答は `X-Areka-Snapshot: PROVISIONAL` を持たない（この中の試験が固める・4.2）。

**Implementation Notes**
- Validation: 残す試験＝組んだゴーストがマウントを満たし・シェルがあり・バルーンが無い／descript を変えたゴーストは鮮度なし／錠を持つ間は作り直さない、足す試験＝凍結した応答に `PROVISIONAL` の印が無い・200＋`Value` 行を持つ。
- Risks: emo2 のシェルを組む部分を落とすと `\![bind,…]`・`\s[…]` 由来の cue が出ず、期待の列と合わなくなる。

#### C4 emo2 の挨拶の e2e（`emo2_greeting_e2e_test.rs`）

| Field | Detail |
|-------|--------|
| Intent | 実採取の emo2 の挨拶が演出の列（面と文字の両方の受け手・118 件・`(actor, command)` の全順序）と交信の列へ写ることを、DLL を読まずに固める |
| Requirements | 3.6, 3.7 |

**Responsibilities & Constraints**
- `inproc_e2e_test.rs` の I1・I2 を新しいファイルへ移す（I3＝DLL 欠落・不正イメージは移さない・引き継ぎの表の行 1）。I1・I2 は結線だけを差し替える。期待の列（`expected_greeting_sequence`・I2 の交信の 7 件）・駆動の輪・照合はそのまま。
- 偽の SHIORI は spine の `ScriptedShioriBackend`（前提 A2）。台本＝NOTIFY `OnInitialize` Ok → GET `username` 204 → GET `OnFirstBoot` Value（`frozen_onfirstboot_value()`）→ NOTIFY `basewareversion` Ok → NOTIFY `OnClose` Ok → unload `Ok(ExitKind::Clean)`。`OnTranslate` は偽物の既定の 204。
- I1 は `ShioriWiring::Custom` に偽物をそのまま渡す。I2 は `Recorder::new(偽物)` で包んで渡す（`BoxedBackend` は要らない）。
- 試験の名前と注釈から `inproc`・「実 DLL 境界」の語を外す。

**Implementation Notes**
- Integration: `crate::spine_e2e_test::{ScriptedShioriBackend, RecordingSink}`・`crate::recorder::*`・`crate::common::run_bounded_shutdown`・`crate::emo2_greeting_fixture::*`。
- Validation: 移した 2 本が緑であることを、消す試験より先に確かめる（Migration の段 1）。
- Risks: 交信の列の期待は kanade の系列（`OnFirstBoot` が Value なら `OnBoot` を飛ばす・挨拶の前に `OnTranslate`）に依る。kanade が変われば期待を直す（今の I2 と同じ性質）。

#### C5 採取の道具の拠り所（`snapshot_capture_test.rs`）

| Field | Detail |
|-------|--------|
| Intent | 実機で採る応答の出力の正準の形が、移した凍結ファイルと同じ形であることを試験で照らす |
| Requirements | 4.1, 4.2, 4.3 |

**Responsibilities & Constraints**
- 採取の道（`capture_real_pasta_snapshots`・環境変数 2 つの両方があるときだけ動く）と既存の純関数の試験は変えない（4.1）。
- `//!` の「出力の正準形式（`crates/shiori4-testdll/snapshots/OnFirstBoot.txt` と一致）」を移した置き場へ向け、「そのまま `snapshots/` へ drop-in」の置き先も `crates/areka-ghost/tests/ghost/snapshots/` と書く（4.3）。
- 純関数の試験を 1 本足す: `reconstruct_envelope(&ExchangeOutcome::Value(frozen_onfirstboot_value()))` が `FROZEN_ONFIRSTBOOT` とバイトのまま一致する（行末をそろえない。凍結ファイルの CRLF もこの試験が固める。消える `shiori4-testdll` の CRLF の正規化の試験の役目を引き継ぐ）。

### 文書

#### C6 契約の文書の封筒（`_shared.toml`）

| Field | Detail |
|-------|--------|
| Intent | 紙の契約の封筒を、実際に流れる v4 のペイロードの記述へ書き換える |
| Requirements | 5.1, 5.2, 5.3, 5.4, 5.5, 5.6 |

**Responsibilities & Constraints**
- 書き換えるのは `[envelope]` の全部・`[meta]` の `internal_encoding` と `description` の UTF-16 の文・`[meta]` の `high_rate_safe` のキーとその説明の文（消す）・冒頭の注 3 行目だけ。`[mapping]`・`[reserved_headers]`・`silence_ruling`・`events/`・`resources/`・`_manifest.toml` はバイトも変えない（5.4）。
- フォルダとファイルの名前は変えない（5.6・`doc_tree_guard_test.rs` が守る）。
- 形は下の Data Models。

#### C7 COMPAT §5（`doc/COMPAT_ARCHITECTURE.md`）

| Field | Detail |
|-------|--------|
| Intent | SHIORI ホスティングの節を、shiori4 の C ABI と別プロセスの helper で書き直す |
| Requirements | 6.1, 6.2, 6.3, 6.4, 6.5 |

**Responsibilities & Constraints**
- §5 の新しい小見出しと中身:
  1. 「SHIORI4 は shiori4 の C ABI」: SHIORI4 の DLL は上流 `ekicyou/shiori4` の C ABI を出す。v4 のペイロードは SHIORI/3.0 の要求・応答のヘッダ部分（UTF-8）。ABI と host-protocol の中身は shiori4 が正本で、本書は写さない。
  2. 「実体はどの版でも別プロセスの helper」: 本体のプロセスは SHIORI の DLL を読まない。descript.txt の `shiori` から DLL を選び（接尾辞つきの `.x64.dll`・`.arm64.dll` を先に）、その機械の種類の helper（`areka-shiori-host.{x86,x64,arm64}.exe`）が読む。同じプロセスで SHIORI を動かす道は、設定にも descript.txt にも無い。SHIORI からの問い合わせ・post は shiori4 の host-protocol で helper 越しに本体へ届く。
  3. 「v4 と過去互換を helper の道に並べる」: v4 の DLL と SHIORI/3.0・2.x の DLL（32bit を含む）を同じ helper の道に並べ、読み込みの後の判定で話し方を分ける（`shiori_get_api` の有無で v4、`GET Version` で 3.0／2.x）。今の「過去互換経路」の正しい項（`LoadLibraryExW` の旗・`load` へ渡すフォルダの形・版の判定・`WM_COPYDATA`・HGLOBAL の所有・SAORI の同居・自前のメッセージループ・`OnSecondChange` の問い合わせ）はここへ残す。「64bit areka 側で早期に HSTRING(UTF-16) →」の項は「64bit areka 側で Charset ヘッダ解析 → charset 符号化バイト列」へ直す。
  - 「文字列と WinRT の切り分け」の小見出しは HSTRING の取り回しだけを述べるので外す（6.2）。
- §7: SHIORI の 1 行から「`IShiori`/`IShioriHost` のメソッド面、」を外す。§8: 「プロパティの名前の英字の大小」の行の「`InProcHost`（`crates/areka-ghost/src/shiori_inproc.rs`）の自前の表は sylphya の外で対象外。」を外す。§8 のほかの行には触らない（6.4）。
- ファイル名は変えない（6.5）。

#### C8 文書と注記の掃除

| Field | Detail |
|-------|--------|
| Intent | 今の作りを述べる文書とコードの注記から、消えたクレートと同じプロセスの道の名指しを外す |
| Requirements | 4.3, 5.5, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7 |

**Responsibilities & Constraints**
- 直す先は File Structure Plan の「直す（注記）」「直す（文書）」の全部。コメントは消すか事実だけに直し、経緯（「消した」「前は」）・spec 名・要件番号を書かない（7.5）。`pub` の項目の `///` の 1 行目は日本語 1 行のまま残す。
- `roadmap.md` の計画の行・履歴の文書・`doc/ideas/`・先進坑・`doc/ukadoc-coverage/` の調査文書は触らない（7.2・7.6）。調査文書の「`IShiori` の in-proc 化」と他の spec の brief の古い記述は、完了のとき（`/kiro-complete` の未解決問題の棚卸）に持ち主の brief へ申し送る。
- 台帳の `note` を直した後は、全体の試験の ukadoc-survey の段で台帳の読みと書き戻しが通ることを確かめる（5.5・前提 A1）。

#### C9 引き継ぎの表

| Field | Detail |
|-------|--------|
| Intent | 消す試験の一本一本が固めていたことと、撤去の後にそれを固める試験の対応を、試験を消す前に固定する |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 3.7 |

**引き継ぎの表**（実装は Migration の段 1 で右の列の試験が在り緑であることを確かめてから消す）

| # | 消す試験 | 固めていたこと | 撤去の後に固める試験 | 判定 |
|---|---|---|---|---|
| 1 | `shiori_inproc_tests` の `missing_dll_returns_err`・`invalid_image_returns_err`、`inproc_e2e_test` の I3 の 2 本 | DLL が無い・正しくないイメージで読み込みが失敗し、`error!` 付きの `Err` になる | `areka-ghost` の `shiori_wiring.rs` の `unselectable_dll_fails_at_selection_with_skip_warnings`（候補の欠落と非 PE を飛ばし ERROR 1 行・閉包は `Err`）・`areka-shiori-client` の `helper_select_tests.rs` の `select_no_candidate_present_is_no_usable_candidate`・`select_skips_non_pe`・`select_skips_truncated_as_unreadable`・`areka-shiori-host` の `window_load_ack_tests.rs` の `a_missing_dll_acks_0_and_the_open_failure_is_logged`・`v4_load_failure_acks_0_and_is_logged`・`areka-shiori-client/tests/shiori_load_e2e.rs` の ③・接続の失敗が kanade の Fault へ倒れる spine の S2 | 引き継ぐ（組み合わせで固まる・前提 A3） |
| 2 | `shiori_inproc_tests` の `unresolved_symbol_returns_err`・`happy_path_loads_and_resolves_factory` | `shiori_factory` の解決 | — | 引き継がない（COM の面と一緒に消える） |
| 3 | `shiori_inproc_tests` の `a_relative_dll_path_is_refused`・`inproc_connect_accepts_a_relative_mount_folder` | 相対の DLL パスを読まない・マウントのフォルダを絶対へ整える | `areka-shiori-host` の `shiori_proxy_tests.rs` の `a_relative_dll_path_is_refused`・`areka-ghost` の `shiori_wiring_version_tests.rs` の `helper_load_dir_is_absolute_backslashed_with_one_trailing_separator`・`real_connect_spawns_with_the_shaped_dir_and_labels_from_the_original` | 引き継ぐ |
| 4 | `shiori_inproc_adapter_tests` の `map_*`（200＋Value・Value の無い 200・204・400・500・ErrorLevel 付きの 200・読めない応答） | 応答の読み分け | `areka-shiori-client` の `client_tests.rs` の `map_get_result_*`・`shiori3_tests.rs` の `parse_empty_is_parse_error`・`parse_garbage_status_line_is_parse_error`・`parse_without_status_line_is_parse_error`・`shiori4_tests.rs` の Parse の 4 本 | 引き継ぐ（共通の読み手） |
| 5 | `shiori_inproc_adapter_tests` の `map_pending_is_parse_error_defensive`・`map_error_hresult_is_parse_error` | `SHIORI_S_PENDING`・失敗の HRESULT の写し | — | 引き継がない（HRESULT ごと消える） |
| 6 | `shiori_inproc_adapter_tests` の `adapter_roundtrips_through_real_ishiori`・`inproc_connect_missing_file_fails_immediately` | 実 `IShiori` 越しの往復・`shiori.file` が無いと即失敗 | 往復＝`shiori4_helper_e2e_test.rs`・`v4_inproc.rs`。`file` が無い＝`shiori_wiring.rs` の `missing_shiori_file_fails_immediately_without_spawning` | 往復の IShiori の部分は引き継がない・往復と即失敗は引き継ぐ |
| 7 | `shiori_inproc_headers_tests`（3 本） | 同じプロセスの道の要求が `request_of` と同じバイト列・応答の `SecurityLevel` の生の値 | `client_tests.rs` の `map_get_reply_carries_the_raw_security_level`・`map_get_reply_keeps_the_judgment_order`・`request_of` を使う helper の道の試験 | 生の値は引き継ぐ・「2 つの道が同じ」は道が 1 つになるので引き継がない |
| 8 | `shiori_inproc_host_tests`（4 本） | `IShioriHost` の GetProperty・SetProperty・Raise・Complete | — | 引き継がない（v4 の問い合わせ・post は `shiori4_host_sink_e2e_test.rs`・`host_request_sink_*_tests.rs` が別に固めている） |
| 9 | `runtime_tests.rs` の `inproc_wiring_boots_drives_and_shuts_down_through_real_test_dll` | `boot()` で DLL を越えて挨拶が演出へ届き、`shutdown` が通る | `shiori4_helper_e2e_test.rs` の `shiori4_v4_ghost_boots_greets_and_shuts_down_through_the_real_helper`（`Custom(real_connect)`）・`shiori4_helper_wiring_with_the_ghost_host_sink_shuts_down_within_the_bound`（本番の `ShioriWiring::Helper`）。helper が無ければ建て方を書いて panic する | 引き継ぐ（3.3） |
| 10 | `inproc_e2e_test.rs` の I1 | 実採取の emo2 の挨拶（118 件の cue）が面と文字の受け手へ全順序で届き、`at` が減らず、正常に終わる | `emo2_greeting_e2e_test.rs` の I1 の後継（差し替え口） | **足す**（3.6・3.7） |
| 11 | `inproc_e2e_test.rs` の I2 | 同じ一周の交信の列（7 件） | `emo2_greeting_e2e_test.rs` の I2 の後継（差し替え口＋`Recorder`） | **足す**（3.6・3.7） |
| 12 | `inproc_fixture.rs` の `locate_returns_existing_built_dll` | 建てた COM の DLL の在り処 | — | 引き継がない（DLL ごと消える） |
| 13 | `inproc_fixture.rs` の残り 3 本 | 共有ゴーストの組み立て・鮮度・錠 | `emo2_greeting_fixture.rs` の同じ 3 本（DLL の条件を外す） | 引き継ぐ |
| 14 | `shiori4-testdll` の `snapshot.rs` の印の試験（`no_snapshot_carries_provisional_marker_after_real_capture`）と 200＋`Value` 行の試験 | 凍結した応答に `PROVISIONAL` が無い・形が正しい | `emo2_greeting_fixture.rs` の 2 本（4.2） | 引き継ぐ |
| 15 | `shiori4-testdll` の CRLF の正規化・ReplayBrain の要求の読み・locate の単体試験 | 試験用の COM の DLL の中身 | — | 引き継がない（DLL ごと消える。読む側は行末に依らない） |
| 16 | `shiori-abi/tests/mock_brain_roundtrip.rs` | COM の往復 | — | 引き継がない |

## Data Models

### Data Contracts & Integration（`doc/shiori/fragments/_shared.toml`）

`[envelope]`（全部を置き換える）:

| キー | 値 | 意味 |
|---|---|---|
| `protocol` | `"shiori4"` | 正本は上流 `ekicyou/shiori4` |
| `payload` | `"shiori3-headers"` | v4 のペイロードは SHIORI/3.0 の要求・応答のヘッダ部分 |
| `encoding` | `"utf-8"` | v4 のペイロードの文字コード |
| `description` | 日本語の説明 | v4 のペイロードは SHIORI/3.0 の要求・応答のヘッダ部分（UTF-8）で、正本は shiori4 の ABI と host-protocol の文書。本書は細部を写さない。本表の `[mapping]`・`[reserved_headers]` はそのヘッダの意味名と予約名を述べる |

- JSON-RPC 2.0 のキー（`method_source`・`params_style`・`correlation`・`immediate_result`・`error_failure`・`deferred`・`raise_notification`・`batch`）と `IShiori`／`IShioriHost` への写しは置かない（5.1）。
- `[meta]`: `"internal_encoding" = "utf-8"`。`description` の「正準 content の内部表現は常に UTF-16（HSTRING・shiori-com 整合）であり charset 概念を持たない。」を「正準 content の内部表現は UTF-8（v4 のペイロードと同じ）であり charset 概念を持たない。」へ。`"high_rate_safe" = true` のキーと、`description` の「高レート通信余地（D6）を阻害しない封筒設計である旨を宣言する（high_rate_safe・要件 9.3）。」の文を消す（宣言の根拠だった JSON-RPC のまとめ送り `batch` が封筒ごと消え、v4 のペイロードの設計は shiori4 の持ち物になる）。ほかのキーと文は変えない（5.3）。
- 冒頭の注 3 行目「Generated deterministically; do not hand-edit.」を「No generator exists; edit by hand and keep _manifest.toml's merge order.」へ（前提 A4）。
- 読むコードは 0 なので、壊れる道具は無い。TOML として読めることは実装の確かめで 1 回読む。

## Error Handling

- 本 spec は新しい失敗の道を足さない。消す道（`inproc_connect` の `error!`＋`Err`）の役目は、helper の道の選び分けと helper の読み込みの失敗の記録（引き継ぎの表の行 1）がすでに持つ。
- 記録の文の変化は kanade の `shiori_unblock_unavailable` の文 1 つだけ（`event` 名は変えない・解く手の無い backend が待ちを続けるという振る舞いも変えない）。

## Testing Strategy

### 単体（`areka-ghost` の試験のバイナリ `ghost` の中の純関数と道具）
- `emo2_greeting_fixture`: 凍結した応答に `X-Areka-Snapshot: PROVISIONAL` が無い／200＋`Charset: UTF-8`＋`Value` 行を持つ（4.2）。
- `emo2_greeting_fixture`: 組んだゴーストがマウントを満たし・emo2 のシェルがあり・バルーンが無い／descript を変えると鮮度なし／錠を持つ間は作り直さない（3.6 の土台）。
- `snapshot_capture_test`: `reconstruct_envelope` の Value の出力が凍結ファイルとバイトのまま一致する（CRLF を含む・4.2）。既存の純関数の試験 5 本はそのまま（4.1）。

### 統合（差し替え口の一周）
- `emo2_greeting_e2e_test` の I1 の後継: 118 件の挨拶の cue が面と文字の受け手へ `(actor, command)` の全順序で届き、`at` が減らず、`shutdown` が `Ok`（3.6）。
- `emo2_greeting_e2e_test` の I2 の後継: 交信の列が OnInitialize → username(204) → OnFirstBoot(Value) → OnTranslate(204) → basewareversion → OnClose → Unload(Clean) の全順序で、同じ一周の演出の列も I1 と同じ（3.6）。
- 腕を数える試験 2 本（`areka-session`・`areka`）: `Helper`・`Custom` の 2 つだけで緑（2.5・8.2）。

### E2E（残る道・変えない）
- `shiori4_helper_e2e_test.rs` の 2 本（実 helper と試験用の v4 DLL の起動〜挨拶〜終了・本番の `ShioriWiring::Helper`）が緑のまま（3.3・8.1）。
- `shiori4_host_sink_e2e_test.rs`・spine の S1〜S7・`real_pasta_test.rs`（環境変数がなければ黙って飛ぶ）が緑のまま（2.4・8.4）。

### 検証フック（実装と完了で回す）
- **V1**（1.4・1.5）: `cargo check --workspace --all-targets` と `cargo clippy --workspace --all-targets` の警告が、撤去の前（main）と比べて増えない（未使用依存の警告 0）。
- **V2**（3.8・8.1・8.4）: 全体の試験 `tools/test-all.ps1`（完了のときは `-Format -License`）が、消した試験を除いて緑。
- **V3**（2.2・2.3）: `git grep -n -E "AREKA_[A-Z_]*INPROC|ShioriWiring::InProc"` が 0 件、SHIORI の DLL を `LoadLibrary` するのが `crates/areka-shiori-host/`（helper の実行体）と試験の道具だけ。
- **V4**（4.3・7.7）: 次の検索の当たりが、`roadmap.md` の計画の行（108・112・255・325・352 行）だけになる。
  ```
  git grep -n -E "shiori-abi|shiori_abi|shiori4-testdll|shiori4_testdll|ShioriWiring::InProc|InProcHost|shiori_inproc|inproc_connect|IShiori|in-proc([^e]|$)" -- . ':!.kiro/specs' ':!.kiro/steering/roadmap-history.md' ':!doc/archive' ':!doc/roadmap-overview-2026-10-16.html' ':!doc/ideas' ':!crates/pilot/examples' ':!doc/ukadoc-coverage/briefing.md' ':!doc/ukadoc-coverage/linkage.md' ':!doc/ukadoc-coverage/roadmap-draft.md' ':!crates/areka-shiori-testdll-v4/src/locate_tests.rs'
  ```
  大文字と小文字は区別する（`SHIORI_ABI_VERSION` は別物）。`in-proc` は語として探し、`in-process` は当てない（前提 A6）。
- **V5**（5.4）: `git diff main -- doc/shiori/fragments/` の変化が `_shared.toml` の `[envelope]`・`[meta]`（`internal_encoding`・`high_rate_safe`・`description` の 2 文）と冒頭の注だけ。
- **V6**（5.5）: 全体の試験の ukadoc-survey の段（検査と台帳の読み書き）が撤去の前と同じ結果で通る。

## Migration Strategy

```mermaid
graph TD
    S1[1 add frozen copy and emo2 greeting fixture and e2e on Custom and confirm green] --> S2[2 confirm successor tests in mapping table exist and pass]
    S2 --> S3[3 remove InProc arm and shiori_inproc and inproc tests and wiring test lines]
    S3 --> S4[4 delete two crates and areka-ghost deps then cargo check updates Cargo.lock]
    S4 --> S5[5 envelope and meta and COMPAT and docs and annotations]
    S5 --> S6[6 verification hooks V1 to V6]
```

- 凍結ファイルの写し方（段 1）: 置き場の `.gitattributes`（`*.txt -text`）を先に置いてから、`git show HEAD:crates/shiori4-testdll/snapshots/OnFirstBoot.txt` か `cp` でバイトを写し、`git ls-files --eol` が `i/crlf` を示すことを確かめる。
- 段 1・段 2 が段 3 より先（3.1・3.7）。段 1 は足すだけで、古い試験と `shiori4-testdll` はまだ在る（凍結ファイルは写しを置き、元は段 4 でクレートごと消える）。新旧の共有ゴーストは根と錠が別なので並んで走ってよい。
- 戻すときは git の差分を戻すだけ（データの移行は無い）。

## Open Questions / Risks

設計討議で決めたこと（2026-12-04・全議題を推奨案で承認）:
- **A1**（5.5・解決済み）: 要件 5.5 の括弧を「台帳の `note` の文のほかは触らない」へ直した（要件 7.3 の台帳の `note` の直しと食い違わない）。ukadoc-survey は `note` を読んで書き戻すだけで判定に使わないので、結果は同じ（V6 で確かめる）。
- **A2**（3.6・確定）: 偽の SHIORI は今ある `ScriptedShioriBackend` を使い、新しい再生の偽物（GET は凍結に在れば Value・無ければ 204）は足さない。台本と I2 の期待の列が同じ呼び出しを二度書くが、試すのは kanade の系列の順と演出への写りで、台本に無い呼び出しは panic で見つかる。
- **A3**（3.4・確定）: DLL が無い・正しくないイメージの起動の失敗は、`real_connect` の閉包・選び分け・helper の単位の試験と spine の S2 の組み合わせで固まっているとし、本番の `boot()` から `Helper` の腕で DLL の欠落を通す e2e は足さない。
- **A4**（5.1・確定）: `_shared.toml` の冒頭の「do not hand-edit」を手で保守する旨へ直す。`_manifest.toml` の同じ注と `doc/anchor-compat.md`・`doc/choice-cascade-compat.md` の「`fragments/` は生成物」の記述は、本 spec が触らない目録の話なので変えない。
- **A5**（7.1・7.7・確定）: `roadmap.md` 1530 行（起票しない S1 の記録）と 478 行（技術の要約）は計画の行に当たらない。1530 行は「`IShioriHost`」を「COM の受け口」へ、478 行は経緯の括弧書きを外す。478 行の「本番は未配線」は事実と違う（本番の起動の設定は `ShioriWiring::Helper` を選ぶ）ので、同じ行の直しで事実に合わせる。
- **A6**（7.7・確定）: 検索の語 `in-proc` は語として探し、`in-process`（`tech.md` 88 行の i686 の試験・`crates/areka/src/runtime_tests/spine.rs`・`tools/perf/`）は当てない。`doc/emo2-conformance-scope.md` 11 行の「in-proc 不可」は要件 7.3 の並びに無いが、7.7 の検索に当たるので言い換える。
- **A7**（Non-Goals・確定）: `areka-shiori-client` の `map_get_reply`・`request_of` は `pub` のまま説明だけ直す（公開の口を狭めるのは要件 8.4 の「変えない」に寄せて見送る）。
- **A8**（5.3・確定）: `[meta]` の `high_rate_safe` のキーと説明の文は消す（C6・Data Models）。根拠の JSON-RPC の `batch` が消え、v4 のペイロードは shiori4 の持ち物なので、areka が宣言する事柄ではなくなる。読むコードは 0。

危険:
- `areka-ghost` の 4 依存の外し忘れ → V1 で見つかる。
- `runtime_tests.rs` の `use std::sync::Arc;` の消し過ぎ → コンパイルで見つかる。
- emo2 のシェルを組む部分を落とす → I1・I2 の後継が赤で見つかる。
- 凍結ファイルの移しで行末が変わる → 新しい置き場に `.gitattributes`（`*.txt -text`）を先に置き、`git ls-files --eol` で確かめる。変わっても `reconstruct_envelope` とのバイトの照合が赤で見つける。
