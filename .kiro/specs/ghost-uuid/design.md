# Design Document: ghost-uuid

> 2026-12-23。コードは `main` `23fc674` で読んだ。文書だけのウェーブの設計で、Windows での組み立て・テスト・SSP での測定は 1 つもしていない。行番号は実装を始めるときにずれている前提で、関数の名前で探す。

## Overview

**Purpose**: ゴースト・シェル・バルーンの UUID を `descript.txt` から計算し、名前を受け取る所で、名前にもフォルダ名にも当たらない値を UUID で引けるようにする。

**Users**: UUID で相手を指す台本や辞書の作者と、`--ghost` に UUID を渡す利用者が使う。

**Impact**: 目録の素性 `Identity` に UUID の欄が 1 つ増え、名前を引く 4 つの関数の最後に照合が 1 段増える。`currentghost.` と `currentghost.balloon.` の下の 4 つの名前が値を返すようになる。名前かフォルダ名で当たる値の結果は変わらない。

### Goals
- ukadoc の手順どおりの UUID を、`areka-ghost` の 1 か所で計算する（ukadoc の例の値と一致する）。
- 切り替え・呼び出し・`--ghost`・着替え・バルーン・ほかのゴーストへのイベントの宛先を UUID で指せる。
- 後の spec（一覧の根・SSTP・素材 ID）が、同じ計算と照合を呼べる。

### Non-Goals
- `recommended.*`、一覧の根、`currentghost.shelllist`、SSTP の受け口、プラグイン、`\![timerraiseother]`・`\![timernotifyother]`、MCP の `ghost_name`。
- metainfo フォルダの読み取りと、過去の UUID の受け入れ。

## Boundary Commitments

### This Spec Owns
- UUID の計算、UUID の元の選び方、UUID の形の判定、UUID の照合と、当たったときの記録。
- `descript.txt` の `metainfo`・`githubrepo`・`uuid_base` の読み取り（型 `UuidKeys`）。
- 起きているゴーストの UUID（型 `RunningUuid`）と、それを読むプロパティの 8 つの名前（`currentghost.` と `currentghost.balloon.` の下の `uuid`・`uuid_base`・`metainfo`・`githubrepo`）。
- プロパティの括弧の中の UUID の元の綴り（`PathSeg::uuid`）。

### Out of Boundary
- 名前とフォルダ名の引き方、特別な名前の解き方、交代モードの決まり。どれも今のまま使う。
- 一覧の根の値と並び（`property-catalog-lists`）、SSTP の宛先（`sstp-receive`）、`currentghost.` 直下のほかの名前（`currentghost-property-others`）。
- master フォルダの探し方（`master-folder-resolve`）と、素材の ID・ライセンスなどの欄（`ghost-material-metadata`）。
- 汎用名の表 `GENERIC_PROP_NAMES`。変えない。

### Allowed Dependencies
- 依存の向きは今のまま: `areka-sylphya` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`（右が左を使う）。
- `areka-ghost` に足す依存は `windows-core`（ワークスペースの版・0.101）だけ。外部のパッケージは増えない。
- `areka-ghost` から `areka-update` へは依存しない。束縛の型は `md5.rs` の外へ出さない。
- UUID の計算は、ファイル・ネットワーク・World を読まない。渡された表だけを使う。

### Revalidation Triggers
- `UuidKeys` の欄か、`Identity` の欄の名前を変えたとき: `property-catalog-lists`・`sstp-receive`・`ghost-material-metadata` を見直す。
- `find_by_uuid` の選び方（並びの先頭）を SSP の測定で変えたとき: `property-catalog-lists` を見直す。
- `PathSeg` の形を変えたとき: プロパティの読み手の全部を見直す。
- `descript.txt` を読み直す時期を変えたとき: `RunningUuid` の書き直しを見直す。

## Architecture

### Existing Architecture Analysis
- ゴースト・シェル・バルーンの一覧は、どれも `catalog.rs` の `identity()` を通って素性を組む。エイリアス、最上位の `shell\`、ゴーストの中の `balloon\` も同じである。ここに 1 欄足すと、全部の一覧に届く。
- 名前を引く関数は 4 つで、呼び手は当たった相手だけを受け取る。引く関数の中で `info!` を残す前例がある（`shell_balloon_resolve.rs` の `pick_random`、`boot_resolve.rs` の `resolve_ghost`）。
- 動く値のプロパティは、`SylphyaReader::register_pull` に形と読み手を登録する。実行系を作り直すたびに登録し直す。
- 束縛は crate ごとに非公開で持つ（`tech.md` の「Windows の API の束縛」）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Descript[descript table] --> Keys[uuid UuidKeys]
    Md5[md5 CNG] --> Keys
    Keys --> Identity[catalog Identity]
    Keys --> Running[RunningUuid]
    Shape[key is_uuid_shape] --> Find[uuid find_by_uuid]
    Identity --> Find
    Find --> Ghost[resolve_switch_target]
    Find --> Skin[find_by_name_or_folder]
    Find --> Balloon[find_balloon_by_name]
    Running --> Other[other_ghost_target]
    Running --> GhostProps[currentghost properties]
    Keys --> BalloonNames[BalloonNames]
    BalloonNames --> BalloonProps[currentghost balloon properties]
    Shape --> Cli[cli parse]
    Shape --> Seg[PathSeg uuid]
```

- **形**: 今の関数を広げ、計算と照合だけを新しいファイルに置く。`catalog.rs` の変更は数行で済み、同じファイルを変える 2 本の spec と差分がぶつかりにくい。

### 設計の判断

