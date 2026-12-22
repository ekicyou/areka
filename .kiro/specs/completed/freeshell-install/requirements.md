# Requirements Document

## Project Description (Input)
特定のゴーストに属さないシェル（フリーシェル）の配布物を areka に投げ込んでも入らない。`type,shell` は `accept` が今のゴーストの名前に合うときだけ入り、`accept` が無い書庫と `install.txt` が無い書庫は断られる。利用者はゴーストの `shell/` に手で置くしかない。ゴーストの作者は自分のゴーストの中に写しを持つしかなく、元のシェルが更新されても古いまま残る。シェルの作者には、シェルだけを公開して更新まで届ける置き場が無い。

この spec は、`install.txt` でフリーシェルと名乗る書庫（`type,freeshell` と、`accept` の無い `type,shell`）を受け入れ、根の最上位の `shell/<名>/` に入れる。ゴーストは「自分の中の `shell/` → 最上位の `shell/`」の順に探して使う。`homeurl` を持つフリーシェルはネットワーク更新できる。フリーシェルのフォルダにはゴーストの記憶を書かない。詳細は `brief.md`（特に「Approach」「要件の段で決めること」「2026-12-20 棚卸59の再測定」の節）。

## Introduction
この spec は、フリーシェルを「入れる・探して使う・更新する」の 3 つを、最上位の `shell/` という 1 つの置き場の上に作る。`accept` のある `type,shell` と `type,supplement` の入れ方は変えない。優先度の区分は A、版は v0.5.0。

**フリーシェルは areka が定める仕様**である。最上位の `shell/`、種別 `type,freeshell`、探す順、記憶の置き場は ukadoc にも SSP にも無い。合わせる相手が無いので、この spec が書式と振る舞いを決め、作者向けの文書 `doc/freeshell.md` を書式の基準にする。ukadoc にある語（`install.txt`・`descript.txt` のキー、イベント、さくらスクリプトのタグ）は、ukadoc の意味のまま使う。

要件の討議で決めたことは、末尾の「決めたこと」にまとめた。

この文書で使う語:
- **根**: areka がゴースト・バルーンを探すフォルダ。並びで何本でも登録できる。
- **ゴーストの中のシェル**: `<根>/ghost/<ゴースト>/shell/<名>/` のシェル。
- **最上位のシェル**: `<根>/shell/<名>/` のシェル。どのゴーストにも属さない。
- **エイリアスのシェル**: 開発中のフォルダを、ゴーストの名前と組で登録したシェル（完了 `dev-folder-alias`）。
- **フリーシェルの書庫**: 要件 1.1 か 1.2 に当たる書庫。正式な種別は `type,freeshell`。`accept` の無い `type,shell` も同じものとして受ける。世の中で「フリーシェル」と呼ばれる配布物の全部を指す語ではない。`install.txt` の無いシェルのデータは、ゴーストに合わせて編集してから使う素材と見なし、フリーシェルの書庫に数えない。
- **シェルの識別子**: シェルを見分ける名前。`descript.txt` の `id`、無ければそのフォルダの `install.txt` の `directory`、それも無ければフォルダ名。
- **書ける根**: 利用者のデータを書く根。配布物のフォルダ（実行ファイルの隣）の物は、書く前にここへ写す（完了 `areka-P0-user-data-root`）。

## 調べて分かったこと

