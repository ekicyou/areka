# ギャップ分析: window-timed-directives

- 調べた日: 2026-12-19
- 調べた木: ブランチ `claude/kiro-start-window-timed-directives-414e95`（main `1bdfd4a89` の上・`window-snap` 着地済み）
- 入力: `requirements.md`（13 要件・Open Questions 16 項）・`brief.md`（とくに「2026-12-19 棚卸58の再測定」の穴 ⑴〜⑺）・steering（`product.md`・`tech.md`・`structure.md`）・`.kiro/specs/completed/element-animation-easing/design.md`
- 方針: 決めは出さず、コードの事実と選べる形を並べる。SSP は起こしていない（測りの要る所は「設計の段へ持ち越す調べ」に置いた）。

## 分析の要約

- **時間の土台はそろっている**: dola の直の遷移の口（`start_direct`・`conclude_tagged`・`stop_variable`・`value`）と CSS の形の読み手（`CssEasing` の `FromStr`）は着地済みで、areka 側の使い手はまだ 1 つも無い。台本の合図は絶対の発火時刻 `fire_time` を運ぶので、変化の始まりの時刻を UI のフレームの時刻ではなく台本の時刻に合わせられる。
- **足りない物は 4 つの受け口と 1 つの読み**: `\![moveasync]`・`\![set,scaling]`・`\![set,alpha]` を選ぶ受け口が無い（`MoveCueSink` は名前 `move` だけを選ぶ）。`compile.rs` は汎用の `\!` の長さをいつも 0 にし、時刻を進める読みを持たない。`\![move]` の引数の読み手は `areka-runtime` にあり、`areka-sakura`（`compile.rs`）からは呼べない。
- **倍率は 1 つの数で通っている**: `ScaleRatio`（`u32/u32`・正の数だけ）が表示・当たり判定・配置の 45 ほどのファイルを通る。横と縦の別々の倍率・負の倍率・0 の倍率は、この型の上では表せない。wintf の `LayoutScale` は横と縦を別々に持つので、描く所だけは対応できる。
- **倍率を変えるたびに知らせが出る作り**: 表示層は描く倍率が変わるたびに `ScaleChange` を積み、毎フレームの最後の相が表を書いて `OnShellScaling` を送る。時間をかけた倍率を今の道へそのまま流すと、毎フレーム知らせが出て、窓の大きさも毎フレーム変わる。
- **調べの要る所**: 移動中のモニタの DPI の変わり・利用者のドラッグ・最初の表示までの預かりと時間の関わり、毎フレームの倍率の変わりの重さ、SSP の位置の形の時間の欄・透明度とクリック・バルーンへの掛かり方。

## 1. 要件と今の資産の対応

印: **Missing**（無い）・**Unknown**（調べが要る）・**Constraint**（今の作りが縛る）。

| 要件 | 使える資産 | ギャップ |
|---|---|---|
| 1 `\![move]` の時間 | `move_cue_args.rs` の `read_duration`（`duration_ms` は読めている）・`move_cue_place.rs` の `apply_move_directive`（行き先の計算・吸い付き・お座り・組の相方・面のずれ）・`move_window_to` | **Missing**: 途中の位置を毎フレーム書く道。**Constraint**: `apply_move_directive` は計算と書き込みと随伴が 1 つの関数で、行き先だけを求める口が無い |
| 2 `\![moveasync]`・`cancel` | 同上 | **Missing**: 名前 `moveasync` を選ぶ受け口（`MoveCueSink::emit` は `name != "move"` で捨てる）・`cancel` の受け口・台帳の行（`moveasync,cancel` の行は網羅台帳に無い） |
| 3 `\![set,scaling]` | `ScalePolicy`（作者 DPI × 表示倍率）・`set_target_zoom`・`refresh_scale`・`rescale_windows`・`DisplayScaling::zooms(scope)` | **Missing**: タグの倍率を持つ所。**Constraint**: `ScaleRatio` が 1 つの正の数・`DisplayZoom` が 25〜400 の整数の % |
| 4 `\![set,alpha]` | wintf の `Visual.opacity`（`visual_sync.rs` が WUC の `SetOpacity` へ写す） | **Missing**: areka の中で `opacity` を書く所（今は 0 か所） |
| 5 時間と待ち方 | `compile.rs` の `scan`（字と `\w` で `offset` を進める）・`choice_timeout_of`（汎用の `\!` の引数を compile で読む前例） | **Missing**: 汎用の `\!` に長さを付けて `offset` を進める読み。**Constraint**: `areka-sakura` は `areka-runtime` に依存しない |
| 6 途中の次の指令 | dola の `start_direct`（走っている直の変化は変数単位で切り、その時刻の値から始める） | 変数を軸ごと（x・y）に分ければ 6.3 はそのまま成り立つ |
| 7 `--easing` | `dola::CssEasing`（`FromStr`・誤りのバイト位置つきの `CssParseError`）・`EasingFunction::Css`・字句の二重引用符の処理（`areka-parsers/src/sakura/lexer.rs`） | **Missing**: `--easing`・`--ease` のキーの読み（今は `UnknownKey` で記録して捨てる） |
| 8 倍率の知らせ | `ScopeScaleCells`・`ghost_session_scope_scale.rs`・`scale_notice.rs` の `plan_scale_notices` | **Constraint**: 知らせは描く倍率が変わるたびに出る。表は 1 つの数で `p,p` を返す |
| 9 値を保つ・捨てる | 席ごとの `RuntimeWiring`（席が降りると一緒に落ちる）・`switch.rs` | **Missing**: シェルの切り替えで移動を止める所。**Unknown**: 交代モードの窓が隠れている間の相の回り方 |
| 10 進める・中断 | `TalkLifecycleSignal`（`TalkStarted`・`TalkEnded`・`UserBreak` を時刻つきで UI へ）・`conclude_tagged(tag)` | **Missing**: 変化と台本の番号の結び付け（`MoveCueSink` は `Clone` の一括の実装でトークの番号を受け取らない） |
| 11 お座りと画面の変化 | `place_anchored(…, PlaceCause::Script)`・`commit_osuwari_move`・`ShownShellScale` → `resit_osuwari` | **Unknown**: 途中の位置をどの口で書くか（穴 ⑸⑹⑺） |
| 12 記録 | `MoveNote` と `move_arg_substituted` の `warn!` | `TimedMoveImmediate` の腕を外す・同じ形の記録を 3 つの指令へ広げる |
| 13 対応表と試験 | `consumer_ledger.rs` の `CANONICAL_ROWS`・`consumer_ledger_test_support.rs` の `samples`・網羅台帳・§8 | **Missing**: 3 行（`moveasync`・`set,scaling`・`set,alpha`）。**Constraint**: `check_script` に引数の単位の判定が無い（4 の 2 で後述） |

## 2. コードの事実

### 2.1 台本の読みと時刻（`crates/areka-sakura/src/compile.rs`・589 行）

- `Instruction::GenericCommand` は名前と引数をそのまま 1 つの合図へ載せ、`duration` を 0 にし、`offset` を進めない（281〜306 行）。
- 同じ腕で `choice_timeout_of(name, raw_args)` が `set,choicetimeout` の引数だけを読み、走査の値を書き換えている。時間つきの指令の長さを読む所も、同じ形で足せる。
- 字は `text_playback_duration` の長さを、`\w` は `CueCommand::Wait` の長さを `duration` に入れ、直後に `offset` を足す。待つ形の合図に長さ `d` を入れて `offset += d` とすれば、後ろの字と `\w`・`\_w` は同じ長さだけ後ろへずれる（要件 5.5 の働きは今の走査で足りる）。
- 長さの決まりは「全演者が `duration` を尊重し、ローカルの遅れを作らない」（`dola::cue::TalkCue::duration` の説明）。`BalloonLifecycleSink` は `fire_time + duration` の最大をバルーンの消える時刻の起点にするので、待つ形の長さはバルーンの待ち時間の起点にも入る。
- `areka-sakura` の依存は `dola`・`areka-actor`・`areka-parsers`・`areka-talk` で、`areka-runtime` を引かない。`parse_move_directive` は `areka-runtime/src/move_cue_args.rs` にあるので、`compile.rs` からは呼べない。dola は引くので `CssEasing` は compile からも読める。
- 字句の読み手は `"…"` で包んだ引数を 1 つの引数として返す（`lexer.rs` 383〜420 行・`""` は `"` 1 字）。`"--easing=cubic-bezier(0.2,0,0,1)"` は今の字句で 1 つの引数になる。

### 2.2 合図の配り方と受け口

- 合図は `CuePlayer::tick(now)` が発火時刻の来た物から配る。`TalkCue` は `fire_time`（絶対の時刻）・`at`（台本の時刻）・`duration` を運ぶ。UI の `FrameTime` と同じ時計なので、変化の始まりに `fire_time` を使える。
- `MoveCueSink` は talk のスレッドで `PositionCue` に直して mpsc で UI へ送る。`PositionCue::Move(MoveDirective)` は発火時刻を運ばない。
- `MoveCueSink` は `Clone` による `BootCueSink` の一括の実装に乗っており、`begin_talk(talk_id, …)` を受けない。トークの番号が要るなら、`BalloonLifecycleSink` と同じく自分で `BootCueSink` を実装する。`TalkId` は `areka-talk` の `TalkId(u64)` で、dola の `DirectRequest.tag: u64` にそのまま入る。
- 起点の置き直し（`CuePlayer::reanchor`・`shift_origin`）があり、UI へは `TalkLifecycleSignal::OriginMoved` で届く。待つ形の変化を始めた後に起点が動いたときの扱いは要件に無い。
- `MoveCueSink::emit` の選び方は `match (name, tokens.first())` の組と、最後の `name != "move"`。`moveasync`・`set,scaling`・`set,alpha` はどこにも当たらず `debug!` で捨てられる。

