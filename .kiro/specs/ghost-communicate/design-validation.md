# 設計の検証: ghost-communicate

- 検証した日: 2026-12-23
- 対象: `design.md`・`requirements.md`・`research.md`・`spec.json`・steering（`roadmap.md` の「文書だけのウェーブの約束」と「分け合う所」）
- 比べた設計: `shiori-capability-notify`・`key-press-event`・`sakura-time-critical`・`ondestroy-on-exit`・`makoto-dll-host`・`property-catalog-lists`・`currentghost-property-others`・`ghost-material-metadata`（名前と共有する型の検索が中心で、全文は読んでいない）
- 調べ方: 設計が挙げた道を今のコードでたどった。Linux のコンテナなので、ビルド・テスト・SSP の測りはどれも実行していない。結果はすべて、コードを読んだだけのものである。
- パスの省略は `design.md` と同じ（`kanade/`・`session/`・`client/`）。

## 設計レビューの要約

判定は **GO** である。宛先を台本と一緒に運んで `TalkDone` で送る骨組みは、ふつうの台詞・別れの台詞・送り出しの台詞・待つ列の台本のどれでも、今のコードの順と合う。直す所は、判定の表の抜け 1 つ、起動中に届いた顔ぶれの扱い、ほかの設計との引数の食い違いの 3 件で、どれも骨組みを変えずに `design.md` の追記で直せる。

## 重大な問題

3 件とも GO を妨げないが、タスク分解の前に `design.md` を直す。

### 🔴 1. 引き継いだ選択肢を早く選ぶと、選択肢のある台本でも送ってしまう

- **問題**: 設計は「選択肢のある台本は `ChoiceWaiting` で控えを捨てる。このため、選んだ後に台本が終わりまで進んでも送らない」と書く。`ChoiceWaiting` が 1 度も出ない道が在る。
- **根拠**:
  1. 選択肢を待つ間に `\C` で始まる台本が来ると、`kanade/schedule/choice_carry.rs` の `settle` が、待ちの帳簿を `Waiting`・`reached: false` で新しいトークへ移す。
  2. 新しいトークが区切りに着く前でも、`steady.rs` の `on_choice` は選択を受け付ける（`reached` を見ない）。返事が 204 なら、`on_cascade_reply` は `ResolveChoice` だけを返す。
  3. `crates/areka-sakura/src/drive.rs` の `on_carried_choice` は選択を覚え、`settle_after_tick` が区切りに着いた時に、待ちを知らせずに解く（同じファイルの説明にも「待ちを知らせずに」とある）。その後 `TalkDone` が `Ended` で来る。
  4. `verdict` の表は 1 行目に当たり、知らせを出す。
- **影響**: 要件 2.4 と決め 3 に反する。起きるのは、`\C` の台本に宛先が付き、表示の途中で選ばれ、返事が 204 のときだけである。
- **直し方**: `verdict` の表に「一括に、そのトークの `ResolveChoice` が在る → 捨てる（`choice`）」の行を、`TalkDone` の行と並べて足す。`after_route` は一括を受け取るので、形は変わらない。`communicate_tests.rs` に「引き継いだ選択肢を区切りの前に選び、204 が返る」場合を足す。
- **要件**: 1.2・2.4・6.3・8.2　**設計の場所**: 「宛先の控えの一生」

### 🔴 2. 起動の間に届いた顔ぶれは、最新の 1 つにまとまらない

- **問題**: 設計は「何度変わっても、最後の 1 つで済む」と書く。これは切り替えの相の間には成り立つが、起動の間には成り立たない。
- **根拠**: 殻は受信箱を 1 通ずつ処理し、`Boot` の 1 通は `drive_translating`（`kanade/actor.rs:336`）の中で定常に入るまで回り続ける。起動の間に届いた `KanadeMsg::Lineup` は受信箱に残り、`waiting` には入らない。定常に入った後で 1 通ずつ `on_lineup` へ渡り、どれも `sent` と違うので、そのたびに送る。起動時に A・B・C を続けて起こすと、A には起動の通知の後に「B」「B と C」の 2 件が届く。
- **影響**: 最後の中身は正しいが、要件 5.9 の「その時点の顔ぶれを 1 度送る」とは違う。このままテストを書くと、起動の場合だけ通らない。
- **関連する穴**: `on_lineup` は `sent`（既定は空）と比べる。`boot_notice` より前に空の顔ぶれが届くと「違いなし」になり、その後で古い `config.lineup` を送ったままになる。今の殻ではこの順は起きないが、`step` を直に呼ぶテストでは起き、殻の動きが変われば表に出る。
- **直し方**: 次の 2 つを書く。
  - 起動の間の分は、変わった回数だけ届くと「残る弱さ」に書き、要件 5.9 の文を合わせるかを設計の話し合いで決める（推奨: 害が無いので、まとめる仕組みは足さない）。遅らせた通知のテストは切り替えの相で行う（今の設計の Unit Tests 6 のとおり）。
  - `State` を作るときか `boot_notice` の前は、`config.lineup` と比べる。または、まだ 1 度も送っていなければ必ず `waiting` に置く。
