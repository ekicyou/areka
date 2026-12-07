# ギャップ分析: log-history-byte-cap

> 対象: `.kiro/specs/log-history-byte-cap/requirements.md`（要件 1〜5）と今のコード（2026-12-07・ブランチ `claude/kiro-start-log-history-byte-cap-c5e2cb`・`f68de2e0d`）。
> コードは定義の名前（型名・関数名・定数名＋ファイルパス）で指す。決めは書かず、設計の段で選ぶ案と論点を並べる。

## 1. 分析の要約

- **変える所は 1 ファイルに閉じる**: 記録を置き場へ入れる口は `History::push`（`crates/areka-session/src/log_history.rs`）の 1 か所だけで、`rows` は非公開。`record`・`HistoryLayer::on_event` はどれも `push` を通る。バイトの合計の上限・古い順に捨てる働き・`label`/`name` の切り詰めを `push` に足せば、要件 2.4 の「どの口でも」を 1 か所で満たせる。
- **今の本文の上限は、握る大きさの上限になっていない（要件 1.8 の穴・既存の不具合）**: `draft` は `body.truncate(cut)` の後に印を `push_str` するだけで、`String` の確保（capacity）を縮めない。`truncate` は capacity を保つので、1 MB の本文は 4,096 字に切られても約 1 MB を握ったまま置き場に残る。`body_text` の `format!("{m}{rest}")` も伸ばしながら確保するので、切らない本文でも capacity が len の最大約 2 倍になりうる。brief と requirements の「コードが許す最大 約 78.7 MB」は len で数えた値で、capacity で数えると本文にも上限が無い。
- **`since_id`・「いま最後に振った番号」との関係は壊れにくい**: 捨てるのは同じ種類の列の先頭からだけで、列の中の番号は昇順、`last_id` は `push` の先頭で増えるだけで捨てる働きと無関係。`get_log` の `answer` は `r.id > since` で絞るだけなので、捨てた後も「残っている後の記録は欠けない」が成り立つ。1 件の最大（3 × 16,399 ＝ 49,197 バイト）が上限 2 MiB より十分小さいので、積んだばかりの記録が捨てられることは無い。
- **案は 3 つ**: A＝`push` の中で全部やる（最小）、B＝上限つきの列を新しい型・新しいファイルに出す、C＝`draft` で切って `push` は安全網（切り詰めと確保の縮めを排他の外へ寄せる）。どれも規模 S・危険 Low。
- **調べが要る点**: `String::shrink_to_fit` の後に `capacity() == len()` が標準ライブラリの約束として成り立つか（文書は「余りが残りうる」と書く）と、それをテストで固定する書き方。

## 2. 今の姿（調べた事実）

### 2.1 履歴の入れ物（`crates/areka-session/src/log_history.rs`・583 行）

| 名前 | 今の働き | 要件との関わり |
|---|---|---|
| `Draft`（pub・欄も pub） | `kind`・`label: String`・`name: String`・`body: String` | テストと `kanade_fake_test_support` が直に組む。長さの上限は型では持たない |
| `draft` | `classify` → `body_text` → 本文を `BODY_CAP_CHARS = 4096` 字で `truncate`＋`TRUNCATED_SUFFIX`（` ...(truncated)`）。`label`/`name` は `&str` を `to_string()` で写すだけ（切らない） | 2.1〜2.3・1.8 |
| `body_text` | `message` の後に残りの欄を ` 名前=値` で続け、`format!("{m}{rest}")` で組む。取り決めの target のときだけ `ghost`/`label` の欄を抜いて返す | 本文の capacity の余り（1.8） |
| `Record`（pub・欄も pub） | `id`・`at: Stamp`・`kind`・`label`・`name`・`body`（どれも `String`） | 型を `Box<str>` 等へ変えると公開の形が変わる |
| `PER_KIND_CAP = 1000` | 種類ごとの件数の上限 | 1.3・1.6 |
| `History { last_id, rows: [VecDeque<Arc<Record>>; 5] }` | `push` は `last_id += 1` → その種類の列が 1,000 件なら `pop_front` を 1 回 → `push_back`。`rows` は非公開 | 1.1〜1.7・3.1 |
| `History::push`（pub） | 置き場へ入れる唯一の口 | 2.4 |
| `STORE: Mutex<History>`・`record`・`last_id`・`snapshot` | `record` は排他の中で `push`。`snapshot` は排他の中で `Arc` を写し、深い複製は排他の外 | 排他の中の仕事の量（切り詰めの走査） |
| 写しの窓（`capture_begin`〜`capture_finish`・`CapturedRecord`） | 本文を切らない別の溜まり | 範囲外（Boundary） |

