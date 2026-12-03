# 設計書: seriko-trigger-lottery-gaps

## 概要

**目的**: SERIKO（`crates/areka-seriko`）の引き金（interval の 3 語 `runonce`・`periodic,数値`・`talk,数値`）の後始末と、抽選（`random,数値`・`bind+random,数値`）の評価の範囲を、一番上の面と部品とでそろえ、見えていない部品を評価しない形にし、止まった再生の記録の穴を埋める。あわせて部品の組み直しの手間を見える部品の数に比例させ、入れ子の循環の確かめ（`crates/areka-emo-compose`）の手間を面と辺の数に比例させる。

**使う人**: element定義で部品を置いたシェルや 3 語・抽選を書いたシェルを作るゴーストの作者と、実機の記録から animation の始まりと止まりを追う開発者。

**変えること**: 部品の組み直しを「親を評価してから、その親の欄で子への辺をたどる 1 回の走査」に作り替える（件 3・件 6）。後から見えた部品の起点と表の差し替えの後の起点を出来事の時刻にする（件 1 の 7）。窓の閉じ・新しい出番・窓の知らせの面の番号の変化の扱いを一番上と部品でそろえる（件 1 の 1〜3）。止める・捨てる経路のすべてに animation ごとの記録を置く（件 1 の 4）。足りないテストを足し（件 1 の 5・件 2・件 5）、残る写しを片付け（件 1 の 6）、循環の確かめを強連結成分で 1 度に解く（件 7）。

### 目標

- 見えていない部品は、抽選・`always` の時計の誕生・時計の進行・欄への書き込みのどれも受けない（2.1・2.2）。
- 部品の組み直しで辺をたどる面の数が、見える部品の数と同じになる（9.1）。
- 窓を閉じて開いた後の絵と `periodic` の開始の時刻が、同じ pattern定義を一番上に書いても部品に書いても同じになる（3.6）。
- 後から見えた部品と表の差し替えの後の 3 語の起点が、刻みの遅れに依らない（6.4）。
- 再生を止める・捨てる経路のすべてが animation ごとに 1 行の記録を出す（5.3）。
- 循環の確かめの手間が面と辺の数に比例する（10.1）。

### 目標外

- 3 語を「いつ鳴らすか」の決まり、抽選の確率・境界の格子・乱数の出どころ、文字の時刻の写し。
- 見える部品の数え方の辺の決まりそのもの（件 4 で確定）と、描く側（emo-compose の `plan.rs`）。
- 回数つきの `always`・動く絵の子・取り込んだ絵の子の時計の捨て方の決まり（関数の置き場は動かすが決まりは変えない）。
- `+` の組み合わせ・`yen-e`・`never`・`\i[ID]`。

## 境界の約束

### この spec が持つもの

- 部品の組み直しの走査の形（評価の順・評価の範囲・乱数の消費の並び）と、その走査が使う「面 1 つの辺の先を返す口」（emo-compose の `NestTable::edges_from`）。
- 3 語の引き金の状態（`Armed`）と 3 語の時計の、窓の閉じ・新しい出番・面の切り替え（窓の知らせによるものを含む）・見えなくなった・表の差し替えでの扱い（一番上と部品）。
- 後から見えた部品の 3 語の起点の求め方（`crates/areka-seriko/src/origin.rs`）と、そのための評価 1 回ぶんの時計の控え。
- 表の差し替えの依頼が運ぶ時刻（`SerikoReplace` の `at`）と、seriko がその時刻で新しい表の面に入る扱い。
- 再生を止める・捨てる記録の文言・欄・段（`crates/areka-seriko/src/stop_log.rs`）。
- 入れ子の循環の判定の手間と予算の掛け方（emo-compose の `nesting_scc.rs`）。
- `doc/COMPAT_ARCHITECTURE.md` §8 の本 spec の行と、網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `runonce`・`periodic,数値`・`talk,数値`・`random,数値` の行の備考の追記。

### 持たないもの

- 辺の決まり（①〜③・`enterable` の門・`bind+random` の門）の中身。本 spec は決まりを 1 か所（`edges_from`）へ寄せるだけで、決まりは変えない。
- 描く側の平坦化（`plan.rs` の `flatten_surface`）と、合成・外形・持ち込みの走査の予算。
- `PatternState` の欄の意味（足すのは欄 1 つを外す口だけ）。
- 差し替えの相の流れ（待ちの段・頼んだ段・後始末）。足すのは依頼に載せる時刻だけ。
- 文字の数え（`TalkCursor`）と文字の時刻の列（`seriko-talk-clock-fidelity` の持ち物）。

### 許す依存

- `areka-seriko` → `areka-emo-compose`（`NestTable`・`NestEdge`・`PatternState`・`PartKey`）: 今までどおりの向き。emo-compose は seriko を知らない。
- `areka-runtime` → `areka-seriko`（`SerikoReplace`）: 今までどおりの向き。
- 新しい外部のクレートは足さない（強連結成分は自前で書く。`Cargo.lock` の席は同じウェーブの `instant-to-interrupt-ticks` の物）。
- seriko は自分で時計を読まない（時刻はいつも知らせ・依頼・刻みが運ぶ）。

### 再検証のきっかけ

- `NestTable::edges_from` の形（`NestEdge` の種類・一番上へ戻る辺を渡さない決まり）を変えたら、seriko の部品の走査と `visible_parts` の同値のテストを回し直す。
- `SerikoReplace` の欄を変えたら、`areka-runtime` の差し替えの相と `crates/areka` の差し替えのテストを回し直す。
- `CallPlays::stop` の形を変えたら、一番上（`looper_calls.rs`）と部品（`parts_calls.rs`）の両方を直す。
- 下流の `seriko-talk-clock-fidelity`（同じ `trigger.rs`・`looper.rs`・`looper_trigger.rs`）と `seriko-interval-combinations`（後始末の決まりの上に乗る）は、本 spec の着地の後に前提を読み直す。

## アーキテクチャ

### 今の形の分析

- 部品の組み直し（`parts.rs` の `rebuild`）は、部品の欄を空にした直後に `NestTable::visible_parts` を求め、見える扱いの部品を番号の昇順に全部評価し、見える部品が増えなくなるまで求め直す。欄が空なので、親がコマを書けば隠れる子（辺 ②・②' の先）も評価される（件 3）。求め直しの度に全部をたどるので手間は V² になる（件 6）。後の回で見えなくなった部品の欄は `retain_cells` が全部を写し直して外す。
- 部品の 3 語の 2 段目（新しく見えた部品を構えて判定する）は、1 段目の輪がすべて済んでから回り、構える時刻は刻みの時刻 `now`（件 1 の 7）。
- 窓が閉じると部品だけ 3 語の時計を捨てる（`close`）。新しい出番では部品だけ `close` を通り、一番上の `Armed` は触らない（件 1 の 2・3）。
- 窓の知らせだけでバルーンの面の番号が変わっても `on_surface_changed` は呼ばれない（件 1 の 1）。
- 面の切り替え・隠す・表の差し替え・表に無い animation の防御の腕は、一番上の再生を黙って捨てる（件 1 の 4）。
- 表の差し替えの後の構え直しは差し替えの後の最初の刻みの時刻（件 1 の 7）。
- 循環の確かめは（子, 親）の組ごとに `reaches` で鎖をたどり直す（件 7）。

### 全体図

```mermaid
graph TB
    subgraph runtime[areka-runtime]
        Switch[frame switch commit]
    end
    subgraph seriko[areka-seriko]
        Actor[actor on_stage Replace]
        State[state ScopeStates]
        Looper[looper on_tick]
        Stage[looper_stage 面を離れる 表の差し替え]
        Parts[parts advance close]
        Walk[parts_walk 親が先の走査]
        Origin[origin 起点と時計の控え]
        StopLog[stop_log 止めた記録]
        Calls[calls CallPlays]
    end
    subgraph compose[areka-emo-compose]
        Step[nesting_step edges_from]
        Nest[nesting visible_parts NestReport]
        Scc[nesting_scc 循環の組]
        Issues[plan_issues shape_issues]
        Pattern[pattern remove_cell]
    end
    Switch -->|SerikoReplace at| Actor
    Actor --> State
    Actor --> Stage
    Actor --> Looper
    Looper --> Parts
    Parts --> Walk
    Walk --> Step
    Walk --> Origin
    Walk --> Pattern
    Looper --> Origin
    Calls --> Origin
    Stage --> StopLog
    Parts --> StopLog
    Nest --> Step
    Nest --> Scc
    Issues --> Scc
```

依存の向き: `timeline`・`table`（純粋な表と時刻の関数）→ `origin`・`stop_log`（純粋な計算と記録）→ `calls`・`trigger` → `parts_*`・`looper_*` → `actor`。emo-compose の中は `pattern` → `nesting_step`・`nesting_scc` → `nesting`・`plan_issues`。逆向きの依存は作らない。

### 主な決め

**D1 件 3・件 6 は「親が先の 1 回の走査」（案 B）で一緒に解き、2 段目は部品ごとに 1 段目の直後へ置く（B1）**

- 走査は seriko が持つ。面を 1 つ取り出したら、部品ならまず評価し（1 段目）、新しく見えた部品ならすぐ 2 段目（構えて判定）を済ませ、その後でその面の欄から辺の先を数えて列へ足す。各面の辺は 1 度だけ数える（9.1）。親が最後に書いたコマで子を数えるので、置き換えられた先は列に入らない（2.1・2.2）。
- B1 を選んだ理由: B2（今と同じく 2 段目を輪の後にまとめる）は、2 段目で鳴った再生のコマが親の前のコマを置き換えると、評価済みの子が残る（件 3 の残り）。B1 は「評価した部品＝見える部品」が走査の形で成り立つので、`retain_cells` が要らなくなる。
- 測った事実（設計の段で、`crates/areka-seriko` の全テスト 663 本に一時的な見張りを入れて 1 回回し、見張りは外した）: 部品の組み直しの中で呼び出しの選びの乱数 `pick` を引くテストは 1 本（`parts::calls_tests::alternativestart_inside_a_part_starts_the_pick_at_call_time`）だけで、引くのは 1 段目の部品 1 つだけ。2 段目で `pick` を引くテストは 0 本。B1 で `pick` の消費の並びが変わる既存のテストは 0 本。

