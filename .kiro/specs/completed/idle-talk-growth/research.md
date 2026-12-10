# ギャップ分析: idle-talk-growth

> 調べた時点: 作業木の HEAD `8424f7f47`（main `b0c2b6df6` の上）。v0.2.0 のタグはまだ無い（`git tag -l "v0.2*"` が空）。
> 数と行の位置は、設計・実装の着手時に今の `main` で引き直すこと。「事実」は今のコードか記録で確かめたこと、「見立て」は確かめていないこと。

## 分析の要約

- **檻と足場はそろっているが、届くのは Rust の確保だけ**: `alloc_talk_tests.rs` の `TalkRig`（区切りのトーク・温め・高水位）と spine の足場は再利用できる。ただし `alloc-count-kit` は `GlobalAlloc` を通る確保だけを数え、D2D・DWrite・ドライバが OS のヒープを直に呼ぶ確保は数の外（`alloc-count-kit/src/lib.rs` の頭）。前の記録で段を起こし、留め具になっていた塊の大半は、この数の外の areka-called の確保だった。檻（要件 3）は要るが、檻だけでは `areka_steps=0`（要件 6.1）には届かない。
- **SHIORI を通る檻は、偽の境界でほぼ本番の道を通せる**: kanade の受信ループ `run_shiori_loop` は本番と偽で同じで、差し替わるのは `ShioriBackend` の実装だけ（`areka-kanade/src/shiori/real.rs` の頭）。`KanadeMsg::Tick { now }` を入れれば `OnSecondChange` の道を通る。ただし今の偽の SHIORI（`ScriptedShioriBackend`）は呼び出しを `Vec` に積み、台本を 1 回ごとに使い切るので、残骸の檻には使えない。記録しない偽の SHIORI と、足場の起動口（今は `ScriptedShioriBackend` の型を直に取る）を広げる作りが要る。
- **10 分の測りは xperf のヒープの記録を主にできない**: 仲介役は開始の待ちが最大 600 秒、20 分の窓の停止と併合に 32 分かかったことがある。読みは 2 億 6 千万〜2 億 9 千万行で 11〜12 分かかる（トーク 1 回あたり約 500 万行の見立て）。繰り返しの確かめは、private の底や in-process の数で測る形を主にし、ヒープの記録は帰属（要件 2）の時だけに絞る形が現実的。案は 4 つ（下の 5.1）。
- **要件の前提を揺らす事実が 3 つある**（下の 8）: ⑴ 1 時間の走りの emo2 のトーク 158 本は全部が `\![bind,…]` を含み、選択肢・字の装飾・時間切れの設定を含む物は 0 本。檻の届かない「5 つの道」は、判定の走りが実際に通る道（着せ替えの `bind`・`\_w`・`\n[150]`・`\p[n]`・名前の `\s[…]`・毎秒の `OnSecondChange` の往復）とずれている。⑵ 「トーク 1 回あたり 6.8 KB」は後半の傾きをトーク数で割った数で、毎秒の SHIORI の往復の増えと区別されていない。private の底は数分ずつ平らで、段のように上がる。⑶ `heap-map.py` は、留め具の無い「一時の高水位」の段も areka に帰す。上限のある控えでも窓の中で満ちきらない物（MCP の記録の履歴は 1 種別 1,000 件で、1 時間では 155 件しか積まない）は、要件 4.7 で直さないとした物なのに、`rising` と `areka_steps` を押し上げうる。
- **並走の約束で、触れる所が狭い**: `alloc-count-kit` を dev 依存に持つのは 7 クレートだけで、kanade・ghost・sakura・session・shiori-client は持たない。足すと `Cargo.toml`・`Cargo.lock` が変わるので、タグの前は不可。emo-text に新しいファイルを足すのも ① `text-reveal-fade` の 1 本だけの席なので不可。新しい檻は `crates/areka/src/runtime_tests/` の兄弟のファイル（`spine.rs` の `#[path]` の行）に置くことになる。

---

## 1. 調べた範囲

- spec: `spec.json`（ja）・`requirements.md`・`brief.md`
- 上流の記録: `.kiro/specs/completed/idle-alloc-churn/results/record.md`（段ごとの説明・経路の 3 種の分け・系の全体の檻・トークの残骸 0 と高水位の残り・main を取り込んだ判定の走り・結び）、`results/heap-14c/`・`results/hour-merged/breakdown.txt`
- 1 時間の走りの生の記録: `.claude/worktrees/kiro-start-idle-memory-growth-4eec6d/target/perf/idle-alloc-churn/hour-merged/run.log`（台本の記録の行の数と長さだけを読んだ）
- 檻と足場: `crates/areka/src/runtime_tests/alloc_talk_tests.rs`・`alloc_idle_tests.rs`・`spine.rs`、`crates/areka-runtime/src/spine.rs`（偽の SHIORI）、`crates/alloc-count-kit/src/lib.rs`
- トークの道: `crates/areka-kanade/src/shiori/real.rs`・`msg.rs`・`schedule/script_log.rs`・`schedule/talk_record.rs`、`crates/areka-session/src/log_history.rs`、`crates/areka-emo-text/src/viewbox_draw_record.rs`・`viewbox_draw.rs`・`draw_line_store.rs`、`crates/areka-shiori-client/src/process_host.rs` ほか
- 道具: `tools/perf/heap-trace.ps1`・`heap-map.py`・`heap_map.py`・`idle_memory.py`・`invoke-perf-run.ps1`・`perf-loop.build.ps1`
- ウェーブ C39 の表（`roadmap.md` の「ウェーブ編成（…2026-12-09 棚卸54）」）