1 件ごとの決まった大きさ: `Record` は 8（id）＋6（Stamp）＋1（Kind）＋72（`String` 3 つ）→ 詰めて 88 バイト、`ArcInner` の 16、`VecDeque` の枠の 8 で約 112 バイト。record.md の「112 バイト」と合う。件数の上限で種類ごとに約 0.11 MB に頭打ち（要件 1.1 の暫定の裁定 3 の前提どおり）。

### 2.2 記録を積む口（全部の呼び手）

| 口 | 呼ぶ所 | `draft` を通るか |
|---|---|---|
| `HistoryLayer::on_event` → `draft` → `record` | 本番の唯一の道（`main.rs` の `log_history::init()`） | 通る |
| `record`（pub） | `crates/areka/src/mcp/kanade_fake_test_support.rs` の `record_one`（テストの支え・`Draft` を直に組む） | 通らない |
| `History::push`（pub） | `crates/areka/src/mcp/get_log_tests.rs`（`push` 関数・`History::new()`）、`log_history_tests.rs`・`log_history_convention_tests.rs`（`draft_of`・8 スレッドの並行・毒された排他） | 通らない |

本番で `draft` を通らずに積む道は今は無い。ただし `Draft`・`record`・`History::push` は公開で、通らずに積める（要件 2.4 が「どの口でも」と求める理由）。

### 2.3 `label`・`name` の出どころ（取り決めの target の行だけ）

- `areka::log::script`: `areka_kanade::schedule::script_log::emit` が `ghost = %ghost, label = %label`。`label` は `event_label`（`Ghost:<イベント名>`・イベント名は SHIORI のイベントの ID で、MCP の `raise_event` や SSTP から外が決められる）、`SSTP_SEND_LABEL`、`PLAIN_LABEL`。`ghost` は `KanadeConfig::ghost_name`（ゴーストの `descript.txt` の名）。
- `areka::log::error`: `areka-session` の `reload.rs`（`ghost = %ghost`・7 か所）、本体の `mcp/reload.rs`（`ghost = %resolve::listed_value(ghost)`）、`readme/opener.rs`、`areka-sakura` の `strict.rs`（`ghost = ghost`・`&str` のまま＝`record_str` で生の値）。`label` を書く行は script の 1 本だけ。
- ほかの行は `Kind::default_label`・`Kind::default_name` の既定の語（`&'static str` から写すので短い）。
- 外から長さを決められるのは、イベント名（`label`）とゴーストの名（`name`）。どちらも長さの上限が無い。

### 2.4 `get_log` と「いま最後に振った番号」

- `crates/areka/src/mcp/get_log.rs` の `answer`: 種類 → `ghost_name`（`r.name == listed_value(ghost)` の完全一致）→ `since_id`（`r.id > since`）→ `max_count` の順で絞る。`rows_of` は `log_history::snapshot`（深い複製）。
- `last_id` を読む呼び手: `crates/areka/src/mcp/reload.rs`（`answer` に `log_history::last_id` を渡す）、`crates/areka/src/mcp/sakurascript.rs`（strict 真のとき `last_id`）。テストは `raise_event_tests.rs`・`sakurascript_tests.rs` が `last_id()` を前後で読む。
- `last_id` は `push` の先頭で 1 増えるだけで、捨てる働きとは独立。捨てるのは列の先頭だけ。→ 要件 3.1・3.2・3.4 は、捨てる働きを「同じ種類の列の先頭から」に限れば今の構造のまま満たせる。

