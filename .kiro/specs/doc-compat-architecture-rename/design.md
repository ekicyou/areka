# Design Document: doc-compat-architecture-rename

## Overview

`doc/COMPAT_ARCHITECTURE.md` を `doc/compat-architecture.md` へ改名し、案内 `doc/README.md` の表と、リポジトリの中の名指しを同じコミットで直す。使うのは `git mv`・語の置き換え・既にあるテストだけで、新しいコードも道具も足さない。読む人は、`doc/` に文書を足したり名指したりする開発者とセッションである。製品の動きは変わらない。

この文書のコマンドは Git Bash で、リポジトリ（ワークツリー）の根から打つ。2026-12-26 に `521ff83f0` の写しを作業用のフォルダに作り、改名から確かめまでを通した。文中の「写しでの値」はそのときの値で、`main` を取り込むと件数は動く。

「古い名前」「歴史の場所」「改名を述べる所」の意味は requirements.md と同じ。

### Goals
- 改名・表・名指しを 1 コミットで直し、照合テストが赤になるコミットを作らない。
- 残すべき所を書き替えていないことと、直すべき所が残っていないことの両方を、コマンドの出力で示す。

### Non-Goals
- 改名する文書の中身、ほかの文書の名前、照合テストの判定、名指しの行のほかの言い回しと行番号は変えない。

## Boundary Commitments

### This Spec Owns
- `doc/compat-architecture.md` という名前と、`doc/README.md` の 3 つの表のこの文書の行。
- 歴史の場所と改名を述べる所を除いた、古い名前の名指し。
- 照合テストの見本の名前 4 か所。

### Out of Boundary
- 歴史の場所のファイル。
- `/kiro-complete` のスキルと `workflow.md`。着地の時に足す確かめは、この文書の「着地の手順」に置く。
- リポジトリの外（GitHub の外からのリンク、この PC の Claude の記憶）。

### Allowed Dependencies
- Git Bash に付く `git`・`perl`・`grep`・`sed`・`diff`。
- 既にある `ukadoc-survey` と `log-capture-kit` のテスト。`Cargo.toml` と `Cargo.lock` は変えない。

### Revalidation Triggers
- 作業中のほかのブランチは、本 spec の着地の後に `main` を取り込み、`git grep -n COMPAT_ARCHITECTURE` で自分の足した名指しを探し直す。

## File Structure Plan

新しく作るファイルは無い。

| ファイル | 変えること |
|---|---|
| `doc/COMPAT_ARCHITECTURE.md` → `doc/compat-architecture.md` | `git mv` だけ |
| `doc/README.md` | 3 つの表（手順 2） |
| `crates/log-capture-kit/tests/doc_tree_guard_test.rs` | 見本の名前 4 か所 |
| クレートの 15 ファイル（`areka-emo-text`・`areka`・`areka-session`・`areka-placement`・`areka-ghost`・`areka-sakura`・`areka-sylphya`） | コメントの中の名前 |
| `.kiro/steering/`（`roadmap-history.md` を除く）・`.claude/skills/kiro-next/SKILL.md`・根の `README.md` | 名前 |
| `doc/` の中の文書と `doc/ukadoc-coverage/ledger/*.toml` 4 本 | 名前 |
| 未完了の spec の文書 | 名前。`msix-notification-listener/brief.md` の 1 行だけは、かっこ書きも消す |

クレートのファイルは、手順 2 の検索で決まる。上の表で名指していないファイルが当たっても、歴史の場所と改名を述べる所でなければ直す。

## 作業の手順

順は「取り込む → 前の測り → 直す → 確かめる → 1 コミット」である。ほかの 5 本を待たずに進め、着地だけを最後にする。変数は Bash の呼び出しをまたいで残らないので、手順 1〜3 の各コマンドの前に次の定義を置く。

