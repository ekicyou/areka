# ギャップ分析: window-snap-other-windows

- 分析日: 2026-12-20（worktree の `0879ce06b`・main `1626df968` の上）
- 入力: `requirements.md`（要件 1〜10・討議で決める項目 1〜11）・`brief.md`・`completed/window-snap/{requirements,design}.md`・steering（`roadmap.md` はウェーブ C45 の表だけ）
- 正典: ukadoc MCP で `\![set,alignmenttodesktop,osuwari]について`・`point.osuwaripos.x`／`.y`・`point.basepos.x`／`.y` を引き直した。Win32 は Microsoft Learn の `SetWinEventHook`・`SetWindowPos`・Event Constants を読んだ。
- コードは読んだだけで、ビルド・テスト・実機の走りはしていない。推測には「推測」「要調査」と書く。
- この文書は分析と選択肢を並べる。決めは要件の討議と設計の段で行う。
- パスの頭の `crates/` は省く。`placement`＝`areka-placement/src`、`runtime`＝`areka-runtime/src`、`window`＝`wintf/src/ecs/window`。

## 1. 分析の要約

- **位置の側は受け皿がそろっている**。位置を書く道は `place_anchored` 1 つに集まり（`placement/follow/osuwari_seat.rs:95`）、計算は World に触れない `seat_position`（`follow/osuwari_geometry.rs:265`）にある。相手の矩形と見切れは、入力 `SeatInput` に欄を足せば入る。
- **足りないのは 4 つ**: ⑴ ほかの窓の知らせと事実の読み ⑵ 相手の選び方の判定 ⑶ ほかのアプリの窓を基準にした前後の順 ⑷ `point.osuwaripos` を surfaces.txt から窓まで運ぶ道。
- **brief の「触るファイル」は足りない**。⑷ のために `areka-emo-compose`（`fold.rs`・`world.rs`）・`areka-emo-present`（`presenter/read.rs`・`tag_scale.rs`）・`runtime/frame/move_base_wait.rs` が、⑶ のために `window/window_band.rs` か隣の新しいファイルが要る。`element-transform-draw` の持ち分とは、`normalized.rs` の `SurfaceMaster` に欄を足さなければ重ならない。
- **お座りの点だけが変わったとき、今の道では座り直さない**（2.3）。新しいきっかけが要る。
- **規模は 22〜26 タスクの見込み**（上限 30 の内・brief の 16〜20 より多い）。危険が大きいのは前後の順と、管理者として動くアプリの窓。

## 2. 今のコードの調べ

### 2.1 お座りの今の作り

| 場所 | 役割 | この spec との関係 |
|---|---|---|
| `placement/osuwari_args.rs`（`OsuwariSpec`） | 13 個のオプションを全部読む。`interval_ms`・`noclip`・`margin`・`zorder` も持っている | 読みは足さなくてよい |
| `follow/osuwari_seat.rs:208` `begin_osuwari` | 部品 `OsuwariSeat` を `OsuwariSeat::new(spec)` で作り直して、その場で座らせる（`:271`）。`fix` 以外は `osuwari_no_target_search` を記録する（`:234`） | 始めた時点で相手が要る。知らせを待てないので、始めるときに 1 回読む口が要る。作り直しで状態が全部消えるので、「直前に座れた窓」の引き継ぎ（要件 1 の 4）は明示して書く |
| `follow/osuwari_seat.rs:543` `place_osuwari` | 基準のモニタを選び、`SeatInput` を組んで計算する。点は `base`・`osuwari` とも `CanonDefaultBasepos`（`:622-633`） | 相手の矩形とお座りの点を渡す所 |
| `follow/osuwari_seat.rs:430` `resit_now` | ドラッグ中は座らせず、ドラッグの終わりへ回す（`:432`） | 要件 5 の 8 はこの決まりに乗る。動いていないマウスの下では、次のドラッグの知らせまで位置は変わらない |
| `follow/osuwari_geometry.rs` | 基準の矩形・仮の矩形・2 点を重ねる式・比率 | 見切れの求め直しを足す所（317 行・余裕あり） |
| `placement/reseed.rs:243`・`:300-305` | シェルの切り替えで止めて始め直す | 見張りをやめる・始めるきっかけの 1 つ |

`osuwari_seat.rs` は 739 行、`window_move.rs` は 933 行、`drain_resnap.rs` は 973 行、`zorder_pair.rs` は 950 行ある。足す分は新しいファイルに置く。

### 2.2 `point.osuwaripos` と `surface.append`・重ねた面

- 読み手（`areka-parsers/src/shell/decode.rs:205-260`・`:628-655`）は、見出しの番号（`surface0,1`・`surface.append10,2100-2110`）を**展開しない**。`Surface` と `SurfaceAppend` は見出しの記述子のまま持ち、番号へ配るのは下流の仕事と書いてある（`shell/model.rs:60-63`・`:461-465`）。
- 配っているのは `areka-emo-compose/src/fold.rs` だけ。`surface` は無い番号を作るか行を足し（`:191` `fold_plain_surface`）、`surface.append` はその時点で在る番号にだけ足す（`:328` `fold_append`）。番号の展開 `expand_targets_with` は `pub(crate)`（`:442`）。
- よって、**点を番号へ配る所は brief の予定のファイルの外（`areka-emo-compose`）に要る**。
- **`element-transform-draw` との重なり**: 配った結果を `SurfaceMaster` の欄にすると、その型は `normalized.rs:70` にあり、相手の持ち分にぶつかる。`fold.rs`・`world.rs`・`base_image.rs` は相手の一覧に無い。点を別の資源（番号 → 点の表）にして `fold.rs` で配り、`world.rs` に読み口を足せば重ならない。新しいファイルを作ると `lib.rs` に `mod` の行が要り、相手も `plan.rs` を分けるときに同じ所へ行を足すおそれがある。`fold.rs` は 620 行なので中に書ける。
- `Surface`・`SurfaceAppend` に欄を足すと、構造体を直に書いている所（本番は `decode.rs:257`・`:649`、`areka-emo-present/src/shell_target.rs:615`・`:916`、ほかに 4 つのクレートの試験の補助と、試験のファイル約 10 本）を全部直すことになる。箱の element は、`Shell` に欄を足さずに別の転記として読む先例（`shell/boxes.rs`・`parse.rs:26`・`:39`）があり、その形なら直す所が減る。
- **重ねた面**: 外形の原点は (0,0) に固定され、負のずれは切られる（`areka-emo-compose/src/plan_extent.rs` の `Extent` の説明）。サーフェスの左上と窓の左上は一致するので、点のずらしは要らない。
- **コマで面が入れ替わるとき**: `base` のコマは土台の面を替える（`plan_base.rs:17`）。当たり判定は、表示した面の番号でなく替わった後の面（`shown_base`）の領域を使う（`areka-emo-present/src/presenter/hit.rs:125-127`）。お座りの点をどちらの面から取るかは正典に無く、決めが要る（6 章の 1）。`overlay` など土台を替えないコマの面は使わない、と読むのが自然。

### 2.3 お座りの点だけが変わったときの座り直し

**座り直さない**。道は 2 つとも手前で止まる。

- 大きさの道: `resnap_with` は、窓の大きさが表示の大きさと同じなら飛ばす（`runtime/frame/drain_resnap.rs:602-604`・受け手も `:472`）。
- 倍率の道: `push_shell_scale` は、`ShownShellScale` の値が変わった窓だけを座り直させる（`runtime/frame/move_base_wait.rs:90-91`・`:102-103`）。

位置の計算まで届けば、`resize_window_by` は位置か大きさが違うときだけ書く（`follow/window_move.rs:330`）ので、呼ぶこと自体は安全である。`push_shell_scale` と同じ形で「表示中の面の点」を窓の部品に押し込み、値が変わった窓だけを座り直させれば、同じフレームで直る。この押し込みは位置の指令の取り出し（相 15）の頭で走る（`drain_resnap.rs` の `release_and_apply`）ので、大きさの着地（相 11・14）の後になる。大きさと点が同時に変わると、古い点で 1 回・新しい点で 1 回の 2 度計算する。窓への書き込みは列に積まれて刻みの後に流れるので途中の位置は画面に出ないが、組の子の連れ動きは 2 回走る。点を大きさの着地より前に押し込めば 1 回で済む。

### 2.4 タグの倍率 `\![set,scaling]`

- **窓の大きさには入っている**: `target_physical_size` が `tag.extent(k, native)` を返す（`areka-emo-present/src/presenter/read.rs:141-146`・`tag_scale.rs:99`）。書き込みは `write_looks` → `rescale_windows`（`runtime/frame/timed_look.rs`）。
- **`--x=`・`--y=` には入っていない**: 掛けるのは `ShownShellScale`＝`applied_ratio`（`read.rs:183`）で、DPI × 遊ぶ人の倍率だけ。
- **今のお座りの点には、結果として入っている**: 今の点は窓の大きさから作る足元の中央（`placement/basepos.rs:27-33`）なので、窓が 2 倍になれば点も 2 倍の所へ動く。
- **対応表との食い違いは本物**: `doc/COMPAT_ARCHITECTURE.md:144` は、作者が書いた座標の例に「お座りの点」を挙げ、タグの倍率を掛けないと書く。設計の決めにもある（`completed/window-timed-directives/design.md:951`）。正典は `point.osuwaripos` を「サーフェスの拡大縮小に合わせて拡大縮小される」と書く。
- **ただし根拠の測りはお座りの点を含まない**: SSP 2.9.46 で測ったのは、シェルとバルーンのずれと `\![move]` の量の 2 つ（`completed/window-timed-directives/research.md` 14.2 の 3）。窓の外への距離には掛けず、絵の中の点には掛ける、と分ければ、測った結果とも正典とも合う。要件 8 の 3 と 9 の 2 の向きで矛盾は解ける。
- 掛けないと、タグ 200% のとき、点を書いたシェルでは点が絵の半分の所を指し、書いていないシェルでは足元を指す。同じ指定で動きが分かれる。
- **裏返し**: 今ある決まりは、横が負のときだけ基準位置を `幅 − x` に写し、縦は写さない（`basepos.rs:47-48`・`:59`）。要件 8 の 4 は縦も写す。書かれていない軸は「`--origin=base` の点と同じ」（要件 8 の 2）なので、縦が負のとき、書いた点は裏返り、書かない点は下端のままになる（6 章の 2）。

