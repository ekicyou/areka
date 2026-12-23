# Requirements Document

## Project Description (Input)
**誰が困っているか**: 網羅台帳に ukadoc の項目を登記したい各 spec の担当者と、台帳と報告を読んで「areka は ukadoc のどこまでを実現しているか」を判断する開発者。

**今の状況**: 台帳の行の id は、正典の写し `doc/ukadoc-coverage/catalog.toml` に実在しなければならない。写しは `ukagaka-doc-mcp` 0.2.7（2026-08-24・1,749 項目）のままで、その後に ukadoc へ入った項目（`\![execute,filewatch]`・`OnMoveComplete`・`uuid` など）の行を足せない。新しい版は id と URL の書き方が変わっていて、今の道具（`crates/ukadoc-survey`）では読めない。

**何を変えるか**: 道具を直して写しを最新の版で取り直す。古い id の台帳の行を、判定と持ち主を失わずに新しい id へ移す。増えた項目を判定して台帳に載せ、報告を作り直す。詳細は `brief.md`。数は下の「測った事実」が `brief.md` より新しい。

## Introduction
この spec は、正典の写しと、写しの id を引く台帳・文書・検査を、今の ukadoc に合わせる。areka の動きは変えない。

この文書で使う語:

- **写し**: `doc/ukadoc-coverage/catalog.toml`。
- **スナップショット**: `ukagaka-doc-mcp` が配る `data/index.json`。写しの元になる。
- **旧 id・旧 URL**: 今の写し（0.2.7）の id と URL。例: `ukadoc:list_propertysystem:system.year:1`、`https://ssp.shillest.net/ukadoc/manual/…`。
- **新 id・新 URL**: 新しい写しの id と URL。例: `ukadoc:list/propertysystem/property-system/system.year`、`https://ukatech.shillest.net/ukadoc-spec/…`。
- **対応表**: 旧 id と旧 URL から、新 id と新 URL を 1 つ引ける表。移し替えと書き換えに使い、作業の記録として本 spec のフォルダに残す。道具は読まない。
- **畳み込み**: 2 つ以上の旧 id が 1 つの新 id に対応すること。
- **増えた項目**: どの旧 id からも対応の付かない新 id の項目。
- **説明だけの項目**: ほかの項目の読み方や背景だけを述べ、areka が送る・引く・受けるものを自分では定めない項目（ページの導入・見出しの説明など）。
- **3 文書**: `linkage.md`・`briefing.md`・`roadmap-draft.md`。検査が id と数を見張っている。
- **【議題 n】**: 要件の話し合いで決めた所。番号は末尾の「決めたこと」に対応する。

## 測った事実（2026-12-23・main `e501787`・Linux で実測）

### 写しの元
| 版 | ukadoc の項目 | id と URL |
|---|---|---|
| 0.2.7（今の写し） | 1,749 | 旧 |
| 0.10.3 | 1,796 | 途中の形。旧 id と一致するのは 65 件 |
| 0.12.0 | 1,960 | 新しい形。0.10.3 の id と一致するのは 0 件 |
| 0.12.6 | 1,974 | id はほぼ同じで、URL が全部変わった |
| 0.12.9（最新・2026-12-21） | 2,015 | 0.12.6 から消えた id と URL は無く、41 件増えた |

- 0.12.9 と 0.2.7 で一致する id も URL も 0 件である。0.12.9 の id と URL に重複は無い。
- ページの種類は 38 から 39 になった（`spec_saori_ex` の 57 項目が増えた）。ページ名は URL のファイル名から取れ、綴りは前と同じ。新 id からは、今の読み方ではページ名を取れない（id の先頭 2 区切りから求める読み方にすれば、2,015 件すべてで決まる）。
- 今の道具に 0.12.9 を渡すと「別のページが同じページ URL に畳まれる」で止まる。`brief.md` が書く `,` での失敗は 0.10.3 のもの。
- 本文の書式が全項目で変わり、本文のハッシュも全部変わる。今回に限り `diff` の「本文が変わった」は役に立たない。書式・記号・版番号・「対応」「既定値」の行を除いて比べると、機械で対応した 1,690 件のうち 10 文字以上の書き足しや書き換えがあるのは約 290 件で、うち約 120 件は `descript_shell` の「ゴースト側の descript.txt にも書ける」という説明が主である（`research.md` の 10 章）。

