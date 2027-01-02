# Brief: ukadoc-catalog-refresh

> 起票: 2026-10-22 `/kiro-discovery`（`areka-P0-script-security-level` の要件討議の議題 3・開発者「起票漏れしないか？起票するなら今しましょう」）。

## Problem

網羅台帳（`doc/ukadoc-coverage/ledger/*.toml`）の行の id は、正典の写し `doc/ukadoc-coverage/catalog.toml` に実在しなければならない（無ければ検査が `LedgerIdNotInCatalog` で落ちる）。その写しが古いので、ukadoc に後から入った項目を台帳に載せられない。

- 実例: `\![execute,filewatch]`・`\![execute,schedule-add]`・`\![execute,schedule-delete]`（ukadoc では 2.8.91 の版の印が付く）がカタログに 1 件も無い。`areka-P0-script-security-level` は、この 3 つを「外部扱いの台本では実行しない」タグとして判定の表に載せる。ところが網羅台帳には行を足せないので、ukadoc の URL を出典に書くだけになっている。
- 同じ理由で、写しの後に ukadoc に入った項目はすべて、どの spec の持ち物にもならず、台帳のどこにも現れない。報告（`report/`）の数も古い正典の上で数えている。

## Current State

- `catalog.toml` の頭: `package = "ukagaka-doc-mcp"`・`package_version = "0.2.7"`・`generated_at = "2026-08-24T04:08:57.881Z"`・`ukadoc_entries = 1749`。
- 2026-10-22 の npm の最新は `ukagaka-doc-mcp` 0.10.3。
- 道具はそろっている（`crates/ukadoc-survey`・手引き `doc/ukadoc-coverage/README.md`）:
  - `cargo run -p ukadoc-survey -- diff`: 今のカタログと新しいスナップショットの差を並べる。
  - `catalog`: カタログを作り直す。
  - `ledger-init`: 初期の台帳を作って既存の台帳へ差し込む。
  - `report`・`report-summary`・`check`。
  - スナップショットの場所は `AREKA_UKADOC_SNAPSHOT` で指定でき、無ければ既定の場所を組み立てる。
- `catalog.toml` は「機械だけが書く・手で編集しない」決まり（README）。台帳に手で行を足す道は無い。
- 網羅の見直しの `coverage-roadmap-refresh` は「ukadoc のカタログの更新」を範囲外と明記している＝今の受け皿は無い。

## Desired Outcome

- カタログが今の ukadoc（`ukagaka-doc-mcp` の最新）の写しになり、`cargo test -p ukadoc-survey` と `check` が緑のまま通る。
- 新しく増えた項目が台帳に載る。状態は実装の今の姿に合わせ、持ち主は決まるものだけ書く（例: `\![execute,filewatch]` 系 3 行の注記に、`script-security-level` の判定の表に載っていることを書く）。
- 消えた項目・id が変わった項目（アンカーの付け替え・連番のずれ）を、台帳の行と持ち主を失わずに移す。
- 報告（`report/` の 5 本）を作り直す。

## Approach

既存の道具の手順に乗せる。⑴ 最新のスナップショットを取る → ⑵ `diff` で増えた・消えた・変わった項目を数えて、要件の段で規模を決める → ⑶ `catalog` → ⑷ `ledger-init` で増えた項目を差し込む → ⑸ 消えた・変わった id の台帳の行を手で移す → ⑹ `check`・`report`・`report-summary`。

道具に足りない所（スナップショットの形が 0.2.7 から変わっていて読めない、id の付け替えを機械で追えない、など）が出たら、その直しも範囲に入れる。

## Scope

- **In**:
  - スナップショットの更新。
  - カタログの作り直し。
  - 増えた項目の台帳への差し込み。
  - 消えた・id の変わった項目の台帳の行の移し替え。
  - 報告の作り直し。
  - 写しの更新に要る道具の直し。
  - 手引き（README）のうち写しの版に触れる記述の追随。
