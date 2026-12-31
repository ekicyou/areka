# ギャップ分析: overlap-offscreen-events

- 調べた日: 2026-12-23（`main` の `e501787` に spec の初期化のコミット `0cf4f89` を足した時点）
- 調べ方: コードと、`main` に在る設計を読み、ukadoc を引いた。Linux のコンテナなので、ビルド・テスト・窓の動き・SSP の測りはどれも実行していない。確かめられなかった点は「未確認」と書いた。
- この文書は決定ではなく、要件の議論と設計の材料である。
- パスは、断りが無ければ `crates/` からの相対で書く。

## 1. まとめ

- **材料はほぼ在る。** 窓の位置（`WindowPos`）、作業領域（`MonitorSnapshot`）、動いている移動（`TimedWindows`）、席ごとの kanade への送り口、返事が今の台本を置き換える決まりが、どれも `main` に在る。
- **重ね合わせた絵の外形は、GPU を読み戻さずに計算できる。** 画像ごとの透明でない矩形は、焼いた後も `AtlasTable` に残る。今描いている計画 `DrawPlan` は、どの画像をどこに置くかを持つ。2 つを合わせると、外形を囲む矩形が CPU だけで出る。ただし、下の絵を消す重ね方（`reduce` など）では実際の外形より大きくなりうる。
- **ふだんの約 2 秒の判定は、フレームを新しく起こさずに済む見込みである。** tick の門は、何も無くても画面更新 30 回に 1 回は回る（60 Hz で約 0.5 秒）。移動の間は、今も毎フレーム起きている。
- **前に知らせた内容の置き場が、設計のいちばん大きな分かれ目である。** 画面側（`RuntimeWiring`）に置くと、SHIORI だけの読み直しで消えず、要件 9.5 を満たすために消す道が別に要る。kanade に置くと、作り直しで自然に消え、送れない時期も同じ所で分かる。
- **要件で直すか決めたい点**が 7 つある（6 節）。大きいのは、再生中のアニメーションのコマを外形に入れるか（2.1）、同時に送る 4 つのイベントの返事が互いに置き換え合うこと（1.8 と 1.10）、`parse_kv` では 3.4 と 3.6 を満たせないこと。
- 規模は **L**、リスクは **Medium**。

## 2. 今のコード

### 2.1 絵の外形の材料

| 調べたこと | 結果 | 根拠 |
| --- | --- | --- |
| 画像 1 枚の透明でない矩形 | α が 1 以上の画素を囲む矩形を、焼くときに求める。左上は `Placement.trim_offset`、大きさは `uv_rect` に残り、`AtlasTable::entry(id).placement` で読める。全部透明なら `None` | `areka-emo-atlas/src/trim.rs:44`〜・`table.rs:70-87` |
| 今描いている絵の並び | `EmoPresenter::shown_plan` が `DrawPlan` を返す。項は絵・黒い塗り・入れ子のまとめで、置き場・大きさと反転・不透明度・重ね方を持つ。隠すと `None` | `areka-emo-present/src/presenter/looks.rs:195`・`areka-emo-compose/src/draw_plan.rs:58-105` |
| 計画に入る絵 | サーフェス・着せ替えに加えて、**再生中のアニメーションの今のコマ**も入る（合成の入力が `surface_id`・`binds`・`pattern` の 3 つ） | `areka-emo-compose/src/lib.rs:153-190` |
| コマを除いた計画 | `Composer::plan` に空の `PatternState` を渡せば組める。CPU だけの計算 | 同 `:193`・使用例 `presenter/snapshot.rs:201-220`（`compose_alone`） |
| 近い計算 | 重ねる画素の上限を数える `plan_cap.rs` の `op_area` が、`trim_offset` と `uv_rect` と `fit` から命令ごとの矩形を求めている。入れ子の倍率も掛ける。ただし crate の中だけで使え、和集合は取らない | `areka-emo-compose/src/plan_cap.rs:121-145` |
| 切り抜き | 外形の左・上へ出た絵は、窓の原点で切れる。外形の矩形は `DrawPlan.extent` で切る必要がある | `plan_extent.rs:25-31` |
| 画素を読む道 | `read_back`・`last_shown`・`compose_alone` は、画面の外で描いて BGRA を返す。GPU の描画と読み戻しを UI スレッドで行う。合成メモの項ごとに控えが残る | `presenter/read.rs:296`・`snapshot.rs:175-220` |
| 倍率と裏返し | 窓の物理の大きさは `target_physical_size`。タグの倍率は横・縦・負の値（裏返し）を持つ | `read.rs:155`・`tag_scale.rs` |
| 見えているか | `\s[-1]` は `current_surface_id` が `None`、`target_visible` が偽。倍率 0 は `TagScale::has_zero_axis`。不透明度は `PresentTarget.opacity` に在るが、読む口が無い | `read.rs:238,285`・`presenter/target.rs`・`hub.rs:139` |

配置の測り（`areka-placement/src/measure.rs`）は、起動の前に大きさを知るための使い捨ての読み込みである。採寸の後に絵の表を捨てるので、判定には使えない。判定の外形は、表示の層（`EmoPresenter`）が持つ `EmoWorld` と `AtlasTable` から求める。