**D2 親と子の評価の並びは O2（見えると分かった部品のうち未評価で番号の最も小さいものから）**

- 部品が見えると分かったとき、その部品の element定義の子（辺 ①・`NestTable::parts(id).children`）とその先の ① を推移的に、同じ時に「見えると分かった」に入れる（① は親のコマに依らない）。辺 ②・②'・③ の先は、親を評価した後にだけ分かる。未評価の部品は番号の昇順の列から 1 つずつ取り出す。
- 抽選の乱数の消費の並び（2.3）は「スコープの昇順 → 面の種類 → 見えると分かった未評価の部品のうち番号の最も小さいもの → animation の番号の昇順」になる。element定義だけの入れ子では、一番上から届く部品の全部が始めに分かるので、今（番号の昇順）と同じ並びになる（2.3 の括弧書き）。親のコマに依る辺の先（②・②'・③）は、親の評価の後にだけ評価される（2.3 の「親を子より先に」）。
- O1（深さの段ごと）を採らない理由: element定義だけの入れ子でも、深い段の部品の番号が浅い段より小さいと今と並びが変わり、2.3 の括弧書きと食い違う。

**D3 辺の決まりは emo-compose の `NestTable::edges_from` 1 か所に置く**

- `nesting.rs` の私的な `walk` の中身を、子のモジュール `nesting_step.rs` の公開の `edges_from` へ移す。`visible_parts` は `edges_from` を呼んで今と同じ答えを返す。seriko の走査も同じ `edges_from` を呼ぶ。`nesting.rs` の変化は `walk` の中身の削除・`mod` の 1 行・`edges_from` を呼ぶ 1 か所。
- 照合: 既存の同値のテスト（`nesting_visible_tests.rs` の `visible_parts` と `flatten_surface` の檻）がそのまま `edges_from` の辺を描く側の辺に縛る。seriko の側は、テストのビルドだけ（`#[cfg(test)]` で囲む。開発のビルドの刻みに `visible_parts` の重さを足さない）、走査が見えると分かった部品の集合と、評価を終えた欄で求めた `visible_parts` の答えが一致することを `assert_eq!` で確かめる（全テストが通るたびに照合される）。

**D4 欄 1 つを外す口を `PatternState::remove_cell` 1 つで足す**

- `remove_cell(level: Option<PartKey>, animation_id)` は `cell` と同じ鍵の形で、一番上・部品・動く絵の子・取り込んだ絵の子の欄 1 つを外す（空になった部品の内側の表は残さない）。`unwrite` はこれを呼び、ほかの欄を写さない（9.2）。`retain_cells` は消す（D1 で要らなくなる）。

**D5 後から見えた部品の起点は「下限・親の起点・辺が成り立ち続けている区間の頭」の最も遅い時刻（6.1）**

- `起点(子) = max(下限, 起点(親), 区間の頭(辺))`。下限は入れ物（スコープ×面の種類）の前の評価の時刻 `evaluated_at`。入れ物が無い（初めての評価）ときの下限はその評価の時刻（刻みは `now`・出来事は `at`）。一番上の起点は持たない（下限に含まれる）。
- `evaluated_at` を進めるのは、一番上の欄を出来事の時刻まで進めた評価だけ＝刻み（`now`）と、一番上の欄を全部入れ替える出来事（面に入る・表の差し替え＝`at`）。一番上の再生を進めない作り直し（合図の後の `catch_up`・着せ替え・窓の知らせの `refresh`）は `evaluated_at` を進めない（進めると、その前に見え始めていた部品の起点が出来事の時刻まで遅れ、6.4 が崩れる）。この作り直しで出来事そのものが成り立たせた辺（有効になった着せ替えの先・始めた呼び出しのコマの先）は、控えが出来事の時刻を区間の頭として持つ。
- 区間の頭: 辺 ① は「無し」（親が見えている間はいつも成り立つ）。②・②'・③ は、その辺を決める欄（親の段の、その animation の欄）が辺を成り立たせる見え方を続けている区間の頭を、その欄の今の時計と、この評価のあいだに終えた・置き換えた時計の控えからコマの境目を後ろへたどって求める。控えの外まで成り立ち続けていれば「分からない」とし、下限と親の起点で決める。
- 正しさの根拠: 前の評価の時刻に見えていなかった部品が今見えるのは、(a) 親がその後に見え始めた（親の起点が決める）か、(b) 辺がその後に成り立った（辺を決める欄の変化は、その欄の時計のコマの境目か、この評価のあいだの時計の始め・止め・終わり・置き換えのどれかで、どれも時刻が分かる）か、(c) 出来事（作り直しの下限 `at` が決める）のどれか。前の評価より前に成り立っていた見え方は、(a) でない限り前の評価で見えていたはずなので、控えの外へたどる必要は無い。
- 複数の辺で見えた部品は、その部品を取り出して 2 段目を受けるまでに分かった辺のうち最も早い起点を使う（列に入った後、取り出す前に別の辺で届いたら早い方へ替える。構えた後に分かった辺は使わない）。
- 末尾で保っている時計（`PartAnim::Residual`）に時刻は持たせない。この評価のうちに末尾に着いた時計は控えが開始の時刻を持ち、前の評価から保っている時計は (a) の場合にしか新しい部品を見せない。

**D6 表の差し替えの時刻は、差し替えの相が seriko へ依頼を渡すフレームの時刻（6.2）**

- `SerikoReplace::{Shell, Balloon}` に `at: TimePoint` を足す。`crates/areka-runtime/src/frame/switch.rs` の `commit` が `resolve_frame_now(None, world)` で読んだフレームの時刻を `split(built, epoch, at)` へ渡す。フレームの時刻が無ければ、ほかの依頼の失敗と同じく `error!(event = "skin_switch_failed", stage = "seriko", reason = "no_frame_time")` を出して差し替えを取りやめる（黙って時刻を作らない）。
- seriko は差し替えの依頼を受けたら、状態を替える前に古い表で止めた記録を出して再生・引き金の状態・部品の時計を捨て（D9）、`Rebased` を出した後で、合図に載せた面ごとに `LoopRuntime::refresh(scope, slot, at, states)` を呼ぶ（面に入ったのと同じ経路＝`runonce` は `at` で鳴り、`periodic` と部品の起点は `at`、一番上の `always` は `at` で始まる）。返った `Show`／`ShowBalloon` は `Rebased` の後に出す。
- 「新しい表が絵に出たフレームの時刻」（表示の橋渡しが `Rebased` を当てたフレーム）を採らない理由: バルーンにはその時刻を seriko へ運ぶ知らせが無く（シェルだけ `SerikoMsg::TextRoutingApplied { at }` が在る）、シェルでも知らせが届くまでのあいだの刻みで構えない区間ができる（研究の 3.4 の (b) と同じ欠点）。依頼を渡すフレームの時刻は、窓の知らせ（送り手が事実を見た時刻）と同じ型の「出来事の時刻」になる。

**D7 窓の閉じと新しい出番では 3 語の時計を捨てない（3.1・3.2）**

- `drop_transient_where` に「3 語の時計も捨てるか」を渡す形にする（`Transient::All`・`Transient::KeepWords`）。`close`（窓の閉じ・新しい出番）は `KeepWords`、`drop_hidden`（`\s[-1]`・`\b[-1]`）と見えなくなった部品は `All`。回数つきの `always` と取り込んだ絵の子の捨て方は変わらない（3.4）。
- 新しい出番（`StageNote` の世代が進んだ）は `LoopRuntime::on_new_stage(scope)` を呼ぶ。一番上の `Armed` を隠し（`Armed::hide`）、部品は `close` を通す。続く `refresh(at)` の `arm_slot` と部品の 1 段目の `follow(open, at)` が、開いていれば `at` を新しい起点にして現す（3.2・3.3）。今の `LoopRuntime::drop_finite` はこの関数へ名前を替える。

**D8 窓の知らせの面の番号の変化は、面の切り替えとして扱う（4.1〜4.5）**

- `ScopeStates::note_stage` は `StageFace`（`First`・`Same`・`Changed { left }`・`Explicit`）を返す。`\b[番号]` を受けていないスコープで、前に覚えた面の番号と知らせの番号が違うときだけ `Changed`。`Changed` のときはバルーンの `PatternState` を消す（`apply_balloon` と同じ・4.5）。
- `actor.rs` の `on_stage` は `Changed { left }` なら `LoopRuntime::on_surface_changed(scope, Balloon, left, StopCause::StageFace)` を呼んでから `refresh(at)` へ進む（4.1）。`First`・`Same`・`Explicit` は今までどおり（4.2〜4.4）。

**D9 止める・捨てる記録は 1 つの型にそろえ、段は引き金の種類で決める（5.1〜5.3）**

- 文言は既存の終わりの記録（`seriko: loop 停止（…）`・`seriko: part 停止（…）`）の型、欄は `scope`・`slot`・`animation_id`（部品は `part` を足す）。段は `talk`・`always`（取り込んだ絵の子を含む）が `debug!`、ほかが `info!`。表に無い animation（種類が分からない）は `info!`。
- 記録は animation ごとに 1 行。経路と文言は「データモデル」の表に置く。要件の番号は文言に入れない（CLAUDE.md）。

**D10 循環の判定は強連結成分で 1 度に解き、予算は走査 1 回の全体に掛ける（件 7）**

