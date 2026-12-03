# ギャップ分析: seriko-trigger-lottery-gaps

## 分析の要約

- **確かめた前提**: 件 2 は今のコードで直っている（一番上の `on_tick` の抽選の輪と部品の `advance` の `playing` が、`now` までの働きのコマを当てた後の `frame_at` の答えで測る）。件 3 は `rebuild` に今も在る（部品の欄を空にした直後の `visible_parts` が、辺 ② と ②' を「親がコマを書く前」の空の欄で数える）。件 1 の写しは `table.rs` の `has_triggers` の `matches!` 1 か所だけが残る。
- **一度に解ける 2 件**: 親を先に評価してから、その親の欄で子への辺をたどる「親が先の 1 回の走査」にすれば、件 3（見えない部品を評価しない）と件 6（`visible_parts` の不動点の引き直し＝V²）を同じ変更で解ける。ただし emo-compose の `nesting.rs` に「面 1 つの辺の先を返す口」を足す必要があり、`unwrite` の写しを消すには `pattern.rs` に欄 1 つを外す口を足す必要がある。`pattern.rs` は C31 の触るファイルの一覧に無い。同じウェーブの spec で `pattern.rs` に触るものは無い。
- **要件の下書きと食い違う所**: (1) 要件 2.3 の「見える部品だけの並びは今と変えない」は、深い段の部品の番号が浅い段の部品の番号より小さいシェルでは成り立たない（測った既存のテストでは 0 本）。(2) 要件 3.2 は「部品を一番上にそろえる（新しい出番で起点を動かさない）」を前提にしているが、出番の世代は「隠れていた窓を出すたびに 1 つ進む」値なので、新しい出番は閉じて開いたことと同じ意味になる。要件 3.3 の決まりと矛盾しないのは、逆に一番上を部品にそろえる向きのほう。(3) 要件 5.3（記録の無い停止の経路を残さない）には、要件 5.1 に挙がっていない経路（表の差し替え・表に無い animation の防御の腕）も入る。(4) 要件 4 には、窓の知らせで面の番号が変わってもバルーンの `PatternState` が消えない穴が付いてくる。
- **正確な時刻**: 要件 6.1（後から見えた部品の起点）は、刻みの中で時計から出せるので 1 刻み遅らせずに求められる。ただし辺の種類ごとに求め方が違い、末尾で保っているコマ（`Residual`）は時刻を持たない。要件 6.2（表の差し替えの起点）は、seriko の中に差し替えの時刻が届いていない。直すなら差し替えの依頼か後の知らせに時刻を足す必要があり、そのときは `areka-runtime` の `frame/switch.rs` に触る（C31 の約束の外）。
- **規模**: 17〜23 タスクの見込み。件 7 を `nesting-reach-cost` へ切り出すと 15〜20。ただし件 3・件 6 の直し方で `nesting.rs` に口を足すなら、切り出した spec とこの spec は同じファイルに触るので直列になる。

---

## 1. 今のコードの状態（前提の確かめ）

### 1.1 件 2（抽選の「再生中か」）: 直っている（確かめた）

- 一番上: `looper.rs` の `LoopRuntime::on_tick` は、境界を跨いだ刻みの抽選の輪（`if crossed`）の前に、面ごとの輪で `fire_top_triggers` と `run_top_calls` を `now` まで当てる。抽選の輪の `is_playing` は `frame_at(&anim.frames, elapsed_since(now, started_at))` が `Pending | Active` のときだけ真になる。境界より前に `-1` か末尾に着いた再生は、片付け（`put_top_play` による playback の除去）が済んでいなくても再生中と見なさない。
- 部品: `parts.rs` の `advance` の `step` は、引き金の 1 段目と `run_part_calls(.., now, ..)` を当てた後に、`playing = matches!(clock, Some(Playing)) && matches!(look(anim, clock, now), Nothing | Frame(_))` で測る。`look` は `Pending` を `Nothing`、`FinishedResidual` を `Finished`、`Stopped` を `Stopped` に写す。どちらも一番上と同じ見方。
- 要件 1.2 の場面（終わりから境界までのあいだに刻みが 1 回も無い）を固定するテストは見つからなかった。近いテスト（`looper_tests.rs` の `sakura_residual_keeps_frame_and_is_relotteriable`、`parts_tests.rs` の `residual_keeps_last_frame_and_is_drawn_again_at_next_visible_boundary`）は、どちらも終わりと境界のあいだに刻みを挟む。**Missing**: 一番上と部品のそれぞれに、間の刻みを挟まないテストを 1 本ずつ足す。

### 1.2 件 3（見えない部品を評価する）: 残っている（確かめた）

- `parts.rs` の `rebuild` は、`pattern.clear_parts()` の直後に `nest.visible_parts(surface_id, binds, pattern, visible)` を呼ぶ。`nesting.rs` の `walk` は部品の面で
  - ② `bind_targets`: `binds.contains(id) && !pattern.holds(key, id)` を見る。欄が空なので、有効な着せ替えの先は全部が見える扱いになる。
  - ②' `always_rest`: `pattern.cell(key, id) == Cell::Rest` を見る。欄が空なので、`always` の経過 0 の先は全部が見える扱いになる。