### 2.3 `\![move]` の今の道

- 名前付きの形のキーは `x`・`y`・`time`・`base`・`base-offset`・`move-offset`・`option` の 7 つで、ほかは `MoveNote::UnknownKey` で記録して捨てる。`--easing`・`--ease`・`--event` は今これに当たる。`option` の値は `ignore-sticky-window` だけを知る。
- `read_duration` は `u32` に読めた正の値で `MoveNote::TimedMoveImmediate` を積む（要件 12.5 で外す腕）。
- `apply_move_directive`（`move_cue_place.rs`）は、基準を解く → `compute_move_target` → `place_anchored(…, PlaceCause::Script)` → `move_window_to` → `commit_osuwari_move` → `ScriptPlaced` を付ける → `rebase_shift_axes` → `follow_sticky_move(delta)` の順に 1 回で行う。行き先だけを返す口は無い。
- 位置の記憶は書かない（§8 の 140 行目）。組の相方は「実際に動いた量」だけ動き、相方の記憶も書かない（網羅台帳 3310 行目）。毎フレームの差を `follow_sticky_move` へ渡す形で、相方を同じ時間で動かせる。
- 吸い付いた窓（既定は下端）は、吸い付いた軸の台本の値を使わない（§8 の 139 行目）。下端の窓へ時間つきの `\![move]` を書くと、動くのは X だけになる。
- 位置の指令は、動かす窓と基準の窓が最初の面を表示するまで `move_hold.rs` が預かる。預かった時間つきの指令を放すとき、発火時刻からもう長さが過ぎていることがある。

### 2.4 毎フレームの相（`crates/areka-runtime/src/frame.rs`・575 行）

- `frame_system` は席ごとに `RuntimeWiring` を取り出し、22 の相を 1 つの席ずつ続けて回す（`seat_loop.rs`）。相の順は、5 DPI → 6 表示倍率 → 7 作業領域の変化 → 8 表示の指令 → … → 15 位置の指令（`run_move_drain_phase`）→ 16 面の `move` のずれ → 17・18 連鎖 → 19・20 文字 → 22 倍率の知らせ。
- 倍率の変わり（相 5・6）は位置の指令（相 15）より前にある。相 15 で受けた `\![set,scaling]` を同じフレームの絵に出すには、相 15 の中か後で倍率をそろえ直すか、倍率の指令を相 6 より前で取り出す必要がある。
- `RuntimeWiring` は NonSend の席の表（`GhostSeatMap<T>`・`put_in_seat_map` が `insert_non_send`）に住む。`Send` でない `dola::DolaRuntime` を `RuntimeWiring` に直に持たせられる。
- `tick_dola_animators_in_world(world)` は World の**全部の** `DolaAnimator` を `FrameTime` で刻む。席ごとの相の中で呼ぶと、後の席の番で前の席の animator を同じ時刻でもう一度刻む。同じ時刻の 2 度目の刻みは差分を出さず `last_result` を空にするが、`value()` が読む持つ値の表は消えない（設計 5.8）。`tick_dola_animators` 係はどのスケジュールにも載っていない。
- `DolaAnimator::tick` は `pub` なので、席の窓の animator だけを刻むこともできる。その道では ANIM の起床の旗（`tick_wake` は wintf の `pub(crate)`）が立たないので、走っている間は `TickWaker::new().wake()` を自分で呼ぶ。

### 2.5 倍率

- `ScaleRatio`（`areka-emo-compose/src/scale.rs`）は既約の `num/den`（どちらも `u32`・1 以上）。`new(0, _)` は `None`。負の数は持てない。`ScaleRatio` を綴るファイルは本番だけで約 45（`areka-emo-present`・`areka-placement`・`areka-runtime`・`areka-emo-text`）。
- 描く所: `mount.rs` の `logical_arrangement` が `LayoutScale { x: k, y: k }` を書く。wintf の `LayoutScale` は `x`・`y` を別々に持つ。
- 当たり判定: `hit.rs` は `ScaleRatio::unscale_coord` 1 本で縮める（横と縦で同じ数）。
- 政策: `ScalePolicy { author_dpi, zoom: DisplayZoom }`。`DisplayZoom` は 25〜400 の整数の %。合計の上限は「表示倍率 × 窓の DPI ≦ 400 × 96」で、越えた分は表示倍率の側だけを下げる（`DisplayZoom::applied`）。上限の計算にタグの倍率の欄は無い。
- `set_target_zoom` は政策を差し替えるだけで描き直さない。`refresh_scale` が `apply_show` を呼び直して新しい k で組み直し、窓の物理の大きさが変われば `pending_resize` を積む。
- 表示倍率の相（`display_scaling.rs`）は、受けた知らせを席の値に畳み、`rescale_windows` で窓の大きさと位置をそろえる。席に整合待ちの窓があると何もせず起床だけを立てて戻る。変わるたびに `info!(display_scaling_changed)` を 1 行書く。
- `DisplayScaling::zooms(scope)` がスコープごとのシェルとバルーンの表示倍率を返す（バルーンは「バルーンも連携する」の設定 `balloon_sync` と descript の `balloon.syncscale` で決まる）。タグの倍率をスコープごとに掛けるなら、ここの結果に掛ける形が近い。

### 2.6 倍率の知らせ

- 表示層は `apply_show` の中で、描く倍率（`AppliedScale { ratio, dpi_x }`）が装着ごとの起点と違うたびに `ScaleChange` を積む（`show.rs` 387 行）。
- 相 22（`scale_notice.rs`）は積まれた物を target ごとに「最初の前・最後の後」へ畳み、表を書き、百分率の文字が違えば `OnShellScaling`／`OnBalloonScaling` を送る。席へのイベントを止めている間（`events_withheld`）は表だけ書いて送らない。
- `currentghost.scope(ID).scaling` は表の `ScaleRatio` を `scaling_text` で `p,p` にする。この数は描く倍率そのもので、**DPI の倍率を含む**（例: 作者 96 DPI・窓 144 DPI・表示倍率 100% で `150,150`）。要件 8.1 の「遊ぶ人の倍率 × タグの倍率」は、今の値（DPI の倍率 × 遊ぶ人の倍率）とは言い方が違う。「タグの倍率が 100% のときは今と同じ値」の文と合わせると、意図は「今の値 × タグの倍率」と読める。
- 時間をかけた倍率を表示層の今の道で毎フレーム変えると、毎フレーム `ScaleChange` が積まれ、表が毎フレーム書かれ、イベントも毎フレーム出る。表が毎フレーム変わるのは 8.2（途中の値を返す）に合うが、8.4（終わりに 1 回だけ送る）には抑える仕組みが要る。

### 2.7 透明度と当たり判定

- シェルの描画面の entity は `HitTest::surface_alpha()`（`HitTestMode::SurfaceAlpha`）で、描画面の入れ物の画素の α だけを読む（`surface_alpha_hits`）。`Visual.opacity` を掛けるのは `HitTestMode::Bounds` の腕だけで、そこは自分の entity の `Visual` だけを読む（`wintf/src/ecs/layout/hit_test/mod.rs` 357〜414 行）。
- シェルの窓の文字の層の slot は `HitTest::bounds()` を持つ（`mount.rs` の `slot_hit_test`）。透明度を描画面の entity にだけ書けば、当たり判定は今のまま変わらない（議題 4 の仮定どおり）。文字の層の slot にも書けば、その slot の当たりは不透明度 × 前景の α で決まる。
- `Visual.opacity` は `visual_sync.rs` が WUC の `SetOpacity` へ写す。areka の中で `opacity` を書く所は今 0 か所。

### 2.8 お座り（`crates/areka-placement/src/follow/osuwari_seat.rs`・739 行）

- `place_anchored(world, window, anchor, raw, size, PlaceCause::Script)` は、お座りの窓では行き先の位置と `SeatCommit`（比率と前回の位置）を返し、比率は書き換えない（組の子の記録の旗 `child_noted` だけは書くことがある）。`commit_osuwari_move` が書き込みの後に確定する。途中の位置を同じ口に通し、着いた時だけ確定する形は今の口で組める。
- 大きさの着地（`move_base_wait.rs` の `push_shell_scale`）は、窓ごとの `ShownShellScale` が変わった窓に新しい k を書き、お座りの窓は `resit_osuwari(…, false, PlacementRoute::Resnap)` で座り直す。描く倍率を毎フレーム変えると、お座りの窓は毎フレーム座り直す（議題 10 の仮定「途中も座り直す」は今の道で起きる）。

### 2.9 台本の終わり・中断

