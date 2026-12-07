# ギャップ分析: dwrite-metrics-cache-cap

> 調べた時点: main `5c32ba893`（2026-12-07）。行番号はこの時点のもの。設計の着手時に引き直すこと。
> 分析は選択肢と判断材料を並べるだけで、決めは要件・設計の議論に委ねる。

## 1. 分析の要約

- **今の形**: 字の幅の控えは `DWriteMetrics::cache: RefCell<HashMap<FontKey, HashMap<Arc<str>, Option<GlyphProbe>>>>`（`draw_metrics.rs:84`）で、`build_actor_render`（`actor_decoration.rs:48-77`）が場所ごとに `FontCatalog` と `DWriteMetrics` を 1 つずつ作る。台詞の切れ目は場所ごとの台帳の番号（`FontCatalog::talk_epoch`）で遅れて揃える（`sync_talk`・`draw_metrics.rs:260-272`）。場所をまたいで共有する物は無い。
- **足りない物**: 場所をまたいだ合計の数え口・上限・捨て方・上限に届いた記録・測り直しの回数の記録・試験から合計を読む口。どれも今のコードに無い。測りの値そのもの（`probe`）と書式の作り方（`try_create_format`＋`DirectionRecipe`）は使い回せる。
- **候補の形**: (A) 台詞をまたいで残す字（既定の見た目の 1 スカラーの成功）だけを場所をまたいで 1 つの表に共有し、台詞の寿命の字は場所ごとのまま、両方を 1 つの予算で数える／(B) 場所ごとの表のまま共有の数え口を足す／(C) 全部を 1 つの表にして段と持ち主の印を付ける。上限の外へ捨てる先が 1 か所に集まるのは A と C で、B は他の場所の表から捨てるための登録簿が要る。
- **調べの印**: 捨てる字の選び方の決定論（std の `HashMap` は `RandomState` で並びが走りごとに変わる）、測れなかった字（`None`）を捨てたときの error の重なり（要件 4.1）、クラスタの長さに上限が無いこと（件数だけの上限ではバイトが閉じない）、待機の CPU の判定の走りには静かな机が要ること。
- **規模と危険**: M（3〜7 日）・中。決まった型の上に載るが、捨て方の決定論と、台詞の寿命の決まり（要件 3.1）を共有の表の上で同じに保つ所に新しい形が要る。

## 2. 今の資産（コードの位置）

### 2.1 控えの持ち主と寿命

| 物 | 位置 | 中身 |
|---|---|---|
| 控えの表 | `crates/areka-emo-text/src/draw_metrics.rs:84` | `RefCell<HashMap<FontKey, ProbesByText>>`・`ProbesByText = HashMap<Arc<str>, Option<GlyphProbe>>`（479 行） |
| 1 件の値 | `draw_metrics.rs:482-486` | `GlyphProbe { advance: f32, ink: GlyphInk }`（`GlyphInk` は f32 が 3 つ）＝16 バイト・`Option` で 20 バイト |
| 引きと入れ | `draw_metrics.rs:319-335`（`measure`） | 引くときは `&str` で割り当てなし。無ければ `probe` して `Arc::from(text)` で入れる。失敗は `None` で覚える |
| 台詞の切れ目 | `draw_metrics.rs:260-272`（`sync_talk`） | 台帳の番号が進んでいたら、試験用書式を全部・既定の鍵以外・既定の鍵の `None`・既定の鍵の複数スカラーを捨てる。**`advance`・`advance_styled`・`horizontal_ink*` の頭で呼ぶ遅い揃え**（測らない場所は揃わない） |
| 台帳の番号 | `draw_catalog.rs:195-203`（`forget_talk`・`talk_epoch`） | `ViewboxExecutor::request_clear`（`viewbox_draw.rs:268-279`）が進める。`\c` は行き先の場所だけ、台詞の頭の `ClearAll` は全部の場所（`actor.rs:416-437`） |
| 作るところ | `actor_decoration.rs:63-65` | 場所ごとに `Rc::new(FontCatalog::new(factory)?)` と `DWriteMetrics::new_shared(…, fonts)` |
| 持つところ | `actor.rs:170-187`（`ActorRender::metrics`）・`actor.rs:241`（`surfaces: HashMap<PlaceKey, ActorRender>`） | 場所ごとの描画資源 |
| 捨てるところ | `actor_attach.rs:407-408`（再追従＝`retired_renders` へ移し、次の提示の頭 `actor_present.rs:76-78` で捨てる）・`actor_forget.rs:18-28`（スコープを忘れる）・`actor_present.rs:79` の `drop_renders_after_device_change`（装置の作り直し） | 表ごと消える |
| 作る呼び手 | `actor_present.rs:376-383` | `runtime.config` を写して `build_actor_render` を呼ぶ。`runtime` に手が届くので、共有の物を渡す口はここに足せる |

### 2.2 測りの値が何で決まるか（共有の鍵を決める材料）

- 既定の道: `create_text_format(factory, &picked, mode)`（`draw.rs:342-366`）＝ `try_create_format(face=picked.face, bold, italic, height)` ＋ `DirectionRecipe::for_mode(mode).apply`。
- 既定でない道: `probe_format_for`（`draw_metrics.rs:282-306`）＝ `try_create_format(face=fonts.face_or(key.name, bound_face), key.bold, key.italic, key.height)` ＋ 同じ `DirectionRecipe`。
- 測り: `probe`（`draw_metrics.rs:340-356`）は `create_line_layout(factory, text, format, block_extent=format.GetFontSize(), self.mode)`。インクは横書きだけ layout から読み、縦書きは `FixedMetrics.horizontal_ink(text, block_extent)`。
- よって値は **（顔 `FontFace`＝家族名・太さ・幅・斜体, 太字, 斜体, 大きさのビット, 書字方向, 字）** で決まる。どちらの道も同じ `try_create_format` を通るので、同じ組なら道によらず同じ書式の設定になる。
- 今の鍵 `FontKey`（`look.rs:204-213`）は候補列の名前で、顔ではない。全滅の候補列は場所の `bound_face` で測る（`face_or`）ので、**同じ `FontKey` でも場所が違えば値が違いうる**。書字方向も `FontKey` に入っていない。共有の表の鍵に `FontKey` をそのまま使うと要件 2.3 を破る。

### 2.3 試験と道具