- この 1 回目の答えが推移的に（空の欄のまま）部品の面をたどるので、親がコマを書けば隠れる子も、さらにその子も、全部が 1 回目の輪で `Phase::Evaluate` を受ける。評価には抽選（`should_fire(k, rng)`）・`always_start`（時計の誕生）・`place`（時計の進行）・`fire_part_triggers`（構えてあった部品の 3 語）・`run_part_calls` を含む。
- 評価の後に見えなくなった部品は、`evaluated.len() > visible.len()` のとき `retain_cells` で欄を外す。引いた乱数・生まれた `always` の時計・進めた時計は残る。`parts.rs` の `//!` の「見えない部品には触らない」は守られていない。
- 同じ `rebuild` を `parts_refresh.rs` の `refresh`（出来事の直後の作り直し）も使う。抽選はしないが、`always` の時計の誕生（`always_start(.., create_at, ..)`）と 3 語の判定は同じく見えない部品に及ぶ。

### 1.3 件 6（`rebuild` の V² と `unwrite` の写し）: 残っている（確かめた）

- `rebuild` の `loop` は、評価で見える部品が 1 つでも増えるたびに `visible_parts` を最初から求め直す（`continue`）。2 段目で再生が始まったときも求め直す。
- `unwrite` は欄が `Rest` でなければ `retain_cells` を呼び、部品の欄・動く絵の子・取り込んだ絵の子の欄を全部写し直す。`PatternState`（`crates/areka-emo-compose/src/pattern.rs`）に欄 1 つを外す口は無い（`remove`〔一番上〕と `remove_film` は在る。`remove_part`・`remove_import_child` は無い）。

### 1.4 件 1 の各項

| 項 | 今のコード | 確かめた結果 |
|---|---|---|
| 1（窓の知らせで面の番号が変わる） | `actor.rs` の `on_stage` は `states.note_stage` → `refresh` だけで、番号の変化を見ない。`on_surface_changed` は呼ばれない | 残っている。網羅台帳の `runonce` の備考は「シェルのサーフェスでもバルーンのサーフェスでも同じ」と書くので、今の振る舞いは記録と食い違う |
| 1 に付く穴 | `ScopeStates::apply_balloon` は面が替わると `pattern_states` のバルーンの欄を消すが、`note_stage` は消さない | 窓の知らせで面が替わると、前の面の animation のコマと部品の欄が新しい面の `ShowBalloon` に載ったまま残る（`commit_pattern` は `balloon_face` の新しい番号で出す）。要件 4 は `PatternState` に触れていない |
| 2（新しい出番） | `on_stage` は世代が進むと `drop_finite` を呼び、部品だけ `close` と同じく 3 語の時計を捨てて引き金を隠す。一番上の `Armed` と playback は触らない | 残っている |
| 3（窓の閉じ） | `close` は `drop_transient_where(.., \|_\| true)` で、回数つきの `always`・3 語の時計・取り込んだ絵の子の時計を全部捨てる | 残っている。一番上は playback を残す |
| 4（停止の記録） | `on_surface_changed` は `playback.remove` を黙って行う。`forget_slot_kind`（表の差し替え）も `playback.retain` と `parts.clear` を黙って行う。`on_tick` の「表に無い」防御の腕も黙って playback とコマを外す | 残っている。要件 5.1 に挙がっていない経路が 2 つ在る |
| 4（絵に出ないまま捨てた再生） | 2 段目で鳴った再生が後の回で隠れると、`log_fired` の `info!` の後、`drop_unseen_transient` が `debug!`「part 引き金の時計を捨てた」だけを出す | 残っている |
| 5（`\b[番号]` のテスト） | `\b` の経路（`actor.rs` の `CueCommand::BalloonSurface`）は `on_surface_changed` → `refresh(at)` を通る | テストが無い（`looper_trigger_tests.rs` に窓の開き直しのテストは在るが、`\b` で面を替えるテストは無い） |
| 6（写し） | `table.rs` の `has_triggers` が `has_talk \|\| matches!(Runonce \| Periodic)` | 残っているのはここだけ。`parts.rs` の `gate` と `looper.rs` の抽選の輪は 3 語を網羅の `match` の腕で並べている。語を足すとコンパイルが止まるので黙って漏れない（要件 8 の対象の外でよい） |
| 7（起点の時刻） | 部品: `advance` の 2 段目が `judge_part(.., (now, open), ..)` で構える。`refresh` は `(at, open)`。表の差し替え: `forget_slot_kind` が状態を捨て、次の `on_tick` の `arm_slot(.., now, ..)` が構える | 残っている |

### 1.5 件 5（部品の引き金の相の後の頭の働きのコマ）

- 一番上は `looper_calls_tests.rs` の `periodic_start_applies_its_head_call_in_the_same_tick` が固定している。部品の側に同じ形のテストは無い（確かめた）。1 段目（`fire_part_triggers` の後の `run_part_calls(.., now, ..)`）と 2 段目（`judge_part` の中の `run_part_calls(.., at, ..)` と `place`）の 2 つの道が在る。