### 2.5 テストの今

- `log_history_tests.rs`（755 行）: 振り分け・`draft`・本文の 4,096 字の境（`body_is_cut_after_4096_chars_counting_characters`）・入れ物（番号・件数の上限で最古を捨てる `over_cap_drops_only_the_oldest_of_that_kind_and_ids_continue`）。
- `log_history_convention_tests.rs`（344 行）: 現地時刻・8 スレッドの並行・毒された排他・フィルタの答え・**取り決めの文書の表と `RULES` の一致**（`<!-- log-rules:begin -->`〜`end` の目印の間を読む先例がある）。
- `log_history_capture_tests.rs`（91 行）: 写しの窓。
- 本体の `get_log_tests.rs`: `History::new()` に 10 件を積み、`answer` を手元の写しで呼ぶ（置き場を共有しない）。
- テストの子モジュールは `log_history` の非公開の欄（`rows` など）を直に読める。

### 2.6 取り決めの文書（`doc/ssp-mcp/log-convention.md` §5）

今は「件数の上限: 種別ごとに 1,000 件」「本文の上限: 4,096 文字」「`RUST_LOG` と独立」「通し番号」「時刻」の 5 行。バイトの合計の上限と `label`/`name` の上限の行が無い。§3 の `ghost` の欄の説明（`ghost_name` の完全一致）にも長さの話は無い。上限の値を文書とコードで突き合わせるテストは無い（規則の表には先例あり）。

## 3. 要件と今の資産の対応（ギャップ）

| 要件 | 今ある資産 | ギャップ | 印 |
|---|---|---|---|
| 1.1 種類ごとのバイトの合計 ≤ 2 MiB | `History::rows`（種類ごとの列） | 合計を数える欄・上限の定数が無い | Missing |
| 1.2 超えたら最古から捨てる | `push` の `pop_front`（件数だけ・1 回だけ） | 「上限の内に収まるまで繰り返す」働きが無い | Missing |
| 1.3 件数とバイトの両方 | `PER_KIND_CAP` | 2 つの条件を 1 つの捨てる繰り返しにまとめる | Missing |
| 1.4 積んだ記録は捨てない | 1 件の最大は 49,197 バイト（2.x の切り詰めの後） | 2.x の切り詰めが入るまでは、長い `label`/`name` の 1 件が 2 MiB を超えうる＝2.x が前提 | Constraint |
| 1.5 他の種類を変えない | 列は種類ごとに独立 | 合計の欄も種類ごとに持つ必要 | Missing（小） |
| 1.6 ≤ 2,097 バイト/件なら 1,000 件 | 2,097 × 1,000 ＝ 2,097,000 ≤ 2,097,152 | 境の確かめのテストだけ | Missing（テスト） |
| 1.7 捨てる働きがログを出さない・番号を進めない | `push` は tracing のマクロを呼ばない | 足す繰り返しにも tracing を入れない（排他の中で tracing を呼ばない今の約束とも一致） | Constraint |
| 1.8 握る大きさ ≤ 数えたバイト数 | 無し | **`draft` の `truncate` が capacity を残す・`format!` の伸びの余り・直に積む `Draft` の任意の capacity**。縮め方と、その固定のしかたが要る | Missing・Research Needed |
| 2.1・2.2 `label`/`name` を 4,096 字＋印 | 本文の切り方（`draft` の中に直書き） | 切る処理を 3 つの欄へ当てる形に出す | Missing |
| 2.3 本文の上限は今のまま | `BODY_CAP_CHARS`・`TRUNCATED_SUFFIX` | 無し（共通の切る処理へ移すなら、既存テストで同じ結果を確かめる） | — |
| 2.4 どの口でも当てる | `push` が唯一の入口 | `push` で当てる（または `draft` と `push` の両方） | Missing |
| 2.5 ≤ 4,096 字は変えない | — | 境のテスト。4,096 字を超える名のゴーストは `ghost_name` で当たらなくなる（要件の範囲の外の端） | Constraint |
| 2.6 スカラー値で数え 1 字を割らない | 本文は `char_indices().nth(BODY_CAP_CHARS)` で切っている | 同じ方式を使い回せる | — |
| 3.1〜3.4 番号と `since_id` | `last_id`・`get_log::answer` | 捨てるのを列の先頭だけに限れば変更不要 | — |
| 3.5 既存テストを期待を変えずに通す | 上の 2.5 の各テスト | 既存の `draft_of` 等の記録は小さいので件数の上限だけが効き、期待は変わらない見込み | — |
| 4.1〜4.7 決定論テスト | `History::new()` を手元で作る形（置き場を共有しない） | 新しいテストの一式 | Missing |
| 4.8 1 ファイル 1,000 行 | `log_history_tests.rs` が 755 行 | 足すと 1,000 行に迫る→兄弟の新しいテストファイル（`log_history_convention_tests.rs` 等の先例どおり `#[path]` で）が要る見込み | Constraint |
| 5.1〜5.2 文書の §5 | §5 の 2 行 | 行の書き足し | Missing |
| 5.3 文書とコードの値の一致 | 規則の表の一致テストの先例 | 値の突き合わせを人手で保つか、テストで固定するか | Unknown（設計の決め） |

