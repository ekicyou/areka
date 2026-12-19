# ギャップ分析: seriko-animation-options

- 分析日: 2026-12-19（ブランチ `claude/kiro-start-seriko-animation-options-011fcb`・main `1bdfd4a89` の上）
- 入力: `requirements.md`（要件 1〜9・仮定 Q1〜Q15）・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の「ウェーブ編成（2026-12-19 棚卸58）」）
- 正典: ukadoc `descript_shell_surfaces` の `animation*.option` 4 項目（ukadoc の MCP で本文を引き直した）
- この文書は分析と選択肢だけを書く。決めは要件の討議と設計の段で行う。

## 1. 要約

- **読み手**: option の行は `crates/areka-parsers/src/shell/decode.rs` の `decode_animations`（481〜488 行目・新しい書式）と `decode_legacy_line`（535〜540 行目・旧書式）で `ShellIssue::OptionIgnored` の警告になって捨てられる。`Animation`（`model.rs` 123 行目）は `id`・`interval`・`patterns` だけで、option を持つ欄が無い。ID の並びを読む既存の関数 `call_targets` は emo-compose にあり（`crates/areka-emo-compose/src/pattern_word.rs`）、1 つでも読めない要素があると全体を捨てる。要件 2.6（読めた ID は使う）とは形が合わない。
- **exclusive**: seriko の再生の始まりは 6 か所に散っている（抽選・3 語の引き金・`always` の自動の開始・呼び出しの `start`・`refresh` の中の 3 語と `always`・hover の始め直し）。門の材料 `SlotGates::may_start` は状態だけを見る形で、3 語の引き金の「見送った回」を消費する道（`Armed::commit` の `playing`）とは別にある。門を `may_start` に足すだけだと、`periodic`・`runonce`・`talk` が排他の終わった後に過去の時刻で鳴り直し、要件 4.5・4.6 に反する。
- **background**: 合成の計画は段ごとに「層 (i) 静的 element → 層 (ii) animation（`animation-sort`）」の順で積む（`plan.rs` の `PlanScratch::open`）。層 (ii) を後ろと前に分ければ描く順は作れるが、`base` の置き換え（`plan_base.rs` は層 (i) と層 (ii) の境の位置 `mid` を前提にする）と、「層の最初の項は `SOURCE_OVER` で描く」読み替え（`plan_mix.rs`）の 2 か所が影響を受ける。
- **shared-index**: ukadoc の「pattern4 まで実行されていたら pattern4 から再スタート」の pattern ID は `patternN` の N（コマの番号）。seriko の `LoopFrame` は並べた後にコマの番号を持たないので、番号を残す欄が要る。引き継ぎは、面を離れる口 `on_surface_changed` で今のコマを控え、面に入る作り直し `refresh` で始め直す形が自然に乗るが、今の `on_surface_changed` は時刻を受け取らない。
- **規模と危険**: M〜L・中。触るファイルはロードマップのウェーブ C44 の表に挙げた一覧より広い（seriko の `looper_calls.rs`・`looper_trigger.rs`・`looper_refresh.rs`・`trigger.rs`・`stop_log.rs` など）。同じウェーブのほかの 5 本はどれも seriko・parsers の shell・emo-compose を触らないので、重なりは 0 のまま。設計の段でウェーブの表の欄を直す。

## 2. 今の作り（調べた所）

### 2.1 読み手（`areka-parsers`）

| 所 | 今の働き | この spec との関係 |
|---|---|---|
| `shell/decode.rs` `decode_animations`（447〜516 行目） | `animationN.<接尾辞>` を ID ごとに 1 つの `Animation` へ束ねる。`interval` は後の行が勝つ（`anim.interval = interval` で上書き）。`option` は `OptionIgnored` にして捨てる | option の行をここで値にする。要件 1.7「後の行だけを使う」は interval と同じ上書きで作れる |
| `shell/decode.rs` `decode_legacy_line`（519〜550 行目） | 旧書式の `Noption` も `OptionIgnored` | 旧書式も同じ読み方へ写す（要件 1.5） |
| `shell/decode.rs` `pattern_target`（556〜566 行目） | 字句の段は `[ ]` の中のカンマしか守らないので、`(` で始まり `)` を含まない欄を `)` まで `,` で継ぎ直す。`)` が無ければ行の終わりまで | `exclusive,(1,3,5)` の並びを継ぐのにそのまま使える。閉じ括弧が無い場合も見分けられる（要件 2.3） |
| `shell/model.rs` `Animation`（123〜130 行目） | `#[derive(Clone, Debug, PartialEq)]`・欄は公開・`Default` は無い | 欄を足すと、`Animation { … }` を直に組むファイル 33 本（emo-atlas 8・emo-compose 10・emo-present 1・parsers 7・seriko 7）が全部書き換わる（brief の「35」は数え方の違い。どちらにしても全部が対象） |
| `shell/model.rs` `ShellIssue::OptionIgnored`（568 行目・747 行目） | 「animation の option を働かせていないので使わない」の `warn!` | 要件 2.8 で、働く行には出さない。新しい崩れの理由（知らない語・崩れた並び・bind への exclusive）を足す先もここ（`ElementOption`＋`ElementOptionFault` と同じ形が先例） |
| `shell/element_options.rs` | element定義のオプションの読み手と崩れの理由 | option の語の読み手を別のファイルに置くときの先例 |
| `shell/legacy.rs` | `LegacyKey::Option { id }` で旧書式の option の行を見分ける | 見分けはそのまま使う（範囲外） |

`call_targets`（`crates/areka-emo-compose/src/pattern_word.rs` 17 行目）は、括弧 `()`・`[]` を外して `,` と `.` で分け、要素のどれか 1 つが数でなければ `Err` を返す。依存の向きは emo-compose → parsers なので、読み手から呼べない。

### 2.2 畳み込み（`areka-emo-compose` の `fold.rs`）

- `surface.append` と 2 つ目の波括弧で足す animation は、**animation 単位で先勝ち**（`add_lines` 298〜317 行目）。すでにある番号の後の行は interval も pattern も捨てる。
- そのため、面に `animation10` があり、追記に `animation10.option,exclusive` の 1 行だけを書くと、その行は animation ごと捨てられる。要件 1.8（どちらのブレスに書いても同じ）は「新しい番号の animation を追記で書く」場合には今の形で満たせるが、「既にある番号に option だけ足す」場合は満たせない。決めが要る（§6 の項目 3）。
- `normalize_animation` は `Animation` を `clone` するので、`Animation` に欄を足せば畳み込みは何もしなくても運ぶ。

