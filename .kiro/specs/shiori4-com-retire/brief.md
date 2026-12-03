# Brief: shiori4-com-retire

> 起票: 2026-11-29（棚卸㊻で `shiori4-api` から分割）。`shiori4-api` の 3 本の直列の 3 本目＝① `shiori4-api` → ② `shiori4-host-requests` → ③ この spec。中身は `.kiro/specs/completed/shiori4-api/brief.md` の「開発者の決定（2026-10-23）」1〜3 から移したもの。区分 C。版は v0.2.0。

## Problem
areka には COM の `IShioriFactory`／`IShiori`／`IShioriHost`（`crates/shiori-abi/`）と JSON-RPC の紙の契約（`doc/shiori/fragments/_shared.toml` の封筒）があるが、どちらも本番の経路に現れず、第三者が SHIORI を書く拠り所にもならない。開発者はこの COM の原案を、OS を問わず C ABI で呼べる形に作り直した（`ekicyou/shiori4`）。areka の側の古い原案は、それに置き換えないと二重の正本になる。

## Current State
2026-11-29 の調べ（main `23083eb1`・コードは読んだだけ）。着手のときに調べ直すこと。

- COM の面 `crates/shiori-abi/`（依存元は `crates/areka-ghost`・`crates/shiori4-testdll`）。`IShioriHost` の実装 `InProcHost` は `crates/areka-ghost/src/shiori_inproc.rs`（610 行）にあり、本番に届かない。
- `ShioriWiring::InProc`（x64 の DLL を同じプロセスに読む）を通るのはテスト用の `crates/shiori4-testdll` だけ。descript.txt から選ぶ道は無い。列挙と結線は `crates/areka-ghost/src/runtime.rs`（68・69 行の `InProc`・708・709 行の `inproc_connect`）、公開は `crates/areka-ghost/src/lib.rs`（21・42・72 行）。
- InProc を使うテスト: `crates/areka-ghost/src/shiori_inproc_{tests 218, adapter_tests 241, headers_tests 64, host_tests 81}.rs`・`runtime_tests.rs` の 269 行からの InProc の統合テスト（実際に建てた x64 の `shiori4_testdll.dll` で boot）・`crates/areka-ghost/tests/ghost/{inproc_e2e_test 963, inproc_fixture 404}.rs`。`tests/ghost/snapshot_capture_test.rs` は出力の形を `crates/shiori4-testdll/snapshots/OnFirstBoot.txt` と一致させると書いている。
- `doc/shiori/fragments/` は封筒（`_shared.toml`・JSON-RPC 2.0）と、イベントと資源の目録（446 項目）の 2 つ。目録は `crates/ukadoc-survey/src/evidence/resolve.rs` が読む。封筒を読むコードは無い。
- `doc/COMPAT_ARCHITECTURE.md` §5（「SHIORI ホスティング（T3）」）と `.kiro/steering/roadmap.md` の技術の要約は「SHIORI 内部唯一 ABI＝`IShiori`（COM, HSTRING/UTF-16）」のまま。
- `cargo check --workspace --all-targets` に `shiori-abi` の manifest の警告「unused dependency `windows`」（`crates/shiori-abi/Cargo.toml` の `[dependencies.windows]`・features `Win32_System_Com`）が 1 件出ている（`shiori4-api` の「申し送り（runtime-crate-split より）」）。

## Desired Outcome
- **SHIORI4 は shiori4 の C ABI**。areka は自前の COM の面（`crates/shiori-abi/`）とテスト用の COM の DLL（`crates/shiori4-testdll/`）を持たない。
- **SHIORI の実体は、どの版でも別プロセスで動く**（決定 3）。areka の本体のプロセスは SHIORI の DLL を読まない。`ShioriWiring::InProc` の道は無くなる。
- `doc/shiori/fragments/_shared.toml` の封筒は「v4 のペイロード＝SHIORI/3.0 のヘッダ部分（正本は shiori4）」へ書き換わる。目録（events・resources）は `ukadoc-survey` が読むので残す。
- `doc/COMPAT_ARCHITECTURE.md` §5 と roadmap の技術の要約が、C ABI の SHIORI4 と「並べる」経路を書いている。
- `shiori-abi` の `windows` の警告は、撤去と一緒に消える。

## Approach
- **COM の面を消し、shiori4 へ完全に移る**（決定 1）。`crates/shiori-abi/` と `crates/shiori4-testdll/` を消し、`IShioriHost` の残りの実装（`shiori_inproc.rs` の `InProcHost`）も消す。テスト用の v4 DLL は ① `shiori4-api` が `shiori4::Ghost` で作り直したものを使う。
- **消すテストが固めていたこと**（実際の DLL の境目を越える起動〜挨拶〜終了）が、① のテスト用の v4 DLL の道で固まっていることを確かめてから消す。`snapshot_capture_test.rs` の出力の形の拠り所は、消える `shiori4-testdll/snapshots/` から移す。
- **JSON-RPC の封筒もやめる**（決定 2）。446 項目の目録は ukadoc-survey が読むので残す。
- **同じプロセスで SHIORI を動かす道は、設定の項目も選ぶ道も作らない**（決定 3）。同じプロセスで回すのはテストの道具に限り、それは ① の helper の中身の切り出しが持つ。

