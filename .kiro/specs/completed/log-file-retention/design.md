# 設計書: log-file-retention

## Overview
areka をふつうに起動するだけで、記憶の置き場の `logs` フォルダに 1 日 1 ファイルのログが残るようにし、残す日数より古いログのファイルを消す。不具合に遭った利用者と、その知らせを受けて調べる開発者が使う。

今のログの層に、ファイルへ書く層を 1 つ足す。記録は 1 件ずつ、その場で直接書く。残す日数は areka 全体の値として覚え、MCP と設定の窓から変えられる。

### Goals
- areka が落ちても、落ちる前に出し終えた記録がファイルに残る。
- 読み取りだけの起動・`--help`・`--offline-dump` では、ファイルもフォルダも作らない。
- 消してよいか分からないときは、ログのファイルを消さない。
- 標準出力の行・`get_log` の答え・panic の知らせのファイルを変えない。

### Non-Goals
- ログの圧縮、画面での閲覧、外への送信、1 日のファイルの大きさの上限。
- 中継と 32 ビットの SHIORI の補助プロセスが自分で出すログ。
- 記憶の置き場の決め方と、記憶の写しの作り直し。

## Boundary Commitments

### This Spec Owns
- ログのファイルの層: 行の形、書き先、溜めている間の扱い、書けないときの扱い。
- 古いログのファイルを選んで消す処理。
- 残す日数の鍵 `areka.log.keepdays` と、その検査・読み・書き。
- `set_property` の `areka.log.keepdays` の道と答えの文。
- 設定の窓の「記録を残す日数」の項目。
- 「層を読めなかった」を呼び手へ返す、sylphya の読み口 1 つ。

### Out of Boundary
- 標準出力の層・履歴の層・写しの層・`Marked` の動き。
- sylphya の今ある読み口（`load_scope`・`load_scope_raw`・`read_layer`）の答え。
- 記憶の置き場を決める処理（`boot_config.rs`・`areka-user-data`）と `boot_resolve.rs`。
- 設定の窓の部品と寸法、記憶を書けないときに areka を終える決まり。

### Allowed Dependencies
- `areka-session` → `areka-sylphya`・`tracing`・`tracing-subscriber`・標準ライブラリ（どれも今ある依存）。
- `areka` → `areka-session`・`areka-reactor`・`areka-sylphya`・`areka-mcp`（今ある依存）。
- `areka-session` から `areka` と `areka-reactor` へは依存しない。
- 新しい外部クレートと、新しい Windows の関数の束縛は足さない。

### Revalidation Triggers
- `layers_on` の層の並び、`Marked`、`inside_layers()` が変わる。
- `main.rs` の `log_history::init()` から `readonly::engage` までの順番が変わる。
- `default_app_profile_dir()` が記憶の写しをする時点が変わる。
- sylphya の `Opened` に種類が増える（読めたかどうかの振り分けを見直す）。
- `MAX_INTEGER_ENTRY` が変わる。

## Architecture

### Existing Architecture Analysis
- ログの出口は `crates/areka-session/src/log_history.rs` の `layers_on` にまとまっている。本番の `init` と試験用の `init_with_layer` は、どちらもここを通る。
- `Marked` は、層を呼んでいる間だけスレッドに印を立てる。panic の受け手は `inside_layers()` を見て、印があれば知らせのファイルだけを書き、ログを出さない（`crates/areka/src/panic_report.rs`）。
- `fmt::Layer` は 1 件の記録を 1 本の文字列に組み、`write_all` を 1 回呼ぶ。書き先が返した誤りは捨てる。
- span の欄は、整える型ごとに 1 回だけ作られて使い回される。標準出力の層と同じ型を使うと、色の制御文字がファイルにも入る。
- `main` は `log_history::init()` の後に起動オプションを読み、`--help` と `--offline-dump` で早く戻り、その後の 138 行で読み取りだけかを決める。
- 記憶の置き場は `default_app_profile_dir()` が決める。最初の呼び出しで、必要なら記憶を写し、ログも出す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Main[main]
    Layers[layers_on]
    Layer[file layer]
    Dest[DEST state]
    Upkeep[upkeep]
    Retention[retention]
    Sylphya[areka sylphya]
    Settings[settings log_keep]
    Mcp[set_property_log_keep]
    Disk[logs folder]

    Main -->|init| Layers
    Main -->|start or discard| Dest
    Layers --> Layer
    Layer -->|one record one write| Dest
    Dest --> Disk
    Dest -->|day change or first failure| Upkeep
    Main -->|start calls inline| Upkeep
    Upkeep --> Retention
    Retention -->|read days| Sylphya
    Retention -->|delete old files| Disk
    Settings -->|write days| Sylphya
    Mcp --> Settings
