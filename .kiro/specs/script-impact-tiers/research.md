# ギャップ分析: script-impact-tiers

> 2026-12-23・ブランチの先端 `3feb006` のコードを読んで書いた。選択肢と材料を並べるだけで、決定はしない。
> 次の印で、確かめ方を分ける。
> - **実行**: この環境（Linux）で、リポジトリの外に置いた小さなプログラムから本物のクレートを呼んで確かめた。
> - **読み**: コードを読んで確かめた。
> - **未確認**: Windows でしか組み立て・テストできないので、確かめていない。

## 1. 要約

- 実装済みの中・高は 10 行（開く系 6・インストール 1・更新 3）で、受け口は 3 つだけ。配送は、出どころと送り手を全部の受け口へ渡している（`begin_talk`）。開く系は受けて捨て、残りの 2 つは受ける口を持たないだけなので、運び方を足す必要は無い。
- `\![set,property]` で「次の起動まで覚える名前」は、**今は 0 個**。鍵の表のファイルの行 23 本は、すべて名前での書き込みを断る（実行）。要件の付録がこの行を「受け手がある中」としている点は、実装の事実と合わない。
- 記録は「渡した」より「受け付けて実行へ回した」の意味で要件に書かれている。配送の 1 か所で出す形は、引数の誤りで断ったタグ（要件 4.6）と開く系の二重の記録（要件 4.5）を自力で避けられない。共通の関数を 3 つの受け口から呼ぶ形が、要件とのずれがいちばん小さい。
- 内部の運び名は、今は 6 つとも `\![…]` で書ける（実行）。`\j` と `\v` は、正しい綴りと `\![…]` が読んだ後に同じ命令になるので、**見分けられるのは台本を読む段（`decode.rs`）だけ**。
- 規模は M、危険は低〜中。新しい依存は要らない。段の表は `areka-runtime` か `areka-session` に置ける。

## 2. 今あるもの

### 2.1 台本がタグの実行に届くまで

1. `areka-kanade` が `StartTalk { script, origin, meta }` を作る。
2. 配送係 `Dispatcher::play` が、受け口を 1 つずつ複製し、最初の合図より前に `begin_talk(talk_id, origin, &meta)` を呼ぶ（`crates/areka-ghost/src/dispatcher.rs:436-451`）。
3. 台本のスレッドが読んで（`parse`）組み立て（`compile`）、時刻が来た合図を全部の受け口へ同じ順に配る（`crates/areka-sakura/src/drive.rs:287-292, 367-371`）。strict の台本では `StrictTap` が全部の受け口を包む（同 `:356-366`）。
4. 受け口は名前と第 1 引数で自分の分を選ぶ。受け口の並びは `runtime_sinks` の 17 本（`crates/areka-session/src/runtime_boot.rs:67-125`）と、`areka-ghost` が足す 4 本（`crates/areka-ghost/src/runtime.rs:796-805`）。

`begin_talk` の既定は何もしない（`crates/areka-ghost/src/sink.rs:43`）。`Clone` を持つ受け口は一括の実装に乗るので上書きできない（同 `:52-59`）。上書きするには `Clone` を外し、`BootCueSink` を自分で実装する。先例は `ReadmeCueSink`・`NoUserBreakCueSink`・`ScriptRaiseCueSink`。

### 2.2 実装済みの中・高の行と、実行が起きる所

受け手の表 `CANONICAL_ROWS`（`crates/areka-runtime/src/consumer_ledger.rs:351-432`）の行のうち、付録で中・高のもの。

| 行 | 段 | 受け口 | 実行へ回す点 | 出どころ・送り手 | 今の記録 |
|---|---|---|---|---|---|
| `open` の `file`・`browser`・`explorer`・`editor`・`mailer`、`\j` | 高 | `ReadmeCueSink` | 送る: `readme_cue.rs:155-168` → 取り出す: `readme.rs:327` → 別スレッドで OS へ: `opener.rs:120-129` | `begin_talk` に届くが、`_origin` は捨て、`meta` は `runner` だけ控える（`readme_cue.rs:81-83`） | 開いた: `info` `open_external`（`opener.rs:120`・`status`）。解決できない・OS が断った: `error` `open_external_failed`（同 `:95, 130`）。受け付けない: `warn` `open_external_rejected`（`readme_cue.rs:148`）。入口で捨てた: `error` `open_external_dropped`（`opener.rs:239`） |
| `execute,install` | 中 | `InstallCueSink`（`areka`） | `install_cue.rs:148` で席の列へ送る → 窓口が `path` は `submit`、`url` は取得の列へ（`install/desk.rs:151-161`） | `Clone` の受け口なので届いていない。2.1 の形に変えれば届く | 受け口の `info` は `readonly_refused` だけで、`get_log` に残さない所に指定されている（下の 2.5）。後ろの段: `install_order_queued`（`install/mod.rs:105`）・`install_fetch_begin`（`install/fetch_url.rs:299`）。どちらも出どころとゴーストの名前は無い |
| `updatebymyself`・`update`・`updateother` | 中 | `UpdateCueSink`（`areka`） | `update_cue.rs:107` で席の列へ送る → `update/desk.rs:378-381` | 同上 | 受けた後: `info` `update_order_started`（`update/desk.rs:471`・`origin="script"` までで、MCP かどうかは分からない）。受け付けない: `warn` `update_cue_refused` |
| `set,property`（覚える名前） | 中 | `ScriptPropSetCueSink`（`areka-ghost`） | `prop_set_script_sink.rs:85` で列へ積む → `prop_write_queue.rs:61` | 同上 | 2.4 のとおり、当たる名前が無い |

