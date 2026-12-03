# Requirements Document

## Project Description (Input)

- **困っている人**: ゴーストの作者（element定義で部品を置いたシェルや、interval `runonce`・`periodic,数値`・`talk,数値`・`random,数値` を書いたシェルを作る人）と開発者（実機の記録から animation の始まりと止まりを追う人）。
- **今の状況**: SERIKO の引き金と抽選の決まりに、一番上の面と部品とで食い違う所、見えていない部品を評価する所、記録の無い停止の経路、テストで固定されていない決め、同じ決まりの写し、入れ子をたどる手間の 2 乗の所が残っている。どれもコードの読みと決定論のテストから出た件で、実機で絵の誤りを見たものは無い。
- **変えたいこと**: 各件を「直す」か「今の決まりとして記録して閉じる」に 1 件ずつ決め、選んだ方を決定論のテストで固定し、決めを `doc/COMPAT_ARCHITECTURE.md` §8 と網羅台帳の備考に残す。乱数の消費の並びは、決めを変える件だけ、変える理由を書いてから引き直す。

## Introduction

本書は、SERIKO（`crates/areka-seriko`）の引き金（interval の 3 語 `runonce`・`periodic,数値`・`talk,数値`）の後始末と、抽選（`random,数値`・`bind+random,数値`）の評価の範囲、入れ子の走査の手間（`crates/areka-emo-compose` の `nesting.rs`）の残りを直すための要件を定める。

正典（ukadoc の `descript_shell_surfaces` の interval の項）は、窓の開け閉め・面の切り替え・部品の見え隠れと引き金の後始末の関係、抽選の境界と再生の終わりが重なる場面、見えていない部品の扱いについて何も書いていない。本書の決めは、どれも正典が黙る所の areka の裁量で、決めたものは §8 と網羅台帳に記録する。

**件の番号の振り直し**: brief.md には「件 5」の名が 2 つある。本書では次の番号で呼ぶ。

| 本書の番号 | brief.md での呼び名 | 中身 |
|---|---|---|
| 件 1 | 件 1 | 3 語の引き金の後始末（構え直し・隠す・捨てる）の一番上と部品の食い違い・停止の記録・テスト・写し |
| 件 2 | 件 2 | 抽選の「再生中か」の測り方 |
| 件 3 | 件 3 | 部品の組み直しが見えない部品も評価する |
| 件 4 | 件 4 | **解消済み・本書の範囲の外**（見える部品の数え方がコマの無い `bind+random` の pattern0 の先を数える件は、完了 spec `audit-emo-compose` で直り、seriko の期待も同じ spec で直った） |
| 件 5 | 棚卸㉛の追記の「件 5」 | 部品の側の「引き金の相の後に頭の働きのコマを当てる」テストの穴 |
| 件 6 | 11-06 の節の「件 5」 | 部品の組み直しの手間が見える部品の数の 2 乗になる |
| 件 7 | 11-06 の節の「件 6」 | 入れ子の到達の確かめの手間が鎖の深さの 2 乗になる（emo-compose） |

**今のコードの状態（要件の段で読み直した結果）**:

- 件 2 は、完了 spec `audit-seriko` が一番上（`looper.rs` の `LoopRuntime::on_tick` の抽選の輪）と部品（`parts.rs` の `PartClocks::advance` の `playing`）の両方を「その刻みの時刻までの働きのコマを当てた後、その時刻のコマが終わりでないか」で測る形に直している。brief.md の Current State に書かれた「片付けが残っていると境界のくじを飛ばす」振る舞いは、今のコードには無い。本書は件 2 を「直った形を決めとして記録し、テストで固定して閉じる」扱いにする（要件 1）。
- 件 1 の 6（写し）は、3 語の述語が `LoopTrigger::is_word` 1 つに寄り、窓の開け閉めの写しが `Armed::follow` 1 つに寄り、`Armed::arm` の時刻が `Option` でなくなった。残る写しは `table.rs` の `has_triggers` を作る所の `matches!` だけ。
- 件 1 の 7（裁量の一覧）は、網羅台帳の `runonce`・`periodic`・`talk` の備考に一部（閉じた窓で構えた `runonce` は最初に開いた時刻で鳴る・外側の面が替わっても見え続けた部品は構え直さない・非表示から戻ると `runonce` がもう 1 回鳴る・窓の開き直しで `periodic` の起点が置き直る）が既に書いてある。書いていないのは、後から見えた部品の起点が刻みの時刻であること・表の差し替えの後の構え直しが次の刻みの時刻であること・一番上と部品の差。
- 件 1 の 1〜5、件 3、件 5、件 6、件 7 は今もコードに在る（下の各要件の前置きに場所を書く）。