```

- 選んだ形: `research.md` 5 章の案 C。記録は出したスレッドがその場で書く。消す処理と知らせは層の外で動かす。
- 依存の向き: `areka-sylphya` → `areka-session`（`log_file`）→ `areka`（`settings` → `mcp`）。右の物が左の物を使う。
- 層の中でしてよいことは、時刻を取る・錠を取る・ファイルを開く・書く・スレッドを起こす、の 5 つだけ。`tracing` のマクロと記憶のファイルの読みは使わない。

### Technology Stack

| 部分 | 使う物 | 役割 |
|---|---|---|
| ログの層 | `tracing-subscriber` 0.3（今ある依存） | `fmt::layer()` をもう 1 つ重ねる |
| ファイル | 標準ライブラリの `OpenOptions`（`append`・`share_mode`） | 1 件 1 回の書き足し |
| 時刻 | 今ある `GetLocalTime` の束縛 | 現地の日付と時刻（ミリ秒まで） |
| 記憶 | `areka-sylphya`（今ある依存） | 残す日数 |

## File Structure Plan

### 新しいファイル
```
crates/areka-session/src/
├── log_file.rs                    # ファイルの層の部品、書き先の状態、start と discard、upkeep
├── log_file_tests.rs              # 書き先の状態・書き直し・知らせ・2 つの書き手
├── log_file_child_tests.rs        # 子のプロセスで init から start までを通す
└── log_file/
    ├── retention.rs               # 日付・ファイルの名前・残す日数の検査と読み・古いファイルを消す
    └── retention_tests.rs
crates/areka/src/
├── settings/log_keep.rs           # 残す日数の今の値、書き、窓の外からの知らせ
├── settings/log_keep_tests.rs
├── mcp/set_property_log_keep.rs   # areka.log.keepdays の検査と断りの文
└── mcp/set_property_log_keep_tests.rs
```

### 変えるファイル
| ファイル | 変えること |
|---|---|
| `crates/areka-session/src/lib.rs` | `pub mod log_file;` を 1 行 |
| `crates/areka-session/src/log_history.rs` | `init` の、層を据える前に溜め始める 1 行、`layers_on` に層を 1 つ、`local_time` と `InsideMark` を `pub(crate)` にする |
| `crates/areka-session/src/alert.rs` | `remembered_text` に「記録を残す日数」 |
| `crates/areka-session/src/alert_memory_write_tests.rs` | 上の 1 件 |
| `crates/areka/src/main.rs` | 138 行の直後に `log_file::start()`、`--offline-dump` の枝に `log_file::discard()`、取り込みの名前 1 つ |
| `crates/areka-sylphya/src/keytable.rs`・`keytable_tests.rs` | `file_default("areka.log.keepdays", "7")`、行の数 22 → 23 |
| `crates/areka-sylphya/src/persist/mod.rs`・`persist/persist_tests.rs` | `PersistKey::LogKeepDays`、`try_load_scope` |
| `crates/areka-sylphya/src/store/read.rs`・`store/layered_read_tests.rs` | 全部を読めたかどうかを返す |
| `crates/areka-sylphya/src/kvs_tests.rs`・`store/table_rows_tests.rs` | 既定の 7 が答えに出ること、行の数 22 → 23 |
| `crates/areka/tests/smoke_boot_loop_exit.rs` | ゴーストが無い起動で、起動のはじめの行と失敗の行がログのファイルに残ることを見る |
| `crates/areka-sylphya/src/lib.rs` | `try_load_scope` を公開する |
| `crates/areka/src/settings/model.rs`・`apply.rs`・`mod.rs` と、それぞれのテスト | 項目 1 つ、`Write::KeepDays`、`SettingsView` の欄 1 つ |
| `crates/areka/src/settings/limits_memory.rs` | `load_at_boot` から `log_keep::load_at_boot` を呼ぶ |
| `crates/areka/src/mcp/set_property.rs`・`mcp/mod.rs` | 専用の道を 1 つ、`mod` を 1 行 |
| `doc/ssp-mcp/areka-tools.md`・`doc/settings-map.md`・`.kiro/steering/logging.md` | 要件 9.7〜9.9 |
| `dist/README.txt`、またはマニュアルの章（`book/`）と `dist/README.txt` に残る関わる行 | 要件 9.1〜9.6（着地するときの `main` にある正本に書く） |

`apply_tests.rs` は 934 行あるので、残す日数のテストは `log_keep_tests.rs` に置く。

`main.rs` の `settings::load_at_boot` の行（223 行）は変えない。その直前に `window-snap-other-windows` が 4 行を足すので、呼び先の `limits_memory::load_at_boot` の中で残す日数も読む。

## System Flows

### 書き先の状態

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> Pending: init
    Pending --> Off: discard
    Pending --> Off: start in readonly
    Pending --> Writing: start
    Writing --> Writing: append
```

| 状態 | 記録が来たとき |
|---|---|
| `Off` | 捨てる |
| `Pending` | 出た順にメモリへ溜める |
| `Writing` | 今日のファイルへ 1 件を 1 回で書く |

### 起動

```mermaid
sequenceDiagram
    participant M as main
    participant H as log_history
    participant F as log_file
    participant D as logs folder
    M->>H: init
    H->>F: Off to Pending
    M->>M: read options
    alt help
        M->>M: return
    else offline dump
        M->>F: discard
    else normal or readonly
        M->>M: readonly engage
        M->>F: start
        alt readonly
            F->>F: discard
        else writable
            F->>F: decide profile dir and migrate memory
            F->>D: write pending records in order
            F->>D: delete expired files
        end
    end
    M->>M: resolve boot
```

