# 設計の検証: mcp-shiori-query

- 日付: 2026-12-23
- 対象: `design.md`（コミット `1d07eb0`）と `requirements.md`。コードは同じ作業木で読んだ
- 方法: コードと文書を読んだ。`actor.rs` は写しに変更を入れて `rustfmt` にかけ、行数を測った。**コンパイルもテストも走らせていない**（Linux の環境で、Windows 向けの確かめができない）

## まとめ

`raise_event` の道を途中から使い、応答の事実だけを `ShioriProbe` の置き場で渡す形は、今のコードに合う。置き場の順序と共有、`actor.rs` の行数、`raise_event` のテストを書き換えないことは、コードを読んだ範囲で設計のとおりだった。直す点は 3 つ在るが、どれも数行か文書の追記で済み、段の分け方と公開する型は変わらない。

**判定: GO**（重要な指摘の 1〜3 を、タスクを作る前に `design.md` へ反映する）

## 重要な指摘

### 🔴 指摘 1: SHIORI/2.x の相手へ `event: "OnTranslate"` を送ると、組が黙って消える

- **問題**: 設計は「`TRANSLATE` の要求に組は来ない」と書くが、来る。`shiori2::route` は、GET で ID が `OnTranslate` なら、頼み手を見ずに `TRANSLATE` を選ぶ。`query_shiori` も `raise_event` も、この名前を断らない。kanade も、外から頼まれた `OnTranslate` を想定している（応答を再び翻訳しない規則が在る）。
- **影響**: 組が要求に載らず、エージェントには `headers=0` の答えだけが返る。「対応していないゴースト」と見分けられない。要件 2.1・2.5 は、この名前を例外にしていない。
- **直し方**: `shiori2::build_request` の `TRANSLATE` の道でも、`Sender` の行の後に `extra` を書く。areka が自分で送る `OnTranslate` は `extra` が空なので、今のバイト列は変わらない。線の層のテスト 1 に `TRANSLATE` の行を足す。
- **要件**: 2.1・2.5・7.2
- **根拠**: `design.md` の「HeaderCodec」。`crates/areka-shiori-client/src/shiori2.rs` の 102 行（`route`）・137〜141 行。`crates/areka-kanade/src/schedule/translate.rs` の 208 行

### 🔴 指摘 2: 「値は記録に載せない」が、エラー応答で破れる

- **問題**: 設計は「エージェントが渡した値とゴーストが返した値は、記録に載せない」と書く。しかし橋の `call` は、`is_error` が真のとき、答えの本文を全部 `debug!` の欄 `text` に書く。`query_shiori` のエラー応答の本文には、データのヘッダの行が入る（要件 4.4）。
- **影響**: `NG:status=500 headers=1; …` のとき、ゴーストの返した値がログに残る。値は長さで切らない（要件 4.2）ので、長い値もそのまま載る。今までの `NG:` は理由だけで、返ったデータを含むのはこのツールが初めてである。
- **直し方**: 次のどちらかに決める。推すのは ⑴。
  - ⑴ `bridge.rs` の `text` を本文の 1 行目だけにする。1 行の `NG:` の記録は変わらない。変えるファイルの一覧に `bridge.rs` を足し、エラー応答の値が記録に出ないことを確かめるテストを足す。
  - ⑵ 設計の約束のほうを、「エラー応答の本文は DEBUG に残る」と書き直す。
- あわせて、`shiori_request` の TRACE が Reference の値を今も書いていること（`actor.rs` の 740 行）を、約束の例外として書く。
- **要件**: 4.2・4.4（記録の約束は設計が足したもの）
- **根拠**: `design.md` の「Error Handling」の最後の文。`crates/areka-mcp/src/tools/bridge.rs` の `call`（`text` を作る `match` と「MCP: ツールに答えた」の `debug!`）

### 🔴 指摘 3: `shiori-capability-notify` への引き渡しが、受け取る側に書かれておらず、手順も足りない

- **問題**: 2 つ在る。
  - この spec が先に着地したとき、設計は「同じ 3 行と印を、同 spec が表を作るときに入れる」とする。しかし同 spec の設計（266 行）は「前方一致の仕組みは作らない。要る spec が足す」と書いていて、受け取る約束が無い。
  - この spec が後のとき、3 行と印を足すだけでは同 spec のテストが赤になる。同 spec は、ソースから集めた `eq_ignore_ascii_case("…")` の名前と、表の応答の名前が**等しい**ことを確かめる（300 行）。頭の行は `has_prefix` で読むので、集めた名前に入らない。
