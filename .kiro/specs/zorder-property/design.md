# Design Document: zorder-property

> 2026-12-23 に作業ブランチのコードを読んで書いた。Linux 上なので、Windows でのビルド・テスト・実機の動きは確かめていない。
> パスの `crates/` は省く。調べた経過は `research.md` に在る。この文書は、決めたことだけで読めるように書いた。

## Overview

**Purpose**: ゴーストの作者が、窓の重なり順の設定を `currentghost.seriko.zorder` で読み、書いて丸ごと入れ替えられるようにする。

**Users**: 台本・SHIORI からプロパティを使う作者と、MCP で外から読み書きする道具の開発者。

**Impact**: 重なり順の台帳を、UI スレッドだけの持ち物から、錠つきの共有の持ち物に変える。タグは、届いたその場で台帳へ当たるようになる。窓を並べるのは、今と同じく UI スレッドの毎フレームの相である。

### Goals

- 読みは、受け付けた指定を全部当てた後の設定をいつも返す。窓がまだ無い間も同じである。
- 1 つの台本の中では、プロパティとタグを書かれた順に当てる。
- 値の誤りでは何も変えず、理由を warn で残し、SHIORI と MCP に書けなかったことを返す。

### Non-Goals

- `front`・`back` の形と、ゴーストの descript.txt の `seriko.zorder`（`zorder-front-back` が持つ）。
- タグと descript の読み方・断り方・補い方・組の前後の決め方を変えること。
- wintf の、窓を並べて保つ仕組みを変えること。

## Boundary Commitments

### This Spec Owns

- `currentghost.seriko.zorder` の値の読み取り・書式への変換・断る条件。
- 台帳に「書かれた形」を覚えさせることと、丸ごとの置き換えの操作。
- 台帳の共有の持ち方（`ZOrderShare`）と、その錠の決まり。
- 名前で書ける速い住み場所の 1 行目と、それに要る口（値の誤りの返し方・起動の直後の登録・台本の中での待ち方）。
- 提供しないことを固定していたテストと記録の書き換え。

### Out of Boundary

- `ZOrderGroup` の要素列から鎖を組む `compose_chain` と、wintf の適用。
- 書きの列・番人・読み口の順序の決まりと、ほかの名前の動き。
- `currentghost.seriko.sticky-window` ほか、ほかの `currentghost.*`。
- 値の引数の切り方（`"…"` の扱い）と、`%property[…]` を読む時点。

### Allowed Dependencies

- 依存の向き（矢印の先が下の層）: `areka` → `areka-session` → `areka-runtime` → `areka-ghost`・`areka-placement` → `areka-sylphya`・`wintf`。今の向きのままで、逆向きは足さない。
- `areka-placement` の新しいファイルは記録を出さない（拒否は値で返す）。記録は `areka-runtime` が wintf の `log_group_applied`・`log_group_rejected` で出す。
- `areka-ghost` と `areka-sylphya` の本番コードは、鍵の表の 1 行を除いて `zorder` を知らない。
- 新しい外部の crate は足さない。

### Revalidation Triggers

- `FastHome::write_text` の誤りの型、`WriteFailed` の形、`boot_with_gate` の引数を変えるとき。
- `ZOrderGroup`・`WrittenForm` の形を変えるとき（`zorder-front-back` は `WrittenForm` に 3 つ目の形を足す見込み）。
- `ZOrderShare` の錠を持ったまま、ほかのスレッドを待つ処理や別の錠を足すとき。
- 名前で書ける速い住み場所を増やすとき（台本の中で待つ対象が増える）。

## Architecture

### 今の作りと、変える理由

- 台帳は `RuntimeWiring` の普通の欄で、UI スレッドだけが触る（`areka-runtime/src/frame/wiring.rs:88`）。タグは線で送られ、次のフレームで当たる（`frame/zorder_drain.rs:64-88`）。このまま書き込みを足すと、書いた直後の読みが古い（要件 5.4）。
- 読みは UI スレッドでも起きる（MCP の `get_property`）。UI スレッドは番人の返事を待つことがあるので、番人が UI スレッドを待つ作りは両方が止まる。
- descript の組は実行系を起こした後に据わり、その時に台帳が空になる（`areka-runtime/src/lib.rs:695, 723`）。

### 選んだ形: 共有の台帳に、届いた時点で当てる

台帳を 1 つの錠の下に置き、タグ・書き込み・シェルの切り替え・読みの全部が同じ台帳を触る。UI スレッドの相は、台帳から鎖を組んで公開するだけになる。

```mermaid
graph TB
    Script[台本のスレッド]
    Shiori[SHIORIのスレッド]
    Mcp[MCPの書きの列]
    Ui[UIスレッド]
    PropQueue[プロパティの書きの列]
    Guardian[sylphyaの番人]
    Home[ZOrderPropertyHome]
    Share[ZOrderShare 錠つきの台帳]
    Plan[鎖の計画 wintf]

    Script -->|タグ| Share
    Script -->|set property| PropQueue
    PropQueue --> Guardian
    Shiori -->|SetProperty| Guardian
    Mcp --> Guardian
    Guardian --> Home
    Home -->|置き換え| Share
    Script -->|読み| Home
    Shiori -->|読み| Home
    Ui -->|MCPの読み| Home
    Ui -->|シェルの切り替え| Share
    Ui -->|毎フレーム 組んで公開| Plan
    Share --> Plan
```

| 見た点 | 届いた時点で当てる（採用） | 指令を列にため、読みが試しに当てる（research.md の案 C） |
|---|---|---|
| 書いた直後の読み | 台帳をそのまま返す | 台帳を写し、残った指令を当ててから返す |
| 読んだ値と後の結果 | 同じ物なので食い違わない | シェルの切り替えが先に当たると食い違う |
| 書き込みの後の切り替え（要件 4.5） | 届いた順に当たる | 切り替えの前に列を当て切る処理が別に要る |
| descript の組の据え方 | 実行系を起こす前へ移す（数行） | 今のまま |
| 記録が出るスレッド | タグの記録は台本のスレッドから出る | 今のまま |
| 直すテスト | 相の引数の約 70 か所 | 同じ |

