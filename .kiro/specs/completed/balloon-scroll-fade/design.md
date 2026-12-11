# Design Document: balloon-scroll-fade

## Overview

**Purpose**: 自動の送りで押し出される行（縦書きなら列）を、消える前に決めた長さをかけて薄れさせる演出を、バルーンの作者に届ける。既定は今と同じ「いきなり消える」で、バルーンのキー `text_scroll_out`（`descript.txt` か `surfaces.txt` の `balloon.*`ブレス）を書いたときだけ効く。

**Users**: バルーンの作者はキーを 1 行書く。本来の使い手は、2 列ほどの小さな箱を持つシェル内バルーンの作者である。読み手は何もしない。

**Impact**: 文字の層（`areka-emo-text`）で、押し出された行の節をその場で消さずに「薄れている途中の行」として送りの節の子の先頭へ移し、押し出しの直前の位置に据えて、節の不透明度（`Visual::opacity`）だけを毎フレーム下げ、薄れ切ったフレームで消す。行の中身は記録し直さない。薄れている途中のあいだだけ文字の層のフレームを起こし、終われば待機の門を今と同じく閉じる。スクロールの規則（どの行が見えるか・送りの位置）は変えない。

この文書で使う語（`requirements.md` の語に足す分）:

- **行の節**: 送りの節の子で、1 行の命令の列を持つ wintf の節（`viewbox_draw_nodes.rs` の `LineNodes` が持つ）。
- **描く行の集まり**: そのフレームで送りの位置だけずらした行の範囲が文字の描画面と交わる行（`collect_lines` の答え）。字のインクの縁だけが覗く行も入る。
- **薄れの台帳**: 薄れている途中の行の節と、その押し出しの時刻（字の序数）・薄れの長さ・押し出しの直前の送りの位置を持つ入れ物（`ScrollFades`）。`LineNodes` が持つ。
- **送りの段**: 1 フレームのあいだに新しく現れた字を、現れる時刻の同じ字の塊に分けたときの 1 つの塊と、その塊が現れた直後の送りの位置（整数の物理ピクセル）の組（`PushStep`）。
- **押し出しの許し**: そのフレームの送りの前進が台詞の進みによるもので、押し出された行を薄れさせてよいことを示す、結線層から行の節の同期へ渡す値（`PushPermit`）。

### Goals

- 押し出された行を、押し出しの直前の位置に、押し出しの瞬間の姿のまま、見える窓の行の後ろ（奥）へ残し、文字の領域の内側だけに描く。
- 不透明度を「今のフレームの時刻 − 押し出しの時刻」と薄れの長さだけの純関数で決め、押し出しを起こした字が現れるフレームから効かせる（1 フレーム遅らせない）。押し出しの時刻は描くフレームの間合いに依らない。
- 薄れの間は行の中身を記録し直さない（節の不透明度だけを変える）。
- 既定（キーなし・`none`・長さ 0）では、画素・起こす時刻・行を記録する回数・節の足し消しを今と 1 つも変えない。
- 手動の送り・`\c`・台詞の切り替え・閉じ・隠し・箱の登録の外れのどれでも、薄れている途中の行が残らず、そのためにフレームを起こさない。

### Non-Goals

- 自動の改ページ、スクロールの規則の変更、送りの補間、押し出し以外の消え方のフェード（`\c`・台詞の切り替え・閉じ）。
- 押し出された行の絵の描き直し（現れるフェードの続き・ホバーの帯の出入り）。押し出しの瞬間の絵で凍らせる（要件 3.4・4.7・8.3）。
- 台本の指示での切り替え（`\![…]` を足さない）、緩急の付いた薄れ方。
- 手動の送り・矢印・ホイールの規則、送りの位置の丸め（`bottom-row-text-clip` の申し送り）。
- wintf の昇格の規則の変更（下の「wintf の自動の昇格」）。

## Boundary Commitments

### This Spec Owns

- バルーンのキー `text_scroll_out` の生文字列の転記（`BalloonModel` の欄）と、文字の層での解釈（`ResolvedBalloonText::scroll_out`）。
- 押し出しの許しの判定（台詞の進みによる送りの前進か）と、送りの段の表（押し出しを起こした字の序数を、フレームの間合いに依らずに決める材料）の組み立て。
- 薄れの台帳: 押し出された行の節の引き取り・送りの節の子の先頭への並べ替え・押し出しの直前の位置への据え直し・不透明度の書き込み・期限・消去・手動の送り・置き直し・同じ番号の行が描く集まりへ戻ったときの放し。
- 押し出された行の不透明度の純関数。
- 起こしの口（`gate_time`）の「薄れている途中の行がある」の条件（台帳を直に読む）と、描画面の取っ手の不変の読み口 `TextSurface::lines`。
- `doc/COMPAT_ARCHITECTURE.md` §8 の `text_scroll_out` の行。

### Out of Boundary

- 見える窓の決め方（`LayoutEngine::visible_window_scaled`・`slide_ink_inside`）、送りの位置の量子化（`ScrollPlanner`）、行の集まりの判定（`collect_lines`）。読むだけで変えない。
- 手動の送りの状態機械（`PlaceScroll` の `step`・`wheel`・`observe_visible`・`window_for`）と矢印の出る条件。読み口を 1 つ足すだけ。
- 字が現れるフェード（`text-reveal-fade`）の規則・絵の覚え・焼き分け。押し出された行がそれを含んでいても、節の命令の列をそのまま凍らせるだけ。
- 行の記録（`sync_lines`・`record_line_with`・`bake_tile`）、提示の門の鍵（`PlaceFrame`）、文字の相の起こし（`run_text_phase`）。
- 箱の当たり・見えている箱の一覧・バルーンを出す判断・選択肢の当たりの写し・トークの終わりと時間切れ。コードを変えず、変わらないことをテストで固定する。
- wintf（`crates/wintf`）。節の不透明度・自動の昇格・範囲だけの描き直し・読み戻しは今のまま使う。

### Allowed Dependencies

- 依存の向き（強制）: `areka-parsers` → `areka-emo-text`。`areka-runtime` 以上は変えない。逆向きの import は足さない。
- `areka-emo-text` の中: 純粋層（`scroll_fade.rs`）は windows 系のクレートと `wintf::com` に触れない。薄れの台帳（`viewbox_draw_scroll_fade.rs`）は純粋層の型と `wintf::ecs` の部品（`Visual`・`Arrangement`・`DrawRangeIndependent`）と `bevy_ecs` だけを使う。行の節の同期（`viewbox_draw_nodes.rs`）は台帳を持ち、台帳は同期を import しない。結線層（`actor_scroll_fade.rs`）は純粋層・`LineNodes` の口・配置（`arrange_lines`・`visible_window_scaled`）・`ScrollPlanner::resolve_position` を呼ぶ。純粋層と台帳から結線層を import しない。
- 再使用する既存の口: `reveal_fade::parse_reveal`・`RevealMode`・`DEFAULT_FADE`（文法と既定の長さを共有する。`reveal_fade.rs` は変えない）、`RevealSchedule::times`、`TextSurface::lines_mut`、`ViewboxExecutor::scroll_state`、`block_axis_vector`。
- `Cargo.toml`・`Cargo.lock` は変えない。依存のクレートは足さない。

### Revalidation Triggers

- wintf の自動の昇格の規則（`promotion.rs`・`promotion_shape.rs`）か、節の更新の数え方（`world_visual.rs` の `updated`）を変える spec: 薄れている途中の行の節が「後に描く中身と重なれば上がらない・上がっても画素と切り抜きが節のときと同じ」前提と、画素の檻（`tests/scroll_fade_pixels_test.rs` の上がる見本）を確かめ直す。
- `LineNodes` の子の並べ方（`insert_child` の位置の数え方）か、送りの節の下に行の節のほかの節を置く spec: 薄れている途中の行が子の先頭に並ぶ前提を確かめ直す。
- 見える窓・送りの位置の決め方（`visible_window_scaled`・`ScrollPlanner::resolve_position`）を変える spec（送りの補間・`bottom-row-text-clip` の丸めの直しを含む）: 送りの段の表が「字の数 → 送りの位置」の純関数である前提を確かめ直す。送りを補間で動かすなら、押し出しの直前の位置の定義をその spec が決める。
- `RevealMode`・`parse_reveal`・`DEFAULT_FADE` を変えるとき: `text_scroll_out` の文法と既定も一緒に変わる（§8 の行も直す）。
- `talk-fast-forward`: 進める働きで字がまとめて現れても、この spec の押し出しの規則（送りの段の表）がそのまま効く。進めた後に置き直しで時刻が動いても、薄れの時刻は序数から引き直す。
- `emo-text-color-glyph-reuse`: 行の命令の列が参照する字形の絵の寿命を変えるなら、凍らせた命令の列が参照を持ち続ける前提を確かめ直す。

## Architecture

### Existing Architecture Analysis

- 1 フレームは、フレームの全体の門（`actor_frame_whole.rs`・`PlaceFrame.fade` に起こしの口 `gate_time` の答えが載る）→ 場所ごとの提示（`actor_present.rs`・配置の覚え `FrameMemo`）→ 見える数の観測と見える窓（`PlaceScroll::observe_visible` → `window_for`）→ 描き手（`ViewboxExecutor::render_styled_in`）→ 行の集まりと鍵（`collect_lines`）→ 鍵の変わった行だけ記録 → 行の節の同期（`LineNodes::sync`）と進む。
- `LineNodes::sync` は、描く行の集まりに無い番号の節をその場で `despawn` し、新しい行の節を「番号の昇順の位置」（`self.nodes.range(..index).count()`）で送りの節の子に挿す。送りの節は描画面の持ち主（差し込み口か箱の窓の子）の唯一の子で、`Arrangement.offset` に送りの位置のベクトル（整数の物理ピクセル）を持つ。
- 文字の描画面の寸は `ceil(validrect × k)` で、送った後の位置の押し出された行は面の外にある。面に残して見せられるのは押し出しの直前の位置だけである。
- 描き手（`ActorRender`）は拡大率・装置・合成の色空間・差し込み口の替わりで丸ごと捨てられ、`TextSurface::release`（差し込み口の区画は送りの節の部分木ごと・箱は持ち主の部分木ごと）が節を片付ける。
- 起こしの口は `gate_time`（`actor_fade.rs`）1 か所で、`wants_next_frame` と門の鍵が同じ関数から決まる。`gate_time` が `Some(frame_now)` のあいだ門は毎フレーム開き、`None` に戻ったフレームに 1 回提示して閉じる。
- 節の不透明度は、1 未満なら wintf が `PushOpacity` の D2D の層で描く。`Visual` の変化は節の版を上げ、差の範囲だけが描き直される（行の命令の列は再生されるだけで、文字の層は記録しない）。
- `ResolvedBalloonText` の作り手は `actor_decoration.rs` の `resolve_with_background` 1 か所で、箱も同じ関数を通る（`actor_box.rs` が箱の定義の `def.model` で呼ぶ。箱の定義は `balloon::parse_str` で読まれる）。

