# 設計の検証: mcp-user-response

- 対象: `.kiro/specs/mcp-user-response/design.md`（コミット `87c240a54` の時点）
- 入力: `spec.json`（language=ja・phase=design-generated）・`requirements.md`・`design.md`・`research.md`・`.kiro/steering/`（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C36 の行と「MCP の 3 段目の約束」）
- 進め方: `kiro-validate-design` の Analysis → Critical Issues → Strengths → GO/NO-GO（対話なし・報告はこのファイル）

## Design Review Summary

答えを「kanade が受理した点」と「`MouseWiring::send_mouse` の 1 か所」で拾う形は、コードと突き合わせても成り立つ。受理の判定を他の層へ写さず、SHIORI へ送る順も変えない。待ちは `McpLater` と分け、起こすのは記録を積んだ時と期限の時だけにしている。並走の約束（`windows` を使うファイル・`Cargo.toml`／`Cargo.lock`・`crates/pilot`・`areka-runtime` の新しいファイル・`log_history.rs`）はどれも守っている。残る重大な点は 3 つで、どれも設計の議論で決めればよく、作り直しは要らない。

## コードとの突き合わせ（確かめた事実）

| 設計の主張 | 確かめた所 | 結果 |
|---|---|---|
| `Action` は `pub(crate)` で、網羅の `match` は kanade の中だけ | `schedule/types.rs:383`・本番の網羅は `actor.rs` の `execute_batch` だけ（`post_settle.rs`・`translate.rs` は `matches!`／`_ =>`） | 合う。kanade の外へ波及しない |
| `execute_batch` の呼び手は 2 か所 | `actor.rs:332`（`drive_translating`）・`actor.rs:560`（試験の入口 `execute_actions`） | 合う |
| 受理の腕は `Script`＝`[ResolveChoice, StartTalk?]`・`Named`／`Canonical`＝`[ShioriRequest]` | `steady.rs` の `on_choice` 307〜362 行 | 合う。棄却 4 つは `Vec::new()` を返す |
| `Script` の一括は翻訳に預けられない | `translate.rs` の `capture` は入力が SHIORI の応答のときだけ預ける | 合う。`Answered` は預けで遅れも消えもしない |
| アンカーの受理は `[ShioriRequest]` 1 つ・非定常は棄却 | `anchor.rs:53` の `on_anchor` | 合う |
| マウスの 5 種別と出入りはすべて `send_mouse` を通る | 呼び手は `click.rs:189`・`drag.rs:148`・`char_watch.rs:67`（hover）・`char_watch.rs:256`（wheel）・`lib.rs:222`／`275`（ダブルクリック・右の預かり） | 合う |
| `wire_mouse_input` の呼び手 | 本番 1（`ghost_session_runtime.rs:37`）＋試験 7（`char_pointer_tests`・`seat_route_tests`×4・`seat_route_forget_tests`・`seat_route_pair_tests`・`ghost_seats_pair_input_test_support`） | 合う（設計の一覧と同じ） |
| `listed_ghost_name` は `config.rs` の private 関数で、`listed_value` と同じ作り | `areka-ghost/src/config.rs:58`・`areka/src/mcp/resolve.rs:243` | 合う。`pub` にする 1 語で足りる |
| `McpLater` は残る間は毎フレーム起こす・`close` が置き場を外す | `areka/src/mcp/mod.rs` の `poll_later`・`close` | 合う。分ける理由は正しい |
| `TickWaker` はどのスレッドからでも使え、`wake_after` は全体で最も早い 1 つだけを預かる | `wintf/src/ecs/world/tick_waker.rs` | 合う。設計は覗くたびに入れ直す |
| `OWN_TABLE` は今 2 本（`check_script`・`set_property`）・`REPLY_WAIT` は 10 秒 | `areka-mcp/src/tools/mod.rs:36`・`102` | 合う（13 本目になる） |
| 依存の向き | `areka-input` は `[dependencies]` に `areka-kanade` と `wintf` を既に持つ。`areka-kanade` は `areka-input` に依存しない | 合う。Cargo.toml を触らずに組める |
| `windows` を使わない | 設計の触るファイル全部（kanade・`areka-input/src/lib.rs`・試験 7 つ・`ghost_session_runtime.rs`・`config.rs`・`areka-mcp` の `tools/mod.rs`・`handler.rs`・`tools_own*_tests.rs`・本体の `mcp/mod.rs`）を `windows::`／`use windows` で grep して 0 件。kanade と `areka-mcp` の Cargo.toml に `windows` は無い | 合う |
| `MouseWiring` は `windows` 無しで試験できる | `MouseWiring::new(sender, RegionSource::Mock(..))`（`lib.rs:105`） | 合う（既存の `click_tests.rs` は `HWND` を使うが、新しい試験は使わずに組める） |

