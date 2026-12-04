# ギャップ分析: seriko-stage-face-first-cue

- 分析日: 2026-12-04
- 対象: `requirements.md`（起草の既定＝方針 2・方針 1 は `Where` の条件で併記）
- 読んだもの: `brief.md`・`requirements.md`・steering（`product.md`・`tech.md`・`structure.md`）・`crates/areka-seriko/src` の `state.rs`・`actor.rs`・`looper.rs`・`looper_stage.rs`・`looper_refresh.rs`・`looper_trigger.rs`・`parts_refresh.rs` と関わるテスト、`crates/areka-runtime/src/{assets.rs,frame/status_report.rs,frame/attach.rs,frame/balloon_face.rs}`、`crates/areka-emo-present/src/{balloon.rs,presenter/hub.rs,presenter/show.rs}`、`doc/COMPAT_ARCHITECTURE.md` §8、完了 `seriko-trigger-lottery-gaps` の要件、ukadoc（ukadoc MCP）。SSP の MCP は呼んでいない。

## 1. 要約

- **原因の場所は brief のとおり 1 か所**: `ScopeStates::apply_balloon`（`state.rs:270`）は `self.balloon` に記録が無ければ、最初の `\b[n]` を窓の知らせの面（`balloon_windows`・`note_stage` が書く）と比べずに `Changed` を返す。`self.balloon` は挿入だけで消されない（`remove`・`clear`・`retain` は 0 件）ので、鳴り直しは「スコープごと・seriko の始まりから 1 回だけ」起きる。
- **本番のゴーストでは `runonce`・`periodic` の鳴り直しは起きない（潜在の食い違い）**: バルーンの表は `areka-emo-present` の `synthetic_surfaces_txt` が作る「`surface{ID}` に element0 を 1 つ置くだけ」の surfaces.txt から組まれ（`balloon.rs:581`・`assets.rs:565`）、SERIKO の 3 語も抽選も持たない。バルーンの動く絵（APNG・動く WebP）は `always` を 1 本持つ部品（子）へ分解されて部品の時計で回り、一番上の切り替えでは捨てない。したがって今の本番で見える差は、同じ面の `ShowBalloon` が 1 件余分に出る（表示層ではキャッシュに当たるコマ送り扱い）ことと部品の `entered` の扱いくらいで、`runonce` が鳴り直すのは手書きの表を使う seriko のテストの中だけである。
- **SSP では測れない見込みが高い**: ukadoc のバルーンの設定（descript.txt・`balloons*s.txt`）に SERIKO（`animation*.interval` 等）も surfaces.txt も無く、バルーンのアニメーションの記述はオンライン表示の印（`onlinemarker.*`）だけ。バルーンの面の動く絵を動かすこと自体が §8 の「【上書き】バルーンの面の動く絵を動かす」（ukadoc が黙る所を areka が決めた行）である。`runonce`・`periodic` の鳴り直しという場面は SSP に存在しない。
- **場面の頻度**: 窓の知らせの面は、`\b` を受けていないスコープでは実際上いつも 0（装着で面 0 を確立・知らせは `current_surface_id` か前の番号か 0）。よって場面は「スコープが seriko の始まりから初めて受ける数値の `\b` が `\b[0]`（`\b0`）」で、台本の頭で `\b[0]` を書いて面を戻すゴーストでは起動後の最初の 1 回にほぼ必ず当たる。
- **方針 1 の最小の直しは `state.rs` の数行**（`apply_balloon` の「同じか」の判定を、私有の `balloon_face`＝`\b` の記録が無ければ知らせの面、に替え、`Shown(id)` は記録するが欄は消さず `Unchanged` を返す）。`actor.rs` は触らずに済む。方針 2 なら製品のコードは 0 行。規模はどちらも S、リスクは低。

## 2. 今の姿（調べた事実）

### 2.1 `\b[番号]` の経路（`actor.rs:748-800`）

