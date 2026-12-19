# ギャップ分析: shell-hover-animation

- 日付: 2026-12-18（main `0bc5cd0c5` の上の worktree・`6544713e1`）
- 入力: `requirements.md`（要件 1〜10・仮定 A1〜A9）・`brief.md`（棚卸57の再測定の節を含む）・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` のウェーブ C43 の表・`logging.md`）
- やり方: コードを Grep／Read で引き、既存の型と経路に要件を 1 つずつ当てた。外のクレートの調べは要らなかった（使うのは workspace の中の型だけ）。

## 1. 要約

- **既存の型と経路でほぼ組める**。interval の読み手（`read_interval`）・seriko の表の引き金（`LoopTrigger`）・着せ替えの集合（`BindSet`）・入力の出入りの純関数（`plan_hover`）・seriko への送り口（`SessionHooks::seriko_sink`）がそろっている。新しく作るのは「当たり判定の名前で点け消しする控え」と、入力から seriko への知らせ 1 種類だけ。
- **brief の「触るファイル」の外に手が届く箇所が 3 つある**。外形の数え方（`crates/areka-emo-compose/src/plan_extent.rs`・仮定 A7）、hover の鍵を seriko へ運ぶ所（`crates/areka-seriko/src/bind.rs`）、ゴーストの読み直しで着せ替えを持ち越す所（`crates/areka-runtime/src/shell_carry.rs`・要件 4.5）。どれも C43 のほかの 5 本とは重ならない。
- **仮定と食い違う事実が 4 つある**（7 節）。特に、SHIORI の出入りは「カーソルが動いたときだけ」と `mouse-click-wheel-events` の要件 9 が決めているので、面が替わったときの見直し（A2）は SHIORI 向けの控えと分けて持つ必要がある。網羅台帳の既存の 7 行が組み合わせの語の一覧を書いているので、要件 9.4 の「行を変えない」は成り立たない。
- 推す方向は C（既存の拡張＋兄弟の新しいファイル）。規模は M〜L（16〜20 タスクの見込み）、危険度は中。

## 2. 今のコード（要件ごとの対応表）

印: **有**＝そのまま使える／**拡**＝足せば使える／**無**＝無い／**制**＝制約あり／**未**＝調べが要る

| 要件 | 今の資産 | 状態 | 所見 |
|---|---|---|---|
| 1.1〜1.2 hover の語の読み | `crates/areka-parsers/src/shell/interval.rs`（112 行）の `read_interval`・`read_combination`・`WORDS`（8 語） | 拡 | 今は `hover,閉じる` は `read_word` が `Interval::Other("hover")` にし、seriko の表が `debug!` で落とす（既定の記録の段で見えない）。`hover+runonce,頭` は `CombinationFault::UnknownWord` の `warn!`。`WORDS` に語を足し、末尾の欄を「名前」として読む枝を足す。 |
| 1.3 名前の見比べ | `areka_parsers::shell::CollisionName`（大文字小文字を変えない opaque）・入力の `HoverState.region: Option<String>` | 有 | 当たり判定の解き方が返す名前は書いたままなので、完全一致で比べられる。 |
| 1.4 3 つの書き場所 | `decode.rs` の 474 行（新書式）と 529 行（旧書式）が両方 `read_interval` を呼ぶ | 有 | 読みを 1 か所に足せば 3 つとも効く。`decode.rs` は触らずに済む見込み。 |
| 1.5〜1.7・6.1 読まない形の記録 | `RefusedCombination`＋`CombinationFault`（`model.rs`）・`table_combination.rs` の `warn_refused` | 拡 | `CombinationFault` に理由（名前が無い・欄が多い・`runonce` 以外の語をつないだ）を足すと、記録の形（面・animation・元の綴り・理由）は今のまま使える。 |
| 1.8 hover を含まない interval | `Interval` の 3 つの見分け（`needs_bind`・`is_always`・`is_bind_lottery`）は腕を全部書いた `match` | 制 | 腕を足すとコンパイルが止まって教える。外の使い手（`areka-emo-compose` の `plan.rs`・`plan_extent.rs`・`fold.rs`・`nesting.rs`・`import.rs`、`areka-emo-atlas` の `manifest.rs`）は見分けのメソッド経由なので、見分けの答えを決めれば合成の側は変わらない。 |
| 2 乗っている間ループ | `LoopTrigger::Always`（`timeline::always_at`）・`Playback`・`stopped_always` | 拡 | 起点つきで繰り返す時計はある。ただし `Interval::is_always()` を真にすると、合成が「欄が無くても経過 0 の絵を描く」（`plan.rs` 534・669 行）ので要件 2.7 に反する。hover は `is_always()` を偽のまま、seriko が置くコマだけで描く形にする。 |
| 3 乗るたびに 1 回 | `LoopTrigger::Runonce`・`Armed`（`trigger.rs`）・`once_first` | 拡 | 1 回の再生と「終わった後の絵」は `runonce` の道を使える。始まりの合図が「面に入った」から「乗った」に替わるだけ。 |
| 4 bindgroup の hover の鍵 | `crates/areka-parsers/src/package/resolve_bind.rs`（296 行）・`model.rs`（141 行）の `ScopeBinds`・seriko の `DefaultBinds::from_groups`／`BindResolver::from_groups`（`bind.rs`） | 拡 | 今は `.hover` の鍵は読まれず、記録も無い。`ScopeBinds` に欄を足し、`from_groups` で seriko へ運べば `areka-runtime` の `assets.rs` は触らずに済む。 |
| 4.2〜4.4 見た目の ON | `ScopeStates::current_binds`（`state.rs`）→ `DisplayCommand::Show { binds }` → 合成の `push_bind_layer`・`is_gated_animation` | 拡・制 | 合成は `binds` だけを見て着せ替えの絵を足すので、seriko が「着ている組 ∪ 乗っている組」を Show に載せれば合成は変わらない。ただし `current_binds` は `apply_bind` の積み上げ元でもあり、40 か所から読まれる。和を `current_binds` に混ぜると `\![bind,…,0]` を乗っている間に受けたとき hover の組が `dynamic_binds` に書き込まれる。「着ている組」と「見た目の組」を分けて持つ必要がある。 |
| 4.5 状態に反映しない | `crates/areka-runtime/src/shell_carry.rs` の `capture_for_reload` が `presenter.last_binds`（最後の Show の組）を控える | 制 | Show に和を載せると、乗っている最中にゴーストを読み直したとき hover の組が「着ている」として持ち越される。右クリックメニューの着せ替えの項目と着せ替えの保存は今のコードに無い（`crates/areka/src/menu/` に着せ替えの語は無い）。 |
| 4.6 SHIORI へ知らせない | 着せ替えのイベントは未実装（`dressup-change-events`） | 有 | 今は送る道が無い。将来その spec が「hover の ON は数えない」を守ればよい。 |
| 4.7 bindoption | `apply_named_bind` が `dynamic_binds` に当てるときだけ `exclusive`・`mustselect` を見る | 有 | 和を別に持てば bindoption は当たらない。 |
| 4.9 同じ組に hover の鍵が 2 行 | `crates/areka-parsers/src/kv/parse.rs` の `parse_kv_with_line` は `BTreeMap` で後の行が勝つ | 制 | 同じ鍵の 2 行目は読みの段で黙って消えるので、「最初の行を使い残りを `warn!`」は今の KV の読みではできない。生の行をもう 1 度なめるか、後勝ちにそろえるかを決める（議題 5）。 |
| 5.1〜5.3 出入りの判定 | `crates/areka-input/src/char_watch.rs`（326 行）の `watch_seat` → `hover_region.rs`（120 行）の `plan_hover` | 拡 | 出入りは間引きの前、毎刻みの `Input` の段で決まっている。同じ名前の当たり判定の間の移動は `p.region != region` の比べで出入りにならない（要件 2.6 と合う）。送り先を 1 つ足せばよい。 |
| 5.4 窓から出る | `watch_seat` の `leaving`（`PointerState` の持ち主が消えた窓）→ `HoverSighting::Away` | 有 | |
| 5.5 止めたまま面が替わる | 当たり判定を解くのは `moved` が真のときだけ | 無・制 | `mouse-click-wheel-events` の要件 9 が「SHIORI の出入りはカーソルが動いたときだけ」と決めている。`HoverState.region` を見直しで書き換えると次の移動で SHIORI へ送る出入りが変わり、要件 5.9 に反する。seriko 向けの名前を別の欄に持つ必要がある。面が替わったことを入力の側が知る口も無い（議題 2）。 |
| 5.6 窓が隠れる | `ghost_swap/windows.rs` が `WindowHidden` を入れ、`MouseWiring::set_muted(true)` | 無・未 | 入力の側は `WindowHidden` を見ていない。隠したときに OS が `WM_MOUSELEAVE` を出すか（＝`PointerState` が外れるか）は確かめていない。`char_watch` で `WindowHidden` の窓を `Away` として扱えば OS に頼らずに決まる。 |
| 5.7 メニュー | `hold::is_held()` は `send_mouse` の中だけで効く。Win32 のメニューの間も刻みは回る（`menu/trigger.rs` の `display` のコメント）・WinUI のメニューは模態でない | 拡・未 | seriko への知らせを `send_mouse` を通さずに送れば門に止められない。Win32 のメニューがマウスを取っている間に `PointerState` が更新されるか（離れたことが分かるか）は実機で確かめる。 |
| 5.8 窓ごと | `MouseWiring.hover` の鍵は窓の entity・`HoverState.scope` | 有 | seriko 側の鍵はスコープ（`ActorKey`）。 |
| 5.9 SHIORI を変えない | `send_hover` → `send_mouse` | 有 | 新しい送り先を `send_mouse` と別にすれば変わらない。 |
| 6.2・6.3 どこにも無い名前 | `SurfaceMaster.collisions`（`collision`・`collisionex` とも・`collisionex-regions` は着地済み）・`AnimationTable::from_world_and_films` | 拡 | 表を作るときに全部の面の名前を集めて見比べられる。hover の鍵の検査は `DefaultBinds` と表の両方が要るので、seriko の組み立て（起動と差し替え）の所で 1 回行う。 |
| 6.5 大文字 | `read_word` は小文字の完全一致 | 有 | `Hover` は今と同じく `Other`（`debug!`）。 |
| 7 トークの最中 | seriko は自分のスレッドで受け箱（`SerikoMsg`）を順に捌く・SHIORI を通らない | 有 | 合図と同じ受け箱に入るので、トークを止めない。 |
| 8.1 面の切り替え | `LoopRuntime::on_surface_changed`（`looper_stage.rs`）が前の面の再生と `armed` を捨てる | 拡・未 | 前の面の絵は今の道で消える。新しい面で乗っている名前の animation をすぐ始めるには、seriko がスコープごとに「今乗っている名前」を覚えておく必要がある。その名前は前の面の形での答えなので、入力の見直し（5.5）が届くまでの間の扱いを決める（議題 2）。 |
| 8.2 部品 | `parts_trigger.rs`（190 行）が `Armed` を部品で使う・`parts_drop.rs` の `gate` | 拡 | 名前は窓（一番上）の当たり判定の答えをそのまま部品に当てる。 |
| 8.3 外形 | `plan_extent.rs` は `needs_bind() \|\| is_always()` の animation の pattern だけを数える | 制 | `runonce`・`random` と同じ扱いの hover の animation は今の式では外形に数えられない。A7 を採るなら `plan_extent.rs`（brief の触るファイルの外）を直す（議題 6）。 |
| 8.4 hover の鍵の外形 | bind の animation は全部数える（`is_bind_lottery` を除く） | 有 | hover の鍵は `Interval` を変えないので今のまま。 |
| 9.2 SSP の測り | SSP の MCP（`mcp__ssp__*`）が使える | 未 | 実装の段で測る。 |
| 9.3 §8 の登記 | `doc/COMPAT_ARCHITECTURE.md` §8「interval の組み合わせ（`+`）」（658 行）に「組める範囲は 3 通りだけ」とある | 拡 | 4 通り目（`hover+runonce`）を足すので、この節の文も直す。 |
| 9.4 網羅台帳 | `doc/ukadoc-coverage/ledger/assets.toml` の 7 行が「使える語は `bind`・`always`・…」と組み合わせの語を列挙している | 制 | 新しい行は足さないが、既存の 7 行の語の列挙が古くなる（7 節の 4）。`doc/ukadoc-coverage/report/` は作り直す。 |
| 10 確かめ | 入力は `RegionSource::Mock`・`with_clock`、seriko は `actor_test_support.rs` ほか兄弟のテスト | 有 | 決定論のテストの支えはそろっている。 |

## 3. 実装の形の候補

### 案 A: 既存のファイルへ足すだけ

- `interval.rs`・`model.rs` に語と腕、`table.rs` に引き金、`looper.rs`・`actor.rs`・`state.rs` に控えと受け口、`char_watch.rs` に送り先を足す。
- 良い点: ファイルが増えない。
- 悪い点: `looper.rs`（928 行）・`actor.rs`（965 行）・`state.rs`（885 行）が 1,000 行の上限を超えるおそれが強い。brief の申し送り（`actor.rs` は中身を外へ）に反する。

### 案 B: 新しい部品として切り出す

- seriko に「hover の控え」を独立した型（例: スコープごとの今の名前・乗っている組・1 回の印）として新しいファイルに置き、`LoopRuntime` から 1 本の欄で持つ。入力にも「seriko 向けの出入り」を決める新しいファイルを置く。
- 良い点: 単体で試せる。既存の大きいファイルは数行だけ増える。
- 悪い点: 再生の道（`Playback`・`timeline`・`Armed`）と二重に持つと、`stop`・`-1`・部品の時計の決まりが食い違う（要件の Adjacent の「単独の `always`／`runonce` の決まりに従う」が崩れる）。

### 案 C: 混成（推す方向）

- **読み手**: `interval.rs` と `model.rs` に足す（`Interval::Hover { name, once }` か `CombinedInterval` に名前の欄を足す形かは設計で決める）。`resolve_bind.rs`・`package/model.rs` に鍵を足す。
- **seriko の表**: `LoopTrigger` に腕を 1 つ足す。`LoopTrigger` は `Copy` なので、名前は表が持つ名前の一覧の番号で引く形が要る（`String` を持たせると `Copy` が外れ、使う所が広く変わる）。
- **seriko の再生**: 再生そのもの（コマの進み・`stop`・`-1`・部品の時計）は今の `Playback`・`timeline`・`Armed` を使う。新しく持つのは「スコープごとの今の名前」と「見た目の組＝着ている組 ∪ 乗っている組」だけで、兄弟の新しいファイル（例 `looper_hover.rs`・`actor_hover.rs`）に置く。`SerikoMsg` の腕と `SerikoSink` の送り口は `actor.rs`・`actor_scope.rs` に数行。
- **入力**: `HoverState` に seriko 向けの名前の欄を足し、`plan_hover` と同じ純関数で seriko への出入りを決める。送りは `send_mouse` を通さず、`world.get_resource::<SessionHooks>()` の `seriko_sink` と `wintf::ecs::FrameTime` の時刻で送る（どちらも今 pub なので `areka-runtime` は触らない）。`crates/areka-input/Cargo.toml` の `areka-seriko` を普通の依存へ移す（`Cargo.lock` は変わらない）。
- 良い点: 再生の決まりを 1 か所に保ったまま、大きいファイルの増えを数行に抑えられる。
- 悪い点: 「見た目の組」と「着ている組」を分ける所で `current_binds` を読む 40 か所を 1 つずつ仕分ける手間がある（どれが見た目でどれが状態か）。

## 4. 触るファイルとウェーブ C43 の約束

| 区分 | ファイル | brief の一覧に在るか | C43 のほかの 5 本との重なり |
|---|---|---|---|
| 入力 | `crates/areka-input/src/{char_watch.rs, hover_region.rs}`・`Cargo.toml` | 在る | 0 |
| 入力 | `crates/areka-input/src/lib.rs`（651 行・`MouseWiring` の欄を足すときだけ） | 無い | 0 |
| 読み手 | `crates/areka-parsers/src/shell/{interval.rs, model.rs}`・`package/{resolve_bind.rs, model.rs}` | 在る | 0 |
| 読み手 | `crates/areka-parsers/src/kv/parse.rs`（4.9 を最初の行の勝ちにするなら） | 無い | 0 |
| seriko | `table.rs`・`table_combination.rs`・`looper.rs`・`looper_trigger.rs`・`looper_bind.rs`・`trigger.rs`・`parts_trigger.rs`・`parts_drop.rs`・`actor.rs`・`actor_scope.rs`・`state.rs`＋新しい兄弟のファイル | 在る | 0 |
| seriko | `crates/areka-seriko/src/bind.rs`（558 行・`DefaultBinds`／`BindResolver` に hover の鍵を運ぶ） | 無い | 0 |
| 合成 | `crates/areka-emo-compose/src/plan_extent.rs`（A7 を採るなら） | 無い | 0 |
| 実行系 | `crates/areka-runtime/src/shell_carry.rs`（4.5 の持ち越しを Show の組で直すなら） | 無い | 0（`other-ghost-talk` が触るのは同じクレートの `consumer_ledger.rs`・`lib.rs`、`window-snap` は `move_cue.rs`・`frame.rs`・`frame/*`） |
| 表示 | `crates/areka-emo-present`（Show に 2 つの組を分けて載せるなら） | 無い | 0（`taskbar-thumbnail` は `crates/areka/src/taskbar_button.rs` と wintf） |
| 文書 | `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/assets.toml` の 7 行・`report/` | §8 だけ在る | 許された重なり（別々の行・生成物） |

- C43 のほかの 5 本（`other-ghost-talk`・`window-snap`・`taskbar-thumbnail`・`scope-currentmonitor-property`・`version-info-menu`）の一覧と見比べ、どの候補も重ならない。`window-snap` の網羅台帳の行と `scope-currentmonitor-property` の `property.toml` は別々の行。
- brief の重なりの節にある「`window-snap` の ⑵（`shell/model.rs`）」は今の `window-snap` の一覧に無く、`shell/model.rs` を触るのは C45 の `window-snap-other-windows`（その brief の 87 行）。brief の書き方が古い。
- 一覧の外のファイルを触ると決めたら、ロードマップのウェーブ表の ① の欄を直す（C44 の入る条件にも `bind.rs`・`plan_extent.rs` を足すかを見る。C44 の `seriko-animation-options` は seriko の同じ所を触る）。
- 行数: `looper.rs` 928・`actor.rs` 965・`state.rs` 885・`table.rs` 684。上の 3 つは兄弟のファイルへ逃がす前提。

## 5. 規模と危険度

- **規模: M〜L（16〜20 タスクの見込み）**。brief の M（12〜16）に、面の切り替えの見直し（SHIORI 向けと分けた控え）・見た目の組と着ている組の仕分け・外形・持ち越しの 4 つが乗る。20 を超えるなら brief の案どおり bindgroup の鍵の側を切り出せる（ただし一度 spec にした後の分割は出さない方針なので、要件の段で決める）。
- **危険度: 中**。型と経路は既存で、知らない技術は無い。危ないのは、`current_binds` を読む 40 か所の仕分けを誤ると `\![bind]` の状態に hover の ON が混ざること、面の切り替えの時機（seriko の `\s` と表示層の面の確立の間の数フレーム）の 2 つ。

## 6. 設計の段で決めること（要件の討議の議題の候補）

1. **語の名前**（A1）: ukadoc では `mousehover*`（cursor ブレス）も `OnMouseHover` も「しばらく動かさない」の意味で hover を使う。areka の `hover` は「上に乗っている間」の意味になり、同じ語が別の意味を持つ。brief の制約「ukadoc の用語の型でそろえる」とどう合わせるか（`hover` のまま §8 に違いを書く／`mouseover`・`enter` などの別の語）。
2. **止めたまま面が替わったとき**（A2・要件 5.5・8.1）: 入力が面の替わりを知る口が無い。⑴ 入力が毎刻み表示層の今の面の番号（`presenter.current_surface_id`）を前の値と比べる（プル・`char_watch` の中だけで済む）、⑵ 表示層が面を確立したときに入力へ知らせる（プッシュ・`areka-emo-present` か `areka-runtime` を触る）、⑶ seriko が覚えた名前を新しい面にそのまま当て、入力の見直しで直す。開発者の方針（変わった時点が分かるならプッシュ・毎フレーム比べる案は推さない／1 フレーム遅らせない）との両立をどうするか。どの案でも、SHIORI 向けの `HoverState.region` は書き換えず、seriko 向けの名前を別に持つ（7 節の 1）。
3. **見た目の組の持ち方**（A3・要件 4.2〜4.5）: ⑴ seriko の中で「着ている組」と「見た目の組」を分け、Show には見た目の組だけを載せる（合成は変わらない・`shell_carry.rs` が見た目の組を着ている組として持ち越す穴が残るので、そこも直す）、⑵ Show に 2 つの組を分けて載せる（`areka-emo-present` と `shell_carry.rs` を触るが状態が混ざらない）、⑶ 純 `bind` の絵を seriko が呼ばれたときと同じにコマとして置く（Show の組を変えない・ただし bind の組み合わせや部品の門は着せ替えの組を見るので効かない）。
4. **ループの形の時計**（要件 2）: `Interval::is_always()` を偽に保ったまま、`always` の時計（`timeline::always_at`）を「乗った時刻」を起点に使うか、`runonce` の再生を終わりで始め直す形にするか。`stop` の止めた印（`stopped_always`）の扱いも決める。
5. **同じ組の hover の鍵が 2 行**（要件 4.9）: KV の読みが後の行を勝たせて前の行を黙って消すので、⑴ `resolve_bind.rs` で生の行をもう 1 度なめて最初の行を採り残りを `warn!`、⑵ 今の `.default`・`.name` と同じ後勝ちにそろえ、重複そのものは記録しない（要件の書き直し）、⑶ 後勝ち＋重複を `warn!`（`kv/parse.rs` に重複を返す口を足す）。
6. **外形**（A7・要件 8.3）: 今の外形は `bind` と `always` の animation しか数えず、`runonce`・`random` の絵は外形に入らない。A7 のとおり hover の animation を全部数えるなら `plan_extent.rs` に見分けを 1 つ足す。数えないなら `runonce` と同じ扱いになり、窓の外へはみ出した分は切れる（`plan_extent.rs` を触らない）。
7. **`LoopTrigger` に名前を持たせる形**: `Copy` を保つため、名前の一覧の番号で持つか、`(面, animation) → 名前` の表を別に持つか。
8. **窓が隠れたとき**（A6）: `char_watch` で `WindowHidden` の窓を窓の外と同じに扱うか、OS の `WM_MOUSELEAVE` に任せるか。前者は SHIORI へ送る出入りも決まるが、隠した席は `set_muted` で SHIORI へは送らないので要件 5.9 には触れない。
9. **1 回の形の途中で離れたとき**（A5）と **ループの形の止め方**（A4）: 要件の仮定のままでよいか。止め方は今の `always` の「途中で消す」の道（`on_surface_changed` と同じ捨て方）で組める。
10. **`hover` を含む組み合わせの範囲**（要件 1.7）: `bind+hover` を断る形で、§8 の「組める範囲は 3 通り」に 4 通り目（`hover+runonce`）を足す。`hover+runonce` の `once` の印は今の `once_first`（先の 1 回の後に繰り返す）と意味が違うので、`CombinedInterval` に載せるか別の腕にするか。

### 要件の討議での仕分け（2026-12-18）

- 要件の討議で開発者に諮る（何をするか）: 1（語の名前）・2 のうち「止めたまま面が替わったら見直すか」・3 のうち「着ている組と乗っている組をどう重ねるか」・5・6・8・9。
- 設計の段（`/kiro-design`）で決める（どう作るか）: 2 の見直しの口（プル・プッシュ・seriko の覚え）・3 の持ち方（⑴〜⑶）・4・7・10、8 節の調べ全部（SSP の測りは SSP の MCP で、要件 9.2 の結果として §8 に書く）。

## 7. 仮定と食い違う事実

1. **A2（面が替わったとき）**: `mouse-click-wheel-events` の要件 9 は「SHIORI の出入りはカーソルが動いたときだけ確かめ、止まったまま表情が替わっても送らない」と決めた（`.kiro/specs/completed/mouse-click-wheel-events/requirements.md` 173 行）。今の見張りの控え `HoverState.region` は SHIORI の出入りを決める 1 本だけなので、A2 の見直しでこれを書き換えると次の移動で SHIORI へ送る `OnMouseLeave`／`OnMouseEnter` が変わり、要件 5.9 と食い違う。A2 を採るには seriko 向けの名前を別の欄に持つ必要がある。brief の「1 フレーム遅らせない」とも、表示層が新しい面を確立してから入力が気付くまでの間が残る点で当たり合う。
2. **A3・要件 4.5（状態に反映しない）**: 着せ替えの保存と右クリックメニューの着せ替えの項目は今のコードに無い。今ある持ち越しはゴーストの読み直しの `shell_carry.rs` だけで、これは seriko の状態でなく表示層の最後の Show の組（`presenter.last_binds`）を控える。見た目の組を Show に載せる作りでは、乗っている最中の読み直しで hover の ON が着ている組として持ち越される。
3. **A7（外形）**: 「hover の語の animation は全部の pattern を外形に数え」は、今の外形の式（`bind` と `always` だけを数える）の外にある。brief の触るファイルに無い `crates/areka-emo-compose/src/plan_extent.rs` を直さないと成り立たない。
4. **要件 9.4（網羅台帳の行を変えない）**: 新しい行は要らない（前例: `currentghost.balloon.scope(ID).currentmonitor.dpi` は「ukadoc に無い名前なので台帳に行は無い」）。しかし `assets.toml` の既存の 7 行が「使える語は `bind`・`always`・`runonce`・…」と組み合わせの語を列挙し、範囲の外は `warn!` と書いている。`hover+runonce` を動かすとこの 7 行が古くなるので、行の文を直す必要がある（行を足さず、文だけ直す）。
5. **A1（同じ組の 2 行目以降）**: 要件 4.9 の「最初の行だけを使う」は、descript の読み（`parse_kv_with_line`）が同じ鍵を後の行で上書きするので、今の読みのままでは実装できない（議題 5）。
6. **A1（語の名前）**: ukadoc で `hover` は「しばらく動かさない」の意味（`mousehover*`）。仮定の語は ukadoc の用語と意味がずれる（議題 1）。

A4・A5・A6・A8・A9 と食い違う事実は見つからなかった（A6 は OS が隠した窓に `WM_MOUSELEAVE` を出すかが未確認・8 節）。

## 8. 調べが要るもの（Research Needed）

- 交代モードで窓を隠したとき（`WindowHidden`）、OS が `WM_MOUSELEAVE` を出して `PointerState` が外れるか（実機）。
- Win32 のメニュー（`TrackPopupMenuEx`）がマウスを取っている間に、キャラクターの窓の `PointerState` が外れるか、止まったままか（実機）。WinUI のメニューでも同じ。
- seriko の `\s` が出す Show を表示層が確立する時機と、入力の `char_watch`（`Input` の段）が走る時機の前後。面の切り替えの見直しが何刻み遅れるか。
- SSP 2.9 が知らない interval の語（`hover,閉じる`・`hover+runonce,頭`）と知らない bindgroup の鍵（`.hover`）をどう扱うか（SSP の MCP・要件 9.2）。
- `areka-emo-atlas` の `manifest.rs` の `bind_only_paths`（`needs_bind()` で bind だけから参照される絵を数える）に、hover の animation だけが指す面（例: ぱすたの surface1510）がどう数えられるか。警告の数が変わるだけと見ているが、設計で確かめる。

## 9. 次の段

- 要件の討議（`kiro-requirements-discussion`）で 6 節の議題と 7 節の食い違いを諮る。
- 要件が固まったら `/kiro-design shell-hover-animation` で設計に進む。

## 10. 設計の段の調べ（2026-12-18・`/kiro-design`）

- 発見の種類: 軽い発見（既存の仕組みの拡張）。外の依存は足さないので、外の調べは無し。コードの調べは下請け 2 本（入力の見張りと面の替わり・seriko の着せ替えの読み手と再生）で行い、要約だけを受けた。
- 使ったスキル: `kiro-spec-design`（設計の決まり・発見・まとめ・関門）、`japanese-writing`（設計の文書の書き方。「正本」「導出」などを使わない・抽象語を使わない）。

### 10.1 調べで分かったこと

- **`current_binds` の読み手**: 本番のコードで 21 か所（`slot_binds` 経由を含め 27）、残り 42 か所はテスト。見た目に効くのは `Show` を組む 4 か所・再生の門（`looper.rs`・`looper_refresh.rs`）・`looper_bind.rs` の始め直しの印・部品。着ている組として読むのは `apply_bind`・`apply_bind_exclusive`・`commit_bind` の等価の確かめと `removed`・`bind.rs` の切り替えの形（480 行）だけ。`current_binds` を見た目の組にして、着ている組の読み手 5 か所を `worn_binds` に替えれば、再生と部品の読み手は変えずに済む。
- **持ち越し**: `capture_for_reload` は表示層の `last_binds` を控え、`decide_binds` が既定との差を `\![bind,…,1|0]` で送り直す。見た目の組を `Show` に載せると hover の組が着ている組として持ち越される。seriko の中の着ている組を同期で問う口は無い。`SerikoSink` の `facts`（`Arc<RwLock<…>>`）が共有の置き場の前例になる。
- **面の替わり**: 表示層の `apply_show`（`Update` の段・取り出しの相）が `current_surface_id` を書くが、入力へ知らせる仕組み（イベント・変化の検出）は無い。当たりの α は描き終えた絵から読むので、面の確立と同じ刻みでは解けず、次の刻みの `Input` の段が最も早い。窓は読み直し・交代で作り直される（`shell_carry.rs` の冒頭の説明）ので、入力の控えは窓と一緒に消える。
- **門**: `hold::is_held()` と `muted` は `send_mouse` の中だけで効く。`char_watch` はメニューの間も回る（`menu/trigger.rs` の説明）。`WindowHidden` は `char_watch` が見ていない。
- **再生**: `bind+always` は `\![bind]` の時刻から始まり、着せ替えが外れると `advance_top_plays` の `undressed` が同じ回で絵を外す。`bind+runonce` は `renew_dressed` が `fired` を捨てて着るたびに再生する。hover の 2 つの形はこの 2 つの道に「名前」の門を足すだけで組める。
- **送り口の型**: 入力は `dola` を普通の依存に持たないので、`send_hover` はスコープを `u32` で受け、seriko が `ActorKey` を作る。`FrameTime` の値は型の名前を書かずに渡せる。

### 10.2 まとめ（一般化・作るか採るか・削る）

- **一般化**: 「着せ替えが成り立つ間だけ動く」と「乗っている間だけ動く」は同じ問題で、門の材料が違うだけ。`dressed(binds)` を `SlotGates`（着せ替えと名前）の `may_start`／`may_continue` に広げ、`LoopTrigger` に腕を足さない（`Copy` を保つ・議題 7 の答え）。ループの形は `Always`、1 回の形は `Runonce` の道をそのまま使う（議題 4・10 の答え）。
- **作るか採るか**: 外のライブラリは使わない。面の替わりの知らせは bevy の変化の検出（`Changed`）を使い、独自の知らせの列を作らない。
- **削る**: 入力の新しいファイル（`lib.rs` の `mod` の行が要る）を作らず、純関数は `hover_region.rs`、結線は `char_watch.rs` に置く。窓が再び見えたときの見直しは要件に無いので作らない。

### 10.3 設計の決め

| 議題（6 節） | 決め | 退けた案 |
|---|---|---|
| 2 見直しの口 | 表示層が面の番号が替わったときだけ `ShownSurface` を書き、次の刻みを起こす。入力は `Changed<ShownSurface>` で知り、最後の位置で解き直す。seriko は名前を持ち越して新しい面ですぐ始め、解き直しで直す | 入力が毎刻み `current_surface_id` を比べる（変わった時点が分かるのに比べ続ける）。seriko が名前を捨てて解き直しを待つ（同じ配置の面で絵が一瞬消える） |
| 3 見た目の組 | ⑴ seriko の中で分け、`Show` には見た目の組。持ち越しは `SerikoSink` の着ている組の写し（`WornBinds`）から取る | ⑵ `Show` に 2 つの組（表示層・`adapter.rs`・多くのテストを触る）。⑶ 純 `bind` をコマとして置く（bind の組み合わせと部品の門に効かない） |
| 4 ループの時計 | `LoopTrigger::Always` の時計を使い、`is_always()` は偽のまま。始まりは乗った時刻。`stopped_always` は乗るたびに捨てる | `runonce` を終わりで始め直す（`-1`・`stop` の決まりが単独の `always` と食い違う） |
| 7 名前の持ち方 | `LoopAnimation::hover: Option<Box<str>>` | `LoopTrigger` に番号で持つ（表の番号の表が別に要る） |
| 8 窓が隠れたとき | `Added<WindowHidden>` を入力が見て、アニメーション向けの名前だけを `None` にする。SHIORI 向けの控えは変えない | OS の `WM_MOUSELEAVE` に任せる（出るか確かめていない） |
| 10 組み合わせ | `Interval::Hover(Box<HoverInterval>)` の別の腕。理由は `CombinationFault` に 3 つ足す | `CombinedInterval` に名前の欄（`once` の意味が `once_first` と違う） |

### 10.4 残る確かめ（設計の討議へ）

- 面の替わりの知らせを表示層に書かせるか（`areka-emo-present` を触る）・名前を持ち越すか捨てるか・着ている組の写しの置き場・メニューの間の離れ・窓が再び見えたとき。どれも `design.md` の Open Questions に推す案と一緒に書いた。
- ロードマップのウェーブ C43 の表の ① に、`plan_extent.rs`・`areka-emo-present/src/presenter/{target.rs, show.rs}`・seriko の `bind.rs`・`looper_refresh.rs`・`looper_play.rs`・`looper_calls.rs`・`actor_shell_arm.rs`・新しい兄弟のファイル・`shell_carry.rs`・網羅台帳を足す（ほかの 5 本との重なりは 0）。

## 11. 設計の討議の決め（2026-12-18）

- 8 つの議題を推奨案で確定した。中身は `design.md` の「設計の討議で決めたこと」。
- 下書きから変えたのは 3 つ。解き直しの位置を画面座標から窓の位置で写し直す形にした（検証の指摘 1・窓が動く面の切り替えで別の当たり判定を見ないため）。窓がまた見えたときも解き直すようにした（見たとおりの絵を出す）。`SerikoSink` を `actor_sink.rs` へ移すことにした（検証の指摘 3・`actor.rs` の 1,000 行の上限と後の spec の余裕）。
