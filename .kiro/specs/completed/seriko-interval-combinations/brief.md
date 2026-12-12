# Brief: seriko-interval-combinations

> 2026-10-10 棚卸㉓で `areka-P0-seriko-trigger-intervals` から切り出した。同 spec が 22〜27 タスクで上限の 20 を超え、しかもこの部分だけが合成（emo-compose）まで及ぶため。もとは `animated-image-playback` の要件討議（2026-10-05・議題 4）で `seriko-trigger-intervals` が引き受けた仕事である。

## Problem

- **シェルの作者**: interval に `bind+always`（着せ替えが有効な間だけ繰り返す）のような、`always` を含む `+` の組み合わせを書いても、何も動かず、何も言われない。areka は元の綴りを添えた控えめな記録を残すだけで、その記録は既定の水準では見えない。
- **開発者**: 網羅台帳の `always` の行は、この穴のために「縮退・黙って壊れる」のままになっている。

正典の出どころ（ukadoc の文書 MCP で引いた見出し。文は要約）:

- `animation*.interval,インターバル`（descript_shell_surfaces・https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#animation*.interval%2C%E3%82%A4%E3%83%B3%E3%82%BF%E3%83%BC%E3%83%90%E3%83%AB ）: SSP だけ、`+` で区切って並べると組み合わせを指定できる。**正典が書くのはこの 1 文だけ**で、組める語・語の順・語の数・数値つきの語の書き方・組んだときの意味のどれも書いていない（MCP で `bind+` を引いても 0 件）。
- `always`（同・https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#always ）: そのサーフェスである間、繰り返し再生する。

## Current State

今の木（main `ee3af616`）で確かめたこと。細かい名前は、切り出し元の brief（`.kiro/specs/completed/areka-P0-seriko-trigger-intervals/brief.md`）の「`animated-image-playback` からの申し送り」と「繰り返しの仕組みの形」が正本（この spec がその 2 つの節を引き継ぐ）。

- 読み手: 綴りを型へ写す `normalize_interval`（`crates/areka-parsers/src/shell/decode.rs`）は、`bind`・`random`・`bind+random` を完全一致で見分け、ほかは元の綴りのまま `Interval::Other` に写す。`bind+always` は `Interval::Other("bind+always")` になる（語は落ちていない）。
- `always` の単独かを見る 1 関数: `is_always_interval`（`crates/areka-emo-compose/src/nesting.rs`・小文字の完全一致）。合成・見える部品・seriko の表が共有する。
- 着せ替えの種類かを見る 1 関数: `is_bind_interval`（`crates/areka-emo-compose/src/plan.rs`・型の `Bind` と `BindRandom` だけが真）。
- この 2 関数を引く場所: 重ねる対象を選ぶ `flatten_surface`（`plan.rs`）・経過 0 の絵を描く `always_rest_target`（`plan_always.rs`）・外形を数える `flatten_extent`（`plan_extent.rs`）・面ごとの部品の 1 行 `SurfaceParts` の `bind_ids` と `always_rest`（`nesting.rs`）。
- seriko: 繰り返しの引き金 `LoopTrigger::Always`（`crates/areka-seriko/src/table.rs`）は着せ替えの印を持たない。部品の門 `gate`（`parts.rs`）と、一番上のサーフェスの刻み `on_tick`（`looper.rs`）が、着せ替えの番人と `always` を別々の腕で扱う。表を組む `AnimationTable::from_world_and_films` は、組み合わせを `Interval::Other` の腕で記録して採らない。
- 網羅台帳: `ukadoc:descript_shell_surfaces:always:1` は `degraded`。担当の欄は今 `areka-P0-seriko-trigger-intervals`（この spec へ付け替える）。

## Desired Outcome

- `bind+always` のアニメーションが、着せ替えが有効な間だけ繰り返し再生される。無効の間は、経過 0 の絵も描かれない。
- `always` を含むほかの組み合わせは、要件で決めた読み方で動くか、読めない綴りとして**見える水準の記録**を残す（「書いたのに何も動かず、何も言われない」を無くす）。
- 外形と、見える部品の集まりが、組み合わせでも単独のときと同じ決まりで求まる。

