# 要件と今のコードの差の分析: seriko-script-triggers

- 調べた日: 2026-12-23。元にした木は `4ad02a2`（ソースは `main` の `e501787` と同じ）。
- 対象: `requirements.md`（未承認の下書き）。この文書は選択肢と材料を並べる。採る案は要件の話し合いと設計で決める。
- 行番号は上の木のもの。パスの頭の `crates/` は省く。
- 印: **欠**＝今のコードに無い／**有**＝今ある物で足りる／**制約**＝今の作りが選び方を縛る／**未知**＝測るか設計で調べる。

## 0. 要点

1. `\i[ID番号]` は、読み手の腕 1 つと受け手の表の 1 行で seriko まで届く。運び方は `\j`・`\v` と同じで、`compile.rs` は変えなくてよい。
2. `\e` の知らせは、ふつうの合図にすると `\e` だけの台本で副作用が出る。バルーンの時間切れが測り直しになり、`yen-e` を使わないゴーストの見え方が変わる（要件 8.5 に反する）。合図にしない運び方も比べた（3.2）。
3. 今の開始の関数をそのまま使うと、検体 `emily4` の看板で要件 7.2・7.3 を満たさない。待ち 0 のコマ 1 つの排他のアニメーションを、`exclusive` の判定が「始まった瞬間に終わっている」と見るためである。SSP の測り（M2・M3）とも違う（2.4）。
4. 今の作り直し `refresh` は、`never` と抽選だけのシェルでは何もせずに戻る。そこを通す設計では、`\i` の絵が次の刻みまで出ない（2.3）。
5. 名前は `keyframe-definition` の `AnimationKeyframes::name` を seriko の表へ写せば引ける。同 spec の実装はまだ `main` に無い（2.6）。

規模は M、危うさは中と見る（7 章）。

### 確かめ方

3 と 4 は、読むだけでなく動かして確かめた。リポジトリの外の写しで `TopPlays::start`・`LoopRuntime::refresh`・`tick_into` を直に呼んだ。写しは、Linux で組むために画像の読み手の 1 行と可視性だけを変えてある。リポジトリのソースは変えていない。

| 操作（`never`＋`exclusive`・待ち 0 のコマ 1 つを 60 と 61 に置いた面だけのシェル） | 結果 |
|---|---|
| `AnimationTable::is_continuous()` | `false` |
| 同じ時刻に 60、61 の順で `start` | 60 と 61 の両方が再生の表に入った |
| 61 の絵が残っている所で 60 を `start` | 61 の絵が残った |
| 再生の表に 60 を入れて、始めた時刻で `refresh` | 指令は出ない |
| その後の刻み | 指令が 1 件出た |

## 1. 今の流れ

```
台本の文字列
  → lexer（角括弧つきのタグ）→ decode（Instruction）
  → compile の scan（CueSheet・時刻は起点からの隔たり）
  → drive（最初の刻みで起点を押す）→ dola の CuePlayer（時刻の来た合図を全部の受け口へ配る）
  → SerikoSink → seriko の受信箱（刻みと同じ列）→ actor.rs の dispatch_message
  → LoopRuntime（再生の表）→ DisplayCommand → UI
```

| 段 | 今の動き | 根拠 |
|---|---|---|
| `\i[…]` の読み | 知らないタグの印を付けた `Raw` | `areka-parsers/src/sakura/decode.rs:351`・`:450-457` |
| 裸の `\i` | 同じく `Raw` | `decode.rs:478-481` |
| `Raw` の行き先 | 合図を作らず `warn!`（`raw_ignored`） | `areka-sakura/src/compile.rs:445-453` |
| `\e` の読み | `Instruction::End` | `decode.rs:250` |
| `\e` の行き先 | 走査を抜けるだけで、合図を出さない | `compile.rs:293` |
| 名前つきの合図の受け口 | `\p`・`bind`・`bind-noevent` だけを拾う | `areka-seriko/src/actor.rs:498-560` |
| `never` | 呼ばれるだけの相手として表に載る | `areka-seriko/src/table.rs:345` |
| `yen-e` | `debug!` を残して載せない | `table.rs:377-385` |
| `animation*.name` | `interval`・`option`・`pattern` 以外なので、記録なしで飛ばす | `areka-parsers/src/shell/decode.rs:520-556` |

合図は発火の時刻 `fire_time`（起点＋隔たり）を持つ。seriko の `\s` と着せ替えは、これを出来事の時刻に使う（`actor.rs:657`・`actor_bind.rs:36`）。`\i` も同じ値を使えば、1 フレームの途中の時刻をそのまま再生の始まりにできる（要件 9.2）。

`\s[20]\i[61]` は、2 つの合図が同じ時刻に同じ順で届く（`dola/src/cue/runtime.rs` の `tick` は、時刻の来た合図を全部続けて配る）。受信箱も先入れ先出しなので、`\i` を当てる時点で面は 20 に替わっている（要件 1.2・1.3 は**有**）。表示の指令は `\s` と `\i` で 1 件ずつ、計 2 件になる。`\s` の後に `\![bind]` を書いた台本と同じ形である。UI が 2 件の間でフレームを描くと、看板の無い絵が 1 フレーム見えうる（**未知**。今の `\s` と着せ替えの組にも同じことが言える）。

## 2. 詳しく調べた点

### 2.1 書かれた `\e` と、`\e` の無い末尾の見分け

- `CompiledTalk::end` では見分けられない。`\e` も、末尾まで読んだ台本も `TalkEndReason::Ended` になる（`compile.rs:158`・`:525`）。
- `scan` の `Instruction::End | Instruction::Quit => break`（`compile.rs:293`）を 2 つに分ければ、`\e` に着いたことだけを控えられる。最初の `\e` で走査が止まるので、要件 5.2 は**有**。
- 中断では、残りの合図を配らずに再生機を落とす（`areka-sakura/src/drive.rs` の `on_close`）。`\e` の前で止まった台本では知らせが出ない（要件 5.6 は**有**）。
- `\z` は今も知らないタグなので、範囲外の決めはそのままで成り立つ。

### 2.2 `\e` だけの台本・`\i` だけの台本

今の決まり:

- 合図が 1 つも無い台本は、空の台本の表になる。`drive` は最初の刻みを待たずに、すぐ終わりを知らせる（`drive.rs:298-303`）。このとき受け口へは何も配らない。
- 合図が 1 つでも在れば、頭に全消去 `ClearAll` を置く（`compile.rs:495-500`）。
- この 2 つはテストが固定している（`compile_sheet_tests.rs:331`・`drive_lifecycle_tests.rs:15`）。

**`\e` だけの台本に、合図として知らせを入れると起きること**:

