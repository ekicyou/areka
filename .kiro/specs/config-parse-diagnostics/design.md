# Design Document: config-parse-diagnostics

## Overview

**Purpose**: ゴースト・シェル・バルーンの作者が、設定ファイルの効かなかった行を、行の番号つきの記録で知れるようにする。作者は MCP の `reload` と `get_log` で、直した直後に確かめられる。
**Users**: 設定ファイルを手で書く作者と、後からキーの読み手を足す areka の開発者が使う。
**Impact**: `descript.txt` の読みの結果を、中身を自由に引ける `BTreeMap<String, String>` から、登録したキーでしか引けない型 `Descript` に替える。読み取る値は変えない。記録は、直すべき行の warn と、ファイルごとに 1 行の「未対応 n 個」の info が増える。

この文書はクラウドの Linux で書いた。型の形は、同じ仕組みの小さい見本を `rustc` 1.97.0 で組んで確かめた（組める例 1 つと、組めない例 5 つ）。`cargo check -p areka-parsers` は今の `main` で通る。Windows の組み立て・テスト・実機は**確かめていない**。検体の数は、下のキーの表を Python に写し、検体の 48 個を通して数えた。

### Goals
- 要件 1〜5 の記録を、ファイル 1 つの読み込みにつき 1 回だけ出す。
- 読み手がどの引き方でキーを足しても、読むキーの表に無ければテストを失敗させる（7.3）。
- 読んだ値・後勝ち・失敗の条件を変えない（6.1・6.2）。

### Non-Goals
- 設定を検査する MCP のツール、参照先のファイルの検査、`install.txt`・`surfacetable.txt`・`alias.txt` の記録。
- `collision-sort` を当たり判定に効かせること。
- 入力欄の面のファイル `balloonc*s.txt` を読み込みの対象に足すこと。`balloon-communicatebox` へ渡す（「ほかの spec との順」）。

## Boundary Commitments

### This Spec Owns
- 設定ファイルの表の型 `Descript<F>` と、読むキーの登録（`areka-parsers` の `descript` モジュール）。
- ukadoc のキーの表と、`doc/ukadoc-coverage/catalog.toml` との突き合わせのテスト。
- `surfaces.txt` のブレスの種類と行のキーの登録（`shell/brace.rs`）。
- 4 種類の記録（読めない行・上書きされた行・誰も定めていないキー・未対応のキー）の判定・まとめ方・文言と、`collision-sort` の知らない値の記録。
- 記録を出す 3 か所と、登録を通らない読みを見張るテスト。

### Out of Boundary
- 値の誤りの記録（`KeyIssue`・`ShellIssue` の今の 14 種・`CursorIssue`・`BoxIssue`）。出す所も文言も変えない。
- 新しいキーの意味。キーを足す spec が登録の 1 行を足し、読み手を書く。
- `install.txt` の読み。`parse_kv` と `parse_kv_lowercased` をそのまま使う。
- `get_log`・`reload`・ログの種別の決め方。

### Allowed Dependencies
- 依存の向きは今のまま `areka-parsers ← areka-emo-compose ← areka-emo-present ← areka-placement ← areka-runtime ← areka` とする。`areka-ghost` は `areka-parsers` から表を受け、描画のクレートには頼らない。
- `areka-parsers` の新しい部品は純粋にする。ファイルを開かず、記録を出さず、値を返す。
- 新しい外部クレートは足さない。テストも `toml` を足さず、`catalog.toml` を 1 行ずつ読む。
- モジュールの中の向きは `kinds ← scope_word ← keys ← table ← findings ← report`、`shell` は `lexer ← brace ← decode ほか ← unread ← parse` とする。

### Revalidation Triggers
- `Descript` の引き方か、登録のマクロの形を変えるとき → キーを読む全部のクレート。
- 対象のファイルの種類を足すとき → `balloon-communicatebox`。
- `ShellText::unread` か `BraceKinds` の形を変えるとき → `shell-surfaces-split-files`・`keyframe-definition`・`shell-tooltip`・`composite-shell`。
- 記録の文言の頭か宛先（target）を変えるとき → `every_record_is_emitted_once_per_load` など、宛先で数えるテスト。

## Architecture

### Existing Architecture Analysis
- 1 つの `descript.txt` を最大で 5 つのクレートが別々に開く。どの読み手も最後は `parse_kv`・`parse_kv_lowercased`・`parse_kv_with_line` を通る。この 3 つの出口を 1 つの型に替えれば、全部の読み手に同じ制約を掛けられる。
- `surfaces.txt` の本体は 5 つの読み手（`decode`・`boxes`・`undrawn`・`cursor`・`legacy`）が読むが、行を渡すのは `parse_all` の輪 1 つである。
- 崩れを値で返し、読み込む側が記録する形（`ShellIssue`・`KeyIssue`）が既に在る。同じ流儀に合わせる。

### 要件 7.3 の案の比べ

| 案 | しくみ | 4 通りの引き方で足したとき | 費用 | 判定 |
|---|---|---|---|---|
| T3 申告 | 各クレートが読むキーの表を公開し、読み手も同じ定数で引く | `get("新しいキー")` と直に書けば、申告が無くても読める | 6 クレートに表 | 保証できない |
| 見張りだけ | ソースを走査して `get("…")` と表を比べる | `format!`・`ends_with`・`starts_with` の引き方を拾えない | 小 | 保証できない |
| 覚える入れ物 | 引かれたキーを覚える表で全部の読み手を回す | 呼ばれなかった枝と、回す表に足し忘れた読み手を拾えない | 中 | 保証できない |
| 登録で絞る | 登録に無いキーを表から落とし、`BTreeMap` のまま渡す | 読み手に値が届かないので嘘の判定は出ない。ただし、読み手のテストが無ければ**何も落ちない** | 最小 | 7.3 の「テストが失敗する」に届かない |
| **T4 登録したキーの型**（採用） | `Descript` は登録済みのキーの型しか受けない。登録と判定の表は同じ 1 行から作る | **組み立てが失敗する**ので、テストも失敗する | 読み手 25 ファイル・テスト 61 ファイル | 保証できる |

「保証できる」の範囲は、`Descript` を通る読みである。`Descript` を通さない読み（バイトから自分で文字にして分ける）は型では止まらないので、見張りのテストを 1 本足して閉じる。この 2 つを合わせて 7.3 とする。

### Architecture Pattern & Boundary Map

```mermaid
flowchart TB
    subgraph parsers [areka-parsers]
        keys[keys 登録]
        table[Descript 表]
        ukadoc[ukadoc のキー]
        findings[findings 判定]
        report[report まとめ]
        brace[brace ブレスと行の登録]
        unread[unread 読まなかった行]
    end
    subgraph readers [読み手]
        ghost[areka-ghost]
        placement[areka-placement]
        present[areka-emo-present]
        runtime[areka-runtime]
        app[areka]
    end
    guard[見張りのテスト]
    keys --> table
    keys --> findings
    ukadoc --> findings
    ukadoc --> unread
    table --> findings
    findings --> report
    brace --> unread
    unread --> report
    table --> ghost
    table --> placement
    table --> present
    table --> runtime
    table --> app
    report --> placement
    report --> present
    present --> runtime
    guard -.見る.-> readers
    guard -.見る.-> parsers
```

**決めたこと**（比べた中身は `research.md` 4 節・10 節）

| 決め | 選んだ形 | 理由 |
|---|---|---|
| ファイルの種類 | 型の引数 `F`（`Ghost`・`Shell`・`Balloon`・`Face`） | シェルのキーをゴーストから引く足し忘れも、組み立てで落ちる（2.3） |
| 大小の区別 | キーの型の 2 つ目の引数（`Exact`・`Folded`） | 区別しない引き方は `Folded` のキーしか受けない。1.3・2.6 の判定が読み手とずれない |
| ukadoc の表 | 手で写した Rust の表（U1）と、写しとの突き合わせ（U2） | 説明文の中だけのキーと、ファイルの割り当ての変化を書ける |
| 未対応の見分け | キーの数字の並びを `*` にした形が、ukadoc の表に在るか | 記録のまとめ（4.3）と同じ形を使うので、部品が 1 つで済む |
| `surfaces.txt` | ブレスと行のキーを列挙型に直してから読み手へ渡す | 登録に無い行は読み手に届かない |
| 行の番号 | `lex_with_lines`（`keyframe-definition` の設計と同じ形） | `Token` の形を変えない |
| 運び方 | `collision-sort` は `ShellIssue`、読まなかった行は `ShellText::unread` | `issues` を比べる約 30 か所のテストに触れない。info も運べる |
| 記録を出す所 | ゴースト・シェルは今の読みの所、バルーンはスコープの輪の後 | 違うスコープが同じ面のファイルを読んでも 1 回になる（5.4） |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 読み取り | Rust 2024・`areka-parsers` | 表・登録・判定・文言 | 純粋。Linux でも `cargo check` が通る |
| 記録 | `tracing`（今の版） | warn と info を出す | 新しい依存なし |
| 見張り | `log-capture-kit` の `tests/workspace_scan` | 登録を通らない読みを数える | 前例のある道具 |

## File Structure Plan

行数の「見込み」は目安である。どのファイルも 1,000 行の上限から離す。

### 新しいファイル
```
crates/areka-parsers/src/descript/
├── mod.rs                    # 公開面（見込み 60）
├── kinds.rs                  # ファイルの種類の型・種類の組・FileKind（90）
├── scope_word.rs             # sakura.・kero.・char<n>. の綴り（110）
├── keys.rs                   # キーの型と、読むキーの登録（350）
├── table.rs                  # Descript<F> と引き方（290）・compile_fail の見本 7 つ
├── ukadoc.rs                 # 形の照合（60）
├── ukadoc_ghost_shell.rs     # ゴーストとシェルのキーの表（190）
├── ukadoc_balloon.rs         # バルーンと面のキーの表（210）
├── findings.rs               # 判定（230）
├── report.rs                 # まとめ・上限・文言（200）
└── *_tests.rs                # 兄弟のテスト（table・keys・ukadoc・findings・report・sample）
crates/areka-parsers/src/shell/
├── brace.rs                  # ブレスの種類・行のキーの登録（280）
├── ukadoc_lines.rs           # surfaces.txt のキーと見出しの表（90）
├── unread.rs                 # 読まなかった行の判定（170）
└── brace_tests.rs・unread_tests.rs
crates/areka-emo-present/src/
├── config_findings.rs        # 記録を出す関数 1 つ（50）
├── config_findings_tests.rs  # シェルの読み込みを通す記録のテスト
└── shell_target_issue_log.rs # shell_target.rs から移す記録の関数 3 つ（190）
crates/areka-runtime/src/
└── assets_config_findings_tests.rs  # 1 回だけ・スコープの追加で無言・切り替えのテスト
crates/log-capture-kit/tests/
└── config_read_guard_test.rs # 登録を通らない読みの見張り（350）
```

