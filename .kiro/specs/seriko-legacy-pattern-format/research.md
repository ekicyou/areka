# ギャップ分析: seriko-legacy-pattern-format

- 実施: 2026-12-08（`/kiro-validate-gap`・`main` 579fce3d の上のワークツリー）
- 入力: `requirements.md`（未承認の初稿）・`brief.md`・steering は `roadmap.md` の C37 の行・v0.2.0 の間の注意・棚卸52の裁定だけを読んだ（`product.md`・`tech.md`・`structure.md` は通読していない）
- SSP・areka の MCP は打っていない（要件 8 の測りは設計の前に開発者の許しを得て行う＝この文書の「要調査」に残す）。

## 1. 要約

- **旧書式の読み分けは `areka-parsers` の `shell/decode.rs` だけで閉じる**。字句の段（`lexer.rs`）は `[ ]` の中のカンマをもう守っているので、旧書式の `alternativestart,[1,2]` を 1 欄で運べる＝`lexer.rs` は触らずに済む見込み。旧書式の行を新しい書式の欄の並びへ並べ替えて今の pattern定義の読み（`pattern_target`・`pattern_wait`）へ通せば、下流（語の見分け・seriko・合成）は無変更で新旧を区別しない（要件 1.7）。
- **ウェイトの範囲（要件 6）が規模と危険の中心**。今の `Pattern.wait: u32`・`LoopFrame.wait: TimeSpan` は 1 つの値で、seriko は再生の開始時刻からの経過だけでコマを決める純関数（`timeline.rs` の `frame_at`・`current_frame_index`）を 8 か所以上で共有している。「再生のたびに選ぶ」は、選んだ待ちをどこに持つか（確保 0 の約束）と、待ちの累計を引くすべての場所（呼び出しの予定時刻・`move` の原点・`always` の周期・`runonce` の書き出し）で同じ選びを見せることの 2 つを解く必要がある。
- **C37 の約束との衝突の芽**: `Pattern` に欄を足すと、`Pattern { … }` を直に組むファイルが `areka-emo-atlas`（4 ファイル・うち `manifest.rs` は本番）と `areka-emo-present`（1 ファイル）にあり、どちらも `windows` に**直に依存する**クレート（`windows-rs-migration` が書き換える側）。C37 の約束 ⑴「② が触るのは `areka-parsers`・`areka-seriko` だけ」「設計がどうしても触るなら ② は止めて移行の着地を待つ」に当たる。旧書式の読み（要件 1〜5・7）だけなら型の形は変わらず、この衝突は無い。
- **推奨の進め方の候補**: 案 C（混成）＝旧書式の読みは `decode.rs` の拡張、ウェイトの範囲は seriko 側に新しいファイルを足して選びを閉じ込める。型の形を変える部分の時期（移行の着地を待つか）は議題。
- **要調査**: 要件 8 の SSP の測り 5 点（版の宣言・新旧の混在・旧書式の呼び出しの相手の欄・旧書式の範囲のウェイトとその単位・範囲の崩れ）。

## 2. 今の姿（調べた資産）

### 2.1 シェルの読み手（`crates/areka-parsers/src/shell/`）

| ファイル | 行数 | この spec との関わり |
|---|---|---|
| `lexer.rs` | 210 | 行指向の字句分け。`split_csv` が `[ ]` の中のカンマを守る（旧 `alternativestart,[1,2]` は 1 欄）。`(` は守らない（`decode.rs` の `pattern_target` が継ぎ直す）。**変更不要の見込み**。 |
| `decode.rs` | 800 | `decode_animations`（443 行）が `animation` で始まらない行を `continue` で黙って飛ばす（450〜453 行）。`pattern_target`（502 行）が欄 2 の `(` の並びを継ぎ直す。`pattern_wait`（405 行）が `最小-最大` を見つけると `Reading::wait_range` で `ShellIssue::WaitRange` を積み、小さい方を返す。`dispatch_block` の descript の枝（162〜168 行）は `animation-sort`・`collision-sort` だけを読み、`version` は捨てる。崩れは `Reading`（41 行）に積み、シェル 1 つの読みのあいだ状態を持てる。 |
| `model.rs` | 514 | `Pattern`（168 行）は `pub` の欄 7 つ（`wait: u32`）で、`Default` も `#[non_exhaustive]` も無い。`DrawMethod` の注記（186〜193 行）は旧形式を「emo2 subset 外」と書く（直す対象）。`ShellIssue`（359 行）は `#[non_exhaustive]` を付けない方針で、網羅の match は `model.rs` の `severity`・`message_in` だけ（ツリー全体を grep して `ShellIssue::` を名指すのは `areka-parsers` の中だけ）。 |
| `parse.rs` | 87 | `parse_all` が字句の列を 1 本の輪で回し、`reading.issues` を返す。**輪の後に 1 度だけ走る所が無い**（新旧の混在・版の食い違いを「シェルにつき 1 件」で出すなら輪の後に足す）。 |
| `undrawn.rs`・`boxes.rs`・`cursor.rs` | — | `element*` と箱・cursor だけを見る。旧書式の行に触れない。 |
| `pattern_word.rs` | 79 | 8 語と `import` の見分けの唯一の正本（`seriko-pattern-calls`）。旧書式でも描画メソッドの語は同じ表で見分けられる＝変更不要。 |

記録の出口: `areka-emo-present/src/shell_target.rs`（397・453 行）が `parse_all` の `issues` を `severity()`・`message_in()` で一般的に記録する。**`ShellIssue` に型を足しても `areka-emo-present` は触らずに記録が出る**（C37 の約束に沿う）。