### 1.6 件 7（`reaches` の d²）

- `NestReport::from_world_limited` と `plan_issues::shape_issues_limited` は、（先, 親）の組ごとに `reaches` を 1 回呼び、答えを `HashMap` に覚える。`reaches` は 1 回ごとに新しい `Budget`（`limit`）でたどる。深さ d の鎖では組が d 個在り、それぞれが鎖の残りをたどるので d² になる。
- テストの数え口 `REACHES_CALLS`（`#[cfg(test)]` の `thread_local!`）が既に在る。要件 9.4・10.4 の「手間が比例する」テストは同じ形の数え口で書ける。
- 予算の意味: 今は「組 1 つにつき予算 `limit`、尽きたらその組は循環として報告しない、`error!` は呼び出し 1 回につき 1 度」。`walk_limits_tests.rs` の `load_walks_report_the_spent_budget_once_per_call` は `limit = 4` で `error!` が 1 行であることだけを見る。

---

## 2. 要件と資産の対応表

| 要件 | 使える資産 | ギャップ | 印 |
|---|---|---|---|
| 1（件 2・記録して閉じる） | `on_tick` の `is_playing`、`advance` の `playing`、`counting_rng` の数え口 | 間の刻みが無い場面のテスト 2 本、§8 と台帳の 1 文 | Missing（テスト・記録だけ） |
| 2（件 3） | `NestTable::walk` の辺の決まり、`rebuild` の `Phase` | 親が先の評価の順。面 1 つの辺を返す口（`nesting.rs`） | Missing / Constraint（`nesting.rs` は emo-compose） |
| 2.3（乱数の並び） | 今の順は「1 回目の輪＝空の欄で推移的に届く全部を番号の昇順」 | 親が先の順は、深い段の部品の番号が浅い段より小さいと並びが変わる（§3.2） | Unknown（並び方を決める） |
| 3.1・3.2 | `drop_transient_where`、`Armed::hide`・`follow` | 捨てる種類を選べる形に分ける（3 語を残す）。3.2 は向きの選択（§5 の議題 3） | Missing |
| 4 | `ScopeStates::note_stage`・`balloon_face`、`on_surface_changed`、`refresh(at)` | 番号の変化の検出、`PatternState` の扱い | Missing |
| 5 | `log_play_end!`、`log_fired`、`drop_transient_where` の `debug!` | 一番上の捨てる経路の記録（3 か所）、部品の「同じ刻みで鳴らして捨てた」の判別 | Missing |
| 6.1 | `PartAnim::Playing { started_at }`、一番上の `Playback { started_at }`、`current_frame_index`・`always_at`・`lap_of` | 辺の出どころ（どの欄のどのコマで見えたか）を走査が返すこと。`Residual` の時刻 | Missing / Unknown |
| 6.2 | `SerikoMsg::TextRoutingApplied { at }`（シェルだけ・差し替えの後に届く） | 差し替えの時刻が seriko に届いていない | Constraint（`areka-runtime` に触る） |
| 7 | `looper_calls_tests.rs` の形、`actor_test_support.rs` | テスト 3 本（`\b` の 2 本・部品の 1 段目と 2 段目） | Missing（テストだけ） |
| 8 | `LoopTrigger::is_word` | `table.rs` の 1 か所を置き換え | Missing（小） |
| 9 | `rebuild`、`retain_cells` | 1 回の走査、欄 1 つを外す口（`pattern.rs`） | Missing / Constraint |
| 10 | `nest_edges`、`reaches`、`REACHES_CALLS`、`walk_limits_tests.rs` | 強連結成分などで 1 度に解く。予算の意味の決め | Missing / Unknown |
| 11 | §8 の表、台帳の `runonce`・`periodic`・`talk`・`random` の備考 | 1 文ずつ足す | Missing（文書） |

---

## 3. 実装の選択肢

### 3.1 件 3 と件 6（要件 2・9）

**案 A: 今の `rebuild` を残し、見えない部品の評価だけを止める（最小）**
- `visible_parts` の 1 回目に、部品の欄が空でも辺 ②・②' を数えない（たとえば部品の面は評価済みのものだけたどる）形にし、評価した部品の欄が書けた後に求め直す。
- 件 6 は別に直す（V² は残るか、別の手当てが要る）。
- ✅ `nesting.rs` の変更が小さい。❌ 不動点の輪が残るので件 6 を別の変更でもう一度触る。2 段目で鳴った再生が親のコマを替える場合は直らない。

