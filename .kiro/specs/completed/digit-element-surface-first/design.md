# Design Document: digit-element-surface-first

## Overview

**Purpose**: element定義のファイル名の欄が数字だけのとき、同じ番号のサーフェスを同じ名前の画像より先に見る。シェルの作者は、areka では子のサーフェス、SSP では `200.png` という 2 通りの見え方を 1 つのシェルで作れる。

**Users**: シェルの作者。文書の利用者には、キーフレームの文法を読む areka の開発者と SSP の側の読み手も含む。

**Impact**: 変わる判断は `crates/areka-emo-present/src/shell_target_digit_image.rs` の `resolve_digit_images` の 1 か所である。今は「画像が在れば画像」と決めている。これを「サーフェスが在れば書き換えない」に変え、切り抜きの警告の直しも同じ関数の中で行う。合成・焼く段・アニメーションは変えない。書き換えなかった欄は、今もサーフェスの番号の欄が通っている道をそのまま通る。

### Goals

- 両方が在る欄をサーフェスとして読む。自分だけを指す欄だけは、今までどおり画像として読む。
- サーフェスが在るかどうかを、子として置けるかどうかと同じ表で決める。
- 切り抜きの警告を、画像として読んだ行の分だけ直す。
- 文書とコメントを新しい順にそろえる。

### Non-Goals

- `surface:200` のような別の綴り。
- 合成・描画・アニメーション・当たり判定の変更。`--clipping` を子のサーフェスに効かせることも含む。
- `image` の値を読む実装（`element-keyframe-image`）。
- SSP の見え方の保証。

## Boundary Commitments

### This Spec Owns

- 数字だけの欄を、画像のファイル名へ書き換えるか、番号のまま残すかの判断。
- 画像として読んだ行の「切り抜かずに置く」という警告を、消すか「描かない」に替えるかの判断。
- 両方が在るときの `debug!` の文言と欄。
- 上の決まりを書いた文書・コメント・テストと、公開の頁の直しの文面。

### Out of Boundary

- `areka-parsers` は変えない（`ShellIssue` に欄を足さない）。
- `areka-emo-compose` はコメントだけを直す。`element_kind` の判定も、見出しの展開（`expand_targets_with`）も変えない。
- 無い番号・循環・箱の警告の文言と段。
- `/kiro-complete` や `workflow.md` など、共通の手順の文書。

### Allowed Dependencies

- `areka-emo-compose` の今ある公開の関数: `EmoWorld::build_with_images_quiet`・`EmoWorld::surface`・`element_kind`。
- `areka-parsers` の今ある公開の型と関数: `Shell`・`DefRef`・`AppendTarget`・`Element`・`ElementOptions::clipping`・`ElementClip::is_empty`・`ShellIssue`・`ElementOptionFault`。
- クレートの依存の足し外しは無い。どちらのクレートにも公開の関数を足さない。

### Revalidation Triggers

- `resolve_digit_images` の引数・戻り値・読む順の変更（`element-keyframe-image` がこの関数に `image` の値を通す予定）。
- 読み手が「切り抜かずに置く」を積む条件・綴り・順の変更（`crates/areka-parsers/src/shell/decode.rs` の `element_options`）。警告の対応づけがこの順に頼る。
- `AppendTarget` に種類が増えること（自分だけを指す欄の判断が見出しを読む）。
- サーフェスが在るかどうかが、欄の中身によって変わる畳み込みになること。今は見出し・行の数・`surface<数字>.png` だけで決まる。

## Architecture

### Existing Architecture Analysis

`load_shell_target_with`（`shell_target.rs`）の読み込みの順は次のとおり。本 spec が触るのは太字の 3 か所である。

1. ファイル名の一覧を取り、`surface<数字>.png` の表 `selection.images` を作る。
2. `parse_all` が `Shell` と崩れの一覧 `issues` を返す。
3. 別名のファイルを足す。
4. **`resolve_digit_images` が欄を書き換える。**
5. `build_core` が面の表を組み、画像の欄だけを焼く。
6. **`issues` を記録する。** 続けてほかの記録と、**両方が在るときの記録**を出す。

今は 6 が「画像として読んだ行の警告か」を 1 件ずつ判定している。この判定を 4 へ移し、6 は `issues` をそのまま記録するだけにする。

### 決めたこと

