# ギャップ分析: balloon-scroll-fade

> 2026-12-11・main `c742bb6f` の上（ブランチ `claude/kiro-start-balloon-scroll-fade-99af9e`）で実測。file:line はこの時点の値。

## 分析の要約

- **土台はほぼ揃っている**: キーの読み方（`parse_reveal`・`RevealMode`）、バルーンの定義ごとの値の運び（`BalloonModel` → `ResolvedBalloonText`、箱は `actor_box.rs` が同じ `resolve_with_background` を通る）、フレームを起こし続ける口（`actor_fade.rs` の `gate_time` → `PlaceFrame.fade`・`wants_next_frame`）、節の不透明度（wintf の `Visual::opacity` が D2D の不透明度の層で効く）は在る。足りないのは「押し出しを見分ける所」「外れる行の節を消さずに残して薄れさせる所」「薄れている行を起こしの口へ数える所」の 3 つ。
- **起票時の想定（押し出された行は送った位置では描けない）は正しい**: 文字の描画面は `ceil(validrect × k)` の寸で、`collect_lines` が面と交わらない行を外す＝`LineNodes::sync` が消す行は定義からして送った後の位置で面の外にある。薄れを見せるには、行を**押し出しの直前の位置**に残すしかなく、そこは新しく先頭に来た行と重なる（重ね描き）。これは要件 3.1・3.2（OPEN QUESTION 3）の見え方そのものの論点になる。
- **節を残して不透明度だけ変える道**なら、記録し直し 0（要件 10.3）・色つきの字形も毎フレーム描かない・押し出しの直前と同じ形（9.1）が構造で揃う。一方で「凍結した絵」になるので、押し出された行の中の現れるフェードの途中の字（4.7）とホバーの帯（8.3）が押し出しの瞬間の値で止まる。
- **押し出しの時刻**は台詞の時計の上の字の序数で持てば、置き直し（`RevealSchedule::shift_after`）に自動で追従する（4.6）。ただし 1 フレームに複数の字が現れたときに「押し出しを起こした字」をどう厳密に求めるかは要調査（4.1・4.5 の「間合いに依らない」）。
- 規模は M（7〜10 タスク・brief と一致）、危険度は Medium（wintf の自動の昇格・重ね描きの見え方・押し出しの時刻の厳密さ）。

## 1. 今の姿（調べた資産）

### 1.1 描画の木と行の節

| 資産 | 場所 | 今の働き | この spec との関係 |
|---|---|---|---|
| 文字の描画面の持ち主 | `surface.rs` `TextSurface`（`size`＝`ceil(validrect 寸 × k)`）・`spawn_scroll_node`（`surface.rs:311`） | 差し込み口（箱は窓の子）を描画面の持ち主にし、その子に送りの節を 1 つ置く。`release` は差し込み口の区画では送りの節だけを部分木ごと消す | 薄れる行を送りの節の外に置くなら、`release` にも足す要がある |
| 送りの節と行の節の同期 | `viewbox_draw_nodes.rs` `LineNodes::sync`（175 行） | 行の番号ごとの節（`BTreeMap<usize, (Entity, Option<LineKey>)>`）。`lines` に無い番号の節は**その場で `world.despawn`**（`:75-84`）。新しい節は `insert_child(self.nodes.range(..index).count(), …)` で番号の順に挿す（`:120-121`） | 押し出しの検出と節の残しの主戦場。挿す位置の数え方は、残した節を `nodes` から外すとずれる（後述 3.2） |
| 行の集まりの判定 | `viewbox_diff.rs` `collect_lines`（`:110-134`） | 範囲（字の箱 ∪ 測ったはみ出し・×k）を送りの位置だけずらして面と交わる行を集める | 「描かれる行」の定義。`first_visible_line` より前でも面と交われば描かれる |
| 1 フレームの同期 | `viewbox_draw_record.rs` `sync_lines`（`:72-177`） | 送りの位置を決め（`planner.resolve_position`）、行を集め、薄れている途中の字を鍵に入れ（`apply_fades`）、`LineNodes::sync` を呼び、位置を確定する | 押し出しの検出は「確定済みの送りの位置 → 今回の位置」の差と、`sync` が外す行から取れる |
| 描画の実行部 | `viewbox_draw.rs` `ViewboxExecutor`（410 行）・`request_clear`（`:292`） | `\c`・`ClearAll` で planner と行の覚えを捨てる | 薄れている途中の行を `\c` で即座に捨てる口（7.1・7.2） |
| 節の不透明度 | wintf `ecs/graphics/visual/mod.rs:116,242` `Visual::opacity`・`set_opacity`、`draw/builder.rs:195-208` | 節（描画面を持たない Visual）は 1.0 未満なら `PushOpacity` の D2D の層で描く。比べの項（`draw/diff.rs:482`）は不透明度を項に持つので、値が変われば層の範囲だけ描き直す（子の命令の列は再生するだけで、emo-text の記録は呼ばない） | 「記録し直さずに不透明度だけ変える」（10.3）がそのまま使える。wintf は触らない |
| 自動の昇格 | wintf `promotion.rs`（`PROMOTE_COUNT=8`・`PROMOTE_WINDOW=1000ms`） | 1 秒に 8 回更新された節は自動で描画面の持ち主へ上がる | 不透明度だけが毎フレーム変わる節が上がるか、上がったときの画素と切り抜きは **Research Needed** |

