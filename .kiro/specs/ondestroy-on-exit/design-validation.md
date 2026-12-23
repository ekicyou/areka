# 設計の検証: ondestroy-on-exit

- 日付: 2026-12-23
- 対象: `design.md`（`e202f17`）・`requirements.md`（承認済み）・`research.md`
- 進め方: `kiro-validate-design` の手順（分析 → 重大な指摘 → 良い点 → GO／NO-GO）。対話なしで判定まで出した。
- 確かめ方: コードと文書を読んで突き合わせた。ビルドとテストは走らせていない。`research.md` の「47 本」「105 本」などの実行結果は再現していない。
- パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`session/`＝`crates/areka-session/src/`

## 設計の検証の要約

SHIORI を降ろす 8 か所を 1 つの入口に集め、`OnDestroy` と unload を同じ一括で送る設計は、今の `step` と殻の分け方に合う。8 か所のほかに unload の道は無く、要件 1〜8 の全項目に部品とテストが結び付いている。重大な指摘は、実装の順とテストの直しの範囲の 2 件で、どちらも設計の骨組みを変えずに直せる。

## 重大な指摘（2 件）

### 🔴 重大な指摘 1: 実装の順のままでは、既存のテストが手順 2〜4 の間ずっと落ちる

- **懸念**: 「Migration Strategy」は、手順 2 で `OnDestroy` を送り始め、既存のテストの期待値は手順 5 で直す。間に、Windows の実機で測る手順 4 がある。
- **影響**: `research.md` の実測では、areka-kanade だけで 47 本が落ちる。`/kiro-impl` は、既存のテストを含む全部の成功をタスクの完了の条件にする（`.claude/skills/kiro-impl/SKILL.md` 226 行目）。手順 2〜4 をタスクにすると、どれも完了にできない。新しい失敗が 47 本に紛れる心配もある。
- **提案**: 期待値と足場の直しを手順 2 に移し、動きを変えるタスクと同じタスクで済ませる。手順 5 には、経路のテストの追加だけを残す。5・6 の測りは、今のとおり文書の直しの前に行えばよい。
- **追跡**: 要件 8.3
- **根拠**: design.md「Migration Strategy」の 2〜5、「最初に測ること」の前書き

### 🔴 重大な指摘 2: 既存のテストの直しが、要件 8.3 の許す範囲を超える

- **懸念**: 要件 8.3 は、既存のテストで変える所を「`OnDestroy` の 1 回が増えることによる期待値と、それを受け取るためのテストの足場だけ」とする。設計は 3 種類目として「型と名前の変更に伴う直し」を足した。`ChangeRequest` を組む 12 か所、`accept_switch` を呼ぶ 2 か所、警告の名前を読む 2 か所が当たる。
- **影響**: このまま進めると、レビューと `/kiro-validate-impl` で要件違反と判定されうる。特に `other_ghost_notify_unreadable` の改名は、ほかのゴーストへの NOTIFY の記録の名前も変える。`OnDestroy` が 1 回増えることとは関係が無い。
- **提案**: 設計の話し合いで開発者の承認を得て、8.3 に「型の欄・引数・警告の名前の変更に合わせる直し」を足す。推すのはこの案である。承認されなければ改名をやめ、今の名前のまま `id` の欄でイベントを見分ける。型の欄と引数は要件 4.1 に要るので、その場合も 8.3 の読み方を確かめる。
- **追跡**: 要件 8.3・4.1・6.1
- **根拠**: design.md「既存のテストの直し（8.3）」の 3、「状態を読む NOTIFY」の「読めない返事」

## 小さな指摘（設計か実装のときに直せばよい）