- **影響**: どちらの順でも、後に実装する人がテストの赤を見てから決めることになる。
- **直し方**: 「ほかの spec との順」に次の 2 つを足す。
  - 応答の名前が等しいことを見るテストは、頭だけで比べる行を除いて比べる。除いた行は `PASS_THRU_PREFIXES` と等しいことを確かめる。`extra_headers()` を表と比べるテストは、印の在る行だけ頭で比べる。
  - この spec が先に着地するときは、この spec の完了の手順で、同 spec の `design.md` へ 3 行・印・上の比べ方を申し送る。担当と時点をタスクの 7（文書と台帳）に書く。
- **要件**: Boundary Context の Adjacent expectations（`shiori-capability-notify`）・K9
- **根拠**: `design.md` の「ほかの spec との順」。`.kiro/specs/shiori-capability-notify/design.md` の 266・299・300 行

## 良い点

1. **再生の規則が 1 か所のまま**: `Input::SstpNotify`・`on_notify`・`on_notify_reply` をそのまま通るので、中断・翻訳・選択肢の取り下げが `raise_event` と食い違わない。エラーかどうかも `map_get_reply` の結果から取るので、`shiori-error-level-keep-value` とどちらが先でも合う。
2. **忘れやすい所をコンパイルとテストで捕まえる**: `dispatch` の `_ => None` をやめて全種類を並べる。置き場のつなぎ忘れは、本番と同じ起動のテスト（20 番）で赤になる。

## 確かめた主張

| 主張 | 結果 | 根拠 |
|---|---|---|
| 置き場の順序 | 正しい | 回り役は `handle_call` の中で事実を書き、その後で返事を送る（`real.rs` の 488・507 行）。kanade は返事を同期で待つ（`actor.rs` の 885 行） |
| 後に `OnTranslate` やほかの要求が続いても混ざらない | 正しい | 書くのは `EventId::PassThru` の GET だけ。翻訳は `EventId::Translate` で、別の種類になる |
| 本番で同じ置き場を使う | 正しい | `areka-ghost/src/runtime.rs` の 747 行で作り、790 行で写しを kanade へ渡す。ゴーストごとに 1 つで、別のゴーストとは混ざらない |
| テストで置き場がつながらない場合 | 設計のとおり | `spawn_kanade` と `spawn_kanade_with_stop_sink` は別の空の置き場を作る（`actor.rs` の 116 行）。答えは `Unreadable` と `warn!` になる |
| 補助のプロセスが自分で落ちたとき | 正しい | 往復は `Ipc` などの失敗になり、事実は `None`、答えは `Failed`。接続の失敗の後は置き場に書かれないが、返事のたびに取り出すので古い事実は残らない |
| `raise_event` のテストを書き換えない | 正しい見込み | `KanadeMsg`・`EventId` の全種類を網羅で分けるテストと、`SstpAsk` を値で組むテストは無い。`actor.rs`・`sstp.rs` の本文を読むテストも無い |
| `actor.rs` が 972 行になる | 正しい | 写しで測って 972 行。25 行を 1 行にし、5・2・1 行を足す |
| `carried_reply` の判定が `map_get_reply` と同じ | 正しい | 200・204・404・503 は `Ok`、400・500・`ErrorLevel` 付きは `Err`。番号は別の欄に残る |
| 既定の `get_carrying` | 条件つきで正しい | 200 でない成功（404 など）は 200 か 204 に見え、見出しは空になる。本番では `EmptyShiori` だけが使い、いつも 204 なので困らない。`ShioriConnection` の上書き忘れは `real_resource_mark_tests.rs` に足す行で赤になる |
| 依存の向き・見える範囲 | 1 点を除き正しい | 下の一覧の 3 |
| `balloon-markers`・`sakura-time-critical`・`makoto-dll-host` との並び | 正しい | `show` は `None`。`accepts` は変わらない。`makoto-dll-host` が捨てるのは `Tick`・`Mouse`・`ChoiceTimeoutDue` だけで、`SstpQuery` は捨てられない |

要件の全部の項目に設計の部品が対応している。テストが無いか、足りない項目は下の一覧の 6〜8 に書いた。

## 小さな誤りと直す点

