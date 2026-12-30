# 技術設計: anim-script-control

> 2026-12-30 に `main` の `51b6da6`（作業の枝の先頭は `a9664cf`・ソースは同じ）を読んで書いた。行番号と行数はこの木のもの。コードを読んだだけで、組み立て・テスト・実機・SSP の測りは行っていない。確かめていない点には「未確認」と書く。
>
> 上流の `seriko-script-triggers` は設計だけが `main` に在り、コードは無い。同 spec が作る物は「上流の」と書いて、今在る物と分ける。実装は同 spec の着地の後に始め、始める前に `/kiro-validate-design` でこの設計を引き直す。

## Overview

**Purpose**: ゴーストの作者が、始まったサーフェスアニメーションを台本から操れるようにする。終える（`\![anim,clear|stop,ID]`）・一時停止と再開（`pause`・`resume`）・ずらす（`offset`）・その場で絵を足す（`add`）・終わるまで台詞を待たせる（`\i[ID,wait]`・`\__w[animation,ID]`）の 8 つの指令を働かせる。

**Users**: 台本を書くゴーストの作者、`check_script` で台本を調べる人、そのゴーストの利用者。

**Impact**: 今は `\![anim,…]` が記録のほかに何も起こさず、待つ 2 つは知らないタグとして捨てられる。この設計の後は、seriko が 8 つの指令を今の再生の表に当て、待つ指令は dola に在る区切り `WaitForRelease` で台本を止める。指令を使わないゴーストの絵・時刻・記録は、要件 2.10 で `stop` を直した場合を除いて変わらない。

### Goals

- 待つ指令の区切りを、どの終わり方でも、受け口の無い起動でも、ちょうど 1 回だけ解く（要件 5・6）。
- 一時停止を、再生の時計を読む全部の所に 1 つの写し方で効かせる（要件 3）。
- ずらしと足した絵を、合成の入力 `PatternState` に載せ、メモの鍵と当たり判定に同じに効かせる（要件 4・7）。
- 引数の読み手を seriko に 1 つだけ置き、再生・厳しい検査・`check_script` が同じ答えを使う（要件 8）。

### Non-Goals

- `\i[ID番号]` で始める決まり、`animation*.name` の読み、`yen-e`（上流）。`\__w[時間]`・`\__w[clear]`（`talk-flow-tags`）。
- `\![anim,add,text,…]` の表示、`\![effect,…]`、キーフレームの指令、バルーンの面のアニメーション。
- 描く範囲（外形）を広げること。足した絵を後から操作すること。
- 待つ間の読み飛ばしの操作そのもの（`talk-fast-forward`）。ただし同 spec が先に着地していれば、アニメーションの待ちを飛ばせるようにする 2 つは、後の側としてこの spec が足す。未着地なら同 spec が足す（「隣の spec との分担」）。

## Boundary Commitments

### This Spec Owns

- 8 つの指令の引数の読み（`anim_directive.rs`）と、相手の選び方のうち「操作の相手」の範囲（`AnimationPicks::pick_target`）。
- 台本から操った結果の状態: 一時停止（`Playback::paused_at`）、ずれと足した絵（`PatternState` の台本の層）、時間の並びの時計（`AddedLayers`）、待ちの控え（`AnimWaits`）。
- 「必ず 1 回だけ解く」札 `ReleaseGuard` と、それを作る受け口 `SerikoGate`・`UnheldReleaseSink`。
- 運搬名 `ANIMATION_WAIT_TAG_CARRIER`（`\__w`）と、`\i` の `wait` の形。
- 受け手の表の 7 行、パラレルの表に足りない行、診断の対応、網羅台帳の 8 行、`doc/compat-architecture.md` §8 の節。

### Out of Boundary

- 再生の始め方・抽選・排他・`shared-index` の決まり。今の関数を通すだけにする。
- dola の再生機（`CuePlayer`）と dispatcher。1 行も変えない。
- `--event=` つきの `\![move]` の札（`areka-runtime` の `ReleaseToken`）。寄せない。
- 余白（`set_target_overflow`）。`element-keyframe-motion` が決める。

### Allowed Dependencies

- 依存の向き: `areka-talk` ← `areka-sakura` ← `areka-seriko` ← `areka-runtime` ← `areka-session` ← `areka`。`areka-parsers`・`areka-emo-compose` は `areka-seriko` より左、`areka-ghost` は `areka-runtime` より左に在る。右の名前を左から使わない。
- `areka-seriko` は `areka-talk` を今 `[dev-dependencies]` に持つ。`[dependencies]` へ移す。外の依存は足さない。
- `areka-emo-compose` は指令も時刻も知らない。描く物の一覧だけを受ける。
- `anim_directive.rs` は `looper`・`actor` を使わない純粋な読み手とする。

### 隣の spec との分担

どちらが先に着地してもよい。着地しているかは、着手のときに調べる。

| 相手 | 分け合う物 | 決まり |
|---|---|---|
| `sound-canon-tags` | 札 `ReleaseGuard`・判定 `holds_for_release`・結線の無い起動の受け口 `UnheldReleaseSink` | 先の側が、この設計の名前・形・置き場で作り、後の側が使う。判定の条件は、それぞれが自分の分を足す |
| `sound-canon-tags` | 解きの取っ手に渡す区切りの番号 | 番号は同 spec が作る。渡すことは後の側が足す。この spec が後なら、`SerikoGate` と `UnheldReleaseSink` が合図の番号を札に渡す |
| `talk-fast-forward` | 飛ばす待ち（アニメーション）と解けるまで待つ待ちの見分け・飛ばした区切りの札の無効化 | 後の側が 2 つとも足す。札の無効化は、区切りの番号が在れば番号で済む |
| `click-wait-tag`・`sakura-embed-directive` | 区切りの型 `WaitForRelease` | 型だけを共有する。`\![play,next,…]` と `\![embed]` は後ろを組まずに止めるので、判定の関数を通さずに同じ型の区切りを置く。seriko の札は作らない |
| `seriko-missing-surface-default` | 検出点 `SurfaceAbsent` の文面 | 同 spec が「既定の面を出す」と読める文面に替える。`add` は既定の面を出さないので使わない（「診断の対応」） |

### Revalidation Triggers

- 区切りを、札を使わずに越える機能を足すとき（`talk-fast-forward`）。越えた区切りの札が後で働くと、次の区切りを解いてしまう。後に着地した側が、札を無効にする口を足す（「隣の spec との分担」）。
- `CueSink` か `BootCueSink` に関数を足すとき。`SerikoGate` が中へ渡しているかを確かめる。
- 上流の `ScriptStart`・`refresh_for`・`seen_through`・`AnimationPicks` の形が、実装でこの設計と変わったとき。
- `Playback` に時刻の欄を足すとき。`as_of` が一緒に動かすかを確かめる。
- `PatternState` に欄を足すとき（`element-keyframe-motion`）。`copy_from`・`is_empty`・`compose_key_hash` をそろえる。

## Architecture

### Existing Architecture Analysis

| 今の作り | 困ること | 答え |
|---|---|---|
| `compile` は `--event=` つきの `\![move]` の直後にだけ `WaitForRelease` を置く（`compile.rs:460` 前後・`timed.rs:56`） | 待つ指令で止まらない | 条件を 1 つの関数 `holds_for_release` に寄せ、待つ指令を足す |
| 上限を越えるスコープの合図は `ScopeGate` が落とす（`scope_cue.rs:130`） | 区切りだけが残って台本が止まる | 札を落とす判断より前に作る。落とせば札が解く |
| 結線の成り立たない起動の受け口は `LogSink` と `DiscardSink` だけ（`boot_config.rs:758`） | 誰も解かない | `DiscardSink` を `UnheldReleaseSink` に替える |
| `CuePlayer` は、区切りに着く前の解きを 1 つ覚える（`runtime.rs` の `early_release`） | 2 回解くと次の区切りまで解ける | 札は使い切りで、1 つの合図に 1 枚だけ作る |
| `started_at` を読む所が一番上の側だけで 9 ファイル在る | 一時停止の漏れが出る | 読む前に写し `Playback::as_of` を通す |
| コマの無い着せ替えと `always` の経過 0 は、合成が定義から描く（`bind_steps.rs`・`plan_always.rs`） | コマの座標に足しても動かない | 合成の中で、一番上の animation ごとのずれを足す |
| `stop` は欄を空ける（`looper_calls.rs:236`） | 先頭の待ちが 0 の `always` は、経過 0 の絵が残る見込み | `clear` は「消えている」にする。`stop` は先にテストで確かめる |
| 同じ番号の `\s` は `PatternState` を消さない（`state.rs:281`） | ずれと足した絵が残る | 面を出した合図で、台本の層を消す作り直しをする |
| 変わった絵を共有の表に覚え続ける（`pattern_intern.rs`・表の差し替えまで消えない） | ずれの値の数だけ増え続ける | 台本の層を持つ絵は、共有の表に入れない |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Script[script text] --> Decode[sakura decode]
    Decode --> Compile[compile with release barrier]
    Compile --> Player[CuePlayer per flow]
    Player --> Gate[SerikoGate]
    Player --> Unheld[UnheldReleaseSink on fallback boot]
    Gate -->|cue| Inbox[seriko inbox]
    Gate -->|cue and ReleaseGuard| Inbox
    Inbox --> Arm[actor_anim]
    Directive[anim_directive] --> Arm
    Picks[AnimationPicks] --> Arm
    Arm --> Refresh[LoopRuntime refresh_for]
    Refresh --> Playback[Playback as_of]
    Refresh --> Layers[AddedLayers]
    Refresh --> Pattern[PatternState script layers]
    Arm --> Waits[AnimWaits]
    Waits -->|release once| Dispatcher[ghost dispatcher inbox]
    Unheld -->|release once| Dispatcher
    Dispatcher --> Player
    Pattern --> Compose[emo compose plan]
    Directive --> Judge[strict and check_script]
    Picks --> Judge
