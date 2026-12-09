# Design Document: text-reveal-fade

## Overview

**Purpose**: 1 字ずつの表示で、字が現れる時刻から決めた長さをかけて透明から不透明へ変わる現れ方（フェード）を、ゴーストとバルーンの作者に届ける。既定は今と同じ「いきなり」で、バルーンのキー `text_reveal` か台本の `\![text,reveal,…]` を書いたときだけ効く。

**Users**: バルーンの作者はバルーンの `descript.txt`（または `surfaces.txt` の `balloon.*`ブレス）に 1 行書いて既定を決める。ゴーストの作者は台本の途中で切り替える。読み手は何もしない。

**Impact**: 文字の層（`areka-emo-text`）に「字ごとの現れ方」と「今のフレームでの不透明度」を足す。行の絵は今と同じ焼き方のまま、薄れている途中の字のある行だけ、行の絵を字の箱の境目で切り分けて切り分けごとの不透明度で置く。薄れている途中のあいだだけ文字の層のフレームを毎フレーム起こし、終われば待機の門を今と同じく閉じる。

この文書で使う語（`requirements.md` の語に足す分）:

- **切り分け**: 行の絵を、字の箱の境目（行の中の向きの整数の物理ピクセル）で切った矩形。行送りの向きは行の範囲いっぱい。1 つの切り分けは 1 字（同じ不透明度の隣どうしはまとめる）。
- **字の絵**: 薄れている途中の字のある行の、ホバーの帯を除いた行の絵（字・下線・印）。帯が無い行では今の行の絵と同じもの。
- **行の絵の覚え**: 薄れている途中の字のある行について、焼いた字の絵（と帯の絵）を行の中身が変わるまで持つ入れ物。焼いた絵は書き換えない。
- **起こしの口**: 「時間で変わる見た目が今あるか」を文字の層が 1 か所で答える関数。真のあいだ、文字の相が次の画面の更新を予約する。

### Goals

- 字の不透明度を「今のフレームの時刻・現れる時刻・フェードの長さ」だけの純関数で決め、見える字の数と同じフレームの時刻で使う（1 フレーム遅らせない）。
- 既定（指定なし）の画素・起こす時刻・行の記録の回数を今と 1 つも変えない。
- 色つきの字（絵文字）・選択肢・印・下線を、同じ規則で薄れさせる。
- 薄れ切った行が、フェードなしで描いた同じ行とバイトで一致する（跳ねない）。
- `balloon-scroll-fade`・`text-reveal-dance`・`talk-fast-forward`・`sakura-time-directives`・`text-ruby` が使う形（起こしの口・即座に不透明にする口・フェードさせない口・序数ごとの不透明度の読み口）を置く。

### Non-Goals

- 現れる時刻の決め方の変更、字が動く演出、押し出される行のフェード、`\c` やバルーンを閉じるときのフェード。
- 進める働き・`\_q` の区間の働きそのもの、ルビ・縦中横そのもの。
- 緩急の付いた薄れ方（dola の `apply_easing` は公開しない。線形だけ）。
- 字の節を行の節から分けて節の不透明度で薄れさせる形（下の「描き方の決め」で採らなかった案 C）。

## Boundary Commitments

### This Spec Owns

- 現れ方の語彙（`fade`・`fade,ミリ秒`・`none`）の読み取りと検査（バルーンのキー `text_reveal` と台本の `\![text,reveal,…]` で同じ関数）。
- 字ごとの現れ方（台本の指示が足された時点の値）と、台詞ごとの台本の指示、`\_q` 用の「フェードさせない」入切、進める働き用の「不透明の境目」の持ち方。
- 不透明度の純関数と、場所ごとの「薄れている途中の字」の列。
- 行の鍵（`LineKey`）の切り分けの欄、行の絵の覚え、切り分けを置く行の記録。
- フレームの全体の門の鍵の「薄れている途中の時刻」の欄と、起こしの口（`TextLayerRuntime::wants_next_frame`）。
- `\!` の受け取り手の表の行 `("text", Some("reveal"), TextLayer)` と見本、`doc/COMPAT_ARCHITECTURE.md` §8 の登記。
- `BalloonModel` の生文字列の欄 `text_reveal`（転記だけ）。

### Out of Boundary

- `RevealSchedule` の現れる時刻の式（`chunk_reveal_offsets`・`shift_after`）と `visible` の数え方。読むだけで変えない。
- 箱の当たり・見えている箱の一覧・バルーンを出す判断（`actor_box.rs`・`balloon_visibility_phase.rs`）。コードを変えず、変わらないことをテストで固定する。
- トークの終わりの時刻と時間切れ（`talk_lifecycle.rs`・`balloon_visibility_wait.rs`）。同上。
- wintf（`crates/wintf`）。節の不透明度・昇格の規則・描く範囲に依らない宣言の判定は今のまま使い、ソースを変えない。
- dola（`apply_easing` を含む）。
- `\_q`・進める働き・`\C` の働き。口だけ置く。
- 行の配置（`layout*.rs`・`canvas.rs`）。`PositionedGlyph` に序数の欄を足さない。

### Allowed Dependencies

- 依存の向き（強制）: `areka-parsers` → `areka-emo-text` → `areka-runtime` → `areka`。逆向きの import は足さない。
- `areka-emo-text` の中: 純粋層（`reveal_fade.rs`・`state_reveal_fade.rs`・`viewbox_fade.rs`）は windows 系のクレートと COM に触れない。COM 層（`viewbox_draw_fade.rs`）は純粋層の型を読む。結線層（`actor_fade.rs`）は純粋層と COM 層の口を呼ぶ。COM 層と純粋層から結線層を import しない。
- wintf は公開の型だけ（`VisualDrawContent`・`DrawRangeIndependent`・`D2D1DeviceContext::draw_bitmap` の不透明度と元の矩形・`TickWaker`）。
- `Cargo.toml`・`Cargo.lock` は変えない。依存のクレートは足さない。

### Revalidation Triggers

- `RevealMode` の語彙や既定の長さ（150ms）を変えるとき: §8 の登記・受け取り手の表の見本・`text-reveal-dance`（同じ `\![text,reveal,…]` に語を足す）。
- 切り分けの規則（境目の丸め・行送りの向きは行の範囲いっぱい）を変えるとき: `text-reveal-dance`・`text-ruby`（ルビの字が親文字の切り分けに入る前提）。
- 行の記録の道（`bake_tile`・行の絵を 1:1 に置く形）を変える spec: 行の絵の覚えと実 GPU の画素の檻（`tests/reveal_fade_pixels_test.rs`）を確かめ直す。同じウェーブの `idle-talk-growth` が `viewbox_draw.rs`・`viewbox_draw_record.rs` を直すときはここに当たる。
- `\C` を働かせて台本の先頭の `ClearAll` を出さなくする spec: 台本ごとに台本の指示を既定へ戻す約束（要件 3.4）を、その spec が `ClearAll` に代わる戻しで守る。
- `talk-fast-forward`: 進めた合図を配り終えた後、文字の相より前に `TextLayerRuntime::finish_fades` を呼ぶ。呼んだ後に届いた字は普通にフェードする。
- wintf の昇格の規則・節の更新の数え方を変える spec: フェードのあいだ行の節が毎フレーム更新される前提を確かめ直す。

## Architecture

### Existing Architecture Analysis

- 字が届くと `TextLayerState::apply_cue` が項目を足し、`RevealSchedule` が字ごとの現れる時刻を積む。字を足す所は `Text`・`Choice`・印の 3 か所で、どれも `extend_chunk` を通る。台本の先頭には必ず `ClearAll` が来て、台詞ごとの状態をそこで戻せる（`\C` は今は字句の名前だけで、どの台本にも `ClearAll` が前置される）。
- 1 フレームは、フレームの全体の門（`actor_frame_whole.rs`）→ 場所ごとの提示（`actor_present.rs`・配置の覚え `FrameMemo`）→ 行の集まりと鍵（`viewbox_diff.rs`）→ 鍵の変わった行だけ記録（`viewbox_draw_record.rs`）→ 行の節の同期（`viewbox_draw_nodes.rs`）と進む。行の節の中身は行の絵（`bake_tile` で焼いた絵を命令の列の中で整数の物理ピクセルへ `NEAREST_NEIGHBOR` で 1:1 に置く）。
- 起こしは `areka-runtime` の `run_text_phase` が、提示の後に次に現れる字の時刻へ予約する（`next_reveal`）。
- 配置は項目の順に字を置き、行を閉じた順に出す。見えている字の先頭から数えた序数は、行の字を行の順に並べた列の位置に等しい。字の箱（`PositionedGlyph::inline_pos`・`advance`）は行の中で昇順に並び、重ならない。
- wintf の節は、中身か `Visual` が変わると持ち主の描画の木を組み直し、差の範囲だけ描き直す。1 秒に 8 回以上更新される節は自分の描画面へ自動で上がる（3 秒静かなら戻る）。タイプライターで字が足される行の節は今も 50ms ごとに更新されている。

