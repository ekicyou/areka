# 設計の検証レポート — shiori4-host-requests

> 検証日: 2026-12-03・本ブランチ（`b840781c7`）。対話なしで実施。
> 設計の主張は本文を信じず、コードの実物（ファイルと行）で確かめた。行番号はこの時点のもの。

## 総評

設計は実装へ進める水準にある。いちばん危うい「`OnHostComplete` の順」と「切られたの決め方」は、コードに当てて追った範囲で破れが見つからなかった。要件の受け入れ基準は全部が対応表に載っている。
直すべき点は 3 つ。どれも設計の骨組みは変えず、決めの書き足しと試験の追加で済む。

**判定: GO（条件つき — 下の 3 点を設計討議で決めて design.md に書き足す）**

## 確かめたこと（主張と実物）

| 設計の主張 | 結果 | 根拠 |
|---|---|---|
| 殻は一括を全部実行し、最後の往復の答えだけを入れ直す | 正しい | `actor.rs:305-363`（`drive_translating`）・`actor.rs:473-558`（`execute_batch`。`last_reply`／`translated` は後に実行した往復だけが残る） |
| 完了の知らせを「ほかの往復が無い一括」にだけ 1 本足せば、どの応答の台本も失わない | 成り立つ | 一括の末尾に足した GET が必ず最後の往復になる。`route` の後に一括へ往復を足す所は `balloon_events::after_talk_done`（`mod.rs:493`・`route` の中）だけで、出口の `talk_gap::observe`・`balloon_events::settle`・`script_log::record` は足さない（`mod.rs:174-176`） |
| 複数の完了が同時に決まっても 1 つずつ・決まった順 | 成り立つ | 規則 ⑷ は 1 回に 1 本。応答の `step` の出口でまた ⑶⑷ が回る。1 つの依頼の処理は往復の無い一括でしか終わらない（`actor.rs:350-356`） |
| `OnHostComplete` の応答の台本が列へ入り、翻訳の往復と別の一括になる | 成り立つ | `translate::capture` は一括に `StartTalk` が無ければ何もしない（`translate.rs:184-189`）。`settle` を翻訳の出口の規則の後に置く理由（design「post_settle」）は実物と合う |
| 最初の一括の往復の写し（MCP の返事の材料）に `OnHostComplete` の答えが紛れない | 成り立つ | 写しを使うのは `RaiseEvent`（返信端つき）と `SstpNotify` だけ（`actor.rs:229`・`actor_sstp.rs:78-102`。`SstpSend` の返事は写しを見ない）。どちらも受け付けたら最初の一括に往復が在り、受け付けなければ枠が変わらず完了も決まらない。起動は 1 つの依頼の処理で定常まで進む（`boot.rs:68-128`）ので、依頼の切れ目に完了の控えが残るのは `Idle` だけ |
| 「切られた」を `step` の前後の枠の見比べで決める | 見落とし・二重の数えは見つからない | 枠を書き換える所は `start_talk`（`mod.rs:134-152`）のほかに直書きが在る（`change.rs:259・349・374・407・424`、`boot.rs:116・302・318`、`steady.rs:849・882`）が、見比べは番号だけを見るので全部を拾う。起動の挨拶の引き継ぎ（`boot.rs:115-117`）は番号が変わらず、`Tag` 付きのトークは起動の途中に始まらない（規則 ⑶ は `Steady{talk: None}` だけ）。選択肢の時間切れ・利用者の中断は `TalkDone{Interrupted}` で枠が空く（`mod.rs:483-490`）。控えは `before` が取り出すので 2 回は決まらない |
| 生きている相から出る一括には必ず往復が在る（規則 ⑵ の差し込み先） | 正しい | `steady.rs:880-890`（`OnClose`）・`change.rs:185-206`（`OnGhostChanging` か `ShioriUnload`）・`mod.rs:400-439`（強制終了・`\-`・故障） |
| `steady.rs`・`boot.rs`・`close.rs`・`change.rs`・`balloon_events.rs` は触らない | 妥当 | これらは `Input::SstpSend`／`SstpNotify`・`EventId::Sstp`・`ScriptSource::SstpSend` を組まず、`EventId` を網羅で分けてもいない。網羅の `match` は `actor.rs:510-516・706-719`、`msg.rs:375-381`、`request_origin.rs:54-69` だけ。`actor.rs` の送出の檻（706 行）にも腕が要るが、Modified Files の `actor.rs` の説明に載っていない（書き足すだけ） |
| MCP の動きは変わらない | 妥当 | 列と控えが空なら規則は何もしない。`stamp_runner` を後ろへ動かしても、翻訳へ預けた再生の開始は翻訳の結果の `step` で押される（今も `on_send` の預けは同じ道。`talk_meta.rs:8-17`）。MCP の空の台本は入口で断っている（`crates/areka/src/mcp/sakurascript.rs:46-47`）ので未決事項 7 と合う |
| kanade は `areka-shiori-client` を引かない（今のまま） | **誤り**（下の課題 3） | `crates/areka-kanade/Cargo.toml:16`・`shiori/real.rs:27` |
| kanade は `areka-sylphya` を引かない・`Cargo.lock` は変わらない | 正しい | `crates/areka-kanade/Cargo.toml` に無い。設計が使う依存は全部いま在る（`areka-ghost/Cargo.toml:13・15・21・23`） |
| 受け側は kanade の送り口より先に在る線 `down_tx` を使える | 正しい（ただし課題 2） | `runtime.rs:700-717・785-786`。`reader.kvs(asker)`（`reader.rs:60`）で書き口も作れる |
| 要件の対応表 | 全部が載っている | 1.1〜13.5 の 88 項（要件の受け入れ基準 88・設計の対応表 88 行）。要件 11 は 11.1〜11.4（詰めた後の番号）で設計と一致 |