| # | 判断 | 理由と採らなかった案 |
|---|---|---|
| D1 | `areka-ghost` に非公開の束縛を持つ。指示書 `areka-ghost.txt`（名前は `BCRYPT_MD5_ALG_HANDLE`・`BCryptHash` の 2 つ）から `src/bindings.rs` を作る | 「束縛は crate ごとに非公開」の決めに合う。`areka-update` の `md5` を公開すると、目録を読む crate が WinHTTP を含むネットワーク更新の crate に依存し、「入口は `run` 1 つ」の決めも広がる。小さい crate を切り出すと、30 行のために crate が 1 つ増える |
| D2 | base64 は自前の関数で書く（16 バイト → 24 文字だけ・復号なし） | 要るのは長さの決まった片道の変換で、15 行ほどで済む。`base64` 0.23.1 は `rmcp` から入っているが、直の依存にすると、その版の上げ下げに `areka-ghost` も付き合う。CNG と自前なら、外部の依存の変更は 0 になる |
| D3 | MD5 が失敗したら `error!` を残し、その対象を UUID なしにする | 目録は起動とメニューの道にあり、「失敗は縮退」で書かれている。`areka-update` の `panic!` に合わせると、UUID を使わない利用者の起動も止まる |
| D4 | `Identity` に足すのは `uuid_keys: UuidKeys` の 1 欄。計算済みの UUID と 3 つの元の値を持つ | 照合は欄を比べるだけで、一覧の 4 つの名前も同じ欄から出せる |
| D5 | 読めない `githubrepo` は、目録か値を読んだときに `warn!` を 1 件出し、同じ（フォルダ・値）の組では、そのプロセスの間は繰り返さない | 目録は台本の要求のたびに読み直されるので、毎回出すと同じ警告が並ぶ。`debug!` に下げると既定の実行で作者に見えない。照合で外れたときに出す案は、UUID を使わない人には一度も出ない |
| D6 | UUID で当たった記録は、照合の共通の関数 `find_by_uuid` を使う所が `note_uuid_match` で 1 件残す。引く関数の戻り値は変えない | 当たり方を戻り値で返すと、10 か所ほどの呼び手がそれぞれ記録を書くことになり、書き忘れが出る |
| D7 | 括弧の中の元の綴りは、`PathSeg` に `uuid: Option<String>` を足して持つ。`Selector::ByName` は今までどおり小文字 | 小文字にするのをやめると、UUID の形の名前と、覚える値の鍵（`foo(UUID).bar`）の扱いが変わる。すべての名前の元の綴りを残すと、大小だけが違う名前が等しくなくなる |
| D8 | `GENERIC_PROP_NAMES` に 4 つを足さない | 足すと、根が何であっても末尾が `uuid` などの鍵が書けなくなり、`foo.uuid` を覚えているゴーストが壊れる。`currentghost` は根の表 `DOTTED_ROOTS` にあるので、足さなくても書き込みは `name` と同じく断られる（要件 6.7） |
| D9 | 起きているゴーストの UUID は `areka-session` の `RunningUuid`（共有の取っ手）に 1 つだけ持ち、席とプロパティの読み手が同じものを指す | `GhostSeatNames`（`areka-placement`）に欄を足すと、組む所を広く直すことになり、プロパティの側にもう 1 つ写しが要る。取っ手なら、読み直しで 1 回書けば両方が新しくなる |
| D10 | UUID の形の判定は `areka-sylphya` の `key.rs` に置き、使う所が `areka_sylphya::key` から引く | `key.rs` が自分で使う。`areka-sylphya` は `areka-ghost` に依存できないので、両方から使える所はここになる |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| OS の機能 | CNG `BCryptHash`（`bcrypt.dll`） | MD5 | 指示書から作る非公開の束縛で呼ぶ |
| 束縛 | `windows-core` 0.101（ワークスペース） | `link!` と `NTSTATUS` | `areka-ghost` の直の依存に足す。`THIRD-PARTY-NOTICES.md` に既に在る |
| 目録・照合 | `areka-ghost`（Rust） | 計算・照合・記録 | 外部クレートの追加 0 |

## File Structure Plan

### 新しいファイル

```
crates/tool-bindings/src/areka-ghost.txt              # 束縛の指示書（2 つの名前）
crates/areka-ghost/src/bindings.rs                    # 生成物（手で直さない）
crates/areka-ghost/src/md5.rs                         # CNG の呼び出し（この crate で unsafe を書くのはここだけ）
crates/areka-ghost/src/md5_tests.rs                   # RFC 1321 の値
crates/areka-ghost/src/uuid.rs                        # 計算・元の選び方・照合・記録
crates/areka-ghost/src/uuid_tests.rs                  # 表から UUID まで・照合
crates/areka-ghost/src/catalog_uuid_tests.rs          # ファイルから目録まで・Shift_JIS・警告の件数
crates/areka-sylphya/src/key_uuid_tests.rs            # 形の判定と括弧の中の綴り
crates/areka-runtime/src/shell_balloon_uuid_tests.rs  # シェルとバルーンの照合
crates/areka-session/src/ghost_session_uuid.rs        # RunningUuid と currentghost. 直下の 4 つの読み手
crates/areka-session/src/ghost_session_uuid_tests.rs
crates/areka-session/src/ghost_uuid_target_tests.rs   # 切り替え・呼び出し・開く・descript の balloon
crates/areka-session/src/other_ghost_uuid_tests.rs    # 起きているゴーストの宛先
crates/areka/src/cli/parse_uuid_tests.rs              # / で始まる値
crates/areka/src/session_tests/boot_config_uuid_tests.rs   # --ghost
crates/areka/src/session_tests/ghost_uuid_boot_tests.rs    # 本物の起動・切り替え・読み直しの後の値
```

### 変えるファイル（コード）

