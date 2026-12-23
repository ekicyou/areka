# ギャップ分析: font-size-keywords

2026-12-23・`main` `23fc674c` の上の枝で調べた。要件は未承認の下書きなので、本書は要件の見直しにも使う。

## 1. 要約

- 変更の中心は `crates/areka-emo-text/src/look.rs` である。`state_decoration.rs` は警告の腕を 1 つ除くだけで済む。`check_script` と `strict` の再生は同じ `classify_font_tag` を使うので、そこを直すと両方の `ignored` が消える。
- `look.rs` は 983 行で、上限は 1,000 行である。試作は 988 行に収まった。例外表には足せない。
- `doc/ssp-mcp/areka-tools.md` の `\f[height,large]` は、テストが読んで実行している。コードと同じ変更で除かないとテストが赤になる。
- `smaller` は何度重ねても 0 にならない。要件 3.4 の「大きさを変えず警告を残す」に届くのは `larger` だけである。
- 規模は S、リスクは低。新しい依存・新しい画面の処理は要らない。

## 2. 今のコード

### 2.1 大きさを決める所（`look.rs`）

| 部品 | 今の働き | 本 spec での扱い |
|---|---|---|
| `STYLESHEET_SIZE_KEYWORDS` | 9 語の配列。「換算を見送る」と注記がある | 語と倍率の表に替え、注記も直す |
| `HeightSpec::Keyword` | どの語かを持たない | 語ごとの基準と倍率を持てる形にする |
| `parse_height` | 9 語を小文字の完全一致で読む。`Large`・`xxx-large`・`12pt` は `None` | 受ける語は変えない |
| `apply_height` | 語の腕だけ、出口の検査の前に `Note::StylesheetKeyword` を返して抜ける | ほかの腕と同じく大きさを計算し、出口の「正の有限値か」の検査を通す |
| `Note::StylesheetKeyword` | 警告と `ignored` の元 | 使う所が無くなる |

百分率は `layers.default.height`、相対は `current.height` を基準にしている。要件の「既定の大きさ」「今の大きさ」と一致し、`\f[disable]` の後でも百分率の基準は既定の層のままである（要件 1.4）。

### 2.2 印を見ている所

`Note::StylesheetKeyword` を見る本番のコードは 2 か所だけである。

1. `state_decoration.rs` の `apply_font_args`: 警告を 1 台詞に 1 度残す腕。
2. `look.rs` の `classify_font_tag`: `FontClass::Ignored` に分ける腕。

`classify_font_tag` の答えを `crates/areka-runtime/src/strict_judges.rs` が `FontIgnored` に写し、`check_script` と `strict` の再生がそれを使う。**brief の「`check_script_judge.rs` の `judge_font` を直す」は古い。** `judge_font` は今のコードに無く、`check_script_judge.rs` の本番のコードは直さなくてよい。

どちらの `match` も `Note` の腕を名指ししているので、`Note` から語の印を外すと、直し漏れはコンパイルで見つかる。

### 2.3 バルーンの切り替え

`Decoration` は、適用した `\f` を値でなくトークンの列で憶える。既定の見た目が変わると、`rebase` が土台から順に当て直す。9 語も `Ok` を返せば同じ列に入るので、要件 3.3 のための追加のコードは要らない。相対の大きさについては `attaching_re_resolves_a_relative_height_against_the_new_default` が既に確かめている。

次の 2 点は百分率・相対と同じ、今の決まりである。

- 計算し直すのは「次に書く文字」の大きさである。表示済みの文字は、書いた時の大きさのまま残る。ただし見た目が既定と同じ文字は「既定」を指す番号を持つので、新しい既定に従う。`medium` で書いた文字も、ほかの装飾が無ければこれに当たる。
- 当て直しで失敗した指定は、警告を残さずに飛ばされる（`replay` が結果を捨てる）。

### 2.4 バルーンの定義の側

`disable.font.height` も `apply_font_tag` を通るが、`areka-parsers` が `u32` に読んだ数だけが渡る。9 語がここへ届く道は無い。範囲外とした「descript に語を書く」の働きは変わらない。