```

**選んだ形**: 指令の読み・待ちの控え・足した絵は新しいファイルに置き、再生への操作は上流の `refresh_for` に渡す種類を足して、今の評価の中で当てる（`research.md` 7 章の案 C）。指令の時刻まで引き金と働きのコマを当ててから操作する順・排他・発行の決まりを、そのまま使える。

**設計で決めたこと**（番号は `research.md` 8 章）:

| # | 決めたこと | 理由 | 採らなかった案 |
|---|---|---|---|
| 1 | 札を作るのは `areka-runtime` の `SerikoGate`。`ScopeGate` の代わりに seriko を包み、上限の判定も自分で呼ぶ | 上限で落とす合図の札も同じ所で落ちる。seriko の送り手が 1 つのままで、トークの終わりの知らせが 2 度出ない | `ScopeGate` の外にもう 1 枚包む（送り手の複製が 2 つ要る）。seriko に `BootCueSink` を実装する（`areka-ghost` への依存が要る） |
| 2 | 結線の無い起動は `UnheldReleaseSink` がその場で解く。`--event=` つきの `\![move]` の同じ穴も一緒に塞がる | 判定が `holds_for_release` 1 つなので、分ける方が条件が増える | 待つ指令だけを解く。再生の側で「名乗り出る受け口が無い区切り」を越える（dola の契約が増える） |
| 3 | 待ちの控えは、受信箱の 1 件の処理の後の 1 か所で突き合わせる。シェルの差し替えだけは同じ関数を別に呼ぶ | 終わり方は 7 か所に散っている。1 か所の漏れが台本を止める | 終わる所ごとに知らせる |
| 4 | 途中で終わった時刻は `CellHistory` から引き、無ければ `seen_through` を使う | 呼び出しの `stop` と排他はコマの予定の時刻で止める。面の切り替えと隠すは控えに載らないので、`on_surface_changed` が受ける合図の時刻を待ちの控えへ写す。引けずに `seen_through` を使うのは、シェルの差し替え・スコープを忘れるとき・同じ合図の中で控えが空になったときだけで、差はふつう刻み 1 回（16 ミリ秒）まで | 処理した時刻だけを使う |
| 5 | 一時停止は `Playback::paused_at` に止めた時刻を持つ。読む側は、止めていた長さだけ時計をずらした写し `as_of(時刻)` を読む | 今の式を 1 つも変えずに済み、再開は写しを書き戻すだけになる | 「今」の代わりに `min(今, 止めた時刻)` を渡す（部品の起点を求める `origin.rs` は「今」を別に使うので、そこだけ合わない）。別の表へ移す |
| 6 | ずれは `PatternState` の「animation の番号 → ずれ」の表に持つ | コマ・`always` の経過 0・着せ替えの手順・取り込んだ絵に 1 つの決まりで効く。メモの鍵に自然に入る | コマの座標に足す（着せ替えが崩れる） |
| 7 | `insert` で差し込まれた着せ替えには、差し込んだ側のずれを掛けない。自分のずれだけを掛ける | 要件 4.10。今も差し込まれた側は自分の座標で描く | 差し込んだ側と一緒に動かす |
| 8 | `base` のコマは、相手にずれを掛けても土台を動かさない | 今の `base` はコマに書いた座標も使わない（`plan_base.rs` の `replace_root`）。土台ごと動かす指令は `add,move` に在る | 土台を動かす |
| 9 | pattern定義の `stop` は、直す前のテストで絵が残ることを確かめられたときだけ、この spec で直す | 要件 2.10 | 別に起票する |
| 10 | 上流の `ScriptStart` に種類を足す。`refresh_for` は、相手の再生の状態も返す | 型と口を増やさない。待ちを始めるには、始めた再生の終わりの時刻が要る | 操作ごとに口を作る |
| 11 | `ScriptStart` が `None` と `YenE` のほかなら、`is_continuous` の門を通す | 上流が `\i` で同じ門を開けている。着せ替えだけのシェルでも `offset` を当てる | 門の判定を面ごとに変える |
| 12 | 引数の読み手は `areka-seriko` の `anim_directive.rs` に 1 つ置く。待つ形かどうかだけは `areka-sakura` の `animation_wait_target` が決め、読み手もこれを呼ぶ | `compile` は seriko を見られない。同じ関数なので、区切りと札が食い違わない | 2 つの層で別々に読む |
| 13 | パラレルの表の `\\i`・`\__w` の 2 行は、着手の時に無い方だけをこの spec が足す | 上流の設計は `parallel-visual-script` の着地より前の木で書かれ、`\\i` の行を挙げていない | 上流に戻す |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 言語 | Rust 2024（今のまま） | 全部 | 外の依存は足さない |
| 区切り | `dola` の `BarrierKind::WaitForRelease`（今在る物） | 台本を止める | 変えない |
| 解きの道 | `areka-talk` の `ReleaseLine`・`ReleaseHandle`（今在る物） | seriko のスレッドから dispatcher へ直に入れる | 使い切りの札を足す |
| 記録 | `tracing` | 警告と、調べるときの記録 | `.kiro/steering/logging.md` に従う |

## File Structure Plan

上限は 1 ファイル 1,000 行。「後」はこの spec だけを足した見込みで、上流の分は括弧に書く。着手の時に測り直す。

### 新しいファイル

```
crates/areka-talk/src/
├── release_guard.rs              # 使い切りで、落ちても解く札（約 70 行）
└── release_guard_tests.rs
crates/areka-ghost/src/
├── unheld_release_sink.rs        # 受け口の無い起動で、待つ合図をその場で解く（約 80 行）
└── unheld_release_sink_tests.rs
crates/areka-runtime/src/
├── seriko_gate.rs                # seriko の包み: 上限の判定・流れの控え・札作り（約 150 行）
└── seriko_gate_tests.rs
crates/areka-emo-compose/src/
├── pattern_script.rs             # PatternState の台本の層（ずれ・足した絵）の口（約 90 行）
├── pattern_script_tests.rs
└── plan_script_tests.rs          # ずれと足した絵の描く順・座標・土台
crates/areka-seriko/src/
├── anim_directive.rs             # \![anim,…] の引数の読み（約 200 行）
├── anim_directive_tests.rs
├── actor_anim.rs                 # 指令の腕: 面・相手・警告・当てる（約 280 行）
├── actor_anim_tests.rs
├── looper_playback.rs            # Playback（looper.rs から移す）・as_of（約 80 行）
├── looper_playback_tests.rs
├── looper_control.rs             # 終える・止める・戻す・ずらす・面を出したときの片付け・PlayState（約 220 行）
├── looper_control_tests.rs
├── looper_pause_tests.rs         # 時計を読む所ごとの一時停止
├── looper_wait.rs                # 待ちの控えと突き合わせ（約 170 行）
├── looper_wait_tests.rs
├── looper_added.rs               # 足した絵の並びと時計（約 170 行）
├── looper_added_tests.rs
└── actor_anim_fixture_tests.rs   # 検体の断片を通す
crates/areka-seriko/tests/fixtures/anim-control/
├── surfaces.txt                  # 9130〜 の面
└── README.md                     # 面の一覧・記録の件数・実機の手順
crates/areka/src/runtime_tests/
├── anim_unchanged_tests.rs       # 指令を使わない台本の、変える前の期待
└── anim_wait_tests.rs            # 台本 → dispatcher → seriko → 後ろの字
```

検体の面の番号は、上流が使う 9110〜 を避けて 9130 から使う（着手の時に確かめる）。新しいファイルのテストの `mod` は、そのファイルの末尾に置く。`looper.rs` の末尾の一覧には足さない。

### Modified Files

| ファイル（`crates/`） | 今 → 後 | 変えること |
|---|---|---|
| `areka-parsers/src/sakura/model.rs` | 196 → 202（上流 +11） | `ANIMATION_WAIT_TAG_CARRIER` |
| `areka-parsers/src/sakura/mod.rs` | 65 → 66 | 再公開 |
| `areka-parsers/src/sakura/decode.rs` | 508 → 520（上流 +16） | `\i` の腕に `wait` の形、`\__w` の `animation` の腕 |
| `areka-sakura/src/timed.rs` | 228 → 262 | `animation_wait_target`・`holds_for_release` |
| `areka-sakura/src/compile.rs` | 922 → 927（上流 +13・`talk-flow-tags` +78） | 区切りの条件・`surface_follows` の腕 1 つ。分割は下 |
| `areka-sakura/src/break_position.rs` | 155 → 155 | 区切りの判定を `holds_for_release` に替える（待ちの後の中断位置を合わせる） |
| `areka-sakura/src/parallel.rs` | 238 → 240 | 当てる表の 1〜2 行 |
| `areka-sakura/src/strict.rs` | 296 → 296〜400 | `check-script-arg-checks` が無いときだけ（「記録と検査」） |
| `areka-talk/src/lib.rs` | 222 → 225 | 宣言と再公開 |
| `areka-ghost/src/lib.rs` | — | 宣言 |
| `areka-session/src/boot_config.rs` | 833 → 836 | 結線の無い起動の受け口 2 つと、その説明（`areka-runtime/src/lib.rs`・`ghost_session.rs`・`areka-ghost/src/runtime.rs` の `DiscardSink` の説明も直す） |
| `areka-session/src/runtime_boot.rs` | 264 → 264 | seriko の包みを `SerikoGate` に替える 2 か所 |
| `areka-runtime/src/lib.rs` | 815 → 816 | 宣言 |
| `areka-runtime/src/scope_cue.rs` | 205 → 206（上流 +4） | 上限の判定 `ScopeGate::passes` を `pub(crate)` にする |
| `areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs` | 467 → 476・— | 7 行と見本 |
| `areka-runtime/src/strict_judges.rs`（在れば `strict_args.rs`） | 49 → 60 | 引数の答えの写し |
| `areka-emo-compose/src/pattern.rs` | 604 → 622 | 欄 2 つ・`copy_from`・`is_empty`・`mod` |
| `areka-emo-compose/src/plan.rs` | 720 → 732 | `Level::shift` |
| `areka-emo-compose/src/plan_order.rs`・`bind_steps.rs` | 195 → 205・222 → 230 | ずれを足す |
| `areka-emo-compose/src/plan_stage.rs`・`plan_base.rs` | 65 → 90・130 → 131 | 足した絵を最後に積む |
| `areka-emo-present/src/presenter/timing.rs` | — → +10 | 性能の記録の鍵に台本の層を混ぜる |
| `areka-seriko/Cargo.toml` | — | `areka-talk` を通常の依存へ。`[dev-dependencies]` に `areka-emo-atlas` を足す（合成の計画まで見るテストの `AtlasTable` のため）。`areka-emo-atlas` が使う内部のクレートは `areka-parsers` と、テスト用の道具 2 つだけなので循環しない。`areka-seriko` は `areka-emo-compose` を通してもう間接に使っているので、ライブラリの依存は増えない |
| `areka-seriko/src/lib.rs` | 98 → 104（上流 +4） | 宣言と再公開 |
| `areka-seriko/src/animation_pick.rs`（上流） | — → +25 | `pick_target` |
| `areka-seriko/src/table.rs`・`table_import.rs` | 717 → 728（上流 +22）・192 → 196 | 待ちの合計が 0 の `always` の番号を控える |
| `areka-seriko/src/state.rs` | 968 → 971 | `drop_residual_frames` が「消えている」の欄も空ける |
| `areka-seriko/src/looper.rs` | 944 → 950（上流 +12） | `Playback` を移して約 12 行減らし、欄 2 つ・宣言・刻みの条件を足す |
| `areka-seriko/src/looper_script.rs`（上流） | — → +35 | `ScriptStart` の種類 |
| `areka-seriko/src/looper_refresh.rs` | 330 → 365（上流 +29） | 門・操作を当てる所・返す値 |
| `areka-seriko/src/looper_calls.rs` | 407 → 425（上流 +38） | 止めた再生の読み方・当て終えた印・（2.10）`stop` の絵 |
| `areka-seriko/src/looper_{exclusive,hover,play,shared,start,trigger}.rs` | 199・74・222・177・194・401 → 各 +2〜+20 | `as_of` を通す。`shared` は控えに開始の時刻を足す |
| `areka-seriko/src/looper_stage.rs` | 275 → 283（上流 +7） | スコープを忘れるときに足した絵を捨てる。`on_surface_changed` が待ちの控えに時刻を写す |
| `areka-seriko/src/actor.rs` | 854 → 885（上流 +39） | メッセージ 1 種・腕の振り分け・突き合わせの 2 か所 |
| `areka-seriko/src/actor_script.rs`（上流） | — → +25 | `\i` の腕が `wait` と札を受ける |
| `areka-seriko/src/actor_sink.rs` | 229 → 270（上流 +33） | `emit_waiting`・検査の口を添える範囲・足す面の判定 |
| `areka-seriko/src/actor_shell_arm.rs` | 177 → 183 | 同じ面の出し直しで片付ける |
| `areka-seriko/src/skin_facts.rs` | 131 → 160（上流 +34） | 操作の相手と足す面の判定 |
| `areka/src/mcp/check_script_judge.rs` | 187 → 215（上流 +40） | 相手と足す面を診る |

**`compile.rs` の分割**: 着手の時に「今の行数 + 5」が 950 を越えるなら、選択待ちの時間の読み（`choice_timeout_of`・`ChoiceTimeoutDirective`・`parse_choice_timeout`・820〜880 行の約 60 行）を `choice_timeout.rs` へ移してから足す。名前と範囲は `talk-flow-tags` の設計が決めた物と同じにする。

| 着地の順 | 分ける人 |
|---|---|
| `talk-flow-tags` が先 | 同 spec。上流の後では 1,013 行になるので、同 spec が自分の決まりで分ける。この spec は分けない |
| この spec が先（`compile.rs` を触る spec が上流だけのとき） | 誰も分けない。940 行前後に収まり、後の `talk-flow-tags` が分ける |
| ほかの spec も先に入り、950 行を越えている | 着手の時に `choice_timeout.rs` が無ければ、この spec が 2.1 の最初に分ける |

**`looper.rs` の分割**: 足した後が 980 行を越える見込みなら、`SerikoLoopConfig` とその `impl`（約 60 行）を `looper_config.rs` へ移し、元の名前で再公開する。

文書（実装のときに直す）: `doc/compat-architecture.md` §8・`doc/parallel-script.md`・`doc/ssp-mcp/areka-tools.md`・`doc/ukadoc-coverage/ledger/sakura-script.toml`・`doc/ukadoc-coverage/roadmap-draft.md`。

**今の動きを固定していて、直すテスト**:

| テスト | 直す中身 |
|---|---|
| `areka/src/runtime_tests/zorder_wiring_tests.rs:50` 前後 | 受け口の並びの綴りの `ScopeGate::new(surface)` を `SerikoGate::new(surface)` に替える |
| `areka-session/src/runtime_boot_parallel_tests.rs:181` | seriko の包みを `SerikoGate` に替える |
| 上流の `decode_animation_tests.rs` | `\i[ID,wait]` を知らないタグとする例だけを、使える形へ移す。`\i[61,]`・`\i[a,b]` は変えない |
| `areka-session/src/ghost_quit_logsink_tests.rs:55-63` | 結線の無い起動の受け口の写しを、`UnheldReleaseSink` の組に替える |
| `areka-sakura/src/break_position_tests.rs:309-313` | 綴りの一覧に `\i[1,wait]` と `\__w[animation,1]` を足す |
| `areka-sakura/src/compile_parallel_tests.rs:354` | `\i[1]` が当たる形の期待（上流が直していなければ） |
| `areka/src/runtime_tests/consumer_ledger_parallel_tests.rs` | 表の行ごとに表示の指令がちょうど 1 件出ることを求める作り。`\i` は足場の seriko にアニメーションが無く、`\__w[animation,ID]` は表示の指令を出さずに区切りを足すので、足場にアニメーションと送り口を持たせ、待つ指令は解きが届いたことで seriko まで届いたと数える |
| 受け手の表・検出点・診断の行の数を数えるテスト | 着手の時の数に足す |
| `Playback { … }` を組むテスト 3 つ（`looper_exclusive_tests`・`looper_history_tests`・`looper_stage_tests`） | 欄 `paused_at: None` |

## System Flows

### 待つ指令

```mermaid
sequenceDiagram
    participant P as CuePlayer
    participant G as SerikoGate
    participant S as seriko actor
    participant W as AnimWaits
    participant D as dispatcher
    P->>G: carrier i with wait at T
    G->>G: make ReleaseGuard with floor T
    G->>S: WaitCue with guard
    P->>P: stop at WaitForRelease
    S->>S: refresh_for T starts the animation
    alt end is known
        S->>W: keep guard with start and end
        Note over W: settle after each message
        W->>D: release once at end or stop time
    else no target or not started or endless or paused
        S->>D: drop guard releases at T
    end
    D->>P: resolve_release
    P->>P: following cues count from release time
