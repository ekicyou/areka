# Design Document: composite-shell

## Overview

**Purpose**: シェルの作者が、ほかのシェルのファイルを書き換えずに、そのサーフェスを自分の `surfaces.txt` から借りられるようにする。
**Users**: シェルの作者（派生・組み合わせ）、台本の作者（名前で表情を呼ぶ）、SHIORI の作者（番号から同じ絵へ戻る）。
**Impact**: 読み込みのときに、借りたサーフェスを 1 つの `Shell` へ取り込む。後ろの「今のシェルは 1 つ」という仕組みは変えない。変えるのは、絵の置き場・着せ替え・重なりの順・色空間の 4 つを「シェルに 1 つ」から「借り口ごと」に引けるようにする所である。

### 着せ替えの番号の分け方

設計の全体に効く決めは、着せ替えの番号の扱いである。着せ替えの番号を「アニメーションの番号」と「着せ替えの鍵」に分ける。相手のアニメーションの番号は変えずに取り込み（8.5）、相手の着せ替えの番号には、借り口ごとに重ならない鍵を割り当てる。スコープの着せ替えは、今と同じ 1 つの `BindSet` に全部の借り口の鍵を入れて持つ。

- 自前と相手の 10 番は鍵が違うので、互いを点けない（8.4・11.5）。
- 入れ子のサーフェスは、自分の借り口の鍵で判定される（8.18）。合成の段に「出どころの切り替え」は要らない。
- `\s` で出どころが替わっても集合は変わらない（8.3・8.11）。
- 合成シェルでないシェルでは、鍵とアニメーションの番号が等しい（12.1）。

### Goals
- 段 1（要件 1〜9・12〜14）だけで出荷と確かめができ、段 2（10・11）は型を作り直さずに足せる。
- 合成シェルでないシェルは、今の計算の道をそのまま通る。
- 相手が欠けても、起動・切り替え・読み直しが通る。

### Non-Goals
- 要件の Boundary Context の Out of scope に挙げたもの。
- 相手を動作の途中で足す入口（決め 7）。
- `actor-enter` のしまい先。この設計は、しまう中身の型だけを決める。
- イベントとプロパティの送り手（`dressup-change-events`・`currentghost-property-others`）。

## 言葉

| 語 | 意味 | 型 |
|---|---|---|
| 相手 | 要件の定義のとおり。フォルダ 1 つ | `LocatedShell` |
| 借り口 | （借りる側のシェルと側, 相手のフォルダ, 相手の側）の組。1 つの相手を両側から借りれば 2 つになる。要件の「出どころ」は、借り口で表す | `LenderId`（`0` は合成シェル自身） |
| 絵の組 | 相手のフォルダ 1 つに 1 つ。絵は借り口が違っても共有する | `SetId`（既存） |
| 着せ替えの鍵 | `BindSet` に入れる番号。自前はアニメーションの番号と同じ、相手は割り当てた番号 | `u32` |

## Boundary Commitments

### This Spec Owns
- `surfaces.txt` の新しい書き方（頭の無い `surface.alias`・相手を指す行き先・まとめ書き・相手を指す見出しと `element`）の読み。
- 相手を探す決まりと、相手を 1 つの `Shell` へ取り込む段。
- 借り口の表 `Lenders`（番号・絵の組・色空間・重なりの順・着せ替えの鍵の対応）。
- 借り口が 2 つ以上あるときの着せ替えの当て方・覚え方・一覧の値。
- 相手が欠けたときの、測り・切り替え・読み直しの動き。

### Out of Boundary
- 着せ替えをアクターの名札でしまうこと、イベントとプロパティの送信、メニューの表示。
- 「借りないで」の印の読み（`ghost-material-metadata`）。足す所は `find_lender` の 1 か所。
- 分けた `surfaces*.txt`（`shell-surfaces-split-files`）。相手の読みも同じ読み手を通すので、着地すれば相手にも効く。
- 劇の入れ物の判定（`play-package`）。`ShellHome` に種類を足す形で受ける。

### Allowed Dependencies

依存は左から右の向きだけとする。

`areka-parsers` → `areka-emo-atlas` → `areka-emo-compose` → {`areka-emo-present`, `areka-seriko`} → {`areka-placement`, `areka-emo-text`} → `areka-runtime` → `areka-session` → `areka`（`areka-ghost` は `areka-parsers` より後、`areka-runtime` より前。`areka-placement` は `areka-ghost` に依存しない）

- `areka-emo-present` は `areka-ghost` に依存しない。相手を探す口は trait `ShellLocator` で受け、`areka-ghost` を知る `areka-runtime` が実装する。`areka-placement` は `&dyn ShellLocator` を引数で受ける。
- `areka-seriko` は `areka-emo-present` に依存しない。共有する `Lenders` は `areka-emo-compose` に置く。
- 新しい外部クレートは足さない。

### Revalidation Triggers
- `Lenders`・`LentKeys`・`ScopeDress` の形の変更（`actor-enter`・`shell-multi-compose`・`dressup-change-events`・`popup-menu-shell-look`）。
- `ElementPath` の欄の追加（`shell-surfaces-split-files`・`keyframe-definition`・`surface-overflow-draw`）。
- 読み込みの入口の引数（`puppet-shell`・`shell-surfaces-split-files`）。
- 番号の割り当ての式（作者向けの文書と、`surface.num` を返す spec）。

## Architecture

### 今の作りで変えない所
- 読み込みの入口は `load_shell_target_with` の 1 本で、測り・起動・切り替え・`--offline-dump` が共有する。
- `areka-emo-atlas` は、フォルダと透過の設定が違う `SurfaceSet` を何組でも焼ける。焼き方は変えず、記録の水準と欄、焼けなかった絵の組を返す欄（`BakeResult::error_sets`）だけを変える。
- サーフェスの表・SERIKO の表・表示先は、シェルに 1 つのままとする。

### 全体の形

```mermaid
graph TB
    Parser[parsers lender lines]
    Locator[ShellLocator]
    Finder[ghost find_lender]
    Weave[present weave]
    Lenders[compose Lenders and LentKeys]
    World[EmoWorld]
    Dress[seriko lent dress]
    Measure[placement measure]
    Assets[runtime assets]
    Parser --> Weave
    Finder --> Locator
    Locator --> Weave
    Weave --> Lenders
    Lenders --> World
    Lenders --> Dress
    World --> Measure
    World --> Assets
    Dress --> Assets
```

採った形は research.md の案 C（読み込みのときに畳む）である。案 A は 1,000 行の目安を超え、案 B は「今のシェルは 1 つ」を崩す。

### 主な決め

| 番号 | 決め | 理由 |
|---|---|---|
| D1 | 取り込みは `areka-emo-present` の新しいファイルに置き、合成シェルのときだけ通る | 合成でないシェルの道を変えない |
| D2 | 探す口は関数を渡す形（6.2 の案 1）。読み込みは名前だけを渡し、フォルダを受け取る | 依存の向きを保ち、テストで差し替えられる |
| D3 | 絵の組は `ElementPath` と `region` のファイル名に借り口を持たせて見分ける（6.3 の案 1）。`import` の絵は、そのアニメーションの借り口で引く | 並べ替えや入れ子の持ち込みの後も、絵の持ち主が一緒に動く |
| D4 | 着せ替えは鍵の空間を 1 つにし、受けた時に全部の借り口へ当てる（6.4 の案 3 を 1 つの集合で持つ形）。加えて、操作の結果を名前でも覚える | 合成でないシェルは今と同じ計算になる。名前の控えは 8.1・8.10 に要る |
| D5 | 相手の相手（5.11）は「借り口の表」と「鍵の表」を番号で指し合うグラフで持つ | 輪があっても有限の大きさで止まり、戻る参照だけを断れる（7.7） |
| D6 | 色空間は、葉を合成の色空間へ直すときに絵ごとに選ぶ | 今も重ねる前に直している。混ぜた後の計算は 1 つの色空間で済む |
| D7 | 番号は借り口ごとに 1,000,000 の幅を取る | 相手の番号が増えても、ほかの番号がずれない |

### Technology Stack

| Layer | Choice | 役目 | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全部 | 依存の追加なし |
| 絵の読み | 既存の `ElementDecoder`（WIC・`image`） | 相手の絵の読み | 変更なし |

## File Structure Plan

行数は 2026-12-27 の `main`（30f9eab82）で数えた。「段」は、その変更が要る最初の段である。テストは `structure.md` の決まりどおり、各ファイルの兄弟 `<stem>_tests.rs` に置く。

### 新しいファイル

| ファイル（`crates/` の下） | 責務 | 段 |
|---|---|---|
| `areka-parsers/src/shell/lender.rs` | 相手を指す型と、欄・見出しの読み（純粋） | 1 |
| `areka-parsers/src/package/bind_overlay.rs` | 2 つの `ScopeBinds` を重ね、上の値を勝たせる純粋な関数 | 1 |
| `areka-ghost/src/catalog_lender.rs` | 相手のフォルダを探す（要件 2 の順） | 1 |
| `areka-emo-compose/src/lenders.rs` | 借り口の表 `Lenders` と `EmoWorld` へ載せる口 | 1 |
| `areka-emo-compose/src/lent_keys.rs` | 鍵の表 `LentKeys` と、要件 3.2 の順の解決 | 1 |
| `areka-emo-compose/src/surface_renumber.rs` | 読み直し・切り替えでの番号の引き継ぎ | 1 |
| `areka-emo-present/src/shell_target_issue_log.rs` | `shell_target.rs` から移す記録の写し 3 本（中身は変えない） | 1 |
| `areka-emo-present/src/shell_locator.rs` | `ShellLocator`・`ShellHome`・`LocatedShell`・`ShellSource` | 1 |
| `areka-emo-present/src/shell_weave.rs` | 取り込みの入口と、使うサーフェスのたどり | 1 |
| `areka-emo-present/src/shell_weave_read.rs` | 相手 1 つの読み（`surfaces.txt`・`alias.txt`・`descript.txt`・画像の一覧） | 1 |
| `areka-emo-present/src/shell_weave_number.rs` | 番号と着せ替えの鍵の割り当て（純粋） | 1 |
| `areka-emo-present/src/shell_weave_copy.rs` | 借りたサーフェスを、番号を直して 1 つの `Shell` へ写す | 1 |
| `areka-emo-present/src/shell_weave_tables.rs` | 借り口の表と鍵の表を、読んだ相手から組む | 1 |
| `areka-emo-present/src/shell_weave_sets.rs` | 取り込んだ `Shell` を絵の組ごとの焼く一覧へ分ける | 1 |
| `areka-emo-present/src/shell_weave_log.rs` | 相手ごとの記録 | 1 |
| `areka-emo-present/src/shell_weave_override.rs` | 上書きの見出し | 2 |
| `areka-emo-present/src/shell_weave_picture.rs` | `element` の欄の `シェル:名前` の指す先を決め、写した先の欄へ直す | 2 |
| `areka-emo-present/src/shell_weave_override_log.rs` | 上書きの記録（当てられない見出し・中に書かれた誤り） | 2 |
| `areka-seriko/src/bind_lent.rs` | 借り口が在るときの着せ替えの表・当て方 | 1 |
| `areka-seriko/src/bind_restore.rs` | 読み直しの前の着せ替えを名前へ直し、同じ借り口へ戻す（要件 8.16） | 1 |
| `areka-seriko/src/bind_list.rs` | 着せ替えの一覧の値（要件 9） | 1 |
| `areka-seriko/src/state_dress.rs` | `ScopeStates` の子。名前の控えと、最後に出した借り口 | 1 |
| `areka-runtime/src/shell_carry_dress.rs` | 読み直しで戻す着せ替えの控えと、戻す分・落とす分の決め | 1 |
| `areka-runtime/src/shell_locator.rs` | `ShellLocator` を `BasewareRoots` で実装する | 1 |
| `doc/composite-shell.md`（根の `doc/`） | 作者向けの文書 | 1・2 |

