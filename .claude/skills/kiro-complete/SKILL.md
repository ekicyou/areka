---
name: kiro-complete
description: 'Kiro仕様駆動開発のSpec完了ワークフローを実行する。未解決問題の棚卸（原則その場で解決・spec の外に手が届いても直す・他specと重なるものはbriefへ申し送り・裁定や spec 1 本規模の例外だけ/kiro-discoveryで起票）→DoD静的ゲート→コミット→completedフォルダ移動→spec.json更新→参照パス修正（spec文書＋ソース全域）→アーカイブのコミット→全体テスト1回（整形・ライセンス込み・移動後）を裏で起動し、その待ち時間にROADMAP更新・スキルドキュメント同期・PR文面の下書きを並行実施→判定と最終コミット→PR作成→squashマージまでを中断なく完遂する。mainへの統合はこのPRが唯一の経路（直push禁止）。Use when: 実装完了を承認する, 承認してください, 完了を承認, spec承認, approve implementation, kiro承認完了。DO NOT USE when: 実装が完了したのみ（承認の明示がない場合）、タスクが終わっただけ'
allowed-tools: Bash, Read, Write, Edit, Glob, Grep, AskUserQuestion
argument-hint: <feature-name>
---

# Kiro Spec 完了ワークフロー

## 発動条件（必須）

> **⚠️ このスキルは開発者の明示的「承認」がある場合にのみ発動する。**

### ✅ 発動する（承認の明示がある）
- 「実装完了を**承認**します」「**承認**してください」
- 「このspecを**承認**する」「**approve**」「kiro **承認**完了」

### ❌ 発動しない（承認の明示がない）
- 「実装が完了した」「タスクが全部終わった」
- 「spec完了」「アーカイブしてほしい」などの曖昧な表現のみ
- AIが自律的に「完了したと判断」した場合

### 承認が不明瞭なとき
発動を迷う場合は **発動しない**。必要なら開発者に確認する:
> 「実装完了の承認をいただけますか？承認いただいた場合、完了ワークフローを実行します。」

---

## いつ使うか
- 開発者が上記「発動する」に該当する承認を**明示的に**宣言したとき
- tasks.md の全タスクが `[x]` 完了している状態で使用
- 設計文書リフレッシュが完了した後

## 完了基準の権威（ベースライン内蔵 + 任意の workflow.md）

> **このスキルはベースラインの完了基準（DoD）・コミット規約を内蔵し、単体で機能する。**
> 完了基準（DoD）、コミット規約、ドキュメント更新判定の既定値はこのスキル内に定義する（下記）。
> **`.kiro/steering/workflow.md` が存在する場合のみ**、それを追加の権威として優先し、定義されたゲートをベースラインに上乗せする。存在しなければベースラインのみで完了できる。

## 哲学
- **中断せず一連で完遂する** — 全ステップを止めずに実行
- **VSCodeの変更ファイル確定挙動を回避** — spec.json編集は移動後に行う
- **ベースライン完了基準を内蔵** — DoD・コミット規約はこのスキルが既定値を持つ。`.kiro/steering/workflow.md` が存在すればそれを優先（任意）
- **mainへの統合はPRが唯一の経路** — フィーチャーブランチはハーネスのワークツリーが供給。1 feature = 1 branch = 1 PR。`{default-branch}` への直接 push は一切行わない
- **繰り返し仕様は移動しない** — 繰り返し実行型の仕様は常に `.kiro/specs/` 直下に留まる
- **未解決問題を取りこぼさない** — アーカイブした後では拾い漏れに気付けない。DoD ゲートより前に棚卸しし、原則その場で直し、例外に当たるものだけ申し送り・起票する（冒頭ステップ）
- **移動はコードを壊し得る** — ソースが spec 文書を実ファイル読みしていればアーカイブ移動で壊れる。参照検索はソース全域まで及ぼし（ステップ4-2）、**全体テストは移動をコミットした後に回す**（ステップ5）
- **全体テストは 1 回・移動の後で回す** — 全体テストの 1 回は約 32 分かかる。以前は移動の前（DoD ゲート）と後（移動後ゲート）で 2 回回していたが、**移動後の 1 回は移動前の 1 回を包含する**（同じコードに加えて移動の影響まで見る）ので、整形・ライセンスも込みで移動後の 1 回にまとめる。確かめる範囲は減らず、待ち時間が半分になる
- **待ち時間は並行レーンで使う** — 全体テストは裏で回し、その間にテストの結果に左右されない作業（ROADMAP・steering・スキル文書の更新、PR 文面の下書き、`gh` の認証確認）を進める。並行レーンで触ってよいものは**テストが読まないファイルだけ**に限る（ステップ6）
- **全テストは全体テストのスクリプト `tools/test-all.ps1` で回す** — `cargo test --workspace` を直に叩くと i686 の準備が抜け、終了コードも見落としやすい（ステップ5）

## 前提条件
- `.kiro/specs/{feature}/tasks.md` の全タスクが完了
- 設計文書と最終実装の整合確認済み

## 例外: 繰り返し仕様

レビュー・ループのような繰り返し実行型仕様は `completed/` に**移動しない**。

判定基準:
- spec.json や requirements.md に「繰り返し」「repeatable」「定期実行」「ループ」等の記述がある
- `/kiro-impl` のたびにタスクがリセットされる設計

繰り返し仕様の場合:
1. 冒頭ステップ・ステップ0〜2 を実行する
2. ステップ3〜4（移動・spec.json・参照パス）をスキップ（`completed/` へは移動しない）
3. tasks.md のチェックボックスをリセット（全 `[x]` → `[ ]`）してコミットし、ステップ5（全体テストの起動）・ステップ6（並行レーン）・ステップ7（判定と最終コミット）を実行する
4. ステップ8（リモート同期＝PR ベース）を実行

---

## 全体の流れと時間の使い方

```
冒頭 棚卸・その場の修正・起票 ─┐
0  portable context・gh 確認    │ 直列（数分）
1  DoD 静的ゲート（Spec 等）    │
2  未コミットのコミット         │
3  completed/ へ移動・spec.json │
4  参照パスの更新               │
5  アーカイブのコミット → 全体テスト（-Format -License）を裏で起動 ─┐
6  並行レーン: ROADMAP／steering／スキル文書・PR 文面の下書き      │ 並行（約 32 分）
7  完了通知を待って判定 → 最終コミット → 全体テスト済みの印 ←──────┘
8  PR 作成（在れば使い回す）→ 的のビルドの CI が走る PR だけ緑待ち → squash マージ
```

- **全体テストはステップ5 の 1 回だけ**。これが Format / Test / License のゲートであり、同時に移動後のゲートでもある。
- ステップ5 より前に、**テストが読むものをすべて確定させる**（コード・起票による spec ディレクトリの増減・参照パスの書き換え）。ステップ5 より後は、テストが読まないものしか変えない（ステップ6 の許可範囲）。

---

## 手順

### 前置きステップ: マージの机（areka-impl-watch）

マージをリポジトリごとに 1 本ずつ通すため、冒頭ステップより前に、並走するセッションが共有するコンソールアプリ `areka-impl-watch.exe` のマージの机の番を取る。完了の手順は roadmap.md・台帳の数・生成した報告を触るので、手順の全部が机の番の中に入る。机の状態の正本はアプリの状態で、ここに書くのはその呼び方の約束である。手順書は `doc/impl-watch.md`。

- **机のコマンドを呼ぶのは主の会話だけ**。サブエージェント（テスト・文書の並行レーンなど）には `areka-impl-watch.exe` を走らせない（1 つのセッションが 1 つの参加者）。
- **1 つの作業木で机を使うセッションは 1 つ**。同じ作業木の 2 つのセッションは識別が同じになり、互いの見張りを外し合う。

#### 机の呼び方の約束

- 受け継いだ環境変数をそのまま使う。値を設定・変更・書き替えしない。`/c/…` の形へ直さない・`cd` しない・コマンドの前へ `AREKA_IMPL_WATCH_HOME=…` を置かない。
- 机の段の中で実行ファイルをビルド・コピー・置き換えしない。置き場所の下のファイルを手で書き替え・消さない。ほかのセッションの見張りや待ちのプロセスを止めない（推測で `kill` しない）。`clear`（全部）を呼ばない。
- 見回り・時間を決めた繰り返し・定期の `status` をしない。ふだんの流れでは `status` も `status.md` も読まない。セッションを起こすのは待ちのコマンドが終わったときだけ。
- 机について開発者へ伝えるのは、1 つの出来事につき 1 行。

**机の前置き（1 回の Bash・前景）**: 前置きステップの初めに 1 回呼ぶ。`/kiro-impl` の机の段と同じ字で書く。

```bash
ID=$(basename "$(git rev-parse --show-toplevel)"); R=$(basename "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")")
if [ -z "$AREKA_IMPL_WATCH_HOME" ]; then echo "desk: skip no-home"
elif [ ! -f "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" ]; then echo "desk: skip no-exe"
elif ! [[ "$ID" =~ ^[A-Za-z0-9._-]{1,100}$ && "$R" =~ ^[A-Za-z0-9._-]{1,100}$ ]]; then echo "desk: skip bad-name $ID $R"
else echo "desk: id=$ID repo=$R"; fi
```

- 識別 `<ID>` は作業木の最上位のフォルダの名前。作業木の名前から求めるので、Claude のセッションが替わっても同じ値になる。
- リポジトリ `<R>` は共通の git フォルダ（`.git`）の親の名前で、どの作業木から呼んでも同じ。`origin` の URL は資格情報つきなので使わない。
- 名前 `--name` には spec の名前を渡す。`merge` の `--spec` にも同じ名前を渡す。
- 形に合わなければ別の値をこしらえず `skip`。
- 出力の `id=`・`repo=` の値を覚え、以後のコマンドへ字のまま書く（Bash の変数はコマンドをまたいで残らないため）。会話の圧縮で忘れたら、前置きをもう 1 度呼ぶ（同じ値が出る）。

**呼ぶ形**（どのコマンドも同じ）:

```bash
"$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" <コマンド> <引数> 2>&1; echo "exit=$?"
```

- `2>&1` で標準エラーの 1 行（`gone:`・`not applied:`・`already running`・断りの文）も同じ出力に入れる。読むのは最後の `exit=<n>` とその前の 1〜2 行だけ。
- **バックグラウンド**（Bash の `run_in_background`）: `watch`・`merge --wait`・`request --wait`・`stopped --wait`・`resume`。走らせたら、その種類と実行の番号を会話に覚える（「自分の待ち」）。
- **前景**: `leave`・`merged`・`return`・`cancel`・`loadrunning`、それに訳を調べるときの `status`。
- このスキルが呼ぶ排他テストの机の申し込みと返し（ステップ5-2 の「全体テストの前後の机」）:
  ```bash
  "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" request --id <ID> --repo <R> --desk test --purpose "kiro-complete full test" --wait 2>&1; echo "exit=$?"
  "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" return --id <ID> --desk test 2>&1; echo "exit=$?"
  ```
  番は `granted test` で来る。マージの机を持ったままの申し込みは、排他テストの机だけなら通る（ほかの組は断られる）。`return --desk test` は排他テストの机だけを返し、マージの机は持ち続ける（`--desk` を付けない `return` もマージの机は返さない）。

