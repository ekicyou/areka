# Design Document: zorder-front-back

> 2026-12-23 に作業ブランチのコード（`5f3c761`。`crates/` は `02bfd15` と同じ）を読んで書いた。Linux 上なので、Windows でのビルド・テスト・実機の動きと、SSP の動きは確かめていない。
> パスの `crates/` は省く。行番号は今のコードのもの。調べた経過は `research.md` に在る。この文書は、決めたことだけで読めるように書いた。
> 土台は `zorder-property` を実装した後のコードである。同 spec の設計・タスクは `main` に在るが、まだ実装されていない。この文書の「今」は、その実装の後を指す。同 spec の実装で名前や形が変わったら、「土台の型を変える所」の表から直す。

## Overview

**Purpose**: ゴーストの作者が、一部のキャラクターだけを `front`・`back` で最前面か最背面に置けるようにする。ゴーストの descript.txt に書いた重なり順と窓の組も効くようにする。

**Users**: キャラクターが多いゴーストの作者、シェルの作者、プロパティを使う台本・SHIORI・MCP の利用者。

**Impact**: 重なり順の台帳が持つ設定を、「組の一覧」から「組の一覧か、前後の指定のどちらか 1 つ」に変える。descript の値は、シェルとゴーストのどちらから来たかと一緒に運ぶ。窓を保つ wintf の仕組みは変えない。

### Goals

- タグ・descript・プロパティの 3 つの入口が、前後の形を同じ関数で読み、同じ台帳の操作へ渡す。
- 組と前後の指定が同時に効かないことを、型で守る。
- SSP で測った結果が仮の決めと違っても、直す関数が 1 つで済む。

### Non-Goals

- 数字の形と明示の形の、読み方・断り方・補い方を変えること。
- 数字の形の並べ方を変えること。「数字の形も直すと決まったとき」の章に書いた条件がそろったときだけ行う。
- 描画、窓の位置と大きさ、wintf の変更。例外は、3 スコープの実窓で並びが保てないと分かり、開発者が直すと決めた場合の、並べ直しの後押しだけである（決めたこと 12）。
- ゴーストの descript.txt の、`seriko.zorder`・`seriko.sticky-window` のほかのキー。

## Boundary Commitments

### This Spec Owns

- `front`・`back` の語の読みと、断る条件。
- 前後の指定の持ち方（descript の分・台本の分・合わせ方）と、組との切り替え。
- 前後の指定での窓の並べ方。バルーンの置き方は `place_front_back` の 1 か所に置く。
- プロパティ `currentghost.seriko.zorder` の、前後の形の読み書き。
- `seriko.zorder`・`seriko.sticky-window` を、シェルとゴーストのどちらから採るかと、その出所の型。
- 条件がそろったときの、数字の形の並べ方。

### Out of Boundary

- `ChainPlan` を窓へ当てる処理（`wintf/src/ecs/window/zorder_chain*.rs`）。
- 錠の決まり・速い住み場所・値の誤りの答え（`zorder-property` が決めた）。
- `currentghost.seriko.sticky-window` の読み（`currentghost-property-others`）。
- 重なり順の分岐の対応表の作り直し（`zorder-chain-residue` の B-1・B-2）。

### Allowed Dependencies

- crate の向きは今のまま: `areka` → `areka-session` → `areka-runtime` → `areka-placement` → `wintf`。
- `areka-placement` の中の向き: `zorder_front_back` ← `zorder_group_ledger` ← `zorder_property_value`・`zorder_chain_compose`。逆向きに引かない。
- `zorder_front_back`・`zorder_group_ledger`・`zorder_property_value` は記録を出さず、World にも触らない。記録は `areka-runtime` の `zorder_apply`・`zorder_descript` が、wintf の `log_group_applied`・`log_group_rejected` で出す。
- 新しい外部の crate は足さない。

### Revalidation Triggers

- `ZOrderSetting`・`ZOrderSpec`・`parse_zorder_tokens` の形を変えるとき（`check-script-arg-checks` が呼ぶ）。
- `DescriptValue` の形と、値を採る順を変えるとき（`config-parse-diagnostics` がキーを登録する）。
- `StickyGroupLedger` の置き場を変えるとき（`currentghost-property-others` が読む）。
- `place_front_back` の並びを変えるとき（要件 1.5、互換の記録、実窓のテスト）。

## Windows で測る値と、外れたら直す所

最初のタスクで測る。どれが外れても骨組みは変わらない。外れたときは、開発者の決めを得て要件を直してから進む（要件 9.2）。

### SSP で測ること

SSP 2.9.35 以降で、キャラクターが 3 人以上のゴーストを使い、全部のバルーンを出した状態で測る。窓の重なりだけでは決めない。各窓の持ち主（`GWLP_HWNDPARENT`）も読み、手前の窓から持ち主を順にたどって並びを決める。SSP は、持ち主を張り替えても重なりがすぐには変わらないことがある。測る前に `\![reset,zorder]` を実行する。

| # | 送る物 | 読む物 | 仮の答え | 外れたら直す所 |
|---|---|---|---|---|
| 1a | `\![set,zorder,front,1]` | 窓の並びと持ち主 | 全部のバルーンが、どのキャラクターよりも手前。バルーンどうしはキャラクターと同じ順 | `place_front_back`（`zorder_chain_compose.rs`）。スコープごとのかたまりなら、2 回の繰り返しを 1 回にする。要件 1.5 |
| 1b | `\![set,zorder,1,0]` | 同じ | 分からない | 全部のバルーンが手前なら、「数字の形も直すと決まったとき」の章を始めるかを開発者に聞く |
| 2a | descript が `front,0` のシェルで `\![set,zorder,front,1]` | プロパティ | `front,0,1` | descript の分が消えるなら、`ZOrderGroupLedger::apply_tag` の「前後の指定に前後の形のタグ」の腕で `D` を `pending_base` へ移す。並びが違うなら `FrontBackSides::overlaid`。要件 4.2 |
| 2b | 続けて `\![reset,zorder]` | プロパティ | `front,0` | `reset_to_descript`。要件 4.3 |
| 2c | もう一度 `front,1` を実行し、descript が `front,2` のシェルへ替える | プロパティ | `front,2,1` | `rebase_descript`。要件 4.5・4.6 |
| 2d | 台本で `front,1` を実行した後、descript が `0,2` のシェルへ替える。続けて `\![reset,zorder]` | プロパティ | `front,1`、続けて `0,2` | `rebase_descript` の、`S` が在って新しい値が組の場合。要件 4.6 |
| 3 | ゴーストの側が `front,0`。シェルの側を、無し・空・読めない値にして起動 | プロパティ | `front,0`・値なし・値なし | `shell_or_ghost`（`config.rs`）。空のときにゴーストの値を使うなら、採る条件を 1 つ足す。読めないときも使うなら、`DescriptValue` に「次に試す値」の欄を足し、`zorder_descript.rs` と `sticky_group_ledger.rs` の断った枝で使う。要件 7.3 |
| 4a | `\![set,zorder,1,0,front,2]` | プロパティ | 変わらない | `classify_form`（`zorder_group_ledger.rs`）。要件 3.3 |
| 4b | `\![set,zorder,front,0,0]` | プロパティ | `front,0` | 断るなら `parse_zorder_tokens` の前後の形の枝に `DuplicateElement` を足す。要件 2.9 |
| 4c | `0,1;front,2;3,4` の書き込み | プロパティ | `3,4` | `parse_zorder_value` の手順 5。要件 6.4 |

### areka の実窓で測ること

wintf の適用は 2 スコープまでの実窓のテストしか無い。3 スコープ・6 枚で次の 2 つを見る。並べ方の関数ができた直後に、実窓のテストとして行う。

| 測る物 | 仮の答え | 外れたら |
|---|---|---|
| `b1,b0,b2,s1,s0,s2` の並びと、全部の解除の後の戻りが、1 回の並べ直しで着くか | 着く。どの窓も持ち主は 1 枚で、分かれ道の無い一直線になる | wintf の後押しの形を変える必要がある。止めて、測った結果を開発者に示す。直すと決まれば、本 spec が wintf を直す。足すタスクは 2〜3 個（後押しの直し・wintf のテスト・実窓での確かめ直し）の見込みである |
| 鎖の途中の 2 か所へ新しい窓が入るとき、ハンドルを待つ間に利用者が窓を押した場合の並び | 次のフレームで指定の並びへ戻る | 同じ |

## Architecture

### 今の作りと、変える理由

- 台帳は `groups: Vec<ZOrderGroup>` だけを持ち、操作は「足す・重なりは断る」である。前後の形の「末尾へ足す・位置を移す・形を切り替える」を表せない。
- `compose_chain` は、指定の無いスコープを必ず最後に置く（`areka-placement/src/zorder_chain_compose.rs:144-160`）。最背面側を置く場所が無い。
- 毎フレーム、窓の一覧を引き直して鎖を組む（`areka-runtime/src/frame/zorder_drain.rs:148-158`）。「それ以外」を台帳に入れず、鎖を組む時に求めれば、後から出た窓も自然に入る（要件 1.8・1.9）。
- descript の値は `build_placement_config_layered`（`areka-placement/src/config.rs:139-162`）の 1 か所で決まり、そこにはゴーストの値も届いている。