1. `ClearAll` が付き、前の台詞が消える。置く条件から知らせだけの表を外せば防げる。
2. `ClearAll` を外しても、受け口は「トークが始まった」と見る。
   - `BalloonLifecycleSink` は最初の合図で `TalkStarted` を送る（`areka-runtime/src/talk_lifecycle.rs:326`）。受け手は、立っていた時間切れの期限を捨て、台本の待ち時間の指定を既定へ戻し、利用者の中断の掛け金を外す（`balloon_visibility_decision.rs:116-138`）。前の台詞のバルーンは長く残る。
   - `NoUserBreakCueSink` も始まりと終わりを送る（`user_break_cue.rs:166`）。
   - seriko と文字の層は、トークの終わりの知らせを受ける（`actor_sink.rs:54`・`areka-emo-text/src/sink.rs:81-87`）。
   - これは `yen-e` を持たないシェルでも起きる。要件 8.5 と合わない。
3. 終わりの知らせが、最初の刻みまで（多くて約 16 ミリ秒）遅れる。要件 5.10 の「終わりを知らせる時機を変えない」と合わない。

**3 は、最初の刻みを待つ限り、運び方を替えても残る**。トークは最初の刻みで初めて時刻を知る（`drive.rs:328` の `on_tick`）ので、`\e` だけの台本は終わる時点で時刻を持たない。選べるのは次の 3 つである。

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| E1 | `\e` だけの台本は最初の刻みを待ち、その時刻で知らせて終わる | 時刻は「台本が `\e` に着いた時刻」の定義どおり | 終わりが多くて 1 刻み遅れる。要件 5.10 に例外が要る。`yen-e` を使わないゴーストでも遅れる |
| E2 | dispatcher が最後に見た刻みの時刻を、起こすときに渡す | 終わりは今と同じくすぐ | 起こす口の引数が増える。時刻は最大 1 刻み前の値になる |
| E3 | 起こさない（仮定 A9 の別の案） | 何も変えない | 「`\e` が来た時」の字面から外れる。`\e` だけを返すゴーストで `yen-e` が動かない |

**空の表になる台本は `\e` だけではない**。`\0\e`・`\*\e`・知らないタグだけの台本も空になる（`compile.rs` の各腕）。`sakura-time-critical` は `\t\e` も空にすると決めた。要件 5.4 の「文字も命令も無く」がどこまでを指すかを決める必要がある。

**`\i` だけの台本**（`\i[61]\e`）は、合図が 1 つ在るので `ClearAll` が付き、前の台詞が消える。`\s[5]\e` や `\![bind,…]\e` と同じ動きである。要件はこの場合に触れていない。

### 2.3 `\i` を seriko で始める道

使える部品:

| 部品 | 働き | 根拠 |
|---|---|---|
| `TopPlays::start` | 排他の門 → 前の時計の控え → 頭から再生 → 止めた `always` の印を消す → 排他なら相手を止める。呼び出しの `start` が通る道 | `areka-seriko/src/looper_calls.rs:176-222` |
| `LoopRuntime::refresh` | 出来事の時刻 `at` まで引き金と働きのコマを当て、始まった再生の頭のコマを同じ指令に載せる | `looper_refresh.rs:45-307` |
| `catch_up` | 替える前に、今の面を `at` まで進める | `looper_refresh.rs:312-325` |

`\i` は「`at` まで進める → `TopPlays::start(番号, at)` → 頭のコマを置く」の順になる。`refresh` は `called`（呼び出しで始まった番号）の頭のコマを既に置いている（`looper_refresh.rs:139-243`）ので、始める番号を 1 つ受け取る口を足せば同じ道に載る。合図より後の刻みを先に処理していた場合も、`now = max(at, 直前の刻み)`（`:52`）の絵を出す決まりがそのまま効く。

要件ごとの当たり:

- 1.4・1.5・1.6・1.8・7.1・7.5 は、`TopPlays::start` を通せば呼び出しの `start` と同じ扱いになる（**有**）。`exclusive` の相手の判定は自分を除く（`table_options.rs:51`）ので、7.5 も成り立つ。
- 同じ時刻に同じ番号をもう一度始める `\i[61]\i[61]` は、どちらでも絵が変わらない。`run_calls` の中の 2 度目の止め（`calls.rs:92`）は `TopPlays::start` の外にある。

**落とし穴 1（制約）**: `refresh` は `is_continuous()` が偽の表で何もせずに戻る（`looper_refresh.rs:85-87`）。真になるのは、`always`・3 語の引き金・着せ替えが要る組み合わせ・動く部品のどれかが在るときだけで（`table.rs:644-646`）、`never` と `random` は数えない。`emily4` は別の面に `always` と `runonce` を持つので真になる。`never` だけのシェルでは、始めた再生の絵が次の刻みまで出ない。1 フレーム遅らせない決まり（brief の Constraints）に反するので、`\i` のときはこの門を通さない。判定のテストには、`never` だけのシェルを必ず入れる。

**落とし穴 2（制約）**: `refresh` は、面が無いと `None` で戻る（`looper_refresh.rs:88-95`）。記録は出ない。要件 3.1・3.2 の警告は、`refresh` より前で `ScopeStates::surface_of`（`state.rs:704`）と表を引いて出す。

**記録**: 着せ替えが無効な `bind+…` を `\i` で指すと、始めた直後に進行が止め、`info!` を残す（`looper_play.rs` の `advance_top_plays`）。`start` と同じ扱いなので要件 1.8 と合う。要件 3.1 の警告の対象かどうかは、要件に書いていない。

### 2.4 `exclusive` と、待ち 0 のコマ 1 つのアニメーション

`emily4` の surface20 は、`animation60`〜`67`・`70`〜`75` の 14 本を `interval,never`＋`option,exclusive` で持つ（検体の `shell/master/surfaces.txt` 114〜169 行目）。`animation66` のほかは、待ち 0 のコマ 1 つである。

今の判定では、この形のアニメーションは一度も「再生中」にならない。

- `frame_at` は、最後のコマに着いた再生を `FinishedResidual` にする（`timeline.rs:121-122`）。コマが 1 つで待ちが 0 なら、始めた時刻に着く。
- 排他の判定 `playing_at` は `Pending` と `Active` だけを再生中と数える（`looper_exclusive.rs:28-38`）。
- `holder_at`（後から来た相手を止める）も `settle`（残っている絵を消す）も、この判定の上にある（`:40`・`:47`・`:115`）。

SSP の測り（`.kiro/specs/completed/seriko-animation-options/research.md` §8.5）との違い:

