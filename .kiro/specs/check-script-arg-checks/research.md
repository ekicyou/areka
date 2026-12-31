# ギャップ分析: check-script-arg-checks

> 2026-12-23・main `4a5ba9d` に対する静的な読み取り。この環境（Linux）では Windows 向けのクレートをビルドしていないので、テストは 1 本も走らせていない。要件は未承認（`spec.json` の `approvals.requirements.approved` = false）のまま分析した。

## 1. 分析の要約

- 引数の判定のうち、受け口の中に埋まっているのは `\![change,ghost]`・`\![change,shell|balloon]`・`\![open,readme,…]`・`\![execute,install]` の「後ろの余り」の 4 か所である。ほかは純粋な関数が既に在る。
- 検出点を 4 個足し（断り・置き換え・一部を読まない・未対応）、`StrictJudges` に引数を渡す口を足せば、`check_script` と strict の再生の両方に同じ答えが入る。再生の側の差し込み先は `compile.rs` の 3 つの腕で、受け口には触らない。
- `ArekaStrictJudges` は `areka-runtime` に在り、`script_request`・`parse_update_command`（本体）と `classify`（`areka-session`）を呼べない。3 つとも中身は下のクレートの物しか使わないので、下へ移せる。上から渡す形も作れる。
- 今の関数の答えをそのまま使うと要件に合わない所が 2 つある。`\f[height,-N]`（既定の 12px で判定している）と、`\![updateother,--plugin=P]`（断りの理由に `--plugin=` が残らない）である。
- 件 2 の競り合いは、コードの上で確かに起きうる。`Answer` がゴーストの名前を持つので、届いた時刻でなく中身で分けられる。
- `look.rs` は 983 行で、上限の 1,000 行まで 17 行しか無い。

規模は **M**、リスクは **中**（理由は 9 節）。

## 2. 今の作り

### 2.1 検出の流れ

| 段 | `check_script` | strict の再生 |
|---|---|---|
| 走査 | `diagnose`（`crates/areka/src/mcp/check_script_judge.rs`） | `compile_strict`（`crates/areka-sakura/src/compile.rs`） |
| `\!`・`\j`・`\+`・`\_+` | `GenericCommand` の腕: `command_handled` → `strict::command_point` | `Tracer::command`（`compile.rs:124`）: 同じ 2 つ |
| `\f` | `Font` の腕: `judges.font(args)` | `Font` の腕（`compile.rs:355`）: 同じ |
| `\_l` | 「診るものの無い命令」の腕（`check_script_judge.rs:104`） | `Cursor` の腕（`compile.rs:280`）。控えを取らない |
| 記録 | `Out::push_point` | `Tracer::find` → `StrictTap` が合図の順番で記録 |

- 引数の誤りは、受け口ではなく台本を解釈する段（`compile_strict`）で控えられる。判定は talk スレッドで行われ、受け口の記録には影響しない。要件 5.1 を守りやすい作りである。
- 窓の無いゴーストでも `compile_strict` は同じに通るので、要件 4.5 は追加の作業なしで満たせる。
- `command_point` は `Option` を 1 つ返す。1 つのタグに 2 件以上付ける（要件 1.6）には、複数の点を返す道が要る。`Tracer::find` と `push_point` は同じ命令に何度呼んでもよい作りなので、受ける側は変えなくてよい（アンカーが既に 2 件付ける）。
- 本番で判定を作る所は 2 つある。strict は `areka-session/src/runtime_boot.rs:190` の `strict_judges::production()`、`check_script` は `mcp/check_script.rs:63` の `ArekaStrictJudges::canonical()` である。

### 2.2 検出点を足すか、trait を変えるか

- **検出点は足せる。** `DetectionPoint` の点 1 つが種類 1 つ・文面 1 つに対応するので、要件 1.2〜1.5 の 4 つの組に点を 1 つずつ足す形が合う（16 → 20 個）。「置き換え」は文面が `MSG_DEFAULTED` と同じだが、⑺ の表は「点」の欄で行を分けるので、別の点にしても支障は無い。タグごとに点を分けると 20 個ほど増える。
- **trait は口を足す必要がある。** `command_handled(name, first)` は後ろの引数を受け取らず、`\_l` の口は無い。`font` は今の形（`Option<DetectionPoint>`）のままで「断り」を返せる。
- 実装は 8 つ在る。本番は `ArekaStrictJudges` だけで、残り 7 つはテストの偽物（`areka-runtime` の `ThreadJudges`、`areka-sakura` の `Accepting`・`Judges`・`FakeJudges`・`AllWrong`、`areka-ghost` の `Judges`・`NoJudges`）である。
  - 既定の実装なしで足すと、7 つの偽物に 1 行ずつ足す。書き忘れはコンパイルで分かる。
  - 既定の実装（空を返す）つきで足すと、偽物は触らずに済む。本番の実装が抜けても無言で 0 件になる。

