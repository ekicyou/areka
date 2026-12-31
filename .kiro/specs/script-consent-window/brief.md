# Brief: script-consent-window

> 起票: 2026-12-23。`script-impact-tiers` の要件の話し合いで、同意を尋ねる窓だけをこの spec に分けた（開発者の承認）。台帳（`roadmap.md`）への登記は次の棚卸で行う。

## Problem

エージェントは MCP の台本で、ファイルの実行（`\![open,file]`）のように areka の外へ影響するタグを実行させられる。`script-impact-tiers` は実行を記録に残すが、利用者が気付くのは実行の後になる。実行の前に利用者へ尋ねる窓が無い。

## Current State

- `script-impact-tiers`（設計から先は同じ PR の文書を見る）が、全タグの段（高・中・低）の表と、段・出どころの記録を作る。段を理由にタグを止めることはしない。
- 開く系のタグは `crates/areka-session/src/readme/opener.rs` の 1 か所を通って OS へ渡る。窓はその手前に差し込める。
- 窓の土台の `reactor-compact-settings` は着地済み。
- 失敗の知らせに既定のゴーストの台詞を使い、メッセージボックスを使わない裁定がある。

## Desired Outcome

- 出どころが MCP（将来は SSTP も）の台本が「高」のタグに達したとき、利用者が areka 自身の窓で、実行するかどうかを決められる。
- ゴースト自身の台本は今と同じに素通しにする。

## Approach

areka 自身の窓（WinUI3・`areka-reactor`）で尋ねる。バルーンは中身を台本が書けるので使わない。

## 要件で決めること

1. そもそも尋ねるか。開発者は「エージェントは初めから強い権限を持つので、ベースウェアで制約してもあまり関係ない」（2026-10-05）と述べている。窓の目的を守りでなく「利用者が気付くこと」に置くなら、どの場合に尋ねるか。
2. 返事を待つ間、台本の続きを止めるか進めるか。返事が無いとき・断られたときの扱い。
3. 「今後も許可する」を覚えるか。覚えるなら、`doc/settings-map.md` の 5 節の手順で置き場所を決め、地図の行も足す（今の地図は 0 件）。
4. メッセージボックスを使わない裁定との兼ね合い。
5. 全画面を尋ねる `fullscreen-consent` の窓と、部品と見た目を分け合うか。

## Scope

- **In**: 同意の窓・尋ねる条件・返事が出るまでの台本の扱い・返事の記録。
- **Out**: 段の表と影響の記録（`script-impact-tiers`）・正典の `SecurityLevel` の制限（`script-security-level`・完了）・未実装のタグの実装・全画面の同意（`fullscreen-consent`）。

## Upstream / Downstream

- **Upstream**: `script-impact-tiers`（段の表と出どころの呼び名）・`reactor-compact-settings`（寸法の表・行の部品・密度の辞書）。
- **Downstream**: 将来の SSTP の受信・`x-ukagaka-link`。

## Constraints

- 開発者の 2026-12-22 の指示（コンパクトなレイアウト。手本は Windows 11 のタスクマネージャー）:
  - 寸法は自分で決めず、`reactor-compact-settings` が `areka-reactor` に作る共通の部品を使う。
  - 何をしようとしているかの文とボタンだけの大きさにし、スクロールせずに全部読める。
  - 押せる所の高さは 24（拡大率 100% の画素）を下回らない。Windows の「テキストのサイズ」を大きくしても、文字が切れない。
- 2026-11-01 の開発者の決め: 同意の窓は windows-reactor 待ち。
- 規模の見立て: S〜M（窓と、台本を待たせる仕組みの有無で変わる）。

## 申し送り（`shell-companion-balloon` より・2026-12-24）

- 同意の窓は、`shell-companion-balloon` が作る尋ねる机（`AskDesk`）を使う約束をしていない。使うかは、この spec が決める。
- `\![change,balloon]` で、同意の窓と推奨の警告が続けて出ないようにする。後に着地した側が順を決める。
- 出どころ: `shell-companion-balloon/design.md`「重なりの約束」。

## 申し送り: 窓の並べ方と寸法

- 開発者が承認したレイアウトがある。正本は `.kiro/specs/completed/reactor-compact-settings/layout.md`、見本の絵は同じフォルダの `layout-mock.html`。
- この spec の窓の形は同文書の 8 節、寸法は 3 節の表に従う。足りない寸法は、表に名前を足す。

## 申し送り（reactor-compact-settings より）

`reactor-compact-settings` は着地した。使える共通の部品（どれも `crates/areka-reactor/src/reactor_thread/`）:

- `metrics.rs`: 寸法の表。小さい部品の寸法（`COMPACT_SIZES`）はアプリ全体に効くので、窓ごとに当て直さない。足りない寸法はここへ足す。
- `window/rows.rs`: 「題名が左、部品が右」の行・見出し・注。
- `metrics.rs` の `fit_to_work_area`・`minimum_size`: 開いた窓を作業域に収める計算と、最小の大きさ。
- 大きさは「テキストのサイズ」の倍率を掛けて決める（`text_width_scale`）。

参照先: `.kiro/specs/completed/reactor-compact-settings/design.md`・`layout.md`・`tasks.md` の Implementation Notes（選択欄の癖と実機の確かめ方）。

## 申し送り（script-impact-tiers より）

- `script-impact-tiers` は着地した。段は `areka_runtime::impact_table`（`impact_of`・`impact_of_command`）で引く。決まりは `doc/impact-tiers.md`。
- 出どころは `ImpactCaller`（`crates/areka-runtime/src/script_impact.rs`）が持つ。MCP の台本から起きたイベントの応答は `event_reply` になり、MCP とは書かれない。尋ねる条件を MCP に絞ると、`\![raise,…]` で呼んだ先の台本は対象から外れる。
- 高で実装済みなのは、開く系のタグと `\j`。今は OS へ渡せた後に記録を 1 件残す。尋ねて断られたときは、記録を残さない形に合わせる。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 台本を待たせる先例が在る。`BarrierKind::WaitForRelease`（`crates/areka-sakura/src/compile.rs` が `\![move,--event=]` に使う）で、`sound-canon-tags` の設計が区切りごとの番号を足す。返事を待つ間の扱いは、この形と比べて決める。
- 高のタグは `opener.rs` の `submit_for_talk` を通る。受け付けると背景のスレッドが OS へ渡し、台本はもう先へ進んでいる。止めて尋ねるなら、受け口が合図を受けた時点に手を入れる。
- 触るファイル: `crates/areka-session/src/readme/{opener,readme_cue}.rs`、`areka-reactor` の `api.rs` と `reactor_thread/window/`、`crates/areka/src/` の新しい受け手、`areka-runtime` の `script_impact.rs`。台本を待たせるなら `areka-sakura` の `compile.rs` も触る。`opener.rs` は `ghost-uuid`・`master-folder-resolve` も触る。
- 規模: 6〜10 タスク。先に要るもの: 無い（台本を待たせるなら `sound-canon-tags` の設計を読む。`main` に在る）。優先度の区分: C。要件定義のモデル: Opus。
- 要件で決めることの 1（そもそも尋ねるか）は、答えしだいで仕事が無くなる。最初に開発者へ聞く。