案 C は案 B より部品が 1 つ多く、要件 4.5 のために結局「切り替えの前に当て切る」が要る。受け口が台本のスレッドで共有の表を書く形は、`\b[ID]` の受け口 `BalloonFaceCueSink` に先例がある（`areka-runtime/src/balloon_face_cue.rs:43`）。

**今と変わる点**（どちらも作者の台本の約束には触れない）:

1. タグの受理・拒否の記録が、窓が出る前でも届いた時点で出る。字面・水準・出力先は同じである。
   台本のスレッドと番人から出る行には、そのスレッドの区間の名前（`actor`）が付く見込みである（未確認）。
2. シェルの切り替えが当たるフレームより前に届いて、まだ当たっていないタグ（前のフレームの相の後に届いた物と、窓が無い間にためた物）は、今は必ず切り替えの後に当たる。変えた後は届いた順に当たる。

### 錠の決まり

`ZOrderShare` の錠は、ほかの何も待たない錠にする。

- 錠を持つ間にしてよいのは、台帳の読み書き・文字列の組み立て・`World` の読み取り（窓の解決）・記録の出力だけである。
- 錠を持つ間に、番人・書きの列・UI スレッドの返事を待たない。`World` へ書かない。`ZOrderShare` を重ねて取らない。
- 記録を錠の中で出すのは、記録の並びを当てた順とそろえるためである。記録の層（標準出力・ファイル・履歴・写し）は自分の錠しか取らず、台帳を触らない（`areka-session/src/log_history.rs:480-589, 734-744`）。
- 錠を持つスレッドが panic した後も、中身で続ける（`FastRegistry` と同じ扱い）。

| スレッド | 待つ相手 |
|---|---|
| kanade・dispatcher | 台本のスレッドの終わり、書きの列（`%property[…]` の読み）、台帳の錠。同時には持たない |
| 台本 | 書きの列（`settle`）、台帳の錠。2 つを同時には持たない |
| 書きの列・MCP の書きの列・SHIORI | 番人 |
| 番人 | 台帳の錠、ファイル |
| UI | 番人（ほかの名前の読み）、台帳の錠。2 つを同時には持たない |

台帳の錠を持つスレッドは何も待たないので、待ちの輪はできない。終了のとき UI スレッドは台本のスレッドの終わりを待つが、書きの列と番人はその後で止まるので、`settle` の返事は届く（`GhostRuntime` の終了の順・今と同じ）。UI スレッドがこの名前の読み書きで番人を待つこともない（読みは速い住み場所を直に読み、MCP の書き込みは別のスレッドが行う）。

### 読み手から見える設定

| 時点 | 読める値 |
|---|---|
| 起動の途中（SHIORI・台本が動き始めた後） | descript の組は実行系を起こす前に据わっているので、その値。その後に届いた指定も含む |
| 窓がまだ無い間 | 受け付けた指定を全部当てた値。窓へは、窓が出たフレームで当たる |
| UI スレッドが鎖を組んでいる最中 | 錠を待ってから読む。途中の状態は見えない |
| シェルの切り替えの最中 | 新しいシェルの組が台帳へ入るまでは前の設定、入った後は新しい設定 |

シェルの切り替えは、台帳の descript の組を取り替えた時点を「受け付けた時点」とする。新しいシェルの descript は、読み込みが済むまで分からないためである。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全部 | 変更なし |
| 共有 | `std::sync::{Arc, Mutex}` | 台帳の共有 | 新しい依存なし |
| プロパティ | `areka-sylphya` の速い住み場所 | 読み書きの受け口 | 名前で書ける行は初めて |

## File Structure Plan

### 新しいファイル

```
crates/
├── areka-placement/src/
│   ├── zorder_property_value.rs         # 値の文字列の読みと、書式への変換（純粋・約 180 行）
│   ├── zorder_property_value_tests.rs   # 上のテスト
│   └── zorder_group_ledger_replace_tests.rs  # 置き換えと、その後のタグ・解除・切り替えのテスト
├── areka-runtime/src/
│   ├── zorder_apply.rs                  # 指令の型、指令と値を台帳へ当てて記録する関数、記録の本文（約 270 行・大半は zorder_drain.rs から移す）
│   ├── zorder_apply_tests.rs            # 置き換えの記録のテスト
│   ├── zorder_share.rs                  # 錠つきの台帳 ZOrderShare（約 50 行）
│   ├── zorder_share_tests.rs            # 毎フレームの相と錠の結合テスト
│   ├── zorder_property.rs               # 速い住み場所 ZOrderPropertyHome と登録の 1 件（約 80 行）
│   └── zorder_property_tests.rs         # 本物の番人を通す読み書きのテスト
├── areka-ghost/src/
│   └── runtime_fast_home_tests.rs       # 起動の直後の書き込みと、台本の中の順序のテスト
└── areka/src/
    ├── mcp/set_property_fast.rs         # 名前で書ける速い名前の、層の検査（約 40 行）
    ├── mcp/set_property_fast_tests.rs   # 上のテストと、値の誤りの答えのテスト
    └── session_tests/zorder_property_boot_tests.rs  # 本物の起動を通す 4 つの入口の結合テスト
```

`areka-runtime` のモジュールの向きは `zorder_apply` ← `zorder_share` ← `zorder_cue`・`zorder_property`・`frame/` とし、逆向きに引かない。

### 変えるファイル（本番）