### 描き方の決め（案 A・B・C と採る形）

設計の段で実 GPU（Intel Arc Graphics）と WARP の読み戻しを 1 回ずつ撮った（数は `research.md`「設計の段の調べ」）。骨組みを決めたのは次の 3 つの事実である。

1. **色つきの字は筆の α を受けない**。既定の合成の色空間 `U8` の `DrawTextLayout`（`ENABLE_COLOR_FONT`）で、効果の筆の α を 0.5 にしても 0 にしても、既定の筆の α を 0.5 にしても、絵文字の画素の α は 255 のままだった（単色の字は 128 になる）。筆で薄れさせる形（案 A・B）は要件 5.1 を満たせない。筆を透明にして「その字を描かない行の絵」を作ることもできない（案 C の元の形の前提が崩れる）。
2. **焼いた絵を切って不透明度つきで置くのは画素どおり**。行の絵を 3 つの矩形に切って不透明度 1 で 1:1 に置くと、行の絵とバイトで一致した。1 つを不透明度 α で置くと、その矩形の画素は「行の絵の画素 × α」（誤差は 1 階調以内）、外は 1 画素も変わらなかった。色つきの字も同じに薄れる。
3. **wintf の毎フレームの仕事は、節を分けても変わらない**（wintf のコードの読み。実測ではない）。節の不透明度だけを変えても、節の中身を差し替えても、持ち主の描画の木の組み直し・差・範囲だけの描き直しが 1 回ずつ走る。字ごとに節を作る形は、150ms で消える節が 8 回目の更新（60Hz で約 130ms）で昇格の条件に届いて自分の描画面を作りかけ、節が消えるたびに全部の根の木を組み直す。自動で上がった持ち主は不透明度を自分の描画面の中で描くので、節に分けても毎フレームの描きは減らない。

| 案 | 形 | 5.1 色つきの字 | 9.1〜9.3 跳ね | 10.4 落ち着いた行 | 残る点 |
|---|---|---|---|---|---|
| A 毎フレーム焼き直す | 筆の α で薄れさせる | **満たせない**（事実 1） | 薄れ切った行は一致 | 満たす | — |
| B 行の絵を使い回して焼き直す | A の詰め | **満たせない** | A と同じ | 満たす | 前の命令の列が指す絵を書き換える危険 |
| C 字の節に分け節の不透明度で薄れさせる | 行の絵から字を抜き、字だけの節を重ねる | 字を抜く手が無い（事実 1）。切り分けを使えば満たせる | 切り分けを使えば満たす | 満たす | 短命の節と昇格の規則の食い違い・節の足し消しのたびの全部の根の組み直し・行の節の並びの数え直し・不透明度の層の下の「描く範囲に依らない宣言」は wintf に檻が無い |
| **採る形: 行の絵の切り分け** | 行の絵を今のまま 1 回焼き、字の箱の境目で切り分け、切り分けごとの不透明度で**行の節の命令の列**に置く | **満たす**（絵に不透明度を掛けるので字の種類に依らない） | **作りで満たす**（不透明度 1 の切り分けの和は行の絵そのもの。薄れ切った行は今の道で記録し直す） | 満たす（鍵の切り分けの欄が `None` の行は今の鍵と同じ） | 字の箱からはみ出したインクは隣の字の不透明度で現れる・ホバー中の行が薄れ切る瞬間の帯の上の 1 階調（下の「残る点」） |

採る形の根拠:

- **不透明度は絵に掛けるしかない**（事実 1）。要件 5.1 は色つきの字だけを「いきなり」にする縮退を許さない。
- **薄れ切った行が今の行の絵と同じ絵でなければ跳ねる**（要件 9）。同じ行の絵を切って置けば、α が 1 に近づいた先は行の絵そのものである。字を別に描いて重ねる形は、重なりと色つきの字でこの保証を持てない。
- **時間で変わる見た目の単位は「話している行の節」**。wintf の昇格の規則は、頻繁に更新され続ける節を自分の描画面へ上げる。今も字が足される行の節がその単位で、フェードはその更新を 20Hz から画面の更新の速さへ上げるだけである。150ms で消える字ごとの節はこの規則と寿命が合わない（事実 3）。
- **節の不透明度（`Visual::set_opacity`）は行の単位のフェードの口として残る**。`balloon-scroll-fade` は行の節の不透明度を時間で下げ、この spec の起こしの口と不透明度の関数を使う。

残る点（未解決として持つもの）:

- **字の箱からはみ出したインク**: 斜体・カーニング・合字で隣の字の箱へ入った画素は、隣の字の不透明度で現れる（最大でフェードの長さの間）。和文の等幅の字と絵文字では箱からはみ出さない。境目は行の中で昇順の字の箱から決まり、重ならない。
- **ホバー中の選択肢の行**: 帯を薄れさせない（要件 4.7）ため、薄れている途中だけ帯の絵と字の絵を分けて重ねる。帯の上の字の縁の画素は、薄れ切って今の 1 枚の行の絵へ戻る瞬間に最大 1 階調変わりうる（帯の上へ直に描くのと、透明へ描いてから重ねるのとで丸めが 1 回違う）。ポインターが薄れている途中の選択肢に乗っている間だけ起きる。
- **`text-reveal-dance` の動く字**: 切り分けに置き方の行列を足す（行の節の範囲を振れ幅だけ広げる）か、切り分けを自分の節へ出すかは、その spec の設計で決める。この spec の純粋層の出力（行ごとの字と不透明度の組）と行の絵の覚えは、どちらの形でもそのまま使える。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Parsers[areka-parsers]
        Model[BalloonModel text_reveal raw]
    end
    subgraph EmoTextPure[areka-emo-text pure layer]
        Mode[reveal_fade RevealMode and opacity]
        Sched[state_reveal_fade GlyphFades]
        Pieces[viewbox_fade pieces and LineKey fade]
    end
    subgraph EmoTextWiring[areka-emo-text wiring layer]
        Resolve[ResolvedBalloonText reveal]
        ActorFade[actor_fade line fades gate wake]
        Gate[actor_frame_whole PlaceFrame fade]
        Present[actor_present]
    end
    subgraph EmoTextCom[areka-emo-text COM layer]
        Rows[viewbox_draw_fade FadeRows]
        Record[viewbox_draw_record sync_lines]
        Nodes[viewbox_draw_nodes LineNodes]
    end
    subgraph Runtime[areka-runtime]
        Phase[scale_text run_text_phase]
        Ledger[consumer_ledger rows]
    end
    Wintf[wintf draw tree]

    Model --> Resolve
    Mode --> Resolve
    Mode --> Sched
    Sched --> ActorFade
    Resolve --> ActorFade
    ActorFade --> Gate
    ActorFade --> Present
    Present --> Rows
    Pieces --> Rows
    Rows --> Record
    Record --> Nodes
    Nodes --> Wintf
    ActorFade --> Phase
    Mode --> Ledger