| 決めること | 採る形 | 理由 | 採らなかった形 |
|---|---|---|---|
| サーフェスが在るかの調べ方 | 書き換えの前に `EmoWorld::build_with_images_quiet(shell, images)` で面の表を 1 つ組み、`surface(番号)` を見て、判断の後に捨てる | 子として置けるかどうかと同じ表なので、範囲・除外・`surface.append*`・ファイル名だけのサーフェスの答えがずれない。公開の関数を足さない | 見出しから自分で数える（写す行の上限で捨てられたブレスを「在る」と答える）。合成や読み手のクレートに問い合わせを足す（並走中の spec と同じファイルを触る） |
| 警告と行の対応 | `shell.definitions` の順に行をたどり、element の番号とオプションの綴りが同じものどうしを、並んだ順に対応させる | 警告は、数字だけで切り抜きの読める行 1 つにつき 1 件、ブレスの登場順・行の順に積まれる。ブレスの中の並べ替えは同じ番号の行の順を変えないので、1 対 1 に対応する | ブレスの見出しも比べる（同じ見出しのブレスが 2 つ在ると分けられない）。警告に欄を足す（`areka-parsers` を変える） |
| 自分だけを指す欄の見分け | 見出しの記述子から除外を引いて残る番号が、欄の番号だけかどうかを見る | 面の表は、どのブレスの行かを答えない。番号の数で決めるので、綴りの違い（下の表）で結果が変わらない | 記述子が `Single` 1 つのときだけ認める（`surface200-200` が例外から外れ、何も描かれなくなる） |

### Technology Stack

今ある Rust 2024 のクレートだけで作る。足す依存は無い。

## File Structure Plan

### 本番のコード

- `crates/areka-emo-present/src/shell_target_digit_image.rs`: 読む順の判断・警告の対応づけ・両方が在るときの記録。`DigitImage`・`log_shadowed_surfaces`・`is_stale_issue` は消す。
- `crates/areka-emo-present/src/shell_target.rs`: 呼ぶ所だけを直す（`mut issues` で受ける・引数を足す・警告の選び分けを外す・記録の関数の名前と引数を替える）。今 994 行で、直した後は 992 行の見込みである。1,000 行を越えさせない。

### コメントだけを直すファイル

- `crates/areka-emo-compose/src/nesting.rs`: `element_kind` の説明。「同じ名前の画像が在る欄は…ここには来ない」を、画像として読むと決まった欄だけが来ない、に直す。
- `crates/areka-emo-compose/tests/fixtures/surface-nesting/surfaces.txt`: 4 行目のコメント。行の数は変えない。
- `crates/areka-emo-present/src/shell_target_nesting_tests.rs`: 3〜4 行目の「番号として残った欄」の説明。

### テスト

- `crates/areka-emo-present/src/shell_target_digit_image_tests.rs`: 本 spec のテストはここに足す。
- `crates/areka-emo-present/src/shell_target_quiet_tests.rs`: 記録を出さない入口のテストを 1 本足す。

### 文書

- `doc/keyframe-grammar.md`・`doc/COMPAT_ARCHITECTURE.md`・`doc/ideas/easing-grammar-2026-12-12.md`・`.kiro/specs/element-keyframe-image/brief.md`: 新しい順に直す。
- `.kiro/specs/completed/digit-element-surface-first/public-page-wording.md`（新しく作る）: 公開の頁とホワイトボードの、今の文と直した文の組。

## System Flows

欄 1 つの読み方:

```mermaid
flowchart TD
    A[数字だけの欄] --> B{同じ名前の画像が在る}
    B -- いいえ --> N[番号のまま残す]
    B -- はい --> C{自分だけを指す欄か}
    C -- はい --> I[画像のファイル名へ書き換える]
    C -- いいえ --> D{欄の番号のサーフェスが在る}
    D -- いいえ --> I
    D -- はい --> S[番号のまま残し 画像の名前を記録に集める]
```

- 番号のまま残した欄は、サーフェスが在れば子として置かれ、無ければ今の「指したサーフェスが無い」の警告になる。
- u32 を超える数は `element_kind` が `SurfaceOutOfRange` を返すので、サーフェスは無いものとして進む。
- 画像の名前に当たる欄が 1 つも無いシェルでは、面の表を余分に組まず、`shell` も `issues` も触らずに戻る。

## Requirements Traceability