ほかの行は、内部の運び名を除いてすべて付録の「低」。

`opener.rs` は台本だけの道ではない。メニューの「説明書」（`submit`）、説明書の窓のリンク（`readme.rs:277-299`）、台本の `\![open,readme]`（低・`readme.rs:322-326`）も同じ `execute` を通る。段と出どころの欄は「無いこともある」形で運ばないと、台本を通らない操作（範囲外）や低のタグにまで段が付く。

### 2.3 送り手の見分け

`ScriptOrigin`（`crates/areka-talk/src/origin.rs:119-199`）と `TalkMeta.sender`（`crates/areka-talk/src/meta.rs:63-71`）の組で、要件 4.2 の 5 種類は区別できる（読み）。

| 呼び名 | `origin` | `sender` |
|---|---|---|
| ゴースト自身 | `GHOST` | `Runner` |
| MCP の `sakurascript` | `MCP_SEND` | `Tool("sakurascript")` |
| MCP の `raise_event` | `MCP_NOTIFY` | `Tool("raise_event")` |
| 別のゴースト | `RAISE` | `Ghost(名)`（`schedule/other_ghost.rs:60-74`） |
| 台本が起こしたイベントへの応答 | `RAISE` | `Runner` |

要件に無い組が 2 つある。

- **`HOST_POST`**（SHIORI が自分から送った台本）: `origin` は `MCP_SEND` と同じ値で、`sender` は `Runner`（`schedule/sstp.rs:69-75`）。`origin` だけで見分けると、MCP と取り違える。
- **`PROPERTY`**（`\![get,property]` の返しへの応答）: `internal,property`・`Runner`。

選択肢の `script:` は、元の台本の `origin` と `sender` を両方写す（`schedule/talk_origin.rs:46-57`）ので、要件 4.3 は読むだけで満たせる。元が分からないときは、外部扱いの「ゴースト自身」になる。

### 2.4 `\![set,property]` が覚える値へ届くか

届かない。

- 台本の書き込みは `Kvs::set`（`Writer::ByName`）を通る（`prop_write_queue.rs:102-105`・`crates/areka-sylphya/src/kvs.rs:63-65`）。
- 鍵の表 `KEY_TABLE` の、ファイルに住む行は `file(…)` で作られ、必ず `Refused(FixedWriterOnly)` になる（`crates/areka-sylphya/src/keytable.rs:86-100, 137-159`）。
- 名前で書けるのは「自由な鍵」の行だけで、住み場所はメモリー（同 `:120, 166`）。アプリを終えると消える。
- **実行**で、ファイルの行は 23 本、そのうち名前で書けるものは 0 本だった。`areka.scaling.shell`・`areka.boot.count`・`areka.last.ghost` は断られ、`my.var`・`areka.foo` はメモリーに書ける。
- MCP の `set_property` が覚える値を書けるのは、台本とは別の道だから（範囲外）。

同じウェーブの `zorder-property` が足す `currentghost.seriko.zorder` は、名前で書ける初めての速い鍵だが、「保存する物は無い」と決めている（同 design.md 522 行）。着地しても、覚える名前は 0 個のまま。

### 2.5 `get_log` の振り分け

- 規則は `log_history.rs:124-141` の `RULES`。`areka_session::readme` は `status`、`areka::install`・`areka::update` は `update` に入る。
- **`areka::install::install_cue` の `info` は残さない**（`UNKEPT_TARGETS`・同 `:145`）。`InstallCueSink` の中で `info!` を普通に書くと、`get_log` に出ない。テスト `log_history_tests.rs:137` がこれを固定している。
- `areka_runtime` の `info` も、当たる規則が無いので残らない。
- 取り決めの 2 つの出所でない行は、名の欄が種別の既定（`STAT`・`[SYSTEM]`）になり、ゴーストの名前は本文に入る（`log_history.rs:217-229, 246`）。`get_log` の `ghost_name` の絞り込みには当たらない。今の `open_external` も同じ。

### 2.6 `check_script`