### 変えるファイル

| ファイル（`crates/` の下・今の行数） | 変えること | 段 |
|---|---|---|
| `areka-parsers/src/shell/decode.rs`（885） | 頭の無い `surface.alias` と相手つきの行を `lender.rs` へ渡す分岐だけ。段 2 で見出しの分岐 | 1・2 |
| `areka-parsers/src/shell/model.rs`（860） | `ElementPath` に借り口の欄。`CollisionRegion.file` を `ElementPath` へ。`AliasOwner::Shared` | 1 |
| `areka-parsers/src/shell/{parse,mod}.rs`（88・131） | `ShellText.lent`・公開の並び | 1 |
| `areka-parsers/src/shell/boxes.rs`（127） | 上書きのブレスの中の箱を捨てずに運ぶ | 2 |
| `areka-parsers/src/package/{resolve_bind,mod}.rs`（328・46） | `read_bindgroup_defaults` を公開する | 1 |
| `areka-parsers/src/package/resolve_shell.rs`（231） | `points_outside` を `pub` にする | 1 |
| `areka-emo-atlas/src/{animated,clip,lib}.rs`（265・234・384） | 借りた絵の崩れは、読んだファイルのパスを添えて `debug!` にする。`BakeResult::error_sets` で、焼けなかった絵の組を返す | 1・2 |
| `areka-ghost/src/{catalog_shells,lib}.rs`（213・−） | `find_shell` の「エイリアス → ゴーストの中」を `pub(crate)` の `find_own_shell` に分け、`find_lender` と共有する。公開の並び | 1 |
| `areka-ghost/src/catalog_roots.rs`（605） | `pub(crate)` の `root_key` を `pub` にする | 1 |
| `areka-emo-compose/src/world.rs`（581） | `build_with` が空の `Lenders` を置く。`asset_space` を組ごとの値で返す口 | 1 |
| `areka-emo-compose/src/surface_keys.rs`（52） | `Shared` の表と `LentKeys` を持つ | 1 |
| `areka-emo-compose/src/{atlas_bind,import,hit_mask}.rs`（276・318・117） | 絵を借り口の組で引く。`region` のマスクは、同じフォルダを読む借り口の間で共有する | 1 |
| `areka-emo-compose/src/{plan,plan_base,plan_order,bind_steps,nesting,nesting_step}.rs` | 着せ替えの判定を鍵で行う。重なりの順を段ごとに引く | 1 |
| `areka-emo-compose/src/{text_route,lib}.rs`（161・275） | 番号の引き継ぎを受ける。公開の並び | 1 |
| `areka-emo-compose/src/{budget,hit_import,outline_walk}.rs`（171・328・249） | 借りたサーフェスで走査の予算が尽きた記録を、相手のフォルダと相手での番号を書いた `debug!` にする。自前の「初めの 1 度」の `error!` には数えない | 1 |
| `areka-emo-compose/src/fold.rs`（659） | 借りたサーフェスの記録を分ける。`MAX_COPIED_LINES`・`body_lines`・`expand_targets` を公開する | 1 |
| `areka-emo-compose/src/{boxes,plan_issues}.rs`（464・93） | `BoxIssue`・`ShapeIssue` に `Hash` を付ける | 2 |
| `areka-emo-compose/src/bind.rs`（83） | `BindSet` の値を着せ替えの鍵として説明する（動きは同じ） | 1 |
| `areka-emo-present/src/shell_target.rs`（992） | 記録の写しを外へ移してから、取り込みの呼び出しと `ShellSource` を受ける入口を足す。増減で 992 行以下に保つ | 1 |
| `areka-emo-present/src/shell_target_regions.rs`（43） | 組ごとのフォルダで読む | 1 |
| `areka-emo-present/src/shell_target_digit_image.rs`（146） | 数字だけの `element` の決めを相手の読みと共有する。`シェル:名前` の欄の切り抜きの崩れを、指す先が決まってから合わせる | 1・2 |
| `areka-emo-present/src/shell_target_alias_file.rs`（51） | `alias.txt` の別名を混ぜるときに `LentText` の添字を進め、相手の読みと共有する | 1 |
| `areka-emo-present/src/{gpu_atlas,draw_nodes,offscreen,lib}.rs`・`presenter/{hub,target,show,looks,snapshot}.rs` | 葉の直し方を絵ごとに引く `LeafTones` | 1 |
| `areka-seriko/src/{table,table_combination,table_hover}.rs`（713・153・99） | `LoopAnimation.gate`（着せ替えの鍵）と、その比べ | 1 |
| `areka-seriko/src/{looper_bind,looper_start,looper_play,parts_drop,parts_walk,trigger,table_import}.rs` | `BindSet` と `BindsOn` を引く所だけ、`anim.id` を `anim.gate` へ | 1 |
| `areka-seriko/src/{bind,actor_bind}.rs`（594・123） | 借り口が在るときだけ `bind_lent.rs` へ分かれる | 1 |
| `areka-seriko/src/{state,state_hover}.rs`（919・138） | 欄 `dress` を 1 つ足す。写し `WornBinds` に名前の控えを含める | 1 |
| `areka-seriko/src/{resolve,shell_fallback,lib}.rs` | 鍵の解決を `SurfaceKeys` へ。番号の引き継ぎ。控えを読む口と、着せ替えを借り口ごとに戻す口 | 1 |
| `areka-seriko/src/{looper_trigger,actor_shell_arm,talk}.rs`（404・156・269） | 差し替えのときに、表示・文字の層・字の行き先の番号を同じ決め方で新しい番号へ替える | 1 |
| `areka-seriko/src/{actor,actor_scope,looper,looper_stage}.rs`（804・178・940・243） | `SerikoReplace` に名指しの既定の候補を足し、差し替えで入れ替える。着せ替えを戻す合図を受ける | 1 |
| `areka-emo-text/src/{state_route,actor_box}.rs`（−・699） | `SurfaceFallback` に番号の引き継ぎを持つ。箱の番号を差し替えで替える口 | 1 |
| `areka-placement/src/{measure,descript_window_keys,lib}.rs`（637・281・693） | 最初に出すサーフェス・欠けたときの大きさ・`ShellLocator` の受け渡し | 1 |
| `areka-runtime/src/{assets,switch_assets,scope_build,shell_box_assets,shell_carry,lib}.rs` | 探す口の受け渡し・失敗に数えない絵・番号と着せ替えの引き継ぎ・`naming_defaults` を `candidates_in` から作る。`lib.rs` に `shell_locator` の宣言を足す | 1 |
| `areka-runtime/src/frame/{switch,attach}.rs`（934・577） | 引き継ぎの材料を渡す。`switch.rs` に足すのは呼び出しだけ | 1 |
| `areka-runtime/src/frame/{scope_add,wiring}.rs`（633・459） | 開いているスコープの並びを資産の組み立てへ渡す。今のシェルの着せ替えの名前表を持つ | 1 |
| `areka-runtime/src/frame.rs`（613） | テストのファイルの宣言だけ | 1 |
| `areka-session/src/{ghost_session,shell_balloon_switch,runtime_boot}.rs`（778・483・263） | 根の並びを渡す。`runtime_boot.rs` は、増えた欄を読み飛ばすだけ | 1 |
| `areka-session/src/readonly.rs`（51） | 起動せずに終える絵の書き出しからも呼ぶので、記録の文を合わせる | 1 |
| `areka-placement/examples/window-placement.rs`・`areka-runtime/examples/overflow-probe/setup.rs`（498・124） | 変わった引数に合わせる | 1 |
| `areka/src/offline_dump/{mod,bind_spec}.rs`（312・107） | 探す口と、借り口を含む着せ替えの表 | 1 |
| `book/src/options-dump.md`（根の `book/`） | 借りるシェルの絵の書き出しでは、置き場の一覧と開発中のフォルダの登録を読むこと | 1 |
| `doc/compat-architecture.md`・`doc/README.md`・`doc/ukadoc-coverage/ledger/assets.toml` | 対応表・文書の一覧・`surface.alias` の行の記述 | 1・2 |

`crates/areka-kanade/src/schedule/events.rs` には触らない。この spec はイベントを足さない。

## Components and Interfaces

| Component | 層 | 役目 | 要件 | 契約 |
|---|---|---|---|---|
| 書き方の読み（`lender.rs`） | parsers | 欄・見出しを型へ | 1.1–1.8, 3.1, 3.4, 4.1–4.6, 10.3 | Service |
| `find_lender` | ghost | 相手のフォルダを探す | 2.1–2.10 | Service |
| `ShellLocator` | present・runtime | 探す口 | 2, 12.3, 12.5 | Service |
| `weave` | present | 取り込み | 5, 6.1–6.4, 7, 10, 11, 14 | Service |
| `Lenders` | compose | 借り口の表 | 5.1–5.4, 6, 8.5, 8.18 | State |
| `LentKeys` | compose | 鍵の解決 | 3, 4, 6.1 | Service |
| `SurfaceRenumber` | compose | 番号の引き継ぎ | 6.5, 6.6, 7.4 | Service |
| `LeafTones` | present | 絵ごとの色の直し方 | 5.4, 11.1 | Service |
| 借り口の着せ替え（`bind_lent.rs`） | seriko | 当て方 | 8 | Service・State |
| `dress_list` | seriko | 一覧の値 | 9 | Service |
| 最初に出すサーフェス | placement | 選び方と、欠けたときの大きさ | 3.8, 7.4 | Service |

### areka-parsers

#### 書き方の読み（`shell/lender.rs`）

```rust
/// 借り口の番号。0 は合成シェル自身。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LenderId(pub u32);

/// `[ゴースト/]シェル`（書かれた綴り）。`..`・絶対パス・2 つ以上の `/`・空の名前は作れない。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LenderName { ghost: Option<String>, shell: String }

/// `[ゴースト/]シェル:[側.]番号`。side は 0=sakura・1=kero・2 以上=char*。
pub struct LentSurface { pub lender: LenderName, pub side: u32, pub id: u32 }
pub enum AliasTarget { Own(u32), Lent(LentSurface) }

/// 候補に相手を含む別名の行。`alias` は `Shell.aliases` の添字で、取り込みが `ids` を埋める。
pub struct LentAlias { pub alias: usize, pub targets: Vec<AliasTarget> }
/// まとめ書き 1 行。`owner` は `Shared` か `Character`。`alias` は、次に来る別名の行の添字（書いた順を残すため）。
pub struct BulkAlias { pub alias: usize, pub owner: AliasOwner, pub prefix: String, pub lender: LenderName, pub side: u32 }

pub struct LentText {
    pub uses_syntax: bool,            // この spec の書き方を 1 か所でも使ったか（＝合成シェルか）
    pub aliases: Vec<LentAlias>,
    pub bulks: Vec<BulkAlias>,        // 書いた順
    pub overrides: Vec<LentTargets>,  // 段 2 まで空
    pub refused: Vec<RefusedLent>,    // 書かれた字と理由
}
/// 段 2: ブレス 1 つの、相手を指す記述子。本体は `Shell` の `surfaces`・`appends` に在る。
pub struct LentTargets { pub brace: DefRef, pub targets: Vec<(LenderName, AppendTarget)> }

impl ElementPath {
    pub fn lent(inner: String, lender: LenderId) -> Self;
    pub fn lender(&self) -> LenderId;   // `new` で作れば 0
}
```