外の情報は引いていない（WPR のヒープの写し取りなどは「調べ残し」に置いた）。

---

## 2. 今ある物

### 2.1 檻と足場

| 物 | 場所 | 使い道と限り |
|---|---|---|
| トークの檻 4 本 | `crates/areka/src/runtime_tests/alloc_talk_tests.rs`（735 行） | 残骸 0（`a_second_identical_talk_leaves_no_live_bytes`）・較正 40 B・高水位（`a_long_talk_leaves_nothing_beyond_a_short_one`）・較正。トークは `DispatcherMsg::Start` で dispatcher へ直に送り、`counted` は「区間の中で SHIORI を呼ばない」を確かめる。台本は `SHORT`（数字の `\s`・`\0`/`\1`・`\e`）と `long_talk`（64 往復）と温めのトークだけ。区切りのほかのトークの頭に `\![set,balloontimeout,0]` を付ける |
| `TalkRig` | 同じファイルの中（`struct TalkRig`・`fn rig` は非公開） | 区切りのトーク（`FENCE`）を `actor` の区間の頭で止める門（`TalkGate`）・受け手を包む `TalkChannels`（本番で消えている観測を消したまま）・温め（`warm_up`＝行の数の頭打ちと bevy の実体の番号の使い回しまで）。兄弟のファイルから使うには、可視性を広げるか、支えのファイルへ移す |
| 待機の檻 | `alloc_idle_tests.rs`（554 行） | 待機の毎フレームの確保 0。壊さないことだけを確かめる（要件 3.9） |
| spine の足場 | `crates/areka/src/runtime_tests/spine.rs`（721 行） | `SpineHarness::boot_scoped_lane` は `ScriptedShioriBackend` の型を直に取り、`ShioriWiring::Custom(Box::new(move || Ok(Box::new(backend) as Box<dyn ShioriBackend>)))` で結ぶ。広げる口はここ。kanade には Tick を送らない（`OnSecondChange` は台本に無い）。wintf の描画のスケジュール（`try_tick_world`）は回さない |
| 偽の SHIORI | `crates/areka-runtime/src/spine.rs` の `ScriptedShioriBackend` | GET・NOTIFY ごとに `RecordedCall` を `Arc<Mutex<Vec<…>>>` へ積む。台本は id ごとの `VecDeque` から 1 回ずつ使い切る（無ければ panic。`homeurl`・`OnTranslate` だけ 204）。`OnBalloonTimeout` は台本に無ければ記録せず 204 |
| 数える仕掛け | `crates/alloc-count-kit/src/lib.rs` | 印を付けたスレッドの `GlobalAlloc` だけを数える。`window_with_sites` で確保の場所（`Backtrace`）も採れる。dev 依存に持つのは `areka-actor`・`areka-emo-present`・`areka-emo-text`・`areka-runtime`・`areka-seriko`・`areka`・`wintf` の 7 つだけ |

### 2.2 kanade の差し込み口（檻が使える入力）

`crates/areka-kanade/src/msg.rs` の `KanadeMsg` に、`Tick { now }`（`OnSecondChange`）・`Choice(ChoiceInput)`・`ChoiceWaiting {…}`・`ChoiceTimeoutDue { now }`・`BalloonTimeout {…}`・`RaiseEvent {…}`・`ScriptRaise(…)`・`SstpSend {…}` がある。SHIORI を通る道・選択肢・時間切れは、どれも本番の受け口から入れられる。

### 2.3 測りの道具

| 道具 | 今の形 | 10 分の測りに使う時の穴 |
|---|---|---|
| `invoke-perf-run.ps1` | 走りの長さは `-Profile` の 4 つ（short 7 分・long 25 分・hour 60 分・probe 36 分）。`-GhostRoot` で検体を選べる。short と long は静寂の確かめ（`-ConfirmQuiet` か `-AutoQuiet`）を求め、hour と probe だけが求めない（493 行） | メモリだけの短い走り（要件 7.1＝机なし）に合う長さが無い。足すと、この道具に触る |
| `idle_memory.py` | `mem talks … per_talk_kb=` を後半の窓の傾きとトーク数から出す。判定は定常 3,300 秒以上が要る（短いと `short_run`） | 10 分の走りでは判定も 1 回あたりも出ない。短い走りの読みを足す余地はある（要件 1.2） |
| `heap-trace.ps1` | 走りは probe（36 分）に固定で、走りの終わりまで待つ。`-DelayMinutes`・`-TraceMinutes` は 1 以上。仲介役の待ちは開始 600 秒・停止 3,600 秒（20 分の窓で停止に 32 分かかった）。`-heap -Pids <pid> -stackwalk HeapAlloc+HeapRealloc` | 窓を短くしても走りは 36 分。実行体は `target\release\areka.exe` に固定 |
| `heap-map.py` | dumper を流し読み。読みの速さは前の走りで約 38 万行／秒の見立て（2 億 6 千万〜2 億 9 千万行で 11〜12 分）。行の大半は `Stack` | 濃くするほど行が増え、読みが延びる |
| `perf-loop.build.ps1` | 組む時に環境変数 `CARGO_PROFILE_RELEASE_DEBUG` を渡す前例（`Cargo.toml` は直さない） | 要件 2.5 の手はこれで足りる。ただし `[profile.release]` は `opt-level='z'`・`lto=true`・`codegen-units=1` で、内側に閉じた関数の名がどこまで出るかは未確認 |

### 2.4 `heap-map.py` の帰し方（判定の式に効く所）

