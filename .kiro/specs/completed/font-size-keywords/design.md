# Design Document

## Overview

**Purpose**: `\f[height,…]` に書いたスタイルシートの語 9 個で、文字の大きさが変わるようにする。
**Users**: 台本を書くゴーストの作者。
**Impact**: 今の areka は 9 語を受け取って警告を残すだけである。`crates/areka-emo-text/src/look.rs` の大きさの計算に腕を 2 つ足し、「効かない」という印を除く。文字を並べる処理・描く処理は変えない。

### Goals

- 要件の換算の表を、コードの 1 つの表として持つ。
- 9 語が、数・相対・百分率と同じ道（計算 → 「正の有限値か」の検査 → 指定の記憶）を通る。
- 警告・`check_script`・`strict` の再生の 3 か所から「効かない」の知らせをなくす。

### Non-Goals

- 9 語のほかの書き方、`descript.txt` の `font.height` に書いた語、`\f` のほかのキー。
- `larger`・`smaller` の上限と下限。`\f[height,数]` にも無いので置かない。

## Boundary Commitments

### This Spec Owns

- 9 語の読みと、語ごとの基準・倍率の表（`look.rs`）。
- `Note::StylesheetKeyword` の除去と、それを見ている 2 か所の直し。
- 9 語の決まりを書いた文書 3 か所と、今の動きを期待しているテストの書き直し。

### Out of Boundary

- `state_decoration.rs` のほかの腕、`classify_font_tag` のほかの分類、`FontTagIssue` と理由の定数。
- `crates/areka-runtime/src/strict_judges.rs` と `crates/areka/src/mcp/check_script_judge.rs` の本番のコード。`classify_font_tag` の答えを写すだけなので、直す所が無い。
- `areka-P0-text-decoration-canon` の spec 文書（完了済みなので書き換えない）。

### Allowed Dependencies

- `look.rs` の中の `LookLayers`・`TextLook`・`single_value`・`issue` だけを使う。新しい crate も新しい `use` も足さない。
- `look.rs` は記録を出さない。`warn!` を出すのは今までどおり `state_decoration.rs` である。

### Revalidation Triggers

- `Note` の腕か `classify_font_tag` の分け方が変わる（`check-script-arg-checks` がここを使う予定）。
- `LookLayers::default` の大きさの決まり方か、`Decoration::rebase` の当て直し方が変わる。
- `look.rs` の行数が増える（下の「着手時に測り直すこと」）。
- ukadoc が語か大きさを定める。

## Architecture

### Existing Architecture Analysis

`\f` の値は次の順に流れる。変えるのは図の下の 2 組だけである。

```mermaid
graph LR
    Tag[f tag args] --> Apply[apply_font_tag]
    Apply --> Parse[parse_height]
    Parse --> Height[apply_height]
    Height --> Look[TextLook height]
    Apply --> State[apply_font_args]
    Apply --> Classify[classify_font_tag]
    State --> Warn[warn log]
    State --> Applied[applied tokens and rebase]
    Classify --> Check[check_script]
    Classify --> Strict[strict playback]
```

- **`parse_height`・`apply_height`**: 9 語を、基準と倍率を持つ値に読み、大きさを計算する。
- **`apply_font_args`・`classify_font_tag`**: 印 `Note::StylesheetKeyword` の腕を除く。
- `apply_font_args` は、成功した指定をトークンのまま憶え、既定の大きさが変わると `rebase` で当て直す。9 語も同じ列に入るので、バルーンの切り替え（3.3）のためのコードは要らない。

### 設計の決定