- `nesting_scc.rs` に反復の Tarjan の方法を置く（小さな積みのテストで回るよう再帰しない）。（親 → 子）の辺が循環か＝子と親が同じ成分に入るか、または自分を指す辺か。`NestReport` と `shape_issues` は `reaches` の代わりに成分の答えを引く。`reaches` と `REACHES_CALLS` は消す。
- 予算: 呼び出し 1 回に `Budget` を 1 つ作り、面を開くたびに「1 ＋出る辺の数」を引く（今の `reaches` と同じ数え方）。面と辺の数の和が予算に収まる表では、今の組ごとの走査も予算を使い切らないので、答えは今と同じ（10.2）。尽きたら `Budget` が `error!` を呼び出し 1 回につき 1 行だけ出し（10.3）、成分の決まらなかった面にかかわる組は循環として報告しない（今の「尽きた組は報告しない」と同じ向き＝描く側の祖先の確かめが循環を止める）。

**D11 1,000 行の決まりのために関数を兄弟のファイルへ出す**

- `looper.rs`（906 行）から `on_surface_changed`・`on_new_stage`（旧 `drop_finite`）・`replace_shell_table`・`replace_balloon_tables`・`forget_slot_kind` を `looper_stage.rs` へ出す。`parts.rs`（907 行）から `rebuild`・`retain_cells`（消す）・`unwrite` を `parts_walk.rs` へ出す。

**D12 「3 語のどれかか」は `LoopTrigger::is_word` だけで決める（8.1）**

- `table.rs` の `has_triggers` は `has_talk || 表の animation のどれかが is_word()` にする（`talk` は `is_word` に含まれるので `has_triggers = 表のどれかが is_word()` で同じ答え）。網羅の `match` の腕（`parts.rs` の `gate`・`looper.rs` の抽選の輪）は写しに数えない（8.3）。

## ファイル構成の計画

### 新しいファイル

```
crates/areka-seriko/src/
├── origin.rs                 # 起点の計算（純粋）と評価 1 回ぶんの時計の控え CellHistory
├── origin_tests.rs           # 区間の頭・起点の式の決定論のテスト
├── stop_log.rs               # 止める・捨てる記録（StopCause・段の選び・文言）
├── stop_log_tests.rs         # 記録の文言・欄・段のテスト（log-capture-kit）
├── looper_stage.rs           # looper の子: 面を離れる・新しい出番・表の差し替え（looper.rs から移す）
├── looper_stage_tests.rs     # 窓の閉じ・新しい出番・窓の知らせの面の番号・表の差し替えの起点のテスト
├── looper_lottery_end_tests.rs # 抽選の再生の終わりと境界の間に刻みが無い場面（一番上）
├── parts_walk.rs             # parts の子: 親が先の 1 回の走査（rebuild を置き換える）・unwrite
├── parts_walk_tests.rs       # 見えない部品を評価しない・訪れる面の数・評価の並び・起点のテスト
└── parts_head_call_tests.rs  # 部品の引き金の相の後の頭の働きのコマ（1 段目・2 段目）と部品の抽選の終わりの場面
crates/areka-emo-compose/src/
├── nesting_step.rs           # nesting の子: NestTable::edges_from と NestEdge（辺の決まりの 1 か所）
├── nesting_step_tests.rs     # 辺の種類ごとの答え・一番上へ戻る辺を渡さない
├── nesting_scc.rs            # nesting の子: 循環の組（反復の強連結成分・予算 1 つ）
└── nesting_scc_tests.rs      # 予算に収まる表の答え・尽きたときの記録 1 行・比例・小さな積み
```

### 変えるファイル

C31 のウェーブの行に載るもの:

- `crates/areka-seriko/src/looper.rs` — 移す関数を `looper_stage.rs` へ出す。`put_top_play` が末尾・止めで時計を終えたら控え（`CellHistory`）に足す。「表に無い」防御の腕と `on_tick` の部品の経路の doc（乱数の並び）を直す。抽選の発火が残りのコマを置き換えたら控えに足す。
- `crates/areka-seriko/src/parts.rs` — `rebuild`・`retain_cells`・`unwrite` を出す。`drop_transient_where` に `Transient` を足す。`close` は `KeepWords`。`Container` に前の評価の時刻 `evaluated_at` を足す。`advance` は走査（`parts_walk`）を呼び、2 段目の構える時刻に起点を渡す。`progress` が末尾・止めで時計を終えたら控えに足す。見えなくなった 3 語の再生中の時計を捨てる記録を `stop_log` へ替える。`clear` が捨てる時計を記録する。`drop_finite` を `close` の呼び口として残す（呼び手は `on_new_stage`）。
- `crates/areka-seriko/src/parts_refresh.rs` — 走査を `parts_walk` に替え、下限 `at` と起点を渡す。
- `crates/areka-seriko/src/parts_trigger.rs` — `judge_part` が構える時刻（起点）と判定の時刻を分けて受ける。鳴らした時計の鍵を評価 1 回ぶん集める（5.2 の記録のため）。
- `crates/areka-seriko/src/looper_trigger.rs` — 変えない見込み（`arm_slot` は今のまま使う）。下流の spec のために触らない。
- `crates/areka-seriko/src/trigger.rs` — 変えない見込み（`Armed::hide`・`follow`・`is_word` は今のまま使う）。
- `crates/areka-seriko/src/actor.rs` — `on_stage` が `StageFace` と新しい出番を見る。差し替えの依頼の腕が、状態を替える前に `stop_slot_kind`、`Rebased` の後に面ごとの `refresh(at)` を呼ぶ。`\s`・`\b` の経路が離れた面の番号と `StopCause` を `on_surface_changed` へ渡す。`SerikoReplace` に `at` を足す。
- `crates/areka-seriko/src/table.rs` — `has_triggers` を `is_word` で求める（8.1）。
- `crates/areka-emo-compose/src/nesting.rs` — `walk` の中身を `nesting_step.rs` へ移し、`visible_parts` は `edges_from` を呼ぶ。`reaches`・`REACHES_CALLS` を消し、`NestReport::from_world_limited` は成分の答えを引く。`#[path]` の子モジュール `nesting_step`・`nesting_scc` を足す（`looper_stage`・`parts_walk` も同じく親のファイルに `#[path]` で足す）。
- `crates/areka-emo-compose/src/plan_issues.rs` — `reaches` の代わりに成分の答えを引く。
- `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/assets.toml` の 4 行の備考。

C31 のウェーブの行に載らないもの（本 spec が触る全部）:

| ファイル | 変えること | 理由 |
|---|---|---|
| `crates/areka-seriko/src/lib.rs` | `mod origin;`・`mod stop_log;` の 2 行 | 新しいモジュール |
| `crates/areka-seriko/src/state.rs` | `note_stage` が `StageFace` を返し、面が替わったらバルーンの欄を消す。`face(scope, slot)` の読み口（`commit_pattern` の面の求め方を共有） | 4.1・4.5・5.1 の離れた面 |
| `crates/areka-seriko/src/looper_refresh.rs` | `fire_top_triggers`・`run_top_calls`・`start_top_always`・頭の `pattern.remove` が入れ物の控えに足す。作り直しの種類（一番上を進めるか）を `parts.refresh` へ渡す | 6.1 の控え・下限 |
| `crates/areka-seriko/src/calls.rs` | `CallPlays::stop` に止めた時刻 `at` を足す（呼び手の `run_calls` は時刻を持っている） | 6.1 の控え（止めで空いた欄の区間の頭） |
| `crates/areka-seriko/src/looper_calls.rs` | 一番上の `stop`・`start` が控えに足す | 6.1 |
| `crates/areka-seriko/src/parts_calls.rs` | 部品の `stop`・`start` が控えに足す | 6.1 |
| `crates/areka-emo-compose/src/lib.rs` | `NestEdge` を再輸出（1 行） | seriko が辺の種類を受ける |
| `crates/areka-emo-compose/src/pattern.rs` | `remove_cell` を足す | 9.2 |
| `crates/areka-runtime/src/frame/switch.rs` | `commit` がフレームの時刻を読み、`split(built, epoch, at)` が `SerikoReplace` に載せる。無ければ失敗の記録を出して取りやめ | 6.2 |
| `crates/areka/src/runtime_tests/frame/switch_tests.rs` | `split` の呼び方と、`commit` を通す仕掛けにフレームの時刻を置く | 6.2 の呼び口の変化 |
| `crates/areka/src/runtime_tests/frame/switch_reload_tests.rs`・`switch_finish_tests.rs` | 待ちの段から `commit` を通すテストがあればフレームの時刻を置く（実装の最初に `grep` で確かめる） | 6.2 |
| seriko のテスト: `actor_replace_tests.rs`・`actor_calls_tests.rs`・`actor_strict_tests.rs` | `SerikoReplace` に `at` を足す。差し替えの後の指令の数の期待（`refresh` の `Show` が足りうる） | 6.2 |
| seriko のテスト: `actor_event_time_tests.rs`・`parts_always_tests.rs`・`parts_calls_tests.rs`・`parts_trigger_tests.rs` | 経路を通る 11 本のうち期待値が変わるものを、理由を書いてから引き直す | 2.6 |
| seriko のテスト: `looper_replace_tests.rs` | 差し替えの後の構え直しの時刻の期待 | 6.2 |
| emo-compose のテスト: `nesting_report_tests.rs`（予算の 3 本）・`row_budget_tests.rs`（`REACHES_CALLS` の 1 本）・`walk_limits_tests.rs`（読み込みの走査の記録 1 行の検体は変えない） | `reaches` の検体を成分の検体へ書き直す | 10.2・10.4 |

### 行数の見込み（1 ファイル 1,000 行以下）

