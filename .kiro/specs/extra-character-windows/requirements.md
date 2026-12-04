# Requirements Document

## Project Description (Input)
**誰が困っているか**: キャラクターが 3 人以上いるゴーストを入れる利用者（3 人目からの窓が出ず、台本の `\p[2]` 以降の台詞が誰の口からも出ない）と、3 人目以降のスコープを当たり前に使うゴースト作者（ukadoc の `\p[ID番号]` の記述例は「\p[2]3人めが喋る。\p[3]4人めが喋る。」）。説明書 `dist/README.txt` の「既知の制限」に「キャラクターが 3 人以上いるゴーストでは、3 人目からの窓は出ません。」と書いてある。

**今の状況**: 台本を読む側（`\p[n]`・`\pN` を `SpeakerScope{n}` へ写す）、バルーンの流用の連鎖（`balloonp{n}def` → `balloonk` → …）、配置の `char{n}.` の鍵の読み取りは n≧2 を知っているのに、窓を作る入口が scope 0・1 に絞られている。起動の側（`crates/areka-runtime/src/lib.rs` の `derive_scopes`＝`vec![0, 1]` 固定・呼び手は起動と `switch_assets.rs`）と配置の側（`crates/areka-placement/src/config.rs` の `detect_scopes`＝`char{n}.` の鍵から scope を足さない）が別々に scope を導き、入力（`crates/areka-input/src/lib.rs` の `char_scope`）とメニュー（`crates/areka/src/menu/captions.rs` の `visible_resource_for`）は `debug_assert!(scope <= 1)` を持つ。`multi-ghost-runtime` の着地で、窓は席ごとの `GhostWindows`・窓を作るのは `commit_ghost_windows`・入力は窓から席を引く（`seat_route.rs`）・記憶と結線は `GhostSeatMap` になった。2026-12-04 のえみり（`vendors/sample_ghost/emily4.nar`・`char2.name,Emilio`）の実機の確かめでは、3 人目の窓もバルーンも出ず、`\p[2]\s[214]` に対して ERROR「未装着ターゲット」が 0.1 秒ごとに続き、文字は「装着先が未解決」として溜まり、MCP の `dump_surface`／`dump_balloon` の `scope=2` は `NG:No such scope in this ghost`、`check_script` は同じ台本に 0 件の診断を返した。

**何を変えるか**: `char{n}.*`（n≧2）を持つゴーストで、その数だけキャラクターの窓とバルーンの窓を席の窓として立て、`\p[n]` の台詞と面をその窓に出す。窓の数の導き方を 1 か所にして、起動・配置・入力・メニュー・切り替えが同じ答えを使う。3 人目以降の窓も、ドラッグ・位置の記憶・右クリックのメニュー（`char*.popupmenu.visible`）・当たり判定・`\![move]` と位置の初期化が 1 人目・2 人目と同じに動く。窓の無い scope を名指す台本の扱い（読み捨て・記録・`check_script` の知らせ）を決め、説明書の既知の制限の 1 行と、網羅台帳・`doc/COMPAT_ARCHITECTURE.md` §8 の【上書き】の行を実態に合わせる。

## Introduction

本 spec は、areka（ベースウェア）が 3 人目以降のキャラクター（スコープ 2 以降）の窓を作り、1 人目・2 人目と同じに動かすことを定める。scope 0・1 だけのゴーストの振る舞いは変えない。

この版の要件は、要件ディスカッションの前の下書きである。brief の議題 1〜6 と 2026-10-18 の問い（装着先の無い scope の文字を捨てるか）は、ここでは【仮定】として 1 つの案で書き、末尾の「未決事項（要件ディスカッションで決める）」に並べた。

## Boundary Context

