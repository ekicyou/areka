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
- areka からこの口を最初に使う spec（本 spec か `shell-tooltip`）の実機の確かめで、主画面の上に画面を置き、そこでバルーンのツールチップの位置が合うかを見る。ずれたら wintf の側の不具合として起票する（本 spec の中では直さない）。

## 2026-11-01 棚卸㉝の後の開発者の決め

2026-11-01 開発者の承認（棚卸㉝の後・ツールチップは「境界領域です。リアクター描画にした方が良い可能性がある。WinUIで描画できる要素ですからね」）＝版に縛らない列から windows-reactor 待ちの段へ移した。`OnChoiceHover`・`OnAnchorHover` のイベントは描画と関係ないが、返った文を見せる先がツールチップなので、イベントだけ先に作ると使い道の無い段になる。前の `link-context-copy` は今のまま先に進められる。

## 古いパスの直し

- 行き先の読み手（`link-context-copy` が印を外していれば触らない）は、前の `crates/areka/src/readme/destination.rs` でなく、今は `crates/areka-session/src/readme/destination.rs`（`link_destinations` の印は同じファイルの 223 行）。設計・タスクでは今のパスで読む。

## 2026-12-09 棚卸54の再測定（main 57d06c26）
- **前提の変化**: ツールチップは windows-reactor で描く決め（棚卸54）＝wintf のツールチップの口（`crates/wintf/src/ecs/tooltip/`）でなく、`areka-reactor` に集めるフライアウトで出す。Upstream の `wintf-tooltip` は `reactor-foundation` に置き換わる。ツールチップの種類は `reactor-popup-menu` の議題 6 の答えを受ける。
- **先に要るもの**: `reactor-foundation` を足す。`link-context-copy`（その前に `range-choice-tag`）は未着手のまま。
- **前の再測定から引き継ぐこと**: 当たりの行（`crates/areka-emo-text/src/actor.rs` の `ChoiceHitRow`）は種類・ID・範囲の文字・引数を持ち、窓の物理ピクセル＝フライアウトの位置へ換算が要る。描き直しのたびに作り直されるので、範囲の差し替えの置き場が設計の要。ホバーの 2 つのイベントは `anchor-tag-canon` の形（知らせの型 `anchor_input.rs`・状態機械 `schedule/anchor.rs`・`schedule/events.rs`）で足せる。
- **触るファイル**（行数は測り直した）: kanade の `schedule/events.rs` 986（**上限の近く**＝足すのは数行・中身は新しいファイルへ）・`msg.rs` 675・`schedule/mod.rs` 758・`actor.rs` 888・`schedule/resources.rs` 299・`actor_resources.rs`・`schedule/{steady,close}.rs`・`crates/areka/src/input_events/` の出入りを見ている所・`crates/areka-reactor/`（フライアウトの口）・台帳 `shiori.toml` の 3 行・`doc/COMPAT_ARCHITECTURE.md` §8。
- **規模**: 11〜14 のまま。**優先度の区分**: A のまま。**要件定義のモデル**: Fable のまま（答えが後から届く・止まっている間に範囲が作り直される）。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- ツールチップは、文字の周りの余白を WinUI の標準より広げない。長い文は折り返し、空の行や飾りの余白を足さない。
- 余白を変える必要が出たら、数は `reactor-compact-settings` の寸法の表に置く。ツールチップは操作する部品ではないので、`reactor-compact-settings` の着地は待たなくてよい。
