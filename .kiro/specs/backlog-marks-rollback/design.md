# Design Document: backlog-marks-rollback

## Overview

**Purpose**: `backlog-canon-store` が貯めた項目に、台本の命令で目印を付ける。遊ぶ人が目印の付いた項目を選ぶと、その項目から後ろを捨て、目印に書かれたイベントを SHIORI へ GET で送る。

**Users**: SHIORI の作者（pasta）は `\![play,mark,…]`・`\![play,clearlog]`・`\![play,unmark]`・`\![play,again]` を書けるようになる。一覧の窓を作る `backlog-viewer` は、項目を選ぶ口と、目印が付いているかを読む口を使う。

**Impact**: 4 つの命令は「知らない命令」ではなくなる。目印を書かない台本では、バルーン、サーフェス、時刻、SHIORI へのイベント、貯める中身のどれも変わらない。

### Goals

- 要件 1〜7 を、`backlog-canon-store` の置き場と受け口、完了済みの `\![raise]` の道に足す形で満たす。
- 「送れないなら捨てない」と「選んだ後に古い 1 本の字が混ざらない」を、時機に頼らずに守る。
- 「1 本の先頭か」の判断を、台本の組み立ての 1 か所に置く。

### Non-Goals

- 一覧の窓、選ぶ操作の見た目、ウィンドウモードの窓とその命令。
- 出し直しの 1 本の字を一度に出すこと、待ちを飛ばすこと、音を止めること、値を戻すこと。
- 目印の保存、戻った後に再生する台本の中身。

## Boundary Commitments

### This Spec Owns

- 目印の型 `BacklogMark` と、その読み方・2 つの上限。
- 置き場への操作 5 つ（目印を付ける、目印を外す、空にする、選ばれた項目から後ろを捨てる、トークの番号の境を忘れる）と、読む口 `BacklogItem::is_marked`。
- 項目を選ぶ口 `GhostSession::select_backlog_item` と、kanade がそれを受ける伝言 `KanadeMsg::SelectMark`。
- バックログの受け口が `play` の 4 つの命令を拾う腕と、出し直しの 1 本を貯めないこと。
- `areka-sakura` の `play_backlog.rs`。4 つの命令の見分けと、「先頭」の決まりを持つ（先に着地した場合。後なら「共有する部品」に従う）。

### Out of Boundary

- 項目と行の作り方、行の上限、置き場の寿命（`backlog-canon-store`）。
- 目印を外す口を `\![play,stage,0]` に結ぶこと、その命令が効くかの判断（`shell-multi-compose`）。この spec は口を渡すだけである。
- 出し直しの印の、貯めないこと以外の働き（`talk-fast-forward` ほか）。
- 相と保留の判定、札、返事の再生（完了 `sakura-raise-directive`）。そのまま使う。
- 予約の頼み `RaiseSource::Timer`（`timer-raise-directives`）、続きの頼み `KanadeMsg::PlayNext`（`click-wait-tag`）。
- `check_script` に「先頭でない」を知らせる診断を足すこと。

### Allowed Dependencies

依存の向き: `areka-parsers` → `areka-sakura`、`areka-talk` → `areka-kanade`、この 2 列 → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`。左の層だけを使う。`areka-sakura` と `areka-kanade` は互いを使わない。

- `areka-kanade` は置き場の型を知らない。捨てる仕事は、関数の値で受け取る。
- `areka-ghost` の `backlog_store.rs` は `areka-kanade` を使わない。使うのは `backlog_mark.rs`（検査と伝言）だけである。
- 新しい外部クレートも、ワークスペース内の新しい依存も足さない。

### Revalidation Triggers

- `backlog-canon-store` の着地した形が、その設計の `BacklogStore`・`OpenLine`・`BacklogCueSink`・`offer` と違う時。SSP の測りで項目の分け方が変わった時も含む。
- `BacklogRevision` の意味。この spec が「目印が付いた・外れた・空にされた・巻き戻された時にも変わる」へ広げる。`backlog-viewer` は、この意味で読む。
- トークの番号を振る時点が、開始を作る時でなくなる時（`take_talk_id`）。
- `\![raise]` を断る条件（`drop_reason`）が増える時。
- 字を出す命令か、再生の時間を進める・止める `\![…]` の命令が増える時。`play_backlog.rs` の先頭の表に加える。
- `crate-tangle-interface` の着地。kanade の送り手が `GhostSession` から `SeatGhost` へ移る（「共有する部品」）。

## Architecture

### Existing Architecture Analysis

2026-12-30 に `main` のコードと 3 本の設計を読んで確かめた。

- `\![play,…]` は、今も汎用の合図として全部の受け口に届いている（`compile.rs` の `GenericCommand` の腕）。読む段は変えなくてよい。
- `script_raise.rs` は、再生中のトークの番号が頼みの番号と違えば捨てる。目印を書いた 1 本は、選ぶ時にはたいてい終わっているので、この照合を外す必要がある。
- `drop_reason` は、定常でない・終了の保留・切り替えの保留を見分ける。送れるかを知っているのは kanade だけである。
- kanade は `take_talk_id` で、開始を作る時に番号を振る。待ちの列の台本も、取り出して始める時に番号を受ける。番号は 1 から増えるだけで、SHIORI だけの読み直しで 1 に戻る。
- パラレルの流れは、表 `APPLIED_COMMANDS` に無い命令を `parallel_tag_discarded` で読み捨てる。この spec の 4 つは表に無い。
- 受け取り手の表は、本番では担当が居るかだけを見る。1 行を 2 つ以上の受け口が読む前例がある（`\C`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Script[台本] --> Compile[compile]
    Head[play_backlog] --> Compile
    Compile --> Sink[BacklogCueSink]
    Head --> Sink
    Mark[BacklogMark] --> Sink
    Sink --> Store[BacklogStore]
    Viewer[backlog viewer] --> Session[GhostSession]
    Session --> Select[select_item]
    Select --> Kanade[kanade SelectMark]
    Kanade --> Store
    Kanade --> Raise[on_script_raise]
    Raise --> Shiori[SHIORI]
    Stage[shell multi compose] --> Store
```

**選んだ形**: 目印は項目の欄に入れる。選ばれた項目を捨てるのは、kanade が「送る」と決めた時である。