| ファイル | 変えること |
|---|---|
| `crates/tool-bindings/src/main.rs` | 指示書の一覧 `INSTRUCTIONS` に `areka-ghost` を足す |
| `crates/areka-ghost/Cargo.toml`・`Cargo.lock` | `windows-core = { workspace = true }`（`Cargo.lock` は `areka-ghost` の依存の行だけ） |
| `crates/areka-ghost/src/lib.rs` | `mod bindings;`（`areka-update` と同じ lint の許可つき）・`mod md5;`・`pub mod uuid;` と crate の説明 |
| `crates/areka-ghost/src/catalog.rs` | `Identity::uuid_keys` と `identity()` の 1 行、`BalloonDescriptNames::uuid_keys` と `balloon_descript_names`、新しい口 `ghost_uuid_keys`、「7 項目」と書いた説明 3 か所 |
| `crates/areka-ghost/src/catalog_tests.rs`・`catalog_all_shells_tests.rs`・`catalog_test_support.rs`・`catalog_balloon_names_tests.rs` | 素性を丸ごと比べる期待値に `uuid_keys` を足す |
| `crates/areka-sylphya/src/key.rs`・`lib.rs` | `is_uuid_shape`・`PathSeg::uuid`・`parse_seg`。`PathSeg` を組む所は `key.rs` と `key_paren_dot_tests.rs` だけ |
| `crates/areka-interface/src/skin.rs`・`crates/areka-runtime/src/shell_balloon_resolve.rs` | `SkinCandidate::uuid`（`skin.rs`）、候補を組む 3 か所、`find_by_name_or_folder` の最後の段 |
| `crates/areka-runtime/src/balloon_props.rs`・`assets.rs` | `BalloonNames::uuid_keys`・`BalloonNameKey` の 4 つ・`name_text`・`balloon_names` |
| `crates/areka-session/src/ghost_switch_entry.rs` | `resolve_switch_target` の `GhostSpec::Name` の枝 |
| `crates/areka-session/src/boot_resolve.rs` | `find_balloon_by_name` |
| `crates/areka-session/src/boot_config.rs` | `point_ghost` |
| `crates/areka-session/src/other_ghost_target.rs` | `resolve`・`by_name` |
| `crates/areka-session/src/ghost_session.rs`・`ghost_session_handle.rs` | `GhostSession` の `SeatedSession` の欄 `running_uuid`、2 つの組み立て（`boot_ghost` の倒れ先と `boot_wired`）と `for_test`、読む口 |
| `crates/areka-session/src/ghost_seats.rs` | `put_session` が席の entity に `RunningUuid` を付ける |
| `crates/areka-session/src/ghost_seats_pair_test_support.rs` | テストの席は `put_session` を通らないので、ここでも `RunningUuid` を付け、テストが UUID を渡せる口を 1 つ足す |
| `crates/areka-session/src/ghost_session_runtime.rs` | `rebuild_runtime_in_place` で読み直して登録し直す |
| `crates/areka-session/src/reload.rs` | `reload_names` で読み直す。`current_skin` の `SkinCandidate` は `uuid: None` |
| `crates/areka-session/src/ghost_session_balloon_props.rs` | 登録する名前を 6 から 10 にする |
| `crates/areka/src/cli/parse.rs` | 値を読む 2 か所 |

`SkinCandidate`・`BalloonNames` を全部の欄で組むテスト（`areka-runtime`・`areka-session`・`areka`）は、欄を足すだけの直しになる。`ghost_session_balloon_props_tests.rs`（`areka-session`）と `offline_dump_tests.rs`（`areka`）には、下の Testing Strategy のテストを足す。`readme/opener.rs`・`ghost_call.rs`・`offline_dump/mod.rs` の本番のコードは変えない。

### 変えるファイル（文書・実装の間に行う）

| ファイル | 変えること |
|---|---|
| `doc/ukadoc-coverage/ledger/sakura-script.toml` | 6 行の備考（`raiseother`・`notifyother`・`change,ghost`・`call,ghost`・`change,shell`・`change,balloon`） |
| `doc/ukadoc-coverage/ledger/assets.toml` | `descript_ghost` の `balloon` の行の備考 |
| `doc/ukadoc-coverage/ledger/property.toml` | `currentghost.` と `currentghost.balloon.` の汎用の名前の 2 行の備考。状態と持ち主は変えない |
| `doc/ukadoc-coverage/briefing-sakura-script.md` | `raiseother`・`notifyother` の 2 行 |
| `doc/compat-architecture.md` §8 | 今の 2 行を直し、areka が決めた所の行を足す |
| `dist/README.txt` | `--ghost` の説明（UUID・探す順・`/` で始まる UUID）と、`--dump-shell` の説明の 1 句 |
| `.kiro/steering/tech.md`・`structure.md` | ネットワーク更新の MD5 の項に「`areka-ghost` も自分の束縛で `BCryptHash` を呼ぶ」を足す。`areka-ghost` の説明に `uuid.rs`・`md5.rs`・`windows-core` を足す |
| `.kiro/specs/ukadoc-catalog-refresh/brief.md` | 完了のときに、写しに項目が無ければ 13 行と、ソースの URL の書き替えを申し送る |
| `doc/ukadoc-coverage/report/` | 写しに項目が在って台帳に行を足したときだけ、道具で作り直す |

## System Flows

### 名前から相手を決める順

```mermaid
flowchart TD
    A[value] --> B{special name}
    B -->|yes| S[resolve as today]
    B -->|no| C{name matches}
    C -->|yes| H[today result]
    C -->|no| D{folder matches}
    D -->|yes| H
    D -->|no| E{uuid shape}
    E -->|no| N[not found as today]
    E -->|yes| F{uuid matches}
    F -->|yes| L[first in list and one info log]
    F -->|no| N
```

`\![raiseother]`・`\![notifyother]` にはフォルダ名の段が無い。UUID の段では、送り手自身の UUID との一致を先に見る。

### 起きているゴーストの UUID が新しくなる時

| 出来事 | 通る所 | 起きること |
|---|---|---|
| 起動・2 体目の呼び出し・ゴーストの切り替え・`\![reload,ghost]` | `boot_wired`（結線が成立しなければ `boot_ghost` の倒れ先）→ `put_session` | 新しい `RunningUuid` を読み、読み手を登録し、席に付ける |
| `\![reload,descript]`（ゴーストを含む） | `reload_names` | 同じ取っ手の中身を差し替える。席と `currentghost.` の両方が新しくなる |
| `\![reload,shiori]` | `rebuild_runtime_in_place` | 新しい実行系が起きた後に、取っ手の中身も差し替え（起こせなかったときは今の値を保つ）、新しい読み口へ登録し直す |
| バルーンの切り替え・`\![reload,balloon]`・`\![reload,descript]`（バルーンを含む） | `balloon_names` → `BalloonPropsTable::set_names` | 今の道で新しい値が入る。足すコードは無い |

