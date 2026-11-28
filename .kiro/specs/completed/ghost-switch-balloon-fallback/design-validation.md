# 設計の検証: ghost-switch-balloon-fallback

- 測った時点: worktree `claude/kiro-start-ghost-switch-balloon-fallback-3441db`（設計の生成のコミット `05503394`）
- 入力: `spec.json`（ja）・`requirements.md`・`design.md`・`research.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C29 の ⑤ と同じウェーブの約束）
- 方法: 設計が挙げる場所を、コードを Read／Grep して突き合わせた（ビルド・テストは回していない）。

## 設計の検証の要約

設計は、純粋な鎖 `boot_resolve::resolve_balloon` と口 `resolve_balloon_for_ghost` の署名を変えずに、`boot_config.rs` に「鎖が `NoBalloon` を返したときだけ最後の段を見る」包みを 1 つ足す形で、要件 1〜7 を漏れなく割り当てている。挙げた行番号・署名・既存の記録・テストの呼び出し数はコードと合い、触るファイルは同じウェーブの境界と 1,000 行の上限の内に収まる。残る点は、記録の件数の約束（要件 4.1・4.4）の読み方の 2 つで、どちらも設計の討議で決めれば足り、形を組み直す必要は無い。

### 突き合わせた事実（どれも設計の記述と一致）

- `ghost_switch.rs`（968 行）: `switch_to` 638 行目・`switch_to_default` 743 行目・`boot_into` 816 行目・`resolve_balloon_for_ghost` の呼び出し 850 行目・`failed("balloon", …)` 857 行目・`ctx.current = CurrentGhost { … }` 883 行目（成功のときだけ）。`boot_into` の呼び手は `switch_to_default`（774 行目）と `ghost_switch_between.rs` 60 行目の 2 か所だけ。
- `BootContext.current.balloon` を書き換えるのは `boot_into` の成功と `hooks::set_current_balloon`（`hooks.rs` 86 行目・経路 `Memory`）だけ。⇒ 要件 1.5 の「切り替えを始める前のバルーン」は構造で成り立つ。
- `boot_config.rs`（621 行）: `resolve_boot_with` 206 行目・バルーンの腕 328〜343 行目（341 行目が `resolve_balloon_for_ghost`・343 行目で `AlertScene::BalloonMissing`）・`balloon_resolved` 344 行目・`resolve_balloon_for_ghost` 422 行目。
- `boot_resolve.rs`（756 行）: 定数 32・34 行目・`BalloonRoute` 54 行目・`NoBalloon` は候補が空のときだけ 332 行目で返る・`LastUsed::record` 646 行目（`remembered` 711 行目が `Argv` だけを書かない）。
- `BalloonRoute` を網羅する `match` は本番に無い（`hooks.rs` 87 行目・テストの支えの 3 か所の構築と `==` だけ）。`tools/package.ps1` が読むのは `route=Companion` だけ（154 行目）。腕を足して壊れる読み手は無い。
- `resolve_balloon_for_ghost` のテストの呼び出しは 7 か所（設計の主張どおり）。署名を保つので書き換えは 0。
- `FakeShiori::BalloonMissing`（`ghost_switch_test_support.rs` 82・328 行目）はバルーンの根を実在しない場所にする結線の失敗で、候補 0 の失敗ではない。最後の段を足してもこれを使う今のテスト（本体の `main_session_mark_fallback_tests.rs`・`mcp_tests.rs`）の道は変わらない。
- 候補 0 の切り替えの失敗（段 `balloon`）を前提にした今のテストは無い（Grep で 0 件）。
- 1,000 行の見積り: `ghost_switch.rs` は文脈の取り出し（rustfmt で +2）・呼び出しの腕（−1）・`use` の折り返し（+3）・兄弟テストの宣言（+4）でおよそ 976 行。`boot_config.rs` は口・語彙・表示・記録で 750 行前後、`boot_resolve.rs` は 790 行前後。どれも上限の内。
- 同じウェーブの境界: 触るファイルは `crates/areka-session/src/{ghost_switch,boot_config,boot_resolve}.rs` とその兄弟のテスト（新しい兄弟 2 本を含む）・`crates/areka/tests/startup_install_real_run.rs`・`doc/COMPAT_ARCHITECTURE.md` §8 の自分の行（408 行目）だけで、roadmap の C29 ⑤ の行と一致する。`alert.rs`・`ghost_switch_test_support.rs`・`ghost_session.rs`（⑧ の約束）には触らない。
- 実機の試験の 1 本目: 入れる書庫 `konnoyayame.nar` は `balloon` 系の鍵を持たず、根の emo2 は `emo2-kakukaku` を中に持つ。写しを外せば経路 `CallGhost` の起動が候補 0 になり、最後の段（`DefaultGhost`）で `emo2-kakukaku` に決まる＝設計の確かめ（13）と合う。

## 重大な指摘

### 🔴 重大な指摘 1: 起動で決まらないときのエラーが 2 件になる（要件 4.4 の「1 件」との食い違い）

**懸念**: 設計（前提 A1）は起動で決まらないとき `error!(boot_balloon_unresolved)` を新しく 1 件残し、続く告知 `alert::raise` の `error!(event = "alert")`（`crates/areka-session/src/alert.rs` 306〜313 行目・必ず 1 件）も今のまま残す。起動を止める 1 回の失敗で `error!` が 2 行になり、要件 4.4 の「エラーの記録を 1 回の決めにつき 1 件残し」を字面どおりには満たさない。切り替えの側は要件が「今の `ghost_switch_boot_failed` をこの 1 件とする」と既存の行を充てているのに、起動の側は新しい行を足す非対称もある。
**影響**: 理由（`reason`）を `alert` の行へ載せるには `AlertScene::BalloonMissing` の形か `alert.rs` を変える必要があり、同じウェーブの境界（`alert.rs` は触ってよいファイルに無い）と要件の範囲外（告知の文面と出し方）に当たる。決めないまま実装に入ると、件数を固定するテスト（要件 5.4）の数え方が担当者ごとに割れる。
**提案**: 討議で前提 A1 を確定する。推奨は「`boot_balloon_unresolved` を 4.4 の 1 件（決めの記録）とし、`alert` の行は告知の記録として件数の約束の外に置く」と要件 4.4 の読みを design に明記すること（境界を守り、理由を grep で追える）。テスト 7 は `boot_balloon_unresolved` がちょうど 1 件であることだけを数え、`alert` は数えないと書く。
**追跡**: 要件 4.4・4.5・5.4・2.2
**根拠**: design.md「記録の契約」の表・「BootCallSite」の 3 つ目の項・「前提と未決」の A1

### 🔴 重大な指摘 2: 起こすゴースト自身の鎖が出す「見つからない」の警告の扱いが書かれていない（要件 4.1）

**懸念**: 要件 4.1 は「警告の記録を 1 回の決めにつき 1 件だけ」とし、数えない例外を「既定のゴーストのバルーンを決める鎖が今出している記録」だけに置く。ところが鎖が `NoBalloon` を返す前に、**起こすゴースト（切替先・起動するゴースト）自身**の鎖も、記憶・descript の 2 鍵・同梱が当たらなければ `last_balloon_not_found`・`descript_balloon_not_found`・`companion_balloon_not_found` の `warn!` を出す（`boot_resolve.rs` 286〜325 行目）。brief の典型の場面（前に根のバルーンで動いていたゴーストの、根のバルーンが消えた）では、記憶が当たらない警告 1 件＋`last_resort_balloon_used` 1 件＝警告 2 件になる。設計の事後条件とテスト（1・9）は `last_resort_balloon_used` の件数しか数えず、この 2 件目をどう扱うかを書いていない。
**影響**: 「1 件だけ」を警告の総数と読む担当者は、記憶を植えた場面のテストで赤を出すか、今の鎖の記録を消しにかかる（要件 1.2・5.5 の「今のまま」に反する）。読み方が割れたまま実装に入ると、後の `shell-companion-balloon`・`dev-folder-alias` が同じ記録を触るときに檻の意図が読めない。
**提案**: design の「記録の契約」と LastResortResolver の事後条件に「起こすゴースト自身の鎖が今出している `*_not_found` の警告も今のまま出し、4.1 の 1 件に数えない（数えるのは `last_resort_balloon_used` だけ）」と書き、討議で要件 4.1 の例外をこの読みへ広げてよいかを確かめる。テストに、記憶を植えた切替先（`plant_last_balloon`）で `last_balloon_not_found` が今どおり 1 件・`last_resort_balloon_used` が 1 件の場面を 1 本足すと、檻が意図を表す。
**追跡**: 要件 4.1・1.2・5.4・5.5
**根拠**: design.md「LastResortResolver」の Postconditions・「記録の契約」の表・Testing Strategy の 1・9

## 設計の強み

1. **最後の段を鎖の外の包みに置いた判断が、決めたこと 1 を構造で守る。** 今のバルーンも既定のゴーストのバルーンも候補の一覧 `listed` に入る道が無く、`switching_does_not_see_the_balloon_inside_the_previous_ghost` などの今のテストを書き換えずに保てる。候補があるときは既定のゴーストの鎖を回さないので、余計な記録も出ない（案 B を退けた理由が具体的で正しい）。
2. **既存の継ぎ目を最大限に使い、足すものが小さい。** 今のバルーンは `boot_into` が既に取り出している文脈から 1 つ増やすだけで届き、記憶を書かない分岐は `Argv` の今の分岐を `BalloonRoute::writes_memory` 1 か所へ広げるだけ。`ghost_switch.rs` の差分は呼び出しと宣言に抑えられ、上限 1,000 行の内に収まる。

## 最終判定

**判定: GO**

**理由**: 境界・依存の向き・行の上限・既存の記録とテストの保持はどれもコードで裏づけられ、実装の道筋ははっきりしている。重大な指摘の 2 つは記録の件数の約束の読み方で、design に一文ずつ書き足す（と討議で確かめる）だけで解け、形の組み直しは要らない。

**次の手順**:
1. 設計の討議（`/kiro-design-discussion ghost-switch-balloon-fallback`）で、指摘 1（前提 A1）と指摘 2 を議題にし、決めた読みを design.md の「記録の契約」と Testing Strategy へ反映する。
2. 前提 A2〜A4 も同じ討議で確定する。
3. その後 `/kiro-spec-tasks ghost-switch-balloon-fallback` でタスクを起こす。

### 実装の段への申し送り（重大ではない）

- `last_used_recorded` の文面を書き替えるときは、本体の `crates/areka/src/session_tests/boot_resolve_mark_text_tests.rs` が「書きました」「書き換えました」を含まないことを確かめている（83 行目）。新しい `last_used_skipped_last_resort` の文面も同じ語を避ける。
- `resolve_boot_with` の `.map_err(...)?` は今 2 つの腕の共通の `NoBalloon` に掛かっている。新しい口は `BalloonUnresolved` を返すので、引数の腕（失敗しない）と分けて組み直す必要がある（署名は変わらない）。