`heap_map.py` の `_step`・`_attribute`・`_at_peak` を読んだ（事実）:

- 留め具（窓の終わりに生きている塊）があれば、留め具で帰す。無ければ、範囲が最も埋まった時点の塊で帰す。
- 塊の種別が external-thread だけなら `external`、塊が 0 なら `none`、それ以外は全部 `areka`（経路の分からない塊も areka）。
- したがって `areka_steps` には、留め具の無い「一時の高水位」の段（DWrite の 5〜35 KB の一時の塊の山で範囲が足された段）も数える。前の記録では、待機の間の `HeapContract` が 0 で、山が前の高水位を超えるたびに確定した領域が上がって戻らなかった。

### 2.5 判定の走りで実際に通った道（`hour-merged/run.log` を数えた事実）

- 台本の記録（`areka::log::script`）は 158 行（起動の挨拶 1・`steady_talk` 155 ほか）。行の長さは平均 608 B（342〜1,141 B）。
- 158 行すべてが `\![bind,…]` を含む（emo2 は台詞ごとに着せ替えの `bind` を 6 個ずつ並べる）。ほかに `\_w[…]`・`\n[150]`・`\p[0]`/`\p[1]`・名前の `\s[静観]` などを使う。
- `\q[`・`\__q`・`\f[`・`\![set,balloontimeout` を含む行は 0。
- 1 分ごとの private の底は段のように上がる（例: 24〜30 分は 247.992 MB のまま、30 分→31 分で 248.027 MB）。

### 2.6 上限のある控えで、1 時間では満ちない物

- `crates/areka-session/src/log_history.rs`: 種別ごとに `PER_KIND_CAP = 1000` 件かつ `PER_KIND_BYTE_CAP = 2 MiB`。台本は 1 トークにつき 1 件（`script_log.rs`）。1 時間の走りでは 155 件で、上限に届かない。1 件は本文（記録の行から見て約 500 B）と表示の語・名・`Arc<Record>` の頭（見立て: 合わせて 0.6〜0.7 KB）。リークではない（要件 4.7）が、1 時間の走りの中では直線に伸びる。

---

## 3. 要件と資産の対応

タグ: **Missing**＝無い／**Unknown**＝調べないと分からない／**Constraint**＝約束や作りの縛り