| ファイル | 今 | 見込み |
|---|---|---|
| `looper.rs` | 906 | 約 800（約 110 行を出し、控えの数行を足す） |
| `looper_stage.rs` | 新 | 約 200 |
| `parts.rs` | 907 | 約 820（約 140 行を出し、`Transient`・`evaluated_at`・記録を足す） |
| `parts_walk.rs` | 新 | 約 230 |
| `origin.rs` | 新 | 約 200 |
| `stop_log.rs` | 新 | 約 120 |
| `actor.rs` | 879 | 約 920 |
| `state.rs` | 735 | 約 775 |
| `nesting.rs` | 593 | 約 500（`walk` の中身と `reaches` を出す） |
| `nesting_step.rs` | 新 | 約 110 |
| `nesting_scc.rs` | 新 | 約 130 |
| `pattern.rs` | 371 | 約 395 |
| `switch.rs` | 720 | 約 735 |

テストは近い上限のファイル（`nesting_visible_tests.rs` 847・`looper_trigger_tests.rs` 827・`parts_tests.rs` 754）へ足さず、上の新しいテストのファイルへ置く。

## 流れ

### 部品の組み直し（刻みと出来事の直後で共通）

```mermaid
flowchart TB
    Start[部品の欄を空にする 下限を決める] --> Seed[一番上の edges_from で先を数える]
    Seed --> Known[見えると分かった部品の列 番号の昇順 と各部品の起点]
    Known --> Pop{未評価の部品が在るか}
    Pop -- 無い --> Films[動く絵の子と取り込んだ絵の子を評価]
    Pop -- 在る --> Take[番号の最も小さい部品を取り出す]
    Take --> Eval[1 段目 構えてあれば判定 呼び出し 抽選 always 置く]
    Eval --> Judge{構えていない かつ 3 語を持つ}
    Judge -- はい --> Arm[2 段目 起点で構えて今の時刻まで判定 頭のコマを置く]
    Judge -- いいえ --> Edges
    Arm --> Edges[この部品の edges_from で先を数える 起点を求める]
    Edges --> Closure[新しく分かった先と その element定義の子を推移的に列へ]
    Closure --> Pop
    Films --> Drop[見えなくなった部品の 3 語と回数つきの時計を捨てる 記録]
    Drop --> Done[前の評価の時刻を入れ物に残す]
```

- 一番上の `edges_from` を数えるときは一番上の欄を読む。部品の `edges_from` は、その部品の評価を終えた欄を読む。
- 列に入る時に ① の子を推移的に入れる（D2）。起点は列に入った時に求め、取り出す前に別の辺で届けば早い方へ替える（D5）。
- テストのビルド（`#[cfg(test)]`）では、終わりに「見えると分かった部品の集合 ＝ 終えた欄の `visible_parts`」を確かめる（D3）。

### 窓の知らせ（`SerikoMsg::Stage`）

```mermaid
sequenceDiagram
    participant Present as 表示の層
    participant Actor as actor on_stage
    participant State as ScopeStates
    participant Loop as LoopRuntime
    Present->>Actor: Stage note at
    alt 世代が進んだ
        Actor->>Present: StageAck
        Actor->>Loop: on_new_stage scope
        Note over Loop: 一番上の Armed を隠す 部品は close KeepWords
    end
    Actor->>State: note_stage note
    State-->>Actor: StageFace
    alt Changed left
        Actor->>Loop: on_surface_changed scope Balloon left StageFace
        Note over Loop: 再生ごとに停止の記録 再生と引き金の状態を捨てる
    end
    Actor->>Loop: refresh scope Balloon at
    Loop-->>Actor: ShowBalloon または無し
```

### 表の差し替え

```mermaid
sequenceDiagram
    participant Switch as switch commit
    participant Actor as actor Replace の腕
    participant Loop as LoopRuntime
    participant State as ScopeStates
    Switch->>Switch: at はこのフレームの時刻
    Switch->>Actor: SerikoReplace with at
    Actor->>Loop: stop_slot_kind slot states
    Note over Loop: 古い表と今の面で 再生と部品の時計ごとに停止の記録 捨てる
    Actor->>State: rebase と戻り先
    Actor->>Loop: replace table
    Actor->>Actor: Rebased を出す
    loop 合図に載せた面ごと
        Actor->>Loop: on_surface_shown と refresh scope slot at
        Loop-->>Actor: Show または無し
    end
```

## 要件の対応表

| 要件 | 要旨 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 抽選の再生中かは刻みの時刻で測る | 今の `on_tick`・`advance`（変えない） | — | — |
| 1.2 | 終わりと境界の間に刻みが無い場面を固定 | テスト（`looper_lottery_end_tests.rs`・`parts_head_call_tests.rs`） | — | — |
| 1.3 | 境界の時刻で測る形は採らない | 今のコード（変えない）・§8 | — | — |
| 1.4 | 既存の期待値と乱数の回数を変えない | テスト | — | — |
| 1.5 | §8 と `random` の行の 1 文 | 記録 | — | — |
| 2.1 | 見える部品だけを評価 | `parts_walk` | `edges_from` | 組み直し |
| 2.2 | 置き換えられた先を評価しない | `parts_walk`（B1） | `edges_from` | 組み直し |
| 2.3 | 乱数の並びを 1 つに決めて §8 へ | `parts_walk`（O2）・記録 | — | 組み直し |
| 2.4 | 見えると決まった部品だけが 3 語を受ける | `parts_walk`（2 段目は走査が見つけた部品だけ） | — | 組み直し |
| 2.5 | 見えない部品の検体で赤を確かめて固定 | `parts_walk_tests.rs` | — | — |
| 2.6 | 変わる期待値は理由を書いてから引き直す | テスト（11 本） | — | — |
| 2.7 | 見えない間も抽選と終わりなしの `always` の時計を捨てない | `drop_transient_where`（変えない決まり） | — | — |
| 3.1 | 窓が閉じても部品の 3 語を捨てない | `parts::close`（`KeepWords`） | `Transient` | — |
| 3.2 | 新しい出番＝閉じて開いた（一番上も） | `LoopRuntime::on_new_stage`・`actor::on_stage` | `Armed::hide`・`follow` | 窓の知らせ |
| 3.3 | 閉じている間は始めず、開いた時刻が起点 | 今の `Armed` の決まり（変えない） | — | 窓の知らせ |
| 3.4 | 回数つきと取り込んだ絵の子は今どおり捨てる | `drop_transient_where` | `Transient` | — |
| 3.5 | 乱数の並びを変えない | テスト | — | — |
| 3.6 | 一番上と部品の一致を固定 | `looper_stage_tests.rs` | — | — |
| 4.1 | 知らせの面の番号の変化は面の切り替え | `ScopeStates::note_stage`・`actor::on_stage` | `StageFace`・`on_surface_changed` | 窓の知らせ |
| 4.2 | 同じ番号は構え直さない | `note_stage`（`Same`） | `StageFace` | 窓の知らせ |
| 4.3 | `\b[番号]` を受けたスコープは知らせで構え直さない | `note_stage`（`Explicit`） | `StageFace` | 窓の知らせ |
| 4.4 | 初めての知らせは今どおり | `note_stage`（`First`） | `StageFace` | 窓の知らせ |
| 4.5 | 前の面のコマと部品の欄を残さない | `note_stage`（バルーンの欄を消す） | — | 窓の知らせ |
| 4.6 | 3 つの場面のテスト | `looper_stage_tests.rs`・`state_stage_tests.rs` へは足さない（新しいファイル） | — | — |
| 5.1 | 面を離れた一番上の再生ごとに記録 | `stop_log`・`looper_stage::on_surface_changed` | `StopCause` | 窓の知らせ |
| 5.2 | 鳴らしたのに絵に出ないまま捨てた記録 | `stop_log`・`parts::drop_unseen_transient` | `StopCause` | 組み直し |
| 5.3 | 記録の無い停止の経路を残さない | `stop_log`・`looper_stage`（差し替え）・`on_tick` の防御の腕・`parts::clear`・`drop_transient_where` | `StopCause` | 表の差し替え |
| 5.4 | 記録をテストで固定 | `stop_log_tests.rs`・`looper_stage_tests.rs` | — | — |
| 6.1 | 後から見えた部品の起点 | `origin`・`parts_walk`・`Container::evaluated_at` | `held_since`・`CellHistory` | 組み直し |
| 6.2 | 表の差し替えの起点を依頼で運ぶ | `switch.rs`・`SerikoReplace.at`・`actor` の差し替えの腕 | `split`・`refresh` | 表の差し替え |
| 6.3 | 正確に求められない項の記録 | 記録（該当なし＝全部の項を正確に求める。D5・D6） | — | — |
| 6.4 | 遅れた刻みでも同じ開始の時刻 | `parts_walk_tests.rs`・`looper_stage_tests.rs` | — | — |
| 7.1 | `\b[番号]` で別の番号へ | `looper_stage_tests.rs` | — | — |
| 7.2 | `\b[番号]` で同じ番号 | `looper_stage_tests.rs` | — | — |
| 7.3 | 部品の頭の働きのコマ（1 段目・2 段目） | `parts_head_call_tests.rs` | — | — |
| 7.4 | テストを足すだけ | — | — | — |
| 8.1 | 3 語の述語は 1 つ | `table.rs` | `is_word` | — |
| 8.2 | 振る舞いを変えない | 既存のテスト | — | — |
| 8.3 | 網羅の `match` は対象外 | — | — | — |
| 9.1 | 訪れる面の数を見える部品の数に比例 | `parts_walk` | `edges_from` | 組み直し |
| 9.2 | 欄 1 つを外すのにほかを写さない | `PatternState::remove_cell`・`unwrite` | `remove_cell` | — |
| 9.3 | 乱数・時計・欄の中身を変えない（2 の後を基準） | テスト | — | — |
| 9.4 | 鎖と扇で比例を固定 | `parts_walk_tests.rs` | — | — |
| 10.1 | 循環の判定を面と辺の数に比例 | `nesting_scc` | `cycle_classes` | — |
| 10.2 | 予算に収まる表の答えと並びを変えない | `nesting_scc`・`NestReport`・`shape_issues` | — | — |
| 10.3 | 尽きたら `error!` を 1 度 | `nesting_scc`（`Budget`） | — | — |
| 10.4 | 長い鎖と比例のテスト | `nesting_scc_tests.rs` | — | — |
| 10.5 | 本 spec の中で扱う | 本設計 | — | — |
| 11.1 | §8 に項目ごとに 1 行 | 記録 | — | — |
| 11.2 | 3 語の行の備考 | 記録 | — | — |
| 11.3 | `random` の行の備考 | 記録 | — | — |
| 11.4 | 完了 spec の決めを改めたら §8 に書く | 記録（`seriko-trigger-intervals` の部品の後始末・`audit-seriko` の並び） | — | — |
| 11.5 | 作業文書の番号を書かない | 記録・コードの記録の文言 | — | — |