| ファイル（今の行数） | 変えること |
|---|---|
| `areka-placement/src/zorder_group_ledger.rs`（729） | `WrittenForm`・`ZOrderGroupSpec` を足す。組を足す・据える・取り替える操作が `ZOrderGroupSpec` を受ける。`replace_all` を足す。`ZOrderReject::NoGroupLeft` を足す。`interpret_token`・`ParsedElement` を crate の中へ見せる（+80 行の見込み） |
| `areka-placement/src/lib.rs` | `zorder_property_value` の宣言 |
| `areka-runtime/src/frame/zorder_drain.rs`（372） | 当てる関数と記録の本文を `zorder_apply.rs` へ移す。残るのは、組む・不在を記録する・公開する |
| `areka-placement/src/config.rs` | 説明文だけ。消す `seed_zorder_descript_base` の名指しを直す（112 行目） |
| `areka-sylphya/src/vocab/dotted.rs` | 説明文だけ。「先送り中の 1 行」を、鍵の表の専用の行に在ると直す（77〜80 行目） |
| `areka-runtime/src/frame/zorder_descript.rs`（126） | `ZOrderGroupSpec` を渡す。`apply_descript_base` を `pub(crate)` にし、`frame` から出し直す（`lib.rs` が起動の前に呼ぶため） |
| `areka-runtime/src/frame/wiring.rs`（451） | `zorder_rx`・`zorder_ledger` の 2 欄を `zorder: ZOrderShare` の 1 欄にする。`seed_zorder_descript_base` を消し、`reseed_zorder_descript_base` は残す。`test_support` の口を直す |
| `areka-runtime/src/frame.rs`（608） | 相の呼び出しの引数 |
| `areka-runtime/src/zorder_cue.rs`（157） | 送り先を `ZOrderShare` にする。`ZOrderDirective` は `zorder_apply.rs` へ移し、ここから出し直す |
| `areka-runtime/src/lib.rs`（787） | 引数 `zorder_descript` を `PreparedRuntime::finish` から `prepare_runtime` へ移す。線を作る代わりに `prepare_runtime` が `ZOrderShare` を作り、descript の組を据える（`areka-session` が `boot_runtime` を呼ぶ前）。`CueSinkSources` の `zorder_tx` を `zorder` にする |
| `areka-session/src/runtime_boot.rs`（238） | 受け口へ `ZOrderShare` を渡す。`boot_with_gate` へ速い住み場所を渡す |
| `areka-session/src/ghost_session.rs`（763） | `boot_wired` が `descript.zorder_raw` を、`finish` でなく `prepare_runtime` へ渡す。ほかは `boot_with_gate` の引数の形だけ |
| `areka-session/src/ghost_session_scope_scale.rs` | `write_text` の誤りの型だけ |
| `areka-ghost/src/runtime_gate.rs`（75）・`runtime.rs`（891） | `BootExtras` を足し、番人を起こした直後に登録する。`runtime.rs` は +5 行以内 |
| `areka-ghost/src/prop_set_script_sink.rs`（96） | この種の名前だけ、積んだ後に待つ |
| `areka-ghost/src/prop_write_queue.rs`（122）・`host_request_sink.rs`（192） | 値の誤りの扱い |
| `areka-sylphya/src/keytable.rs`（272） | 1 行と `writes_fast_home` |
| `areka-sylphya/src/fast.rs`（195）・`kvs.rs`（331）・`guardian.rs`（523） | 値の誤りの型。投函だけの書き込みの行き先 |
| `areka/src/mcp/set_property.rs`（372） | 層の検査の呼び出しと、値の誤りの答え |

### 直すテスト

- `areka-placement/src/zorder_property_deferral_tests.rs`（522）: 消し、`zorder_group_ledger.rs` の末尾の宣言も外す。残す価値のある 2 つの検査（ほかの名前の分かれ方・`vocab/` の表に名前を載せないこと）は、この名前に頼らない形で `areka-sylphya/src/keytable_tests.rs` に在るかを見て、無い分だけ移す。`areka-sylphya` のソースに `zorder` が無いことの検査は、鍵の表の行と合わないのでやめる。
- `areka-sylphya/src/keytable_tests.rs:91-99`: 速い行の数を 4 から 5 へ。テストの名前の数も直す。
- `areka-placement/src/spawn_zorder_pair_deferred_tests.rs:76-81` と `areka-runtime/src/placement_tests/spawn_zorder_pair_deferred_tests.rs:30-34`: 名簿に新しい `zorder_*.rs` を足す。
- `areka/src/placement_tests/zorder_group_branch_coverage_tests.rs`・`zorder_inversion_branch_coverage_tests.rs`: 移したテストの行き先と名前を合わせる。
- `areka/src/tick_gate_config_producers_tests.rs:206`: 次のフレームを起こす所として `zorder_property.rs` を足す。
- 相を呼ぶテスト（`areka-runtime` の `frame/zorder_*_tests.rs`・`zorder_wiring_tests.rs`・`zorder_cue_tests.rs`・`balloon_visibility_phase_zorder_chain_tests.rs`・`frame/osuwari_follow_beside_tests.rs`、本体の `runtime_tests/`、`areka-input/src/balloon_test_support.rs`、`areka-session/src/runtime_boot_tests.rs`）: 線の代わりに `ZOrderShare` を使う。`zorder_drain_test_support.rs` に「指令を当ててから相を回す」関数を 1 つ置く。
- 「窓が無い間は取り出さない」を見る 2 本（`zorder_drain_tests.rs` の `holds_directives_while_the_window_registry_is_absent`・`applies_held_directives_in_arrival_order_once_windows_exist`）は、「窓が無い間も台帳には入り、公開はしない」「窓が出たら届いた順の並びで公開する」に替える。
- 速い住み場所の偽物を持つ `areka-sylphya/src/fast_tests.rs`・`guardian_tests.rs`・`areka-ghost/src/prop_get_sink_tests.rs`: `write_text` の誤りの型を合わせる。
- 台帳へ書くテストの口 `zorder_ledger_mut`（`areka` の `runtime_tests/` の 3 ファイルが使う）: `ZOrderShare` を通して書く形へ替える。
- 記録の出口を見張る `this_phase_emits_no_records_of_its_own`（`zorder_drain_tests.rs`）の対象に `zorder_apply.rs` を足す。足さないと、移した関数が見張りから外れる。
- `zorder_cue_tests.rs` の `disconnected_receiver_is_recorded_and_does_not_panic` は、線が無くなって起こらない場合になるので消す。起こす順を見るテストが探す字面 `self.tx.send(` は `share.with(` に替える。
- `areka-runtime` の `zorder_wiring_tests.rs:296` は、`prepare_runtime` の本文だけを見る形へ替える。descript の組を据える呼び出しが 1 つだけ在り、`CueSinkSources` を組む所より前に在ることを見る。`boot_runtime` は `prepare_runtime` が返した束を受け取るので、据えるのは必ず起動より前になる。
- `areka/src/runtime_tests/zorder_wiring_tests.rs` の `the_entry_point_carries_the_shell_setting_into_the_wiring`: 探す字面を、`finish` へ渡す行から `prepare_runtime` へ渡す行に替える。
- `areka-runtime/src/wire_tests.rs`: `prepare_runtime` を呼ぶ 2 か所（67・96 行目）に引数を足す。