```bash
# 定義
OLD=COMPAT_ARCHITECTURE; NEW=compat-architecture
HIST=(.kiro/specs/completed doc/archive .kiro/steering/roadmap-history.md 'doc/roadmap-overview-*.html')
PEERS=(msix-app-identity reactor-list-wait-cursor flele-spatial-effects script-impact-tiers real-run-parts)
LIVE=(. "${HIST[@]/#/:!}" ':!.kiro/specs/doc-compat-architecture-rename' "${PEERS[@]/#/:!.kiro/specs/}")
TWO=(':!doc/README.md' ':!crates/log-capture-kit/tests/doc_tree_guard_test.rs')
MAIN=$(git merge-base HEAD origin/main)
```

`PEERS` は並走の spec のフォルダで、直す対象からも検索からも外す。着地の手順では `PEERS=()` にして（外すと決めた spec があれば、それだけを残す）、残りを見落とさない。

`MAIN` は最後に取り込んだ `main` のコミットである。`origin/main` を直に使わないのは、同じリポジトリのほかのワークツリーの `git fetch` で動くためである。

### 手順 1: 取り込む・前の測り

1. `git fetch -q origin main` を打つ。5 本の着地は待たない。

2. `git merge --no-edit origin/main` で取り込み、`git status --short` が空であることを確かめる。`git rev-parse HEAD` の値を `BASE` として tasks.md の Implementation Notes に控える。

3. 改名を述べる行を洗い出し、requirements.md の一覧と突き合わせる。

   ```bash
   git grep -n "$OLD" -- "${LIVE[@]}" "${TWO[@]}" | grep -E 'doc-compat-architecture-rename|改名|名前を変え' | cut -c1-200
   ```

   写しでの値は 8 行で、一覧の 7 行と `msix-notification-listener/brief.md` の 1 行だった。`script-impact-tiers` のフォルダを外すので、7 行になる。ほかの行が出たら中身を読む。ふつうの名指しなら手順 2 で直る。改名を述べる行なら、実装の担当が requirements.md の一覧と手順 2 の除く条件の両方に足す。着地の手順で見つけたときも同じにする。足した行は、完了の報告と PR の本文に載せる。

4. 直す前の台帳の検査の出力を、作業用のフォルダ（`$SCRATCH`・リポジトリの外）へ取る。

   ```bash
   cargo run -q --locked -p ukadoc-survey -- check > "$SCRATCH/before.txt" 2>&1; echo "rc=$?"
   ```

### 手順 2: 直す

除く行は中身で見分ける。行番号は使わない。

```bash
# 直す
git mv doc/COMPAT_ARCHITECTURE.md doc/compat-architecture.md

git grep -lz "$OLD" -- "${LIVE[@]}" "${TWO[@]}" | xargs -0 perl -i -pe '
  next if $ARGV eq ".kiro/steering/roadmap.md" && /doc-compat-architecture-rename|^### .*の改名/;
  next if $ARGV eq ".kiro/specs/crate-tangle-src-folders/research.md" && /の名前を変え/;
  next if $ARGV eq ".kiro/specs/script-impact-tiers/brief.md" && /doc-compat-architecture-rename/;
  s/COMPAT_ARCHITECTURE/compat-architecture/g;
  s/（`doc-compat-architecture-rename` の後は新しい名前のファイル）// if $ARGV eq ".kiro/specs/msix-notification-listener/brief.md";
'

perl -i -pe '
  s/^\| `COMPAT_ARCHITECTURE\.md` \|/| `compat-architecture.md` |/;
  $_ = "" if /^\| `doc\/COMPAT_ARCHITECTURE\.md` \|/;
  $_ .= "| `doc/COMPAT_ARCHITECTURE.md` | `doc/compat-architecture.md` |\n" if /^\| `doc\/shiori\/equivalence_evidence\.toml` \|/;
' doc/README.md

perl -i -pe 's/COMPAT_ARCHITECTURE/SAMPLE_DESIGN_NOTES/g' crates/log-capture-kit/tests/doc_tree_guard_test.rs
git add -A
```