| Requirement | Summary | Components | 確かめ方 |
|---|---|---|---|
| 1.1 | 両方が在ればサーフェス | `resolve_digit_images` | テスト 1 |
| 1.2 | サーフェスだけならサーフェス | 書き換えない道（今の動き） | テスト 1 |
| 1.3 | 画像だけなら画像 | `resolve_digit_images` | テスト 1 |
| 1.4 | どちらも無ければ警告 | 今の `NestReport` | テスト 1 |
| 1.5 | どちらのブレスでも同じ | `resolve_digit_images`（`definitions` をたどる） | テスト 1・2 |
| 1.6 | u32 を超える数 | `element_kind` の `SurfaceOutOfRange` | テスト 2 |
| 1.7 | 使わない画像を読まない | 焼く一覧から番号の欄を外す今の動き | テスト 1 |
| 1.8 | `200.png` と書いた欄 | 数字だけの欄だけを見る | テスト 2 |
| 2.1 | ブレスの見出しで定義 | 面の表 | テスト 3 |
| 2.2 | ファイル名だけのサーフェス | 面の表（`selection.images` を渡す） | テスト 3 |
| 2.3 | 除外で外れた番号 | 面の表 | テスト 3 |
| 2.4 | `surface.append*` だけの番号 | 面の表 | テスト 3 |
| 2.5 | 画像が在る欄に「無い」と警告しない | 画像が在る欄は、書き換わるか、在るサーフェスを指すかのどちらか | テスト 3 |
| 2.6 | `0200` | 番号はサーフェス、綴りは画像の名前で比べる | テスト 3 |
| 3.1 | 画像の切り抜き | 警告の対応づけ | テスト 5 |
| 3.2 | 両方が在る欄の切り抜き | 警告を残す | テスト 5 |
| 3.3 | 別々のブレスの同じ切り抜き | 警告の対応づけ | テスト 5 |
| 3.4 | 自分だけを指す欄 | `names_only` | テスト 4 |
| 3.5 | 長い循環 | 今の `NestReport` と描く段の飛ばし | テスト 4 |
| 3.6 | 空の切り抜き | 警告を `ClipEmpty` に替える | テスト 5 |
| 4.1 | `debug!` 1 行 | `log_surfaces_over_images` | テスト 1 |
| 4.2 | 両方が在るだけでは警告しない | 同上 | テスト 1 |
| 4.3 | 今の警告をやめる | `log_shadowed_surfaces` を消す | テスト 1 と、文言が残っていないことの検索 |
| 4.4 | 静かな読み込み | `records.emits()` の中で呼ぶ | テスト 6 |
| 5.1 | `doc/keyframe-grammar.md` | 文書の直し | 読み直し |
| 5.2 | `doc/COMPAT_ARCHITECTURE.md` | 文書の直し | 読み直し |
| 5.3, 5.4 | 議論の記録 | 文書の直し | 読み直し |
| 5.5 | `element-keyframe-image` の brief | 文書の直し | 読み直し |
| 5.6 | 公開の頁の文面 | `public-page-wording.md` | 読み直し |
| 5.7 | 公開の頁を出す | 完了のときの手順 | 公開した頁を開いて確かめる |
| 5.8 | ホワイトボード | `public-page-wording.md` と完了のときの手順 | 直した所を読み直す |
| 6.1, 6.2, 6.3 | テスト | テスト 1〜6 | `cargo test -p areka-emo-present` |
| 6.4 | 古い順のテストの置き換え | テスト 1 | 同上 |

## Components and Interfaces

| Component | 場所 | Intent | Req Coverage | Contracts |
|---|---|---|---|---|
| `resolve_digit_images` | `shell_target_digit_image.rs` | 欄の読みを決め、警告を直す | 1.1〜1.8, 2.1〜2.6, 3.1〜3.6 | Service |
| `names_only` | 同上 | 見出しの番号が 1 つだけかを見る | 3.4 | Service |
| `log_surfaces_over_images` | 同上 | 両方が在るときの記録 | 4.1〜4.4 | Event |
| 文書の直し | `doc/`・brief | 新しい順だけを書く | 5.1〜5.5 | − |
| 公開の文面と手順 | `public-page-wording.md` | 承認の後に出す | 5.6〜5.8 | − |

### 読み込み

#### `resolve_digit_images`

```rust
/// 数字だけの欄のうち画像として読むものを、そのファイル名へ書き換える。
/// 戻り値は、サーフェスを先に読んだために使わなかった同じ名前の画像。
pub(super) fn resolve_digit_images(
    shell: &mut Shell,
    issues: &mut Vec<ShellIssue>,
    names: &[String],
    images: &BTreeMap<u32, String>,
) -> BTreeSet<String>;
```