### 2.3 ⑶・⑺ の表とテストの結び付き

| テスト | 固定していること | 本 spec での変更 |
|---|---|---|
| `crates/areka/src/runtime_tests/strict_judges_tests.rs` `diagnostic_rows_replay_as_the_document_says` | 種類の表 11 行（240 行目）・⑶ 17 行（297 行目）。行の番号から「場合」を引く対応（242 行目の `case_of`）。「出る台本」はどれも記録がちょうど 1 件 | 件数 2 つと `case_of` |
| 同 `detection_point_table_matches_the_enumeration` | ⑺ の点の名前の集まりが `DetectionPoint::ALL` と同じ。赤・緑の台本は 1 つずつ | 文書に行を足せば、テストの字面は変えずに通る |
| 同 `records_match_check_script_diagnostics` | 混ぜた台本で両方が同じ順 | 引数の誤りを混ぜた台本を足す（要件 7.5） |
| `crates/areka-sakura/src/strict_tests.rs` | 16 個の点の名前・種類・文面の表と、`ALL.len() == 16` | 20 個へ |
| `check_script_judge_tests.rs` `row13_unknown_or_missing_font_key`（249 行目） | `\f[bold,abc]` が 0 件 | 期待が変わる |
| `crates/areka-emo-text/src/look_font_tag_tests.rs` `classify_font_tag_tells_ignored_unknown_key_or_nothing` | `bold,abc`・`height,0`・`name` が `None` | `classify_font_tag` を変えるなら期待が変わる（要件 7.7 の「`\f` の値の誤りを診ないと確かめている箇所」に当たる） |

- ⑶ の表のセルは `|` で割って読まれる（`table`）。例の台本と欄に `|` を書けない。
- 1 行は種類 1 つ・文面 1 つなので、要件 2 の表の 11 行は「タグ × 文面」に分かれる。数えると 21 行になり、⑶ は 38 行になる。文面ごとに 4 行へまとめて例を並べる形もある（議題 5）。

## 3. タグごとの判定

「足りないもの」が空の行は、今の答えを写すだけでよい。

| # | タグ | 今の関数と置き場（公開の範囲） | 誤りの見分け | 足りないもの・注意 |
|---|---|---|---|---|
| 1 | `move`・`moveasync` | `parse_move_command`（`areka-runtime`・`pub`）。`notes: Vec<MoveNote>` | 置き換え: `UnparsableAxis`・`UnknownRefWord`・`Timed(UnparsableDuration / UnreadableEasing / UnknownEase)`。一部を読まない: `MalformedArg`・`UnknownKey`・`UnknownOption`・`DuplicateKey` | `Timed(EaseOverridden)`（`--ease` と `--easing` の両方）が要件の表に無い。`OtherGhostBase` は解く段が残すので、読みの段では出ない |
| 2 | `set,zorder` | `parse_zorder_tokens`（`areka-placement`・`pub`）。`Err(ZOrderReject)` | 断りはどれも `Err` | `CrossGroupRedesignation` は台帳の側だけが返すので、読みの段では出ない |
| 3 | `bind`・`bind-noevent` | `parse_bind_directive`（`areka-seriko`・`pub(crate)`）。`Malformed` | 断りは `Malformed` 1 つ | `areka-seriko` に公開の口が要る |
| 4 | `\f` | `classify_font_tag` → `apply_font_tag`（`areka-emo-text`・`pub`） | `FontTagFailure::BadValue` を `None` にしている（`look.rs:573`） | `height` の相対・百分率が見た目の状態に依る（3.1） |
| 5 | `\_l` | `parse_cursor_coord`・`resolve_cursor_axis`（`areka-emo-text`・`pub`） | 置き換え: `Unparsable`・`CenterAxisMismatch`。`NonFinite` は状態に依る | 仮の基点で呼び、`NonFinite` を捨てれば字面だけで決まる |
| 6 | 更新の 3 つ | `parse_update_command`（本体・`pub(crate)`）。`Refusal` と `ignored` | `Option { found }`・`UnknownTarget { found }` の語で「断り」と「未対応」を分けられる | `NoTargets` が理由の語を持たない（3.2）。`ignored` は正典の語と知らない語が混ざった列 |
| 7 | `execute,install` | `script_request`（本体・`pub(crate)`）。`ScriptRefusal` | 断り 5 通り。`UnsupportedKind { found }` の語で「未対応」と知らない種別を分けられる | 後ろの余りは受け口が数える（`install_cue.rs:120`） |
| 8 | `change,ghost` | `ChangeCueSink::emit` の中（`areka-runtime`） | — | 取り出しが要る |
| 9 | `change,shell`・`change,balloon` | `SwitchCueSink::emit` の中（同） | — | 取り出しが要る |
| 10 | `open,file` ほか・`\j` | `classify`（`areka-session`・`pub(crate)`）。`Rejection` | `UnsupportedStore(種類)` の語で `headline`・`plugin` と知らない種類を分けられる | `open,readme` の引数だけは受け口の中（`readme_cue.rs:122`） |
| 11 | `set,windowstate` | `parse_window_state`（`areka-runtime`・private） | `Unrecognized { value }` の語で `minimize` を分けられる。`extra` が余り | 可視性を上げる |