### 2.5 前後の順の今の書き方

| 仕組み | 何をするか | 根拠 |
|---|---|---|
| 組 `KeepDirectlyAbove`／`OwnerLink` | バルーンの持ち主をキャラクターの窓にし、バルーンをすぐ手前に保つ。直すのは頼まれたとき（`ReassertZOrder`）だけ | `window/zorder_pair.rs:52`・`:147`・`:129` |
| 鎖 `ZOrderChainPlan`／`CrossOwnerLink` | `\![set,zorder]` の並びを持ち主の関係で保つ。OS の重なりは状態として持たない | `window/zorder_chain.rs:8-16`・`:121`・`:168` |
| 帯 `WindowBandQueue`／`StayOnTop` | 常に手前へ入れる・出す・今の帯の最上へ 1 回出す。窓を 1 枚ずつ奥から書き、`SWP_NOOWNERZORDER` で持ち主の並べ直しを止める | `window/window_band.rs:39`・`:54`・`:137`・`:275-279` |

- 確定段の順は「組の確立 → 帯 → 組の維持 → 鎖」（`placement/spawn.rs:723-732`）。前後の順を書く系は、帯の直後（組の維持の前）に置くのが今の理由書き（`spawn.rs:698-701`）と合う。
- スコープどうしの並びは、鎖が無ければ決まっていない。要件 7 の 9「互いの並びを保ったまま」は、帯と同じく今の順位を測って奥から書けば満たせる。`back_to_front`・`measure_ranks`・`os_write` を使い回せる。
- **運べる道具**: 帯の指令は `HWND_TOPMOST`・`HWND_NOTOPMOST` しか挿入位置に取れない（`BandOp`・`band_insert_after`）。ほかのアプリの窓を挿入位置にする口は無い。
  - `back`: 挿入位置＝相手の窓。`SetWindowPos` は指定した窓のすぐ奥へ置く。相手が最前面なら、置いた窓も最前面になる（`wintf/src/api.rs:126-129` の実測）。要件 7 の 5 はこの性質のまま満たせる。
  - `front`: 挿入位置＝相手のすぐ手前の窓。その窓が最前面で相手が最前面でないときは、指すとゴーストが最前面になる。組の `InsertSpec::TopOfNormalBand` と同じ逃げが要る。
  - 裏のプロセスは `HWND_TOP` では入力先の窓の手前へ出られない、という記録がある（`window_band.rs:166`）。相手が前面の窓のときに当たるので、`Raise` と同じ「最前面へ上げてから戻す」が要る見込み。
- `zorder_*` の本番ファイルに `topmost`・`stayontop` などの語があると赤になる試験がある（`zorder_pair_deferred_vocabulary_tests.rs:86`・`:131`）。最前面を扱うコードは `zorder_` で始まらないファイルに置く。
- 「常に手前に表示」の状態は `StayOnTopState.on`（`runtime/frame/window_state.rs`）にあり、窓には印 `StayOnTop` が付く。判断の入力には印を使える。
- 隠れた窓（`WindowHidden`）の組は直さず（`SkipReason::Hidden`）、出した**次の刻み**で直しを頼む（`window/window_hidden.rs:24-26`）。同じ形に乗ると、出した最初の 1 フレームは古い順で見える。`SetWindowPos` は隠れた窓の順も変えられるので、出す指令の前に順を書けばずれは出ない。

### 2.6 OS の知らせと刻み

- 本番の wintf に `SetWinEventHook`・`EnumWindows`・DWM の読みは**無い**。UI スレッドが受ける OS の知らせは、自分の窓へのメッセージだけ（`WM_DISPLAYCHANGE`・`WM_SETTINGCHANGE` ほか・`wintf/src/ecs/window_proc/mod.rs:75-77`）。前面の窓を読む `get_foreground_window` は在る（`api.rs:102`）。`DwmSetWindowAttribute` は本体のタスクバーの縮小図だけ（`areka/src/taskbar_button/thumbnail.rs:205`）。
- 束縛の一覧 `tool-bindings/src/wintf.txt` に在るもの: `EnumWindows`・`GetAncestor`・`GetClassNameW`・`GetTopWindow`・`GetWindow`・`GetWindowTextW`・`GetWindowThreadProcessId`・`IsIconic`・`IsWindow`・`MonitorFromWindow`。**無いもの**: `SetWinEventHook`・`UnhookWinEvent`・`EVENT_*`・`WINEVENT_*`・`DwmGetWindowAttribute`・`DWMWA_EXTENDED_FRAME_BOUNDS`・`DWMWA_CLOAKED`。
- **刻みは知らせだけでは起きない**。門は、旗も期限も無ければ刻みを飛ばす（`world/tick_gate.rs` の `should_run`）。`WINEVENT_OUTOFCONTEXT` の知らせは、登録したスレッドのメッセージの待ちの中で関数として呼ばれる。窓の手続きを通らないので旗が立たない。受けた側が `TickWaker::wake()` を呼ぶ（`world/tick_waker.rs:32`）。旗を `tick_wake::mark(` で直に立てるなら、`tick_gate_tests.rs:349` の一覧にも足す。
- **同じフレームで付いて行ける**。起こせば次の画面更新で刻みが回り、`frame_system` が位置を決める。相手の窓そのものの動きより画面更新 1 回ぶん遅れるのは、知らせを受ける形では避けられない。要件 5 の「知らせを受けたフレーム」は満たせる。
- 知らせの関数は、World を借りている最中にも呼ばれうる（Learn は入れ子の呼び出しに注意と書く）。窓の手続きは `try_borrow_mut` で飛ばす作り（`window_proc/lifecycle.rs:93`）だが、知らせを捨てると取り残される。World に触れず、変わったことの印だけを残して起こす形が安全。
- 13 本のスケジュールは全部 UI スレッドで回る（`world/mod.rs:48`）。知らせも同じスレッドに届くので、新しい並行の約束は要らない。

### 2.7 時間をかけた移動と、位置の書き込みの門

- 作業領域の変化は、動いている窓を飛ばして印を付け（`runtime/frame/work_area_sync.rs:257`・`timed_move.rs:543` `defer_resnap`）、着いたフレームで座り直す（`timed_move.rs:558` `arrive`）。要件 5 の 9 はこの口を呼べばよい。印 `resnap_after_arrival` は理由を持たないので、そのまま使える。
- 着いた後の座り直しは「印」か「大きさの変わり」だけで起きる（`timed_move.rs:576-583`）。**お座りの点だけが途中で変わったとき**も印を付けないと、着いた後に古い点の位置に残る。
- 台本の移動は、始めたときに相手の矩形で行き先と比率を求める（`dest.commit`）。途中で相手が替わると、古い矩形で求めた比率を覚え、新しい矩形の同じ比率へ座る。比率で持つので位置は破綻しない。
- DPI の整合待ち（`DpiSyncHold`）の窓へは書かない（`dpi_sync::defers_window_write`）。相手の変化の知らせは 1 回しか来ないので、見送った窓を後で直す印か、見送りが解けたときに拡大率の相が引き直すことの確かめが要る。作業領域の道は後者で成り立つ（`work_area_sync.rs` の「見送った窓は取り残されない」）。

### 2.8 交代モードで隠れた窓

隠す仕組みは印 `WindowHidden` を付けるだけ（`areka-session/src/ghost_swap/windows.rs:53`）で、席の相は隠れた席も回る（`runtime/frame/seat_loop.rs` に絞りは無い）。要件 6 の 6「隠れている間も座り直しを続ける」は、止めるコードを足さなければ成り立つ。止める方を選ぶと、出すときに座り直す道と見張りの入れ直しが要る。

## 3. 要件と資産の対応

| 要件 | 在るもの | 足りないもの | 印 |
|---|---|---|---|
| 1 相手を選ぶ | `OsuwariTarget`（4 形とも読める） | 窓の一覧の読み・純粋な選び方・直前に座れた窓・変化の記録 | Missing |
| 2 座れない窓 | 前面・可視・最前面の読み（`api.rs`） | 見た目の枠・隠れ（cloaked）・所有・持ち主のプロセス・シェルの窓の見分け・自分に戻る相手の判定 | Missing／要調査（シェルの窓の種類・管理者の窓） |
| 3 相手に座る | 計算・比率・ドラッグ・モニタの選び方 | 相手の矩形と相手のモニタを渡す欄 | 小さい |
| 4 見切れ | `margin`・`noclip` の値・全モニタの矩形（`MonitorFrame.bounds`） | 判定と 1 回の求め直し・行き来を止める印 | Missing |
| 5 付いて行く | 座り直しの一本道・バルーンと組の子の随伴（`follow_after_resize`）・`defer_resnap` | 知らせの受け口・フレームの相 | Missing |
| 6 負荷を足さない | 旗と門・交代モードは今のまま | 登録と解除の持ち主・絞り込み | Missing |
| 7 前後の順 | 帯の書き方・順位の測り方・`StayOnTop` の印 | ほかの窓を挿入位置にする指令・判断・戻し | Missing（危険が大きい） |
| 8 お座りの点 | `WindowPoints.osuwari` の欄・知らせの型 `ShellIssue` | 読み・配り・拡大・押し込み・点だけの変化のきっかけ | Missing |
| 9 記録 | 対応表の行 144・582〜583・587・591〜592、台帳 `sakura-script.toml:2949`・`:2965` | 文の改め | 小さい |
| 10 確かめ方 | 計算の数値の試験の形・帯の試験の偽の OS（`window_band.rs` の 4 つの窓口） | 窓の事実を注入する形 | 設計しだい |

対応表は、ウェーブの約束が「末尾への追記」の重なりだけを許す。要件 9 の 1・2 は途中の行を直すが、行はすべてお座りと window-timed-directives の行で、並走の 5 本が触る見込みは小さい。