`shell_target_issue_log.rs` は `keyframe-definition` と `composite-shell` の設計が同じ名前で作るファイルである。先に在れば移す作業は要らない。

### 変えるファイル: 読み手（本番 25 ファイル・`crates/` の下・かっこは今の行数）

| ファイル | 変える所 |
|---|---|
| `areka-parsers/src/kv/{mod,parse}.rs`（16・58） | `parse_kv_with_line` を消し、`parse_kv`・`parse_kv_lowercased` は `install.txt` の読みだけのものと説明に書く。行の分け方の芯は `descript/table.rs` と分け合う |
| `areka-parsers/src/charset/prescan.rs`（46） | 文字列の `"charset"` を登録のキー `CHARSET` で比べる |
| `areka-parsers/src/package/{mod,resolve_shell}.rs`（46・231） | 開いて表にする `read_descript` を `resolve_shell.rs` に置いて公開する。`read_ghost_descript` は `Descript<Ghost>` を返す |
| `areka-parsers/src/package/resolve_bind.rs`（328） | 表の輪を `bind_rows()` に替える。番号の判定は `descript/keys.rs` へ移す |
| `areka-parsers/src/balloon/{parse,marker}.rs`（259・128） | 2 層を `BalloonLayers` で引く。`get_raw`・`get_scalar`・`coord` はキーの型を受ける。`KeyIssue::key` は `key.spelling()` |
| `areka-ghost/src/catalog.rs`（639） | `read_descript` とキーの読み手全部。種類を選ばない読みは `Descript<AnyDescript>` |
| `areka-placement/src/{source,config,default_pos,descript_window_keys,scope_set,display_scaling}.rs`（288・727・212・281・71・249） | `DescriptSource` の 2 欄の型と、スコープつきの引き方。SHIORI の層は `BTreeMap` のまま、綴りを `ScopedKey::spelling_for` から得る |
| `areka-emo-present/src/{self_alpha,asset_space,compose_mode}.rs`（69・44・62） | 本文でなく `Option<&Descript<F>>` を受ける |
| `areka-emo-present/src/{balloon,balloon_definitions}.rs`（850・195） | 層の読みが `Descript` を返す。`ScopeBalloonDefinitions` に調べた結果の欄を足す |
| `areka-emo-present/src/shell_target.rs`（992 → 約 830） | 記録の関数を移して空け、`descript.txt` の読みと記録の呼び出しを替える |
| `areka-runtime/src/{assets,shell_cursor_table,shell_cursor_assets}.rs`（702・354・236） | ゴーストの表の型。`build_balloon_scopes` の輪の後で記録する |
| `areka/src/menu/readme_load.rs`（365） | `readme` の 1 か所 |

これとは別に、`areka-emo-compose/src/boxes.rs`（464）は `split_brace` の表を `Descript<BoxBrace>` に替える（`size`・`font.follow`・当てはまらないキーの引き方の 4 か所）。`areka-runtime/src/scope_build.rs`（202）は記録を出さない入口を呼ぶ。

### 変えるファイル: `surfaces.txt` の読み
`areka-parsers/src/shell/` の `lexer.rs`（210・`lex_with_lines` と、`is_brace_name` を `brace.rs` へ移す）、`parse.rs`（88・輪と `unread`）、`decode.rs`（885）・`boxes.rs`（127）・`undrawn.rs`（69）・`cursor.rs`（34）・`legacy.rs`（141）・`osuwari_point.rs`（24）・`alias_file.rs`（63）（`fields.first()` の 11 か所を行のキーに替える）、`model.rs`（860・`ShellIssue::UnknownCollisionSort` で約 12 行）、`mod.rs`（131）。

### 直すテスト
`grep -rlE "BTreeMap<String, String>|parse_kv|ghost_kv|shell_kv|read_(use_self_alpha|asset_space|compose_mode)|read_ghost_cursor_keys|char_key_scope"` でテストと見本を拾うと **61 ファイル**（parsers 5・emo-present 3・emo-text 4・placement 26・runtime 17・areka 6）である。どれも表を作る所か型の名前だけを直し、期待する値は変えない。

- `Descript<F>` に `Default` と `FromIterator<(K, V)>` を持たせる。`BTreeMap::new()` は `Default::default()` に、`.collect()` はそのままで済む。
- テストごとの `kv(&[...])` は、戻り値の型だけを `Descript<F>` にする。
- `parse_str(&str, Option<&str>)` は残すので、文字の層などのバルーンのテスト約 40 ファイルは直さない。
- `surfaces.txt` の側は `decode(lex(..))` の口を残すので、直すのは `lexer_tests.rs` と `legacy_tests.rs` だけの見込みである。

## System Flows

### 記録を出す所と回数

| きっかけ | ゴースト `descript.txt` | シェル `descript.txt`・`surfaces.txt` | バルーン `descript.txt`・面 |
|---|---|---|---|
| 起動・切り替え・呼び出し | `load_descript_source_for_shell` で 1 回 | `load_shell_target_with`（`Emit`）で 1 回 | `build_balloon_scopes` の輪の後で 1 回 |
| シェルの切り替え・読み直し | 同じ関数でもう 1 回（5.9） | 同上 | 出さない（`load_scope_windowpositions` は記録しない） |
| バルーンの切り替え・読み直し | − | − | 同上 |
| `\![reload,descript]` のゴースト | 後に続くシェルの段で 1 回 | 同じ段で 1 回 | − |
| スコープの後からの追加 | − | 読まない | **出さない**（5.8） |
| `--offline-dump` | 出さない（5.10） | `load_shell_target` で 1 回 | 読まない |
| 目録・メニュー・更新・インストール・採寸 | 出さない（5.5） | 出さない | 出さない |

```mermaid
sequenceDiagram
    participant R as build_balloon_scopes
    participant P as emo-present
    participant L as log_records
    loop スコープごと
        R->>P: load_scope_balloon_definitions
        P-->>R: 定義と ファイルごとの調べた結果
        R->>R: ファイルのパスで重なりを除く
    end
    alt 起動か切り替え
        R->>L: ファイルごとに 1 回
    else スコープの追加
        R->>R: 捨てる
    end
```

- 重なりを除く表は `build_balloon_scopes` の中の変数で、呼び出しごとに空から始まる。プロセスに 1 つの表は持たない。同じ中身を読み直しても記録が出る（5.2）。
- 起動でスコープ 2 以降のバルーンを外したときも、読めたスコープの分は出す。スコープ 0・1 が作れず失敗するときは、読み込みの `error` だけが出る。
- ゴーストの読み直しで、シェルの段に進めなかったときは記録も出ない。読み直しが済んでいないためである。

### キー 1 行の判定

```mermaid
flowchart TB
    A[行] --> B{空かコメントか}
    B -->|はい| Z[数えない]
    B -->|いいえ| C{カンマとキーが在るか}
    C -->|無い| U[読めない行]
    C -->|在る| D{登録が受けるか}
    D -->|受ける| Z
    D -->|今の専用の warn がキーと行を名指す| Z
    D -->|受けない| E{小文字にすると受けるか}
    E -->|はい| K[誰も定めていない 大小違い]
    E -->|いいえ| F{番号が崩れているか 名指しの番号に合わないか}
    F -->|はい| K
    F -->|いいえ| G{形が ukadoc の表に在るか}
    G -->|在る| S[未対応]
    G -->|無い| K
```

- **形**: キーの数字の並びを `*` に替えたもの。照合のときだけ小文字にし、記録には書かれた綴りの形を出す。
- **番号の判定**（2.7・2.10）: ukadoc が番号を `*` で書くキー（`char*`・`bindgroup*` など）は、番号が 10 進で先頭の 0 が無く、スコープなら `MAX_WINDOW_SCOPE` 以下のときに正しい形とみなす。`char0.name`・`char1.name` は正しい形なので、読み手が受けなければ未対応になる。`char02.defaultx` と `char99999999999.name` は崩れているので warn になる。番号を名指すキー（`arrow0`・`arrow1`）は、その番号だけが正しい。`arrow5.x` は warn になる。
- **今の専用の warn が名指す番号の崩れ**は数えない（2.9）。当たるのは `resolve_bind.rs` の 2 種だけである（`char` の番号が 2 以上でない着せ替えのキーと、`bindgroup`・`bindoption` の番号が数字だけの形でないキー）。どちらもキーと行の番号を記録する。
- **`scope_over_cap` は 2.9 に当たらない。** 今の記録は番号だけを言い、キーも行も言わない。そのため、上限を越えた番号のキーはこの spec の warn に必ず数える。今の `scope_over_cap` も変えずに残す。
- 上書きは別に数える。知らないキーが 2 回書かれていれば、上書きと知らないキーの両方に出る。

## 要件 7.3 の守り

### 引き方ごとの証明

| 足し方 | 登録しなかったときに起きること | 失敗するテスト |
|---|---|---|
| `descript.get("new.key")` | `&str` は `Key` でないので型が合わない（E0308） | そのクレートの組み立て |
| `format!("{prefix}new")` で組み立てる | 文字列を受ける口が無い（E0308）。スコープつきは `ScopedKey` だけ | 同上 |
| 表を全部回して `starts_with`・`ends_with` で見分ける | `iter`・`keys`・`Deref` が無い（E0599）。回せるのは `numbered(KEY)`・`bind_rows()` だけで、どちらも登録したキーだけを返す | 同上 |
| `parse_kv(text).remove("new.key")` | 組み立ては通る | 見張り G1（`parse_kv` の数が増える） |
| シェルのキーをゴーストの表から引く | `ReadIn<Ghost>` を満たさない（E0277） | そのクレートの組み立て |
| 大小を区別するキーを、区別しない引き方で引く | `Folded` のキーでない（E0308） | 同上 |
| 目録の読み（`AnyDescript`）で、1 種だけに登録したキーを引く | `ReadIn<AnyDescript>` を満たすのは、ゴースト・シェル・バルーンの 3 種を全部含む組だけ（E0277） | 同上 |
| ゴーストのファイルを `read_descript::<Shell>` で開く | 組み立ては通る | 見張り G8（ファイルと種類の組） |
| 別のクレートで種類を作り、`ReadIn` を自分で実装する | `ReadIn` と `FileKind` は非公開の親 trait を持つ（E0277） | そのクレートの組み立て |
| `Key { .. }` を自分で作る | 欄が非公開（E0451） | 同上 |
| `charset` の先読みに別のキーを足す | `prescan` は登録のキーの `matches` で比べる。文字列で比べると見張り G4 の数が増える | 見張り G4 |
| `decode(&bytes)` で文字にして自分で分ける | 組み立ては通る | 見張り G2（`decode` を呼ぶファイルの数） |
| 今 `decode` を使うファイル（`surfaces.txt` など）の中で行に分ける | 組み立ては通る | 見張り G3（分けるか探す呼び出しの数） |
| `from_utf8`・`read_to_string` で文字にする | 組み立ては通る | 見張り G5 |
| `fs::read` でもう 1 度開き、バイトのまま探す | 組み立ては通る | 見張り G6 |