「断り」と「未対応」を分ける語の一覧（`minimize`・`feed` ほか・`headline`／`plugin`・`checkonly` ほか）は、今のコードのどの関数も答えとして持たない（更新オプションの `is_update_option` だけが在る）。受けるか断るかは受け口の関数の答えで決め、断られた語が正典に在るかだけを新しい表で引く形になる。要件 2.2（検査だけの判定を持たない）には反しない。

### 3.1 `\f[height,…]` が状態に依る

`classify_font_tag`（`look.rs:562`）は既定の見た目（`UKADOC_DEFAULT_FONT_HEIGHT` = 12.0）に当てる。相対は `current.height + delta`（`look.rs:904`）なので、`BadValue` をそのまま「断り」にすると次のずれが出る。

| 台本 | 既定の 12px で | 要件 3.2 の答え |
|---|---|---|
| `\f[height,-5]` | 7px で通る | 0 件（合う） |
| `\f[height,-20]` | `BadValue` | 0 件（**合わない**。その時の大きさが 30px なら効く） |
| `\f[height,0]`・`\f[height,0%]`・`\f[height,-10%]` | `BadValue` | 1 件（合う。既定の大きさは正なので、どの大きさでも 0 以下） |
| `\f[height,abc]`・`\f[height,inf]` | `BadValue` | 1 件（合う） |

直し方の候補:

- `HeightSpec` を見て、有限の相対値だけを「状態に依る」と分ける。
- 十分に大きい見た目にも当て、両方で断られたときだけ「断り」とする。新しい読みを足さずに `apply_font_tag` の答えだけで済む。百分率のあふれ（`3e38%`）は既定の大きさに依るので、どちらでも扱いを決める。

`look.rs` は 983 行なので、分類（`FontClass`・`classify_font_tag`）を兄弟のファイルへ移す案が安全である。

### 3.2 `\![updateother,--plugin=P]` の理由が残らない

`parse_other` は知らない `--…` を `ignored` に集めるが、`--shell=`／`--balloon=` が 1 つも無いと `Err(Refusal::NoTargets)`（`update_cue.rs:200`）を返し、`ignored` を捨てる。要件 1.5 と表の 6 行目では、正典の `--plugin=P` だけの台本は「未対応」、引数なしと `--foo=B` だけの台本は「断り」になる。関数の答えだけでは分けられない。

- `NoTargets` に欄を足すと、受け口の記録 `refusal = ?refusal`（`update_cue.rs:92`）の字面が変わり、要件 5.1 に反する。テスト `refusal_kinds` の期待も変わる。
- 断りの種類は関数の答えで決め、`NoTargets` のときだけ元の引数を語の表で引けば、記録は変わらない。
- 一部だけ正典の語が混ざる `\![updateother,--plugin=P,--foo=B]` は、断り・未対応のどちらに寄せるかも決める。

### 3.3 要件の表の例の照合

表の「誤り」の例と「出ない台本」の例は、上の 2 か所の扱いを決めれば、どれも今の関数の答えから表どおりに分けられる。読んで確かめた注意は次のとおり。

- `C:/a.nar` が絶対パスになるのは Windows だけである（`judge.rs:274` の `Path::is_absolute`）。テストは Windows でだけ走る前提を保つ。
- `\![execute,install,url,U,]`（空の種別）は `UnsupportedKind { found: "" }` で断られる。「知らない種別」と同じ「断り」になる。
- `\![execute,install,url,,feed]` は種別を先に見るので「未対応」だけが返る。
- `\![set,windowstate,minimize,1]` は `Unrecognized` が余りを返さないので「未対応」1 件になる。
- `\![open,explorer,ghost]` は `ghost` という名前のフォルダとして受けられるので、0 件になる。
- `\![move,0,0,0,scren]`（基準の書き間違い）は、ほかのゴーストの名前として読まれる。要件 3.1 により 0 件になる。⑷ に書く価値がある。
- `\_l[1,2,3]` の 3 つ目は台本を読む段が落とす（`decode.rs:356`）。要件 2.3 により 0 件になる。
- `\_l[1e40,0]` は語彙の段で `Invalid` になるので「置き換え」になる。`\_l[3e38em,0]` は `NonFinite` なので 0 件になる。