| # | 決定 | 理由 |
|---|---|---|
| D1 | 表は `look.rs` に置く（research の案 A） | 新しいファイルを足すと `lib.rs` の一覧の書き直しが要り、`lib.rs` は 1 ウェーブに 1 本の spec しか触れない |
| D2 | 倍率は分子と分母で持ち、**掛けてから割る** | `large` と `120%` がビットまで同じ値になり、`larger` の後の `smaller` で元の値に戻る。倍率を先に小数へすると、どちらもずれる |
| D3 | `Note::StylesheetKeyword` を消す | 出す所が無くなる。消せば、見ている所の直し漏れがコンパイルの失敗で見つかる |
| D4 | 9 語のどれにも上限も下限も置かない | 数の指定と同じ。有限の値にならないときは今の検査が止める。CSS Fonts Module Level 4 は 9 デバイスピクセル未満を避けるよう勧めるが、`\f[height,7]` は 7 のまま通るので、語だけを止めると要件 3 の「ほかの指定と同じ決まり」に合わない（既定 12 の `xx-small` は 7.2 になる） |
| D5 | `areka-tools.md` の 12 行目の「出ない台本」に `\f[height,large]` を足す | 自動テストがこの欄を読んで再生するので、`ignored` が出ないことも確かめられる |
| D6 | §8 の行の出典の列は「`font-size-keywords`（要件 …）／上書き: `areka-P0-text-decoration-canon`（要件 7.7）」と書き、項目の頭に「【上書き】」を付ける | 同じ表の既存の行（右ボタンのクリックの順・`surface.append` の終状態）がこの書き方をしている |

### Technology Stack

今の構成（Rust 2024・`areka-emo-text`）のまま。足す依存は無い。

## File Structure Plan

`look.rs` の行番号は 2026-12-23 の `main` `23fc674c` のもので、2026-12-31 の `69fb9a8e7` でもほぼ同じ。ほかのファイルの行番号は `69fb9a8e7` のもの。先に着地する `choice-marker-styling`・`anchor-style-canon`・`crate-tangle-tests-home` で動くので、実装の時は名前で探し直す。

### Modified Files（本番のコード）

| ファイル | 場所 | 変更 |
|---|---|---|
| `crates/areka-emo-text/src/look.rs` | 499〜502 行 `Note::StylesheetKeyword` | 腕と注記を消す |
| 同 | 553 行 `FontClass::Ignored` の注記 | 「・スタイルシートの語」を消す |
| 同 | 567 行 `classify_font_tag` | `\| Note::StylesheetKeyword` を消す |
| 同 | 595〜602 行 `STYLESHEET_SIZE_KEYWORDS` | 表 `STYLESHEET_SIZES` に替える。「換算を見送る」の注記も書き直す |
| 同 | 737 行付近 `apply_font_tag` の注記 | 大きさの基準の説明を「相対と `larger`／`smaller` はそのとき効いている大きさ、百分率と絶対の 7 語は既定の大きさが基準」に直す |
| 同 | 844〜863 行 `HeightSpec` | `Keyword` を消し、`OfDefault`・`OfCurrent` を足す。注記の「6 通り」を「7 通り」にする |
| 同 | 876〜878 行 `parse_height` | 表を引いて、当たった語の `HeightSpec` を返す |
| 同 | 888〜909 行 `apply_height` | `Keyword` の腕を 2 つの計算の腕に替える。注記の「6 通り」を「7 通り」にする |
| `crates/areka-emo-text/src/state_decoration.rs` | 497〜505 行 `apply_font_args` | `Note::StylesheetKeyword` の腕を消す |

### Modified Files（テスト）

| ファイル | 場所 | 変更 |
|---|---|---|
| `crates/areka-emo-text/src/look_font_tag_value_tests.rs` | 105〜116 行 `the_stylesheet_size_keywords_are_the_nine_css_words` | 書き直す（T1） |
| 同 | 217〜227 行 `a_stylesheet_size_keyword_is_accepted_as_vocabulary_only` | 名前ごと書き直す（T2）。続けて T3〜T6 を足す |
| 同 | 200〜207 行 `a_height_value_that_cannot_be_read_leaves_the_size_alone` | 読めない値に `Large`・`xxx-large`・`12pt` を足す（T7） |
| `crates/areka-emo-text/src/look_font_tag_tests.rs` | 567〜595 行 `classify_font_tag_tells_ignored_unknown_key_or_nothing` | `height,large` の期待を `None` にし、直前の注記から「スタイルシートの語」を消す。9 語すべてが `None` になることを足す（T8） |
| `crates/areka-emo-text/src/state_decoration_reset_tests.rs` | 292〜307 行 `the_vocabulary_only_records_are_also_capped_at_one` | `x-large` の行を消し、件数をその時の数から 1 減らす（`69fb9a8e7` では 3。`anchor-style-canon` も色の語の行を変える）。注記から「スタイルシートの語」を消す（T9） |
| 同 | 536〜557 行 `no_failure_path_is_swallowed_without_a_record` | `ARMS` から `Note::StylesheetKeyword` の要素を消し、長さをその時の数から 1 減らす（`69fb9a8e7` では 6。`choice-marker-styling`・`anchor-style-canon` も腕の数を変える）（T10） |
| 同 | 196 行の後 | T11・T12 を足す |
| `crates/areka/src/mcp/check_script_judge_tests.rs` | 254〜260 行 `row12_font_key_accepted_without_effect` | `\f[height,large]` を「出る」の列から外し、9 語すべてを「出ない」で確かめる（T13） |
| `crates/areka/src/runtime_tests/strict_judges_tests.rs` | `diagnostic_rows_replay_as_the_document_says`（文書の表を回すテスト）の次 | 9 語の再生で記録が無いことを確かめるテストを足す（T14）。`crate-tangle-tests-home` がこのファイルを移すので、移った先を直す |