切り替えの途中で席にセッションが無い間も、席の entity には前の取っ手が残る。UUID で指すと、名前で指したときと同じく「受け付けられない席」になる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | MD5 と base64 の 24 文字 | Md5・UuidKeys | `md5_16`・`UuidKeys::from_descript` | — |
| 1.2 | ukadoc の例の値 | UuidKeys | 同上 | — |
| 1.3 | `metainfo` が最優先 | UuidKeys | 同上 | — |
| 1.4 | `githubrepo` から URL を作る | UuidKeys | `raw_url_from_githubrepo` | — |
| 1.5 | 読めない `githubrepo` | UuidKeys | `uuid_keys_of`（警告は 1 回） | — |
| 1.6 | `homeurl` → `name` | UuidKeys | `UuidKeys::from_descript` | — |
| 1.7 | `uuid_base` を後ろに足す | UuidKeys | 同上 | — |
| 1.8 | UUID を持たない対象 | UuidKeys | 同上（`uuid: None`） | — |
| 1.9 | 値の読み方 | Catalog | 今の `read_descript`（`parse_kv_lowercased`） | — |
| 1.10 | 手元の値だけを使う | UuidKeys | 引数は表だけ | — |
| 2.1 | 名前・フォルダ名の後に照合 | UuidLookup と 4 つの引く関数 | `find_by_uuid` | 決める順 |
| 2.2 | 名前が優先 | 4 つの引く関数 | 今の段を先に全部通す | 決める順 |
| 2.3 | 形でない値は照合しない | UuidShape | `is_uuid_shape` | 決める順 |
| 2.4 | 並びの先頭 | UuidLookup | `find_by_uuid` | 決める順 |
| 2.5 | 外れたら今と同じ | 4 つの引く関数 | 戻り値は `None` のまま | 決める順 |
| 2.6 | 当たったときの記録 | UuidLookup | `note_uuid_match` | 決める順 |
| 2.7 | その後の働きは同じ | 4 つの引く関数・OtherGhostTarget | 返す型を変えない | — |
| 3.1 | `\![change,ghost]` | GhostLookup | `resolve_switch_target` | 決める順 |
| 3.2 | `\![call,ghost]` | GhostLookup | 同上（`resolve_call_target` から） | 決める順 |
| 3.3 | `--ghost` | GhostLookup・PointGhost | 同上（`point_ghost` から） | 決める順 |
| 3.4 | `/` で始まる値 | CliParse | `reads_as_value` | — |
| 3.5 | 絶対パスとして扱わない | PointGhost | `point_ghost` の先頭 | — |
| 4.1 | `\![change,shell]` | SkinLookup | `find_by_name_or_folder` | 決める順 |
| 4.2 | 最上位のシェルは後 | SkinLookup | 同上（UUID も 2 段） | — |
| 4.3 | `\![change,balloon]` | SkinLookup | 同上 | 決める順 |
| 4.4 | `descript.txt` の `balloon` | BalloonLookup | `find_balloon_by_name` | 決める順 |
| 4.5 | `default.balloon.path` は照合しない | BalloonLookup | `find_balloon` を変えない | — |
| 4.6 | `\![open,explorer]`・`--dump-shell` | GhostLookup・SkinLookup | 同じ関数を呼ぶ（変更なし） | 決める順 |
| 5.1 | 起きているゴーストへ送る | OtherGhostTarget・RunningUuid | `resolve` | 決める順 |
| 5.2 | 表示中 → 起きた順の先頭 | OtherGhostTarget | `resolve` | — |
| 5.3 | 混ぜて書ける | OtherGhostTarget | `resolve` の繰り返し | — |
| 5.4 | 送り手自身の UUID | OtherGhostTarget | `resolve` | 決める順 |
| 5.5 | 起きていない相手 | OtherGhostTarget | `Target::Missing` | — |
| 5.6 | 起こしたときの値 | RunningUuid | `read`・`refresh` | 新しくなる時 |
| 6.1 | `currentghost.` の 4 つ | RunningUuid | `wire` | 新しくなる時 |
| 6.2 | `currentghost.balloon.` の 4 つ | BalloonUuidProps | `name_text` | 新しくなる時 |
| 6.3 | 書かれていない値は値なし | UuidKeys・BalloonUuidProps | 欄が `Option` | — |
| 6.4 | UUID が無ければ値なし | UuidKeys | 同上 | — |
| 6.5 | `githubrepo` だけのときの `metainfo` | UuidKeys | 書かれた値だけを持つ | — |
| 6.6 | 切り替え・読み直しの後の値 | RunningUuid・BalloonUuidProps | `refresh`・`wire`・`set_names` | 新しくなる時 |
| 6.7 | 書き込めない | 変更なし（D8） | `rule_of` の根の行 | — |
| 7.1 | 括弧の中の元の綴り | UuidShape | `PathSeg::uuid` | — |
| 7.2 | 名前で引く働きは変えない | UuidShape | `Selector::ByName`・`to_canonical_string` は不変 | — |
| 7.3 | 一覧の根とのつなぎ | 「重なりの約束」 | `find_by_uuid`・`Identity::uuid_keys`・`PathSeg::uuid` | — |
| 7.4 | SSTP とのつなぎ | 「重なりの約束」 | `RunningUuid::uuid`・`Identity::uuid_keys` | — |
| 8.1 | 台帳の備考 | 変えるファイル（文書） | — | — |
| 8.2 | 写しに項目がある場合の 13 行 | 記録の手順 | — | — |
| 8.3 | 無い場合の申し送り | 記録の手順 | — | — |
| 8.4 | 互換の記録 | 変えるファイル（文書） | — | — |
| 8.5 | 利用者向けの説明 | `dist/README.txt` | — | — |
| 8.6 | ライセンスの表記 | D1・D2 | 外部のライブラリを足さない。全体テストの `-License` の段で確かめる | — |
| 9.1 | 計算のテスト | `uuid_tests`・`catalog_uuid_tests` | — | — |
| 9.2 | 指定ごとのテスト | Testing Strategy の表 | — | — |
| 9.3 | 大小だけが違う UUID | `uuid_tests`・`key_uuid_tests` | — | — |
| 9.4 | `/` で始まる値とプロパティ | `parse_uuid_tests`・`ghost_uuid_boot_tests` | — | — |
| 9.5 | 決定論 | Testing Strategy の決まり | — | — |

## Components and Interfaces