| 物 | 位置 | 使える所 |
|---|---|---|
| 控えの試験 | `draw_metrics_styled_tests.rs`（635 行） | `cached_probe_count`・`probe_format_creations`・`fonts().forget_talk()` で台詞の切れ目を作る型（182-260 行）。実の DirectWrite で測る（窓・GPU なし） |
| 測りの一致の試験 | `draw_probe_invariant_tests.rs`（301 行）・`draw_format_metrics_tests.rs`（943 行） | 後者は 1,000 行の間近で足す余地が無い |
| 2 つの計測器が同じ値を出す先例 | `draw_metrics_styled_tests.rs:348`（`the_shared_catalog_constructor_measures_the_same_as_the_owning_one`） | 別々に作った書式でも同じ値になることの証拠の型 |
| 判定の道具 | `tools/perf/judge-perf.py`（`--mode verdict --build release`）・`tools/perf/invoke-perf-run.ps1`（`-Profile short|long`・`-ConfirmQuiet`/`-AutoQuiet`・`-RustLogExtra`） | 実走の `RUST_LOG` は `info,areka_emo_present=debug`（`invoke-perf-run.ps1:212`）。`-RustLogExtra areka_emo_text=debug` で debug の行を足せるので、**`tools/perf` を直さずに**測り直しの回数の行を走りに載せられる（`tools/perf` は `idle-alloc-churn` の持ち場） |

### 2.4 取り決め（この spec に効く物）

- 新しいソースファイルを足さない（要件 7.2・ウェーブ C36 の約束 ⑸「emo-text に新しいソースファイルを足す spec は 0」）。控えの新しい型は `draw_metrics.rs` の中に置くことになる。
- 依存を足さない（要件 7.1）。LRU のクレートは使えず、std だけで組む。
- `draw_metrics.rs` は `windows` クレートを使うので、次のウェーブの `windows-rs-migration` が書き換える。この spec が先に着地する（要件の前置き）。
- 記録は既存の行の文言・欄・レベル・target を変えない（要件 4.3）。`.kiro` の名前や要件番号をコードに書かない（CLAUDE.md の Comments）。

## 3. 要件と資産の対応（ギャップ）

| 要件 | 今ある物 | ギャップ |
|---|---|---|
| 1.1 場所をまたいだ上限 1 つ | 無い（表は場所ごと） | **Missing**: 共有の数え口か共有の表と、それを `TextLayerRuntime` から渡す口（`build_actor_render`・`DWriteMetrics::new_shared` の引数） |
| 1.2 場所が増えても合計 ≤ 上限 | 無い | **Missing**。B の形では、測らない場所の表が減らないので、他の場所の表から捨てる口（登録簿）が要る |
| 1.3 入れると超えるなら捨てる | 無い | **Missing**: 捨て方 |
| 1.4 1 つの台詞だけで上限を超える | 台詞の寿命の字（既定でない見た目・クラスタ・`None`）は台詞のあいだ上限なし（`sync_talk` の doc「台詞のあいだの上限の数は置かない」） | **Missing**: 台詞の寿命の字も予算に数えて捨てられる形。`sync_talk` の doc の前提が変わる |
| 1.5 場所を除いたとき上限の外に残さない | `ActorRender` を捨てれば表ごと消える | **Constraint**: B では捨てたときに数え口から引く `Drop` が要る。A・C では共有の段に残る字は上限の内に数える |
| 1.6 上限での大きさ ＜ 24.64 MB をバイトで記録 | 1 件約 65 バイトの見積り（`idle-memory-growth` の記録 A-3） | **Missing**: 新しい 1 件の形でのバイトの計算（下の 5 節）。**Constraint**: クラスタの長さに上限が無い（`areka-sakura/src/cluster.rs:18` は `graphemes(true)` のまま）ので、件数だけの上限ではバイトが閉じない |
| 1.7 emo2 の使い方では届かない | emo2 は場所 2 つ・表の作り直し 2 回（512 枠の表＝1 つあたり 448 件以下）・合計 0.89 KB/トーク | 上限を数千件より十分大きくすれば足りる（5 節） |
| 2.1・2.2 捨てた字の測り直しが同じ値 | `probe` は同じ書式・同じ字なら同じ値（決定論の前提・`draw.rs` のモジュール doc「確定内容の metrics は不変」） | **Research Needed（軽）**: 共有の段で、別の場所が別に作った書式の値を返す場合の一致（2.3 の先例で確かめられる） |
| 2.3 見た目・書字方向の取り違えなし | 表が場所ごとなので構造で守られている | **Constraint**: 共有するなら鍵に顔・太字・斜体・大きさ・書字方向が要る（2.2 節）。`FontKey` だけでは足りない |
| 2.4 装飾なしの台本の値が束縛書式の値と 1 ビットも違わない | 既定の鍵は束縛書式の道を通る（`advance`・`draw_metrics.rs:383-395`） | 共有の段で他の場所の束縛書式の値を返すなら、それが同じ設定の書式であることの証拠が要る（2.1 と同じ） |
| 3.1 台詞の切れ目の残し方を今と同じに | `sync_talk` | **Constraint**: 共有の表では「その場所の既定の見た目」が場所ごとに違う。同じ字が場所 A では既定、場所 B では既定でない。今の決まりを場所ごとに保つ形が要る（6 節の A は段を分けてこれを避ける） |
| 3.2 上限前は残す字を測り直さない | 今どおり | 上限前に何も捨てない形なら満たす |
| 3.3 捨てる字の選び方が決定論 | — | **Constraint**: std の `HashMap`（`RandomState`）は走りごとに並びが変わる。並びに頼る捨て方（「最初に見つかった物」・同点の古さ）は決定論にならない |
| 4.1 測れない字の error を重ねない | `None` を台詞のあいだ覚えて試し直さない（`measure`） | **Missing**: 上限で `None` を捨てると次の引きで測り直して error がもう 1 件出る。`None` の扱いを決める要あり。error は `create_line_layout`・`device_err`（`draw.rs`）の中で出るので、抑えるには測らないこと自体が要る |
| 4.2 初めて上限に届いたら 1 度記録 | — | **Missing**: 1 度だけの印（共有の物に `Cell<bool>`） |
| 4.3 既存の行を変えない | — | 新しい行を足すだけにする |
| 5.1 上限前は測り直しを増やさない | — | 上限前に捨てない形なら満たす。引きの道で書き込む形（LRU の時刻の更新）は測り直しは増やさないが、1 字ごとの CPU を少し足す |
| 5.2 release の待機の走りで判定が通る | `invoke-perf-run.ps1`＋`judge-perf.py` | **Constraint**: CPU を採否に使う走りは静かな机が要る（`-ConfirmQuiet`／`-AutoQuiet`）。同じウェーブの `idle-alloc-churn` のメモリの走りは机なしで並走するので、走りの時刻を合わせる要あり |
| 5.3 通らないとき測り直しの回数を並べる | 測りの回数の数え口は無い（`probe_format_creations` は書式の生成の数で、試験だけ） | **Missing**: 測った回数（上限で捨てた字の測り直しを含む）を数えて記録に出す口。`-RustLogExtra` で debug の行を載せられる |
| 6.1〜6.5 決定論の試験 | 2.3 節の型 | **Missing**: 合計を読む `#[cfg(test)]` の口・小さい上限で作れる試験だけの入口（本番の上限を超える種類の字を実の DirectWrite で測ると 1 万件単位の probe になる） |
| 6.6・7.4 既存の試験を緑・1,000 行 | — | 7 節の行数 |
| 7.1〜7.3・7.5 範囲 | — | `areka-emo-text` の中だけで足りる。触るのは `draw_metrics.rs`・`actor_decoration.rs`・`actor.rs`（欄 1 つ）・`actor_present.rs`（引数 1 つ）・兄弟の試験 |

