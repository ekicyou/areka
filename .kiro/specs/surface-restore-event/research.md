# ギャップ分析: surface-restore-event

- 調べた日: 2026-12-23（`main` の `e501787` に、spec の初期化のコミット `21060d9` を足した時点）
- 調べ方: コード・ほかの spec の設計・検体の辞書を読んだ。Linux のコンテナなので、ビルド・テスト・SSP の測りは実行していない。順序の競合も、コードから読み取ったもので、再現はしていない。
- 要件は未承認（`spec.json` の `approvals.requirements.approved` が `false`）。この文書は決定ではなく、要件の議論と設計の材料である。
- 行番号の略記: `steady.rs`・`mod.rs`・`events.rs`・`types.rs`・`balloon_events.rs`・`post_settle.rs` は `crates/areka-kanade/src/schedule/` の下、`status_report.rs` は `crates/areka-runtime/src/frame/` の下を指す。

## 1. まとめ

- **待ちの判断は kanade に置ける。** トークの始まりは `step` の出口、終わりは `on_talk_done`、時刻は毎秒の `Tick` で分かる。タイマーは要らない。
- **足りない事実は 4 つある。** 「このトークがバルーンを出したか」・今のサーフェスの番号・ゴーストの窓が隠れているか・待ちの始まりの正確な時刻は、今の kanade に届いていない。
- **今の「見えているバルーンの組」だけでは要件 2.2 を守れない。** 前のトークのバルーンが消えた知らせが、表情だけのトークの終わりより後に届く。その知らせを「このトークのバルーンが消えた」と読み違える（3.2 節）。
- **毎秒の `OnSecondChange` を休ませて代わりに送る形は、検体の辞書を壊しうる。** YAYA の標準の枠は、秒数の差がちょうど一致した 1 秒だけ動く。`OnSecondChange` が 204 で返った直後に続けて送る形なら、1 秒も抜けない（6.2 節）。
- **推す案は「画面の側が事実を 1 件にまとめて送り、kanade が決める」**（9 章の案 B）。規模は M で、`brief.md` の見立ての S より大きい。

## 2. 要件と、今あるもの

「無い」は作るもの、「制約」は今の作りに合わせる必要があるもの、「不明」は設計か実機で調べるもの。

| 要件 | 使えるもの | 足りないもの | 種別 |
| --- | --- | --- | --- |
| 1.1 15 秒で 1 回 | 毎秒の `Tick`（`crates/areka-ghost/src/ticker.rs:59-60`）・`State.last_now`（`types.rs:247`） | 待ちの始まりの時刻。`TalkDone` もバルーンの組も時刻を運ばない | 無い |
| 1.2〜1.5 待ちの始まり | バルーンの組（`status_report.rs:323`）・`on_talk_done`（`mod.rs:577`） | 2 つの知らせがどちらの順で来ても同じ答えになる判断 | 無い |
| 1.6・2.1 1 回だけ・取り消し | 再生の開始を `step` の出口で 1 か所で見る形（`balloon_events.rs:55-85`） | 待ちの帳簿 | 無い |
| 1.7 起動の挨拶・外の台本 | どちらも `Action::StartTalk` を通る | なし | — |
| 2.2 バルーンを出さないトーク | なし | トークの番号の付いた「バルーンが出た」 | 無い |
| 2.3 返事のトーク | `ActiveTalk.origin`（`types.rs:194`）に返事の元の ID が入る | 台本の `\![raise]` で続くトークの扱い | 不明 |
| 2.4 終了・切り替え・読み直し | `drop_reason`（`change.rs:108-118`）が、定常でない・終了の保留・切り替えの保留を 1 か所で見る | シェルの切り替えの間の扱い | 制約 |
| 2.5 ドラッグ・メニュー | kanade はどちらも知らない。`Tick` は別のスレッドが送るので止まらない | なし | — |
| 2.6・2.7 交代モード | `ghost_swap::is_hidden`（`crates/areka-session/src/ghost_swap/mod.rs:71-76`） | kanade へ届ける道 | 無い |
| 2.8 パッシブモード | なし。`steady.rs:117-119` に同じ目印（SEAM）の前例がある | 目印だけ置く | 制約 |
| 3.1〜3.3 サーフェスの番号 | `EmoPresenter::current_surface_id(shell_target(n))`（`crates/areka-emo-present/src/presenter/read.rs:238`） | kanade へ届ける道 | 無い |
| 4.1 返事の再生 | 定常の応答の腕（`steady.rs:794-823`） | なし（5.4 節） | — |
| 4.3〜4.5 記録 | `log_not_sent` の形（`balloon_events.rs:88-98`） | 2.2 の「送らない」を記録する時点の決め | 無い |
| 6.1・6.2 テスト | `step` に時刻を入れるテストと、バルーンの 3 つのイベントのテスト 5 本 | 新しいテスト | 無い |

## 3. 見えているバルーンの組で足りるか

### 3.1 組に載るもの

`status_report.rs` は毎フレームの最後に組を作り、前と違うときだけ kanade へ送る（`status_report.rs:308-311`、呼び出しは `crates/areka-runtime/src/frame.rs:345`）。

| 場面 | 「1 つも出ていない」が届くか | 根拠 |
| --- | --- | --- |
| シェルの中のバルーン（箱） | 届く。箱に文字が出ている間は組に載る | `status_report.rs:86-115`・`:265` の `box_showing` |
| `\b[-1]` | 届く。窓が隠れると外れる。箱の文字が残れば載り続ける | 窓の可視を毎フレーム読む（`status_report.rs:263`） |
| 利用者のダブルクリック | 届く | `UserBreak` の知らせ（`crates/areka-input/src/user_break.rs:356-362`）で、窓と箱を同じフレームに隠す（`balloon_visibility_decision.rs:194-234`） |
| 時間切れ | 届く。窓と箱の両方が隠れる | `balloon_visibility_decision.rs:88-96` |
| 交代モードの畳み | 届く。ダブルクリックと同じ `UserBreak` を画面の側だけへ送る | `user_break.rs:392-408`、呼び手は `ghost_swap/windows.rs:50` |

よって **「今、バルーンが 1 つも出ていない」を知るには足りる**。箱も畳みも漏れない。隠れた席でもフレームの相は回るので、交代モードの間も届く（`seat_loop.rs:19-27` は、隠れているかを見ない）。

バルーンの切り替えの途中に、組が一時的に空になるかは調べていない（12 章の R2）。

### 3.2 「このトークがバルーンを出したか」には足りない

組にはトークの番号が無く、変わったときしか届かない。次の 3 つを見分けられない。

**場面 1: 前のバルーンが残っているときに、表情だけのトークが始まる**

例: 台詞のバルーンが出ている間に撫でて、`\0\s[5]\e` が返った。

1. kanade が新しいトークを始める。写し（`State.external.balloons`）には前のバルーンが残っている。
2. 台本の先頭に全消しの合図が付く（`crates/areka-sakura/src/compile.rs:490-498`）。最初の刻みで合図を配り終え、待ちの無い台本はその場で完了する（`crates/areka-sakura/src/drive.rs:412-422`）。
3. `TalkDone` が dispatcher を経て kanade に届く。
4. 次のフレームで前のバルーンが隠れ、空の組が届く。

3 が 4 より先に届くと、kanade からは「トークが終わったときバルーンが出ていて、その後に消えた」と見える。要件 1.2 の場面と同じ形なので待ちを始めてしまい、要件 2.2 に反する。画面の更新を待つ 4 の方が遅いので、まれな競合ではなく、ふつうに起きる順の見込みである（実行して確かめてはいない）。

**場面 2: 前のバルーンが残っているときに、台詞のあるトークが始まる**

全消しと最初の文字が同じフレームに着くと、窓は出たままになる（`balloon_visibility_decision.rs:274-280` が同じフレームの消去と文字を扱う）。組が変わらないので、kanade には何も届かない。「このトークの間に組が届いたか」で見分ける案は、この場面を「出していない」と読み違える。

**場面 3: 合図の無い台本**

`\e` だけの台本と空の台本は、合図が 1 つも無いので全消しも付かず、すぐ `TalkDone` を返す（`drive.rs:298-303`）。前のバルーンは出たまま残り、画面の側は前のトークの番号を持ち続ける。始まりの知らせも届かない。時間切れでそのバルーンが消えても、`OnBalloonTimeout` は番号が違うので送られない（`balloon_events.rs:224-227`）。

場面 1 と場面 3 は、kanade の目にはどちらも「バルーンが残ったまま終わった」と見える。正しい答えは、場面 1 が「送らない」で、場面 3 は要件に無い（10 章の 3）。

### 3.3 見分けに使える番号

画面の側は、今バルーンに出ている台詞のトークの番号を持つ（`RuntimeWiring::shown_talk_id`、`crates/areka-runtime/src/frame/wiring.rs:298-300`）。利用者の中断が既に使っている。組が空かどうかにこの番号を添え、**番号か「出ているか」が変わったら送る**ようにすると、3 つを見分けられる。

