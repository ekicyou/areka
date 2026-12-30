# Design Document: sakura-embed-directive

## Overview

**Purpose**: `\![embed,イベント名,r0,…]` と `\![embedrestart,…]` を働かせる。タグに着いたら自分の SHIORI へイベントを送り、返事の台本とタグの後ろの台本をつないで、表示と効果を保ったまま続きを再生する。

**Users**: 再生の途中で SHIORI に問い合わせる台本を書くゴーストの作者と、送られたイベントの出どころを見分ける SHIORI の作者。

**Impact**: 今は `\![embed]` を全部の受け口へ配るだけで、誰も使わない。この設計の後は、台本を最初の `\![embed]` で切り、そこまでを 1 本のトークとして再生して止め、返事が届いたら「返事 ＋ 後ろ」を次のトーク（続きの 1 本）として始める。`\![embed]` を含まない台本の合図の列と時刻は変わらない。

基準は `f464854` のコード。この設計は Linux のコンテナで書いた。Windows のビルド、テスト、SSP の測り、実機の確かめはしていない。「机上」と書いた所は、コードを読んだだけの推論である。

設計の討議（2026-12-30）の決めと、その後の 2 回目の検証（`design-validation.md` の末尾）の指摘 5 件の直しを入れてある。決めた事は末尾の「討議で決めたこと」に書く。決まっていない点は残っていない。

### Goals

- 台本を「時計が一意に決まる範囲」で切る。`\![embed]` は選択肢の待ちと同じく時計の切れ目で、切れ目より後ろは返事が届いてから組む。
- 走っている時刻の表へ合図を足さない。dola の時刻の表と再生機の進め方は変えない。
- 継ぎ目で引き継ぐ物を 1 つの型（`SeamCarry`）にまとめ、組み立てと受け口の両方がそれを読む。
- 待ちの無い自分呼びのくり返しでも、中断・メニュー・終了が効き、済んだ部分を持ち続けない。

### Non-Goals

- `\![embedrestart]` の本来の働き（前も後ろも捨てて返事から始め直す）。
- `\__w` の基準の時刻を継ぎ目をまたいで保つこと（`talk-flow-tags`）。
- kanade の SHIORI の往復を非同期にすること。往復の間、kanade はほかの伝言を読まない今の作りを前提にする。
- 続きの台本への `OnTranslate`。スクリプトログの種類 `Embed` の属性。

## Boundary Commitments

### This Spec Owns

- `\![embed]`・`\![embedrestart]` の読み（どの命令が区切りか、後ろの台本はどこから始まるか）。
- 区切りで切った台本の組み立て（区切りの合図・解きを待つ区切り・区切りの位置の状態の書き出し）と、続きの台本の組み立て（追記の合図で始め、状態を受け取る）。
- 継ぎ目で引き継ぐ物の型 `SeamCarry`・`SeamState` と、古いトークから続きへ渡す道。続きを次の刻みを待たずに始める道と、時刻が進まないくり返しを次の刻みへ回す歯止め（`playback.rs`）。
- 受け口への知らせ `CueSink::talk_continues`（dola）と、それを受けた文字の層の継ぎ目の印（タグの前の選択肢を済みにしない・開いているアンカーの印を下ろさない）。
- 受け口 `ScriptEmbedCueSink`、kanade の入力 `ScriptEmbed`、イベントの種類 `EventId::ScriptEmbed`、出どころ `ScriptOrigin::EMBED`。
- kanade の判断（送るか・返事をどう扱うか・続きをどう始めるか）と、トークの番号を持つ控えの付け替え。
- 受け手の表の 2 行、網羅台帳の 1 行、`doc/compat-architecture.md` §8 の行、`doc/ssp-mcp/areka-tools.md` の記述。

### Out of Boundary

- 時刻の表と再生機（`dola` の `cue/schedule.rs`・`runtime.rs` の進め方）。受け口の口を 1 つ足すだけにする。
- 文字の層（`areka-emo-text`）のうち、追記の合図が字を切って境目を置く働き、`\C` の追記での選択待ちの移り方、装飾と行の位置の持ち方。足すのは継ぎ目の印（`actor_seam.rs`）と、それを読む 2 か所（次の先渡し・追記の始まり）だけである。
- イベント名と Reference の検査（`validate_notify`）、`SenderType` を SHIORI の版ごとに書く決まり、許可したイベントの表。
- 「続きの 1 本」の土台（`TalkMeta::follows_up`・`Follow`・`FollowBegan`・`TalkLifecycleSignal::FollowsUp`・`actor_replies.rs`）。`click-wait-tag` が作った物を使う。`click-wait-tag` の実装は本 spec の前提で、本 spec はこの土台を作らない。あちらの約束を変える 4 点は「ほかの spec とのつなぎ方」に書く。
- `\_q`・`balloonwait` の読みと速さの状態（`sakura-time-directives`）、`\t` の区間（`sakura-time-critical`）、クリックで進める働き（`talk-fast-forward`）。

### Allowed Dependencies

- クレートの向きは今のまま: `areka-parsers` → `areka-sakura` → `areka-ghost`・`areka-runtime` → `areka`。`areka-talk` は `dola` と `std` だけに依る。
- `areka-kanade` は `areka-sakura` を引かない。後ろの台本の位置を読む関数は、`read_append` と同じく `KanadeConfig` の関数の欄で受け取る。
- 新しい外のクレートは足さない。

### Revalidation Triggers

- `SeamState` の欄を足す・減らすとき → `compile.rs` の `scan`、`sakura-time-directives`（`Pace`）、`check_script`。
- 続きの台本の頭の合図の並び（追記の合図 → 続きの頭の印）を変えるとき → 文字の層、`talk_lifecycle.rs`、`click-wait-tag`。
- 区切りの置き方（`\![embed]` の合図の直後に `WaitForRelease`、後ろは組まない）を変えるとき → `talk-fast-forward`（進める操作がこの区切りを解かない約束）、`balloon-break-position`。
- `CueSink::talk_continues` を呼ぶ時機を変えるとき → トークの境界を自分で見つける受け口の全部（「SeamAwareSinks」の表）。
- 文字の層の継ぎ目の印を立てる・下ろす時機を変えるとき → 選択待ちの状態（`actor_choice_wait.rs`）、追記の始まり（`state_append.rs`）、`range-choice-tag`。
- 続きをすぐ始める条件か、歯止めの条件（始まった刻みと渡す刻みが同じ）を変えるとき → 「待ちの無い自分呼びのくり返し」、Performance、要件 3.5・4.5。
- kanade の往復を非同期にするとき → 「待ちの間の順」の節の全部。

## Architecture

### Existing Architecture Analysis

- **追記（`\C`）の継ぎ目で文字の層の状態は残る（机上）。** 文字の層がトークの頭で戻すのは `ClearAll` を受けた時だけである（`state.rs:568-582`）。追記の合図では、字と字にそろえた並びだけを切り、装飾の状態・行き先・現れ方の指示・送りの位置には触れない（`state_append.rs:1-5`）。届いた字は前の折り返しのまま残り、続きの字はその直後から足される（`TextItem::Seam`）。フォントの変更と行の位置は、何も渡さなくても続く。
- **残らない物は 5 種類ある。** ⑴ 組み立ての中だけに在る状態（今のスコープ・アンカーが開いているか・選択肢の待ち時間の指定）。`scan` のローカル変数で、合図に焼き込まれる。⑵ 再生機が持つ、残っている選択肢。⑶ 追記の合図で文字の層が下ろす印（開いているアンカーの印。`sakura-time-directives` が入った後は瞬間表示の区間の印も）。⑷ 文字の層の選択待ちの状態。待ちに入っていない（`Closed`）まま次の追記の先渡しを受けると、出ている選択肢を全部済みにする（`actor_choice_wait.rs` の `next_talk_choice_wait`）。⑸ トークごとに複製される受け口が、複製と破棄をトークの境界として知らせる物（`NoUserBreakCueSink`・`OtherGhostCueSink`・`BalloonLifecycleSink`・`EmoTextSink`・`SerikoSink`。一覧は「SeamAwareSinks」）。
- **選択肢の待ちが、止まって次のトークへ渡す先例である。** 選択肢の区切りで止まったトークは、kanade が次のトークを始めると dispatcher が閉じ、残っている選択肢を古い再生機から受け取って次のトークへ渡す（`dispatcher.rs:on_start`・`keep_choice_wait`）。置き換えられたトークの完了は dispatcher が捨てるので、kanade へトークの終わりは届かない（`on_done`）。
- **`click-wait-tag` の設計（`main` に在る・未実装）が、同じ骨組みを `\![play,next,…]` に決めている。** 合図の直後に `WaitForRelease` を置いて後ろを読まない。受け口が解く取っ手つきで kanade へ頼む。往復の後、今のトークがまだそのトークなら取っ手で解き、違えば捨てる。続きの 1 本には `follows_up` を立て、中断・終了・UI の掛け金をそれで扱う。本 spec はこの形に従い、あちらが実装した後に実装する。
- **kanade の往復は同期である。** `\![embed]` の伝言 1 件の処理の中で、送る・待つ・返事を扱う・続きを始めるが済む。その間にほかの入力は挟まらない。
- **新しいトークの最初の合図は、開始の次の刻み（既定 50 ミリ秒ごと）に出る**（`playback.rs:tick`・`drive.rs:begin`）。**区切りを解いた続きは、次の刻みを待たない。** 選択肢の解き（`Playback::resolve_choice`）と知らせの待ちの解き（`Playback::release`）は、続きを最後の刻みの時刻まですぐ配る（`advance_to_last_tick`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Sakura[areka-sakura]
        EmbedRead[embed.rs 区切りの読み]
        Scan[compile.rs scan]
        Driver[drive.rs TalkDriver]
    end
    subgraph Ghost[areka-ghost]
        Dispatcher[dispatcher]
        Sink[ScriptEmbedCueSink]
    end
    subgraph Kanade[areka-kanade]
        Judge[schedule embed.rs]
        Shell[actor_embed.rs]
    end
    Talk[areka-talk SeamCarry]
    Shiori[SHIORI]
    EmbedRead --> Scan
    Scan --> Driver
    Driver --> Sink
    Sink -->|ScriptEmbed と取っ手| Shell
    Shell --> Judge
    Judge -->|GET| Shiori
    Judge -->|StartTalk 続きの 1 本| Dispatcher
    Dispatcher -->|古いトークから SeamState| Driver
    Talk --- Judge
    Talk --- Dispatcher
    Talk --- Scan
    EmbedRead -.->|read_embed を関数の欄で| Judge