| 事柄 | 分かったこと | 根拠 |
|---|---|---|
| `accept` の無い `type,shell` | `accept` は「特定ゴーストに渡す内容では必ず用いる」。無いときの行き先は書かれていない | ukadoc「Install設定」の `accept` |
| SSP の仕組み | どのゴーストにも属さないシェルの置き場は無い。シェルは 1 体ずつゴーストに入れる | SSP ヘルプ「コンテンツを追加する」 |
| 今「フリーシェル」と呼ばれる配布物 | ゴーストに合わせて編集することを前提にした素材。この spec の書式に沿って作られた物ではないので、書式を決める根拠にしない | 開発者の説明 |
| `install.txt` の無い書庫 | 正典では自動インストールの対象にならない。areka も今のまま受け入れない | ukadoc「インストール」 |
| シェルの `descript.txt` | `name` と `type` は必須で、`descript.txt` が用意されていないとシェルとして認識されない | ukadoc「シェルの作成」 |
| `id` は一意か | 一意とは限らない。手元のゴーストの書庫 1 本（`Kunigunde2.nar`）で、`shell/master` と `shell/black_jsk` が同じ `id` を持つ | 書庫の `descript.txt` を読んだ |
| シェルの層の記憶 | シェルのフォルダの `profile/areka/` へ向く所は、起動と切り替えの 2 か所。今は、この層へ覚える値を書く機能が areka に無い | `crates/areka-ghost/src/runtime.rs` 654 行・258〜261 行 |
| 投げ込みの入口 | 最上位に `install.txt` が無い書庫は、インストールの手続きへ渡らず、ただのファイルとして `OnFileDrop2` になる | `crates/areka/src/file_drop.rs` の `sort_drops` |
| 更新の順 | 「ネットワーク更新」は、ゴースト → シェル → バルーンの順に、それぞれの `homeurl` で更新する | `crates/areka/src/update/mod.rs` の `CURRENT_ALL` |

## Boundary Context
- **In scope**:
  - 根の最上位の `shell/`（目録・根の並び・書ける根への写し）。
  - 2 種類のフリーシェルの書庫の受け入れ（投げ込み・メニュー・台本・起動の引数や関連付けの、今あるすべての入口）。
  - 「エイリアス → ゴーストの中 → 最上位」の順に探すこと。メニュー・切り替え・起動のシェル・更新の対象に効かせる。
  - 最上位のシェルを使うときの記憶の置き場。
  - 最上位のシェルのネットワーク更新。
  - シェルの識別子を引く関数（シェルの分だけ）。
  - 記録・作者向けの文書・対応表（`doc/COMPAT_ARCHITECTURE.md`）・網羅台帳の行・決定論のテスト・実機の確かめ。
- **Out of scope**:
  - `accept` のある `type,shell`・`type,supplement`・`accept` の無い `type,supplement`（今までどおり失敗）。
  - 2 つのシェルを組み合わせること（`composite-shell`）。
  - 識別子をゴースト・バルーン・劇へ広げること、ライセンスや「借りないで」の印（`ghost-material-metadata`）。
  - `type,package`（`install-package-type`）、更新のイベントの順（`network-update-canon-order`）、更新の確かめの設定（`update-check-options`）、`other_homeurl_override`。
  - `homeurl` を持たないシェルの更新と、更新のエンジンの変更。
  - シェルの切り替えでバルーンも替えること（`shell-companion-balloon`）、シェルの UUID での指定（`ghost-uuid`）。
  - `install.txt` の無い書庫を、中身からシェルと見分けて入れること。
  - フリーシェルの削除の画面。
  - 開発用の `--dump-shell` で最上位のシェルを探すこと。
- **Adjacent expectations**:
  - `ghost-material-metadata` は、ここで作る最上位の `shell/` と識別子の関数を使い、ほかの種別へ広げる。
  - `composite-shell` とは互いを待たない。最上位の `shell/` から借りる分は、後に着地する方が受け持つ。
  - エイリアスのシェルの記憶は、今までどおりエイリアスのフォルダに書く（完了 `dev-folder-alias` の要件 9.1）。
- **同じウェーブ（C45）の約束**:
  - `crates/areka-ghost/src/catalog_tests.rs` に触らず、テストは新しいファイルに置く（`readme-viewer` が触る）。
  - `readme-viewer`（`crates/areka/src/menu/{readme_window,readme_load}.rs`・`crates/areka-parsers/src/package/readme_names.rs`・`crates/areka-reactor/`）、`reactor-cycle-first-open`、`window-snap-other-windows`、`element-transform-draw`、`balloon-append-tags` の受け持つファイルに触らない。
  - 依存のクレートを足さない・外さない（`Cargo.toml`・`Cargo.lock`）。
  - `dist/README.txt` に触らない。