## 部品と口

### 部品の一覧

| 部品 | 層 | 役目 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| `NestTable::edges_from`（`nesting_step.rs`） | emo-compose | 面 1 つの辺の先を種類つきで渡す | 2.1, 9.1 | `PatternState`（P0） | Service |
| `PatternState::remove_cell`（`pattern.rs`） | emo-compose | 欄 1 つを外す | 9.2 | — | Service |
| 循環の組（`nesting_scc.rs`） | emo-compose | 強連結成分で循環を 1 度に解く | 10.1〜10.4 | `Budget`（P0） | Service |
| 部品の走査（`parts_walk.rs`） | seriko | 親が先の 1 回の走査・評価・起点 | 2.1〜2.5, 6.1, 9.1, 9.3 | `edges_from`（P0）・`origin`（P0） | Service, State |
| 起点（`origin.rs`） | seriko | 区間の頭と起点の式・時計の控え | 6.1, 6.4 | `timeline`（P0） | Service, State |
| 停止の記録（`stop_log.rs`） | seriko | 止める・捨てる記録の文言と段 | 5.1〜5.4 | `table`（P1） | Service |
| 面を離れる・表の差し替え（`looper_stage.rs`） | seriko | 一番上の再生と引き金の状態を捨てる・新しい出番 | 3.2, 4.1, 5.1, 5.3, 6.2 | `stop_log`（P0）・`PartClocks`（P0） | Service, State |
| 3 語の後始末（`parts.rs`） | seriko | 窓の閉じ・隠す・見えなくなったの捨て方 | 3.1, 3.4, 2.7, 5.2, 5.3 | `stop_log`（P1） | State |
| 窓の知らせの面（`state.rs`・`actor.rs`） | seriko | 面の番号の変化の検出と切り替えの扱い | 4.1〜4.5 | `looper_stage`（P0） | Event, State |
| 差し替えの時刻（`switch.rs`・`actor.rs`） | runtime・seriko | 依頼に時刻を載せ、その時刻で面に入る | 6.2 | `resolve_frame_now`（P0） | Event |
| 3 語の述語（`table.rs`） | seriko | `has_triggers` を `is_word` で | 8.1, 8.2 | `trigger`（P2） | — |

### emo-compose

#### NestTable::edges_from（`nesting_step.rs`）

| 欄 | 中身 |
|---|---|
| 役目 | 面 1 つから出る辺（①〜③）の先を、辺の種類と一緒に呼び手へ渡す。辺の決まりの唯一の置き場 |
| 要件 | 2.1, 2.2, 9.1 |

**責務と制約**
- `nesting.rs` の今の `walk` と同じ決まり（① element定義の子・② 有効な着せ替えの描くコマでその段の欄にコマが無いもの・②' `always` の経過 0 の先でその段の欄が「載っていない」もの・③ その段の欄のコマのうち描画メソッドが動き、`bind+random` なら有効なもの・先は `enterable` の門を通るものだけ）。
- 一番上（`top`）へ戻る辺は渡さない。重なりの除去（訪れた印）は呼び手が持つ。
- `nesting.rs` の子のモジュールに置き、私的な欄（`surfaces`・`enterable`）を読む。

##### サービスの口
```rust
/// 面 1 つから出る辺の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NestEdge {
    /// ① element定義の子。
    Element,
    /// ② 有効な着せ替えの手順の描くコマの先（その段の欄にその animation のコマが無い）。
    Bind { animation: u32 },
    /// ②' `always` の経過 0 の先（その段の欄が「載っていない」）。
    AlwaysRest { animation: u32 },
    /// ③ その段の欄のコマの先。
    Frame { animation: u32 },
}

impl NestTable {
    /// `surface` から出る辺の先を `visit(先, 辺)` へ渡す（`surface == top` なら一番上の欄を、
    /// それ以外は部品 `surface` の欄を読む）。`top` へ戻る辺は渡さない。
    pub fn edges_from(
        &self,
        surface: u32,
        top: u32,
        binds: &BindSet,
        pattern: &PatternState,
        visit: impl FnMut(u32, NestEdge),
    );
}
```
- 事前条件: なし（表に無い面は ③ だけを見る＝今の `walk` と同じ）。
- 事後条件: 渡す順は ① → ② → ②' → ③（今の `walk` と同じ）。同じ先を何度渡してもよい。
- 不変条件: `visible_parts` は `edges_from` と訪れた印だけで書かれる（辺の決まりの写しを持たない）。

#### PatternState::remove_cell（`pattern.rs`）

```rust
impl PatternState {
    /// 欄 1 つを「載っていない」へ戻す（`part` が `None` なら一番上の欄。動く絵の子と取り込んだ絵の子は
    /// animation 0 だけを持つ）。載っていなければ何もしない。空になった部品の内側の表は残さない。
    pub fn remove_cell(&mut self, part: Option<PartKey>, animation_id: u32);
}
```
- 不変条件: 「空の内側の表は持たない」（`Eq` の安定）を保つ。`cell` と同じ鍵の形で、`cell(part, id) == Cell::Rest` が事後条件。

#### 循環の組（`nesting_scc.rs`）

| 欄 | 中身 |
|---|---|
| 役目 | `nest_edges` の強連結成分を反復で 1 度に求め、（親 → 子）の辺が循環かを引く |
| 要件 | 10.1, 10.2, 10.3, 10.4 |

**責務と制約**
- 反復の Tarjan の方法（明示の積み）。再帰しない（`walk_limits_tests.rs` の 256 KiB の積みで回る）。
- 根は `edges` の鍵の昇順に取る（決定論）。表に鍵の無い先（無い面）は出る辺の無い面として扱う。
- 予算: 呼び出し 1 回に `Budget::with_records(limit, Records::Emit)` を 1 つ。面を開くたびに `budget.enter(出る辺の数, "cycles", 根)`。断られたら走査を打ち切り、成分の決まっていない面を「未決」にする。`error!` は `Budget` が呼び出し 1 回につき 1 行だけ出す。

##### サービスの口
```rust
/// 循環の判定の表（面 → 成分の番号。未決の面は載らない）。
pub(crate) struct CycleClasses { /* 面 → 成分 */ }

/// `edges` の強連結成分を求める（`limit` は呼び出し 1 回の予算・本番は `VISIT_BUDGET`）。
pub(crate) fn cycle_classes(edges: &BTreeMap<u32, Vec<u32>>, limit: usize) -> CycleClasses;

impl CycleClasses {
    /// （親 `parent` → 子 `child`）の辺が循環か: 子と親が同じ成分か `child == parent`。どちらかが未決なら偽。
    pub(crate) fn closes(&self, parent: u32, child: u32) -> bool;
}
```
- 事後条件: 面と辺の数の和が `limit` 以下なら、`closes` は「子から辺をたどって親へ着けるか」と同じ答え（今の `reaches` の予算に収まる答え）。
- `NestReport::from_world_limited` と `shape_issues_limited` は、今の輪の形と並びのまま、`cycles` の覚え（`HashMap`）の代わりに `closes(親, 子)` を引く。

### seriko

#### 部品の走査（`parts_walk.rs`）

| 欄 | 中身 |
|---|---|
| 役目 | 部品の欄を、親が先の 1 回の走査で作り直す（刻み `advance` と出来事の直後 `refresh` で共通） |
| 要件 | 2.1, 2.2, 2.3, 2.4, 2.5, 6.1, 9.1, 9.3, 9.4 |

**責務と制約**
- 今の `rebuild` を置き換える。部品の欄を空にし（`clear_parts`）、一番上の `edges_from` から始め、D2 の並びで部品を 1 つずつ評価する。
- 評価は呼び手の閉包に頼む（今の `Phase::Evaluate`・`Phase::Trigger` の閉包をそのまま使う）。B1: 新しく見えた部品（構えていない・3 語を持つ・表に 3 語が在る）は、その部品の 1 段目の直後に 2 段目を受ける。
- 辺の先が分かったら起点（D5）を求め、列に入れる。起点を 2 段目へ渡す。
- 子（動く絵・取り込んだ絵）は今と同じく部品の走査の後に評価する（見える部品を増やさない）。
- 終わったとき `visible` は見える部品（昇順）、`films`・`imports` は見える子。テストのビルドでは `visible` と終えた欄の `visible_parts` の一致を確かめる。
- 訪れた面の数（`edges_from` を呼んだ回数）はテストのビルドで数える（9.4）。