## 4. 実装の案

### 案 A: `History::push` の中で全部やる（今の部品を伸ばす）

- `History` に種類ごとの合計 `bytes: [usize; 5]`（または都度数え直し）と定数（例: `PER_KIND_BYTE_CAP`）を足す。
- `push` の先頭で `Draft` の 3 つの欄に「4,096 字を超えたら切って印を付け、確保を縮める」を当てる（本文の切り方を小さな関数に出して `draft` と共有）。
- `push_back` の後、`len > PER_KIND_CAP || bytes > CAP` の間 `pop_front` して合計を引く（新しい 1 件は 1 件で上限を超えないので残る）。
- テストは兄弟の新しいファイル、文書は §5 の行足し。
- ✅ 入口が 1 つなので要件 2.4 が構造で満たされる。差分が最小（1 ファイル＋テスト＋文書）。
- ❌ 切り詰めの走査（最大 3 × 4,096 字）と確保の縮め（再確保）が `STORE` の排他の中で走る。今の約束（排他の中で tracing も呼び手の処理も走らせない）は破らないが、排他の中の仕事は増える。`byte len ≤ 4,096` なら字数も ≤ 4,096 なので走査を省ける近道で、普段の費用はほぼ 0 にできる。

### 案 B: 上限つきの列を新しい型・新しいファイルへ出す

- 例: 「件数とバイトの上限を持ち古い順に捨てる列」の型を新しいファイルに置き、`History` はそれを 5 つ持つ。
- ✅ 捨てる規則だけを切り出してテストできる。
- ❌ 使い手は `History` の 1 か所だけ。`mcp-user-response` は brief で「`log_history.rs` を使い回さず写す（`areka-input` に置く）」と決めているので、共有の部品にはならない。`windows-rs-migration` が後でこのファイルを書き換えるとき、新しいファイルも見る範囲に入る。抽象を足す理由が今は無い。

### 案 C: 切り詰めは `draft` で・`push` は安全網（混合）

- `draft` では `&str` のまま先頭 4,096 字の切れ目を探し、切った分だけを写して `String` を作る（大きな文字列を一度丸ごと写さない・確保が最初から len ちょうど）。本文は組んだ後に切るので、切ったら作り直すか縮める。
- `push` は「4,096 字を超えていれば切る」「capacity が len より大きければ縮める」を安全網として持つ（直に積む口のため・要件 2.4）。`draft` を通った記録は近道で素通りする。
- ✅ 本番の道では切り詰めと確保が排他の外で済む。長い `label`/`name` を一度丸ごと写す無駄も省ける。
- ❌ 同じ規則が 2 か所に出る（共通の小さな関数 1 つにすれば済む）。案 A より差分が少し増える。