- **In scope**:
  - 窓の数（キャラクターのスコープの集まり）を 1 か所で導き、起動・配置・入力・メニュー・シェルとバルーンの切り替えが同じ答えを使うこと（`shell-multi-compose` との持ち分のうち、3 人目からのキャラクター窓の土台＝窓の数を 1 か所で導く形は本 spec が持つ）。
  - スコープ 2 以降のキャラクターの窓とバルーンの窓の生成と片付け（起動・シェルとバルーンの切り替え・ゴーストの切り替え・読み直し・終了・複数ゴーストの席ごと）。
  - スコープ 2 以降の窓の面・台詞・窓の題・初めの面・バルーンの流用の連鎖・MCP の `dump_surface`／`dump_balloon` の応答。
  - スコープ 2 以降の窓の既定の位置・ドラッグ・位置の記憶と復元・`\![move]` の対象と基準・`\![execute,resetwindowpos]` とメニューの「シェル位置初期化」・表示の倍率とモニタの構成の追従。
  - スコープ 2 以降の窓のマウスの知らせ・当たり判定・右クリックのメニューと `char*.popupmenu.visible` の問い合わせ。
  - descript に `char{n}` の無い scope を名指す台本の扱い（面の指令・文字・記録の水準と回数）と、`check_script` の知らせ。
  - 2 人までを前提にした検査（`debug_assert!(scope <= 1)`）と「3 人目の窓は作らない」を前提にしたテストの見直し。
  - 説明書 `dist/README.txt` の既知の制限の 1 行・網羅台帳（`shiori.toml` の `char*.popupmenu.visible`・`assets.toml` の `char*.name`・`sakura-script.toml` の `\p[ID番号]`）・`doc/COMPAT_ARCHITECTURE.md` §8 の【上書き】の行「`char{n}.`（n≥2）の鍵を持つゴーストの窓の数」。
- **Out of scope**:
  - `\![set,sticky-window,…]`・`\![set,zorder,…]` の 3 人目以降の組み合わせの仕組み（窓の重なり順の spec＝`zorder-chain-residue`・`zorder-property` の領分）。本 spec は、3 人目以降の窓が出た後にこれらの指令で壊れない（panic しない・ほかの窓を乱さない）ことを確かめるだけ。
  - `*.popupmenu.type` の「省略した形」（正典が中身を定めていない）。
  - 3 人目以降の着せ替えのメニュー（`char*.menu`・`char*.menuitem*`・`char*.menuitemex*`）。今の areka は右クリックのメニューに着せ替えの項目を持たない。
  - 1 つの舞台の窓に 3 体以上の役者のシェルを重ねること（`shell-multi-compose`・v0.5.0。本 spec の土台の上に載る）。
  - 合成と文字の層（emo-present・emo-text）の中身の作り替え。これらはスコープの番号を受け取るだけで、本 spec は変えない見込み（変える必要が出たら止めて報告する）。
  - 【仮定・未決事項 4】descript に `char{n}` の無い scope を台本が名指したときに、その時点で窓を新しく作ること。
- **Adjacent expectations**:
  - `multi-ghost-runtime`（完了）の席ごとの窓の集まり・窓から席を引く入力・席ごとの記憶の上に、スコープ 2 以降の窓を足す。席の形そのものは変えない。
  - 完了 `descript-window-keys` が読む `*.seriko.defaultsurface` を、スコープ 2 以降の初めの面にそのまま使う。
  - 完了 `kero-balloon` のスコープ 2 以降のバルーンの流用の連鎖を、そのまま使う。
  - 完了 `move-canon` の `\![move]` と位置の初期化の振る舞いを、スコープ 2 以降の窓にも同じに当てる（同 spec からの申し送り）。
  - 窓の側の scope の上限（`crates/areka-runtime/src/target_map.rs` の `window_scope`・`i32::MAX` を越える scope は `warn!` を残して読み飛ばす）と、窓の数を導く入口の上限を同じ決めにそろえる（`audit-emo2-boot-frame` の申し送り）。
  - `zorder-property`（下流）は、本 spec が作るスコープ 2 以降の窓を重なり順の対象に含める。

## Requirements

### Requirement 1: 窓の数を 1 か所で導く
**Objective:** As a 3 人以上のキャラクターがいるゴーストの利用者, I want ゴーストが持つキャラクターの数だけ窓が立つこと, so that 3 人目以降のキャラクターも画面に現れる