- `start` は `default_app_profile_dir()` を錠の外で先に呼ぶ。この呼び出しが出すログも溜まり、順番どおりにファイルへ入る。
- `init` は、層を据える前に `Pending` にする。後にすると、間に出た記録を `Off` が捨てる。
- 溜めた記録の書き込みと `Writing` への切り替えは、同じ錠の中で済ませる。ほかのスレッドの記録が間に入ったり、抜けたりしない。
- 起動の解決（`resolve_boot`）より前に書き始めるので、起動の失敗の行も残る（2.2）。

### 日付が変わったとき

```mermaid
sequenceDiagram
    participant A as any thread
    participant L as file layer
    participant T as upkeep thread
    participant D as logs folder
    A->>L: first record of the new day
    L->>L: today differs from day
    L->>D: open the new file and write
    L->>T: spawn after unlock
    T->>T: read keep days
    alt could not read
        T->>T: warn and delete nothing
    else read
        T->>D: delete expired files
        T->>T: log the count
    end
```

- 日付を取るのと、書き先の日付を新しくするのと、「消す用がある」と記すのは、錠の中で一緒に行う。同じ日付の変わり目で 2 回起こすことはない。
- `upkeep` のスレッドが出すログも同じ層を通り、新しい日のファイルへ入る。日付はもう同じなので、次のスレッドは起きない。
- 時計が短い間に行き来してスレッドが 2 つ動いても、害は無い。消す相手がもう無いことを失敗としないため（8.3）。

### 書けないとき
1. フォルダを作れない・開けない・書けないのどれかが起きたら、ファイルを閉じ、10 秒後まで開き直しを試みない。その間の記録はファイルには残らない（標準出力と `get_log` には出る）。
2. 書けていた状態から変わったときだけ、知らせの用を記す。
3. 10 秒が過ぎた後に来た最初の記録で開き直す。書けたら「書けない状態」を解き、その記録から残す。
4. 知らせの `warn!` は錠の外で、`upkeep` から 1 回だけ出す。書けない間もファイルの層は通るが、知らせ直さない。

## 設計で決めたこと
`research.md` 7 章の 12 件の答え。