##### サービスの口
```rust
/// 部品 1 つの評価の段（今の `Phase`）。
pub(super) enum Phase { Evaluate, Trigger { origin: TimePoint } }

/// 起点の材料（走査の外から渡す）。
pub(super) struct OriginInputs<'a> {
    /// 下限（刻みは入れ物の前の評価の時刻、無ければ今の時刻。出来事は出来事の時刻）。
    pub floor: TimePoint,
    /// 評価の時刻（刻みは `now`・出来事は `now`＝置く絵の時刻）。
    pub now: TimePoint,
    /// 一番上の欄の時計（animation の番号 → 時計）と、この評価で終えた・置き換えた一番上の時計。
    pub top: &'a dyn CellClocks,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn rebuild(
    table: &AnimationTable,
    surface_id: u32,
    binds: &BindSet,
    pattern: &mut PatternState,
    scratch: &mut WalkScratch,
    origin: OriginInputs<'_>,
    part_clocks: &dyn CellClocks,
    step: impl FnMut(Phase, PartKey, &mut PatternState) -> bool,
);

/// 部品 `part` の animation `id` の欄を「載っていない」へ戻す（`remove_cell`・ほかの欄を写さない）。
pub(super) fn unwrite(pattern: &mut PatternState, part: PartKey, id: u32);
```
- `WalkScratch` は今の `PartClocks` の作業用の列（`visible`・`films`・`imports`・`evaluated`）と、見えると分かった未評価の列（番号の昇順に取り出せる集合）・起点の表をまとめた使い回しの入れ物。
- `CellClocks` は「段と animation の番号 → 今の時計・この評価の控え」を引く口（`origin.rs`）。部品の側は `Container` の時計と控え、一番上の側は `playback` と控えが実装する。

**実装の注意**
- `refresh` の 1 段目は今どおり、2 段目で鳴る部品の働きのコマを `at` で止める（`judged_late`）。B1 でも部品 1 つの中の順（1 段目 → 2 段目）は今と同じ。
- `shift`（`move` の結果）を合わせる `CallOutcome::then` は、同じ時刻の `move` が 2 つの部品に在ると、評価の順で勝ち負けが決まる。評価の順が今と変わるのは D2 の場面だけで、測った既存のテストでは 0 本。

#### 起点（`origin.rs`）

| 欄 | 中身 |
|---|---|
| 役目 | 辺を決める欄が辺を成り立たせる見え方を続けている区間の頭を求め、起点の式を当てる。評価 1 回ぶんの時計の控えを持つ |
| 要件 | 6.1, 6.4 |

**責務と制約**
- 純粋な関数（時刻・コマの表・時計だけに依る）。時計は読まない。
- 欄の見え方は `pattern.cell` が読むものと同じ 3 つ（載っていない・コマ（描くコマの番号）・消えている）。抽選・3 語・呼ばれた再生は [`frame_at`]・[`visible_frame`] と同じ規則、`always` は [`always_visible`] と「経過 0 と同じなら載せない」の規則で、時刻ごとの見え方を決める。
- 後ろへたどる順: 今の時計のコマの境目（`always` は周の境目を含む）→ 時計の開始の時刻 → この評価で置き換えた・終えた前の時計（控え）の境目 → その開始の時刻。どこかで辺の述語が偽になれば、その直後の境目が区間の頭。控えの外まで真なら「分からない」。

##### サービスの口
```rust
/// 欄 1 つの時刻ごとの見え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellView { Rest, Frame(usize), Blank }

/// 欄 1 つの時計（起点の材料）。
#[derive(Debug, Clone, Copy)]
pub(crate) enum CellClock {
    /// 再生（抽選・3 語・呼ばれた再生）。
    Play { started_at: TimePoint },
    /// `always`（周期・回数は表から引く）。
    Always { started_at: TimePoint },
    /// 末尾で保っている（時刻を持たない）。
    Holding { frame_index: usize },
}

/// この評価で終えた・置き換えた時計の控え 1 件。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Replaced {
    pub level: Option<PartKey>,
    pub animation: u32,
    /// 前の時計（無かったなら `None`＝前の見え方は `prior_view`）。
    pub prior: Option<CellClock>,
    /// 時計が無かったときの、前の見え方（末尾で保っていたコマなど）。
    pub prior_view: CellView,
    /// 終えた・置き換えた時刻。
    pub at: TimePoint,
}

/// 評価 1 回ぶんの控え（使い回す・評価の頭で空にする）。
#[derive(Default)]
pub(crate) struct CellHistory { /* Vec<Replaced> */ }

/// 区間の頭（`None`＝控えの外まで成り立ち続けている）。
pub(crate) fn held_since(
    anim: &LoopAnimation,
    now_clock: Option<CellClock>,
    history: &CellHistory,
    level: Option<PartKey>,
    now: TimePoint,
    holds: impl Fn(CellView) -> bool,
) -> Option<TimePoint>;

/// 起点の式: max(下限, 親の起点, 区間の頭)。
pub(crate) fn origin_of(floor: TimePoint, parent: Option<TimePoint>, held: Option<TimePoint>) -> TimePoint;
```
- 辺ごとの述語（`parts_walk.rs` が渡す）: ② は「コマでない」（`Rest`・`Blank`）、②' は `Rest`、③ は `Frame(d)` で、そのコマが指す面が先と同じで描画メソッドが動くもの（`bind+random` の門は時刻に依らないので外で見る）。① は区間の頭を求めない。
- 控えに足す所の決まり: 一番上か部品の欄の時計を終える・置き換える・外す所は、例外なく全部足す（足さない所を作らない）。今のコードの所:

| ファイル | 所 |
|---|---|
| `parts.rs` | `progress`（末尾に着いた・負の番号で止まった）・部品の抽選の発火（残りのコマを置き換える）・`Gate::Off` で時計を外す所・`close` が捨てる回数つきの `always`（②' の辺が新しく成り立ちうる） |
| `parts_trigger.rs` | `fire_part_triggers`（前の再生を置き換える） |
| `parts_calls.rs` | `PartPlays::start`・`PartPlays::stop` |
| `looper.rs` | `put_top_play`（末尾・止め）・一番上の抽選の発火・着せ替えが外れて時計を外す所（`dropped_by_bind`）・「表に無い」防御の腕 |
| `looper_refresh.rs` | `fire_top_triggers`・`run_top_calls`（2 か所）・`start_top_always`・頭の `pattern.remove` |
| `looper_calls.rs` | 一番上の呼び出しの `start`・`stop` |

- 控えの持ち方: 控えは入れ物（スコープ×面の種類）ごとに持つ（`Replaced` は入れ物を持たず、入れ物の控えに入る）。`on_tick` では `staged` の要素 1 つに控え 1 つを置き、一番上の 3 つの輪（引き金・呼び出し・抽選）で足し、その入れ物の `parts.advance` が読み終えるまで保つ。出来事の直後の `refresh` も同じ形で `parts.refresh` が読み終えるまで保つ。

#### 停止の記録（`stop_log.rs`）

| 欄 | 中身 |
|---|---|
| 役目 | 再生を止める・捨てる記録を 1 つの型で出す |
| 要件 | 5.1, 5.2, 5.3, 5.4 |

##### サービスの口
```rust
/// 止めた・捨てた理由（文言を決める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StopCause {
    /// 面の切り替え（`\s[番号]`・`\b[番号]`）。
    SurfaceChanged,
    /// 面を隠した（`\s[-1]`・`\b[-1]`）。
    Hidden,
    /// 窓の知らせでバルーンの面の番号が替わった。
    StageFace,
    /// シェル・バルーンの表の差し替え。
    TableReplaced,
    /// 表に無い animation の再生を外した（防御）。
    NotInTable,
    /// 部品が見えなくなった。
    Unseen,
}

/// 一番上の再生 1 本を止めた記録（`trigger` が `None` なら種類が分からない＝`info!`）。
pub(crate) fn log_top_stop(cause: StopCause, scope: &ActorKey, slot: Slot, animation_id: u32, trigger: Option<&LoopTrigger>);

/// 部品の再生 1 本を止めた記録。
pub(crate) fn log_part_stop(cause: StopCause, scope: &ActorKey, slot: Slot, part: PartKey, animation_id: u32, trigger: &LoopTrigger);

/// 部品の 3 語の再生を、鳴らしたのと同じ評価のうちに絵に出さず捨てた記録（`talk` は `debug!`・ほかは `info!`）。
pub(crate) fn log_part_unshown(scope: &ActorKey, slot: Slot, part: PartKey, animation_id: u32, trigger: &LoopTrigger);
```
- 段: `talk`・`always` は `debug!`、ほかは `info!`（`log_play_end!` の段の選び方を広げた形。`log_play_end!` 自身は今の呼び手のまま使う）。

#### 面を離れる・新しい出番・表の差し替え（`looper_stage.rs`）

| 欄 | 中身 |
|---|---|
| 役目 | 一番上の再生と引き金の状態を捨てる経路と、新しい出番の扱いを 1 つのファイルに集める |
| 要件 | 3.2, 4.1, 5.1, 5.3, 6.2 |

##### サービスの口
```rust
impl LoopRuntime {
    /// 面を離れた（切り替え・隠す・窓の知らせの面の変化）: 離れた面 `left` の表で再生ごとに停止を記録し、
    /// 再生・引き金の状態・負の番号の記録を捨てる。部品の時計は捨てない（次の評価が見えなくなった物を捨てる）。
    pub(crate) fn on_surface_changed(&mut self, scope: &ActorKey, slot: Slot, left: u32, cause: StopCause);

    /// 窓の新しい出番: 一番上の引き金の状態を隠し、部品は窓が閉じたのと同じ（回数つきと取り込んだ絵の子の
    /// 時計を捨て、3 語の時計は残し、引き金の状態を隠す）。
    pub(crate) fn on_new_stage(&mut self, scope: &ActorKey);

    /// 表の差し替えの前段: `slot` 種の全スコープの一番上の再生と部品の時計を、今の表と `states` の今の面で
    /// 記録してから捨てる。引き金の状態と負の番号の記録も捨てる。
    pub(crate) fn stop_slot_kind(&mut self, slot: Slot, states: &ScopeStates);

    /// 表を入れ替え、「どれかの表に `talk` が在るか」を組み直す（門が閉から開へ替わったら真）。
    pub(crate) fn replace_shell_table(&mut self, table: AnimationTable) -> bool;
    pub(crate) fn replace_balloon_tables(&mut self, tables: BTreeMap<ActorKey, AnimationTable>) -> bool;
}
```
- `on_tick` の「表に無い」防御の腕は `log_top_stop(StopCause::NotInTable, .., None)` を出す。

