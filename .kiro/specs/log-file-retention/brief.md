# Brief: log-file-retention

> 起票: 2026-12-13（`/kiro-discovery`・開発者の頼み）。区分 A。下の「決まったこと」は開発者が承認した。

## Problem
areka のログはどこにも残らない。リリース版は画面なし（`windows_subsystem = "windows"`）で起動するので、ふつうに起動すると標準出力の行は捨てられる。利用者の手元で不具合が起きても、areka が終わった後には調べる材料が無い。ファイルに残すなら、溜まり続けないように古いものを消す決まりも要る。

## Current State
- ログの出口は `crates/areka-session/src/log_history.rs`（765 行）の `init()`。積みは `layers_on` が作る 3 層＝標準出力（`RUST_LOG`・未設定か不正なら info）・履歴（MCP の `get_log` が読むメモリ上の控え・件数とバイトの上限つき・`RUST_LOG` と独立）・写し。ファイルへ書く層は無い。
- 全体は購読者 `Marked` が包み、層の中にいる間はスレッドに印が立つ（`inside_layers()`）。panic の受け手はこの印を見て、同じ層へ入り直さない。
- `main.rs` の順は `panic_report::install()` → `log_history::init()` → 起動オプションを読む → `--help`・`--offline-dump` の早い戻り → `readonly::engage()` → 起動の解決。**ログを据える時点では、読み取りだけの起動かも、記憶の置き場も、まだ決まっていない。**
- 記憶の置き場は `default_app_profile_dir()`（`profile\areka`）。zip 版は exe の隣、winget 版は `%LOCALAPPDATA%\areka` の下、環境変数 `AREKA_PROFILE_DIR`・`AREKA_USER_ROOT` で変わる（`crates/areka-user-data/`）。
- areka 全体の値を覚える場所は在る＝sylphya の App の層（`profile\areka\sylphya.sqlite`）。鍵の表は `crates/areka-sylphya/src/keytable.rs` の `KEY_TABLE`。`areka.*` の覚える鍵は「名前では書けない」（`FixedWriterOnly`）が既定で、`areka.alias.*` だけは MCP の `set_property` が専用の道（`crates/areka/src/mcp/set_property.rs` の `alias_spec`・値の検査つき）で書く。
- 利用者が手で編集する設定ファイルと設定画面は無い（`reactor-settings-window` が作る）。
- ログのファイルを扱うクレート（`tracing-appender`）と、日付のクレートは依存に無い。地方時は `log_history.rs` が `GetLocalTime` で取っている。