**前提**

- `issues` は、その `shell` を作った `parse_all` の結果で、並べ替えも間引きもしていない。
- `names` はシェルのフォルダのファイル名、`images` は `selection.images`。

**結果**

- 画像として読む欄は `path` がファイル名に替わり、ほかの欄は変わらない。画像の名前の選び方（大小文字を問わない・同じ数字の名前が複数在れば辞書順で最小）は今のまま。
- `issues` の `NestedSurface` は、対応する行の読みで次のように変わる。ほかの警告には触らない。

| 行の読み | `--clipping` の矩形 | 警告 |
|---|---|---|
| 番号のまま（両方が在る欄を含む） | どれでも | 残す |
| 画像 | 幅も高さも 1 以上 | 消す |
| 画像 | 幅か高さが 0 以下 | `fault` を `ClipEmpty` に替える（見出し・番号・綴りはそのまま） |

**対応づけの決まり**

- たどる順は `shell.definitions` の順。今の「全部の `surfaces` の後に全部の `appends`」の順にはしない。`DefRef` の `Surface` と `Append` 以外は読み飛ばす。
- 画像が在るかどうかによらず、`element_kind` が `Image` でなく `ElementOptions::clipping` が値を返す行を**全部**数える。数え落とすと、後ろの警告が 1 つずつずれる。
- 対応の鍵は（element の番号, オプションの綴り）の組。連結した文字列にはしない。
- 対応する行の無い `NestedSurface` は残す。

#### `names_only`

```rust
/// 見出しの番号（除外を引いた残り）が `id` 1 つだけか。
fn names_only(targets: &[AppendTarget], id: u32) -> bool;
```

- 範囲は両端を含み、向きを問わない。除外は書いた位置によらず全体に効く。どちらも `expand_targets_with` と同じ読み方である。
- 残る番号が無い見出しは偽。同じ番号を 2 度書いた見出しは 1 つと数える。
- 除外の範囲は番号へ広げない（`!0-4294967295` が書けるため）。含める範囲は読み手がシェル全体で 8,193 個までに抑えている。
- 知らない種類の記述子は無いものとして読む。

| 見出し | 中の欄 | 結果 |
|---|---|---|
| `surface200`・`surface.append200` | `200` | 自分だけを指す |
| `surface200` | `0200`（`0200.png` が在る） | 自分だけを指す（番号で比べる） |
| `surface200-200`・`surface200,200` | `200` | 自分だけを指す |
| `surface200,201,!201`・`surface199-201,!199,!201` | `200` | 自分だけを指す |
| `surface200,201`・`surface.append0-999` | `200` | 指さない |

見出しの読み方は、合成と焼く側に続く 3 つ目になる。片方の `expand_targets_with` は `pub(crate)` で、開くと並走中の 2 つの spec が触る `fold.rs` を直すことになるため、短い関数をここに置く。

#### `log_surfaces_over_images`

```rust
/// 同じ名前の画像よりサーフェスを先に読んだことを、読み込み 1 回に 1 行の `debug!` で残す。
pub(super) fn log_surfaces_over_images(files: &BTreeSet<String>);
```

- 宛先は `areka_emo_present::shell_target`、欄は `files`、文言は「shell: 数字だけの element定義を、同じ名前の画像が在ってもサーフェスとして読んだ」。
- `files` が空なら何も出さない。
- 呼ぶ所は `shell_target.rs` の `records.emits()` の中。
- `files` には、両方が在る欄で使わなかった画像の名前を、ほかの欄がその画像を使っていても載せる。例: `surface0` の `200` はサーフェス、`surface200` の `200` は画像になるシェルでも `200.png` が載る。

### 文書

