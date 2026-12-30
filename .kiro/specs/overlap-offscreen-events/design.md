# Design Document: overlap-offscreen-events

## Overview

キャラクターの見切れと重なりを判定し、変わったときに `OnOverlap`・`OnOffscreen`・`OnOtherOverlap`・`OnOtherOffscreen` を SHIORI へ GET で送る。ぶつかったときや画面の外へ出たときの台詞を書くゴーストの作者と、`seriko.overlap.ratio` で判定の広さを決めるシェルの作者が使う。

判定は画面側（`areka-runtime`）が、全部のゴーストを同じ時刻の位置で行う。前に知らせた内容との比べと、送るかどうかは、ゴーストごとの進行役（`areka-kanade`。以下 kanade）が決める。新しく作るのは、絵の外形の計算・縮小率の読み手・判定の段・kanade の知らせの腕の 4 つである。

SSP で測る値（M1〜M14）は、どれもまだ確かめていない。この設計は仮の答えで組み、外れたときに直す所を「仮の答えと直す所」に書く。この文書を書いた環境（Linux）では、ビルドもテストも実行していない。

### Goals

- 4 つのイベントを、正典の Reference0〜3 つきで、変わったときに 1 回だけ送る。
- 移動の間は約 100 ミリ秒ごと、ふだんは約 2 秒ごとに判定し、ふだんの描画の回数を増やさない。
- 移動の終わりでは、見切れと重なりのイベントを先に、`OnMoveComplete` を後に送り、どちらも失わない。
- 測った値が仮の答えと違っても、値か条件の直しで済ませる。

### Non-Goals

- 利用者が判定を止める設定。
- 窓の位置の決まり、移動の式、`\![moveasync,cancel]` の変更。
- areka の外で動くベースウェアのゴースト、バルーンの窓、ほかのアプリの窓との重なり。

## Boundary Commitments

### This Spec Owns

- 判定の矩形（絵の外形・倍率・縮小率）と、見切れと重なりの判定、判定の周期。
- `seriko.overlap.ratio` の読み取りと、席（ゴースト 1 体が居る場所）ごとの値の置き場 `SeatOverlapRatios`。
- 画面側から kanade への伝言 `KanadeMsg::Overlap` と、その中身の型（`areka-kanade/src/overlap.rs`）。
- 前に知らせた内容、4 つのイベントの Reference と送る条件、続けて置き換えたトークの番号の控え（`schedule/overlap.rs`）。
- `ExecutionSnapshot` の欄 `offscreen`・`overlapping` と、`OnSecondChange` の Reference1・2。
- 終わった移動の知らせを、判定の後に送る順（`EndedMoves`）。知らせの中身は変えない。

### Out of Boundary

- `OnMoveComplete` の Reference・GET と NOTIFY の分け方・送る条件。例外は 1 つで、判定の返事が先に台本を置き換えたときも、同じ移動の知らせを送る（下の「移動の終わりの順」）。
- 返事の再生と、台詞の置き換えの決まり（`value_replaces_active_talk`）。
- 交代モードで窓を隠す働き。隠した印 `WindowHidden` を読むだけにする。
- `OnMinuteChange`・`OnHourTimeSignal` を送ること。値を読む口だけを用意する。
- 合成の後で絵へ重ねて当てる値（`EmoPresenter::set_target_looks` の位置・倍率・回転）。判定には入れない【問 5】。

### Allowed Dependencies

- 向きは `areka-parsers` → `areka-emo-atlas` → `areka-emo-compose` → `areka-emo-present` → `areka-placement` → `areka-kanade` → `areka-runtime` の順で、左の物だけを使う。どれも今ある依存の範囲に収め、`Cargo.toml` は変えない。
- `areka-kanade` は `areka-placement` と Bevy を知らない。伝言には、席の番号でなく並びの中の位置と名前を載せる。
- `areka-session` へ新しい口は足さない（`SessionHooks::kanade` と `events_withheld` を今のまま使う）。`crate-tangle-interface` が先に着地すると `SessionHooks` が無くなるので、同 spec の設計のとおり、kanade の送り手は席の表から、イベントを止めているかは交代モードの盤 `SwapBoard` から読む。
- 新しい OS の API は使わない。

### Revalidation Triggers

- `KanadeMsg::Overlap`・`OverlapSnapshot` の形、`ExecutionSnapshot` の 2 欄が変わったとき（`minute-hour-events`・`currentghost-property-others`・後の SERIKO の spec）。
- `DrawPlan`・`Placement`・`DescriptSource`・`SeatWindowsSeed` の形が変わったとき。
- `run_timed_window_phase` の引数と、移動の終わりを送る時機に頼る spec を足すとき。
- 許す名前の表の置き場が、`schedule/events_allowed.rs` から変わったとき。

## Architecture

### 今の作りで守ること

- 画面側の 1 フレームは `frame_system`（`areka-runtime/src/frame.rs`）が回す。席ごとに相（決まった順に呼ぶ処理）を回す間、その席の結線 `RuntimeWiring` は表から取り出されているので、相の中からほかの席を読めない。
- 移動の終わりは、相 15b の `run_timed_window_phase` が、終わった移動 `MoveEnded` を 1 つずつ `send_move_finished` へ渡して kanade へ送る。
- kanade は受信箱を届いた順に 1 通ずつ処理する。送ることを決めるのは純粋な関数 `step` で、殻の `actor.rs` は返された行動を実行し、最後の往復の返事だけを `step` へ入れ直す。
- 1 つの伝言から何度も往復する形は、`post_settle.rs` の `send_next_completion` に先例がある。往復の無い一括の末尾へ、次の 1 つを足す。
- 移動の終わりの知らせは、トークの番号でなく流れの番号 `FlowId`（主のトークか、パラレルの 1 本）を運ぶ。同期の移動の知らせは、主のトークなら今のトークのときだけ送り、パラレルの流れなら今のトークが替わっても送る。
- 2026-12-30 の `main` で、`events.rs` は 815 行、`actor.rs` は 968 行である。許す名前の表は、着地した `key-press-event` が `schedule/events_allowed.rs` へ移してある。

### 全体の形

```mermaid
flowchart LR
    Descript[descript text] --> Ratios[OverlapRatios]
    Plan[DrawPlan and AtlasTable] --> Outline[overlap outline]
    subgraph UI[areka-runtime]
        Phases[seat phases] --> Ended[EndedMoves]
        Phases --> Step[overlap step]
        Outline --> Step
        Ratios --> Step
        Ended --> Step
        Step --> Send[send all ended moves]
    end
    Step -->|KanadeMsg Overlap| Kanade[schedule overlap]
    Send -->|KanadeMsg MoveFinished| Kanade
    Kanade --> Shiori[SHIORI]
    Kanade --> Second[OnSecondChange]
```

research.md の案 C のうち、P1・J1・L2・K1・W1を採る。判定と知らせの間に置くのは伝言 1 種類だけで、画面側は「今どうなっているか」を送り、「前と違うか」は kanade だけが知る。

### 決めたこと

research.md の 8 節の 15 件に、上から順に答える。

| 番号 | 決めること | 決定 | 理由 |
| --- | --- | --- | --- |
| 1 | 外形の求め方 | 描く計画 `DrawPlan` の項から CPU だけで求める（P1）。下の絵を消す重ね方では、実際より大きくなることを受け入れ、§8 に書く【問 4】 | 画面の読み戻しが要らず、画面なしでテストできる。大きくなるのは `reduce` などを使うシェルだけである |
| 2 | 再生中のコマ | 入れない。コマを空にした計画を組み直す | 要件 2.1 |
| 3 | 「アニメーションを含めた外形」 | 今の面の全部のアニメーションの、描くコマ全部を足す。着ていない着せ替えのアニメーションは除く。初めて要るときに求め、面と着せ替えが同じ間は覚える | 抽選で動くまばたきも「アニメーション」に当たる。着ていない服で広げると、見えない所で反応する |
| 4 | 判定の段と起こし方 | 席の繰り返しの後に置く（J1）。フレームは新しく起こさない（W1） | 全部の席が同じ時刻の位置になる。何も無い間も画面更新 30 回に 1 回は回るので、「約 2 秒」に足りる |
| 5 | 前に知らせた内容 | kanade に置く（L2）。画面側は判定のたびに、見えている席の全部へ伝言を送る。画面側で間引く案（L3）は採らない | 送れない時期が明けた後の見直しが、次の判定の伝言だけで済む。伝言はふだん 2 秒に 1 通で、毎秒の `Tick` より少ない。答えが前と同じなら同じ `Arc` を送り直すので、比べも番地の比べ 1 回で終わる |
| 6 | 起動の挨拶の見分け | `sstp.rs` の `accepts` から `is_greeting` を取り出して共有する | 同じ見分けを 2 か所に書かない |
| 7 | `OnSecondChange` の値 | 判定の伝言から、kanade の写し `ExternalStates` へ書く。`ExecutionStateUpdate` には足さない | 知らせと値が、必ず同じ判定から来る |
| 8 | 縮小率の読み手 | 書かれた順に全部の行を返す `kv_lines` を足す（K1）。`kero.` と `char1.` のような別名は同じスコープとみなし、後の行を使う | 要件 3.4・3.6 には行の前後が要る。この鍵の決まりは行の順で決まるので、別名も行の順にそろえる【問 3】 |
| 9 | 移動の一覧 | `TimedWindows::in_motion` を足し、終わった移動は `EndedMoves` で渡す。時間を書かない移動は `travel` が `None` になる | 下の「TimedWindows と EndedMoves」 |
| 10 | `OnMoveComplete` との順 | 終わった移動を集めておき、判定の伝言の後に送る | 下の「移動の終わりの順」 |
| 11 | 作業領域に収まるか | 判定の矩形から作業領域を 1 枚ずつ引き、残りがあれば見切れとする。1 画素を 200 に割った整数で計算し、丸めない | 縮小率を掛けた端が半画素になっても、辺の接しを正しく見分けられる |
| 12 | 隠れた席 | キャラクターの窓の印 `WindowHidden` を読む | 口を足さずに済む。`events_withheld` は「隠れていて台本が順番待ち」だけで真になり、要件 6.11 に足りない |
| 13 | 許す名前の表 | `schedule/events_allowed.rs` の末尾に 4 語を足す | 着地した `key-press-event` が表をそこへ移した。下の「許す名前の表」 |
| 14 | 本体側の名前が空・同じ | 空ならゴーストの名前（`GhostSeatNames::name`）を書く。同じ名前のゴーストは区別しない | 空のままだと `/0` になり、誰か分からない。同じ綴りは、受け手からも区別できない |
| 15 | `force-overlap-events` の印 | 読んで捨てる。`MoveDirective` に欄を足さない | 止める設定が無い（決 1）ので、読む所が無い |