「アニメーションを含めた外形」を求める関数は無い。近い物は 2 つあるが、どちらもそのままでは使えない。

| 関数 | 数える範囲 | 足りない点 |
| --- | --- | --- |
| `plan_extent.rs` の `walk_extent` | 1 つの面の element と、`bind`・`always`・hover のコマ | 抽選で動くまばたきなどを数えない。画像は原寸で数え、透明な所を除かない |
| `plan_bounds.rs` の `shell_bounds` | シェルの**全部の面**の、全部のアニメーション | 面ごとの答えを返さない。原寸で数える |

2 つが共有する走査 `outline_walk::walk` は、面ごとの寄与を閉包で受け取る。「1 つの面の全部のコマを、透明でない矩形で数える」閉包を足せば作れる。

### 2.2 位置・作業領域・移動

- **位置**: キャラクターの窓は `CharWindowMarker` を持ち、左上は `WindowPos.position`（物理ピクセル）。席の窓は `seat_windows` から引ける。
- **作業領域**: `MonitorSnapshot.work_areas`（物理ピクセル・列挙順）。毎フレームの頭で、変わったときだけ差し替わる（`areka-runtime/src/frame/work_area_sync.rs`）。要件 2.7 の作業領域の分は、判定のたびに読むだけで満たせる。
- **動いている移動**: 席ごとの `RuntimeWiring.timed`（`TimedWindows`）の `moves: BTreeMap<u32, MoveFlight>`。`MoveFlight` は `mode`（`--event=` の ID を持つ）と `dest.ignore_sticky_window` を持つ。どちらも非公開で、一覧を読む口が無い（`frame/timed_window.rs`・`timed_move.rs:88-100`）。
- **組の相方**: 途中のフレームでも `follow_sticky_move` が相方を動かす。相方の一覧は `StickyGroupLedger::partners_of`（`areka-placement/src/follow/sticky_follow.rs:196-204`）。
- **終わった移動**: 相 15b の `Advanced.ended` に `MoveEnded` が並び、`send_move_finished` が使い切る。判定へ渡す写しが要る。時間を書かない移動の終わりも同じ列に入る（`land_instant`）ので、要件の「移動」と見分ける印も要る。
- **シェルの切り替えで捨てた移動**は、終わりの種を作らない（`timed_move.rs` の `drop_for_shell_switch`）。

### 2.3 フレームの順と、起こし方

`frame_system`（`areka-runtime/src/frame.rs:193`〜）は、作業領域の同期 → 席ごとの相（22 相）の順に回る。席の結線は 1 つずつ取り出されるので、相の中からはほかの席の `EmoPresenter` を読めない。全部の席を同じ時刻で見る判定（要件 2.8・6）は、**席の繰り返しが終わった後**に置くのが素直である。

門について確かめたこと:

- areka は門を既定で有効にする（`areka/src/tick_gate_config.rs` の `TICK_GATE_DEFAULT`）。
- 旗も期限も無ければ tick を省くが、画面更新 30 回ごとに 1 回は回す（`wintf/src/ecs/world/tick_gate.rs:53` の `TICK_HEARTBEAT_FRAMES`）。120 Hz で約 0.25 秒、60 Hz で約 0.5 秒。
- 移動が残っている間は、相 15b が毎フレーム `TickWaker::wake()` を呼ぶ（`timed_window.rs:652`）。

したがって、「回った tick で、前の判定から 2 秒（移動の間は 100 ミリ秒）経っていれば判定する」形なら、起こす回数は増えない。ふだんの間隔は 2.0〜2.5 秒ほどに揺れる。画面が消えている間の動きは未確認。

### 2.4 kanade への送り方

> 今の形: `SessionHooks` と `hooks.rs` は無い。席の値は `areka-interface` の `seat_ghost`（`seat_kanade` ほか）と `swap_board`（`withholds_events`）から読み、席の値の書き換えは `areka-runtime` の `frame/switch.rs`、記憶の投函は `last_skin.rs`。

| 道 | 今の決まり | この spec での使い勝手 |
| --- | --- | --- |
| `KanadeMsg::RaiseEvent` | 許可表に在る名前だけ送る。起動・終了・切り替えの途中は `warn!` を 1 行残して捨てる（`areka-kanade/src/schedule/change.rs:88-118`）。返信端を付ければ `NotSteady` などが返る | 動くが、送れない時期に 2 秒ごと・100 ミリ秒ごとに試すと `warn!` が並ぶ。前に知らせた内容を確定するには、返信を待つ作りが要る |
| `KanadeMsg::MoveFinished` | 運行表の腕が、送るかどうかを自分で決める（`schedule/move_complete.rs`） | 専用の伝言を足すときの手本 |
| `KanadeMsg::ExecutionState` | 今の状態の写しを更新するだけ。相を問わず受ける（`schedule/mod.rs:438`・`status.rs:275-315`） | `OnSecondChange` の Reference1・2 の手本 |

