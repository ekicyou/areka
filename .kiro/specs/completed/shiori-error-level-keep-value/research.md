# ギャップ分析: shiori-error-level-keep-value

- 日付: 2026-12-23（main `02bfd151` のコードと文書を読んだ。ビルドもテストも SSP も動かしていない）
- 対象: `requirements.md`（承認前）
- 分析の方法: 既存コードの読み取り、ukadoc・SSP ヘルプ・里々の文書の確認、`main` に在るほかの spec との突き合わせ
- パスの略記: `client/`＝`crates/areka-shiori-client/src/`、`kanade/`＝`crates/areka-kanade/src/`、`session/`＝`crates/areka-session/src/`

## 1. 要約

- 直す所は `client/client.rs` の判定 1 か所と、記録 1 行である。kanade から先は、`ErrorLevel` の無い応答と同じ道を通るので、変えなくてよい。
- brief の条件（「400・500」か「`ErrorLevel` が在って `Value` が無い」）をそのまま書くと、意図しない変化が 2 つ出る。403・501 などの失敗の応答の `Value` を再生し始めることと、204 に `Value` と `ErrorLevel` が在る応答の記録が消えることである（3 章）。後者は要件 4.3 が防いでいる。前者は要件 1.3（仮 4）が今のまま認めている。
- 値を使う範囲は「204 を除く 200 番台」に絞る案を推す。正典は「200番台が成功、ほかはなにかしらの失敗（エラー）を示す。」と書く。
- 記録は、GET だけが通り ID も分かる `parse_for`（`client/client.rs`）に置く案を推す。`ValueReply` で kanade へ運ぶ案は、直す所が 7 か所あり、`ghost-communicate` と同じ行に触る。
- 規模は S、危険は低い。残る不明点は、SSP が同じ応答の台詞を再生するかの 1 点で、Windows で測る（8 章）。

## 2. 今のコード

### 2.1 GET の応答が通る道

| 段 | 場所 | すること |
|---|---|---|
| 読み | `client/shiori3.rs` の `read_header_fields` | `Value`・`ErrorLevel`・`ErrorDescription`・`SecurityLevel` を読む。3.0 と SHIORI4 が使う。2.x は `client/shiori2.rs` が `error_level: None` にする |
| 記録つきの読み | `client/client.rs:332` の `parse_for` | 要求（ID を含む）を受け取り、文字コードを控える。**GET だけが呼ぶ** |
| 判定 | `client/client.rs:462` の `map_get_result` | 400・500・`ErrorLevel` ありをエラーにし、204 は値なし、ほかは値を返す。ID を知らない純粋な関数 |
| レベルを添える | `client/client.rs:477` の `map_get_reply`（公開） | `SecurityLevel` を添えて `ValueReply` にする |
| 境界 | `kanade/shiori/real.rs` の `handle_call` | `ValueReply` を `ShioriOutcome::Value`、エラーを `Failed(Status{..})` に写す |
| 往復 | `kanade/actor.rs:669` の `round_trip_folding` | エラーを `NoContent` に写し、WARN `shiori_error_response` を 1 行残す |
| `OnTranslate` | `kanade/actor_translate.rs` → `round_trip_raw` → `kanade/schedule/translate.rs` の `read_reply` | エラーなら WARN `translate_reply`（`kind = "error_response"`）を 1 行残し、元の台詞で進む |

- `map_get_reply` を直に呼ぶのは、`get_with_headers`、`client_shiori2_tests.rs`、`client_tests.rs`、`crates/areka/src/runtime_tests/alloc_talk_test_support_shiori.rs:84` である。最後の 1 つは確保の数を数えるテストの足場で、`ErrorLevel` の無い応答だけを作る。
- 今の GET は、400・500 以外の失敗の番号（403・501 など）をエラーにしない。`ErrorLevel` が無ければ `Value` を再生する。`ErrorLevel` が在ればエラーになる。

### 2.2 片道（NOTIFY）の道

- ふつうの NOTIFY は `notify_with_headers` が応答を読まずに捨てる。`ErrorLevel` が在っても記録は残らない。
- 他のゴーストから届いた NOTIFY だけは `read_notify_status`（`client/client.rs:390`）が読む。400〜599 か `ErrorLevel` ありをエラーにする。GET（400・500 だけ）と範囲が違う。
- 200 に `ErrorLevel` が付くと、`kanade/actor_other_ghost.rs` の `outcome_of` が `Declined { status: 200 }` を返す。送り手のゴーストには、失敗の知らせの理由として「200」が届く（`session/other_ghost_failure.rs` の `reason_of`）。
- `notify_reading_status_with_headers` の説明は「`ErrorLevel` の扱いは GET と同じ」と書く。本 spec の後はこの文が誤りになるので、仮 6 のまま判定を変えないときも、説明は直す必要がある。

### 2.3 記録の宛先と段

| event | target | 段 | 出す所 |
|---|---|---|---|
| `shiori_error_response` | `kanade` | WARN | `round_trip_folding` |
| `translate_reply`（`error_response`） | `kanade` | WARN | `read_reply` |
| `response_security_level_unreadable` | `kanade` | WARN | `kanade/request_origin.rs`（`handle_call` が呼ぶ） |
| `shiori_response_unreadable` | `areka-shiori-host` | ERROR | `parse_for` |
| `other_ghost_notify_unreadable` | `areka-shiori-host` | WARN | `read_notify_status` |

- 既定の絞り込みは `info` で、target ごとの指定は無い（`.kiro/steering/logging.md`）。どちらの target に書いても、標準出力・ログのファイル・`get_log` に出る。
- `areka-shiori-host` の WARN の総数を数えるテストは見つからなかった。`client/lifecycle.rs` の `error_count_on_host_target` は ERROR だけを数え、`client_tests.rs` は event の名前で絞る。`shiori_error_response` を数える 2 か所（`actor_error_response_tests.rs`・`tests/kanade/failure_test.rs`）は偽の SHIORI の失敗を使うので、影響しない。

### 2.4 行数（上限は 1 ファイル 1,000 行）

`client/client.rs` 491、`client/client_tests.rs` 753、`kanade/actor.rs` **988**、`kanade/shiori/real.rs` 670、`kanade/schedule/translate.rs` 357。`actor.rs` には 12 行しか足せない。

## 3. 真理値表（GET・3.0 と SHIORI4）

「再生」は値を返すこと、「なし」は返事なしを指す。「W」は WARN が 1 行残ること、「記録なし」は残らないことを指す。`Value` ありは、見出しが在れば中身が空でも含む。

| # | 状態 | `Value` | `ErrorLevel` | 今 | brief の条件 | 要件（仮 4） | 推す案 |
|---|---|---|---|---|---|---|---|
| 1 | 200 | あり | なし | 再生・記録なし | 同じ | 同じ | 同じ |
| 2 | 200 | あり | あり | なし・W | **再生・W** | **再生・W** | **再生・W** |
| 3 | 200 | なし | なし | なし・記録なし | 同じ | 同じ | 同じ |
| 4 | 200 | なし | あり | なし・W | 同じ | 同じ | 同じ |
| 5 | 204 | 問わない | なし | なし・記録なし | 同じ | 同じ | 同じ |
| 6 | 204 | なし | あり | なし・W | 同じ | 同じ | 同じ |
| 7 | 204 | あり | あり | なし・W | なし・**記録が消える** | なし・W | なし・W |
| 8 | 400・500 | 問わない | 問わない | なし・W | 同じ | 同じ | 同じ |
| 9 | ほかの 200 番台 | あり | あり | なし・W | 再生・W | 再生・W | 再生・W |
| 10 | 311・312 | あり | あり | なし・W | 再生・W | 再生・W | なし・W（今のまま） |
| 11 | 403・404・501・503 など | あり | あり | なし・W | **再生・W** | **再生・W** | なし・W（今のまま） |
| 12 | 9〜11 の状態 | なし | あり | なし・W | 同じ | 同じ | 同じ |
| 13 | 9〜11 の状態 | あり | なし | 再生・記録なし | 同じ | 同じ | 同じ（本 spec の外） |

- **7 行目**: brief の条件では、204 の応答が「`ErrorLevel` が在って `Value` が無い」に当たらず、エラーの枝を抜ける。続く `status == 204` の枝が `Ok(None)` を返すので、記録が残らない。要件 4.3 はこれを防ぐ。
- **11 行目**: 失敗の番号と `ErrorLevel` の両方で「失敗した」と言っている応答を、本 spec の後から再生し始める。里々は、許していない呼び出しに 403 を返す（`satori:shiori/protocol`）。このとき `Value` と `ErrorLevel` が一緒に付くかは確かめていない。
- **10 行目**: 311・312 は、`OnTeach` の答えとして入力の窓を開き直すための番号である。areka の kanade・session・本体に `OnTeach` の扱いは無いので、どちらにしても今の利用者には影響しない。
- 推す案では、`ErrorLevel` の有無で 11 行目と 13 行目が分かれる。ただし、これは今の動きのままで、本 spec が新しく作る差ではない。403・501 を `ErrorLevel` なしでもエラーにするかは別の話で、要件の Out of scope に近い。