```

- **採る形**: 区切りで止めて、次のトークへ渡す（選択肢の待ちと `click-wait-tag` の続きの 1 本と同じ形）。区切りまでのトーク N は `WaitForRelease` で止まったまま生きていて、続きのトーク N+1 が N を置き換える。N の終わりは kanade へ届かず、バルーンの寿命も数え始めない。
- **預かる所**: 後ろの台本は kanade が持つ。kanade は再生を始めた最終の台本を控えている（`ShownTalk::script`）ので、区切りに着いた知らせを受けた時に、その台本から後ろを切り出す。再生の前に切って預かる状態は作らない。区切りに着く前に止まった台本では、捨てる物が無い。
- **引き継ぐ所**: 区切りの位置の状態は、組み立てが `CompiledTalk::seam` に書き、古いトークの再生機が持ち、続きの開始の時に dispatcher が受け取って渡す（選択肢の引き継ぎと同じ道）。
- **始める時刻**: 続きは次の刻みを待たずに始める。起点は「区切りの合図の時刻 ＋ 刻みが待った長さ」で、最後の刻みの時刻より後にはならない。最後の刻みまでの合図をすぐ配る。`\![embed]` は選択肢の待ちと同じ時計の切れ目で、選択肢の解きは刻みを待たないからである。始まった刻みと同じ刻みのうちに次の `\![embed]` で渡す周の続きだけは、次の刻みへ回す（歯止め）。
- **文字の層の側**: 古いトークの受け口は、続きへ替わると知らされた時に、終わりの知らせの代わりに「続く」の知らせを文字の層へ送る。文字の層は継ぎ目の印を立て、次の追記の先渡しで選択肢を済みにせず、追記の始まりでアンカーの印を下ろさない。
- **新しい部品**: `embed.rs`（読み）、`script_embed_sink.rs`（受け口）、`schedule/embed.rs`（判断）、`actor_embed.rs`（往復の後始末）、`areka-emo-text` の `actor_seam.rs`（継ぎ目の印）。`compile.rs`・kanade の `actor.rs`・`steady.rs` へは呼び出しだけを足す。

### 設計で決めたこと

| # | 項目 | 決め | 根拠 | 採らなかった案 |
|---|---|---|---|---|
| 1 | 区切りのトークの終わらせ方 | 終わらせない。`WaitForRelease` で止め、続きが置き換える。続きが無い時だけ取っ手で解いて、ふつうに終える | 終わりの通知・バルーンの寿命・`talking` の状態が、何も足さずに「最後に 1 回」になる（2.8・3.3）。話していない時にだけ始まる台本が、継ぎ目に割り込まない | 区切りで `TalkDone` を送り、kanade が「区切りの終わり」として受ける。終わりを見る所（寿命・完了の通知・待ちの列）を全部ふさぐ必要がある |
| 2 | 続きのトークの番号 | 新しい番号を取る | dispatcher は番号で古い完了を捨てる。同じ番号を使うと、閉じた N の完了が N+1 の完了に見える | 同じ番号で次の台本を再生する口を足す。受け口が出どころを受け直せないので、安全度を下げる返事（6.6）を全部の受け口へ別に配る必要がある |
| 3 | 後ろの台本の持ち主 | kanade。知らせを受けた時に最終の台本から切り出す | 預かる期間が往復の間だけになり、捨て忘れが起きない（7.6）。済んだ部分は持たない（4.4） | 再生の前に切って預かる（中断のたびに捨てる処理が要る）。合図に後ろの台本を載せる（先渡しのたびに台本が複製される） |
| 4 | 状態の引き継ぎの道 | 組み立て → 古い再生機 → dispatcher → 続きの組み立て | 状態を知っているのは `scan` だけである。kanade が読み直すと、同じ台本を 2 回組み、警告が 2 回出る | kanade が頭を組み直して状態を求める |
| 5 | 続きの頭 | 追記の合図（`\C` の運搬名）を先頭に置き、`ClearAll` を置かない | 文字の層・口パク・寿命の受け口が、追記として今のまま扱う。字を切って境目を置く働きは変えない | 続き専用の合図を足す（3 つの受け手に腕が増える） |
| 6 | 開いたままのアンカー | 継ぎ目をまたいで 1 つの範囲のまま続ける。区切りのトークは閉じの合図を補わず、文字の層は継ぎ目の印が在る追記の始まりで「開いている」印を下ろさない。続きの組み立ては、開いたまま始まるとして対応を判定する | `\_a[ID]\![embed,OnX]\_a` が、じかに書いた時と同じ 1 つの範囲・1 つの ID・1 つの題（`OnAnchorSelectEx` の Reference0）になる（2.5・2.6） | 続きの頭で開きの合図をもう 1 度出す（範囲が 2 つに分かれ、強調と題が半分ずつになる） |
| 6b | 瞬間表示の区間の印（`sakura-time-directives` が入った後） | 組み立てが `\_q` の知らせをもう 1 度出す | 印を持つのはあちらの spec で、追記で下ろす決まりを変えずに済む | 文字の層に「続きでは下ろさない」を足す |
| 7 | 受け口の境界の合図 | dola の `CueSink` に `talk_continues` を足す。続きへ替わる古い複製は終わりの合図を出さず、`meta.seam` の在る新しい複製は始まりの合図を出さない。文字の層の受け口は、終わりの知らせの代わりに「続く」の知らせを送る | 返事が遅くても、継ぎ目でバルーンの寿命を数え始めない（2.8・3.3）。`nouserbreakmode` と他のゴーストへの知らせが、継ぎ目で切れない（2.5）。出どころは `begin_talk` で受け直すので、安全度は必ず効く | 受け口を複製し直さずに続きへ渡す。受け口が新しいトークの番号と出どころを受ける口が無い |
| 8 | 続きの始まる時刻 | 次の刻みを待たない。最後の刻みの時刻までの合図を、開始の中ですぐ配る（`resolve_choice` と同じ配り方）。起点は「区切りの合図の時刻 ＋ 刻みが待った長さ」。始まった刻みのうちに次の `\![embed]` で渡す周の続きだけは、次の刻みへ回す | 要件 3.5 を満たす。次の刻みを待つと、継ぎ目ごとに最大 50 ミリ秒が足される。起点を最後の刻みの時刻そのものにすると、刻みの揺れと端数が周ごとに積もる（刻みの時刻は格子の値でなく、起きた時の時計の読みである。`ticker.rs:201-212`）。歯止めにより、周は必ず違う刻みで始まる | ふつうの開始と同じく次の刻みで始める（開発者が退けた）。起点を最後の刻みの時刻にする（2 回目の検証で、ずれが積もると分かった） |
| 9 | 続きの出どころ | 区切りのトークの最終の出どころと送り手を写し、返事の `SecurityLevel` で下げる | 2.6（じかに書いた時と同じ決まり）と 6.5・6.6。先例は選択肢の `script:`（`talk_origin::of_shown`） | 返事の元のイベントの基本の出どころ（`internal,embed`）を続きに付ける。Owned SSTP の台本が継ぎ目で SSTP でなくなる |
| 10 | 往復の失敗 | 終了系列へ進めず、返事なしと同じに続ける | 3.6。先例は選択肢とアンカーの往復（`choice_shiori_failed_as_204`） | `\![raise]` と同じに終了系列へ進む |
| 11 | 終わりの理由の読み | 区切りより後ろの `\e`・`\-` は読まない。タグより前で中断しても、後ろの `\-` の終了の予約は効かない | 後ろは組まない。区切りで解いて終える時に、捨てた後ろの `\-` で終了しない | 台本の全体から読む |
| 12 | タグの前の選択肢 | 継ぎ目の後も選べる。残っている選択肢を続きへ渡し、最後の続きの終わりで選択待ちに入る。文字の層は、継ぎ目の印が在る追記の先渡しで選択肢を済みにしない | `\q[A,OnA]\![embed,OnX]\q[B,OnB]` が、じかに書いた時と同じ 1 つのメニューになる（2.5・2.6）。区切りで選択待ちに入ると、`\![embed]` のイベントを送れない | 継ぎ目で済みにして §8 に違いとして書く（検証レポートの案 A。開発者が退けた） |
| 13 | `click-wait-tag` との順 | あちらの実装を本 spec の前提にする。本 spec が土台を作る道は持たない | 続きの 1 本の土台を 2 本が別々に作ると、同じ欄が 2 つできる。土台は `TalkWaitNoticeSink`・`WaitMark`・`talk_wait::settle`・寿命の掛け金まで含み、3 タスクでは作れない | 本 spec が先の時は土台を本 spec が作る |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 台本の読みと組み立て | Rust、`areka-parsers`・`areka-sakura` | 区切りの読み、切った台本と続きの組み立て | 依存は増えない |
| 再生と配送 | `dola`・`areka-sakura`・`areka-ghost` | 止める・渡す・受け口 | `dola` は受け口の口を 1 つ足す |
| 運行 | `areka-kanade` | 往復と続きの開始 | 往復は今の同期の道 |
| 受け口 | `areka-runtime` | 境界の合図を継ぎ目で止める | 3 つの受け口 |
| 文字の層 | `areka-emo-text` | 継ぎ目の印（選択肢とアンカーを継ぎ目の後も生かす） | 新しいファイル 1 本とテスト 1 本。字を切る働きは変えない |

## File Structure Plan

### 新しいファイル

```
crates/areka-sakura/src/
├── embed.rs                    # 区切りの命令の見分け・区切りの位置・後ろの台本の始まり（約 70）
├── embed_tests.rs              # 読みの表、read_embed と scan の区切りの位置が同じこと
└── compile_embed_tests.rs      # 切った台本と続きの台本の合図の列（compile.rs に登録）
crates/areka-ghost/src/
├── script_embed_sink.rs        # \![embed]・\![embedrestart] の受け口（約 110）
└── script_embed_sink_tests.rs
crates/areka-kanade/src/
├── actor_embed.rs              # 伝言を入力へ写す・往復の後に取っ手で解く（約 50）
├── schedule/embed.rs           # 送る判断・返事の扱い・続きの開始・控えの付け替え（約 220）
├── schedule/embed_tests.rs     # 判断と返事の分かれ目
└── schedule/embed_loop_tests.rs  # くり返し・中断・終了・控えが増えないこと
crates/areka-ghost/tests/ghost/   # 親の ghost.rs に登録する
└── script_embed_e2e_test.rs    # kanade・dispatcher・SHIORI の見本を通した流れ（`\![raise]` の e2e と同じ組み立て）
crates/areka-sakura/src/
└── playback_seam_tests.rs      # 続きをすぐ始める道と歯止め（playback.rs に登録・時刻は手で刻む）
crates/areka-emo-text/src/
├── actor_seam.rs               # 継ぎ目の印（「続く」の知らせで立て、次の先渡しと追記の始まりが読む。約 60）
└── actor_seam_tests.rs         # タグの前の選択肢が継ぎ目の後も選べる・アンカーが 1 つの範囲のまま続く
```

### Modified Files

行数は `f464854` での値。着手の時に測り直す。

| ファイル | 今 → 後 | 変えること |
|---|---|---|
| `crates/areka-talk/src/meta.rs` | 85 → 約 110 | `SeamCarry`・`SeamState`、`TalkMeta::seam` |
| `crates/areka-talk/src/origin.rs` | 204 → 約 215 | `ScriptOrigin::EMBED` |
| `crates/areka-talk/src/lib.rs` | 222 → 約 224 | `pub use` |
| `crates/areka-sakura/src/compile.rs` | 922 → 約 950 | `scan` に `seam` の引数、区切りの位置までで走査を切る、区切りの腕、続きの頭、`CompiledTalk::seam` |
| `crates/areka-sakura/src/anchor_pair.rs` | 68 → 約 85 | 開いたまま始まる・区切りで切れる場合の判定 `pair_anchors_between` |
| `crates/areka-sakura/src/drive.rs` | 820 → 約 850 | `seam` を持つ、続きへ渡す `hand_over_seam`、開始で `meta.seam` を組み立てへ渡す、起点を押した時刻の控え |
| `crates/areka-sakura/src/playback.rs` | 458 → 約 495 | `close_main_at_seam`、続きをすぐ始める道と歯止め（`start_main` の中） |
| `crates/areka-sakura/src/strict_tap.rs` | 230 → 約 236 | `talk_continues` を内側の受け口へ渡す |
| `crates/areka-sakura/src/lib.rs` | 67 → 約 70 | `mod embed`・`pub use` |
| `crates/dola/src/cue/sink.rs` | 165 → 約 170 | `CueSink::talk_continues`（既定は何もしない） |
| `crates/dola/src/cue/runtime.rs` | 452 → 約 460 | `CuePlayer::announce_talk_continues` |
| `crates/areka-emo-text/src/sink.rs` | 623 → 約 640 | `TextMsg::TalkContinues`、`EmoTextSink::talk_continues`（「続く」を送り、落ちる時の終わりを送らない）、印の伝言の列 |
| `crates/areka-emo-text/src/actor_held.rs` | 232 → 約 240 | `Held::TalkContinues` と受け取りの腕 |
| `crates/areka-emo-text/src/actor_choice_wait.rs` | 160 → 約 168 | `next_talk_choice_wait` が継ぎ目の印を受け、`Closed` のまま済みにしない |
| `crates/areka-emo-text/src/actor_append.rs` | 155 → 約 160 | `begin_append` が継ぎ目の印を取り出して `apply_append` へ渡す |
| `crates/areka-emo-text/src/state.rs` | — | `apply_append` の呼び出しの引数（1 か所。印は渡さない） |
| `crates/areka-emo-text/src/state_append.rs` | 180 → 約 186 | `apply_append`・`start_append` に「アンカーの印を保つ」引数 |
| `crates/areka-emo-text/src/actor.rs` | 952 → 約 960 | 欄 1 つ、`mod seam` とテストの登録 |
| `crates/areka-emo-text/src/lib.rs` | — | ソースの走査の一覧と母数（新しいファイルを足した分） |
| `crates/areka-runtime/src/scope_cue.rs` | 205 → 約 209 | `ScopeGate` が `talk_continues` を内側へ渡す |
| `crates/areka-ghost/src/dispatcher.rs` | 730 → 約 750 | `on_start` の続きの腕 |
| `crates/areka-ghost/src/runtime.rs` | 940 → 約 942 | 受け口の登録 |
| `crates/areka-ghost/src/config.rs` | — | `read_embed` を `KanadeConfig` へ入れる |
| `crates/areka-kanade/src/msg.rs` | 770 → 約 795 | `ScriptEmbed`、`KanadeMsg::ScriptEmbed`、`EventId::ScriptEmbed`、`KanadeConfig::read_embed` |
| `crates/areka-kanade/src/request_origin.rs` | 145 → 約 151 | `of_event` の腕 |
| `crates/areka-kanade/src/actor.rs` | 968 → 約 980 | 伝言の腕、返事の名札の腕、送ってよいかの腕、往復の後始末の呼び出し |
| `crates/areka-kanade/src/schedule/mod.rs` | 831 → 約 845 | モジュールの宣言、`route` の腕 2 つ、出口の呼び出し |
| `crates/areka-kanade/src/schedule/types.rs` | 486 → 約 500 | `Input::ScriptEmbed`、`State::embed` |
| `crates/areka-kanade/src/schedule/translate.rs` | 356 → 約 362 | `\![embed]` の返事を「台詞の応答」として扱わない |
| `crates/areka-kanade/src/schedule/balloon_events.rs` | 372 → 約 380 | `ShownTalk` に `strict` と元のイベントを足す |
| `crates/areka-kanade/src/schedule/choice_carry.rs` | 88 → 約 100 | 続き（`meta.seam`）も帳簿を引き継ぐ |
| `crates/areka-kanade/src/schedule/{post_settle,talk_record,talk_gap}.rs` | 203・120・274 | トークの番号の控えを続きへ付け替える口（各 5 行前後） |
| `crates/areka-runtime/src/user_break_cue.rs` | 224 → 約 235 | 続きの複製は始まりを知らせない、続きへ替わる複製は終わりを知らせない |
| `crates/areka-runtime/src/other_ghost_cue.rs` | 179 → 約 190 | 同上 |
| `crates/areka-runtime/src/talk_lifecycle.rs` | 389 → 約 395 | 続きへ替わる複製は `TalkEnded` を送らない |
| `crates/areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs` | 467・197 | 担当 `ScriptEmbed`、2 行と見本 |

`areka-seriko` は変えない（`SerikoSink` の扱いは「SeamAwareSinks」の表）。

直すテスト: `crates/areka-emo-text/src/{actor_choice_wait_tests,state_append_tests,sink_talk_end_tests}.rs`、`consumer_ledger_agreement_tests.rs`（`areka-runtime` と `areka/src/runtime_tests` の 2 本）、`crates/areka/src/mcp/check_script_judge_tests.rs`・`check_script_parallel_tests.rs`、`crates/areka-sakura/src/{anchor_pair_tests,drive_carry_tests,break_position_tests}.rs`、`crates/areka-ghost/src/dispatcher_choice_carry_tests.rs`、`crates/areka-kanade/src/schedule/{user_break_tests,translate_path_tests,post_settle_order_tests}.rs`、`crates/areka-runtime/src/{user_break_cue,other_ghost_cue}` のテスト。

文書（実装のコミットと一緒に変える）:

| ファイル | 変えること |
|---|---|
| `doc/ukadoc-coverage/ledger/sakura-script.toml` | `\![embed,…]` の行を `implemented` にし、注を実装後の動きに直す。根拠の URL の行は `embed.rs` の定数に書く。報告と数の表は同じフォルダの `README.md` の手順で作り直す |
| `doc/compat-architecture.md` §8 | 要件 8.4 の行（areka が決めたこと 9 点・正典と違う 2 点）と、この設計で足す 4 点（`OnBalloonBreak`・`OnBalloonClose`・`OnBalloonTimeout` の中断位置と `Reference0` は最後の続きの台本〔返事 ＋ 後ろ〕が基準・タグより前の中断では後ろの `\-` が効かない・1 刻みより短い周の自分呼びのくり返しは 1 刻みに 1 周・`\__w` の基準の時刻は継ぎ目で振り出しに戻る）。`:130` の行の `embed` の記述を直す |
| `doc/ssp-mcp/areka-tools.md` | `check_script` の説明に「`\![embed]`・`\![embedrestart]` は知っている命令で、後ろは返事が無い場合として診る」を足す |

**1,000 行の目安**: `compile.rs` は `sakura-time-directives`（+28）・`anim-script-control`（+5）・`text-ruby`（+23）も足す。着手の時に「今の行数 + 30」が 990 を越えるなら、最初のタスクで `anim-script-control` の設計が決めた分け方（選択肢の待ち時間の読みを `choice_timeout.rs` へ出す）を先に行う。kanade の `actor.rs` は、前提の `click-wait-tag` が `actor_replies.rs` へ 48 行を移している。それでも 990 を越えるなら、返事の名札を決める `match`（`execute_batch` の中の約 25 行）を `actor_origin.rs` へ出す。

`areka-emo-text` の `actor.rs` は 952 行で、足すのは約 8 行である。新しい処理は `actor_seam.rs` に書き、`actor.rs` へは欄と `mod` の登録だけを足す。着手の時に「今の行数 + 10」が 990 を越えるなら、文字の層の最初のタスクで、`TextSlotBinding` と `ResolvedBalloonText`（型と `impl` で約 110 行。ランタイムの欄に触れない）を `actor_slot.rs` へ出し、`actor.rs` から `pub use` する。行数と「1 ウェーブに emo-text の新しいファイル 1 本」の席は、選択肢とアンカーの働きを削る理由にしない。席が足りなければ、ウェーブの組み方の側で開発者に諮る。

## System Flows

### 区切りから続きまで

```mermaid
sequenceDiagram
    participant T as トーク N
    participant S as ScriptEmbedCueSink
    participant K as kanade
    participant H as SHIORI
    participant D as dispatcher
    T->>S: embed の合図
    Note over T: WaitForRelease で止まる
    S->>K: ScriptEmbed と取っ手
    alt 送る
        K->>H: GET イベント
        H-->>K: 台本 か 204 か 失敗
    else 送らない
        Note over K: 名前が読めない か 送れない場面
    end
    alt 続きが在る
        K->>D: StartTalk N+1 seam と follows_up つき
        D->>T: talk_continues を知らせ SeamState を受け取り閉じる
        D->>D: N+1 を始める 刻みを待たず追記の合図から
    else 続きが無い
        K->>D: 取っ手で N を解く
        Note over T: N がふつうに終わる
    end