## 4. 実装の選択肢

### 選択肢 A: 残す字だけ共有の表へ（2 段・予算 1 つ）

- 台詞をまたいで残す字（既定の見た目の 1 スカラーの成功）を、`TextLayerRuntime` が持つ共有の表（新しい型・`draw_metrics.rs` の中）に入れる。鍵は「測りの条件（顔・太字・斜体・大きさのビット・書字方向）と字」。
- 台詞の寿命の字（既定でない見た目・クラスタ・`None`）は今どおり場所ごとの表に置き、`sync_talk` の決まりも今のまま。
- 予算は共有の段と全部の場所の台詞の段の合計を 1 つで数える（場所の表の入れ・`retain`・`Drop` で増減）。
- 上限を超えたら共有の段から捨てる。共有の段が空でもなお超えるとき（1 つの台詞で上限を超える・要件 1.4）は、入れようとしている場所の台詞の段から捨てる。
- ✅ emo2 の 2 つの場所が同じ書体・大きさ・書字方向なら、同じ字を 1 回だけ測って 1 件だけ持つ（今の半分）。
- ✅ 捨てる先（共有の段）が 1 か所なので、他の場所へ手を伸ばす登録簿が要らない。
- ✅ 場所を除いても共有の段の字は上限の内に残る（要件 1.5 の「数え続ける」側）。
- ❌ 測らない場所の台詞の段は遅い揃え（`sync_talk`）まで残り、予算を食ったまま他から捨てられない。合計の厳密な上限は「台詞の段の合計が上限を超えない」ことにも頼る。台詞の段にも上限の取り分を持たせるか、超えたら入れずに測る（覚えない）か、の決めが要る。
- ❌ 測りの条件を表す鍵（顔は `String` を持つ）を 1 件ごとに持つと重いので、番号へ置き換える索引（共有・小さい表）が要る。

### 選択肢 B: 場所ごとの表のまま共有の数え口

- `DWriteMetrics` の表は今のまま。共有の `Rc<予算>`（合計・上限・届いた印）を足し、入れるたび・`retain` のたび・`Drop` で増減する。
- ✅ 表の形と `sync_talk` は変わらない。要件 2.3・3.1 は構造のまま守られる。
- ❌ 上限を超えたとき自分の表からしか捨てられない。黙った古い場所が予算を握ったままだと、新しい場所は自分の表が空で捨てられず、覚えられない（毎回測る）か、上限を破るかになる。避けるには全部の場所の表への弱い参照の登録簿（`Rc<RefCell<Vec<Weak<…>>>>`）が要る。
- ❌ 場所ごとに表の倍々の伸びの余りを持つので、上限での大きさが A・C より大きい（1 件あたり最大 約 160 バイト・5 節）。同じ字を場所の数だけ持つ。

### 選択肢 C: 全部を 1 つの表へ（段と持ち主の印）

- 台詞の寿命の字も共有の表に入れ、1 件に「残す段／台詞の段（持ち主の場所・台詞の番号）」の印を付ける。
- 台詞の切れ目で持ち主の台詞の段を外すには、表全体をなめる（上限の件数ぶん・台詞ごと）か、古い台詞の印の字を「無い物」と見なして放っておく（捨て方で消える）かのどちらか。
- ✅ 捨てる先も数え口も 1 つで、上限が厳密に閉じる。
- ❌ 後者（放っておく）は、待機でも古い台詞の字が上限まで溜まり続ける。今は台詞ごとに消えている物なので、メモリの形が今より悪くなり、emo2 の使い方でも上限に届きうる（要件 1.7 に反しうる）。前者（なめる）は台詞ごとに上限の件数ぶんの走査が増える（要件 5 の CPU）。
- ❌ 1 件ごとの印のぶん重い。

### 捨て方の候補（A・C の共有の段に当てる）

| 候補 | 中身 | 決定論 | 上限前の CPU | 上限後 |
|---|---|---|---|---|
| ① 届いたら共有の段を全部捨てる | 予算を超えたら共有の段を空にする（場所の台詞の段は残す） | 並びに頼らないので決定論 | 引きの道は今と同じ（書き込みなし） | 次の台詞の頭でよく使う字を一度に測り直す（届くたびに 1 回）。病的なゴーストだけの話 |
| ② 近似の LRU（u64 の通し番号＋まとめ捨て） | 1 件に `Cell<u64>` の最後に使った番号。超えたら下限（例: 上限の 7/8）まで、番号の小さい順に `select_nth_unstable` でまとめて捨てる | 番号が一意なので並びに頼らず決定論 | 引きごとに番号の書き込み（`Cell`）が 1 つ増える。1 件 8 バイト増える | よく使う字が残る。上限を超える種類の字を順に回す台詞（循環）では LRU の最悪で毎回外れる |
| ③ 台詞の番号で粗い古さ＋鍵で同点を割る | 1 件に「最後に使った台詞の番号」（u32）。超えたら古い台詞の物から、同点は鍵の順で捨てる | 同点を鍵の順で割れば決定論 | 引きごとに書き込み（同じ台詞なら値は同じ） | ② に近い。捨てるときに並べ替えが要る |

- 入れずに測る（覚えない）だけの形は、新しい字ほど毎回測り直すので推さない（候補に挙げるだけ）。
- **調べ（設計の段）**: 1 つの台詞で上限を超える場合（要件 1.4）、提示が毎フレーム配置し直すのか（`FrameMemo`・`BreakMemo` が配置を省く条件）で、②の循環の最悪が毎フレームの測り直しになるかが決まる。

### 測れなかった字（`None`）の扱いの候補（要件 4.1）

1. `None` は捨てる対象から外し（台詞の切れ目まで残す）、予算には数える。全部が `None` で上限を超える病的な場合だけ要件 1.4 の厳密さを欠く。
2. 成功の字を先に捨て、`None` は最後に捨てる。最後まで来たら error が重なりうる（装置が壊れている場合だけ）。
3. 字ごとでなく「測りの条件」ごとに失敗を覚える小さい表を別に持ち、そこに当たれば測らない。今より error の件数が減る向きに変わる（字ごとに 1 件 → 条件ごとに 1 件）。行の文言は変えないが件数の意味が変わる。

