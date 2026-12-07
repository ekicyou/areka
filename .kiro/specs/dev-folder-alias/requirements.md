# Requirements Document

## Project Description (Input)
ゴースト・シェル・バルーンの作者は、開発中の作品を git のリポジトリとして好きな場所に置いて作業する。今は開発中のゴーストを areka で動かすには、置き場の下へ写す（写すたびに作業ツリーとずれる）か、起動の引数 `--ghost <パス>` で渡す（その回だけの一時の置き場になる）しかなく、シェルとバルーンには引数で渡す道すら無い。そこで「名前 → フォルダ」の表（エイリアス）を持ち、探す順のいちばん上に置く。同じ名前の入っているものは隠れ、記憶・メニュー・`\![change,ghost,…]` がそのまま開発版に効く。エイリアスの先（作業ツリー）へはインストールもネットワーク更新も書き込まない。登録は開発者が手で書く（メニューは作らない）。詳細は `brief.md`（とくに末尾の「2026-12-07 棚卸51の再測定」）を正とする。

## Introduction

この spec は、開発者が任意の場所に置いたゴースト・バルーン・シェルのフォルダを、今フォルダ名が担っている名前（`LastGhost`・切替・メニューの印・`\![change,…]`・`\![call,ghost,…]`）でそのまま areka に見せる「エイリアス」を定める。エイリアスは置き場の並びより上の段として探され、同じ名前の置き場の項目を隠す。エイリアスの先は作業ツリーなので、areka のインストール・ネットワーク更新・書き込みのための写しはエイリアスの先へ書き込まない。ただし areka 自身の記憶（`profile/areka/`）は今どおりフォルダの中に書く。

### 用語
- **エイリアス**: この spec が足す「名前 → フォルダ」の表の 1 行。種類はゴースト・バルーン・シェルの 3 つ。シェルの `alias.txt`（`ghost-alias-file` の面の別名）や `surfaces.txt` の `alias` ブレスとは別物で、混ぜない。
- **エイリアスの名前**: 今フォルダ名が担っている鍵。表には書かず、登録した作業フォルダの末尾のフォルダ名をそのまま名前にする。ゴーストとバルーンは「フォルダ名」、シェルは「ゴーストのフォルダ名＋シェルのフォルダ名」。descript の `id` は使わない。名前を作業フォルダの名前と違えること（自由な名前）はこの spec の範囲外（動いている物の名前をフォルダの末尾から作る所に `windows` を使うファイルが含まれ、ウェーブ C36 の約束で触れない）。
- **エイリアス由来の項目**: エイリアスで見えているゴースト・バルーン・シェル、およびエイリアスのゴーストのフォルダの中にあるシェル・バルーン（作業ツリーの中にあるもの）。
- **置き場**: `baseware-root-list` が決める根の並び（`AREKA_ROOT`・App の記憶・既定・`--ghost <パス>` の一時の置き場を含む）。

## Boundary Context

- **In scope**:
  - ゴースト・バルーン・シェルのエイリアスの表（App の記憶への登録と、環境変数による上書き）。
  - 探す順の先頭の段（エイリアス → 置き場の並びの上から）と、一覧（和の列挙）への混ぜ込み。隠れた項目の記録。
  - シェルの探し方へのゴーストごとのシェルのエイリアスの追加（メニュー・切替・前回のシェルの復元・更新の対象）。
  - 無い・形が違うエイリアスを記録して飛ばすこと。
  - インストール・ネットワーク更新・書き込みのための写しで、エイリアス由来の項目へ書き込まない分岐と、その記録とゴーストへの知らせ。
  - 説明書（`dist/README.txt`）のこの spec の行（登録の仕方・環境変数・`profile/` の `.gitignore` の注意）。
  - 決定論テスト（隠れる・断る・無いフォルダを飛ばす）。
- **Out of scope**:
  - 置き場の並びの解決と、メニューの置き場の項目（`baseware-root-list` の持ち場）。
  - メニューや設定画面からのエイリアスの登録。
  - 作業ツリーの変更を見張って自動で読み直すこと（今の読み直しの道＝切替・`\![reload,…]` を使う）。
  - areka 自身の記憶（`profile/areka/`）をフォルダの外へ逃がすこと。
  - ゴーストの SHIORI が自分で自分のフォルダへ書くもの（SHIORI の保存ファイル等）を止めること。
  - ネットワーク更新そのものの手順（`network-update-canon-order`・`update-check-options` の持ち場）。
