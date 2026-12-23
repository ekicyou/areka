# Design Document: ukadoc-catalog-refresh

> 2026-12-23。コードは `main` `e501787` で読み、リポジトリの外の写しで試作を動かした（Linux）。Windows では 1 つも動かしていない。行番号は書かず、ファイル名・関数名・見出しで場所を示す。数は 0.12.9 で測ったもので、実装の時点の版で測り直す。

## Overview

**Purpose**: 正典の写しを今の ukadoc に合わせ、古い id の判定と持ち主を新しい id へ移し、増えた項目を判定して台帳に載せる。

**Users**: 台帳に行を足したい各 spec の担当者と、台帳と報告を読んで次に作る物を選ぶ開発者が使う。

**Impact**: 写し・台帳 4 本・報告 5 本の id が全部替わる。ソースの証拠の URL も新しいサイトのものに替わる。道具の変更は小さく、areka の動きは変わらない。

### Goals
- 写しが `ukagaka-doc-mcp` の 1 つの公開版と一致し、`check` の食い違いが 0 件になる。
- 旧い 1,749 行の判定・持ち主・証拠を 1 つも失わず、別に書いた突き合わせで確かめる。
- 増えた 324 件を本文とソースを読んで判定し、束・順位・報告に載せる。

### Non-Goals
- 旧 URL を道具の中で読み替えること、増えた項目の実装、束の分け直し、段階（A〜E）の変更。
- 既存の判定を新しい本文に照らして見直すこと。変わった項目の一覧を渡すところまでを行う。
- 写しを定期的に更新する仕組み。

## Boundary Commitments

### This Spec Owns
- 新しい形の id の読み方（ページ名の求め方）と、id のページと URL のファイル名の照合。
- 写し・対応表・台帳 4 本の行の移し替えと畳み込み・増えた項目の判定。
- `linkage.md`・`briefing.md`・`roadmap-draft.md`・`briefing-*.md`・`values.md`・`README.md`（`doc/ukadoc-coverage/`）の id と、検査が見張る数。
- ソースと文書にある旧 URL の書き換え（要件 10.1・10.6 の範囲）。

### Out of Boundary
- 検査が見張っていない手書きの数の撮り直しと、群の索引の数え直し（`coverage-roadmap-refresh`）。
- 完了した spec・進行中のほかの spec・steering の中の旧 id と旧 URL（要件 9.4 の 1 か所を除く）。
- 製品のコード。ソースで変えるのは、コメント・出典を示すだけの文字列・それらを確かめるテストに限る。
- `crates/areka-mcp/src/tools/get_property.rs` の説明文。SSP の出力の逐語なので旧 URL のまま残す。
- `doc/ssp-mcp/`・`doc/ideas/`・`.mcp.json`（実測の記録・下書き・接続先の設定で、項目への引用ではない）。

### Allowed Dependencies
- `crates/ukadoc-survey` の依存の向きと層は今のまま。外部のクレートは足さない。
- 1 度だけのスクリプトは Python 3.11 以上の標準ライブラリだけを使う（`tomllib` が要る）。スキルのスクリプトに Python の前例がある。
- 写しの取得にだけネットワークを使う。テストと `check` は使わない。
- スナップショットの本文をリポジトリに入れない。対応表・一覧に書いてよいのは id・URL・見出し・文字数まで。

### Revalidation Triggers
- ukadoc の id か URL の綴りがもう一度変わったとき: `EntryId::page()` と `catalog::build` の照合を見直す。
- ページが増えたとき: 担当のドメインを開発者が決め、要件 1.4 に足す。
- 台帳の行かソースの正典 URL を触る spec が先に着地したとき: 下の「ほかの変更が先に着地したとき」に従って作り直す。
- 束の段階か順位の決まりが変わったとき: 数え直しのスクリプトを見直す。

## Architecture

### Existing Architecture Analysis
- `EntryId::parse` は新しい id を「ページ全体」の形として既に受け付ける。`page()` が全体をページ名とみなすので、`catalog::build` が「別のページが同じページ URL に畳まれる」で止まる。
- `page()` は写しを持たない `report/tally.rs` と `check/structure.rs` からも呼ばれる。ページ名は id だけから求める必要がある。
- 証拠は URL の完全一致で引く（`evidence/resolve.rs`）。写し・台帳・ソースの URL・3 文書・報告は、`check` と整合テストが同時に照らす。入れ替えは 1 コミットにまとまる。
- `ledger-init`・`priority-apply`・`report`・`report-summary` はそのまま使える。3 文書を書き換える道具は無い。

### Architecture Pattern & Boundary Map

常設の道具は読み方だけを直す。移し替え・判定の反映・数え直しは、入力から何度でも同じ結果を作れるスクリプトにして spec のフォルダに置く。

```mermaid
graph TB
    Snap[snapshot index json] --> Cat[catalog command]
    Cat --> Catalog[catalog toml]
    Snap --> BuildMap[build_map]
    OldCat[old catalog at base] --> BuildMap
    Hand[hand map] --> BuildMap
    BuildMap --> Map[id map tsv]
    Map --> Rekey[rekey]
    Edits[hand edits] --> Rekey
    Base[ledgers docs sources at base] --> Rekey
    Rekey --> Tree[working tree]
    Judge[judgement files] --> Apply[apply_judgement]
    Apply --> Tree
    Tree --> Recount[recount]
    Recount --> Cmds[priority apply and report]
    Base --> Verify[verify]
    Map --> Verify
    Tree --> Verify
    Cmds --> Check[check and cargo test]
```

- **作り直せること**が要点である。`main` が途中で進んでも、人が書いた 3 つの入力（`hand-map.toml`・`hand-edits.toml`・`judgement/*.toml`）を残し、スクリプトをもう一度流せば済む。そのため、`rekey` が読むファイルへの人の直しは、必ずこの 3 つのどれかに書く。台帳・3 文書・ソースを直に編集しない。例外は `doc/ukadoc-coverage/README.md` だけで、`rekey` の相手から外し、手で書き直して枝の側を残す。
- **入口は 1 つ**にする。`tools/rebuild.py` が `rekey` → `apply_judgement` → `recount` → `priority-apply` → `report` → `report-summary` を順に流す。C3 より後の作業ツリーは、いつ `rebuild` を流しても変わらない（`git status` が空）ことを保つ。
- `verify` は `rekey` のコードも `build_map` の関数も使わない。同じ間違いを両方がするのを避ける。

### 設計の判断