**案 B: 親が先の 1 回の走査（推奨の候補）**
- seriko の側で「これから見る面」の列を持ち、面を取り出したら、部品ならまず評価し（欄が書ける）、その後でその面の欄から辺の先を数えて列へ足す。各面を 1 度だけ見るので、走査の手間は V＋辺の数に比例する（件 6）。親がコマを書いた後に辺を数えるので、置き換えられた先は列に入らない（件 3）。
- 必要な口: `nesting.rs` に「面 1 つの辺の先を `out` へ足す」公開の関数（今の私的な `walk` と同じもの。`visible_parts` もこれを使う形にして決まりを 1 か所に保つ）。`enterable` の門も同じ関数の中に閉じる。
- `unwrite` は `pattern.rs` に `remove_part(surface, id)`・`remove_import_child(key)` を足して欄 1 つだけを外す（要件 9.2）。`retain_cells` は「2 段目で親のコマが替わった後に外す」場合だけに残るか、不要になる。
- 2 段目（新しく見えた部品の 3 語の判定）の置き場で 2 つに分かれる:
  - **B1**: 新しく見えた部品の 2 段目を、その部品の 1 段目の直後・辺を数える前に行う。親が最後に書いたコマで子を数えるので、見えない部品の評価は 0 になる。`pick`（呼び出しの選びの乱数）の引く順が今と変わりうる（Research Needed）。
  - **B2**: 今と同じく、輪の後に 2 段目をまとめて回し、再生が始まった部品だけ辺を数え直す。2 段目のコマが親の前のコマを置き換えた場合は、すでに評価した子が残る（件 3 の残り）。`retain_cells` も残る。
- ✅ 件 3 と件 6 を 1 つの変更で解き、抽選のテストの期待値の引き直しを 1 度で済ませられる（brief の Approach の意図どおり）。要件 6.1 の「どの欄のどのコマで見えたか」も同じ走査が知れる（§3.4）。❌ `nesting.rs`（emo-compose）と `pattern.rs` に口を足す。`plan.rs` の `flatten_surface` と同じ辺であることを保つ照合のテストが要る。

**案 C: seriko の中に辺の決まりを写す**
- `NestTable::parts()` と `SurfaceParts` の公開の欄から、seriko が自前で辺を数える。
- ❌ 辺の決まり（②の `holds`・②'の `Rest`・③の `bind+random` の門・`enterable`）が 2 か所になり、要件 8 と同じ種類の写しを新しく作る。`enterable` は私的。推さない。

### 3.2 評価の並び（要件 2.3 の乱数の並び）

今の並びは「1 回目の輪＝空の欄のまま推移的に届く全部の部品を番号の昇順、2 回目以降＝増えた分を番号の昇順」。親が先の走査では、子の番号が親より小さいときに今と並びが変わる。例: 一番上が element定義で 200 を置き、200 が element定義で 50 を置く。今は 50 → 200、親が先なら 200 → 50。

- **O1: 深さの段ごと**（段の中は番号の昇順）。要件 2.3 の「繰り返しの回」の言い方に近い。
- **O2: 「見えると分かった部品」のうち番号の最も小さいものから**。element定義の辺（①）は親のコマに依らないので、親を評価する前に子を列へ入れてよい。今の並びに最も近い（①だけの入れ子では今と同じ）。②・②'・③の辺の先だけが親の評価を待つ。
- どちらでも、測った既存のテストで並びが変わるものは 0 本（要件の段の測り）。要件 2.3 の「見える部品だけの並びは今と変えない」は、②・②'・③の先の番号が親より小さいシェルでは成り立たない。設計の段で並びを 1 つに決め、§8 に書く。

### 3.3 窓の閉じと新しい出番（要件 3）

- `drop_transient_where` は「回数つきの `always`」「取り込んだ絵の子」「3 語」の 3 種類を同じ述語で捨てる。種類を選べる形（3 語を残すかの引数、または関数を 2 つに分ける）にすれば、回数つきの `always` と取り込んだ絵の子の捨て方（範囲の外・変えない決まり）は同じ経路のまま保てる。brief の「関数を分けるのは可、決まりは変えない」に収まる。
- 閉じている間も `advance` は `place` で在る時計を進めるので、3 語の時計を残せば、開き直した後に今のコマ（末尾で保っているコマを含む）が出る。新しい 3 語の再生は、`Armed::hide` で `next_starts` が空を返すので始まらない（要件 3.3 は今のまま）。
- `drop_hidden`（`\s[-1]`・`\b[-1]`）と `drop_unseen_transient`（見えなくなった部品）は今のまま 3 種類とも捨てる。
- **要件 3.2 の向き**（§5 の議題 3）:
  - 出番の世代は `StageNote` の doc で「隠れていた窓を出すたびに 1 つ進む」値と決まっている。`on_stage` の doc も「閉じた知らせを見ていなくても新しい出番は始め直し」と書く。新しい出番は「閉じて開いた」と同じ意味になる。
  - 下書きの前提（部品を一番上にそろえ、新しい出番では起点を動かさない）にすると、閉じた知らせを取りこぼしたときだけ `periodic` の起点が残り、要件 3.3（開き直した時刻が新しい起点）と食い違う。
  - 逆向き（一番上も新しい出番で `Armed` を隠し、続く `refresh` の `arm_slot` → `follow(open, at)` が出来事の時刻で現す）なら 3.3 と同じ決まりになり、変更は `LoopRuntime::drop_finite` に 1 行足す程度。
  - どちらの向きでも、要件 3.1 を採るなら新しい出番でも 3 語の時計を残す形にそろえる（新しい出番＝閉じて開いた、なので）。

### 3.4 正確な起点（要件 6）

