# 差分の分析: balloon-switch-missing-face

2026-12-12 に、`main` `4de88e9f` を土台にしたこのブランチのコードを読んで書いた。コードを読んだだけで、テストも実機も SSP も動かしていない。場所は「ファイルと定義の名」で指す。案は並べるだけで、決めは要件と設計のディスカッションに任せる。

## 1. 要約

- **直す形の前例がある**: シェルの切り替えは `ScopeStates::fall_back_shell_surfaces`（`state.rs`）と `decide`（`shell_fallback.rs`）で、出し直しの前に seriko の面を替える。バルーンに無いのはこの段だけ。`decide(頼んだ面, [前の面, 0], 新しい面の集まり)` はそのまま使える。
- **「前の面」を `balloon_windows` から取ると要件 2.2 の例で外れる**: `balloon_windows` は画面に出た面、プロパティの表は台本の順の面を持つ。`\b[2]\b[9]` が同じフレームに届くと、画面は面 0 のまま、表は面 2 になる。seriko が台本の順で自分で数える必要がある。
- **seriko が新しく覚えるものは 2 つ**: 頼んだ面（`\b[-1]` でも、面を替えても忘れない）と、前の面。今は `balloon` の 1 欄に両方を押し込んでいて、`\b[-1]` で番号が消える。
- **面の集まりは `send_replace` の中で渡せる**: 書き込みの鍵の中に前の事実と新しい事実の両方がある。`frame/switch.rs` に触らずに済む。
- **要件のうち 2 か所は、今の文のままでは全部は満たせない**: 2.2（差し替えを頼んでから後始末までの約 1 フレームに出た `\b`）と、3.3（無い面を頼んだ後のアニメーション）。「8. 要件への指摘」に書いた。
- 規模は **S**（4〜6 タスク）、危なさは **低〜中**（同じ決まりを表と seriko の 2 か所が別のスレッドで持つため）。

## 2. 今の作り

### 2.1 `\b[ID]` が通る 2 本の道

| 道 | 順 | 何を覚えるか |
|---|---|---|
| プロパティ | 台本のスレッドの `BalloonFaceCueSink::emit` → `BalloonPropsTable::note_requested`（その場で書く） | `requested`＝頼んだ面。`selected`＝前の面（その時のバルーンに在れば替わる） |
| 絵 | `SerikoSink` → seriko のスレッドの `dispatch_message` → `ScopeStates::apply_balloon` → `ShowBalloon` → UI の `run_drain_phase` → `EmoPresenter::apply_show` | `ScopeStates::balloon`＝頼まれた番号（在るかどうかを見ない） |

seriko は面の集まりを知らない。`SerikoSink` の `facts`（`SkinFacts`）は strict の判定（`judge`）のために送り手の側にあり、seriko のスレッドへは渡らない。

### 2.2 切り替えの順

1. `frame/switch.rs` の `commit`: `skin_facts_copy::swapped` で新しい事実を作り、`SerikoSink::send_replace` で依頼を送る。
2. seriko（`spawn_seriko` の中の `SerikoReplace::Balloon` の腕）: `stop_slot_kind` → `rebase_balloon` → `replace_balloon_tables` → `rebased` が合図 `Rebased` を出す。番号は `current_surfaces`、無ければ 0。
3. `adapter.rs` の `send_rebased` が `PresentCommand::ReplaceTarget { show }` へ写す。
4. 次のフレーム以降の drain で `apply_replace`（`presenter/replace.rs`）が古い装着を消して登録し直し、`show` を出す。
5. 同じフレームの `step_committed` → `finish_balloon` が `BalloonPropsTable::install` で表の面を選び直し、その面で定義を選ぶ。

`install` の順は「頼んだ面 → 前の面 → 0 → いちばん若い面」。4 で頼まれた面が無いと `apply_show` が `SurfaceNotFound` で戻る。登録は済んだので返信は `Ok` で、5 はそのまま進む。

### 2.3 今の不具合は絵だけではない見込み

`apply_replace` は古い装着の子を 2 つとも消す（面と、文字の層の入れ物）。`show` が失敗すると新しい子はできない（`presenter_replace_tests.rs` の `replace_target_with_a_missing_face_logs_one_error_and_shows_nothing` が、子 0 個・今の面なしを固定している）。その後で窓を出そうとする `show_target` も `last_show` が無いので `NotShown` で失敗する。したがって**吹き出しの窓ごと現れず、台詞の字も出ない**はずである。要件の「吹き出しの絵の無い台詞」より重い。実機では見ていない。