- **Out**:
  - 新しく増えた項目の実装（各 spec が持つ）。
  - `roadmap-draft.md`・`briefing.md` の手書きの数の撮り直し（`coverage-roadmap-refresh` の持ち物）。
  - 正典の増減に自動で気付く仕組み（開発規律「買わない」）。
  - 写しの定期的な更新の運用。

## Boundary Candidates

- スナップショットの取得とカタログの作り直し（道具を回す）。
- 台帳の行の差し込みと移し替え（id の差分の扱い）。
- 道具の直し（形の変化が見つかった場合だけ）。

## Out of Boundary

- 項目の状態を「実装済み」へ上げるための実装。
- 束の帰属と優先度の組み直し（`priority-apply` の入力の見直し）。増えた項目の帰属が要るなら、要件の段で範囲を決める。

## Upstream / Downstream

- **Upstream**: なし（道具は完了 `ukadoc-survey-toolkit` ほかで着地済み）。
- **Downstream**:
  - `coverage-roadmap-refresh`（写しの後に数え直すのが安い＝本 spec が先）。
  - `script-security-level`（`\![execute,…]` 3 行の注記。完了がどちらが先でも、後から着地する方が注記を合わせる）。
  - 写しの後の正典の項目を実装する spec すべて。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**:
  - `coverage-roadmap-refresh`（同じ `doc/ukadoc-coverage/` を触る・本 spec の後に置く）。
  - `audit-ukadoc-survey`（同じ `crates/ukadoc-survey` を見直す・道具を直すことになったら照合）。
  - 台帳の行の状態や持ち主を変える spec すべて（`ledger/*.toml` の同じ行の近くを触る）。

## Constraints

- `catalog.toml` は手で書かない。直すのは道具だけ。
- 台帳の決まり: id はカタログに実在すること・id 順に並ぶこと・台帳を触ったら `cargo test -p ukadoc-survey`。
- 版は `ukagaka-doc-mcp` の公開版を使う。版を上げるときは、0.2.7 → 0.10.3 の間でスナップショットの形が変わっていないかを最初に確かめる。
- 席: 台帳の行の状態や持ち主を変える spec と同じウェーブに置かない（`coverage-roadmap-refresh` と同じ条件）。v0.1.0 の 9 本が台帳の行を動かすので、v0.1.0 の後が安い。
- 規模の見立て: 差しだいで S〜M（5〜12 タスク）。`diff` で数えるまで決めない。
- 優先度の区分: C（ukadoc の拾い残し）。

## `audit-ukadoc-survey` からの申し送り（2026-11-19・完了時の棚卸）

- **件: 今のスナップショットを道具が読めない**。`audit-ukadoc-survey` のタスク 9.2 で、この機械の既定のスナップショット（`ukagaka-doc-mcp` の `data\index.json`）に対して `cargo run -p ukadoc-survey -- catalog` と `-- diff` を回すと、`main` の道具でも見直し後の道具でも、終了コード 1・標準エラーの 1 行 `項目 id の形が違う: ukadoc:descript_balloon:charset,文字コード` で止まり、何も書き出さない。id の綴りに `,` を含む項目が増えた（スナップショットの形が 0.2.7 から変わった）ためと見られる。本文 Approach の「道具に足りない所が出たら、その直しも範囲に入れる」に当たる。`audit-ukadoc-survey` は振る舞いを変えない見直しなので直していない。