型の側は、`compile_fail` の見本 7 つ（文字列で引く・別の種類のキー・`Exact` のキーを区別せずに引く・表を回す・キーを自分で作る・`AnyDescript` から 1 種だけのキーを引く・`ReadIn` を外で実装する）を `Descript` の説明に置いて固定する。後の人が `iter` を足すなどして型を緩めると、見本が組めてしまい、`cargo test -p areka-parsers` が赤になる。

### `surfaces.txt` の証明

| 読み手 | 今の引き方 | 替えた後 | 登録しなかったときに起きること |
|---|---|---|---|
| `decode` の element・collision・animation・`name` | `fields.first()` と `strip_prefix` | `SurfaceKey` の値で分かれる | 値の名前が無いので組めない |
| `decode` の descript ブレスとトップレベル行 | `key == "version"` など | `DescriptKey` | 同上 |
| `decode` の別名のブレス | キーは作者が決める文字 | ブレスの全部の行を「読む」とする | 当てはまらない |
| `osuwari_point` | 完全一致 | `SurfaceKey::OsuwariX`・`OsuwariY` | 組めない |
| `legacy` | 数字で始まるキー | `SurfaceKey::Legacy` | 組めない |
| `boxes`・`undrawn` | `element` で始まるキー | `SurfaceKey::Element` | 組めない |
| `balloon.名前` の本体（`areka-emo-compose`） | `table.remove("size")` など | `Descript<BoxBrace>` を登録のキーで引く | 組めない |
| `*.cursor` の本体（`areka-runtime`） | 渡された全部の行 | 同上。読めない行は今の `RowUnreadable` が知らせる | 同上 |
| 新しい見出しのブレス | 各読み手の見出しの判定 | `brace_kinds(head)` の 1 か所 | 見出しが読むものにならず、本体が読み手に届かない |

`Token::Brace` を開いて本体を手にするのは `parse.rs` だけにする。読み手は登録を通した `ReadLine` の列（`ReadBrace::lines`）だけを受け、元の本体は受け取らない。登録に無い行は列に入らない。`parse.rs` の外で本体を開くか、欄の頭を直に見る読み手を足せば、見張り G4 が落とす。

### 見張りのテスト（`config_read_guard_test.rs`）

本番のソース（`*_tests.rs`・`tests/`・`examples/`・`*test_support*` と、ファイルの中の `#[cfg(test)] mod` を除く）を走査し、下の語の数を**ファイルごとの許可表**と比べる。表に無いファイルで見つかれば赤、表の数と違っても赤にする。表の件数は別の定数にも書く（`file_length_guard_test.rs` と同じ決まり）。

| 番号 | 見る語 | 許すファイル（着地のとき） |
|---|---|---|
| G1 | `parse_kv`・`parse_kv_lowercased`・`parse_kv_with_line`・`kv_lines`（開き括弧を付けずに語で数える。`.flat_map(parse_kv)` の形も当たる） | `install.txt` の読み 3 つ（`areka-nar/src/manifest.rs`・`areka-ghost/src/catalog.rs`・`shell_id.rs`）と `kv/parse.rs` |
| G2 | `areka_parsers::charset` を引き込むファイルと `areka-parsers` の中の、`decode`・`decode_readme`（語で数える） | `descript/table.rs`、`surfaces.txt`＝`shell_target.rs`、`alias.txt`＝`shell_target_alias_file.rs`、`install.txt`＝`manifest.rs`・`catalog.rs`、`areka/src/install/terms.rs`、`surfacetable.txt`＝`areka/src/mcp/get_expression_table.rs` |
| G3 | 文面を分けるか探す呼び出し: `.lines(`・`split(`・`split_once(`・`rsplit(`・`rsplit_once(`・`splitn(`・`split_terminator(`・`split_inclusive(`・`.find(`・`.rfind(`・`.contains("`・`.matches(`・`match_indices(`・`strip_prefix(`・`.bytes()`・`.chars()`・`.as_bytes()`・`b'\n'`（引数を問わない） | G2 のファイル、`Descript` を使うファイル、`areka-parsers/src/`（`sakura/` を除く）だけを見て、今の数で止める |
| G4 | `shell/` の `Token::Brace`・`fields.first()`・`fields[0]`・`fields.get(0)`・`.as_slice()`・`split_first(`・`.iter().next()` と、`prescan.rs` の `eq_ignore_ascii_case(` | `lexer.rs`・`brace.rs`・`parse.rs`・`alias_file.rs` |
| G5 | `from_utf8`・`read_to_string`・`encoding_rs` | 全部のクレートの今の数（ゴーストを読むクレートでは `areka/src/markdown/images.rs` の 1 つだけ） |
| G6 | `descript` か `surfaces.txt` の語（大小を問わない）を含むファイルの `fs::read(`・`File::open(` | 今の数から、`read_descript` に替えた分を引いた数。`surfaces.txt`・`alias.txt`・カーソルの絵の読みなどが残る |
| G8 | `read_descript::<種類>` と、種類が推論で決まる `read_descript(` | ファイルと種類の組を許可表に書く。種類を書かない呼び出しは 0 件とする。ゴーストのファイルをシェルの種類で開く足し方を、ここで止める |
| G7 | `keys.rs` の定数の名前 | 逆向きの検査。どの定数も、`keys.rs` の外の本番のソースで 1 回以上使われる。読み手が無くなったキーを「読む」と数え続けない |

「違反 0 件なら緑」の空振りを防ぐために、許可表の全部の行に今も実体が在ることと、表から 1 行を外すと赤になることを確かめる。

**残る穴**: 型は `Descript` を通る読みを全部止める。通らない読みは、文面かバイトを手に持つファイルでしか書けない。そのファイルは G2・G5・G6 が名前と数で止め、中での分け方と探し方は G3・G4 が数で止める。それでも、次の 2 つは止まらない。

- `descript` の語をファイルのどこにも書かず、パスを引数で受けて `fs::read` し、バイトの並びのまま比べる読み手。
- 既に許可表に在る呼び出し 1 つの中身だけを、数を変えずに別のキーへ書き替えること（`surfaces.txt` の文面を持つ `shell_target.rs` など）。

どちらも今のコードに 1 つも無く、要件 7.3 の言う「読み手がキーを足す」どの引き方とも違う。見張りの説明に書き残し、許可表の数を増やす変更では、増やした理由を行に書く決まりにする。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.6 | 読めない行 | DescriptTable, Findings | `Descript::findings`・`UnreadableLine` | 判定 |
| 1.2 | 上書きされた行 | Findings | `ShadowedKey` | 判定 |
| 1.3 | 大小だけ違う同じキー | Keys, Findings | `Folded` | 判定 |
| 1.4 | 空の行とコメント行 | DescriptTable | 行の分け方 | 判定 |
| 1.5 | 別のファイルによる上書き | Findings | ファイル 1 つずつ調べる | 記録の回数 |
| 2.1 | 誰も定めていないキー | Findings, UkadocKeys | `KeyShape` | 判定 |
| 2.2 | 未対応のキーを 1 行の info | Findings, Report | `FindingLevel::Info` | 判定 |
| 2.3 | 種類ごとに全部の読み手 | Keys | `ReadIn<F>`・`KindSet` | 7.3 の守り |
| 2.4 | 後で初めて使うキー | Keys | 登録は使う時機を問わない | − |
| 2.5 | 番号・接頭辞の形 | ScopeWord, Keys | `Acceptance` | 判定 |
| 2.6 | 大小違いの綴り | Findings | `KeyShape::case_hint` | 判定 |
| 2.7 | ukadoc の項目 | UkadocKeys | `is_documented` | 判定 |
| 2.8 | `charset` | Keys | `CHARSET`（4 種の全部） | 判定 |
| 3.1, 3.3 | ブレスの中の行 | Brace, Unread, UkadocKeys | `SurfacesUnread` | `surfaces.txt` |
| 3.2 | 知らない見出し | Brace, Unread | `brace_kinds` | `surfaces.txt` |
| 3.4 | 記録しない行 | Lexer, Unread | `lex_with_lines` | `surfaces.txt` |
| 3.5 | `collision-sort` | ShellIssue | `UnknownCollisionSort` | `surfaces.txt` |
| 2.9, 2.10 | 番号の崩れ | Keys, Findings | `Acceptance::ReportedByReader` | 判定 |
| 3.8 | シェル内バルーンのブレス | Unread, Keys | `BoxBrace` | `surfaces.txt` |
| 3.6 | 今の記録と重ねない | Brace | キーの形だけで決める | `surfaces.txt` |
| 3.7 | ファイルの名前 | Unread, ShellEmit | `SurfacesUnread::file` | ほかの spec との順 |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.6 | まとめと上限 | Report | `FileFindings::records` | − |
| 5.1, 5.2, 5.3, 5.4 | 出す時機と 1 回 | GhostEmit, ShellEmit, BalloonEmit | `log_records` | 記録の回数 |
| 5.5 | 目録は無言 | areka-ghost | `Descript<AnyDescript>` は `findings` を持たない | 記録の回数 |
| 5.6 | `get_log` で見える | Report | warn は `error` の種別に入る | − |
| 5.7 | 直した行は出ない | Findings | 読み直すたびに調べ直す | 記録の回数 |
| 5.8 | スコープの追加は無言 | BalloonEmit | `ConfigRecords::Silent` | 記録の回数 |
| 5.9 | ゴーストの分の再出 | GhostEmit | `load_descript_source_for_shell` | 記録の回数 |
| 5.10 | `--offline-dump` | ShellEmit | `load_shell_target` | 記録の回数 |
| 6.1, 6.2 | 値と失敗を変えない | DescriptTable, Brace | 今のテストの期待を変えない | − |
| 6.3 | 同じ読み取り | DescriptTable, Brace | 値と結果を 1 つの `Descript` から出す | − |
| 6.4, 6.5 | 0 件なら何も出さない | Report | `records` が空を返す | − |
| 7.1, 7.2, 7.4, 7.5, 7.6 | 確かめ | Testing Strategy | − | − |
| 7.3 | 足し忘れでテストが失敗 | Keys, DescriptTable, Brace, ReadGuard | `Key`・`ReadIn`・G1〜G8 | 7.3 の守り |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | File |
|---|---|---|---|---|---|
| ScopeWord | parsers | `sakura.`・`kero.`・`char<n>.` の綴りを 1 か所で読む | 2.5 | − | `descript/scope_word.rs` |
| Keys | parsers | 読むキーの登録 | 1.3, 2.3〜2.6, 2.8〜2.10, 3.8, 7.3 | ScopeWord (P0) | `descript/{kinds,keys}.rs` |
| DescriptTable | parsers | 登録したキーだけで引ける表 | 1.1, 1.4, 1.6, 6.1〜6.3, 7.3 | Keys (P0)・`charset::decode` (P0) | `descript/table.rs` |
| UkadocKeys | parsers | ukadoc に在るキーか | 2.1, 2.7, 3.1〜3.3 | − | `descript/ukadoc*.rs`・`shell/ukadoc_lines.rs` |
| Findings | parsers | 1 つのファイルを調べる | 1.1〜1.6, 2.1〜2.10 | DescriptTable・UkadocKeys (P0) | `descript/findings.rs` |
| Report | parsers | まとめて文にする | 4.1〜4.6, 6.4 | Findings・Unread (P0) | `descript/report.rs` |
| Brace | parsers | `surfaces.txt` の登録 | 3.1〜3.3, 3.6, 7.3 | Lexer (P0) | `shell/brace.rs` |
| Unread | parsers | 読まなかった行を集める | 3.1〜3.4, 3.7, 3.8 | Brace・UkadocKeys (P0) | `shell/unread.rs` |
| GhostEmit | placement | ゴーストの記録 | 5.1, 5.3, 5.9 | Report (P0) | `source.rs` |
| ShellEmit | present | シェルの 2 ファイルの記録 | 3.5, 5.1, 5.2, 5.10 | Report (P0) | `shell_target.rs`・`config_findings.rs` |
| BalloonEmit | runtime | バルーンの記録を 1 回に束ねる | 5.1, 5.2, 5.4, 5.8 | `log_records` (P0) | `assets.rs`・`scope_build.rs` |
| ReadGuard | テスト | 登録を通らない読みを見張る | 7.3 | `workspace_scan` (P0) | `config_read_guard_test.rs` |

