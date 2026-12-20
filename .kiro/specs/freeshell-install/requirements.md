# Requirements Document

## Project Description (Input)
特定のゴーストに属さないシェル（フリーシェル）の配布物を areka に投げ込んでも入らない。`type,shell` は `accept` が今のゴーストの名前に合うときだけ入り、`accept` が無い書庫と `install.txt` が無い書庫は断られる。利用者はゴーストの `shell/` に手で置くしかない。ゴーストの作者は自分のゴーストの中に写しを持つしかなく、元のシェルが更新されても古いまま残る。シェルの作者には、シェルだけを公開して更新まで届ける置き場が無い。

この spec は、配布中のフリーシェルの書庫を作り直さずに受け入れ、根の最上位の `shell/<名>/` に入れる。ゴーストは「自分の中の `shell/` → 最上位の `shell/`」の順に探して使う。`homeurl` を持つフリーシェルはネットワーク更新できる。フリーシェルのフォルダにはゴーストの記憶を書かない。詳細は `brief.md`（特に「Approach」「要件の段で決めること」「2026-12-20 棚卸59の再測定」の節）。

## Introduction
この spec は、フリーシェルを「入れる・探して使う・更新する」の 3 つを、最上位の `shell/` という 1 つの置き場の上に作る。`accept` のある `type,shell` と `type,supplement` の入れ方は変えない。優先度の区分は A、版は v0.5.0。

`【仮 n】` の印が付いた受け入れ基準は、brief・コード・ukadoc だけでは決まらず、仮の案で書いた。末尾の「未決の議題」の同じ番号で、要件の討議のときに決める。

この文書で使う語:
- **根**: areka がゴースト・バルーンを探すフォルダ。並びで何本でも登録できる。
- **ゴーストの中のシェル**: `<根>/ghost/<ゴースト>/shell/<名>/` のシェル。
- **最上位のシェル**: `<根>/shell/<名>/` のシェル。どのゴーストにも属さない。
- **エイリアスのシェル**: 開発中のフォルダを、ゴーストの名前と組で登録したシェル（完了 `dev-folder-alias`）。
- **フリーシェルの書庫**: 要件 1.1・1.2・2.1 のどれかに当たる書庫。
- **シェルの識別子**: シェルを見分ける名前。`descript.txt` の `id`、無ければそのフォルダの `install.txt` の `directory`、それも無ければフォルダ名。
- **書ける根**: 利用者のデータを書く根。配布物のフォルダ（実行ファイルの隣）の物は、書く前にここへ写す（完了 `areka-P0-user-data-root`）。

## 調べて分かったこと

| 事柄 | 分かったこと | 根拠 |
|---|---|---|
| `accept` の無い `type,shell` | `accept` は「特定ゴーストに渡す内容では必ず用いる」。無いときの行き先は書かれていない | ukadoc「Install設定」の `accept` |
| SSP の扱い | ゴーストを指定しないシェルは「まれに」あり、複数のゴーストで使うにはゴーストごとにインストールする。つまり SSP では、投げ込まれたゴーストの中に入ると読める。**実測はしていない** | SSP ヘルプ「コンテンツを追加する」 |
| `install.txt` の有無 | freeshell wiki の登録は「400 以上」。属性「install.txtあり」（SSP に投げ込めば任意のゴーストに入る、という説明）の一覧に載るのは約 267 本（2026-12-20 にページを道具で読んで数えた概数）。残りは付いていないか、属性が書かれていない。**書庫の中身は見ていない** | https://wikiwiki.jp/feeshell/ の属性のページ |
| `install.txt` の無い書庫 | 正典では自動インストールの対象にならない。受け入れるのは areka の拡張 | ukadoc「インストール」 |
| シェルの `descript.txt` | `name` と `type` は必須で、`descript.txt` が用意されていないとシェルとして認識されない | ukadoc「シェルの作成」 |
| `id` は一意か | 一意とは限らない。手元のゴーストの書庫 1 本（`Kunigunde2.nar`）で、`shell/master` と `shell/black_jsk` が同じ `id` を持つ | 書庫の `descript.txt` を読んだ |
| シェルの層の記憶 | シェルのフォルダの `profile/areka/` へ向く所は、起動と切り替えの 2 か所。今は、この層へ覚える値を書く機能が areka に無い | `crates/areka-ghost/src/runtime.rs` 654 行・258〜261 行 |
| 投げ込みの入口 | 最上位に `install.txt` が無い書庫は、インストールの手続きへ渡らず、ただのファイルとして `OnFileDrop2` になる | `crates/areka/src/file_drop.rs` の `sort_drops` |
| 更新の順 | 「ネットワーク更新」は、ゴースト → シェル → バルーンの順に、それぞれの `homeurl` で更新する | `crates/areka/src/update/mod.rs` の `CURRENT_ALL` |