| # | 判断 | 理由と採らなかった案 |
|---|---|---|
| D1 | ページ名は id の先頭 2 区切りを `_` でつなぎ、`-` を `_` に替えて求める。例外は `memo/memo`→`memo` と `memo/shiori-event`→`memo_shiorievent` の 2 つだけを `page()` に書く。写しを組むとき、URL のファイル名との一致も確かめる | id だけで求まるので `report` の入力が変わらない。一致を確かめないと、綴りが次に変わったときに別のページへ黙って入る。URL だけから求める案は、台帳しか持たない `tally` に写しを渡す変更が要る |
| D2 | `EntryId::parse` は旧い形も受け付け続ける | 旧い形の見本を使う単体テストが 27 ファイルある。台帳や 3 文書に残った旧 id は、写しに無いので今の検査が捕まえる |
| D3 | 対応表は spec のフォルダの `id-map.tsv`。1 行に旧 id・旧 URL・新 id・新 URL・決め方の 5 欄を持つ | 後から着地する spec が、旧 URL を `git grep -F` で引いて新 URL をその場で読める。旧 URL は旧 id から計算できるが、引く人に計算させない。道具は読まないので TOML にする利点が無い |
| D4 | スクリプトは `.kiro/specs/ukadoc-catalog-refresh/tools/` に置き、完了と一緒に移す。`ukadoc-survey` の副手続きにはしない | 完了した spec のフォルダに検証用のスクリプトを残す前例が多い。捨てると、着地の前に `main` が進んだときに作り直せず、レビューの人も突き合わせを再実行できない。副手続きにすると、1 度しか使わない仕組みとテストが道具に残る |
| D5 | 途中のコミットでは、増えた項目を備考 `【未判定】` の仮の `not-applicable` で入れる。`main` へは 0 件にしてから入れる | 写しと id の入れ替えを、判定と切り離して検査できる。PR は 1 つに潰して統合するので、仮の行は `main` に現れない |
| D6 | `[ledger].pages` への `spec_saori_ex` は `rekey` が足す（`spec_headline` の次） | `ledger-init` は既にある `pages` を書き換えない。割り当て表と同じ並びにする |
| D7 | 群の索引（`briefing-shiori.md` と `shiori.toml` 冒頭の写し）は id だけを替え、「この数は 0.2.7 の写しの 677 項目を数えたもの。写しの更新で増えた項目は入っていない」という日付付きの 1 行を両方に足す。数え直しは `coverage-roadmap-refresh` へ渡す | 18 の群の組み直しは読み物の書き直しで、要件 9.2 の外に出る。何も書かないと、今の数だと読まれる |
| D8 | `linkage.md` の「ページ単位の id が機能の繋がりでないこと」の ⑴ は、id の形を説明する文だけを新しい形に直す。`ukadoc:` を除いて `/` で切ると、ページ単位の id は 2 区切り、ほかの項目は 3 区切り以上になる | 残すと誤りになる。旧い写しから来た id では、ページ単位の 19 件が全部 2 区切り、残りが 3〜5 区切りだと確かめた。数え直しの日付付きの記録（53 件・13 件）は変えない |
| D9 | `briefing-property.md` の「共通の頭を省く」約束は、省く頭を `ukadoc:list/propertysystem/property-system/` に替えて続ける | 表の幅を保てる。`menu:1` は `general-property/menu` になる |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 写しの元 | `ukagaka-doc-mcp`（実装の時点の最新。今は 0.12.9） | スナップショット | リポジトリの外に展開し、`AREKA_UKADOC_SNAPSHOT` で渡す |
| 道具 | `crates/ukadoc-survey`（Rust） | 写し・検査・報告 | 外部クレートの追加 0 |
| 1 度だけの作業 | Python 3.11 以上・標準ライブラリ | 対応表・移し替え・判定の反映・数え直し・突き合わせ | 書き出しは改行を LF に固定する（`newline="\n"`） |

## File Structure Plan

### 新しいファイル（すべて `.kiro/specs/ukadoc-catalog-refresh/` の下）

```
id-map.tsv                # 対応表。道具は読まない（build_map の出力）
changed-items.tsv         # 本文が 10 文字以上変わった既存の項目の一覧（要件 4.7）
tools/build_map.py        # 新旧のスナップショットと hand-map から対応表と changed-items を作る
tools/hand-map.toml       # 人が決めた 59 行（旧 id = 新 id と、決めた理由）
tools/rekey.py            # 台帳・文書・ソースの付け替えと畳み込み
tools/hand-edits.toml     # 機械で置換できない書き換え（ファイル・前の文・後の文）
tools/apply_judgement.py  # 判定の下書きを台帳と束へ入れる
tools/recount.py          # 3 文書の束・順位・数の数え直し
tools/rebuild.py          # 上の 3 つと道具の副手続きを決まった順に流す入口
tools/verify.py           # 移す前後の突き合わせ（独立）
tools/verify_source.py    # ソースの変更がコメントと許した行だけかの確認（独立）
judgement/*.toml          # 判定の下書き 7 本（下の B1〜B7）
```

新しいテスト: `crates/ukadoc-survey/src/evidence/resolve_url_form_tests.rs`（新 URL・ページ URL・旧 URL の 3 通り）。`resolve_tests.rs` は 831 行あるので分ける。

### 変えるファイル: 道具（試作は 11 ファイル・追加 53 行・削除 31 行。新しいテストを除く）

| ファイル | 変えること | 規模 |
|---|---|---|
| `src/model.rs` | `EntryId::page()` と、`EntryId`・`parse` の説明（新しい形を足す） | 約 20 行 |
| `src/catalog/build.rs` | `build` に、id のページと URL のファイル名の照合を足す。重複と畳まれの検査より**後**に置く（先に置くと、今ある「同じページ URL に畳まれる」の失敗に届かなくなる） | 約 10 行 |
| `src/documents/parse.rs` | `is_id_char` に `/` を足す | 1 行 |
| `src/assignment.rs` | `SHIORI_PAGES` に `spec_saori_ex`。説明の 38・12 を 39・13 に | 5 行 |
| `src/evidence/resolve.rs` | テストのモジュールの宣言だけ | 3 行 |
| `src/model_tests.rs`・`src/catalog/build_tests.rs`・`src/documents/parse_tests.rs` | 下の Testing Strategy。`build_tests.rs` は見本の URL をページ名から組む（今は `…/manual/{id}.html` で、照合を足すと 15 本落ちる） | 約 80 行 |
| `src/assignment_tests.rs`・`src/check/structure_tests.rs` | ページ数 39・13 と期待するページの一覧 | 5 行 |
| `tests/consistency/non_vacuity.rs` | 項目 2,015・ページ 39・カテゴリ 6 つ・ドメイン（822/13・593/24・389/1・211/1）と、数を含むテスト名と説明 | 約 25 行 |
| `tests/consistency/documents_non_vacuity.rs` | `MIN_LINKAGE_CITED_IDS`（C3 で 1,492、C5 で最後の `[tally].target`） | 1 行 |
| `tests/consistency/perturb.rs`・`checks.rs`・`examples.rs` | 見本の id と URL を新しい形に替える（錨は `ukadoc:list/shiori-event/boot-close-change/OnFirstBoot`。`examples.rs` は実在しない側の id も同じ形にする） | 約 8 行 |

カテゴリの件数: descript 572・dev_guide 7・file_structure 8・protocol 299・sakurascript 389・shiori_event 740。

### 変えるファイル: データと文書