### Technology Stack

今ある Rust のクレートと bevy_ecs・tracing・dola だけを使う。依存と版は変えない。

## File Structure Plan

### 新しいファイル

```
crates/areka-parsers/src/kv/
└── lines.rs                     # 書かれた順に行を返す読み手 kv_lines
crates/areka-emo-compose/src/
├── opaque_bounds.rs             # 計画と面から、透明でない所を囲む矩形を求める（純関数）
└── opaque_bounds_tests.rs
crates/areka-emo-present/src/presenter/
├── overlap_outline.rs           # 見えているかの判断・50 画素の決まり・覚え・倍率を掛けた外形
└── overlap_outline_tests.rs
crates/areka-placement/src/
├── overlap_ratio.rs             # 縮小率の値の型・鍵の読み・4 つの層の決まり（Bevy を使わない）
└── overlap_ratio_tests.rs
crates/areka-kanade/src/
├── overlap.rs                   # 伝言の型（OverlapReport・OverlapSnapshot ほか）
└── schedule/
    ├── overlap.rs               # 前との比べ・Reference の組み立て・送る条件・送る列
    ├── overlap_tests.rs         # 送る条件と Reference
    └── overlap_order_tests.rs   # 続けて送る順・OnMoveComplete との順・置き換えたトークの控え・OnSecondChange
crates/areka-runtime/src/frame/
├── overlap_judge.rs             # 判定の矩形・重なり・見切れ・読めないときの保ち（純関数）
├── overlap_judge_tests.rs
├── overlap_movers.rs            # 動いているキャラクターと、その移動の ID（純関数）
├── overlap_movers_tests.rs
├── overlap_watch.rs             # 席の繰り返しの後の段。周期・材料集め・伝言・使い回す入れ物
└── overlap_watch_tests.rs
crates/areka/src/runtime_tests/
└── overlap_integration_tests.rs # 台本から停止までの通し
```

### 変えるファイル

かっこの中は 2026-12-30 の `main` の行数。

| ファイル | 変えること |
| --- | --- |
| `areka-parsers/src/kv/parse.rs`（58）・`mod.rs`（16） | `parse_kv_with_line` を `kv_lines` の上に組み直す（答えは変えない）。`kv_lines`・`KvLine` を公開する |
| `areka-emo-compose/src/plan_cap.rs`（212） | 矩形 `Area` だけを crate の中で使えるようにする。入れ子の写し `Placed` は使わない（座標の約束が違う） |
| `areka-emo-compose/src/lib.rs`・`areka-emo-present/src/presenter.rs`（255） | 宣言と公開 |
| `areka-emo-present/src/presenter/target.rs`・`hub.rs` | 覚えの欄 `outline_memo` と、その始めの値 |
| `areka-emo-present/src/tag_scale.rs` | 原寸の矩形を物理の画素へ写す `place_rect` |
| `areka-placement/src/source.rs`（288） | 読んだ文面から縮小率を求め、`DescriptSource::overlap_ratios`（素の値 `OverlapRatios`）に持つ。頭の依存の説明に `overlap_ratio` を足す |
| `areka-placement/src/lib.rs`（702）・`seat_windows.rs`（268） | `PreparedPlacement` と `SeatWindowsSeed` に `overlap_ratios` を足す。席に付く Component `SeatOverlapRatios` は `seat_windows.rs` に置き、窓を作った直後に据える |
| `areka-session/src/ghost_session.rs` | `SeatWindowsSeed` へ渡す 2 行 |
| `areka-runtime/src/frame/switch.rs`（948） | `finish_shell` で新しいシェルの値を据える 1 行 |
| `areka-runtime/src/frame.rs`（621） | `EndedMoves` を渡す引数と、席の繰り返しの後の 2 行、頭の説明 |
| `areka-runtime/src/frame/timed_move.rs`（642） | `MoveEnded::travel` を足す |
| `areka-runtime/src/frame/timed_window.rs`（680） | `in_motion` を足し、相 15b は送らずに `EndedMoves` へ積む |
| `areka-runtime/src/frame/move_complete.rs`（96） | `EndedMoves` と `send_all` |
| `areka-runtime/src/move_cue_args.rs`（287） | `force-overlap-events` の 1 語 |
| `areka-kanade/src/msg.rs`（770）・`lib.rs`（128） | 伝言の腕と公開 |
| `areka-kanade/src/actor.rs`（968） | 腕 1 行だけ。上限に当たったときは下の「`actor.rs` の行数」 |
| `areka-kanade/src/status.rs`（387） | `ExecutionSnapshot` と `ExternalStates` に 2 欄。`offscreen`・`overlapping` を予告する SEAM のコメントを消す |
| `areka-kanade/src/schedule/types.rs`（486）・`mod.rs`（831） | 入力 `Input::Overlap`・欄 `State::overlap`・スナップショットの 2 欄・宣言と腕。`start_talk` で置き換えたトークを控え、`on_talk_done` で控えを見る |
| `areka-kanade/src/schedule/post_settle.rs`（203） | `settle` の最後で、残りの知らせを 1 つ足す |
| `areka-kanade/src/schedule/move_complete.rs`（89） | 判定の返事が置き換えたトークの知らせを通す |
| `areka-kanade/src/schedule/sstp.rs`（408） | `accepts` から `is_greeting` を取り出す |
| `areka-kanade/src/schedule/events.rs`（815） | 固定値 2 つを消し、`on_second_change` が写しの値を書く（`minute-hour-events` が先なら、直す所は `schedule/events_time.rs`）。行は減る |
| `areka-kanade/src/schedule/events_allowed.rs`（200） | 許す名前の表の末尾に 4 語 |
| `doc/ukadoc-coverage/ledger/shiori.toml`・`sakura-script.toml`、`doc/compat-architecture.md` §8、`book/src/authors.md` | 実装のときに書く |

テストの直しは 4 種類ある。

1. `move_cue_args_tests.rs` の `unknown_options_including_force_overlap_events_are_recorded` は、`force-overlap-events` を記録しないことと、別の知らないオプションを記録することに直す。
2. `DescriptSource` を直に組むテスト（26 か所・25 ファイル。`areka-placement`・`areka-runtime`・`areka`）と、`SeatWindowsSeed` を組むテスト（4 か所＝`frame_display_scaling_boot_test_support.rs`・`placement_prepare_scaling_tests.rs`・`balloon_settled_tests.rs`・`persist_osuwari_tests.rs`）に欄を足す。どちらも `Default` の値でよい。`status_derive_tests.rs` の、`ExecutionSnapshot` の欄を全部書く所にも 2 欄を足す。
3. `run_timed_window_phase` を直に呼ぶテストは、続けて `EndedMoves::send_all` を呼ぶ補助を通す。
4. `spine_conformance_script.rs` の説明は、消す定数 2 つの名前を引いているので、`geometry_refs` に直す。値の `"0"` は変えない。

ほかの今のテストの期待は変えない。`alloc_idle_tests.rs` も、直さずに通ることを約束する（下の「OverlapWatch」の確保の約束）。

### `actor.rs` の行数

2026-12-30 の `main` で 968 行である（`shell-tooltip` と、エラー応答の写しを `actor_sstp.rs` へ移した `mcp-shiori-query` は着地済み）。まだ着地していない設計が足す行は、`ondestroy-on-exit` 2・`currentghost-property-others` 2・`sakura-time-critical` 1・`timer-raise-directives` 5・`makoto-dll-host` 数行（数は書かれていない）で、この spec の 1 行を足しても 979 行と数行に収まる。`sstp-receive` は、腕を `actor_sstp.rs` へ移して約 25 行を空けてから 5 行を足す。上限の 1,000 行に届くのは、ほかの spec が見込みより多く足したときだけである。

この spec の 1 行を足すと 1,000 行を越えるときだけ、次の形で空ける。返信端も控えも持たない伝言（`Tick`・`TalkDone`・`ExecutionState`・`PropertyEvent`・`Overlap` など）を入力へ写す腕を、新しいファイル `areka-kanade/src/actor_input.rs` の関数 `plain_input(KanadeMsg) -> Result<Input, KanadeMsg>` へ移し、`actor.rs` には、戻ってきた伝言だけを見る腕を残す。この spec の腕も、その形にした場合は `actor_input.rs` に入る。動きは変わらない。

## System Flows

### 移動の間の知らせと停止

```mermaid
sequenceDiagram
    participant F as frame system
    participant O as overlap step
    participant K as kanade
    participant S as SHIORI
    F->>F: seat phases move windows
    F->>O: run with ended moves
    O->>O: 100 ms passed so judge all seats
    O->>K: Overlap report
    K->>K: diff against last notified
    K->>S: GET OnOffscreen
    S-->>K: script with moveasync cancel
    K->>K: replace current talk
    Note over F: next frame drains cancel and stops the move
    F->>O: ended move so judge again
    O->>K: Overlap report without change
    F->>K: MoveFinished canceled
```

返事の台本の再生と `\![moveasync,cancel]` は、今の道をそのまま通る。同期の `\![move]` を待つ台本も、今のトークとして置き換わる。移動は止めないので、返事が `cancel` を書かなければ行き先まで続く。

### 移動の終わりの順

今は相 15b が `MoveFinished` を先に送り、判定を置ける場所はその後になる。順を逆にするため、終わった移動を集めておき、判定の伝言の後にまとめて送る。

```rust
// frame_system の後半
let mut ended = EndedMoves::default();
seat_loop::for_each_wired_seat(world, |wiring, seat, world| {
    run_seat_phases(wiring, seat, world, work_area_change.as_ref(), &retargeted, &mut ended);
});
overlap_watch::run_overlap_step(world, &ended);
ended.send_all(world);
```

同じ席の `Overlap` と `MoveFinished` は、同じ送り手を同じスレッドから使うので、この順で kanade に届く。kanade は 1 通の `Overlap` の中で、最後のイベントの返事を再生するまでを終えてから次の `MoveFinished` を読む。

**同期の移動の知らせを失わない工夫。** `--event=` つきの同期の `\![move]` の知らせは、待っている主のトークが今のトークでなければ送られない（`move_complete.rs` の `move_complete_replaced`）。判定の返事が先にそのトークを置き換えると、同じ移動の知らせまで消える。そこで、判定の伝言に「この終わりを待っているトークの番号」を添える。kanade は、伝言を受けた時点の今のトークがその中に在れば控え、続く `MoveFinished` のトークが控えと同じなら送る。控えは、次の `MoveFinished` を受けると必ず空になる。知らせは NOTIFY なので、返事の台本を置き換えない。パラレルの流れの知らせは、今のトークが替わっても送られるので、添える番号に入れない。