1. `resolve_balloon_key` → `SurfaceTarget::{Show(id), Hide}`（名前形は文字の層へ譲って skip、壊れた数値は `error!`＋skip）。
2. `catch_up`（出来事の時刻 `at` まで今の面を進めた絵 `caught`）。
3. `leaving`（離れる面の番号＝`states.surface_of(scope, Balloon)`＝`balloon_face`、理由＝`SurfaceChanged`／`Hidden`）。
4. `states.apply_balloon(scope, target)`。
5. `on_surface_shown`: `LoopRuntime::on_surface_shown`（ずれを 0 へ、止めた `always` の印と部品の印を消す）。`Unchanged` なら印を消したときは `refresh` で始め直した絵を、消さなければ `caught` を出す。
6. `Changed` なら `on_surface_changed`（一番上の再生を animation ごとに `log_top_stop` して捨て、`armed` を捨て、`entered_faces` に入れる）→ `refresh`（`entered` で部品の下限を `at` に）→ 指令を 1 件出す。

`\b[番号]` の指し直し（2 回目以降の同じ番号）は 5 だけを通る。これが要件 1.4（完了 spec の要件 7.2）の「構え直さない」の実体。

### 2.2 窓の知らせの経路（`actor.rs:536` `on_stage`・`state.rs:670` `note_stage`）

- `note_stage` は `balloon_windows` を必ず上書きし、`self.balloon` に記録が在れば `Explicit`、無ければ `First`／`Same`／`Changed { left }`（`Changed` のときだけバルーンの欄 `pattern_states` を消す）。
- `on_stage` は世代が新しければ `StageAck` と `on_new_stage`、`Changed` なら `on_surface_changed(…, StopCause::StageFace)`、最後に `refresh`。
- 完了 spec の要件 4.4 により、最初の知らせ（`First`）は「面に入った」扱いで知らせの時刻に構える。つまり問題の場面では、引き金は知らせで 1 回構え、最初の `\b[n]` でもう 1 回構え直される。

### 2.3 状態の持ち方（`state.rs`）

| 持ち物 | 書く所 | 消す所 |
|---|---|---|
| `balloon: BTreeMap<ActorKey, ScopeState>` | `apply_balloon` だけ | 無い（`ScopeStates` の作り直し＝ゴーストの起動・切り替えまで残る） |
| `balloon_windows: HashMap<ActorKey, BalloonWindow>` | `note_stage` | 無い |
| `balloon_face(scope)`（私有） | — | `\b` の記録が在ればそれ（`Hidden` は面なし）、無ければ知らせの面 |

- `shown_slots`（抽選の対象・乱数の引き順）は `self.balloon` だけを見る。知らせだけのバルーンは抽選の対象に入らず、最初の `\b[n]` の後から入る。`stage_slots`（進行の対象）は `balloon_windows` も見る。
- 方針 1 でも 2 でも、最初の `\b[n]` の後に `self.balloon` へ `Shown(n)` が入れば `shown_slots` は同じになるので、要件 3.5（乱数の回数・順を変えない）は「方針 1 でも `Shown(n)` を記録する」ことで保てる。

### 2.4 窓の知らせの面がどう決まるか（`areka-runtime`）

- 装着（`frame/attach.rs:379`）でバルーンは全スコープとも不可視のまま `ShowSurface { surface_id: 0 }` で確立する。スコープ 1 の面 0 はそのスコープの系列の面 0（`balloonk0` 等）。
- 知らせ（`frame/status_report.rs:171`）の面＝`presenter.current_surface_id(target)`、隠れていれば前に知らせた番号、どちらも無ければ 0。開け閉め・面・世代の組が前と違うフレームだけ送る。
- 表示層の面を変えるのは seriko の `ShowBalloon`（drain の後の `select_balloon_face`）とバルーンの切り替え（`Rebased`・今の面か 0）だけで、台本の始まり・終わりで面を 0 へ戻す処理は見当たらない。
- よって `\b` を受けていないスコープの知らせの面は実際上いつも 0。場面は「最初の数値の `\b` が `\b[0]`（`\b0` を含む）」と言い換えられる。`\b[2]` などで始めるゴーストでは場面に当たらない（要件 1.2 の経路）。