### 1.2 起こしの口（text-reveal-fade が着地済み）

- `actor_fade.rs` `gate_time`（88 行）: 描き手を持ち、差し込み口が見えていて、`state.reveal().has_fading(frame_now, default)` なら `Some(frame_now)`。`wants_next_frame` は同じ関数から決まる。
- `actor_frame_whole.rs` `PlaceFrame.fade`（`:59`）に載り、`unchanged` の比べに入る＝薄れている間は門が開き、薄れ切ったフレームの次に 1 回提示して閉じる。
- design（`completed/text-reveal-fade/design.md:604`）の約束: 「時間で変わる見た目を足す後の spec は、この関数に自分の条件を足す」。→ `gate_time` に「薄れている途中の行がある」を OR で足せば足り、`crates/areka-runtime/src/frame/scale_text.rs` は触らない（brief の見込みどおり）。10.4（隠れている・描き手が無い場所は数えない）と 10.5（両方が終わるまで起こす）は、同じ関数の中に足すことで構造で満たせる。

### 1.3 キーの読み取りと定義ごとの値

- `areka-parsers/src/balloon/parse.rs:125` `get_raw(merged, "text_reveal")` → `model.rs:57,132,264` `text_reveal_raw`。同じ形で `text_scroll_out_raw` を足せる（2 層マージ済みの生文字列の転記・語彙の判定は下流）。
- `reveal_fade.rs` `parse_reveal`（`fade`・`fade,ミリ秒`・`none`、小文字の完全一致、数字だけの `u32`、0 は「いきなり」、余分な引数・知らない名前・数でない長さは誤り）＝要件 2.1〜2.3・2.7〜2.10 の文法と一致する。`RevealMode::resolve` は警告の記録まで持つ。
- `actor_decoration.rs:236-254` `ResolvedBalloonText::resolve_with_background` が `reveal: RevealMode::resolve(model)` を詰める。箱は `actor_box.rs:101` が箱の定義の `def.model` で同じ関数を呼ぶ＝**`balloon.*`ブレスにも自動で効く**（2.4・2.5）。
- `ResolvedBalloonText` は `PlaceFrame.input` と `FrameMemo.input` の比べに入るので、欄を足せば定義の替わりで門が開く（鍵の足し忘れの危険は無い）。

### 1.4 手動の送り・消去・箱の外れ

- `scroll_marker.rs` `PlaceScroll`（`manual: Option<usize>` は非公開）・`observe_visible`（見える字が増えたら手動を捨てて `NewText`）・`window_for`（`ReachedAuto` で手動を捨てる）。`actor_present.rs:509-522` が「`observe_visible` → `window_for`」の順に呼ぶ。
- `actor.rs:444-463` `Clear`/`ClearAll` が `render.executor.request_clear()` と `forget_manual_*(Cleared)` を呼ぶ。
- `actor_box.rs:516` `unregister_box` → `render.discard(world)` → `TextSurface::release`。箱の区画は持ち主を部分木ごと消すので、箱の中に残した節も一緒に消える＝OPEN QUESTION 7 は「消えてよい」で構造上足りる。
- 当たり: 行の節は `HitTest::none()`、箱の字の当たりは `choice::glyph_cells(&memo.lines, …, committed, …)`、選択肢の当たりは `hit_rows`。どちらも配置の行と確定済みの送りの位置から作り、節の木を読まない＝描画の側だけで薄れを足せば 8.1・8.2 は今と同じ答え（OPEN QUESTION 8 は「変えない」で自然に満たせる）。

### 1.5 時刻