| ファイル | 変えること |
|---|---|
| `doc/ukadoc-coverage/catalog.toml`・`report/*.md` | 道具の出力（手で直さない） |
| `doc/ukadoc-coverage/ledger/*.toml` | 移し替え・畳み込み・増えた行・`pages`・`shiori.toml` 冒頭の群の索引の写し |
| `doc/ukadoc-coverage/linkage.md` | id・束の `machine`／`members`／`hand`・`[tally]`・⑴ の説明（D8）・「SAORI」の節・単独項目 |
| `doc/ukadoc-coverage/briefing.md` | id・`[[rank]]`・`[stage]`・`[[barrier]]`・`[[after]]`・`[priority_blank]`・`[[owner_completed]]` |
| `doc/ukadoc-coverage/roadmap-draft.md` | id・`[[spec]]` の行と `owner_count`・`[briefs].count`・`[[reserved]]` の `DirectSSTP` と `SAORI は実装しない` |
| `doc/ukadoc-coverage/briefing-*.md`・`values.md` | id と URL。`briefing-shiori.md` に D7 の 1 行、`briefing-property.md` の省き方（D9） |
| `doc/ukadoc-coverage/README.md` | 下の「手引きの書き直し」 |
| `.kiro/specs/completed/areka-P0-ukadoc-survey-toolkit/requirements.md` | 付録 A.1 の記入例の id と、日付と理由の 1 行 |
| `README.md`・`crates/areka/README.md`・`doc/COMPAT_ARCHITECTURE.md`・`doc/anchor-compat.md`・`.claude/skills/pasta-*/references/*.md` の 4 本・`.claude/skills/comment-cleanup/SKILL.md` | 旧 URL |
| `.kiro/specs/coverage-roadmap-refresh/brief.md` | 申し送り（実装の終わりに書く。文書だけの段では書かない） |

### 変えるファイル: ソース（`crates/ukadoc-survey` の外）

- 機械の置換: 59 ファイル・578 行。すべてコメント行である（試作で、コメントでない変更は 0 行）。
- 手の置換: 8 行。`crates/areka-runtime/src/script_restriction.rs`（`source` 5 行）・同 `script_restriction_tests.rs`・`crates/areka-sylphya/src/vocab/dotted_set_ledger_tests.rs`・`crates/areka/src/menu/captions.rs`。
- 重複の削除: `crates/areka-placement/src/default_pos.rs` の 12 行と `config.rs` の 4 行。ゴースト側とシェル側の URL が同じ新 URL になるため。
- `crates/areka-kanade/src/schedule/events.rs` の `OnMoveComplete` の印を `正典:` から `ukadoc:` に替える（`hand-edits.toml` に書く。`OnMoveComplete` が仮の `not-applicable` のままでも検査は通る）。
- 増えた項目のうち `implemented` の行の証拠のコメント。`judgement/*.toml` に差し込む場所を書き、`apply_judgement` が入れる。

## System Flows

### コミットの順

```mermaid
graph LR
    C1[C1 tool reads both forms] --> C2[C2 map and scripts]
    C2 --> C3[C3 swap in one commit]
    C3 --> C4[C4 judgements by batch]
    C4 --> C5[C5 finish and handoff]
```

| コミット | 中身 | 通っていること |
|---|---|---|
| C1 | `page()`・照合・`is_id_char`・単体テスト。写しは旧いまま | `check` 0 件。落ちるテストは前からの 6 本だけ（試作で確かめた） |
| C2 | スクリプト・`hand-map.toml`・`id-map.tsv`・`changed-items.tsv` | 対応表の自己検査。`check` は C1 と同じ |
| C3 | 写し・割り当て・台帳・文書・ソース・報告・固定値。増えた項目は `【未判定】` | `verify` と `verify_source` が 0 件、`check` 0 件、テストは C1 と同じ |
| C4 | 判定を束（B1〜B7）ごとに反映。1 束 1 コミット | 毎回 `check` 0 件とテスト |
| C5 | `README.md`・下限の戻し・`【未判定】` を見張るテスト・申し送り・完了の記録・Windows での確認 | `verify --final` が 0 件。`rebuild` の後の `git status` が空。Windows で全部のテスト |

C3 の時点では、増えた項目が束に入っていないため `linkage.md` の引用 id が 1,500 件に減り、下限の 1,550 を割る（試作で落ちたのは、前からの 6 本とこの 1 本だけだった）。下限は `[tally].target` に合わせる決まりなので、C3 で 1,492 に下げ、C5 で最後の `[tally].target` と同じ数に上げる。

### ほかの変更が先に着地したとき

台帳か正典 URL の行を触る変更が `main` に入ったら、衝突を手で解かない。

1. 枝に `main` を取り込む。衝突した台帳・文書・写し・報告・ソースは、`main` の側を採る。
2. 道具とスクリプトと人の入力 3 つは枝の側を残す。
3. `--base` を取り込んだ `main` のコミットにして `rebuild` を流す（反映済みの下書きは全部入る）。
4. 同じ `--base` で `verify` と `verify_source` を流す。C5 の後なら `verify --final` も流す。
5. その変更が自分の `brief.md` に申し送りを足していれば、判定の下書きに足す（要件 11.4）。

`hand-edits.toml` の「前の文」が見つからないと `rekey` が止まるので、相手が同じ文を直していても黙って上書きしない。

### 0.12.9 より新しい版が出ていたとき

1. 最新の版を `npm pack` で取り、`build_map` を流す。件数が「測った事実」と違えば、差を `research.md` に書く（要件 1.2）。
2. `hand-map.toml` の新 id が消えていれば `build_map` が名前を挙げて止まる。本文を読んで決め直す。
3. 旧い内容がどこにも無ければ、止めて開発者に聞く（要件 3.5）。
4. 増えた項目は、ページで B1〜B7 のどれかに入れる。担当の無いページは `PageNotAssigned` で止まるので、開発者に担当を聞く。
5. C2 で決めた版を C5 まで変えない。途中で新しい版が出ても追わない。

## Requirements Traceability

| Requirement | Summary | Components | Flows / 確かめ方 |
|---|---|---|---|
| 1.1, 1.2 | 最新の版を選び、差を測る | SnapshotFetch, BuildMap | 0.12.9 より新しい版が出ていたとき |
| 1.3 | 新 id のページ名 | PageName | `model_tests` |
| 1.4 | `spec_saori_ex` は shiori | PageAssignment | `assignment_tests`・`non_vacuity` |
| 1.5 | 形の失敗で写しを変えない | CatalogBuild | `build_tests` |
| 1.6 | OS で同じ写し | CatalogBuild | Windows での確認 W1 |
| 2.1, 2.2, 2.3, 2.4 | 写しの作り直し | CatalogBuild | `catalog` の後に `diff` |
| 3.1, 3.2, 3.3, 3.4, 3.5, 3.6 | 対応表 | BuildMap | `build_map` の自己検査 |
| 4.1, 4.2, 4.3, 4.4 | 行の移し替え | Rekey | Verify |
| 4.5 | 移す前後の比較 | Verify | C3 |
| 4.6 | 引数が増えた 5 行 | Rekey（`hand-edits`） | Verify の許した差 |
| 4.7 | 変わった項目の一覧 | BuildMap, Handoff | `changed-items.tsv` |
| 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8 | 畳み込み | Rekey | Verify |
| 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7 | 増えた項目の判定 | Judgement, ApplyJudgement | C4・`check`・`verify --final` |
| 7.1, 7.2, 7.3, 7.4 | 説明だけの項目 | Judgement | C4 |
| 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7 | 束・順位・数 | Recount | 整合テスト |
| 8.8 | SAORI・Direct SSTP の記述 | DocumentEdits | C3 |
| 9.1, 9.2 | 文書の id | Rekey, DocumentEdits | 残りの旧 id の検索 |
| 9.3, 9.5 | 手引き | ReadmeRewrite | C5 |
| 9.4 | 完了 spec の記入例 | DocumentEdits | `examples.rs` |
| 10.1, 10.5 | ソースの旧 URL | Rekey, VerifySource | `git grep` |
| 10.2, 10.3 | 語彙表・旧 URL の失敗 | EvidenceResolve（変更なし） | `values_md.rs`・`resolve_url_form_tests` |
| 10.4 | 証拠が残る | Verify | `evidence` の前後の比較 |
| 10.6 | 文書の旧 URL | Rekey | `git grep` |
| 10.7 | 対応表の場所を書く | ReadmeRewrite | C5 |
| 11.1, 11.2, 11.3, 11.4, 11.5 | 申し送り | Judgement, DocumentEdits | C4・`verify --final` |
| 12.1, 12.2, 12.3, 12.4, 12.5 | 報告と検査 | Testing Strategy | C1〜C5・W2 |
| 12.6, 12.7 | 製品と依存を変えない | VerifySource | C3・C5 |
| 12.8 | 完了の記録 | Handoff | C5 |