**6.1 後から見えた部品**
- 1 刻み遅らせずに求められる。必要なのは「その部品を見せた辺が、いつから成り立っているか」で、案 B の走査なら辺ごとに出どころが分かる。

| 辺 | 成り立った時刻の求め方 | 足りないもの |
|---|---|---|
| ① element定義 | 親が見え始めた時刻 | 親が前から見えていた場合の値（下の下限で足りる見込み） |
| ③ 欄のコマ（再生） | 親の時計の `started_at` ＋ そのコマ（`visible_frame` の描くコマ）までの待ちの和 | 一番上の playback と部品の `PartAnim::Playing` は持つ。`Residual`（部品）と一番上の末尾の残り（playback を外した後）は時刻を持たない |
| ③ 欄のコマ（`always`） | 時計の `started_at` ＋ `lap_of` の周の頭 ＋ 待ちの和 | 求める関数が無い（`always_at` の逆引き） |
| ②' `always` の経過 0 | 経過 0 と同じ見え方に戻った時刻 | 周をまたぐ場合を含めて、求める関数が無い |
| ② 着せ替えの先 | 着せ替えが有効になった時刻（出来事なので `refresh` の `at`）か、その着せ替えのコマが外れた時刻（再生の止まり） | 止まりの時刻は時計から求められる |

- 下限: 前の評価の終わりに見えていなかった部品なので、起点は前の評価の時刻より後。入れ物ごとに前の評価の時刻を持つ必要がある（今は持たない）。
- 求め方が辺の種類ごとに違い、`Residual` に時刻を持たせるかどうかも決まっていない。**Research Needed**。正確に求められない辺は要件 6.3 で §8 に書く逃げ道が在る。

**6.2 表の差し替え**
- `SerikoMsg::Replace` と `SerikoReplace` は時刻を持たない。seriko の actor は自分で時計を読まない（時刻は知らせが運ぶ）。差し替えの後の最初の刻みで構えるのが今の形。
- 選択肢:
  - (a) `SerikoReplace` に時刻を足す。組むのは `crates/areka-runtime/src/frame/switch.rs` の `split`・`commit`。C31 の約束（この spec が触るのは seriko と emo-compose だけ）の外で、同じウェーブの `instant-to-interrupt-ticks` が `areka-runtime` の 7 ファイルを触る（`switch.rs` に `Instant::now()` が 2 か所在る＝入るかは要確認）。
  - (b) シェルは、既に届く `TextRoutingApplied { at }`（新しいシェルの箱の表が効いたフレームの時刻）を起点に使う。バルーンには同じ知らせが無い。知らせが届くまでのあいだの刻みで構えない形になる（遅らせる解ではないが、構えない区間ができる）。
  - (c) 要件 6.3 で §8 に「差し替えの後の最初の刻みの時刻を起点にする・差し替えの時刻は seriko に届かない」と書いて閉じる。
- 差し替えの「出来事の時刻」が何を指すか（依頼を送った時刻・新しい表が絵に出た時刻）も決まっていない。**Research Needed**。

### 3.5 停止の記録（要件 5）

- 一番上: `on_surface_changed` で、捨てる playback の animation ごとに `log_play_end!`（`talk` は `debug!`・ほかは `info!`）と同じ型の行を出す。要件 5.1 は `always` も `debug!` にするので、`log_play_end!` の段の選び方を `talk` だけから広げる。表は `self.config` から引ける。
- 要件 5.3 に入る、5.1 に無い経路: `forget_slot_kind`（表の差し替えで playback と部品の時計を全部捨てる）と、`on_tick` の「表に無い」防御の腕。差し替えは捨てる数が多いので、animation ごとの行にするか 1 行にまとめるかを決める（§5 の議題 6）。
- 部品の「鳴らしたのに絵に出ないまま捨てた」: 評価のあいだに鳴らした鍵を集め、`drop_unseen_transient` の捨てる側でその鍵だけ別の文言にする。案 B1 を採ると、2 段目で鳴った部品が同じ評価のうちに隠れる場面はほぼ無くなる（記録が出る場面が減る）。

### 3.6 件 7（要件 10）

- **案 S（強連結成分）**: 反復の Tarjan か Kosaraju で `nest_edges` の強連結成分を 1 度に求める。（親 → 子）の辺が循環か＝子と親が同じ成分か、または自分を指す辺。手間は面と辺の数に比例する。`walk_limits_tests.rs` の小さな積み（`on_small_stack`）で深い鎖を回すので、再帰でなく反復で書く必要がある。
- **予算の意味が変わる**: 今は組ごとの予算が尽きると「その組は循環として報告しない」。成分は予算なしで正確に解けるので、予算が尽きる大きさの表では報告の中身が今と変わる（循環を多く報告する向き）。要件 10.2（中身と並びを変えない）は「予算に収まる表で」と読むか、予算を成分の計算 1 回全体に掛けて、尽きたら今と同じく打ち切るかを決める（§5 の議題 8）。要件 10.3（`error!` を 1 度）は後者なら保てる。
- `plan_issues.rs` は `reaches` を呼ぶ所を成分の表を引く形に替えるだけ。

---

