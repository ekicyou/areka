# Brief: roadmap-tools

> 2026-12-25 `/kiro-discovery` で起票。出どころは小物ツールの聞き取り（`../completed/real-run-parts/hearing.md` の C）。困った事実は、各セッションの申告による。

## Problem

`roadmap.md` と `focus.md` には、同じ本数が何か所にも書いてある。spec を起票するか完了するたびに手で直すので、数がずれる。ウェーブを組むときは、spec どうしが触るファイルの重なりを、使い捨てのスクリプトで調べている。

## Current State

- `.claude/skills/kiro-next/scripts/scan.py` は、台帳の行とフォルダの突き合わせを行い、完了・brief・フォルダの実数を出す（2026-12-25 に走らせて確かめた）。書いてある本数との突き合わせは、その出力には無い。
- 棚卸62 では、版に縛らない列の本数が 57 と書いてあり、実際は 56 だった。
- 表の行の書き換えは、使い捨てのスクリプトを 2 本書いた。同じ spec の名前が 2 つの表に在り、1 回失敗した。
- 重なりの調べは 2 回書いた。1 回目の実物の写しは `foot.sample.py`。`design.md` と `tasks.md` が名指すファイルを拾い、spec どうしで比べる。2 回目はファイル名だけで比べたので、同じ名前の別ファイルまで当たった。

## Desired Outcome

- 書いてある本数のずれが、1 つのコマンドで場所つきで分かる。
- 表の行の書き換え・移動・削除と本数の数え直しに、使い捨てのスクリプトが要らない。
- ウェーブの候補を並べると、同じファイルを触る組が分かる。

## Approach

### 決め

- 次の 3 つを作る。
  1. spec の実数と、`roadmap.md`・`focus.md` に書いた本数を突き合わせ、違う所だけを出す。
  2. `roadmap.md` の表の行を、表の名前と spec の名前で指して書き換え・移動・削除し、本数を数え直す。
  3. spec どうし、または spec と作業中のブランチの間で、触るファイルの重なりを出す。

### 提案（未決・要件の議題）

- 置き場所は `.claude/skills/kiro-next/scripts/`。`scan.py` の台帳の読みを使い回す。
- 本数を書く場所そのものを減らすか。減らせば、1 と 2 の仕事も減る。先に決めたい議題。
- 重なりは、リポジトリの中の道筋で比べる。名前だけが同じファイルは「決められない」と分けて出す。
- 設計がまだ無い spec は、重なりが 0 件なのか、調べられないのかを分けて出す。

## Scope

- **In**: 3 つの道具、自己検査、`/kiro-next`・`/kiro-wave`・`/kiro-complete` の手順からの呼び出し。
- **Out**: ウェーブの選び方の決まりの変更。`roadmap.md` の構成の作り直し。

## Boundary Candidates

- 本数の突き合わせ
- 表の行の操作
- 触るファイルの重なり

## Out of Boundary

- ウェーブの選び。`/kiro-next` が持つ。
- pasta のリポジトリの同じ手順への反映（同じ道具が要るかは要件の議題）。

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: `/kiro-next`・`/kiro-wave`・`/kiro-complete`。

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: なし

## Constraints

- ファイルの改行の形を変えない。
- 指した行がちょうど 1 つに決まらないときは、何も書かずに終わる。
- 見込みの規模は S。

## 2026-12-26 棚卸64の再測定（main 08c717402）

- 今すぐ始められる。先に要るものは無い。
- 見つけた穴: Current State に無い道具が在る。`.claude/skills/kiro-next/overview/roadmap-overview.ps1` は、版の段の表の各行に書いた本数を、その行の spec の数と比べ、違えば `band-count` の警告を出す。`finish.py --overview` は、警告があれば失敗で終わる。突き合わせが無いのは、`roadmap.md` の合計の行と台帳の見出し、`focus.md` の実数の行である。
- 触るファイル: `.claude/skills/kiro-next/scripts/`（新しい道具・`scan.py` 356 行・`finish.py` 121 行）、`kiro-next`・`kiro-wave`・`kiro-complete` の `SKILL.md`、`roadmap.md`・`focus.md`（書く場所を減らすとき）。クレートと `Cargo.lock` には触らない。
- 重なり: `doc-compat-architecture-rename` とは `kiro-next/SKILL.md` だけ（相手は 121 行目の名前を替える）。同じウェーブなら、この spec は 121 行目を変えず、道具の呼び出しは別の行に書く。`impl-check-tools` が `kiro-complete/SKILL.md` に書き足すなら、段が別であることを確かめる。`real-run-parts` とは重ならない。
- 規模: 5〜7 タスク。机も長い走りも要らない。優先度の区分: A。要件定義のモデル: Opus。クラウドで文書を作れる。分割の案: 無し。