- 読み手は字だけを見る。フォルダは開かない。
- 頭の無い `surface.alias` の行は `AliasOwner::Shared` で積む。数字だけの鍵は `refused` へ入れる（3.4）。
- まとめ書きは、鍵と行き先の両方が `*` で終わり、行き先が 1 つの行とする。片方だけの行は、今の別名の行として読む（4.6）。
- `*` の前が数字だけの鍵と、`Shared` の `*` だけの鍵は断る（4.4）。
- `alias.txt` の読み手は `lender.rs` を呼ばない（3.10）。`prepend_aliases` で添字がずれるので、取り込みは足した数だけ `LentAlias.alias` と `BulkAlias.alias` を進める。
- `element` の欄（段 2）は `:` で見分ける。英字 1 字の後に `:\` か `:/` が続く欄は、今と同じにパスとして読む（12.1）。
- 読み手は `シェル:画像` の字をそのまま `ElementPath`（借り口 0）に入れ、`uses_syntax` を立てる。`lender.rs` に相手と画像の名前へ分ける純粋な関数を置き、取り込みがそれを使って `ElementPath::lent` へ置き換える。
- 見出し（段 2）は、今の読み手が `,` で分けた欄を 1 つずつ見て、`:` を含む欄を相手つきの記述子として読む。語の直後の番号が空で、後ろに相手を指す欄が在れば、空の欄を記録なしで飛ばす（`surface.append,confiserie:0-9`）。相手を指す欄が無い見出しは、今の `parse_targets` をそのまま通す。語の後を空白で区切った見出しは断り、`refused` へ入れる。箱の転記（`boxes.rs`）も同じ決まりで読む。
- 段 1 の間、相手を指す見出しは今と同じに崩れとして記録する。

`bind_overlay.rs`:

```rust
/// `base` の写しを返す。`over` に同じ (カテゴリ, パーツ) が在れば、そのパーツの `default` と、
/// そのカテゴリの `mustselect`・`multiple` を `over` の値にする。番号と `hover` は `base` のまま。
pub fn overlay_binds(base: &ScopeBinds, over: &ScopeBinds) -> ScopeBinds;
```

### areka-ghost・areka-emo-present・areka-runtime

#### 相手を探す（`catalog_lender.rs`）

```rust
/// 借りる側のシェルが属する入れ物。
#[non_exhaustive]
pub enum LenderHome { Ghost(PathBuf), Shared }
pub struct FoundLender { pub entry: ShellEntry, pub tier: LenderTier, pub home: LenderHome }
pub enum LenderTier { Alias, Home, Shared, OtherGhost }
pub struct LenderMiss { pub searched: Vec<PathBuf>, pub reason: LenderMissReason }

pub fn lender_home(roots: &BasewareRoots, ghost_dir: &Path, shell_dir: &Path) -> LenderHome;
pub fn find_lender(roots: &BasewareRoots, home: &LenderHome, ghost: Option<&str>, shell: &str)
    -> Result<FoundLender, LenderMiss>;
```

| 書かれた名前 | 入れ物 | 探す順 |
|---|---|---|
| シェルだけ | ゴースト | 今の `find_shell` と同じ（エイリアス → ゴーストの中 → 最上位） |
| シェルだけ | 最上位 | `find_shared_shell` だけ |
| ゴースト/シェル | どちらでも | `find_ghost` → そのゴーストのエイリアス → その `shell/` の中。最上位へは進まない |

- `lender_home` は `shell_tier` の答えを写す。エイリアスのシェルは、登録先のゴーストを入れ物とする（決め 11）。
- 相手の相手は、相手の `home` を基準に探す（5.11）。
- 同じ名前のフォルダに `descript.txt` が無いとき、探すのをやめるのはゴーストの `shell/` の中だけで、次の段へ進まずに `LenderMiss` を返す。エイリアスの登録先と根の最上位の `shell/` の中では、そのフォルダを飛ばして次を探す。シェルの切り替えと同じ `find_own_shell`・`find_shared_shell` を使うので、同じ答えになる（2.10）。
- 読むだけで、SHIORI には触れない。

#### 探す口（`areka-emo-present/src/shell_locator.rs`）

```rust
pub trait ShellLocator {
    /// 出すシェル自身の、同じフォルダかを比べる字と、属する入れ物。
    fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome);
    fn locate(&self, home: &ShellHome, name: &LenderName) -> Result<LocatedShell, LocateMiss>;
}
#[non_exhaustive]
pub enum ShellHome { Ghost(PathBuf), Shared }
/// `key` は同じフォルダかを比べる字（`same_root` と同じ畳み方）。
pub struct LocatedShell { pub dir: PathBuf, pub key: String, pub tier: LentTier, pub home: ShellHome }
pub enum LentTier { Alias, Home, Shared, OtherGhost }
pub struct LocateMiss { pub searched: Vec<PathBuf>, pub reason: &'static str }
/// 何も見つからない口。今の入口・見本・テストが使う。`own_home` は `shell_dir` の字と `ShellHome::Ghost(ghost_dir)` を返す。
pub struct NoLocator;

/// 読み込みの対象。
pub struct ShellSource<'a> { pub dir: &'a Path, pub ghost_dir: &'a Path, pub locator: &'a dyn ShellLocator }
pub enum LoadMode { Display(AnimationLimits), Measure }  // Measure は記録を出さない
pub fn load_shell_target_from(source: &ShellSource<'_>, decoder: &impl ElementDecoder,
    mode: LoadMode) -> Result<ShellTarget, ShellLoadError>;
```

`ShellHome`・`LentTier` は `areka-ghost` の型と同じ並びだが、`areka-emo-present` が `areka-ghost` に依存しないように別に持ち、`RootsShellLocator` が写す。取り込みの入口は、合成シェルのときだけ `locator.own_home` を 1 回呼ぶ。今の 3 つの入口は、`NoLocator` を渡す薄い口として残し、`ghost_dir` に `dir` を入れる（`NoLocator` は何も見つけないので使われない）。`areka-runtime` の `RootsShellLocator` が `find_lender` と `lender_home` を呼ぶ。同じフォルダかを比べる字は、areka-ghost の `root_key` を `pub` にして使う。根の並びは次の 4 つの道で渡す。

| 道 | 根の並びの出どころ | 変える口 |
|---|---|---|
| 起動の測り | `BootContext.roots` | `prepare_ghost_windows_for_shell` に引数 `locator: &dyn ShellLocator` を足す。`measure_scope_sizes` と `build_shell_assets` へは、ゴーストのフォルダ（`ShellSource` の `ghost_dir`）も一緒に渡す。`areka-session` が `BootContext.roots` から `RootsShellLocator` を作って渡す。`BootContext` が無いときと、シェルを指さない入口・テスト用の入口は `NoLocator` を渡す |
| 起動の表示 | 同上 | `RuntimeInputs` に欄を足す |
| 切り替え・`\![reload,shell]` | `SwitchContext.roots` | `SwitchBuildRequest::Shell` に欄を足す |
| `--offline-dump` | 書き出しが自分で `areka_session::roots::resolve_roots` を呼ぶ（合成シェルのときだけ） | `load_shell` の中で口を作る |

`--offline-dump` は起動の解決より前に終わるので、受け取れる根が無い。`resolve_roots` は根の並びとエイリアスを利用者の記憶から読む。読み取りだけの旗が立っていないと、書ける根のフォルダを作り、記憶も写すので、合成シェルの書き出しでは、`offline_dump` が `default_app_profile_dir` と `resolve_roots` を呼ぶ前に `areka_session::readonly::engage(true)` を呼ぶ。`main.rs` は変えない。書き出しの「利用者の記憶は読まない」という決まりの例外を、この 2 つだけに限る。根が決まらなければ `warn!` を 1 行残し、書き出すゴーストのフォルダの 2 つ上を根として続ける。普通のシェルでは呼ばない。`RootsShellLocator` は、最初に探すときに根を解く形にする。

後から足すスコープは、読み込み済みの `ShellTarget` から組むので、探し直さない。

### areka-emo-compose

#### 借り口の表（`lenders.rs`）

```rust
/// 借り口を読み直しをまたいで見分ける鍵（フォルダは `LocatedShell.key`）。合成シェルが直に借りたとき、
/// `borrower` の側は 0 に固定する。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LenderKey { pub borrower: (String, u32), pub lender: (String, u32) }

pub struct LenderFacts {
    pub key: LenderKey,
    pub set: SetId,
    pub asset_space: AssetColorSpace,
    pub animation_sort: Option<SortOrder>,
    pub binds: ScopeBinds,   // 相手のその側の表。間のシェルの上書きを重ねた後
    pub direct: bool,        // 合成シェルが直に借りたか（8.9 の対象）
}

#[derive(Default)]
pub struct Lenders { /* 合成シェルのフォルダの字・借り口の並び・番号と鍵の対応。空なら合成シェルでない */ }
impl Lenders {
    pub fn is_composite(&self) -> bool;
    pub fn facts(&self, lender: LenderId) -> Option<&LenderFacts>;
    /// サーフェスの借り口と相手での番号。自前なら `None`。
    pub fn lent(&self, surface: u32) -> Option<(LenderId, u32)>;
    /// アニメーションを書いたシェルの借り口。段 2 で足した自前のアニメーションは 0。
    pub fn animation_lender(&self, surface: u32, animation: u32) -> LenderId;
    /// 着せ替えの鍵。借り口が 0 なら `animation` のまま。
    pub fn gate(&self, surface: u32, animation: u32) -> u32;
    pub fn gate_of(&self, lender: LenderId, bindgroup: u32) -> Option<u32>;
    /// サーフェスの中で、鍵 `gate` が指すアニメーションの番号。
    pub fn animation_of(&self, surface: u32, gate: u32) -> Option<u32>;
}
impl EmoWorld {
    /// `bind_atlas` の前に 1 度だけ呼ぶ。鍵の表も同時に載せる。
    pub fn set_lenders(&mut self, lenders: Arc<Lenders>, keys: LentKeys);
    pub fn lenders(&self) -> &Arc<Lenders>;
}
```

不変条件:
- 空の `Lenders` では、`gate(s, a) == a`・`animation_of(s, g) == Some(g)`・どの借り口も 0 になる。
- 鍵は、自前の着せ替えの番号とも、ほかの借り口の鍵とも重ならない。
- `animation_lender` が 0 と答えるのは、足した自前のアニメーションのうち、相手のそのサーフェスに同じ番号が無いものだけ。番号が重なれば相手のアニメーションが残るので、相手の借り口を答える。
- 1 つのサーフェスの中で、同じ番号のアニメーションは 1 つだけ（今の畳み込みの「先に書いた方を残す」）。

使う側の変更:

| 所 | 今 | 変更後 |
|---|---|---|
| `atlas_bind`・`import`・`hit_mask` | シェルに 1 つの組 | `ElementPath::lender`（`import` は `animation_lender`）の組 |
| `plan_order`・`bind_steps`・`nesting`・`nesting_step` | `binds.contains(id)` | `binds.contains(gate(surface, id))`。`NestTable` は組むときに鍵を引き、行に番号と鍵の両方を持つ。着せ替えは鍵で、コマは番号で引く（`visible_imports`・`edges_from`） |
| `plan`・`plan_base` の `sort` | シェルに 1 つ | 段に入る面の借り口の値（無ければ `Descend`） |

`animation-sort` は、自前のアニメーションを足したサーフェスでも相手の値を使う。

#### 鍵の解決（`lent_keys.rs`・`surface_keys.rs`）

```rust
pub enum KeyAnswer { Hide, Surface(u32), Unresolved }

