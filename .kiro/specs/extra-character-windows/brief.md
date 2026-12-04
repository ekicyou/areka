# Brief: extra-character-windows

> 2026-10-04 棚卸㉑で起票（roadmap「覚え書き」の「3 人目以降のキャラクターの窓」を格上げ）。**版は v0.2.0・区分 A**（`multi-ghost-runtime` の後・`windows-rs-migration` の前）。

## Problem

- **利用者**: キャラクターが 3 人以上いるゴーストを入れると、3 人目からの窓が出ない。台詞の `\p[2]` 以降は誰の口からも出ない（説明書 `dist/README.txt` の「既知の制限」に「3 人目からの窓は出ません」と書いてある）。
- **ゴースト作者**: 正典は 3 人目以降のスコープを当たり前に使う。ukadoc の `\p[ID番号]`（https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cp_5bID_756a_53f7_5d:1）の記述例は「\p[2]3人めが喋る。\p[3]4人めが喋る。」。
- **開発者**: 持ち主の spec が居ない。未着手の `popup-menu-residue` の brief の項目 9 は「`char{n}`（n≧2）を `ghost-shell-balloon-switch` 以降の多キャラクター対応へ」と書いたが、渡し先は完了済みで、今どの spec も持っていない。

## Current State

- 窓の数を決める所が 0 と 1 に固定されている: `crates/areka/src/emo2_boot/mod.rs` の `derive_scopes()` は `vec![0, 1]` を返すだけ（コメントは「M1 受容トレードオフ」）。
- 3 人目を想定しない検査が 2 か所ある: `crates/areka/src/input_events/mod.rs` の `char_scope` と、`crates/areka/src/menu/captions.rs` の n≧2 の扱い（どちらも `debug_assert!(scope <= 1, …)`）。メニュー側は `UNQUERIED_POPUPMENU_RESOURCES` に `char*.popupmenu.visible`（n≧2）を「聞かない資源」として登記してある。
- 既にできている部分:
  - placement: `crates/areka/src/placement/config.rs` の `detect_scopes` は、起票の時は `char_scope_of` で `char{n}.` 接頭のキーから scope n を見つけていた。2026-10-18 の今は scope 0・1 しか返さず、`char_scope_of` は消してある（末尾の「2026-10-18 `areka-P0-emily-ghost-verification` からの申し送り」）。`placement/source.rs` は `char{n}.name` を窓の題に使う。`placement/measure.rs` も scope≧2 の分岐を持つ。
  - バルーン: `crates/areka-emo-present/src/balloon.rs` は scope n（n≧2）の流用の連鎖（`balloonp{n}def` → `balloonk` → …）を正典どおりに持つ。
  - 台本: `crates/areka-parsers/src/sakura/decode.rs` は `\p[n]` と `\pN` を `SpeakerScope{n}` へ写す。
- つまり、読む側と描く側の部品は n≧2 を知っているのに、窓を作る入口が 2 つに絞っている。

## Desired Outcome

- `char{n}.*`（n≧2）を持つゴーストで、その数だけキャラクターの窓とバルーンの窓が立ち、`\p[n]` の台詞がその窓のバルーンに出る。
- 3 人目以降の窓も、ドラッグ・位置の記憶・右クリックメニュー・当たり判定が 1 人目・2 人目と同じに動く。
- 説明書の「3 人目からの窓は出ません」を消せる。

## Approach

- 窓の数の導き方を 1 か所にする。今は emo2_boot の `derive_scopes` と placement の `detect_scopes` が別々に導いている（`derive_scopes` のコメントが「導出の二元性」と書いている）。placement の実結果を起動の側へ渡して、同じ答えを使う形を設計で決める。
- 2 人までを前提にした検査（`debug_assert!`）を外し、n≧2 の分岐を実際に通るテストで押さえる。
- メニューの `char*.popupmenu.visible`（n≧2）を、3 人目以降の窓が出るのに合わせて聞く側へ移す。

## Scope

- **In**:
  - 窓の数の導き方の一本化（emo2_boot と placement）。
  - キャラクター窓・バルーン窓の生成と片付け（ゴーストの切替と終了を含む）。
  - `input_events` のスコープの扱い・右クリックメニューの n≧2（`char*.popupmenu.visible`）。
  - 位置の記憶（`placement/persist.rs`）と復元が n≧2 で効くこと。
  - 決定論のテスト（偽の境界で 3 人構成を組む）と、実機の確かめ（3 人以上の検体）。
  - 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `char*.popupmenu.visible` の行と、`dist/README.txt` の既知の制限の 1 行。