### 2.5 並べる処理・描く処理

- 大きさの上限も下限も無い。`look.rs`・`layout*.rs`・`draw*.rs` は値を切り詰めず、`CreateTextFormat` と `SetFontSize` にそのまま渡す。行の遠い側の端だけが、有限の範囲で頭打ちになる（`layout_scan.rs` の `saturating_add`）。
- 端数の大きさは、`\f[height,12.5]` や百分率で今も作れる。
- 極端な大きさも、今の `\f[height,1e30]`・`\f[height,0.0000001]` で作れる。9 語が新しい種類の値を持ち込むことは無い。

## 3. `f32` の計算

小さいプログラムで確かめた（Linux・`rustc`）。

| 調べたこと | 結果 |
|---|---|
| 既定 20 の 9 語 | 12・15・17.777779・20・24・30・40・24・16.666… |
| 既定 12 の `large` | `×6÷5` は 14.4 で `120%` と同じビット。`×1.2` は 14.400001 で違うビット |
| `larger` の後に `smaller`（0.5〜1000 を 0.5 刻みで 2,000 通り） | 元に戻らない数: `×6÷5`→`×5÷6` は 0、`×1.2`→`÷1.2` は 251、`×1.2`→`×(1/1.2)` は 419 |
| `larger` を重ねる（20 から） | `×6÷5` は 461 回、`×1.2` は 470 回まで正の有限値。次の 1 回が無限大になる |
| `smaller` を重ねる（20 から） | 577 回で 3e-45 に着き、以後は同じ値のまま。0 にはならない。17 回で 1 px を下回る |

ここから言えること:

- 倍率を「分子を掛けて分母で割る」形にすると、`large` と `120%` が同じ値になり、`larger` と `smaller` も打ち消し合う（調べた範囲）。計測の鍵 `FontKey` は大きさをビットで比べるので、ずれると見た目が同じ文字の区間が無駄に分かれる。
- 要件の例「2 度書くと 28.8」は、`f32` では 28.8 ちょうどにならない場合がある。`×1.2` を 2 度掛けると 28.800001、`×6÷5` を 2 度なら 28.8 になった。テストの期待値は、計算の形に合わせるか、許す差を決める必要がある。
- 絶対の 7 語は、既定の大きさが `u32` 由来の正の数なので、必ず正の有限値になる。

## 4. 要件とコードの対応

| 要件 | 使う物 | 不足 |
|---|---|---|
| 1.1〜1.4 | `apply_height`・`layers.default` | **不足**: 語ごとの倍率と計算 |
| 2.1〜2.4 | `apply_height`・`current.height` | **不足**: 今の大きさに掛ける計算（今の相対は足し算だけ） |
| 3.1・3.2 | `apply_height` は大きさだけを書く。戻しは既存 | なし |
| 3.3 | `Decoration::rebase` | なし。表示済みの文字の扱いは 2.3 |
| 3.4 | `apply_height` の出口の検査 | なし。届くのは `larger` だけ |
| 3.5〜3.7 | `parse_height` | なし |
| 4.1〜4.4 | `Note`・`classify_font_tag` | 印の腕を外す |
| 5.1〜5.5 | 文書 3 つ | 書き直し。5.5 はテストに縛られる（5 章） |
| 6.1〜6.5 | 兄弟テスト | 5 章の書き直しと追加 |

**制約**: 1,000 行の上限（6 章）。文書だけのウェーブなので、今のセッションでは実装しない。

## 5. 今の動きを固定しているテストと文書

`crates`・`tools`・`doc`・Lua・台本を検索した。