#### 終わり方の表（`kiro-impl` と同じ行）

`kiro-impl` の「How each ending is handled」と同じ行を、日本語で写したもの。`kiro-complete` はマージの机を持つので、`cancel` を使う行だけ扱いが違う（行の中に「`kiro-impl` と違う」と書く）。`cancel` は識別の申し込み・排他テストの机・ひとり占めに加えて、マージの机とマージの申し込みも外す（`plan.rs` の `remove_from`）ため、マージの机を持つ間や待つ間に呼ぶとマージの番を失う。

| 終わったもの | 出力 | すること |
|---|---|---|
| 見張り | `exit=0`・`stop requested by <X>` | 停止要請。各スキルの「止まる切れ目」で `stopped --wait` |
| 見張り | `exit=0`・`already stopped; …` | 「止まった」を記録し直さず `resume` をバックグラウンドで |
| 見張り | `exit=1`・`AREKA_IMPL_WATCH_HOME …` | その回の机の段を止めて 1 行（標準エラーの行をそのまま）・最後の報告にも残す |
| 見張り | `exit=1`・`a watch wait for <ID> is already running` | 自分の見張りが走っていれば何もしない。覚えが無ければ、下の「残りの見張りの外し方」の 1 本をバックグラウンドで走らせ、1 行で伝える。抜けたので持っていた申し込みがあれば、その 1 本が終わる前に申し込み直す |
| 見張り | `exit=1`・上のほか | 直ちに 1 回だけ立て直す。立て直しも同じ文の 1 なら終了コード 1 の表の行に従い、直らなければその回の机の段を止めて最後の報告に残す |
| 見張り | `exit=3` | 今の見張り（最後に走らせた見張りの実行）でなければ何もしない。今の見張りで、参加を終えた（実行の終わりの `leave`・`merged`）後なら何もしない。それ以外は 1 行伝えて立て直し、持っていた申し込みを申し込み直す（マージの机を持っていた・待っていたら前置きステップの 7。排他テストの机を持っていた・待っていたらステップ5-2 の「全体テストの前後の机」の 4） |
| 再開の待ち（`stopped --wait`・`resume`） | `exit=0`・`resumed` | 見張りを立て直してから、止まった所の次へ |
| 再開の待ち | `exit=0`・`stop requested again by <X>` | 作業に戻らず、もう一度 `stopped --wait` |
| 再開の待ち | `exit=3` | 見張りを立て直して続ける |
| 再開の待ち | `exit=1`・`a resume wait for <ID> is already running` | 前の再開の待ちが走っている。何もしない |
| `merge --wait` | `exit=1`・`a merge wait for <ID> is already running` | 自分の待ちが走っていれば何もしない。覚えが無ければ `cancel --id <ID>` → 申し込み直す → 1 行（`kiro-complete` だけの行。`merge --wait` を呼ぶのは前置きステップの 5 と 7 だけで、そのときはどの机も持っていない） |
| `merge --wait` | `exit=3`・`not applied: return the test and sole desks before merge`／`not applied: a desk request is waiting; merge after it is granted and returned` | この識別に机の持ち主か机の申し込みが残っている（前置きの時点ではこのスキルはまだ机を持たないので、同じ作業木のほかのセッションか残りの記録）。状態を変えずに断られた。`cancel` しない。1 行伝えて開発者の指示を待つ |
| `request --wait` | `exit=0`・`granted test` | 番が来た（ステップ5-2 の「全体テストの前後の机」の 2） |
| `request --wait` | `exit=3`・`not applied: desks are held; only a merge holder may add the test desk` | 机を持ったまま別の組を申し込んだ。状態は変わっていない。`status` を読まずに、持っている机を `return --id <ID>`（`--desk` なし。マージの机は返さない）で返してから申し込み直し、1 行で知らせる |
| `request --wait` | `exit=3`・`not applied: a different desk request is already waiting` | この識別で別の組の申し込みが待っている。状態は変わっていない。`status` を読まない（`return` は申し込みを外さない）。**`kiro-impl` と違う**: マージの机を持つ間は排他テストの机のほかの組を申し込めず、別の組の申し込みを持つ者はマージの机を申し込めないので、この手順の中では起きない（前のセッションの残りなどの思わぬ状態）。`cancel` はマージの机も外すので呼ばない。1 行伝えて開発者の指示を待つ |
| `request --wait` | `exit=3`・`not applied: a merge request is waiting; …` | この識別がマージの机を待っている（まだ持っていない）。状態は変わっていない。`cancel` しない。**`kiro-impl` と違う**: 自分が前置きステップの 7 で申し込み直したマージの待ちなら、その `granted merge …` を待ち、前置きステップの 6 の形で既定の枝を取り込み直してから申し込み直す（1 行）。覚えが無ければ、同じ作業木のほかのセッションか残りの記録が待っている。1 行伝えて開発者の指示を待つ |
| `request --wait` | `exit=3`・`gone: request gone` | 申し込みが外された（取り下げ・実行の終わり・回収・消去）。自分の `cancel` の後なら何もしない。それ以外は 1 行伝え、見張りを先に立て直してから申し込み直す（記録ごと消えてマージの机も失っていれば前置きステップの 7、排他テストの机を持っていた・待っていたらステップ5-2 の「全体テストの前後の机」の 4） |
| `request --wait` | `exit=1`・`a request wait for <ID> is already running` | 自分の待ちが走っていれば何もしない。**`kiro-impl` と違う**: 覚えが無くても `cancel --id <ID>` しない（マージの机も外れる）。前のセッションの残りの待ちが同じ申し込みを待っているので、1 行伝えて開発者の指示を待つ |
| `merge --wait`・`request --wait`・再開の待ち | `exit=1`・上のほか（`state.lock is busy …` を除く） | 待ちだけが終わったので、停止要請中か「止まった」の間か、再開して見張りを立て直す前なら、外されていることがある（`wait absent`）。見張りが終わっていれば先に立て直し、その終わり方に従う（走り続ければ「作業中」）。`merge --wait` と `request --wait` は、続けて 1 回だけ申し込み直す。また同じ文の 1 なら、手順書 5 節の終了コード 1 の表に従う |
| `return` | `exit=3`・`not applied: not the holder of that desk`／`not applied: holds no desk to return` | 机はすでに自分のものでない（記録が消えた など）。返し直さず、1 行伝えて続ける |
| `return` | `exit=3`・`not applied: a running load test returns test and sole together` | `--desk` を付けずに `return --id <ID>` を呼び直す（マージの机は返さない） |
| `loadrunning` | `exit=3`・`not applied: the test desk or the sole desk already has a holder`／`not applied: a merge request is waiting; …` | 持ち主にならない。1 行伝え、その計測を記録しないまま開発者の指示を待つ |
| `leave`・`merged`・`return`・`cancel`・`loadrunning` | `exit=1`・下の 2 行のほか | 標準エラーの 1 行をそのまま伝え、手順書 5 節の終了コード 1 の表に従う。直らなければその回の机の段を止めて最後の報告に残す |
| どれでも | `exit=1`・`state.lock is busy …` | 間を置かずに 1 回だけ呼び直す（実行ファイルが自分で 10 秒待ってから断るので、スキルの側で待たない）。続けばその回の机の段を止めて最後の報告に残す |
| どれでも | `exit=2` | 呼び方の誤り。スキルの文の誤りなので、その回の机の段を止めて最後の報告に残す |

- 立て直し・申し込み直しは、同じ出来事で 2 つの待ちが続けて終わっても、それぞれ 1 回だけ行う。2 度目が `already running` で終わっても害の無いものとして扱う。
- 終わりの知らせは中身（出力の文）で読む。「自分の見張り・待ち・申し込みか」の覚えに頼るのは、見張りの `already running` の自分か残りかの分かれ目と、申し込みの `already running`・`a merge request is waiting` の自分か残りかの分かれ目だけ。
- **残りの見張りの外し方**: 前のセッションの残りの見張りは、`leave` の後に記録の消えたことを次の見回り（実行ファイルの見回りは 1 秒ごと・`wait.rs` の `POLL`）で見つけて終わるまで、自分の識別の見張りの錠を持ち続ける。直ちに立て直すと、その錠にぶつかって `already running` になる。そこで、外す・待つ・立て直すを 1 本のバックグラウンドの Bash にまとめ、セッションを起こすのは終わりの 1 回だけにする:

```bash
"$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" leave --id <ID> 2>&1; sleep 3; "$AREKA_IMPL_WATCH_HOME/areka-impl-watch.exe" watch --id <ID> --repo <R> --name <feature> 2>&1; echo "exit=$?"
```

  - `sleep 3` は見回りの間隔 1 秒の 3 回分。読むのは最後の `exit=` と見張りの行だけ（`leave` の行は読まない）。この 1 本を「今の見張り」として覚える。
  - この `leave` は参加を終えたことに数えない（参加を終えるのは実行の終わりの `leave` と `merged` だけ）。
  - この 1 本がまた `already running` で終わったら、繰り返さず、その回の机の段を止めて最後の報告に残す。


#### 会話が覚えるもの
- 会話が覚えるもの: 机の段が `on`（`id`・`repo`）か `off`（訳）／見張りの実行の番号／停止の状態（無し・停止要請を受けた・止まった）／排他テストの机（無し・待っている・持っている）と、その申し込みがどの全体テストの走行（5-2・7-4 の回し直し）のためか／マージの机（無し・待っている・持っている・自分で外した）／参加を終えたか（実行の終わりの `leave`・`merged` の後。残りの見張りの外し方の `leave` は数えない）。
- 「今の見張り」は最後に走らせた見張り（残りの見張りの外し方の 1 本を含む）の実行の番号。終わった見張りの 3 は、それが今の見張りのときだけ扱う。立て直す前の古い見張りの終わりは読み流す。
- 正本はアプリの状態である。会話の覚えが消えても、前置きと終わり方の表だけで元へ戻れる（失うのは見張りの `already running` の自分か残りかの見分けと、申し込みの `already running`・`a different desk request is already waiting`・`a merge request is waiting` の自分か残りかの見分けだけ。見張りは残りの扱いに倒し、申し込みの 3 行は「覚えが無い」の扱いに倒す）。

#### 実行ファイルが無いときの案内（`desk: skip no-exe`）