## 5. 上限の単位と値（バイトの計算）

前提（計算）: std の `HashMap`（hashbrown）は `n` 件に `n ≤ 枠×7/8` を満たす 2 の冪の枠を取り、1 枠＝1 件の大きさ＋制御 1 バイト（＋全体で 16 バイト）。`Arc<str>` の塊は 16 バイト（数）＋字のバイト。Windows の既定のヒープは 16 バイト刻みで頭書きが付くので、1 スカラーの字の塊を保守的に 48 バイトと置く。

1 件の大きさの見込み（A の共有の段・鍵を番号 u32 に置き換えた形）:

- 今: `Arc<str>` 16 ＋ `Option<GlyphProbe>` 20 ＝ 36 → 40 バイト。
- A（番号つき）: ＋u32 4 ＝ 40 バイト。②の u64 の番号を足すと 48 バイト。

上限の件数ごとの大きさ（枠の伸びの余りを含む、上限での最大。計算）:

| 上限の件数 | 枠 | 1 件 40 バイト | 1 件 48 バイト | 底 246.4 MB に対し（48 バイト） |
|---|---|---|---|---|
| 16,384 | 32,768 | 2.13 MB | 2.39 MB | 0.97 % |
| 28,672（＝32,768×7/8） | 32,768 | 2.72 MB | 2.98 MB | 1.21 % |
| 32,768 | 65,536 | 4.26 MB | 4.78 MB | 1.94 % |
| 57,344（＝65,536×7/8） | 65,536 | 5.44 MB | 5.96 MB | 2.42 % |
| 114,688（＝131,072×7/8） | 131,072 | 10.88 MB | 11.93 MB | 4.84 % |

- 上限を「2 の冪の枠 × 7/8」に置くと、上限に届いても枠が倍に伸びず、余りが出ない（32,768 件は枠が 65,536 に伸びて損）。
- 伸びの瞬間は古い枠と新しい枠が一時に並ぶ（57,344 件の上限なら 32,768 枠の 1.6 MB が足され、最大 約 7.6 MB・3.1 %）。記録に載せるかは決め。
- B の形は場所ごとに伸びの余りを持つので、上限での最大は 1 件あたり 約 160 バイト（伸びた直後の 7/16 の詰まり・48 バイトの枠）×上限の件数（57,344 件で 約 9.2 MB・3.7 %）。
- 台詞の段（場所ごとの表）とクラスタ: クラスタの字のバイトには上限が無い。件数だけの上限ではバイトが閉じないので、**重み（1 件の固定分＋字のバイト）で数える**か、**長いクラスタは覚えない**（例: 字のバイトが一定を超えるクラスタは測るだけ）かの決めが要る。重みで数えれば件数の上限も同時に閉じる。
- emo2 の使い方（場所 2 つ・1 場所 448 件以下）と、常用漢字 2,136 字＋仮名・英数・記号で 1 場所 約 3,000 字、JIS 第 2 水準まで使う重いゴーストで 約 7,000 字の見込みから、28,672 件以上ならどれも要件 1.7 を余裕で満たす（見込み。実の数は記録 A-3 の `heap-1` から引き直す）。

## 6. 規模と危険

- **規模: M（3〜7 日）**。触るのは `areka-emo-text` の中の 4〜5 ファイルで、決まった型（`RefCell`・`Cell`・兄弟の試験・`#[cfg(test)]` の観測口）の上に載る。ただし共有の段の型・予算・捨て方・`None` の扱い・記録・試験の入口を新しく組み、release の待機の走りを 1 本（以上）取る。
- **危険: 中**。捨て方の決定論（`RandomState`）、台詞の寿命の決まりを共有の表の上で同じに保つこと、`None` を捨てたときの error の重なり、待機の CPU の判定に静かな机が要ること（同じウェーブのメモリの走りと時間を合わせる）が新しい。測りの値そのものと書式の作り方は変えないので、描画の結果の危険は低い。

## 7. 触りそうなファイルの行数（1,000 行の目安）

| ファイル | 今の行数 | 見込みの変化 |
|---|---|---|
| `crates/areka-emo-text/src/draw_metrics.rs` | 644 | 新しい型（共有の段・予算・捨て方・記録）と `new_shared` の引数。＋150〜250 行で 800〜900 行。余地は 約 350 行 |
| `crates/areka-emo-text/src/draw_metrics_styled_tests.rs` | 635 | 上限・測り直し・取り違え・台詞の切れ目の試験。余地は 約 365 行 |
| `crates/areka-emo-text/src/draw_probe_invariant_tests.rs` | 301 | 試験の置き場の第 2 候補（余地 約 700 行） |
| `crates/areka-emo-text/src/draw_format_metrics_tests.rs` | 943 | 余地 57 行。足さない方がよい（`DWriteMetrics::new` の呼び手 3 か所は `new` の形を変えなければ触らない） |
| `crates/areka-emo-text/src/actor_decoration.rs` | 350 | `build_actor_render` に共有の物を渡す数行 |
| `crates/areka-emo-text/src/actor.rs` | 850 | `TextLayerRuntime` に欄 1 つと作るところ 1 行 |
| `crates/areka-emo-text/src/actor_present.rs` | 864 | `build_actor_render` の呼び出しに引数 1 つ |
| `crates/areka-emo-text/src/draw_catalog.rs` | 370 | A・B・C とも原則触らない |
| `crates/areka-emo-text/src/viewbox_draw.rs` | 366 | 触らない（`request_clear` の `forget_talk` のまま） |

- `DWriteMetrics::new`（自前の台帳と自前の共有の物を作る入口）の形を変えなければ、試験 20 ファイル・`tests/support/fixture.rs`・`examples/emo-text-layer/drive.rs` の呼び手は触らずに済む。`new_shared` の本番の呼び手は 1 か所（`actor_decoration.rs:65`）、試験の呼び手は 3 か所（`draw_metrics_styled_tests.rs:356,566`・`viewbox_draw_decoration_face_tests.rs:233`）。

## 8. 設計の段への申し送り

### 推す向き（決めではない）

- 捨てる先が 1 か所に集まり、emo2 の 2 つの場所の重複も消える **A** が、要件 1.2・1.5・3.1 を同時に満たしやすい。B は登録簿が要り、C は台詞の寿命の決まりとメモリの形が今より悪くなる。
- 捨て方は、上限前の CPU が今と同じで決定論が並びに頼らない ① が最も小さい。上限に届いた後の測り直しを減らしたいなら ②。上限が 1.7 のとおり実の使い方で届かない大きさなら、① で足りるかの判断材料になる。

### 調べ（Research Needed）