## 重大な課題（3 件）

### 🔴 課題 1: 完了の控えが、記録も送出も無しに消える出口が残っている。終了のときの同期の往復の数にも限りが無い

**懸念**:
- 規則 ⑵ の「捨てて件数を warn」は「入口で生きている相・出口でそうでない」ときだけ動く。終了・切り替えの途中（`CloseTalkWait`・`ChangeTalkWait` など）に届いた post の 204 は規則 ⑷ が送るが、その `OnHostComplete` の往復が失敗して故障へ入ると、入口が生きている相でないので規則 ⑵ は動かず、残りの控えは件数の記録なしに消える。`on_complete_reply` の表の「残りは規則 ⑵ が件数を記録」は、この場合に成り立たない。
- 規則 ⑵ は終了の握手の前に、控えの数だけ同期の GET を並べる。列に上限は無い（要件 7.10）。アプリの普通の終了も強制終了の道を通る（`runtime.rs:355`）。kanade の往復は自分では時間の上限を持たない（`actor.rs:792` の `reply_rx.recv()`）ので、SHIORI が応えないとき 1 本ごとに shiori の側の上限まで待つ。殻は途中の往復の失敗で残りを飛ばせない。

**影響**: 要件 10.4・12.3（送れなかった件数を必ず記録・記録なしに失わない）に穴。終了が見張りの上限（`shutdown_within`）いっぱいまで延びうる。

**提案**:
- 「捨てて件数を記録」の条件を、相の出入りでなく「`step` の出口が、この先も送れない相（原因が故障の `Unloading`・`Stopped`）で、控えが残っている」に改める。終了・切り替えの途中での往復の失敗を `post_settle_shutdown_tests` の筋書きに足す。
- 終了のときの本数について決めを書く（例: 見張りが切った後の往復はすぐ失敗で戻ることを確かめて試験で固定する）。殻の結合の試験に「控え N 本・応えない SHIORI で、終了が上限の内に終わる」を足す。

**要件**: 7.10・10.3・10.4・12.3
**設計の箇所**: System Flows「出口の規則」の表の ⑵・Components「CompleteState」の `on_complete_reply` の表・Performance & Scalability

### 🔴 課題 2: 受け側が `down_tx` の複製を持つと、終了の順の前提が変わる（設計に書かれていない）

**懸念**: 今の終了の手順は「down-relay は shiori の停止による `down_tx` の drop で上流が切れて終わる」を前提に、上限なしで join している（`runtime.rs:386-396`）。`GhostHostSink` は `down_tx` の複製を持ち、その持ち主は受信スレッド（`host_inbox.rs:268-271`）。`HostInbox` の drop は、受信スレッドが 5 秒で止まらなければスレッドを置き去りにする（`host_inbox.rs:347-353`）。今の `RejectingHostSink` は何も持たないので害が無いが、設計の後は置き去りのスレッドが送り口を握り続け、down-relay の join が戻らない。