- **ほかのゴースト**: `SessionHooks::kanade(world, seat)` が、席ごとの送り手を返す。画面側が全部の席へ直に送れるので、ゴースト間の中継は要らない。本体側の名前は `GhostSeatNames.sakura_name`、起動した順は `GhostSeatIndex::in_boot_order`（`areka-placement/src/seat.rs`）。
- **交代モードで隠れた席**: 今の `events_withheld` は「隠れていて、台本が順番待ち」の席だけで真になる（`areka-session/src/ghost_swap/mod.rs:78-88`）。要件 6.11 の「隠れている席の全部」には足りない。隠れた席の窓には wintf の印 `WindowHidden` が付く（`ghost_swap/windows.rs:53`）ので、画面側はこれを読めば口を足さずに見分けられる。
- **起動の挨拶の間か**: 知っているのは kanade だけである。挨拶のトークは `BOOT_GREETING_ORIGIN` の印を持ち、`schedule/sstp.rs:105-113` の `accepts` が同じ見分けをしている。
- **`OnSecondChange`**: Reference1・2 は固定値（`events.rs:98-103`）。`ExecutionSnapshot` に「`offscreen`／`overlapping` を追加する」という差し込み口のコメントがある（`status.rs:249-250`）。

### 2.5 同期の `\![move]` の途中の返事

コードを読む限り、正典の動きに今のままで合う。

1. 待っている台本は、kanade では再生中のトークである。新しいイベントの返事は `value_replaces_active_talk` が真を返すので、今のトークを置き換える（`schedule/events.rs:333`・`steady.rs:811-823`）。
2. 置き換えは移動を止めない。トークの番号で移動を終わりへ飛ばすのは、利用者の中断だけである（`balloon_visibility_phase.rs:121`）。仮の答え M12 の「続く」は、コードと合う。
3. 置き換わった後に移動が終わると、`--event=` の知らせは「待っていたトークはもう今のトークでない」として送られない（`schedule/move_complete.rs:60-63`）。
4. 返事の `\![moveasync,cancel]` は、同期で始めた移動も止める（`timed_window.rs` の `cancel_move`）。

4 つを通しで動かすテストは無い（`areka/src/runtime_tests/timed_window_integration_tests.rs` は `OnMoveComplete` の道だけ）。要件 11.3 で足す。実行しての確かめは未了。

### 2.6 descript とオプション

- `parse_kv` は `BTreeMap` を返し、行の前後を捨て、同じキーは後の行で上書きする（`areka-parsers/src/kv/parse.rs`）。行の番号を持つ `parse_kv_with_line` は crate の中だけで使える。これも同じキーの前の行を捨てる。
- `DescriptSource` は 2 つの KV だけを持ち、文面を捨てる（`areka-placement/src/source.rs:93-103`）。
- 4 つの層の手本は `seriko.alignmenttodesktop`（`config.rs:219-223`）。シェルの切り替えは `build_placement_config` を呼び直し、`zorder_raw`・`sticky_window_raw` を結線へ入れ直す（`frame/switch.rs:750-754`）。
- `--option=` は `named_fields` が読む（`move_cue_args.rs:190-199`）。`force-overlap-events` の 1 語を足すだけで警告は消える。

## 3. 要件と今のコードの対応

印: **在** そのまま使える ／ **足す** 今の形に足す ／ **無** 新しく作る ／ **制約** 今の作りが形を縛る ／ **未知** 測りか調べが要る

| 要件 | 今のコード | 印 |
| --- | --- | --- |
| 1.1〜1.7・1.10 知らせ | 送り口は在る。差の判断と Reference の組み立ては無い | 無 |
| 1.8・1.9 返事の再生 | `value_replaces_active_talk` | 在 |
| 2.1 外形 | `shown_plan` と `Placement` から計算できる | 無（材料は在）・未知（M1） |
| 2.2 50 未満の外形 | 近い走査は在るが、答えが違う | 無・未知（M2） |
| 2.3〜2.5 重なりと見切れ | 矩形の型 `RectPx` は在る。「全部の作業領域の和に収まるか」の計算は無い。今の `work_area_for_window` はモニタ 1 枚を選ぶ | 無・未知（M3・M8） |
| 2.6 見えないキャラクター | 不透明度を読む口だけ無い | 足す |
| 2.7 変わった後の絵と作業領域 | どちらも毎回読める。外形を覚えるなら捨てる条件が要る | 在 |
| 2.8 同じ時刻 | 席の繰り返しの後なら満たせる | 制約 |
| 3.1〜3.3・3.5・3.7 縮小率 | 4 つの層と読み直しの手本が在る | 足す |
| 3.4・3.6 行の前後・無効な行 | KV では分からない | 無・制約 |
| 4.1・4.2・4.4・4.5 周期 | 時計と起こし方は在る | 足す |
| 4.3・5.5 終わりの判定 | `MoveEnded` は在るが、判定へ渡らない | 足す |
| 5.1〜5.4 Reference2・3 | 移動の一覧を読む口が無い | 足す |
| 5.6〜5.8 止める・途中の返事 | 2.5 節 | 在（通しのテストは無） |
| 6.1〜6.10 全体のイベント | 席・名前・送り手は在る | 無 |
| 6.11 隠れた席 | `WindowHidden` で見分けられる | 足す |
| 7.1〜7.6 オプション | 1 語を足す | 足す |
| 8.1〜8.3・8.5 `OnSecondChange` | 差し込み口が在る | 足す |
| 8.4 ほかの時間のイベント | `minute-hour-events` は未着手 | 制約 |
| 9.1・9.3 送れない時期 | `drop_reason` は在る。「変えずに残す」は前の内容の置き場しだい | 足す・制約 |
| 9.2 挨拶の間 | kanade だけが知る | 制約 |
| 9.4・9.5 空から始める | 画面側の結線は SHIORI だけの読み直しで残る（`frame/wiring.rs:92-93` のコメント） | 制約 |
| 9.6〜9.9 記録 | 「変わったときだけ記録」の手本は `status_report.rs` | 足す |
| 10 SSP の測り | Linux ではできない | 未知 |
| 11.1〜11.3 テスト | `FrameHarness`・`SpineHarness` が時刻と作業領域を差し込める | 足す |
| 11.4〜11.6 台帳と文書 | 台帳の 4 行は `absent` | 足す |