推す案の判定は、次の 1 つの式で書ける。

```rust
/// `ErrorLevel` が付いていても値を使う応答か。
fn keeps_value(parsed: &ParsedResponse) -> bool {
    (200..300).contains(&parsed.status) && parsed.status != 204 && parsed.value.is_some()
}
// エラーの条件: status == 400 || status == 500 || (error_level.is_some() && !keeps_value(&parsed))
```

仮 4 のままにするなら、`(200..300).contains(..)` を「400・500 でない」に替える。

## 4. 要件と資産の対応

| 要件 | 在る物 | 差 |
|---|---|---|
| 1.1・1.2 | `map_get_result` | **無い**: 条件を狭める。レベルの中身は見ないので、値が何でも同じになる |
| 1.3 | 同上 | **決めが要る**: 3 章の 10・11 行目 |
| 1.4 空の `Value` | 空の値の扱いは呼び手ごとに在る | 判定が `is_some()` なら追加は要らない。変わる所は 5 章 |
| 1.5 `SecurityLevel` | `map_get_reply` が先に控える | 追加は要らない |
| 1.6〜1.8 | kanade は `ErrorLevel` を知らず、`Value` か `NoContent` かだけで進む | 追加は要らない |
| 1.9 SHIORI4 | `client/shiori4.rs` が同じ `ParsedResponse` を作る | 追加は要らない |
| 2.1・2.2 | 資源の問い合わせも `get_with_headers` を通る | 追加は要らない |
| 3.1〜3.5 記録 | 値を返すときの記録は無い | **無い**: 6 章 |
| 4.1〜4.3 | 今の枝 | **制約**: 204 の枝より先にエラーの枝を見る順を保つ |
| 4.4 | 回数を数える仕組みは無い | 追加は要らない |
| 4.5 NOTIFY | `read_notify_status` は別の関数 | コードは変えない。説明の 1 文は直す（2.2） |
| 4.6 2.x | `error_level` がいつも `None` | 追加は要らない |
| 5.1〜5.4 | `client_tests.rs` の `parse3`・`log_capture_kit::capture` | **無い**: テスト（9 章） |
| 6.1〜6.3 | 7 章の文書 | **無い**: 書き直し |
| 仮 1 | — | **要調査**: 8 章 |

## 5. 値を使う相手ごとの影響

| 相手 | 場所 | 値が在るときに変わること | 空の `Value` のときに変わること |
|---|---|---|---|
| ふつうのイベント（会話中） | `kanade/schedule/steady.rs` の `on_reply` | 台詞が再生される。会話中なら、置き換える種類のイベントでは今の台詞と入れ替わる | **空の台本で今の台詞を置き換える**。今は返事なしなので続く |
| 選択肢 | 同じファイルの `on_cascade_reply`・`on_timeout_reply` | `OnChoiceSelectEx` で台詞が返れば、次の `OnChoiceSelect` を送らない | 同じ。空でも次の段へ進まない |
| 起動 | `kanade/schedule/boot.rs` | `OnFirstBoot` などで台詞が返れば `OnBoot` を送らない | 空でも `OnBoot` を送らず、起動の台詞が無い |
| 終了 | `kanade/schedule/close.rs` | 別れの台詞を再生してから終わる | 空の台本を始めてから終わる |
| 切り替え | `kanade/schedule/change.rs`・`close_all.rs` | 終了と同じ | 終了と同じ |
| `OnTranslate` | `kanade/schedule/translate.rs` の `read_reply` | 訳を採る | **訳が空なので、元の台詞が消える** |
| `username` の先読み | `kanade/schedule/boot.rs` → `crates/areka-ghost/src/sylphya_wiring.rs` | 名前が使われる | 既定の名前でなく空の文字列を置く |
| 起動の既定位置 | `kanade/actor_resources.rs` の `boot_default_positions` | 位置が使われる | 変わらない（空は捨てる） |
| メニューの文字 | `crates/areka/src/menu/captions.rs` | 文字が使われる。`popupmenu.visible` が `0` なら、メニューが出なくなる | 変わらない（空は既定の文字） |
| 更新先の `homeurl` | `crates/areka/src/update/worker.rs`・`desk.rs` | 更新先が見つかる | 変わらない |
| MCP の `raise_event` | `kanade/actor_sstp.rs` → `crates/areka/src/mcp/raise_event.rs` | 「台本なし」でなく台本を答える | 変わらない（空は台本なし） |
| インストール・更新・位置の初期化 | `RaiseOutcome` を見る各所 | 「返事なし」でなく「台本あり」になる。例えば `OnInstallCompleteEx` の後に `OnInstallComplete` を送らない | 変わらない |
| 他のゴーストからの GET | `kanade/actor_other_ghost.rs` | `Declined { status: 200 }` でなく `Delivered` になる | **`Declined` の番号が 200 から 204 に変わる** |
| `OnHostComplete` | `kanade/schedule/host_complete.rs` | 列の最後に入る | 変わらない |

- 空の `Value` の動きは、どれも `ErrorLevel` の無い応答で今起きていることと同じである。仮 5 は「規則を 1 つにする」選び方で、COMPAT 580 行の「200 で中身の無い返事の理由は `204`」とも合う。
- 空の `Value` を今のまま返事なしにする案もある。条件に `!value.is_empty()` を足すだけで、訳や会話中の台詞が消えるおそれは無くなる。代わりに、`ErrorLevel` の有無で空の扱いが分かれる。YAYA の検体も里々も空の `Value` つきの 200 を返さないので、実害はどちらも小さい。仮 5 を推す。

## 6. 記録を残す場所

| 案 | 中身 | 直す所 | 良い点 | 悪い点 |
|---|---|---|---|---|
| **A `parse_for` に書く（推す）** | 解析の直後、`keeps_value` が真で `ErrorLevel` が在れば WARN を 1 行出す | `client/client.rs` だけ。約 25 行 | GET だけが通り、ID を持つ。窓なしで呼べるので、今の `parse3` でテストできる。`OnTranslate`・資源・起動の先読みの全部に 1 か所で効く。`mcp-shiori-query` の新しい口も同じ読みを通れば記録が出る | 判定（`map_get_result`）と記録が 2 か所に分かれる。条件を `keeps_value` に 1 つだけ書いて防ぐ |
| B `get_with_headers` に書く | `map_get_reply` の前で書く | 同上 | 値を返す所のすぐ隣に在る | 窓が要るので直にテストできず、関数を切り出す必要がある。`mcp-shiori-query` の `get_carrying` が通らない |
| C `map_get_reply` に ID を渡す | 公開の関数の引数を増やす | 呼び手 4 か所と `mcp-shiori-query` の設計 | 判定と記録が 1 か所 | 「純粋な関数」という説明が崩れる。公開の形が変わる |
| D `ValueReply` で `handle_call` へ運ぶ | `ValueReply` に欄を足し、`handle_call` が `kanade` の target で書く | `ValueReply` を直に組む 7 か所と `real.rs` | 今の `shiori_error_response` と同じ target になる。`SecurityLevel` の警告と同じ作り | `ghost-communicate` が同じ型に 3 欄を足すので、同じ行で衝突する |
| E `ShioriOutcome::Value` まで運ぶ | `round_trip_folding` と `read_reply` が書く | 本番の約 15 か所と、`ShioriOutcome::Value(` を書くテスト 50 ファイル以上 | `method` などの欄が今の記録とそろう | `actor.rs` の残りが 12 行。書く所が 2 つに分かれ、直す量が見合わない |

D で直す 7 か所: `client/client.rs:479`、`client/client_tests.rs:93`、`kanade/shiori/real.rs:104`（`get_with_headers` の既定の中身）、`kanade/shiori/real_headers_tests.rs:62`・`:191`、`kanade/actor_other_ghost_tests.rs:107`、`session/script_security_e2e_tests.rs:54`。

### 記録の形（設計で決める）

- event の名前は `shiori_error_response` と別にする（要件 3.4）。例: `shiori_reply_with_error_level`。同じ名前にすると、その件数を数えて「台詞が消えた回数」を読む人が誤る。
- 欄は `id`・`status`・`error_level`・`error_description`（要件 3.3）。
- **値の書き方**: 値は行で切って読むので、CR+LF と LF は入らない。CR だけと、エラーの区切りのバイト値 1 は残りうる。`?`（Debug）で書けば `\r`・`\u{1}` と見える形になり、必ず 1 行に収まる。今の `shiori_error_response` は `%`（Display）で書くので、制御文字がそのまま渡る。
- **長さ**: 里々や YAYA が溜めたエラーを全部返すと長くなる。`get_log` の履歴は 1 欄を 4,096 字で切る（`session/log_history.rs` の `TEXT_CAP_CHARS`）が、標準出力とログのファイルには上限が無い。今のエラー応答の記録にも上限は無い。上限を置かない案を推す。置くなら要件 3.3 の「値を載せる」に例外を書く。
- **量**: `OnSecondChange` が毎秒 `ErrorLevel` を返す辞書では、毎秒 1 行出る。今も同じ数だけ出ているので増えない。

## 7. 直す文書と説明

