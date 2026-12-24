# Brief: raise-on-talk

> 起票: 2026-12-25（`/kiro-discovery`）。区分 A・高優先度（開発者が早い実装を求めた）。設定の地図の P04「話すときに手前に出る」を実現する。

## Problem
ゴーストがほかのアプリの窓の裏に隠れていると、話し始めても気づけない。利用者は台詞を見逃すか、通知領域のアイコンを押してゴーストを探すことになる。

## 正典と SSP（2026-12-25 に ukadoc の MCP で確認）
- **ukadoc（UKADOC 本体）**: 「最前面」「手前」「zorder」「windowstate」で探した範囲では、話し始めに 1 回だけ手前へ出す働きの記述は無い。近い物は `\v` と `\![set,windowstate,stayontop]` で、どちらも「このスクリプト以降、常に最前面」。
- **SSP ヘルプ**: 利用者の設定「喋る時に手前に出て来る」が在る（id `ssphelp:config/ghost2`＝全体の標準、`ssphelp:config/eachghost`＝ゴーストごと）。説明は「喋る時に他のウィンドウの裏側に居る場合、一番手前に出て来るかどうかの設定です」。
  - 3 択: 出て来る／更新時以外（更新時のトークでは出ない）／出てこない。どれが標準かはヘルプに書かれていない。
  - 併せて「喋り終わると裏へ沈む」（標準で有効）。
  - 「起動時にゴーストを他のウインドウの後ろに出す」（2.9.41 以降・id `ssphelp:config/ghost`）を使うと、起動後の最初の喋りでは手前に出ない。
- SSP の実際の動きは測っていない。

## Current State（main `b928c628d` のコードを読んだだけで、動かしていない）
- **手前へ 1 回出す働きは在る**: wintf の `BandOp::Raise`（`crates/wintf/src/ecs/window/window_band.rs`）。今いる帯の一番上へ出し、窓どうしの前後の順を保ち、入力先を奪わない。使うのは `\v`（`crates/areka-runtime/src/frame/window_state.rs`）と通知領域のアイコンの左クリック（`crates/areka/src/reactor/icon_actions.rs`）だけ。
- **話し始めに出す働きは無い**: バルーンを見せるときは `SWP_NOZORDER` で出すので、裏に居るゴーストは裏のまま話す。
- **話し始めを知る場所**: `run_balloon_visibility_phase`（`crates/areka-runtime/src/balloon_visibility_phase.rs`）が、台本の始まりと終わりの知らせと、見えている字の数を持つ。同じフレームの後ろで `run_window_state_phase` が走るので、同じフレームのうちに手前へ出せる。
  - 台本の始まりの知らせ（`TalkStarted`）は、表情だけの台本でも届く。これだけで出すと、話さないときも出てしまう。
  - バルーンの表示の判断（`Show`）は、前のバルーンが見えたまま次の台詞に替わると出ない。1 本の台本で 2 回以上出ることもある。
  - シェル内バルーンは字の数が 0 と報告されるので、箱の表示（`box_showing`）を見る。
- **設定**: 値の置き場は `PersistKey`（`crates/areka-sylphya/src/persist/mod.rs`）。写す手本は、ゴーストごとの入／切「バルーンも連携する」（鍵 `areka.scaling.balloonsync`・`crates/areka-runtime/src/scaling_write.rs`・`crates/areka/src/settings/{model,apply,mod}.rs`）。設定の窓の部品は入／切・スライダー・整数だけで、3 択の部品は無い。
- **地図**: `doc/settings-map.md` の P04。ページは「このゴースト › 置き方」、値はゴーストごと、「全体の既定」の段は持たない。担当の spec は無い。

## Desired Outcome
- 裏に居るゴーストが話し始めると、キャラクターとバルーンが 1 回だけ手前に出る。その後にほかの窓を触れば、ふつうに裏へ回る。
- 作業中のアプリの入力先は変わらない。
- 表情だけが変わる台本では出ない。
- 設定の窓で、ゴーストごとに入／切できる。

## Approach（推奨案）
台本ごとの掛け金を `BalloonVisibilityState` に足す。台本の始まりで掛け、その台本の字（または箱）が初めて見えたフレームで外して、そのゴーストの全部の窓に `BandOp::Raise` を 1 回積む。窓を動かす仕組みは足さない。

採らなかった案:
- **バルーンの表示（`Show`）に合わせて出す**: 前のバルーンが見えたまま次の台詞に替わると出ない。
- **台本の始まりで出す**: 表情だけの台本でも出る。
- **話している間だけ「常に手前」にする**: 利用者がほかの窓を上に出せなくなる。

## 開発者の決め
- 話し始めたゴーストを一瞬だけ一番手前に出す。
- 高優先度で、早く実装する。次のウェーブ（C48）で取る。