## 3. 問いへの答え

### a. 「今出ている面」を seriko が知る時と、表が書く時

- 表: 合図が流れたその場（台本のスレッド）。
- seriko の `balloon_windows`: フレームの終わりの `report_stages`（`frame/status_report.rs`）が `current_surface_id` を読んで `StageNote::Balloon` を送り、`note_stage` が書く。必ず 1 フレーム以上遅れる。

食い違う場面は 2 つある。

1. **遅れ**: `\b[2]` の直後に切り替わると、`balloon_windows` はまだ前の面。
2. **畳み込み**: `drain_present_commands`（`frame/drain_resnap.rs`）は、同じ target へ続く `ShowSurface` を最後の 1 件だけにする。`\b[2]\b[9]` が同じフレームに届くと面 2 の指令は捨てられ、面 9 は失敗し、**画面は面 0 のまま**。表は面 2。遅れと違い、待っても揃わない。

2 は切り替えに関係なく、ふだんの `\b[2]\b[9]` でも起きる（絵は面 0、`num` は 2）。今ある不具合で、要件の範囲の外。「7. 決めること」の 2 で扱いを諮る。

揃えるには、seriko が「その時のバルーンに在る面を頼まれたら、それを前の面とする」と表と同じ数え方をする。seriko の inbox は合図と差し替えの依頼を送られた順に受けるので、どの合図がどのバルーンの時に出たかはずれない。

### b. 続けて 2 回の切り替え

表は `requested` を消さない（消すのはスコープを外す `forget` だけ）ので、2 回目でも元の番号を先に試す。seriko がシェルと同じに `balloon` を戻り先の番号へ書き換えるだけだと、元の番号が消えて 2 回目に食い違う。**頼んだ面を別の欄に持つ**必要がある。

別の欄は、`apply_balloon` が `Unchanged` を返す道でも書く。面 0 へ替わった後に台本が `\b[0]` を出すと、出す指令は無いが、表の `requested` は 0 になるため。

### c. `\b[-1]` の後の切り替え

| | 今の答え | 決めている所 |
|---|---|---|
| 絵 | 面 0 | `apply_balloon` が `ScopeState::Hidden` にして番号を捨て、`rebased` が `surface_id.or(Some(0))` で埋める |
| 定義 | 頼んだ面 → 前の面 → 0 | `finish_balloon` が `install` の答えを使う |
| プロパティ | 同上 | `BalloonFaceCueSink` は `\b[-1]` を読み飛ばすので `requested` が残る |

要件 2.4 の言う食い違いは確かに在る。直すには、`rebased` が `balloon` ではなく「選んだ面」を読む。`Hidden` の状態は残してよい。窓は見えないまま（`apply_replace` は `reveal` を偽で呼び、可視性の持ち主は `External` を引き継ぐ）で、次に `show_target` が `last_show`＝選んだ面を出す。要件 1.7 はそのまま満たせる。

注意: 隠したスコープは次の台詞で窓が現れても seriko では `Hidden` のままで、`surface_of` が面なしを返し、バルーンのアニメーションは動かない。切り替えの無いときも同じ今の振る舞いである。

### d. 面の集まりの渡し方

| | ⑴ `send_replace` が渡す | ⑵ `SerikoReplace::Balloon` に欄を足す |
|---|---|---|
| 形 | 書き込みの鍵の中で、前の事実と新しい事実のバルーンの集まりを `SerikoMsg::Replace` に添える | 値を組む `frame/switch.rs` の `split` が面の集まりを入れる |
| 触る本体 | seriko の `actor.rs`・`state.rs`・`actor_shell_arm.rs`・`skin_facts.rs`（読み口 1 つ） | 上に加えて `areka-runtime` の `frame/switch.rs` |
| 直すテストの組み立て | `SerikoMsg::Replace` をじかに組む 1 か所（`actor_replace_tests.rs`） | `SerikoReplace::Balloon` を組む 5 か所（`actor_replace_tests.rs` 4・`actor_strict_tests.rs` 1） |
| 前のバルーンの集まり | **手に入る**（鍵の中の古い値） | 別に渡す必要がある |
| C42 の約束 | 守れる | 破る（④ は `frame/switch.rs` に触らない） |