- **Out**:
  - 複数のゴーストを同時に出すこと（roadmap「予約」の多重ゴースト）。
  - `\![set,sticky-window,…]`・`\![set,zorder,…]` の 3 人目以降の組み合わせ（窓の重なり順の spec の領分。窓が出た後に効くかは確かめるだけ）。
  - `*.popupmenu.type` の「省略した形」（正典が中身を定めていない・`popup-menu-residue` の項目 9 の残り）。

## Boundary Candidates

- 窓の数を導く 1 か所（placement の答えを起動の側へ運ぶ形）。
- 窓を作る・消す入口（emo2_boot の結線）。
- ポインタとメニューのスコープの扱い（input_events・menu）。

## Out of Boundary

- 合成と文字の層の中身（emo-present・emo-text）は n を引数に受けるだけで、本 spec は変えない見込み。変える必要が出たら止めて報告する。
- 窓どうしの重なり順の仕組み（`zorder-chain-residue`・`zorder-property`）。

## Upstream / Downstream

- **Upstream**: 完了 `window-placement`（`detect_scopes`）・完了 `emo2-boot`・完了 `kero-balloon`（scope≧2 のバルーンの流用）・完了 `popup-menu-minimal`。
- **Downstream**: `popup-menu-residue`（項目 9 の `char{n}` の部分を本 spec が引き取る）・`zorder-property`（3 人目以降の窓を重なり順の対象に含める）。

## Existing Spec Touchpoints

- **Extends**: 完了 `emo2-boot` の `derive_scopes`（M1 の 2 スコープ固定）と、完了 `window-placement` の `detect_scopes`。
- **Adjacent**: `popup-menu-residue`（`menu/captions.rs`）・`shell-balloon-frame-align`／`balloon-canon-residue`／`shell-companion-balloon`（どれも `emo2_boot` を触る）・`mouse-drag-events`（`input_events/mod.rs`）。

## Constraints

- 1 ファイル 1,000 行以下。`emo2_boot/mod.rs` は 870 行台なので、足す分は兄弟ファイルへ出す。
- テストは実装と同じフォルダの兄弟ファイルへ。常時のテストは x64 と偽の境界で回す。
- ログの無い失敗の経路を作らない。実機の確かめの根・検体・一時フォルダはワークツリーの `target\` の下だけ。

## 2026-10-04 棚卸㉑で起票

- **出どころ**: roadmap「覚え書き」の「3 人目以降のキャラクターの窓」（10-02 登記）。説明書の既知の制限の 1 行も同じ件。
- **規模**: M〜L（14〜20 タスク）。20 を超えそうなら、メニューの n≧2 を `popup-menu-residue` へ戻す。
- **前提**: `emo2_boot` の列の順番待ち＝`shell-balloon-frame-align` の後、`balloon-canon-residue`・`shell-companion-balloon` と触るファイルを照合してから並べる。
- **触るファイル**: `crates/areka/src/emo2_boot/{mod.rs, frame/attach.rs}` と兄弟・`crates/areka/src/input_events/mod.rs`・`crates/areka/src/menu/captions.rs`・`crates/areka/src/placement/{mod,config,source,measure,spawn,persist}.rs`・`doc/ukadoc-coverage/ledger/shiori.toml`・`dist/README.txt`。
- **共有しうる相手**: `emo2_boot` を触る spec 全般・`mouse-drag-events`（`input_events/mod.rs`）・`popup-menu-residue`（`menu/`）・`dist/README.txt` を触る配布の spec。
- **議題**:
  1. 窓の数を何から導くか（ゴーストの descript の `char{n}.*`／シェルの descript の `char{n}.*`／サーフェスの有無）。今の `detect_scopes` は ghost と shell の両方の `char{n}.` を見る。
  2. 3 人以上いる検体の入手（再配布の条件の明確なもの・`vendors/sample_ghost/` の決まりに従う）。
  3. `popup-menu-residue` の項目 9 のうち `char*.popupmenu.visible`（n≧2）を本 spec で引き取るか。


## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: M〜L（14〜20 タスク）。変わらず。切らない。
- 前提の状態: 未。`emo2_boot` の結線の列で `balloon-font-file`（C4）→ `balloon-canon-residue` ∥ `shell-companion-balloon` の後。加えて、新しく起票されたバグ `char-position-save-on-exit` が同じ位置の記憶（`placement/persist.rs`・`placement/follow/drag_follow.rs`）を触る＝あちらが先に着地すれば、3 人目以降の位置の記憶も「終了で書く」の形の上に載る。
- 崩れた前提／古くなった位置:
  - 窓の数を 0・1 に固定する `derive_scopes`（`emo2_boot/mod.rs`）の呼び手は 2 か所＝起動の手順 1 と、シェル・バルーンの着替えの `emo2_boot/switch_assets.rs`。**後者が触るファイルに漏れていた**。
  - `emo2_boot/mod.rs` は 883 行（起票時の 870 台から増えた）。足す分は兄弟ファイルへ出す方針のまま。
  - `mouse-drag-events` が `input_events/drag.rs`（ドラッグの知らせ）を足した。スコープは `char_scope` から取るので、`char_scope` の `debug_assert!(scope <= 1, …)` を外せば 3 人目のドラッグも通る＝`drag.rs` 自体は触らない見込み。メニューの側の `debug_assert!`（`menu/captions.rs`）も起票時のまま。
  - C3 で `placement/` に入ったのは `#[allow(dead_code)]` の注記の外しだけ（`config.rs`・`measure.rs`・`persist.rs`・`source.rs`・`spawn.rs` ほか）。`detect_scopes`・`char_scope_of` の形は変わらない。