| 要件 | 使える物 | ギャップ |
|---|---|---|
| 1.1 10 分前後 | `invoke-perf-run.ps1`（short 7 分）・`idle_memory.py` | **Missing**: メモリだけの短い走りの長さ（short は静寂の確かめを求める）。**Constraint**: ヒープの記録は仲介役の待ちと併合と読みで、10〜15 分に収まらない見込み |
| 1.2 回数・1 回あたり・段を ASCII 数行 | `idle_memory.py` の `per_talk_kb`・`heap-map.py` の `HEAP-MAP RESULT` | **Missing**: 短い走りの読み。**Unknown**: 「残る量」を private の底で取るか、確定した領域（Extents）で取るか、生きている量で取るか（下の 7 の議題 2） |
| 1.3 検体の写しだけ | `heap-trace.ps1` の既定の検体 `target\nar-samples\manual\emo2\ghost\emo2`・`-GhostRoot` | **Missing**: 写しを作って `pasta.toml` を書き換え、`profile/pasta/save/` を消す手順 |
| 1.4 本番と同じ道 | pasta の間隔（brief の emo2 の節） | **Constraint**: pasta の下限は 10 秒。15 秒で約 4 回／分、10 秒で約 6 回／分（1 時間の走りは約 2.6 回／分）。1 本のトークは `\_w` の待ちで約 6 秒（見立て） |
| 1.5〜1.6 回数の記録・別の濃くし方 | `KanadeMsg::RaiseEvent`・`ScriptRaise`・MCP の `raise_event`・`sakurascript` | **Unknown**: pasta にランダムトークを今すぐ 1 本出させるイベントがあるか（emo2 の持ち主に確かめる）。MCP を通すと MCP の側の確保が混じる |
| 1.7〜1.8 1 時間の走りと合わせる | `idle_memory.py` の後半の 1 回あたり | **Unknown**: private の底が段のように上がるので、10 分の数が揺れる。1 時間の走りの前半は後半の約 4 倍の傾き（0.0695 と 0.0169 MB/分）で、温めの切り方で合い方が変わる |
| 1.9 欠けたら失敗 | `heap-map.py` の終了コード 4・`lost_buffers`/`lost_events` | 読みを足す所に同じ形を写せばよい |
| 1.10 自己較正 | `heap_map_selftest.py`・`idle_memory_selftest.py` の前例 | 足す読みに同じ形の自己試験を足す |
| 2.1 確保の場所と寿命 | `heap-map-pins.txt`・`heap-map-steps.txt`・`window_with_sites` | **Unknown**: 行の情報つきの release でも LTO で内側に閉じた関数の名が出るか。**Missing**: Rust の確保は檻の中の `window_with_sites` で先に場所を取れる（ヒープの記録より速い） |
| 2.2 既定の窓の 7 段の帰属 | `results/heap-14c/` | 段 1・3 の留め具の経路は番地だけ（`areka.exe!0x00007ff6a6077856` ほか）。同じ実行体の PDB が要る（`hour-merged` の実行体の写しが残っているかは未確認） |
| 2.3〜2.4 仕組みの有無 | bevy の `local_free` 128 の前例 | 持ち主ごとに外の crate のソースで確かめる |
| 2.5 行の情報 | `perf-loop.build.ps1` の環境変数の手 | **Constraint**: `heap-trace.ps1` は `target\release\areka.exe` と `areka.pdb` に固定。組み直すと作業木の release が入れ替わる |
| 3.1 5 つの道の残骸 0 | `TalkRig`・`counted` | **Missing**: 記録しない偽の SHIORI、足場の起動口の一般化、`TalkRig` の再利用の形。選択肢は待ちを解く入力（`KanadeMsg::Choice` か時間切れ）が要る。箱の文字は箱を持つシェルが要る（emo2 の検体に箱があるかは未確認） |
| 3.2〜3.3 高水位 | `long_talk`（温めの 4 倍） | 道ごとの長いトーク（選択肢を多く・装飾を多く・箱の文字を長く）を新しく組む |
| 3.4 較正 | 40 B を持ち越す較正の前例 | 道ごとに写す |
| 3.5 SHIORI の往復を区間に | `run_shiori_loop`（本番と偽で同じ）・`KanadeMsg::Tick` | **Constraint**: 偽の境界では `Shiori3Client`（要求の組み立て・応答の読み）と helper との往復（`process_host.rs`・WM_COPYDATA）は通らない。前者の純粋な関数（`shiori3::build_request`・`parse_response`）は `areka` のテストのバイナリから呼べる（`areka` は `areka-shiori-client` を通常の依存に持つ） |
| 3.6 kit を変えない | 受け手を包む前例（`TalkChannels`） | **Constraint**: kit を持たないクレート（kanade・ghost・sakura・session・shiori-client）へ檻を置くと `Cargo.toml`・`Cargo.lock` が変わる＝タグの前は不可 |
| 3.8 見つかった道を足す | — | 8 の ⑴ のとおり、判定の走りが通る `bind`・`\_w`・`\n[…]`・`\p[n]`・名前の `\s`・毎秒の `OnSecondChange` が、今の 5 つの道に入っていない |
| 3.9 既存の檻を緑のまま | 4 本＋待機の檻 | `TalkRig` を動かすなら既存の 4 本の数が変わらないことを確かめる |
| 4.1〜4.7 直し | 前の直しの形（空の入れ物に置き換える・`Arc` で共有する） | **Unknown**: 持ち主は帰属で決まる。**Constraint**: 候補の `viewbox_draw.rs`・`viewbox_draw_record.rs`・`actor_box.rs` は ① の触るファイル |
| 5.1〜5.5 見た目を変えない | emo-text・runtime の既存の試験 | 直す所が決まってから、固定する試験の有無を見る |
| 6.1 `areka_steps=0` | `heap-map.py` | **Unknown**: 2.4 のとおり、留め具の無い一時の高水位の段も数える。D2D・DWrite の一時の塊の山が前の高水位を超えると段になる。areka の側でこれを 0 にできるかは未確認（下の 8 の ⑶） |
| 6.2 `settled` | `idle_memory.py` | **Unknown**: 上限のある控えの満ちる途中の伸び（2.6）が後半の傾きに入る |
| 7.1〜7.7 走りの扱い・約束 | brief・ウェーブの表 | **Constraint**: 道具の新しい読みは新しいファイルにすれば重なりは無いが、走りの長さを足すなら `invoke-perf-run.ps1` に触る（ウェーブの表の触るファイルに無い） |

---

## 4. 直しの持ち主の候補（帰属の前の見立て）

brief の「触るファイル」に、今回の読みで足した物を合わせた。どれも帰属（要件 2）で確かめるまでは見立て。

| 候補 | 根拠 | 種別（見立て） | 並走の約束 |
|---|---|---|---|
| 字の行の絵（`viewbox_draw_record.rs` の `bake_tile` が行ごとに `CreateBitmap`、記録で `CreateCommandList`） | `heap-14c` の段 3 の留め具の 1 つが 1,711 B×10 の areka-called。前の記録の「`igd10umt64xe` ← `d3d11` ← `d2d1` ← areka の 1,711 B」と同じ大きさ | areka-called（D2D → ドライバ） | ① の触るファイル＝着地の後 |
| D2D の筆と丸の絵の控え（`viewbox_draw.rs` の `solid_brushes`・`dots` の `HashMap`） | 色・丸の鍵の数だけ持つ | 上限のある控え（鍵の種類で頭打ち）の見込み | ① の触るファイル |
| 行の配置の控え（`draw_line_store.rs` の `cache: HashMap<usize, …>`） | 前の直しで容量を返した | Rust（檻で見える） | ① の表に無い |
| DWrite の一時の山（文字を描くフレームの 5〜35 KB） | 前の記録の段の大半 | areka-called の一時の高水位 | 描き方を変えるなら ① の触るファイル |
| SHIORI の往復（`real.rs`・`process_host.rs`・`Shiori3Client`）と毎秒の `OnSecondChange` | どの檻も数えていない。毎秒走る | Rust（偽の境界の外は檻の外） | 重なり無し |
| MCP の記録の履歴（`log_history.rs`） | 2.6。上限はあるが 1 時間では満ちない | 上限のある控え＝直さない | ② が `areka-session` の `lib.rs` を触る（新しいファイルは足せない） |
| 着せ替えの `bind`（`areka-emo-compose`・seriko の `bind`） | emo2 の全部のトークが使う。トークの檻の台本は使わない | Rust（seriko のアクター） | 重なり無し |
| 選択肢・字の装飾・箱の文字（`choice.rs`・`state_decoration.rs`・`actor_box.rs`・`actor_held.rs`） | 前の記録の「檻の届かない所」（`clear_content` の `choices`・`styles`） | Rust | `actor_box.rs` は ① の触るファイル |
| バルーンの時間切れ（`balloon_visibility_phase.rs`・`balloon_visibility_held.rs`・`schedule/balloon_events.rs`） | `hidden_boxes` はスコープの数で頭打ち（前の記録） | Rust | 重なり無し（`balloon_visibility_phase.rs` は 940 行＝足すなら兄弟） |
| ドライバのスレッドの 20・256 B、終わりの瞬間の ntdll の 54,200 B | 前の記録 | external-thread＝数えない | — |