### 文書

| 場所 | 今の文 | 直し |
|---|---|---|
| `doc/compat-architecture.md` 325 行（SHIORI のエラー応答） | `ErrorLevel` 付きは返事なしと同じ | 値の在る応答を分けて書き、SSP で測った結果を足す。致命にしない決めと裁定の引用は残す |
| 同 397 行（`OnTranslate` のエラー応答） | 「400・500 等」 | `ErrorLevel` つきでも値が在れば訳を採ることを書くかを決める。要件 6.1 は 325 行だけを挙げる |
| 同 1007 行（2.x） | 2.x では読まない | 直さない |
| `doc/ukadoc-coverage/ledger/shiori.toml` の `ErrorDescription`・`ErrorLevel`・`Value`・ステータスコードの 4 行 | 「`ErrorLevel` を伴うときは…SHIORI のエラーとして…返り、kanade が error のログを残す」 | 条件と段（WARN）を直す。`ErrorLevel` の行の「ステータスコードが 200 でも倒れる」も直す |
| 同じファイルの頭の注記「群 12」（452〜469 行） | 同じ共通の文 | 4 行と合わせて直す。要件 6.2 は触れていない |
| `doc/ukadoc-coverage/briefing-shiori.md` 485〜504 行 | 群 12 の注記の写し | 同上。要件 6.2 は触れていない |

- **台帳は人が書く**（`doc/ukadoc-coverage/README.md`）。機械が作るのは `catalog.toml` と `report/` だけである。`briefing-shiori.md` を読む検査は `crates/ukadoc-survey` に見つからなかったので、直し忘れても赤にならない。
- `report/` に `ErrorLevel` の説明は載っていない。`note` だけを直すなら、報告は変わらない見込みである。確かめは `cargo test -p ukadoc-survey` で足りる。古いと言われたら `cargo run -p ukadoc-survey -- report` と `-- report-summary` で作り直す。
- 4 行の状態は `implemented` のまま変えないのが要件 6.3 の書き方である。利用者への知らせが無いことを重く見るなら `degraded` もありうる。README は `degraded` を「動くが正典どおりではない」と定める。状態を変えると報告の作り直しが要る。
- 同じ共通の文に「応答が UTF-8 として読めないときや…読み取り失敗として返る」とある。今のコードは、読めないバイトを代替文字に替えて続けるので、これも古い。4 行を書き直すときに一緒に直せる。

### ソースの説明

- `client/client.rs`: 冒頭（`get` の結果とログの規律）、`get` の結果の一覧と `# Errors`、`notify_reading_status_with_headers` の「GET と同じ」、`map_get_result` の意味論。
- `client/shiori3.rs`: `ParsedResponse` の「400/500/`ErrorLevel` → エラー」。
- `client/error.rs`: `ShioriError` の説明は「エラーのときに付随する」の意味で、直さなくても誤りにならない。`Status` の「非成功ステータス（400 / 500）」は、200 で値の無い応答もここへ来るので、今も正確でない。
- `kanade/msg.rs`: `ShioriFailure::Status` の「400・500・`ErrorLevel` つき」。
- `kanade/shiori/real.rs:119` は NOTIFY の説明なので、直さなくてよい。`client/lib.rs` に該当の文は無い。

## 8. SSP の測り方（Windows・未実施）

### 正典と SSP ヘルプの食い違い

ukadoc は「通知されるレベルはユーザーが設定変更可能。通常はerror以上。SSPの場合はエラーログに記録され、エラーアイコンが通知領域に出る。」と書く。SSP ヘルプ（`ssphelp:dev/scriptlog`）は、知らせるレベルの標準を「Criticalだけ」と書く。測るときは設定の値も控える。どちらも台詞を捨てるとは書いていない。

### 使うもの

| 案 | 中身 | 評価 |
|---|---|---|
| **1 YAYA で応答を直に書く（推す）** | YAYA の `request` 関数は応答の文字列をそのまま返す。システム辞書の代わりに、ID で応答を選ぶ小さな `request` を書く | ビルドが要らない。状態・`Value`・`ErrorLevel` の組を自由に変えられ、同じゴーストを areka でも動かせる |
| 2 専用の最小の DLL | `crates/areka-shiori-testdll` を写し、決まった応答を返す | そのままでは使えない。知らない ID に全部 400 を返し、`OnBoot` も 400 になる。i686 のビルドが要る。試験用の fixture 自体は E2E の契約なので変えない |
| 3 検体の YAYA・里々の辞書に誤りを入れる | 実物の道を通る | レベルと状態を選べない。最後の確かめに向く |

検体はリポジトリに入っていない。YAYA の DLL は手元の検体の写しから取る。

### 見る組

基準として `ErrorLevel` の無い 200 を先に流し、次に組を 1 つずつ流す。台詞には組の番号を書いて見分ける。

1. 200・`Value` あり × `info`・`notice`・`warning`・`error`・`critical`・知らない語・空・`warning` と `critical` をバイト値 1 で並べたもの
2. 200・空の `Value`・`critical`（会話中に流し、今の台詞が消えるか）
3. 204・`Value` あり・`critical`
4. 403 と 501・`Value` あり・`ErrorLevel` ありとなし（3 章の 11・13 行目の根拠になる）
5. `username` に 200・値あり・`critical`（名前が使われるか）
6. `OnTranslate` に 200・値あり・`critical`

### 控えるもの

- 台詞が出たか、いつ出たか
- スクリプトログとエラーログ（`Ctrl`+`L`、左下で切り替え。csv で保存できる）
- `ssp_shiori_log.txt` の要求と応答
- 通知領域のアイコンと知らせ、「○○レベル以上のエラー発生を通知」の値
- SSP の版

1 の `info`・`warning`・`critical` で台詞が出れば、仮 1・仮 2 は裏づけられる。`critical` だけ出ないときは、里々の台詞が SSP でも消えることになり、仮 2 を決め直す。

## 9. テストと規模

- 逆にする 1 件: `client_tests.rs` の `map_get_result_200_with_error_level_is_error`。名前と主張を替える。
- 足すもの: 3 章の表を並べて回す 1 件（状態 × `Value` × `ErrorLevel`、レベル 3 種とバイト値 1 の並びと空を含む）、記録が 1 行だけ出る・出ない・欄が合う・1 行に収まる 1 件、SHIORI4 の枠で同じ結果になる 1 件。2.x の「読まない」は `shiori2_tests.rs` に在る。
- `client_tests.rs` は 753 行で、`mcp-shiori-query` と `ghost-communicate` も足す。表のテストは新しいファイル（例: `client_error_level_tests.rs`）に分けると上限に当たらない。
- 記録の一致は「`parse3` の後に `map_get_reply`」を捕捉の中で呼んで確かめられる。窓も実物の SHIORI も要らない（要件 5.4）。`get_with_headers` が `parse_for` を通ることは今の結線のままなので、新しい E2E は要らない。
- kanade では、`Value` の行を直に渡す今のテストが 1.6〜1.8 の動きを固定している。`ErrorLevel` は境界を越えないので、足すものは無い。

| 項目 | 見立て | 理由 |
|---|---|---|
| 規模 | S（1〜3 日） | 本番は 1 ファイル約 30 行。残りはテスト・文書・SSP の測定 |
| 危険 | 低い | 今の道に戻すだけで、新しい型も依存も無い。SSP の結果が仮 1 と違ったときだけ、要件からやり直す |

## 10. ほかの spec との関係

すべて `main` に文書だけが在り、実装は無い。

| spec | 触る所 | 本 spec との関係 |
|---|---|---|
| `mcp-shiori-query`（タスクまで承認） | `get_with_headers` の中身を `exchange_get` へ移し、`get_carrying`・`carried_reply` を足す | 判定は `map_get_reply` から取るので、どちらが先でも動く。後から着地する側が、テスト「200＋`ErrorLevel`」に `Value` が在るかを確かめ、期待を合わせる。要件の「エラー応答」の定義（35 行）と設計の表（138 行）は直しが要る。K6 はエージェントに失敗を気付かせるため `NG:` にすると書くが、着地後は `OK:` になり、答えだけではエラーに気付けない（同 spec の未決 U5）。`exchange_get` が `parse_for` を通せば、案 A の記録はどちらの口でも出る |
| `ghost-communicate`（タスクまで承認） | `ParsedResponse`・`ValueReply` に 3 欄。`parse_for` に上限の警告 | 設計 706 行の「`ErrorLevel` の付いた応答では値ごと `Err` になるので、宛先も届かない」は、値が在る応答では当たらなくなる。台詞と一緒に宛先も届く。案 A とは同じ関数に 1 か所ずつ足すだけで、意味の衝突は無い |
| `shiori-capability-notify`（タスクまで承認） | `response.errorlevel` を載せる。`shiori3.rs`・`shiori4.rs` の `eq_ignore_ascii_case("…")` の数を数えるテスト | 本 spec は読み手に見出しを足さないので、テストに当たらない。要件の決め 4 と COMPAT に書く予定の説明は、「台詞を捨てる」が過去の話になる |
| `ondestroy-on-exit`（タスクまで生成） | `OnDestroy` の NOTIFY も `read_notify_status` で読み、`other_ghost_notify_unreadable` を改名する | 仮 6 のままなら衝突しない。NOTIFY の判定を変えると、同 spec の要件 6.1（エラー応答の警告）も動く |
| `overlap-offscreen-events`・`dressup-change-events`・`shell-tooltip` | 「エラー応答は返事なし・WARN `shiori_error_response`」を前提に書く | 400・500 では変わらない。値の在る `ErrorLevel` つきの応答は、返事ありとして扱われる。コードの直しは要らない |
| `ukadoc-catalog-refresh`（タスクまで生成） | 台帳の id を新しいページの形に替える | 台帳の 4 行の見出し（id）が変わりうる。後の側が本文を保って合わせる |
| `balloon-markers` | 該当の関数の名前は出てこない | 関係は見つからなかった |