### 描き方の決め

描き方の骨は要件 3.4・4.7・8.3・10.3 が決めている: 押し出された行の節を残し、節の不透明度だけを変え、押し出しの瞬間の絵で凍らせる。この節で決めるのは、節の置き場・押し出しの時刻の求め方・起こしの口への載せ方・wintf の自動の昇格の扱いの 4 つである。

**置き場: 送りの節の子のまま、子の先頭へ並べ替え、押し出しの直前の位置へ据え直す。**

- 押し出された行の節を送りの節から外さず、`insert_child(薄れている行の数, 節)` で子の先頭の側（前に押し出された行の後ろ・描く行の節のすべての前）へ並べ替える。描く順は子の順なので、薄れている途中の行は見える窓の行のどれよりも先に（奥に）描かれる（要件 3.2）。字のインクの縁が覗く行が押し出された行より小さい番号で残っていても、先頭へ並べるので奥の順は崩れない。
- 節の `Arrangement.offset` に「押し出しの直前の送りの位置のベクトル − 今の送りの位置のベクトル」を書く。送りの節が次の押し出しで動いたフレームに書き直す（整数の物理ピクセルなので画素の位置はずれない）。
- 描画面の持ち主の部分木の形（送りの節 1 つ・その子が行の節）は変えないので、`TextSurface::release` と箱の持ち主の片付けがそのまま薄れている行も消す（要件 7.4）。描画面で切られるので文字の領域の外へは出ない（要件 3.3）。
- 新しい行の節を挿す位置は「薄れている行の数 ＋ 番号の昇順の位置」にする。薄れている行が無ければ今と同じ値である。
- 引き取った節から `DrawRangeIndependent` の印を外す。不透明度の層の中の範囲に依らない宣言の描き直しは確かめられていない組み合わせで、印を外しても不透明度の変化はその節の範囲全体を描き直すので手間は変わらない。

**押し出しの時刻: 送りの段の表で、押し出しを起こした字の塊を求める。**

- 押し出しを起こすのは見える字である（改行は到着では行を送らず、次の見える字の直前に実体化する）。そのフレームで新しく現れた字（序数 `前の見える数 .. 今の見える数`）を、現れる時刻の同じ塊に分ける。
- 塊が 1 つ（字が 1 つ、または同じ時刻にまとめて現れた字）なら、押し出しの時刻はその塊の時刻で、押し出しの直前の位置は前のフレームの送りの位置である。配置のやり直しは要らない（ふつうの台詞はいつもこの道）。
- 塊が 2 つ以上なら、塊 g までの字で配置し直したときの送りの位置（`arrange_lines` に塊の時刻を渡し、見える窓 `visible_window_scaled` と `ScrollPlanner::resolve_position` で求める）を「塊 g の位置」とし、送りの位置が変わる塊の境を二分探索で求めて送りの段として並べる。自動の送りでは字を足しても送りの位置は戻らないので、「前の段の位置から変わる最初の塊」を前の段の次の塊から最後の塊までの間で二分探索し、見つけた塊から次の境を同じく探す。最後の塊の位置はそのフレームの見える窓から引き、同じフレームの中で求めた塊の位置は覚えて使い回す。
- 配置のやり直しの回数は「送りの位置が変わる境の数 × log2(塊の数)」で上限が付く（境の数は 1 フレームで送られた行の数を超えない）。探索の中で送りの位置が戻る塊を見たとき（文節の置き直しで送りが戻る珍しい場面）は、そのフレームだけ塊を 1 つずつ配置し直す道へ落とす。
- 押し出された行ごとに、「行の範囲を送りの段の位置だけずらすと面と交わらなくなる最初の段」を押し出しを起こした段とする。押し出しの時刻はその段の塊の時刻、押し出しの直前の位置はその 1 つ前の段の位置（最初の段なら前のフレームの送りの位置）である（要件 3.1・4.1・4.5）。
- 台帳には押し出しの時刻そのものでなく、その塊の先頭の字の序数を持ち、毎フレーム `RevealSchedule::times` から時刻を引き直す（要件 4.6）。

採らなかった形は「押し出しのフレームで最後に現れた字の時刻」（1 フレームに時刻の違う字が複数現れたときだけ、押し出しの時刻がフレームの間合いで最大 1 フレームずれる＝要件の「押し出しの直前」の定義に反する）と「フレームの時刻」（置き直しに追従しない＝要件 4.6 に反する）である。配置のやり直しの手間は、押し出しの起きたフレームに時刻の違う字の塊が 2 つ以上現れたときだけ掛かり、上の上限に収まる（Performance の節）。

**起こしの口: `gate_time` が薄れの台帳を直に読む。**

- 薄れの台帳は `LineNodes`（`TextSurface` の中）が持つ。`surface.rs` に不変の読み口 `fn lines(&self) -> &LineNodes` を 1 つ足し、`gate_time` が `render.surface.lines().is_fading()` を直に読む。同じ事実の写しを描き手に置かない（持ち主は台帳 1 つ）。
- 消去の要求が立っている間（`ViewboxExecutor::clear_requested()`）は台帳を数えない。消去のフレームは消した回数の変化で必ず提示され、その提示の `drop_all` で台帳が空になるので、消去の後にそのためのフレームを起こさない（要件 7.2）。
- 台帳に行がある間、`gate_time` は `Some(frame_now)` を返し、門は毎フレーム開く（要件 10.1）。期限の来た行はその提示の中で消され、台帳が空になる。次の起こしの判断は偽になり（ほかに時間で変わる見た目が無ければ）、門は閉じる（要件 10.2）。隠れている・描き手の無い場所は今の `gate_time` の前置きの判定で数えない（要件 10.4）。現れるフェードと OR なので、両方が終わるまで起こし続ける（要件 10.5）。
- `actor_frame_whole.rs`・`run_text_phase` は変えない。

**wintf の自動の昇格: wintf の形の見分けに任せ、構造で禁じる手当ては先に置かない。戻るフレームまで画素の檻で固定し、檻が組めないか赤なら実装の中で構造の手当てへ切り替える。**

コードの読みで確かめた事実:

1. 不透明度だけの更新も更新に数える。`fill_world_visuals` は `Visual` の変化（`opacity` を含む）で節の版を上げ、`updated` を真にする。薄れている途中の行の節は毎フレーム更新されるので、60Hz では 8 回目の更新（約 117〜133ms）から昇格の候補になる（`PROMOTE_COUNT=8`・`PROMOTE_WINDOW=1000ms`）。
2. 候補が上がるのは `check_shape` が通るときだけである。同じ描画面の中で後に描く中身（見える窓の行の節）と範囲が重なれば `LaterContentOverlap`、範囲が描画面か祖先の矩形の切り抜きに収まらなければ `OutOfBounds` で見送る。薄れている行は押し出しの直前の位置に居て、そこへ送りで繰り上がった行が重なるので、ふつうは上がらない。上がった後も毎回形を見直し、後の行が重なれば同じ回に戻す。
3. 上がったときも画素と切り抜きは保たれる。自動の持ち主の置き場は WUC の不透明度 1.0 で、自分の不透明度は自分の描画面の中で同じ `PushOpacity` の層として描く。範囲は親の描画面と切り抜きで切った矩形なので、文字の領域の外へは出ない。後に描く中身と重ならないときだけ上がるので、奥に描く順も変わらない。読み戻し（`enqueue_surface_read`）は上がった子孫の入れ物を重ねて写すので、画素の檻から見える。
4. 上がる場面は、薄れている行の範囲に繰り上がった行が重ならないとき（空の行が繰り上がった・行の丈が大きく違う）で、昇格の用意（描画面と WUC の Visual を作る）の後、薄れ切るまでの短い間だけ使われる。
5. 範囲の収まりは、描く範囲ににじみの余白（`ceil(2×拡大)` px）を足した矩形で見る（`promotion_shape.rs` の `fits`）。描画面は文字の領域の寸なので、行の頭が文字の領域の頭に接するふつうの行は余白が面の外へ出て `OutOfBounds` で上がらない。上がるのは、`\_l` で行の中の向きへずらした行のように、どの辺も余白より内側に在る行だけである。
6. 上がったまま期限が来た行は、節の実体ごと消える。消えた実体は走査の列に現れず、読み戻しは生きている子孫だけを重ね、親の描く列は上がった時点でその行を除いて描き直してあるので、期限のフレームの面は持ち主の入れ物そのもの（その行の無い面）になる。消えた実体には `demote_unseen` が相を戻さず、`[surface_promotion] demoted` の記録も出ない。

手当て: 薄れている行を子の先頭に置く（後に描く中身と重なる形を保つ）ことで、ふつうの場面では上がらない。上がる場面の画素は wintf の約束で節のときと同じで、画素の檻に「上がる見本」を入れて固定する。上がっている薄れている行へ後の中身が重なって節へ戻るフレーム（字のある行が繰り上がって重なる・空の行の位置に字が現れる）も、画素の檻で奥の順に従うことを固定する。