- `state.rs:263` `RevealSchedule.times`（字ごとの絶対の時刻・単調非減少）・`visible(frame_now)`・`shift_after`（置き直しで後ろの時刻を動かす）。`Clear` は schedule ごと初期化。
- 改行は到着では行を送らず保留し、次の見える字の直前に実体化する（`layout.rs:68-87`）＝押し出しを起こすのは（`\_l` の保留中を除き）**見える字**。押し出しの時刻は「字の序数 → `times[序数]`」で引ける。

## 2. 要件と資産の対応（ギャップの印: Missing / Unknown / Constraint）

| 要件 | 使える資産 | ギャップ |
|---|---|---|
| 1 既定は今と同じ | 無効なら節の扱いを今のまま通す | Constraint: 無効の道で `LineNodes::sync` の despawn・挿す位置・統計（`DrawStats`）を 1 つも変えない。新しい純粋層ファイルを足すなら `lib.rs` の `PURE_SOURCES` の一覧と母数（`:560` の `102`）を直す（1.4 の例外の行） |
| 2 キー | `parse_reveal`・`RevealMode`・`text_reveal_raw` の形 | Missing: `text_scroll_out_raw`（parsers の model/parse）、`ResolvedBalloonText` の欄、警告の文。Unknown: `RevealMode` を流用するか専用の型を作るか（議題 13） |
| 3 押し出された行が薄れる | `LineNodes::sync` の外す行・`Visual::opacity` | Missing: 押し出しの検出、節を消さずに残す仕組み、直前の位置への置き直し。Constraint: 送った位置は面の外（議題 1） |
| 3.2 奥に描く | 行の節は番号の昇順に並ぶ＝古い行は前（奥） | 送りの節の子のまま残せば奥は自然に満たせる。別の節へ付け替えるなら並びを決める |
| 3.6 一度も窓に入らない行 | 節を持っていた行だけが候補 | 構造で満たせる（節の無い行は残しようがない） |
| 4 不透明度の決まり | `fade_opacity`（上り）を反転すれば同じ形 | Missing: 下りの不透明度の純関数。Unknown: 押し出しを起こした字の序数の求め方（議題 3） |
| 4.6 置き直しへの追従 | `shift_after` | 押し出しを序数で持てば追従。`TimePoint` で持つと追従しない |
| 4.7 現れるフェードとの掛け算 | `line_fades`・`fade_pictures` | 節を凍結する道では満たせない（議題 6） |
| 5 押し出し以外では薄れない | `observe_visible`・`window_for` の答え・`ResolvedBalloonText`・`ScaleContract` | Missing: 「このフレームの送りの前進が台詞の進みによるものか」を提示から実行部へ渡す口。`PlaceScroll::manual` の読み口が要る（`scroll_marker.rs` を触る＝brief の触るファイルの一覧に無い） |
| 6 手動の送り | `ScrollChange::Started` | 手動に入ったフレームに残した節を全部消すのは単純（6.1） |
| 7 消える・閉じる・外れる | `request_clear`・`release`・`unregister_box` | `request_clear` で残した節を即座に捨てる要（序数は消去で振り直されるので、残すと次の台詞の字の時刻を読んでしまう）。差し込み口の区画で送りの節の外に置くなら `release` にも足す |
| 8 数・当たり・時間切れ | 当たりと数は配置から作る | 変えない（構造で満たせる）。8.3 は議題 7 |
| 9 画素の跳ね | wintf の露出の描き直し・`NEAREST_NEIGHBOR` の行の絵 | 実 GPU の画素の檻が要る（`tests/reveal_fade_pixels*` が雛形）。Unknown: 自動の昇格が起きたときの画素の一致（議題 10） |
| 10 起こしの口 | `gate_time` | Missing: `gate_time` に「薄れている途中の行」を足す（実行部の状態＋ `RevealSchedule` の時刻から判定）。10.3 は節の不透明度の道なら構造で満たせる |
| 11 登記とテスト | `doc/COMPAT_ARCHITECTURE.md:551` の `text_reveal` の行が雛形 | Missing: §8 の行・決定論テスト・較正 |

## 3. 実装の道の候補

### 3.1 薄れる行の描き方

**道 A（節を残して不透明度だけ変える・brief の見込み）**
- `LineNodes::sync` で、押し出しと判定された外れる行の節を despawn せず「薄れている途中」として持ち続け、節の `Visual::opacity` を毎フレーム書く。薄れ切ったフレームで despawn。
- ✅ 記録し直し 0（10.3）・色つきの字形の重さが乗らない・押し出しの直前と同じ命令の列（9.1）。
- ✅ 押し出された行のために字形も配置も要らない（行の番号が配置から消えても絵は残る）。
- ❌ 絵が押し出しの瞬間で凍る: 4.7（現れるフェードの途中の字）と 8.3（ホバーの帯）を文字どおりには満たさない。
- ❌ wintf の自動の昇格の規則に乗るか要調査。