### 変える文書

| ファイル | 変えること |
|---|---|
| `doc/compat-architecture.md` 8 節（256・257 行目） | 「提供しない」の行を、読み書きを提供する内容へ。所有の相互参照の行からこの名前の先送りを外す。requirements.md の「決めたこと」1〜8 を理由と一緒に載せる。SHIORI の値の先頭の空白（下の「書き込みの入口ごとの違い」）と、空文字列を書いた後でもシェルの切り替え・シェルの読み直し・descript の読み直しで descript の組が戻ることも書く |
| `doc/ukadoc-coverage/ledger/property.toml:1137` | 状態は `degraded`（動くが正典どおりではない）のままにする。正典の項は前後の形を含み、本機能はそれを断るためである。注記を実際の動きへ書き直し、`owner` を `zorder-front-back` へ替える。`implemented` にするのは `zorder-front-back` である |
| `doc/ukadoc-coverage/report/property.md`・`summary.md` | 台帳を直した後に `cargo run -p ukadoc-survey` の `report` と `report-summary` で作り直す（作り直さないと整合の検査が赤になる） |
| `doc/ssp-mcp/areka-tools.md`（353〜412 行目） | 答えの表に 2 行、名前で書ける値の一覧、層ごとの寿命の文 |

## System Flows

### 1 つの台本にプロパティの書き込みとタグが並ぶとき

```mermaid
sequenceDiagram
    participant S as 台本のスレッド
    participant Q as 書きの列
    participant G as 番人
    participant L as ZOrderShare
    participant U as UIスレッド
    S->>Q: enqueue(名前, 値)
    S->>Q: settle
    Q->>G: Kvs::set
    G->>L: 値を読み、置き換える
    L-->>G: 書けた または 値の誤り
    G-->>Q: WriteOutcome
    Q-->>S: settle の返事
    S->>L: 次のタグを当てる
    Note over U,L: 次のフレーム
    U->>L: 鎖を組む
    U->>U: 計画が変わっていれば公開
```

- 待つのは、`writes_fast_home(名前)` が真の書き込みだけである。ほかの名前の書き込みは、今のとおり積むだけで進む。
- 「タグ → プロパティ」は、タグがその場で当たるので、そのまま順になる。
- 1 つの台本の合図は 1 本のスレッドが順に全部の受け口へ配る（`dola/src/cue/runtime.rs:246-248`）。
- 列が止まっていて `settle` が失敗したときは、error を 1 件残して再生を続ける。
- SHIORI・MCP からの書き込みと台本の前後は約束しない。届いた順になる。

### 起動

1. `prepare_runtime` が `ZOrderShare` を作り、descript の組を据える。
2. `areka-session` が `boot_runtime` を呼ぶ。`boot_wired` は番人を起こした直後、SHIORI と台本のスレッドを起こす前に、速い住み場所を登録する。
3. ここから届くタグと書き込みは、descript の組の上に当たる。後から台帳を空にする処理は無い。
4. 窓が出たフレームで、UI スレッドの相が鎖を公開する。

SHIORI だけの読み直しでは、`CueSinkSources` に残っている同じ `ZOrderShare` を新しい番人へ登録する。台本の組は残る（今と同じ）。ゴーストの切り替えと読み直しでは新しい `ZOrderShare` になる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2 | 全部の組を手前から | `format_zorder_value`・`ZOrderGroupLedger` | `groups()` の並び | — |
| 1.3, 1.4, 1.5, 1.6 | 形ごとの書式 | `format_zorder_value`・`WrittenForm` | 書式の表 | — |
| 1.7 | 無ければ値なし | `format_zorder_value` | `None` | — |
| 1.8, 1.9 | 窓の無いスコープ・作られなかった組 | `ZOrderGroupLedger` | 組の一覧だけを読む | — |
| 2.1, 2.4 | 置き換え・全部の解除 | `replace_all` | 状態の表 | — |
| 2.2, 2.3 | タグと同じ読み・手前の順 | `parse_zorder_value` | `parse_zorder_tokens` を呼ぶ | — |
| 2.5 | 書き戻し | 値の読みと書式 | 往復の約束 | — |
| 2.6 | 同じ並びなら並べ直さない | wintf の `plan_chain_ops`（変更なし） | — | — |
| 2.7 | 窓が無い間・起動の直後 | `ZOrderShare`・`BootExtras` | 登録の時点 | 起動 |
| 2.8 | 書いた先の窓だけ | 席ごとの `ZOrderShare` と番人 | — | — |
| 3.1, 3.2 | 組だけを無視 | `parse_zorder_value` | `ignored` | — |
| 3.3, 3.4, 3.5, 3.6, 3.11 | 全体を断る・調べる順 | `parse_zorder_value` | 判定の順 | — |
| 3.7 | 断ったら変えない | `apply_property_value` | 読みが失敗したら台帳を触らない | — |
| 3.8 | warn の記録 | `apply_property_value` | `log_group_rejected` | — |
| 3.9 | 書けなかった答え | `WriteFailed::InvalidValue`・`host_request_sink`・`set_property` | 答えの表 | — |
| 3.10 | 台本を続ける | `prop_write_queue`・`prop_set_script_sink` | — | 台本の順 |
| 4.1, 4.2, 4.3, 4.4, 4.5 | 台本の組として扱う・後の操作 | `replace_all`・今の `try_add_tag_group`・`reset_to_descript`・`rebase_descript` | 状態の表 | — |
| 4.6 | 書かれた順 | `prop_set_script_sink`・`writes_fast_home` | `settle` | 台本の順 |
| 5.1 | どの読みも同じ | `ZOrderPropertyHome` | `read_text` | — |
| 5.2 | どの書きも同じ | `ZOrderPropertyHome` | `write_text` | — |
| 5.3 | 名前の大小 | `parse_dotted`（変更なし） | — | — |
| 5.4, 5.5 | 直後の読み | `ZOrderShare` | 共有の台帳 | 台本の順 |
| 5.6 | 読み取りだけの走り | 速い住み場所（控える対象でない） | — | — |
| 5.7 | 描画と入力を止めない | 錠の決まり | — | — |
| 5.8 | ほかの名前は同じ | `KEY_TABLE` の名前の形の行 | — | — |
| 5.9 | ほかの層を断る | `set_property_fast` | 答えの表 | — |
| 6.1, 6.2, 6.3, 6.5 | 文書 | 「変える文書」 | — | — |
| 6.4, 6.6 | テスト | 「Testing Strategy」 | — | — |
| 6.7 | 実機 | 「Testing Strategy」の実機 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| `ZOrderGroupLedger`（拡張） | placement | 書かれた形と置き換え | 1, 2, 4 | — | State |
| `zorder_property_value` | placement | 値の読みと書式 | 1, 2, 3 | 台帳（P0） | Service |
| `zorder_apply` | runtime | 台帳へ当てて記録する | 3, 4 | placement・wintf の記録（P0） | Service |
| `ZOrderShare` | runtime | 錠つきの台帳 | 5 | 台帳（P0） | State |
| `ZOrderPropertyHome` | runtime | プロパティの受け口 | 2, 3, 5 | `ZOrderShare`・`FastHome`（P0） | Service |
| 速い住み場所の書き | sylphya | 鍵の表・値の誤り | 3, 5 | — | Service |
| `BootExtras` | ghost | 起動の直後の登録 | 2.7 | `FastHome`（P0） | Service |
| 台本の受け口・書きの列・SHIORI の答え | ghost | 順序と答え | 3, 4.6 | sylphya（P0） | Service |
| `set_property_fast`・`set_property` | areka | MCP の層の検査と答え | 3.9, 5.9 | sylphya（P0） | API |