切り替えの条件: 画素の檻 20 が組めない、または赤のときは、実装の中で構造で禁じる手当て（薄れている行をまとめの節 `VisualGroup` の下に置き、祖先の層で `AncestorLayer` にして上げない）へ切り替える。切り替えは開発者の裁定を待たない。そのときは送りの節の下の形（送りの節の子は行の節とまとめの節）と `release` の部分木の消しを確かめ直し、薄れの間ずっと中間の層を 1 枚足す手間を Performance の節に書き足す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Parsers[areka-parsers]
        Model[BalloonModel text_scroll_out raw]
    end
    subgraph EmoPure[areka-emo-text pure layer]
        Key[scroll_fade resolve and opacity and push cause]
    end
    subgraph EmoWiring[areka-emo-text wiring layer]
        Resolve[ResolvedBalloonText scroll_out]
        Prepare[actor_scroll_fade permit and steps]
        Gate[actor_fade gate_time]
        Surface[surface lines read]
        Present[actor_present]
        Scroll[scroll_marker is_manual]
    end
    subgraph EmoNodes[areka-emo-text node layer]
        Nodes[viewbox_draw_nodes LineNodes]
        Ledger[viewbox_draw_scroll_fade ScrollFades]
        Exec[viewbox_draw ViewboxExecutor]
    end
    Wintf[wintf draw tree]

    Model --> Resolve
    Key --> Resolve
    Present --> Prepare
    Scroll --> Prepare
    Resolve --> Prepare
    Exec --> Prepare
    Key --> Prepare
    Prepare --> Nodes
    Nodes --> Ledger
    Key --> Ledger
    Ledger --> Wintf
    Nodes --> Wintf
    Nodes --> Surface
    Surface --> Gate
```

**Architecture Integration**:

- Selected pattern: 今の「提示 → 描き手 → 行の節の同期」の流れに、結線層が組んだ 1 フレームの入力（`ScrollOutFrame`）を `LineNodes` へ先に渡し、同期の中で使う形。描き手（`viewbox_draw_record.rs` の `sync_lines`）と描画面の取っ手（`surface.rs`）は変えない（`TextSurface::lines_mut` が既に在る）。
- Domain/feature boundaries: 「押し出しとして扱うか・どの字が起こしたか」は結線層（配置と手動の送りの状態を読めるのはここだけ）、「節をどう残し・置き・薄れさせ・消すか」は薄れの台帳（節の木を触るのは同期の側だけ）、「不透明度と押し出しの段の選び方の計算」は純粋層、「いつ起こすか」は起こしの口 1 か所。
- Existing patterns preserved: parser は転記だけ・解釈は文字の層／定義ごとの値は `ResolvedBalloonText` に載せる（箱も同じ道）／時間で変わる見た目は起こしの口に条件を足す／時刻は丸めない・注入した `frame_now` だけを読む／既存の関数の引数を変えず、既存のテストを書き換えない。
- New components rationale: `actor_present.rs`（938 行）・`actor.rs`（886 行）に本体を置けないので、層ごとに 1 ファイルずつ足す（3 ファイルと各々のテスト）。
- Steering compliance: GPU（D2D）で描く・失敗は `error!`＋`Err`・ログ無しの失敗経路を作らない・外のクレートはそのまま使う・1 フレーム遅らせる解を取らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 描画の木 | wintf（今の版・ソースは変えない） | 節の不透明度（`Visual::set_opacity`）・位置（`Arrangement.offset`）・差の範囲だけの描き直し | 自動の昇格は wintf の形の見分けに任せる |
| 節の木 | bevy_ecs 0.20.1（今の版） | `insert_child` で既にある子を並べ替える（`insert_related` は同じ親の子なら `place` で位置だけ動かす） | 新しい API は使わない |
| 時刻 | dola の `TimePoint`・`TimeSpan` | 押し出しの時刻と不透明度の計算 | 緩急は使わない |
| 配置 | 今の `LayoutEngine::layout_styled`（`arrange_lines` 経由）・`visible_window_scaled` | 送りの段の表を作るときの配置のやり直し | 塊が 2 つ以上の押し出しのフレームだけ |

## File Structure Plan

### Directory Structure

```
crates/areka-emo-text/src/
├── scroll_fade.rs                              # 新（純粋層）: キーの解釈 resolve_scroll_out・不透明度の純関数・送りの段と押し出しの許しと 1 フレームの入力の型・押し出しを起こした段の選び方
├── scroll_fade_tests.rs                        # 新: 上のテスト
├── actor_scroll_fade.rs                        # 新（結線層・actor_present の子）: 前のフレームの覚え・押し出しの許しの判定・送りの段の表の組み立て・LineNodes への入力
├── actor_scroll_fade_tests.rs                  # 新: 上のテスト（許し・段・門・起こし・消去・手動・数と当たりが変わらないこと）
├── viewbox_draw_scroll_fade.rs                 # 新（節の層・viewbox_draw の子）: 薄れの台帳 ScrollFades（引き取り・並べ替え・据え直し・不透明度・期限・全部の放し・戻った行の放し）
├── viewbox_draw_scroll_fade_tests.rs           # 新: 台帳のテスト（GPU の要らない World で節の部品だけを見る）
└── viewbox_draw_nodes_scroll_fade_tests.rs     # 新: LineNodes::sync と台帳の合わせのテスト（命令の列を使う＝GPU の台）
crates/areka-emo-text/tests/
├── scroll_fade_pixels/mod.rs                   # 新: 実 GPU の画素の檻の台（text_scroll_out の値を入れた普通のバルーンと箱・拡大率・書字方向の組）
└── scroll_fade_pixels_test.rs                  # 新: 実 GPU の画素の檻（要件 9）。1,000 行に近づく前に見本の組ごとの兄弟のファイルへ分ける
crates/areka-parsers/src/balloon/
└── parse_scroll_out_tests.rs                   # 新: キーの転記のテスト（parse.rs から接続する）
```

### Modified Files

- `crates/areka-parsers/src/balloon/model.rs` — 欄 `text_scroll_out_raw: Option<String>`・ビルダ `with_text_scroll_out_raw`・読み口 `text_scroll_out_raw()`（`text_reveal_raw` と同じ形。`BalloonModel::new` の引数は変えない）。
- `crates/areka-parsers/src/balloon/parse.rs` — `get_raw(merged, "text_scroll_out")` を `with_text_scroll_out_raw` で重ねる 2 行と、テストの接続宣言（`#[cfg(test)] #[path = "parse_scroll_out_tests.rs"] mod scroll_out_tests;`）。
- `crates/areka-emo-text/src/lib.rs` — `pub(crate) mod scroll_fade;` の宣言。層の検査の 2 つの一覧へ新しいソースとテストのファイルを全部載せる（windows 系のクレートと `wintf::com` に触れないファイルは `PURE_SOURCES`、触れるファイルは `SOURCES_OUTSIDE_THE_PURE_SCAN`。見込みは `scroll_fade.rs`・`scroll_fade_tests.rs`・`actor_scroll_fade.rs`・`actor_scroll_fade_tests.rs`・`viewbox_draw_scroll_fade.rs`・`viewbox_draw_scroll_fade_tests.rs` が前者、`viewbox_draw_nodes_scroll_fade_tests.rs` が後者）。`PURE_SOURCES` の母数の数（今 102）を載せた数だけ増やす。この一覧と数の行は、ソースファイルを足す spec が必ず直す台帳で、要件 1.4 の「書き換えない」の外に置く。
- `crates/areka-emo-text/src/actor.rs` — `ResolvedBalloonText` に欄 `scroll_out: RevealMode`（文書の 1 行と合わせて 2 行）。`ActorRender` と `apply_cue` は変えない。
- `crates/areka-emo-text/src/actor_decoration.rs` — `resolve_with_background` の構造体の値に `scroll_out: scroll_fade::resolve_scroll_out(model)` の 1 行（`ResolvedBalloonText` の作り手はここ 1 か所）。
- `crates/areka-emo-text/src/actor_present.rs` — 子の宣言（`#[path = "actor_scroll_fade.rs"] mod scroll_fade;`）と、`present_actor` の中の 3 つの呼び出し（覚えを取り出す前の前のフレームの覚え・`observe_visible` の前の手動の真偽・`window_for` の後の入力の組み立て）。`prepare` の呼び出しは整形で 1 引数 1 行になるので、合わせて 20 行ほど（938 → 960 行前後・1,000 行に収まる）。
- `crates/areka-emo-text/src/actor_fade.rs` — `gate_time` の答えを「現れるフェードがある、または（消去の要求が立っておらず）薄れの台帳に行がある」にする数行。
- `crates/areka-emo-text/src/surface.rs` — `TextSurface` に不変の読み口 `pub(crate) fn lines(&self) -> &LineNodes` の 1 関数（`lines_mut` の隣）。
- `crates/areka-emo-text/src/viewbox_draw.rs` — 子の宣言（`viewbox_draw_scroll_fade.rs`・テスト 2 つ）と、消去の要求の読み口 `clear_requested()`（`planner.clear_pending()` を返す 1 関数）。既にある `clear_pending()` は行の覚えを忘れる印（`forget_lines`）も含むので使わない。台帳を消すのは台本の消去だけで、記録の失敗で覚えを忘れたフレームでは消さない。
- `crates/areka-emo-text/src/viewbox_draw_nodes.rs` — `LineNodes` に欄 `fades: ScrollFades`・`pending: Option<ScrollOutFrame>`、節ごとの最後の範囲（`nodes` の値に `PxRect`）、口 `set_scroll_out`・`retime_fades`・`is_fading`。`sync` の中で、入力があるときだけ台帳の手順（全部の放し → 期限 → 押し出された行の引き取り → 戻った行の放し → 据え直し）を通し、新しい行の節を挿す位置に薄れている行の数を足す。`sync` の引数と `SyncOutcome` の欄は変えない（台帳が消した節は `despawned` に数える）。
- `crates/areka-emo-text/src/viewbox_diff.rs` — `PxRect::meets` を `pub(crate)` にする（押し出しを起こした段の選び方が使う）。
- `crates/areka-emo-text/src/scroll_marker.rs` — `PlaceScroll::is_manual(&self) -> bool`（手動の位置が在るか）の 1 関数。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に `text_scroll_out` の 1 行。