## 4. 作り方の選択肢

### 4.1 知らせと窓の事実の置き場

- **案 A: 知らせは「変わった」だけを運び、事実は刻みの中で読み直す（推す）**。wintf が登録・解除・絞り込みを持ち、知らせの関数は印と `TickWaker` だけを扱う。フレームの相が 1 回、必要な窓の事実を読んで値にし、`placement` の純粋な判定へ渡す。
  - ✅ 入れ子の借用が起きない。同じフレームの多数の知らせが 1 回の読みになる。要件 10 の注入がそのまま書ける。
  - ❌ 台本で始めた瞬間（`begin_osuwari`）にも読む口が要る。
- **案 B: 知らせの中身（窓の番号と種類）を列に積み、差分で窓の表を保つ**。
  - ✅ 読み直しの回数が減る。
  - ❌ 知らせの取りこぼしや順の入れ替わりで表が古くなる。登録の直後の初期の表も別に要る。
- **案 C: 間隔ごとに読む（正典の字面どおり）**。
  - ✅ 知らせの届かない窓も追える。前面の交代なしに入った窓も直せる。
  - ❌ 対応表 592 の決め・要件 6 の 3・待機の負荷と反対。管理者の窓に知らせが届かないと分かったときの代わりとしてだけ残る。

登録の幅は次の 2 段に分けられる。

| 登録 | いつ | 受ける知らせ |
|---|---|---|
| 全体 | 相手を探すお座りが 1 つでもある間 | 前面の交代・最小化の始めと終わり。`@文字列`・`#数値` があるときだけ、現れた・消えた・題名・隠れと隠れ終わり |
| 相手のスレッドだけ | 相手が決まっている間 | 位置と大きさ・破棄・隠す・隠れ |

`SetWinEventHook` は `idProcess`・`idThread` で絞れるので、位置の知らせを相手のスレッドだけに限れば、ほかのアプリのカーソルの動きは届かない。相手が替わると登録し直すので、登録の後にもう一度矩形を読み、間の変化を拾う。

**`WINEVENT_SKIPOWNPROCESS` は付けられない見込み**。ゴーストの窓には `WS_EX_NOACTIVATE` が無く（`placement/spawn.rs:631`）、遊ぶ人がゴーストをクリックすると前面がゴーストへ移り、重なりも上がる。`back` のゴーストはここで相手の手前へ出るが、この旗を付けるとゴーストへの前面の交代が知らせに来ない。付けるなら、自分の窓に届く `WM_ACTIVATE`（`wintf/src/ecs/window_proc/mod.rs:110`）を別のきっかけにする。`@`・`#` で自分のプロセスの窓（ほかのゴースト・設定の窓）を名指したときも同じ。

### 4.2 見切れの置き場

- **案 A（推す）**: `seat_position` の中で、相手の矩形 → 判定 → 基準の矩形の順に計算し、どちらに座ったかを結果に載せる。前後の順（要件 7 の 10）と行き来の止め（要件 4 の 7）がその値を読む。
- **案 B**: `place_osuwari` が 2 回呼ぶ。計算は今のまま残るが、正典の数値の例を純粋な試験 1 つで固定できない。

**比率の細部**: 正典の手順では、動かした位置を相手の矩形で比率として覚え（手順 4）、見切れなら矩形を替えて手順 3〜4 をもう一度行う。2 回目でも「動かされている」は真なので、字面どおりなら基準の矩形での比率に書き換わる。要件 4 の 1 は「覚えた比率で求め直す」と書き、2 回目に覚え直すかを書いていない（6 章の 4）。

### 4.3 お座りの点の運び方

- **案 A（推す）**: 読み手が点を転記 → `fold.rs` が番号へ配る → `EmoWorld` の読み口 → 表示層が、窓の大きさと同じ倍率の組（`window_scale` か適用済みの値）で物理の点を返す → `runtime` が窓の部品へ押し込み、変わった窓だけ座り直す。`placement` は物理の値だけを見るので、タグの倍率の型を知らなくてよい。
- **案 B**: `placement` に点の表と倍率を渡し、お座りの計算で掛ける。部品が増え、倍率の丸めが表示層と 2 か所になる。

点の拡大は大きさの拡大と同じ丸め（`ScaleRatio`）を通す。`TagScale` には逆向きの `unscale_point` だけが在り、順向きの点の拡大は無いので足す。

### 4.4 前後の順の置き場

- **案 A**: `WindowBandQueue` に「相手の手前」「相手の奥」の指令を足す。順位の測り方・書き方・偽の OS の試験を使い回せる。帯の語を書けるファイルでもある。
- **案 B（推す）**: 隣に新しいファイルを作り、`window_band.rs` の `back_to_front`・`measure_ranks`・`os_write` を共用する。判断（直すか・どこへ置くか）は純粋な関数にして要件 10 の 3 を満たす。`window_band.rs` は 308 行で、頭の説明の「最前面を書く所」の一覧を直す。
- **案 C**: ゴーストの窓の持ち主を相手の窓にして OS に保たせる。ほかのプロセスの窓を持ち主にすると入力の待ち行列がつながるおそれがあり、組と鎖の持ち主とも取り合う。採らない方がよい。

### 4.5 全体の形

| | 既存を広げる | 新しいファイル | 混ぜる（推す） |
|---|---|---|---|
| 中身 | `osuwari_seat.rs`・`work_area_sync.rs`・`window_band.rs` に足す | 全部を新しい部品にする | 計算と配りは既存に足し、知らせ・事実の読み・選び方・前後の順・フレームの相を新しいファイルにする |
| 良い所 | ファイルが増えない | 並走との重なりが最小 | 行数の上限を守り、`place_anchored` の 1 か所に道が残る |
| 悪い所 | `osuwari_seat.rs` が 1,000 行を越える | 位置を書く道が 2 本になるおそれ | 触る crate が 6 つ（wintf・placement・runtime・parsers・emo-compose・emo-present） |

フレームの相の置き場は 2 段になる。窓の事実の読みは席をまたいで 1 つなので、作業領域の同期と同じく席の繰り返しの前に 1 回（`runtime/frame.rs` の `frame_system`）。座り直しは席ごとに、作業領域の沿わせ直し（相 7）の隣。前面の交代と表情の切り替えが同じフレームに来ても、相 14 の座り直しは新しい相手の矩形を読む。

## 5. 要件の文で直しか確かめの要る所

1. **要件 2 の 7（管理者の窓）は、このままでは試験も実装もできない**。知らせが「届かない」ことを実行中に知る方法は無い。書けるのは「権限の高いプロセスの窓を座れる窓とするか・しないか」のどちらかで、実機で届くかを確かめてから決める。権限の高さを読む API も要るかは、その結果しだい。Learn の `SetWinEventHook` の説明は、権限の違いに触れていない。
2. **要件 2 の 3 にタスクバーが無い**。正典の `active` の除外の一覧にも無く、正典は「対象が最前面のウインドウ（タスクバーなど）」とも書く。字面どおりなら、遊ぶ人がタスクバーをクリックするたびにマスコットがタスクバーへ移る。一方、要件 2 の 4 は「タスクバーのような**シェルの窓も**、名指しされれば」と書き、`active` では座らないと読める。どちらかに決める。
3. **要件 7 の 1 と 7 の 4 のきっかけが足りない**。`front` の 1 は「奥になったとき」と書くが、前面の交代を伴わない重なりの変わりを確実に知らせる仕組みは確かめていない（`EVENT_OBJECT_REORDER` は子の並びの変わりと説明され、トップレベルの窓で届くかは要調査）。1 にも 4 と同じ「知らせを受けたとき」の条件が要る。自分の側の動きも抜けている: `\v`・`\![set,windowstate,…]`・`\![set,zorder,…]`・ゴーストの窓のクリック・窓を出したとき。
4. **要件 6 の 6「窓を出すときに整える」は、今の組の直しと同じ形では 1 フレーム遅れる**（2.5）。「見える前に」と書けば設計が定まる。
5. **要件 8 の 4 と今ある裏返しの決まりが縦で違う**（2.4）。書かれていない軸の扱いを 1 文足す。
6. **要件 8 の 1 は、同じ番号に 2 回書かれたときを決めていない**。正典は黙る。今の配り方は、element と collision は両方残し、animation は先勝ち（`fold.rs:249` の説明）。点は 1 つなので、後勝ちか先勝ちかを決める。
7. **要件 9 の 2 の「改める」に根拠を添える**。行 144 の SSP の実測はお座りの点を測っていない（2.4）ので、実測との矛盾ではないことを書けば後から迷わない。
8. **要件 6 の 1 に組の子の扱いが無い**。組の子にもお座りの部品は付くが座らない（`osuwari_seat.rs` の `attach_osuwari_unseated`・`is_sticky_child`）。数えないと書くのが要件の目的に合う。

要件 3 の 2 と 4 の 8 の数値、`--interval=` の既定、`front`・`back` の意味は、引き直した正典と合っていた。

## 6. 討議で決める項目（この分析で増えたもの）

> 5 章と 6 章の項目は要件の討議で決めた。結果は `requirements.md` に書いてあるので、以下は検討の材料として読む。6 章の 7 だけは設計の段で決める。

`requirements.md` の 1〜11 のほかに、次が要る。

1. **コマの `base` で土台の面が替わっている間の点**: ⑴ 当たり判定と同じく、替わった後の面の点を使う（絵と合う）／⑵ 表示を命じられた面の点を使う（まばたきのたびに動かない）。
2. **縦が負の倍率の、書かれていない軸**: ⑴ 下端のまま（今の決まりと同じ）／⑵ 上端へ写す。
3. **同じ番号に 2 回書かれた点**: ⑴ 軸ごとに後勝ち／⑵ 先勝ち（animation と同じ）。
4. **見切れの求め直しでのドラッグの比率**: ⑴ 正典の字面どおり、基準の矩形で覚え直す／⑵ 相手の矩形での比率を保つ。⑴ ではマスコットが画面に見えている位置と比率が合う。
5. **タスクバーを `active` の相手にするか**（5 章の 2）。
6. **前後の順を直すきっかけの全部**（5 章の 3）。
7. **`@文字列` が自分のプロセスの窓に当たるとき**: 除外しない決まりなので、設定の窓の題名にも当たる。自分のプロセスのほかのスレッドの窓に `GetWindowTextW` を使うと、相手のスレッドへメッセージを送って待つ。待たない読み方を選ぶ（設計）。