**道 B（押し出された行を「直前の位置にずらした行」として集まりに残し、鍵が変わる間だけ記録し直す）**
- 外れた行を `LineSpec` に直前の送りの位置のずらしを添えて残し、不透明度は節で掛け、現れるフェードやホバーで鍵が変われば記録し直す。
- ✅ 4.7・8.3 を満たせる。
- ❌ 現れるフェードの途中の字を含む行は薄れの間も記録し直す（10.3 は「不透明度だけが変わるフレーム」なので要件上は許されるが、色つきの字形の重さが戻る）。配置の行が送りで消えない前提（`canvas.residents` は全部の行を持つ）に頼る。

**道 C（行の絵に不透明度を焼く・text-reveal-fade の焼き分けの道）**
- ❌ 毎フレーム記録し直す（10.3 に反する）。brief も「使わない見込み」。比べのために挙げるだけ。

### 3.2 残した節の置き場所（木の形）

**置き場 1（送りの節の子のまま、行ごとに補正のずらしを持つ）**
- 節の `Arrangement.offset` に「押し出しの直前の送りの位置 − 今の送りの位置」を書く。次の押し出しで送りの節が動けば、薄れている全部の節のずらしを書き直す。
- ✅ 番号の昇順の並び＝奥（3.2）がそのまま。`release` の部分木の消しに乗る。
- ❌ `LineNodes::sync` の挿す位置（`self.nodes.range(..index).count()`）は `nodes` の数で決めているので、残した節を `nodes` から外すと新しい行が誤った位置に挿される。`nodes` に「薄れている途中」の状態を持たせるか、挿す位置に残した数を足す。

**置き場 2（押し出しごとの「薄れの節」を描画面の持ち主の子・送りの節の前に作り、そこへ付け替える）**
- 薄れの節に押し出しの直前の送りの位置を固定で持たせ、不透明度は薄れの節 1 つに掛ける（3.5 の同時に外れた複数の行が 1 回の書き込みで済む）。
- ✅ 後の送りで書き直しが要らない。
- ❌ 描画面の部分木に「送りの節と行の節のほかを置かない」約束（`surface.rs` の `FixedOverlaySeam` の説明）を変える。`release`（差し込み口の区画）にも消しを足す。付け替え（`ChildOf` の替わり）を wintf がどう比べるかは要確認。

### 3.3 押し出しの判定と時刻の伝え方

- 提示（`actor_present.rs` は 938 行＝足すなら兄弟のファイル）が、「前のフレームも今のフレームも自動の窓・`ResolvedBalloonText` と拡大率が同じ・見える字が増えた」ときだけ押し出しを許す印と、押し出しの時刻の序数（と薄れの長さ）を実行部へ渡す（`set_line_fades` と同じ形の setter）。
- 実行部は、許されたフレームで `LineNodes::sync` が外す行のうち、今回の集まりの最小の番号より小さい番号の行だけを「押し出された行」として残す。
- `gate_time` は実行部の「薄れている途中の行の（序数, 長さ）」と `RevealSchedule.times` と `frame_now` から判定する。

## 4. 確かめた起票時の想定

1. **押し出された行は送った位置では描けない — 正しい。** `TextSurface.size`＝`ceil(validrect × k)`（`surface.rs` の欄の説明）で、外れる行は `collect_lines` が「送りの位置だけずらすと面と交わらない」と判定した行そのもの。送った位置に描くには面を広げるか、面の外（バルーンの絵の上）に描くしかなく、どちらも 3.3（validrect の内側だけ）と衝突する。→ 「直前の位置に残す」しか validrect の内側で見せる手は無く、その位置は新しく先頭に来た行（送りで 1 行分ずれた行）と**ほぼ全面で重なる**。2 列の箱（縦書き）では、右の列が薄れながら同じ所へ左から来た列が重なる見え方になる。
2. **節の不透明度は使える — 正しい。** `Visual::set_opacity`（範囲外は警告して切り詰め・NaN は 1.0）。節は D2D の不透明度の層、持ち主は WUC。0 でも層は積まれる（`opacity < 1.0`）ので、薄れ切った節は 0 にせず消す。
3. **`gate_time` に足せば `scale_text.rs` は触らない — 正しい。**
4. **箱の外れで薄れる行ごと消えてよい — 構造上そうなる**（`unregister_box` → `discard` → 箱の持ち主を部分木ごと消す）。
5. **字ごとの焼き分け（`viewbox_draw_fade.rs`・`viewbox_draw_glyphs.rs`）は使わない — 道 A なら正しい。** 道 B を取ると、現れるフェードの途中の字を含む押し出された行だけはこの道を通る。