**知らせが消えない場面の一覧。**

| 場面 | 動き |
| --- | --- |
| 判定の段が早く戻る（フレームの時刻が無い・判定の時機でない） | `send_all` は段の外に在るので、必ず呼ばれる |
| 終了の指示が出たフレーム・結線の在る席が無いフレーム | 相を回す前に戻るので、`EndedMoves` はまだ作られていない。終わりの種は今と同じく `TimedWindows` に残る |
| フレームの時刻が無い | 相 15b が何も取り出さずに戻る。次のフレームで取り出す |
| 相の間に結線が差し替わった・席が降りた | `EndedMoves` は結線の外に在るので残る。送り手が無ければ、今と同じく区切りを解いて `warn!` を残す |
| 隠れた席で、台本が順番待ち | `send_all` の中の `events_withheld` の腕が、今と同じく区切りを解いて記録する |
| 隠れた席で、台本が順番待ちでない | 判定のイベントは送らず、`MoveFinished` は今と同じく送る |
| 判定の返事で kanade が終了へ進んだ | `MoveFinished` は今の `drop_reason` で止まり、殻が区切りを解く |
| `EndedMoves` が送られずに落ちた（想定外） | 区切りの札 `ReleaseToken` の `Drop` が解く |
| 終わりより前の判定の返事が、もう台本を置き換えていた | 今の決まりのまま送らない（要件 5.7・5.8 の後に起きる。待っているトークが無い） |

`--event=` の無い同期の移動には区切りの札が無く、台本は書かれた長さだけ待つ。したがって、送る順を変えても台本の進みは変わらない。相 15b の後の相が同じ席の kanade へ送る物は、バルーンの組（`ExecutionState`）と倍率のイベントで、`OnMoveComplete` より先に届くようになる。倍率のイベントの返事は、再生中の台詞を置き換えない。

### kanade の送る条件

```mermaid
flowchart TD
    R[Overlap report] --> H{hidden}
    H -- yes --> Z[flags to zero and stop]
    H -- no --> W[write flags]
    W --> D{steady and nothing pending}
    D -- no --> Keep[keep last notified]
    D -- yes --> G{greeting without own motion}
    G -- yes --> Keep
    G -- no --> Q[queue changed events in order]
    Q --> N{still sendable}
    N -- no --> Keep
    N -- yes --> S[mark as notified and GET]
    S --> P[play reply]
    P --> M{more in queue}
    M -- yes --> N
    M -- no --> E[done]
```

- 「送った」とするのは、GET の行動を一括へ足した時である。途中で送れなくなった残りは、前に知らせた内容を変えずに捨てる。次の判定でまだ違えば送る。
- 控えの順は `OnOverlap`・`OnOffscreen`・`OnOtherOverlap`・`OnOtherOffscreen` で、4 つの往復は 1 通の処理の中で終わる。
- 2 つの返事が続けて台本を返すと、後の台本が先の台本を置き換える。先の台本の `\![moveasync,cancel]` は、次の刻み（50 ミリ秒ごと）より前に置き換わると出ない【問 1】。

## Requirements Traceability

| 要件 | 実現する所 | テスト |
| --- | --- | --- |
| 1.1, 1.2 | `on_overlap` の比べと送る列 | TK1 |
| 1.3, 1.4 | `OverlapSnapshot` の並びと `elements_of` | TK1, TJ2 |
| 1.5, 1.6, 1.7 | `references_of`・`OverlapState::notified` | TK1 |
| 1.8, 1.9 | 今の返事の腕（`steady.rs`・変えない） | TK4 |
| 1.10 | 送る列と `post_settle` の足し込み・置き換えたトークの控え | TK4, TK8 |
| 1.11 | `EndedMoves`・`ended_waits`・`move_complete.rs` | TK5, TW5, TE3 |
| 2.1 | `plan_opaque_bounds`・`overlap_outline`・`JudgeRect` | TC1, TP1, TJ1 |
| 2.2 | `animated_opaque_bounds` と 50 画素の決まり | TC2, TP1 |
| 2.3 | `JudgeRect::overlaps` | TJ1 |
| 2.4, 2.5 | `JudgeRect::outside`（答えは真か偽の 1 つ） | TJ1 |
| 2.6 | `OverlapOutline::NotShown` | TP2, TW2 |
| 2.7 | 判定のたびに計画の鍵・倍率・`MonitorSnapshot` を読む | TP1, TW2 |
| 2.8 | 席の繰り返しの後に 1 回で集める | TW1 |
| 2.9 | 段は `&World` だけを受け、窓と絵へ書かない | TW1 |
| 3.1, 3.2, 3.3, 3.4, 3.5 | `OverlapRatios::resolve` | TD1 |
| 3.6 | `kv_lines` と `overlap_ratio_invalid` の記録 | TD1, TD2 |
| 3.7 | `SeatOverlapRatios`・`SeatWindowsSeed`（起動・読み直し）と `finish_shell`（シェルの切り替え） | TD3 |
| 4.1, 4.2, 4.4 | `OverlapWatch::due` と、確保の約束 | TW3, TW6 |
| 4.3 | `MoveEnded::travel` と `EndedMoves::any_travel` | TW3 |
| 4.5 | ドラッグは `in_motion` に数えない | TW3 |
| 5.1, 5.4 | `movers` と kanade の `references_of` | TM1, TK2 |
| 5.2, 5.3, 5.5 | `movers` の決まり | TM1 |
| 5.6, 5.7, 5.8 | 今の道（変えない） | TE1, TE2 |
| 6.1, 6.2, 6.4, 6.5 | `on_overlap` の全体の 2 つ | TK3 |
| 6.3 | `ghost_label` と起動した順の並び | TK3, TW1 |
| 6.6, 6.7 | `references_of`（`me` の移動だけ ID を書く） | TK3 |
| 6.8 | 1 体でも同じ道を通る | TK3 |
| 6.9, 6.10 | 結線の在る席だけを毎回集める | TW1 |
| 6.11 | `WindowHidden` と `OverlapReport::Hidden` | TW2, TK6 |
| 7.1, 7.3 | 止める条件を持たない | TK1, TA1 |
| 7.2, 7.4, 7.5, 7.6 | `named_fields` の 1 語 | TA1 |
| 8.1, 8.2, 8.3 | `ExternalStates` の 2 欄と `on_second_change` | TK6 |
| 8.4 | `geometry_refs`（後から着地した方が呼ぶ） | TK6 |
| 8.5 | `on_second_change` のほかの行を変えない | TK6 |
| 9.1 | `change::drop_reason` | TK7 |
| 9.2 | `sstp::is_greeting` と、席ごとの `in_motion`【問 2】 | TK7, TW3 |
| 9.3 | 送った時だけ `notified` を書く | TK7 |
| 9.4, 9.5 | `State` と一緒に空から始まる | TK7, TE4 |
| 9.6 | `judge` の保ちと `overlap_unreadable` の記録 | TJ3, TW4 |
| 9.7 | 今の往復の失敗の扱いと、`overlap_report_send_failed` | TK7, TW4 |
| 9.8 | 変わらない判定は `trace!` だけ | TK7, TK9 |
| 9.9 | どの道も `tracing` だけを使う | TW4 |
| 10.1, 10.2, 10.3, 10.4 | 「仮の答えと直す所」・最初の作業 | — |
| 10.5, 10.6 | 「測ってから足す分」・最初の作業 | — |
| 11.1, 11.2, 11.3 | Testing Strategy | 全部 |
| 11.4, 11.5, 11.6 | 「台帳と文書」 | TL1 |

## Components and Interfaces

| Component | 層 | 役割 | 要件 | 契約 |
| --- | --- | --- | --- | --- |
| KvLines（`kv/lines.rs`） | areka-parsers | 行を書かれた順に返す | 3.4, 3.6 | Service |
| OpaqueBounds（`opaque_bounds.rs`） | areka-emo-compose | 透明でない所を囲む矩形 | 2.1, 2.2 | Service |
| OverlapOutline（`overlap_outline.rs`） | areka-emo-present | 画面に出ている外形 | 2.1, 2.2, 2.6, 2.7 | Service |
| OverlapRatios（`overlap_ratio.rs`）と SeatOverlapRatios（`seat_windows.rs`） | areka-placement | 縮小率の値と、席への据え付け | 3.1〜3.7 | Service, State |
| TimedWindows と EndedMoves | areka-runtime | 動いている移動と終わった移動 | 1.11, 4.3, 5.1〜5.5 | State |
| OverlapJudge・OverlapMovers | areka-runtime・純粋 | 判定と、動いているキャラクター | 2.3〜2.5, 5.1〜5.5, 9.6 | Service |
| OverlapWatch（`overlap_watch.rs`） | areka-runtime | 周期・材料集め・伝言 | 2.8, 2.9, 4.1〜4.5, 6.3, 6.9〜6.11 | State |
| OverlapReport（`overlap.rs`） | areka-kanade | 伝言の型 | 1.x, 6.x | Event |
| OverlapSchedule（`schedule/overlap.rs`） | areka-kanade・純粋 | 送るかと何を送るか | 1.x, 5.1, 5.4, 6.x, 8.x, 9.x | Event, State |

### KvLines（`areka-parsers/src/kv/lines.rs`）

```rust
/// `鍵,値` の 1 行（鍵と値は前後の空白を除いた物・行の番号は 1 から）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KvLine<'a> { pub line: usize, pub key: &'a str, pub value: &'a str }

/// 書かれた順に全部の行を返す。同じ鍵も畳まない。読み飛ばす行の決まりは `parse_kv` と同じ。
pub fn kv_lines(text: &str) -> impl Iterator<Item = KvLine<'_>>;
```

`parse_kv_with_line` はこの列を後勝ちで畳むだけにする。行の分け方の決まりは 1 か所に残る。

### OpaqueBounds（`areka-emo-compose/src/opaque_bounds.rs`）

```rust
/// 透明でない所を囲む矩形（原寸の画素・外形の左上が原点・半開・空にならない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpaqueBounds { pub left: u32, pub top: u32, pub right: u32, pub bottom: u32 }

/// 計画が描く絵を囲む矩形。描く所が無ければ `None`。`plan.extent` で切る。
pub fn plan_opaque_bounds(plan: &DrawPlan, atlas: &AtlasTable) -> Option<OpaqueBounds>;

/// 面の絵と、面のアニメーションの描くコマを全部重ねた矩形。`binds` に無い着せ替えのアニメーションは除く。
/// 面の外形で切る。
pub fn animated_opaque_bounds(
    world: &EmoWorld, atlas: &AtlasTable, surface_id: u32, binds: &BindSet,
) -> Option<OpaqueBounds>;
```