### 2.3 再生（`areka-seriko`）

**表**（`table.rs`）: `AnimationTable::from_world_and_films` が面ごとに `LoopAnimation { id, trigger, needs_bind, once_first, hover, frames }` を組む。`frames` はコマの番号の昇順に並べた後で番号を捨てる（`LoopFrame` に番号の欄が無い）。`LoopAnimation` を直に組む試験は seriko の 14 ファイル、`LoopFrame` は 10 ファイル。

**門**（`table_combination.rs`）: `SlotGates { binds, hover }` と `may_start`（着せ替え＋hover）・`may_continue`。状態だけを見る門で、時刻を受け取らない。

**再生の始まり**（`playback: HashMap<(ActorKey, Slot), SlotPlayback>` に `Playback` を入れる所）:

| 始まり | 所 | 門 |
|---|---|---|
| `random`・`sometimes`・`rarely` の抽選 | `looper.rs` `tick_into` の 623〜705 行目 | `may_start` を通らない animation は乱数を引かない |
| `runonce`・`periodic`・`talk`・hover の 1 回の形 | `looper_trigger.rs` `fire_top_triggers`（106〜197 行目）。開始の時刻は刻みの中の正確な時刻（`due`） | 呼び手が `may_start` で絞ってから渡す。見送りは `Armed::commit(playing=true)` が回を消費する（`trigger.rs` 232〜252 行目） |
| `always`・hover のループの形 | `looper_calls.rs` `start_top_always`（306〜345 行目）。毎刻み、再生が無く止めた印（`stopped_always`）も無ければ作る | `may_start` |
| 呼び出しの `start` 系 | `calls.rs` `run_calls` → `looper_calls.rs` `TopPlays::start`（175〜206 行目） | 門なし（着せ替え・hover も見ない） |
| 面に入った・着せ替え・hover の作り直し | `looper_refresh.rs` `refresh`（3 語・`always` を上と同じ部品で回す） | `may_start` |
| hover の始め直し | `looper_hover.rs` `renew_hovered`（印を捨てるだけで、始めるのは上の 2 つ） | — |

**止まり**: 面を離れると `looper_stage.rs` `on_surface_changed` が `playback` を空にし、`stop_log.rs` の `StopCause`（`SurfaceChanged`・`Hidden`・`StageFace`・`TableReplaced`・`NotInTable`・`Unseen`）で 1 件ずつ記録する。呼び出しの `stop` は `TopPlays::stop` が `playback` とコマを外し、`always` なら `stopped_always` に印を付ける（面を出し直すまで始め直さない）。

**再生している**の判定: 末尾に着いた再生は進行（`looper_play.rs`）が `playback` から外すので、`playback` に在る＝要件の「再生している」にほぼ当たる。ただし刻みの途中では「この刻みで末尾に着いたがまだ外していない」エントリがあり、抽選は `frame_at` で確かめ直している（`looper.rs` 659〜667 行目）。

**確保 0 の檻**: `crates/areka-seriko/src/looper_alloc_tests.rs`（実物の emo2 の表）と `crates/areka-seriko/tests/alloc_count.rs`。刻みの作業の入れ物（`TickWork`・`drafts`・`staged_buf`）は使い回す作り。

**行数**: `looper.rs` 966・`state.rs` 919・`actor.rs` 791・`parts.rs` 792・`table.rs` 706。足す分は兄弟のファイルへ置く決まり（`shell-hover-animation` の申し送り）。

### 2.4 合成（`areka-emo-compose`）

- `plan.rs` `PlanScratch::open`（191〜203 行目）: 段ごとに `push_static_element_ops`（層 (i)）→ `push_bind_layer`（層 (ii)・`animation-sort` で整列）→ `plan_base::replace_root(start, mid)`。
- `push_bind_layer`（519〜590 行目）は `master.animations`（読み手の `Animation`）を直に見るので、`background` の印は読み手の `Animation` にあれば seriko を通さずに読める。
- `plan_base.rs` `replace_root` は `steps[start..mid]` を層 (i)、`steps[mid..]` を層 (ii) と決めて `base` のコマで層 (i) を置き換える。
- `plan_mix.rs` の冒頭の決まり: 層の描くものが在る最初の項は透明の上に置くので `SOURCE_OVER` で描く。今は最初の項がふつうベースサーフェスの element。背面の animation を先に描くと、ベースサーフェスの element は 2 番目以降になり、自分の語（`overlayfast`・`replace`・`interpolate` など）がそのまま効く。
- 合成は面の種類（シェル・バルーン）を知らない（`table.rs` の冒頭「面種非依存」）。バルーンの面も同じ読み手と同じ計画を通る（`crates/areka-runtime/src/assets.rs` 629 行目でバルーンの表を組む）。
- 外形（`plan_extent.rs`）は全部の層の和なので、描く順に依らない（要件 5.7 の窓の大きさは今のままで満たす）。当たりは描いた絵の α から取るので、描いた結果に従う。
- 作業場の容量が初回から伸びないことを `golden_tests_determinism_budget_tests.rs` が確かめる。層 (ii) を 2 つに分けて新しい作業の列を足すなら、この試験の一覧（`PlanScratch::capacities`・18 項目）にも足す。

## 3. 要件と今の作りの対応

印: **済**＝今の作りで満たす／**欠**＝作る物が無い／**未**＝調べか決めが要る／**制**＝今の作りの制約