## 4. 規模・行数・リスク

### 4.1 行数（1 ファイル 1,000 行以下）

| ファイル | 今 | 見込み | 置き場 |
|---|---|---|---|
| `crates/areka-seriko/src/parts.rs` | 907 | `rebuild` の作り直し・3 語を残す捨て方・記録 | `rebuild`・`retain_cells`・`unwrite` を兄弟の新しいファイルへ出す（120 行ほど減る）。新しい走査はそこへ置く |
| `crates/areka-seriko/src/looper.rs` | 906 | 停止の記録・新しい出番の向き | `on_surface_changed`・`forget_slot_kind`・`drop_finite` を兄弟のファイル（`looper_refresh.rs` 205 行か新しいファイル）へ出す |
| `crates/areka-seriko/src/actor.rs` | 879 | 窓の知らせの面の番号の変化（10〜20 行） | 収まる見込み。判定は `state.rs`（735）に置ける |
| `crates/areka-seriko/src/parts_refresh.rs` | 198 | `rebuild` の呼び方の変化 | 余裕あり |
| `crates/areka-seriko/src/table.rs` | 599 | 要件 8（数行減る） | 余裕あり |
| `crates/areka-emo-compose/src/nesting.rs` | 593 | 面 1 つの辺の口（30 行ほど）・強連結成分（60〜80 行） | 収まる。成分は兄弟のファイルへ出してもよい |
| `crates/areka-emo-compose/src/pattern.rs` | 371 | 欄 1 つを外す口 2 つ | 余裕あり。C31 の触るファイルの一覧に無い |
| テスト | `parts_tests.rs` 754・`parts_trigger_tests.rs` 688・`looper_trigger_tests.rs` 827・`actor_event_time_tests.rs` 700・`nesting_visible_tests.rs` 847 | 足すテストは兄弟の新しいテストのファイルへ | — |

### 4.2 タスクの見込み

| 件 | 中身 | タスク |
|---|---|---|
| 件 2（要件 1） | テスト 2 本（記録は件ごとの記録のタスクへ） | 1 |
| 件 3＋件 6（要件 2・9、案 B） | `nesting.rs` の口と照合のテスト／`pattern.rs` の口と `unwrite`／親が先の走査（`advance` と `refresh`）／経路を通る 11 本の引き直しと、直す前に赤になる検体／鎖と扇で訪れる面の数のテスト | 4〜6（別々に直すなら 5〜7） |
| 件 1（要件 3〜8） | 3: 捨て方の分割と一番上・部品の一致のテスト 2／4: 面の番号の変化 1〜2／5: 記録 2／6: 6.1 が 2〜3・6.2 が 1（記録で閉じるなら記録のタスクへ）／7: テスト 1〜2（件 5 を含む）／8: 1 | 9〜12 |
| 件 7（要件 10） | 反復の強連結成分・2 つの呼び手・予算の意味・比例のテスト | 2〜3 |
| 記録（要件 11） | §8 と台帳 | 1 |
| 合計 | | **17〜23** |

- 20 を越える見込みが在る。件 7 を `nesting-reach-cost` へ切り出すと **15〜20**。
- 振れ幅が大きいのは要件 6（正確な起点）と案 B1／B2 の選び方。要件 6.2 を記録で閉じれば 1 減る。
- 切り出すときの注意: 案 B はこの spec でも `nesting.rs` に口を足す。切り出した spec と同じファイルを触るので、同じウェーブには置けず直列になる。口を `nesting.rs` の兄弟の新しいファイルに置けば、`nesting.rs` への変更は `mod` の 1 行と再輸出だけになる。

### 4.3 手間とリスク

- **手間: L**（1〜2 週）。件 3・件 6 の走査の作り直し、件 1 の 6 項、件 7 の成分が重なる。
- **リスク: 中〜高**。
  - 中: 案 B の走査は今の辺の決まり（`walk`）をそのまま使えるが、乱数の並び（§3.2）と 2 段目の置き場（B1／B2）で、引き直す期待値の数が変わる。
  - 高: 要件 6.1 の辺ごとの起点は、`always` の逆引きと `Residual` の時刻という新しい仕組みが要る。要件 6.2 は C31 の触るファイルの約束の外へ出る選択肢を含む。

---

## 5. 要件の討議へ渡す議題

