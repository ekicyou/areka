# Requirements Document

## Project Description (Input)

- **困っている人**: シェルの作者と、そのシェルを使う利用者。SERIKO の pattern定義の描画メソッド `import`（`animation*.pattern*,import,ファイル名,ウエイトmsec,X,Y`＝サーフェスでなく画像ファイルを直接取り込む）で書いたアニメーションが描かれない。
- **今の状態**: 読み手は pattern定義の欄 2 を数として読むので、`import` のファイル名は番号 0 に化ける（欄 2 の原文は別の欄に写るが、`import` の画像として読む者がいない）。`import` だけが名指しする画像は element定義でないので焼く一覧に載らず、焼かれない。合成の語の表は `import` を知らない語として扱い、読み込みの入口が「描けない描画メソッド」の記録を出して描かない。網羅台帳の `import` の行は「absent」。動く絵の全コマの読み込み（`animated-image-decode`）・動く絵をコマの列の「子」へ分解して部品の時計で回す仕組み（`animated-image-playback`）・部品の入れ子と独立した時計（`surface-element-nesting`）は着地している。別に、1 枚目の待ちが 0 の動く絵を element に置いた面で、経過 0 のとき areka は 2 枚目を描き、SSP 2.9.23 は 1 枚目を描く。
- **変えたいこと**: `import` の行がファイル名を保ったまま読まれ、その画像が焼かれて、pattern の 1 本のアニメーションとして描かれる。読めない・無い画像は記録を出して良性に飛ばす。あわせて、1 枚目の待ちが 0 の動く絵の経過 0 のコマを SSP と同じにする。

（出どころ: `.kiro/specs/animated-image-import/brief.md`。最新の測りは同 brief の「2026-11-29 棚卸㊻の再測定」の節、下書きの受け入れ基準は「`animated-image-playback` からの申し送り」の節。）

## Introduction

本仕様は、シェルの `surfaces.txt` の pattern定義の描画メソッド `import` を、ukadoc の定義どおりに描けるようにする。受益者はシェルの作者と利用者であり、目に見える成果は次のとおり。

- `import` で書いた動く絵（APNG・動く WebP）が、そのアニメーションの interval で始まり、pattern定義のウエイトだけ待ってから、X,Y の位置に `overlay` で重なって動く。
- `import` で書いた静止画は、1 コマのアニメーションとして描かれる。
- `import` の行について、読み込みのときの「描けない描画メソッド」の記録が出なくなる。無い・読めない画像は、どの行のどのファイルかが分かる記録を残して、その pattern定義だけを飛ばす。
- 1 枚目の待ちが 0 の動く絵は、経過 0 のとき 1 枚目が出る（SSP と同じ）。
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

本文の語: 「`import` の pattern定義」は描画メソッドが `import` の pattern定義の行。「`import` の画像」はその行の欄 2 が名指しする画像ファイル。「取り込んだアニメーション」は `import` の pattern定義を含むアニメーション（`animation*` の 1 本）の、その pattern定義が描く絵の動き。「冒頭の待ち」は pattern定義のウエイト。「コマの待ち」は動く絵のファイルがコマごとに持つ待ち時間。「経過 0」はアニメーションが始まった瞬間（まだ時間が過ぎていない時点）。「合成の答え」はサーフェスを組んだ結果の絵（画面に出る絵）。「仮定」は brief から決めきれず討議で確かめる下書きの置き方で、末尾の「討議で確かめること」の番号を添える。

## Boundary Context