### 選んだ形

台帳の中の設定を、組の一覧と前後の指定の列挙にする。前後の指定は、descript の分 `D` と台本の分 `S` を別々に持ち、読むときに合わせる。

```mermaid
stateDiagram-v2
    Groups: 組の一覧 0本を含む
    FrontBack: 前後の指定 D と S
    [*] --> Groups
    Groups --> Groups: 組のタグ
    Groups --> FrontBack: 前後の形のタグ
    FrontBack --> FrontBack: 前後の形のタグ
    FrontBack --> Groups: 組のタグ
    Groups --> FrontBack: 解除で待っていた前後の指定が戻る
    FrontBack --> Groups: 解除で待っていた組が戻る
```

シェルの切り替えとプロパティの書き込みも、どちらへも移る。全部の場合は「台帳の操作の表」に書いた。

| 見た点 | `D` と `S` を持つ（採用） | 前後の指定を別の台帳にする | 合わせた後の並びだけを持つ |
|---|---|---|---|
| 組と同時に効かないこと | 型で守れる | 全部の操作で両方を触る | 型で守れる |
| 解除 | `S` を空にする | 同じ | descript の原文から作り直す |
| シェルの切り替え | `D` を替える | 同じ | 台本の履歴を当て直す |

**合わせる式**。前後の形の全部の合成は、次の 1 つの式で済む。

```
重ねる(下, 上) = 側ごとに、下から「上に在るスコープ」を除いた残り ＋ 上のその側
今の並び           = 重ねる(D, S)
タグ T の後の台本の分 = 重ねる(S, T)
```

1 つのスコープの最後の位置は、最後に指定された所だけで決まる。そのため、順に当てた結果と式の結果は同じになる（`research.md` 4 章で 20 万通りを比べた）。`T` も、左から順に当てて同じ型にまとめておく。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全部 | 新しい依存なし |
| 窓の重なり | wintf の `ChainPlan` | 並びを窓へ当てる | 変更なし |

## File Structure Plan

### 新しいファイル

```
crates/
├── areka-placement/src/
│   ├── zorder_front_back.rs                    # 側の並び FrontBackSides と前後の指定 ZOrderFrontBack（純粋・約 150 行）
│   ├── zorder_front_back_tests.rs              # 足す・移す・重ねる式・字面のテスト
│   ├── zorder_group_ledger_front_back_tests.rs # 前後の形の語の読みと、台帳の操作の表のテスト
│   ├── zorder_chain_front_back_tests.rs        # 前後の指定から組む鎖のテスト（窓なし）
│   ├── zorder_chain_front_back_order_tests.rs  # 3 スコープ・6 枚の実窓のテスト
│   └── zorder_property_value_front_back_tests.rs # 値の読み・書式・往復のテスト
├── areka-runtime/src/
│   ├── zorder_apply_front_back_tests.rs        # タグと値を当てたときの記録、同じ値で公開しないことのテスト
│   ├── zorder_share_front_back_tests.rs         # 同じ指定のくり返しと、後から出た窓のテスト（毎フレームの相）
│   └── frame/zorder_descript_front_back_tests.rs # descript の前後の形・切り替え・出所の記録のテスト
└── areka/src/
    ├── session_tests/zorder_front_back_property_boot_tests.rs # プロパティ・タグ・解除・SHIORI の読み直しの結合テスト
    └── session_tests/zorder_ghost_descript_boot_tests.rs # ゴーストの側の 2 つのキーを通す、起動とシェルの切り替えの結合テスト
```

テストを既存のファイルに足さないのは、近いファイルが 600〜720 行あり、1 ファイル 1,000 行の上限に近づくためである。

### 変えるファイル（本番）

| ファイル（今の行数） | 変えること |
|---|---|
| `areka-placement/src/zorder_group_ledger.rs`（729・土台の後 約 810） | `ZOrderSpec`・`ZOrderSetting`・`TagApplied` を足す。語の読みと 5 つの操作を広げる。断る理由を 2 つ足す（+100 行・計 約 910 の見込み）。950 行を超えたら、`interpret_token`・`classify_form`・`parse_zorder_tokens` を新しいファイル `zorder_tokens.rs` へ出し、名簿に足す |
| `areka-placement/src/zorder_chain_compose.rs`（257） | `compose_front_back_chain`・`place_front_back` を足し、隣どうしをつなぐ処理を `link_chain` に出して共有する（+80 行） |
| `areka-placement/src/zorder_property_value.rs`（土台の後 約 180） | 値の読みを `ZOrderSetting` で返す。書式を広げる（+70 行） |
| `areka-placement/src/config.rs`（727） | `DescriptOrigin`・`DescriptValue`・`shell_or_ghost`。説明（4・109・115〜119・156 行目）を直す（+45 行。テストを含む） |
| `areka-placement/src/sticky_group_ledger.rs`（331） | 3 つの関数が `Option<&DescriptValue>` を受ける。空の値も断りとして記録する。`source` にゴーストの語を足す |
| `areka-placement/src/lib.rs`（662）・`seat_windows.rs`（261） | 搬送の欄の型と、モジュールの宣言 |
| `areka-placement/src/test_support.rs` | テスト用の `shell_value`・`seed_shell_sticky` |
| `areka-session/src/ghost_session.rs`（763） | `StartupDescriptValues::zorder_raw` の型と、渡す 2 行（287・674 行目） |
| `areka-runtime/src/lib.rs`（787） | `prepare_runtime` の引数 `zorder_descript` の型 |
| `areka-runtime/src/zorder_apply.rs`（土台の後 約 270） | `ZOrderSpec` を `apply_tag` へ渡す。記録の本文に前後の形の欄を足す（+80 行） |
| `areka-runtime/src/frame/zorder_descript.rs`（126） | 値と出所を受ける。前後の形を渡し、記録する（+40 行） |
| `areka-runtime/src/frame/zorder_drain.rs`（372・土台の後は減る） | `compose_plan` が設定の種類で組み方を選ぶ |
| `areka-runtime/src/frame/wiring.rs`（451）・`frame/switch.rs`（937） | 渡す値の型だけ。`switch.rs` は 751・754 行目の `as_deref()` を `as_ref()` に替え、行を増やさない |

`ZOrderShare`・`ZOrderPropertyHome`・`ZOrderCueSink`・`KEY_TABLE`・`areka-ghost`・`areka-sylphya`・MCP の本番コードは変えない。

### 直すテスト

- **固定する中身が変わる物**: `config.rs:698-705` の `seam_fields_absent_and_shell_only`（ゴーストの値を使うことと、シェルが勝つことに替える）。土台の `zorder_property_value_tests.rs` の `front,0,1`（受けた結果に替える）。`sticky_group_ledger_tests.rs:160` と `sticky_group_ledger_world_tests.rs:199`（空の値は断りとして記録される）。
- **戻り値と引数の形を合わせる物**: `parse_zorder_tokens`・`try_add_tag_group`・`compose_chain` を呼ぶテスト。`zorder_test_support.rs` の `expect_accept`・`accept`・`expect_added`・`tag_group` が形の違いを吸収し、期待する値は変えない。直に呼ぶのは `zorder_chain_*_tests.rs` の 3 本、`areka` の `runtime_tests/frame/switch_stay_on_top_tests.rs`・`runtime_tests/frame_stay_on_top_lifecycle_tests.rs`、`frame/zorder_descript_tests.rs` である。
- **`refused_scopes` を読む物**: `zorder_group_ledger_rebase_tests.rs` の 4 か所を `refused` に替える。
- **`seed_sticky_descript` を呼ぶ物**: 29 ファイルの約 50 か所。`Some("0,1")` をそのまま渡せる `test_support::seed_shell_sticky` に名前だけを替える。
- **値の型が変わる物**: `placement_prepare_tests.rs:612-667`、`persist_osuwari_tests.rs:580`、`frame_display_scaling_boot_test_support.rs:349`。`zorder_raw: None` と書いた所（`areka`・`areka-session` の 8 ファイル）は変わらない。
- **字面を探す物**: `areka/src/runtime_tests/zorder_wiring_tests.rs:96` の `zorder_raw.as_deref()` と、`areka-runtime/src/zorder_wiring_tests.rs:321` の `zorder_descript: Option<&str>`。
- **`as_deref()` で値を比べる物**: `config.rs:694-695` の `seam_fields_raw_transcription`。
- **descript を当てる関数を直に呼ぶ物**: `areka-runtime/src/frame/zorder_drain_written_order_tests.rs`。
- **ファイルの名簿**: `areka-placement/src/spawn_zorder_pair_deferred_tests.rs:76-81` に `src/zorder_front_back.rs` を足す。`areka-runtime` の側は本番ファイルが増えないので変わらない。
- **分岐の対応表**: `areka/src/placement_tests/zorder_group_branch_coverage_tests.rs`・`zorder_inversion_branch_coverage_tests.rs` には前後の形の分岐を足さない。表の作りを直すのは `zorder-chain-residue` で、同じファイルを 2 つの spec が触ることになるためである。前後の形の分岐は、新しいテストが操作の表の全部の行を見ることで覆う。