## 4. 実装の形の選択肢

### 4.1 絵の外形

| 案 | 中身 | よい点 | 困る点 |
| --- | --- | --- | --- |
| P1 計画から計算 | `DrawPlan` の項の矩形の和集合を取り、`extent` で切る | GPU を使わない。数えるのは項の数だけ（数十の見込み）。WARP の無い環境でもテストできる | 上の絵で下の絵を消す重ね方（`reduce`・`d2d-destination-in`・`d2d-destination-out` など）と `replace` では、実際より大きくなりうる。静的に小さくできるのは `reduce` の交わりくらい |
| P2 画素を数える | `compose_alone` か `last_shown` の BGRA を走査する | どの重ね方でも正しい | UI スレッドで GPU の描画と読み戻しが起きる。面・着せ替えが変わるたびに 1 回。動きのある間は合成メモの控えも増える。所要は未測 |
| P3 P1 を基本に、消す重ね方が在る計画だけ P2 | 両方の口を持つ | ふつうのシェルは安く、正しさも保てる | 道が 2 つになり、テストが増える |

どの案も、答えを（面・着せ替え）ごとに覚えれば、同じ絵の判定では計算が要らない。覚える先は `PresentTarget` で、シェルの差し替えで一緒に消える。

- **置き場**: 矩形の計算は `areka-emo-compose` の新しいファイル（純粋な関数）、覚えと倍率は `areka-emo-present/src/presenter/` の新しいファイル。`areka-emo-compose` は `wintf` に依存しないので、テストは Linux でも動かせる見込み（未確認）。
- **アニメーションを含めた外形（50 未満のとき）**: `outline_walk::walk` に閉包を 1 つ足す。面ごとに初めて要るときに 1 度だけ求めれば足りる。どのアニメーションを数えるか（着ていない着せ替えのコマを含むか）は正典が黙る。
- **座標**: 裏返し（タグの倍率が負）では、中心がずれる。`TagScale::extent` と同じ丸めで原寸から物理へ直した後に、中心を保って縮める。幅が奇数のときの半画素は、2 倍した整数で比べれば丸めずに済む。

### 4.2 判定の置き場

| 案 | 中身 | よい点 | 困る点 |
| --- | --- | --- | --- |
| J1 `frame_system` の最後 | 席の繰り返しの後に、席をまたぐ段を 1 つ足す。判定の計算は新しいファイル | その tick の位置と絵が確定している。移動の終わりと同じフレームで判定できる | `frame.rs` に数行足す。ほかの設計（7 節）も同じファイルに相を足す |
| J2 別の system | `Update` に `frame_system` の後の排他 system を足す | `frame.rs` を触らない | 登録の順を守るテストが要る。得る物は少ない |
| J3 席の相の中 | `run_seat_phases` の終わりに置く | 今の相と同じ形 | ほかの席が前のフレームの位置のまま混ざる。要件 2.8 を満たしにくい |

起こし方:

- **W1 心拍に任せる**: 回った tick で時刻だけを見る。起こす回数は増えず、`areka/src/tick_gate_config_producers_tests.rs` の一覧も変わらない。間隔は最大で心拍 1 回ぶん延びる。
- **W2 期限を預ける**: `TickWaker::wake_at` を 2 秒ごとに預ける。間隔は正確になるが、静かな間に毎秒 0.5 回ほど tick が増えうる。預けられる期限は全体で最も早い 1 つなので、走るたびに預け直す決まりも要る。

正典は「約 2 秒」なので、W1 で足りる見込み。どちらを選んでも、`idle-cpu-load` の測り方で静かな間の tick の数を比べると確かめられる（Windows）。

### 4.3 前に知らせた内容と、送るかの判断

| 案 | 中身 | よい点 | 困る点 |
| --- | --- | --- | --- |
| L1 画面側に持つ | 判定の段が差を取り、`RaiseEvent` で送る | kanade の変更が、許可表の 4 語だけで済む | 送れたかが返信まで分からない。9.2 の挨拶の間を画面側が知らない。SHIORI だけの読み直しで消す道が要る。送れない時期に `warn!` が並ぶ |
| L2 kanade に持つ | 画面側は判定の結果（今の状態と動いている者）を専用の伝言で送る。運行表の腕が前との差を取り、Reference を組んで送る | 1.6・9.1〜9.5 が 1 か所で決まる。画面なしの純粋なテストになる。`OnSecondChange` の値も同じ伝言から取れる | 伝言・入力・状態の欄を足す。`actor.rs`（988 行）と `schedule/mod.rs`（823 行）に数行ずつ入る |
| L3 混ぜる | 画面側で「前に送った伝言と同じなら送らない」だけを見て、残りは L2 | 静かな間は kanade を起こさない | 送れない時期が明けたことを画面側は知らない。kanade が毎秒の `Tick` で残りの差を見直すか、画面側が判定のたびに送るかを決める必要がある |