- **In scope**:
  - `import` の pattern定義を、ファイル名を落とさずに読むこと（数の欄に化けた値で描かないこと）。
  - `import` の画像を、element定義の画像と同じに焼き、上限を効かせること（`import` だけが名指しする画像を含む）。
  - 取り込んだアニメーションを、冒頭の待ち・コマの待ち・X,Y・`overlay` の重ね方で描くこと。始まりと繰り返しを interval だけで決め、ファイルの繰り返し回数を使わないこと。
  - 同じ画像を element定義と `import` の両方で使うときに、2 つを別々の動きとして回すこと。
  - 無い・読めない画像・静止画・混在の扱いと、その記録。
  - 1 枚目の待ちが 0 の動く絵の経過 0 のコマを 1 枚目にすること（brief の 2026-10-23 の件）。
  - 決定論のテスト・網羅台帳の `import` の行・`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out of scope**:
  - 置くだけで動く自動アニメーションと interval `always` の仕組みそのもの（完了 `animated-image-playback`）。本仕様はその上に `import` を載せるだけで、自動アニメーションの見え方（繰り返し回数を守ることなど）を変えない。
  - interval の抽選の確率・間隔（`seriko-trigger-intervals` ほか）。
  - element定義のオプション（`--clipping` ほか・`element-clipping-option`）・描画メソッド `base`（完了 `element-base-method`）・ほかの描画メソッドの見え方（完了 `draw-methods-canon`・`draw-methods-blend`）。
  - SERIKO 1.x の旧い書式（`seriko-legacy-pattern-format`）。旧い書式の `import` は旧い書式を読む spec の持ち分とする（仮定・討議 6）。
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
2. The areka shall `import` のファイル名を、element定義のファイル名と同じ規則で、シェルのフォルダの中のファイルへ解く（仮定・討議 5）。
3. The areka shall `import` の画像に、読み込みの側の 3 つの上限（コマの枚数・絵 1 つの画素の量・シェルの合計の画素の量）を、element定義の動く絵と同じに効かせる。
4. If `import` の画像が上限を超えるとき, the areka shall element定義の動く絵が上限を超えたときと同じ扱いと記録にする。
5. When 同じ画像が複数の `import` の pattern定義や element定義から名指しされるとき, the areka shall その画像を 1 回だけ読み込み、焼く。

### Requirement 3: 取り込んだ動く絵の時間の進み

**Objective:** シェルの作者として、`import` で取り込んだ動く絵を、ほかのアニメーションと同じきっかけ（interval）で始め、決めた待ちの後にファイルのとおりの速さで動かしたい。それにより、動く絵の始まりと位置を SERIKO の書き方だけで決められるため。

#### Acceptance Criteria

1. When `import` の画像が動く絵（APNG・動く WebP）であるとき, the areka shall その絵の全部のコマとコマの待ちを、取り込んだアニメーションのコマとして取り込む。
2. When 取り込んだアニメーションが始まったとき, the areka shall 冒頭の待ちだけ待ってから 1 枚目のコマを表示し、以後はコマの待ちで次のコマへ進める。
3. The areka shall 冒頭の待ちとコマの待ちを丸めず、画面の更新が遅れたときは過ぎた時間の分だけコマを進める（遅れた分を後へずらさない）。
4. The areka shall 取り込んだアニメーションをいつ始め、繰り返すかを、そのアニメーションの interval だけで決め、`import` の画像のファイルが持つ繰り返し回数を使わない。
5. While 取り込んだアニメーションの interval が `always` であるとき, the areka shall 最後のコマの後に頭（冒頭の待ちを含む）へ戻って終わりなく繰り返す。
6. When 取り込んだアニメーションの interval が `always` 以外の語（抽選の語・`bind`・`runonce`・台本やイベントから始める語など）であるとき, the areka shall きっかけ 1 回につき冒頭の待ちと全部のコマを 1 回再生し、次のきっかけを待つ。
7. When 取り込んだアニメーションの再生が終わったとき, the areka shall その後の絵を、`import` でない pattern定義だけのアニメーションが終わったときと同じ規則で扱う（仮定・討議 3）。
8. The areka shall 取り込んだアニメーションを、同じサーフェスのほかのアニメーションと並べて動かし、互いに止めない。
9. When 同じ画像を element定義と `import` の pattern定義の両方で使うとき, the areka shall 2 つを別々の動きとして回し、一方の始まり・繰り返し回数・今のコマが他方に移らない。
10. When 同じ画像を複数の `import` の pattern定義（別々のアニメーション）で使うとき, the areka shall それぞれを別々の動きとして回す。

### Requirement 4: 取り込んだ絵の置き方と描き方

**Objective:** シェルの作者として、取り込んだ絵が書いた位置に、ふつうの重ね方で描かれてほしい。それにより、SSP 向けに書いたシェルと同じ見た目になるため。

#### Acceptance Criteria

1. The areka shall 取り込んだ絵のコマを、コマの左上が pattern定義の X,Y に来る位置に、`overlay` と同じ重ね方で描く。
2. The areka shall 取り込んだ絵の重なりの順を、同じサーフェスのほかのアニメーションと同じ規則（アニメーションの番号の順）で決める（仮定・討議 4）。
3. When 取り込んだアニメーションが冒頭の待ちの途中にある、またはまだ始まっていないとき, the areka shall そのアニメーションの絵を描かない（仮定・討議 3）。
4. The areka shall 取り込んだ絵の入った合成の答えを、画面・`dump_surface`・書き出し（オフラインの面の書き出し）で同じ画素にし、窓が透けて見える所のクリックの透過も合成の答えに従わせる。
5. The areka shall 取り込んだ絵をサーフェスの外形に数えるかどうかを設計で定め、§8 に記す（仮定・討議 2）。
6. Where 面がバルーンの面であるとき, the areka shall `import` の pattern定義を、シェルの面と同じに読み、描く（面の種類で能力を仕切らない・仮定・討議 7）。

### Requirement 5: 静止画・無い画像・読めない画像・混在

**Objective:** シェルの作者と利用者として、`import` の画像が思った形でないときも、ほかの絵が巻き添えにならず、何が起きたかが記録で分かってほしい。それにより、壊れた行 1 つでサーフェスが崩れず、作者が直す所を見つけられるため。

#### Acceptance Criteria

1. If `import` のファイル名が指すファイルが無い、または画像として読めないとき, then the areka shall その pattern定義を描かず、サーフェスの番号・アニメーションの番号・ファイル名・理由を `warn!` で記録し、同じサーフェスのほかの絵とアニメーションは今までどおり描く。
2. When `import` のファイル名が指す絵が静止画（動く GIF・1 枚へ縮められた絵を含む）であるとき, the areka shall その 1 枚を、冒頭の待ちと X,Y に従う 1 コマのアニメーションとして `overlay` で描き、その絵が動く絵として扱われなかったことを、その pattern定義ごとに `warn!` で 1 回記録する。
3. The areka shall 1 つのアニメーションに `import` の pattern定義とほかの pattern定義が混ざっているときの振る舞いを設計で定め、§8 に記す。どう定めても、記録を残さずに pattern定義を捨てる経路は 0 本とする（仮定・討議 1）。
4. The areka shall 1 つのアニメーションに `import` の pattern定義が 2 つ以上あるときの振る舞いを、混在と同じ所で定め、§8 に記す（仮定・討議 1）。
5. The areka shall 同じ原因の記録を、合成のたびに繰り返さず、読み込みのときに 1 件 1 行で出す。

### Requirement 6: 1 枚目の待ちが 0 の動く絵の経過 0 のコマ

**Objective:** 利用者として、1 枚目の待ちが 0 の動く絵が、SSP と同じコマから見えてほしい。それにより、同じシェルが SSP と areka で違う絵から始まらないため。

#### Acceptance Criteria

1. When element定義に置いた動く絵の 1 枚目の待ちが 0 であるとき, the areka shall 経過 0 のとき 1 枚目のコマを描く（例: 「赤 0ms・緑 100ms・青 100ms」の APNG は、経過 0 で赤を描く）。
2. When 取り込んだ動く絵の 1 枚目の待ちが 0 であるとき, the areka shall 冒頭の待ちが明けた時点で 1 枚目のコマを描く。
3. The areka shall 手書きの `always`（`import` でない pattern定義だけの `always`）の経過 0 の絵を、この仕様の前から変えない（SSP も経過 0 で待ち 0 の pattern を出していない・仮定・討議 8）。
4. The areka shall 画面と書き出し（オフラインの面の書き出し）で、経過 0 の絵を同じにする。

### Requirement 7: 互換の記録と網羅台帳

**Objective:** 開発者として、`import` の正典が黙っている所の決めと、`import` が描けるようになったことが、文書と台帳に残ってほしい。それにより、後の spec が同じ所を決め直さずに済むため。

#### Acceptance Criteria

1. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 に、`import` が繰り返し回数を使わないことと、自動アニメーション（element定義の動く絵）が繰り返し回数を守ることを並べて記す。
2. The areka shall §8 に、混在の振る舞い（Requirement 5.3・5.4）・外形の扱い（Requirement 4.5）・再生が終わった後の絵（Requirement 3.7）・動く GIF を動かさないこと・経過 0 の 1 枚目（Requirement 6）の決めを記す。
3. When この仕様が着地したとき, the areka shall 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `import` の行を、着地後の実際の振る舞い（状態・持ち主・記録・動く GIF の注記）に合わせて書き直す。

### Requirement 8: 決定論のテスト

**Objective:** 開発者として、`import` の読み取り・焼き込み・時間の進み・描き方・失敗の扱いが、実時間や実 GPU の揺れに頼らずに固定されてほしい。それにより、後の spec がこの働きを壊したときにすぐ分かるため。

#### Acceptance Criteria

1. The areka shall Requirement 1〜6 の判断の分岐（`import` とほかの描画メソッドの読み分け・ファイル名が空・ファイルが無い・読めない・静止画・上限・混在・同じ画像の別々の動き・interval ごとの始まりと繰り返し・冒頭の待ち・遅れた更新・経過 0）を、それぞれ少なくとも 1 本の決定論のテストで固定する。
2. The areka shall 時間の進みのテストを、注入した時刻で動かし、実時間の待ちを使わない。
3. The areka shall 取り込んだ絵の画素（X,Y の位置・`overlay` の重なり・経過 0 の 1 枚目）を、今の合成の画素のテストと同じ檻で固定する。
4. The areka shall `import` を使わないシェルの合成の答えが、この仕様の前と同じ画素であることを、今のテストを通したまま保つ。

## 討議で確かめること（仮定の一覧）

1. **混在と複数の `import`**（Requirement 5.3・5.4）: 正典は黙っている。仮定＝1 つのアニメーションの pattern定義は番号の順に進み、`import` の pattern定義に来たら、その取り込んだ絵を冒頭の待ちの後に最後のコマまで再生してから次の pattern定義へ進む（ほかの案: `import` の pattern定義は同じアニメーションの中でも並列に動く・混在は `import` 以外を捨てて記録する）。
2. **外形**（Requirement 4.5）: 仮定＝取り込んだ絵のコマの原寸と X,Y を、動く絵の子の element と同じ規則で外形に数える（`extent-element-offset` が画像と動く絵の子の X,Y を数えるようになったのに揃える）。
3. **再生の前と後の絵**（Requirement 3.7・4.3）: 仮定＝冒頭の待ちの間とまだ始まっていない間は何も描かず、再生が終わった後は `import` でない pattern定義のアニメーションが終わったときと同じ規則（最後のコマを残すか消すかを今の規則に合わせる）。今の規則の実物は設計で確かめ、SSP と違うなら議題に戻す。
4. **重なりの順**（Requirement 4.2）: 仮定＝取り込んだ絵は、そのアニメーションの層として、ほかのアニメーションと同じ番号の順で重なる。
5. **ファイル名の解き方**（Requirement 2.2）: 仮定＝element定義のファイル名と同じ規則（シェルのフォルダからの相対・同じ大小の扱い・シェルのフォルダの外を指す名は element定義と同じ扱い）。拡張子を省いた名を受けるかは element定義に揃える。
6. **SERIKO 1.x の旧い書式の `import`**（Boundary Context）: 仮定＝この仕様の範囲の外（`seriko-legacy-pattern-format` の持ち分）。
7. **バルーンの面**（Requirement 4.6）: 仮定＝バルーンの面がシェルと同じ pattern定義の読み手を通る所では、`import` も同じに効く。通らない所（バルーンの面に pattern定義を書く道が無い所）は新しく道を作らない。
8. **経過 0 の 1 枚目を手書きの `always` にも広げるか**（Requirement 6.3）: 仮定＝動く絵（element定義の動く絵と取り込んだ動く絵）だけを直し、手書きの `always` は今のまま（SSP の実測〔`areka-P0-offline-surface-dump` の research.md 10.1 節の面 2〕で SSP も出していないため）。
9. **読み手の前提の食い違い**（Project Description）: brief は「ファイル名は 0 に化け、記録も出ない」と書くが、2026-11-29 の main では pattern定義の欄 2 の原文が別の欄（`target`）に写っている。名前は読み手の段では落ちていない見込みで、残る仕事は「`import` の画像として読む者がいない」ことになる。読み手の形（既存の欄を使うか、型を広げるか）は設計で決め、ギャップ分析で確かめる。