## 5. 規模と危険度

- **規模: M（3〜7 日・7〜10 タスク）** — 既存の口（キーの文法・定義ごとの値・起こしの口・節の不透明度）に乗り、新しい仕組みは押し出しの判定と節の残しだけ。実 GPU の画素の檻の組み合わせ（横・縦 × 普通・箱 × 拡大率 2 つ × 色つき）が量を押し上げる。
- **危険度: Medium** — wintf の自動の昇格と画素の一致、押し出しの時刻の厳密さ、重ね描きの見え方の受け入れが未確定。どれも wintf や依存のクレートを変えずに設計で決められる見込み。

## 6. 設計へ渡す議題（要件の討議の材料）

1. **薄れる行の位置（OPEN QUESTION 3）**: 送った位置は validrect の外で見えない（確かめ済み）。直前の位置に残すと、新しく先頭に来た行と重なって薄れる（重ね描き）。選べる形: (a) 直前の位置・奥に描く（今の仮置き）、(b) 直前の位置・手前に描く、(c) 文字の面を 1 行分広げて送った位置に描く（3.3 を改める・バルーンの絵の上に出る）。
2. **残した節の木の形**: 置き場 1（送りの節の子・行ごとの補正）か置き場 2（押し出しごとの薄れの節）。
3. **押し出しの時刻の決め方**（4.1・4.5・4.6）: (a) 押し出しを起こした字を厳密に求める（見える数を前のフレームの数から今の数まで調べ、自動の窓の先頭が進んだ最初の字＝配置をやり直す回数が増える）、(b) 押し出しのフレームで最後に見えた字の時刻（1 フレームに複数の字が現れたときだけ最大 1 フレームの間合いずれる）、(c) フレームの時刻（置き直しに追従しないので 4.6 を満たさない）。どれも序数で持てば置き直しに追従する。
4. **「押し出された行」の定義**: 「描いた行の集まり（節）から外れた行」か「見える窓（`first_visible_line` から後）から外れた行」か。`collect_lines` は `first_visible_line` より前でも面と交わる行（インクのはみ出しで縁が覗く行）を描くので、2 つは一致しないことがある。前者なら「窓から外れたが縁だけ覗いている行」は不透明のまま残り、面から外れた時点で薄れ始める。
5. **押し出しとして扱う条件の伝え方**: 提示が「自動の窓のまま・入力と拡大率が同じ・見える字が増えた」を判定して実行部へ渡す形でよいか。`PlaceScroll::manual` の読み口を足すので `scroll_marker.rs` を触る（brief の触るファイルの一覧に足す）。
6. **押し出された行の中の現れるフェードの途中の字（OPEN QUESTION 5・4.7）**: 道 A は押し出しの瞬間の値で凍る（掛け算にならない）。字の現れるフェード 150ms と字の間隔次第で、行の最後の字がまだ薄い間に次の行が来る場面はよく起きる。(a) 凍結を受け入れて 4.7 を改める、(b) その行だけ現れるフェードが終わるまで記録し直す（道 B）。
7. **ホバーの帯（8.3）**: 道 A は押し出しの瞬間にホバーされていた選択肢の帯を薄れの間も描く。(a) 受け入れて 8.3 を改める、(b) 押し出しの瞬間にホバーの無い形で 1 回記録し直す（9.1 の「直前と同じ形」と衝突）、(c) ホバーされている行だけ道 B。
8. **手動の送りに入ったとき（OPEN QUESTION 6）**: 6.1 の「全部そのフレームで消す」は `ScrollChange::Started` で単純に書ける。5.2（手動を捨てて自動へ戻る送りは薄れない）も同じ判定で満たせる。
9. **薄れの長さに上限なし（2.9・3.7）とメモリ**: 残した節は命令の列と焼いた行の絵（GPU の資源）を薄れの長さだけ持つ。長い薄れと速い台詞では、押し出しの回数に比例して同時に持つ節が増える（期限で必ず放すのでリークではないが、数の上限は無い）。上限を置くか、トークの終わりの縮め（`shrink_talk_work`）に入れ物を入れるか。
10. **wintf の自動の昇格（Research Needed）**: 不透明度だけが毎フレーム変わる行の節が 1 秒に 8 回の更新で持ち主へ上がるか。上がると不透明度は WUC が実現し、9.2・9.3 のバイトの一致と 3.3 の切り抜き（持ち主の子は親の描画面で切られない）が崩れうる。text-reveal-fade の Revalidation Triggers にも同じ前提の言及がある。必要なら残した節に昇格させない手当て（wintf を触らずにできるか）を設計で確かめる。
11. **箱の登録の外れ（OPEN QUESTION 7）**: 「消えてよい」で構造上満たせる（確かめ済み・議題として残す要は薄い）。
12. **数と当たり（OPEN QUESTION 8）**: 当たりと数は配置から作られ、節の木を読まない＝「変えない」で構造上満たせる（確かめ済み）。
13. **キーの値の型**: `RevealMode`・`parse_reveal` をそのまま使う（文法が同じ・警告の文だけ別）か、押し出し専用の型を作るか。`DEFAULT_FADE`（150ms）を共有するか（OPEN QUESTION 2）。
14. **送りの位置の丸め（OPEN QUESTION 9）**: この spec は送りの位置を変えない（`ScrollPlanner` を読むだけ）＝`bottom-row-text-clip` の申し送りは触らない、で足りる見込み。