## Requirements

### Requirement 1: フリーシェルの書庫の受け入れ
**Objective:** As a areka の利用者, I want フリーシェルとして配布されている書庫をそのまま投げ込むと入ること, so that 手でフォルダに置かずに使える

#### Acceptance Criteria
1. When `type,shell` で `accept` の無い書庫がインストールされた, the areka shall その書庫を断らず、最上位の `shell/<directory>/` に入れる。`accept` の値が空の行は、行が無いのと同じに扱う。
2. When `type,freeshell` の書庫がインストールされた, the areka shall 最上位の `shell/<directory>/` に入れる。
3. If `type,freeshell` の書庫に `accept` の値がある, the areka shall その値を照合に使わず最上位へ入れ、使わなかったことを記録に残す。
4. When `type,shell` で `accept` の値がある書庫がインストールされた, the areka shall 今までどおり、今のゴーストの名前と照合し、合えばそのゴーストの中へ入れ、合わなければ `OnInstallRefuse` で断る。
5. If `type,supplement` の書庫に `accept` が無い, the areka shall 今までどおり失敗として扱う。
6. The areka shall フリーシェルの書庫を、今のゴーストの名前に関わらず受け入れる。起動中のゴーストがエイリアスのフォルダから動いているとき、ゴーストがまだ起きていないとき（起動の前のインストール）も同じとする。
7. If フリーシェルの書庫の `directory` が `master`（大文字と小文字は区別しない）である, the areka shall 1 バイトも書かずに断り、`OnInstallFailure`（`unsupported`）を知らせ、理由を記録に残す。`master` はゴーストの標準のシェルの名前なので、入れてもほとんどのゴーストで隠れる。
8. If フリーシェルの書庫の最上位に `descript.txt` が無い, the areka shall 1 バイトも書かずに断り、`OnInstallFailure`（`invalid type`）を知らせ、理由を記録に残す。入れてもシェルとして認識されず、一覧に出ない。

### Requirement 2: `install.txt` の無い書庫は今のまま
**Objective:** As a ゴーストの作者, I want 編集して使う素材のシェルが、完成したシェルとして勝手に入らないこと, so that 一覧に使えないシェルが並ばない

#### Acceptance Criteria
1. If 最上位に `install.txt` の無い書庫が投げ込まれた, the areka shall 中身がシェルに見えてもインストールせず、今までどおりファイルとしてゴーストへ知らせる（`OnFileDrop2`）。
2. If 最上位に `install.txt` の無い書庫が投げ込み以外の入口に渡された, the areka shall 今までどおり失敗（`OnInstallFailure` の `invalid type`）を知らせ、1 バイトも書かない。

### Requirement 3: 最上位の `shell/` への入れ方と知らせ
**Objective:** As a areka の利用者, I want フリーシェルがバルーンと同じ決まりで入り、入ったことがゴーストから知らされること, so that 入れた物の行方が分かる