| 要件 | 対応する所 | 印 | 中身 |
|---|---|---|---|
| 1.1〜1.2 語と `+` | `decode.rs` | 欠 | option の語の読み手（`+` で分け、順を問わない）。`Animation` に載せる欄 |
| 1.3〜1.4 ID の並び | `pattern_target`・`call_targets` | 欠・制 | 継ぎ直しは `pattern_target` を使える。要素の読みは `call_targets` が emo-compose にあり、全部か無しの形なので要件 2.6 に合わない |
| 1.5 旧書式 | `decode_legacy_line` | 欠 | 新しい書式と同じ読み手へ渡す（欄の位置は同じ 2 つ目から） |
| 1.6 綴りどおり | — | 欠 | interval と同じ完全一致。描画メソッドの語の正規化（`canonical_method_name`）は使わない |
| 1.7 後の行 | `animation_slot` | 済に近い | interval と同じ上書き |
| 1.8 append | `fold.rs` の先勝ち | 未 | 既にある番号への option だけの追記は捨てられる（§2.2） |
| 1.9・7.1 互換 | — | 済（作り方しだい） | 欄の既定値が「option なし」なら変わらない。`OptionIgnored` の試験は直す |
| 2.1〜2.6 崩れの記録 | `ShellIssue` | 欠 | 理由の列挙（知らない語・空の語・崩れた並び・並びのある exclusive なしの行・bind への exclusive・読めない要素）。2.5 は interval が分かってからでないと判断できない（同じブレスの中で option の行が interval の行より先に来うる） |
| 2.7 1 行 1 件 | `Reading::named` | 済に近い | 1 行に理由が 2 つ以上あるときの文言の形は決めが要る |
| 2.8 働く行は無記録 | `OptionIgnored` | 欠 | 働く行は記録しない。`OptionIgnored` は残す場面が無くなる見込み（§6 の項目 12） |
| 2.9 同じ語の重ね | — | 欠 | 集合として持てば自然に満たす |
| 3.1 相手を止める | `TopPlays::stop` に近い | 欠・未 | 止めた `always` に `stopped_always` の印を付けてはいけない（付けると 4.3 の始め直しが起きない）。呼び出しの `stop` と見え方だけ同じで、印は別 |
| 3.2 相手を始めない | 6 か所の始まり | 欠・制 | 門が 6 か所に散る。3 語の引き金は `may_start` で絞ると過去の時刻で鳴り直す（§4） |
| 3.3〜3.4 | — | 欠 | 相手の決め方（並びの有無・Q1・Q2） |
| 3.5 自分の呼び出し | `TopPlays::start` | 欠 | 呼び出しの開始は今は門を 1 つも通らない |
| 3.6〜3.8 bind・部品・ほかのスコープ | `playback` のキー `(スコープ, Slot)` | 済に近い | スコープごとに分かれているので 3.8 は自然に満たす。部品（`parts.rs`）は触らなければ 3.7 を満たす |
| 3.9 記録 | `stop_log.rs` | 欠 | `StopCause` に排他の理由を足す |
| 3.10 同じ時刻 | 抽選は番号の順・引き金は時刻→番号の順 | 未 | 「排他が勝つ」には、同じ時刻の始まりを全部集めてから決める段が要る |
| 4.1 終了の定義 | `playback` から外れる所 | 済に近い | 外れた時点で門が開く形なら追加の状態は要らない |
| 4.2〜4.3 `always` | `start_top_always` | 済（門の作り方しだい） | 門が閉じている間は作られず、開いた刻みで頭から作られる |
| 4.4 抽選 | 抽選の輪 | 未 | 閉じている間の抽選で乱数を引くか（決定論の列が変わる） |
| 4.5〜4.6 `periodic`・`talk`・`runonce` | `Armed::commit` | 欠・制 | 「見送った回」として消費する道（`playing=true`）を使えば満たせる。`may_start` で絞ると満たせない |
| 4.7〜4.8 hover | hover のループは `always`、1 回の形は `runonce` の引き金 | 済（上の 2 つに従う） | ループの形は 4.3 と同じく頭から、1 回の形は 4.6 と同じく消費 |
| 4.9 終了の記録 | — | 欠 | 終わった時刻を知る所（進行・止め・面の切り替え）が複数ある |
| 5.1〜5.4 背面 | `PlanScratch::open`・`push_bind_layer` | 欠 | 層 (ii) を後ろと前に分ける。整列は同じ規則 |
| 5.2 不透明な所で隠れる | `plan_mix.rs` の最初の項の読み替え | 未 | ベースサーフェスの element の語が `SOURCE_OVER` でないと、背面の絵を消すか、別の重なりになる |
| 5.6 描画メソッド・`base` | `plan_base.rs` | 未 | `replace_root` の `mid` の前提が崩れる。背面の `base` のコマを勝ちに数えるか |
| 5.7 外形・当たり | `plan_extent.rs`・α の当たり | 済 | 描く順に依らない |
| 6.1 コマの番号 | `LoopFrame` | 欠 | 番号の欄が無い |
| 6.1〜6.3 引き継ぎ | `on_surface_changed`→`refresh` | 欠 | 離れる時刻での今のコマを控え、入るときに始め直す。`on_surface_changed` は時刻を受け取らない（actor の 3 か所の呼び手も直す） |
| 6.3 待ちを切り替えの時刻から | `Playback { started_at, acts_through, pace }` | 未 | 開始の時刻をさかのぼらせ（`started_at = at − そのコマまでの待ちの和`）、働きのコマは `acts_through = at` で当て直さない、という形で乗る見込み。待ちが範囲のときは `Pace` の選びとの合わせ方を調べる |
| 6.5 門 | `may_start` | 済に近い | 引き継ぐ前に門を見る |
| 6.6 `runonce` | `Armed` の `fired` | 欠 | 引き継いだら印を付ける |
| 6.7 排他の続き | — | 欠 | 排他の印は `playback` から求める形なら、引き継いだ再生が排他を持つかで自然に決まる |
| 6.8 スコープ・シェルの差し替え | `retain_scopes`・`stop_slot_kind` | 欠 | 控えを捨てる所を足す |
| 6.9 部品 | `parts.rs` | 済 | 触らない |
| 7.2〜7.3 確保 0 | 檻 2 本 | 未 | 排他の門を `playback` の走査で求めれば確保しない。ID の並びは表を組むときに 1 度 `Box<[u32]>` へ |
| 8.1〜8.5 試験 | 各兄弟の試験 | 欠 | 置き場は既存の形（`decode_*_tests.rs`・`looper_*_tests.rs`・`plan_*_tests.rs`） |
| 9.1〜9.3 文書と台帳 | §8・`assets.toml` 6118・6131・6144・6157 行目 | 欠 | §8 の旧書式の節の「`option` の行は…働かせず」の行（834 行目付近）を直す |
| 9.4 要件番号のコメント | `table.rs` 8 か所・`bind_tests.rs` | 欠 | `bind_tests.rs` は brief の 323・328 行目に加えて **333 行目**にも残る。触るほかのファイル（`looper.rs`・`looper_trigger.rs` など）にも 11 か所ある（CLAUDE.md の決まりでは、触った行のコメントだけが対象） |