`roadmap.md` の C42 の ①（`resident-ghost-rotation`）の触るファイルの一覧に `frame/switch.rs` は無い。約束は用心のためのもので、一覧の上の重なりではない。

行数（上限 1000・`crates/log-capture-kit/tests/workspace_scan/mod.rs` の `LINE_LIMIT`）: `actor.rs` 948、`state.rs` 865、`actor_shell_arm.rs` 133、`shell_fallback.rs` 61、`skin_facts.rs` 122、`frame/switch.rs` 902、`presenter/replace.rs` 132。⑴ で `actor.rs` に足すのは十数行の見込みで収まるが、余裕は 52 行しかない。中身は `state.rs` の子か兄弟のファイルへ置くのが安全。

事実の集まりはスコープが `u32`、seriko は `ActorKey` なので写しが要る。事実に載らないスコープ（窓の無いもの、テストの空の事実）は**替えない**とするのが、シェルの `surface_ids.is_empty()` の守りと同じで、今のテストも壊さない。

### e. seriko の番号を替えると黙って食い違う所

| 所 | 起きること | 手当て |
|---|---|---|
| `stop_slot_kind` → `log_replaced` | 離れる面を `surface_of` で引いて記録する | 番号を替えるのは**この後** |
| `StageView::sync` | 世代が変わらないと古い面を使い続ける | `touch_stage` を通す |
| `refresh_replaced` → `refresh` | `stage_slots` の面でアニメを引く | 替えた後に呼ぶ今の順でよい。要件 3.3 の本体はこれで満たす |
| `apply_balloon` の同値の判定 | 面 0 へ替えた後の `\b[0]` は指令なし。絵は面 0 なので正しい | 頼んだ面の欄だけは書く |
| 後の `\b[無い面]` | 番号がまた無い面へ替わり、`ShowBalloon` は表示の層で失敗する。絵は変わらないが、`on_surface_changed` が再生を捨てるのでアニメは止まる | 「7. 決めること」の 2 |
| `note_stage` | `\b` を受けたスコープは `StageFace::Explicit` で、知らせの面を使わない | 影響なし |
| `fall_back_text_surfaces`・`seed_talk_routes` | シェルの面だけを見る | 影響なし |
| `adapter.rs` の `send_rebased`・`map_display_command` | 番号を写すだけ | 影響なし |
| `status_report.rs` の組（kanade への届け）・MCP の `dump_balloon` | 表示の層を読む | 影響なし。今は見えないバルーンとして組に載らず、直すと載る |
| `select_balloon_face`・`finish_balloon` | 表の答えを読む | 影響なし |
| strict の判定・`check_script` | 送り手の側の `SkinFacts` を読む | 影響なし |

### f. 面 0 の無いバルーンを本当に断るか

**断る**。`resolve_balloon_faces`（`areka-emo-present/src/balloon.rs`）が、どの系列からも面 0 を解けなければ `error!` と `BalloonLoadError::NoFace0` を返す。切り替えの組み立ては `build_balloon_assets` で、失敗すると `step_waiting` が `skin_switch_failed`（`stage="build"`）を残して元のバルーンのまま続ける。画像が 1 枚でも読めなければ `Bake` の失敗で、これも全体が断られる。

ただし表の面の集まり（`collect_face_facts`）は、絵の計画が作れない面を除く。届く道は外形の上限越え（一辺 16384 か面積 2^25 画素）だけとみられる。その大きさの面 0 では表がいちばん若い面を選び、`EmoWorld` から写す `SkinFacts` には面 0 が在るので食い違う。実物のバルーンではまず起きない。全透明の絵は外形が 0 でないので除かれない。

### g. 今の振る舞いを固定しているテスト

「事実に載らないスコープは替えない」とする限り、案 1 で赤になる見込みのテストは無い（実行はしていない）。