```

- `CuePlayer` は合図を配った次の `step` で区切りに着く。解きは dispatcher の受け箱を通るので、必ず区切りに着いた後に届く。
- 解く時刻が区切りの時刻と同じなら起点は動かず、後ろの字は今の時刻のまま続く。後なら、区切りの台本の時刻が解いた時刻に当たるように起点が動く（要件 5.4）。`compile` の `offset` は進めないので、待った時間は `\__w[時間]` の経過に入らない（要件 5.7）。

### 再生の状態と指令

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Playing: start by script or trigger or call
    Playing --> Paused: pause
    Paused --> Playing: resume
    Paused --> Playing: same surface shown again
    Paused --> Playing: started again from the first pattern
    Playing --> Residual: last pattern reached
    Playing --> Idle: clear or stop or minus one
    Paused --> Idle: clear or stop or evicted or gate closed
    Residual --> Idle: clear
    Residual --> Playing: start
    Playing --> Idle: surface changed or hidden
    Paused --> Idle: surface changed or hidden
```

`always` を `clear` した後の `Idle` には「止めた `always`」の印が付き、面を出すまで始め直さない。待ちは `Playing` の間だけ続き、ほかの状態へ移った時に解ける。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 今のスコープの今の面から選ぶ | `actor_anim` | `ScopeStates::surface_of`・`pick_target` | — |
| 1.2 | 名前で選ぶ | `AnimationPicks` | `pick`・`pick_target` | — |
| 1.3 | `\s` の後は切り替えた面 | 合図の順・受信箱（今の作り） | — | 待つ指令 |
| 1.4 | 無いとき警告して続ける・合計 0 の `always` | `actor_anim`・`AnimationPicks` | `pick_target`・札が落ちる | 待つ指令 |
| 1.5 | 面が無いとき | `actor_anim` | `surface_of` が `None`・札が落ちる | 待つ指令 |
| 1.6 | ID が無いとき | `anim_directive`・`actor_anim`・`animation_wait_target` | `AnimRefusal::Unreadable`・区切りを置かない | — |
| 1.7 | 知らない第 1 引数 | `anim_directive`・`actor_anim`・受け手の表 | `AnimRefusal::UnknownWord` | — |
| 2.1 | 再生を終えて絵を消す | `looper_control` | `AnimControl::Clear` | 再生の状態 |
| 2.2 | 残った絵を消す | `looper_control` | 同上 | 再生の状態 |
| 2.3 | `stop` は `clear` と同じ | `anim_directive` | 同じ値に読む | — |
| 2.4 | 自動の物は次の時機に始まる | 今の抽選と引き金 | — | — |
| 2.5 | `always` は面を出すまで止める | `looper_control` | `StoppedAlways` の印 | 再生の状態 |
| 2.6 | 着せ替えの絵は消さない | `looper_control` | 欄を空け、手順を描く | — |
| 2.7 | 排他の終了 | `looper_control` | `TopPlays::stop`・`reopened_at` | — |
| 2.8 | 何も無い相手は無言 | `looper_control` | 何もしない | — |
| 2.9 | `move` のずれは戻さない | `Shifts`（触らない） | — | — |
| 2.10 | pattern定義の `stop` の先頭の絵 | `looper_calls` | 先に書くテスト | — |
| 3.1 | 出ている絵のまま止める | `looper_control`・`Playback` | `AnimControl::Pause`・`as_of` | 再生の状態 |
| 3.2 | 残りの待ちから続ける | `Playback` | `AnimControl::Resume`・`as_of` | 再生の状態 |
| 3.3 | ほかを変えない | `Playback` | 相手 1 本の欄だけ | — |
| 3.4 | 面を出したら捨てる | `looper_control` | `ScriptStart::Reshown` | 再生の状態 |
| 3.5 | 台本の終わりで続く | `Playback` | 台本の終わりを見ない | — |
| 3.6 | 再生中と数える・排他も続く | `Playback` | 抽選・引き金・`holds` が `as_of` を読む | — |
| 3.7 | 始め直しで捨てる | `TopPlays::start` | 新しい `Playback` に置き換える | 再生の状態 |
| 3.8 | 効く相手が無ければ何もしない | `looper_control` | 何もしない | — |
| 4.1 | 絵をずらす | `PatternState`・`Level::shift` | `set_offset` | — |
| 4.2 | 着せ替えもずらす | `bind_steps` | `Level::shift` | — |
| 4.3 | 省略は 0 | `anim_directive` | 空の欄を 0 と読む | — |
| 4.4 | 置き換える | `PatternState` | `set_offset` | — |
| 4.5 | 絵と同じ倍率 | 合成（原寸の値）・今の表示の行列 | — | — |
| 4.6 | 再生前のずれを覚える | `PatternState` | 番号の表はコマと別 | — |
| 4.7 | 終わりと始め直しで保つ | `PatternState` | 同上 | — |
| 4.8 | 面を出したら 0 | `looper_control`・`ScopeStates::apply` | `Reshown`・`clear_script` | — |
| 4.9 | 台本の終わりで保つ | `PatternState` | 台本の終わりを見ない | — |
| 4.10 | 窓とほかの絵は動かない | `Level::shift` | 番号ごとの値 | — |
| 4.11 | 読めない値 | `anim_directive`・`actor_anim` | `AnimRefusal::Unreadable` | — |
| 4.12 | 外形の外は描かない | 今の外形（触らない） | — | — |
| 5.1 | 始めて終わりまで待つ | `compile`・`SerikoGate`・`actor_script`・`AnimWaits` | `holds_for_release`・`PlayState::Until` | 待つ指令 |
| 5.2 | 再生中の相手を待つ | `actor_anim`・`AnimWaits` | `ScriptStart::Observe` | 待つ指令 |
| 5.3 | 再生していなければ待たない | `actor_anim` | `PlayState::Stopped` | 待つ指令 |
| 5.4 | 終わりの時刻から数える | `AnimWaits`・`ReleaseGuard` | `release(終わりの時刻)` | 待つ指令 |
| 5.5 | 排他で始められないとき | `actor_script` | `PlayState::Stopped`・上流の記録 | 待つ指令 |
| 5.6 | `wait` でない語 | 読み手の `\i` の腕 | `Raw` と `UnknownTag` | — |
| 5.7 | `\__w[時間]` に数えない | `compile` | 区切りは `offset` を進めない | — |
| 5.8 | 最後の命令でも待つ | `compile`・`CuePlayer`（今の作り） | 区切りが末尾の項目になる | — |
| 6.1 | 終わりの無い相手 | `actor_anim`・`actor_script` | `PlayState::Endless`・警告 | 待つ指令 |
| 6.2 | 一時停止中の相手 | `actor_anim` | `PlayState::Paused`・警告 | 待つ指令 |
| 6.3 | 止められたら解く | `AnimWaits` | `settle_waits`・`CellHistory` | 待つ指令 |
| 6.4 | 再生が消えたら解く・続けば待つ | `AnimWaits`・`SharedCarry` | `settle_waits`・`follow` | 待つ指令 |
| 6.5 | 始め直し・一時停止で解く | `AnimWaits` | 開始の時刻と `paused_at` を比べる | 待つ指令 |
| 6.6 | 中断と置き換え | 今の `close_main`・古い解きの破棄 | — | — |
| 6.7 | 終了を遅らせない | 今の `on_close`・`ReleaseLine` | — | — |
| 6.8 | 流れだけを待たせる | `SerikoGate`・パラレルの表 | `begin_flow`・`FlowId` | 待つ指令 |
| 7.1 | 一番手前に重ねる | `AddedLayers`・`push_added` | `PatternState::set_added` | — |
| 7.2 | `overlayfast` | 同上 | `PatternFrame::method` | — |
| 7.3 | ベースサーフェスを替える | 同上・`replace_root` | 語 `Base` の足した絵 | — |
| 7.4 | `move` | `Shifts` | `ScriptStart::Move` | — |
| 7.5 | 座標つきの `overlay` | `AddedLayers`・`push_added` | `PatternFrame` の `x`・`y` | — |
| 7.6 | 時間の並び | `AddedLayers` | `AddedRun` | — |
| 7.7 | 1 回で消える | `AddedLayers` | `Repeat::Once` | — |
| 7.8 | 繰り返す | `AddedLayers` | `Repeat::Always` | — |
| 7.9 | 合計 0 の `always` | `AddedLayers`・`actor_anim` | `Repeat::Still`・警告 | — |
| 7.10 | 重ねる・置き換える | `AddedLayers`・`Shifts` | 並びの末尾へ足す・`base` は 1 つ | — |
| 7.11 | 面を出したら捨てる | `LoopRuntime::on_surface_shown`・`Shifts` | `AddedLayers::forget` | — |
| 7.12 | 指令の相手にしない | `AnimationPicks` | 足した絵は番号を持たない | — |
| 7.13 | 無いサーフェス | `actor_anim` | `naming_surface_ids`・警告 | — |
| 7.14 | 形に合わない引数 | `anim_directive`・`actor_anim` | `AnimRefusal::Unreadable` | — |
| 7.15 | `text` は未対応 | `anim_directive`・`actor_anim` | `AnimRefusal::Unsupported` | — |
| 7.16 | 外形の外は描かない | 今の外形（触らない） | — | — |
| 8.1 | 正しい台本を報告しない | 受け手の表・読み手の腕 | 表の 7 行 | — |
| 8.2 | `missing_animation` | `check_script_judge`・`skin_facts` | `target_missing` | — |
| 8.3 | 引数の誤りの種類 | `anim_arg_faults`・受け手の表・読み手 | `ArgFaults` | — |
| 8.4 | `missing_surface` | `skin_facts` | `added_surface_missing` | — |
| 8.5 | `ignored` | `anim_arg_faults` | `ArgumentsUnsupported` | — |
| 8.6 | 厳しい検査も同じ | `compile_strict`・`SerikoSink`・`actor_anim` | `CueProbe`・`command_points` | — |
| 8.7 | 操作と待ちの記録 | `looper_control`・`looper_wait` | 「記録」の表 | — |
| 8.8 | 使わないゴーストは同じ | 全部 | 「変えないことの確かめ」 | — |
| 9.1 | 時刻を渡すテスト | テスト方針 | — | — |
| 9.2 | 正典の記述例 | `actor_anim_fixture_tests`・`anim_wait_tests` | — | — |
| 9.3 | 解ける条件を 1 つずつ | `looper_wait_tests`・`anim_wait_tests` | — | — |
| 9.4 | 実機 | 検体の断片・「実機の確かめ」 | — | — |
| 9.5 | 網羅台帳 | 「文書と台帳」 | — | — |
| 9.6 | §8 とパラレルの節 | 「文書と台帳」 | — | — |
| 9.7 | `areka-tools.md`・上流のテスト | 「文書と台帳」・直すテストの表 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| 台本の読みと区切り | parsers・sakura | 待つ形を運び、区切りを置く | 1.6, 5.1, 5.6〜5.8, 6.8 | `compile`（P0） | Service |
| `ReleaseGuard` | talk | 1 回だけ、必ず解く | 5.4, 6 の全部 | `ReleaseHandle`（P0） | Service |
| `SerikoGate` | runtime | 流れごとに札を作って渡す | 1.3, 5.1, 5.2, 6.8 | `SerikoSink`（P0） | Event |
| `UnheldReleaseSink` | ghost | 受け口の無い起動で解く | 6 の目的 | `ReleaseGuard`（P0） | Event |
| 台本の層と合成 | emo-compose | ずれと足した絵を描く | 4, 7.1〜7.3, 7.5, 7.16 | `Level`（P0） | State |
| `anim_directive` | seriko | 引数を読む | 1.6, 1.7, 2.3, 4.3, 4.11, 7.14, 7.15, 8.3 | なし | Service |
| `AnimationPicks::pick_target` | seriko | 操作の相手を選ぶ | 1.1, 1.2, 1.4, 8.2 | 上流の `pick`（P0） | Service |
| `Playback::as_of` | seriko | 一時停止を時計に写す | 3 | `Pace`（P0） | State |
| `looper_control` | seriko | 評価の中で操作を当てる | 2, 3, 4.6〜4.9 | `refresh_for`（P0） | Service |
| `AnimWaits` | seriko | 待ちを控え、解く | 5.2〜5.5, 6 | `CellHistory`（P0） | State |
| `AddedLayers` | seriko | 足した絵の並びと時計 | 7 | `PatternState`（P0） | State |
| `actor_anim` | seriko | 合図から当てるまで | 1, 5.3, 6.1, 6.2, 7.13, 8.7 | 上の全部（P0） | Event |
| 記録と検査 | sakura・seriko・runtime・areka | 同じ答えを診断にする | 8 | `anim_directive`（P0） | Service |