## 11. 決めること

### 要件の議論で決める

1. **仮 4（要件 1.3）**: 403・501・311 などで `Value` と `ErrorLevel` の両方が在る応答を、今のまま返事なしにするか、値を使うか。**返事なしのまま（値を使うのは 204 を除く 200 番台）を推す。** 要件 1.3・導入の表・仮 4 の行を直す。
2. **仮 5（要件 1.4）**: 空の `Value` を、値が在るとして扱うか。仮 5 のままを推す。会話中の台詞・訳が消えることと、他のゴーストへ返る番号が 200 から 204 に変わることを承知の上で決める。
3. **仮 6（要件 4.5）**: 他のゴーストへの NOTIFY で 200 と `ErrorLevel` が返ったとき、「断られた・理由 200」のままにするか。範囲を広げないため、そのままを推す。GET では「届いた」、NOTIFY では「断られた」と分かれることを COMPAT か説明に書く。
4. **仮 1・仮 2**: SSP の測定を実装の最初のタスクにする形でよいか。見る組に 403・501・204・空の `Value`・`OnTranslate`・`username` を足すことを推す。
5. **仮 3（要件 3.1・3.2）**: WARN にそろえるままでよい。`info` は正典で「エラーではない」なので、目立ちすぎると感じるなら段を分ける余地はある。
6. **要件 6 の範囲**: 台帳の頭の注記（群 12）・`briefing-shiori.md` の写し・COMPAT 397 行も直す対象に入れるか。入れることを推す。
7. **台帳の状態**: `ErrorLevel` を `implemented` のままにするか、画面の知らせが無いので `degraded` にするか。要件 6.3 のとおり `implemented` のまま、無いことを説明に書く案を推す。

### 設計で決める

1. 記録の場所（6 章。A を推す）と、判定と記録が同じ条件を使う形（`keeps_value` を 1 つだけ書く）。
2. 記録の target・event の名前・欄・`?` で書くか・長さの上限。
3. テストを新しいファイルに分けるか。表の並べ方。
4. 説明を直す所（7 章）と、`read_notify_status` の「GET と同じ」の書き換え。
5. `mcp-shiori-query`・`ghost-communicate`・`shiori-capability-notify` が先に着地したときに合わせる所（10 章）。
6. SSP の測定に使うゴースト（8 章。1 を推す）と、結果を書く場所。

### 確かめていないこと

- SSP の動き（8 章の全部）
- 里々・YAYA が 403・500 番台に `Value` と `ErrorLevel` を一緒に付けることがあるか
- areka の今の動きの実機での確かめ（コードを読んだ結論）

## 12. 要件の議論の結果（2026-12-23）

11 章の 1〜6 は推奨どおり。ただし 3（仮 6）は「変えない」をやめ、他のゴーストからの NOTIFY も GET と同じ条件にそろえる（要件の決め 6）。7 は `degraded` にする。画面の知らせは、開発者が「作らない」と決めた（要件の決め 9）。本書の「仮 n」は要件の旧番号で、今の「決め n」とは番号が合わない（仮 1〜3＝決め 1〜3、仮 4＝決め 4 で中身を反対に、仮 5＝決め 5、仮 6＝決め 6 で中身を反対に、仮 7＝決め 7）。

## 13. 設計の調べ（2026-12-23・light discovery）

- **使ったスキル**: `kiro-spec-design`（手順とレビューの関門）と `japanese-writing`（文章）。
- **まとめた所**: GET・NOTIFY・記録の 3 か所の条件は同じなので、`keeps_value` 1 つにした。
- **在る物を使った所**: 記録は `tracing`、捕捉は `log-capture-kit`。在るときだけ欄を出す書き方は `crates/areka/src/menu/trigger.rs` に先例がある。新しい依存は無い。
- **作らなかった物**: `ValueReply` の新しい欄、長さの上限、kanade の新しいテスト。
- **台帳の状態を変えたときの影響**: `main` の写しで `ErrorLevel` だけを `degraded` にして道具を走らせた（Linux）。変わるのは `report/shiori.md` と `report/summary.md` だけで、`check` と `--test consistency`（105 件）は通った。`briefing.md` の件数の囲みに `spec_shiori3` のページは無い。
- **Linux での注意**: `cargo test -p ukadoc-survey` の `io::snapshot::tests` の 6 件は、台帳を変える前から Linux で失敗する（Windows のパスを前提にしたテスト）。
- **`briefing-shiori.md` の冒頭の件数**: `implemented` 21 は調査時点の数で、台帳は今 122 である。後の spec は群ごとの行だけを直し、冒頭は変えていない。7 章の「briefing を読む検査は無い」は `briefing-shiori.md` の話で、`briefing.md` には検査が在る。
- **7 章への補い**: `kanade/shiori/real.rs:119` の説明は、決め 6 で NOTIFY の判定も変わるので直す。`client/error.rs` の 2 か所も直す。台帳の「`parse_response` の腕」は、今は `read_header_fields` に在る。

## 14. 設計の議論の結果（2026-12-23）

- 議題 1〜4 を推奨どおりに決めた。ふつうの NOTIFY の `ErrorLevel` も記録に残す（要件の決め 10）。`briefing-shiori.md` の冒頭の件数は変えずに断りを足す。SSP の測定が一部だけ外れたときの進め方と、古い説明は後から着地する側が直すことは、設計に書いた。
- 毎秒の `OnSecondChange` で記録があふれないかを調べた。ログのファイルに大きさの上限は無く、`get_log` の履歴は 1 種別 1,000 件なので、同じ中身は 2 度目から DEBUG に下げる（要件の決め 11）。先例は `charset.rs` の `warn_then_debug!` と `first_time`。ただし `first_time` は上限（64）の後の新しい鍵も DEBUG に下げるので、本 spec では上限の後を WARN にする。
- 6 章の「量」の「今も同じ数だけ出ているので増えない」は GET だけの話で、NOTIFY の記録を足すと増える。上の決めで抑える。

## 15. 実装の前の設計の検証（2026-12-31）

- `main` の `69fb9a8e7` と突き合わせた。判定は GO で、要件は変わらない。
- `mcp-shiori-query` が着地していた。逆にするテストが 1 件（`carried_reply` の値の在る行）、直す文書が 1 つ（`doc/ssp-mcp/areka-tools.md`）増えた。行番号と報告の件数は今の値に直した。
- `query_shiori` の答えの形は変えないと決めた（開発者の承認）。値の在る `ErrorLevel` つきの応答は `NG:` から `OK:` に変わり、答えだけではエラーに気付けないので、`get_log` での探し方を説明に書く。答えに `ErrorLevel` の行を足す案は、`ErrorLevel` を kanade へ渡さない境を越えるので採らなかった。
- ビルド・テスト・SSP の測定はしていない。

## 16. 測るためのゴースト（2026-12-31）

8 章の案 1 のとおり、YAYA の辞書 1 本で決まった応答を返すゴースト `error-level-probe` を作った。置き場所はワークツリーの `target\error-level-ghost\` で、リポジトリには入れていない。

### 作り

| ファイル（`ghosts\error-level-probe\` の下） | 中身 |
|---|---|
| `ghost\master\yaya.dll` | 検体 `claudia` の写し（ファイルの版 6.6.2.0・32 ビット） |
| `ghost\master\yaya.txt` | 下の設定。システム辞書は読まない |
| `ghost\master\probe.dic` | 下の辞書 |
| `ghost\master\username_mode.dic` | `UsernameMode { 'none' }` の 1 行。`none`（204）・`plain`（`ErrorLevel` なしの 200）・`critical` のどれかに書き替えて起動し直す |
| `ghost\master\descript.txt` | `shiori,yaya.dll` など |
| `ghost\master\profile\ghost.dat` | `shiori.log,1`。SSP の開発用パレットの「SHIORI呼出ログ有効」に当たる。ゴーストごとの設定なので、SSP の本体の設定は変えない |
| `shell\master\` | 単色の `surface0.png` と `surface10.png` |

`yaya.txt`:

```
charset, UTF-8
dic, probe.dic
dic, username_mode.dic
iolog, off
save.auto, off
```

`probe.dic` の全文:

```
// 要求の ID ごとに決まった応答をそのまま返す。システム辞書は読まない。
load
{
	C_CRLF = CHR(13, 10)
	ArmTranslate = ''
	ArmDoubleClick = ''
}

