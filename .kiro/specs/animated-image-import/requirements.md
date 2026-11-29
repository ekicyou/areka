# Requirements Document

## Project Description (Input)

- **困っている人**: シェルの作者と、そのシェルを使う利用者。SERIKO の pattern定義の描画メソッド `import`（`animation*.pattern*,import,ファイル名,ウエイトmsec,X,Y`＝サーフェスでなく画像ファイルを直接取り込む）で書いたアニメーションが描かれない。
- **今の状態**: 読み手は pattern定義の欄 2 を数として読むので、`import` のファイル名は番号 0 に化ける（欄 2 の原文は別の欄に写るが、`import` の画像として読む者がいない）。`import` だけが名指しする画像は element定義でないので焼く一覧に載らず、焼かれない。合成の語の表は `import` を知らない語として扱い、読み込みの入口が「描けない描画メソッド」の記録を出して描かない。網羅台帳の `import` の行は「absent」。動く絵の全コマの読み込み（`animated-image-decode`）・動く絵をコマの列の「子」へ分解して部品の時計で回す仕組み（`animated-image-playback`）・部品の入れ子と独立した時計（`surface-element-nesting`）は着地している。別に、1 枚目の待ちが 0 の動く絵を element に置いた面で、経過 0 のとき areka は 2 枚目を描き、SSP 2.9.23 は 1 枚目を描く（SSP は待ち 0 のコマを 100ms 出す・research.md 8 節）。
- **変えたいこと**: `import` の行がファイル名を保ったまま読まれ、その画像が焼かれて、pattern の 1 本のアニメーションとして描かれる。読めない・無い画像は記録を出して良性に飛ばす。あわせて、待ち 0 のコマの扱いを正典に照らして決める（areka は飛ばす・SSP との違いとして記す）。

（出どころ: `.kiro/specs/animated-image-import/brief.md`。最新の測りは同 brief の「2026-11-29 棚卸㊻の再測定」の節、下書きの受け入れ基準は「`animated-image-playback` からの申し送り」の節。）

## Introduction

本仕様は、シェルの `surfaces.txt` の pattern定義の描画メソッド `import` を、ukadoc の定義どおりに描けるようにする。受益者はシェルの作者と利用者であり、目に見える成果は次のとおり。

- `import` で書いた動く絵（APNG・動く WebP）が、そのアニメーションの interval で始まり、pattern定義のウエイトだけ待ってから、X,Y の位置に `overlay` で重なって動く。
- `import` で書いた静止画は、1 コマのアニメーションとして描かれる。
- `import` の行について、読み込みのときの「描けない描画メソッド」の記録が出なくなる。無い・読めない画像は、どの行のどのファイルかが分かる記録を残して、その pattern定義だけを飛ばす。
- 待ち 0 のコマは、element定義の動く絵でも取り込んだ絵でも描かずに飛ばす（絶対時刻に応じた絵を出す。SSP の「待ち 0 を 100ms」とは違うことを §8 に記す）。
- 今描けているシェル（`import` を使わないシェル）の見え方は変わらない。

正典は ukadoc の `descript_shell_surfaces` の描画メソッド `import,ファイル名,ウエイトmsec,X,Y` の項である（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#import>。2026-11-29 に ukadoc の文書 MCP で引き直し、`animated-image-playback` の要件の C4 の逐語と食い違いが無いことを確かめた・対応: SSP・2.7.50）。要点（要約）:

- 指定した APNG／GIF アニメ／WebP アニメを、冒頭待機時間＝ウエイト（ミリ秒）、表示位置＝(X,Y) で再生できるよう取り込む。
- 取り込んだアニメーションは `overlay` の重ね方で合成される。
- 取り込んだアニメーションは、既存のアニメーション定義と並列で動き、共存できる。
- 取り込むのはフレームと待機時間だけで、元のファイルの「繰り返し回数」は無視される。

正典は GIF アニメも挙げるが、areka は動く GIF を動かさない（`animated-image-playback` の決め・古い形式のため）。対応する動く絵は APNG と動く WebP の 2 形式である。