## Critical Issues（3 件）

🔴 **Critical Issue 1**: kanade を触ることがウェーブ C36 の約束 ⑷ に反し、`sakura-raise-directive` と同じファイル・同じ関数に重なる
**Concern**: roadmap の C36 の約束 ⑷ は「kanade は ④（`sakura-raise-directive`）だけ」と決めている。この設計は kanade の `lib.rs`・`schedule/types.rs`・`actor.rs`・`steady.rs`・`anchor.rs`・`steady_choice_script.rs` と既存の試験の多数を触る。並走の `sakura-raise-directive` の設計（そのブランチの `design.md` 149〜156 行）も `lib.rs`・`types.rs`・`actor.rs` を触り、`actor.rs` では同じ `execute_batch` の中の `EventId` の名札の `match` に腕を足す。この設計は同じ関数に引数と腕を足す。roadmap の ⑥ の触るファイルの一覧（`choice_drain.rs`・`click.rs` ほか）とも違い、一覧の外の `areka-session/src/ghost_session_runtime.rs` と `areka-ghost/src/config.rs` を触る。
**Impact**: 開発者が約束を改めないまま実装に入ると、約束に反する。後から着地する側は `actor.rs` の取り込み直しが要り、kanade の一括を丸ごと照合する試験の直しが両方の spec でぶつかる。
**Suggestion**: 受理の点で拾う形（決め D3 の「近い形へ逃げない」）は変えない。設計の議論では次の 3 つを決める。⑴ 約束 ⑷ を「kanade は ④ と ⑥」に改め、⑥ の触るファイルの一覧を設計の一覧に差し替える。⑵ 着地の順を決める（推奨: `sakura-raise-directive` が先に着地し、この spec が rebase して `execute_batch` の引数と腕を足す）。⑶ 決めたことを `sakura-raise-directive` のセッションへ伝言で知らせる。向こうの設計も 45 行目で、この spec が `steady.rs`・`anchor.rs`・`steady_choice_script.rs` を触りうると書いているので、合わせる土台はある。
**Traceability**: 要件の Boundary Context の Adjacent expectations（kanade に触れる時の順の合わせ）・決め D3
**Evidence**: design.md の「Modified Files」の kanade の行・「Open Questions / Risks」の 1 と 6

🔴 **Critical Issue 2**: 勧める使い方 `\q[はい,script:]` が、選ぶたびに `warn!(choice_script_empty)` を残す
**Concern**: 要件 2.1 と設計（ツールの説明・`areka-tools.md` の例・E2E）は、エージェントがゴーストを煩わせずに問う形として `\q[タイトル,script:]` を勧める。今の `steady_choice_script::begin` は、この形が選ばれるたびに `warn!` の `choice_script_empty` を 1 件残す（`steady_choice_script.rs` 37〜45 行）。設計はこれを範囲の外に置いた（OPEN QUESTION 3）。
**Impact**: エージェントの問いに利用者が答えるたびに、警告が `get_log` の warn／error の側と記録へ積まれる。「使われない引数」の警告を止める決め D4 と同じ理由（もう誤りではなく、正規の使い方である）が当てはまるのに、片方だけが残る。ログを見張るエージェントや開発者には、正常な動作が誤りに見える。
**Suggestion**: どうせ触る `steady_choice_script.rs` の中で、`choice_script_empty` を `info!` へ下げる（記録 1 件は残す。`begin` の doc の「どちらの結末でも記録を 1 件以上出す」を保つ）。決め D4 と並ぶ決めとして議論で確定し、要件 2.6 の隣に足すか、設計の決めとして残す。
**Traceability**: 要件 2.1・2.6・決め D4・要件 9.1／9.3（勧める例）
**Evidence**: design.md の「Boundary Commitments／Out of Boundary」の `choice_script_empty`・「Open Questions / Risks」の 3