テストの名前と説明に、spec の名前と要件の番号を書かない。

### 変える文書

| ファイル | 変えること |
|---|---|
| `doc/compat-architecture.md` 238・244・249・384 行目 | 指定の出所に、ゴーストの descript.txt を足す |
| 同 239・240・241・245 行目 | 前後の指定では、指定の無いスコープが間に入ること、組の登記の順が無いこと、組の結び目を外すのが明示の形だけでないことを足す |
| 同 247 行目 | 前後の形も、複数行のうち最後の 1 行だけを読むと足す |
| 同 256 行目 | 土台が書き換えた後の行を、前後の形も読み書きできる内容へ改める |
| 同 153・158 行目 | `seriko.sticky-window` の出所にゴーストを足す。空の値も記録すると書く |
| 同 8 節に足す行 | 下の「互換の記録に足す行」 |
| `doc/ukadoc-coverage/ledger/property.toml` | `currentghost.seriko.zorder` の `status` を `implemented` に替え、注記を書き直す。正典の URL の行は、土台が `fast_home_entry` に置いた物を使う |
| `doc/ukadoc-coverage/ledger/sakura-script.toml:3434-3447`・`assets.toml` の `seriko.zorder`（5928 行目）と `seriko.sticky-window`（5892 行目） | 注記に、前後の形・SSP 2.9.35・ゴーストの側の値を足す。`seriko.zorder` の注記に残る `RuntimeWiring::seed_zorder_descript_base` は土台が消す名前なので直す |
| `doc/ukadoc-coverage/report/property.md`・`summary.md` | `cargo run -p ukadoc-survey` の `report` と `report-summary` で作り直す |
| `doc/ukadoc-coverage/linkage.md:1606` | `currentghost.seriko.zorder` の状態の写し `degraded` を `implemented` にする |
| `doc/ssp-mcp/areka-tools.md` | 土台が前後の形を断ると書いていれば直す。値の誤りの理由の例に、足した 2 つの語を加える |

**互換の記録に足す行**

1. 前後の形を受けることと、正典が黙っている点の決め（要件の「決めたこと」1・2・4〜7）と理由。
2. ゴーストの側の 2 つのキーを使うことと、動きが変わる条件。
   - 並び方が変わるのは、ゴーストの descript.txt に `seriko.zorder` が在り、着ているシェルの descript.txt にそのキーが無いゴーストである。値が採れれば、起動の直後から書かれた順に固定される。
   - 動き方が変わるのは、ゴーストの descript.txt に `seriko.sticky-window` が在り、着ているシェルの descript.txt にそのキーが無いゴーストである。組の 1 つの窓をドラッグするか `\![move]` で動かすと、相手の窓も動く。
   - シェルの側にキーが在れば、値が空でも読めなくても、ゴーストの側は使わない。
   - ゴーストの descript.txt は、シェルの切り替えと読み直しのたびに読み直す。
3. 本 spec が覆した、完了した spec の決め。完了した spec の文書は直さない。
   - `areka-P0-scope-zorder-pinning` 要件 3.2・5.5（使用済みのスコープを断る）: 前後の形が関わるときは、移すか切り替える。
   - 同 要件 15.1（指定の無いスコープは全部の組の後ろ）: 前後の指定では、最前面側と最背面側の間に置く。
   - 同 要件 6.3 と `areka-P0-ghost-window-zorder` 要件 1（バルーンは自分のキャラクターのすぐ手前）: 前後の指定が効いている間は、全部のバルーンを先に並べる。
   - `stay-on-top-directives` 要件 5.1・5.2: 組と前後の形が食い違うときも、descript の指定を待たせる。
   - `zorder-property` 要件 3.1・3.4・3.5・4.2: 前後の形を受け、1 つのスコープでも採り、同じスコープは後の位置へ移し、形が替われば前の指定を捨てる。
4. SSP で測った版と結果、数字の形が SSP と違うかどうかと、直すかどうかの決め（要件 9.3）。

## System Flows

### タグ・descript・値が台帳へ届くまで

```mermaid
graph TB
    Tag[タグの引数]
    ShellTxt[シェルの値]
    GhostTxt[ゴーストの値]
    Pick[shell_or_ghost 値と出所]
    Prop[プロパティの値]
    Parse[parse_zorder_tokens]
    Value[parse_zorder_value]
    Ledger[ZOrderGroupLedger 設定と待っている指定]
    Groups[compose_chain]
    FrontBack[compose_front_back_chain]
    Plan[ChainPlan]

    Tag --> Parse
    ShellTxt --> Pick
    GhostTxt --> Pick
    Pick --> Parse
    Prop --> Value
    Value -->|組ごと| Parse
    Parse --> Ledger
    Value -->|置き換え| Ledger
    Ledger -->|組の一覧| Groups
    Ledger -->|前後の指定| FrontBack
    Groups --> Plan
    FrontBack --> Plan
```

語の読みの入口は `parse_zorder_tokens` の 1 つだけである。`check_script` が後から引数を診るようになっても、同じ関数を呼ぶので答えが割れない。

### 台帳の操作の表

`D` は descript の分、`S` は台本の分、`P` は待っている descript の指定（`pending_base`）である。「組」の列の「土台のまま」は、`zorder-property` の設計のとおりに動くことを指す。

| 起きること | 組が 0 本 | 組が 1 本以上 | 前後の指定 |
|---|---|---|---|
| 組のタグ | 組を足す。`P` はそのまま | 土台のまま（重なれば断る） | `D` が在れば `P` へ移す。`S` を捨て、タグの組だけにする |
| 前後の形のタグ `T` | `D` は空、`S` は `T`。`P` はそのまま | descript の組が在れば `P` へ移す。台本の組を捨てる。`D` は空、`S` は `T` | `S` を `重ねる(S, T)` にする |
| `\![reset,zorder]` | `P` が在れば効かせる | 台本の組を外す。descript の組が無く、`P` が在れば効かせる | `S` を空にする。`D` が無く、`P` が在れば効かせる。どちらも無ければ組 0 本へ戻る |
| シェルの切り替え・値なし（断られた値を含む） | `P` を捨てる | `P` と descript の組を捨て、台本の組を残す | `P` と `D` を捨てる。`S` が空なら組 0 本へ戻る |
| 同・新しい値が組 | `P` を捨て、descript の組にする | 台本の組が無ければ descript の組にする。在れば土台のまま（重なれば `P` へ置く） | `P` と `D` を捨てる。`S` が空なら descript の組にする。在れば新しい値を `P` へ置き、`S` だけを効かせる |
| 同・新しい値が前後の形 | `P` を捨て、`D` にする | `P` と descript の組を捨てる。台本の組が無ければ `D` にする。在れば新しい値を `P` へ置き、台本の組だけを効かせる | `P` を捨て、`D` を新しい値にする。`S` は残す |
| 書き込み・組の値（空文字列を含む） | 値で置き換える。`P` はそのまま | 土台のまま | `D` が在れば `P` へ移す。値の組だけにする |
| 書き込み・前後の形の値 `T` | `D` は空、`S` は `T`。`P` はそのまま | descript の組が在れば `P` へ移す。`D` は空、`S` は `T` | `D` が在れば `P` へ移す。`D` は空、`S` は `T` |
| 起動で descript を据える | 値の形に合わせて、descript の組か `D` にする | 起きない | 起きない |
| 断られた指定 | 何も変えない | 何も変えない | 何も変えない |

シェルの切り替えは、どの場合も、前の `P` と効いている descript の指定（descript の組か `D`）を先に外す。効かせられない新しい値だけが、新しい `P` になる。

守る条件は次の 4 つ。

1. 効いている descript の指定（descript の組か、空でない `D`）と `P` は、同時に在らない。`P` へ移すのは、descript の指定が効いているときだけなので、上書きは起きない。
2. 前後の指定では、`D` と `S` の少なくとも片方が空でない。両方が空になる操作は、組 0 本へ戻す。
3. `D`・`S` のそれぞれの中で、1 つのスコープは 1 回だけ出る。`D` と `S` の間では重なってよい。
4. 断りは台帳を触る前に決まる。前後の形のタグは、読めれば必ず当たる。

**気を付ける場合**