### 旧 id と新 id の対応
| 旧 id の数 | 対応の付き方 |
|---:|---|
| 1,690 | ページと見出しの一致で機械的に決まる。うち 44 件は `descript_ghost` から `descript_shell` へページが移った。新 id は 1,668 件で、22 組が畳み込みになる（どれも `descript_ghost` と `descript_shell` の同じ見出し） |
| 6 | 見出しの重複（`bind`・`name`・`path` が 2 件ずつ）。本文を読めば 1 対 1 に決まる |
| 9 | 見出しが変わった。`\![set,tasktrayicon,…]` など引数が増えたタグ 5 件・`dev_bind`・`manual_update`・`spec_sstp` の 2 件（`request` と `response` は 1 つの `req_res` に畳まれる） |
| 44 | ページが粗い粒度に組み直された（`spec_shiori3` 26・`spec_update_file` 9・`spec_fmo_mutex` 6・`spec_web` 3）。多くが畳み込みになる |

- 畳み込みの後、旧い 1,749 行は 1,691 行になり、増えた項目は 324 件である（合計 2,015）。増えた項目のうち約 140 件は、id の綴り（`introduction_`・`caption_`・`note`・`index` など）から見て説明の節である。
- 台帳に `introduced` を書いた 406 行のうち、機械的に対応が決まる行に、新しい版番号の一覧と食い違うものは無い。

### 畳み込みで判定が割れる行
- `sakura.name`・`sakura.name2`・`kero.name`・`char*.name` の 4 組は、ゴースト側が `implemented`、シェル側が `absent`。`sakura.name2` は束も違う（「名前の記憶」と「descript の転記」）。残りの 18 組は状態・持ち主・束が同じ。
- `spec_shiori3` の 26 行は、`implemented`・`degraded`・`absent` と、4 つの持ち主（`areka-P0-charset-canon`・`areka-P0-script-security-level`・`areka-P0-status-execution-states`・`shiori2-protocol`）が混ざる。`X-SSTP-PassThru-*` の 2 行だけは束が「SSTP」で、ほかは「SHIORI の要求と応答」。
- 組み直されたほかのページの旧い行は、どれも `absent` で持ち主が無い。

### 旧 id・旧 URL を引く所
- ソース（`crates/ukadoc-survey` の外）: 印 `ukadoc:` の付いた旧 URL が 56 ファイル・15 クレートに約 570 行。証拠は URL の完全一致で引くので、写しだけを替えると、旧 URL はすべて `SourceUrlNotInCatalog` になり、`implemented` の 480 行は証拠を失う。
- 文書の中の id: `linkage.md` 3,131・`briefing-sakura-script.md` 748・`briefing.md` 437・`roadmap-draft.md` 416・`briefing-assets.md` 227・`briefing-shiori.md` 49・`values.md` 24・`README.md` 6・`briefing-property.md` 6。

## 検査が求めること（コードで確かめた）
増えた項目の扱いは、次の検査で決まる。**増えた項目を `unclassified` のまま残して `main` へ入れることはできない。** ブランチの途中のコミットでなら、備考に目印を付けた仮の `not-applicable` で入れておける（試作で `check` が 0 件になった）。

1. 写しの id はすべて、担当のページを持つ台帳に 1 行だけある（`crates/ukadoc-survey/src/check/structure.rs`）。
2. `unclassified` の行は 1 行も残せない。`target + alias_excluded + not_applicable_excluded` が台帳の全行数と等しいことを検査が求め（`tests/consistency/linkage_checks.rs` の `identity_findings`）、`priority-apply` も `unclassified` で止まる（`src/documents/derive.rs` の `priorities`）。
3. `implemented`・`vocabulary-only`・`degraded`・`absent` の行は、`linkage.md` の束（または単独項目）のちょうど 1 つに属する。`alias`・`not-applicable` の行は束に入れてはいけない（`linkage_checks.rs` の `coverage_findings`）。
4. 束はすべて `briefing.md` の順位表に 1 度だけ現れ、台帳の `priority` は束の段階と順位から計算した値と一致する。順位は壊れ方・テーマ数・資産の広さ・基盤の共有度の順に並ぶので、束の中身が変わると順位も動きうる（`briefing_arms.rs`）。
5. 台帳の持ち主は、`roadmap-draft.md` の `[[spec]]` か `briefing.md` の `[[owner_completed]]` に名前があり、書かれた件数が数え直しと合う（`spec_checks.rs`）。
6. 3 文書が引く id は全部写しにある。`linkage.md` が引く機械の束 id は「構成 id のうち文字順で最も小さいもの」なので、id の綴りが変わると代表が入れ替わりうる。試算では、引用中で照合できた 42 束のうち 9 束で入れ替わる。
7. 完了した `areka-P0-ukadoc-survey-toolkit` の `requirements.md` の記入例の id も、写しに実在することを見張られている（`tests/consistency/examples.rs`）。
8. `briefing-*.md` の 4 本と `values.md` の中の id は、どの検査も見ていない。