`.kiro/steering/structure.md` の `areka-emo-text` の主要ファイルの節へ新しい 3 ファイルを足すのは、完了の段（`/kiro-complete` の文書の同期）で行う。

brief の触るファイルの一覧に無く、この設計で触るのは `crates/areka-emo-text/src/actor_decoration.rs`（1 行・`ResolvedBalloonText` の唯一の作り手で、欄を足すかぎり避けられない）・`crates/areka-emo-text/src/scroll_marker.rs`（手動の位置の読み口 1 関数）・`crates/areka-emo-text/src/surface.rs`（台帳の不変の読み口 1 関数）の 3 つである。ウェーブ C40 のほかの spec はどれも触らない。一覧にあって触らないのは `actor_frame_whole.rs`（起こしの口が `gate_time` の中で閉じる）・`actor_scroll.rs`（手動の送りの始まりは提示が `is_manual` で読む）・`layout.rs`（読むだけ）である。`viewbox_draw_record.rs`・`viewbox_draw_render.rs`・`reveal_fade.rs`・`state.rs`・wintf・`Cargo.toml`・`Cargo.lock` は変えない。

## System Flows

### 1 フレーム（押し出しが起きたとき）

```mermaid
sequenceDiagram
    participant Gate as frame whole gate
    participant Present as present_actor
    participant Prep as actor_scroll_fade
    participant Exec as ViewboxExecutor
    participant Nodes as LineNodes
    participant Ledger as ScrollFades
    participant Tree as wintf draw tree

    Gate->>Present: key differs so present
    Present->>Prep: previous memo facts and manual flag
    Present->>Present: observe_visible then window_for
    Present->>Prep: build input from window and schedule
    Prep->>Prep: permit check and push steps
    Prep->>Nodes: retime_fades and set_scroll_out
    Present->>Exec: render_styled_in
    Exec->>Nodes: sync with specs and scroll offset
    Nodes->>Ledger: drop all or expire
    Nodes->>Ledger: adopt pushed nodes with cause step
    Ledger->>Tree: move to front and set offset and opacity
    Nodes->>Tree: record and insert new lines behind fades
    Gate->>Nodes: next frame gate reads is_fading via surface lines
```

- 押し出しの許しは「場所の押し出しの薄れが有効か台帳に行が残っている」「前のフレームの覚えが在り、配置の入力（`ResolvedBalloonText`）と消した回数が同じ」「見える字の数が増えた」「提示の始めに手動の位置が無い」「そのフレームの送りの位置（見える窓から引いた値）が前のフレームの確定した位置と違う」をすべて満たすときだけ出す。拡大率の替わりは描き手ごと作り直すので前の覚えが無く、許しは出ない（要件 5.3）。手動の位置が在ったフレーム（手動を捨てて自動へ戻るフレームを含む）は許しを出さない（要件 5.1・5.2・6.2）。文節の置き直し（`budoux-reveal-reflow`）は入力が同じで字が増えるので許す（要件 5.4）。
- 同じフレームの中で、押し出された行は引き取ったその場でそのフレームの時刻の不透明度を書かれ、送りの節は新しい位置へ動く。押し出された行が描かれないフレームは挟まらない（要件 4.4）。
- `LineNodes::sync` に入力が無いフレーム（押し出しの薄れが無効で台帳も空の場所・テストの台）は、今の `sync` と同じ手順で、新しい行の節を挿す位置も今と同じ値になる（要件 1.1〜1.3）。

### 薄れている行の一生

```mermaid
stateDiagram-v2
    [*] --> Drawn: 行の節を作る
    Drawn --> Despawned: 許しの無いフレームで描く集まりから外れる
    Drawn --> Fading: 許しのあるフレームで先頭の側へ外れる
    Fading --> Fading: 毎フレーム不透明度と位置を書く
    Fading --> Despawned: 薄れの長さが経つ
    Fading --> Despawned: 消去の要求
    Fading --> Despawned: 手動の送り
    Fading --> Despawned: 配置の入力の替わり（置き直し）
    Fading --> Despawned: 同じ番号の行が描く集まりへ戻る
    Fading --> Released: 描画面ごと片付く
    Drawn --> Released: 描画面ごと片付く
    Despawned --> [*]
    Released --> [*]
```

