# 設計の検証: mcp-set-property

- 検証日: 2026-11-28
- 入力: `spec.json`（language=ja・phase=design-generated）・`requirements.md`（承認済み）・`design.md`・`research.md`・steering（`product.md`・`tech.md`・`structure.md`・`logging.md`）
- コードで裏を取った所: `crates/areka-mcp/src/check.rs`・`tools/mod.rs`・`handler.rs`、`crates/areka/src/mcp/mod.rs`・`get_property.rs`・`resolve.rs`・`dump_surface.rs`、`crates/areka/src/roots/edit.rs`、`crates/areka-actor/src/spawn.rs`、`crates/areka-sylphya/src/kvs.rs`・`reader.rs`・`keytable.rs`・`actor.rs`・`guardian.rs`・`store/write.rs`、`doc/ssp-mcp/areka-tools.md`

## 要約

設計は、今の部品（`OWN_TABLE` の 1 行・`resolved!`・`later`・`close`）に乗っていて、書いてよいかの判断を sylphya の `Kvs::set` だけに残す境界を守っている。コードで確かめた主な主張はどれも合っていた: `check.rs` は `enum` を見ない、10 本と `check_script` の定義に `enum` は無い、`Kvs` は複製でき別のスレッドへ渡せる、`WriteOutcome::Refused` は理由を持たない、`rule_of(KEY_TABLE, 名前)` は番人の `plan_write` と同じ表を同じ関数で引く、文書の行番号。残る課題は、書きの列の作りが本体の前例から外れている所、その書きの列の結果を待つ試験の作り、断りの理由の引き直しと要件 3.4 の文の食い違いの 3 つで、どれも設計の作りを変えずに直せる。

## 重大な課題

### 課題 1: 書きの列が本体の前例（`roots/edit.rs` の `queue_change_log`）に沿っておらず、書きの列のスレッドで出た記録が呼んだ側の受け手に届かない

- **何が問題か**: 本体には、同じ形の部品がすでにある。`crates/areka/src/roots/edit.rs` の `queue_change_log` で、無ければ起こす 1 本の長生きのスレッドが仕事を渡した順に行い、1 件ごとに `catch_unwind` で囲み、送れなかったら起こし直す。これは仕事ごとに `areka_actor::CarriedLog::here()` を積み、スレッドの中で `enter()` する。`CarriedLog` の説明にも「仕事ごとに積んだ側の受け手が違う使い回しのスレッドが使う」とある。設計の WriteQueue は `dump_surface` の `work_elsewhere` だけを前例に挙げていて、`CarriedLog` に触れていない。
- **何が困るか**: `Kvs::set` は呼んだスレッドの上で `reader.ask` を通るので、番人が止まっていたときの sylphya の warn（`sylphya guardian stopped; no answer`）は書きの列のスレッドで出る。試験の捕捉（`capture_logs`・`log_history` の窓）は今のスレッドしか拾わないので、要件 3.5 の「理由を含む記録は sylphya が 1 件残す」と「MCP の側では重ねない」を試験で数えられない。本番は全体の既定へ行くので答えは変わらないが、決定論の試験の網羅と、記録を先に残す決まりの確かめが欠ける。
- **直し方**: 仕事の型を `(CarriedLog, Box<dyn FnOnce() + Send>)` にして（または `push` の中で `CarriedLog::here()` を包んで）、スレッドの体が 1 件ごとに `enter()` する。前例として `queue_change_log` を挙げ、起こし直しと panic の記録の形をそろえる。置き場は前例の `static` でなく World の NonSend のまま（試験ごとに分かれるので、こちらがよい）。試験 3 の「番人を止めてから書く」に、sylphya の warn がちょうど 1 件・`[mcp]` の記録が 0 件を足す。
- **要件**: 3.5・3.7・8.3（steering `logging.md`）
- **設計の箇所**: Components and Interfaces「WriteQueue」・Testing Strategy「Integration Tests（本体）」3

### 課題 2: 書きの列の結果を待つ試験に、決まった待ち合わせの点が無い

- **何が問題か**: 試験 5 は「放すと 2 件とも `OK:written…`」「答えは放した後の最初の覗きで届く」と書くが、塞いでいた仕事を放した後、書きの列のスレッドが 2 件の書きを終えるのは別のスレッドの進み次第である。そのまま `drain` を 1 回呼ぶと、結果がまだ届いていない走りがある。試験 3（書けた・断った・書けなかった）と試験 4（読み返し）も、本物の実行系の結果を書きの列のスレッドから待つが、待ち方を書いていない。
- **何が困るか**: 待ち方が試験ごとの思い付き（眠りを入れる、回数の決まらない繰り返し）になると、揺れる試験になる。決定論の試験は必達の決まりで、要件 5.2 の「最初の機会に答える」は、待ち合わせの点が無いと確かめられない。
- **直し方**: 調べたい仕事の後に、同じ `push` で合図の仕事を 1 件積み、試験はその合図を上限つきで受けてから `drain` を 1 回呼ぶ、という形を設計に書く。列は届いた順なので、合図が届いた時点で前の書きは終わっている。こうすると「放した後の最初の覗きで答える」をそのまま確かめられる。試験 3・4 も同じ合図の形を使う。
- **要件**: 5.2・5.5・8.3・8.4・8.5
- **設計の箇所**: Testing Strategy「Integration Tests（本体）」3・4・5