## Boundary Context
- **In scope**:
  - 新しいスナップショットを読むための道具の直しと、写しの作り直し。
  - 対応表と、台帳 4 本の行の移し替え・畳み込み。
  - 増えた項目の判定と、既にある束への割り当て。
  - ソースのコメントにある旧 URL の、新 URL への書き換え。【議題 1】
  - 3 文書・`briefing-*.md`・`values.md`・手引き `README.md` の id の付け替えと、検査が見張る数の数え直し。
  - 報告 5 本の作り直し・検査とテストの追随。
  - ほかの spec が申し送った行の登記。
- **Out of scope**:
  - 旧 URL を新しい項目へ読み替える仕組み（書き換えるので要らない）。
  - 増えた項目の実装。
  - 既存の行の判定を、新しい本文に照らして見直すこと（中身の変わった項目の一覧を渡すところまでは範囲。要件 4.7）。【議題 7】
  - 束の分け直しと、束の段階（A〜E）の変更。
  - 検査が見張っていない手書きの数の撮り直し（`coverage-roadmap-refresh`）。
  - 完了した spec・進行中のほかの spec・steering の中の旧 id の書き換え（要件 9.4 の 1 か所を除く）。【議題 2】
  - 正典の増減に自動で気付く仕組みと、写しの定期的な更新。
- **Adjacent expectations**:
  - `coverage-roadmap-refresh` は、本 spec の後に手書きの数と持ち主を数え直す。
  - 台帳の行を変える spec と、ソースに `ukadoc:` の印の行を足す spec は、本 spec の実装と同じ時期に着地させない。台帳の全行の id と並びが変わって衝突を手で解けず、後から着地した旧 URL は検査で失敗するため。後から着地する spec は、対応表を引いて新 URL に直す。
  - 増えた項目を実装する spec は、本 spec より先に完了したら足す行を本 spec の `brief.md` へ申し送り、後に完了したら自分で行を直す。

## Requirements

### Requirement 1: 新しいスナップショットを読む
**Objective:** As a 台帳の担当者, I want 道具が最新の `ukagaka-doc-mcp` を読めること, so that 今の ukadoc の項目を台帳に載せられる

#### Acceptance Criteria
1. When 実装を始めるとき, the 本 spec の作業手順 shall その時点で公開されている最新の `ukagaka-doc-mcp` を写しの元に選び、以後の作業を同じ版で通す。
2. If 選んだ版が 0.12.9 より新しいとき, then the 本 spec の作業手順 shall 項目数・ページの種類・id と URL の形・旧 id との対応の件数を測り直し、「測った事実」との差を `research.md` に書いてから先へ進む。
3. When 新 id の項目を読むとき, the 道具 shall ページ名を、今の台帳の担当ページと同じ綴り（`descript_balloon` など）で求める。
4. The 道具 shall `spec_saori_ex` のページを shiori の台帳の担当とする。【議題 3】
5. If 担当の決まっていないページ・重複した id・重複した URL・2 つのページにまたがる同じページ URL のどれかがあるとき, then the 道具 shall どの項目が原因かを示して失敗し、今の写しを変えない。
6. The 道具 shall Windows と Linux の両方で、同じスナップショットから 1 バイトも違わない写しを作る。

### Requirement 2: 写しを作り直す
**Objective:** As a 開発者, I want 写しが 1 つの公開版の内容と一致すること, so that 台帳の土台を誰でも作り直して確かめられる

#### Acceptance Criteria
1. When `catalog` を実行したとき, the 道具 shall スナップショットの ukadoc の項目を過不足なく写しに書き、冒頭に元の版・生成日時・項目数を記録する。
2. The 写し shall 道具の出力そのままとし、手で直した箇所を含まない。
3. When 写しを作った後に同じスナップショットで `diff` を実行したとき, the 道具 shall 増えた・消えた・本文が変わった項目をどれも 0 件と答える。
4. The 写し shall 対応表の内容を含まない（対応表が無くても同じ写しを作り直せる）。