```

**Architecture Integration**:

- Selected pattern: 今の「純粋な状態 → 鍵 → 鍵の変わった行だけ記録」の流れに、鍵の欄を 1 つずつ足す（門の鍵・行の鍵）。新しい流れは作らない。
- Domain/feature boundaries: 「どの字がどの不透明度か」は純粋層、「どの矩形をどの不透明度で置くか」は純粋層（`viewbox_fade.rs`）、「絵を焼いて置く」は COM 層、「いつ起こすか」は結線層の 1 関数と `run_text_phase` の 1 分岐。
- Existing patterns preserved: parser は転記だけ・解釈は文字の層（`writing_mode`・`budoux_newline` の先例）／`\!` は汎用のキャリアを名前で選ぶ（`\f` の先例）／配置の覚えの鍵に時間で変わる値を入れない／提示が読む値は門の鍵に足す／行の絵は書き換えない。
- New components rationale: 上限に近いファイル（`actor_present.rs` 925 行・`actor.rs` 883 行）に本体を置けないため、層ごとに 1 ファイルずつ足す（5 ファイル）。
- Steering compliance: GPU（D2D）で描く・時刻は丸めない・失敗は `error!`＋`Err`・ログ無しの失敗経路を作らない・外のクレートはそのまま使う。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 描画 | Direct2D（wintf の `D2D1DeviceContext::draw_bitmap`） | 焼いた字の絵の切り分けを不透明度つきで 1:1 に置く | 新しい API の束縛は要らない（不透明度と元の矩形の引数は今の包みにある） |
| 描画の木 | wintf（今の版・ソースは変えない） | 行の節の中身の差し替えと範囲だけの描き直し | `Visual::set_opacity` はこの spec では使わない |
| 時刻 | dola の `TimePoint`・`TimeSpan`・`TimeDelta` | 不透明度の計算 | `apply_easing` は使わない |
| 起こし | wintf の `TickWaker` | 薄れている途中の次の画面の更新の予約 | 今の `next_reveal` の予約と並ぶ |

## File Structure Plan

### Directory Structure

```
crates/areka-emo-text/src/
├── reveal_fade.rs               # 新: 現れ方の語彙（RevealMode）・引数の読み取り・バルーンのキーの解釈・不透明度の純関数
├── reveal_fade_tests.rs         # 新: 上のテスト
├── state_reveal_fade.rs         # 新: 字ごとの現れ方の列（GlyphFades）・台本の指示の腕・フェードさせない入切・不透明の境目・薄れている字の列
├── state_reveal_fade_tests.rs   # 新: 上のテスト（模擬時刻）
├── actor_fade.rs                # 新: 行ごとの字と不透明度の組・門の鍵の時刻・起こしの口・finish_fades の受け口
├── actor_fade_tests.rs          # 新: 上のテスト（門・起こし・見えている字の数が変わらないこと）
├── viewbox_fade.rs              # 新: 切り分けの計算（純粋）・行の鍵の切り分けの欄の型
├── viewbox_fade_tests.rs        # 新: 上のテスト
├── viewbox_draw_fade.rs         # 新: 行の絵の覚え（FadeRows）・帯の絵・切り分けを置く行の記録
└── viewbox_draw_fade_tests.rs   # 新: 上のテスト（記録の回数・覚えの寿命）
crates/areka-emo-text/tests/
└── reveal_fade_pixels_test.rs   # 新: 実 GPU の画素の檻（要件 9・5）
crates/areka-parsers/src/balloon/
└── text_reveal_tests.rs         # 新: キーの転記のテスト
crates/areka-runtime/src/
└── frame_text_fade_wake_tests.rs # 新: 文字の相の起こしのテスト
```

### Modified Files

- `crates/areka-parsers/src/balloon/model.rs` — 欄 `text_reveal_raw: Option<String>`・`with_text_reveal_raw`・読み口 `text_reveal_raw()`（`vertical_raw` と同じ形。`BalloonModel::new` の引数は変えない）。
- `crates/areka-parsers/src/balloon/parse.rs` — `get_raw(merged, "text_reveal")` を `with_text_reveal_raw` で重ねる 2 行。`mod.rs` にテストの宣言。
- `crates/areka-emo-text/src/lib.rs` — `pub mod reveal_fade;` の宣言。層の検査の 2 つの一覧（`PURE_SOURCES`・`SOURCES_OUTSIDE_THE_PURE_SCAN`）へ新しいソースとテストのファイルを全部載せ（windows 系のクレートと `wintf::com` に触れないファイルは `PURE_SOURCES`、COM 層の `viewbox_draw_fade.rs` とそのテストは `SOURCES_OUTSIDE_THE_PURE_SCAN`）、`PURE_SOURCES` の母数の数（今 94）を載せた数だけ増やす。この一覧と数の行は、ソースファイルを足す spec が必ず直す台帳で（ウェーブ C39 でこの席を持つのはこの spec だけ）、要件 1.4 の「書き換えない」の外に置く。
- `crates/areka-emo-text/src/state.rs` — `RevealSchedule` に欄 `fades`、`extend_chunk` に現れ方の引数、`TextLayerState` に台本の指示と入切の 2 欄、`apply_cue` の `Custom` の腕に `\![text,reveal,…]` の 1 腕、`ClearAll` の腕で 2 欄を戻す、子の宣言（合わせて 20 行ほど）。
- `crates/areka-emo-text/src/actor.rs` — `ResolvedBalloonText` に欄 `reveal: RevealMode`（2 行）。
- `crates/areka-emo-text/src/actor_decoration.rs` — `resolve_with_background` で `RevealMode::resolve(model)` を入れる 1 行。
- `crates/areka-emo-text/src/actor_present.rs` — 子の宣言と、描き手を回す直前の `set_line_fades` の呼び出し（合わせて 5 行以内）。
- `crates/areka-emo-text/src/actor_frame_whole.rs` — `PlaceFrame` に欄 `fade: Option<TimePoint>` と、その 1 行の組み立て・`into_owned` の 1 行。
- `crates/areka-emo-text/src/viewbox.rs` — 子の宣言と再公開。
- `crates/areka-emo-text/src/viewbox_diff.rs` — `LineKey` に欄 `fade: Option<LineFade>`（`LineKey::new` は `None`）。操作は `viewbox_fade.rs` に置く。
- `crates/areka-emo-text/src/viewbox_draw.rs` — 子の宣言、`ViewboxExecutor` に欄 `fade_rows`・`line_fades`、`request_clear`・`set_compose_mode` で覚えを空にする各 1 行。
- `crates/areka-emo-text/src/viewbox_draw_record.rs` — `sync_lines` に、鍵へ切り分けを入れる 1 呼び出し・記録の閉包の分岐・同期の後の覚えの片付けの 1 呼び出し。`bake_tile`・`target_props` を兄弟のファイルから呼べる見え方にする。**`record_line_with` と `bake_tile` の本体は変えない**。
- `crates/areka-runtime/src/frame/scale_text.rs` — `run_text_phase` に起こしの口を読む 3 行。
- `crates/areka-runtime/src/frame.rs` — `frame_text_fade_wake_tests.rs` の宣言（`frame_receiver_wake_tests.rs` の宣言の隣）。
- `crates/areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs` — 行と見本を 1 つずつ。
- `crates/areka/src/mcp/check_script_judge_tests.rs` — `\![text,reveal,…]` を「知らない命令」と答えないテストを 1 件足す（既存のテストは変えない）。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に 1 行。

`.kiro/steering/structure.md` の `areka-emo-text` の主要ファイルの節へ新しい 5 ファイルを足すのは、完了の段（`/kiro-complete` の文書の同期）で行う。

`actor_box.rs`・`layout*.rs`・`canvas.rs`・`viewbox_draw_nodes.rs`・`viewbox_draw_render.rs`・wintf・dola・`Cargo.toml`・`Cargo.lock` は変えない。同じウェーブの `idle-talk-growth` と重なりうるのは `viewbox_draw.rs` と `viewbox_draw_record.rs` の数行だけである。

`roadmap.md` のウェーブ C39 の一覧（この spec の触るファイル）に無く、この設計で触ることになったファイルは `crates/areka-emo-text/src/actor_decoration.rs`（1 行）・`crates/areka-emo-text/src/viewbox.rs`（子の宣言）・`crates/areka-parsers/src/balloon/mod.rs`（テストの宣言）・`crates/areka-runtime/src/frame.rs`（テストの宣言）・`crates/areka/src/mcp/check_script_judge_tests.rs`（テスト 1 件）である。同じウェーブのほかの spec の触るファイルとは重ならない。`idle-talk-growth` へは、emo-text の 2 つ（`actor_decoration.rs`・`viewbox.rs`）も「この spec の着地の後に回す」ファイルに入ることを申し送る。

## System Flows

### 1 フレーム（薄れている途中の字があるとき）

```mermaid
sequenceDiagram
    participant Phase as run_text_phase
    participant Gate as frame whole gate
    participant Present as present_actor
    participant Fade as actor_fade
    participant Exec as ViewboxExecutor
    participant Rows as FadeRows
    participant Tree as wintf draw tree

    Phase->>Gate: present_frame at frame_now
    Gate->>Fade: gate_time per place
    Fade-->>Gate: Some frame_now while fading
    Gate->>Present: key differs so present
    Present->>Fade: line_fades from state and memo lines
    Fade-->>Present: per line glyph opacities
    Present->>Exec: set_line_fades then render
    Exec->>Exec: collect lines and set key fade
    Exec->>Rows: record fading line
    Rows-->>Exec: command list placing pieces
    Exec->>Tree: replace line node content
    Phase->>Fade: wants_next_frame
    Fade-->>Phase: true while fading
    Phase->>Phase: TickWaker wake
```

- 門の鍵の時刻・行の鍵の切り分け・切り分けの不透明度は、どれも同じ `frame_now` から同じ関数で決まる。見える字の数も同じ `frame_now` で決まるので、字が現れたフレームにその時刻の不透明度で描かれる（要件 4.5）。
- 行の絵の覚えに同じ中身の行があれば焼かずに置き直す。字が足されて行の中身が変わったフレームだけ焼く（今のタイプライターと同じ回数）。
- 最後の字が薄れ切ったフレームでは、門の鍵の時刻が `None` に変わるので 1 回提示し、その行は今の道（行の絵 1 枚を全体に置く）で記録し直される。次のフレームから門が閉じ、起こしの口は偽を返す（要件 10.3）。

### 字の一生

```mermaid
stateDiagram-v2
    [*] --> Pending: 字が足される
    Pending --> Fading: 現れる時刻になる かつ 現れ方がフェード
    Pending --> Settled: 現れる時刻になる かつ 現れ方がいきなり
    Fading --> Settled: フェードの長さが経つ
    Fading --> Settled: finish_fades
    Pending --> Settled: finish_fades の後に現れる時刻になる
    Fading --> [*]: 消去
    Settled --> [*]: 消去
    Pending --> [*]: 消去