## Approach

- 「`always` を含むか」と「着せ替えの種類か」を、組み合わせの綴りでも答えられるようにする。2 つの関数を引く場所の全部（上の Current State の一覧）に同じ答えを通す。
- `+` の綴りを分ける場所は 1 つにする。読み手で型に写す形と、`Interval::Other` の綴りを下流の 1 関数で分ける形（読み手に触らない）を設計で比べる。
- 繰り返しの引き金に着せ替えの印を持たせ、着せ替えが無効の間は時計を作らず、経過 0 の絵も描かない。
- 時計・繰り返しの計算は `animated-image-playback` のものをそのまま使う。3 つ目の時計を作らない。

## Scope

- **In**:
  - `always` を含む `+` の組み合わせ（`bind+always` と、語の順の違い `always+bind`）。
  - 読めない組み合わせの記録を、見える水準にすること。
  - 決定論のテスト（着せ替えの有効・無効で、再生・経過 0 の絵・外形がどうなるか）・網羅台帳の `always` の行・`doc/COMPAT_ARCHITECTURE.md` §8（正典が黙っている所の決めごと）・実機の確かめ。
- **Out**（別途）:
  - `always` の単独（`animated-image-playback`・完了）。`bind+random`（実装済み）。
  - `talk`・`runonce`・`periodic` の単独（`seriko-trigger-intervals`）。`yen-e`・`never`・`\i`（`seriko-script-triggers`）。
  - `always` を含まない組み合わせ（`bind+runonce` など）は、議題 1 の答えで In か Out かが決まる。

## Boundary Candidates

- `+` の綴りを分ける 1 か所（読み手か、合成の 1 関数か）。
- 合成の 4 ファイル（`nesting.rs`・`plan.rs`・`plan_always.rs`・`plan_extent.rs`）。
- seriko の引き金と門（`table.rs`・`parts.rs`・`looper.rs`）。

## Out of Boundary

- 繰り返しの計算と時計の作り（`crates/areka-seriko/src/timeline.rs` の `lap_of`・`always_at`、`PartClocks`）。使うだけで変えない。
- 外形の求め方そのもの（`extent-element-offset`）。この spec は「数える対象に組み合わせを入れる」所だけを触る。

## Upstream / Downstream

- **Upstream**: `seriko-trigger-intervals`（seriko の `table.rs`・`looper.rs`・`parts.rs` を分け合う。議題 1 で `always` を含まない組み合わせを入れるなら、働きの上でも要る）。完了 `animated-image-playback`（繰り返しの仕組み）。
- **Downstream**: 無し。

## Existing Spec Touchpoints

- **Extends**: `seriko-trigger-intervals` の範囲から、`always` を含む組み合わせを引き取る（もとは `animated-image-playback` の要件 4.9 が残したもの）。
- **Adjacent**（同じファイルを触るので直列）:
  - `extent-element-offset`・`animated-image-import`（`plan_extent.rs`）。
  - `draw-methods-canon`（`plan.rs`・`nesting.rs`・`plan_always.rs` の「描ける語か」の門）。
  - `seriko-script-triggers`（seriko の `table.rs`・`looper.rs`）。

## Constraints

- 時刻は正確に扱う（待ち時間を丸めない・更新が遅れたら過ぎた時間の分だけ進める）。1 フレーム遅らせる解は取らない。
- 着せ替えのオン・オフで外形が変わらない決まり（外形は有効な着せ替えの集まりに依らない）を保つ。
- 動かないシェルの合成の回数を増やさない（表に `always` も動く絵の子も無ければ足した道を通らない、という今の門 `AnimationTable::is_continuous()` を保つ）。
- テストは兄弟のファイルへ。1 ファイル 1,000 行以下。ログの無い失敗の経路を作らない。

## 2026-10-10 棚卸㉓の測定（main `ee3af616`）