既にある項目への材料は次のとおり。

- 項目 5（`--interval=`）: 今の対応表 592 の決めと同じ向き。
- 項目 6（移動の途中）: `defer_resnap` と `arrive` をそのまま使えるのは「着いてから」。途中で行き先を替える形は、行き先・比率・知らせ `OnMoveComplete` の残りの量を途中で直すことになる。
- 項目 7（隠れている間）: 「続ける」は足すコードが無い。「止める」は出すときの座り直しが要る。
- 項目 9（`back` のバルーン）: バルーンの持ち主はキャラクターの窓なので、持ち主の関係を保つならバルーンだけを相手の手前に残せる（持たれた窓は持ち主より手前であればよい）。ただし組の維持は「すぐ手前」へ戻すので、組の決まりを緩めることになる。一緒に移す方が小さい。
- 項目 11（タグの倍率）: 2.4 のとおり、掛ける向きで矛盾は解ける。

## 7. 規模と危険度

- **大きさ: L**。触る crate が 6 つあり、新しい仕組みが 2 つ（知らせ・ほかの窓との前後）入る。
- **危険度: 中〜高**。位置と点は既にある形の延長で低い。前後の順は、最前面の出入りと裏のプロセスの制限が実機でしか決まらない。

| まとまり | 見込み |
|---|---|
| 束縛・窓の事実の読み・知らせの登録と解除・起こし方 | 4 |
| 座れる窓の見分けと相手の選び方（純粋）・自分に戻る相手 | 3 |
| 見切れと相手の矩形（純粋・正典の数値） | 2 |
| お座りの状態への組み込み（始め・引き継ぎ・記録・止め）とフレームの相・移動と整合待ちの門 | 4 |
| 前後の順の判断・書き込み・最前面の戻し・見える前の整え | 4 |
| お座りの点の読み・配り・拡大・押し込みときっかけ | 3〜4 |
| 実機の確かめ（先の調べ 1・仕上げ 1） | 2 |
| 対応表と網羅台帳・つなぎの試験 | 1〜3 |
| **合計** | **23〜26**（討議で決めが小さくなれば 22） |

上限 30 の内に収まる。

## 8. 設計の段へ渡すこと

**推す組み合わせ**: 4.1 の案 A・4.2 の案 A・4.3 の案 A・4.4 の案 B・4.5 の「混ぜる」。

**要調査（実機の短い調べを最初のタスクに置くのがよい）**

1. 管理者として動くアプリの窓で、前面の交代・移動・破棄の知らせが届くか。見た目の枠が読めるか。その窓を挿入位置にした `SetWindowPos` が効くか。
2. 裏のプロセスが、前面の窓のすぐ手前へ自分の窓を置けるか。最前面へ上げて戻す形でちらつくか。
3. トップレベルの窓の重なりだけが変わったとき、`EVENT_OBJECT_REORDER` が届くか。
4. シェルの窓の見分け（デスクトップ・Alt+Tab・タスクビュー・スタート・検索・IME）に使える窓のクラス名とプロセス。Windows 11 の版で変わりうる。
5. 最大化・最小化の動きの最中に、見た目の枠がどの値を返すか。最後の値の後に知らせが来るか。
6. メニューやモーダルの待ちの最中に、知らせと刻みが回るか。

**触るファイル（見込みの改め）**: brief の一覧に加えて、`areka-emo-compose/src/{fold.rs, world.rs}`・`areka-emo-present/src/{tag_scale.rs, presenter/read.rs}`・`runtime/frame.rs`・`runtime/frame/move_base_wait.rs`（読み口の型は `move_hold.rs`）・`window/window_band.rs`・`placement/spawn.rs`（系の登録）。C45 のほかの 5 本の一覧とは重ならない。`areka-emo-compose/src/normalized.rs` と `lib.rs` には触らない形を選ぶ。

**設計の段で決める項目**（要件の討議では扱わない）

1. 知らせと窓の事実の置き場（4.1）。登録を全体と相手のスレッドの 2 段に分けること・自分のプロセスの知らせの受け方を含む。
2. 見切れの求め直しを `seat_position` の中に置くか、呼ぶ側に置くか（4.2）。
3. お座り位置の運び方（4.3）。大きさと点が同時に変わったときに 1 回で座り直す順番を含む。
4. 前後の順を書く指令の置き場（4.4）と、裏のプロセスから前面の窓の手前へ出す手順。
5. 移動中の窓と DPI の整合待ちの窓で、相手の変化とお座り位置だけの変化を取りこぼさない印（2.7）。
6. `@文字列` の題名の読みで、自分のプロセスのほかのスレッドを待たない読み方（6 章の 7）。
7. シェルの窓を見分ける材料（8 章の要調査 4）。

## 9. 設計の段の調べと決め

- **Discovery Scope**: Extension（軽い調べ）。新しい依存は無い。文書で決まらない OS の振る舞いは、実機の調べへ回した。
- **使ったスキル**: `kiro-spec-design`（設計の原則・軽い調べ・統合・見直しの門）と `japanese-writing`（文の書き方）。
- **読んだ文書**: ukadoc の `bang-set-alignmenttodesktop.note`・`point.osuwaripos.x`／`.y`。Microsoft Learn の `SetWinEventHook`・`UnhookWinEvent`・`WINEVENTPROC`・Event Constants・`SetWindowPos`・`DWMWINDOWATTRIBUTE`・`GetWindowTextW`・`InternalGetWindowText`。

### 9.1 この段で分かったこと

| 分かったこと | 根拠 | 設計への効き |
|---|---|---|
| 知らせは登録したスレッドに届き、スレッドが終われば OS が解く。解くのは登録と同じスレッドに限る | Learn（`SetWinEventHook`・`UnhookWinEvent`） | 登録を NonSend に置き、`Drop` で解く |
| 絞り込みの `idThread` は「知らせを受けるスレッド」とだけ書かれ、別のプロセスが動かした窓の知らせがどのスレッドのものになるかは書かれていない | Learn（`SetWinEventHook`） | 登録の表に幅の列を持たせ、調べの 4 で 1 行ずつ決める |
| 自分のプロセスの窓に `GetWindowTextW` を使うと `WM_GETTEXT` が送られ、相手が応えないと止まる。`InternalGetWindowText` は送らないが、一般の用途に勧められていない | Learn | 題名は後者で読む（設計の Open Questions の 2） |
| 最前面の窓を最前面でない窓の後ろへ置くと、最前面でなくなる | Learn（`SetWindowPos`） | 最前面の相手からの移りを、挿入位置だけで書ける |
| 窓を最上へ出すには前面を取る許しが要る | Learn（`SetWindowPos`）・`window_band.rs:166` の注 | `front` の書き方を調べの 2 で決める。代わりは `\v` の今の書き方 |
| 窓を出す指令は刻みの後に流れ、帯は `FrameFinalize` で直に書く | `tick_bridge.rs`・`window_band.rs` | 同じ `FrameFinalize` で順を書けば、見える前に直る。2.5 の「出した次の刻み」の遅れは起きない |
| 窓の大きさは原寸にすべての倍率を掛けた値 | `tag_scale.rs` の `extent`・`read.rs` の `target_physical_size` | 点は「窓の大きさ ÷ 原寸」で写せる。`tag_scale.rs` を触らなくてよい（8 章の見込みから外す） |
| 復帰の途中で前面になった窓は、知らせの時点でまだ座れないことがありうる（推測） | Learn の `EVENT_SYSTEM_MINIMIZEEND`（「これから戻る」） | 理由が変わりうる前面の窓も見張る |
| `DefRef` は `#[non_exhaustive]` で、本番の読み手は `fold.rs` だけ | `model.rs:47`・全域の検索 | 点を登場順の列に載せ、`Shell`・`Surface` の形を変えない |

### 9.2 統合（一般化・作るか使うか・簡単にする）

- **一般化**: 相手の変化・前面の交代・最小化・破棄・別の仮想デスクトップへの移りは、どれも「事実を読み直して選び直す」の 1 つにした。知らせの種類で道を分けない。前後の順の直しと、最前面からの戻しも、1 つの判断 `decide_beside` にまとめた。
- **作るか使うか**: 窓の知らせと見た目の枠は OS の機能を使う。順位の測り・書き方・最前面の出入りは `window_band.rs`、座り直しは `resit_osuwari`、動いている窓の先送りは `defer_resnap`、起こすのは `TickWaker` を使う。新しく作るのは、登録の持ち主・選び方・相手の隣へ置く判断の 3 つ。
- **簡単にしたこと**: 知らせの中身を積む列・窓の表の保持・点の倍率の押し込み・見送った窓の専用の印を作らない。相手は部品に書くので、見送った窓は今ある道が新しい相手で置き直す。

### 9.3 設計の段で決める項目の答え（8 章の一覧の順）

| # | 答え |
|---|---|
| 1 | 4.1 の案 A。登録は「前面」「窓の一覧」「見張る窓」の 3 つに分け、自分のプロセスの知らせも受ける |
| 2 | 4.2 の案 A。`seat_position` の中で求め直す |
| 3 | 4.3 の案 A を変えた形。原寸の点と原寸の大きさを窓の部品に置き、計算のときに今の窓の大きさへ写す。大きさの着地の前に押し込むので、計算は 1 回 |
| 4 | 4.4 の案 B。新しいファイル `window_beside.rs`。裏のプロセスの書き方は調べの 2 |
| 5 | 新しい印は作らない。動いている窓は `defer_resnap`、整合待ちの窓は拡大率の相 |
| 6 | `InternalGetWindowText` |
| 7 | クラス名の表。値は調べの 5 |

### 9.4 危険と備え