1. **`helper_gone` だけでは、気づいた後の送出が残る瞬間がある**。shiori のアクターが手空きの確かめで手伝いの死を見つけると、`helper_exited` を記録し、`ShioriDown` を中継ごしに送る（`kanade/shiori/real.rs` の `report_exit_once`）。kanade がそれを読む前に、受信箱に先に在った台詞の終わりや強制の終了を読むと、`State::helper_gone` は偽のままで `OnDestroy` を送る。往復はすぐ失敗し、`on_destroy_failed` を 1 件残して止まるだけで、害は無い。`kanade/actor.rs` 394 行目のコメントは、受信箱の初めに旗を写さない理由を書いている。設計は「気づいた」を「kanade が知らせを読んだ」と定め、この残りを書くとよい。
2. **「Error Handling」の表に、`OnDestroy` より前の打ち切りが無い**。強制の終了で `OnClose` の通知の途中に 3 秒に達するか手伝いが死ぬと、同じ一括の `OnDestroy` は終わった手伝いへ送られる。段の語は `on_close_notify` で、`on_destroy_failed` も 1 件残る。unload へ進む動きは正しい。
3. **読み直しの `OnDestroy(reload)` で増える記録は 2 種類ある**。設計は `shiori_error_response` だけを挙げる。同じ腕を通るので、読めない返事では `notify_reply_unreadable` も出る（`crates/areka-shiori-client/src/client.rs` 406〜417 行目）。
4. **SHIORI/4 の負の状態が表に無い**。`ShioriError::Abi` は読めない返事ではなく `Err` として戻り（`client.rs` 418 行目、`shiori4.rs` 30 行目）、`shiori_error_response` になる。要件 6.1 は満たす。
5. **テストの `Recorder` と `BoxedBackend` が、状態を読む口を中身へ渡さない**（`crates/areka-ghost/tests/ghost/recorder.rs` 111・238 行目）。既定の実装を通って状態を読まない NOTIFY に落ちるので、本物の SHIORI を記録する `snapshot_capture_test.rs` では `OnDestroy` へのエラー応答が見えない。落ちるテストは無いが、2 つに委譲を足すとよい。
6. **「追加イベントなし」という記録と説明が事実と違ってくる**。`kanade/schedule/close.rs` 63・72 行目（72 行目は実際のログの文）と、`crates/areka-kanade/tests/kanade/close_test.rs` 12 行目。同じ `close.rs` の 20・141 行目の「`Unloading{Quit}`＋`ShioriUnload`」も直す。設計の「ソースの説明」には無い。
7. **網羅台帳の `OnCloseAll` の行も、OS のセッションの終了で送る並びを `OnCloseAll→OnClose` と書いている**（`doc/ukadoc-coverage/ledger/shiori.toml` 1893 行目）。要件 7.2 が名指すのは `OnClose` の行だけだが、同じ文なので合わせて直すとよい。
8. **`enter` の事前条件とテストの書き方が合わない**。事前条件は「`Unloading`・`Stopped` でない」とする。一方、`force_quit` は相を見ず、経路 5 のテストは「全部の相から」と書く。殻では降ろす一括が 1 つの処理で終わるので、実際には起きない。テストの範囲を「降ろす前の全部の相」と書けばよい。

## 実物との突き合わせ

