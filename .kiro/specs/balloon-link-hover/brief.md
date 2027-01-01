# Brief: balloon-link-hover

> 2026-10-05 `/kiro-discovery` で起票（開発者「マウスホバーって出せる？ URL とか」）。「バルーンのリンクと OS の連携」の 7 本の 1 本（roadmap の同名の節が分け方の正本）。
> 開発者裁定（同日・議題 3）＝**案 A**: 正典の `balloon_tooltip`・`OnChoiceHover`・`OnAnchorHover` を実装し、ゴーストが何も返さないときだけ areka が行き先を出す。土台は `wintf-tooltip`（開発者指示「ベース実装 → 本議題の実装」）。

## Problem

- **利用者**: リンクを押す前に行き先を確かめたい利用者と、選択肢に説明を添えたいゴースト作者。
- 正典（ukadoc）:
  - SHIORI リソース `balloon_tooltip`＝「バルーン選択肢上のツールチップ内容の取得。選択肢にマウスカーソルが乗った際に通知」。Reference0＝選択肢のテキスト・Reference1＝ID・Reference*＝拡張情報。アンカーの分は書かれていない。
  - イベント `OnChoiceHover`（選択肢上で静止）・`OnAnchorHover`（`\_a` ジャンパ上で静止）。Reference0＝テキスト・Reference1＝ID・Reference*＝拡張情報。
- areka ではどれも未実装で、選択肢にマウスを乗せても行が光るだけ。

## Current State

