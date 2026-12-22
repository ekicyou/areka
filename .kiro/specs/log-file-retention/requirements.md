# Requirements Document

## Project Description (Input)
**誰が困っているか**: areka で不具合に遭った利用者と、その知らせを受けて調べる開発者。

**今の状況**: areka のログはどこにも残らない。リリース版は画面なしで起動するので、標準出力へ出した行は捨てられる。起動している間なら MCP の `get_log` で一部を読めるが、areka が終わると消える。不具合が起きた後には、調べる材料が無い。

**何を変えるか**: ふつうに起動するだけで、記憶の置き場の `logs` フォルダに 1 日 1 ファイルのログが残るようにする。溜まり続けないように、指定した日数（指定が無ければ 7 日）より古いログは自動で消す。日数は areka 全体の値として覚え、次の起動でも使う。

## Introduction
この spec は、areka のログをファイルに残し、古いログを消す働きを作る。基にした資料は `brief.md` で、そこの「決まったこと」6 つは開発者が承認済みなので、ここでは決め直さない。

まだ決まっていない点は、推す案で要件を書き、文の末尾に **【仮 n】** と付けた。n は末尾の「要件討議で決めること」の番号に当たる。

この文書で使う語:

- **ログ**: areka が動いている間に出す記録の行。`dist/README.txt` で「記録に残します」と書いている物と同じ。
- **1 件の記録**: areka が 1 回に出すログ。中の文（台本など）に改行があれば、2 行以上になる。
- **ログのファイル**: この spec で作る、1 日分のログが入るファイル。名前は `areka-2026-12-22.log` の形。
- **記憶の置き場**: areka 全体の記憶を置くフォルダ（`profile\areka\`）。zip 版は `areka.exe` の隣、winget 版は `%LOCALAPPDATA%\areka\` の下にある。環境変数 `AREKA_PROFILE_DIR`・`AREKA_USER_ROOT` で変わる。
- **ログのフォルダ**: 記憶の置き場の下の `logs` フォルダ。
- **残す日数**: ログのファイルを何日分残すかの値。名前は `areka.log.keepdays`。
- **消す機会**: 古いログのファイルを探して消す時。起動したときと、日付が変わったとき。
- **今日・日付**: その PC の現地の日付。
- **読み取りだけの起動**: `--option readonly` を付けた起動。

## Boundary Context
- **In scope**:
  - ログをファイルに書くこと、日付でファイルを分けること、古いログのファイルを消すこと。
  - 記憶の置き場が決まる前に出た行と、早く終わる起動（読み取りだけ・`--help`・`--offline-dump`・起動の失敗）の扱い。
  - 残す日数を覚えること、MCP の `set_property`・`get_property` で読み書きすること、値の検査。
  - 設定の窓の「詳しい設定」のページに、残す日数の項目を 1 つ足すこと【仮 1】。
  - 書けない・消せないときの扱いと、同じ記憶の置き場で 2 つの areka が動くときの扱い。
  - 利用者向けの説明、`doc/ssp-mcp/areka-tools.md`・`doc/settings-map.md`・`.kiro/steering/logging.md` の更新、決定論のテスト。
- **Out of scope**:
  - 一時フォルダに書く panic の知らせのファイルと、開発の道具の `impl-watch.log`。
  - 中継（`areka-mcp-bridge`）と、32 ビットの SHIORI を動かす補助のプロセスが自分で出すログ。
  - ログの圧縮、画面でログを読むこと、ログを外へ送ること。
  - `get_log` の答えと、その元になるメモリ上の履歴の決まり。
  - 記憶の置き場の決め方。
  - 設定の窓の行の高さや余白などの寸法（`reactor-compact-settings` が全部の項目をまとめて直す）。
- **Adjacent expectations**:
  - 設定の窓・整数の欄・areka 全体の値を覚える道は、着地済みの `reactor-settings-window` の物を使う。
  - 同じ記憶の置き場で 2 つの areka が動くことを防ぐのは `double-boot-guard` の仕事。この spec は、2 つ動いてもログが壊れないことだけを受け持つ。
  - `popup-menu-redesign` が並行して進み、`dist/README.txt` と `doc/settings-map.md` の別の行を直す。この spec は、ログと残す日数に関わる行だけを直す。
  - `user-manual-book` が 2026-12-24 に `dist/README.txt` の説明を引っ越し始める（要件 9.5・9.6）。

## 実装を始める条件
要件と設計は今進めてよい。実装は、次の 3 本が `main` に着地し、このブランチへ取り込まれてから始める。

| 先に着地する spec | 重なるファイル |
|---|---|
| `freeshell-install` | `crates/areka/src/main.rs`・`crates/areka-session/src/boot_resolve.rs` |
| `window-snap-other-windows` | `crates/areka/src/main.rs` |
| `readme-viewer` | `crates/areka/src/main.rs` |

## 設計で先に測ること
設計の担当は、大きさの上限【仮 4】を確定する前に、既定の設定（info）で 10 分ほど触らずに動かし、ログの量から 1 日分を見積もって `research.md` に書く。測り方は `research.md` の 3.2 にある。

## Requirements

### Requirement 1: ログをファイルに残す
**Objective:** As a 不具合に遭った利用者, I want ふつうに起動するだけでログがファイルに残ること, so that areka が終わった後でも何が起きたかを調べられる

#### Acceptance Criteria
1. When 利用者が areka をふつうに起動したとき, the areka shall ログのフォルダにある今日の日付のログのファイルへ、ログを書き始める。
2. If ログのフォルダが無いとき, the areka shall ログのフォルダを作ってから書く。
3. The areka shall ログのファイルに、標準出力へ出すのと同じ記録を書く（環境変数 `RUST_LOG` の指定に従い、指定が無いか読めなければ info 以上）。
4. When 今日の日付のログのファイルがすでにあるとき, the areka shall 前からある行を残し、その後ろに書き足す。
5. The areka shall ログの 1 件の記録ごとに、日付と時刻・レベル・出どころ・中身を書き、時刻は現地の時刻にする【仮 2】。
6. The areka shall ログのファイルを UTF-8 で書き、文字に色を付ける制御文字を入れない。
7. The areka shall 標準出力へ出す行と、MCP の `get_log` の答えを、今のまま変えない。

### Requirement 2: 起動のはじめの行と、早く終わる起動
**Objective:** As a 起動しない原因を調べる開発者, I want 起動のはじめからのログがファイルに残ること, so that ゴーストが出る前に起きた失敗も調べられる

#### Acceptance Criteria
1. When 記憶の置き場が決まり、読み取りだけの起動でないと分かったとき, the areka shall それまでに出た記録を、欠かさず、出た順にログのファイルへ書く。
2. If 起動するゴーストが見つからない、窓を開けないなどで起動の途中で終わるとき, the areka shall 起動のはじめから失敗を記録した行までを、ログのファイルに残す【仮 3】。
3. While 読み取りだけの起動の間, the areka shall ログのファイルを書かず、ログのフォルダを作らず、古いログのファイルを消さない。
4. When 利用者が `--help` または `--offline-dump` を付けて起動したとき, the areka shall ログのファイルを書かず、ログのフォルダを作らず、古いログのファイルを消さない【仮 3】。
5. When 利用者ごとの置き場を初めて使う起動で、`areka.exe` の隣にある記憶を写すとき, the areka shall ログのフォルダがあることを理由に写しを飛ばさない。

### Requirement 3: 日付でファイルを分ける
**Objective:** As a ログを読む人, I want ログが 1 日 1 ファイルに分かれていること, so that 不具合が起きた日のファイルだけを開けば済む

#### Acceptance Criteria
1. When 1 件の記録を書くとき, the areka shall 書く時の今日の日付のログのファイルへ、前からある行を残して書き足す（動いている間に日付が変わった後も、PC の時計が前の日付へ戻された後も同じ）。
2. The areka shall 1 日分のログを 1 つのファイルに書き、ファイルの大きさに上限を設けない【仮 4】。

### Requirement 4: 古いログを消す
**Objective:** As a areka を毎日動かす利用者, I want 古いログが自動で消えること, so that 手で片付けなくてもディスクを使い続けない

#### Acceptance Criteria
1. When areka が起動したとき, the areka shall 残す日数より古いログのファイルを消す。
2. When areka が動いている間に日付が変わり、その後で最初の記録が出たとき, the areka shall 残す日数より古いログのファイルを消す。
3. The areka shall 今日を 1 日目と数え、残す日数の分の日付のログのファイルを残す（残す日数が 7、今日が 2026-12-22 なら、12-16 から 12-22 までを残し、12-15 以前を消す）【仮 5】。
4. The areka shall 古いかどうかを、ファイルの名前にある日付だけで決める（ファイルの更新日時は使わない）。
5. The areka shall ログのファイルの名前の形に合わない物（ほかの名前のファイル・フォルダ・`areka-2026-13-40.log` のように実在しない日付の物）を消さない。
6. The areka shall 今日より後の日付のログのファイルを消さない。
7. When 古いログのファイルを消したとき, the areka shall 消した数をログに 1 行残す。

### Requirement 5: 残す日数
**Objective:** As a ログを長く、または短く残したい利用者, I want 残す日数を変えて覚えさせられること, so that 調べたい期間とディスクの使う量を自分で選べる

#### Acceptance Criteria
1. While 残す日数を何も覚えていない間, the areka shall 残す日数を 7 とする。
2. When 利用者が MCP の `set_property` で、`app` の層の `areka.log.keepdays` に 1〜9999999999 の整数を書いたとき, the areka shall その値を areka 全体の値として覚え、次の起動でも使い、書けたと答える【仮 5】。
3. If `set_property` の値が 0・負の数・小数・数でない文字・9999999999 を超える数・`+7` や `007` のような余分な字の付いた数・前後に空白のある数のどれかのとき, the areka shall 何も書かず、受け付ける範囲を添えて断る【仮 5】。
4. If `set_property` が `areka.log.keepdays` を `app` のほかの層（層を省いたときの `ghost` を含む）へ書こうとしたとき, the areka shall 何も書かず、`app` の層にだけ書けることを添えて断る。
5. When 利用者が MCP の `get_property` で `areka.log.keepdays` を読んだとき, the areka shall 覚えている値を返し、何も覚えていなければ `7` を返す。
6. When 残す日数が変わったとき, the areka shall その場ではログのファイルを消さず、次の消す機会から新しい日数を使う【仮 6】。
7. If 覚えている値が 1〜9999999999 の整数でないとき, the areka shall 残す日数を 7 とし、読めなかった値をログに残す。
8. If 記憶のファイルそのものを読めず、残す日数を覚えているかどうかが分からないとき, the areka shall その消す機会にはログのファイルを消さず、読めなかったことをログに残す【仮 7】。
9. While 読み取りだけの起動の間, when `set_property` の値と層が 5.2 を満たすとき, the areka shall 何も書かず、ほかの名前と同じ「読み取りだけの起動なので書けない」の答えで断る（値か層が正しくなければ、表示倍率の名前と同じく 5.3・5.4 の答えを先に返す）。

### Requirement 6: 設定の窓の「記録を残す日数」【仮 1】
**Objective:** As a AI のアプリを使わない利用者, I want 設定の窓で残す日数を変えられること, so that MCP をつながなくても日数を選べる

#### Acceptance Criteria
1. The 「詳しい設定」のページ shall 「動く絵の上限」の後に見出し「記録」を置き、その下に「記録を残す日数」の項目を 1 つ出す。
2. The 「記録を残す日数」の項目 shall 題名を左、整数の欄と単位「日」を右に置いた 1 行に収まる内容にし、項目の注は 1 行までにする。
3. The 「詳しい設定」のページ shall 見出し「記録」の下の注（「動く絵の上限」と同じ形）で、日数を減らすと次の起動か日付が変わったときに古いログが消えることを、1 行で伝える。
4. The 「記録を残す日数」の項目 shall 今ある整数の欄の部品を使い、この項目だけの寸法を持たない。
5. When 利用者が 1〜9999999999 の整数を入れて確定したとき, the areka shall `set_property` で書いたときと同じ値として覚える。
6. If 利用者が 1〜9999999999 の整数でない値を入れて確定したとき, the areka shall 値を覚えず、欄を今の残す日数に戻す。
7. When 設定の窓を開いている間に `set_property` で残す日数が変わったとき, the 設定の窓 shall 欄の値を新しい日数にそろえる。
8. While 読み取りだけの起動の間, the 設定の窓 shall 「記録を残す日数」を、ほかの項目と同じく変えられない形で出す。

### Requirement 7: 書けない・消せないときと、落ちたとき
**Objective:** As a areka の利用者, I want ログの失敗で areka が止まらず、落ちたときには直前までのログが残ること, so that ログのために困ることがなく、落ちた原因は調べられる

#### Acceptance Criteria
1. If ログのフォルダを作れない、またはログのファイルを開けない・書けないとき, the areka shall ゴーストを動かし続け、メッセージボックスも台詞も出さない。
2. When ログのファイルに書けない状態になったとき, the areka shall そのことを標準出力と `get_log` の履歴に 1 回だけ残し、同じ失敗が続く間はくり返さない。
3. While ログのファイルに書けない状態の間, the areka shall 間を空けて書き直しを試み、書けるようになったら、その後の記録から書く。
4. If 古いログのファイルの一部を消せないとき, the areka shall ほかの古いログのファイルを消し、消せなかったことをその消す機会につき 1 回だけログに残し、次の消す機会にもう一度消そうとする。
5. When areka が終わるとき（利用者の操作・Windows の終了のどちらでも）, the areka shall 終わるまでに出た記録をすべてログのファイルに残す。
6. If ログを書き始めた後に areka が落ちたとき（panic・不正なメモリアクセス・タスクマネージャーでの強制終了）, the areka shall 落ちる前に出し終えた記録をすべてログのファイルに残す【仮 8】。停電とブルースクリーンは対象にしない。
7. If ログをファイルに書いている最中に panic が起きたとき, the areka shall 今と同じく panic の知らせのファイルを残し、固まらない。
8. While ゴーストが話している、または動いている間, the areka shall ログをファイルに書くことを理由に描画のコマを落とさない（ファイルに書かないときと比べて確かめる）。

### Requirement 8: 同じ置き場で 2 つの areka が動くとき
**Objective:** As a areka を誤って 2 つ起動した利用者, I want どちらのログも壊れずに残ること, so that 2 つ動いていたことも含めて後から調べられる

#### Acceptance Criteria
1. While 同じ記憶の置き場で 2 つの areka が動いている間, the areka shall どちらの行も同じ日付のログのファイルに書き足し、もう一方が書いた行を消さず、1 件の記録の途中にもう一方の記録を混ぜない【仮 9】。ネットワークの共有フォルダにある置き場は対象にしない。
2. The areka shall ログのファイルの 1 件の記録ごとに、それを出した areka のプロセスの番号を書く【仮 9】。
3. If 消そうとした古いログのファイルを、もう一方の areka が先に消していたとき, the areka shall それを失敗として扱わない。

### Requirement 9: 説明と文書
**Objective:** As a areka の利用者と開発者, I want ログの場所・中身・日数の変え方が書いてあること, so that 必要なときに見つけられ、人に渡す前に中身を確かめられる

#### Acceptance Criteria
1. The 利用者向けの説明 shall ログのフォルダの場所（zip 版と、利用者ごとの置き場を使うとき）、1 日 1 ファイルであること、既定で 7 日分を残すこと、残す日数の変え方を書く。
2. The 利用者向けの説明 shall ログに入る物（ゴーストの台詞の全文・選んだ選択肢の文字・この PC のフォルダとファイルの場所・開いた URL）を挙げ、場所の中に Windows のユーザー名が入りうることと、ログを人に渡す前に中身を確かめることを書く【仮 10】。
3. The 利用者向けの説明 shall areka がログを外へ送らないことを書く。
4. The 利用者向けの説明 shall `--option readonly` で書かない物の一覧に、ログのファイルを足す。
5. Where この spec が 2026-12-24 より前に `main` へ着地する場合, the 実装の担当 shall 1〜4 を `dist/README.txt` に書く。
6. Where この spec の着地が 2026-12-24 以後になる場合, the 実装の担当 shall `dist/README.txt` に 1〜4 を書かず、その中身を `user-manual-book` へ渡す。
7. The `doc/ssp-mcp/areka-tools.md` shall `set_property` の節に、`areka.log.keepdays` の値の範囲・書ける層・答えの文を載せる。
8. The `doc/settings-map.md` shall P29「記録を残す日数」の行に、この spec で決めた扱いと今の変え方を載せ、扱いと段ごとの数を合わせる。
9. The `.kiro/steering/logging.md` shall ログの出口にファイルが加わったこと、書く場所、残す日数を載せる。

### Requirement 10: 確かめ方
**Objective:** As a areka の開発者, I want 日付や失敗に関わる動きを、実際に日をまたがずに確かめられること, so that 後の変更で壊れたときにすぐ気付ける

#### Acceptance Criteria
1. The 決定論のテスト shall 次の判断を、日付・日数・ファイルの一覧を値で渡して確かめる: 残すファイルと消すファイルの分かれ目、名前の形に合わない物を残すこと、日付が変わったときの書き先、残す日数の値の検査。
2. The 決定論のテスト shall 次の動きを確かめる: 置き場が決まる前の記録が出た順に入ること、読み取りだけの起動でファイルもフォルダも作らないこと、書けない・消せないときに知らせが 1 回だけ出ること、2 つの書き手の行が混ざらないこと。
3. The テスト shall ファイルをワークツリーの `target` の下だけに作り、利用者の記憶の置き場に触れない。

## ログに載る中身（2026-12-22 にコードを読んで確かめた）

既定の info で次が出る。areka を起動して確かめてはいない。

| 出る物 | 出している所 |
|---|---|
| 再生する台本の全文（ゴーストの台詞と、MCP の `sakurascript` で送った台本） | `crates/areka-kanade/src/schedule/script_log.rs` の `emit` |
| 選んだ選択肢・アンカーの文字と ID | `crates/areka-kanade/src/schedule/steady.rs`・`anchor.rs`・`crates/areka-input/src/balloon.rs` |
| SHIORI が areka に頼んで残すログの文（中身は SHIORI しだい） | `crates/areka-shiori-client/src/host_sink.rs` の `log_to_tracing` |
| ゴースト・バルーン・記憶のフォルダの場所 | `crates/areka-session/src/boot_config.rs`・`crates/areka-user-data/src/establish.rs` |
| 窓へ落としたファイルの場所（先頭の 1 つ）と、入れた書庫の場所 | `crates/areka/src/file_drop.rs`・`crates/areka/src/install/procedure.rs` |
| 開いた URL・ファイル・フォルダと、取得・更新の URL | `crates/areka-session/src/readme/opener.rs`・`crates/areka/src/install/fetch_url.rs`・`crates/areka-update/src/lib.rs` |

info では出ない物: SHIORI へ送るイベントの引数（trace でだけ出る。`crates/areka-kanade/src/actor.rs`）と、起動のときに SHIORI へ聞く `username` の値（結果の種類だけが出る。`crates/areka-kanade/src/schedule/boot.rs`）。ただし、ゴーストが台詞に利用者の名前を入れて返せば、台本の全文の中に出る。

## 要件討議で決めること

| 番号 | 決めること | 推す案（要件に書いた仮の決め） | 当たる要件 |
|---|---|---|---|
| 1 | 設定の窓に「記録を残す日数」を足すか | 足す。`doc/settings-map.md` も値と一緒に足すことを推していて、今ある整数の欄で足りる。足さないなら要件 6 を外し、変え方は `set_property` だけになる | 6・9.1・9.8 |
| 2 | ログの時刻を現地の時刻にするか | 現地の時刻にする。ファイルの名前の日付が現地の日付なので、今の標準出力と同じ協定世界時だと、日本では朝 9 時まで行の日付とファイルの名前の日付が食い違う | 1.5 |
| 3 | 早く終わる起動のうち、どれをファイルに残すか | 起動の失敗は残す。`--help` と `--offline-dump` は、記憶の置き場を決めずに終わる起動なので残さない | 2.2・2.4 |
| 4 | 1 日のファイルの大きさに上限を置くか | 置かない。記録済みの 15 分の走り 2 本からの見積もりは 1 日 12〜26 MB（`research.md` 3 章）。触らずに動かしたときの量は、設計の前に測る。1 日 100 MB を超えたら、上限と超えたときの扱いを決め直す。`RUST_LOG` で細かいログを出したときも上限は無い | 3.2・設計で先に測ること |
| 5 | 日数の数え方と範囲 | 今日を含めて数え、1〜9999999999 の整数だけを受ける。0 と「消さない」は作らない。上の限りは今ある整数の欄に合わせた | 4.3・5.2・5.3 |
| 6 | 日数を変えたとき、いつから効くか | 次の消す機会から。日数を打ち間違えても、次の消す機会までに直せばログは消えない | 5.6 |
| 7 | 記憶のファイルを読めず、日数が分からないときに消すか | その回は消さない。7 日とみなすと、長く残すように決めた人のログを消してしまう。値が壊れているだけのときは、brief の決めどおり 7 日とする | 5.8 |
| 8 | どの落ち方まで、直前の行を残すか | panic に加えて、不正なメモリアクセスと強制終了でも残す。panic の受け手が動かない落ち方こそ、ほかに材料が無い。行を溜めてから書く作りは選べなくなる | 7.6・7.8 |
| 9 | 2 つの areka のログをどう分けるか | 同じファイルに書き足し、行のプロセスの番号で見分ける。ファイルを分けると 1 日 1 ファイルでなくなる | 8.1・8.2 |
| 10 | 台詞の全文と PC の中の場所が入ることをどう扱うか | そのまま残し、説明に書く。「標準出力と同じ量を書く」という決めに合い、台詞は不具合を調べるのに要る | 9.2 |