#### Acceptance Criteria
1. The areka shall 入れる根を、バルーンと同じ決まり（同じフォルダ名のシェルが見えていればその根、無ければ見つかるいちばん上の根・一時の置き場とエイリアスは除く）で決める。`shell/` が無ければ作る。
2. When 同じフォルダ名の最上位のシェルがある, the areka shall 今の上書きと `refresh`・`refreshundeletemask` の決まりで入れる。`descript.txt` の `name` が入れる前と違えば、両方の名前を警告として記録に残す。
3. When 配布物のフォルダ（実行ファイルの隣の根）にある最上位のシェルへ上書きする, the areka shall 先に書ける根へ写し、写しのほうへ書く。
4. If 入れる途中で失敗した, the areka shall 今のインストールと同じに、入れる前の状態へ戻し、失敗を知らせる。
5. When フリーシェルを入れ終えた, the areka shall 今のインストールと同じ順でイベントを送り、識別子には正典の `shell`（`type,freeshell` でも同じ）、場所には入れたフォルダのパスを載せる。
6. Where フリーシェルの書庫に利用条件のファイルがある, the areka shall 今のインストールと同じに、書く前に利用条件を示して受諾を尋ねる。
7. Where フリーシェルの書庫にバルーンが同梱されている, the areka shall そのバルーンを、シェルを入れた根の最上位の `balloon/<名>/` に入れる。ほかの根に同じフォルダ名のバルーンがあれば、どちらが隠れたかを記録に残す。
8. When フリーシェルを入れ終えた, the areka shall そのシェルを `\![change,shell,lastinstalled]` の相手にし、どのゴーストの台本からでも切り替えられるようにする。ただし、要件 3.9 のとおり隠れているときは該当なしとして切り替えず、理由を記録に残す。
9. If 入れたフリーシェルが、今のゴーストの中の同じフォルダ名のシェルかエイリアスのシェルに隠れる, the areka shall 隠れたことを記録に残す。

### Requirement 4: 探す順と切り替え
**Objective:** As a ゴーストの作者, I want 最上位のシェルを自分のゴーストから名前で使えること, so that シェルの写しをゴーストの中に持たずに済む

#### Acceptance Criteria
1. The areka shall ゴーストのシェルを「エイリアスのシェル → ゴーストの中のシェル → 最上位のシェル」の順に探す。
2. When シェルが名前で指された, the areka shall エイリアスのシェルとゴーストの中のシェルを今までどおり 1 つにまとめて `descript.txt` の `name`、フォルダ名の順に照合し、どちらも合わないときだけ最上位のシェルを同じ順に照合する（ゴーストの中の `master` が、`name` の値が `master` の最上位のシェルに負けない）。
3. The areka shall 最上位のシェルを根の並びの順に探し、同じフォルダ名なら先の根のものを使い、隠れたものを記録に残す。同じ根の中はフォルダ名の順に並べる。
4. When `\![change,shell,名前]` が最上位のシェルに当たった, the areka shall ゴーストの中のシェルへの切り替えと同じ手順とイベントで切り替える。
5. The areka shall 右クリックのメニューの「シェル」の一覧に、エイリアスのシェルとゴーストの中のシェルの後ろに続けて最上位のシェルを並べる。`menu,hidden` のシェルと、前の段に隠れたシェルは並べない。`menu,hidden` のシェルも、同じフォルダ名の後の段のシェルを隠す。
6. When `\![change,shell,random]` が指された, the areka shall 最上位のシェルを候補に入れない。
7. The areka shall `\![open,explorer,shell,名前]` でも要件 4.1・4.2 と同じ順に探す。
8. If `--ghost` の絶対パスで作られた一時の置き場が根の並びにある, the areka shall その置き場では最上位のシェルを探さない。
9. When 最上位の `shell/` にシェルが 1 つも無い, the areka shall メニュー・切り替え・起動のシェルを、この spec の前と同じに動かす。
10. When `ghost/` も `balloon/` も無く、`shell/` に読めるシェルが 1 つ以上あるフォルダが置き場として足された, the areka shall 空の置き場として警告しない。
11. While ゴーストの中の `shell/` に同じ名前のフォルダがある, the areka shall そこに `descript.txt` が無くても、同じフォルダ名の最上位のシェルをそのゴーストから隠す（フリーシェルを入れただけで、今あるゴーストの姿を変えない）。

### Requirement 5: 起動のシェル
**Objective:** As a areka の利用者, I want 最上位のシェルに着替えたまま終えたら、次も同じ姿で起きること, so that 毎回選び直さずに済む