- **語**: `.md` を付けずに探すので、`_Boundary:_` の行の 8 か所も一緒に直る。
- **改行と文字コード**: Git Bash の `perl` は LF をそのまま書く。写しでは、変えた 301 ファイルが全部 `i/lf w/lf` のままだった。
- **`doc/README.md`**: 直下の表は 1 列目の名前だけを替え、行の位置を動かさない。例外の表はこの文書の行だけを消す。対応の表は最後の行（`equivalence_evidence.toml`）の後に 1 行足す。
- **見本の名前**: `doc/SAMPLE_DESIGN_NOTES.md` にする。大文字と下線を含むので決まりに合わない。リポジトリに同じ名前は無く、見本の中の `doc/OLD_RULES.md` とも違う。古い名前と同じ長さなので、`cargo fmt` の折り返しも変わらない。

### 手順 3: 確かめてからコミットする

`BASE` には手順 1 で控えた値を入れる。コミットの前に、`git add -A` した中身で確かめる。`MAIN` か `BASE` が空だと `2.7` と `3.4` は `fatal:` を出しながら 0 と数えるので、先頭の 1 行で両方が在ることを確かめる。`refs ok` が出ないとき、または `fatal:` が 1 行でも出たときは不合格とする。

```bash
# 確かめ
git cat-file -e "$MAIN^{commit}" && git cat-file -e "$BASE^{commit}" && echo "refs ok"
echo "1.2"; git rev-parse "$MAIN:doc/COMPAT_ARCHITECTURE.md" :doc/compat-architecture.md
echo "1.1"; git ls-files doc | grep -c "$OLD"
echo "2.5"; git grep -n "$OLD" -- "${LIVE[@]}" | cut -c1-120
echo "2.6"; for h in "${HIST[@]}"; do echo "$h: $(git grep -l "$OLD" -- "$h" | wc -l)"; done
echo "2.7"; git diff --cached --no-renames --name-only "$MAIN" -- "${HIST[@]}" | wc -l
echo "2.3"
side() { git diff --cached --no-renames -U0 "$BASE" -- . "${TWO[@]}" ':!doc/COMPAT_ARCHITECTURE.md' ':!doc/compat-architecture.md' ':!.kiro/specs/doc-compat-architecture-rename' | grep -aE "^[$1]" | grep -avE '^(--- a/|\+\+\+ b/)' | cut -c2-; }
echo "lines: $(side - | wc -l) $(side + | wc -l)"
diff <(side - | sed "s/$OLD/$NEW/g") <(side +)
echo "3.4"; git diff --cached --name-only "$BASE" -- '*Cargo.toml' '*Cargo.lock' | wc -l
git diff --cached -U0 "$BASE" -- crates "${TWO[@]}" | grep -E '^[-+]' | grep -vE '^(--- a/|\+\+\+ b/)' | grep -vcE '^[-+]\s*//'
echo "eol"; git diff --cached --name-only --diff-filter=d -z "$BASE" | xargs -0 git ls-files --eol | awk '{print $1,$2}' | sort | uniq -c
```

| 要件 | 合格の条件 | 写しでの値 |
|---|---|---|
| 1.2 | 2 つのハッシュが同じ | 同じ |
| 1.1 | 0 | 0 |
| 2.5 | 出た行が、requirements.md の一覧の行と `doc/README.md` の対応の表の 1 行だけ。対応の表の 1 行は必ず出る（1.5）。一覧の行が着地や roadmap の更新で減るのはよい | 8 行 |
| 2.6 | 4 つとも 1 以上 | 859・1・1・1 |
| 2.7 | 0 | 0 |
| 2.3 | 行数が同じで、`diff` に出る違いは `msix-notification-listener/brief.md` のかっこ書きの 1 行だけ | 687 行ずつ・違い 1 行 |
| 3.4 | どちらも 0（`Cargo` のファイルの差分・コメントでない行の差分） | 0・0 |
| 改行 | `i/lf w/lf` の 1 種類だけ | 1 種類 |

