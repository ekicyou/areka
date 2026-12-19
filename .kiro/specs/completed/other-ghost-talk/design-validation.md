# 設計の検証: other-ghost-talk

- 対象: `design.md`（2026-12-18 時点・コミット `e03fe7c68`）
- 照合した要件: `requirements.md`（承認済み）
- 判定: **GO**（下の重大な問題 1〜3 の直しを設計の議論で入れることが条件）

## 要約

受け口 → 席ごとの線 → UI のスレッド → 受け手の kanade、という形は `\![call,ghost]` と周りへの知らせの前例をそのまま組み合わせており、層の向き・新しい依存なし・1,000 行の目安を守っている。コードと照らすと、骨組みの主張はほぼ成り立つ。ただし「状態の番号を残す」変更が、設計の書いていない 2 か所（翻訳の応答の読み取りと、NOTIFY の応答の読み取り）に波及する。どちらもゴースト全体の振る舞いを変えるので、タスクを作る前に設計へ書き足す。

## コードとの照合の結果

| 確かめた主張 | 結果 | 根拠 |
|---|---|---|
| `TalkMeta` に `Arc<SpokenTalk>` を載せ、kanade → dispatcher → 受け口へ運べる | 成り立つ | `TalkMeta` は `areka-talk` の型で、dispatcher の `play` が `begin_talk(talk_id, origin, &start.meta)` に渡す（`dispatcher.rs:340`）。`TalkMeta` は `Eq`・`Default` も持つので、`SpokenTalk` には `PartialEq` だけでなく `Eq` も手で書く |
| `begin_talk` は交代モードの門を通った開始でだけ呼ばれる | 成り立つ | `play` を呼ぶのは `on_start` の `hold.admit` が通した開始と `on_release_held` だけ（`dispatcher.rs:297-313`）。複製を作るのも `play` の中の 1 か所だけ |
| `ShioriCall::Notify` はすべて `round_trip_request` を通る | 成り立つ | 送る所は `execute_batch` の `Action::ShioriRequest`（`actor.rs:515`）と資源の問い合わせ（GET）だけ。`round_trip_raw` を直に呼ぶのは翻訳（GET）だけ |
| 席の線の中で「設定の後に喋りの知らせ」の順が崩れない | 1 本の線の中では成り立つ | 古いトークの `Ended` は `close_active_if_any` の join の中で送られ、その後に新しいトークの `Began` が送られる。ただし設計が挙げる利点は役に立たない（下の「ほかの気づき」の 2） |
| 1,000 行の目安 | 守っている | `events.rs` 986・`steady.rs` 927・`actor.rs` 896 は設計の表どおり。足した後も 1,000 未満 |
| 依存のクレートを足さない | 守っている | `areka-talk` は `dola` だけ、`areka-runtime`・`areka-session` は `areka-kanade` に既に頼っている |
| 1 フレーム遅らせる作り | 無い | 線は送るたびに `TickWaker` を起こし、kanade の返信は `areka_actor` の配送の知らせで UI を起こす |
| 失敗を黙って捨てない | おおむね守っている | 記録の表が段ごとにそろっている。翻訳の応答の件（重大な問題 1）だけは、設計の外で振る舞いが変わる |

## 重大な問題

### 🔴 重大な問題 1: `ShioriFailure::Status` を分けると、`OnTranslate` のエラー応答でゴーストが故障の扱いになる

- **問題**: 設計は `map_error` で 400・500 を新しい `ShioriFailure::Status` へ写し、「ほかの道は今と同じに動く」と書く。しかし翻訳の応答の読み取り（`schedule/translate.rs:259` の `read_reply`）は `Failed(ShioriFailure::Shiori(_))` だけを「エラー応答——元の台詞で進む」とし、それ以外の `Failed` を `ReplyReading::Failed` に落とす。翻訳は `round_trip_raw` を直に呼ぶので、`round_trip_request` の畳みも通らない。分けた後は、`OnTranslate` に 400・500 を返すゴーストの台詞が `translate_failed` → 故障の遷移へ進む。最後に `Failed(failure)` を受ける腕があるので、コンパイラはこの漏れを知らせない。
- **影響**: 利用者のゴーストが、喋るたびに止まる。research.md §11 の測りでも `OnTranslate` に 400 を返すゴーストが居た。要件 7.5（今の仕組みを変えない）と 8.2（ほかの振る舞いを変えない）に反する。
- **直し方**: 設計の「状態の番号の保持」に `schedule/translate.rs` の `read_reply` を足し、`Failed(Shiori(_) | Status { .. })` を同じ腕で受ける。`ShioriFault::from_failure`（`msg.rs:574`）にも `Status` の腕を足す（ここはコンパイラが求める）。`OnTranslate` が 400・500 を返したときに元の台詞で進む試験を足す。実装の最初のタスクで `ShioriFailure::Shiori` を名指しする所を全部（今は本番で 3 か所）洗う。
- **要件**: 3.6, 3.7, 7.5, 8.2
- **設計の箇所**: 「状態の番号の保持（`msg.rs`・`shiori/real.rs`・`actor.rs`・`actor_sstp.rs`）」・Modified Files の `translate.rs` の行

### 🔴 重大な問題 2: NOTIFY の応答をすべて読むと、要件 3.7 のためにすべての NOTIFY の振る舞いが変わる