正典（ukadoc）との照合では、更新オプション（`checkonly`・`testonly`・`recovery`）・`--plugin=`・`--headline=`・`--language=`・`platform`・種別 4 つ・`explorer` の `headline`／`plugin`・`minimize` がどれも在った。`\![change,balloon,…]` に `raise-event` は無いので、「一部を読まない」で合う。`\![open,readme,種類,名前]` の種類は 7 つに限られ、`\![open,readme,foo]` は正典に無い（議題 6）。

## 4. クレートの向きと置き場

依存の向きは `areka` → `areka-session` → `areka-runtime` → `areka-placement`・`areka-seriko`・`areka-emo-text` → `areka-sakura` である。構造の決まり（`structure.md` の Runtime Crate）は「runtime は本体を引かない」と定めている。

| 関数 | 中身が使う物 | 今の呼び手 |
|---|---|---|
| `classify`（`destination.rs` 246 行） | `areka_parsers` だけ | `readme_cue.rs`・`link_destinations`・`opener` の支え。型 `Destination`・`Target`・`Store` は `opener.rs` と `ReadmeRequest` も使う |
| `parse_update_command` | `TargetKind`・`RawUpdateRequest`・`CURRENT_ALL`（`update/mod.rs`。std だけの型） | `UpdateCueSink` だけ。型は本体の 29 ファイルに現れる |
| `script_request` | `std::path` だけ | `InstallCueSink`・`desk_pick_tests.rs` |

`areka-placement`・`areka-seriko`・`areka-emo-text` の関数は、`areka-runtime` から今の向きのまま呼べる。

## 5. 実装の進め方の案

### 案 A: 判定を `areka-runtime` へ下ろす

3 つの純粋な関数と型を `areka-runtime` へ移し、元の場所から `pub(crate) use` で再輸出する。`ArekaStrictJudges` が全部を直に呼ぶ。

- ✅ 判定を作る所が今と同じ `canonical()` 1 つで済む。strict と `check_script` が別の判定を持つ余地が無い。
- ✅ 再輸出するので、使う側とテストの字面は変わらない。受け口は動かないので、記録の出所（target）も変わらない。
- ✅ `areka-runtime` のテストだけで判定の全部を確かめられる。
- ❌ 更新・インストール・開く系の語が runtime に入る。受け口を持ち主の側に置く今の分け方と、関数の置き場が離れる。
- ❌ `pub(crate)` の型を `pub` に広げる。

### 案 B: 判定を上から渡す

> 今の形: `BodySystems` は無い。上の層へは知らせ `LayerNotice`・印・`ScriptCueSinks` への登録で伝える（`structure.md`）。

`ArekaStrictJudges` に、外の判定を持つ関数の組を渡す。本体が `BodySystems`（`cue_sinks` と同じ口の束）で `areka-session` へ渡し、`check_script` も同じ組を使う。

- ✅ 関数はどれも今の場所に残る。
- ❌ `runtime_boot_options`・`ghost_boot_options` は World を受け取らないので、引数を足すことになる。呼び手は本番 2 つと、`spine.rs` を含むテスト 3 つほど。
- ❌ 渡し忘れると、その分だけ無言で 0 件になる。`areka-runtime` と `areka-session` のテストは全部の判定を持てない。
- ❌ strict と `check_script` に同じ組を渡していることを、別のテストで固定する必要がある。

### 案 C: 組み合わせ

`script_request` と `classify`（std・`areka_parsers` だけに依る）は下ろし、型が広く使われる `parse_update_command` だけを、判定と型を分けて下ろすか、上から渡す。

- ✅ 移す型が少ない。
- ❌ 1 つだけ違う道が残り、案 B の渡し忘れの危険も残る。

**設計への推し**: 案 A。`mcp-strict-errors` が作った「判定の口は 1 つ」という形が保たれ、移す物の依存が小さい。`update` の型は再輸出で済むので、案 C で避けたい負担はほとんど無い。

どの案でも、新しい判定（引数 → 点の列）は `areka-runtime` の新しいファイル（例: `strict_args.rs`）に置くのがよい。`strict_judges.rs` は 49 行で、タグごとの写しを足しても収まるが、台帳の引きと引数の写しは役目が違う。

受け口からの取り出し（4 か所）は、「理由を値で返す関数」を受け口と同じファイルに置き、受け口がその値を今の文で記録する。`change_cue.rs`（125 行）・`switch_cue.rs`（124 行）は形がほぼ同じだが、記録の文と欄が違うので、判定だけを共有するか、別々に置くかは設計で決める。

## 6. 記録の固定の現状（要件 5）