### Requirement 3: 旧 id から新 id への対応
**Objective:** As a 台帳の担当者, I want 古い 1,749 件の行き先が 1 件ずつ記録されていること, so that 判定が途中で消えていないと確かめられる

#### Acceptance Criteria
1. The 対応表 shall 旧 id の 1,749 件すべてを含み、それぞれに新 id を 1 つ対応させ、本 spec のフォルダに置かれる。
2. When 旧 id と新 id のページと見出し（空白の違いを除く）が一致し、候補が 1 つのとき, the 対応表 shall その新 id を対応させる。
3. When 2 で決まらず、`descript_ghost` の見出しが `descript_shell` の 1 つの項目と一致するとき, the 対応表 shall その新 id を対応させる。
4. When 2 と 3 で決まらないとき, the 対応表 shall 新旧の本文を人が読んで決めた新 id を対応させ、人が決めた行だと分かるようにする。
5. If 旧 id の内容が新しい写しのどこにも無いとき, then the 本 spec の作業手順 shall 台帳の行を黙って消さず、その id と判定・持ち主を挙げて開発者の判断を仰ぐ（0.12.9 では 0 件の見込み）。
6. When 対応表ができたとき, the 本 spec の作業手順 shall 旧 id が 1,749 件そろい、新 id がすべて写しにあることを機械で確かめる。常設の検査は足さない。

### Requirement 4: 台帳の行を移す
**Objective:** As a 台帳の行の持ち主, I want 自分の判定と備考がそのまま新しい id に付くこと, so that 調べ直さずに済む

#### Acceptance Criteria
1. When 1 つの旧 id だけが 1 つの新 id に対応するとき, the 移し替え shall `status`・`introduced`・`owner`・`values` と、id と URL 以外の備考の文を変えない。
2. When 台帳の行が `alias_of`・`supersedes`・`links`・備考の中で旧 id を引いているとき, the 移し替え shall それを対応する新 id に替え、替えた結果重複した関連は 1 つにする（畳み込みに関わらない行でも起きる。`currentghost.scope(ID).name`・`.x`・`.y` の 3 行）。
3. When 台帳の備考が項目の旧 URL を引いているとき, the 移し替え shall それを対応する新 URL に替える。
4. The 移し替えた台帳 shall 旧 id を 1 つも含まず、行を新 id の文字順に並べる。
5. When 移し替えが終わったとき, the 本 spec の作業手順 shall 移す前後の台帳を機械で比べ、1〜3 と要件 5 の決まりに合わない違いが 0 件だと確かめる。
6. When 引数が増えたタグの 5 行を移すとき, the 移し替え shall 状態を変えず、増えた引数を備考に書く。
7. When 移し替えが終わったとき, the 本 spec の作業手順 shall 書式の違いを除いて本文に 10 文字以上の書き足しか書き換えのある既存の項目を並べた一覧を本 spec のフォルダに作り、その場所を `coverage-roadmap-refresh` の brief へ申し送る（0.12.9 では約 290 件）。【議題 7】

### Requirement 5: 複数の行を 1 行に畳む
**Objective:** As a 開発者, I want 粗くなった項目でも、どこまで動くかが読めること, so that 細かい判定を失わずに済む

#### Acceptance Criteria
1. When 畳み込みの旧い行の状態がすべて同じとき, the 移し替え shall その状態を新しい行に書く。
2. When 状態が混ざるとき, the 移し替え shall `implemented` か `degraded` を含めば新しい行を `degraded`、どちらも含まなければ `vocabulary-only` とする。【議題 4】
3. The 畳み込んだ行の備考 shall 旧い行ごとに、旧い見出し・状態・持ち主と、備考にあった壊れ方の根拠を残す。
4. When 旧い行の空でない持ち主が 1 種類のとき, the 移し替え shall それを新しい行の持ち主とする。
5. When 旧い行の持ち主が 2 種類以上のとき, the 移し替え shall 最も多くの行を持つ spec（同数なら、旧 id の文字順で先に現れる spec）を持ち主とする。【議題 4】
6. When 旧い行の `introduced` が空を除いて 1 種類のとき, the 移し替え shall その版を書き、2 種類以上なら空にして版を備考に書く。
7. The 移し替え shall `values` と `links` に旧い行の和集合を書き、重複と、自分自身への関連を除く。
8. When 旧い行の束が 2 つ以上あるとき, the 移し替え shall 最も多くの行が属する束（同数なら段階が早い束、段階も同じなら段階の中の順位が上の束）を新しい行の束とする。

