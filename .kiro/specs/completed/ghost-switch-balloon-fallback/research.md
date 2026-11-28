# ギャップ分析: ghost-switch-balloon-fallback

- 測った時点: worktree `claude/kiro-start-ghost-switch-balloon-fallback-3441db`（main `b05e652f` の上・要件の初期化のコミット `cbfacc90`）
- 入力: `requirements.md`（未承認の下書き）・`brief.md`（2026-11-28 再測定の節を含む）・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C29 の ⑤）
- 方法: コードを Grep／Read で読んだだけ（ビルド・テストは回していない）。外の依存の調べは要らなかった（新しい依存は無い見込み）。

## 1. 要約

- **今のバルーンは、切り替えの場所でそのまま手に届く。** 起動の文脈 `BootContext.current.balloon`（`crates/areka-session/src/boot_config.rs` 186〜191 行目）が「今使っているバルーン」で、`boot_into`（`ghost_switch.rs` 816 行目）は 835 行目で同じ文脈から `roots` を取り出している。`current` は成功したときだけ書き換わる（882〜888 行目）ので、既定のゴーストへ戻す `switch_to_default` の中でも切り替えの前のバルーンが残る。実行中にバルーンを替えると `hooks::set_current_balloon`（`hooks.rs` 82〜95 行目）が書き換えるので、「直前まで使っていた」と一致する。**通す引数は増やさなくてよい。**
- **起動の場所には今のバルーンが無い。** 起動の最後の段（要件 2）は、既定のゴースト（`emo2`）のフォルダを目録から引き、同じ `resolve_balloon_for_ghost` で決める形になる。起動の行でゴーストを渡したとき（位置の引数）は今は目録を読まない（`boot_config.rs` 260〜266・286〜287 行目）ので、その場面で目録を読むかが決めごとになる。
- **記憶を書かない仕組みは今もある。** `LastUsed::record`（`boot_resolve.rs` 646〜679 行目）は `balloon.route == BalloonRoute::Argv` のときだけ `LastBalloon` を書かず、`LastShell` は常に書く。最後の段を新しい経路（`BalloonRoute` の新しい腕）で表せば、同じ分岐を広げるだけで要件 3 が成り立つ。
- **足す場所の候補は 3 つ**: (A) `boot_config.rs` に「鎖で決まらなければ最後の段」を包む関数を足す（`ghost_switch.rs` は呼び出しの数行）、(B) 純粋な鎖 `boot_resolve::resolve_balloon` に段 8 を足す、(C) 判断を純粋な鎖・I/O を `boot_config.rs` に分ける。`ghost_switch.rs` は 968 行で、どの案でも差分は数行に収まる。
- **調べが要る点**: 最後の段のバルーンが「読めない」ときは今の道では段 `windows`（採寸の失敗）で落ち、`error!` が複数行になる＝要件 4.4 の「段 `balloon` の 1 件」と合わない。起動で決まらなかったときの理由を 1 件の記録に載せる場所（告知の `alert` の行か、別の行か）も決めが要る。

## 2. 今の姿（Current State）

### 2.1 決め方の鎖と呼び手

| 場所 | 中身 |
| --- | --- |
| `crates/areka-session/src/boot_resolve.rs` 263〜353 行目 `resolve_balloon` | 純粋な鎖。段 1 argv → 2 記憶 → 3 descript（`default.balloon.path` → `balloon`）→ 4 同梱 → 5 唯一 → 6 既定（`DEFAULT_BALLOON_FOLDER`＝`areka-balloon`・34 行目）→ 7 無作為。候補 `listed` が空なら 332 行目で `Err(NoBalloon { balloon_stores })`。乱数は `pick` で注入。 |
| `crates/areka-session/src/boot_config.rs` 422〜456 行目 `resolve_balloon_for_ghost` | I/O の側。記憶・descript の 2 鍵・同梱・候補（`balloons_for`＝ゴーストの中が先・根の和が後）を読み、`ghost_balloon_hides_root` を残して鎖へ渡す。 |
| `boot_config.rs` 328〜344 行目（起動） | 位置の引数のバルーンがあれば鎖の段 1、無ければ `resolve_balloon_for_ghost`。`NoBalloon` は 343 行目で `AlertScene::BalloonMissing { balloon_stores }` に写して起動を止める。344 行目で `balloon_resolved`「バルーンを決めました」を 1 件。 |
| `crates/areka-session/src/ghost_switch.rs` 850〜866 行目（切り替え） | `resolve_balloon_for_ghost(&roots, &ghost.dir, pick_index)`。`NoBalloon` なら 857 行目 `failed("balloon", 置き場の列)`＝`ghost_switch_boot_failed stage="balloon"`（`error!`・823〜833 行目）。決まれば 860〜866 行目で `switch_balloon_resolved`「切替先のバルーンが決まりました」を 1 件。 |

`resolve_balloon_for_ghost` の呼び手は本番 2 か所（`boot_config.rs` 341・`ghost_switch.rs` 850）とテスト 7 か所（`boot_config_balloon_tests.rs` 58・263、`boot_config_roots_tests.rs` 72・90・109、`ghost_switch_balloon_tests.rs` 190、`crates/areka/src/session_tests/boot_config_input_tests.rs` 174）。**署名を変えるとテスト 7 か所の書き換えが要る**（要件 5.5 の「今のテストを書き換えずに」に当たる）。

`BalloonInputs { … }` を組む所は 4 か所（`boot_config.rs` 2・`boot_resolve_tests.rs`・`boot_resolve_balloon_tests.rs`）。純粋な鎖に入力を足すとこの 4 か所が変わる。