**抽選の決定論のテストの引き直しの見込み（要件の段で測った）**: 測り方は、`crates/areka-seriko` の全テスト（663 本）に一時的な見張りを入れて 1 回ずつ回し、該当する経路を通ったテストを数えた（見張りは外し、コードは変えていない）。

| 測ったこと | 本数 | 対象 |
|---|---|---|
| 件 2: 境界の時刻で測る案に変えると判定が変わるテスト | 2 | `parts::trigger_tests::table_without_the_three_words_never_arms_a_part`・`looper::parts_emo2_tests::emo2_part_lottery_after_stalled_ticks_is_one_extra_draw_and_at_most_80ms` |
| 件 2: 推奨の扱い（今の測り方を決めとして記録）で引き直すテスト | 0 | — |
| 件 3: 刻みの終わりに見えなかった部品で抽選の乱数を引いているテスト | 0 | — |
| 件 3: 親を先に評価し、そのコマで見える子だけを評価する順にしたとき、抽選の乱数の消費の順が変わるテスト | 0 | — |
| 件 3: 刻みの終わりに見えなかった部品を評価している（抽選以外＝`always` の時計の誕生・進行・引き金）テスト | 11 | `actor::event_time_tests` の 4 本（`bind_cue_starts_part_always_at_its_fire_time_however_late_it_is_processed`・`late_bind_cue_applies_a_part_stop_between_its_fire_time_and_the_last_tick`・`late_bind_cue_applies_part_actions_in_time_order_with_a_runonce_it_rings`・`late_bind_cue_applies_a_part_stop_when_its_triggers_ring_nothing`）・`parts::always_tests` の 5 本（`always_clock_birth_is_debug_logged_once`・`always_in_child_does_not_rewind_when_parent_switches`・`blank_survives_when_a_part_hidden_in_the_same_tick_is_dropped`・`refresh_creates_always_clock_at_event_time`・`always_part_is_born_without_rng_and_rest_frame_is_not_written`）・`parts::calls_tests::earlier_stop_does_not_hit_a_part_always_restarted_by_reshow`・`parts::trigger_tests::part_hidden_by_the_outer_frame_is_dropped_and_restarts_from_the_top_when_seen_again` |

最後の 11 本は「経路を通る」本数で、期待値が変わるかは直し方の形で決まる（上限 11）。乱数の並びの引き直しは件 2・件 3 とも 0 本の見込み。

## Boundary Context

- **In scope**:
  - 件 1: 3 語の引き金の状態と時計の、構え直し・隠す・捨てるの決まりの見直し（一番上の面と部品）。窓の知らせだけでバルーンの面の番号が変わる場面の扱い（一番上の `always` を含む）。面を離れて止まった再生と、絵に出ないまま捨てた再生の記録。`\b[番号]` の切り替えのテスト。残る写しの片付け。後から見えた部品の起点と、表の差し替えの後の構え直しの時刻。
  - 件 1 の表の差し替えの起点のために、差し替えの依頼へ時刻を足す所（`crates/areka-runtime` の差し替えの依頼を組む所）。
  - 件 2: 抽選の「再生中か」の測り方を決めとして記録し、テストで固定する。
  - 件 3: 部品の組み直しで、外側の今のコマで見える部品だけを評価する。
  - 件 5: 部品の側の、引き金の相の後に頭の働きのコマを当てる道のテスト。
  - 件 6: 部品の組み直しの手間を見える部品の数に比例する程度にする。
  - 件 7: 入れ子の到達の確かめの手間を鎖の深さに比例する程度にする（切り出しの条件は要件 10）。
  - 決めの記録（`doc/COMPAT_ARCHITECTURE.md` §8 と網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `runonce`・`periodic,数値`・`talk,数値`・`random,数値` の行の備考）。