- 触るファイル（並走の照合用）:
  - `crates/areka/src/emo2_boot/{mod.rs, switch_assets.rs, frame/attach.rs}` と兄弟
  - `crates/areka/src/input_events/mod.rs`・`crates/areka/src/menu/captions.rs`
  - `crates/areka/src/placement/{mod,config,source,measure,spawn,persist}.rs`
  - `doc/ukadoc-coverage/ledger/shiori.toml`・`dist/README.txt`
  - 共有しうる相手（増えた分）: `placement-measure-bake-once` の案 A（`placement/mod.rs`・`measure.rs`・`emo2_boot/mod.rs`）・`char-position-save-on-exit`（`placement/persist.rs`）。
- 議題（答えで作業が変わるものだけ）: 起票時の 3 つのまま。
- 見つけた穴: 触るファイルの一覧に `emo2_boot/switch_assets.rs` が無かった（上）。


## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- 前提の変化:
  - `char-position-save-on-exit` が着地した（10-08）。位置の記憶は「並べ終えた時点で、記憶に無い窓の位置を書く」形になった（`crates/areka/src/placement/persist.rs`・642 行）。書く関数はスコープの番号を引数に取るので、3 人目以降もそのまま載る見込み。
  - 窓の数を 0・1 に固定する `derive_scopes`（`crates/areka/src/emo2_boot/mod.rs`）と呼び手 2 か所（起動・`emo2_boot/switch_assets.rs`）、2 人までを前提にした検査 2 か所（`input_events/mod.rs` の `char_scope`・`menu/captions.rs`）は起票のまま。
  - 3 人いる検体が手に入った: `vendors/sample_ghost/emily4.nar`（`char2.name,Emilio`・`char2.seriko.defaultsurface,200`。CC BY-NC 4.0 なので配布物には入れない）。検体の登記は `emily-ghost-verification` が行う＝議題 2 はそちらの着地で解ける。
- 触るファイル: `crates/areka/src/emo2_boot/{mod.rs, switch_assets.rs, assets.rs, frame/attach.rs}` と兄弟・`input_events/mod.rs`（571）・`menu/captions.rs`（302）・`placement/{mod,config,source,measure,spawn,persist}.rs`・台帳 `shiori.toml`・`dist/README.txt` の「3 人目からの窓は出ません」の行。
- 規模: 14〜20 タスク（変わらず）。
- 先に要るもの: 働きの上では無し（検体は `emily-ghost-verification` の登記の後だと楽）。ファイルの重なりは次のとおり。
  - `balloon-canon-residue`（`frame/attach.rs`・`placement/config.rs`）・`balloon-font-file`（`frame/attach.rs`）。
  - `mcp-reload`（`emo2_boot/mod.rs`）・`placement-measure-bake-once`（`emo2_boot/mod.rs`・`placement/{mod,measure}.rs`）・`dpi-realign-remembered-chain`（`placement/`・着手の前に照合）。
  - `popup-menu-residue`（`menu/captions.rs`）・`shell-companion-balloon`（`switch_assets.rs`・向こうが「一度に替える」を選んだ場合だけ）。