- **要件**: 5.2・5.9・8.2　**設計の場所**: 「主な決め」の議題 12・「LineupNotice」

### 🔴 3. 起動の引数の束が、先に `main` に入った設計と食い違う

- **問題**: 設計は `BootParts` を `makoto-dll-host` とだけ合わせ、「`boot_with_gate` は残す」と書く。同じ関数を、ほかの設計が別の形に変える。
- **根拠**: `property-catalog-lists`（設計 353〜365 行）は、最後の引数 `gate` を `hooks: BootHooks` に替える。`currentghost-property-others`（667 行）は、引数 `props: GhostPropsWiring` を足す。`system-property-values`（203・681 行）も `BootHooks` を使う。前の 2 つは `makoto-dll-host` より先に `main` に入っている（コミット `7d057c1`・`16a6ec3`、後が `6a19a56`）。`design.md` の「ほかの spec との順」の `property-catalog-lists` と `currentghost-property-others` の行に、この引数の話が無い。
- **影響**: 「文書だけのウェーブの約束」⑷（先に設計が `main` に入った方の決めに従う）に反する。後に実装する側が、`BootParts` の欄の `gate` と `BootHooks` のどちらを残すかで手が止まる。
- **直し方**: `BootParts` の欄を「その時点の `boot_with_gate` の引数の全部と `lineup`」と書き、`BootHooks` が在れば `gate` の代わりに `hooks` を、`GhostPropsWiring` が在れば `props` を欄にすると決める。表の 2 行と `system-property-values` の行に書き足す。
- **要件**: 5.1　**設計の場所**: 「変えるファイル（本番）」・「起動への渡し方」・「ほかの spec との順」

## 良い所

- **決着を付ける所の選び方**: 席に届く `Ended` は置き換えでも同じ形で来るので、終わり方を知る kanade の `TalkDone` で決めている。知らせを一括の先頭に置くので、`execute_batch` が先頭から順に実行する今の決まりだけで、SHIORI を降ろす前・`Stopped` の前に UI へ出る。
- **顔ぶれを差分でなく全体で配ること**: 毎回その時点の全員を渡すので、切り替えの途中に配らなくても、最後の `put_session` か `take_down_seat` で必ず正しい中身になる。

## 場面ごとの確かめ

### ⒜ 宛先の付いた台本

| 場面 | たどった結果 |
|---|---|
| ふつうの台詞 | `GET` の応答 → `step_with` → 翻訳へ預ける → `TalkDone{Ended}` → 知らせ。翻訳の前後でトークの番号は変わらず、控えは残る。封をした台本と下げた後の安全度を写せる（`talk_spoken.rs` の `seal`・`translate.rs` の `on_done`） |
| 別れの台詞・`\-` | `CloseTalkWait` の `Ended`・`Quit` と、定常の `Quit` は `to_unloading_quit` へ進み、一括は `ShioriUnload` を含む。先頭の知らせが先に出る。UI の `drain_seats` は席の中を届いた順に並べるので、`Stopped` より先に捌く |
| 送り出しの台詞 | `ChangeTalkWait` の `Ended` も同じ終わりへ進む。UI は `switch_to` の前に知らせを捌くので、送り手の名前は前のゴーストのまま |
| 保留の切り替えが在る台詞 | `consume_pending` が `OnGhostChanging` を返す。知らせはその前に出る |
| 待つ列の台本 | `on_notify_reply`・`on_complete_reply`・`wait_reply` の 3 か所が応答の台本を入れ、`start_next` が番号を取る。前の控えを決着させてから次を置く順も、`settle` の前に `after_route` を呼ぶので守れる |
| 選択肢 → 204 | ふつうの選択肢では `ChoiceWaiting` が必ず先に来るので捨てる。引き継いだ選択肢だけ抜ける（重大な問題 1） |
| `Ended` が届く途中で置き換わった | `on_talk_done` は `talk_done_stale` として捨て、控えは `replaced` で終わる。`OnOtherGhostTalk` は「終わった」と知らせるのに `OnCommunicate` は出ない。設計の「行き違い」に書いてある |
| 中断と終わりが行き違った | 中断を受けた後に `Ended` が来れば、1 行目が当たって送る。最後まで再生しているので決め 3 に合う |

### ⒝ 起動の並び

| 場面 | たどった結果 |
|---|---|
| ふつうの起動・切り替え・呼び出し・更新 | `on_prefetch_reply` の `[ResourceOutcome, BootDefaultPositions]` の後に NOTIFY を置き、返事の後で根か `OnBoot` へ進む形は、今の「最後の往復だけを入れ直す」決まりに合う |
| 読み直し | 根を選ぶ前に `basewareversion` へ進む分かれ道を `BootLineup` の返事の側へ移す。台詞は無く、要件 5.1 に合う |
| SHIORI/2.x | `build_request` が `None` なら NOTIFY は `Ok(())` になり、`Notified` として次へ進む |
| `username` の GET の失敗 | `on_shiori_reply` が `BootPrefetch` だけを故障の判定から外しているので、`BootLineup` へ進む。続く NOTIFY が失敗すれば故障になる。今も続く `OnBoot` の失敗で故障になるので、悪くはならない |
| 相を並べる所 | 本番で起動の相を並べるのは `phase_label`・`is_live_phase`・`dispatch_phase`・`awaits_reply` の 4 つで、設計の一覧と一致する。`awaits_reply` だけは `matches!` なので、書き忘れてもコンパイルは通る |