### バイトの数え方と確保の縮め方の選択肢（案に共通）

| 論点 | 選択肢 | 見立て |
|---|---|---|
| 合計の持ち方 | ① 種類ごとの欄 `bytes` を `push`/`pop_front` で足し引き ② 積むたびに列を数え直す（最大 1,000 件 × 3 の `len()`） | ① は O(1)・足し引きの漏れが危険。② はずれようが無いが排他の中で毎回 1,000 件を歩く。テストで「積むたびに数え直した値 ≤ 上限」を見れば ① のずれは捕まる |
| 数える値 | `len()`（UTF-8 のバイト数）・縮めた後なら `capacity()` と同じ | 要件 1.1 は len。1.8 は capacity を len に揃えることで満たす |
| 確保の縮め方 | ① `String::shrink_to_fit` ② 切った部分から `String` を作り直す（`to_string()`／`String::from`） ③ 欄の型を `Box<str>`／`Arc<str>` に変える | ③ は `Record`・`Draft` の公開の形が変わり、`get_log.rs` の `render`・`get_log_tests.rs`・既存テストの比較（`label: "SSTP".to_string()`）まで波及するので範囲（`get_log` の形は範囲外）と合わない。①② は形を変えない |
| 確保器の余り | ヒープの塊の頭・粒度の丸め | 1 件ごとに決まった大きさに近く、件数の上限で頭打ち。「数えたバイト数」に入れるかは要件 1.1 の暫定の裁定 3（入れない）のとおり |

### `since_id` と捨てる順の論点

- 捨てる繰り返しを「`push_back` の後に先頭から」にすると、新しい 1 件が最後に残ることが構造で決まる（列の長さ 1 では止める守りを入れれば、上限の値をどう変えても新しい 1 件は残る）。
- 「先に捨ててから積む」でも同じ結果になるが、新しい 1 件の大きさを先に足して比べる式が要る。
- どちらでも、捨てるのは同じ種類の列の先頭だけなので、番号の昇順と `last_id` は変わらない。

## 5. 規模と危険

- **規模: S（1〜3 日）** — 触る本番のファイルは `log_history.rs` の 1 本（`push`・`draft` と定数 1 つ・欄 1 つ）。ほかは兄弟のテストと文書の行。依存の追加も `windows` の新しい呼び出しも無い。
- **危険: Low** — 今の形（種類ごとの列・先頭から捨てる・入口 1 つ）を伸ばすだけ。`get_log` と `last_id` の呼び手は触らない。残る不確かさは 1.8 の固定のしかた（下の調べ）だけ。

## 6. ウェーブ C36 の兄弟と触るファイル

| spec | 状態 | `log_history.rs` との関わり |
|---|---|---|
| `idle-alloc-churn`（C36 ①） | 進行中 | roadmap の約束で `log_history.rs`・`draw_metrics.rs` に触らない。重なり無し |
| `mcp-user-response`（C36 ⑥） | 進行中 | brief で「`log_history` と同じ型」を手本にするが、`log_history.rs` は使い回さず `areka-input` に写し、バイトの上限は自分の要件で決める・時刻に `GetLocalTime` を使わない。ファイルは重ならない。手本の形（どこで切る・どう数える・どう捨てる）は本 spec の設計の後に固まるので、向こうの設計が先に進むと上限の無い形を写しうる（伝え方は議題） |
| `audit-app-leftovers` | brief だけ（C36 の外） | 同じファイル（`UNKEPT_TARGETS`・`snapshot` の順のテスト）。後から来る側が rebase で合わせる |
| `clippy-199-lints` | brief だけ（C36 の外） | `log_history.rs` に lint の直しがある（areka-session の 16 件の一部）。同上 |
| `windows-rs-migration`（C37） | 本 spec の後 | `GetLocalTime` の書き換えでこのファイルを触る。本 spec は `windows` の新しい呼び出しを足さない（どの案でも足さない） |