### Requirement 6: 増えた項目を判定する
**Objective:** As a 開発者, I want 新しく入った ukadoc の項目が今の実装に照らして判定されていること, so that 拾い残しを台帳と報告で見つけられる

#### Acceptance Criteria
1. The 台帳 shall 増えた項目のすべてに 1 行を持ち、`unclassified` の行を 1 行も持たない。
2. When 増えた項目を判定するとき, the 本 spec の作業手順 shall 今の `main` のソースを読んで状態を決め、手引きの決まりに従って壊れ方の根拠を備考に書く。
3. When 増えた項目が今のソースで正典どおりに動くとき, the 台帳 shall それを `implemented` とし、定義箇所の 1 行コメントを証拠に持つ。
4. When ほかの完了した spec が本 spec へ申し送った項目を登記するとき, the 台帳 shall 申し送りの状態と持ち主を、今のソースで確かめたうえで書く。
5. When 増えた項目を引き受ける spec が要件か brief に名前を挙げて書いているとき, the 台帳 shall その spec を持ち主とし、どの spec も名前を挙げていなければ持ち主を空にする。
6. When 本文から登場した版が 1 つに決まるとき, the 台帳 shall `introduced` にその版を書き、決まらなければ空にする。
7. The 台帳 shall `spec_saori_ex` の項目のうち説明だけの項目でないものを `absent` とし、Direct SSTP の受け口が無いことを備考に書く。【議題 3】

### Requirement 7: 説明だけの項目を扱う
**Objective:** As a 報告の読み手, I want 機能ではない説明の節が「未対応」に数えられないこと, so that 残りの仕事の量を読み違えない

#### Acceptance Criteria
1. When 増えた項目が説明だけの項目のとき, the 台帳 shall それを `not-applicable` とし、説明の節であることと、何の項目を説明しているかを備考に書く（先例: `memo_shiorievent` の行）。【議題 5】
2. If 節の中に、ほかの項目に書かれていないオプション・値の一覧・動きの決まりがあるとき, then the 台帳 shall それを説明だけの項目とせず、要件 6 と同じに判定する（例: http の共通オプション・キー名一覧・InputBox のオプション）。
3. The 判定 shall id の綴りだけで決めず、本文を読んで決める。
4. The 移し替え shall 前からある、ページ全体を指す行（`dev_shell`・`manual_shell` など）の状態を、この決まりで変えない。

### Requirement 8: 束・順位・持ち主の表をそろえる
**Objective:** As a 次に作る物を選ぶ開発者, I want 増えた項目も優先度を持つこと, so that 前からある項目と同じ物差しで並べられる

#### Acceptance Criteria
1. The `linkage.md` shall 増えた項目のうち `implemented`・`vocabulary-only`・`degraded`・`absent` のものを、既にある名前付き束の 1 つに入れる。
2. If 増えた項目に合う束が無いとき, then the 本 spec の作業手順 shall 束を新しく作らずに単独項目とし、段階を E に置いて、項目の一覧を `coverage-roadmap-refresh` の brief へ申し送る。【議題 6】
3. The `briefing.md` shall 既にある束の段階（A〜E）を変えず、段階の中の順位だけを今の決まりで数え直した値にする。
4. When 順位が決まったとき, the 台帳の `priority` shall `priority-apply` の結果と一致する。
5. The `linkage.md` shall 引用する機械の束 id を、作り直した報告にある id にする。
6. When 台帳の持ち主に新しい spec の名前が現れたとき, the `roadmap-draft.md` shall その spec の行を `[[spec]]` に持つ。
7. The 3 文書 shall 検査が見張る数を、数え直した値にする。
8. The `linkage.md` と `roadmap-draft.md` shall 「SAORI の項目は写しに 0 件」「DirectSSTP の項目は写しに 0 件」という記述を、`spec_saori_ex` と `spec/sstp/direct` が入った後の事実に合わせる。

### Requirement 9: 旧 id を引く文書を直す
**Objective:** As a 文書の読み手, I want 文書の id が今の写しで引けること, so that 引用から項目へたどり着ける