`surfacetable.rs:66` の `version` は surfacetable.txt の行で、surfaces.txt の版の宣言とは別物（brief の記述どおり）。

### 2.2 既存の試験（`areka-parsers`）

- `decode_tests_animation_tests.rs:175〜203`: 「`最小-最大` は小さい方を待ちにして `WaitRange` を積む」を固定している＝要件 6.3 で**書き換わる**。
- `decode_pattern_target_tests.rs`: 欄 2 の `(` の継ぎ直し・`[0,1]` が 1 欄のままであることを固定＝旧書式の相手の欄（欄 4 以降）でも同じ規則を使うなら流用できる。
- 旧書式の行・`animationN.option` の行を含む試験は 0 件（grep で確認）。検体（`vendors/sample_ghost` の `.nar`・ぱすた）にも旧書式の行は 0（brief の再測定）＝実機の確かめは作った検体の決定論の試験になる。

### 2.3 SERIKO の再生（`crates/areka-seriko/src/`）

- 表を作る所: `table_calls.rs` の `loop_frame`（47 行）が `Pattern` を `LoopFrame` へ写す。待ちは描くコマ（61 行）・`move`（75 行）・`import`（76 行）で `TimeSpan::from_millis(p.wait)`。`table_import.rs:41` も `pattern.wait` を読む。
- `LoopFrame`（`table.rs:108`）は `pub` だが、`LoopFrame { … }` を組むのは `areka-seriko` の中だけ（ツリー全体を grep）＝seriko の側の形を変えても他のクレートへ波及しない。
- 待ちの累計を引く所（同じ選びを見せる必要がある所）:
  - `timeline.rs` の `current_frame_index`（143 行）→ `frame_at`（113 行）・`always_at`（`lap_of` で固定の周期を割る）
  - 呼び出し側: `looper.rs:633`・`looper_play.rs:34,64`・`looper_refresh.rs:179`・`looper_trigger.rs:142`・`parts.rs:183,188`・`parts_trigger.rs:100`・`origin.rs:240`
  - 累計を自前で数える所: `calls.rs:178`（呼び出しのコマの予定時刻）・`origin.rs:182`（見え方が替わる境目の列）・`table.rs:174` の `total_wait`（`always` の周期・`settle.rs:35` の `runonce` の書き出しの長さ）・`table_import.rs:80`
- 再生の状態: `looper.rs:134` の `Playback { started_at, acts_through }`（`Copy`）・`parts.rs:74` の `PartAnim::Playing { started_at, acts_through }`・`origin.rs:24` の `CellClock::Play { started_at }`。どれも `Copy` で確保なし。
- 乱数: `timeline.rs:22` の `LoopRng = Box<dyn FnMut(u32) -> u32 + Send>`（SplitMix64 の `seeded_rng`）。抽選の `rng` と呼び出しの選びの `pick_rng` の 2 本が `SerikoLoopConfig`（`looper.rs`）にある。`SerikoLoopConfig { … }` を組むのは `areka-runtime/src/lib.rs:575`（本番）と `areka-runtime`・`areka` の試験 7 か所＝**3 本目の乱数を足すと `windows` に直に依存するクレートに触れる**。
- 確保 0 の檻: `looper_alloc_tests.rs`（emo2 の 2 周目の刻みが確保 0）・`tests/alloc_count.rs`。どちらも emo2 の検体で、ウェイトの範囲を含まない＝要件 6.8 を固定するには範囲を持つ検体の檻を足す必要がある。

### 2.4 合成（`crates/areka-emo-compose/src/`）・その他の `Pattern.wait` の読み手

- `nesting.rs:85` の `rest_pattern`（`always` の時刻 0 に出す pattern）・`import.rs:244,270,278`（`import` の時刻 0 の絵と子の待ち）が `pattern.wait` を「0 か否か」で読む。範囲 `0-100` の扱い（最小で判定するか）が下流の見え方に効く。`areka-emo-compose` は `windows` に直に依存しない。
- `areka-emo-atlas/src/manifest.rs:174`（本番）・`asis_tests.rs`・`manifest_import_tests.rs`・`test_support.rs`、`areka-emo-present/src/presenter_test_support.rs:520` が `Pattern { … wait: 0, … }` を直に組む。`areka-emo-compose`（`plan_test_support.rs` ほか 4 ファイル）・`areka-seriko`（3 ファイル）も同じ。

### 2.5 文書と台帳

- 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml`: `version,*`（7929 行・`absent`・持ち主なし）・`animation*.interval`（6127 行・`degraded`）・`animation*.pattern*`（6222 行・`degraded`）・`animation*.option,exclusive`（6190 行・`absent`）・`alternativestart`（6048 行・`implemented`・`seriko-pattern-calls`）。要件 4.2 で新しい書式の option の行にも警告が出るので、`animation*.option,オプション`（6158 行）・`background`（6174 行）・`shared-index`（6206 行）の「記録: なし」も実装と食い違うようになる＝要件 9.3 の列挙に入っていない（下の議題 10）。ウェイトの範囲を名指す行は台帳に無い（`animation*.pattern*` の行の注記に書く形になる）。
- `doc/COMPAT_ARCHITECTURE.md` §8（123 行〜）: 表の行と `### pattern定義の呼び出しと move`（658 行〜）などの節。旧書式の見分け・混在・範囲の崩れの決めごとは表の行を足す形で入る（C37 の約束 ⑸＝§8 に行を足すだけ）。