### 2.5 バルーンの SERIKO 定義の出どころ（本番）

- `assets.rs:521-565`: スコープごとに `build_balloon_target_from_faces_with_limits` → `AnimationTable::from_world(&emo_world)`。
- `emo_world` の元は `balloon.rs:581` `synthetic_surfaces_txt`（各面に `element0,overlay,<実ファイル名>,0,0` だけ）。バルーンの surfaces.txt を読む経路は無い（grep で 0 件）。
- 動く絵は `areka-emo-compose` の `film.rs` の `decompose` で `always` を 1 本持つ子へ分解（§8「動く絵と `always` の再生」）。子の時計は `parts.rs` の `PartClocks` で、一番上の切り替え・`on_surface_changed` では捨てない。終わりなしは巻き戻さず、回数つきは「どこにも表示されていなかった状態から表示されるたび」にだけ始め直す。
- 結論: 本番のバルーンの表には `runonce`・`periodic`・`talk`・抽選の語は現れない。brief の「`runonce` が鳴り直す」は seriko の決まりとしては正しいが、今の本番では観測されない。roadmap・brief にもバルーンへ SERIKO 定義を持ち込む spec は見当たらない。

### 2.6 本番で見える差（推定）

- 方針 2（今）で最初の `\b[0]` が出すもの: 一番上の再生は無いので停止の記録は 0 行、`armed` も無い。`refresh` は表が連続（動く絵あり）なら作り直した欄の `ShowBalloon`、静止画だけなら `apply_balloon` の `ShowBalloon { pattern: 空 }` を 1 件出す。
- 表示層は同じ面・同じ着せ替え・同じ拡大率の適用を「コマ送りだけ」と判定し、合成はキャッシュに当たる（`presenter/show.rs:88-110`）。見た目の差は無い見込み。ただし外から所有される見えていないバルーンでは `show_or_hold` の預かりの判定が絡むので、**設計の段で確かめる項目**（後述 R2）。

### 2.7 ukadoc と SSP

- `\b[ID番号]`（https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#b-ID ）: 「現スコープ側のバルーンをID番号のバルーンに変更する」。同じ番号を指したとき・アニメーションの扱いには黙る。
- バルーンの設定（descript_balloon）: SERIKO の項目は無い。アニメーションの語はオンライン表示の印（`onlinemarker.filename`・`onlinemarker.interval`）だけ。
- `runonce`（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#runonce ）は「サーフェスに切り替わった瞬間に1回のみ再生」で、シェルの surfaces.txt の語。
- したがって SSP で同じ場面（バルーンの `runonce`・`periodic`）を測ることはできない。測れるとしたら「SSP がバルーンの面の動く絵を動かすか・同じ番号の `\b` で動く絵が頭へ戻るか」だが、これは本 spec の要件（3 語の構え直し）とは別の問いで、§8 の【上書き】行が既に areka の裁量として決めている領域。要件 4.3（測らなかったことを書く）の経路になる見込みが高い。

## 3. 要件と資産の対応（ギャップの印: Missing／Unknown／Constraint）