#### Acceptance Criteria
1. The 3 文書・`briefing-*.md` の 4 本・`values.md` shall 旧 id と旧 URL を含まず（頭の `ukadoc:` を省いた綴りも含めて数える）、対応する新 id と新 URL を引く。
2. While 1 を行う間, the 本 spec の作業手順 shall id・URL・要件 8 が求める箇所のほかの文と、日付付きの記録の数を書き換えない。畳み込みで同じ id の行が並んだ表の行は、1 行にまとめてよい。
3. The 手引き `README.md` shall 項目数・ページ数・ドメインごとの表・版番号を持つ項目の数・id の書き方・証拠の URL の書き方・記入例を、新しい写しに合わせる。
4. The 完了した `areka-P0-ukadoc-survey-toolkit` の `requirements.md` shall 検査が見張る付録 A.1 の記入例の id だけを新 id に替え、替えた日付と理由を同じ節に 1 行残す。【議題 2】
5. The 手引き `README.md` shall 説明だけの項目の扱い（要件 7）と、次に写しを取り直すときの手順を書く。

### Requirement 10: ソースの旧 URL を書き換える
**Objective:** As a ソースを読む開発者, I want 証拠のコメントの URL を開くとその項目に着くこと, so that 実装と正典をすぐに見比べられる

旧いサイトの URL は新しいサイトの同じページへ転送されるが、項目の位置までは飛ばない（2026-12-23 に 2 ページで確かめた）。

#### Acceptance Criteria
1. The リポジトリのソース（`crates/ukadoc-survey` の見本を除く）shall 旧 URL を 1 つも含まず、対応する新 URL を引く。印 `ukadoc:` の付いた証拠の行、文の中で URL を挙げた行、出典を示すだけの文字列（`crates/areka-runtime/src/script_restriction.rs` の `source` など）を対象とする。【議題 1】ただし、ほかの製品の出力をそのまま写した文字列は除く。当たるのは `crates/areka-mcp/src/tools/get_property.rs` の道具の説明文 1 行だけで、SSP 2.9.42 の記録との一致をテストが見張っている（書き換えると要件 12.6 に反する）。
2. When 語彙表の先頭の行が新しいページ URL を引いているとき, the 道具 shall 新しいページの見出しと突き合わせ、`list_shiori_resource` の 159 要素すべてに証拠を付ける。
3. If 証拠の行の URL が写しに無いとき, then the 検査 shall 今と同じく `SourceUrlNotInCatalog` で失敗する。旧 URL も、書き換えの後はこの失敗になる。
4. When 書き換えが終わったとき, the 道具 shall 移す前に証拠があった旧い行のすべてについて、対応する新 id にも同じファイルの証拠があると答える。
5. When 畳み込みで同じファイルの同じ定義箇所に同じ新 URL の行が並ぶとき, the 書き換え shall それを 1 行にまとめる。
6. The 書き換え shall `README.md`・`.claude/skills/`・`doc/` の文書（`doc/ideas/` と日付付きの記録を除く）の中の旧 URL も新 URL に替える。
7. The 手引き `README.md` shall 証拠の行に新 URL を使うことと、旧 URL から新 URL を引く対応表の場所を書く。

### Requirement 11: 申し送りの行を受け取る
**Objective:** As a 先に完了した spec の担当者, I want 写しに無くて書けなかった行が載ること, so that 自分の実装が台帳に現れる

#### Acceptance Criteria
1. The shiori の台帳 shall `OnMoveComplete` の行を持ち、持ち主を `window-timed-directives`、状態を今のソースで動く範囲に合わせ、`\![move]`・`\![moveasync]` の行の備考から「写しに項目が無い」という説明を除く。
2. The `OnMoveComplete` の定義箇所のコメント shall 印 `正典:` を `ukadoc:` に替える。
3. The sakura-script の台帳 shall `\![execute,filewatch]`・`\![execute,schedule-add]`・`\![execute,schedule-delete]` の備考に、外部扱いの台本では実行しないタグとして `areka-P0-script-security-level` の判定の表に載っていることを書く。
4. When 実装を始めるとき, the 本 spec の作業手順 shall 自分の `brief.md` の申し送りの節を全部読み直し、その時点までに届いた行をすべて登記する。
5. When 次の spec がまだ完了していないとき, the 台帳 shall その項目を今のソースに合わせた状態とし、持ち主をその spec とする: `ghost-uuid`（`uuid`・`uuid_base`・`metainfo`・`githubrepo` の 13 行）、`system-property-values`（増えた `system.*` の 10 行）、`file-watch-directives`（`filewatch` のタグ 2 行とイベント 2 行）、`balloon-markers`（`number.x`・`number.yb`・`sstpmessage.yb`）、`balloon-directional-offset-keys`（`char*.balloon.offsetx`・`offsety`）、`overlap-offscreen-events`（`seriko.overlap.ratio` の仲間）、`desktop-change-events`（`OnDesktopWallpaperChange`）。

