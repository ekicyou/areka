# Design Document: script-impact-tiers

> コードの引用は、2026-12-23 のブランチの先端 `7cb1549` のもの。2026-12-26 に `main` の `481d62e29` と突き合わせ、行数・検出点・残る名前・着地の順を直した。確かめ方は次の印で分ける。
> **実行**＝Linux で本物の `areka-parsers` を呼んで確かめた。**読み**＝コードを読んで確かめた。**未確認**＝Windows でしか確かめられない（「最初のタスクで測ること」に集めた）。

## Overview

**Purpose**: さくらスクリプトの全タグと MCP の道具に影響の段（高・中・低）を付け、中と高の実行を「誰がしたか」と一緒に `get_log` へ残す。`check_script` は、台本の中の中と高のタグを再生の前に知らせる。

**Users**: デスクトップの利用者と運用者は `get_log` で後から確かめ、AI エージェントと台本の作者は `check_script` で先に知る。後続の spec（`script-consent-window` ほか）の実装者は、段の表を引く。

**Impact**: タグも道具も止めない。変わるのは、記録・`check_script` の行・内部の運び名を台本から受けないことの 3 つである。

### Goals

- 段の表を 1 つだけ持ち、`check_script` と記録の両方がそれを引く。
- 中か高のタグの実行 1 回につき、段と出どころを持つ記録がちょうど 1 件残る。
- MCP の `set_property` が次の起動まで残る値を書けたら、答えが届いたかどうかによらず 1 件残る。
- 段の付け忘れ・文書とのずれ・前提の崩れを、テストが名前を出して知らせる。

### Non-Goals

- 同意を尋ねる窓（`script-consent-window`）、段によってタグを止めること、未実装のタグの実装。
- 出どころの運び方と `SecurityLevel` の制限の変更。
- 利用者が自分の手で行う操作（メニュー・説明書の窓のリンク・設定の窓）の段と記録。

## Boundary Commitments

### This Spec Owns

- 影響の段の型と段の表（`areka-runtime` の `impact_table`）、段の決まりの文書（`doc/impact-tiers.md`）。
- 影響の記録の形・宛先 `areka::impact`・出どころの呼び名（`areka-runtime` の `script_impact`）。
- `check_script` の段の行の形。
- 「台本から書けない `\!` の名前」の決まり（`areka-parsers` の `is_reserved_command_name`）。

### Out of Boundary

- 台本の出どころの値（`ScriptOrigin`・`TalkMeta.sender`）を決めること。本 spec は読むだけにする。
- 正典の制限の表 `script_restriction.rs`。段の表とは別の表のままにする（比べ方も目的も違う）。
- 各機能の引数の判定（`script_request`・`parse_update_command`・`classify`）。
- 内部の運び名を受ける `PropSetCueSink` の撤去（「決めたこと」の D7）。

### Allowed Dependencies

- 向き: `areka-parsers` → `areka-sakura` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`。どのクレートも、自分より左のクレートだけを引く。
- `areka-runtime` は今の通常の依存（`areka-parsers`・`areka-kanade`・`areka-ghost`・`areka-sylphya`・`tracing`）だけを使う。
- `areka-mcp` は `areka-runtime` を引かない。段の行は文字列で受け取る。
- 新しい Cargo の依存は 0 個で、`Cargo.toml` は変えない。

### Revalidation Triggers

- `ScriptOrigin`・`TalkSender` に種類が増えた（出どころの呼び名を決め直す）。
- `Instruction` に命令が増えた（段を引く `match` でコンパイルが止まる）。
- 受け手の表に中か高の行が増えた（「記録を残す受け口」のテストが赤になる）。
- 台本から名前で書けて、ファイルに残る鍵が増えた（要件 2.8 のテストが赤になる）。
- `extractarchive` などを実装し、書く先を管理するフォルダに制限しない（段を高に直す）。

## Architecture

### Existing Architecture Analysis

- 配送係は、台本ごとに受け口を複製し、最初の合図より前に `begin_talk(talk_id, origin, &meta)` を呼ぶ（読み・`areka-ghost/src/dispatcher.rs:436-451`）。中・高を受ける受け口は `ReadmeCueSink`・`InstallCueSink`・`UpdateCueSink` の 3 つだけである。
- `Clone` を持つ受け口は一括の実装に乗るので `begin_talk` を上書きできない。`Clone` を外して `BootCueSink` を実装する先例は `ReadmeCueSink`・`OtherGhostCueSink` に在る。
- `\j[…]` と `\![\j,…]` は、読んだ後は同じ命令になる（実行）。見分けられるのは台本を読む段だけである。
- `set_property` は、書く仕事を共有の列 `WriteQueue` へ積み、UI スレッドが毎フレーム結果を覗いて答える。待つ側が居なくなった・宛先のゴーストが替わった・終了が始まったときは、書けていても答えを作る関数（`answer`・`alias_answer`）を通らない（読み・`mcp/mod.rs` の `poll_later`、`set_property.rs` の `peek_with`）。

### Architecture Pattern & Boundary Map

採る形は「段の表 1 つ・記録の関数 1 組・呼ぶのは実行へ渡した所」である。

```mermaid
graph TB
    Doc[doc impact-tiers]
    subgraph parsers
        Decode[decode reserved name]
    end
    subgraph runtime
        Table[impact_table]
        Record[script_impact]
    end
    subgraph session
        ReadmeSink[ReadmeCueSink]
        Opener[opener execute]
    end
    subgraph app
        InstallSink[InstallCueSink]
        UpdateSink[UpdateCueSink]
        SetProp[set_property job]
        Check[check_script_impact]
    end
    Log[get_log status]
    Decode --> Table
    Table --> Record
    Table --> Check
    Record --> ReadmeSink
    ReadmeSink --> Opener
    Record --> InstallSink
    Record --> UpdateSink
    Record --> SetProp
    Opener --> Log
    InstallSink --> Log
    UpdateSink --> Log
    SetProp --> Log
    Doc -.test.- Table