### Modified Files（文書）

| ファイル | 場所 | 変更 |
|---|---|---|
| `doc/compat-architecture.md` | §8・271 行「スタイルシートの大きさキーワード」 | 行を書き直す（下の「文書の文面」） |
| `doc/ukadoc-coverage/ledger/sakura-script.toml` | 5067〜5071 行、`\f[height,数値]` の `note` | 「壊れ方」と「ログ」の 2 行を直す。`owner`・`status` は変えない |
| `doc/ssp-mcp/areka-tools.md` | 153 行、表 `diagnostic-rows` の 12 行目 | `\f[height,large]` を「出る台本」から「出ない台本」へ移す |

新しいファイルは無い。

### 着手時に測り直すこと

- **`look.rs` の行数**。今は 983 行で、下の設計どおりに書いて `rustfmt` を通すと 989 行になった（差は +6）。上限は 1,000 行である（`crates/log-capture-kit/tests/file_length_guard_test.rs`。例外の表には足さない）。先に着地する `choice-marker-styling` で 986 行、続く `anchor-style-canon` で約 970 行になる見込みなので、案 A で収まる見込みである（2026-12-31 に 2 本の設計とブランチで確かめた）。
- **`rustfmt` の後に 1,000 行を超える見込みなら案 B に切り替える**（差は +6〜+7 行。目安は着手時に 994 行以上）。`HeightSpec`・`STYLESHEET_SIZES`・`parse_height` を新しい兄弟ファイル `crates/areka-emo-text/src/look_height.rs` へ移し、`look.rs` から `use` する。`lib.rs` に `mod look_height;` を足し、移した型・表・関数は `pub(crate)` にする。このとき `crates/areka-emo-text/src/lib.rs` の `PURE_SOURCES` に 1 行足し、件数の期待値（`69fb9a8e7` では 135）を 1 増やす。`lib.rs` の `mod` の行と一覧の重なりは待つ理由にしない。後から着地する方が取り込んで直す（`roadmap.md` の C56 の約束）。
- `Note::StylesheetKeyword` を見ている所が 2 か所のままか（`git grep StylesheetKeyword -- crates`）。2026-12-31 の `69fb9a8e7` では 2 か所のまま。

### 着手の順（2026-12-31 に開発者が承認）

`anchor-style-canon` と `crate-tangle-tests-home` の着地を待ってから実装する（`roadmap.md`「C56 の実装の順」）。どちらも本 spec と同じテストのファイルを変えるか移すためである。2 本が着地したら `main` を取り込み、上の行番号・件数・テストの置き場だけを見直して `/kiro-impl` へ進む。

## Components and Interfaces

| Component | 場所 | 役割 | Requirements |
|---|---|---|---|
| 換算の表 `STYLESHEET_SIZES` | `look.rs` | 語 → 基準と倍率 | 1.1, 1.3, 2.1, 2.2, 3.6 |
| 大きさの計算 `HeightSpec`・`parse_height`・`apply_height` | `look.rs` | 読みと計算と検査 | 1.1〜1.4, 2.1〜2.4, 3.1, 3.2, 3.4〜3.7 |
| 印を見る所 `apply_font_args`・`classify_font_tag` | `state_decoration.rs`・`look.rs` | 警告と `ignored` | 3.3, 4.1〜4.4 |
| 文書 3 か所 | `doc/` | 決まりの登記 | 5.1〜5.5 |