| 受け口 | 固定済み | 固定していないもの |
|---|---|---|
| `change_cue` | 事象の名前・件数・WARN | 文・欄 `option` |
| `switch_cue` | 同上 | 文・欄 `selector`・`option` |
| `readme_cue` | 事象の名前・件数・水準・`[readme]` の接頭辞。`open_external_rejected` は欄 `reason` の値と `tag` の有無も | 文・`readme_cue_unsupported` の欄 `arguments` |
| `install_cue` | 事象の名前・件数・WARN | 文・欄 `ignored`・`refusal`・`found` |
| `update_cue` | 同上 | 文・欄 `refusal`・`ignored`・`name` |
| `move_cue` | 事象の名前・件数・水準 | 文・欄 `note` |
| `window_state_cue` | 水準・件数・欄 `value`・`extra` | 文 |
| `bind`（`actor_bind`） | ERROR 1 件・WARN 0 件 | 文・欄 |

要件 5.2 が先に固定するのは上の 3 つである。`install_cue` の余りの数え方も取り出すなら、同じ理由で `install_cue_extra_ignored` の文と欄を先に固定する対象に入る（議題 7）。`\![set,windowstate,…]` の余りの記録は `debug!` で、ほかの「一部を読まない」（`warn!`）と水準が違う。

## 7. 件 2: ときどき赤になるテスト

**競り合いの確認**: 当たる名前の呼び出しは、`dispatch` → `handle` → `start` → `reply_elsewhere` と進み、別のスレッド（`mcp-encode`）を起こして戻る。空の World では `answer` がその場で `Some(Step::Encode)` を返すので、`dispatch` が戻った時点でスレッドは動き出している。`dispatch_and_wait`（`check_script_tests.rs:86`）は直後に `try_outcome` で覗く（95 行目）。先に答えが届いていれば `at_once` に入り、`waited` は `None` になる。期待は `(None, Some(..))` なので赤になる。実際に落ちた 1 回の原因がこれかどうかは、記録が無いので確かめられない。コードから見つかる揺れの原因はこれだけである。

**分ける手掛かり**: `Answer` は `ghost` と `outcome` を持つ。`mcp/mod.rs` の `resolved!` は、解決に失敗すると名前を付けずに `NG:` を送り、成功したときだけ `for_ghost` で名前を付ける。`try_outcome` は名前を捨てるので、今の補助は中身で分けられない。

| 案 | 内容 | 良い点・悪い点 |
|---|---|---|
| ⓐ | 補助が `wait_answer` だけで `(名前, 答え)` を返す | 最も短い。`wait_answer` は届いている答えも拾う。「その場で断る」という時刻の確かめは無くなる |
| ⓑ | ⓐ に加え、断りの 2 本だけは `try_answer` で読む | 断りは別のスレッドを使わないので競り合わず、「その場で」の確かめが残る。補助が 2 つになる |
| ⓒ | `try_answer` の答えの名前が空かどうかで 2 つの枠へ振り分ける | 期待の形を変えずに済む。補助が少し長い |

3 つとも要件 8.1〜8.5 を満たせる。要件 8.4 は「その場で」を求めていないので、ⓐ でも足りる。

## 8. 要件と資産の対応

| 要件 | 使える資産 | 不足 |
|---|---|---|
| 1 | `DetectionPoint`・`push_point`・文面の定数 | 点 4 個・文面 2 つ・引数の口（Missing） |
| 2 | 3 節の関数 | 取り出し 4 か所・正典の語の表・`areka-seriko` の公開の口（Missing） |
| 3 | `CursorDegrade::NonFinite`・`ZOrderReject` の分け方 | `\f[height,-N]` の分け方（Constraint・3.1） |
| 4 | `compile_strict`・`StrictTap` | `Cursor` の腕の控え・同じタグに複数の点（Missing） |
| 5 | 受け口の兄弟のテスト | 文と欄の固定（Missing・6 節） |
| 6 | ⑶・⑷・⑺ の表と印 | ⑷ の一覧と受け手の表の照合（Missing） |
| 7.1・7.3〜7.6 | `check_script_judge_tests.rs`・`strict_judges_tests.rs` | 行と台本を足す |
| 7.2 | `consumer_ledger_agreement_tests.rs` の `reached`（13 の受け口を本物で組む） | `reached` は「要求が届いたか」だけを見る。`zorder` は受け口が中身を読まずに運ぶので、取り出しの段（`zorder_drain`）まで要る。`bind` は seriko、`\f`・`\_l` は文字の層が要る（Missing） |
| 8 | `Answer.ghost`・`wait_answer` | 補助の直しだけ |

**要件 6.3 の一覧**: 受け手の表は、台本に `\!` で書けない運搬名（`\f`・`\C`・`\p[n]`・`\v`・`\j`）と、引数を取らないもの（`\![*]`・`\![reloadsurface]`・`\![enter,nouserbreakmode]` など）も含む。「過不足なく」の数え方を決めないと、照合のテストを書けない。引数を診ない `\!` の候補は次のとおり。