```

- `Settled` から `Fading` へ戻る矢印は無い。置き直しで現れる時刻が後ろへずれた字は、不透明の境目より前なら 1 のまま（要件 6.4）、境目より後ならずれた時刻から決まる（要件 8.4）。
- 「現れ方」は字が足された時点の台本の指示で決まり、指示が無い字は描く時点のその場所の既定（バルーンのキー）に従う。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 指定なしは「いきなり」 | RevealMode・ResolvedBalloonText | `RevealMode::default`・`RevealMode::resolve` | — |
| 1.2 | 既定は今と同じ画素 | LineKey の切り分けの欄・行の記録 | 欄が `None` なら今の `record_line_with` をそのまま通る | — |
| 1.3 | 既定は今と同じ起こし | 門の鍵・起こしの口 | `gate_time` が `None`・`wants_next_frame` が偽 | — |
| 1.4 | 既存のテストを書き換えない | 全部 | 既存の型は欄を足すだけ・公開の関数の引数を変えない | — |
| 2.1 | `text_reveal,fade` は 150ms | RevealMode | `parse_reveal`・`DEFAULT_FADE` | — |
| 2.2 | `text_reveal,fade,150` | RevealMode | `parse_reveal` | — |
| 2.3 | `text_reveal,none` | RevealMode | `parse_reveal` | — |
| 2.4 | `balloon.*`ブレスにも書ける | BalloonModel・ResolvedBalloonText | 箱も同じ `balloon::parse` と `resolve_with_background` を通る | — |
| 2.5 | 定義ごとの値 | ResolvedBalloonText | 欄 `reveal`（場所ごと） | — |
| 2.6 | 読めない値は警告して「いきなり」 | RevealMode | `RevealMode::resolve` の `warn!` | — |
| 2.7 | 長さ 0 は「いきなり」と同じ | RevealMode | `parse_reveal` が `Instant` に正規化 | — |
| 2.8 | 上限なし | RevealMode | 長さは `u32` のミリ秒をそのまま `TimeSpan` へ | — |
| 2.9 | 小文字の完全一致 | RevealMode | `parse_reveal` | — |
| 3.1 | `\![text,reveal,fade]` | GlyphFades | `apply_reveal_tag` | — |
| 3.2 | `\![text,reveal,fade,ミリ秒]` | GlyphFades | `apply_reveal_tag` | — |
| 3.3 | `\![text,reveal,none]` | GlyphFades | `apply_reveal_tag` | — |
| 3.4 | 台詞の終わりまで | TextLayerState | `ClearAll` の腕で台本の指示を戻す | — |
| 3.5 | 全スコープ・全場所に効く | TextLayerState | 台本の指示は場所でなく `TextLayerState` に 1 つ | — |
| 3.6 | 足された時点で固定 | GlyphFades | `extend_chunk` が字の列に現れ方を積む | — |
| 3.7 | 引数の誤りは無視して警告 | GlyphFades | `apply_reveal_tag`（空回しの写しでは黙る） | — |
| 3.8 | `check_script` が知らない命令と言わない | 受け取り手の表 | `CANONICAL_ROWS` の行 | — |
| 4.1 | 不透明度は時刻と長さだけから | RevealMode | `fade_opacity` | 字の一生 |
| 4.2 | 現れる時刻より前は描かない | RevealSchedule | `visible`（変えない） | — |
| 4.3 | 経過に比例（線形） | RevealMode | `fade_opacity` | — |
| 4.4 | 長さが経てば不透明 | RevealMode・LineKey | `fade_opacity` が 1・欄が `None` に戻る | 1 フレーム |
| 4.5 | 1 フレーム遅らせない | actor_fade | `line_fades` を `visible` と同じ `frame_now` で呼ぶ | 1 フレーム |
| 4.6 | 複数の字が違う不透明度で同時に | 切り分け | `fade_pieces`（字ごとの切り分け） | — |
| 4.7 | 下線・印は字と同じ・ホバーの帯は薄れない | FadeRows | 字の絵（下線・印を含む）を切り分け、帯の絵は不透明度 1 で全体に置く | — |
| 4.8 | 模擬時刻で同じ答え | 全部の純粋層 | 時刻は引数だけ | — |
| 5.1 | 普通の字・絵文字・選択肢・印 | GlyphFades・FadeRows | 同じ序数の列・絵に不透明度を掛ける | — |
| 5.2 | 縦書きと横書き | 切り分け | `fade_pieces` の向き | — |
| 5.3 | 普通のバルーンと箱 | ResolvedBalloonText・actor_fade | 場所ごとに同じ道 | — |
| 5.4 | 装飾付きの字 | FadeRows | 字の絵は今の装飾のまま焼く | — |
| 5.5 | ルビは親文字に従える形 | GlyphFades | `RevealSchedule::opacity_of`（序数ごとの読み口） | — |
| 6.1 | 進めたら即座に不透明 | GlyphFades | `finish_fades` | 字の一生 |
| 6.2 | `\_q` の区間はフェードさせない | TextLayerState | `set_instant_section` | — |
| 6.3 | 2 つの形と決定論テスト | TextLayerState・TextLayerRuntime | `finish_fades`・`set_instant_section` | — |
| 6.4 | 不透明になった字を下げない | GlyphFades | 不透明の境目 | 字の一生 |
| 7.1 | 見えている字に数える | （変えない） | `RevealSchedule::visible` を読む 3 か所はそのまま | — |
| 7.2 | 薄れている選択肢も押せる | （変えない） | 当たりの写しは配置の結果から | — |
| 7.3 | 時間切れの数え始めをずらさない | （変えない） | トークの終わりは台本の再生時間から | — |
| 7.4 | トークの終わりを変えない | （変えない） | `\![text,reveal,…]` は長さ 0 の汎用のキャリア | — |
| 8.1 | `\c` では薄れさせずに消す | FadeRows・GlyphFades | 消去で列と覚えを空にする | 字の一生 |
| 8.2 | 閉じた・隠れた後は起こさない | actor_fade | `gate_time`・`wants_next_frame` が見えない差し込み口を数えない | — |
| 8.3 | 送りの後も続く | 切り分け | 切り分けは送りを含まない区画の座標 | — |
| 8.4 | 置き直しの後の時刻から | GlyphFades | 不透明度は毎回 `times` から求める | — |
| 8.5 | 前の台詞のために起こさない | GlyphFades | `ClearAll` で列が空 | — |
| 9.1 | 薄れ切った行は全部描いた答えと一致 | 行の記録 | 欄が `None` の行は今の道で記録し直す | 1 フレーム |
| 9.2 | 周りの落ち着いた字が揺れない | FadeRows | 不透明度 1 の切り分けは字の絵の画素そのまま | — |
| 9.3 | 境目で位置・形・色がずれない | FadeRows | 同じ字の絵を切って置く | — |
| 9.4 | 実 GPU の画素のテスト | reveal_fade_pixels_test | — | — |
| 10.1 | 薄れている途中は毎フレーム描く | 門の鍵・LineKey | `PlaceFrame.fade`・`LineKey.fade` が毎フレーム変わる | 1 フレーム |
| 10.2 | 毎フレーム起こす | 起こしの口 | `wants_next_frame`→`TickWaker::wake` | 1 フレーム |
| 10.3 | 薄れ切ったら 1 回描いて門を閉じる | 門の鍵 | `PlaceFrame.fade` が `None` に戻る | 1 フレーム |
| 10.4 | 落ち着いた行は描き直さない | LineKey | 欄が `None` の行の鍵は変わらない | — |
| 10.5 | 後の spec が使える口 | 起こしの口 | `wants_next_frame` に条件を足す | — |
| 11.1 | 1 コマの予算 | FadeRows | 覚えから置き直す（焼かない） | — |
| 11.2 | 測って `research.md` に残す | 測りのタスク | Performance の節 | — |
| 11.3 | 超えたら直す | 測りのタスク | Performance の節 | — |
| 12.1 | §8 の登記 | doc | `doc/COMPAT_ARCHITECTURE.md` | — |
| 12.2 | 受け取り手の表と見本 | 受け取り手の表 | `CANONICAL_ROWS`・`samples` | — |
| 12.3 | 決定論テスト | Testing Strategy | — | — |
| 12.4 | 較正 | Testing Strategy | — | — |
| 12.5 | 依存を足さない | File Structure Plan | — | — |
| 12.6 | 1,000 行 | File Structure Plan | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| RevealMode（`reveal_fade.rs`） | emo-text 純粋層 | 現れ方の語彙・読み取り・不透明度の関数 | 1.1, 2.1–2.3, 2.6–2.9, 4.1, 4.3, 4.4, 4.8 | dola の時刻 (P0)・BalloonModel (P0) | Service |
| GlyphFades（`state_reveal_fade.rs`） | emo-text 純粋層 | 字ごとの現れ方・台本の指示・口 2 つ・薄れている字の列 | 3.1–3.7, 4.2, 4.6, 5.1, 5.5, 6.1–6.4, 8.1, 8.4, 8.5 | RevealSchedule (P0)・RevealMode (P0) | Service, State |
| 切り分け（`viewbox_fade.rs`） | emo-text 純粋層 | 行の字の箱と不透明度から切り分けを出す・行の鍵の欄 | 4.6, 5.2, 8.3, 10.1, 10.4 | LineKey (P0)・PositionedGlyph (P0) | Service |
| actor_fade（`actor_fade.rs`） | emo-text 結線層 | 行ごとの字と不透明度の組・門の時刻・起こしの口 | 1.3, 4.5, 5.3, 6.3, 8.2, 10.1–10.3, 10.5 | GlyphFades (P0)・FrameMemo の行 (P0) | Service |
| FadeRows（`viewbox_draw_fade.rs`） | emo-text COM 層 | 行の絵の覚え・帯の絵・切り分けを置く記録 | 1.2, 4.7, 5.1, 5.4, 9.1–9.3, 11.1 | ViewboxExecutor (P0)・wintf の `draw_bitmap` (P0) | Service, State |
| BalloonModel の `text_reveal` | parsers | 生文字列の転記 | 2.1–2.4 | — | State |
| 文字の相の起こし（`scale_text.rs`） | runtime | 起こしの口を読んで次の画面の更新を予約 | 10.2, 10.3 | `wants_next_frame` (P0) | — |
| 受け取り手の表の行 | runtime | `\![text,reveal,…]` の担当を文字の層と登記 | 3.8, 12.2 | `reveal_fade::TEXT_COMMAND` (P1) | — |

### emo-text 純粋層

#### RevealMode（`reveal_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 現れ方の語彙と、バルーンのキー・台本の指示の共通の読み取り、不透明度の純関数 |
| Requirements | 1.1, 2.1, 2.2, 2.3, 2.6, 2.7, 2.8, 2.9, 4.1, 4.3, 4.4, 4.8 |