| 場所 | 直した後に書くこと |
|---|---|
| `doc/keyframe-grammar.md` の「数字だけの欄」の項 | その番号のサーフェスが在ればサーフェス、無くて同じ名前の画像が在ればその画像。element の行でも `image` の値でも同じ。名前は綴りのまま比べる。`0200` の例も直す（サーフェス 200 が在ればサーフェス 200、無くて `0200.png` が在ればその画像）。element の行では、見出しの番号が 1 つだけのブレスの中にその番号を書いた欄は、同じ名前の画像が在ればその画像 |
| 同 8 章 | 「（この文法と同じ）」を消し、サーフェスと画像の両方が在るときは SSP が画像、この文法がサーフェスになり、違う絵になると書く |
| `doc/COMPAT_ARCHITECTURE.md` §8 の該当の行 | 新しい順・数え方（ブレスの見出しと `surface<数字>.png` を数え、`surface.append*` だけの番号は数えない）・自分だけを指す欄・`debug!` 1 行・SSP では `200.png` が描かれること（2.9.44 と 2.9.52 の測り）。「画像が在るシェルは SSP と同じ絵になる」を、サーフェスも在るときは違う絵になる、に直す。「画像を先に見るのは…」の理由を決め 86 の新しい理由に替え、出典の欄に本 spec の名前を足す |
| `doc/ideas/easing-grammar-2026-12-12.md` の決め 86（表の行と本文） | 新しい順。理由＝作者が SSP 向けの代わりの絵を用意できる。弱点＝両方が在るシェルでは SSP と違う絵になる・後からサーフェスを足すと意味が変わる。自分だけを指す欄は画像。「画像を先に見る」は採らなかった形へ移す |
| 同「SSP の側と議論になりそうな所」と 13 章の 2 か所 | サーフェスの有る無しで意味が変わる、に直す。「ぶつからなくなった」「86 で揃えた」は、その番号のサーフェスが在ると SSP と違う絵になる（両方が在れば SSP は画像を描き、サーフェスだけなら SSP はその部品を描かない）、に直す |
| `.kiro/specs/element-keyframe-image/brief.md` の Current State と制約の行 | 番号のサーフェスが在れば部品として置き、無くて同じ名前の画像が在ればその画像。同じ文書の「`image` の値の数字だけの欄も、element の行と同じに読む」の行には、自分だけを指す欄の例外は element の行だけのもので、`image` の値には無いと足す（キーフレームのブレスは見出しにサーフェスの番号を持たない） |

`doc/keyframe-grammar.md` には areka の内部の話（記録の段・関数の名前）を書かない。

### 公開の頁とホワイトボード

どちらもリポジトリの外に在り、公開の頁は誰でも読める。実装の中では文面を用意するところまで行い、直すのは開発者の承認の後にする。

**実装の中で行うこと**

1. 公開の頁とホワイトボードを、読むだけの操作で開く。
2. 公開の頁の 3 か所（「今の SSP で開いたとき」の 4 つ目の項・「今の書き方に足す物は、これで全部」の前置き・その表の「絵の行のファイル名の欄」の行）について、今の文と直した文の組を `public-page-wording.md` に書く。直した文には、自分だけを指す欄の扱いも入れる。areka の作りや spec の名前は書かない。新しい順にすると正しくなくなる文がほかに在れば、同じ形で組に入れる。
3. ホワイトボードに古い順が在れば、同じファイルに今の文と直した文の組を書く。無ければ「古い順の記述は 0 か所」と書く。
4. 実装の完了の報告で、公開の頁とホワイトボードの 2 件の承認を、完了の承認とは別に求める。公開の頁が `main` より少し先に新しい順になることも、そこに書く。

**承認の後に行うこと**（`/kiro-complete` のステップ 2 のコミットの前）

全体テストの後に `doc/ideas/` を直すと全体テストの回し直しになるので、その前に済ませる。このとき `public-page-wording.md` はまだ `completed/` へ移っていない。

1. 公開の頁の今の版を読み直し、`public-page-wording.md` に書いた所（公開の頁は 4 か所）が、用意した「今の文」と同じことを確かめる。違えば止めて報告する。
2. 用意した文面に替え、頁の頭の「第 N 版」を 1 つ進めて出す。出し方は `doc/ideas/easing-grammar-2026-12-12.md` の「公開の頁」の項に従う。書き方は変えないので、頁の中の読み手と例は直さない。出した頁を開き、文と例の表示を確かめる。
3. ホワイトボードに直す所が在れば直す。
4. `doc/ideas/easing-grammar-2026-12-12.md` の公開の頁の版と日付を合わせ、ステップ 2 のコミットに入れる。

承認が出なければ、どちらも触らず、版の番号も変えない。そのときは同じ文書の「公開の頁」の項に、頁が古い順のまま残っていることを 1 行書き、同じステップ 2 のコミットに入れる。

この手順は `tasks.md` のチェックの項目にしない。承認を待つ間、完了の検査が未完了のタスクで止まるためである。代わりに、`tasks.md` の `## Implementation Notes` に「公開の頁とホワイトボードは、承認の後、`/kiro-complete` のステップ 2 のコミットの前に直す」と 1 行書く。`/kiro-complete` の初めの棚卸がこの節を読む。

## Error Handling