- UI へは `TalkLifecycleSignal` の `TalkStarted { at, talk_id }`・`TalkEnded { at }`・`UserBreak { at }` が時刻つきで届く（`talk_lifecycle.rs`）。可視性の相がそれを時刻の順に当てている。
- dola の `conclude_tagged(tag)` は印の合う直の変化を全部、終わりの値にして終える。印をトークの番号にすれば、要件 10 の「その台本が始めた変化」を 1 回の呼び出しで終わりへ飛ばせる。
- `talk-fast-forward` は未着手で、読み手が台本を先へ進める口はまだ無い。

### 2.10 対応表・台帳・`check_script`

- `CANONICAL_ROWS`（`consumer_ledger.rs`）に `("move", None, MoveSink)` があり、`moveasync`・`set,scaling`・`set,alpha` の行は無い。行を足すと `consumer_ledger_test_support.rs` の `samples` も合わせる（`samples_cover_exactly_the_ledger_rows` が見張る）。compile で読む指令の担当には前例 `ScriptCompile`（`set,choicetimeout`）がある。
- `check_script` の判定（`crates/areka/src/mcp/check_script_judge.rs`）は、名前と第 1 引数で受け手が在るか（`command_handled`）と、`choice_timeout_of` の読めない値だけを見る。`\![move]` の引数やオプションを診る所は無い。`--easing`・`--wait`・`--time` は今も誤りとして出ない。要件 13.2 は「何も足さずに満たす」か「引数の単位の判定を新しく足す」かのどちらかになる。
- 網羅台帳（`doc/ukadoc-coverage/ledger/sakura-script.toml`）: `\![move]` は `degraded`・持ち主 `areka-P0-move-canon`。`\![moveasync]` は `absent`・持ち主が空。`\![set,alpha]` は `absent`・持ち主 `sakura-time-directives`・`introduced = "2.7.52"`。`\![set,scaling]` は 3 行（1 つの引数の形・`横,縦,オプション` の形が `absent`・持ち主 `sakura-time-directives`、`横,縦` の形は後者の `alias`）。`moveasync,cancel`・`OnMoveComplete`・`--option=force-overlap-events` の行は無い。
- `doc/COMPAT_ARCHITECTURE.md` §8 の 138 行目が「`time>0` は補間せず最終の位置へすぐ置く」の行で、この spec で書き換える。

## 3. Open Questions に関わるコードの事実

| 項 | コードの事実 |
|---|---|
| 1 負の倍率 | `ScaleRatio` は `u32/u32` で負を持てない。反転には、描く所の `LayoutScale` に負の数を入れる（wintf の変換が負を受けるかは未確認）か、絵を裏返して描くかが要り、当たり判定の `unscale_coord` と ID の描き先の読みも裏返す。今の型の外の仕事になる |
| 2 横と縦の別々 | 描く所（`LayoutScale`）は横と縦を別々に持つ。`ScaleRatio`・`unscale_coord`・`scaled_extent`・`ScopeScaleCells`（1 つの数）・`scaling_text`（`p,p`）・配置の測り（`areka-placement` の約 10 ファイル）は 1 つの数。別々にするなら、`ScaleRatio` を全部 2 つにするより、タグの倍率だけを横と縦の組で別に持ち、描く・当てる・窓の大きさ・`scaling` の文字の 4 か所で掛ける形のほうが触る所が少ない。brief の Out of Boundary「拡大の式と逆算は変えない」とはどちらの形でも食い違う |
| 3 上限と下限 | 合計の上限は `DisplayZoom::applied` の `zoom × dpi ≦ 400 × 96` で、タグの倍率の欄は無い。`DisplayZoom` は 25〜400 の整数。`ScaleRatio::new(0, _)` は `None`。タグの倍率を上限に含めるなら、`ScalePolicy` か `applied` に欄を足す |
| 4 透明度と当たり判定 | シェルの描画面は `SurfaceAlpha` で、`Visual.opacity` を見ない。描画面の entity の `opacity` だけを変えれば、当たり判定は変わらない。`Bounds` の entity（文字の層の slot）は `opacity` を掛ける |
| 5 バルーン | 透明度: バルーンは別の窓なので、シェルの描画面の `opacity` はバルーンに掛からない。倍率: `DisplayScaling::zooms(scope)` がバルーンの表示倍率をシェルに連動させるかを `balloon_sync`・`balloon.syncscale` で決めている。タグの倍率もこの結果に掛ければ「連携する」の設定に従う |
| 6 途中の値 | 表示層の今の道で倍率を毎フレーム変えると、表（`currentghost.scope(ID).scaling`）は毎フレーム途中の値になり、`OnShellScaling` も毎フレーム出る。終わりに 1 回だけ送るには、時間つきの変化の間は知らせを止め、終わりに始まりの値と終わりの値で 1 回送る仕組みを足す（`plan_scale_notices` は target ごとに最初の前と最後の後に畳むが、畳むのは 1 フレームの中だけ） |
| 7 シェルの切り替え・終了 | 席が降りると `RuntimeWiring` が落ちる（`seat_loop.rs`）ので、変化の状態を `RuntimeWiring` か席の窓の entity に持てば、ゴーストの終了で一緒に捨てられる。シェルの切り替えの後始末は `switch.rs`（931 行・1,000 行の手前）の相にある。正典の引数なしの `\![reset]` の受け口は無い |
| 8 中断 | `TalkLifecycleSignal::UserBreak { at }` と `TalkEnded { at }` が UI へ届く。`conclude_tagged(talk_id)` で終わりの値へ飛ばせる。その時刻の値で止める別案は `stop_variable(variable, at)` で組める |
| 9 交代モード | 席へのイベントを止める判定は `SessionHooks::events_withheld`。隠れている席でも `frame_system` は結線の在る席を全部回すので、変化の時計は進む。隠れた窓に位置や倍率を書いたときの振る舞いは未確認 |
| 10 お座り | 2.8 のとおり。途中の位置を `place_anchored(…, Script)` に毎フレーム通しても比率は書き換わらず、着いた時に `commit_osuwari_move` を 1 回呼べば確定は 1 回で済む。倍率は `ShownShellScale` の変わりで毎フレーム `resit_osuwari` が走る |
| 11 移動中の画面の変化 | 作業領域の変化の再スナップ（相 7）は位置の指令（相 15）より前に回る。変化を相 15 の後で書けば、同じフレームでは途中の位置が後に勝つ。窓がモニタをまたぐと `Changed<DPI>` で相 5 が窓を射影し直すので、DPI の違うモニタへの移動は調べが要る |
| 12 SSP 2.9.45 の追加 | `--event`・`--ease` は今 `UnknownKey` で記録して捨てる。網羅台帳に `OnMoveComplete`・`force-overlap-events` の行は無い（台帳の写しが 2.9.45 より前） |
| 13 旧い位置の形の `--easing` | 旧い形の欄は 6 つ（`move_cue_args.rs` の表）で、7 欄目以降は読まない。旧い形の判定は「どの引数も `--` で始まらない」なので、旧い形に `--easing=` を混ぜると全体が名前付きの形として読まれ、位置の欄は全部 `MalformedArg` になる |
| 14 位置の形の時間の欄 | `\![set,alpha]`・`\![set,scaling]` の読み手は無い。決める材料はコードに無く、SSP の測りが要る |
| 15 `cancel` の範囲 | dola の `stop_variable(variable, at)` は、直の変化ならその変数だけをその時刻の値で止める。位置の変数をスコープごとに持てば、`\![move]` が始めた動きも `\![moveasync]` が始めた動きも同じ呼び出しで止まる |
| 16 行き先を決める時刻 | `apply_move_directive` は基準の矩形をその時の World から 1 回読む。行き先を始まりに 1 回決める形は今の計算をそのまま使える。追い直す形は、毎フレーム基準を解き直す新しい道になる |

## 4. 実装の進め方の選択肢

### 案 A: 今の受け口と相を広げる

- `MoveCueSink` に `moveasync`・`set,scaling`・`set,alpha` の腕を足し、`PositionCue` に腕を足す。時間つきの指令は `run_move_drain_phase` の中で dola の変化を始め、同じ相の後半で値を読んで窓へ書く。
- 倍率は `ScalePolicy` にタグの倍率の欄を足し、`refresh_scale` → `rescale_windows` の今の道へ毎フレーム流す。
- 良い点: 新しいファイルが少ない。今の道（お座りの座り直し・連鎖・バルーンの追従）がそのまま効く。
- 悪い点: `drain_resnap.rs`（910 行）と `move_cue.rs`（426 行）が膨らむ。倍率が相 6 の後で変わるので、相の順を足すか、同じフレームの絵に出すために相 15 で倍率の道を呼び直す。毎フレームの知らせ・`info!` の記録・整合待ちの早戻りが時間つきの倍率にもそのまま当たる。

### 案 B: 時間つきの指令の部品を新しく立てる

- 新しい受け口（例: 窓の値の受け口）と新しい相（例: 「窓の値の変化の相」）を足し、席ごとに dola の runtime を 1 つ持つ。相は「受けた指令で変化を始める → 刻む → 位置・倍率・透明度の値を読んで書く」を 1 か所で行う。
- 行き先の計算は `apply_move_directive` から「行き先を求める部分」と「書いて随伴させる部分」を分けて両方から使う。
- 倍率は表示層にタグの倍率（横と縦の組）を渡す口を足し、時間つきの間の知らせは新しい相が抑えて、終わりに 1 回送る。
- 良い点: 時間の扱いが 1 か所にまとまり、決定論の試験の檻を相の単位で作れる。`drain_resnap.rs` を太らせない。
- 悪い点: 相の順の決め（倍率の相・位置の相・知らせの相との前後）が新しく要る。`apply_move_directive` の分け方を間違えると、瞬時の `\![move]` の振る舞いが変わる。

