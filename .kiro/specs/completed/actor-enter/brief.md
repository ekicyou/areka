# Brief: actor-enter

## Problem

- **SHIORI の作者（pasta など）**: 1 つのスコープ（立ち位置）を、何人かのアクターが交代で使う。スコープの着せ替えは 1 組なので、人が替わるたびに、前の人の服を外し、次の人の服を着せ直す台本を自分で出すしかない。
- pasta はアクターごとの外見を覚えて出し直しているが、次の 4 つは直せない（2026-12-14・15 に pasta のセッションが実装と単体の動きで確かめた）:
  1. 次の人が一度も指定していないパーツは、前の人の物が残る。
  2. シェルの初期状態を知らない。
  3. カテゴリが `multiple` かどうかを知らない。
  4. 利用者がメニューで替えた分を知らない。

## Current State

main `436b5074` で確かめた。

- **着せ替えの状態**: `crates/areka-seriko/src/state.rs` の `ScopeStates` が、スコープごとの集まり（`dynamic_binds: HashMap<ActorKey, BindSet>`）を持つ。空のスコープは、シェルの `default,1` の集まりを使う。
- **着せ替えの命令の受け手**: `crates/areka-seriko/src/actor.rs` が `bind` と `bind-noevent` の名前を見て、`actor_bind.rs` へ渡す。`\!` の命令の名前の表は `crates/areka-runtime/src/consumer_ledger.rs`。
- **アクターの概念は無い**。スコープの名前は正典の `sakura.name` などで、立ち位置に固定。
- **取り決めの版 1**（pasta の `book/src/reference/baseware-contract.md`）の `\![play,cast,set,スコープ,アクター名,ゴースト,シェル,側]` は、舞台（ウィンドウモード）の中だけで同じことをする。pasta にも areka にも、`play,cast` を扱うコードはまだ無い。

## Desired Outcome

- `\![actor,enter,さくら,0]` で、さくらがスコープ 0 に登場する。0 番に居た人の着せ替えはその人の名前でしまわれ、さくらのしまってある着せ替えが丸ごと戻る。
- 上の 4 つが、areka 相手なら全部解ける。
- この命令を使わないゴーストは、見え方も動きも 1 つも変わらない。
- 舞台でも同じ命令を使う（舞台の分は `shell-multi-compose` が持つ）。

## Approach

**アクターは「着せ替えのしまい先の名札」としてだけ入れる。** `\p[…]`・`\s[…]`・`\![bind,…]` の意味は変えない。誰がどこに立つかを決めるのは、今までどおり SHIORI。

```
\![actor,enter,さくら,0]\p[0]\s[さくら/微笑み]おはよう。
```

### 命令

| 命令 | 働き |
|---|---|
| `\![actor,enter,名前,スコープ]` | 登場する |
| `\![actor,leave,名前]` | 退場する。しまって、そのスコープを空ける |
| `\![actor,leave]` | 全員を退場させる |

着るシェルの指定（仮に `--shell=ゴースト/シェル`・`--side=番号`）は、舞台の分として `shell-multi-compose` が持つ。

### 決まり（2026-12-15 開発者の裁定）

1. **登場**: そのスコープに別の人が居れば、その人の着せ替えをその人の名前でしまい、その人を外す。登場する人のしまってある着せ替えを丸ごと戻す。
2. **1 人は同時に 1 か所**: 別のスコープに居た人が登場したら、元の場所でしまって移り、元の場所は空く。
3. **既に居れば何もしない**: 記録も警告も残さない。SHIORI は話者が替わるたびに出してよい。
4. **初登場**: シェルの初期状態にする。
5. **名札の無い場所**: 起動してから一度も名札が付いていないスコープに最初に登場した人は、今の姿のまま名札を付ける。退場や移動で空いた場所は、これに当たらない（初登場の決まりのとおり）。この命令を使わないゴーストからの移行で服が飛ばないための決まり。
6. **表情は変えない**: 登場は表情を変えない。直後の `\s[…]` に任せる。
7. **元の場所の絵は残す**: さくらが 0 から 1 へ移っても、0 番の絵は消さない（SSP での見え方と揃える）。消すのは SHIORI の `\p[0]\s[-1]`。
8. **イベントを送らない**: 登場と退場による入れ替えでは、`OnDressupChanged`・`OnNotifyDressupInfo` を送らない（`bind-noevent` と同じ）。
9. **しまった物の寿命**: ゴーストを降ろすまで。SHIORI だけの読み直しでは残す。次の起動には残さない。
10. **何もかもまとめてしまう**: 台本の命令で着せた物も、メニューで替えた物も、初期状態のまま触れていない物も、その時の姿を丸ごとしまう。
11. **出し直しで捨てる**: 劇の出し直し（`\![play,again]`）では、しまった着せ替えを全員分捨てる。今立っている人の扱いは、取り決めの出し直しの決まりのまま。
12. **パラレルの中では読み捨てる**: 取り決めの並びと同じ。

## Scope

- **In**: デスクトップでの `actor,enter`・`actor,leave` と名札・着せ替えのしまい先・上の決まり・命令の名前の表（`consumer_ledger.rs`）・`check_script` の検査・記録・作者向けと SHIORI の作者向けの文書・決定論のテスト・実機の確かめ。
- **Out**: 舞台での登場（位置・大きさ・透明度・重ね順の持ち運び、着るシェルの指定、舞台を出た時の扱い。`shell-multi-compose`）・表情を人ごとに覚えること・取り決めの書き換え（pasta の側）・新しいスクリプト（`areka-script`）。

## Boundary Candidates

- 名札としまい先（`areka-seriko` の `ScopeStates` のそば）。
- 命令の受け手（`areka-seriko` の `actor.rs` から新しいファイルへ）。