L3 で見直しを `Tick` に置くと、遅れて送る知らせの Reference2・3 に、もう終わった移動が載りうる。見直しのときは空にする、などの決めが要る。

### 4.4 縮小率の読み取り

| 案 | 中身 | よい点 | 困る点 |
| --- | --- | --- | --- |
| K1 行の並びを返す読み手 | `areka-parsers::kv` に、`(行, キー, 値)` を書かれた順に全部返す公開の関数を足す。`DescriptSource` が縮小率を読んだ結果を持つ | 3.4・3.6 を正しく満たす | `source.rs` の読みが 1 段増える |
| K2 行の番号つきの KV を公開 | `parse_kv_with_line` を公開する | 足す量が最小 | 同じキーの前の行が消える。`seriko.overlap.ratio,90` の後に `seriko.overlap.ratio,abc` を書くと、90 も失われて 3.6 に反する |

結果の渡し方は、`sticky_window_raw` と同じ道（起動の準備 → 席の結線、シェルの切り替えで入れ直し）が使える。スコープ 2 以降は、台本で後から足されるスコープにも効くよう、写像と既定値の組で持つ。

### 4.5 全体の組み合わせ

| 案 | 中身 | 規模 | リスク |
| --- | --- | --- | --- |
| A 今の部品を広げる | P1・J1・L1・K2。新しいファイルは判定だけ | M | High。3.6・9.2・9.5 を満たすための例外が画面側に集まる |
| B 新しい部品に分ける | P3・J2・L2・K1 | L | Medium。外形の道が 2 つになる |
| C 混ぜる | P1・J1・L2（か L3）・K1・W1。消す重ね方の誤差は §8 に書くか、測ってから P3 へ広げる | L | Medium |

設計の出発点には **C** を勧める。判定の計算・外形の計算・運行表の腕が、どれも画面なしでテストできる。

段の分け方の例: ①外形と縮小率（純粋な計算）→ ②判定と周期 → ③自分のイベントと `OnSecondChange` → ④移動の Reference とオプション → ⑤全体のイベント → ⑥台帳と文書。③までで、ふだんの見切れと重なりが届く。

## 5. 規模とリスク

- **規模: L（1〜2 週間）**。`areka-parsers`・`areka-emo-compose`・`areka-emo-present`・`areka-placement`・`areka-runtime`・`areka-kanade` の 6 つにまたがる。1 つずつの変更は小さい。`brief.md` の見立て（16〜24 タスク）と合う。
- **リスク: Medium**。技術は今の部品で足りる。不確かさは SSP の測り 12 項目に集まる。骨組みに響くのは次の 3 つで、残りは値か並びの差し替えで済む。

| 測り | 外れたときに変わる所 |
| --- | --- |
| M1（外形か窓の矩形か） | 窓の矩形なら、4.1 節の計算がまるごと要らなくなる |
| M5（終わりの判定） | 判定しないなら、`MoveEnded` を渡す道が要らなくなる |
| M9（1 体でも全体のイベントが届くか） | 届かないなら、6 節の 2 の問題がふだんは起きない |

## 6. 要件の中で、直すか決めたい点

1. **2.1 と 2.2: 再生中のアニメーションのコマを外形に入れるか。** 2.1 は「今表示しているサーフェスの絵（着せ替えを含む）」とだけ書く。正典は「50ピクセル未満のときはアニメーションを含めた外形」と書くので、50 以上ではアニメーションを含めないと読める。areka の `shown_plan` には今のコマが入るので、そのまま使うと、腕を上げる動きの間だけ重なる、という知らせが出る。どちらにするかを 2.1 に書き、M1 の測りにも足すとよい。
2. **1.8 と 1.10: 同時に送ったイベントの返事が、互いに置き換え合う。** 6.4 と 6.8 により、自分の状態が変わると `OnOverlap` と `OnOtherOverlap` がほぼいつも一緒に届く。辞書が両方に台本を返すと、後の返事が先の台詞をすぐに消す（`steady.rs:811-823`）。SSP でも同じかは未確認。M6 か M9 に「両方が台本を返したときに再生される方」を足すとよい。
3. **3.3・3.4・3.6: 今の `parse_kv` では満たせない。** 要件の表は「行の前後が要る」と書くが、同じキーを 2 度書き、後の行が無効なときに、前の有効な行も失われる点が書かれていない。要件は正しい。設計で読み手を分ける（4.4 節の K1）。
4. **5.3: 相方が自分の移動でも動いているときの ID が決まらない。** 相方の要素には「その相方を動かしている移動の ID」を入れるとあるが、今のコードでは、組で連れ動く相方が自分の移動も持てる。自分の移動の ID を優先する、などの決めが要る。
5. **4.3 と 5.5: 置き換えで終わったときの ID。** 次の移動に置き換わると、同じキャラクターが「終わった移動」と「動いている移動」の両方に当たる。新しい移動の ID を載せるのが自然だが、書かれていない。シェルの切り替えで捨てた移動は 4.3 の一覧に無い（5.4 で空になる、と読める）。
6. **`OnMoveComplete` との順が書かれていない。** 今の相の順では、移動の終わりの知らせが先、判定が後になる。非同期の移動が壁で着くと、`OnMoveComplete` の台詞を `OnOffscreen` の台詞がすぐに置き換える。順を決めるか、測りに足すとよい。
7. **9.6 と 8.3: 1 度も読めていないキャラクターの扱い。** 9.6 は「前の判定の結果を保つ」とするが、最初から読めないときの前の結果が決まっていない。「見切れも重なりも無い」とするのが 8.3 と合う。