案内するコマンドは、メインの作業コピー（共通の git フォルダ `.git` の親。`git rev-parse --path-format=absolute --git-common-dir` の親を `cygpath -w` などで `C:\…` の形にしたもの）の道具の絶対パスで書く。

```
pwsh -NoProfile -File <メインの作業コピー>\tools\impl-watch-install.ps1
```

既定の枝の最新を取り込んだ作業コピーで走らせる旨を添える。スキルはこのコマンドを案内するだけで、自分では走らせない。

#### 前置きステップの手順

1. **机の前置き**を呼ぶ。`desk: skip no-home|no-exe|bad-name` なら別の値をこしらえず、訳を記録し、開発者へ 1 行（`no-exe` は上の案内のコマンドを添える）伝え、チェックリストと最後の報告に「飛ばした・訳」を残す。この回は机のコマンドを 1 つも呼ばずに冒頭ステップへ進む（机は助けであり、使えないことで完了の手順を止めない）。
   - `no-home`: `机の段を飛ばしました（環境変数 AREKA_IMPL_WATCH_HOME が空）`
   - `no-exe`: `机の段を飛ばしました（置き場所に areka-impl-watch.exe が無い）。置くには: <上の案内のコマンド>`
   - `bad-name`: `机の段を飛ばしました（作業木かリポジトリの名前が識別の形に合わない: <ID> <R>）`
2. **見張り**: このセッションが立てた見張りが走っていなければ、`watch --id <ID> --repo <R> --name <feature>` をバックグラウンドで走らせる（走っていれば重ねて立てない）。ここからステップ8 の後の記録までが参加の区間。
3. **停止要請**: ここまでに見張りの `stop requested by <X>` を受けていたら、直ちに `stopped --id <ID> --wait` をバックグラウンドで走らせる（作業の途中でないので、ここが完了の手順の「止まる切れ目」。番を待つ間に受けたときも同じ）。止まっている間も、次の 4・5 の申し込みと番の待ちだけはしてよい。それ以外の段には入らない。
4. **バグの印**: `brief.md` の「優先度の区分」を含む行のうち最後の行の値が `B` で始まるなら `--bug` を付ける（区分は後の再測定で書き直されるので最後の行を読む）。見つからなければ付けない。
5. **申し込む**: `merge --id <ID> --repo <R> --spec <feature> [--bug] --wait` をバックグラウンドで申し込み、開発者へ「マージの机の番待ち」と 1 行伝えてターンを終える。**番が来るまで、冒頭ステップを含む完了の手順のどの段にも入らない。**
6. **番が来たら**（`granted merge repo=<R>; last: …`）: ステップ0 の 1・2 の決め方で `{remote}`・`{default-branch}` を決め、`git fetch -q {remote} {default-branch}` → `git merge --no-edit {remote}/{default-branch}` で既定の枝を取り込む（ハーネスの同期の道具は資格情報つきの URL を断るので使わない。出力に URL を出さない）。ぶつかったら直してから続ける（番は持ったまま）。`last:` の 1 行を報告に添えて冒頭ステップへ進む。止まっている間に番を受けたら、再開（`resumed`）を待ってから取り込みへ進む。
7. **番の待ち・番の中の 3**:
   - `merge --wait` が `exit=3` で、自分の `cancel` の後でない（申し込みが消えた）: 開発者へ 1 行伝え、見張りを立ててから 5 の形で申し込み直す。自分の `cancel`（下の「中断条件」）の後の 3 は何もしない。
   - 番を持っている間に見張りが `exit=3`（記録が消えた）: ステップ8 の PR のマージへ進まない。見張りを立て直して 5 の形で申し込み直し、番が来てから 6 の形で既定の枝を取り込み直して続ける。知らせが手順の途中に来たら覚えておき、ステップ8 の PR のマージの前で番を持っていることを確かめる（ステップ8 の「マージの机」）。

### 冒頭ステップ: 未解決問題の棚卸（原則その場で解決・例外だけ既存 spec へ申し送り／`/kiro-discovery` で起票）

DoD ゲートより前に、**実装中に発生した未解決問題のうち未起票のもの**を棚卸しし、**原則このブランチでその場で解決**し、手順 3 の例外に当たるものだけを申し送りまたは起票する。完了してアーカイブした後では拾い漏れに気付けなくなるので、必ず最初に行う（繰り返し仕様でも行う）。その場の修正も全体テスト（ステップ5）の対象になるよう、テストの起動より前に済ませる。

1. **未解決問題を洗い出す**。拾う元は次の通り。
   - `tasks.md` の `## Implementation Notes`・`_Blocked:_` の付いたタスク
   - `design.md` の Open Questions / Risks / Revalidation Triggers
   - 実装・レビュー・最終検証（`/kiro-validate-impl`）の報告に残った未対応の指摘・先送り
   - 会話の中で「別 spec で」「後で」と決めたもの
2. **起票済みかを確かめる**。`.kiro/specs/`（`completed/` を含む）の brief.md と `.kiro/steering/roadmap.md` を検索する。本 spec の中で解決済みのものは除く。**「直さない」と裁定済みのものも除く**（触るコードのコメント・roadmap・完了 spec の台帳に取り下げの記録が無いかを確かめる）。
3. **原則としてその場で解決する**。次の**どれかに当たるものだけ**を手順 4・5 へ回す（当たらなければ直す。迷ったら直す）。小さな問題を起票に回す率が高すぎた反省から（2026-10-17 開発者「なるべくその場で解決しクローズ」「多少契約スコープが広がるのは許容」）、**本 spec の境界・要件の外のファイルや別クレートに手が届くことは理由にならない**。
   - 直し方が複数あり、開発者の裁定・要件の追加や改訂が要る（直し方が 1 通りに決まるなら、設計の小さな判断は自分で下して直す）→ 手順 5
   - 進行中の他 spec の担当範囲（brief・roadmap の行）と重なる・その spec のブランチと衝突する → 手順 4
   - 規模が spec 1 本に相当する（目安: このブランチで数時間では終わらない・新しい仕組みや新しい依存の追加が要る）→ 手順 5
   - 直したことを確かめるのに実機・GPU・高負荷のテストを新たに何度も回す必要がある（排他テストの机やひとり占めを何度も取らないと確かめられない）→ 手順 5

   公開 API・データ形式の小さな変更、触るファイルが十数個・数百行になること、本 spec の要件に無い直しになることは、上に当たらない限り直してよい。

   解決の作法:
   - バグ修正には、直す前に赤になる決定論テストを 1 本添える（doc・文言だけの修正は不要）。
   - 修正は 1 件 1 コミット（`fix(<feature>): …` 等）で、ステップ2 の前に積む。触るのが本 spec の外なら、コミットの本文にその旨を 1 行書く。
   - 直しに伴って他のテストが赤になったら、それも直す。着手して上の例外に当たると分かったときだけ、その修正を戻して手順 4・5 へ回す。
   - 解決したものは `tasks.md` の `## Implementation Notes` に「完了時にその場で解決」として 1 行ずつ記録し、PR の body（ステップ8）にも載せる。
4. **担当 spec が既にあるものは、その brief.md へ申し送る**（新しく起票しない）。本 spec で変えた契約・挙動（`design.md` の Revalidation Triggers に当たるもの、後続 spec が前提にしている実行経路・出力・警告の文言など）が、担当 spec の brief.md に反映されていなければ、その brief.md に「申し送り（{feature-name} より）」として追記する。書くのは、変わった事実・見直しが要る論点・参照先（本 spec の design.md の節など）。担当 spec の要件・設計を先回りで決めない（論点として渡すだけ）。担当 spec が要件フェーズ以降に進んでいる（requirements.md がある）場合は、brief.md への追記に加えて開発者に報告する。
   - 手順 3 で他 spec と重なると分かった問題も、新しい spec を立てずにその brief.md へ「件 N」として足す。
   - 申し送り先の spec が要件の段より先に進んでいれば、brief.md に加えて roadmap のその spec の行にも 1 行足す（着地の前に拾われるように）。
5. **担当の無いものを `/kiro-discovery` で起票する**。Skill ツールで `kiro-discovery` を起動する。1 件ずつでも、まとめて 1 回でもよい。
   - 起票する件ごとに、手順 3 のどの例外に当たったかを 1 行で添える（PR の body にも載せる）。言えないものは起票せず手順 3 へ戻して直す。
   - **ハーネスの「別の作業として切り出す」チップ（`spawn_task`）は使わない。** チップは開発者が 1 件ずつ押して指示する手間を生み、roadmap の台帳にも載らない（2026-10-04 開発者「スキルの指示とチップスがぶつかってる」）。出してしまっていたら `dismiss_task` で取り下げて起票し直す。
6. 申し送り・起票した brief.md・roadmap.md の変更はステップ2でまとめてコミットする。**その場で解決した件数・申し送った件数・起票した件数をそれぞれ明示して記録する。0 件なら「0 件」と書く**（黙って飛ばさない）。

### ステップ0: 決定的解決（portable context）

リモート操作で用いる `{remote}` と `{default-branch}` を、**固定優先順序で1回だけ決定的に解決**する。各値はちょうど1つの結果（または明示的なスキップ）に収束させ、推測しない。解決した値は以降のステップ（特にステップ8）で `origin`/`main` のハードコードの代わりに再利用する。この優先順序は `kiro-start` の「Step 0: Resolve portable context」と整合している。

1. **デフォルトリモート（`{remote}`）**: `git remote` を実行し、以下の固定ルールを適用する。
   - `origin` が存在する → `{remote}` = `origin`。
   - そうでなく、リモートがちょうど1つだけ存在する → `{remote}` = そのリモート。
   - それ以外（リモートなし、または `origin` を含まない複数リモート）→ `{remote}` = none。リモート操作はすべてスキップ扱いとする（一度だけ警告する）。

   ```powershell
   $remotes = git remote
   if ($remotes -contains "origin") { $remote = "origin" }
   elseif (@($remotes).Count -eq 1) { $remote = $remotes }
   else { $remote = $null }  # none: リモート操作はスキップ
   ```

2. **デフォルトブランチ（`{default-branch}`）**: 以下の固定優先順序で決定的に解決する。
   - `{remote}` が解決済みなら、`git symbolic-ref --quiet --short refs/remotes/{remote}/HEAD` を読み、先頭の `"{remote}/"` プレフィックスを除去した名前。
   - それが空で、ローカルに `main` ブランチが存在する → `{default-branch}` = `main`。
   - そうでなく、ローカルに `master` ブランチが存在する → `{default-branch}` = `master`。
   - それ以外 → `{default-branch}` = 現在のブランチ。

   ```powershell
   $defaultBranch = $null
   if ($remote) {
     $defaultBranch = git symbolic-ref --quiet --short "refs/remotes/$remote/HEAD"
     if ($defaultBranch) { $defaultBranch = $defaultBranch -replace "^$remote/", "" }
   }
   if (-not $defaultBranch) {
     if (git show-ref --verify --quiet "refs/heads/main") { $defaultBranch = "main" }
     elseif (git show-ref --verify --quiet "refs/heads/master") { $defaultBranch = "master" }
     else { $defaultBranch = git branch --show-current }
   }
   ```

   `{default-branch}` は1つの具体的なブランチ名として確定し、以降で再評価しない。