```

- 「続きが在る」は、つないだ台本（返事 ＋ 後ろ）が空でない時である。送れない場面（終了・切り替えの進行中など）では、後ろを捨てるので続きは無い。
- 往復の後、kanade の今のトークがまだ N なら取っ手で解く。N でなければ取っ手を捨てる。どの道でも、N は続くか終わるかのどちらかになる（7.6）。
- N+1 が `\![embed]` を含めば、同じ流れをもう 1 度通る。入れ子とくり返しに別の道は無い（4.1・4.2）。
- N+1 は次の刻みを待たずに始まり、最後の刻みの時刻までの合図は開始の中で配る。N が、始まった刻みと同じ刻みのうちに渡す時だけ、N+1 は次の刻みで始まる（「続きの始まる時刻と、待ちの無い自分呼びのくり返し」）。

### 台本の切り方の例

`あ\1い\![embed,OnX,a]う\e` に、SHIORI が `え\![embed,OnY]お` を返し、`OnY` が 204 の場合。

| トーク | 台本 | 合図の列（主な物） | 終わり方 |
|---|---|---|---|
| N | `あ\1い\![embed,OnX,a]`（後ろ `う\e` は組まない） | 全消し、字「あ」、字「い」（スコープ 1）、`embed` の合図、‖ `WaitForRelease` | N+1 が置き換える |
| N+1 | `え\![embed,OnY]おう\e` | 追記の合図、続きの頭の印、字「え」（スコープ 1）、`embed` の合図、‖ `WaitForRelease` | N+2 が置き換える |
| N+2 | `おう\e` | 追記の合図、続きの頭の印、字「おう」（スコープ 1） | 最後まで。`TalkDone` はここで 1 回 |

### 待ちの間の順

kanade は往復の間、受け箱を読まない。待ちの間に起きた操作は、返事の扱いの後に、受け箱の順で読まれる。

| 操作 | kanade が読む時 | 結果 | 要件 |
|---|---|---|---|
| 利用者の中断 | 区切りの知らせより前 | N を止める。後から届く知らせは「中断を受け入れた後」で断る | 1.6 |
| 利用者の中断 | 続きを始めた後 | 押されたバルーンの番号は N 以前だが、`Follow` により今のトークを指すとみなし、N+1 を止める | 5.1 |
| ほかのイベント | 続きを始めた後 | ふつうの再生中と同じ決まりで送り、返事が台本なら N+1 を置き換える | 5.2 |
| 終了・切り替え | 区切りの知らせより前 | 知らせを断り、取っ手で N を解く。N が終わって、控えを消化する | 7.3 |
| 終了・切り替え | 続きを始めた後、続きの頭の印の知らせ（`FollowBegan`）より前 | `click-wait-tag` の出口の規則 3 が N+1 を止める。2 つ目以降の続きでも働くよう、続きを始めるたびに `Follow` の段を `Asked` に戻す | 5.4 |
| 終了・切り替え | `FollowBegan` より後 | 止めない。次の区切りか台本の終わりまで再生し、次の `\![embed]` の知らせを断る | 5.4 |
| クリックで進める操作 | いつでも | 区切りを解かない。解くのは取っ手だけである | 5.5 |
| 別の台本が N を置き換えた | 区切りの知らせより前 | 番号が違うので、送らずに捨てる | 5.3 |

`FollowBegan` の後に始まった終了は、もう始まった話の途中の操作なので、今の決まり（話の終わりか、次の区切りで進む）に従う。次の `\![embed]` は断られるので、くり返しはそこで終わる。

続きをすぐ始める形でも、この順は変わらない（机上）。`FollowBegan` は再生のスレッドが続きの頭の印を配った時に kanade の受け箱へ入るので、往復の間に入っていた操作は必ずその前に並んでいる。

### 続きの始まる時刻と、待ちの無い自分呼びのくり返し

**始める時刻**: `Playback::start_main` は、続きの開始（`meta.seam` が在り、その `of` が直前に `close_main_at_seam` で閉じたトーク）なら、組んだ後に主のトークの起点を次の式で押し、`advance_to_last_tick` で `last_tick` までの合図を配る。流れの起点は押さない（流れは今のとおり次の刻みで始まる）。追記の合図・続きの頭の印・時刻 0 の字は、開始の中で配られる。

`起点 = D + (渡す時の last_tick − 区切りに着いた時の last_tick)`

- `D` は区切りの合図の時刻である。切った台本では `\![embed]` が最後の合図なので、古い再生機の `occupancy_horizon()` がその値になる（dola は変えない）。
- `D` は着いた時の `last_tick` 以前なので、起点は渡す時の `last_tick` より後にならない。だから、次の刻みを待たずに配れる。
- 返事を待った長さは、刻みが進んだ分だけ起点に入る。続きの中の待ち（`\w`・`\_w`・字ごとの待ち）の長さは変わらない（3.4）。
- 足す遅れは無い（3.5）。往復が次の刻みより前に済めば、k 番目の合図の時刻は、じかに 1 本に書いた台本と同じになる。刻みの時刻が揺れても、待ちが刻みの倍数でなくても（`\_w[120]` など）、周ごとに積もらない。起点を `last_tick` そのものにすると、刻みは格子の値でなく起きた時の時計の読みなので、揺れと端数が毎周足され、1 周ごとに最大 1 刻み遅れる。

**歯止め**: トークが始まった刻み（起点を押した時の `last_tick`。起点の値ではない）と、渡す時の `last_tick` が同じなら、その続きはすぐ始めずに、ふつうの開始と同じく次の刻みで始める。

- 続きをすぐ始める時は、起点と「始まった刻み」が違う値になるので、`TalkDriver` へは 2 つを別々に渡す。
- 判定は `TalkDriver` が持つ「始まった刻み」と、`hand_over_seam` に渡る `last_tick` で行う。`close_main_at_seam` がこの答えを `Playback` に控え、次の `start_main` が読んで消す。実時間は見ないので、手で刻むテストで決まる。
- 渡す時の時刻で比べるので、字も待ちも無い周でも、返事が遅くて刻みが進んでいれば、続きはすぐ始まる。
- `\x`・`\![move,--event=]` などの待ちが同じ刻みのうちに解けて区切りに着いた時も、続きは次の刻みへ回る。くり返しではないので 1 回きりである。
- 1 刻みより短い周（`\_w[30]` だけの周など）は、追いつこうとして同じ刻みで渡す所まで進むので、そこで次の刻みへ回る。この時は正味の周より遅くなる。中断と終了を効かせること（4.5）を先にした結果で、§8 に書く。

**周が必ず違う刻みで始まる理由**（机上。2 回目の検証がコードで確かめた）: すぐ始めるのは、古いトークが今の刻みより前に始まっていた時だけである。今の刻みで始まったトークの続きは、必ず次の刻みへ回る。だから 1 つの刻みで始まる周は 1 つまでで、往復の数は、始まった周の数＝刻みの数を越えない（既定の 50 ミリ秒で、ならして 1 秒 20 回まで）。前の刻みで始まった周が区切りに着き、その続きがすぐ始まって同じ刻みのうちに次の区切りへ着くことは在るので、1 つの刻みの中の往復は 2 回になりうる。

**くり返しの 1 周**（時刻が進まない場合）:

1. 刻み: 再生が N+k の起点を押し、追記の合図・続きの頭の印・`embed` の合図を配る。再生は区切りで止まる。
2. 受け口が kanade の受け箱へ知らせを入れる。受け箱は入れた順に読まれるので、先に入っていた中断・マウス・終了は、この知らせより先に扱われる。
3. kanade が往復し、N+k+1 の開始を dispatcher の受け箱へ入れる。dispatcher の受け箱も入れた順で、刻みと停止の指示がその間に並ぶ。
4. dispatcher が N+k を閉じる。N+k は今の刻みで始まったばかりなので、N+k+1 は次の刻みまで始まらない。UI のスレッドは別で、描画とメニューは止まらない。

- 持ち続ける物は増えない。kanade は今のトークの台本（返事 ＋ 後ろ）と `Follow` 1 つ、再生の側は再生機 1 つを持つ。前のトークの台本・合図の表・受け口の複製は、置き換えで落ちる。文字の層は、字が無ければ追記の合図で項目を足さず（`push_seam` は最後の項目が字の時だけ境目を置く）、「続く」の知らせを受けるたびにトークの作業の入れ物を待機の大きさへ戻す（`release_talk`）。
- 止まる道は 4 つ: 利用者の中断（`Follow` の読み替えで今のトークを止める）、ほかの返事による置き換え（古い番号の知らせを捨てる）、終了・切り替え（次の知らせを断る）、ゴーストの停止（dispatcher が今のトークを閉じる）。どれも、次の刻みまでに効く。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | GET を 1 回、Reference0 から | EmbedSink, EmbedJudge | `ScriptEmbed`・`EventId::ScriptEmbed` | 区切りから続きまで |
| 1.2 | 綴りのまま送り、表で断らない | EmbedShell | `refuse_unless_allowed` の腕（検査だけ） | — |
| 1.3 | 引数の解き方は `\![raise]` と同じ | EmbedSink | `as_command_carrier` の列 | — |
| 1.4 | 前の部分を済ませてから送る | SeamCompile, EmbedSink | 合図の時刻は前の部分の終わり | 台本の切り方の例 |
| 1.5 | 前の返事を済ませてから次 | SeamCompile | 1 本のトークに区切りは 1 つ | 台本の切り方の例 |
| 1.6 | 着く前に止まれば送らない | SeamCompile, EmbedJudge | 合図が配られない。預かる物が無い | 待ちの間の順 |
| 1.7 | `embedrestart` は `embed` と同じ | EmbedRead | `is_embed` | — |
| 2.1 | 最初の区切りまでを再生し、後ろを読み解かない | EmbedRead, SeamCompile | `seam_index`・`CompiledTalk::seam` | 台本の切り方の例 |
| 2.2 | 返事 ＋ 後ろを 1 文字目から | EmbedJudge | `on_reply` | 区切りから続きまで |
| 2.3 | 返事なしは後ろだけ。空なら終える | EmbedJudge, EmbedShell | `on_reply`・`finish` | 区切りから続きまで |
| 2.4 | 済んだ表示を消さず動かさず、続きは次の位置から | SeamCompile, TextSeam | 追記の合図・`TextItem::Seam`（字を切る働きは変えない） | — |
| 2.5 | 区切りの位置の状態のまま始める | SeamTypes, SeamCompile, SeamHandover, SeamAwareSinks, TextSeam | `SeamState`・`talk_continues`・継ぎ目の印（選択肢・アンカー） | — |
| 2.6 | じかに書いた時と同じ決まり | SeamCompile, EmbedJudge, TextSeam | 同じ `scan`・出どころの写し・選択肢とアンカーが継ぎ目をまたぐ | — |
| 2.7 | 返事の `\e` で終える | SeamCompile（変更なし） | つないだ 1 本の途中の `\e` で走査が止まる | — |
| 2.8 | 区切りで終わりを見せない | SeamHandover, EmbedJudge, SeamAwareSinks | 置き換え・`carry_notes`・`talk_continues` | 区切りから続きまで |
| 2.9 | 翻訳を掛けず、往復は 1 回 | EmbedJudge | `translate::before` の除外 | — |
| 3.1 | 待つ間、後ろを実行しない | SeamCompile | 後ろは組まれていない | — |
| 3.2 | 表示を保ち、アニメーションと窓を止めない | （今の作り） | トーク N は生きている。UI は別のスレッド | 実機の確かめ 1 |
| 3.3 | 印を出さず、寿命で閉じない | SeamCompile, SeamAwareSinks | `WaitForRelease` は受け口へ配られない。N が終わらず、継ぎ目でも `TalkEnded` を送らないので、寿命を数えない | 実機の確かめ 1 |
| 3.4 | 届いた時に始め、待ちの長さを変えない | SeamCompile, SeamHandover | 続きは新しい時計で組み、起点を「区切りの時刻 ＋ 刻みが待った長さ」に押す | 続きの始まる時刻 |
| 3.5 | 遅れを足さない | EmbedJudge, SeamHandover | 返事の `step` で開始を出す。`start_main` が次の刻みを待たずに `last_tick` まで配る | 続きの始まる時刻 |
| 3.6 | 失敗は返事なしと同じ | EmbedJudge | `on_reply` の `Failed` の腕 | — |
| 3.7 | 上限は往復の今の上限 | （今の作り） | `ShioriFailure::Timeout` は 3.6 の道 | — |
| 4.1 | 続きの中の `\![embed]` | SeamCompile, EmbedJudge | 同じ流れ | 台本の切り方の例 |
| 4.2 | 入れ子の返事の位置 | EmbedJudge | つなぐ順は「返事 ＋ 後ろ」 | 台本の切り方の例 |
| 4.3 | 回数と深さに上限なし | EmbedJudge | 数える状態を持たない | くり返し |
| 4.4 | 済んだ部分を持ち続けない | EmbedJudge, SeamHandover | 控えは置き換え | くり返し |
| 4.5 | くり返しの間も操作が効く | EmbedJudge, SeamNotes, SeamHandover | 受け箱の順・`Follow`・歯止め（1 刻みに 1 周） | くり返し |
| 5.1 | 待ちの間の中断 | SeamNotes | `Follow`・`names_current` | 待ちの間の順 |
| 5.2 | 待ちの間のほかのイベント | （今の作り） | 受け箱の順 | 待ちの間の順 |
| 5.3 | 別の台本が始まっていれば捨てる | EmbedJudge | 番号の照合 | 待ちの間の順 |
| 5.4 | 待ちの間の終了・切り替え | EmbedJudge, SeamNotes | `drop_reason`・出口の規則 3 | 待ちの間の順 |
| 5.5 | 進める操作で解かない | SeamCompile | 解くのは取っ手だけ | 待ちの間の順 |
| 5.6 | 捨てた物の中のイベントを送らない | EmbedJudge | 捨てた台本は組まない | — |
| 6.1 | `SenderType: internal,embed` | SeamTypes, EmbedShell | `ScriptOrigin::EMBED`・`of_event` | — |
| 6.2 | `SecurityLevel` は台本のまま | EmbedSink | `is_external_treated` から決める | — |
| 6.3 | 版ごとの書き方を変えない | （今の作り） | `areka-shiori-client` を変えない | — |
| 6.4 | 外から来た台本でも断らない | EmbedSink, EmbedJudge | `External` を付けて送る | — |
| 6.5 | 安全度を上げない | EmbedJudge | `lowered_by` だけ | — |
| 6.6 | 返事が下げたら続きを下げる | EmbedJudge | 続きの `origin` | — |
| 7.1 | 名前が無い・空 | EmbedJudge | `on_script_embed` の検査 | — |
| 7.2 | 改行・NUL | EmbedJudge | `validate_notify` | — |
| 7.3 | 終了・切り替え・起動前 | EmbedJudge, EmbedShell | `drop_reason`・`finish` | 待ちの間の順 |
| 7.4 | 起動の挨拶では断らない | EmbedJudge | `\![raise]` と同じ判断 | — |
| 7.5 | パラレルでは読み捨て | EmbedRead | 読み捨てる命令は区切りに数えない | — |
| 7.6 | 預かったまま残さない | EmbedShell | `finish` の 1 つの規則 | 区切りから続きまで |
| 7.7 | 記録を残し、ダイアログを出さない | EmbedSink, EmbedJudge, EmbedShell | 記録の表 | — |
| 8.1 | `check_script` の答え | LedgerRows | 表の 2 行。`diagnose` は台本の全体を診る | — |
| 8.2 | 受け手の表と見本 | LedgerRows | `CANONICAL_ROWS`・`samples()` | — |
| 8.3 | 網羅台帳 | 文書の表 | — | — |
| 8.4 | §8 の行 | 文書の表 | — | — |
| 8.5 | `areka-tools.md` | 文書の表 | — | — |
| 9.1 | 送った時の記録 | EmbedJudge | `script_embed_sent` | — |
| 9.2 | 結果と待った時間の記録 | EmbedJudge, EmbedShell | `script_embed_settled` | — |
| 9.3 | 含まない台本は今と同じ | EmbedRead, SeamCompile | 区切りが無ければ `scan` の道は今と同じ | — |
| 9.4 | ほかの命令の振る舞いを変えない | SeamCompile, EmbedJudge | 名札と腕を分ける | — |
| 9.5 | 決定論のテスト | テストのファイル | Testing Strategy | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| SeamTypes（`meta.rs`・`origin.rs`） | areka-talk | 継ぎ目で引き継ぐ物の型と出どころ | 2.5, 6.1 | `dola`（P0） | State |
| EmbedRead（`embed.rs`） | areka-sakura | 区切りの命令と位置を読む | 1.7, 2.1, 7.5, 9.3 | `parallel.rs`（P0） | Service |
| SeamCompile（`compile.rs`・`anchor_pair.rs`） | areka-sakura | 切った台本と続きの台本を組む | 1.4–1.6, 2.1, 2.4–2.7, 3.1, 3.3, 3.4, 4.1, 5.5, 9.3, 9.4 | EmbedRead（P0） | Event |
| SeamHandover（`drive.rs`・`playback.rs`・`dispatcher.rs`・dola の `sink.rs`・`runtime.rs`・`strict_tap.rs`・`scope_cue.rs`） | 再生と配送 | 古いトークから続きへ状態を渡し、続きを刻みを待たずに始める。始まる前に閉じた続きの終わりを知らせる | 2.5, 2.8, 3.4, 3.5, 4.4, 4.5 | SeamCompile（P0） | Service |
| TextSeam（`actor_seam.rs`・`sink.rs`・`actor_held.rs`・`actor_choice_wait.rs`・`actor_append.rs`・`state_append.rs`） | areka-emo-text | 継ぎ目の印を持ち、タグの前の選択肢と開いているアンカーを継ぎ目の後も生かす | 2.4, 2.5, 2.6 | `talk_continues`（P0） | State |
| EmbedSink（`script_embed_sink.rs`） | areka-ghost | 合図を kanade への知らせにする | 1.1, 1.3, 1.4, 6.2, 6.4, 7.7 | `ReleaseLine`（P0） | Event |
| EmbedShell（`actor_embed.rs`・`actor.rs`・`msg.rs`・`request_origin.rs`） | areka-kanade | 伝言と往復の後始末、イベントの種類 | 1.2, 2.3, 6.1, 7.3, 7.6, 7.7, 9.2 | EmbedJudge（P0） | Service |
| EmbedJudge（`schedule/embed.rs`・`translate.rs`） | areka-kanade | 送る判断・返事の扱い・続きの開始 | 1.1, 1.6, 2.2, 2.3, 2.6, 2.8, 2.9, 3.5, 3.6, 4.1–4.5, 5.3, 5.4, 5.6, 6.4–6.6, 7.1–7.4, 7.7, 9.1, 9.2 | `read_embed`・`ShownTalk`（P0） | Service, State |
| SeamNotes（`schedule/embed.rs`・`post_settle.rs`・`talk_record.rs`・`talk_gap.rs`・`user_break.rs`） | areka-kanade | トークの番号の控えを続きへ付け替える | 2.8, 4.5, 5.1, 5.4 | `click-wait-tag` の `Follow`（P0） | State |
| SeamAwareSinks（`user_break_cue.rs`・`other_ghost_cue.rs`・`talk_lifecycle.rs`、`areka-emo-text` の `sink.rs`） | areka-runtime ほか | 継ぎ目をトークの境界として知らせない | 2.5, 2.8, 3.3 | `talk_continues`・`meta.seam`（P0） | Event |
| LedgerRows（`consumer_ledger.rs`） | areka-runtime | 2 語に受け手がいると宣言する | 8.1, 8.2 | — | — |

### areka-talk

#### SeamTypes

```rust
// meta.rs
/// 区切り（`\![embed]`）で止まったトークから、続きのトークへ引き継ぐ物。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamCarry {
    /// 区切りで止まったトーク。kanade が入れる。
    pub of: TalkId,
    /// 区切りの位置の状態。kanade は既定で作り、配送係が古いトークの再生機から受け取って入れる。
    pub state: SeamState,
}