コードと食い違う要件は見つからなかった。「今のコードを測り直した結果」の表に補うと正確になる点が 2 つある。

- 「絵の透明でない外形」の行: 画像ごとの矩形は焼いた後も公開の `AtlasTable` に残り、今の計画も `shown_plan` で読める。無いのは和集合の計算だけである。
- 「複数のゴースト」の行: 今ある「イベントを送らない」決まりは、隠れていて台本が順番待ちのゴーストだけに効く。6.11 は、それより広い新しい決まりである（決 6 の説明には書かれている）。

## 7. ほかの設計との分け合い

`main` に設計が在る spec は、その決めに従う。

| spec | 決めていること | この spec での従い方 |
| --- | --- | --- |
| `key-press-event`（設計あり） | 許可表 `ALLOWED_EVENT_IDS` を `schedule/events_allowed.rs` へ丸ごと移し、後の spec はその末尾に行を足す。URL は `// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#名前:1` の形で書く。2 本目の表は作らない | 4 語をその末尾に足す。URL の形も合わせる。先にこちらを実装するなら、同じ形で移す |
| `shiori-capability-notify`（設計あり） | 許可表は `events.rs` に残し、`baseware_version` を `events_baseware.rs` へ移して行数を空ける。表を移す案は採らないと書く | **`key-press-event` と食い違う。** コミットの時刻は `key-press-event` が 3 分ほど早い（12:36:53 と 12:40:12）。先の決めに従うなら `events_allowed.rs`。実装の順で決まるので、始めるときに見直す |
| `ondestroy-on-exit`（設計あり） | `events_destroy.rs` と `unloading.rs` を足し、`schedule/mod.rs` を 830 行ほどにする | 同じ `mod.rs` に宣言と腕を足す。行数に余裕はある。終了の途中は `Steady` でなくなるので、送らない決まりはそのまま効く |
| `sakura-time-critical`（設計あり） | `status.rs`・`types.rs`・`msg.rs` に欄を足す。区間の間に止めるのはマウスのイベントだけ | 同じ構造体に欄を足す。4 つのイベントは止めない |
| `surface-overflow-draw`（設計あり） | 窓の余白は OS との境目だけで足し引きし、`WindowPos` と `target_physical_size` は余白を含まない | `WindowPos` を読む限り、余白は判定に入らない。OS から窓の矩形を直に読まない。`presenter/target.rs`・`hub.rs` と、`plan_extent.rs` の定数の公開を分け合う |
| `seriko-missing-surface-default`（設計あり） | 無い番号の `\s` で、代わりの面を出す | 判定は出ている面だけを読むので、変える点は無い。`shell_box_assets.rs`・`switch.rs` を分け合う |
| `composite-shell`（設計あり） | 借りた絵も 1 つの `EmoWorld` と `AtlasTable` に入れる。`plan*.rs` の着せ替えの判定を鍵に替える | 外形は `DrawPlan` と `ElementId` だけを見れば、借りた絵にも効く。縮小率は合成シェル自身の descript から読む（借りた相手の値は読まない、と設計に書くとよい） |
| `shell-surfaces-split-files`（設計あり） | `SurfaceMaster` に欄 `animation_order` を足す | 外形は順を見ないので、影響は無い見込み |
| `zorder-property`（設計あり） | `frame/wiring.rs`・`frame.rs`・`areka-runtime/src/lib.rs` の重なりの欄を 1 つにまとめる | 同じファイルに欄と呼び出しを足す。同時に実装しない |
| `currentghost-property-others`（設計あり） | `frame.rs` の席の相の終わりに `resize_facts_publish` を足し、`switch.rs`・`wiring.rs`・`actor.rs`（+2 行）に足す | 判定の段は席の繰り返しの後なので、順はぶつからない。`actor.rs` は 988 行で、足せる行は合わせて 12 行 |
| `system-property-values`（設計あり） | 画面の値を OS から読む新しいモジュール | 作業領域は今の `MonitorSnapshot` を読むので、重ならない |
| `check-script-arg-checks`（設計あり） | `check_script` が、知らない `--option=` を「一部を読まない」と答える | 読み手は `parse_move_command` を共有する見込み。`force-overlap-events` を足せば両方に効く。先に着地していたら、例に使われていないかを確かめる |
| `minute-hour-events`（この表の後に設計が入った） | `on_second_change` を `events_time.rs` へ移し、3 つの時刻のイベントを 1 つの関数から作る | 値の置き場を `ExecutionSnapshot` にすれば、後から着地した方が 2 つの欄を読むだけで済む |
| `os-state-events`・`surface-restore-event`・`dressup-change-events`（設計なし） | 許可表に語を足す予定 | 許可表の置き場の決めに一緒に従う |