- **知らせの幅**: スレッドに絞ると届かない知らせがあるおそれがある。表の 1 列を変えるだけで全体の登録に替わる。全体にすると、ほかの窓の動きやポインタの知らせでも関数が呼ばれる。刻みは起こさないが、呼ばれる回数は増えるので、調べで回数も数える。
- **組の直しとのぶつかり**: 組の直しは測った時の並びで挿入位置を決めて列に積む。相手の隣へ置く系を、組の維持より前に置いて避けた。鎖が変わった巡だけ、鎖の後にもう 1 回確かめる。
- **`osuwari_seat.rs` の行数**: 739 行に 100 行ほど足す見込み。相手の読み直しは `osuwari_watch.rs` に分けた。
- **規模**: 調べの 1 と束縛・読み・登録で 5、選び方と計算で 4、World の側と相で 5、前後の順で 4、お座りの点で 4、文書と仕上げの実機で 2 の、あわせて 24 タスクの見込み（上限 30 の内）。

## 10. 設計の討議で決めたこと

1. 前面の交代の知らせより後に相手の窓が手前へ出るかを、実機の調べの項 7 で確かめる。起きるなら、相手を探すお座りがある間だけ重なりの変化の知らせを受ける。既定の `front` の見た目に響くため。
2. 管理者の窓で `back` の挿入位置だけが断られるときは、位置は付いて行き、順は変えず、警告を残す。
3. 題名は `InternalGetWindowText` で読む。`GetWindowTextW` は自分のプロセスの別のスレッドの窓で応答を待つ。
4. `back` の間に居るほかのゴーストの窓は、割り込みに数えない。数えると、同じ相手の奥に座る 2 体が並び順を奪い合う。
5. 自分に戻る相手は、位置と前後の順で分けて見る。位置はスコープごとに決まるので、スコープを単位にたどり、戻るときだけ断る。前後の順はゴーストに 1 つなので、輪になって座り合ったときは、`--zorder=` の組み合わせによらず席の番号のいちばん大きいゴーストだけが譲り、座ることは断らない。ゴーストの単位で断る形は、位置の決まる組み合わせ（A の `\0` が B の `\1`、B の `\0` が A の `\1`）まで断るので採らない。同じ考え方で、`\1` が同じゴーストの `\0` に座ることも許す。

## 11. 実機の調べの結果

- 日付と機械: 2026-12-22・Windows 11 Pro 10.0.26300・モニタ 2 枚。
- 道具: `crates/pilot/examples/pilot-other-window-watch/`。道具はふつうの権限で動かし、項 1 と 3 の相手だけを管理者として起こした（`target_admin=Some(true)`）。
- 記録は追跡しないフォルダに在って残らないので、根拠の行をここに写す。長い行は「…」で略す。

### 11.1 7 項の結果

| # | 結果 | 根拠 | 限り |
|---|---|---|---|
| 1 管理者の窓の知らせと枠 | **A** | 11.2 の ⑴。前面は全体の登録に、位置・破棄・最小化・非表示・表示は相手のスレッドに絞った登録に、全体と同じ数だけ届いた。枠も読めた | 管理者の窓の `CLOAKED`・`UNCLOAKED` は試していない。相手は道具の窓 1 枚 |
| 2 前面の窓のすぐ手前の窓を挿入位置にする | **A**（6 回中 6 回） | 11.2 の ⑵。前面のプロセスの見えない IME の窓でも、道具の見える窓でも置けた | 前面の窓がふつうの権限のとき。管理者の窓は項 3 |
| 3 管理者の窓を挿入位置にする | **B**（6 回中 0 回） | 11.2 の ⑶。どれもエラー 5（アクセス拒否）。管理者の窓のすぐ手前に居る IME の窓を挿入位置にしても断られた（3 回中 3 回） | 帯の書き方で管理者の窓の手前へ出る形は、項 3 では走らせていない。すぐ手前の IME の窓の持ち主のプロセスは記録していない（エラーの番号から管理者のプロセスの窓とみられる） |
| 4 相手のスレッドに絞った登録 | **A**（8 種の全部） | 11.2 の ⑷。窓自身が動いたとき・別のプロセスが動かした、隠した、終わらせたとき・仮想デスクトップの切り替えで、絞った登録と全体の登録に同じ数だけ届いた | 仮想デスクトップの切り替えは 1 往復。題名の変化は絞った登録では調べていない（いつも全体で登録する） |
| 5 シェルの窓のクラス名の重なり | **B** | 11.2 の ⑸。`Windows.UI.Core.CoreWindow` を `SystemSettings.exe` が、`ApplicationFrameWindow` を `ApplicationFrameHost.exe` が使う | そのとき動いていたアプリだけの結果。IME は 11.3 |
| 6 最後の枠の後の知らせ | **A**（24 回中 24 回） | 11.2 の ⑹。最後の知らせの時点で、枠と見え方が最後の値になっていた | 相手は道具の窓。読みの間隔が粗いので、枠が変わったのを読んだ時刻が知らせより後になる回があるが、知らせの時点の値で判定している |
| 7 前面の交代の後の重なり | **B**（24 回中 8 回が遅れる） | 11.2 の ⑺。次の画面の更新では 24 回とも最上に居たが、8 回は知らせの関数が戻った時点で最上に居らず、最上に居ると読めたのは最長 10.15 ミリ秒後。刻みがこの間に来ると見落とす | タスクバーでの切り替えは試していない。遅れの長さは 2 回目の走りの値を採る。1 回目の走り（同じく B・次の画面の更新では 24 回とも最上）の `late_ms` は、道具の測り方を直す前の値なので使わない |

項 7 の遅れた 8 回の内訳は、Alt+Tab が 5 回、別のプロセスが前面にした場合が 3 回で、クリックと、窓が自分で前面になった場合は 0 回だった。

### 11.2 根拠の行

⑴ 項 1

```
elevated item=1,3 target_admin=Some(true) valid=true frame=211,200,689,589 vis=1 min=0 cloak=0
SUMMARY item=1 result=A thread_enough=true thread_hooks_refused=0 steps_happened=true frame_readable=true FOREGROUND=global:2 LOCATIONCHANGE=thread:6,global:6 DESTROY=thread:1,global:1 MINIMIZESTART=thread:1,global:1 MINIMIZEEND=thread:1,global:1 HIDE=thread:2,global:2 SHOW=thread:1,global:1 …
```

⑵ 項 2

```
place item=2 case=as_is after=0x31109c after_class=IME background=1 reset=Ok(()) written=Ok(()) placed=true own_topmost=false fg_kept=true ok=true
place item=2 case=window_in_front after=0x3b11f2 after_class=PilotOtherWindowOwn background=1 reset=Ok(()) written=Ok(()) placed=true own_topmost=false fg_kept=true ok=true
SUMMARY item=2 result=A cases=6 ok=6 …
```

先の 2 回の走りは、`as_is` が 3 回とも成功し、`window_in_front` は道具が前提の窓を手前へ出せずに飛ばしたので `INCONCLUSIVE` だった。上の行は、道具を直した後の走りである。

⑶ 項 3

```
place item=3 case=behind_foreground after=0x790fe0 after_class=PilotOtherWindowElevated background=1 reset=Ok(()) written=Err(5) placed=false own_topmost=false fg_kept=true ok=false
place item=3 case=in_front after=0xdd10f0 after_class=IME background=1 reset=Ok(()) written=Err(5) placed=false own_topmost=false fg_kept=true ok=false
place item=3 case=behind_background written=Err(5) ok=false
SUMMARY item=3 result=B cases=6 ok=0 …
```

⑷ 項 4

```
scope item=4 event=LOCATIONCHANGE by=other thread=1 global=1
scope item=4 event=HIDE by=other thread=1 global=1
scope item=4 event=CLOAKED by=desktop thread=1 global=1
scope item=4 event=UNCLOAKED by=desktop thread=1 global=1
scope item=4 event=DESTROY by=kill thread=1 global=1
notice item=4 step=desktop_new t=11650.8 event=CLOAKED scope=thread hwnd=0x2106b2 obj=0 frame=291,260,889,729 vis=1 min=0 cloak=2 above=1
SUMMARY item=4 result=A LOCATIONCHANGE=A MINIMIZESTART=A MINIMIZEEND=A HIDE=A SHOW=A CLOAKED=A UNCLOAKED=A DESTROY=A …
```

⑸ 項 5

```
seen item=5 class=[Windows.UI.Core.CoreWindow] exe=[SearchHost.exe] shell=true
seen item=5 class=[ForegroundStaging] exe=[explorer.exe] shell=true
seen item=5 class=[XamlExplorerHostIslandWindow] exe=[explorer.exe] shell=true
seen item=5 class=[ApplicationFrameWindow] exe=[explorer.exe] shell=true
seen item=5 class=[Progman] exe=[explorer.exe] shell=true
overlap item=5 class=[Windows.UI.Core.CoreWindow] app=[SystemSettings.exe]
overlap item=5 class=[ApplicationFrameWindow] app=[ApplicationFrameHost.exe]
SUMMARY item=5 result=B seen=7 overlap=2 not_opened=[] …
```

シェルの窓は、前面の知らせの時点で隠れているか非表示のことがある。

```
foreground item=5 step=start t=866.9 by=notice hwnd=0x3025c class=[Windows.UI.Core.CoreWindow] exe=[SearchHost.exe] frame=640,204,2240,1704 vis=1 min=0 cloak=2 topmost=true
foreground item=5 step=task_view t=6961.6 by=notice hwnd=0x9010ae class=[XamlExplorerHostIslandWindow] exe=[explorer.exe] frame=0,0,2880,1800 vis=0 min=0 cloak=0 topmost=true
foreground item=5 step=input_panel t=216799.8 by=notice hwnd=0x590eea class=[ApplicationFrameWindow] exe=[explorer.exe] frame=-1323,1074,-603,1874 vis=1 min=0 cloak=2 topmost=true
```

⑹ 項 6