| 場合 | 結果 | 理由 |
|---|---|---|
| descript が `front,0`、タグが `back,0` | 読む値は `back,0`。`\![reset,zorder]` で `front,0` へ戻る | `D` は `front,0` のまま残り、合わせると見えないだけである |
| 上の後に、descript が `front,0,2` のシェルへ替える | `front,2;back,0` | 新しい `D` から、`S` に在る 0 を除く |
| descript が `front,0`、タグが `front,1`。続けて、descript が組 `0,2` のシェルへ替える | `front,1`。`\![reset,zorder]` で組 `0,2` が効く | 前のシェルの `front,0` は切り替えで外れる。残すと、解除で前のシェルの指定へ戻ってしまう |
| descript が組 `0,1`。タグ `front,2` の後にタグ `1,3` | 効くのは組 `1,3` だけ。1 は空いている。`P` は `0,1` のまま | 1 回目の切り替えで descript の組を `P` へ移した。2 回目では `D` が空なので `P` を触らない |
| descript が `front,0`。タグ `1,2`、続けてタグ `front,3` | `front,3`。`front,0` は戻らない | 待っている `P` は、形が戻っても効かせない（要件 2.7） |
| `P` が在る間に空文字列を書き、続けてタグ `front,1` | `front,1`。`\![reset,zorder]` で `P` が効く | 空文字列は組 0 本の状態と同じに扱う |
| `P` が在る間に、値の無いシェルへ替え、続けて `\![reset,zorder]` | 指定なしになる | 前のシェルの指定は `P` ごと捨てた |
| 前後の指定が効いている間に、読めない組のタグ | 前後の指定のまま | 断りは切り替えより先に決まる（要件 3.5） |
| 読んだ値をそのまま書き戻す | 並びも読む値も同じ。鎖の公開は起きない | 番号を変えないので、組んだ計画が前と同じになる |

### 同じ指定をくり返したとき

`publish_chain_plan`（`zorder_chain_compose.rs:214-230`）は、計画が前と同じなら公開しない。計画の中身は、窓の並び・つなぎ・区間の番号・窓が無い要素である。

- 前後の指定の番号は、組から前後の指定へ替わった時に 1 つ配り、前後の指定である間は変えない。足す・移す・解除・シェルの切り替え・書き込みのどれでも同じ番号を使う。
- そのため、並びが変わらない指定（同じタグのくり返し、書き戻し）では計画が等しく、公開も窓への操作も起きない。
- 前後の指定から組へ替わり、また前後の指定になったときは、新しい番号を配る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2, 1.4 | 最前面・最背面・続けて書く | `parse_zorder_tokens`・`compose_front_back_chain` | `FrontBackSides` | 台帳へ届くまで |
| 1.3, 1.9 | それ以外は間・後から出た窓 | `compose_front_back_chain` | 毎フレーム組み直す | — |
| 1.5 | 全部のバルーンが手前 | `place_front_back` | — | — |
| 1.6 | 大小文字・空白 | `interpret_token` | — | — |
| 1.7 | 上限なし・実行したスコープによらない | `parse_zorder_tokens` | 受け口は変更なし | — |
| 1.8 | 窓が無いスコープ | `FrontBackSides`・`compose_front_back_chain` | `absent` | — |
| 2.1, 2.2, 2.3 | 足す・移す・反対の側 | `FrontBackSides::overlaid`・`apply_tag` | 重ねる式 | 操作の表 |
| 2.4, 2.5, 2.6, 2.7 | 形の切り替え | `apply_tag`・`pending_base` | `TagApplied` | 操作の表 |
| 2.8 | 外した物の記録 | `zorder_apply` | `action=switch` | — |
| 2.9 | 左から当てる | `FrontBackSides::place` | — | — |
| 2.10 | 終わるまで・持ち越さない | `ZOrderShare`（変更なし） | — | — |
| 3.1 | スコープ ID の無い側 | `parse_zorder_tokens` | `SideWithoutScope` | — |
| 3.2, 3.3 | 窓の要素・前に書いた要素 | `classify_form` | `ModeMixed` | — |
| 3.4 | 読めない要素 | `parse_zorder_tokens` | `UnparsableToken` | — |
| 3.5, 3.6 | 断ったら変えない・記録 | `apply_directive` | `log_group_rejected` | 操作の表 |
| 3.7 | `check_script` | `parse_zorder_tokens` を共有する | 「次の棚卸へ渡すこと」 | — |
| 4.1, 4.10 | descript の前後の形・断り | `apply_descript_base`・`apply_descript_rebase` | — | — |
| 4.2 | descript の分にタグを足す | `ZOrderFrontBack::merged` | 重ねる式 | 操作の表 |
| 4.3, 4.4 | 解除 | `reset_to_descript` | — | 操作の表 |
| 4.5, 4.6, 4.7 | シェルの切り替え | `rebase_descript` | `RebaseOutcome` | 操作の表 |
| 4.8 | 効かせなかった理由 | `apply_descript_rebase` | `OtherFormKept` | — |
| 4.9 | SHIORI だけの読み直し | `ZOrderShare`（変更なし） | — | — |
| 5.1, 5.2, 5.3, 5.4, 5.5, 5.6 | 前後の形を読む | `format_zorder_value` | `FrontBackSides::to_text` | — |
| 5.7 | 組と設定なしは変えない | `format_zorder_value` | 土台の書式の表 | — |
| 6.1, 6.11 | 置き換え・台本の分 | `replace_all` | — | 操作の表 |
| 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.8, 6.12 | 値の読み | `parse_zorder_value` | 読みの順と例の表 | — |
| 6.9 | 書き戻し | `format_zorder_value`・`parse_zorder_value` | 往復の約束 | 同じ指定をくり返したとき |
| 6.10 | 記録と答え | `apply_property_value`（形は変更なし） | `PropertyGroupIgnored` | — |
| 7.1, 7.2, 7.3 | どちらの値を使うか | `shell_or_ghost` | `DescriptValue` | 台帳へ届くまで |
| 7.4 | シェルの切り替え・読めないとき | `finish_shell`・`load_descript_source_for_shell`（変更なし） | — | — |
| 7.5 | 同じ読み方 | `apply_descript_base`・`apply_descript_rebase` | — | — |
| 7.6 | 出所の記録（重なり順） | `zorder_descript` | `Ghost:` | — |
| 7.7, 7.11 | 読むキーとして扱う | 今は報告が無い | 「次の棚卸へ渡すこと」 | — |
| 7.8 | ゴーストの側の窓の組 | `seed_sticky_descript`・`replace_sticky_descript` | — | — |
| 7.9 | 出所の記録（窓の組） | `warn_rejected` | `source` 欄 | — |
| 7.10 | 同じ帳簿 | `StickyGroupLedger` | `groups()` | — |
| 7.12 | ほかのキーは変えない | `shell_or_ghost` を 2 つのキーだけに使う | — | — |
| 8.1 | 前後の形が無いとき | 組の腕は土台のまま | — | 操作の表 |
| 8.2 | 外れたときの戻り | wintf（変更なし） | 実窓のテスト | — |
| 8.3, 8.4, 8.5, 8.6 | 並びを保つ・ほかへ及ばない | wintf・席ごとの鎖（変更なし） | — | — |
| 9.1, 9.2 | 先に測る | 「Windows で測る値と、外れたら直す所」 | — | — |
| 9.3 | 数字の形の直し | 「数字の形も直すと決まったとき」 | — | — |
| 9.4, 9.5 | 互換の記録・調査台帳 | 「変える文書」 | — | — |
| 9.6, 9.7 | テスト | 「直すテスト」「Testing Strategy」 | — | — |
| 9.8 | 実機 | 「Testing Strategy」の実機 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| `zorder_front_back` | placement | 側の並びと合わせ方 | 1, 2, 4 | — | State |
| `ZOrderGroupLedger`（拡張） | placement | 語の読み・設定の切り替え | 1, 2, 3, 4, 6 | `zorder_front_back`（P0） | State, Service |
| `zorder_chain_compose`（拡張） | placement | 前後の指定の並べ方 | 1, 8 | 台帳・wintf の `ChainPlan`（P0） | Service |
| `zorder_property_value`（拡張） | placement | 値の読みと書式 | 5, 6 | 台帳（P0） | Service |
| `DescriptValue`・`shell_or_ghost` | placement | 値と出所 | 7 | — | Service |
| `StickyGroupLedger`（拡張） | placement | ゴーストの値の組 | 7 | `DescriptValue`（P0） | State |
| `zorder_apply`・`zorder_descript`・`zorder_drain`（拡張） | runtime | 台帳へ当てて記録し、鎖を組む | 2, 3, 4, 7 | placement（P0） | Service |

### 土台の型を変える所