- **触るファイル**:
  - `crates/areka-emo-compose/src/{nesting,plan,plan_always,plan_extent}.rs` と兄弟のテスト
  - `crates/areka-seriko/src/{table,parts,looper}.rs` と兄弟のテスト（引き金の型 `LoopTrigger` が `table.rs` に在るので、切り出しの案の `parts.rs`・`looper.rs` に `table.rs` を足した）
  - 読み手で型に写す形を採るときだけ `crates/areka-parsers/src/shell/{model.rs, decode.rs}`
  - `doc/ukadoc-coverage/ledger/assets.toml` の `always` の行（担当の付け替えも）・`doc/COMPAT_ARCHITECTURE.md` §8
- **規模**: 4〜6 タスク（議題 1 で `always` を含まない組み合わせも入れるなら +1〜2）。
- **先に要るもの**: `seriko-trigger-intervals`。ファイルの順として `extent-element-offset`・`animated-image-import`・`draw-methods-canon`・`seriko-script-triggers` と直列（どれが先でもよいが、同じウェーブに置かない）。
- **優先度の区分**: A（開発者 10-05「口パクの `talk` が動かない」→ 優先度を高へ。切り出し元の区分を引き継ぐ）。
- **要件定義のモデル**: Fable。正典は組み合わせについて 1 文しか書いておらず、組める語・語の順・数値の位置・意味を areka が決めることになる（決めたことは §8 に記す）。
- **議題**（答えで作業が変わるものだけ）:
  1. `always` を含まない組み合わせ（`bind+runonce`・`bind+talk,数値`・`bind+periodic,数値` など）を、この spec で読むか。`+` を分ける場所は 1 つなので同じ仕組みで読める見込みだが、語ごとに「着せ替えが無効の間はどうするか」を決める必要がある。
  2. 数値つきの語を含む組み合わせの綴り（数値をどの位置に書くか。`bind+random,4` は今の読み手が読める唯一の形）。正典は黙っている。
  3. 3 語以上の組み合わせと、意味が食い違う組み合わせ（例: `always+never`）をどこまで読み、読まないものをどの水準で記録するか。

## 2026-10-10 `areka-P0-seriko-trigger-intervals` の完了時の申し送り

出どころは `completed/areka-P0-seriko-trigger-intervals/tasks.md` の Implementation Notes（2.1・5.1・8・9.1）。前提の `seriko-trigger-intervals` は 2026-10-10 に着地した。

- **台帳の行 `always:1` の持ち主は本 spec になった**（`doc/ukadoc-coverage/ledger/assets.toml` の `ukadoc:descript_shell_surfaces:always:1`。`owner` の欄は 2026-10-10 に付け替え済み・状態は縮退のまま）。ただし、その行の備考の 3 段落目の末尾「組み合わせは areka-P0-seriko-trigger-intervals が引き受ける（担当欄）。」は付け替えの前のまま残っている（`seriko-trigger-intervals` は備考を変えないと要件で決めていたので触っていない）。この行に手を入れるときに直す。
- **seriko の形が変わった**（上の「棚卸㉓の測定」の「触るファイル」を読み替える）:
  - 引き金の型 `LoopTrigger`（`table.rs`）に `Runonce`・`Periodic`・`Talk` の 3 腕が増えた（全部で 6 腕）。読み手の型 `Interval`（`crates/areka-parsers/src/shell/model.rs`）にも同じ 3 腕が増え、`normalize_interval` が名前として認める語は 6 つ（`bind`・`random`・`bind+random`・`runonce`・`periodic`・`talk`）。
  - `parts.rs` の `rebuild` は 2 段になった（1 段目＝今までの評価、2 段目＝見えると決まった部品だけが 3 語の判定を受ける）。部品の門 `gate` に `Gate::Trigger` が増えた。
  - 兄弟の本番ファイルが 4 つ増えた: `trigger.rs`（判定）・`talk.rs`（文字の時刻の写し）・`looper_trigger.rs`（一番上の配線）・`parts_trigger.rs`（部品の配線）。
  - 行数の余裕が少ない: `looper.rs` 924 行・`table.rs` 900 行・`parts.rs` 893 行。組み合わせの腕を足すなら、先に置き場を決める（1 ファイル 1,000 行以下）。