**`plan_opaque_bounds`**: 項を順に読み、まとめ（`GroupBegin`〜`GroupEnd`）ごとに矩形を 1 つ持つ。矩形の型は `plan_cap.rs` の `Area` を使う。絵の矩形は、画像ごとの `trim_offset` と `uv_rect`（α が 1 以上の画素を囲む矩形）を `fit.map_rect` で広げ、`transform.offset()` を足した物である。

まとめの中の座標は、まとめの左上からの値で、置き場は足されていない（`plan_mix.rs` の `push_items`）。したがって、まとめを閉じるときに、中の矩形を `fit.map_rect` で広げ（`fit` が無ければそのまま）、まとめの `transform.offset()` を足して、1 つ外の座標へ移す。それから、まとめの重ね方で外の矩形に足す。2 段の入れ子でも、内から順に同じことをするだけである。`plan_cap.rs` の `Placed` は、置き場がもう足してある命令の列のための写しなので、使わない。

不透明度 0 の項と、置き場の無い絵は数えない。重ね方ごとの足し方は次のとおりで、どれも実際の外形を含む矩形になる。

| 重ね方 | 矩形 |
| --- | --- |
| `SourceIn`・`DestinationIn`（`reduce`） | 今までの矩形と、項の矩形の交わり |
| `SourceAtop`・`DestinationOut`・`source_atop` つきのブレンド | 今までの矩形のまま |
| `SourceCopy`・`SourceOut`・`DestinationAtop` | 項の矩形 |
| ほか（`SourceOver`・`DestinationOver`・`BoundedSourceCopy`・`Xor`・`Plus`・`MaskInvert`・ふつうのブレンド）と `Fill` | 2 つを囲む矩形 |

切り抜き `crop` と変形 `turn` は、合成の計画の段では必ず `None` である（`draw_plan.rs`・`normalized.rs` の説明）。在れば `debug_assert!` で止め、本番では無い物として数える。

**`animated_opaque_bounds`**: 2 つの外形の走査が共有する `outline_walk::walk` に、面ごとの寄与を渡す。`walk` へ渡す `fit` は、`plan_bounds.rs` と同じく `world.element_fit(親, 行)` を引く。子の答えから大きさを求めると、透明な縁を除いた大きさを元の大きさと取り違えるためである。element の画像と動く絵の子も、`element_fit(面, 行)` で広げる。element の画像は透明でない矩形、動く絵の子は全部のコマの矩形、取り込んだ絵のコマは原寸で数える。たどる pattern は `is_implemented_name` が真の物だけである。広がりの予算と循環の扱いは `walk` のままで、覚え（`Memo`）は使わない。

### OverlapOutline（`areka-emo-present/src/presenter/overlap_outline.rs`）

```rust
/// 判定に使う、画面に出ている絵の外形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapOutline {
    /// 見えていない（判定から外す）。
    NotShown,
    /// 見えているが読めない。中身は記録に出す理由。
    Unreadable(&'static str),
    /// 窓の左上からの物理の画素。
    Shown(OutlinePx),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutlinePx { pub left: i64, pub top: i64, pub right: i64, pub bottom: i64 }

impl EmoPresenter {
    pub fn overlap_outline(&self, target: TargetId) -> OverlapOutline;
}

impl TagScale {
    /// 原寸の矩形 [左, 上, 右, 下] を窓の物理の画素へ写す。負の軸は裏返す。丸めは `extent` と同じ。
    pub fn place_rect(self, k: ScaleRatio, native: (u32, u32), rect: [u32; 4]) -> [i64; 4];
}
```

`overlap_outline` は次の順に見る。

1. 対象が無い・`visible` が偽・`current_surface_id` が無い・不透明度が 0・倍率に 0 の軸がある、のどれかなら `NotShown`。
2. 覚え（面の番号と着せ替えが鍵）に在れば、その原寸の矩形を使う。無ければ、コマを空にした `PatternState` で計画を組み、`plan_opaque_bounds` を求める。計画を組めなければ `Unreadable("plan_failed")`。
3. 矩形が無いか、幅か高さが 50 未満（`SMALL_OUTLINE_PX`）なら、`animated_opaque_bounds` と囲み合わせる。どちらも無ければ `NotShown`（全部が透明な絵）。
4. `target_physical_size` と同じ倍率の組（`window_scale`、無ければ表示成立点の倍率）で `place_rect` へ通す。幅か高さが丸めで 0 になれば 1 画素にする。

- 覚えは `PresentTarget::outline_memo`（`RefCell<Option<(u32, BindSet, Option<OpaqueBounds>)>>`）に 1 件だけ持つ。シェルの差し替えでは対象ごと作り直されて消える。失敗は覚えない。
- 計画は、`compose_alone` と同じく新しい `Composer` で組む。表示の作業場と合成のメモには触らない。
- 後から当てる値（`Looks`）は見ない。`shown_plan` と同じく、値を当てる前の絵である。

### OverlapRatios（`areka-placement/src/overlap_ratio.rs`）

```rust
/// 縮小率（%）。10〜200。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlapRatio(u32);
impl OverlapRatio { pub const DEFAULT: Self = Self(80); pub fn percent(self) -> u32; }

/// 縮小率の表（素の値）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlapRatios { all: Option<OverlapRatio>, scoped: BTreeMap<u32, OverlapRatio> }

impl OverlapRatios {
    /// 4 つの層を畳む。無効な行は飛ばして `warn!(overlap_ratio_invalid)` を 1 行ずつ残す。
    pub fn resolve(ghost: &str, shell: &str) -> Self;
    /// スコープごと → 全体 → 80 の順に引く。
    pub fn of(&self, scope: u32) -> OverlapRatio;
}

/// 鍵の読み。縮小率の鍵でなければ `None`。
enum RatioKey { All, Scope(u32) }
fn ratio_key(key: &str) -> Option<RatioKey>;

// seat_windows.rs
/// 席の縮小率（席の entity に付く）。無い席は既定の表とみなす。
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct SeatOverlapRatios(pub OverlapRatios);
```

- `source.rs` は Bevy に依存しない決まりなので、値の型と Component を分ける。`DescriptSource`・`PreparedPlacement`・`SeatWindowsSeed` は値を運び、`seed_seat_windows_state` と `finish_shell` が Component に包んで据える。
- ゴーストの文面を先に、シェルの文面を後に、行の順で読む。ゴースト側とシェル側のスコープの行は、その番号の値を置き換える。ゴースト側の全体の行は全体の値だけを替える。シェル側の全体の行は、全体の値を替え、それまでのスコープの値を全部消す。これで要件 3.3 の強さの順と 3.4 が 1 つの規則になる。
- 鍵は `seriko.overlap.ratio` と、その前に `sakura.`（0）・`kero.`（1）・`char<数>.`（その番号）を付けた物。`char0.` は 0、`char1.` は 1 と同じスコープとする。今ある `scope_set::char_key_scope` は 0 と 1 を読まないので使わず、`ratio_key` が読む。数は 10 進で、0 のほかは先頭に 0 を付けない。`char02.` は、ほかの descript の鍵と同じく鍵とみなさず、記録も残さない。`MAX_WINDOW_SCOPE` を越える番号も読まない。その番号の記録は、`declared_scopes` の `scope_over_cap` が出している。大文字と小文字は区別する。
- 値は `u32` に読め、10〜200 に入る物だけが有効である。
- 記録の欄は `file`（`ghost`／`shell`）・`line`・`key`・`value`。要件 3.6 の「1 行」は、書かれた 1 行につき 1 行とする。
- `load_descript_source_for_shell` が、復号した文面から `parse_kv` と一緒に求める。この関数は起動の準備・読み直し・シェルの切り替えで 1 回ずつ呼ばれるので、記録もその回数だけ出る。ゴースト側が読めないときは空の文面とする。
- 合成シェル（`composite-shell`）では、合成シェル自身の descript だけを読む。借りた相手の値は読まない。

### TimedWindows と EndedMoves（`areka-runtime/src/frame/`）

```rust
// timed_move.rs — MoveEnded に足す欄
/// 時間つきの移動が動かしていたなら、その範囲。瞬時の移動と、窓が無かった移動は `None`。
pub(crate) travel: Option<Travel>,

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Travel { pub(crate) ignore_sticky_window: bool }

// timed_window.rs
pub(crate) struct Motion<'a> {
    pub(crate) scope: u32, pub(crate) event: Option<&'a str>, pub(crate) travel: Travel,
}
impl TimedWindows {
    /// 動いている移動をスコープの順に返す。
    pub(crate) fn in_motion(&self) -> impl Iterator<Item = Motion<'_>>;
}
pub fn run_timed_window_phase(
    wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World, ended: &mut EndedMoves,
);

// move_complete.rs
/// このフレームで終わった移動（席・終わりの種・区切りを解く時刻）。結線の外に持つ。
#[derive(Default)]
pub struct EndedMoves(Vec<(GhostSeatId, MoveEnded, TimePoint)>);
impl EndedMoves {
    /// 時間つきの移動が 1 つでも終わったか。
    pub(crate) fn any_travel(&self) -> bool;
    /// 席の、時間つきの移動の終わりを集めた順に返す（スコープ・移動の ID・範囲）。
    pub(crate) fn travels_of(
        &self, seat: GhostSeatId,
    ) -> impl Iterator<Item = (u32, Option<&str>, Travel)>;
    /// 席の、区切りの札を持つ終わりを待っている主のトークの番号（パラレルの流れは入れない）。
    pub(crate) fn waits_of(&self, seat: GhostSeatId) -> impl Iterator<Item = TalkId>;
    /// 集めた順に `send_move_finished` へ渡す。
    pub fn send_all(self, world: &World);
}
```

- `travel` を `Some` にするのは `end(flight, …)` だけである。着いた・止めた・ドラッグ・置き換えの 4 つがここを通る。`MoveEnded::missing` と、瞬時の移動の着きは `None` にする。シェルの切り替えで捨てた移動は種を作らないので、4.3 のとおり数えない。
- 瞬時の移動の、書かない軸だけが続く移動（`carry_unwritten_axes`）は、ID の無い動いている移動として数える。
- `send_move_finished` の中身は変えない。

### OverlapMovers（`frame/overlap_movers.rs`）

```rust
/// 動いているキャラクター → 動かしている移動の ID（無ければ空の文字列）。
/// 動いている移動も終わった移動も無い席では呼ばない。
pub(super) fn movers<'a>(
    running: impl Iterator<Item = (u32, Option<&'a str>, Travel)> + Clone,
    ended: impl Iterator<Item = (u32, Option<&'a str>, Travel)> + Clone,
    partners_of: impl Fn(u32) -> Vec<u32>,
) -> BTreeMap<u32, &'a str>;
```