- **Adjacent expectations**:
  - `baseware-root-list` の探す関数・和の列挙・インストール先の決め方（着地済み）の上に乗る。エイリアスはそれらの手前の段で、置き場の並びそのものの決め方は変えない。
  - `ghost-call` の `\![call,ghost,…]` は和の列挙から相手を引くので、エイリアスを和に混ぜれば呼び出しにも効く。
  - `ghost-switch-balloon-fallback` の最後の段（`NoBalloon` を返す条件）は、バルーンの候補にエイリアスが加わることで「候補が 0 になる条件」が狭まるだけで、最後の段の振る舞いは変えない。
  - 読み取りだけの走り（`--option readonly`）の断り方は今のまま。エイリアスの断りはそれと別に、読み書きできる走りでも効く。
- **ウェーブ C36 の約束（実装の制約）**:
  - `windows` クレートを使うファイル・`Cargo.toml`・`Cargo.lock`・`crates/pilot` に触らない。`windows`・`windows-core`・`windows-numerics` を新しく使わない（新しいファイルでも）。
  - 時刻は標準ライブラリで取る。環境変数の読みも標準ライブラリで行う。
  - `areka-runtime` に新しいファイルを足さない。`areka-ghost` に新しいファイルを足さない（`catalog_roots.rs`・`catalog.rs` の編集はこの spec に許されている）。`areka-ghost` の決定論テストも、新しいファイルにせず今ある兄弟のテストファイル（`catalog_roots_tests.rs` 等）へ足す。
  - `dist/README.txt` はこの spec の行だけを足す・直す。
  - 設計がこれらの制約をどうしても破る形になるなら、その形へ曲げず、この spec を止めて `windows-rs-migration` の着地を待つ。

## Requirements

### Requirement 1: エイリアスの表の登録と保存
**Objective:** As a ゴースト・シェル・バルーンの作者, I want 開発中のフォルダを今のフォルダ名と同じ名前で areka に登録しておける, so that 写さずに作業ツリーのまま動かせる