## 7. 設計の段への申し送り

### 7.1 設計で決める点（議題の候補）

1. **切り詰めと確保の縮めをどこで当てるか**: 案 A（`push` だけ）／案 C（`draft` で切り、`push` は安全網）。排他の中の仕事の量と、差分の大きさの兼ね合い。
2. **合計の持ち方**: 種類ごとの欄で足し引き／積むたびに数え直し。
3. **確保の縮め方**: `shrink_to_fit`／切った部分から作り直す。欄の型（`Box<str>` 等）は公開の形が変わるので候補から外れる見込み。
4. **捨てる繰り返しの順**: 積んでから捨てる／捨ててから積む（新しい 1 件が残ることの示し方）。
5. **要件 5.3 の固定のしかた**: 文書の値とコードの定数を人手で揃える／規則の表と同じく目印を置いてテストで突き合わせる（先例あり）。
6. **テストの置き場**: `log_history_tests.rs`（755 行）に足すか、兄弟の新しいファイル（`#[path]` の 1 行）に出すか。
7. **本文の既存の穴（`truncate` が capacity を残す）の扱い**: 要件 1.8 がこれを含む読み方でよいか。requirements の「コードが許す最大 約 78.7 MB」は len で数えた値で、capacity で数えると本文だけでも上限が無い（要件の Introduction の書き方を直すかは要件ディスカッションの判断）。
8. **`mcp-user-response` への伝え方**: 本 spec の設計で決まった「切る所・数え方・捨て方」を、向こうの brief へ申し送るか（同じウェーブで並走中）。
9. **4,096 字を超える名のゴースト**: 記録の `name` は切られ、`get_log` の `ghost_name`（`listed_value` の全長）とは一致しなくなる。実際の名では起きないが、§3 の文書に書くかどうか。

### 7.2 調べが要る点（Research Needed）

- **`String::shrink_to_fit` の後の `capacity() == len()`**: 標準ライブラリの文書は「確保器によっては余りが残りうる」と書く。今の `Global`（Windows の `System`）では `realloc` で len ちょうどになり `capacity()` は求めた値を返す見込み。テストで `capacity() == len()` を固定してよいか、`capacity() <= len()`（＝等しい）を確保器に依らずに言える書き方があるかを設計で確かめる。
- **一時の写し**: `snapshot` は種類の列を丸ごと深く複製する（上限の後は最大約 2 MiB＋決まった部分）。`Fields` の訪問は文字列の欄を `{:?}` の形と生の値の 2 つで持つ（長い台本は一時に 2〜3 倍）。どちらも溜まりではなく範囲外（記録を積む側・`get_log` の形）だが、要件 1.1 の「履歴の大きさ」に一時の写しを含めないことを設計の文で明らかにしておくとよい。
- **捨てた記録を `snapshot` が握っている間**: `Arc` を写した直後に捨てられた記録は、写しが落ちるまで生きる（瞬間的に上限を超える）。溜まらないので害は無いが、「握る大きさ」の数え方の外であることを設計で書くか。

## 8. 次の段

- 要件ディスカッション（`/kiro-requirements-discussion log-history-byte-cap`）で 7.1 の議題（とくに 1・7・8）を扱い、その後 `/kiro-design log-history-byte-cap` へ進む。（設計の段の決めは §9）

## 9. 設計の段の調べと決め

### 9.1 要約