- **`+` の組み合わせは 3 語についても採っていない**。`bind+runonce`・`bind+talk,数値`・`bind+periodic,数値` などは、今も「それ以外の語」として元の綴りのまま持ち上がり、`debug!`（「未駆動 interval 語彙ゆえ非採録」）だけ残して動かない。上の議題 1 はそのまま生きている。採るなら、着せ替えが無効になったときの 3 語の時計と引き金の状態の捨て方も決めることになる（捨て方の今の決まりと食い違いは `seriko-trigger-lottery-gaps` の件 1 の brief）。
- **触っていない台帳の行の古い決まり文句**: `endtalk`・`starttalk`・`never`・`yen-e` の 4 行の備考は、今も「`normalize_interval` が名前として認めるのは駆動する 3 つの語（`bind`・`random`・`bind+random`）だけ」「実際にアニメーションを駆動するのは `random` と `bind+random` の 2 語だけ」と書く（4 行とも持ち主の欄は空）。`animation*.interval,インターバル` の行（持ち主は完了 `areka-P0-shell-parse`）の備考「実際に再生を駆動するのは `random`・`bind+random` と…`sometimes`・`rarely` の 4 つである。2026-10-06 からは単独の `always` も」にも、3 語が載っていない。`random,数値` の行には、この型の文は無い（Implementation Notes の 8 の列挙は `random,数値` を挙げるが、2026-10-10 に引いて確かめた）。今は認める語が 6 つ、動く語が 8 つ（`random`・`bind+random`・`sometimes`・`rarely`・`always`・`runonce`・`periodic`・`talk`）。これらの行に手を入れる spec（`never`・`yen-e` は `seriko-script-triggers`）が、触るときに直す。本 spec が `always:1` の備考を書き直すときも、同じ型の文が無いか見る。

## 2026-10-31 `animated-surface-log-flood` の完了時の申し送り

- `bind+random` の着せ替えは、再生していないあいだ pattern0 を静的に描かない（件 26・閉じた目が残った件）。この決まりは今 `crates/areka-emo-compose/src/bind_steps.rs` の `push_bind_contribution` が `Interval::BindRandom` だけを見て当てている（main に入った `seriko-pattern-calls` が同じ決めを取り込んだ）。議題 1 で `bind+runonce`・`bind+periodic` などを新しい `Interval` の値として採るなら、その値にも「再生していないあいだ pattern0 を描くか」を決めて同じ所へ足す（SSP で測って決める）。黙って純 `bind` と同じ扱いにすると、2 コマ目以降の絵が静的に残る形の取りこぼしになりうる。

## 申し送り（seriko-trigger-lottery-gaps より）

`seriko-trigger-lottery-gaps` が、この spec の前提にしていた次の形を変えた。要件・設計の前に読み直す（決めは本 spec に任せ、ここでは論点だけを渡す）。

- 入れ子の辺の決まりは `crates/areka-emo-compose/src/nesting_step.rs` の `NestTable::edges_from` 1 か所になった（① element定義の子・② 有効な着せ替えの先・②' `always` の経過 0 の先・③ 欄のコマの先）。`visible_parts` はこの口と訪れた印だけで組む。`bind+always` を辺に足すならここ 1 か所を直す。
- seriko の部品の組み直しは `crates/areka-seriko/src/parts_walk.rs` の親が先の 1 回の走査になった（見えると分かった未評価の部品のうち番号の最も小さいものから評価する）。見えない部品は評価しない。
- 一番上の再生の進め方は `looper.rs` の `advance_top_plays` 1 か所になり、刻みと作り直し（`refresh`）の両方が通る。着せ替えの番人（`BindRandom` の門）もここにある。
- 後から見えた部品の 3 語の起点は `origin.rs`（区間の頭）と `parts_walk.rs` の `edge_origin` が求める。② の辺は着せ替えが有効になった時刻（`LoopRuntime.binds_on`）を区間の頭の下限に取る。組み合わせの語で新しい辺の種類を足すなら、辺ごとの述語と起点の求め方も決める必要がある。
- 参照: `.kiro/specs/completed/seriko-trigger-lottery-gaps/design.md` の D1〜D5・「部品と口」。