```

### 決めたこと

| # | 決めること | 答え | 理由 |
|---|---|---|---|
| D1 | 記録を出す所 | 3 つの受け口が共通の関数を呼ぶ。開く系だけは、OS へ渡す `opener::execute` の今の記録に欄を足す | 配送の 1 か所で出すと、引数の誤りで断ったタグにも記録が残り、開く系は 2 件になる（要件 4.5・4.6） |
| D2 | 段の表の置き場 | `areka-runtime` | 受け手の表と見本の表が同じクレートに在り、`areka-session` と `areka` の両方が引ける |
| D3 | 表の行の形 | 「`\!` の名前・第 1 引数・第 2 引数の条件」「`\!` でないタグの綴り」「`%` の変数」「地の文」の 4 種類 | 第 2 引数で段が変わる行が 2 通りある。有無で変わる `createnar`・`createupdatedata` と、値で変わる `dropdefault,url`（中）／`dropdefault,file`（低） |
| D4 | 運び名を落とす所と印 | `decode_passthrough_bang` で `Raw` にし、新しい印 `ReadNote::ReservedCommand` を付ける。印の検出点は今の `CommandUnhandled` | 再生の警告（`raw_ignored`）・strict・`check_script` が今の道だけで 1 件ずつ出る。検出点の数は 21 のまま |
| D5 | 記録の種別 | 宛先 `areka::impact` を新しく作り、`RULES` に `status`・完全一致で 1 行足す | 開く系の今の記録も `status` なので、`log_type=status` だけで全部読める。`install_cue` の宛先は `get_log` に残さない決まりで使えない |
| D6 | `set_property` の記録を出す所 | 書きの列のスレッドの上、書けた直後 | 答えの時間切れ・ゴーストの切替・終了があっても、書けたものは必ず残る。UI スレッドの答えの側に置くと落ちる |
| D7 | `PropSetCueSink` | 残す | 消すと 277 行の受け口・受け手の表の行・テスト 3 本が動き、設計済みの `check-script-arg-checks` が数える「内部用 6 つ」も変わる。台本からの道は D4 で閉じる |
| D8 | エイリアスの今の記録 `mcp_set_property_alias_written` | 影響の記録に置き換えて消す | 同じ 1 回に 2 行残さない。今の行は `get_log` に残らず、欄（`kind`・`rows`）は名前と値から分かる |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 言語 | Rust（ワークスペースの版のまま） | 全部 | 新しい依存は無い |
| 記録 | tracing（既存） | 影響の記録 | 新しい宛先 `areka::impact` |
| テスト | `log-capture-kit`・`areka-runtime` の `test-support`（既存） | 記録の件数・見本の合図 | `Cargo.toml` は変えない |

## File Structure Plan

行数は今の `wc -l` と見込みである。上限は 1 ファイル 1,000 行。

### 新しいファイル

```
doc/
└── impact-tiers.md                      # 段の決まり・段の表・道具の表・段ごとの扱い・記録の読み方
crates/
├── areka-runtime/src/
│   ├── impact_table.rs                  # 段の型・段の表・段を引く関数（約 400）
│   ├── impact_table_tests.rs            # 全行の判定・重なり・受け手の表・文書・鍵の表との突き合わせ（約 300）
│   ├── impact_table_catalog_tests.rs    # ukadoc の一覧の全項目が表に在るか（約 80）
│   ├── script_impact.rs                 # 出どころの呼び名・控え・影響の記録（約 170）
│   └── script_impact_tests.rs           # 呼び名の全部の組・記録の欄（約 180）
├── areka-parsers/src/sakura/
│   └── decode_reserved_tests.rs         # 書けない名前と正典の綴り（約 90）
├── areka-session/src/readme/
│   └── opener_impact_tests.rs           # 開く系 6 つ × 出どころ 2 つ・渡す前の失敗（約 200）
├── areka-mcp/src/tools/
│   └── tools_impact_doc_tests.rs        # 道具の一覧と文書の表（約 60）
└── areka/src/
    ├── mcp/check_script_impact.rs       # 読みの列から段の行を作る（約 50）
    ├── mcp/check_script_impact_tests.rs # 段の行の位置・順・返さない範囲（約 150）
    ├── mcp/set_property_impact.rs       # 残る名前の判定と記録の呼び出し（約 45）
    ├── mcp/set_property_impact_tests.rs # 残る名前・残らない名前・答えが届かないとき（約 250）
    └── runtime_tests/script_impact_tests.rs # インストール・更新 × 出どころ 2 つ・低は 0 件・運び名（約 280）
```

### 変えるファイル

| ファイル | 今の行数 | 変えること |
|---|---|---|
| `crates/areka-parsers/src/sakura/model.rs` | 189 | `ReadNote::ReservedCommand`・`is_reserved_command_name`・運び名 2 つの説明の直し |
| `crates/areka-parsers/src/sakura/mod.rs` | 55 | 上の関数の公開とテストの宣言 |
| `crates/areka-parsers/src/sakura/decode.rs` | 494 | `decode_passthrough_bang` に `notes` を渡し、書けない名前を落とす |
| `crates/areka-sakura/src/strict.rs` | 295 | `read_note_point` に腕 1 つ |
| `crates/areka-ghost/src/prop_sink.rs` | 277 | 説明 2 か所（台本からは届かないこと） |
| `crates/areka-runtime/src/lib.rs` | 808 | モジュールの宣言 2 つ |
| `crates/areka-session/src/readme.rs` | 364 | `ReadmeRequest::Open` に `impact`・`submit_for_talk` への受け渡し |
| `crates/areka-session/src/readme/readme_cue.rs` | 176 | `begin_talk` で控えを作り、開く要求に載せる |
| `crates/areka-session/src/readme/opener.rs` | 417 | `OpenContext` に `impact`・記録 3 か所に欄 |
| `crates/areka-session/src/log_history.rs` | 779 | `RULES` に 1 行 |
| `crates/areka/src/install/install_cue.rs` | 160 | `Clone` を外して `BootCueSink` を実装・送れた後の記録 |
| `crates/areka/src/update/update_cue.rs` | 210 | 同上・読み取りだけの旗 |
| `crates/areka/src/mcp/set_property.rs` | 399 | 書く仕事の中で記録を呼ぶ・エイリアスの今の記録を消す |
| `crates/areka/src/mcp/check_script.rs`・`mcp/mod.rs` | 81・207 | 段の行を作って渡す・モジュールの宣言 |
| `crates/areka-mcp/src/tools/check_script.rs` | 120 | 段の行の型・`render` の引数・道具の説明 |
| `crates/areka/src/runtime_tests/alloc_talk_test_support.rs` | — | 足場にインストールと更新の受け口を足す |
| `doc/README.md`・`doc/ssp-mcp/areka-tools.md`・`doc/ssp-mcp/log-convention.md`・`doc/COMPAT_ARCHITECTURE.md` | — | 「文書」の節 |

直すテストは「Testing Strategy」の「期待を変えるテスト」に書く。

## System Flows

### 中・高のタグの実行

```mermaid
sequenceDiagram
    participant D as Dispatcher
    participant S as Sink
    participant T as impact_table
    participant F as Feature
    participant L as Log
    D->>S: begin_talk origin meta
    S->>S: keep ImpactCaller
    D->>S: emit cue
    S->>S: judge arguments
    alt refused or readonly
        S->>L: existing record only
    else accepted
        S->>F: send request
        S->>T: tier of name and params
        S->>L: impact record
    end
```

- インストールと更新は、送れた後に記録する。送れなければ今の警告だけを残す。受け手の側の記録（`install_order_queued` など）とは前後することがある。
- 開く系では、受け口は段と出どころを要求に載せるだけにする。記録は `opener::execute` が、行き先を解いて OS へ渡す直前に 1 件残す（今の位置のまま）。
- 記録が起きる条件をまとめると次のとおり。

| 起きたこと | インストール・更新 | 開く系 |
|---|---|---|
| 引数の誤り | 今の警告だけ | 今の `open_external_rejected` だけ |
| 読み取りだけの走り | 今の断り `readonly_refused` だけ | 当たらない（開く系は読み取りだけでも開く。今のまま） |
| 要求を送れない | 今の警告だけ | 今の `readme_cue_send_failed` だけ |
| 行き先を解けない・開くスレッドが無い | — | 今の失敗の記録に段と出どころを足す |
| 渡した後の失敗 | 影響の記録の後に、今の失敗の記録 | `open_external`（段つき）の後に、今の失敗の記録 |

### `set_property` の記録

```mermaid
sequenceDiagram
    participant U as UI thread
    participant Q as Write queue thread
    participant L as Log
    U->>Q: push job with name value ghost
    Q->>Q: write
    alt Written and kept in file
        Q->>L: impact record
    end
    Q-->>U: outcome
    U->>U: peek and answer or give up