| 台本 | SSP | 今の関数をそのまま使ったとき |
|---|---|---|
| `\i[63]\i[66]` を続けて | 66 は始まらない（M2） | 66 も始まる |
| 63 が残っている所で、別の台本の `\i[64]` | 64 の看板だけ（M1 の測り） | 63 の絵が欄に残る。64 は番号が大きいので上に描かれ、見た目では気付きにくい |
| 逆の順（64 の後に 63） | 測っていない。M1・M3 からは 63 だけになる見込み | 64 の絵が上に残り、63 が隠れる |
| 63 が残っている所で `\i[66]` | 63 の絵が消える（M3） | 消える（66 はコマが 5 つあり再生中になる） |

`doc/COMPAT_ARCHITECTURE.md` §8 の「`exclusive`」の節は「看板を `\i` で出し替える使い方がこれに頼る」と書く。要件 7.2・7.3 は、今のままでは検体で満たせない。`emily4` は、看板を持つ面を出したまま別の看板へ替える（`aya_mouse.dic:277` は、看板をダブルクリックしたときに `\s[20]\i[…]` で 63・70〜75 のどれかを出す）。大きい番号の後に小さい番号が選ばれると、前の看板が上に残る。実機の確かめで見える差である。

直し方の候補:

| 案 | 中身 | 影響 |
|---|---|---|
| X1 | `playing_at` で、始めた時刻ちょうどは再生中と数える | 抽選・引き金・呼び出しの全部に効く。要件の「`exclusive` の決まりは変えない」と、既存のテストの期待を確かめ直す |
| X2 | 台本から始める道だけ、始めた直後の `settle` と同じ時刻の門を別の引数で強める | ほかの開始は変わらない。同じ `exclusive` に 2 通りの判定が残る |
| X3 | 今のまま。要件 7.2・7.3 を「再生の長さが 0 より長いとき」に限る | SSP と違う。`emily4` の看板の出し替えで見え方が崩れる |

X1 では、pattern定義の `start` で同じ時刻に始まる相手も止まるようになる。M2 は台本の `\i` での測りで、pattern定義の呼び出しは測っていない。

### 2.5 `\e` を受けるスコープと、`yen-e` を始める道

**スコープ**: `ScopeStates::current_surfaces(Slot::Shell)` が、知っている全部のスコープと今の面を昇順に返す（`state.rs:448-465`）。面が在るものだけを回せば、要件 5.1 の「表示している全部のスコープ」になる。隠したスコープは `None` なので外れる。

知らせに載せるスコープは、`\e` の時点の今のスコープにしない方がよい。`ScopeGate` は、番号が上限を越えるスコープの合図を seriko へ渡さない（`areka-runtime/src/scope_cue.rs:127-135`・`:157-161`）。`\p[上限を越える番号]…\e` の台本で、ほかのスコープの `yen-e` まで起きなくなる。A7 の別の案（`\e` のときのスコープだけ）を採る場合は、逆に今のスコープが要る。

**始める道**: 2 つの作り方を比べる。

| | Y1: 引き金の語にする | Y2: 知らせのときだけ直に始める |
|---|---|---|
| 形 | `LoopTrigger` に `yen-e` の種類を足し、`Armed::next_starts_into`（`trigger.rs:158`）へ「今回の `\e` の時刻」を渡す | `TopPlays::start` と部品の同じ口を、`yen-e` の番号ごとに呼ぶ |
| 再生中なら続ける（5.7） | `Armed::commit` の再生中の判定がそのまま使える（`trigger.rs:232`） | 自分で判定する |
| 部品（5.8） | `fire_part_triggers`（`parts_trigger.rs:67`）が同じ型なので載る | 見えている部品をたどる道を別に作る |
| 着せ替え・先の 1 回（6.1〜6.3） | `Armed::origin` と `once_first` がそのまま使える | 門を自分で当てる。`once_first` は今の 3 語の道が持つので 2 つの道に分かれる |
| 排他を先に決める（7.4） | `start_top_at` が、時刻ちょうどの排他の引き金を先に決める（`looper_start.rs:87-194`） | 並べ直しを自分で書く |
| 過ぎた分を始めない（5.9・6.2） | 時刻を覚えないので成り立つ。起点（見え始め・着せ替えの有効化）が `\e` より後なら始めない条件が要る | 覚えないので成り立つ |
| 刻みの費用 | `has_word` が真になり、`yen-e` を持つ面は毎刻みの早い抜け（`looper.rs:546-552`）に当たらない | 増えない |
| 触る所 | `trigger.rs`・`looper_trigger.rs`・`looper_start.rs`・`looper_refresh.rs`・`parts_trigger.rs`・`parts_refresh.rs` の引数 | 新しいファイルが中心 |

Y1 の費用は、「判定を通るか」と「刻みで見る必要があるか」を分けて持てば避けられる。`runonce` と `hover` も今は同じ費用を払っている。

**起点の決まりの境目（未知）**: 表を差し替えた直後は、最初の刻みの時刻で引き金を構える（`looper.rs` の `arm_slot` の呼び出し）。刻みの時刻より前の `\e` の知らせがその後に届くと、起点が `\e` より後になり、始まらない。起きるのはシェルの差し替えと `\e` が 1 刻みの中で重なったときだけである。

**バルーンの面**: バルーンの表は `AnimationTable::from_world`（`areka-runtime/src/assets.rs:629`）、シェルの表は `from_shell_world`（`:465`）で作る。バルーンの面のアニメーションは範囲外なので、`yen-e` を採る所をシェルの表に限るか、採っても `\e` で回さないかを決める。採ると、要件 8.4 の記録がバルーンの表でも出る。

### 2.6 名前で指す

`keyframe-definition` の設計（承認済み・実装は未着手。`areka-parsers/src/shell/` に `keyframe_*.rs` は無い）:

- 面の表 `EmoWorld::keyframes()` → `ShellKeyframes::surface(面)` → `SurfaceKeyframes::animations: BTreeMap<u32, AnimationKeyframes>` → `name: Option<Arc<str>>`。
- 空の名前・pattern の無い番号・後の定義の名前は、読む側で落としてある。重なった名前と数字だけの名前は、そのまま届く。
- `SurfaceKeyframes::named()` は使えない。element の固有名が在ればそれだけを返すので、要件 2.5 と逆になる。`animations` を直に引く。
- 要件 4.4 の「後の定義を捨てる」は、今の畳み込みの先勝ちと同じ（`areka-emo-compose/src/fold.rs:260`・`:317-323`）。

seriko は実行中に `EmoWorld` を見ない（`table.rs` の `AnimationTable` の説明）。名前は、表を作るとき（`from_world_and_films`）に `AnimationTable` へ写す。シェルの差し替えでは表ごと替わるので、名前も一緒に替わる。`composite-shell` が別のシェルから借りる番号の扱いは、同 spec の側で名前を足す。