| `zorder-property` の物 | 本 spec の後 |
|---|---|
| `WrittenForm` | 変えない。同 spec は 3 つ目の形を見込んでいたが、前後の指定は組ではないので足さない |
| `ZOrderGroupSpec`・`ZOrderGroup` | 変えない |
| `parse_zorder_tokens` の戻り値 | `(Vec<GroupElement>, Vec<Normalization>)` → `(ZOrderSpec, Vec<Normalization>)`。`ZOrderGroupSpec::from_parsed` は中で呼ぶ |
| `try_add_tag_group(ZOrderGroupSpec) -> Result<u32, _>` | `apply_tag(ZOrderSpec) -> Result<TagApplied, _>` に替える。古い名前は残さない |
| `set_descript_base`・`rebase_descript` の引数 | `Option<ZOrderGroupSpec>` → `Option<ZOrderSpec>` |
| `replace_all(Vec<ZOrderGroupSpec>)` | `replace_all(ZOrderSetting)` |
| `pending_base: Option<ZOrderGroupSpec>` | `Option<ZOrderSpec>` |
| `RebaseOutcome::refused_scopes: Vec<u32>` | `refused: Option<ZOrderReject>` |
| `ZOrderValue::groups` | `setting: ZOrderSetting` |
| `format_zorder_value(&[ZOrderGroup])` | `format_zorder_value(&ZOrderSetting)` |
| `apply_directive`・`apply_property_value`・`ZOrderShare`・`run_zorder_drain_phase` の形 | 変えない |

### areka-placement

#### zorder_front_back

```rust
/// 前後の形の側。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZOrderSide { Front, Back }

impl ZOrderSide {
    /// `front`・`back`。
    pub fn as_str(self) -> &'static str;
}

/// 最前面側と最背面側のスコープの並び。どちらも手前から順。1 つのスコープは全体で 1 回だけ出る。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrontBackSides { /* front: Vec<u32>, back: Vec<u32>（非公開） */ }

impl FrontBackSides {
    /// 今の位置から外し、`side` の末尾へ置く。
    pub fn place(&mut self, side: ZOrderSide, scope: u32);
    /// `later` を後から当てた並び。
    pub fn overlaid(&self, later: &FrontBackSides) -> FrontBackSides;
    pub fn front(&self) -> &[u32];
    pub fn back(&self) -> &[u32];
    pub fn is_empty(&self) -> bool;
    /// `front,0,1;back,3`。片方だけならその分だけ。両方が空なら `None`。
    pub fn to_text(&self) -> Option<String>;
}

/// 効いている前後の指定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZOrderFrontBack {
    pub id: u32,
    pub descript: FrontBackSides,
    pub script: FrontBackSides,
}

impl ZOrderFrontBack {
    /// descript の分に台本の分を重ねた、今の並び。
    pub fn merged(&self) -> FrontBackSides;
}
```

- 欄を非公開にするのは、1 つのスコープが 2 か所に出る値を外から作れないようにするためである。
- `merged` は毎フレーム作る。スコープの数だけの小さな列 2 本で、今の鎖の組み立てと同じ手間である。

#### ZOrderGroupLedger の拡張

```rust
/// 指定 1 つの中身（番号と出所が付く前）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZOrderSpec {
    Group(ZOrderGroupSpec),
    /// どちらかの側に必ずスコープが在る。
    FrontBack(FrontBackSides),
}

/// 今の設定。組と前後の指定は同時に効かない。既定は組 0 本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZOrderSetting {
    Groups(Vec<ZOrderGroup>),
    FrontBack(ZOrderFrontBack),
}

impl ZOrderSetting {
    /// descript の組か、空でない descript の分を含むか。
    pub fn has_descript(&self) -> bool;
}

/// タグを当てた結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagApplied {
    pub id: u32,
    /// 形が替わって外した設定。外す物が無ければ `None`。
    pub dropped: Option<ZOrderSetting>,
}

pub fn parse_zorder_tokens(
    tokens: &[&str],
) -> Result<(ZOrderSpec, Vec<Normalization>), ZOrderReject>;

impl ZOrderGroupLedger {
    pub fn apply_tag(&mut self, spec: ZOrderSpec) -> Result<TagApplied, ZOrderReject>;
    pub fn set_descript_base(&mut self, spec: Option<ZOrderSpec>);
    pub fn reset_to_descript(&mut self);
    pub fn rebase_descript(&mut self, spec: Option<ZOrderSpec>) -> RebaseOutcome;
    pub fn replace_all(&mut self, setting: ZOrderSetting);
    pub fn setting(&self) -> &ZOrderSetting;
    /// 組の一覧。前後の指定が効いている間は空。
    pub fn groups(&self) -> &[ZOrderGroup];
    /// 使い捨ての台帳から設定を取り出す。
    pub fn into_setting(self) -> ZOrderSetting;
}
```

- 動きは「台帳の操作の表」のとおりである。
- `replace_all` は、受けた設定の番号と出所を使わず、台帳の番号と台本の出所を付け直す。値の読みは descript の分を作らないので、受けた設定の `descript` はいつも空である。`debug_assert!` で確かめる。
- `groups()` が空でも「指定なし」とは限らなくなる。本番で空を見ている `compose_plan`（`zorder_drain.rs:149`）は `setting()` で選ぶ形に替える。`reset_applied_detail` も `setting()` を読む。
- `version` は、`D`・`S`・組・番号のどれかが変わったときに進める。`P` だけが変わったときは進めない（今と同じ）。

**`RebaseOutcome` の欄**

| 欄 | 組のとき | 前後の指定のとき |
|---|---|---|
| `kept_tag_ids` | 残した台本の組の番号 | `S` が空でなければ、前後の指定の番号 1 つ |
| `dropped_base_id` | 外した descript の組の番号 | 外した `D` が在れば、前後の指定の番号 |
| `seated_base_id` | 据えた descript の組の番号 | 新しい `D` を入れたら、前後の指定の番号 |
| `refused` | 重なれば `CrossGroupRedesignation`、形が違えば `OtherFormKept` | 形が違えば `OtherFormKept` |

**語の読み**

`interpret_token` は、空白を落として小文字にした語が `front`・`back` と等しいかを、`balloon`・`b` より先に見る。`back` は `b` で始まるので、後に見ると `ack` を数字と読もうとして断る（`zorder_group_ledger.rs:245-247`）。`ParsedElement` に `Side(ZOrderSide)` を足す。

形の判定は次の関数に出し、値の読みと共有する。

```rust
pub(crate) enum ZOrderForm { Numeric, Explicit, FrontBack }
/// 要素の並びの形。1 つの並びの中で形が混ざれば `ModeMixed`。
pub(crate) fn classify_form(parsed: &[ParsedElement]) -> Result<ZOrderForm, ZOrderReject>;
```

`parse_zorder_tokens` の判定の順は次のとおり。1 と 2 の後で、組の形なら土台の残りの順に進む。

1. 読めない要素があれば `UnparsableToken`（要件 3.4）。
2. `classify_form`。`front`・`back` が 1 つでも在るときは、最初の要素が `front`・`back` でないか、窓 1 枚の要素が在れば `ModeMixed`（要件 3.2・3.3）。
3. 前後の形で、直後にスコープ ID が無い `front`・`back` が在れば `SideWithoutScope`。伴う値は最初に見つかった側である（要件 3.1）。
4. 左から順に `place` を当てて `FrontBackSides` を作る（要件 2.9）。

| 書き方 | 結果 |
|---|---|
| `front,1,0,back,3,2` | 最前面 1・0、最背面 3・2 |
| `BACK, 0 ,Front,2,1` | 最前面 2・1、最背面 0 |
| `front,1,front,0` | 最前面 1・0 |
| `front,0,back,0` | 最背面 0 |
| `front`・`front,1,back` | `SideWithoutScope(front)`・`SideWithoutScope(back)` |
| `front,s0`・`1,0,front,2` | `ModeMixed` |
| `front,x`・`front,,1` | `UnparsableToken` |

**断る理由の語**

| 語 | 使う所 | 記録の字面 |
|---|---|---|
| `SideWithoutScope { side }`（新） | タグ・descript・値の組 | `SideWithoutScope(front)` |
| `OtherFormKept`（新） | 値の中で、後の形に替わって捨てた組。シェルの切り替えで、台本の設定と形が違って待たせた descript の指定 | `OtherFormKept` |
| `ModeMixed`・`UnparsableToken`・ほか | 今のまま | 今のまま |

`OtherFormKept` の 2 つの使い道は、「組と前後の形は同時に効かず、もう片方が残った」という同じ事実を語るので、語を分けない。

#### zorder_chain_compose の拡張

```rust
/// 前後の指定と窓の在庫から、望む鎖 1 本を組む。
pub fn compose_front_back_chain(
    setting: &ZOrderFrontBack,
    all_scopes: &[u32],
    resolve: &dyn Fn(&GroupElement) -> Option<Entity>,
) -> ChainPlan;

/// スコープの並びを窓の並びへ広げる。全部のバルーン、続いて全部のキャラクター。
fn place_front_back(scopes: &[(u32, ChainSegment)]) -> Vec<(GroupElement, ChainSegment)>;

/// 並んだ窓の隣どうしをつなぐ。組の結び目が受け持つ対だけを除く。
fn link_chain(
    placed: Vec<(GroupElement, Entity, ChainSegment)>,
    absent: Vec<(u32, char, u32)>,
) -> ChainPlan;
```