1. **件 2 を記録して閉じる（要件 1）** — 前提を**確かめた**（今のコードは開始の時刻で測る）。足すのは間の刻みの無いテスト 2 本だけ。
2. **件 3 の直し方と件 6 を 1 つの変更で解くか（要件 2・9）** — 前提（件 3 が残る）を**確かめた**。親が先の 1 回の走査（案 B）なら件 3 と件 6 が一緒に解ける。そのとき `nesting.rs` に面 1 つの辺の口を、`pattern.rs` に欄 1 つを外す口を足す（`pattern.rs` は C31 の触るファイルの一覧に無い）。2 段目の置き場（B1＝見えない評価が 0・`pick` の順が変わりうる／B2＝今の順・2 段目のコマの置き換えには件 3 が残る）も決める。
3. **要件 2.3 の乱数の並び** — 下書きの「見える部品だけの並びは今と変えない」と**食い違う**。親が先の順は、深い段の部品の番号が浅い段より小さいシェルで並びを変える（既存のテストでは 0 本）。O1（深さの段ごと）か O2（見えると分かったものの番号の昇順・①は先に入れる）を選び、§8 に書く。
4. **新しい出番の向き（要件 3.2）** — 下書きの前提（部品を一番上にそろえ、起点を動かさない）と**食い違う**。出番の世代は「隠れていた窓を出すたびに進む」値なので、新しい出番＝閉じて開いた、と読むと要件 3.3 と同じ決まりになるのは逆向き（一番上も新しい出番で起点を置き直す）。
5. **窓の閉じで部品の 3 語を残す（要件 3.1）** — 実現できることを**確かめた**。捨てる種類を選べる形に関数を分ければ、回数つきの `always` と取り込んだ絵の子の決まりは変わらない。議題 4 の向きにかかわらず、新しい出番でも同じ扱いにそろえる。
6. **窓の知らせの面の番号の変化（要件 4）** — 前提を**確かめた**（台帳の `runonce` の備考とも食い違う今の振る舞い）。下書きに無い穴として、前の面の `PatternState`（一番上の欄と部品の欄）が新しい面に残る。`\b` の経路と同じく消すかを要件に足す。
7. **停止の記録の範囲と段（要件 5）** — 5.3 は 5.1 に無い経路（表の差し替え・表に無い animation の防御の腕）を含む。差し替えで捨てる再生を 1 行ずつ出すか、まとめて 1 行かを決める。段（`always`・`talk` は `debug!`、ほかは `info!`）は既存の `log_play_end!` の型を広げれば足りる。
8. **正確な起点（要件 6）** — 6.1 は 1 刻み遅らせずに求められるが、辺の種類ごとの求め方と `Residual` の時刻が新しい仕組みになる（下書きの「直す」の前提は**実現できる**、規模は 2〜3）。6.2 は seriko に差し替えの時刻が届いていない。(a) 時刻を足す（`areka-runtime` の `frame/switch.rs` に触る＝C31 の約束の外）、(b) シェルだけ `TextRoutingApplied` の時刻、(c) 6.3 で記録して閉じる、から選ぶ。
9. **件 7 を残すか切り出すか（要件 10.5）と予算の意味** — 見込みは 17〜23 で 20 を越えうる（下書きの「越えない見込み」と**食い違う**）。切り出すと 15〜20。ただし議題 2 で `nesting.rs` に口を足すなら、切り出した spec と直列。残すなら、強連結成分で予算が尽きる表の答えが変わる点（10.2 と 10.3 のどちらを保つか）を決める。
10. **要件 8 の範囲** — 前提を**確かめた**（残る写しは `table.rs` の 1 か所）。網羅の `match` の腕（`gate`・抽選の輪）は語を足すとコンパイルが止まるので対象の外でよい。

## 6. 設計の段へ持ち越す調べもの（Research Needed）

- 案 B1 で 2 段目を部品ごとに 1 段目の直後へ動かしたとき、`pick` の乱数の消費の並びが変わる既存のテストの本数（要件の段の測りは抽選の `rng` だけを数えた）。
- 要件 6.1 の辺ごとの起点: `always` の「経過 0 と同じ見え方に戻った時刻」と「今の周のコマが始まった時刻」を求める関数、`Residual` に時刻を持たせるか、入れ物ごとの前の評価の時刻。
- 要件 6.2 の「差し替えの出来事の時刻」の定義と、`instant-to-interrupt-ticks` が `frame/switch.rs` に触るか。
- 件 7 の強連結成分を予算の下でどう打ち切るか（`walk_limits_tests.rs` の小さな予算のテストの答え）。
- 案 B の新しい走査と `plan.rs` の `flatten_surface` の辺が同じであることを固定する照合のテストの置き場（`nesting_visible_tests.rs` は 847 行）。

## 7. 設計の段の調べ（2026-12-03）

発見の種類: 既存の仕組みの拡張（軽い発見）。読んだもの: `parts.rs`・`parts_refresh.rs`・`parts_trigger.rs`・`parts_calls.rs`・`trigger.rs`・`looper.rs`・`looper_trigger.rs`・`looper_refresh.rs`・`looper_calls.rs`・`calls.rs`・`actor.rs`・`state.rs`・`timeline.rs`・`table.rs`（seriko）、`nesting.rs`・`pattern.rs`・`plan_issues.rs` と循環・予算のテスト（emo-compose）、`frame/switch.rs`（runtime）と `crates/areka` の差し替えのテスト。steering は `product.md`・`tech.md`・`structure.md`。

### 7.1 6 節の調べものの答え

