# Requirements Document

## Project Description (Input)

- **困っている人**: 台本で文字の大きさを `\f[height,larger]` のようにスタイルシートの語で書くゴーストの作者。
- **今の状況**: areka は 9 語（`xx-small`〜`xx-large`・`larger`・`smaller`）を受け取るが、大きさを変えない。警告の記録を残すだけで、画面の文字はそのままである。
- **変えたいこと**: 9 語で文字の大きさが変わるようにする。語から大きさへの換算を areka の決まりとして 1 つの表に定め、文書に載せる。詳細は同じフォルダの `brief.md` にある。

## Introduction

本書は、`\f[height,…]` に書いたスタイルシートの語 9 個を、文字の大きさに換算する決まりを定める。

**この換算は areka が決めるものである。** ukadoc の「`\f[height,数値]`」は「スタイルシートのサイズ指定も可能。」と書くだけで、使える語も、語ごとの大きさも書いていない（2026-12-23 に ukadoc MCP で確認。「スタイルシート」で当たるのはこの 1 件だけ）。SSP の実測はしない。areka の決まりとして `doc/compat-architecture.md` §8 に登記する。

### 換算の表

絶対の 7 語の倍率は CSS の仕様（CSS Fonts Module Level 4）の対応表に合わせる。相対の 2 語の 1.2 は、CSS の古い版（CSS2）が隣の段との比として勧めた値である。例は、既定の大きさが 20 のバルーンで、語を書く前の大きさも 20 のときの値である。

| 語 | 基準 | 倍率 | 例 |
|---|---|---|---|
| `xx-small` | 既定の大きさ | 3/5 | 12 |
| `x-small` | 既定の大きさ | 3/4 | 15 |
| `small` | 既定の大きさ | 8/9 | 約 17.8 |
| `medium` | 既定の大きさ | 1 | 20 |
| `large` | 既定の大きさ | 6/5 | 24 |
| `x-large` | 既定の大きさ | 3/2 | 30 |
| `xx-large` | 既定の大きさ | 2 | 40 |
| `larger` | 今の大きさ | 1.2 | 24（2 度書くと 28.8） |
| `smaller` | 今の大きさ | 1/1.2 | 約 16.7 |

### 用語

- **既定の大きさ**: バルーンの定義から決まる、何も指定していない文字の大きさ。`\f[height,200%]` の基準と同じもの。
- **今の大きさ**: その `\f` が届いた時点で効いている大きさ。`\f[height,+3]` の基準と同じもの。
- **絶対の 7 語**: `xx-small`・`x-small`・`small`・`medium`・`large`・`x-large`・`xx-large`。
- **相対の 2 語**: `larger`・`smaller`。

### 決めたこと（2026-12-23 に開発者が承認）

- **決定 1**: 倍率は上の表のとおり CSS に合わせる（brief の議題 1 の案 A）。ukadoc が「スタイルシートのサイズ指定」と書くので、CSS を知る作者の予想と合う。1 段ごとに同じ比にする案 B は採らない。倍率は CSS の仕様の本文とまだ突き合わせていない（この環境から w3.org を開けない。Web 検索の要約とは一致した）。
- **決定 2**: 絶対の 7 語の基準は、決まったピクセル数でなく既定の大きさにする（brief の議題 2）。既定の大きさはバルーンごとに違うためである。
- **決定 3**: `larger`・`smaller` は倍率を掛けるだけにする。CSS は対応表の隣の段へ動かす方法も認めるが、採らない。
- **決定 4**: 語は今の 9 語のままにする。CSS Fonts Level 4 にある `xxx-large` は足さず、今までどおり読めない値として扱う。

## Boundary Context

- **In scope**:
  - 9 語の換算と適用。
  - 9 語についての「大きさを変えない」の警告と、`check_script`・`strict` の再生の `ignored` をなくすこと。
  - `doc/compat-architecture.md` §8・網羅台帳の注記・`doc/ssp-mcp/areka-tools.md` の例の書き直し。