3. **既定ブランチとの差を確かめる**: `git fetch {remote}` のあと `git log --oneline HEAD..{remote}/{default-branch}` が空でなければ、既定ブランチが先へ進んでいる。PR が衝突しないか（`git merge-tree --write-tree HEAD {remote}/{default-branch}` が衝突を報告しないか）を確かめ、衝突するならテストより前に取り込む（`git fetch -q {remote} {default-branch}` と `git merge --no-edit {remote}/{default-branch}` で。前置きステップ 6 と同じく、ハーネスの同期の道具は使わない）。取り込みはコードを変えるので、**全体テストの起動（ステップ5）より前**に済ませる。

> **以降のステップは、`origin`/`main` のハードコードではなく、ここで解決した `{remote}` / `{default-branch}` を用いる前提とする。** `{remote}` が none の場合、リモート同期（ステップ8）は安全にスキップし警告する。

### ステップ1: DoD 静的ゲート

テストを回さずに判定できるゲートをここで見る。**Format / Test / License のゲートはステップ5 の全体テスト 1 回が担う**（移動の後で回すため）。

1. **任意**: `.kiro/steering/workflow.md` が存在すれば読み込み、追加の DoD ゲートを取り込む。存在しなければスキップ。テストを伴う追加ゲートはステップ5 の判定に合わせて見る。
2. **Spec Gate**: 当該 spec の `tasks.md` が全タスク `[x]` 完了であること（親の項目のチェックボックスも含む）。
3. workflow.md がある場合は、そこで定義された追加ゲート（例: Doc / Steering 等）のうちテストを伴わないものを順に検証する。
4. **いずれかのゲートが失敗した場合**: ワークフローを中断し、開発者に報告。

### ステップ2: 未コミットファイルのコミット

実装中の変更をすべてコミットする。コミットメッセージ形式は下記のベースライン規約（`<type>({feature-name}): <要約>`）に従う。`.kiro/steering/workflow.md` が存在すればその規約を優先する。

```powershell
git add -A
git commit -m "<type>({feature-name}): 実装完了

- 変更の要約（箇条書き）"
```

未コミットの変更が無ければ何もしない。

### ステップ3: completedフォルダへの移動と spec.json の更新

#### 3-1. 移動

```powershell
New-Item -ItemType Directory -Path ".kiro/specs/completed" -Force | Out-Null
Move-Item ".kiro/specs/{feature-name}" ".kiro/specs/completed/"
```

**重要**: 移動の前に spec.json を**編集しない**。VSCodeが編集中のファイルを追跡しており、移動前に編集すると移動操作と競合してファイルが元の場所に復活する。

#### 3-2. spec.jsonのステータス更新

**移動完了後に** spec.json を更新する。areka の `spec.json` スキーマ（`.kiro/steering/kiro-spec-schema.md`）に従い、以下を変更:

```json
{
  "phase": "completed",
  "updated_at": "YYYY-MM-DDTHH:MM:SSZ"
}
```

- スキーマ規約: **`phase` 変更時は必ず `updated_at` も更新する**。
- 任意で `approvals.implementation` を更新してよい（`completed: true`, `completed_at: "YYYY-MM-DDTHH:MM:SSZ"`）。
- `"status"` フィールドは使用しない。`"phase": "completed"` で完了を表す。

### ステップ4: 参照パスの更新

このspecを参照している箇所のパスを更新する。**参照元は spec 文書だけではない。** ソースコードが spec 文書を実ファイルとして読んでいる場合、アーカイブ移動でその読み込みが壊れ、テストが赤くなる。**ソースの書き換えはテストが読むものなので、全体テストの起動（ステップ5）より前に済ませる。**

#### 4-1. spec 文書からの参照を検索

```powershell
Get-ChildItem ".kiro/specs" -Filter "*.md" -Recurse |
  Where-Object { $_.FullName -notlike "*completed*" } |
  Select-String -Pattern "{feature-name}" |
  Select-Object -ExpandProperty Path | Sort-Object -Unique
```

#### 4-2. ソースコードからの参照を検索（必須）

**4-1 だけではビルドを壊す参照を取りこぼす。** ソース全域（areka では `crates/**/*.rs`）を走査する。

```powershell
# (a) 本命: 移動する feature-name をソース全域から検索する
git grep -n "{feature-name}" -- crates

# (b) 衛生チェック: spec パス全般の参照も一度見ておく（他 spec の移動漏れが混ざっていることがある）
git grep -n "\.kiro/specs" -- crates
```

- **(a) を必ず実行する。** これが今回の移動で壊れ得る参照そのもの。
- (b) は補助。`.kiro/specs` という汎用語はスキル文書などが大量にヒットするため、**`crates`（ソース配下）に絞って**実行する。リポジトリ全域へ広げると kiro スキル自身のヒットに埋もれて使い物にならない。
- `git grep` はサブモジュールへ降りない。`vendors/` 配下は別リポジトリの spec を指しているので対象外。
- **ソースが `crates/` 以外にあるリポジトリ**では、そのソースルート（`src`・`lib`・`app` 等）へ読み替える。`.kiro/` と `doc/` を除いた追跡ファイル全域を走査してもよい。
- 検出がゼロでも「検索を実行した」ことをチェックリストに記録する。

#### 4-3. 検出した参照の仕分け（必須）

検出行を **2 種類に仕分ける**。この判定を省略しない。

| 種別 | 見分け方 | 対応 |
|---|---|---|
| **コメント内の参照**（無害） | `//!` `///` `//` `#` などのコメント行・docコメント・文章中の出典表記 | **放置可**。正確さのために更新してもよいが、しなくてもビルドは壊れない |
| **実ファイル読み**（ビルドを壊す） | パス文字列が `std::fs::read_to_string` / `include_str!` / `File::open` / `fs::read` などへ渡る | **必ず更新**する |

- **(a) は数十行ヒットするのが普通**（実装コードは spec を出典としてコメントで名指しするため）。ヒット数の多さに怯まず、下の絞り込みで実ファイル読みだけを取り出す。

**絞り込みは「コメント行を落とす」で行う。** 実ファイル読みのパスは必ずコード行（文字列リテラル）に現れるので、コメント行を除けば候補だけが残る。

```powershell
# ヒット行からコメント行を落とす。残った行が実ファイル読みの候補
git grep -n "{feature-name}" -- crates |
  Select-String -NotMatch -Pattern ':\d+: *(//|#|\*)'
```

- この絞り込みは areka の実例で検証済み: PR #114 の spec は (a) が 32 行ヒットするが、コメント行を落とすと**実ファイル読みの 1 行だけ**が残る。別の完了 spec では残りゼロ（＝全てコメント参照）になる。
- **読み込み API 名（`read_to_string` 等）での絞り込みは当てにならない。** パスが定数へ切り出されていると API 呼び出しと別行になり、空振りする（PR #114 がまさにこの形）。**空振りは「無い」の証明にならない。**
- 残った行が定数定義（例: `const PROCEDURE_RELATIVE_PATH: &str = "…";`）だった場合は、**定数名で再 grep して使用箇所まで追う**。

```powershell
git grep -n "PROCEDURE_RELATIVE_PATH" -- crates
```

- **コメント参照は放置してもテストは緑のまま。実ファイル読みだけがビルド／テストを赤にする。**
- 相対パス（`env!("CARGO_MANIFEST_DIR")` 起点の `../../.kiro/specs/…` など）も同様に対象。

#### 4-4. パスの一括置換

`.kiro/specs/{feature-name}/` → `.kiro/specs/completed/{feature-name}/`

対象は 4-1 の spec 文書と、4-3 で「実ファイル読み」に仕分けたソース行。

#### 4-5. 親仕様への完了マーク

親仕様のdesign.mdに完了ステータス（✅）を反映する（該当する場合）。

### ステップ5: アーカイブのコミットと全体テストの起動

#### 5-1. アーカイブのコミット

移動・spec.json・参照パスの更新をコミットする。**このコミットが全体テストの検査対象になる**（テストが読むものはここで確定する）。

```powershell
git add -A
git commit -m "chore({feature-name}): spec完了・アーカイブ"
git rev-parse --short HEAD   # 起動時のコミット。ステップ7-3 の差分確認の起点として控える
```

#### 5-2. 全体テストを裏で起動（Format / Test / License / 移動後の各ゲートを 1 回で）

全テストは**必ず全体テストのスクリプト `tools/test-all.ps1` で実行する**。`cargo test --workspace` を直に叩かない——i686 の成果物が無いと host-32 の e2e が panic し、i686 でしか走らないテストは回らず、`| Select-String` で絞れば終了コードが失われて赤でも通って見える。スクリプトは段が赤でも最後まで回して末尾に段ごとの合否を一覧し、1 つでも赤なら終了コード 1 で終わる。

**全体テストの前後の机**（前置きステップで机の段が `on` のときだけ。`off` なら申し込まずに直ちに起動する）: 全体テストはほかのセッションの全体テスト・UI テストとメモリ・ビルド・窓を取り合うので、走行の間だけ排他テストの机を持つ。マージの机は持ったまま（返さない）。この 1〜4 は、この 5-2 の起動にも、7-4 の回し直しのうち机の要るもの（判定の基準は下と同じ）にも、走行ごとに 1 組ずつ行う。完了の手順の中でほかに全体テストや UI テスト（`doc/impl-watch.md` 1 節の判定の基準で排他テストの机を取る段）を回すことになったときも、同じ 1〜4 を走行ごとに 1 組行う。申し込みと返しは走行ごとに 1 回ずつで、4 で記録が消えた走行だけは返さない（申し込みは 4 の 3 で次の走行のために行う）。呼ぶ形は前置きステップの「呼ぶ形」、終わり方は前置きステップの終わり方の表。