- UI は「捨てて、目印を頼みの形で返す関数」を kanade へ送る。kanade は送れる時だけ関数を呼び、返った頼みを `\![raise]` と同じ判断へ流す。捨てることと送ることが 1 通の処理の中で続くので、間に終了や切り替えが割り込まない。
- UI が先に捨てる形は、切り替えの保留の間に行だけが消える。UI が先に状態を尋ねる形も、答えの後に状態が変わる。どちらも要件 2.5 を守れない。

**残した形**: 台本ごとの状態は受け口の複製が持ち、台本をまたぐ状態は置き場が持つ。関数を kanade へ渡す形は `KanadeConfig::boot_record` に前例がある。

### Technology Stack

新しい技術も依存も無い。使うのは、ワークスペース内のクレート、`std::sync`、`tracing` だけである。

## File Structure Plan

行数は 2026-12-30 の実測。「設計」は `backlog-canon-store` が作るファイルの見込みである。

### New Files

| ファイル | 責務 | 見込みの行数 |
|---|---|---|
| `crates/areka-sakura/src/play_backlog.rs` | 4 つの命令の見分けと、「先頭」の終わりの計算 | 80 |
| `crates/areka-sakura/src/play_backlog_tests.rs` | 先頭の表、警告の数、合図の `actor` のテスト | 150 |
| `crates/areka-ghost/src/backlog_mark.rs` | 目印の型、読み方、上限、項目を選ぶ頼み `select_item` | 130 |
| `crates/areka-ghost/src/backlog_mark_tests.rs` | 読み方と上限の表、`select_item` のテスト | 180 |
| `crates/areka-ghost/src/backlog_marks_store_tests.rs` | 置き場の 5 つの操作、確保量のテスト | 260 |
| `crates/areka-ghost/src/backlog_marks_sink_tests.rs` | 台本 → 項目と目印の表のテスト | 240 |
| `crates/areka-kanade/src/schedule/take_mark_tests.rs` | 選ぶ伝言の受け付けのテスト（`script_raise.rs` の子） | 160 |
| `crates/areka-ghost/tests/ghost/backlog_marks_e2e_test.rs` | 取り決めの作例の通し。`tests/ghost.rs` に `#[path]` の `mod` を足す（足さないと、赤にならずに走らない） | 160 |

### Modified Files

| ファイル | 今 | 変えること |
|---|---|---|
| `crates/areka-sakura/src/compile.rs` | 922 | `GenericCommand` の腕で `play_backlog.rs` を呼ぶ（約 +14） |
| `crates/areka-sakura/src/lib.rs` | — | 宣言 |
| `crates/areka-kanade/src/msg.rs` | 770 | `KanadeMsg::SelectMark`、`TakeMark`、`RaiseSource`（約 +25） |
| `crates/areka-kanade/src/schedule/script_raise.rs` | 66 | `Talk` の時だけ番号を照合する。記録に `dropped_items` を足す。選ぶ伝言の受け付け `take_mark` を置く（約 +30） |
| `crates/areka-kanade/src/schedule/mod.rs` | 831 | `take_mark` を crate の中へ公開し直す（+1） |
| `crates/areka-kanade/src/actor.rs` | 968 | `SelectMark` の腕（+4） |
| `crates/areka-kanade/src/lib.rs` | 128 | 宣言と公開 |
| `crates/areka-ghost/src/backlog_store.rs` | 設計 340 | 目印の欄と 5 つの操作、`append` の 2 つの決まり（約 +120） |
| `crates/areka-ghost/src/backlog_sink.rs` | 設計 190 | `play` の腕、番号と出どころの控え（約 +60） |
| `crates/areka-ghost/src/script_raise_sink.rs` | 136 | `raise_level` を関数に出す。`source: RaiseSource::Talk(…)` を渡す |
| `crates/areka-ghost/src/lib.rs` | 90 | 宣言 |
| `crates/areka-runtime/src/consumer_ledger.rs` | 467 | 行 4 つと、担当の説明（+約 8） |
| `crates/areka-runtime/src/impact_table.rs` | 482 | 影響の段の行 4 つ。どれも低（+4） |
| `doc/impact-tiers.md` | — | 上と同じ 4 行（低）と、表の前書きの独自タグの並び |
| `crates/areka-session/src/backlog_boot.rs` | 設計 80 | `offer` で番号の境を忘れさせる（+1） |
| `crates/areka-session/src/ghost_session_handle.rs` | 299 | `select_backlog_item`（+8） |
| `doc/compat-architecture.md` | — | areka 独自の命令の節（末尾に足す） |

### 直す既存のテスト

| ファイル | 直すこと |
|---|---|
| `crates/areka-kanade/src/schedule/script_raise_tests.rs`（255） | 欄の名前を `source` に直す。期待値は変えない。`Mark` のテストを足す |
| `crates/areka-ghost/src/script_raise_sink_tests.rs`（239） | 欄の名前だけ |
| `crates/areka-runtime/src/consumer_ledger_test_support.rs`（197） | 見本を 4 つ足す |
| `crates/areka-runtime/src/impact_table_tests.rs` | 段ごとの行数の「低」に 4 を足す |
| `crates/areka-ghost/tests/ghost.rs` | 通しのテストの `mod` |
| `crates/areka-sakura/src/parallel_tests.rs`（230） | 読み捨ての表に 4 つを足す |
| `crates/areka/src/mcp/check_script_judge_tests.rs`（627） | 4 つの命令で診断が出ない例 |
| `crates/areka/src/mcp/check_script_parallel_tests.rs`（393） | 流れの中の 4 つの例 |
| `crates/areka-session/src/backlog_boot_tests.rs`（設計 320） | SHIORI だけの読み直しの後のテスト |

担当の種類は増やさないので、`script_restriction_tests.rs` と一致のテストの網羅の `match` は変わらない。

### 1,000 行の上限

- `compile.rs` は、`backlog-canon-store`（約 +38）と `click-wait-tag`（約 +58）の設計がどちらも足すので、この spec の分と合わせると 1,000 行を超える計算になる。実装を始める時に数え、超えるなら、選択肢の待ち時間の読み手（`choice_timeout_of`・`ChoiceTimeoutDirective`・`parse_choice_timeout`、約 65 行）を `choice_timeout.rs` へ移し、同じ名前で公開し直す。
- `actor.rs` は 972 行になる。ほかの spec が先に足して超えるなら、`click-wait-tag` の設計にある返信の 3 関数の移動を先に行う。

## System Flows

### 項目を選んでから次の 1 本まで