次の順に、まだ載っていないスコープだけを足す。前の行が勝つ。

1. 自分の移動が動いている。その移動の ID を使う。時間をかけた次の移動へ置き換わったときは、新しい移動の ID になる。瞬時の移動が片方の軸だけを置き換えたときは、残りの軸が ID の無い移動として動き続けるので、空になる。
2. 自分の移動がこのフレームで終わり、動き続ける軸が 1 つも無い。終わった移動の ID を使う。同じスコープに 2 つ以上あれば、後の物を使う。瞬時の移動が動いていた軸を全部置き換えたときも、ここに当たる。
3. 組で、動いている移動に連れられている。`ignore_sticky_window` が真の移動からは足さない。2 つの移動が同じ相方を動かすときは、小さいスコープの移動の ID を使う。
4. 組で、このフレームで終わった移動に連れられていた。

要件 5.5 の「次の移動へ置き換わって終わったとき」の「移動」は、用語のとおり時間をかけた移動だけを指す。瞬時の移動の `--event=` の ID は、Reference3 に載せない。組の相手は `StickyGroupLedger::partners_of` を、判定の時点の帳簿で引く。

### OverlapJudge（`frame/overlap_judge.rs`）

```rust
/// 判定の矩形。1 画素を 200 に割った整数の座標（半開）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct JudgeRect { left: i64, top: i64, right: i64, bottom: i64 }
impl JudgeRect {
    /// 画面の上の外形（物理の画素）に、中心を保って縮小率を掛ける。
    pub(super) fn new(outline: [i64; 4], ratio: OverlapRatio) -> Self;
    /// 面積を持って交わるか。
    pub(super) fn overlaps(&self, other: &Self) -> bool;
    /// 作業領域を全部引いても残りがあるか。`rest` は作業の入れ物（中身は入口で空にする）。
    pub(super) fn outside(&self, work_areas: &[RectPx], rest: &mut Vec<JudgeRect>) -> bool;
}

/// 判定に入れるキャラクター 1 人。`rect` の `None` は、見えているが読めない。
pub(super) struct Candidate { pub window: Entity, pub scope: u32, pub rect: Option<JudgeRect> }

/// 判定の答え。窓の entity で持つ（ゴーストが替われば窓も替わるので、前の答えが移らない）。
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Judged { offscreen: HashSet<Entity>, pairs: HashSet<(Entity, Entity)> }

/// `chars` の並びのまま判定し、答えを `out` に書く（中身は入口で空にし、入れ物は使い回す）。
/// 組の左は並びの前の方。`work_areas` が無ければ見切れは前の答えのまま。
pub(super) fn judge(
    chars: &[Candidate], work_areas: Option<&[RectPx]>, previous: &Judged,
    rest: &mut Vec<JudgeRect>, out: &mut Judged,
);
```

- `new` は、左右なら `100 × (左 + 右) ∓ 率 × (右 − 左)` で求める。割り算が無いので丸めない。
- `judge` は、読めないキャラクターの見切れと、その人を含む組を `previous` から写す。`previous` に無ければ、見切れも重なりも無い。答えに残るのは `chars` に在る窓だけである。

### OverlapWatch（`frame/overlap_watch.rs`）

```rust
/// 判定の段がフレームをまたいで持つ物（World の Resource）。
#[derive(Resource, Default)]
pub struct OverlapWatch {
    last_at: Option<TimePoint>,
    /// 前の答え。
    judged: Judged,
    /// 前に送った答え。今の答えと同じなら、そのまま送り直す。
    snapshot: Option<Arc<OverlapSnapshot>>,
    unreadable: HashSet<Entity>,
    work_areas_missing: bool,
    send_failed: BTreeSet<GhostSeatId>,
    /// 使い回す入れ物（中身は判定の頭で空にする）。
    next: Judged,
    chars: Vec<Candidate>,
    seats: Vec<SeatSpan>,
    rest: Vec<JudgeRect>,
}
/// 結線の在る席 1 つと、`chars` の中のその席の範囲（隠れた席は `None`）。
struct SeatSpan { seat: GhostSeatId, chars: Option<Range<usize>>, in_motion: bool }

const IDLE_INTERVAL_MS: i64 = 2_000;
const MOVING_INTERVAL_MS: i64 = 100;

impl OverlapWatch {
    /// 初めて・移動が終わった・前の判定から間隔が経った、のどれかなら真。
    fn due(&self, now: TimePoint, any_motion: bool, travel_ended: bool) -> bool;
}

/// 段が読む席。本番は席の表と `EmoPresenter`、テストは手元の結線と決めた外形を返す。
pub trait OverlapSeats {
    /// 結線の在る席を、起動した順に渡す。
    fn for_each(&self, visit: &mut dyn FnMut(GhostSeatId, &RuntimeWiring));
    fn outline(&self, seat: GhostSeatId, wiring: &RuntimeWiring, scope: u32) -> OverlapOutline;
}

/// 全体のイベントに書くゴーストの名前。
fn ghost_label(world: &World, seat: GhostSeatId) -> &str;
/// 今の答えが、前に送った答えと同じか。作らずに、並びをたどって 1 つずつ比べる。
fn same_as_sent(
    sent: &OverlapSnapshot, world: &World, seats: &[SeatSpan], chars: &[Candidate], now: &Judged,
) -> bool;
/// `frame_system` が席の繰り返しの後に呼ぶ。
pub(super) fn run_overlap_step(world: &mut World, ended: &EndedMoves);
/// 席の読み口を渡す形（席の表に結線を置かないテストも使う）。
pub fn run_overlap_step_with(
    watch: &mut OverlapWatch, world: &World, seats: &dyn OverlapSeats, ended: &EndedMoves,
);
```

`run_overlap_step` は、World に `OverlapWatch` が無ければ既定の値で入れ、`resource_scope` で借りて段を回す（`work_area_sync.rs` の `MonitorWatch` と同じ形）。段が受けるのは `&World` だけなので、窓と絵へは書けない（2.9）。段の順は次のとおり。

1. `resolve_frame_now` が `None` なら戻る。
2. 席を借りたまま回し、どれかの席の `in_motion` に移動が在るかを見る。`due` が偽なら戻る。毎フレーム行うのはここまでで、判定はしない。
3. 結線の在る席を起動した順に見る。キャラクターの窓のどれか 1 つにでも `WindowHidden` が付いていれば、隠れた席として候補に入れない。
4. ほかの席は、窓の在るスコープを小さい順に見る。外形が `NotShown` なら外す。`Shown` なら、`WindowPos.position` を足して画面の座標にし、席の `SeatOverlapRatios` を掛ける。外形か位置が読めなければ、`rect` を `None` にして残す。席の `in_motion` は、その席に動いている移動が在るか、このフレームで時間つきの移動が終わったときに真にする。
5. `MonitorSnapshot` が無いか空なら、作業領域を `None` として判定する。
6. 読めない状態に変わった窓と作業領域だけ、`warn!(event = "overlap_unreadable", seat, ghost, scope, reason)` を残す。
7. 判定し、`judged` と `next` を入れ替える。どの席の `in_motion` も偽で、`same_as_sent` が真なら、前の `snapshot` を使う。違えば新しい `OverlapSnapshot` を作って置き換える。
8. 席ごとに `SessionHooks::kanade` を引いて送る。隠れた席へは `Hidden` を送る。送り手が無ければ（切り替えの間）何もしない。`send` が失敗したら、続く間に 1 回だけ `warn!(event = "overlap_report_send_failed", seat, ghost)` を残す。

**確保の約束。** 移動が無く、答えと名前が前と同じ判定は、段の中でヒープを確保しない。判定しないフレームも同じである。守り方は次のとおり。

- 席の一覧は `seats_in_map` で回す。8 席までは確保しない。
- 候補・答え・矩形の残りは `OverlapWatch` の入れ物を使い回す。初めの判定で広がった後は広がらない。
- 名前は `&str` のまま比べ、`moving` は前の答えのどのゴーストでも空であることを確かめる。`String` を作るのは、新しい `OverlapSnapshot` を作るときだけである。
- `ended_waits` は空の `Vec` で、確保しない。`EndedMoves` も、終わった移動が無ければ確保しない。
- 記録の欄には、作らずに渡せる値だけを使う。

約束の外が 2 つある。1 つは移動の間で、`movers` と新しい答えのために確保する。移動の間は、今も組の相方を動かす道が毎フレーム確保する。もう 1 つは kanade への送りで、標準の `mpsc` が、送り手の側で 31 通ごとに 1 回、箱をまとめて確保する。これは今の `Tick` などと同じ費用である。`alloc_idle_tests.rs` の席には kanade の送り手が無いので、送りは数に入らない。

`ghost_label` は、`GhostSeatNames::sakura_name`、空なら `name` を返す。

段は相別の所要の記録（`phase_cost`）の外に在る。所要は、判定した回だけ `trace!(event = "overlap_judged", chars, pairs, offscreen)` の前後で測れる。

### OverlapReport（`areka-kanade/src/overlap.rs`）

```rust
/// 判定の伝言（画面側 → kanade）。判定のたびに席ごとに 1 通。
#[derive(Debug, Clone)]
pub enum OverlapReport {
    /// このゴーストは隠れている。
    Hidden,
    Judged {
        snapshot: Arc<OverlapSnapshot>,
        /// 受け取るゴーストの、`snapshot.ghosts` での位置。
        me: usize,
        /// 受け取るゴーストのキャラクターの移動が動いているか、このフレームで終わった。
        in_motion: bool,
        /// このフレームで終わった移動の区切りを待っている主のトーク（このゴーストの分）。
        ended_waits: Vec<TalkId>,
    },
}

/// 1 回の判定の答え。全部のゴーストへ同じ物を渡す。答えが変わらない間は、次の判定でも同じ `Arc` を渡す。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct OverlapSnapshot {
    /// 見えているゴースト。起動した順。
    pub ghosts: Vec<OverlapGhost>,
    /// 重なっている組。（ゴーストの位置, スコープ）の小さい方が左で、組も小さい順。
    pub pairs: Vec<[(usize, u32); 2]>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct OverlapGhost {
    pub name: String,
    /// 見切れているスコープ。小さい順。
    pub offscreen: Vec<u32>,
    /// 動いているスコープ → 移動の ID（無ければ空）。
    pub moving: BTreeMap<u32, String>,
}
```

`msg.rs` に腕 `KanadeMsg::Overlap(OverlapReport)` を足す。`actor.rs` の腕は `KanadeMsg::Overlap(report) => Input::Overlap(report),` の 1 行だけで、返信端は無い。

### OverlapSchedule（`areka-kanade/src/schedule/overlap.rs`）