| Component | 場所 | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| UuidShape | `areka-sylphya/src/key.rs` | UUID の形の判定と、括弧の中の元の綴り | 2.3, 7.1, 7.2 | なし | Service |
| Md5 | `areka-ghost/src/md5.rs`・`bindings.rs` | 16 バイトの MD5 | 1.1 | CNG（P0） | Service |
| UuidKeys | `areka-ghost/src/uuid.rs` | 表から UUID と 3 つの値を作る | 1.1–1.10, 6.3–6.5 | Md5（P0） | Service |
| UuidLookup | `areka-ghost/src/uuid.rs` | 並びから UUID で引き、記録する | 2.1–2.6 | UuidShape（P0） | Service |
| Catalog | `areka-ghost/src/catalog.rs` | 素性とバルーンの名前へ載せる | 1.9, 5.6, 6.2 | UuidKeys（P0） | Service |
| GhostLookup | `areka-session/src/ghost_switch_entry.rs` | インストール済みのゴーストを引く | 3.1–3.3, 4.6 | UuidLookup（P0） | Service |
| SkinLookup | `areka-runtime/src/shell_balloon_resolve.rs` | シェルとバルーンを引く | 4.1–4.3, 4.6 | UuidLookup（P0） | Service |
| BalloonLookup | `areka-session/src/boot_resolve.rs` | `descript.txt` の `balloon` を引く | 4.4, 4.5 | UuidLookup（P0） | Service |
| PointGhost | `areka-session/src/boot_config.rs` | `--ghost` の値の読み分け | 3.3, 3.5 | GhostLookup（P0） | Service |
| CliParse | `areka/src/cli/parse.rs` | `/` で始まる値を読む | 3.4 | UuidShape（P0） | Service |
| RunningUuid | `areka-session/src/ghost_session_uuid.rs` | 起きているゴーストの値を持ち、プロパティで答える | 5.6, 6.1, 6.6 | Catalog（P0）・`SylphyaReader`（P0） | State |
| OtherGhostTarget | `areka-session/src/other_ghost_target.rs` | 起きているゴーストを引く | 5.1–5.5 | RunningUuid（P0） | Service |
| BalloonUuidProps | `areka-runtime/src/balloon_props.rs`・`assets.rs`、`areka-session/src/ghost_session_balloon_props.rs` | バルーンの 4 つの名前に答える | 6.2–6.6 | Catalog（P0） | State |

### areka-sylphya

#### UuidShape

```rust
/// UUID の形（base64 の 22 文字と `==`）か。
pub fn is_uuid_shape(value: &str) -> bool;

pub struct PathSeg {
    pub name: String,
    pub selector: Option<Selector>,
    /// 括弧の中が UUID の形のときの、書かれたままの綴り（それ以外は無し）。
    pub uuid: Option<String>,
}
```

- 形: 長さは 24 バイト。先頭の 22 文字は `A-Za-z0-9+/`、残りは `==`。22 文字目の値の制限は見ない。
- `parse_seg` は、小文字にする前の括弧の中を `is_uuid_shape` で見て `uuid` を入れる。`selector` には今までどおり小文字の値を入れる。
- `to_canonical_string` と `PullShape::of` は `uuid` を読まない。覚える値の鍵と読み手の引き方は変わらない。
- `PartialEq` は今の `derive` のままにする。UUID の形でない名前では `uuid` がいつも無しなので、今の比べ方と同じになる。UUID の形の名前では、大小だけが違う 2 つが等しくなくなる。本番に `PropPath` を `==` で比べる所や表の鍵にする所は無いので、動きは変わらない。`parse_dotted` の説明（「大文字だけが違う入力は同じ Ok か同じ Err になる」）は直す。

### areka-ghost

#### Md5

```rust
/// バイト列の MD5（OS の CNG）。
pub(crate) fn md5_16(bytes: &[u8]) -> windows_core::Result<[u8; 16]>;
```

- 前提: 長さは `u32` に収まる（`descript.txt` の値と `uuid_base` をつないだ文字列）。
- `areka-update/src/md5.rs` と同じ 1 回の呼び出しで、`// SAFETY:` に擬似ハンドル・長さ・出力の大きさの前提を書く。
- 束縛は `cargo run -p tool-bindings -- areka-ghost` で作る。`bindings drift check` と `bindings api guard` は指示書から対象を選ぶので、番人の側は直さない。

#### UuidKeys

```rust
/// UUID と、その元になる `descript.txt` の 3 つの値（書かれたまま）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UuidKeys {
    pub uuid: Option<String>,
    pub uuid_base: Option<String>,
    pub metainfo: Option<String>,
    pub githubrepo: Option<String>,
}

impl UuidKeys {
    /// 鍵を小文字にした表から組む（ファイルもネットワークも読まない）。
    pub fn from_descript(descript: &BTreeMap<String, String>) -> Self;
}

/// `https://github.com/<owner>/<repo>` → metainfo フォルダの URL。形が違えば無し。
fn raw_url_from_githubrepo(githubrepo: &str) -> Option<String>;

/// `from_descript` に、読めない `githubrepo` の警告を足したもの（`top` は対象のフォルダ）。
pub(crate) fn uuid_keys_of(top: &Path, descript: &BTreeMap<String, String>) -> UuidKeys;
```

- **元の選び方**: `metainfo` → `raw_url_from_githubrepo(githubrepo)` → `homeurl` → `name`。最初に在るものを使う。どれも無ければ `uuid` は無し。`uuid_base` は選んだ後ろにそのままつなぐ。
- **`githubrepo` の形**: `https://github.com/` で始まり、その後ろが、空でない 2 つの区切りだけ。末尾の `/` は 1 つまで許す。`?`・`#`・空白を含むものと、`<repo>` が `.git` で終わるものは形が違うとする。
- **警告**: `metainfo` が無く、`githubrepo` が在って形が違うとき、`warn!(event = "catalog_githubrepo_unusable", path, githubrepo)` を出す。出した（フォルダ・値）の組を、プロセスに 1 つの表に控える。値が変われば改めて 1 件出す。
- **MD5 の失敗**: `error!(event = "catalog_uuid_hash_failed", error)` を出し、`uuid` を無しにする。

#### UuidLookup

```rust
use areka_sylphya::key::is_uuid_shape;

/// 並びの先頭から、UUID が大文字と小文字まで一致する最初の項目。`written` が UUID の形でなければ無し。
pub fn find_by_uuid<I: IntoIterator>(
    items: I,
    written: &str,
    uuid_of: impl for<'x> Fn(&'x I::Item) -> Option<&'x str>,
) -> Option<I::Item>;

/// UUID で相手が決まった記録（1 件）。
pub fn note_uuid_match(target: UuidTarget, written: &str, folder: &str);

pub enum UuidTarget { Ghost, Skin, StandardBalloon, RunningGhost }
```