/// 相手 1 つの、その側で引く表。相手が合成シェルなら `bulks` で次の表を指す。
pub struct KeyTable {
    pub shared: BTreeMap<String, Vec<u32>>,
    pub aliases: BTreeMap<String, Vec<u32>>,
    pub names: BTreeMap<String, Vec<u32>>,
    pub numbers: BTreeMap<u32, u32>,      // 相手の番号 → 割り当てた番号
    pub bulks: Vec<BulkRef>,              // 頭の無い表の行が先、側の表の行が後
}
pub struct BulkRef { pub prefix: String, pub table: usize }

#[derive(Default)]
pub struct LentKeys {
    pub known: BTreeSet<u32>,                       // 自前の番号と割り当てた番号
    pub shared_bulks: Vec<BulkRef>,
    pub scope_bulks: BTreeMap<u32, Vec<BulkRef>>,
    pub tables: Vec<KeyTable>,
}
impl SurfaceKeys {
    pub fn resolve(&self, character: Option<u32>, key: &str) -> KeyAnswer;
}
```

`resolve` は要件 3.2 の順に引く。`LentKeys` が無いときは、今の `SurfaceResolver::resolve` と同じ 4 段になる。

- 番号の段は、`known` に在る番号だけで止まる。無ければまとめ書きへ進み、まとめ書きにも無い数字は今と同じに `Surface(n)` を返す。
- まとめ書きの残りの字は、指した表で同じ順に引く。残りが `-1` なら無いものとする（4.7）。
- 同じ（表, 残りの字）へ戻ったら、その参照だけを無いものとする（7.7）。残りの字は短くなるか同じかなので、必ず止まる。
- 無い候補を除くのは、合成シェルの行だけとする（1.7）。合成シェルでない相手の行は、相手を単体で使うときと同じに先頭の候補だけを見る。そのサーフェスが無いか断られていれば、どこにも無い番号を答え、ほかの絵を出さない（4.1・4.2）。
- 相手の番号の段が見るのは相手の自前の番号だけで、相手が単体のときに割り当てられる番号は引けない。
- `SurfaceResolver` はこの関数へ委ねる。台本の検査（`SkinFacts`）と文字の置き場所は `SurfaceResolver` を使っているので、3 か所の答えが揃う（3.9）。

#### 番号の引き継ぎ（`surface_renumber.rs`）

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceRenumber { /* 差し替えの前の番号 → Some(新しい番号) / None（無くなった） */ }
pub enum Renumbered { Same, To(u32), Gone }
impl SurfaceRenumber {
    pub fn between(old: &Lenders, new: &Lenders) -> Self;
    pub fn apply(&self, surface: u32) -> Renumbered;
}
```

- 前と後で合成シェルのフォルダが違えば、割り当てた番号は全部 `Gone` とする（6.6）。
- 同じなら、`LenderKey` と相手の番号が等しいものを `To`、無いものを `Gone` とする（6.5）。
- 差し替えの前の自前の番号が、新しいシェルの割り当てた番号と重なれば `Gone` とする。
- 両方が空なら、いつも `Same`。
- 当てるのは、`fall_back_shell_surfaces`・`fall_back_text_surfaces`（どちらも seriko の `state.rs`）・`SurfaceFallback`（emo-text）・`shell_carry::decide` の 4 か所で、今の判定の前に当てる。隠れているスコープの控えにも当てる。
- 番号の集合が空でも、新しいシェルが合成シェルなら「材料なし」と読まず、表示を隠す（7.4）。

### areka-emo-present

#### 取り込み（`shell_weave*.rs`）

```rust
pub(crate) struct Woven {
    pub shell: Shell,             // 相手のブレスを番号ごとに写し、先頭へ差し込んだもの
    pub lenders: Arc<Lenders>,
    pub keys: LentKeys,
    pub dirs: Vec<SetDir>,        // 絵の組ごとのフォルダと透過の設定。0 は合成シェル
    pub traced: Traced,           // たどった相手の全部（記録の元）
    pub unfit: Vec<(LenderId, u32)>,      // 番号が入りきらず断ったサーフェス
    pub over_lines: Vec<(LenderId, u32)>, // 行の上限で断ったサーフェス
}
pub(crate) fn weave(
    source: &ShellSource<'_>,
    own: OwnShell<'_>,
    use_self_alpha: UseSelfAlpha,
    records: LoadRecords,
) -> Woven;
```

使えない相手の借り口には、`dirs` の最後の次の番号を絵の組として付ける。この組に絵は無い。

`load_shell_target_with` は、`uses_syntax` が偽なら今の道をそのまま通り、`weave` を呼ばない。

```mermaid
sequenceDiagram
    participant L as load_shell_target_with
    participant W as weave
    participant R as weave_read
    participant P as ShellLocator
    participant B as bake
    L->>W: own shell and lent text
    loop until no new lender
        W->>P: locate name from home
        P-->>W: folder or miss
        W->>R: read folder once
        R-->>W: raw shell and facts
        W->>W: follow used surfaces
    end
    W->>W: assign numbers and gates
    W-->>L: Woven
    L->>B: one SurfaceSet per folder
```

手順と決まり:

1. **読む**: 相手のフォルダは 1 度だけ読み、借り口の間で共有する。相手の数字だけの `element` は、相手の番号と画像だけを見て先に解く（既存の `resolve_digit_images`・5.3）。
2. **使うサーフェスをたどる**: 起点は、別名の行き先・自前の `element` が指す相手（段 2）・まとめ書きの相手の全部。そこから `element` と `pattern` が指すサーフェスを足す（5.2・5.5）。節は（借り口, 番号）なので、輪があっても有限で終わる。上書きが置き換えるサーフェスでは、捨てる相手の行の先をたどらない。
3. **番号と鍵を割り当てる**: 下の式のとおり。
4. **写す**: 使うサーフェス 1 つごとに、それを含む相手のブレスを `targets` が 1 つのブレスへ写す。`element`・`pattern`・別名の番号は割り当てた番号へ直し、画像と `region` のパスには借り口を付ける。`element0` が無く `surface*.png` が在れば、`element0` だけのブレスを、その番号の相手のブレスの先頭に置く。後ろに置くと、画像だけのサーフェスへの `surface.append` が捨てられる。段 2 の上書きを当てた後に決めるので、今の「`element0` が在れば画像を使わない」と揃う。
5. **自前の別名を埋める**: 候補から見つからないものを除く（1.7）。空になった行は、今の「空の別名は次へ進む」に乗る。合成シェルの自前だけの行にも同じ決まりを当てる。
6. **引き継がないものは写さない**: cursor・tooltips・`balloon.名前` のブレスと、箱の `element`（5.7）。
7. **焼く**: 絵の組ごとに `SurfaceSet` を作る。組は合成シェル、相手の現れた順に並ぶ。`element` の行は絵の持ち主の組へ、`import` の行は書いたシェルの組へ移し、同じ行を 2 つの組に置かない。`asis` のコマが指すサーフェスの絵は、分ける前に選び、その絵の組へ `asis` の行として足す。相手が何個あっても、サーフェスの写しは増えない。

**上限**: 小さい `surfaces.txt` から大きい手間とメモリを作れるので、読み込み 1 回につき次の上限を置く。

| 数えるもの | 上限 | 届いたとき |
|---|---|---|
| 借り口 | 1,000 個 | それより後の新しい借り口を断る |
| 借り口ごとに引く表の行。サーフェスと、その側の別名の候補・まとめ書き・着せ替えは 1 行、`シェル:名前` の欄と見出しの行き先は側ごとに探し直すので 4 行と数える | `MAX_COPIED_LINES` の 2 倍 | 同じ |
| 相手の定義を番号ごとに広げた行（フォルダごとに 1 度）と、使うサーフェスの指す先としてたどった数の合計。まとめ書きの借り口は全部を使うので、指す先をたどらない | `MAX_COPIED_LINES` の 2 倍 | 同じ |
| 番号を割り当てる借りたサーフェス | 262,144 個 | 後のサーフェスを無いものにする |
| 写す行 | `MAX_COPIED_LINES` | 後のサーフェスを無いものにする。相手を指す自前の見出しは上書きを当てず、箱はその行を捨てる |

- 初めの 3 つのどれかに届くと、行き先を無いものとして扱う。先に並んだ借り口・番号・順は変わらない。
- 側を変えながら借り返す 2 つのシェルは、数百行で数十万個の借り口を作れる。
- 別名・まとめ書き・着せ替えは、借りる側の表に入る分だけを数える。50 個のシェルを 2 つの側で借り、どの側にも別名が 5,000 個ある合成シェルは約 100 万行で、上限の半分に収まる。
- 番号で借りる相手が多く、どれも大きいとき（500 面に 100 行ずつのシェルなら約 41 個）は、相手の定義を広げた行の上限に届く。それより後の相手は断り、`warn!` を 1 行残す。
- 相手を指す自前の見出しは、定義の順に、畳み込みと同じ数え方（番号の数 × ブレスの行の数）で写す行を数える。入りきらない見出しは、番号と借り口の組を並べきる前に断り、上書きを当てない。置き換える `surface` の見出しを断っても、借りたサーフェスは相手の見た目のまま残る。相手を指さない自前のブレスも同じ順に数え、入りきらなければ番号を空にして断る。残すと、行の上限で相手のサーフェスを断って見出しの番号が減ったときに、畳み込みがその空きへ入れ、数えた後ろの見出しを捨てる。ブレスを 1 つでも断ったら、自前の番号を、残ったブレスと絵の一覧から集め直す。同じ番号を何度も並べた見出しは、その数だけ当たるので、数もその分を数える。空のブレスは行の数に入らないので、並べた組の数を同じ上限で数える。
- 1 行の字が 256 字を超えるときは、超えた 64 字ごとに 1 行と数える。長い名前の 1 行を数千のサーフェスへ写すと、行の数が少なくてもメモリを使うため。ふつうの行は 256 字を超えない。
- 名前を探すのは（借りる側のフォルダ, 名前）につき 1 度だけにする。相手の見出しのブレスの行を見るのは、（書いた借り口, ブレス）につき 1 度だけにする。行の指す先は、当たったサーフェスによらない。
- 上書きを当てられない記録は、同じシェルの中で中身が同じなら、側が違っても 1 つにする。記録に載せる見出しは 1,000 字で切り、字を記録どうしで共有する。

相手の画像と `region` のパスが相手のフォルダの外（`..`・絶対パス）を指すときは、読まずに落とす（11.3・12.4）。

**番号の式（6.2〜6.4）**

- 借り口に、`surfaces.txt` の登場順・見つけた順で `k = 0, 1, 2, …` を振る。`surfaces.txt` に書かれた借り口には、相手が見つからなくても `k` を振る。相手を 1 つ消しても、直に借りたほかの相手の番号は変わらない。例外は、同じフォルダを `x` と `ghost/x` の 2 通りで書いた場合で、見つからない間は 2 つと数えるので後ろの番号がずれる。
- 相手の `n` 番は `1_000_000_000 + k × 1_000_000 + n` とする。例: 3 つ目の借り口の 11 番は `1002000011`。
- 使えないのは、自前の番号・別名の数字の鍵・数字の `name`・鍵が `*` だけのまとめ書きで呼べる番号と数字の鍵。
- `n ≥ 1_000_000`・`k ≥ 1_000`・使えない番号と重なる分は、`2_000_000_000` から上の空きへ（`k`, `n`）の順に詰める。
- 番号は `2_147_483_647` 以下に収める。符号つき 32 ビットで読む SHIORI でも扱えるようにするため。入りきらないサーフェスは無いものとし、`error!` を残す。どこにも無い番号も、この範囲の大きい方から、自前の番号・割り当てた番号・使えない番号のどれでもないものを選ぶ。
- 着せ替えの鍵は `3_000_000_000` から（`k`, 着せ替えの番号）の順に、自前の着せ替えの番号を避けて詰める。鍵は記録のほかには出ない。