#### Acceptance Criteria
1. The areka shall ゴースト（作業フォルダの並び）・バルーン（作業フォルダの並び）・シェル（ゴーストのフォルダ名と作業フォルダの組の並び）の 3 種類のエイリアスの表を App の記憶に持ち、各行の名前を作業フォルダの末尾のフォルダ名から作る。
2. When 開発者が MCP の `set_property`（App の層）でエイリアスの表を書いたとき, the areka shall MCP の `set_property` の受け口でエイリアスの鍵だけを受け付けて App の記憶へ書き、areka を起動し直した後も同じ表を保つ。ほかの覚える値を名前で書けない今の決まりは変えない。
3. When 開発者が MCP の `get_property`（App の層）でエイリアスの表を読んだとき, the areka shall 今記憶にある表をそのまま返す。
4. The areka shall エイリアスの名前を今のフォルダ名と同じ規則で照合する（大文字・小文字を区別しない）。descript の `id` を見分けの鍵に使わない。
5. The areka shall エイリアスの登録のためのメニュー項目・設定画面を持たない。
6. If エイリアスの行の作業フォルダから名前を作れないとき（末尾が無いドライブの根 `D:\` 等）, the areka shall その行を飛ばし、飛ばした行と理由を warn の記録に残す。
7. If エイリアスの行の作業フォルダが絶対パスでないとき, the areka shall その行を飛ばし、warn の記録に残す（相対パスを何かの基準で解くことはしない）。
8. If 同じ種類の表に同じ名前（シェルはゴーストのフォルダ名も同じ）の行が 2 つ以上あるとき, the areka shall 先に書かれた行を採り、後の行を飛ばしたことを warn の記録に残す。
9. The areka shall エイリアスの表の変更を次の起動から効かせる。走行中の書き込みは、次の起動まで探す順にも一覧にも効かない。
10. If MCP の `set_property` で書かれたエイリアスの表に、絶対パスでない行または今フォルダが無い行があるとき, the areka shall その書き込みを断り、断った行と理由を MCP の答えに返す。
11. The areka shall ゴーストの台本・SHIORI からの名前での書き込みでエイリアスの表を書き換えない。

### Requirement 2: 環境変数による上書き
**Objective:** As a 開発者, I want 記憶を書き換えずに環境変数でエイリアスの表を渡せる, so that 試しの起動やスクリプトからの起動で記憶を汚さずに済む

#### Acceptance Criteria
1. Where 種類ごとに 1 本ずつ（ゴースト・バルーン・シェルの計 3 本）の `AREKA_` の名前空間の環境変数（名前は設計で決める）のどれかが設定されているとき, the areka shall その種類のエイリアスの表として記憶の表の代わりに環境変数の表を使い、記憶の表と混ぜない（`AREKA_ROOT` が記憶の置き場の並びを無視するのと同じ扱い）。設定されていない種類は記憶の表を使う。
2. While 環境変数でエイリアスの表を上書きしているあいだ, the areka shall 記憶のエイリアスの表を書き換えない。
3. When 環境変数の表を採ったとき, the areka shall 環境変数から採ったことを info の記録に残す。
4. If 環境変数の表の一部の行が読めないとき, the areka shall 読めない行だけを飛ばして warn の記録に残し、残りの行を使う。

### Requirement 3: 探す順の先頭の段と隠すこと（ゴースト・バルーン）
**Objective:** As a 作者, I want エイリアスが同じ名前の入っているものより先に見つかる, so that 入っている `emo2` の代わりに開発中の `emo2` を同じ名前で動かせる

#### Acceptance Criteria
1. The areka shall ゴーストとバルーンを名前で探すとき、エイリアスの段を置き場の並び（`--ghost <パス>` の一時の置き場を含む）より先に探す。
2. When エイリアスと同じ名前の項目が置き場にあるとき, the areka shall 置き場の項目を隠し、エイリアスのフォルダを採る。
3. When エイリアスで置き場の項目を隠したとき, the areka shall 隠した項目と隠したエイリアスを info の記録に残す（置き場どうしで隠れたときの記録と同じ粒度）。
4. The areka shall ゴースト・バルーンの一覧（メニューのゴースト枠・バルーン枠、`random`／`sequential` の候補、`\![call,ghost,…]` の相手の候補）にエイリアスの項目を含め、隠された置き場の項目を含めない。
5. When `LastGhost`・前回のバルーン・`\![change,ghost,名前]`・`\![change,balloon,名前]`・`\![call,ghost,名前]`・起動の引数 `--ghost <名前>` がエイリアスの名前を指すとき, the areka shall エイリアスのフォルダのゴースト・バルーンを使う。
6. When 起動の引数 `--ghost <絶対パス>` がフォルダを直に指すとき, the areka shall エイリアスがあってもそのフォルダを使う（直に指したパスが優先）。
7. The areka shall エイリアスの項目を置き場の一覧（メニューの置き場の項目・置き場の記憶）に載せない。
8. The areka shall メニューのゴースト枠・シェル枠・バルーン枠で、エイリアスの項目に置き場の項目と違う印を付けない。

### Requirement 4: バルーンの探す順の 3 段
**Objective:** As a バルーンの作者, I want ゴーストの中のバルーンがある場合でも、開発中のバルーンの扱いが一意に決まる, so that どのバルーンが使われるか迷わない

#### Acceptance Criteria
1. The areka shall ゴーストに対するバルーンの候補を「バルーンのエイリアス → ゴーストのフォルダの中のバルーン → 置き場の並び」の順で探し、同じ名前は上の段の項目を採る（開発者が登録したエイリアスを、ゴーストに同梱のバルーンより先にする）。
2. When 上の段の項目で下の段の同じ名前の項目を隠したとき, the areka shall 隠した項目を info の記録に残す。
3. If バルーンの候補が 3 段のどれにも無いとき, the areka shall 今のバルーンが見つからないときの最後の段の振る舞い（切替では今のバルーンを保つ・起動では既定のゴーストのバルーンを使う）をそのまま使う。

### Requirement 5: シェルのエイリアス
**Objective:** As a シェルの作者, I want ゴーストごとに開発中のシェルのフォルダを登録できる, so that ゴーストのフォルダへ写さずにシェルを試せる

#### Acceptance Criteria
1. The areka shall あるゴーストのシェルを探すとき、そのゴーストのフォルダ名に結び付いたシェルのエイリアスを、ゴーストのフォルダの下の `shell/` より先に探す。
2. When シェルのエイリアスと同じ名前のシェルがゴーストのフォルダの下にあるとき, the areka shall ゴーストのフォルダの下のシェルを隠し、エイリアスのフォルダを採り、隠したことを info の記録に残す。
3. The areka shall シェルのメニュー、`\![change,shell,名前]`、前回のシェル（`LastShell`）の復元、シェルの切替の候補に、そのゴーストのシェルのエイリアスを含める。
4. Where シェルのエイリアスの先の descript が `menu,hidden` を持つとき, the areka shall ゴーストのフォルダの下の `menu,hidden` のシェルと同じ扱いにする（メニューに出さない）。
5. While あるゴーストを動かしているあいだ, the areka shall 別のゴーストのフォルダ名に結び付いたシェルのエイリアスを候補に含めない。
6. The areka shall ゴースト自身がエイリアスか置き場の項目かに関わらず、そのゴーストのフォルダ名に結び付いたシェルのエイリアスを効かせる。

### Requirement 6: 無い・形が違うエイリアスを飛ばす
**Objective:** As a 作者, I want 登録したフォルダが無いときに黙って壊れない, so that 何が起きたかを記録から知り、入っている方で動き続けられる

#### Acceptance Criteria
1. If ゴーストのエイリアスの先にフォルダが無い、または `ghost/master/descript.txt` が無いとき, the areka shall そのエイリアスを飛ばし、名前・先・理由を warn の記録に残す。
2. If バルーンのエイリアスの先にフォルダが無い、`descript.txt` が無い、または descript の `type` が `balloon` 以外のとき, the areka shall そのエイリアスを飛ばし、warn の記録に残す。
3. If シェルのエイリアスの先にフォルダが無い、または `descript.txt` が無いとき, the areka shall そのエイリアスを飛ばし、warn の記録に残す。
4. When エイリアスを飛ばしたとき, the areka shall 置き場（シェルならゴーストのフォルダの下）に同じ名前の項目があればそちらを使う。
5. If 飛ばしたエイリアスの名前を `LastGhost` 等の記憶が指していて、置き場にも同じ名前が無いとき, the areka shall 今の「記憶の名前が見つからない」ときの振る舞い（既定のゴースト・既定のシェル・バルーンの探す順の続き）に従う。
6. The areka shall エイリアスの不備を理由に起動を止めたり、メッセージボックスを出したりしない。

### Requirement 7: インストールでエイリアス由来の項目へ書き込まない
**Objective:** As a 作者, I want 同じ名前の `.nar` を入れても作業ツリーが書き換わらない, so that 開発中のファイルを失わない

#### Acceptance Criteria
1. The areka shall エイリアス由来の項目のフォルダとその親をインストールの宛先にしない。
2. When エイリアスと同じ名前のゴースト・バルーンの `.nar` が入れられたとき, the areka shall エイリアスが無いときと同じ決め方（`baseware-root-list` のインストール先の決め方）で置き場の方へ入れる。
3. When 2 の決め方で置き場へ入れた項目がエイリアスに隠れるとき, the areka shall 入れた項目がエイリアスに隠れていることを info の記録に残し、入れた直後の切り替えと `lastinstalled` はエイリアスの項目を指すままにする。
4. While 動いているゴーストがエイリアス由来であるあいだ, when 同じ名前のゴーストの `.nar` が入れられたとき, the areka shall 動いているゴーストのフォルダ（作業ツリー）を宛先にせず、2 の決め方で置き場の方へ入れる。
5. If シェル・追加ファイルの `.nar` の宛先のゴーストがエイリアス由来であるとき, the areka shall エイリアスの先へ書き込まずにインストールを断り、断ったことを warn の記録に残し、ゴーストへインストールの失敗（`OnInstallFailure`）を Reference0＝`unsupported` で知らせる（ukadoc のインストールの失敗理由に「宛先へ書けない」の語が無いため、「その他サポートしていない」の語を採る）。
6. If 同じ名前のシェルのエイリアスがあるシェルの `.nar` が、エイリアスでないゴーストへ入れられたとき, the areka shall ゴーストのフォルダの下へ入れ、入れたシェルがエイリアスに隠れていることを info の記録に残す。

### Requirement 8: ネットワーク更新でエイリアス由来の項目へ書き込まない
**Objective:** As a 作者, I want 開発中のゴーストに更新の取得が走っても作業ツリーが書き換わらない, so that 公開版の内容で開発中のファイルが上書きされない

#### Acceptance Criteria
1. If ネットワーク更新の対象（ゴースト・シェル・バルーン）がエイリアス由来であるとき, the areka shall その対象について通信も書き込みも行わない。
2. When ゴーストの更新をエイリアス由来を理由に行わなかったとき, the areka shall ゴーストへ `OnUpdateFailure` を Reference0＝`readonly`、Reference3＝更新対象の種別で知らせる。
3. When シェル・バルーンの更新をエイリアス由来を理由に行わなかったとき, the areka shall ゴーストへ `OnUpdateOtherFailure` を Reference0＝`readonly`、Reference3＝更新対象の種別で知らせる。
4. When 更新の一回が終わったとき, the areka shall 行わなかった対象を含めて `OnUpdateResultEx` を 1 回送り、それがスクリプトを返さなかったときだけ `OnUpdateResult` を送る。行わなかった対象の欄は「`NG`」と失敗の理由 `readonly` にする。
5. When 更新を行わなかったとき, the areka shall 対象の名前・種別・理由（エイリアス由来）を info の記録に残す。
6. While 一回の更新に複数の対象があるとき, the areka shall エイリアス由来でない対象の更新は今どおり行い、エイリアス由来の対象だけを断る。
7. While 読み取りだけの走り（`--option readonly`）であるあいだ, the areka shall 今の読み取りだけの断り方を優先し、この要件の知らせを重ねて出さない。
8. The areka shall エイリアス由来のゴーストでも、メニューの「ネットワーク更新」を選べる形のままにし、選ばれたときは 2〜4 の断りと知らせを行う。

> 知らせのイベントの選び方（ukadoc）: ネットワーク更新の失敗は「`OnUpdateFailure` … ネットワーク更新に失敗した際に発生。」（ukadoc SHIORI Event リスト）で、ゴースト以外は `OnUpdateOtherFailure` に置き換わる。失敗の理由の語は ukadoc「ネットワーク失敗理由」の `readonly`（読み取り専用フラグによる更新対象への書き込み失敗）を、「更新対象へ書き込めない」の意味が最も近い語として採る。結果のまとめは `OnUpdateResultEx` → `OnUpdateResult` の順（「ネットワーク更新イベントの発生順序」）。断りの前に `OnUpdate(Other)Begin` を送るかは設計の段で ukadoc を引き直して決める。

### Requirement 9: areka 自身の記憶と書き込みのための写し
**Objective:** As a 作者, I want エイリアスのゴーストでも記憶や前回の状態が今どおり働き、作業ツリーのほかの部分は写されたり書き換えられたりしない, so that 普段と同じ使い勝手で開発できる

#### Acceptance Criteria
1. The areka shall エイリアス由来の項目でも、areka 自身の記憶（ゴーストの `ghost/master/profile/areka/`・シェルとバルーンの `profile/areka/`）を今どおりそのフォルダの中に書く。
2. The areka shall エイリアス由来の項目を、書き込みのための写し（実行ファイルの側の置き場から利用者の置き場への写し）の対象にしない。エイリアスのフォルダはその場所のまま使う。
3. The areka shall エイリアス由来の項目への書き込みのうち、1 の記憶のほかに areka が自分から行うもの（インストール・ネットワーク更新・写し）を行わない。
4. The areka shall 前回のゴースト・シェル・バルーンの記憶にエイリアスの名前（フォルダ名と同じ形）を書き、エイリアスの先のパスを書かない。

### Requirement 10: 説明書
**Objective:** As a 作者, I want 登録の仕方と注意を説明書で読める, so that 作業ツリーに要らないファイルを入れずに使える

#### Acceptance Criteria
1. The areka distribution shall `dist/README.txt` に、エイリアスの目的、3 種類の表の書き方（`set_property` での登録と環境変数の名前と書式・作業フォルダの名前がそのまま名前になること・絶対パスだけを受け付けること・次の起動から効くこと）、探す順（エイリアスが同じ名前の入っているものを隠すこと）を書く。
2. The areka distribution shall `dist/README.txt` に、エイリアスの先へはインストールもネットワーク更新も書き込まないこと、更新はゴーストへ失敗として知らされることを書く。
3. The areka distribution shall `dist/README.txt` に、areka がエイリアスのフォルダの中の `profile/` に記憶を書くので、作業ツリーの `.gitignore` に `profile/` を入れること（SSP の `profile/` と同じ扱い）を書く。
4. The areka distribution shall `dist/README.txt` で、この機能のエイリアスとシェルの `alias.txt`（面の別名）を混同しない書き方をする。
5. The areka distribution shall `dist/README.txt` のほかの spec の行を書き換えない。

### Requirement 11: 決定論テスト
**Objective:** As a 開発者, I want 隠す・断る・飛ばすが決定論テストで固定されている, so that 後の変更で作業ツリーを守る働きが黙って壊れない

#### Acceptance Criteria
1. The areka test suite shall エイリアスが同じ名前の置き場の項目を隠すこと（ゴースト・バルーン・シェル、和の列挙と名前の照合の両方）を、実 GPU も実機も要らない決定論テストで確かめる。
2. The areka test suite shall インストールとネットワーク更新がエイリアス由来の項目へ書き込まず、置き場へ入れる／知らせを送ることを決定論テストで確かめる。
3. The areka test suite shall 無い・形が違うエイリアスが記録を残して飛ばされ、置き場の同じ名前の項目が見えることを決定論テストで確かめる。
4. The areka test suite shall 環境変数の表が記憶の表を置き換えることを決定論テストで確かめる。
5. The areka test suite shall テストの一時のフォルダをワークツリーの `target\` の下に置く。