**同 spec の実装が先に `main` に無い場合**:

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| K1 | `keyframe-definition` の実装を待つ | 読む所が 1 つ。表へ写すだけで済む | 同 spec は v0.4.5 の列。この spec が後ろへずれる |
| K2 | 同 spec の設計どおりの型と置き場で、`animation*.name` の分だけを先に作る | 後から同 spec が続きを足せる | 同 spec の `ShellText`・`fold` の形に縛られる。その設計が動くと作り直しになる |
| K3 | 番号と、名前を使わない部分だけを先に出す | 早い | 要件 2.1〜2.5・4 が残る。網羅台帳の行も分かれる |
| K4 | `Animation` に欄 `name` を足す | 小さく見える | `Animation {` を書くファイルが 55 在る。同 spec の置き場と食い違い、要件 4.6 と合わない |

**番号と名前の見分け（要件 2.3）**: `str::parse::<u32>()` だけでは足りない。`+5` も数として読めるためである。先に「全部が半角の数字か」を見る。桁あふれは、数字だけなのに読めない場合として要件 3.4 へ回す。`007` は番号 7 になる。

**名前の重なりの警告（要件 2.4）**: 要件 4.5 は読み込みの記録を変えないと定める。警告は、読み込みでなく `\i` で指したときに出すことになる。

### 2.7 `+` の組み合わせ

`areka-parsers/src/shell/interval.rs` の `WORDS`（9 語・`:9`）に `yen-e` を足すと、今の決まりがそのまま当たる。

| 綴り | 足した後の答え | 要件 |
|---|---|---|
| `bind+yen-e`・`runonce+yen-e`・`bind+runonce+yen-e` | 動く組み合わせ（始める語が `yen-e`） | 6.1〜6.4 |
| `yen-e+sometimes`・`yen-e+random,5`・`yen-e+talk,3` | `StartWordsTwice` で動かさない | 6.5 |
| `yen-e+always` | `AlwaysWithOther` | 6.5 |
| `yen-e+hover,名前` | `HoverWithOther` | 6.5 |
| `never+…` | `never` を足さないので、今までどおり `UnknownWord` | 6.6 |

6.5 の記録は、出来事の名前（`interval_combination_refused`）と件数が同じで、理由の文だけが変わる。

**値の持ち方**: `Interval` に種類を足すか、`Interval::Other("yen-e")` のまま seriko の表で見分けるかを選ぶ。後者は `always`・`never`・`sometimes` と同じ形で、`model.rs` の 3 つの見分け（`needs_bind`・`is_always`・`is_bind_lottery`）を変えない。`bind+yen-e` の外形は、`is_bind_lottery` が偽なので全部の pattern を数え、`bind+talk,数値` と同じになる（`areka-emo-compose/src/plan_extent.rs:181-193`）。単独の `yen-e,3` は今も `Other("yen-e")` になり、後ろの欄は捨てる。

### 2.8 `check_script` と厳しい検査

- `\i[ID]` を `GenericCommand`（運搬名 `\i`）にすると、`check_script_judge.rs` と `compile_strict` の両方が受け手の表を引く。`CANONICAL_ROWS` に `(運搬名, 選別子なし, Seriko)` を足せば、知らないタグとも受け手の無い命令とも答えない（要件 8.1）。
- 表に行を足すと、見本 `consumer_ledger_test_support.rs` にも行が要る。本体の `runtime_tests/consumer_ledger_agreement_tests.rs` は `Seriko` を「runtime の外の受け口」に数えるので変わらない。
- `\e` の知らせを合図にした場合、`compile_strict` は `\!` の腕でだけ受け手を引く（`Tracer::command`）ので、`End` の腕で積めば検査に掛からない。ただし `Tracer` は合図の順番を数える（`compile.rs` の `spans_up_to`）ので、台本に元の無い合図として `None` で締める必要がある。
- `doc/ssp-mcp/areka-tools.md:114` の表の 2 行目は、知らないタグの例に `\i[5]` を挙げる。`check_script_judge_tests.rs` の `row02` と `strict_judges_tests.rs` がこの表を使うので、例を別のタグに替える。要件 9.5 はこの文書を挙げていない。
- 同じ文書の 142 行目は、`missing_animation`（今のシェルに無いアニメーション）を「areka が `\i` に対応した後に出す」と予約している。要件は、これを今回出すかどうかに触れていない。要件 3.1 の警告は記録だけで、`check_script` の答えには出ない。

### 2.9 使えない形の `\i`

要件 3.3（`\i`・`\i[]`）と 3.5（欄が 2 つ以上）は、読み手で今までどおり `Raw` に落とせば、`compile` の `warn!` が残る。字句は `\i[]` を引数 0 個で渡す。`\i[""]`（空の文字の引数 1 個）も、書かれていないのと同じに扱うかを決める。

| 案 | 中身 | 違い |
|---|---|---|
| R1 | 読み手で、空でない引数がちょうど 1 つのときだけ運搬名へ写し、ほかは `Raw` | `check_script` は「知らないタグ」と答える。合図が無いので `\i[]\e` は前の台詞を消さない |
| R2 | 全部を運搬名へ写し、seriko が数を見て警告する | スコープを添えた警告を出せる。`check_script` は何も答えない。`\i[]\e` で前の台詞が消える |
| R3 | R1 に加えて、`\i[]` に「引数が無い」の印（`ReadNote::ArgumentDefaulted`）を付ける | 印の文面は「既定を使う」なので、中身と合わない |

`anim-script-control` は `\i[ID,wait]` を引き取る。R1 なら、同 spec が条件を広げるだけで済む。

## 3. 進め方の選択肢

### 3.1 全体の作り方

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| A 今のファイルを広げる | `actor.rs`・`looper.rs`・`trigger.rs` に腕を足す | 新しいファイルが少ない | `looper.rs` は 933 行で、上限の 1,000 行に近い。テスト `looper_trigger_tests.rs`（897）・`looper_exclusive_tests.rs`（876）にも余りが無い |
| B 全部を新しい部品にする | 台本からの開始を、引き金と別の仕組みで作る（Y2） | 今の道に触れない | 部品・着せ替え・排他の順を 2 度書く。直す所が 2 か所に分かれる |
| C 混ぜる | 受け口の腕と `\i` の当て方は新しいファイル（例 `actor_script.rs`・`looper_script.rs`）、`yen-e` は引き金の語（Y1）、`refresh` に「始める番号」か「`\e` の時刻」を渡す口を足す | 開始の決まりが 1 つのまま。大きいファイルを増やさない | `refresh` と `next_starts_into` の引数が増え、呼び手とテストの直しが要る |

brief の「引き金が来たら 1 回流す」の形に載せる方針には、C が合う。