### 台本の側

#### 台本の読みと区切り

| 綴り | 読み手の答え | 区切り |
|---|---|---|
| `\i[61]`・`\i[名前]` | 上流のまま | 無し |
| `\i[61,wait]`・`\i[名前,wait]` | `GenericCommand { name: "\\i", raw_args: ["61", "wait"] }` | 在り |
| `\i[,wait]` | 同じ形（`["", "wait"]`） | 無し |
| `\i[61,]`・`\i[61,foo]`・`\i[61,wait,x]` | 上流のまま `Raw` と `UnknownTag` | 無し |
| `\__w[animation,400]` | `GenericCommand { name: "\\__w", raw_args: ["animation", "400"] }` | 在り |
| `\__w[animation,400,余り]` | 同じ形（`["animation", "400", "余り"]`）。余りは読まずに働かせ、警告する | 在り |
| `\__w[animation]`・`\__w[animation,]` | 同じ形 | 無し |
| `\__w[ほか]` | `talk-flow-tags` の物か、今の `Raw` | — |

```rust
// areka-parsers: model.rs
/// `\__w[animation,ID]`（アニメーションの終わりを待つ）を載せる汎用コマンドの運搬名。
pub const ANIMATION_WAIT_TAG_CARRIER: &str = "\\__w";

// areka-sakura: timed.rs
/// アニメーションの終わりを待つ指令なら、相手の ID（空でない）。
pub fn animation_wait_target<'a, S: AsRef<str>>(name: &str, raw_args: &'a [S]) -> Option<&'a str>;
/// 長さの先に決まらない処理を待つため、直後に `WaitForRelease` を置く命令か。
pub fn holds_for_release(name: &str, raw_args: &[String]) -> bool;
```

- `compile` は、今の `timed.is_some_and(|t| t.holds_for_release())` の所で `holds_for_release` を呼ぶ。中断位置を求める `break_position.rs`（105〜110 行）も、`TimedTiming` の判定の代わりにこれを呼ぶ。区切りの置き方・控えの数え方（`barriers`）・`offset` は変えない。区間の中では今の積む先に置かれるので、その流れだけが止まる。
- `\__w` の読み手の腕は、`talk-flow-tags` が先ならその腕の `animation` の枝を埋め、後なら `animation` のときだけの腕を作る。
- `surface_follows` は、待つ指令を「時間を使う命令」に足す。`\p[2]\i[5,wait]\s[20]` で、既定の面を出してから待つためである。`\![move,--event=…]` の今の答えは変えない（要件 8.8）。
- `backlog-marks-rollback` が先に着地していれば、台本の先頭の長さを数える `head_len` は「台本を待たせる命令」で先頭を終える。その判定も `TimedTiming` の `holds_for_release` を直に見るので、`holds_for_release(name, raw_args)` に替えて、待つ指令でも先頭を終えるようにする。後に着地するなら、同 spec がこの関数を呼ぶ。
- `APPLIED_COMMANDS` に、無ければ `&[ANIMATION_TAG_CARRIER]` と `&[ANIMATION_WAIT_TAG_CARRIER, "animation"]` を足す。
- 待つ指令だけの台本は、`\![…]` だけの台本と同じに前の台詞を消す。

#### `ReleaseGuard`

```rust
// areka-talk: release_guard.rs
/// 区切り 1 つを解く責めの札。使わずに落ちても 1 回だけ解く。
#[derive(Debug)]
pub struct ReleaseGuard { handle: Option<ReleaseHandle>, floor: TimePoint }

impl ReleaseGuard {
    /// `floor` は合図の発火時刻。解く時刻はこれより前にならない。
    pub fn new(handle: ReleaseHandle, floor: TimePoint) -> Self;
    /// `at`（`floor` より前なら `floor`）に解く。
    pub fn release(self, at: TimePoint);
}
impl Drop for ReleaseGuard { /* 残っていれば floor で解く */ }
```

- 事後条件: 1 枚につき `ReleaseLine` への送りはちょうど 1 回。`handle` を取り出してから送るので、`release` の後の `Drop` は何もしない。
- 送りの失敗（受け箱が止まった後）は捨てる。ゴーストの終了を妨げない（要件 6.7）。
- 落ちた札は発火時刻で解く。待たない道ではこれが正しい時刻である。待っている途中に seriko のスレッドが panic で落ちたときも同じ時刻になり、その間の台詞が一度に出る。台本は最後まで進むので、時計を足して防ぐことはしない。
- 既に在る `ReleaseToken` を使わないのは、`move` の記録の名前と時計を持ち、`areka-seriko` から見えないためである。

#### `SerikoGate`

```rust
// areka-runtime: seriko_gate.rs
/// seriko の受け口の包み。上限を越えるスコープの合図を落とし、待つ合図には区切りを解く札を添える。
pub struct SerikoGate { seriko: SerikoSink, flow: Option<FlowId>, line: Option<ReleaseLine> }

// areka-seriko: actor_sink.rs
impl SerikoSink {
    /// 待つ合図を、区切りを解く札と一緒に合図と同じ列へ送る。
    pub fn emit_waiting(&mut self, cue: TalkCue, release: ReleaseGuard, probe: Option<&CueProbe>);
}
```

合図 1 つの扱い:

1. 正準のキャリアで `animation_wait_target` が在れば、札を作る（`flow`・`line`・`cue.fire_time`）。
2. `ScopeGate::passes` が偽なら戻る。札は落ちて発火時刻で解ける。
3. 札が在れば `emit_waiting`、無ければ今の `emit` か `emit_with`。

- `compile` の区切りの判定 `holds_for_release` は、待つ指令かどうかを 1 と同じ `animation_wait_target` で見るので、待つ指令の区切り 1 つに札 1 枚になる。区切りの無い合図に札を作ると、次の区切りを先に解いてしまうので、この一致をテストで固定する。判定を通さずに同じ型の区切りを置く、後ろを組まずに止める命令（`click-wait-tag` の `\![play,next,…]`・`sakura-embed-directive` の `\![embed]`）は例外で、一致のテストの相手から除く。
- `flow` か `line` が無ければ札を作れない。`warn!`（`anim_wait_unwired`）を残して札なしで送る。`begin_talk`・`begin_flow`・`bind_release_line` は dispatcher が必ず最初の合図より前に呼ぶので、起きるのは結線の誤りだけである。
- 上書きする関数: `clone_box`（`flow` は空・`line` は写す）・`begin_talk`・`begin_flow`・`bind_release_line`・`emit`・`emit_with`・`origin_set`・上流の `script_end_reached`。`preview` と選択待ちの 3 つは、`SerikoSink` が使わないので既定のままにする。
- `emit_waiting` は `SerikoMsg::WaitCue { cue, release, probe }` を `send_burst` で送り、`TalkLane` を通す。今の `deliver` と同じに `started` を真にする。立てないと、待つ指令だけの台本で `TalkEnded` が送られない。送れなければ今の `deliver` と同じ `error!` を残し、戻ってきたメッセージごと札が落ちる。
- **ゴーストが 2 体以上のとき**: 送り口は dispatcher ごとに作られ、受け口はゴーストごとに組まれる。`TalkId` が 2 体で同じ番号になっても、札は自分の dispatcher にしか届かない。共有の状態は持たない。