- **Out of scope**（別の spec・今までどおり変えない）:
  - 3 語を「いつ鳴らすか」の決まりそのもの（何秒ごと・何文字ごと・再生中は見送る・面の切り替えで構え直す＝完了 `seriko-trigger-intervals`）。
  - 文字の時刻の写しと起点（完了 `seriko-talk-clock-fidelity`）。
  - 抽選の確率・境界の間隔（1,000 ms の格子・複数の境界を跨いでも 1 回だけ引く決まり・抽選の再生を跨いだ刻みの時刻で始める決まり）・乱数の出どころと種・刻みの周期。
  - 回数つきの `always`・動く絵の子・取り込んだ絵の子の時計の捨て方（完了 `animated-image-playback`・`animated-image-import` の決まり。関数を分けるのは可、決まりは変えない）。
  - `+` の組み合わせ（`seriko-interval-combinations`）・`yen-e`・`never` の自発・`\i[ID]`（`seriko-script-triggers`）。
  - 見える部品の数え方の辺の決まり（`bind+random` の pattern0 を数えない形など・件 4 で確定）と、描く側（emo-compose の `plan.rs`）。
  - 件 4。
- **Adjacent expectations**:
  - 「見えると決まった部品だけが 3 語の引き金を受ける」の約束を保つ（`parts_trigger_tests.rs` が固定）。
  - 件 1 は抽選の乱数の消費の並びを変えない。件 2・件 3 で引き直した後の期待値を基準にする。
  - `seriko-interval-combinations` が `bind+runonce` などを採るときは、本書でそろえた後始末の決まりの上に乗る。
  - emo-compose の `nesting.rs` は、同じウェーブの `element-clipping-option` が触らない約束になっている。
  - 1 ファイル 1,000 行以下を保つ（`looper.rs` 906 行・`parts.rs` 907 行は上限の近く）。時刻は正確に扱い、1 刻み遅らせる解は取らない。記録の無い失敗の経路を作らない。

## Requirements

### 要件 1: 抽選の「再生中か」は、その刻みの時刻で測る（件 2・記録して閉じる）

**Objective:** As a ゴーストの作者, I want 抽選の animation が、終わった再生の片付けの都合でくじを飛ばさないこと, so that まばたきなどが書いた確率どおりに起きる。

> 前置き（今のコード）: 一番上は `looper.rs` の `LoopRuntime::on_tick` の抽選の輪の `is_playing`、部品は `parts.rs` の `PartClocks::advance` の `playing` が、境界を跨いだ刻みの時刻 `now` までの働きのコマを当てた後、`frame_at` が `Pending` か `Active` かで測る。抽選で始まる再生の開始の時刻も `now` なので、3 語の「返すことになる開始の時刻で再生中かを測る」（`trigger.rs` の `Armed::next_starts`・`Armed::commit`）と同じ見方になっている。

#### Acceptance Criteria

1. When 境界を跨いだ刻みで抽選の animation のくじを引くか決めるとき, the seriko shall 「再生中か」を、その刻みの時刻までの働きのコマを当てた後に、その時刻のコマがまだ終わり（`-1` などの負の番号・`-1` の無い末尾）でないかで決める（一番上の面と部品で同じ）。
2. When 抽選の animation の再生が境界より前に終わり、終わりから境界までの間に刻みが 1 回も無かったとき, the seriko shall 境界を跨いだ刻みでその animation のくじを引き、乱数を 1 回引く（一番上と部品のそれぞれに、終わりと境界の間に刻みを挟まない決定論のテストを 1 本ずつ足して固定する。今のテストはどれも間に刻みを挟む）。
3. The seriko shall 境界の時刻より後で刻みの時刻以前に終わった再生を、その刻みでは再生中と見なさない（「境界の時刻で測る」形は採らない＝抽選の再生は跨いだ刻みの時刻に始まるので、開始の時刻で測る今の形が 3 語と同じ見方になる）。
4. The seriko shall 件 2 のために、既存の決定論のテストの期待値と乱数の回数を変えない。
5. The 記録 shall `doc/COMPAT_ARCHITECTURE.md` §8 と網羅台帳の `random,数値` の行の備考に、「抽選の再生中かは境界を跨いだ刻みの時刻（抽選の再生の開始の時刻）で測り、それより前に終わった再生はその刻みのくじに入る」を 1 文ずつ書く。