### 3.2 `\e` の知らせの運び方

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| N1 合図にする | `End` の腕が、運搬名（例 `\e`）の合図を台本の表に積む（brief の案） | 時刻・順・中断・選択待ちの前後が、今の合図の決まりで決まる。受け口の口を増やさない | `\e` を持つ全部の台本で合図が 1 つ増える。受け口ごとの読み飛ばしの `debug!` と `LogSink` の行が増え、要件 8.5 の「記録を変えない」に当たる。`\e` だけの台本で 2.2 の副作用が出る。合図の列を比べる既存のテストに影響する |
| N2 受け口の知らせにする | `CueSink` に、中身が空の既定を持つ口を 1 つ足す（先例は `choice_wait_began`。`dola/src/cue/sink.rs:54`）。`drive` が `\e` に着いたことを、占有の終わりの時刻を添えて呼ぶ | 使うのは seriko だけ。ほかの受け口・`ClearAll`・空の表・検査の順番・受け手の表に触れない。`\e` だけの台本でも「トークが始まった」扱いにならない | dola の口が 1 つ増える。包む受け口（`StrictTap`・`ScopeGate`）が転送を忘れると、記録なしで消える。選択待ちと、引き継いだ選択肢の道で呼ぶ所を自分で決める |
| N3 混ぜる | ふつうの台本は N1、`\e` だけの台本は N2 の形で直に渡す | N1 の順の決まりを使える | 道が 2 本になる |

**N1 の置き場所**: 閉じ忘れのアンカーを閉じる合図（`compile.rs:465`）と、選択待ちの区切り（`:478-489`）の間か、アンカーの前に積む。区切りより前なら、同じ時刻の先入れ先出しで必ず選択待ちの前に配られる（要件 5.3 は**有**）。アンカーとの前後は、seriko がアンカーを読まないので見え方に出ない。

**N2 の時刻と呼ぶ所**:

- `\e` の時刻は、`CuePlayer::occupancy_horizon()` と同じ値になる。文字と待ちの長さは全部 `offset` に足され、`\e` はその後ろに在るためである。置き直しでも一緒に動く。
- 呼ぶのは、`settle_after_tick`（`drive.rs:401`）で完了したときと、選択待ちに入ったときの早い方の 1 回。引き継いだ選択が区切りで即座に解ける道（`:408-412`）では、解く前に呼ぶ。
- 後の spec が「`\e` の後に長さを持つ合図」を足すと、時刻の前提が崩れる。

**どちらでも要る物**: `CompiledTalk` か走査の中に「書かれた `\e` に着いた」の印。

`parallel-visual-script` の区間は `\e` で走査を打ち切る。並べて流れる台本の側では `yen-e` を起こさない、という条件を同 spec へ渡す。

## 4. 要件と資産の対応

| 要件 | 今ある物 | 差 |
|---|---|---|
| 1.1・1.4〜1.8 | `TopPlays::start` | **欠**: 受け口の腕と、始める番号を渡す口。1.7 は 7.3 と同じ制約 |
| 1.2・1.3 | 合図の順・`show_shell` | 有 |
| 1.9 | 長さ 0 の合図 | 有 |
| 1.10 | `CallOnly` | 有 |
| 2.1〜2.5 | `keyframe-definition` の設計だけ | **欠**: 表への写しと引き方 |
| 2.6 | 部品の時計は別（`PartClocks`） | 有（一番上の表だけを引く） |
| 3.1・3.2・3.4 | `surface_of`・`animations` | **欠**: 警告 |
| 3.3・3.5 | `Raw` の警告 | 有（2.9 の R1 なら） |
| 4.1〜4.6 | 無い | **欠**（2.6 の K1〜K3） |
| 5.1・5.2・5.5・5.6 | `current_surfaces`・`scan`・`on_close` | **欠**: 知らせと印 |
| 5.3 | 選択待ちの区切りの位置 | 有（置き場所を守れば） |
| 5.4・5.10 | 空の台本の表の道 | **制約**（2.2） |
| 5.7・5.8 | `Armed::commit`・`fire_part_triggers` | **欠**: `yen-e` の種類（Y1） |
| 5.9 | 時刻を覚えない作り | 有（起点の条件を足す） |
| 5.11 | 小文字の完全一致・`debug!` | 有 |
| 6.1〜6.6 | `interval.rs`・`table_combination.rs` | **欠**: 語の表の 1 語 |
| 7.1・7.4・7.5 | `holder_at`・`start_top_at` | 有（同じ道を通せば） |
| 7.2・7.3 | `settle`・`holder_at` | **制約**: 待ち 0 のコマ 1 つで働かない（2.4） |
| 8.1・8.2 | 受け手の表・`StrictJudges` | **欠**: 行 1 つ（8.2 は N2 なら自動で満たす） |
| 8.3・8.4 | `log_fired`（`trigger.rs:314`）・表の採録の記録（`table.rs:450-476`） | **欠**: `yen-e` の行・`\i` の行 |
| 8.5 | — | **制約**: N1 では `\e` を持つ全部の台本で記録が増える |
| 9.1・9.2 | 時刻を渡すテストの足場 | 有 |
| 9.3 | `sample-ghost-kit`・検体の断片 | 実機は Windows だけ |
| 9.4・9.5 | 台帳・§8 | 実装のときに直す |

## 5. ほかの spec の設計で、この spec が従うこと

どれも文書だけが `main` に在り、実装はまだ無い。後に実装する方が、先に決まった形に合わせる。