## 提案（未決・要件の討議で決める）
1. **既定**: 推し＝入（出る）。便利さが設定を探さなくても届く。
2. **最初の版の範囲**: 推し＝入／切だけ。「更新時以外」と「喋り終わると裏へ沈む」は入れない。沈める働きは wintf に無く、「常に手前」や「お座り」との決まりも新しく要る。
3. **追記の台本（`\C`）**: 推し＝出さない。前の台詞の続きとして扱う。
4. **右クリックメニューが開いている間**: 推し＝出さない。窓を上げ直すと WinUI3 のメニューが隠れる（`reactor-popup-menu-followup` の件 2）。押さえの判定は `areka_input::hold::is_held()` が在る。
5. **全画面のアプリが前に居るとき**: 推し＝出さない。動画やゲームの上に出ると邪魔になる。全画面を見分ける働きは今の areka に無いので、判定の方法と規模を要件の段で確かめる。
6. **お座り（`--zorder=back`）中のゴースト**: 推し＝今の `\v` と同じ扱い。いったん出ても、相手の窓のすぐ後ろへ戻る。
7. **版**: 推し＝v0.4.1（ロードマップはこの案で v0.4.1 に置いた）。

## Scope
- **In**: 話し始めの判定・1 回の手前出し・ゴーストごとの入／切の保存と設定の窓の項目・決定論テスト・`doc/settings-map.md`（P04）・`doc/COMPAT_ARCHITECTURE.md`・利用者向けマニュアルの行。
- **Out**: 「いつも手前に出す」（P03）・話しているキャラクターだけを相方より前に出すこと（BTS 0000023）・起動時に後ろへ出すこと・新しいさくらスクリプトのタグ。

## Boundary Candidates
- 話し始めの判定（字と箱の見え方から 1 回だけ決める・窓を知らない）。
- 手前出し（`window_state.rs` の今の道を使う）。
- 設定の値と設定の窓の項目。

## Out of Boundary
- 窓を重ねる仕組み（wintf の帯と鎖）は変えない。
- `seriko.zorder` の並び（`zorder-front-back`・`zorder-property`）。

## Upstream / Downstream
- **Upstream**: 着地済みの `\v`・設定の窓・バルーンの可視性。未着地の前提は無い。
- **Downstream**: 「喋り終わると裏へ沈む」、P03「いつも手前に出す」。

## Existing Spec Touchpoints
- **Extends**: なし（新しい働き）。
- **Adjacent**: `double-boot-guard`（同じ手前出しを使う）・`zorder-front-back`・`reactor-popup-menu-followup`・`tasktray-minimize`。設計が `balloon_visibility*` か `settings/`・`persist/mod.rs` に触れる spec とは、着手の前に触るファイルを突き合わせる。

## Constraints
- 入力先を奪わない。1 フレーム遅らせない。
- `areka-P0-ghost-window-zorder` は「維持の処理が、沈んだゴーストを勝手に持ち上げない」と決めている。この spec は、利用者の設定で切れる例外として書き残す。
- 規模の見立て: S〜M（8〜14 タスク）。

## 2026-12-25 棚卸62の再測定（main 126e0f177）

- 前提の変化: 起票の後にコードの変わりは無く、Current State の場所は今も正しい。整理の列（`crate-tangle-*`）が先に走ることになり、同じウェーブに置けるのは `crate-tangle-survey` だけ。
- 触るファイル: `crates/areka-runtime/src/` の `balloon_visibility*.rs`・`frame/window_state.rs`・`frame.rs`・`scaling_write.rs`（か同じ形の新しいファイル）と、値を席へ届ける `frame/` の受け口。`crates/areka-sylphya/src/` の `persist/mod.rs`・`keytable.rs`。`crates/areka-session/src/alert.rs`（`PersistKey` を全部の腕で分ける所）。`crates/areka/src/settings/` の `model.rs`・`apply.rs`・`mod.rs`。それぞれの隣のテスト。`doc/settings-map.md`・`doc/COMPAT_ARCHITECTURE.md`・`book/src/usage-menu.md`（設定の窓の表）・`book/src/trouble.md`（キャラクターが見つからない）。`main.rs`・`areka-reactor`・`Cargo.toml` は触らない見込み。
- 行数: `balloon_visibility_phase.rs` は 973 行、`settings/apply_tests.rs` は 934 行。判定は新しいファイルに置く。
- 見つけた穴 1（提案 4）: メニューの押さえ `areka_input::hold::is_held()` は、areka-runtime から直に呼べない（areka-input が areka-runtime に依存する）。`SessionHooks` に口を 1 つ足すと届く（`crates/areka-runtime/src/session_hooks.rs`・`crates/areka-session/src/hooks.rs`）。`BodySystems` に足すと `main.rs` を `msix-app-identity` と分け合うので使わない。足した口は `crate-tangle-interface` の仕分けの対象になる。
- 見つけた穴 2（提案 5）: 全画面を見分ける OS の関数の束縛は無い。足すなら今ある指示書（`crates/tool-bindings/src/areka-runtime.txt`）に行を足し、`tool-bindings` の `main.rs` は触らない（`msix-app-identity` が触る）。
- 同じウェーブの約束: `msix-app-identity`・`msix-package-build`・`crate-tangle-survey` とソースの重なりは 0。`audit-app-leftovers` とは `balloon_visibility_phase_{tests,log_tests,test_support}.rs` を分け合う。C48 で並べるので、こちらのテストは新しい兄弟のファイルに置き、この 3 つを直す必要が出たら相手の着地の後に直す。
- 規模: 10〜15 タスク（提案 4 と 5 を入れたとき）。先に要るもの: なし。優先度の区分: A。要件定義のモデル: Opus。