1. 「組は控え（`NotifyStage`）に二重に残さない」: `ask` の側からは消えるが、`NotifyStage.source`・`State::reply_source`（`translate.rs` の `note_last_round_trip`）・`TranslateWait.source` には `EventId` の写しとして残る。R4 を退けた理由の「`SourceEvent` にも写しが残る」は、組そのものには R8 でも当てはまる。害は無いので、文だけを直す。
2. `is_sendable` の説明が 2 通り在る。コードの説明は「行を切る字が無いこと」、下の箇条書きは「`new` と同じ検査をもう一度行う」。前者に揃えるなら、空のイベント名も断ることを書く（今の `validate_notify` は断る）。
3. `real.rs` から再び公開する物が頭の文字列だけになっている。`PassThru::new`（要件 3.2）と `carry_call` は `has_prefix` も使うので、これも公開する一覧に入れる。
4. テスト 8 の「檻」の確かめ: `PassThru` の欄は公開しないので、行を切る字の在る値は `pass_thru.rs` の子のテストでしか組めない。檻の確かめも `pass_thru_tests.rs` に置き、`round_trip_request`（`pub(crate)`）を呼ぶと書く。
5. `actor_query_tests.rs` を `actor_sstp.rs` の子に置くと、`actor.rs` の中の `mod raise_reply_tests`（非公開）の `Rig`・`boot_to_steady` を使えない。`actor.rs` の宣言を `pub(crate) mod` にする（行は増えない）か、道具を自前で持つかを書く。先例に挙げた `actor_other_ghost_tests.rs` は、`spawn_shiori_actor` の返す置き場を捨てて `spawn_kanade_with_stop_sink` を使うので、置き場をつなぐ先例にはならない。
6. 要件 4.10 のテスト 19 は、時間切れの文だけを見る。「取り消さず、後から返った台本は再生する」の確かめが無い。返信端を落としてから SHIORI に台本を返させるテストを足す（先例は `actor_sstp_tests.rs` の `dropped_reply_receiver_still_plays_and_keeps_running`）。
7. 要件 6.2 のテストが Testing Strategy に無い。今の `help_tests.rs` が `OWN_TABLE` の全部の行を確かめるので、それで足りると書く。
8. ファイルの一覧は `real_carry_tests.rs` が「既定の手」を確かめると書くが、Testing Strategy の 9 に無い。値あり → 200、値なし → 204、`Status` → その番号、`Abi`・`Parse` → `Err` の 4 つを足す。
9. 「30 ある今の実装」: 数えると 31（本番 2・道具とテスト 29）。
10. 「783 行で kanade へ渡している」: 783 行は `spawn_kanade_translating` の呼び出しの始まりで、置き場を渡すのは 790 行。
11. 「ほかの GET が使う呼び出しの道も変えない」: `get_with_headers` の中身を `exchange_get` へ移すので、振る舞いは変わらないが、コードは変わる。
12. `probe.rs` の冒頭の説明「4 つの置き場」を 5 つに直すことを、変えるファイルの欄に書く。`request_origin_tests.rs` の `only_host_complete_carries_extra_headers` は、書き換えないので、名前だけが実物と合わなくなる。
13. 台帳: 要求側と応答側の 2 行の `note` は「読まずに捨てる」「1 行も出ない」と書いている。実装の後は、`query_shiori` への応答では DEBUG に名前が出るので、この文も直す。

## 次にすること

1. 設計の話し合いで、指摘 1〜3 と小さな直しを `design.md` に反映する。指摘 2 は ⑴ と ⑵ のどちらにするかを決める。
2. 設計の「未決 1〜5」を確定する。未決 1（`ShioriProbe` の置き場）は、この検証では反対する理由が見つからなかった。
3. `/kiro-spec-tasks mcp-shiori-query` へ進む。

---

# 実装前の再検証（2026-12-27）

- 対象: `main` の `30f9eab82` のコードと、同じ時点の `design.md`・`tasks.md`・`requirements.md`
- 方法: 設計のコミット `6c708d6db` からの差分と、設計が名指す所を読んだ。コンパイルもテストも走らせていない

## まとめ

**判定: GO**（下のずれ 1〜3 を `design.md` と `tasks.md` に反映してから実装する）。設計が名指すファイル・型・関数は、今も在って同じ形である。段の分け方・公開する型・要件は変わらない。

## 直すずれ

### 🔴 ずれ 1: ツールを足すと赤になるテストが 2 つ増えた