#### `UnheldReleaseSink`

```rust
// areka-ghost: unheld_release_sink.rs
/// 待つ合図を引き受ける受け口が無い起動で、区切りをその場で解く受け口。
#[derive(Default)]
pub struct UnheldReleaseSink { line: Option<ReleaseLine>, flow: Option<FlowId> }
```

- `holds_for_release` が真の合図で札を作り、すぐに落とす。ほかの合図は捨てる（`DiscardSink` と同じ）。
- `ghost_boot_options` の `DiscardSink` をこれに替え、空だったパラレルの流れの受け口にも 1 つ入れる。`LogSink` は 1 本のままなので、合図ごとの記録の数は変わらない。
- `--event=` つきの `\![move]` では、長さの分より先に解きが届く。`CuePlayer` はこれを覚え、区切りに着いた時に起点を動かさずに越える。

### 合成の側（`areka-emo-compose`）

#### 台本の層

```rust
// pattern_script.rs（pattern.rs の子）
impl PatternState {
    /// 一番上の animation の絵のずれ（(0, 0) は表に置かない）。
    pub fn set_offset(&mut self, animation_id: u32, xy: (i64, i64));
    pub fn offset(&self, animation_id: u32) -> (i64, i64);
    /// 一番手前へ描く順に重ねる、台本が足した絵。語が `base` の物は土台の置き換え。
    pub fn set_added(&mut self, added: &[PatternFrame]);
    pub fn added(&self) -> &[PatternFrame];
    /// ずれと足した絵を全部消す。
    pub fn clear_script(&mut self);
    /// ずれか足した絵が在るか。
    pub fn has_script(&self) -> bool;
}
```

- 中身は `Tables` の欄 2 つ（`offsets: BTreeMap<u32, (i64, i64)>`・`added: Vec<PatternFrame>`）。`Eq`・`Hash` は今の `#[derive]` のままなので、合成のメモの鍵（`cache.rs` の `position`）と、変化の有無の判定（`commit_pattern`）に自然に入る。`copy_from` と `is_empty` は手で書かれているので直す。値が同じ書き込みは表を写さない。
- 面を替えると `ScopeStates::apply` が `PatternState` ごと捨てるので、ずれと足した絵も消える。
- `compose_key_hash`（性能の記録の鍵）には、在るときだけ混ぜる。前の計測の値を変えないためである。

| 描く物 | ずれの足し方 |
|---|---|
| サーフェスを指すコマ・`always` の経過 0 | `push_direct` の `level.enter` に渡す座標へ `Level::shift(id)` を足す |
| 取り込んだ絵のコマと、その経過 0 | `import_op` に渡す位置へ足す |
| 着せ替えの手順（`Draw`・`Import`） | `push_bind_contribution` が、今たどっている着せ替えの番号のずれを足す |
| `insert` で差し込まれた着せ替え | 自分の番号のずれだけ（スタックの頭が替わるので、上の行でそうなる） |
| `base` のコマ | 足しても使われない（`replace_root` は段の位置だけを使う） |

`Level::shift(id)` は、一番上の段なら `pattern.offset(id)`、部品の段なら (0, 0) を返す。同じ番号の部品のアニメーションは動かない（要件 4.10）。足し算は今と同じ `saturating_add` を使う。

#### 足した絵

- `plan_stage.rs` に `push_added` を足す。一番上の段で、前面の塊（`push_bind_layer(…, Front)`）の直後に、`added` の順で `level.enter` を積む。`animation-sort` の並べ替えの後なので、`ascend` のシェルでも一番手前になる（要件 7.1）。
- 語が `base` の絵も同じ列に積む。`replace_root` は描く順の最も後ろの `base` を選ぶので、台本の指定が pattern定義の `base` のコマに勝つ。ほかの `base` は今の決まりで描かれない。`plan_base.rs` の選び方は変えない。
- 土台の面だけを求める `root_base` も同じ `push_added` を呼ぶ。呼ばないと、描いた土台と、名前の付いた当たり判定を引く土台がずれる。
- 出どころは、根のサーフェスを親に持つサーフェス（`PathStep::Surface { id, nth: 並びの位置 }`）とする。根のすぐ下にサーフェスが来る道筋はほかに無いので、種類を足さずに見分けられる。

**当たり判定**: クリックが窓に当たるかは、描いた絵の α で決まる（`presenter/hit.rs`）。ずらした絵と足した絵に付いて動く。名前の付いた当たり判定は element定義の子からだけ持ち込まれるので、着せ替えをずらしても名前の範囲は元の場所に残る。`add,base` は、pattern定義の `base` と同じに、替えた土台の当たり判定を使う。

**描けない場合**: 今の面そのものを `add,overlay` で重ねる指定は、合成の循環の打ち切りに当たって描かれない。pattern定義で自分の面を指した場合と同じである。足した面の中で自分で動く部品は、時計の表に入れない。部品の時計はサーフェスの番号ごとに 1 つなので、今の面に同じ部品が見えていれば一緒に動き、見えていなければ経過 0 の絵のまま動かない。どちらも §8 に書く。

### seriko の側

#### `anim_directive`

```rust
/// `\![anim,…]` の働く指令。`stop` は `clear` と同じ値に読む。
pub enum AnimDirective<'a> {
    Clear { id: &'a str },
    Pause { id: &'a str },
    Resume { id: &'a str },
    Offset { id: &'a str, x: i64, y: i64 },
    Add(AnimAdd<'a>),
}
pub enum AnimAdd<'a> {
    Overlay { surface: &'a str, method: ComposeMethod, x: i64, y: i64 },
    Base { surface: &'a str },
    Move { x: i64, y: i64 },
    Sequence { steps: Vec<AddStep<'a>>, always: bool },
}
pub struct AddStep<'a> { pub surface: &'a str, pub x: i64, pub y: i64, pub show: TimeSpan }

pub enum AnimRefusal {
    /// 第 1 引数が知らない語か、無い。
    UnknownWord,
    /// ID が無い・値が読めない・数が合わない。
    Unreadable,
    /// `add,text`。
    Unsupported,
}
pub struct AnimRead<'a> {
    pub directive: Result<AnimDirective<'a>, AnimRefusal>,
    /// 正典に無い余りの引数が在り、読まなかった。
    pub extra: bool,
}
pub fn read_anim<'a>(tokens: &[&'a str]) -> AnimRead<'a>;

/// 8 つの指令の引数の誤り（厳しい検査と `check_script` が使う・型は `areka_sakura::strict` の物）。
pub fn anim_arg_faults(name: &str, raw_args: &[&str]) -> ArgFaults;
```

| 第 1 引数 | 読み |
|---|---|
| `clear`・`stop`・`pause`・`resume` | 2 つ目が空でなければ ID。3 つ目からは余り |
| `offset` | 2 つ目が ID。3 つ目と 4 つ目は、無いか空なら 0、それ以外は前後の空白を落として `i64`。読めなければ `Unreadable`。5 つ目からは余り |
| `add,overlay` | 後ろの数が 1（ID）・3（ID,x,y）・4 の倍数（ID,x,y,表示時間の組）・4 の倍数の後ろに `runonce` か `always`。どれでもなければ `Unreadable` |
| `add,overlayfast`・`add,base` | 後ろの数がちょうど 1 |
| `add,move` | 後ろの数がちょうど 2 |
| `add,text` | `Unsupported` |
| `add` の後ろがほかの語か無い | `Unreadable` |
| ほか・無い | `UnknownWord` |

- `add` のサーフェスは半角の数字だけを受ける。`add` の座標は省けない。表示時間は `u32` のミリ秒で、負と小数は読めない。
- 余りの引数は読まずに働かせ、「一部を読まない」と知らせる。`\__w[animation,ID,余り]` も同じにする。`add` は形が決まっているので、余りも `Unreadable` になる（要件 7.14）。

#### 操作の相手

上流の `AnimationPicks` に、待ちの合計が 0 で再生の表に載らない `always` の番号（`table.rs` の `always_trigger` と `table_import.rs` が「非採録」にした物）を面ごとに控え、関数を 1 つ足す。

```rust
impl AnimationPicks {
    /// 台本の操作の相手。`pick` の相手に、絵は出ていて再生の時計だけが無い `always` を足した範囲から選ぶ。
    pub fn pick_target(&self, surface_id: u32, text: &str) -> AnimationPick;
}
```

`\i[ID]`・`\i[ID,wait]` は上流の `pick` のまま、ほかの 6 つと `\__w` は `pick_target` を使う。名前が重なったときの選び方と警告は `pick` と同じ本体を通す。`pause`・`resume`・`\__w` がこの相手を指したときは「再生していない」として扱い、警告しない（要件 3.8・5.3）。

#### `Playback::as_of`

```rust
pub(super) struct Playback {
    pub(super) started_at: TimePoint,
    pub(super) acts_through: Option<TimePoint>,
    pub(super) pace: Pace,
    /// 一時停止した時刻（動いていれば `None`）。
    pub(super) paused_at: Option<TimePoint>,
}
impl Playback {
    /// 時刻 `at` に見た再生。止めていれば、止めていた長さだけ全部の時刻を後ろへずらした、動いている写し。
    pub(super) fn as_of(&self, at: TimePoint) -> Playback;
}
```

- 止めていた長さは `at - paused_at`（負なら 0）。開始の時刻・当て終えた時刻・`Pace` の周の頭の 3 つに足す。止めた時刻の経過と、`at` に見た経過が同じになるので、今の式がそのまま止めたコマを返す。
- **再開は `*play = play.as_of(再開の時刻)`** の 1 行である。止めたコマの残りの待ちから続く（要件 3.2）。
- 当て終えた時刻も一緒にずらすのは、止める前に当てた働きのコマを、再開の後に 2 度当てないためである。

時計を読む所と、直し方:

| 所 | 直し方 |
|---|---|
| `looper_play.rs` の `advance_top_plays` | 取り出した再生を `as_of(at)` にしてから使う（`put_top_play`・`put_top_always` は変えない） |
| `looper_play.rs` の `advance_top_anchors` | 一時停止中は周の錨を進めない |
| `looper_exclusive.rs` の `holds`・`reopened_at` | `as_of(at)` を渡す。終わりの時刻も後ろへずれるので「まだ終わっていない」になる |
| `looper_calls.rs` の `each_playing` | 一時停止中を渡さない（働きのコマを当てない） |
| `looper_calls.rs` の `raise_acts_through` | 一時停止中の印を進めない |
| `looper_calls.rs` の `playing` | 元の時刻のまま返す（同じ時刻の 2 度目の開始の判定に使うため） |
| `top_clock` の呼び手（`looper`・`looper_refresh`・`looper_calls`・`looper_start`・`looper_trigger`・`looper_exclusive`・`looper_play`） | 渡す再生を `as_of(その時刻)` にする。部品の起点（`TopOrigin::clock`）もこれで求まる |
| `looper_start.rs` の `draw_top`・`looper_trigger.rs` の `fire_top_triggers`・`looper_hover.rs` の `renew_hovered` | 再生中かの判定に `as_of` を渡す。再生中と答えるので、始め直さず乱数も引かない |
| `looper_refresh.rs` の頭のコマ | 同上 |
| `looper_shared.rs` の `capture` | 同上。止めたコマの番号を次の面へ渡す |

部品の時計は触らないので、止めた絵の中の部品は動き続ける（要件 3.3）。止めている間に新しく見えた部品の起点は、止めたコマの中での経過の分だけ前の時刻になる。すでに見えている部品の時計は、止めても再開しても作り直さない。

