# 設計の検証: shell-tooltip

- 日付: 2026-12-23
- 対象: `design.md`（887 行）・`requirements.md`・`research.md`
- 方法: 設計が名指す接続点を、このブランチのソースで読んだ。字句分けの変更だけは、`areka-parsers` の写しに 1 行を足し、Linux で走らせて確かめた。Windows のビルド・テスト・実機の走りはしていない。

## まとめ

型・署名・可視性・スレッドの受け渡し・依存の向きは、設計の書いたとおりだった。骨組みを変える誤りは見つからなかった。ただし、次の 3 件をそのままにすると、記録が事実と食い違うか、テストが必ず赤になる。どれも設計の文を直せば済む。

## 判定: GO（条件つき）

重要な指摘 3 件を `design.md` に反映してからタスク分解へ進む。部品の設計とデータの流れを作り直す必要は無い。部品の種類（測り M1〜M4）が決まるまで残る危うさには、設計が止める決まりを置いている。

## 重要な指摘

### 1. 出した結果が次の刻みまで番に届かず、先に「離れた」を見るので、記録が食い違う

- **起きること**: `char_watch` は `dispatch_pointer_events` の前（`crates/areka-input/src/char_watch.rs:56`）、土台の知らせを汲む `pump` はその後（`crates/areka/src/reactor/desk.rs:62`）に走る。
  1. 部品が開くと、配送の知らせで刻みが 1 回起きる。
  2. その刻みの番は、まだ汲まれていないので `Opening` のまま。直後に `pump` が結果を置く。
  3. 次の刻みを起こす人は居ない。マウスも動かなければ、心拍（`TICK_HEARTBEAT_FRAMES`＝30 回の画面更新・`crates/wintf/src/ecs/world/tick_gate.rs:53`）まで読まれない。
  4. 次の刻みがカーソルの離れた刻みなら、設計の順（消すきっかけが先）では、結果を読まずに番を終える。
- **影響**: 出ていたツールチップが `ended_before_shown`（出さなかった）と記録される（要件 9.1）。出す失敗も、離れた刻みに重なると `shell_tooltip_show_failed` が残らない（要件 7.5）。
- **直し方**: `advance` の順を状態で分ける。`Opening` では `progress` を先に読み、`Shown`・`Failed` を記録してから消すきっかけを見る。`Asking` は今の設計どおり消すきっかけを先に見る（要件 3.5 に要る）。「番の状態」の節の順の文を直し、「開いた知らせと離れたのが同じ刻み」「失敗と離れたのが同じ刻み」の 2 つをテストに足す。
- **設計の箇所**: 「番の状態」の「毎刻みの順」、TooltipTurn の `advance`。

### 2. 刻みを起こす 1 行を足すと番人のテストが赤になり、読み直しの道では起きない

- **番人**: `crates/areka/src/tick_gate_config_producers_tests.rs` は、`TickWaker` を使う本番のファイルが `AREKA_PRODUCERS`（19 行目・要素の数 64 も型に書いてある）に全部載っているかを見る（481 行目 `the_areka_table_lists_every_file_that_wakes_the_tick`）。`areka-session/shell_balloon_switch.rs` は載っておらず、設計のファイルの表にも、このテストのファイルが無い。
- **置く場所**: 設計は `request_skin_switch_with` に置く。シェルの読み直しは `reload.rs:646` から `accept_skin` を直に呼ぶので、この関数を通らない。進行中の印を置くのは、両方が通る `accept_skin_with`（`crates/areka-session/src/shell_balloon_switch.rs:364`）。
- **影響**: 全体テストが赤になる。読み直しでは、出ているツールチップが次の刻みまで残る。
- **直し方**: 起こす 1 行を `accept_skin_with` の `put_in_seat_map` の後へ移す。変えるファイルの表に `tick_gate_config_producers_tests.rs`（1 行を足し、64 を 65 にする）を足す。
- **設計の箇所**: 「Modified Files」、SeatLeaving の最後の項。

