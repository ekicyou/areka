# 設計検証レポート: surface-restore-event

- 検証日: 2026-12-23
- 対象: `design.md`・`requirements.md`・`research.md`・`spec.json`
- 方法: 設計の状態の移り方を、今のソースと 1 件ずつ突き合わせた。Linux の環境なので、ビルドもテストも実行していない。以下はすべてコードの読み取りによる。

## 要約

知らせを「今の状態」1 件にまとめ、送るかどうかを kanade の 1 か所で決める作りは、今のクレートの分け方と往復の決まりに合う。下の「たどった順」の範囲では、間違って送る場面も、送るべき分を落とす場面も見つからなかった。直すべき点は 1 件で、`OnBalloonTimeout` に台本を返すゴーストでは、取り消しの記録が必ず抜ける。

## 重大な指摘

### 🔴 1. 時間切れや閉じた直後の返事で待ちが取り消されると、記録が残らない

- **問題**: 帳簿を閉じるときの記録は、`wait_start` が時刻を返すときだけ理由を書く。`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` に台本を返すゴーストでは、その返事のトークが始まる時点で、kanade の事実はまだ `Showing` か `ended_at` なしになる（時間切れでは毎回、閉じた後と中断の後ではほとんどの場合）。このため `next_talk_started` が書かれない。
- **順序の根拠**: 時間切れの知らせはバルーンの可視性の相で送られ（`crates/areka-runtime/src/balloon_visibility_phase.rs:906`）、`StageFacts` は同じフレームの最後の届けの相で送られる（`crates/areka-runtime/src/frame.rs:286`・`:345`）。kanade は 1 件のメッセージから始まる往復を、台本の再生の開始まで続けて処理する（`crates/areka-kanade/src/actor.rs:340-408` の `drive_translating`）。その間に届いた事実は受信箱に残る。時間切れでは、知らせが先に受信箱へ入るので、毎回こうなる。
- **影響**: 画面ではバルーンが消えて待ちが始まっているのに、取り消した理由が残らない。要件 4.4 を満たさず、「表情が戻らない原因を記録で調べる」という要件 4 の目的も果たせない。送る・送らないの答えは正しい。
- **提案**: 「閉じるときの記録」の条件を次に替える。`over` で、事実のトークが帳簿と同じで、バルーンが `NotShown` でなければ（`Showing` でも `ended_at` なしでも）、渡された理由を書く。`NotShown` か事実のトークが違えば `no_balloon`、`over` でなければ書かない。`surface_restore_cancel_tests.rs` に「`N` が `Showing` のまま `BalloonTimeout` → 台本の返事 → `next_talk_started` が 1 回」と、`OnBalloonBreak` の返事の同じ場面を足す。「知らせの順と答え」の表の最後の行にも、記録の答えを書く。
- **関係する要件**: 2.1、4.4
- **設計の場所**: 「surface_restore」の「閉じるときの記録」、「知らせの順と答え」

## たどった順

| 場面 | 結果 | 確かめた所 |
| --- | --- | --- |
| 前のバルーンが出ている間に、表情だけのトークが始まる | 送らない。全消しはフレームの頭の相で当たり、可視性の相が同じフレームで隠す。始まりの知らせだけが先に効いたフレームは、全消しの時刻との比べで見分けられる | `areka-emo-text/src/actor_held.rs` の `advance`、`frame.rs:232`・`:286`、`balloon_visibility_decision.rs` の `decide_content` |
| 全消しの時刻と始まりの時刻が一致するか | 一致する。追記でない台本では、全消しが先頭の合図になる | `areka-sakura/src/compile.rs:490-499`、`areka-runtime/src/talk_lifecycle.rs` の `emit` |
| 話の途中のダブルクリック | 止まった時刻から数えて送る。`OnBalloonBreak` に台本が返れば取り消す（記録は指摘 1） | `schedule/user_break.rs`、`schedule/balloon_events.rs` の `after_talk_done` |
| `\b[-1]` で隠した台詞 | トークの終わりから数えて送る | `track` の行 5・7 |
| 台詞を含む `OnSurfaceRestore` の返事 | 繰り返さない。翻訳を通っても `ActiveTalk.origin` は変わらない | `schedule/mod.rs:165-188`、`schedule/translate.rs` の `on_done` |
| 名指しの `OnSurfaceRestore`（`\![raise]`・SSTP・ほかのゴースト） | ふつうのトークとして扱う。出どころが別の固定の語になる | `actor.rs:544-560` |
| 交代モードの畳み | 畳んだ時点で消えたことになる。箱の字も隠れる | `areka-input/src/user_break.rs:392`、`ghost_swap/windows.rs:50` |
| 往復の途中のクリックと、新しいトーク | 受信箱で待つので、`OnSurfaceRestore` の返事が後から割り込まない | `actor.rs` の `drive_translating` |
| 台本の待ち行列・post の完了と同じ秒に重なる | GET が在る一括では、列の開始も完了の通知も次へ回る。GET は 2 本にならない | `schedule/post_settle.rs` の `settle` |
| SHIORI だけの読み直し | `OnDestroy` の NOTIFY で取り消す。`ondestroy-on-exit` の後も、終了では `unloading` が先に当たる | `areka-session/src/reload.rs:448-480`、`schedule/talk_gap.rs` |
| 送り出しの台詞の中断 | `State::change` が空になって定常へ戻るので、帳簿が残り、15 秒後に送る | `schedule/change.rs:349-357` |