🔴 **Critical Issue 3**: 引数の数の上限（`REFERENCES_CAP = 32`）は、要件に無い新しい振る舞いである
**Concern**: 要件 1.1・1.2・2.3 は「3 番目以降の引数を記録に含める」と書き、件数の上限を持たない。要件 7.2 は「種別ごと 256 KiB 以下・積んだばかりの記録は必ず残す」を求める。1 項目 1,024 字の切り詰め（7.3）だけでは、引数が多い 1 件が 256 KiB を超えうるので、2 つの要件は両立しない。設計は先頭の 32 個を残して残りを捨て、`refs_truncated=<n>` で示す形を足した（OPEN QUESTION 2）。これは要件の改めにあたる。
**Impact**: 決めないまま実装すると、要件 1.1／2.3 の「含める」と食い違う。試験（引数 33 個で 32 個と `dropped_references = 1`）が要件の裏付けを持たない。
**Suggestion**: 設計の議論で、要件 7 に「1 件の引数は先頭から 32 個まで・超えた数を答えに示す」を足すことを承認してもらう。設計の `const` の確かめ（`(3 + 32) × (1,024 × 4 + 15) ≤ 256 KiB`。1 件の最大は約 140 KiB）は、上限の根拠としてそのまま使える。数で切るのでなく 1 件のバイトの予算で切る案もあるが、答えの `refs_truncated` が分かりやすいので数の上限を推す。
**Traceability**: 要件 1.1・1.2・2.3・7.2・7.3
**Evidence**: design.md の「ResponseHistory」の Invariants と Implementation Notes・「Open Questions / Risks」の 2

## 重大でない指摘（議論で触れれば足りる）

- 待ちの期限は UI スレッドで登録した時点から数える。中継の `REPLY_WAIT`（10 秒）は要求を受けた時点から数えるので、余裕は受け口に溜まった時間の分だけ減る。`WAIT_CAP = 8 秒` の 2 秒の余裕で足りる見込みだが、文書には「最大 8 秒＋α」と書かず「10 秒の内に返る」と書く。
- 登録の `checked_through` は、照会に使った `Snapshot` の `latest_id` を使う（照会の後に読み直すと、その間に積まれた記録を見落とし、期限まで返らない）。タスクの Validation に 1 行足す。
- `Named`／`Canonical` の答えは、SHIORI との同期の往復が終わってから履歴に載る（一括の末尾のため）。SHIORI が遅いゴーストでは、エージェントが答えを受け取るのも遅れる。要件 6.4 を構造で守る代わりの遅れなので受け入れてよいが、`areka-tools.md` の節に 1 文書く。

## Design Strengths

1. **一次情報の点で拾い、判定を写さない**: 選択とアンカーは kanade の受理の腕に `Action::Answered` を末尾で 1 件足すだけで、棄却の道は今の `Vec::new()` のまま 0 件になる。マウスは 5 種別がすべて通る `send_mouse` の 1 か所で、送れた値の写しを積む。コードを読むと、`choice_drain`・`click.rs`・`drag.rs`・`wheel.rs`・`char_watch.rs` に触らずに要件 1.6・3.6・3.8・6.1・6.4 を構造で満たせる。
2. **待機の毎フレームに仕事を足さない待ち**: 毎フレーム起こす `McpLater` を使わず、起こす種別の集合（`wake_kinds`）と `wake_after` だけで起きる。待ちが無い間の追加は置き場の取り出し 1 回で、確保は 0。C36 の最優先（待機のメモリの対策）とぶつからない。

## Final Assessment

- **Decision**: **GO**（条件つき: 設計の議論で Critical Issue 1 の約束の改めと着地の順を決めてから、タスク生成へ進む）
- **Rationale**: 設計の構造はコードと合い、依存の向き・`windows` 不使用・並走の約束の大半を守っている。残る 3 件は、ウェーブの約束の改めとログの重さと上限の追認という、議論で決める点であり、設計の作り直しは要らない。
- **Next Steps**:
  1. `/kiro-design-discussion mcp-user-response` で 3 件を議題にする（1 は開発者の裁定と `sakura-raise-directive` のセッションとの順の合わせ、2 と 3 は推奨案の承認）。
  2. 決めを design.md（と要件 7 の 1 行）へ写す。
  3. `/kiro-spec-tasks mcp-user-response` へ進む。