1. **申し込む**: `request --id <ID> --repo <R> --desk test --purpose "kiro-complete full test" --wait` をバックグラウンドで申し込む。番待ちは開発者へ 1 行 `排他テストの机の番待ち` と伝えるだけで、承認の止まりにしない（開発者の答えを待たない）。番を待つ間もステップ6 の並行レーンの文書の作業は進めてよい（5-1 のコミットでテストが読むものは確定している）が、ビルドとテストはしない（排他テストの机を待つセッションは止まっていると数えられ、ほかのセッションが計測していることがある）。番が来るまで全体テストを起動しない。
2. **番が来たら**（`granted test`）: 下の 2 つの形のどちらかで全体テストを裏で起動する。
3. **走行が終わったら**（完了の通知を受けたら・成否によらず）: 判定（7-1）より先に、直ちに `return --id <ID> --desk test` を前景で呼び、排他テストの机だけを返す。マージの机は持ち続ける。赤を直す間も机を持たない（回し直すときに 1 からまた申し込む）。
4. **番の待ち・走行の間に見張りか `request --wait` が 3 で終わった**（記録が消えた・申し込みが外された）: 排他テストの机は記録と一緒に消えている。次の順を崩さない。
   1. 見張りを立て直す（マージの机も失っていれば前置きステップの 7 でマージの番を取り直してから）。
   2. 全体テストが走っていれば止めずに、その完了の通知を待つ。その走行には 3 の `return` を呼ばない（返す机はもう無い。申し込み直して来た新しい番を、古い走行の返しで返してしまう）。呼んでしまって 3（断り）で終わったら、終わり方の表のとおり 1 行伝えて続ける。判定（7-1）はその走行の結果で行う。
   3. 走っている全体テストが無くなってから初めて、1 から申し込み直し、番が来てから次の走行を起動する。それより前には申し込まない（番がすぐ来て全体テストが 2 本重なる・来た番を古い走行の返しで失う）。番の待ちの間に終わったのなら、走っている全体テストは無いので直ちに 1 から申し込み直す。

全体テストは、標準出力と標準エラーを `target\` の下の 1 つのファイルに保存して起動する。使うツールの形を、そのまま `run_in_background` で起動する。どちらも全体テストの終了コードをそのまま返す。

Bash ツール:

```bash
mkdir -p target && pwsh -NoProfile -File tools/test-all.ps1 -Format -License > target/full-test.log 2>&1
```

PowerShell ツール:

```powershell
cmd /d /c 'pwsh -NoProfile -File tools/test-all.ps1 -Format -License > target\full-test.log 2>&1'; exit $LASTEXITCODE
```

- **必ず `run_in_background` で起動し、完了通知を待つ**（約 32 分・2026-12-12 の実測。うち x64 のビルドが約 5 分・テストの実行が約 26 分）。前面で回すとツールの時間切れで途中の結果しか残らないうえ、待ち時間に何もできない。起動したらすぐステップ6 へ進む（机の番を待つ間に進めていたら、その続き）。
- **段**（末尾の一覧に出る名前は英語）: 2 つの組が、ビルドの後に並んで走る。合否は末尾の 1 つの一覧にまとまる。
  - **テストの組**: `sample fetch`（検体の URL の行の取り寄せ・`tools/sample-fetch.ps1`・最初の段） → `puppet model fetch`（パペットのモデルの取り寄せ・`tools/puppet-model-fetch.ps1`。この 2 段のどちらかが赤なら、x64 と i686 のテストの段は `skipped` になり回らない） → `add i686 target`（i686 ターゲット導入） → `build i686 artifacts`（helper・偽 DLL 2 つ） → `build host-arch helper`（今の機械の arch の helper を明示のターゲットで建てる・x64 の試験の実際の helper はこの出力を直に指す） → `build x64 test dll`（今の機械の arch の偽 DLL `areka-shiori-testdll`・x64 の試験が読む） → `cargo fmt (format)`（`cargo fmt --all`・`-Format`） → `build x64 tests`（x64 の全テストを建てるだけ・`cargo test --no-run -j 4`） → `x64 workspace tests`（`--no-fail-fast -j 4`） → `alloc_talk_tests`・`alloc_talk_shiori_tests`・`alloc_talk_ways_tests`（トークの確保のテスト・`x64 workspace tests` と並べて別のプロセスで走り、ここで終わりを待つ） → `gui tests`（窓を出すテスト `gui_…` を 1 本ずつ） → `dola toml feature tests`（機能 `toml` を有効にした `dola` のテスト・取り寄せが赤でも回る） → `dola non-windows check`（Windows でない target `x86_64-unknown-linux-gnu` の導入と、機能 `toml` の `dola` の `cargo check`） → `i686 tests (host-32)` → `wait for checks`（検査の組の終わりを待ち、その記録と合否を全体の記録と一覧へ混ぜる） → `helpers beside areka.exe`（最後の段・`tools/sync-helpers.ps1`・明示のターゲットで建てた helper を `target\debug\areka-shiori-host.<arch>.exe` へ写し、機械の種類が名前の arch と合うかを見る）。
  - **検査の組**（`build x64 tests` の後に裏で起こす・低い優先度・記録は `target/test-all/checks.log`・単独で回すなら `-ChecksOnly`）: `fmt --check` → `bindings drift check`（束縛の生成物の食い違い） → `bindings api guard`（束縛の公開の宣言の見張り） → `crates.io pre-publish check (package only)`（`wintf`・`dola`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` の公開前の確認） → `encoding check`（道具の文字コードの判定・`tools/encoding-check.ps1`・約 40 秒） → `release notes check`（リリースノートの道具の自分の検査・`tools/release-notes.ps1 -SelfTest`） → `roadmap overview check`（俯瞰の HTML の道具の自分の検査・`.claude/skills/kiro-next/overview/roadmap-overview.ps1 -SelfTest`） → `helper sync check`（helper を写す道具の自分の検査・`tools/sync-helpers.ps1 -SelfTest`） → `sample fetch check`（取り寄せの道具の自分の検査・`tools/sample-fetch.ps1 -SelfTest`） → `nicxlive vendor check`（同梱した nicxlive と Boost の照合・`tools/nicxlive-vendor.ps1 -Check`） → `nicxlive vendor selftest`（その照合の道具の自分の検査・`tools/nicxlive-vendor.ps1 -SelfTest`） → `puppet model fetch check`（モデルの取り寄せの道具の自分の検査・`tools/puppet-model-fetch.ps1 -SelfTest`） → `package check`（梱包の道具の自分の検査・`tools/package.ps1 -SelfTest`） → `store submit check`（ストアへ提出する道具の自分の検査・`tools/store-submit.ps1 -SelfTest`） → `winget pr check`（winget へ PR を出す道具の自分の検査・`tools/winget-pr.ps1 -SelfTest`） → `exe install check`（exe を机へ置く道具の自分の検査・`tools/exe-install.selftest.ps1`） → `load flake check`（揺れるテストの道具の自分の検査・`tools/load-flake.ps1 -SelfTest`） → `mouse input check`（マウス入力の道具の自分の検査・`tools/mouse-input.ps1 -SelfTest`） → `real run parts check`（帯と走りを包む道具の自分の検査・`tools/real-run.selftest.ps1`） → `app icon check`（アプリアイコンの道具の自分の検査・`tools/app-icon.ps1 -SelfTest`） → `cursor art check`（カーソルの絵の道具の自分の検査・`tools/cursor-art.ps1 -SelfTest`） → `impl check break`（壊して戻す道具の自分の検査・`tools/impl-check.selftest.ps1 break`） → `impl check warnings`（新しい警告だけを数える道具の自分の検査・`tools/impl-check.selftest.ps1 warnings`） → `impl check rerun`（赤のテストを回し直す道具の自分の検査・`tools/impl-check.selftest.ps1 rerun`） → `perf loop selftest`（性能改善ループの道具の自分の検査・`tools/perf/perf-loop.ps1 selftest`） → `cargo deny check` → `cargo about generate`（この 2 段は `-License`）。
- **Format Gate**: `-Format` が x64 のビルドの前に `cargo fmt --all` で整形し、検査の組の `fmt --check` が確認する。整形差分はステップ7 のコミットに取り込む。`cargo fmt` が構文エラーで失敗したら中断して報告する（コンパイルできないコードが残っている）。Rust ワークスペースでないリポジトリはチェックリストに「(整形対象不在により省略)」と注記する。
- **License Gate**: MIT 配布を守るライセンス健全性ゲート。`-License` が検査の組の最後に回す（x64 のビルドと重ねると rustc がメモリ不足で落ちるので、ビルドの後に起こしてテストの実行と並べる）。
  - (a) 汚染ゲート `cargo deny check`: 強コピーレフト（GPL/LGPL/AGPL/MPL 等）や許可外ライセンスの混入を検出する（`deny.toml` があるときだけ意味を持つ）。
  - (b) 第三者謝辞の再生成 `cargo about generate --workspace about.hbs -o THIRD-PARTY-NOTICES.md`（`about.toml` があるときだけ）。差分は依存が変わった証跡で、ステップ7 のコミットに含める。**`Cargo.lock` は追跡しているので、`THIRD-PARTY-NOTICES.md` の差分は同じコミットの `Cargo.lock` の差分と対応する。戻さずに**、`Cargo.lock` に差分が無いのに謝辞だけが変わったら原因（`cargo about` の版・`about.toml`・`about.hbs`）を確かめる。（履歴: `Cargo.lock` を追跡していなかったころは、依存を変えていない枝でも手元の lock の解決の違いで版の上下だけが出ることがあり、環境差として戻していた。2026-09-26 の実走で `thiserror` 2.0.21 → 2.0.20 として出た例がそれ。）
  - ツール未導入時は `cargo install cargo-deny --locked` / `cargo install cargo-about --features cli --locked` で導入してから回す。`deny.toml`・`about.toml` が無いリポジトリでは「(設定不在により省略)」と注記する。
