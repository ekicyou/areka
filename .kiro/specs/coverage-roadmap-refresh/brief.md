# Brief: coverage-roadmap-refresh

起票: 2026-09-19（`areka-P0-popup-menu-minimal` のタスク 9.4 と最終検証が「統合担当への申し送り」として残した件の受け皿・開発者指示「どこにも分類されていない問題は起票」）

## Problem

ukadoc 網羅調査の文書（`doc/ukadoc-coverage/roadmap-draft.md`・`briefing.md`）には、**日付付きの写真として書いた数**と、**常設の検査が見張っている数**が混ざっている。検査の外にある手書きの数は、spec が 1 本着地するたびに黙って偽になる。各 spec は自分の行を足すときに隣の節まで数え直しているが、「節全体の撮り直し」は 1 本の spec の範囲に収まらないので、毎回「統合担当への申し送り」として記録されるだけで**引受先の spec が無い**。申し送りは完了アーカイブへ入ると誰も読まなくなる。

## Current State

2026-09-19 の時点で確かめた事実（`areka-P0-popup-menu-minimal` の tasks.md 完了記録 9.4）:

1. `roadmap-draft.md` の「先頭ウェーブ」の節は 2026-09-13 の写真。今日数え直すと 324／84／31 は 324／62／55 になり、「バルーンの文字」の状態の分布と「63 件のうち 45 件」（今日は 22 件）も動く。各束の進行中の件数が 84 の内訳そのものなので、**部分的に直すと算術が壊れる**（該当行には「写真である」旨の注記を 1 行添えてある）。
2. `briefing.md` 5-3 の 416 件／1,333 件は日付付きの作業記録（今日は 433 件／1,316 件）。
3. 段階 B「更新」の候補 spec 名の案 `areka-P0-network-update` が、2026-09-18 に起票された実在の spec と同名（意図しない重なり・同じものを指すのか別物なのかの裁定が要る）。
4. `roadmap-draft.md` の波の欄は全行が旧編成（W13〜W17）の写し。steering `roadmap.md` は 2026-09-18 に α の段（A0〜A5）へ組み直した。
5. main が進むたびに、台帳（`ledger/*.toml`）・`briefing.md`・steering `roadmap.md` は**衝突なしで自動マージされ、手書きの数が両側の値で黙って重なる**（完了時に何度も踏んだ: PR #148／#154 の完了数の二重更新）。`areka-P0-popup-menu-minimal` の完了時にも PR #157 との間で同じ形になる見込み。

他の spec の記録に「引受先なし」として残っているもの（**本 brief では未検証**・要件段階で 1 件ずつ実在を確かめてから取り込む）:

- `linkage` の符牒 101 か所・`nar-install` の綴りの衝突・`shell-implicit-surface` からの `dev_shell` の粒度化の依頼（`ukadoc-coverage-roadmap` の完了時の残件）
- `report/summary.md` の陳腐化を見張る所見の種別が無い（`ukadoc-survey-shiori` の完了時の指摘）
- 台帳の備考の「語境界の欠陥」の記述の陳腐化（`sakura-tag-word-boundary` の完了時の指摘）
- 常設の検査は「縮退の根拠の実在」を見張っていない（`ukadoc-survey-sakura-script` の完了時の指摘）


### `areka-P0-shell-implicit-surface` からの申し送り（2026-09-20・実在を確かめたうえで）

上の「引受先なし」の一覧の 1 つ目の箇条にある 3 つ目（`shell-implicit-surface` からの `dev_shell` の粒度化の依頼）を、実測で裏取りしたうえで正式な依頼として置き直す。**依頼の中身**: 台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `ukadoc:dev_shell` と `ukadoc:manual_shell` の当該の文を項目の粒度へ割り、担当（`owner`）を `areka-P0-shell-implicit-surface` にしてほしい。

**⚠ 2026-09-20 追記**: 依頼元の `areka-P0-shell-implicit-surface` は同日に完了し `.kiro/specs/completed/areka-P0-shell-implicit-surface/` へ退避した。**完了した spec は先送りを吸収できない**ので、`owner` にその名前を書くと「もう誰も仕上げられない行」が増える（`.kiro/steering/roadmap.md` の所見 ⓑ と同じ形）。本 spec の要件段階で、⑴ 生きた引受先へ付け替えるか ⑵ 実装済みとして状態ごと畳むかを決めること。

- **なぜ本仕様が自分で足せなかったか**: 台帳の id はカタログに実在しなければならない。ところがこの 2 ページは、台帳に**ページ 1 枚の粒度でしか無い**（2026-09-20 実測＝`[entry."ukadoc:dev_shell"]` と `[entry."ukadoc:manual_shell"]` が各 1 件。`ukadoc:dev_shell_error` は別のページ）。両方とも `status = "absent"`・`owner = ""` のままである。項目の行を足すことは、カタログの側を触らずにはできない。
- **割ってほしい文（本仕様が実装し終えたもの）**: `dev_shell` 側＝⑴ 「surface○○.png という名前の画像を用意するか、surfaces.txt で複数の画像を合成する」⑵ 「surface0000.png、surface0010.png 等の様に記述しても surface0.png、surface10.png と同様に認識されます」⑶ 「surface\*.png のような名前の png 画像は、element0 より下のパーツとみなされる」⑷ コマの相手の面の指し方（アニメーション編）⑸ 「サーフェス画像では左上端の 1 ドットが透過色として表示上透過されます」⑹ 「単色で塗り潰した画像（＝全て透明表示）などを surface10.png として用意してください」。`manual_shell` 側＝⑺ 「画像左上の 1 ドット（座標 0,0）と同色の領域は透過色（抜き色）とされ、表示上透過される」⑻ 対応画像形式の注記 ⑼ 「JPEG については圧縮によって色がずれやすいため透過色と相性が悪い」。
- **担当を本仕様にしてよい根拠**: ⑴〜⑶・⑸・⑺ は実装済み（ファイル名の慣習・先頭の 0・`element0` との関係・抜き色）。⑷ も実装済み（画像だけで存在する面をコマの相手にできる）。⑹ は未確認のままで（検体 3 体に「単色で塗り潰した surface10」が 0 件）、steering `roadmap.md` の「引き受け手の居ない残り」に登記してある。⑻ と ⑼ は正典側の注意書きで、areka には画像形式ごとの分岐が無い——面の画像として名前で認めるのは `.png` だけ（要件 1.3）で、`element` 行が名指しするファイルの復号は WIC 任せ、抜き色の腕は形式によらず同じ 1 本である。**粒度を割ったあとで状態を分けられる**ようにするのがこの依頼の目的で、今のページ 1 枚の粒度では「実装済みの文と未対応の文が同じ 1 行に同居していて `absent` と表示される」状態が続く。
- **本仕様が台帳へ新しく足した行は 0 件**である。担当を登記したのは既存の 2 行（`ukadoc:descript_shell_surfaces:sometimes:1`・`…:rarely:1`）だけで、どちらも 2026-09-20 に `implemented` へ改めてある。

## Desired Outcome

- 写真の節は「いつの写真か」が機械で読める形になっているか、道具が数え直して書く形になっている（手で引き算しない）。
- 検査の外にある手書きの数の一覧があり、それぞれが「検査に入れる」「写真と明記して凍結する」のどちらかに決まっている。
- 候補名の重なりと波の欄が今の steering `roadmap.md` と矛盾していない。
- main を取り込んだときに黙って重なる数を、取り込み直後に 1 コマンドで検出できる。