## 2026-12-12 棚卸56の再測定（main 8db2be08）

- **前提の変化**: 棚卸55の後に着地した 6 本は、合成・seriko・読み手の `shell/`・網羅台帳を触っていない。行数も関数の場所も同じ（`is_always_interval`＝`nesting.rs:66`・`is_bind_interval`＝`plan.rs:835`・`always_rest_target`＝`plan_always.rs:129`・`normalize_interval`＝`shell/decode.rs:599`・着せ替えの番人 `BindRandom`＝`looper.rs:617`・`looper_play.rs:187`・`parts.rs:223`）。
- **触るファイル**（行数）: 合成の `crates/areka-emo-compose/src/{plan.rs（891）, nesting.rs（489）, nesting_step.rs（81）, plan_always.rs（173）, plan_extent.rs（268）, bind_steps.rs（209）}`、seriko の `crates/areka-seriko/src/{table.rs（646）, parts.rs（965＝足すなら最初のタスクで外へ出す）, looper.rs（921）, looper_play.rs（222）, parts_walk.rs（318）, origin.rs（319）}` と兄弟のテスト。台帳 `assets.toml` の `always:1`・`doc/COMPAT_ARCHITECTURE.md` §8。
- **設計しだいで触るファイル**: 数値つきの組み合わせを採るか、読み手で型に写す形なら `crates/areka-parsers/src/shell/{decode.rs（861）, model.rs（638）}`。引き金 `LoopTrigger::Always` に着せ替えの印の欄を足すなら、その値を組む `table_import.rs:92`。`actor.rs`・`state.rs` は触らない見込み。依存の追加は無い。emo-text にファイルを足さない。
- **見つけた穴（2 つの関数を引く場所の漏れ）**: 上の Current State の一覧に、`import` の経過 0 の絵を決める `crates/areka-emo-compose/src/import.rs:237`（`is_always_interval`）と、`base` を読み替える `fold.rs:524`（`is_bind_interval`）が無い。関数の答えを変えると、この 2 か所の振る舞いも変わる。もう 1 つ、`crates/areka-emo-atlas/src/manifest.rs:92` の `bind_only_paths` は `is_bind_interval` を使わず同じ判定を自分で持つ＝`bind+always` を着せ替えと数えるならここも直す。
- **規模**: 6〜9 タスク（議題 1 で `always` を含まない組み合わせまで入れるなら +1〜2）。**優先度の区分**: A（切り出し元の開発者の依頼を引き継ぐ）。**要件定義のモデル**: Opus（今の引き金と入れ子の辺の口に足す）。**分割の案**: なし。**まとめ**: なし。
- **先に要るもの**: 無し（先頭・v0.4.0）。同じ版の `shell-hover-animation` が「1 回だけ」の書き分けに `+` のつなぎ方を使うので、それより先に着地させる。
- **重なり**: `seriko-animation-options`・`shell-hover-animation`・`parallel-visual-script`（`looper.rs`）・`seriko-script-triggers` とは同じウェーブに置けない。`mouse-hover-event`・`balloon-switch-missing-face`（seriko の `actor.rs`・`state.rs`・`actor_shell_arm.rs`）とは重ならない。
- **残り**: 「再生していないあいだ pattern0 を描くか」を SSP で測って決めることと、実機の確かめ。静かな机・全体テストの比べ・長い走りは要らない。
- **古くなった記述**: 台帳 `assets.toml` 6057 行目（`always:1` の備考）の末尾「組み合わせは areka-P0-seriko-trigger-intervals が引き受ける（担当欄）。」は付け替えの前のまま。`endtalk:1`（7035 行目）・`starttalk:1`（7671 行目）・`yen-e:1`（7908 行目）の備考の「駆動するのは `random` と `bind+random` の 2 語だけ」も古い。