```rust
/// 送る順に並べた 4 つのイベント。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind { Overlap, Offscreen, OtherOverlap, OtherOffscreen }

/// Reference0 の要素 1 つ（見切れは 1 人、重なりは 2 人の綴り）。
type Element = Vec<String>;

/// 運行の状態に持つ物。ゴーストの SHIORI ごとに新品。
#[derive(Debug, Default)]
pub(crate) struct OverlapState {
    /// 前に知らせた内容（`Kind` の順）。
    notified: [Vec<Element>; 4],
    /// この伝言で、まだ送っていない知らせ。伝言の処理の外では空。
    queue: VecDeque<Pending>,
    /// 判定の知らせの直前に、終わった移動の区切りを待っていた今のトーク。
    waited: Option<TalkId>,
    /// 違いが無いと確かめた最後の答え。同じ `Arc` が届けば比べずに終わる。
    settled: Option<Arc<OverlapSnapshot>>,
    /// 1 通の伝言の知らせを続けて送っている間か。
    chaining: bool,
    /// 最後の伝言の知らせの返事が置き換えたトーク（多くて 4 つ）。
    replaced: Vec<TalkId>,
}
struct Pending { kind: Kind, now: Vec<Element>, references: Vec<String> }

pub(super) fn on_overlap(state: State, report: OverlapReport) -> (State, Vec<Action>);
/// 見えているゴーストの答えから、`kind` の Reference0 の要素を並べる（`me` は自分の位置）。
fn elements_of(kind: Kind, snapshot: &OverlapSnapshot, me: usize) -> Vec<Element>;
/// Reference0〜3 を組む（必ず 4 要素）。
fn references_of(
    kind: Kind, now: &[Element], before: &[Element], snapshot: &OverlapSnapshot, me: usize,
) -> Vec<String>;
/// 往復の無い一括の末尾へ、次の知らせを 1 つ足す。送れない時期なら列を空にする。
pub(super) fn send_next(state: &mut State, actions: &mut Vec<Action>);
/// `talk` が、判定の知らせの直前まで区切りを待っていたトークか。答えによらず控えを空にする。
pub(super) fn take_waited(state: &mut State, talk: Option<TalkId>) -> bool;
/// `start_talk` が今のトークを置き換える直前に呼ぶ。続けて送っている間だけ `old` を控える。
pub(super) fn note_replaced(state: &mut State, old: Option<TalkId>);
/// 遅れて届いた完了通知が、判定の返事に置き換えられたトークの物か。
pub(super) fn is_replaced(state: &State, talk: TalkId) -> bool;
/// 今のトークの完了を受けたとき、`prev_talk` と一緒に控えを空にする。
pub(super) fn forget_replaced(state: &mut State);
/// 時間のイベントの Reference1・2（見切れ・重なり）。
pub(super) fn geometry_refs(snapshot: &ExecutionSnapshot) -> [&'static str; 2];
```

**`on_overlap`**

1. `Hidden` なら、写しの `offscreen`・`overlapping` を偽にして終わる。`notified` は変えない。
2. `Judged` なら、どの相でも写しの 2 欄を書く。`offscreen` は自分の見切れが空でないか、`overlapping` は自分の中の組があるか。`Hidden` でも `Judged` でも、`waited` を毎回書き直し、`replaced` を空にする。
3. `drop_reason` が理由を返すか、`is_greeting` が真で `in_motion` が偽なら、`trace!` を残して終わる。
4. `settled` と同じ `Arc` なら終わる。ふだんの判定はここまでで、要素の並びを作らない。
5. 4 つの `Kind` ごとに今の要素を作り、`notified` と違う物を順に `queue` へ入れる。違いが無ければ `settled` に置く。在れば `settled` を空にし、`chaining` を真にする。行動は返さない。最初の 1 つも `send_next` が足す。

**`send_next`** は `post_settle::settle` の最後に呼ばれる。一括に往復が無く、`queue` が空でなければ、`drop_reason` をもう 1 度見る。送れるなら 1 つ取り出し、`notified` を書き、`EventId::Static` の GET を足す。`Status` はその時点のスナップショットから作る。送れなければ `queue` を空にする。一括に往復が無く `queue` も空なら、`chaining` を偽にする。翻訳の往復（`OnTranslate`）が挟まる間は一括に往復が在るので、次の知らせはその台詞の再生が始まった後になる。

**Reference**

| 番号 | 自分のイベント | 全体のイベント |
| --- | --- | --- |
| 0 | `ID` か `ID-ID` をバイト値 1 で区切る。無ければ空 | `名前/ID` か `名前/ID-名前/ID` |
| 1 | `notified` を同じ形で書く | 同じ |
| 2 | 自分の `moving` のうち、番号 0 か 1 の要素に出てくる物 | 全部のゴーストの `moving` のうち、同じ物 |
| 3 | 番号 2 と同じ順の ID | `me` のゴーストの物だけ ID、ほかは空 |

番号 2 と 3 の要素の数は必ず同じである。動いている人が 1 人で ID が無ければ、番号 3 は空の文字列になる。

**移動の終わりの知らせ**: `on_move_complete` の主のトークの同期の移動に掛かる「今のトークか」の条件を、「今のトークか、控えていたトークか」にする。照らすのは `FlowId::main_talk` の番号で、パラレルの流れの知らせをいつも送る今の決まりは変えない。`take_waited` は、条件より先に、どの `MoveComplete` でも 1 回呼ぶ。今のトークのままのときに控えが残ると、後の瞬時の移動の知らせを、置き換わった後に送ってしまうためである。`waited` を書くのは、伝言の `ended_waits` に今のトークが在るときだけである。

**続けて置き換えたトークの控え**: 今の `State::prev_talk` は 1 世代だけで、`start_talk` のたびに書き換わる。4 つの返事がどれも台本なら、1 通の伝言で最大 4 回置き換わり、初めの方のトークの遅い完了通知が `error!(unknown_talk_done)` になる。そこで、`start_talk` が `prev_talk` を書く直前に `note_replaced(state, 今のトーク)` を呼び、`chaining` の間だけ控える。`on_talk_done` の、今のトークと違う番号の腕は、`prev_talk` と同じか `is_replaced` が真なら、今ある `info!(talk_done_stale)` を残して棄却する。控えを空にするのは、`prev_talk` を消すのと同じ「今のトークの完了」と、次の判定の伝言の 2 か所である。伝言の後の `OnMoveComplete` の返事がもう 1 度置き換えても、控えは残る。知らない番号はこれまでどおり `error!` になる。

**`OnSecondChange`**: `events.rs` の固定値 `REF1_OFFSCREEN_M1`・`REF2_OVERLAP_M1` を消し、`geometry_refs` の値を書く。間隔・GET と NOTIFY の分け方・ほかの Reference は変えない。`minute-hour-events` の設計は、`on_second_change` を新しいファイル `schedule/events_time.rs` へ移し、3 つの時刻のイベントを 1 つの関数から作ると決めている。先に着地していれば、その関数の、固定値 `0` を入れる 1 か所を `geometry_refs` に替えると、3 つに同じ値が入る。固定値の定数 2 つも、移った先で消す。この spec が先なら `events.rs` の中で直し、`minute-hour-events` は `geometry_refs` を呼ぶ形のまま移すので、2 つの新しいイベントにも値が入る。`ExecutionSnapshot` には、向こうの `idle_secs` とこの spec の 2 欄が並ぶ。どちらの場合も `Status` ヘッダには載せない。

**記録**: 送るたびに `debug!(event = "overlap_event_sent", id, reference0, reference1, reference2, reference3)` を 1 行残す。変わらなかった判定と、送らない時期の判定は `trace!` だけにする。

### 許す名前の表

表は `schedule/events_allowed.rs` に在る（着地した `key-press-event` が `events.rs` から移し、`events.rs` が再公開している）。その末尾に 4 語を足す。

- `// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnOverlap:1` の形の URL を、1 語ごとに付ける。`ukadoc-catalog-refresh` が先に着地していれば、カタログの新しい URL で書く。
- `shiori-capability-notify` の設計は、表を `events.rs` に残す前提で書かれている。表はもう移っているので、この spec は `events_allowed.rs` だけに足す。

イベントの Reference の説明は、`events.rs` の頭の表でなく `schedule/overlap.rs` の頭に書く。

### `--option=force-overlap-events`

`named_fields` の `option` の腕で、`force-overlap-events`（大文字と小文字を問わない）を記録なしに読む。値は持たない。`--option=` は何度書いても全部読まれるので、`ignore-sticky-window` と両方が働く。旧い位置の形は `named_fields` を通らないので変わらない。

### 台帳と文書

実装のときに書く。

- `shiori.toml` の 4 行: 状態・持ち主・根拠・`note`。`OnSecondChange` の行の、Reference1・2 が固定値だという記述も実際の値に直す。`sakura-script.toml` の `\![move]`・`\![moveasync]` の `note` から、この spec を待つという文を消す。`seriko.overlap.ratio` の行は、`ukadoc-catalog-refresh` が足していれば直す。
- `compat-architecture.md` §8: 正典が黙る点の決め（この設計の「決めたこと」の 1・3・8・14、仮の答えの残り）、両方のイベントが台本を返すと先の `\![moveasync,cancel]` が失われうること、止める設定を持たないこと、`OnMoveComplete` より先に送ること。146 行目の「`force-overlap-events` と移動中の判定は…」を実際の動きに直す。
- 受け手の表（`consumer_ledger.rs`）と `check_script` は、2026-12-23 の `main` ではオプションの単位で見ない。判定は足さない。`check-script-arg-checks` が先に着地していれば、同じ読み手 `parse_move_directive` を通ることをテストで確かめる。
- 作者向けのマニュアル `book/src/authors.md` の「台本と更新で SSP と違う所」: 4 つのイベントが届く時機、`seriko.overlap.ratio`、止める設定を持たないこと、測りで残った違い。

## 仮の答えと直す所

**M1〜M14 を SSP で測ることが、実装の最初の作業である。** 判定とイベントを作る前に測り、SSP の版・手順・結果をこのフォルダに記録する。測った値が正典の記述と違えば、値を決める前に開発者へ報告する。測れなかった項目は「未確認」と書く。