#### Acceptance Criteria
1. When 最上位のシェルを使っていたゴーストを起動した, the areka shall 記憶したフォルダ名を要件 4.1 の順に探し、見つかったシェルで起こす。
2. If 記憶したシェルがどの段にも無い, the areka shall 今までどおり、警告を記録に残して既定のシェルで起こす。
3. When シェルを選んだ記憶の無いゴーストを起動した, the areka shall 既定のシェルの名前（`seriko.defaultsurfacedirectoryname`、無ければ `master`）も要件 4.1 の順に探す。
4. If 記憶した名前が 1 段のフォルダ名でない（`..`・区切り・絶対パス）, the areka shall 最上位の `shell/` の外を指すフォルダを使わない。
5. When 最上位のシェルを使っているゴーストが読み直された（更新の後・`\![reload,ghost]`・`\![reload,shell]`）, the areka shall 同じ最上位のシェルのまま起こし直す。同じフォルダ名のシェルが後からゴーストの中に入っていても替えない。次の起動では要件 4.1 の順に探す。

### Requirement 6: ネットワーク更新
**Objective:** As a シェルの作者, I want `homeurl` を書いたフリーシェルが利用者の手元で更新されること, so that 直したシェルを全員に届けられる

#### Acceptance Criteria
1. When 今のシェルが最上位のシェルで、`descript.txt` に `homeurl` がある, the areka shall メニューの「ネットワーク更新」と `\![update,shell]` で、そのフォルダを更新する。
2. When `\![updateother,--shell=名前]` が指された, the areka shall ゴーストの中のシェルに `name` の合うものが無ければ、最上位のシェルから探して更新する。
3. If 更新する最上位のシェルが配布物のフォルダ（実行ファイルの隣の根）にある, the areka shall 先に書ける根へ写し、写しのほうを更新する。
4. The areka shall 最上位のシェルの更新で、更新の順・イベント・失敗の扱い・`homeurl` の無い対象を飛ばす決まりを、ゴーストの中のシェルと同じにする。
5. When 今のシェル（最上位）の更新で中身が変わった, the areka shall 更新を頼んだゴーストを、今までどおり読み直す。
6. While ほかのゴーストが同じ最上位のシェルを使っている, when そのシェルが更新か上書きで変わった, the areka shall ほかのゴーストを読み直さず、変わったシェルとそのゴーストの名前を記録に残す。ほかのゴーストには、次の起動・切り替え・読み直しから新しい中身が効く。
   - インストールの上書きで変わったときは、今のゴーストも読み直さない。
7. The areka shall ゴーストの中のシェルが自分の `homeurl` を持つときの扱い（ゴースト、シェルの順に、それぞれの `homeurl` で更新する）を変えない。

### Requirement 7: 記憶の置き場
**Objective:** As a areka の利用者, I want シェルが更新されたり入れ直されたりしても、ゴーストごとの記憶が消えないこと, so that 安心してフリーシェルを複数のゴーストで使える

#### Acceptance Criteria
1. While ゴーストが最上位のシェルを使っている, the areka shall シェルの層の記憶を、そのゴーストの `<master>/profile/areka/` の下に、シェルの識別子ごとに分けてしまう。
2. The areka shall 要件 7.1 を、起動のときと、走っている途中でシェルを切り替えたときの両方に当てる。
3. The areka shall 最上位のシェルのフォルダに記憶を書かず、そこに `profile/areka/` があっても読まない。
4. When 2 つのゴーストが同じ最上位のシェルを使っている, the areka shall それぞれの記憶を混ぜない。
5. While ゴーストがゴーストの中のシェルかエイリアスのシェルを使っている, the areka shall 今までどおり、そのシェルのフォルダの `profile/areka/` を使う。
6. If シェルの識別子にフォルダ名に使えない字・区切り・`..` が含まれる, the areka shall 要件 7.1 の置き場の外へ書かず、違う識別子の記憶を同じ所にしまわない。大文字と小文字だけが違う識別子は、フォルダ名の比べ方と同じに、同じ識別子と見なす。長い識別子は、識別子の全体から計算した値を付けて縮めた名前にしてよい。