| テスト | 案 1 | 案 2・3 |
|---|---|---|
| `actor_replace_tests.rs` の `balloon_replace_keeps_shell_side_and_reports_balloon_surfaces`（`\b[5]` → 面 5 で出し直す）・`balloon_replace_reports_unseen_scopes_from_new_tables_with_surface_zero`・`balloon_replace_rings_runonce_at_the_request_time_…` | 事実が空なので保つ。渡し方 ⑵ では組み立てを直す | 影響なし |
| 同 `replace_reaching_handle_message_directly_…` | ⑴ でも ⑵ でも組み立てを直す | 影響なし |
| `actor_strict_tests.rs` の `replace_swaps_facts_between_cues` | 判定だけを見るので保つ | 影響なし |
| `state_rebase_tests.rs` の `rebase_balloon_clears_only_balloon_patterns` | `rebase_balloon` を変えなければ保つ | 影響なし |
| `presenter_replace_tests.rs` の `replace_target_with_a_missing_face_logs_one_error_and_shows_nothing` | 保つ（表示の層は変えない） | **案 2 で壊れる** |
| `balloon_props_display_tests.rs`・`switch_finish_props_tests.rs` | 保つ | 案 3 では足場の表示に target が無い分の誤りの記録が増え得る |

`switch_finish_props_tests.rs` は定義と表だけを見て、絵の面を見ない。`balloon_props_display_tests.rs` の `request_switch` は、seriko の答えの代わりに出す面をテストが手で渡す。**絵の面まで本物の seriko で通すテストは今は無い**（要件 5.2 の穴）。

## 4. 要件ごとの差分

| 要件 | 使える物 | 足りない物 |
|---|---|---|
| 1.1 | 今の出し直し | なし |
| 1.2〜1.5 | `decide`・スコープごとの回し方 | **欠け**: 面の集まり・頼んだ面・前の面 |
| 1.6 | 出し直しと後始末は同じフレーム | なし（1 フレーム遅れは生まれない） |
| 1.7 | `External`・`reveal` 偽・`last_show` | なし |
| 2.1・2.3・2.4 | 表の決まり（`install`） | **欠け**: seriko の側の同じ決まり |
| 2.2 | inbox の順 | **制約**: 依頼から後始末までの窓（8 節） |
| 2.5 | 表に触らない | なし |
| 3.1 | 今の `apply_balloon` | なし |
| 3.2 | `apply_show` は失敗しても絵を変えない | なし（誤りの記録は残る） |
| 3.3 | 替えた後の `refresh_replaced` | **制約**: 無い面を頼んだ後（8 節） |
| 3.4・3.5 | — | 変えないことの確かめだけ |
| 4.1〜4.3 | `log_shell_fallback` の形。シェルの出来事の名は `shell_switch_surface_fell_back` | **欠け**: バルーンの腕 |
| 5.1・5.3 | seriko の兄弟のテスト | 新しいテスト |
| 5.2 | 下の表 | **欠け**: 本物の seriko で通す検体 |
| 5.4 | `doc/COMPAT_ARCHITECTURE.md` 8 節の行は 1 行だけ在る | 書き直し |

通しのテスト（5.2）を置ける所:

| 足場 | 長所 | 短所 |
|---|---|---|
| `crates/areka-session/src/shell_balloon_switch_session_balloon_tests.rs`（337 行）の `lap_rig` | 台本・本物の seriko・橋渡し・drain・後始末が全部通る。2 つ目のバルーンを置く手（`add_staysee`）も在る | GPU が要り、重い。合図が届くフレームを選べない |
| `crates/areka-runtime/src/frame/balloon_props_display_tests.rs`（310 行） | 表と表示を比べる `assert_agrees` が在る | 今は seriko を通さない。`spawn_seriko` と `PresentBridge::with_swap_slot` をつなぐ必要がある。GPU が要る |
| `switch_finish_props_tests.rs`（169 行）の `rig_on` | GPU が要らない | drain も表示も無く、絵の面を確かめられない |

## 5. 直し方の案

### 案 1: seriko が在る面を選ぶ（今ある部品を伸ばす）

出し直しの前に、スコープごとに「頼んだ面 → 前の面 → 0」で面を選び、seriko の面と合図の面をそれにする。

- 長所: 絵・アニメーション・後の `\b` が同じ番号を見る。要件 3.3 と 4.3 を満たせるのは、単独ではこの案だけ。シェルの前例と同じ形。C42 の約束の内。
- 短所: 同じ決まりを表と seriko の 2 か所が持つ。