行数の上限（1,000 行）に近いファイル: `events.rs` 1,000・`actor.rs` 988・`drain_resnap.rs` 973・`switch.rs` 937・`steady.rs` 935。足すのは呼び出しだけにする。

## 8. 設計で決めること

> 今の形: `SessionHooks` と `hooks.rs` は無い。席の値は `areka-interface` の `seat_ghost`（`seat_kanade` ほか）と `swap_board`（`withholds_events`）から読み、席の値の書き換えは `areka-runtime` の `frame/switch.rs`、記憶の投函は `last_skin.rs`。

1. 外形の求め方（P1・P2・P3）と、消す重ね方で大きめに出ることを受け入れるか。
2. 再生中のコマを外形に入れるか（6 節の 1）。
3. 「アニメーションを含めた外形」で数えるアニメーション（全部か、着ている着せ替えと抽選で動く物だけか）と、求める時機。
4. 判定の段の置き場（J1・J2）と、起こし方（W1・W2）。
5. 前に知らせた内容の置き場（L1・L2・L3）と、伝言の形。L3 なら、送れない時期が明けた後の見直し方と、そのときの Reference2・3。
6. 起動の挨拶の間の見分けを、`sstp.rs` の `accepts` と共有するか。
7. `OnSecondChange` の値の運び方（`ExecutionStateUpdate` に足すか、判定の伝言から写すか）。
8. 縮小率の読み手（K1・K2）と、`kero.` と `char1.` のような別名を両方書いたときの勝ち負け。
9. 移動の一覧を読む口の形と、終わった移動の渡し方（時間を書かない移動の見分けを含む）。相方の ID（6 節の 4）と、置き換えのときの ID（6 節の 5）。
10. `OnMoveComplete` と判定の順（6 節の 6）。
11. 「全部の作業領域の和に収まるか」の計算（矩形の引き算）と、縮小率を掛けた後の半画素の扱い。
12. 隠れた席の見分け（`WindowHidden` を読むか、`SessionHooks` に口を足すか）。
13. 許可表の置き場（`key-press-event` と `shiori-capability-notify` の食い違い）。
14. 本体側の名前が空か、ほかのゴーストと同じときの `Sakura名/ID` の書き方と記録。
15. `force-overlap-events` の印を `MoveDirective` に持ち続けるか、読んで捨てるか。止める設定が無い（決 1）ので、持っても今は使う所が無い。

要件の議論の前に、6 節の 1・4・5・7 は要件 2.1・5.3・4.3・5.5・9.6 に反映した。6 節の 2 と 6 は、要件の決 7 と M13 に移した。上の 2 と 9 の相方・置き換えの ID は、要件に従う。

## 9. 設計の段へ持ち越す調べ（Research Needed）

- **SSP の測り**: M1〜M12 に加えて、6 節の 1・2・6 の 3 点。
- **外形を数える α の境**: areka の切り詰めは α が 1 以上。SSP の「透明部分を除いた外形」の境は未確認。
- **P1 の誤差**: 手元のシェルで、P1 の矩形と画素を数えた矩形がどれだけ違うか（Windows か WARP）。
- **P2 の所要**: 1 枚の描画と読み戻しにかかる時間（Windows）。
- **静かな間の tick**: 判定を足す前と後で、回った tick の数と CPU が変わらないこと（Windows・`idle-cpu-load` の測り方）。
- **画面が消えている・ロックされている間**の tick と、判定の動き。
- **SHIORI だけの読み直しの後の、kanade の写し**: 新しい kanade は `ExternalStates` を空から始めるが、画面側の台帳（`BalloonStatusLedger`）は結線と一緒に残る。`OnSecondChange` の値を同じ形で運ぶなら、読み直しの後に送り直す道を確かめる。今のバルーンの組が送り直されるかも未確認。

## 10. 設計の段の調べと決定（2026-12-23）

### 10.1 調べ方

- 種類: 今ある仕組みへの足し込み。light の手順で、つなぐ所だけを読み直した。新しい依存は無い。
- 使ったスキル: `kiro-spec-design`（手順と見直しの関門）、`japanese-writing`（文の書き方）。文書の深さは `key-press-event` の設計に合わせた。
- 見直した `origin/main`: 7 節の後に設計が入ったのは `shell-tooltip`・`tasktray-balloon`・`balloon-canon-residue`・`ghost-material-metadata` の 4 つ。`ghost-material-metadata` とは同じ所を触らない。`minute-hour-events` は `brief.md` のままである。
- ukadoc の `OnOverlap`・`OnOtherOverlap`・`seriko.overlap.ratio` を引き直した。要件の表と違う点は無かった。
- コードは読んだだけで、ビルド・テスト・SSP の測りはどれも実行していない。

### 10.2 新しく分かったこと