## Components and Interfaces

| Component | 置き場 | Intent | Req |
|---|---|---|---|
| PageName | `src/model.rs` | id からページ名 | 1.3 |
| CatalogBuild | `src/catalog/build.rs` | 写しを組み、形の違いで止まる | 1.5, 1.6, 2.1, 2.2, 2.3, 2.4 |
| PageAssignment | `src/assignment.rs` | ページの担当 | 1.4 |
| EvidenceResolve | `src/evidence/resolve.rs` | URL から項目（動きは変えない） | 10.2, 10.3 |
| SnapshotFetch | 手順だけ | 版を取る | 1.1 |
| BuildMap | `tools/build_map.py`・`tools/hand-map.toml` | 対応表と一覧 | 1.2, 3, 4.7 |
| Rekey | `tools/rekey.py`・`tools/hand-edits.toml` | 付け替えと畳み込み | 4, 5, 9.1, 10 |
| DocumentEdits | `tools/hand-edits.toml` | 人が書く文の直し | 8.8, 9.2, 9.4, 11.1, 11.3 |
| Judgement・ApplyJudgement | `judgement/*.toml`・`tools/apply_judgement.py` | 判定と反映 | 6, 7, 11 |
| Recount | `tools/recount.py` | 束・順位・数 | 8 |
| Verify・VerifySource | `tools/verify.py`・`tools/verify_source.py` | 独立の突き合わせ | 4.5, 10.4, 12.6 |
| ReadmeRewrite | `doc/ukadoc-coverage/README.md` | 手引き | 9.3, 9.5, 10.7 |
| Handoff | `coverage-roadmap-refresh` の brief・完了の記録 | 引き渡し | 4.7, 8.2, 12.8 |

### 道具

#### PageName と CatalogBuild

```rust
impl EntryId {
    /// ページ名。
    pub fn page(&self) -> PageName;
}
```

- `ukadoc:` の次の欄を `/` で切る。1 つだけなら（旧い形）そのままページ名にする。2 つ以上なら D1 の決まりで求める。
- 旧い 4 欄の形では 2 欄目が今までどおりページ名になる。C1 の時点の写しは結果が変わらない。
- `build` の照合: ページ URL の最後の `/` より後ろが `<ページ名>.html` と違えば、`SurveyError::SnapshotShape` で id と URL を挙げて失敗する。新しいエラーの種類は足さない。
- 失敗は書き出しより前に起きるので、今の写しは残る（既存の動き）。
- `catalog/read.rs` には照合を足さない。`page` 欄と id の一致は既に見ている。

#### SnapshotFetch（手順）

リポジトリの外の空のフォルダで `npm pack ukagaka-doc-mcp@<版>` を行い、展開した `package/data/index.json` の絶対パスを `AREKA_UKADOC_SNAPSHOT` に入れる。版は 2 つ上の `package.json` から道具が読む。旧い側は 0.2.7 を同じやり方で取る（本文を比べる `build_map` だけが使う）。

### 対応表と移し替え

#### BuildMap

- **入力**: 新旧の `index.json`・`hand-map.toml`。**出力**: `id-map.tsv`・`changed-items.tsv`。
- **決め方**: ⑴ ページと見出し（空白と先頭の `UKADOC Project` を除く）が一致し候補が 1 つ → `auto`。⑵ `descript_ghost` の見出しが `descript_shell` の 1 件と一致 → `auto-moved`。⑶ 残りは `hand-map.toml` → `hand`。`auto` で決まる id が `hand-map.toml` にもあれば止まる。
- **自己検査**: 旧 id が 1,749 件で重複なし、新 id が全部スナップショットにある、`hand-map.toml` に余りがない。外れたら id を挙げて止まり、何も書かない。
- **`changed-items.tsv`**: 欄は新 id・旧 id・足された文字数・減った文字数・種類（`ghost-note`＝ゴースト側にも書ける、という説明が付いたもの／`other`）。比べる前に除くものは `research.md` 10 章と同じ。畳み込みでは、同じ見出しの組は旧い行ごとに比べ、組み直された 9 項目（`hand` のうち 2 行以上が集まるもの）は、旧い本文を元の並びでつないで比べる。本文そのものは書かない。

**人が決める行**。両方の本文を読んで決めた。新 id は頭の `ukadoc:` を省く。

組み直されたページの 44 行:

| 旧ページ | 旧い見出し | 新 id |
|---|---|---|
| `spec_shiori3` | メソッド・`Charset`（:1）・`Sender`（:1）・`SenderType`・`SecurityLevel`（:1）・`SecurityOrigin`・`Status`・`ID`・`BaseID`・`Reference*`・`X-SSTP-PassThru-`（2.5.05）の 11 | `spec/shiori3/request` |
| 同 | ステータスコード・`Charset`（:2）・`Sender`（:2）・`Value`・`ValueNotify`・`SecurityLevel [SSP拡張]`・`Marker`・`ErrorLevel`・`ErrorDescription`・`BalloonOffset`・`Reference0`・`Reference1～`・`Age`・`MarkerSend`・`X-SSTP-PassThru-`（2.5.03）の 15 | `spec/shiori3/response` |
| `spec_fmo_mutex` | FMO の名前と文字コード・FMO のサイズ・データ本体・データ終端・32 バイトの識別 ID・キー名と値の 6 | `spec/fmo-mutex/fmo` |
| `spec_web` | `type=event`・`type=install`・`type=homeurl` の 3 | `spec/web/x-ukagaka-link` |
| `spec_update_file` | 文字コード・行フォーマット | `spec/update-file/updates2dau` |
| 同 | 行種別 | `spec/update-file/updatestxt` |
| 同 | 必須フィールド・拡張フィールド | `spec/update-file/fields` |
| 同 | URL エンコード・セキュリティチェック | `spec/update-file/path-handling` |
| 同 | ファイル走査・`ghost\master` へのコピー | `spec/update-file/generation` |