```mermaid
sequenceDiagram
    participant V as 一覧の窓
    participant G as select_item
    participant K as kanade
    participant S as BacklogStore
    participant H as SHIORI
    V->>G: 項目の見分けの値
    G->>K: SelectMark 捨てる関数
    alt drop_reason が在る
        K->>K: 警告を残し 関数を呼ばずに落とす
    else 送れる
        K->>S: 関数を呼ぶ 最後に振った番号を渡す
        alt 項目が無い または 目印が無い
            S-->>K: None
        else 目印が在る
            S->>S: 項目から後ろを捨て 番号を境として覚える
            S-->>K: ScriptRaise source は Mark
            K->>H: GET
            H-->>K: 台本 または 空
        end
    end
```

- 「選ばれた」時点は、kanade が関数を呼んだ時である。SHIORI の返事を待つ間のクリックは、その処理の後に扱われる。
- 続けて 2 回選ばれても、2 回目は項目がもう無いので、送らず警告を残す（2.4・3.1）。
- 選ぶ口は結果を返さない。一覧の窓は、変化の印を見て描き直す。
- 返事の扱いは `on_reply` の今の道のままである。再生中の 1 本を置き換え、先頭が `\![parallel]` の台本だけは置き換えない。

### 目印の置き場所

目印は、いつも次のどちらか 1 か所に在る。項目がまだ無い間は台本の書きかけの状態 `OpenLine` に、項目ができた後はその項目に在る。

| 出来事 | 書きかけの目印 | 項目の目印 | 要件 |
|---|---|---|---|
| 目印の命令。自分の項目がまだ無い | 置く（在れば替える） | — | 1.1・1.2・1.8 |
| 目印の命令。自分の項目が在る | — | 置く（在れば替える） | 1.2・1.8 |
| 自分の項目が作られた | 取り出す | 移す | 1.1 |
| `\![play,unmark]` | 触らない | 全部の項目で消す | 5.3・5.6 |
| `\![play,clearlog]` | 自分の項目に在れば、そこから戻す | 項目ごと消える | 5.1・5.2 |
| 巻き戻し | 触らない（その 1 本はもう項目を作れない） | 選ばれた項目と後ろが、項目ごと消える | 2.1・2.6 |
| 1 本が終わった、置き換えられた | 受け口の複製と一緒に落ちる | 残る | 1.3・3.3 |

外れた目印は項目から消えているので、後の `clearlog` で戻る物が無い。要件 5.2 の「既に外れた目印は付けない」は、この形だけで守れる。

## 共有する部品

先に着地した側が作り、後の側はそれを使う。タスクを始める時に、`main` に在るかを見て決める。

| 部品 | 決める設計 | この spec が先 | この spec が後 |
|---|---|---|---|
| `RaiseSource` | `timer-raise-directives` | `ScriptRaise::talk_id` を `source: RaiseSource` に替え、`Talk(TalkId)` と `Mark { dropped }` だけを作る。`Timer` は作らない | `Mark { dropped }` を足す。`Timer` の札には触らない |
| 安全度を決める関数 | `click-wait-tag` | `script_raise_sink.rs` の式を `pub(crate) fn raise_level(origin: ScriptOrigin) -> SecurityLevel` に出す | 在る関数を、在る名前のまま使う |
| イベントの頼みから GET を組む関数 | `click-wait-tag` | 出さない。`on_script_raise` の中に置いたまま | 在る関数へ、記録の欄だけを合わせる |
| 「先頭」の判断と、先頭でない印の警告 | この設計の `head_len` | `play_backlog.rs` に作る。出し直しの印の合図は、貯めないことだけに効く | `talk-fast-forward` の関数と警告を使う。`play_backlog.rs` には、残る 3 つの命令の見分けだけを置く。「先頭」の決まりが下の表と違えば、要件の決定 8 に合わせて 1 つに直す |
| 行 `("play", Some("again"), …)` | この設計（1 行だけ） | `ScriptCompile` で足す | 足さない。2 行目を足すと、表を組む時に panic する |
| `actor.rs` の返信の 3 関数の移動 | `click-wait-tag` | 1,000 行に届かなければ触らない | 移った後の `actor.rs` に腕を足す |
| kanade の送り手の置き場 | `crate-tangle-interface` | `GhostSession::kanade()` を使う | `select_backlog_item` を、席と `World` を受ける関数にして `seat_kanade` で引く。`areka-ghost` の側は変わらない |

