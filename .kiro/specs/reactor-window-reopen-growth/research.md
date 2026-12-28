# ギャップ分析: reactor-window-reopen-growth

2026-12-28。`requirements.md`（未承認）と今のコードを突き合わせた。測りもビルドもしていない。

印の読み方:

- **【確認】** ソース・道具・外部の報告の本文を読んで確かめた。
- **【推測】** 読んだ事実から考えた。測って確かめる必要がある。

略記: `rt/` = `crates/areka-reactor/src/reactor_thread/`、`up/` = `windows-reactor-0.101.0/src/`（cargo の registry の写し）。

## 1. 要点

1. **増えの原因の有力な候補が、上流の報告に在る。** [microsoft/WindowsAppSDK#7001](https://github.com/microsoft/WindowsAppSDK/issues/7001)（2026-11-25 起票・未解決）は、`ExtendsContentIntoTitleBar = true` の窓を閉じてもタイトルバーが解放されない、という報告である。10 個の窓で private が 94 → 104 MB、ハンドルが 1 窓あたり約 56 個残る。`false` の窓ではほぼ残らない【確認】。
2. areka の文章の窓と設定の窓は、どちらもこの設定になる道を通る【確認】。1 回あたりの増え（元の測りで約 0.9〜1.2 MB）も報告の約 1 MB と近い。同じ原因かは**測っていない**【推測】。
3. areka の側には、開閉のたびに積もる持ち物は見つからなかった【確認: 読んだ範囲】。閉じた後に残るのは窓の記述で、置き換わるだけで積もらない。
4. 文章の窓と設定の窓を人手なしで何度も開閉する仕組みは無い（Missing）。作る場所は `crates/areka-reactor/examples/` が使える。
5. 記述の手放し（Requirement 5）は、窓の鍵を残したまま中身だけ軽くすれば頼みは消えない。ただし、軽くする時点を誤ると空の窓が開く（4 節）。

## 2. 有力な候補: 閉じた窓のタイトルバー

### areka がこの設定になる道【確認】

- 文章の窓（`rt/window/text.rs:550`）と設定の窓（`rt/window/settings.rs:611`）は `context.window_frame(...)` で外枠を作る。
- `window_frame` は `TitleBar` の部品を置く（`up/component/context.rs:292-302`）。
- `TitleBar` が在ると、上流は `SetExtendsContentIntoTitleBar(true)` と `SetTitleBar` を呼ぶ（`up/native/winui/window/mod.rs:624-625`）。
- 窓を閉じるとき、上流は `clear_title_bar_from_window`（同 `:641-663`）を呼ばない。呼ぶのは部品を宣言から外したとき（`up/reconcile/retirement.rs:9-19`）で、窓を閉じる道の `ComponentHost::shutdown`・`Runtime` と `WinUiAdapter` の `Drop` には無い【確認】。

### 報告の中身【確認: 本文を読んだ】

| 10 個の窓を閉じた後 | Section | DxgkCompositionObject | 全ハンドル | private |
|---|---|---|---|---|
| 開く前 | 34 | 3 | 1061 | 94 MB |
| 拡張あり（`true`） | 324 | 270 | 1713 | 104 MB |
| 拡張なし（`false`） | 35 | 2 | 1090 | 94 MB |

- 版は Windows App SDK 2.6.5。残る物は `AppWindowTitleBar` と、ボタンの描画面・入力の受け手。
- 報告者の試しでは、閉じる直前に `false` へ戻しても直らず、別の描画面が増えた。
- この原因なら、中身の無い窓・文だけの窓・字のままの説明書のどれでも同じ量が増える。元の測りの「Markdown も画像も元ではない」と合う【推測】。

### 関係する報告

- [microsoft-ui-xaml#12833](https://github.com/microsoft/microsoft-ui-xaml/issues/12833)（`Page` か `AppBar` を含む窓の `XamlRoot` が残る・2026-12-14 に閉じた）。areka の窓の宣言に `Page`・`AppBar` は見つからなかった【確認】。部品の内側に含まれるかは見ていない。
- [microsoft-ui-xaml#12832](https://github.com/microsoft/microsoft-ui-xaml/issues/12832)（窓ごとに小さい物が 1 個残る・2026-12-07 に修正済みとして閉じた）。
- 開発機には Windows App Runtime 2 の x64 が 2.3.1〜2.7.2 の 7 版在る【確認】。areka が実行時にどれを使うか、直しがどの版に入ったかは確かめていない。

### 切り分けへの影響

- **比べる段に「`TitleBar` の有無」を足すと、1 回で候補の当否が分かる。** 今の Requirement 2 の 3 段（中身の量の違い）だけでは、この候補は切り分けられない。
- **プロセスのハンドルの数も記録するとよい。** 1 回に約 56 個増えるなら、100 回で約 5,600 個になる。private の 10〜20 MB の揺れに埋もれず、管理者の権限も要らない。
- 残る物の一部はヒープの外（Section と GPU の物）に在る。ヒープの記録だけでは増えの半分を説明できず、Requirement 3.5（開発者の判断を仰ぐ）に当たるおそれがある【推測】。

### 当たっていたときの手当ての候補（どれも試していない）

| 手当て | 増え | 見た目・動き | 触る範囲 |
|---|---|---|---|
| `TitleBar` を置かず OS の題名の帯を使う | 止まる見込み | 帯の見た目が変わる（Requirement 7 と衝突） | `rt/window/` |
| 窓を閉じずに隠して使い回す | 止まる見込み | 開閉の知らせ・前面・タブの初期化を作り直す | `rt/window/`・`app.rs`。上流の公開の口に窓を隠すものは見つからなかった |
| 閉じる前に `false` へ戻す | 報告では直らない | − | − |
| 上流の直しを待つ | − | 変わらない | 版を上げたとき測り直す |

## 3. 開閉の道と、作られる物の行方【確認】

### 道

1. `Job::ShowTextWindow`（`rt/mod.rs:535-543`）→ `app::show_text_window` → `Message::ShowTextWindow`。
2. `app.rs` の `update` が `texts` へ記述を入れ、`context.show_window(id)` を呼ぶ。`view()` は一度出した窓を宣言し続ける。
3. 上流の `drain()`（`up/native/app/application.rs:315-434`）が頼みを `pending_show` に積む。窓が開いていれば前へ出し（398-401）、閉じている途中なら積んだまま待ち（402）、無ければ**その時点の** `slot.root` で開く（403-413）。
4. 閉じると `close_component_window`（`up/native/app/mod.rs:1091-1110`）が窓を表から外して部品を捨てる。

### 1 回ごとに作る物と解放

| 物 | 解放する所 |
|---|---|
| `TextWindow` の部品・コールバック | 上流が部品を捨てるとき |
| 開いている窓の控え（`text.rs:80`） | `forget`（`text.rs:89`。Esc と Drop） |
| 最小の大きさの控え（`bounds.rs:115`） | `WM_NCDESTROY`（`bounds.rs:171-173`。`reactor_window_minimum_released` を記録） |
| 焦点を合わせるタイマー | 部品を捨てるとき |
| 選択欄を包む `Border` とマウスの受け手（`window/mod.rs:35-43`） | 上流が取り消す。受け手は何も捕まえていない |
| 窓の記述 | **残る**。`app.rs` の `texts` と、上流の `WindowSlot.root`（`application.rs:27`）の 2 か所。次の記述と置き換わるので積もらない |

ソースに解放の仕組みが在ることと、実際に解放されることは別である。Requirement 2 の 4・5 の確かめは要る。

上流も `Drop` で部品・コールバック・タイマーを外している。循環した参照は、読んだ範囲では見つからなかった（`generated.rs` の全体は読んでいない）。

メニューは閉じた 1 つ分を次に開くまで持つ（`rt/menu.rs:564-565`）。土台の 1 つの窓を使い回し `TitleBar` も置かないので、2 節の候補には当たらない見込み【推測】。

## 4. 記述の手放し（Requirement 5）

**「窓の鍵を宣言に残し、中身だけ軽い記述へ替えると、出す頼みは残るか」→ 残る【確認】。** `pending_show` から消えるのは、鍵が宣言から無くなったとき（`application.rs:146`）、前へ出したとき（400）、開いたとき（413）だけである。

ただし、窓は開く時点の `slot.root` で開く。次の順になると、**軽い（空の）記述で窓が開く**【確認した作りからの帰結】:

1. 窓が閉じている途中に、出す頼みが届く（新しい記述が入る）。
2. 閉じ終わった知らせで、記述を軽いものへ替える。
3. 積んでいた頼みが処理される。

`texts` から外すだけでは足りない。描き直して `slot.root` も替えないと、上流の 2 つ目の参照が残る。

| 案 | 中身 | 長所 | 短所 |
|---|---|---|---|
| ア. 部品へ渡し切る | 窓が開いたら部品が記述を持ち、`app.rs` は手放す。閉じれば部品ごと消える | 閉じる側の処理が要らない。上の順の危険を避けやすい | 開いている窓へ届いた頼みの直後に閉じると、空で開く狭いすき間が残る。戻し方を決める必要がある |
| イ. 閉じた知らせで替える | Drop から知らせ、`app.rs` が軽い記述へ替える | 変更が小さい | 未処理の頼みが在るかを正確に数える必要がある |
| ウ. 鍵を消す | − | − | 頼みが消える（`application.rs:138-152`）。不可 |
| エ. 今のまま | Requirement 5.5 | 変更なし | 最大 192 MiB が残る |

- 案アでは、どの頼みに対する受け取りかを番号か `Rc::ptr_eq` で見分ける。
- 判断の分岐を窓なしで試せる純粋な関数に出せば、Requirement 4.7 と同じ形のテストで固定できる。
- 設定の窓の記述も同じ形で残る（`app.rs` の `settings`）。画像は持たない。

## 5. 無人で開閉する入口

| 入口 | できること【確認】 | 足りないこと |
|---|---|---|
| `AREKA_REACTOR_TRIAL`（`crates/areka/src/reactor/{env,trial}.rs`） | `cycle` は 1 項目の**メニュー**を 20 回開閉。`info`・`readme`・`settings` は窓を 10 秒おきに 2 回出す | 文章・設定の窓を閉じない。くり返さない |
| `reactor_real_run.rs`・`readme_markdown_real_run.rs` | 子の areka を起こし、記録の行を待ち、`WM_CLOSE` で閉じる | くり返しと private の記録 |
| 台本 `\![open,readme]`・`\![open,configurationdialog]` を areka の MCP で流す | 製品のままの areka で窓を出せる作り | 閉じるのは外から `WM_CLOSE`。くり返しは試していない。バージョン情報を出すタグは見つからなかった |
| `Foundation`（`crates/areka-reactor/src/foundation.rs`） | `show_text_window`・`show_settings_window`・`open`／`close`（メニュー） | 文章・設定の窓を閉じる公開の口が無い |

- 文章・設定の窓は、開くと前面になる。排他テストの机が要る。
- 閉じ方は `WM_CLOSE` と Esc で道が違う。Esc は先に `forget` を呼ぶ（`text.rs:445`）。`WM_CLOSE` なら前面でなくても閉じられる。

**メニューは本物のマウスなしで開けるか → 開ける【確認】。** `Foundation::open` で開き、マウスは動かさない。ただし**前面は取り**（`rt/menu.rs:239`・`621-629`）、閉じると戻す。このとき出るのは試し用の 1 項目のメニューである。

サムネイルは、項目を指したとき（マウスかキーの選択）に本体の側が出す。したがって、サムネイルの出る場合だけは本物のメニューが要る。キーの選択で済むかは試していない。

## 6. ヒープの記録と private の測り方

### ヒープの記録

- `tools/perf/heap-trace.ps1` は xperf を使い、管理者の権限か仲介役（`-Broker`）が要る【確認】。
- **仲介役は今この PC に登録されている**【確認: 予定のタスク `areka-heap-trace` が「準備完了」、`C:\ProgramData\areka-heap-trace\heap-trace-broker.ps1` は今の `tools/perf/` のものと同じ。最後の登録の記録は 12-24】。areka を対象にする限り、開発者の新しい操作は要らない見込み。起こしてはいない。
- 仲介役は、プロセスの名前が `areka` であることと、出力先が `\target\perf\` の下であることを検査する（`heap-trace-broker.ps1:33,47`）。**切り分けのプログラムは断られる。** 名前を `areka.exe` に変えて通すのは、管理者が置いた検査をすり抜けることになるので、開発者の了承なしに行わない。
- `heap-trace.ps1` は待機とトークの走り（13 分か 36 分）に結び付いていて、窓の開閉の走りにはそのまま使えない（Missing）。
- 仲介役の記録には `VIRT_ALLOC`（呼び出しの経路つき）も入る。Section と GPU の物は別に見る必要がある【推測】。
- 管理者の権限なしで OS のヒープを見る道具はリポジトリに無い。`crates/alloc-count-kit` は Rust の確保だけを数えるので、WinUI の側は見えない。
- 開発機には `umdh.exe`・`gflags.exe`・`cdb.exe` が在る【確認】。umdh の準備に管理者の権限が要るかは調べていない。

### private

- 今の道具は性能カウンターの `Private Bytes` を `procs.csv` へ書く（`tools/perf/invoke-perf-run.procs.ps1:198-256`）。傾きの計算は `idle_memory.py`・`talk_rig.py` に在る。
- 開閉ごとの記録なら、PowerShell の `Get-Process` の `PrivateMemorySize64` と `HandleCount` で足りる。新しい束縛も依存も要らない。

## 7. 切り分けのプログラムの置き場

- `crates/areka-reactor/examples/*.rs` は依存の見張りに触れない【確認】。`lib_tests.rs` が `windows_reactor` の綴りを見るのは `crates/areka-reactor/src` だけ（342-348）、依存の検査が読むのは根と `crates/<名>/Cargo.toml` だけ（309-319）である。
- example は `windows_reactor`・`windows_core`・`tracing` と、`areka_reactor` の**公開の口だけ**を使える。`TextWindow`・`app`・束縛・窓の控えには届かない。
- `windows-reactor` だけのプログラムは、`windows_reactor` だけを使う example として書ける（`cargo run --release -p areka-reactor --example <名>`）。`Cargo.toml` も `Cargo.lock` も変わらない。
- `App::run_component` は最後の窓が閉じると終わる。`App::run_application` と `context.show_window` で組み、窓が無い間も終わらない工夫（通知領域のアイコンなど。`application.rs:426-433`）が要る。
- リポジトリ全体の見張り（1,000 行・一時フォルダ・検体のパス・束縛の公開）は `examples/` も見る。
- **「中身の無い窓」は `Foundation` の公開の口では作れない。** 文章の窓にはタブが 1 つ以上要る。文が空のタブで代えるか、`windows-reactor` だけのプログラムの側で作る。

## 8. 10 分で 100 回の見込み（未計測）

| 内訳 | 秒 | 出どころ |
|---|---|---|
| 頼みから開くまで | 0.3〜1.7 | `readme-viewer` の `research.md` 15 節 |
| 焦点を合わせる試し | 最大 1.0 | `text.rs:111-112`（50 ミリ秒 × 20） |
| 閉じ終わるまで | 最大 0.35 | 同じ `research.md`（上限いっぱいの説明書） |
| 閉じた後の待ち | 3.0 | Requirement 1.2 |

1 回 4.5〜6 秒、100 回で 7.5〜10 分になる。固定の待ちでなく記録の行を待てば収まりそうだが、起動の時間を入れると余裕は小さい【推測】。ハンドルの数なら 20〜30 回でも差が見える見込みなので、最初の当たりはもっと短い走りで足りる【推測】。

## 9. 要件と今ある物の対応

| Req | 使える物 | 差 |
|---|---|---|
| 1 測り方 | 実機のテストの部品・`WM_CLOSE`・記録の行・`Get-Process` | **Missing**: くり返しと傾きを出す道具。**Constraint**: 机・10 分の余裕が小さい |
| 2 切り分け | `Foundation`・上流の公開の口・`reactor_window_minimum_released` | **Missing**: 切り分けのプログラム。**Missing**: `TitleBar` の有無の段。**Constraint**: 中身の無い窓は `Foundation` で作れない |
| 3 持ち主 | xperf・登録済みの仲介役・`heap-map.py` | **Constraint**: 名前が `areka` のプロセスだけ。**Unknown**: ヒープの記録で半分を説明できるか |
| 4 止め方 | − | **Unknown**: areka の側に直す所が在るか。上流なら 4.4・4.5 の記録で終わる |
| 5 記述 | `app.rs`・`text.rs` | **Missing**: 手放す仕組み。**Constraint**: 4 節の順の危険 |
| 6 設定・メニュー | 設定は文章の窓と同じ外枠。メニューは `Foundation::open` | **Unknown**: サムネイルをキーの選択で出せるか |
| 7 動きの維持 | 今の実機のテスト 3 種 | 差なし。**Constraint**: 手当てによっては見た目が変わる |
| 8 記録 | この文書・`tech.md` の版を上げる確かめ（30-34 行） | 差なし |

触ってはいけないファイル（ロードマップの C53 の約束）: `rt/{mod,menu,pointed}.rs`・`crates/areka-reactor/src/bindings.rs`・根の `Cargo.lock`。`crates/areka/src/reactor/` は触るファイルの一覧に入っていない。

## 10. 実装の進め方の案

### A. 今の筋書きを広げる

`AREKA_REACTOR_TRIAL` に、くり返し開閉する筋書きを足す。

- ✅ 製品と同じ条件で測れる。
- ❌ 一覧に無い `crates/areka/src/reactor/` を触る。上流だけの比べ（Req 2.3・2.6）ができない。測りのための道が製品に増える。

### B. `examples/` に新しいプログラムを置く

`windows-reactor` だけのもの（`TitleBar` の有無・中身の有無を引数で選ぶ）と、`Foundation` を通すものを置く。

- ✅ 土台を分けて比べられる。製品のコードも依存も変わらない。版を上げたときの測り直しに使える。
- ❌ キャラクターの描画が無く、製品そのものの値ではない。今の仲介役ではヒープの記録を取れない。

### C. 組み合わせ

B の `windows-reactor` だけのプログラムと、製品のままの areka を外から開閉する短いスクリプト（台本か筋書きで開き、`WM_CLOSE` で閉じ、private とハンドルの数を読む）。

- ✅ 切り分けと製品の前後の比べの両方ができる。areka の側は今の仲介役で記録を取れる。
- ❌ 道具が 2 つになる。MCP でのくり返しは試す必要がある。

**勧め: C。** 順は次のとおり。

1. 製品の areka で直す前の値（private とハンドルの数）を取る。
2. `windows-reactor` だけのプログラムで `TitleBar` の有無を比べる。
3. 差が出たら上流・WinUI の側として記録へ進む。出なければ、`Foundation` を通す段とヒープの記録へ進む。

記述の手放しは切り分けの結果に左右されないので、並行して進められる。

### 手間と危険

- **手間: M（3〜7 日）。** コードは小さいが、机を取る走りと比べが多い。候補が当たれば短くなる。
- **危険: 中。** 持ち主が外なら areka では止められない見込みが高く、利用者から見た増えは残る。記述の手放しには、空の窓が開く順の危険が在る。

## 11. 設計へ持ち越す調べ

1. WindowsAppSDK#7001 が areka で起きているか（`TitleBar` の有無・ハンドルの数）。
2. areka が実行時に使う Windows App Runtime の版と、12832・12833 の直しが入った版。
3. 上流の部品（`TabView`・`NavigationView` など）が内側に `Page`・`AppBar` を持つか。
4. 閉じる前に `TitleBar` を宣言から外すと増えが変わるか（報告では `false` へ戻しても直らない）。
5. 切り分けのプログラムの記録の取り方（仲介役を広げて登録し直す・umdh・ダンプ）。
6. MCP での開閉のくり返しと、キーの選択でサムネイルが出るか。
7. 案アに残る狭いすき間の戻し方。

## 12. 要件の討議で決まったこと

1. 増えの線引きは 0.2 MB/回・100 回以上・10 分以内。当たりを付ける走りは 20〜30 回でよい。30 分以内の走りは、areka の側を直したときの 1 本だけ。
2. タイトルバーの部品の有無の比べで差が消えれば、上流の報告と合わせて持ち主を決める。消えないときだけヒープの記録を取る。仲介役は広げない。
3. 持ち主が外の側なら、手当ての可否と OS 標準の帯の測り・画像を記録して終える。手当ての実装は別の spec。上流への新しい報告はしない。
4. 記述の手放しは、文章の窓だけ実装まで行う。頼みを失わず、空の窓も出さない。
5. メニューは、サムネイルが出る場合の 1 本だけマウスを占有してよい。直しは別の spec に渡す。

## 13. 設計フェーズで決めること

要件には書かず、設計で決める。

1. 測りの道具の置き場と形（10 節の A・B・C。勧めは C）。C53 の約束で触るファイルに `crates/areka/src/reactor/` は入っていない。
2. 「中身の無い窓」の作り方（空のタブ 1 つか、`windows-reactor` だけのプログラムか）。
3. 記述の手放し方（4 節の案ア・イ）と、狭いすき間の戻し方。
4. MCP での開閉のくり返しができないときの、文章の窓の開き方。
5. サムネイルをキーの選択で出せるかの確かめ。出せれば、マウスは要らない。

## 14. 設計の調べ（2026-12-28）

- **調べの種類**: 軽い調べ（今ある仕組みへの追加）。ソースを読んだだけで、測りもビルドもしていない。
- **使ったスキル**: `kiro-spec-design`（手順・調べ・まとめ・見直しの決まり）と `japanese-writing`（文の書き方）。
- 13 節の 5 つはどれも決めた（根拠は下の節）。結論は `design.md` に在る。

### 14.1 閉じた窓の記述（`up/native/app/application.rs`・`up/native/app/mod.rs`）

ソースで読んだこと:

- `drain()` は、知らせを 64 件まで `update` に渡す → `render()` → 頼みを `pending_show` へ移す → `pending_show` を処理する、の順に進む（`application.rs:315-416`）。
- 宣言から鍵が消えると、`render()` は `WindowSlot` を外し、`pending_show` からもその鍵を外す（137-152）。閉じ済みの番号へ `Close` を積むが、表に無いので何も起きない。
- `WindowSlot.instance` は、窓が閉じても番号を持ったままである。描き直すたびに `Input` が 1 件積まれ、それが片付くまで頼みは次の巡へ延びる（153-157・364-380）。窓の側の処理は、終わりに必ずアプリの処理を起こす（`mod.rs` の `drain_window_requests` の末尾）。
- 閉じる道は 2 つ在る。Esc は `close_window` → `Close` → `begin_close` → `Window::Close` → `Closed`。`WM_CLOSE` は、いきなり `Closed` の知らせから始まる。どちらも `close_component_window` で表から外してから部品を捨てる。
- `WindowDispatch::run` が、窓の側・部品・アプリの処理を 1 つずつにする。したがって `Drop` の中から送った知らせは、次の巡で届く。
- `WindowWork::Input`・`Operation` は、窓が開いているときだけ効く。
- 宣言に無い鍵の `Show` は `assert!` で止まる（353-358）。

推測:

- 題名の帯の「×」・Alt+F4・タスクバーの「閉じる」は `WM_CLOSE` を通り、WinUI は `WM_CLOSE` を受けた後に `Closed` を出す。WinUI のソースは読んでいない。
- 差し替えたウィンドウプロシージャは WinUI のものより先に呼ばれるので、印は `Closed` より先に付く。WinUI が後から別の処理を重ねても、元の処理より先である点は変わらない。

### 14.2 台本の道

- `crates/areka/src/mcp/sakurascript.rs` → kanade の `SstpSend` → 台本の再生 → `crates/areka-session/src/readme/readme_cue.rs`。ここで `\![open,readme]`（引数なし）と `\![open,configurationdialog[,ID]]` を受ける。
- `crates/areka/src/main.rs:422-423` の結線で、`show_readme` と `settings::open_from_script` に届く。
- MCP から来た台本を断る所は、この道には見つからなかった。起動・終了・切替の途中は受け付けない。
- くり返しは実機で試していない。
- バージョン情報を開くタグは無い。メニューと `AREKA_REACTOR_TRIAL=info` だけである。

### 14.3 測りの部品

- `real-run-kit` は、検体の写し・`target\` の下の置き場・MCP・記録の待ち・閉じ方を持つ。`reactor_real_run/desktop.rs` は、プロセスの番号からの窓の列挙・画面の写し・キーとマウスを持つ。
- `areka-reactor` の `[dev-dependencies]` に `tracing-subscriber` は無い。足すと根の `Cargo.lock` が変わるので、`foundation_reopen` は記録を出さない。記録の行で見る確かめは areka の走りで行う。
- `App::run_component` は、窓が 1 つでも残っていれば終わらない。操作の窓を開いたままにすれば、通知領域のアイコンは要らない。
- `heap-map.py` は `--run-dir` なしで、経路つきの記録を読める。`--run-dir` はトークの区切りに結び付いているので使わない。
- `crates/areka` の試験は `Cargo.toml` への登録が要らない。新しいファイルを置くだけで見つかる。

## 15. 案の比べ

### 記述の手放し（4 節の案の続き）

| 案 | 空の窓 | 頼み | 判断 |
|---|---|---|---|
| 軽い記述へ替える（案イ） | 替えた後に積んでいた頼みが動くと開く | 残る | 不採用 |
| 部品へ渡し切る（案ア） | 狭いすき間が残る | 残る | 不採用 |
| 上流の `run_window` で、頼みが届いたかを確かめる | 開かない | 残る | 不採用。頼みのたびに部品へ知らせを送って描き直す。前へ出た直後に閉じると、もう一度開く |
| **鍵ごと外す＋まだ窓になっていない頼みの控え** | 空の記述を作らないので開かない | 控えに在る間は外さない | 採用 |

4 節の案ウ（鍵を消す）は、消してよい時を見分けられれば使える。見分けるには「頼みが届いたとき、窓は閉じ始めていたか」だけが要る。Esc は今の取っ手の控えで分かる。`WM_CLOSE` は、今ある差し替えの処理に印を 1 つ足せば分かる。

### 走りの形

| 案 | 新しく書く物 | 判断 |
|---|---|---|
| PowerShell の外からのスクリプト | 検体の写し・MCP の接続・窓の列挙・記録の待ち・くり返し・計算 | 不採用 |
| 確認用の筋書き（`AREKA_REACTOR_TRIAL`） | くり返す筋書き | 不採用。触らない約束のフォルダに在る |
| **実機の試験 1 本** | くり返し・計算・数を読む `pwsh` の子 | 採用 |

## 16. まとめ方の見直し

- **まとめたもの**: 相手の違う走りを、開く・閉じる・確かめるの 3 つだけが違う 1 つのくり返しにした。
- **今ある物を使うもの**: `real-run-kit`・`desktop.rs`・`Get-Process`・仲介役・`heap-map.py`・`bounds.rs` の差し替え。
- **作らないもの**: 文章の窓を閉じる公開の口・ヒープの記録の新しい道具・`foundation_reopen` の記録の出力・30 分の走り・手当ての実装。

## 17. 危険

- 5 秒の間隔に 1 回の開閉が収まらなければ、100 回が 10 分を超える。当たりの走りで先に分かる。
- サムネイルの走りは、行を選ぶ時間の分だけ余裕が小さい。
- example に areka のマニフェストが無いことで、窓が出ないか見え方が変わるおそれがある。最初に確かめる。
- 台本を流すこと自体の増えが混ざる。待つだけの走りでも、何もしない台本を同じ間隔で送って差し引く。
- ヒープの外の物が増えの多くを占めると、経路の記録では半分を説明できない。
- WinUI の閉じ方の推測が外れると、閉じている途中の頼みを失う。実機で 3 つの操作を確かめる。