「前の面」の持ち方は 4 通り。

| | やり方 | 要件 2.2 の例 | 弱い所 |
|---|---|---|---|
| A | `balloon_windows` の面（`brief.md` の見込み） | **外れる** | 遅れと畳み込み（3 節 a） |
| B | seriko が面の集まりを常に持ち、`\b` のたびに判定する | 合う | `set_facts`（装着とスコープの追加）からも seriko へ送る必要がある。事実が入るのは装着の時なので、起動の直後の `\b` は判定できない（表は `prefill_boot_props` で先に知る） |
| C | 前の切り替えの後に頼まれた番号をスコープごとに順に覚え、差し替えの時に前のバルーンの集まりで判定する | 合う | 番号の列が伸びる（同じ番号は 1 つに詰めれば、台本が使う番号の数まで）。後から足したスコープで、足し終わる前に 2 つ以上頼まれた時だけ表とずれる。足し終わった知らせ（`ScopeAdded`）で最後の 1 つだけ残せば揃う |
| D | `SerikoSink` が送る時に「今のバルーンに在るか」の印を合図に付ける | 合う | strict でない合図の道（`emit`）でも毎回鍵を取る。合図の形が変わり、触るテストが増える |

C は `send_replace` の中だけで前後の集まりがそろい、触る所がいちばん少ない。

### 案 2: 表示の層が落ちる

`apply_replace` の `show` が失敗したら別の面を出す。

- 長所: 1 か所で済む。
- 短所: 頼んだ面も前の面も知らないので、0 しか選べない（要件 1.2 に足りない）。seriko の番号はずれたまま（3.3 に足りない）。`presenter/replace.rs` は `shell-balloon-scale-setting` の持ち場で、約束を破る。

### 案 3: 後始末が表の面を表示へ当てる

`finish_balloon` が `install` の答えを `ShowSurface` として当てる。

- 長所: 表の答えが唯一の権威になり、後始末の時点で絵・定義・プロパティが必ず揃う。8 節の窓の問題も解ける。同じフレームなので遅れも無い。
- 短所: 合図の失敗の `error!` は残る（4.3 に反する）。seriko の番号はずれたままで、アニメーションが動かない（3.3 に反する）。`frame/switch.rs` に触るので約束を破る。

### 案 1 と案 3 の組み合わせ

案 1 で選び、後始末で表示の面が表の面と違うときだけ当て直す。要件 2.2 を窓の中まで満たせるが、約束を破り、seriko の番号はその場面でずれる。

## 6. 規模と危なさ

- **規模 S**（1〜3 日・4〜6 タスク）: 前例と同じ形で、依存もクレートの境界も増えない。重いのは通しのテスト。
- **危なさ 低〜中**: 決まりの写しが 2 か所になる。同じ入力の並びを表と seriko の両方へ流して答えを比べるテストがあれば、後のずれを捕まえられる。

## 7. 決めること（要件のディスカッションへ）

1. **前の面の数え方**: 台本の順（表と同じ）で seriko が数えるか。`balloon_windows` を使うと 2.2 の例が外れる。見込みは「台本の順」。持ち方 A〜D は設計で決める。
2. **無い面を頼む `\b` を seriko が捨てるか**: 面の集まりを知れば、seriko は無い面の `\b` で番号を替えず指令も出さない、とできる。
   - (ア) 切り替えの有無に依らず捨てる: 表と完全に同じ。3.3 を満たす。ただし、ふだんの `\b[2]\b[9]` の絵が面 0 から面 2 に変わり（今ある不具合が直る）、無い面を頼んでもアニメーションが止まらなくなる。要件 3.4 と Out of scope の文を直す必要がある。装着の時にも面の集まりを seriko へ送る必要がある。
   - (イ) 1 度切り替わった後だけ捨てる: 3.4 を字のとおり守り、触る所が少ない。切り替えの前後で振る舞いが違う。
   - (ウ) 捨てない: 2.2 の例は、`\b[2]\b[9]` が両方とも差し替えの依頼の後に届くと畳み込みで外れる。3.3 も外れる。