1. スコープの並びを「最前面側 → それ以外を ID の昇順 → 最背面側」に作る。それ以外は、`all_scopes` から `merged()` に在るスコープを除いて求める。
2. 区間は、両側のスコープを `ChainSegment::Group(番号)`、それ以外を `ChainSegment::Tail` にする。wintf は変えない。記録の `g3` が最前面側か最背面側かは、受け付けた時の記録と番号で突き合わせて分かる。
3. `place_front_back` で窓に広げ、`resolve` で実在する窓へ替える。窓が無い要素は、両側のスコープの分だけを `absent` に入れる。
4. `link_chain` は `compose_chain` と共有する。

スコープ 0〜2 で `front,1` なら `b1,b0,b2,s1,s0,s2`、スコープ 0〜4 で `front,1,0,back,3,2` なら `b1,b0,b4,b3,b2,s1,s0,s4,s3,s2` になる。`compose_chain` の引数と動きは変えない。

#### zorder_property_value の拡張

```rust
pub struct ZOrderValue {
    /// 空文字列なら組 0 本。
    pub setting: ZOrderSetting,
    /// 無視した組と捨てた組（値の中の位置・1 から）と理由。位置の順。
    pub ignored: Vec<(usize, ZOrderReject)>,
}
pub fn parse_zorder_value(value: &str) -> Result<ZOrderValue, ZOrderReject>;
pub fn format_zorder_value(setting: &ZOrderSetting) -> Option<String>;
```

**読みの順**（太字が土台から変わる所）

1. 長さ 0 なら、組 0 本で受ける。
2. `;` で組に、`,` で要素に分ける。空の組は `TooFewElements { count: 0 }` として無視する組に入れる。
3. 全部の要素を読む。読めない要素があれば、全体を `UnparsableToken` で断る。**空でない組ごとに `classify_form` を呼び、`ModeMixed` なら全体を断る。組の形の中に数字の形と明示の形が両方あれば、全体を `ModeMixed` で断る。前後の形の組は、どちらにも数えない。**
4. 空でない組を順に `parse_zorder_tokens` へ通す。`DuplicateElement` なら全体を断る。`TooFewElements` **と `SideWithoutScope`** なら、その組だけを無視する。
5. 残った組を、使い捨ての台帳へ **`apply_tag`** で先頭から当て、採った組の位置を控える。`CrossGroupRedesignation` になった組は無視する。**`dropped` が返ったら、控えた位置の全部を `OtherFormKept` として無視した組へ移し、控えを空にしてから、今の組の位置を控える。**
6. 控えが空なら、`NoGroupLeft` で全体を断る。

無視した組は 5 に来ないので、形の切り替えにも使用済みのスコープにも数えない。捨てた組のスコープは、台帳から消えるので空く。

**例**

| 値 | 効く設定 | 無視・捨てた組 | 関わる要件 |
|---|---|---|---|
| `front,0,1;back,3` | `front,0,1;back,3` | なし | 6.1 |
| `front,0` | `front,0` | なし | 6.2 |
| `front,0,back;back,2` | `back,2` | 1: `SideWithoutScope(back)` | 6.2 |
| `front,0,back` | 全体を断る | `NoGroupLeft(SideWithoutScope(back))` | 6.2, 6.8 |
| `front,0;front,1` | `front,0,1` | なし | 6.3 |
| `front,0;back,0` | `back,0` | なし | 6.3 |
| `front,0,back,3` | `front,0;back,3` | なし | 6.3 |
| `0,1;front,2` | `front,2` | 1: `OtherFormKept` | 6.4 |
| `front,2;0,1` | 組 `0,1` | 1: `OtherFormKept` | 6.4 |
| `0,1;front,2;1,3` | 組 `1,3` | 1・2: `OtherFormKept` | 6.4, 6.5 |
| `0,1;front` | 組 `0,1` | 2: `SideWithoutScope(front)` | 6.5 |
| `0,1;1,2;front,3` | `front,3` | 1: `OtherFormKept`、2: `CrossGroupRedesignation(1)` | 6.4, 6.5 |
| `front,2;s0,b0` | 組 `s0,b0` | 1: `OtherFormKept` | 6.4 |
| `0,1;front,2;s3,b3` | 全体を断る | `ModeMixed` | 6.6 |
| `front,0;1,front,2`・`front,s0` | 全体を断る | `ModeMixed` | 6.7 |
| `front,0;back,x` | 全体を断る | `UnparsableToken(x)` | 6.7 |
| `front` | 全体を断る | `NoGroupLeft(SideWithoutScope(front))` | 6.8 |

**書式と往復**

- 前後の指定は `merged().to_text()` を返す。組と、設定が無いときは、土台の表のままである。
- 往復の約束: `merged()` の字面を読むと、同じ `FrontBackSides` になる。書き戻すと、それが `S` に入り、`D` は `P` へ移る。合わせた並び・字面・番号のどれも変わらない。`back,3` だけの設定でも、`D` と `S` が両方在る設定でも同じである。
- 書き戻した後は、descript の分だったスコープも台本の分になる。並びは同じで、次のシェルの切り替えで残る点だけが違う（組での土台の決めと同じ）。

#### DescriptValue と shell_or_ghost

```rust
// config.rs
/// descript の値がどちらのファイルから来たか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptOrigin { Shell, Ghost }

/// descript の値と出所。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptValue { pub raw: String, pub origin: DescriptOrigin }

pub struct PlacementConfig {
    pub zorder_raw: Option<DescriptValue>,
    pub sticky_window_raw: Option<DescriptValue>,
    /* ほかの欄は今のまま */
}

/// シェルにキーが在ればその値だけを、無ければゴーストの値を採る。値が空か、読めるかは見ない。
fn shell_or_ghost(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
    key: &str,
) -> Option<DescriptValue>;
```

- 欄の名前は変えない。型が変わるので、出所を落とした渡し方はコンパイルが通らない。
- `config.rs:157, 159` の `// ukadoc:` の 2 行は、値を採る式の隣に残す。調査台帳 `assets.toml` の 2 つの項の、ただ 1 つの証拠である。消すと整合の検査が赤になる。
- 値の無い行 `seriko.zorder,` も、キーは空の値で残る（`areka-parsers/src/kv/parse.rs`）。空の値は `UnparsableToken` として断られ、記録に残る（要件 7.3）。
- 同じ型で運ぶ欄は、`PreparedPlacement` の 2 つ、`StartupDescriptValues::zorder_raw`、`SeatWindowsSeed::sticky_window_raw`（`Option<&DescriptValue>`）、`prepare_runtime` の `zorder_descript`（同）である。
- シェルの切り替えは、同じ関数を `areka-runtime/src/frame/switch.rs:750-754` で通る。ゴーストの descript.txt もその時に読み直される。読めなければ切り替えそのものが失敗し、前のシェルと前の設定のまま続く（`areka-parsers/src/package/resolve_shell.rs` の `read_ghost_descript`・`areka-runtime/src/switch_assets.rs:255`）。このとき error の記録 `skin_switch_failed`（`stage=build`）が残る（`areka-runtime/src/frame/switch.rs:219`）。同じファイルを続けて 2 回読むので、2 回目だけが失敗したときは、空の表で続き（`areka-placement/src/source.rs:149-150`）、ゴーストの側の指定は無いものになる。どちらも今の動きで、本 spec は変えない。

#### StickyGroupLedger の拡張

```rust
pub fn replace_descript(&mut self, raw: Option<&str>) -> Result<(), StickyReject>;  // 形は今のまま
pub fn seed_sticky_descript(world: &mut World, seat: GhostSeatId, value: Option<&DescriptValue>);
pub fn replace_sticky_descript(world: &mut World, seat: GhostSeatId, value: Option<&DescriptValue>);
```

- ゴーストの値で作った組も、`StickySource::Descript` の組として、席に付く `StickyGroupLedger` に入る。帳簿に出所の欄は足さない（要件 7.10）。連れ動き・`\![reset,sticky-window]`・シェルの切り替えは、今の処理がそのまま扱う。
- 断った記録 `sticky_group_rejected` の `source` 欄は、シェルの値なら今の `descript`、ゴーストの値なら `ghost_descript` にする。
- `replace_descript` は、今は空の値を記録なしで「組なし」にする。空かどうかを先に見る枝を外し、空の値も `UnparsableToken` として断る。組が作られない結果は同じで、warn が 1 件増える（要件 7.3 を 7.8 で当てる）。

### areka-runtime

`apply_directive` は、読めた `ZOrderSpec` を `apply_tag` へ渡す。`dropped` が在れば、切り替えの行を先に、受理の行を後に出す。

`apply_descript_base` と `apply_descript_rebase` は `Option<&DescriptValue>` を受ける。シェルの切り替えで断られた値は、値なしとして `rebase_descript` へ渡す（今と同じ）。

`compose_plan` は次の 2 つの腕になる。

```rust
match ledger.setting() {
    ZOrderSetting::Groups(groups) => compose_chain(groups, &all_scopes, &resolve),
    ZOrderSetting::FrontBack(setting) => Some(compose_front_back_chain(setting, &all_scopes, &resolve)),
}
```