- `set`: `scaling`・`alpha`・`balloonoffset`・`balloonalign`・`alignmenttodesktop`・`alignmentondesktop`・`sticky-window`・`balloontimeout`・`property`・`otherghosttalk`
- `reset`: `zorder`・`sticky-window`
- `open`: `configurationdialog`
- `execute`: `resetwindowpos`・`resetballoonpos`
- `reload`（5 つ）・`reloadsurface`・`call,ghost`・`get,property`・`text,reveal`
- `raise`・`notify`・`raiseother`・`notifyother`・`lock,balloonmove`・`unlock,balloonmove`・`enter`／`leave,nouserbreakmode`

### 行数

| ファイル | 今 | 見込み |
|---|---|---|
| `areka-emo-text/src/look.rs` | **983** | 17 行を超えて足せない。分類を別のファイルへ移すか、行を増やさない |
| `areka-emo-text/src/state.rs` | 797 | 触らない見込み |
| `areka-placement/src/zorder_group_ledger.rs` | 729 | 触らない |
| `areka-runtime/src/move_cue.rs` | 724 | 触らない |
| `areka-sakura/src/compile.rs` | 667 | 小さい追加だけ |
| `areka/src/mcp/check_script_judge_tests.rs` | 608 | 11 タグ分の行を足すと 1,000 に近づく。引数の分は兄弟のファイルへ分ける案がよい |
| `areka/src/install/judge_tests.rs` | 623 | 案 A でも再輸出なら触らない |
| `areka-seriko/src/bind.rs` | 594 | 公開の口だけ |
| `areka/src/runtime_tests/strict_judges_tests.rs` | 361 | 余裕あり |
| `areka-sakura/src/strict.rs`・`areka-runtime/src/strict_judges.rs` | 250・49 | 余裕あり |

上限は `crates/log-capture-kit/tests/file_length_guard_test.rs` が全体で見張る。

## 9. 規模とリスク

- **規模: M（3〜7 日）**。仕組みは在り、写し・取り出し・表・テストの量が主である。brief の見込み（11〜15 タスク）と合う。
- **リスク: 中**。新しい技術は無い。ただし、答えが食い違うと「検査だけが断る」誤りになるタグが 11 あり、クレートをまたぐ移動と、文書を読むテストの変更が重なる。
- 計算の量は、命令 1 つに引数の長さに比例する読みを 1 回足すだけで、要件 1.10 を満たす見込みである。`\f` は今も 1 件ごとに `LookLayers::default()` を作っている。

## 10. 設計で決めること

1. **判定の置き場**: 案 A・B・C のどれにするか（5 節。推しは A）。
2. **trait の口の形**: 引数の口を 1 つにまとめるか、`\!` 用と `\_l` 用に分けるか。既定の実装を付けるか（2.2。推しは「付けない」）。
3. **検出点の粒度**: 文面ごとに 4 個か、タグごとに分けるか（推しは 4 個）。
4. **`\f[height,…]` の分け方**: `HeightSpec` で分けるか、大きい見た目にも当てるか。`look.rs` から分類を移すか（3.1）。
5. **⑶ の行の分け方**: タグ × 文面の 21 行か、文面ごとの 4 行か。21 行なら `case_of` が行の番号に頼る形を、欄から引く形へ変えるか（2.3）。
6. **「未対応」の語の範囲**: `\![open,readme,…]` の知らない種類（`\![open,readme,foo]`）、知らない `--option=…`（`\![update,ghost,--option=zzz]`）、`\![update,ghost+platform]` を「未対応」にするか「断り」にするか。要件 1.5 は正典に在る書き方だけを「未対応」とし、表の 10 行目は引数付きの `readme` を全部「未対応」とする。
7. **先に固定する記録の範囲**: 要件 5.2 の 3 つに `install_cue_extra_ignored` を足すか（6 節）。
8. **`\![updateother,…]` の対象なし**: 正典の `--plugin=` だけ・知らない語との混在をどう返すか。引数を引き直す場所をどこに置くか（3.2）。
9. **`EaseOverridden` の種類**: 決定済み。`DuplicateKey` と同じ「一部を読まない」とし、要件 2 の表の 1 行目に足した。
10. **2 件以上のときの並び**: 要件 1.6 は「毎回同じ」とだけ定める。固定の順（例: 断り → 置き換え → 一部を読まない → 未対応）か、台本に現れた順か。
11. **⑷ の一覧の数え方**: 運搬名と引数を取らないものを外すか。受け手の表との照合をテストにするか（8 節）。
12. **要件 7.2 のテストの組み方**: `reached` を使い、`zorder`・`bind`・`\f`・`\_l` だけ別の足場にするか。
13. **件 2 の直し方**: ⓐ・ⓑ・ⓒ のどれにするか（7 節）。