### 課題 3: 理由が引けない断りの答えが要件 3.4 の文に無く、`property-query-channels` の着地の順で出るかどうかが変わる

- **何が問題か**: 今の表では、番人の `plan_write` も設計の `refusal_of` も同じ `rule_of(KEY_TABLE, 名前)` を引くので、断ったときの理由は必ず引ける。`property-query-channels` が「読めない名前（`a..b`・閉じない括弧）は書く前に断る」を `rule_of` の外（`plan_write` の前の確かめなど）に置き、今の `Refusal` の変種を使い回すと、`rule_of` は自由な鍵の行（書ける）を返すので、設計は理由なしの文 `NG:this property cannot be written by name` で答える。誤った理由は出ないので、着地の順によらず答えは正しい側に倒れる。ただ、要件 3.4 は「理由（3 つのどれか）を含む」と書いていて、理由なしの答えを許していない。変種を足す形なら、写しの `match` がコンパイルで止まる（Revalidation Triggers どおり）。
- **何が困るか**: 理由なしの行を残すと要件と食い違い、消すと向こうの着地の後に写しの中で行き場が無くなる。どちらにするかで答えの表（`areka-tools.md` ⑻）・試験 1 の行の数・要件 3.4 の文が変わる。
- **直し方**: 討議で次のどちらかに決める。(a) 要件 3.4 に「断ったと分かった後に公開の鍵の表を引き直しても理由が出ないときは、理由を添えない `NG:` の 1 行で答える」を足し、⑻ の表の行として固定する（設計の今の案）。(b) `property-query-channels` のセッションに、読めない名前の断りを `rule_of` の答えか新しい `Refusal` の変種で表すよう頼み、引き直しと番人の判断が食い違わない形にそろえる（本 spec は sylphya を直さない）。(a) は本 spec の中で閉じ、(b) は理由の説明が並びの順によらず正確になる。
- **要件**: 3.2・3.4・3.9・8.3
- **設計の箇所**: AnswerMapping の表の「理由が引けない」行（OPEN QUESTION 1）・Risks の最後の項・Revalidation Triggers

## 設計のよい所

1. **判断の持ち場と着地の順への強さ**: `areka-mcp` は sylphya を知らず、層は `areka-mcp` の側の `Layer` で持ち、sylphya の型を知るのは本体の `set_property.rs` だけである。名前の判断は MCP の側に持たず、`WriteOutcome`・`WriteFailed`・`Refusal` の網羅の `match` で変種の増減がコンパイルで分かる。本番の道の試験は、隣の spec の改めの前後で分かれ方が変わらない `surface.num`・`areka.boot.count` だけを使い、期待の理由を `rule_of` から導いて表の中身を試験に写さない。どちらの spec が先に着地しても壊れない作りになっている。
2. **UI スレッドで待たない作りが今の口とそろっている**: `Kvs::set` は UI スレッドで呼ばず、結果は `mpsc` で受けて `later` の覗く関数で 1 回だけ答える。これで終了の途中は `close` が `McpLater` を外し、ほかのツールと同じ "shutting down" になる（要件 5.4）。join をしない理由（UI スレッドで最大約 1 秒待つことになる）も書いてある。宛先の替わりの確かめは `dump_surface` と同じ `ActiveGhost` の等しさで、同じゴーストの再読み込みは、書きの要求が再読み込みより先に積まれているので「書いた後に消えた」と同じ順になり、要件 4.6 と食い違わない。

## 最終の判定

- **判定: GO**
- **理由**: 今の作りや依存の向きとの食い違いは無く、要件 1〜8 はどれも部品と試験に割り当てられている。3 つの課題は、書きの列の作りを前例にそろえることと、試験の待ち合わせの書き足しと、要件 3.4 の 1 文の決めで、設計の作りは変わらない。
- **次の手順**: 設計の討議（`/kiro-design-discussion mcp-set-property`）で課題 1〜3 と設計の OPEN QUESTION 1〜3 を議題にし、決めを `design.md`（と課題 3 で (a) を選ぶなら `requirements.md` の 3.4）へ入れてから、`/kiro-spec-tasks mcp-set-property` へ進む。