ほかの 15 行:

| 旧 id（頭の `ukadoc:` を省く） | 新 id |
|---|---|
| `descript_shell_surfaces:bind:1` | `descript/shell-surfaces/surface-brace/h-animationinterval/bind` |
| `descript_shell_surfaces:bind:2` | `descript/shell-surfaces/surface-brace/h-drowmethod/bind` |
| `list_propertysystem:name:1`・`path:1` | `list/propertysystem/property-system/general-property/name`・`…/path` |
| `list_propertysystem:name:2`・`path:2` | `list/propertysystem/property-system/sound-property/sound.name`・`…/sound.path` |
| `dev_bind`・`manual_update` | `dev/bind`・`manual/update` |
| `list_sakura_script` の `\![set,tasktrayicon,…]` | `list/sakura-script/event/bang-set-tasktrayicon-.ico-duration-eq-runcount-eq` |
| 同 `\![execute,dumpsurface,…]` | `list/sakura-script/misc/bang-execute-dumpsurface-ID-prefix-ID-ID` |
| 同 `\![execute,install,url,…]` | `list/sakura-script/misc/bang-execute-install-url-URL` |
| 同 `\![execute,createnar]` | `list/sakura-script/misc/bang-execute-createnar` |
| 同 `\![execute,createupdatedata]` | `list/sakura-script/misc/bang-execute-createupdatedata` |
| `spec_sstp:request:1`・`response:1` | `spec/sstp/req_res`（2 行が 1 行に畳まれる） |

結果: 1,749 行 → 1,691 行（畳み込み先 31・減る行 58）、増えた項目 324。別のドメインへ移る行は 0 である。

#### Rekey

- **使い方**: `rekey.py --base <コミット> --root <作業ツリー>`。台帳・文書・ソースは必ず `--base` の内容から読む。何度流しても同じ結果になる。
- **1 対 1 の行**: 塊の文字列の中で id と URL だけを替える。備考の空白や改行は動かさない。付け替えで重なった `links` は最初の 1 つを残す。
- **畳み込み**: 要件 5 の決まりどおり。持ち主の同数は旧 id の文字順、束の同数は段階、次に段階の中の順位（`--base` の `briefing.md` の `[[rank]]`）で決める。`alias` どうしで `alias_of` の先が違う組が出たら止まる（0.12.9 では 0 組）。
- **畳み込んだ備考**: 旧い行ごとに次の形で並べる。旧い備考は省かない。

```
[畳んだ行: <旧い見出し> / <状態> / <持ち主か「なし」>]
<旧い備考（id と URL だけ付け替え）>
```

  `introduced` が 2 種類以上なら、先頭に `登場した版: <旧い見出し>＝<版>` を並べる。`priority` は空で書き、`priority-apply` が埋める。
- **増えた行**: 新 id の文字順の位置に、`not-applicable`・ほかの欄は空・備考 `【未判定】` で入れる。
- **文書とソース**: 対応表の旧 id と旧 URL を、長いものから順に置換する。URL の終わりは ASCII の URL に使える文字が切れる所とする（全角の括弧などを URL に含めない。試作の広い切り方では `COMPAT_ARCHITECTURE.md` の 2 行を取りこぼした）。ページだけの URL は、ページ名が同じなので頭だけを替える。
- **重複のまとめ**: 同じ連続したコメントの塊に同じ `ukadoc: <URL>` の行が 2 本できたら 1 本にする。
- **除く所**: `crates/ukadoc-survey` の見本・`doc/ukadoc-coverage/README.md`（C3 では検査が見る記入例の id だけを手で直し、残りは C5 で書き直す）・`get_property.rs`・`doc/ssp-mcp/`・`doc/ideas/`・`.mcp.json`・`.kiro/`（付録 A.1 の 1 か所を除く）。

**機械で置換できない旧 URL は 8 種・8 行**ある。`hand-edits.toml` に書く。新 URL の頭は `https://ukatech.shillest.net/ukadoc-spec/`。

| 場所 | 今の綴りの末尾 | 新 URL の末尾 |
|---|---|---|
| `script_restriction.rs` | `#_!_execute%2Cfilewatch…` | `list_sakura_script.html#bang-execute-filewatch` |
| 同 | `#_!_execute%2Cschedule-add…` | `list_sakura_script.html#bang-execute-schedule-add` |
| 同 | `#_!_execute%2Cschedule-delete…` | `list_sakura_script.html#bang-execute-schedule-delete-UID` |
| 同 | `#_!_enter%2Cnouserbreakmode_` | `list_sakura_script.html#bang-enter-nouserbreakmode` |
| 同 | `#_m_umsg%2Cwparam%2Clparam_` | `list_sakura_script.html#m-umsg-wparam-lparam` |
| `script_restriction_tests.rs` | `list_sakura_script.html#`（頭の照合） | `list_sakura_script.html#` |
| `dotted_set_ledger_tests.rs` | `list_propertysystem.html#`（頭の照合） | `list_propertysystem.html#` |
| `captions.rs` | `list_shiori_resource.html#updatebuttoncaption` | 同じ末尾 |

文書で機械に任せられない所も `hand-edits.toml` に書く。

| 場所 | 直し |
|---|---|
| `doc/COMPAT_ARCHITECTURE.md` の連番の無い `#base`（2）・`#asis`・`#always` | 対応表の `…:1` の行の新 URL |
| `README.md`・`crates/areka/README.md` の `…/ukadoc/manual/` | `https://ukatech.shillest.net/ukadoc-spec/`（2026-12-23 に 200 を返すことを確かめた） |
| `.claude/skills/comment-cleanup/SKILL.md` の `…/ukadoc/...` | 書き方の型なので、頭だけを新しいサイトに替える |
| `briefing-property.md` の見出しだけの綴り（約 125 行）・`briefing-shiori.md`（連番の付く約 7 行と、連番も省いた符号つきの綴りの 8 行） | ページが文脈で決まるので `rekey` がファイルごとのページを補って置換し、省き方の説明の文を D9 に替える。名前だけを並べた一覧に付く「id は `ukadoc:<ページ>:<名前>:1` の形」という説明（7 か所）は、新 id では名前から組み立てられない（間に節の区切りが入る）ので、「名前は id の最後の区切り。`*` は `-star-` と綴る。節は `catalog.toml` で引く」に直す。型の綴り（`…:<名前>:1`、`...` で略した id）は手で直す |
| `shiori.toml` の備考の `Charset:1`・`:2`・`Sender:1`・`:2`（4 行） | 「リクエスト側（`spec/shiori3/request`）」「レスポンス側（`spec/shiori3/response`）」 |
| `briefing-assets.md` の「`…/ukadoc/manual/<ページ名>.html` を見た」という記録 | 旧いサイトを見た事実なので、新しいサイトには替えない。URL を使わずに「当時の ukadoc のページ」と書き直す |
| `doc/COMPAT_ARCHITECTURE.md` の `…/ukadoc-spec/descript/balloon/`（着手前からある、存在しないページの URL） | 同じ行が指す項目の新 URL |
| `briefing-assets.md` の表の同じ id の行（5 組） | 1 行にまとめる |
| 引数が増えた 5 行の備考 | 増えた引数を 1 文で足す（`--interval=`・アニメーション ID・種別の `ical` ほか・出力先ファイル〔2 行〕） |
| `linkage.md` の「SAORI」の節 | 「写しに 0 件」を、`spec_saori_ex` の 57 項目がある（ベースウェアの内蔵機能を Direct SSTP で呼ぶ規格で、DLL の SAORI とは別物）に直す。DLL の成立条件 3 つはそのまま。「別軸」の節の「SAORI と違って…」も合わせる |
| `roadmap-draft.md` の `[[reserved]]` | `DirectSSTP` は `none`・`reason` をやめて `bundle = "SSTP"`。`SAORI は実装しない` は `none` のまま、`reason` を「DLL の SAORI の項目は写しに無い。`spec_saori_ex` は別の規格」に直す |