## 4. exclusive の門で気を付ける所（調べた結果）

1. **3 語の引き金は `may_start` で絞ってはいけない**。`fire_top_triggers` は呼び手が `may_start` で絞った animation だけについて `Armed::next_starts_into` を回す。絞られて判定に出なかった `periodic` は、門が開いた後に `lap > last_lap` で最後の周の時刻（過去）に鳴り、`runonce` は `fired` に印が無いので起点の時刻（過去）に鳴る。排他で見送った回は、`Armed::commit` を `playing=true` で呼んで消費する必要がある（`commit` の説明にある「見送った回は後から鳴らない」の道がそのまま使える）。
2. **呼び出しの開始は門を通らない**。`TopPlays::start` に排他の判定を足す（要件 3.5）。今は着せ替えも hover も見ないので、新しい判定の場所になる。
3. **止めた `always` の印を使わない**。呼び出しの `stop` は `stopped_always` に印を付けるので、同じ関数を使うと 4.3 の始め直しが起きない。
4. **刻みの中の時刻**。引き金と呼び出しは刻みの中の正確な時刻で始まる。排他のアニメーションが刻みの途中で始まる・終わる場合、門をどの時刻の状態で判定するかで答えが変わる（例: 刻み 33 ms の中で排他が 10 ms に終わり、`periodic` の時機が 20 ms にある）。今の作りは「開始の時刻の順に当ててから決める」（`fire_top_triggers` の説明）なので、その順の中で排他の状態を見れば時刻どおりになる。抽選と `always` は刻みの時刻 `now` で始まるので、刻みの時刻での判定で足りる。
5. **同じ時刻の勝ち負け（要件 3.10）**。抽選は番号の順、引き金は時刻→番号の順に始まる。番号の小さい相手が先に始まってから排他が始まると、3.1 で止める形になり、見え方は同じでも「始めた」「止めた」の記録が残る。記録まで要件どおりにするには、同じ時刻の始まりを先に集める段が要る。

## 5. 実装の進め方の選択肢

### 5.1 option の置き場（読み手）

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| A1 `Animation` に欄を足す | `Animation { …, options: AnimationOptions }`（`exclusive: Option<Exclusive>`・`background: bool`・`shared_index: bool`）。`AnimationOptions` は `Default` | 畳み込み・合成・seriko が今の道でそのまま受け取る。読む所が 1 つ | `Animation { … }` を直に組む 33 ファイルを全部直す（`..` で既定を足すか、組み立ての関数に替える）。ウェーブの表は既にこの書き換えを数えている |
| A2 面の側に別の表を持つ | `Surface` / `SurfaceAppend` に `animation_options: Vec<(u32, AnimationOptions)>` | 33 ファイルを触らない | 畳み込み（`fold.rs`）の先勝ちと足し方を別に書く。合成と seriko が 2 か所を引き合わせる。読み手の 1 つの値という形が崩れる |

### 5.2 ID の並びの読み手

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| B1 読み手に新しく書く | parsers に option の並びの読み手を置く（要素ごとに読めたものだけ使う） | 依存の向きを変えない。要件 2.6 の部分の受け入れを素直に書ける | 括弧と区切りの読み方が `call_targets` と 2 か所になる（要件 1.3 は同じ読み方を求める） |
| B2 `call_targets` を parsers へ移して共有 | 括弧と区切りの読み方を parsers の 1 か所にし、呼び出しと option が同じ関数を使う。要素ごとの結果を返す形にし、呼び出しの側は今どおり全部か無しで読む | 読み方の正本が 1 つ（`pattern_word.rs` が既に「8 語の唯一の正本」を parsers に置いている先例と同じ） | emo-compose の `pattern_word.rs` と seriko の `table_calls.rs` も触る（ウェーブの表の外。C44 のほかの spec とは重ならない） |

### 5.3 exclusive の門（seriko）

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| C1 始まりの所ごとに門 | 「今この面で再生している排他のアニメーションのどれかが X を相手にするか」を `playback` から求める関数を 1 つ置き、抽選・`start_top_always`・`TopPlays::start`・`refresh` の入口で見る。3 語は `Armed::commit(playing=true)` で消費する | 時刻どおり・記録どおり。状態を新しく持たない（`playback` から求める）ので確保 0 を守りやすい | 触る所が 5〜6 か所に散る。どこかで見落とすと抜け道になる（試験は始まりの種類ごとに要る） |
| C2 始めた後に払う | 始まりはそのままにし、進行の前に「排他が再生している面では相手の再生を外す」段を 1 か所に置く | 入れる所が 1 つ。3 語の回は始めた扱いで消費されるので 4.5・4.6 も満たす | 一度「始めた」記録とコマ・時計の控え（`history`）が残る。`always` は毎刻み作っては外す。抽選は乱数を引く。要件 3.10 の「相手は始めない」に記録の上で合わない |
| C3 混ぜる | 状態の門（抽選・`always`・呼び出し）は C1、3 語は消費の道、同じ時刻の勝ち負けは引き金の段で先に集める | C1 の正確さのまま、3 語の扱いを今の消費の道に寄せる | 設計の量は C1 と同じくらい |

`may_start`（`SlotGates`）に排他を混ぜる案は、3 語の引き金の扱い（§4 の 1）が崩れるので、そのままでは使えない。`SlotGates` に材料を足して、3 語だけ別の判定にする形なら成り立つ。

### 5.4 background（合成）

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| D1 段の中で層 (ii) を 2 つに分ける | `open` で「層 (ii) の背面 → 層 (i) → 層 (ii) の前面」の順に積む。`push_bind_layer` に背面か前面かの引数 | 部品の段にも同じ規則が当たる。整列は同じ関数 | `replace_root` の `start`・`mid` の前提を直す。`insert` の差し込み（`bind_steps::claim_inserts`）が背面と前面をまたぐ場合を決める |
| D2 一番上の段だけ | 根の面だけで分け、部品の段は今のまま | 変える所が少ない | 部品の面に書いた `background` が効かない（要件は部品について書いていない） |