#### 評価の中での操作

上流の型に種類を足す。

```rust
pub(crate) enum ScriptStart {
    None,
    Animation(u32),
    YenE,
    /// 相手の状態だけを答える（`\__w`）。
    Observe(u32),
    Control(u32, AnimControl),
    /// `add,move`。
    Move(i64, i64),
    /// 足した絵が変わった。
    Added,
    /// 同じ面を出し直した。
    Reshown,
}
pub(crate) enum AnimControl { Clear, Pause, Resume, Offset(i64, i64) }

/// 指した再生の、合図の時刻の状態。
pub(crate) enum PlayState {
    /// 再生していない（始められなかった `\i` を含む）。
    Stopped,
    Paused,
    /// 終わりが無い（`always` の引き金）。
    Endless,
    Until { started_at: TimePoint, end: TimePoint },
}

impl LoopRuntime {
    pub(crate) fn refresh_for(&mut self, scope: &ActorKey, slot: Slot, at: TimePoint,
        states: &mut ScopeStates, start: ScriptStart) -> (Option<DisplayCommand>, PlayState);
}
```

当てる所は、上流が `Animation` を当てる所と同じである。合図の時刻まで引き金と働きのコマを当てた直後で、残りの `always` を始める前になる。`refresh_for` を呼ぶ上流の 2 つの腕は、返す値の形に合わせる。

| 種類 | すること |
|---|---|
| `Animation(id)` | 上流のまま始める。その直後の再生の開始の時刻が合図の時刻なら `Until` か `Endless`、違えば `Stopped` |
| `Observe(id)` | 再生が在って終わりの時刻が合図より後なら `Until`、`always` の引き金なら `Endless`、一時停止中なら `Paused`、ほかは `Stopped` |
| `Clear` | 再生が在るか絵が残っていれば `TopPlays::stop` を通す。`always` は欄を「消えている」にして、止めた印を付ける。表に載らない `always` も同じにする。どれも無ければ何もしない |
| `Pause` | 再生中（待ちの間を含む）で止まっていなければ `paused_at` に合図の時刻を入れる |
| `Resume` | 止まっていれば `as_of` を書き戻す |
| `Offset(x, y)` | `pattern.set_offset(id, (x, y))`。再生していなくても入れる |
| `Move(x, y)` | `CallOutcome` のずれとして合図の時刻で足す。後の時刻の pattern定義の `move` が今の決まりで置き換える |
| `Added` | 何もしない（下の「足した絵の時計」が載せる） |
| `Reshown` | 一時停止を全部 `as_of` で戻し、`clear_script` を呼び、表に載らない `always` の「消えている」を外す |

- **`Clear` の細部**: 純 `bind` の再生は欄を空けるだけなので、有効なら手順の絵へ戻る（要件 2.6）。待ちの合計が 0 の `bind+always` は再生の表に無いので、「消えている」を外す所が要る。着せ替えを外したときに `ScopeStates::drop_residual_frames` が、コマのほか「消えている」の欄も空ける。次に着せたときに先頭の絵が戻る（要件 2.5）。コマを消した記録は、今までどおりコマが在ったときだけ残す。`random` などは次の抽選で始まる。`runonce` は 1 回の印が残るので始まらない。排他の相手は `reopened_at` が合図の時刻から始め直す（要件 2.7）。`move` のずれには触らない。
- **pattern定義の `stop`**: 先にテストを書く（「実装の順」の 1.3）。待ち 0 で絵を出す `always` を `stop` で止め、合成の計画に先頭の絵が残るかを見る。残れば `TopPlays::stop` が `always` の欄を「消えている」にするように直し、`Clear` だけに書いた同じ処理を外す。残らなければ `stop` に触らない。SSP で絵が出ないことは測ってある（`doc/compat-architecture.md` §8 の `stop` の節）。
- **遅れて届いた合図**: 合図の時刻より先に刻みが進んでいることがある（台本の刻みは 50 ミリ秒ごと、seriko は 16 ミリ秒ごと）。操作は合図の時刻で当て、絵は今の決まりどおり直前の刻みの時刻のものを出す。`pause` は合図の時刻のコマに戻って止まる。もう当てた働きのコマは取り消さない。合図の時刻と刻みの間に再生が終わっていた相手は、「再生していない」と扱う。`\__w` は待たずに進み、終わりとの差は刻みの間隔（50 ミリ秒）より小さい。`\i[ID,wait]` は始めた時に終わりの時刻を求めるので、この差は出ない。

**面を出したとき**: 番号が変われば、今の道が再生と `PatternState` を捨てる。隠れたときは再生だけがすぐに捨てられ、`PatternState` は次に面を出すときに捨てられる（隠れている間は描かない）。同じ番号のときは、`actor_shell_arm.rs` の `on_surface_shown` が今の `refresh` の代わりに `Reshown` を渡す。呼ぶ条件は、今の「止めた `always` の印が在った」に、「一時停止中の再生が在る」「台本の層が在る」を足す。どれも無いか、スコープが面を表示していなければ、今と同じに何もしない。

#### 待ちの控え

```rust
// looper_wait.rs
struct AnimWait { scope: ActorKey, animation: u32, started_at: TimePoint, end: TimePoint, release: ReleaseGuard }
#[derive(Default)]
pub(super) struct AnimWaits(Vec<AnimWait>);

impl LoopRuntime {
    /// `Until` の再生の終わりを待つ。
    pub(crate) fn wait_for_end(&mut self, scope: &ActorKey, animation: u32,
        (started_at, end): (TimePoint, TimePoint), release: ReleaseGuard);
    /// スコープの待ちの終わりの時刻を `at` までに縮める（面を離れたとき）。
    fn cut_waits(&mut self, scope: &ActorKey, at: TimePoint);
    /// 控えの全部を今の再生の表と突き合わせ、続いていない物を解く。
    pub(crate) fn settle_waits(&mut self);
}
```

`settle_waits` は、控えが空なら最初の 1 行で戻る。今の時刻は上流の `seen_through`（処理した刻みと作り直しの時刻の最大）を使う。

| 今の表 | 答え |
|---|---|
| 同じ開始の時刻の再生が在り、止まっておらず、終わりの時刻が今より後 | 待ち続ける |
| 同じ開始の時刻の再生が在り、終わりの時刻が今以前 | 終わりの時刻に解く |
| 同じ開始の時刻の再生が一時停止中 | 止めた時刻に解く |
| 再生が無い・開始の時刻が違う | `min(終わりの時刻, 控えの時刻)` に解く |

- 「控えの時刻」は、そのスコープの `CellHistory` に在る、開始の時刻が同じ前の時計の控えの時刻。無ければ今の時刻。自然な終わりの控えは気づいた刻みの時刻なので、終わりの時刻との小さい方を取れば、どちらの終わり方でも正しくなる。
- 面の切り替えと隠すは `CellHistory` に載らない。`on_surface_changed`（シェルの面）が `cut_waits` で合図の時刻を写すので、上の式がその時刻を返す（要件 6.4）。
- 解く時刻は `ReleaseGuard` が合図の発火時刻より前にしない。次の待つ指令は、解いた時刻より後の発火時刻を持つので、待ちを続けて書いても時刻は戻らない。
- 呼ぶ所は 2 つ。`handle_message` の終わり（受信箱の 1 件ごと）と、`spawn_seriko` の差し替えの枝の終わり。後者は `handle_message` を通らないためである。
- **`shared-index`**: 面が替わっても再生が次の面で続くときは、待ちも続ける。`SharedCarry` の控えに元の開始の時刻を足し、`place` が置いた後に、同じ元の時刻を持つ待ちの開始と終わりの時刻を新しい再生の物に替える。新しい再生に終わりが無ければ、面を替えた時刻に解く。

**1 回だけ必ず解けることの根拠**:

| 起きうること | 解く物 |
|---|---|
| 相手・面・ID が無い、始められない、終わりが無い、一時停止中 | 腕が札を持ったまま戻り、落ちて発火時刻で解ける |
| 上限を越えるスコープ | `SerikoGate` が札を作ってから落とす |
| 受け口の結線が無い起動 | `UnheldReleaseSink` |
| 受信箱が消えた・seriko が落ちた・積み残しごと捨てられた | メッセージか控えの札が落ちる |
| 自然な終わり・`clear`・`stop`・排他・着せ替えの無効化・始め直し・一時停止 | 次の `settle_waits` |
| 面の切り替え・隠す・シェルの差し替えと読み直し・スコープを忘れる | 再生が表から消え、同じ処理の `settle_waits` |
| 利用者の中断・次の台本・ゴーストの終了 | 台本の側が先に終わる。後の解きは、番号が合わないか受け箱が無いので捨てられる |
| 同じ区切りを 2 回解く | 札が使い切りなので起きない |
| 前の区切りの遅れた解きが次の区切りに当たる | 流れは札が解くまで次の合図へ進まないので、未使用の札は流れ 1 つに 1 枚しか無い。待ちを飛ばす機能が在るときは、札の無効化か区切りの番号で防ぐ（「隣の spec との分担」） |

#### 足した絵の時計

```rust
// looper_added.rs
/// スコープごとの、台本が足した絵（書いた順）。
#[derive(Default)]
pub(super) struct AddedLayers(HashMap<ActorKey, AddedFace>);
struct AddedFace { base: Option<u32>, runs: Vec<AddedRun> }
struct AddedRun { steps: Vec<(PatternFrame, TimeSpan)>, started_at: TimePoint, repeat: Repeat }
enum Repeat { Still, Once, Always }

impl AddedLayers {
    pub(super) fn push(&mut self, scope: &ActorKey, run: AddedRun);
    pub(super) fn set_base(&mut self, scope: &ActorKey, surface: u32);
    /// 時刻 `now` に見える絵を欄へ載せ、終えた並びを捨てる。
    pub(super) fn put(&mut self, scope: &ActorKey, pattern: &mut PatternState, now: TimePoint);
    /// 時間で替わる並びが在るか（刻みを回す条件）。
    pub(super) fn moves(&self, scope: &ActorKey) -> bool;
    pub(super) fn forget(&mut self, scope: &ActorKey);
}
```

- 1 つの `add,overlay` が `runs` の 1 件になる。時間の並びも並びの中の自分の位置を保つので、後から足した絵より手前に出ない（要件 7.10）。
- 並びの今の絵は、経過が累計の表示時間を初めて下回る組である。`Once` は累計を過ぎたら件ごと捨てる。`Always` は累計で割った余りで引く。累計が 0 の `Always` は、最後の組を `Still` にして `warn!` を残す（要件 7.9）。
- `put` は、刻みと作り直しの `commit_pattern` の直前に 1 回ずつ呼ぶ。シェルの面だけに当てる。
- 刻みの条件は 2 か所に足す。早い抜け（`looper.rs:557` の `still`）と、面ごとの読み飛ばし（進行の輪の頭）に「`moves` が真なら通す」を入れる。時間の無い絵だけなら、今の欄を写すだけで済むので刻みを回さない。
- `on_surface_shown`（面が替わったとき・同じ面・隠すときのどれでも呼ばれる）で `forget` を呼ぶ。`move` のずれは今の `Shifts::reset` が同じ所で戻す。
- 台本の終わりは見ない（要件 7.11）。

**共有の表**: 刻みが変わった絵を据える所で、`has_script` が真なら `PatternInterner` を通さず `unshared_copy` を使う。ずれの値や時間の並びが変わるたびに、シェルを替えるまで消えない控えが増えるのを防ぐ。

#### 指令の腕（`actor_anim`）