### 要件 2: 部品の組み直しは、外側の今のコマで見える部品だけを評価する（件 3）

**Objective:** As a ゴーストの作者, I want 絵に出ていない部品が乱数を引いたり時計を生んだりしないこと, so that 見える部品の抽選の並びと `always` の進み方が、見えている部品だけで決まる。

> 前置き（今のコード）: `parts.rs` の `rebuild` は部品の欄を空にした直後に `NestTable::visible_parts` を求め、見える扱いになった部品を全部評価する。部品の欄が空なので、部品の `always` の経過 0 の先（辺 ②'）と有効な着せ替えの先（辺 ②）が、親の部品の評価でコマが置き換える前に見える扱いになる。評価が済んだ後に見えなくなった部品のコマは `retain_cells` で外すが、その部品で引いた乱数・生まれた `always` の時計・進めた時計は残る。`parts.rs` の `//!` は「見えない部品には触らない（抽選・進行・欄への書き込みのどれもしない）」と書いている。

#### Acceptance Criteria

1. When 刻みまたは出来事の直後の作り直しで部品の欄を作るとき, the seriko shall 一番上の今のコマと、評価を済ませた親の部品の今のコマから見える部品だけを評価する（評価には抽選・`always` の時計の誕生・時計の進行・欄への書き込みのすべてを含む）。
2. When 親の部品の評価で書いたコマが、その部品の `always` の経過 0 の先、または有効な着せ替えの先を置き換えたとき, the seriko shall 置き換えられた先の部品を、その刻みでは評価しない（乱数を引かず、時計を生まず、進めない）。
3. The seriko shall 部品の抽選の乱数を、一番上の抽選を全スコープぶん引き終えた後に、スコープの昇順 → 面の種類 → 親を子より先に評価する並び → animation の番号の昇順で引き、親と子の間の並び（深さの段ごとか、見えると分かった部品の番号の昇順か）を 1 つに決めて §8 に書く。親より番号の小さい子が着せ替えの先・`always` の経過 0 の先・欄のコマの先として見えるシェルでは、並びが今と変わる（element定義だけの入れ子では変わらない。測った既存のテストで並びが変わるものは 0 本）。
4. The seriko shall 「見えると決まった部品だけが 3 語の引き金を受ける」を保つ。
5. When 外側のコマで見えない部品に `random` と `always` が在る検体を決定論のテストで刻むとき, the seriko shall その部品で乱数を引かず `always` の時計を生まないことを固定し、直す前のコードでは赤になることを確かめる。
6. If 直したことで既存のテストの期待値が変わるなら, then the seriko shall テストごとに変わる理由（見えない部品の `always` の時計が見えた時刻に生まれるようになった等）を記録してから期待値を引き直す（経路を通る既存のテストは 11 本。乱数の並びの引き直しは 0 本の見込み）。
7. While 部品が見えていない間, the seriko shall 抽選で始まった再生の時計と終わりなしの `always` の時計を捨てず、見えた刻みに開始からの経過で今のコマを決める今の決まりを変えない。

### 要件 3: 3 語の後始末を、一番上の面と部品でそろえる（件 1 の 2・3）

**Objective:** As a ゴーストの作者, I want 同じ pattern定義を一番上の面に書いても部品の面に書いても、窓を閉じて開いた後の絵と `periodic` の周の起点が同じになること, so that 書いた場所で振る舞いが変わらない。

> 前置き（今のコード）: 窓が閉じると部品は `parts.rs` の `close` で 3 語の時計を全部捨てる（再生の途中の時計と、`-1` で終わらない animation が末尾で保っているコマ `PartAnim::Residual` を含む）。一番上は `looper.rs` の `playback` を残すので、閉じても末尾のコマを保ち、再生中の 3 語は最後まで進む。窓の新しい出番の知らせでは、`actor.rs` の `on_stage` が `LoopRuntime::drop_finite` を呼び、部品だけ `close` と同じく 3 語の時計を捨てて引き金の状態を隠す（次に開いた時刻が `periodic` の新しい起点になる）。一番上の `Armed` には触らない。

#### Acceptance Criteria