### 案 C: 両方を組み合わせる

- 受け口は `MoveCueSink` に腕を足し（選び方の 1 か所を保つ）、`PositionCue` で UI へ運ぶ。
- 時間の部分だけを新しいファイル（例: `frame/timed_window.rs` と `move_cue_timed.rs`）に置き、`run_move_drain_phase` から呼ぶ。位置は今の `move_window_to`・`follow_sticky_move`・`commit_osuwari_move` を使い、倍率は表示層の口を 1 つ足して今の `refresh_scale`・`rescale_windows` に乗せる。
- `compile.rs` の長さの読みは、`choice_timeout_of` と同じく `areka-sakura` に小さな関数を置き、`move_cue_args.rs` からもそれを呼ぶ（時間と `--wait` の読み手を 1 つにする）。
- 良い点: brief の触るファイルの見立て（`drain_resnap.rs` は 1,000 行の手前なので足す分は新しいファイルへ）に合う。今の道の働きを使いながら、時間の扱いを新しいファイルに閉じ込められる。
- 悪い点: 案 B ほど相の単位では分かれず、`run_move_drain_phase` の中の順に気を配る。

### どの案でも決める小さな分かれ道

1. **dola の runtime の持ち方**（穴 ⑵⑶）
   - (a) 席ごとに `dola::DolaRuntime` を `RuntimeWiring` に直に持ち、席の相の中で `tick(now)` を呼ぶ。`RuntimeWiring` は NonSend の表に住むので持てる。起床は `TickWaker` で自分が立てる。全 animator を刻む関数の「1 フレームに 1 回」の制約に触れない。
   - (b) キャラクターの窓ごとに `DolaAnimator`（wintf の Component）を付け、`tick_dola_animators_in_world` を `frame_system` の席の繰り返しの前か後で 1 回呼ぶ。席の相の中で始めた変化をそのフレームで読むには、相を「頼みを全部の席で集める段」と「値を書く段」に分ける。
   - (c) 窓ごとの `DolaAnimator` を席の相の中で `DolaAnimator::tick` で刻む。起床は自分で立てる。
   - 変数の名前は、(a) ならスコープの番号を含む決まった集まり（`位置の x`・`位置の y`・`倍率の横`・`倍率の縦`・`透明度` × スコープ）、(b)(c) なら窓ごとに 5 つで済む。どれも `held_values` は使ったスコープの数で頭打ちになる。
2. **compile の長さの読み手**: `areka-sakura` に置いて両方から呼ぶか、compile と受け口で別々に読むか（別々だと、同じ台本で待つ長さと動く長さが食い違う恐れがある）。
3. **倍率を窓の大きさに出す時機**: 毎フレーム窓の大きさを変える（今の倍率の道に乗る・お座りの座り直しと連鎖も毎フレーム）か、途中は WUC の変換だけで絵を拡げ、窓の大きさは終わりにそろえるか。後者は窓より大きく描けない（拡げる向きの途中で絵が切れる）ので、拡げるときだけ先に窓を最終の大きさにする、などの工夫が要る。
4. **変化の始まりの時刻**: 合図の `fire_time` を使う（台本の時刻にそろう・最初の表示までの預かりがあると、放した時点で途中から始まる）か、UI で受けたフレームの時刻を使う（1 フレームぶん遅れる）か。要件 5.7 と「1 フレーム遅らせない」の決まりからは前者が近い。

## 5. 要件の議論に上げる設計の決めごと

Open Questions の 16 項に加え、コードを読んで見つかった物を並べる。

1. **`currentghost.scope(ID).scaling` の値の言い方**（要件 8.1）: 今の値は DPI の倍率を含む描く倍率そのもの。「遊ぶ人の倍率 × タグの倍率」でなく「今の値 × タグの倍率」と書き直すか（2.6）。
2. **横と縦の別々の倍率の持ち方**（議題 2）: タグの倍率だけを横と縦の組で別に持ち、4 か所（描く・当てる・窓の大きさ・`scaling` の文字）で掛ける形か、`ScaleRatio` そのものを 2 つにする形か。前者でも brief の Out of Boundary の文を改める。
3. **負の倍率**（議題 1）: 反転を追跡の spec へ分けるとき、wintf の変換が負の係数を受けるかを先に確かめるか。
4. **時間つきの倍率の間の `OnShellScaling`**（議題 6）: 表示層は描く倍率が変わるたびに知らせを積む。時間つきの変化の間だけ止める仕組みを足すことになる。止めている間に遊ぶ人が表示倍率を変えたときに送るかも決める。
5. **倍率を窓の大きさに出す時機**（4 の 3）: 毎フレーム窓の大きさを変えるか、途中は絵だけを拡げるか。毎フレームの組み直しの重さと、お座りの毎フレームの座り直しが関わる。
6. **`check_script` の 13.2**: 今の `check_script` は引数やオプションを診ないので、`--easing` などは今も誤りにならない。13.2 を「受け手の表への登記だけで満たす」と読むか、引数の単位の判定（知らないオプションを出す）を新しく足すか。
7. **移動中の利用者のドラッグ**（要件に無い）: 時間をかけて動いている窓を利用者がつかんだとき、動きを止めるか、ドラッグの後も続けるか。`WindowDragging` の印は在る。
8. **移動中のモニタの DPI の変わり**（要件に無い・議題 11 の近く）: DPI の違うモニタへ窓が移ると、相 5 が窓の大きさと位置をそろえ直す。途中の位置の書き込みとどちらを先にするか。
9. **最初の表示までの預かりと時間**（要件に無い）: 位置の指令は窓が最初の面を表示するまで預かられる。預かった時間つきの指令を放すとき、発火時刻から数えるか、放した時刻から数えるか。待つ形では台本の時刻はもう進んでいる。
10. **起点の置き直しと待つ形**（要件に無い）: 台本の起点が動いた（`OriginMoved`）とき、走っている変化の時刻を一緒に動かすか。
11. **`apply_move_directive` の分け方**: 行き先を求める部分と、書いて随伴させる部分を分ける。分けた後も瞬時の `\![move]` の記録（`move_applied` の欄）と働きを変えない。
12. **旧い位置の形へ `--easing` を混ぜた台本**（議題 13）: 今の判定では、`--` で始まる引数が 1 つでもあると全体が名前付きの形になり、位置の欄が全部捨てられる。議題 13 の仮定（旧い形には足さない）のままでも、この崩れ方を記録の文で知らせるかを決める。

## 6. 規模と危うさ

- **規模: L（1〜2 週）**。dola の口・`CssEasing`・お座りの口・組の随伴・倍率の道は在る。足すのは受け口 3 つ・compile の長さの読み・時間の相・倍率の欄と知らせの抑え・透明度の書き込み・台帳と §8・決定論の試験。brief の見立て（20〜27 タスク）と合う。横と縦の別々の倍率を入れると、倍率の 4 か所の掛け算が足されて上の端に寄る。
- **危うさ: 中**。時間の式は dola に任せられ、位置は今の口を使える。一方で、相の順（倍率の相 5・6 と位置の相 15 の前後）・毎フレームの倍率の変わりの重さと知らせ・移動中の DPI とドラッグは今の作りに前例が無い。

## 7. 設計の段へ持ち越す調べ（Research Needed）

1. **毎フレームの倍率の変わりの重さ**: `refresh_scale` → `apply_show` → 窓の大きさ → 再配置を 60 fps で回したときの 1 フレームの所要（`perf(apply_show)` の行で測れる）。重ければ、途中は絵だけを拡げる形を比べる。
2. **wintf の負の係数**: `LayoutScale` に負の数を入れたときの `GlobalArrangement.bounds` と WUC の変換（反転を後の spec にするときの見積もりの材料）。
3. **`surface_alpha_at` が読む画素**: 描画面の入れ物の画素は `Visual.opacity` を掛ける前の値か（掛ける前なら、透明度は当たり判定に効かない）。
4. **SSP で測る物**（SSP が動いているときに）: `\![set,alpha]`・`\![set,scaling]` の位置の形の時間の欄の位置（議題 14）、透明度 0 の窓のクリック（議題 4）、バルーンへの掛かり方（議題 5）、時間つきの倍率の途中の `scaling` と `OnShellScaling` の回数（議題 6）、`\![moveasync,cancel]` が `\![move]` の動きも止めるか（議題 15）、負の倍率と 0 の倍率の描き方（議題 1・3）。
5. **交代モードで隠れた窓への書き込み**: 隠れている窓へ位置・倍率・透明度を書いたとき、表示したときにその値で出るか（議題 9）。
6. **移動中の DPI の変わり**: DPI の違うモニタへまたぐ時間つきの移動で、相 5 の射影し直しと途中の位置の書き込みがどう重なるか（決めごと 8）。

## 8. SSP で測った結果（2026-12-19・SSP 2.9.46・ゴースト「えも？？」・MCP の `sakurascript` と `get_property`）