- 判断は `diagnose`（`check_script_judge.rs:20-115`）、本文は `render`（`crates/areka-mcp/src/tools/check_script.rs:98-116`）。診断 1 件が JSON の 1 行で、欄は `kind`・`start`・`end`・`text`・`message`。
- 位置の数え方 `CharCursor` は、前から順に読めば 1 度で済む。段の行を別の走査で作るなら、もう 1 つ作ればよい。
- 段の対象には、`\!` でない未実装のタグ（`\6`・`\7`・`\m[…]`）もある。これらは `Instruction::Raw` で来る。`Raw` の中身は `\名前[引数]` の組み直しなので名前は取れるが、**閉じていない `[` の残りも `Raw` で来る**。`ReadNote::Unclosed` の付いた `Raw` は、タグとして読んではいけない。
- 段を引く鍵は「名前＋第 1 引数」だけでは足りない。`createnar`・`createupdatedata` は第 2 引数の有無、`set,property` は第 2 引数の名前で段が変わる。
- 受け手は名前と第 1 引数を大文字小文字を区別して比べる。制限の表 `command_row` は区別しない（`script_restriction.rs:102-110`）。要件 2.7 に合わせるなら、制限の表ではなく `ConsumerLedger::consumer_of` の比べ方に揃える。

### 2.7 内部の運び名は今、通るか

通る。**実行**の結果は次のとおり。

| 台本 | 読んだ結果 |
|---|---|
| `\![areka.prop.set,areka.boot.count,0]` | `GenericCommand { name: "areka.prop.set", … }` |
| `\![\f,bold,1]`・`\![\C]`・`\![\p]` | `GenericCommand { name: "\\f" }` ほか。正しい綴り `\f[…]`・`\C`・`\p[2]` は、`Font`・`Append`・`SpeakerScope` という別の命令 |
| `\![\j,http://example.com/]`・`\!["\j",…]` | `GenericCommand { name: "\\j", … }`。**`\j[http://example.com/]` と全く同じ** |
| `\![\v]` | `GenericCommand { name: "\\v" }`。**`\v` と全く同じ** |
| `\![ areka.prop.set,a,b]`（空白つき） | 名前に空白が残り、受け手に当たらない。今も無害 |