ビルドとテストへの影響も確かめた。

- `KanadeMsg`・`Input` を全部の腕で分けるのは `actor.rs` と `schedule/mod.rs` で、設計に入っている。
- `SessionHooks` を全欄で組むのは `NO_BODY` と `HOOKS` の 2 か所で、テストは `..NO_BODY` を使う。
- 毎フレームの相の知らせで赤になりうるテストは、設計の 3 本で足りる。`frame_shell_box_integration_tests.rs` は、その 1 本の `balloon_reports` を使っている。
- 行数は合う。`actor.rs` は、`research.md` の見積もりのほかの設計の分を足しても 994 行で収まる。

## 軽い指摘

| 番号 | 内容 | 直し方 |
| --- | --- | --- |
| m1 | 毎秒 200 で空の台本を返すゴースト（M8）では、`no_balloon` の `info!` が毎秒 1 行出る。要件 4.5 には反しないが、ログが増える | 空の台本のトークは記録しないか `debug!` に下げると決め、要件 4.4 に例外を書く |
| m2 | M8 が外れたときの直し方が、そのままでは動かない。`after_idle_second` は `origin` が `OnSecondChange` でなければ何もしない。トークの完了では `after_talk_done` も GET を足しうるので、一括に GET が 2 本並ぶおそれがある | 判断だけを別の関数に分け、完了の側は `after_talk_done` の後、一括に往復が無いときだけ呼ぶと書く |
| m3 | `restart_stage_facts` は「今のトークの始まり」を `skip_until` に入れる。受信端に残った古いトークの始まりは、それより後なので新しい kanade へ渡る。番号が偶然同じときだけ、取り違える | `skip_until` に、古い実行系を降ろした後の `dola::now()` を入れる |
| m4 | GET を `surface_restore.rs` の中で組むので、`events_tests.rs` の `every_construction_function_returns_an_allowed_static_id` の一覧に入らない。許す名前の表との食い違いを見つけるテストが無い | `surface_restore_tests.rs` で、送った ID が `is_allowed_event_id` を満たすことを確かめる |
| m5 | 「文書」の節に、`roadmap-draft.md` の `owner_count` の登記が無い。`roadmap.md` の決まりでは、`owner` と一緒に実装の始まりで行う | 「文書」とタスクの 1 番目に足す |

## 設計の強み

- **順序に頼らない**: 知らせが増分でなく今の状態を運び、帳簿は最後の 1 件から毎回答えを出す。`TalkDone` と画面の知らせのどちらが先でも、送る時刻が変わらない。
- **測りが外れたときの直し方が具体的である**: M1〜M8 のそれぞれに、直す行と欄が書いてある。骨組みに関わる M5 の 1 つの場合だけは、止めて報告すると決めている。

## 判定

**GO（条件つき）**

- **理由**: 構造の食い違いは無く、要件ごとに実現する所がある。指摘 1 は記録の条件 1 つとテスト 2 件の直しで済み、送る・送らないの判断には影響しない。
- **条件**: タスク分解の前に、指摘 1 を `design.md` に反映する。
- **残る危険**: M1〜M8 は未確認である。設計のとおり、測ることを最初のタスクに置く。

## 次の手順

1. 設計の議論で指摘 1 を反映し、m1〜m5 を採るかを決める。設計が挙げた「未決と仮定」の 7 件も、ここで確かめる。
2. `/kiro-spec-tasks surface-restore-event` でタスクへ分ける。