| 要件 | 今の資産 | ギャップ |
|---|---|---|
| 1.1 知らせの前の最初の `\b[n]` は構える | `apply_balloon` の `None` → `Changed` | 振る舞いは在る。テスト: `balloon_cue_to_another_face_fires_runonce_…` の前半（`\b[1]` at 1000）が間接に踏むが、最初の `\b` の `runonce` の時刻そのものは固定していない — **Missing（テスト）** |
| 1.2 知らせと違う番号の最初の `\b[m]` は切り替え＋停止の記録 | 同上（`leaving` が知らせの面を返す） | 振る舞いは在る。停止の記録の行数まで固定したテストは知らせの面の変化（`noted_face_change_logs_one_stop_…`）だけ — **Missing（テスト）** |
| 1.3 最初の `\b[-1]` は隠す | `Hide` の腕 | 在る（`state_stage_tests::balloon_hide_cue_leaves_no_face`）。方針 1 の判定を `Show` の腕だけに入れれば変わらない |
| 1.4 指し直しは構え直さない | `balloon_cue_to_the_same_face_does_not_rearm` | 在る |
| 1.5 `\b` の後の知らせは構え直さない | `note_stage` の `Explicit`・`noted_face_change_after_a_balloon_cue_does_not_rearm`・`same_noted_face_and_noted_change_after_a_cue_log_no_stop` | 在る（後の 2 本はちょうど本 spec の場面の後の知らせを踏んでおり、方針 1・2 のどちらでも通る見込み） |
| 1.6 他のスコープを変えない | 状態はスコープの鍵で分かれる | 在る。専用のテストは無い — 必要なら足す |
| 2.1〜2.4 方針 1 | 無い | **Missing（製品のコード）**: `apply_balloon` の判定を知らせの面込みにする。`pattern_states` を消さない・`Shown(n)` は記録する |
| 2.5 方針 2 | 今の振る舞い | 在る。**Missing（テスト）**: 場面そのもの（`runonce`・起点・停止の記録）を固定したテストが無い |
| 2.6 一番上と部品を同じ方針で | `ApplyOutcome` 1 つで一番上（`on_surface_changed`）と部品（`entered`・`parts.on_surface_shown`）の両方が分かれる | 判定を `apply_balloon` に置けば自然に揃う — **Constraint**（actor 側で一番上だけ分ける形を取らない） |
| 3.1〜3.3 テスト | `actor_stage_close_tests.rs`（474 行）の `FACES`・`on_face1`・`stop_lines`・`run_ticks_top` | 足場は在る。場面のテストは同じファイルへ足せる（1,000 行の目安の内） |
| 3.4 注入した時刻 | `at_ms`・`rig.tick` | 在る |
| 3.5 既存の期待値と乱数を変えない | `window_notes_do_not_change_the_lottery_draw_*` | 方針 1 でも `Shown(n)` を記録すれば `shown_slots` は方針 2 と同じ — **Constraint** |
| 3.6 変える期待値は場面のテストだけ | — | **Unknown**: 方針 1 のとき、本番の経路（装着 → 面 0 の知らせ → 台本の最初の `\b[0]`）を通る crate の外のテストが `ShowBalloon` の件数を数えていないか（R3） |
| 4.1〜4.5 §8 の 1 行 | §8 の seriko-trigger-lottery-gaps の行群（`COMPAT_ARCHITECTURE.md:509` 付近） | **Missing（文書）**。SSP は測れない見込み（4.3 の経路）— **Unknown**（R1） |
| 5.1〜5.5 範囲 | — | 方針 1 は `state.rs` とテスト、方針 2 はテストだけで収まる。`actor.rs` へのテストの `#[path]` の追加も要らない（既存のテストのファイルへ足す） |

## 4. 実装の選択肢

### 選択肢 P2: 方針 2（今の振る舞いを固定する）

- 製品のコード: 0 行。
- テスト: `actor_stage_close_tests.rs` に「`on_face1`（知らせで面 1・2150 まで進めた）→ 最初の `\b[1]` at 2190 → 停止の記録 2 行（`periodic`・`always`、理由は面の切り替え）・`runonce` が 2190 で鳴る・`periodic` の起点 2190」を足す。要件 1.1・1.2 の欠けを 1〜2 本。
- §8: 「`\b[番号]` を受けていないスコープの、知らせの面と同じ番号の最初の `\b[番号]`」＝新しく見せた扱い。根拠は「台本が明示した」＋SSP には同じ場面が無い。
- 長所: 既定の動作を変えない（brief の制約）。リスク最小。
- 短所: 「同じ番号の指し直し（7.2）は構え直さない・知らせの同じ番号（4.2）も構え直さない、のに最初の `\b[n]` だけ構え直す」という非対称を決まりとして残す。将来バルーンに SERIKO の 3 語が入ったとき、`\b[0]` を頭に書くゴーストで起動後の最初の 1 回だけ鳴り直す。

### 選択肢 P1-A: 方針 1 を `apply_balloon` の中で決める（推奨候補）