- `balloon_tooltip` は語の表だけ（`crates/areka-sylphya/src/vocab/shiori_resource.rs`）。網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` で「語の表だけ」・引受先なし。
- `OnChoiceHover`・`OnAnchorHover` は同台帳で「無い」・引受先なし。
- バルーンのホバーは選択肢の行の光らせだけ（`crates/areka/src/input_events/balloon.rs` の `hover`）。止まったことの検出は無い（`wintf-tooltip` が作る）。

## Desired Outcome

選択肢・アンカー・範囲の選択肢にマウスが止まったら、次のようにする。

1. 選択肢なら、ゴーストに `balloon_tooltip` を尋ねる。返った文字があればツールチップに出す（ゴーストの言葉が優先）。
2. 返らなかった・アンカーだったら、`link-context-copy` の決め方の 1・2 段目で行き先を読み、あれば出す。表示されている文字の繰り返し（3 段目）は出さない。
3. どちらも無ければ何も出さない。
4. 止まったことを `OnChoiceHover`／`OnAnchorHover` でゴーストへ知らせる。

例:

- `\q[公式サイト,script:\j[https://example.com/]]` に止まり、ゴーストが何も返さない → `https://example.com/`。
- 同じ選択肢で、ゴーストが「ブラウザで公式サイトを開きます」と返す → その文字。
- `\_a[OnURL,https://example.com/]example.com\_a` → `https://example.com/`（アンカーはゴーストに尋ねない）。
- `\q[今日の天気,OnWeather,tokyo]` で何も返らない → 何も出さない。

待ち時間は OS の設定どおり（`wintf-tooltip`）。普通のバルーンとシェルの中の箱の両方。

## Approach

- `wintf-tooltip` の「動的な表示」の口を使う。止まった知らせ → `balloon_tooltip` を SHIORI へ尋ねる（答えは後から届く）→ 届いた答え、または既定の行き先を出す。
- `OnChoiceHover`／`OnAnchorHover` を選択肢の待ちの間に送ったとき、ゴーストが返したトークをどう扱うか（今の選択肢を流すか・待ちを保つか）は要件の議題。SSP の振る舞いは ukadoc で引き直す。

## Scope

- **In**: `balloon_tooltip` の問い合わせ・2 つのホバーのイベント・既定の行き先・選択肢・アンカー・`\__q`・箱の中・決定論テスト・台帳の 3 行。
- **Out**:
  - キャラクター窓のツールチップ（`shell-tooltip`）。
  - ツールチップの土台（`wintf-tooltip`）。

## Boundary Candidates

- 何を出すかの決め方（純粋・ゴーストの答え → 既定の行き先 → 出さない）。
- 配線（止まった知らせ・SHIORI への問い合わせ・イベント）。

## Out of Boundary

- 行き先の読み方の規則そのもの（`link-context-copy` が持つ）。

## Upstream / Downstream

- **Upstream**: `wintf-tooltip`・`link-context-copy`・`anchor-tag-canon`・`range-choice-tag`。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `anchor-tag-canon`（アンカーのホバーの光らせ）・`mcp-shiori-query`（SHIORI へ尋ねる口の近く）。

## Constraints

- 文字とバルーンの列と kanade の列（イベント・SHIORI リソースの問い合わせ）に掛かる。着手の前に両列の先頭と照合する。
- `crates/areka/src/readme/destination.rs` の `link_destinations` に付けた `#[cfg_attr(not(test), allow(dead_code))]` は、本 spec が本番の呼び手になったら外す（`link-context-copy` が先に外していれば何もしない・`open-external-tags` の完了時の申し送り・2026-10-06）。
- 段: 優先（バルーン関係）。規模の見込み M（8〜12）。

## 2026-10-10 棚卸㉓の申し送り

- **実機の確かめに 1 項目足す: 主画面より上に置いた画面でツールチップを出す**。完了 `wintf-tooltip` は、ツールチップの位置を OS へ渡すときに 2 つの座標を 16 ビットずつに詰める（`crates/wintf/src/ecs/tooltip/os.rs` の `make_lparam`・負の座標は 2 の補数のまま）。OS が符号付きで読むかは実機でしか決まらない。同 spec の `tasks.md` の Implementation Notes は、3.1 で「負の座標の画面で出す確かめを入れる」と書き、6.1 で「y が負の画面が無いので負の y の詰め方は未確認」と残した。
- wintf のツールチップの口を最初に使う本 spec の実機の確かめで、主画面の上に画面を置き、そこでバルーンのツールチップの位置が合うかを見る。ずれたら wintf の側の不具合として起票する（本 spec の中では直さない）。

## 2026-11-01 棚卸㉝の後の開発者の決め

2026-11-01 開発者の承認（棚卸㉝の後・ツールチップは「境界領域です。リアクター描画にした方が良い可能性がある。WinUIで描画できる要素ですからね」）＝版に縛らない列から windows-reactor 待ちの段へ移した。`OnChoiceHover`・`OnAnchorHover` のイベントは描画と関係ないが、返った文を見せる先がツールチップなので、イベントだけ先に作ると使い道の無い段になる。前の `link-context-copy` は今のまま先に進められる。

## 古いパスの直し

- 行き先の読み手（`link-context-copy` が印を外していれば触らない）は、前の `crates/areka/src/readme/destination.rs` でなく、今は `crates/areka-session/src/readme/destination.rs`（`link_destinations` の印は同じファイルの 223 行）。設計・タスクでは今のパスで読む。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- ツールチップは、文字の周りの余白を WinUI の標準より広げない。長い文は折り返し、空の行や飾りの余白を足さない。
- 余白を変える必要が出たら、数は `reactor-compact-settings` の寸法の表に置く。ツールチップは操作する部品ではないので、`reactor-compact-settings` の着地は待たなくてよい。

## 申し送り（`shell-tooltip` より・2026-12-24）

- ツールチップの部品は `shell-tooltip` が作る。この spec は、同じ線（注文 `TooltipOrder` と報告 `TooltipReport`）と型 `TooltipRequest`・`TooltipProgress`（`crates/areka-interface/src/tooltip.rs`）を使い、別の部品を作らない。待ち時間と文字の決め方は、この spec が決める。
- 避ける範囲には、語の矩形とカーソルを合わせた矩形を渡せる。
- 出どころ: `completed/shell-tooltip/requirements.md`「Boundary Context」、同 `design.md`「TooltipPort」。

## 申し送り（`sakura-time-critical` より・2026-12-24）

- `OnChoiceEnter`・`OnChoiceHover`・`OnAnchorEnter`・`OnAnchorHover` は、`\t` の区間の間は送らない。イベントを足すこの spec が当てはめる。
- 出どころ: `sakura-time-critical/requirements.md`「Boundary Context」。

## 申し送り（`shell-tooltip` より・2026-12-29・着地）

- 部品は着地した。`crates/areka-interface/src/tooltip.rs` に、使えるかの印 `TooltipAvailability`、注文 `TooltipOrder`（`Show`・`Hide`・`Declined`）、報告 `TooltipReport` がある。部品の種類は、実機で測って `Flyout` に決めた。
- 同時に出るのは 1 つだけで、後の `show` は前のツールチップを消す。論点: キャラクターの当たり判定の番とバルーンの範囲の番が同じ時に出そうとしたとき、どちらを残すか。
- SHIORI への問い合わせは `KanadeMsg::ReferencedResourceQuery` で送れる。リソースの名前は許可の表（`crates/areka-kanade/src/schedule/resources.rs`）に足す。
- カーソルの大きさは Windows の設定で変わる。避ける範囲は `crates/areka-input/src/cursor_answer.rs` の答えを使う。
- 主画面より上の画面での位置は、実機で合うことを確かめた（棚卸㉓の申し送り。`areka-reactor` の部品での結果で、`wintf` の口は使っていない）。
- 台詞でバルーンが手前へ上げ直されても、ツールチップはその手前に残る作りだが、バルーンとの順は実機で測っていない。
- 出どころ: `completed/shell-tooltip/design.md` の「TooltipPort」、同じフォルダの `measurements.md`。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 先に要る設計が全部 `main` に在る。`link-context-copy` の設計は、行き先の関数 `link_targets(kind, id, references)` を `crates/areka-runtime/src/link_text.rs` に置き、`readme/destination.rs` を `areka-runtime/src/link_destination.rs` へ移す。この spec は `link_targets` を呼ぶだけで、`dead_code` の印は触らない。複数の行き先の見せ方は、この spec が決める。
- ツールチップの部品（`areka-interface/src/tooltip.rs`・`areka-reactor` の `reactor_thread/tooltip.rs`）は着地済みで、`areka-reactor` は変えない見込み。
- 引き継ぐこと: 当たりの行 `ChoiceHitRow` は描き直しのたびに作り直される。止まっている間に作り直されたときの扱いを決める。止まったと見なす時計は `hover_region.rs` の `RestClock`、番の突き合わせは `tooltip_turn.rs`（498 行）が手本になる。範囲の選択肢も同じ `ChoiceHitRow` で届く。
- 触るファイル: `areka-input` の `balloon.rs`（461）・`balloon_moved.rs`・`balloon_exit.rs`・`shell_box_handler.rs`・`tooltip_turn.rs` と新しいファイル、kanade の `schedule/{events_allowed,events,resources}.rs`（200・815・351）、網羅台帳 `shiori.toml` の 3 行。
- 規模: 9〜12 タスク。先に要るもの: `link-context-copy` の着地（実装の前）。`range-choice-tag`・`sakura-time-critical` は設計だけ。優先度の区分: A。要件定義のモデル: Opus。
- 古くなった記述: Approach と Upstream の `wintf-tooltip` の口、`crates/areka/src/input_events/`、「古いパスの直し」の節。

## 申し送り（anchor-style-canon より・2027-01-01）

- 変わった事実 1: 選択の確定を送る `dispatch_selection`（`crates/areka-input/src/balloon.rs`）は、文字の層（`TextLayerRuntime`）と場所（`PlaceKey`）も受け取り、送れたアンカーの飛び先を `mark_anchor_visited` で覚えさせる。
- 変わった事実 2: アンカーは、選択中・非選択中・訪問済みの 3 つの状態で見た目が替わる。マウスが乗ったアンカーは、訪問済みでも選択中の見た目になる。
- 見直す論点: 乗ったことを知らせる処理が、見た目の選択中と同じ「今乗っているリンク」を使うか。
- 参照先: `completed/anchor-style-canon/design.md` の「状態と写し」と「Revalidation Triggers」。