`dispatch_message` のキャリアの枝で、名前が `anim` か `ANIMATION_WAIT_TAG_CARRIER` の合図を渡す。`\i` は上流の `actor_script` の腕が、`wait` の形と札も受ける。

1. 引数を読む。使えなければ警告して戻る。
2. `states.surface_of(スコープ, Shell)` が無ければ `anim_no_surface` を警告して戻る。
3. 相手を選ぶ。`Missing` なら `animation_missing` を警告し、検査の口が在れば `AnimationAbsent` を知らせて戻る。`Shared` なら上流と同じ警告を残して続ける。
4. `add` は、指した番号を `\s` と同じ解決器で面の番号に直し、全部が今のシェルに在るかを `naming_surface_ids` で見る。1 つでも無ければ `anim_add_no_surface` を警告して戻る。在れば `AddedLayers` に足す。
5. `refresh_for` を呼び、出た指令を `emit_display` で出す。
6. 待つ指令は、返った `PlayState` が `Until` なら `wait_for_end` へ札を渡す。`Endless` と `Paused` は理由を添えて警告し、`Stopped` は警告せずに戻る。`\i[ID,wait]` の `Stopped` は、排他に止められたことを上流が記録している。

どの戻り方でも札は腕の中に在り、戻れば落ちて解ける。

### 記録と検査

#### 記録

| 場面 | 水準 | `event` | 欄 |
|---|---|---|---|
| 知らない第 1 引数 | `warn!` | `anim_unknown_word` | スコープ・引数の全部 |
| ID が無い・読めない値・数が合わない | `warn!` | `anim_refused` | スコープ・引数の全部 |
| `add,text` | `warn!` | `anim_unsupported` | 同上 |
| 余りの引数 | `warn!` | `anim_extra_ignored` | 同上 |
| 面を表示していない | `warn!` | `anim_no_surface` | スコープ・引数の全部 |
| 相手が無い・名前が重なる | `warn!` | 上流の `animation_missing`・`animation_name_shared` | スコープ・面・書かれた ID |
| 足す面が無い | `warn!` | `anim_add_no_surface` | スコープ・書かれた ID |
| 時間の合計が 0 の `always` | `warn!` | `anim_add_zero_lap` | スコープ・引数の全部 |
| 終わりの無い相手・一時停止中の相手を待った | `warn!` | `anim_wait_skipped` | スコープ・番号・`reason`（`endless`・`paused`） |
| 札を作れない | `warn!` | `anim_wait_unwired` | スコープ |
| 指令が相手を操作した | `debug!` | `anim_control` | スコープ・番号・時刻・指令 |
| 待ちが始まった・解けた | `debug!` | `anim_wait_began`・`anim_wait_released` | スコープ・番号・時刻・理由（`ended`・`stopped`・`restarted`・`paused`） |

#### 診断の対応

| 誤り | 判定する所 | 検出点 | 種類 |
|---|---|---|---|
| 知らない第 1 引数 | 受け手の表に行が無い | 今の `CommandUnhandled` | `unknown_command` |
| `\i[61,foo]` など | 読み手 | 今の `ReadUnknownTag` | `unknown_tag` |
| ID が無い（`\i[,wait]`・`\__w[animation]` を含む）・読めない値・数が合わない | `anim_arg_faults` | `ArgumentsRefused` | `unreadable_argument` |
| `add,text` | 同上 | `ArgumentsUnsupported` | `ignored` |
| 余りの引数 | 同上 | `ArgumentsPartlyIgnored` | `unreadable_argument` |
| 相手が無い | `target_missing`（`\i` は上流の `animation_missing`） | 上流の `AnimationAbsent` | `missing_animation` |
| 足すサーフェスが無い | `added_surface_missing`（中は今の `surface_missing`・最初の 1 つだけ知らせる） | `SurfaceUnresolved`（無い番号でも、いつもこれを使う） | `missing_surface` |

- 受け手の表に `("anim", Some("clear"|"stop"|"pause"|"resume"|"offset"|"add"))` の 6 行と `(ANIMATION_WAIT_TAG_CARRIER, Some("animation"))` の 1 行を、担当 `Seriko` で足す。`\i` の行は上流が足す。
- `add` のサーフェスには、`surface_missing` の答えが `SurfaceAbsent` でも `SurfaceUnresolved` を使う。文面は「今のシェルにそのサーフェスは無く、再生は面を変えない」で、足す絵が無いと読める。`SurfaceAbsent` の文面は `seriko-missing-surface-default` が「既定の面を出す」に替えるので、`add` には合わない。いつも同じ点を使えば、どちらが先に着地しても文面が正しいままになる。
- `Arguments*` の 3 つの点・文面・`ArgFaults`・`StrictJudges::command_args`・`command_points` は、`check-script-arg-checks` の設計が決めた名前と形を使う。

| 着地の順 | この spec がすること |
|---|---|
| `check-script-arg-checks` が先 | `strict_args.rs` の `command_faults` に腕を 1 つ足し、`anim_arg_faults` の答えをそのまま返す。引数を診る一覧のテストの定数に 7 行を足す |
| この spec が先 | 同じ名前で、使う分だけを `strict.rs` と `strict_judges.rs` に作る（検出点 3 つ・文面 2 つ・`ArgFaults`・`command_args`・`command_points`）。`cursor_args`・`ArgumentsDefaulted` とほかのタグの判定は作らない。同 spec が後から足す |

- **厳しい検査**: 引数の誤りは `compile_strict` が台本の解釈で控える。足すサーフェスは、`\s` と同じく `SerikoSink` の `judge` が事実で判定する。相手が無いことは、今の面を知る seriko の腕が `CueProbe` で知らせる。`emit_with` が口を添える範囲を、上流の `\i` から 8 つの指令へ広げる。同じ誤りが 2 件にならないように、腕は引数の誤りを知らせない。
- **`check_script`**: 上流が作る「スコープごとに台本で決まった面」の表を使う。面が決まっていて ID が在る指令だけ、相手を診る。足すサーフェスは、`\s` と同じくシェルの切り替えの後では診ない。`add` は面の表を変えない。

## Data Models

保存する物は無い。実行中に持つ値は次のとおり。

| 値 | 持ち主 | 生まれる時 | 消える時 |
|---|---|---|---|
| `ReleaseGuard` | `SerikoGate` → メッセージ → 腕 → `AnimWaits` | 待つ合図 1 つにつき 1 枚 | 解いた時 |
| `AnimWait` | `LoopRuntime` | `Until` の再生を待つ時 | 解いた時 |
| `Playback::paused_at` | 再生の表 | `pause` | `resume`・始め直し・面を出す・再生が消える |
| ずれ・足した絵（今の絵） | `PatternState` | `offset`・`add` | 面を出す・シェルの差し替え |
| `AddedFace` | `AddedLayers` | `add` | 同上・スコープを忘れる・`Once` の終わり |

不変条件: 流れ 1 つに未使用の札は高々 1 枚。`paused_at` が在る再生は、その時刻に「待ちの間」か「コマを出している」状態に在る。`AnimWait` の相手は、突き合わせの直後には必ず表に在って動いている。

## Error Handling

台本の誤りで再生を止めず、必ず次の命令へ進む。水準と文面は「記録と検査」の表のとおり。入力から来る値で panic しない（座標は飽和する足し算、時刻は表せなければ「終わりが無い」と扱う）。札の送りの失敗は、ゴーストの終了の途中でだけ起きるので記録しない。

## Testing Strategy

時刻は全部渡す値で書く（要件 9.1）。足場は `looper_test_support.rs`・`actor_test_support.rs`・`drive_test_support.rs`・`dola::time::testing` を使い、テストは対象のファイルの兄弟に置く。別のスレッドの seriko を使うテストは、時間でなく `ActorHandle::join` か届いた解きで待つ。どのテストも、この環境では動かしていない。

### Unit Tests

- `release_guard_tests.rs`: `release` で 1 回、使わずに落として 1 回、どちらも合計 1 回。発火時刻より前を渡すと発火時刻になる。受け箱が無くても panic しない。
- `anim_directive_tests.rs`: 「読み」の表の全行。`add` の 7 つの形と、数が 2・5・9 の並び、空の座標、負の表示時間、`runonce`・`always` の位置違い。
- `pattern_script_tests.rs`: ずれだけ・足した絵だけが違う 2 つが等しくない（メモの鍵）。`copy_from` が 2 つの欄を写し、自分の表を保つ。(0, 0) で元の値と等しくなる。
- `plan_script_tests.rs`: 「ずれの足し方」の表の全行。`ascend` と `descend` の両方で足した絵が一番後の命令になる。`background` の在る面・`base` のコマと `add,base` の勝ち負け・`root_base` と描いた土台の一致。同じ番号の部品が動かないこと。
- `looper_playback_tests.rs`: `as_of` の経過が止めた時刻の経過と同じ（固定の待ち・範囲の待ち・`always` の 2 周目）。止めた時刻より前を渡すと動かない。
- `timed.rs` の子のテスト: `holds_for_release` が真の命令と、`compile` が区切りを置く命令が一致すること（後ろを組まずに止める `\![play,next,…]`・`\![embed]` は、在れば除く）。`SerikoGate` が札を作る合図と、待つ指令（`animation_wait_target` が在る物）の区切りの直前の合図が一致すること。

### Integration Tests

- `looper_control_tests.rs`: 再生中・残った絵・着せ替え（有効と無効）・排他・`always`（待ち 0 と 100・合計 0）の `clear`。次の抽選で始まる。着せ替えの付け直しと当たり判定の乗り直しで `always` が始まる。合計 0 の `bind+always` は、`clear` → 外す → 着せるで絵が合成の計画に戻る。`always` の絵は合成の計画まで通して見る。ずれが終わりと始め直しの後も残り、同じ番号の `\s` で消える。
- `looper_pause_tests.rs`: 「時計を読む所」の表の行ごとに 1 つ。止めている間に、呼び出しのコマが当たらない・抽選の乱数が減らない・排他が続く・終わりと数えない・部品が動き続ける。再開の後に、同じ呼び出しのコマが 2 度当たらない・部品の時計が頭へ戻らない。刻みが先に進んだ後に届いた `pause`。
- `looper_wait_tests.rs`: 「1 回だけ必ず解けることの根拠」の表の行ごとに、送り口に届いた（流れ, 時刻）の列がちょうど 1 件であることを見る。呼び出しの `stop` では、刻みの時刻でなくコマの予定の時刻になる。面の切り替えと隠すでは、刻みが先に進んでいても合図の時刻になる。`shared-index` で続く場合と続かない場合。2 つの流れが同じ相手を待つ。
- `looper_added_tests.rs`: 重なりの順・`base` の置き換え・`move` と pattern定義の `move` の後勝ち・時間の並びの境目・`Once` の終わりで消える・累計 0・面を出して消える。足した絵を繰り返し替えても `interned_patterns` が増えない。
- `actor_anim_tests.rs`: 警告の表の行ごとの `event` と欄。`\s` のすぐ後の指令。検査の口に届く知らせ。
- `seriko_gate_tests.rs`: 待つ合図だけを送った複製が落ちたときに `TalkEnded` が 1 件届く。上限を越えるスコープ・数でないスコープ・流れごとの識別・複製・検査の口。包む関数が全部中へ届くこと。
- `anim_wait_tests.rs`: 本物の dispatcher と seriko をつなぎ、`\i[ID,wait]あ`・`\__w[animation,ID]あ`・2 つ続けた待ち・台本の最後の待ち・`\![parallel,1]\i[ID,wait]\s[…]\![parallel,0]あ` で、後ろの字の時刻と台本の終わりを見る。要件 6 の条件を 1 つずつ起こして、台本が最後まで進むことを見る。**ゴーストを 2 体組み、同じ `TalkId` で待たせて、片方の解きがもう片方に届かない**ことを見る。
- 結線の無い起動（受け口は本番の `ghost_boot_options` が返す物をそのまま使う）で、台本 `\i[1,wait]\![move,--X=1,--event=a]\e` が終わること。`\![move,--X=1,--event=a]\e` だけの台本は、直す前に終わらないこと（赤）を先に見る。終わるなら、`move` の側には穴が無かったと §8 と報告に書き、テストは残す。
- `check_script_judge_tests.rs`・`strict_judges_tests.rs`: `areka-tools.md` の新しい行の「出る」「出ない」。同じ台本で 2 つの答えが同じ集まりになること。