`backlog-canon-store` は、この spec より必ず先に着地する。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 項目に目印を付ける | BacklogCueSink, BacklogStore | `set_mark`・`append` | 目印の置き場所 |
| 1.2 | 命令の位置に依らない | BacklogStore | `OpenLine::mark` | 同上 |
| 1.3 | 項目の無い 1 本の目印は持ち越さない | BacklogCueSink | `clone_box` で空に戻る | 同上 |
| 1.4 | 引数の数え方は `\![raise]` と同じ | BacklogMark | `BacklogMark::read` | — |
| 1.5 | 名前を特別に扱わない | BacklogMark | 許可の表を引かない | — |
| 1.6 | 名前なしと制御文字を断る | BacklogMark | `validate_notify` | Error Handling |
| 1.7 | 英数字でない Reference を通す | BacklogMark | 同上 | — |
| 1.8 | 2 つ目で置き換え、警告する | BacklogCueSink, BacklogStore | `marked`・`set_mark` | 目印の置き場所 |
| 1.9 | 上限 | BacklogMark | `MAX_MARK_BYTES`・`MAX_MARK_REFERENCES` | Error Handling |
| 1.10 | パラレルの目印を読み捨てる | `parallel.rs`（変えない） | `APPLIED_COMMANDS` に足さない | — |
| 2.1 | 選ばれた項目から後ろを捨てる | BacklogStore, MarkSelect | `rewind` | 項目を選んでから |
| 2.2 | 行は項目として扱う | SelectPort | `BacklogItemId` で受ける | — |
| 2.3 | 目印なしは何もしない | BacklogStore | `Rewind::Unmarked` | 項目を選んでから |
| 2.4 | もう無い項目 | BacklogStore, SelectPort | `Rewind::Gone` | 同上 |
| 2.5 | 送れない時は捨てない | MarkSelect, SelectPort | `drop_reason` | 同上 |
| 2.6 | 前から在る 1 本の字を貯めない | BacklogStore, MarkSelect | `sealed_talk` | 同上 |
| 2.7 | 新しい 1 本は貯める | BacklogStore, BacklogBoot | `forget_talk_numbers` | 番号の境 |
| 2.8 | 返事まで再生を止めない | KanadeRaise | GET を送るだけ | 項目を選んでから |
| 3.1 | GET を 1 回送る | KanadeRaise | `RaiseSource::Mark` | 同上 |
| 3.2 | 一覧に無くても断らない | KanadeRaise | 今の道 | — |
| 3.3 | 書いた 1 本の今に依らない | KanadeRaise | `Mark` は番号を照合しない | — |
| 3.4 | 台本の返事 | KanadeRaise | 今の `on_reply` | — |
| 3.5 | 空の返事 | KanadeRaise | 今の `on_empty_reply` | — |
| 3.6 | 通信の失敗 | KanadeRaise | 今の道 | — |
| 3.7 | 札 | BacklogMark, KanadeRaise | `raise_level`・`EventId::ScriptRaise` | — |
| 3.8 | 返事の安全度を上げない | KanadeRaise | `RequestOrigin::base_of` | — |
| 4.1 | 出し直しの 1 本を貯めない | PlayBacklog, BacklogCueSink | `head_len`・`replay` | — |
| 4.2 | その目印を付けない | BacklogCueSink | 項目が作られない | 目印の置き場所 |
| 4.3 | サーフェスは覚える | BacklogCueSink | `note_surface` はふつうに呼ぶ | — |
| 4.4 | 空にする・外すは働く | BacklogCueSink | `clear`・`unmark` | — |
| 4.5 | 先頭でない印 | PlayBacklog | `play_again_not_first` | Error Handling |
| 5.1 | 全部消す | BacklogStore | `clear` | 目印の置き場所 |
| 5.2 | 空にした後の字と目印 | BacklogStore | `clear`・`append` | 同上 |
| 5.3 | 全部の目印を外す | BacklogStore | `unmark` | 同上 |
| 5.4 | ウィンドウモードを出る時 | BacklogStore | `unmark` を `pub` で渡す | 目印を外す口 |
| 5.5 | 効かない `play,stage,0` では外さない | BacklogStore | 呼ばれなければ外れない | 目印を外す口 |
| 5.6 | 書きかけの目印を残す | BacklogStore | `unmark` は `OpenLine` に触らない | 目印の置き場所 |
| 5.7 | 中身を見て外さない | BacklogStore | 変える入口は命令と選択だけ | — |
| 5.8 | パラレルの命令を読み捨てる | `parallel.rs`（変えない） | 同 1.10 | — |
| 6.1 | 目印が付いているか | BacklogStore | `is_marked` | — |
| 6.2 | 変わったことを知る | BacklogStore | `revision` | 変化の印 |
| 6.3 | 項目と同じ寿命 | BacklogStore | 項目の欄 | — |
| 6.4 | 上限の間も残す | BacklogStore | 今の捨て方 | — |
| 6.5 | SHIORI だけの読み直しで残す | BacklogBoot | `offer` | 番号の境 |
| 6.6 | ほかのゴーストに効かない | SelectPort | 置き場は 1 体に 1 つ | — |
| 7.1 | 命令が無ければ変わらない | 全部 | — | — |
| 7.2 | 表示を変えない | PlayBacklog | 合図は長さ 0 のまま | — |
| 7.3 | 送った記録 | KanadeRaise | `script_raise_sent` の `dropped_items` | Error Handling |
| 7.4 | 効かなかった理由 | 全部 | 記録の表 | Error Handling |
| 7.5 | 知らない命令にしない | ConsumerLedger の行 | 4 行 | — |
| 7.6 | 流れの中の診断 | `parallel.rs`（変えない） | `read_all` | — |
| 7.7 | 決定論のテスト | テスト | — | Testing Strategy |
| 7.8 | 作例の通し | テスト | `backlog_marks_e2e_test.rs` | Testing Strategy |
| 7.9 | 互換性の文書 | `doc/compat-architecture.md` | 節 1 つ | 実装の順番 |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| PlayBacklog（`play_backlog.rs`・`compile.rs`） | areka-sakura | 4 つの命令の見分けと先頭の判断 | 4.1, 4.5, 7.2 | `timed_directive_of`（P0） | Service |
| KanadeRaise（`msg.rs`・`script_raise.rs`） | areka-kanade | 番号を照合しない頼み | 2.8, 3.1〜3.8, 7.3 | 今の `\![raise]` の道（P0） | Event |
| MarkSelect（`schedule/script_raise.rs`） | areka-kanade | 送れる時だけ捨てる関数を呼ぶ | 2.1, 2.5, 2.6 | `drop_reason`（P0） | Event |
| BacklogMark（`backlog_mark.rs`） | areka-ghost | 目印の型と読み方 | 1.4〜1.7, 1.9, 3.7 | `validate_notify`（P0） | Service |
| SelectPort（`backlog_mark.rs`・`ghost_session_handle.rs`） | areka-ghost・areka-session | 項目を選ぶ口 | 2.2, 2.4, 2.5, 6.6 | BacklogStore（P0）, MarkSelect（P0） | Service |
| BacklogStore（`backlog_store.rs`） | areka-ghost | 目印の欄と 5 つの操作 | 1.1, 1.2, 1.8, 2.1〜2.7, 5.1〜5.7, 6.1〜6.4 | `backlog-canon-store`（P0） | Service, State |
| BacklogCueSink（`backlog_sink.rs`） | areka-ghost | `play` の合図を操作へ写す | 1.1, 1.3, 1.8, 4.1〜4.4 | 上の 3 つ（P0） | Event, State |
| BacklogBoot（`backlog_boot.rs`） | areka-session | 番号の境を忘れさせる | 2.7, 6.5 | BacklogStore（P0） | Service |
| ConsumerLedger の行 | areka-runtime | 担当がいると宣言する | 7.5 | — | State |

### areka-sakura

#### PlayBacklog

```rust
/// バックログに効く `\![play,…]` の命令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayBacklog { Mark, ClearLog, Unmark, Again }

/// `name` が `play` で、第 1 引数が 4 つの語のどれかなら、その命令。
pub fn play_backlog_of(name: &str, first: Option<&str>) -> Option<PlayBacklog>;

/// 1 本の先頭に当たる命令の数。この添字より前の出し直しの印だけが効く。
pub(crate) fn head_len<'a>(
    reads: impl Iterator<Item = (&'a Instruction, &'a ParallelRead)>,
) -> usize;
```