- 「先頭の側へ外れる」は、描く行の集まりから外れ、かつ番号がそのフレームの見える窓の先頭の行より小さいこと。見える窓より前でもインクの縁が覗いて描く集まりに残る行は `Drawn` のままで、描く集まりから外れたフレームに `Fading` へ移る（要件 3.11）。
- 一度も描く集まりに入らなかった行は節を持たないので `Fading` にならない（要件 3.6）。
- `Released` は `TextSurface::release` か箱の持ち主の片付け（描き手を捨てる・箱の登録の外れ・描画範囲の潰れ・装置や色空間や差し込み口の替わり）で、送りの節の部分木ごと消える（要件 7.4）。
- 隠れている場所は提示されないので、台帳の行は次の提示（また見えたフレーム・消去・片付け）まで節のまま残り、描かれない。また見えたフレームの提示は、wintf が描く前に期限の来た行を消す（要件 7.3・7.5）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 指定なしは押し出しのフレームで消す | scroll_fade・actor_scroll_fade | `resolve_scroll_out` が `Instant`・入力を作らない | 1 フレーム |
| 1.2 | 無効なら今と同じ画素 | LineNodes | 入力が無い `sync` は今の手順・挿す位置も同じ | 1 フレーム |
| 1.3 | 無効なら今と同じ起こしと記録の回数 | gate_time・LineNodes | 台帳が空・記録の閉包は今のまま | — |
| 1.4 | 既存のテストを書き換えない | 全部 | 既存の関数の引数と `SyncOutcome` の欄を変えない・`lib.rs` の一覧と数の行だけ直す | — |
| 2.1 | `fade` は 150ms | scroll_fade | `resolve_scroll_out` が `parse_reveal` と `DEFAULT_FADE` を使う | — |
| 2.2 | `fade,ミリ秒` | scroll_fade | `parse_reveal` | — |
| 2.3 | `none` | scroll_fade | `parse_reveal` が `Instant` | — |
| 2.4 | `balloon.*`ブレスにも書ける | BalloonModel・ResolvedBalloonText | 箱の定義も `parse_str` と `resolve_with_background` を通る | — |
| 2.5 | 定義ごとの値 | ResolvedBalloonText | 欄 `scroll_out`（場所ごと） | — |
| 2.6 | 押し出しの時刻の定義の長さで固定 | actor_scroll_fade・ScrollFades | `PushPermit.length` を引き取りのときに台帳の行へ写す | 行の一生 |
| 2.7 | 読めない値は警告して無効 | scroll_fade | `resolve_scroll_out` の `warn!`（値と理由） | — |
| 2.8 | 長さ 0 は無効と同じ | scroll_fade | `parse_reveal` が 0 を `Instant` に正規化 | — |
| 2.9 | 上限なし | scroll_fade | 長さは `u32` のミリ秒をそのまま `TimeSpan` へ | — |
| 2.10 | 小文字の完全一致 | scroll_fade | `parse_reveal` | — |
| 2.11 | 台本の指示で切り替えない | （足さない） | `\![…]` の腕も受け取り手の表の行も足さない | — |
| 3.1 | 直前の位置に残して薄れさせて消す | ScrollFades・push_cause | 引き取り・`offset = 直前 − 今`・不透明度・期限で消す | 1 フレーム・行の一生 |
| 3.2 | 奥に描く | ScrollFades・LineNodes | 子の先頭へ並べ替え・新しい行は薄れている行の後ろへ挿す | 1 フレーム |
| 3.3 | 文字の領域の内側だけ | ScrollFades | 送りの節の子のまま（描画面で切られる） | — |
| 3.4 | 押し出しの瞬間の姿のまま | ScrollFades | 節の命令の列を記録し直さない・節の不透明度だけ書く | 行の一生 |
| 3.5 | 1 回で複数の行 | LineNodes・push_cause | 外れた行を全部引き取り、同じ段なら同じ時刻 | 1 フレーム |
| 3.6 | 一度も窓に入らない行は薄れない | LineNodes | 節を持たない行は引き取りようがない | 行の一生 |
| 3.7 | 前の薄れを続けて別に薄れる・上限なし | ScrollFades | 台帳の行ごとに序数と長さを持つ・数を制限しない | 行の一生 |
| 3.8 | 横書きと縦書き | ScrollFades・push_cause | `block_axis_vector` でずらしを書字方向へ写す | — |
| 3.9 | 普通のバルーンと箱 | LineNodes | 箱も同じ `LineNodes` | — |
| 3.10 | 送りの規則を変えない | （変えない） | 見える窓・送りの位置は読むだけ | — |
| 3.11 | 縁の覗く行は描かれなくなってから薄れる | LineNodes | 引き取るのは描く集まりから外れた行だけ | 行の一生 |
| 4.1 | 時刻と長さだけから | scroll_fade | `scroll_out_opacity` | — |
| 4.2 | 線形・1 から 0 | scroll_fade | `scroll_out_opacity` | — |
| 4.3 | 経ったら描かない | ScrollFades | 期限で `despawn` | 行の一生 |
| 4.4 | 押し出しのフレームから効く | actor_scroll_fade・LineNodes | 同じ提示の中で許し → 引き取り → 不透明度 | 1 フレーム |
| 4.5 | 模擬時刻で同じ答え | 全部 | 時刻は注入の `frame_now` と `times` だけ・送りの段は配置の純関数 | — |
| 4.6 | 置き直しに追従 | ScrollFades・actor_scroll_fade | 台帳は序数を持ち、毎フレーム `retime_fades` で時刻を引き直す | — |
| 4.7 | 現れる途中の字は凍る | ScrollFades | 命令の列を凍らせる（字の絵は命令の列が参照で持つ） | — |
| 5.1 | 手動の送りでは薄れない | actor_scroll_fade | 手動の位置が在れば許しを出さない | 1 フレーム |
| 5.2 | 自動へ戻るときは薄れない | actor_scroll_fade | 提示の始めに手動なら許しを出さない | 1 フレーム |
| 5.3 | 置き直しでは薄れない | actor_scroll_fade | 入力が違う・覚えが無い・消した回数が違う・送りが動かないなら許さない | 1 フレーム |
| 5.4 | 文節の置き直しによる送りは薄れる | actor_scroll_fade | 入力が同じで字が増えれば許す | 1 フレーム |
| 6.1 | 手動の送りが始まったら全部消す | actor_scroll_fade・ScrollFades | `drop_all`（手動の位置が在るフレーム） | 行の一生 |
| 6.2 | 手動の間は薄れない | actor_scroll_fade | 許しを出さない | — |
| 6.3 | 矢印とホイールは同じ | （変えない） | `PlaceScroll`・`marker_visibility` を変えない | — |
| 7.1 | `\c` で消す | ScrollFades・actor_scroll_fade | 消去の要求が立つフレームで `drop_all` | 行の一生 |
| 7.2 | 台詞の切り替えで消し、起こさない | gate_time・actor_scroll_fade | 消去の要求の間は台帳を数えない・消去の提示で `drop_all` | — |
| 7.3 | 閉じ・隠しで起こさない | gate_time | 見えない場所は数えない・次の提示で期限を見る | 行の一生 |
| 7.4 | 箱の登録の外れで消える | （変えない） | `discard` → `release` が部分木ごと消す | 行の一生 |
| 7.5 | 必ず放す | ScrollFades | 期限・消去・手動・置き直し・片付けの全部の道で `despawn`・隠れている間は描かず起こさず次の提示で期限を見る・台帳が空なら容量も放す | 行の一生 |
| 7.6 | 置き直しで消す | actor_scroll_fade・ScrollFades | 配置の入力か消した回数が前のフレームと違えば `drop_all` | 行の一生 |
| 8.1 | 数と箱の当たりと見えている字の数 | （変えない） | 配置と確定した送りの位置から作る 3 か所は節の木を読まない | — |
| 8.2 | 押し出された行は押せない | （変えない） | 選択肢の当たりの写しは配置の行から作る | — |
| 8.3 | 押し出しの後はホバーを描かない | ScrollFades | 命令の列を記録し直さない | — |
| 8.4 | トークの終わりと時間切れを変えない | （変えない） | 状態を足さない | — |
| 9.1 | 押し出しの瞬間に跳ねない | ScrollFades | 同じ命令の列を直前の位置へ・押し出しの時刻の不透明度はほぼ 1 | 1 フレーム |
| 9.2 | 重ならない所はバイトで一致 | ScrollFades | 薄れている行は自分の範囲にしか描かない | — |
| 9.3 | 薄れ切ったら一致 | ScrollFades | 期限で `despawn`・範囲が描き直される | 行の一生 |
| 9.4 | 実 GPU の画素の檻 | scroll_fade_pixels_test | — | — |
| 10.1 | 薄れの間は毎フレーム起こす | gate_time・TextSurface::lines | `Some(frame_now)` | 1 フレーム |
| 10.2 | 消したフレームの後に閉じる | gate_time・TextSurface::lines | 期限の提示で台帳が空になる | 行の一生 |
| 10.3 | 不透明度だけのフレームは記録しない | ScrollFades | 台帳の行は鍵を持たない・見える行の鍵は変わらない | — |
| 10.4 | 描かれない場所は起こさない | gate_time | 今の前置きの判定（見えない・描き手が無い） | — |
| 10.5 | 両方が終わるまで起こす | gate_time | 現れるフェードと OR | — |
| 11.1 | §8 の登記 | doc | `doc/COMPAT_ARCHITECTURE.md` | — |
| 11.2 | 決定論テスト | Testing Strategy | — | — |
| 11.3 | 較正 | Testing Strategy | — | — |
| 11.4 | 依存を足さない | File Structure Plan | — | — |
| 11.5 | 1,000 行 | File Structure Plan | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| scroll_fade（`scroll_fade.rs`） | emo-text 純粋層 | キーの解釈・不透明度・送りの段の型・押し出しを起こした段の選び方 | 1.1, 2.1–2.3, 2.7–2.10, 3.1, 3.5, 3.8, 4.1, 4.2, 4.5 | `parse_reveal` (P0)・`PxRect` (P0) | Service |
| ScrollFades（`viewbox_draw_scroll_fade.rs`） | emo-text 節の層 | 薄れの台帳と節の操作 | 2.6, 3.1–3.4, 3.7, 3.8, 4.3, 4.6, 4.7, 6.1, 7.1, 7.5, 8.3, 9.1–9.3, 10.3 | wintf の `Visual`・`Arrangement` (P0) | Service, State |
| LineNodes の足し（`viewbox_draw_nodes.rs`） | emo-text 節の層 | 同期の中で台帳を通す・挿す位置 | 1.2, 1.3, 3.2, 3.5, 3.6, 3.9, 3.11, 4.4 | ScrollFades (P0) | Service |
| actor_scroll_fade（`actor_scroll_fade.rs`） | emo-text 結線層 | 押し出しの許し・送りの段の表・入力・置き直しの消し | 2.6, 4.4, 4.6, 5.1–5.4, 6.1, 6.2, 7.1, 7.6 | `arrange_lines` (P0)・`PlaceScroll::is_manual` (P0)・`ViewboxExecutor::scroll_state`・`clear_requested` (P0) | Service |
| 起こしの口の足し（`actor_fade.rs`） | emo-text 結線層 | 台帳を門と起こしに数える | 1.3, 7.2, 7.3, 10.1, 10.2, 10.4, 10.5 | `TextSurface::lines`・`LineNodes::is_fading`・`clear_requested` (P0) | Service |
| ResolvedBalloonText の欄（`actor.rs`・`actor_decoration.rs`） | emo-text 結線層 | 定義ごとの値 | 2.4, 2.5 | scroll_fade (P0) | State |
| BalloonModel の `text_scroll_out`（parsers） | parsers | 生文字列の転記 | 2.1–2.4 | — | State |
| 手動の位置の読み口（`scroll_marker.rs`） | emo-text 純粋層 | 手動の位置が在るか | 5.1, 5.2, 6.1, 6.2 | — | Service |

### emo-text 純粋層

#### scroll_fade（`scroll_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | `text_scroll_out` の解釈、押し出された行の不透明度、送りの段と押し出しの許しと 1 フレームの入力の型、押し出しを起こした段の選び方 |
| Requirements | 1.1, 2.1, 2.2, 2.3, 2.7, 2.8, 2.9, 2.10, 3.1, 3.5, 3.8, 4.1, 4.2, 4.5 |

**Responsibilities & Constraints**

- 値の型は `RevealMode` をそのまま使う（`Instant`＝薄れさせない・`Fade(長さ)`＝薄れさせる）。文法は `parse_reveal` に任せ、`,` で分けた生文字列を渡す。`fade` だけなら `DEFAULT_FADE`（150ms）、0 は `Instant` に正規化される。
- `resolve_scroll_out` は、キーが無ければ記録なしで `Instant`、読めなければ値と理由（`RevealParseError`）を含む `warn!` を残して `Instant`。記録の文は `text_reveal` と別の文にする（どのキーの誤りかを読み手が分かる）。
- 不透明度は `1 − (frame_now − pushed_at) ÷ length` を `f64` で計算して `f32` に落とす。経過が負なら 1、経過が長さ以上なら `None`（描かない）。時刻は丸めない。
- 押し出しを起こした段の選び方は、行の範囲（送りを含まない区画の座標）を段の送りの位置だけずらして面と交わらなくなる最初の段を返す。どの段でも交わるなら `None`（呼び手は引き取らずに消す）。

**Dependencies**

- Inbound: ResolvedBalloonText・actor_scroll_fade・ScrollFades・LineNodes (P0)
- Outbound: `reveal_fade::{parse_reveal, RevealMode}` (P0)・`viewbox::{PxRect, block_axis_vector}` (P0)・`BalloonModel::text_scroll_out_raw` (P0)
- External: dola の `TimePoint`・`TimeSpan` (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// バルーンのキーの名前。
pub(crate) const SCROLL_OUT_KEY: &str = "text_scroll_out";

/// バルーンのキー `text_scroll_out` の生文字列（`fade,300` など）を読む。読めなければ警告して `Instant`。
pub(crate) fn resolve_scroll_out(model: &BalloonModel) -> RevealMode;

/// 押し出された行の不透明度。`None` は薄れ切った（描かない）。
pub(crate) fn scroll_out_opacity(
    frame_now: TimePoint,
    pushed_at: TimePoint,
    length: TimeSpan,
) -> Option<f32>;

/// 1 フレームに現れた字の、現れる時刻の同じ塊 1 つと、その塊が現れた直後の送りの位置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PushStep {
    /// 塊の先頭の字の序数（時刻は毎フレーム `RevealSchedule::times` から引き直す）。
    pub ordinal: usize,
    /// 塊の現れる時刻（引き取りのフレームの不透明度に使う）。
    pub at: TimePoint,
    /// 塊が現れた直後の送りの位置（整数の物理ピクセル・ブロック軸のスカラ）。
    pub committed: i32,
}

/// 押し出された行を薄れさせてよいフレームの材料。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PushPermit {
    /// このフレームの見える窓の先頭の行（これより小さい番号の外れた行だけを引き取る）。
    pub first_visible_line: usize,
    /// 前のフレームの確定した送りの位置。
    pub before: i32,
    /// 送りの位置が変わった段だけを、現れる時刻の昇順に並べたもの（空にならない）。
    pub steps: Vec<PushStep>,
    /// 押し出しの時刻のその場所の薄れの長さ（0 より大きい）。
    pub length: TimeSpan,
}