1. When バルーンの窓が閉じたとき, the seriko shall 部品の 3 語の再生中の時計と末尾で保っているコマを捨てず、一番上の面と同じく、閉じている間も再生を開始の時刻からの経過で進め、開き直した後に今のコマ（末尾で保っているコマを含む）を出す（一番上の扱いにそろえる）。
2. When 閉じた知らせを受けないまま窓の新しい出番の知らせを受けたとき, the seriko shall 新しい出番を「窓が閉じて開いた」と同じに扱い、一番上の面でも部品でも、出番の知らせが運ぶ時刻を `periodic` の新しい起点にし、`runonce` の 1 回は使い済みのまま保ち、3 語の再生中の時計と末尾で保っているコマは 3.1 と同じく捨てない（出番の世代は隠れていた窓を出すたびに進む値なので、新しい出番は閉じて開いたことを意味する。一番上を部品の扱いにそろえる）。
3. While バルーンの窓が閉じている間, the seriko shall 一番上の面でも部品でも新しい 3 語の再生を始めず、開き直した時刻を `periodic` の新しい起点にし、`runonce` の 1 回は使い済みのまま保つ（今の決まりを保つ）。
4. When 窓が閉じたとき・窓の新しい出番の知らせを受けたとき, the seriko shall 回数つきの `always` と取り込んだ絵の子の時計を捨てる今の決まりを変えない。
5. The seriko shall 本要件の変更で抽選の乱数の消費の並びを変えない。
6. When 本要件の各項を決定論のテストで固定するとき, the seriko shall 一番上の面と部品に同じ pattern定義を書いた検体で、窓を閉じて開いた後のコマと `periodic` の開始の時刻が一致することを確かめる。

### 要件 4: 窓の知らせだけでバルーンの面の番号が変わったら、面の切り替えとして扱う（件 1 の 1）

**Objective:** As a ゴーストの作者, I want `\b[番号]` を書かないゴーストでも、表示の層が選んだバルーンの面の番号が変わったときに `runonce`・`periodic`・`always` が新しい面で始め直すこと, so that `\b[番号]` で切り替えたときと同じ絵になる。

> 前置き（今のコード）: `actor.rs` の `on_stage` は窓の知らせ（`StageNote::Balloon`）を `ScopeStates::note_stage` で覚えてから `LoopRuntime::refresh` を呼ぶ。`\b[番号]` を受けていないスコープでは、知らせの面の番号がそのままバルーンの面の番号になる（`state.rs` の `balloon_face`）が、番号が変わっても `LoopRuntime::on_surface_changed` は呼ばれず、引き金の状態と再生は前の番号のまま残る。一番上の `always` も同じ。

#### Acceptance Criteria

1. When `\b[番号]` を受けていないスコープで、窓の知らせのバルーンの面の番号が前に覚えた番号と違うとき, the seriko shall それを面の切り替えとして扱い、前の面の再生と引き金の状態を捨て、知らせが運ぶ時刻で構え直す（`runonce` はその時刻で鳴り、`periodic` の起点はその時刻、一番上の `always` はその時刻から頭で始まる）。
2. When 窓の知らせのバルーンの面の番号が前に覚えた番号と同じとき, the seriko shall 構え直さない（開け閉めの写しだけを行う）。
3. Where スコープが `\b[番号]` を受けている, the seriko shall 窓の知らせの面の番号で構え直さない（今の決まりを保つ）。
4. When 前に覚えた番号が無いスコープ（初めての知らせ）のとき, the seriko shall 今までどおり面に入った扱いで構える。
5. When 4.1 の面の切り替えとして扱うとき, the seriko shall 前の面の animation のコマと部品の欄を新しい面に残さない（バルーンの面の番号を台本で替えた経路と同じく消す）。
6. The seriko shall 本要件の振る舞いを決定論のテストで固定する（前の面のコマが残らないこと・番号が変わる・同じ・`\b[番号]` を受けた後、の 3 つ）。

### 要件 5: 止まった再生と、絵に出ないまま捨てた再生を記録に残す（件 1 の 4）

**Objective:** As a 開発者, I want 面を離れた瞬間に再生中だった animation と、鳴らしたのに絵に出ないまま捨てた再生が、実機の記録で追えること, so that 「いつ止まったか」「鳴らした記録が本当に絵に出たか」を記録だけで判断できる。