## 7. Research Needed（設計の段へ持ち越す）

- wintf の自動の昇格（`promotion.rs`・`promotion_shape.rs`）が、文字の描画面の持ち主の下の行の節の不透明度だけの更新を「更新」に数えるか。上がった持ち主の画素が節のときと一致するか。
- 付け替え（置き場 2）の木の替わりを wintf の比べがどう扱うか（同じ entity の記録をそのまま使うか・露出の範囲）。
- 押し出しを起こした字の序数を厳密に求める費用（議題 3 (a)）: 前のフレームの見える数から今の数までの配置のやり直しの回数と、先読み（`lookahead`）との関係。
- 実 GPU の画素の檻の組み方: `tests/reveal_fade_pixels*`・`tests/viewbox_scroll_test.rs`・`tests/visual_tree_scroll_test.rs` を雛形に、押し出しの直前・薄れている途中・薄れ切った直後の 3 フレームを読み戻す形。

## 8. 設計の段への推奨（決めではなく見立て）

- 道 A（節を残して不透明度）＋置き場 1（送りの節の子・補正のずらし）が最小の差分で、10.3・9.1・7.x・8.x を構造で満たす。議題 6・7 は道 A の凍結を受け入れるかどうかの判断で、受け入れないなら該当する行だけ道 B に落とす混成になる。
- 押し出しの時刻は序数で持つ（4.6 のため）。序数の求め方（議題 3）は設計の段で費用を測ってから決める。
- 新しいソースファイル（押し出しの状態と不透明度の純関数・提示の側の判定・各々の試験の兄弟）は emo-text の席に置き、`actor_present.rs`（938 行）と `actor.rs`（886 行）には呼び出しの数行だけを足す。
- 触るファイルに `scroll_marker.rs`（手動の読み口）を足す見込み。`Cargo.toml`・`Cargo.lock`・wintf は触らない。

## 9. 要件の討議で設計の段へ回した事項（カテゴリ B）

要件の討議では決めず、`/kiro-design` で決める。

1. 薄れる行の描き方（道 A・道 B の混成を含む）と、残した節の木の形（置き場 1・置き場 2）。§3.1・§3.2。
2. 押し出しの時刻の序数の求め方（§6 の議題 3 の (a)・(b)）と、その費用。4.1・4.5・4.6 を満たすこと。
3. 押し出しとして扱う条件を提示から実行部へ渡す形（§3.3）。`scroll_marker.rs` に手動の読み口を足すなら触るファイルに足す。
4. キーの値の型（`RevealMode`・`parse_reveal` を流用するか専用の型か）。文法は要件 2 のとおり。
5. wintf の自動の昇格が残した節に起きるか、起きたときの手当て（wintf を触らない範囲）。§7。
6. 実 GPU の画素の檻の組み方（9.4 の組み合わせ）。§7。

## 10. 設計の段の調べ（`/kiro-spec-design`）

### 10.1 要約