## Out of Boundary

- 着せ替えの適用の決まり（排他・`mustselect`）そのもの。
- 話し手のスコープの切り替え（`\p[…]`）。

## Upstream / Downstream

- **Upstream**: `composite-shell`（着せ替えを名前で覚える形に改める。しまい先も名前の形で持つ）。
- **Downstream**: `shell-multi-compose`（舞台で同じ命令を使う）・pasta の取り決め版 2 と出力（`novel-areka-output`）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `composite-shell`・`dressup-change-events`（送らない側の見分け）・`shell-multi-compose`。

## Constraints

- 区分 A・v0.5.0。規模の見立て S〜M（8〜12 タスク）。Opus。
- `crates/areka-seriko/src/actor.rs` は 965 行・`state.rs` は 885 行で、1,000 行の上限に近い。受け手としまい先は新しいファイルへ置く。
- 取り決めの正は pasta の側。命令の名前と決まりは、取り決めの版 2（pasta の側の作業）と突き合わせる。areka から pasta のリポジトリは変えない。
- 名前は外から来る字の並び。長さと、`,` を含む名前の引用（正典の `"…"`）で落ちない。
- 決定論のテストは必達。

## 要件の段で決めること

1. 絵を持たない話者（声だけの人）の扱いを、SHIORI の作者向けの文書にどう書くか。登場させると、残っている人の服が初期状態に戻る。
2. シェルを切り替えたとき、しまった着せ替えをどうするか（候補: どのシェルの物かも覚え、違うシェルでは初期状態にする）。
3. `\![actor,leave]`（全員）を、スコープの空け方としてどこまで使うか。

## 申し送り（`dressup-state-save` より・2026-12-24）

- 役者の登場と退場で着せ替えを出し入れしても、`dressup-state-save` の記録は変えない。登場の「シェルの初期状態」は生の `static_binds` を使い、最初に登場した役者は、戻した今の姿のまま立つ。
- 着せ替えの出し入れは `ScopeDress` を丸ごと動かす。取り出しと差し込みの口は、この spec が足す。後に着地した側がつなぎ、登場と退場で記録が変わらないテストを足す。
- 出どころ: `dressup-state-save/design.md`「上流との合わせ方」、`composite-shell/design.md`「借り口が在るときの着せ替え」。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: 本文の `state.rs` の `dynamic_binds: HashMap<ActorKey, BindSet>` は、`composite-shell` で `dress: HashMap<ActorKey, ScopeDress>` に変わる。`ScopeDress` は、着ている集合（`worn`）と、名前で着せた控え（`notes`）を持つ。
- `composite-shell` から取り込む物: 退場で控えるときは `ScopeDress` を丸ごと取り出し、再登場で丸ごと戻す。`worn` だけを控えると、借りた面に替わったときの着せ直しが効かない。戻した後は、`actor_bind.rs` の `redress` と同じ手順で表示と控えを更新する。
- `composite-shell` から取り込む物: 「初登場＝シェルの初期状態」は `worn` が `None` の状態で、貸す側の既定の着衣も入る。面の番号は控えない（シェルを読み直すと、借りた面の番号は変わる）。
- 「要件の段で決めること」の 2（シェルの切り替え）に足す事実: `worn` の鍵は、同じシェルの間だけ正しい。`rebase_shell` は `dress` を空にする。控えを残すなら、持ち越しと同じ `DressCarry`（貸す側の名前と着せ替えの名前）に直す。残さないなら捨てる。
- 触るファイル: `crates/areka-seriko/src/{actor 804→839, actor_bind 123→155, state 919→955, state_dress（composite-shell の新しいファイル）}.rs`・新しいファイル 1 つ（印: 新）・`crates/areka-runtime/src/{consumer_ledger 464, consumer_ledger_test_support, impact_table 480, impact_table_tests}.rs`・`doc/impact-tiers.md`・`crates/areka-sakura/src/parallel.rs`（流れで当てるかの表）。`state.rs` は上限に近いので、足す分は `state_dress.rs` か新しいファイルに置く。
- 触らないもの: kanade・`main.rs`・`Cargo.lock`・emo-text。
- 先に要るもの: `composite-shell` だけ。`dressup-change-events` が先に着地していたら、登場と退場の着せ替えは知らせを送らない扱いにする。
- 同じウェーブに置かない相手: `dressup-change-events`・`dressup-state-save`・`popup-menu-shell-look`（`areka-seriko`）・`click-wait-tag`・`text-ruby`・`timer-raise-directives`（`consumer_ledger.rs`・`impact_table.rs`）。
- 規模: 8〜12。優先度の区分: A。要件定義のモデル: Opus。分割の案: なし。
- 古くなった記述: 本文の Constraints の行数（965・885）は、上の数に読み替える。

## C53 の進め方（2026-12-28 開発者の指示）

- 要件・設計・タスク分解は、`composite-shell` の着地を待たずに進める。
- **実装は、`composite-shell` が `main` に着地してから始める**。`origin/main` に `.kiro/specs/completed/composite-shell/` が在れば着地している。無ければ、タスク分解の承認の後で止まって待つ。
- 着地の後、`main` を取り込んでから `/kiro-impl` に入る。着地した中身が設計と違えば、`design.md` と `tasks.md` を先に直す。
- 着地までは、設計を `main` でなく、手元のブランチ `claude/kiro-impl-composite-shell-93df38` の中身に合わせる（`git show <ブランチ>:<パス>` で読む。書き込みとビルドはしない）。先に読む物は、同ブランチの `.kiro/specs/completed/composite-shell/design.md`・`tasks.md` の Implementation Notes・`doc/composite-shell.md`。