```
settle item=6 step=maximize#0 last_change_ms=3.5 last_notice_ms=9.4 last_notice=LOCATIONCHANGE result=A
settle item=6 step=minimize#0 last_change_ms=138.9 last_notice_ms=125.3 last_notice=MINIMIZESTART result=A
settle item=6 step=restore_min#0 last_change_ms=32.1 last_notice_ms=46.0 last_notice=MINIMIZEEND result=A
SUMMARY item=6 result=A cases=24 ok=24 …
```

⑺ 項 7

```
idle item=7 reorder_in_500ms=0
switch item=7 case=alt_tab/fast#2 t=16133.5 at_notice=1 at_tick=0 tick_ms=151.5 fg_at_tick=true top_lag_ms=10.15 off_top_until_ms=3.78 callback_ms=0.53 polls=2 longest_gap_ms=6.37 reorder=5 reorder_saw_top_ms=6.47 result=B
order item=7 raised=slow written=Ok(()) moved=true fg_kept=true reorder=2
carrier item=7 event=REORDER hwnd=0x1000c class=#32769 obj=-4 count=54
SUMMARY item=7 part=reorder arrives=yes in_switches=yes in_order_only=yes carriers=1
SUMMARY item=7 result=B cases=24 late=8 skipped=0 off_top_at_tick=0 never_on_top=0 max_top_lag_ms=10.15 late_with_reorder_on_top=8 …
```

重なりの変化の知らせ（`EVENT_OBJECT_REORDER`）は、24 回の交代と、前面を替えずに重なりだけを変えた 4 回の全部で届いた。54 件のどれも、窓の番号はデスクトップの窓（クラス名 `#32769`）、対象の番号は `OBJID_CLIENT`（-4）だった。遅れた 8 回では、どれも前面の窓が最上に居る時点の知らせが 1 件以上あった。

項 1・4・6 の最小化と復帰では、相手の窓の番号と `OBJID_WINDOW`（0）の組でも届いた（18 件）。どの操作でも、デスクトップの窓の分が一緒に届いている。子の番号は記録していない。

```
notice item=1 step=minimize t=205818.7 event=REORDER scope=global hwnd=0x790fe0 obj=0 frame=-31989,-32000,-31697,-31950 vis=1 min=1 cloak=0 above=0
notice item=1 step=minimize t=205818.9 event=REORDER scope=global hwnd=0x1000c obj=-4 frame=- vis=1 min=0 cloak=0 above=0 class=#32769
```

### 11.3 `SHELL_CLASSES` の値

クラス名と実行ファイルの名の組で持つ。

| クラス名 | 実行ファイル | 調べで見たか |
|---|---|---|
| `Progman` | `explorer.exe` | 前面（デスクトップをクリック） |
| `ForegroundStaging` | `explorer.exe` | 前面（タスクビュー・Alt+Tab） |
| `XamlExplorerHostIslandWindow` | `explorer.exe` | 前面（タスクビュー・Alt+Tab） |
| `ApplicationFrameWindow` | `explorer.exe` | 前面（入力パネル・2 回の走りのうち 1 回） |
| `Windows.UI.Core.CoreWindow` | `SearchHost.exe` | 前面（スタート・検索） |
| `WorkerW` | `explorer.exe` | 一覧に在った。前面にはならなかった |
| `Windows.UI.Core.CoreWindow` | `explorer.exe`・`TextInputHost.exe`・`ShellHost.exe` | 一覧に在った。前面にはならなかった |
| `Windows.UI.Core.CoreWindow` | `StartMenuExperienceHost.exe`・`ShellExperienceHost.exe` | 見ていない。Windows の部品の名として知られているので足す |

- 表に入れない窓: `Shell_TrayWnd`（一覧に在った）・`Shell_SecondaryTrayWnd`（見ていない）はタスクバーで、`active` でも座れる窓にする。`ApplicationFrameWindow` と `ApplicationFrameHost.exe` の組はストアアプリの枠なので、座れる窓のままにする。
- **IME**: 手で操作した 40 秒の間に、開発者が Windows Terminal の PowerShell（クラス名 `CASCADIA_HOSTING_WINDOW_CLASS`）で日本語の変換を 1 回した。Windows Terminal が前面に居た約 11.6 秒の間に、IME の窓は前面にならなかった。前面でない窓は `active` の相手にならないので、IME の変換の窓のための組は足さない。試したのは変換 1 回・アプリ 1 つで、メモ帳では試していない。

```
foreground item=5 step=manual t=243896.1 by=notice hwnd=0x650eb2 class=[CASCADIA_HOSTING_WINDOW_CLASS] exe=[WindowsTerminal.exe] frame=475,542,2465,1617 vis=1 min=0 cloak=0 topmost=false
foreground item=5 step=manual t=255496.6 by=notice hwnd=0x10180 class=[Progman] exe=[explorer.exe] frame=-2560,0,2880,1800 vis=1 min=0 cloak=0 topmost=false
```

### 11.4 知らせごとの登録の幅

| 知らせ | 幅 | 登録する時 |
|---|---|---|
| `EVENT_SYSTEM_FOREGROUND` | `Everywhere` | 相手を探すお座りがある |
| `EVENT_OBJECT_REORDER` | `Everywhere` | 同上 |
| `EVENT_OBJECT_SHOW`・`HIDE`・`NAMECHANGE`・`CLOAKED`・`UNCLOAKED`（窓の一覧） | `Everywhere` | `@文字列`・`#数値` のお座りがある |
| `EVENT_SYSTEM_MINIMIZESTART`・`MINIMIZEEND`（見張る窓） | `TargetThread` | 見張る窓がある |
| `EVENT_OBJECT_DESTROY`・`SHOW`・`HIDE`（見張る窓） | `TargetThread` | 同上 |
| `EVENT_OBJECT_LOCATIONCHANGE`（見張る窓） | `TargetThread` | 同上 |
| `EVENT_OBJECT_CLOAKED`・`UNCLOAKED`（見張る窓） | `TargetThread` | 同上 |

## 12. 正典の例と前後の順の実機の確かめ

2026-12-22 に、主モニタ 2880×1800（192 dpi・作業領域の下端 1704）と左のモニタ（144 dpi）の PC で areka を 1 つ起こして確かめた。ゴーストは emo2 の写しで、`surface1000`（382×547）に `point.osuwaripos` の (191, 430) を書き足した。窓の拡大率は 2、窓の大きさは 764×1094。相手の窓は確かめの道具が開いた窓だけを使った。

### 12.1 結果

| 項目 | 結果 |
|---|---|
| 上の辺に腰かける例 | 合格。移動・大きさの変更・最大化・元へ戻す・最小化・最小化から戻す・閉じるのすべてで式どおりの位置。最大化では見切れて基準の矩形に座り、戻すと相手に座り直した |
| 後ろからのぞく例（`--zorder=back`） | 合格。同じ操作のすべてで式どおりの位置。相手に座っている間は相手のすぐ後ろ |
| 上に立つ例 | 合格。同じ操作のすべてで式どおりの位置。相手に座っている間は相手より手前 |
| 右上の隅に座る例 | 合格（2 回目の走り）。同じ操作のすべてで式どおりの位置。1 回目は道具の期待値の誤り（12.3 の 1） |
| `front` で前面の窓をクリック | 合格。2 つの窓を交互にクリックしても、ゴーストをクリックしても、ゴーストの窓は相手より手前 |
| `back` でゴーストをクリック | 合格。クリックの後も相手のすぐ後ろ |
| タスクバーの上に立つ・離れる（`front`） | 合格。乗っている間は最前面の窓、離れると最前面でない窓 |
| タスクバーに `back` で座る・離れる | 合格（2 回目の走り）。乗っている間は最前面の窓でタスクバーのすぐ後ろ、離れると最前面でない窓。1 回目は見切れる座り方だった（12.3 の 2） |
| 交代モードの最初の画面 | 合格（2 回目の走り）。隠れている間も相手の移動に付いて動き、表示された最初の読みで式どおりの位置に居て、全部の窓が相手より手前だった。表示の前後で位置は同じ |
| 交代モードで 1 体目が戻る画面 | 位置は合格（12.3 の 5）。表示の前後で位置は同じ |
| 左のモニタで座る・最大化する | 位置は式どおり（12.3 の 4） |
| 左のモニタで画面の下へはみ出している間に相手が閉じる | 合格（3 回目の走り）。ゴーストの中心は y=2070 で、作業領域の下端 1795 より下。相手が閉じた後も左のモニタの (-603, 1660) から動かず、`osuwari_monitor_replaced` は 0 件。2 回目の走りでは中心が画面の中に在り、直した所を通らなかった |
| 短い `@文字列`（`@e`・当たる窓 9 枚） | 合格。いちばん手前の窓に座り、その窓の移動に付いて動いた |
| 応答の遅い窓 6 回 | 合格。104〜197 ms で座った |
| 前面の窓の拾い漏れ | 1 回目の走りで、200 ms 以上前面に居た自分の窓 23 回をすべて相手にした。最長 178 ms。2 回目の走りでは 9 回のうち 1 回が 580 ms だった。3 回目の走りで、交代の直後に前面の窓を 12 回替えると、すべて 21〜75 ms で相手にした。580 ms は再現せず、原因は確かめられていない（12.3 の 6） |
| 前面の窓が無い瞬間に届いた知らせ | 0 件（知らせ 53 件・前面の窓が無い区間 34 回）。12.2 |
| 見張りの失敗と前後の順の失敗の記録 | 1〜4 回目の走りは、`osuwari_watch_unavailable`・`osuwari_watch_failed`・`window_beside_failed`・`window_beside_unsettled` のどれも 0 件。管理者の窓を相手にした 5 回目の走りは、`window_beside_failed` が 7 件（`front` 5 件・`back` 2 件）で、ほかの 3 つは 0 件 |
| シェルの窓が前面の間（要件 2.3） | 合格（4 回目の走り）。デスクトップ（`Progman`）・スタート（`Windows.UI.Core.CoreWindow`）・Alt+Tab（`XamlExplorerHostIslandWindow`）が前面の間、直前の相手に座ったまま動かない。相手の変わりの記録は 3 つとも 0 行 |
| 前面に座れる窓が無い時の最小化・非表示と戻り（要件 5.3・5.4） | 合格（4 回目の走り）。ゴーストが前面の時に相手を最小化・非表示にすると、相手なしで基準の矩形に座る。相手を前面にせずに戻すと、その窓に座り直す |
| タスクバーから直に離れる（要件 7.6） | 合格（4 回目の走り）。移り先は、相手を探さない基準の矩形（`--target=fix`）・`bottom` の吸着・最大化した窓で見切れた基準の矩形の 3 つ。「常に手前に表示」が切なら 3 つとも最前面でない窓へ戻り、入なら 3 つとも最前面のまま |
| 「常に手前に表示」の間の `back`（要件 7.7） | 合格（4 回目の走り）。`back` は当たらず、最前面のまま相手より手前 |
| 順を変えるタグの後（要件 7.12） | 合格（4 回目の走り）。`\v`・`\![set,zorder,1,0]`・`\![set,zorder,0,1]`・`\![set,windowstate,!stayontop]` のどの後も、`front` は相手より手前、`back` は相手のすぐ後ろ。`zorder` で決めた `\0` と `\1` の順も保つ |
| ほかのアプリの窓の並びと位置（要件 7.11） | 合格（4 回目の走り）。見えている窓 17〜18 枚の並び・矩形・最前面の印は、走りの始めと同じ。走りの間に前面になった 4 枚（シェルの窓を出す操作で前面になったもの）は比べていない。順を直した後も、前面の窓は替わらない |
| 管理者として動く窓に付いて行く（要件 2.7） | 合格（5 回目の走り）。`front` と `back` の両方で、移動・大きさの変更・最大化・元へ戻す・最小化・最小化から戻すのすべてで式どおりの位置。最大化では見切れて基準の矩形に座った。最小化すると、次に前面になった自分の窓へ移った |
| 管理者として動く窓の `front` | 合格（5 回目の走り）。挿入位置は 5 回ともエラー 5 で断られ、5 回とも最前面へ上げてから戻す書き方に替わった。そのうち 4 回（17:45:06.029・06.585・06.948・07.299）は、書いた後に重なりを読み、手前に居ることを確かめた。残る 1 回（07.109）は、20 ms 後に相手が替わったので、書いた記録だけがある。終わりの読みでは最前面の窓でなかった（12.3 の 9） |
| 管理者として動く窓の `back` | 1.2 で決めた扱いどおり（5 回目の走り）。挿入位置は 2 回とも断られ、順は変わらず、位置だけが付いて行った。終わりに読んだのは、「ゴーストの窓がすべて管理者の窓より手前に居る」と「すぐ後ろに居る」のどちらも成り立たないことと、最前面の窓でないことである。奥に居たことは記録からの推定で、ゴーストは 17:45:08.139 に自分の窓のすぐ後ろへ置かれ（`how=After(0x265071e)`）、その後で管理者の窓が前面になった |
| 座っている管理者の窓が閉じる | 走らせていない。道具が閉じる前に相手を自分の窓へ替えていた（12.3 の 8）。走らせずに済ませる理由は 12.5 |