/// 区切りの位置で組み立てが持っていた状態。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SeamState {
    pub scope: u32,
    /// アンカーが開いたままか（範囲と ID は文字の層が持ち続ける）。
    pub anchor_open: bool,
    /// 選択肢の待ち時間の最後の指定（`None` は指定なし・`Some(None)` は既定へ戻す）。
    pub choice_timeout: Option<Option<TimeDelta>>,
}

pub struct TalkMeta { /* 今の欄 */
    /// 区切りの続きとして始まるトークか。
    pub seam: Option<Box<SeamCarry>>,
}

// origin.rs
impl ScriptOrigin {
    /// `\![embed]` が起こすイベント: `internal,embed`・SSTP でない・`local`。
    pub const EMBED: ScriptOrigin;
}
```

- `SeamState` に欄を足す spec は、`scan` の書き出しと受け取りの両方に足す。`sakura-time-directives` の速さの状態（`pace`）と `sakura-time-critical` の `\t` の区間は、本 spec とあちらのうち後に実装する側が足す（「ほかの spec とのつなぎ方」）。`talk-fast-forward` の `replay` も同じである。
- `TalkMeta::follows_up`（`click-wait-tag`）も続きの 1 本に立てる。`seam` は「表示と状態を引き継ぐ」、`follows_up` は「運行と UI が続きとして扱う」を表し、`\![play,next]` の続きは `follows_up` だけを持つ。

### areka-sakura

#### EmbedRead

```rust
// embed.rs
/// 台本を区切る命令。`embedrestart` は網羅調査の一覧に無いので、根拠の URL は `embed` の 1 行だけである。
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bembed_2c_30a4_30d9_30f3_30c8_540d_2cr0_2cr1_2cr2..._5d:1
pub const EMBED_COMMANDS: [&str; 2] = ["embed", "embedrestart"];

/// 台本を区切る命令か。
pub fn is_embed(name: &str) -> bool;

/// 最初の区切りの命令の添字。`\e`・`\-` より後ろと、読み捨てる命令は数えない。
pub(crate) fn seam_index<'a>(effective: impl Iterator<Item = &'a Instruction>) -> Option<usize>;

/// 最初の区切りの後ろの台本が始まるバイト位置。区切りが無ければ `None`（純粋・記録を出さない）。
pub fn read_embed(script: &str) -> Option<usize>;
```

- `seam_index` に渡す列は、`scan` が先読みに使う `effective`（読み捨てる命令を関わらない命令に替えた列）である。パラレルの区間の中とパラレルの 1 本の `\![embed]` は読み捨てなので、区切りにならない（7.5）。
- `read_embed` は `parse_noted` → `read_all` → `seam_index` の順に呼び、その命令の `span.end` を返す。`append.rs` の `read_append` と同じ形である。`scan` と同じ関数を通るので、kanade が切る位置と、再生が止まる位置は同じになる。
- 字句は大文字小文字を区別する。`\![Embed,…]` は区切りにならず、今のとおり受け手の無い命令として扱う。

#### SeamCompile（`scan` の変更）

| Field | Detail |
|-------|--------|
| Intent | 区切りの命令までで走査を切り、区切りの位置の状態を書き出す。`seam` を受けた時は続きとして組む |
| Requirements | 1.4–1.6, 2.1, 2.4–2.7, 3.1, 3.3, 3.4, 4.1, 5.5, 9.3, 9.4 |

```rust
pub(crate) fn compile_reads(
    reads: &[Read], vars: &SystemVarSnapshot,
    carry: Option<&ChoiceCarry>, seam: Option<&SeamState>,
) -> CompiledTalk;   // compile_strict も同じ引数を足す。公開の compile・compile_carrying は seam なしで呼ぶ

pub struct CompiledTalk { /* 今の欄 */
    /// 区切りで走査を止めた時の、その位置の状態。
    pub seam: Option<SeamState>,
}