| 設計の主張 | 確かめた物 | 結果 |
|---|---|---|
| 降ろす指示を作るのは 8 か所だけ | `Action::ShioriUnload`・`ShioriMsg::Unload`・`request_clean_shutdown` の全検索 | 合う。`close.rs` 76・180、`change.rs` 203・277・333、`mod.rs` 526・542・566。送る所は `actor.rs` 865 の 1 か所 |
| 強制の終了を送るのは 1 か所 | `crates/areka-ghost/src/runtime.rs` 357 | 合う。起動の失敗と切り替えの後始末も同じ `shutdown` を通る |
| 交代モードの表示の切り替えは降ろさない | `session/ghost_swap/handover_tests.rs`、§8 の 566・567 行目 | 合う。経路の漏れではない |
| 4.3・4.4 の場合、`State::change` は空 | `change.rs` の `on_change_ghost`・`consume_pending`・`quit_dropping_pending`・`yield_to_close`・`cancel_by_user_break` | 合う。保留中と断った後は空で、取りやめでは取り出される。`raise_event` が偽なら、`State::change` を置くのと降ろす相へ移るのが同じ `step` なので、`AlreadySent` は残らない |
| `AlreadySent` を渡すのは `OnDestroy(reload)` を送った後だけ | `session/reload.rs` の `poll_destroy`・`start_switch` | 合う。`NotSent`・`Left`・kanade の停止は `start_switch` に来ない |
| `helper_gone` を見る必要がある | `actor.rs` 394〜403、`mod.rs` の選択肢・アンカー・クリックの免除 | 合う。免除された失敗の後は会話が続く。小さな指摘の 1 の瞬間だけが残る |
| `post_settle` は `OnDestroy` の前に並べる | `post_settle.rs` の `settle_shutdown`、`balloon_events.rs` の `after_talk_done` | 合う。`OnDestroy` と unload の間に入れる処理は無い |
| `execute_batch` の `state` は `step` の後の状態で、最後の返事だけを入れ直す | `actor.rs` の `drive_translating`・`execute_batch` | 合う。`OnDestroy` の失敗は `step` に届かず、原因は変わらない |
| 状態を読む NOTIFY は 2.x でも使える | `client.rs` の `read_notify_status`、`shiori2.rs` の `route`・`parse_response` | 合う。`OnDestroy` は `GET Sentence` で送る。2.x の `ErrorLevel` は読まず、番号だけで判定する |
| 返事ごとの扱い | 同上 | 204 と 2xx は成功で記録なし。400・500 番台と 3.0 の `ErrorLevel` は `Err`。読めない返事は警告 1 件で成功。台本は捨てる |
| 失敗の記録は抜けも重なりも無い | `round_trip_folding`、`run_shiori_loop`、`round_trip` | 合う。エラー応答は先に `Notified` へ写るので `on_destroy_failed` と重ならない。`helper_exited` などが並ぶ場合は、設計の表が役割の違いを書いている |
| 打ち切りの後の unload は待たない | `lifecycle.rs` の `request_clean_shutdown_within` | 合う。終了を観測済みなら送らずに戻る |
| `ChangeRequest` を組むのは本番 1・テスト 12、`accept_switch` の呼び手は本番 2・テスト 2 | 全検索 | 合う。欄を分解する形の `match` は無い |
| `TermCause` を余さず分ける所 | `types.rs` の `label`、`actor_stop.rs` の `stop_cause_of` | 値は 6 つで、設計の一覧と合う。値を足さないので直しは要らない |
| 台本に無い NOTIFY で panic する偽の SHIORI | areka-kanade の外にある `ShioriBackend` の実装の `notify`（kanade の中のテストは `research.md` の実測に含まれるので見ていない） | 降ろす道で当たるのは設計の 2 つ。`CountingShioriBackend` も表に無い名前で panic するが、`shutdown` が先に印（`armed`）を下ろすので、降ろすときは中身の足場へ渡る |
| 行数 | 設計の表のファイルを `wc -l` で数えた | 合う。見込みはどれも 1,000 行以下 |
| `HoldAt::Notify("OnDestroy")` で固まる場面を作れる | `spine_hold_support.rs`、`session_end_deadline_tests.rs` の `assert_cut_at` | 合う。固まる判定は台本を引く前なので、足場の既定の答えと両立する |
| §8 の直す行 | 330・342・345・355・368・551・569 行目 | 合う |

## 良い点

1. **判断が 1 か所に集まり、消し忘れる状態を増やさない**。原因は 6 つの値を全部書いて決め、「送ってある」は受理した要求と一緒に運ぶ。読み直しが成立しなかった場合も、後始末なしで正しく送る。
2. **失敗の扱いが今の作りの性質で成り立つ**。最後の返事だけを入れ直す決まりを使うので、`OnDestroy` の失敗が終わり方を変える道が無い。エラー応答・往復の失敗・打ち切りのそれぞれに、残る記録の名前と件数が書いてある。

## 判定

**GO**

- **理由**: unload の道の漏れも、要件を満たせない部品も見つからなかった。2 件の重大な指摘は、実装の順と要件 8.3 の文を設計の話し合いで決めれば済む。
- **次にすること**:
  1. 指摘 1 のとおり、実装の順を直す。
  2. 指摘 2 で、8.3 に足す文か、改名をやめるかを開発者が決める。
  3. 小さな指摘の 1〜8 を設計に反映し、`/kiro-spec-tasks ondestroy-on-exit` へ進む。
- **残る不明**: SSP の並び（測ること 1〜4）、Windows でのテスト、3 秒に収まるか。SSP の並びが違えば止めて報告する、という設計の決めでよい。