- **Discovery Scope**: Extension（既存の `History` の入口 1 か所を伸ばす）。discovery は light。依存の追加 0・外部の調べは標準ライブラリの文書と実装の読みだけ。
- **Key Findings**:
  - `String::shrink_to_fit` の文書は「容量を長さに合わせて縮める」と書き、例で縮めた後の `capacity()` が長さと等しいことを確かめている。`Vec` の文書は「`capacity()` は求めた容量以上・確保器が渡した大きさ以下」を約束する。→ 1.8 の固定は `capacity() == len()` で書ける（確保器の内側の丸めには依らない）。
  - 本文の切り方（`char_indices().nth(4096)` → `truncate` → 印）は冪等で、同じ関数を `draft` と `push` の両方に当てても結果が変わらない。→ 切る所を 2 つの口に置いても規則は 1 つで済む。
  - 1 件の最大（3 × 16,399 ＝ 49,197 バイト）≤ 2 MiB はコンパイル時の `assert!` で縛れる。→ 「積んでから捨てる」繰り返しが新しい記録に届かないことが構造で決まり、長さ 1 の守りは要らない。

### 9.2 調べの記録: `String::shrink_to_fit` の容量の約束（§7.2 の解決）

- **Sources Consulted**: ツールチェーンの標準ライブラリのソース（rustc 1.100.1 の `library/alloc/src/string.rs` の `String::shrink_to_fit`、`library/alloc/src/vec/mod.rs` の `Vec` の Guarantees の節と `Vec::shrink_to_fit`、`library/alloc/src/raw_vec/mod.rs` の縮め）。
- **Findings**:
  - `String::shrink_to_fit`: 文書は「この `String` の容量を長さに合わせて縮める」。例は `reserve(100)` の後に縮め、`assert_eq!(3, s.capacity())`。
  - `Vec::shrink_to_fit`: 「確保器しだいで、縮めた後も余りが残りうる（`with_capacity` と同じく）」と書く。
  - `Vec` の Guarantees: `with_capacity(n)` 等は「ちょうど n 要素ぶんの大きさを確保器へ求め、ほかの大きさ（2 の冪への丸めなど）は求めない」。「`capacity()` は求めた容量以上で、確保器が実際に渡した大きさ以下を返す」。
  - 実装: 縮めは確保器の `shrink` を求めた大きさで呼び、容量には求めた値を記す（確保器が大きめに返しても、記すのは求めた値）。`capacity() > len` のときだけ縮める。
- **Implications**:
  - 本 spec は「握る大きさ」を、確保器へ求めた大きさ（＝`capacity()`）で数える。確保器の内側の丸め・塊の頭は、要件の裁定 3 と同じく 1 件ごとに決まった大きさに近い部分として数えない。
  - テストの書き方は `capacity() == len()`。根拠は `String` の文書の約束（長さに合わせる）で、確保器の振る舞いには依らない。`Vec` の文書の「余りが残りうる」は確保器が渡した余りの話で、`capacity()` の値の上限は「渡した大きさ以下」としか言わないため、将来の標準ライブラリが確保器の余りを `capacity()` に映すように変わると赤になりうる。そのときは 1.8 の数え方（求めた大きさ）を守る別の確かめへ移す（議題 1）。
  - `Box<str>` に替える案は `capacity()` の約束に頼らずに済むが、`Record`・`Draft` の公開の形が変わり `get_log.rs` の `render`・既存テストの比べまで波及するので採らない（§4 の表のとおり）。

### 9.3 7.1 の論点への決め