| spec | 決めたこと | この spec への影響 |
|---|---|---|
| `keyframe-definition` | 名前の置き場は `AnimationKeyframes::name`。網羅台帳の `animation*.name` は `vocabulary-only`・担当 `keyframe-definition` | 2.6。台帳の状態を上げるのはこの spec（仮定 A12） |
| `sakura-time-critical` | 裸の `\t` は運搬名の `GenericCommand`。合図が `\t` だけなら、選択待ちの区切りを足す前に合図を全部外し、空の表にする。テスト C2 が `\t\e` の空の表を固定する | N1 では `\t\e` が空の表でなくなり、C2 と食い違う。同じ所に「知らせだけ」の判定も入るので、順を決める。N2 なら当たらない |
| `range-choice-tag` | `compile.rs` は 667 → 760 行。走査の後に範囲の閉じを補う。空の範囲だけの台本は合図が 0 で、前の台詞を消さない。`has_choice` を広げる | N1 の置き場所は「補う閉じの後、選択待ちの区切りの前」に揃える |
| `check-script-arg-checks` | `\!` の検査を `command_points` にまとめ、`StrictJudges` に既定の実装の無い関数を足す。`compile.rs` は約 +13 行 | `\i` が `GenericCommand` で通ると、引数の検査も受ける。`\i` の引数に点を付けない答え（`ArgFaults::NONE`）が要る |
| `balloon-inline-image` | `\_b` の腕・`surface_follows` の「時間を使う命令」に 1 つ追加・受け手の表に 1 行・`looper_trigger.rs` に字の数え | 同じファイルの別の行。`\i` は `surface_follows` の `_` に落ちるので、`\p[2]\i[5]` は既定の面を出してから始まる（変えなくてよい） |
| `balloon-markers` | 受け手の表に 4 行（担当 `TextLayer`） | 表の別の行 |
| `seriko-missing-surface-default` | `\s` で無い面を頼まれたら、代わりの面を出す。どちらも無ければ今の面のまま。`actor.rs` の面の腕と `observe_talk_cue` に差し込む | `\s[9998]\i[5]` の `\i` は、代わりに出た面で探す。同 spec の `research.md:206` は「後の方が合わせる」と書く |
| `currentghost-property-others` | 再生中の番号の表 `PlayingAnims` を、メッセージ 1 件の処理の終わりに `playback` と比べて書く | `\i` で始めた再生も `playback` に入れれば、足す物は無い |
| `composite-shell` | `LoopAnimation` に着せ替えの鍵 `gate` を足し、`anim.id` で着せ替えを引く所を替える | `yen-e` の着せ替えの門も、既存の `may_start`・`origin` を通す（番号で直に引かない） |
| `text-typesetting`・`balloon-font-file`・`font-size-keywords`・`choice-marker-styling`・`surface-overflow-draw` | 文字の層・バルーンの読み手・合成の側だけを触る | 台本の読み手・`compile.rs`・seriko で重なる所は無い |

後に続く `anim-script-control` は、番号と名前の選び方（2.6）と seriko へ届ける腕を使う。相手を引く関数は、`\i` の腕の中に埋めずに分けておくと使い回せる。

## 6. ファイルと行数・テストの置き場

上限は 1 ファイル 1,000 行。

| ファイル | 今の行数 | 触る中身 |
|---|---|---|
| `areka-parsers/src/sakura/decode.rs` | 494 | `\i` の腕。`balloon-inline-image`・`range-choice-tag`・`sakura-time-critical` も足す |
| `areka-parsers/src/sakura/model.rs` | 189 | 運搬名の定数（先例 `JUMP_TAG_CARRIER`） |
| `areka-parsers/src/shell/interval.rs` | 143 | 語の表 |
| `areka-sakura/src/compile.rs` | 667 | `\e` の印（N1 なら合図） |
| `areka-sakura/src/drive.rs` | 794 | `\e` だけの台本・N2 の呼び出し |
| `areka-runtime/src/consumer_ledger.rs` | 462 | 行 1 つ（N1 なら 2 つ） |
| `areka-seriko/src/actor.rs` | 791 | 腕の振り分けだけ。中身は新しいファイル |
| `areka-seriko/src/looper.rs` | 933 | `mod` の行だけに留める |
| `areka-seriko/src/looper_refresh.rs` | 326 | 始める番号・`\e` の時刻の受け取り、2.3 の門 |
| `areka-seriko/src/looper_calls.rs` | 407 | `TopPlays::start` を外から呼ぶ口 |
| `areka-seriko/src/looper_exclusive.rs` | 199 | 2.4 の直し |
| `areka-seriko/src/trigger.rs` | 374 | `yen-e` の種類・`log_fired` の行 |
| `areka-seriko/src/parts_trigger.rs`・`parts_refresh.rs` | 190・237 | `\e` の時刻の受け渡し |
| `areka-seriko/src/table.rs` | 713 | 採録。名前の写しは新しいファイル |

**新しいテストの置き場（兄弟のファイル）**: 読み手は `decode_animation_tests.rs`、`compile` と `drive` は `compile_script_end_tests.rs`・`drive_script_end_tests.rs`、seriko は `actor_script_tests.rs`（合図から指令まで）・`looper_yen_e_tests.rs`・`table_name_tests.rs`。時刻は渡す値だけを使う既存の足場（`actor_test_support.rs`・`looper_test_support.rs`・`dola::time::testing`）に載る。

**今の動きを固定していて、期待を直すテスト**:

- `\i` を知らないタグと見る: `decode_tests.rs:430`・`:520`、`decode_font_tests.rs:326`、`parse_noted_tests.rs:22`・`:164`・`:275`、`check_script_judge_tests.rs:96`。`\i[a,b]` を使う `decode_tests.rs:430` は、2.9 の R1 なら変わらない。
- `yen-e` を載せない: seriko の `table_trigger_tests.rs:131`・`table_combination_tests.rs:141`・`table_always_tests.rs:59`・`table_tests.rs:91-175`・`table_calls_tests.rs:113`・`table_interval_words_tests.rs:66`・`table_parts_tests.rs:77-88`、parsers の `interval_combination_tests.rs:147`。

**検体の断片**: `areka-seriko/tests/fixtures/trigger-intervals/` の面は 9100〜9104 で、9105 から先が空いている。`never`・`yen-e`・名前を持つ面を足すと、README の記録の件数と `actor_trigger_fixture_tests.rs` の期待も変わる。別のフォルダに分ければ変わらない。`emily4` は `sample-ghost-kit` の窓口から引く。

`emily4` の `yen-e` と `animation*.name` は 0 件なので、要件 5・2 の実機の確かめは断片だけが頼りになる。

## 7. 規模と危うさ

| 部分 | 規模 | 危うさ | 理由 |
|---|---|---|---|
| `\i` の読み・表・受け口 | S | 低 | `\j`・`bind` の先例どおり |
| `\i` の当て方 | S〜M | 中 | `refresh` の門と頭のコマの置き方 |
| `exclusive` の長さ 0 | S | 中 | X1 は今の全部の開始に効く |
| `\e` の知らせ | S〜M | 中 | `\e` はほとんどの台本に在り、副作用の範囲が広い |
| `yen-e` の引き金と組み合わせ | M | 中 | 一番上・部品・着せ替え・排他の全部を通す |
| 名前 | S（K1）／M（K2） | 低〜中 | 先に入る spec しだい |
| 全体 | **M**（3〜7 日・8〜11 タスク） | **中** | 新しい依存は無い。決めが済めば今の型に載る |

## 8. 設計へ渡す決め