#### Acceptance Criteria
1. The areka shall スコープ 0 の窓を常に作り、スコープ 1 の窓を今と同じ条件（ゴーストの descript の `kero.name`、またはシェルの descript の `kero.` で始まる鍵）で作る。
2. When ゴーストを起動するとき, the areka shall ゴーストの descript とシェルの descript のどちらかに `char{n}.`（n≧2）で始まる鍵がある番号 n ごとに、スコープ n のキャラクターの窓とバルーンの窓を作る。【仮定・未決事項 1】鍵の無い番号（例: `char2.` と `char4.` があって `char3.` が無い）の窓は作らず、サーフェスの有無は窓の数の根拠にしない。
3. The areka shall `char0.`・`char1.` で始まる鍵を、今どおり `sakura.`・`kero.` の別名として受け、それだけを理由にスコープを足さない。
4. The areka shall 起動・配置・入力・メニュー・シェルとバルーンの切り替えのすべてで、同じゴーストの同じシェルに対して同じスコープの集まりを使い、ある所だけが扱うスコープ（窓が無いのに配置だけがある・窓があるのにメニューが引けない など）を作らない。
5. If descript の `char{n}.` の n が窓の側の scope の上限を越えるとき, the areka shall そのスコープの窓を作らず、番号と理由を warn の記録に 1 件残し、ほかのスコープの窓を作り続ける。窓の数を導く入口の上限と、窓の側の上限は同じ値とする。
6. Where ゴーストが scope 0・1 しか持たないとき, the areka shall 窓の数・位置・入力・メニュー・記録を今と同じにする。

### Requirement 2: スコープ 2 以降の窓の面と台詞
**Objective:** As a ゴースト作者, I want `\p[n]` で 3 人目以降のキャラクターに喋らせ、面を変えられること, so that 正典どおりの台本がそのまま動く

#### Acceptance Criteria
1. When スコープ n（n≧2）の窓を作るとき, the areka shall descript の `char{n}.seriko.defaultsurface` の面を初めの面として出し、書かれていなければ正典の既定値（10）で出す。
2. When 台本が `\p[n]`（または `\pN`）のあとに面の指令（`\s[ID]` ほか）を出したとき, the areka shall スコープ n の窓の面をその指令どおりに変え、ERROR「未装着ターゲット」の記録を残さない。
3. When 台本が `\p[n]` のあとに文字を出したとき, the areka shall その文字をスコープ n のバルーンの窓に出す。
4. The areka shall スコープ n のバルーンに、正典どおりの流用の連鎖（`balloonp{n}def` から始まる連鎖）で選んだバルーンの面を使う。
5. The areka shall スコープ n のキャラクターの窓の題に `char{n}.name` を使い、名前が無いときは scope 0・1 で名前が無いときと同じ扱いにする。
6. The areka shall スコープ n（n≧2）の窓に、1 人目・2 人目の窓に効くさくらスクリプトの窓と面の指令（面の切り替え・非表示の `\s[-1]`・アニメーション・バルーンの面の切り替えほか）を、同じ意味で効かせる。
7. When MCP の `dump_surface`・`dump_balloon` がスコープ n（n≧2）を名指したとき, the areka shall そのスコープの窓がある間は、スコープ 0・1 と同じ形でその窓の面・バルーンを返す。
8. If 窓のあるスコープ n への面の指令がその窓の出来上がりより先に届いたとき, the areka shall その指令を失わずに窓へ反映する（起動の直後の `\p[n]\s[ID]` で窓が初めの面のまま残らない）。

### Requirement 3: スコープ 2 以降の窓の位置と記憶
**Objective:** As a 利用者, I want 3 人目以降の窓も 1 人目・2 人目と同じに置かれ、動かした位置が残ること, so that 窓の配置を毎回直さなくてよい

