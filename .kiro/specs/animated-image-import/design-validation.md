# 設計の検証: animated-image-import

- 対象: `.kiro/specs/animated-image-import/design.md`（809 行）・`requirements.md`・`research.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C30 の行）
- 進め方: `kiro-validate-design`（分析 → 重大な指摘 → 良い点 → GO／NO-GO）。対話なし。
- コードとの突き合わせ: 設計が挙げたファイルの実在と行数、5 か所の門、`rest_pattern`・`pattern_frame` の呼び手、seriko の表を組む回数、`surface_id < 0` で「止めるコマ」を読む所を Grep と Read で確かめた。

## 設計の検証のまとめ

設計は既存の仕組みにきれいに乗っています。語の表の正本（`pattern_word`）に `Import` を 1 つ足して 5 か所の門を閉じる、束縛のときに 1 度だけ解く、再生表では既にある「絵を指すコマ」（`LoopFrame::picture`）と経過から求める純関数を使い回す、の 3 点です。GPU の `BlitOp` 1 つで描き、記録は表を組むときに 1 回出します。ただ、seriko の再生表で 2 か所、今のコードの前提に設計が触れていない所があります。そのままタスクに起こすと、ありふれた書き方の `import` が動かなかったり、後ろの pattern定義が黙って捨てられたりします。どちらも設計の文を数行直せば閉じられるので、判定は **GO**（下の 2 件を設計の討議で設計へ入れてからタスクを生成する）です。

## 重大な指摘

### 🔴 重大な指摘 1: `always` の「待ちの合計が 0」の判定が展開の前に走り、冒頭の待ち 0 の `import` の animation を表から落とす

- **何が問題か**: `crates/areka-seriko/src/table.rs` の 340〜355 行は、`check_calls`（389 行）より前に、展開する前のコマの列で `total_wait(&frames) == 0` なら `warn!` を出して `continue` します。設計では `loop_frame` の `Import` の腕が「冒頭の待ちを持つ働きのコマ」を 1 枚だけ置くので、`animation0.interval,always`＋`animation0.pattern0,import,anim.png,0,0,0` は、展開の前の合計が 0 になってここで落ちます。設計の TableImport（679 行）にある「置き換えた後の `total_wait` で作り直す・0 なら今の縮退ガードで採らない」は、この animation には届きません。
- **どう効くか**: 冒頭の待ち 0 は要件 3.2・6.3 がはっきり扱う値で、`import` の書き方としてもありふれています。この書き方だと、合成は欄が空の経過 0 の答え（`ImportRest`）をずっと描き続けます。そのため絵は止まったまま見え、記録も「always の待ち時間の合計が 0 ゆえ非採録」という誤った理由になります。設計のテストは compose の側で経過 0 を確かめるだけで、seriko がこの animation を採るかどうかを見ていません。
- **どう直すか**: 周期の判定と `LoopTrigger::Always { period }` を作る所を、`check_calls`→`table_import::expand` の後へ移します。`import` を含む animation については、展開の前の判定を外します。判定は展開の後の 1 か所にまとめる形を設計に書きます。そのうえで、`always` の `import,anim.png,0,0,0` が表に採られ、時刻とともにコマが進むことを `looper_import_tests.rs` で固定します。
- **要件との対応**: 3.2・3.5・6.3・8.1
- **根拠**: design.md「TableImport」の Batch / Job Contract（Trigger・Output）、「再生表での展開」の表。コードは `crates/areka-seriko/src/table.rs` 340〜356 行・389 行。

### 🔴 重大な指摘 2: 「負の番号の描くコマ＝`-1` で止まる」の読みが `stop_frame` 以外にも残り、絵を指すコマ（`surface_id: -1`）の後ろの呼び出しを捨てる

- **何が問題か**: 設計は `timeline::stop_frame` だけを `picture.is_none()` で直します（FrameWriter）。ところが `crates/areka-seriko/src/calls.rs` 187 行の `next_due` には `FrameAct::Draw if f.surface_id < 0 && !repeats => break` が同じ読みで残っていて、設計のファイル一覧にも載っていません。`always` 以外の animation（`runonce`・`random`・`bind` で呼ばれるものなど）で `import` の行の後に `start`・`stop`・`alternativestart`・`move` などがあると、取り込んだ絵の最初のコマで数えるのを打ち切り、後ろの働きのコマは一度も効きません。もう 1 つ、`table_calls.rs` の `check_calls` には `_ if is_bind(a)`（純 `bind` の呼び出しと `move` を `Inert` にして `warn!`）の腕があります。`Import` の腕をこれより前に置かないと、純 `bind` の中の `import` が誤った記録と一緒に何もしないコマにされます。これは設計の前提 3（呼ばれて再生したときだけ描く）に反します。
- **どう効くか**: 要件 5.4 の「どの pattern定義も記録を残さずに捨てない」に反し、しかも記録が出ません。今は動く絵の子（`always` だけ）しか絵を指すコマを持たないので表に出ていませんが、`import` が入ると初めて `always` 以外にも絵を指すコマが現れます。
- **どう直すか**: 「止めるコマ」の読みを 1 つの関数（例: `LoopFrame::is_stop()`＝`act == Draw && picture.is_none() && surface_id < 0`）にまとめ、`stop_frame` と `next_due` の両方から呼ぶ形を設計に書きます。`calls.rs` をファイル一覧に足します。`check_calls` の `Import` の腕は `_ if is_bind(a)` より前に置く、と契約に書きます。テストには「`runonce` の `import` の後の `start,N` が効く」と「純 `bind` の中の `import` が `Inert` にならない」を 1 本ずつ足します。
- **要件との対応**: 5.4・5.5・3.6・8.1
- **根拠**: design.md「FrameWriter」（`timeline::stop_frame` の項）、「File Structure Plan」（seriko の一覧に `calls.rs` が無い）、「PatternWordImport」の Implementation Notes（網羅の `match` の数え方）。コードは `crates/areka-seriko/src/calls.rs` 187 行、`crates/areka-seriko/src/table_calls.rs` 160〜175 行。

## 設計の良い点

1. **1 か所の正本で漏れを閉じる**: 設計が挙げた 5 か所の門（`manifest.rs` 97 行・`nesting.rs` 457 行・`plan_extent.rs` 202 行・`world.rs` 205 行・seriko `table_calls.rs` 55 行）と `plan_issues.rs` 77 行は、どれも実在する `!= PatternWord::Draw`／`== Draw` の判定でした。語を 1 つ足せばコードを変えずに `import` が外れる、という見立ては正しいです。`Pattern` の形も変えません。
2. **束縛は一度きり、記録は表を組むとき 1 回**: `bind_atlas` は `debug_assert!` で 1 度だけと守られています。シェルの再生表は `areka-runtime/src/assets.rs` 428〜431 行で先頭のスコープの世界から 1 度だけ組まれるので、`import` の `warn!` が合成やスコープのたびに繰り返されることはありません（要件 5.6）。バルーンの表はスコープごとに組まれますが、バルーンの作者が pattern定義を書く道は無いので（要件 4.6）、重なりません。また、時間を新しい時計にせず animation の再生に持たせるので、3.3〜3.10（丸めない・追いつく・並べて動く・別々の動き）を今の純関数のまま満たせます。

## その他（重大ではない・タスクで拾えばよい）

- `crates/areka-emo-compose/src/pattern_word.rs` の `call_targets` も `PatternWord` を網羅で `match` しています（34 行）。設計の「網羅の `match` は seriko の 2 か所」は 3 か所目を落としていて、ファイル一覧にもありません。コンパイラが知らせるので害は小さいですが、一覧に足しておくと進めやすくなります（モジュールの doc の「8 語」も合わせて直す）。
- `plan.rs`（882 行）・`looper.rs`（875 行）・`parts.rs`（847 行）は 1,000 行の上限に近いです。足すのは腕いくつかの見込みですが、タスクで足したあとの行数を確かめてください。
- C30 の触るファイルの表にない所を触ることは、設計の前提 6 に書いてあります。同じウェーブの `shiori4-api`（shiori-host32 系・areka-ghost）と `compose-f16-precision`（wintf・emo-text）とは重なりません。上の指摘 2 で足す `calls.rs` も、どちらとも重なりません。

## 最終の判定

- **判定: GO**
- **理由**: 層の分け方・依存の向き・GPU の描く道・記録の場所・決まったこと（待ち 0 のコマは飛ばす／SSP に合わせるのは正典に反しない所だけ）と食い違う所はありません。2 件の指摘は seriko の再生表の中の局所的な契約の漏れで、設計の文を数行直せば閉じられ、形を組み直す必要はありません。
- **次の手順**: 設計の討議（`/kiro-design-discussion animated-image-import`）で指摘 1・2 を設計に入れます（周期の判定を展開の後へ移すこと、「止めるコマ」の読みを 1 つにまとめて `calls.rs` を一覧に足すこと、`check_calls` の腕の順）。そのあとで `/kiro-spec-tasks animated-image-import` を回します。