どちらでも、ベースサーフェスの element の語が `SOURCE_OVER` でない場合（`plan_mix.rs` の最初の項の読み替えが外れる）の扱いを決める（§6 の項目 9）。

### 5.5 shared-index（seriko）

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| E1 離れる時に控え、入る時に始める | `on_surface_changed` に時刻を渡し、`shared-index` の再生の今のコマの番号をスコープごとに控える。`refresh`（面に入った作り直し）で、入った面の同じ番号の animation に同じコマの番号があれば、`started_at` をさかのぼらせ `acts_through` を切り替えの時刻にした `Playback` を入れる | 今の `Playback` の形のまま。控えは切り替えの瞬間だけ確保する（要件 7.3 の数えない時刻） | `LoopFrame` にコマの番号の欄を足す（試験 10 ファイル）。`on_surface_changed` の呼び手（`actor.rs` 2 か所・`actor_shell_arm.rs`）を直す。待ちが範囲のコマの `Pace` を合わせる方法を調べる |
| E2 `Playback` に始まりのコマを持たせる | `Playback { start_frame }` を足し、`frame_at` を「そのコマから数える」形にする | 時刻をさかのぼらせない | `frame_at` と `Pace` と働きのコマの当て方（`calls.rs`）を全部直す。影響が大きい |

### 5.6 まとめ

- 推しやすい組み合わせ（決めは討議で）: A1＋B2＋C3＋D1＋E1。読み手の値を 1 つにし、読み方の正本を 1 つにし、門は時刻どおりにし、合成は段の規則を 1 本のままにする形。
- 規模: **M〜L**（brief の 15〜19 タスクの見込み。exclusive の始まりの所が 6 か所あること・`call_targets` を移す場合・`LoopFrame` の欄を足す場合で上に振れる。30 の内）。
- 危険: **中**。exclusive は今の 6 つの始まりと時刻の順の決まりに重ねるので、見落としがあると黙って排他が漏れる。background は合成の最初の項の決まりと `base` の置き換えに触る。どちらも決定論の試験で囲える範囲で、新しい技術や外部の依存は要らない（クレートの依存は増えない）。

## 6. 設計の決め（要件の討議へ渡す項目）

1. **option の置き場**: 5.1 の A1（`Animation` に欄・33 ファイルの書き換え）か A2（面の側に別の表）。
2. **ID の並びの読み方の正本**: 5.2 の B1（読み手に新しく書く）か B2（`call_targets` を parsers へ移して共有し、要素ごとに読めたものを返す）。B2 は emo-compose の `pattern_word.rs` と seriko の `table_calls.rs` を触る。
3. **既にある番号への option だけの追記**: 畳み込みは animation 単位の先勝ちなので、面に `animation10` があり追記が `animation10.option,…` だけのとき、今の形では捨てられる（「二重定義」の `warn!`）。要件 1.8 をこの場合まで広げるか（option だけは足す）、先勝ちのまま 2 重定義の記録に任せるか。
4. **bind への exclusive の記録の場所（要件 2.5）**: 読み手がブレスを読み終えた後に interval と合わせて判断するか、seriko の表を組む時に判断するか。読み手なら記録の形（ファイル名・見出し・原文）を今の `ShellIssue` で揃えられる。バルーンの面にも出るかが変わる（項目 8）。
5. **exclusive の門の作り方**: 5.3 の C1・C2・C3。合わせて、閉じている間の抽選で乱数を引くか（要件 4.4・決定論の列が変わる。着せ替えの門は「引かない」）。
6. **刻みの中の時刻と同じ時刻の勝ち負け**: 排他が刻みの途中で始まる・終わる時、門をどの時刻で判定するか。要件 3.10 で「相手は始めない」を記録まで守るか、「始めてすぐ止める」を見え方が同じとして許すか。
7. **排他で止めた `always` の印**: 呼び出しの `stop` の印（`stopped_always`＝面を出し直すまで始め直さない）とは別に扱い、排他の終了で頭から始め直す（要件 4.3）。確認だけ。
8. **バルーンの面**: 読み手と合成はバルーンの面も同じ道を通る。仮定 Q3 は働きをシェルの面に限るが、`background` を合成で作ると何もしなければバルーンの面にも効く。バルーンの面で option を書いたときに、働かせるか、記録して捨てるか、何もせず黙るか。
9. **背面と、ベースサーフェスの語**: 背面の絵を先に描くと、ベースサーフェスの element が「層の最初の項」でなくなり、`overlayfast`・`replace`・`interpolate` などの語がそのまま効く（今は最初の項は `SOURCE_OVER` に読み替えている）。要件 5.2（不透明な所で隠れる）を守るために、背面がある時もベースサーフェスの最初の element を `SOURCE_OVER` に読み替えたままにするか。あわせて 5.4 の D1（部品の段にも当てる）か D2（一番上だけ）、背面の `base` のコマを置き換えの勝ちに数えるか（仮定 Q9）、`insert` の差し込みが背面と前面をまたぐ時の扱い。
10. **部品の中の排他のアニメーション**: 要件 3.7 は部品を相手から外すが、部品として描かれる animation が自分で `exclusive` を持つ場合を書いていない。働かせない（部品の時計 `parts.rs` を触らない）なら記録を残すか。
11. **shared-index の pattern ID**: ukadoc の例（「pattern4 まで…pattern4 から再スタート」）から、`patternN` の N（コマの番号）と読む。要件 6.1 の「同じ pattern ID」をこの意味と明記するか。番号を残すために `LoopFrame` に欄を足す（seriko の試験 10 ファイル）。
12. **引き継ぎの時刻の作り方**: 5.5 の E1（開始の時刻をさかのぼらせる）か E2（始まりのコマを持たせる）。待ちが範囲のコマ（`Pace`）を引き継ぐときの選び直しの扱い（要件 6.3 は「切り替えた時刻から数える」までを決めている）。
13. **`OptionIgnored` の扱い**: 働く行は記録しない（要件 2.8）ので、新旧どちらの書式でも `OptionIgnored` を出す場面が無くなる見込み。変種を消すか、項目 8 のバルーンの面の記録に使うか。
14. **SSP の測り**: ukadoc が書いていない Q4〜Q15 のうち、どれを SSP の MCP で測ってから決めるか（測るなら SSP を測りの直前に起こす）。特に Q4（止めた絵を消すか残すか）・Q6（`always` の排他の終わり）・Q9（背面と描画メソッド）・Q13（引き継いだコマの待ち）は見え方が分かれる。
15. **ウェーブの表の欄**: 触るファイルが C44 の表の一覧より広い（§7）。設計の段で表の欄を直す（ほかの 5 本とは重ならない）。