## Scope
- **In**:
  - `crates/shiori-abi/`・`crates/shiori4-testdll/`・`shiori_inproc.rs` とそのテスト・`ShioriWiring::InProc` の道・InProc のテスト（`runtime_tests.rs` の InProc の統合テスト・`tests/ghost/{inproc_e2e_test,inproc_fixture}.rs`）の撤去。
  - 封筒の書き換え（決定 2）。
  - `doc/COMPAT_ARCHITECTURE.md` §5・roadmap の技術の要約の書き直し。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- 撤去（crate 2 つ・`areka-ghost` の InProc の道とテスト）。
- 文書（封筒・COMPAT §5・roadmap の技術の要約）。

## Out of Boundary
- v4 の helper・IPC の札・テスト用の v4 DLL を作ること（① `shiori4-api`）。
- 本体の受け側と kanade の待ちの列（② `shiori4-host-requests`）。
- イベントと資源の目録（446 項目）の中身。
- SHIORI4 の ABI と host-protocol の中身を決めること（正本は shiori4 リポジトリ）。

## Upstream / Downstream
- **Upstream**: ① `shiori4-api`（テスト用の v4 DLL の道・`Cargo.lock` の席と `areka-ghost/src/runtime.rs` で重なる）。② `shiori4-host-requests`（列の順だけ）。
- **Downstream**: 無し。

## Existing Spec Touchpoints
- **Extends**: なし（完了済みの `shiori-com`・`shiori-protocol`・`shiori4-test-ghost`・`host32-shiori-load` の COM と JSON-RPC の部分を C ABI に置き換える後始末）。
- **Adjacent**:
  - ① `shiori4-api`: `Cargo.lock` の席・`crates/areka-ghost/src/runtime.rs`。
  - ② `shiori4-host-requests`: kanade のファイルでは重ならない。② の受け側を `crates/areka-ghost` に置いて `runtime.rs`・`lib.rs` で結線するなら、または `Cargo.lock` を触るなら重なる。
  - `clippy-199-lints`: `crates/shiori-abi/` を受け持ちに挙げている。撤去でその行は消える。

## Constraints
- **優先度**: 区分 C（`shiori4-api` を開発者が 10-10 に区分 C と決めた）。版は v0.2.0。
- **着手の条件**: ① `shiori4-api` の着地（テスト用の v4 DLL の道）。
- 1,000 行に近い `inproc_e2e_test.rs`（963 行）は撤去で消える。
- 要件定義のモデル: Opus。

## 2026-11-29 棚卸㊻の測定（main 23083eb1）
- **触るファイル**: `crates/shiori-abi/`（消す）・`crates/shiori4-testdll/`（消す）・`crates/areka-ghost/src/{shiori_inproc 610, shiori_inproc_tests 218, shiori_inproc_adapter_tests 241, shiori_inproc_headers_tests 64, shiori_inproc_host_tests 81}.rs`（消す）・`crates/areka-ghost/src/{runtime 857, runtime_tests 827, lib}.rs`・`crates/areka-ghost/Cargo.toml`・`crates/areka-ghost/tests/ghost/{inproc_e2e_test 963, inproc_fixture 404}.rs`（消す）・`tests/ghost/snapshot_capture_test.rs`（拠り所の書き換え）・`doc/shiori/fragments/_shared.toml`・`doc/COMPAT_ARCHITECTURE.md` §5・`.kiro/steering/roadmap.md` の技術の要約・`Cargo.lock`。
- **規模**: 4〜6。
- **先に要るもの**: ① `shiori4-api`（テスト用の v4 DLL の道で固まってから消す）。② とは働きの待ちは無い。
- **同じウェーブに置けない相手**: ①（`Cargo.lock` の席・`runtime.rs`）。② は受け側の置き場と `Cargo.lock` しだい＝決まるまでは列の順どおり ② の後。`doc/COMPAT_ARCHITECTURE.md` は §5 だけで、§8 の表に足す spec とは別の節。
- **席**: `Cargo.lock` の席を使う（`shiori-abi`・`shiori4-testdll` を外す）。emo-text の席は使わない。
- **優先度の区分**: C。版は v0.2.0。
- **要件定義のモデル**: Opus（撤去と文書）。
- **議題の候補**: ⑴ `snapshot_capture_test.rs` の出力の形の拠り所をどこへ移すか。⑵ `crates/pilot/examples/pilot-windows-rs-next/q6-com/src/shiori.rs` の注釈が `shiori-abi` の `error.rs` を名指ししている（写しの見本・本番でない）を直すか。
