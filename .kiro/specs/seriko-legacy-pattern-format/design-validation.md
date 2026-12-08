# 設計の検証: seriko-legacy-pattern-format

- 対象: `design.md`（コミット `1cc26d6c4`）・`requirements.md`・`research.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C37 の約束）
- 進め方: `kiro-validate-design`（分析 → 重大な問題 → 強み → GO/NO-GO）。対話なしで判定まで出す。
- 判定: **GO（条件つき）** — 重大な問題 1 は tasks の前に設計の討議で直す。

## 設計の検証の要約

旧書式の読みを `areka-parsers` の読み手で新しい書式の値へ写し、下流には区別させない。ウェイトの範囲は `Copy` の `Pace` に閉じ込め、待ちを純関数で決める。この 2 本の骨格は今の作りに合っており、要件の全項目が部品と口へたどれる。

ただし、段 1 の境目の主張「`areka-parsers`・`areka-seriko`（試験だけ）の外に触れない」は、コードで確かめると成り立たない（問題 1）。もう 1 点、範囲つきの `always` の周の錨は、`Copy` の時計の写しに可変の状態を持たせる作りで、持ち主が決まっていない（問題 2）。

## コードで確かめた点

| 主張 | 結果 | 根拠 |
|---|---|---|
| 段 1 は `Pattern`・`Animation`・`Shell` の形を変えない | 成り立つ | `ShellIssue` の網羅の match は `model.rs` の 2 つだけ。`areka-parsers` の外で `ShellIssue::` を名指す所は 0（`shell_target.rs` は `severity()`・`message_in()` で一般に出す） |
| 字句の段は `[ ]` の中のカンマを守る | 成り立つ | `lexer.rs:187-201`（`depth` で `,` を割らない） |
| 旧書式の相手の欄 `[1,2]` は今の `call_targets` で読める | 成り立つ | `areka-emo-compose/src/pattern_word.rs` の `call_targets` は `(…)` も `[…]` も受ける |
| surface・append の中だけで見分ける（1.6） | 成り立つ | `dispatch_block` は descript・`surface.alias`・別名のブレスを `decode_animations` に通さない |
| **段 1 は areka-parsers・seriko（試験）の外に触れない** | **成り立たない** | 問題 1 |
| `frame_at`・`current_frame_index`・`total_wait`・`always_at`・`always_visible` の呼び出し元が範囲に届く | 届く | 本番の呼び出し元は `looper.rs`・`looper_play.rs`・`looper_refresh.rs`・`looper_trigger.rs`・`looper_calls.rs`・`origin.rs`・`parts.rs`・`parts_trigger.rs`・`settle.rs`・`table.rs`。どれも設計の Modified Files にある。`trigger.rs` の `lap_of` は interval の周期（`Periodic`）だけで、待ちとは関係しない |
| 待ちを足し合わせる所 | 届く | `timeline.rs:147`・`calls.rs:178`・`origin.rs:182`・`table.rs:174`・`table_import.rs:80`・`table_calls.rs:61/75/76`。`areka-seriko` の外の本番で `Pattern.wait` を読むのは `areka-emo-compose` の `import.rs`・`nesting.rs` だけ（設計どおり） |
| 待機の確保 0 | 保てる見込み | `Playback` は `HashMap<u32, Playback>` の値で `Copy`。`Pace` を足しても確保は増えない |
| 範囲の無いシェルは乱数を引かない（6.13） | 作りで保てる | 3 本目の `wait_rng` に分けたので、範囲があっても抽選の `rng` と呼び出しの `pick_rng` の並びは変わらない |
| 1,000 行の上限 | 2 ファイルで余裕が小さい | `parts.rs` 974 行（設計が危険として挙げている）・`looper.rs` 908 行（`wait_rng`・`Playback.pace`・抽選の始めの選びを足すが、設計は危険として挙げていない）。`decode.rs` 800 行は `legacy.rs`・`pattern_wait.rs` へ出すので問題ない |
| `SerikoLoopConfig { … }` を組む所 | 設計の見積もりより多い | 本番 3 ファイル（`looper.rs`・`looper_refresh.rs`・`settle.rs`）と `areka-runtime/src/lib.rs`。試験は 30 ファイルほどで約 60 か所（`areka-runtime` の試験は 9 か所で、設計の「6 か所」より多い）。コンパイラが全部挙げるので重大ではない |

## 重大な問題

🔴 **重大な問題 1**: 段 1 で出る新しい警告が、`windows` に直に依存するクレートの試験を赤にする

- **懸念**: 要件 5.4 の「宣言なし＋新しい書式 → シェルにつき 1 件」（`VersionMismatch`）が段 1 で入る。すると `version` を宣言せずに `animationN.*` を書いた既存の試験の検体で、`parse_all` の警告が 1 件増える。少なくとも次の 2 つは件数をそのまま比べているので赤になる。
  - `crates/areka-emo-present/src/shell_target_shape_issues_tests.rs` の `load_warns_each_shape_issue_once`: `warn!` の行の一覧を完全一致で比べる。検体に `version` が無く、`animation0.*` がある。
  - `crates/areka/tests/offline_dump_exe_test/error_log_test.rs`: CSV の行数を `rows.len() == 5` で比べる。検体に `version` が無く、`animation0.*` がある。
  - ほかにも `version` の無い検体に `animation` の行を書いた試験が `areka-emo-present`・`areka-runtime`・`areka` にある（`presenter_hit_picture_tests.rs`・`measure_bake_log_tests.rs`・`offline_dump_tests.rs` など）。警告の数を数えているかは、1 本ずつ確かめる必要がある。
- **影響**: 段 1 だけでは全体の試験が緑にならない。直すには `areka-emo-present`・`areka` の試験のファイルに触れるしかない。これは設計の「段 1 は `areka-parsers`・`areka-seriko`（試験）の外に触れない」と、C37 の約束 ⑴（`windows-rs-migration` と触るクレートが重ならない）の両方とぶつかる。
- **提案**: 次のどちらかを設計に書く。
  - ⑴ 既存のシェルに新しく出る警告を段 2 へ移す（`VersionMismatch` の「宣言なし・`version,0` ＋新しい書式」の枝。新しい書式の `animation*.option` の `OptionIgnored` も同じ性質だが、今の検体に `option` の行は 0）。段 2 で移行を取り込んだ後に、検体へ `version,1` を足すか期待値を直す。
  - ⑵ 段 1 のままにして、触る試験のファイルを Modified Files に挙げ、移行のセッションと調整する。

  どちらを採るにしても、影響する試験を `version` の無い検体の grep で全部挙げ、tasks に載せる。
- **トレーサビリティ**: 5.3・5.4・4.2・7.2。要件の Boundary Context（C37 の約束）
- **根拠**: design.md「Boundary Commitments › Out of Boundary」（段 1 での外のファイルの変更）・「Migration Strategy」（段 1 は外に触れない）・「File Structure Plan › Modified Files 段 1」

🔴 **重大な問題 2**: 範囲つきの `always` の周の錨（可変の状態）の持ち主が決まっていない

- **懸念**: 今の時計は、`Playback`・`PartAnim::Playing` から写しを作るだけの `Copy` の値である。`CellClock`（`looper_calls.rs:119-133`・`parts.rs:123-127`）がそうで、`CellHistory` は前の時計（`prior`）を写しで控える。設計は `Pace` を全部の写しに持たせたうえで、錨を `advance(now)` で進めるのは「`looper_play.rs` の `always` の枝」と「`parts.rs` の `always_start`」の 2 か所だけにしている。そのため、次の点が設計に書かれていない。
  - 控えた写しの錨が古いまま、後の時刻で読まれたときに、前へ数えるのか後ろへ数えるのか。
  - 錨を置き直した後に、`origin.rs`・`calls.rs` が前の周を引けないときにどうなるか。
  - 時刻 0 の絵と再生の頭の違い（未決 6）、起点のたどりの近似（未決 9）。
  - 1 回の評価で進める周の上限 `PACE_CATCH_UP_LAPS` に届いたとき。

  どれも新しい状態から出てくる問題で、今の `always_at` の「開始からの経過だけで決まる（状態なし）」という不変を崩す。
- **影響**: コマの切り替え・`move` の原点・呼び出しの予定が、別の錨の写しを読んで食い違うおそれがある（6.1 の「同じ再生の中で同じ待ち」が破れる）。段 2 で一番複雑な所で、試験で縛るのも難しい。
- **提案**: 次を設計に書く。
  - 錨の持ち主は再生の状態（`Playback`・`PartAnim`）の 1 か所だけにする。`CellClock` は読むたびにそこから作る。`CellHistory` の写しは、控えた時刻より後を読まないことを不変として書く。
  - 代わりの案として「範囲つきの `always` は 1 周の終わりで再生をし直す（新しい `started_at` と新しい `Pace`・1 周目でない印つき）」と比べ、採る方を討議の議題にする。し直す案なら、今の純関数は 1 周目のまま使え、錨・追いつきの上限・`locate` の後ろ向きの計算が要らない。
  - どちらの案でも、周をまたいでコマの切り替えと `move` の原点と呼び出しの予定が同じ待ちを見ることを、`looper_pace_tests.rs` の項目として明記する。
- **トレーサビリティ**: 6.1・6.7・6.8
- **根拠**: design.md「Pace › 責務と縛り」（周の錨）・「Readers」・「Open Questions」の未決 2・6・9

## 設計の強み

- **読み手で写し、下流に区別させない**: 旧書式を知るのは `legacy.rs` だけで、相手の欄の読み（`call_targets`）・字句の段・`check_calls` を変えずに、正典の新旧の例を `AnimationTable` で比べる試験（9.1）まで閉じている。`FormatSeen` で「シェルにつき 1 件」を輪の後の 1 回に寄せたので、7.2 の「読み込みにつき 1 度」も作りで保てる。
- **乱数の口を分けて乱数の並びを守る**: 待ちの選びを 3 本目の `wait_rng` に分け、範囲を持つ再生の始めにだけ引く。これで 6.13（範囲の無いシェルの乱数の並びは今と同じ）と 6.7（種の固定で再現する）を、注入の乱数で確かめられる形にしている。範囲から選ぶ待ちを「種・番号・周・コマ」の純関数にしたのも、確保 0（6.8）と相性がよい。

## 最終判定

- **判定**: **GO（条件つき）**
- **理由**: 要件の全項目が部品と口へたどれ、骨格は今の作りと steering（依存を足さない・記録なしに捨てない・兄弟の試験）に合っている。問題 1 は設計の一部の主張と試験の範囲の誤りで、段の割り当てを直せば解ける。問題 2 は段 2 の作り方の選びで、段 1 には関わらない。
- **次の一手**:
  1. 設計の討議（`kiro-design-discussion`）で、問題 1（段 1 と段 2 のどちらで出す警告か・影響する試験の全数）と問題 2（錨の持ち主か、1 周ごとのし直しか）を議題に足し、design.md を直す。
  2. 小さい直し（重大ではない）: `looper.rs`（908 行）も 1,000 行の危険に挙げる。`SerikoLoopConfig { … }` を組む所の見積もり（`areka-runtime` の試験 9 か所）を直す。
  3. 直した後に `/kiro-spec-tasks seriko-legacy-pattern-format` へ進む。