---

## 5. 実装の案

### 5.1 10 分の測り（要件 1）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| **M-A 走りの private の底** | 検体の写し（`target\` の下）の `pasta.toml` を 10 か 15 秒にし、保存変数を消す。メモリだけの短い長さの走り（新しい長さか、新しい起こし方の道具）で起こし、温めの後のトーク数と private の底の伸びから 1 回あたりを出す。トークを止めた走り（間隔を長くした写し）と並べて、毎秒の往復の伸びと分ける | 本番と同じ道（要件 1.4）。仲介役も管理者も要らない。読みは数秒 | private の底は段のように上がり、10 分では揺れる。段の数と持ち主は出ない（要件 1.2 の「残る段」はヒープの記録が要る） |
| **M-B 短いヒープの記録** | `heap-trace.ps1` に走りの長さを渡す口を足し、窓を `-DelayMinutes 1 -TraceMinutes 5` ほどにする。`-stackwalk` を絞る形（経路なしで Extents と段だけ）と、経路つきの形を分ける | 段と Extents の 1 回あたりが出る。判定の式と同じ物差し | 仲介役の開始の待ち（最大 600 秒）・停止と併合・読みで 15 分を超えうる。経路を外すと帰属は出ない |
| **M-C 足場の中の長い繰り返し** | spine の足場で、判定の走りの emo2 の台本（`run.log` の台本の記録から写す）を偽の SHIORI から数十〜数百本流す。Rust の生きている量を `alloc-count-kit` で、OS のヒープの確定量をプロセスの数（private・ヒープの要約）で取る | 時刻を注入するので実時間の 15 秒を待たない。決定論に近い。場所（`window_with_sites`）も取れる | 足場は wintf の描画のスケジュールを回さない。helper とプロセスの往復は通らない。テストのプロセスの数は本番と別物 |
| **M-D ヒープの写し取りの差** | WPR のヒープの写し取り（生きている塊だけを経路つきで写す）を温めの後と N 本の後に 2 回取り、差を経路でまとめる | 記録が小さく、読みが短い見込み | 管理者が要る（仲介役の手順を足す）。走っているプロセスへ後から付けられるか、Extents が取れるかは未確認 |

組み合わせの例: M-A を繰り返しの確かめ（要件 1）、M-C を檻の近くの速い繰り返し（要件 2・3）、M-B を帰属と段の確かめ（要件 2・6.1）に分ける。どれを「測りの仕掛け」と呼ぶかは要件 1 の読み方で変わる（7 の議題 1）。

### 5.2 SHIORI を通る檻（要件 3.5）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| **S-A 記録しない偽の境界** | 試験の側で `ShioriBackend` を実装し、`OnSecondChange` に決まった台本を毎回返す（記録は数だけ）。`SpineHarness` の起動口を `Box<dyn ShioriBackend>` を取る形へ広げ、`KanadeMsg::Tick` で入れる | `run_shiori_loop`・kanade の運行表・台本の記録の発行・dispatcher を本番と同じに通す。純 x64・決定論 | `Shiori3Client` と helper との往復は通らない |
| **S-B 実の helper** | `areka-shiori-host.x86.exe` と試験の DLL で往復させる（`areka-shiori-client/tests/` の前例） | 往復の全部 | i686 の helper を組む。窓の伝言の確保が揺れうる。常時の試験で x86 を避ける決まり（記憶）に当たる |
| **S-C S-A＋往復の純粋な関数の檻** | S-A に加え、`shiori3::build_request`・`parse_response`・`Charset::encode`/`decode` を `areka` のテストのバイナリで数える | 偽の境界の外の Rust の処理の大半に届く | WM_COPYDATA の送り受けそのものは残る |

偽の境界では、本番の受け手の層（`log_history` の写しの層・ファイルへの記録）を据えるかどうかも決める。据えると、上限のある記録の履歴の伸びが残骸に入る（7 の議題 4）。

### 5.3 ほかの道の檻（要件 3.1〜3.4）

- **選択肢**: `\q[…]` つきのトークは待ちが解けるまで終わらない（前の記録）。`KanadeMsg::Choice` を入れて `OnChoiceSelect` の台本へ進めるか、`ChoiceTimeoutDue` で解く。待ちの知らせ（`ChoiceWaiting`）の扱いは `hold_fence` の古い選択待ちの捨て方と合わせる。
- **字の装飾**: `\f[…]` を含む短いトークと長いトーク。`clear_content` の `styles` を戻すと赤になる長さを較正で確かめる（前の記録では届かなかった）。
- **箱の文字**: 箱を持つシェルが要る。emo2 の検体に箱があるかは未確認。無ければ試験のシェルを組む（`sample-ghost-kit` の前例を見る）。
- **バルーンの時間切れ**: 足場の時刻が実時計より先へ進む（前の記録）。トークの終わりの時刻は実時計（`BalloonLifecycleSink` の `Drop`）なので、`\![set,balloontimeout,N]` を短くし、フレームの時刻を決めて越えさせる形が要る。「箱を隠す印」はスコープの数で頭打ち＝残骸 0 の檻は成り立つ見込み。
- **判定の走りが通る道**（8 の ⑴）: emo2 の実の台本（`bind`・`\_w`・`\n[150]`・`\p[n]`・名前の `\s`）を SHIORI から流す檻。
- 置き場所: どれも `crates/areka/src/runtime_tests/` の新しい兄弟のファイル。`TalkRig` は `alloc_talk_tests.rs` の中で非公開なので、支えのファイルへ移すか可視性を広げる。