### Requirement 12: 報告と検査
**Objective:** As a 開発者, I want 更新の後も検査が今までどおり働くこと, so that 台帳の誤りを見逃さない

#### Acceptance Criteria
1. The 報告 5 本 shall 新しい写しと台帳から道具で作り直したものと一致する。
2. When 作業が終わったとき, the `check` shall 所見を 0 件とし、`cargo test -p ukadoc-survey` は Windows で全部通る。
3. While Linux でテストを回す間, the 本 spec の変更 shall 今失敗している 6 件（パスの区切り文字を Windows と決めているテスト）のほかに、失敗を増やさない。
4. The 検査 shall 今ある所見の種類と 3 文書の判定を減らさず、項目数・ページ数・カテゴリの件数の固定値を新しい写しで数えた値にする。
5. The テスト shall 新しい形の id の読み取り、ページ名の求め方、新 URL からの証拠の引き当て（項目 URL・ページ URL・旧 URL の失敗）を、スナップショットもネットワークも使わずに確かめる。
6. The 本 spec の変更 shall 製品のコードの動きを変えず、ソースで変えるのは、コメント・出典を示すだけの文字列・それらを確かめるテストだけとする（`crates/ukadoc-survey` を除く）。
7. The 本 spec の変更 shall スナップショットの本文をリポジトリに入れず、外部のクレートを足さない。
8. When 作業が終わったとき, the 本 spec の完了の記録 shall 更新の前後の項目数を状態ごとに並べ、差を「畳み込み」「増えた項目」に分けて書く。

## 決めたこと（2026-12-23 要件の話し合い）
開発者が親セッションに入れた指示（子の議題は、タスクや要件を不当に小さくする案・引き受け先の無い申し送りでない限り承認する）に基づき、8 件とも推奨案で確定した。

| # | 議題 | 決めたこと（要件） | 理由 |
|---|---|---|---|
| 1 | ソースの旧 URL を書き換えるか | 本 spec で全部書き換える（10.1）。道具の読み替えも、後続の `ukadoc-source-url-rekey` も作らない | 試作では機械の置換で 60 ファイル・579 行が替わり、検査は 0 件だった。読み替えの仕組みを残さずに済み、URL から項目へ直に着く |
| 2 | 完了した spec の文書の旧 id を直すか | 直さない。検査が見張る付録 A.1 の記入例だけ直す（9.4） | 完了の文書は当時の記録。A.1 だけは替えないと検査が失敗する |
| 3 | `spec_saori_ex` の 57 項目 | shiori の台帳に置き、機能の項目は `absent`・束は「SSTP」（1.4・6.7） | ベースウェアの内蔵機能を Direct SSTP で呼ぶ規格で、DLL の SAORI とは別物。「SAORI は実装しない」の裁定は当てない |
| 4 | 畳み込みで状態や持ち主が割れたとき | 状態は `degraded`、持ち主は行数の多い spec（5.2・5.5） | `implemented` にすると未対応の部分が消え、`absent` にすると動く部分が消える。`implemented` は 480 行から 446 行に減る見込み |
| 5 | 説明だけの項目の状態 | `not-applicable`（7.1） | 状態の語は増やせない。`absent` にすると残りの仕事が約 140 件多く見える。`memo_shiorievent` に先例がある |
| 6 | 合う束の無い増えた項目 | 新しい束は作らず、単独項目として段階 E に置き、`coverage-roadmap-refresh` へ渡す（8.2） | 束の組み直しは範囲外 |
| 7 | 既存の行を新しい本文に照らして見直すか | 判定は見直さず、変わった項目の一覧を `coverage-roadmap-refresh` へ渡す（4.7） | 書式の違いを除けば、変わった項目は約 290 件に絞れる |
| 8 | 1 本で済ませるか | 1 本で済ませる（6.1）。仮の判定は `main` に載せない | 分けると、間の期間に仮の `not-applicable` 324 件が報告に載る。規模は 14〜17 タスクの見立て |