- 優先度の区分: C（ukadoc の `\p[2]` 以降の拾い残し。えみりは 3 人なので、`emily-ghost-verification` の結果しだいで開発者の依頼の続きになりうる）。
- 要件定義のモデル: Fable（窓の数の導き方を、起動・配置・入力・メニューの 4 か所で揃える）。
- 分割の案: なし（20 を超えそうなら、起票のとおりメニューの n≧2 を `popup-menu-residue` へ戻す）。
- 見つけた穴・古くなった記述:
  - 触るファイルの一覧に `emo2_boot/assets.rs` が無かった。最初に出す面の番号を「スコープ 0 なら 0・それ以外は 10」の決め打ちで決めている所で、descript の `char*.seriko.defaultsurface`（`sakura.`・`kero.` も）はどこも読んでいない。同じ 10 の決め打ちは `placement/measure.rs` にも在る。
  - `emo2_boot/mod.rs` は 912 行・`placement/mod.rs` は 902 行＝足す分は兄弟ファイルへ出す。

## 申し送り（2026-10-17・`areka-P0-move-canon` の要件ディスカッションから）

- `move-canon` の `\![move]`（動かす窓・基準のスコープの番号）と、`\![execute,resetwindowpos]`／メニューの「シェル位置初期化」の並べ直しは、スコープ 0・1 の窓で確かめる。3 人目以降の窓を足すときは、その窓も動かす・基準にする・並べ直すことを本 spec の要件に入れて確かめる。

## 2026-10-18 `areka-P0-emily-ghost-verification` からの申し送り

- 窓の scope を 0・1 に絞った（同 spec のタスク 3.1・commit `aa8de76b`・同 spec 要件 4.7・6.7）。`crates/areka/src/placement/config.rs` の `detect_scopes` は `char{n}.`（n≧2）の鍵から scope を足さず、`char_scope_of` は消した。上の「既にできている部分」の placement の行と「議題 1」の「今の `detect_scopes` は ghost と shell の両方の `char{n}.` を見る」は、この時点では成り立たない。完了 `window-placement` の設計 DD6・テスト T-C3 を上書きした記録は `doc/COMPAT_ARCHITECTURE.md` §8 の【上書き】の行「`char{n}.`（n≥2）の鍵を持つゴーストの窓の数」。
- 3 人目からの窓を作るときに見直すもの:
  - 期待を書き替えたテスト 3 本: `placement/config.rs` の `char_n_prefix_does_not_add_scope_n`、`placement/config_limit_tests.rs` の `build_placement_config_keeps_canonical_defaults_for_all_scopes`、`placement/reseed_tests.rs` の `new_offset_and_alignment_reach_the_char_window_parts`。
  - 足したテスト 4 本（「3 人目の窓は作らない」「`\p[2]` は読み捨てて会話を続ける」を前提にしている）: `placement/placement_char_clamp_tests.rs`、`input_events/input_events_char_clamp_tests.rs`、`menu/trigger_wired_tests.rs` の `a_right_click_on_every_emily_shaped_window_builds_a_menu_without_panic`、`emo2_boot/spine_third_scope_talk_tests.rs`。
  - `debug_assert!(scope <= 1)` の 2 か所: `input_events/mod.rs` の `char_scope` と `menu/captions.rs` の `visible_resource_for`。
- 網羅台帳の 2 行を縮退へ動かし、宛先の欄は空のまま残した: `doc/ukadoc-coverage/ledger/assets.toml` の `char*.name` と `ledger/sakura-script.toml` の `\p[ID番号]`。本 spec が `doc/ukadoc-coverage/roadmap-draft.md` の `[[spec]]` に載ったら、この 2 行の宛先を本 spec にする（載る前に書くと台帳の検査が赤になる）。
### 2026-10-18 追記: 3 人目の文字が溜まり続ける疑い（`areka-P0-emily-ghost-verification` の完了時の棚卸）