| 台本 | 測った物 | 結果 |
|---|---|---|
| `\![set,scaling,200,--time=4000]` | 途中の `currentghost.scope(0).scaling` | `161,161` など途中の値を返す。終わると `200,200` |
| 同上 | 途中と終わりの `currentghost.scope(0).rect` | 窓の下の辺は動かず（1795 のまま）、横はほぼ中央を保って拡がる |
| 同上 | `currentghost.balloon.scope(0).scaling` | 100 のまま（この SSP では、タグの倍率はバルーンに掛からなかった。「バルーンも連携する」側の設定は確かめていない） |
| `\![set,scaling,150,150,4000]` | 1 秒後の `scaling` | `171,171`（途中の値）＝横・縦の 2 つの形では、3 つ目の位置の欄が時間 |
| `\![set,scaling,120,60]` | `scaling` と `rect` | `120,60`。窓は 458×328（元の 382×547 の 1.2 倍と 0.6 倍）＝横と縦を別々に掛ける |
| `\![set,scaling,-100,100]` | `scaling` と `rect` | `-100,100`（符号を残して返す）。窓の大きさは 100% と同じ（裏返りの絵は撮っていない） |
| `\![set,scaling,0]` | `scaling` と `rect` | `0,0`。窓は下の辺の中央の 1 点に縮む（見えなくなる）。誤りの記録は出ない |
| `\![set,alpha,30,3000,--wait]`・`\![set,alpha,30,--time=3000,--wait]` | 1.5 秒後の `get_status` | どちらも空（台本が終わっていた）。ただし同じゴーストの自前のトークが割り込んでいたので、`--wait` が待つかは決められなかった |

- 測れなかった物: 透明度の見え方とバルーンへの掛かり方（議題 4・5）、透明度 0 の窓のクリック、`\![set,alpha]` の位置の形の時間の欄、`--wait` の待ち、`OnShellScaling` の回数、`\![moveasync,cancel]`。同じウェーブの別のセッションが同じ時刻に SSP を使い、測りの途中で SSP が終わったため。
- 誤りの記録（`get_log` の error）は、どの台本でも 0 件だった。

## 9. 設計の段で決める事項（要件の議論で設計に回した物）

要件の議論では決めず、`/kiro-design` で決める。5 章と 4 章の小さな分かれ道を、要件の議論の区分けでまとめ直した。

1. dola の runtime の持ち方（4 章の 1・席ごとの `DolaRuntime` か窓ごとの `DolaAnimator` か）と、変数の名前の決まった集まり。
2. 待つ長さの読み手を 1 つにするか（`areka-sakura` に置いて compile と受け口の両方から呼ぶ）。
3. 時間つきの倍率の途中で、窓の大きさを毎フレーム変えるか、途中は絵だけを拡げるか（7 章の 1 の測りで決める）。
4. 変化の始まりの時刻を合図の `fire_time` にすること（「1 フレーム遅らせない」から）。最初の表示までの預かりから放した変化も、`fire_time` から数える。
5. `apply_move_directive` を「行き先を求める」と「書いて随伴させる」に分ける形。瞬時の `\![move]` の働きと `move_applied` の記録は変えない。
6. 時間つきの倍率の間だけ `OnShellScaling` を抑える仕組み（`plan_scale_notices` は 1 フレームの中しかまとめない）。
7. 負の倍率を wintf の `LayoutScale` の負の係数で描けるか、絵と当たりの鏡写しを自前で組むか（7 章の 2）。
8. DPI の違うモニタへまたぐ移動での、相 5 の射影し直しと途中の位置の書き込みの順（7 章の 6）。
9. 台本の起点が動いた（`OriginMoved`）とき、走っている変化の時刻を一緒に動かすか。
10. 旧い位置の形に `--` の引数を混ぜたとき、位置の欄が全部捨てられることを記録の文で知らせるか。

## 10. 設計の段の調べ（2026-12-19・`/kiro-design`）

- 調べの種類: 既存の作りの拡張（light）。ただし台本の待ち・wintf の負の倍率・知らせの経路が新しいので、コードの読みを 3 つに分けて並べた（台本と合図の側・フレームと移動と dola の側・倍率と透明度と当たり判定の側）。外部の新しい依存は無いので Web の調べはしていない。
- 使ったスキル: `kiro-spec-design`（手順と規則）・`japanese-writing`（設計書と本書の書き方）。

### 10.1 台本を止めて再開する道

- 本番で台本を止めて再開できるのは選択肢待ちの区切り（`WaitForChoice`）だけ。dola の `CuePlayer` は「動的な一時停止と再開を持たない」と書いてあり、`reanchor`・`shift_origin` の本番の呼び手は無い（`talk-fast-forward`・`parallel-visual-script` の brief も同じことを書いている）。
- `CuePlayer::reanchor`／`shift_origin` は全部の受け口へ `origin_set` を配り、`BalloonLifecycleSink` は `OriginMoved` を UI へ送り、バルーンの消える時刻をずらす。道は出来ている。
- `KanadeMsg::RaiseEvent` は許可の表（`ALLOWED_EVENT_IDS`）に無い名前を捨てる。`OnMoveComplete` は表に無い。`\![raise]`・`\![notify]` の道（`ScriptRaise`）は `On` で始まる名前を何でも通すが、済んだことを返す口が無い。
- kanade から talk へは `TalkCommand`（`Start` と同じ FIFO）で届く。
- 結果: 要件 14.5 の「知らせの処理が済んでから続きを再生する」には、新しい区切り `WaitForRelease` と、kanade が送り終わった後に出す解く指示（`ReleaseHandle::release` が dispatcher の受け箱へ入れる `DispatcherMsg::ReleaseWait`）が要る。解いたときは区切りの時刻が解いた時刻に当たるよう起点を置き直す（続きの字が一度に出ないように）。

### 10.2 dola の直の遷移の口

- `start_direct` は同じ変数に走っている直の遷移があれば、新しい始まりの時刻の途中の値から始め直す（`PlannedAction::Cut`）。要件 6.1 はそのまま成り立つ。
- `value()` は最後に刻んだ時刻の値しか返さない。始めた後に `tick(FrameTime)` を呼べば、そのフレームの時刻の値になる。
- `DirectRequest.range` は値を丸めるので、透明度の 0〜100 の丸め（7.6）に使える。
- `held_values` は名前ごとに 1 件で消えない。スコープごとに決まった 5 つの名前にすれば頭打ちになる。
- `DolaRuntime` は `Send` でない（`Rc` を持つ）。`RuntimeWiring` は NonSend の表に住むので直に持てる。本番で dola の runtime を刻む所はまだ無い。

### 10.3 負の倍率と 0 の倍率（wintf）

- `LayoutScale` は値を検べない。負の値では `GlobalArrangement` の外接枠が裏返り（右 < 左）、描画面の大きさが `None` になって描画面が作られず（`trace!` だけ）、当たり判定の `contains` も外れる。0 では外接枠が空になる。
- 描画面の中の絵は D2D の `replay_transform`（平行移動なし）で倍率を掛けて描いている。負の軸に平行移動を足せば、描画面の中で裏返して描ける。
- 入れ物の画素の α の当たり（`SurfaceAlpha`）は描画面の中身を読むので、中身が裏返っていれば当たりも裏返った絵に合う。WUC の変換で裏返すと、読み戻しの画素は裏返らないので当たりがずれる。
- ID の描き先は元の大きさで描いてあるので、逆算の前に軸を裏返せばよい。

### 10.4 不透明度と当たり判定

- `Visual.opacity` は WUC の `SetOpacity` へ写る。`SurfaceAlpha` の当たりは不透明度を見ない。`Bounds` の当たり（文字の層の slot）は自分の `Visual` の不透明度を掛ける。
- 結果: 不透明度は絵の描画面と文字の層の slot の親に書く。子の当たり判定の読み方は変わらない。透明度 0 と 0 の倍率のクリック透過は、子の `HitTest` を `none()` にして作る（表示の入切とは別の旗）。

### 10.5 倍率の通り道

- 描く倍率は `derive_scale` → `apply_show` → `logical_arrangement` の `LayoutScale` と、`scaled_extent` の窓の大きさの 2 本。当たりは `hit_region_client` の `unscale_coord`。比べの関所は `refresh_scale` と `frame_step` で、倍率 `k` だけを比べている。
- `ScaleRatio` を使う本番のファイルは 31（5 クレート）。符号・0・横縦別を `ScaleRatio` に入れると全部に及ぶ。タグの倍率を別の型にして 4 か所（描く・大きさ・逆算・文字）と比べの関所で掛ける形なら、`areka-emo-present` と `scope_scale` の中で閉じる。
- 窓の大きさが変わったときの位置は `resize_window_to` が吸い付きごとに決める（下の辺なら下の辺の中央を保つ）。お座りの窓もこの道で座り直す。SSP の測り（8 章・下の辺が動かず横はほぼ中央）と合う。

### 10.6 フレームの相と移動

- 相の順は 5 DPI → 6 表示倍率 → 7 作業領域 → … → 10 バルーンの見え方（`UserBreak` を畳む）→ … → 15 位置の指令 → 16 面のずれ → 17・18 連鎖 → … → 22 倍率の知らせ。15 の直後に新しい相を置けば、同じフレームの連鎖と知らせが後に続く。
- `move_hold` は合図の時刻を持たず、放した時に当てる。「一度も表示を頼まれていない窓」は、合図を運んだトークが終わってから放す。区切りで待つトークは終わらないので、区切りを解く責めを持つ合図にはこの決まりが当てはまらない（設計で「合図の終わりの時刻」で放す形にした）。
- ドラッグは `Input` の段で `WindowDragging` が付き、同じフレームの `frame_system` から見える。
- 瞬時の `\![move]` の書き込み（経路 `MoveCue`）は `DpiSyncHold` で預からない。