受け継ぐ決め（`animated-image-playback` の要件の討議で決まり、`import` にも効くもの）:

- **時刻は正確に扱う**。待ち時間は丸めない。画面の更新が遅れたら、過ぎた時間の分だけ進める。
- **シェルとバルーンに設計上の違いは無い**。面の種類で能力を仕切らない。
- 置くだけで動く自動アニメーション（element定義の動く絵）はファイルの繰り返し回数を守るが、`import` は正典どおり回数を使わない。この違いは `doc/COMPAT_ARCHITECTURE.md` §8 に並べて書く。

本文の語: 「`import` の pattern定義」は描画メソッドが `import` の pattern定義の行。「`import` の画像」はその行の欄 2 が名指しする画像ファイル。「取り込んだアニメーション」は `import` の pattern定義を含むアニメーション（`animation*` の 1 本）の、その pattern定義が描く絵の動き。「冒頭の待ち」は pattern定義のウエイト。「コマの待ち」は動く絵のファイルがコマごとに持つ待ち時間。「経過 0」はアニメーションが始まった瞬間（まだ時間が過ぎていない時点）。「合成の答え」はサーフェスを組んだ結果の絵（画面に出る絵）。

## Boundary Context

- **In scope**:
  - `import` の pattern定義を、ファイル名を落とさずに読むこと（数の欄に化けた値で描かないこと）。
  - `import` の画像を、element定義の画像と同じに焼き、上限を効かせること（`import` だけが名指しする画像を含む）。
  - 取り込んだアニメーションを、冒頭の待ち・コマの待ち・X,Y・`overlay` の重ね方で描くこと。始まりと繰り返しを interval だけで決め、ファイルの繰り返し回数を使わないこと。
  - 同じ画像を element定義と `import` の両方で使うときに、2 つを別々の動きとして回すこと。
  - 無い・読めない画像・静止画・混在の扱いと、その記録。
  - 待ち 0 のコマを飛ばすことを、element定義の動く絵と取り込んだ絵の両方で決まりとして固定すること（brief の 2026-10-23 の件は、正典に照らして不具合でないと決めた）。
  - 決定論のテスト・網羅台帳の `import` の行・`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out of scope**:
  - 置くだけで動く自動アニメーションと interval `always` の仕組みそのもの（完了 `animated-image-playback`）。本仕様はその上に `import` を載せるだけで、自動アニメーションの見え方（繰り返し回数を守ることなど）を変えない。
  - interval の抽選の確率・間隔（`seriko-trigger-intervals` ほか）。
  - element定義のオプション（`--clipping` ほか・`element-clipping-option`）・描画メソッド `base`（完了 `element-base-method`）・ほかの描画メソッドの見え方（完了 `draw-methods-canon`・`draw-methods-blend`）。
  - SERIKO 1.x の旧い書式（`seriko-legacy-pattern-format`）。旧い書式の `import` は旧い書式を読む spec の持ち分とする。
  - 動く GIF を動かすこと（対応しない）。
- **Adjacent expectations**:
  - 上流（どれも完了・決めはそのまま引き継ぐ）: `animated-image-decode`（動く絵の全コマの読み込みと 3 つの上限）・`animated-image-playback`（動く絵をコマの列の子へ分解し部品の時計で回す仕組み・経過 0 の絵・外形・時刻の決め）・`surface-element-nesting`（部品の入れ子と独立した時計）・`draw-methods-canon`（描けるかの 1 か所の門・描く計画・画面と同じ合成の答えを読むクリックの透過と `dump_surface`）・`extent-element-offset`（画像と動く絵の子の element の X,Y を外形に数える）。
  - 下流: `element-clipping-option`（同じ読み手・焼く一覧・合成の計画・外形を後で触る）。
  - 同じウェーブ（C30）の約束: `shiori4-api`・`compose-f16-precision` と触るファイルの重なりは 0。seriko の `table.rs` は中のテストを先に兄弟のファイルへ移してから足す（1,000 行の上限）。`Cargo.toml` には触らない。`doc/COMPAT_ARCHITECTURE.md` §8 と網羅台帳は別々の行だけ。

## Requirements

### Requirement 1: `import` の pattern定義の読み取り

**Objective:** シェルの作者として、`animation*.pattern*,import,ファイル名,ウエイトmsec,X,Y` と書いたら、ファイル名がそのまま areka に届いてほしい。それにより、書いた画像が番号 0 のサーフェスと取り違えられずに描かれるため。

#### Acceptance Criteria

1. When pattern定義の描画メソッドが `import` であるとき, the areka shall 欄 2 を画像のファイル名として、書かれた文字列のまま保ち、サーフェスの番号として読まない。
2. When pattern定義の描画メソッドが `import` であるとき, the areka shall 欄 3 を冒頭の待ち（ミリ秒）、欄 4・欄 5 を X・Y として、ほかの pattern定義と同じ読み方で読む。
3. The areka shall `import` 以外の描画メソッドの pattern定義の読み方（欄 2 をサーフェスの番号や相手の並びとして読むこと）を、この仕様の前から変えない。
4. If `import` の pattern定義の欄 2 が空であるとき, the areka shall その pattern定義を描かず、サーフェスの番号・アニメーションの番号・pattern の番号と「ファイル名が無い」ことを `warn!` で記録し、同じサーフェスのほかの絵とアニメーションは今までどおり描く。
5. The areka shall 描画メソッドの語 `import` の比べ方を、ほかの pattern定義の描画メソッドの語と同じ規則（完了 `draw-methods-canon` の pattern定義の正規化の規則）にする。
6. When `import` の pattern定義を読み込んだとき, the areka shall その行について「描けない描画メソッド」の記録を出さない。

### Requirement 2: `import` の画像の読み込みと焼き込み

**Objective:** シェルの作者として、`import` でしか名指ししない画像も、element定義の画像と同じに読み込まれてほしい。それにより、アニメーション専用の画像を element定義に並べずに済むため。

#### Acceptance Criteria

1. The areka shall `import` の pattern定義だけが名指しする画像ファイル（element定義にも `surface*.png` にも現れないファイル）も読み込み、焼く。
2. The areka shall `import` のファイル名を、element定義のファイル名と同じ規則で、シェルのフォルダの中のファイルへ解く（シェルのフォルダからの相対・同じ比べ方・シェルのフォルダの外を指す名と拡張子を省いた名も element定義と同じ扱い）。
3. The areka shall `import` の画像に、読み込みの側の 3 つの上限（コマの枚数・絵 1 つの画素の量・シェルの合計の画素の量）を、element定義の動く絵と同じに効かせる。
4. If `import` の画像が上限を超えるとき, the areka shall element定義の動く絵が上限を超えたときと同じ扱いと記録にする。
5. When 同じ画像が複数の `import` の pattern定義や element定義から名指しされるとき, the areka shall その画像を 1 回だけ読み込み、焼く。

### Requirement 3: 取り込んだ動く絵の時間の進み

**Objective:** シェルの作者として、`import` で取り込んだ動く絵を、ほかのアニメーションと同じきっかけ（interval）で始め、決めた待ちの後にファイルのとおりの速さで動かしたい。それにより、動く絵の始まりと位置を SERIKO の書き方だけで決められるため。

#### Acceptance Criteria

1. When `import` の画像が動く絵（APNG・動く WebP）であるとき, the areka shall その絵の全部のコマとコマの待ちを、取り込んだアニメーションのコマとして取り込む。
2. When 取り込んだアニメーションが始まったとき, the areka shall 冒頭の待ちだけ待ってから 1 枚目のコマを表示し、以後はコマの待ちで次のコマへ進める（待ち 0 のコマは Requirement 6 に従い飛ばす）。
3. The areka shall 冒頭の待ちとコマの待ちを丸めず、画面の更新が遅れたときは過ぎた時間の分だけコマを進める（遅れた分を後へずらさない）。
4. The areka shall 取り込んだアニメーションをいつ始め、繰り返すかを、そのアニメーションの interval だけで決め、`import` の画像のファイルが持つ繰り返し回数を使わない。
5. While 取り込んだアニメーションの interval が `always` であるとき, the areka shall 最後のコマの後に頭（冒頭の待ちを含む）へ戻って終わりなく繰り返し、1 周の長さを「冒頭の待ち＋全部のコマの待ち（最後のコマの待ちを含む）」とする（APNG の正典 PNG 第 3 版 11.3.6.2 節は待ちを「そのコマを出しておく時間」とするので、最後のコマもその待ちの間出す）。
6. While 取り込んだアニメーションの interval が `bind`（着せ替え）であるとき, the areka shall その着せ替えが見えている間、見えた時刻から経過を数え、冒頭の待ちの間は描かず、その後はコマの待ちで進め、最後のコマの後に頭（冒頭の待ちを含む）へ戻って終わりなく繰り返す（1 周の長さは 3.5 と同じ）。着せ替えが見えなくなったら描かず、また見えたらその時刻から数え直す。
7. When 取り込んだアニメーションの interval が `always` と `bind` 以外の語（抽選の語・`runonce`・台本やイベントから始める語など）であるとき, the areka shall きっかけ 1 回につき冒頭の待ちと全部のコマを 1 回再生し、次のきっかけを待つ。
8. When 取り込んだアニメーションの再生が終わったとき, the areka shall その後の絵を、`import` でない pattern定義だけのアニメーションが終わったときと同じ規則で扱う（最後のコマを残し、`-1` の pattern定義に着いたら消す）。2 周目の冒頭の待ちの間と、次の pattern定義の待ちの間も、取り込んだ絵の最後のコマを残す。
9. The areka shall 取り込んだアニメーションを、同じサーフェスのほかのアニメーションと並べて動かし、互いに止めない。
10. When 同じ画像を element定義と `import` の pattern定義の両方で使うとき, the areka shall 2 つを別々の動きとして回し、一方の始まり・繰り返し回数・今のコマが他方に移らない。
11. When 同じ画像を複数の `import` の pattern定義（別々のアニメーション）で使うとき, the areka shall それぞれを別々の動きとして回す。

### Requirement 4: 取り込んだ絵の置き方と描き方

**Objective:** シェルの作者として、取り込んだ絵が書いた位置に、ふつうの重ね方で描かれてほしい。それにより、書いた位置と重ね方のとおりの見た目になるため。

#### Acceptance Criteria

1. The areka shall 取り込んだ絵のコマを、コマの左上が pattern定義の X,Y に来る位置に、`overlay` と同じ重ね方で描く。
2. The areka shall 取り込んだ絵の重なりの順を、同じサーフェスのほかのアニメーションと同じ規則（アニメーションの番号の順）で決める。
3. When 取り込んだアニメーションの 1 周目の冒頭の待ちの途中にある、またはまだ始まっていないとき, the areka shall そのアニメーションの絵を描かない。
4. The areka shall 取り込んだ絵の入った合成の答えを、画面・`dump_surface`・書き出し（オフラインの面の書き出し）で同じ画素にし、窓が透けて見える所のクリックの透過も合成の答えに従わせる。
5. The areka shall 取り込んだ絵のコマの原寸と X,Y を、ほかの pattern定義を外形に数えるのと同じ範囲（interval が `always` と `bind` のアニメーション）でサーフェスの外形に数え、SSP（取り込んだ絵を数えず、はみ出しを切る）との違いを §8 に記す。
6. Where 面がバルーンの面であるとき, the areka shall `import` の pattern定義を、シェルの面と同じに読み、描く（面の種類で能力を仕切らない）。バルーンの作者が pattern定義を書く道は新しく作らない。

### Requirement 5: 静止画・無い画像・読めない画像・混在

**Objective:** シェルの作者と利用者として、`import` の画像が思った形でないときも、ほかの絵が巻き添えにならず、何が起きたかが記録で分かってほしい。それにより、壊れた行 1 つでサーフェスが崩れず、作者が直す所を見つけられるため。

#### Acceptance Criteria

1. If `import` のファイル名が指すファイルが無い、または画像として読めないとき, then the areka shall その pattern定義を描かず、サーフェスの番号・アニメーションの番号・ファイル名・理由を `warn!` で記録し、同じサーフェスのほかの絵とアニメーションは今までどおり描く。
2. When `import` のファイル名が指す絵が 1 枚だけの絵（アニメーションの印の無い PNG など）であるとき, the areka shall その 1 枚を、冒頭の待ちと X,Y に従う 1 コマのアニメーションとして `overlay` で描き、記録は出さない（APNG の正典ではアニメーションの印〔acTL〕の無い PNG はコマ 1 枚の正しい絵であり、「フレームと待機時間を取り込む」に当てはめると 1 コマになる。誤りではないので記録しない）。
3. When `import` のファイル名が指す絵が動く GIF であるとき, the areka shall その 1 枚目を、冒頭の待ちと X,Y に従う 1 コマのアニメーションとして `overlay` で描き、動く絵として扱わなかったことを、その pattern定義ごとに `warn!` で 1 回記録する（ファイルが示す動きを areka が動かさないことを作者に知らせる）。
4. When 1 つのアニメーションに `import` の pattern定義とほかの pattern定義が混ざっているとき, the areka shall pattern定義を番号の順に 1 本の列として進め、`import` の pattern定義 1 つの長さを「冒頭の待ち＋取り込んだ絵の全部のコマの待ち」として数え、その後に次の pattern定義の待ちを数える。どの pattern定義も記録を残さずに捨てない。
5. When 1 つのアニメーションに `import` の pattern定義が 2 つ以上あるとき, the areka shall 混在と同じに番号の順に 1 つずつ再生し、前の `import` が終わるまで次の `import` を始めない。
6. While アニメーションが台本やイベントから呼ばれずに着ている着せ替え（interval が `bind` で、再生中のコマを持たないもの）であるとき, the areka shall 4 と 5 の「番号の順に 1 本の列として進む」を当てず、どの pattern定義も同時に重なる着せ替えの層とし、`import` の pattern定義はそれぞれ 3.6 のとおり見えた時刻から自分で回す（4 と 5 は、順に進む再生＝`always`・抽選の語・`runonce` ほか・呼ばれて再生する着せ替えに当てる）。
7. The areka shall 同じ原因の記録を、合成のたびに繰り返さず、読み込みのときに 1 件 1 行で出す。

### Requirement 6: 待ち 0 のコマ

**Objective:** 利用者として、待ち 0 のコマを持つ動く絵が、ファイル形式の正典どおりに、時刻に応じたコマで見えてほしい。それにより、出しておく時間が 0 のコマ（重ねていく途中の段など）が画面に現れないため。

#### Acceptance Criteria

1. The areka shall 動く絵のコマの待ち 0 を、出しておく時間 0 として扱い、別の長さへ置き換えない（APNG の正典 PNG 第 3 版 11.3.6.2 節は待ちを「the time to display the current frame」とし、待ち 0 では「render the next frame as quickly as possible」とする。下限は「may impose」で義務でない。動く WebP は正典が「実装が定める」としているので APNG と同じに扱う）。
2. When ある時刻の絵を決めるとき, the areka shall その時刻に当たるコマを経過の時間から求め、待ち 0 のコマはどの時刻にも当たらないものとして飛ばす（例: 「赤 0ms・緑 100ms・青 100ms」の APNG は、経過 0 から 100ms 未満まで緑、100ms から 200ms 未満まで青を描き、赤は描かない）。
3. The areka shall 6.1・6.2 の扱いを、element定義に置いた動く絵と、取り込んだ動く絵（冒頭の待ちが明けた時点からの経過で数える）の両方に同じに効かせる。
4. The areka shall 手書きの `always`（`import` でない pattern定義だけの `always`）の経過 0 の絵を、この仕様の前から変えない。
5. The areka shall 画面と書き出し（オフラインの面の書き出し）で、待ち 0 のコマを持つ動く絵の絵を同じにする。
6. The areka shall SSP 2.9.23 が待ち 0 のコマだけを 100ms 出す（待ち 1ms はそのまま・research.md 8 節）ことを採らず、この違いを §8 に記す。

### Requirement 7: 互換の記録と網羅台帳

**Objective:** 開発者として、`import` の正典が黙っている所の決めと、`import` が描けるようになったことが、文書と台帳に残ってほしい。それにより、後の spec が同じ所を決め直さずに済むため。

#### Acceptance Criteria

1. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 に、`import` が繰り返し回数を使わないことと、自動アニメーション（element定義の動く絵）が繰り返し回数を守ることを並べて記す。
2. The areka shall §8 に、混在と複数の `import` の進み方（Requirement 5.4・5.5）・外形の扱いと SSP との違い（Requirement 4.5）・再生が終わった後の絵（Requirement 3.8）・1 枚だけの絵と動く GIF の扱い（Requirement 5.2・5.3）・着せ替えの中の `import`（Requirement 3.6）・待ち 0 のコマを飛ばすことと SSP との違い（Requirement 6）の決めを記す。
3. When この仕様が着地したとき, the areka shall 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `import` の行を、着地後の実際の振る舞い（状態・持ち主・記録・動く GIF の注記）に合わせて書き直す。

### Requirement 8: 決定論のテスト

**Objective:** 開発者として、`import` の読み取り・焼き込み・時間の進み・描き方・失敗の扱いが、実時間や実 GPU の揺れに頼らずに固定されてほしい。それにより、後の spec がこの働きを壊したときにすぐ分かるため。

#### Acceptance Criteria

1. The areka shall Requirement 1〜6 の判断の分岐（`import` とほかの描画メソッドの読み分け・ファイル名が空・ファイルが無い・読めない・1 枚だけの絵・動く GIF・上限・混在・複数の `import`・同じ画像の別々の動き・interval ごとの始まりと繰り返し・冒頭の待ち・周期・終わった後の絵・遅れた更新・経過 0・待ち 0 のコマを飛ばすこと）を、それぞれ少なくとも 1 本の決定論のテストで固定する。
2. The areka shall 時間の進みのテストを、注入した時刻で動かし、実時間の待ちを使わない。
3. The areka shall 取り込んだ絵の画素（X,Y の位置・`overlay` の重なり・待ち 0 のコマを飛ばした絵）を、今の合成の画素のテストと同じ檻で固定する。
4. The areka shall `import` を使わないシェルの合成の答えが、この仕様の前と同じ画素であることを、今のテストを通したまま保つ。

## 討議で決まったこと

- 根拠は正典（ukadoc の `import` の項と、画像のファイル形式の仕様）と、動く絵を入れた動機から導くあるべき姿だけとする。SSP 2.9.23 の測り（research.md 8 節）は根拠にせず、違いを §8 に記す材料として使う。
- 混在と複数の `import` の進み方（SERIKO の pattern定義は番号の順に待ちを数えて進む列で、`import` の欄 3 もほかの行の待ちと同じ「出す前に待つ時間」。正典の「並列で動作」はほかのアニメーション定義と並んで動くことと読む）・再生の前と後（「冒頭待機時間」と、areka の SERIKO の今の規則）・`always` の周期（APNG の待ち）・着せ替えの中の `import`（動く絵を着せ替えに使えることが動機）・外形・1 枚だけの絵（APNG の正典）と動く GIF・重なりの順・ファイル名の解き方・旧い書式・バルーンの面は、本文の各要件に書いた形で確定した。待ち 0 のコマは SSP が 100ms として出すが、APNG の正典は出しておく時間 0 とするので、areka は飛ばす（Requirement 6）。コマ飛ばしは「絶対時刻に応じた絵を出す」dola の流儀とも同じ。
- 読み手の形（欄 2 の原文はすでに `target` に入っている・research.md 2.1 節）と、番号 0 に化けた値をサーフェス 0 と読む 5 か所（同 2.2 節）の止め方は設計で決める。