## Approach

方針は「**実装側だけを見る検査を足す**」（正典の増減に自動で気付く仕組みは買わない・開発規律）。まず手書きの数の全数を洗い出し、`ukadoc-survey` の既存の判定（owner と `owner_count` の突合・報告の鮮度）と同じ型で「文書の数 vs 台帳から数えた数」を 1 本ずつ判定に入れる。入れられない数（過去の写真）は日付を添えて凍結し、検査は「日付の無い手書きの数が無いこと」を見る。

## Scope

- **In**: `doc/ukadoc-coverage/roadmap-draft.md`・`briefing.md` の手書きの数の棚卸と撮り直し・`crates/ukadoc-survey` の判定の追加・候補名の重なりの裁定・波の欄の追随。
- **Out**: 台帳の項目の状態の変更（各 spec が自分で行う）・ukadoc のカタログの更新・steering `roadmap.md` の段の組み替え。

## Boundary Candidates

- 手書きの数の棚卸（文書）
- 判定の追加（`crates/ukadoc-survey`）
- 名前と波の整合（文書＋裁定）

## Out of Boundary

- 個別 spec の台帳登記（担当欄・状態）
- 正典（ukadoc）の増減の追跡

## Upstream / Downstream

- **Upstream**: `completed/ukadoc-coverage-roadmap`・`completed/ukadoc-survey-toolkit`（道具の持ち主）。α の A0 の 3 本（`nar-install`・`popup-menu-minimal`・`default-balloon-bundle`）が main へ入った後のほうが、撮り直しが 1 度で済む。
- **Downstream**: 台帳へ登記する全 spec（完了時の「隣の節の数え直し」が要らなくなる）。

## Existing Spec Touchpoints

- **Extends**: なし（元の 2 本は完了アーカイブ）
- **Adjacent**: `areka-P0-alpha-release-signoff`（α の宣言の時点で文書が正しいこと）

## Constraints

- 文書と検査だけの spec（製品コードに触れない）。α の必須ではないが、α の 6 本が着地するたびに同じ申し送りが増えるので、A0 の着地直後が最も安い。
- 1,000 行の番人は `log-capture-kit` に住む・`ukadoc-survey` のテストは報告の鮮度も見るので、文書を触ったら `report`／`report-summary` を作り直す。
- 規模の見立て: S〜M。


---

## 2026-10-02 棚卸⑳の再測定（main `03e8d7d6`・α 完成宣言の後）

- **roadmap の覚え書き `ukadoc-coverage-custody`（仮称・brief なし）を本 spec へ合流した**（棚卸⑳の裁定）。どちらも「網羅台帳の手書きの数と持ち主が、spec が完了するたびに黙って偽になる」同じ仕組みを直す仕事で、触るファイルも同じ（`doc/ukadoc-coverage/{briefing,roadmap-draft,README}.md`・`ledger/*.toml`・`crates/ukadoc-survey/src/check/`）。2 本に分けると同じファイルを順に書き換えることになる。
- 前提（`nar-install`・`popup-menu-minimal`・`default-balloon-bundle`）はすべて完了＝着手できる。優先度 中（製品は何も壊れないが、spec が 1 本完了するたびに悪くなる。09-19 から約 4 倍）。規模 M（**14〜18 タスク**。下の ⑵⑶ を機械でまとめて書き換える前提。1 行ずつ人が裁くと 20 を超える）。
- **数え直し（main `03e8d7d6`）**。左が 09-19 の覚え書き、右が今。

| 項目 | 09-19 | 今 |
|---|---|---|
| `briefing.md` の `[[owner_completed]]`（手書きで凍結した一覧） | 14 | **14**（変わらず。検査は今も `completed/` を走査しない） |
| `completed/` の `areka-P0-*` のフォルダ | 82 | **110**（全フォルダ 213） |
| 台帳の持ち主が完了済みなのに一覧に居ない | 4 本・29 行 | **16 本・128 行**（`network-update` 30・`text-decoration-canon` 16・`baseware-root-layout` 15・`ghost-install` 13・`nar-install` 11・`popup-menu-minimal` 10・`shell-balloon-switch` 7・`balloon-font-descript-keys` 7・`charset-canon` 5・`ghost-shell-balloon-switch` 4 ほか） |
| 持ち主が完了済みで状態が `vocabulary-only`（誰も仕上げられない行） | 5 | **9**（`popup-menu-minimal` の 4 行が増えた）。ほかに `degraded` で持ち主が完了済みの行が 11 |
| `roadmap-draft.md` の `[[spec]]` が完了済みを未完として載せる | 8 | **39 行のうち 20** |
| 一度も起票されなかった仕様名（`areka-P0-seriko-runtime`・`areka-P0-balloon-loader`・`areka-P0-shiori-host-32`）を引く項目 | 107 | **107**（`assets.toml` 105・`shiori.toml` 2） |
| さくらスクリプトの台帳で持ち主が空 | 263／342 | **248／342** |
| `briefing.md` 5-3 の持ち主あり／空 | 416／1,333 | **517／1,232**（合計 1,749 は不変） |
| `roadmap-draft.md` の波の欄の旧番号（W13〜W17） | 全行 | **70 か所のまま** |

- **本文の古くなった点**: 候補名 `areka-P0-network-update` の重なり（「裁定待ち」）は、その spec が完了して自然に解けた＝`roadmap-draft.md` の記述を直すだけ。`README.md` は今も、完了済みの `ukadoc-coverage-roadmap` を「統合担当」として申し送り先に書いている。
- **合流した後の範囲**:
  1. 整合検査が `.kiro/specs/completed/` を走査する（手書きの `[[owner_completed]]` をやめるか、そこから導く）。一度も起票されなかった仕様名も検査で赤にする。
  2. 持ち主が完了済みの 128 行を、実装済みへ改めるか生きている持ち主へ付け替える（機械でまとめて）。誰も仕上げられない 9 行は裁定する（`popup-menu-minimal` の 4 行は `popup-menu-residue` へ）。
  3. 実在しない仕様名を引く 107 項目を書き換える（機械でまとめて・各名前を今の持ち主へ対応付ける）。
  4. 日付つきの数の撮り直しを道具に任せる（手で直さない）・波の欄の旧番号と `network-update` の名前の記述を直す。
  5. `README.md` の「統合担当」の指示を改める。「持ち主の居ない一覧」（`\_` の仲間の 7 件・さくらスクリプトの空の 248 行・段階が仮の 11 束）は**道具が出す一覧**にし、1 行ずつの裁定は本 spec に含めない。
  6. 取り下げ予定の `emo-text-canon-residue` を `roadmap-draft.md` の `[[spec]]` の表から外し、フォルダを片付ける（残り 1 件は `shell-balloon` が引き取り済み）。
  7. 完了 `ghost-install` が申し送った「`assets.toml` の `manual_install` の束の行の語の食い違い」を引き取る。
- **合流しない物**: 覚え書きの残り 3 つ（`present-write-coherence` の未達 40 件・正典語彙の孤児 2 件・配布物を束ねる／作る側の 3 件）は製品の穴で、台帳の番ではない＝roadmap の覚え書きに残す。
- **並べ方**: 触るのは `doc/ukadoc-coverage/` と `crates/ukadoc-survey/` だけで製品のコードと共有 0。ただし**台帳を書き換える spec とは同じウェーブに置かない**（`choice-timeout-directive`＝C1・`install-companion-reading`＝C2・`ghost-standard-balloon`＝C3・`shell-companion-balloon`＝C4 の候補は台帳の行を直す。10-03 に `install-companion-canon` を 3 本へ分けた）。