### 換算の表と大きさの計算

```rust
#[derive(Clone, Copy)]
enum HeightSpec {
    Absolute(f32),
    Relative(f32),
    Percent(f32),
    Default,
    Disable,
    /// 既定の見た目の大きさ × 分子 ÷ 分母。
    OfDefault(f32, f32),
    /// そのとき効いている大きさ × 分子 ÷ 分母。
    OfCurrent(f32, f32),
}

const STYLESHEET_SIZES: [(&str, HeightSpec); 9] = [
    ("xx-small", HeightSpec::OfDefault(3.0, 5.0)),
    ("x-small", HeightSpec::OfDefault(3.0, 4.0)),
    ("small", HeightSpec::OfDefault(8.0, 9.0)),
    ("medium", HeightSpec::OfDefault(1.0, 1.0)),
    ("large", HeightSpec::OfDefault(6.0, 5.0)),
    ("x-large", HeightSpec::OfDefault(3.0, 2.0)),
    ("xx-large", HeightSpec::OfDefault(2.0, 1.0)),
    ("larger", HeightSpec::OfCurrent(6.0, 5.0)),
    ("smaller", HeightSpec::OfCurrent(5.0, 6.0)),
];
```

- **計算**: `OfDefault(n, d)` は `layers.default.height * n / d`、`OfCurrent(n, d)` は `current.height * n / d`。この順を守る理由（D2）は、コードから読み取れないので注記を 1 行残す。
- **基準**: `OfDefault` は、`\f[disable]` の後でも百分率と同じ `layers.default` を使う。
- **読む順**: `default`・`disable` → 9 語 → 百分率 → 相対 → 数。今と同じ。語は小文字の完全一致で引く。
- **出口**: 9 語も `Ok(None)` を返す。正の有限値にならないときは、今の検査が `REASON_HEIGHT_NOT_POSITIVE` を返し、大きさを変えない。
- **この検査に届くのは `larger` だけ**: `smaller` は重ねても 0 にならず、絶対の 7 語の基準は正の整数から作られる。`larger` は 6 を掛けた時点で `f32` の最大を超えると止まるので、1.2 を直に掛けた場合より少し早い（20 から始めて 461 回まで有限）。
- 注記には ukadoc に記述が無いことと、CSS に合わせたことを書く。spec の名前と要件の番号は書かない。

### 印を見る所

- `apply_font_args` は腕を 1 つ消すだけである。9 語は `Ok(None)` の腕（記録なし）を通り、失敗すれば今の `Err` の腕が警告を残す。
- `classify_font_tag` は 9 語に `None` を返す。`check_script` と `strict` の再生はこの答えを写すので、両方の `ignored` が同時に消える。`VocabularyOnly` と `Unowned` は `Ignored` のままなので、`\f[sub,1]`・`\f[align,center]` の知らせは残る。

### 文書の文面

実装の時に前後の行と文体を合わせてよいが、書く内容は変えない。

**`doc/compat-architecture.md` §8 の行**（4 列）:

1. **項目**: `**【上書き】スタイルシートの大きさキーワード**`（今の行と同じく太字にする）（`xx-small`〜`xx-large`・`larger`／`smaller`。正典は語も大きさも定めない）
2. **裁量**: 9 語で大きさを変える。絶対の 7 語は既定の見た目の大きさの 3/5・3/4・8/9・1・6/5・3/2・2 倍（重ねて効かない）。`larger` はそのとき効いている大きさの 1.2 倍、`smaller` は 1/1.2（重ねて効く）。整数に丸めない。小文字の完全一致だけを受け、`xxx-large` は読めない値として扱う。定義点＝`look.rs::STYLESHEET_SIZES`。以前は「語彙のみ」（受理して大きさを変えず、記録を残す）だったが、2026-12-23 の開発者の裁定で改めた。
3. **根拠**: 正典逐語「スタイルシートのサイズ指定も可能。」の 1 文だけで、語の一覧も大きさの対応も無い（今の行の URL を残す）。CSS を知る作者の予想と合うように、絶対の 7 語は CSS Fonts Module Level 4 の対応表に、`larger`／`smaller` は CSS2 が段の比として挙げた 1.2 に合わせた。以前に換算を見送った理由は「上流が語形を定めたときに二重の正典ができる」だった。ukadoc が語か大きさを定めたら、この行と定義点を ukadoc に合わせる。
4. **出典**: font-size-keywords（要件 1〜3・5.1・5.2）／上書き: areka-P0-text-decoration-canon（要件 7.7）