1. `\e` の知らせの運び方（N1・N2・N3）と、書かれた `\e` の印の持ち方。
2. `\e` だけの台本の時刻と終わりの時機（E1・E2・E3）。空の表になるほかの台本（`\0\e`・`\t\e`・`\*\e`）を同じに扱うか。
3. 待ち 0 のコマ 1 つの排他のアニメーションの数え方（X1・X2・X3）。
4. `yen-e` の始め方（Y1・Y2）と、Y1 での刻みの費用の避け方。
5. `refresh` に渡す口の形と、`is_continuous` が偽の表で `\i` をその場で出す方法。
6. 名前の読み取りの順（K1・K2・K3）と、`AnimationTable` での持ち方。
7. 使えない形の `\i` を読み手で落とすか（R1・R2・R3）。`\i[""]` の扱い。
8. `Interval` に種類を足すか、`Other("yen-e")` のままにするか。
9. バルーンの表で `yen-e` を採るか。
10. `missing_animation` を `check_script` と厳しい検査で出すか。出すなら、面が字面で決まらない台本を診ない条件も要る。
11. 台本から始めた再生の記録の形（`log_fired` と同じ欄か）。
12. 検体の断片を今のフォルダに足すか、分けるか。

### 測る物（SSP・実機）

- 再生中の相手を `\i` でもう一度指したとき、頭からやり直すか（仮定 A2。`start` では測ってあるが `\i` では測っていない）。
- `\e` だけの台本と、`\e` の無い台本で `yen-e` が動くか（A9・A10）。`\e` のとき、どのスコープの `yen-e` が動くか（A7）。
- `emily4` で `\i[64]` の後に `\i[63]` を送ったとき、63 の看板だけになるか（2.4）。
- どれも Windows でしか測れない。仮の答えと、外れたときに直す所を設計に書き、測ることを最初のタスクに置く（文書だけのウェーブの約束 ⑶）。

## 9. 要件の文書で直すか、話し合う点

1. **5.10 と 5.4 は、`\e` だけの台本で両立しない**。今はすぐに終わりを知らせるので（`drive.rs:298-303`）、時刻を得るために刻みを待つと遅れる。5.10 に例外を書くか、E2・E3 を選ぶ。
2. **7.2・7.3 は、今の `exclusive` の決まりのままでは検体で満たせない**（2.4）。Adjacent expectations の「`exclusive` の決まりは変えない」と、どちらを優先するかを決める。1.7 の「`exclusive` の決まりが止める物のほかは」も、この答えで結果が変わる。
3. **8.5 の「記録を変えない」は、N1 を採ると `debug!` の水準で破れる**。どの水準までを指すかを書く。
4. **`\i` だけの台本で前の台詞が消えるかどうかが、書かれていない**。`\s` だけの台本と同じ（消える）でよいかを確かめる。
5. **5.4 の「文字も命令も無く」の範囲**。`\0\e`・`\*\e`・知らないタグだけの台本を含むかを書く。
6. **2.4 の「番号の最も小さいもの」に、再生できないアニメーションを含むか**。同じ名前の 3 番が動かさない組み合わせ、5 番が `never` のとき、3 番を選んで 3.1 の警告を出すのか、5 番を始めるのかが決まらない。
7. **8.4 の「シェルの読み込みごとに 1 回」**。今の 3 語の記録は、アニメーション 1 本につき 1 件で、バルーンの表では表ごとに出る（`table.rs:450-476`）。「同じ形」に合わせるなら「アニメーションごとに 1 件」と書く。
8. **9.5 に `doc/ssp-mcp/areka-tools.md` が無い**。表の 2 行目の例と、`missing_animation` の予約の行が、着地すると事実と合わなくなる。
9. **9.4 の `never` の行は、もう `implemented`**（担当 `seriko-pattern-calls`。`doc/ukadoc-coverage/ledger/assets.toml:7274`）。直すのは状態でなく、「さくらスクリプトから呼ぶ口は担当外」の備考だけである。
10. **3.1 の「再生できる」に、着せ替えが無効な `bind+…` を含むか**。1.8 に従えば始めた直後に止まり、警告は出ない（2.3）。

## 10. 要件の話し合いの結果（2026-12-23）

開発者が 10 議題を承認した。9 章の 10 点は要件へ反映した。設計はこの結果を前提にする。

- 2.2 の 3: **E2**（直前のフレームの時刻で起こし、終わりを待たせない）。空の表になる台本は、書かれた `\e` に着けばすべて同じに扱う（要件 5.4・5.10）。
- 2.4: **X1**（始めた時刻ちょうどは再生中と数える。全部の始まり方に当てる・要件 7.6）。
- 8 章の 10: `missing_animation` は**この spec で出す**（要件 8.6〜8.8）。後の spec へ回す案は開発者が退けた。
- 要件 8.5 は `debug!` を含めて記録を変えないと定めるので、3.2 の N1 はそのままでは合わない。
- 残りの 8 章の項目は設計で決める。

## 11. 設計の段の調べと決め（2026-12-23・`/kiro-design`）

### 11.1 要約

- **調べの種類**: 軽い調べ（今の仕組みの拡張）。外部の依存は足さないので、外の資料は引いていない。
- **参照したスキル**: `kiro-spec-design`（調べ・まとめ・関門の手順）、`japanese-writing`（文書の書き方）、`kiro-wave` の `docs-only.md`（変えてよい範囲・Windows でしか測れない値の書き方）。
- **分かったこと**:
  1. X1 を入れても、今のテストは 1 本も変わらない。ただし X1 だけでは要件 7.3 を満たさず、終わった排他の区間の控えが要る（11.3）。
  2. 合図の無い台本の `\e` は、seriko が自分の刻みの時刻を使えばよい。dispatcher と `StartTalk` は変えなくて済む。
  3. 引き金の材料を 1 つの型にまとめると、`yen-e` の時刻を引数を増やさずに一番上と部品へ渡せる。

### 11.2 8 章の決め

| 番号 | 決め | 根拠 |
|---|---|---|
| 1 | N2。印は `CompiledTalk::script_end: Option<TimeSpan>` | 要件 8.5 が `debug!` を含めて変えないと定める。隔たりで持つと、占有の終わりに頼らずに時刻を求められる |
| 2 | E2。時刻は seriko の `seen_through`（刻みと作り直しの時刻の最大） | dispatcher の刻みは 50 ミリ秒ごと（`areka-ghost/src/ticker.rs`）、seriko の刻みは 16 ミリ秒ごと（`areka-runtime/src/lib.rs` の `spawn_loop_ticker`）。seriko の方が新しく、起こす口の引数も増えない。画面の刻みを省く門（`tick_gate.rs`）は、どちらの刻みにも効かない |
| 3 | X1 と、終わった区間の控え | 11.3 |
| 4 | Y1。「判定を通る」「毎刻み判定する」「見えている部品を毎刻み評価する」を分ける | 11.3 |
| 5 | `refresh_for(…, ScriptStart)`。`Animation` のときだけ `is_continuous` の門を通さない | 11.3 |
| 6 | K2（同 spec の実装が無いときだけ）。`AnimationTable` は、番号と名前の表 `AnimationPicks` を `Arc` で持つ | `check_script` と同じ表を分け合うため |
| 7 | R1。`\i[""]` は `\i[]` と同じ | 空の名前は要件 4.3 で捨てられ、指せる相手が無い |
| 8 | `Other("yen-e")` のまま | `model.rs` の 3 つの見分けと外形を変えない |
| 9 | 分岐を作らない | バルーンの面の本文は element の行だけを合成する（`areka-emo-present/src/balloon.rs:576`）ので、animation の行が表に届かない。`\e` もシェルの面にしか回さない |
| 10 | `check_script` は字面で決まった面だけを診る。厳しい検査は seriko の本体が `CueProbe` で知らせる | 今の面は本体しか知らない。先例は `BalloonBoxMissing` |
| 11 | `log_fired` に `yen-e` の腕。`\i` は `TopPlays` の開始の記録の文面を分ける | 呼び出しの今の文面を変えない |
| 12 | フォルダを分ける（`script-triggers/`・面は 9110 から） | 今の README の件数とテストの期待を変えない |

