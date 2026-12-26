# Requirements Document

## Project Description (Input)
困っているのは、開発者と、後から文書を足したり名指したりするセッションである。`doc/` の中の名前は `doc-tree-tidy`（2026-11-05 完了）で「小文字の英字・数字・ハイフン・点」にそろえたが、`doc/COMPAT_ARCHITECTURE.md` だけは大文字と下線のまま、`doc/README.md` の「名前の決まりの例外」の表に「後で改名する」として残っている。残したのは、同じウェーブで並んで走る見直しの spec との約束のためで、その見直しは全部着地した。

変えたいこと: 決まりに合う名前へ改名し、例外の行を消し、名指す所をどれも新しいパスへ向ける。中身は変えない。元の記述は `brief.md`（最後の「2026-12-26 棚卸64の再測定」の節が、それより前の数とパスに優先する）。

## Introduction

本 spec は `doc/COMPAT_ARCHITECTURE.md` を `doc/compat-architecture.md` へ改名し、案内 `doc/README.md` の表と、リポジトリの中の名指しを直す。製品の動きは変わらない。

2026-12-26（main `481d62e29`）の測り直しでは、`.kiro/specs/completed/`・`doc/archive/`・`roadmap-history.md` を除いて 303 ファイルが古い名前を含む。内訳は、クレート 16（コメント 15・照合テストの見本 1）、steering 5、根の `README.md` 1、スキル `kiro-next` 1、`doc/` の下 24（網羅台帳 4 本の 152 行と、直さない俯瞰のスナップショット 1 を含む）、未完了の spec の文書 256（82 spec。本 spec の `brief.md` を含む）である。

この文書で使う語:

- **古い名前**: `COMPAT_ARCHITECTURE`（大文字小文字を区別する。`.md` を付けない書き方と、相対のリンクを含む）。
- **歴史の場所**: `.kiro/specs/completed/` の下・`doc/archive/` の下・`.kiro/steering/roadmap-history.md`・日付つきの俯瞰のスナップショット `doc/roadmap-overview-{YYYY-MM-DD}.html`。
- **並走の spec のフォルダ**: 同じウェーブ C50 のほかの 5 本（`msix-app-identity`・`reactor-list-wait-cursor`・`flele-spatial-effects`・`script-impact-tiers`・`real-run-parts`）の `.kiro/specs/<名前>/`。着地すると `completed/` へ移り、歴史の場所になる。
- **改名を述べる所**: 古い名前を、改名の仕事や記録として書いている所。本 spec のフォルダの文書、`.kiro/steering/roadmap.md` とほかの spec の文書で本 spec の改名を述べる行、`doc/README.md` の「動かした名前の対応」の表の行がこれに当たる。本 spec のフォルダと `doc/README.md` の外で残す行は、次の一覧に固定する（実装と着地のときに改名を述べる行が増えていたら、一覧に足し、完了の報告と PR の本文に載せる。行番号は `481d62e29` のもの。`main` の取り込みで動くので、中身で突き合わせる）。
  - `.kiro/steering/roadmap.md` の 41・104・604・2122・2128 行
  - `.kiro/specs/crate-tangle-src-folders/research.md` の 331 行
  - `.kiro/specs/script-impact-tiers/brief.md` の 161 行（この spec が着地すると歴史の場所へ移る）

## Boundary Context

- **In scope**:
  - 改名と、`doc/README.md` の 3 つの表の直し（要件 1）。
  - 名指しの直しと、残りが無いことの確かめ（要件 2）。
  - 照合テストの見本の名前の差し替えと、道具の判定が変わらないことの確かめ（要件 3）。
  - 同じウェーブ C50 の中で最後に着地すること（要件 4）。
- **Out of scope**:
  - 改名する文書の中身の書き替え。
  - ほかの文書の改名と移動。
  - 照合テストの判定の作り替え。
  - 歴史の場所の書き替え。
  - 名指しの行の、名前以外の言い回しや、ずれた行番号の直し。
- **Adjacent expectations**:
  - C50 のほかの 5 本は、古い名前を書いたクレートの 16 ファイルと台帳の行に触らない（roadmap のウェーブ C50 の約束）。
  - 文書だけのウェーブは、本 spec と同じ時期に走らせない（同上）。
  - 本 spec の着地の時に作業中のほかのブランチは、`main` を取り込んだ後に新しい名前で検索し直す。

## Requirements

### Requirement 1: 改名と案内の表
**Objective:** As a 後から文書を足すセッション, I want `doc/` の中の名前がどれも決まりに合っていること, so that 例外を覚えずに文書を置いたり名指したりできる

#### Acceptance Criteria
1. The 本 spec の作業 shall `doc/COMPAT_ARCHITECTURE.md` を `doc/compat-architecture.md` へ改名し、古い名前のファイルを残さない。
2. When 改名するとき, the 本 spec の作業 shall 文書の中身を 1 文字も変えない。比べる相手は、着地の直前に取り込んだ `main` にある古い名前のファイルとする（同じウェーブの `script-impact-tiers` がこの文書に行を足すため）。
3. The 文書の案内（`doc/README.md`） shall 「直下のファイルとフォルダ」の表のこの文書の行を新しい名前で載せ、役目と「今も効く」の書き方を変えない。
4. The 文書の案内 shall 「名前の決まりの例外」の表からこの文書の行を消し、`doc/shiori/fragments/` の行を残す。
5. The 文書の案内 shall 「動かした名前の対応」の表に、`doc/COMPAT_ARCHITECTURE.md` から `doc/compat-architecture.md` への 1 行を足す。