### areka-placement

#### ZOrderGroupLedger の拡張

```rust
/// 組が書かれた形。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrittenForm {
    /// スコープ ID だけの並び。
    Numeric,
    /// 窓 1 枚ずつの並び。`implied` は書かれず、こちらが補った窓。
    Explicit { implied: Vec<GroupElement> },
}

/// 台帳へ渡す組の中身（番号と出所が付く前）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZOrderGroupSpec {
    pub members: Vec<GroupElement>,
    pub written: WrittenForm,
}

impl ZOrderGroupSpec {
    /// `parse_zorder_tokens` の戻り値から作る。並びの記録が空なら数字の形。
    pub fn from_parsed(members: Vec<GroupElement>, normalizations: &[Normalization]) -> Self;
}

pub fn try_add_tag_group(&mut self, spec: ZOrderGroupSpec) -> Result<u32, ZOrderReject>;
pub fn set_descript_base(&mut self, spec: Option<ZOrderGroupSpec>);
pub fn rebase_descript(&mut self, spec: Option<ZOrderGroupSpec>) -> RebaseOutcome;
/// 効いている組を全部外し、`specs` を台本の組として順に載せる。
pub fn replace_all(&mut self, specs: Vec<ZOrderGroupSpec>);
```

- `ZOrderGroup` に `pub written: WrittenForm` を足す。`pending_base` は `Option<ZOrderGroupSpec>` にする（戻した後に読まれるため）。
- `from_parsed` が並びの記録の有無で形を決められるのは、数字の形では必ず空、明示の形では必ず 1 件以上になるためである（`zorder_group_ledger.rs:348-352, 406-443`）。この約束を台帳のテストで固定する。
- 形を渡し忘れると読んだ値が黙って変わるので、`Vec<GroupElement>` からの自動の変換は作らない。直すテストは 30〜40 か所で、テスト用の作り口を `zorder_test_support.rs` に置く。

**`replace_all` の約束**

- 前提: `specs` はスコープが互いに重ならない（`parse_zorder_value` が保証する）。
- 効いている descript の組があれば `pending_base` へ移す。無ければ `pending_base` に在る組をそのまま残す。
- その後で組の一覧を空にし、`specs` を `GroupSource::Tag` と新しい番号で載せる。

**置き換えの後の状態**

| 後に起きること | 使う操作 | 結果 |
|---|---|---|
| タグの `set` | 今の `try_add_tag_group` | 効いている組とだけ重なりを調べて足す。descript の組は外れているので、そのスコープは空いている |
| `\![reset,zorder]` | 今の `reset_to_descript` | 書かれた組を外し、`pending_base` の組を据える |
| シェルの切り替え | 今の `rebase_descript` | `pending_base` を捨て、新しいシェルの組を据える。書かれた組と重なれば据えずに `pending_base` へ置く |
| もう一度の書き込み | `replace_all` | 書かれた組だけを入れ替える。`pending_base` は残る |

#### zorder_property_value

```rust
/// 読めた値。空文字列は `groups` も `ignored` も空。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZOrderValue {
    pub groups: Vec<ZOrderGroupSpec>,
    /// 無視した組（値の中の位置・1 から）と理由。
    pub ignored: Vec<(usize, ZOrderReject)>,
}

pub fn parse_zorder_value(value: &str) -> Result<ZOrderValue, ZOrderReject>;
pub fn format_zorder_value(groups: &[ZOrderGroup]) -> Option<String>;
```

**読みの判定の順**