---

## 2026-10-04 棚卸㉑の再測定（main `634032f6`・C2 の着地の後）

- 規模: M（14〜18 タスク・10-02 の見立てのまま）。切る: なし。
- 前提の状態: 上流なし。単独でいつでも取れるが、台帳を書き換える spec と同じウェーブに置けない（下）。
- 数え直し（main `634032f6`・10-02 の表の続き）:

| 項目 | 10-02 | 今 |
|---|---|---|
| 台帳の持ち主が完了済みなのに `[[owner_completed]]` に居ない | 16 本・128 行 | **19 本・134 行**（`status-execution-states` 3・`translate-pipeline` 2・`choice-timeout-directive` 1 が増えた。上位は変わらず `network-update` 30・`text-decoration-canon` 16・`baseware-root-layout` 15・`ghost-install` 13・`nar-install` 11・`popup-menu-minimal` 10） |
| `briefing.md` の `[[owner_completed]]` | 14 | **14** |
| `roadmap-draft.md` の `[[spec]]` が完了済みを載せる | 39 行のうち 20 | **41 行のうち 23** |
| 一度も起票されなかった仕様名を引く項目 | 107 | **107**（`assets.toml` の `areka-P0-seriko-runtime` 78・`areka-P0-balloon-loader` 27、`shiori.toml` の `areka-P0-shiori-host-32` 2） |
| 持ち主が空（4 台帳の合計） | — | 1,231（`assets.toml` 364・`sakura-script.toml` 248・`shiori.toml` 619・`property.toml` 0） |
| `roadmap-draft.md` の波の欄の旧番号（W13〜W17）を含む行 | 70 | **70** |

- 崩れた前提／古くなった位置:
  - **`install-companion-canon` の分解は、台帳の持ち主を 1 行も動かしていない**。同 spec は要件の段で閉じ（PR#221）、台帳の `owner` に一度も登記していない（`[[spec]]` の表にも行が無い）。同 spec が直す予定だった `assets.toml` の `descript_install` の `*.directory`・`*.source.directory` の行は、今も持ち主が完了 `nar-install`・状態 `implemented` のまま（上の 134 行に含まれる）。この 2 行は後継の `install-companion-reading`（C2-⑥）が、同梱の行は `ghost-standard-balloon`（C3-⑥）・`shell-companion-balloon`（C4 の候補）が書き換える予定＝**本 spec の「持ち主の付け替え」（範囲 2）と同じ行を取り合う**。本 spec は、この 3 本が触る行を付け替えの対象から外すか、3 本の着地の後に回す。
  - **`emo-text-canon-residue` の片付け**: フォルダは `.kiro/specs/emo-text-canon-residue/` に残り、`roadmap-draft.md` の `[[spec]]` に `none = true`・`owner_count = 0` の行がある。整合検査（`crates/ukadoc-survey/tests/consistency/spec_checks.rs` の「`[[spec]]` の各名前が `.kiro/specs/` の直下か `completed/` に在ること」）が名前を見るので、表の行を消すのとフォルダを消す（または `_rejected/` へ移す）のを同じコミットで行う。台帳の `owner` には 0 行＝それ以外の片付けは無い。残り 1 件を引き取った `shell-balloon` は完了した。
  - **brief の「検査は今も `completed/` を走査しない」は半分だけ正しい**。整合検査（`crates/ukadoc-survey/tests/consistency/documents.rs`）は既に `.kiro/specs/completed/` の直下を集めており、`spec_checks.rs` の判定 2 つ（`[[spec]]` の名前の実在・`[[owner_completed]]` の行が本当に完了済みか）で使っている。無いのは「台帳の `owner` が完了済みなのに `[[owner_completed]]` に居ない」を赤にする判定。範囲 1 は新しい集め方を作るのでなく、この判定を 1 本足す形で済む。
  - `briefing.md` の数（5-3）は `status-execution-states`・`translate-pipeline`・`choice-timeout-directive` が手で動かした（`git log 03e8d7d6..` で `doc/ukadoc-coverage/` を触ったのはこの 3 本）。
- 触るファイル（並走の照合用）:
  - `doc/ukadoc-coverage/{briefing.md, briefing-*.md, roadmap-draft.md, README.md}`
  - `doc/ukadoc-coverage/ledger/{assets,shiori,sakura-script}.toml`（持ち主の付け替え・実在しない名前の書き換え）
  - `doc/ukadoc-coverage/report/*.md`（作り直し）
  - `crates/ukadoc-survey/tests/consistency/{spec_checks.rs, documents.rs, documents_non_vacuity.rs}`（判定の追加）・必要なら `crates/ukadoc-survey/src/documents/`
  - `.kiro/specs/emo-text-canon-residue/`（消すか移す）
- **同じウェーブに置けない相手**（台帳の行を直す未完了 spec・C2〜C3 の今の並び）: `install-companion-reading`（C2-⑥・`assets.toml`）・`mouse-drag-events`（C2-⑦・`shiori.toml` の `OnMouseDragStart`・`OnMouseDragEnd`）・`ghost-standard-balloon`（C3-⑥・`assets.toml` の `balloon`・`default.balloon.path` と同梱の行）。ほかに台帳の `owner` に名前を持つ未完了 spec（`property-catalog-lists` 120 行・`currentghost-property-tree` 64・`anchor-tag-canon` 61・`choice-marker-styling` 39・`balloon-canon-residue` 26 ほか）は、着手した時点で同じ扱いになる。C3 の残りでは `balloon-font-file`（C3-②・`assets.toml` の `font.name` と `sakura-script.toml` の `\f[name]` を着手時に確かめる＝直す見込み）も台帳を触りうる。`surface-element-nesting`・`balloon-lifecycle-events`・`mcp-*` の 3 本の brief は台帳に触れていない（`animated-image-decode` は状態を読むだけ）。並べるなら C3 の着地の後の、台帳を触る spec が 1 本も走らない席。
- 議題（答えで作業が変わるものだけ）: 
  1. 上の `descript_install` の行（後継 3 本が触る）を本 spec の付け替えから外してよいか（外せば後継 3 本と並べやすいが、134 行の一部が残る）。
- 見つけた穴: なし（製品の穴ではない）。


## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: M（14〜18 タスク）。切る: なし。
- 前提の状態: 上流なし。台帳の行を直す spec が 1 本も走らない席なら今すぐ取れる。
- 数え直し（main `f26aa1c1`・10-04 の表の続き）:

| 項目 | 10-04 | 今 |
|---|---|---|
| 台帳の持ち主が完了済みなのに `[[owner_completed]]` に居ない | 19 本・134 行 | **20 本・136 行**（`mouse-drag-events` の 2 行〔`shiori.toml` の `OnMouseDragStart`・`OnMouseDragEnd`〕が増えた。上位は変わらず） |
| `briefing.md` の `[[owner_completed]]` | 14 | **14** |
| `roadmap-draft.md` の `[[spec]]` が完了済みを載せる | 41 行のうち 23 | **42 行のうち 24**（`mouse-drag-events` の行が足されて完了した） |
| 一度も起票されなかった仕様名を引く項目 | 107 | **107**（`assets.toml` の `areka-P0-seriko-runtime` 78・`areka-P0-balloon-loader` 27、`shiori.toml` の `areka-P0-shiori-host-32` 2） |
| 持ち主が空（4 台帳の合計） | 1,231 | **1,229**（`assets.toml` 364・`sakura-script.toml` 248・`shiori.toml` 617・`property.toml` 0） |
| `roadmap-draft.md` の波の欄の旧番号（W13〜W17）を含む行 | 70 | **70** |