1. 別々に作った同じ設定の書式（場所 A の束縛書式と場所 B の試験用書式）が、全部の字で 1 ビットも同じ値を返すこと（要件 2.4 を共有の段で守る根拠）。先例の試験 `the_shared_catalog_constructor_measures_the_same_as_the_owning_one` の型で確かめられる。
2. 1 つの台詞で上限を超える種類の字を使うとき、提示がどの頻度で配置し直すか（`FrameMemo`・`BreakMemo`）。捨て方 ② の循環の最悪の重さが決まる。
3. 実走の `run.log` に上限の記録・測り直しの回数の行を載せる level と target（既定の `RUST_LOG` は `info,areka_emo_present=debug`。debug なら `-RustLogExtra areka_emo_text=debug` が要る）。
4. `ResolvedFont::height` が拡大率の再追従で変わるか（変わるなら、再追従のたびに共有の段の測りの条件が増え、番号の索引が伸びる）。
5. release の待機の判定の走りの水準（`short` 7 分か `long` 25 分か。README は「CPU の数値目標は長時間水準でしか結論を出さない」）と、静かな机を取る時刻（同じウェーブの `idle-alloc-churn` のメモリの走りは机なしで並走する）。

### 設計の段で決めること（要件の議論から回した物）

1. 表の持ち主: A（残す字だけ共有の表へ・予算 1 つ）／B（場所ごとの表のまま共有の数え口）／C（全部を 1 つの表へ）。分析の見立ては A。
2. 共有の鍵: 顔・太字・斜体・大きさのビット・書字方向と字で組む形と、顔（`String` を含む）を番号の索引へ置き換えるか。拡大率の再追従で索引が伸びないか。
3. 上限の単位: 件数か、重み（1 件の固定分＋字のバイト）か。長いクラスタは覚えずに測るだけにするか。
4. 上限の値: 28,672／57,344／114,688 件ほか（要件の議論で決めた物差しを満たす値）。伸びの瞬間に古い枠と新しい枠が一時に並ぶ分を記録の計算に含めるか。
5. 捨て方: ① 届いたら共有の段を全部捨てる／② u64 の通し番号の近似 LRU・まとめ捨て／③ 台詞の番号の粗い古さ。どれも `HashMap` の並びに頼らない決定論にする。
6. 台詞の寿命の字（既定でない見た目・クラスタ・`None`）の予算への数え方と捨て方（1 つの台詞で上限を超える場合）。黙った場所の台詞の段が遅い揃えまで予算を握る件。
7. 測れなかった字（`None`）: 捨てない／最後に捨てる／測りの条件ごとに失敗を覚える。
8. 測り直しの回数を記録に出す行（level・target）。
9. 試験だけの小さい上限の入口と、合計を読む `#[cfg(test)]` の口。置き場は `draw_metrics_styled_tests.rs` か `draw_probe_invariant_tests.rs`。
10. 共有の物の寿命: `TextLayerRuntime` に持たせるか。装置の作り直しを越えて残すか。
11. （任意）1 件を軽くする: 1 スカラーの字は `char` の鍵にして `Arc<str>` の塊をなくす（1 件 約 4 割減の見込み）。

---

# 設計の段の調べと決め（2026-12-07・main `acb0bffc5`）

## Summary

- **Feature**: `dwrite-metrics-cache-cap`
- **Discovery Scope**: Extension（既存の文字層の控えの持ち方を替える・light discovery）。外の依存は足さないので外部の調べは無し。
- **Key Findings**:
  - 字の値は「`try_create_format` の引数（家族名・太字を重ねた太さ・斜体を重ねた形・幅・大きさ）と書字方向」と字だけで決まる。束縛書式も試験用書式も同じ 2 つの関数（`try_create_format`・`DirectionRecipe::for_mode`）を通るので、この組（`ProbeCond`）を鍵にすれば場所の間で値を共有しても取り違えない。今の `FontKey` は候補列の名前で、全滅の候補列の顔と書字方向を持たないので鍵に足りない。
  - 字の大きさは image px で拡大率に依らない（`ResolvedFont::resolve_with_background(model, background)` は拡大率を受け取らない）。再追従で描画資源を作り直しても測りの条件は同じ＝共有の残す段は再追従を越えてそのまま当たる（今は再追従のたびに全部測り直している）。
  - 待機で台詞が止まっている間は `FrameMemo` が配置を省き、控えを引かない。控えを引くのは配置をやり直すフレーム（見える字の数・項目の数などが変わったとき）だけ。

## Research Log

### 調べ 1: 別々に作った同じ設定の書式は同じ値を返すか（ギャップ分析 8 節の調べ 1）
- **Context**: 場所 A の束縛書式で測った値を場所 B が引いてよいか（要件 2.4）。
- **Sources Consulted**: `draw.rs:342-388`（`create_text_format`・`try_create_format`）、`draw_metrics.rs:282-306`（`probe_format_for`）・`340-356`（`probe`）、既存の試験 `the_shared_catalog_constructor_measures_the_same_as_the_owning_one`（別々に作った計測器が同じ値）。
- **Findings**: 書式の設定は `try_create_format` の 5 つの引数（locale は定数 `ja-JP`・コレクションは既定）と `DirectionRecipe::for_mode(mode)` の 4 つの欄だけで決まる。`probe` が書式から読むのは `GetFontSize()` だけで、ほかの入力は字と `self.mode`。
- **Implications**: 鍵 `ProbeCond` ＝（家族名・`weight_with(bold)`・`style_with(italic)`・`stretch`・大きさのビット・書字方向）。同じ条件の計測器 2 つで値がビットで同じことを試験で固定する（設計の Integration Tests 4）。

### 調べ 2: 配置をやり直す頻度（調べ 2）
- **Context**: 1 つの台詞で上限を超えるとき、空け方の最悪がどのくらいの頻度で起きるか。
- **Sources Consulted**: `actor_present.rs:426-499`（`FrameKey`・`FrameMemo::matches`）・`757-804`、`segment.rs:198-227`（`BreakMemo`）。
- **Findings**: 配置（`arrange_lines`）は `FrameKey`（見える字の数・項目の数・選択肢・押した境目・消した回数・強調・先読みの回数）か配置の入力が変わったフレームだけ。台詞の表示中は字が 1 つ見えるたびにやり直す。待機で台詞が止まっている間はやり直さない。`BreakMemo` は区切り（BudouX）の覚えで、控えとは関係しない。
- **Implications**: 上限前の引きの重さは台詞の表示中だけ待機の CPU に効く。1 つの台詞で上限を超える病的な台本では、字が見えるたびに空けて測り直す（どの捨て方でも循環する使い方では同じ）。

