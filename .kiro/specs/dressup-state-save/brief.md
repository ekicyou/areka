# Brief: dressup-state-save

> 2026-12-23 起票。`dressup-change-events` の設計の話し合いで、着せ替えの保存を引き受ける spec がどこにも無いと分かり、開発者が切り出しを承認した（「切り出して1本で進める」）。版の置き場と台帳への登記は、次の棚卸（`/kiro-next`）で決める。

## Problem

- **利用者**: 着せ替えた姿が、次の起動で消える。メニューで帽子をかぶせて終了すると（着せ替えのメニューは `popup-menu-shell-look` が作る）、次の起動では帽子の無い既定の姿に戻る。起動のたびに着せ直すことになる。
- **ゴーストの作者**: 前の姿を保つには、辞書の側で着せ替えを覚え、起動のたびに `\![bind-noevent,…]` で着せ直す台本を書くしかない。

## Current State

- **areka**: 着せ替えの状態は、ゴーストが動いている間だけ seriko が持つ。ゴーストの読み直しでは持ち越す（`crates/areka-runtime/src/shell_carry.rs`）が、終了すると消える。起動の姿は、シェルの `descript.txt` の `bindgroup*.default` で決まる。
- **置き場の候補**: `areka-sylphya` の保存の仕組みに、シェルごとの区画（`PersistScope::Shell`）が在る。鍵は型で決まっているので、着せ替え用に 1 種類を足すことになる。
- **正典**: ukadoc は `bindgroup*.default` を初期値と書くだけで、保存には触れていない。
- **SSP**: 保存している。SSP ヘルプの起動オプション `--dump-bind` の説明（https://ukatech.shillest.net/ukadoc-ssp/functions/option/ ）に、「ユーザーが最後に着せ替えた状態（shell\profile内の保存値）は使われない」と在る。

### 分かっていないこと（SSP で測る）

1. 台本の `\![bind,…]` による着替えも保存するか。ヘルプの文は「ユーザーが最後に着せ替えた状態」としか書いていない。
2. `\![bind-noevent,…]` による着替えも保存するか。
3. いつ書くか（変わるたび・終了のとき）。異常終了の後に残るか。
4. 保存した後に、シェルの `default` が変わったり、パーツが無くなったりしたときの扱い。
5. 起動の `OnNotifyDressupInfo` の「着ているか」に、戻した後の値が入るか。

## Desired Outcome

- 利用者がメニューで変えた着せ替えが、次の起動でも残る。シェルごとに別々に覚える。
- 保存した名前が今のシェルに無ければ、その分だけを捨てて記録に残し、ほかの着せ替えは戻す。
- 戻したことを理由に `OnDressupChanged` を送らない。

## Approach

提案（未決）:

- **覚えるのは、じかに着せた物だけ**。`dressup-change-events` は、連れ立って着せる物（`bindgroup*.addid`）を、じかに着せた物から毎回求める。連れまで保存すると、`addid` が書き換わった後に、元の無い連れが残る。
- **番号でなく名前（スコープ・カテゴリ名・パーツ名）で覚える**。シェルの更新で着せ替え ID が振り直されても合う。`composite-shell` の要件 8（着せ替えを名前で覚える）とも形が揃う。名前の無い着せ替えは `\![bind]` でも操作できないので、保存しない。
- **戻し方**: 読み直しの持ち越しと同じ、知らせない道（`\![bind-noevent]` と同じ側）を使う。
- **戻す時**: 起動の `OnNotifyDressupInfo` より前に戻し、一覧が戻した後の値になるようにする。

決める所:

- 台本による着替えを保存するか。保存すると、ぱすたのように台本のたびに口や目のパーツを着せ直すゴーストでは、最後の表情まで残る。利用者の操作だけを保存する案では、`dressup-change-events` が用意する「誰が変えたか」の区別（`script`／`user`）を使える。SSP を測ってから決める。
- 保存した状態を既定に戻す操作を、利用者に用意するか。

## Scope