- 崩れた前提／古くなった位置:
  - C3 で台帳を触ったのは 3 本: `install-companion-reading`（`assets.toml` の `descript_install` の同梱の 2 行の備考を書き換えた。持ち主の欄は完了 `nar-install` のまま＝自分の名前を登記していない）・`animated-image-decode`（`assets.toml` の `overlay` 以外の描き方の行に注記 1 行）・`mouse-drag-events`（`shiori.toml` の 2 行に自分を持ち主として登記して完了＝上の 136 行に入った）。`briefing.md`（手書きの数）・`roadmap-draft.md`（`[[spec]]` の行）・`report/`（作り直し）を動かしたのは `mouse-drag-events` だけ。
  - 棚卸㉑の議題 1 の「後継 3 本」のうち `install-companion-reading` は着地した。残る `ghost-standard-balloon`（C4 の予定）・`shell-companion-balloon` が `descript_install` の同梱の行を書き換える。
  - `emo-text-canon-residue` のフォルダは今も在り、`roadmap-draft.md` の `[[spec]]` の行も残っている（片付けは本 spec の範囲 6 のまま）。
  - 台帳に触れると書く未完了の brief は 40 本を超える（`grep` で `ledger/` か「網羅台帳」を含む brief）。「台帳を触る spec が 1 本も走らない席」は今後さらに取りにくくなる。同じ行を取り合わない組なら同じウェーブに置ける決まり（roadmap のウェーブ編成の許す重なり）に寄せて、本 spec が直す行の一覧を要件の段で先に固め、並ぶ spec の行と照合する形が現実的。
- 触るファイル（並走の照合用）: 棚卸㉑のまま＝`doc/ukadoc-coverage/{briefing.md, briefing-*.md, roadmap-draft.md, README.md}`・`ledger/{assets, shiori, sakura-script}.toml`・`report/*.md`（作り直し）・`crates/ukadoc-survey/tests/consistency/{spec_checks.rs, documents.rs, documents_non_vacuity.rs}`・`.kiro/specs/emo-text-canon-residue/`。
- 議題（答えで作業が変わるものだけ）: 棚卸㉑の議題 1（`descript_install` の行を外すか）。加えて、「台帳を触る spec が走らない席」を待つか、直す行の一覧を先に固めて行の重なりで照合する形に改めるか。
- 見つけた穴: なし（製品の穴ではない）。

## `areka-P0-ghost-standard-balloon` からの申し送り（2026-10-07・完了時の棚卸）

- 台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `descript_ghost` の `balloon`（実装済み）と `default.balloon.path`（縮退）の 2 項目は、備考の束の説明が「束: 既定で着せる吹き出し・読む経路が無い（先に要る仕組み: ゴーストとシェルの descript の転記層）」のまま。`ghost-standard-balloon` で読む経路ができたので、小分類「読む経路が無い」と「先に要る仕組み」はもう現状ではない。`ghost-standard-balloon` は束の組み替えを自分の範囲の外として触らなかった（束の名前と順位は `linkage.md`・`briefing.md` の数と結び付いている）。
- 本 spec で束の説明を撮り直すとき、`priority` の付け直しと一緒にこの 2 行の小分類を直す。束「既定で着せる吹き出し」のほかの項目（シェルの descript の `balloon` など）が読む経路を持たないままかも、同じときに数え直す。

## `areka-P0-animated-image-playback` からの申し送り（2026-10-07・完了時の棚卸）

- `doc/ukadoc-coverage/briefing-assets.md` の「SERIKO/MAYUNA 世代別対応表」は「手で書いていない」「貼ったものと作り直したものが 1 バイトも違わない」と書くが、常設の検査の外にあり、`element-base-method`（2026-10-05）の時点から台帳 `ledger/assets.toml` と食い違ったまま。`animated-image-playback` が `always` を縮退へ移した分も載っていない。
- 本 spec で、写しを撮り直すか、日付付きの写真と明記するか、検査に入れるかを決める。

## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- **数え直し**（main `ee3af616`・10-05 → 今）: 持ち主が完了済みなのに `[[owner_completed]]` に居ない＝20 本・136 行 → **24 本・150 行**（C4 で `open-external-tags` 6・`balloon-lifecycle-events` 4・`self-alpha-declaration` 2・`ghost-standard-balloon` 2・`choice-script-prefix` 1 が増えた）／ `[[owner_completed]]` 14 のまま ／ `roadmap-draft.md` の `[[spec]]` は 42 行のうち 24 → **48 行のうち 29** が完了済み ／ 一度も起票されなかった仕様名を引く項目 **107** のまま（`assets.toml` 78＋27・`shiori.toml` 2）／ 持ち主が空 1,229 → **1,217**（`assets.toml` 359・`sakura-script.toml` 241・`shiori.toml` 617）／ 旧い波の番号を含む行 70 → **69** ／ 持ち主が完了済みで状態が `vocabulary-only` 9・`degraded` 11 → **15** ／ `completed/` の `areka-P0-*` は 150。
- **前提の変化**: C4 で台帳を触ったのは 7 本（`element-base-method`・`open-external-tags`・`self-alpha-declaration`・`ghost-standard-balloon`・`choice-script-prefix`・`animated-image-playback`・`balloon-lifecycle-events`）。7 本とも、台帳の行のほかに手書きの数の文書（`briefing.md` か `briefing-*.md`）と `roadmap-draft.md` を書き換えた。`crates/ukadoc-survey/` に入った変更は 0。
- **触るファイル**: 棚卸㉒のまま（`doc/ukadoc-coverage/{briefing.md, briefing-*.md, roadmap-draft.md, README.md}`・`ledger/{assets,shiori,sakura-script}.toml`・`report/*.md`〔作り直し〕・`crates/ukadoc-survey/tests/consistency/{spec_checks.rs, documents.rs, documents_non_vacuity.rs}`・`.kiro/specs/emo-text-canon-residue/`）。同じフォルダの `linkage_checks.rs` は 944 行・`checks.rs` は 893 行＝判定を足す先にしない。
- **規模**: M（14〜18）のまま。切らない（10-02 に 2 本を 1 本へまとめた spec）。
- **「台帳の行を直す spec と同じウェーブに置かない」は要るか**: 台帳の行だけなら、行の重なりで照合する形に狭められる（本 spec が直すのは、持ち主が完了済みの 150 行と、起票されなかった名前を引く 107 項目。生きている spec が持ち主の行〔`property-catalog-lists` 120・`currentghost-property-tree` 64・`anchor-tag-canon` 61・`choice-marker-styling` 39・`balloon-canon-residue` 22 ほか計 14 本〕とは別の行）。**狭められないのは手書きの数の文書**: 行の状態か持ち主を変える spec は、必ず `briefing.md`・`briefing-*.md`・`roadmap-draft.md` の同じ数の行を書き換える（C4 の 7 本とも）。この 3 つは許す重なりに入っていない。だから決まりは「行の状態・持ち主を変える spec と同じウェーブに置かない（備考だけ直す spec は可）」までしか緩められない。本 spec が着地して数が道具の出力になれば、以後は行の重なりだけで足りる。
- **取り合いそうな行**: `assets.toml` の `areka-P0-seriko-runtime` を引く 78 項目は、シェルの element の列（`seriko-trigger-intervals`・`draw-methods-canon`・`animated-image-import` ほか）が状態を変える行と重なりうる。`descript_install` の同梱の行は `shell-companion-balloon`、`popupmenu` の 4 行は `popup-menu-residue`。要件の段で直す行の一覧を先に出して照合する。
- **測定の仕事ではない**（重い回 0）。
- **先に要るもの**: なし。
- **優先度の区分**: C（ukadoc の網羅台帳の番・製品は壊れない。spec が 1 本完了するたびに悪くなる）。
- **要件定義のモデル**: Fable（誰も仕上げられない行の裁定・議題 2 件＝開発者の判断の分かれ目）。
- **分割の案**: なし。
- **見つけた穴・古くなった記述**: 上の 2 つの申し送り（束「既定で着せる吹き出し」の小分類・`briefing-assets.md` の対応表）は今も生きている。`doc/ukadoc-coverage/README.md` は今も、完了済みの `ukadoc-coverage-roadmap` を「統合担当」として申し送り先に書く。台帳に触ると書く未完了の brief は 40 本。

