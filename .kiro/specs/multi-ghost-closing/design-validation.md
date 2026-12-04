# 設計の検証: multi-ghost-closing

- 対象: `.kiro/specs/multi-ghost-closing/design.md`（コミット `8b97d53a9` の時点）
- 照らした物: `requirements.md`・`research.md`・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`）と、設計が名指すコード（kanade の `msg.rs`・`schedule/{mod,steady,close,change,events,post_settle}.rs`、areka-session の `ghost_quit.rs`・`ghost_seats.rs`・`ghost_seats_shutdown.rs`・`ghost_switch_entry.rs`・`boot_resolve.rs`・`app_exit.rs`、本体の `menu/mod.rs`・`menu/captions.rs`、sylphya の `persist/mod.rs`）
- 進め方: 対話なし。決めが要る所は設計の議論の議題として下に挙げる。

## まとめ

設計は、止まりの判断を UI スレッドの 1 か所（`seat_closing`）に、App の範囲の記憶の書き手を 1 か所（`seat_roster`）に集め、kanade には `CloseReason` の値を 2 つ足すだけにしている。既存の席の表・降ろす順・OS の終了の期限の渡し方をそのまま使っており、方向は正しい。ただし、コードと突き合わせると、kanade の新しい段 `CloseAllPending` を足すときに直す所の一覧に漏れがある（このままだと `OnCloseAll` の返事が捨てられ、ゴーストが止まらない）。また「すべて終了」で先に止まったゴーストが「最後に使ったゴースト」の並びから消える流れになっている。どちらも設計の中で直せる大きさで、作りの方向を変える物ではない。

## 重大な指摘（3 件）

### 指摘 1: `Phase::CloseAllPending` を足すとき、相を並べた判定の漏れで `OnCloseAll` の返事が捨てられる

- **何が問題か**: 設計の Modified Files は `schedule/mod.rs` について「段の振り分けの腕・段の名前の表・`force_quit`」だけを挙げている。しかしコードでは、相を並べた判定のうち `awaits_reply`（`schedule/mod.rs` 679 行）と `can_send`（`schedule/post_settle.rs` 78 行）が `matches!` で書かれている。新しい相を足しても型の検査は通るが、判定は偽を返す。`awaits_reply` が偽だと、`OnCloseAll` の GET の返事は `unexpected_reply`（`mod.rs` 624 行）で捨てられる。`ClosePending` と同じく `CloseAllPending` にも期限が無いので、そのゴーストは止まらず、席も「止まりかけ」のまま残り、アプリが終わらない。SHIORI の失敗（`Failed`）を `Unloading{Fault}` へ倒す道も、同じ判定（617 行）を通る。網羅の `match` で書かれた `is_live_phase`・`phase_label` は型の検査が教えてくれるが、`matches!` の 2 か所は教えてくれない。
- **影響**: 最後の 1 体の「終了」・「すべて終了」で、1 体しか動かしていない今の使い方も含めてアプリが終わらなくなる（要件 2.1・2.3・2.4・11.1・11.2 を満たせない）。
- **直し方の案**: (a) 新しい相を足すなら、直す所に `awaits_reply`（`CloseAllPending` を応答待ちに入れる）・`can_send`（送れる相に入れる）・`is_live_phase`（偽）・`phase_label` を明記し、`close_all.rs` の兄弟テストに「`CloseAllPending` の返事が `dispatch_phase` まで届く」ことを `schedule::step` を通して確かめる 1 本を足す。(b) あるいは、新しい相を作らずに `ClosePending` を `ClosePending { then: Option<CloseReason> }`（`Some` なら `OnCloseAll` の返事待ち）に変える。すると、既存の `Phase::ClosePending` の型の照合がすべて型の検査で止まり、漏れを型の検査に見つけさせられる。どちらにするかを議論で決める。
- **要件**: 2.1, 2.3, 2.4, 11.1, 11.2
- **設計の箇所**: 「File Structure Plan > Modified Files > areka-kanade」の `schedule/mod.rs`・`schedule/types.rs`、「Components and Interfaces > `close_all.rs`・`events_close_all.rs`」

### 指摘 2: 「すべて終了」で先に止まったゴーストが「最後に使ったゴースト」の並びから消える

- **何が問題か**: 「すべて終了」では全部の席へ `UserAll` を送り、握手が終わった席から `on_seat_stopped` で 1 つずつ降ろす。設計の `on_seat_stopped` の「それ以外 → その席だけを降ろす（名簿の `remove_clean` か `fall`）」の腕には、「すべて終了の最中」の扱いが無い。`remove_clean` は要件 7.3（1 体だけの終了で並びから外す）のための操作で、最後の席が止まって `finish` が走る時点では、先に止まった席は名簿から消えている。`finish` は `Running` の項目だけを `areka.last.ghost` に書くので、並びは最後に止まった 1 体だけになる。
- **影響**: 要件 7.4（その終わりで止めたゴーストの並びを書く）と 8.1（次の起動で並びを全部戻す）を満たせない。SSP/2.9.42 の測り（requirements.md「SSP の測り」の 6: 「全て終了」の後の起動は 2 体の並びを戻した）とも食い違う。決定論テストの一覧にも、この組（「すべて終了」→ 次の起動で 2 体の並び）が無い。
- **直し方の案**: `SeatClosing` が、どの席に「すべて」（`UserAll`）を送ったかを覚えておく。`UserAll` で止まった席は、名簿の起動中の印からは外すが「最後に使ったゴースト」には残す（例: 名簿の項目に「きれいに止まった・並びに残す」の状態を足すか、`finish` を待つ `closed_for_all` の操作を足す）。`finish` はその項目も起きた順に並べて書く。ほぼ同時の「終了」で先に `User` を受けた席は、今の設計どおり 7.3 で外す。テストに「2 席で『すべて終了』→ `areka.last.ghost` が 2 体の並び」と「ほぼ同時の 2 件で先の 1 体だけが外れる」を足す。
- **要件**: 7.3, 7.4, 8.1, 2.6
- **設計の箇所**: 「Components and Interfaces > 席の止まりの判定 `seat_closing.rs`」の `on_seat_stopped`、「席の名簿 `seat_roster.rs`」の `finish`・`remove_clean`、「Testing Strategy」

### 指摘 3: 1 体の降ろしを UI スレッドで待つと、ほかのゴーストの台詞とアニメーションが止まる。代わりの案も、そのままでは取れないおそれがある

- **何が問題か**: 1 体の降ろしは UI スレッドで `ghost_seats::unseat` → `session.shutdown(..)` を呼び、SHIORI の後始末と seriko の join をその場で待つ（設計の「止まりの振り分け」と OPEN QUESTION 7）。待っている間はほかの席の描画とアニメーションが進まない。「すべて終了」では、先に別れの台詞を終えた席を降ろす間、まだ台詞を流しているほかの席も止まる。設計は「目に見えて止まるなら背景のスレッドへ移す」を代わりの案にしている。しかしセッションは non-send の置き場（`GhostSeats`）に入っており、`GhostSession` を別のスレッドへ渡せるとは限らない。
- **影響**: 要件 1.2（ほかのゴーストのアニメーション・台本の再生を止めない）と 2.9（別れの台詞を互いに待たせない）に、測らないまま反するおそれがある。後から直すと、降ろしの形を作り直すことになる。
- **直し方の案**: 議論で次のどちらかに決める。(a) 今の形のまま進め、`seat_unseated` の記録に所要の時間を載せ、許せる上限（例: 1 フレームぶん）を要件の検証の基準として設計に書く。あわせて、上限を超えたときに取る形（kanade が止まった後の join だけを分けて後のフレームへ回す、など `GhostSession` を別のスレッドへ渡さずに済む形）を今のうちに書いておく。(b) `GhostSession` のうち別のスレッドへ渡せる部分（join を待つ手）だけを切り出して背景で待つ形を、今の設計で決める。
- **要件**: 1.2, 2.9
- **設計の箇所**: 「System Flows > 止まりの振り分け」、「席の止まりの判定」の Responsibilities、「Open Questions / Risks」の 7

## 設計のよい所

1. **境界の引き方が既存の決めと合っていて、相手の持ち物を壊さない**: 「いつ `OnCloseAll` にするか」は UI の判定 1 か所、「どう握手するか」は kanade と分け、kanade は席の数を知らない。`CloseReason` は値を足すだけで、`User { scope }`・`System`・`KanadeMsg::CloseRequest` の形を保つ。コードで確かめると、`CloseReason` を網羅の `match` で照合しているのは `msg.rs` の `as_ref_str` だけで、ほかは `if let`／値の組み立てだけだった。同じウェーブの `extra-character-windows` が組み立てるテストを無傷に保てる見込みが立っている。切り替えの途中で `OnClose` を送り済みの段は、`change.rs` の `yield_to_close` が届いた理由を捨てて握手へ合流する。そのため要件 2.5（送り済みへ `OnCloseAll` を送らない）も、新しい仕組みを足さずに既存の道で満たせる。
2. **記憶の値の形が古い値と両立し、書き手を 1 か所にする理由が明確**: `|` で並べる形は、置き場の並び（`areka.baseware.roots`）と同じ前例に乗る。古い 1 つの値は 1 体の並びとしてそのまま読め、古い版が新しい値を読んでも残りの段へ倒れる。sylphya の書き込みが鍵ごとであることを根拠に、今 2 か所（`boot_resolve.rs` と席の記憶の書き手）から書かれている `areka.last.*` を名簿 1 か所に寄せる理由も、コードの事実に沿っている。

## そのほか（重大ではないが議論で触れる）

- `menu/captions.rs` の 1 行（OPEN QUESTION 1）は、要件の「Adjacent expectations」で「触らない」と約束したファイルに触る。タスクを作る前に、相手のセッションとの行の分け方を決めておくこと。
- 要件 9 に「5.」が 2 つある（OPEN QUESTION 5）。要件の側で後の方を 9.6 に直すと、設計の「9.5（後段）」の書き方が要らなくなる。
- `events::on_close` は `CloseReason::User` のときだけ Ref1・Ref2 を載せる。`UserAll` をそのまま渡すと Ref1・Ref2 が抜けるので、`OnClose` を組む所が必ず `one()` を通すことを、`close_all.rs` のテスト（204 の後の `OnClose` の Reference が `OnCloseAll` と同じ）で固めること（設計の Testing Strategy の 2.4 の項に含まれている）。

## 最終の判定

- **判定: GO（条件つき）**
- **理由**: 作りの方向（判定 1 か所・書き手 1 か所・kanade は値で受け身）は要件と steering に合っていて、根本の食い違いは無い。指摘 1 と 2 は設計の文と一覧を直せば済む具体的な漏れで、指摘 3 は決め方を議論で 1 つに定めれば進められる。
- **次の手順**:
  1. 設計の議論（`/kiro-design-discussion multi-ghost-closing`）で指摘 1〜3 と OPEN QUESTION 1〜9 を議題にし、design.md を直す。
  2. 直した design.md で `/kiro-spec-tasks multi-ghost-closing` へ進む。