- 記録は `info!(event = "uuid_matched", target_kind, written, folder)`。`Skin` はシェルかバルーンで、`SkinCandidate` は種類を持たないため分けない。
- 4 つの引く関数は、1 つの指定につき 1 回だけ呼ばれるので、記録は 1 件になる。

#### Catalog

```rust
pub struct Identity {
    // 今の 7 項目
    /// UUID と、その元になる値。
    pub uuid_keys: UuidKeys,
}

/// `<ゴースト>/ghost/master/descript.txt` を 1 回だけ読む。無い・読めなければ `None`。
pub fn ghost_uuid_keys(ghost_dir: &Path) -> Option<UuidKeys>;
```

- `Identity` の説明を「素性（7 項目と UUID の 1 欄）。これ以外は足さない」に直す。
- `BalloonDescriptNames` にも `uuid_keys: UuidKeys` を足し、今の 1 回の読み取りから作る。`take` が表から `name` と `homeurl` を取り除くので、その前に作る。
- `ghost_uuid_keys` は今の `master_descript_keys` を使う。自分ではパスを組まない（`master-folder-resolve` が変えるのは `master_descript` だけで済む）。

### areka-runtime

#### SkinLookup
- `SkinCandidate` に `uuid: Option<String>` を足す。`shell_candidates`・`shell_candidates_in`・`balloon_candidates` が `identity.uuid_keys.uuid` を写す。
- `find_by_name_or_folder` は、今の 2 周（最上位でない候補 → 最上位の候補）が**両方**終わって何も当たらないときに、UUID の照合を同じ 2 段で行う。周の中に入れると、最上位のシェルの名前との一致より UUID が先に当たり、要件 2.2 に反する。
- `resolve_skin_target` の特別な名前とフォルダの名指しの枝は変えない。

#### BalloonUuidProps
- `BalloonNames` に `uuid_keys: UuidKeys` を足す。`BalloonNameKey` に `Uuid`・`UuidBase`・`Metainfo`・`Githubrepo` を足す。
- `name_text` は、足した 4 つでは欄の `Option` をそのまま返す。今の 6 つは空の文字を返すままにする。
- 登録する形は `currentghost.balloon.uuid`・`.uuid_base`・`.metainfo`・`.githubrepo`。

### areka-session

#### GhostLookup・BalloonLookup・PointGhost
- `resolve_switch_target` は `GhostSpec::Name` の枝だけに、名前 → フォルダ名の後の段として照合を足す。`GhostSpec::Folder` の枝（メニューと、解けた特別な名前）は変えない。
- `find_balloon_by_name` は、名前 → フォルダ名の後に照合を足す。`default.balloon.path` が使う `find_balloon` は変えない。
- `point_ghost` は、値が UUID の形なら `Path::is_absolute` を見ずに名前の道へ進む。外れたときの `ghost_option_not_found` は今のまま。

#### RunningUuid

```rust
/// 起きているゴースト 1 体の UUID と元の値。複製は同じ中身を指す。
#[derive(Component, Clone, Default)]
pub(crate) struct RunningUuid(Arc<RwLock<UuidKeys>>);

impl RunningUuid {
    /// ゴーストのフォルダから読む（読めなければ全部無し）。
    pub(crate) fn read(ghost_dir: &Path) -> Self;
    /// 読み直して中身を差し替える。読めなければ今の値を保つ。
    pub(crate) fn refresh(&self, ghost_dir: &Path);
    pub(crate) fn uuid(&self) -> Option<String>;
    /// `currentghost.` 直下の 4 つの形を読み口へ登録する。
    pub(crate) fn wire(&self, reader: &SylphyaReader);
}
```

- **持ち主**: `GhostSession` の `SeatedSession` の欄。`boot_wired` と `boot_ghost` の倒れ先が、実行系を起こす前に `read` を済ませ、起動の関数から戻った直後（`rewire_runtime_consumers` より前）に `wire` を呼ぶ。登録より前に SHIORI が読むと値なしになりうるのは、今のほかの読み手と同じである。実行系が起きなかったときは `read` だけにする。
- **席**: `put_session` が席の entity に複製を付ける。席を据える道も起こし直す道もここを通る。
- **並行**: 書くのは UI のスレッドだけ。読むのは UI のスレッドと、プロパティを読むスレッド。鍵は値を写す間だけ持ち、`PullSource` の「待たない」の約束を守る。
- **読む口**: 3 つの元の値も要る後の spec（`sstp-receive`・`activeghostlist`）は、`UuidKeys` の写しを返す口をここに足す。この spec では `uuid()` だけにする。
- **広げ方**: `currentghost-property-others` は、`wire` の隣に自分の読み手を足す。

#### OtherGhostTarget
1 つの名前ごとに次の順で決める。

1. `__SYSTEM_ALL_GHOST__`（今のまま）。
2. 送り手自身の名前（今のまま）。
3. 起きている席の名前（今のまま。当たれば UUID は見ない）。
4. UUID の形で、送り手自身の UUID と一致する: 送らない。`debug!(other_ghost_self_skipped)` を残し、失敗にも入れない。同じ UUID の別のゴーストが起きていても同じである。
5. UUID の形で、起きている席の UUID と一致する: 名前と同じ選び方（表示中の席がその中に在ればそれ、無ければ起きた順の先頭）で 1 席を選び、`note_uuid_match` を残す。
6. どれでもない: `Target::Missing`（`written` は書かれた値）。

- 5 で選んだ席が受け付けられないときは、`Target::Unacceptable` の `written` に席のゴースト名を入れる。失敗のイベントの Reference1 が、同じ相手を名前で指したときと同じになる（要件 2.7）。
- 席と UUID の組を先に集めてから `find_by_uuid` に渡す（`uuid()` は `String` を返すため）。表示中の席が在れば並びの先頭に置く。
- 記録に書くフォルダ名は `seat_current` と `running_folder` から取る。切り替えの途中の席にはセッションが無いためである。
- 表示中の席は今の `displayed_seat` で引く。交代モードでなければ `None` なので、要件 5.2 の 2 つの場合を 1 つの式で満たす。

### areka

#### CliParse

```rust
/// 次の引数を値として読むか。`--ghost` と `--dump-shell` だけは、`/` で始まる UUID の形も値とする。
fn reads_as_value(kind: Kind, arg: &str) -> bool;
```