### 3. 要件 1.8 のテストは、`}` の抜けた文では正しい実装でも通らない

設計のテストは「同じ文から tooltipブレスを抜いたものと、`Shell`・箱・cursorブレス・崩れの列が等しい。`}` が抜けた形を含む」と書く。`is_brace_name` に `.tooltips` を足した写しで確かめた結果は次のとおり。

| 文の形 | サーフェス | 崩れの列 |
| --- | --- | --- |
| 正しい文 | 等しい | 等しい |
| `surface5` の直後に tooltipブレス | 等しい | 等しい |
| tooltipブレスの `}` が抜け、次に `surface1` | 等しい | **違う**（`ClosedByNextBrace`・見出し `sakura.tooltips`） |
| tooltipブレスの `}` が抜けて終わる | 等しい | **違う**（`UnclosedAtEnd`） |
| `surface0` の `}` が抜け、tooltipブレスが最後 | **違う**（在れば 1 件・抜くと 0 件） | **違う** |
| tooltipブレスの後ろに別の崩れ | 等しい | **違う**（行の番号がずれる） |

- **原因**: 崩れの列は見出しと行の番号を持つ（`crates/areka-parsers/src/shell/lexer.rs` の `Reopened`・`Unclosed`・`Stray`）。閉じていないブレスは、後ろに別のブレスが在ると残り、無いと中身が捨てられる（同じファイルの `lex` の終わり）。5 行目は今のコードにも在る限りで、本書の変更が作るものではない。
- **影響**: テストを文のとおりに書くと赤になる。要件 1.8 を壊れた文にも当てると、満たせない。
- **直し方**: 比べるものを「`Shell`・箱・cursorブレス」にし、崩れの列は正しい文でだけ比べる（行の番号のずれを避けるため、tooltipブレスを最後に置く）。`}` の抜けは tooltipブレスの側だけを試す。「サーフェスのブレスの `}` が抜けた文は、後ろのブレスの有無で中身が残るかが決まる。今の字句分けの限り」と TooltipBrace の節に書く。

## 良い点

- **遅れた答えの捨て方が単純**: 答えの受け口を番に持たせ、番を捨てると受け口も落ちる。滞在の番号が要らない。受け口を落とした後の送りは、kanade の側が `debug!` だけで続ける作りになっている（`crates/areka-kanade/src/actor_resources.rs` の `answer`）。
- **SET の分岐が 1 か所**: 台本・SHIORI・MCP の 3 つの道は、どれも `Kvs::set` から書かれた綴りのまま番人に届く。分岐を番人に置くので、入口ごとの書き忘れが起きない。

## 小さな指摘