3. **依頼から後始末までの窓**: 2.2 を「差し替えを頼む前に出た `\b` と、後始末の後に出た `\b`」に狭めるか、`frame/switch.rs` に触って窓も塞ぐか（8 節の 1）。
4. **隠したスコープのアニメーション**: `\b[-1]` → 切り替え → 次の台詞で窓が現れたとき、3.3 を当てるか、今の振る舞い（動かない）のままとするか。
5. **利用者に見える症状の書き方**: 台詞の字も出ない見込みを、要件の背景に足すか（2.3 節）。
6. **隠したスコープでも 4.1 の警告を残すか**: 窓が見えていなくても面は選ぶので、文のままなら残る。
7. **面 0 が外形の上限を越えるバルーン**: 範囲の外とするか（3 節 f）。
8. **8 節の表の既にある行の書き直し**（仮定 5）: C42 で許す重なりは末尾への追記なので、確かめるだけでよい。

## 8. 要件への指摘

1. **2.2 は、約束のファイルだけでは全部は満たせない。** `commit` で差し替えを頼んでから `finish_balloon` までの間（ふつう 1 フレームほど）に出た `\b` を、表は**前の**バルーンの面で判定し、seriko は**新しい**バルーンの面で判定する。食い違う例:
   - 前 {0,2,4}・新 {0,2}・面 2 を出している。窓の中で `\b[4]` → 絵は面 2、定義とプロパティは面 0。
   - 前 {0}・新 {0,4}・`\b[4]` を頼んである。窓の中で `\b[9]` → 絵は面 4、定義とプロパティは面 0。

   切り替えは台詞の切れ目を待ってから頼むので、窓の中で次の台詞が始まって、しかも無い面を頼んだときだけ起きる。2.2 に書いた例そのもの（面 2 は両方に在り、面 9 はどちらにも無い）は、7 節の 2 で (ア) か (イ) を選べば、どこで切れても 3 つとも面 2 になる。
2. **3.3 と 3.4 は、無い面を頼んだ後でぶつかる。** 3.3 は「出ている面の定義で動かす」、3.4 は「切り替えが無ければ今のまま」。今は無い面の `\b` でアニメーションが止まる。切り替えの後だけ動かし続けるなら振る舞いが 2 通りになる（7 節の 2）。
3. **`brief.md` の「前の面は `balloon_windows` で引ける見込み」は誤り。** 要件の用語の「前の面」（`num` が答える面）とは別の値である。
4. 残りの要件に、コードと食い違うものは見つからなかった。「読み込めるバルーンには必ず面 0 が在る」はファイルの有無として正しい。

## 9. 設計の段へ渡すこと

**要件のディスカッションの結果（2026-12-12）**: 7 節は全部決まった。2 は (ア)＝いつも捨てる（頼んだ番号は覚え、警告を残す。今の誤りの記録は指令ごと無くなる）。3 は要件 2.2 を狭める。8 節 1 の 2 つ目の例（どちらにも無い `\b[9]`）でも食い違うので、窓の中で保証するのは「両方に在る面」と「その次に続く、どちらにも無い面」まで（要件 2.3）。4 は今のまま。5・7 は要件に書いた。6・8 は要件の文のとおり。決めは `requirements.md` の「決めたこと」の表。

進める案の見込みは**案 1**（前の面は B か C、渡し方は ⑴）。絵・アニメーション・後の `\b` の番号が 1 つに揃う案が、ほかに無いため。B と C のどちらかは、7 節の 2 の答え（(ア) なら B、(イ) なら C が合う）で決まる。

調べること:

- 通しのテストの足場: `lap_rig` に面の集まりが違うバルーンを 2 つ置き、表示の面・`balloon_faces`・`num` を 1 か所で読めるか。時刻に依らず 2.2 の順を作れるか。
- `rebased` が読む番号の出どころ（選んだ面の欄を新しく持つか、書き換えた `balloon` と隠したスコープの答えを合わせるか）。
- 差し替えが途中で失敗したとき（`rebased_payload_missing` など）に、替えた番号を戻すか。シェルの前例は戻さない。
- `\b[-1]` で隠れている間に無い面の `\b` が来たときと、面の集まりがまだ無い起動の直後に `\b` が来たときの、seriko の覚え方（表は「頼んだ面」だけを書く）。
- SSP が切り替えの後にどの面を出すか。測るには開発者の許しが要る。仮定 1 はこれに依らない。
