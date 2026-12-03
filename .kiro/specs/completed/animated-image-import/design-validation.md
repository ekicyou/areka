# 設計の検証（2 回目）: animated-image-import

- 対象: `.kiro/specs/animated-image-import/design.md`（975 行・大きく改めた版）・`requirements.md`（3.6〜3.11・5.6〜5.7 を振り直した版）・`research.md`・steering（`product.md`・`tech.md`・`structure.md`）・1 回目の報告。
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 良い点 → GO／NO-GO）。対話なし。
- コードとの突き合わせ（Grep と Read）: seriko の `parts.rs`（`write_always`・`write`・`retain_cells`・`rebuild`・`drop_transient_where`・`drop_unseen_transient`・`close`・`drop_hidden`・`moving_visible`）、`parts_calls.rs` の `place`、`parts_refresh.rs` の `refresh`、`timeline.rs` の `always_at`・`always_visible`・`stop_frame`、`calls.rs` の `next_due`、`table.rs` の周期の判定と `check_calls` の位置、`table_calls.rs` の腕、`state.rs` の `drop_residual_frames`。compose の `world.rs`（`build_with` と `bind_atlas` の順）、`bind_steps.rs`、`nesting.rs`（`SurfaceParts`・`visible_parts`・`visible_films`）、`pattern.rs`。emo-present の `presenter/timing.rs`。

## 設計の検証のまとめ

2 回目の設計は、1 回目の指摘 2 件をどちらも正しく入れています（周期の判定を展開の後へ移すこと、`is_stop_frame` を `stop_frame` と `next_due` で共有すること、`check_calls` の `Import` の腕を `_ if is_bind(a)` より前に置くこと）。新しく足した「着せ替えの中の `import` を取り込んだ絵の子にして部品の時計で回す」形も、今のコードの道にそのまま乗ります。名前を挙げた関数はどれも実在し、子の `Always` の時計は動く絵の子と同じ `place` → `write_always` を通ります。ただ、一番上の欄に「取り込んだ絵のコマ」を置くと、`state.rs` の着せ替えを外したときの後始末がそのコマを見落とします。そうなると、外した着せ替えの絵が残り続けます。設計の文を数行足せば閉じられるので、判定は **GO**（下の 1 件を設計に入れてからタスクを生成する）です。

## 改めた所の突き合わせ（どれも合っていた）