### Requirement 2: 名指しを新しいパスへ直す
**Objective:** As a 後のセッション, I want この文書の名指しがどれも新しいパスを指すこと, so that 名指しを辿って文書が見つからないことが起きない

#### Acceptance Criteria
1. The 本 spec の作業 shall 歴史の場所・並走の spec のフォルダ・改名を述べる所・要件 3.2 の見本を除き、リポジトリの中の古い名前を全部新しい名前へ直す（クレート・steering・スキル・根の `README.md`・`doc/` の中の文書・網羅台帳・未完了の spec の文書）。
2. The 本 spec の作業 shall `tasks.md` の `_Boundary:_` の行などにある、`.md` の付かない古い名前（2026-12-26 の数えで 8 行）も新しい名前へ直す。
3. The 本 spec の作業 shall 名指しの行では名前だけを替え、節の番号・行番号・ほかの言い回しを変えない。例外は `.kiro/specs/msix-notification-listener/brief.md` の 73 行だけで、新しい名前へ直し、直後のかっこ書き「（`doc-compat-architecture-rename` の後は新しい名前のファイル）」も消す。
4. The 本 spec の作業 shall 歴史の場所・並走の spec のフォルダ・改名を述べる所の古い名前を、直さずに残す。
5. When 名指しを直し終えたとき, the 本 spec の作業 shall 大文字小文字を区別してリポジトリ全域で古い名前を探し、残りが歴史の場所と改名を述べる所（本 spec のフォルダ・`doc/README.md` の対応の表の行・「この文書で使う語」の一覧の行）だけであることを確かめる。並走の spec のフォルダに残る古い名前は、着地の前の実装の時だけ許し、4.2 の着地の直前の検索では許さない（開発者がウェーブから外すと決めた spec のフォルダは除く）。
6. When 2.5 の検索をするとき, the 本 spec の作業 shall 同じ探し方で歴史の場所の古い名前が見つかることも確かめ、検索が空振りしていないことを示す。
7. When 名指しを直し終えたとき, the 本 spec の作業 shall 名指しの直しの差分に歴史の場所のファイルが 1 つも無いことを確かめる（2.5 の検索は残りだけを見るので、歴史の場所を誤って書き替えても見つけられない）。

### Requirement 3: テストと道具の結果を変えない
**Objective:** As a 開発者, I want 改名の前と後でテストと道具の結果が同じであること, so that 名前の直しが別の不具合を持ち込まない

#### Acceptance Criteria
1. When 改名と表の直しを終えたとき, the 照合テスト（`crates/log-capture-kit/tests/doc_tree_guard_test.rs`） shall 緑になる。
2. The 照合テスト shall 見本の「決まりに合わない名前」として使っている古い名前（4 か所）を、決まりに合わない別の架空の名前へ替え、見分ける内容と判定を変えない。
3. When 網羅台帳の名指しを直し終えたとき, the `ukadoc-survey` の検査 shall 直す前と同じ所見の件数を出し、`doc/ukadoc-coverage/report/` の報告の作り直しを求めない。
4. The 本 spec の作業 shall クレートではコメントと 3.2 の見本だけを変え、`Cargo.toml` と `Cargo.lock` を変えない。

### Requirement 4: ウェーブ C50 の最後に着地する
**Objective:** As a 同じウェーブで並んで走る spec, I want 改名が最後に着地すること, so that 自分の足した名指しが取り残されず、書き替えがぶつからない

#### Acceptance Criteria
1. While 同じウェーブ C50 のほかの 5 本に着地していない spec があるあいだ, the 本 spec の作業 shall `main` へ着地しない。ただし、開発者がウェーブから外すと決めた spec は待たない（その spec は、後で新しい名前を使って検索し直す）。
2. When 着地する直前, the 本 spec の作業 shall `main` を取り込み、要件 2.5 と 2.6 の検索をもう 1 度する。
3. If 取り込んだ `main` に古い名前の名指しが増えていたとき, then the 本 spec の作業 shall 着地の前に新しい名前へ直す。
4. When `.claude/skills/kiro-next/SKILL.md` を直すとき, the 本 spec の作業 shall 古い名前を含む 1 行の名前だけを替える（同じファイルを触る `roadmap-tools` とぶつけないため）。
5. While 4.1 で待つ spec が残っているあいだ, the 本 spec の作業 shall 改名と名指しの直しを、待たずに並走で進める。並走の spec のフォルダには触らない（触ると、`completed/` へ移った文書まで取り込みで書き替わるため）。
6. When 改名と名指しの直しを始めるとき, the 本 spec の作業 shall 先に `main` を取り込み、改名と名指しの直しを 1 コミットで行う。