- 変更: `state.rs` の `apply_balloon` の `Show(id)` の腕で、「同じか」を `self.balloon.get(scope) == Some(&Shown(id))` から `self.balloon_face(scope) == Some(id)` へ替え、同じなら `self.balloon.insert(scope, Shown(id))`（`Explicit` にするため・抽選の対象を方針 2 と同じにするため）をして `Unchanged` を返す。`pattern_states` は消さない。公開の doc コメント（`apply_balloon` の箇条）を合わせて直す。
- `balloon_face` は `Hidden` で `None` を返すので、`\b[-1]` の後の `\b[n]` は今どおり `Changed`。`Hide` の腕は触らない（要件 1.3）。
- actor の経路は変えない: `Unchanged` なので `on_surface_shown` だけを通り、指し直し（要件 1.4）と同じ結果（`caught` か止めた `always` の始め直し）になる。一番上と部品が同じ判定に従う（要件 2.6）。
- テスト: `state_stage_tests.rs`（知らせの面 3 → `Show(3)` が `Unchanged`・欄が残る・続く `note_stage` が `Explicit`）、`actor_stage_close_tests.rs`（場面の絵・停止の記録 0 行・続く知らせで構え直さない）。
- 規模: 製品のコード 5 行前後＋doc。長所: 判定が 1 か所・`actor.rs`（925 行）に触れない。短所: `apply_balloon` が `balloon_windows` を読むようになり、「`apply_balloon` は `self.balloon` だけで決める」という今の doc の前提が変わる。

### 選択肢 P1-B: 方針 1 を actor 側で決める

- `actor.rs` の `\b` の経路で `states.surface_of(scope, Balloon) == Some(id)` を見て、同じなら状態だけ記録する別の口（新しい `ScopeStates` の関数か `ApplyOutcome` の新しい区分）を呼ぶ。
- 短所: `actor.rs` に手が入る（要件 5.1 は兄弟の新しいファイルへ置けと言うが、呼び出しの分岐は `actor.rs` に残る）。状態の口が 2 本になり、`apply_balloon` の「変わったか」の判定が 2 か所に割れる。P1-A に対する利点は見当たらない。

### 選択肢 X（採らない候補として記録）: 知らせの面を `self.balloon` へ写す

- `note_stage` の `First` で `self.balloon` に `Shown(face)` を入れる形。最初の `\b[n]` が指し直しになるが、そのスコープが `Explicit` 扱いになり、完了 spec の要件 4.1〜4.4（知らせの面の変化を切り替えとして扱う）が効かなくなる。範囲外（Out of Boundary の D8 を変える）なので不可。

## 5. 規模とリスク

- **規模: S**（1〜2 日）。方針 2 はテスト 2〜3 本と §8 の 1 行。方針 1 はそれに `state.rs` の数行と doc。
- **リスク: 低**。既存の型（`ScopeState`・`ApplyOutcome`）と経路をそのまま使い、触る判定は 1 か所。本番のバルーンには 3 語が無いので、どちらの方針でも今のゴーストの見た目は変わらない見込み。残るリスクは R3（crate の外のテストの件数の期待）だけ。

## 6. 設計の段への申し送り

### 6.1 決め（要件の討議の議題になるもの）

1. **方針 1 か 2 か**。判断の材料:
   - 本番のバルーンの表には 3 語が無く、今のゴーストで見える差は「同じ面の `ShowBalloon` 1 件（表示層ではコマ送り扱い）」程度。つまりどちらを選んでも今の見た目は変わらず、決めは「将来バルーンに 3 語が入ったとき・seriko の決まりとしての一貫性」の問題。
   - 方針 1 は「知らせの同じ番号（完了 4.2）」「指し直し（完了 7.2）」と揃い、非対称が消える。方針 2 は「台本が明示した」を重んじるが、`\b[0]` を台本の頭に書くゴーストでは起動後の最初の 1 回だけ鳴り直す、という利用者から見て説明しにくい振る舞いを決まりにする。
   - brief の制約は「既定の動作を変える案は推奨にしない（変えるなら裁定で）」。ここで言う「既定の動作」は areka の挙動の既定であり、本番の見た目は変わらない、という事実を添えて裁定を仰ぐのがよい。