### 12.2 前面の窓が無い瞬間の読み

知らせを受けて前面の窓を読んだ時に窓が無くても、次に前面になった窓の知らせが必ず届き、その読みで相手が決まる。実機では、そのような読みになる知らせは 0 件だった。この順はテスト `a_notice_read_while_nothing_is_in_front_is_made_up_by_the_next_foreground_notice` で固定した。コードは変えていない。

### 12.3 食い違いの調べ

1. **右上の隅の位置**: 道具は `--x=-20`・`--y=-90` を物理 px のまま足していた。`window-snap` の要件 13.3 は「`--x=`・`--y=` を作者基準のピクセルとして読み、`\![move]` のずれと同じ拡大率を掛けて物理ピクセルにする」と決めているので、拡大率 2 では (-40, -180) が正しい。記録の位置はすべてこれに合う。直したのは道具だけ。
2. **タスクバーで後ろからのぞく**: 座った位置の下端が 1938 で画面の下端 1800 を越えるので、見切れて基準の矩形に座った（`on="base" clip=Clipped`）。要件 7.10 はこの間は前後の順を変えないと決めているので、最前面にならないのが正しい。直したのは道具だけ。
3. **相手が無くなったときのモニタ（areka の不具合）**: 基準の矩形に座ったゴーストの中心が画面の下の外にある時に相手の窓が閉じると、窓が居るモニタを見つけられず、いつも主モニタを選んでいた。実機では主モニタの上だったので位置は変わらず、警告だけが残った。左のモニタに居たなら、要件 3.6 に反して主モニタへ移る。中心がどのモニタにも入らない時は、窓と重なる面積がいちばん大きいモニタを選ぶように直し、テスト `a_window_whose_center_is_below_the_screen_stays_on_its_monitor_when_the_target_is_lost` で固定した。左のモニタでの実機の確かめは 3 回目の走りで合格した。
4. **左のモニタでの最大化**: 相手の枠は (-2560, 195)〜(1, 1796) で、右へ 1 px だけ主モニタに掛かった。重なりのいちばん大きい左のモニタ（144 dpi）で求め、ゴーストは拡大率 1.5 の (-602, 60) に座った。1 - 573 - 30 = -602、195 - 135 = 60 で、要件 3.1 の式に合う。道具は見切れを期待していたが、用語の「見切れ」は「全モニタを囲む矩形に収まらないこと」で、囲む矩形の上端は 0 なので見切れでない。相手が閉じた後の (-603, 1660) は左のモニタの基準の矩形の位置で、要件 3.6 に合う。直したのは道具だけ。
5. **交代モードで戻った 1 体目の位置**: 表示の時に左のモニタの (-1566, 974) に居た。12:19:10.084 に開発者の窓（`0x30576`・枠 (-1831, 195)〜(4, 1805)）が前面になり、areka はそれを相手にした。その後、相手の変わりの記録は無い。相手の上では上へはみ出して見切れるので、左のモニタの基準の矩形の下の中央に座る。-1280 - 286 = -1566、1795 - 821 = 974 で合う。道具は自分の窓に居ると決めていた。直したのは道具だけ。
6. **前面になってから相手になるまで 580 ms**: 12:19:02.897 に自分の窓が前面になり、areka が相手にしたのは 03.477。
   - 記録で分かること: 02.834 から 03.477 までの 643 ms、UI スレッドの記録が 1 行も無い。相手を選んでから座るまでは 1〜3 ms。areka の時計のスレッド（待つだけのスレッド）が遅れて起きた記録（`ticker catch-up`・`loop ticker catch-up`）は、1 回目の走りでは 0 行、2 回目では 12:18:40 から出続けた。同じ PC の別のワークツリーで、12:18:36 から `--release` の最初からのビルドが動いていた（12:18:40 から rlib が 228 個できた）。
   - 推し量り: PC 全体の CPU が足りず、UI スレッドが遅れた。直前に 2 体のゴーストが左のモニタへ移り、拡大率 2 から 1.5 への描き直しも重なった。UI スレッドがその間に何をしていたかと、知らせがいつ届いたかは記録に無い。
   - 走り直し（3 回目）: 交代で 2 体目が表示された直後に前面の窓を 12 回替えた。相手になるまで 21〜75 ms で、580 ms の遅れは 12 回とも再現しなかった。この走りの間もほかのビルドが動いていて、時計のスレッドが遅れて起きた記録は 7 行あった。
   - 結論: 580 ms の 1 回の原因は確かめられていない。いちばんありそうなのは、別のビルドによる CPU の負荷。コードは変えていない。
7. **バルーンの `[visibility-guard]` の警告**: この仕様が変えていない今までの守りの記録。ゴーストが左のモニタの上端の近くに座ると、付いて動くバルーンの元の位置が画面の上の外（y=-134 など）になり、守りが記録を残した後、作業領域の上端 y=195 へ押し込んだ。バルーンは見える所に出るので直さない。相手の窓の上に座るとこの位置が起きやすくなるので、警告は増える。
8. **管理者の窓を閉じる項の不合格**: 道具は、管理者の窓を閉じる前に自分の窓（`0x265071E`）を前面にし、その後でゴーストを前面にしていた。areka は 17:45:08.794 に自分の窓を相手にした。ゴーストが前面の間は直前の相手に座り続ける（要件 1.2）ので、管理者の窓が閉じてもゴーストは動かない。居た位置 (468, 390) は、自分の窓の上の式の位置に合う（850 - 382 = 468、1250 - 860 = 390）。道具は基準の矩形を期待していた。自分の窓を閉じた 11.026 に相手なしになり、基準の矩形へ移った。管理者の窓が実際に閉じたかどうかは、道具の出力に残していない。直したのは道具だけ。管理者の窓が相手のままで閉じる場合は、この走りでは試せていない。
9. **`front` の警告の数**: `window_beside_failed` は 5 行で、どの行にも、直前に最前面へ上げてから戻した記録（`how=Band(Raise)`）が 1 行ずつある。間は 160 ms 以上空いた。1 行目から 2 行目までの間に管理者の窓は動き、大きさも変わったが、警告は増えていない。4 行は、相手が替わった直後か、最大化から戻って座り直した直後に出た。残る 1 行（17:45:07.109）の前には、相手や座る所が変わった行がない。きっかけは、道具が最小化の項の初めに管理者の窓へ送る `ShowWindow(SW_RESTORE)` と推定する。前の項は 07.07 ごろに終わり、道具は次にこの命令を送ってから自分の窓を前面にする。自分の窓が相手になったのは 07.129 で、順が合う。管理者の窓はすでに前面に居たので、この命令は相手も枠も変えずに、窓をゴーストの手前へ上げたとみられる。命令を送った時刻は記録していない。断られた挿入位置は 5 回とも、管理者の窓より手前に居た `0x26E10EC`（クラス名は記録していない）。

### 12.4 根拠の行

時刻は UTC（5 回目の走りは 2026-12-22 17:45、ほかも 2026-12-22）。ゴーストの名と文の部分は省いた。