- **In**: シェルごとの着せ替えの保存と、起動・ゴーストの切り替え・シェルの切り替えでの復元、無くなった名前の扱い、SSP での測り、決定論のテスト、`doc/compat-architecture.md` §8 の行。
- **Out**: 着せ替えのメニュー（`popup-menu-shell-look`）、2 つのイベントと `addid`（`dressup-change-events`）、合成シェルの借り方（`composite-shell`）。

## Boundary Candidates

- 保存する値の形と、読み書き（`areka-sylphya` の鍵 1 種類）。
- 今の着せ替えから保存する値を作り、保存した値から戻す着せ替えを作る、純粋な関数。
- 起動とシェルの切り替えの中で、いつ戻すか。

## Out of Boundary

- 着せ替えの当て方（排他・`mustselect`）は変えない。
- 走っている間の読み直しの持ち越しは、今の `shell_carry` のままにする。

## Upstream / Downstream

- **Upstream**:
  - `dressup-change-events`: じかに着せた物と連れの分け、「誰が変えたか」の区別、起動の一覧の位置。先に着地させる。
  - `popup-menu-shell-look`: 利用者が着せ替えるメニュー。利用者の操作だけを保存すると決めたら、これが無いと保存する物が無い。同じころか、その後に着地させる。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**:
  - `composite-shell`（設計は `main` に在る・未実装）: 着せ替えを名前で覚える形へ変える。先に着地すれば、保存はその形に載せる。こちらが先なら、保存の値を最初から名前にしておき、向こうの着地で作り直さないで済むようにする。借りたサーフェスの着せ替えを、合成シェルの区画へ保存するかも決める（向こうの要件 8.13 は、相手を単体で使うときの状態と混ぜないと決めている）。
  - `popup-menu-redesign`（着地済み・#691）: 右クリックメニューの見出しと並びの形。着せ替えのメニューは範囲の外で、`popup-menu-shell-look` に残している。既定に戻す項目を足すなら、この並びに載せる。
  - `actor-enter`: 役者が着替えたときの姿の控え。ゴーストが降りるまでの控えなので、次の起動まで残す保存とは別に持つ。

## Constraints

- 読み取りだけの走りでは書かない（`areka-sylphya` の控えの仕組みに従う）。
- 上の「分かっていないこと」は、要件の議題の前に SSP で測る。測れなければ、仮の答えに「未確認」と書く。

## 申し送り（`actor-enter` より・2026-12-28 の着地）

- **変わった事実**: `actor-enter` が先に着地した。登場は、`crates/areka-seriko/src/state_cast.rs` の `replace_dress` がスコープの着せ替え（`ScopeDress`）を丸ごと替える。`\![bind,…]` の受け手（`actor_bind.rs` の `on_bind`）と `apply_bind` は通らない。替えた後に `publish_worn` を呼ぶので、`SerikoSink::worn_binds` で読む写しは、登場でも変わる。
- **見直しが要る論点**: 写しから記録を作ると、登場のたびに記録が変わり、要件 7.4 に反する。記録は利用者の操作を受けた所で作り、登場と退場では作らない。戻した着せ替えは、初めに登場した人がそのまま持つ（名札の付いたことの無い場所では着せ替えを替えない）。
- **この spec が足す物**: 設計のテスト 23（登場と退場で記録が変わらず、初めの人は戻した姿で立つ）。後から着地する側が足す約束なので、この spec の持ち分になった。
- **参照先**: `.kiro/specs/completed/actor-enter/` の `requirements.md` の Adjacent expectations と、`design.md` の Revalidation Triggers。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 1,000 行の上限に近い 2 つのファイルが、上流の着地の前にもう伸びた。`crates/areka-seriko/src/state.rs` は 968 行（設計は 919）、`crates/areka-runtime/src/frame/switch.rs` は 988 行（設計は 937）。`dressup-change-events` も両方に足すので、タスク 1.4 の部品の移しは、するかどうかを迷わず行う見込みになる。
- 先に要るもの: 実装は `dressup-change-events`、`popup-menu-shell-look` の順に着地した後。
- 触るファイル: 設計のとおり。`crates/areka/src/{runtime_tests,session_tests}/` にも足して直すので、`crate-tangle-tests-home` の着地の後の置き場に合わせる。
- 規模: 38 タスク。優先度の区分: C。