| 場面 | 届く知らせ（トーク N の前がトーク M） | 読み方 |
| --- | --- | --- |
| 1 | 「N・出ていない」だけ | N はバルーンを出していない |
| 2 | 「N・出ている」→ 後で「N・出ていない」 | N のバルーンが消えた |
| 3 | 「M・出ている」のまま → 後で「M・出ていない」 | N は画面に触れていない |

始まりの知らせと全消しは、同じ時刻を持つ合図から作られる。フレームの相は、文字を進める → 可視性 → 届けの順なので（`frame.rs:232`・`:286`・`:345`）、「N・出ている」が前のバルーンのせいで誤って出ることは無い見込みである。テストで固定する。

### 3.4 知らせの順

| 組み合わせ | 順は決まっているか | 根拠と影響 |
| --- | --- | --- |
| 時間切れの知らせ → 空の組 | 決まっている | どちらも画面のスレッドが同じフレームで送る（`balloon_visibility_phase.rs:151` が先、`status_report.rs:324` が後）。間に `OnBalloonTimeout` の往復が入り、返った台本が先に始まることがある。その後に届く空の組は前のトークの分である |
| `TalkDone` と空の組 | 決まらない | 送り手が別のスレッドである。時間切れの知らせが `TalkDone` より先に着く場面は、今も「預かり」で扱う（`balloon_events.rs:215`・`:243-253`） |
| `TalkDone` と「出ている」 | 決まらない | 一瞬で終わる台本では、文字が画面に出る前に `TalkDone` が着きうる。`TalkDone` の時点で「出していない」と決めてはいけない |
| 利用者の中断と `TalkDone` | 決まらない | 隠すのは画面の側、止めるのは kanade の側である（`user_break.rs:367-387`） |

どの順でも同じ答えにするには、「トークが終わった」と「そのトークのバルーンが出て、消えた」の 2 つの印がそろった時点で待ちを始める。

このため、要件 4.4 の記録（2.2 で送らないと決めた理由）は `TalkDone` の時点では書けない。書けるのは、次のトークが始まったときか、`TalkDone` から一定の時間がたったときである（11 章の 8）。

## 4. 待ちの始まりの時刻

kanade は時計を直接読まず、`Tick` で受けた時刻だけを使う。`Tick` の時刻は、秒の境目で起きた後に読んだ時計の値で、境目より少し後になる（`ticker.rs:190-237`）。

| 決め方 | 届く時点 | 良い点と困る点 |
| --- | --- | --- |
| 直前の `Tick` の時刻を始まりとする | 14〜15 秒後 | 変更が最も小さい。15 秒より早く送るので、要件 1.1 に合わない |
| 次の `Tick` の時刻を始まりとする | 15〜16 秒後。`Tick` の揺れで 1 つ後へずれると約 17 秒 | kanade だけで閉じる。1 秒を超える遅れを防ぐには、比べるときに揺れの分（例: 0.5 秒）を引く |
| 画面の側の知らせに時刻を載せる | 15〜16 秒後 | 正確で、テストも時刻を渡すだけで済む。トークの終わりが後になる場面（要件 1.4）には別の時刻が要る |
| 殻（`actor.rs`）が受けた時に時計を読む | 15〜16 秒後 | どの知らせにも効く。`actor.rs` は 988 行で、足せるのは 12 行だけである |

- 時計は、スリープの間を数えない（`tech.md` の「時計の入口の決まり」）。スリープから戻った直後に送ることは無い。
- 時刻を指定して 1 回起こす仕組み（`Action::ArmChoiceWake`、`ticker.rs:27-30`）は、頼みを 1 つしか持てず、選択肢の時間切れ専用の知らせを返す。毎秒の判定で要件 1.1 を満たせるので、使う理由は無い。

## 5. トークの始まりと終わり

### 5.1 始まりは 1 か所で分かる

どのトークも `Action::StartTalk` になって `step` を出る。`balloon_events::settle` が、出口でこれを拾って控えを替えている（`mod.rs:243`、`balloon_events.rs:71-84`）。同じ所で待ちを取り消せば、次の全部に効く。

- `OnSecondChange` の返事（ランダムトーク）・マウスの返事・選択肢とアンカーの返事。
- `RaiseEvent`・台本の `\![raise]`・ほかのゴーストからのイベント・移動の終わりの返事。
- MCP の `sakurascript`・SHIORI の post・待ちの列から始まる台本（`post_settle.rs:64-75`）。
- 起動の挨拶。

`start_talk`（`mod.rs:165`）を通らない開始も在るので（`change.rs` の `on_yielded_reply`）、`start_talk` ではなく出口で拾う。

### 5.2 毎秒の返事はトークに数えるか

| 返事 | トークか | 根拠 |
| --- | --- | --- |
| 204 | 数えない。待ちは続く | `steady.rs:808` |
| 台本（表情やタグだけ・`\e` だけを含む） | 数える。待ちは取り消される | `steady.rs:796-807` |
| 200 で中身が空の台本 | 数える | 空でもトークを始める（`mod.rs:144-150` の説明・`translate.rs:200-203`） |
| 話している間 | 台本を受け取らない | NOTIFY なので返事を捨てる（`mod.rs:706-710`） |

よって、毎秒台本を返すゴーストには `OnSurfaceRestore` が届かない。BTS 0000418 の報告と同じ結果になる。

YAYA の検体は、中身の無い返事を 204 で返す（`claudia` の `yaya_base/shiori3.dic:656`）。200 で空の台本を毎秒返す SHIORI が在るかは調べていない。在れば、そのゴーストには 1 度も届かない（11 章の 4）。

### 5.3 終わりと取り消し

- 現行のトークの完了は `on_talk_done` の 1 か所を通る（`mod.rs:577-622`）。置き換えられたトークの完了は dispatcher が捨てるか `prev_talk` で受け流すので、待ちに影響しない。
- 終了・切り替えの始まりは、出口で「定常か起動の途中か」「保留が在るか」を見れば拾える。
- SHIORI の読み直しでは kanade が新しくなり、状態ごと消える。

### 5.4 返事の台本の扱い

- `events::value_replaces_active_talk`（`events.rs:333-342`）は、名前を挙げた 5 つだけを「置き換えない」とする。`OnSurfaceRestore` を足さなければ `OnBalloonTimeout` と同じ扱いになり、要件 4.1 を満たす。開始の種類も同じ `Replacing` になる（`start_kind.rs:7-13`）。
- 出口では `ActiveTalk.origin` が `"OnSurfaceRestore"` になっているので、要件 2.3 の判定に使える。
- 使えない場面が 2 つある。
  - **返事の台本が別のイベントで話を続ける**: 検体 `emily4` は、表情を戻す台詞の末尾に `\![raise,OnSurfaceRestoreEnd]` を付ける（`aya_etc.dic:36`。`emily4` の台詞は SHIORI の中の別のイベントから始まるので、この検体で繰り返しが起きるわけではない）。`OnSurfaceRestore` の返事に同じ書き方をして、続きの返事がバルーンを出すと、続きは別のトークとして数えられる。その後にまた `OnSurfaceRestore` が届き、同じ返事が繰り返される。
  - **台本や外の道具が `OnSurfaceRestore` を名指しで起こす**: `\![raise,OnSurfaceRestore]` と MCP の `raise_event` では、出どころが別の固定の語になる（`crates/areka-kanade/src/actor.rs:544-560`）。

## 6. 毎秒の処理のどこで送るか

### 6.1 今の順

`on_tick`（`steady.rs:702-733`）は、選択肢の時間切れ → 保留の終了 → `OnSecondChange` の順に見る。1 回の処理で SHIORI へ GET を 2 本並べると、殻は最後の返事しか入れ直さないので（`crates/areka-kanade/src/actor.rs:329-330`・`:386-393`）、先の返事の台本が失われる。

### 6.2 送る所の候補

| 候補 | 良い点 | 困る点 |
| --- | --- | --- |
| ア. その秒の `OnSecondChange` を休ませて送る | `OnChoiceTimeout` に前例がある（`steady.rs:704-707`）。数行で済む | `OnSecondChange` が 1 秒抜ける。下の検体が壊れうる |
| イ. `OnSecondChange` が 204 で返った後、続けて送る | 1 秒も抜けない。同じ秒にランダムトークが返れば、そのトークが待ちを取り消すので要件 2.1 とも合う | 1 つの `Tick` の処理の中で往復が 2 回になる |
| ウ. 次の `Tick` まで延ばす | — | 次の秒も同じ問題になるので、解決しない |

アを避けたい理由は検体に在る。