1. **面が替わった後に出したときの動きが書かれていない**。`send_rest` は当たり判定を解き直すが、`HoverState.region` は替えない（`char_watch.rs` の `send_rest`）。当たり判定が A から B に替わった後に B の説明を出し、カーソルが B の中で 1 px 動くと、`plan_hover` は A を出て B に入ったと数え、ツールチップは消える（`hover_region.rs` の `plan_hover`）。用語の「滞在」には合うので要件違反ではないが、利用者には同じ所で消えて、また出るように見える。「サーフェスが替わったとき」の項に 1 文と、テストを 1 つ足す。
2. **MCP の答えのテストに直しが要るが、ファイルの表に無い**。`crates/areka/src/mcp/set_property_tests.rs` の `documented` は `<layer>` しか置き換えない（49 行目付近）。文書の表に `NG:<理由>; nothing was written` と書いても、答えの文と一致しない。理由ごとに行を分けるか、`<理由>` も置き換える。このファイルと、`areka-ghost` の `host_request_sink_tests.rs`・`prop_write_queue_tests.rs`（`Rejected` の行）を表に足す。
3. **`progress` を 2 回読むと答えが変わる**。`PendingOutcome::take` は結果を 1 回しか返さず、`opened` は結果の後も真のまま（`crates/areka-reactor/src/foundation.rs` の `impl PendingOutcome`）。閉じた後に 2 回目を読むと `Shown` になる。`TooltipDesk.live` に取り出した結果も持たせる。`balloon-link-hover` も使う口なので、ここで決めておく。
4. **起動中に `show` を呼ぶと、起動の後に出る**。`Foundation::open` は `Starting` でも仕事を受けて溜める（`crates/areka-reactor/src/ledger.rs:47`）。今の番は先に `ready` を見るので起きないが、別の呼び手が忘れると要件 7.4 に反する。`show` は `Usable` でなければ送らず、その番号の `progress` を `Failed` にする、と口の約束に書く。
5. **普通の終わりに警告が出うる**。答え待ちの間に kanade が止まると、受け口は `ReplyError::Dropped` を返す（`crates/areka-actor/src/reply.rs:82`）。台本の `\-` による終わりには始まりの印が無いので、設計のままなら `shell_tooltip_query_failed` の `warn!` になる。要件 3.7 が求めるのは通信の失敗と時間切れだけなので、`Dropped` は `debug!`（理由 `not_sent` か別の語）にする。
6. **`selector_text` の区切り方**。括弧の中の `.` を区切りに数えない規則は `parse_dotted` の中に在る（`crates/areka-sylphya/src/key.rs`）。写すと食い違いうるので、区切る所を 1 つの関数に出して両方から呼ぶ、と書く。
7. **字句分けの行の組の型**。設計は、本体の 1 行を「番号・原文・欄」の 3 つ組にする。`pick_heading` は `&[(usize, Vec<String>)]` を取り、ブレスの外の行にも使う。引数の形をどちらに合わせるかを 1 文で決める。
8. **M1 の扱いを話し合いで伝える**。`docs-only.md` は「骨組みが変わる値なら、そこで止めて開発者に報告する」と書く。M1 が 3 種類とも合わなければ骨組みが変わる。設計は実装の先頭で止めると決めているので、設計の話し合いで、その前提ごと承認を得る。

## 読んで合っていた接続点

- **番**: `spent` の立つ所と戻る所、窓が消えたときの控えの削除、`is_closed`（メニューの門と席の閉じ）、押下の旗、席の無くなった番、2 体の席を順に回す作り。答えの返信と返信端の脱落は、どちらも次の刻みを起こす。
- **終わりの始まり**: `is_closing`・`app_ending`・`ghost_switch_in_flight`・`SkinSwitchInFlight.kind`。`app_ending` は私有だが、`seat_closing.rs` は変えるファイルに入っている。
- **SET**: 空の値は台本の受け口で落ちない（`prop_set_script_sink_tests.rs:95`）。MCP の層の既定はゴースト。`WriteOutcome` を全部の腕で受ける所は 3 か所で、設計の表と一致した。設定の窓（`settings/apply.rs`）は残りを受ける腕を持つので直さなくてよい。
- **表の寿命**: SHIORI だけの読み直しは `RuntimeWiring` を残して登録し直す。シェルの資産を作る関数は、起動と切り替えの 2 か所からだけ呼ばれる。採寸は同じ名前の別の関数を使う。
- **問い合わせ**: 許可の表は 27 件で、足すと 28 件。`pending_close`・`pending_change` の門は `on_mouse` と同じ。`actor.rs` は 988 行で、4 行足しても上限の内。
- **番人のテスト**: 依存の向き・WinUI の綴り・行数の上限には触れない。指摘 2 の表だけが漏れていた。

## 確かめられなかったこと

- WinUI3 の部品の前面・マウスの通し方・余白・大きさの測り・場所（M1〜M11 の全部）。
- `Flyout`・`Popup`・`ToolTip` の束縛を警告なしで作れるか。
- Windows でのコンパイルと、全体テスト。
- 書きの受け手の登録より早い SET が、実際に起きるか。