- **問題**: 設計は `notify_with_headers` を GET と同じ解析（`parse_for`）にかけ、変わるのは「`warn shiori_error_response` が残るようになることだけ」と書く。しかし `parse_for` は応答の `Charset` を交渉の状態へ採用し（`client.rs:193` の注記）、読めない応答には `error! shiori_response_unreadable` を残す。NOTIFY は `OnSecondChange`（喋っている間は毎秒）・`OnInitialize`・`basewareversion`・自分宛ての `\![notify]` など頻繁に出る。NOTIFY に読めない応答や 400 を返す SHIORI では、毎秒の `error!`・`warn!` と、文字コードの切り替わりが新しく起きる。
- **影響**: 他のゴーストへの NOTIFY の失敗を知らせる（要件 3.7）だけのために、2 体目を起こしていない利用者を含むすべてのゴーストの文字コードの扱いと記録が変わる。
- **直し方**: 状態を読むのを、他のゴーストへの NOTIFY の道だけに絞る。たとえば `areka-shiori-client` に「状態だけを読み、文字コードを採用しない」NOTIFY の口を別に足し、kanade は `EventId::OtherGhost` の NOTIFY でだけそれを使う。今の NOTIFY の口は応答を捨てたまま残す。全部の NOTIFY で読むほうを選ぶなら、文字コードの採用と記録の水準が変わることを設計に書き、議論で決める。
- **要件**: 3.7, 7.5, 8.2
- **設計の箇所**: 「NOTIFY の応答の読み取り（`client.rs`）」の Implementation Notes

### 🔴 重大な問題 3: `Sender` に送り手の名前を載せる道が契約に無く、送った記録と線の値が食い違う

- **問題**: 要件 2.4 は `Sender` を送り手の本体側名にする。今の `OriginWire.sender` は `&'static str`、`SenderName` は `Areka`・`Mcp` だけの `Copy` の列挙で、動的な名前を持てない。設計は「`headers_of` が `EventId::sender_override()` を見る」と 1 行だけ書き、`msg.rs` の契約にも `request_origin.rs` の変更にも `sender_override` が無い。`round_trip_raw` の `shiori_request` の記録は `RequestOrigin::of_event(..).wire().sender` を書くので、このままでは線に送り手の名前が乗っても、記録には `areka` が残る。
- **影響**: 実機の記録で `Sender` を確かめる時に、記録と実際に送った値が合わない。areka は記録を証跡に使うので、要件 2.4 の確かめが記録からできなくなる。
- **直し方**: 設計に `EventId::sender_override(&self) -> Option<&str>` の契約を書き、`headers_of` と `round_trip_raw` の記録の両方が同じ関数から `Sender` を取ると決める。`OriginWire.sender` を `Cow<'_, str>` にするか、上書きの名前を別に渡すかもここで決める。偽の SHIORI の試験で、線の `Sender` と記録の `sender` が同じ名前であることを確かめる。
- **要件**: 2.4, 7.3
- **設計の箇所**: 「OtherGhostEvent の口」の要求の出どころの段落・Modified Files の `shiori/real.rs` の行

## 設計のよい所

1. **喋りの始まりと終わりを dispatcher の受け口で取る**: `begin_talk` は門を通った開始でだけ呼ばれ、複製の Drop は最後まで進んだときも `Close` で止められたときも起きる。このため要件 6.4（順番待ちの間は喋り始めにしない）と 6.14（終わり方を問わず after）が、結び付けの控えも 1 フレームの遅れも無しに満たされる。中断の印を `AtomicBool` で `SpokenTalk` に持たせ、`Close` の前に kanade が立てる順も、コードの流れ（`user_break` → `CancelChoice` → 複製の Drop）と合っている。
2. **大きな台本を UI のスレッドで写さない**: 台本と Reference を `Arc<str>`・`Arc<[Arc<str>]>` で共有し、`Arc::ptr_eq` の試験で固定する。1 MB の台本を 8 体へ配っても、UI のスレッドの仕事は受け手の数だけの `Arc` の複製になる（要件 7.1・7.2）。

## ほかの気づき（重大ではない・タスクを作る時に拾う）

1. `TalkMeta` は `Eq`・`Default` を持つ。`SpokenTalk`・`HeardEvent` に `Debug`・`PartialEq`・`Eq` を手で付けることを設計に書く。
2. 「同じ線で運ぶので `\![set,otherghosttalk]` と後の知らせの順が崩れない」という理由は、効き目が無い。席 B の設定が効くのは別の席 A の喋りに対してで、A の `Began`・`Ended` は A の線を通る。`drain_other_ghost_lines` は席を起きた順に 1 本ずつ汲むので、同じフレームに届いた B の設定と A の `Began` は、席の順しだいで前後する。実害は 1 フレーム以内のずれなので直さなくてよいが、設計の理由の文は直す。
3. 系の登録を `ghost_call_progress::register` に相乗りさせるのは、`ghost_session.rs` に触らない約束のための回り道。ウェーブが着地した後に `ghost_session::register_systems` へ移すかを、§8 か brief に申し送る。
4. `schedule/events.rs` は 992 行になり、次のウェーブ（C44）の 3 本も同じファイルに足す。許可表と除外の 2 語は、新しいファイルへ置けないかをタスクの段で見る。

## 最終判定

- **判定: GO**
- **理由**: 層の向き・依存・行数・記録の決まりを守っており、要件 1〜8 の全項目に担当の部品と試験がある。重大な問題の 3 つは、どれも直す場所が決まった局所の直しで、作りの組み替えは要らない。
- **次の手順**:
  1. 設計の議論（`/kiro-design-discussion other-ghost-talk`）で重大な問題 1〜3 を議題にし、`design.md` に書き足す。
  2. 書き足した後に `/kiro-spec-tasks other-ghost-talk` でタスクを作る。重大な問題 1 の試験（`OnTranslate` の 400・500 で元の台詞で進む）を最初の群に入れる。