2. **SSP を測るか**（仮定 C）。ukadoc にバルーンの SERIKO は無く、SSP に同じ場面は存在しない見込み。測るなら別の問い（SSP がバルーンの面の動く絵を動かすか・同じ番号の `\b` で動く絵が頭へ戻るか）になり、本 spec の要件（3 語の構え直し）の材料にはなりにくい。測らないなら §8 の根拠に「SSP にはバルーンの SERIKO が無く同じ場面が無い」と書く（要件 4.3）。
3. **仮定 B（窓が閉じている知らせでも番号だけで比べる）の確認**。P1-A は `balloon_face` を使うので自然に番号だけで比べる。既存の `actor_event_time_tests::window_notice_uses_the_time_it_carries` は「閉じた知らせ（面 0）→ `\b[0]` → 開いた知らせ」をちょうど踏むので、方針 1 で期待値が動かないことを設計で確かめる（動けば要件 3.6 の「場面のテストだけ」に当たるかの判断が要る）。
4. **場面の言い換えを要件・§8 に書くか**。知らせの面は実際上いつも 0 なので、「最初の数値の `\b` が `\b[0]` のとき」と具体例で書くと作者に伝わりやすい。ただし知らせの面が 0 であることは表示層の今の作りに依るので、要件は「知らせの面と同じ番号」の形のまま、§8 の根拠の欄で例として触れる程度が無難。
5. **方針 1 の `Show(n)` の記録**。`Unchanged` を返しつつ `self.balloon` に `Shown(n)` を入れる（要件 2.3 と 3.5 のため）。要件の文言には「状態として `\b[番号]` を受けたスコープになる」が既に 2.3 で書かれているので、要件の変更は不要の見込み。

### 6.2 調べること（Research Needed）

- **R1**: SSP がバルーンの面の動く絵を動かすか（§8 の【上書き】行の前提の確認）。本 spec の要件には直接要らない。測るなら要件の討議の進行役が決める（本分析では SSP の MCP は呼んでいない）。
- **R2**: 方針 2 のままの本番で、余分な同じ面の `ShowBalloon` が、外から所有され見えていないバルーンに届いたとき（`presenter/hub.rs` の `show_or_hold`・回数つきの欄を外す `strip_finite_films`）に、見た目や回数つきの動く絵の始め直しへ影響しないか。方針 1 ならこの 1 件が出なくなる。
- **R3**: 方針 1 のとき、crate の外（`areka-runtime`・`areka`）のテストのうち、装着 → 面 0 の知らせ → 台本の最初の `\b[0]` を通り、`ShowBalloon`（表示層の `ShowSurface`）の件数を数えているものが無いか。確認した範囲（`spine_display_tests` の `\b[-1]\b[0]`・`spine_text_scale_tests`・`strict_judges_tests`）は `\b[-1]` が先に来るか件数を数えておらず影響しない見込みだが、網羅ではない。赤になれば要件 5.1（他の crate に触らない）と衝突するので、設計の段で `cargo test` の範囲を決めて確かめる。
- **R4**: 方針 1 のとき `on_surface_shown` が返す `caught`（`catch_up` の絵）が、場面の直後の指令として指し直しと同じになることをテストで固定するか（要件 2.1 の「出る表示の指令とコマも指し直しと同じ」）。`on_face1` の足場で `\b[1]` の指令と、`\b[1]` → `\b[1]`（指し直し）の指令を比べる形が取れる。

## 7. 設計の段の調べと決め（2026-12-04）

- 要件の討議の決め（方針 1・番号だけで比べる・SSP は測らない）を受けた。発見の種類は light（既存の仕組みの拡張・新しい依存なし・外部の調べ不要）。
- 参照したスキル・規則: `kiro-spec-design` の `design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`。CLAUDE.md の「## Comments」（コードとテストの名前に spec 名・要件の番号を書かない）。

### 7.1 申し送りの解決

