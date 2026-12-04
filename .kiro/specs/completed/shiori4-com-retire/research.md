# ギャップ分析: shiori4-com-retire

> 調べたのは 2026-12-04・本ブランチ（main `d16eee65` の上の `77afda77`）。コードは読んだだけ。確かめのために `cargo check -p shiori-abi -p shiori4-testdll -p areka-ghost --all-targets` を 1 回だけ回した（警告 0 件）。
> 本書は分析と選べる案を並べる。決めは要件討議と設計で行う。

## 1. 要約

- **撤去そのものは小さく閉じる**。`ShioriWiring::InProc` を選ぶ本番の道は無く（`areka`・`areka-session` に現れるのは結線の腕を数える試験 2 本の `match` の 1 行ずつだけ）、`inproc_connect` を呼ぶのは `areka-ghost` の中だけ。消すと `areka-ghost` の `windows`・`windows-core` の依存が使われなくなるので、一緒に外す必要がある。
- **消す試験が固めていたことの大半は、すでに残る道で固まっている**。DLL の境目を越える起動〜挨拶〜終了（`shiori4_helper_e2e_test.rs`）、応答の読み分け（`areka-shiori-client` の `client_tests.rs`・`shiori3_tests.rs`）、DLL が無い・正しくないイメージ（`shiori_wiring.rs` の `unselectable_dll_fails_at_selection_with_skip_warnings`・`helper_select_tests.rs`・`window_load_ack_tests.rs`）、相対パスの断り（`shiori_proxy_tests.rs`）。**残る穴は 1 つだけ**＝実採取の emo2 の挨拶を演出の列と交信の列へ全順序で照らす釘（`inproc_e2e_test.rs` の I1・I2）。これは DLL の境目に依らないので、差し替え口（`ShioriWiring::Custom`）へ移せる。
- **要件の前提が 2 つ崩れている**。⑴ `shiori-abi` の「unused dependency `windows`」の警告は 11-21 の PR#486 で既に消えている（要件 1.4 は今すでに満たされている）。⑵ `doc/shiori/fragments/` を読むコードはリポジトリのどこにも無い（`ukadoc-survey` が読むのは `doc/ukadoc-coverage/catalog.toml`。`resolve.rs` は説明文で名を挙げているだけ）。要件 5.5 は空の条件になる。
- **検索 0 件の要件（7.7）と「触らない」の要件（6.4）がぶつかる**。`doc/COMPAT_ARCHITECTURE.md` §8 の 1 行が `InProcHost`（`crates/areka-ghost/src/shiori_inproc.rs`）を名指しし、`.kiro/steering/roadmap.md` のウェーブ表・台帳・席の表・制約の行も消える名を持つ。どちらも 7.7 の例外に入っていない。
- **工数 S・危険 低**。新しい働きは足さない。手間の中心は I1・I2 の差し替え口への移し替え（emo2 のシェルを組む部分を残す）と、文書と注記の掃除。

## 2. 今の姿（調べた事実）

### 2.1 消す対象と、外からの参照

| 対象 | 行数 | 外からの参照 |
|---|---|---|
| `crates/shiori-abi/`（`interface.rs`・`ergonomic.rs`・`error.rs`・`outcome.rs`・`tests/mock_brain_roundtrip.rs`） | — | `areka-ghost`（`[dependencies]`）・`shiori4-testdll` |
| `crates/shiori4-testdll/`（`lib.rs` 413・`request.rs` 305・`snapshot.rs` 230・`locate.rs` 177・`snapshots/OnFirstBoot.txt`） | 1,125 | `areka-ghost`（`[dev-dependencies]`・cdylib の取り込みの順のため） |
| `crates/areka-ghost/src/shiori_inproc.rs` と単体試験 4 本（`_tests` 218・`_adapter_tests` 241・`_headers_tests` 65・`_host_tests` 81） | 1,215 | `lib.rs`（`pub mod shiori_inproc`・`pub use shiori_inproc::inproc_connect`）・`runtime.rs`（`ShioriWiring::InProc` の腕） |
| `runtime_tests.rs` の InProc の統合試験（`inproc_wiring_boots_drives_and_shuts_down_through_real_test_dll`） | 約 60 | `crate::shiori_inproc::tests::dll_ghost` を使う。**直前の `use std::sync::Arc;` は後の試験（`MemBackend` の行）も使うので残す** |
| `tests/ghost/inproc_e2e_test.rs`（I1・I2・I3） | 963 | `tests/ghost.rs` の `mod` 宣言と注釈 |
| `tests/ghost/inproc_fixture.rs`（DLL の locate と、emo2 の実物のシェルを組む共有ゴースト） | 404 | `inproc_e2e_test.rs` だけ |