- **B1 で `pick` の並びが変わるテスト**: seriko の全テスト（663 本）に一時的な見張り（呼び出しの選びの乱数を引いた段と部品を数える）を入れて 1 回回した。部品の組み直しの中で `pick` を引くのは `parts::calls_tests::alternativestart_inside_a_part_starts_the_pick_at_call_time` の 1 本だけで、引くのは 1 段目の部品 1 つ。2 段目で引くテストは 0 本。B1 でも O2 の並びでも `pick` の並びが変わる既存のテストは 0 本。見張りは外し、作業木は元に戻した。
- **6.1 の辺ごとの起点**: `Residual` に時刻は要らない。起点の式は「max(下限, 親の起点, 辺が成り立ち続けている区間の頭)」。区間の頭は辺を決める欄の今の時計のコマの境目（`always` は周の境目を含む）と、評価 1 回ぶんの「終えた・置き換えた時計」の控えから後ろへたどって求める。入れ物ごとに前の評価の時刻（`evaluated_at`）を持つ。控えに足す所は、部品と一番上の進み（末尾・止め）・抽選の発火・3 語の発火・呼び出しの始め・止め（`CallPlays::stop` に時刻を足す）。
- **6.2 の出来事の時刻**: 差し替えの相（`switch.rs` の `commit`）が seriko へ依頼を渡すフレームの時刻（`resolve_frame_now(None, world)`）を `SerikoReplace` に載せる。`instant-to-interrupt-ticks` の要件は経過の記録を `Instant` に残すので `switch.rs` に触らない見込み（brief も本 spec と重ならないと書く）。`crates/areka` の差し替えのテストの仕掛けにフレームの時刻を置く必要がある。
- **件 7 の予算**: 強連結成分（反復の Tarjan）に、呼び出し 1 回で `Budget` を 1 つ掛ける。面を開くたびに「1 ＋出る辺の数」を引く。面と辺の数の和が予算に収まる表は答えが今と同じ。小さな予算で輪を報告する今のテスト 3 本（`nesting_report_tests.rs`）と `REACHES_CALLS` のテスト 1 本は書き直す。`walk_limits_tests.rs` の読み込みの走査の記録 1 行の検体は答えが変わらない。
- **照合のテストの置き場**: 辺の決まりを `NestTable::edges_from`（`nesting_step.rs`）1 か所へ寄せ、`visible_parts` もこれを呼ぶので、既存の `visible_parts` と `flatten_surface` の檻（`nesting_visible_tests.rs`）がそのまま新しい走査の辺を縛る。seriko の側はテストのビルドで「走査の集合 ＝ `visible_parts`」を `debug_assert_eq!` で確かめる。新しいテストは `nesting_step_tests.rs` に置く。

### 7.2 決め（design.md の D1〜D12）

| 決め | 採った形 | 採らなかった形 |
|---|---|---|
| D1 件 3・件 6 | 親が先の 1 回の走査・2 段目は部品ごとに 1 段目の直後（B1）・`retain_cells` と不動点の輪を消す | B2（2 段目を輪の後にまとめる＝評価済みの子が残る） |
| D2 評価の並び | O2（見えると分かった未評価の部品のうち番号の最も小さいもの・element定義の子は親が見えた時に分かる） | O1（深さの段ごと＝element定義だけの入れ子で今と並びが変わる） |
| D3 辺の決まり | `NestTable::edges_from` 1 か所・`NestEdge` を公開 | seriko に辺の決まりの写しを持つ |
| D4 欄の外し | `PatternState::remove_cell` | 全部を写して外す（`retain_cells`） |
| D5 6.1 | 起点の式と評価 1 回ぶんの控え（`origin.rs`） | `Residual` に時刻を持たせる・求めない項を §8 に書く |
| D6 6.2 | 依頼を渡すフレームの時刻・無ければ `error!` で取りやめ | 新しい表が絵に出たフレームの時刻（seriko に届く知らせが無い） |
| D7 3.1・3.2 | `Transient::KeepWords`・`on_new_stage` が一番上の `Armed` を隠す | 一番上も閉じで捨てる |
| D8 4 | `note_stage` が `StageFace` を返し、`Changed` で `on_surface_changed` | 送り手の側で面の切り替えの合図を作る |
| D9 5 | `stop_log.rs` の 1 つの型・`talk`／`always` は debug | 経路ごとに文言を書く |
| D10 件 7 | 反復の Tarjan・予算は呼び出し 1 回の全体 | 新しい依存（petgraph＝`Cargo.lock` の席は別 spec）・予算なし（討議へ） |
| D11 行数 | `looper_stage.rs`・`parts_walk.rs` へ出す | — |
| D12 8 | `has_triggers` を `is_word` で | — |

### 7.3 まとめ

- **一般化**: 起点は 1 つの式（下限・親・区間の頭）、止めた記録は 1 つの口、辺の決まりは 1 つの関数にまとめた。刻みと出来事の直後の作り直しは同じ走査を使う。
- **作るか取り込むか**: 強連結成分は 130 行ほどで自前で書く。新しい外部のクレートは足さない。
- **減らせるもの**: `retain_cells`・見える部品の求め直しの輪・`reaches`・`REACHES_CALLS` を消す。
- **リスク**: 起点の控えは時計を終える・置き換える所の全部に手を入れる（漏れは 6.4 の遅れた刻みのテストで見つける）。差し替えの後に `Rebased` に続く `Show` が増え、`actor_replace_tests.rs` の指令の数の期待が変わりうる。