unload
{
}

request
{
	_lines = SPLIT(_argv[0], C_CRLF)
	_id = ''
	foreach _lines; _line {
		if SUBSTR(_line, 0, 4) == 'ID: ' {
			_id = SUBSTR(_line, 4, STRLEN(_line) - 4)
		}
	}
	if SUBSTR(_lines[0], 0, 4) != 'GET ' {
		NoContent
		return
	}
	Reply(_id)
}

// 引数: 状態の行, Value
Plain
{
	'SHIORI/3.0 ' + _argv[0] + C_CRLF + 'Charset: UTF-8' + C_CRLF + 'Value: ' + _argv[1] + C_CRLF + C_CRLF
}

// 引数: 状態の行, Value, ErrorLevel
WithLevel
{
	'SHIORI/3.0 ' + _argv[0] + C_CRLF + 'Charset: UTF-8' + C_CRLF + 'Value: ' + _argv[1] + C_CRLF + 'ErrorLevel: ' + _argv[2] + C_CRLF + 'ErrorDescription: probe error' + C_CRLF + C_CRLF
}

NoContent
{
	'SHIORI/3.0 204 No Content' + C_CRLF + 'Charset: UTF-8' + C_CRLF + C_CRLF
}

Menu
{
	_s = '\1\s[-1]\0\s[0]\_qErrorLevel の組\n'
	_s += '\q[T00 なし,OnT00]\q[T01 info,OnT01]\q[T02 notice,OnT02]\n'
	_s += '\q[T03 warning,OnT03]\q[T04 error,OnT04]\q[T05 critical,OnT05]\n'
	_s += '\q[T06 知らない語,OnT06]\q[T07 空,OnT07]\q[T08 二つ,OnT08]\n'
	_s += '会話中の空の Value: \q[T20 なし,OnT20]\q[T21 critical,OnT21]\n'
	_s += '会話中の比べ: \q[T22 台詞,OnT22]\q[T23 204,OnT23]\n'
	_s += 'ダブルクリックで空: \q[T24 なし,OnT24]\q[T25 critical,OnT25]\n'
	_s += 'ダブルクリックで比べ: \q[T26 台詞,OnT26]\q[T27 204,OnT27]\n'
	_s += '\q[T30 204,OnT30]\q[T31 204 critical,OnT31]\n'
	_s += '\q[T32 403,OnT32]\q[T33 403 critical,OnT33]\n'
	_s += '\q[T34 501,OnT34]\q[T35 501 critical,OnT35]\n'
	_s += 'OnTranslate: \q[T40 なし,OnT40]\q[T41 critical,OnT41]\n'
	_s += '\q[T50 username,OnT50]\_q\e'
	_s
}

// 引数: 組の番号, 会話の途中で起こすイベント（空なら起こさない）
LongTalk
{
	_s = '\0\s[0]'
	if _argv[1] != '' {
		_s += '\![timerraise,3000,1,' + _argv[1] + ']'
	}
	_s += _argv[0] + ' 1\w9\w9\n' + _argv[0] + ' 2\w9\w9\n' + _argv[0] + ' 3\w9\w9\n' + _argv[0] + ' 4\w9\w9\n' + _argv[0] + ' 5\w9\w9\n' + _argv[0] + ' 終わり\e'
	_s
}

// 引数: ID
Reply
{
	case _argv[0] {
		when 'OnBoot', 'OnMenu' {
			Plain('200 OK', Menu)
		}
		when 'OnClose' {
			Plain('200 OK', '\-\e')
		}
		when 'OnT00' {
			Plain('200 OK', '\0\s[0]T00 台詞\e')
		}
		when 'OnT01' {
			WithLevel('200 OK', '\0\s[0]T01 台詞\e', 'info')
		}
		when 'OnT02' {
			WithLevel('200 OK', '\0\s[0]T02 台詞\e', 'notice')
		}
		when 'OnT03' {
			WithLevel('200 OK', '\0\s[0]T03 台詞\e', 'warning')
		}
		when 'OnT04' {
			WithLevel('200 OK', '\0\s[0]T04 台詞\e', 'error')
		}
		when 'OnT05' {
			WithLevel('200 OK', '\0\s[0]T05 台詞\e', 'critical')
		}
		when 'OnT06' {
			WithLevel('200 OK', '\0\s[0]T06 台詞\e', 'fatal')
		}
		when 'OnT07' {
			WithLevel('200 OK', '\0\s[0]T07 台詞\e', '')
		}
		when 'OnT08' {
			WithLevel('200 OK', '\0\s[0]T08 台詞\e', 'warning' + CHR(1) + 'critical')
		}
		when 'OnT10' {
			Plain('200 OK', '')
		}
		when 'OnT11' {
			WithLevel('200 OK', '', 'critical')
		}
		when 'OnT12' {
			Plain('200 OK', '\0\s[0]T12 途中の台詞\e')
		}
		when 'OnT20' {
			Plain('200 OK', LongTalk('T20', 'OnT10'))
		}
		when 'OnT21' {
			Plain('200 OK', LongTalk('T21', 'OnT11'))
		}
		when 'OnT22' {
			Plain('200 OK', LongTalk('T22', 'OnT12'))
		}
		when 'OnT23' {
			Plain('200 OK', LongTalk('T23', 'OnT13'))
		}
		when 'OnT24' {
			ArmDoubleClick = 'OnT10'
			Plain('200 OK', LongTalk('T24', ''))
		}
		when 'OnT25' {
			ArmDoubleClick = 'OnT11'
			Plain('200 OK', LongTalk('T25', ''))
		}
		when 'OnT26' {
			ArmDoubleClick = 'OnT12'
			Plain('200 OK', LongTalk('T26', ''))
		}
		when 'OnT27' {
			ArmDoubleClick = 'OnT13'
			Plain('200 OK', LongTalk('T27', ''))
		}
		when 'OnMouseDoubleClick' {
			_id = 'OnMenu'
			if ArmDoubleClick != '' {
				_id = ArmDoubleClick
				ArmDoubleClick = ''
			}
			Reply(_id)
		}
		when 'OnT30' {
			Plain('204 No Content', '\0\s[0]T30 台詞\e')
		}
		when 'OnT31' {
			WithLevel('204 No Content', '\0\s[0]T31 台詞\e', 'critical')
		}
		when 'OnT32' {
			Plain('403 Forbidden', '\0\s[0]T32 台詞\e')
		}
		when 'OnT33' {
			WithLevel('403 Forbidden', '\0\s[0]T33 台詞\e', 'critical')
		}
		when 'OnT34' {
			Plain('501 Not Implemented', '\0\s[0]T34 台詞\e')
		}
		when 'OnT35' {
			WithLevel('501 Not Implemented', '\0\s[0]T35 台詞\e', 'critical')
		}
		when 'OnT40', 'OnT41' {
			ArmTranslate = _argv[0]
			Plain('200 OK', '\0\s[0]' + _argv[0] + ' 元の台詞\e')
		}
		when 'OnTranslate' {
			_arm = ArmTranslate
			ArmTranslate = ''
			if _arm == 'OnT40' {
				Plain('200 OK', '\0\s[0]T40 訳した台詞\e')
			}
			elseif _arm == 'OnT41' {
				WithLevel('200 OK', '\0\s[0]T41 訳した台詞\e', 'critical')
			}
			else {
				NoContent
			}
		}
		when 'OnT50' {
			Plain('200 OK', '\0\s[0]T50 名前は「%username」\e')
		}
		when 'username' {
			if UsernameMode == 'plain' {
				Plain('200 OK', 'なまえ素')
			}
			elseif UsernameMode == 'critical' {
				WithLevel('200 OK', 'なまえ重', 'critical')
			}
			else {
				NoContent
			}
		}
		others {
			NoContent
		}
	}
}
```

### ID の一覧

`OnBoot`・`OnMenu`・ダブルクリックで選択肢が並び、選ぶと次の ID のイベントが起きる。

| ID | 応答 |
|---|---|
| `OnT00` | 200・`Value` あり・`ErrorLevel` なし（基準） |
| `OnT01`〜`OnT05` | 200・`Value` あり × `info`・`notice`・`warning`・`error`・`critical` |
| `OnT06`・`OnT07`・`OnT08` | 同じく、知らない語（`fatal`）・空・`warning` と `critical` をバイト値 1 で並べた値 |
| `OnT10`・`OnT11` | 200・空の `Value`。`ErrorLevel` なし（基準）・`critical` |
| `OnT12`・`OnT13` | 比べる相手。`ErrorLevel` の無い台詞・204 |
| `OnT20`〜`OnT23` | 長い台詞。始まりから 3 秒後に `\![timerraise]` で `OnT10`〜`OnT13` を起こす |
| `OnT24`〜`OnT27` | 長い台詞。次のダブルクリック 1 回だけ、`OnT10`〜`OnT13` と同じ応答を返す |
| `OnT30`・`OnT31` | 204・`Value` あり。`ErrorLevel` なし・`critical` |
| `OnT32`・`OnT33` | 403・`Value` あり。`ErrorLevel` なし・`critical` |
| `OnT34`・`OnT35` | 501・`Value` あり。`ErrorLevel` なし・`critical` |
| `OnT40`・`OnT41` | 200 の台詞の後、次の `OnTranslate` 1 回だけに訳を返す。`ErrorLevel` なし・`critical` |
| `OnT50` | `%username` を含む台詞 |

`OnT20`・`OnT21` は `\![timerraise]` で起こすので、会話中の空の `Value` はマウスを使わずに流せる。

### 走らせ方

SSP は、起動オプションだけで設定を変えずにこのゴーストを読める（SSP ヘルプ `ssphelp:functions/option`）。

```
C:\wintools\ssp\ssp.exe --option readonly --sstp-listen 9890 --fmo-name ArekaErrorLevelProbe --ghost "<ワークツリー>\target\error-level-ghost\ghosts\error-level-probe"
```

- `--ghost` に絶対パスを渡すと、その親フォルダを、その起動の間だけ読み込み先に足す。`C:\wintools\ssp` にファイルやリンクを置かずに済む。
- `--option readonly` は設定・履歴・キャッシュを保存せず、すでに動いている SSP があっても別に起動する。待ち受けの番号と FMO の名前を分けるので、開発者の SSP（9801）とは混ざらない。
- `target\error-level-ghost\drive.py` は、この形で SSP を起こし、9890 番の MCP（`POST /api/mcp/v1`）の `sakurascript` で `\![raise,OnT03]` のように組を流し、最後に `\-` で終わらせる。`--via event` なら `raise_event` で流す。スクリプトログ・エラーログ・バルーンの絵・SHIORI のログの写しを `out\` に残す。

```
pwsh -NoProfile -File tools/real-run.ps1 -- python target/error-level-ghost/drive.py --username none --out <名前> T00 T03
```

表の組を全部流すときは、`run_all.py` を 1 回走らせる。`username` が 204 の起動で全部の ID を流し、`plain` と `critical` で起動し直して `T50` を流す。最初の組のバルーンの絵が撮れないとき、または `username` に意図した応答が返っていないときは、そこで止まる。

```
pwsh -NoProfile -File tools/real-run.ps1 -- python target/error-level-ghost/run_all.py
```

会話中の空の `Value` は、イベントの種類を分けて 2 通りに流す。`T20`〜`T23` は、台本の `\![timerraise]` でイベントを起こす（`run_all.py` に入っている）。`T24`〜`T27` は、設計の「測り方」のとおり、会話中のキャラクターを実際にダブルクリックして `OnMouseDoubleClick` を起こす。areka はこの 2 種類で空の `Value` の扱いが違う（17 章）ので、片方の結果をもう片方の代わりに使わない。

```
pwsh -NoProfile -File tools/real-run.ps1 -- python target/error-level-ghost/drive.py --out <名前> T26 T27 T24 T25
```

ダブルクリックは `target\error-level-ghost\dclick.py` が `SendInput` で送る。押す前に、その位置の窓が自分で起こした SSP の物かを確かめ、違えば押さずに止まる。押した後は、カーソルを元の位置へ戻す。走りの終わりに、SHIORI のログの `OnMouseDoubleClick` が組の数だけ在ること、`SenderType` が `internal` だけであること、会話中に届いたこと、組ごとの応答が意図したとおりかを確かめる。

### 書いた文字列がそのまま応答になるか

32 ビットの PowerShell から `yaya.dll` の `load`・`request`・`unload` を直に呼び、窓を出さずに全部の ID を確かめた（`target\error-level-ghost\check32.ps1`、結果は `out\check32.txt`）。`request` の返した文字列は、改行（CR+LF）・空の見出し・バイト値 1 を含めて、そのまま応答になった。別の手段への替えは要らない。`OnT03` の応答:

```
SHIORI/3.0 200 OK
Charset: UTF-8
Value: \0\s[0]T03 台詞\e
ErrorLevel: warning
ErrorDescription: probe error
```

NOTIFY と知らない ID には 204 を返す。

### SSP のログ

SSP 2.9.53（`ssp.exe` のファイルの版は 2.9.53.3000）で、`T00` と `T03` を 1 回ずつ流した（2026-12-31 14:10）。`ssp_shiori_log.txt` に、`ErrorLevel` の無い 200 と `warning` の付いた 200 が、書いたとおりに出た。

`OnT00`:

```
-----send------------------------
GET SHIORI/3.0
Charset: UTF-8
SecurityLevel: local
SecurityOrigin: null
Sender: SSP
SenderType: internal,raise
Status: talking
ID: OnT00