- `ShioriWiring` を網羅して `match` するのは `runtime.rs` の `boot` と、試験 2 本（`crates/areka-session/src/boot_config_ghost_wiring_tests.rs`・`crates/areka/src/session_tests/boot_config_module_policy_tests.rs`）の `ShioriWiring::InProc => "InProc"` の 1 行ずつ。腕を消すとこの 2 行が型の誤りになるので、必ず消す（要件 2.5 のとおり）。
- 本番から `InProc` を選ぶ道（設定・descript.txt・環境変数）は今も無い（`AREKA_*INPROC*` の類も無い）。要件 2.2 は撤去の前から満たされていて、撤去で変わらない。
- `windows`・`windows-core` を `areka-ghost` で使うのは `shiori_inproc.rs` だけ（ほかは `std::os::windows`）。`Cargo.toml` の注釈も「task 2.1（InProcLibrary）」「task 2.2（InProcHost）」で、この 2 依存は InProc のためだけに入っている。撤去後に残すと、cargo の未使用依存の警告が新しく出る（要件 1.5 の当たり）。
- `tests/ghost/recorder.rs` は `#![allow(dead_code)]` なので、`inproc_e2e_test.rs` が消えても未使用の警告は出ない。`common.rs` の `run_bounded_shutdown`・`spine_e2e_test.rs` の `RecordingSink` は残る試験も使う。
- workspace の `Cargo.toml` は members が `crates/*` で、`[workspace.lints]` も無い。クレートを消しても触らない（要件 1.6 は自然に満たされる）。
- `tools/`・`.github/`・`about.toml`・`deny.toml` に消える名前は無い。`THIRD-PARTY-NOTICES.md` は `tools/test-all.ps1 -License` の `cargo about generate` で作り直す（3258・3259 行の 2 項が抜ける）。

### 2.2 消す試験が固めていたことと、撤去の後にそれを固める試験（要件 3.1 の表の下書き）

| 消す試験 | 固めていたこと | 撤去の後に固める試験 | 判定 |
|---|---|---|---|
| `shiori_inproc_tests` の `missing_dll_returns_err`・`invalid_image_returns_err`・I3-①② | DLL が無い・正しくないイメージで読み込みが失敗し、`error!` 付きの `Err` になる（panic しない） | `shiori_wiring.rs` の `unselectable_dll_fails_at_selection_with_skip_warnings`（候補の欠落＋非 PE を飛ばし、`shiori_dll_unselectable` の ERROR を 1 行・閉包は `Err`）・`helper_select_tests.rs` の `select_no_candidate_present_is_no_usable_candidate`・`select_skips_non_pe`・`select_skips_truncated_as_unreadable`・`areka-shiori-host` の `window_load_ack_tests.rs` の `a_missing_dll_acks_0_and_the_open_failure_is_logged`・`v4_load_failure_acks_0_and_is_logged`・`areka-shiori-client/tests/shiori_load_e2e.rs` の ③・接続の失敗が kanade の Fault へ倒れる道は spine の S2 | 固まっている（ただし本番の `boot()` から `Helper` の腕で DLL 欠落を通す一本の e2e は無い＝組み合わせで固まる。議題 9） |
| `shiori_inproc_tests` の `unresolved_symbol_returns_err`・`happy_path_loads_and_resolves_factory` | `shiori_factory` の解決 | — | 引き継がない（COM の面と一緒に消える・要件 3.2） |
| `shiori_inproc_tests` の `a_relative_dll_path_is_refused`・`inproc_connect_accepts_a_relative_mount_folder` | 相対の DLL パスを読まない・マウントのフォルダを絶対へ整える | `areka-shiori-host/src/shiori_proxy_tests.rs` の `a_relative_dll_path_is_refused`・`shiori_wiring_version_tests.rs` の `helper_load_dir_is_absolute_backslashed_with_one_trailing_separator`・`real_connect_spawns_with_the_shaped_dir_and_labels_from_the_original` | 固まっている |
| `shiori_inproc_adapter_tests` の `map_*`（200＋Value・Value 無しの 200・204・400・500・ErrorLevel 付きの 200・読めない応答） | 応答の読み分け | `areka-shiori-client/src/client_tests.rs` の `map_get_result_*`（200＋Value・Value 無し・204・400・500・ErrorLevel・311／312）・`shiori3_tests.rs` の `parse_empty_is_parse_error`・`parse_garbage_status_line_is_parse_error`・`parse_without_status_line_is_parse_error`・`shiori4_tests.rs` の Parse の 4 件 | 固まっている（共通の読み手） |
| `shiori_inproc_adapter_tests` の `map_pending_is_parse_error_defensive`・`map_error_hresult_is_parse_error` | `SHIORI_S_PENDING`・失敗 HRESULT の写し | — | 引き継がない（HRESULT ごと消える） |
| `shiori_inproc_adapter_tests` の `adapter_roundtrips_through_real_ishiori`・`inproc_connect_missing_file_fails_immediately` | 実 `IShiori` 越しの往復・`shiori.file` が無いと即失敗 | 往復＝`shiori4_helper_e2e_test.rs`・`v4_inproc.rs`。`file: None` ＝`shiori_wiring.rs` の `missing_shiori_file_fails_immediately_without_spawning` | 固まっている |
| `shiori_inproc_headers_tests`（3 本） | 同じプロセスの道の要求が `request_of` と同じバイト列・応答の `SecurityLevel` の生の値 | `client_tests.rs` の `map_get_reply_carries_the_raw_security_level`・`map_get_reply_keeps_the_judgment_order`。要求の組み立ては `request_of` を使う helper の道の試験 | 固まっている（「2 つの道が同じ」は道が 1 つになるので対象ごと消える） |
| `shiori_inproc_host_tests`（4 本） | `IShioriHost` の GetProperty・SetProperty・Raise・Complete | — | 引き継がない（要件 3.2。v4 の問い合わせ・post は `shiori4_host_sink_e2e_test.rs` と `host_request_sink_*_tests.rs` が別に固めている） |
| `runtime_tests.rs` の InProc 統合試験 | `boot()` で DLL を越えて挨拶が演出へ届き、`shutdown` が通る | `shiori4_helper_e2e_test.rs` の `shiori4_v4_ghost_boots_greets_and_shuts_down_through_the_real_helper`（`Custom(real_connect)`）・`shiori4_helper_wiring_with_the_ghost_host_sink_shuts_down_within_the_bound`（本番の `ShioriWiring::Helper`）。どちらも helper が無ければ建て方を書いて panic する（黙って緑にならない） | 固まっている |
| `inproc_e2e_test.rs` の I1 | 実採取の emo2 の初回起動の挨拶（118 件の cue）が、面と文字の両方の受け手へ `(actor, command)` の全順序で届き、`at` が減らず、正常に終わる | **無い**。v4 の helper の試験は `shiori_v4 hello` が届くことしか見ない。spine の S1 は短い台本 | **穴**（要件 3.6・議題 4） |
| `inproc_e2e_test.rs` の I2 | その一周の交信の列（`OnInitialize` NOTIFY → `username` GET(204) → `OnFirstBoot` GET(Value) → `OnTranslate` GET(204) → `basewareversion` NOTIFY → `OnClose` NOTIFY → Unload） | **無い**（`Recorder` で交信を照らす試験はこれだけ） | **穴**（同上） |
| `shiori4-testdll` の `snapshot.rs`・`request.rs` の単体試験 | 凍結した応答に `X-Areka-Snapshot: PROVISIONAL` が無い・CRLF への正規化・ReplayBrain の要求の読み | — | 凍結した応答を移すなら、印が無いことの釘だけは一緒に移すかを決める（議題 1） |
| `shiori-abi/tests/mock_brain_roundtrip.rs` | COM の往復 | — | 引き継がない |