#### 3 語の後始末（`parts.rs`）

**状態の扱い**
- `drop_transient_where(clocks, table, scope, slot, which: Transient, drop)`: `Transient::All` は今と同じ 3 種類を捨てる。`Transient::KeepWords` は 3 語の時計を残す。
- 捨てる時計のうち再生中の 3 語は `log_part_stop(cause, ..)`、末尾で保っていた 3 語・回数つきの `always`・取り込んだ絵の子は今の `debug!` の行のまま（どれも animation ごとに 1 行）。
- `drop_unseen_transient` は、この評価で鳴らした 3 語の時計の鍵（`fire_part_triggers` と `judge_part` が集める）を受け、捨てる時計がその中に在れば `log_part_unshown` を足す。B1 の走査では「評価した部品＝見える部品」なので、この経路は走査の形が崩れたときだけ通る（防御の記録）。
- `PartClocks::clear(slot, ..)`（表の差し替え）は捨てる再生中の時計ごとに `log_part_stop(TableReplaced, ..)` を出す（呼ぶのは `stop_slot_kind`・古い表を読む）。
- `Container` に `evaluated_at: Option<TimePoint>` を足す（刻みの終わりに `now`、面に入る・表の差し替えの作り直しの終わりにその `at`。一番上の再生を進めない作り直しでは進めない＝D5）。

#### 窓の知らせの面（`state.rs`・`actor.rs`）

##### イベントの契約
- 受ける: `SerikoMsg::Stage { note: StageNote::Balloon { scope, open, face, generation }, at }`。
- `ScopeStates::note_stage(&mut self, note) -> StageFace`:

| 返す値 | 条件 | 状態の変化 |
|---|---|---|
| `Explicit` | スコープが `\b[番号]` を受けている（`balloon` に載る） | 窓を覚える（今どおり） |
| `First` | 前に覚えた窓が無い | 窓を覚える |
| `Same` | 前に覚えた面の番号と同じ | 窓を覚える |
| `Changed { left }` | 前に覚えた面の番号 `left` と違う | 窓を覚え、バルーンの `PatternState` を消す |

- 順序: 新しい出番（`on_new_stage`）→ `note_stage` → `Changed` なら `on_surface_changed(.., left, StageFace)` → `refresh(at)`。

#### 差し替えの時刻（`switch.rs`・`actor.rs`）

##### イベントの契約
- 送る: `SerikoReplace::Shell { epoch, at, .. }`・`SerikoReplace::Balloon { epoch, at, balloon_tables }`。`at` は `commit` を走らせたフレームの時刻（`resolve_frame_now(None, world)`）。
- 受ける（seriko の殻）: 順に、`stop_slot_kind(slot, &states)`（古い表と今の面）→ 定義とスコープの状態（`rebase_*`・戻り先）→ 表の入れ替え（`replace_*`）→ `Rebased` → 合図に載せた面ごとに `on_surface_shown` と `refresh(scope, slot, at, states)` → 返った指令 → ずれ。
- 順序の保証: `Rebased` は面ごとの `Show`／`ShowBalloon` より先（同じ受け口の FIFO）。
- `Debug` は `epoch` と `at` を出す。

## データモデル

### 変わる型

| 型 | 置き場 | 変化 |
|---|---|---|
| `SerikoReplace` | `actor.rs` | 両方の腕に `at: TimePoint` |
| `CallPlays::stop` | `calls.rs` | `fn stop(&mut self, animation: u32, always: bool, at: TimePoint)` |
| `Container` | `parts.rs` | `evaluated_at: Option<TimePoint>` |
| `PartClocks` の作業用の列 | `parts.rs` | `WalkScratch` へまとめる |
| `ScopeStates::note_stage` | `state.rs` | 戻り値 `StageFace` |
| `NestEdge`・`CycleClasses` | emo-compose | 新しい型 |
| `CellView`・`CellClock`・`Replaced`・`CellHistory`・`StopCause` | seriko | 新しい型 |

### 記録の文言（D9）

| 経路 | 文言 | 欄 | 段 |
|---|---|---|---|
| 一番上・面の切り替え | `seriko: loop 停止（面の切り替えで捨てた）` | scope・slot・animation_id | `talk`・`always` は debug、ほかは info |
| 一番上・隠す | `seriko: loop 停止（面を隠して捨てた）` | 同上 | 同上 |
| 一番上・窓の知らせの面の変化 | `seriko: loop 停止（窓の知らせで面が替わって捨てた）` | 同上 | 同上 |
| 一番上・表の差し替え | `seriko: loop 停止（表の差し替えで捨てた）` | 同上 | 同上 |
| 一番上・表に無い | `seriko: loop 停止（表に無い animation の再生を外した）` | 同上 | info |
| 部品・表の差し替え | `seriko: part 停止（表の差し替えで捨てた）` | scope・slot・part・animation_id | `talk`・`always` は debug、ほかは info |
| 部品・見えなくなった（3 語の再生中） | `seriko: part 停止（見えなくなって捨てた）` | 同上 | `talk` は debug、ほかは info |
| 部品・隠す（3 語の再生中） | `seriko: part 停止（面を隠して捨てた）` | 同上 | 同上 |
| 部品・鳴らして絵に出さず捨てた | `seriko: part 鳴らした再生を絵に出さずに捨てた` | 同上 | 同上 |

既存の行（`末尾残留`・`停止（負 surface でベース復帰…）`・回数つき・取り込んだ絵の子・末尾で保っていた 3 語の `debug!`）は変えない。

## 誤りの扱い

- 差し替えの相でフレームの時刻が無い: `error!(event = "skin_switch_failed", stage = "seriko", reason = "no_frame_time", epoch, ?kind, to)` を出し、置き場の荷物を取り戻して差し替えを取りやめる（ほかの `commit` の失敗と同じ形）。
- 循環の判定の予算が尽きた: `Budget` が `error!` を呼び出し 1 回につき 1 行（walk の名 `"cycles"`・根の番号）。成分の決まらなかった組は循環として報告しない。
- 表に無い animation の再生（防御）: `info!` の停止の記録を出して外す（今は黙って外す）。
- 走査の形が崩れて、鳴らした 3 語の再生を同じ評価のうちに捨てた: `log_part_unshown` を出す（黙って捨てない）。
- 新しい `panic!` は作らない。`#[cfg(test)]` の `assert_eq!`（走査の集合と `visible_parts` の一致）だけが本番に入らない検査。

## テストの方針

### 単体（純粋な関数・型）

- `origin_tests.rs`: `held_since` を辺の述語 3 つ × 時計 3 種（再生・`always`・保っている）× 控えの有無で。`always` の周の境目をまたぐ区間、`-1` で止まった後の空の欄、末尾に着いた直後の保っているコマ、控えの外まで成り立つ（`None`）。`origin_of` の max。
- `nesting_step_tests.rs`: 各辺の種類（①・②・②'・③）が正しい `NestEdge` で渡ること、一番上へ戻る辺を渡さないこと、`visible_parts` を `edges_from` だけで組んだ答えが既存の 3 つの検体（`nesting_visible_tests.rs` の檻の形）と同じこと。
- `pattern.rs` の兄弟の新しいテスト: `remove_cell` が 4 種類の欄を外し、空の内側の表を残さない（`Eq` が「入れて外した」と「何もしない」で等しい）。
- `nesting_scc_tests.rs`: 自分を指す辺・2 面の輪・輪の外の面・無い先・予算に収まる表で今の `reaches` の答えと同じ（全部の組で突き合わせ）・予算が尽きたら `error!` 1 行で未決の組は偽・成分の計算で開いた面の数が面の数と同じ（10.4）・鎖の長さ 10,000 の輪が 256 KiB の積みで回る。

### 結合（seriko の刻みと出来事）

- 2.5: 外側のコマで見えない部品に `random` と `always` が在る検体（一番上の着せ替えのコマが pattern0 の先を置き換える）。乱数を引かず（`counting_rng` の数）、`always` の時計が生まれない（`PartClocks::clock`）。直す前のコードで赤になることを確かめてから入れる。
- 2.6: 経路を通る 11 本（`actor_event_time_tests.rs` の 4 本・`parts_always_tests.rs` の 5 本・`parts_calls_tests.rs` の 1 本・`parts_trigger_tests.rs` の 1 本）を回し、期待値が変わるものだけ、テストごとに理由（例: 見えない部品の `always` の時計が見えた時刻に生まれるようになった）をタスクの記録に書いてから引き直す。
- 2.3・9.3: 親より番号の小さい子が ③ の先として見える検体で、抽選の乱数の消費の順が D2 の並びになる。element定義だけの入れ子では今と同じ順。
- 9.4: 鎖（部品が部品を ③ で見せる深さ 64・1,000）と扇（一番上に 1,000 の子）で、`edges_from` を呼んだ回数が見える部品の数＋1 と同じ。
- 3.6: 同じ pattern定義（`periodic,2`・`runonce`・末尾で止まらない animation）を一番上とバルーンの部品に書き、窓を閉じて開いた後のコマと `periodic` の開始の時刻が一致する。閉じている間に `runonce` の再生が末尾に着き、開いた後に末尾のコマが出る。新しい出番の知らせだけ（閉じた知らせなし）でも同じ。
- 4.6: 窓の知らせで面の番号が変わる（前の面のコマが残らない・`runonce` が知らせの時刻で鳴る・一番上の `always` が頭から）・同じ番号（構え直さない）・`\b[番号]` を受けた後（構え直さない）。
- 5.4: 面の切り替え・隠す・窓の知らせの面の変化・表の差し替え（一番上と部品）・表に無い防御の腕・見えなくなった 3 語の再生のそれぞれで、文言・欄・段を `log-capture-kit` で拾う。`talk` と `always` が `debug!` に留まること。
- 6.4: 同じ出来事列を、刻みを遅らせない列（16 ms ごと）と遅らせた列（1 回 250 ms 空ける）で流し、後から見えた部品（③ のコマの始まり・② の止まり・②' の周の頭・親が後から見えた ① の子）の `runonce` の開始の時刻と `periodic` の周の起点が同じ。部品が見え始めた後・次の刻みの前に合図の `catch_up` を挟む列と、着せ替えが外れて一番上の欄が空く列でも同じ。表の差し替え: 依頼の時刻と最初の刻みの間を空けても `runonce` の開始の時刻が依頼の時刻。
- 7.1・7.2: `\b[番号]` で別の番号へ替える（その時刻で `runonce`・`periodic` の起点）・同じ番号を指し直す（構え直さない）。
- 7.3: 部品の `periodic` の頭が働きのコマ（`start`）で、構えてあった部品（1 段目）と新しく見えた部品（2 段目）のそれぞれで、同じ刻みに頭の働きのコマが当たる。
- 1.2: 一番上と部品のそれぞれで、抽選の再生が境界の前に終わり、終わりと境界の間に刻みが無い列で、境界を跨いだ刻みに乱数を 1 回引く。