/// 行の節の同期へ渡す 1 フレームの入力（その場所の押し出しの薄れが有効か、台帳に行が残っているときだけ作る）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ScrollOutFrame {
    pub frame_now: TimePoint,
    pub mode: WritingMode,
    /// 文字の描画面の物理寸。
    pub size: (u32, u32),
    /// 台帳の行を全部そのフレームで消す（消去の要求・手動の位置）。
    pub drop_all: bool,
    pub push: Option<PushPermit>,
}

/// 範囲 `range` の行を押し出した段の添字と、その直前の送りの位置。どの段でも面と交わるなら `None`。
pub(crate) fn push_cause(
    range: PxRect,
    mode: WritingMode,
    size: (u32, u32),
    permit: &PushPermit,
) -> Option<(usize, i32)>;
```

- Preconditions: `PushPermit.steps` は空でなく、`at` と `ordinal` の昇順。`length` は 0 より大きい。
- Postconditions: `scroll_out_opacity` は `pushed_at` で `Some(1.0)`、経過が長さ以上で `None`、その間は `(0, 1)`。`push_cause` の 2 つ目の値は、選んだ段が先頭なら `before`、そうでなければ 1 つ前の段の `committed`。
- Invariants: 同じ入力から同じ値（`f32` のビットまで）。`scroll_out_opacity` は `frame_now` について増えない。

#### 手動の位置の読み口（`scroll_marker.rs`）

- `PlaceScroll::is_manual(&self) -> bool` は `manual.is_some()` を返すだけの 1 関数。状態機械の振る舞いは変えない（要件 6.3）。

### emo-text 節の層

#### ScrollFades（`viewbox_draw_scroll_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 薄れている途中の行の節と時刻を持ち、節を並べ替え・据え直し・薄れさせ・消す |
| Requirements | 2.6, 3.1, 3.2, 3.3, 3.4, 3.7, 3.8, 4.3, 4.6, 4.7, 6.1, 7.1, 7.5, 8.3, 9.1, 9.2, 9.3, 10.3 |

**Responsibilities & Constraints**

- 台帳の行は押し出しの順（引き取った順）に並び、送りの節の子の先頭から同じ順に並ぶ（古い押し出しほど奥）。同じ押し出しで外れた複数の行は番号の昇順に引き取る。
- 引き取り: 節を送りの節の子の位置「台帳の行の数」へ並べ替え（`insert_child`）、`DrawRangeIndependent` を外し、台帳の行を足す。節の命令の列（`VisualDrawContent`）には触らない（要件 3.4・4.7・8.3・10.3）。
- 据え直し（毎フレーム・同期の最後）: 各行の `Arrangement.offset` に「押し出しの直前の送りの位置のベクトル − 今の送りの位置のベクトル」を、各行の `Visual.opacity` に `scroll_out_opacity` を書く。値が前に書いた値と同じなら書かない（`Visual` の変化の印を立てない）。
- 期限: `scroll_out_opacity` が `None` の行の節を `despawn` して台帳から外す（要件 4.3）。時刻を引けない行（序数が今の時刻の列に無い）も外す。
- 全部の放し（`drop_all`）・戻った行の放し（番号がそのフレームの描く行の集まりに在る行）も `despawn` する。
- 台帳が空になったら入れ物の容量も放す（待機で伸びた容量を持ち続けない）。
- 節が既に居ない（片付けの外で消えた）なら、その行を台帳から外して `warn!` を 1 行残す（構造の約束の破れ・panic しない）。

**Dependencies**