| 場所 | 固定している内容 | 必要な変更 |
|---|---|---|
| `look_font_tag_value_tests.rs` `a_stylesheet_size_keyword_is_accepted_as_vocabulary_only` | 9 語は大きさを変えず印を返す | 換算の期待へ書き直す |
| 同 `the_stylesheet_size_keywords_are_the_nine_css_words` | 9 語の並び（定数の名と型に依る） | 表の形に合わせる |
| `look_font_tag_tests.rs` `classify_font_tag_tells_…` | `height,large` は `Ignored` | `None` に変え、直前の注記も直す |
| `state_decoration_reset_tests.rs` `the_vocabulary_only_records_are_also_capped_at_one` | `x-large` を含む 3 件の警告 | `x-large` の行と件数を直す |
| 同 `no_failure_path_is_swallowed_without_a_record` | `Note::StylesheetKeyword` の腕の字面・腕の数 6 | 腕を除き、数を 5 にする |
| `crates/areka/src/mcp/check_script_judge_tests.rs` `row12_…` | `\f[height,large]` は `ignored` | 鳴らない側へ移す |
| `crates/areka/src/runtime_tests/strict_judges_tests.rs` | `areka-tools.md` の表 `diagnostic-rows` を読み、「出る台本」を全部 `strict` で再生して 1 件ずつ出ることを確かめる | テストの変更は不要。**文書の 12 行目を同じ変更で直さないと赤になる** |

`areka-tools.md` の 12 行目の「出ない台本」に `\f[height,large]` を足すと、`strict` の再生で `ignored` が出ないこと（要件 6.4 の一部）をこのテストがそのまま確かめる。表の行数 17 は変えられない。

直す文書は次の 3 つである。配布する説明書・ゴーストの台本・Lua に 9 語の記述は無かった。

- `doc/COMPAT_ARCHITECTURE.md` §8 の 1 行。最後の列の持ち主が `areka-P0-text-decoration-canon（要件 7.7）` になっている。要件 5.1・5.2 はこの列に触れていない。
- `doc/ukadoc-coverage/ledger/sakura-script.toml` の注記。「ログ: 出ない（正常経路）。」は残し、受けない形の記録の文も残す。直した後に `cargo test -p ukadoc-survey` が要る（同フォルダの `README.md` の決まり）。
- `doc/ssp-mcp/areka-tools.md` の 12 行目。

## 6. 1,000 行の上限とほかの spec

- 見張りは `crates/log-capture-kit/tests/file_length_guard_test.rs` である。改行の数が 1,000 を**超える**と赤になる。例外表はあるが、`roadmap.md` が「どの spec も例外表に触れない」と決めている。
- 案 A を写しの上で試作し、`rustfmt` を通すと 988 行だった（印の腕と「見送る」の注記が消え、表と計算が増える）。残りは 12 行なので、注記を増やす余地は小さい。
- `text-align-shadow-canon`・`choice-marker-styling`・`anchor-style-canon` も `look.rs` に触る予定で、いずれも brief だけである。実装の時に `look.rs` の行数を測り直す必要がある。
- `check-script-arg-checks` は `apply_font_tag` の値の誤りを使う予定である。本 spec は `FontTagIssue` と理由の定数を変えないので、ぶつからない見込み。
- 台帳は本 spec が `check_script_judge.rs` に触るとしているが、2.2 のとおり本番のコードは触らない。隣のテスト 1 か所だけが重なる。

## 7. 実装の案

### 案 A: `look.rs` の中で、9 語の配列を「語 → 基準と倍率」の表に替える

`HeightSpec::Keyword` をなくし、「既定の大きさに対する比」「今の大きさに対する比」の 2 つの腕を足す。表は語とこの腕の組を持つ。

- 長所: 新しいファイルが要らない。「基準を型で分ける」という `HeightSpec` の今の作りに合う。換算が 1 か所にまとまる。試作で動きと行数を確かめてある。
- 短所: `look.rs` が 988 行前後になり、後の spec の余地が減る。

### 案 B: 表と引き当てを新しい兄弟ファイルに置く

- 長所: `look.rs` は今より短くなる見込み。後の spec のための余地が残る。
- 短所: `src/` の `.rs` は `lib.rs` の一覧（`PURE_SOURCES` と件数 122）に載せないと赤になる。`look.rs` の子モジュールにしても同じである。`lib.rs` に触る spec は「1 ウェーブに 1 本」の席を使う決まりで、台帳は本 spec を「使わない」としている。9 行の表には大げさでもある。

### 案 C: 絶対の 7 語を既存の `HeightSpec::Percent` で表す