相手に番号が 1 つ増えても、ほかの番号は変わらない。借り口を途中に足すと、後ろの借り口の番号が変わる（6.7 のとおり文書に書く）。

**上書き（段 2・`shell_weave_override.rs`）**

- `surface.append,シェル:番号`: 記述子を、取り込んだサーフェスのうちその相手のものの番号へ置き換える。側ごとの写し全部に当てる（10.5）。後は今の `surface.append` の畳み込みが足す。見つからない番号は作らない（10.6）。
- `surface,シェル:番号`: その番号の相手のブレスと画像を捨て、書かれたブレスだけを当てる。相手に無い番号は作らず記録する（10.1）。
- 上書きの対象は、合成シェルが直に借りた借り口とする。相手が別のシェルから借りた分には当てない。
- 相手が自分の `surfaces.txt` に書いた上書きは、その相手が直に借りた写しにだけ、相手を単体で使うときと同じに当てる（5.1・5.11）。中の番号・画像・足したアニメーションの持ち主は、書いた相手とする。合成シェルの上書きは、その後に当てる。
- 持ち主は、上書きを書いた相手の側ごとに 1 つ、借り口の並びの最後に足す（借りる側も相手も、その相手とその側）。取り込むのは、上書きの行が使う相手自身のサーフェスだけとする。相手を借りた借り口を持ち主にすると、見え方がほかの相手の有無と並び順で変わる（5.10）。
- 合成シェルが相手のサーフェスに書いた上書きは、その相手が別のシェルへ書いた上書きの行の中には効かない。その行が使うサーフェスは、相手を単体で使うときのままの絵になる。
- 持ち主の着せ替えの既定は、相手の `descript.txt` の値だけで決める。相手を借りたシェルの値は重ねない。別のシェルから借りた分に、さらに外側のシェルの値を重ねないのと同じ決まりである。操作は、ほかの借り口と同じに名前で届く。
- 上書きの中身は自前なので、借り口は 0 のままになる（10.7）。足したアニメーションを `animation_lender` が 0 と答える表へ載せる。同じ番号が相手に在れば相手の方が残り、`shell_lender_animation_duplicate`（`animation番号の二重定義`）を見出しと相手の組ごとに 1 行残す（11.6）。畳み込みの今の行は、借りたサーフェスでは `debug!` のままにする。
- `シェル:画像` は、その相手を `sakura` 側で借りた借り口として足す。`:` の後ろが数字だけなら、相手のサーフェス → 同じ名前の画像の順に決める（11.2）。借り口は、別名で借りた相手の後ろに並べる。`element` の欄を足しても、別名で借りた相手の番号は変わらない。

#### 絵ごとの色の直し方（`gpu_atlas.rs`）

```rust
pub struct LeafTones { own: LeafTone, by_set: Arc<[LeafTone]> }
impl LeafTones {
    pub(crate) fn of(world: &EmoWorld) -> Self;
    pub(crate) fn tone(&self, atlas: &AtlasTable, element: ElementId) -> LeafTone;  // AtlasKey.set で引く
}
```

`DrawNodes::sync` と `GpuAtlas` の用意の口が、`LeafTone` の代わりに `&LeafTones` を受ける。画面の外で描く口 `render_plan_at` は、色空間の引数 `asset` を `&LeafTones` に替え、余白の引数 `reveal` は今のまま残す。葉は重ねる前に 1 枚ずつ合成の色空間へ直されるので、色空間の違う絵を 1 枚に混ぜても、重ねる計算は今と同じになる。

### areka-seriko

#### 借り口が在るときの着せ替え（`bind_lent.rs`・`state_dress.rs`）

```rust
impl BindResolver { pub fn with_lenders(groups: &BindGroupDefaults, lenders: Arc<Lenders>) -> Self; }
impl DefaultBinds { pub fn with_lenders(groups: &BindGroupDefaults, lenders: Arc<Lenders>) -> Self;
                    pub fn lenders(&self) -> &Arc<Lenders>; }

/// 名前の控え 1 件。操作か、排他で外れた結果。
pub struct DressNote { pub category: String, pub part: String, pub on: bool }
/// スコープ 1 つの着せ替えの全部。`actor-enter` がしまう単位。
pub struct ScopeDress { pub worn: Option<BindSet>, pub notes: Vec<DressNote> }
```

- `with_lenders` に空の表を渡すと、今の `from_groups` と等しい値になる。`apply_named_bind` と `apply_bind_directive` は、借り口が在るときだけ `bind_lent.rs` へ分かれる。
- `static_binds` は、スコープごとに「自前の側の `default,1`」と「全部の借り口の `default,1` の鍵」の和とする。直に借りた借り口には、先に `overlay_binds(借り口の表, 自前のそのスコープの表)` を当てる（8.9）。自前の表に無いスコープにも、借り口の既定が効く。
- `hover` も同じ形で、当たり判定の名前 → 鍵の表に借り口の分を足す（8.14）。`check_hover_keys` の照合は、使っていない相手のサーフェスで警告が並ばないように、借り口の鍵を対象から外す。
- 借り口の引き継ぎに要る `Lenders` は `DefaultBinds` が運ぶので、`Lenders` のための欄を `SerikoReplace`・`RuntimeWiring`・`ShellCarry` に足さない。

**1 つの操作の当て方**。対象は、自前（そのスコープの側）と全部の借り口とする。

| 操作 | その名前を持つ所 | その名前を持たない所 |
|---|---|---|
| 着ける（`multiple` でない） | 同じカテゴリのほかを外して着ける | 外れた名前の集まり E に在るパーツを外す。ただし `multiple` と `mustselect` のカテゴリでは外さない |
| 着ける（`multiple`） | 足す | 何もしない |
| 外す | 外す。着ている `mustselect` は外さない | 何もしない |
| カテゴリの全部（`,,1`・`,,0`） | それぞれの所で、書かれた順に 1 つずつ | 何もしない |

E は、その名前を持ち `multiple` でない所の、同じカテゴリのほかのパーツ名の和とする。これが 8.7 の「外れたものとして覚える」を、カテゴリの中身が違う借り口へ広げる決まりである。`mustselect` を除くのは、パーツが 1 つも無い状態にしないため。

例: 帽子のカテゴリが、A では麦わら・野球帽、B では麦わらだけの場合。A の絵で野球帽を着けて B の絵に替えると、麦わらは出ない。

**名前の控え**

- 1 つの操作の後に、外れた名前を `on: false`、操作した名前をその着脱で控える。同じ名前の古い控えは消して末尾へ足すので、量は名前の数で止まる。
- `mustselect` でどこも変わらなかった操作は控えない。
- 使うのは、着脱を書かない形だけ。絵と、読み直しでの着せ替えの復元には使わない。
  - 着脱を書かない形: 今の借り口 → 自前の表の順に名前を探し、在ればその着脱の反対。無ければ控えの反対、控えも無ければ着ける（8.10）。決まった着脱を、上の表で全部の所へ当てる。パーツ名も無い形は、今の借り口の順、残りは借り口の順に 1 つずつ行う（8.17）。
- 合成シェルでないシェルでは控えを作らない。

**ゴーストの読み直し（8.16）**

同じ操作でも、カテゴリの設定が違えば結果は借り口ごとに違う。例: 服の X と Z を順に着けると、`multiple` の A では両方、そうでない B では Z だけが残る。名前の控えでは表せないので、借り口ごとの差を運ぶ。

```rust
/// 前の既定との差 1 件。`lender` が `None` なら自前。
pub struct DressCarry { pub lender: Option<LenderKey>, pub category: String, pub part: String, pub on: bool }
/// 新しいシェルの表で、書かれた借り口だけに当てる。控えも一緒に戻す。
impl SerikoSink { pub fn send_dress_restore(&self, scope: ActorKey, at: TimePoint, carried: Vec<DressCarry>, notes: Vec<DressNote>); }
```

- 降ろす前に、`worn` と前の既定の差を `DressCarry` へ直す。読み直した後に、同じ `LenderKey` の借り口の新しい既定の上へ当てる。無くなった借り口と名前は落とす。
- 隠れているスコープ・一度もサーフェスを出していないスコープ・読み直しで窓の無くなるスコープ（2 番から後）の着せ替えと控えも運ぶ。サーフェスは出さない。
- `\![bind,…]` の合図は全部の借り口に当たるので使わない。着ける方と外す方の決まりは、今の `decide_binds` を借り口 1 つごとに当てる。
- 読み直しの前か後のどちらかが合成シェルなら、この道を通る。何も借りなくなったシェルには自前の分だけが戻り、控えは捨てる。何も借りていなかったシェルの分は、自前にだけ戻る。
- 落とした物は、着けた分も脱いだ分も `reload_shell_bind_dropped`（`warn!`）に 1 件ずつ残す。
- 前も後も合成シェルでなければ、今の `decide_binds` と `\![bind,…]` の道をそのまま通る。

**今の借り口**: 最後に出したシェルのサーフェスから `Lenders::lent` で引く。隠れている間も最後の値を使い、まだ何も出していなければ 0 とする（8.12）。シェルの差し替えと読み直しでは、最後の値にも `SurfaceRenumber` を当て、`Gone` なら 0 に戻す。戻り先のサーフェスへ替えたときも、ここを更新する。

**外れたパーツの保持コマ**: `drop_residual_frames` は、外れた鍵を `animation_of(今の面, 鍵)` でアニメーションの番号へ直してから外す。`parts_drop.rs` の、着いた番号からアニメーションを始める所も同じに直す。

**差し替え**: `rebase_shell` は控えも消す（8.13）。シェルの切り替えと `\![reload,shell]` で着せ替えを既定へ戻すのは、普通のシェルの今の決まりと同じで、要件 8.16 が持ち越すのはゴーストの読み直しだけである（`doc/compat-architecture.md` の「シェルを差し替えた後にどの面を出すか・着せ替えの状態をどうするか」）。

操作が今の絵に関わらない借り口だけを変えたときも、`BindSet` は変わるので同じ絵が 1 度出し直される。見た目は変わらない。

**既存の `BindSet` の使い手**: `LoopAnimation.gate` は表を組むときに `Lenders::gate` で決める。`BindSet`・`BindsOn`・`lent` を引く所は `gate` を、コマと時計を引く所は今のまま `id` を使う。

`actor-enter` は `ScopeDress` を丸ごと出し入れすればよい。今の借り口に無い名前も `worn` と `notes` の両方に残っている。取り出しと差し込みの口は、使い手である `actor-enter` が足す。`worn` の鍵は、同じ `Lenders` の間だけ意味を持つ。シェルの切り替えや読み直しをまたいでしまうなら、`DressCarry` と同じ借り口ごとの名前へ直す。

#### 着せ替えの一覧（`bind_list.rs`）

```rust
pub struct DressItem { pub category: String, pub part: String, pub policy: BindChoicePolicy, pub worn: bool }
pub fn dress_list(resolver: &BindResolver, states: &ScopeStates, scope: &ActorKey) -> Vec<DressItem>;
```