## Boundary Context
- **In scope**:
  - 根の最上位の `shell/`（目録・根の並び・書ける根への写し）。
  - 3 種類のフリーシェルの書庫の見分けと受け入れ（投げ込み・メニュー・台本・起動の引数や関連付けの、今あるすべての入口）。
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
  - フリーシェルの削除の画面。
- **Adjacent expectations**:
  - `ghost-material-metadata` は、ここで作る最上位の `shell/` と識別子の関数を使い、ほかの種別へ広げる。
  - `composite-shell` とは互いを待たない。最上位の `shell/` から借りる分は、後に着地する方が受け持つ。
  - エイリアスのシェルの記憶は、今までどおりエイリアスのフォルダに書く（完了 `dev-folder-alias` の要件 9.1）。
- **同じウェーブ（C45）の約束**:
  - `crates/areka-ghost/src/catalog_tests.rs` に触らず、テストは新しいファイルに置く（`readme-viewer` が触る）。
  - `readme-viewer`（`crates/areka/src/menu/{readme_window,readme_load}.rs`・`crates/areka-parsers/src/package/readme_names.rs`・`crates/areka-reactor/`）、`reactor-cycle-first-open`、`window-snap-other-windows`、`element-transform-draw`、`balloon-append-tags` の受け持つファイルに触らない。
  - 依存のクレートを足さない・外さない（`Cargo.toml`・`Cargo.lock`）。
  - `dist/README.txt` に行を書くなら、2026-12-24 より前に着地させる。間に合わなければ行を書かず、中身を `user-manual-book` へ渡す。

## Requirements

### Requirement 1: `install.txt` のあるフリーシェルの書庫の受け入れ
**Objective:** As a areka の利用者, I want 配布されているフリーシェルの書庫をそのまま投げ込むと入ること, so that 手でフォルダに置かずに使える

#### Acceptance Criteria
1. When `type,shell` で `accept` の無い書庫がインストールされた, the areka shall その書庫を断らず、最上位の `shell/<directory>/` に入れる。`accept` の値が空の行は、行が無いのと同じに扱う。
2. When `type,freeshell` の書庫がインストールされた, the areka shall 最上位の `shell/<directory>/` に入れる。
3. If `type,freeshell` の書庫に `accept` の値がある, the areka shall その値を照合に使わず最上位へ入れ、使わなかったことを記録に残す。【仮 1】
4. When `type,shell` で `accept` の値がある書庫がインストールされた, the areka shall 今までどおり、今のゴーストの名前と照合し、合えばそのゴーストの中へ入れ、合わなければ `OnInstallRefuse` で断る。
5. If `type,supplement` の書庫に `accept` が無い, the areka shall 今までどおり失敗として扱う。
6. The areka shall フリーシェルの書庫を、今のゴーストの名前に関わらず受け入れる。起動中のゴーストがエイリアスのフォルダから動いているとき、ゴーストがまだ起きていないとき（起動の前のインストール）も同じとする。

### Requirement 2: `install.txt` の無いシェルの書庫の受け入れ
**Objective:** As a areka の利用者, I want `install.txt` の付いていない古いフリーシェルも投げ込めること, so that 配布の形を気にせずに使える