### 11.3 試作で確かめた事

リポジトリの外の写しで、`areka-seriko` のテストを Linux で動かした。写しは、組むために Windows だけの読み手とファイルの開き方を数行替えてある。リポジトリのソースは変えていない。

- **土台**: 単体 1,108 本のうち 1,104 本が緑。赤の 4 本は、検体の書庫を開けない・CPU の時計を読めないという写しの事情による。
- **X1 だけを入れた**: 単体は同じ 4 本だけが赤。結合 30 本は全部緑。
- **`\i` の当て方**: 待ち 0 の排他を 4 本持つ `never` だけの面で、直に呼んだ。

| 場面 | X1 なし | X1 だけ | X1 と控え |
|---|---|---|---|
| 同じ時刻に続けて 2 つ | 両方の絵が残る | 先の 1 つ | 先の 1 つ |
| 同じ時刻に続けて 3 つ以上（刻みが先に進んだ後に届いた） | — | 3 つ目が始まり、先の絵が消える | 先の 1 つ |
| 間に刻みが割り込む | — | 後の `\i` が始まりうる | 先の 1 つ |
| 別の時刻に出し替え（大きい番号から小さい番号へを含む） | 前の絵が残る | 後の 1 つ | 後の 1 つ |
| 待ち 0 の `-1` だけの排他 | 前の絵が残る | 前の絵が消える | 前の絵が消える |

- **長さ 0 の排他の片付けを次の評価まで待つ**: 止められていた `always` の始め直しが、排他の終わりの時刻ちょうどになった（合図 20 ms・次の刻み 70 ms で、始まりは 20 ms）。
- **`catch_up` は要らない**: `\i` の前に `catch_up` を呼んでも呼ばなくても、同じ答えになった。
- **`yen-e`**: 一番上（待ちと停止の時刻）・`runonce+yen-e`・再生中の見送り・後で出した面・部品・同じ時刻の `\i` との重なりを通した。`yen-e` だけの面では、刻みが面の作業を作らなかった。
- **`yen-e` を採って赤になったテスト**: seriko の 7 本（`other_words_keep_the_debug_arm`・`refused_combinations_warn_once_with_spelling_and_reason`・`other_interval_words_are_not_recorded_and_keep_their_original_vocab`・`each_part_path_decides_has_animated_parts`・`random_and_bindrandom_draw_bind_is_call_only_others_debug_logged`・`out_of_scope_words_keep_the_debug_arm`・`never_and_pure_bind_are_call_only_unknown_stays_out`）と、parsers の 1 本（`refused_combinations_carry_full_spelling_and_fault`）。どれも「`yen-e` は採らない」を固定するもので、6 章の一覧と同じ。

試作は、台本の側（`compile`・`drive`）・`check_script`・名前の読み取り・Windows の実機を通していない。

### 11.4 まとめの 3 つの目

- **一般化**: `\i` と `yen-e` は「台本の時刻に、作り直しの中で始める」という 1 つの問題なので、入り口を `refresh_for` の 1 つにした。相手を選ぶ関数は、使う所が 3 つ（腕・`check_script`・後の `anim-script-control`）なので分けた。
- **作るか使うか**: 開始・排他・着せ替え・部品・先の 1 回は、全部今の関数を使う。新しく作るのは、選び方の表・`\e` の知らせの口・終わった区間の控えだけ。
- **減らした物**: `StartTalk` と dispatcher へ刻みの時刻を足す案、`Interval` の新しい種類、バルーンの表のための分岐、`\i` の前の `catch_up` を外した。

### 11.5 採らなかった形

| 案 | 採らなかった理由 |
|---|---|
| `yen-e` の始まりを `max(起点, \e の時刻)` にする（`talk` と同じ形） | `\e` の後に見えた部品でも始まり、要件 5.9 に反する |
| 終わった排他の再生を、表に長く残す | 抽選・`always` の判定が「再生中」と見て変わる |
| 厳しい検査を `SerikoSink` の事実で判定する | 受け口は今の面を知らない。`\s` の合図より前の状態も持たない |
| `check_script` のために表をもう 1 度作る | 読み込みの記録が 2 度出る（要件 8.5） |

### 11.6 危うさと手当て

- **`script_end_reached` の渡し忘れ**: 包む受け口を足した人が忘れると、記録なしで消える。`StrictTap` と `ScopeGate` のテストで固定し、設計の Revalidation Triggers に書いた。
- **`shell_target.rs`（992 行）**: K2 を行うときは、先に記録の関数を移す（`keyframe-definition` の設計と同じ手順）。
- **`switch.rs`（937 行）と `looper.rs`（933 行）**: 足すのはどちらも 12 行以内。テストは兄弟のファイルに置く。

## 12. 設計の話し合いの結果（2026-12-23）

開発者が出した条件（タスクを小さくする・宛先の無い申し送り・要件を不当に小さくする）に当たる議題は無く、6 件とも推奨どおりに確定した。検証の重大な指摘 3 件も、ここで片付いた。

1. `shared-index` の引き継ぎは、`is_continuous` が偽のシェルでも効かせる（要件 1.3・8.5）。`\i` で始めた再生だけに限る案は、同じ指定の効き方が 2 通りになるので採らなかった。
2. 長さ 0 の排他が止めた `always` は、同じ時刻に始め直す（要件 7.7）。
3. SSP の測りは、ゴーストの写しで行う。測れなかった点は文書と報告に残す。
4. `check_script` は、面が字面で決まらないときと、無い面を指した後は黙る。`\![reload,shell]` の後は診る。
5. `\s` と `\i` の 2 件の指令は今の形のまま、実機で見る。
6. 名前の読み取りは、先に実装を始めた方が作る。