```
上の辺に腰かける
11:55:26.593734Z osuwari_seated seat=1 scope=0 on="target" clip=Clear target=Some(RectPx { left: 914, top: 1200, right: 1786, bottom: 1486 }) x=968 y=340 w=764 h=1094
11:55:27.077326Z osuwari_seated seat=1 scope=0 on="base" clip=Clipped { dpi: 192 } target=Some(RectPx { left: 0, top: 0, right: 2880, bottom: 1704 }) x=1058 y=844 w=764 h=1094
11:55:28.246315Z osuwari_target_changed seat=1 scope=0 hwnd="-" reason=NotFound(Missing) frame=None
右上の隅に座る
11:55:29.306105Z osuwari_seated seat=1 scope=0 on="target" clip=Clear target=Some(RectPx { left: 914, top: 500, right: 1786, bottom: 786 }) x=982 y=320 w=764 h=1094
後ろからのぞく
11:55:49.538943Z osuwari_seated seat=1 scope=0 on="target" clip=Clear target=Some(RectPx { left: 914, top: 1200, right: 1786, bottom: 1486 }) x=968 y=340 w=764 h=1094
11:55:49.549849Z window_beside_applied key=1 side=Some(Back) hwnd="0x6B082C" how=After(0x6b082c) count=4
上に立つ
11:55:51.986557Z osuwari_seated seat=1 scope=0 on="target" clip=Clear target=Some(RectPx { left: 914, top: 1200, right: 1786, bottom: 1486 }) x=968 y=106 w=764 h=1094
11:55:51.997925Z window_beside_applied key=1 side=Some(Front) hwnd="0xF712DC" how=After(0xfe0642) count=4
ゴーストをクリック（back）
11:55:55.725445Z window_beside_applied key=1 side=Some(Back) hwnd="0x1C10E76" how=After(0x1c10e76) count=4
タスクバーの上に立つ・離れる
11:55:58.739843Z osuwari_target_changed seat=1 scope=0 hwnd="0x641144" reason=Foreground frame=Some(RectPx { left: 0, top: 1704, right: 2880, bottom: 1800 })
11:55:58.753028Z window_beside_applied key=1 side=Some(Front) hwnd="0x641144" how=After(0x46103e) count=4
11:55:58.979123Z window_beside_applied key=1 side=Some(Front) hwnd="0x1C10E76" how=Band(Leave) count=4
交代モードの 2 体目（隠れている間・表示）
11:56:04.360112Z osuwari_seated seat=2 scope=0 on="target" clip=Clear target=Some(RectPx { left: 1214, top: 300, right: 2386, bottom: 686 }) x=1478 y=120 w=868 h=1374
11:56:05.741197Z ghost_swap_switched from_seat=1 to_seat=2 to_ghost="emo2b" cause=GhostCall
相手が無くなったときのモニタ（直す前）
11:56:09.581492Z osuwari_monitor_replaced seat=2 scope=0 pick=Primary monitor=65612
2 回目の走り（左のモニタ・相手が閉じた後）
12:18:41.663426Z osuwari_seated seat=1 scope=0 on="base" clip=Clear target=None x=-603 y=1660 w=573 h=821
2 回目の走り（580 ms の遅れ）
12:19:02.678216Z osuwari_target_changed seat=1 scope=0 hwnd="0x30576" reason=Foreground frame=Some(RectPx { left: -1831, top: 195, right: 4, bottom: 1805 })
12:19:03.477422Z osuwari_target_changed seat=1 scope=0 hwnd="0x3C0EEE" reason=Foreground frame=Some(RectPx { left: 714, top: 1200, right: 1586, bottom: 1586 })
3 回目の走り（左のモニタ・中心が画面の下に在る時に相手が閉じる・この後に osuwari_monitor_replaced は無い）
12:31:41.086562Z osuwari_seated seat=1 scope=0 on="base" clip=Clipped { dpi: 144 } target=Some(RectPx { left: -1889, top: 1200, right: -1011, bottom: 1489 }) x=-603 y=1660 w=573 h=821
12:31:41.354694Z osuwari_target_changed seat=1 scope=0 hwnd="-" reason=NotFound(Missing) frame=None
3 回目の走り（交代の直後の 1 回目の切り替え・前面になったのは 12:31:47.576087）
12:31:47.592904Z osuwari_target_changed seat=2 scope=0 hwnd="0x18D112A" reason=Foreground frame=Some(RectPx { left: 1614, top: 1220, right: 2486, bottom: 1606 })
4 回目の走り（相手の最小化と、前面にしない戻り）
12:48:15.366434Z osuwari_target_changed seat=1 scope=0 hwnd="-" reason=NotFound(Minimized) frame=None
12:48:15.368304Z osuwari_seated seat=1 scope=0 on="base" clip=Clear target=None x=1058 y=610 w=764 h=1094
12:48:15.532966Z osuwari_target_changed seat=1 scope=0 hwnd="0xDA01B2" reason=LastSat frame=Some(RectPx { left: 514, top: 1200, right: 1386, bottom: 1586 })
12:48:15.900581Z osuwari_target_changed seat=1 scope=0 hwnd="-" reason=NotFound(Hidden) frame=None
12:48:16.049478Z osuwari_target_changed seat=1 scope=0 hwnd="0xDA01B2" reason=LastSat frame=Some(RectPx { left: 514, top: 1200, right: 1386, bottom: 1586 })
4 回目の走り（タスクバーから基準の矩形・bottom・見切れた窓へ直に移る。「常に手前に表示」は切）
12:48:16.391565Z window_beside_applied key=1 side=Some(Front) hwnd="0x641144" how=After(0x46103e) count=4
12:48:16.527202Z window_beside_applied key=1 side=None hwnd="-" how=Band(Leave) count=4
12:48:16.920738Z window_beside_applied key=1 side=None hwnd="-" how=Band(Leave) count=4
12:48:17.318441Z window_beside_applied key=1 side=None hwnd="-" how=Band(Leave) count=4
4 回目の走り（back の間の \v・zorder,1,0・zorder,0,1・!stayontop の後の直し）
12:48:21.338219Z window_beside_applied key=1 side=Some(Back) hwnd="0xDA01B2" how=After(0xda01b2) count=4
12:48:21.617780Z window_beside_applied key=1 side=Some(Back) hwnd="0xDA01B2" how=After(0xda01b2) count=4
12:48:21.932860Z window_beside_applied key=1 side=Some(Back) hwnd="0xDA01B2" how=After(0xda01b2) count=4
12:48:22.545037Z window_beside_applied key=1 side=Some(Back) hwnd="0xDA01B2" how=After(0xda01b2) count=4
5 回目の走り（管理者の窓は 0x2530E52、自分の窓は 0x265071E。front）
17:45:06.019865Z osuwari_target_changed seat=1 scope=0 hwnd="0x2530E52" reason=Foreground frame=Some(RectPx { left: 1511, top: 1250, right: 1989, bottom: 1639 })
17:45:06.029382Z window_beside_applied key=1 side=Some(Front) hwnd="0x2530E52" how=Band(Raise) count=4
17:45:06.029513Z window_beside_failed key=1 side=Some(Front) hwnd="0x2530E52" after="0x26E10EC" code="0x80070005"
17:45:06.405185Z osuwari_seated seat=1 scope=0 on="base" clip=Clipped { dpi: 192 } target=Some(RectPx { left: 0, top: 0, right: 2880, bottom: 1704 }) x=1058 y=610 w=764 h=1094
17:45:07.129386Z osuwari_target_changed seat=1 scope=0 hwnd="0x265071E" reason=Foreground frame=Some(RectPx { left: 611, top: 1250, right: 1089, bottom: 1639 })
5 回目の走り（back）
17:45:08.345345Z osuwari_target_changed seat=1 scope=0 hwnd="0x2530E52" reason=Foreground frame=Some(RectPx { left: 1591, top: 1310, right: 2189, bottom: 1779 })
17:45:08.349289Z window_beside_failed key=1 side=Some(Back) hwnd="0x2530E52" after="0x2530E52" code="0x80070005"
5 回目の走り（管理者の窓を閉じる前に自分の窓が相手になる・自分の窓を閉じる）
17:45:08.794289Z osuwari_target_changed seat=1 scope=0 hwnd="0x265071E" reason=Foreground frame=Some(RectPx { left: 611, top: 1250, right: 1089, bottom: 1639 })
17:45:11.026572Z osuwari_target_changed seat=1 scope=0 hwnd="-" reason=NotFound(Hidden) frame=None
17:45:11.027042Z osuwari_seated seat=1 scope=0 on="base" clip=Clear target=None x=1058 y=844 w=764 h=1094
```

### 12.5 実機で通していないもの

次の項目は、実機の走りでは通していない。上の 3 つは画面なしのテストだけで確かめた。

- 前面の窓が無い瞬間に知らせを読む場合（12.2）。実機の走りではその瞬間に当たらなかった。
- 相手の窓が別の仮想デスクトップへ移る・戻る場合（要件 5.3・5.4）。開発者のデスクトップを切り替えるので、areka を起こした走りには入れない。知らせが相手のスレッドに絞った登録へ届くことだけは、11.2 の ⑷ で実機で確かめた。
- モニタの構成が変わる場合と、窓がどのモニタとも重ならない場合（主モニタを選ぶ段）。
- 検索・タスクビュー・IME のパネルが前面になる場合（要件 2.3）。クラス名と実行ファイルは 11.3 の実機の調べで集めた。座れない窓に当たることは、その値を使うテストで確かめた。

次の項目も走らせていない。下の 3 つの理由から、走らせずに済ませる。

- 座っている管理者の窓が閉じる場合（要件 5.3）。
  - 管理者の窓の破棄と非表示の知らせは、相手のスレッドに絞った登録へ届く（11.2 の ⑴）。
  - 相手が閉じた後の座り直しは、ふつうの窓で確かめた（12.1）。
  - areka には、相手が管理者の窓かどうかで分かれる処理が無い。
- `@文字列`・`#数値` で管理者の窓に座る場合。5 回目の走りは `active` だけを使った。