### 調べ 3: 記録の level と target（調べ 3）
- **Sources Consulted**: `.kiro/steering/logging.md`（info＝ライフサイクル）、`tools/perf/invoke-perf-run.ps1:212`（既定の `RUST_LOG` は `info,areka_emo_present=debug`）、`invoke-perf-run.ps1` の smoke の auto-exit（走りは自分で終わる）。
- **Findings**: info なら `-RustLogExtra` なしで実走の記録に載る。`tools/perf` を直す要が無い。
- **Implications**: 上限に初めて届いた行と、控えを閉じる行（累計）の 2 つを info で足す。target は既定（`areka_emo_text::draw::probe_cache`）。字ごとの行は出さない。

### 調べ 4: `ResolvedFont::height` は拡大率で変わるか（調べ 4）
- **Sources Consulted**: `draw.rs:141-166`（`ResolvedFont::height` の doc「image px」）、`actor_decoration.rs:229-250`（`resolve_with_background(model, background)`）、`actor_attach.rs:313-360`（`refresh_actor_binding`）。
- **Findings**: 変わらない。拡大は D2D の変換行列で、字は image px のまま測る。
- **Implications**: 条件の表は再追従で伸びない。条件の数は、入っているバルーンと箱の既定の見た目の種類までしか増えない。

### 調べ 5: 待機の判定の走り（調べ 5）
- **Findings**: CPU の判定は long の水準（約 25 分）だけが合格を返す。CPU を採否に使う走りは排他テストの机を取る（`-ConfirmQuiet`／`-AutoQuiet`）。同じウェーブの `idle-alloc-churn` のメモリの走りは机なしで並走するので、時刻を分ける。
- **Implications**: 設計の Testing Strategy の Performance の手順。

### 調べ 6: 既存の試験と字面の檻への影響
- **Sources Consulted**: `draw_format_metrics_tests.rs:555-830`（`DRAW_FACADE_SOURCES`・`probe_format_for` の字面の檻）、`cached_probe_count` の呼び手（`draw_metrics_styled_tests.rs` 14 か所・`draw_format_metrics_tests.rs` 6 か所）、`new_shared` の呼び手（本番 1・試験 3）、info を数える試験（`attach_wiring_test.rs`・`actor_region_collapse_tests.rs`・`tests/areka_balloon_fixture/definition.rs`・`tests/support/fixture.rs`）。
- **Findings**: 字面の檻は `fn probe_format_for(&self, key: &FontKey)` の署名・顔の導出の 3 行・`try_create_format(` の数 1・`.create_text_format(` の 0 を読む。新しいファイルを足さないので `DRAW_FACADE_SOURCES` の一覧は変わらない。`cached_probe_count` の期待（成功の件の数）は 2 段に分けても同じ数になる。info を数える試験は全部、文言か target で絞っている。
- **Implications**: `probe_format_for` と `probe` の本文に触らない。`DWriteMetrics::new` の形を変えない（`tests/`・`examples/`・`draw_format_metrics_tests.rs` を触らない）。

### 使った手引き
- `kiro-spec-design` の `rules/design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`、テンプレート `design.md`・`research.md`。
- 開発者の方針（記憶）: あるべき姿で決め作業の量を推奨の根拠にしない・使い回しより先に写す物を軽くする（`Rc` の写し・`Copy` の値・`char` の鍵）・1 フレーム遅らせる解を取らない・log-first（記録なしの失敗経路を作らない）。アーキテクチャ決定の索引に、この設計と当たる決めは無い（描画は D2D のまま・値の求め方は変えない）。

## Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| A（採る） | 残す字だけ全部の場所で 1 つの表・台詞の段は場所ごと・重み 1 つで数える | 捨てる先（残す段）が 1 か所・場所の重複が消える・再追従で残る・台詞の切れ目の決まりを場所ごとに今のまま保てる | ほかの場所の台詞の段は空けられない（入れずに値だけ返して上限を守る） | ギャップ分析の見立てどおり |
| B | 場所ごとの表のまま共有の数え口 | 表の形が今のまま | ほかの場所の表から捨てるには登録簿が要る・場所ごとに伸びの余りを持つ・同じ字を場所の数だけ持つ | 退けた |
| C | 全部を 1 つの表に・段と持ち主の印 | 捨てる先が 1 つで厳密 | 台詞の切れ目に表全体をなめるか、古い台詞の字を上限まで溜める（今より悪い形） | 退けた |

## Design Decisions

### Decision: 表の持ち主（設計の段で決めること 1・10）
- **Selected Approach**: A。残す段・条件の表・帳簿は `ProbeCache`（`TextLayerRuntime` が 1 つ持つ・寿命はランタイムと同じ）。台詞の段は各 `DWriteMetrics` の `TalkProbes`。
- **Rationale**: 上限を場所をまたいで 1 つにするには、帳簿の持ち主が 1 つ要る。残す段だけを共有すれば、台詞の切れ目の決まり（場所ごとの既定の見た目）を場所ごとの表のまま保て、共有の表の上で段を分ける印が要らない。
- **Trade-offs**: ほかの場所の台詞の段に手を伸ばさない代わりに、それらが上限を埋めたときは入れずに値だけ返す（病的な場合だけ）。

### Decision: 共有の鍵（2・11）
- **Selected Approach**: 残す段の鍵は `(CondId, char)`。`CondId` は `ProbeCond`（書式の入力そのもの）の番号で、計測器が生まれたときに 1 度引く。台詞の段は今の `FontKey → Arc<str>` のまま。
- **Rationale**: 残す段には 1 スカラーの字しか入らないので `char` で足り、`Arc<str>` の塊が消える（1 件の重み 64 バイト・今の 1 件 約 65〜120 バイトより軽い）。引きの検索が `(u32, char)` の 1 回になり、今より軽い。家族名の文字列を字ごとにハッシュしない。
- **Follow-up**: 条件の重みは最初の字を入れるときに足し、上限で空けたときに返す（字を持たない条件は場所の決まった分）。

### Decision: 上限の単位と値（3・4）
- **Selected Approach**: 単位はバイトの重み（1 件・1 鍵・1 条件の最悪の実のバイト）。値は 4 MiB。
- **Rationale**: クラスタの字の長さに上限が無いので、件数ではバイトが閉じない。重みは表の伸びの余り（詰まり 7/16）とヒープの刻みと頭書きを含めた最悪で置くので、帳簿 ≤ 上限から実の大きさの最大（伸びの瞬間を含め 約 6.1 MB）が出る。長いクラスタも覚えずに済ませる特別な道を作らずに、重みが長さぶん重くなるだけで閉じる。
- **Trade-offs**: 帳簿は実のバイトより大きめに数える（上限に届くのが実より早い側へ寄る）。