- 3 人目からの窓が無い今は、`\p[2]` の後の文字が文字の層で「装着先（予約スロット）が未解決」の actor として溜まるだけで捨てられない（`crates/areka-emo-text/src/actor_present.rs` の warn!「状態を蓄積し描画をスキップして次フレームで再試行する」）。えみりの実機の走行で 1 件ずつ出た（`.kiro/specs/completed/areka-P0-emily-ghost-verification/verification.md` の崩れた所 2）。
- 長く動かしたときに増え続けるかはまだ測っていない。3 人目の窓を出せば溜まらなくなるので本 spec の持ち場だが、窓を出す前に「装着先が無い scope の文字は捨てる」で止めるかを、要件の段で決める。
- 起票の理由: 確かめるのに長い実機の走行が要る（完了時の棚卸の起票の条件 4）。

## 2026-10-18 棚卸㉗の再測定（main 2d86dbff）
- 前提の変化: 10-18 の 2 つの申し送りの後、触るファイルのソースは変わっていない。
- 棚卸㉗の振り分け: 最初に出す面の決め打ち（棚卸㉓の「見つけた穴」・descript の `sakura.`・`kero.`・`char*.seriko.defaultsurface` を読まない）は、新しい spec `descript-window-keys`（v0.1.0）が持つ。そちらが 3 つの鍵を読み、起動・切り替え・リロードの最初の面と大きさの測り（`crates/areka/src/emo2_boot/assets.rs`・`placement/measure.rs`）を直す。この spec は、3 人目からの窓を作るときに、その値をスコープ 2 以降へ使うだけになる（えみりの `char2.seriko.defaultsurface,200`）。
- 触るファイル: 棚卸㉓のまま。`emo2_boot/assets.rs`・`placement/measure.rs` は、`descript-window-keys` の後なら決め打ちの書き換えが要らない。
- 規模: 14〜20 タスクのまま（最初の面の分は向こうへ）。
- 重なり（足す分）: `descript-window-keys`（同じ 2 ファイル）。
- 版: いつかのまま。
- 優先度の区分: C のまま。要件定義のモデル: Fable のまま。
- 古くなった記述: 棚卸㉓の「触るファイルの一覧に `emo2_boot/assets.rs` が無かった（最初の面）」は `descript-window-keys` へ移った。

> **2026-10-28 `/kiro-discovery`（ノベルゲーム基盤）の申し送り**: 新しい `shell-multi-compose`（ノベルゲーム基盤の段）が、1 つの舞台の窓に 3 体以上の役者のシェルを重ねる。「窓の数の導き方を 1 か所にする」と同じ根なので、どちらが 3 人目からの土台を持つかを、先に着手する方の要件の段で決める（`doc/ideas/novel-platform.md`）。

## audit-emo2-boot-frame からの申し送り（2026-11-21）

`audit-emo2-boot-frame` の範囲の外で見つけた件（`.kiro/specs/completed/audit-emo2-boot-frame/research.md` の 6 節ア）。

- **ア**: `crates/areka-placement/src/config.rs` の `detect_scopes`（窓の scope を作る入口）に `i32::MAX` の上限を置く。向こうは窓の側（`crates/areka-runtime/src/target_map.rs` の `window_scope`）に上限を 1 つの関数として置き、範囲の中の 9 か所をそこへ通した＝窓の scope が `i32::MAX` を越える窓は `warn!` を残して読み飛ばす。この spec で scope を増やすと、その上限に初めて届きうる。入口側の上限と、窓の側の `window_scope` を同じ決めにそろえること。

## 2026-12-04 えみりの実機の確かめ（main `48fdff2d`）と v0.2.0 への編入

### 版と並び

- 版: **v0.2.0**（いつかの段から移した）。区分: A。要件定義のモデル: Fable のまま（窓の数の導き方を、起動・配置・入力・メニューの 4 か所で揃える）。
- 並び: `multi-ghost-runtime` の後（同じ窓の結線＝`crates/areka-runtime`・入力の結線＝`crates/areka-input` の `MouseWiring`・位置の記憶を、向こうがゴーストごとの集まりへ作り替える。3 人目の窓はその形の上に載せる）。`windows-rs-migration` の前（向こうは全部のクレートを入れ替える）。入るウェーブは次の棚卸で、C33〜C35 の spec と触るファイルを突き合わせて決める。
- `shell-multi-compose`（v0.5.0）との土台の持ち分: こちらが先に着手するので、3 人目からのキャラクター窓の土台（窓の数を 1 か所で導く形）はこの spec が持つ。向こうはその上に 1 つの舞台の窓へ役者を重ねる形を載せる。

### 実機で見たこと（えみり＝`vendors/sample_ghost/emily4.nar`・`char2.name,Emilio`・`char2.seriko.defaultsurface,200`）