`large` を `Percent(120.0)` に読み替え、今の大きさに掛ける腕だけを 1 つ足す。

- 長所: 腕が 1 つ少ない。百分率と同じ基準であることが構造で保証される。
- 短所: `small` の 8/9 は 88.888… と書くことになり、表の倍率（分数）と文書が字面で一致しない。

### `HeightSpec::Keyword` に中身を持たせる形

`Keyword(語の列挙)` のように語を運び、`apply_height` で倍率を引く形もある。案 A と結果は同じだが、列挙と倍率の表の 2 つを保つことになり、行数も増える。

### 比較

| | 案 A | 案 B | 案 C |
|---|---|---|---|
| `look.rs` の行数 | 988（試作） | 983 未満の見込み | 987 前後の見込み |
| `lib.rs` の席 | 使わない | 使う | 使わない |
| 倍率と文書の一致 | 分数のまま | 分数のまま | `small` が小数になる |

設計の出発点には案 A を勧める。実装の時に `look.rs` が既に上限に近づいていたら、案 B に切り替える。

## 8. 規模とリスク

- **規模: S**（3〜5 タスク）。本番のコードは 2 ファイル、テストは 4 ファイル、文書は 3 つ。
- **リスク: 低**。既存の計算の腕を増やすだけで、下流は今の道をそのまま通る。残るリスクは行数の上限と、文書とコードを同じ変更で直し忘れることである。

## 9. 要件の見直しの候補

1. **3.4・6.3**: `smaller` と絶対の 7 語は、この条件に届かない。テストできるのは `larger` だけであると書くと、実装者が作れないテストを探さずに済む。
2. **3.3**: 計算し直すのが「次に書く文字」だけで、表示済みの文字は変わらないことが読み取れない。
3. **5.5**: 文書の直しがテストに縛られていることを書き足す価値がある。
4. **5.1・5.2**: `COMPAT_ARCHITECTURE.md` の行の持ち主の列をどう書くかが決まっていない。
5. **A1 と換算の表の前置き**: 「倍率は CSS の対応表に合わせる」と書くが、対応表にあるのは絶対の 7 語だけで、`larger`・`smaller` の 1.2 は別の根拠になる（10 章）。
6. **例の 28.8**: 3 章のとおり、計算の形によっては 28.800001 になる。「約」を付けるか、計算の形を設計で決める。

## 10. 設計へ持ち越すこと

### 決めること

1. 表の置き場所（案 A・B・C）。
2. 倍率の持ち方。分子と分母の組にするか、小数にするか。3 章の結果は前者に有利である。
3. テストの期待値の比べ方。ビットの一致か、許す差を置くか。
4. `Note::StylesheetKeyword` を消すか残すか。残すと、出す所の無い印のために腕とテストが残る。
5. `areka-tools.md` の 12 行目の「出ない台本」に `\f[height,large]` を足すか。
6. `COMPAT_ARCHITECTURE.md` の行の持ち主の列の書き方。
7. `larger`・`smaller` の重ね過ぎに上限・下限を置くか。今の `\f[height,数]` にも無いので、置かないのが要件の「数と同じ」に合う。

### 確かめていないこと

- **CSS の倍率の原文**: この環境から w3.org を開けない。Web 検索の要約では、絶対の 7 語の倍率は要件の表と一致し、`xxx-large` は 3/1 だった。同じ要約は「Level 4 に固定の比の勧めは無く、1.2 は CSS2 の段の比」と書く。`larger`・`smaller` の 1.2 の根拠は原文で確かめる必要がある。
- **Windows での動き**: 組み立てもテストも実行していない。試作は `look.rs` と `color.rs` の写しだけを Linux で動かした物で、テキスト層・`check_script`・`strict` を通した確認ではない。
- **極端に小さい・大きい字を DirectWrite がどう扱うか**: 3e-45 や 1e37 を渡した結果は知らない。今の `\f[height,数]` でも同じ値を渡せるので、本 spec が新しく作る問題ではない。
- **SSP の実際の大きさ**: 要件の方針どおり測っていない。