- **子の `Always` は動く絵の子と同じ道を通る**: `parts_calls.rs` 142 行の `place` は `LoopTrigger::Always` なら時計の経過で `write_always` を呼び、`PartKey` の種類を見ません。`write_always`（`parts.rs` 225 行）の「何も出さない」の腕は `PartKey::Surface` のときだけ欄に書くので、子では何もしません。子の 1 周目の冒頭の待ちの間は、`always_at` が `AlwaysView::Nothing` を返します（`current_frame_index` が `None` で、周は 0）。経過 0 の答えも `Nothing` なので、`now == rest` の腕で欄に載りません。2 周目からの冒頭の待ちでは最後のコマが残ります（`lap > 0` で `last`）。設計の「1 周目は描かず、2 周目からは前の周の最後のコマ」と合っています。
- **捨てる道は全部実在する**: `drop_transient_where`（186 行）・`drop_unseen_transient`（283 行）・`close`（304 行）・`drop_hidden`（764 行）・`parts_refresh.rs` の `refresh`（194 行で `drop_unseen_transient`）が在ります。`close` と `drop_hidden` は `|_| true` で `drop_transient_where` を通るので、子の時計を捨てる口は 1 つに集まります。今の `drop_transient_where` は `laps: Some` か `is_word()` でなければ残す（216 行の `else { return true }`）ので、`PartKey::Import` をこの判定より前で捨てる形にする必要があります。設計の「回数や引き金に依らず含め」はこの点を言い当てています。
- **`BindSteps` は束縛より前に作られる**: `world.rs` の `build_with` は 140 行で `BindSteps::build` を呼び、`bind_atlas`（254 行）はその後です。したがって「段には焼けたかを持たせず、`ImportTable` を後で引く」という設計の判断は正しいです。`NestTable` は `world.nest_table()` が呼ばれるたびに作り直され、seriko の表（`assets.rs` 430 行）は束縛の後に組まれます。そのため `bind_imports` の列が `ImportTable::child` を引けるのも確かです。
- **止めるコマの読みと腕の順**: 負の番号で止める読みは `timeline.rs` 163 行と `calls.rs` 187 行の 2 か所だけで、設計の `is_stop_frame` で両方とも閉じます。`table_calls.rs` 163 行の `_ if is_bind(a)` も実在し、`Import` の腕をその前に置く契約が書かれています。
- **1 フレーム遅らせない**: `refresh` は出来事の時刻 `at` で `always_start` を呼び、`now` の絵を置きます。そのため、着せ替えが見えた出来事のフレームのうちに子の時計が生まれます。欄が空の間は合成が `child_rest` を描き、seriko は経過 0 と同じ答えを載せません。両者の規則がずれないことは、設計が突き合わせのテストで固定するとしています。
- **行数**: `parts.rs` 847 行に足すのは、腕と分岐の 30〜40 行の見込み（`Label`・`write`・`retain_cells`・`rebuild`・`drop_*` の判定・`moving_visible`・作業用の列）なので、1,000 行に届きません。`table.rs` 969 行は先にテストを移す（573 行から）ので余裕ができます。`plan.rs` 882 行に足すのは腕といくつかの行だけです。
- **要件との対応**: 1.1〜1.6・2.1〜2.5・3.1〜3.11・4.1〜4.6・5.1〜5.7・6.1〜6.6・7.1〜7.3・8.1〜8.4 の全部が、表にちょうど 1 回ずつ載っています。

## 重大な指摘

### 🔴 重大な指摘 1: 着せ替えを外したときの後始末（`state.rs` の `drop_residual_frames`）が「取り込んだ絵のコマ」を見落とし、外した着せ替えの絵が残る

- **何が問題か**: `crates/areka-seriko/src/state.rs` 538〜555 行の `drop_residual_frames` は、着せ替えの集合から外れた animation の一番上の欄を、`pattern.get(id).is_none()` なら飛ばし、そうでなければ `pattern.remove(id)` で外します。設計（ImportCell）では `get()` は今のまま「サーフェスを指すコマ」だけを返し、`Slot::Import` は返しません。そのため、呼ばれて再生した純 `bind` が `import` の行で終わり（`-1` 無し・`FinishedResidual`）、一番上の欄に `Cell::Imported` を残した後で `\![bind,…,0]` で外すと、その欄は外されません。合成は純 `bind` のコマを有効かどうかに依らず描きます（`nesting.rs` 299 行の「純 `bind` のコマは無効でも数える」と同じ規則）。純 `bind` は `Gate::Trigger` なので、時計を消す道もありません。この `state.rs` は設計のファイル一覧に載っていません。
- **どう効くか**: 外した着せ替えの取り込んだ絵が、面が替わるまで描かれ続けます。`holds` が真のままなので、その着せ替えを着け直しても子は見えません。要件 3.6（見えなくなったら描かない）と 3.8（終わった後の絵を `import` でない pattern定義と同じ規則で扱う）に反し、しかも記録も出ません。`import` を含まない着せ替えは今のまま正しく動くので、今のテストでは見つかりません。
- **どう直すか**: `drop_residual_frames` の判定を `pattern.holds(None, id)`（サーフェスを指すコマか取り込んだ絵のコマ）に替えると設計に書き、`crates/areka-seriko/src/state.rs` をファイル一覧と FrameWriter（または ImportCell）の契約に足します。`remove(id)` は欄を番号で外すので、`Slot::Import` も外れます。あわせて、一番上の欄を `get()`・`iter()` で読んでいる所を設計の中で数え直して挙げてください。今の呼び手は `state.rs` 546 行、`nesting.rs` 275・302 行、`plan.rs` 534・610 行、`bind_steps.rs` 149 行、emo-present の `timing.rs` 289〜291 行で、このうち `state.rs` 以外は設計が `holds`・`drawn_ids`・`Level::cell`・`cells()` に替えると書いています。テストに「呼ばれた純 `bind` が `import` で終わった後、着せ替えから外すと欄が外れ、着け直すと子が見えた時刻から回る」を 1 本足します。
- **要件との対応**: 3.6・3.8・8.1
- **根拠**: design.md「ImportCell」（`iter()`・`get()` は今のまま、`holds` の項）、「File Structure Plan」（seriko の一覧に `state.rs` が無い）、「FrameWriter」。コードは `crates/areka-seriko/src/state.rs` 538〜555 行、`crates/areka-emo-compose/src/nesting.rs` 299〜314 行。