| # | 決めたこと | 理由 |
|---|---|---|
| 1 | 記録を 1 件ずつ、出したスレッドが直接書く。1 件につき書き込み 1 回 | 要件討議の決定。強制終了でも残る |
| 2 | 起動のときの消す処理は `start` の中でそのまま動かす。日付が変わったときの消す処理と、書けない知らせは、短く動くスレッドで動かす | 起動の途中は待たせる画面がまだ無く、スレッドを使うと起動の記憶の読みと重なる。動いている間は、記憶の読みが錠で最長 1 秒ほど待つので、描画のスレッドでは動かせない。月に 30 回ほどの用なので、常に居るスレッドは置かない |
| 3 | `main.rs` の `readonly::engage` の直後で書き始める | 読み取りだけかが決まる最初の場所で、起動の失敗が出る所より前にある。記憶の写しもこの時点に早まるが、今も次の `resolve_boot` の最初で起きるので、間に挟まる処理はどれも記憶を使わない |
| 4 | 溜める量に上限を置かない。溜めるのは本番の `init` だけ。`start`（読み取りだけのとき）と `--offline-dump` の枝で捨てる。`--help` は書かずに終わる | 溜まるのは起動オプションの読み取りと置き場の決定の記録だけで、量は引数の数で決まる。上限を置くと 2.1 の「欠かさず」を破る。`init_with_layer` は `Off` のままなので、試験で溜まらず、書きもしない |
| 5 | 記憶の写しに失敗した起動でも、ログを書く | 写しの失敗を調べる材料になる。写しに失敗しても起動が進めば、今でも記憶が書かれてフォルダができ、次の起動は写し直さない。残る違いは、記憶を書く前に起動も失敗したとき、`logs` だけが残り、次の起動が写し直さないこと。`areka.exe` の隣の記憶は消えないが、使われない。要件 2.5 はこれを認めている |
| 6 | sylphya に、層を読めなければ `None` を返す読み口 `try_load_scope` を足す | 記憶のファイルの有無から推し量る案は、ファイルの名前を sylphya の外で綴ることになり、それを禁じる試験（`sylphya_spelling_tests.rs`）に反する。古い `sylphya.toml` の値が見えていると、読めなかったのに読めたと誤ることもある。誤るとログが戻らない |
| 7 | 消す機会ごとに記憶のファイルから読む | メモリの値だけだと、もう一方の areka が日数を増やしたことに気付かず、古い日数で消す |
| 8 | `set_property` は、設定の窓と同じ「App の範囲の書き手の席」に書く | 書く関数を 1 つで済ませられる。書き手の席が無いのは検査用の入口の席だけが残ったときで、そのときは「書けなかった」と答える。設定の窓も同じ場面で書かない |
| 9 | 行の頭は `2026-12-22 14:03:05.123 [12345]`。ミリ秒まで書き、時差は書かない | 時刻とプロセスの番号を時刻の型の中で一緒に書けば、行の形を作り直さずに済む。時差を書くには Windows の関数の束縛が増え、要件も求めていない |
| 10 | 開き直しは 10 秒の間を空け、記録が来たときに試みる | 記録ごとに開き直すと、届かないフォルダで毎回待つ。時計で起こす仕組みは要らない |
| 11 | 測るときだけ手元で計測の行を足し、測り終えたら消す（「7.8 の確かめ方」） | 出荷する物に、1 回しか使わない計測を残さない |
| 12 | 記憶と一緒に写った古いログは、そのままにする | 写しの直後に起動の消す処理が動き、期限の切れた物を消す |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 起動で書き始める | log_file | `start` | 起動 |
| 1.2 | フォルダを作る | log_file | `DayFile::append` | 書けないとき |
| 1.3 | 標準出力と同じ記録 | log_file、log_history | 同じ `EnvFilter` の式 | — |
| 1.4 | 前からある行を残す | log_file | 書き足しで開く | — |
| 1.5 | 日付・時刻・レベル・出どころ・中身 | log_file | `write_stamp` | — |
| 1.6 | UTF-8・色なし | log_file | `with_ansi(false)`、`FileFields` | — |
| 1.7 | 標準出力と `get_log` を変えない | log_history | 層を足すだけ | — |
| 1.8 | 今日のファイルを消させない | log_file | `share_mode` | — |
| 2.1 | 溜めた記録を順に書く | log_file | `begin_pending`、`start` | 起動 |
| 2.2 | 起動の失敗を残す | log_file、main | `start` の場所 | 起動 |
| 2.3 | 読み取りだけの起動 | log_file | `start` | 起動 |
| 2.4 | `--help`・`--offline-dump` | log_file、main | `discard` | 起動 |
| 2.5 | 写しを飛ばさない | log_file | `start` の順番 | 起動 |
| 3.1 | 書く時の今日のファイル | log_file | `DayFile::append` | 日付が変わったとき |
| 3.2 | 1 日 1 ファイル・上限なし | log_file | `DayFile::append` | — |
| 4.1 | 起動で消す | log_file、retention | `start`、`prune` | 起動 |
| 4.2 | 日付が変わって消す | log_file、retention | `Due`、`prune` | 日付が変わったとき |
| 4.3 | 今日を 1 日目と数える | retention | `is_expired` | — |
| 4.4 | 名前の日付だけで決める | retention | `day_of_file_name` | — |
| 4.5 | 名前の合わない物を残す | retention | `day_of_file_name`、`prune` | — |
| 4.6 | 先の日付を残す | retention | `is_expired` | — |
| 4.7 | 消した数を 1 行 | retention | `prune` | 日付が変わったとき |
| 5.1 | 既定は 7 | retention、sylphya | `DEFAULT_KEEP_DAYS`、鍵の表 | — |
| 5.2 | `set_property` で覚える | set_property_log_keep、log_keep | `check`、`write` | — |
| 5.3 | 値の断り | set_property_log_keep、retention | `parse_keep_days` | — |
| 5.4 | 層の断り | set_property_log_keep | `check` | — |
| 5.5 | `get_property` | sylphya | 鍵の表の既定 | — |
| 5.6 | 次の消す機会から | log_keep、retention | `read_keep_days` | 日付が変わったとき |
| 5.7 | 壊れた値は 7 | retention | `read_keep_days` | — |
| 5.8 | 読めなければ消さない | sylphya、retention | `try_load_scope` | 日付が変わったとき |
| 5.9 | 読み取りだけの断り | set_property_log_keep | 今ある `Withheld` の答え | — |
| 6.1 | 見出しと項目 | settings model | `build_description` | — |
| 6.2 | 1 行に収まる | settings model | `SettingControl::Integer`（今の部品は題名を欄の上に出す。題名を左に置く形は `reactor-compact-settings` が全部の項目でそろえる） | — |
| 6.3 | 見出しの下の注 | settings model | `SettingsSection::notes` | — |
| 6.4 | 今ある部品 | settings model | `SettingControl::Integer` | — |
| 6.5 | 窓で確定 | settings apply、log_keep | `Write::KeepDays`、`write_job` | — |
| 6.6 | 範囲の外は戻す | settings apply | `check_limit` | — |
| 6.7 | 外の変更にそろえる | log_keep、set_property_log_keep | `written_outside` | — |
| 6.8 | 読み取りだけの表示 | settings model | `enabled` | — |
| 7.1 | 止まらず、画面も台詞も出さない | log_file | `FileOut` | 書けないとき |
| 7.2 | 知らせは 1 回 | log_file | `Due::notice` | 書けないとき |
| 7.3 | 間を空けて書き直す | log_file | `RETRY_AFTER` | 書けないとき |
| 7.4 | 消せない物があっても続ける | retention | `prune` | — |
| 7.5 | 終わりまで残す | log_file | 直接書く | — |
| 7.6 | 落ちる前まで残す | log_file | 直接書く | — |
| 7.7 | 書いている最中の panic | log_file、log_history | `layers_on` の中、`lock_dest`、毒の錠 | — |
| 7.8 | 99% が 1 ミリ秒以内 | log_file | — | 7.8 の確かめ方 |
| 8.1 | 2 つの areka の行が混ざらない | log_file | 1 件 1 回の書き足し | — |
| 8.2 | プロセスの番号 | log_file | `write_stamp` | — |
| 8.3 | 先に消えていてもよい | retention | `prune` | — |
| 9.1 | 場所・既定の日数・変え方の説明 | 文書 | — | 文書の変更 |
| 9.2 | ログに入る物の説明 | 文書 | — | 文書の変更 |
| 9.3 | 外へ送らないことの説明 | 文書 | — | 文書の変更 |
| 9.4 | 読み取りだけで書かない物の一覧 | 文書 | — | 文書の変更 |
| 9.5 | 説明をこの spec で書き上げる | 文書 | — | 文書の変更 |
| 9.6 | 着地するときの正本に書く | 文書 | — | 文書の変更 |
| 9.7 | `areka-tools.md` | 文書 | 答えの文 | 文書の変更 |
| 9.8 | `settings-map.md` | 文書 | — | 文書の変更 |
| 9.9 | `logging.md` | 文書 | — | 文書の変更 |
| 10.1 | 判断のテスト | retention、log_file | 日付と時点を引数で受ける関数 | Testing Strategy |
| 10.2 | 動きのテスト | log_file、retention | `DayFile::append`、`prune` | Testing Strategy |
| 10.3 | テストのファイルの置き場 | 全部のテスト | `TempPath::under_target` | Testing Strategy |