4.4 は 2.3 の確かめに含まれる。`git diff --cached "$BASE" --stat -- .claude/skills/kiro-next/SKILL.md` が 1 行の差であることも見る。

続けてテストと道具を回す。どれも触ったクレートだけで、全体テストは回さない。

```bash
cargo test -q --locked -p log-capture-kit --test doc_tree_guard_test
cargo fmt --all -- --check
cargo run -q --locked -p ukadoc-survey -- check > "$SCRATCH/after.txt" 2>&1; echo "rc=$?"
cmp "$SCRATCH/before.txt" "$SCRATCH/after.txt" && echo same
cargo test -q --locked -p ukadoc-survey
```

- 3.1・3.2: 照合テストが緑。差分は見本の 4 行だけ。
- 3.3: `check` が前後とも `rc=0` で、出力が 1 バイトも違わない。報告の古さは `cargo test -p ukadoc-survey` が見るので、緑なら作り直しは要らない。写しでは出力が同じで、テストも全部緑だった。

全部そろったら 1 コミットにする。合わなければ、直して確かめをはじめからやり直す。

## 着地の手順（`/kiro-complete` との合わせ方）

`/kiro-complete` は全タスクが `[x]` であることを入口で求める。着地の直前の取り込みはその後に起きるので、下の作業はチェックボックスのタスクにできない。tasks.md には「着地の時にすること」という節を置き、チェックボックスを付けずにこの節を名指す。`/kiro-complete` が初めに読む Implementation Notes にも、その節を名指す 1 行を置く。

0. **待つ（4.1）**: `/kiro-complete` を始める前に、5 本が着地したことを確かめる。`WAIT` が 1 行でも出たら始めない。開発者がウェーブから外すと決めた spec の `WAIT` だけは無視してよい。その spec は、以後の `PEERS` に残す。

   ```bash
   git fetch -q origin main
   for s in msix-app-identity reactor-list-wait-cursor flele-spatial-effects script-impact-tiers real-run-parts; do
     MSYS_NO_PATHCONV=1 git cat-file -e "origin/main:.kiro/specs/completed/$s/spec.json" 2>/dev/null && echo "OK $s" || echo "WAIT $s"
   done
   ```

1. **取り込みと 2 度目の検索（4.2・4.3）**: 「定義」の `PEERS` を `PEERS=()` に替えて使う（外すと決めた spec があれば、それだけを残す。下の 3 も同じ）。 `/kiro-complete` の前置きステップ 6 は、マージの机の番を取ってから `main` を取り込む。番を持つ間は、机を使うほかのセッションが着地しない。この取り込みの直後で、spec のフォルダを `completed/` へ移す前に、「定義」と `git cat-file -e "$MAIN^{commit}" && echo "refs ok"` に続けて、手順 3 の `1.2`・`1.1`・`2.5`・`2.6`・`2.7` を打つ（`BASE` は要らない）。机が使えない回は、ステップ0 で衝突の有無によらず `git merge --no-edit origin/main` をしてから打つ。
   - `2.5` に一覧の外の行が出たら、中身を読む。改名を述べる行なら、一覧と除く条件に足す。ふつうの名指しなら、手順 2 の 2 つ目のコマンド（`git grep -lz … | xargs -0 perl …`）をもう 1 度打つ。除く行は残り、直し終えた行には何も起きない。`doc/README.md` か照合テストの行なら手で直す。
   - `2.7` に歴史の場所のファイルが出たら、`git checkout "$MAIN" -- <そのファイル>` で `main` の中身へ戻す。こちらが名前を直した文書を、相手の spec が `completed/` へ移すと、git が衝突を出さずに書き替えることがあるためである。
   - 直したら `git add -A` して打ち直し、アーカイブの前にコミットする。クレートか台帳を直したときは、手順 3 のテストも回す。