**Responsibilities & Constraints**

- 語彙は `fade`・`fade,ミリ秒`・`none` の 3 形。名前は小文字の完全一致。ミリ秒は ASCII の数字だけの並びで、`u32` に収まる値（符号・空白・単位・小数は読めない値）。余分な引数があれば読めない値。
- 長さ 0 は `Instant` に正規化する（`Fade` の長さは必ず 0 より大きい）。
- `RevealMode::resolve` は、キーが無ければ記録なしで `Instant`、読めなければ値を含む `warn!` を残して `Instant`（`WrapMode::resolve` と同じ姿勢）。
- 不透明度は `(frame_now − reveal_at) ÷ length` を `f64` で割って `f32` に落とす。時刻は丸めない。

**Dependencies**

- Inbound: ResolvedBalloonText・GlyphFades・受け取り手の表 — 語彙と関数 (P0)
- Outbound: `areka_parsers::balloon::BalloonModel::text_reveal_raw` — 生文字列 (P0)
- External: dola の `TimePoint`・`TimeSpan` (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// `\![text,…]` の命令の名前と、現れ方の第 1 引数。
pub const TEXT_COMMAND: &str = "text";
pub const REVEAL_ARG: &str = "reveal";
/// 長さを書かない `fade` のフェードの長さ。
pub const DEFAULT_FADE: TimeSpan = TimeSpan::from_millis(150);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealMode {
    #[default]
    Instant,
    /// 長さは 0 より大きい。
    Fade(TimeSpan),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealParseError {
    Missing,
    UnknownName,
    BadLength,
    ExtraArgs,
}

/// 現れ方の名前から後ろの引数（`["fade", "150"]` など）を読む。
pub fn parse_reveal(args: &[&str]) -> Result<RevealMode, RevealParseError>;

impl RevealMode {
    /// バルーンのキー `text_reveal` の生文字列（`fade,150` など）を `,` で分けて読む。
    pub fn resolve(model: &BalloonModel) -> RevealMode;
}

/// `None` はまだ現れていない。`Some(1.0)` は落ち着いた字。`Some(0.0..1.0)` は薄れている途中。
pub fn fade_opacity(frame_now: TimePoint, reveal_at: TimePoint, mode: RevealMode) -> Option<f32>;
```

- Preconditions: なし（どの入力でも答えを返す）。
- Postconditions: `frame_now == reveal_at` かつ `Fade` なら `Some(0.0)`。経過が長さ以上なら `Some(1.0)`。`Instant` は現れる時刻以降いつも `Some(1.0)`。
- Invariants: 同じ入力から同じ `f32` のビット。`frame_now` について減らない。

#### GlyphFades（`state_reveal_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 字ごとの現れ方（台本の指示）と不透明の境目を現れる時刻の列の隣に持ち、薄れている途中の字の列を答える |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 4.2, 4.6, 5.1, 5.5, 6.1, 6.2, 6.3, 6.4, 8.1, 8.4, 8.5 |

**Responsibilities & Constraints**

- `RevealSchedule` の欄として、現れる時刻の列と同じ寿命で持つ（消去で一緒に空になる）。指示の無い台詞では列は空のまま（既定の状態と等しい）。
- 字を足す 3 か所（`Text`・`Choice`・印）は同じ `extend_chunk` を通るので、選択肢と印の字も同じ序数の列に乗る。
- 字に積む値は「台本の指示（あれば）」で、無い字は描く時点でその場所の既定を引く。フェードさせない入切が立っている間に足された字は `Instant` を積む。
- 台本の指示と入切は `TextLayerState` に 1 つ（場所をまたぐ）。`ClearAll` の腕で両方を戻す。
- 不透明の境目は場所ごと。`finish_fades` が全部の場所で「今ある字の数」まで進める。境目より前の字は、現れる時刻を過ぎていればいつも 1。
- 引数の誤りは今の指示を保ち、`warn!`（命令の引数と理由）を残す。空回しの写し（`rehearsal`）では黙る。

**Dependencies**

- Inbound: `apply_cue`（state.rs）・actor_fade (P0)
- Outbound: RevealMode (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface

```rust
impl RevealSchedule {
    /// 薄れている途中の字（序数, 不透明度）を序数の昇順で返す。`default` はその場所の既定。
    pub fn fading(&self, frame_now: TimePoint, default: RevealMode)
        -> impl Iterator<Item = (usize, f32)> + '_;
    /// 薄れている途中の字が 1 つでもあるか。
    pub fn has_fading(&self, frame_now: TimePoint, default: RevealMode) -> bool;
    /// 字 `ordinal` の不透明度（まだ現れていなければ `None`）。ルビなど、親の字に従う描きが読む。
    pub fn opacity_of(&self, ordinal: usize, frame_now: TimePoint, default: RevealMode) -> Option<f32>;
}

impl TextLayerState {
    /// 今までに届いた全部の場所の字を、現れた時点で完全に不透明にする（進める働きの口）。
    pub fn finish_fades(&mut self);
    /// 立っている間に足す字をフェードさせない（`\_q` の区間の口）。`ClearAll` で下りる。
    pub fn set_instant_section(&mut self, on: bool);
}
```

- Preconditions: `fading` の `frame_now` は提示に使うフレームの時刻。
- Postconditions: `fading` が返す不透明度は 1 未満。返す字は `visible(frame_now)` より前の序数だけ。`finish_fades` の後、その時点までに届いた字は `fading` に現れない。
- Invariants: 既定が `Instant` で台本の指示が無い場所では、`has_fading` は時刻の列を読まずに偽を返す（要件 1.3 の手間）。

##### State Management

- State model: `GlyphFades { runs: Vec<(usize, Option<RevealMode>)>, opaque_until: usize }`（`runs` は現れ方が変わった序数と値の並び。`None` は場所の既定に従う）。`TextLayerState { reveal_override: Option<RevealMode>, instant_section: bool }`。
- Persistence & consistency: 台詞の中だけの状態。`clear_content` で `GlyphFades` を既定へ戻す。`ClearAll` で `reveal_override` と `instant_section` を戻す。
- Concurrency strategy: UI スレッドだけ（今の `TextLayerState` と同じ）。

**Implementation Notes**

- Integration: `apply_cue` の `Custom` の腕で、印・`\f` より前に名前 `text`・第 1 引数 `reveal` を選ぶ。合わない `\![text,…]` は今と同じく読み飛ばす（後の spec が腕を足せる）。
- Validation: 模擬時刻のテスト（Testing Strategy の 4〜6）。
- Risks: 薄れている字を探す範囲は「見えている字の末尾から、いちばん長いフェードの長さだけ前」まで。時刻の列が減らない並びであることに頼る（`shift_after` は順を保つ）。

#### 切り分け（`viewbox_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 行の字の箱と字ごとの不透明度から、行の範囲を埋める切り分けの並びを決める |
| Requirements | 4.6, 5.2, 8.3, 10.1, 10.4 |

**Responsibilities & Constraints**

- 入力は、行の字の列（`inline_pos`・昇順）・行の原点・拡大率 k・書字方向・行の範囲（`PxRect`・送りを含まない区画の座標）・薄れている途中の字（行の中の番号と不透明度）。
- 境目: 字 j（j ≥ 1）の境目は `((原点の行の中の向き + inline_pos_j) × k)` を最も近い整数へ丸めた物理ピクセル。行の範囲の内側へ収め、前の境目より小さくしない。先頭の字の切り分けは行の範囲の始まりから、最後の字の切り分けは行の範囲の終わりまで。行送りの向きは行の範囲いっぱい。
- 同じ不透明度で隣り合う切り分けは 1 つにまとめる。幅 0 の切り分けは出さない。
- 薄れている途中の字が 1 つも無ければ `None`（行の鍵は今と同じ値になる）。
- 切り分けは重ならず、和は行の範囲に等しい。

**Dependencies**

- Inbound: FadeRows・`sync_lines` (P0)
- Outbound: `LineKey`・`PxRect`・`PositionedGlyph`・`WritingMode` (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// 1 行の薄れている途中の字（行の番号と、行の中の字の番号・不透明度）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineGlyphFade {
    pub line: usize,
    pub glyphs: Vec<(usize, f32)>,
}

/// 切り分け 1 つ（矩形と不透明度。不透明度はビットで比べる）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FadePiece {
    pub rect: PxRect,
    pub opacity_bits: u32,
}

/// 行の鍵の切り分けの欄（行の範囲を埋める並び）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LineFade {
    pieces: Vec<FadePiece>,
}

pub(crate) fn fade_pieces(
    glyphs: &[PositionedGlyph],
    origin: (f32, f32),
    k: f32,
    mode: WritingMode,
    range: PxRect,
    fading: &[(usize, f32)],
) -> Option<LineFade>;

impl LineKey {
    pub(crate) fn set_fade(&mut self, fade: Option<LineFade>);
    pub(crate) fn fade(&self) -> Option<&LineFade>;
    /// 切り分けの欄を除いて同じ鍵か（同じ字の絵を使えるか）。
    pub(crate) fn same_picture(&self, other: &LineKey) -> bool;
}
```

- Postconditions: 返す切り分けに不透明度 1 未満のものが 1 つ以上ある。全部が 1 なら `None`。
- Invariants: 同じ入力から同じ並び。

### emo-text 結線層

#### actor_fade（`actor_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 場所の状態と配置の結果から行ごとの字と不透明度の組を作り、門の鍵の時刻と起こしの口を答える |
| Requirements | 1.3, 4.5, 5.3, 6.3, 8.2, 10.1, 10.2, 10.3, 10.5 |

**Responsibilities & Constraints**

- `line_fades`: `RevealSchedule::fading` の序数を、配置の覚えの行（`FrameMemo` の `lines`）の字の数の累計で（行の番号, 行の中の番号）へ直す。配置は見えている字を項目の順に置き、行を閉じた順に出すので、序数は行の字を行の順に並べた位置に等しい。薄れている途中の字が無ければ確保せずに空を返す。
- `gate_time`: その場所の差し込み口が見えていて、薄れている途中の字があれば `Some(frame_now)`、それ以外は `None`。配置の覚えの鍵（`FrameKey`）には入れない（配置を毎フレームやり直さない）。
- `wants_next_frame`: 見えている差し込み口を持つ場所のどれかに薄れている途中の字があれば真。場所の集まりと判定は `gate_time` と同じ関数から導く（提示されない場所〔潰れた場所・描画面を作れなかった場所〕のために起こしだけが続くことを作りで防ぐ）。**時間で変わる見た目を足す後の spec は、この関数に自分の条件を足す**（`run_text_phase` は変えない）。
- 場所の既定は `layout_input` の `ResolvedBalloonText::reveal` から引く。解けていない場所は薄れている字が無いものとして扱う（提示もされない）。

**Dependencies**

- Inbound: `present_actor`・`place_frame`・`run_text_phase` (P0)
- Outbound: GlyphFades・`ViewboxExecutor::set_line_fades`・wintf の `Visual`（差し込み口の見え） (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
pub(super) fn line_fades(
    state: &ActorTextState,
    default: RevealMode,
    frame_now: TimePoint,
    lines: &[PositionedLine],
) -> Vec<LineGlyphFade>;

pub(super) fn gate_time(
    runtime: &TextLayerRuntime,
    place: &PlaceKey,
    slot_visible: Option<bool>,
    frame_now: TimePoint,
) -> Option<TimePoint>;

impl TextLayerRuntime {
    /// 時間で変わる見た目が今あるか（真のあいだ、文字の相が次の画面の更新を予約する）。
    pub fn wants_next_frame(&self, world: &World, frame_now: TimePoint) -> bool;
    /// 今までに届いた字を即座に不透明にする（`TextLayerState::finish_fades` へ渡す）。
    pub fn finish_fades(&mut self);
}
```

- Postconditions: `gate_time` が `Some` を返したフレームの次に `None` を返すフレームでは、門の鍵が変わるので 1 回提示される。
- Invariants: 既定が `Instant` で台本の指示が無いとき、3 つの関数は確保も時刻の列の走査もしない。

**Implementation Notes**

- Integration: `present_actor` は配置の覚えを決めた直後、描き手を回す直前に `render.executor.set_line_fades(line_fades(…))` を呼ぶ（`set_compose_mode` を呼んでいる所の隣）。`place_frame` は `fade: gate_time(…)` を 1 欄足す。
- Validation: 序数と行の対応は、`\_l`・選択肢・印・文節の折り返しを含む台本で、行の字を順に並べた列が届いた字の見えている先頭に等しいことをテストで固定する。
- Risks: 配置が項目の順を変える spec が入ると対応が崩れる。上のテストが赤になる。

### emo-text COM 層

#### FadeRows（`viewbox_draw_fade.rs`）

| Field | Detail |
|-------|--------|
| Intent | 薄れている途中の字のある行の字の絵を覚え、切り分けを不透明度つきで置く命令の列を記録する |
| Requirements | 1.2, 4.7, 5.1, 5.4, 9.1, 9.2, 9.3, 11.1 |

**Responsibilities & Constraints**

- `apply_fades`: `sync_lines` が集めた行のうち、`set_line_fades` で渡された行について `fade_pieces` を求めて鍵に入れる（下線の寄せを鍵に入れる今の所の隣）。
- `record_fade_line`: 鍵に切り分けの欄がある行の記録。行の絵の覚えに、切り分けの欄を除いて同じ鍵の行があればその絵を使う。無ければ今の `line_draw` と `bake_tile` で焼いて覚える。命令の列の中では、今と同じく変換を恒等に戻し、切り分けごとに `draw_bitmap(絵, 切り分けの矩形, 不透明度, NEAREST_NEIGHBOR, 絵の中の同じ矩形)` で置く。不透明度 0 の切り分けは置かない。
- ホバーの帯のある行: 帯だけを焼いた帯の絵と、帯を除いて焼いた字の絵（字・下線・印。ホバーの文字の色は効果の筆のまま）を別に持ち、帯の絵を不透明度 1 で行の範囲に置いてから字の絵の切り分けを置く。帯の無い行の字の絵は今の行の絵と同じ焼き方である。
- 覚えの寿命: その行が薄れている途中の字を持つ間だけ。行の鍵の切り分けの欄が `None` に戻ったフレーム（その行は今の `record_line_with` で記録し直される）・行が集まりから消えたフレーム・消去（`request_clear`）・合成の色空間の替わり・記録の失敗で捨てる。**焼いた絵は書き換えない**（前の命令の列が指していても画素は変わらない）。
- 描く範囲に依らない宣言は今と同じ判定（印の絵を描かず、絵の形の字形を持たない行）。切り分けは 1:1・整数の物理ピクセル・`SOURCE_OVER` のまま。
- 行の範囲が装置の絵の最大の寸を超える行は、今の区切り（`row_tiles`）ごとに焼き、切り分けと区切りの交わりを置く。

**Dependencies**

- Inbound: `sync_lines`（viewbox_draw_record.rs）・`present_actor`（`set_line_fades`） (P0)
- Outbound: `ViewboxExecutor::line_draw`・`bake_tile`・`row_tiles`・`target_props` (P0)、切り分け (P0)
- External: wintf の `D2D1DeviceContext::draw_bitmap`（不透明度と元の矩形の引数） (P0)

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface

```rust
impl ViewboxExecutor {
    /// このフレームの行ごとの薄れている途中の字を渡す（空なら今と同じ道）。
    pub(crate) fn set_line_fades(&mut self, fades: Vec<LineGlyphFade>);
    /// 集めた行の鍵に切り分けの欄を入れる。
    pub(super) fn apply_fades(&mut self, specs: &mut [LineSpec], input: &LineInput);
    /// 切り分けの欄のある行を記録する。
    pub(super) fn record_fade_line(
        &mut self,
        spec: &LineSpec,
        input: &LineInput,
        pull: Option<((f32, f32), f32)>,
    ) -> Result<RecordedLine, TextLayerError>;
    /// このフレームで切り分けの欄を持たなかった行の覚えを捨てる。
    pub(super) fn retire_fade_rows(&mut self, specs: &[LineSpec]);
}
```

- Preconditions: `set_line_fades` は `render_styled_in` の直前に毎フレーム呼ぶ（渡さなかったフレームは空として扱う）。
- Postconditions: 切り分けの不透明度が全部 1 の並びを置いた結果は、字の絵を全体に置いた結果とバイトで同じ。
- Invariants: 切り分けの欄が `None` の行は、この部品を 1 行も通らない。

##### State Management

- State model: `FadeRows { rows: BTreeMap<usize, FadeRow> }`、`FadeRow { key: LineKey（切り分けの欄は None）, ink: Vec<(PxRect, ID2D1Bitmap1)>, band: Vec<(PxRect, ID2D1Bitmap1)>, range_independent: bool }`。
- Persistence & consistency: `ViewboxExecutor` の欄。描き手（`ActorRender`）を捨てれば一緒に消える（拡大率・装置の替わり）。
- Concurrency strategy: UI スレッドだけ。

**Implementation Notes**

- Integration: `sync_lines` の記録の閉包で、鍵に切り分けの欄があれば `record_fade_line`、無ければ今の道。同期の後に `retire_fade_rows`。`DrawStats::line_records` は今と同じく記録の回数を数える（薄れている間は毎フレーム増える）。
- Validation: Testing Strategy の 10・14〜18。
- Risks: 同時に覚える絵は薄れている途中の字のある行の数（普通 1〜2 行）だけ。消去と行の落ち着きで必ず捨てるので、台詞をまたいで残らない（同じウェーブのメモリの調べの席に映る伸びを作らない）。

### parsers・runtime・文書

- **BalloonModel の `text_reveal`**（2.1–2.4）: `get_raw(merged, "text_reveal")` を `with_text_reveal_raw` で重ねる。値は kv の読みが `,` でつないだ生文字列（`text_reveal,fade,150` は `fade,150`）。検査も既定も持たない。箱の定義は `split_brace` が同じ `balloon::parse` へ渡すので、普通のバルーンと同じに転記される。
- **文字の相の起こし**（10.2, 10.3）: `run_text_phase` は `present_frame` の後、`runtime.wants_next_frame(world, frame_now)` が真なら `TickWaker::new().wake()`。今の `next_reveal` の予約はそのまま残す（薄れている途中でない間の次の字はそこで起きる）。
- **受け取り手の表**（3.8, 12.2）: `CANONICAL_ROWS` に `(areka_emo_text::reveal_fade::TEXT_COMMAND, Some(REVEAL_ARG), TextLayer)`、`samples` に `vec!["reveal", "fade", "150"]`。担当は runtime の 12 の受け口の外なので、一致の檻は「どの受け口にも届かない」側で通る。表に無い `\![text,ほか]` は担当なしのまま。
- **§8 の登記**（12.1）: 項目「字の現れ方（`text_reveal`・`\![text,reveal,…]`）」に、値の綴り（`fade`・`fade,ミリ秒`・`none`・小文字の完全一致・ミリ秒は単位を書かない整数）、既定（指定なしは「いきなり」・`fade` だけなら 150ms）、持続（キーはバルーンの定義ごと・台本の指示はその台本の終わりまでで全スコープに効く）、線形であること、正典に無い areka 独自の演出であること（SSP は知らない命令・知らないキーとして読み飛ばす）を書く。

## Data Models

### Domain Model

- **現れ方**（値）: `RevealMode`。`Instant` か `Fade(長さ)`。
- **字の現れ方の決まり方**: 字に積んだ台本の指示（あれば）→ 無ければ、その字を描く場所の既定（`ResolvedBalloonText::reveal`）。`\_q` 用の入切が立っている間に足した字は `Instant`。
- **不透明度**（導出）: 不透明の境目より前の字は 1。それ以外は `fade_opacity(frame_now, 現れる時刻, 現れ方)`。
- 不変条件: 現れ方の列の長さは現れる時刻の列の長さを超えない。不透明の境目は 0 以上、字の数以下。どれも消去で 0・空に戻る。

### Data Contracts & Integration

- バルーンのキー: `text_reveal,fade`／`text_reveal,fade,150`／`text_reveal,none`（`descript.txt` と `balloon.*`ブレスで同じ）。
- 台本: `\![text,reveal,fade]`／`\![text,reveal,fade,150]`／`\![text,reveal,none]`。汎用のキャリア（名前 `text`・引数 `["reveal", …]`）で届く。長さ 0 の合図なので、台本の再生時間を変えない。

## Error Handling

### Error Strategy

- 読めない値は縮退して続ける（落とさない）。記録は必ず残す。
  - バルーンのキー: `warn!`（値を含む）＋「いきなり」。
  - 台本の指示: `warn!`（引数と理由）＋今の現れ方を保つ。空回しの写しでは出さない（本番の適用が出す）。
- 描画の失敗（絵を作れない・命令の列を作れない）は今の行の記録と同じ扱い: 起きた所で `error!` を 1 行残して `Err`、覚えた鍵と行の絵の覚えを捨て、次のフレームで全部の行を記録し直す。`run_text_phase` は今と同じく次の画面の更新を予約する。
- panic する経路は足さない。

### Monitoring

- `debug!`: 台本の指示の適用（スコープ・現れ方）。
- `DrawStats::line_records`（今ある数）で、薄れている間の行の記録の回数と、既定で回数が変わらないことを観測する。

## Testing Strategy

どのテストも模擬時刻を与える（実時間で待たない）。各テストは、規則を 1 つ外すと赤になることを確かめてから緑にする（外す規則を括弧に書く）。

### 純粋層（`reveal_fade_tests.rs`・`state_reveal_fade_tests.rs`・`viewbox_fade_tests.rs`・`text_reveal_tests.rs`）

1. `fade_opacity`: 現れる時刻で 0・長さの半分で 0.5・長さが経てば 1・現れる前は `None`・`Instant` は現れた時刻から 1（較正: 経過を 1 フレームぶん引くと、現れる時刻のフレームが `None` になり赤）。4.1, 4.3, 4.4, 4.5, 4.8
2. `parse_reveal` の表: `fade`→150ms・`fade,150`・`fade,0`→`Instant`・`none`・`Fade`・`fade,-1`・`fade,abc`・`fade,150ms`・`fade,150,x`・空・`fade,4294967296`（較正: 大小文字を無視する比べにすると `Fade` の行が赤）。2.1, 2.2, 2.3, 2.7, 2.8, 2.9
3. `RevealMode::resolve`: キー無しは記録 0 行で `Instant`、読めない値は `warn!` 1 行で `Instant`（`log-capture-kit`）。parsers 側は `text_reveal,fade,150` が生文字列 `fade,150` で転記され、`balloon.*`ブレスの本体でも同じに読めること。普通のバルーンが `fade`・箱が `none` の定義で、同じ台本の字が場所ごとに別の現れ方になること（較正: 読めない値で `warn!` を出さないと記録が 0 行で赤。既定を場所ごとでなく文字の層に 1 つ持つと箱の字もフェードして赤）。1.1, 2.4, 2.5, 2.6
4. 台本の指示: 指示の後に足した字だけがフェード・足した後で指示を変えても前の字は変わらない・別のスコープと箱の場所の字にも効く・`ClearAll` で既定へ戻る・誤った引数は今の指示を保ち `warn!` 1 行・空回しの写しでは 0 行（較正: `ClearAll` で戻すのをやめると次の台詞の字がフェードして赤）。3.1–3.7
5. 薄れている字の列: 間隔 50ms・長さ 150ms で `fading` が 2〜3 字を違う不透明度で返す・選択肢と印の字も同じ列に乗る・置き直し（`apply_origin_notice`）の後はずれた時刻から決まる・`Clear`／`ClearAll` の後は空（較正: 不透明度を `visible` と別の時刻で求めると数が合わず赤）。4.2, 4.6, 5.1, 8.1, 8.4, 8.5
6. 口 2 つ: `finish_fades` の後は薄れている字が 0・その後に置き直しで時刻をずらしても 0 のまま・`finish_fades` の後に届いた字はフェードする／`set_instant_section(true)` の間に足した字は現れる時刻から 1・下ろした後の字はフェードする（較正: 不透明の境目を見ないと、置き直しの後に不透明度が下がって赤）。6.1–6.4, 5.5（`opacity_of` が同じ値を返す）
7. `fade_pieces`: 横書きと縦書き・先頭と最後の切り分けが行の範囲の端まで・同じ不透明度はまとまる・全部 1 は `None`・切り分けの和が行の範囲（較正: 境目を丸めずに切り捨てると期待の矩形とずれて赤）。4.6, 5.2

### 結線層（`actor_fade_tests.rs`・`frame_text_fade_wake_tests.rs`）

8. 序数と行の対応: `\_l`・選択肢・印・文節の折り返しを含む台本で、`line_fades` の指す字がその序数の字と同じ文字である（較正: 累計を 1 行ずらすと別の字を指して赤）。4.5, 5.1
9. 門: 薄れている間は `unchanged` が偽、薄れ切ったフレームを 1 回提示した次のフレームは真。隠れた差し込み口の場所は `gate_time` が `None`（較正: `PlaceFrame` の欄を外すと、薄れている間に `unchanged` が真になり赤）。8.2, 10.1, 10.3
10. 既定の道: キーも指示も無い台本で、行の記録の回数（`DrawStats::line_records`）と配置の作り直しの回数が、字が足されたフレームの数と同じ（較正: 切り分けの欄にいつも値を入れると記録の回数が増えて赤）。1.2, 1.3, 10.4
11. 見えている字の数と当たり: 同じ台本・同じ時刻で、フェードありとなしの `visible_glyphs`・箱の見えている字の数・選択肢の当たりの写しが同じ。薄れている途中の選択肢の行が当たりの写しにある（較正: 見えている字を不透明度 1 の字だけで数えると、薄れている途中の時刻で数が合わず赤）。7.1, 7.2
12. 起こし（runtime）: 薄れている間は `run_text_phase` が次の画面の更新を予約し、薄れ切ったフレームの後は予約しない。既定では今のテスト（`frame_receiver_wake_tests.rs`）と同じ予約だけ。台本の指示の有無でトークの終わりの時刻が同じ（較正: 起こしの分岐を外すと、薄れている間の予約が無く赤）。1.3, 7.3, 7.4, 8.2, 10.2, 10.3
13. 受け取り手の表: `\![text,reveal,fade,150]` を文字の層の担当と答え、runtime の 12 の受け口のどれにも届かない（`samples` に足した見本を今の一致の檻が回す）。`check_script` は知らない命令と答えない（`crates/areka/src/mcp/check_script_judge_tests.rs`。較正: 表の行を外すと知らない命令の診断が出て赤）。3.8, 12.2

### 実 GPU の画素（`tests/reveal_fade_pixels_test.rs`・WARP は使わない）

14. 薄れ切った行: フェードありで薄れ切った後の面が、`none` で同じ時刻まで進めた面とバイトで一致（横書き・縦書き・拡大率 1.0 と 1.25・箱の場所）。9.1, 5.2, 5.3
15. 薄れている途中: 落ち着いた字の切り分けの画素は `none` の面とバイトで一致。薄れている字の切り分けの画素は「`none` の面の画素 × 不透明度」と 1 階調以内（位置と形は同じで不透明度だけが違う）。絵文字・装飾付きの字（色・太字）・選択肢の下線・印を含む見本（較正: 1 字ぶんずらした切り分けを渡すと落ち着いた字の一致が赤）。4.6, 4.7, 5.1, 5.4, 9.2, 9.3
16. 全部描いた答え: 薄れている途中と薄れ切った直後のフレームを、送りと範囲だけの描き直しを挟んだ後で、同じ状態を新しく付けた区画の最初の合成と比べてバイトで一致（`visual_tree_answer_test.rs` の型）。8.3, 9.1, 9.2, 9.4
17. ホバーの帯: 薄れている途中の選択肢にホバーを当てたフレームで、帯の画素（字のインクの無い所）が不透明度 1 のまま。薄れ切った後は `none`＋同じホバーの面とバイトで一致。4.7, 9.1
18. 既定: 既存の実 GPU の画素のテストを書き換えずに通す。`text_reveal,none` を明示した面がキー無しの面とバイトで一致。1.2, 1.4

### Performance

19. 1 フレームの文字の層の時間（`present_frame` と wintf の `PostLayout`・`PreRenderSurface`・`RenderSurface`）を、フェードあり（150ms・間隔 50ms）となしで採る（下の節）。11.1–11.3

## Performance & Scalability

- 目標: 薄れている途中の 1 フレームの文字の層の時間が 1 コマの予算（約 16ms）に収まる（要件 11.1）。見込みは、字が足されたフレームの今の時間（debug・実 GPU で中央値 0.8〜1.7ms）を超えない。薄れている間のフレームは、配置の覚えに当たり、行の絵を焼かず、命令の列の記録（切り分けの数だけの `draw_bitmap`）と wintf の範囲だけの描き直しだけを行う。
- 測り方（要件 11.2）: `balloon-text-visual-tree` の「行の絵の手間の測り」と同じ（使い捨ての測り・debug・実 GPU・同じ台詞・拡大率 4 つ・横書きと縦書き・フェードありとなしを交互に）。CPU の時間を採否に使うので、測りのタスクの中だけ排他の机を持つ。機械・測り方・数を `research.md` に残す。測りの道具は本線に残さない。
- 超えたとき（要件 11.3）: まず薄れている間の `line_draw`（行の TextLayout と効果の焼き直し）が走っていないこと（覚えに当たっていること）を確かめ、次に切り分けの数と wintf の描き直しの範囲を見る。予算を超えたまま完了にしない。
- 話している間の CPU: 薄れている間は画面の更新ごとに文字の層が動く（待機の門の外）。最後の字が薄れ切れば今と同じく止まる。
- wintf の昇格: 薄れている間、話している行の節は毎フレーム更新されるので、自分の描画面へ自動で上がりうる（今も 50ms ごとの更新で条件を満たしうる）。上がっても画素は変わらない（wintf の約束）。

## Open Questions / Assumptions

設計の議論で確かめる点。どれも、書いた仮定で設計を組んである。

1. **描き方の骨組み**。仮定: 行の絵の切り分けを行の節に置く形を採り、字ごとの節（案 C）は採らない。`text-reveal-dance` の動く字を「切り分けに行列を足す」か「切り分けを節へ出す」かは、その spec の設計で決める。
2. **字の箱からはみ出したインク**。仮定: 隣の字の不透明度で現れてよい（斜体・カーニングのある欧文だけ・最大でフェードの長さの間）。
3. **ホバー中の選択肢の行**。仮定: 薄れている途中だけ帯の絵と字の絵を分ける。薄れ切る瞬間、帯の上の字の縁が最大 1 階調変わりうるのを許す。
4. **`\_q` の口の形**。仮定: 入切の口（`set_instant_section`）。長さ 0 の塊（瞬間に出る字）はフェードの対象のまま（まとめて同時に薄れて現れる）。
5. **キーの既定を引く時点**。仮定: 描く時点（台詞の途中でバルーンが替わると、薄れている途中の字の長さも替わる。影響は最大でフェードの長さの間）。
6. **進める働きの口の約束**。仮定: `finish_fades` は呼んだ時点までに届いた字に効く。`talk-fast-forward` は進めた合図を配り終えてから呼ぶ。
7. **読めないキーの記録の場所**。仮定: 文字の層の `warn!`（`writing_mode`・`budoux_newline` と同じ。parser は転記だけ）。
8. **数の書き方**。仮定: ASCII の数字だけ・`u32` のミリ秒に収まる範囲（約 49.7 日）・余分な引数は読めない値。
9. **隠れている差し込み口**。仮定: 起こしにも門の鍵にも数えない（見えるようになったフレームは差し込み口の見えの欄で提示される）。
10. **同じウェーブの `idle-talk-growth` との重なり**。`viewbox_draw.rs`・`viewbox_draw_record.rs` に数行ずつ足す。相手が同じ所を直すときは、相手の brief の取り決めどおり申し送る。