> 前置き（今のコード）: `looper.rs` の `LoopRuntime::on_surface_changed` は、面の切り替え・隠すで一番上の `playback` を黙って捨てる（「停止」も「末尾残留」も記録しない）。部品の 2 段目で鳴った再生が、同じ評価の後の回で別の 3 語のコマに隠されると、`trigger.rs` の `log_fired` の「鳴らした」の `info!` が出たまま、刻みの最後の `drop_unseen_transient` で時計と状態を捨てる（記録は `debug!` の「seriko: part 引き金の時計を捨てた」だけ）。

#### Acceptance Criteria

1. When 面の切り替え・隠す（`\s[-1]`・`\b[-1]`）・窓の知らせによる面の番号の変化で、一番上の面の再生中の animation を捨てるとき, the seriko shall 捨てる animation ごとに 1 行、止めたことが分かる記録を、既存の再生の終わりの記録と同じ文言の型と同じ欄（スコープ・面の種類・animation の番号）で出す（抽選・`runonce`・`periodic`・呼ばれて始まった再生は `info!`、`talk` と `always` は `debug!`＝`always` は面が替わるたびに止まるので `info!` では記録が溢れる）。
2. When 部品の 3 語の再生が、鳴らしたのと同じ刻みのうちに見えなくなって捨てられたとき, the seriko shall 「鳴らした」の記録の後に、絵に出ないまま捨てたことが分かる記録を 1 行出す（`info!`、`talk` は `debug!`）。
3. The seriko shall 再生を止める・捨てる経路のどれにも、記録の無い経路を残さない（シェル・バルーンの表の差し替えで再生と部品の時計を捨てる経路と、表に無い animation の再生を外す防御の経路を含め、1.1 と同じ型・同じ段で animation ごとに 1 行出す）。
4. The seriko shall 本要件の各記録を、記録を拾う決定論のテストで固定する。

### 要件 6: 引き金の起点の時刻を正確に扱う（件 1 の 7 の 4 つ目）

**Objective:** As a ゴーストの作者, I want 後から見えた部品の `runonce`・`periodic` と、表を差し替えた後の引き金が、画面の刻みの時刻でなく出来事の時刻を起点にすること, so that 刻みが遅れても周の起点がずれない。

> 前置き（今のコード）: 後から見えた部品の起点は、見えたと分かった刻みの時刻（`parts.rs` の `rebuild` の 2 段目が `now` で構える）で、外側のコマが替わった時刻ではない。シェル・バルーンの表を差し替えた後の構え直しは、差し替えの後の最初の刻みの時刻になる（`looper.rs` の `forget_slot_kind` が状態を捨て、次の `on_tick` が `now` で構える）。

#### Acceptance Criteria

1. When 外側のコマが替わって部品が見え始めたとき, the seriko shall その部品の 3 語の起点を、部品を見せたコマが始まった時刻（着せ替えの変化・面の切り替えの出来事で見えたなら、その出来事の時刻）にする（刻みが遅れても起点は同じ）。
2. When シェルまたはバルーンの表を差し替えたとき, the seriko shall 新しい表での構え直しの起点を、差し替えの出来事の時刻（新しい表が効いたフレームの時刻。細かい定義は設計の段で決める）にする。その時刻は差し替えの依頼とともに seriko へ届ける（seriko は自分で時計を読まない。依頼を組む `crates/areka-runtime` の側も本 spec の範囲に入る）。
3. If 設計の段で正確な時刻が求められないと分かった項があれば, then the 記録 shall その項に使う時刻と、正確な時刻を使えない理由を §8 と網羅台帳の備考に書く。
4. The seriko shall 本要件の起点を、刻みを遅らせた決定論のテスト（同じ出来事を遅れた刻みと遅れない刻みで処理して同じ開始の時刻になる）で固定する。

### 要件 7: 決めを固定するテストの穴を埋める（件 1 の 5・件 5）

**Objective:** As a 開発者, I want バルーンの面の `\b[番号]` の切り替えと、部品の引き金の相の後の頭の働きのコマが、テストで固定されていること, so that 後の変更で黙って崩れない。