// anchor_pair.rs
/// `opened_before` は開いたまま始まるか。`cut` は列の終わりが区切りか。
/// 返す 2 つ目は、区切りで開いたままか。開いたままの開きに `Unclosed` は付けない。
pub fn pair_anchors_between<'a>(
    instructions: impl IntoIterator<Item = &'a Instruction>, opened_before: bool, cut: bool,
) -> (Vec<AnchorFinding>, bool);
```

**区切りで切る時**（`seam_index` が `Some(i)`）

- 走査と先読み（終わりの理由・アンカーの対応・`surface_follows`）に渡す列を、添字 `i` までに切る。区切りより後ろの `\e`・`\-` は終わりの理由に数えない。
- `i` の命令は今の `GenericCommand` の腕を通り、同じ名前の合図になる（長さ 0）。その直後に `WaitForRelease` を 1 つ置く。到達の印は今の式のまま付く。
- `WaitForRelease` の後ろに、今と同じ条件（選択肢が在る・選択待ちへの追記である）で選択待ちの区切りを置く。続きが在る時は `WaitForRelease` で止まったまま渡るので、ここへは着かない。残っている選択肢は続きへ渡る。続きが無くて区切りが解けた時だけここへ着き、タグの前の選択肢で選択待ちに入る（`\q[A,OnA]\q[B,OnB]\![embed,OnX]` の後ろが空で、返事も無い時。置かないと、トークがすぐ終わって選択肢が全部済みになる）。選べる物が無ければ、この区切りは今のとおり素通りする。終了・切り替えの控えが在れば、kanade が今のとおりこの待ちを解く（`steady.rs` の `release_for_pending`）。
- 開いたままのアンカーには、閉じの合図を補わない。警告と strict の検出点も出さず、`SeamState::anchor_open` を立てる。文字の層の「開いている」印は立ったまま残る。続きが無くてトークが終わった時は、印は次の台本の頭（`ClearAll`）か次の `\C` の追記で下りる（今の決まり）。その間に字は足されないので、範囲は伸びない。
- `CompiledTalk::seam` に、その時の `scope`・アンカーが開いたままか・選択肢の待ち時間の指定を入れる。待ち時間は、台本に書かれた最後の指定（`last_choice_timeout`）が無ければ、選択待ちへの追記として引き継いだ指定を入れる。引き継いだ分を落とすと、`\*` で時間切れなしにした待ちが、継ぎ目の後に既定の時間で切れる。

**続きとして組む時**（`seam` が `Some`）

- `scope` と `last_choice_timeout` を `seam` の値から始める。
- 先頭に追記の合図（`APPEND_TAG_CARRIER`）を置き、`ClearAll` を置かない。台本が `\C` で始まっていても、追記の合図は 1 つだけにする。
- `seam.anchor_open` が立っていれば、開いたまま始まるとして対応を判定する（`pair_anchors_between` の `opened_before`）。開きの合図は出し直さない。続きの中の `\_a` は、その開きの閉じとして `AnchorEnd` になる。開いたまま別の `\_a[ID]` が来た時は、今の重なりの決まり（閉じを補って警告）に従う。閉じが最後まで無く、次の区切りも無ければ、終わりで閉じを補って警告を 1 件残す（台本に開きの位置が無いので、strict の検出点は作らない）。次の区切りが在れば、開いたまま次へ渡す。
- 古いトークがもう居なくて既定の状態で始まった時（`anchor_open` が偽）は、文字の層にも継ぎ目の印が無いので、追記の始まりで印が下りる。続きの中の閉じは、今の迷子の閉じの決まりで落ちる。
- 合図が追記の合図だけになる続き（`\e` だけ・読み捨てだけ）でも、空の表にしない。追記の合図を 1 つ配って、すぐ終わる。空の表にすると、受け口が一度も合図を受けずに落ちる。古いトークの受け口は「続く」を受けて終わりを知らせていないので、誰も終わりを知らせないことになり、バルーンの寿命が始まらず、文字の層の印も残る。`こんにちは\![embed,OnX]\e` に 204 が返る、ふつうの書き方で起きる。
- strict の控えは、追記の合図を位置なしの順番 0 にする（今の `ClearAll` と同じ扱い）。

##### Event Contract

- 区切りのトークの最後の合図: `CueCommand::command_carrier("embed" か "embedrestart", 引数の列)`。長さ 0、今のスコープ宛て。その後ろに配られる合図は無い。
- 続きのトークの頭: 追記の合図 → 続きの頭の印（`click-wait-tag` の `WaitMark::FollowUp`）→ 台本の合図。
- 区切りを含まない台本の合図の列・時刻・`end`・`marks`・strict の控えは、今と同じである（9.3）。

**Implementation Notes**

- 中断位置: 区切りの命令は合図を作るので、待ちの間の中断位置は `\![embed,…]` の綴りの終わりになる。続きのトークの中断位置は、つないだ台本の先頭から数える。
- `timed.rs` の `holds_for_release` には足さない。あちらは「後ろを組んで待つ」命令の条件で、`\![embed]` は後ろを組まない。

#### SeamHandover

```rust
// drive.rs
/// 続きへ渡す物。
pub(crate) struct SeamHandover {
    pub state: SeamState,
    pub choices: Vec<PendingChoice>,
    /// 引き継いだ待ちで、もう選ばれている選択肢の ID。
    pub picked: Option<String>,
    /// 続きの起点（区切りの合図の時刻 ＋ 刻みが待った長さ）。
    pub origin: TimePoint,
    /// 始まった刻みのうちに渡すか（歯止め）。
    pub stalled: bool,
}
impl<D> TalkDriver<D> {
    /// 区切りで止まっていれば、受け口へ `talk_continues` を知らせ、状態と残っている選択肢を返す。
    pub(crate) fn hand_over_seam(&mut self, last_tick: Option<TimePoint>) -> Option<SeamHandover>;
}
// playback.rs
/// 主のトークが `of` で、区切りで止まっていれば、続きへ渡す物を取り出して閉じる。流れは残る。
/// 起点・歯止めの答え・`picked` を `of` つきで控える（次の `start_main` が読んで消す）。`TalkDone` は送らない。
pub fn close_main_at_seam(&mut self, of: TalkId) -> Option<SeamHandover>;
/// 今のまま。足すのは 1 点: `start.meta.seam.of` が上の控えと同じなら、`picked` を新しい再生機へ移し、
/// 歯止めに掛かっていなければ、控えた起点を押して `advance_to_last_tick` を呼ぶ。控えが無い・違う開始は、今のとおり次の刻みで始まる。
pub fn start_main(&mut self, start: MainStart);

// dola/src/cue/sink.rs
pub trait CueSink {
    /// このトークは終わらずに、次のトークが続きを再生する。この後に落ちても、終わりを知らせない。既定は何もしない。
    fn talk_continues(&mut self) {}
}
```

- `dispatcher::on_start` は、`start.meta.seam` が在れば、今のトークを `close_main_at_seam(seam.of)` で閉じる。返った `state` を `seam.state` へ入れ、`choices` が空でなければ `meta.choice_carry` に入れる（待ち時間の指定は `state.choice_timeout` から）。空なら `choice_carry` を付けない。この腕は、選択待ちの引き継ぎの腕（`keep_choice_wait`）と「残していた待ちの終わり」（`drop_kept_wait`）より先に見て、どちらも呼ばない。
- 渡った選択肢は、続きの再生機が自分の選択肢と一緒に持つ（今の `ChoiceCarry` の道）。続きがまた区切りで止まれば次へ渡り、最後の続きが台本の終わりに着いた所で、全部を相手に選択待ちに入る。選択待ちの帳簿は、kanade がその知らせで今のとおり作る。
- **もう選ばれている選択肢も渡す。** 選択待ちへの追記のトーク N で、字が出ている途中に選択肢が押されると、kanade は待ちを終え、再生機は ID を `picked` に覚えて選択待ちの区切りで使う（`drive.rs:645-653`・`:524-528`）。N が区切りで止まると、そこへは着かない。`picked` を続きの再生機へ移さないと、もう押せない待ちが残る。続きの選択待ちの区切りで、今のとおり使う。
- **まだ始まっていない続きを閉じる時は、終わりを補う。** 歯止めで次の刻みへ回した続きが、始まる前に閉じられる（中断・出口の規則 3・置き換え・ゴーストの停止・再生機を作れない）と、受け口は合図を 1 つも受けずに落ち、終わりを知らせない。`TalkDriver` は、`meta.seam` の在るトークを `Armed` のまま閉じる時に、受け口へ追記の合図を 1 つ（時刻は `last_tick`）配り、`choice_wait_dropped` を知らせてから落とす。受け口は、始まってすぐ終わったトークとして、今のとおり終わりを知らせる。受け口ごとの対応は要らない。ただし、選択待ちを残す知らせ（`choice_wait_kept`）を出した後に閉じる時（次の `\C` の台本が選択待ちを引き継ぐ置き換え）は、追記の合図だけを配り、`choice_wait_dropped` は知らせない。知らせると、次の台本が待つ選択肢まで済みになる。`last_tick` が無い時は何も補わない（再生機を作り直した後だけで、古いトークの終わりはもう知らせてある）。続きでないトークの `Armed` の閉じ方は変えない。
- 渡して閉じる時は、古いトークの `TalkDone` を送らない。送っても配送係が古い番号として捨てるだけで、周ごとに `info` の記録（`talk_done_stale`）が残る。
- `hand_over_seam` は `talk_continues` だけを知らせる。選択待ちを残す知らせ（`choice_wait_kept`）は出さない。文字の層は `talk_continues` から継ぎ目の印を立てる（「TextSeam」）。
- `talk_continues` は、主のトークの受け口の複製にだけ配る。`StrictTap` と `ScopeGate` は、選択待ちの知らせと同じく内側の受け口へそのまま渡す。パラレルの流れは、選択肢の引き継ぎ（`close_main_keeping_choices`）と同じく残り、流れの受け口へは知らせない。
- ほかの開始が先に来た時は、控えが合わないので、ふつうの開始（次の刻み）になる。門が続きの開始を持った時は、控えが残るので、放した時にすぐ始まる。待った長さのうち、控えた後に刻みが進んだ分も起点に足す。
- `None` が返った時（今のトークが `of` でない・もう終わっている）は、今のトークをふつうに閉じ、`seam_handover_missing` を `debug!` に残して、既定の状態で始める。開始は止めない。先例は `choice_wait_already_ended` である。
- `TalkDriver::on_start` は `meta.seam` の `state` を `compile_reads`（strict なら `compile_strict`）へ渡し、組んだ結果の `seam` を自分に控える。
- 続きの開始は、ふつうの開始の道（`TalkHold::admit` → `play`）を通る。受け口は複製し直し、`begin_talk` で続きの番号・出どころ・`meta` を受ける。
- 交代モードの門（`areka-session` の `Board::admit`）は、表示中のゴーストの置き換えの開始を通す。続きは `Replacing` で、話しているゴーストは表示中なので通る（机上）。門が持った時は、ふつうの持たれた開始と同じに扱う。実装の時に、門が続きを持つ場面が無いことをテストで確かめる。

### areka-emo-text

#### TextSeam

| Field | Detail |
|-------|--------|
| Intent | 「このトークは続く」の知らせを受けて継ぎ目の印を立て、次の追記でタグの前の選択肢を済みにせず、開いているアンカーの印を下ろさない |
| Requirements | 2.4, 2.5, 2.6 |

```rust
// sink.rs
pub enum TextMsg { /* 今の種類 */
    /// このトークは終わらずに、次の追記の台本が続きを再生する（`CueSink::talk_continues` の写し）。
    TalkContinues,
}
impl CueSink for EmoTextSink {
    /// 合図を送った複製なら `TalkContinues` を送り、落ちる時の `TalkEnded` を送らない。流れ用の複製は何もしない。
    fn talk_continues(&mut self);
}

// actor_seam.rs（actor の子）
/// 継ぎ目の印。
pub(super) enum SeamMark {
    /// 立っていない。
    None,
    /// 「続く」の知らせを受けた（次の先渡しを待つ）。
    Told,
    /// 続きの追記の先渡しを受けた（追記の始まりの合図を待つ）。
    Previewed,
}
impl TextLayerRuntime {
    /// 「続く」の知らせ: 印を立て、トークの作業の入れ物を戻す（`release_talk`）。選択待ちは閉じない。
    pub(super) fn note_talk_continues(&mut self);
    /// 次の先渡し: 追記の台本なら印を `Previewed` に進めて真を返す。追記でなければ印を下ろして偽を返す。
    pub(super) fn seam_previewed(&mut self, append: bool) -> bool;
    /// 追記の始まり: 印が `Previewed` なら下ろして真を返す。
    pub(super) fn take_seam(&mut self) -> bool;
}
```

**選択肢（タグの前の選択肢が継ぎ目の後も選べる）**

- 今の作りでは、区切りのトークは選択待ちに入らないので、文字の層の待ちは `Closed` である。そのまま続きの先渡しを受けると、`next_talk_choice_wait` が全部の選択肢を済みにする。
- 足す決まり: 先渡しを当てる所（`actor_held.rs` の `Held::Upcoming`）が `seam_previewed` の答えを `next_talk_choice_wait` へ渡す。継ぎ目の続きで待ちが `Closed` なら、`Closed` のまま何も済みにしない。
- 待ちがもう始まっている時（区切りのトークが、選択待ちへの追記だった時。`Open`・`Kept`・`Appending`・`Spent`）は、`note_talk_continues` が今の `note_choice_wait_kept` と同じ移りをし、続きの先渡しは今の追記の腕（`Appending`）を通る。
- 最後の続きが選択待ちに入ると、今の `ChoiceWaitBegan` で `Open` になる。タグの前の選択肢は、済みになっていないので、当たり行の写しに残り、押せる。通し番号（場所ごとの列の添字）は、追記で字が切られない限り変わらない。区切りの合図は前の字の後に在るので、継ぎ目で切られる字は無い（机上）。
- 待ちに入る前の押下は、じかに書いた台本と同じく、今のとおり捨てる（`Closed` の腕。押し直せるまま残る）。
- `\c` と台本の頭（`ClearAll`）が選択肢を済みにする今の決まりは、続きの中でも同じに効く。

**アンカー（1 つの範囲・1 つの ID のまま続く）**

- `begin_append` が `take_seam` の答えを `apply_append` へ渡し、`start_append` は、真の時だけ `anchor_end` を呼ばない。字を切る・境目を置く・並びをそろえる働きは変えない。
- 続きの字は、開いている範囲を今のとおり伸ばす（`extend_open_anchor`）。範囲の通し番号・ID・Reference は開いた時のままで、題（`OnAnchorSelectEx` の Reference0）は継ぎ目の前後の字をつないだ物になる。
- 継ぎ目の印が無い追記（`\C`）は、今のとおり印を下ろす。

**印の寿命**

- 続きが始まる前に閉じられた時は、先渡しが来ない。補った追記の合図の後に `choice_wait_dropped` と `TalkEnded` が届くので、どちらでも印を下ろし、選択待ちを閉じて選択肢を済みにする。待ちが次の追記へ引き継がれている時（`Kept`・`Spent { carried: true }`）に届いた `TalkEnded` では、印だけを下ろし、今のとおり待ちを閉じない（`note_choice_wait_dropped` は、待ちが `Closed` でも印が立っていれば閉じる）。
- 印は「続く」の知らせで立ち、次の先渡しが必ず読む。追記でない先渡しはその場で下ろす。追記の先渡しは `Previewed` に進め、その追記の始まりの合図で下ろす。`ClearAll` でも下ろす。
- 知らせの順は、今の `TalkEnded` と同じである: 古いトークの合図 → 「続く」 → 続きの先渡し → 続きの合図（同じ口の FIFO）。
- 空回しの写し（先読み）は、印を読まない。持ち主は `TextLayerRuntime` である。

**Implementation Notes**

- 「続く」の知らせでも `release_talk` を呼ぶ。呼ばないと、くり返しの間、トークの作業の入れ物が最後の続きまで戻らない（4.4）。今の追記でも、前のトークの `TalkEnded` → 追記の先渡しの順で同じ事が起きている。
- `range-choice-tag` など、選択肢の列を触るほかの spec が入っていれば、済みにする口が増えていないかを着手の時に確かめる。

### areka-ghost

#### EmbedSink

| Field | Detail |
|-------|--------|
| Intent | `embed`・`embedrestart` の合図を、解く取っ手つきの知らせにして kanade へ送る |
| Requirements | 1.1, 1.3, 1.4, 6.2, 6.4, 7.7 |

```rust
pub struct ScriptEmbedCueSink { /* kanade, talk: Option<(TalkId, ScriptOrigin)>, line: Option<ReleaseLine> */ }
```

- `ScriptRaiseCueSink` と同じ骨組みにする。`Clone` を持たず、`begin_talk` で番号と出どころを、`bind_release_line` で送り口を受ける。
- 拾うのは、運搬名が `is_embed` の合図だけである。引数の列は検査も加工もせずに、そのまま送る。名前の検査は kanade の 1 か所で行う。
- `level` は、出どころが外部扱いなら `External`、そうでなければ `Local`（`\![raise]` と同じ式。`click-wait-tag` が関数に出した物を使う）。
- 番号を受けていない・送り口が無い・kanade が止まっている時は、`warn!` を残し、取っ手が作れていればその場で解く。区切りを待ちのまま残さない。
- パラレルの流れの受け手の列には登録しない（流れの中の `\![embed]` は合図にならない）。

### areka-kanade

#### EmbedShell

```rust
// msg.rs
pub struct ScriptEmbed {
    pub talk_id: TalkId,
    pub level: SecurityLevel,
    /// タグの引数の列（先頭がイベント名）。
    pub tokens: Vec<String>,
    pub release: ReleaseHandle,
}
KanadeMsg::ScriptEmbed(ScriptEmbed)
EventId::ScriptEmbed(String, SecurityLevel)
KanadeConfig { /* 今の欄 */ pub read_embed: fn(&str) -> Option<usize> }   // 既定は常に None