## 11. 設計の決め（9 章の 10 項の結論）

9 章の各項は design.md の「設計の段で決めた事項」の表に決めと理由を書いた。要点だけを並べる。

1. dola の runtime は席ごとに 1 つ（`RuntimeWiring` の `TimedWindows`）。変数の名前はスコープごとに決まった 5 つ。
2. 待つ長さの読み手は `areka-sakura` の `timed::timed_directive_of` 1 つで、compile と受け口が呼ぶ。
3. 倍率の途中は毎フレーム窓の大きさをそろえる（遊ぶ人の倍率と同じ道）。重さは実機で測る。
4. 変化の始まりは合図の `fire_time`。預かりから放した合図も同じ。
5. `apply_move_directive` を `resolve_move_destination` と `land_move` に分ける。瞬時の働きと記録は変えない。
6. 時間つきの倍率の間は、`TimedWindows` が目標ごとに始まりの前の値を持ち、相 22 は表だけ書き、終わったフレームに 1 回送る。
7. 負の倍率は wintf の `LayoutScale` に負の値を入れ、wintf が外接枠をそろえて描画面の中で裏返す。
8. DPI の違う画面へまたぐ移動は、行き先を変えず、着いた後に大きさか画面の構成が変わっていれば 1 回沿わせ直す。`DpiSyncHold` の間は書かない。
9. 起点の置き直しで、走っている変化の時刻は動かさない。
10. 旧い位置の形に `--` を混ぜたときの新しい記録は足さない（今の `MalformedArg` のまま）。

### 11.1 選ばなかった形

| 形 | 採らなかった理由 |
|---|---|
| キャラクターの窓ごとの `DolaAnimator` と `tick_dola_animators_in_world` | 全部の animator を 1 フレームに 1 回刻む関数は、席ごとに相を回す `frame_system` と順が合わない。頼みを全部の席で集める段を足す必要があり、席の中で閉じない |
| `ScaleRatio` に符号・0・横縦別を入れる | 31 ファイルに及び、`Eq`・`Hash`・表の詰め方・`unscale_coord` の約束が崩れる |
| 倍率の途中は WUC の変換で絵だけ拡げる | 窓より大きく描けず、拡げる向きで絵が切れる。お座りの途中の座り直し（11.2）も起きない |
| WUC の変換で裏返す | 読み戻しの α が裏返らず、クリックの当たりがずれる |
| 同期の `\![move]` の知らせを `\![notify]` の道（`ScriptRaise`）で送る | 済んだことを返す口が無く、続きを再開する時点が分からない |
| 区切りを使わず、知らせの処理の長さを見込んで時刻を進める | 知らせの処理の長さは先に分からない。見込むと続きが早すぎるか遅すぎる |

## 12. 合成の結果（一般化・取り入れ・簡素化）

- 一般化: 位置・倍率・透明度の 3 つは「スコープごとの値を、時間をかけて終わりの値へ変える」同じ仕事なので、dola の変数 1 つ＝値 1 つにそろえ、始める・止める・終わりへ飛ばす・刻むを `TimedCore` の 1 か所に置いた。違うのは「値を窓へ書く先」だけで、`TimedMove` と `TimedLook` に分けた。
- 取り入れ: 補間と速さの形は dola（`start_direct`・`CssEasing`）、行き先とお座りは `areka-placement`、窓の大きさと位置の決まりは表示倍率の道（`rescale_windows`）、知らせの送り先は kanade の今の道をそのまま使う。新しく作るのは時間の読み手・区切り・タグの倍率の型だけ。
- 簡素化: `check_script` に引数の単位の判定を足さない（要件 13.2 のとおり表に登記するだけ）。旧い位置の形の新しい記録も足さない。タグの倍率は表示層の目標に写しを持つだけで、配置の計算（`ShownShellScale`）には入れない（Open Questions 2）。

## 13. 設計の議論の決め（2026-12-19）

- 設計の検証は条件つきの GO だった。重大な指摘は 3 つ。
  1. 自動の昇格の道（`RoundContext.scale = scale_x()`）が横縦別と符号を落とす。
  2. `move_hold` が預かったまま捨てる道で、同期の移動の区切りが解けない。
  3. 倍率の途中の重さを最後にしか測らない。
- 2 は直し方が 1 つに決まるので、区切りを解く責めを `ReleaseToken` 1 枚に持たせる形で直した。1 と 3 と、設計の生成で残った 9 つの問いは、開発者が推奨案で一括承認した。決めの中身は design.md の「設計の議論で決めたこと」の節。
- 1 は昇格の道に横・縦・符号を通す。昇格を止める形を採らないのは、裏返したシェルでまばたきのたびに親の描画面を描き直すためと、`element-transform-draw` が同じ道に部品ごとの行列を通すため。

## 14. 実装の最初の測り（2026-12-19・倍率の途中の重さと SSP の 6 点）

### 14.1 倍率を毎フレーム変えたときの重さ

- 仕掛け: 表示倍率の相（`display_scaling_phase_with`）で、遊ぶ人の倍率の知らせと同じ `ScalingChange::Shell` を毎フレーム足した。倍率は 2 秒で 100% → 200% → 100% を繰り返す。窓は `rescale_windows(…, PlacementRoute::DisplayScaleChange)` の今の道で毎フレーム大きさを変える。環境変数で点く一時の仕掛けで、コミットしていない。
- 走り: release のビルド、ゴースト emo2、600 秒（有界の自動終了で終わった）。記録の水準は `info,areka_emo_present::presenter::timing=debug,wintf::tick=debug`。

| 測った物 | 値 |
|---|---|
| `perf(apply_show)` の `t_total_us`（90,446 行） | p50 0.25 ms・p95 0.71 ms・p99 1.0 ms・最大 94.7 ms |
| 1 秒あたりのフレームの数 | 59.8（60 Hz を保った） |
| 1 フレームの所要の平均 | 8.7 ms（最初の 30 秒を除くと 8.5 ms） |
| 内訳（1 フレームの平均） | Update 7.1 ms（倍率の相・`rescale_windows`・記録）、RenderSurface 0.6 ms、PreRenderSurface 0.6 ms、ほかは各 0.1 ms 以下 |
| 1 秒ごとの窓の中で一番重いフレーム | p50 18.9 ms・p95 129 ms・最大 642 ms。592 窓のうち 347 窓で 16.6 ms を越えた |
| UI スレッドの CPU | 1 秒あたり p50 531 ms（1 コアの約 53%） |
| 記録 | 倍率の変化の行 33,282 件・誤り 0 件 |

- 重く見える側に寄る要因が測った時間に入っている。
  - 毎フレーム 1 行の `display_scaling_changed` の記録。
  - `[visibility-guard]` の警告 25,443 件（NearestFallback 21,150 件と HiddenAfterClampX 4,293 件）。200% の窓が画面の端からはみ出すたびに出た。
  - 同じマシンで走っていたほかの cargo の仕事。
- 仕掛けを入れない走りは取っていない。一番重いフレームのうち、仕掛けの分がどれだけかは分からない。
- 決め: **毎フレーム窓の大きさを変える形で作る**（設計の議論で決めたこと 2 のとおり）。平均 8.5 ms・60 Hz・描く仕事の p99 1 ms で目安に収まる。Performance の代わりの形は使わない。
- 残る危うさ: 一番重いフレームが 16.6 ms を越える窓が多い。タスク 8.2 の実機の測り（100% → 200%・1 秒）で、同じ値を記録して確かめ直す。

### 14.2 SSP で測った 6 点（SSP 2.9.46・ゴースト「えも？？」）

SHIORI に届くイベントを見るため、走りの間だけ、SSP の emo2 の `ghost\master\scripts\pasta\shiori\event\boot.lua` に記録だけをする鎖のハンドラ（`REG:register`・何も返さない）を足した。記録は `profile\pasta\logs\pasta.log` から読んだ。