> 前置き（今のコード）: `\b[番号]` でバルーンの面を替えたときに 3 語が構え直ることは、シェルの面と同じ `LoopRuntime::on_surface_changed` を通る（`actor.rs` の `\b` の経路）が、バルーンの面でそれを踏むテストは無い。引き金の相の後に pattern定義の呼び出し（頭の働きのコマ）をもう一度当てる道は、一番上だけ `looper_calls_tests.rs` の `periodic_start_applies_its_head_call_in_the_same_tick` で固定されていて、部品の側には同じ形のテストが無い。

#### Acceptance Criteria

1. When `\b[番号]` でバルーンの面を別の番号へ替えたとき, the seriko shall その時刻で引き金を構え直し、`runonce` をその時刻で鳴らし、`periodic` の起点をその時刻にする（今の振る舞い）ことを決定論のテストで固定する。
2. When `\b[番号]` で同じ番号を指し直したとき, the seriko shall 構え直さないことを決定論のテストで固定する。
3. When 部品の `periodic` が刻みの中で鳴り、その頭が働きのコマ（`start` など）のとき, the seriko shall 鳴った時刻の頭の働きのコマを同じ刻みで当てることを、構えてあった部品（1 段目）と新しく見えた部品（2 段目）のそれぞれで決定論のテストで固定する。
4. The seriko shall 本要件のために振る舞いを変えない（テストを足すだけ）。

### 要件 8: 同じ決まりを 1 か所に置く（件 1 の 6）

**Objective:** As a 開発者, I want 「3 語のどれかか」の決まりが 1 か所にだけ書いてあること, so that 語を足すときに直し漏れが起きない。

> 前置き（今のコード）: 3 語の述語は `trigger.rs` の `LoopTrigger::is_word` に寄っている。表を作る所（`table.rs` の `has_triggers` を求める所）だけが `has_talk || matches!(Runonce | Periodic)` で同じ決まりを別に書いている。窓の開け閉めの写しは `Armed::follow` 1 つ、`Armed::arm` の時刻は `TimePoint` で、どちらも片付け済み。

#### Acceptance Criteria

1. The seriko shall 「3 語のどれかか」を 1 つの述語で決め、表を作る所もその述語を使う。
2. The seriko shall 本要件のために振る舞いを変えない（既存のテストが全部同じ結果になる）。
3. The seriko shall 3 語を網羅の `match` の腕で並べる所（語を足すとコンパイルが止まる所）を写しと数えず、本要件の対象にしない。

### 要件 9: 部品の組み直しの手間を、見える部品の数に比例させる（件 6）

**Objective:** As a ゴーストの作者, I want 部品の多いシェルでも、刻みごとの部品の組み直しが部品の数の 2 乗で重くならないこと, so that 大きなシェルでも刻みが遅れない。

> 前置き（今のコード）: `parts.rs` の `rebuild` は、評価で見える部品が増えるたびに `NestTable::visible_parts` を最初から求め直す（増えなくなるまで回す）。見える部品が V 個なら、走査の手間は V² の程度になる。`unwrite` は欄 1 つを外すのに、`retain_cells` で部品の欄を全部写し直す。

#### Acceptance Criteria

1. When 刻みで部品の欄を作り直すとき, the seriko shall 見える部品を求める走査で訪れる面の数を、見える部品の数に比例する程度に抑える（見える部品を 1 つ足すたびに全部をたどり直さない）。
2. When 部品の animation の欄 1 つを外すとき, the seriko shall ほかの欄を写し直さない。
3. The seriko shall 本要件の変更で、抽選の乱数の回数と並び・時計・欄の中身を変えない（要件 2 を適用した後の期待値を基準にする）。
4. The seriko shall 鎖（部品が部品を見せる深い入れ子）と扇（一番上に多くの子）の検体で、走査で訪れる面の数が部品の数に比例することを決定論のテストで固定する。

### 要件 10: 入れ子の到達の確かめの手間を、鎖の深さに比例させる（件 7）

**Objective:** As a ゴーストの作者, I want 深い入れ子を持つシェルを読み込むときの循環の確かめが、深さの 2 乗で重くならないこと, so that 大きなシェルの読み込みが遅れない。