### 変えないことの確かめ（要件 8.8）

- 指令を含まない台本で、合図の列・区切りの数・seriko の指令・記録が前と同じになること。今のテストは「直すテスト」の表のほかは期待を直さない。刻みの確保が 0 であることは、今の `looper_alloc_tests.rs` が見る。

### 実機の確かめ（要件 9.4・Windows だけ）

1. emo2 の写しに `anim-control/surfaces.txt` を書き足し、`README.md` の台本で 8 つの指令を 1 つずつ流す。正典の記述例を含める。
2. 表示倍率 200% と `\![set,scaling,-100,100]` で `offset` の向きと量を見る。
3. 待っている間に、バルーンのダブルクリックでの中断・シェルの切り替え・ゴーストの切り替え・終了を行い、止まったままにならないことを見る。
4. ずらした絵と足した絵の上で、クリックが窓に当たることを見る。

## 測る事

どれも Windows の SSP でしか測れない。最初の大タスクで測る。`doc/compat-architecture.md` §8 と `doc/ssp-mcp/` を先に見たところ、答えが在るのは 2 つだけだった。待ち 0 の `always` を `stop` で止めると絵が出ないこと（§8 の呼び出しの節）と、最後の絵が残っていても最後のコマの時刻に終わること（同じく `exclusive` の M1）である。次の表は答えの無い物である。

| 測る事 | 仮の答え | 外れたら直す所 |
|---|---|---|
| 再生中の相手と、残った絵だけの相手への `clear` | どちらも絵が消える | `looper_control` の `Clear`（欄を空けず、その時のコマを残す） |
| `random` と `always` の `clear` の後 | `random` は次に始まる。`always` は止まったまま | 同上（印の付け方） |
| `pause` の後の同じ番号の `\s` | 続きから動く | `Reshown` の一時停止の行 |
| 一時停止中の `\i` と `\__w[animation,ID]` | 頭から始まる・待たない | `TopPlays::start`・`actor_anim` の 6 |
| `offset` を 2 回・再生前の `offset` | 置き換える・覚える | `Control(…, Offset)`（足す・再生中だけにする） |
| 表示倍率 200% での `offset` | 絵と同じ倍率 | `Level::shift` に渡す値を倍率で割って渡す。`PatternState` を倍率が変わるたびに作り直すことになるので、直す前に開発者へ示す |
| 外形の外へはみ出す `offset` | 切れる | §8 の記述だけ（この spec では広げない） |
| `always` への `\i[ID,wait]` | 待たずに進む | `actor_anim`・`actor_script` の `Endless` の扱い |
| `\__w[animation,名前]` | 名前で待つ | `actor_anim` の 3（番号だけにする） |
| 待っている間の同じ番号の `\s` | 待ち続ける | `settle_waits` に「面を出したら解く」を足す |
| 待っている間のクリック | 記録だけ（`talk-fast-forward` へ渡す） | — |
| `\![anim,add,…]` が SSP で働くか・手前の順・消える時 | 正典の対応は CROW だけなので働かない見込み | `push_added` の位置・`AddedLayers::forget` を呼ぶ所 |

測りの写しの作り方と許しの取り方は、上流が SSP の測りに使った物と同じにする。どれが外れても、札・控え・台本の層という骨組みは変わらない。要件の「決め」が変わるときは、開発者に示してから要件とこの設計を直す。測れなければ仮の答えのまま実装し、§8 に「測っていない」と書き、最後の報告で 1 つずつ挙げる。

## 文書と台帳

- **担当の登記**: 網羅台帳の 8 行の `owner` と `roadmap-draft.md` の `owner_count` は、文書だけのウェーブの約束 ⑴ により、今は書かない。実装を始めるときに、最初のタスクで登記する。
- **網羅台帳（8 行）**: 実装の後に `implemented` にし、備考を着地したときの動きに直す。`add,overlay` の行は、7 つの形の全部を受けることを書く。`add,text` の行は `absent` のままにする。
- **`doc/compat-architecture.md` §8**: 「台本から操るアニメーション」の節を足す。要件の決め 1〜20、測りの結果、設計の決め 7・8、外形の外の絵、名前の当たり判定が動かないこと、足した面の中の部品は今の面に同じ部品が見えているときだけ動くこと、SSP の `move` と倍率が違うのと同じ注意、合図と刻みの前後で出る差（最大 50 ミリ秒）、シェルの差し替えと読み直しでは待ちを最後に処理した時刻で解くこと（差はふつう 16 ミリ秒まで）、台本の `add,base` が再生中の pattern定義の `base` のコマに勝つこと、足すサーフェスを別名で指せないことを書く。`stop` を直したときは、呼び出しの節の `always` の行も直す。パラレルの節の「書ける物と読み捨てる物」の行から、`\i`・`\![anim,…]` が何も起こさないという記述を外す。
- **`doc/ssp-mcp/areka-tools.md`**: ⑶ の表に、指令の `missing_animation`・`missing_surface`・「何もしない」・「一部を読まない」・「未対応」の行を足す。文面の表と ⑺ の検出点の表は、この spec が先に入るときだけ足す。ただし検出点 `SurfaceUnresolved` の行には、着地の順に関わらず「`\![anim,add,…]` の足すサーフェスが無い（無い番号を含む）」を足す。種類の表が場合で分かれていれば、そこにも足す。⑷ の「引数を診ない `\!`」には載せない。⑺ の「記録の順」の例外に、seriko の腕が知らせる指令を足す。
- **`doc/parallel-script.md`**: 3 章の、`\i[ID]`・`\![anim,…]`・`\__w[…]` がまだ働かないと書いた所を、働く形に直す。
- 利用者向けのマニュアル（`book/src/`）に、さくらスクリプトの指令を 1 つずつ説明する章は無い。直さない。

## Performance & Scalability

- 指令を使わない間に増える仕事は、`\!` の合図 1 つにつき名前の比べ 1 回、受信箱の 1 件につき空の控えの確かめ 1 回、刻みの面ごとに真偽 1 つである。
- 一時停止中の再生と時間の並びが在る面は、刻みを回し続ける。絵が変わらない刻みは指令を出さない。
- 合成のメモは 3 件のままである。`offset` を続けて変えると、そのたびに計画を組み直す。

## 実装の順と見込み

タスクの分け方と番号の正本は `tasks.md` である。次の表と、本文の「1.1」「5.3」などのタスクの番号は設計を書いた時の見込みで、`tasks.md` とは合わない。`add` を含む。

| 大タスク | 葉 | 中身 |
|---|---|---|
| 1 着手と測り | 3 | 1.1 コードとのずれ・行数・隣の 2 本の着地・上流が足した行を引き直し、担当を登記し、指令を使わない台本の期待を固定する／1.2 SSP の測り／1.3 pattern定義の `stop` で先頭の絵が残るかを、直す前のテストで確かめる |
| 2 台本 | 2 | 2.1（要れば `compile.rs` を分けてから）運搬名と読み手の腕／2.2 区切り・`surface_follows`・パラレルの表 |
| 3 札と受け口 | 3 | 3.1 `ReleaseGuard`／3.2 `SerikoGate`・`WaitCue`・結線の差し替え／3.3 `UnheldReleaseSink` と結線の無い起動。先に、今の `--event=` つきの `\![move]` が結線の無い起動で台本を止めることを、直す前のテストで確かめる |
| 4 合成 | 3 | 4.1 `PatternState` の台本の層と 2 つの鍵／4.2 ずれを描く／4.3 足した絵と土台を描く |
| 5 seriko の再生 | 8 | 5.1 引数の読み手／5.2 操作の相手／5.3 `Playback` を移し、読む所を `as_of` に寄せる／5.4 評価の中の操作の口と `clear`（1.3 の答えで `stop` も。合計 0 の `bind+always` が着せ替えの付け直しで戻らないことを、`drop_residual_frames` を直す前のテストで確かめてから直す）／5.5 `pause`・`resume`・`offset` と面の出し直し／5.6 待ちの控えと突き合わせ／5.7 `shared-index` とシェルの差し替えでの待ち／5.8 足した絵の並びと時計 |
| 6 指令の腕 | 3 | 6.1 操作の 5 つと警告／6.2 待つ 2 つ／6.3 `add` の 7 つの形 |
| 7 道具 | 2 | 7.1 受け手の表と引数の誤りの検出／7.2 `check_script` と厳しい検査の相手・足す面・文書の表 |
| 8 確かめ | 4 | 8.1 検体の断片と正典の記述例／8.2 台本から後ろの字までの通し（パラレルを含む）／8.3 要件 6 の条件と 2 体の通し／8.4 Windows の実機 |
| 9 文書 | 2 | 9.1 §8・パラレルの節／9.2 網羅台帳の 8 行と報告 |

- 2・3・4・5.1・5.2 は互いに触るファイルが違うので並べられる。5.3 からは順に行う。5.3 は動きを変えず、`paused_at` がいつも `None` のまま今のテストが通ることを先に確かめる。
- 1.2 の答えが仮の答えと違ったときに直す所は、4.2・5.4〜5.6・6 に入る。測りを先に置くのはこのためである。

## 決めた問いと危うさ

設計の話し合いで、次の答えに決めた（2026-12-30 に確定）。1〜5 のどれも、下の「答え」のとおりに作る。

| # | 問い | 答え | 採らなかった案 |
|---|---|---|---|
| 1 | `clear`・`offset`・`\__w[animation,…]` の余りの引数 | 読まずに働かせ、警告と `unreadable_argument`（一部を読まない）を返す | タグの全体を使わない。黙って捨てる |
| 2 | `add,base` と、再生中の pattern定義の `base` のコマが両方在るとき | 台本の `add,base` が勝つ | 後から始まった方が勝つ |
| 3 | `add` で足した面の中の、自分で動く部品 | 足した面のためには時計を持たず、経過 0 の絵を出す（今の面に同じ部品が見えていれば一緒に動く） | 部品の時計に入れる（部品の経路に、台本が足した面からたどる道が要る） |
| 4 | `add` のサーフェスを別名で指せるか | 番号だけを受ける（合成シェルでは `\s` と同じに番号を読み替える） | `\s` と同じに別名も受ける |
| 5 | 結線の無い起動で、`--event=` つきの `\![move]` の区切りも解くか | 一緒に解く。`--event=` つきの `\![move]` で台本が止まることは、コードを読んだだけの見込みなので、直す前のテストで確かめてから塞ぐ | 待つ指令だけにし、`move` は起票する |

危うさと抑え方:

- **上流の実装が設計と違う形になる**: `ScriptStart`・`refresh_for`・`seen_through` に乗る。着手の前の `/kiro-validate-design` と 1.1 で引き直す。
- **時計を読む所の漏れ**: `Playback` の欄を直に読む所を 5.3 で `as_of` に寄せ、表の行ごとにテストを置く。
- **`offset` の倍率**: 測りが外れたときの直しが一番大きい。1.2 で最初に測る。