- **調べの種類**: 軽い調べ（既存の仕組みの拡張）。外の資料は要らず、wintf・bevy_ecs・emo-text のコードの読みだけで決めた。依存のクレートは足さない。
- **使った手引き**: `kiro-spec-design` の規則（`design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）。領域の技能（pasta 系・画面の技能）はこの spec に当たらないので読んでいない。
- **骨の決め**: 押し出された行の節を送りの節の子のまま先頭へ並べ替え、`Arrangement.offset` で押し出しの直前の位置へ据え、`Visual.opacity` だけを毎フレーム下げる。押し出しの時刻は「送りの段の表」で字の塊の単位まで求める。起こしの口は `gate_time` に写しの印を OR で足す。wintf の自動の昇格は構造で禁じず、wintf の形の見分けに任せる。

### 10.2 wintf の自動の昇格（§7 の Research Needed の答え）

- **不透明度だけの更新も数える**: `world_visual.rs` の `fill_world_visuals` は `visual.is_changed()`（`opacity` を含む）で版を上げ、`updated = visible && (bump || transform 変化 || arrangement 変化)`。`promotion_round.rs` の `decide` はこの `updated` を `RuleState::step` へ渡し、`PROMOTE_COUNT=8`・`PROMOTE_WINDOW=1000ms` で候補にする。60Hz では 8 回目が約 117〜133ms。
- **上がる条件**: `promotion_shape.rs` の `check_shape` が、後に描く中身との重なり（`LaterContentOverlap`）・部分木の手動の持ち主・祖先の層（祖先の不透明度 1 未満・角丸や図形の切り抜き・まとめの節 `VisualGroup`）・`SOURCE_OVER` でない混ぜ方・描画面と祖先の矩形の切り抜きへの収まり（`OutOfBounds`）を見る。候補自身の不透明度は見ない（`AncestorAcc` は親までの積み重ね）。上がった後も毎回形を見直し、崩れれば同じ回に戻す。
- **上がったときの画素と切り抜き**: `placement.rs` の `owner_props` は `PlacementKind::Auto` の WUC の不透明度を 1.0 にし、`draw/builder.rs` の `TreeFrame::Segment` は持ち主自身から節と同じ命令（自分の `PushOpacity` を含む）を出す＝不透明度は自分の描画面の中で同じ D2D の層で描かれる。範囲は `cut` で親の描画面と祖先の矩形の切り抜きに切られる。後に描く中身と重ならないときだけ上がるので、奥に描く順も保たれる。
- **読み戻し**: `readback.rs` の `enqueue_surface_read` は上がった子孫（`Phase::Active` の自動の持ち主）の入れ物を前順に重ねて写す（テストの台 `tests/support/mod.rs` の `read_container`）。画素の檻から上がった行も見える。
- **含意**: 薄れている行を送りの節の子の先頭に置けば、繰り上がった行が重なるふつうの場面では `LaterContentOverlap` で上がらない。重ならない場面（空の行が繰り上がった等）では上がりうるが、画素・切り抜き・奥の順は wintf の約束で節のときと同じ。手当てとして構造で禁じる案（まとめの節の下に置く）は、薄れの間ずっと中間の層を 1 枚足すので採らずに設計の討議へ回した（design の OPEN QUESTION 1）。

### 10.3 そのほかの確かめ

- **bevy_ecs 0.20.1 の `insert_child`**: `insert_related` は、同じ親の子なら `collection_mut_risky().place(related, index)` で位置だけ動かす（`relationship/related_methods.rs`）。既にある子の並べ替えに使える。
- **`LineNodes::sync` の挿す位置**: `self.nodes.range(..line.index).count()`。薄れている行を子の先頭に置くなら、ここへ薄れている行の数を足す（薄れている行が無ければ今と同じ値）。
- **`SyncOutcome` は既存のテストが構造体の値で作る**（`viewbox_draw_nodes_tests.rs` に 5 か所）。欄を足すと既存のテストを書き換えることになるので、欄は足さず、台帳が消した節は `despawned` に数える。
- **`ResolvedBalloonText` の作り手は `actor_decoration.rs` の `resolve_with_background` の 1 か所**。欄を足すかぎり、この 1 行は brief の触るファイルの一覧の外でも避けられない（箱も同じ関数を通る。箱の定義は `areka_parsers::balloon::parse_str` で読まれる）。
- **起こしの口から台帳を読む道**: `gate_time` は `&TextLayerRuntime` しか持たず、`TextSurface` には `lines_mut`（可変）しか無い。`surface.rs` は一覧の外なので、`ActorRender` に写しの印を置き、提示の後と消去の腕で入れ直す形にした（design の OPEN QUESTION 5 に代案）。
- **描き手の中の同期は変えない**: `viewbox_draw_record.rs` の `sync_lines` と `viewbox_draw_render.rs` は一覧の外。結線層が `TextSurface::lines_mut()` で `LineNodes` に 1 フレームの入力を先に入れ、`LineNodes::sync`（一覧の内）がそれを取り出す形なら、どちらも触らない。
- **配置を少ない見える数でやり直せる**: `arrange_lines` は `frame_now` から見える数を数え、`LayoutEngine::layout_styled` に渡す。塊の時刻を渡せば、その塊までの字の配置が得られる。区切りの覚え（`BreakMemo`）の鍵は消した回数と項目の数なので、少ない見える数で呼んでも覚えは壊れない。`ScrollPlanner::resolve_position` は `round(block_offset × k)` の純関数。
- **手動の位置の読み口**: `PlaceScroll` の `manual` は非公開。`marker_visibility(..).down` が `manual.is_some()` と同じ値を返すが、矢印の答えを手動の判定に流用すると意味が崩れるので、`is_manual` を 1 関数足す（`scroll_marker.rs`）。
- **前のフレームの見える数**: 配置の覚え（`FrameMemo.key.visible`）が持つ。覚えを取り出す前に控えれば足りる（`PlaceScroll::last_visible` は使わない）。

### 10.4 形の比べ

| 形 | 3.2 奥 | 3.3 切り抜き | 7.4 片付け | 触るファイル | 採否 |
|---|---|---|---|---|---|
| 置き場 1: 送りの節の子のまま先頭へ並べ替え・`offset` で据え直し | 子の先頭＝描く行より前 | 描画面で切られる | `release` の部分木の消しに乗る | 一覧の内 | **採る** |
| 置き場 2: 描画面の持ち主の子・送りの節の前に薄れの節 | 送りの節より前 | 同じ | 差し込み口の区画の `release` に消しを足す（`surface.rs`） | 一覧の外 | 採らない |
| 薄れの節（押し出しごとに 1 つ）に不透明度を掛け、行の節をその子へ付け替える | 同じ | 同じ | 置き場による | 置き場による | 採らない（不透明度を書く節の数は減るが、付け替えの組み直しと、同時に外れた行の数が 1〜2 の場面での得が小さい） |

| 押し出しの時刻 | 4.1・定義（間合いに依らない） | 4.6 | 手間 | 採否 |
|---|---|---|---|---|
| 送りの段の表（塊ごとに配置をやり直す） | 満たす | 序数で持てば満たす | 塊が 2 つ以上の押し出しのフレームだけ塊の数 − 1 回 | **採る** |
| そのフレームで最後に現れた字 | 時刻の違う字が 2 つ以上のフレームで最大 1 フレームずれる | 満たす | 0 | 採らない（議題に残す） |
| フレームの時刻 | 満たさない | 満たさない | 0 | 採らない |

### 10.5 合成（`design-synthesis.md`）

- **一般化**: キーの値は `RevealMode`・`parse_reveal`・`DEFAULT_FADE` をそのまま使う（文法・既定・0 の正規化が要件 2 と一致する）。読めない値の記録の文だけ別にする。新しい値の型は作らない。
- **作るか使うか**: 節の不透明度（wintf の `Visual::set_opacity`）・並べ替え（bevy の `insert_child`）・起こしの口（`gate_time`）・読み戻し（`enqueue_surface_read`）はどれも既にある口を使う。新しく作るのは、薄れの台帳と、押し出しの許しと送りの段の表だけ。
- **削ったもの**: `actor_frame_whole.rs`・`run_text_phase` の変更（`gate_time` の中で閉じる）、`actor_scroll.rs` の変更（提示が `is_manual` で読む）、`SyncOutcome` の欄、薄れの節の層、昇格を禁じる仕組み、薄れている行の数の上限。

### 10.6 危険と手当て

- 不透明度の層の中の範囲に依らない宣言（`DrawRangeIndependent`）の描き直しは確かめられていない組み合わせ → 引き取りのときに印を外す（不透明度の変化はどのみち節の範囲全体を描き直すので手間は同じ）。
- 凍らせた命令の列が、字が現れるフェードの字の絵（`FadePictures` の絵）を参照したまま、絵の覚えから捨てられる → D2D の命令の列は使う資源の参照を持つので絵は生き続ける前提。画素の檻 21（現れる途中の字を含む行の押し出し）で固定する。
- 塊が多い押し出しのフレームの配置のやり直し → フレームが長く止まったときだけの山。台本の字の数に比例する上限で、今の「字が増えるたびに配置する」仕事をまとめて行うのと同じ重さ。
- 写しの印と台帳の食い違い → 書き手を `settle` と消去の腕の 2 か所に絞り、テスト 13・14 で起こしの答えを固定する。