## 7. 触る見込みのファイルと、同じウェーブとの重なり

**C44 の表に既にあるもの**: `crates/areka-parsers/src/shell/{decode,model,legacy}.rs`・`Animation` を直に組む 33 ファイル（emo-atlas・emo-compose・`crates/areka-emo-present/src/presenter_test_support.rs`・parsers・seriko）・`crates/areka-seriko/src/` の `table.rs`・`looper.rs`・`looper_stage.rs`・`looper_play.rs`・`looper_bind.rs`・`looper_hover.rs`・`parts_drop.rs`・`parts.rs`・`actor.rs`・`state.rs`・`crates/areka-emo-compose/src/{plan,plan_base}.rs`・網羅台帳の 4 行・`doc/COMPAT_ARCHITECTURE.md` §8。

**表に無いが触る見込み**（決めしだい）:

- seriko: `looper_calls.rs`（`TopPlays::start`・`start_top_always`）・`looper_trigger.rs`（`fire_top_triggers` の消費）・`looper_refresh.rs`（入った作り直しの門と引き継ぎ）・`trigger.rs`（`Armed` の消費と `runonce` の印）・`table_combination.rs`（門の材料）・`stop_log.rs`（`StopCause` に排他）・`actor_shell_arm.rs`（`on_surface_changed` の時刻）・`LoopFrame`／`LoopAnimation` を組む seriko の試験（10＋14 ファイル・上の 7 本と重なる）・新しい兄弟のファイル（排他の門・引き継ぎ）。
- parsers: 新しい option の読み手のファイル（`element_options.rs` と同じ形）・`model_format_issue_tests.rs`・`decode_legacy_format_tests.rs`（`OptionIgnored` を見る試験）。
- emo-compose: `plan_mix.rs`（最初の項の読み替え・項目 9）・`bind_steps.rs`（`insert` の差し込み・項目 9）・`golden_tests_determinism_budget_tests.rs`（作業場の容量の一覧）。B2 を選べば `pattern_word.rs`。
- seriko の `table_calls.rs`（B2 を選んだ時）。

**同じウェーブ C44 のほかの 5 本との重なり**: 0。
- `window-timed-directives`: `areka-sakura`・`areka-runtime`・`areka-emo-present` の `scale.rs`・`presenter/{hub,refresh}.rs`・`areka-placement`・`areka-session`。この spec は emo-present で `presenter_test_support.rs` の `Animation` の組み立てだけを直す（表の約束どおり）。
- `mouse-hover-event`: `areka-input`・`areka-kanade`。重ならない。
- `end-task-helper-tree`: `areka-kanade`（・案 2 なら `areka-shiori-client`）。重ならない。
- `reactor-settings-window`: `areka-reactor`・`crates/areka/src/menu/`・`main.rs`・`crates/areka-emo-atlas/src/limits.rs`。この spec が emo-atlas で触るのは `Animation` を組む試験（`manifest.rs` の中の試験の関数を含む 8 ファイル）で、`limits.rs` は触らない。
- `dola-keyframe-playback`: `dola`・`wintf`。重ならない。
- 許す重なり: `doc/COMPAT_ARCHITECTURE.md` §8 の表の末尾への追記・網羅台帳の別々の行・生成物のレポート。

**後のウェーブ**: C45 の `parallel-visual-script` は seriko の `looper.rs`・`actor.rs` を、`window-snap-other-windows` と `keyframe-definition` は `shell/{decode,model}.rs` を、`element-transform-draw` は `plan.rs` を分け合う（どれもこの spec の着地の後・ロードマップのとおり）。表に無いファイルのうち `plan_mix.rs`・`bind_steps.rs` は `element-transform-draw` の brief と照らし合わせる（C45 の棚卸で測り直す）。

## 8. 設計の段へ持ち越す調べ

- **Research Needed**: 待ちが範囲のコマ（`Pace`）を途中のコマから始める時の選び直し（`pace.rs` の `Pace::start`・`locate` と `frame_at`）。
- **Research Needed**: 背面を先に描いた時の `plan_mix.rs` の項の作り方（最初の項の読み替え・まとめの作り方・`asis`）と、`replace_root` の位置の前提の直し方。
- **Research Needed**: `bind_steps::claim_inserts`（`insert` で差し込む着せ替え）と背面の組み合わせ。
- **Research Needed**: 刻みの中の時刻での排他の判定を、`fire_top_triggers` の「開始の時刻の順に当ててから決める」順にどう入れるか。
- **Research Needed（測り）**: SSP の見え方（§6 の項目 14）。ukadoc は正典、SSP は参考の 1 つ。
- 外部の依存の調べは要らない（新しいクレートを足さない・ukadoc の 4 項目は本文を引き直した）。

## 8.5 SSP の測り（2026-12-19・要件の討議の前）