**記録の本文**（受理は `log_group_applied`〔debug〕、断りは `log_group_rejected`〔warn〕）

| 場合 | 本文 |
|---|---|
| 組のタグ・descript の組 | 今のまま |
| 前後の形のタグ | `action=set group_id=3 source=Tag added=front,1 value=front,0,1`。`added` は書かれた分、`value` は合わせた後の並び |
| 起動で descript の前後の形を据えた | 同じ形で `source=Descript` |
| 形の切り替えで外した（要件 2.8） | `action=switch dropped=0,1;2,3 base_waits=true`。`dropped` は外した設定の全部を `format_zorder_value` で書いた物。`base_waits` は、descript の分を `\![reset,zorder]` まで待たせたか |
| 解除 | 今の `action=reset groups=<数> base=<…>`。前後の指定が残れば `groups=0 base=front,0` |
| シェルの切り替え | 今の `action=rebase kept=[…] base=旧→新`。結果が前後の指定なら、後ろに ` value=front,2,1` を足す |
| 書き込み | 土台の `action=replace groups=<数> value=<…>`。前後の指定なら `groups=0 value=front,0,1;back,3` |
| タグ・シェルの値を断った | 今のまま。`reason=SideWithoutScope(front) tokens=front` |
| ゴーストの値を断った | 理由の頭に `Ghost:` を付ける。`reason=Ghost:UnparsableToken(x) tokens=front,x` |
| シェルの切り替えで descript を待たせた | `reason=OtherFormKept tokens=<descript の値>`。ゴーストの値なら `Ghost:` を付ける |
| 値の組を無視した・捨てた | 土台の `reason=PropertyGroupIgnored(1):OtherFormKept tokens=0,1;front,2` |

組の行の字面を変えないので、今の記録を見るテストの期待は変わらない。

## Data Models

- **設定** `ZOrderSetting`: 組の一覧か、前後の指定のどちらか 1 つ。
- **前後の指定** `ZOrderFrontBack`: 番号・descript の分・台本の分。
- **待っている指定** `pending_base`: 高々 1 つ。組か前後の指定。
- **descript の値** `DescriptValue`: 文字列と出所。起動とシェルの切り替えの間だけ在る。
- 保存する物は無い。

## Error Handling

| 誤り | 扱い |
|---|---|
| 断られたタグ | 台帳を触らない。warn 1 件。台本は続く |
| 断られた descript の値 | 指定なしとして、起動と切り替えを続ける。warn 1 件。ゴーストの値なら印を付ける |
| 効かせられない新しい descript の指定 | `P` へ置く。warn 1 件 |
| 値の全体の断り・組だけの無視 | `zorder-property` の扱いのまま |
| シェルの切り替えで、ゴーストの descript.txt を読めない | 今のまま。切り替えが失敗し、前のシェルと前の設定が残る。同じファイルの 2 回目の読みだけが失敗したときは、警告を残し、ゴーストの側の指定を無いものとする |

## 数字の形も直すと決まったとき

この章の作業は、**測ること 1b の結果が areka と違い、かつ開発者が直すと決めたとき**だけ始める。どちらかが欠ければ、違いと決めの結果を互換の記録に書いて終わる（要件 9.3）。前後の形の作業は、この決めを待たずに進められる。

### 変えること

**効いている組が全部数字の形のときだけ、全部のバルーンを先に並べる。** 明示の形の組が 1 つでも在れば、今の並びのままにする。

| 効いている組 | 並び |
|---|---|
| 全部が数字の形 | スコープの順を「組を登記の順 → それ以外を ID の昇順」に作り、`place_front_back` に渡す。スコープ 0〜2 で `1,0` なら `b1,b0,b2,s1,s0,s2` |
| 明示の形を含む | 今のまま。数字の形の組は `bN,sN` のかたまり、それ以外は最後にかたまりで並ぶ |

- **直す関数は `compose_chain` だけである**（+20 行の見込み）。`ZOrderGroup::written` が全部 `Numeric` かを見て分ける。区間は、組のスコープを `Group(その組の番号)`、それ以外を `Tail` にする。
- **語の読みと台帳は変えない。** 要素列は `bN,sN` のまま持つ。数字の形では、要素列がスコープの順を表すだけになる。`research.md` 6 章は展開をやめる案を挙げたが、書かれた形を組が覚えているので要らない。
- **プロパティは変えない。** 全部が数字の形なら、スコープ ID の並びを返し、書き戻すと同じ並びになる。明示の形が混ざるときは、`bN,sN` で返す文字列と実際の並びが合い、書き戻しても同じ並びになる。
- **前後の指定との同居は起きない。** 台帳が同時に持たないためである。前後の指定は、もともと `place_front_back` を使う。

- **測った 1a と 1b の答えが違うとき**（前後の形はスコープごと、数字の形は全部のバルーンが先）は、`place_front_back` を共有できない。並べ方を引数で選ぶ形にする。

### 明示の形が混ざるときに今のままにする理由

1. 明示の形は、正典が「この順に厳密に制御される」と書く。その間へ、ほかの組のバルーンを割り込ませない。
2. 混ざった設定の全部のバルーンを前へ集めると、組ごとの文字列では並びを表せず、書き戻しの約束（`zorder-property` 要件 1.6・2.5）が崩れる。

代わりに、数字の形の後に明示の形のタグを足すと、数字の形の組のバルーンの位置も変わる。始めるときに、SSP で `\![set,zorder,1,0]\![set,zorder,s2,b2]` の並びも測り、違えばこの決めを開発者に確かめる。

### 覆す決め

| spec | 決め | 直した後 |
|---|---|---|
| `areka-P0-scope-zorder-pinning` 要件 1.2 | 数字の形は、バルーンをキャラクターの直上に保ったかたまりで並べる | 全部が数字の形なら、全部のバルーンが先 |
| 同 要件 15.1 | 指定の無いスコープは、全部の組の後ろにかたまりで置く | 全部が数字の形なら、キャラクターは後ろのまま、バルーンはバルーンの並びの最後 |
| 同 要件 6.3・`areka-P0-ghost-window-zorder` 要件 1 | バルーンは自分のキャラクターのすぐ手前 | 数字の形の組が効いている間は当てない |
| `areka-P0-zorder-scope-inversion` 要件 4.2 | 数字の形は前と同じ並び | 変わる |

`zorder-property` の要件 1.6 は覆さない。`areka-P0-zorder-scope-inversion` の要件 4.3（明示の形のときの、指定の無いスコープ）も覆さない。完了した spec の文書は直さない。

### 始めるときの作業

1. SSP で、`\![set,zorder,1,0]` に `\![set,zorder,s2,b2]` を続けたときの並びを測る。結果と、開発者の決め（直すこと・明示の形が混ざるときの扱い）を `research.md` に書く。
2. `compose_chain` を直し、窓を使わない鎖のテストを直す。
3. 実窓のテストと、起動・タグ・シェルの切り替えの結合テストの期待を直す。`bN,sN` を期待に持つ行は 100 行弱あるが、明示の形の分は変わらない。
4. `doc/compat-architecture.md` 239・240・245 行目と、調査台帳 `sakura-script.toml:3442`・`assets.toml` の注記を直す。2 人のゴーストで `1,0` と書いていると、奥のキャラクターの台詞が手前のキャラクターの上に出るようになる、と書く。

タスクは 4 個増える見込みである。

## Testing Strategy

### Unit Tests（窓を使わない。実行は Windows）

1. `FrontBackSides`: 末尾へ足す・同じ側の中で移す・反対の側へ移す。`overlaid` の結果が、1 つずつ順に当てた結果と同じこと（2.1, 2.2, 2.3, 2.9）。
2. `parse_zorder_tokens`: 「語の読み」の表の全部の行。`back` が窓の要素と読まれないこと。数字の形と明示の形の結果が変わらないこと（1.4, 1.6, 1.7, 3.1, 3.2, 3.3, 3.4, 8.1）。
3. 台帳: 「台帳の操作の表」の全部のます目と、「気を付ける場合」の全部の行（2.4〜2.7, 3.5, 4.2〜4.7, 6.1, 6.11）。守る条件 1〜3 は、操作の列をいくつか流した後に毎回確かめる。
4. `compose_front_back_chain`: 上の 2 つの例、片方の側だけ、窓が無いスコープ、それ以外が後から増えたとき、スコープが 1 つだけのとき（1.1〜1.5, 1.8, 1.9）。
5. `parse_zorder_value`: 「例」の表の全部の行。土台の例の結果が変わらないこと（6.2〜6.8, 6.12）。
6. 書式と往復: 両側・`back` だけ・`D` と `S` が両方・`D` が全部隠れている、の 4 つの設定で、読む → 書く → 並びと字面と番号が同じ（5.1〜5.7, 6.9）。
7. `shell_or_ghost`: シェルだけ・ゴーストだけ・両方・シェルが空、の 4 通りを 2 つのキーで。ほかのキーの結果が変わらないこと（7.1, 7.2, 7.3, 7.12）。
8. 窓の組: ゴーストの値の組が `groups()` に descript の組として載ること、断った記録の `source`、空の値の記録（7.8, 7.9, 7.10）。