### 5.4 全体の形

- **案 A（今の檻と道具を広げる）**: `alloc_talk_tests.rs` に道を足し、`heap-trace.ps1` に長さの口を足す。ファイルは少ないが、`alloc_talk_tests.rs` は 735 行で 1,000 行に近づく。
- **案 B（新しい兄弟のファイルと新しい道具）**: 支え（`TalkRig` の移し先）・道ごとの檻のファイル・短い走りの起こし方と読みの新しいスクリプトを足す。既存の 4 本と道具の振る舞いは変えない。
- **案 C（混ぜる）**: 檻は B、道具は `heap-trace.ps1` の口だけ A（触るファイルの表にある）で、短い走りの起こし方と読みは新しいファイル。

---

## 6. 規模と危うさ

- **規模: L（1〜2 週）**。檻の 5〜7 本の道・足場の一般化・測りの仕掛け 2〜3 形・帰属の走り・直し・1 時間の判定。brief の 12〜18 タスクの見立ての上の方。
- **危うさ: 高**。残りの持ち主が分かっていない。段の多くは外の部品（D2D・DWrite・ドライバ）の中の確保で、Rust の檻に映らない。完了の基準が `heap-map.py` の帰し方（一時の高水位も数える）と、1 時間では満ちない上限のある控えに左右される。

---

## 7. 設計への申し送り

### 7.1 決めごとの議題（要件の討議へ）