`hand-edits.toml` の 1 件は `file`・`before`・`after`・`why` の 4 欄を持つ。`before` は、`--base` の文に機械の置換を当てた**後**の文と照らす（新しい id と URL で書く）。ちょうど 1 か所に当たらなければ `rekey` が止まる。`recount` が「該当なし」の束で止まったときの壊れ方の直しも、ここに書いて `rebuild` を流し直す。

#### Verify（独立の突き合わせ）

`verify.py --base <コミット> --root <作業ツリー> --map id-map.tsv`。`tomllib` で新旧を読み、値で比べる。`rekey.py`・`build_map.py` を import しない。

| 見るもの | 合格 |
|---|---|
| 旧い行の行き先 | 1,749 行すべてが新しい台帳にあり、ドメインが同じ |
| 1 対 1 の行 | 状態・`introduced`・持ち主・`values`・`alias_of`・`supersedes`・束が同じ。備考は id と URL を替えると一致 |
| `links` | 旧い行の和を付け替え、重複と自分への関連を除いたものと、並びまで一致 |
| 畳み込んだ行 | 要件 5.1〜5.8 を自分で計算した値と一致。旧い見出し・状態・持ち主・備考が全部残る |
| 並びと残り | id が文字順。台帳・3 文書・`briefing-*.md`・`values.md` に旧 id と旧 URL が 0 件（頭を省いた綴り `<ページ>:<見出し>:<連番>`・`<見出し>:<連番>`、連番も省いた符号つきの見出し〔`char_2a.popupmenu.type` など `_` と 16 進の符号を含むもの〕も探す） |
| 証拠 | `--base` と今の `evidence` の出力を比べ、旧い行のファイルの集合が新 id に全部ある |

**`verify.py --final`**（C5 と、その後の作り直しのたびに流す）は、増えた行も見る。

| 見るもの | 合格 |
|---|---|
| 判定の漏れ | 増えた id の集合と、下書き 7 本の id の集合が過不足なく一致する。`【未判定】` が 0 件 |
| 反映 | 台帳の値・束・証拠の行が下書きと一致する |
| 説明だけの項目 | `not-applicable` の備考に「説明の節」とあり、説明している相手の項目を挙げている |
| 持ち主 | 要件 11.5 が名前を挙げた項目の持ち主が、その表のとおり（先に完了した spec の行は申し送りのとおり） |
| `spec_saori_ex` | 57 行が `absent` か `not-applicable` だけ |

許した差は `hand-edits.toml` の備考の行だけで、`verify` が 1 件ずつ印字する。C4 の後にも流し、判定の作業で既存の行を動かしていないことを見る。申し送り（要件 11.1・11.3）で直す備考も `hand-edits.toml` に載せる。

試作では違い 0 件だった。1 か所ずつ壊すと、1 対 1 の行の持ち主・状態・備考・関連・束と、畳み込んだ行の状態・備考・束の 8 つとも捕まえた。束を消したときの比べ方には一度誤りがあり（両方とも「無い」を一致と見ていた）、壊してみて見つかった。実装でも、`verify` を信じる前に表の 6 つの見るものを 1 つずつ壊して、赤になることを確かめる。

#### VerifySource

`--base` と作業ツリーの `crates/**/*.rs`（`ukadoc-survey` を除く）を比べ、変わった行が ⑴ コメントだけの行、⑵ 許した 7 行（`script_restriction.rs` の 5 行とテストの 2 行）のどちらかであることを確かめる。変わった行の新 URL は、すべて新しい写しの項目 URL かページ URL であることも確かめる。あわせて `git grep` で旧 URL が `get_property.rs` の 1 行だけになったことを見る。

### 判定

#### Judgement

| 作業 | ページ（件数） | 件数 | 本文の字数 | 台帳 |
|---|---|---:|---:|---|
| B1 | `list_shiori_event`（55）・`list_shiori_resource`（4）・`list_plugin_event`（1） | 60 | 33,151 | shiori |
| B2 | `list_shiori_event_ex`（43） | 43 | 7,923 | shiori |
| B3 | `spec_saori_ex`（57） | 57 | 54,052 | shiori |
| B4 | `spec_sstp`（10）・`spec_fmo_mutex`（3）・`spec_shiori3`（2）・`spec_web`（2） | 17 | 18,625 | shiori |
| B5 | `list_sakura_script`（47） | 47 | 65,160 | sakura-script |
| B6 | `descript_shell_surfaces`（23）・`descript_shell`（21）・`descript_balloon`（13）・`descript_ghost`（7）・`descript_install`（7）・`descript_headline`（2）・`descript_plugin`（2）・`descript_shell_surfacetable`（1）・`spec_update_file`（1） | 77 | 43,378 | assets |
| B7 | `list_propertysystem`（23） | 23 | 12,157 | property |
| 合計 | | 324 | 234,446 | |

- **並べ方**: 本文を読んで下書きを書く所は 7 つとも並べてよい（ファイルが別）。反映と数え直しは 3 文書を触るので 1 つずつ行う。
- **1 件ずつの順**: ⑴ 本文を全部読む。⑵ ほかの項目を説明するだけかを決める。その節にしか無いオプション・値の一覧・動きの決まりがあれば説明だけの項目にしない。⑶ 機能なら、名前・キー・タグで `main` のソースを引き、受ける・送る・読む所を開いて状態を決める。⑷ 壊れ方と、出るログ・出ないログを備考に書く。⑸ 持ち主・版・テーマ・関連・束を決める。
- **版**: 本文の `対応: SSP <版>` の行が 1 つの版を挙げていれば `introduced` に書く。文中の `[SSP x.y.z]` は後から足された動きの版なので使わない。決まらなければ空にする（増えた項目のうち、版が 1 つだけ現れるのは 147 件・2 つ以上は 33 件・無いのは 144 件）。
- **持ち主**: 項目の名前を挙げた spec が要件か brief にあるときだけ書く。完了した spec を持ち主にできるのは `implemented` か `degraded` の行だけである（検査が見る）。
- **`implemented`**: 定義箇所に `// ukadoc: <新 URL>` を 1 行足す。反映の後に `evidence` で拾えていることを見る。足すのはコメントだけなので要件 12.6 に合う。
- **B3**: 機能の項目は `absent`・束「SSTP」・持ち主は空。備考に「Direct SSTP の受け口が無い」と書く。
- **迷ったら** `absent` とし、備考に迷った点を書く。根拠の無い `implemented` を作らない。