#### Acceptance Criteria
1. When 最上位に `install.txt` の無い書庫がインストールの入口に渡され、中身がシェルと分かった, the areka shall 最上位の `shell/<名>/` に入れる。
2. The areka shall 次をすべて満たすフォルダが書庫に 1 つだけあるとき、その書庫をシェルと見なす。【仮 2】
   - 書庫の最上位、または最上位に 1 つだけあるフォルダ（包みのフォルダ）である。
   - 直下に `descript.txt` がある。
   - その `descript.txt` の `type` が `shell` である。`type` が無いときは、直下に `surfaces.txt` か `surface<数字>.png` がある。
   - 直下に `ghost/master/descript.txt` も、バルーンの絵（`balloons<数字>.png`・`balloonk<数字>.png`）も無い。
3. If 中身がシェルと分からない, the areka shall 今までどおりに扱う。投げ込みならインストールせずファイルとしてゴーストへ知らせ、ほかの入口なら失敗（`OnInstallFailure` の `invalid type`）を知らせ、どちらも 1 バイトも書かない。
4. The areka shall 入れ先の名前を、包みのフォルダがあればその名前、無ければ書庫のファイル名から拡張子を除いた名前にする。包みのフォルダの名前が `master` か `shell` なら、書庫のファイル名のほうを使う。【仮 3】
5. If 要件 2.4 で決まった名前がフォルダ名に使えない, the areka shall 入れずに失敗を知らせ、名前と理由を記録に残す。
6. If 要件 2.4 で決まった名前のフォルダが最上位の `shell/` にあり、`descript.txt` の `name` が書庫のものと違う, the areka shall 入れずに失敗を知らせ、両方の名前を記録に残す（別のシェルを上書きしない）。【仮 4】
7. If 包みのフォルダの直下に `install.txt` がある, the areka shall その内容を使い、フリーシェル（要件 1.1・1.2）に当たるときだけ `directory` の名前で入れ、ほかの種別なら今までどおり断る。【仮 5】
8. When 包みのフォルダの中身を入れた, the areka shall 包みの外にある最上位のファイル（説明書など）も、同じ名前のファイルが無ければシェルのフォルダの直下に入れる。【仮 6】
9. The areka shall 書庫に無いファイル（`install.txt` など）を作って足さない。

### Requirement 3: 最上位の `shell/` への入れ方と知らせ
**Objective:** As a areka の利用者, I want フリーシェルがバルーンと同じ決まりで入り、入ったことがゴーストから知らされること, so that 入れた物の行方が分かる

#### Acceptance Criteria
1. The areka shall 入れる根を、バルーンと同じ決まり（同じフォルダ名のシェルが見えていればその根、無ければ見つかるいちばん上の根・一時の置き場とエイリアスは除く）で決める。`shell/` が無ければ作る。
2. When 同じフォルダ名の最上位のシェルがある, the areka shall `install.txt` のある書庫では、今の上書きと `refresh`・`refreshundeletemask` の決まりで入れる。
3. When 配布物のフォルダ（実行ファイルの隣の根）にある最上位のシェルへ上書きする, the areka shall 先に書ける根へ写し、写しのほうへ書く。
4. If 入れる途中で失敗した, the areka shall 今のインストールと同じに、入れる前の状態へ戻し、失敗を知らせる。
5. When フリーシェルを入れ終えた, the areka shall 今のインストールと同じ順でイベントを送り、識別子には正典の `shell`（`type,freeshell` でも同じ）、場所には入れたフォルダのパスを載せる。
6. Where 書庫に `install.txt` が無い, the areka shall インストールした物の名前に、`descript.txt` の `name`（無ければフォルダ名）を使う。
7. Where フリーシェルの書庫に利用条件のファイルがある, the areka shall 今のインストールと同じに、書く前に利用条件を示して受諾を尋ねる。包みのフォルダの直下にある利用条件のファイルも対象にする。
8. Where フリーシェルの書庫にバルーンが同梱されている, the areka shall そのバルーンを最上位の `balloon/<名>/` に入れる。【仮 7】
9. When フリーシェルを入れ終えた, the areka shall そのシェルを `\![change,shell,lastinstalled]` の相手にし、どのゴーストの台本からでも切り替えられるようにする。
10. If 入れたフリーシェルが、今のゴーストの中の同じフォルダ名のシェルかエイリアスのシェルに隠れる, the areka shall 隠れたことを記録に残す。