`head_len` は、次の表で「先頭を終える」物の、最初の添字を返す。無ければ命令の数を返す。綴りは大文字と小文字を区別し、前後の空白を落とさない。

| 命令 | 先頭を終えるか |
|---|---|
| 字 `Text`、システム変数 `SystemVar`、選択肢 `Choice` | 終える |
| 待ち `Wait`（長さ 0 も含む） | 終える |
| 台本を待たせる `\![…]`（`timed_directive_of` の `script_wait` が 0 より長いか、`holds_for_release` が真） | 終える |
| `\x`・`\x[…]` | 終える。今は読み手が `Raw` で返すので、綴りで見分ける。`click-wait-tag` が型 `ClickWait` を足した後は、その型で見る |
| パラレルの流れの中の命令と、パラレルの印 | 終えない（主の流れの時刻を進めない） |
| それ以外（スコープ、サーフェス、改行、`\c`、`\_l`、`\f`、アンカー、ほかの `\![…]` ほか） | 終えない |

- `match` に `_` の腕を置かない。命令の型が増えた時に、先頭を終えるかをコンパイラに問わせるためである。`\![…]` の命令が増えた時は止まらないので、「Revalidation Triggers」に載せた。
- `compile.rs` の `GenericCommand` の腕は、次の 2 つだけを変える。
  1. 4 つの命令の合図は、`actor` をいつも 0 にして出す。受け口は `ScopeGate` に包まれていて、上限を越えるスコープの合図を `debug!` だけで落とすためである。`\__v` と同じ形にそろえる。
  2. 出し直しの印は、添字が `head_len` 以上なら合図を作らず、警告 `play_again_not_first` を 1 行出す。
- 組み立ては台本 1 本につき 1 回なので、警告は 1 つの印につき 1 行になる。`check_script` は組み立てを呼ばないので、何も知らせない。
- 先頭に印が 2 つ在れば、どちらも合図になる。受け口の働きは 1 つの時と同じである。
- 合図の長さは 0 のままで、頭の全消しの決まりも変えない。命令だけの 1 本は、`\![raise,…]` だけの 1 本と同じに前の台詞を消す。先頭でない印の前には、字や待ちなどの合図がふつう 1 つは在るので、印を合図にしなくても 1 本は空にならない。例外は `\x` だけの後の印で、合図が 0 個なら今の `\x` だけの 1 本と同じにすぐ終わる。

### areka-kanade

#### KanadeRaise

```rust
/// 台本が名前を書いたイベントの頼みの出どころ（形は timer-raise-directives の設計に従う）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaiseSource {
    /// 再生中の台本。今のトークの番号と違えば送らない。
    Talk(TalkId),
    /// 選ばれた目印。番号を照合しない。`dropped` は捨てた項目の数。
    Mark { dropped: usize },
}
```

- `on_script_raise` は `Talk` の時だけ番号を照合する。相と保留の判定、名前の検査、`EventId::ScriptRaise` と `SCRIPT_RAISE_ORIGIN` は、どちらでも同じ物を使う。返事、空の返事、エラー応答、通信の失敗の扱いも `\![raise]` と同じになる。
- 記録 `script_raise_sent` には、`Talk` なら `talk_id`、`Mark` なら `dropped_items` を載せる。レベルは、`Talk` なら今の `debug!` のまま、`Mark` なら `info!` にする。遊ぶ人が選んだ時だけ出るので、既定の絞り込みでも増えない。

#### MarkSelect

```rust
// msg.rs
/// 選ばれた項目から後ろを捨て、目印を頼みの形で返す関数。引数は最後に振ったトークの番号。
pub type TakeMark = Box<dyn FnOnce(TalkId) -> Option<ScriptRaise> + Send>;
// KanadeMsg に足す種類
SelectMark(TakeMark),

// schedule/script_raise.rs
pub(crate) fn take_mark(state: &State, take: TakeMark) -> Option<ScriptRaise>;
```

- `drop_reason` が在れば、警告 `backlog_select_refused` に理由と相を載せて `None` を返す。関数は呼ばずに落とす。
- 断る判断 `drop_reason` と相の名札 `phase_label` は `schedule` の中だけの物なので、`take_mark` も同じ `script_raise.rs` に置く。判断を写して 2 か所に持たない。
- 送れるなら `take(TalkId(state.next_talk_id - 1))` を呼ぶ。`actor.rs` の腕は、返った頼みを `Input::ScriptRaise` にする。`next_talk_id` は 1 から始まるので、引き算は 0 を下回らない。
- 殻は `None` なら、その 1 通の処理を終える。`Some` なら、今の `Input::ScriptRaise` と同じに進む。`step` がもう一度見る `drop_reason` は同じ状態を見るので、捨てた後に断られることは無い。名前と Reference も、目印を付ける時に同じ検査を通っている。
- 関数は kanade のスレッドで呼ぶ。中でするのは置き場の鍵を取る操作 1 回だけで、SHIORI も UI も待たない。

### areka-ghost

#### BacklogMark

```rust
/// イベント名と Reference の合計のバイト数の上限（仮の値）。
pub const MAX_MARK_BYTES: usize = 1024;
/// Reference の個数の上限（仮の値）。
pub const MAX_MARK_REFERENCES: usize = 64;

/// 項目に付く目印。
pub(crate) struct BacklogMark {
    event: String,
    references: Vec<String>,
    level: SecurityLevel,
}

pub(crate) enum MarkRefused { Invalid(NotifyArgError), TooLong(usize), TooManyReferences(usize) }

impl BacklogMark {
    /// `args` は合図の引数の全部（先頭は `mark`）。
    pub(crate) fn read(args: &[&str], level: SecurityLevel) -> Result<Self, MarkRefused>;
}

/// 項目を選ぶ。結果は返さず、効かなければ記録する。
pub fn select_item(store: &BacklogStore, kanade: Option<&Sender<KanadeMsg>>, item: BacklogItemId);
```