### 2.3 I1・I2 を DLL の境目なしで残せるか（要件 3.6）

- 残せる。I2 はもともと `ShioriWiring::Custom(Recorder(BoxedBackend(inproc_connect)))` で組んでいて、中身の backend を差し替えるだけで済む。I1 は `ShioriWiring::InProc` を `Custom` に置き換える。
- backend の候補は 2 つある。
  - **`spine_e2e_test.rs` の `ScriptedShioriBackend`**: 台本に無い id は panic する（`OnTranslate` だけ既定 204）。boot と close の系列を全部台本に書く必要がある（`OnInitialize`・`username`・`OnFirstBoot`・`basewareversion`・`OnClose`・Unload）。I2 の期待の列と台本が同じことを二度書くことになる。
  - **小さな「再生の偽物」を試験の側に足す**: GET は凍結した応答に id があれば Value、無ければ 204、NOTIFY は常に受領（今の ReplayBrain と同じ規則）。`shiori4-testdll` の振る舞いをそのまま写せる。
- **emo2 の実物のシェルを組む部分は残す必要がある**。期待の列には `\![bind,…]`・`\s[…]` 由来の cue があり、`inproc_fixture.rs` は emo2 の `shell/master/`（65 ファイル・約 2.5MB）をハードリンクで組んでいる。DLL を置く部分と locate の部分を落とし、ゴーストを組む部分（共有の錠・`target\test-roots\` の下）を名前を変えて残す形になる。要件の Introduction・brief の「`inproc_fixture.rs` を消す」とは、**丸ごと消すのでなく一部を移す**ことになる（議題 4）。
- 凍結した `OnFirstBoot` の応答は `include_str!` で読むので、置き場を `crates/areka-ghost/tests/` の下へ移せば `expected_onfirstboot_value()` の導き方はそのまま使える。

### 2.4 消える名前の全数（要件 7.7 の検索）と分け方

検索語＝`shiori-abi`・`shiori_abi`・`shiori4-testdll`・`shiori4_testdll`・`ShioriWiring::InProc`・`InProcHost`・`shiori_inproc`・`inproc_connect`（＋参考に `IShiori`・「同じプロセス」・`in-proc`）。

| 区分 | ファイル | 扱いの案 |
|---|---|---|
| 消す | `crates/shiori-abi/**`・`crates/shiori4-testdll/**`・`areka-ghost/src/shiori_inproc*.rs`・`tests/ghost/inproc_e2e_test.rs`・`inproc_fixture.rs`（一部を移す案あり） | 消す |
| 直す（コード） | `areka-ghost/{Cargo.toml, src/lib.rs, src/runtime.rs, src/runtime_tests.rs, tests/ghost.rs}`・`areka-session/src/boot_config_ghost_wiring_tests.rs`・`areka/src/session_tests/boot_config_module_policy_tests.rs`・`Cargo.lock`・`THIRD-PARTY-NOTICES.md` | 直す |
| 直す（注記・要件 7.4 に挙がる） | `areka-ghost/src/shiori_wiring.rs`（`helper_load_dir` の説明）・`tests/ghost/recorder.rs`（3 行）・`tests/ghost/snapshot_capture_test.rs`（21 行の拠り所）・`areka-shiori-client/src/client.rs`（`map_get_reply` の説明）・`areka-shiori-host/src/shiori_proxy.rs`（`load_library_quiet` の説明）・`areka-kanade/src/shiori/probe.rs`（279 行の文）・`shiori/real.rs`（127 行） | 直す |
| 直す（注記・**要件 7.4 に挙がっていない**） | `areka-shiori-client/src/request_headers.rs`（`request_of` の説明「32bit の仲介と同じプロセスの 2 つの経路」）・`areka-shiori-client/src/charset.rs`（`CharsetPolicy::Force` の「強制・in-proc」。`Force` 自体は `forceencoding` で使い続ける）・`areka-ghost/tests/ghost/spine_e2e_test.rs`（19 行「兄弟 e2e 規約（inproc/real_pasta/…）」） | 足すか決める（議題 7） |
| 直す（文書・要件 6・7 に挙がる） | `doc/COMPAT_ARCHITECTURE.md` §5・§7・`.kiro/steering/{structure.md, tech.md, logging.md, roadmap.md}`・`README.md`（102 行）・`crates/areka-shiori-client/README.md`（15・83・91 行）・`doc/ukadoc-coverage/ledger/assets.toml`（3650 行）・`doc/shiori/fragments/_shared.toml` | 直す |
| 直す（文書・**要件に挙がっていない**） | `doc/COMPAT_ARCHITECTURE.md` §8 の「プロパティの名前の英字の大小」の行（`InProcHost`（`crates/areka-ghost/src/shiori_inproc.rs`）の自前の表は対象外）・`doc/ukadoc-coverage/ledger/shiori.toml`（16095 行「同じプロセスで呼ぶ経路の両方が `request_of` を通る」）・`doc/shiori/README.md`（`[envelope]` を含む共有表の説明・「host-32・reference・pasta・codegen」）・`crates/pilot/README.md`（6 行・本番の crate の並びに `shiori-abi`）・`.kiro/steering/roadmap.md` の制約の行（477 行「32bit 可搬性の適用範囲＝host-32 系（`areka-shiori-*`／`shiori-abi`）」）と席の表（184 行の `shiori_inproc.rs`） | 議題 6・7 |
| 計画の行（完了のときに消える・変わる） | `.kiro/steering/roadmap.md` の 108・112・255・325・352 行（ウェーブ表・台帳・席の注） | 要件 7.7 の例外に足すか決める（議題 6） |
| 残す（履歴・記録） | `.kiro/steering/roadmap-history.md`・`.kiro/specs/completed/**`（195 ファイル）・`doc/archive/`・`doc/roadmap-overview-2026-10-16.html`・`doc/shiori/equivalence-evidence.toml`（移行のときの一度きりの同値の記録・`[envelope]` の写しを含む） | 残す |
| 残す（着想） | `doc/ideas/novel-platform.md`（179 行は InProc を本番へ上げる着想・決定 3 と逆向き） | 残す（要件 7.6） |
| 残す（先進坑・議題 2・3） | `crates/pilot/examples/pilot-windows-rs-next/{README.md, REWRITE_TABLE.md, q6-com/src/shiori.rs, q9-api-count/src/count_tests.rs}`・`crates/pilot/examples/shiori-host-32/README.md` | 残す案。`count_tests.rs` の `is_test_tool("shiori4-testdll")` は名前に `testdll` を含むかで決まるので、クレートが無くても緑 |
| 残す（`shiori4-api` の持ち物） | `crates/areka-shiori-testdll-v4/src/locate_tests.rs`（10 行の cargo の記録の見本の `shiori_abi`）。同じ crate の `lib.rs`・`lib_tests.rs` の当たりは `SHIORI_ABI_VERSION`（大文字の別物）で、検索語を大小区別にすれば当たらない | 残す |
| 残す（網羅の草案・`ukadoc-survey` が読む） | `doc/ukadoc-coverage/{briefing.md, linkage.md, roadmap-draft.md}` の「`IShiori` の in-proc 化」（予約の項目・台帳 0 件） | 決め 3 で項目の意味が無くなる。`roadmap-draft.md` の `[[reserved]]` は `ukadoc-survey` の `documents/` が読む形なので、直すなら `coverage-roadmap-refresh` の持ち物（議題 7） |
| 他の spec の brief | `clippy-199-lints`・`property-ipc-transport`（`crates/areka/src/shiori_host.rs` の `ShioriHostSink` は既に無い）・`temp-path-exceptions-to-target`・`windows-rs-boundary-prep`・`windows-rs-migration`・`multi-ghost-runtime`・`makoto-dll-host`・`master-folder-resolve`・`mcp-shiori-query` | 本 spec では書き換えない。完了のときに申し送る |

### 2.5 `doc/shiori/fragments/_shared.toml` の読み手（論点 d）

- **読むコードは 0**。`git grep` で `fragments`・`_shared`・`silence_ruling`・`reserved_headers`・`internal_encoding` を `crates/`・`tools/` から探しても、当たるのは `ukadoc-survey/src/evidence/resolve.rs` の説明文（「契約カタログも…置き換えない」）と `log-capture-kit/tests/doc_tree_guard_test.rs`（フォルダの名前を改名しない例外として守る・見本の表）だけ。`ukadoc-survey` の入力は `doc/ukadoc-coverage/catalog.toml` と台帳（`io/paths.rs`）。
- 生成器も無い。`_shared.toml`・`_manifest.toml`・`equivalence-evidence.toml` の冒頭は「Generated deterministically; do not hand-edit」と書くが、作ったのは `areka-P0-shiori-protocol-split` の使い捨ての移行スクリプトで、恒久の生成器は「範囲外（下流）」とされたまま作られていない。`doc/anchor-compat.md`（129 行）・`doc/choice-cascade-compat.md`（6・81 行）も「`fragments/` は生成物ゆえ手で直さない・生成元を直す」と書いている。
- したがって `[envelope]`・`[meta]` を手で書き換えても、壊れる道具は無い。守るべきはフォルダとファイルの名前（`doc_tree_guard_test.rs`・`doc/README.md` 53 行）と、`_manifest.toml` の並びだけ。
- `[meta]` は `internal_encoding = "utf-16"`・説明に「HSTRING・shiori-com 整合」。`[envelope]` は JSON-RPC 2.0 の 9 キーと `IShiori`／`IShioriHost` への写し。`[mapping]`・`[reserved_headers]`・`silence_ruling` は v4 と食い違わない（SHIORI/3.0 のヘッダの話）。

### 2.6 `doc/COMPAT_ARCHITECTURE.md` の SHIORI の記述

- §5 は 4 つの小見出し全部が COM 前提: 「内部唯一 ABI = `IShiori`（COM）」・「ネイティブ経路（in-proc COM 直結・`IShioriHost` の push・pasta が `IShiori` を実装）」・「過去互換経路」（helper の記述は今も正しいが「64bit 側で早期に HSTRING(UTF-16) → Charset → バイト列」の 1 行が COM 前提）・「文字列と WinRT の切り分け」（節ごと HSTRING の話）。要件 6.2 の禁止の 4 語は §5 の全部に散っている。
- §7 の SHIORI の 1 行は「`IShiori`/`IShioriHost` のメソッド面」を未決に残す（要件 6.4）。
- §8 の「プロパティの名前の英字の大小」の行が `InProcHost`（`crates/areka-ghost/src/shiori_inproc.rs`）を名指しする（要件 6.4 は §8 に触らないと言い、要件 7.7 はこの当たりを例外にしていない）。
- COMPAT のファイルを読むコードは `doc_tree_guard_test.rs`（名前の例外）だけ。

## 3. 要件ごとの対応と穴

| 要件 | 今ある土台 | 穴の種類 |
|---|---|---|
| 1.1〜1.3 クレートと定義を持たない | 消すだけ。依存元は `areka-ghost` だけ | — |
| 1.4 `shiori-abi` の警告 0 件 | **既に 0 件**（PR#486 で `[dependencies.windows]` を外した。今回の `cargo check` でも 0） | 前提が古い（要件の見直し 1） |
| 1.5 使われなくなった依存を外す | `areka-ghost` の `windows`（`Win32_System_Diagnostics_Debug`）・`windows-core` が InProc 専用 | Constraint: 外さないと新しい警告 |
| 1.6 workspace の `Cargo.toml` を触らない | members が `crates/*` | — |
| 2.1〜2.3 結線は 2 つだけ・本体は DLL を読まない | 本番は既に `Helper` と `Custom` だけを選ぶ | — |
| 2.4 helper と差し替え口の振る舞いを変えない | `runtime.rs` の腕を 1 つ消すだけ | — |
| 2.5 腕を数える試験 2 本 | 1 行ずつ消す | — |
| 2.6 `v4_inproc.rs` を変えない | 触る理由が無い | — |
| 3.1〜3.5・3.7・3.8 | 2.2 の表のとおり | 3.4 は組み合わせで固まる（議題 9） |
| 3.6 emo2 の挨拶の全順序 | 差し替え口と `Recorder` が在る | **Missing**: 移し替えが要る。emo2 のシェルを組む部分を残す（議題 4） |
| 4.1〜4.3 採取の道具の拠り所 | `snapshot_capture_test.rs` は凍結した応答を読まず、注釈の 1 行で名指しするだけ。純関数の試験は自分の中で閉じている | 拠り所の移し先（議題 1） |
| 5.1〜5.3・5.6 封筒・`[meta]` | 手で書き換えて壊れる道具は無い | 冒頭の「生成物」の注の扱い（議題 5） |
| 5.4 目録と `_manifest.toml` を変えない | — | — |
| 5.5 ukadoc-survey が同じ結果を出す | **ukadoc-survey は fragments を読まない** | 前提が違う（要件の見直し 2） |
| 6.1〜6.3・6.5 COMPAT §5 | §5 は 4 小見出しとも書き直し | — |
| 6.4 §5 の外は §7 の 1 行だけ・§8 に触らない | §8 に `InProcHost` の名指しが 1 か所 | Constraint: 7.7 と衝突（要件の見直し 3） |
| 7.1・7.2 roadmap | 技術の要約（478 行）は既に C ABI と別プロセスを述べる。覚え書きの句は 1504 行 | 477 行の `shiori-abi`・計画の行（要件の見直し 4） |
| 7.3 steering ほか | `structure.md`（10・434〜436・448〜453 行）・`tech.md`（132 行）・`logging.md`（14 行）・`README.md`（102 行）・`areka-shiori-client/README.md`・`assets.toml` | 挙がっていない所が残る（議題 7） |
| 7.4〜7.5 注記 | 2.4 の表 | 挙がっていない所が 3 つ（議題 7） |
| 7.6・7.7 | 2.4 の表 | 例外の並びに COMPAT §8・roadmap.md が無い |
| 8.1〜8.4 動きを変えない | 本番の道は触らない | — |

## 4. 取り方の案

### 案 A: 消して、穴だけを差し替え口で埋める（今の要件の仮定の形）

- `shiori-abi`・`shiori4-testdll`・`shiori_inproc*`・`runtime_tests.rs` の InProc 試験・`inproc_e2e_test.rs` の I3 を消す。`areka-ghost` の `windows`・`windows-core` を外す。
- I1・I2 は差し替え口へ移す（`Custom(Recorder(再生の偽物))`）。凍結した `OnFirstBoot.txt` と、emo2 のシェルを組む共有ゴーストの部分を `areka-ghost/tests/` の下へ移す。
- `snapshot_capture_test.rs` の拠り所は移した凍結ファイルを指す。
- ✅ 檻が減らない。DLL の境目に依らないことを境目に依らない道で固めるので、決定論が上がる（x64 の DLL を建てる順に依らない）。
- ✅ `shiori4-api` の持ち物（試験用の v4 DLL・helper）に触らない。
- ❌ 試験の側に偽物を 1 つ足すか、`ScriptedShioriBackend` に台本を長く書く。`inproc_fixture.rs` の約半分が名前を変えて残る。

### 案 B: 消すだけ（I1・I2 を引き継がない）

- 消す範囲は案 A と同じ。I1・I2 の釘は持たない。拠り所は注釈に正準の形を書くだけ。
- ✅ 差分が最小。
- ❌ 実採取の emo2 の挨拶（118 件）を演出の列へ全順序で照らす釘が 0 になる。v4 の試験は短い挨拶 1 行しか見ない。kanade の初回起動の系列（`OnFirstBoot` が Value なら `OnBoot` を飛ばす）を交信の列で照らす試験も無くなる。要件 3.7（固める試験が無い項目は先に足す）と食い違う。

### 案 C: 試験用の v4 DLL に凍結した挨拶を返させ、helper 越しに I1・I2 を残す

- `areka-shiori-testdll-v4` に `OnFirstBoot` の凍結した応答を持たせ、I1・I2 を `ShioriWiring::Helper`（実 helper）で回す。
- ✅ DLL の境目を越えたまま全順序を照らせる。
- ❌ `shiori4-api` の持ち物（試験用の v4 DLL）の振る舞いを変える（要件 8.4・Out of scope と食い違う）。helper のプロセスを立てるので遅く、壁時計の上限に頼る。DLL の境目に依らないことを境目越しに固める理由が無い。

### 比べ

| | 檻の数 | 決定論 | 他の spec の持ち物 | 差分 |
|---|---|---|---|---|
| A | 減らない | 上がる | 触らない | 中 |
| B | I1・I2 の分が減る | — | 触らない | 小 |
| C | 減らない | 下がる（実プロセス） | 触る | 中〜大 |

## 5. 工数と危険

- **工数: S（1〜3 日）**。消す・1 行ずつ直す・文書の書き直し。I1・I2 の移し替えだけが新しく組む部分。
- **危険: 低**。本番の道（`Helper`）に触らない。気をつける所は 3 つ: ⑴ `areka-ghost` の 2 依存を外し忘れると新しい警告、⑵ `runtime_tests.rs` の `use std::sync::Arc;` を一緒に消すと後の試験が壊れる、⑶ I1・I2 を移すとき emo2 のシェルを組む部分を消すと bind の cue が出ず期待の列と合わない。

## 6. 設計へ持ち越す決め（議題）

1. **凍結した `OnFirstBoot` の応答の移し先**（要件 4.2・brief 議題 ⑴）。案: `crates/areka-ghost/tests/ghost/` の下の資料へ移し、I1・I2 と `snapshot_capture_test.rs` の拠り所を同じファイルにする／ファイルは持たず注釈と純関数の試験を拠り所にする。移すなら `shiori4-testdll` の `no_snapshot_carries_provisional_marker_after_real_capture`（印が無いこと）を一緒に移すか。
2. **先進坑 `q6-com/src/shiori.rs` の注記と、`pilot-windows-rs-next` の README・`REWRITE_TABLE.md` の `shiori-abi` の行**（brief 議題 ⑵）。測った時点の記録として残す案が自然。`crates/pilot/README.md` 6 行（本番の crate の並びに `shiori-abi`）は「今の姿」を述べる文なので別に考える余地がある。
3. **`q9-api-count` の `is_test_tool("shiori4-testdll")`**（brief 議題 ⑶）。名前の規則（`testdll` を含むか）で決まるので緑のまま。残す／`areka-shiori-testdll-v4` に差し替える。
4. **I1・I2 を引き継ぐ形**（要件 3.6）。⑴ backend を `ScriptedShioriBackend`（全系列を台本に書く）にするか、ReplayBrain と同じ規則の小さな偽物を足すか。⑵ `inproc_fixture.rs` のゴーストを組む部分（emo2 の実物のシェル・共有の錠・`target\test-roots\` の下の根）を名前を変えて残す。brief・要件の Introduction の「`inproc_fixture.rs` を消す」は「一部を移す」に変わる。⑶ 交信の列の期待（I2）は kanade の系列に依るので、そのまま移す。
5. **`_shared.toml`・`_manifest.toml` の冒頭の「生成物・手で直すな」と、`doc/shiori/README.md`・`doc/anchor-compat.md`・`doc/choice-cascade-compat.md` の「生成物」の記述**。生成器は無い。冒頭の注を「手で直す」に変えるか、触らず `[envelope]`・`[meta]` だけを直すか。`doc/shiori/README.md` は `[envelope]` の役目と「host-32・reference・pasta・codegen」を述べる（v4 の後も筋は通るが、封筒の中身が変わることへの追随を要るか）。`equivalence-evidence.toml` の envelope の記録は移行のときの一度きりの記録なので残す。
6. **`.kiro/steering/roadmap.md` の扱い**。⑴ 制約の 477 行「32bit 可搬性の適用範囲＝host-32 系（`areka-shiori-*`／`shiori-abi`）」（`tech.md` 132 行と同じ文）を直す。⑵ 席の表 184 行の `shiori_inproc.rs`、ウェーブ表・台帳・注の 108・112・255・325・352 行は計画の文書で、完了のとき（`/kiro-complete`）に本 spec の行が消える・変わる。要件 7.7 の例外へ「roadmap.md の計画の行」を足すか、本 spec の中で直すか。
7. **直す文書・注記の範囲の追加**。要件 7.3・7.4 に挙がっていない所＝`areka-shiori-client/src/request_headers.rs`・`charset.rs`・`areka-ghost/tests/ghost/spine_e2e_test.rs`・`doc/ukadoc-coverage/ledger/shiori.toml`（16095 行）・`doc/shiori/README.md`・`crates/pilot/README.md`・`doc/ukadoc-coverage/{briefing,linkage,roadmap-draft}.md` の「`IShiori` の in-proc 化」（`roadmap-draft.md` の予約の項目は `ukadoc-survey` が読む形・持ち主は `coverage-roadmap-refresh`）。どれを本 spec で直し、どれを申し送るか。
8. **`areka-shiori-client` の `map_get_reply` の `pub` の出し方**。説明は「同じプロセスの道も使う」と書き、`lib.rs` で `pub use` している。撤去後は crate の中だけで使う。公開のまま説明だけ直す（要件 8.4 に沿う）か、出し方を狭めるか。
9. **DLL が無いときの起動の失敗（要件 3.4）を本番の `boot()` から `Helper` の腕で通す一本の試験を足すか**。今は `real_connect` の閉包の単位（`unselectable_dll_fails_at_selection_with_skip_warnings`）・選び分けの単位・helper の単位と、`Custom` の接続失敗から Fault へ倒れる spine の S2 の組み合わせで固まる。PE の頭は正しいが中身の壊れた DLL を helper が `LoadLibraryExW` で断る道（`load_library_quiet` の窓を出さない手当て）は、消える InProc の試験も固めていなかった（非 PE の文字列で試していた）。

## 7. 要件を見直す材料

1. **要件 1.4（と Introduction の表の最後の行・具体例 2）**: `shiori-abi` の「unused dependency `windows`」の警告は、11-21 の PR#486（`input-crate-split`）の完了の棚卸で `[dependencies.windows]` を外して消えている。`cargo check -p shiori-abi -p shiori4-testdll -p areka-ghost --all-targets` は警告 0 件。1.4 は撤去の前から満たされている。主眼は 1.5（`areka-ghost` の `windows`・`windows-core` が撤去で未使用になる）へ移る。
2. **要件 5.5（と「今ある土台」の「目録を読む道具」・brief の Desired Outcome）**: `ukadoc-survey` は `doc/shiori/fragments/` を読まない（入力は `doc/ukadoc-coverage/catalog.toml` と台帳）。リポジトリに fragments を読むコードは無い。5.5 は空の条件になる。守るものは名前（`doc_tree_guard_test.rs`）と中身の不変（5.4）だけ。`doc/README.md` 53 行の「道具が読む目録」も事実と合わない（本 spec で直すかは議題 5・7）。
3. **要件 6.4 と 7.7 の衝突**: COMPAT §8 の「プロパティの名前の英字の大小」の行が `InProcHost`（`crates/areka-ghost/src/shiori_inproc.rs`）を名指しする。6.4 は §8 に触らないと言い、7.7 はこの当たりを例外に入れていない。§8 のその 1 文だけを直すか、7.7 の例外に足すか。
4. **要件 7.7 と `.kiro/steering/roadmap.md`**: 例外に roadmap.md が無いが、ウェーブ表・台帳・席の表・注（108・112・184・255・325・352 行）と制約の行（477 行）が消える名を持つ。7.1 は技術の要約（478 行）だけを対象にしていて、477 行と 184 行を拾わない（議題 6）。
5. **要件 7.3・7.4 の並びが足りない**: 2.4 の表の「要件に挙がっていない」行（`request_headers.rs`・`charset.rs`・`spine_e2e_test.rs`・`shiori.toml` の 16095 行・`doc/shiori/README.md`・`crates/pilot/README.md`）。7.7 の検索語は「同じプロセス」「in-proc」の言い回しを拾わないので、検索 0 件でも残る（議題 7）。
6. **要件 3.6 の仮定と「消すもの」の並び**: I1・I2 を差し替え口で引き継ぐと、`inproc_fixture.rs` のうち emo2 のシェルでゴーストを組む部分が残る（名前を変えて移す）。Introduction の表・「今ある土台」の「消すもの」・brief の「消す `tests/ghost/inproc_fixture.rs`」は「一部を移す」に合わせる必要がある（議題 4）。

## 8. 設計の段の調べと決め（2026-12-04）

### 8.1 要約
- **Feature**: `shiori4-com-retire`
- **Discovery Scope**: Extension（既存の作りからの撤去）。light の調べ（統合の口・既存の形・残る試験の在り処）。外の新しい依存は無いので外部の調べはしていない。
- **Key Findings**:
  - I1・I2 の後継は、`ShioriWiring::Custom` に spine の `ScriptedShioriBackend` を渡すだけで組める。spine の fixture は descript の `shiori,dummy.dll` で DLL を置かずにマウントを解いている＝emo2 の共有ゴーストも DLL を置かなくてよい。`Recorder<B: ShioriBackend>` は総称なので `BoxedBackend` も要らない。
  - 凍結した `OnFirstBoot.txt` は `crates/shiori4-testdll/.gitattributes` の `snapshots/*.txt -text` で CRLF のまま登録されている。根の `.gitattributes` は `* text=auto eol=lf` なので、新しい置き場にも `-text` を置かないと移しで中身のバイトが変わる。
  - ukadoc-survey は台帳の `note` を読んで書き戻すだけで、判定にも出力にも使わない（`crates/ukadoc-survey/src/ledger/{read,write}.rs` のほかに `note` の使い手なし）。消すファイルに `ukadoc:` の URL の行は無い＝証拠の索引も変わらない。
  - 要件 7.7 の検索の語 `in-proc` を部分一致で探すと、退く道と無関係な `in-process`（`tech.md` 88 行・`crates/areka/src/runtime_tests/spine.rs`・`tools/perf/`）に当たる。語として探す（`in-proc([^e]|$)`）。その形で当たるのに要件 7.3・7.4 の並びに無いのは `doc/emo2-conformance-scope.md` 11 行・`roadmap.md` 478 行（括弧書きの `IShiori`）・1530 行（`IShioriHost`）。
  - kanade の `probe.rs` の `shiori_unblock_unavailable` の文「（接続前か InProc）」は記録の文。試験（`probe_tests.rs`）は event 名だけを見て、`tools/` もこの文を読まない。

### 8.2 決め
- **偽の SHIORI**: 新しい再生の偽物は足さず `ScriptedShioriBackend` を使う（2.6 の案の前者）。台本に無い呼び出しは panic で見つかる。台本と I2 の期待の列が同じ呼び出しを二度書く欠点は、試すのが kanade の系列の順と演出への写りなので受け入れる（設計討議の議題）。
- **`inproc_fixture.rs` の分け方**: `emo2_greeting_fixture.rs` へ移し、DLL の locate・配置・DLL の鮮度・locate の試験を落とす。凍結した応答の読み口（`FROZEN_ONFIRSTBOOT`・`frozen_onfirstboot_value`）と `PROVISIONAL` の印の試験を同じファイルに置く（「emo2 の初回起動の挨拶の資料」で 1 つの役目）。試験は `emo2_greeting_e2e_test.rs`。名前は `emo2_greeting` の共通の頭で 1 語の検索で引ける形。共有の根は `areka_emo2_greeting_ghost_shared`。
- **凍結ファイルの置き場**: `crates/areka-ghost/tests/ghost/snapshots/OnFirstBoot.txt`＋同じフォルダの `.gitattributes`（`*.txt -text`）。`snapshot_capture_test.rs` には、`reconstruct_envelope` の Value の出力が凍結ファイルと一致する純関数の試験を 1 本足し、注釈の主張を試験で照らす。
- **`_shared.toml` の冒頭の注**: 手で書き換えるので「do not hand-edit」を手で保守する旨へ直す。`_manifest.toml` と目録を述べる `doc/anchor-compat.md`・`doc/choice-cascade-compat.md` の「生成物」の記述は、本 spec が触らない目録の話なので変えない（設計討議の議題）。
- **`map_get_reply`・`request_of` の `pub`**: 出し方は変えず説明だけ直す（要件 8.4 に寄せる）。
- **`boot()` から `Helper` の腕で DLL の欠落を通す e2e**: 足さない。`real_connect` の閉包・選び分け・helper の単位の試験と spine の S2 の組み合わせで固まる（設計討議の議題）。

### 8.3 合成（synthesis）
- **一般化**: 無し。消す仕事で、新しい口を作らない。
- **作るか採るか**: 偽の SHIORI・交信の記録・演出の記録・有界の合流・検体の引き当ては、`areka-ghost` の試験のバイナリに今ある道具をそのまま採る。新しい依存のクレートは足さない。
- **簡素化**: 移す試験から I3 と DLL の部分（locate・鮮度の mtime）を落とす。凍結ファイルの CRLF の正規化の関数は持たず、読む側を行末に依らない形（`str::lines`・LF へそろえて比べる）にする。

### 8.4 参照したスキルと規律
- `kiro-spec-design` の規則（design-principles・discovery-light・synthesis・review-gate）。コード片はプロジェクトの `CLAUDE.md` の `## Comments`（spec 名・要件番号を書かない・経緯を書かない・`pub` の 1 行目は日本語 1 行）に従う。

### 8.5 危険と手当て
- `areka-ghost` の 4 依存の外し忘れ → `cargo check`／`clippy` の警告の比べで見つかる。
- 移しで emo2 のシェルを組む部分を落とす → I1・I2 の後継が赤で見つかる。
- 凍結ファイルの行末の変化 → 新しい置き場の `.gitattributes` と、行末に依らない読み。
- 台帳の `note` の手直しの書式 → 全体の試験の ukadoc-survey の段で台帳の読み書きを確かめる。

## 9. 設計討議の決め（2026-12-04・全議題を推奨案で承認）

- 偽の SHIORI は `ScriptedShioriBackend`（台本に無い呼び出しは panic で見つかる。凍結に在れば Value・無ければ 204 を返す偽物は、系列の狂いを黙って 204 で通すので採らない）。
- DLL が無いときの起動の失敗を `boot()` から通す e2e は足さない（選び分け・helper の単位の試験と spine の S2 の組み合わせで固まる・点検でも今の振る舞いと合うと確かめた）。
- `_shared.toml` の冒頭の注だけを手で保守する旨へ。`_manifest.toml` と目録の「生成物」の記述は触らない。
- `[meta]` の `high_rate_safe` のキーと説明の文は消す（根拠の `batch` が封筒ごと消える）。
- `roadmap.md` の 478 行は経緯の括弧書きを外し、事実と違う「本番は未配線」も直す（本番の起動の設定は `ShioriWiring::Helper`＝`areka-session` の `boot_config.rs`）。1530 行は「`IShioriHost`」を「COM の受け口」へ。
- 検索の語 `in-proc` は語として探し、`in-process` は当てない。当たる `doc/emo2-conformance-scope.md` の 1 行は言い換える。
- `map_get_reply`・`request_of` は `pub` のまま説明だけ直す。