// actor_embed.rs
pub(crate) struct EmbedDone { talk_id: TalkId, release: ReleaseHandle, since: Instant }
pub(crate) fn input_of(embed: ScriptEmbed) -> (Input, EmbedDone);
/// 往復が済んだ後（送らなかった時も）に呼ぶ。今のトークがまだ `talk_id` なら、今の時刻で区切りを解く。
pub(crate) fn finish(done: EmbedDone, state: &State);
```

- `RequestOrigin::of_event` の腕: `EventId::ScriptEmbed(_, level)` → 送り手は areka、出どころは `ScriptOrigin::EMBED.lowered_by(level)`。線には `SenderType: internal,embed` と `SecurityLevel` が載る（6.1・6.2）。版ごとの書き方は `areka-shiori-client` のままである（6.3）。
- 返事の名札は `SCRIPT_EMBED_ORIGIN`（`"ScriptEmbed"`）。`\![raise]` の名札と分けるので、`\![raise]` の空の返事の腕と置き換えの決まりは変わらない（9.4）。
- `refuse_unless_allowed` は `ScriptRaise` と同じ腕に入れ、`validate_notify` だけで決める。許可したイベントの表と `On` の接頭は見ない（1.2）。
- `finish` は `drive_translating` の後に 1 回呼ぶ。`click-wait-tag` の `AfterTrip`（`actor_replies.rs`）に 1 種を足す形にする。先例の `actor_move_complete::finish` と違い、条件つきで解く。「続きを始めた時は解かない」をテストの名前で固定する。
- `finish` は、知らせを受けてからの時間と、区切りを解いたかを、番号つきで `script_embed_settled` に残す。返事の扱いの結果は EmbedJudge の記録（`continued`・`no_reply`・`failed`・`refused`）が同じ番号で残す（9.2）。

#### EmbedJudge

| Field | Detail |
|-------|--------|
| Intent | 区切りの知らせを受けて送るかを決め、返事を受けて続きを始める |
| Requirements | 1.1, 1.6, 2.2, 2.3, 2.6, 2.8, 2.9, 3.5, 3.6, 4.1–4.5, 5.3, 5.4, 5.6, 6.4–6.6, 7.1–7.4, 9.1, 9.2 |

```rust
// schedule/embed.rs
pub(crate) const SCRIPT_EMBED_ORIGIN: &str = "ScriptEmbed";
/// 往復の間だけ在る控え（送る直前に置き、返事で必ず取り出す）。
pub(crate) struct EmbedHold { talk_id: TalkId, rest: String }