- イベント名は 2 つ目の引数、Reference0 は 3 つ目からである。空の引数も 1 つと数える。無い名前は空の名前として検査する。
- 検査の順は、`validate_notify`（名前が無い・空・空白だけ、改行、NUL）、個数、バイト数である。英数字かは見ない。
- 2 つの上限の定数は、この 1 か所だけに置く。文書とテストの期待値は、この定数を指す。
- `level` は、共有する関数 `raise_level` で `begin_talk` の出どころから決める。
- `select_item` は、置き場の写しと見分けの値を持つ関数を `SelectMark` で送る。関数は `rewind` を呼び、`Done` なら `ScriptRaise`（GET・`source: Mark`）を作る。`Gone` は警告、`Unmarked` は `debug!` を残して `None` を返す。
- kanade の送り手が無いか、送れなければ、警告 `backlog_select_no_kanade` を残す。置き場には触らない。

#### BacklogStore

```rust
#[non_exhaustive]
pub struct BacklogItem {
    pub id: BacklogItemId,
    pub lines: Vec<BacklogLine>,
    /// 目印と、付いた時の変化の印。
    mark: Option<(Arc<BacklogMark>, BacklogRevision)>,
}
impl BacklogItem { pub fn is_marked(&self) -> bool; }

pub(crate) enum Rewind { Done { mark: Arc<BacklogMark>, dropped: usize }, Unmarked, Gone }

impl BacklogStore {
    /// `as_of` を読んだ時までに付いた目印を、全部の項目から外す。
    pub fn unmark(&self, as_of: BacklogRevision);
    /// 番号の境を忘れる。トークの番号が 1 に戻る前に呼ぶ。
    pub fn forget_talk_numbers(&self);
    pub(crate) fn set_mark(&self, open: &mut OpenLine, mark: BacklogMark);
    pub(crate) fn clear(&self, open: &mut OpenLine);
    pub(crate) fn rewind(&self, item: BacklogItemId, last_talk: TalkId) -> Rewind;
}
```

`OpenLine` に `talk: Option<TalkId>` と `mark: Option<Arc<BacklogMark>>` を足す。どの操作も鍵を 1 回だけ取り、記録は出さない（今の決まりのまま）。

##### 番号の境

- `rewind` は `sealed_talk` に、受けた番号を覚える。`append` は、書きかけの番号がその値以下なら `Nothing` を返して足さない。選ばれるより前に kanade が始めた 1 本は、まだ dispatcher に着いていなくても（切り替えの門に預けられている間も）、これで見分けられる。その 1 本が後から再生されても貯めない。
- `append` のほかは止めない。サーフェスの控え、`clear`、`unmark` はふつうに働く。
- 番号の無い書きかけ（`begin_talk` を通らないテスト）は、いつも足す。
- `areka-session` の `offer` が、置き場を預ける時に `forget_talk_numbers` を呼ぶ。SHIORI だけの読み直しでは、古い実行系が止まって合流した後に `offer` が呼ばれるので、古い台本が後から貯めることは無い。

##### 自分の項目が無くなった後の字

`append` は、書きかけの項目の値が置き場に無ければ、`OpenLine` の `talk` と `mark` のほかを初めの状態に戻してから足す。これで、空にする前の改行の保留や、切り詰めの印が、新しい項目へ残らない。自分の項目は最も新しいので、上限で捨てられて無くなることは無い。

`\__v` の区間は受け口の側の状態なので、`clearlog` をまたいで続く。スコープごとの直近のサーフェスも残す。画面のサーフェスは変わっていないためである。

##### 変化の印

次の時に、新しい番号を取る。どれも、実際に変わった時だけである。

- 項目に目印が付いた、替わった、外れた。
- `clear` か `rewind` で項目が捨てられた。

新しさは、置き場の中で番号を比べる。`BacklogRevision` に公開の順序は足さない。

目印の「付いた時」は、項目に入った時に鍵の中で取った番号である。`revision()` を読んだ後に付いた目印は、必ずそれより大きい番号を持つ。

##### 目印を外す口

`\![play,unmark]` の腕は `store.unmark(store.revision())` を呼ぶ。`shell-multi-compose` も同じ口を使う。約束は次のとおりである。

- 台本のスレッドで `\![play,stage,0]` に着いた時に `revision()` を読む。効くと決まった時に、読んだ値を `unmark` に渡す。
- 決めるのが UI のスレッドで、間に次の字や目印が届いていても、その後に付いた目印は残る（5.6）。字が足されただけの項目の古い目印は、外れる（5.4）。
- 効かないと決まったら呼ばない（5.5）。

1 本が `\![play,stage,0]`、`\![play,clearlog]`、字の順に続き、UI からの `unmark` が字より後になった時だけは、目印が新しい項目に付き直していて外れない。台本のスレッドで呼べば起きない。

##### メモリ

- 目印 1 つの確保量は、型と入れ物で約 60 バイト、字が 1,024 バイト、`Vec<String>` が 64 × 24 バイトで、約 2.6 KiB までである。項目は 101 個を超えないので、合計は約 265 KiB になる。
- `backlog-canon-store` の見積もりの合計は約 632 KiB で、足しても約 900 KiB である。同設計の「1 MiB 以下」は守れる見込みだが、机の上の計算で、測っていない。
- 写しは `Arc` を複製するだけで、目印の字は写さない。

#### BacklogCueSink

`begin_talk` で番号と出どころを控え、`OpenLine::talk` に番号を入れる。足す状態は、出どころ、`replay: bool`、`marked: bool` の 3 つである。`clone_box` はどれも初めの値に戻す。

| 合図 | すること |
|---|---|
| `Mark` | `BacklogMark::read` が断れば警告して終わる。`marked` が真なら警告 `backlog_mark_replaced` を出す。`set_mark` を呼び、`marked` を立てる |
| `ClearLog` | `clear` を呼ぶ |
| `Unmark` | `unmark(revision())` を呼ぶ |
| `Again` | `replay` を立てる |
| 字になる合図（`Text`・`Choice`・`alternate` の文字列） | `replay` が真なら足さない |

- 出し直しの 1 本は項目を作らないので、目印は書きかけのまま落ちる。印が目印の命令より後ろに在っても同じである。
- 出どころを受ける前に目印の合図が着いたら、付けずに警告 `backlog_mark_no_talk` を出す。`\![raise]` と同じ扱いである。
- `disable` と `alternate` の区間の中でも、4 つの命令は同じに働く。文字列を貯め終えた `alternate` の区間の途中で `clearlog` が効いても、その区間の残りは何も貯めない。

### areka-runtime

#### ConsumerLedger の行