1. 長さ 0 の文字列なら、組なしで受ける（全部の解除）。
2. `;` で組に分け、組を `,` で要素に分ける。空白を落として空になる組は「空の組」で、要素を持たない。空の組は `TooFewElements { count: 0 }` として無視した組に入れる（例 `0,1;` は 2 番目の組を無視した warn が 1 件）。空でない組の中の空の要素（`0,,1` など）は読めない要素である。
3. 全部の要素を `interpret_token` で読む。読めない要素があれば `UnparsableToken`、数字の形と明示の形が両方あれば `ModeMixed` で全体を断る。`front`・`back` は読めない要素になる。
4. 空でない組を順に `parse_zorder_tokens` へ通す。`DuplicateElement` なら全体を断る。`TooFewElements` ならその組だけを無視する。
5. 4 の全部が済んでから、残った組を使い捨ての台帳へ `try_add_tag_group` で順に足す。`CrossGroupRedesignation` になった組だけを無視する。無視した組は台帳に載らないので、使用済みに数えない。
6. 採れた組が無ければ、`NoGroupLeft { reasons: Vec<ZOrderReject> }` で全体を断る。`reasons` は無視した理由で、位置の順に並べる。

重なりの判定をタグと同じ台帳の操作に任せるので、決まりが 2 か所に分かれない。`NoGroupLeft` を返すのはこの関数だけで、タグと descript の読みは返さない。

**書式**

| 効いている組 | 返す文字列 |
|---|---|
| 無し | `None` |
| 全部が数字の形 | 組ごとに、スコープ ID を書かれた順に |
| 全部が明示の形 | 組ごとに、`implied` を除いた要素を `element_text`（`s0`・`b0`）で |
| 両方が並ぶ | 明示の形の組は上と同じ。数字の形の組は要素列の全部（`bN,sN` の並び） |

**往復の約束**: `format_zorder_value` の結果を `parse_zorder_value` に通すと、無視される組は無く、要素列は元と同じになり、もう一度書式へ戻すと同じ文字列になる。補う位置が要素の並びだけで決まるためである（`zorder_group_ledger.rs:372-403`）。

### areka-runtime

#### zorder_apply と ZOrderShare

```rust
pub fn apply_directive(ledger: &mut ZOrderGroupLedger, directive: &ZOrderDirective);
/// 値を読み、断らなければ置き換える。`Err` は断った理由の語。
pub fn apply_property_value(ledger: &mut ZOrderGroupLedger, value: &str) -> Result<(), String>;

#[derive(Clone, Default)]
pub struct ZOrderShare { /* Arc<Mutex<ZOrderGroupLedger>> */ }

impl ZOrderShare {
    /// 錠を取って台帳を触る。`f` は何も待たず、この口を重ねて呼ばない。
    pub fn with<R>(&self, f: impl FnOnce(&mut ZOrderGroupLedger) -> R) -> R;
}

pub fn run_zorder_drain_phase(share: &ZOrderShare, seat: GhostSeatId, world: &mut World);
```

- `apply_directive` は、今の関数を移すだけで、受理と拒否の記録の字面を変えない。
- `run_zorder_drain_phase` は、窓の一覧が無ければ何もせずに戻る。在れば、錠の中で鎖を組み、錠を放してから不在の記録と公開を行う。相の名前は変えない（計測の相の名前と約 70 か所の呼び出しが使っている）。冒頭の説明は、取り出しをやめたことに合わせて書き直す。
- `ZOrderCueSink` は、担当のタグを `share.with(|ledger| apply_directive(ledger, &directive))` で当て、今と同じく次のフレームを起こす。
- `test_support::zorder_ledger` は台帳の写しを返す。錠を持ったままの参照を返すと、テストの中で重ねて取って止まることがあるためである。

**記録**（どれも wintf の `log_group_applied`〔debug〕・`log_group_rejected`〔warn〕）

| 場合 | 件数 | 中身 |
|---|---|---|
| 書けた | 1 | `action=replace groups=<数> value=<書式へ戻した値。無ければ ->` |
| 一部の組を無視した | 無視した組ごとに 1 | `reason=PropertyGroupIgnored(<位置>):<理由> tokens=<書かれた値の全体>` |
| 全体を断った | 1 | `reason=Property:<理由> tokens=<書かれた値の全体>` |

全体を断ったときは、無視した組の行を別に出さない。理由の語は今の `reject_reason_text` を使い、`NoGroupLeft` は中の理由を `/` でつなぐ（値が `1` なら `Property:NoGroupLeft(TooFewElements(1))`）。

#### ZOrderPropertyHome

```rust
pub struct ZOrderPropertyHome { /* ZOrderShare */ }
impl FastHome for ZOrderPropertyHome { /* read_text・write_text・clear */ }
/// `currentghost.seriko.zorder` をゴーストの層に登録する 1 件。定義の中の名前の形の行に `// ukadoc: <URL>` を添える。
pub fn fast_home_entry(share: ZOrderShare) -> FastHomeEntry;
```

- `read_text`: 錠の中で `format_zorder_value` を呼ぶ。
- `write_text`: 錠の中で `apply_property_value` を呼ぶ。書けたら錠を放した後に `TickWaker::new().wake()` で次のフレームを起こす。断ったら `FastWriteError::InvalidValue` を返し、起こさない。
- `clear`: 何もしない。呼ばれるのは層の置き場を付け替えるときで、今の本番ではシェルとバルーンの層だけである（`areka-ghost/src/runtime.rs:262, 275`）。設定の寿命は台帳の側が決める。

### areka-sylphya

```rust
// keytable.rs
fast_writable("currentghost.seriko.zorder"),   // home: Fast, by_name: Writable
/// 名前で書くと速い住み場所へ届く名前か。
pub fn writes_fast_home(name: &str) -> bool;

// fast.rs
pub enum FastWriteError {
    /// 値が受け付けられない。記録は住み場所が済ませている。
    InvalidValue(String),
    /// ほかの理由で書けない。
    Failed(String),
}
fn write_text(&self, path: &PropPath, value: &str) -> Result<(), FastWriteError>;