SSP の中のゴーストで option を書いたシェルは 3 体あった（どれも `C:\wintools\ssp\ghost\` の下）。

- `emily4`（`shell/master/surfaces.txt` 114〜169 行目）: surface20 に `animation60`〜`75` を `interval,never`＋`option,exclusive` で並べる。どれも同じ位置（86,313）に看板の絵を出す overlay で、ほとんどは待ち 0 のコマ 1 つ。`animation66` だけは `4206 → -1 → 4206 → -1 → 4206` を 300 ms ずつ。`\i[ID]` で看板を出し替える使い方。surface20 のベースサーフェスには字の無い看板が描いてある。
- `Thoughtseize`（262〜310 行目）: `interval,bind+always` の animation に `option,background+shared-index` と `option,shared-index`。option の行は pattern の行の後に書いてある。
- `Yada-Yada-Yada`（50・62 行目）: `option,shared-index`。

SSP の MCP で emily4 の scope 1 を `\s[20]` にし、`\i` で看板を出して `dump_surface` で撮った（SSP の版は控えていない）。

| 送った台本 | 見えた絵 | 読み |
|---|---|---|
| `\i[63]`（待ち 0 のコマ 1 つ） | 「減点9」の看板 | — |
| 別の台本で後から `\i[64]` | 「ご用件は ToDo へ」の看板だけ | 63 は最後のコマを過ぎて終わっており、64 は始まった（M1） |
| `\i[63]\i[66]`（同じ台本で続けて） | 3 秒たっても「減点9」のまま | 63 が始まった直後で再生中の間に来た 66 の開始は捨てられ、後からも始まらない（M2） |
| `\i[63]` の後、別の台本で `\i[66]` | 66 の `-1` のコマで、字の無い看板（ベースサーフェスだけ） | 66 が始まった時、終わって絵だけ残っていた 63 の絵が消えた（M3） |

- M1: 排他の「終了」は最後のコマを過ぎた時。絵が残っていても、もう相手を止めない（仮定 Q6 を支える）。
- M2: 排他の再生中に来た相手の開始は、ためずに捨てる（仮定 Q5・Q7 を支える。台本の `\i` での測りで、pattern定義の呼び出しは測っていない）。
- M3: 排他が始まると、再生中の相手だけでなく、終わって絵だけ残っている相手の絵も消す（仮定 Q4 の「再生している相手」より広い）。看板の出し替えはこの働きに頼っている。M3 は、66 の `exclusive` が消したのか、SSP がどの animation の開始でも残りの絵を消すのかを分けて測っていない（`exclusive` の無い animation の組がシェルに無い）。
- 測っていない: background と描画メソッド（Q9）・shared-index の待ち（Q13）。測るには検体のシェルを SSP のゴーストに置く必要があり、SSP の環境を変えるので行わなかった。

## 8.6 討議の後に設計へ回す項目

§6 のうち、次の項目は「どう作るか」の決めなので設計の段（`/kiro-design`）で決める。要件の討議では扱わない。

- 項目 1（option の置き場 A1／A2）・2（並びの読み方の正本 B1／B2）・4（bind への exclusive の記録をどこで出すか）・5（門の作り方 C1〜C3・閉じている間の抽選で乱数を引くか）・6（刻みの中の時刻での判定）・7（排他で止めた `always` に `stopped_always` の印を付けない）・11（`LoopFrame` にコマの番号の欄）・12（引き継ぎの E1／E2・`Pace` の扱い）・15（ウェーブの表の欄）。
- 項目 9 のうち作り方の部分（`plan_mix.rs` の最初の項の読み替えの作り方・`replace_root` の位置・`insert` の差し込みとの組み合わせ）。見え方の部分（不透明な所で隠れる・部品の段にも当てるか）は要件の討議で決める。
- 項目 3・8・10・13・14 は要件の討議で決める。

## 9. 次の段

要件の討議（`kiro-requirements-discussion`）で §6 の項目と要件の仮定 Q1〜Q15 を決め、その後 `/kiro-design seriko-animation-options` で設計へ進む。

## 10. 設計の段の調べと決め（2026-12-19・`/kiro-design`）

### 10.1 要約

- **調べの種類**: 軽い調べ（今の仕組みの拡張）。外部の依存は足さないので、外の資料は引いていない。読み手・seriko・合成のコードを 2 本の調べ係（読むだけ）で測った。
- **参照したスキル**: `kiro-spec-design`（設計の決まり・軽い調べ・まとめ・関門）、`japanese-writing`（文書の書き方）。
- **分かったこと**:
  - バルーンの面は `crates/areka-emo-present/src/balloon.rs` が element だけの surfaces.txt を合成して `areka_parsers::shell::parse` に通す。animation の行は読み手に届かない（要件 2.10 は入力の道が無い）。
  - `frame_at` は `t_k = Σ_{j≤k} wait_j` で今のコマを決める（`wait_k` は前のコマからコマ k へ替わる遅れ）。`started_at` を `at − t_j` にさかのぼらせると、コマ j が時刻 `at` に今のコマになる。`Pace` は開始のときに 1 回だけ乱数を引き、ほかは種から決まるので、さかのぼらせても決定論のまま。`always` でない animation で j より前に `-1` があると `Stopped` になる。
  - `plan_mix.rs` の「最初の項を `SOURCE_OVER`」とまとめの決まりは、入れ子の印 `Mark::Open`／`Close` の位置だけで決まる。`bind_steps::claim_inserts` は `s.steps` の添字を持たない（`merged_ids` の順と、末尾への積みだけに依る）。`replace_root` と `root_base` は「静的層 `[start..mid)`・animation の層 `[mid..)`（`root_base` は 0 から）」を前提にする。
  - `LoopFrame` を直に組む試験は 10 ファイル、`LoopAnimation` は 14 ファイル、`Animation` は 27 ファイル 38 か所（読み手の本番は `decode.rs` の `animation_slot` だけ）。どれにも `Default` は無い。
  - `on_surface_changed` の呼び手 3 か所（`actor.rs` 616・687 行目、`actor_shell_arm.rs` 125 行目）は、直後の `refresh` に渡す時刻 `at` を持っている。
  - 抽選の輪（`looper.rs` 623〜705 行目）は 3 語の引き金の段（561〜621 行目）の後、`always`（743 行目）はさらに後の進行の段にある。開始の種類ごとに時刻と順が違う。

### 10.2 決め（§6・§8.6 の項目）

| 項目 | 決め | 理由 |
|---|---|---|
| 1 option の置き場 | A1: `Animation` に `options: AnimationOptions` | 畳み込みが `clone` で運ぶ。合成（`background`）と seriko（`exclusive`・`shared-index`）が同じ値を読む。27 ファイルの書き換えは欄を 1 つ足すだけ |
| 2 並びの読み方 | B2: `split_targets` を parsers の `pattern_word.rs` に置き、emo-compose の `call_targets` も使う | 要件 1.3 の「同じ読み方」を 1 つの関数で守る。`call_targets` の全部か無しの決まりは呼び手に残す。触る外のファイルは emo-compose の `pattern_word.rs`（49 行）だけ |
| 4 bind への exclusive の記録 | 読み手がブレスの終わりに interval と合わせて決め、値から `exclusive` を落とす | 1 行 1 件の記録を読み手の 1 か所で作れる。seriko に着せ替えの排他が届かない |
| 5 門の作り方 | C3: 状態を持たない門 `holder_at` を 6 つの開始に当て、3 語は `Armed::commit(playing=true)` で消費。相手の停止は進行の前の `settle` 1 か所 | 門は `playback` から毎回求めるので終了の印も確保も要らない。停止を 1 か所に集めると、開始の 6 か所それぞれに停止を書かずに済む（何度呼んでも同じ答え） |
| 5 閉じている間の乱数 | 引かない | 着せ替えと `hover` の門と同じ。決定論の列は「門が開いている animation の抽選」で揃う |
| 6 刻みの中の時刻 | 門は開始の時刻 `t` での「再生している」（`started_at ≤ t` かつ `frame_at` が `Pending`／`Active`）で見る。同じ時刻は、抽選の順（表で排他を先）・`due` の並び（時刻→排他を先→ID）・`always`（排他を先）で排他を先に決める | 処理の順に依らず時刻どおり。開始の種類をまたいだ同じ時刻は、`looper.rs` の段の並べ替えが要るので、記録のずれを許す（設計の Open Questions の 4） |
| 7 排他で止めた `always` | `stopped_always` に印を付けない | 門が開いた刻みで `start_top_always` が頭から作る（要件 4.3） |
| 11 pattern 番号 | `LoopFrame` に欄を足さず、`LoopOptions::shared_patterns`（`shared-index` のときだけ）に持つ | `LoopAnimation` は `options` を足すので必ず書き換わるが、`LoopFrame` の 10 ファイルは触らずに済む。使わない animation は番号を持たない |
| 12 引き継ぎ | E1: 離れる時に控え、入る作り直しで `started_at` をさかのぼらせた `Playback` を引き金より先に置く。`Pace` は新しく引き、`Pace::start_at_frame` で起点を合わせる。`acts_through = at` で働きを当て直さない | `Playback`・`frame_at`・`calls.rs` の形を変えない（E2 は全部を直す）。引き金より先に置くと `runonce` の 1 回の数えが今の消費の道で済む |
| 9 背面の作り方 | D1: 段ごとの `open` で「背面の塊 → 前面の層（静的層＋前面の塊）」。前面の層は `NestWord::Front` の入れ子にし、最初の項の読み替えをやり直し、`SOURCE_OVER` でない項があるときだけまとめにする。`replace_root` は 3 つの境で読み、`base` は前面→背面の順に後ろから探す。`insert` で差し込まれた animation は差し込んだ側の塊 | 入れ子の段にも同じ決まりが当たる（要件 5.8）。前面の層をまとめにすると、ベースサーフェスの語も前面の animation の語も背面の絵を見ないので、背面の無いときと同じ意味になる（要件 5.2・5.4）。背面の無い段は積み荷が今と同じ |
| 13 `OptionIgnored` | 消して `ShellIssue::AnimationOption` に替える | 新旧どちらの書式も読むので出す場面が無い。バルーンの面には animation の行が届かない（討議で確かめる） |
| 15 ウェーブの表 | `.kiro/steering/roadmap.md` の C44 の ② の欄に、表の外に手が届くファイルを足した | ほかの 5 本は parsers の `shell/`・seriko・emo-compose を触らないので重なりは 0 のまま |

### 10.3 まとめの段（一般化・採るか作るか・減らす）

- **一般化**: 開始の門は 6 か所の開始が同じ 1 つの関数（`holder_at`）を呼ぶ形にした。台本からの開始（`\i[ID]`・`\![anim,…]`）を作る後の spec も同じ関数を通せばよい。
- **採るか作るか**: 新しい依存は要らない。ID の並びは今の `call_targets` の中身を parsers へ移して分け合う（作らずに今の物を使う）。前面の層のまとめは `plan_mix.rs` の入れ子のまとめと `PlanItem::GroupBegin`／`GroupEnd` をそのまま使う。
- **減らしたもの**: 排他の状態（排他中の印・終わりの印）を持たない。`LoopFrame` に欄を足さない。合成の作業場に列を足さない（`merged_ids` を 2 回絞る）。相手の停止は開始の所ごとでなく進行の前の 1 か所。

### 10.4 危険と手当て

- `looper.rs`（966 行）と `plan.rs`（888 行）が 1,000 行を超える → 増分の上限を設計に書いた（25 行・40 行）。超えるときは抽選の輪を `looper_lottery.rs` へ移す。
- 開始の所の見落としで排他が黙って漏れる → 試験を開始の種類ごと（抽選・3 語・`always`・呼び出し・作り直し・hover）に置く。
- 前面の層のまとめで GPU の層が 1 つ増える → 背面のある段で、前面の層に `SOURCE_OVER` でない項があるときだけ。
- 記録の文から要件番号を外すと、文を読む試験が赤になる → 同じ変更で試験を直す。

### 10.5 設計の討議の決め（2026-12-19）

検証（`design-validation.md`・条件つき GO）の重大な問題 3 つと、設計の下書きの未決 8 つを、全議題とも推奨案で確定した。
- 同じ時刻の開始は、種類をまたいで排他のアニメーションを先に決め、入れた所でその時刻に相手を止める。見え方だけでなく記録と呼び出しの働きまで要件 3.10 に合わせるため（記録に開始と停止が残る形は採らない）。
- 排他の間の `always` の相手は `set_blank` で消す。合成はコマの無い `always` を経過 0 の絵で描くので、コマを外すだけでは消えない。SSP の測り M3 と要件 3.1 の「絵を消す」に合わせた。
- `always` の始め直しは排他の終了の時刻から。`periodic` を刻みの途中の時刻で始める決まりと、着せ替えの「有効になった時刻から始める」に揃えた。
- 並びに書いた純粋な `bind` は止めない（再生を持たない・合成に門を足さない）。
- `Exclusive` の `PartialEq` は原文 `line` を比べない（新旧の書式で同じ値・要件 1.5）。