## Desired Outcome
- areka をふつうに起動するだけで、`profile\areka\logs\` に 1 日 1 ファイルのログが残る。
- 指定した日数より古いログは自動で消える。指定が無ければ 7 日。
- 日数は覚えられ、次の起動でも効く。

## 決まったこと
1. **日数の置き場**: sylphya の App の層に鍵を 1 つ足す（名前の案 `areka.log.keepdays`）。無ければ 7 日。当面の入口は MCP の `set_property`。設定画面ができたら項目を足す。
2. **ログの置き場**: 記憶の置き場の下の `logs\`。1 日 1 ファイル、名前に日付を入れる（例 `areka-2026-12-13.log`）。
3. **消し方**: 起動時と日付が変わったとき。ファイル名の日付で判断し、自分の名前の形に合わないファイルには触らない。
4. **書く量**: 標準出力と同じ（`RUST_LOG`・無指定なら info）。
5. **読み取りだけの起動**（`--option readonly`）: 書かない・消さない・フォルダも作らない。
6. **範囲外**: 設定画面の項目・`%TEMP%` の panic の知らせ・開発の道具の `impl-watch.log`。

## Approach
標準ライブラリだけで、`log_history` の積みにファイルへ書く層を 1 つ足す。置き場と読み取りだけかが決まる前の行は短い控えに持ち、決まったところでファイルへ流すか捨てる。日数の鍵は起動の後で読めればよい（書き始めるのに日数は要らない・消すときにだけ要る）。

採らなかった案:
- **設定ファイルを新しく作る**: `reactor-settings-window` が決める置き場と形を先取りする。
- **環境変数だけ**: 利用者に扱いにくく、設定画面からも変えられない。
- **`tracing-appender` を足す**: 古いものを消す決まりが日数でなくファイルの数で、依存を足す席も要る。採り直すなら設計の段で上流のソースを見て比べる。

## Scope
- **In**: ファイルへ書く層・置き場の決まる前の行の扱い・日付の切り替わり・古いログを消すこと・日数の鍵と `set_property` での読み書きと値の検査・読み取りだけ／`--help`／`--offline-dump` の扱い・書けないときの扱い・利用者向けの説明（`dist/README.txt` にログの場所と日数の変え方）・`doc/ssp-mcp/areka-tools.md` の `set_property` の答えの表・`.kiro/steering/logging.md`・決定論テスト。
- **Out**: 「決まったこと」6・中継（`areka-mcp-bridge`）と 32 ビットの助けのプロセスのログ・ログを圧縮すること・画面でログを読むこと・ログを外へ送ること。

## Boundary Candidates
- ファイルへ書く層（書く・日付で切り替える）。
- 消すものを選ぶ純粋な関数（名前の並び・今日の日付・日数 → 消す名前）。
- 日数の鍵（`keytable.rs`）と、書くときの値の検査。

## Out of Boundary
- 履歴の層と `get_log` の約束。
- 記憶の置き場の決め方（`areka-user-data`）。
- 設定画面の項目と areka 全体の設定のファイル（`reactor-settings-window`）。

## Upstream / Downstream
- **Upstream**: ✅ `user-data-root`・✅ `readonly-mode`・✅ `panic-report-log-reentry`。未着地の前提は無い。
- **Downstream**: `reactor-settings-window`（日数の項目を後から足せる）。

## Existing Spec Touchpoints
- **Extends**: 完了 `panic-report-log-reentry`（`Marked` の包みの中に層を足す）。
- **Adjacent**: `double-boot-guard`（入るまでは同じ置き場に 2 つの areka が立つ＝同じファイルへ 2 つのプロセスが書く）・`audit-app-leftovers`（`log_history` のテストと `UNKEPT_TARGETS`）。

## Constraints
- ログの失敗で areka を止めない。書けない・消せないときは標準出力と履歴へ 1 回だけ知らせ、毎行くり返さない。ファイルの層の中から `tracing` を呼ばない。
- 落ちる直前の行が残ること（溜めてから書くなら、panic と終了のときに出し切る道を持つ）。
- 描画のスレッドをファイルの書き込みで待たせない工夫が要るかは、測ってから決める。
- 読めない値の日数で全部消さない。値が壊れていれば 7 日として扱い、記録する。
- 依存は足さない。メッセージボックスは使わない。テストの置き場は `target\` の下だけ。

## 起票の見積もり（main `12d40bd9a`）
- **触るファイル**: `crates/areka-session/src/log_history.rs`（765）と、書く層・消す関数の新しいファイルと兄弟のテスト・`crates/areka/src/main.rs`（703・置き場が決まった後の 1 か所）・`crates/areka-sylphya/src/keytable.rs`（と要れば `persist/mod.rs`）・`crates/areka/src/mcp/set_property.rs`・`doc/ssp-mcp/areka-tools.md`・`dist/README.txt`・`.kiro/steering/logging.md`。
- **規模**: S〜M（6〜10 タスク）。
- **先に要るもの**: なし。
- **同じウェーブに置けない**: `main.rs`（`double-boot-guard` ほか）・`keytable.rs`（`shell-balloon-scale-setting`）・`log_history.rs` を触る spec。
- **優先度の区分**: A。**要件定義のモデル**: Opus。
- **先に測ること**: ふつうに 1 日動かしたときの info のログの量。10 分ほどの走りから見積もる（まだ測っていない）。
- **議題**（答えで作業が変わるものだけ）:
  1. 1 日のファイルの大きさの上限: 測った量が小さければ置かない。大きければ上限と、越えたときの扱いを決める。
  2. 日数の数え方と範囲: 推し＝今日を含めて N 日ぶんを残す・1 以上の整数だけを受ける・0 と「消さない」は作らない。
  3. 日数を変えたとき: 推し＝次に消す機会（日付の変わり目か次の起動）から効く。
  4. 2 つの areka が同じ置き場で動くとき: 推し＝同じファイルへ追記で書き、行にプロセスの番号を入れて見分ける。
  5. ログに載る中身: 台本や会話の文がどこまで info に出るかを確かめ、説明書に書く。

## `settings-screen-map` の決まり（申し送り）

正本は `doc/settings-map.md`。

- 「記録を残す日数」（P29）の置き場所は、詳しい設定 › 記録。値の単位は areka 全体。地図の扱いは「後で持つ」、初めて見える段は 3。
- 食い違い: この brief は画面の項目を範囲の外に置いている。値と一緒に画面の項目も足すことを推す。足せば扱いは「持つ」になり、段は 2 になる。足すかは、この spec の要件で決める。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）

- 前提の変化: `reactor-settings-window` が着地し、設定の窓ができた（Current State の「設定画面は無い」と、Downstream・Out of Boundary の「`reactor-settings-window` が作る」は古い）。App の層の整数の値を、起動のときに読み（`crates/areka-session/src/boot_resolve.rs` の `read_app_values`）、画面で変え、共有の書きの列（`crates/areka/src/write_queue.rs`）で覚える道が、動く絵の上限 3 つ（`crates/areka/src/settings/limits_memory.rs`）で通っている。日数も同じ形に乗る。ログをファイルへ書く層は今も無い。
- 画面の項目: 上の申し送りのとおり、値と一緒に足すことを推す（置き場所の「詳しい設定 › 記録」のページ「詳しい設定」は在る）。部品は整数の欄が使えるので、`areka-reactor` に触らずに済む見込み。
- 触るファイル: `crates/areka-session/src/log_history.rs`（765）と書く層・消す関数の新しいファイル・`lib.rs`・`alert.rs`（覚える鍵の語の表に 1 行）・`crates/areka/src/main.rs`（716）・`crates/areka-sylphya/src/{keytable.rs 271, persist/mod.rs 375}`・`crates/areka/src/mcp/set_property.rs`（330）・画面も足すなら `crates/areka/src/settings/{mod.rs 518, model.rs 225}` と新しいファイル・兄弟のテスト・`doc/ssp-mcp/areka-tools.md`・`doc/settings-map.md`・`dist/README.txt`・`.kiro/steering/logging.md`。依存の足し外しは無い。
- 規模: 6〜10 タスク。画面の項目を足すと 8〜12。分割の案: なし。先に要るもの: 無し。v0.4.0 の残り 4 本とは重なり 0。
- 同じウェーブに置かない相手: `double-boot-guard`・`msix-app-identity`（`main.rs`）・`audit-app-leftovers`（`log_history.rs`）。`freeshell-install` とは、あちらが記憶の鍵を足すと `keytable.rs`・`persist/mod.rs`・`alert.rs` で重なる。`master-folder-resolve` とは、あちらが `alert.rs` の文言を触らなければ 0。
- `dist/README.txt` の行は 2026-12-24 より前に着地させる。間に合わなければ行を書かず、中身を `user-manual-book` へ渡す。
- 優先度の区分: A（開発者の頼み）。要件定義のモデル: Opus（層の積みと App の層の鍵のどちらも先例が在る）。
- 見つけた穴: 起動の順は、ログを据える → 起動の引数を読む → 読み取りだけかを決める → 置き場を決める、のまま。途中で早く戻る道（起動の失敗の告知など）でも、控えた行を捨てずにファイルへ出すかを要件で決める。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- 対象は、設定の窓に日数の項目を足すと要件で決めたとき。足さないなら関わらない。
- 設定の窓に足す項目は、題名が左・部品が右の 1 行に収める。注は、無いと困るものだけを 1 行で付ける。
- `reactor-compact-settings` より先に着手するときは、今の部品で作ってよい。設定の窓の項目は記述（`crates/areka/src/settings/model.rs`）だけを足し、寸法を持たせない。詰める作業は `reactor-compact-settings` が後から全部の項目にまとめて行う。