## 3. 要件と資産の対応（ギャップ）

| 要件 | 今ある資産 | ギャップ | 種別 |
|---|---|---|---|
| 1.1〜1.4 旧書式の interval・pattern の読み・束ね | `decode_animations`・`animation_slot`（番号で束ねる）・`normalize_interval`・`pattern_target`・`pattern_wait` | 旧書式のキー（`N interval`・`N pattern M`）の見分けと、欄の並べ替え（`サーフェスID,ウェイト,描画メソッド,X,Y` → `描画メソッド,サーフェスID,ウェイト,X,Y`）が無い | Missing |
| 1.5 番号が読めない旧書式の行 | `Reading::unreadable`（`UnreadableNumber`） | 旧書式の形の定義（例: 数字＋`pattern` の後が数でない・桁あふれ）と、それを警告に回す分岐 | Missing |
| 1.6 surface・append だけで見分ける | `dispatch_block` が `surface*`・`surface.append*` の本体だけを `decode_animations` に渡す | 無し（既存の振り分けに乗る） | — |
| 1.7 下流は区別しない | `Pattern` を新旧で同じ型にすれば下流は無変更 | 無し | — |
| 2.1〜2.4 旧書式のウェイトの単位（×10）・上限で留める | `pattern_wait` | 旧書式だけ ×10 する道と、「新しい書式で書ける待ちの最大値」の定義（`u32` のミリ秒か `TimeSpan` の上限か） | Missing／Constraint |
| 3.1〜3.4 旧書式の呼び出しの語の相手の欄 | `pattern_target`（欄 2 の `(` 継ぎ直し）・`call_targets`（`(…)`・`[…]`・`,`・`.`）・`table_calls::check_calls` の記録 | 旧書式では相手の欄が欄 4 以降（X座標の位置）。並べ替えの後に `pattern_target` を通せば `[…]`・`(…)` ともに今の読みに乗る。旧書式の呼び出しの語の待ち（欄 2）の扱いは今の新しい書式と同じ（働きのコマの待ちは 0・`move` だけ使う） | Missing（並べ替えだけ） |
| 4.1〜4.2 option の行 | 無し（`decode_animations` は接尾辞 `interval`・`pattern*` 以外を黙って飛ばす） | 新旧の option の行を見つけて 1 行 1 件の警告を積む分岐と `ShellIssue` の型 | Missing |
| 5.1〜5.5 版の宣言と新旧の混在 | descript の枝（`version` を捨てる）・`Reading` | `version` の値を `Reading` に控える所、新旧の書式の行を見たかの印、輪の後に「シェルにつき 1 件」を出す所（`parse_all` の輪の後）。descript は surface より後に書かれることもある＝見た順で判定できない | Missing |
| 6.1〜6.9 ウェイトの範囲から選ぶ | `pattern_wait`（最小だけ）・`LoopRng`・`seeded_rng`・`frame_at` の純関数群 | 最小と最大を運ぶ型（parsers と seriko の 2 段）・再生ごとの選び・選びを累計の全部の場所へ見せる仕組み・確保 0 の檻の範囲つき検体・`WaitRange` の撤去 | Missing（中心） |
| 6.7 種の固定で再現 | `seeded_rng`・試験での乱数の差し込み | どの乱数から引くかで、既存の試験の乱数列（呼び出しの選び・抽選）がずれないか | Constraint |
| 6.8 確保 0 | `looper_alloc_tests.rs`・`tests/alloc_count.rs` | 選んだ待ちを毎回の表に積まない形・範囲を含む檻 | Constraint |
| 7.1〜7.3 記録なしに捨てない | `Reading` の崩れ・見出しの原文（`heading_text`） | 旧書式の形の行で値にも警告にもならない枝を残さない網羅（未知の接尾辞を含む） | Missing |
| 8 SSP の測り | — | 測り 5 点は未実施 | Unknown（要調査） |
| 9 試験と文書 | 兄弟の試験ファイルの作法・台帳・§8 | 正典の新旧の例の等価の試験・台帳の行・§8 の行 | Missing |

## 4. 実装の案

### 案 A: 既存の部品を広げる（`decode.rs`・`model.rs`・`table_calls.rs`・`timeline.rs` に直に足す）

- 旧書式: `decode_animations` の `strip_prefix("animation")` の手前で旧書式のキーを見分け、欄を新しい書式の並びへ並べ替えた `Vec<String>` を作って同じ pattern の枝へ流す（ウェイトの欄だけ ×10）。`option` の行は同じ関数で警告を積む。版の宣言は `Reading` に控え、`parse_all` の輪の後で混在・食い違いを 1 件ずつ積む。
- 範囲: `Pattern` に最大の欄を足し（または `wait` を最小と最大を持つ型にし）、`LoopFrame` も同じにする。選びは `timeline.rs` の `current_frame_index` に再生ごとの種を渡し、コマの番号と種から待ちを決める。
- ✅ 新しいファイルが少ない。読みの流れが 1 本のまま。
- ❌ `decode.rs` は 800 行で、旧書式の分岐・option・版の控えを足すと膨らむ（ファイルの上限 1,000 行に近づく）。`timeline.rs`（615 行）に選びを足すと純関数の顔が崩れる。`Pattern` の欄を足すのは emo-atlas・emo-present にも波及する（C37 の約束に当たる）。

### 案 B: 新しい部品を作る