### Decision: 捨て方（5）
- **Selected Approach**: ①（上限を超えたら残す段を丸ごと手放す。なお足りなければ入れようとしている場所の台詞の段の成功を手放す。なお足りなければ入れない）。
- **Alternatives Considered**: ② 近似の LRU（u64 の通し番号・まとめ捨て）、③ 台詞の番号の粗い古さ、2 世代の表。
- **Rationale**: 上限は実の使い方の数倍（7,000 字 × 場所 2 つで 25 %）で、空けるのは病的なゴーストだけ。空けた後の測り直しは今の台詞の字だけで、上限ぶんの新しい字の測りに対する上乗せは「台詞の字の数 ÷ 上限の件数」に収まる。②③ は引きごとに書き込みを足し、循環する使い方では ① と同じく外れる。表を丸ごと手放すので並びに頼らず決定論。
- **Follow-up**: 議論の段の議題（設計の Open Questions 1）。

### Decision: 台詞の寿命の字と失敗（6・7）
- **Selected Approach**: 台詞の寿命の字は場所ごとの `TalkProbes` に置き、全部帳簿に数える。失敗（`None`）は台詞のあいだ上限でも捨てない。失敗すら入れられないときは、その見た目をその台詞のあいだ測らない（`suppressed`）。
- **Rationale**: 失敗を捨てると、測り直して `error!` を重ねる（4.1）か、測り直して成功し値が変わる（2.1）。失敗を上限の外に置くと、コードが許す最大が閉じない（1.6）。3 つを同時に守れる形は、失敗を捨てずに覚えられなくなった時点で見た目ごと測りを止める形だけ。その状態では、その見た目の後の字が成功したかもしれない字も縮退値になる（2.2・2.4 の字面から外れる唯一の場合・DirectWrite が同じ台詞で約 3 万件の別々の字に失敗したときだけ）。
- **Follow-up**: 議論の段の議題（設計の Open Questions 3）。

### Decision: 記録（8）
- **Selected Approach**: 上限に初めて届いたら info を 1 行（控えの寿命に 1 回）。台詞の切れ目に控えの累計（測った回数・空けた回数・帳簿の最大）を debug で 1 行（控え全体で 1 行・測った回数が増えたときだけ・target `areka_emo_text::draw::probe_cache`）。
- **Rationale**: 既定の `RUST_LOG` で実走に載り、`tools/perf` を直さずに要件 5.3 の数を取れる。字ごと・空けるごとの行は出さない。

### Decision: 試験の口と置き場（9）
- **Selected Approach**: `ProbeCache::with_cap`（試験だけの上限）・`weight`・`probes`・`cap`（どれも `#[cfg(test)]`）。上限と測り直しの試験は `draw_metrics_styled_tests.rs` の §10、場所の間の値の一致は `draw_probe_invariant_tests.rs`。
- **Rationale**: styled は `metrics` の子で非公開の型に届く（635 行＋見込み 250〜300 行）。invariant は 301 行で余地がある。

## Synthesis

- **Generalization**: 「場所ごとの控え」と「場所をまたいだ上限」は、どちらも「値を決める入力で引く 1 つの控え」の特別な場合。値を決める入力（`ProbeCond`）を鍵にしたことで、場所の数・再追従・装置の作り直しに依らない 1 つの残す段になった。台詞の段は、場所ごとの既定の見た目という場所に固有の決まりを持つので、場所ごとのまま残した。
- **Build vs Adopt**: LRU のクレートは依存を足せない（要件 7.1）うえ、選んだ捨て方（丸ごと手放す）には要らない。std の `HashMap` だけで組む。
- **Simplification**: 台帳（`FontCatalog`）は共有しない（台詞の番号の意味が変わる）。控えはほかの場所の台詞の段に手を伸ばさない（登録簿を作らない）。条件の番号の表は、字を持たない条件をすぐ空け、字を持つ条件は上限で空けるときにだけ片付ける（参照の数え直しの仕組みを別に作らない）。

## Risks & Mitigations

- 1 つの台詞だけで上限を超える台本で、字が見えるたびに測り直す — 上限を実の使い方の数倍に置く。描き切ることは保つ（1.4）。
- 失敗で上限が埋まった状態で、成功したかもしれない字が縮退値になる — DirectWrite が同じ台詞で約 3 万件の別々の字に失敗したときだけ。議論の段で譲る要件を決める。
- `draw_metrics.rs` が 1,000 行の目安に近づく（見込み 880〜920 行） — doc を縮める。本番の型は分けない（新しいファイルは足せない）。
- 控えの寿命が描画資源からランタイムへ延びる — 値は決定論なので `FrameMemo` の前提は保たれる。書体のファイルが同じ名前のまま入れ替わる場合だけ古い値が残りうる（今も描画資源の寿命のあいだは同じ）。

## 設計の議論の決め（2026-12-07・全議題を推奨案で確定）

1. 黙った場所の古い台詞の段: 全部の場所の台詞の段を `ProbeCache` の席に持たせ、上限で台詞の番号が進んだ古い表を最初に捨てる。理由＝古い表はその場所が次に測るとき `sync_talk` で捨てられる物なので、先に捨てても測り直しは増えない。これで縮退値に落ちる道は、今の台詞の失敗で上限が埋まったとき（装置が壊れたとき）だけに狭まる。設計の点検（`design-validation.md` の決めるべき点 1）が、元の形の条件の書き方が狭すぎることを見つけた。
2. 新しいソースファイル 1 つ（`draw_probe_cache.rs`）: `file_length_guard_test.rs` の 1,000 行は硬い線で、`draw_metrics.rs` の見込みは doc の密度から 1,050〜1,100 行になりうる。C36 の「emo-text に新しいファイルを足す 1 本だけの席」は空いていて、同じウェーブに emo-text を触る spec はほかに無い。`draw_catalog.rs` へ置く案は、フォント候補の台帳と控えの役目が混ざるので採らない。
3. 空け方は表を丸ごと手放す（古い台詞の段 → 残す段 → 自分の成功）。引きに書き込みを足さず、表の並びに頼らない。
4. 上限は重み 4 MiB（実の最大 約 6.1 MB・底の 約 2.5 %）。
5. 控えの寿命は `TextLayerRuntime` と同じ。
6. 控えを閉じる記録は `Drop` の info 1 行。実装の最初で smoke の走りで出ることを確かめ、出なければ debug の台詞の切れ目ごとの行へ替える（走りの結果で debug の行へ替えた。下の「控えの累計の記録の走り」）。

## 控えの累計の記録の走り