### areka-parsers / descript

#### Keys

```rust
pub enum Ghost {}  pub enum Shell {}  pub enum Balloon {}  pub enum Face {}
/// シェル内バルーンの `balloon.名前` ブレスの本体（ファイルではないが、同じ表で引く）。
pub enum BoxBrace {}
/// ゴースト・シェル・バルーンのどれかの descript.txt（目録と説明書の読み）。調べる口は持たない。
pub enum AnyDescript {}

/// 記録の対象になる種類（`Ghost`・`Shell`・`Balloon`・`Face`）。
pub trait FileKind: sealed::Sealed { /* 種類の印 */ }
/// 種類の組 `S` のキーを、種類 `F` のファイルから読んでよい。実装は `kinds.rs` のマクロだけが作る。
/// `AnyDescript` を満たすのは、`Ghost`・`Shell`・`Balloon` を全部含む組だけ。
pub trait ReadIn<F>: sealed::Sealed {}

/// 大小を区別する・しない読み手のキー。
pub enum Exact {}  pub enum Folded {}

/// 登録済みのキー。作れるのは登録のマクロだけ（欄は非公開）。
pub struct Key<S, C = Exact> { /* 非公開 */ }
impl<S, C> Key<S, C> {
    pub const fn spelling(self) -> &'static str;
    /// 書かれたキーがこのキーか（大小の扱いは `C` のとおり）。表を作る前に読む `charset` の先読みが使う。
    pub fn matches(self, written: &str) -> bool;
}

/// `sakura.`・`kero.`・`char<n>.` が頭に付くキー。
pub struct ScopedKey<S> { /* 非公開 */ }
impl<S> ScopedKey<S> {
    /// 正典の綴り（`sakura.defaultx`）か別名の綴り（`char0.defaultx`）。別名の無い番号は `None`。
    pub fn spelling_for(self, scope: usize, word: ScopeWord) -> Option<String>;
}
pub enum ScopeWord { Canon, Alias }

/// 登録が書かれたキーをどう扱うか。
/// `ReportedByReader` は、今の専用の warn がキーと行を名指すものだけに使う。
pub enum Acceptance { Read, ReportedByReader, NotRead }
```

登録は 1 つのマクロで書き、1 行から**定数と判定の表の両方**が出る。

```rust
descript_keys! {
    /// 名前
    NAME: (Ghost, Shell, Balloon) Folded = "name";
    COMPOSE: (Ghost) Exact = "areka.compose";
    ORIGIN_X: (Balloon, Face, BoxBrace) Exact = "origin.x";
    BOX_SIZE: (BoxBrace) Exact = "size";
    CHARSET: (Ghost, Shell, Balloon, Face) Folded = "charset";
    scoped DEFAULT_X: (Ghost, Shell) = "defaultx";                 // sakura.・kero.・char0.・char1.・char<n>.
    numbered CHAR_NAME: (Ghost) = "name";                          // char<n>. だけ（n は 2 以上）
    bind BINDGROUP_NAME: (Shell) = "bindgroup" ".name";            // 頭 + bindgroup<N> + .name
}
```

- 種類の組は、使う組だけを `kinds.rs` に並べる（`(Ghost)`・`(Shell)`・`(Balloon)`・`(Ghost, Shell)`・`(Shell, Balloon)`・`(Balloon, Face)`・`(Balloon, Face, BoxBrace)`・`(BoxBrace)`・`(Ghost, Shell, Balloon)`・4 種のファイルの全部）。足りない組を使うと組めない。
- スコープの番号の上限 `MAX_WINDOW_SCOPE` は `areka-parsers` へ移し、`areka-placement` は再び公開する。上限を 2 か所に持たない。
- 番号だけが付くキー（`ghost-material-metadata` の `depend<N>`・`actor<N>.name`）は今の読み手に無い。先に作らず、同 spec が登録の形を 1 つ足す。
- 登録の中身は「登録する今のキー」に並べる。

#### DescriptTable

```rust
/// 1 つの設定ファイルを読んだ表。登録したキーでしか引けない。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descript<F> { /* 書いた順の行（番号・キー・値）と、分けられなかった行。非公開 */ }

impl<F> Descript<F> {
    /// `charset::decode` を通して読む。失敗しない。クレートの外にはバイトを渡させない。
    pub(crate) fn from_bytes(bytes: &[u8], default: DefaultEncoding) -> Self;
    /// 文面から作る（テスト・シェル内バルーンの本体）。
    pub fn from_text(text: &str) -> Self;

    /// 綴りどおりに引く。同じキーは後の行が勝つ。空の値も `Some("")`（今の `parse_kv` と同じ）。
    pub fn get<S: ReadIn<F>, C>(&self, key: Key<S, C>) -> Option<&str>;
    /// 大小を区別せずに引く。後の行が勝ち、勝った値が空なら `None`（今の `parse_kv_lowercased` と同じ）。
    pub fn get_folded<S: ReadIn<F>>(&self, key: Key<S, Folded>) -> Option<&str>;
    pub fn scoped<S: ReadIn<F>>(&self, key: ScopedKey<S>, scope: usize, word: ScopeWord) -> Option<&str>;
    /// `char<n>.`（n は 2 以上）のキーを、今の表の輪と同じ綴りの順に返す。
    pub fn numbered<S: ReadIn<F>>(&self, key: ScopedKey<S>) -> impl Iterator<Item = (usize, String, &str)>;
    /// 書かれているスコープの番号だけを答える。キーの残りと値は渡さない。
    pub fn mentioned_scopes(&self) -> MentionedScopes;
}
impl Descript<Shell> {
    /// 着せ替えの行を綴りの順に返す。番号が読めない行も理由つきで返す（今の warn を出すため）。
    pub fn bind_rows(&self) -> impl Iterator<Item = BindRow<'_>>;
}
impl<F: FileKind> Descript<F> { pub fn findings(&self) -> FileFindings; }
impl<F> Default for Descript<F>;
impl<F, K: Into<String>, V: Into<String>> FromIterator<(K, V)> for Descript<F>;

/// ファイルを開いて表にする（`package` に置く。`areka-parsers` で I/O を持つのは `package` だけの決まりを守る）。
pub fn read_descript<F>(path: &Path, default: DefaultEncoding) -> std::io::Result<Descript<F>>;

pub struct MentionedScopes { pub kero: bool, pub numbered: BTreeSet<usize>, pub over_cap: BTreeSet<String> }
pub struct BindRow<'a> {
    pub line: usize, pub key: &'a str, pub value: &'a str,
    pub parsed: Result<(u32, BindKey), BindKeyFault>,
}
pub enum BindKey { Default(u32), Name(u32), Hover(u32), OptionGroup(u32) }
/// `Scope` は今の warn と同じ条件にする: 頭が `char` で始まってスコープとして読めず、`.bindgroup` か `.bindoption` を含む。
pub enum BindKeyFault { Scope, Number }
```

- **`read_descript` を口にする理由**: 今は 6 つのファイルがそれぞれ `fs::read` し、バイトを手に持つ。開く所を 1 つにすると、読み手はバイトも文面も手にしない。開けないときの記録は、今と同じく呼び手が `io::Error` を見て出す。
- **`balloon.syncscale` の重ね方**: 今は綴りごとに「シェル、無ければゴースト」と重ね、その後で正典の綴りを別名より先に選ぶ。この順を守る。シェルの中で先に選ぶと、ゴーストの `sakura.` とシェルの `char0.` が在るときに値が変わる。
- **`declared_scopes` の扱い**: 今は `char2.` で始まるキーが 1 つでもあれば、残りが何でもスコープ 2 を作る。この働きは変えない。`mentioned_scopes` は番号だけを返すので、値を読む抜け道にならない。`char2.foo` は値を読まれないので、誰も定めていないキーとして記録する。
- **行の分け方**は今の `parse_kv_with_line` のままで、最初のカンマで分け、前後の空白を取る。`//` で始まる行も表に残すが、登録に `//` で始まるキーは無いので引けない（値は変わらない）。
- **バルーンの 2 層**: `balloon::parse(descript: &Descript<Balloon>, image: Option<&Descript<Face>>)` にする。中で使う `BalloonLayers` は、面 → `descript.txt` の順に引き、`(Balloon, Face)` の両方で読めるキーだけを受ける。表の複製が要らなくなる。
- **シェル内バルーンの箱**: `areka-emo-compose` の `split_brace` は、行を `Descript<BoxBrace>` に集めて `BOX_SIZE`・`BOX_FONT_FOLLOW` で引き、残りを `balloon::parse_box(&Descript<BoxBrace>)` に渡す。今の `BraceKeyIgnored` に出す 3 種は `Descript<BoxBrace>::inapplicable()` が綴りの順に返す。値・既定・今の記録は変えない。

#### Findings・Report

```rust
/// 1 つのファイルを調べた結果（書いた順）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileFindings {
    pub(crate) unreadable: Vec<UnreadableLine>,
    pub(crate) shadowed: Vec<ShadowedKey>,
    pub(crate) unknown: Vec<KeyShape>,
    pub(crate) unsupported: Vec<KeyShape>,
}
pub(crate) struct UnreadableLine { pub line: usize, pub text: String, pub reason: UnreadableReason }
pub(crate) enum UnreadableReason { NoComma, EmptyKey }
pub(crate) struct ShadowedKey { pub key: String, pub unused: Vec<usize>, pub used: usize }
/// 綴りの形 1 つ。`sample` は最初の行の原文（`surfaces.txt` だけ見出しも持つ）。
pub(crate) struct KeyShape {
    pub shape: String, pub lines: usize, pub first_line: usize,
    pub heading: Option<String>, pub sample: Option<String>,
    /// 大小だけが違う、登録のキーの綴り。
    pub case_hint: Option<String>,
}

pub enum FindingLevel { Warn, Info }
pub struct FindingRecord {
    pub level: FindingLevel, pub event: &'static str,
    pub lines: usize, pub message: String,
}
impl FileFindings {
    pub fn is_empty(&self) -> bool;
    /// 種類ごとに 1 件。0 件の種類は返さない。
    pub fn records(&self) -> Vec<FindingRecord>;
}
```