- YAYA の標準の枠は、「最後のランダムトークからの秒数が、間隔の 2/3 とちょうど等しい」1 秒だけ、表情を戻す処理を起こす（`emily4` の `yaya_shiori3.dic:935`、`claudia` の `yaya_base/shiori3.dic:1103`）。その 1 秒が抜けると、次の周期まで起きない。
- 「．さくら」は、時計の秒が 40 のときだけ時報を調べる（`dict-keeps.txt:221`）。

イの差し込み口は、`steady.rs:808` の `Steady{talk: None}` で `NoContent` を受ける腕である（`origin` が `OnSecondChange` のとき）。この位置なら、GET を足した後に翻訳の控え（`mod.rs:237` の `note_last_round_trip`）が働く。**それより後ろの出口で GET を足すと、返事の台本の元のイベントが分からず、翻訳を飛ばして誤りの記録が残る**（`translate.rs:204-205`）。

### 6.3 `minute-hour-events` との順

`minute-hour-events` は `brief.md` だけで、同じ秒の `OnSecondChange`・`OnMinuteChange`・`OnHourTimeSignal` の順をまだ決めていない。`OnSurfaceRestore` は「どれも台本を返さなかったら最後に送る」とすれば、どちらが先に着地しても決めが変わらない。先に着地した側の連なりの最後に付ける。

## 7. サーフェスの番号と、隠れているか

### 7.1 サーフェスの番号

> 今の形: `SessionHooks` は無い。席の `SerikoSink` は `areka-interface` の `seat_ghost::seat_seriko` で引く。

kanade が今のサーフェスを知る道は無い。`currentghost.scope(N).surface.num` は名前の一覧に在るだけで（`crates/areka-sylphya/src/vocab/dotted.rs:100`・`:141`）、値を答える実装は無い。`Status` にも `status_query.rs` にもサーフェスは無い。

| 出どころ | 今使えるか | 要件 3 との合い方 |
| --- | --- | --- |
| `EmoPresenter::current_surface_id(shell_target(0・1))` | 使える。`balloon_visibility_phase.rs:390` が同じ形で読む | 表示が確立した番号なので、別名は解けている。`\s[-1]` の後・まだ出していない・登録の無いスコープは `None` で、`-1` にできる（`read.rs:225-240`） |
| `ShownSurfaces::surface(scope)`（`currentghost-property-others/design.md:515-545`） | 未実装 | 同じく `None` を返す。`SerikoSink::shown_surfaces()` から引く |

2 つの答えが違う場面が 2 つある。

- **描けない面**（幅か高さが 0）: `EmoPresenter` は `None`、`ShownSurfaces` は番号を返す。
- **無い番号を `\s` で指した後**: `ShownSurfaces` は前の番号のままとする。`EmoPresenter` の側は確かめていない（12 章の R3）。

台本の順と画面の順のずれは、送るのがトークの終わりから 15 秒以上後なので影響しない。

**順の影響**

| 先に着地した方 | この spec の書き方 |
| --- | --- |
| この spec | `current_surface_id` を読む。`currentghost-property-others` が後で `ShownSurfaces` へ差し替える |
| `currentghost-property-others` | 最初から `ShownSurfaces` を読む。`status_report.rs` は、`SessionHooks` の `seriko_sink` で席の `SerikoSink` を引ける（`status_report.rs:196`）ので、画面の側で読める |

`areka-kanade` は `areka-seriko` に依存していない（`crates/areka-kanade/Cargo.toml`）。**番号は画面の側で読んで知らせに載せる**形にすると、依存を足さず、差し替えも 1 か所で済む。

### 7.2 交代モードで隠れているか

> 今の形: `is_hidden` は `areka-interface` の `swap_board.rs` に在り、`areka-runtime` が直に読む。口は足さない。

kanade は隠れていることを知らない。`is_hidden` を持つのは `areka-session` で、イベントの送り手が送る前に自分で見ている（`ghost_swap/mod.rs:79-103`）。毎秒の `Tick` はここを通らず、隠れたゴーストにも届く。

隠れたゴーストのトークは次のように待つ。

1. kanade は普段と同じにトークを始める。この時点で kanade の状態は「再生中」になる。
2. dispatcher の門が開始を預かり、待ち行列へ入れる（`ghost_swap/gate.rs:48-97`、`dispatcher.rs:354`）。画面には何も出ない。
3. 番が来ると再生し、捨てられると中断として `TalkDone` が届く（`dispatcher.rs:423-433`）。

したがって、待ちの取り消しは 1 の時点で起き、要件 2.1 と合う。捨てられたトークは「バルーンを出さなかった」になり、要件 2.2 で送らない。

要件 2.7（トークを始めずにまた出る）が当たるのは、モードを切ったとき、切り替え・「呼ぶ」で出したとき、表示中のゴーストが居なくなったときである。待ち行列に台本が在れば、表示中のゴーストはトークの終わりから 15 秒で交代する（`board.rs:10`・`:415-419`）。喋りタイムアウトの既定の 30 秒より短いので、**待ち行列に台本が在る間は、畳まれた時点からの待ちがほとんどになる**。

kanade へ伝える道は 2 つある。

- **切り替えのたびに送る**（`sync_seat` で窓の印が変わったとき）: 送る場面が絞られる。ただし、窓の状態が変わらないまま kanade だけが新しくなると伝わらない。
- **毎フレームの届けに載せる**: 前と違うときだけ送る今の台帳に乗せる。`SessionHooks` に「隠れているか」を 1 つ足すか、窓の印 `WindowHidden` を読む。

## 8. ファイルの行数と、置き場

上限は 1 ファイル 1,000 行で、`crates/log-capture-kit/tests/file_length_guard_test.rs` が見張る。`roadmap.md` 445 行目の行数は古いので、数え直した。

| ファイル | 今の行数 | 足せる行数 | この spec で足すもの |
| --- | --- | --- | --- |
| `events.rs` | 1,000 | 0 | 足さない（8.1 節） |
| `crates/areka-kanade/src/actor.rs` | 988 | 12 | 足さない。`ExecutionState` を使えば腕が増えない（`actor.rs:205`） |
| `steady.rs` | 935 | 65 | 204 の腕から新しいファイルを呼ぶ数行 |
| `mod.rs` | 823 | 177 | モジュールの宣言と、出口・完了・写しの 3 か所の呼び出し |
| `crates/areka-kanade/src/msg.rs` | 740 | 260 | 足さない見込み |
| `types.rs` | 481 | 519 | `State` に欄を 1 つ |
| `crates/areka-kanade/src/status.rs` | 387 | 613 | `ExecutionStateUpdate` に種類を 1 つ |
| `balloon_events.rs` | 350 | 650 | 足さない（3 つのイベントの送り方を変えないため） |
| `status_report.rs` | 356 | 644 | 新しい届けの呼び出し |

置き場の見込み:

- `schedule/surface_restore.rs`（新）: 待ちの帳簿・判断・イベントの組み立て・記録。
- `crates/areka-runtime/src/frame/` の新しいファイル: 画面の側の事実を集めて、変わったときだけ送る。
- テストはそれぞれの隣の新しいファイルに置く。

### 8.1 許す名前の表

`OnSurfaceRestore` を `EventId::Static` で送るには、`ALLOWED_EVENT_IDS` に名前が要る（送る直前の検査は `actor.rs` の `refuse_unless_allowed`）。2 本の設計の書き方が違う。

- `key-press-event/design.md:340-343`: 表を丸ごと `schedule/events_allowed.rs` へ移し、`events.rs` から再び公開する。後の spec は移した先の末尾に足す。
- `shiori-capability-notify/design.md:76`・`:113`: 表は `events.rs` に残し、`baseware_version` を外へ移して 10 行ほど減らす。

`main` に先に入ったのは `key-press-event` である（`1ec4749`・21:36、`shiori-capability-notify` は `6048405`・21:40）。`roadmap.md` の「先に設計が `main` に入った方が決める」に従うと、置き場は `events_allowed.rs` になる。2 つの設計は動きの上ではぶつからない。両方が着地しても、表は 1 本のままである。

| 実装を始めるときの状態 | この spec がすること |
| --- | --- |
| `events_allowed.rs` が在る | 末尾に URL と名前の 2 行を足す |
| 無い（`shiori-capability-notify` だけが着地したときも同じ） | `key-press-event/design.md:340-342` のとおりに表を移してから 2 行を足す。後に着地する `key-press-event` は、移す作業を省く |

**先頭のタスクで `events_allowed.rs` の有無を見る**と書けば、どの順でも進められる。`events.rs` の冒頭の Reference の表にも 1 行足す。表を移した後なら行数は足りる。

URL は、網羅台帳の検査が証拠として拾う形で書く（`// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnSurfaceRestore:1`）。

### 8.2 直しが要るテストと文書