## 2026-12-03 棚卸㊼の再測定（main `75c968c7`）
- **前提の変化**: `ukagaka-doc-mcp` の最新は 0.12.6（2026-11-30 更新・`npm view` で確かめた）。手元の `%APPDATA%\npm\node_modules\ukagaka-doc-mcp\` は 0.10.3 のまま。道具（`crates/ukadoc-survey/`）・`catalog.toml`（0.2.7 の写し）・手引き `README.md` は、`audit-ukadoc-survey`（#477）とコメントの整理（#488）のほかに動いていない。今の道具は手元のスナップショットを読めない（下の申し送り）＝道具の直しは最初から範囲に入る。v0.1.0 は済み、台帳の行の状態や持ち主を書く相手は v0.2.0 の未完了（`ghost-call`・`seriko-trigger-lottery-gaps`・`element-clipping-option` など）。
- **触るファイル**: 道具＝`model.rs`（322）・`catalog/build.rs`（180）・`diff.rs`（131）・`evidence/resolve.rs`（308）と各テスト。生成物＝`catalog.toml`（1,763 行）・`report/` の 5 本。id を付け替える文書＝台帳 4 本（`shiori.toml` 16,500・`assets.toml` 8,430・`sakura-script.toml` 5,647・`property.toml` 2,719 行）・`linkage.md`・`briefing*.md`・`roadmap-draft.md`・`values.md`・`README.md`。ソースの正典の URL（書き換えるとき）。依存の追加・emo-text の席は無い。
- **規模**: 古い URL を道具が読み替える形で 12〜16、ソースの URL も書き換えるなら 16〜22（棚卸㉜のまま。0.12.6 の形しだいで 1 増えうる）。
- **先に要るもの**: 働きの上では無し。id を付け替えると台帳の全部の行が動く＝台帳に触る spec と同じウェーブに置けない（v0.2.0 の多くが相手）。`coverage-roadmap-refresh` の前。取得はネットワークの `npm` だけで、人の待ち・静かな机は要らない。
- **優先度の区分**: C（ukadoc の拾い残し）。
- **要件定義のモデル**: Opus のまま（道具の中の id の形の扱いで、新しい境目や並行の約束ではない）。
- **分割の案**: ソースの URL を書き換えない形なら切らない。書き換えるなら「道具と写しと台帳・文書の付け替え」（本 spec・12〜16）と「ソースの正典の URL の書き換え」（`ukadoc-source-url-rekey`（仮）・3〜5・単独の席）に分ける（棚卸㉜のまま）。
- **見つけた穴・古くなった記述**:
  - 本文 Current State の「npm の最新は 0.10.3」と Constraints の「0.2.7 → 0.10.3」は古い（0.12.6 まで確かめる）。Approach の「⑵ `diff` で数えて規模を決める」は、`diff` も今のスナップショットで止まるので、道具の直しと id の付け替えが先。
  - 要件の議題（持ち越し）: 古い URL を読み替えて残すか、ソースを書き換えるか。完了した spec の文書（`.kiro/specs/completed/`）の古い id は書き換えない、で良いか。
  - `doc/ukadoc-coverage/README.md` 3 行目の「全 1,749 項目」は写しの後に変わる。

## window-timed-directives からの申し送り（2026-12-20）

- 手元の目録（`doc/ukadoc-coverage/catalog.toml`・2026-08-24 の写し）は SSP 2.9.45 より古く、`OnMoveComplete` の項が無い（ukadoc には https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMoveComplete がある）。いまは `ledger/sakura-script.toml` の `\![move]` の行の注記で受け持っている。目録を取り直したら、`ledger/shiori.toml` に `OnMoveComplete` の行を足し、持ち主を `window-timed-directives`（完了）、状態を働く範囲（NOTIFY と GET・References 0〜7）に合わせる。`crates/areka-kanade/src/schedule/events.rs` の `// 正典:` のコメントも `// ukadoc:` に戻せる。

## 申し送り（`shell-descript-default-surface` より・2026-12-24）

- `sakura.`・`kero.`・`char*.seriko.defaultsurface` の 3 行は、網羅台帳のゴーストの項目からシェルの項目へ移す。持ち主は `shell-descript-default-surface` である。
- 出どころ: `shell-descript-default-surface/requirements.md`「Boundary Context」。

## 申し送り（`script-impact-tiers` より・2026-12-24）

- `script-impact-tiers` が先に着地していたら、写しの更新で増えたタグの影響の段を決め、段の表と `doc/impact-tiers.md` に行を足す。足さないと、一覧のテストが赤になる。タグでない見出しが増えたら、除く名前に足す。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。

## 申し送り（`makoto-dll-host` より・2027-01-02・着地）

- **件**: 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の説明の中には、`briefing-shiori.md` の文を貼ったものが在る。`ukadoc-survey check` は 2 つの食い違いを見つけない。片方だけを直しても緑になる。
- **決めること**: 食い違いを道具で見つけるか、直す手順として書くか。