#### Acceptance Criteria
1. When スコープ n（n≧2）の窓を初めて置くとき, the areka shall descript の `char{n}.defaultx`・`char{n}.defaulty`（または `char{n}.defaultleft`・`char{n}.defaulttop`）の位置に置き、書かれていなければ正典どおり 1 つ前のキャラクターの左隣・同じ高さに置く。
2. The areka shall スコープ n のバルーンの窓の位置に、正典の `char*.balloon.offsetx`・`char*.balloon.offsety`・`char*.balloon.alignment` を当て、書かれていない鍵はスコープ 0・1 と同じ既定の扱いにする。
3. When 利用者がスコープ n の窓をドラッグしたとき, the areka shall その窓を 1 人目・2 人目の窓と同じ規則（作業領域への収め・ついてくる窓の追従を含む）で動かす。
4. When スコープ n の窓が動いたあとに areka が終わったとき, the areka shall その位置をそのゴーストの席の記憶に保存し、次の起動でその位置に戻す。
5. When 台本の `\![move]` がスコープ n を動かす窓または基準の窓に名指したとき, the areka shall スコープ 0・1 の窓と同じ意味でその窓を動かす、またはその窓を基準にする。
6. When `\![execute,resetwindowpos]` またはメニューの「シェル位置初期化」が実行されたとき, the areka shall スコープ n の窓も既定の位置へ並べ直す。
7. When 表示の倍率（DPI）またはモニタの構成が変わったとき, the areka shall スコープ n の窓をスコープ 0・1 の窓と同じ規則で追従させる。

### Requirement 4: スコープ 2 以降の窓の入力とメニュー
**Objective:** As a 利用者, I want 3 人目以降のキャラクターを撫で・クリックし、右クリックでメニューを出せること, so that どのキャラクターとも同じにやりとりできる

#### Acceptance Criteria
1. When 利用者がスコープ n（n≧2）の窓をクリック・ダブルクリック・ホイール・ポインタの移動で操作したとき, the areka shall 1 人目・2 人目の窓と同じマウスのイベントを、キャラクターのスコープ番号の Reference に n を入れて、その窓の席のゴーストへ送る。
2. The areka shall スコープ n の窓の当たり判定（当たりの領域の名前・透過の部分のクリックの通り抜け）を、スコープ 0・1 の窓と同じ規則で行う。
3. When 利用者がスコープ n の窓へファイルをドロップしたとき, the areka shall ドロップのイベントのスコープ番号の Reference に n を入れて送る。
4. When 利用者がスコープ n の窓を右クリックしたとき, the areka shall メニューを組み立てる前に SHIORI の資源 `char{n}.popupmenu.visible` を引き、値が 0 のときだけメニューを出さず、0 以外・空・値なし・失敗・時間切れのときは出す（スコープ 0・1 の `sakura.popupmenu.visible`・`kero.popupmenu.visible` と同じ規則）。
5. The areka shall スコープ n の窓への入力とメニューの操作で、debug 版でも release 版でも panic しない。
6. While 2 体以上のゴーストが動いている間, the areka shall スコープ n の窓への入力とメニューを、その窓の席のゴーストにだけ届ける。

### Requirement 5: スコープ 2 以降の窓の生成と片付け
**Objective:** As a 利用者, I want シェルやゴーストを切り替えたり終わったりしても 3 人目以降の窓が正しく現れ・消えること, so that 古い窓が残ったり、足りなくなったりしない

#### Acceptance Criteria
1. When シェルを切り替えたとき, the areka shall 新しいシェルとゴーストの descript から導いたスコープの集まりに合わせて、スコープ 2 以降の窓を足し・消し・作り直す。【仮定・未決事項 8】消えたスコープの位置の記憶は消さずに残し、同じスコープが戻ったときに使う。
2. When バルーンを切り替えたとき, the areka shall スコープ 2 以降のバルーンの窓も、新しいバルーンの流用の連鎖で作り直す。
3. When ゴーストを切り替えたとき, the areka shall 前のゴーストのスコープ 2 以降の窓をすべて片付け、新しいゴーストのスコープの集まりの窓を作る。
4. When ゴーストのシェルやバルーンを読み直したとき（`\![reload,…]`・MCP の `reload`）, the areka shall スコープ 2 以降の窓を、読み直した descript から導いたスコープの集まりに合わせる。
5. When areka が終わるとき, または 1 体のゴーストが降りるとき, the areka shall そのゴーストのスコープ 2 以降の窓をすべて片付け、位置を記憶に保存する。
6. While 2 体以上のゴーストが動いている間, the areka shall スコープ 2 以降の窓をゴーストの席ごとに持ち、あるゴーストの窓の生成・片付けでほかのゴーストの窓を消さず、作り直さず、動かさない。
7. If スコープ n の窓を作るのに失敗したとき, the areka shall 理由を error の記録に残し、ほかのスコープの窓とゴーストの起動を続ける。
8. When 台本の `\![set,sticky-window,…]`・`\![set,zorder,…]` がスコープ 2 以降を含めたとき, the areka shall panic せず、ほかの窓の位置と表示を乱さない（組み合わせの意味は重なり順の spec の領分で、本 spec は壊れないことだけを確かめる）。