- 角括弧の中の `\` は、`\]` のときだけ特別に扱われ、ほかは文字のまま残る（`crates/areka-parsers/src/sakura/lexer.rs:405`）。`\!` の第 1 引数はそのまま名前になる（`decode.rs:466-471`）。
- よって、`model.rs:105`（「`\!` のコマンド名とは衝突しない」）と `model.rs:110`（「台本から `\![…]` では書けない綴りにする」）の説明は、どちらも事実と違う。`CANONICAL_ROWS` には 6 つとも行があり、`check_script` も strict も「拾われる」と答える。
- 引用符で囲めばどの字も名前にできるので、「書けない綴り」に改名して防ぐ方法は無い。

**書いている所は見つからない**。`crates/`・`doc/`・`dist/`・`tools/`・`vendors/` の生のファイルと、`vendors/sample_ghost/*.nar` 10 本の中身（1 ファイル 5 MB まで）を探して 0 件。完了した spec の文書が例として触れるだけ。

**`areka.prop.set` を送る本番のコードも無い**。起動の回数は `crates/areka-ghost/src/runtime.rs:556-562` が `persist_put` で直に書き、消滅の回数は読むだけ（同 `:541`）。台本から書けなくすると、`PropSetCueSink`（`runtime.rs:796`）は誰からも合図が来なくなる。テスト 3 本（`write_failure_sites_tests.rs`・`readonly_run_tests.rs`・`readonly_sites_tests.rs`）は、この受け口を直に呼んでいる。

### 2.8 文書の表とコードの表を突き合わせる先例

| 先例 | 文書の側 | テスト | 特徴 |
|---|---|---|---|
| ログの振り分け | `log-convention.md` の `<!-- log-rules:begin/end -->` | `crates/areka-session/src/log_history_convention_tests.rs:229-300` | 実行時にファイルを読み、両方向の差と同じ行の重なりを調べ、違う行を表示する。要件 2.5 にいちばん近い |
| 診断の種類と行 | `areka-tools.md` の `diagnostic-kinds`・`diagnostic-rows` | `crates/areka/src/runtime_tests/strict_judges_tests.rs:40, 75-93` | `include_str!` で埋め込み、行の台本を実際に再生する |
| `set_property` の答え | 同 `set-property-answers` | `crates/areka/src/mcp/set_property_tests.rs:25-46` | 「場合」の欄で行を引く |

どれも「印の対の間の表を読む」形。付録のように 1 つの欄へ多くのタグを並べた表は機械で読みにくいので、`doc/` の表は 1 タグ 1 行にするのが素直。

受け手の表の全部の鍵は `ledger_keys`（`consumer_ledger_test_support.rs`・`test-support` の下で公開）で取れる。要件 2.4 のテストは、これと段の表を突き合わせれば書ける。

### 2.9 付録の抜けの有無

網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml` の 342 項目を、名前と第 1 引数で付録と突き合わせた（実行・語が付録のどこかに在るかを見るだけの緩い比べ方）。タグの抜けは 0 件。段の正しさと、同じ語が別の族にだけ在る場合は、この比べ方では分からない。

## 3. 要件と資産の対応

印: **済**＝今の物で足りる・**欠**＝作る・**制約**＝今の作りが縛る・**要決定**＝要件か設計で決める。

| 要件 | 使える物 | 差 |
|---|---|---|
| 1.1–1.6 | なし | 欠: 段の型と、段を決める純粋な関数 |
| 2.1–2.3, 2.6 | `script_restriction.rs` の表の形 | 欠: 表。鍵は第 2 引数まで要る（2.6） |
| 2.4 | `ledger_keys` | 欠: テスト。運び名を除く条件は、要件 6.5 と同じ関数を使える |
| 2.5 | 2.8 の先例 | 欠: 文書とテスト |
| 2.7 | `ConsumerLedger::consumer_of` | 制約: 大文字小文字を区別する |
| 3.1–3.3 | 受け口の自己選別 | 済: 記録を足すだけなら動きは変わらない |
| 3.4 | `RESTRICTIONS` | 済: いま止めが働く行は `enter,nouserbreakmode`（低）だけで、当たる中・高は無い。未実装の行には注記で足りる |
| 4.1, 4.2 | `begin_talk` | 欠: 記録の関数・出どころの呼び名・2 つの受け口の `Clone` をやめる変更。要決定: 2.3 の 2 つの組 |
| 4.3 | `of_shown` | 済 |
| 4.4 | `RULES` | 制約: `UNKEPT_TARGETS`（2.5） |
| 4.5, 4.7 | `opener::execute` | 欠: 欄の追加。要決定: 5 章の 3 |
| 4.6 | 各受け口の断りの枝 | 済: 断りの後ろに記録を置けば満たす |
| 4.9 | なし | 要決定: 今の記録と食い違う（5 章の 2） |
| 5.1–5.7 | `diagnose`・`render`・`CharCursor` | 欠: 段の行の型と走査 |
| 5.8, 7.1–7.6 | `areka-tools.md`・`log-convention.md`・`COMPAT_ARCHITECTURE.md` §8 | 欠: 文書。`areka-tools.md:73` の「欄は無い」、`check_script.rs:85` の「影響の段の欄は持たない」、`model.rs:105, 110` を直す |
| 6.1–6.5 | `decode_passthrough_bang` | 欠: 落とす分かれ道と印 |
| 6.6 | `runtime.rs:556-562` | 済: 運び名を通らないので影響しない |
| 8.1–8.5 | `log-capture-kit`・`FakeOs`・受け口のテストの道具 | 欠: テスト。未確認: 実行は Windows |

## 4. 選択肢

### 4.1 影響の記録をどこで出すか

**前提の違い**: 配送の 1 か所で分かるのは「配った」まで。受け口で分かるのは「受け付けて回した」。`opener::execute` で分かるのは「OS へ渡した」。要件 4.6 は「受け付けられなければ残さない」、4.7 は「渡した後で失敗しても取り消さない」と書くので、求めているのは真ん中の意味になる。

| | A. 配送の列に記録だけの受け口を 1 つ足す | B. 受け口ごとに自分で書く | C. 共通の関数を 1 つ作り、受け口が呼ぶ |
|---|---|---|---|
| 触る所 | `runtime_boot.rs`（17 → 18 本）と新しい受け口 1 つ | `opener.rs`・`readme_cue.rs`・`install_cue.rs`・`update_cue.rs` | B と同じ＋共通の関数 1 つ |
| 出どころ | `begin_talk` で 1 回受ければ全部のタグに使える | 受け口ごとに控える | 同左 |
| 断られたタグ（4.6） | ✗ 引数を自分でもう一度判定しないと、断られたのに記録が残る | ○ | ○ |
| 開く系の二重（4.5） | ✗ 開く系だけ除く特例が要る。除けば「1 か所」ではなくなる | ○ | ○ |
| 送れなかった・読み取りだけで断った | ✗ 分からない | ○ | ○ |
| 記録の形の統一 | ○ | ✗ ばらつきやすい | ○ |
| 新しい受け手の付け忘れ | ○ 自動で拾う | ✗ | △ テストで見つける（下） |
| 起動ごとの負担 | 全部の合図が 1 本多く通る | なし | なし |

補足:

- `check-script-arg-checks` が先に着地すると、`parse_update_command`・`script_request`・`classify` が `areka-runtime` の `*_args.rs` に移る（同 design.md 345-390 行）。A でもこれらを呼べば 4.6 は満たせるが、同じ引数を受け口と 2 回判定する。
- 配送係の `play` や `StrictTap` で出す案は採りにくい。`play` は台本の始まりなので、中断で届かなかったタグまで記録する。`StrictTap` は strict の台本にしか無い。
- C の付け忘れは、見本の表 `samples()` の行のうち段が中・高のものを実際の受け口へ配り、記録がちょうど 1 件残るかを回すテストで見つけられる。要件 8.2 のテストがそのまま使える。
- 開発中の `parallel-visual-script` は、パラレルの流れへ専用の受け口の並びを渡す案を持つ（`sakura-time-critical` design.md 229 行の引用）。A では新しい並びにも記録の受け口を足す必要がある。C では受け口が並びに入る限り付いてくる。

**見立て**: C が要件とのずれがいちばん小さい。開く系は今の `open_external` に欄を足し、インストールと更新は受け口の `send` が成功した所で共通の関数を呼ぶ。

### 4.2 段の表の置き場

今の通常の依存だけで見る（`Cargo.toml` を変えない）。

| 置き場 | 引ける使い手 | 良い点 | 弱い点 |
|---|---|---|---|
| `areka-runtime`（`script_restriction.rs` の隣） | `areka-runtime`・`areka-session`・`areka` | 受け手の表・見本の表と同じクレートなので、要件 2.4 のテストが隣に置ける。`areka-sakura`・`areka-sylphya` も引ける | `lib.rs`（787 行）に宣言を足す。同じ所を `check-script-arg-checks` も触る |
| `areka-session` | `areka-session`・`areka` | 開く処理・`log_history` と同じクレート | `areka-runtime` の受け口からは引けない。受け手の表のテストは `test-support` 越しになる |
| `areka-sakura` | 上の全部と `areka-ghost` | いちばん下で、strict の語彙（`strict.rs`）と並ぶ | `areka-session` の通常の依存に無い（テスト用にだけ在る）。`opener.rs` から直に引くには `Cargo.toml` を変える。`areka-sylphya` を引けない |
| `areka-talk` | 全部 | 出どころの型の隣 | 依存は `dola` だけで `tracing` も無い。タグの名前を知らない層に表を置くことになる |

brief は、`areka-runtime` の `lib.rs` が `windows` クレートを使うことを避ける理由にしていた。今の `lib.rs` に `windows::` の記述は無いので、この理由は消えている（読み）。

**見立て**: `areka-runtime`。`set,property` の記録を `areka-ghost` で出す必要が無い（2.4）ので、それより下に置く理由も無い。

### 4.3 内部の運び名をどこで落とすか

組み立て（`compile.rs:299`）や受け手の表では、`\j` と `\![\j]` を見分けられない（2.7）。落とす所は `decode_passthrough_bang` に決まる。残る選択は、落とした印の残し方。

| | a. `Raw` にして `ReadNote` を 1 つ足す | b. 専用の命令 `Instruction` を 1 つ足す | c. 受け手に当たらない別の名前に書き換える |
|---|---|---|---|
| 再生の警告 | 今の `raw_ignored`（先頭 64 字を載せる・`compile.rs:445-453`）がそのまま 1 件出る | 腕を足して新しい警告を書く | 組み立てでは出ない。別に要る |
| `unknown_command` | `read_note_point`（`strict.rs:224-231`）で新しい印を `CommandUnhandled` に写せば、strict と `check_script` の両方に出る | `compile.rs` と `check_script_judge.rs` の両方に腕を足す | 受け手の表に無いので自動で出る |
| 触る所 | `model.rs`・`decode.rs`・`strict.rs` | 左の 2 つ＋`compile.rs`・`check_script_judge.rs`（`match` が漏れを止める） | `decode.rs` |
| 先例 | 知らないタグ・閉じない括弧 | `CharCodeDropped`（出せない文字の番号） | なし |
| 気になる点 | 警告の文が「知らないタグ」になる | `range-choice-tag`・`balloon-inline-image` も命令を足すので、同じ `match` を触る | 書き換えた名前が記録に出て、元の綴りが分からなくなる |

共通の注意: 今の「知らない `\!`」は合図として配られるので、それだけの台本でも前の台詞を消す（`ClearAll`・`compile.rs:495-499`）。a・b では合図が出ず、`\![areka.prop.set,…]` だけの台本は何も消さずに終わる。要件 6.2 の「その命令だけを飛ばす」には合うが、「知らない命令と同じに扱う」（仮定 Q6）とはこの点だけ違う。

対象の決め方（名前が `\` か `areka.` で始まる）は、要件 2.4 のテストも使うので、関数か定数として `areka-parsers` から公開すると 1 か所で済む。

### 4.4 落とした後の `PropSetCueSink`

- **残す**: 受け口・受け手の表の行・テストを変えない。`check-script-arg-checks` の「内部用の 6 つ」の分け方とも合う。ただし、本番では呼ばれないコードが残る。
- **消す**: 受け口（`prop_sink.rs` 277 行）・行・見本・3 本のテストの書き換えが要る。`check-script-arg-checks` のテストの数（鍵 59・内部用 6）も変わるので、先に着地した方に合わせる。

### 4.5 記録の出所（`get_log` の種別）

| 案 | 種別 | 変える所 |
|---|---|---|
| 開く系は今のまま、インストールと更新は `target: "areka::install"`・`"areka::update"` を明示する | `status`・`update` | `RULES` も文書の表も変えない |
| 共通の関数が自分の出所を持ち、`RULES` に 1 行足す | 開く系と同じ `status` にそろえられる | `log_history.rs`・`log-convention.md`（要件 7.4）・`log_history_tests.rs` |

「演技を超えたこと」を 1 つの種別で見たいなら後の案、機能の後の経過（取得・更新）と並べて見たいなら前の案になる。どちらも `RULES` の最初の一致で決まる。

### 4.6 `check_script` の段の行

- 欄の名前で見分ける: `{"impact":"high","start":…,"end":…,"text":…}`。`kind` を持たないので診断と混ざらない。
- `kind` に新しい値を使う: 今の読み手が診断として数えてしまい、要件 5.2・5.3 の意図に反する。
- 走査は、`diagnose` の中で一緒に作るか、別の関数にするか。`check-script-arg-checks`・`range-choice-tag` が `diagnose` を書き換えるので、別の関数（読みの列 → 段の行の列）にすると重なりが `render` の引数と呼び出しだけになる。

## 5. 要件のうち、そのままでは合わないもの

1. **付録の `\![set,property,名前,値]`（中・太字）と要件 8.2**: 当たる名前が 0 個なので（2.4）、「実装済みの中のタグが実行に届き、記録が 1 件残る」テストは書けない。あわせて、**覚えるが断られる名前**（`\![set,property,areka.boot.count,0]`）の段が決まっていない。要件 1.2（善し悪しで段を変えない）と 5.6（効かなくても段を返す）をそのまま読むと「中」になるが、再生では必ず断られる。
   - 案 ア: 今は全部を低とし、「覚える値を名前で書けるようにする spec が、その名前だけ中にする」と注記する。鍵の表に「ファイルに住み、名前で書ける行」が無いことを 1 本のテストで固定すれば、増えたときに赤になる。
   - 案 イ: 段を `rule_of(KEY_TABLE, 名前)` の住み場所から決める。断られる名前も `check_script` では中になる。太字は外す。
2. **要件 4.9 と 4.5**: 今の `open_external` は、解いた行き先とタグの綴りを全部載せる（`opener.rs:109-128`）。`mailto:a@b?subject=…&body=本文` の本文も、`https://利用者:パスワード@…` の認証の値も残る。4.9 を守るには今の記録の欄を削る必要があり、`open-external-tags` の約束を変える。4.9 の対象を「開く系の今の欄を除く」とするか、`mailto:` の `?` より後ろと URL の認証の部分を伏せるかを決める必要がある。インストールの URL も同じ。
3. **要件 4.7 と 4.5**: 開く系は、受け口が受け付けた後、別のスレッドで行き先を解けないと、`info` を出さず `error` だけを残す（`opener.rs:92-107`）。「渡した」を受け口の送り出しと読むと、4.7 は影響の記録が 1 件残ることを求める。「OS へ渡した」と読むと、今のままで合う。後の読みなら、失敗の記録にも段と出どころを足すかを決める。
4. **要件 4.2**: `HOST_POST`（SHIORI が送った台本）と `PROPERTY`（`\![get,property]` の返しへの応答）の呼び名が無い（2.3）。「ゴースト自身」に含めるか、分けるか。
5. **読み取りだけの走り**: 要件に記述が無い。`install,url` は受け口が `info` で断り（`install_cue.rs:137-145`）、`install,path` は受け口を通った後で窓口が断る（`install/mod.rs:91-94`）。受け口で記録すると、`path` だけ影響の記録が残る。4.7 の「渡した後の失敗」と見れば合うが、`url` と揃わない。
6. **要件 6.6 の「消滅の回数」**: areka 自身が書く道は今は無く、読むだけ。守る対象は起動の回数だけになる。文の誤りではないが、テストは起動の回数だけで足りる。
7. **運び名の数「6 つ」（用語・8.4）**: 設計済みの `sakura-time-critical`（`\t`）と `balloon-inline-image`（`\_b`）、`backlog-canon-store`（`VOICE_TAG_CARRIER`）が足す。要件 6.5 の決まりは全部に掛かるが、数を書いたテストは着地の順で変わる。

## 6. 設計済みの spec との重なり

| spec | 重なる所 | 食い違い | 扱いの材料 |
|---|---|---|---|
| `check-script-arg-checks` | `check_script_judge.rs`・`strict.rs`・`areka-tools.md`・`areka-runtime/lib.rs`・`install_cue.rs`・`update_cue.rs`・`readme_cue.rs` | 意味の食い違いは無い。`command_points` は拾われない組で引数を診ないので、運び名は `unknown_command` 1 件だけになる。受け手の表の鍵 59 個を分けるテストに「内部用 6 つ」の定数があり、`PropSetCueSink` を消すと数が変わる | 重なりがいちばん広い。先に着地していれば、その形の上に載せる |
| `range-choice-tag` | `decode.rs`・`compile.rs`・`strict.rs`・`check_script_judge.rs`・`areka-tools.md` | 無い。`\__q` は低で、検出点 `Empty` を足すだけ | 4.3 の b を選ぶと同じ `match` を触る |
| `font-size-keywords` | `areka-tools.md` の 12 行目・`check_script_judge_tests.rs`・`strict_judges_tests.rs` | 無い。`check_script_judge.rs` の本番は変えない | 別の行 |
| `sakura-time-critical` | `decode.rs`・`model.rs`・`consumer_ledger.rs` | 無い。`\t` は `decode_bare` が運び名へ写すので、`\![…]` の道だけを塞ぐ 4.3 の案は `\t` を壊さない | `model.rs` に足す説明の文を、要件 7.6 に合わせて後で直す |
| `balloon-inline-image` | 上と同じ＋`check_script_judge.rs` | 無い。運び名 `\_b` の鍵は `areka-runtime` の受け手の表に入る。命令は専用なので `\![\_b]` と見分けられる | 後から着地する側が段の表（低）と受け手の表の両方を確かめる |
| `zorder-property` | `prop_write_queue.rs`・`keytable.rs`・`areka-tools.md` | 無い。足す名前は保存しない（低） | 5 章の 1 の案 ア・イ のどちらでも合う |
| `master-folder-resolve` | `opener.rs` の `runner_of` | 無い。本 spec が触るのは `OpenContext`・`execute`・`submit_for_talk` | 同じファイルの別の関数 |
| `tasktray-ghost-icon`（参考） | `consumer_ledger.rs`・`runtime_boot.rs` の受け口の数 | 4.1 の A を選ぶと、受け口の数のテスト（`runtime_boot_tests.rs:141-148`）を取り合う | C なら重ならない |

`mcp-shiori-query` は `design.md` がまだ無いので見ていない。

## 7. 規模と危険

| 部分 | 規模 | 危険 | 理由 |
|---|---|---|---|
| 段の表・判定・文書との突き合わせ | S〜M | 低 | 先例が 2 つあり、純粋な関数だけ。全タグを 1 行ずつ書く量がある |
| 影響の記録（4.1 の C） | S〜M | 中 | 受け口 2 つの形を変え、開く系では型 3 つに欄を通す。テストの直しが広い |
| `check_script` の段の行 | S | 低 | 別の関数と `render` の引数。設計済みの 3 本と同じファイル |
| 運び名を落とす | S | 低〜中 | 1 か所だが、全部の台本が通る道 |
| 文書 | S | 低 | — |
| **全体** | **M**（brief の 10〜14 タスクのまま） | **低〜中** | 新しい依存・窓・OS の呼び出しは無い |

## 8. 設計へ渡すもの

### 推す組み合わせ

4.1 の C ＋ 4.2 の `areka-runtime` ＋ 4.3 の a か b。段の表・記録の関数・段の行の走査は新しいファイルに置き、今ある受け口には控えと呼び出しだけを足す（新設と拡張を混ぜる形）。

### 決めること

1. 影響の記録を出す所（4.1）と、「渡した」の意味（5 章の 3）。
2. `\![set,property]` の段（5 章の 1 の案 ア・イ）。
3. 開く系の今の欄と要件 4.9 の折り合い（5 章の 2）。
4. 出どころの呼び名。`HOST_POST`・`PROPERTY` を含む（5 章の 4）。
5. 読み取りだけの走りで影響の記録を残すか（5 章の 5）。
6. 段の表の置き場（4.2）と、鍵の形（第 2 引数の有無・名前まで見る行の表し方、`\!` でないタグの引き方）。
7. 運び名を落とした印の残し方（4.3）と、`PropSetCueSink` を残すか（4.4）。
8. 記録の出所と種別（4.5）、欄の名前。
9. `check_script` の段の行の欄（4.6）。
10. `doc/` の表のファイル名と、1 タグ 1 行の書式。

要件の話し合いの前に片付けたもの（2026-12-23）: 5 章の 4（呼び名は要件 4.2 に書いた）・6・7（要件の文を直した）。5 章の 1・2・3・5 は要件の話し合いの議題にした。

### 調べ残し（Research Needed）

- **R1（Windows）**: 2 つの受け口から `Clone` を外して、`seat_cues.rs` と受け口のテストが通るか。
- **R2（Windows）**: `open_external` に欄を足したとき、今の記録の欄を固定しているテスト（`opener_execute_tests.rs` ほか）のうち、直すものはどれか。
- **R3**: 正典の全項目が段の表に在ることを、網羅台帳から機械で確かめるか。台帳は TOML なので、読むなら `crates/ukadoc-survey` の側に置く方が依存を増やさずに済む見込み。
- **R4**: 着地の順が決まった時点での、`check-script-arg-checks` との受け手の表の数・`areka-tools.md` の行の数。
- **R5**: `parallel-visual-script` の受け口の並びに、開く系・インストール・更新の受け口が入るか。入るなら、`begin_talk` が同じ出どころで呼ばれるか。

## 9. 要件の話し合いの結果（2026-12-23）

- 5 章の 1: 案 ア（`\![set,property]` は全部を低。前提をテストで固定する）。5 章の 2: 今の記録を伏せない。5 章の 3: 「渡す」は OS へ渡すこと。渡す前の失敗には、今の失敗の記録に段と出どころを足す。5 章の 5: 残さない。
- 範囲に MCP の道具（要件 9）を足した。`set_property` の成功は `crates/areka/src/mcp/set_property.rs` の答えを作る所（`answer`・`alias_answer`）に集まる。残る名前かどうかは `rule_of(KEY_TABLE, 名前).home == Some(Home::File)` で引ける見込み（設計で確かめる）。エイリアスの成功には今も `info` の `mcp_set_property_alias_written` が在るので、1 回に 2 件残さない形を選ぶ。
- 同意の窓は `script-consent-window` に分けた。

## 10. 設計の調べと決定（2026-12-23）

- **調べの種類**: 今の作りへの追加なので light（つなぎ目・重なり・危険だけを見る）。外の部品は足さない。
- **使ったスキル**: `kiro-spec-design`（手順と見直しの関門）・`japanese-writing`（文の決まり）。

### 新しく分かったこと

- **`set_property` の答えの側は、書けたことを落とす場合がある**（読み）。待つ側が居なくなった組は覗かずに捨て（`mcp/mod.rs` の `poll_later`）、宛先のゴーストが替わっていれば結果を読む前に断り（`set_property.rs` の `peek_with`）、`mcp::close` は置き場ごと落とす。9 章の「答えを作る所（`answer`・`alias_answer`）に集まる」は、記録を置く所としては足りない。書きの列の仕事の中へ変えた。列のスレッドは `CarriedLog` で記録の受け手を運ぶので、履歴にもテストの捕捉にも届く。
- **`mcp_set_property_alias_written` は `get_log` に残らない**（読み）。出所は `areka::mcp::set_property` で、`RULES` の `areka` は完全一致なので当たらない。読むのは `set_property_alias_tests.rs` の 1 本だけ。
- **残る名前の判定**: `rule_of(KEY_TABLE, 名前).home == Some(Home::File)` で引ける（読み）。
- **第 2 引数の値で段が変わる行がもう 1 つ在る**: `\![execute,dropdefault,url]`（中）と `file`（低）。2.6 の「有無」だけでは足りない。
- **`createnar`・`createupdatedata` の出力先**は第 2 引数で、省略できる。ghost/master からの相対パスか絶対パスを書ける（ukadoc の 2 項目を引いた）。
- **表の試作**（実行）: 付録を写した 257 行（高 41・中 16・低 200）で、全行の見本が自分の段だけに当たり、受け手の表の `\!` の行（運び名を除く）が全部載った。`\6`・`\7`・`\m[…]`・`\_!`・`\_?` などは全部 `Raw`＋`UnknownTag` で届くので、`\` と `[` の間の綴りで引ける。
- **R2 の答え**（読み）: `open_external` の記録のテストは欄を名前で引くので、欄を足しても赤にならない見込み。直すのは、型の欄が増えたことによる組み立ての所だけ。
- **読み取りだけの走り**（読み）: 更新の断りは窓口の `update/mod.rs:188` で、受け口は知らない。`UpdateCueSink` にも `InstallCueSink` と同じ旗が要る。開く系は読み取りだけでも開く。

### まとめ直し（synthesis）

- **一般化**: 「`\!` のタグ・`\!` でないタグ・変数」を 1 つの行の形 `TagForm` で持つ。運び名の `GenericCommand` は頭の `\` を取って `Tag` で引くので、後から足す運び名も表の行だけで済む。
- **作るか借りるか**: 表・記録とも、今の形（`script_restriction.rs` の表・文書の印の表の突き合わせ・`log_history` の規則）を写す。借りる外の部品は無い。制限の表 `RESTRICTIONS` へ段の欄を足す形は、行が 5 本だけで比べ方も違う（大小を区別しない）ので採らない。
- **単純にしたこと**: 道具の段の表はコードに持たない（段で動きが変わる道具が無く、`set_property` の残る名前は鍵の表が決める）。`SenderType` の生の値を記録に足さない。残る名前の一覧を持たない。検出点を増やさない。

### 8 章の「決めること」への答え

| # | 答え | design.md |
|---|---|---|
| 1 | 3 つの受け口が共通の関数を呼ぶ。開く系は `opener::execute` | D1 |
| 2・3・5 | 9 章のとおり | — |
| 4 | `ghost`・`mcp:名`・`other_ghost:名`・`event_reply` | script_impact |
| 6 | `areka-runtime`・`TagForm`（第 2 引数の条件つき） | D2・D3 |
| 7 | `Raw`＋`ReadNote::ReservedCommand`（4.3 の a）・`PropSetCueSink` は残す | D4・D7 |
| 8 | 新しい宛先 `areka::impact`（`status`） | D5 |
| 9 | 欄 `impact`・`start`・`end`・`text`。`diagnose` と別の関数 | check_script の段の行 |
| 10 | `doc/impact-tiers.md`・1 タグ 1 行 | 文書 |

### 調べ残しの行き先

- R1・R2: 最初のタスクで測る（design.md の W1・W2）。
- R3: 網羅台帳との突き合わせは作らない（design.md の O4）。
- R4: 着地の順の表に書いた。
- R5: `parallel-visual-script` の設計が、専用の受け口の並びでも `begin_talk` を同じ出どころで呼ぶことを確かめる。呼ばなければ `by="unknown"` の記録になるので、気付ける。

### 見直しの関門

- 1 回目: 要件の番号 62 個はすべて対応表に在る。直した所は 3 つ（例の位置の数え違い・依存の向きに `areka-ghost` が無い・通しのテストだけは窓口まで届くこと）。
- 2 回目: 残った問題なし。要件の側の食い違いは見つからなかった。