### Requirement 4: 探す順と切り替え
**Objective:** As a ゴーストの作者, I want 最上位のシェルを自分のゴーストから名前で使えること, so that シェルの写しをゴーストの中に持たずに済む

#### Acceptance Criteria
1. The areka shall ゴーストのシェルを「エイリアスのシェル → ゴーストの中のシェル → 最上位のシェル」の順に探す。
2. When シェルが名前で指された, the areka shall エイリアスのシェルとゴーストの中のシェルを今までどおり 1 つにまとめて `descript.txt` の `name`、フォルダ名の順に照合し、どちらも合わないときだけ最上位のシェルを同じ順に照合する（ゴーストの中の `master` が、`name` の値が `master` の最上位のシェルに負けない）。
3. The areka shall 最上位のシェルを根の並びの順に探し、同じフォルダ名なら先の根のものを使い、隠れたものを記録に残す。同じ根の中はフォルダ名の順に並べる。
4. When `\![change,shell,名前]` が最上位のシェルに当たった, the areka shall ゴーストの中のシェルへの切り替えと同じ手順とイベントで切り替える。
5. The areka shall 右クリックのメニューの「シェル」の一覧に、エイリアスのシェルとゴーストの中のシェルの後ろに続けて最上位のシェルを並べる。`menu,hidden` のシェルと、前の段に隠れたシェルは並べない。`menu,hidden` のシェルも、同じフォルダ名の後の段のシェルを隠す。【仮 8】
6. When `\![change,shell,random]` が指された, the areka shall 最上位のシェルを候補に入れない。【仮 9】
7. The areka shall `\![open,explorer,shell,名前]` でも要件 4.1・4.2 と同じ順に探す。
8. If `--ghost` の絶対パスで作られた一時の置き場が根の並びにある, the areka shall その置き場では最上位のシェルを探さない。
9. When 最上位の `shell/` にシェルが 1 つも無い, the areka shall メニュー・切り替え・起動のシェルを、この spec の前と同じに動かす。
10. When `shell/` だけを持つフォルダが置き場として足された, the areka shall 空の置き場として警告しない。

### Requirement 5: 起動のシェル
**Objective:** As a areka の利用者, I want 最上位のシェルに着替えたまま終えたら、次も同じ姿で起きること, so that 毎回選び直さずに済む

#### Acceptance Criteria
1. When 最上位のシェルを使っていたゴーストを起動した, the areka shall 記憶したフォルダ名を要件 4.1 の順に探し、見つかったシェルで起こす。
2. If 記憶したシェルがどの段にも無い, the areka shall 今までどおり、警告を記録に残して既定のシェルで起こす。
3. When シェルを選んだ記憶の無いゴーストを起動した, the areka shall 既定のシェルの名前（`seriko.defaultsurfacedirectoryname`、無ければ `master`）も要件 4.1 の順に探す。【仮 10】
4. If 記憶した名前が 1 段のフォルダ名でない（`..`・区切り・絶対パス）, the areka shall 最上位の `shell/` の外を指すフォルダを使わない。
5. When 最上位のシェルを使っているゴーストが読み直された（更新の後・`\![reload,ghost]`・`\![reload,shell]`）, the areka shall 同じ最上位のシェルのまま起こし直す。

### Requirement 6: ネットワーク更新
**Objective:** As a シェルの作者, I want `homeurl` を書いたフリーシェルが利用者の手元で更新されること, so that 直したシェルを全員に届けられる