**要件ディスカッションの決定（2026-12-23）**: 6 は ukadoc に在る語だけを「未対応」とする（要件 1.5・2.4）。7 は `install_cue_extra_ignored` も先に固定する（要件 5.2）。8 は全部が ukadoc の未対応の指定なら「未対応」、それ以外は「断り」（要件 2.4）。10 は「断り」「置き換え」「一部を読まない」「未対応」の順（要件 1.6）。11 は内部用の名前と引数を取らないタグを除く（要件 6.3。照合をテストにするかは設計で決める）。残る 1〜5・12・13 と、8 の引き直す場所は設計で決める。

## 11. 設計の段へ持ち越す調べもの（Research Needed）

- `\![updateother,--shell=]`（空の名前）は読みの段を通り、窓口の名前引きで外れる。字面だけで決まる誤りだが、受け口の判定は断らない。要件 2.2・3.1 により 0 件とする見込みだが、⑷ に書くかを決める。
- `\f[height,3e38%]` のように、既定の大きさしだいで有限にも無限にもなる百分率の扱い。
- MCP の道具の説明文（`crates/areka-mcp/src/tools/check_script.rs:16`）は `unreadable arguments` と既に書いている。引数の未対応・余りに触れるか、SSP の道具との差分の文書に写しが在るかを確かめる。
- `DetectionPoint` の数を書いている注記（`strict.rs` の「16 個すべて」、`strict_judges.rs`・`look.rs` の「値の誤りは診ない」）を、変えた後の作りに合わせる。

## 12. 文書の状態と次の手順

- 手順は `kiro-validate-gap` の枠組み（既存の作り → 要件との差 → 3 案 → 規模とリスク）に従った。外の依存は増えないので、調べたのは ukadoc の照合だけである。
- 次は要件ディスカッションで仮定 A1〜A7 と 10 節の 6・8・9・10 を決める。要件の承認後に `/kiro-design check-script-arg-checks` へ進む。

---

# 設計の調べものと決定（2026-12-23）

> 上のギャップ分析を土台に、軽い調べもの（既存の機能の拡張）を行った。新しい依存は無いので、外の技術の調べものはしていない。コードは main `4a5ba9d` を読んだだけで、Windows 向けの組み立てもテストも動かしていない。

## Summary

- **Feature**: `check-script-arg-checks`
- **Discovery Scope**: Extension
- **Key Findings**:
  - 上のクレートに在る 3 つの判定は、`areka_parsers` と標準ライブラリだけを使う。型の `impl` も移す型の定義の隣に在るものだけなので、`areka-runtime` へ移して再輸出できる。
  - 記録の `target` は記録を書くファイルで決まり、移す関数は記録を書かない。`derive(Debug)` の字面は型の道を含まない。受け口の記録は変わらない。
  - `check_script` の `diagnose` は、名前の無い `\![change,ghost]` の後ろの `\s`・`\b` も診ない。混ざった台本のテストでは切替の `\!` を最後に置く必要がある。

## Research Log

### 移す型を使う所

- **調べた物**: `crates/areka/src/{update,install}`・`crates/areka-session/src/readme*` を `grep` し、`impl`・`use`・`include_str!` を見た。
- **分かったこと**: `TargetKind` の `impl` は `update/mod.rs` の 1 つ、`OpenKind`・`Target` の `impl` は `destination.rs` に在る。`CURRENT_ALL` は `desk.rs` も使う。`OpenKind`・`Rejection` を `destination.rs` の外で使うのはテストだけである。移すファイルを `include_str!` で読むテストは無い。
- **設計への影響**: 再輸出だけで使う側が変わらない。`OpenKind`・`Rejection` の再輸出は `#[cfg(test)]` にする。

### `\f[height,…]` の分け方

- **調べた物**: `look.rs` の `parse_height`・`apply_height`、f32 の計算（12・最小の正の数・最大の有限の数の 3 つの大きさ）。
- **分かったこと**: 相対の負の値は最大の大きさで通り、百分率のあふれ（`3e38%`）は最小の大きさで通る。`0`・負の百分率・読めない語は 3 つとも断られる。
- **設計への影響**: 3 つの大きさの全部で断られたときだけ「断り」にする。`apply_font_tag` の答えだけで決まる。

### ukadoc の語

- **調べた物**: ukadoc の `\![update…]`・`\![updateother…]`・更新オプションの補足・`\![execute,install,url…]`・`\![open,readme]`・`\![open,explorer…]`・`\![set,windowstate…]`（MCP の `ukadoc` で 2026-12-23 に引いた）。
- **分かったこと**: `\![open,readme,…]` の種類は 7 つで、`calendar skin`・`calendar plugin` のスペース区切りも受け付けると書いてある。`--option=` は `\![updateother,…]` の書き方で、値は更新オプションの 3 語である。
- **設計への影響**: `README_KINDS` は 9 語にする。`--option=` の後ろが 3 語のどれかなら「未対応」にする。

### 受け手の表と ⑷ の一覧