- `Arity::One | Arity::Optional` と `Arity::Many` の、`!is_option(&args[i])` の 2 か所を置き換える。
- `is_option` は変えない。名前の位置に単独で書かれた `/…==` は、今までどおり知らない名前になる。`--install` など、ほかのオプションの値の読み方も変わらない。

## Error Handling

| 出来事 | 扱い | 記録 |
|---|---|---|
| UUID の形だが一致しない | 名前が見つからないときと同じ結果 | 今の `ghost_switch_unknown`・`ghost_call_unknown`・`skin_switch_unknown`・`ghost_option_not_found`・`descript_balloon_not_found`・`offline_dump_shell_missing`・`other_ghost_target_missing` |
| `githubrepo` が読めない | 書かれていないものとして続ける | `warn!(catalog_githubrepo_unusable)`・同じ組では 1 回 |
| `descript.txt` が読めない | UUID なし。読み直しでは今の値を保つ | 今の `catalog_descript_unreadable` |
| CNG の失敗 | その対象は UUID なし | `error!(catalog_uuid_hash_failed)` |
| UUID で当たった | 続ける | `info!(uuid_matched)` |

## Testing Strategy

どのテストも一時フォルダか手で組んだ値を使い、ネットワーク・SSP・画面を使わない（9.5）。動くのは Windows だけである（`areka-ghost` は Linux で組み立てられない）。`areka-sylphya` の分だけは Linux でも回せる。

### Unit Tests

| ファイル | 確かめること | 要件 |
|---|---|---|
| `md5_tests` | RFC 1321 の 5 つの値 | 1.1 |
| `uuid_tests` | ukadoc の例の値。4 つの元の優先の順。`uuid_base` の足し方。末尾の `/` の有無で UUID が変わること。`githubrepo` の形の表（末尾の `/`・`.git`・`http://`・`/tree/main`・GitHub 以外・区切り 1 つ）。`uuid_base` だけの対象。base64 の全部 0 と全部 255 | 1.1–1.8, 9.1 |
| `uuid_tests` | 照合: 大小だけが違う値・長さの違う値・GUID は当たらない。同じ UUID が 2 つなら先頭 | 2.3, 2.4, 9.3 |
| `catalog_uuid_tests` | Shift_JIS の日本語の `name`。ゴースト・シェル・バルーンの 3 つの一覧。同じ目録を 2 回読んでも警告は 1 件・値を変えると 2 件目。`name` だけのバルーンで、一覧の UUID と `balloon_descript_names` の UUID が同じ | 1.5, 1.9, 9.1 |
| `key_uuid_tests` | `ghostlist(UUID).name` の `uuid` が元の綴り。`ByName` と正準の文字は小文字のまま。大小だけが違う 2 つの UUID が `uuid` で区別できる。UUID の形でない名前は `uuid` が無し | 7.1, 7.2, 9.3 |
| `shell_balloon_uuid_tests` | 名前が UUID より優先（最上位のシェルの名前との一致を含む）。最上位でない候補が先。当たった記録が 1 件 | 2.2, 2.6, 4.1–4.3, 9.2 |
| `parse_uuid_tests` | `--ghost /…==`・`--ghost=/…==`・`/g /…==`・`--dump-shell /…==` を値として読む。`--install /…==` は今のまま。`--ghost emo2 /o nobootcheck` も今のまま | 3.4, 9.4 |

### Integration Tests

| ファイル | 確かめること | 要件 |
|---|---|---|
| `ghost_uuid_target_tests` | `\![change,ghost]`・`\![call,ghost]`・`\![open,explorer,ghost｜shell｜balloon]`・`descript.txt` の `balloon` のそれぞれで、名前の優先・一致・不一致・同じ UUID の先頭。切り替えと呼び出しでは、kanade へ送る中身が名前で指したときと同じ。`default.balloon.path` は当たらない | 2.1–2.7, 3.1, 3.2, 4.4–4.6, 9.2 |
| `boot_config_uuid_tests` | `--ghost` の一致・不一致・名前の優先。`//` で始まる UUID が絶対パスにならない | 3.3, 3.5, 9.2 |
| `offline_dump_tests`（今のファイルに 1 本） | `--dump-shell` の UUID | 4.6 |
| `other_ghost_uuid_tests` | 名前と UUID の混在と順。同じ UUID の 2 体で、交代モードの表示中と、起きた順の先頭。送り手自身の UUID（ほかにも同じ UUID が居る場合を含む）で送りも失敗も無い。受け付けられない席の失敗の名前がゴースト名。起きていない相手は `notfound` | 5.1–5.5, 9.2 |
| `ghost_session_uuid_tests` | 4 つの名前の値と値なし。`refresh` で席とプロパティの両方が変わる。読めない読み直しで値を保つ | 5.6, 6.1, 6.3–6.5, 9.4 |
| `ghost_session_balloon_props_tests`（今のファイルに足す） | バルーンの 4 つの名前の値と値なし。`craftman` は空の文字のまま | 6.2–6.5 |
| `ghost_uuid_boot_tests` | 本物の起動の後・切り替えの後・`\![reload,descript]` の後・`\![reload,shiori]` の後の値。4 つの名前への書き込みが `name` と同じ仕分けになる | 5.6, 6.6, 6.7, 9.4 |

今のテストは、期待値に欄を足すほかは変えない。名前で当たる結果が変わっていないことを、それで確かめる。

## SSP で測る 4 点（実装の最初のタスク）

下の答えは要件の決定に基づく仮のもので、SSP では確かめていない。最初のタスクで SSP（2.9.35 以降）を測り、結果を `research.md` に書く。違えば、要件・この設計・コードを SSP に合わせる。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | `githubrepo` の形が違うときの `uuid`（末尾の `/`・`.git`・`http://`・`/tree/main`・GitHub 以外） | 末尾の `/` 1 つだけ許し、ほかは書かれていないものとする | `uuid.rs` の `raw_url_from_githubrepo`（要件 1.4・1.5） |
| 2 | インストール済みに同じ UUID が複数あるときの 4 つのタグの選び方。先頭のゴーストが起きているときの `\![call,ghost]` も測る | 並びの先頭。先頭が起きていれば、名前で指したときと同じく断る | `uuid.rs` の `find_by_uuid`（全部同じ違い方なら）。タグごとに違えば `resolve_switch_target`・`find_by_name_or_folder`（要件 2.4） |
| 3 | `uuid_base` だけがあるときの `uuid` | 値なし | `uuid.rs` の `UuidKeys::from_descript`（要件 1.8） |
| 4 | 送り手自身の UUID を `\![raiseother]` に書いたとき。同じ UUID のゴーストが別に起きている場合も測る | 送らず、失敗にもしない | `other_ghost_target.rs` の `resolve` の 4 番目の段（要件 5.4） |

