# 設計レビュー: script-impact-tiers

> 2026-12-23。`design.md` の主張を、`research.md` ではなくブランチの先端 `76c9911` のソースで確かめた。
> **実行**＝Linux で動かして確かめた。**読み**＝コードを読んで確かめた。Windows のビルドとテストは動かしていないので**未確認**である。パスの `crates/` は省く。

## まとめ

段の表 1 つと記録の関数 1 組を `areka-runtime` に置き、実行へ渡した所で呼ぶ設計は、今の受け口・書きの列・読む段の作りに無理なく入る。要件の付録の表は、正典の写し（カタログ）の全項目を覆っている。直す必要があるのは、`\j` の段の引き方が 2 つの関数の間で決まっていないこと 1 件で、骨組みには影響しない。

**判定: GO**（重大な指摘 1 を、タスクを作る前に `design.md` へ反映する）

## 重大な指摘

### 🔴 指摘 1: `impact_of_command` が運び名 `\j` をどう引くかが書かれていない

- **問題**: `\j[…]` の行は `TagForm::Tag("j")` で持つ。頭の `\` を取って `Tag` を引く決まりは、`impact_of` の対応表にだけ在る。一方、開く系の受け口は `impact_of` を通らず、`stamp(&caller, name, &params)` を呼ぶ。このとき `name` は `"\\j"` である（`areka-session/src/readme/readme_cue.rs` の `classify(name, &params)`・`areka-parsers/src/sakura/model.rs` の `JUMP_TAG_CARRIER`）。`impact_of_command` の説明は「`\!` の名前と引数の段。表に無ければ `None`」なので、そのとおりに書くと `\j` は `None` になる。
- **影響**: 高のタグ `\j` の `open_external` にだけ段と出どころが載らない。`check_script` は高と答えるので、2 つの答えも食い違う（要件 2.2）。8.2 のテストが見つけるが、直し方を実装の途中で決めることになる。
- **直し方**: 運び名の読み替えを `impact_of_command` の中に置き、`impact_of` の `GenericCommand` の腕はこの関数を呼ぶだけにする。説明を「汎用の運び手の名前と引数の段。名前の頭が `\` なら、残りの綴りで `Tag` の行を引く」に直す。`impact_table_tests.rs` に `impact_of_command("\\j", &["http://a/"]) == Some(High)` を足す。
- **対応する要件**: 2.2・4.5・8.2
- **設計の場所**: 「impact_table」の関数の宣言と「引き方」の表、「script_impact」の `stamp`

## 良い点

- **`set_property` の記録を、書いた直後に書きの列のスレッドで出す**（D6）。答えの側は、待つ側が居ないと覗かずに捨て（`areka/src/mcp/mod.rs` の `poll_later`）、ゴーストが替わると結果を読む前に断る（`set_property.rs` の `peek_with`）。書けた値の記録が落ちない置き場はここだけである。
- **運び名を `Raw` と印 1 つで落とす**（D4）。再生の警告・strict・`check_script` の今の道をそのまま使うので、新しい分岐は `read_note_point` の腕 1 つで済む。

## 確かめた点

| 確かめたこと | 結果 |
|---|---|
| 書きの列の仕事の中で記録できるか | できる（読み）。`write_queue.rs` は仕事ごとに `CarriedLog` を入れてから実行する。`push_write` の仕事は `tx.send(write())` の 1 行なので、書きと送りの間に記録を挟める。送りの失敗は記録に影響しない |
| 残る名前の判定 | 合う（読み）。`KEY_TABLE` の `file(…)` の行はどれも名前では書けない。ファイルに残る書き込みは、表示倍率・`areka.log.keepdays`・エイリアスの専用の道だけが `Written` を返す。要件 2.8 の行は今 0 件 |
| `Clone` を外せるか | 外せる見込み（読み・ビルドは未確認）。登録は `seat_cues.rs` の `[Box<dyn BootCueSink>; 2]`、`play_into` は `impl CueSink`、一致のテストは `Box<dyn CueSink>` で受ける。複製しているテストは見つからなかった。外さないと一括の実装とぶつかり、`BootCueSink` を自分で実装できない |
| 運び名の診断の件数 | `check_script` は `unknown_command` 1 件、strict の記録も 1 件（読み）。`diagnose` も `Tracer::head` も印を `read_note_point` に通し、`Raw` の腕は何も足さない |
| 再生の警告の件数 | strict でない再生で 1 件（読み）。strict では、strict の記録と `raw_ignored` の 2 行が warn で残る。知らないタグと同じ動きである |
| 運び名の別の書き方 | `\!["\f",bold,1]` は名前が `\f`、`\![\\f,bold]` は `\\f` になり、どちらも頭が `\` なので当たる（実行）。運び名を `\![…]` で書いている既存のテストと辞書は 0 件 |
| 宛先 `areka::impact` | `get_log` の `status` に残る（読み）。`areka` の行は完全一致、`areka::install`・`areka::update` は `::` で区切った下だけに当たるので、最後の行に届く。`UNKEPT_TARGETS` にも当たらない |
| `None` の欄 | 今の `dropped` が `Option<&str>` を同じ形で渡している（読み） |
| 見本の表を `areka-session` から引けるか | 引ける（読み）。dev-dependencies に `areka-runtime` の `test-support` が在る |

### 段の表が全項目を覆うか

付録を機械で読み取り、3 つと突き合わせた（実行）。

- 行の数は高 41・中 16・低 200 で、設計の 257 行と合う。
- 網羅台帳 `sakura-script.toml` とカタログの `list_sakura_script` の項目は、同じ 342 個である。見出しだけの「環境変数の記述例」を除く 341 個が、付録のちょうど 1 行に当たる。抜けと重なりは 0 件だった。
- 受け手の表 `CANONICAL_ROWS` のうち、綴りを直に書いた `\!` の行は全部載っている。定数で書いた行（`bind`・`bind-noevent`・`*`・`text,reveal`）も付録に在る。
- 逆に、付録の 28 行はカタログに無い（`ical-get`・`filewatch`・`schedule-add`・`timemachine`・`gamepad` など）。カタログが古い写しであることと、`text,reveal` が areka 独自であることによる。

### 設計済みの spec との食い違い

見つからなかった（読み）。

- `check-script-arg-checks`: `command_points` は `GenericCommand` だけに呼ばれるので、`Raw` になった運び名に二重の診断は付かない。「内部用 6 つ」は、`PropSetCueSink` を残す D7 と合う。
- `range-choice-tag`・`balloon-inline-image`: 命令が増えると `impact_of` の `match` でコンパイルが止まる。写す先の鍵 `__q`・`_b` は付録に在る。
- `sakura-time-critical`: `\t` は裸のタグの腕が運び名へ写すので、`\![…]` の道を塞いでも動く。
- `zorder-property`: 足す行の住み場所は `Fast` なので、2.8 のテストと `record_if_kept` のどちらにも当たらない。

## 小さな指摘

| # | 指摘 | 直し方 |
|---|---|---|
| 1 | 2.4 のテストが、鍵を `impact_of_command` で引くと誤って赤になる場合がある。`dropdefault` は第 2 引数が `url` か `file` の行しか無いので、後の spec が受け手 `(execute, dropdefault)` を足すと、行が在るのに「足りない」と出る | 「段の表」の 3 に「名前と第 1 引数が合う行が 1 つ以上在るかで見る。第 2 引数の条件は見ない」と書く |
| 2 | 同じ理由で、7 の「段が中か高の行」も鍵だけでは決まらない（`createnar` は中と高の 2 行） | 7 に「合う行のうち、いちばん高い段で見る」と書く |
| 3 | `\![move,…,--event=…]` の完了のイベントと、`\![raiseother]` の失敗のイベントへの応答は、出どころが `GHOST` なので `by="ghost"` になる（`areka-kanade/src/request_origin.rs` の `of_event`）。要件 4.2 の「台本が起こしたイベントへの応答」と読む人が居る | 呼び名の表の下に「この 2 つと選択肢のイベントへの応答は `ghost` になる。運ばれている値をそのまま使うため（Q7）」と足し、`doc/impact-tiers.md` にも書く |
| 4 | `strict_tests.rs` の印と点の対応表（231〜233 行目）と、`check_script_judge_tests.rs` の `row04` に、新しい印の行が要る。どちらも足さなくても赤にならないので、忘れやすい | 「期待を変えるテスト」に 2 行足す |
| 5 | 「運び名」の節は、`ledger_keys` を回すテストをどちらのファイルに置くか書いていない。`ledger_keys` は `areka-runtime` に在り、`areka-parsers` のテストからは引けない | 「`decode_reserved_tests.rs` は `\f`・`areka.prop.set`・`areka.` だけの名前など固定の綴り、`ledger_keys` の全部は `runtime_tests/script_impact_tests.rs`」と書く |
| 6 | W1 は読みでほぼ答えが出ている | W1 の仮の答えに、上の表の結果を足す |

## 網羅台帳との突き合わせをテストにできるか（O4）

**できる。新しい依存は要らない。** 重大な指摘ではないが、小さく作れるので足すことを勧める。

- **読む相手**: 台帳でなく `doc/ukadoc-coverage/catalog.toml` にする。台帳の鍵は記号と日本語を 16 進にした綴りで、区切りが曖昧なうえ、長いものは途中で切れている。カタログは同じ 342 個の鍵を持ち、`title = "\\![open,file,ファイル名]"` のように元の綴りが 1 項目 1 行で並ぶ。
- **置き場**: `areka-runtime/src/impact_table_tests.rs`（長くなるなら `impact_table_catalog_tests.rs`）。`include_str!("../../../doc/ukadoc-coverage/catalog.toml")` で読み、`page = "list_sakura_script"` を含む行の `title` を切り出す。戻す字は `\\` と `\"` だけでよい。
- **突き合わせ**: `parse_noted(題)` の最初の命令を `impact_of` に渡し、`None` なら題を示して赤にする。綴りを分ける処理は要らない。`\0もしくは\h`・`\bID番号`・`\w時間` も、最初の命令がそのまま正しい鍵になる。
- **例外は 2 種類**（実行。342 個を本物の `parse_noted` に通し、付録の写しで引いた）:
  - `\![biff(,アカウント名)]` と `\![updatebymyself(,…)]` は、名前に `(` が付く。先に `(,` を `,` に置き換えれば当たる。
  - 「環境変数の記述例」はタグではないので、名指しで除く。地の文として低に当たるので、除かなくても赤にはならない。
- **見つけられること**: 正典の項目に対する行の抜け。段の間違いと、カタログに無い 28 行の抜けは見つけられない。空振りを防ぐため、読めた題の数が 300 以上であることも確かめる。
- **副作用**: カタログを新しい写しに作り直すと、正典に増えたタグの段を決めるまでこのテストが赤になる。段の付け忘れを知らせる点では望ましいが、カタログを更新する spec の仕事が増える。
- **`ukadoc-survey` に置く案は勧めない**: カタログを読む関数（`catalog::read`・`titles_of_page`）は在るが、このクレートは areka のコードを参照しない決まりである。`impact_of` も `parse_noted` も使えず、`doc/impact-tiers.md` の表と比べるための綴りの読み取りを別に書くことになる。

## 最終判定

**GO**。要件 1〜9 のすべてに実装の置き場とテストが在り、依存の向きと設計済みの spec に食い違いは無い。指摘 1 は関数の説明とテスト 1 行の直しで済む。

次にすること:

1. 指摘 1 と小さな指摘 1〜5 を `design.md` に反映する。
2. O4 の突き合わせのテストを足すかを、設計の話し合いで決める。
3. `/kiro-spec-tasks script-impact-tiers` へ進む。