### 差し替えの相（`crates/areka`）

- `switch_tests.rs`: `commit` が `SerikoReplace` にフレームの時刻を載せる。フレームの時刻が無い世界では `skin_switch_failed`（`reason = "no_frame_time"`）を 1 件出して印を消す。

## 性能

- 部品の組み直し: `edges_from` の呼び出しは見える部品の数＋1 回。未評価の列は番号の昇順の集合（`BTreeSet`）で、出し入れは見える部品の数 × log。今の `visible_parts` の求め直し（不動点の回数 × V）が無くなる。
- 起点の計算は、新しく見えた 3 語の部品にだけ掛かる（毎刻み見え続ける部品には掛からない）。`held_since` の後ろへのたどりは 1 本の animation のコマの数（`always` は 1 周ぶんと前の周の末尾）で止まる。
- 循環の判定: 読み込み 1 回に面と辺の数に比例。

## 決めの記録（§8 と網羅台帳の文案）

§8（`doc/COMPAT_ARCHITECTURE.md`）に足す行（裁量・根拠・出典 spec＝`seriko-trigger-lottery-gaps`）:

1. 抽選の再生中かは、境界を跨いだ刻みの時刻（抽選の再生の開始の時刻）で測り、それより前に終わった再生はその刻みのくじに入る。
2. 部品の組み直しは親を評価してからその親の欄で子への辺をたどり、見えると分かった部品だけを評価する。部品の抽選の乱数は、スコープの昇順 → 面の種類 → 見えると分かった未評価の部品のうち番号の最も小さいもの → animation の番号の昇順で引く（element定義の子は親が見えると分かった時に分かる）。完了 `audit-seriko` の並び（繰り返しの回 → 部品の番号）を改めた。
3. バルーンの窓が閉じても、部品の 3 語の再生と末尾で保っているコマは捨てない（一番上と同じ）。完了 `seriko-trigger-intervals` の部品の後始末を改めた。
4. 窓の新しい出番は閉じて開いたのと同じに扱い、一番上でも部品でも出番の知らせの時刻を `periodic` の新しい起点にする。
5. `\b[番号]` を受けていないスコープで、窓の知らせのバルーンの面の番号が替わったら、面の切り替えとして扱い、前の面のコマを消す。
6. 面の切り替え・隠す・窓の知らせの面の変化・表の差し替え・表に無い animation の防御で止めた再生は、animation ごとに 1 行を記録する（`talk` と `always` は控えめな段）。
7. 後から見えた部品の 3 語の起点は、その部品を見せたコマが始まった時刻（出来事で見えたなら出来事の時刻・親が後から見えたなら親が見えた時刻）。
8. 表の差し替えの後の起点は、差し替えの相が seriko へ依頼を渡したフレームの時刻。
9. 入れ子の循環の確かめは、面と辺の数に比例する手間で 1 度に解く。広がりの予算は確かめ 1 回の全体に掛け、尽きたら記録を 1 行出し、決まらなかった組は循環として報告しない。

網羅台帳の備考に足す 1 文（まだ書いていないもの・11.2・11.3）:

- `runonce`: 窓の知らせだけでバルーンのサーフェスの番号が替わったときも切り替わりとして扱う／後から見えた部品は見せたコマが始まった時刻に鳴る／表を差し替えたら差し替えの時刻に鳴る。
- `periodic,数値`: 窓が閉じても再生中の回は最後まで進む／新しい出番は閉じて開いたのと同じで、その時刻が新しい起点／後から見えた部品と表の差し替えの起点（上と同じ）。
- `talk,数値`: 窓が閉じても再生中の回は最後まで進む／窓の知らせの面の番号の変化は切り替わり。
- `random,数値`: 再生中かは境界を跨いだ刻みの時刻で測る／見えていない部品は抽選しない。

本文・§8・備考には作業文書の番号（要件・タスク）を書かない（11.5）。

## 規模の見込み（事実として）

タスクは約 20〜24 本（emo-compose 4〜5・seriko の走査と起点 5〜6・後始末と窓の知らせ 3・記録 2・差し替えの時刻 1〜2・テストだけの件 2・述語 1・文書 1）。規模は L。

## 設計の討議へ渡す議題

各項に、下書きで採った前提を書く。

1. **2 段目の置き場（B1）** — 前提: B1。今の `rebuild` は 2 段目を 1 段目の輪の後にまとめる（`parts.rs` の `rebuild` の `loop`）。B1 では部品ごとに 1 段目の直後に 2 段目を済ませる。測った既存のテストで `pick` の並びが変わるものは 0 本。例: 部品 10 の `runonce` の頭のコマが部品 10 の `always` の経過 0 の先（部品 20）を置き換えるシェルでは、B2 だと部品 20 を評価してから外し、B1 だと部品 20 を評価しない。
2. **評価の並び（O2）と §8 の書き方** — 前提: O2（見えると分かった未評価の部品のうち番号の最も小さいもの・element定義の子は親が見えると分かった時に分かる）。要件 2.3 の「親を子より先に」は、親のコマに依る辺（②・②'・③）の先についてだけ成り立ち、element定義の子は番号が小さければ親より先に評価される。例: 一番上が element定義で 200 を置き、200 が element定義で 50 を置くと、今も O2 も 50 → 200、O1 なら 200 → 50。
3. **起点の求め方の範囲（D5）** — 前提: 全部の辺を正確に求める（評価 1 回ぶんの控えと、`CallPlays::stop` への時刻の追加を含む）。要件 6.3 の逃げ道（求めない項を §8 に書く）は使わない。触るファイルが `calls.rs`・`looper_calls.rs`・`parts_calls.rs` へ広がる。例: 一番上の抽選のコマが 1,016 ms に始まって部品 30 を見せ、刻みが 1,000 ms の次に 1,250 ms に来たとき、部品 30 の `runonce` は 1,016 ms に鳴る。
4. **差し替えの時刻の定義（D6）** — 前提: 差し替えの相が seriko へ依頼を渡すフレームの時刻。表示が新しい表で絵を出すのは、表示の橋渡しが `Rebased` を当てた後のフレームで、それより少し前になる。例: 依頼を渡したフレームが 5,000 ms、新しいシェルの絵が出たフレームが 5,016 ms なら、`runonce` の開始の時刻は 5,000 ms。
5. **差し替えの後の構え直しの経路** — 前提: `Rebased` の後に面ごとの `refresh(at)` を呼び、返った `Show` を出す（`\s` で面に入ったのと同じ経路）。差し替えの後に `Rebased` に続く指令が 1 件増えうる（`actor_replace_tests.rs` の指令の数の期待が変わる）。例: 新しいシェルの面 0 に `runonce` の頭のコマが在ると、`Rebased` の直後に頭のコマを載せた `Show` が出る（今は次の刻みで出る）。
6. **フレームの時刻が無いときの差し替え** — 前提: `error!` を出して取りやめる。本番はいつもフレームの時刻が在る。`crates/areka` の差し替えのテストの仕掛け（`switch_tests.rs` の `rig` など）にフレームの時刻を置く。
7. **要件 5.2 の場面は B1 で起きなくなる** — 前提: 記録の口（`log_part_unshown`）は防御として残し、`drop_unseen_transient` を直に呼ぶテストで文言を固定し、走査のテストで「評価した部品＝見える部品」を固定する。例: 今のコードでは、部品 10 の 2 段目で鳴った `runonce` のコマが部品 20 を隠すと、部品 20 で鳴った `periodic` の「鳴らした」の後に時計が捨てられる。B1 では部品 20 は評価されない。
8. **見えなくなった部品の記録の段** — 前提: 再生中の 3 語の時計を見えなくなって捨てたら、要件 5.1 と同じ段（`runonce`・`periodic` は `info!`）の停止の行を出す。今は `debug!`（`part 引き金の時計を捨てた`）。末尾で保っていた 3 語・回数つきの `always`・取り込んだ絵の子の行は今の `debug!` のまま。例: 外側のコマが替わって `periodic` の再生中の部品が隠れると、`seriko: part 停止（見えなくなって捨てた）` が `info!` で 1 行出る。
9. **循環の確かめの予算の意味（D10）** — 前提: 予算を確かめ 1 回の全体に掛ける（尽きたら `error!` 1 行・決まらなかった組は報告しない）。代わりに「強連結成分は表の大きさに比例するので予算を掛けない」形もある（そのときは要件 10.3 の場面が起きなくなる）。小さな予算の今のテスト 3 本（`nesting_report_tests.rs`）と `REACHES_CALLS` のテスト 1 本は書き直す。例: 面 1 が 9 本の辺を持つ輪で予算 4 のとき、今は循環を報告し、前提の形では予算が尽きて報告しない（記録 1 行）。