下書きの形（`judgement/b1-shiori-event.toml` など。反映の後も記録として残す）:

```toml
[item."ukadoc:list/shiori-event/surface/OnMoveComplete"]
status = "implemented"
introduced = ""
owner = "window-timed-directives"
bundle = "窓の配置と重なり"
values = []
links = []
evidence = "crates/areka-kanade/src/schedule/events.rs"
evidence_before = "<証拠の行を差し込む直後の行の全文>"
note = """
壊れ方: 該当なし。…
"""
```

値は形を見せる例で、判定ではない。`evidence` と `evidence_before` は `implemented` のときだけ書く。証拠の行がもうあるとき（`OnMoveComplete` など）は `evidence_before` を省く。`not-applicable` は `bundle` を書かず、備考に「説明の節」と、何の項目を説明しているかを書く。

#### 申し送りの行（B1・B5・B6・B7 に含む）

| spec | 行 | まだ完了していないとき（要件 11.5） | 先に完了していたとき |
|---|---|---|---|
| `window-timed-directives`（完了） | `OnMoveComplete` | — | 持ち主は同 spec。状態は NOTIFY と GET・References 0〜7 が動く範囲を今のソースで確かめて決める。`events.rs` の印を `ukadoc:` に替え、`\![move]`・`\![moveasync]` の備考から「写しに項目が無い」を除く |
| `areka-P0-script-security-level`（完了） | `\![execute,filewatch]`・`schedule-add`・`schedule-delete` | — | 備考に、外部扱いの台本では実行しない表に載っていることを書く。`schedule-*` は名前を挙げた spec が無いので持ち主は空（`file-watch-directives` の brief が範囲外と書く） |
| `ghost-uuid` | プロパティ 4・ゴースト／シェル／バルーンの descript 9 | 今のソースの状態・持ち主は同 spec | 申し送りの 13 行の状態を確かめて書き、`uuid.rs`・`ghost_session_uuid.rs`・`ghost_session_balloon_props.rs` の印を `正典:` から写しの URL の `ukadoc:` に替える（同 spec の design「記録の手順」3） |
| `system-property-values` | `system.*` の 10 | 同上 | 申し送りの項目の名前と扱い（同 spec の要件 16.3）に合わせる |
| `file-watch-directives` | タグ 2・`OnExecuteFileWatch*` 2 | 同上 | 同 brief の申し送りに合わせる |
| `balloon-markers` | `number.x`・`number.yb`・`sstpmessage.yb` | 同上 | 同 spec がソースに書いた正典の URL を `ukadoc:` の印に替える |
| `balloon-directional-offset-keys` | `char*.balloon.offsetx`・`offsety` | 同上 | 今のソースで決める |
| `overlap-offscreen-events` | `seriko.overlap.ratio` の仲間 4 | 同上 | 今のソースで決める |
| `desktop-change-events` | `OnDesktopWallpaperChange` | 同上 | 今のソースで決める |

2026-12-23 の時点で、下の 7 本はどれも実装が済んでいない。名前の項目が 0.12.9 にあることは確かめた。`ghost-uuid` の D8 に関わる `GENERIC_PROP_NAMES` は製品の表なので、本 spec では触らない。

#### ApplyJudgement

- `evidence_before` があれば、その行の直前に同じ字下げで `// ukadoc: <新 URL>` を入れる。既に入っていれば何もしない。その行が 1 か所に当たらなければ止まる。
- 下書きの id が、台帳の `【未判定】` の行か、前に自分が反映した行のときだけ書く。ほかの行に当たれば止まる。
- 塊を下書きの値で作り直し、`bundle` の束の `members` に足す。束の名前が `linkage.md` に無ければ止まる。
- `bundle = "単独"` のときは、`linkage.md` の「単独項目」の節に囲みを作る。`reason`・`breakage` を下書きに書く。順位は段階 E の行に入れる。
- `--status` で `【未判定】` の残りの件数と id を出す。途中の見通しに使う。着地の関門は `verify --final` と下のテストである。

#### Recount

`recount.py --root <作業ツリー>`。台帳・`linkage.md`・`briefing.md`・`roadmap-draft.md` だけを読み、数を書き直す。

1. `links` 全体のつながりから機械の束を作り、束 id（構成 id の最小）を求める。
2. 束ごとに `members`（文字順）・`machine`・`hand`・`themes`・`domains` を書き直す。束の名前・基盤・壊れ方・解説の文は触らない。
3. `[tally]` を書き直す。`linkage.md` の「束 id」の欄も今の束 id にする。
4. 段階ごとに、壊れ方・テーマ数・`assets`・`shared` の順で密な順位を振る。`override` と `insufficient` の行は、今の位置と理由を保つ。
5. `[stage]`・`[[barrier]]`・`[[after]]`・`[priority_blank]`・`items`・`owner_count`・`[briefs].count` を書き直す。
6. 新しい持ち主が `[[spec]]` に無ければ、`name`・`stage`・`bundle`・`owner_count`・`wave` の行を足す。段階と束は、その spec の行が最も多く入った束から取る。`wave` は `roadmap.md` の表の列を写す。写せなければ「未定」と書く。
7. 「該当なし」の束に `implemented` でない項目が入ったら、束名を挙げて止まる。人が束の壊れ方を直す。

続けて `priority-apply` → `report` → `report-summary` → `check` → `cargo test -p ukadoc-survey` を流す。順位と数の正しさは、Rust の整合テスト（`briefing_arms.rs`・`linkage_checks.rs`・`spec_checks.rs`）が別の実装で確かめる。

試作では、旧い行だけを移した段で動いた順位は「descript の転記」（A の 10 位→15 位）の 1 つ、代表の束 id が入れ替わった束は 12 だった。判定の後の順位はまだ測っていない。

資産の広さに使うテンプレート辞書の語彙表（`[[template]].ids`）は、重複を除いて id を付け替えるだけにする。前に写せなかった語彙が増えた項目に当たるかは、`coverage-roadmap-refresh` へ申し送る。

### 手引きと引き渡し

#### ReadmeRewrite

| 節 | 直し |
|---|---|
| 冒頭・表・5 章 | 2,015 項目・39 ページ・822/593/389/211 |
| 記入例・`grep` の例 | 新 id・新 URL。ページで絞る例は `^"ukadoc:list/propertysystem/` |
| 「id は符号化済み」 | 節を書き直す。id は `ukadoc:` の後が `/` 区切りの ASCII で、`\!` は `bang-`、`*` は `-star-` と綴られ、日本語は落ちる。見た目から組み立てず、写しから写す |
| 版番号 | 1 つ以上 638 件・無し 1,377 件・2 つ以上 91 件。逆斜線を含む見出し 345 件 |
| 3 章 | 証拠は新 URL。旧 URL は `SourceUrlNotInCatalog` になる。旧 URL から新 URL は `id-map.tsv` を `git grep -F` で引く（場所を書く） |
| 新しい節「説明だけの項目」 | 要件 7 の 2 つの決まりと例 |
| 新しい節「次に写しを取り直すとき」 | 版の取り方・`diff`・id が変わったかの見分け方・対応表とスクリプトの前例・束と数の直し方・テストの固定値 |