`BalloonRoute`（`boot_resolve.rs` 54〜63 行目）を `match` で網羅している本番のコードは無い（`==` の比較と `?` の Debug 表示だけ）。腕を足しても壊れる `match` は無い。ただし `hooks.rs` 80 行目と `crates/areka-runtime/src/frame/switch.rs` 664 行目に「`BalloonRoute` に腕を足さない」という注記がある（どちらも実行中のバルーンの差し替えを `Memory` で表す話で、本件とは別の場面）。

### 2.2 「今のバルーン」の表し方と届き方

- **切り替え**: `BootContext.current.balloon: BalloonDecision { route, dir, folder }`。起動の行で渡したバルーンなら `route = Argv`・`folder = None`・`dir = 渡したパス`。切替前のゴーストの中のバルーンなら `dir = <前のゴースト>\balloon\<名>`。
  - `boot_into` は 835 行目で `world.get_resource::<BootContext>().map(|c| c.roots.clone())` を取る。ここを `(c.roots.clone(), c.current.balloon.clone())` にすれば、追加の配線なしで今のバルーンが届く。
  - `switch_to`（638 行目）→ `between::boot_or_hold` → `boot_target` → `boot_into`、`switch_to_default`（743 行目）→ `boot_into` の両方が同じ `boot_into` を通る（`ghost_switch_between.rs` 59〜71 行目）。
  - `take_down`（682 行目）・`close_windows_for_restart`（702 行目）・本体の上書きの口（706 行目）は `current` に触らない。`current` を書き換えるのは `boot_into` の成功（882〜888 行目）と `hooks::set_current_balloon` だけ。⇒ 要件 1.5（既定のゴーストへ戻すときも切り替えの前のバルーン）はそのまま成り立つ。
  - shiori だけの読み直し（`rebuild_runtime_in_place`・`ghost_session_runtime.rs` 82〜84 行目）はバルーンを決め直さず `current.balloon` を使う＝本件の外。
- **起動**: 今のバルーンは無い。既定のゴーストの場所は `areka_ghost::catalog_roots::find_ghost(&roots, DEFAULT_GHOST_FOLDER)`（`switch_to_default` 746 行目と同じ引き方）で取れる。`resolve_boot_with` の中では位置の引数のゴーストが無いとき `listed`（293 行目）が既に手元にある。

### 2.3 前のゴーストのフォルダが、切替先を起こす前に消えうるか

- **ゴーストを消してから切り替える道は areka に無い。** `vanish` に当たるのは記憶の鍵 `areka.vanish.count` だけで、ゴーストのフォルダを消す実装は無い（Grep で確かめた）。ふつうの切り替えは前のゴーストのフォルダに触らない。
- 消えうる・中身が替わりうる場面（どれも areka が作る「消してから切り替える」ではない）:
  1. 利用者や外のプログラムが手で消す。
  2. ネットワーク更新（予約に起動の知らせ `boot_event` が在る切り替え・切替先は同じゴースト）の `delete.txt`（`crates/areka-update/src/delete.rs`）が、使っていたゴーストの中のバルーンを消す。
  3. 起動中のゴーストへ入れる一周（`install::desk::run_overwrite_between`・`ghost_switch.rs` 706 行目）。宛先は下敷き（既存の宛先）に書庫を上書きして組むので、ふつうは残る。`refresh` が付く書庫では古い中身が落ちうる。
  4. 並びから根を外す（`roots::remove_root`）。フォルダはディスクに残るので、場所で持つ今のバルーンは使える。
- 2・3 はいずれも切替先が同じゴーストの場面で、使っていたバルーンが消えていれば今も候補から消える。最後の段で使うはずのバルーンも消えていれば要件 1.6 の失敗になる（今と同じく既定のゴーストへ戻す道へ）。後退は無い。

### 2.4 フォルダが無い・読めないバルーンで起こしたときの今の道

- 決め方の鎖は場所が在るかを確かめない（候補の一覧は `scan_balloon_store` が `descript.txt` を読めたものだけ。今のバルーンは一覧を通らない）。
- 在らない・読めないバルーンの場所で `boot_into` を進めると、`reopen_ghost_windows` の採寸（`crates/areka-placement/src/measure.rs` 404〜438 行目 `measure_balloon_surface0`）が `error!`「measure: scope のバルーン面 0 の採寸に失敗」を scope ごとに残して `Err` を返し、`failed("windows", …)` になる（`ghost_switch.rs` 871〜874 行目）。
- ⇒ 要件 1.6 の「失敗として扱う」は今の道で成り立つ。ただし記録は段 `windows` で、`error!` は採寸の行＋`ghost_switch_boot_failed` の複数行になる（§4 の項 5）。
- 起こす前に「無い」を見分けるには、場所に `descript.txt` が在るかを見る（`scan_balloon_store` と同じ判定の一部）ことになる。

### 2.5 `LastBalloon` の書き方（経路ごと）

| 経路 | 書く所 | `LastBalloon` |
| --- | --- | --- |
| 初回の起動・既定への戻し | `boot_seam::on_boot_ok` → `record_last_used_at_boot`（`boot_seam.rs` 60〜95 行目） | `LastUsed::record` が `route != Argv` のとき書く |
| 切り替え（`GhostRoute::Switched`） | 起動の直後は書かない（`boot_seam.rs` 86〜93 行目）。定常に入ったとき `ghost_switch::record_steady_memory`（`ghost_switch.rs` 582〜626 行目）が `ctx.current.balloon` で書く | 同上 |
| 実行中のバルーンの差し替え | `hooks::record_last_skin` → `record_last_balloon`（`boot_resolve.rs` 698〜708 行目） | 書く（本件の外） |