## Components and Interfaces

| Component | 層 | 役割 | 要件 | 主な依存 |
|---|---|---|---|---|
| log_file | areka-session | 記録をファイルへ書く | 1、2、3、7、8.1、8.2 | log_history（P0）、retention（P0） |
| retention | areka-session | 日付の判断と、古いファイルを消すこと | 4、5.1、5.7、5.8、7.4、8.3 | sylphya（P0） |
| sylphya の変更 | areka-sylphya | 鍵 1 つと、読めたかを返す読み口 | 5.1、5.5、5.8 | — |
| log_keep | areka | 残す日数の書きと、窓に出す値 | 5.2、6.5、6.7 | retention（P0）、sylphya（P0） |
| settings model と apply | areka | 窓の項目と検査 | 6 | log_keep（P0） |
| set_property_log_keep | areka | MCP の検査と答え | 5.2〜5.4、5.9 | log_keep（P0） |

### areka-session

#### log_file
**Responsibilities & Constraints**
- 書き先の状態をプロセスに 1 つ持つ。
- 錠を持っている間は、ログを出さず、記憶のファイルも読まない。
- 毒になった錠からも値を取り出して書き続ける。
- 錠は `lock_dest` だけを通して取る。`lock_dest` は、`log_history` の印（`InsideMark`）を立ててから錠を取り、錠を放した後に印を下ろす。`start` と `discard` は `main` から直接呼ばれ、層の外で錠を取る。印が無いと、その間の panic で受け手がログを出し、同じスレッドが同じ錠を待って固まる（7.7）。
- 今日の日付と今の時点は、錠を取った後に取る。先に取ると、日付の変わり目に、古い日付を持つスレッドが書き先を前の日へ戻しうる。

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
/// `log_history::init` だけが、層を据える前に呼ぶ。`Off` のときだけ `Pending` にする。
pub(crate) fn begin_pending();

/// `layers_on` が重ねる層の書き先。
pub(crate) fn writer() -> FileOut;