## `areka-P0-anchor-tag-canon` からの申し送り（2026-10-10・完了時の棚卸）

出どころは `completed/areka-P0-anchor-tag-canon/tasks.md` の Implementation Notes（6.3）。`anchor-tag-canon` は自分の持ち物の 4 行（さくらスクリプト 2・SHIORI 2）を実装済みへ移し、数を合わせた。下の 4 件は、節や群の全体の撮り直しになるので触らなかった。

1. **`shiori.toml` の未対応の行の共通の備考**: 台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の未対応のイベントの行は、備考に「ゴーストが `\q` の選択肢 ID にこの名前を書いた場合だけは別」と書く（字面「名前を書いた場合だけは別」で引いて 210 行。言い回しの違う「名前を書いた場合だけは、」が別に 3 行。2026-10-10 の数え。未対応のイベントは 234 件）。`anchor-tag-canon` で、`\_a[On…]` のアンカーからも任意の名前のイベントを送れるようになったので、「だけ」はもう正確でない。文面の正本は `briefing-shiori.md` の群の文面（索引の前置きと各群の備考）。本 spec で、群の文面と台帳の行をまとめて直す（1 行ずつ手で直さない）。
2. **済んだ裁定の候補**: `roadmap-draft.md` の裁定候補 W-2「`areka-P0-anchor-tag-canon` を繰り上げるか、宛先を 1 件だけ移すか」と、`briefing.md` の改訂候補の表の同じ行（2 行目）は、その spec が完了したので用が済んだ。候補から外すか、済んだと書く。
3. **裁定ではない読み 2 つ**（2026-10-10 に `anchor-tag-canon` のタスク 6.3 が `roadmap-draft.md` に置いた。本文にも「裁定ではない・次の棚卸で確かめる」と書いてある）:
   - `anchor-tag-canon` の束を「バルーンのリンク」から「会話」へ替えた（持ち物 4 件が会話 3・リンク 1。文書の決まり「いちばん多くを含む束」に従った）。
   - 段階 A の表の束「バルーンのリンク」の引受先の案を `anchor-style-canon` にした（束の構成 60 件のうち未対応の 59 件の全数を持つ）。
   - 本 spec で、2 つとも確かめて、裁定として置くか直す。
4. **調査の時点の表**: `briefing-shiori.md` の未対応の群の項目の一覧は、`OnAnchorSelect`・`OnAnchorSelectEx` を今も載せている（「`A3`／掛け合い（12）」の行）。`briefing-sakura-script.md` の、brief の主張と台帳の担当を突き合わせた表も、`\_a` の行を調査の時点のまま（台帳の担当が空・主張している brief が `anchor-tag-canon`）載せている。日付つきの写真と明記するか、撮り直すかを、ほかの写真の節と同じ決めで扱う。

## `areka-P0-seriko-trigger-intervals` からの申し送り（2026-10-10・完了時の棚卸）

出どころは `completed/areka-P0-seriko-trigger-intervals/tasks.md` の Implementation Notes（8・検証の項）。`seriko-trigger-intervals` は自分の持ち物の 3 行（`runonce:1`・`periodic_2c_6570_5024:1`・`talk_2c_6570_5024:1`）を実装済みへ移し、`always:1` の持ち主を `seriko-interval-combinations` へ付け替えて、数を合わせた。下の 4 件は、道具と文書の決まりの側の話なので触らなかった。

1. **報告の道具が行末を LF で書き出す**: `cargo run -p ukadoc-survey -- report` と `-- report-summary` は、`doc/ukadoc-coverage/report/*.md` の 5 本を LF で書き出す。作業ツリーは CRLF なので、作り直すたびに手で CRLF へ戻すことになる（戻さないと、5 本の全行が差分に出る）。台帳の行を動かす spec は必ず報告を作り直すので、毎回同じ手間が掛かる。道具の側で、今あるファイルの行末に合わせて書くようにする。
2. **台帳の項目を `implemented` へ移すときに見張りが求めるものが、どこにもまとめて書かれていない**: 見張り（`cargo test -p ukadoc-survey`）は、台帳の行と `roadmap-draft.md` のほかに、⑴ 項目ごとの正典の URL のコメント（ソースに `// ukadoc: <URL>` を 1 行）⑵ `briefing.md` の `[[barrier]]` の数 ⑶ 報告の作り直し、を求める。`seriko-trigger-intervals` の設計は `assets.toml` と `roadmap-draft.md` しか挙げておらず、実装の 1 回目は範囲の外として止まった（要件「見張りを緑に保つ」の内側として境界を広げて通した）。`doc/ukadoc-coverage/README.md` に「項目の状態を動かすときに触る所」の一覧を置く。
3. **手書きの数が、2 つの枝で同じ誤った値になり、git が黙って通した**: 2026-10-10 に `anchor-tag-canon` と `seriko-trigger-intervals` がそれぞれ `roadmap-draft.md` の `[[spec]]` の行を 1 行足し、どちらも行数を「49 行」と書いた。枝を合わせたとき、数の文は衝突せず、実数は 50 だった（合わせた後に数え直して「50 行」の文を足してある。前の段落の「49 行」は、その時点の記述として残っている）。行数・束を持つ行の数・`[briefs].count` は検査が `[[spec]]` の塊から導けるので、手で書く数を減らすか、検査が数えて比べる形にする。
4. **触っていない古い記述**（どれも検査の外にある）:
   - `briefing-assets.md` の「表に添える 4 つの注記」の ⑵ の「駆動する 2 語の一方であるこの綴り」（同じ節の ⑴ は 8 語と書き直してある）。同じ節の ⑶⑷ に残る行番号つきの参照（`method.rs:130` など）。
   - `roadmap-draft.md` の `[[spec]]` の `areka-P0-seriko-trigger-intervals` の行の `wave = "C5 の候補"`（正本のロードマップでは C5 の ② で、2026-10-10 に着地した）。
   - 束「サーフェスアニメーション」の、段階の表の「依存する既存 spec」の欄に `areka-P0-shell-implicit-surface`（2 件）が載っていない。
   - 台帳 `assets.toml` の `endtalk`・`starttalk`・`never`・`yen-e` の 4 行（持ち主は空）と `animation*.interval,インターバル` の行の備考が、動く間隔の語を「2 語だけ」「4 つ」と書いたまま（今は 8 語。詳しくは `seriko-interval-combinations` の brief の同じ日の申し送り）。