- **調べた物**: `CANONICAL_ROWS` の 59 行を数えた。
- **分かったこと**: 診るもの 20・⑷ に並べるもの 31・内部用の名前 6・引数を取らないタグ 2 に、重なりなく分かれる。
- **設計への影響**: 4 つの集まりの和が表と同じことをテストにする。

### 働きを見るテストの足場

- **調べた物**: `consumer_ledger_agreement_tests.rs`・`strict_judges_tests.rs`（`doc_tables`）・`spine_many_scope_tests.rs`・`actor_bind_noevent_tests.rs`・`balloon_props_lines_tests.rs`。
- **分かったこと**: `run_zorder_drain_phase`・`BindResolver::from_groups`・`MockSurfaceOutput`・`TextLayerRuntime::state`・`FixedMetrics`・`LayoutEngine::layout` はどれも本体のテストから呼べる公開の範囲に在る。`areka-placement` のテストの支えは `areka-session` の `test-support` から連なって付く。
- **設計への影響**: 1 つの足場で全部のタグを本体のテストに置ける。

## Architecture Pattern Evaluation

5 節の案 A・B・C を比べ直した。案 A を退ける理由は見つからなかった。

## Design Decisions

| 10 節の項 | 決めたこと | 理由 |
|---|---|---|
| 1 | 案 A。`areka-runtime` の `change_args`・`update_args`・`install_args`・`open_args` に置き、元の場所から再輸出する | 判定を作る所が 1 つのまま残る。渡し忘れが起きない |
| 2 | 口は `command_args` と `cursor_args` の 2 つ。答えは真偽 4 つの `ArgFaults`。既定の実装は付けない | 命令の形が違う。1 組 1 件と並びの順が型で決まる。書き忘れをコンパイルで止める |
| 3 | 検出点は文面ごとに 4 個 | 点 1 つに種類と文面が 1 つずつ対応する今の形に合う |
| 4 | 3 つの大きさに当てる。分類は `look_class.rs` へ移す | 断る条件を 2 か所に書かない。`look.rs` は 983 行で足す余地が無い |
| 5 | ⑶ はタグ × 呼び名の 21 行。場合は 18 行目から「何を言うか」の先頭で引く | 作者がタグから行を引ける。番号の表を伸ばさない |
| 8 | 元の引数は `strict_args.rs` が `NoTargets` のときだけ引き直す | `Refusal` の型を変えると受け口の記録が変わる |
| 11 | ⑷ の一覧を表にし、受け手の表との一致をテストにする | 受け手の表に行を足したときに、診るか診ないかの決め忘れを赤にする |
| 12 | `reached` は使わず、台本を `talk_handler` で流す足場を新しく作る | 要件 7.2 は「同じ台本を再生」を求める。`reached` は合図を直に配り、重なりの取り出し・着せ替え・文字の層を含まない |
| 13 | 案 ⓐ | 補助が 1 つで済み、時刻に依る確かめが残らない |

### 3 つの見方での見直し

- **まとめられるもの**: `\![change,ghost]` と `\![change,shell|balloon]` の読みは、選別子が `balloon` のときに `raise-event` を受けないことだけが違う。1 つの関数にした。`\!` の点を積む決まりは `command_points` 1 つにした。
- **今ある物を使う**: 判定はどれも今の関数を使う。新しく書く判定は無い。外の部品は要らない。
- **減らしたもの**: タグごとの検出点、上から判定を渡す口、`BindDirective` の公開、`HeightSpec` の公開、`*_args.rs` ごとの兄弟のテスト。

## Risks & Mitigations

- `look_class.rs` は emo-text の新しいソースファイルなので、実装するウェーブで「1 本だけの席」の ⑵ を使う。
- `compat-architecture.md` と網羅台帳は、移す関数の置き場を行の中に書いている。設計の「文書」の節に直す行を挙げた。
- Windows でしか測れない値は、設計の「Windows で確かめること」に仮の答えと直す所を書いた。

## 使ったスキル

- `kiro-spec-design`（設計の原則・軽い調べもの・3 つの見方・見直しの関門）と `japanese-writing`（言い換え・能動と受動の使い分け）。見直しの関門は 2 回目で通った。1 回目に、混ざった台本の並び（切替の後ろの `\s`）と、テストの偽物の書き方を直した。

### 設計ディスカッションの決定（2026-12-23）

5 件とも推奨案で確定した。名前の無い `\![change,…]` の後ろの `\s`・`\b` は、検査では今と同じく診ず、⑷ と ⑺ に書く。`diagnose` を直す案は、⑶ の 6〜8 行目の診断が増えて要件 1.9 に反するので採らなかった。残る 4 件（名前の無い `\![open,readme,ghost]`・更新オプションの書き方・⑷ の一覧の範囲・固定する記録の範囲）は、設計の下書きのとおりとした。