- **移動後のゲートを兼ねる**: このテストは移動をコミットした後に走るので、ソースからの spec 文書の実ファイル読みがパスの追随漏れで壊れていれば、ここで赤になる。**スキップしない**（以前の「直近の実行結果により省略」は廃止。移動というテスト対象への変更が必ず間に挟まるため）。
- **スクリプトが無いリポジトリ**（このスキルを別のリポジトリへ移したとき）: `cargo fmt --all`・`cargo fmt --all -- --check`・`cargo test --workspace --no-fail-fast` を 1 本のコマンドにつないで裏で起動し、License Gate は同じコマンドの末尾に直列でつなぐ。出力は上の形と同じく `target\` の下の 1 つのファイルに保存し、終了コードを失わないようにする。

### ステップ6: 並行レーン（全体テストの待ち時間に行う作業）

全体テストが裏で走っている間に、**テストの結果に左右されず、テストが読むものを変えない作業**を進める。

#### 並行レーンの規則（必須）

- **触ってよいもの（書き込み可）**: `.kiro/steering/*.md`（roadmap・focus・workflow など）・`.claude/skills/**`・完了 spec の文書（`.kiro/specs/completed/{feature-name}/` の中の既存ファイル）・スクラッチパッド（PR 文面の下書き）。
- **触ってはいけないもの**:
  - ソース・テスト・ビルド設定（`crates/**`・`tools/**`・`Cargo.toml`・`Cargo.lock`・`deny.toml`・`about.toml`）——テストの検査対象そのもの。
  - `THIRD-PARTY-NOTICES.md`——スクリプトが最後に書く。
  - **テストが実ファイルとして読む文書**（`doc/ukadoc-coverage/**` など）。触る前に `git grep -n "<そのファイルのパス>" -- crates tools` でソースから読まれていないことを確かめる（ヒットがコメント行だけなら可）。
- **`cargo` を回さない**（ビルドの取り合いでメモリ不足になり、全体テストが偽の赤になる）。確認は `git grep`・読み取りだけで行う。
- 作業の途中でソースの変更が要ると分かったら、並行レーンでは直さず**控えておく**。全体テストの完了後に直し、ステップ7-4 の形で確かめる。

#### 6-1. ROADMAP更新

ロードマップの正本を確認し、完了したSpecが記載されているか判定する（参照タイミングは `.kiro/steering/focus.md`）。`.kiro/steering/workflow.md` がロードマップの正本（areka では `.kiro/steering/roadmap.md`）を定めていればそれに従う。定めが無ければ `.kiro/steering/roadmap.md` を見る。

**スコープ判定（優先順位）**:
1. `requirements.md` に明示的なROADMAP項目との紐付け記述がある場合
2. 開発者が直接指示した場合
3. ロードマップの仕様テーブルにこの feature-name が含まれる場合
4. 判断に迷う場合は開発者に確認

**スコープ内の場合**:
- **6-1-1. 仕様テーブルの状態列を更新**: 該当行のパスを `completed/{feature-name}` に、状態列を ⚪ 未着手 / 🔵 進行中 → ✅ 完了 に更新。
- **6-1-2. プログレスサマリーを更新**: 「完了済み仕様」を +1、該当すれば「アクティブ仕様(P0)」を −1。
- **6-1-3. フェーズ進捗率を更新**: Phase内の完了状況に応じて進捗バーとパーセンテージを更新（必要な場合）。

- **書き方**: ロードマップの見出し・数の行・版の段の行には今の数と中身だけを書く。数の移り変わり（「その前の…」「N → M」）・日付つきの経緯・開発者の言葉の引用は書かない（経緯はコミットの文と `roadmap-history.md` へ）。

**スコープ外の場合**: スキップ。

#### 6-2. スキルドキュメント更新

変更領域に関連するスキルドキュメント（`.claude/skills/` 配下で当該機能を解説するもの）が存在すれば、整合性を確認・更新する。該当がなければスキップ。`.kiro/steering/workflow.md` に「スキルドキュメント更新検討」の指示があればそれに従う。

#### 6-3. ステアリング・ドキュメント更新

当該変更で陳腐化する steering（`.kiro/steering/*.md`）やドキュメントがあれば更新する。`.kiro/steering/workflow.md` に「ドキュメント保守 > 更新チェックリスト」があればそれに従う。並行レーンの規則の「触ってはいけないもの」に当たる文書は、全体テストの完了後（ステップ7）に回す。

#### 6-4. PR 文面の下書き

ステップ8 で使う squash の subject／body と PR の body を、スクラッチパッドのファイルへ下書きする（作り方はステップ8 の「squash メッセージ生成」）。冒頭ステップでその場で解決した件・起票した件もここに載せる。`gh auth status` もここで確かめておく（ステップ8 の PR 可否判定の 3 番目）。

#### 6-5. 待ち方

並行レーンの作業が済んだら、全体テストの完了通知を待つ。**経過をポーリングしない**（完了すると通知が来る）。並行レーンで書いた変更はまだコミットしない（ステップ7-2 でまとめてコミットする）。

### ステップ7: 判定と最終コミット

#### 7-1. 全体テストの判定

- **判定より先に排他テストの机を返す**（机の段が `on` のとき）: 完了の通知を受けたら、成否を読む前に 5-2 の「全体テストの前後の机」の 3（`return --id <ID> --desk test`）を呼ぶ（その走行の返しは 1 回だけ。呼んだ後なら重ねない）。走行の間に記録が消えた（5-2 の「全体テストの前後の机」の 4）走行は返さずに判定へ進み、次の走行の申し込みはこの完了の後に行う。
- **判定は、完了の通知の終了コードと、`target\full-test.log`（スクリプトごと回し直したら、その走行で保存したファイル）の末尾の一覧だけで行う**。ログの途中の `test result:` を拾って合否を決めない。一覧の見出しの「検査したコミット」がステップ5-1 で控えたコミットと一致することを確かめる。
- **緑**: 7-2 へ進む。
- **赤**: 保存したファイルで赤の段の出力を読み、原因を仕分ける。
  - **ファイルが見つからない系（spec 文書の実ファイル読み）**: ステップ4 の参照パスの追随漏れ。ステップ4-2／4-3 に戻って仕分けをやり直し、修正を追加コミットしてから、落ちたテストを回し直す（7-4）。
  - **`build i686 artifacts`（i686 成果物ビルド）が赤**: areka-shiori-client の e2e も連鎖して赤になる（成果物が無いと panic する設計）。まず i686 のビルドを直す。
  - **rustc の `memory allocation ... failed`・壊れた rmeta の `E0463`／`E0786`**: テストの失敗ではなくメモリ不足。並行レーンで `cargo` を回していないか確かめ、走らなかった分を 7-4 の形で回し直す。
  - **`cargo deny check` が赤**: 下の「License Gate 失敗時」。
  - **それ以外（コードの赤）**: ワークフローを中断し開発者に報告する。コミットはすべてローカルなので、そのまま直して、落ちたテストだけを回し直せる（7-4）。**赤のままステップ8（PR 作成・マージ）へ進まない。**

#### 7-2. 最終コミット

全体テストが書いた差分（`-Format` の整形・`THIRD-PARTY-NOTICES.md`）と、並行レーンで書いた変更（ROADMAP・steering・スキル文書）をコミットする。

```powershell
git status --short   # 何が変わったかを先に見る
git add -A
git commit -m "chore({feature-name}): 完了の文書更新（ROADMAP・steering・整形）"
```

#### 7-3. 検査後の変更がテストの外にあることの確認（必須）

ステップ5-1 で控えたコミットから今までの変更が、**全体テストの結果を変えないもの**だけであることを機械で確かめる。

```powershell
git diff --name-only <5-1 で控えたコミット> HEAD
```

- 許される変更: 並行レーンで触ってよいもの（`.kiro/steering/**`・`.claude/skills/**`・`.kiro/specs/completed/{feature-name}/**`）・`THIRD-PARTY-NOTICES.md`・`-Format` の整形による `*.rs` の変更（整形はテストの前の段で行われ、その後のテストが整形後のコードを検査している）。
- **それ以外が 1 つでもあれば** 7-4 へ（変更に関わるテストだけを回す）。
- 許される変更だけなら、続けて「全体テスト済みの印」を書く。

**全体テスト済みの印**（必須・繰り返し仕様でも書く）: 後のリリースなどが、全体テストを省けるかをこの印で判断する。spec.json の `approvals.implementation` に、次の 1 行を足す（`implementation` が無ければ作る。前の回の印があれば書き換える）。

```json
"full_test": { "passed_at": "YYYY-MM-DDTHH:MM:SSZ", "commit": "<40 桁の SHA>" }
```

- `commit` は、上の確認を通った時点の `git rev-parse HEAD`。`passed_at` は書く時点の UTC（`date -u +%Y-%m-%dT%H:%M:%SZ` の形に固定）。
- 必ず 1 行で、`passed_at` を先に書く（読む側が `git grep` と `sort` で最新の 1 行を引く）。
- `updated_at` も更新し、別のコミットにする: `git commit -am "chore({feature-name}): 全体テスト済みの印"`。
- **書くのは、`commit` の中身の全体が緑と言えるときだけ**:
  - 全体テストが終了コード 0 で終わった。または、赤だった試験だけを回し直して全部緑になり、全体テストを回したコミットからの差が、上の「許される変更」だけである。
  - コードを直した後に一部の試験しか回していないとき、赤を残したまま開発者の裁定で先へ進むときは、書かない（前の回の印があれば消す）。書かなかった訳を最後の報告に 1 行で残す。読む側は全体テストを回す側に倒れる。
- 書いた後に 7-4 でコードかテストを直したら、印を消す。書いた後に既定ブランチを取り込んでも書き直さない（取り込んだ分は、読む側の差に出る）。
- 読み方は `.kiro/steering/kiro-spec-schema.md` の「full_test」。

#### 7-4. 回し直し（必要なときだけ）

**全体テストは回し直さない。** 7-1 で赤だったとき、または 7-3 でテストに関わる変更が見つかったときは、修正をコミットしてから、次のテストだけを回す。

- **落ちたテスト**: 名前で絞る（`cargo test -p <クレート> <テストの名前>`。i686 の段なら `--target i686-pc-windows-msvc` を付ける）。何も直さずに、毎回赤になるか、ときどき赤になるかを見るときは、建て直す前に `tools/impl-check-rerun.ps1` へ `target\full-test.log` を渡す（`doc/testing.md` の「実装とレビューの確かめの道具」）。テストでない段が赤なら、その段のコマンドだけを回す。
- **直しで製品のコードを変えたとき**: 変えたモジュールのテストと、それを使う側のテストも、名前で絞って足す。ほかのクレートが使う型や関数の形を変えたら、`cargo check --workspace --all-targets` も通す。
- **走らなかったテスト**: ビルドの失敗やメモリ不足で走らなかった段は、その段だけを回す。全体テストのスクリプトごと回し直すのは、ほとんどの段が走らなかったときと、開発者が頼んだときだけにする。
- **整形**: `*.rs` を直したら `cargo fmt --all -- --check` を通す。

机は、回すテストが `doc/impl-watch.md` 1 節の判定の基準で排他テストの机を要るときだけ取る。取るときは、5-2 の「全体テストの前後の机」の 1〜4 を 1 組行う。回し直しの間も並行レーンの規則を守る。落ちたテストが全部緑になるまでステップ8 へ進まない。コードかテストを直したときは「全体テスト済みの印」を書かず（7-3）、PR の body と最後の報告に、赤だったテストの名前と、全体テストを回し直していないことを書く。

全体テストのスクリプトごと回し直すときは、5-2 の 2 つの形の保存先を `target\full-test-2.log` に替えて、`run_in_background` で起動する（3 回目からは `full-test-3.log` のように番号を増やす）。前の記録に上書きせず、1 回目の赤の記録を残す。依存が変わっていなければ `-License` を外す。

### ステップ8: リモート同期（PR ベース）

> **手順実体**: リモート同期は **PR（Pull Request）ベース**であり、本セクションがその手順実体である。`.kiro/steering/workflow.md` に同等のブランチ戦略が定義されていればそれを優先する。

> **前提**: 本ステップは `origin`/`main` をハードコードせず、ステップ0で解決した `{remote}` / `{default-branch}` を用いる。フィーチャーブランチ／ワークツリーは Claude Code（ハーネス）が供給しており、このスキルは自前でブランチ／ワークツリーを作成・削除しない。1つの feature = 1つのブランチ = 1つの PR とし、完了時に1回だけ squash マージする。PR はそのときに作り、途中で作った PR が開いていれば使い回す。**`{default-branch}` への直接 push は一切行わない。**

確認不要。現在のブランチを判定し、以下を中断なく実行する。

```powershell
$branch = git rev-parse --abbrev-ref HEAD   # 現在の作業ブランチ（ハーネス供給）
```

#### PR 可否判定

以下を**すべて満たす**ときのみ PR を作成・マージする（PR 可）:

1. 現在ブランチが `{default-branch}` 以外（非デフォルトブランチ）。
2. ステップ0で解決した `{remote}` が none でない（リモートあり）。
3. `gh` が認証済み（`gh auth status` が成功。ステップ6-4 で確認済み）。

いずれかが欠ける場合は **PR 不可** とし、下記「フォールバック（PR 不可時）」へ進む。

#### PR 可: push → PR 作成（在れば使い回す）→ CI の緑待ち → squash マージ → リモートブランチ削除

push する前に: `{default-branch}` を取り込んだあと `cargo metadata --locked` を 1 回通す。非 0 なら `cargo update -w` で `Cargo.lock` を揃え、謝辞を作り直して最終コミットに含める（並走の枝が先に依存を足していても、`{default-branch}` の `Cargo.lock` を古いまま着地させない）。

```powershell
# 1. 現在ブランチを push し、開いている PR を探す（base = {default-branch}, head = 現在ブランチ）
git push -u {remote} $branch
gh pr list --head $branch --base {default-branch} --state open --json number,isDraft,url

# 1a. 出力が [] なら PR を作成
gh pr create --base {default-branch} --head $branch --title "<subject>" --body-file <6-4 の PR body の下書き>
# 1b. PR が出たら、作らずに使い回し、題と本文を完了の文面にする
gh pr edit <PR 番号> --title "<subject>" --body-file <6-4 の PR body の下書き>
```

##### 的のビルドの CI の緑待ち（マージの前）

的のビルドの CI（`.github/workflows/nicxlive-targets.yml`）は、その `paths` に当たるファイルを変える PR だけで走る。まず、この PR が当たるかを Bash の前景で確かめる（一覧は workflow から読む）。

```bash
W=.github/workflows/nicxlive-targets.yml
if ! T=$(git rev-parse --show-toplevel); then echo "targets: diff failed"
elif [ ! -f "$T/$W" ]; then echo "targets: none"
else
  mapfile -t P < <(sed -n "s/^ *- '\(.*\)'.*/\1/p" "$T/$W")
  if [ ${#P[@]} -eq 0 ]; then echo "targets: cannot read paths"
  elif ! F=$(git -C "$T" diff --name-only {remote}/{default-branch}...HEAD -- "${P[@]}"); then echo "targets: diff failed"
  elif [ -n "$F" ]; then echo "targets: wait"
  else echo "targets: none"; fi
fi
```

- `targets: none`: この CI は走らない。何も待たずに下の「squash マージ」へ進む。
- `targets: cannot read paths`・`targets: diff failed`: 当たるかを判定できていない。原因を直してもう一度確かめる。直せなければマージせずに止まり、開発者へ報告する。
- `targets: wait`: push したコミットの走りが緑で終わるまでマージしない。次をバックグラウンド（Bash の `run_in_background`）で 1 回走らせ、開発者へ「的のビルドの CI の緑待ち」と 1 行伝え、終わりの知らせを待つ。走りはふだん 5〜7 分で終わる。

  ```bash
  SHA=$(git rev-parse HEAD); RUN=
  for i in $(seq 30); do
    RUN=$(gh run list --workflow nicxlive-targets.yml --commit "$SHA" --event pull_request --limit 1 --json databaseId -q '.[].databaseId')
    [ -n "$RUN" ] && break; sleep 10
  done
  if [ -z "$RUN" ]; then echo "targets: no run for $SHA"
  else
    timeout 90m gh run watch "$RUN" --interval 60 >/dev/null 2>&1
    echo "targets: sha=$SHA"
    gh run view "$RUN" --json status,conclusion,createdAt,url,jobs -q '"\(.status) \(.conclusion) \(.createdAt) \(.url)", (.jobs[] | "\(.conclusion) \(.name) \(.url)")'
  fi
  ```

  走りは push の数秒後に現れるので、初めの繰り返しが最長 5 分待つ。`--commit` で絞るので、前のコミットの走りは数えない。`pr-check.yml` と `manual.yml` は待たない。

  知らせを受けたら、出力で分ける（`gh run watch` の終了コードでは判定しない）:

  | 出力 | すること |
  |---|---|
  | `completed success …` で、ジョブの行も全部 `success` | 緑。下の「squash マージ」へ進む。`gh pr merge` に `--match-head-commit <sha= の値>` を足し、緑を確かめたコミットだけをマージする |
  | `completed` で、上のほか（`cancelled` も含む） | 赤。**マージせずに止まる**。`success` でないジョブの名前と URL を開発者へ報告し、「中断条件」に従う |
  | `completed` でない・走りの行が無い（待ちや `gh` が途中で切れた） | 走りの `createdAt` から 90 分までは、同じコマンドをもう一度走らせる。90 分を過ぎたか、`gh` の失敗が続くなら、マージせずに止まって報告し、「中断条件」に従う |
  | `targets: no run for …` | 走るはずの CI が現れない。マージせずに止まって報告し、「中断条件」に従う |

- 待つ間も**マージの机を持ち続ける**（`cancel`・`leave`・`merged` を呼ばない）。
- 待ちを始めた後に HEAD が変わったら（既定の枝の取り込み直しなど）、前の緑を使わない。push し直し、この節の初めからやり直す。
- 赤を直したら、修正をコミットし、7-4 の形で確かめてから、ステップ8 の初めからやり直す（PR は使い回す）。CI の走りだけをやり直す（`gh run rerun`）かどうかは開発者が決める。

##### squash マージ

上の緑待ちが `targets: none` か緑で済み、下の「マージの机」の番を確かめてから行う。

```powershell
# 使い回した PR が下書き（isDraft が true）のときだけ、先に下書きを外す
gh pr ready <PR 番号>

# --squash 固定、--delete-branch でリモートブランチを API 削除
# --subject / --body は下記「squash メッセージ生成」に従って供給する（6-4 の下書き）
# 緑待ちをしたとき（targets: wait）は、待ちの出力の sha= の値で --match-head-commit <sha> を足す
gh pr merge --squash --delete-branch --subject "<subject>" --body-file <6-4 の squash body の下書き>
```

- **マージ成否はマージ API の結果のみで判定する。** `gh pr merge` の成否がマージ成否であり、それ以外の警告でマージ成功を覆さない。
- **リモートブランチ削除**: `gh pr merge --delete-branch` が **PR マージ成功後に** API でリモート feature ブランチを削除する。
- **ローカル後始末警告は非致命**: `--delete-branch` のローカル削除試行は、カレントワークツリーでブランチがチェックアウト中のため**ブロックされ警告を出す**ことがある。これは**非致命**でありマージ成功（API 結果）を覆さない。リモートブランチは API により削除済みである。
- **ローカルブランチ／ワークツリーの後始末はハーネスへ委譲**: このスキルは自分のワークツリー／カレントブランチを削除しない（構造的に不可）。ローカルブランチ・ワークツリーの teardown はハーネスがセッション/タスク境界で実施する。

**マージの机**（前置きステップで机の段が `on` のときだけ。呼ぶ形と終わり方の表は前置きステップのもの）:
- **`gh pr merge` の前**: マージの机の番を持っていることを確かめる。番を持つ間に見張りが `exit=3` で終わっていたら、ここで PR のマージへ進まず、前置きステップの 7 に従う（立て直し・申し込み直し・番の後に既定の枝を取り込み直す）。
- **squash マージが成功した後**: `gh pr view <PR 番号> --json mergeCommit -q .mergeCommit.oid` でマージ後のコミットを取り、`merged --id <ID> --pr <PR 番号> --sha <コミット>` を前景で呼ぶ。これで机を空けて参加を終える（排他テストの机を持っていればそれも空く）。繰り返しの spec でも同じ。その後に終わる見張りの 3 は何もしない。
- `merged` が `exit=3`（`not applied: not the merge holder`）: `status` を 1 回だけ呼び、`merge <R>:` の行の `last=` に自分の PR が載っているかを見る。載っていなければ開発者へ 1 行で伝える。

**squash メッセージ生成**（`gh pr merge --squash` の `--subject` / `--body`・ステップ6-4 で下書きする）:
- 固定文言にせず、**分岐点以降のコミット履歴を要約**して作成する。
- 手順:
  1. `git log --no-merges --pretty=format:"%h %s%n%b" {default-branch}..HEAD`（= `merge-base..HEAD`）で分岐点以降の全コミットを取得
  2. 対象 spec の `requirements.md` / `design.md` のタイトル・概要も参照し意図を補強
  3. 以下の形へ再構成:
     - **subject**（`--subject`）: `<type>({feature-name}): <機能全体を1文で表す要約>`
     - **body**（`--body`）: 主な開発仕様・変更内容を箇条書き（3〜7項目目安）。関連コミットは統合し、`fixup`/typo/WIP 等の些末な履歴は集約・省略。個々のコミット羅列ではなく「何を・なぜ作ったか」の開発単位で再構成する。
- 下書きの時点（ステップ6）ではステップ7 のコミットがまだ無い。ステップ7 で履歴が増えたら（整形・回し直しの修正）、PR を作る前に下書きへ 1 行足す。

#### フォールバック（PR 不可時）

現在ブランチが `{default-branch}` である / `{remote}` が none（リモートなし・オフライン）/ `gh` 未認証 のいずれかの場合:

- **警告を出力**し、PR 作成・push を**スキップ**する。
- ローカルコミットは**そのまま保持**して継続する。
- **`{default-branch}` への直接 push は一切行わない。**
- **マージの机**（机の段が `on` のときだけ）: マージが無いまま手順が終わり、`merged` を呼べる PR が無いので、`leave --id <ID>` を前景で呼んで机を空け、参加を終える（排他テストの机とその申し込みを持っていればそれも外れる）。その後に終わる見張り・待ちの 3 は何もしない。

#### 中断条件

PR の**作成またはマージ（API）が失敗**した場合（コンフリクト / mergeable でない / 権限不足等）と、**的のビルドの CI の緑を確かめられずに止まる**場合（赤・90 分で終わらない・走りが現れない・当たるかを判定できない）は、**ブランチも PR も削除せず**処理を中断し開発者へ報告する（復旧可能性を確保するため）。`--delete-branch` のローカル削除警告（非致命）では中断しない。

**マージの机**（机の段が `on` のときだけ）: この中断条件か開発者の取りやめで完了の手順を途中でやめると決めた時点で、`cancel --id <ID>` を前景で呼び、申し込みと机を外す（参加は続ける。排他テストの机とその申し込みを持っていればそれも外れる）。直してすぐ続けるだけなら外さない。外した後に終わる `merge --wait`・`request --wait` の 3 は何もしない（前置きステップの 7・終わり方の表の `gone: request gone` の行）。続けるときは前置きステップの 5 から申し込み直す。

---

## 完了チェックリスト

```
- [ ] 前置きステップ: マージの机を申し込み（merge --wait）→ 番（last: を報告に添えた）→ ステップ8 の後に merged（PR 番号とマージ後のコミット）。机が使えずに飛ばしたときは、その訳（環境変数が無い・実行ファイルが無い・値が断られた・失敗の 1 行）を記録
- [ ] 冒頭ステップ: 実装中の未解決問題のうち未起票のものを棚卸し済み——原則その場で解決（spec の外に手が届いても可・バグはテスト付き・1 件 1 コミット・Implementation Notes に記録）、手順 3 の例外に当たるものだけ、担当 spec があればその brief.md へ申し送り、担当が無ければ `/kiro-discovery` で起票（起票は 1 件ごとに当たった例外を添える。解決件数・申し送り件数・起票件数をそれぞれ記録。0 件なら「0 件」）。起票は全体テストの起動より前
- [ ] ステップ0で `{remote}` / `{default-branch}` を決定的解決済み・既定ブランチとの衝突なし（衝突すればテスト前に取り込み済み）
- [ ] DoD 静的ゲート通過（Spec Gate。workflow.md が存在すればテストを伴わない追加ゲートも）
- [ ] 未コミットファイルをコミット済み（ステップ2）
- [ ] completedフォルダへ移動済み・spec.json の phase を "completed" に更新済み + updated_at 更新（ステップ3）※繰り返し仕様はスキップ
- [ ] 参照パス更新済み（ステップ4）※繰り返し仕様はスキップ
      - [ ] spec 文書の参照を検索（4-1）
      - [ ] ソース全域（`crates/**/*.rs` 等）を `git grep "{feature-name}"` で検索（4-2(a)。検出ゼロでも実施を記録）
      - [ ] 検出行を「コメント参照（放置可）／実ファイル読み（要更新）」に仕分け済み（4-3）
- [ ] アーカイブのコミット済み・起動時のコミットを控えた（ステップ5-1）
- [ ] 全体テスト 1 回: 5-2 の形（出力を `target\full-test.log` に保存する）で裏で起動し、終了コード 0・保存したファイルの末尾の一覧の「検査したコミット」が 5-1 と一致（ステップ5-2・7-1。Format / Test / License / 移動後の各ゲートを兼ねる。スキップ不可。無いリポジトリは `cargo fmt` + `cargo test --workspace --no-fail-fast` + License の 2 コマンド）
- [ ] 全体テストの前後の机（ステップ5-2・7-4。机の段が `on` のときだけ）: 走行ごとに、起動の前に `request --desk test --purpose "kiro-complete full test" --wait`（番待ちは 1 行 `排他テストの机の番待ち`）→ `granted test` の後に起動 → 走行の後・判定より先に `return --desk test`。マージの机は持ったまま。走行の間に記録が消えたら、その走行は返さず、終わってから次の走行を申し込む（5-2 の 4）
- [ ] License Gate（上の `-License`）: `cargo deny check` 成功 + 謝辞再生成（deny.toml/about.toml があるリポジトリ。無ければ「設定不在により省略」）
- [ ] 並行レーン（ステップ6）: ROADMAP・スキル文書・steering の更新と PR 文面の下書きを全体テストの待ち時間に実施。触ったのは許可範囲だけ・`cargo` を回していない・`.kiro/specs` 直下のディレクトリを増減していない
- [ ] 最終コミット済み（ステップ7-2）
- [ ] 検査後の変更がテストの外にあることを `git diff --name-only <5-1> HEAD` で確認済み（ステップ7-3。外に出る変更があれば、関わるテストだけを 7-4 の形で回して緑）
- [ ] 全体テスト済みの印（`approvals.implementation.full_test` の 1 行）を spec.json に書いてコミット済み（ステップ7-3。全体が緑と言えずに書かなかったときは、その訳を記録）
- [ ] リモート同期完了（ステップ8、PR ベース。解決した `{remote}`/`{default-branch}` を使用）
      - PR 可（非デフォルトブランチ かつ `{remote}` あり かつ `gh` 認証あり）: push → 開いている PR が在れば使い回し、無ければ `gh pr create --base {default-branch} --head <current>` → 的のビルドの CI の確かめ（`targets: none`、または push したコミットの走りの全ジョブが緑。赤ならマージせずに中断・報告）→ 下書きなら `gh pr ready` → `gh pr merge --squash --delete-branch --subject … --body …`（緑待ちをしたら `--match-head-commit <sha>` も。メッセージは `merge-base..HEAD` 履歴を要約）。マージ成否は API 結果のみで判定し、`--delete-branch` のローカル削除警告は非致命として継続。リモートブランチは API 削除、ローカルブランチ／ワークツリーはハーネス teardown へ委譲
      - PR 不可（`{default-branch}` 上 / `{remote}` none / `gh` 未認証）: 警告して PR・push スキップ、ローカルコミット保持（`{default-branch}` への直接 push なし）
      - PR 作成／マージ（API）失敗: ブランチを残し中断・報告
```

---

## エラー回避

### VSCode変更確定問題
- **症状**: 移動したファイルが元の場所に復活する
- **対策**: spec.jsonは必ずステップ3-2（移動後）で編集。移動前に編集しない

### 参照パス更新漏れ
- **症状**: 後続specが旧パスで参照しファイルが見つからない
- **対策**: ステップ4-1 で `Select-String` による網羅的検索を実施

#### ソースコードからの spec 文書読み込みが壊れる（静かに赤くなる）
- **症状**: アーカイブ移動の後、コードが `std::fs::read_to_string` / `include_str!` などで spec 文書を実ファイルとして読んでいるテストが「ファイルが見つからない」で失敗する
- **原因（構造的に見えない）**: spec 文書側の検索（ステップ4-1）はソースを見ないので、この参照は検索網に一度も掛からない。以前はテストを移動より前にも回していたので、「移動前は全緑」と「移動で赤化」が同じ手順の中で両立していた
- **実例**: `crates/areka/src/placement/transition_signoff_procedure_tests.rs` の定数 `PROCEDURE_RELATIVE_PATH` が `.kiro/specs/areka-P0-dpi-transition-atomicity/signoff-procedure.md` を読んでいた。PR #114 の完了ワークフローで当該 spec が `completed/` へ移動したがパスが追随せず、`main` 上で 5 件のテストが赤のまま放置された（別作業で偶然踏むまで誰も気づかなかった）
- **対策**: ステップ4-2 のソース全域 grep と 4-3 の仕分けを必ず実施し、**全体テストは移動をコミットした後に回す**（ステップ5）。仕分けの要点は「**コメント参照は放置可・実ファイル読みだけがビルドを壊す**」

### 並行レーンで起きること
- **症状**: 全体テストがメモリ不足（`memory allocation ... failed`・`E0463`／`E0786`）で落ちる
- **原因**: 並行レーンで `cargo` を回した
- **対策**: 並行レーンでは `cargo` を回さない。回し直す（ステップ7-4）

### コミット漏れ
- **症状**: pushしたが変更が反映されていない
- **対策**: 各コミット前に `git status --short` で確認

### テスト失敗時
- **症状**: `tools/test-all.ps1`（または `cargo test --workspace`）が失敗
- **切り分け**: ステップ7-1 の仕分けに従う
- **対策**: コードの赤ならワークフローを中断し開発者に報告。修正後は落ちたテストだけを回し直す（ステップ7-4）

### License Gate 失敗時
- **症状**: `cargo deny check` が失敗（許可外ライセンス・強コピーレフト混入を検出）
- **対策**: ワークフローを中断し開発者に報告。混入 crate と経路を提示し、依存の差し替え／除外か allowlist 妥当性の再検討を仰ぐ。**安易に allow を広げて通さない**（MIT 配布の前提が崩れる）
- **症状**: `cargo deny` / `cargo about` が未導入（`no such command`）
- **対策**: `cargo install cargo-deny --locked` / `cargo install cargo-about --features cli --locked` で導入後に、赤だった段だけを回し直す（ステップ7-4）
- **症状**: `cargo about generate` が `failed to satisfy license requirements` で失敗
- **対策**: 出荷対象外の dev-dependency が混入していないか確認（`about.toml` の `ignore-dev-dependencies = true`）。真に出荷される新規ライセンスなら permissive 性を確認のうえ `about.toml` の `accepted` と `deny.toml` の `allow` を揃えて追記

### リモート同期関連（ステップ8 PR ベース）

#### PR 作成失敗
- **症状**: `gh pr create` が失敗（push 権限不足 / ネットワーク等）
- **対策**: **ブランチを削除せず**中断して開発者へ報告。「PR が既に在る」と断られたら、`gh pr list` からやり直してその PR を使い回す

#### マージ不可（mergeable でない / API 失敗）
- **症状**: `gh pr merge --squash` が失敗（コンフリクトで mergeable=false / 必須チェック未通過 / 権限不足等）
- **対策**: **ブランチを削除せず**中断して開発者へ報告。コンフリクトは GitHub 上または別途解決のうえ再実行。中断判定は**マージ API の結果のみ**で行い、`--delete-branch` のローカル削除警告とは混同しない

#### gh 未認証 / リモートなし（PR 不可）
- **症状**: `gh auth status` が失敗、または `{remote}` が none
- **対策**: 警告を出力し PR・push をスキップ。ローカルコミットは保持して継続する。**`{default-branch}` への直接 push は行わない**

#### `{default-branch}` 上で承認された
- **症状**: 現在ブランチが `{default-branch}`（PR の head に使えない）
- **対策**: 警告を出力し PR・push をスキップ、ローカルコミット保持。通常はハーネス供給の非デフォルトブランチ上で完了する想定

#### `--delete-branch` のローカル削除警告
- **症状**: `gh pr merge --delete-branch` がローカルブランチ削除を試みてブロックされ警告を出す（カレントワークツリーでチェックアウト中のため）
- **対策**: **非致命として無視し継続**。リモートブランチは API で削除済み。ローカルブランチ／ワークツリーの後始末はハーネスのワークツリー teardown に委ねる（このスキルは自分のワークツリーを削除しない／できない）