- 走らせ方: debug 版の `areka.exe` に `--install <emily4.nar の絶対パス> --option callghost`。置き場の根と記憶はワークツリーの `target\char3-verify\` の下（`AREKA_ROOT`・`AREKA_PROFILE_DIR`）。SHIORI は `yaya.dll`（32 ビット）＝i686 の `areka-shiori-host` を `tools/sync-helpers.ps1` で隣へ置いた。
- **3 人目（Emilio）の窓もバルーンも出ない**。えみりの `OnFirstBoot` の台本は `\p2`・`\p3`・`\p[2]` を何度も使う（自己紹介の会話の半分がエミリオの台詞）。
  - 面: `\p[2]\s[214]` に対して `ERROR areka_emo_present::presenter::show: apply(ShowSurface): 未装着ターゲット target_id=TargetId(4) surface_id=214` が 0.1 秒ごとに続いた（SERIKO の動きの各コマが毎回同じ ERROR になる）。
  - 文字: `WARN areka_emo_text::actor::present: actor の装着先（予約スロット）が未解決——状態を蓄積し描画をスキップして次フレームで再試行する actor=2`（10-18 の追記の「溜まり続ける疑い」と同じ記録）。
  - 会話そのものは止まらずに最後まで進んだ（`talk 完了——定常運転へ復帰`）。
- MCP の `sakurascript` で `\0\s[0]エミリです。\1\s[10]テディだよ。\p[2]\s[200]エミリオです。\e`（strict）: エラーの記録に `apply(ShowSurface): 未装着ターゲット target_id=TargetId(4) surface_id=200` が 4 件。`dump_surface`／`dump_balloon` の `scope=2` は `NG:No such scope in this ghost`。
- MCP の `check_script` は同じ台本に `OK:0 diagnostics`＝「3 人目の台詞は出ない」ことを書き手に知らせない。

### 今のファイルの場所（クレートを割った後・起票時の `crates/areka/src/{emo2_boot,placement,input_events}` は移った）

- 窓の数を 0・1 に固定: `crates/areka-runtime/src/lib.rs` の `derive_scopes`（呼び手は同じファイルの起動と `crates/areka-runtime/src/switch_assets.rs`）。
- 配置の scope の導き: `crates/areka-placement/src/config.rs` の `detect_scopes`（`char{n}.`〔n≧2〕の鍵から scope を足さない）。
- 2 人までを前提にした検査: `crates/areka-input/src/lib.rs` の `char_scope`（`debug_assert!(scope <= 1, …)`）・`crates/areka/src/menu/captions.rs` の `visible_resource_for`（同）と `UNQUERIED_POPUPMENU_RESOURCES`。
- 窓の側の scope の上限: `crates/areka-runtime/src/target_map.rs` の `window_scope`（11-21 の申し送りア）。
- 「3 人目の窓は作らない」を前提にしたテスト: `crates/areka-placement/src/placement_char_clamp_tests.rs`・`crates/areka-placement/src/config.rs` の `char_n_prefix_does_not_add_scope_n`・`crates/areka-placement/src/config_limit_tests.rs`・`crates/areka-placement/src/reseed_tests.rs` の `new_offset_and_alignment_reach_the_char_window_parts`・`crates/areka/src/menu/trigger_wired_tests.rs`・`crates/areka/src/runtime_tests/spine_third_scope_talk_tests.rs`。10-18 の申し送りの `input_events_char_clamp_tests.rs` は今は見当たらない（要件の段で中身の行き先を確かめる）。
- 説明書: `dist/README.txt` の「キャラクターが 3 人以上いるゴーストでは、3 人目からの窓は出ません。」の行。

### 議題に足すもの（答えで作業が変わるもの）

4. descript に `char{n}` の無い scope を名指す台本（えみりの `\p3\s[-1]`＝`char3` は無い）をどう扱うか。窓を作らず読み捨てるか、名指された時点で窓を作るか（ukadoc の `\p[ID番号]` と SSP の振る舞いを測ってから）。
5. 窓が無い scope への面の指令を、0.1 秒ごとの ERROR で残し続けるか（窓を出せば今の件は消えるが、議題 4 で読み捨てを選ぶなら記録の水準と回数を決める）。
6. `check_script` に、窓の無い scope を名指す台本への知らせを足すか（議題 4 の答えしだい）。