#### Acceptance Criteria
1. When 今のシェルが最上位のシェルで、`descript.txt` に `homeurl` がある, the areka shall メニューの「ネットワーク更新」と `\![update,shell]` で、そのフォルダを更新する。
2. When `\![updateother,--shell=名前]` が指された, the areka shall ゴーストの中のシェルに `name` の合うものが無ければ、最上位のシェルから探して更新する。
3. If 更新する最上位のシェルが配布物のフォルダ（実行ファイルの隣の根）にある, the areka shall 先に書ける根へ写し、写しのほうを更新する。
4. The areka shall 最上位のシェルの更新で、更新の順・イベント・失敗の扱い・`homeurl` の無い対象を飛ばす決まりを、ゴーストの中のシェルと同じにする。
5. When 今のシェル（最上位）の更新で中身が変わった, the areka shall 更新を頼んだゴーストを、今までどおり読み直す。
6. While ほかのゴーストが同じ最上位のシェルを使っている, when そのシェルが更新か上書きで変わった, the areka shall ほかのゴーストを読み直さず、変わったシェルとそのゴーストの名前を記録に残す。ほかのゴーストには、次の起動・切り替え・読み直しから新しい中身が効く。【仮 11】
7. The areka shall ゴーストの中のシェルが自分の `homeurl` を持つときの扱い（ゴースト、シェルの順に、それぞれの `homeurl` で更新する）を変えない。【仮 12】

### Requirement 7: 記憶の置き場
**Objective:** As a areka の利用者, I want シェルが更新されたり入れ直されたりしても、ゴーストごとの記憶が消えないこと, so that 安心してフリーシェルを複数のゴーストで使える

#### Acceptance Criteria
1. While ゴーストが最上位のシェルを使っている, the areka shall シェルの層の記憶を、そのゴーストの `<master>/profile/areka/` の下に、シェルの識別子ごとに分けてしまう。
2. The areka shall 要件 7.1 を、起動のときと、走っている途中でシェルを切り替えたときの両方に当てる。
3. The areka shall 最上位のシェルのフォルダに記憶を書かず、そこに `profile/areka/` があっても読まない。
4. When 2 つのゴーストが同じ最上位のシェルを使っている, the areka shall それぞれの記憶を混ぜない。
5. While ゴーストがゴーストの中のシェルかエイリアスのシェルを使っている, the areka shall 今までどおり、そのシェルのフォルダの `profile/areka/` を使う。【仮 13】
6. If シェルの識別子にフォルダ名に使えない字・区切り・`..` が含まれる, the areka shall 要件 7.1 の置き場の外へ書かず、違う識別子の記憶を同じ所にしまわない。大文字と小文字だけが違う識別子は、フォルダ名の比べ方と同じに、同じ識別子と見なす。

### Requirement 8: シェルの識別子
**Objective:** As a ゴーストや劇の作者, I want シェルを、置かれたフォルダの名前に頼らずに見分けられること, so that 利用者がフォルダを置き直しても同じシェルと分かる

#### Acceptance Criteria
1. The areka shall シェルの識別子を、`descript.txt` の `id` → そのフォルダの `install.txt` の `directory` → フォルダ名の順に、最初に見つかった空でない値で決める。
2. The areka shall 最上位のシェルを使い始めるときに、識別子と、どの段で決まったかを記録に残す。
3. If 最上位の `shell/` の別のフォルダ 2 つが同じ識別子を持つ, the areka shall かぶりを警告として記録に残し、両方を使えるままにする。この 2 つは要件 7.1 の記憶を共有する。【仮 14】
4. The areka shall シェルの切り替えと起動の記憶で指す名前を、今までどおり `name` とフォルダ名にし、識別子では引かない。【仮 15】

### Requirement 9: 開発用のエイリアスとの重なり
**Objective:** As a シェルの作者, I want 開発中のシェルのフォルダが、インストールや更新で書き換えられないこと, so that 作りかけの物を失わない