### ⒞ 顔ぶれ

| 場面 | たどった結果 |
|---|---|
| 続けて何体も起こす | 起動は UI のスレッドで `boot_runtime` から `put_session` まで途切れずに進むので、渡した顔ぶれと据えた時の間に抜けは無い。通知の数は重大な問題 2 |
| 切り替えの途中 | `hold_between` で待つ間は席が在ってセッションが無い。再開は `put_session`、閉じれば `take_down_seat` を通り、既定へ戻す道も `boot_into` を通る。配らないままになる道は見つからなかった |
| 切り替えの中止 | `cancel_by_user_break` の一括に往復が無いので、`settle` が最新の 1 つを足す |
| SHIORI だけの読み直し | 降ろしてから付け直すまで UI のスレッドが途切れないので、ほかの席へ配る間が無い |

### ⒟ 前後と交代モード

- `OnOtherGhostTalk` と `OnCommunicate`: `Input` の段と `Update` の段の差を `drain_seat` で埋める考えは正しい。空の合図列の台本だけ例外が在る（軽い指摘 1）。
- 交代モード: `OnOtherGhostTalk` は `from` が `None` なのでふつうの列、`OnCommunicate` の返事は返事の列に入る。`Board::admit` は 1 体につき 1 つだけ持ち、後の返事が前の台本を置き換える。受け手の kanade も同じ順に置き換えるので、消えた台本の宛先は `replaced` で終わる。

### ⒠ 要件

表の割り当てに抜けは無い。そのまま満たせないのは 2.4（重大な問題 1）と 5.9（重大な問題 2）、書き足しが要るのは 5.2（軽い指摘 2）である。4.4 は `sakura-time-critical` の後でだけ試せる。同 spec は `from` が在るイベントを断るので、設計のとおり働く。3.1〜3.4・4.1・5.1 の SSP の測りは「未測定」と書かれ、外れたときに直す所も在る。

## 軽い指摘

1. **「`Ended` は必ず `TalkDone` より先」は、合図の無い台本で成り立たない。** `\-` だけの台本のように合図の列が空になると、`drive.rs` の `on_start` が受け口を落とす前に `TalkDone` を送る。dispatcher は先に `begin_talk` を呼んでいるので、`Ended` は後から来る。このとき `OnOtherGhostTalk` が `OnCommunicate` の後になりうる。「残る弱さ」に書くか、`on_start` で受け口を先に落とす。
2. **SHIORI だけの読み直しでは、席の名前と `AllowCommunicate` が更新されない。** `rebuild_runtime_in_place` は descript を読み直した実行系を付けるが、`put_session` も `rewrite_seat_names` も呼ばない。要件 5.2 の「読み直し」に含めるなら、`attach_runtime` の後で名前を書き直して `changed(Renamed)` を呼ぶ。含めないなら、その旨を書く。
3. **「`match` は新しい種類でコンパイルが止まる」は `outcome_of` に当てはまらない。** `kanade/schedule/resources.rs` の `outcome_of` には `other =>` の腕が在り、書き忘れると `Reference0` の付いた `username` の答えが失敗になる。テストを 1 つ足す。
4. **`CommunicateWaits` は NonSend で置く。** `ReplyReceiver` は `mpsc::Receiver` を包むので `Sync` でなく、ふつうの `Resource` にできない。設計は「World の資源」とだけ書いている。
5. **`AddressBook::reply` の回数を誰が入れるかが書かれていない。** 殻が置く時点では `CommunicateTo` しか無く、`round` は `before` が決める。型を分けるか、`before` が埋めると書く。
6. **`username` の応答で文字コードが決まらないことが在る。** GET が失敗するか、応答に `Charset` が無ければ、`otherghostname` は初めの文字コードのまま出る。続く `OnBoot` も同じなので直さなくてよいが、COMPAT の行に書く。
7. **`sakura.name` の無い送り手が決まっていない。** `OnCommunicate` の Reference0 と `Sender` が空になる。`\![raiseother]` と同じに空で送る、と 1 行書く。

## 最終判断

**GO**。要件の全部に実現する所が在り、たどった道で骨組みを変えるものは無かった。重大な問題の 3 件は、表の 1 行・比べ方と弱さの記述・引数の束の書き方で直る。

### 次にすること

1. 設計の話し合いで重大な問題 1〜3 を直す。2 は、要件 5.9 の文を変えるかを開発者に確かめる。
2. 軽い指摘 1・2・7 の扱いを決め、残りは `design.md` に書き足す。
3. その後で `/kiro-spec-tasks ghost-communicate` へ進む。