| 物 | 直すこと | 根拠 |
| --- | --- | --- |
| `events_tests.rs` の `allowed_event_ids_are_exactly_the_listed_set_and_exclude_ontalk_onhour` | 期待の一覧の末尾に足す。足さないと赤になる | `events_tests.rs:187` |
| `external_state_tests.rs` | `ExternalStates` に欄を足すなら、欄を全部書いた組み立てを直す | `external_state_tests.rs:96`・`:133`・`:163` |
| `ExecutionStateUpdate` の `match` | 種類を足すと、`status.rs:296` と `mod.rs:439` でコンパイルが止まる | — |
| 偽の SHIORI（`ScriptedShioriBackend`） | 台本に無い GET で panic する。`OnBalloonTimeout` だけは 204 で答えるので、`OnSurfaceRestore` も同じにする。実時間で 45 秒かかるテストでだけ当たる | `crates/areka-runtime/src/spine.rs:221-245` |
| 適合の台本の判定 | `OnBalloonTimeout` を列の照合から外している。同じ扱いが要るかを確かめる | `crates/areka/src/runtime_tests/spine_conformance_judge.rs:25` |
| `schedule/resources.rs:282`・`tests/kanade/steady_test.rs:235` | 直さない。表を引くだけで、名前を写していない | — |
| 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml:6019` | `implemented`・担当・根拠に書き直す | 要件 6.4 |
| `doc/ukadoc-coverage/briefing.md:986-990` | 実装済みと未対応の件数を直す（今は 75 と 211）。`check` は食い違いを見つけず、`consistency` のテストが赤になる | `shiori-capability-notify/design-validation.md` の問題 1 |
| `doc/ukadoc-coverage/report/` | `report`・`report-summary`・`check` の順に実行し、最後に `cargo test -p ukadoc-survey --test consistency` を通す | 同上 |
| `doc/shiori/fragments/events/15.surface.toml:17-27` | 直さない。Reference の 2 行も GET も、既に正典どおりに載っている | — |
| `doc/compat-architecture.md` §8 | 行を足す。188 行目の説明も `OnSurfaceRestore` に触れているので、合わせて見直す | 要件 6.5 |

kanade の今のテストは、バルーンの組を送らないものがほとんどである。「バルーンが出た」が無ければ待ちは始まらないので、`Tick` を長く進めるテストが赤になる見込みは低い（実行はしていない）。

毎フレームの確保を見張るテストが在るので、届けが変わらないフレームでは何も確保しない作りにする。番号 2 つと印だけなら、確保は要らない。

## 9. 実装の案

### 案 A: 今ある知らせを広げる

kanade は今のバルーンの組と `TalkDone` だけで待ちを決める。画面の側は、サーフェスの番号と隠れているかだけを足して送る。

- 良い点: 新しい型が少ない。3 案で最も小さい。
- 困る点: 3.2 節の 3 つを見分けられない。表情だけの返事の後にも `OnSurfaceRestore` が届き、要件 2.2 を守れない。
- 向く場合: M2 の測りで「表情だけのトークの後にも届く」と分かったとき。要件 2.2 が無くなれば、この案で足りる。

### 案 B: 画面の側が事実を 1 件にまとめ、kanade が決める

`ExecutionStateUpdate` に種類を 1 つ足す。中身は、バルーンに出ているトークの番号・出ているか・スコープ 0 と 1 の番号・窓が隠れているか・その時刻。どれか（時刻を除く）が変わったら送る。kanade の新しいファイルが `TalkDone` と突き合わせて待ちを決め、`OnSecondChange` の 204 の後に送る。

- 良い点: 3.2 節の 3 つを見分けられる。判断が純粋な関数になり、要件 6.1 のテストが時刻を渡すだけで書ける。`actor.rs` と `msg.rs` に触らない。`ShownSurfaces` への差し替えが画面の側の 1 か所で済む。
- 困る点: 画面と kanade の両方に触る。今の組と重なる事実（出ているか）を 2 本の知らせが運ぶ。

### 案 C: 画面の側が時刻まで決める

バルーンの可視性の相が「消えてから 15 秒」を数え、時間が来たら番号とサーフェスを添えて kanade へ知らせる。kanade は `BalloonTimeout` と同じに、番号の照合と「再生中でないか」だけを見る。

- 良い点: 隠れた時刻が正確で、フレームを時刻で起こす仕組み（`TickWaker::wake_at`）も在る。サーフェスも送る時点の値になる。
- 困る点: 次のトークの始まりを、画面の側は最初の合図まで知らない。合図の無い台本では最後まで知らない。`OnSurfaceRestore` の返事かどうかも、画面の側へ新しく伝える必要がある。同じ「15 秒」を 2 つの層が分けて持つ。`OnSecondChange` と同じ秒に重なったときの順も決められない。

### 比べ方

| 観点 | 案 A | 案 B | 案 C |
| --- | --- | --- | --- |
| 要件 2.2 | 守れない | 守れる | 守れる |
| 要件 2.1 | 守れる | 守れる | kanade の照合が要る |
| 要件 6.1 の決定論のテスト | kanade だけ | kanade が主・届けは別 | 2 つの層に分かれる |
| 規模 | S（1〜3 日） | M（3〜7 日） | M（3〜7 日） |
| リスク | 高: ふつうに起きる順の見込みで、誤って送る | 中: 触る所は多いが、どれも前例のある形 | 中: 取り消しが 2 つの層にまたがる |

推す案は B である。M2 の測りで要件 2.2 が変わったら、案 A へ小さくできる。

規模の見積もりには、SSP の測り（要件 5）と実機の確かめの時間を含めていない。M1・M4・M5 の値が変わっても、案 B の部品は変わらず、判断の表だけが変わる。

## 10. 要件とコードの食い違い

実装できない要件は無い。次の点は、要件の文が今のコードの場面を決めきれていない。

1. **要件 4.4 と 2.2**: トークが終わった時点では「バルーンを出さなかった」と決められない（3.4 節）。記録は後になる。要件の文は時点を定めていないので、直さなくても満たせる。
2. **要件 1.1 の「遅れは 1 秒まで」**: `Tick` だけで時刻を決めると、揺れで 1 秒を少し超えうる（4 章）。時刻の取り方しだいで守れる。
3. **要件 2.2 に無い場面**: `\e` だけの台本のように画面に触れないトークの後、前のトークのバルーンが時間切れで消える（3.2 節の場面 3）。文字どおりに読むと、2.2 の「終わった時点でどのバルーンも出ていない」に当たらないので送る。同じ場面で `OnBalloonTimeout` は送られない。
4. **要件 2.3 に無い場面**: `OnSurfaceRestore` の返事の台本が `\![raise]` で別の台詞を続けると、繰り返しうる（5.4 節）。M3 の「何もしなくても話し続ける」と同じ困りごとである。
5. **要件 2.4 の「切り替え・読み直し」**: ゴーストのことか、シェルやバルーンも含むかが書かれていない。シェルの切り替えでは kanade が続くので、待ちは残る。
6. **「`surface.num` と同じ答え」（Adjacent expectations）**: 描けない面では、今使える出どころと `ShownSurfaces` の答えが違う（7.1 節）。

M6 の仮の `-1` は「．さくら」で困らない。この検体は、Reference1 が `10` でなければその番号の返事を探し、無ければ番号なしの `TalkReturn` へ戻る作りに読める（`dict-keeps.txt:336`）。`-1` なら `TalkReturn` になる。ただし相方が隠れていると、Reference0 の番号ごとの返事は選ばれない。

M7 の「`OnSecondChange` はドラッグとメニューの間も送っている」は、コードと合う。`Tick` を送るスレッドも kanade のスレッドも、画面の状態を見ない。

## 11. 設計で決めること

1. **知らせの形**: 案 B の 1 件にまとめるか、番号・隠れているか・バルーンを別々の種類にするか。推すのは 1 件。
2. **送る所**: `OnSecondChange` の 204 の後（6.2 節のイ）か、その秒を譲る（ア）か。推すのはイ。
3. **待ちの始まりの時刻**: 画面の側の時刻を載せるか、`Tick` で決めるか（4 章）。トークの終わりが後になる場面の時刻も合わせて決める。推すのは、画面の時刻を載せ、トークの終わりの分は次の `Tick` から揺れの分を引いて数える形。
4. **空の台本**: 200 で中身が空の返事を、待ちを取り消すトークに数えるか。今の用語（「文字の無い台本も 1 本と数える」）では数える。SSP の測りに 1 項目足す案もある。
5. **画面に触れないトークの後に、前のバルーンが消えたとき**: 送るか送らないか（10 章の 3）。
6. **返事の台本が続けたトーク**: 「`OnSurfaceRestore` の返事から始まった続き」にも 2.3 を広げるか、M3 の測りの結果まで置くか。広げるなら、出どころを引き継ぐ仕組みが要る。
7. **名指しで起こされた `OnSurfaceRestore`**: `\![raise,OnSurfaceRestore]` と MCP からの返事を、2.3 の「返事」に含めるか。推すのは含めない（呼び手が 1 回ずつ頼むので、areka が繰り返すことはない）。
8. **「送らない」と記録する時点**: 次のトークが始まったときか、トークの終わりから 15 秒たったとき。推すのは両方の早い方。
9. **サーフェスの出どころ**: `ShownSurfaces` の有無で読む所を替える決めと、描けない面の答え。
10. **隠れているかの伝え方**: 毎フレームの届けに載せるか、`sync_seat` から送るか（7.2 節）。推すのは毎フレームの届け。
11. **許す名前の表**: `key-press-event` の決めに従い、先頭のタスクで有無を見て移す（8.1 節）。
12. **シェル・バルーンの切り替えと、切り替えの中止の後**: 待ちを続けるか取り消すか。切り替えの台詞を利用者が中断すると定常へ戻る（`change.rs` の `cancel_by_user_break`）。その台詞をふつうのトークとして数えるかも決める。
13. **パッシブモードの目印**: 判断の先頭に、`steady.rs:117-119` と同じ形の目印を置く。

## 12. 設計の段へ持ち越す調べもの

- **R1**: M1〜M7 の測り（Windows と SSP が要る）。設計には「外れたら直す所」を書き、測ることを最初のタスクに置く。
- **R2**: バルーンの切り替えと、スコープの付け外しの途中で、見えているバルーンの組が一時的に空になるか。なるなら、待ちが早く始まる。
- **R3**: 無い番号を `\s` で指した後の `current_surface_id`。
- **R4**: SHIORI だけの読み直しで、画面の側の台帳（`BalloonStatusLedger`）も新しくなるか。ならなければ、新しい kanade へ今の事実が届かない。
- **R5**: 「N・出ている」が前のバルーンのせいで出ないこと（3.3 節）。配線の段のテストで固定できるか。
- **R6**: 右クリックのメニューが開いている間も毎フレームの相が回るか。回らなければ、時間切れも空の組も、閉じるまで遅れる。

外の依存は足さない。

## 13. 次の手順

1. 要件の議論で、10 章の 3〜5 と 11 章の 4〜7 を決める。
2. `/kiro-design surface-restore-event` で設計を作る。案 B を元にし、8.1 節の「着地の順ごとの手順」を設計に写す。

## 14. 要件の議論の結果（2026-12-23）

議題 8 件は推奨どおりに決まった。11 章のうち次の 4 つは、設計で決め直さない。

- 4（空の台本）: 待ちを取り消すトークに数える。SSP の測りに M8 を足した。
- 5（画面に触れないトークの後に前のバルーンが消えたとき）: 送らない。
- 6（返事の台本が `\![raise]` で続けたトーク）: ふつうのトークとして数える。M3 と合わせて測る。
- 7（名指しで起こされた `OnSurfaceRestore`）: 2.3 の「返事」に含めない。

12 のうち、シェルとバルーンの切り替えでは待ちを続ける。切り替えの中止の後の扱いは設計で決める。

M2 の測りで「届く」と分かったら 2.2 を送る側へ変えるので、設計とタスクに切り替える道を残す。

## 15. 設計の段の調べと決め（2026-12-23）

- 種類: 既存の作りへの拡張（light discovery）。案 B を元にした。外の依存は足さない。
- 使ったスキル: `kiro-spec-design`（`design-principles`・`design-discovery-light`・`design-synthesis`・`design-review-gate`）、`japanese-writing`。
- コードを読んだだけで、ビルド・テスト・SSP の測りは実行していない。

### 15.1 12 章の残りの答え

| 番号 | 分かったこと | 根拠 | 設計への影響 |
| --- | --- | --- | --- |
| R1 | 測っていない | — | 最初のタスクに置く |
| R2 | バルーンの差し替えでは、出ていたバルーンは本当に消え、次の台詞で現れる。箱の文字は残る。一時的に空になる道が無いとは言い切れない | `frame/switch.rs` の `finish_balloon`、`BalloonVisibilityState::forget_scope` の説明 | また出たら数え直す決めにし、一時的な空でも出ているバルーンの上で送らないようにした |
| R3 | 解決できない番号では、表示も番号も変えない。`ShownSurfaces` の決めと同じ | `areka-emo-present/src/presenter/show.rs` の合成の失敗の腕 | 違いは描けない面だけ |
| R4 | SHIORI だけの読み直しでは `RuntimeWiring` が残り、台帳は新しくならない。トークの番号は 1 から振り直される | `areka-session/src/ghost_session_runtime.rs`、`reload.rs` の `wants_runtime_only` | `restart_stage_facts` で送り直し、前の kanade のトークを載せない |
| R5 | 誤って出うる。文字の合図は UI のメッセージで、始まりの知らせは別の線で届く。文字を進める相の後に両方が届くと、始まりだけが先に効く | `talk_lifecycle.rs`、`areka-emo-text/src/sink.rs`・`actor_held.rs`、`frame.rs` の相の順 | 全消しの発火時刻と始まりの時刻を比べる。3.3 節の「無い見込み」は取り消す |
| R6 | Win32 のメニューは World を借りずに出し、表示の間もフレームが回る | `areka/src/menu/trigger.rs:544`・`:590`、`wintf/src/runtime/tick_bridge.rs` の `run_async_tick` | 足すコードなし。WinUI の側は実機で見る |

### 15.2 設計の統合

- **一般化**: 要件 1.2〜1.5・2.2・2.7 は、どれも「あるトークのバルーンが出たか・いつ消えたか・トークがいつ終わったか」の 3 つで答えが決まる。1 つの型 `BalloonTalk` にまとめ、待ちの始まりを毎回そこから求める。順の場合分けが要らなくなった。
- **作るか、使うか**: 時刻は `TalkLifecycleSignal::TalkEnded { at }` が既に運んでいる。隠れているかは `ghost_swap::is_hidden`、組は `report_balloons` を使う。新しく作るのは、全消しの時刻の読み口だけである。
- **減らしたもの**: kanade に「待っている」状態を持たない。`TalkDone` を別に数えない。M2 が外れたときに要る欄（待ち時間）は、測るまで足さない。

### 15.3 前の章と変えた決め

> 今の形: `SessionHooks` は無い。隠れているかは、`areka-runtime` が `areka-interface` の `swap_board::is_hidden` を直に読む。

| 前の章 | 変えたこと | 理由 |
| --- | --- | --- |
| 9 章の「`ExecutionStateUpdate` に種類を足す」 | `KanadeMsg::Stage` を新しく作る | `status.rs` は `std` だけに依存すると決めている。`actor.rs` に増えるのは 1 行。ほかの設計が足す行（`sakura-time-critical` 1・`ondestroy-on-exit` 2・`currentghost-property-others` 2）と合わせても 994 行 |
| 11 章の 3「トークの終わりの分は次の `Tick` から数える」 | 画面の側の `ended_at` を使う | 次の `Tick` から数えると、始まりと送りの両方で最大 1 秒ずつ遅れる |
| 11 章の 10 | 毎フレームの届けに載せ、`SessionHooks::seat_hidden` から引く | 窓の印 `WindowHidden` と違い、門の無い席の扱いも `is_hidden` が持つ |
| 11 章の 12（中止の後） | 前のトークの待ちは戻さず、送り出しの台詞をふつうのトークとして数える | 別れの表情のまま残らない |

### 15.4 残る危険

- 毎フレームの相が増やす知らせで、「ほかの知らせが届いたら失敗」と書いた今のテストが赤になる。見つけた 3 本は設計に書いた。ほかにも在るかは、Windows でテストを回して確かめる。
- `actor.rs` は上限に近い。着地の順によっては、先に行を外へ移す。


## 16. 制限モードのギャップ分析（2026-12-23）

開発者は 2026-12-23 に、パッシブモードを別の spec へ分けず、この spec で作ると決めた。要件に 7〜12 を足し、2.8 を条件つきの文から実際の決めへ替えた。この章はその材料である。

- 調べ方: コード・正典の全文（`ukatech/ukadoc-spec` の `main` を `passive`・`induction`・`cantalk` で検索）・SSP のヘルプの全文・ninix-kagari の `lib/ninix/sakura.rb`・手元の検体の辞書・ほかの spec の文書を読んだ。
- ビルド・テスト・SSP の測りは実行していない。行番号はこのブランチの作業木の値である。

### 16.1 まとめ

- 正典の 17 個の制限のうち、areka に止める相手が在るのは 10 個。残りの 7 個は相手が無い（最小化・nar のダブルクリック・メール・ヘッドライン・オートチェンジ・アンインストール・コミュニケートボックス）。
- 抜け忘れると、終了も切り替えもできなくなる。SSP は「制限モード強制解除」で救う。areka に開発者用機能の設定は無いので、モードの間はいつも出す（要件 11）。
- **`design.md` の目印の位置では 2.8 を満たせない**。制限モードの間、`OnSecondChange` は NOTIFY になり、目印を置いた「204 が返った腕」を通らない。帳簿が残るので、モードを抜けた最初の 204 で、15 秒を過ぎた分を送ってしまう（16.3）。
- 規模は M から L になる。

### 16.2 制限と、今のコード

パスは `crates/` からの相対で書く。

| 正典の制限 | 今 | 場所 | 足りないもの | 要件 |
| --- | --- | --- | --- | --- |
| メニューの項目を制限する | 在る。項目ごとに `enabled` を持つ | 登記は `areka/src/menu/mod.rs:88`（`Frame`）・供給は各 `*_frame.rs`・灰色は `win32.rs:167` | 席のモードを読む口 | 10.1, 10.2 |
| ゴーストを切り替えられない | 在る。メニューの「ゴースト」（同じゴーストを選ぶと読み直しに当たる） | `menu/ghost_frame.rs:73`・入口は `areka-session/src/ghost_switch_entry.rs:107`（`ChangeOrigin::Manual`） | 同上 | 10.1 |
| 終了できない | 在る。入口は 4 つ（16.4） | `areka-session/src/seat_closing.rs:83`・`:128` | 利用者からの頼みだけを断る判定 | 10.1, 10.4, 10.5 |
| ネットワーク更新できない | 在る。利用者の入口はメニューだけで、定期の自動更新は無い | `menu/update_frame.rs:27`・`areka/src/update/desk.rs:524` | 席のモードを読む口 | 10.1 |
| ファイルのドロップを無視 | 在る。`OnFileDrop2`・`OnDirectoryDrop`・書庫のインストール | `areka/src/file_drop.rs:40` | 席を引いた直後の判定 1 つ | 10.3 |
| スクリプトブレークしない | 在る。普通のバルーンと箱の 2 つの入口 | `areka-input/src/user_break.rs:126`・`:253`・`:417`、`shell_box.rs:47` | 「話している最中」と組にした判定。話し終えた後は閉じられる（M12） | 9.1, 9.2 |
| 選択肢がタイムアウトしない | 在る。毎秒と、期限で 1 回だけ起こす線の 2 つが同じ関数を呼ぶ | `areka-kanade/src/schedule/steady.rs:551` | 判定と、抜けたときの期限の数え直し | 9.3, 9.5 |
| 吹き出しが時間経過で消えない | 在る。ドラッグと滞在の間は時間切れを止め、解けたら数え直す | `areka-runtime/src/balloon_visibility_wait.rs:216`・`:312` | 抑止の種類を 1 つ足す | 9.4, 9.5 |
| `OnSurfaceRestore` が来ない | この spec が作る | `design.md` の `surface_restore.rs` | 捨てる処理（16.3） | 2.8 |
| cantalk は常に false | 在る。`talk_active` から決める | `areka-kanade/src/schedule/events.rs:522` | 「話していないがトークできない」を表す値 | 8.1 |
| 最小化できない | **無い**。`\![set,windowstate,minimize]` は読めない値として記録される | `areka-runtime/src/window_state_cue.rs` | `tasktray-minimize` が足す | 範囲外 |
| nar のダブルクリック | **無い**。2 つ目の areka が起動の前に自分で入れ、イベントは送らない | `areka/src/install/startup.rs`・`procedure.rs` の `Raised::Unsent` | `double-boot-guard` が引き渡しを足す | 範囲外 |
| メールチェック・ヘッドラインセンス | **無い** | — | 足す spec は無い（`roadmap.md` の「起票しなかったもの」） | 範囲外 |
| オートチェンジ | **無い**。交代モードは表示の交代で、ゴーストを替えない | `areka-session/src/ghost_swap/` | 足す spec は無い | 範囲外 |
| アンインストール | **無い** | — | 足す spec は無い（同上） | 範囲外 |
| コミュニケートボックス | **無い** | — | Materia だけの制限なので、箱ができても止めない | 範囲外 |

一覧の外にある制限と知らせ:

| 項目 | 今 | 場所 | 足りないもの | 要件 |
| --- | --- | --- | --- | --- |
| `\![enter,…]`・`\![leave,…]` | 運ばれるが受け手が無い | `areka-runtime/src/consumer_ledger.rs:366` の並び | 受け口 1 つと、担当の表の 4 行 | 7.1, 7.2, 12.4 |
| `Status` の `passive`・`induction` | 語と並び順だけ在る | `areka-kanade/src/status.rs:183-185`・`:251` | 欄と導出の 2 行 | 8.3, 8.7 |
| `OnMouseDragStart`・`OnMouseDragEnd` | 目印だけ在る | `schedule/steady.rs:117` | 判定 | 8.4 |
| `\![raiseother]`・`\![notifyother]` の理由 | 受け口が在る | `schedule/other_ghost.rs:22`・`areka-session/src/other_ghost_failure.rs` | 結果と理由を 2 つずつ | 8.6 |
| `OnMinuteChange`・`OnHourTimeSignal` | `main` に無い。`minute-hour-events` が作る | 向こうの設計は `State::snapshot().talk_active` で見る | 8.1 と同じ値を読むこと | 8.2 |
| 「制限モード強制解除」 | 無い。`leavepassivebutton.caption` は語彙だけ | `schedule/resources.rs:42`・`menu/captions.rs`・`menu/layout.rs` | 枠・許す名前・項目名 | 11.1〜11.3 |

### 16.3 気をつけること

1. **2.8 の捨てる処理**: 判断を `on_tick`（`steady.rs:702`）で行うか、NOTIFY で送る刻みからも呼ぶ必要がある。モードの間は帳簿を見て、15 秒たっていたら `not_sent`（`passive` か `induction`）を記録して空にする。
2. **`talk_active` を流用しない**: `talk_active` を真にすると、`Status` に `talking` が載り、外から見た状態も「話している」になる。Reference3 と GET・NOTIFY だけを決める別の値（`talk_playable`）を `ExecutionSnapshot` から計算する。`events.rs` は 1,000 行ちょうどなので、`:523` の 1 行を置き換えるだけにする。
3. **`snapshot_without_talk` にもモードを載せる**（`types.rs:376`）。モードはトークに属さない。インダクションモードの間の `OnClose` でも `induction` が載る。
4. **期限の数え直し**: 選択肢の期限は `ArmChoiceWake` で 1 回だけ起こす。モードの間に起きた分は捨てるので、抜けたときに期限を決め直し、もう一度頼む。頼まなくても毎秒の判定で動くが、最大 1 秒遅れる。
5. **バルーンの数え直し**: 今の抑止は、計測が立つ前に解けたときは「話し終えた時刻」から数える（`balloon_visibility_wait.rs` の `released` の分岐）。モードの間も計測は立つので、抜けた時点から数え直す 9.5 と合う。
6. **入る瞬間の行き違い**: モードを知らせのメッセージで運ぶと、kanade が知るまでに `OnSecondChange` が GET で 1 回出て、返事の雑談が割り込みうる。置き場を共有すれば、処理する時点の値で決まる（16.5）。
7. **SHIORI だけの読み直し**: UI の側の `RuntimeWiring` は残る（15.1 の R4）。モードを UI の側の表だけに持つと残り、7.4 に反する。受け口は `boot_runtime` のたびに作り直されるので、そこで置き場を新品にすれば消える。
8. **「すべて終了」**: `request_close_all` は全席を降ろす印を先に立て、交代モードを止めてから各席へ送る（`seat_closing.rs:128`）。残る席が在るときは、印と交代モードを元に戻す処理が要る。残す席が在ることを先に数えるのが安全である。
9. **メニューを開いた後の変化**（10.2）: `enabled` は開いた時点の値で、選ばれた動作は後で走る。動作の側でも同じ判定を通す。

### 16.4 終了の道と、残す道

| 道 | 入口 | パッシブモードの間 | 根拠 |
| --- | --- | --- | --- |
| メニューの「終了」（通知領域からも同じ） | `menu/mod.rs:484` → `request_close` | 断る | 正典の「終了できない」 |
| メニューの「すべて終了」 | `menu/close_all_frame.rs` → `request_close_all` | そのゴーストのメニューでは断る。ほかのゴーストのメニューからは、そのゴーストを残す | 【仮 M15】 |
| ゴーストの窓への閉じる要求（Alt+F4） | `areka-session/src/app_exit.rs:305` | 断る | 【仮 M15】 |
| タスクバー・`taskkill`（`/F` なし） | `app_exit.rs:351` | そのゴーストを残す | 【仮 M15】 |
| 台本の `\-`・MCP から頼んだ台本 | kanade の `to_unloading_quit` | 通す | 「さくらスクリプトで実行した場合は可能」 |
| OS のセッションの終了 | `areka-session/src/session_end.rs:69` → `ForceQuit` | 通す | OS は待たずにプロセスを終わらせうる。止めても記憶が失われるだけである |
| 強制退避（Ctrl+Shift+左ダブルクリック） | `areka-input/src/lib.rs:588` | 通す。中断の判定より前に見るので、足すコードは無い | 固まったゴーストから抜ける口 |
| SHIORI の失敗・手伝いの死 | `on_seat_stopped` | 通す | 残しても何もできない |

インダクションモードの間は、どの道も止めない。

### 16.5 実装の案

**案 A: `\![enter,nouserbreakmode]` と同じ形**。受け口が線で UI へ送り、UI の旗を `ExecutionStateUpdate` で kanade へ知らせる。

- 良い点: 前例がそのまま使える。
- 悪い点: kanade が遅れて知る（16.3 の 6）。UI の表に残る（同 7）。UI と kanade に写しが 2 つできる。

**案 B: 実行系ごとの共有の置き場**（推す）。受け口がタグの時点で置き場へ書き、kanade はメッセージを処理する前に写し、UI は席から同じ置き場を読む。強制解除は UI が同じ置き場を消す。

- 良い点: 真実が 1 か所。起こすたびに新品になるので、7.4 が型で守られる。`sakura-time-critical` の `TalkProgressCell` と同じ考え方で、`actor.rs` に増えるのは 1 行。
- 悪い点: 席から置き場を引く口が UI の側に要る。

**案 C: kanade が持ち、UI は問い合わせる**。UI の判定（メニュー・ドロップ・中断・時間切れ）が毎回返事を待つことになるので採らない。

形は、2 つの旗の組（パッシブ・インダクション）と、それに問う関数にする。例: `restricts()`（どちらかに入っている）・`holds_timeouts()` と `refuses_exit()`（パッシブだけ）。各所が旗を直に見ないようにすれば、測りで M10 や M14 が外れても、直す所は 1 つで済む。

### 16.6 ファイルの行数

| ファイル | 今 | 増える分（案 B の見込み） | 余裕 |
| --- | --- | --- | --- |
| `areka-kanade/src/actor.rs` | 988 | 1（写す行）。`Stage` の 1 と、ほかの設計の 5 を足して 995 | 乏しい |
| `areka-kanade/src/schedule/events.rs` | 1,000 | 0（1 行の置き換え） | 無い |
| `areka-runtime/src/balloon_visibility_phase.rs` | 973 | 3〜5（抑止の観測） | 乏しい |
| `areka-kanade/src/schedule/steady.rs` | 935 | 10〜15。`sakura-time-critical` の 6 と合わせて 956 前後 | 在る |
| `areka/src/update/desk.rs` | 839 | 0（判定は `update_frame.rs` に置く） | 在る |
| `areka-session/src/seat_closing.rs` | 637 | 40 | 在る |
| `areka/src/menu/mod.rs` | 500 | 10（枠と「終了」の判定） | 在る |
| `areka-input/src/user_break.rs` | 459 | 20 | 在る |
| `areka-kanade/src/status.rs` | 387 | 15 | 在る |
| `areka-kanade/src/schedule/other_ghost.rs` | 119 | 15 | 在る |

新しいファイルの見込み: 旗の型と置き場（kanade）・受け口（runtime）・kanade の判定・強制解除の枠（areka）と、それぞれのテスト。

### 16.7 ほかの spec との境目

| 相手 | 状態 | 境目 |
| --- | --- | --- |
| `sakura-time-critical` | タスクまで承認済み・未実装 | `on_mouse` の先頭・`other_ghost.rs`・`status.rs`・`other_ghost_failure.rs`・`actor.rs` の同じ所に触る。置き場は分ける（区間はトークに属し、モードは属さない）。同時に実装しない。向こうの `design.md` はパッシブモードの目印を書き直す予定なので、先に着地した側に合わせる |
| `minute-hour-events` | 設計中（別のブランチ）・範囲外に「パッシブモード。areka にはまだ無い」と書く | `talk_active` を直に読むので、後に着地した側が `talk_playable` へ替える。`OnHourTimeSignal` は、向こうの「再生できるまで待つ」の決まりで、モードを抜けた後に届く |
| `tasktray-minimize` | brief だけ | 利用者の最小化だけを、パッシブモードの間だけ止める |
| `double-boot-guard` | brief だけ | 引き渡された `--install` のイベントを、制限モードのゴーストへ送らない |
| `balloon-markers` | タスクまで承認済み | `\![enter,onlinemode]` は別の受け口。寿命の決め（読み直しと切り替えで終わる）は 7.4 と同じ |
| `parallel-visual-script` | 開発中 | パラレルの範囲に書けない指令は捨てる仮の設計なので、4 つの綴りも捨てられる。足すコードは無い見込み |
| `popup-menu-shell-look` | brief だけ | 灰色の項目は、今の `enabled` をそのまま描けばよい |
| `sstp-receive` | brief だけ | 正典は、外から来た台本がモードに入ることを禁じていない。`script_restriction.rs` に行を足さない |

相手の文書は、この段では直せない（`docs-only.md` の範囲）。この spec の実装の PR で書き足す。

### 16.8 見積もり

| 部分 | 規模 | 理由 |
| --- | --- | --- |
| 出入り・置き場・`Status`・イベントの抑え | S〜M | 前例が在る |
| 中断と時間切れ | M | 数え直しの場面が多い |
| メニュー・ドロップ・終了・強制解除 | M | 入口が多く、「すべて終了」の途中で残す処理が新しい |
| 測り M9〜M17・実機・台帳 | M | Windows と SSP が要る |

全体で **L**（制限モードを足す前の見立ては M）。足すタスクは 8〜12 の見込み。危険度は中で、いちばん大きいのは「終了できなくなる」バグと「すべて終了」が途中で止まるバグである。要件 11 のテストを、10.4・10.5 の制限より先に書くとよい。

### 16.9 設計で決めること

1. 置き場の形（案 B）と、kanade・UI のそれぞれがどこで読むか。
2. 2.8 の捨てる処理をどこから呼ぶか。`design.md` の `after_idle_second` の目印は書き直す。
3. `talk_playable` の置き場と、`minute-hour-events` とのつなぎ方。
4. 選択肢とバルーンの数え直し。モードに入って抜けることを 1 フレームのうちに済ませる台本でも数え直すか。
5. 終了を断る判定を `request_close` の中に置くか、入口ごとに置くか。`request_close_all` で残す席が在るときの、印と交代モードの扱い。
6. 強制解除の枠を、並びのどこに置くか（推すのは「終了」のすぐ上）。モードの外で出さないために、供給関数が「出さない」を返せる形が要る（今の供給関数は必ず項目を返す）。
7. 強制解除とほぼ同時に台本の `enter` が効いたときの順。後に書いた方が勝つ、でよいか。
8. 実装の順。`OnSurfaceRestore` の分と制限モードの分は、2.8 のほかは独立しているので、並べて進められる。

### 16.10 `design.md` に残っている古い記述

この段では `design.md` を直していない。次の所が、新しい要件と食い違う。

- Non-Goals の「パッシブモードを作ること」、Revalidation Triggers の「パッシブモードへ入る道ができる」。
- Requirements Traceability の 2.8「`after_idle_second` の目印」と、`Due` の前に目印を置く段落。
- 「文書」の「パッシブモードが無いこと」、「設計の議論で決まったこと」の 6 の「目印だけを置く。受け取る spec はまだ無い」。
- 「タスクの順」と規模の M。

### 16.11 要件の議論の結果（2026-12-23）

制限モードの議題 13 件は、すべて推奨どおりに決まった。

- 引き受けない制限 7 個は、止める相手が今の areka に無いので、範囲に記録するだけとする。`tasktray-minimize` と `double-boot-guard` の分は「後に着地した側がつなぐ」ことを、この spec のタスクにも 1 つ残す。
- M12（話し終えたバルーンを閉じられるか）・M15（選べなくする項目と終了）・M16（クリックと撫で）は、SSP の測りと違えば、要件と設計を SSP に合わせて直す。最初の測りのタスクに明記する。
- 交代モードはゴーストを替えないので、オートチェンジに当たらない（確定）。
- `currentghost-property-others`・`minute-hour-events`・`sakura-time-critical` の文書は直さない（文書だけのウェーブの約束）。書き足す文は `design.md` の「相手の設計へ書き足す文」に置き、次の棚卸で渡す。

## 17. 制限モードを足した設計の調べと決め（2026-12-23）

- 種類: 既存の作りへの拡張（light discovery）。`design.md` に要件 7〜12 と、書き直した 2.8 を足した。`OnSurfaceRestore` の分の決めは変えていない。
- 使ったスキル: `kiro-spec-design`（`design-discovery-light`・`design-synthesis`・`design-review-gate`）、`japanese-writing`。
- コードと文書を読んだだけで、ビルド・テスト・SSP の測りは実行していない。

### 17.1 16.9 の答え

| 番号 | 決め | 根拠 |
| --- | --- | --- |
| 1 | 案 B。置き場は `KanadeConfig` の既定値が作り、`areka-ghost` が受け口と `GhostRuntime` へ、`areka-session` が `RuntimeWiring` へ渡す | `GhostBootOptions` は全部の欄を書いて組まれる。`ghost_session.rs` の `boot_wired` は `GhostRuntime` と `RuntimeWiring` の両方を持つ |
| 2 | `on_tick` が毎秒呼ぶ `discard_in_mode`。15 秒と次の `Tick` の間に抜けた場合は、抜けた時刻で見分ける | 定常の NOTIFY の返事は `on_shiori_reply`（`schedule/mod.rs:707`）で終わり、204 の腕を通らない |
| 3 | `ExecutionSnapshot::talk_playable`。`time_events::begin` もこれを読む | `events.rs` は 1,000 行なので、1 行の置き換えで済む形にした |
| 4 | 数え直しは、選択肢は抜けた時刻から、バルーンは抑止が解けたフレームから。1 フレームで出入りする台本のための仕組みは作らない | 計測も選択肢の待ちも、台本が `enter`・`leave` を出せる間は立っていない。立っている間に抜けさせるのは、強制解除と SHIORI だけの読み直しだけ |
| 5 | 「終了」は `request_close` の先頭。「すべて終了」は印を立てる前に席を分ける | メニューと Alt+F4 が `request_close` を通る。印を立てたままにすると、`refusal_all` が以後の頼みを捨てる |
| 6 | 「終了」のすぐ上。`register_optional` を足す | 今の `Supplier` は必ず `MenuItem` を返す |
| 7 | 後の方が勝つ | 台本を止めない（11.2） |
| 8 | 土台の後は並べて進める。抜け出す道のテストを、終了の制限より先に置く | 16.8 |

### 17.2 新しく分かったこと

- **引き継いだ選択肢の帳簿には期限が無い**（`choice_carry.rs` の `settle`・`reached: false`）。数え直しは、区切りに着いた帳簿だけに当てる。当てないと、着く前に期限が立つ。
- **数え直しは `step` の先頭に要る**。出口に置くと、抜けた直後の `Tick` が古い期限で `OnChoiceTimeout` を送る。
- **画面の更新は眠る**（`visibility_wake` は、抑止の間で期限を過ぎていれば起床を預けない）。強制解除は、自分で起床を立てる必要がある。台本の `leave` では、計測が立っていないので要らない。
- **話しているかどうかは `UserBreakWiring::talking` が持つ**。選択肢の待ちの間も真なので、9.1 と 9.2 をこの 1 つで分けられる。
- **`OnCloseAll` は、正典では「SSP自体が終了する際に発生」**（[OnCloseAll](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnCloseAll)）。残す席が在るときの「すべて終了」では送らない。`CloseScope::One` を使うと、周りへの `OnOtherGhostClosed` と名簿の書き方も「1 体の終了」に揃う。
- **`popupmenu.visible` が `0` のゴースト**では、右クリックで強制解除へ届かない。通知領域のアイコンのメニューは表示可否を問わない（`menu/trigger.rs:95`）ので、そこから解除できる。
- **`actor.rs` の行数の見積もりを直す**: 16.6 の 995 行には `timer-raise-directives` の 5 行と `makoto-dll-host` の数行が入っていない。全部を足すと 1,000 行を超えるので、超える側が先に行を外へ移す。
- `user_break_tests.rs` は 972 行なので、中断のテストは新しいファイルに置く。
- `minute-hour-events`・`sakura-time-critical` の `design.md` と、`currentghost-property-others` の相手の表には、つなぎ方がもう書いてある。`tasktray-minimize` と `double-boot-guard` は `brief.md` だけで、まだ書いていない。

### 17.3 設計の統合

- **一般化**: 17 個の制限のうち相手の在る 10 個は、どれも「今どのモードか」だけで決まる。1 つの写し `RestrictionState` と、問いの関数にまとめた。
- **作るか、使うか**: 受け口は `ScriptRaiseCueSink`、置き場は `sakura-time-critical` の `TalkProgressCell`、バルーンの見送りはドラッグの抑止と同じ形を使う。新しい仕組みは、「出さない」を返せるメニューの登記の口だけである。
- **減らしたもの**: 画面から kanade への知らせ、バルーンの側の「抜けた回数」、強制解除の後に kanade を起こす頼み、`\t` の区間と共通の抑えの仕組み。

### 17.4 残る危険

- M9〜M17 は未確認である。
- 「すべて終了」の途中で残す処理は、席の止まりの判定の中でいちばん込み入った所に入る。残す席が無いときの道を変えないことを、今の `seat_closing_*` のテストで守る。
- WinUI3 のメニューで、灰色にした見出しの子が開かないことは、実機でしか確かめられない。

## 18. 検証の指摘と、決まったことの反映（2026-12-23）

`design-validation.md`（第 2 回）の指摘 3 件と m1〜m9、親セッションが承認した決めを、`design.md` と `requirements.md` に入れた。要件は 8.8・10.8・10.9・11.7 を足し、10.5 を広げた。コードを読んだだけで、ビルド・テスト・測りは実行していない。

### 18.1 交代モード（`areka-session/src/ghost_swap/`）

- **16.11 の「交代モードは制限モードでも止めない」は取り消した**。隠れたゴーストが画面へ戻る道は、台本を始めて列に並ぶこと・名指し・空いた番の 3 つである（`board.rs` の `admit`・`turn_due`・`fill_vacancy`）。モードの間は `OnSecondChange` が NOTIFY になり、最初の道が無くなる。どちらのモードでも同じなので、2 つとも待たせる。
- **止めるだけでは足りない**。列から始まる台本と雑談は `StartKind::WhenIdle` で、ほかの席が待っていると `admit` が後ろに並べる。待たせている間は、表示中の席の開始を先に選ぶ必要がある。
- **置く所は `Board::turn_due`**。門（`gate.rs` の `SeatGate::change`）も同じ関数で番の変化を見て進行役を起こす。`director.rs` の `blocked` に理由を足す形では、列の先頭がほかの席のままで、表示中の席の台本が出ない。
- **旗が古くても進む**。旗を書くのは進行役だけだが、台本の出入りの後には必ずトークの終わりが来て、番が `Playing` から変わるので、進行役が起きて写し直す。強制解除は `TickWaker` で起こす。
- 名指しの切り替え（`handover::to_running`）を頼めるのは、表示中の席だけである。隠れた席は、自分の台本の `\![change,ghost]` では戻れない。

### 18.2 抜け出す道

> 今の形: 届く道が在るかは、`areka-session` の `restriction::leave_reachable` が、窓の見え方と `areka-interface` の `TooltipAvailability` から答える。口は足さない。

- 通知領域のアイコンは、土台が `Usable` のときだけ出る。`reactor_show::foundation_state` が答えるので、`trigger.rs` の `ask` で読める。`&mut World` が要るため、結線を借りる前に読む。
- `areka-session` は、土台も OS の窓の見え方も知らない。本体の口の束 `BodySystems` に欄を 1 つ足す。全部の欄を書いて組むのは、`main.rs`・`NO_BODY`・`body_systems_tests.rs` の `RECORDING` である。
- 強制退避とメニューの解放を受けるのは、キャラクターの窓だけである（`areka-input/src/lib.rs:568`・`menu/mod.rs` の `attach_release_handlers`）。届く道が在るかは、キャラクターの窓だけで見る。

### 18.3 一部を残す「すべて終了」

- `close_hidden` は理由 `CloseReason::UserAll` を直に書いている（`seat_closing.rs:401-409`）。終わり方だけを替えても、`OnCloseAll` が届く。
- 結線の在る席を先に止まりかけにしても、隠れた席が 2 つ以上あると、1 つ目を降ろす知らせが 2 つ目へ届く。`recipients` が外すのは止まりかけの席だけだからである。隠れた席と結線の無い席も、降ろす前に全部を止まりかけに数える。席を忘れるときに `forget_closing_seat` が消すので、印は残らない。
- 10.9 の席はパッシブモードなので、`request_close` を通すと断られる。判定を除いた中身を `close_one` に切り出す。

### 18.4 `double-boot-guard` とのつなぎ

- 向こうの設計は、NAR を `seat: front_seat` の `InstallOrder` で出す。席を `None` にすると `order_seat` が起動の席へ当てるので、イベントは止まらない。
- `install/worker.rs` の `raise` は、返信端が落ちると `Raised::Closed`、`RaiseOutcome::NoReply` なら `Raised::NoReply` と読む。前の方は手続きを止める。イベントだけを止めるには `NoReply` を返す。

### 18.5 規模

規模は L のまま。1 本ずつの分け方は `tasks.md` に従う。