- `shell/legacy.rs`（仮）: 旧書式のキーの見分けと欄の並べ替えだけを持つ純関数（`decode_animations` から 1 行で呼ぶ）。兄弟の試験 `legacy_tests.rs`。
- `areka-seriko/src/wait_pick.rs`（仮）: 範囲から待ちを選ぶ純関数（種とコマの番号から待ちを返す・確保なし）と、累計を引く 1 本の口。brief も「選ぶ所は新しいファイルへ出してよい」と書く。
- ✅ 責務が分かれ、`decode.rs`・`timeline.rs` の膨らみを抑える。檻を足す単位が明確。
- ❌ 版の宣言・混在の判定は `Reading`・`parse_all` に入るので、結局 `decode.rs`・`parse.rs` は触る。累計を引く 8 か所以上の呼び出し側を新しい口へ付け替える必要は案 A と同じ。

### 案 C: 混成（推奨の候補・決めるのは設計の段）

- 旧書式の見分けと並べ替えは新しいファイル（案 B）、`option`・版の控え・混在の判定は `decode.rs`・`parse.rs` の既存の `Reading` の流れ（案 A）。
- 範囲の選びは seriko の新しいファイルに閉じ込め、`LoopFrame` の待ちを「最小と最大」へ変え、再生の状態（`Playback`・`PartAnim::Playing`・`CellClock::Play`）に再生ごとの種（`u64`・`Copy`）を足す。待ちの累計は「種とコマの番号から待ちを返す」1 本の関数を通す（状態を持たない＝確保 0・時刻の純関数のまま）。
- `Pattern` の形の変更（範囲を運ぶ欄）は、移行の着地との順を議題 1 で決める。
- ✅ C37 の約束に当たる所（`Pattern` の形）を 1 点に絞れる。旧書式の読みは型の形を変えずに先に着地できる。
- ❌ 計画の段が増える（段の順を tasks.md に書き込む必要）。

## 5. 規模と危険

- **規模: M（3〜7 日・7〜11 タスクの見込みは brief と同じ）**。旧書式の読みは既存の型への写しで S。範囲の選びが累計を引く 8 か所以上と再生の状態 3 種に跨るので M へ押し上げる。
- **危険: 中**。旧書式の読みは既存の作法の延長（低）。範囲は、選びの一貫（呼び出しの予定時刻・`move` の原点・`always` の周期と、コマの切り替えが同じ待ちを見ること）と確保 0 の檻、既存の乱数列の不変、移行との重なりの 4 点が新しい（中）。

## 6. 設計の段への持ち越し

### 6.1 決めが要る点（要件の討議の議題の候補）

1. **`Pattern` の形の変更と C37 の約束**: 範囲を運ぶ欄を `Pattern` に足すと、`areka-emo-atlas`（`manifest.rs` 本番・`asis_tests.rs`・`manifest_import_tests.rs`・`test_support.rs`）と `areka-emo-present`（`presenter_test_support.rs`）の `Pattern { … }` に 1 行ずつ足すことになる。どちらも `windows` に直に依存するクレートで、`test_support.rs`・`presenter_test_support.rs` は `windows` を使うファイル＝移行が書き換える。選べる形: ⑴ 範囲の部分（要件 6）は移行の着地の後に main を取り込んでから実装し、旧書式の読み（要件 1〜5・7）を先に進める（同じ spec・同じ PR の中の順） ⑵ spec 全体を移行の着地まで止める ⑶ 移行のセッションと相談して 5 ファイルの 1 行ずつを許す重なりにする ⑷ `Pattern` の形を変えずに運ぶ（`Shell`・`Surface`・`Animation` も同じクレートで直に組まれるので、型の外の別の出口が要る＝遠回りの形・ロードマップは「遠回りの形へ曲げない」と書く）。
2. **範囲の持ち方**: `Pattern` は `wait`（最小）を残して `wait_max` を足すか、`wait` を最小と最大を持つ型へ変えるか。前者は `wait` を読む下流（emo-compose の `rest_pattern`・`import`・seriko の `table_import`）の意味が「最小」で固まり、後者は全部の読み手を書き換える。`LoopFrame` も同じ選び。
3. **再生ごとの選びの仕組み**: ⑴ 再生の始めに 1 つの種を引いて再生の状態に持たせ、コマの番号と種から待ちを決める（状態なし・確保なし・純関数のまま） ⑵ 再生の始めに全部のコマの待ちを選んで持つ（コマの数が可変＝確保か上限が要る） ⑶ コマへ進むときに選ぶ（経過からコマを決める今の純関数を、進み具合を持つ形へ作り直す）。要件 6.1 の「そのコマへ進むたびに」を「再生 1 回の中でコマごとに 1 度」と読むかも合わせて決める。
4. **どの乱数から引くか**: 抽選の `rng`・呼び出しの `pick_rng` のどちらかを使うか、3 本目を足すか。3 本目は `SerikoLoopConfig` を組む `areka-runtime`（本番と試験）と `areka` の試験に触れる＝C37 の間は取れない。既存の 2 本を使うなら、範囲が無いシェルでは引かない（既存の試験の乱数列を変えない）ことを要件か設計で縛る。
5. **繰り返すアニメーションと範囲**: `always`（固定の周期で `lap_of` が割る）・`runonce` の書き出しの長さ（`settle_time`）・合成の時刻 0 の見え方（`rest_pattern`・`import` の「待ち 0 か」）で範囲をどう読むか。周ごとに選び直すと周期が一定でなくなり、今の「経過を周期で割る」計算が使えない。要件 6 はこれらに触れていない。
6. **旧書式の形の定義**: 「数字で始まり `interval`・`pattern`・`option` が続く」キーのほかに、`N` の後に知らない語が続くキー（例 `0foo`）を旧書式の形と見て警告するか（要件 7.1 の網羅の範囲）。`0pattern`（M なし）・`0pattern0x` の扱い。新しい書式で接尾辞が知らない語の行（`animation0.foo`）は今も黙って捨てている（同じ扱いにそろえるか）。
7. **旧書式の欄の数が足りない・多い行**: `0pattern0,0,5,overlay`（X・Y なし）や、旧書式の呼び出しの語で相手の欄の後に欄が続く行の扱い。新しい書式は欠けた欄を 0 で埋めている（`field_i64`）。
8. **×10 の上限（要件 2.3）**: 「新しい書式で書ける待ちの最大値」を `u32` のミリ秒の最大とするか、`TimeSpan` で表せる最大とするか。範囲の両端に別々にかけるか。
9. **版の宣言の控え方**: descript ブレスは surface のブレスより後にも書ける。輪の後に判定する（`parse_all` の後ろに 1 か所足す）か、見た順で判定するか。`Shell` に版を持たせると `Shell { … }` を直に組む 20 か所以上（`areka-runtime`・`areka-session`・`areka-emo-present` ほか `windows` に直に依存するクレートを含む）に波及するので、`Reading` に控える形が C37 の約束に沿う。
10. **option の行の警告が新しい書式の既存のシェルにも出ること**（要件 4.2）: `animationN.option,exclusive` などを書いた今のシェルで、読み込みのたびに 1 行 1 件の警告が新しく出る。網羅台帳の `animation*.option,オプション`・`background`・`shared-index` の行も「記録: なし」から変わるが、要件 9.3 の列挙は `exclusive` だけ。列挙を広げるか。
11. **`WaitRange` の型の扱い**: 要件 6.3 で記録を出さなくなるので、`ShellIssue::WaitRange` を消すか残すか（消すと `model.rs`・`decode.rs`・`decode_tests_animation_tests.rs` の 3 か所。`areka-parsers` の外は名指していない）。範囲の崩れ（要件 6.5）の型を新しく足すか、`UnreadableNumber` に寄せるか。
12. **呼び出しの語と範囲**: 呼び出しの 6 語・`insert` は待ちを 0 にする（`table_calls.rs` の 78 行）ので範囲は効かない。`move` と描くコマだけが範囲を使う、で要件と合うか。