1. **「測りの仕掛け」の形**: M-A〜M-D のどれを主にするか。ヒープの記録を 10 分に入れるか、帰属の時だけにするか。要件 1.1 の「道具が記録を読む時間も含める」と、ヒープの記録の仲介役の待ち・併合・読みの長さとの釣り合い。
2. **「残る量」の物差し**: private の底・確定した領域（Extents）・生きている量のどれで「トーク 1 回あたり」を出すか。1 時間の走りの数（private の底）と合わせるなら private の底か Extents。
3. **毎秒の往復とトークの分け方**: トークの回数だけを変えた 2 つの走りで分けるか、`OnSecondChange` の往復を檻で先に 0 と固定するか。
4. **偽の境界に本番の受け手の層を据えるか**: `log_history` の写しの層とファイルへの記録を据えると、本番に近いが、上限のある記録の履歴の伸びが残骸に入る。据えないなら、記録の履歴は別に「上限のある控え」として扱う。
5. **選択肢の待ちの解き方**: `KanadeMsg::Choice` か `ChoiceTimeoutDue` か。
6. **箱の文字の検体**: emo2 に箱が無ければ、試験のシェルを組むか、箱の道の檻を後へ回すか。
7. **`TalkRig` の置き場所**: 支えのファイルへ移す（既存の 4 本の数が変わらないことを確かめる）か、可視性を広げるだけか。
8. **短い走りの長さを足す場所**: `invoke-perf-run.ps1` に長さを足す（ウェーブの表の触るファイルに無い・ほかの 5 本は触らない）か、新しい起こし方のスクリプトを足すか。
9. **SHIORI の往復のどこまでを檻に入れるか**: S-A・S-B・S-C のどれか。
10. **持ち主が ① のファイルを指したとき**: 字の行の絵（`bake_tile`）や DWrite の山が持ち主なら、直しは ① の着地の後。ウェーブの中に届かないとき、要件 6.9 の閉じ方へ回す。
11. **areka-called の道を固定する数の置き場**: 確保を数える檻に映らない D2D・DWrite の道を直したとき、作る回数（D2D の絵を作る回数など）を決定論テストの数え口で数えるか、測りの仕掛けの数で固定するか。
12. **検体の写しの作り方**: `target\` の下に emo2 の写しを作り、`pasta.toml` の間隔を書き換えて `profile/pasta/save/` を消す手順を、どの道具が持つか（起こし方のスクリプトか、手順書か）。

### 7.2 調べ残し（Research Needed）

- 行の情報つきの release（`line-tables-only`・LTO・`opt-level='z'`）で、xperf の dumper の経路に内側に閉じた Rust の関数の名が出るか。
- WPR のヒープの写し取りが、走っている areka に後から付けられるか、確定した領域（Extents）が取れるか、仲介役で起こせるか。
- `-stackwalk` を絞ったとき（経路なし・`HeapAlloc` だけ）の行の数と読みの時間。
- 仲介役の停止の併合の時間が窓の長さにどう比例するか（20 分の窓で 32 分の 1 点しか無い）。
- pasta にランダムトークを今すぐ 1 本出させるイベントがあるか（emo2 の持ち主の「emo2開発」へ）。1 本のトークが次の時刻を越えたときの扱い。
- emo2 の検体に箱（箱の文字）の定義があるか。
- D2D の行の絵を作って捨てる時に、ドライバの 1,711 B 級の塊がいつ返るか（遅れて返る控えか、返らないか）。
- `hour-merged` の実行体（`3a486b9d6`）と PDB の写しが残っているか（`heap-14c` の番地を名へ解くため）。
- 着せ替えの `bind` の道（compose・seriko）に、トークごとに残る物が無いか。

---

## 8. 要件と食い違う・要件を変えたほうがよい発見

1. **檻の届かない「5 つの道」が、判定の走りの道とずれている**（要件 3.1・Introduction の語「檻の届かない 5 つの道」）。判定の走りの emo2 のトーク 158 本は全部が `\![bind,…]` を含み、選択肢・字の装飾・時間切れの設定を含む物は 0 本（2.5）。毎秒の `OnSecondChange` の往復も、どの檻も数えていない。要件 3.8 で後から足せるが、`settled` に効く道を先に檻へ入れるなら、「SHIORI を通る emo2 の実の台本（`bind`・`\_w`・`\n[…]`・`\p[n]`・名前の `\s`）」と「毎秒の往復」を道の一覧に入れることを検討したい。選択肢・装飾・箱・時間切れは、判定の走りに効かない道として優先を下げる余地がある。
2. **「トーク 1 回あたり」の前提**（Project Description・要件 1.2・1.7）。6.8 KB は後半の傾きをトーク数で割った数で、トークの間隔がほぼ一定の走りでは毎秒の往復の増えと区別できない。private の底は数分ずつ平らで段のように上がる（2.5）。要件 1 に「トークによる増えと、トークによらない増え（毎秒の往復ほか）を分けて出す」を足すか、要件 1.7 の「合う」の比べ方（±30%）を、段のように上がる数に合う形にするかを検討したい。
3. **`areka_steps=0` が、リークでない物で 0 にならない恐れ**（要件 6.1 と 4.7・Out of scope）。`heap-map.py` は留め具の無い一時の高水位の段も areka に帰す（2.4）。DWrite の一時の山が前の高水位を超えると段になり、待機の間は確定した領域が返らない。また上限のある控えでも、窓の中で満ちきらない物（MCP の記録の履歴＝1 種別 1,000 件・1 時間で 155 件）は、留め具として段を areka に帰し、1 時間の走りの後半の傾きにも入る（見立て: トーク 1 回あたり 0.6〜0.7 KB）。完了の基準は変えない前提のまま、⑴ 上限のある控えの満ちる途中の伸びを判定でどう扱うか、⑵ 一時の高水位の段（解放はされるが確定した領域が返らない）を「直す対象」に入れるか、を要件の討議で決める必要がある。記録の履歴の上限は Out of scope（`log-history-byte-cap`）なので、直さないなら判定に残る。
4. **檻だけでは areka-called の残りに届かない**（要件 3 と 6.1 のつながり）。`alloc-count-kit` は OS のヒープを直に呼ぶ確保を数えない。前の記録の段の足しと長命の留め具の多くは D2D・DWrite・ドライバの中の確保だった。要件 3 の檻を緑にしても、それらの直しの効きは測りの仕掛けかヒープの記録でしか確かめられない。要件 3 の目的（直した道が戻ったら気付ける）を、areka-called の道では「作る回数を数える」などの別の固定（例: D2D の絵を作る回数）で補うかを検討したい。
5. **道具に触る範囲**（Boundary の「`tools/perf/` の道具は、読みを足す時だけ触る」・要件 7.7）。10 分の走りには、読みのほかに走りの長さ（`invoke-perf-run.ps1` の長さか、新しい起こし方）と、`heap-trace.ps1` の走りの長さの口が要る。`heap-trace.ps1` はウェーブの表の触るファイルにあるが、`invoke-perf-run.ps1` は無い（ほかの 5 本も触らない）。Boundary の文言を「起こし方と読みを足す時だけ」に広げるか、新しいファイルだけで組むと書くかを決めたい。
6. **新しい檻の置き場所の縛り**（要件 3.6 と 7.5）。kanade・ghost・sakura・session・shiori-client は `alloc-count-kit` を持たず、足すと `Cargo.lock` が変わる。emo-text に新しいファイルも足せない（① の 1 本だけの席）。檻は `crates/areka/src/runtime_tests/` の中だけに置くことになる。要件に書くかは任意だが、設計の前提として明示したい。

---

## 9. 設計の段の調べと決め（2026-12-09）

> 発見の種類: light（既存の檻・足場・道具の拡張）。外の情報は引いていない。読んだスキル: `kiro-spec-design`（design-principles・design-discovery-light・design-synthesis・design-review-gate）。

### 9.1 足した事実

- 仲介役 `heap-trace-broker.ps1` は自分の決めた引数でしか xperf を起こさない（ヒープは `-stackwalk HeapAlloc+HeapRealloc`、kernel は `PROC_THREAD+LOADER+VIRT_ALLOC`・`-stackwalk VirtualAlloc`）。経路なしの記録には依頼の形を変えて入れ直す（管理者）必要がある。
- `heap-map.py` は `Stack` を要る種類かつ 0 でない種類に持ち、経路なしの記録は終了コード 4（`missing=Stack`）。
- `heap-trace.ps1` は長さ（probe 2160 秒）・実行体（`target\release\areka.exe`）・経路の取り方が固定で、実行体の所在で pid を探す。窓の検証は「起動 60＋遅れ＋窓＋120＋30＋60 秒が走りの長さを越えない」。
- `invoke-perf-run.ps1` の長さは short・long・hour・probe の 4 つで、任意の長さは無い。`hour`・`probe` だけが静寂の確かめを求めない。`-BinDir` で実行体を選べ、`profile` は実行体の隣。`procs.csv` は 15 秒ごと。
- `idle_memory.py` は定常 1,200 秒未満を `short_run` にする。1 分ごとの底（2 点以上）・回帰の傾きの関数は読むだけで使える。
- 上流の判定の走りでは、`heap-14c` のヒープの記録が `hour-merged` の areka（pid 35368）に付いていた。`heap-trace.ps1` の頭書きは「記録は確保の振る舞いを変えうる」とする。
- 檻: `alloc_talk_tests.rs` の支えは全部が非公開。`spine.rs` の `#[path]` の子なので、支えを `alloc_talk_test_support.rs` へ移せば兄弟から使える。`ShioriWiring::Custom` は `Send` の工場を取り、`ShioriBackend` 自体は `Send` を持たない。
- `run_shiori_loop` は要求ごとに状態の `String` を作って戻す（差し引き 0）。`OnSecondChange` は `KanadeMsg::Tick` で通り、トークが無ければ GET。
- 足場の席は kanade の送り口を持たない（`GhostSession::for_test(None, …)`）ので、時間切れの知らせは kanade へ届かない。
- emo2 のシェルに箱は無い。箱の試験は試験の中で組んだシェルを `ShellBoxAssets` で渡す前例がある。
- D2D の絵の作る回数の数え口は無い。DWrite の行の配置だけ `DrawLineStore::creations` がある。
- 多重起動を止める仕組みは見当たらない（areka 本体に mutex の名は無い）。