並びは、今の借り口の表の書かれた順、続けて自前のそのスコープの表の残り。同じ名前は 1 つにまとめる（9.1・9.2）。着けているかは、名前を持つ所のうち先に並ぶ方の値とする。合成シェルでなければ、自前の表だけになる。

### areka-placement

#### 最初に出すサーフェスと、欠けたときの大きさ

```rust
impl DefaultSurfaces {
    /// 候補の番号ごとに、自前に在ればその番号、無くてスコープの別名かまとめ書きに在ればその先。
    /// 合成シェルでなければ `candidates` と等しい。
    pub fn candidates_in(&self, scope: usize, keys: &SurfaceKeys) -> Vec<u32>;
}
```

`candidates_in` の答えを、測り・`ScopeAssets.initial_surface_id`・差し替えの戻り先・読み直しの戻り先・`\p[2]` 以降の名指しで出す既定の全部が使う（3.8）。`ShellBoxAssets.fallback_candidates` もここから作る。

名指しの既定（`NamingDefaults`）は、今は起動のときに 1 度だけ作られる。これを、起動とシェルの差し替えの両方で `candidates_in` から作り直して渡す。まだ窓の無いスコープも名指しされるので、`written` には、`descript.txt` に既定が書かれたスコープと `char*.surface.alias` が書かれたスコープの全部を入れる。頭の無い表は数字の鍵を断るので、これで漏れない。合成シェルでなければ、今と同じ値になる。

欠けたとき（7.4）の窓の大きさは、次の順で決める。合成シェルのときだけ当てはまる。

1. そのスコープの候補の、測れた最初の大きさ。
2. スコープ 0 の大きさ（今の代わりの大きさ）。
3. 測れたスコープのうち、番号が最も小さいものの大きさ。
4. どのスコープも測れなければ 200×200。

- 窓は作り、何も出さない。後で台本が在るサーフェスを出すと、今の「表示の大きさが変わったら窓の大きさを直す」道が大きさを合わせ、足元の位置を保つ。
- 切り替えは、測れないスコープを今と同じに `swap_measure_failed` で飛ばし、窓の元の大きさを使う。
- 合成シェルでサーフェスが 1 つも無ければ、`ShellLoadError::Empty` を返さず空の表を返す。合成シェルでなければ今と同じに失敗する（7.6）。

### areka-runtime

- `build_shell_assets` は、`target.lenders()` を `BindResolver`・`DefaultBinds` へ渡す。
- `bake_failures` に入れるのは合成シェルのフォルダの絵だけとする。相手の絵の失敗は `warn!` を残し、切り替えを通す（7.5）。
- 表示のための読みで、最初に出すサーフェスの無いスコープごとに `error!` を 1 行残す（7.4）。測りでは出さない。
- `\![reload,shell]`・`\![reload,ghost]` は `ShellTarget` を作り直すので、相手も探し直して読み直す（13.1）。動作中のシェルは読み込み済みの絵と表だけを使うので、相手のフォルダの変更は効かない（13.2）。
- 読み込みの途中で相手のフォルダが入れ替わったときは、読めた分で組み、読めないファイルは 7.2・7.5 の記録になる。次の読み直しで直る。

## 段の分け方

| 段 1 に要る型 | 段 1 での中身 | 段 2 で変わること |
|---|---|---|
| `LentText.overrides` | いつも空 | 見出しの読みが埋める |
| `ElementPath::lender` | 相手から写した `element` だけが 0 でない | 自前の `element` も 0 でない値を持つ |
| `Lenders::animation_lender` | サーフェスの借り口と同じ | 足した自前のアニメーションは 0 |
| `BindSet` の鍵 | 自前と全部の借り口の鍵を持つ | 変わらない |
| `LeafTones` | サーフェスごとに 1 つの色空間 | 1 枚のサーフェスに 2 つ以上混ざる |

作る順は次のとおり。

1. SSP の測り（開発者の許しを得てから）。
2. 今の動きを固定するテスト（16.2）を、コードを変える前に入れる。
3. `Lenders` と鍵の分離（空の表だけ）。ここで 2 のテストが緑のままであることを確かめる。
4. 書き方の読み → 探す口 → 取り込み → 鍵の解決 → 着せ替え → 欠けたとき → 引き継ぎ → 記録。
5. 段 1 の決定論のテストと実機の確かめ。ここまで通してから段 2 に入る（16.5）。
6. 段 2 の書き方 → 上書き → 相手の画像 → 足した着せ替え。
7. 文書・対応表・網羅台帳、段 2 の実機の確かめ。

## Error Handling

止めるのは、合成シェル自身の `surfaces.txt`・フォルダ・`descript.txt` が読めないときだけで、今と同じ失敗を返す。相手の側の失敗は、その分だけを無いものとして続ける。

記録は、表示のための読み（`LoadRecords::Emit`）でだけ出す（14.3）。

| 起きたこと | 扱い | 水準・`event` | 欄 |
|---|---|---|---|
| 相手を読んだ | — | `info!` `shell_lender_loaded` | 書かれた名前・借りる側・フォルダ・段・取り込んだサーフェスの数・使った絵の画素の合計 |
| 相手が見つからない・読めない | 行き先を無いものに | `warn!` `shell_lender_missing` | 名前・探した場所か読めなかったファイル |
| 相手に無い番号 | その番号だけ無いものに | `warn!` `shell_lender_surface_missing` | 名前・番号の並び |
| 上書きの見出しの番号が相手に無い | その番号だけ作らない | `warn!` `shell_lender_surface_missing` | 名前・ファイル・見出し・番号の並び |
| 上書きの見出しの相手が見つからない | 当てない | `warn!` `shell_lender_missing` | 名前・ファイル・見出し・探した場所 |
| 上書きの見出しの相手を直に借りていない・自分自身を指す | 当てない | `warn!` `shell_lender_line_refused` | ファイル・見出し・書かれた字・理由 |
| 上書きの見出しの番号は相手に在るが、合成シェルが使っていない | 当てない | `debug!` `shell_lender_override_unused` | 名前・ファイル・見出し・番号の並び |
| 足したアニメーションの番号が、先に在るものと重なる | 先に在る方を残す | `warn!` `shell_lender_animation_duplicate` | 名前・ファイル・見出し・サーフェスとアニメーションの番号の並び |
| 置き換える `surface` の見出しより前に `surface.append` を書いた | その番号には当てない | `warn!` `shell_lender_append_early` | 名前・ファイル・見出し・番号の並び |
| 相手が書いた上書きを当てられない | 当てない | `debug!`（上の行のうち、見出しの番号と相手の 4 行と同じ `event`） | 名前・書いた相手のフォルダ・見出し・理由 |
| 合成シェルが書いた上書きの行の誤り（無い番号・循環・描けないメソッド・箱） | その行だけ描かない | `warn!`（自前のサーフェスと同じ行） | 相手の名前（`shell`）と相手での番号・行の番号 |
| 相手をたどると戻る | 戻る参照だけを断る | `warn!` `shell_lender_cycle` | シェルの並び |
| 書き方の行・ブレスを断った（自分自身・`..`・数字の鍵・`1*` など） | その行だけ捨てる | `warn!` `shell_lender_line_refused` | 書かれた字・理由 |
| `seriko.dpi` が違う | 原寸で取り込む | `warn!` `shell_lender_dpi_differs` | 名前・両方の値 |
| 相手の絵が読めない | その絵だけ描かない | `warn!` `shell_lender_picture_unreadable` | 名前・ファイル |
| `element` の欄が相手のフォルダの外か自分自身を指す | その絵だけ描かない | `warn!` `shell_lender_line_refused` | 書かれた字・理由 |
| 自前の `--clipping` が相手の画像と重ならない | その絵だけ描かない | `warn!` | 見出し・`element` の番号・名前・ファイル・矩形 |
| 番号か、借りたサーフェスの数か、写す行の数が上限に届いた | そのサーフェスを無いものに | `error!` `shell_lender_too_large` | 名前・番号・届いた上限 |
| 借り口の数か、引く表の行か、相手の定義の行の合計が上限に届いた | それより後の新しい借り口を断り、先に並んだものはそのまま使う | 読み込み 1 回につき 1 行の `warn!` `shell_lender_too_many` | 初めに断った名前・借りる側・並んだ借り口の数・届いた上限 |
| 合成シェルの相手を指す見出しの写す行の数か、そこに書いた長い行が、写す行の上限を超える | 見出しの上書きを当てない。借りたサーフェスは相手の見た目のまま残る | `warn!` `shell_lender_line_refused` | 見出し・理由 |
| 合成シェルの相手を指さないブレスが、写す行の上限に入りきらない | そのブレスを捨てる | `warn!` `shell_lender_line_refused` | 見出し・理由 |
| 合成シェルの見出しに書いた長い名前の箱が、写す行の上限を超える | 箱を置かない | `warn!` | 捨てたブレスの数 |
| 最初に出すサーフェスが無い | 何も出さずに続ける | `error!` `composite_scope_without_surface` | スコープ・候補 |
| 最初に出すサーフェスの候補が大きすぎる | 次の候補を使う | `error!` `composite_first_surface_oversized` | サーフェスの番号・幅・高さ |
| 切り替えと読み直しで、出しているサーフェスの番号が変わった | 新しい番号へ直す | `debug!` `shell_switch_surface_renumbered` | スコープ・前の番号・新しい番号 |
| 着せ替えの名前がどこにも無い | 操作を捨てる | `error!`（今の行のまま） | 今と同じ |
| 名前が今の借り口に無く、今のサーフェスに足した着せ替えにも無い | 覚える | `debug!` `bind_not_in_shown_surface` | スコープ・カテゴリ・パーツ |

相手の `surfaces.txt` の中の崩れは、相手の作者の問題なので `debug!` で残す。取り込んだ後の表を調べる今の検査（無い面・循環・描けないメソッド・焼けない絵）も、行を書いたシェルの借り口で分け、相手の分は `debug!` にする。相手の絵の失敗は `shell_lender_picture_unreadable` の 1 行だけにする。

## Windows でしか測れない値

仮の答えで設計した。SSP の 2 行は 2026-12-27 に測った（research.md の 10.1）。ほかの定義は壊れなかった。仮の答えと違ったのは 1 点で、スコープの別名の表で相手を指す行き先は、読み飛ばされずに 0 番の候補として読まれる。設計は変えない。ほかの 4 行は 2026-12-28 に段 1 の実機と試験で確かめ、どれも仮の答えのとおりだった。同じ日に、段 2 を入れた areka で画素とメモリを測り直した。メモリは、3 回起動した中央値では合格線の内だが、別に 1 回だけ起動したときに合格線をわずかに超えた。