pub(super) fn on_script_embed(state: State, embed: ScriptEmbedInput, config: &KanadeConfig) -> (State, Vec<Action>);
pub(super) fn on_reply(state: State, outcome: ShioriOutcome) -> (State, Vec<Action>);
```

**`on_script_embed` の判断**（上から順に）

| 条件 | する事 | 記録 |
|---|---|---|
| 定常でない、終了・切り替えの控えが在る（`drop_reason`） | 何も返さない。後ろは捨てる（殻が区切りを解く） | warn `script_embed_refused`（`reason`） |
| 今のトークの番号が違う | 何も返さない | debug `script_embed_refused`（`reason = replaced`） |
| このトークの中断を受け入れた後 | 何も返さない | debug `script_embed_refused`（`reason = user_break`） |
| イベント名が無い・空・空白だけ、または名前か Reference が `validate_notify` を破る | イベントを送らず、後ろだけを続きにする | warn `script_embed_invalid`（引数の列・検査の種類・出どころ） |
| ほか | `EmbedHold` を置き、GET を 1 つ返す | debug `script_embed_sent`（名前・Reference の数・`sender_type`・`security_level`・番号） |

- 後ろの台本は、`ShownTalk`（番号が同じ時）の最終の台本を `(config.read_embed)` の位置で切って作る。位置が返らない時（構造上は起きない）は、`script_embed_split_missing` を `error!` に残し、後ろを空として扱う。
- 断る条件には、`click-wait-tag` の 3 つ（切れ目の見張りが決まっていない・交代モードの譲り・中断の後）を、あちらと同じ関数から足す。
- 起動の挨拶のトークは定常で再生されているので、断らない（7.4。`\![raise]` と同じ判断）。

**`on_reply` の扱い**

| 返事 | 続きの台本 | 記録 |
|---|---|---|
| `Value` で空でない | 返事 ＋ 後ろ。安全度は返事の `SecurityLevel` で下げる | debug `script_embed_continued` |
| `Value` で空、`NoContent` | 後ろ | debug `script_embed_no_reply` |
| `Failed`（時間切れを含む） | 後ろ | warn `script_embed_failed`（名前・理由） |

- `route` は、名札が `SCRIPT_EMBED_ORIGIN` で `State::embed` が在る返事を、ほかの返事の腕より先に `on_reply` へ渡す。失敗を終了系列へ進める判定（`on_shiori_reply`）を通らない（3.6）。SHIORI が本当に落ちていれば、別に届く死活の報告が今のとおり終了系列へ進める。
- 控えの番号が今のトークと違う時（構造上は起きない）は、返事と後ろを捨てて `script_embed_refused`（`replaced`）を残す（5.3）。
- 続きの台本が空なら、何も返さない（殻が区切りを解き、トークがそこで終わる）。
- 空でなければ `start_talk` で新しい番号を取り、次を付けた `Action::StartTalk` を 1 つ返す。
  - `origin`・`sender`・`strict`・元のイベント: 区切りのトークの控え（`ShownTalk`）から写す。`origin` は返事のレベルで `lowered_by` する。下がった時は `script_security_lowered`（`by = response`）を残す。
  - `meta.seam = SeamCarry { of: 区切りのトーク, state: 既定 }`、`meta.follows_up = true`。`follows_up` はここで立てる。`click-wait-tag` の `stamp`（続きの応答を待つ印を置き、次の応答で取り出す）は通らない。`\![embed]` の返事は「台詞の応答」として扱わず、`on_reply` がじかに開始を作るからである。
  - `kind = Replacing`。
- `translate::before` は、控えた元のイベントが `EventId::ScriptEmbed` の返事を「台詞の応答」として読まない（台詞を `None` にする）。翻訳の預け・出どころの付け替え・元のイベントの付け替えの 3 つが、この 1 つの判定で外れる（2.9）。
- 続きを始めた `step` の中で `carry_notes`（SeamNotes）を呼ぶ。

#### SeamNotes

kanade の `State` には、トークの番号を持つ控えが在る。続きが N を置き換えた時に「N が置き換えられた」と読まれると、N の終わりが外へ見える。そこで、N を指す控えを N+1 へ付け替える。

| 控え | 今の読み（N が置き換わると） | 付け替え |
|---|---|---|
| `completes.playing`（`Tag` つきの post の完了） | 中断として完了を知らせる | N+1 が N の続きなら、控えを N+1 に付け直す（`post_settle::settle_playing`） |
| `talk_record.boot`（起動の台詞の見張り） | 起動の台詞が終わったと知らせる | 番号を N+1 にする |
| `talk_gap` の印の台詞 | 印の台詞が終わったと読む | 番号を N+1 にする |
| `user_break_talk` | 捨てる | 付け替えない（N の中断を受け入れた後は、続きを始めない） |
| `choice`（選択肢の待ちの帳簿） | `choice_left` へ移して捨てる | 区切りのトークが選択待ちに入っていない時（ふつうの場合）は帳簿が無いので、何もしない。残っている選択肢は再生の側が渡し、最後の続きが選択待ちに入った知らせで、今のとおり帳簿を作る。帳簿が在る時（区切りのトークが、選択待ちへの追記だった時）は、`choice_carry::settle` が続きへ移す（`since` を変えず、`reached` は偽）。今の `settle` は台本が `\C` で始まる時だけ移すので、`meta.seam` の在る開始も移すように広げる。続きの中の選択肢の ID と待ち時間の指定は、台本の頭に `\C` を補って `read_append` で読み、読めない時（`\-` で終わる台本）は続きの ID を足さずに移す。候補には、まだ無い ID だけを足す。`read_append` はタグの後ろの、まだ出ていない選択肢の ID も読むので、重ねて足すと、くり返しの周ごとに候補が増える（4.4）。広げないと、まだ出ている選択肢の押下が「待ちが無い」と断られる |
| `shown`・`spoken` | 新しいトークで置き換える | 今のまま。続きの台本が最終の台本になる |
| `Follow`（`click-wait-tag`） | — | `from` は続きの列の最初のトーク、`to` は N+1。次の続きでは `from` を変えずに `to` だけ進め、段を `Asked` に戻す（戻さないと、2 つ目以降の続きで出口の規則 3 が働かない） |

```rust
/// N を指す控えを続き `to` へ付け替え、`Follow` を置く。
pub(super) fn carry_notes(state: &mut State, from: TalkId, to: TalkId);
```

- `user_break::names_current` は「押された番号が `follow.from` 以上 `follow.to` 未満」を今のトークとみなす。くり返しでは、UI が知っている番号が 2 つ以上古いことがある。選択肢の待ちの引き継ぎ（`ledger.since`）と同じ式である。
- 実装の時に `State` の欄を数え直し、トークの番号を持つ欄が増えていれば表に足す。確かめは「区切りを挟んでも、どの通知も最後の続きの終わりに 1 回だけ出る」テストで行う。
- `sakura-time-critical` の区間の控え（`head`）は、同じ関数で付け替える。本 spec とあちらのうち、後に実装する側が足す。

### areka-runtime

#### SeamAwareSinks

落ちる時か終わりに何かを送る受け口は、次の 6 つである（`f464854` の `impl Drop` と `CueSink` の実装を全部見た）。表の最後の 1 行は、`talk-fast-forward` が足す受け口である。ほかの受け口は、番号と出どころを `begin_talk` で受け直すだけで、境界を知らせない。

| 受け口 | 今、落ちる時に送る物 | 継ぎ目での動き | 変える所 |
|---|---|---|---|
| `NoUserBreakCueSink`（`user_break_cue.rs`） | `TalkEnded`（始まりは最初の合図で `TalkStarted`） | 続きへ替わる複製は終わりを送らない。`meta.seam` の在る複製は始まりを送らずに「始まっている」にする。旗は UI の側に在るので、区間は継ぎ目をまたいで続く | `talk_continues`・`begin_talk` |
| `OtherGhostCueSink`（`other_ghost_cue.rs`） | `Ended`（喋った台本つき。始まりは `Began`） | 同じ 2 点。他のゴーストへの「喋り始めた」は最初のトークで 1 回、「喋り終えた」は最後の続きで 1 回になる。付く台本は、最後の続きの台本である | `talk_continues`・`begin_talk` |
| `BalloonLifecycleSink`（`talk_lifecycle.rs`） | `TalkEnded`（時刻つき） | 続きへ替わる複製は `TalkEnded` を送らない。N+1 の最初の合図では、今のとおり `TalkAppended` を送る | `talk_continues` |
| `EmoTextSink`（`areka-emo-text` の `sink.rs`） | `TextMsg::TalkEnded`（選択待ちを閉じ、作業の入れ物を戻す） | 続きへ替わる複製は `TalkEnded` を送らず、知らせを受けた時に `TextMsg::TalkContinues` を送る（「TextSeam」）。選択待ちは閉じず、作業の入れ物は戻す | `talk_continues` |
| `SerikoSink`（`areka-seriko` の `actor_sink.rs`） | `SerikoMsg::TalkEnded`（受け箱のトークの列の容量を返すだけ。絵にも外への知らせにも効かない） | 今のまま送る。止めると、くり返しの間、受け箱の容量が最後の続きまで返らない（4.4） | なし |
| `MoveCueSink`（`move_cue.rs`） | `ParallelEnded`（パラレルの流れ用の複製だけ） | 主のトークの複製は何も送らない。流れは継ぎ目で残り、`talk_continues` を受けない。`talk-fast-forward` のコードが在れば、続きの複製が最初の合図で窓の変化の引き継ぎを送る（あちらの J6） | なし（`talk-fast-forward` が在れば `begin_talk`・`emit`） |
| `AgainHoldSink`（`again_hold.rs`・`talk-fast-forward` のコードが在るときだけ） | 絵を止めている印に「中断」を書く | 続きへ替わる複製は書かない。続きの複製は番号を引き継ぐ（あちらの J7） | `talk_continues`・`begin_talk` |

- `BalloonLifecycleSink` が `TalkEnded` を送ると、判断の側が「占有の終わり（区切りに着いた時刻）＋待ち時間」で寿命を数え、返事が待ち時間より遅い時に、続きの最初の合図より前にバルーンを閉じる（判断の式は読んでいない。机上）。待ち時間の指定（`\![set,balloontimeout]`）は `TalkAppended` で引き継がれる（`balloon_visibility_decision.rs:117-121`）。中断の掛け金は `click-wait-tag` の `FollowsUp` が保つ。
- 続きが無くて取っ手で解いた時は、`talk_continues` は呼ばれない。今の `resolve_release` が起点を置き直し、`origin_set` で占有の終わりが待った長さだけ後ろへずれる（`\![move,--event=]` と同じ）。寿命は、解いた時刻から数える。6 つとも、今のとおり終わりを送る。
- 受け口を包む `StrictTap`・`ScopeGate` は、`talk_continues` を内側へ渡すだけである。
- 討議の決めは「`EmoTextSink` と `SerikoSink` の終わりの知らせも `talk_continues` で止める」だった。`EmoTextSink` は上のとおり止めて「続く」に替える。`SerikoSink` は、知らせの中身が容量の返却だけなので止めない。止める形にしたい時は、`actor_sink.rs` に `talk_continues` の腕を 1 つ足せば済む。

#### LedgerRows

| 名前 | 選別子 | 担当 | 見本の引数 |
|---|---|---|---|
| `embed` | なし | `ScriptEmbed`（新しい担当。runtime の外の受け口） | `OnAreka`, `a` |
| `embedrestart` | なし | `ScriptEmbed` | `OnAreka` |

- `check_script` の `diagnose` は台本の全体を命令の順に診るので、表に行が在れば `\![embed]` を知っている命令と答え、後ろを台本に書かれたとおり（返事が無い場合）に診る（8.1）。`check_script_judge.rs` は変えない。
- 影響の段の表（`impact_table.rs:298-299`）には 2 語とも行が在る。変えない。

## ほかの spec とのつなぎ方

| 相手 | 決め | 誰が足すか |
|---|---|---|
| `click-wait-tag`（設計とタスクは承認済み・未実装） | **本 spec の前提**。続きの 1 本の土台（`follows_up`・`Follow`・`FollowBegan`・出口の規則 3・`FollowsUp`・`actor_replies.rs`）を使う。あちらの約束を 4 点変える（下の「`click-wait-tag` の約束を変える 4 点」） | あちらが先に実装する。4 点は本 spec が実装し、あちらの持ち主へ申し送る |
| `sakura-time-directives`（設計済み・未実装） | 「台本 1 本の終わりまで」の効果（瞬間表示の区間・1 字の間隔）は、継ぎ目で引き継ぐ（作者の台本は 1 本である）。`SeamState` に `pace`（区間の入切と 1 字の間隔）を足し、`scan` は `Pace` をその値から始め、「知らせた状態」は「切」から始める。文字の層は追記で印を下ろすが、最初の合図の前に知らせ `\_q`（`1`）がもう 1 度出るので、印が立ち直る。あちらの要件 3.1・3.2（次の 1 本へ持ち越さない）は、作者が書いた別の台本の話として残る | 後に実装する側 |
| `sakura-time-critical`（設計済み・未実装） | `\t` の区間は継ぎ目で続く。区間の控えを `carry_notes` で付け替える | 後に実装する側 |
| `talk-fast-forward`（設計とタスクは承認済み・未実装） | あちらの設計の「`\![embed]` の継ぎ目」の J1〜J8 のとおりにする。要点は次のとおり。進める操作は区切りを解かず、返事を待つ。「進める」と「出し直し」の印は続きへ移し、越える `\![embed]` は 1 つまでにする。移す場所は `SeamState` でなく、`Playback` の控え（起点・歯止めの答え・`picked` と同じ所）である。`\![embed]` は 1 本の先頭を終える。`SeamState` に足すのは、出し直しの 1 本かを表す `replay` だけである。区切りの型は `WaitForRelease` のままで、欄を足さない。既読スキップモードの間も歯止めが効く | 後に実装する側が全部（本 spec が後なら 9） |
| `talk-flow-tags`（設計済み） | `\_s` の組・`\_n`・`\![set,autoscroll,disable]` は継ぎ目で引き継ぐ。`SeamState` に `speakers` を足す。形とテストは、あちらの `design.md` の「相手の文書へ足す文」のとおり。`\__w` の基準の時刻だけは、続きのトークの始まりで振り出しに戻る。§8 に正典と違う点として書く | 引き継ぎは後に実装する側。`\__w` の文書は本 spec |
| `backlog-canon-store`（設計済み） | 続きは、元の 1 本と同じ項目に貯め、`\__v` の区間も持ち越す。あちらの受け口が `talk_continues` で書きかけの状態を預け、続きの `meta.seam` の `of` で引き取る。`SeamState` に欄は足さない。形と例は、あちらの `design.md` の「ほかの spec との順」のとおり | 後に実装する側 |
| `balloon-image-layer`（設計済み） | 続きをすぐ始める道でも、`start_main` で画像の支度を頼む。`is_ready` が偽なら、起点を押さず `advance_to_last_tick` も呼ばずに、次の刻みへ回す。あちらの `design.md` の「ほかの設計との合わせ方」のとおり | 後に実装する側 |
| `sstp-receive`（設計とタスクは承認済み・未実装） | 続きの台詞へ、元の台詞の種類の語を `notranslate` を除いて写す。返事でレベルが下がっても、語は変えない。形は、あちらの `design.md` のこの spec へ足す文のとおり | 後に実装する側 |
| `anim-script-control`・`sound-canon-tags` | `holds_for_release` の命令（後ろを組んで待つ）とは別の道である。区切りの型は共有するが、条件の関数は共有しない | — |
| `balloon-break-position`（着地済み） | 区切りの命令は合図を作るので、今の式のまま中断位置が付く。続きのトークの位置は、つないだ台本が基準になる | — |
| `ukadoc-catalog-refresh` | 網羅台帳に `\![embedrestart]` の行は無い。足すのはあちらの持ち場である | — |

### `click-wait-tag` の約束を変える 4 点

あちらの文書は、このウェーブでは変えない。本 spec の実装のタスクで変え、あちらの持ち主へ申し送る。`\![play,next]` の動きは、どれでも変わらない。

| # | あちらの約束（`click-wait-tag/design.md`） | 本 spec での形 | `\![play,next]` への効き |
|---|---|---|---|
| 1 | `names_current` は「押された番号が `follow.from` と同じで、今のトークが `follow.to`」を今のトークとみなす | 「押された番号 n が `from <= n < to` で、今のトークが `to`」に広げる。くり返しでは、UI が知っている番号が 2 つ以上古いことがある | `from` と `to` が隣り合うので、同じ結果 |
| 2 | `Follow` は 1 回きりで、段は `Asked → Began → Stopped` と進む | `\![embed]` の続きの列では `Follow` を使い回す。続きを始めるたびに、`from` を変えずに `to` を進め、段を `Asked` に戻す。出口の規則 3 は、2 つ目以降の続きでも「`FollowBegan` より前」に働く | 続きは 1 本なので、戻す場面が無い |
| 3 | `follows_up` は `stamp` が立てる（続きの応答を待つ印を置き、次の応答で取り出す） | `\![embed]` の続きでは、`schedule/embed.rs` の `on_reply` がじかに立てる。あちらの Revalidation Triggers の「`follows_up` を立てる条件が変わるとき」に当たるので、あちらが挙げる `talk-linked-voice`・`talk-fast-forward` へも伝える | `stamp` の道は変えない |
| 4 | 続きの頭の印 `WaitMark::FollowUp` は先頭に差し込む。追記の台本（頭が `\C`）では 2 番目 | 追記かどうかを台本の頭の `\C` でなく、組んだ列の頭が追記の合図かで見る。`meta.seam` の続きは `\C` を書かないが、組み立てが追記の合図を置くので、印は 2 番目になる。strict の位置の控えも同じだけずらす | 台本が `\C` で始まる時と同じ答え |

## Error Handling

- 失敗の道は全部、記録を 1 件以上残して、トークを「続ける」か「終える」に進める。ダイアログは出さない（7.7）。
- 区切りが待ちのまま残る道は、次の 3 つでふさぐ: ⑴ 受け口が送れない時は、受け口が解く。⑵ kanade が続きを始めない時は、`finish` が解く。⑶ kanade が止まった時は、dispatcher の停止がトークを閉じる。
- SHIORI の往復の上限（既定 60 秒）で切れた時は、`Failed` として後ろを続ける。上限を別に持たない（3.7）。

| 記録 | 段 | 出す所 |
|---|---|---|
| `script_embed_sent` | debug | EmbedJudge |
| `script_embed_continued`・`script_embed_no_reply` | debug | EmbedJudge |
| `script_embed_failed`・`script_embed_invalid` | warn | EmbedJudge |
| `script_embed_refused`（`reason`） | warn（送れない場面）か debug（置き換え・中断の後） | EmbedJudge |
| `script_embed_settled`（結果・待った時間） | debug | EmbedShell |
| `script_embed_no_talk`・`script_embed_kanade_gone` | warn | EmbedSink |
| `seam_handover_missing` | debug | dispatcher |
| `seam_start_deferred`（歯止めで次の刻みへ回した） | debug | `playback.rs` |

周ごとに出る記録（送った・続けた・返事なし・片づいた・次の刻みへ回した）は、どれも `debug` にする。くり返しは 1 秒 20 周まで回るので、`info` にすると記録のファイルが増え続ける（`logging.md` は `info` を「重要な状態変化」、`debug` を「コマンド実行、状態変更」としている）。失敗・読めない形・送れない場面は、周ごとには出ないので `warn` のままにする。ただし、失敗が続くくり返しでは `warn` が周ごとに出る。これは作者が直すべき状態なので、抑えない。

## Testing Strategy

実時間に頼るテストは作らない。時刻は手で刻み、SHIORI は見本の関数で返す。

### Unit Tests

- **`embed_tests.rs`**: 区切りの位置の表（先頭・末尾・2 つ以上・`\e` の後ろ・パラレルの区間の中・パラレルの 1 本・`embedrestart`・大文字）。`read_embed` の位置と、`scan` が止まった位置が、表の全部の台本で同じになる（1.7, 2.1, 7.5）。
- **`compile_embed_tests.rs`**: ⑴ 切った台本の合図の列（最後が `embed` の合図と `WaitForRelease`、後ろの合図が無い。選択肢が在る時と選択待ちへの追記の時だけ、その後ろに選択待ちの区切りが在る）。⑵ `seam` の中身（スコープ・アンカーが開いたままか・待ち時間の指定。追記が引き継いだ指定も入る）。区切りで開いたままのアンカーに、閉じの合図も警告も出ない。⑶ 続きの頭（追記の合図・`ClearAll` なし・スコープ・開きの合図を出し直さない・続きの中の `\_a` が閉じの合図になる・`\C` で始まる返事・`\e` だけの続きが追記の合図 1 つになる）。⑷ 返事の `\e` で後ろが組まれない。⑸ 区切りを含まない台本の `CompiledTalk` が、変更の前の期待と同じ（1.4, 1.5, 2.4–2.7, 3.1, 9.3）。
- **`schedule/embed_tests.rs`**: `on_script_embed` の判断の表の全部の行。`on_reply` の 3 つの行。続きの `StartTalk` の中身（台本の順・`origin`・`seam`・`follows_up`・翻訳の行動が無い）。外から来た台本と、返事が安全度を下げた時の `origin`。`SenderType` と `SecurityLevel` の線の値（1.1–1.3, 2.2, 2.3, 2.9, 3.6, 5.3, 6.1–6.6, 7.1–7.4, 9.1）。
- **`schedule/embed_loop_tests.rs`**: 返事が `\![embed,OnX]` だけのくり返しを 1,000 周回し、`State` の控えの数と台本の長さが 1 周目と同じである。選択待ちへの追記 `\C\![embed,OnX]\q[C,OnC]` から始めるくり返しでも、帳簿の候補の数が増えない。周の間に入れた中断（2 つ以上古い番号を含む）・終了・切り替え・ほかのイベントの返事が、次の 1 周までにくり返しを止める。3 周目の続きでも、`FollowBegan` より前に読まれた終了が続きを止める（`Follow` の段を戻す決めの確かめ）（4.3–4.5, 5.1, 5.2, 5.4）。
- **`playback_seam_tests.rs`**（時刻は手で刻む。先に書いて、失敗するのを見る）: ⑴ 遅れとずれ: `\w2\![embed,OnX]` と `\_w[120]\![embed,OnX]` の周を N 周つなぎ、刻みの時刻を格子から揺らし（50.4・100.1・150.3 ミリ秒のように、前の周より早い時と遅い時を混ぜる）、刻みを足さなくても続きの最初の合図が開始の中で配られること、N 周目の合図の時刻が、じかに 1 本に書いた台本の時刻と同じであること（周ごとに遅れが積もらない）。⑵ 歯止め: 時刻が進まない周（`\![embed,OnX]` だけ）の続きは、開始の中では 1 つも合図を配らず、次の刻みで始まること。返事を待つ間に刻みが進んでいれば、すぐ始まること。1 つの刻みで始まる周は 1 つまでで、区切りに着いた回数が刻みの数を越えないこと（`\_w[30]` の周でも）。閉じる指示は、次の刻みより前に効くこと。⑶ 続きでない開始と、控えの合わない開始は、今のとおり次の刻みで始まること。⑷ 次の刻みへ回した続きを始まる前に閉じると、受け口が追記の合図 1 つと `choice_wait_dropped` を受けてから落ちること。`\C` の台本が選択待ちを引き継ぐ置き換えでは、`choice_wait_dropped` が届かないこと。続きでないトークでは何も配らないこと。⑸ 選択待ちへの追記の途中で押した選択肢が、区切りをまたいで最後の続きの区切りで使われること（2.5, 2.8, 3.4, 3.5, 4.5）。
- **`actor_seam_tests.rs`（文字の層）**（先に書いて、失敗するのを見る）: ⑴ 選択肢を出したトークが「続く」を知らせ、追記の先渡しと合図が届いた後も、その選択肢が済みにならず、当たり行の写しに残る。その後の `ChoiceWaitBegan` で押せて、押した選択肢の通し番号が出した時と同じである。⑵ 「続く」の無い追記（`\C`）と、追記でない次のトークは、今のとおり済みにする。⑶ アンカーを開いたまま「続く」→ 追記 → 字 → 閉じ、で範囲が 1 つ・ID が 1 つ・題が継ぎ目の前後の字をつないだ物になる。⑷ 「続く」の無い追記は、今のとおり印を下ろす。⑸ 「続く」の後に `TalkEnded` が届かなくても、作業の入れ物が戻る。⑹ `EmoTextSink` が `talk_continues` の後に落ちても `TalkEnded` を送らない（`sink_talk_end_tests.rs`）（2.4–2.6）。
- **`script_embed_sink_tests.rs`**: 引数の列をそのまま送る。番号を受ける前・kanade が止まった後は、記録して区切りを解く（1.3, 7.7）。

### Integration Tests

- **`dispatcher`・`drive`・`playback`**: 区切りで止まったトークを続きが置き換える時、`SeamState` と残っている選択肢が渡る。古いトークがもう居ない時は、既定の状態で始まる。古いトークの完了が kanade へ届かない。`talk_continues` が `StrictTap` と `ScopeGate` を通って内側の受け口へ届く（2.5, 2.8）。
- **`script_embed_e2e_test.rs`**（`\![raise]` の e2e と同じ組み立て。刻み役は止め、手で刻む）: 返事あり・204・空の 200・失敗・時間切れ、2 つ以上の `\![embed]`、入れ子、`\![embedrestart]`、返事の `\e`。合図の順（前の字 → 返事の字 → 後ろの字）と、`TalkDone` が最後に 1 回だけ届くこと。続きの最初の合図が、刻みを足さずに届くこと。待ちの無いくり返しでは、SHIORI の往復の数が刻みの数を越えないこと、停止の指示が次の刻みまでに効くこと。1,000 周のくり返しの後に、dispatcher が持つトークが 1 つ・再生機が 1 つ・受け口の複製が 1 組で、1 周目と同じであること（9.5, 4.4）。
- **選択肢とアンカーの端から端まで**（SHIORI へ届く所は `script_embed_e2e_test.rs`、文字の層の当たり行・範囲・題は `areka-runtime` の `same_script_everywhere_tests.rs`。`areka-ghost` は文字の層を引かないので、2 つに分ける。先に書いて、失敗するのを見る）: ⑴ `\q[A,OnA]\![embed,OnX]\q[B,OnB]`（返事は字だけ）で、最後の続きの終わりに選択待ちへ入り、A を選ぶと `OnA`、B を選ぶと `OnB` が SHIORI へ届く。文字の層の当たり行に A と B の両方が在る。⑵ `\_a[ID]あ\![embed,OnX]い\_a`（返事は「う」）で、文字の層のアンカーの範囲が 1 つで、題が「あうい」、押すと ID が 1 つだけ届く。⑶ 返事なし・失敗の時も、同じ 2 つが成り立つ。⑷ `\q[A,OnA]\q[B,OnB]\![embed,OnX]` で後ろが空・返事なしの時も選択待ちに入り、どちらも選べる。⑸ 選択待ちへの追記が `\![embed]` を含む時、継ぎ目の後も前の選択肢が選べる（2.5, 2.6）。
- **`same_script_everywhere_tests.rs`（`areka-runtime`）**: 継ぎ目の前後で、文字の層の字が消えず、位置が変わらない。`\f[bold,1]` と `\1` が継ぎ目の後ろの字に効く。1,000 周のくり返しの後に、文字の層の項目の数・選択肢の列の長さ・持っている列（`held`）・先渡しの控えが 1 周目と同じである（4.4）。`nouserbreakmode` の旗が継ぎ目で下りない。他のゴーストへの知らせが 1 回ずつになる。`あ\![embed,OnX]\e` に 204 が返った時と、次の刻みへ回した続きを始まる前に止めた時に、寿命の計測が 1 回だけ始まる。寿命の受け口が継ぎ目で `TalkEnded` を送らず、待ち時間より長く待った後でも寿命の計測が立たない（2.4, 2.5, 2.8, 3.3）。
- **`post_settle`・`talk_record`・`talk_gap` のテスト**: `Tag` つきの post・起動の台詞・印の台詞が区切りを挟んでも、完了の知らせが最後の続きの終わりに 1 回だけ出る（2.8）。
- **`consumer_ledger_agreement_tests.rs`（2 本）と `check_script` のテスト**: 2 語が知っている命令になる。`あ\![embed,OnX]\s[999]` で、後ろの `\s[999]` の診断が出る。流れの中の `\![embed]` は読み捨ての 1 件になる（8.1, 8.2）。

### SSP の実機で測る点（最初のタスク）

SSP の実機ではまだ測っていない。下の仮の答えで設計した。外れたら右の所を直す。骨組み（区切りで止めて次のトークへ渡す）が変わる答えが出たら、そこで止めて開発者に報告する。

**6 と 7 は、外れたら直さずに止める。** タグの前の選択肢が継ぎ目の後も選べることと、開いたアンカーが 1 つの ID のまま続くことは、開発者が「じかに書いた時と同じに動く」と決めた働きである。SSP の答えが仮の答えと違ったら（選べない・アンカーが切れる・ほかの効果が続かない）、設計を SSP に合わせて直さず、測った結果を開発者に報告して決めを待つ。その間、6・7 に関わらないタスクは進めてよい。

| # | 測る項目 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | 返事の末尾の `\e` の後、タグの後ろが出るか | 出ない | `on_reply` でつなぐ前に返事の末尾の `\e` を外す。要件 2.7・§8 |
| 2 | 返事に `OnTranslate` が掛かるか | 掛からない | `on_reply` の前に返事だけを翻訳へ回す。要件 2.9・§8 |
| 3 | `SenderType` の綴り | `internal,embed` | `ScriptOrigin::EMBED`。要件 6.1 |
| 4 | 待つ間の見え方と、待ちの間のクリック | 印なし・表示を保つ・クリックは解かない | 要件 3.3・5.5・§8 |
| 5 | 返事の `SecurityLevel: external` が効くか | 続きを下げる | 要件 6.6・§8（上がる向きには直さない） |
| 6 | 継ぎ目をまたいで続く効果（`\f`・スコープ・`\_a`〔範囲と ID が 1 つのままか〕・`\_q`・`balloonwait`・`nouserbreakmode`・`\![set,balloontimeout]`） | 全部続く。アンカーは 1 つの範囲のまま | **直さない。止めて開発者に報告する** |
| 7 | タグの前の選択肢は、タグの後ろが済んだ後に選べるか。待ちはいつ始まるか | 選べる。待ちは最後の続きの終わりで始まる | **直さない。止めて開発者に報告する** |
| 8 | タグの後ろに `\-` が在る台本を、タグより前で中断した時に終了するか | 終了しない | 終わりの理由を台本の全体から読む（設計で決めたこと 11） |
| 9 | `OnBalloonBreak`・`OnBalloonClose`・`OnBalloonTimeout` の中断位置と `Reference0` は、返事で置き換えた後の全体か | areka は最後の続きの台本（返事 ＋ 後ろ）が基準 | §8 の行だけ（済んだ部分は持たない＝要件 4.4） |
| 10 | 待ちの無い自分呼びのくり返しの速さ | 測るだけ | §8 の「1 刻みに 1 周」の行に、SSP の値を書き添える |

### 実機の確かめ（Windows・最後のタスク）

机上の見立てを、実機で確かめる。外れたら右を直す。

| # | 確かめる事 | 見立て | 外れたら直す所 |
|---|---|---|---|
| 1 | 返事を待つ間（SHIORI の見本で 5 秒）、バルーンが閉じず、サーフェスのアニメーション・ドラッグ・メニューが止まらない | 止まらない（N は生きていて、UI は別のスレッド） | 寿命の判断（`balloon_visibility`）に待ちの印を足す |
| 2 | 継ぎ目で、出ている字が動かず、ちらつかない。続きの字が次の位置から出る | 動かない（追記の境目） | 文字の層の追記の扱い。直せなければ要件 2.4 を開発者に諮る |
| 3 | 一定の間隔で刻むくり返し（返事が `\w4\![embed,OnX]` と字 1 つ）を 5 分回し、周の間隔が、じかに書いた待ちの長さからずれていかない | 足す遅れは無い（続きは刻みを待たない） | `start_main` のすぐ始める道（控えが合っているか・起点の式） |
| 4 | 待ちの間にバルーンをダブルクリックすると、続きが出ない | 出ない（`Follow` と `FollowsUp`） | `balloon_visibility` の掛け金 |
| 5 | 待ちの無いくり返しを 10 分回し、メモリが増え続けず、メニューと終了が効く。SHIORI の往復が、ならして 1 秒 20 回を越えない | 増えない・効く・越えない（歯止め） | 増える所を調べて直す。歯止めの判定（`stalled`）。CPU が高ければ開発者に諮る |
| 6 | タグの前の選択肢を、継ぎ目の後にマウスで選べる。継ぎ目をまたぐアンカーが、端から端まで 1 つとして強調され、押すと 1 回だけ届く | 選べる・1 つ | 文字の層の継ぎ目の印（`actor_seam.rs`）。当たり行の写し |

## Security Considerations

- 続きの台本の安全度は、区切りのトークの最終の出どころから始めて、下げるだけである。受け口は `begin_talk` で続きの出どころを受け直すので、下がった安全度は、続きのトークの全部の受け口に効く。受け口ごとの対応は要らない。
- SHIORI の返事を台本の文字列としてつなぐ。返事が閉じていないタグで終わると、後ろの台本の頭がそのタグの引数として読まれる。これは正典の「タグ全体が結果文字列に置き換えられる」と同じ結果で、つないだ台本の安全度は返事と後ろの低い方になるので、権限は広がらない。
- 外から来た台本の `\![embed]` は、`SecurityLevel: external` を付けて送る。断るかどうかは SHIORI が決める（`\![raise]` と同じ）。

## Performance & Scalability

- 区切りを含まない台本に足す処理は、組み立ての `seam_index` の 1 回の走査だけである。
- 続きの開始は、台本の読みと組み立てを 1 回行う（ふつうの開始と同じ）。
- 続きをすぐ始めるので、継ぎ目で足す遅れは無い。開始の中で配るのは、最後の刻みの時刻までの合図だけである。
- くり返しの周は、必ず違う刻みで始まる（「続きの始まる時刻と、待ちの無い自分呼びのくり返し」）。往復の数は刻みの数を越えない。`playback_seam_tests.rs` と e2e で確かめる。

## 実装の順番と規模

タスクは 29 個で、`talk-fast-forward` が先に着地していれば、条件つきの 10 個（9.1〜9.10）が加わる（`tasks.md`。設計の時の見込みは 20〜23 で、通しのテストを場面ごとに分けた分と、SSP の測りを着手の確かめから分けた分と、2 回目の検証の直しの分が増えた）。討議の前の見積もり（15〜17）から、文字の層の継ぎ目の印（2）、すぐ始める道と歯止め（1）、選択肢とアンカーの端から端までのテスト（1）、`click-wait-tag` の約束の 4 点（1）が増えた。brief の見積もり（12〜16）を越える。`click-wait-tag` の実装が済んでいることが前提である。

1. **SSP の実機の測り**（上の 10 点。6・7 は外れたら止めて報告）と、着手の時の測り直し（行数・`click-wait-tag` が入っていること・`sakura-time-directives`・`sakura-time-critical` が入っているか）。要れば `compile.rs`・kanade の `actor.rs`・emo-text の `actor.rs` の分割。
2. 型: `SeamCarry`・`SeamState`・`TalkMeta::seam`・`ScriptOrigin::EMBED`。
3. 読み: `embed.rs`。
4. 組み立て: 区切りで切る／続きとして組む／アンカーの判定（3）。
5. dola の `talk_continues` と、`StrictTap`・`ScopeGate` の受け渡し（1）。
6. 文字の層: 継ぎ目の印と選択肢／アンカー（2。テストを先に書く）。
7. 渡す道: `drive.rs`・`playback.rs` の受け渡し／すぐ始める道と歯止め（テストを先に書く）／`dispatcher.rs`（3）。
8. 受け口: `script_embed_sink.rs` と登録。
9. kanade: 種類と殻／判断と返事／控えの付け替えと中断の読み替え／`click-wait-tag` の約束の 4 点（4）。
10. 境界を知らせる受け口の 3 つ（`areka-runtime`）。
11. 受け手の表と `check_script` のテスト。
12. e2e（流れ・くり返し）と、選択肢とアンカーの端から端までのテスト（2）。
13. 文書（台帳・§8・`areka-tools.md`）。
14. **実機の確かめ**（Windows・最後）。

2〜4 と 8 は `areka-sakura`・`areka-ghost` の中で閉じ、9 の前半と並べて進められる。6 は 5 の後、7 と並べて進められる。`compile.rs`・`consumer_ledger.rs`・kanade の `msg.rs`・`actor.rs`・`schedule/mod.rs`・dola の `cue/`・`areka-emo-text` の `actor*.rs`・`sink.rs` を触るほかの spec とは、同じウェーブで実装しない。

## 討議で決めたこと

設計の討議（2026-12-30）の決め。決まっていない点は残っていない。番号は討議の議題の番号で、括弧の中は討議の前のこの表の番号である。

| # | 点 | 決め | 設計での場所 |
|---|---|---|---|
| 1（1） | 続きの始まる時刻（要件 3.5） | 次の刻みを待たずに始める。同じ刻みのうちに回る周だけ、次の刻みへ回す。要件 3.5 は文面のまま満たす。開発者がじかに決めた（勧めは「次の刻み」だった）。決めた時の文面は「起点は最後の刻みの時刻」だったが、2 回目の検証で、それでは刻みの揺れが周ごとに積もると分かったので、起点を「区切りの合図の時刻 ＋ 刻みが待った長さ」に直した。すぐ始まることと、ずれを積もらせないという狙いは変わらない | 設計で決めたこと 8、「続きの始まる時刻と、待ちの無い自分呼びのくり返し」 |
| 2（2） | `click-wait-tag` との順 | あちらの実装を前提にする。本 spec が土台を作る道は外した | 設計で決めたこと 13、Out of Boundary |
| 3 | `click-wait-tag` の約束の違い | 4 点を書き出し、あちらの持ち主へ申し送る。あちらの文書は変えない | 「`click-wait-tag` の約束を変える 4 点」 |
| 4（10） | タグの前の選択肢 | 継ぎ目の後も選べる。文字の層に継ぎ目の印を足す。勧め（継ぎ目で済みにする）は開発者が退けた | 設計で決めたこと 12、「TextSeam」 |
| 5（4） | 開いたままのアンカー | 継ぎ目をまたいで 1 つの範囲・1 つの ID のまま続ける。勧め（継ぎ目で閉じる）は開発者が退けた | 設計で決めたこと 6、「TextSeam」「SeamCompile」 |
| 6（3） | `sakura-time-directives` の「台本 1 本の終わりまで」の効果 | 継ぎ目で引き継ぐ。`SeamState` に `pace` を足す。後に実装する側が足す | 「ほかの spec とのつなぎ方」 |
| 7（9） | `\t` の区間 | 継ぎ目で続く。後に実装する側が足す | 「ほかの spec とのつなぎ方」「SeamNotes」 |
| 8（5） | 受け口の境界の合図を止める口 | dola の `CueSink` に `talk_continues` を足す。落ちる時に何かを送る受け口の全部を表にした。`EmoTextSink` は終わりを「続く」に替える。`SerikoSink` は容量の返却だけなので止めていない（討議の決めの文面と違う 1 点） | 「SeamAwareSinks」 |
| 9（6） | 待ちの間に始まった終了・切り替え（要件 5.4） | 続きの頭の印（`FollowBegan`）より前に読まれた終了は、続きを止める。印の後は、次の区切りか台本の終わりまで再生する | 「待ちの間の順」 |
| 10（7） | 中断位置と `Reference0` | `OnBalloonBreak`・`OnBalloonClose`・`OnBalloonTimeout` とも、最後の続きの台本（返事 ＋ 後ろ）が基準。§8 に書く | File Structure Plan の文書の表 |
| 11（8） | タグの後ろの `\-` | 先読みしない。タグより前の中断では、終了の予約は効かない | 設計で決めたこと 11 |
| 12 | 周ごとの記録と、くり返しのテスト | 周ごとの記録は `debug`。1,000 周のテストは、kanade の `State` のほかに、dispatcher・再生機・文字の層が持つ物も数える | Error Handling、Testing Strategy |

残る仮定は、SSP の 10 点の仮の答えと、実機の確かめの 6 点の見立てである。SSP の 6・7 が外れた時は、直さずに止めて報告する。