### 6.1a 要件の討議での振り分け（2026-12-08）

- 設計の段で決める（how）: 6.1 の 2（範囲の持ち方）・3 の仕組みの部分（種の持たせ方・確保 0 の形）・4（どの乱数から引くか。ただし「範囲の無いシェルでは乱数を引かない」は要件の議題で決める）・8（×10 の上限は要件 2.3 を u32 のミリ秒と直した）・9（版の宣言の控え方）・11（`WaitRange` の型の扱い）。
- 要件で直した（自明）: 7（欄の過不足は新しい書式と同じ扱い＝要件 1.8）・12（呼び出しの語のコマは範囲を使わない＝要件 6.10）。
- 要件の討議の議題に回した: 1・3 の「いつ選び直すか」・5・6・10 と、要件の初稿の未決 1〜7。

### 6.2 要調査（設計の前に・要件 8）

- SSP の MCP での測り 5 点（要件 8.1 の ⑴〜⑸）。打つ前に開発者の許しを取る。測れなかった点は「測れなかった」と残す。
- 正典の新旧の例（`caption_seriko-redefine`）の `surface1` の 2 つの書き方の全文を ukadoc から写し、等価の試験の期待値にする（要件 9.1）。
- 旧書式でも `最小-最大` が書けるかは正典に書かれていない（範囲の記述は新しい書式の pattern定義の項にある）＝測り ⑷ の結果で要件 2.2 を確かめる。

## 7. 触るファイルの見込みと C37 の約束

| 区分 | ファイル | `windows` 直依存のクレートか | C37 の約束 |
|---|---|---|---|
| 読み手 | `crates/areka-parsers/src/shell/decode.rs`・`model.rs`・`parse.rs`（＋新しい `legacy.rs` などと兄弟の試験）・`decode_tests_animation_tests.rs`（`WaitRange` の試験の書き換え） | いいえ | 約束の内（`lexer.rs` は触らない見込み・`parse.rs` は約束の表に名前が無いが同じクレート） |
| 再生 | `crates/areka-seriko/src/table_calls.rs`・`table.rs`（`LoopFrame`・`total_wait`）・`timeline.rs`・`looper.rs`（`Playback`）・`parts.rs`（`PartAnim`）・`origin.rs`（`CellClock`）・`calls.rs`・`settle.rs`・`table_import.rs`・新しい選びのファイル・`tests/alloc_count.rs` か `looper_alloc_tests.rs`（範囲つきの檻） | いいえ（`areka-actor`・`dola` を通して間接） | 約束の表は `table_calls.rs`・`timeline.rs` だけを挙げる＝累計を引く呼び出し側まで広がる。どれも `areka-seriko` の中で `windows` を使わないファイル。`looper.rs`・`actor.rs` は `parallel-visual-script` と同じウェーブに置かない相手（brief） |
| 合成 | `crates/areka-emo-compose/src/`（`Pattern { … }` を組む試験 4 ファイル＋`fold.rs` などの `Animation { … }`／範囲の意味しだいで `nesting.rs`・`import.rs`） | いいえ | 約束の表に名前が無い＝**議題 1・2 の答えで加わる** |
| 型の波及 | `crates/areka-emo-atlas/src/manifest.rs`・`asis_tests.rs`・`manifest_import_tests.rs`・`test_support.rs`、`crates/areka-emo-present/src/presenter_test_support.rs` | **はい** | **約束に当たる**（`Pattern` の欄を足すときだけ・議題 1） |
| 文書 | `doc/ukadoc-coverage/ledger/assets.toml`（`version,*`・`animation*.interval`・`animation*.pattern*`・`animation*.option` の 4 行と、議題 10 しだいで `background`・`shared-index`）・`doc/COMPAT_ARCHITECTURE.md` §8（行を足すだけ） | — | 約束 ⑸ の許す重なり |