## 2026-10-16 棚卸㉖の再測定（main `4cf510c1`）

- 前提の変化: ウェーブ C7 の 8 本は、網羅の文書と台帳（`doc/ukadoc-coverage/`）と見張りの道具（`crates/ukadoc-survey/`）に 1 行も触っていない。棚卸㉓（10-10）の後に台帳を動かしたのは `anchor-tag-canon` と `seriko-trigger-intervals` の 2 本だけで、どちらもこの brief に申し送りの節を足してある。
- 数え直し（main `4cf510c1`）: 持ち主の spec が完了したのに完了の表（`briefing.md` の `[[owner_completed]]`・14 本のまま）に居ない＝24 本・150 行 → **26 本・157 行**（`anchor-tag-canon` 4・`seriko-trigger-intervals` 3 が増えた）／ `roadmap-draft.md` の spec の表は 48 行のうち 29 → **50 行のうち 31** が完了済み／ 持ち主が空の行は 1,217 → **1,212**。
- 古いまま残っているもの（どれも今も確かめた）: `roadmap-draft.md` の `seriko-trigger-intervals` の行の「C5 の候補」（826 行目）・裁定の候補 W-2（1670 行目）・台帳 `shiori.toml` の「名前を書いた場合だけは別」の 210 行・`doc/ukadoc-coverage/README.md` の申し送り先が完了済みの `ukadoc-coverage-roadmap` のまま。
- 新しく古くなったもの: steering は 10-15 に「ウェーブ」から「版の段」（v0.0.3〜）へ並べ方を替え、「α」の語もやめた。`roadmap-draft.md` の spec の表の「波」の欄は 50 行とも古い名前のまま（W13 8・W14 6・W15 5・W16 4・A0 3・「α 後」1 ほか）。直すなら版の番号へ写す形になる。
- 触るファイル: 棚卸㉓のまま（`doc/ukadoc-coverage/` の `briefing*.md`・`roadmap-draft.md`・`README.md`・台帳 3 本・作り直す報告、`crates/ukadoc-survey/tests/consistency/` の `spec_checks.rs` 660 行・`documents.rs` 392 行・`documents_non_vacuity.rs` 766 行）。足す分: 申し送りの「報告の道具が行末を LF で書く」を直すなら `crates/ukadoc-survey/src/` の報告を書き出す所。`linkage_checks.rs` 944 行・`checks.rs` 893 行には足さない。
- 規模: 16〜20 タスク（棚卸㉓の 14〜18 の後に、申し送りが 2 節・8 件増えた。道具の直しと「状態を動かすときに触る所」の一覧を含む）。新しい依存は足さない。人の手の確かめ・静かな机・前後の全体テストの比べは要らない。
- 先に要るもの: なし（先頭）。今の版の 2 本の brief は台帳と網羅の文書に触ると書いていない＝ファイルは重ならない。ただし上限 20 が `user-data-root` の下限 12 を超えるので、今の版の席には入らない。
- 優先度の区分: C（網羅台帳の番・製品は壊れない）。
- 要件定義のモデル: Opus に改める（棚卸㉓は Fable）。決めることは台帳の行と文書の扱いで、開発者の決めごとは多いが、新しい境目・並行の保証・先例の無い骨格の分かれ目のどれにも当たらない。
- 分割の案: 要件の段で 20 を超えたら、「数を道具の出力にする（`ukadoc-survey` の道具と見張り）」と「台帳の行と文書の撮り直し」の 2 本に分ける。超えなければ 1 本のまま。
- 見つけた穴・古くなった記述: 上の「波」の欄。`briefing-property.md` は 1,047 行（文書なので 1,000 行の見張りの外だが、撮り直しで足すなら別の文書へ）。

## 2026-10-22 棚卸㉘の再測定（main 52b014de）
- 前提の変化: 10-16 の後に網羅の文書と台帳（`doc/ukadoc-coverage/`）を動かしたのは 4 本（`emily-ghost-verification`・`move-canon`・`zorder-scope-inversion`・`mcp-reload`）。見張りの道具 `crates/ukadoc-survey/` への変更は 0。
- 数え直し（main 52b014de）:
  - 持ち主の spec が完了したのに完了の表（`briefing.md` の `[[owner_completed]]`・14 本のまま）に居ない＝26 本・157 行 → **28 本・168 行**。
  - `roadmap-draft.md` の spec の表は 50 → **52 行**。持ち主が空の行は 1,212 → **1,203**。一度も起票されなかった仕様名を引く項目は 107 のまま（`assets.toml` 105・`shiori.toml` 2）。
  - 台帳 `shiori.toml` の「名前を書いた場合だけは別」は 210 → 209 行。裁定の候補 W-2 と、`doc/ukadoc-coverage/README.md` の申し送り先が完了済みの `ukadoc-coverage-roadmap` のまま（280・310 行ほか）なのも残る。
- 触るファイル: 棚卸㉖のまま（`doc/ukadoc-coverage/` の `briefing*.md`・`roadmap-draft.md`・`README.md`・台帳 3 本・作り直す報告、`crates/ukadoc-survey/tests/consistency/` の `spec_checks.rs` 660・`documents.rs` 392・`documents_non_vacuity.rs` 770 行）。`linkage_checks.rs` 944・`documents_checks.rs` 773 行には足さない。
- 規模: 16〜20 タスク（変わらず）。
- 先に要るもの: 無し。
- v0.1.0 との重なり: 大きい。v0.1.0 の brief のうち 9 本（`script-security-level`・`pasta-in-windows-verification`・`stay-on-top-directives`・`window-link-directives`・`script-small-tags`・`descript-window-keys`・`mouse-click-wheel-events`・`shell-mouse-cursor`・`popup-menu-shell-look`）が台帳の行を動かすと書く。台帳の別の行なら許すが、行の状態を動かす spec は `briefing.md`・`briefing-*.md`・`roadmap-draft.md` の手書きの数を同じ時に書き換える（許す重なりの外）。＝v0.1.0 の間は、この 9 本のどれも走らないウェーブにしか入らず、上限 20 も大きい。v0.1.0 の後に回すのが素直。
- 1 本だけの席: 取らない。人の待ち・静かな机・前後の全体テストの比べ: 要らない（開発者に決めてもらう議題はある）。
- 優先度の区分: C（網羅台帳の番・製品は壊れない）。
- 要件定義のモデル: Opus（棚卸㉖のまま）。
- 分割の案: 棚卸㉖のまま（要件で 20 を超えたら「数を道具の出力にする」と「台帳の行と文書の撮り直し」に分ける）。
- 見つけた穴・古くなった記述: v0.1.0 の後の見直し `audit-ukadoc-survey` が `crates/ukadoc-survey/` の全部を持つ＝同じウェーブに置かない。この spec が見張りを足すので、見直しは後のほうが二度手間が無い（どちらを先にするかは、見直しを並べる棚卸で決める）。