`("play", Some("mark"), BacklogSink)`・`("play", Some("clearlog"), BacklogSink)`・`("play", Some("unmark"), BacklogSink)`・`("play", Some("again"), ScriptCompile)` の 4 行を足す。`again` の担当は、効くかを決める組み立てにする（`set,choicetimeout` と同じ）。`ScriptCompile` の説明に、合図を読む受け口がほかに在ることを書き足す。

担当の在る命令は、影響の段の表にも行が要る（`every_command_with_a_consumer_has_a_row`）。4 つとも、そのゴーストのバックログの中だけに効き、次の起動まで残る物を変えないので**低**である。`impact_table.rs`、`doc/impact-tiers.md`、段ごとの行数のテストは、上の 4 行と同じコミットで直す。

### areka-session

#### SelectPort

```rust
impl GhostSession {
    /// バックログの項目を選ぶ。目印が在って送れる時だけ、その項目から後ろが捨てられる。
    pub fn select_backlog_item(&self, item: BacklogItemId);
}
```

- 中身は `select_item(self.backlog(), self.kanade(), item)` だけである。
- どの行が選ばれても、呼び手は行を含む項目の見分けの値を渡す（2.2）。
- 見分けの値はプロセスに 1 つの番号なので、別のゴーストの項目と重ならない。違う席へ渡されても「もう無い項目」になる（6.6）。

## Error Handling

どの失敗も台本を止めず、メッセージボックスを出さない。目印の字と貯めた字は記録に載せない。イベント名だけは、`\![raise]` と同じに `{:?}` の形で載せる。

| 起きること | 扱い | 記録（`event`） | レベル |
|---|---|---|---|
| 目印の名前が無い・空・空白だけ、改行か NUL、上限を超えた | 付けない | `backlog_mark_refused`（理由・大きさ） | warn |
| 番号と出どころを受ける前に目印が着いた | 付けない | `backlog_mark_no_talk` | warn |
| 1 本に 2 つ目の正しい目印 | 置き換える | `backlog_mark_replaced` | warn |
| 先頭でない出し直しの印 | ふつうに貯める | `play_again_not_first` | warn |
| パラレルの流れの中の 4 つの命令 | 読み捨てる | `parallel_tag_discarded`（今のまま） | warn |
| 選ばれた項目がもう無い | 何もしない | `backlog_select_gone` | warn |
| 選ばれた項目に目印が無い | 何もしない | `backlog_select_unmarked` | debug |
| 起動の途中、終了か切り替えの途中 | 捨てない | `backlog_select_refused`（理由・相） | warn |
| kanade の送り手が無い、止まっている | 捨てない | `backlog_select_no_kanade` | warn |
| 目印のイベントを送った | — | `script_raise_sent`（名前・数・札・`dropped_items`） | info |
| 送った後の失敗 | `\![raise]` と同じ | 今のまま | 今のまま |

kanade の受信箱に入ったまま kanade が止まった選択は、項目を捨てず、記録も残らない。`\![raise]` の頼みも今同じである（「討議で決めたこと」の 1）。

## Testing Strategy

`areka-sakura` のテストは Linux でも動く（`backlog-canon-store` の設計での試し）。`areka-kanade` と `areka-ghost` は Windows 専用の `areka-shiori-client` に依存するので、`areka-ghost` から右の層とともに Windows で動かす。この設計では、組み立てもテストも走らせていない。合格は、どれも Windows のテストで判定する。

| 受け入れ条件 | テスト | 確かめること |
|---|---|---|
| 4.1・4.5・7.2 | `play_backlog_tests.rs` | 「先頭を終えるか」の表の全部の行。印の前が `\w9`・`\x`・`%username`・選択肢・待つ `\![move]` なら、合図が無く警告が 1 行。`\s[0]`・`\n`・区間の中の `\w9` の後なら合図が在る。4 つの命令の `actor` は、`\p[3000000000]` の後でも 0。命令を除いた台本と、字の合図の時刻が一致する |
| 1.4〜1.7・1.9 | `backlog_mark_tests.rs` | 名前の無い形・空・空白・CR・LF・NUL。日本語の Reference。上限ちょうどと 1 つ上（バイト数と個数）。空の Reference だけの 65 個 |
| 2.1・2.3・2.4・2.6・5.1〜5.3・6.1〜6.4 | `backlog_marks_store_tests.rs` | `rewind` の 3 つの答え、前の項目と目印が残ること、境の番号の前後。`unmark` に古い印を渡すと、後に付いた目印が残ること。1 行でも残る間は選べること。5 つの操作の前後の `revision` |
| 7.7（メモリ） | 同上 | 上限いっぱいの目印を持つ 100 項目と、1 万本を流した後の確保量が 1 MiB 以下 |
| 1.1〜1.3・1.8・3.7・4.1〜4.4・5.2・5.6 | `backlog_marks_sink_tests.rs` | 台本 → 項目と目印の表（下）。`external` と扱う出どころの目印の `level` |
| 2.4〜2.6・3.1 | `take_mark_tests.rs` | 相と保留の 4 つの状態で関数が呼ばれず、警告が 1 行。呼ばれた時の番号が、最後に振った番号と等しい。GET は 1 回 |
| 2.8・3.2〜3.6・3.8・7.3 | `script_raise_tests.rs` | `Mark` は今のトークの番号が違っても送る。一覧に無い名前も送る。空の返事で今のトークが続く。先頭が `\![parallel]` の返事で置き換わらない。返事の安全度が `external` のまま。`dropped_items` の欄と、`Mark` の時だけ `info!` になること。通信の失敗で `Talk` と同じ状態になる |
| 2.2・2.5・5.4・5.5・6.5・6.6 | `backlog_boot_tests.rs` | 巻き戻した後に SHIORI だけを読み直し、番号 1 から始まる 1 本が貯まる。目印も残る。2 体で混ざらない。kanade の無い席で選んでも項目が残る。`unmark` を呼べば全部の項目から外れ、呼ばなければ残る |
| 1.10・5.8・7.6 | `parallel_tests.rs`・`check_script_parallel_tests.rs` | 流れの中の 4 つが読み捨てられ、ほかの効かないタグと同じ診断が出る |
| 7.5 | `check_script_judge_tests.rs`・台帳の一致のテスト | 4 つの命令で診断が無い。先頭でない印でも無い |
| 7.8 | `backlog_marks_e2e_test.rs` | 目印の付いた 3 本を再生し、2 本目を選ぶ。返事は `\![play,again]` で始まる 1 本で、その終わりの `\![raise,…]` の返事が、同じ目印の 2 本目である。1 本目がそのまま残り、選ばれた項目が 1 つだけ貯まり直す |
| 7.1 | 既存の全体テスト | 欄の名前を直すほかは、期待値を変えずに通る |
| 1.5・5.7・6.3 | レビュー | イベント名の比較、台本の中身を見る分岐、ファイルの読み書きが無い |