| 点 | 台本と測り方 | 結果 |
|---|---|---|
| 1 透明度 0 のクリック | `\![set,alpha,0]`・`\![set,alpha,1]`・`\![set,alpha,100]` のそれぞれで、シェルの絵のある点を `WindowFromPoint` で引いた | 0 ではその点が下の窓（explorer）に当たり、クリックは素通りする。1% と 100% では SSP の窓に当たる。設計の議論で決めたこと 11（0.5% 未満で当たりを切る）と合う |
| 2 バルーンへの掛かり方 | `\![set,alpha,30]` で話させて画面を撮った。`\![set,scaling,200]` でバルーンの矩形を読んだ | 透明度はシェルだけに掛かり、バルーンは不透明のまま。タグの倍率もバルーンに掛からず、400×224 のまま。「バルーンも連携する」側の設定は画面の操作が要るので測っていない |
| 3 作者の座標 | 100% と 200% で、シェルの左上からバルーンまでのずれを比べた。200% で `\![move,--X=100,--Y=0,--base=me]` を送った | ずれはどちらも (-134,-129) で変わらない。移動は 200% でも 100 px。どちらにも倍率を掛けない。設計の議論で決めたこと 4 と合う |
| 4 `--wait` の待ち | 指令の前後に記録用のイベントを `\![raise]` で置き、時刻の差を読んだ | `\![set,alpha,30,--time=3000,--wait]` は 3.00 秒待つ。位置の形 `\![set,alpha,30,3000,--wait]` も 3.00 秒。`--wait` が無いと 0 秒。`\![set,scaling,150,--time=2000,--wait]` は 2.00 秒。要件 5.3 と合う |
| 5 `OnShellScaling` の回数 | `\![set,scaling,200,--time=2000]`・`\![set,scaling,150]`・`--wait` つきの時間つきの倍率を送った | **0 回**。時間つきでも瞬時でも、タグで倍率を変えたときは送られなかった（記録用のハンドラは、試しに送ったイベントでは記録した） |
| 6 `\![moveasync,cancel]` | `\t` なしで同期の `\![move,--X=800,--Y=0,--time=4000,--base=me]` を送り、約 1 秒後に別の台本で `\![moveasync,cancel]` を送った。比べとして、同じ移動に `\0C\e` だけを割り込ませた | cancel で移動は約 70 px の所で止まった。比べの割り込みでは止まらず、800 px 動ききった。**`\![moveasync,cancel]` は `\![move]` も止める**。`\t` つきの同期の移動の間は、ほかの台本を受け付けない（「not in receivable state」） |

#### 設計と違った点と開発者の裁定（2026-12-19）

- 5 の点が要件と設計と違う。SSP 2.9.46 は、タグで倍率を変えたときに `OnShellScaling` を送らなかった。時間なしの `\![set,scaling,150]` でも、時間つきでも 0 回だった。
- 違いに当たるのは次の 4 つ。
  - 要件 8.3: 時間なしの `\![set,scaling]` で倍率が変わったら `OnShellScaling` を 1 回送る。
  - 要件 8.4: 時間つきの変化が終わったら `OnShellScaling` を 1 回だけ送る。
  - 要件 8.7: 「バルーンも連携する」の設定が入っているとき、`OnBalloonScaling` を `OnShellScaling` と同じ決まりで送る。この設定での SSP の送り方は測っていない（設定に画面の操作が要るため）が、同じ決まりに従うので、8.3・8.4 と一緒に決まる。
  - 設計の段で決めた事項 6: 時間つきの倍率の間は知らせを止め、終わりに 1 回送る。
- 2026-12-19、開発者は SSP に合わせると裁定した。`\![set,scaling]` で倍率を変えたとき（時間なし・時間つき・`--wait` つき）は、`OnShellScaling` も `OnBalloonScaling` も送らない。遊ぶ人が表示倍率を変えたときは、今の道で今どおり送る。
- 根拠は 3 つ。SSP 2.9.46 は 5 の点のとおりタグの変化で送らない。ukadoc は「シェル倍率が変更された際に発生」としか書かない。タグを書いたゴーストは変化を知っており、送ると SSP 向けのゴーストが思わぬ反応をする。
- これに合わせて要件 8.3・8.4・8.7、設計の段で決めた事項 6、設計の議論で決めたこと 10 を直した。タグの倍率の変化の途中に遊ぶ人が表示倍率を変えたときは、そのフレームで今どおり送る。References は今と同じ「DPI の倍率 × 遊ぶ人の倍率」の値で、タグの倍率を含まない（`currentghost.scope(ID).scaling` はタグの倍率を含む）。知らせの比べがタグの倍率を見ないので、時間つきの倍率の間の知らせの保留は要らなくなった。

#### 測りに伴ったこと

- 最初は記録の行を `boot.lua` の `return REG` の後ろに足したので、ゴーストの SHIORI の読み込みが一度失敗した。`return REG` の前に置き直し、`\![reload,shiori]` で読み直した。
- `boot.lua` は前のものを控えてから書き換え、SSP が終わった後に戻した。SHA-256 は前後とも `E81C95EEAC809589E4CB7B5393D20109653BF851F1E75A3A7E52AAF0B2E40FEF` で一致した。控えは消した。
- 計算機の操作の道具の許可が時間切れで得られなかった。そのため、`\t` と `\x` で止まったゴーストを進めるクリックだけは SendInput で 1 回送った。送る前に、その点が SSP の窓であることを `WindowFromPoint` で確かめた。
- SSP は起動時に「窓際のぱすたさんDEBUG」を出したので、`\![change,ghost]` で「えも？？」へ替えた。次に SSP を起こすと「えも？？」が出る。透明度と倍率は 100 に戻してから終えた。
- 起こした SSP は自分が起こした 1 つだけで、`\-` で終わらせた。プロセスが残っていないことも確かめた。同じウェーブの共有のメモに、使った時間と後始末を書いた。

## 15. 着地の前の実機の測り（2026-12-20・時間つきの倍率の重さと 4 つの指令の確かめ）

### 15.1 測り方

- ビルド: `65647821d` の release のビルド。14.1 の仕掛けは入れていない。
- 走り: ゴースト emo2 の areka を 1 つ起こし、MCP の HTTP（`/api/mcp/v1`）で台本を送った。道具は `target\wtd-measure\run82.ps1`、集計は `summarize82.py`。画面の DPI の倍率は 200%。記録の水準は 14.1 と同じ水準に `kanade=trace` を足した。
- 段: 起動の後に 40 秒置き、次の 2 つを同じプロセスで続けて測った。
  - 比べ（150 秒）: 台本を送らない。
  - 倍率（300 秒）: `\0\![set,scaling,200,--time=1000]\e` と `\0\![set,scaling,100,--time=1000]\e` を 2 秒ごとに交互に 150 回送った。断られた送りは 0 回。
- 倍率の段に入っている物:
  - emo2 自身のトーク（`OnSecondChange` から 6 回）。
  - `[visibility-guard]` の警告 4,499 件。200% の窓が画面の端からはみ出すたびに出た。
- 走りは誤り 0 件で、`\-` で終わった（終了コード 0）。

### 15.2 重さ（14.1 との比べ）

| 測った物 | 比べ（倍率なし・150 秒） | 時間つきの倍率（300 秒） | 14.1（毎フレームの仕掛け） |
|---|---|---|---|
| `perf(apply_show)` の `t_total_us` | 99 行・p50 0.03 ms・p95 0.57 ms・p99 0.92 ms・最大 0.92 ms | 12,781 行・p50 0.47 ms・p95 0.97 ms・p99 1.4 ms・最大 223 ms | p50 0.25 ms・p95 0.71 ms・p99 1.0 ms・最大 94.7 ms |
| 1 秒あたりのフレームの数 | 5.1（待機） | 45.7（変化の合間は待機に戻る） | 59.8 |
| 1 フレームの所要の平均 | 0.83 ms | 4.0 ms | 8.5 ms |
| 内訳（1 フレームの平均） | Update 0.37 ms | Update 2.0 ms・PreRenderSurface 1.1 ms・RenderSurface 0.45 ms | Update 7.1 ms・RenderSurface 0.6 ms・PreRenderSurface 0.6 ms |
| 1 秒ごとの窓の中で一番重いフレーム | p50 0.66 ms・p95 3.5 ms・最大 5.5 ms。149 窓のうち 0 窓で 16.6 ms を越えた | p50 14.6 ms・p95 61 ms・最大 226 ms。298 窓のうち 136 窓で 16.6 ms を越えた | p50 18.9 ms・p95 129 ms・最大 642 ms。592 窓のうち 347 窓 |
| UI スレッドの CPU（1 秒あたり） | p50 1.6% | p50 20%・p95 41% | p50 53% |
| `timed_look_started`／`timed_look_finished` | 0／0 | 300／300 | — |

- 14.1 に残した危うさへの答え: 倍率を変えない走りでは、16.6 ms を越えるフレームは 1 つも無かった。一番重いフレームの山は、倍率を変える間だけに出る。
- 収まった物: 1 フレームの平均 4.0 ms と、描く仕事の p99 1.4 ms は目安の 16.6 ms に収まる。どちらも 14.1 の仕掛けより軽い。
- 残る危うさ: 倍率を変える間、1 秒ごとの窓の 298 のうち 136 で、16.6 ms を越えるフレームがあった（p95 61 ms・最大 226 ms）。この走りはタスク 5.7 の前の版で、1 フレームの目安を越えた。この時間には、emo2 自身のトーク 6 回と `[visibility-guard]` の警告 4,499 件の記録も入っている。
- この走りだけでは、毎フレーム窓の大きさを変える形を保つか、Performance の代わりの形にするかを決められなかった。原因を 15.4 で切り分け、開発者が決めた。

### 15.3 4 つの指令の確かめ

送った台本は次の 1 本。

```
\0\![move,--X=200,--Y=0,--base=global,--time=1000,--event=OnDone]a\![moveasync,--X=900,--Y=0,--base=global,--time=3000,--event=OnMoved]\_w[1000]\![moveasync,cancel]\![set,scaling,-100,100,--time=1000,--wait]b\![set,alpha,30,--time=1000,--wait]c\e
```

`currentghost.scope(0).scaling` は DPI の倍率を含むので、タグの倍率 100% は `200,200` と読める。