## 2026-10-22 `ukadoc-catalog-refresh` の起票（`/kiro-discovery`）

- 本 spec が範囲外とする「ukadoc のカタログの更新」は、新しく起票した `ukadoc-catalog-refresh` が持つ（`script-security-level` の要件討議の議題 3）。
- 並び: `ukadoc-catalog-refresh` を先に着地させる。写しを新しくしてから手書きの数と持ち主を数え直す方が安い。席の条件は本 spec と同じ。

## 2026-10-23 棚卸㉙の再測定（main aa8da8a7）
- **前提の変化**: 10-22 の後に網羅の文書と台帳を動かしたのは 3 本と道具の手入れ 1 本＝`window-link-directives`・`script-security-level`・`pasta-in-windows-verification` と、未着手の spec の名前から `areka-P0-` を外した PR#362（台帳 4 本と `roadmap-draft.md` の持ち主の名前を機械で書き換えた）。見張りの道具 `crates/ukadoc-survey/` の中身は、名前を外したテストの値だけ。
- **数え直し**（棚卸㉘と同じ数え方で 52b014de を数え直して 28 本・168 行・1,203 行と一致することを確かめてから数えた）: 持ち主の spec が完了したのに完了の表（`briefing.md` の `[[owner_completed]]`・14 本のまま）に居ない＝28 本・168 行 → **30 本・180 行**。持ち主が空の行は 1,203 → **1,151**。台帳 `shiori.toml` の「名前を書いた場合だけは別」は 209 行のまま。裁定の候補 W-2 は `roadmap-draft.md` の 1913 行目（前は 1670 行目）に残る。`doc/ukadoc-coverage/README.md` 280・310 行目の申し送り先が完了済みの `ukadoc-coverage-roadmap` なのも残る。
- **`ukadoc-catalog-refresh` との順（強まった）**: 同 spec の 10-23 の測りで、新しい写し（0.10.3）は項目の id と URL の書き方が変わっていると分かった（今の id 1,749 件のうち一致は 65 件）。写しを新しくすると、台帳 4 本の全行・`linkage.md`・`briefing*.md`・`roadmap-draft.md` の id が付け替わる＝本 spec が触るファイルを全部書き換える。先に本 spec を済ませると、数え直しと文書の撮り直しが付け替えでもう一度動く。**本 spec は `ukadoc-catalog-refresh` の着地の後**（起票の時の並びのまま・理由が強まった）。
- **触るファイル**: 棚卸㉘のまま＝`doc/ukadoc-coverage/` の `briefing*.md`（`briefing.md` 2,594 行ほか）・`roadmap-draft.md`（1,969）・`README.md`（598）・台帳 4 本・作り直す報告、`crates/ukadoc-survey/tests/consistency/` の `spec_checks.rs`（660）・`documents.rs`（392）・`documents_non_vacuity.rs`（770）、報告を行末 CRLF で書くなら `crates/ukadoc-survey/src/report/` の書き出し。`linkage_checks.rs`（944）・`checks.rs`（893）・`documents_checks.rs`（773）には足さない。製品のソースには触らない。
- **規模**: 16〜20 タスク（変わらず）。
- **先に要るもの**: `ukadoc-catalog-refresh`（上のとおり・働きの依存ではなく、同じファイルを二度書き換えない順）。ネットワーク・静かな机・前後の全体テストの比べは要らない。開発者に決めてもらう議題（誰も仕上げられない行の扱い）はあるが、着手を止める待ちではない。
- **v0.1.0 との重なり**: 台帳の行を動かすと書く v0.1.0 の brief は 10 本（`stay-on-top-directives`・`script-small-tags`・`descript-window-keys`・`mouse-click-wheel-events`・`shell-mouse-cursor`・`popup-menu-shell-look`・`mcp-scope-rect-property`・`shell-scale-linkage`・`balloon-scroll-arrows`・`balloon-communicatebox`）。行の状態を動かす spec は手書きの数の文書も同じ時に書き換える（許す重なりの外）＝v0.1.0 の後に回すのが素直なまま。
- **優先度の区分**: C（網羅台帳の番・製品は壊れない）。
- **要件定義のモデル**: Opus（台帳の行と文書の扱いの決めごとで、新しい境目・並行の約束・前例の無い骨格の分かれ目のどれにも当たらない）。
- **分割の案**: 棚卸㉖のまま（要件で 20 を超えたら「数を道具の出力にする」と「台帳の行と文書の撮り直し」に分ける）。
- **見つけた穴・古くなった記述**:
  - この brief の申し送りの節が引く id（`runonce:1`・`periodic_2c_6570_5024:1` などの書き方）は、`ukadoc-catalog-refresh` の後は古い書き方になる。要件の段で新しい id で引き直す。
  - `audit-ukadoc-survey`（見直し）とは `crates/ukadoc-survey/` で重なる＝同じウェーブに置かない（棚卸㉘のとおり）。

## 2026-10-29 `real-run-log-noise` の要件討議からの申し送り
- 範囲 6 で `emo-text-canon-residue` を片付けても、同梱バルーン `emo2-kakukaku` が起動のたびに出す `WARN`「折返し基準が描画範囲の外に解決された」（`wrap_threshold=254.0`・`inline_limit=240.0`）は消えない。これは装着 1 回につき 1 件の、同梱バルーンの粗さを知らせる**正しい警告**として残すと決めた（開発者 2026-10-29 一括承認・`real-run-log-noise` の討議 5）。片付けのときに「持ち主の居ない警告」と読み違えて消さないこと。

## audit-parsers-sakura の申し送り（2026-11-06 同 spec のタスク 8.1 の `/kiro-discovery` で追記）

台帳の事実違いと古い名指しを、新しい spec にせず、網羅台帳の数と記述が黙って偽になるのを止める本 spec へ 1 件で足した（区分 B 相当・文書だけ・コードは触らない）。出どころは `audit-parsers-sakura` の tasks.md の Implementation Notes「8.1 への申し送り（7.5 のレビュー）」と「完了の棚卸への申し送り（7.3 のレビュー）」。

- **追記の件: bindgroup の既定の欄の状態が事実と違う**。`doc/ukadoc-coverage/ledger/assets.toml` の kero の行（4754 行目あたり）は `vocabulary-only`・「壊れ方: 黙って壊れる」「この欄を読む本番の経路が無い」と書く。けれど本番は `crates/areka/src/emo2_boot/assets.rs` 414 行目の `DefaultBinds::from_groups`（`crates/areka-seriko/src/bind.rs` 59 行目）で、スコープ 1（kero）の `default_on` を当てている。sakura・`char*` の行も同じ形かを確かめ、状態を `implemented` などへ直す。状態を変えると `briefing-assets.md` と survey の数えも動く（本 spec の「検査の外の手書きの数」の実例）。
- **古い名指し**: 消えた関数 `emo2_boot::assets::default_bind_ids` を名指す行が台帳に 54 か所（2026-11-06 grep・4284 行目の `char*`・5598 行目の `sakura`・4417〜5995 行目の決まり文句・8050 行目）と `doc/ukadoc-coverage/briefing-assets.md` 344 行目にある＝`DefaultBinds::from_groups` へ。briefing の `prescan.rs:57`（今は 43 行目）は行の番号でなく名で指す形へ。`briefing-assets.md` の 255・367・369・432・448・533 行目は、`audit-parsers-sakura` のタスク 7.3 で消えた `package::resolve` を今の姿として書いている＝今の読み口へ書き直す。台帳 `doc/ukadoc-coverage/ledger/assets.toml` にも消えた `package::resolve` を名指す行が 50 行ある（2026-11-06 grep・2566・2631・2741・2773 行目ほか）＝`package::resolve_with_shell`／`package::shiori_dir` へ。
- **規模**: +1〜2 タスク（M 14〜18 → 15〜20）。台帳の行の状態を変えるので、本文どおり台帳の行の状態や持ち主を変える spec とは同じウェーブに置かない。