#### Acceptance Criteria
1. If エイリアスの先のフォルダが、最上位の `shell/` のシェルと同じ・その下・その上にある, the areka shall そのエイリアスを使わず、今の「根の中を指すエイリアス」と同じ警告を記録に残す。
2. The areka shall エイリアスのフォルダを、フリーシェルのインストールの入れ先にも、更新の書き込み先にもしない。

### Requirement 10: 記録
**Objective:** As a areka の開発者, I want 書庫の見分けと入れ先の判断を記録だけで追えること, so that 「入らない」という報告の原因を調べられる

#### Acceptance Criteria
1. When フリーシェルの書庫を受け入れた, the areka shall 3 種類のどれと見なしたか・入れ先の名前・その名前の出どころ（`install.txt`・包みのフォルダ・書庫のファイル名）を記録に残す。
2. If `install.txt` の無い書庫をシェルと見なさなかった, the areka shall 見なさなかった理由を記録に残す。
3. When 起動のシェルか切り替えの相手が最上位のシェルに決まった, the areka shall どの段・どの根から見つかったかを記録に残す。
4. The areka shall 最上位のシェルの読み取り・写し・記憶の失敗を、記録の無いまま捨てない。

### Requirement 11: 文書と台帳
**Objective:** As a シェルの作者, I want areka でフリーシェルを配る書き方と、SSP との違いを読めること, so that 両方で動く書庫を作れる

#### Acceptance Criteria
1. The 作者向けの文書 shall 次を書く: 3 種類の書庫と入れ先、`accept` を書かない `type,shell` が SSP と areka の両方で使える形であること、`type,freeshell` は areka だけの種別で SSP には断られうること、探す順、記憶の置き場。
2. The 作者向けの文書 shall `homeurl` の書き方と、更新するとそのシェルを使うすべてのゴーストの見た目が変わること、シェルをゴーストに同梱したまま自分の `homeurl` も持たせると、ゴーストの更新とシェルの更新が同じファイルを書き合うことを書く。
3. The 作者向けの文書 shall `descript.txt` の `id` を、シェルごとに違う値にするよう書く。
4. The 対応表 shall `accept` の無い `shell` を失敗とする今の行、シェルの `lastinstalled` を今のゴーストのものに限る行、シェルの書庫に同梱されたバルーンの行き先の行を改め、`supplement` の行を残し、`install.txt` の無い書庫の受け入れと、SSP との入れ先の違いを足す。
5. The 網羅台帳 shall `descript_install` の `type`・`accept` と、`descript_shell` の `homeurl`・`id` の行を、この spec の後の振る舞いに合わせる。

### Requirement 12: 確かめ
**Objective:** As a areka の開発者, I want 受け入れ・探す順・記憶・更新を決定論のテストと実機で確かめること, so that 利用者のデータを壊さないことを示せる