- Inbound: LineNodes (P0)
- Outbound: scroll_fade の `scroll_out_opacity`・`push_cause` の型 (P0)
- External: wintf の `Visual`・`Arrangement`・`Offset`・`DrawRangeIndependent`、bevy_ecs の `World`・`insert_child` (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface

```rust
/// 薄れている途中の 1 行。
pub(crate) struct FadingLine {
    pub entity: Entity,
    /// 押し出される前の行の番号（戻った行の放しに使う）。
    pub index: usize,
    /// 押し出しを起こした塊の先頭の字の序数。
    pub ordinal: usize,
    /// 押し出しの時刻（毎フレーム序数から引き直す）。
    pub pushed_at: TimePoint,
    pub length: TimeSpan,
    /// 押し出しの直前の送りの位置のベクトル（整数の物理ピクセル）。
    pub before: (i32, i32),
    /// 最後に書いた不透明度のビット。
    written: Option<u32>,
}

#[derive(Default)]
pub(crate) struct ScrollFades {
    lines: Vec<FadingLine>,
}

impl ScrollFades {
    pub(crate) fn len(&self) -> usize;
    pub(crate) fn is_empty(&self) -> bool;
    /// 台帳の行の序数（押し出しの順）。
    pub(crate) fn ordinals(&self) -> impl Iterator<Item = usize> + '_;
    /// 序数から時刻を引き直す（`None` の行は次の期限で外す）。
    pub(crate) fn retime(&mut self, at: impl Fn(usize) -> Option<TimePoint>);
    /// 全部の節を消して台帳を空にする。消した数を返す。
    pub(crate) fn drop_all(&mut self, world: &mut World) -> usize;
    /// 期限の来た行と時刻を引けない行を消す。消した数を返す。
    pub(crate) fn expire(&mut self, world: &mut World, frame_now: TimePoint) -> usize;
    /// 番号が `drawn` に在る行を消す。消した数を返す。
    pub(crate) fn release_returned(&mut self, world: &mut World, drawn: &[usize]) -> usize;
    /// 押し出された節を引き取り、送りの節 `scroll` の子の先頭の側へ並べ替える。
    pub(crate) fn adopt(&mut self, world: &mut World, scroll: Entity, line: FadingLine);
    /// 各行の位置と不透明度を書く（`current` は今の送りの位置のベクトル）。
    pub(crate) fn place(&mut self, world: &mut World, current: (i32, i32), frame_now: TimePoint);
}
```

- Preconditions: `adopt` の節は `scroll` の子である。`place` は送りの節の位置を書いた後に呼ぶ。
- Postconditions: どの道でも、台帳から外した行の節は同じ呼び出しの中で `despawn` 済み。`place` の後、各行の世界の位置は押し出しの直前の位置に等しい。
- Invariants: 台帳の行の数＝送りの節の子の先頭から並ぶ薄れている行の節の数。台帳の行の節は送りの節の子で、命令の列は引き取った後に書き換えない。

##### State Management

- State model: `ScrollFades { lines: Vec<FadingLine> }`。持ち主は `LineNodes`（描画面の取っ手と同じ寿命）。
- Persistence & consistency: 台詞をまたがない（消去の要求で全部消える）。描画面の片付けでは節が部分木ごと消え、台帳も `LineNodes` と一緒に捨てられる。
- Concurrency strategy: UI スレッドだけ。

#### LineNodes の足し（`viewbox_draw_nodes.rs`）

| Field | Detail |
|-------|--------|
| Intent | 結線層が渡した 1 フレームの入力で、同期の中に台帳の手順を通す |
| Requirements | 1.2, 1.3, 3.2, 3.5, 3.6, 3.9, 3.11, 4.4 |

**Responsibilities & Constraints**

- `sync` は入れられた入力（`pending`）を取り出し、入力があるときだけ次の順で台帳を通す: (1) `drop_all` なら台帳を全部消す → (2) 期限 → (3) 描く行の集まりから外れた節のうち、許しがあり、番号が `first_visible_line` より小さく、`push_cause` が段を返したものを引き取る（それ以外は今と同じく消す）→ (4) 戻った行の放し → 鍵の違う行と新しい行の記録（今のまま）→ 送りの節の位置（今のまま）→ (5) 据え直し。
- 新しい行の節を挿す位置は `fades.len() + nodes.range(..index).count()`。
- 押し出しの直前の送りの位置は `push_cause` の 2 つ目の値を `block_axis_vector(mode, ·)` で写したもの。押し出しの時刻と序数は選んだ段の値、長さは許しの値。
- 行の範囲は、同期のたびに描く行の `LineSpec.range` を節ごとに覚え直した値を使う（押し出された行の範囲＝前のフレームに描いていた範囲）。
- 台帳が消した節は `SyncOutcome.despawned` に数え、引き取りは消しに数えない（節は生きている）。不透明度と位置の書き込みは `SyncOutcome` に数えない（行の記録・足し消し・送りの位置が変わらないフレームの「何も書かなかった」の答えは今と同じ）。
- 入力が無い `sync` は今の手順そのものである。

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
impl LineNodes {
    /// 次の `sync` で使う 1 フレームの入力を入れる（`sync` が取り出す）。
    pub(crate) fn set_scroll_out(&mut self, frame: ScrollOutFrame);
    /// 台帳の行の時刻を序数から引き直す。
    pub(crate) fn retime_fades(&mut self, at: impl Fn(usize) -> Option<TimePoint>);
    /// 台帳の行の序数。
    pub(crate) fn fade_ordinals(&self) -> impl Iterator<Item = usize> + '_;
    /// 薄れている途中の行があるか。
    pub(crate) fn is_fading(&self) -> bool;
}
```

- Postconditions: `sync` の後、送りの節の子は「台帳の行（押し出しの順）→ 描く行（番号の昇順）」に並ぶ。記録が失敗して `Err` を返す道でも、引き取り済みの節は台帳に在り、並びの約束は保たれる。

### emo-text 結線層

#### actor_scroll_fade（`actor_scroll_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 押し出しの許しを判定し、送りの段の表を組み、行の節の同期へ入力を渡す |
| Requirements | 2.6, 4.4, 4.6, 5.1, 5.2, 5.3, 5.4, 6.1, 6.2, 7.1, 7.6 |

**Responsibilities & Constraints**

- 前のフレームの覚え: 配置の覚えを取り出す前に、前の覚えの見える字の数・消した回数と、配置の入力が今の入力と同じかを控える（覚えが無ければ控えも無い）。
- 入力を作る条件: 場所の `scroll_out` が `Fade(長さ)` か、`LineNodes::is_fading()` が真のとき（定義が途中で `none` に替わっても、台帳の行は押し出しのときの長さで薄れ切る＝要件 2.6）。どちらでもなければ入力を作らず、何も呼ばない（要件 1.1〜1.3）。
- `drop_all`: 描き手の消去の要求が立っている（`ViewboxExecutor::clear_requested()`）か、提示の始めに手動の位置が在るか、前の覚えが在って配置の入力（`ResolvedBalloonText`）か消した回数が今と違う（置き直し。要件 7.6）。
- 許し: 「`scroll_out` が `Fade`」「前の覚えが在り、入力が同じで消した回数が同じ」「見える字の数が増えた」「提示の始めに手動の位置が無い」「見える窓から引いた送りの位置が `ViewboxExecutor::scroll_state().committed` と違う」をすべて満たすとき。
- 送りの段の表: 新しく現れた字（序数 `前の見える数 .. 今の見える数`）を `RevealSchedule::times` の同じ時刻の塊に分ける。塊が 1 つなら段は「その塊・今の送りの位置」1 つ。2 つ以上なら、塊の位置（`arrange_lines` をその塊の時刻で呼び、`LayoutEngine::visible_window_scaled` と `ScrollPlanner::resolve_position` で求めた送りの位置）が前の段（最初は前のフレームの位置）から変わる境を二分探索で順に求め、境の塊だけを段に残す。最後の塊は今の見える窓の位置を使い、求めた塊の位置はそのフレームの中で覚えて使い回す。位置の戻る塊を見たら、そのフレームだけ塊を 1 つずつ配置し直す。
- 渡し方: `render.surface.lines_mut()` に `retime_fades(|o| times.get(o).copied())` と `set_scroll_out(frame)` を、描き手を回す直前に呼ぶ。起こしの口は次の判断で台帳を直に読むので、描き手を回した後に写しを入れ直す手順は無い。
- 時刻は注入の `frame_now` だけを読む。

**Dependencies**

- Inbound: `present_actor` (P0)
- Outbound: scroll_fade の型 (P0)・`arrange_lines`・`LayoutEngine::visible_window_scaled`・`ScrollPlanner::resolve_position` (P0)・`PlaceScroll::is_manual` (P0)・`ViewboxExecutor::{scroll_state, clear_requested}` (P0)・`TextSurface::lines_mut` → `LineNodes` の口 (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// 配置の覚えを取り出す前に控える、前のフレームの事実。
pub(super) struct PreviousFrame {
    visible: usize,
    clears: u64,
    same_input: bool,
}

pub(super) fn previous(memo: Option<&FrameMemo>, input: &ResolvedBalloonText) -> Option<PreviousFrame>;

/// 1 フレームの入力を組み、行の節の同期へ渡す（入力を作らない場所では何もしない）。
#[allow(clippy::too_many_arguments)]
pub(super) fn prepare(
    state: &TextLayerState,
    lookahead: &mut TalkLookahead,
    cursor_warn: &mut CursorWarnGuard,
    render: &mut ActorRender,
    place: &PlaceKey,
    resolved: &ResolvedBalloonText,
    contract: &ScaleContract,
    previous: Option<&PreviousFrame>,
    key_visible: usize,
    key_clears: u64,
    manual_at_start: bool,
    window: &VisibleWindow,
    frame_now: TimePoint,
);

```

- Preconditions: `prepare` は同じフレームの `window_for` の後・`render_styled_in` の前に呼ぶ。
- Postconditions: 許しの `steps` は空でなく、最後の段の `committed` は今の見える窓の送りの位置に等しい。
- Invariants: 入力を作らない場所では、`arrange_lines` を余分に呼ばず、`LineNodes` に何も入れない。

**Implementation Notes**

- Integration: `actor_present.rs` には、子の宣言・`previous` の呼び出し（`render.frame_memo.take()` の前）・`manual_at_start` の控え（`observe_visible` の前に `scroll_state.is_manual()`）・`prepare`（`window_for` の後）だけを足す。
- Validation: Testing Strategy の結線層のテスト。
- Risks: 塊が 2 つ以上の押し出しのフレームだけ配置のやり直しが掛かる（Performance の節）。`arrange_lines` の作業の入れ物（区切りの覚え・先読み）は鍵が項目の数と消した回数なので、少ない見える数で呼んでも覚えは壊れない。

#### 起こしの口の足し（`actor_fade.rs`）

- `gate_time` の前置きの判定（見えている差し込み口・描き手が在る・配置の入力と状態が在る）は変えず、答えを「`state.reveal().has_fading(frame_now, default)` か、消去の要求が立っておらず `render.surface.lines().is_fading()`」が真なら `Some(frame_now)` にする。`wants_next_frame` は同じ関数から決まるので変えない（要件 1.3・10.1・10.2・10.4・10.5）。

#### ResolvedBalloonText の欄（`actor.rs`・`actor_decoration.rs`）

- `ResolvedBalloonText` に `pub scroll_out: RevealMode`（押し出された行の薄れ方の場所の既定。キー `text_scroll_out`）。`PartialEq` の比べに入るので、定義の替わりで配置の覚えの比べと門の鍵が変わる（鍵の足し忘れの危険は無い）。

### parsers

#### BalloonModel の `text_scroll_out`

- `text_reveal_raw` と同じ形の欄・ビルダ・読み口。2 層マージ済みの生文字列を転記するだけで、語彙の判定は文字の層が行う（要件 2.4: 箱の定義も同じ `parse_str` を通る）。

## Data Models

### Domain Model

- **押し出し**: 1 フレームの許しの下で、描く行の集まりから先頭の側へ外れた行。押し出しを起こした塊（序数）と、押し出しの直前の送りの位置を持つ。
- **薄れている途中の行**（`FadingLine`）: 節・行の番号・序数・押し出しの時刻・薄れの長さ・直前の位置・最後に書いた不透明度。
- 不変条件: 台帳の行は送りの節の子の先頭に押し出しの順で並ぶ。台帳の行の命令の列は引き取りの後に変わらない。台帳の行は期限・消去の要求・手動の位置・戻り・片付けのどれかで必ず消える。

## Error Handling

### Error Strategy

- 読めないキーの値: `warn!`（キーの名前・値・理由）を残して「薄れさせない」（要件 2.7）。描き手を作るたびの解決で毎回出る形は `text_reveal` と同じ（`resolve_with_background` は登録と再追従のときだけ呼ばれる）。
- 節が居ない（台帳の行の節が片付けの外で消えた）: その行を台帳から外して `warn!` を 1 行残す。
- 送りの段の表を作る配置が `None` を返した（状態を引けない＝構造上起こらない）: 許しを出さずに続ける（押し出された行は今と同じく消える）。
- 描き手の失敗（記録の失敗・装置の失敗）: 今の道のまま `error!`＋`Err`。台帳は節を持ったままで、次のフレームで期限と据え直しが続く。前の配置の覚えが失われたフレームの次は許しが出ないので、その間に押し出された行は今と同じく消える。

### Monitoring

- 新しい記録の行は `warn!` の 2 つ（読めないキー・居ない節）だけ。押し出しや期限は記録しない（毎フレームの道に記録の行を足さない）。

## Testing Strategy

どのテストも模擬時刻（`frame_now` の注入）で回し、規則を 1 つ外すと赤になる較正を 1 つずつ持つ（要件 11.2・11.3）。較正は、テストの中で「外した規則の答え」を同じ台で作り、それが期待と違うことを確かめる形にする。

### Unit Tests（純粋層・`scroll_fade_tests.rs`・parsers）

1. キーの解釈（2.1–2.3・2.7–2.10）: `fade`→150ms・`fade,300`・`none`・`fade,0`→無効・`fade,4294967295`・大文字や余分な引数や負や数でない長さ→無効で警告が 1 行（記録を捕まえて値を含むことを確かめる）。較正: `Fade,150` を受け付ける読み方なら赤。
2. 転記（2.4）: `descript.txt` の `text_scroll_out` と、`balloon.*`ブレスの行が `text_scroll_out_raw` に入る。較正: キーの綴りを `text_scrollout` にすると `None`。
3. 不透明度（4.1・4.2・4.3）: 押し出しの時刻で 1、半ばで 0.5、長さの直前で 0 に近く、長さで `None`、経過が負で 1、同じ入力でビットが同じ。較正: 押し出しの時刻を 1 フレーム（16ms）遅らせた値が違うこと。
4. 押し出しを起こした段（3.1・3.5・3.8）: 横書きと縦書き（`vertical_rl`・`vertical_lr`）で、行の範囲が段 2 で面を外れるなら段 2 と段 1 の位置を返し、段 1 で外れるなら `before` を返し、どの段でも交わるなら `None`。較正: 最後の段を選ぶ形なら赤。

### Node Tests（`viewbox_draw_scroll_fade_tests.rs`・`viewbox_draw_nodes_scroll_fade_tests.rs`）

5. 引き取りと並び（3.2・3.5・3.7）: 2 行の面で 3 回押し出すと、送りの節の子が「古い押し出し → 新しい押し出し → 描く行」の順に並び、新しい行は薄れている行の後ろに挿される。較正: 挿す位置に薄れている行の数を足さない形なら描く行が薄れている行より前に来て赤。
6. 据え直し（3.1・3.8）: 押し出しの後にもう 1 回送ると、薄れている行の `offset` が書き直され、世界の位置（送りの節＋自分）が押し出しの直前の位置のまま。較正: 書き直さない形なら位置がずれて赤。
7. 凍った中身（3.4・4.7・8.3・10.3）: 薄れの間、台帳の行の `VisualDrawContent` は引き取りの前と同じ値で、`DrawStats.line_records` は不透明度だけのフレームで増えない。現れるフェードの途中の字を含む行・ホバーの帯のある行でも同じ。較正: 毎フレーム記録し直す形なら回数が増えて赤。
8. 期限と放し（4.3・6.1・7.1・7.5）: 長さが経ったフレームで節が消え（`line_despawns` が 1 増える）、`drop_all` で全部消え、同じ番号の行が描く集まりへ戻ると消え、台帳が空なら容量が 0。較正: 期限を `>` で判定する形なら長さちょうどのフレームで残って赤。
9. 縁の覗く行と描かれなかった行（3.6・3.11）: インクの縁が覗く行は見える窓から外れても不透明のまま描かれ、描く集まりから外れたフレームから薄れる。1 回にまとめて足された字で一度も描かれなかった行は台帳に入らない。較正: 見える窓から外れた時点で引き取る形なら赤。
10. 既定は今と同じ（1.1–1.3）: 入力の無い `sync` の `SyncOutcome`・子の並び・`DrawStats` が、同じ台本の今の答えと同じ。`none`・キーなし・`fade,0` で同じ。較正: 入力の無い道で挿す位置を変える形なら赤。

### Wiring Tests（`actor_scroll_fade_tests.rs`・`actor_fade_tests.rs` と同じ台）

11. 押し出しの許し（5.1–5.4・6.2）: 自動で字が増えて送りが進んだフレームだけ許しが出る。手動の位置が在る・手動を捨てて自動へ戻る・定義（`validrect`・書体・書字方向）の替わり・拡大率の替わり・消去の後では出ない。文節の置き直しで送りが進んだフレームでは出る。較正: 「手動の位置」を見ない形なら手動の戻りで薄れて赤。
12. 押し出しの時刻（4.1・4.4・4.5・4.6）: 字の間隔 10ms・フレーム 25ms の台本（1 フレームに時刻の違う字が 2〜3 つ現れる）で、各押し出しの時刻が、フレーム 5ms で回した同じ台本の押し出しの時刻と同じ。字が 1 つずつのときは配置のやり直しが 0 回。台詞の起点を置き直すと、押し出しの時刻が置き直した後の時刻に従う。押し出しのフレームの不透明度はそのフレームの時刻の値。較正: 「そのフレームで最後に現れた字の時刻」を使う形なら 25ms の回で違って赤。
13. 門と起こし（1.3・10.1・10.2・10.4・10.5）: 薄れの間 `wants_next_frame` が真で門が毎フレーム開き、期限のフレームの提示の後に偽になる。隠れている場所・描き手の無い場所では偽。現れるフェードと押し出しの薄れが重なると、遅く終わる方まで真。無効なら起こす時刻と門の開く回数が今の台と同じ。較正: 台帳を数えない形なら薄れの途中で偽になって赤。
14. 消える・閉じる・外れる（7.1–7.4）: `\c` と台詞の先頭の消去のフレームで台帳が空になり、その後に起こさない（消去の直後に `wants_next_frame` が偽）。隠れた場所は起こさず、また見えたフレームで期限の来た行を消す。箱の登録が外れると節ごと消える。定義・`validrect`・書体・書字方向の替わりで置き直したフレームで台帳が空になる（要件 7.6）。較正: 消去の要求の間も台帳を数える形なら消去の直後に真で赤、置き直しで消さない形なら台帳が残って赤。
15. 手動の送り（6.1・6.3）: 薄れの途中に矢印で手動を始めたフレームで台帳が空になり、矢印の出方・ホイールの送りの量が無効のときと同じ。較正: 手動の位置を見ない形なら台帳が残って赤。
16. 数と当たりと時間切れ（8.1・8.2・8.4）: 薄れの有無で、箱の当たりの矩形・見えている箱の一覧・見えている字の数・選択肢の当たりの写し・トークの終わりの時刻が同じ。押し出された行の選択肢は無効のときと同じく写しに残り、文字の面で切った空の矩形なので当たらない。較正: 薄れている行の字を見えている字に足す形なら数が違って赤。

### Real GPU Pixel Tests（`tests/scroll_fade_pixels_test.rs`・`#[ignore = "real GPU"]`）

組: 横書きと縦書き × 普通のバルーンと箱 × 拡大率 1.0 と 1.25 × 単色の行と色つきの字（絵文字）を含む行（要件 9.4）。読み戻しは上がった子孫を重ねる `read_container` の形で取る。

17. 押し出しの瞬間（9.1）: 押し出しのフレームの面が、「同じ時刻の無効の面」の上に「押し出しの直前のフレームの、その行の画素 × そのフレームの不透明度」を奥へ重ねた答えと、各画素 1 階調以内で一致する（行の帯どうしが重ならない台本）。較正: 押し出された行を送った後の位置に描く答えと比べると違って赤。
18. 薄れている途中（9.2・3.3）: 薄れている行の範囲の外の画素が、同じ時刻の無効の面とバイトで一致し、範囲の中は 17 と同じ重ねの式に 1 階調以内で従い、文字の領域の外は 0。較正: 薄れている行を見える窓の行の手前に描く答えと比べると違って赤。
19. 薄れ切った直後（9.3）: 期限のフレームの面が、同じ時刻の無効の面と、同じ台本・同じ時刻で新しく付けた区画の最初の合成の両方とバイトで一致する。較正: 期限を 1 フレーム遅らせた形なら赤。
20. 上がる見本と戻るフレーム（自動の昇格の手当ての檻）: 空の行が繰り上がって薄れている行に後の中身が重ならない台本と長い薄れ（`fade,1000`）で、上がる相（`[surface_promotion] activated` の記録）に入るフレームを含め、18 と同じ式に従う。さらに、上がっている薄れている行へ、次の押し出しで字のある行が繰り上がって重なるフレームと、空の行だった位置に字が現れるフレームでも、面が 18 と同じ重ねの式（薄れている行が奥）に従う。較正: 上がった子孫を重ねない読み戻しと比べると違って赤（上がっていることの確かめを兼ねる）、戻しを 1 回遅らせた答え（薄れている行が手前）と比べると違って赤。何も重ならない台本（期限をフレームの刻みに合わせた `fade,995`）では、上がったまま期限の直前のフレームまで同じ式に従い（その間 `demoted` の記録が無く、上がった子孫を重ねない読み戻しが面と違う）、期限のフレームの面が 19 と同じく同じ時刻の無効の面・新しく付けた区画の最初の合成とバイトで一致する。較正: 期限を 1 フレーム遅らせた形なら赤。この檻が組めないか赤のときは「wintf の自動の昇格」の切り替えの条件に従う。
21. 凍った行（4.7・8.3）: 現れるフェードの途中の字を含む行と、ホバーの帯のある選択肢の行が押し出されると、薄れの間の画素が押し出しの直前のフレームの画素 × 不透明度に従い、字の濃さも帯も進まない。較正: 現れるフェードを進めた答えと比べると違って赤。

## Performance & Scalability

- 薄れの間の 1 フレームの仕事: 台帳の行ごとに `Visual.opacity` の書き込み 1 回（同期の手順の中）と、wintf の差の範囲（薄れている行の範囲の和）の描き直し。行の記録と字形の描きは 0 回（要件 10.3）。見える窓の行は鍵が変わらないので記録されない。
- 押し出しのフレームの足し: 引き取り（子の並べ替え）と、時刻の違う字の塊が 2 つ以上現れたときだけの配置のやり直し。字が 1 つずつ現れるふつうの台詞では 0 回。上限は「送りの位置が変わる境の数（そのフレームで送られた行の数以下）× log2(塊の数)」で、フレームが 1 秒止まって塊が 100 個まとめて現れ 1 行送られたときは 7 回ほどで済む。送りの位置が戻る塊を見たフレーム（文節の置き直しで送りが戻る珍しい場面）だけ、塊の数 − 1 回へ落ちる。
- 持つ量: 薄れている行ごとに、その行の命令の列と、それが参照する焼いた行の絵（GPU の資源）を期限まで持つ。同時に持つ数は「薄れの長さ ÷ 押し出しの間隔」で、上限は置かない（要件 3.7）。期限・消去・手動・片付けで必ず放し、台帳が空になれば入れ物の容量も放す（リークでない）。
- 自動の昇格: 薄れている行の範囲に後の行が重ならない場面だけ、約 117ms 以降に昇格の用意が走りうる（「wintf の自動の昇格」の手当てと切り替えの条件）。

## 設計の討議で決めたこと

1. **起こしの口は台帳を直に読む**: 描き手に写しの印を置かず、`surface.rs` に不変の読み口 `TextSurface::lines` を 1 つ足して、`gate_time` が `LineNodes::is_fading()` を読む（持ち主は台帳 1 つ）。消去の要求の間は台帳を数えない。brief の触るファイルの一覧の外で `surface.rs`・`actor_decoration.rs`・`scroll_marker.rs` を触る（ウェーブ C40 のほかの spec と重ならない）。
2. **押し出しの時刻は送りの段の表で求め、配置のやり直しに上限を付ける**: 送りの位置が変わる塊の境を二分探索で求め、そのフレームの中で塊の位置を使い回す。上限は「境の数 × log2(塊の数)」。送りの位置が戻る塊を見たフレームだけ 1 つずつ配置し直す。
3. **wintf の自動の昇格は wintf の形の見分けに任せる**: 画素の檻 20 に上がる相と戻るフレーム 2 つを入れて固定する。檻が組めないか赤なら、実装の中で薄れている行をまとめの節（`VisualGroup`）の下に置いて上げない形へ切り替える（開発者の裁定を待たない）。
4. **1 フレームに 2 回以上の押し出し**: 押し出された行は、その行を押し出した字の塊の 1 つ前の段の位置（要件の「押し出しの直前」）に置く。一度も描かなかった行は薄れさせない。要件 9.1 を「押し出しの直前」の言い方に合わせた。
5. **隠れている場所の薄れている行**: 隠れている間は節のまま残し、描かず、そのためにフレームを起こさない。次の提示（また見えたフレーム・消去・片付け）で、wintf が描く前に期限の来た行を消す。要件 7.5 をこの形に合わせた。
6. **置き直しのフレームで消す**: 配置の入力（定義・`validrect`・書体・書字方向）か消した回数が前のフレームと違うフレームでは、薄れている行を全部そのフレームで消す（要件 7.6）。拡大率・装置・合成の色空間の替わりは描き手ごと作り直すので、同じく消える。

## Supporting References

- 調べの記録・採らなかった形・wintf の昇格の読みの出典は `research.md` の §10（設計の段）。