```

記録は結果を UI へ送るより前に出す。答えを受け取った側が続けて `get_log` を呼べば、必ず載っている。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2, 1.3, 1.4, 1.5 | 段の決まり | impact_table・文書 | `Impact`・`TagForm` | — |
| 1.6 | 道具も同じ決まり | 文書・set_property_impact | 道具の表 | — |
| 2.1, 2.2, 2.3 | 全タグの表・1 つの表・段なし | impact_table・一覧との突き合わせ | `impact_of`・`impact_of_command` | — |
| 2.4 | 受け手の付け忘れ | impact_table のテスト | `ledger_keys` | — |
| 2.5, 2.6 | 文書とのずれ・重なり | impact_table のテスト・文書 | 印 `impact-tags` | — |
| 2.7 | 受け手と同じ読み方 | impact_table | 大文字小文字を区別して比べる | — |
| 2.8 | 前提の見張り | impact_table のテスト | `KEY_TABLE` | — |
| 3.1, 3.2, 3.3 | 動きを変えない | 受け口・opener | 記録は送った後に足すだけ | 実行の流れ |
| 3.4 | 制限で止まるタグ | 受け口 | `script_restriction.rs` は不変。記録を呼ぶ受け口に制限の行は無い | — |
| 4.1, 4.4 | 1 回 1 件・`status` | script_impact・受け口・`RULES` | `record_command` | 実行の流れ |
| 4.2, 4.3 | 出どころの区別 | script_impact | `ImpactCaller::of_talk` | — |
| 4.5, 4.9 | 「開いた」記録に足す | opener | `OpenContext.impact` | 実行の流れ |
| 4.6, 4.10 | 断りでは残さない | 受け口 | 断りの枝の後ろに置く・`readonly` | 条件の表 |
| 4.7 | 渡した後の失敗 | opener・受け口 | — | 条件の表 |
| 4.8 | 未実装は今のまま | 受け口 | 記録を呼ぶ所が無い | — |
| 5.1, 5.2, 5.3, 5.4, 5.5 | 段の行 | check_script_impact・render | `ImpactLine` | — |
| 5.6, 5.7, 5.8 | 返す範囲 | check_script_impact・文書 | 読みの列を全部見る | — |
| 5.9 | ほかの答えは不変 | render だけを変える | — | — |
| 6.1, 6.2, 6.3, 6.5 | 書けない名前 | decode・strict | `is_reserved_command_name` | — |
| 6.4, 6.6 | 正典の綴りと起動の回数 | decode | 別の腕を通る | — |
| 7.1, 7.2, 7.3, 7.4, 7.5, 7.6 | 文書 | 文書・道具の説明・`model.rs` | — | — |
| 8.1, 8.2, 8.3, 8.4, 8.5 | 確かめ方 | テスト | 「Testing Strategy」 | — |
| 9.1, 9.7 | 道具の表と一覧 | 文書・tools_impact_doc_tests | 印 `impact-tools` | — |
| 9.2, 9.3, 9.8 | `set_property` の記録 | set_property_impact | `record_if_kept` | 記録の流れ |
| 9.4, 9.5, 9.6 | ほかの道具は不変 | 変えない | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| reserved name | `areka-parsers` | 台本から書けない `\!` を落とす | 6.1–6.5 | なし | Service |
| impact_table | `areka-runtime` | 段の表と引き方 | 1.1–1.5, 2.1–2.8 | `areka-parsers`（P0） | Service |
| script_impact | `areka-runtime` | 出どころの呼び名と記録 | 4.1–4.4 | impact_table（P0） | Service, Event |
| 開く系 | `areka-session` | 今の記録に段と出どころを足す | 4.5, 4.7, 4.9 | script_impact（P0） | Event |
| インストールと更新の受け口 | `areka` | 送れた後に記録する | 4.1, 4.6, 4.10 | script_impact（P0） | Event |
| set_property_impact | `areka` | 残る値を書けたら記録する | 9.2, 9.3 | script_impact（P0）・`KEY_TABLE`（P0） | Event |
| check_script の段の行 | `areka`・`areka-mcp` | 中と高のタグを知らせる | 5.1–5.9 | impact_table（P0） | API |
| 文書 | `doc/` | 決まり・表・読み方 | 7.1–7.6, 9.1 | — | — |

### areka-parsers

#### reserved name（`model.rs`・`decode.rs`・`strict.rs`）

```rust
/// 台本から `\![…]` で書けない名前か（areka の中の運搬名の決まり）。
pub fn is_reserved_command_name(name: &str) -> bool;   // 頭が `\` か `areka.`

pub enum ReadNote {
    UnknownTag,
    Unclosed,
    ArgumentDefaulted,
    /// 台本から書けない名前の `\!` なので `Raw` にした。
    ReservedCommand,
}

fn decode_passthrough_bang(args: Vec<String>, notes: &mut Vec<ReadNote>) -> Instruction;
```

- 名前が当たれば、`notes` に `ReservedCommand` を足し、`Instruction::Raw(reconstruct_tag("!", &args))` を返す。当たらなければ今と同じ `GenericCommand` を返す。
- `\+`・`\_+` も同じ関数を通るが、名前は `change` なので当たらない。`\f`・`\C`・`\p`・`\v`・`\j` の正典の綴りは別の腕が作るので、この関数を通らない（読み）。`\![*]`・`\![text,reveal,…]` は名前が当たらない。
- 名前の前に空白のある `\![ areka.prop.set,…]` は当たらず、今と同じに誰も拾わない（実行・無害）。
- `read_note_point` は `ReservedCommand` を `DetectionPoint::CommandUnhandled` へ写す。`check_script` も strict も印をこの関数へ通すので、`unknown_command` が今の文面で 1 件ずつ出る。
- 再生では `compile` の `Raw` の腕が `raw_ignored` を 1 件残す。欄 `head` に綴りの頭 64 字が載るので、名前が分かる。文は「知らないタグを捨てる」のまま変えない。
- 今との違い: 今の「誰も拾わない `\!`」は合図になるので、それだけの台本でも前の台詞を消す。運び名の `\!` だけの台本は合図が 1 つも出ないので、前の台詞が残る。要件 6.2 の「その命令だけを飛ばす」に合わせた。

### areka-runtime

#### impact_table

```rust
/// 影響の段（低い方から順）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Impact { Low, Medium, High }

impl Impact {
    /// `"low"`・`"medium"`・`"high"`。
    pub fn as_str(self) -> &'static str;
}

/// `\!` の第 2 引数の条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Second { Any, Is(&'static str), Written, Omitted }