#### Acceptance Criteria
1. The 確かめ shall 要件 1・2 の見分けの分かれ目（3 種類の受け入れ、`accept` のあるシェル、`accept` の無い `supplement`、ゴースト・バルーン・見分けられない書庫の断り）を決定論のテストで固定する。
2. The 確かめ shall 要件 4・5 の探す順（エイリアス・ゴーストの中・最上位の隠し方、名前の段ごとの照合、根の順）を決定論のテストで固定する。
3. The 確かめ shall 最上位のシェルを使うゴーストの記憶が、シェルの `refresh,1` の入れ直しと更新の後も残り、シェルのフォルダに何も書かれないことを、起動と切り替えの両方について決定論のテストで固定する。
4. The 確かめ shall 最上位のシェルの更新（今のシェル・`updateother`・書ける根への写し・`homeurl` なし）を、偽の取得口を使う決定論のテストで固定する。
5. The 確かめ shall テストの書庫をテストの中で作り、実物のフリーシェルをリポジトリに入れない。一時のフォルダはワークツリーの `target\` の下に置く。
6. The 確かめ shall 開発者が用意した実物のフリーシェルで、投げ込み・メニューでの切り替え・再起動の後の姿を実機で確かめ、書庫ごとの `install.txt` の有無・`type`・`accept`・フォルダの形を表にして残す。
7. If 要件 12.6 の表に、要件 2.2 の見分け方で受け入れられない、または誤って受け入れる書庫がある, the 確かめ shall その書庫の形を報告し、見分け方を直すか、受け入れないと決めて文書に書く。

## 未決の議題

番号は本文の【仮 n】に対応する。仮の案は本文のとおり。

| 番号 | 議題 | 仮の案 | 決めると変わること |
|---|---|---|---|
| 1 | `type,freeshell` に `accept` があるとき | 照合せず最上位へ入れ、記録する | 断るなら、要件 1.3 を失敗の扱いに変える |
| 2 | `install.txt` の無い書庫をシェルと決める印 | `descript.txt` を必須とする。シェルのフォルダが 2 つ以上ある書庫（色違いなど）は受け入れない | `descript.txt` の無い古いシェルも受けるなら、目録の読み方と名前の付け方も変える |
| 3 | 入れ先の名前の出どころ | 包みのフォルダ → 書庫のファイル名。`master`・`shell` は使わない | 多くの書庫が同じ名前になると、後から入れた物が要件 2.6 で断られる |
| 4 | 名前を推した書庫が別のシェルとぶつかるとき | `name` が違えば断る | 連番を付けて両方入れる案もある |
| 5 | 包みのフォルダの中に `install.txt` がある書庫 | フリーシェルのときだけ受ける | ほかの種別も受けるなら、ゴースト・バルーンの入れ方が変わる（範囲の外） |
| 6 | 包みの外の説明書 | シェルのフォルダへ一緒に入れる | 入れないと、利用条件が手元に残らない |
| 7 | フリーシェルに同梱されたバルーンの行き先 | 最上位の `balloon/` | 今の計画のままだと `shell/<名>/balloon/` に入り、どこからも見えない |
| 8 | メニューの「シェル」の一覧に並べるか | ゴーストの中のシェルの後ろに並べる | 並べないなら、利用者が使う入口は台本だけになる |
| 9 | `random` の候補に入れるか | 入れない。台本の `random` は自分のシェルの中から選ぶつもりで書かれている | 入れると、入れたフリーシェルの数だけ別の姿になりうる |
| 10 | 既定のシェルの名前を最上位でも探すか | 探す。作者は写しを同梱せずに標準の姿を指せる | 探さないなら、ゴーストは必ず自分の中に既定のシェルを持つ |
| 11 | 同じシェルを使うほかのゴーストを読み直すか | 読み直さず、次の起動に任せる | 読み直すなら、走っている台詞の切れ目を待つ手順が要る |
| 12 | 同梱のシェルが自分の `homeurl` を持つとき | 今のまま（ゴースト → シェルの順に両方が書く） | 片方に決めるなら、今の更新の振る舞いを変える |
| 13 | エイリアスのシェルの記憶 | 今のまま、エイリアスのフォルダに書く | 変えるなら、完了 `dev-folder-alias` の要件 9.1 を改める |
| 14 | 違うシェルが同じ識別子を持つとき | 警告して、記憶を共有する | 分けるなら、記憶の鍵にフォルダ名も使い、フォルダを置き直すと記憶が切れる |
| 15 | 識別子の関数の受け持ち | シェルの分だけ作り、使うのは記憶の鍵だけ。`ghost-material-metadata` が広げる | 切り替えでも `id` を引くなら、要件 4.2 の照合に 1 段増える |
| 16 | 実物の書庫と SSP の実測 | 実装の最後の実機の確かめ（要件 12.6）で表にする | 設計の前に数本見れば、議題 2〜6 を実物で決められる |
| 17 | 作者向けの文書の置き場 | `doc/` に 1 枚置き、`dist/README.txt` には 2026-12-24 より前に着地できるときだけ行を足す | 行を書かないなら、中身を `user-manual-book` の brief へ渡す |