- 欄はクレートの外に見せない。外の読み手が、調べた結果から未登録のキーの値を拾う道を塞ぐ。外へ見せるのは `records()` と `is_empty()` だけにする。
- `ShadowedKey` は、登録が `Folded` のキーだけ大小をそろえて組にする。ほかのキーは綴りが等しいときだけ組にする。`used` は区別しない読み手が使う行である。
- **`charset` だけは最初の行を `used` にする**。`prescan_charset` は最初の宣言を採るためである。
- 種類の判定に使う小文字化は ASCII だけにする（今の読み手と同じ）。

**文言**（頭は `config:`。`balloon_definitions:` と `shell:` では始めない。欄は `event`・`path`・`lines`）

```text
WARN event="config_unreadable_lines" path=…\ghost\master\descript.txt lines=2
  config: 読めない行が 2 行ある: 12 行目「sakura.name うにゅう」（カンマが無い）・40 行目「,1」（キーが空）
WARN event="config_shadowed_lines" path=…\shell\master\descript.txt lines=1
  config: 同じキーの後の行に負けて使わない行が 1 行ある: seriko.dpi（使わない 5 行目・使う 9 行目）
WARN event="config_unknown_keys" path=…\bottle\balloons0s.txt lines=2
  config: areka も ukadoc も定めていないキーが 2 行ある: windowpos.x（4 行目）・windowpos.y（5 行目）
WARN event="config_unknown_keys" path=…\balloon\descript.txt lines=1
  config: areka も ukadoc も定めていないキーが 1 行ある: Origin.x（7 行目・大小だけ違う: origin.x）
WARN event="config_unknown_keys" path=…\shell\sakura50\surfaces.txt lines=12
  config: areka も ukadoc も定めていない行が 12 行ある: animation*.patturn*（12 行・最初は 125 行目・ブレス surface12・「animation0.patturn0,base,11,」）
WARN（今の ShellIssue の道）
  shell: surfaces.txt の collision-sort の値 `asend` は ascend・descend・none のどれでもない   （欄 path=…\shell\master\surfaces.txt）
INFO event="config_unsupported_keys" path=…\emily4\shell\master\surfaces.txt lines=126
  config: ukadoc に在るが areka が未対応のキーが 126 行ある（4 種類）: point.centerx（31 行・最初は 164 行目・ブレス surface20）・point.centery（31 行・最初は 165 行目・ブレス surface20）・point.kinoko.centerx（32 行・最初は 166 行目・ブレス surface20）・point.kinoko.centery（32 行・最初は 167 行目・ブレス surface20）
```

`sakura50`・`emily4`・`bottle` の例の行と数は検体の値である。未対応の行に `「原文」` は付けない。同じ形が 1 行だけのときは「（4 行目）」と短く書く。

- `collision-sort` の 1 件は今の `ShellIssue` の道で出し、この種類のときだけ `path` の欄を足す。今の 14 種の記録は欄も文言も変えない（3.6）。
- 名指すのは種類ごとに 10 個まで（読めない行は行、上書きはキー、ほかは形）。超えた分は「ほか 3 種類」のように残りの数を書く。`lines` は、超えた分も含む行の総数にする。
- 原文は 64 字で切り、`…` を付ける。見出しは今の `heading_text`（64 字）を使う。
- `key,value` のファイルの warn は多くて 3 件、`surfaces.txt` は多くて 2 件（知らない行と `collision-sort`）になる（4.6）。

#### UkadocKeys

形は「数字の並びを `*` に替えた綴り」を並べた、字の順の `&[&str]` にする。頭の `%.` は `sakura.`・`kero.`・`char*.` の 3 つを表す略記とする。

```rust
/// 種類 `F` のファイルの項目として ukadoc に在るか。`key` は数字を残した綴り。
pub(crate) fn is_documented<F: FileKind>(key: &str) -> bool;
```

| 種類 | 引く表 | 展開した形の数 |
|---|---|---|
| `Ghost` | ゴーストの表 36 ＋ シェルの表（2.7） | 204 |
| `Shell` | シェルの表 | 183 |
| `Balloon` | バルーンの表 | 183 |
| `Face` | バルーンの表から、ukadoc が面のファイルで「設定不可（無意味）」とする 7 つ（`name`・`type`・`craftman`・`craftmanurl`・`id`・`homeurl`・`readme`）を除く | 176 |

全部の中身は「ukadoc のキーの表」に載せる。元は 2026-12-22 の ukadoc（`ukatech/ukadoc-spec` の `69ad2b2`。MCP の `get_doc` が返す `rawUrl` の指す先）である。`sakura.balloon.offsetx` の本文は MCP で引いて同じだと確かめた。

**特別に扱う所**
1. **説明文の中だけのキー**: `%.balloon.offset{x,y}{l,r,c,b}`（`sakura.balloon.offsetx` の本文）、`disable.bind`・`disable.onmousemove`・`disable.seriko.talk`（`don't need …` の別名）、`menu.{background,foreground,sidebar}.color.{r,g,b}` と `menu.sidebar.font.color.{r,g,b}`、`surfaces.txt` の `offset.x`・`offset.y` と方向つきの綴り。
2. **題を展開するキー**: `disable.font.(フォント定義)` は、`font.` の 14 個に `disable.` を付ける。`cursor,… / mousecursor,…` は 2 つに分ける。`animation*.collision*,…animation*.collisionex*,…` も 2 つに分ける。
3. **割り当てが変わったキー**: `shiori.logo.*`・`mousecursor*`・`default.balloon.path` などは、写しではゴースト、今の ukadoc ではシェルに在る。シェルの表にだけ書けば、ゴーストは両方を引くので当たる。
4. **ブレスの見出し**（ukadoc の記述例にだけ在る）: `descript`・`surface*`・`surface.append*`・`%.surface.alias`・`%.cursor`・`%.tooltips`・`%.collisionoption`。
5. **キーでない題**: 描画メソッド・間隔の語・`system:*` は表に入れない。

**写しとの突き合わせのテスト**（`ukadoc_tests.rs`）
- `catalog.toml` の `[entry]` を 1 行ずつ読み、`page` が `descript_ghost`・`descript_shell`・`descript_balloon`・`descript_shell_surfaces` の `title` から、` / ` で分け、最初のカンマまでを取り、数字を `*` に替える。
- 取れた形が、その種類の表に全部在ることを確かめる。例外は上の 2・5 だけで、理由つきの定数の表に書く。
- 逆に、表に在って写しに無い形も、理由（写しが古い・本文だけ・割り当ての変更）つきの表に書く。今は展開した数で、ゴーストの表 6・シェル 81・バルーン 23。写しが新しくなって理由が消えた行が残っていれば赤にする。
- 今の写しと表を Python で突き合わせた答え: 写しに在って表に無いものは、`disable.font.(フォント定義)` とキーでない題だけだった。
- このテストが気付けるのは、**写しを新しくしたとき**である。ukadoc だけが変わって写しが古い間は気付けない。写しの更新は `ukadoc-catalog-refresh` が持つ。

### areka-parsers / shell

#### Lexer・Brace