### Requirement 6: 窓の無いスコープを名指す台本
**Objective:** As a 利用者, I want descript に無いキャラクターを台本が名指しても会話が止まらず、記録が溢れず、溜まり続けないこと, so that 長く動かしても areka が重くならない

#### Acceptance Criteria
1. If 台本がそのゴーストの窓の無いスコープ（descript に `char{n}` が無い n）を名指したとき, the areka shall その時点で窓を新しく作らず、そのスコープへの面の指令と文字を読み捨て、会話を止めずに最後まで進める。【仮定・未決事項 4】
2. If 台本が窓の無いスコープへ面の指令や文字を出したとき, the areka shall 1 回の台本の再生ごと・スコープごとに warn の記録を 1 件だけ残し（スコープ番号とゴーストの名前を含む）、毎フレームの ERROR を残さない。【仮定・未決事項 5】
3. The areka shall 窓の無いスコープへの文字を、装着先を待つ状態として持ち越さず、台本の再生をまたいで溜めない。【仮定・未決事項 7】
4. While ゴーストが長く動き続ける間, the areka shall 窓の無いスコープを名指す台本が繰り返されても、持ち越しの状態と記録の件数を台本の再生の回数に比例する以上に増やさない。

### Requirement 7: `check_script` の知らせ
**Objective:** As a ゴースト作者, I want 窓の無いキャラクターを名指す台本を `check_script` で知れること, so that 3 人目の台詞が出ない台本を書く前に気づける

#### Acceptance Criteria
1. When MCP の `check_script` が、そのゴーストに窓の無いスコープ（descript に `char{n}` が無い n）を名指す台本を検査したとき, the areka shall そのスコープ番号と「このゴーストにはそのキャラクターの窓が無く、台詞と面は出ない」旨を診断に 1 件含める。【仮定・未決事項 6】
2. When `check_script` が、窓のあるスコープ 2 以降だけを名指す台本を検査したとき, the areka shall スコープについての診断を出さない。
3. The areka shall `check_script` の検査でゴーストに台本を再生させない（今の決まりを保つ）。

### Requirement 8: 互換の記録と説明書
**Objective:** As a 開発者と利用者, I want 説明書と網羅台帳が 3 人目以降の窓の実態と合うこと, so that 既知の制限と互換の記録を信じられる

#### Acceptance Criteria
1. The areka shall 説明書 `dist/README.txt` から「キャラクターが 3 人以上いるゴーストでは、3 人目からの窓は出ません。」の行を外す。
2. Where 窓の無いスコープの台詞と面を読み捨てる決め（未決事項 4）を採るとき, the areka shall 説明書の既知の制限に「descript に無いキャラクターの台詞は出ない」旨を平易な 1 行で書く。
3. The areka shall 網羅台帳の `char*.popupmenu.visible`（`shiori.toml`）を実装済みにし、持ち主を本 spec とし、問い合わせない名前の表から外す。
4. The areka shall 網羅台帳の `char*.name`（`assets.toml`）と `\p[ID番号]`（`sakura-script.toml`）の縮退の行を、本 spec の実装に合わせた状態と持ち主に改める。
5. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 の【上書き】の行「`char{n}.`（n≥2）の鍵を持つゴーストの窓の数」を、期限（本 spec が 3 人目からの窓を作るまで）が来たものとして畳み、窓の数の決め（未決事項 1）と窓の無いスコープの扱い（未決事項 4）を、正典が沈黙する点の裁量として記録する。
6. The areka shall 網羅台帳の検査（台帳と roadmap の照合を含む）を緑のまま保つ。