-----response--------------------
SHIORI/3.0 200 OK
Charset: UTF-8
Value: \0\s[0]T00 台詞\e
```

`OnT03`:

```
-----send------------------------
GET SHIORI/3.0
Charset: UTF-8
SecurityLevel: local
SecurityOrigin: null
Sender: SSP
SenderType: internal,raise
Status: talking
ID: OnT03


-----response--------------------
SHIORI/3.0 200 OK
Charset: UTF-8
Value: \0\s[0]T03 台詞\e
ErrorLevel: warning
ErrorDescription: probe error
```

- 同じ走りのスクリプトログには、`[Ghost:OnT00]` と `[Ghost:OnT03]` の台詞が同じ形で並んだ。エラーログには `OnT03` の `[Warning] error-level-probe : probe error` が 1 行出た。バルーンの絵は撮れていないので、台詞が再生されたかの判定は、表の組を全部流すときに行う。
- `--option readonly` でも `ssp_shiori_log.txt` は書かれ、`ghost.dat` の `shiori.log,1` も効いた。
- 走りの前後で `C:\wintools\ssp\data\profile` のファイルは変わらなかった。先に動いていた SSP も動いたままだった。

## 17. SSP で測った結果（2026-12-31）

**判定: 先へ進める。** 表の組は全部、仮の答えのとおりだった。design.md の「外れたら」の欄に当たる組は無く、値を使う条件（204 を除く 200 番台で `Value` が在る）は変えない。

### 測った条件

- SSP 2.9.53（`ssp.exe` のファイルの版は 2.9.53.3000）。16 章の `run_all.py` を 1 回走らせた（14:18〜14:20）。各組は 1 回ずつ流した。
- `T24`〜`T27` は、同じ SSP で別に 1 回走らせた（14:29〜14:30）。この走りは終了コード 1 で終わった。SSP がダブルクリックの要求に `BaseID: OnMouseDown` の行も付け、ログの確かめがその行を見て 4 件とも数えなかったためである。確かめを直し、残してあった同じログに当てて、4 件とも意図したとおりと確かめた。
- 「○○レベル以上のエラー発生を通知」の設定は `Warning` だった（`app.dat` の `developer.notifyerror`）。この PC の設定の値で、SSP の標準の値ではない。
- 根拠は 4 つを突き合わせた。SHIORI のログ（意図した応答が届いたか）、スクリプトログ（台詞が並んだか）、バルーンの絵、エラーログである。どの組でも 4 つは食い違わなかった。
- 通知領域のアイコンと知らせは見ていない。

### 組ごとの結果

エラーログの欄は、SSP が付けた段である。文はどれも `ErrorDescription` の `probe error` だった。

| ID | 応答 | 結果 | バルーンの絵とスクリプトログ | エラーログ | 仮の答えとの違い |
|---|---|---|---|---|---|
| `T00` | 200・`Value` あり・`ErrorLevel` なし（基準） | 再生した | 「T00 台詞」 | なし | — |
| `T01` | 同・`info` | 再生した | 「T01 台詞」 | `Info` | なし |
| `T02` | 同・`notice` | 再生した | 「T02 台詞」 | `Notice` | なし |
| `T03` | 同・`warning` | **再生した** | 「T03 台詞」 | `Warning` | なし |
| `T04` | 同・`error` | 再生した | 「T04 台詞」 | `Error` | なし |
| `T05` | 同・`critical` | **再生した** | 「T05 台詞」 | `Critical` | なし |
| `T06` | 同・知らない語（`fatal`） | 再生した | 「T06 台詞」 | `Warning` | なし |
| `T07` | 同・空 | 再生した | 「T07 台詞」 | **なし** | なし |
| `T08` | 同・`warning` と `critical` をバイト値 1 で並べた値 | 再生した | 「T08 台詞」 | `Warning` が 1 行 | なし |
| `T20` | 会話中の `\![timerraise]` に 200・空の `Value`・`ErrorLevel` なし（基準） | 今の台詞が最後まで続いた | 4 秒で 4 行目、9 秒で「T20 終わり」 | なし | — |
| `T21` | 会話中の `\![timerraise]` に 200・空の `Value`・`critical` | 基準と同じ | 4 秒で 4 行目、9 秒で「T21 終わり」 | `Critical` | なし |
| `T22` | 会話中の `\![timerraise]` に、`ErrorLevel` の無い台詞（比べる相手） | 今の台詞と入れ替わった | 4 秒で「T12 途中の台詞」だけ | なし | — |
| `T23` | 会話中の `\![timerraise]` に 204（比べる相手） | 今の台詞が最後まで続いた | 9 秒で「T23 終わり」 | なし | — |
| `T24` | 会話中のダブルクリックに 200・空の `Value`・`ErrorLevel` なし（基準） | 今の台詞が最後まで続いた | 4 秒で 4 行目、6 秒で「T24 終わり」 | なし | — |
| `T25` | 会話中のダブルクリックに 200・空の `Value`・`critical` | **基準と同じ** | 4 秒で 4 行目、6 秒で「T25 終わり」 | `Critical` | なし |
| `T26` | 会話中のダブルクリックに、`ErrorLevel` の無い台詞（比べる相手） | 今の台詞と入れ替わった | 4 秒で「T12 途中の台詞」だけ | なし | — |
| `T27` | 会話中のダブルクリックに 204（比べる相手） | 今の台詞が最後まで続いた | 6 秒で「T27 終わり」 | なし | — |
| `T30` | 204・`Value` あり・`ErrorLevel` なし | 再生しない | 台詞は無い | なし | なし |
| `T31` | 204・`Value` あり・`critical` | 再生しない | 台詞は無い | `Critical` | なし |
| `T32` | 403・`Value` あり・`ErrorLevel` なし | 再生しない | 台詞は無い | なし | なし |
| `T33` | 403・`Value` あり・`critical` | 再生しない | 台詞は無い | `Critical` | なし |
| `T34` | 501・`Value` あり・`ErrorLevel` なし | 再生しない | 台詞は無い | なし | なし |
| `T35` | 501・`Value` あり・`critical` | 再生しない | 台詞は無い | `Critical` | なし |
| `T40` | `OnTranslate` に 200・値あり・`ErrorLevel` なし（基準） | 訳を使った | 「T40 訳した台詞」 | なし | — |
| `T41` | `OnTranslate` に 200・値あり・`critical` | **訳を使った** | 「T41 訳した台詞」 | `Critical` | なし |
| `T50` | `username` に 204（基準） | SSP に設定してある名前を使った | 設定の名前 | なし | — |
| `T50` | `username` に 200・値あり・`ErrorLevel` なし（基準） | 値を使った | 「なまえ素」 | なし | — |
| `T50` | `username` に 200・値あり・`critical` | **値を使った** | 「なまえ重」 | `Critical` | なし |

- `T20`〜`T23` の途中のイベントは、どれも台詞の始まりから約 3 秒後に届いていた。`T22` で台詞が入れ替わっているので、`T20` と `T21` で続いたのは、イベントが効かない時刻に届いたからではない。
- `T24`〜`T27` のダブルクリックは、どれも台詞の始まりから約 2.2 秒後に `OnMouseDoubleClick` として届いた。4 件とも `SenderType: internal`・`Status: talking,balloon(0=0)`・`Reference3: 0`（本体側）である。`T26` で台詞が入れ替わっているので、クリックは届いていて、台詞を替えられる時刻だった。
- `T30`〜`T35` の絵は、`\![raise]` を送ったときに開いた空のバルーンである。スクリプトログにも、送った `\![raise]` の行だけが在る。
- `username` の問い合わせは、起動のときと `%username` を展開するときに届いた。`run_all.py` の 3 回の起動とも、どちらの応答も意図したとおりだった。

### 表に無いが分かったこと

- **会話中の空の `Value` の扱いは、台本が起こしたイベントでは SSP と areka で同じで、ふつうのイベントでは違う。** SSP の欄は測った結果、areka の欄はコードを読んだ結論で、areka を動かして確かめてはいない。どちらの欄も `ErrorLevel` の無い応答の動きである。

| イベントの種類 | SSP | areka |
|---|---|---|
| 台本が起こしたイベント（SSP は `\![timerraise]` で測った。`SenderType: internal,raise`） | 今の台詞が続く（`T20`） | 今の台詞が続く。`\![raise]` の空の返事では何もしない（`crates/areka-kanade/src/schedule/mod.rs` → `script_raise.rs` の `on_empty_reply`。テスト `empty_200_keeps_the_current_talk` が在る） |
| ふつうのイベント（SSP は `OnMouseDoubleClick` で測った。`SenderType: internal`） | 今の台詞が続く（`T24`） | 空の台本を始め、**今の台詞と入れ替える**（`steady.rs` の `on_reply`）。`events::value_replaces_active_talk` が外す 5 つの ID（`OnSecondChange`・`OnShellScaling`・`OnBalloonScaling`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure`）では入れ替えない |