| 番号 | 仮の答え | 外れたら直す所 |
| --- | --- | --- |
| M1 | 絵の透明でない外形に、表示の倍率と縮小率を掛ける。50 画素以上ならコマを入れない | `overlap_outline` の 2 と 3 の段。窓の矩形なら、原寸の全体 `(0,0)`〜`native_size` を返す。コマを入れるなら `shown_plan` の計画を使う |
| M2 | 倍率を掛ける前の幅か高さの、どちらかが 50 未満 | `overlap_outline` の 3 の段の条件と `SMALL_OUTLINE_PX`。倍率の後なら 4 の段の後で比べる |
| M3 | 全モニタの作業領域を合わせた範囲に収まれば見切れでない | `JudgeRect::outside`。モニタ 1 枚なら、今ある `work_area_for_window` で選んだ 1 枚だけを渡す |
| M4 | 瞬時の移動では Reference2・3 が空 | 瞬時の移動の着きの `travel` を `Some` にし、ID の無い瞬時の移動にも種を作る（`land_instant`）。4.3 の判定も増えるので、要件 4.3・5.4 を直す |
| M5 | 終わったときに 1 回判定し、終わった移動のキャラクターを載せる | 判定しないなら `due` の `travel_ended` を外す。載せないなら `movers` に終わった移動を渡さない |
| M6 | ID の小さい順・4 つのイベントの順 | `OverlapSnapshot` の並びと、`Kind` の順 |
| M7 | 起動から重なっていれば、挨拶の後に届く | `on_overlap` の 3 の段の条件。届かないなら、最初の判定を送らずに `notified` へ写す 1 行を足す |
| M8 | 辺が接しただけでは重なりにも見切れにもしない | `overlaps` と `outside` の比べの等号 |
| M9 | 1 体でも全体のイベントが届く | `on_overlap` の 5 の段で、`ghosts` が 1 つなら全体の 2 つを飛ばす |
| M10 | 見えないキャラクターを入れない | `overlap_outline` の 1 の段の条件 |
| M11 | 自分のゴーストの誰か 1 人でも当たれば 1 | `on_overlap` の 2 の段の 2 つの式 |
| M12 | 返事が `cancel` を書かなければ、移動は続く | 下の「範囲の外へ出る 2 つ」 |
| M13 | 後に届いた返事が残る。見切れと重なりが先、`OnMoveComplete` が後。続けて届いた 2 つの返事がどちらも台本なら、先の返事の `\![moveasync,cancel]` は効かないことがある（測りに「先の返事の `cancel` が効くか」を足す） | 順だけなら `frame_system` の 2 行を入れ替え、`ended_waits` と `take_waited` を外す。残る返事か、先の `cancel` の効き方が違うなら、下の「範囲の外へ出る 2 つ」 |

**骨組みに触れうる 3 つ（M1・M5・M9）も、直しは 1 つの部品に収まる。**

- M1: 判定の段は `OverlapOutline` だけを見る。窓の矩形と分かれば、`opaque_bounds.rs` を作らない。測りを先に行うので、作ってから捨てることは無い。
- M5: 終わりの判定が要らなくても、`EndedMoves` は残す。2 秒か 100 ミリ秒の判定と移動の終わりが同じフレームに重なったときの順（要件 1.11）を守るのに使う。
- M9: 伝言は 1 体でも同じ形なので、kanade の条件 1 つで済む。

したがって、測る前に設計を止める必要は無いと判断した。

**範囲の外へ出る 2 つ。** どちらも、実装の担当者は直す前に開発者へ報告する。

- M12 で移動が止まると分かったとき: 台本の置き換えで移動を止める決まりは、このイベントだけでなく、全部の置き換えに効く。直す所は、トークの始まりの知らせ（`TalkLifecycleSignal::TalkStarted`）を受ける可視性の相から、`TimedWindows` のそのトークの移動を止める口を呼ぶことで、`window-timed-directives` が決めた動きが変わる。
- M13 で先の返事が残る、後の返事が待つ、または先の返事の `cancel` が必ず効くと分かったとき: `value_replaces_active_talk` が決める、全部のイベントに共通の動きである。

外形を数える α の境（areka は 1 以上）も M1 と一緒に測る。違えば、画像を読み込むときに判定用の矩形を別に求めることになる。画像の読み込みはこの spec の範囲の外なので、開発者へ報告してから決める。

## 測ってから足す分: `#kasanari`・`#mikire`・`#mikirezu`

3 つの持ち主はこの spec である。ただし、この設計はまだ 3 つを含まない。正典には名前と「自動再生」という語しか無く、書き方・始まり・終わり・繰り返しの定義が見つからないためである。

2026-12-23 に当たった所: ukadoc の `animation*.interval` の語の一覧・`animation*.name`・`surface.alias`・プロパティの一覧、SSP のヘルプの「設定：ゴースト(1)」と「開発用パレット」、Web の検索。長いページの一部は、要約での確かめに留まる。名前が出るのは、`seriko.overlap.ratio`・`\![move]` の説明・4 つのイベントの説明だけだった。

**進め方**: M14 を SSP で測り、ほかの実装へ進む前に、要件・設計・タスクへ 3 つの分を足して開発者の承認を得る。測っても分からなければ、止めて報告する。

**今の設計から使える物**: 判定の答え `OverlapSnapshot` は、見切れているスコープと重なっている組を持つ。3 つを始める合図は、この答えから作れる見込みである。`areka-seriko` への運び方は、書き方が分かってから決める。

**順**: `seriko-script-triggers`（`areka-seriko` の再生の始め方を触る）と `keyframe-definition`（`animation*.name` の読み手を作る）の後に実装する。同じファイルを触るので、同時に実装しない。

## Error Handling

| 起きること | 扱い | 記録 |
| --- | --- | --- |
| 縮小率の値が無効 | その行を無い物とする | `warn!(overlap_ratio_invalid)` を書かれた 1 行につき 1 行 |
| 外形・位置・作業領域が読めない | 前の答えを保つ。1 度も読めていなければ、見切れも重なりも無い | `warn!(overlap_unreadable)` を、読めない状態に変わったときだけ |
| kanade へ送れない | その回は捨てる。次の判定で送り直す | `warn!(overlap_report_send_failed)` を、続く間に 1 回 |
| SHIORI がエラーを返した | 今の扱いのまま、返事なしとする。知らせた物として扱う | 今の `warn!(shiori_error_response)` |
| SHIORI との往復が失敗した | 今の扱いのまま、終了へ進む | 今の `error!(shiori_failed)` |
| 送れない時期・挨拶の間 | 前に知らせた内容を保つ | `trace!` |

どの道もメッセージボックスを出さない。

## Testing Strategy

実物の窓・SHIORI・SSP は使わない。記号は「Requirements Traceability」の「テスト」の欄に対応する。

**純粋な計算**

- **TC1**（`opaque_bounds_tests.rs`）: 透明な縁を持つ 2 枚の絵、拡大と裏返しのある element、入れ子のまとめ、`reduce`・`replace`・`overlay-fast`・黒い塗り、外形の左上へはみ出す絵、全部が透明な絵で、矩形を等値で比べる。入れ子のまとめは、置き場が 0 でない物を、大きさつき・大きさなし・2 段の 3 通りで確かめる（2.1）。
- **TC2**（同）: まばたき（抽選）・着ている着せ替え・着ていない着せ替え・動く絵の子を持つ面で、着ていない分だけが入らない。透明な縁を持つ子の面を `--scaling` つきで置くと、子の元の大きさから求めた倍率で広がる（2.2）。
- **TD1**（`overlap_ratio_tests.rs`）: 4 つの層の有る無し 16 通り。シェルの全体の行の前と後のスコープの行。9・10・200・201・`80.5`・`80%`・空の値。有効な行の後に無効な行があると前の値が残る。`char1.` と `kero.` は後の行が勝つ。`char2.` は 2 に効き、`char02.` と上限を越える番号は効かない（3.1〜3.6・11.2）。
- **TD2**（`kv/parse_tests.rs`）: `kv_lines` が同じ鍵の行を全部返し、`parse_kv` の答えが変わらない（3.6）。
- **TD3**（`source_tests.rs`・`frame/switch` のテスト）: 起動とシェルの切り替えの後、席の `SeatOverlapRatios` が新しい descript の値になる（3.7）。
- **TJ1**（`overlap_judge_tests.rs`）: 縮小率 80・100・200 の矩形、奇数の幅、辺の接し、1/200 画素の重なり、2 枚のモニタにまたがる矩形、モニタの間の帯、段違いのモニタの角、全部が外に出た矩形（2.1・2.3〜2.5）。
- **TJ2・TJ3**（同）: 答えの並び（1.3・1.4）。読めないキャラクターが前の見切れと組を保つ・初めから読めない・読めないまま窓が消える・作業領域が無い（9.6）。
- **TM1**（`overlap_movers_tests.rs`）: 決まりの 4 つの行を 1 行ずつ。`ignore-sticky-window`・相方自身の移動・時間つきの置き換え・ID の無い移動。瞬時の移動が両方の軸を置き換えると終わった移動の ID、片方の軸だけなら空になる（5.1〜5.5）。
- **TA1**（`move_cue_args_tests.rs`）: `force-overlap-events` が記録を残さず、`ignore-sticky-window` と並べて両方効き、ほかの知らないオプションは記録され、位置の形は変わらない（7.2・7.4〜7.6）。

**kanade（`step` を直接呼ぶ）**

- **TK1**（`overlap_tests.rs`）: 重なる → 離れる → 同じ、の 3 通の伝言で、GET の数と Reference0・1（1.1〜1.7・7.1）。
- **TK2**（同）: 動いている人が Reference0 だけ・1 だけ・どちらにも無い場合の Reference2・3 と、ID の無い移動の空の要素（5.1・5.3・5.4）。
- **TK3**（同）: 2 体のゴーストで、綴り・自分の分・ほかのゴーストの移動の空の要素・1 体だけの場合・名前が同じ 2 体（6.1〜6.8）。
- **TK4**（`overlap_order_tests.rs`）: 4 つが同時に変わると、返事を入れるたびに次の GET が 1 つ出て、順が決まりどおり。返事が台本なら今のトークが置き換わり、204 なら変わらない。翻訳が挟まっても順が変わらない（1.8〜1.10）。
- **TK5**（同）: 同期の移動を待つトークを判定の返事が置き換えた直後の `MoveComplete` が、NOTIFY を 1 つ出す。`ended_waits` が空なら今と同じく出ない。2 度目は出ない。今のトークのままで 1 度受けた後に台本が置き換わっても、控えが残らず、次の知らせは出ない（1.11）。
- **TK6**（同）: 判定の前・見切れ・重なり・`Hidden` の後の `OnSecondChange` の Reference1・2 と、変わらない Reference0・3・GET と NOTIFY（8.1〜8.5・6.11）。
- **TK7**（`overlap_tests.rs`）: 起動の各相・終了と切り替えの待ち・挨拶の間で送らず、`notified` が変わらず、明けた後の伝言で送る。挨拶の間でも `in_motion` なら送り、偽ならほかのゴーストの `moving` が在っても送らない。列の途中で終了の待ちに入ると残りを送らない。新しい `State` は空から始まる。変わらない伝言は `debug!` 以上の記録を残さない（9.1〜9.5・9.7・9.8）。
- **TK8**（`overlap_order_tests.rs`）: 4 つの返事がどれも台本のとき、置き換わった 4 つのトークの遅い `TalkDone` が、どれも `talk_done_stale` の `info!` になる。続く `OnMoveComplete` の返事でもう 1 度置き換わっても同じである。今のトークの完了の後と、次の伝言の後は、同じ番号が `unknown_talk_done` になる。知らない番号は初めから `unknown_talk_done` になる（1.10）。
- **TK9**（`overlap_tests.rs`）: 同じ `Arc` の伝言を 2 度渡しても、送らず、写しの 2 欄は変わらない。送れない時期に届いた答えは `settled` にならず、明けた後に同じ `Arc` を渡すと送る（9.3・9.8）。