「台本 → 項目と目印」の表（`M` は `\![play,mark,X]`、`N` は `\![play,mark,Y]`、`C` は `\![play,clearlog]`、`U` は `\![play,unmark]`、`R` は `\![play,again]`）:

| 台本 | 貯まる項目 |
|---|---|
| `Mあ`・`あM` | あ（X） |
| `M` の次の 1 本が `い` | い（目印なし） |
| `MNあ`・`MあN` | あ（Y）、警告 1 行 |
| `MあCい`・`あMCい` | い（X） |
| `MUあ`・`MCUあ` | あ（X） |
| `MあUCい` | い（目印なし） |
| `MあCUい` | い（X） |
| `あ\nCい`・`あC\nい` | い（頭に改行が無い） |
| `RMあ`・`MRあ` | 項目なし |
| `\s[5]R\s[6]あ` の次の 1 本が `い` | い（サーフェスは 6） |
| `RCあ`（前に項目が在る） | 項目なし（前の項目も消える） |
| `あR`（`MあR` も同じ） | ふつうに貯まる、警告 1 行 |

## 実装の順番

1. **確かめと測り**。`backlog-canon-store` の着地した形と SSP の測りの結果を、この設計と突き合わせる。「共有する部品」の表の各行が `main` に在るかを見る。`compile.rs` と `actor.rs` の行数を数え直す。目印の型、読み方、上限と、共有する `raise_level`（在れば使う）を先に作り、下の表の 1 を Windows で測る。
2. `areka-sakura` の見分けと先頭、受け取り手の表と影響の段の表の行、パラレルと `check_script` のテスト。
3. `RaiseSource`（在れば使う）、`SelectMark` の受け付け。1 を待つ（どちらも `script_raise_sink.rs` に触る）。
4. 置き場の操作、受け口の腕。2 と 3 を待つ。
5. 選ぶ口と `offer`、通しのテスト。4 を待つ。
6. `doc/compat-architecture.md` の節。命令ごとの働き、目印の上限（定数の名前を添える）、上限を超えた目印と先頭でない印の扱い、外から来たと扱う台本でも `clearlog` と `unmark` が効いてバックログを空にできることを書く。

2 と 3 は別のクレートなので、同時に進められる。

### Windows でしか測れない値

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | 上限いっぱいの目印を含む置き場の確保量 | 約 900 KiB（1 MiB 以下） | `MAX_MARK_REFERENCES` を下げる。足りなければ `BacklogMark` を、全部の値をつないだ 1 本の文字列と区切りの位置で持つ形に替える |
| 2 | 写しを作る時間が増えないこと | `backlog-canon-store` の測りと差が無い | `is_marked` の持ち方 |
| 3 | 通しのテスト | 表のとおり | 「項目を選んでから次の 1 本まで」 |

2 と 3 は、実装の後に測る。SSP はこの 4 つの命令を知らないので、SSP で測る物は無い。

## 討議で決めたこと

2026-12-30 の設計の討議で、全件を推奨案で承認した。

| # | 問い | 決めたこと | 後で変える時に直す所 |
|---|---|---|---|
| 1 | 受信箱に入ったまま kanade が止まった選択を記録するか | 記録しない。項目は残り、`\![raise]` の頼みと同じである。要件 2.5・7.4 に例外を書いた | 送る関数に、呼ばれずに落ちた時に警告を出す見張りを入れる |
| 2 | UI からの `unmark` が、続く `clearlog` と字より後になった時 | 目印が残ることを受け入れる。「`shell-multi-compose` への申し送り」に避け方を書く | `shell-multi-compose` が、台本のスレッドで効くかを決めて呼ぶ |
| 3 | `clearlog` の後、直近のサーフェスを残すか | 残す。画面のサーフェスが変わっていない | `clear` で、スコープごとの控えも空にする |
| 4 | 長さ 0 の待ち（`\_w[0]`）が先頭を終えるか | 終える。`talk-fast-forward`・`sound-canon-tags` にも同じ答えが伝わっている | `head_len` の `Wait` の行 |
| 5 | 目印のイベントを送った記録のレベル | `Mark` の時だけ `info!` | `script_raise.rs` |
| 6 | 番号が振られ、まだ画面に出ていない 1 本 | 選ばれた時に始まっていたと扱い、貯めない。要件 2.7 に書いた | `take_mark` が渡す番号 |
| 7 | 文字列を貯め終えた `alternate` の区間の途中の `clearlog` | 区間の残りは貯めない。要件 5.2 に書いた | `BacklogCueSink` の `ClearLog` の腕 |

## `shell-multi-compose` への申し送り

この spec は向こうの文書を触らない。次の文を、`shell-multi-compose` の設計で読む。

- ウィンドウモードを出る時に `BacklogStore::unmark(as_of)` を呼ぶ仕事は、`shell-multi-compose` が持つ。効かない `\![play,stage,0]`（窓が開いていない、劇の中）では呼ばない。
- 命令は書かれた順に効く。その命令に着いた時に在る項目の目印だけを外し、同じ 1 本が後で作る項目の目印は残す。台本のスレッドで命令に着いた時に `revision()` を読み、その値を `as_of` に渡す。
- 残る並びが 1 つある。1 本が `\![play,stage,0]` → `\![play,clearlog]` → 字と続き、UI のスレッドからの `unmark` が字より後になると、付き直した目印が外れない。台本のスレッドで効くかを決めて、その場で `unmark` を呼べば起きない。

**リスク**

- `backlog-canon-store` は実装が無い。その設計の型と関数の名前は、着地した形に合わせて読み替える。
- `compile.rs`・`actor.rs`・`msg.rs`・`script_raise.rs`・`consumer_ledger.rs` は、触る spec が多い。同じファイルを触る spec と同じウェーブに置かない。
- pasta は決定 11（`unmark` の後の字に目印が付く）を確かめていない。違っていたら、`unmark` に `OpenLine` も渡す。