- **Out of scope**:
  - 9 語のほかの書き方（`12pt`・`1.5em`・大文字の `Large`・`xxx-large` など）。
  - バルーンの `descript.txt` の `font.height` に語を書くこと。
  - `\f` のほかのキー。受け取るだけのキー（`sub`・`align` など）の `ignored` は残る。
  - 数・相対・百分率・`default`・`disable` の意味を変えること。
  - 値の誤りを `check_script` で知らせること（`check-script-arg-checks` が扱う）。
- **Adjacent expectations**:
  - 文字の並べ方・行送り・選択肢の当たり判定・描画は、`\f[height,数]` で大きさを変えたときの今の働きをそのまま使う。
  - `areka-P0-text-decoration-canon`（完了）の要件 7.7「語彙として受理しつつ表示を変えない」を、本 spec が上書きする。同 spec の文書は直さない。

## Requirements

### Requirement 1: 絶対の 7 語で大きさを決める

**Objective:** As a ゴーストの作者, I want `\f[height,large]` のような語で文字の大きさを決められること, so that バルーンの既定の大きさを知らなくても、大きめ・小さめの文字を書ける

#### Acceptance Criteria

1. When `\f[height,…]` の値が絶対の 7 語のどれかである場合, the areka shall 後に続く文字の大きさを、既定の大きさに換算の表の倍率を掛けた値にする
2. When 絶対の 7 語を続けて書いた場合, the areka shall 最後の語だけで大きさを決める（前の大きさに重ねない）
3. When `\f[height,medium]` を受け取った場合, the areka shall 後に続く文字の大きさを既定の大きさと同じにする
4. While `\f[disable]` で無効表示の見た目になっている間, when 絶対の 7 語を受け取った場合, the areka shall 百分率の指定と同じく、無効表示の大きさでなく既定の大きさを基準にする

### Requirement 2: 相対の 2 語で大きさを変える

**Objective:** As a ゴーストの作者, I want `\f[height,larger]` で今より大きく、`\f[height,smaller]` で今より小さくできること, so that 前の指定を気にせずに強調や小声を書ける

#### Acceptance Criteria

1. When `\f[height,larger]` を受け取った場合, the areka shall 後に続く文字の大きさを今の大きさの 1.2 倍にする
2. When `\f[height,smaller]` を受け取った場合, the areka shall 後に続く文字の大きさを今の大きさの 1/1.2 にする
3. When 相対の 2 語を続けて書いた場合, the areka shall 書いた数だけ重ねて効かせる
4. When 数・相対・百分率・絶対の 7 語のどれかで大きさを変えた後に相対の 2 語を受け取った場合, the areka shall その変えた後の大きさを基準にする

### Requirement 3: ほかの指定と同じ決まりに従う

**Objective:** As a ゴーストの作者, I want 語で書いた大きさが数で書いた大きさと同じように働くこと, so that 語と数を混ぜて書いても結果を予想できる

#### Acceptance Criteria

1. When 9 語のどれかを受け取った場合, the areka shall 文字の大きさだけを変え、色・書体・太字など、ほかの見た目を変えない
2. When 9 語で大きさを変えた後に `\f[height,default]` か `\f[default]` を受け取った場合, the areka shall 数で変えたときと同じく、文字の大きさを既定の大きさに戻す
3. When 9 語で大きさを変えた台詞の途中でバルーンが切り替わり、既定の大きさが変わった場合, the areka shall 切り替えの後に届く文字の大きさを、百分率・相対の指定と同じく、新しい既定の大きさから計算し直す（表示済みの文字の扱いは、百分率で書いたときと同じで変えない）
4. If `larger` を重ねた結果、換算した大きさが正の有限の値にならない場合, the areka shall 大きさを変えず、`\f[height,数]` のときと同じ警告を残して再生を続ける
5. The areka shall 換算した大きさを整数に丸めない（百分率の指定と同じ）
6. The areka shall 9 語を小文字の完全一致だけで受け付ける
7. If `\f[height,…]` の値が `Large`・`xxx-large`・`12pt` のように、9 語にもほかの受け付ける形にも当たらない場合, the areka shall 今までどおり大きさを変えず、値が読めないという警告を残す