### Requirement 8: シェルの識別子
**Objective:** As a ゴーストや劇の作者, I want シェルを、置かれたフォルダの名前に頼らずに見分けられること, so that 利用者がフォルダを置き直しても同じシェルと分かる

#### Acceptance Criteria
1. The areka shall シェルの識別子を、`descript.txt` の `id` → そのフォルダの `install.txt` の `directory` → フォルダ名の順に、最初に見つかった空でない値で決める。
2. The areka shall 最上位のシェルを使い始めるときに、識別子と、どの段で決まったかを記録に残す。
3. If 最上位の `shell/` の別のフォルダ 2 つが同じ識別子を持つ, the areka shall かぶりを警告として記録に残し、両方を使えるままにする。この 2 つは要件 7.1 の記憶を共有する。
4. The areka shall シェルの切り替えと起動の記憶で指す名前を、今までどおり `name` とフォルダ名にし、識別子では引かない。
5. If 更新などでシェルの識別子が変わった, the areka shall 前の識別子の記憶を引き継がず、消さずに残す。

### Requirement 9: 開発用のエイリアスとの重なり
**Objective:** As a シェルの作者, I want 開発中のシェルのフォルダが、インストールや更新で書き換えられないこと, so that 作りかけの物を失わない

#### Acceptance Criteria
1. If エイリアスの先のフォルダが、最上位の `shell/` のシェルと同じ・その下・その上にある, the areka shall そのエイリアスを使わず、今の「根の中を指すエイリアス」と同じ警告を記録に残す。
2. The areka shall エイリアスのフォルダを、フリーシェルのインストールの入れ先にも、更新の書き込み先にもしない。

### Requirement 10: 記録
**Objective:** As a areka の開発者, I want 書庫の見分けと入れ先の判断を記録だけで追えること, so that 「入らない」という報告の原因を調べられる

#### Acceptance Criteria
1. When フリーシェルの書庫を受け入れた, the areka shall 種別（`type,freeshell` か `accept` の無い `type,shell` か）と入れ先のフォルダを記録に残す。
2. When 起動のシェルか切り替えの相手が最上位のシェルに決まった, the areka shall どの段・どの根から見つかったかを記録に残す。
3. The areka shall 最上位のシェルの読み取り・写し・記憶の失敗を、記録の無いまま捨てない。

### Requirement 11: 文書と台帳
**Objective:** As a シェルの作者, I want フリーシェルの書式と areka での動きを 1 つの文書で読めること, so that 迷わずに areka のフリーシェルを作れる

#### Acceptance Criteria
1. The 作者向けの文書 shall フリーシェルの書式の基準として次を書く: areka が定めた仕様であること、`install.txt` と `descript.txt` のキーごとの意味・必須かどうか・書かないときの扱い、そのまま使える書き方の例、入れ先、断られる書き方（`install.txt` が無い・`descript.txt` が無い・`directory` が `master`）、探す順、記憶の置き場、上書きと更新の動き。
2. The 作者向けの文書 shall `homeurl` の書き方と、更新するとそのシェルを使うすべてのゴーストの見た目が変わること、シェルをゴーストに同梱したまま自分の `homeurl` も持たせると、ゴーストの更新とシェルの更新が同じファイルを書き合うことを書く。
3. The 作者向けの文書 shall `descript.txt` の `id` を、シェルごとに違う値にすることと、公開した後に `id` を足したり変えたりすると、利用者の手元の記憶が引き継がれないことを書く。
4. The 対応表 shall `accept` の無い `shell` を失敗とする今の行、シェルの `lastinstalled` を今のゴーストのものに限る行、シェルの書庫に同梱されたバルーンの行き先の行を改め、`supplement` の行を残し、最上位のシェル（置き場・種別・探す順）を areka 独自の仕様として 1 行足し、`doc/freeshell.md` を指す。
5. The 作者向けの文書 shall `doc/` の 1 枚とし、`dist/README.txt` には行を足さない。書式を変えるときは、この文書を先に直す。利用者向けの説明の中身は `user-manual-book` の brief へ渡す。
6. The 網羅台帳 shall `descript_install` の `type`・`accept` と、`descript_shell` の `homeurl`・`id` の行を、この spec の後の振る舞いに合わせる。