/// 段の表の 1 行が当たる綴り。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagForm {
    /// `\![name,first,second,…]`。`first` が `None` なら第 1 引数を問わない。
    Command { name: &'static str, first: Option<&'static str>, second: Second },
    /// `\!` でないタグ（`\` を除いた綴り。引数を問わない）。
    Tag(&'static str),
    /// `%` で始まる変数の全部。
    Variable,
    /// 地の文。
    Text,
}

pub struct ImpactRow { pub form: TagForm, pub impact: Impact }

pub static IMPACT_ROWS: &[ImpactRow];

/// 汎用の運び手の名前と引数（第 1 引数から）の段。名前の頭が `\` なら、残りの綴りで `Tag` の行を引く。
/// 表に無ければ `None`。
pub fn impact_of_command(name: &str, params: &[&str]) -> Option<Impact>;

/// 読んだ命令 1 つの段。表に無い・閉じていない・書けない名前なら `None`。
pub fn impact_of(read: &areka_parsers::sakura::Read) -> Option<Impact>;
```

行の書き方:

- 1 行 1 タグで、`const fn` の短い組み立て（`bang`・`bang_arg`・`tag` など）で書く。付録の全部で 258 行（高 41・中 16・低 201）になる（`\![parallel…]` を除く 257 行は実行。同じ引き方の試作に付録を写し、全行が自分の段だけに当たること、受け手の表の `\!` の行が全部載ることを確かめた。2026-12-26 に 258 行で引き直し、受け手の表の 60 行のうち書けない名前の `areka.prop.set` を除く 59 行が、段 1 つに当たった）。
- 付録の `…` は `Second::Any` で書く。`\![timemachine,…]`・`\![anim,…]` のように名前だけで決まるものは `first: None` にする。`\![parallel]`・`\![parallel,1]`・`\![parallel,0]` も `first: None` の 1 行（低）で持つ。
- 付録が第 1 引数を並べている族（`reload`・`sound`・`cancel`・`gamepad`・`open` など）は、並んだものだけを 1 行ずつ書く。`\![reload,知らない語]` は段なしになる。
- 第 2 引数の条件は 3 種類で足りる。`Written` は第 2 引数が在って空でない、`Omitted` は無いか空。
  - `\![execute,createnar]`＝中（`Omitted`）、`\![execute,createnar,出力先]`＝高（`Written`）。`createupdatedata` も同じ。
  - `\![execute,dropdefault,url,…]`＝中、`\![execute,dropdefault,file,…]`＝低（`Is`）。ほかの第 2 引数は段なし。

引き方:

- 名前と引数は、大文字小文字を区別して完全に一致するかで比べる。受け手の表 `ConsumerLedger::consumer_of` と受け口に揃える（要件 2.7）。
- `impact_of` の `GenericCommand` の腕は `impact_of_command` へ任せる。開く系の受け口は `\j` を名前 `\j` のまま `stamp` へ渡すので、ここで読み替えないと高の `\j` に段が付かない。
- 当たる行は高々 1 つである。行の優先順位は作らず、2 行が重なればテストを赤にする。
- `impact_of` は、命令を表の鍵へ写してから表を引く。`match` は `_` を使わずに書き、命令が増えたらコンパイルが止まるようにする。

| 命令 | 表の鍵 |
|---|---|
| `GenericCommand`（名前の頭が `\`） | `Tag(残りの綴り)`。`\j`・`\v` と、後から足す `\t` などがそのまま当たる |
| `GenericCommand`（ほか） | `Command`。`%*` は `\![*]`、`\+`・`\_+` は `\![change,ghost,…]` と同じ命令で届く |
| `Raw`（印が `UnknownTag`） | 頭の `\` から最初の `[` の手前までの綴りで `Tag` を引く（`\6`・`\7`・`\m[…]`・`\i[…]`） |
| `Raw`（印が `Unclosed`・`ReservedCommand`） | 段なし |
| `SpeakerScope`・`Surface`・`BalloonSurface`・`Wait`・`NewLine`・`Choice`・`Cursor`・`End`・`Clear`・`Append`・`NoChoiceTimeout`・`Quit`・`Font`・`Anchor`・`AnchorEnd`・`CharCodeDropped` | 順に `p`・`s`・`b`・`w`・`n`・`q`・`_l`・`e`・`c`・`C`・`*`・`-`・`f`・`_a`・`_a`・`_u` |
| `SystemVar`・`Text` | `Variable`・`Text` |

- `\0`・`\h`・`\_w[…]`・`\_m[…]` のように別の綴りが同じ命令になるものは、代表の鍵で引く。元の綴りの行も表に置き（文書の表と全タグの網羅のため）、「全行の見本を読ませて段を比べる」テストが、代表の行と段が同じことを確かめる。

#### script_impact

```rust
/// 影響の記録の宛先。
pub const IMPACT_TARGET: &str = "areka::impact";

/// 「誰がしたか」の控え（受け口が `begin_talk` で作る）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpactCaller { /* by: String, level: Option<&'static str>, ghost: String */ }

impl ImpactCaller {
    pub fn of_talk(origin: &ScriptOrigin, meta: &TalkMeta) -> Self;
    /// 台本を通らない MCP の道具。
    pub fn of_tool(tool: &str, ghost: &str) -> Self;
    pub fn by(&self) -> &str;
    pub fn level(&self) -> Option<&'static str>;
}
/// `begin_talk` を受けていない控え（`by` は `unknown`）。
impl Default for ImpactCaller { /* … */ }

/// 中か高のタグ 1 つの段と出どころ（開く系が要求に載せる）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpactStamp { pub impact: Impact, pub caller: ImpactCaller }

/// 段が中か高なら組を作る。低・段なしなら `None`。
pub fn stamp(caller: &ImpactCaller, name: &str, params: &[&str]) -> Option<ImpactStamp>;

/// 受け口が要求を送れた後に呼ぶ。段が中か高のときだけ 1 件残す。
pub fn record_command(caller: &ImpactCaller, name: &str, params: &[&str]);

/// 次の起動まで残る値を道具が書けた後に呼ぶ（段は中）。必ず 1 件残す。
pub fn record_kept_value(caller: &ImpactCaller, layer: &str, property_name: &str, value: &str);
```

出どころの呼び名（欄 `by`）。上から順に当てる。

| 条件 | `by` | 要件 4.2 の呼び名 |
|---|---|---|
| `sender` が `Tool(名)` | `mcp:名`（`mcp:sakurascript`・`mcp:raise_event`） | MCP の `sakurascript`／`raise_event` |
| `sender` が `Ghost(名)` | `other_ghost:名` | 別のゴースト |
| `sender` が `Runner` で、`SenderType` に `raise`・`property`・`embed` のどれかが在る | `event_reply` | 台本が起こしたイベントへの応答 |
| `sender` が `Runner` で、ほか | `ghost` | ゴースト自身（SHIORI が自分から送った台本を含む） |

- 先に `sender` を見るので、`origin` の値が同じ `MCP_SEND` と `HOST_POST` を取り違えない。`embed` は未実装の `\![embed]` の分で、今は届かない。
- `\![move,…,--event=…]` の終わりの知らせ・`\![raiseother]` の失敗の知らせ・選択肢のイベントへの応答は、運ばれている値が `GHOST` なので `ghost` になる。値をそのまま使う決め（Q7）に従い、`doc/impact-tiers.md` にも書く。
- `TalkSender` の `match` は `_` を使わずに書く。SSTP の受信などで種類が増えたらコンパイルが止まる。
- 選択肢の `script:` は、`kanade` が元の台本の `origin` と `sender` を写しているので（読み・`talk_origin.rs` の `of_shown`）、ここでは何もしない。

**Event Contract**: どれも `info`、宛先は `areka::impact`、`get_log` では `status`。

| 欄（この順） | タグ（`event = "script_impact"`） | 道具（`event = "tool_impact"`） |
|---|---|---|
| `impact` | `medium`／`high` | `medium` |
| `by` | 上の表 | `mcp:set_property` |
| `security_level` | `local`／`external` | 無し |
| `ghost` | 実行したゴースト | 宛先のゴースト |
| 対象 | `tag`＝組み直した綴り（例 `\![execute,install,url,https://example.com/a.nar]`） | `layer`・`property_name`・`value`（呼び手が渡したまま） |

`get_log` での例（値の写し方は `log-convention.md` 4 章のとおり）:

```
#57 2026/12/23 12:00 [STAT] STAT : [impact] handed the command to its feature event="script_impact" impact="medium" by="mcp:sakurascript" security_level="local" ghost="えも" tag=\![execute,install,url,https://example.com/a.nar]
#58 2026/12/23 12:01 [STAT] STAT : [impact] wrote a value that is kept until the next start event="tool_impact" impact="medium" by="mcp:set_property" ghost="えも" layer="ghost" property_name="areka.scaling.shell" value="150"
```

- `tag` は、今の `open_external` と同じに `%` で渡して逆斜線を 1 つのまま残す。台本が書いた文字がそのまま入るので、`impact`・`by`・`security_level`・`ghost` を必ず前に置く。綴りの中に `by=…` に似た文字が在っても、先に出る本物の欄と取り違えない。
- `by`・`ghost`・`property_name`・`value` は文字列の欄として渡す（引用符とエスケープが付く）。
- 綴りと値は伏せない（Q9）。長い値は、`get_log` の本文の上限 4,096 字で切られる。

### areka-session（開く系）

```rust
pub enum ReadmeRequest {
    Readme,
    Open { dest: Destination, runner: TalkRunner, impact: Option<ImpactStamp> },
    Settings { id: Option<String> },
}

pub(crate) struct OpenContext {
    pub runner: TalkRunner,
    pub baseware: Option<areka_ghost::BasewareRoots>,
    /// 台本の開く系のタグなら、段と出どころ。
    pub impact: Option<ImpactStamp>,
}

pub(crate) fn submit_for_talk(
    world: &World, destination: Destination, runner: TalkRunner, impact: Option<ImpactStamp>,
);
```

- `ReadmeCueSink` は `begin_talk` で `ImpactCaller` を控え、開く要求を作る所で `stamp(&caller, name, &params)` を載せる。`clone_box` は今と同じに `new` で作り直すので、控えは前の台本から持ち越されない。
- 説明書（`\![open,readme]`・メニュー）と説明書の窓のリンクは `impact: None` を渡す。どちらも段の対象外か低である。
- 欄を足す記録は 3 つで、どれも `event` のすぐ後ろに `impact`・`by`・`security_level` を置く。

| 記録 | 足すか |
|---|---|
| `open_external`（渡す直前） | 足す |
| `open_external_failed` の、行き先を解けない方 | 足す（要件 4.7） |
| `open_external_dropped`（開くスレッドが無い・切れた） | 足す（渡す前の失敗なので同じ扱い） |
| `open_external_failed` の `reason = "os"` | 足さない。直前の `open_external` に在る |

- 欄は `Option<&str>` で渡す。`None` の欄は tracing が記録しないので、説明書などの記録は今と 1 字も変わらない（同じ渡し方の先例は `dropped` の `ghost`）。今の欄は名前も値も順も変えない。
- 今の記録のテストは、欄を名前で引いて比べている（読み・`opener_execute_tests.rs` の `val`）。欄が増えたことで赤になるものは見つからなかった。

### areka（インストールと更新の受け口）

- `InstallCueSink`・`UpdateCueSink` は `derive(Clone)` を外し、欄 `caller: ImpactCaller` を足す。`BootCueSink` を実装し、`clone_box` は送り口と `readonly` だけを写して控えを既定に戻し、`begin_talk` は `ImpactCaller::of_talk` を控える。
- 要求を送れた後、`readonly` でなければ `script_impact::record_command(&self.caller, name, &params)` を呼ぶ。
- 読み取りだけの走り: `install,url` は今と同じに受け口で断る。`install,path` と更新は今と同じに窓口へ送り、窓口が断りの記録を残す。どちらも影響の記録は残さない（要件 4.10）。
- `UpdateCueSink` には `InstallCueSink` と同じ `with_readonly` を足す。`new(tx)` の形は変えない（`zorder_wiring_tests.rs` がこの字面を固定している）。
- 今の警告・`debug`・送る要求の中身と順は変えない。

### areka（set_property_impact）

```rust
/// 書けて、その名前が次の起動まで残るなら、影響の記録を 1 件残す（書きの列のスレッドで呼ぶ）。
pub(super) fn record_if_kept(
    outcome: &WriteOutcome, ghost: &str, layer: Layer, property_name: &str, value: &str,
);
```

- 残る名前かどうかは `rule_of(KEY_TABLE, property_name).home == Some(Home::File)` で決める。名前の読み替え（大小・選択子）は `rule_of` に任せるので、`scaling_key`・`is_log_keep`・`alias_spec` の答えと食い違わない。残る名前の一覧を別に持たないので、書ける名前が増えても付いてくる。
- 呼ぶ所は 2 つで、`WriteOutcome::Written` のときだけ記録が出る。

| 道 | 呼ぶ所 | 今の時点の結果 |
|---|---|---|
| 表示倍率 2 つ・`areka.window.raiseontalk`・`areka.log.keepdays`・ふつうの名前 | `push_write` の仕事の中（引数に `value: String` を足し、呼び手 4 か所の全部が渡す） | 前の 3 つは 1 件。ふつうの名前はメモリーにしか書けないので 0 件 |
| エイリアス 3 つ | エイリアスの仕事の中 | 1 件 |

- 断り（`Refused`）・失敗（`Failed`）・読み取りだけの控え（`Withheld`）・検査で断った値は、今の記録だけになる（要件 9.3）。
- エイリアスの成功の `mcp_set_property_alias_written` は消す（D8）。書いた行の数はこの記録にしか使っていないので、仕事の結果の型は `Result<WriteOutcome, Vec<RowRefusal>>` に縮む。答えの本文は変えない。断りの 2 つの記録も変えない。
- 書きの列は、積んだスレッドの記録の受け手を `CarriedLog` で運ぶ（読み・`write_queue.rs`）。よって列のスレッドで出した記録も、本番の履歴とテストの捕捉の両方に届く。
- 書いた後に UI への送りが失敗しても（宛先が居ない）、記録は残っている。書きの列を閉じた後も、積んであった仕事は最後まで行われる（受信の繰り返しは溜まった分を処理してから終わる）。

### check_script の段の行

```rust
// crates/areka-mcp/src/tools/check_script.rs
/// 段の行 1 つ。位置の数え方は診断と同じ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImpactLine {
    /// `"high"` か `"medium"`。
    pub impact: &'static str,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

pub fn render(
    diagnostics: &[Diagnostic], impacts: &[ImpactLine], unchecked: Option<&str>,
) -> ToolOutcome;

// crates/areka/src/mcp/check_script_impact.rs
/// 読みの列から、中か高のタグの行を台本の順に作る。
pub(super) fn impact_lines(script: &str, reads: &[Read]) -> Vec<ImpactLine>;
```

**API Contract**: 診断の行の後に、1 件 1 行の JSON を続ける。

```
OK:1 diagnostics
{"end":26,"kind":"unknown_command","message":"no part of areka handles this \\! command; playback ignores it","start":0,"text":"\\![execute,ping,localhost]"}
{"end":26,"impact":"high","start":0,"text":"\\![execute,ping,localhost]"}
```

- 見分け方: 段の行は欄 `impact` を持ち、`kind` と `message` を持たない。診断の行の欄は今の 5 つのまま変えない。
- 1 行目の数は診断の数だけを数える。段の行が 0 件なら、本文は今と 1 字も変わらない。
- `impact_lines` は、読みの列を先頭から全部見て `impact_of` を引き、`Medium` 以上だけを `CharCursor` で位置に直す。`diagnose` とは別の関数にする。`diagnose` を書き換える設計済みの spec が 3 つあり、重なりを `render` の呼び出しだけにするためである。
- パラレルの流れの中で読み捨てられる中・高のタグ（例 `\![parallel,1]\![open,file,a.txt]\![parallel,0]`）も、段の行を返す。診断は今と同じ `ignored` の 1 件で、両方が並ぶ（要件 5.1）。実行されないので、影響の記録は残らない。
- `\e`・`\-` の後ろも見る。選択肢の `script:` の中は `Choice` の引数なので見ない。
- `sakurascript`・`raise_event` の答えと strict の記録には触らない。

### log_history

`RULES` の最後に `rule("areka::impact", Kind::Status, true)` を足す（14 → 15 行）。`areka` の行は完全一致なので、この宛先には当たらない。

### 文書

**`doc/impact-tiers.md`（新設）**: 段の決まり（要件 1）・段の表・境目のタグの理由・道具の表・段ごとの扱い・影響の記録の読み方を持つ。`doc/README.md` の直下の表に 1 行足す（`doc_tree_guard_test.rs` が求める）。

- タグの表は `<!-- impact-tags:begin/end -->` で挟み、1 タグ 1 行にする。欄は「段・綴り・族」で、テストは前の 2 つを読む。綴りは `TagForm` から 1 通りに決まる形で書く。

| `TagForm` | 綴り |
|---|---|
| `first` なし | `\![name,…]` |
| `first` あり・`Any` | `\![name,first,…]` |
| `Is(s)` | `\![name,first,s,…]` |
| `Written`／`Omitted` | `\![name,first,出力先]`／`\![name,first]` |
| `Tag(w)` | `\w` |
| `Variable`／`Text` | `%…`／`地の文` |

- 道具の表は `<!-- impact-tools:begin/end -->` で挟み、欄は「段・道具・場合・理由」にする。`set_property` は「残る名前」（中）と「残らない名前」（低）の 2 行、`sakurascript`・`raise_event` の段は「台本による」と書く。

**直す文書**:

| 文書 | 直すこと |
|---|---|
| `doc/ssp-mcp/areka-tools.md` ⑵ | 「影響の大きさの欄は無い」を消し、段の行の形・見分け方・例・返さない範囲（要件 5.8）と、パラレルの流れで読み捨てるタグにも段の行を返すことを足す。結果の表の「診断 0 件」は「診断も段の行も 0 件」にする |
| 同 ⑶・⑺ | 4 行目の「出る台本の例」に `\![areka.prop.set,a,1]` を足す。検出点の表の `CommandUnhandled` の「層と分岐」に「読みの印 `ReservedCommand`」を足す。行数は変えない |
| 同 `set_property` の節 | 残る値を書けたら `status` に 1 件残ること |
| `doc/ssp-mcp/log-convention.md` | 規則の表に `status`・`areka::impact`・完全一致。「14 行」を 15 行に、1 章の `status` の説明に影響の記録を足す |
| `doc/COMPAT_ARCHITECTURE.md` §8 | 3 行: 影響の段は areka の裁量で、タグを止めないこと・MCP の道具にも同じ段を当てること・`\` か `areka.` で始まる `\!` は受けないこと |
| `check_script` の `DEFINITION` | 英文 1 文: 診断の後に、演技を超えるタグ 1 つにつき `impact`（`high` か `medium`）の 1 行を返す。`SUMMARY_JA` にも同じことを足す。`INSTRUCTIONS` は変えない |

`model.rs` の運び名の説明は「台本が `\![…]` に書いた同じ名前は、読む段が落とす」に直す（要件 7.6）。

## Error Handling

- 記録は失敗の道を持たない。`begin_talk` を受けないまま合図が来たときも記録し、`by` を `unknown` にする。本番では起きない（配送係が必ず先に呼ぶ）。
- 段を引けないタグは `None` で、記録も行も出ない。受け手のあるタグの付け忘れは、テスト（2.4）が実行の前に見つける。
- 運び名を書いた台本は止めない。警告 1 件を残して先へ進む。
- **Monitoring**: 影響の記録は `get_log` の `log_type=status`。標準出力とログのファイルにも同じ行が出る（`RUST_LOG` が `info` を通すとき）。

## Testing Strategy

どのテストも、アプリの起動・ネットワーク・利用者のファイルの変更を起こさない（8.5）。開く系は偽の OS（`FakeOs`）、インストールと更新は受信端だけを使い、窓口の取り出しは回さない（下の通しの 1 本だけは窓口まで届くが、対象の名前が引けずに終わる）。

### 段の表（`impact_table_tests.rs`・8.1）

1. 全行について、行から見本の台本を作り、`parse_noted` → `impact_of` の答えがその行の段になる。正典の引数の形（`\_w[5]`・`\j[http://a/]`・`\m[umsg,1,2]`・`\_u[0]`・`%property[a]` など）と、`createnar`・`createupdatedata`・`dropdefault` の両方の形も並べる（2.1・1.5）。
2. どの 2 行も同じ綴りに当たらない。同じ行の重なりも赤にする（2.6）。
3. `ledger_keys` から `is_reserved_command_name` に当たる名前を除いた全部が表に在る。名前と第 1 引数が合う行が 1 つ以上在るかで見て、第 2 引数の条件は見ない（`dropdefault` のように第 2 引数が要る行しか無い名前で、誤って赤にしないため）。足りない名前と第 1 引数を示す（2.4）。
4. 文書の表と、段と綴りの組が両方向で一致する。文書の側の重なりも赤にする（2.5）。
5. `KEY_TABLE` に「`home` が `File` で `Writable`」の行が無い。在れば名前を示す（2.8）。
6. `impact_of_command("\\j", &["http://a/"])` は高（受け口が渡す形）。表に無い綴り（`\![nosuch]`・`\![open]`・`\y`・大文字の `\![Open,file]`）と、閉じていない `\![open,file` は `None`（2.3・2.7）。
7. 受け手の表の行で段が中か高のもの（合う行が複数あれば、いちばん高い段で見る）の担当は、`ReadmeSink`・`InstallSink`・`UpdateSink` のどれかである。後の spec が中・高のタグを実装して記録を付け忘れたら、ここで赤になる（4.1）。

8. ukadoc の一覧の全項目が表に在る（`impact_table_catalog_tests.rs`・2.1）。
   - `doc/ukadoc-coverage/catalog.toml` を `include_str!` で読み、`page = "list_sakura_script"` を持つ行の `title` だけを使う。1 項目 1 行の並びなので、行ごとに切り出して `\\` と `\"` を戻せば足りる。TOML の読み手は足さない。
   - `title` の `(,` を `,` に替えてから `parse_noted` の先頭の命令を `impact_of` に渡す。`None` なら `title` を示して赤にする（2026-12-23 に 342 項目を読ませ、この置き換えが要るのは `\![biff(,…)]` と `\![updatebymyself(,…)]` の 2 つだけと確かめた。2026-12-26 に、本物の `parse_noted` と付録を写した試作で引き、下の見出し 1 つを除く 341 項目が段 1 つに当たった）。
   - タグでない見出し（今は「環境変数の記述例」の 1 つ）は、名前を挙げて除く。
   - 読んだ項目が 300 に満たなければ赤にする（読み方が壊れて 0 件で通るのを防ぐ）。項目の数そのものは固定しない。
   - id（表の鍵）は使わない。`ukadoc-catalog-refresh` が一覧を新しくして id の書き方を変えても、読み方を直さずに動く。
   - このテストが見つけるのは抜けだけで、段の付け間違いは見つけない。

### 出どころと記録（`script_impact_tests.rs`）

- 「出どころの呼び名」の表の全部の組。`MCP_SEND`＋`Tool` と `HOST_POST`＋`Runner` が違う名前になること、`External` へ下げたレベルが載ること（4.2）。
- 中のタグで 1 件・低と段なしで 0 件。欄の順（`impact`・`by`・`security_level`・`ghost` が `tag` より前）。

### 実行と記録（8.2・8.3・4.6・4.7・4.10）

- 見本の表 `samples()` のうち段が中か高の行を、`GHOST`＋`Runner` と `MCP_SEND`＋`Tool("sakurascript")` の 2 つで回す。開く系 6 つは `opener_impact_tests.rs`（受け口 → `drain_readme_requests` → `serve`）、残りの 4 つは `runtime_tests/script_impact_tests.rs`。どれも要求が届き、段の付いた記録がちょうど 1 件になる。`execute,install` は `url` の形も足す。
- 見本のうち段が低の行を 3 つの受け口へ配り、影響の記録が 0 件になる。
- 引数の誤り・読み取りだけ（`install` の 2 つの形と更新）・受信端の落ちた送出で、影響の記録が 0 件になり、今の記録がそのまま残る。
- 開く系で、行き先を解けない失敗と開くスレッドの無い失敗に段と出どころが載り、OS の断りでは `open_external` の 1 件だけに載る。説明書（`impact: None`）の記録は今の欄だけである。
- 影響の記録を本物の `log_history::draft` に通すと `status` になる（4.4）。
- 1 本だけ通しで確かめる: `SwitchRig` のゴーストへ MCP の `sakurascript` で `\![updateother,--shell=在りもしない名前]` を送り、`by="mcp:sakurascript"` の記録が 1 件残る。名前が引けないので通信へ進まない（1.1 で確かめた）。

### 運び名（`decode_reserved_tests.rs`・`script_impact_tests.rs`・8.4）

- `decode_reserved_tests.rs` は `ledger_keys` を引けないクレートに在るので、決まった綴りで確かめる。次の全部の回しは `runtime_tests/script_impact_tests.rs` に置く。
- `ledger_keys` のうち書けない名前の全部（数は書かない）について、`\![名前,a,1]` が `Raw` と `ReservedCommand` になり、`check_script` で `unknown_command` 1 件、strict で 1 件、再生の警告 1 件（strict では strict の記録との 2 件。知らないタグと同じ）になる。前後の字は残る。
- 正典の綴り `\f[bold,1]`・`\C`・`\p[2]`・`\v`・`\j[http://a/]`・`\![*]`・`\![text,reveal,fade,150]` の命令は今と同じ。
- パラレルの流れの中に書いた運び名（`\![parallel,1]\![\v]\![parallel,0]`）も、`check_script` と strict で `unknown_command` 1 件になる（`Raw` は流れでも読み捨てず、印を知らせる）。
- 起動の回数の今のテストは変えない（6.6）。

### check_script

- `check_script_impact_tests.rs`: 位置（日本語の後ろ）・台本の順・`\e` の後ろ・未実装のタグ・パラレルの流れの中の `\![open,file,…]`（`ignored` と段の行の両方）・引数の無い `\![open,file]`・選択肢の `script:` は 0 件。
- `areka-mcp` の `check_script_tests.rs`: 段の行の欄は 4 つで `kind` を持たない。1 行目の数は変わらない。段の行 0 件の本文は今と同じ。

### MCP の道具（9.7・9.8）

- `tools_impact_doc_tests.rs`: `all_specs()` の名前の集まりと文書の道具の表の名前の集まりが一致する。違う名前を示す。段の欄は「高・中・低・台本による」のどれかである。
- `set_property_impact_tests.rs`: 残る 7 つの名前で 1 件、メモリーの名前で 0 件。断り・検査の断り・`Withheld`・`Failed` で 0 件。
- 同: 書きの列を塞いだまま、待つ側を落とす・ゴーストを替える・`mcp::close` する、の 3 通りで、書けた 1 件が記録される。

### 期待を変えるテスト

| テスト | 変えること |
|---|---|
| `log_history_tests.rs` の `rules_table_is_these_fourteen_rows_in_order` | 15 行目と名前 |
| `crates/areka/src/session_tests/log_history_convention_body_tests.rs` の `locate` | 定数 `IMPACT_TARGET` で名乗る宛先も、在るとみなす |
| `set_property_alias_tests.rs` の `a_valid_table_is_written_…` | `mcp_set_property_alias_written` の `kind`・`rows` を、影響の記録の `property_name`・`value` へ |
| `areka-mcp` の `check_script_tests.rs`・`tools_own_socket_tests.rs`、`crates/areka/src/mcp/` の `check_script_tests.rs`・`named_scope_gpu_tests.rs` | `render` の引数（期待は変わらない） |
| `areka-sakura/src/strict_tests.rs` の印と検出点の表・`check_script_judge_tests.rs` の `row04_…` | `ReservedCommand` の行を足す（足さなくても赤にならないので忘れやすい） |
| `readme_tests.rs`・`opener_submit_tests.rs`・`opener_test_support.rs` | `impact: None` を足す |

## Performance & Scalability

- 増える仕事は、台本 1 本につき 3 つの受け口で名前の複製が 1 つずつ（`begin_talk`）と、受け口に当たったタグ 1 つにつき表の 1 回の走査（258 行の比較）だけである。低のタグの多くはほかの受け口が拾うので、走査も起きない。`check_script` は別のスレッドで走る。
- 控えは台本の終わりに受け口と一緒に落ちる。後に残るメモリーは増えない（`alloc_talk_*` の足場に 2 つの受け口を足して見張る）。

## 設計済みの spec との着地の順

実装は同じウェーブに置かない（要件の Adjacent expectations）。

| spec | 先に在るとき | 後から着地するとき（着地する側がすること） |
|---|---|---|
| `check-script-arg-checks` | `classify` などが `areka-runtime` の `*_args.rs` に移っている。本 spec が呼ぶ所は変わらない。同 spec の「内部用 6 つ」の一覧は、`is_reserved_command_name` に当たる鍵と一致することを確かめる | `decode` で落ちた運び名は `command_points` を通らないので、二重の診断は出ない。`render` の新しい引数を保つ。引数の無い `\![open,file]` に診断が付くので、`check_script_impact_tests.rs` の `open_file_without_an_argument_is_listed` の期待に診断の 1 行を足す |
| `range-choice-tag` | 増えた命令を `impact_of` の `match` に足す（鍵 `__q`） | 同じ腕を足す（コンパイルが止める） |
| `font-size-keywords` | 影響なし。`areka-tools.md` は別の行 | 同左 |
| `sakura-time-critical` | `\t` は運び名 `\t` の `GenericCommand` で届き、鍵 `t` に当たる。何も足さない | `model.rs` の新しい説明を「読む段が落とす」に揃える |
| `balloon-inline-image` | `Instruction::InlineImage` を鍵 `_b` に写す | 同じ腕を足す。台帳の行 `\_b` は書けない名前なので 2.4 の対象外 |
| `zorder-property` | `set_property.rs` の層の検査の後に `push_write` を呼ぶ形を保つ。足す鍵は速い住み場所なので 0 件のまま | `push_write` の新しい引数 `value` を渡す |
| `master-folder-resolve` | `opener.rs` の別の関数（`runner_of`） | 同左 |
| `ukadoc-catalog-refresh` | 新しい一覧に増えたタグで、一覧のテストが赤になりうる。実装の中で段を決めて、段の表と `doc/impact-tiers.md` に行を足す | 一覧を差し替えた側が、赤になったタグの段を要件 1 の決まりで決め、2 つの表に行を足す。タグでない見出しが増えたら、除く名前に足す |
| `timer-raise-directives`・`tasktray-balloon` | 受け手の行は段の表に低で在る。何も足さない | 同左 |
| `mcp-shiori-query` | 道具 `query_shiori` を `doc/impact-tiers.md` の道具の表に足す。ゴーストが返した台本を再生するので「台本による」にする。出どころの呼び名は `mcp:query_shiori` になる | 着地する側が同じ行を足す（9.7 のテストが赤で知らせる） |
| `shell-tooltip` | `set_property` の結果に断り `Rejected` が増えている。`record_if_kept` は書けたときだけ残すので変わらない | 同左 |
| `tasktray-ghost-icon` | 受け手の行 `set,tasktrayicon` は段の表に低で在る | 同左。受け口の数のテストは本 spec が変えないので重ならない |
| `file-watch-directives` | 高の `\![execute,filewatch]` を拾う受け口 `FileWatchCueSink` が、`begin_talk` で控えを作り、線へ送れた後に `record_command` を呼ぶようにする。「段の表」の 7 番のテストの担当の一覧に `FileWatchSink` を足す | 着地する側が同じことをする（7 番のテストが赤で知らせる）。段の表の 2 行（`execute,filewatch` は高・`cancel,filewatch` は低）は在る |
| `talk-flow-tags` | `impact_of` の `match` に `SyncSpeech`（鍵 `_s`）と `WaitFromBase`（鍵 `__w`）の腕を足す | 同じ腕を足す（コンパイルが止める） |
| `text-combine-upright` | 段の表と `doc/impact-tiers.md` に `\![text,combine-upright,…]` を低で足し、行の数の期待を直す | 着地する側が同じ行を足す（2.4 のテストが赤で知らせる） |
| `seriko-script-triggers` | `\i` を知らないタグの例に使わない。鍵 `i` に当たるようにする | `\i` を知らないタグの例に使うテストが在れば、別のタグに替える |
| `balloon-image-layer` | 増えた命令 `PlacedImage` を鍵 `_b` に写す | 同じ腕を足す（コンパイルが止める） |
| `click-wait-tag` | `impact_of` の `match` に `ClickWait`（鍵 `x`）と読みの印 `ClickWaitArgument` の扱いを足す。`\![play,next,…]` の段を要件 1 の決まりで決め、段の表と `doc/impact-tiers.md` に行を足し、行の数の期待を直す | 着地する側が同じことをする（命令はコンパイルが止め、受け手の行は 2.4 のテストが赤で知らせる） |

## 最初のタスクで測ること（Windows）

仮の答えで設計を進めた。外れたら右の所を直す。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| W1 | 2 つの受け口から `Clone` を外して、`seat_cues.rs`・`play_into`・一致の檻のテストが組み立てられるか | 組み立てられる（どれも `impl CueSink` か `Box` で受けている） | 受け口を複製しているテストを `clone_box` に替える |
| W2 | `None` の欄が標準出力とファイルの行に出ないか | 出ない | 開く系の記録を、控えの在る形と無い形の 2 つの呼び出しに分ける |
| W3 | 通しのテストで、台本のスレッドの記録を捕まえられるか | 捕まえられる（足場が記録の受け手を運ぶ） | 配送係の `begin_talk` までの今のテストと、受け口のテストの 2 つに分けて確かめる |
| W4 | トークの確保のテスト（`alloc_talk_*`。足場に 2 つの受け口を足して回す）が通るか | 通る（残る量は 0 のまま） | 控えを `Arc` で持ち、複製の量を減らす |
| W5 | `rustfmt` の後の `impact_table.rs` の行数 | 1,000 行より少ない | 段ごとに行のファイルを分ける |

## 話し合いで決めたこと（2026-12-23）

| # | 問い | 答え | 理由 |
|---|---|---|---|
| O1 | 運び名の `\!` だけの台本で、前の台詞が残ってよいか | よい（今は消える） | 要件 6.2 は「その命令だけを飛ばす」。知らないタグだけの台本と同じ動きになる |
| O2 | エイリアスの成功の今の記録を消してよいか | よい | `get_log` に残らない行で、読むのはテスト 1 本だけ。中身は影響の記録から分かる |
| O3 | 開くスレッドが無くて捨てた記録（`open_external_dropped`）にも段と出どころを足すか | 足す | 要件 4.7 の「渡す前の失敗」と同じで、誰の台本かを知りたい理由も同じ |
| O4 | 段の表が ukadoc の全項目を持つことを、一覧からも機械で確かめるか | 確かめる | 新しい依存は要らず、手で写すときの写し漏れも見つかる |

## 危険

段の表は 258 行を手で写すので、写し間違いが起きうる。写し漏れは一覧のテストが見つけるが、段の写し間違いは見つけられないので、レビューで付録と 1 行ずつ比べる。