新しい失敗の道は無い。記録の変化は次のとおり。

| 場面 | 今 | 変えた後 |
|---|---|---|
| 両方が在る | `warn!` 1 行 | `debug!` 1 行 |
| 両方が在り、切り抜きも在る | 警告なし（画像を切り抜く） | 「切り抜かずに置く」の `warn!` |
| 両方が在り、読むと循環する | 警告なし（画像を描く） | 入れ子の循環の `warn!`。コマの行がその循環を閉じるシェルでは、pattern の循環の `warn!` も出る。画像は描かない |
| 両方が在り、子のサーフェスが箱を持つ | 警告なし（画像を描く） | 画像が無いときと同じ、箱を親の中に置かないという `warn!` |
| 両方が在り、その画像が壊れていて、ほかに使う element が無い | 焼く失敗の `error!` | 出ない（画像を読まない） |
| 画像として読み、切り抜きが空 | 警告なしで描かれない | 「描かない」の `warn!` |

## Testing Strategy

どれもメモリ上の復号器と一時フォルダのシェルで `load_shell_target` を通す（今の手伝い `load`・`elements` を使う）。`load` には復号器へ入れない画像の名前を、`elements` には見るサーフェスの番号を、引数で渡せるようにする。警告は、見たい文言で選んでから数える（`surface.append*` の先が無いシェルでは、畳み込みが別の `warn!` を出すため）。実機と GPU は要らない。

1. **4 通りの組み合わせ**（1.1〜1.5・1.7・4.1〜4.3・6.1・6.4）: 置いたものと記録の両方を見る。両方が在るときは、欄を `surface0` に 2 行、`surface.append0` に 1 行書き、どれも `Surface(200)`、`warn!` は 0 行、`debug!` は `files={"200.png"}` の 1 行。`200.png` を復号器に入れずに読み、焼く失敗も 0 件。今の `image_wins_over_the_surface_and_is_reported_once` はこれに置き換える。
2. **範囲の外と拡張子つき**（1.6・1.8）: `4294967296` は画像が在れば画像、無ければ警告。`200.png` と書いた欄は、サーフェス 200 が在っても画像。
3. **在るかどうかの数え方**（2.1〜2.6）: どれも `200.png`（`0200` の欄では `0200.png`）を置いて読む。サーフェスになるのは、列挙・範囲・欄より後ろのブレス・`surface200.png` だけ・`0200`。画像になるのは、除外で外れた番号と `surface.append200` だけの番号で、「指したサーフェスが無い」は 0 行。
4. **自分自身を指す欄**（3.4・3.5）: `names_only` の表の見出しを全部通し、画像になるか番号のままかを見る。互いを指す `surface200` と `surface201`、`surface200,201` の中の `200` では、循環の `warn!` が出て、同じ名前の画像は焼かれない。
5. **切り抜きの警告**（3.1〜3.3・3.6）: 両方が在る欄は警告を残す。同じ番号・同じ綴りの切り抜きを、画像の欄と子の欄が別々のブレスに持つシェルで、子の側の見出しの警告だけが残る。ブレスの順を入れ替えた形と、`surface.append*` が `surface*` より先に在る形も通す。空の切り抜きは `200.png` と書いたときと同じ文言になる。
6. **記録を出さない入口**（4.4）: `shell_target_quiet_tests.rs` の `assert_quiet_matches_emit` に、両方が在るシェルを通す。

確かめるコマンドは `cargo test -p areka-emo-present`。検体のコメントを直すので `cargo test -p areka-emo-compose` も 1 回通す。全体テストは `/kiro-complete` の 1 回だけである。

## Performance & Scalability

画像の名前に当たる数字だけの欄を持つシェルだけ、面の表を 1 回余分に組む。同じ組み方は読み込みの中で今も 1 回行われており、増えるのはそれと同じ 1 回分である。所要は測っていない。手元のシェルの element の行 5,425 本に、数字だけの欄は 0 本だった。

## Open Questions / Risks

設計の討議（2026-12-23）で問いは 2 つとも決まった。残る問いは無い。

- `debug!` に載せるのは、その欄に使わなかった画像。ほかの欄が使っていても載せる。
- 公開の頁とホワイトボードは、承認の後、`/kiro-complete` のステップ 2 のコミットの前に直す。

リスク: 並走中の `window-snap-other-windows` が `DefRef` に種類を 1 つ足す。読み飛ばす枝が在るので、どちらが先に着地しても直しは要らない。