| 指令 | 記録と読んだ値 |
|---|---|
| `\![move,…,--time=1000,--event=OnDone]` | `timed_move_started`（1400 → 400）から 1 秒後に `move_applied`。`OnDone` を NOTIFY で送った。Reference は `["OnDone","0","complete","400","610","0","0","1000"]` |
| `\![moveasync,…,--time=3000,--event=OnMoved]` と 1 秒後の `\![moveasync,cancel]` | `timed_move_started`（400 → 1800）の後、途中で止まった。`OnMoved` を GET で送った。Reference は `["OnMoved","0","canceled","867","610","933","0","1000"]` |
| `\![set,scaling,-100,100,--time=1000,--wait]`（裏返し） | X と Y の `timed_look_started`／`timed_look_finished` が約 1 秒で揃った。終わった後の `scaling` は `-200,200` |
| `\![set,alpha,30,--time=1000,--wait]` | Alpha の `timed_look_started`（100 → 30）と、約 1 秒後の `timed_look_finished`（`alpha=30.0`） |
| `\![set,scaling,250,--time=500,--wait]`（続けて送った） | 途中で `tag_scale_capped` の WARN を 1 回記録した（求めた 135.2／200.8、描いた 135.2／200.0）。終わった後の `scaling` は `400,400` で、合計の上限 400% で描いた |
| 戻し `\![set,alpha,100]\![set,scaling,100]` | `scaling` は `200,200` に戻った |

- この走りの間、`OnShellScaling` と `OnBalloonScaling` は 1 回も送らなかった。14.2 の裁定のとおり。
- 倍率を変える間のシェルの原点の動きは、SSP で別に測った（16 章）。

### 15.4 倍率の途中の重いフレームの原因の切り分け（2026-12-20）

15.2 で 16.6 ms を越えたフレームが、窓の大きさを毎フレーム変えること自体から来るのか、記録やほかの雑音から来るのかを分けた。

- ビルド: `3f2c216e5` の release のビルド。この版では、タグの倍率がシェル原点を留める。シェルの見え方の守りと連なりの解き直しも通らない。
- ゴースト: emo2 の写しで、`pasta.toml` のおしゃべりの間隔を 3600 秒にした。元の検体は変えていない。走りの間、`OnSecondChange` のトークは 0 回だった。
- 窓の置き場: 各走りの初めに `\0\![move,--X=1200,--Y=200,--base=global]\e` で作業領域の内側へ動かした。
- 道具: `target\wtd-measure\run83.ps1`、集計は `summarize83.py`。areka を 2 回、続けて起こした。
  - A（記録は最小。`warn,wintf::tick=debug`＝1 秒に 1 行）:
    - 時間つきの倍率を 180 秒。100% ↔ 200%・1 秒の変化を 2 秒ごとに 90 回送った。
    - 続けて比べの透明度を 90 秒。30% ↔ 100%・1 秒の変化を 2 秒ごとに 45 回送った。窓の大きさを変えない比べ。
  - B（15 章と同じ記録の水準）: 時間つきの倍率を 180 秒。A と同じ送り方。
- 送りは全部受け付けられた。どちらの走りも `\-` で終わった（終了コード 0）。

| 段 | 16.6 ms を越えたフレームのある 1 秒の窓 | 1 秒ごとの一番重いフレーム（p50／p95／最大） | 1 フレームの平均 | 1 秒あたりのフレーム | UI スレッドの CPU の p50 |
|---|---|---|---|---|---|
| A 倍率（記録は最小） | 180 のうち 1 | 3.0 ms／6.2 ms／28.8 ms | 0.82 ms | 63.8 | 11% |
| A 透明度（大きさを変えない比べ） | 89 のうち 0 | 0.43 ms／0.65 ms／1.5 ms | 0.24 ms | 64.4 | 1.6% |
| B 倍率（15 章の記録の水準） | 179 のうち 0 | 2.6 ms／4.9 ms／10.5 ms | 1.2 ms | 65.2 | 14% |
| 15.2 の倍率（5.7 の前） | 298 のうち 136 | 14.6 ms／61 ms／226 ms | 4.0 ms | 45.7 | 20% |

- B の `perf(apply_show)` の `t_total_us`: p50 0.22 ms・p95 0.35 ms・p99 0.47 ms・最大 2.8 ms。15.2 は p99 1.4 ms・最大 223 ms。
- 結論: 今の版では、窓の大きさを毎フレーム変えても、15 章の水準で記録しても、フレームはほぼ目安を越えない（越えたのは A の 1 つの窓の 28.8 ms の 1 フレームだけで、B は 179 のうち 0）。大きさを変える分の重さは、透明度だけの比べより大きい（一番重いフレームの p50 で約 3 ms と 0.4 ms）。それでも目安の 16.6 ms より十分に小さい。記録の水準を上げても重くならなかった。
- 分けられない点: 15.2 の重いフレームが消えた理由は、タスク 5.7 の変更（シェル原点を留め、見え方の守りと連なりの解き直しを通らない）と、走りの雑音（同じマシンのほかの仕事・画面の端に近い窓）の両方にありうる。この走りでは、どちらがどれだけ効いたかを分けられない。
- シェル原点: どちらの走りでも、倍率を変える前と 100% へ戻した後で `currentghost.scope(0).rect` は `2400,610,3164,1704` のままだった。
- 決め（2026-12-20・開発者の裁定）: 窓の大きさを変えること自体が原因でなければ今の形を保つ、という裁定に従い、**毎フレーム窓の大きさを変える形を保つ**。Performance の代わりの形は作らない。

#### 残る事項

- 倍率を変える間、`[visibility-guard] route=BalloonFollow NearestFallback` の警告が 1 秒に約 30 件出る（A で 5,386 件、B で 5,455 件、透明度の比べでは 0 件）。シェルに付いて動くバルーンが、作業領域（2880×1704）の上へはみ出す位置に置かれるときに出る（例: 求めた位置 y=-381）。タスク 5.7 で見え方の守りを通らなくしたのはシェルだけで、バルーンは含まない。この警告で重いフレームは出ていない。直すかどうかは決めていない。

## 16. タグの倍率を変える間のシェル原点（SSP 2.9.46・2026-12-20）

### 16.1 測り方

- SSP 2.9.46 とゴースト emo2 で、`\![set,scaling,…]` を送り、送る前と後に `currentghost.scope(0).x`・`.y`（基準点の画面の座標）と窓の矩形を読んだ。座標はどれも SSP の画面の座標。
- 窓は 2 つの形で測った。下の辺に吸着した窓と、`\![set,alignmenttodesktop,free]` で浮かせた窓。
- 時間なしの倍率は 200・100・`200,50`・`-100,100` を順に送った。時間つきは 100 → 200 と 200 → 100 を送った。

### 16.2 結果

| 場面 | 窓の矩形と基準点 |
|---|---|
| 下に吸着・始まり | 矩形 -2158,1248,-1776,1795。基準点 -1967,1795 |
| 下に吸着・時間つきの走りの後、時間なしの 200 | 矩形 -2328,701,-1564,1795。基準点 -1946,1795 |
| 下に吸着・時間つきの走り | 100 → 200 で基準点の x が +21、200 → 100 で -22 ずれた |
| 浮いた窓・始まり | 基準点 -1280,1100 |
| 浮いた窓・時間つきの 100 → 200 | 基準点 -1259,1117（x が +21・y が +17 ずれた） |
| 浮いた窓・時間なしの 200,50 | 基準点 -1280,1099（丸めの 1 px） |

- 時間なしの倍率（200・100・`200,50`・`-100,100`）では、下に吸着した窓でも浮いた窓でも、基準点は画素まで変わらなかった（`200,50` の丸めの 1 px を除く）。基準点はいつも、倍率を掛けた矩形の下の辺の中央にある。
- 時間つきの倍率では、基準点が約 20 px ずれた。1 フレームごとに位置を切り捨てて求め直すためとみられる。
- `\![move,--X=0,--Y=0,--base=me]` は、100% でも 200% でも、窓が今ある位置に着いた（動かない）。

### 16.3 ukadoc に書いてあること

- `currentghost.scope(ID).x`・`.y` は基準点の画面の座標で、「基準点は通常サーフェス中央下」。
- `point.basepos.x`・`.y` の既定は、サーフェスの横の中央と下の辺。
- 倍率を変える間にどの点を留めるかは書いていない。

### 16.4 測っていない点

- `point.basepos` を宣言したシェル。
- 負の倍率で基準位置を窓の中で左右に写すかどうか。

### 16.5 決め

- タグの倍率で窓の大きさが変わったとき、窓の揃え方（下・上・左・右の吸着、浮いた窓）によらず、シェル原点を画面の同じ点に留める。時間の有無は問わない。
- 時間つきの途中も、毎フレーム原点から左上を求める（原点 − 新しい大きさの基準位置）。SSP の約 20 px のずれは写さない。
- 横の倍率が負の間は、基準位置の横を `幅 − x` に写し、裏返った絵の足元を原点の上に保つ。縦は写さない。どちらも SSP では測っていない。
- お座りの窓は座る点が位置を決める（要件 11.2）。遊ぶ人の倍率・DPI の変わりは今の揃え方の決まりのまま。
- この決めの前の areka は、タグの倍率を遊ぶ人の倍率と同じ道（`rescale_windows` → `resize_window_to`）で当てていた。下に吸着した窓だけが下の辺の中央を保ち、浮いた窓とお座りの窓は左上を、上・左・右の吸着はその辺を保っていた。