**`sakura-script.toml` の `note`**:

- 「壊れ方」の行: 「百分率（既定の大きさが基準）」の後に「・スタイルシートの 9 語（xx-small〜xx-large は既定の大きさ、larger／smaller はそのとき効いている大きさに倍率を掛ける）」を足す。
- 「ログ」の行: 「ログ: 出ない（正常経路）。受けない形のときはキーと値の組ごとに 1 台詞 1 度記録する。」にする。

**`areka-tools.md` の 12 行目**: 「出る台本」は `\f[sub,1]`・`\f[align,center]`、「出ない台本」は `\f[bold,1]`・`\f[height,large]`。この行はコードと同じコミットで直す。片方だけだと `strict_judges_tests.rs` が落ちる。

## Requirements Traceability

| Requirement | 実現する所 | 確かめるテスト |
|---|---|---|
| 1.1 | `STYLESHEET_SIZES`・`apply_height` の `OfDefault` | T2 |
| 1.2 | `OfDefault` は今の大きさを読まない | T3 |
| 1.3 | `medium` の 1/1 | T2 |
| 1.4 | `OfDefault` の基準は `layers.default` | T4 |
| 2.1 | `larger` の `OfCurrent(6, 5)` | T2 |
| 2.2 | `smaller` の `OfCurrent(5, 6)` | T2 |
| 2.3 | `OfCurrent` は今の大きさに掛ける | T3 |
| 2.4 | 同上 | T3 |
| 3.1 | `apply_height` は `height` だけを書く | T2 |
| 3.2 | 既存の `Default` の腕・`reset_look` | T12 |
| 3.3 | 既存の `applied` と `rebase` | T11 |
| 3.4 | `apply_height` の出口の検査と、既存の `Err` の腕の警告 | T5, T12 |
| 3.5 | 丸めない計算 | T2, T6 |
| 3.6 | `parse_height` の完全一致 | T1, T7 |
| 3.7 | 既存の `REASON_BAD_HEIGHT` | T7 |
| 4.1 | `Ok(None)` の腕 | T12 |
| 4.2 | `classify_font_tag` | T8, T13 |
| 4.3 | 同上 | T14, 文書の表を回す既存のテスト |
| 4.4 | `VocabularyOnly`・`Unowned` は `Ignored` のまま | T8, T13, 同上 |
| 5.1 | §8 の行の 1〜3 列 | 目視 |
| 5.2 | §8 の行の 2・3 列 | 目視 |
| 5.3 | 台帳の `note` | `cargo test -p ukadoc-survey`（書式）と目視 |
| 5.4 | 台帳の `owner`・`status` を触らない | 差分の目視 |
| 5.5 | `areka-tools.md` の 12 行目 | 文書の表を回す既存のテスト |
| 6.1 | — | T2 |
| 6.2 | — | T2, T4 |
| 6.3 | — | T3, T5 |
| 6.4 | — | T8, T12, T13, T14 |
| 6.5 | — | T1, T2, T8, T9, T10, T13 |

## Error Handling

新しい失敗の種類は無い。

| 場合 | 動き |
|---|---|
| `larger` を重ねて有限の値にならない | 大きさを変えず、`REASON_HEIGHT_NOT_POSITIVE` の警告を 1 台詞に 1 度残して再生を続ける |
| 9 語にも他の形にも当たらない値 | 大きさを変えず、`REASON_BAD_HEIGHT` の警告を残す（今のまま） |

`rebase` の当て直しで失敗した指定は、警告なしで飛ばされる。百分率・相対と同じ今の動きで、変えない。

## Testing Strategy