/// 時刻とプロセスの番号を書く（`fmt::Layer::with_timer` へ渡す）。
pub(crate) fn write_stamp(w: &mut Writer<'_>) -> std::fmt::Result;

/// 標準出力の層と型を分けるための、`DefaultFields` の包み。
pub(crate) struct FileFields(DefaultFields);

/// 読み取りだけなら捨てる。そうでなければ置き場を決め、溜めた記録を書き、古いファイルを消す。
pub fn start();

/// 溜めた記録を捨て、`Off` に戻す。
pub fn discard();
```
- `start` の前提: `readonly::engage` の後に、`main` から 1 回だけ呼ぶ。
- `FileOut` の `write` は、受けた全部のバイト数をいつも返す。失敗を `fmt::Layer` へ返しても捨てられるだけなので、自分で状態に記す。

`layers_on` に足す層:
```rust
.with(
    tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .fmt_fields(log_file::FileFields::default())
        .with_timer(log_file::write_stamp as fn(&mut Writer<'_>) -> std::fmt::Result)
        .with_writer(log_file::writer)
        .with_filter(/* 標準出力の層と同じ式で作る EnvFilter */),
)
```

##### State Management
```rust
enum Dest {
    Off,
    Pending(Vec<Vec<u8>>),
    Writing(DayFile),
}

struct DayFile {
    profile: PathBuf,
    day: Day,
    file: Option<File>,
    retry_at: Option<Instant>,
    failing: bool,
    torn: bool,
    due: Due,
}

#[derive(Default)]
struct Due {
    prune: bool,
    notice: Option<String>,
}

impl DayFile {
    /// 1 件を書く。今日と今の時点は呼び手が渡す。
    fn append(&mut self, record: &[u8], today: Day, now: Instant);
}
```

`append` の手順:
1. `today != self.day` なら、ファイルを閉じ、`day` を替え、`retry_at` を消し、`due.prune` を立てる。`!=` で比べるので、時計が前の日付へ戻されたときも同じに動く。
2. `now` が `retry_at` より前なら、何もせず戻る。
3. ファイルが無ければ、`logs` フォルダを作って開く。
4. `write_all` を 1 回呼ぶ。`File` は溜めないので、1 件が書き込み 1 回になる。`torn` が真なら、記録の頭に改行を 1 つ付けて一緒に書き、偽にする。
5. 3 か 4 で失敗したら、ファイルを閉じ、`retry_at` を 10 秒後にし、`failing` が偽なら真にして `due.notice` に理由を入れる。成功したら `failing` を偽にする。4 で失敗したときは `torn` も真にする。ディスクが一杯のときなどに残る書きかけの行へ、次の記録がつながらないようにするため。

開き方は `append(true).create(true)` と、読みと書きだけを許す `share_mode`。既定では削除も許すので、動いている間に今日のファイルを消されると、書き込みは成功するのに中身が残らない。削除を許さなければ、消す操作の方が断られる（1.8）。

`due` は錠の中で取り出し、錠を放してから渡す。層から来たときは `areka-log-upkeep` という名前のスレッドを起こし、`start` から来たときはそのまま呼ぶ。スレッドを起こせなければ `due` を戻し、次の記録でもう一度試みる。

`upkeep` は、知らせがあれば `warn!`（`event = "log_file_unwritable"`、場所と理由）を出し、消す用があれば `retention::prune` を呼ぶ。`warn!` は履歴にも残るので、`get_log` で読める。

#### retention
**Contracts**: Service [x]

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Day { year: u16, month: u16, day: u16 }

pub const DEFAULT_KEEP_DAYS: u64 = 7;
pub const MAX_KEEP_DAYS: u64 = 9_999_999_999;

/// 1〜`MAX_KEEP_DAYS` の、余分な字の無い整数だけを受ける。
pub fn parse_keep_days(text: &str) -> Option<u64>;

/// `None` は記憶を読めなかったこと。値が無い・壊れているときは 7。
pub fn read_keep_days(app_profile_dir: &Path) -> Option<u64>;

pub(crate) fn file_name(day: Day) -> String;
pub(crate) fn day_of_file_name(name: &str) -> Option<Day>;
pub(crate) fn is_expired(file: Day, today: Day, keep_days: u64) -> bool;

/// 消す機会 1 回分。
pub(crate) fn prune(app_profile_dir: &Path, today: Day);
```

- `day_of_file_name` は `areka-YYYY-MM-DD.log` の形だけを受ける。桁数・区切り・拡張子が 1 字でも違うか、実在しない日付（うるう年も見る）なら `None`。
- `is_expired` は、両方の日付を通し日数に直し、「今日 − ファイルの日付 ≥ 残す日数」で決める。先の日付は差が負になるので、消す側に入らない。日付を通し日数に直す短い関数は自前で書く。
- `parse_keep_days` は、数に直した後で文字に戻し、元と同じ綴りのときだけ受ける。`+7`・`007`・前後の空白はここで落ちる。
- `prune` の手順:
  1. `read_keep_days` が `None` なら、`warn!`（`log_keep_days_unread`）を 1 行残して終わる。
  2. `logs` を一覧する。フォルダが無ければ何もしない。
  3. ふつうのファイルで、名前から日付が読め、期限の切れた物だけを消す。
  4. 消そうとして `NotFound` なら、数えずに進む。ほかの失敗は数えて、残りを続ける。
  5. 消した数が 1 以上なら `info!`（`log_files_pruned`）を 1 行、消せなかった物か一覧の失敗があれば `warn!`（`log_files_prune_failed`、件数と最初の理由）を 1 行残す。
- 壊れた値のときは `warn!`（`log_keep_days_invalid`、読めなかった値）を残し、7 とする。

### areka-sylphya

#### 鍵と読み口
**Contracts**: Service [x]

```rust
/// [`load_scope`] と同じ中身を返す。層を読めなかったときは `None`。
pub fn try_load_scope(
    scope: PersistScope,
    roots: &ScopeRoots,
    backend: &Arc<dyn StoreBackend>,
) -> Option<Vec<(PersistKey, String)>>;
```

- `store/read.rs` の `read_whole` が、値の一覧と一緒に「全部を読めたか」を返す。今ある `read_layer` は一覧だけを取り出すので、答えは変わらない。
- 読めたかどうかの振り分け:

| 起きたこと | 読めたか |
|---|---|
| 記憶のファイルが無い（`Missing`）、できたばかりで表が無い | 読めた（値なし） |
| 表を読めた。古い `sylphya.toml` だけが使えず、新しいファイルは読めたとき（`LegacyUnusable` の `attached: true`）を含む | 読めた |
| 錠を待ち切れない、開けない、壊れている、ほかのアプリのファイル、版が合わない、読みの途中の失敗、`LegacyUnusable` の `attached: false` | 読めなかった |
| `sylphya.toml` の取り込みを後回しにした（`import.rs` の `postpone`。`Missing` を返すことがある） | 読めなかった |

- 鍵は `PersistKey::LogKeepDays`、名前は `areka.log.keepdays`。鍵の表に既定 `7` を書くので、`get_property` は何も覚えていなければ `7` を返す。

### areka

#### log_keep
**Contracts**: Service [x] / State [x]

```rust
/// 起動のときに記憶から読み、窓に出す値にする（読めなければ 7）。
pub(crate) fn load_at_boot(app_profile_dir: &Path);
/// 窓に出す値。
pub(crate) fn shown() -> u64;
/// App の範囲の書き手の席の記憶。
pub(crate) fn writer_kvs(world: &World) -> Option<Kvs>;
/// 覚え、書けたら窓に出す値も替える。
pub(crate) fn write(kvs: &Kvs, days: u64) -> WriteOutcome;
/// 窓の書きの仕事（`limits_memory::write_job` と同じ形）。
pub(crate) fn write_job(/* 同じ引数 */) -> Option<Job>;
/// MCP で書けたことを窓へ返す知らせ。
pub(crate) fn written_outside(seat: GhostSeatId, days: u64) -> SettingsWritten;
```

- 窓に出す値は `AtomicU64` に 1 つ持つ。窓を描くときに記憶の番人へ聞かない、という今の決まりに合わせる。消す処理はこの値を使わない。
- もう一方の areka が変えた日数は、窓には次の起動で出る。消す処理は記憶から読むので、すぐ従う。
- `MAX_KEEP_DAYS == MAX_INTEGER_ENTRY` を定数の assert で確かめる。

#### settings model と apply
- 「詳しい設定」の 2 つ目の見出しとして「記録」を足す。項目は `SettingId(6)`、題名「記録を残す日数」、単位「日」、部品は `SettingControl::Integer`。
- 項目の注は、今ある `LIMIT_RANGE`（1〜9999999999 の整数）。見出しの下の注は「日数を減らすと、次の起動か翌日に古いログが消えます。」。文の終わりは、今ある `LIMITS_TAKE_EFFECT` にそろえる。
- 検査は今ある `check_limit` を使う。範囲の外なら、今の道がそのまま欄を元の値へ戻す。
- `SettingsView` に `keep_days` を足し、`describe` が `log_keep::shown()` を入れる。

#### set_property_log_keep
- 名前が鍵の表の `areka.log.keepdays` の行に当たれば、この道を通す。表示倍率の道の次に置く。
- 層、値、読み取りだけ、の順に見る。前の 2 つはこのファイルで断り、`warn!`（`mcp_set_property_log_keep_refused`）を 1 行残す。読み取りだけは、書きの答え `Withheld` を今の文に変える。

| 場面 | 答え |
|---|---|
| 書けた | `OK:written to the app layer`（今ある文） |
| 層が違う | `NG:this property can be written only to the app layer; nothing was written` |
| 値が違う | `NG:areka.log.keepdays must be an integer from 1 to 9999999999 (digits only, without sign, spaces or leading zeros); nothing was written` |
| 読み取りだけ | 今ある `WITHHELD` の文 |
| 書けない・書き手の席が無い | 今ある `FAILED` の文 |

書けたときは、`change_sender` で `written_outside` を送り、開いている窓の欄をそろえる。

### 文書の変更
- **利用者向けの説明**: 要件 9.1〜9.4 の中身を 1 つの節にまとめ、`--option readonly` の「書かない物」にログのファイルを足す。着地の日によらず、この spec の変更に含める。`user-manual-book` の引っ越しの前なら `dist/README.txt` に書く。後ならマニュアルの該当する章に、`book/AUTHORING.md` の決まり（未公開の機能に付ける版の印を含む）で書き、`dist/README.txt` に残るログに関わる行も直す。引っ越しの最中なら、その着地を待って取り込んでから書く。書いた後に引っ越しが着地したら、取り込んで書く場所を合わせ直す。
- **`doc/ssp-mcp/areka-tools.md`**: `set_property` の節に、値の範囲と書ける層を書き、答えの表に上の 2 つの断りを足す。
- **`doc/settings-map.md`**: P29 を「持つ」・段 2 にし、足す spec と今の変え方を書く。段 2 の項目は 2、段 3 は 23、7.6 の数は「持つ」7・「後で持つ」23 になる。段の図も合わせる。
- **`.kiro/steering/logging.md`**: 「Subscriber初期化」の節に、ファイルの層・場所・残す日数・書かない起動を足す。

## Data Models
- **ログのファイル**: `<記憶の置き場>\logs\areka-2026-12-22.log`。UTF-8、BOM なし、行の終わりは標準出力と同じ `\n`。
- **1 件の記録**:

```
2026-12-22 14:03:05.123 [12345]  INFO areka_session::boot_config: 起動するゴーストを決めました event="ghost_resolved"
```

  中の文に改行があれば、2 行目からは頭が付かない。
- **残す日数**: App の範囲の記憶、鍵 `areka.log.keepdays`、値は 1〜9999999999 の 10 進の整数の文字。

## Error Handling

| 起きること | すること | 利用者に見えるもの |
|---|---|---|
| フォルダを作れない・開けない・書けない | 10 秒の間を空けて試み、1 回だけ知らせる | 無し（記録だけ） |
| 記憶のファイルを読めない | その機会は消さない | 無し（記録だけ） |
| 覚えた値が壊れている | 7 とし、値を記録する | 設定の窓に 7 |
| 古いファイルを消せない | 残りを続け、1 行記録し、次の機会に試みる | 無し（記録だけ） |
| 書いている最中に panic | panic の知らせのファイルだけを書く | 今と同じ |
| 残す日数を書けない | 今ある、記憶を書けないときの決まりに従う | 今と同じ |

知っておくこと:
- PC の時計が誤って先の日付になっている間に消す機会が来ると、その日付から数えて古いログが消える（4.3 のとおりの動き）。
- 書けない間の記録は、書けるようになっても戻らない（7.3 のとおり）。
- 開き直しは、記録を出したスレッドがその場で行う。応答の遅い置き場で書けなくなると、10 秒に 1 回、描画のスレッドが待つことがある。
- 日数を 1 にして 2 つの areka を動かすと、もう一方がまだ前の日のファイルを開いていて、消せないことがある。1 行記録し、次の機会に消す。

## Testing Strategy
テストは、ファイルを `temp-path-kit` の `TempPath::under_target` で作り、日付と時点を値で渡す。

### 単体のテスト
- `is_expired`: 残す日数 7 で 12-16 を残し 12-15 を消す（4.3）。年またぎ、うるう日、先の日付（4.6）、日数 1 と最大。
- `day_of_file_name`: 正しい名前、`areka-2026-13-40.log`、桁の違い、余分な字、別の拡張子（4.5）。
- `parse_keep_days`: 1、最大、0、負、小数、最大 +1、`+7`、`007`、前後の空白、空の文字（5.3）。
- `DayFile::append`: 日付が進む・戻るときの書き先（3.1）、前からある行が残ること（1.4）、開いている間は消せず、読めること（1.8）、`logs` の場所にふつうのファイルを置いて書けなくしたとき、知らせが 1 回だけで、10 秒の前は開き直さず、過ぎれば書けること（7.2・7.3）。書きかけで失敗した後の最初の記録が、新しい行から始まること。
- `prune`: 消せない 1 件（開いたまま持つ）があっても残りを消すこと（7.4）、名前の合わない物とフォルダを残すこと（4.5）、記憶が壊れていれば 1 つも消さないこと（5.8）、壊れた値なら 7 日で消すこと（5.7）。
- `try_load_scope`: ファイルなし・値あり・壊れたファイル・錠を持たれたままの 4 つ。`load_scope` の答えが変わらないこと。

### つなげたテスト
- 2 つの `DayFile` を別のスレッドで同じファイルへ書かせ、全部の行がそろい、混ざらないこと（8.1）。
- 子のプロセスで `init` から `start` までを通す。`AREKA_PROFILE_DIR` は `target\` の下に向け、`AREKA_USER_ROOT` は外す（あると、そのフォルダを作るため。10.3）。
  - 溜めた記録が出た順に入り、span の欄がある行にも制御文字が無く、プロセスの番号がある（1.6・2.1・8.2）。
  - 読み取りだけなら、ファイルもフォルダもできない（2.3）。
  - 記録の直後に `abort` しても、その記録が残る（7.6）。
  - `start` が錠を持って書いている間と、層が書いている間に panic しても、知らせのファイルが残り、子のプロセスが時間内に終わる（7.7）。本物の受け手は `areka` にあって `areka-session` から使えないので、同じ決まり（`inside_layers()` を見て、印があればファイルだけを書く）の試験用の受け手を据える。
- `crates/areka/tests/offline_dump_exe_test/no_side_write_test.rs` は変えない。記憶の置き場の木が前後で同じことを今も確かめているので、`logs` ができれば落ちる（2.4）。
- `panic_report_reentry_tests.rs` の今のテストが通ること。このテストは `init_with_layer` を使い、ファイルの層は `Off` のままなので、7.7 の証拠は上の子のプロセスのテストに持たせる。
- `set_property`: 書けた・層・値・読み取りだけの答え、書いた値が `get_property` で読めること、`areka-tools.md` の表との突き合わせ（5.2〜5.5・5.9・9.7）。
- 窓に出す値はプロセスに 1 つなので、値を触るテストは錠で順に回し、終わりに 7 へ戻す。
- 設定の窓: 見出しと項目の並び、確定で覚えること、範囲の外で戻ること、MCP の書きで欄がそろうこと、読み取りだけで変えられないこと（6.1〜6.8）。

### 実機で 1 回だけ確かめること
- 7.8（次の節）。同じ走りで、ログのファイルができていて読めることも見る。

## Performance & Scalability

### ログの量
触らずに 10 分動かして測った量は、えも？？ で 1 日 14 MB、窓際のぱすたさんで 1 日 0.1 MB だった（`research.md` 3.3。後者はこの走りでほとんど話していない）。操作もした 15 分の走りからの見積もりは、1 日 12〜26 MB（同 3.1）。7 日分なら 90〜180 MB ほどになる。

開発者に諮る線の 1 日 100 MB を下回るので、1 日のファイルの大きさに上限は置かない（3.2）。

### 7.8 の確かめ方
1. 手元だけで、`FileOut` の `write` の始めと終わりの時間を取り、`target\` の下のファイルへ 1 件ずつ書き出す行を足す。コミットしない。
2. リリース版を作り、同梱のゴーストで 10 分ほど、ふつうに話させて動かす。
3. 件数、1 ミリ秒以内の割合、最大を出し、`research.md` に書く。
4. 足した行を消し、`git diff` に残っていないことを確かめる。

99% に届かなければ、直さずに開発者に諮る。この PC では作業フォルダが Defender の検査から外れているので、利用者の PC では遅くなりうる。結果にもそう書く。

`tools/perf` の測りは `areka_emo_present=debug` を付けて areka を動かすので、着地の後はその行もファイルへ書く。着地の前の値とそのまま比べない、と結果に添える。

## Supporting References
- 調べた事実と、比べた案: `.kiro/specs/completed/log-file-retention/research.md`