どれも選び方の数行で、型と部品の分け方は変わらない。

## 重なりの約束

実装を始めるときに、`/kiro-validate-design` で今のコードとのずれを確かめ、下の spec が先に着地していないかを見る。2026-12-23 の時点では、どの spec にも `design.md` が無い。

| spec | 重なる所 | 約束 |
|---|---|---|
| `ghost-material-metadata` | `catalog.rs` の `Identity`・`identity()` | こちらが足すのは `uuid_keys` の 1 欄と 1 行だけ。あちらは自分の欄を並べて足し、`uuid_keys` に自分の値を入れない。素材 ID の元に UUID を使うなら `identity.uuid_keys.uuid` を読む。使うかどうかはあちらが決める。実装の時期を重ねない |
| `master-folder-resolve` | `catalog.rs` の `master_descript`・`is_ghost_dir` | こちらは `ghost/master` のパスを新しく組まない。`ghost_uuid_keys` は `master_descript_keys` を通すので、あちらの置き換えがそのまま効く。実装の時期を重ねない |
| `property-catalog-lists` | `key.rs`・一覧の根 | あちらは ID・パス・名前を `Selector::ByName` で引き、外れたら `PathSeg::uuid` を `find_by_uuid` に渡す。`ghostlist`・`balloonlist` の 4 つの名前は `Identity::uuid_keys` から出す。`activeghostlist` は起きているゴーストの値なので、`RunningUuid` から出す（要件 5.6）。後に着地した方がつなぐ（要件 7.3）。`GENERIC_PROP_NAMES` に 4 つを足すかは、D8 の影響を見てあちらか `ukadoc-catalog-refresh` が決める |
| `currentghost-property-others` | `currentghost.` 直下・台帳の行 | こちらは 4 つの名前だけを登録する。あちらは残りの名前を登録し、この 4 つを登録し直さない（同じ形の 2 度目の登録は前の読み手を置き換える）。`currentghost.shelllist` の 4 つは `Identity::uuid_keys` から出す。台帳の行の持ち主はあちらのまま |
| `sstp-receive` | SSTP の宛先・一覧の答え | `ReceiverGhostUUID`・`IfGhost` は席の `RunningUuid::uuid` と比べ、`Get…UUIDList`・`Get…MetaInfoList` は `UuidKeys` から答える。後に着地した方がつなぐ（要件 7.4） |

`double-boot-guard` は `--ghost` の値を引き渡すときに `reads_as_value` を通った後の値を使う。`shell-companion-balloon` は、シェルの `balloon` を `find_balloon_by_name` で引けば UUID も受ける。

## 記録の手順

**ソースに書く正典の URL**: `uuid`・`uuid_base`・`metainfo`・`githubrepo` は正典の写しに無いので、`// ukadoc: <URL>` と書くと網羅の検査が赤になる（`SourceUrlNotInCatalog`）。写しに項目が無い間は `// 正典: <URL>` と書く（前例: `areka-kanade` の `schedule/events.rs` の `OnMoveComplete`）。書くのは `uuid.rs`・`ghost_session_uuid.rs`・`ghost_session_balloon_props.rs` の 3 つにとどめる。

1. 完了のときに `doc/ukadoc-coverage/catalog.toml` を `uuid`・`uuid_base`・`metainfo`・`githubrepo` で引く（今は 0 件）。
2. 在れば、プロパティの 4 行と `descript.txt` の 9 行を台帳に足し、同じ変更でソースの `正典:` を、写しの URL の `ukadoc:` に替える。その後に `ukadoc-survey` の `report` と `report-summary` を走らせ、`doc/ukadoc-coverage/report/` も直す（要件 8.2）。
3. 無ければ、足す 13 行・状態・持ち主と、「行を足す変更で、上の 3 ファイルの `正典:` を `ukadoc:` に替える」ことを `ukadoc-catalog-refresh` の `brief.md` に書く（要件 8.3）。替えないと、`implemented` の行が `ImplementedWithoutEvidence` で赤になる。
4. 互換の記録には、要件 1.4・1.5・1.8・2.4・3.4・4.6・5.4 の決めと、6.3 の答えが `craftman` などの空の文字と違うことを書く（要件 8.4）。測定で変わった所は、変わった後の決めを書く。

## Performance

目録を 1 回読むごとに、項目の数だけ短い文字列の MD5 が増える。ファイルの読み取りは増えない。照合は欄の比較だけである。時間は測っていない。

## 設計の話し合いで決めたこと

2026-12-23 に開発者が 5 件とも推奨案で承認した。

1. `\![reload,shiori]` も「`descript.txt` を読み直したとき」に数え、UUID と 4 つの値を新しくする（要件 5.6・6.6）。席の名前は、この読み直しでは今も書き直されない。この spec では変えない。
2. CNG の MD5 が失敗したら、`error!` を残して UUID なしで続ける（D3）。
3. base64 は自前の関数で書く（D2）。
4. UUID で指した相手が受け付けられない席のとき、失敗のイベントの Reference1 はゴースト名にする。起きていない相手では、書かれた値をそのまま返す。
5. 読めない `githubrepo` の警告は、同じ（フォルダ・値）の組につき、プロセスに 1 回だけ出す（D5）。

## Risks

- **リスク**: `areka-ghost` に初めて `unsafe` と束縛が入る。`unsafe` は `md5.rs` の 1 か所に閉じ、束縛は全体テストの 2 つの段が見張る。
- **リスク**: 名前の引き方はどのゴーストも使う。今の段の後ろにだけ足し、今のテストを残して確かめる。
- **未確認**: 指示書から束縛が作れること、全部の組み立てとテスト、束縛の 2 つの段、ライセンスの段。どれも実装のときに Windows で確かめる。