**影響**: 異常の道（受信スレッドが止まらない）で、アプリの終了が固まる。普通の道では受信スレッドが join され送り口も落ちるので起きない。

**提案**: 設計に「受け側の送り口の持ち主と、終了のときに落ちる順」を書く。手当ての形を決める（例: 受け側の送り口を外から閉じられる形にして shiori の停止の時に閉じる／受け側には専用の線を渡し、中継を kanade の停止でも終わる形にする）。普通の終了で down-relay が終わることを e2e の試験で固定する。

**要件**: 4.7・4.8・13.1
**設計の箇所**: Components「GhostHostSink」の Implementation Notes（Integration）・Modified Files の `runtime.rs`

### 🔴 課題 3: 「kanade は `areka-shiori-client` を引かない（今のまま）」は実物と違う

**懸念**: kanade は今も `areka-shiori-client` に依存している（`crates/areka-kanade/Cargo.toml:16`）。使う所は `shiori/real.rs` に閉じている（`real.rs:27・259`）。設計そのものが `real.rs` で `RequestHeaders::extra` を詰めると書いており、Allowed Dependencies・steering との整合・Technology Stack の記述と食い違う。この誤った前提から「kanade は上流の語の定数が見えないので、綴りの一致は `areka-ghost` の試験で固定する」が導かれている。

**影響**: 新しい依存が要らないこと・`Cargo.lock` が変わらないことには影響しない。ただし境界の記述が誤ったままだとレビューの物差しが狂い、語の定数を 2 か所に持つ理由も立たない。

**提案**: 境界の記述を「運行表（`schedule/`）と `host_post` は `areka-shiori-client` を引かない。境界は今どおり `shiori/real.rs` に閉じる」に直す。語の定数は、kanade に置いたまま kanade 自身の試験で `areka_shiori_client::host_protocol` の定数と照らすか、`real.rs` の側で上流の定数を使うかを決める。

**要件**: 9.2・11.4
**設計の箇所**: Boundary Commitments「Allowed Dependencies」・Architecture Integration「steering との整合」・Components「入口の型」の定数の段・未決事項 3

## 設計の良い所

- **順を `step` の出口の 4 つの規則に集め、殻を変えない。** 腕は「列へ入れる」「控えを置く」だけで、取り出し・送出・終了との前後が 1 か所に書かれている。実際の時間に頼らない `step` の列の試験でそのまま確かめられる（要件 13.5）。
- **「切られた」を腕ごとに拾わず、枠の番号の見比べで決める。** 枠を直に書き換える所が 10 か所以上あり、`start_talk` に鉤を掛ける形では漏れる。見比べは将来の腕にも強い。

## 討議に持っていく小さな点（重大ではない）

- 選択肢の時間切れで閉じた `Tag` 付きのトークは `interrupted` になる。要件討議 Q2 とは合うが、作者から見える意味を一言書いておくとよい。
- `Idle`（起動の指示の前）で強制終了すると、規則 ⑵ は起動の済んでいない SHIORI へ `OnHostComplete` を送る。「SHIORI へ送れる相」の決めとの関係を書いておく。
- kanade が止まった後に線へ残った post は debug の記録だけで失われる（設計の Error の表に明記済み）。要件 12.3 に対して debug で足りるかを確かめる。
- `GhostHostSink::new` の引数（3 つ）と中身の欄（`kvs` を含む 4 つ）の書き方がそろっていない。`reader.kvs(asker)` で作るなら、そう書く。

## 確かめていないこと

- 試験は 1 本も走らせていない（重い試験を回さない決まり）。読みだけで追った。
- 要件 10.5（読み直しの後の SHIORI へ送らない）は、読み直しが実行系ごと作り直す形（`crates/areka-session/src/reload.rs`）であることを名前で見ただけで、中は追っていない。
- 上流 `shiori4_host` 0.1.1 の `protocol` の関数の形は `research.md` 10.2 の写しを信じた。

## 次の一歩

1. 設計討議（`/kiro-design-discussion shiori4-host-requests`）で課題 1〜3 と未決事項 14 件を決め、design.md に書き足す。
2. その後 `/kiro-spec-tasks shiori4-host-requests` へ進む。