### 9.2 7.1 の議題の決め（設計の前提・討議で確かめる）

| 議題 | 決め | 理由 |
|---|---|---|
| 1 測りの仕掛けの形 | M-A（private の底・トークあり／なし）＋M-B（経路なしの短い記録で段の数）を 1 コマンドに。経路つきの記録は帰属だけ。M-C は檻の中の場所取り（`window_with_sites`）として使う。M-D は取らない | 要件 1.2 が経路なしの段の数を求める。M-D は管理者の手順が増え、取れるかも未確認 |
| 2 残る量の物差し | 主は private の底（1 時間の走りと同じ量）、添えに Extents の 1 回あたり | 1.7 の比べの相手が private の底 |
| 3 毎秒の往復とトークの分け方 | 両方: トークあり・なしの 2 本（1.12）と、毎秒の往復の檻（3.1） | 要件どおり |
| 4 偽の境界に受け手の層を据えるか | 据えない。記録の履歴は上限のある控えとしてリークの判定表で扱う | 上限のある控えは直さない（4.7） |
| 5 選択肢の待ちの解き方 | `KanadeMsg::Choice`（本番の選び方・SHIORI へ `OnChoiceSelectEx` を通す） | 時間切れは 7 つの道に無い |
| 6 箱の文字の検体 | 試験の中で組んだ箱つきのシェルを `ShellBoxAssets` で足場へ渡す | emo2 に箱が無い。前例がある |
| 7 `TalkRig` の置き場所 | `alloc_talk_test_support.rs` へ移す | steering の `<stem>_test_support.rs`・1,000 行の目安 |
| 8 短い走りの長さ | `invoke-perf-run.ps1` に `rig`（13 分・静寂の確かめなし）を足し、新しい起こし役 `talk-rig.ps1` が束ねる | 走りの記録と `procs.csv` の採りを写さずに済む。ほかの spec と重なりなし |
| 9 SHIORI の往復の範囲 | S-C（偽の境界の中で符号化と応答の読みを通す）。WM_COPYDATA と i686 の helper は檻の外 | 常時の試験で x86 を避ける決まり |
| 10 ① のファイル | 直さず申し送り。閉じる時より後なら継続の spec へ | 7.6 |
| 11 檻に映らない道の固定 | 直したファイルの既存の数の型に作る回数を足す。emo-text に新しいファイルを足さない。数えられない所だけ測りの仕掛け | 3.10・ウェーブの約束 |
| 12 検体の写し | `talk-rig.ps1` が持つ（写し・`pasta.toml` の書き換えと読み返し・`save\` を消す） | 手順書より間違えにくい |

### 9.3 合成（synthesis）

- **一般化**: 7 つの道の檻は「drive を入れて、区切りから区切りまでを数える」1 つの形（`counted_via_shiori` と `Drive`）にまとめ、道の違いは入れ方と台本だけにした。既存の直の送りも `Drive::Start` で同じ形に乗るが、既存の 4 本は移すだけで書き換えない。
- **作るか使うか**: 走りの起こし方・採り・底の計算・段の読みは既存の道具を使い、口を足すだけ。新しく作るのは束ねる起こし役と、2 本の差を取る読みだけ。偽の境界の符号化は `areka-shiori-client` の公開の関数を使う。
- **簡素化**: 最後の判定でヒープの記録と 1 時間の走りを 1 本の走りに合わせる口（`heap-trace.ps1 -Profile hour`）は作らない。2 本の別の写しを同時に起こせば時間は同じで、記録が確保を変える心配も判定へ持ち込まない。`talk_rig.py` を `perf-loop.ps1` の自己較正の一覧に足すのはやめた（触るファイルを増やさない）。

### 9.4 危うさ

- 10 分の窓は 1 時間の走りの前半（傾きが後半の約 4 倍）の中にあるので、1.7 の ±30% に入らない恐れがある。合わなければ 1.8 のとおり温めと窓を直す。
- 仲介役の入れ直しが遅れると、測りの仕掛けの段の数は経路つきの記録になり、15 分を超える。
- 帰属が ① のファイル（字の行の絵・DWrite の山）を指すと、ウェーブの中では直せず、`areka_steps=0` に届かない。