`LastUsed::record` の分岐は `remembered(self.balloon.route == BalloonRoute::Argv, …)`（`boot_resolve.rs` 653〜658 行目）。記録は `last_used_skipped_argv`「argv で決まったので記憶を書き換えません」（718〜723 行目）と `last_used_recorded`（671〜677 行目・`balloon = "-"`）。最後の段の経路を足すなら、ここを広げ、記録の文面（argv の語）を分ける。`LastShell`・`LastGhost`・起動中の印は今のまま書かれる（要件 3.2 は手を入れずに成り立つ）。

### 2.6 決まったことの記録と読み手

| 記録 | 出す所 | 読み手 |
| --- | --- | --- |
| `balloon_resolved`「バルーンを決めました」（info・`route`・`dir`） | `boot_config.rs` 344 行目（起動で 1 回） | `tools/package.ps1` 153・446〜454 行目（**最初の 1 行**の `route=Companion` と `dir` の末尾を見る＝配布物の確かめ）・`crates/areka/tests/smoke_boot_loop_exit.rs` 160・185 行目（`route=Argv`・`route=Companion`）・`crates/areka/src/session_tests/boot_config_balloon_tests.rs` 85・138 行目（ちょうど 1 件）・`startup_install_real_run.rs` 123 行目・文書 `doc/pasta-real-run.md`・`doc/v0.1.0-gate-real-run.md` |
| `switch_balloon_resolved`「切替先のバルーンが決まりました」（info・`ghost`・`route`・`dir`） | `ghost_switch.rs` 860〜866 行目（切り替えの 1 回の起こしにつき 1 回） | `ghost_switch_balloon_tests.rs` 64〜92 行目（ちょうど 1 件・文面に「バルーンを決めました」を含まない） |
| `ghost_switch_boot_failed stage="balloon"`（error・`detail`＝置き場の列） | `ghost_switch.rs` 857 行目 | 個別に固定しているテストは無い（`ghost_switch_fallback_tests.rs` は件数だけを見る） |
| `alert`（error・`scene = BalloonMissing { balloon_stores }`） | `alert::raise`（`alert.rs` 303〜313 行目） | 告知の文面は `alert_tests.rs` 162〜214 行目 |

- 配布物には `balloon\areka-balloon` が入り、emo2 は同梱 `emo2-kakukaku` で決まる（段 4）。最後の段はこの場面では通らないので、`tools/package.ps1` の最初の行は変わらない（要件 4.3 と両立）。
- 起動の最後の段で既定のゴーストの鎖を回すと、その中の「当たらなかった」の警告（`last_balloon_not_found` など）と `ghost_balloon_hides_root` が emo2 について出うる。`balloon_resolved` は 344 行目の 1 か所だけなので、最後の段の判断を 343 行目より前に置けば 1 件のまま（要件 4.3）。

### 2.7 実機の試験 `crates/areka/tests/startup_install_real_run.rs`（195 行）

- **2 本とも起動で、切り替えではない**（要件の確かめと一致）:
  - 1 本目 `install_option_installs_calls_ghost_and_deletes_source`（54〜130 行目）: emo2 の根（`Launch::SampleRoot { name: "emo2" }`）に `--install <写し> --option callghost,deletesource`。121 行目で `ghost_resolved route=CallGhost` を確かめる。
  - 2 本目 `install_option_into_empty_root_boots_the_only_ghost`（133〜195 行目）: 空の根（`Launch::Empty`）に `--install <写し>`。192 行目で `route=Only`。