## 設計の良い点

1. **時刻の持ち主を重ねごとに 1 つに決めた**: 番号の順に進む再生では `import` の行をコマの列へ広げて animation の時計に任せ、止まった重ねの中でだけ子に部品の時計を持たせます。どちらの列も `row_frames` の 1 本から作るので、2 つ目の時計の正本を作りません。子の仕組み（`PartClocks`・`Gate::Always`・`rebuild`・`place`／`write_always`・`BlitOp`）は動く絵の子のものをそのまま使い、違いは鍵の種類と「見えなくなったら捨てる」の 1 点だけに置いています。コードで確かめると、`place` と `write_always` は子の鍵の種類を見ず、捨てる口も `drop_transient_where` の 1 つに集まっています。足すのは腕と判定の数行で済む、という見立ては正しいです。
2. **合成と seriko が同じ条件を読む**: 着せ替えの手順を積むか（`push_direct`・`expands`）、子が見えるか（`visible_imports`）、静的な手順の先を部品に数えるか（`visible_parts` の ②）を、全部同じ `holds` で読む形にしています。描かれない子の時計が回る、または描く子に時計が無い、という食い違いを構造で防ぎ、同じ検体での突き合わせのテストも決めています。

## その他（重大ではない・タスクで拾えばよい）

- 周期 0 の判定を `check_calls` の後へ移すと、`import` を含まない animation でも、待ちの合計が 0 で採らない `always` の 8 語の誤りが、新しく `check_calls` の `warn!` に出ます（今は先に落ちるので出ない）。画素は変わりませんが、記録の行が増えます。移した後も、採らない animation を `check_calls` から外す（判定を先にして印を付ける、など）とタスクに書いておくと、今の記録が保てます。
- ImportChildClock の Requirements の欄（836 行）には 5.6 がありません（Components の表の 409 行には在ります）。どちらかにそろえてください。
- `research.md` 313 行は「要件への 1 文の追記を残る問いにした」のままですが、要件 5.6 で閉じています（research.md は今回直さない約束なので、タスクの段で気に留める程度）。
- `drop_transient_where` に `PartKey::Import` の判定を足すときは、今の `laps`／`is_word()` の分岐より前に置き、捨てた記録の文言（設計の「着せ替えの取り込んだ絵の時計を捨てた」）を別の腕で出してください。後ろに置くと、216 行の `else { return true }` で残ってしまいます。

## 最終の判定

- **判定: GO**
- **理由**: 層の分け方・依存の向き・GPU の描く道・記録の場所・決まったこと（待ち 0 のコマは飛ばす／根拠は正典とあるべき姿）と食い違う所はありません。1 回目の 2 件も入っています。残る 1 件は一番上の欄を読む呼び手 1 か所の漏れで、設計の文を数行足せば閉じられ、形を組み直す必要はありません。
- **次の手順**: 指摘 1 を設計に入れます（`state.rs` をファイル一覧と契約に足し、一番上の欄を `get()`・`iter()` で読む呼び手を数え直して挙げ、テストを 1 本足す）。そのあとで `/kiro-spec-tasks animated-image-import` を回します。