### Integration Tests

1. タグの記録: 受理・切り替え・断りの本文と水準。外した設定が切り替えの行で読めること（2.8, 3.6）。
2. descript: 起動の前後の形、断られた値、切り替えで待たせた記録、ゴーストの印（4.1, 4.8, 4.10, 7.5, 7.6）。
3. 毎フレームの相: 同じタグのくり返しと書き戻しで、`ZOrderChainPlan` の印が立たないこと。窓が後から出たフレームで、間の位置に入って公開されること（1.8, 1.9, 6.9）。
4. 起動を通す物: ゴーストの側だけに書いた 2 つのキーが、起動の直後から台帳と帳簿に在ること。値の在るシェルから無いシェルへ替えると、ゴーストの値が効くこと。起動の後にゴーストの descript.txt を書き換えると、切り替えで新しい値が効くこと（7.1, 7.4, 7.8）。
5. プロパティ: 本物の番人を通し、前後の形の書き込みとタグを書かれた順に当てた結果、捨てた組が在っても「書けた」と返ること（6.10, 6.11）。SHIORI だけの読み直しで台本の分が残ること（4.9）。

### 実窓のテスト（Windows）

3 スコープ・6 枚で、並び、途中への参加、全部の解除の後の戻り、組への切り替え、別の窓を選んだ後の並び、常に手前がオンのときの並びを見る。窓の位置と大きさが変わらないことも同時に見る（8.2, 8.3, 8.4, 8.6）。手本は `zorder_chain_tail_order_tests.rs` である。席ごとの独立（8.5）は、窓を使わない `zorder_chain_compose_seat_tests.rs` の形で見る。

### 実機（Windows・未実施）

キャラクターが 3 人以上のゴーストで、前後の形のタグの後の並び、`\![reset,zorder]` で descript の並びへ戻ること、ゴーストの側だけに書いた 2 つのキーが起動の直後から効くことを見る（9.8）。

## 次の棚卸へ渡すこと

隣の spec の文書は直していない。次の棚卸と、後から着地する側が使う。

### 同じ実装のウェーブに置かない spec

| spec | ぶつかる所 | 本 spec が先に着地したとき | 相手が先に着地したとき |
|---|---|---|---|
| `check-script-arg-checks` | `parse_zorder_tokens` の戻り値。`doc/ssp-mcp/areka-tools.md` の `unreadable_argument` の行 | 相手の判定（`Err` を断りとする）はそのまま動く。相手が、断る例に `front`・`front,s0`・`1,0,front,2`、受ける例に `front,1` を足す。相手の「働いた」の数え方は `groups()` が空でないことを見る。前後の形の例を足すなら `setting()` を見る | 本 spec が、同じ例を `areka-tools.md` の行と相手のテストに足す。関数の名前と、`Err` が断りである意味は変えないので、本番の呼び手は直さない |
| `config-parse-diagnostics` | `config.rs` の値を採る所と、読むキーの登録 | 相手が、`seriko.zorder`・`seriko.sticky-window` を「シェル」でなく「ゴースト・シェル」の組に登録する。`shell_or_ghost` の引数を `Descript<Ghost>`・`Descript<Shell>` に替える。`DescriptValue` は変えない | 本 spec が、登録の 2 行を「ゴースト・シェル」の組へ移し、`shell_or_ghost` をその表の型で書く。ゴーストの descript.txt の 2 つのキーが、知らないキーと未対応のキーのどちらにも数えられないことのテストを足す（要件 7.7・7.11） |

相手の `config-parse-diagnostics` が写した ukadoc のゴーストのキーの表には、この 2 つのキーが無い。ukadoc はシェルの項の文でだけ、ゴーストの側にも書けると定めているためである。登録を忘れると、正しいゴーストに警告が出る。

### `currentghost-property-others` とのつながり

どちらが先でも、相手のコードは変わらない。

- 同 spec は、席の `StickyGroupLedger` を `sync_scope_window_table` の問い合わせで読み、`groups()` の並びから `currentghost.seriko.sticky-window` の文字列を作る（同 `design.md` の「くっついている組」）。
- 本 spec は、ゴーストの値の組を `seed_sticky_descript`・`replace_sticky_descript` を通して同じ帳簿に入れる。帳簿の型・置き場・`groups()` は変えない。
- 同 spec の要件 4.11 は「シェルの descript」と書くが、出所を見分けない作りなので、ゴーストの値の組も載る。調査台帳の注記は、後に着地した側がゴーストの側を含む文にする。
- 本 spec は `seed_sticky_descript` の引数の型を変える。同 spec のテストがこの関数を呼ぶなら、後に着地した側が呼び出しを `test_support::seed_shell_sticky` に合わせる。

### ほかに分かったこと

- `zorder-chain-residue` は、分岐の対応表の 2 つのテストを触る。本 spec は表を触らず、表が名指すテストの名前も変えない。変えると表が赤になるためである。
- `balloon-canon-residue`・`overlap-offscreen-events` も `StartupDescriptValues` か `SeatWindowsSeed` に欄を足す。互いに欄と行を足し合うだけだが、同じファイルを触る。
- 調査台帳の `owner` と `doc/ukadoc-coverage/roadmap-draft.md` の `owner_count` は、実装を始めるとき（最初のタスク）に直す。

## 実装の順序

1. SSP で 4 つを測る。開発者の決めが要る違いが在れば、ここで聞く。
2. `zorder_front_back` を作る。`areka-placement/src/lib.rs` のモジュールの宣言と、ファイルの名簿（`spawn_zorder_pair_deferred_tests.rs`）の 1 行も足す。
3. 前後の指定の並べ方、台帳の型と引数、台帳の操作、語の読みの順に広げる。語の読みを最後にするのは、受けた前後の指定が窓へ出ない版を作らないためである。型と引数を変える段で、`zorder_property_value`・`zorder_apply`・`zorder_descript`・`zorder_drain` の呼び手とテストも同じ変更で直す。断る理由の語と書式もこの段までに入れる。値の読みは、この段では `front`・`back` を読めない要素として断ったままにする。
4. 実窓のテスト。着かなければ止めて報告する。
5. 値の読みを、前後の形へ広げる。
6. 記録の本文（切り替え・待たせた理由・シェルの切り替えの `value`・解除）。前後の形の受理の行（`added`・`value`）と断りの行は、3 の段で入れる。
7. `DescriptValue` と `shell_or_ghost`。型を 1 度に替え、重なり順と窓の組の両方を通す。`zorder_descript.rs` を 3・6 と共に触るので、6 の後に行う。
8. 起動・シェルの切り替え・プロパティの結合テスト。
9. 数字の形の直し（条件がそろったときだけ）。
10. 文書と調査台帳、実機の確かめ。

## 決めたこと

要件の「決めたこと」のほかに、設計で次を決めた。8〜13 は 2026-12-23 の設計ディスカッションの議題で、推奨案のとおり確定した（承認は、開発者の指示に基づいて親セッションが行った）。

1. **前後の指定は、descript の分と台本の分に分けて持つ。** 解除とシェルの切り替えが、履歴なしで決まるためである。
2. **語の読みの入口は 1 つのままにする。** 増やすと、`check_script` が古い方を呼び続けて、正しい書き方を誤りと報告する。
3. **バルーンの置き方は `place_front_back` の 1 か所に置く。** SSP で測った結果が違っても、数字の形も直すことになっても、同じ関数で済む。
4. **番号は、前後の指定である間は変えない。** 並びが同じなら公開しないためである。
5. **wintf は変えない。** 区間の名前を足すと、wintf の型と字面を固定したテストを直すことになる。記録は番号で突き合わせられる。
6. **値と出所を 1 つの型で運ぶ。** 値を決めた後では、出所を復元できないためである。
7. **`WrittenForm` に 3 つ目の形を足さない。** 前後の指定は重なりの決まりも要素の数の決まりも組と違い、組として持つと決まりが混ざる。
8. **ゴーストの値を断った記録にだけ `Ghost:` を付ける。** シェルの値とタグの字面は今のままで、今の記録を読む人とテストに影響しない。
9. **空の `seriko.sticky-window` は warn を 1 件残す。** `seriko.zorder` の空の値とそろえる。今は何も出ないので、それを固定するテスト 2 本を直す。
10. **形の切り替えで外した記録は debug にする。** 正典どおりの動きで、書き間違いではない。
11. **数字の形を直すことになっても、明示の形の組が混ざる設定は今の並びのままにする。** 理由は「数字の形も直すと決まったとき」の章に在る。始めるときに SSP で測って確かめる。
12. **実窓で並びが保てないときは、本 spec が wintf の直しを引き受ける。** 引き受ける spec がほかに無い。直すかどうかは、測った結果を見て開発者が決める。
13. **シェルの切り替えでゴーストの descript.txt を読めないときの動きは変えない。** 要件の決めたこと 10 と同じである。