- 根への写しは **77 行目と 150 行目**の `copy_dir(&balloon_dir, &root.join("balloon").join(BALLOON))`。写す理由の注記は 63〜64 行目と 142 行目、名前の定数は 32 行目、検体の取り寄せは 57・136 行目、確かめは 122〜123 行目（`balloon_resolved` に `areka-balloon`）。
- 書庫 `vendors/sample_ghost/konnoyayame.nar` は `balloon` の付く項目を持たない（中を読んで確かめた: `install.txt` は `type,ghost`・`directory,konnoyayame` だけ、`ghost/master/descript.txt` にバルーンの鍵は無い）。⇒ 写しを外すと入れたゴーストの候補は 0。
- emo2 の検体は同梱のバルーンをゴーストの中に持つ（`ghost\emo2\balloon\emo2-kakukaku`・`sample-ghost-kit/src/bin/nar-sample-path.rs` 18 行目）。根の `balloon\` には無い。
- ⇒ 1 本目の写しを外して通すには**起動の最後の段**が要る。既定のゴーストの鎖を回すと、emo2 は記憶なし → descript（`vendors/sample_ghost/emo2.nar` の `ghost/master/descript.txt` にバルーンの鍵は無い＝書庫を読んで確かめた）→ 同梱 `emo2-kakukaku`（`install.txt` の `balloon.directory,emo2-kakukaku`・段 4）で決まる。要件 6.1 の `emo2-kakukaku` と合う。2 本目は根に emo2 が居ないので最後の段が無く、写しは残す（要件 6.3）。

### 2.8 行数（上限 1,000 行・`structure.md` 180 行目）

| ファイル | 行数 | 足すもの |
| --- | --- | --- |
| `ghost_switch.rs` | 968 | 案 A なら 835〜857 行目の数行（文脈から今のバルーンも取る・呼ぶ関数を替える）。rustfmt の折り返しで +3〜8 行の見込み＝1,000 行の内 |
| `boot_config.rs` | 621 | 最後の段の関数（30〜60 行）・起動の 341 行目の差し替え |
| `boot_resolve.rs` | 756 | `BalloonRoute` の腕・`LastUsed::record` の分岐・記録の文面（10〜25 行） |
| `ghost_switch_test_support.rs` | 811 | 土台に「根のバルーンを外す」「起動の行で渡したバルーンで起こす」口を足すなら数十行 |
| `ghost_switch_balloon_tests.rs` | 276 | 切り替えの最後の段のテスト（要件 5.1・5.2）。400〜550 行の見込み。溢れるなら `ghost_switch_balloon_fallback_tests.rs` に分ける |
| `ghost_switch_fallback_tests.rs` | 215 | 既定のゴーストへ戻す場面（要件 1.5）を置くなら |
| `boot_config_balloon_tests.rs` | 309 | 最後の段の関数の実ファイルのテスト |
| `boot_config_roots_tests.rs` | 178 | 起動の最後の段（`resolve_boot_with`）のテスト |
| `boot_resolve_balloon_tests.rs`／`boot_resolve_last_used_tests.rs` | 612／498 | 案 B・C の純粋な段・記憶を書かないことのテスト |

### 2.9 今の鎖を固定しているテスト（要件 5.5）

- `ghost_switch_balloon_tests.rs` 203〜219 行目 `switching_does_not_see_the_balloon_inside_the_previous_ghost`: 土台の根には `balloon\emo2-kakukaku` が在る（`ghost_switch_test_support.rs` 258〜261 行目）＝切替先 B の候補は 1 つ以上。**最後の段は通らないので、書き換えずに緑のまま**。最後の段が「今のバルーンを候補に混ぜる」形で入ると、B の descript が A の中のバルーンの `name` を指すこの場面で赤になる＝このテストが要件 1.4・5.5 の番人として働く。
- 同じファイルの他の 5 本（descript・番号付きの同梱・ゴーストの中・記憶）も候補が 1 つ以上の場面で、動かない。
- `boot_resolve_tests.rs` 364 行目（純粋な鎖の候補 0 で `Err(NoBalloon { … })`）: 案 A なら動かない。案 B で鎖に段を足すと、入力に今のバルーンが無いときの姿としてそのまま残せる（`BalloonInputs` の組み立てに欄が増える分の書き換えは要る）。`NoBalloon` に欄を足すと、この行の組み立ても変わる。
- `ghost_switch_fallback_tests.rs` の 4 本: 起動入力の作り口を据えない World なので、バルーンを決める前の `no_context` で落ちる（837〜849 行目）。最後の段は通らず動かない。
- `crates/areka/src/main_session_mark_fallback_tests.rs`・`crates/areka/src/mcp/mcp_tests.rs` の `FakeShiori::BalloonMissing` は、決まったバルーンの場所を起動入力の中だけ在らない場所へ差し替える偽で、決め方の鎖を通らない＝動かない。
- 動く（書き換える）のは実機の試験の 1 本目だけ（要件 6）。

### 2.10 テストの土台で場面を作れるか

- `SwitchRig`（`ghost_switch_test_support.rs`）の根は `balloon\emo2-kakukaku`・`ghost\A`・`ghost\B`（中のバルーンは持ち込まない・262〜270 行目）・`ghost\emo2`（検体のまま＝中に `emo2-kakukaku`）。
- 切替先の候補を 0 にするには、根の `balloon\emo2-kakukaku` を外す必要がある。土台の注記（258〜260 行目）は「写した直後の木を他のプロセスが握っていると拒まれるので移す・消すは使わない」とするが、同じファイルの兄弟テスト（`ghost_switch_balloon_tests.rs` 254 行目）は写した直後のゴーストの中のバルーンを `remove_dir_all` している。
- A を「A の中のバルーン」で起こす口は在る（`add_ghost_balloon_copy` 388〜392 行目・`boot_with_balloon` 467〜495 行目）。ただし複製の元は根の `balloon\emo2-kakukaku`（437 行目）なので、根を外すのは複製の後にする。
- 起動の行で渡したバルーンの場面（要件 1.3）は `boot_with_balloon` に `route: Argv` の決定を渡せば作れる。
- 既定のゴーストへ戻す場面（要件 1.5）で既定のゴーストの候補も 0 にするには、根の `ghost\emo2\balloon\` も外す。
- 起動の最後の段（要件 2）は `resolve_boot_with` を実ファイルの根で呼ぶテスト（`boot_config_roots_tests.rs`・`crates/areka/src/session_tests/boot_config_*_tests.rs`）の形で作れる（実ゴーストは要らない）。

## 3. 要件と今ある部品の対応

| 要件 | 今ある部品 | ギャップ |
| --- | --- | --- |
| 1.1 切り替えで候補 0 → 今のバルーン | `ctx.current.balloon`・`boot_into` | **Missing**: 最後の段そのもの・経路の表し方 |
| 1.2 候補 1 つ以上は今の並び | `resolve_balloon` | 無し（触らなければ保たれる） |
| 1.3 起動の行で渡したバルーン | `current.balloon.route == Argv`・`dir` が渡したパス | 無し（最後の段が `current` を使えば成り立つ）。`folder = None` を新しい決定へどう写すかを決める |
| 1.4 前のゴーストの中のバルーン | `current.balloon.dir` | 無し。「候補へ混ぜない」は案 A／C なら構造で成り立つ |
| 1.5 既定のゴーストへ戻すとき | `switch_to_default` → `boot_into`・`current` は未更新 | 無し（`boot_into` の最後の段が両方で効く） |
| 1.6 フォルダが無い・読めない | 採寸の失敗 → 段 `windows` | **Constraint**: 「無い」を段 `balloon` で出すなら起こす前の確かめが要る。「読めない」は今の道（段 `windows`） |
| 1.7 窓・イベント・台本は同じ手順 | `boot_into` の後半 | 無し |
| 2.1 起動で候補 0 → 既定のゴーストのバルーン | `find_ghost`・`resolve_balloon_for_ghost` | **Missing**: 起動の最後の段。位置の引数のゴーストのときの目録の読み方は **Unknown**（決めが要る） |
| 2.2 既定のゴーストが無い・自身・決まらない → 今の告知 | `AlertScene::BalloonMissing` | 「自身」の判定（`GhostDecision.folder` と `DEFAULT_GHOST_FOLDER` の `same_folder_name`・位置の引数なら `folder = None`）を決める |
| 2.3・2.4・2.5 | 今の道 | 無し |
| 3.1 記憶を書かない | `LastUsed::record` の `route == Argv` の分岐 | **Missing**: 新しい経路を分岐へ足す・記録の文面 |
| 3.2 ほかの記憶・印は同じ | `LastUsed::record`・`record_steady_memory` | 無し |
| 3.3 次は決め直す | 記憶を書かないので自然に成り立つ | 無し |
| 4.1 警告 1 件 | — | **Missing**: 新しい `warn!` の記録（イベント名・欄） |
| 4.2 決まった記録に経路 | `route = ?balloon.route` | 新しい腕の Debug の綴りで載る（腕の名前を決める） |
| 4.3 起動の行は 1 件 | 344 行目の 1 か所 | 無し（最後の段を 343 行目より前に置く） |
| 4.4 決まらなかったら error 1 件・理由つき | 切り替え: `failed("balloon", detail)`。起動: `alert` の行 | **Constraint**: 理由を `detail`／告知の場面へどう運ぶか（`NoBalloon` に欄を足す・包む型を作る・`AlertScene` に欄を足す）。「読めない」は段 `windows` になる（§4 の項 5） |
| 4.5 新しい窓を出さない | — | 無し |
| 5.x 決定論のテスト | `SwitchRig`・`capture`・`pick` の注入 | 土台に「根のバルーンを外す」口が要る見込み（§2.10） |
| 6.x 実機の試験 | 77・150 行目の写し | 1 本目の写しと注記を外し、確かめを置き換える |
| 7.x 文書 | `doc/COMPAT_ARCHITECTURE.md` 408 行目（§8「【上書き】起動時にバルーンを決める段の並びと、同梱の最初の 1 個」） | 行の中に最後の段を書き足す |

## 4. 要件の下書きとコードの食い違い・確かめが要る点

1. **行番号の誤り**（`requirements.md` 30 行目）: 「根の `balloon\` に既定のバルーンを写している（71・147 行目）」とあるが、71 行目は `.arg("callghost,deletesource")`、147 行目は `.deadline(...)`。写しは **77・150 行目**（注記は 63〜64・142 行目、定数は 32 行目）。中身の読み（2 本とも起動・経路 `CallGhost`／`Only`・emo2 は中に `emo2-kakukaku`）は正しい。
2. **要件 4.4 と 1.6 の「読めない」**: 最後の段のバルーンが「読めない」（フォルダは在るが面が組めない）とき、今の道では段 `windows` の失敗（`measure.rs` 411〜421 行目の `error!` が scope ごと＋`ghost_switch_boot_failed stage="windows"`）になる。要件 4.4 の「切り替えでは今の `ghost_switch_boot_failed stage="balloon"` の記録をこの 1 件とする」「1 回の決めにつき 1 件」と合わない。起こす前に読めるかまで確かめる（採寸と同じ読みを前に出す）のは重い。「無い（`descript.txt` が無い）」だけを段 `balloon` で見分け、「読めない」は今の段 `windows` の失敗に任せる、と要件を読み替える案がある。
3. **要件 4.4 の起動の側**: 起動で決まらなかったときの `error!` は今 `alert`（`scene = BalloonMissing { balloon_stores }`）の 1 行だけ。理由（既定のゴーストが無い・自身である・そのバルーンも決まらない）を同じ 1 件に載せるなら `AlertScene::BalloonMissing` か `NoBalloon` に欄が要る（告知の文面は変えない＝境界の「告知の文面と出し方」の外）。別の `error!` を足すと起動の失敗の `error!` が 2 件になる。
4. **要件 2.1 の「起動の行でバルーンを渡さずに」**: 位置の引数でゴーストだけを渡した起動（`argv_ghost` が在り `argv_balloon` が無い）もこの条件に入る。この場面は今「目録の外なので読まない」（`boot_config.rs` 260 行目の注記）。最後の段のために目録を読むか、位置の引数のゴーストでは最後の段を持たないかを決める。また `GhostDecision.folder` は位置の引数では `None` なので、要件 2.2 の「自身である」は場所での比べになる。
5. **要件 5.5 と関数の署名**: `resolve_balloon_for_ghost` に引数を足すと、今の鎖を固定しているテスト 7 か所の呼び出しを書き換えることになる。署名を保つ（包む関数を足す）なら書き換えは 0。
6. **既定のゴーストの鎖の記録**（要件 4.1・4.3 の周り）: 起動の最後の段で emo2 の鎖を回すと、emo2 について `last_balloon_not_found` 等の警告と `ghost_balloon_hides_root` の info が出うる。「警告は 1 回の決めにつき 1 件」（要件 4.1）を最後の段の警告だけと読むか、鎖の中の警告も数えるかを決める。
7. **SSP の振る舞いの記述**（`requirements.md` 20 行目）: 「SSP 2.9 では指定のバルーンが一覧に無いゴーストへ切り替えると既定のバルーンを使った」は完了 spec の実測の引用で、コードからは確かめられない（本分析の対象外）。

## 5. 実装の案

### 案 A: `boot_config.rs` に包む関数を足す（既存の部品を広げる）

- `resolve_balloon_for_ghost` はそのまま。新しい関数（例: 「決まらなければ最後の段」）が `resolve_balloon_for_ghost` を呼び、`NoBalloon` のときだけ最後の段を見る。
  - 切り替え: 渡された今のバルーン（`&BalloonDecision`）の場所に `descript.txt` が在れば、経路を最後の段にした決定を返し `warn!` 1 件。無ければ理由つきで決まらない。
  - 起動: `find_ghost(roots, DEFAULT_GHOST_FOLDER)` で既定のゴーストを引き、起動するゴースト自身でなければ `resolve_balloon_for_ghost(roots, <emo2>, pick)` を回す。
- `ghost_switch.rs`: 835 行目で今のバルーンも取り、850 行目の呼び出しを替える（数行）。
- `boot_config.rs` 341 行目: 呼び出しを替える。
- `boot_resolve.rs`: `BalloonRoute` に腕（1 つか 2 つ）、`LastUsed::record` の分岐を広げる。
- テスト: `boot_config_balloon_tests.rs`（関数の実ファイルのテスト）・`boot_config_roots_tests.rs`（起動）・`ghost_switch_balloon_tests.rs` か新しい兄弟（切り替えの通し）・`boot_resolve_last_used_tests.rs`（記憶）。
- ✅ 今の鎖とそのテストに触らない（要件 5.5）。`ghost_switch.rs` の差分が最小（`instant-to-interrupt-ticks` との重なりは呼び出しの数行だけ）。後の `shell-companion-balloon`（`resolve_balloon_for_ghost` の中を並べ替える）と互いに邪魔しない。
- ❌ 最後の段が純粋な鎖の外に出る（「段の並び」が 2 か所に分かれる）。判断の単体テストは実ファイルの根が要る。

### 案 B: 純粋な鎖 `resolve_balloon` に段 8 を足す

- `BalloonInputs` に「最後の段の候補」（`Option<&BalloonDecision>` など）を足し、`[] =>` の腕（332 行目）で `Some` ならそれを返す。
- 起動の側は既定のゴーストの決定を先に作って渡すことになる＝候補が在るときも emo2 の鎖を回す（余計な I/O と emo2 の警告）。避けるなら遅延の閉包を渡す形になり、純粋さが崩れる。
- ✅ 段の並びが 1 か所にまとまる。純粋なテスト（`boot_resolve_balloon_tests.rs` の形）で段を固定できる。brief の「鎖の最後（`NoBalloon` の前）の段」に字面で一致。
- ❌ `BalloonInputs` を組む 4 か所が変わる（テスト 2 ファイルを含む）。場所が在るかの確かめ（I/O）は鎖の外に残る。起動の側の材料を先に作る負荷か、遅延の形の複雑さ。

### 案 C: 判断は純粋な鎖・I/O は `boot_config.rs`（混ぜる）

- 純粋な関数（例: 「候補が 0 のときの最後の段の判断」＝最後の段の候補と、在るかどうかの事実を受けて決定か理由を返す）を `boot_resolve.rs` に置き、記録もそこで出す。I/O（在るかの確かめ・既定のゴーストの鎖）は `boot_config.rs` の包む関数が集めて渡す。
- ✅ 判断と記録の文面を純粋なテストで固定でき、今の鎖の入力と署名は変わらない。
- ❌ 関数が 2 つに分かれ、案 A より配線が少し多い。

### 比べ

| | 今の鎖・テストへの影響 | `ghost_switch.rs` の差分 | 判断の純粋なテスト | 後の spec との重なり |
| --- | --- | --- | --- | --- |
| A | 無し | 数行 | 実ファイルの根で | 小 |
| B | `BalloonInputs` の 4 か所 | 数行 | できる | `shell-companion-balloon`・`dev-folder-alias` が同じ鎖を触る |
| C | 無し | 数行 | できる | 小 |

## 6. 規模と危うさ

- **規模: S**（3〜6 タスク）。今ある部品（`current.balloon`・`resolve_balloon_for_ghost`・`find_ghost`・`LastUsed::record` の分岐・`SwitchRig`）の組み合わせで、新しい依存・新しい境界・並行の設計は無い。
- **危うさ: 低〜中**。決め方の中身は単純。中なのは、(1) 記録の件数の約束（要件 4.1・4.4）と今の失敗の道（段 `windows`・`alert`）の形の合わせ方、(2) 土台で根のバルーンを外す操作の Windows での安定（写した直後の削除）、(3) 実機の試験の 1 本目の確かめの置き換え（実機で回す・所要 40 秒前後）。

## 7. 設計の段への申し送り

### 決めごと（要件の討議の議題の候補）

1. **切り替えの最後の段で使うもの**（仮定 A1）: `BootContext.current.balloon`（起動の行で渡したもの・実行中に選び直したものを含む）。コードの上ではそのまま届く。
2. **起動の最後の段**（仮定 A2）: 既定のゴーストの鎖（記憶を含む全部の段）で決まるバルーンか、emo2 の同梱に限るか。位置の引数でゴーストを渡した起動で目録を読むか（§4 の項 4）。
3. **経路の表し方**: `BalloonRoute` に腕を足す（1 つ＝最後の段・どの代わりかは警告の欄で／2 つ＝今のバルーン・既定のゴーストのバルーン）か、腕を足さず別の印を持つか。腕の名前が `balloon_resolved`・`switch_balloon_resolved` の `route=` に出る（要件 4.2）。`hooks.rs` 80 行目の「腕を足さない」は実行中の差し替えの話で、本件で足すかは別に決める。
4. **置き場所**: 案 A（`boot_config.rs` に包む関数）・案 B（純粋な鎖に段 8）・案 C（純粋な判断＋I/O の包み）。
5. **「無い」「読めない」の見分けと記録**（§4 の項 2）: 起こす前に `descript.txt` の有無だけを確かめて「無い」を段 `balloon` の 1 件にし、「読めない」は今の段 `windows` の失敗に任せるか（要件 4.4 の読み替え）、起こす前に採寸まで確かめるか。
6. **決まらなかった理由の運び方**（§4 の項 3）: `NoBalloon` に理由の欄を足す（`boot_resolve_tests.rs` 364 行目の組み立てが変わる）・包む型を新しく作る・`AlertScene::BalloonMissing` に欄を足す・別の `error!` を足す（件数が 2 になる）。
7. **既定のゴーストの鎖の中の警告を数えるか**（§4 の項 6）。
8. **記憶を書かないときの記録の文面**: 今の `last_used_skipped_argv`（「argv で決まったので」）を広げるか、別のイベントにするか。
9. **土台の作り**: `SwitchRig` に根のバルーンを外す口（または根へ写さない作り）と、既定のゴーストの中のバルーンを外す口を足すか（要件 5.1〜5.3）。

### 調べが要る点（Research Needed）

- 写した直後の検体の木を `remove_dir_all` で外す操作が、全体テストの負荷の下で安定するか（`ghost_switch_test_support.rs` 258〜260 行目の注記と、`ghost_switch_balloon_tests.rs` 254 行目の実例の食い違い）。
- 最後の段で起こしたゴーストで、実行中のバルーンの選び直し（メニュー `balloon_frame.rs` 33 行目の `balloons_for`）に今のバルーンが一覧に出ない（印の付く項目が無い）ことの見え方。境界の外だが、利用者の目に触れる。

## 8. 次の段

- 要件の討議（`/kiro-requirements-discussion ghost-switch-balloon-fallback`）で §7 の決めごとと §4 の食い違い（特に項 1・2・3・4）を扱う。
- 要件の承認の後、`/kiro-design ghost-switch-balloon-fallback` で設計へ進む。

## 9. 設計の段（2026-11-28・`/kiro-spec-design -y`）

### 9.1 要約
- **発見の種類**: 軽い発見（既存の鎖の拡張）。外の依存の調べは無し（新しい依存は 0）。
- **使った手引き**: `kiro-spec-design` の `rules/`（design-principles・design-discovery-light・design-synthesis・design-review-gate）と、`.kiro/settings/templates/specs/` の design／research の型。ほかの skill は使っていない。
- **確かめたコード（main `b05e652f` の上）**: `boot_resolve.rs`（`BalloonRoute`・`resolve_balloon`・`LastUsed::record`・`remembered`）・`boot_config.rs`（`resolve_boot_with`・`resolve_balloon_for_ghost`・`BootContext`）・`ghost_switch.rs`（`boot_into`・`switch_to_default`・`record_steady_memory`）・`boot_seam.rs`（`record_last_used`）・`hooks.rs`（`set_current_balloon`）・`alert.rs`（`raise`）・`areka-ghost` の `catalog_roots.rs`（`find_ghost`・`same_root`）・テストの土台 `ghost_switch_test_support.rs`・`ghost_switch_balloon_tests.rs`・`boot_config_balloon_tests.rs`・`boot_config_roots_tests.rs`・`boot_resolve_last_used_tests.rs`・`crates/areka/tests/startup_install_real_run.rs`・`doc/COMPAT_ARCHITECTURE.md` 408 行目。

### 9.2 発見したこと（ギャップ分析への追記）
- `remembered` は「`Argv` でないのに `folder` が無い」と `last_used_folder_missing` の警告を出す。切り替えの最後の段で今のバルーンが起動の行で渡したもの（`folder = None`）だと、新しい経路をこの分岐に通すと警告が出てしまう。⇒ `Kept`・`DefaultGhost` は `folder` の有無を見ずに書かない分岐に入れる。
- `last_used_skipped_argv` の件数は `boot_resolve_last_used_tests.rs` の 6 か所が固定している。⇒ `Argv` の記録は変えず、最後の段は別の info（`last_used_skipped_last_resort`）にする。
- `alert::raise` は告知のたびに `error!(event = "alert")` を必ず 1 件残す。起動で決まらなかった理由を同じ 1 件に載せるには `AlertScene::BalloonMissing`（`alert.rs`）に欄が要り、`alert.rs` は同じウェーブの約束の触ってよいファイルの外。⇒ 前提 A1（理由は新しい `boot_balloon_unresolved` に載せ、告知の行は今のまま）。
- `areka-ghost` に「バルーンのフォルダか」を答える公開の関数は無い（`scan_balloon_store` は非公開）。⇒ 「無い」の見分けは `descript.txt` がファイルとして在るかの 1 行で足りる（決めたこと 4 の字面どおり）。
- `SwitchRig` は `boot_with_balloon`（任意の `BalloonDecision` で A を起こす）・`add_ghost_balloon_copy`・`plant_boot_record`・`wait_steady` を持ち、`FakeShiori::WiringFail` で切替先を段 `boot` で落とせる。⇒ 土台を変えずに切り替えの 4 場面を組める。
- 動いているゴーストの窓が握るバルーンのフォルダを消すのは Windows で拒まれうる。⇒ 「今のバルーンが無い」の切り替えの場面は、フォルダを消さず起動の文脈の今のバルーンの場所を差し替えて作る。

### 9.3 まとめ（synthesis）
- **一般化**: 切り替えと起動の最後の段は「鎖が `NoBalloon` を返したときだけ、候補の外から 1 つを持ってくる」同じ形。入力の違い（今のバルーン／既定のゴースト）を `LastResort` の 2 つの腕で表し、口・警告・失敗の語彙を 1 つにした。
- **作るか使うか**: 既存の部品（`resolve_balloon_for_ghost`・`find_ghost`・`same_root`・`same_folder_name`・`BootContext.current`・`LastUsed::record`）だけで組む。新しい依存・新しい層は無い。
- **簡素化**: 純粋な判断の関数（案 C）は、I/O の答えの場合分けを書き直すだけなので作らない。`resolve_balloon_for_ghost` の署名・`BalloonInputs`・`NoBalloon`・`AlertScene` は変えない。土台 `ghost_switch_test_support.rs` も変えない。

### 9.4 判断

#### 判断: 最後の段の置き場所（§5 の案 A を採る）
- **背景**: 決めたこと 1・2・4、要件 1.2・4.1・5.5。
- **比べた案**: A＝`boot_config.rs` の包む口／B＝純粋な鎖に段 8／C＝純粋な判断＋I/O の包み。
- **採った形**: A。最後の段の入力はどれも I/O で、しかも候補が 0 のときにだけ要る。B は起動の側の材料（既定のゴーストの鎖の答え）を毎回先に作るか閉包で遅らせるかになり、前者は候補があるときにも既定のゴーストの鎖の記録を出して 4.1 の「今のまま」に反し、後者は鎖の純粋さを崩す。鎖の外に置けば「候補の一覧に混ぜない」（決めたこと 1）が構造で守られる。C は同じ場合分けを二度書くだけになる。
- **代わりに負うもの**: 段の並びの説明が鎖と口の 2 か所に分かれる。口の doc コメントと §8 の行に並び全体を続けて書いて補う。

#### 判断: 経路の腕を 2 つにする（前提 A2）
- **背景**: 要件 4.2（決まった記録に最後の段と分かる経路）・3.1（記憶を書かない）。
- **比べた案**: 1 つの腕（例 `LastResort`）＋どの代わりかは警告の欄だけ／2 つの腕（`Kept`・`DefaultGhost`）。
- **採った形**: 2 つ。起動の「バルーンを決めました」と切り替えの「切替先のバルーンが決まりました」の 1 行だけで、どの代わりかが読める。警告の欄の `route` も同じ値で足りる（別の「代わりの種類」の欄を持たない）。

#### 判断: 記憶を書かない経路の問いを `BalloonRoute` に置く
- **採った形**: `BalloonRoute::writes_memory`。`LastUsed::record` はこれだけを見る。`Argv` の今の記録（`last_used_skipped_argv`）は件数を固定しているテストのため変えず、`Kept`・`DefaultGhost` は `last_used_skipped_last_resort` を出す。

#### 判断: 「既定のゴースト自身か」の比べ（前提 A3）
- **採った形**: フォルダ名を持つゴースト（目録から決まった・`--ghost` の指し先）は `same_folder_name`、位置の引数のゴースト（`folder = None`）は `same_root` で場所を比べる。目録から決まったゴーストは `prepare_ghost` で書ける置き場の複製へ場所が替わりうるので、場所でなくフォルダ名で比べる。位置の引数のゴーストは目録の外かもしれないので場所で比べる（`D:\dev\emo2` のような開発の複製は「自身」に当たらず、根の emo2 のバルーンを使える）。

#### 判断: 決まらなかった理由の運び方
- **採った形**: 口は `BalloonUnresolved { balloon_stores, miss }` を返し、記録は呼び手が 1 件だけ出す。切り替えは今の `ghost_switch_boot_failed stage="balloon"` の `detail` に表示を載せる（要件 4.4 の指定どおり）。起動は `boot_balloon_unresolved` を 1 件出してから、今の `AlertScene::BalloonMissing { balloon_stores }` を返す（前提 A1）。

### 9.5 危うさと手当て
- 既定のゴーストの鎖は既定のゴーストの記憶を読むので、その記憶のバルーンが消えていると `last_balloon_not_found` が出る（4.1 のとおり数えない・テストは最後の段の警告だけを数える）。
- 切り替えのテストで根の `balloon\` と `ghost\emo2\balloon\` を `remove_dir_all` で空にする。写した直後の木の削除は兄弟テスト（`ghost_switch_balloon_tests.rs` 254 行目）に前例がある。全体テストの負荷の下で揺れたら、土台に「根の置き場へ写さない」作り口を足す（テストの本質は変えない）。
- 最後の段で起こしたゴーストで実行中にバルーンを選び直すと、メニューの一覧（`balloons_for`）に今のバルーンが出ない（印の付く項目が無い）。境界の外（要件の Out of scope「実行中に選び直す道」）。
- `hooks.rs` 80 行目・`areka-runtime/src/frame/switch.rs` 664 行目の「`BalloonRoute` に腕を足さない」の注記は、実行中の差し替えを `Memory` で表す話で、本仕様の後も正しい（触らない）。

### 9.6 設計の討議への申し送り（未決）
1. 起動で決まらないときのエラーの 1 件（前提 A1）。
2. 経路の腕の数と名前（前提 A2）。
3. 「既定のゴースト自身か」の比べ方（前提 A3）。