| 測るもの | 仮の答え | 外れたら直す所 | 骨組みが変わるか | 結果 |
|---|---|---|---|---|
| SSP が、頭の無い `surface.alias`・`/` や `*` を含む鍵・`名前:番号` の行き先を読み飛ばすか | その行かブレスだけを読み飛ばし、ほかの定義は読める | `lender.rs` の字の決まり。16.7 のとおり、壊れるなら作り始めずに開発者へ報告する | 変わらない。書き方は `LentText` の手前で閉じている | 2026-12-27。ほぼ当たり。頭の無い `surface.alias` は読み飛ばす。スコープの表の `名前:番号` は読み飛ばさず、0 番の候補として読む。ほかの定義は壊れない |
| SSP が、`surface,名前:番号`・`surface.append,名前:番号` の見出し（空の番号を 0 と読んで、自前の 0 番に当てないか。`0-9` だけを拾わないか）と、`:` を含む `element` をどう読むか | 番号の無いブレスとして無視し、`element` は画像なしで続ける | 同上。段 2 だけを止められる | 変わらない | 2026-12-27。当たり。見出しはブレスごと読み飛ばし、自前の 0 番にも 0〜9 番にも当てない。自前の番号を並べた見出しは、その番号にだけ効く。`element` はその 1 つだけを描かない |
| 起動の時間（測りと表示で相手を 2 回読む） | 相手 2 つ・各 100 枚で、増える時間が 2 秒以内 | 測りで読んだ `ShellTarget` を表示へ渡して 1 回にする | 変わらない | 2026-12-28。当たり。最初の絵が出るまで 1.47 秒（1.46〜1.50）。小さい普通のシェルの 0.28 秒より 1.19 秒長く、相手 1 つを単体で使うときの 0.88 秒・0.87 秒より約 0.6 秒長い |
| まとめ書きのメモリ | 相手を単体で使うときの合計の 1.1 倍以内。500×500 の絵 100 枚で約 95 MiB（計算値） | まず使わないサーフェスを数え、文書で番号で指す書き方を勧める | **変わりうる**。出すときに焼く形が要るなら、焼いた絵の表を後から増やせない今の作りに当たる。そこで止めて報告する | 2026-12-28。当たり。使用中のメモリの最大は 732.9 MiB で、単体の合計 723.0 MiB の 1.01 倍。落ち着いた後は 639.1 MiB で 0.99 倍、GPU の共有メモリは 364.8 MiB で 0.96 倍。出すときに焼く形は要らない。段 2 を入れた後の 3 回の中央値は、最大 733.6 MiB で 1.01 倍、落ち着いた後 639.8 MiB で 0.99 倍、GPU 364.9 MiB で 0.96 倍。**ただし、別に 1 回だけ起動したときの最大は 786.4 MiB で 1.103 倍になり、1.1 倍を超えた。原因は分かっていない**（下の「段 2 を入れた後のメモリ」） |
| 色空間の違う絵を混ぜたときの画素 | 相手を単体で出したときと 1 画素も違わない（重なりの無い所） | `LeafTones` の引き方 | 変わらない | 2026-12-28。当たり。試験では、`linear` と `sRGB` の相手を同時に借りた絵が、単体で描いた絵と全画素で一致した。段 2 の実機でも、借りた `linear` の絵は、単体で出したときと同じ期待の絵に全画素で一致した。違う色空間の絵が重なる所も、計算で作った期待の絵と全画素で一致した。拡大した後の窓の中身は、選んだ点の色だけを比べて一致した。デスクトップの画面は撮れず、見ていない |
| 欠けたスコープの窓が、後で出た絵の大きさに合うか | 今の大きさ直しの道で合う | `measure.rs` の代わりの大きさ | 変わらない | 2026-12-28。当たり。相手を消して起動した kero の窓は sakura と同じ 400×600 で開き、後で 260×140 の絵を出すと 520×280（倍率 2）に合った。当たり判定も効いた |

**測り方（時間とメモリ）**: リリースビルドの areka を、1 つの形につき 3 回起動した中央値。相手は 500×500 の絵 100 枚のシェル 2 つで、合成シェルは両方をまとめ書きで全部借りる。時間は、プロセスの開始から、記録に最初の絵の表示が載るまで。絵のファイルは OS の控えに載っていたので、PC を起動した直後の 1 回目はこれより長い。ほかの作業を止めた PC では測っていないが、2 秒まで約 0.8 秒の余裕がある。単体の合計は、相手 2 つをそれぞれ単体で使ったときの和から、小さいシェルだけの areka の分（最大 298.7 MiB）を 1 回引いた値で、引かなければ比はもっと小さい。16×16 の絵 100 枚の相手を 20 人借りた形では、最初の絵まで 1.29 秒、最大 302.2 MiB だった。

**段 1 の実機の確かめ（2026-12-28）**

- sakura と kero に別のシェルを使う合成シェルで、表情・アニメーションの 3 コマ・着せ替えの絵が、相手を単体で使ったときと全画素で一致した。比べたのは拡大する前の合成の結果（`dump_surface`）で、画面の写しは目で見ただけである。sakura の窓の場所も同じだった。
- 当たり判定は、sakura・kero・1 人だけのシェルを借りた kero のどれでも、相手の名前で返った。当たりの無い所では何も返らなかった。ダブルクリックは窓へメッセージを直に送って試し、本物のマウスは使っていない。
- 相手のフォルダを消してからの起動・切り替え・`\![reload,shell]` は、どれも通った。sakura は出たままで、kero には何も出ず、`shell_lender_missing` は 1 行、`composite_scope_without_surface` は、最初に出すサーフェスの無いスコープごとに 1 行だった（相手が在っても、何も書いていないスコープ 2 では 1 行出る）。相手を戻して読み直すと、kero が戻った。
- `\![reload,ghost]` では、割り当てた番号が変わっても、同じ絵・同じ着せ替え・同じ窓の大きさに戻り、当たり判定も効いた。
- `\![reload,shell]` では、番号が変わっても同じサーフェスが出て、着せ替えは相手の既定に戻った。普通のシェルと同じ決まりである（「着せ替え」の節の **差し替え**）。
- 起動した直後の kero は、台本が `\1` の `\s` を再生するまで何も出さない。普通のシェルも同じである。

触ったクレートの試験は全部通った。この結果で、段 2 に入ってよい（要件 16.5）。

**段 2 を入れた後のメモリ（2026-12-28）**

合成シェル（500×500 の絵 100 枚の相手 2 つを全部借りる形）を、段 2 を入れた areka で 4 回起動した。単位は MiB。

| 起動 | 最大 | 落ち着いた後 | GPU の共有メモリ |
|---|---|---|---|
| 1 回だけの起動 | 786.4 | 測れていない | 364.9 |
| 3 回の 1 回目 | 733.7 | 639.8 | 364.9 |
| 3 回の 2 回目 | 723.4 | 639.1 | 364.9 |
| 3 回の 3 回目 | 733.6 | 639.8 | 364.8 |

- 3 回の起動は、段 1 と同じ測り方である。中央値で比べると、単体の合計 723.2 MiB に対して 1.01 倍で、段 1 の値（732.9・639.1・364.8）とほぼ同じだった。増えていないと言えるのは、この 3 回の中央値についてだけである。
- 1 回だけの起動は、同じ回に 1 回ずつ起動した単体の合計 713.0 MiB に対して **1.103 倍**で、合格線の 1.1 倍を超えた。この回は読む時刻が早く、落ち着いた後の値が取れていない。
- 高い値は、相手 1 つを単体で使うときにも 1 回出た。3 回の値は 511.0・511.1・539.8 だった。
- 合格線を超えたときの決まり（表の「外れたら直す所」）に従い、使わないサーフェスを数えた。この合成シェルは、相手 2 つのサーフェスを 100 枚ずつ、計 200 枚（絵も 200 枚・5,000 万画素）読み込む。測っている間に表示したのは相手 1 の 0 番だけで、残りの 199 枚は一度も表示していない。ただし、200 枚とも `\s` で出せるので、areka の側で読み込みを省ける絵は無い。減らすには、シェルの作者が、使う表情だけを番号で指して借りる。この書き方は `doc/composite-shell.md` で勧めている。
- 1 回だけ高くなる原因は調べ切れていない。areka を起動せずにシェルの資産だけを読むと、最大は段 1 の頃が 420.3 MiB、今が 420.4 MiB で変わらない。
- 段 1 の時点の areka を同じ場で起動して比べる予定だったが、3 回とも 32bit の SHIORI を動かすヘルパーをビルドしておらず、起動に失敗した。段 1 との比べは、段 1 のときに残した値とだけである。

**段 2 の実機の確かめ（2026-12-28）**

絵は、段 1 と同じく拡大する前の合成の結果（`dump_surface`）で比べた。期待の絵は、areka を使わずに元の画像から計算して作った。確かめは 2 回に分けて実行した。期待の絵と比べたのは、1 回目が 51 枚、2 回目（相手が欠けたままの切り替えと、1 回目に漏れた項目）が 14 枚とアニメーションのコマで、全部が全画素で一致した。

- 派生のシェル: 相手の表情を 1 枚だけ置き換えると、新しい絵と新しい当たり判定が出て、元の当たりの名前は返らなかった。ほかの表情は相手のまま出た。
- 自前の帽子を、借りた sakura と kero の表情に足した。`\![bind]` で着せると両方に出て、脱がせると消えた。相手の着せ替えと同時に着ても、相手のアニメーションの 3 コマの間も、正しく重なった。足していない表情には出なかった。
- 自前のサーフェスに相手の画像を使う形と、相手がさらに別の相手を上書きしている形も、期待の絵と一致した。
- `\![reload,ghost]` では、番号が変わっても、同じ絵・着せ替え・窓の大きさに戻った。`\![reload,shell]` では着せ替えが既定に戻った。
- 相手のフォルダを消してからの起動・切り替え・`\![reload,shell]` は、どれも通った。残る絵と自前の帽子は出て、相手を戻して読み直すと kero が戻った。実行の前後で、シェルのフォルダの中身は変わらなかった。
- 切り替えは、普通のシェルで kero に絵を出しておき、相手を 2 つ消してから派生のシェルへ替えて確かめた。sakura には借りた絵が出た。kero の絵は消え、窓にも前の絵は残らなかった。`shell_lender_missing` は欠けた相手ごとに 1 行、`composite_scope_without_surface` は kero に 1 行だった。後で kero に残る相手の絵を出すと、窓の大きさが絵に合い、当たり判定も効いた。
- 相手がそろっているときの切り替え（派生のシェルから段 1 の合成シェルへ）も通った。段 1 の合成シェルでは、自前の帽子の無い借りたアニメーションの 3 コマと、自前の絵を持たない 3 人目に名前で出した絵も、期待の絵と一致した。
- `\![reload,ghost]` の後、kero の窓は左へ 130 動いた。大きさをそろえた普通のシェルでも、窓を作り直した後に同じ位置（左端 2070）から同じ位置（1940）へ動かす記録が残り、「`WindowHandle` 未付与」の警告も同じ 4 行だった。合成シェルに特有の動きではない。
- 段 1 の項目をもう 1 度確かめ、絵・当たり判定・窓の大きさ・ゴーストとシェルの読み直しは、どれも段 1 と同じ結果だった。

実行したときには、絵の比べが 4 件、kero の動きの比べが 1 件、不合格と出た。5 件とも確かめる道具の誤りで、道具を直し、残してあった絵と記録で判定し直した。理由は `research.md` の 13 に書いた。2 回目は 37 件が全部合格した。

**確かめていないこと**

- 本物のマウスを重ねて着せ替える動き。試験でだけ確かめた。当たり判定も、段 1 と同じく窓へメッセージを直に送って試した。
- 段 2 を入れた後の起動の時間が、合格線の内かどうか。測った場でほかの作業のビルドが動いていた可能性があるので、判定しない。1 回だけ起動したときに最初の絵が出るまでの時間は、合成シェルが 1.606 秒、小さい普通のシェルが 0.293 秒だった。表の時間は段 1 の値のままである。
- PC を起動した直後の、絵のファイルが OS の控えに無いときの時間。
- デスクトップの画面の色。画面の写しが 5 回とも失敗した。代わりに、窓の中身を撮って選んだ点の色を比べた。

触ったクレートの試験は、段 2 を入れた後も全部通った。

まとめ書きの絵の量に新しい上限は置かない。使った画素の合計を `shell_lender_loaded` に残す。動く絵の上限は今のまま合計で数え、超えた絵は今の `warn!` を残して止まった絵になる。合成シェルの絵を先に数えるので、自前の動く絵が先に残る。