2. **アーカイブと全体テスト**: 続きは `/kiro-complete` のとおりに進める。本 spec のフォルダは `completed/` へ移り、歴史の場所になる。`2.7` はこの移動を拾うので、アーカイブの後は打たない。全体テストは、取り込みと直しの後の 1 回だけになる。
3. **push の直前**（ステップ8 の最初の `git push` の前）: `git fetch -q origin main` の後、`git log --oneline HEAD..origin/main` が空なら、そのまま着地する。空でなければ `main` を取り込む。`1.2`・`1.1`・`2.5`・`2.6` を打ち、`2.7` は `':!.kiro/specs/completed/doc-compat-architecture-rename'` を足して打つ。`roadmap-history.md` に出た差が `/kiro-complete` の書いた行だけなら合格とする。全体テストを回し直すかどうかは、次で決める。
   - `git diff --name-only <全体テストを起動したコミット> HEAD` に出るのが、`.kiro/` と `.claude/skills/` の下と、`/kiro-complete` のステップ7-3 が許すものだけなら、全体テストは回し直さない。代わりに `cargo test -q --locked -p log-capture-kit --test doc_tree_guard_test` と `cargo test -q --locked -p ukadoc-survey` を回し、どちらも緑を確かめる（後者は `.kiro/specs` と roadmap.md を読む）。
   - ほかが 1 つでもあれば（`crates/`・`doc/`・`Cargo` のファイルなど）、または別のクレートのテストが読む `.kiro/specs/completed/` の 2 ファイル（`areka-P0-dpi-transition-atomicity/signoff-procedure.md`・`areka-P0-emo-text-line-height-canon/verification/evidence/README.md`）が変わっていれば、ステップ7-4 で回し直す。
   - ステップ7-3 より広く許すのは本 spec だけの決まりで、スキルの文は変えない。
   - 不合格なら 1 と同じ直し方をしてコミットし、この 3 をはじめからやり直す。
   - PR を作った後に `main` が進んでいたときも同じことをし、`gh pr merge` の前に必ずもう 1 度 `git push` する。`gh pr merge` は GitHub にある枝をマージするので、push していない直しは入らない。

## Requirements Traceability

| 要件 | 実現する所 |
|---|---|
| 1.1, 1.2 | 手順 2 の `git mv`・手順 3 の `1.1` `1.2` |
| 1.3, 1.4, 1.5 | 手順 2 の `doc/README.md` の直し・照合テスト（1.5 は `2.5` の出力の 1 行） |
| 2.1, 2.2, 2.4 | 手順 2 の置き換えと除く条件・手順 3 の `2.5` `2.7` |
| 2.3 | 手順 2 の置き換え・手順 3 の `2.3` |
| 2.5, 2.6, 2.7 | 手順 3 の同じ番号 |
| 3.1, 3.2 | 手順 2 の見本の名前・照合テスト |
| 3.3 | 手順 1 の前の測り・手順 3 の `cmp` と `cargo test -p ukadoc-survey` |
| 3.4 | 手順 3 の `3.4` |
| 4.1 | 着地の手順の 0（`WAIT` なら始めない） |
| 4.5 | 定義の `PEERS`・手順 1 の 1 |
| 4.2, 4.3 | 着地の手順の 1・3 |
| 4.4 | 手順 2 の置き換え・手順 3 の `2.3` と `--stat` |
| 4.6 | 手順 1 の 2 → 手順 2 の 1 コミット |

## Testing Strategy

新しいテストは足さない。確かめは手順 3 の表とテストが全部で、全体テストは `/kiro-complete` の 1 回が担う。照合テストは、直下の表の行の直し忘れと例外の行の消し忘れを赤にする。対応の表は照合テストが読まないので、`2.5` の出力で確かめる。

## タスク分解への申し送り

- 手順 2 と手順 3 のコミットまでは、1 つのタスクにする。分けると照合テストが赤のコミットができる。
- 手順 1 のタスクは、5 本を待たずに始める（4.5）。待つのは着地の手順だけである。
- 実装は順番に進める。並べて進められる所は無い。