- SSP では、どちらの種類でも `critical` の付いた空の `Value` が、付かない空の `Value` と同じ動きだった（`T21`・`T25`）。設計の表の「外れたら」に当たらないので、`keeps_value` の条件と要件 1.4 は変えない。
- areka は今、`ErrorLevel` の付いた空の `Value` を返事なしとして扱うので、ふつうのイベントでも今の台詞が続く。要件 1.4 のとおりに実装すると、`ErrorLevel` の無いときと同じく、今の台詞と入れ替わる。ふつうのイベントで SSP と違う所が、`ErrorLevel` の付いた応答にも広がる。
- SSP で測ったふつうのイベントは `OnMouseDoubleClick` だけである。ほかのイベントでも同じかは分からない。
- SSP は、`ErrorLevel` の中身が空なら、`ErrorDescription` が在ってもエラーログに残さない。areka は要件 3.1・3.2 のとおり、レベルの値によらず WARN を 1 行残す。
- SSP は、知らない語（`fatal`）を `Warning` として残した。`warning` と `critical` を並べた値も `Warning` の 1 行だった。流した並びは 1 つだけなので、並びの先頭を採るのか、ほかの決まりなのかは分からない。

## 18. ほかの spec の着地と、直した所（2026-12-31）

`git fetch origin main` の後の `origin/main`（`d20c0058b`）で確かめた。このブランチは `origin/main` の全部を含んでいて、このブランチに無い着地は無い。

| spec | 着地 | 根拠 | 直した所 |
|---|---|---|---|
| `shiori-capability-notify` | していない | `.kiro/specs/` の直下に在り、`phase` は `tasks-generated`。在るのは要件・設計・タスクの PR #707 で、実装の PR は無い | 無い |
| `ondestroy-on-exit` | していない | 同上。要件・設計・タスクは PR #697 | 無い |
| `mcp-shiori-query` | した | `.kiro/specs/completed/` に在り、`phase` は `completed`。PR #804（`b43d53be0`） | `doc/ssp-mcp/areka-tools.md` の「答えの文」の節。コードとテストは無い |
| `ghost-communicate` | していない | `.kiro/specs/` の直下に在り、`phase` は `tasks-generated`。要件・設計・タスクは PR #749 で、実装の PR は無い | 無い |

- `areka-tools.md` の「エラー応答とは」の項を設計の文に替えた。設計の文に、コードで確かめた 4 つを足した。空の `Value` は「台本なし」の答えになること、エラー応答の中身は `shiori_error_response` で探すこと、「同じ中身」の 3 つの項目と数え直す時点、どちらの記録も名が `[SYSTEM]` なので `ghost_name` で絞ると出ないことである。
- すぐ下の「404 や 503 など、ほかの番号は `OK:` で答え」は、`ErrorLevel` が付くと成り立たないので、「`ErrorLevel` の付かない」を足した。
- ツールの定義の文（`crates/areka-mcp`）はエラー応答の条件を書いていないので、直していない。
- テストは足していない。`query_shiori` の道は `exchange_get` → `parse_for` → `carried_reply` で、値とレベルの両方が在る応答が成功になることは `carried_reply_keeps_the_status_and_headers_beside_the_get_judgment` が、`parse_for` が記録を 1 行だけ書くことは `get_uses_the_value_beside_an_error_level_only_in_the_200_range_except_204` と `a_kept_value_leaves_one_warning_with_the_level_and_the_description` が確かめている。
- 網羅台帳は変えていないので、道具は走らせていない。

## 19. areka の実機で確かめた結果（2026-12-31）

**判定: 要件のとおりに動いた。** 全部の組と、YAYA と里々の検体で、台詞と記録が要件のとおりだった。SSP との違いは 3 つ（会話中のふつうのイベントに返る空の `Value`、403・501 の `Value`、空の `ErrorLevel` の記録）で、どれも `doc/compat-architecture.md` の「SHIORI のエラー応答」の行に書いてある。403・501 の違いは本 spec の範囲外で、`tasks.md` に起票する物として書いてある。

### 確かめた条件