### Requirement 4: 「効かない」という知らせをなくす

**Objective:** As a ゴーストの作者, I want 効くようになった語について「効かない」と知らされないこと, so that 記録と検査の結果を信じて台本を直せる

#### Acceptance Criteria

1. When 9 語のどれかを適用して大きさが決まった場合, the areka shall その指定について警告を残さない
2. When `check_script` に 9 語のどれかを使った `\f[height,…]` を渡した場合, the areka shall その指定を `ignored` として返さない
3. When `strict` の再生で 9 語のどれかを使った `\f[height,…]` に届いた場合, the areka shall その指定を `ignored` として記録しない
4. The areka shall 受け取るだけで表示を変えないほかのキー（`\f[sub,1]`・`\f[align,center]` など）を、今までどおり `ignored` として知らせる

### Requirement 5: areka の決まりを文書に載せる

**Objective:** As a areka の開発者, I want 換算の決まりと根拠が文書から分かること, so that ukadoc が後から大きさを定めたときに、どこを見直すかがすぐ分かる

#### Acceptance Criteria

1. When 本 spec を実装した場合, the 実装の変更 shall `doc/compat-architecture.md` §8 の行「スタイルシートの大きさキーワード」を書き直し、9 語の基準と倍率・ukadoc に記述が無いこと・CSS に合わせた理由を載せる
2. When 5.1 の行を書き直す場合, the 実装の変更 shall 「語彙のみ」とした今の決まりと、換算を見送った理由（ukadoc が後から定めると決まりが二重になる）を改めたことが分かるように書き、ukadoc が語や大きさを定めたら ukadoc に合わせると書く
3. When 本 spec を実装した場合, the 実装の変更 shall 網羅台帳（`doc/ukadoc-coverage/ledger/sakura-script.toml`）の `\f[height,数値]` の行の注記を実際の動きに合わせ、受ける形に 9 語を加え、「語彙のみで大きさを変えず」の文を除く
4. The 実装の変更 shall 5.3 の行の持ち主（`areka-P0-text-decoration-canon`）と状態（`implemented`）を変えない
5. When 本 spec を実装した場合, the 実装の変更 shall `doc/ssp-mcp/areka-tools.md` の `check_script` の表から、`ignored` の例としての `\f[height,large]` を、コードと同じ変更で除く（この表の例は自動テストが読んで再生するため、片方だけ直すとテストが落ちる）

### Requirement 6: 決まりを自動テストで固定する

**Objective:** As a areka の開発者, I want 換算の決まりが自動テストで確かめられること, so that 後の変更で倍率や基準が変わったら気づける

#### Acceptance Criteria

1. The 自動テスト shall 9 語それぞれについて、換算の表どおりの大きさになることを確かめる
2. The 自動テスト shall 既定の大きさと今の大きさが違う状態で、絶対の 7 語と相対の 2 語がそれぞれの基準を使うことを確かめる
3. The 自動テスト shall 相対の 2 語が重ねて効くことと、`larger` の結果が有限の値にならないときに大きさが変わらないことを確かめる（`smaller` と絶対の 7 語は、この状態にならない）
4. The 自動テスト shall 9 語のどれでも、警告・`check_script` の `ignored`・`strict` の再生の `ignored` が出ないことを確かめる
5. When 今のテストが「9 語は大きさを変えない」か「9 語は `ignored` になる」ことを期待している場合, the 実装の変更 shall 同じ変更の中でその期待を新しい決まりに書き直す