// kvs.rs の WriteFailed に足す
/// 値が受け付けられないので書かなかった（何も変わっていない・記録済み）。
InvalidValue { key: String, reason: String },
```

- 番人の `fast_write` は、`InvalidValue` では記録を出さず、`Failed` では今のとおり error を出す。
- `WriteOutcome` に新しい種類を足さず `WriteFailed` に足すのは、書きの結果をまとめる `split_write`・`outcome_of` を変えずに済むためである。`WriteFailed` を見ない呼び手は「書けなかった」として扱うので、書けたと誤ることはない。
- **投函だけの書き込み** `SylphyaPublisher::set` は、今は名前で書ける鍵を必ずメモリーへ書く（`guardian.rs:226-228`）。速い名前では、どこからも読めない所へ入る。番人が `Effect::SetDottedPerAsker` を当てるときに `rule_of` で住み場所を引き、`Fast` なら `PersistScope::Ghost` で `fast_write` へ渡す。
- 鍵の表は名前の形で当てるので、ほかの名前の行き先は変わらない。

### areka-ghost

```rust
// runtime_gate.rs
pub struct FastHomeEntry { pub shape: PullShape, pub layer: PersistScope, pub home: Arc<dyn FastHome> }

#[derive(Default)]
pub struct BootExtras {
    pub gate: Option<Box<dyn TalkGate>>,
    /// 番人を起こした直後に登録する速い住み場所。
    pub fast_homes: Vec<FastHomeEntry>,
}
```

- `boot_with_gate` と `boot_wired` の最後の引数 `gate` を `extras: BootExtras` に替える。引数の数は 7 のままで、直す呼び出しは 6 か所である。`GhostBootOptions` の欄にすると、組み立てを書いた約 30 か所を直すことになる。
- 登録は `spawn_ghost_sylphya` の戻りの直後に行う（`runtime.rs:683-687`）。SHIORI・台本・書きの列のどれも、まだ動いていない。
- `ScriptPropSetCueSink` は、積めた後に `writes_fast_home(name)` が真なら `queue.settle()` を待つ。冒頭の「積むだけで待たず」の説明に、この例外と理由を書く。

**書き込みの答え**

| 結果 | 台本の書きの列 | SHIORI | MCP |
|---|---|---|---|
| 書けた | debug（今と同じ） | 今と同じ | `OK:written to the ghost layer`（今と同じ） |
| 値の誤り | debug `property_set_value_refused` | 400（`Reason` 無し）と debug `host_request_value_refused` | `NG:the value was refused (<理由>); nothing was changed`。MCP の側では記録しない |
| ほかの失敗 | 今と同じ | 今と同じ | 今と同じ |

400 は、引数の誤りに今返している番号である（`host_request_sink.rs` の `invalid`）。`Reason: forbidden` は「名前では書けない」に使っているので付けない。値の誤りの warn は `ZOrderPropertyHome` の 1 件だけで、ほかは debug にとどめる。

### areka（MCP）

```rust
// set_property_fast.rs
/// 速い住み場所の名前を `ghost` 以外の層へ書こうとしていれば、記録を 1 件残して断りの答えを返す。
pub(super) fn refuse_other_layer(layer: Layer, value: &str, ghost: &str, property_name: &str) -> Option<ToolOutcome>;
```

- 判定は `layer != Layer::Ghost && writes_fast_home(property_name)`。`handle_with_env` が、書く仕事を積む前に呼ぶ。
- 答えは表示倍率と同じ文 `NG:this property can be written only to the ghost layer; nothing was written` を使う。`LAYER_REFUSED` を共有する。
- 記録は warn 1 件、`event = "mcp_set_property_layer_refused"`、欄は `ghost`・`property_name`・`layer`・`value`。番人へは送らないので、error は重ならない。
- 答えの表には「値の誤り（重なり順）」と「重なり順の設定をほかの層へ書いた」の 2 行を足す。`<理由>` の部分は、テストの側で置き換えて突き合わせる。

## Data Models

- **組** `ZOrderGroup`: 番号・要素列・出所・書かれた形。どのスコープも高々 1 つの組に入る（今の約束のまま）。
- **外してある descript の組** `pending_base`: 高々 1 つ。効いている descript の組と同時には在らない。入るのは、切り替えで重なったときと、書き込みで外したときの 2 通りになる。
- 保存する物は無い。設定は台帳と一緒に消え、次の起動へ残らない。

## Error Handling

| 誤り | 扱い |
|---|---|
| 値の誤り（全体） | 台帳を触らない。warn 1 件。答えは上の表 |
| 組だけの無視 | 残りを採る。無視した組ごとに warn 1 件。答えは「書けた」 |
| MCP のほかの層 | 書く前に断る。warn 1 件 |
| 書きの列・番人が止まっている | 今の error の記録と答えのまま。台本は続く |
| 住み場所が登録されていない | 今の `no_home` の扱いのまま（下の節） |

### 配線が無い起動

毎フレームの配線を作れなかったときの代わりの起動（`areka-session/src/ghost_session.rs:518`）と、配線を持たないテストの起動では、速い住み場所を登録しない。

- 読みは値なしになる。
- 書きは「住み場所が無い」という error を番人が残し、`WriteFailed::Volatile` になる。SHIORI には 500、MCP には `NG:failed to write the property` が返る。
- 台帳だけを登録して「書けた」と答える形は採らない。この起動には設定を窓へ当てる相が無く、タグも効かないためである。

### 書き込みの入口ごとの違い

SHIORI の `SetProperty` では、値の先頭の空白が届く前に落ちる（`shiori4` 0.1.1 の `Headers::parse` が `trim_start` を通す）。そのため、空白だけの値は空文字列として届き、全部の解除になる。台本と MCP では空白だけの値が届き、断られる。見出しの読み方は SHIORI の伝達の決まりで、本機能からは区別できない。空の `Reference1` は空文字列として届くので、SHIORI からの解除は動く。

## Testing Strategy

テストの名前と説明に、spec の名前と要件の番号を書かない。

### Unit Tests（Linux でも読める純粋な判定。実行は Windows）

1. `format_zorder_value`: 数字だけ・明示だけ・両方・補った窓・`surface0` の短縮・組なし・据え損ねた descript の組が載らないこと（1.1〜1.9）。
2. `parse_zorder_value`: 空文字列、空白だけ、`;` だけ、`1`、`0;0,1`、`0,1;1,2;3,4`、`s0,b0;2`、`0,1;b2,b2`、`0,,1`、`front,0,1`、`0,1;` のそれぞれの結果（2.2〜2.4、3.1〜3.6、3.11）。
3. 往復: 数字の形・明示の形・両方が並ぶ台帳のそれぞれで、読む → 書く → 要素列の並びと読んだ文字列が同じ（2.5、6.6）。
4. `replace_all` の後のタグ・解除・シェルの切り替え。descript の組が在る・無い・据え損ねていた、の 3 通りから始める（2.1、4.1〜4.5）。
5. 速い名前への `InvalidValue` が `WriteOutcome::Failed(InvalidValue)` になり番人が記録を出さないこと、投函だけの書き込みが同じ住み場所へ届くこと、ほかの名前の `rule_of` の結果が変わらないこと（3.9、5.8）。

### Integration Tests

1. 本物の番人と `ZOrderPropertyHome`: 名前の大小、書いた直後の読み、断られた後の読み、warn の件数と水準、断られたときに次のフレームを起こさないこと（3.7、3.8、5.3、5.4）。
2. 起動の直後: SHIORI の接続の中から `SetProperty` 相当の書き込みを行い、失われずに読めること。descript の組が先に据わっていること（2.7）。
3. 台本の順: 書きの列を遅くした起動で、「プロパティ → タグ」「タグ → プロパティ」「プロパティ → `\![get,property]`」の結果を見る。待つ処理を外すと赤になることを確かめる（4.6、5.4）。
4. 毎フレームの相: 窓が無い間の書き込みが、窓が出たフレームで公開されること。同じ値をもう一度書いても、wintf の適用が操作 0 件になること（2.6、2.7）。後者は、wintf の公開の `apply_zorder_chain` を回し、2 回目の適用の記録が「変化なし」（`NoChange`）であることを見る（手本は `areka-placement/src/zorder_chain_tail_order_tests.rs:141`）。シェルの切り替えのテストは `frame/zorder_descript_tests.rs` に置く。切り替えの処理が `frame` の外から見えないためである。
5. 4 つの読みと 3 つの書きが同じ結果になること、別の席の設定が変わらないこと、読み取りだけの走りでも書けること、MCP のほかの層が断られること（2.8、5.1、5.2、5.6、5.9）。
6. 錠: 2 本のスレッドから書き込みと読みをくり返す間に相を回し、終わること。読んだ値がいつも書かれた値のどれかであること（5.7）。
7. MCP の答えと `areka-tools.md` の表の突き合わせ（6.5）。

### 実機（Windows・未実施）

- 書き込みの後に窓が書かれた順に並ぶこと、空文字列で並びの固定が外れること、`\![reset,zorder]` で descript の並びへ戻ること（6.7）。

## Windows で測る値と、外れたら直す所

最初のタスクで測る。どちらも骨組みは変わらない。

| 測る物 | 仮の答え | 測り方 | 外れたら直す所 |
|---|---|---|---|
| 台本が `settle` を待つ時間 | ふだんは 1 ミリ秒未満、番人がファイルへ書いている最中でも 16 ミリ秒未満 | 今のコードで `\![set,property,自由な名前,値]\![get,property,…]` をくり返し、`settle` の前後の時刻の差を見る。記憶の書き込みと重ねた場合も測る | `prop_set_script_sink.rs` の待つ所。書きの列を通さず、台本のスレッドから住み場所へ直に書く形に替える |
| 同じ並びを書いたとき、窓への書き込みが出ないこと | 出ない。計画の区間の番号だけが変わり、操作は 0 件（`wintf/src/ecs/window/zorder_chain.rs:253-305`、`zorder_chain_apply.rs:205-240`） | 今のコードで `\![reset,zorder]\![set,zorder,1,0]` を 2 回流し、適用の記録が「変化なし」になるかを見る | `replace_all`。中身と形が同じ台本の組は、前の番号を使い回す |

SSP で空文字列を書いたときに descript の組も外れるかは、確かめていない。要件で決めた扱いなので、違いが分かったら `doc/compat-architecture.md` に書く。

## 実装の順序

1. 上の 2 つを測る。
2. 台帳の `WrittenForm`・`replace_all` と、値の読みと書式。操作の引数が変わるので、`areka-runtime` の 2 つの呼び手（`zorder_drain.rs`・`zorder_descript.rs`）と、台帳を直に組むテストも同じ変更で直す。
3. `ZOrderShare` への持ち替え（先に台帳を共有し、次にタグの線を無くす）。この段ではプロパティはまだ無く、今のタグのテストが通ることを確かめる。
4. sylphya の行・誤りの型と、提供しないことのテストの置き換え（同じ変更で行わないと赤になる）。
5. 起動の直後の登録と、台本の順。
6. SHIORI と MCP の答え。
7. 文書と結合テスト、実機の確かめ。

3 と 4 は触るファイルが重ならないが、4 は 3 の途中でコンパイルできない crate のテストを使うので、同じ作業場所では並べない。

## 決めたこと

2026-12-23 の設計ディスカッションで、開発者が 6 件を推奨案のとおり承認した。

1. **台帳へ当てる時点**: 届いたその場で当てる。シェルの切り替えとの前後は届いた順になり、記録も届いた時点で出る。読む値と効く設定が同じ物になるためである。
2. **台本が待つこと**: この名前の書き込みだけ、台本のスレッドが書き終わりを待つ。待つ時間は最初のタスクで測り、外れたら台本から住み場所へ直に書く形に替える。
3. **値の誤りの答え**: SHIORI は 400（`Reason` 無し）、MCP は理由つきの文にする。
4. **配線が無い起動**: 読みは値なし、書きは失敗にする。窓に効かないのに「書けた」と答えないためである。
5. **SHIORI の空白だけの値**: 空文字列として届き、全部の解除になる。入口の違いとして要件 3.6 と互換の記録に書く。
6. **シェルの切り替えが読む値に出る時点**: descript の組を取り替えた時点とする。新しいシェルの descript は、読み込みが済むまで分からないためである。