依存・`Cargo.toml`・`Cargo.lock` には触れない（乱数は既存の `LoopRng`・`seeded_rng`）。`windows` 系の型を新しく使わない。

## 8. SSP の測り（要件 8・2026-12-08）

- 道具: SSP（`C:\wintools\ssp`）の MCP（`reload` shell・`sakurascript`・`dump_surface`・`get_log`）。ゴーストは emo2（えも？？）。試しのシェル `legacytest`（灰の地 200×200 に赤・青の 60×60 を重ねる）を worktree の `target\seriko-legacy-ssp\legacytest\` に作り、emo2 の `shell\` へジャンクションでつないで `\![change,shell,legacytest]` で切り替えた。`surfaces.txt` を書き換えるたびに `reload` shell → `\s[0]` → `dump_surface` と `get_log`（error）で見た。終わってからシェルを master に戻し、ゴーストを前のぱすたさん（DEBUG）に戻して `\-` で SSP を落とし、ジャンクションを外した。
- 撮り方の限り: `runonce`・`never` のアニメーションは終わると重ねが消え、`dump_surface` では撮れなかった。`dump_surface` を続けて撮っても撮った時刻が分からず、待ちの長さ（単位）は測れなかった。ゴーストの窓は画面に出ていなかったので、画面からの撮りもしていない（窓は動かしていない）。

| 測り | 書いた行 | SSP の振る舞い | 要件との関係 |
|---|---|---|---|
| ⑴ 宣言なし・旧書式 | `1interval,always`・`1pattern0,10,…,overlay,0,0` | 動く。記録なし | 5.1・5.4 と合う |
| ⑴ `version,0`・旧書式 | 同上 | 動く。記録なし | 合う |
| ⑴ `version,1`・旧書式 | 同上 | 動く。Warning「新定義を使用しているのに、旧い定義方法が使われています。」（旧書式の pattern の行を名指す） | 5.3 と合う |
| ⑴ `version,0`・新しい書式 | `animation4.interval,always`・`animation4.pattern0,overlay,11,100,70,0` | 動く。Warning「旧定義を使用しているのに、新しい定義方法が使われているか、descript { version,1 }を忘れています。」 | 5.3 と合う |
| ⑴ 宣言なし・新しい書式 | 同上 | 動く。**同じ Warning が出る**（宣言なしを ukadoc の既定 0 として扱う） | **5.4（宣言なしは記録しない）と食い違う** |
| ⑵ `version,1`・新旧の混在（別の番号） | 旧 `1…`＋新 `animation4…` | 両方動く。旧書式の行に Warning 1 件（ukadoc の「エラーとなる」と違い、止めない） | 5.2 と合う |
| ⑵ 新旧の混在（同じ番号） | `1interval,always`・`animation1.pattern0,overlay,10,500,0,0`・`1pattern1,11,50,overlay,70,0` | 1 つのアニメーションに束ねられ、赤と青が交互に出る。Warning 1 件 | 5.5 と合う |
| ⑶ 旧書式の `stop` の相手 | `2pattern0,0,5,stop,1,0` | アニメーション 1 が止まる（赤が出ない）。相手を欄 2 に書いた `2pattern0,1,5,stop,0,0` は Error「stop #0 存在していません」で、相手は**描画メソッドの次の欄**から読まれる | 3.1 と合う（`start`・`insert` は撮り方の限りで測れず、同じ位置と置く） |
| ⑶ 呼び出しの語の待ち | `always` に `stop` の 2 コマだけ（待ち 5） | Error「Wait 0 定義ミスです。」＝呼び出しのコマの待ちは 0 として数える | 6.10 と合う |
| ⑷ 旧書式の範囲 | `1pattern0,10,5-10,overlay,0,0` | 記録なしで受け入れる。単位は測れなかった | 2.2 と矛盾しない（単位は ukadoc の「10ミリ秒から1ミリ秒に変更された」に依る） |
| ⑸ 逆の範囲 | `animation1.pattern0,overlay,10,200-100,0,0` | 記録なしで受け入れる | 6.4 と合う |
| ⑸ 片側が数でない | `100-abc`・`100-` | Warning「wait 定義ミスです。」（コマを名指す） | 6.5 と合う |
| ⑸ 単独の数でない待ち | `abc` | **Warning「wait 定義ミスです。」** | 要件に無い（areka は今、黙って 0）＝議題 |
| 参考 | `always` で待ちの合計が 0 | Error「Wait 0 定義ミスです。」 | この spec の範囲の外（記録だけ） |

- 検体の発見: SSP のフォルダの `alto_test`（`shell\master\surfaces.txt`・Shift_JIS・`version` の宣言なし）は旧書式の行が 1049 行（`interval` は always 53・runonce 17・sometimes 11、描画メソッドは overlay 772・move 194・base 2、範囲の待ちと option の行は 0）。brief の「旧書式の検体は 0」は `vendors/sample_ghost`・ぱすた・テストの検体についての話で、開発者の SSP のフォルダには本物の旧書式のシェルがある。書庫の出どころ・許諾は確かめていないので、リポジトリには写さない。
- 新しい書式の行を持つ SSP のフォルダのシェル 25 ファイルは、どれも `version,1` を宣言していた（宣言なしで新しい書式を書いたシェルは手元に 0）。

## 9. 設計の段の調べ（2026-12-08・`/kiro-spec-design -y`）

- 種別: 既存の仕組みの拡張＝**軽い調べ**（`design-discovery-light`）。外の依存は足さないので、ウェブの調べはしていない。
- 使った手引き: `kiro-spec-design` の `rules/`（原則・軽い調べ・合成・審査の関門）。描画・UX・pasta の手引きはこの spec の範囲に当たらないので読んでいない。steering は依頼の文に挙がった規則（ファイルの上限 1,000 行・兄弟の試験・記録なしに捨てない・依存を足さない・C37 の約束）と `roadmap.md` の C37 の行を使った。
- 調べ方: `main` 579fce3d の上で、§2 の資産の行の番号をもう一度読み直し、待ちの読み手と型の波及をツリー全体で grep した。

### 9.1 新しく分かったこと

| 調べ | 分かったこと | 設計への効き |
|---|---|---|
| 呼び出しの相手の読み | `call_targets` は `areka-emo-compose/src/pattern_word.rs:17` にある（`areka-parsers` ではない）。`[…]`・`(…)` の両方を読む | 旧書式の相手の欄は原文のまま `Pattern.target` へ運べばよい。正典の新旧の例の等価（要件 9.1）は、原文が `[1,2]` と `(1,2)` で違うので、`Pattern` の比べではなく seriko の表（`AnimationTable`）で比べる |
| seriko の型の外への波及 | `LoopFrame`・`LoopTrigger` の欄・`frame_at`・`FrameStatus` を `areka-seriko` の外で綴る所は 0（試験も含む） | `LoopFrame.wait` の型と `LoopTrigger::Always` の欄を変えても、波及は `areka-seriko` の中で閉じる |
| `Pattern { … }` を組む所 | 本番は `areka-emo-atlas/src/manifest.rs:174` だけ。ほかは `areka-emo-atlas`（試験 3）・`areka-emo-present/src/presenter_test_support.rs:520`・`areka-emo-compose`（試験 5 ファイル）・`areka-seriko`（試験 4） | 段 2 で `wait` の型を変えると、この全部に 1 行ずつ触れる（段 2 は移行の着地の後なので約束の外） |
| `Pattern.wait` の読み手（parsers の外） | `areka-emo-compose` の `nesting.rs:85`（`always` の時刻 0 の行）・`import.rs:244/270/278`（時刻 0 の絵と着せ替えの子の待ち）と、seriko の `table_calls.rs:61/75/76`・`table_import.rs:41` だけ | 時刻 0 の判定（要件 6.12）は emo-compose の 2 ファイルで「最小」を読む。範囲を使うのは seriko だけ |
| `SerikoLoopConfig { … }` を組む所 | `areka-runtime/src/lib.rs:575`（本番・種は `entropy_seeds()` の 2 本）・`areka-runtime` の試験 6・`areka/src/runtime_tests/spine.rs:442`・`areka-seriko` の結合試験 3・`settle.rs:71` | 3 本目の乱数を足すと、この全部に触れる（段 2 だけ） |
| `settle_time`（pub） | `areka/src/offline_dump/render_tests.rs` が検体の値を固定している（範囲の無い検体） | 範囲の無いシェルでは値が変わらない形にする。範囲つきは書き出しの走りと同じ選びで数える |
| 眠りと刻み | `tests/sleep.rs`: 眠りの間は時計が止まり、刻みは 16〜67ms ごと | `always` の周の錨を刻みごとに進めれば、1 回の評価で進む周はふつう 1 つ以下。長い空き（時刻の飛び）は上限で打ち切る |
| ファイルの長さ | `decode.rs` 800・`model.rs` 514・`parts.rs` 974・`looper.rs` 908・`timeline.rs` 615 | 新しい読みは兄弟のファイルへ出す。`parts.rs` は欄を 1 つ足す程度に留め、周の進めは新しいファイルに置く |
| 着せ替えと待ち | `bind.rs`・`state.rs` は待ちを 1 度も読まない | 要件 6.9 は今の作りのままで満たす（着せ替えの表示は待ちを使わない） |

### 9.2 合成（一般化・作るか借りるか・削り）

- **一般化**: 新しい書式と旧書式の pattern定義の読みは「欄の位置」と「ウェイトの単位」だけが違う。ウェイトの欄の読み（固定・範囲・崩れ・単位の換算・上限で留める）を 1 つの読み手にまとめ、単位を引数にする。範囲の選びは「再生 1 回ぶんの選び（種と周の錨）」を 1 つの値にまとめ、待ちを足し合わせる全部の所がその値を通る。
- **作るか借りるか**: 乱数は既存の SplitMix64（`seeded_rng`）と同じ混ぜ方と Lemire の乗算シフトを使う。新しい依存は足さない（`rand` などは入れない）。
- **削り**: 選んだ待ちを表へ積む（再生ごとにコマの数だけの列を持つ）形は取らない＝確保が要り、状態が膨らむ。種と周の番号から待ちを返す純関数にし、状態は `Copy` の値 1 つで足りる。範囲の無いシェルの道は今と同じ（固定の周期の割り算・乱数を引かない）。

### 9.3 決め（設計の段）

| 番 | 決め | 根拠 |
|---|---|---|
| D1 | 実装は 2 段。段 1＝旧書式の読み（要件 1〜5・7・9.1・9.2 の旧書式の分）を `areka-parsers` の中で（試験は `areka-seriko` にも置く）。段 2＝ウェイトの範囲（要件 6）を移行の着地の後に main を取り込んでから | 要件の Boundary Context・C37 の約束 ⑴ |
| D2 | 旧書式の見分けと欄の写しは新しい `shell/legacy.rs`、ウェイトの欄の読みは新しい `shell/pattern_wait.rs`。`decode.rs` は振り分けの数行だけ足す | `decode.rs` 800 行・ファイルの上限 |
| D3 | 版の宣言・新旧の行の見えは `Reading` に控え、`parse_all` の輪の後に「シェルにつき 1 件」を出す。`Shell` に版を持たせない | descript が surface より後に書かれることがある・`Shell { … }` の波及（議題 9） |
| D4 | `Pattern.wait` は段 2 で `u32` から `PatternWait`（最小・最大）へ型を変える。欄を足す形（`wait_max`）は取らない | 型を変えると読み手の全部が「最小か範囲か」を選ばされ、黙って最小を使う読み手が残らない（議題 2） |
| D5 | seriko は `LoopFrame.wait` を `FrameWait`（最小・最大のミリ秒）へ変え、再生ごとの選びを `Pace`（`Copy`）として再生の状態（`Playback`・`PartAnim::Playing`・`CellClock`）に持たせる。待ちは「種・animation の番号・周の番号・コマの番号」から純関数で決める | 確保 0・時刻の純関数のまま・呼び出しの予定・`move` の原点・`always` の周・`runonce` の長さが同じ選びを見る（議題 3） |
| D6 | 待ちを選ぶ乱数は 3 本目の `wait_rng` を `SerikoLoopConfig` に足す。範囲を持つ再生の始めにだけ 1 回引く | 抽選・呼び出しの選びの乱数の並びを範囲つきのシェルでも変えない・書き出し（settle）で選びを固定できる（議題 4）。段 2 は移行の後なので `areka-runtime` に触れてよい |
| D7 | `always` の範囲つきは、周ごとの長さが変わるので `LoopTrigger::Always` の周期を `LapLength::{Fixed, Paced}` にし、範囲つきは周の錨（今の周の番号と頭の時刻）を `Pace` に持たせて、刻みで進める。範囲の無い `always` は今の割り算のまま | 周ごとに選び直す（要件 6.1）と、経過を周期で割る今の計算が使えない。始まりから数え上げると待機の長さに比例して重くなる |
| D8 | 書き出し（`settle_surface`）の `wait_rng` は常に 0 を返し、`settle_time` は同じ値で選んだ待ちの合計を数える | 要件 6.11（その再生で選んだ待ちの合計）を、書き出しの走りと `settle_time` の両方で同じにする |
| D9 | 時刻 0 の見え方（emo-compose の `rest_pattern`・`import` の時刻 0 の絵、seriko の「経過 0 と同じなら載せない」の比べ）は最小で判定する | 要件 6.12 |
| D10 | `ShellIssue::WaitRange` は段 2 で消す。範囲の崩れ・数でない待ちは新しい `WaitUnreadable` | 要件 6.3・6.5・6.14（議題 11） |

### 9.4 危険

- `always` の範囲つきは、周の錨を進める所・前の周を引く所（起点のたどり・呼び出しの予定）が新しい。範囲の無いシェルの道を変えないことを、既存の試験（全部そのまま緑）で縛る。
- `parts.rs` は 974 行。段 2 で欄を足すだけでも上限に近いので、周の進めは `pace.rs` に置き、`parts.rs` の増分は数行に抑える。越えるなら `always` の欄の書き込み（`write_always`・`always_start`）を兄弟のファイルへ出す。
- 段 2 の型の変更は `Pattern { … }`・`SerikoLoopConfig { … }` を組む 20 か所あまりに触れる（機械的な 1 行）。移行の着地の後なので C37 の約束には当たらないが、移行の後の main を取り込んでから始める。

## 10. 設計の討議の決め（2026-12-08）

- 検証（`design-validation.md`）の重大な問題 1: 段 1 で今の書き方のシェルに新しく警告を出すと、`windows` に直に依存するクレートの試験（警告の数を比べるもの）が赤になり、段 1 を `areka-parsers` に閉じる約束と C37 の約束 ⑴ に反する。今の書き方のシェルに出る警告は段 2 へ移した。
- 重大な問題 2: 範囲つきの `always` の周の錨を `CellClock` の写しごとに持つと、コマの切り替え・`move` の原点・呼び出しの予定が別の待ちを見うる。持ち主を再生の状態の 1 か所に決めた（1 周ごとに再生し直す案は、結局「周の番号と頭の時刻」を持つうえに、再生の始めの扱いを周ごとに走らせて意味が変わるので採らない）。
- 混在の警告は 1 件にまとめた（SSP も混在の測りで警告 1 件・同じことを 2 度言わない）。