> 前置き（今のコード）: emo-compose の `NestReport::from_world`（`nesting.rs`）と `plan_issues::shape_issues`（`plan_issues.rs`）は、（先, 親）の組ごとに `reaches` を 1 回呼び、1 回は広がりの予算いっぱいまでたどる。同じ組の答えは覚えるが、深さ d の鎖では手間が d² の程度になる（予算 `VISIT_BUDGET` で打ち切るので止まりはする）。

#### Acceptance Criteria

1. When 面の表から入れ子の報告と形の誤りを集めるとき, the emo-compose shall 循環の判定の手間を、面と辺の数に比例する程度に抑える（組ごとに鎖をたどり直さない）。
2. The emo-compose shall 本要件の変更で、広がりの予算に収まる表について、報告する循環・無い番号・形の誤りの中身と並びを変えない（`walk_limits_tests.rs` の深い鎖の検体 `ring_of`・`RING_LAST` の答えを含む。予算が尽きる表での打ち切り方は設計の段で決める）。
3. If 広がりの予算が尽きる場合, then the emo-compose shall 今と同じく `error!` を報告 1 つにつき 1 度だけ出し、黙って打ち切らない。
4. The emo-compose shall 鎖を今の検体より長くしても答えが変わらず通ること、手間が鎖の長さに比例することを決定論のテストで固定する。
5. The 本 spec shall 本要件を本 spec の中で扱う（別の spec へ切り出さない。規模の見込みは 17〜23 タスク＝規模 L）。

### 要件 11: 決めを記録する

**Objective:** As a 開発者, I want 正典が黙る所の areka の決めが、文書と網羅台帳に 1 文ずつ残ること, so that 後で読む人がコードを読まずに決まりを知れる。

#### Acceptance Criteria

1. When 本 spec が決まりを変えた・足したとき, the 記録 shall `doc/COMPAT_ARCHITECTURE.md` §8 に、項目ごとに 1 行（裁量・根拠・出典 spec）を足す。
2. The 記録 shall 網羅台帳の `runonce`・`periodic,数値`・`talk,数値` の行の備考に、本 spec で決めた後始末の決まり（窓の閉じ・新しい出番・窓の知らせの面の番号の変化・後から見えた部品の起点・表の差し替えの後の起点）のうち、まだ書いていないものを 1 文ずつ足す。
3. The 記録 shall 網羅台帳の `random,数値` の行の備考に、要件 1 と要件 2 の決め（再生中かの測り方・見えない部品は評価しない）を 1 文ずつ足す。
4. If 本 spec が完了した spec の決め（`seriko-trigger-intervals` の部品の後始末など）を改めたなら, then the 記録 shall 改めた中身を §8 の行に書く（完了した spec の文書は直さない）。
5. The 記録 shall 要件の本文・§8・網羅台帳の備考に、spec の作業文書の番号（要件の番号・タスクの番号）を書かない。

## 要件の討議で決めたこと

1. 抽選の「再生中か」は今の測り方（境界を跨いだ刻みの時刻で測る）を決まりとして記録し、間に刻みを挟まないテストで固定して閉じる（要件 1）。
2. 見えていない部品は、抽選・`always` の時計の誕生・進行・欄への書き込みのすべてで評価しない（要件 2）。
3. 窓が閉じても、部品の 3 語の再生と末尾で保っているコマを捨てない（一番上にそろえる・要件 3.1）。
4. 窓の新しい出番は「閉じて開いた」と同じに扱い、一番上も `periodic` の起点を置き直す（一番上を部品にそろえる・要件 3.2）。
5. 窓の知らせだけでバルーンの面の番号が変わったら面の切り替えとして扱い、前の面のコマも消す（要件 4）。
6. 止まった再生の記録は animation ごとに 1 行、抽選・`runonce`・`periodic`・呼ばれた再生は `info!`、`talk` と `always` は `debug!`。表の差し替えでも animation ごとに出す（要件 5）。
7. 後から見えた部品の 3 語の起点は、部品を見せたコマが始まった時刻（出来事なら出来事の時刻）にする（要件 6.1）。
8. 表の差し替えの後の起点は差し替えの時刻にし、その時刻を差し替えの依頼で seriko まで運ぶ（`crates/areka-runtime` の差し替えの依頼を組む所に触る・同じウェーブの spec と触る順を設計の段で合わせる・要件 6.2）。