| 調べたこと | 結果 | 設計への効き目 |
| --- | --- | --- |
| 1 つの伝言から続けて往復する形 | 殻は一括の最後の返事だけを入れ直すので、4 つの GET を 1 つの一括に並べると、前の 3 つの返事が捨てられる。`post_settle.rs` の `send_next_completion` は、往復の無い一括へ 1 つずつ足して続けている | 同じ形で、残りの知らせを 1 つずつ足す。`actor.rs` は腕 1 行で済む |
| 同期の移動の知らせ | `--event=` つきの同期の移動は NOTIFY で、待っているトークが今のトークでなければ送られない（`move_complete.rs`） | 順を逆にするだけでは、判定の返事が台本を置き換えたときに知らせが消える。待っていたトークを控える |
| ID の無い同期の移動 | 区切りの札が無く、台本は書かれた長さだけ待つ（`move_cue.rs` の `release`） | 送る順を変えても台本の進みは変わらない |
| 結線が相の間に落ちる場合 | `seat_loop.rs` は、相の間に席が降りるか結線が差し替わると、取り出した結線を落とす | 終わった移動を結線の中に持つと失う。`frame_system` の変数に持つ |
| ゴーストの交代と席 | 席の番号はゴーストが替わっても残りうる | 判定の前の答えは、席とスコープでなく窓の entity で持つ |
| 計画に後から当てる値 | `shown_plan` は当てる前の計画を返す（`looks.rs`） | 判定に入れないことを、設計の範囲の外に書いた |
| 旧トークの控え | `State::prev_talk` は 1 世代だけで、`start_talk` のたびに書き換わる | 続けて 2 回以上置き換わると、`unknown_talk_done` の `error!` が出うる。1 通の伝言の間に置き換えた番号を控える |
| 待機中の確保 | `alloc_idle_tests.rs` は `frame_system` を 60 秒分回し、温まった後の確保が 0 回であることを見る。数えるのは印の付いたスレッドで、席に kanade の送り手は無い（`boot_live`）。標準の `mpsc` は、送り手の側で 31 通ごとに箱を 1 つ確保する | 段の入れ物を使い回し、答えが同じなら前の `Arc` を送り直す。送りの確保は約束の外に置く |
| まとめの中の座標 | `push_items` は、まとめの左上を引いた値を書く。`plan_cap.rs` の `Placed` は、引いていない値のための式 | `Placed` は使わず、まとめを閉じるときに `fit.map_rect` と置き場で外へ移す |
| 後から当てる値の使い手 | 2026-12-23 の `main` に `set_target_looks` の本番の呼び手は無い。使うと書いているのは `element-keyframe-motion` の `brief.md` で、`parallel-visual-script` の文書には出てこない | 判定に入れない |

### 10.3 まとめの 3 つの見方

> 今の形: `SessionHooks` と `hooks.rs` は無い。席の値は `areka-interface` の `seat_ghost`（`seat_kanade` ほか）と `swap_board`（`withholds_events`）から読み、席の値の書き換えは `areka-runtime` の `frame/switch.rs`、記憶の投函は `last_skin.rs`。

- **一般化**: 4 つのイベントは「要素の並びが前と違えば送る」という 1 つの形で書ける。自分の分と全体の分は、要素の綴りと、動いている者を集める範囲だけが違う。`Kind` 1 つで分け、比べ・Reference・送る列は共通にした。移動の間・移動の終わり・ふだんの判定も、同じ 1 つの段を通し、時機の条件だけを分けた。
- **作るか、在る物を使うか**: 作業領域・組の帳簿・返事の再生・送れない時期・挨拶の見分けは、今の物をそのまま使う。外形の計算は、`plan_cap.rs` の写しと `outline_walk::walk` を使い、和集合だけを新しく作る。外のライブラリは要らない。
- **減らした物**: 画面側の間引き（L3）、画素を読む道（P2・P3）、起こす期限（W2）、`force-overlap-events` の欄、`SessionHooks` の新しい口、`ExecutionStateUpdate` の新しい種類。どれも、要件を満たすのに要らなかった。

### 10.4 採らなかった案

| 案 | 採らない理由 |
| --- | --- |
| 判定の伝言に `MoveFinished` をまとめて載せる | 区切りを解く役は `actor.rs` の `MoveFinished` の腕が持つ。まとめると、同じ後始末をもう 1 か所に書くことになる |
| 判定の間に送られる全部のイベントの後へ `OnMoveComplete` を回す | 要件 1.11 より広い順の変更になる |
| 殻で 4 つの依頼を順に `drive` する | `actor.rs` に足せるのは 12 行で、ほかの 3 つの spec も使う |
| 前の知らせを席の番号で比べる | 作者に見えるのは綴りだけで、綴りが同じ知らせをもう 1 度送ることになる |

### 10.5 残る危うさ

- SSP の測り 13 項目。骨組みに触れうる M1・M5・M9 は、直しが 1 つの部品に収まる形にした。M12 と M13 の前半が外れると、`window-timed-directives` か、全部のイベントに共通の動きに触るので、直す前に開発者へ報告する。
- 9 節の「P1 の誤差」「静かな間の tick」「画面が消えている間」は未確認のまま、設計の「Windows の実物で確かめること」へ移した。「SHIORI だけの読み直しの後の写し」は、次の判定の伝言で埋まる（設計の Open Questions の 6）。
- 9 節の「P2 の所要」は、P2 を採らないので測らない。P1 の誤差が大きいと分かったときに測る。