## Requirements Traceability

| 要件 | 設計の部品 | 確かめ |
|---|---|---|
| 1.1, 1.2, 1.3, 1.4 | `lender.rs`・`find_lender`・`LenderFacts.binds` | T1, T2 |
| 1.5 | `weave` 手順 2 | T3 |
| 1.6, 1.7 | `LentAlias.targets`・`weave` 手順 5 | T3 |
| 1.8 | `lender.rs`（今の `UnreadableNumber`） | T1 |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.10 | `find_lender`・`lender_home` | T2 |
| 2.8, 2.9 | `LenderName` の作り方・`weave`（フォルダの比べ） | T1, T3 |
| 3.1, 3.2, 3.3, 3.5, 3.6, 3.7 | `SurfaceKeys::resolve`・`AliasOwner::Shared` | T4 |
| 3.4 | `lender.rs` | T1 |
| 3.8 | `DefaultSurfaces::candidates_in`・`NamingDefaults` の作り直し | T7 |
| 3.9 | `SurfaceResolver` への 1 本化 | T4 |
| 3.10 | `alias_file.rs` を変えない | T1 |
| 4.1, 4.2, 4.3, 4.5, 4.7 | `LentKeys`・`KeyTable` | T4 |
| 4.4, 4.6 | `lender.rs` | T1 |
| 5.1 | `Lenders`・`weave` | T3, T5, 実機 |
| 5.2, 5.3, 5.5 | `weave` 手順 1・2 | T3 |
| 5.4 | `SetDir`・`LeafTones` | T5 |
| 5.6 | 相手の `descript.txt` からは透過・色空間・DPI・着せ替えだけを読む | T3 |
| 5.7 | `weave` 手順 6 | T3 |
| 5.8 | `shell_weave_read.rs`・`shell_weave_log.rs` | T3 |
| 5.9 | 入口 1 本・`ShellSource`・書き出しの根 | T7 |
| 5.10 | 番号の式・組の並び | T3 |
| 5.11 | `ShellHome`・`LenderKey` | T3 |
| 6.1, 6.2, 6.3, 6.4 | 番号の式・`LentKeys.known` | T3, T4 |
| 6.5, 6.6 | `SurfaceRenumber` | T7 |
| 6.7 | `doc/composite-shell.md` | 文書の見直し |
| 7.1, 7.2, 7.3 | `weave`・記録の表 | T3 |
| 7.4 | 欠けたときの大きさ・空の表・`SurfaceRenumber` | T7, 実機 |
| 7.5 | `bake_failures` の絞り込み | T7 |
| 7.6 | `ShellLoadError::Empty` を今のまま | T7 |
| 7.7 | `LentKeys` の戻りの確かめ・既存の `NestReport`・`shell_lender_cycle` | T3, T4 |
| 8.1, 8.2, 8.7, 8.8, 8.11 | 操作の当て方の表・`DressNote` | T6 |
| 8.3, 8.4, 8.5, 8.18 | 着せ替えの鍵 | T5, T6 |
| 8.6, 8.9 | `DefaultBinds::with_lenders`・`overlay_binds` | T6 |
| 8.10, 8.17 | 着脱を書かない形の決まり | T6 |
| 8.12, 8.13 | 今の借り口・`rebase_shell` | T6 |
| 8.14 | `hover` の表 | T6 |
| 8.15 | 記録の表 | T6 |
| 8.16 | `DressCarry`・`send_dress_restore` | T7 |
| 9.1, 9.2, 9.3, 9.4 | `dress_list` | T6 |
| 10.1, 10.2, 10.4, 10.5, 10.6, 10.7, 10.8 | `shell_weave_override.rs` | T8 |
| 10.3 | `lender.rs` の見出しの読み | T8 |
| 11.1, 11.2, 11.3, 11.4 | `shell_weave_picture.rs`・`ElementPath::lent` | T8 |
| 11.5, 11.6 | `animation_lender`・今の先勝ちの `warn!` | T8 |
| 12.1 | 空の `Lenders`・分岐の外の道を変えない | T0 |
| 12.2, 12.3, 12.4 | 読むだけの `find_lender`・パスの検査 | T3 |
| 12.5 | 目録と記憶を変えない | T7 |
| 13.1, 13.2 | 読み直しの道 | T7 |
| 14.1, 14.2, 14.3 | `shell_weave_log.rs`・`LoadRecords` | T3 |
| 15.1, 15.2, 15.3, 15.4, 15.5, 15.6 | `doc/composite-shell.md`・対応表・台帳 | 文書の見直し |
| 16.1, 16.2, 16.3, 16.4, 16.5, 16.6, 16.7, 16.8, 16.9 | 下の Testing Strategy・段の分け方 | — |

## Testing Strategy

テストは Windows で動かす。見本のシェルは、テストのコードの中の字と小さな画像で作り、配布されているシェルは使わない（16.4）。

| 番号 | 段 | 所 | 確かめること |
|---|---|---|---|
| T0 | 1 | compose・seriko・present | 合成でないシェル（検体と自作）で、変更の前に採った値と一致する: `\s` の答え・表示の指令の番号と `BindSet`・合成の計画・記録の行。複数を選べないカテゴリで「Y を着けて外す」「Y・Z を着けて Z を外す」「`mustselect` を外す」「`,,` の反転」を含める（16.2） |
| T1 | 1 | parsers `lender_tests.rs` | 書き方の読みの全部の形と断り方。`citypop.kero:11` を側と読まない。`alias.txt` の相手つきの行は今と同じ。`C:\a.png` は今と同じ |
| T2 | 1 | ghost `catalog_lender_tests.rs` | 3 つの表の行ごとの順。ほかのゴーストの中だけに在る名前は見つからない。最上位の合成シェルはゴーストの中を探さない。エイリアス・大文字小文字・`menu,hidden`・`descript.txt` の無いフォルダ |
| T3 | 1 | present `shell_weave_*tests.rs`（メモリ上の復号器と、テスト用の `ShellLocator`） | 使うサーフェスだけを読む。相手を足しても先の番号と絵が変わらない。2 回読んで同じ番号。両側から借りると別の番号。相手の相手・輪・欠け。読みの前後で相手のフォルダの一覧と中身が同じ（16.3）。記録の行数。測りの読みで記録 0 行 |
| T4 | 1 | compose `lent_keys_tests.rs`・seriko | 3.2 の 6 段それぞれの勝ち負け。割り当てた番号がどのスコープでも同じ絵へ戻る（6.1）。まとめ書きの先勝ち・頭の無い表が先・`-1`・輪。`\s`・文字の置き場所・台本の検査の答えが一致する |
| T5 | 1 | compose・present | 単体で組んだ計画と、借りて組んだ計画が、番号の写しを除いて等しい（`animation-sort`・`region`・`import`・`asis`・入れ子・画像だけの面への `surface.append` を含む）。`LeafTones` が組ごとの値を返す |
| T6 | 1 | seriko `bind_lent_*tests.rs` | 当て方の表の全部の升。E の決まり。`\![bind]` と `\s` の順を入れ替えて同じ集合。同じ番号の自前と相手が互いを点けない。隠れている間の反転。`hover`。一覧の値 |
| T7 | 1 | placement・runtime・seriko・areka | 最初に出すサーフェス（3 人目の名指し・シェルを替えた後の名指しを含む）。読み直しの前後で着せ替えの集合が等しい（カテゴリの設定が違う借り口を含む）。隠れているスコープの番号の引き継ぎ。書き出しと表示が同じ面になる。欠けたときの大きさの 4 段。起動・切り替え・読み直しが通り、前の番号が残らない。測りと表示の大きさの一致。別の合成シェルへ替えると番号を引き継がない。相手の絵が 1 枚欠けても切り替わる。自前の絵が欠けたら今と同じに失敗する |
| T8 | 2 | parsers・present・seriko | 置き換え・追記・範囲・除外。ほかのサーフェスの `pattern` から見ても上書きが効く。`シェル:画像` と数字だけの欄。フォルダの外を断る。自前と相手の着せ替えが同じ名前で両方動く。番号の重なりは相手が残り `warn!` 1 行で、残った相手のアニメーションは自前の着せ替えで点かない |

実機の確かめ（段 1 の終わりと段 2 の終わり）:
1. sakura と kero に別のシェルを使う合成シェルで、表情・アニメーション・当たり判定・着せ替え。
2. 相手のフォルダを消してからの起動・切り替え・`\![reload,shell]`。
3. 「Windows でしか測れない値」の表の全部。
4. 段 2 の後に、派生のシェルと、借りた表情の全部に小物を着せる例。

## Performance & Security

- 着せ替えの鍵は表を組むときに決めておき、毎フレームの経路で借り口の表を引くのは、合成の段に入るときの `sort` と着せ替えの判定だけにする。空の表では比べ 1 回で抜ける。
- 面の表はスコープの数だけ組むので、取り込んだ定義もその数だけ増える。`Lenders` と `LentKeys.tables` は共有する。
- 相手の `surfaces.txt` は、ほかの作者が書いた入力である。名前とパスの検査は読む前に行い、相手のフォルダの外は開かない。
- 畳み込みで写す行の上限（`MAX_COPIED_LINES`・1,048,576 行）は合成シェル全体で数える。取り込みの段で自前の分を先に取り置き、残りを相手の現れた順に使う。足りないサーフェスは `shell_lender_too_large` で断るので、相手が自前の定義を押し出すことは無い。この上限に届く合成シェルでは、5.10 が成り立たない。

## 討議で決めたこと

2026-12-23 の設計の討議で、開発者が次のとおり承認した。

1. **`mustselect` と、持たない名前（要件 8.7・8.8）**: 名前を持たない `mustselect` のカテゴリでは、着用で外れたパーツを外さない。
2. **番号の式**: 10 億から借り口ごとに 100 万の幅。作者にも読める代わりに、SHIORI に渡る数が 10 桁になる。
3. **欠けたときの窓の大きさ**: どのスコープも測れなければ 200×200。
4. **上書きと着せ替えの上書きの届く範囲**: どちらも直に借りた相手までとし、相手の相手には当てない。
5. **相手の割り当てた番号**: `まりか/*` の相手が合成シェルでも、相手が単体のときに割り当てられる番号（`\s[まりか/1000000001]`）は引けない。
6. **候補の欠けの扱い**: 合成シェルでは、自前の番号だけを並べた別名の行でも、無い番号を候補から除く。
7. **起動の時間とメモリの合格線**: 増える時間 2 秒以内・メモリ 1.1 倍以内。
8. **相手の `surfaces.txt` の崩れの記録**: `debug!` に下げ、合成シェルの作者の記録を埋めない。
9. **着脱を書かない形（要件 8.10）**: 今のサーフェスに名前が無ければ、控えの前に合成シェル自身の表を見る。要件 8.10 もこの順に直した。
10. **書き出しでの根の読み**: 合成シェルのときだけ、根の並びとエイリアスを利用者の記憶から読む。

2026-12-27 の実装前の討議で、開発者が次のとおり承認した。

11. **書き出しは読み取りだけ**: 合成シェルの書き出しでは、根を読む前に読み取りだけの旗を立て、利用者のフォルダを作らず、記憶も写さない。
12. **網羅台帳の担当**: 登記しない。`surface.alias` の行は、乱数で選ぶ分が残るので未対応のままになる。
13. **上書きの見出し**: 空白でなく `,` で区切る。
14. **SSP の測り**: 実装の最初に行ってよい。開発者の SSP が動いていれば、閉じてよい時を聞いてから始める。