- **問題**: 設計とタスク 5.4 は、直すテストに `tools_own_tests.rs` と `tools_own_socket_tests.rs` だけを挙げている。設計の後に着地した次の 2 つも、ツールの一覧を固定する。
  - `crates/areka-mcp/src/help_snapshot_tests.rs`（`msix-app-identity`）: help の全文の控えを 2 つ持ち、独自のツールの行も含む。
  - `crates/areka-mcp/src/tools/tools_impact_doc_tests.rs`（`script-impact-tiers`）: `doc/impact-tiers.md` の道具の表と `all_specs()` を比べる。
- **影響**: 5.4 の完了の形を満たせない。
- **直し方**: 5.4 で、控えの 2 か所に `query_shiori` の行を足し、`doc/impact-tiers.md` の道具の表に「台本による｜`query_shiori`｜すべて」、「出どころの呼び名」の表に `mcp:query_shiori` を足す。呼び名は送り手の名前から作られるので、コードは要らない。6.1 で `areka-tools.md` の ⑹ の手順の表にも、この 2 つのファイルを足す。
- **要件**: 1.1・6.2・6.3
- **ほかの spec**: 同じウェーブの `msix-single-application` も help の設定例を変えるので、同じ控えの別の行を直す見込みである。後に着地する側が、取り込んだ後にテストを走らせて合わせる。

### 🔴 ずれ 2: 台帳の `owner` を本 spec にすると、完了した spec が未対応の行の担当に残る

- **問題**: タスク 1.1 は `X-SSTP-PassThru-*` の 2 行の `owner` を書くとする。一方で要件 6.6 は、この 2 行を `absent` のままにする。2 行を対応済みにするのは `sstp-receive` である。
- **影響**: 本 spec が完了すると、残りの仕事の担当が分からなくなる。
- **直し方（推奨）**: `owner` は空のままにし、`note` に「SSTP の受信は `sstp-receive` が作る」と書く。`roadmap-draft.md` には触らない。同じファイルを直す `balloon-break-position` とも重ならなくなる。
- **要件**: 6.6（文は変わらない）

### 🔴 ずれ 3: `shiori-error-level-keep-value` の設計ができ、テストの分け方を求めている

- **問題**: 同 spec は、200 で `ErrorLevel` が在る応答のうち、値の在る物だけを成功に変える。設計のテスト 5 は、値の有無を分けていない。
- **影響**: 後に着地する側が、どちらの期待を変えるのかをテストから読み取れない。
- **直し方**: テスト 5 とタスク 2.3 で、200＋`ErrorLevel` を値ありと値なしに分ける。今はどちらもエラーになる。`exchange_get` が `parse_for` を通ることも設計に書く。
- **要件**: 4.3・4.4

## 古くなった記述

| 所 | 今の記述 | 直した後 |
|---|---|---|
| 設計・タスク 3.2 の `actor.rs` の行数 | 988 → 972、「988 行より少なく」 | 978 → 約 962、「978 行より少なく」 |
| 設計のほかの行数 | `msg.rs` 740・`schedule/sstp.rs` 333・`tools/mod.rs` 261・`mcp/mod.rs` 203・`events.rs` 1,000 | 742・356・265・209・810 |
| 設計の `runtime.rs` の行番号 | 747・790 | 785・828 |
| 設計の `ShioriBackend` の実装の数 | 31 | 33（既定の実装が在るので直さない） |
| 同時に実装しない相手 | `script-impact-tiers` を含む | 着地したので外し、`click-wait-tag` と `shiori-error-level-keep-value` を足す |

## 設計のままでよい所

- **パラレルの台本**（`parallel-visual-script`）: 先頭が `\![parallel]` の台本は、今のトークを中断せず、翻訳にも出さない。`query_shiori` は `on_notify_reply` を `raise_event` と分け合うので、要件 5.1 のとおり同じ動きになる。`areka-tools.md` の節に、この場合は中断しないと 1 行書く（6.1）。
- **再公開の見張り**（`crate-tangle-owners`）: 設計は、頭の文字列を持ち主から直接引く形に直っている。
- **`shiori-capability-notify`**: まだ実装されていない。タスク 6.3 の「未実装なら」の道を進む。
- **検体**: `emo2.nar` は 2026-12-24 に差し替わったが、`scripts\main.lua` は今も無い。起動するかはタスク 1.1 で確かめる。
- **同じウェーブの 5 本**: 本体のソースで重なる物は見つからなかった。`doc/compat-architecture.md` は `composite-shell`・`text-typesetting`・`balloon-break-position` も、台帳の `shiori.toml` は `balloon-break-position` も直すが、直す行が違う。