どれも決定論テストで、兄弟のテストファイルに置く。期待値はビットの一致（`assert_eq!`）で比べ、許す差は置かない。計算の順（D2）が変わったことにも気づけるようにするためである。期待値は実装の式を写さず、数で書く。

**`look_font_tag_value_tests.rs`**（既存の足場: 既定 20・無効表示 14・今の大きさ 33）

- **T1**（書き直し）: `STYLESHEET_SIZES` の語が、9 語の並びと一致する。
- **T2**（書き直し）: 9 語の表を `expect_only` で回し、大きさだけが変わり、印が無いことを確かめる。期待値は `xx-small` 12、`x-small` 15、`small` 17.777779、`medium` 20、`large` 24、`x-large` 30、`xx-large` 40、`larger` 39.6、`smaller` 27.5。既定と今の大きさが違うので、基準の取り違えも見つかる。
- **T3**: 今の大きさを 20 にして `larger`・`larger`・`smaller`・`smaller` を順に当て、24・28.8・24・20 になる。続けて `x-large`・`large` で 24（重ならない）、`10`・`larger` で 12、`+10`・`smaller` で 18.333334、`50%`・`larger` で 12、`xx-large`・`smaller` で 33.333332 になる。
- **T4**: `\f[disable]` を当てた後（大きさ 14）、`large` が 24、`medium` が 20 になる。
- **T5**: 今の大きさを 3e38 にして `larger` を当てると、`REASON_HEIGHT_NOT_POSITIVE` が返り、大きさが 3e38 のまま変わらない。
- **T6**: 既定 12 で `large` と `120%` が同じビットの 14.4 になる。
- **T7**（追加）: `Large`・`xxx-large`・`12pt` が `REASON_BAD_HEIGHT` で断られる。

**`look_font_tag_tests.rs`**

- **T8**（書き直しと追加）: 9 語の分類が `None`、`sub`・`outline`・`align` は `Ignored` のまま。

**`state_decoration_reset_tests.rs`**

- **T9・T10**（書き直し）: File Structure Plan のとおり。
- **T11**: 既定 12 の状態で `large` を当てると 14.4、続けて `larger` で 17.279999 になる。`attached_layers`（既定 20）を差し込むと 28.8 に計算し直される。
- **T12**: 9 語を順に当てて `warn` が 0 件。その後の `\f[height,default]` と、もう一度 `large` を当てた後の `\f[default]` で、どちらも既定の大きさに戻る。同じ捕捉の中で `\f[height,3e38]` と `larger` を当てると、警告がちょうど 1 件になり、大きさは 3e38 のまま変わらない（警告を拾えていることの確かめを兼ねる）。

**`check_script_judge_tests.rs`・`strict_judges_tests.rs`**

- **T13**（書き直し）: 9 語の台本に診断が付かない。`\f[sub,1]`・`\f[align,center]` は `ignored` のまま。
- **T14**: 9 語の台本を `play` で再生し、記録が 0 件。
- 既存の、表 `diagnostic-rows` を回すテスト: 変更しない。12 行目の `\f[height,large]` が「出ない」側で通る。

**実行する物**（Windows の実装のセッション）: `cargo test -p areka-emo-text`・`-p areka-runtime`・`-p areka`・`-p ukadoc-survey`・`-p log-capture-kit`（行数の見張り）。

## 確かめていないことと、違っていたときに直す所

- **Windows では組み立てもテストもしていない。** 上の 989 行と大きさの値は、`look.rs` と `color.rs` の写しにこの設計を当て、Linux で動かして得た（兄弟のテスト 102 本も、T2・T8 にあたる直しを入れた形で通った）。`state_decoration.rs`・`check_script`・`strict` の再生を通した確認ではない。
- **実際の見え方**: `\f[height,数]` で同じ大きさを指定したときと同じになる見込みである。違っていたら、9 語の側ではなく、大きさを読む側（`viewbox_draw_decoration.rs` の `apply_font_ranges`）を調べる。
- **CSS の倍率は確かめた**（2026-12-31・W3C の原文）。CSS Fonts Module Level 4 の「Absolute Size Keyword Mapping Table」の 7 語の倍率と、CSS2（1998 年の勧告）が隣の段との比として挙げた 1.2 は、要件の表と一致した。