## `audit-ukadoc-survey` からの申し送り（2026-11-19・完了時の棚卸）

`audit-ukadoc-survey`（`crates/ukadoc-survey/` の見直し・完了）が、自分の要件の確定 1（今の入力から書き出すファイルの中身を 1 バイトも変えない）のために直さずに残した件と、文書の古い点。報告の作り直しと `tests/consistency/` を持つ本 spec へ件として足す。

- **件: ドメイン別報告の見出しと全体報告の 1 文が、実データの 8 束で事実と違う**（かけ直し 5 回目 G3-1 の ⒝）。ドメイン別報告（`report/<ドメイン>.md`）の節「ドメイン内で関連が閉じている束」は、その台帳の `links` だけで束を組む（`report/domain.rs`）。ほかの台帳からその束の id へ関連が入ると、全体報告（`report/summary.md`）ではその束はドメインを跨ぐより大きな束の一部になる（束 id は構成 id の最小値なので、入ってくる側の id が小さければ別の束 id に、そうでなければ同じ束 id のまま中身が増えて載る）。2026-11-19 の実データでは 8 束がこの形で、7 束は束 id も変わる（例: `report/shiori.md` の `ukadoc:list_plugin_event:OnInstallComplete:1` の束）。全体報告の「ドメインの中で閉じている束は、それぞれのドメインの報告に載ります」の 1 文も同じ。`audit-ukadoc-survey` では注記（`report/bundle.rs`・`domain.rs`・`summary.rs`）と `doc/ukadoc-coverage/README.md` だけを事実どおりに直した。見出しと 1 文を直す（例:「この台帳の links の中で閉じている束」）か、ドメイン別報告もほかの台帳から入る関連を見る形に変えるかを本 spec で決め、報告 5 本を作り直し、見出しの綴りを名指すテスト（`tests/consistency/documents_checks.rs` ほか）を追随させる。出力を変えるので、どちらの形にするかは要件の段の議題。
- **件: 調査文書の古い点 2 つ**（同 spec の Implementation Notes 6.2・8.2）。`doc/ukadoc-coverage/briefing-sakura-script.md` の「15 種類の所見」と消した種類（`UnknownTheme`）の但し書きは調査した時点の記録として残したが、今のことのように読める節がある（今の所見の種類は 13）。`doc/ukadoc-coverage/briefing-property.md` の census の説明（「名指しで固定」・`checks.rs:239` の行番号つきの名指し）は古い。
- **見直し（Revalidation）**: `crates/ukadoc-survey/tests/consistency/` のファイルの行数と関数の名前が大きく変わった（同 spec で 1 回目からのかけ直しを 6 回直した）。本 brief が行数つきで名指す `documents_non_vacuity.rs`・`spec_checks.rs`・`documents.rs`・`linkage_checks.rs`・`checks.rs` は着手のときに測り直す。`RepoData::load()`・`Documents::load()` は実データを 1 回だけ読む `&'static` を返す形になった。

## `draw-methods-blend` からの申し送り（完了時の棚卸）

`draw-methods-blend` が網羅台帳の `blend-*` 55 行・旧い別名 2 行・今の重ね方の語の行を今の働きと正規の名 `d2d-*` に書き直した。そのとき気付いた、調査文書の古い点を渡す。直し方を決めるのは本 spec。

- **件: `briefing-assets.md` の「SERIKO/MAYUNA 世代別対応表」**。状態の列は `draw-methods-blend` で今の台帳の `status` から作り直し、137 行すべてで台帳と合わせた（食い違い 0）。表を作る作業用のスクリプトはリポジトリに無い（完了した `areka-P0-ukadoc-survey-assets` の設計で、`crates/` の外に置いてコミットしない決めだった）。表が検査の外で台帳と食い違う件そのもの（上の行の申し送り）は残る。
- **件: `briefing-assets.md` の「未知の記述の扱い」の節が古い**。`collisionex` を「何も記録せずに読み飛ばす」と書くが、今は `shell::decode_collisions` が 5 つの形を読み、読めない行は `shell::ShellIssue::CollisionEx` が警告の段の記録を出す。「`areka-parsers` の中で記録を残す場所はちょうど 3 つ」と書くが、今は `charset/decode.rs`・`package/resolve_bind.rs`・`package/resolve_shell.rs` などに `warn!` が 10 か所を超える。行番号の指しも動いている。
- **見直し**: 台帳の `ukadoc:descript_shell_surfaces:bind:1`（間隔の `bind`・語彙のみ・「table は非駆動」）は、`crates/areka-seriko/src/table.rs` が純 `bind` を `LoopTrigger::CallOnly`（`never` と同じく呼ばれるだけ）で表に載せる形と矛盾しないか、`never:1`（実装済み）と状態をそろえるべきかを確かめる。

## `shiori4-com-retire` からの申し送り（2026-12-04・要件討議）
`shiori4-com-retire` が COM の SHIORI の面（`shiori-abi`）と、本体のプロセスに SHIORI の DLL を読む道（`ShioriWiring::InProc`）を消す。SHIORI の実体はどの版でも別プロセスの helper で動く。

- **件: 調査文書の「`IShiori` の in-proc 化」**。`doc/ukadoc-coverage/briefing.md`（技術選定 4 つの表）・`linkage.md`・`roadmap-draft.md`（予約の項目 `name = "IShiori の in-proc 化"` と技術選定 4 つの表）が、この技術選定を残っているものとして並べる。宿題そのものが無くなったので、項目を外すか「取りやめ」と書くかを本 spec で決める。`roadmap-draft.md` は `ukadoc-survey` が読む形なので、直すときは読み手の試験も通す。

## 申し送り（`seriko-interval-combinations` より・2026-12-12 の完了時の棚卸）

- 台帳の `always`・`bind` の行と、`animation*.interval`・`runonce`・`periodic,数値`・`talk,数値`・`random,数値`・`sometimes`・`rarely`・`endtalk`・`starttalk`・`yen-e`・`don't need seriko talk` の行の備考、`briefing-assets.md` の注記 ⑴⑵ と記録の段は、今の動きに合わせてある。上の「`areka-P0-seriko-trigger-intervals` からの申し送り」の 4 の、注記 ⑵ と 4 行の備考の件は済んでいる。
- `briefing-assets.md` の、定義ファイル 9 種の節の「台帳の内訳」の数は 2026-09-06 に測ったままで、今の台帳と合わない（例: surfaces.txt は「実装済み 10・語彙のみ 50」、ゴーストの descript は「実装済み 7」）。ページごとの数の表は台帳と合っている。
- 台帳の束の名「静かな記録だけが残る」などは、仕分けた当時の綴りのまま残してある。束の名と順位を今の状態に合わせて付け直すかは、この spec で決める。
- 参照先: `completed/seriko-interval-combinations/design.md` の「読む所」「再生の表」「着せ替えの時刻」の節。