**画面側（`FrameHarness` と、決めた外形を返す `OverlapSeats`）**

- **TW1**（`overlap_watch_tests.rs`）: 2 つの席の伝言が同じ `OverlapSnapshot` を持ち、起動した順に並ぶ。席が増減すると次の判定に出る。段の前後で窓の位置が変わらない（2.8・2.9・6.3・6.9・6.10）。
- **TW2**（同）: 見えないキャラクターと隠れた席が入らず、隠れた席に `Hidden` が届く。作業領域を差し替えると、次の判定で見切れが消える（2.6・2.7・6.11）。
- **TW3**（同）: 時刻を差し込み、ふだんは 1,999 ミリ秒で判定せず 2,000 で判定する。移動の間は 99 と 100。着く・`cancel`・ドラッグ・置き換えの 4 つは、間隔によらず 1 回。瞬時の移動・シェルの切り替え・ドラッグの最中では増えない。片方の席だけで移動が動くと、判定は両方の席に届き、`in_motion` は動いている席だけ真になる（4.1〜4.5・9.2）。
- **TW4**（同）: 読めない状態が続いても記録は 1 行で、読めた後にまた読めなくなると 2 行目が出る。送り手が落ちた席の記録も 1 行（9.6・9.7・9.9）。
- **TW5**（同）: 終わった移動のあるフレームで、受信端に `Overlap`・`MoveFinished` の順に届く。フレームの時刻が無い・席の結線が差し替わった・`events_withheld`・送り手が無い、の 4 つで、`MoveFinished` が届くか区切りが解かれる（1.11）。
- **TW6**（同・`alloc_idle_tests.rs`）: 答えが同じ 2 回の判定で、同じ `Arc` が届く（`Arc::ptr_eq`）。名前か答えが変わると別の `Arc` になる。`alloc_idle_tests.rs` の 5 本（確保 0 回の 3 本と、足した 1 回を見つける 2 本）が、期待を変えずに通る。後の 5 本は Windows で回す（4.1・4.4）。

**表示の層（Windows の画面なしの描画で動く今のテストと同じ土台）**

- **TP1・TP2**（`overlap_outline_tests.rs`）: 面・着せ替え・倍率・裏返しを替えると外形が変わる。再生中のコマでは変わらない。幅 49 と 50。`\s[-1]`・不透明度 0・倍率 0・表示の前・透明な面は `NotShown`（2.1・2.2・2.6・2.7）。

**通し（`areka/src/runtime_tests/overlap_integration_tests.rs`・偽の SHIORI）**

- **TE1**: `\![moveasync,--event=walk]` の途中で `OnOffscreen` が届き、Reference3 が `walk` で、返事の `\![moveasync,cancel]` で窓が止まる（5.6・7.3・11.3）。
- **TE2**: 同じことを、同期の `\![move]` で行う。返事が `cancel` を書かなければ行き先まで続く（5.7・5.8）。
- **TE3**: 壁で着く同期と非同期の移動で、`OnOffscreen` の後に `OnMoveComplete` が届く。同期では、判定の返事が台本を置き換えても届く（1.11）。
- **TE4**: kanade を作り直すと、Reference1 が空の知らせがもう 1 度届く（9.5）。

**TL1**: 網羅台帳の検査と `events_tests.rs` の許す名前の一覧に、4 語が在る（11.4）。

**Windows の実物で確かめること**: M1〜M14 の測りのほかに、静かな間に回るフレームの数と CPU が、判定を足す前と変わらないこと（`idle-cpu-load` の測り方）。画面が消えている間とロックの間に、判定が溜まらないこと。手元のシェルで、計画から求めた外形と、`compose_alone` の画素を数えた外形の差。消す重ね方を使うシェルで反応が目に見えて早まるなら、`overlap_outline` の 2 の段だけを、その計画に限って画素を数える形（research.md の P3）に替える。

## Performance

- ふだんに増えるのは、回ったフレームごとの時刻の比べと、2 秒に 1 回の判定である。フレームは新しく起こさない。ふだんの間隔は、60 Hz で 2.0〜2.5 秒に揺れる見込みである（未確認）。
- 移動が無く、答えが前と同じ判定は、段の中でヒープを確保しない（「OverlapWatch」の確保の約束）。kanade の側も、同じ `Arc` なら要素の並びを作らない。
- 判定 1 回は、キャラクターの数の 2 乗の矩形の比べと、作業領域の枚数の引き算である。絵の計画を組むのは、面か着せ替えが変わった後の 1 回だけである。
- 移動の間は、席ごとに毎秒 10 通の伝言が増える。中身の答えは `Arc` で分け合う。この間は、判定ごとに答えを作り直す。
- SHIORI の返事が遅いと、移動の間の伝言が kanade の受信箱に溜まる。溜まった伝言は順に比べられ、変わった物だけが送られる。古い判定で知らせることはありうるが、最後の伝言で今の状態にそろう。

## ほかの設計との分け合い

2026-12-23 の `origin/main` を見直した。research.md の 7 節の後に入った設計のうち、同じ所を触るのは次のとおりである。`shell-tooltip`・`mcp-shiori-query`・`key-press-event` は 2026-12-30 までに着地した。

| spec | 分け合う所 | 従い方 |
| --- | --- | --- |
| `tasktray-balloon` | `events_allowed.rs` | 同じ形。末尾に行を足す |
| `balloon-canon-residue` | `SeatWindowsSeed`・`switch.rs`・`frame.rs` | 欄と行を足し合うだけ。同時に実装しない |
| `crate-tangle-interface` | `SessionHooks` の `kanade`・`events_withheld` | 着地すると `SessionHooks` が無くなる。「Allowed Dependencies」のとおりに読み替える |
| `minute-hour-events` | `events_time.rs`・`events_allowed.rs`・`ExecutionSnapshot` | 3 つの時刻のイベントを作る 1 つの関数で値を入れる（「`OnSecondChange`」の段） |
| `ukadoc-catalog-refresh` | 網羅台帳・カタログの URL | `seriko.overlap.ratio` の仲間 4 行の持ち主は、向こうがこの spec と書く。根拠の URL は、着地の順に合わせる |
| `os-state-events` | `events_allowed.rs` | 同じ形。末尾に行を足す |
| `timer-raise-directives`・`sstp-receive` | `actor.rs` | 行数を分け合う（「`actor.rs` の行数」） |

- `balloon-directional-offset-keys` は `load_descript_source_for_shell` で警告を 1 回呼ぶ。この spec の読みと並べて置く。
- `actor.rs` の余り 32 行は、ほかの spec と分け合う。数え方と、上限に当たったときの逃がし方は「`actor.rs` の行数」に書いた。
- `currentghost-property-others` は `ExecutionSnapshot` を丸ごと写す。2 欄が増えても、写しの作りは変わらない。
- `surface-overflow-draw` の余白は `WindowPos` に入らない。この spec は OS から窓の矩形を読まない。

## 設計の議論で決めたこと

2026-12-23 に、7 件とも推奨案で確定した。本文の【問 n】は、この節の番号を指す。

1. **両方のイベントが台本を返すと、先の返事の `\![moveasync,cancel]` が失われうる。** 台本の命令は再生の始まりの後の刻み（50 ミリ秒ごと）で出るので、先の返事はその前に置き換わりうる（コードを読んだ見込みで、動かしていない）。`OnOffscreen` で止める台本を書いた作者が `OnOtherOffscreen` にも台詞を書くと、移動が止まらないことがある。
   決定: 送る順は決 7 のままにする。M13 の測りに「先の返事の `cancel` が効くか」を足し、§8 に書く。
2. **起動の挨拶の間の例外を、どのゴーストの移動まで広げるか（要件 9.2）。** どのゴーストの移動でも例外にすると、隣のゴーストが歩いているだけで、起動したゴーストの挨拶が切れうる。
   決定: 自分のゴーストの移動だけに限る。この設計はその形で書いた（`OverlapReport` の `in_motion`）。要件 9.2 の文も同じ意味に直した。送らなかった知らせは、要件 9.3 のとおり挨拶の後に届く。
3. **`kero.` と `char1.` のような別名を両方書いたとき。** ほかの鍵（`alignmenttodesktop` など）では、行の順によらず `kero.` が勝つ。正典は黙る。
   決定: 後の行が勝つ。
4. **下の絵を消す重ね方で、外形が実際より大きめに出る。** 少し早く反応する。
   決定: 受け入れる。ただし測らずに済ませない。Windows で画素を数えた外形との差を測り、結果を記録する。目立てば、その計画に限って画素を数える形（research.md の P3）に替える。
5. **絵へ後から当てる値（`Looks`）を判定に入れるか。** 2026-12-23 の `main` では、`EmoPresenter::set_target_looks` を呼ぶ本番のコードは無い。使うのは `element-keyframe-motion` である。使い始めた後は、絵を大きく動かしても、判定は元の位置のままになる。
   決定: 入れない。`element-keyframe-motion` の要件 14.4 も、「動きを当てる前の絵の場所で」判定し、動きのためにイベントを送らないと決めた。`overlap_outline` は値を当てる前の計画だけを見る。
6. **SHIORI だけを読み直した直後の `OnSecondChange`。** 新しい kanade はまだ判定を受けていないので、次の判定が届くまでの最長 2.5 秒ほど、Reference1・2 が `0` になる（要件 8.3 の「まだ 1 度も判定していない」と読む）。
   決定: そのままにする。
7. **判定の返事が続けて台本を置き換えたとき、古いトークの遅い完了通知が余計な `error!(unknown_talk_done)` を残す。** 動きは変わらない。
   決定: この spec で防ぐ。1 通の伝言の中で置き換えたトークの番号を多くて 4 つ控え、`info!(talk_done_stale)` として扱う（「続けて置き換えたトークの控え」）。