### Requirement 9: 検証の決まり
**Objective:** As a 開発者, I want 3 人目以降の窓の振る舞いを決定論テストと実機の両方で押さえること, so that 2 人までの前提に戻る退行を見つけられる

#### Acceptance Criteria
1. The areka shall 窓の数の導き・窓の生成と片付け・入力のスコープ番号・メニューの資源名・位置の記憶・窓の無いスコープの読み捨てを、偽の境界で 3 人以上の構成を組む決定論テスト（x64）で確かめる。
2. The areka shall 「3 人目の窓は作らない」「`\p[2]` は読み捨てる」を前提にしたテスト（`placement_char_clamp_tests.rs`・`config.rs` の `char_n_prefix_does_not_add_scope_n`・`config_limit_tests.rs`・`reseed_tests.rs` の `new_offset_and_alignment_reach_the_char_window_parts`・`areka-input` の `char_clamp_tests.rs`・`menu/trigger_wired_tests.rs`・`runtime_tests/spine_third_scope_talk_tests.rs`）を、3 人目以降の窓がある前提へ改め、陳腐化したものは外す。
3. The areka shall 実機の確かめを、3 人以上のキャラクターがいる検体（【仮定・未決事項 2】`vendors/sample_ghost/emily4.nar`）で、置き場の根・記憶・一時フォルダをワークツリーの `target\` の下に置いて行い、3 人目の窓とバルーンが出ること・ERROR「未装着ターゲット」がスコープ 2 に出ないこと・ドラッグした位置が次の起動に残ることを記録で確かめる。
4. The areka shall 本 spec で足す失敗の経路のすべてに、理由を含む記録（warn または error）を残し、記録の無い失敗を作らない。

## 未決事項（要件ディスカッションで決める）

各項は、上の要件で【仮定】として書いた案と、決め方を示す。

1. **窓の数を何から導くか（brief 議題 1）**: 【仮定】ゴーストの descript とシェルの descript の `char{n}.`（n≧2）の鍵の和で、鍵のある番号だけ（間の番号は埋めない）。サーフェスの有無は使わない。ukadoc は窓の数の決め方に沈黙（`doc/COMPAT_ARCHITECTURE.md` §8）。
2. **3 人以上の検体（brief 議題 2）**: 【仮定】実機は `vendors/sample_ghost/emily4.nar`（CC BY-NC 4.0・開発用の検体としてだけ使う・既に登記済み）。決定論テストは偽の境界で 3〜4 人の構成を組み、新しい検体は足さない。
3. **`char*.popupmenu.visible`（n≧2）を本 spec で引き取るか（brief 議題 3）**: 【仮定】引き取る（`popup-menu-residue` は完了済みで、台帳の引受先が本 spec）。要件 4.4・8.3。
4. **descript に `char{n}` の無い scope を名指す台本（brief 議題 4・えみりの `\p3\s[-1]`）**: 【仮定】窓を作らず読み捨てる（要件 6.1）。SSP の MCP の測り（2026-12-05・`research.md` の 4 節）では、SSP は descript に `char{n}` が無くても台本が `\p[n]` を名指した時点でその scope の窓とバルーンを立て、面の指定が無ければ 10 番で見せ、記録を残さない（ukadoc の `\p[ID番号]`「ID番号のスコープを表示する」と一致）。名指しで作る側を採るなら、台本の再生の途中で窓を立てる新しい骨組みになる。
5. **窓の無い scope への面の指令の記録（brief 議題 5）**: 【仮定】1 回の台本の再生ごと・スコープごとに warn を 1 件（要件 6.2）。今の 0.1 秒ごとの ERROR はやめる。
6. **`check_script` の知らせ（brief 議題 6）**: 【仮定】足す（要件 7）。診断の重さ（警告か情報か）と、診断の件数を 1 スコープ 1 件にするかは設計で決める。
7. **装着先の無い scope の文字を捨てるか（2026-10-18 の問い）**: 【仮定】捨てる・持ち越さない（要件 6.3・6.4）。長く動かしたときの増え方は未測定のまま。
8. **シェルの切り替えでスコープが減ったときの位置の記憶**: 【仮定】消さずに残す（要件 5.1）。brief に記述が無い。