### Requirement 12: 確かめ
**Objective:** As a areka の開発者, I want 受け入れ・探す順・記憶・更新を決定論のテストと実機で確かめること, so that 利用者のデータを壊さないことを示せる

#### Acceptance Criteria
1. The 確かめ shall 要件 1・2 の分かれ目（2 種類の受け入れ、`directory` が `master` の断り、`descript.txt` が無いフリーシェルの断り、`accept` のあるシェル、`accept` の無い `supplement`、`install.txt` の無いシェルの書庫）を決定論のテストで固定する。
2. The 確かめ shall 要件 4・5 の探す順（エイリアス・ゴーストの中・最上位の隠し方、名前の段ごとの照合、根の順）を決定論のテストで固定する。
3. The 確かめ shall 最上位のシェルを使うゴーストの記憶が、シェルの `refresh,1` の入れ直しと更新の後も残り、シェルのフォルダに何も書かれないことを、起動と切り替えの両方について決定論のテストで固定する。
4. The 確かめ shall 最上位のシェルの更新（今のシェル・`updateother`・書ける根への写し・`homeurl` なし）を、偽の取得口を使う決定論のテストで固定する。
5. The 確かめ shall テストの書庫をテストの中で作り、実物のフリーシェルをリポジトリに入れない。一時のフォルダはワークツリーの `target\` の下に置く。
6. The 確かめ shall 自作のフリーシェルの書庫で、投げ込み・メニューでの切り替え・再起動の後の姿・更新を実機で確かめる。

## 決めたこと

要件の討議で、次のとおり決めた。

| 議題 | 決めたこと | 要件 |
|---|---|---|
| 仕様の立場 | areka が定める仕様とし、`doc/freeshell.md` を書式の基準にする。SSP の挙動は測らず、合わせる相手にしない | 11.1・11.4・11.5 |
| フリーシェルの定義 | `install.txt` でそう名乗る書庫だけ。`install.txt` の無いシェルのデータは編集して使う素材と見なし、今のまま入れない | 1.1・1.2・2.1・2.2 |
| 確かめの材料 | 配布中の書庫は使わず、自作の書庫で確かめる | 12.5・12.6 |
| `directory,master` | 断る | 1.7 |
| `descript.txt` の無いフリーシェル | 断る | 1.8 |
| 同じ `directory` の別のシェル | 今の上書きの決まりで入れ、`name` が違えば警告する | 3.2 |
| ゴーストの中の同じ名前のフォルダ | `descript.txt` が無くても最上位を隠す | 4.11 |
| 読み直しのシェル | 同じ最上位のシェルのまま。次の起動で探し直す | 5.5 |
| 隠れたシェルの `lastinstalled` | 該当なしとし、記録に残す | 3.8・3.9 |
| 一覧・`random`・既定のシェル | 一覧ではゴーストのシェルの後ろに並べ、`random` には入れず、既定のシェルの名前は最上位でも探す | 4.5・4.6・5.3 |
| 同梱のバルーン | シェルと同じ根の `balloon/` に入れ、隠れを記録する | 3.7 |
| 動いているゴーストの読み直し | 更新を頼んだゴーストだけ読み直す | 6.5・6.6 |
| 記憶の鍵 | シェルの識別子。同じ識別子なら共有し、識別子が変われば引き継がない。関数はシェルの分だけ作る | 7.1・8.1〜8.5 |
| 今のまま・範囲の外 | `type,freeshell` の `accept` は使わない。同梱のシェルの `homeurl` とエイリアスのシェルの記憶は今のまま。`--dump-shell` は範囲の外 | 1.3・6.7・7.5 |
| 作者向けの文書の置き場 | `doc/` に 1 枚。`dist/README.txt` には足さない | 11.5 |