```rust
/// 閉じたブレス 1 つの、行の番号（1 始まり）と原文（前後の空白を除いた物）。
pub(crate) struct BraceLines<'a> { pub(crate) heading: (usize, &'a str), pub(crate) body: Vec<(usize, &'a str)> }
/// 2 つ目の答えは `Token::Brace` の登場順に 1 つずつ。
pub(crate) fn lex_with_lines(input: &str) -> (Vec<Token>, Vec<BraceLines<'_>>);

/// 見出しを読むブレスの種類。1 つの見出しが 2 つの読み手に当たることがある（`surface5.cursor` など）。
pub(crate) struct BraceKinds { pub image: Option<ImageBrace>, pub boxed: bool, pub cursor: bool }
pub(crate) enum ImageBrace { Descript, Alias(AliasOwner), Append, Surface }
pub(crate) fn brace_kinds(head: &str) -> BraceKinds;

pub(crate) enum DescriptKey { Version, AnimationSort, CollisionSort }
pub(crate) enum SurfaceKey<'a> {
    Element { number: &'a str },
    Collision { number: &'a str },
    CollisionEx { number: &'a str },
    Interval { id: &'a str },
    Option { id: &'a str },
    /// `animation*.` の番号が今の `parse::<u32>` で読めない行。`.` の後ろを問わず、今の `UnreadableNumber` へ渡す。
    UnreadableAnimation { id: &'a str },
    Pattern { id: &'a str, index: &'a str },
    Legacy(Result<LegacyKey, ()>),
    OsuwariX, OsuwariY, Name,
}
pub(crate) struct ReadLine<'a, K> { pub key: K, pub fields: &'a [String] }
/// 読み手が受け取る、登録を通したブレス 1 つ。元の本体は持たない。
pub(crate) struct ReadBrace<'a, K> { pub head: &'a [String], pub lines: Vec<ReadLine<'a, K>> }
/// 登録に在る行だけを、書いた順に渡す。`name` は `Surface` のブレスだけで読む行になる。
pub(crate) fn surface_lines<'a>(brace: &ImageBrace, body: &'a [Vec<String>]) -> Vec<ReadLine<'a, SurfaceKey<'a>>>;
pub(crate) fn descript_lines(body: &[Vec<String>]) -> Vec<ReadLine<'_, DescriptKey>>;
/// 見出しの候補か（`{` の前の行から見出しを選ぶ段が使う）。今の条件をそのまま移す。
pub(crate) fn is_brace_name(head: &str) -> bool;
```

- `lex_with_lines` と `BraceLines` は `keyframe-definition` の設計の形をそのまま使う。
- 番号は文字のまま渡す。番号が読めない行は「読む」に数え、今の `UnreadableNumber` に任せる（3.6）。今の `decode_animations` は番号を先に確かめるので、`animationA.interval` だけでなく `animationA.patturn0`・`animation.name` にも今の記録が出る。これらは `UnreadableAnimation` で読み手へ渡す。`animation0`（`.` が無い）・`animation0.patturn0`・`collisionexA` は今も黙って飛ばされる行なので、登録に当たらず、知らない行として知らせる。
- **見出しの候補（`is_brace_name`）と、誰が読むか（`brace_kinds`）は別の関数にする。** `surface.alias` と `char0.surface.alias` は、候補だが誰も読まない。1 つにすると、`surface0` と `surface.alias` の 2 行の後に `{` が来る文面で、今は 0 個の面が 1 個できてしまう（6.1 に反する）。
- 移し替えの前に、`animationA.patturn0`・`animation.name`・上の 2 行の見出しの、今の答えをテストに固定する。
- 今の振り分けの順と重なりを変えない。`surface.alias` は、画像・箱・描けない行のどれでもない。

#### Unread

```rust
/// 1 つのファイルの、読まなかった行と見出し。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfacesUnread { /// 渡した文面の番号（0 始まり）。
    pub file: usize, pub findings: FileFindings }
pub struct ShellText { /* 今の欄 */ pub unread: Vec<SurfacesUnread> }   // 何も無いファイルは入れない
pub enum ShellIssue { /* 今の 14 種 */ UnknownCollisionSort { value: String } }   // warn
```

閉じたブレスごとに、次の順で決める。

| 見出し | 見出しの数え方 | 本体の行（原文にカンマが在る行だけ） |
|---|---|---|
| 読む（`surface*`・`surface.append*`・`descript`） | 数えない | 登録に在れば数えない。無ければ、そのブレスの ukadoc の表で未対応か知らない行に分ける。`surface.append*` の `name` は今の読み手が読まないので未対応 |
| 読む（`%.surface.alias`・`*.cursor`） | 数えない | 数えない（別名はキーが自由・カーソルは今の `RowUnreadable` が読めない行を全部知らせる） |
| 読む（`balloon.*`） | 数えない | `BoxBrace` の登録に在れば数えない。`windowposition.*`・`use_self_alpha`・`use_input_alpha` は今の `BraceKeyIgnored` が名指すので数えない。残りは ukadoc のバルーンの表（`Balloon` の 183。`name` なども含む。3.8）に在れば未対応（`anchor.*` など）、無ければ知らない行（`origim.x` など） |
| ukadoc に在って読まない `%.tooltips` | 未対応 1 | 名前が自由なので、全部を未対応に数える |
| ukadoc に在って読まない `char0.`・`char1.` の `surface.alias` | 未対応 1 | 名前が自由なので数えない |
| ukadoc に在って読まない `%.collisionoption` | 未対応 1 | `nodrag*`・`nocontextmenu*` は未対応、ほかは知らない行 |
| どちらでもない | 知らない行 1 | 数えない（3.2） |

- `surface` で始まり、番号が 1 つも読めない見出しは「読む」に数える。見出しは今の `UnreadableNumber` が知らせている。
- カンマの有無は `BraceLines` の原文で見る。角括弧の中だけにカンマが在る行（`foo[1,2]`）も、要件 3.1 のとおり数える。検体にこの形の行は 0 行だった。
- `collision-sort` は、ファイルを読み終えた後の値を見る。空でなく、`ascend`・`descend`・`none` と綴りどおりに等しくなければ積む。descript ブレスの外に書いた行も、今の読み手が読むので対象になる。
- `Shell.collision_sort` の値は変えない（`none` は今のまま `Other("none")`）。

### 記録を出す所

#### GhostEmit（`areka-placement/src/source.rs`）
`load_descript_source_for_shell` が、ゴーストの表を読んだ直後に `ghost.findings().records()` を出す。シェルの表の分は出さない（ShellEmit が出す）。このファイルは描画のクレートに頼らない決まりなので、記録の輪を自分で持つ。呼び手は起動の準備 1 か所とシェルの切り替え 1 か所で、`balloon-directional-offset-keys` の設計と同じ前提に立つ。

#### ShellEmit（`areka-emo-present`）

```rust
/// 調べた結果を、宛先 `areka_emo_present::config_findings` で出す。空なら何もしない。
pub fn log_records(path: &Path, findings: &FileFindings);
```

- `load_shell_target_with` の `records.emits()` の所で、`descript.txt` と `ShellText::unread` の分を出す。`UnknownCollisionSort` は今の `issues` の輪で出る。
- 宛先が `shell_target` と違うので、宛先で数える `every_record_is_emitted_once_per_load` の期待（info 1・debug 2・warn 3）は変わらない。
- 採寸（`Quiet`）では出さない。

#### BalloonEmit（`areka-runtime`）

```rust
// areka-emo-present
impl ScopeBalloonDefinitions {
    /// このスコープが読んだファイル（descript.txt と面のファイル）の調べた結果。何も無いファイルは入らない。
    pub fn config_findings(&self) -> &[(PathBuf, FileFindings)];
}
// areka-runtime
enum ConfigRecords { Emit, Silent }
/// 後から足すスコープ 1 つ分。設定の記録を出さないほかは `build_balloon_assets` と同じ。
pub(crate) fn build_added_scope_balloon(/* build_balloon_assets と同じ引数 */) -> Result<BalloonAssets, BootWiringError>;
```

- `build_balloon_scopes` が `ConfigRecords` を受け、スコープの輪の間は `BTreeMap<PathBuf, FileFindings>` に集め、輪の後に 1 回ずつ `log_records` を呼ぶ。`build_balloon_assets` と起動は `Emit`、`scope_build.rs` は `Silent` で呼ぶ。
- `load_balloon_author_dpi`・`load_balloon_declarations`・`load_scope_windowpositions`・`balloon_descript_names` では出さない。

## 登録する今のキー

「F」は大小を区別しない読み手が在るキーで、ほかは区別する。

| 種類の組 | キー |
|---|---|
| 4 種の全部 | `charset` F |
| ゴースト・シェル・バルーン | `name` F・`craftman` F・`craftmanw` F・`id` F・`readme` F・`readme.charset` F・`homeurl` F |
| ゴースト | `sakura.name` F・`sakura.name2` F・`kero.name` F・`shiori` F・`shiori.encoding` F・`shiori.forceencoding` F・`seriko.defaultsurfacedirectoryname` F・`default.balloon.path` F・`balloon` F・`icon` F・`icon.interval` F・`install.accept` F・`balloon.dontmove`・`mousecursor`・`cursor`・`mousecursor.{hand,grip,arrow,text,wait}`・`areka.compose` |
| ゴースト（番号つき） | `char<n>.name`・`%.seriko.defaultsurface`（`char0.`・`char1.` を含む） |
| ゴースト・シェル（スコープつき） | `defaultx`・`defaulty`・`defaultleft`・`defaulttop`・`seriko.alignmenttodesktop`・`seriko.alignmentondesktop`・`balloon.alignment`・`balloon.offsetx`・`balloon.offsety`・`balloon.syncscale` |
| ゴースト・シェル | 頭の無い `seriko.alignmenttodesktop`・`seriko.alignmentondesktop`・`balloon.syncscale` |
| シェル | `menu` F・`seriko.dpi`・`seriko.zorder`・`seriko.sticky-window`・`seriko.use_self_alpha`・スコープつきの `balloon.dontmove`・`%.bindgroup<N>.{default,name,hover}`・`%.bindoption<N>.group` |
| バルーン | `type` F・`craftmanurl` F・`dpi`・`use_self_alpha` |
| シェル・バルーン | `areka.colorspace` |
| 箱 | `size`・`font.follow` |
| バルーン・面 | `windowposition.{x,y,limit}` |
| バルーン・面・箱 | `origin.{x,y}`・`wordwrappoint.{x,y}`・`validrect.{top,bottom,left,right}`・`font.{name,height,bold,italic,outline,strike,underline,shadowstyle}`・`font.color.{r,g,b}`・`font.shadowcolor.{r,g,b}`・前の 14 個に `disable.` を付けたもの・`cursor.{style,blendmethod}`・`cursor.{brush,pen,font}.color.{r,g,b}`・`arrow{0,1}.{x,y}`・`arrow.filename`・`marker.filename`・`vertical`・`writing_mode`・`budoux_newline`・`text_reveal`・`text_scroll_out` |

この表で検体の 48 個（キー 1461 個）を数えると、読む 694・未対応 742・知らない 25（11 ファイル・多いファイルで 8 個）になった。知らないキーの数とファイルの数は要件の表と同じである。未対応は要件の表（718）より 24 多い。要件の表は手で写した別の表で数えたもので、違いうると書いてある。検体の `surfaces.txt` では `patturn` の 12 行だけが知らない行になり、リポジトリの固定物（`tests/fixtures`・`examples/fixtures`）では、種類を正しく当てれば知らないキーは 0 個だった。

## ほかの spec との順

どの組も同じウェーブには置かない。どちらが先でも、後から入る側が下の作業をする。

**崩れの型の決まり**: `ShellIssue` と `FileIssue` は `shell-surfaces-split-files` も触る。後に実装する側が、先に着地した形に合わせる。

**共通の決まり**: 先に設計された spec の多くは `&BTreeMap<String, String>` を受ける読み手を書いている。この spec が先に着地していれば、その spec は引数を `&Descript<F>` にし、`keys.rs` に登録の行を足す。相手が先なら、この spec の移し替えの中で足す。登録を忘れれば組めないので、着地の順によらず気付ける。

| spec | 相手が先のとき（この spec の作業） | この spec が先のとき（相手の作業） |
|---|---|---|
| `shell-surfaces-split-files` | `parse_files` の輪の中で文面ごとに調べ、`SurfacesUnread::file` に文面の番号を入れる。`UnknownCollisionSort` は `UnknownAnimationSort` と同じ、ファイルを締める所で積む。ファイルごとの値は `Reading` に控える（`Shell.collision_sort` は最後のファイルの値だけを持つため）。`log_records` の `path` は読んだ名前から組む | `file` はいつも 0 で、名前は `surfaces.txt`。相手は `parse_all` の調べる輪を文面ごとに回し、番号を入れ、`collision-sort` の知らせを `animation-sort` の隣へ移す |
| `keyframe-definition` | `lex_with_lines`・`BraceLines`・`shell_target_issue_log.rs` を使う。`BraceKinds` に `keyframe` を、`SurfaceKey` に頭の `keyframe` と `animation*.keyframe` を足す。`keyframe.*` の本体は、同 spec の `KeyframeIssue` が知らせるので数えない | 同じ形の部品が在るので作らない。上の登録を自分で足す。足すまで `keyframe.*` は知らない見出しになる |
| `balloon-directional-offset-keys` | 40 の綴りと `offset.x`・`offset.y` を `SurfaceKey` に、`%.balloon.offset{x,y}{l,r,c,b}` をスコープつきの登録に足す。`offset.xl` などは `UnusedOffsetSpelling` が知らせるので「読む」に数える | 着地まで未対応（info）に入る。`warn_unreadable_offsets` は GhostEmit と同じ関数に置かれ、互いに触れない。`is_brace_name` は `brace.rs` に移っている。見出しの候補から外す直しはそこで行い、箱として読む決めは `brace_kinds` に残す |
| `composite-shell` | 相手のシェルの分は `debug!` に下げる。`log_records` に水準を下げる引数を足す。頭の無い `surface.alias` を `BraceKinds` に足す | 相手がその引数を足す。頭の無い `surface.alias` は、それまで知らない見出しになる |
| `shell-tooltip` | `%.tooltips` を「読む」に替え、本体は数えない。`Token::Brace` に足された `raw` はそのまま使う | 着地まで未対応に入る。相手が `BraceKinds` に欄を足し、ukadoc の表の行は残す |
| `balloon-markers` | `onlinemarker.*`・`number.*`・`sstpmarker.*`・`sstpmessage.*` を `(Balloon, Face)` に登録する。箱でも読むなら `(Balloon, Face, BoxBrace)` にする。別名の勝ち負け（`drop_overridden_aliases`）は、`BalloonLayers` が面の層で両方の名前を先に見る形に直す | 同じ登録を相手が足す |
| `balloon-canon-residue` | 頭の無い `balloon.defaultsurface` と、スコープつきの同じキーを `(Ghost, Shell)` に登録する。設定ファイルの無い面の定義は、調べるファイルを増やさない | 同じ登録を相手が足す |
| `choice-marker-styling` | `cursor.notselect.*` の 10 個を `(Balloon, Face, BoxBrace)` に登録する（箱も同じ読み手で読むため） | 同左を相手が足す |
| `ghost-uuid` | `metainfo`・`githubrepo`・`uuid_base` を 3 種の `Folded` に登録し、`UuidKeys::from_descript` は `Descript` を受ける | 同左を相手が足す |
| `ghost-material-metadata` | `supporturl`・`borrowable`・`depend<N>`・`actor<N>.{name,swappable,require.surface}` を登録する。番号だけが付く登録の形を足す。ukadoc に無いキーなので、登録しないと warn になる。`borrower_keys` は本文でなく `Descript` を受ける。`%.seriko.defaultsurface` の組を `(Ghost, Shell)` に広げ、`SurfaceInventory::descript`・`material_flags`・`swap_default_surfaces` も `Descript` で受ける。`config:` の記録は `load_shell_target_with` に残し、`read_shell_front` は調べた結果を返すだけにする | 登録の形とキーを相手が足す |
| `makoto-dll-host` | `makoto` を `(Ghost, Shell)` の `Folded` に登録する | 同左を相手が足す |
| `currentghost-property-others` | `%.menu` を `(Shell)` に、バルーンのカーソルの 4 つ（`mousecursor` と `cursor`、`.arrow`・`.text`・`.wait`）を `(Balloon)` に登録する | 同左を相手が足す |
| `property-catalog-lists` | `craftmanurl` の種類の組にゴーストを足す | 同左を相手が足す |
| `master-folder-resolve` | パスは `GhostHome` から取る。`source.rs` は組んだパスをそのまま記録に渡す | 相手がパスの組み方を替えれば、記録のパスも替わる |
| `overlap-offscreen-events` | 同 spec が公開した `kv_lines`（全部の行を畳まずに返す）を `pub(crate)` に下げ、`Descript` の行の分け方の芯に使う。`seriko.overlap.ratio` を、頭の無いものとスコープつき（`char0.`・`char1.` を含む）で `(Ghost, Shell)` に登録する。登録したキーの行だけを書いた順に畳まず返す引き方 `written_rows` を `Descript` に足し、`OverlapRatios::resolve` は文面でなく `&Descript<Ghost>`・`&Descript<Shell>` を受ける。同 spec は無効な値の行を飛ばして前の行を使うので、このキーの上書きの記録だけは、有効な値の最後の行を「使う行」とする（有効かどうかは `areka-parsers` に置く判定 1 つを両方が使う） | 着地まで未対応（info）に入る。`kv_lines` は公開しない。登録・`written_rows`・上書きの「使う行」の決めを相手が足す |
| `tasktray-balloon`・`balloon-break-position`・`balloon-element-order` | 触れ合わない（設定のキーを足さない） | 同左 |
| `ukadoc-catalog-refresh` | 新しい写しで突き合わせのテストを流し、表に無いキーと、古くなった例外の行を直す | 写しを新しくすると突き合わせのテストが赤になりうる。同じ変更の中で `ukadoc_*.rs` の表と例外を直す |
| `seriko-script-triggers`・`surfaces-basepos`（brief だけ） | 読むキーを `SurfaceKey` に足す | 着地まで `animation*.name`・`point.basepos.*` は未対応に入る |

**`balloon-communicatebox` への申し送り**（宛先は `.kiro/specs/balloon-communicatebox/`）: `balloonc*s.txt` を読むようにするとき、⑴ 種類の型を足すか `Face` を使うかを決める（`communicatebox.*` を `descript.txt` から引き継がない決まりが ukadoc に在る）、⑵ 読むキーを登録する、⑶ 読み込みの所で `findings()` を `log_records` に渡す。この spec は検体の `balloonc5s.txt` 2 個を `Descript<Face>` に直に通し、読めない行と上書きが 0 件であることだけを確かめる（7.4）。

この spec はほかの spec の文書を直さない。上の表は、各 spec の実装に入る人が `config-parse-diagnostics` の設計を引いて使う。

## Error Handling

- 調べる部品は失敗を返さない。どんな文字列でも `FileFindings` を返し、パニックしない。
- ファイルが無い・開けないときの動きと記録は、今の読み手のままにする。読めなかったファイルは調べない。
- 記録を出す所は `Result` に関わらない。記録のために読み込みを失敗にしない（6.2）。
- `ShellLoadError::Empty` で終わるシェルは、今と同じく崩れの記録を出さずに終わる。この spec の記録も出ない。

## 測ることと、外れたときに直す所

Windows か SSP でしか分からない値は、仮の答えで設計した。実装の最初のタスクで測る。

| # | 測ること | 仮の答え | 外れたときに直す所 |
|---|---|---|---|
| M1 | SSP が `descript.txt` の `//` の行をどう扱うか | コメントとして捨てる。要件 1.4 は扱いによらず記録しない | 記録も読み方も変えない（6.1）。SSP との違いを、この spec の最後の文書のタスクで `doc/COMPAT_ARCHITECTURE.md` §8 の行に書く |
| M2 | `--offline-dump` の、検体のシェルごとの今の終了コード | `dot_sakura` の 3 つと `R_POST_and_KOMAINU` は、今 0 なら 1 に変わる（知らないキーを持つため） | 期待どおりなので直さない（議題 7）。前後の表を実装の報告に載せる |
| M3 | Rust のテストの中に書いた `descript.txt`・`surfaces.txt` の文面で、warn や info の数が変わるもの | ファイルになっている固定物では知らないキーは 0。文面の中のものは数えていない | テストの文面に実在しないキーが在れば、期待でなく文面を直すかを 1 件ずつ決める。登録の漏れなら `keys.rs` |
| M4 | 開発者の PC の大きなゴーストで、知らないキーが 1 ファイルに何種類在るか | 10 種類以内 | 上限は要件 4.4 の値なので、超えるファイルが多ければ開発者に聞く |
| M5 | `emily4` の `surfaces.txt` を読む時間と、`lex_with_lines` の並びの大きさ | 読み込み全体に対して測りの揺れの中。1 行 24 バイトで、読み込みの間だけ持つ | `unread.rs` が調べ終えた所で並びを捨てる |
| M6 | 移し替えの後に Windows で `cargo check --workspace --all-targets` が通るか | 通る。Linux で確かめられるのは `areka-parsers` だけ | 型の名前と戻り値 |

## Testing Strategy

### Unit Tests（`areka-parsers`・純粋）
1. **表**（`table_tests.rs`・6.1）: 今の `kv/parse_tests.rs` と同じ入力で、`get` は `parse_kv` と、`get_folded` は `parse_kv_lowercased` と同じ値を返す。後の行の空の値・大小違いの重なり・CRLF・BOM・`//` の行を含む。
2. **型の守り**（`table.rs` の説明・7.3）: `compile_fail` の見本 7 つ（「引き方ごとの証明」の後に並べたもの）。理由の番号（E0308 など）も書き、別の理由で組めない見本を通さない。
3. **登録の全部で 0 件**（`keys_tests.rs`・7.2・2.4・2.8）: 登録の表から種類ごとに綴りを作り（スコープは `sakura.`・`kero.`・`char0.`・`char1.`・`char2.`・`char12.`、番号は 0・12）、1 つのファイルに並べて、知らないキーと未対応が 0 件になること。
4. **判定の対**（`findings_tests.rs`・7.1・1.1〜1.6・2.1〜2.10）: 種類ごとに、記録が出る文面と 1 か所だけ直した文面の対。`char02.defaultx`・`arrow5.x`（番号の形）、`Origin.x`（大小）、`Name` と `name`（区別しない重なり）、`Origin.x` と `origin.x`（重なりに数えない）、`charset` の重なり（最初の行を使う）、ゴーストに書いた `shiori.logo.x`（未対応）、面に書いた `dpi`（未対応）と `type`（知らない）、`sakura.bindgroup01.name` と `char0.bindgroup3.addid`（今の warn がキーと行を名指すので数えない）、`char99999999999.name`（今の `scope_over_cap` がキーを言わないので数える）、ゴーストの `char0.name`（未対応）。数えない 2 つは、今の warn が 1 件出ることと、この spec の warn が 0 件であることを同じテストで見る（どちらの警告も出ない番号の崩れを残さない）。
5. **まとめ**（`report_tests.rs`・4.1〜4.6・6.4）: 11 種類で「ほか 1 種類」・64 字の切り詰め・0 件で空・水準と `event`・文言が上の見本と 1 字違わないこと。
6. **ukadoc の表**（`ukadoc_tests.rs`・2.7）: 字の順に並び、重なりが無いこと。写しとの突き合わせ。例外の表に古い行が無いこと。
7. **`surfaces.txt`**（`brace_tests.rs`・`unread_tests.rs`・3.1〜3.6・3.8）: 見出しの表の全部の行と、行のキーごとの対。`surface5.cursor` が今と同じに 2 つの読み手へ渡ること。`animationA.interval` と `5foo` が今の崩れ 1 件だけになること。`collision-sort` の `none`・空・`asend`・ブレスの外。`balloon.名前` の `origim.x`（知らない行 1）・`origin.x`（0）・`anchor.style` と `name`（未対応）・`windowposition.x`（今の記録だけ）。今の `shell/` のテストが、期待を変えずに通ること。
8. **検体**（`sample_tests.rs`・7.4・7.5）: 48 個で読めない行と上書きが 0、`emo2` のシェルとバルーンで知らない行が 0、知らないキーが 25 行・11 ファイル、`sakura50` の `patturn` が 1 件 12 行。種類は、テストの中のファイルの並びで名指す。

### Integration Tests
1. **シェル**（`config_findings_tests.rs`・5.1・5.2・5.5・5.7・6.4）: 一時のシェルを `load_shell_target` で読み、warn が出る。`load_shell_target_quiet` では出ない。1 字直して読み直すと新しい記録が 0 件。同じ中身を読み直すともう 1 回出る。未対応のキーだけのシェルは info 1 行・warn 0。
2. **ゴースト**（`source_tests.rs`・5.1・5.5・5.9）: `load_descript_source_for_shell` 1 回で記録が 1 組。`list_ghosts`・`read_ghost_names`・`load_balloon_author_dpi` では 0 件。
3. **バルーン**（`assets_config_findings_tests.rs`・5.4・5.8）: スコープ 0〜3 の起動で、`descript.txt` と `balloons0s.txt` が 1 回ずつ。`build_added_scope_balloon` で 0 件。`build_balloon_assets` をもう 1 度呼ぶと 1 回ずつ。
4. **`--offline-dump`**（`offline_dump_tests.rs`・5.10・6.5）: 正しいシェルで終了コードが今と同じ。知らないキーを 1 つ足すと 1。ゴーストの `descript.txt` にだけ知らないキーが在るときは変わらない。
5. **見張り**（`config_read_guard_test.rs`・7.3）: G1〜G8。許可表の行を 1 つ外すと赤になること。検証で見つけた足し方（`.map(parse_kv)`・`split_once(",")`・`match fields.as_slice()`・`read_descript::<Shell>(ゴーストのパス)`）を文字列の見本で走査に掛け、どれも赤になること。
6. **`get_log`**（5.6）: この spec の warn を 1 件出し、種別を省いた `get_log` の答えに入ること。今の `areka` の MCP のテストの形を使う。

### 実機（7.6）
書き間違いを入れる → `reload` → `get_log` で見える → 直す → `reload` → 新しい記録が出ない。ゴースト・シェルの `descript.txt`・`surfaces.txt`・バルーン・面の 5 つのファイルで 1 回ずつ行い、記録の写しを残す。

## Performance & Scalability
- 表の引き方は、行の並びと、綴りから行への索引で行い、今の `BTreeMap` と同じ手間にする。区別しない引き方は索引を小文字でもう 1 つ持つ。
- 判定は、記録を出す読みで 1 回だけ走る。目録と採寸では走らない。
- 判定はキー 1 つにつき、登録の表（約 130 行）を 1 回たどり、ukadoc の表を二分探索する。検体で最も大きい `emily4` の `surfaces.txt` でも、読み込みの復号に比べて小さい見込みである（**測っていない**・M5）。

## 着地のときの文書
- `doc/COMPAT_ARCHITECTURE.md` §8 に 2 行を足す。`surfaces.txt` の知らない行を warn にすること（ukadoc はコメントと定める）と、`descript.txt` の `//` を記録しないこと。
- `.kiro/steering/structure.md` の `areka-parsers` の節に、`descript` モジュールと「設定のキーを読むときは `keys.rs` に登録する」を足す。
- 網羅台帳は変えない。読むキーが増えないためである。

## タスクの見込み

18 タスク。brief の 7〜11 より多いのは、7.3 を弱めない決め（議題 5）によって読み手 25 ファイルとテスト 61 ファイルを移すためである。

| # | タスク | 並べられるか |
|---|---|---|
| 1 | M1〜M4 の測り | − |
| 2 | `kinds`・`scope_word`・`keys`・`table` と型の守り | − |
| 3 | ukadoc の表と写しとの突き合わせ | 2 と並べられる |
| 4 | `findings` | 2・3 の後 |
| 5 | `report` | 4 の後 |
| 6 | 移し替え: `areka-parsers`（`package`・`balloon`・`charset`） | 2 の後 |
| 7 | 移し替え: `areka-ghost` と `areka` の説明書 | 2 の後 |
| 8 | 移し替え: `areka-placement` の本番 6 ファイル | 6 の後 |
| 9 | 移し替え: placement・runtime・`areka` のテスト | 8 と同じ変更で組む |
| 10 | 移し替え: `areka-emo-present`・`areka-runtime`・`areka-emo-compose` | 6 の後 |
| 11 | 見張りのテスト（G1〜G8） | 6〜10 の後 |
| 12 | 今の答えを固定するテスト、`surfaces.txt` の登録（`brace.rs`）と 7 つの読み手 | 2 と並べられる |
| 13 | `lex_with_lines`・`unread`・`UnknownCollisionSort` | 3・4・12 の後 |
| 14 | `shell_target_issue_log.rs` への移しと、シェルの記録 | 5・10・13 の後 |
| 15 | ゴーストの記録 | 5・8 の後 |
| 16 | バルーンの記録とスコープの追加 | 5・10 の後 |
| 17 | 検体・`--offline-dump`・`get_log` のテスト | 14〜16 の後 |
| 18 | 実機の確かめ・M5・M6 と文書 | 最後 |

タスクの境目ごとにワークスペースが組めるように進める。6 では新しい口（`balloon::parse` の `Descript` 版など）を仮の名前で今の口の隣に足し、今の口は使う所が無くなった 10 で消して、名前を戻す。今の `balloon::parse` を直に呼ぶ `areka-emo-text` のテスト 3 か所（`region_tests.rs`・`wrap.rs`・`writing.rs`）もそこで移す。`DescriptSource` の欄の型は、使う側のクレートと一緒に替えるしかないので、8・9 を 1 つの変更にし、`areka-runtime` と `areka` の分もそこに入れる。

## Supporting References

### ukadoc のキーの表

元は `ukatech/ukadoc-spec` の `69ad2b2`（2026-12-22）。`*` は数字の並び、`%.` は `sakura.`・`kero.`・`char*.`。

**ゴースト（36）**: `balloon`・`charset`・`craftman`・`craftmanurl`・`craftmanw`・`default.balloon.path`・`githubrepo`・`homeurl`・`icon`・`icon.interval`・`icon.minimize`・`icon.minimize.interval`・`id`・`install.accept`・`makoto`・`metainfo`・`name`・`name.allowoverride`・`readme`・`readme.charset`・`recommended.balloon`・`recommended.balloon.forceupdate`・`recommended.balloon.path`・`seriko.defaultsurfacedirectoryname`・`shiori`・`shiori.cache`・`shiori.encoding`・`shiori.escape_unknown`・`shiori.forceencoding`・`shiori.version`・`sstp.allowcommunicate`・`sstp.allowunspecifiedsend`・`sstp.alwaystranslate`・`title`・`type`・`uuid_base`

**シェル（頭の無いもの 85）**: `balloon`・`balloon.defaultsurface`・`balloon.dontmove`・`balloon.syncscale`・`charset`・`craftman`・`craftmanurl`・`craftmanw`・`cursor`・`default.balloon.path`・`disable.bind`・`disable.onmousemove`・`disable.seriko.talk`・`don't need bind`・`don't need onmousemove`・`don't need seriko talk`・`githubrepo`・`homeurl`・`id`・`menu`・`menu.{background,foreground,sidebar}.{alignment,bitmap.filename}`・`menu.{background,foreground,sidebar}.color`・`menu.{background,foreground,sidebar}.color.{r,g,b}`・`menu.{background,foreground,disable}.font.color.{r,g,b}`・`menu.sidebar.font.color`・`menu.sidebar.font.color.{r,g,b}`・`menu.{frame,separator}.color.{r,g,b}`・`menu.font.{height,name}`・`menu.sidebar.{text,width}`・`metainfo`・`mousecursor`・`mousecursor.{arrow,grip,hand,text,wait}`・`name`・`readme`・`readme.charset`・`seriko.alignmenttodesktop`・`seriko.dpi`・`seriko.force_disable_crossfade`・`seriko.overlap.ratio`・`seriko.paint_transparent_region_black`・`seriko.sticky-window`・`seriko.use_self_alpha`・`seriko.zorder`・`shiori.logo.{align,file,x,y}`・`type`・`uuid_base`

**シェル（`%.` が付くもの 32）**: `balloon.alignment`・`balloon.defaultsurface`・`balloon.dontmove`・`balloon.offset{x,y}` と `{l,r,c,b}` の付いたもの（10）・`balloon.syncscale`・`bindgroup*.{addid,default,name}`・`bindoption*.group`・`default{left,top,x,y}`・`icon.frame.color.{r,g,b}`・`menu`・`menuitem*`・`menuitemex*`・`name`・`seriko.alignmenttodesktop`・`seriko.defaultsurface`・`seriko.overlap.ratio`

**シェル（`sakura.` だけ 2）**: `sakura.friend.name`・`sakura.name*`（`sakura.name2`）

**バルーン（183）**:
- `anchor`・`anchor.notselect`・`anchor.visited`・`cursor`・`cursor.notselect` の 5 つの頭それぞれに、`.style`・`.brush.color.{r,g,b}`・`.pen.color.{r,g,b}`・`.font.color.{r,g,b}`・`.font.shadowcolor.{r,g,b}`・`.font.shadowstyle`（14 × 5＝70）。ほかに `anchor.blendmethod`・`cursor.blendmethod`
- `font.` と `disable.font.` に、`bold`・`color.{r,g,b}`・`height`・`italic`・`name`・`outline`・`shadowcolor.{r,g,b}`・`shadowstyle`・`strike`・`underline`（14 × 2＝28）
- `arrow*.{x,y}`・`arrow.filename`・`marker.filename`・`clickwaitmarker.{filename,x,y}`・`onlinemarker.{filename,interval,x,y}`・`sstpmarker.{filename,x,y}`
- `sstpmessage.{x,xr,y,yb}`・`sstpmessage.font.{name,height,color.r,color.g,color.b}`・`number.{x,xr,y,yb}`・`number.font.{name,height,color.r,color.g,color.b}`
- `communicatebox.{x,y,width,height}`・`communicatebox.font.name`・`communicatebox.{font,background,placeholder}.color.{r,g,b}`
- `cursor`・`mousecursor`・`mousecursor.{arrow,text,wait}`・`origin.{x,y}`・`validrect.{top,bottom,left,right}`・`windowposition.{x,y,limit}`・`wordwrappoint.{x,y}`・`vertical`・`dpi`・`use_self_alpha`・`use_input_alpha`・`overlay_outside_balloon`・`paint_transparent_region_black`
- `charset`・`craftman`・`craftmanurl`・`craftmanw`・`githubrepo`・`homeurl`・`id`・`metainfo`・`name`・`readme`・`readme.charset`・`recommended.ghost`・`recommended.ghost.path`・`type`・`uuid_base`

**`surfaces.txt`**:
- 見出し: `descript`・`surface*`・`surface.append*`・`%.surface.alias`・`%.cursor`・`%.tooltips`・`%.collisionoption`
- descript ブレス（4）: `version`・`maxwidth`・`collision-sort`・`animation-sort`
- surface ブレスと append ブレス（61 形）: `element*`・`collision*`・`collisionex*`・`animation*.{interval,option,pattern*,name,collision*,collisionex*}`・`name`・`icon.rect`・`point.basepos.{x,y}`・`point.center{x,y}`・`point.kinoko.center{x,y}`・`point.osuwaripos.{x,y}`・`offset.{x,y}`・`balloon.offset{x,y}` と `%.balloon.offset{x,y}` に `{l,r,c,b}` の無いものと付いたもの（40）
- collisionoption ブレス（2）: `nodrag*`・`nocontextmenu*`