- 走り 1（替える前）: 本体の短い走り（short・dev・emo2・机なし）を 1 本。コマンドは `pwsh -NoProfile -File tools/perf/invoke-perf-run.ps1 -Profile short -Build dev -GhostRoot <ワークツリー>\target\nar-samples\manual\emo2\ghost\emo2 -BalloonRoot <ワークツリー>\target\nar-samples\manual\emo2\ghost\emo2\balloon\emo2-kakukaku -OutDir <ワークツリー>\target\dwrite-metrics-cache-cap\task3-short -ConfirmQuiet`（2 つの根は `nar-sample-path -- emo2` の `folder=`・`balloon.emo2-kakukaku=`）。記録は `target\dwrite-metrics-cache-cap\task3-short\run.log`。字は組まれた（`areka_emo_text::actor::present` の装着の行がある）が、「字の幅の控えを閉じる」の行は 0 行。
- 替えた形: `Drop` の info をやめ、`ProbeCache::reset_talk` の中で debug の「字の幅の控えの累計」（欄 `probes`・`overflows`・`peak`・`cap`）を出す。台詞の切れ目ごとに控え全体で 1 行で、前の行から測った回数が増えたときだけ出す。
- 走り 2（替えた後）: 走り 1 と同じコマンドに `-RustLogExtra 'areka_emo_text::draw::probe_cache=debug'` を足し、`-OutDir` を `task3-short-debug` にした。記録は `target\dwrite-metrics-cache-cap\task3-short-debug\run.log`。行は 31 行で、最後の行は `DEBUG areka_emo_text::draw::probe_cache: 字の幅の控えの累計 probes=201 overflows=0 peak=13024 cap=4194304`。
- 決め: 5.2 の走りは `-RustLogExtra 'areka_emo_text::draw::probe_cache=debug'` を足す（target は `draw::probe_cache` で、`draw::metrics` ではない）。

## release の long の待機の走りと判定

- 判定の走り（走り 2）: 排他テストの机と単独の机を取り、release 版で long（約 25 分）の待機の走りを 1 本取った。コマンドは `pwsh -NoProfile -File tools/perf/invoke-perf-run.ps1 -Profile long -Build release -GhostRoot <ワークツリー>\target\nar-samples\manual\emo2\ghost\emo2 -BalloonRoot <ワークツリー>\target\nar-samples\manual\emo2\ghost\emo2\balloon\emo2-kakukaku -OutDir <ワークツリー>\target\dwrite-metrics-cache-cap\task52-long-release-2 -RustLogExtra 'areka_emo_text::draw::probe_cache=debug' -AutoQuiet -Goal idle-cpu-load`（SSP は並べない）。静かさは機械の確かめで通った（`CHECK-QUIET RESULT stage=before verdict=QUIET code=0`）。走りは 1501 秒・CPU の採取 100 点。
- 記録: `target\dwrite-metrics-cache-cap\task52-long-release-2\run.log`（同じフォルダに `cpu.csv`・`run-meta.txt`・`procs.csv`・`quiet-before.txt`）。
- 判定: `python tools/perf/judge-perf.py <記録のフォルダ>\run.log <記録のフォルダ>\cpu.csv --mode verdict --build release` の結果は `JUDGE-PERF RESULT code=0`（総合 合格）。
  - ⑴ コマ適用間隔の p95: 合格（161.343ms・506 本・上限 172.5ms）
  - ⑵ 定常状態の catch-up 件数: 合格（0 件）
  - ⑶ 定常状態の表示用バッファの新規確保: 合格（合計 0）
  - ⑷a アイドル CPU（1 コア換算・定常平均）: 合格（2.04%・上限 3.0% 未満・p50 1.6%・p95 6.2%・最大 7.8%）
  - ⑷b 20 分超で単調上昇しない: 合格（頭打ち＝定常到達）
- 控えの累計: 「字の幅の控えの累計」の行は 104 行。最後の行は `DEBUG areka_emo_text::draw::probe_cache: 字の幅の控えの累計 probes=431 overflows=0 peak=27744 cap=4194304`。上限に届いた info は 0 件。
- 判定に使わない走り（走り 1）: 同じコマンドで `-OutDir` を `task52-long-release`、静かさを `-ConfirmQuiet` にした走り。排他テストの机だけを取り、並走の cargo のビルドと試験が動いている間に取ったので、CPU の判定としては無効。結果は `JUDGE-PERF RESULT code=1`（⑵ 2183 件・⑷a 9.45%・⑷b 単調上昇。⑴ と ⑶ は合格）。最後の累計の行は `probes=433 overflows=0 peak=27872 cap=4194304`。記録は `target\dwrite-metrics-cache-cap\task52-long-release\run.log`。

## crate の全部の試験と範囲の約束の確かめ

- 試験: `cargo test -p areka-emo-text` は全部緑（lib 1259 件・そのほかの統合試験の束も全部 `ok`・0 failed）。`cargo fmt --all -- --check` は差分なし。`cargo clippy -p areka-emo-text --all-targets` は変えたファイルに新しい警告なし。
- 範囲の確かめ（main との merge-base `8dfc7a88b` から HEAD までの差分）:
  - 触ったのは `crates/areka-emo-text` と `.kiro/specs/dwrite-metrics-cache-cap` だけ。`Cargo.toml`・`Cargo.lock` は差分なし。
  - 足したソースファイルは `crates/areka-emo-text/src/draw_probe_cache.rs`（533 行）だけ。試験ファイルの新規追加は 0（既存の兄弟の試験ファイルへの追記のみ）。
  - 触ったファイルは全部 1,000 行以下（最大は `draw_metrics_styled_tests.rs` の 998 行）。
  - 並走する spec の持ち場（wintf の描画木・当たり判定・入力の段、`areka-seriko`、`areka-emo-compose`、試験の実行ファイルの確保数え、`tools/perf` のヒープ記録）は 1 本も触っていない。
- 上限での実の大きさの最大: 帳簿 4,194,304 バイト（4 MiB）× 伸びの上乗せ 1.45 ＝ 6,081,741 バイト（約 6.1 MB）。`idle-memory-growth` の private の底 246.4 MB（246,400,000 バイト）に対し約 2.47 %（約 2.5 %）で、10 %（24.64 MB）より小さい。
- 上限に届かない見込み（design.md の重みで）:
  - emo2（場所 2 つ）: 残す段 896 件 × 64 ＝ 57,344 バイト＋台詞の段 数 KB ＝ 約 0.06 MB（上限の約 1.5 %）。
  - 約 7,000 字 × 見た目の違う場所 2 つ: 残す段 14,000 件 × 64 ＝ 896,000 ＋ 台詞の段 1,000 件 × 144 ＋ 10 鍵 × 512 ＝ 149,120 → 1,045,120 バイト（約 1.05 MB・上限の約 25 %）。
  - 同じ 7,000 字 × 見た目の違う場所 6 つ: 残す段 42,000 件 × 64 ＝ 2,688,000 ＋ 149,120 → 2,837,120 バイト（約 2.84 MB・上限の約 68 %）。
  - どれも上限に届かず、字を捨てない。
- 裏づけ（release の long の待機の走り）: 帳簿の最大 `peak` は 27,744 バイト（判定に使った走り）と 27,872 バイト（判定に使わない走り）で、上限の約 0.7 %。`overflows=0`・上限に届いた info は 0 件。