対応表の道は、着地のとき `.kiro/specs/completed/ukadoc-catalog-refresh/id-map.tsv` になる。`/kiro-complete` の参照パスの更新は spec 文書とソースが相手なので、**`doc/ukadoc-coverage/README.md` は本 spec の手で直す**。

#### Handoff

実装の終わりに、`coverage-roadmap-refresh` の `brief.md` へ次を書く。

- `changed-items.tsv` の場所と件数（要件 4.7）。
- 単独項目にした増えた項目の一覧（要件 8.2）。0 件なら 0 件と書く。
- 群の索引の数え直しと、テンプレートの語彙の写し直し。
- `linkage.md`・`briefing.md` の手書きの数のうち、本 spec が動かして検査が見ていないもの。

完了の記録には、更新の前後の状態ごとの項目数と、差を「畳み込み」「増えた項目」に分けた表を書く（要件 12.8）。`implemented` は畳み込みで 480 から 446 に減る。内訳は、同じ状態どうしで 16 行、状態の混ざる組で 18 行である。

## Error Handling

- スクリプトは、書く前に入力を全部確かめる。合わなければ id かファイルを挙げて終了コード 1 で止まり、作業ツリーを変えない。
- 止まる条件: 対応表の欠けか重複・`before` が 1 か所に当たらない・知らない束・`【未判定】` でない行への反映・`alias_of` の割れ・壊れ方の違反。
- 道具の失敗は今ある種類（`SnapshotShape`・`PageNotAssigned`・`BadEntryId`）だけを使う。
- 旧い内容の行き先が無いときと、担当の無いページが出たときは、自動で決めずに開発者に聞く。

## Testing Strategy

### Unit Tests（スナップショットもネットワークも使わない）
- `model_tests`: 新しい id が読める。ページ名は 39 ページの対の表（id の見本 → ページ名）で確かめる。例外 2 つと、旧い 2 つの形も含む（1.3・12.5）。
- `build_tests`: id のページと URL のファイル名が違うと、id と URL を挙げて失敗する。同じ URL・畳まれたページ・担当の無いページの失敗は、それぞれ今の文面で残る（1.5）。
- `resolve_url_form_tests`: 新しい項目 URL は 1 件の証拠、新しいページ URL は語彙表の目印、旧 URL は `unresolved` になる（10.2・10.3・12.5）。
- `parse_tests`: 地の文の裸の新 id を `/` で切らずに 1 語として拾う（12.4）。
- `assignment_tests`: 39 ページが互いに違い、`spec_saori_ex` は shiori（1.4）。

### Integration Tests（実データ）
- `non_vacuity`・`checks`・`examples`・`values_md`: 固定値と見本を新しい写しに合わせる。語彙表の 159 件が全部対応する（10.2・12.4）。
- 所見の種類・3 文書の判定・摂動のテストは 1 つも消さない。
- C5 で、備考に `【未判定】` を含む行があると id を挙げて失敗するテストを `non_vacuity.rs` に足し、常設にする。仮の行は `check` でも今のテストでも赤にならない（検証で確かめた）ので、これが無いと人の見落としで `main` に入る。

### 移し替えの確認
- `verify` と `verify_source`（C3 と C5。取り込みの後は毎回）。壊した写しで赤になることを先に見る。
- `catalog` の後の `diff` が 0 件（2.3）。

### Windows でしか確かめられないこと（まだ確かめていない）

| # | 確かめること | やり方 | 外れたら直す所 |
|---|---|---|---|
| W1 | Linux と Windows の写しが 1 バイトも違わない（1.6） | 同じ `.tgz` から Windows で `catalog` を流し、`git diff --exit-code -- doc/ukadoc-coverage/catalog.toml` | `src/tomlout.rs` と `src/io/files.rs` の書き出し |
| W2 | `cargo test -p ukadoc-survey` が全部通る（12.2） | Linux で落ちる 6 本を含めて流す | 落ちたテストの見本。6 本はパスの区切りが理由で、本 spec の変更ではない |
| W3 | 触ったクレートが組み立てられ、テストが通る（12.6） | 触った 15 クレートのテスト。全体のテストは `/kiro-complete` の 1 回 | `hand-edits.toml` の該当の行 |
| W4 | スクリプトが Windows でも同じ出力になる | C5 の後に `rebuild` を流して `git status` が空 | 書き出しの改行と文字コードの指定 |

W1〜W4 は 1 つのタスクにまとめ、「Windows の作業木で行う」と書く。PR で走る自動のテストは無いので、クラウド（Linux）のセッションでは C5 を終えられない。W1〜W4 が済むまで、完了の記録に「確かめた」と書かない。

## 並走の約束

- 台帳の行を変える spec と、`ukadoc:` の印の行を足す spec は、C3 から着地までの間に着地させない。`/kiro-next` は、本 spec をそれらと同じウェーブに置かない。
- 文書だけのウェーブの spec は、台帳とソースを触らないので一緒に進めてよい。
- 完了していない spec のうち 13 本（`key-press-event`・`sstp-receive`・`makoto-dll-host` など）の文書は旧 URL を引いている。文書は直さない。実装のときに `id-map.tsv` を引いて新 URL を書く。印 `ukadoc:` の行を旧 URL のまま着地させると `SourceUrlNotInCatalog` で止まる。印の無い行は止まらないので、着地の前に `git grep "ssp.shillest.net/ukadoc/manual"` で新しい行が増えていないことを見る（手引きにも書く）。
- 本 spec の後に実装する spec は、自分の行の状態を自分で直す。

## タスクの見立て

| まとまり | 数 | 並べられるか |
|---|---:|---|
| C1 道具と単体テスト | 1 | — |
| C2 `build_map` と人が決める 59 行・一覧 | 1 | — |
| C2 `rekey`・`verify`・`verify_source` | 2 | `verify` は別の担当に書かせる |
| C2 `recount`・`apply_judgement`・`rebuild` | 1 | 上と並べられる |
| C3 文書の手の直しと入れ替え | 2 | 並べられない |
| C4 判定 B1〜B7（B5 は 2 つに分けてよい） | 7 | 下書きは並べられる。反映は 1 つずつ |
| C5 手引き・申し送り・Windows の確認 | 2 | — |
| 合計 | 16 | |

## Risks

- **判定の誤り**: 機械では確かめられない。`implemented` の行はソースの場所を下書きに書かせ、レビューの人が開いて見る。`not-applicable` は、説明している相手の項目を備考に書かせる。
- **人が決めた対応の誤り**: `verify` は対応表を正しいとみなすので、59 行の誤りは捕まえられない。レビューの人が、新旧の本文を並べて 59 行を読む。設計の検証では、読み比べた 14 行に誤りは無かった。
- **差分が読めない**: C3 は数万行動く。レビューは `verify`・`verify_source`・`hand-edits.toml`・`hand-map.toml` を見る。
- **着地までの長さ**: 判定が終わるまで台帳を触る spec を止める。長引いて先に着地する変更が出ても、作り直しの手順で取り込める。
- **順位の動き**: テーマを書くと順位が動く。決まりどおりの結果なので、動いた束を完了の記録に並べるだけにする。