- `d81bc808c` のデバッグビルドの `areka.exe` を、`target\error-level-ghost\real.py` で 6 回起動した（16:24〜16:27 に 5 回、16:33 に `T24`〜`T27` のための 1 回）。根・記憶の置き場・一時フォルダは起動ごとに `target\` の下へ新しく作り、ゴーストも写しを使った。バルーンは `StayseeBalloon`。
- MCP の番号は起動ごとに空いた番号を使い、待ち受けているプロセスが自分で起こした areka であることを確かめた。台本は MCP の `sakurascript` で送った。
- 記録の段は、5 回が `info,kanade=debug,areka-shiori-host=debug`、1 回（`username` が `critical` の起動）が `RUST_LOG` なしの既定である。
- 根拠は、標準出力の記録・ログのファイル・`get_log`（`error` と `script`）・バルーンの絵の 4 つである。
- 16 章のゴーストから変えた所は 1 つで、`OnBoot` の選択肢を短い台詞に替えた。areka は起動の挨拶の間、外からの台本を受け付けないためである。
- areka に `\![timerraise]` は無いので、`T20`〜`T23` は、長い台詞の 3 行目の後に `\![raise,OnT10]`〜`\![raise,OnT13]` を書いた台本を送った。

### 組ごとの結果

「新しい記録」は `shiori_reply_with_error_level`、「今までの記録」は `shiori_error_response` である。どれも 1 つの応答に 1 行だった。「SSP との違い」の列は台詞の出方を比べたもので、記録の段は比べていない（SSP のエラーログは応答のレベルのまま残し、areka は WARN にそろえて元のレベルを欄に残す）。

| ID | 台詞 | 記録 | SSP との違い |
|---|---|---|---|
| `T00` | 再生した | なし | なし |
| `T01`〜`T06` | 再生した | 新しい記録が WARN で 1 行ずつ。`error_level` は順に `info`・`notice`・`warning`・`error`・`critical`・`fatal` | なし |
| `T07`（空） | 再生した | 新しい記録が WARN で 1 行。`error_level=""` | 台詞は同じ。SSP はエラーログに残さない（COMPAT に書いた違い） |
| `T08`（`warning` と `critical`） | 再生した | 新しい記録が WARN で 1 行。`error_level="warning\u{1}critical"` | なし |
| `T03` の 2 度目 | 再生した | 新しい記録が DEBUG で 1 行 | — |
| `T20`（会話中の `\![raise]` に空の `Value`） | 今の台詞が最後まで続いた | なし | なし |
| `T21`（同・`critical`） | 今の台詞が最後まで続いた | 新しい記録が WARN で 1 行（`OnT11`） | なし |
| `T22`（同・台詞） | 「T12 途中の台詞」と入れ替わった | なし | なし |
| `T23`（同・204） | 今の台詞が最後まで続いた | なし | なし |
| `T24`（会話中のダブルクリックに空の `Value`） | 今の台詞が 3 行目で止まり、続きも「T24 終わり」も出なかった。出た 3 行はバルーンに残った | なし | **在る**（COMPAT に書いた違い）。SSP は最後まで続ける |
| `T25`（同・`critical`） | `T24` と同じ。3 行目で止まった | 新しい記録が WARN で 1 行（`OnMouseDoubleClick`） | **在る**（同上）。`critical` の有無で動きが変わらないことは、SSP と同じ |
| `T26`（同・台詞） | `T26` の台詞が 2 行目まで出ていて、クリックの後は「T12 途中の台詞」と入れ替わった | なし | なし |
| `T27`（同・204） | 今の台詞が「T27 終わり」まで続いた | なし | なし |
| `T30`（204） | 再生しない | なし | なし |
| `T31`（204・`critical`） | 再生しない | 今までの記録が WARN で 1 行。新しい記録は無い | なし |
| `T32`（403・`ErrorLevel` なし） | **再生した** | なし | **在る**。SSP は再生しない |
| `T33`（403・`critical`） | 再生しない | 今までの記録が WARN で 1 行。新しい記録は無い | なし |
| `T34`（501・`ErrorLevel` なし） | **再生した** | なし | **在る**。SSP は再生しない |
| `T35`（501・`critical`） | 再生しない | 今までの記録が WARN で 1 行。新しい記録は無い | なし |
| `T40` | 訳を使った | なし | なし |
| `T41`（`OnTranslate`・`critical`） | 訳を使った | 新しい記録が WARN で 1 行（`OnTranslate`） | なし |
| `T50`・`username` が 204 | 既定の名前を使った | なし | なし（どちらも自分の既定の名前） |
| `T50`・`username` が 200 | 「なまえ素」を使った | なし | なし |
| `T50`・`username` が 200・`critical` | 「なまえ重」を使った | 新しい記録が WARN で 1 行（`username`） | なし |

新しい記録は、どれも `method="GET"`・`status=200`・`error_description="probe error"` だった。

### 2 度目の記録と `get_log`

- 既定の記録の段で `T03`・`T05`・`T50` を 2 度ずつ流した。標準出力にもログのファイルにも、新しい記録は `username`・`OnT03`・`OnT05` の 1 行ずつだけで、2 度目は出ていない。台詞は 2 度目も出た。
- `get_log` の `error` には、WARN の新しい記録が全部、標準出力と同じ文と欄で在った（プローブの `none` で 10 件、`critical` で 3 件、`T24`〜`T27` の起動で `T25` の 1 件、YAYA で 3 件、里々で 2 件）。DEBUG に下がった記録は、記録の段を DEBUG に開けた起動でも `get_log` に無い。

### 辞書に誤りを入れた検体

どちらもリポジトリの `vendors/sample_ghost` の書庫を `target\` に開いた写しで、辞書に誤りを足した。

| 検体 | 誤り | 台詞 | 記録 |
|---|---|---|---|
| YAYA（`konnoyayame`） | `OnFirstBoot` の中の `EVAL('1 +')` | 起動の挨拶を再生した | 新しい記録が WARN で 1 行。`critical`、説明は `yaya_bootend.dic(17) : error E0022` |
| 同 | 足した `OnProbeTalk` の中の `EVAL('3 +')`。2 度流した | 2 度とも再生した | 2 度とも WARN で 1 行ずつ |
| 同 | `OnSecondChange` の中の `EVAL('2 +')`。会話中（`Reference3` が 0）だけ、長い台詞ごとに 1 度起きる | 長い台詞は最後まで続いた | 会話の後の最初の GET（`OnSecondChange`・204）に付いて届き、今までの記録が WARN で 1 行。説明の先頭が `yaya_aitalk.dic(209)` |
| 里々（`R_POST_and_KOMAINU`） | 足した `OnProbeTalk` の中の、ジャンプの条件 `3/0`。2 度流した | 2 度とも再生した | 新しい記録が 1 度目は WARN、2 度目は DEBUG。`critical`、「式が計算不能です。 3/0」 |
| 同 | `OnSecondChange` から飛ぶ文の、ジャンプの条件 `2/0`。会話中だけ起きる | 長い台詞は最後まで続いた | 新しい記録が WARN で 1 行。`method="NOTIFY"`・`status=204` |

- **里々は、`capability` の通知で `response.errorlevel` を知らされるまで、応答に `ErrorLevel` を付けない**（里々の文書「NOTIFY の保存」と、`satori.dll` を直に呼んだ確かめ）。areka はこの通知をまだ送っていない（`shiori-capability-notify`）。里々の結果は、MCP から `\![notify,capability,response.errorlevel,response.errordescription]` を送った後の物で、今の areka だけでは里々のエラーの記録は出ない。
- **YAYA のシステム辞書は、NOTIFY の応答に `ErrorLevel` を付けない**（検体 `konnoyayame`・`claudia`・`emily4` の `OnRequest`）。会話中の NOTIFY で起きたエラーは、次の GET の応答に付く。NOTIFY の応答そのものに付いた `ErrorLevel` の記録（要件 3.6）を実機で確かめたのは、里々である。
- YAYA は起きたエラーをためて全部並べるので、同じ誤りでも説明が毎回長くなる。中身が同じにならず、2 度目も WARN になった。

### SSP との違い

- `T32`・`T34`: 403 と 501 で `ErrorLevel` が無く `Value` が在る応答を、areka は再生し、SSP は再生しない。本 spec の前から在る動きで、`design.md` の Non-Goals が「今のまま再生する」とした物である。`doc/compat-architecture.md` の「SHIORI のエラー応答」の行に書き、`tasks.md` に、完了時の棚卸で起票する物として書いてある。
- `T24`・`T25`: 会話中のふつうのイベント（`OnMouseDoubleClick`）に空の `Value` が返ると、areka は今の台詞を空の台本と入れ替え、SSP は今の台詞を続ける。17 章ではコードを読んだ結論だったが、実機で確かめた。標準出力に `steady_talk_replace`（`origin="OnMouseDoubleClick"`）が出て、約 2 ms 後に会話が終わっている。`T27` では入れ替えの記録が無く、台詞が続いたので、クリックそのものが台詞を止めたのではない。
- `T07`: 空の `ErrorLevel` を、areka は記録し、SSP はエラーログに残さない（COMPAT に書いた違い）。

### 初めの起動でダブルクリックを送れなかった訳

`dclick.py` は、押す位置の窓が自分の起こした areka の物でなければ押さない。16:24 の起動では `T24` で、位置の窓がデスクトップ（`explorer.exe`）だと分かり、何も押さずに止まった。areka の窓は、カーソルが絵の上に在る間だけ `WS_EX_TRANSPARENT` を外す（`doc/click-through.md`）。`dclick.py` はカーソルを動かす前に位置の窓を調べていたので、背面の窓が返った。先にカーソルを動かし、窓が areka の物に替わるのを 1 秒まで待ってから押す形に直した。替わらなければ押さない。直した後の 16:33 の起動では、4 回とも送れた。