| # | 論点 | 決め | 理由 |
|---|---|---|---|
| 1 | 切り詰めと縮めをどこで当てるか | `draft` で 3 つの欄に `fit_text`（排他の外）、`push` でも 3 つの欄に `fit_text`（どの口でも＝2.4） | `fit_text` は冪等なので 2 か所でも規則は 1 つ。本番の道では排他の中の `fit_text` は比べるだけになり、直に積む口は `push` が守る |
| 2 | 合計の持ち方 | 種類ごとの欄 `bytes: [usize; 5]` を足し引き | O(1)。足し引きの漏れは、テストが毎回列から数え直して `bytes` と比べて捕まえる |
| 3 | 縮め方 | `String::shrink_to_fit`（`fit_text` の最後で毎回。余りが無ければ何もしない） | 公開の形を変えない。文書が長さに合わせることを約束する |
| 4 | 捨てる順 | 積んでから、件数かバイトが上限を超える間、先頭から捨てる | 1 件の最大 ≤ 上限をコンパイル時に確かめるので、新しい記録は必ず残る。`pop_front` の `None` は `break` で抜け、パニックの道を足さない |
| 5 | 5.3 の固定 | 文書の §5（「## 5.」〜「## 6.」の前）に、定数を 3 桁区切りにした数と印が書かれていることをテストで確かめる。目印のコメントは足さない | 規則の表の一致のテストと同じファイルに置ける。値を変えて文書を直し忘れると赤になる |
| 6 | テストの置き場 | 新しい兄弟 `log_history_cap_tests.rs`（`#[path]`・子モジュール `cap_tests`）。`since_id` は `get_log_tests.rs`（本物の `answer` を通す）。文書の一致は `log_history_convention_tests.rs` | `log_history_tests.rs` は 755 行で、足すと 1,000 行に迫る（4.8） |
| 7 | 本文の既存の穴 | 1.8 に含めて直す（`fit_text` の縮めで本文も `capacity() == len()`） | 要件 1.8 の文言が本文を含む |
| 8 | `mcp-user-response` への伝え方 | 設計の確定時に、切る所（下書きを作る口と積む口の両方・冪等）・数え方（3 つの欄の UTF-8 の長さの和・種類ごとの欄で足し引き）・縮め方（`shrink_to_fit`）・捨て方（積んでから先頭から）・1 件の最大のコンパイル時の確かめ、を伝える | 要件の裁定 7 |
| 9 | 4,096 字を超える名のゴースト | §5 に書く（5.2 が「同じ節に」と求める）。§3 には足さない | 要件 5.2 |

ほかの決め:
- `BODY_CAP_CHARS` を `TEXT_CAP_CHARS` へ改名する（本文・表示の語・名の 3 つに当てるので、本文だけの名は中身と合わない）。既存のテスト 2 ファイルの識別子が 1 か所ずつ変わるが、期待は変えない。
- `Record::counted_bytes`（`pub(crate)`）を積む時と捨てる時の両方で使い、数え方を 1 か所にする。

### 9.4 Synthesis

- **Generalization**: `label`・`name`・本文の上限は同じ規則の 3 つの当て先なので、1 つの関数 `fit_text` と 1 つの定数 `TEXT_CAP_CHARS` にまとめた。件数の上限とバイトの上限は 1 つの捨てる繰り返しの 2 つの条件にまとめた。
- **Build vs. Adopt**: 上限つきの列のクレートは入れない（依存の追加は禁止・必要な働きは `VecDeque` と数行）。確保の縮めは標準ライブラリの `shrink_to_fit` を使う。
- **Simplification**: 上限つきの列の新しい型・新しいファイル（§4 の案 B）は作らない（使い手が `History` の 1 か所だけで、`mcp-user-response` は写して持つので共有しない）。長さ 1 の守りはコンパイル時の確かめで置き換えた。文書の目印のコメントは足さず、節の見出しで読む。

### 9.5 Risks & Mitigations

- `bytes` の足し引きの漏れ — テストが積むたびに列から数え直して比べる。
- 将来の標準ライブラリで `capacity()` が確保器の余りを映すようになる — `capacity() == len()` の試験が赤で知らせる。そのときは 1.8 の数え方を守る別の確かめへ移す（議題 1）。
- `draft` の `label`・`name` の切り詰めで、4,096 字を超える名のゴーストが `ghost_name` で当たらなくなる — 実際の名では起きない。文書 §5 に書く。
- `windows-rs-migration` がこのファイルを書き換える — 上限の部分は `windows` に触れず、兄弟のテストが形を見張る。

### 9.6 参照したスキルと規則

- `kiro-spec-design` の規則（`design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）とひな形（`.kiro/settings/templates/specs/design.md`・`research.md`）。
- コードの下書きは CLAUDE.md の `## Comments` の決まりに従う（なぜだけを書く・spec や要件番号を書かない・`///` の 1 行目は日本語）。ほかの領域のスキル（UI・アクセシビリティ等）は当てはまらない。