- **(a) 判定の置き場所 → P1-A**（`apply_balloon` の `Show(id)` の腕で `balloon_face(scope) == Some(id)` と比べる）。P1-B は `actor.rs` に分岐が残り判定が 2 か所に割れるので採らない。X は D8 を変えるので採らない（§4 のとおり）。`balloon_face` は既に `surface_of`・`stage_slots`・`leaving` の物差しで、`apply_balloon` だけが違う物差しで比べていたのをそろえる形になる。
- **試し**: P1-A の 3 行を `state.rs` へ一時的に入れて `cargo test -p areka-seriko` を回した → 全部緑（761 本ほか）。変えた所は元に戻した（作業ツリーは要件の文書の直し以外きれい）。
- **(b) crate の外のテスト** → 衝突なし。`BalloonSurface` を seriko の actor へ流して指令を数える crate の外のテストは `areka-runtime/src/film_playback_e2e_tests.rs` の 2 本（`balloon_films_play_from_the_real_reader_to_the_composer`・`close_then_show_race_keeps_order_through_the_bridge`）で、どちらも知らせより前に最初の `\b` を送る（要件 1.1 の経路）。`receivers_follow_place_tests.rs` は名前形、`crates/areka` の `spine_display_tests`・`spine_text_scale_tests` は `\b[-1]` が先、両方の `strict_judges_tests` は seriko を通らない、`check_script*` は静的な検査。grep（`\b[`・`\b0` の字面・`BalloonSurface`・`ShowBalloon`）で `crates/` を見た範囲。crate の外のテストは走らせていない。
- **(c) 場面の直後の指令を指し直しと同じと固定するか → 固定する**。要件 2.1 が「出る表示の指令とコマも指し直しと同じ」を求めるので議題ではない。指し直しは `catch_up`（その時刻までの `refresh`）の絵だけを出すので、「`\b[n]` の代わりに同じ時刻の刻みを流した双子の回」と欄を比べる形で固定する（設計の A1）。
- **(d) `actor_event_time_tests::window_notice_uses_the_time_it_carries`** → 期待値は動かない（上の試しで緑）。この場面は閉じた知らせ（面 0）→ `\b[0]` で、P1-A では `\b[0]` が `Unchanged` になり、続く開いた知らせは `Explicit` になる。期待値（`always` の 102 が刻み 1128〜1208＝開いた知らせの時刻 1020 が起点）は今の経路と同じで、試しの緑で確かめた（中の道筋は読みでの推定）。
- **R2（表示の層への影響）**: 場面で出なくなるのは同じ面の空 pattern の `ShowBalloon` 1 件だけ。`\b` を受けていないスコープの表示の層の面は seriko の指令と差し替え（`Rebased`・今の面か 0）でしか変わらず、知らせの面と表示の層の面はずれないので、省いても面がずれたまま残る場面は無い（コードを読んでの判断・実機では見ていない）。

### 7.2 合成（synthesis）

- **一般化**: 「今の面」の物差し（`balloon_face`）が既にあり、`apply_balloon` をそれへそろえるだけで場面・指し直し・`\b[-1]` の後の扱いが 1 つの決まり（今の面と同じ番号なら構え直さない）にまとまる。新しい口は作らない。
- **作るか採るか**: 外の仕組みの出番は無い。既存の `ApplyOutcome` の 2 値で actor の道が分かれる作りをそのまま使う。
- **削り**: `ApplyOutcome` の新しい区分・actor 側の分岐・兄弟の新しいファイルはどれも要らない。`actor.rs` は触らない。要件 1.6 の専用の actor のテストは、状態がスコープの鍵で分かれることを状態の層のテスト（S2）で見れば足りる。

### 7.3 その他

- `requirements.md` の 7 か所で `\b` が後退の制御文字（0x08）に化けていた（要件の討議の書き込みで逃がしが解かれたもの）。バイトで `\b` の 2 文字へ戻した。意味は変えていない。
- §8 の行の置き場所は「`\b[番号]` を受けていないスコープで、窓の知らせのバルーンの面の番号が替わったとき」の行の直後とした（同じウェーブの他の spec が表の末尾へ足す行と位置が重ならないため）。
