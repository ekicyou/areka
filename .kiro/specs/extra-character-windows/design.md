# Design Document: extra-character-windows

## Overview

**Purpose**: 3 人目以降のキャラクター（スコープ 2 以降）の窓とバルーンの窓を作り、スコープ 0・1 の窓と同じに動かす。窓は、起動のときに descript の `char{n}.` の鍵から作り、加えて、台本が `\p[n]` で名指した時点でも作る。

**Users**: キャラクターが 3 人以上いるゴーストの利用者と、`\p[n]` を使うゴースト作者。

**Impact**: スコープの集まりを導く所を配置の crate の 1 つの関数にまとめ、起動・切り替え・入力・メニューがその答えを使う形に変える。実行系には、動いているゴーストへスコープを 1 つ足す口と 1 つ外す口を新しく作る（今は、窓の集まりを起動で 1 回だけ作り、ゴーストごと片付ける口しか無い）。scope 0・1 だけのゴーストの振る舞いは変えない。

### Goals

- スコープの集まり（どの番号に窓を作るか）を 1 つの関数で導き、起動・シェルとバルーンの切り替え・入力・メニューが同じ答えを使う（1.1〜1.8）。
- 名指しから窓ができるまでのあいだ、そのスコープ宛ての面の指令・位置の指令・文字を失わず、順も入れ替えない（2.8・6.4）。フレームを遅らせて合わせる形は取らず、「作成待ち」という状態と、スコープごとの預かりの列で解く。
- スコープごとの持ち物は、すべて番号で引く疎な表で持つ（1.7）。
- 上限を越えるスコープ宛ての合図は、seriko と文字の層へ届く前に落とす（6.9〜6.11）。
- `char{n}.popupmenu.visible` を SHIORI へ問い合わせる（4.4）。

### Non-Goals

- `\![set,sticky-window,…]`・`\![set,zorder,…]` の 3 人目以降の組み合わせの意味（重なり順の spec の領分。壊れないことだけを確かめる）。
- 1 つの舞台の窓へ 3 体以上のシェルを重ねること（`shell-multi-compose`）。
- プロパティ `currentghost.scope.count`（今の実装に無い。台帳の持ち主は `currentghost-property-tree`）。
- スコープ 0・1 の見せ方の変更（「最初の面の指令まで出さない」は今のまま）。
- スコープ 1 の窓を名指しで作ること（要件 6.1 は n≧2 に限る。相方の居ないゴーストの `\1` は今と同じ）。

## Boundary Commitments

### This Spec Owns

- スコープの集まりを導く関数と、上限の定数（`areka-placement` の `scope_set`）。
- 動いているゴーストへスコープを 1 つ足す口・1 つ外す口（配置の `scope_add`・実行系の `frame/scope_add`・`scope_build`）。
- 名指しの知らせの線（`ScopeCueSink` → `ScopeNamed`）、作成待ちの状態、スコープごとの預かりの列、順の約束（下の「順の約束」）。
- 上限を越えるスコープの合図を落とす包み（`ScopeGate`）と、その warn。
- 台本の名指しを運ぶ合図（`\p` の汎用キャリア）と、seriko の「名指しで既定の面を出す」腕。
- kanade の番号つきの資源名（`ResourceId`・`EventId::NumberedResource`）。
- `debug_assert!(scope <= 1)` の 2 か所の撤去と、3 人目以降を前提にしたテストへの改め。
- 説明書の 1 行・網羅台帳の 3 行・`doc/COMPAT_ARCHITECTURE.md` §8 の【上書き】の行。

### Out of Boundary

- 重なり順の台帳・窓の組の帳簿の意味（`zorder-chain-residue`・`zorder-property`）。本 spec は、スコープを外した後に帳簿へ番号が残っても panic しないことだけを確かめる。
- emo-present・emo-text の中身の作り替え。ただし**公開の口を 3 つ足す**（下の「emo-present・emo-text に足す口」。brief は「変えない見込み」と書いたが、1 スコープだけを外す口と、作成待ちを伝える口が今は無い）。
- `check_script` の診断の種類・strict の検出点（足さない）。
- wintf の窓づくりの仕組み。

### Allowed Dependencies

- 依存の向きは今のまま: `areka-placement` ← `areka-runtime` ← `areka-input` ← `areka-session` ← `areka`。上の層へ向かう呼び出しは `SessionHooks` を通す。
- `areka-runtime` は `areka-placement`・`areka-seriko`・`areka-sakura`・emo の 4 段・`areka-kanade` を引く（今と同じ）。`areka-seriko` は `areka-placement` を引かない（既定の面の候補はデータで受ける）。
- 新しい外部クレートは足さない。`[patch]`・フォークは使わない。

### Revalidation Triggers

- `declared_scopes` の規則（どの鍵がスコープを立てるか）・`MAX_WINDOW_SCOPE` の値が変わる。
- `ScopeWindows` の欄（`origin`）・`GhostWindows` へスコープを足す口と外す口の形が変わる。
- 受け口の登録順（`ScopeCueSink` が先頭）・`\p` のキャリアの形が変わる。
- `KanadeMsg::ResourceQuery` の id の型・`EventId` の腕が変わる。
- seriko の `SerikoReplace` の欄（残すスコープ）・`SerikoMsg::ScopeAdded` の形が変わる。
- `zorder-property`・`shell-multi-compose` は、スコープの足し外しの口（`ensure_scope`・`remove_scope`）に乗るので、ここが変われば見直す。

## Architecture

### Existing Architecture Analysis

- 配置・資産・バルーンの流用の連鎖・記憶の鍵・表示対象の採番・入力の Reference は、どれもスコープの番号で汎用に書いてある。止めているのは入口の 2 か所（`derive_scopes` の固定 `[0, 1]`・`detect_scopes` の絞り）と `debug_assert!` の 2 か所、kanade の `&'static str` の資源名。
- スコープごとの持ち物は既に疎な表（`GhostWindows` の `BTreeMap<usize, ScopeWindows>`・`PlacementConfig.scopes`・`balloon_models` の `HashMap<u32, _>` ほか）。密な配列は見つからなかった。番号の連なりを前提にしているのは 1 か所だけ（`follow/work_area_clamp.rs` の `keep_restored_groups` の `prev.scope + 1 == cur.scope`）。
- 装着の相（`run_attach_phase`）は席ごとに 1 回で、装着の前はチャネルが指令を預かる。装着の後にスコープを足す口は無い。
- シェルの切り替えは、今ある窓の表示対象を新しい資産へ置き換えるだけで、窓を足しも外しもしない。
- emo-present は表示対象を 1 つ外す関数（`detach_target`）を持つが公開していない。emo-text は actor を 1 つ忘れる口を持たない。
- 鎖の確定と詰め直しの走査（`collect_chain_states`）は、窓のあるスコープが 1 つでも未表示なら丸ごと見送る。

### Architecture Pattern & Boundary Map

採る形: **スコープの足し外しを 1 組の口にまとめる**。起動は今の一括の装着のまま（スコープの集まりだけ本物を渡す）。起動の後の増減（名指し・シェルの切り替えの差分・バルーンの切り替えの後始末）は、すべて `ensure_scope`（足す）と `remove_scope`（外す）を通る。1 スコープぶんの装着は起動の装着と同じ関数（`attach_scope`）を使う。

```mermaid
graph TB
    subgraph TalkThread
        Compile[sakura compile]
        ScopeSink[ScopeCueSink]
        Gate[ScopeGate]
    end
    subgraph SerikoThread
        Seriko[seriko]
        Bridge[PresentBridge]
    end
    subgraph Worker
        Build[scope build]
    end
    subgraph UiThread
        ScopePhase[scope phase]
        Drain[present drain]
        MoveDrain[move drain]
        Attach[attach scope]
        Place[placement scope add]
        Presenter[EmoPresenter]
        TextLayer[TextLayerRuntime]
    end
    Compile --> ScopeSink
    Compile --> Gate
    Gate --> Seriko
    Gate --> TextLayer
    Seriko --> Bridge
    Bridge --> Drain
    ScopeSink --> ScopePhase
    ScopePhase --> Build
    Build --> ScopePhase
    ScopePhase --> Place
    Place --> Attach
    Attach --> Presenter
    Drain --> ScopePhase
    Drain --> Presenter
    MoveDrain --> ScopePhase
```

**Architecture Integration**:
- 保つ型: 受け口は自己選別と送り出しだけ（`*_cue.rs` の同型）・重い仕事は背景のスレッド（`switch_assets.rs` と同じ形）・窓の正本は席の entity の `GhostWindows`・上の層へは `SessionHooks`。
- 新しい部品と理由: `scope_set`（導きを 1 か所に）・`ScopeCueSink`（名指しの時点は台本のスレッドが知っている＝プッシュ）・`ScopeGate`（上限越えを源で落とす）・`scope_build`（復号を UI スレッドの外へ）・`frame/scope_add`（作成待ちと預かり）・`ResourceId`（番号つきの資源名を型で運ぶ）。

### 順の約束（名指しから窓までを 0 フレームで解く形）

遅らせて合わせるのではなく、次の 4 つで順を決める。

- **O1 名指しが先に届く**: `ScopeCueSink` は受け口の並びの先頭に登録する。台本の `\p[n]`（n≧2）は合図 `\p`（キャリア）になり、その名指しに続くどの合図よりも前に配られる。配送は登録順なので、`ScopeNamed { scope: n }` は、seriko と文字の層と位置の受け口がその名指しより後の合図を受け取る前に、UI の線へ入っている。
- **O2 取り出しは「自分の線が先・名指しの線が後」**: 表示の指令の取り出しと位置の指令の取り出しは、自分の線から集めた**後**に名指しの線を取り出し（`sync_named_scopes`）、それから 1 件ずつ捌く。集めた指令の名指しは必ず先に送られているので、捌く時点で作成待ちが分かっている。文字を描く相（`run_text_phase`）も、描く前に同じ取り出しを呼ぶ。
- **O3 作成待ちのスコープ宛ては預かる**: 作成待ちのスコープ宛ての表示の指令は、スコープごとの列に届いた順で預かる（同じ表示対象へ続く `ShowSurface` は最後の 1 件に畳む＝今の取り出しと同じ決まり）。位置の指令は今の預かりの列（`move_held`）に残す。資産ができた巡の名指しの相が、窓を作り、装着し、預かった指令を順に当て、その後で同じ巡の取り出しが新しい指令を当てる。
- **O4 文字は文字の層が持つ**: 文字の層は、装着先の無い actor の文字を今も溜めて、装着されたら描く。作成待ちを登録するときに `expect_actor` を呼び、待ちのあいだの「未解決」の記録を warn にしない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 配置 | `areka-placement`（今の版） | スコープの集まり・1 スコープの配置と窓 | 新しいファイル 2 つ |
| 実行系 | `areka-runtime` | 名指しの線・作成待ち・背景の組み立て | `std::thread`＋`std::sync::mpsc`（今と同じ） |
| 台本 | `areka-sakura`・`areka-seriko` | `\p` のキャリア・名指しの既定の面 | dola の `CueCommand::Custom` をそのまま使う |
| 運行 | `areka-kanade` | 番号つきの資源名 | 新しい依存なし |
| 描画 | emo-present・emo-text | 公開の口を 3 つ足す | 描画は GPU（D2D）のまま |

## File Structure Plan

行数は今の値。⚠ は同じウェーブの `multi-ghost-closing` が触る・触りうるファイル。

### Directory Structure（新しいファイル）

```
crates/areka-placement/src/
├── scope_set.rs                 # スコープの集まりの導き・上限の定数・char{n}. の番号の読み
├── scope_set_tests.rs
├── scope_add.rs                 # 1 スコープの配置・窓の追加と片付け（World の側）
└── scope_add_tests.rs
crates/areka-runtime/src/
├── scope_cue.rs                 # ScopeCueSink（名指しの送り出し）と ScopeGate（上限越えを落とす包み）
├── scope_cue_tests.rs
├── scope_build.rs               # 1 スコープぶんの資産と採寸を背景のスレッドで作る
├── scope_build_tests.rs
├── frame/scope_add.rs           # 作成待ちの表・預かり・名指しの相・切り替えの差分
├── frame/scope_add_tests.rs
└── frame/scope_add_hold_tests.rs  # 順の約束（O1〜O3）の檻
crates/areka-seriko/src/
├── actor_scope.rs               # `\p` のキャリアの腕・ScopeAdded の腕（actor_bind.rs と同じ分け方）
└── actor_scope_tests.rs
crates/areka-kanade/src/schedule/
├── resource_id.rs               # ResourceId（固定の名前と番号つきの名前）
└── resource_id_tests.rs
crates/areka-emo-text/src/
├── actor_forget.rs              # forget_actor・expect_actor
└── actor_forget_tests.rs
crates/areka/src/runtime_tests/
└── spine_many_scope_tests.rs    # 3〜4 人の構成の起動・入力・メニュー
crates/areka/src/mcp/
└── named_scope_gpu_tests.rs     # 名指しで窓ができる通し（本番の起動と受け口の並びを回す GpuRig で）
```

### Modified Files

**areka-placement**
- `config.rs`（711）— `detect_scopes` を消し `scope_set::declared_scopes` を呼ぶ。`mod tests` の `char_n_prefix_does_not_add_scope_n` を改める。
- `descript_window_keys.rs`（261）— `numbered_scope` を `scope_set::char_key_scope` へ寄せる。`DefaultSurfaces` に、書かれたスコープの候補の並びを返す口を足す（seriko へ渡す `NamingDefaults` の元）。
- `source.rs`（300）— `char_name_scope_of` を同じ関数へ寄せる。
- `spawn.rs`（795）— 1 スコープぶんの窓づくりを関数へ出す。`ScopeWindows` に `origin`。`GhostWindows` に 1 スコープを足す口。
- `resolver.rs`（549）— `resolve_placement_from`（連なりの出発点を受ける形）。`resolve_placement` はそれを呼ぶだけにする。
- `measure.rs`（505）— 組んだ面の表から 1 スコープを測る公開の関数。スコープ 2 以降の採寸の失敗はそのスコープを外して続ける。
- `lib.rs`（602）— 準備の結果にスコープの集まりを載せる。採寸で外したスコープを集まりから外す。
- `follow/work_area_clamp.rs`（528）— `keep_restored_groups` の「番号の続く窓」を「直前に窓のあるスコープ」へ改める。
- `reset_pos.rs`（146）・`reseed.rs`（474）— 足したスコープの `windowposition` を標準の位置の材料へ足す口を使う（読むだけの所は変えない）。
- `test_support.rs`（625）・`spawn_test_support.rs`（96）— N スコープの配置と題の支え。
- テスト: `placement_char_clamp_tests.rs`（46）・`config_limit_tests.rs`（64）・`reseed_tests.rs`（600）を改める。

**areka-runtime**
- `lib.rs`（702）— `derive_scopes` を消す。`wire_runtime` がスコープの集まりを引数で受ける。名指しの線を作り `CueSinkSources` へ載せる。seriko へ名指しの既定の面の候補を渡す。
- `assets.rs`（613）— `ShellAssets`／`BootAssets` にシェルの面の表の元（`ShellWorldSource`）を残す。スコープ 2 以降の資産づくりの失敗はそのスコープを外して続ける。
- `switch_assets.rs`（276）— 依頼にスコープの列を足す。シェルは新しい descript からスコープの集まりを導く。背景のスレッドの起こし方を結果の型で総称にし、送った後に呼ぶ閉包を受ける形にする（146〜165 行のあたり・次のウェーブの `background-result-tick-wake` と同じ場所。切り替えの側は何も渡さない＝向こうの持ち分を先取りしない）。
- `skin_switch.rs`（154）— `SwapFinish` に新しいスコープの集まりとシェルの面の表の元。
- `target_map.rs`（193）— `MAX_SCOPE` を `areka_placement::scope_set::MAX_WINDOW_SCOPE` に替える。
- `frame.rs`（484）— 名指しの相を装着の相の直後に呼ぶ。
- `frame/attach.rs`（497）— ループの中身を `attach_scope` へ出し、起動の装着と名指しの相の両方が呼ぶ。
- `frame/drain_resnap.rs`（782）— 取り出しの適用を `scope_add::route` に通す。位置の取り出しの前に名指しの線を取り出す。`collect_chain_states` は、1 度も表示していないスコープ 2 以降の窓を待たない。初めての表示の詰め直しを足す（782 行なので、足す分は兄弟のファイルへ）。
- `frame/move_hold.rs`（439）— 作成待ちのスコープに関わる位置の指令を預かる。
- `frame/wiring.rs`（373）— `RuntimeWiring` に `scope_adds`。`attached()` は「装着の相が済み、作成待ちも無い」を返す。
- `frame/switch.rs`（824）— 荷物は今ある窓のスコープだけ。後始末の最後に差分（外す・足す・作成待ちのやり直し）を呼ぶ。
- `frame/scale_text.rs`（336）— 文字を描く相（`run_text_phase`）の頭で名指しの線を取り出す。
- `session_hooks.rs`（76）— `scope_windows_changed`。
- `consumer_ledger.rs`（403）・`consumer_ledger_test_support.rs`（161）— `\p` のキャリアの行（担当 seriko）。
- テスト: `frame_attach_tests.rs`（764）・`switch_assets_tests.rs`（362）・`frame_test_support.rs`（953・足す支えは新しい兄弟のファイルへ）。

**areka-seriko**
- `actor.rs`（925）— `SerikoMsg::ScopeAdded`・`SerikoReplace` の欄「残すスコープ」・`SerikoSink::send_scope_added`。腕の中身は `actor_scope.rs`。
- `state.rs`（768）— スコープの状態を忘れる口・「面の指令をまだ受けていないスコープ」の判定。
- `looper.rs`（983）— `SerikoLoopConfig` に欄 1 つ（名指しの既定の面の候補）。**足すのはこの欄だけ**（1,000 行の手前）。`actor.rs`（925）と合わせて、タスクの終わりに行数を確かめる。
- `looper_stage.rs`（133）— バルーンのアニメ表を 1 スコープぶん足す・残すスコープ以外を落とす。
- `lib.rs`（80）— 公開の名前。

**areka-sakura**
- `compile.rs`（588）— `Instruction::SpeakerScope { n }` で n≧2 のとき `\p` のキャリアを出す。
- `contract.rs`（76）— `SCOPE_TAG_CARRIER`。

**areka-kanade**（⚠ 重なりは下の表）
- `msg.rs`（623）⚠ — `KanadeMsg::ResourceQuery` の id の型（251〜259 行）・`EventId::NumberedResource`（359〜395 行）。
- `actor.rs`（885）— `EventId` の網羅の 2 か所（515〜521 行の名札・711〜726 行の送り出しの関門）。
- `request_origin.rs`（121）— `of_event` の腕 1 つ。
- `schedule/resources.rs`（294）— `resource_get`・`outcome_of` が `ResourceId` を受ける。テストの「問い合わせない名前」から `char2.popupmenu.visible` を外す。
- `actor_resources.rs`（90）— 許可の判定を `ResourceId` で行う。
- `lib.rs`（110）⚠ — `ResourceId` の公開（1 行）。
- テスト: `actor_talk_gap_tests.rs`・`tests/kanade/{resource_query_test,external_status_test}.rs` — `ids` を組む・照合する所を `ResourceId` へ。

**areka-input**
- `lib.rs`（588）— `char_scope` の `debug_assert!` を外し `window_scope` で引く（383〜392 行。同じファイルの `send_close_request` には触らない）。
- `char_clamp_tests.rs`（46）を改める。

**areka-session**
- `ghost_session.rs`（695） — `StartupDescriptValues.scopes`・窓の受け手を付ける手続きを関数へ出す・`wire_runtime` の呼び出し。
- `runtime_boot.rs`（213） — `ScopeCueSink` を先頭に登録し、seriko と文字の受け口を `ScopeGate` で包む。
- `hooks.rs`（121） — `scope_windows_changed` の中身。
- `shell_balloon_switch.rs`（431） — 資産づくりの依頼へ今の窓のスコープの列を渡す。

**areka（本体）**
- `menu/captions.rs`（352）⚠ — `visible_resource_for` が `ResourceId` を返す。`UNQUERIED_POPUPMENU_RESOURCES` から `char*.popupmenu.visible` を外す。`menu/captions_tests.rs`（588）⚠。
- `update/worker.rs` — 照会の `ids`（196 行のあたり）を `ResourceId` で組む。
- テスト: `mcp/get_expression_table_tests.rs`・`menu/trigger_flow_tests.rs`・`update/{desk_resolve_tests,desk_tests,worker_panic_tests,worker_tests}.rs` — `ids` を組む・照合する所を `ResourceId` へ（欄を `..` で受けるだけの所は変えない）。
- `menu/trigger.rs`（597）— 照会の id の型。`menu/trigger_wired_tests.rs`（238）を改める（`CloseReason::User { scope }` は照合の型としてだけ使っている）。
- `runtime_tests/spine.rs`（612）— N スコープで起こせる形。`runtime_tests/spine_third_scope_talk_tests.rs`（284）を改める。
- `tick_gate_config_producers_tests.rs`（327）— `AREKA_PRODUCERS` に `areka-runtime/scope_cue.rs` と `areka-runtime/scope_build.rs`。
- `main.rs`・`menu/mod.rs`・`install/order_seat.rs` には**触らない**。

**emo-present・emo-text**
- `areka-emo-present/src/presenter/replace.rs`（132）— `detach_target` を公開にする（中身は変えない）。
- `areka-emo-text/src/actor.rs` — `actor_forget.rs` の宣言だけ。

**文書**
- `dist/README.txt`（396 行目を外す）・`doc/ukadoc-coverage/ledger/shiori.toml`（12487 行〜）・`assets.toml`（2692 行〜）・`sakura-script.toml`（5378 行〜）・`doc/ukadoc-coverage/roadmap-draft.md`（`[[spec]]` に本 spec の行と `owner_count`）・`doc/COMPAT_ARCHITECTURE.md`（420 行目）。台帳は、要件 8 が名指す 3 行に加えて、注記が「`charN.` の番号はキャラクタの人数に効かない」「3 人目以降の窓は作らない」と書く行（`assets.toml` に約 20 行）を全部、実装の後の実態に書き直す（状態と持ち主を替えるのは、本 spec が働きを通した行だけ）。

### 同じウェーブの `multi-ghost-closing` との重なり

2026-12-05 に向こうのセッションと突き合わせた（どちらも設計の下書きの段）。当たるのは別の項目だけで、「どちらも足すだけ・後から着地する側が main を取り込んで合わせる」で合意した。

| ファイル | 本 spec の触る所 | 向こうの触る所 | 扱い |
|---|---|---|---|
| `areka-kanade/src/msg.rs` | `KanadeMsg::ResourceQuery` の `ids` と返信の型（251〜259）・`EventId` の腕 1 つと `as_str`（359〜395） | `CloseReason` に腕 2 つ・`as_ref_str` に 2 腕・新しい関数 2 つ | 別の型。後から着地する側が取り込む |
| `areka-kanade/src/lib.rs` | `ResourceId` の公開の 1 行 | 公開の名前（別の行） | 同上 |
| `areka/src/menu/captions.rs`・`captions_tests.rs` | `visible_resource_for`・`query_ids`・`UNQUERIED_POPUPMENU_RESOURCES` | `FRAME_CAPTIONS` の末尾に 1 行 `(None, Frame::CloseAll, "すべて終了")` と、`captions_tests.rs` の表の長さの期待（13 へ）＝向こうの設計で確定 | 別の項目。同上 |
| `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/shiori.toml` | §8 の【上書き】の行・`char*.popupmenu.visible` の行 | 別の行 | ウェーブの決まりで許された重なり（別々の行） |

- 向こうは `areka-kanade/src/actor.rs`・`areka-session` の `hooks.rs`・`ghost_session.rs`・`runtime_boot.rs`・`shell_balloon_switch.rs` に触らない（向こうの答え・設計で確定）。向こうが areka-session で新しく触るのは `ghost_session_handle.rs` で、本 spec は触らない。
- `KanadeMsg::ResourceQuery` を名前で使う向こうの持ち場のファイル（本体の `menu/mod.rs`〔コメントだけ〕・`menu/mod_wiring_tests.rs`・`menu/seat_pair_tests.rs`〔欄を `..` で受ける〕・`areka-session` の `ghost_session_runtime_tests.rs`〔`ids: vec![]`〕）は、欄の型を替えても書き直しが要らない。
- 向こうが触らないと約束したファイル（areka-input の `lib.rs`・areka-runtime・`menu/trigger_wired_tests.rs`・`runtime_tests/spine_third_scope_talk_tests.rs`・areka-input の `seat_route_tests.rs`）は、本 spec だけが触る。`CloseReason::User { scope }` の照合の形はどちらも変えない。

## System Flows

### 名指しで窓を作る

```mermaid
sequenceDiagram
    participant Talk as talk thread
    participant Seriko as seriko
    participant Ui as UI scope phase
    participant Worker as worker
    participant Drain as UI drain
    Talk->>Ui: ScopeNamed 5
    Talk->>Seriko: cue p carrier
    Seriko->>Drain: Show scope5 default
    Talk->>Seriko: cue surface 3
    Seriko->>Drain: Show scope5 surface3
    Ui->>Worker: build scope5
    Note over Ui: scope5 is pending
    Drain->>Ui: hold commands of scope5
    Worker-->>Ui: built
    Ui->>Ui: place and spawn windows
    Ui->>Ui: attach scope5
    Ui->>Ui: replay held commands
    Drain->>Ui: apply newer commands
```

- 作成待ちのあいだ、スコープ 5 宛ての指令は預かりの列に入る。ほかのスコープの指令は待たせない。
- 資産ができた巡では、窓づくり・装着・預かりの出し直し・その巡の新しい指令の適用が、同じ `Update` の中で順に済む。窓の entity は名指しの相の中で直に作る（起動の装着も、窓を作った同じ巡の `Update` で走る＝HWND を待たない）。
- 背景のスレッドは結果を送った後に起床の旗（`tick_wake::PRESENT`）を立てる。

### スコープの状態

```mermaid
stateDiagram-v2
    [*] --> Absent
    Absent --> Pending: ensure_scope
    Pending --> Attached: built and attached
    Pending --> Failed: build or attach failed
    Failed --> Pending: named again
    Attached --> Absent: remove_scope
    Pending --> Absent: skin switch cancels
```

- `Failed` のスコープ宛ての指令は debug で読み捨てる。次の名指し（`ScopeNamed` は台本ごと・切り替えの確定ごとにスコープごとに 1 件。確定で世代が進むと、走っている台本も名指しし直す）で作り直しを試みる。
- `Attached` から `Absent` へ戻るのは、シェルとバルーンの切り替えの後始末だけ（ゴーストの切り替え・降ろす・終了は席ごと片付く）。

### シェルの切り替えの差分

```mermaid
flowchart TB
    Req[request with attached scopes] --> Work[worker reads new descript]
    Work --> Declared[declared set D]
    Declared --> BuildKeep[build worlds for D and attached]
    BuildKeep --> Commit[commit at talk gap]
    Commit --> Replace[ReplaceTarget for built scopes]
    Replace --> Finish[finish shell]
    Finish --> Remove[remove attached scopes not built]
    Remove --> Add[ensure scopes of D without window]
    Commit --> Cancel[cancel pending scopes]
    Add --> Renamed[ensure scopes named after commit]
```

- 荷物（`SwapPayload`）に載せるのは、依頼の時点で窓があり、かつ新しい集まり D に入るスコープだけ。
- 後始末で外すのは、今の窓のうち荷物に無かったもの（D に無い窓＝名指しで作った窓を含む。依頼の後に名指しで増えた窓も含む）。位置の記憶は消さない。
- D にあって窓の無いスコープは `ensure_scope` で足す（面の表は新しいシェルの読み込みから組み直す＝絵の復号はし直さない）。
- 確定（台本の切れ目）の時点の作成待ちは取り消す: 受信端を捨て、預かった指令を捨て（件数を debug に残す）、文字の層に `forget_actor` を呼ぶ。預かりは終わった台本の、古いシェルの面の指令だからである（要件 6.8: 名指しの窓は次の名指しで作る）。
- 確定から後始末までのあいだに、窓の無いスコープ 2 以降へ宛てた表示の指令は `route` が預かり、後始末でそのスコープが作成待ちに入ればその預かりへ移す（足さなかったスコープ宛ては debug で読み捨てる）。
- 確定から後始末までのあいだに届いた名指しは、線に預けたまま取り出さず、後始末の最後（材料を入れ替えた後）に取り出して `ensure_scope` する。後始末が外した窓のスコープもここで作り直され、その台本の残りの指令は作成待ちが預かる。外して作り直したスコープは、seriko に今の面の出し直しを頼む（差し替えの後の出し直しと同じ道）。
- 差分はスコープ 1 にも同じ規則で当てる。D のスコープ 1 は起動と同じ条件（ゴーストの `kero.name`、またはシェルの `kero.` で始まる鍵）で決まるので、`kero.name` を持つゴーストでは何も変わらない。シェルの鍵だけで相方が立つゴーストは、鍵の無いシェルへ切り替えると相方の窓が外れ、鍵のあるシェルへ切り替えると足される（起動と同じ答え）。スコープ 0 は常に D に入り、外れない。
- バルーンの切り替えも同じ形: 依頼にスコープの列を載せ、後始末で「荷物に無い今の窓」を外す（バルーンの切り替えでは descript の集まりは変わらないので、外れるのは依頼の後に名指しで増えた窓だけ）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 0 は常に・1 は今の条件 | ScopeSet | `declared_scopes` | — |
| 1.2 | `char{n}.` の鍵の和・間を埋めない | ScopeSet | `declared_scopes`・`char_key_scope` | — |
| 1.3 | `char0.`・`char1.` は別名 | ScopeSet | `char_key_scope`（n≧2 だけ返す） | — |
| 1.4 | どこも同じ集まり | ScopeSet・RuntimeWire・SkinDelta | `StartupDescriptValues.scopes`・`wire_runtime(scopes)`・`SwitchBuildRequest` | シェルの切り替えの差分 |
| 1.5 | 上限越えは作らず warn | ScopeSet・ScopeGate・InputScope | `MAX_WINDOW_SCOPE`・`window_scope` | — |
| 1.6 | 0・1 だけなら今と同じ（切り替えでスコープ 1 の条件が変わるときだけ足し外し） | 全体・SkinDelta | `\p` のキャリアと名指しの作成は n≧2 だけ・切り替えの差分は宣言された集まり全体 | シェルの切り替えの差分 |
| 1.7 | 疎な表 | ScopeAdds・ScopeSet | `BTreeMap<u32, PendingScope>` ほか | — |
| 1.8 | 「1 つ前」＝直前に窓のあるスコープ | PlacementScopeAdd・既存の `ChainRule::prev` | `resolve_placement_from`・`keep_restored_groups` | — |
| 2.1 | 見せ方 | SerikoScope | `\p` のキャリア・`NamingDefaults` | 名指しで窓を作る |
| 2.2 | `\p[n]\s[ID]` が効く・ERROR なし | RuntimeWire・ScopeAdds | `attach_scope`・`route` | 名指しで窓を作る |
| 2.3 | 文字がスコープ n のバルーンへ | AttachScope | `connect_balloon_text` | — |
| 2.4 | バルーンの流用の連鎖 | ScopeBuild（既存の `build_balloon_assets`） | — | — |
| 2.5 | 窓の題 | PlacementScopeAdd（既存の `GhostTitles`） | — | — |
| 2.6 | 窓と面の指令が同じ意味 | AttachScope・SerikoScope | `SerikoMsg::ScopeAdded` | — |
| 2.7 | `dump_surface`・`dump_balloon` | ScopeAdds | `RuntimeWiring::attached` | — |
| 2.8 | 窓より先の指令を失わない | 既存の装着前の預かり・ScopeAdds | `route`・`PendingScope.held` | 名指しで窓を作る |
| 3.1 | 既定の位置・左隣 | PlacementScopeAdd | `add_scope_windows`・`resolve_placement_from` | — |
| 3.2 | バルーンの位置の鍵 | PlacementScopeAdd（既存の `resolve_scope`） | — | — |
| 3.3 | ドラッグ | PlacementScopeAdd（既存の `OnDrag`） | `spawn_scope_windows` | — |
| 3.4 | 位置の記憶と復元 | PlacementScopeAdd（既存の `persist`） | `restore_and_judge` | — |
| 3.5 | `\![move]` | MoveHold | `release_ready`（作成待ち） | — |
| 3.6 | 位置の初期化 | 既存の `reset_window_positions` | `DefaultPlacementBasis` へ足す口 | — |
| 3.7 | DPI・モニタの追従 | 既存の毎フレームの相 | — | — |
| 3.8 | 初めての表示の詰め直し・未表示の窓は待たせない | ScopeAdds（鎖の走査） | `collect_chain_states`・初めての表示の詰め直し | — |
| 4.1 | マウスのイベントの Reference | InputScope | `char_scope` | — |
| 4.2 | 当たり判定 | InputScope（既存の `resolve_hit_region`） | — | — |
| 4.3 | ドロップの Reference | RuntimeWire・SessionGlue（既存の `seat_scope`） | `SessionHooks::scope_windows_changed` | — |
| 4.4 | `char{n}.popupmenu.visible` | ResourceId・MenuVisible | `ResourceId::popupmenu_visible` | — |
| 4.5 | panic しない | InputScope・MenuVisible | `debug_assert!` の撤去 | — |
| 4.6 | 席のゴーストにだけ | 既存の `seat_route` | — | — |
| 5.1 | シェルの切り替えで足し・消し | SkinDelta | `apply_skin_delta` | シェルの切り替えの差分 |
| 5.2 | バルーンの切り替え | SkinDelta | `SwitchBuildRequest::Balloon { scopes }` | 同上 |
| 5.3 | ゴーストの切り替え | 既存の閉じて作り直す道 | `prepare_ghost_windows` | — |
| 5.4 | 読み直し | 5.1・5.3 の道 | — | — |
| 5.5 | 終了・降ろす | 既存の席の片付け | — | — |
| 5.6 | 席ごと | ScopeAdds（席の `RuntimeWiring` の欄） | — | — |
| 5.7 | 1 スコープの失敗で止めない | ScopeAdds・ScopeBuild・起動の資産と採寸 | `ScopeBuildError`・`Failed` | スコープの状態 |
| 5.8 | sticky・zorder で壊れない | 既存の帳簿 | 檻だけ | — |
| 6.1 | 名指しで作る | ScopeCueSink・ScopeAdds | `ScopeNamed`・`ensure_scope` | 名指しで窓を作る |
| 6.2 | 間の番号を作らない | ScopeAdds | `ensure_scope(n)` は n だけ | — |
| 6.3 | 名指しの窓の位置 | PlacementScopeAdd | `resolve_placement_from` | — |
| 6.4 | 名指しの直後を失わない | ScopeAdds・MoveHold・TextExpect | 順の約束 O1〜O4 | 名指しで窓を作る |
| 6.5 | 隠すだけの名指し | ScopeCueSink・SerikoScope | `\p` のキャリア | — |
| 6.6 | 名指しの窓も同じ振る舞い | AttachScope・PlacementScopeAdd | 起動と同じ関数 | — |
| 6.7 | 寿命と位置の記憶 | PlacementScopeAdd・既存の `persist` | `ScopeOrigin::Named` | — |
| 6.8 | シェルの切り替えで作り直す | SkinDelta | `apply_skin_delta` | シェルの切り替えの差分 |
| 6.9 | 上限越えは読み捨て | ScopeGate | `ScopeGate::emit` | — |
| 6.10 | 台本 1 回・スコープごとに warn 1 件 | ScopeCueSink | 台本ごとの複製が持つ `seen` | — |
| 6.11 | 文字を持ち越さない | ScopeGate（文字の受け口の包み） | — | — |
| 7.1 | 名指しに診断を出さない | 変更なし（`SkinLookup` は窓の無いスコープを診ない） | — | — |
| 7.2 | 診断の種類を足さない | 変更なし | — | — |
| 7.3 | 再生させない | 変更なし | — | — |
| 8.1 | 説明書の 1 行 | Docs | — | — |
| 8.2 | `char*.popupmenu.visible` の台帳 | Docs・MenuVisible | — | — |
| 8.3 | `char*.name`・`\p[ID番号]` の台帳 | Docs | — | — |
| 8.4 | §8 の【上書き】の行 | Docs | — | — |
| 8.5 | 台帳の検査を緑に | Docs | `roadmap-draft.md` の `[[spec]]` | — |
| 9.1 | 決定論テスト | Testing Strategy | `ScopeBuilder`（差し替え口） | — |
| 9.2 | 古い前提のテストを改める | Testing Strategy | — | — |
| 9.3 | 実機の確かめ | Testing Strategy | — | — |
| 9.4 | 記録の無い失敗を作らない | Error Handling | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| ScopeSet | areka-placement | スコープの集まりと上限を 1 か所で決める | 1.1〜1.5, 1.7 | areka-parsers の KV (P0) | Service |
| PlacementScopeAdd | areka-placement | 1 スコープの配置・窓の追加と片付け | 1.8, 3.1〜3.4, 3.6, 6.3, 6.7 | ScopeSet, resolver, persist (P0) | Service, State |
| ScopeCueSink・ScopeGate | areka-runtime | 名指しを送り出す・上限越えを落とす | 6.1, 6.5, 6.9〜6.11, 1.5 | dola の CueSink (P0) | Event |
| ScopeBuild | areka-runtime | 1 スコープの資産と採寸を背景で作る | 2.4, 5.7 | assets, measure (P0) | Batch |
| ScopeAdds（名指しの相） | areka-runtime | 作成待ち・預かり・足し外し | 2.2, 2.7, 2.8, 5.6, 5.7, 6.1, 6.2, 6.4 | ScopeBuild, PlacementScopeAdd, AttachScope (P0) | State |
| AttachScope | areka-runtime | 1 スコープの装着（起動と共用） | 2.2, 2.3, 2.6, 6.6 | EmoPresenter, TextLayerRuntime (P0) | Service |
| SkinDelta | areka-runtime | 切り替えの後の差分 | 1.4, 5.1, 5.2, 6.8 | ScopeAdds, switch (P0) | Service |
| MoveHold | areka-runtime | 作成待ちに関わる位置の指令を預かる | 3.5, 6.4 | ScopeAdds (P0) | State |
| SerikoScope（名指し・足す・残す） | areka-seriko | 名指しの既定の面・スコープの表の増減 | 2.1, 2.6, 6.5 | — | Event, State |
| ScopeCarrier | areka-sakura | `\p[n]` を合図にする | 2.1, 6.1, 6.5 | dola (P0) | Event |
| ResourceId | areka-kanade | 番号つきの資源名を型で運ぶ | 4.4 | — | Service |
| MenuVisible | areka | メニューの表示可否の資源名 | 4.4, 4.5, 8.2 | ResourceId (P0) | Service |
| InputScope | areka-input | 窓のスコープ番号を上限つきで引く | 4.1, 4.2, 4.5, 1.5 | `window_scope` (P0) | Service |
| RuntimeWire・SessionGlue | areka-runtime・areka-session | 集まりを運ぶ・受け口を並べる・窓の受け手を付ける | 1.4, 4.3, 5.3 | 上の全部 | Service |
| TextExpect・Detach | emo-text・emo-present | 作成待ちを伝える・1 つ外す | 5.1, 6.4, 6.8 | — | Service |
| Docs | 文書 | 説明書・台帳・§8 | 8.1〜8.5 | — | — |

### areka-placement

#### ScopeSet

| Field | Detail |
|---|---|
| Intent | どの番号にキャラクターの窓を作るかを descript から導く唯一の関数と、番号の上限 |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.7 |

**Responsibilities & Constraints**
- スコープ 0 は常に入れる。スコープ 1 は今の条件（ゴーストの `kero.name`、またはシェルの `kero.` で始まる鍵）。
- スコープ n（n≧2）は、ゴーストかシェルの descript に `char{n}.` で始まる鍵があるときに入れる。間の番号は入れない。
- `char{n}.` の番号の読みはこのモジュールだけが持つ: 10 進・先頭の 0 なし・2 以上（`charset` は当たらない・`char0.`／`char1.` は当たらない）。`descript_window_keys::numbered_scope` と `source::char_name_scope_of` はこの関数を呼ぶ（読みが 3 か所で違う今の形をなくす）。
- 上限 `MAX_WINDOW_SCOPE` を越える番号は集まりに入れず、番号ごとに warn を 1 件残す。上限の定数の持ち主はここで、`areka-runtime` の `target_map`（`scope_of`・`window_scope`）がこれを引く。作る窓の数には上限を置かない。

**Contracts**: Service [x]

```rust
/// 表示対象の番号（`2*scope+1`）が収まる最大のスコープ。
pub const MAX_WINDOW_SCOPE: u32 = i32::MAX as u32;

/// `char<n>.<残り>` の読み。
pub enum CharKey<'a> {
    /// n≧2 で上限に収まる。
    Scope { scope: usize, rest: &'a str },
    /// 数だが上限を越える（`digits` は書かれたまま）。
    OverCap { digits: &'a str },
}
pub fn char_key_scope(key: &str) -> Option<CharKey<'_>>;

/// ゴーストとシェルの descript からスコープの集まりを導く（昇順）。
pub fn declared_scopes(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
) -> BTreeSet<usize>;
```
- Postconditions: 0 を必ず含む。どの要素も `MAX_WINDOW_SCOPE` 以下。
- Invariants: 純粋（I/O なし・記録だけ出す）。

#### PlacementScopeAdd

| Field | Detail |
|---|---|
| Intent | 動いている席へ 1 スコープの窓を足す・1 スコープの窓を片付ける |
| Requirements | 1.8, 3.1, 3.2, 3.3, 3.4, 3.6, 6.3, 6.7 |

**Responsibilities & Constraints**
- 足す窓の位置は、起動と同じ式（`resolve_placement` の P1〜P5）で解く。違いは連なりの出発点だけ: 「1 つ前」は、番号の小さい側で直前に窓があり、鎖に入るスコープ（`ChainRule::prev` と同じ規則）の**今の窓の位置**。隠れている窓も窓として数える。左右の辺のスコープは、同じ辺の直前の窓の今の位置から縦に連ねる。
- 配置の値は席の `DefaultPlacementBasis`（今のゴーストとシェルの descript）から、そのスコープの分だけ解く（`char{n}.*` があれば使い、無ければ既定）。バルーンの `windowposition` は背景のスレッドが読んだ値を受け、`DefaultPlacementBasis.balloon.windowpositions` へ足す（位置の初期化が同じ値で解ける）。
- 記憶に位置があれば、起動と同じ関数（`restore_and_judge` → `apply_balloon_limit` → `restored_scope_marks`）で戻す。記憶に無ければ、置いた位置を今の書き方（`char_pos_entries`）で 1 回書く。
- 窓は起動と同じ関数（`spawn_ghost_windows` から出した 1 スコープぶんの関数）で作り、`GhostWindows` の表へ足す。`ScopeWindows.origin` に `Declared`／`Named` を持つ。
- 片付けは 2 枚の窓を despawn するだけ（印の除去の hook が `GhostWindows` から外す）。位置の記憶は消さない。`DefaultPlacementBasis` の `windowposition` と動かせない指定の帳簿からそのスコープを外す。

**Contracts**: Service [x] / State [x]

```rust
pub enum ScopeOrigin { Declared, Named }

pub struct AddedScope {
    pub scope: usize,
    pub origin: ScopeOrigin,
    /// 倍率を掛けた後の窓の大きさ。
    pub sizes: ScopeInput,
    pub windowposition: ScopeWindowPosition,
    /// 背景のスレッドが読んだ記憶（そのスコープの分を引く）。
    pub restored: Vec<(PersistKey, String)>,
}

/// 窓を作って席の表へ足す。材料（席の窓の表・標準の位置の材料・主モニタ）が無ければ Err。
pub fn add_scope_windows(
    world: &mut World,
    seat: GhostSeatId,
    added: AddedScope,
) -> Result<ScopeWindows, ScopeAddError>;

/// 窓を片付ける。窓が無ければ false。
pub fn remove_scope_windows(world: &mut World, seat: GhostSeatId, scope: usize) -> bool;

/// 連なりの出発点を受ける形（`resolve_placement` は既定の出発点でこれを呼ぶ）。
pub fn resolve_placement_from(
    cfg: &PlacementConfig,
    work_area: RectPx,
    scopes: &[ScopeInput],
    measure_dpi: DPI,
    seed: ChainSeed,
) -> Vec<ScopePlacement>;
```
- Preconditions: UI スレッド。そのスコープの窓がまだ無い。
- Postconditions: 成功なら `GhostWindows` にそのスコープがあり、キャラクターの窓とバルーンの窓が起動の窓と同じ部品（吸着・追従・ドラッグ・重なりの対）を持つ。
- Invariants: ほかのスコープの窓の位置・大きさを変えない。

**Implementation Notes**
- Integration: `keep_restored_groups` の矩形の線（今は `prev.scope + 1 == cur.scope`）を、戻した窓の並びの直前の窓（＝直前に窓のあるスコープ）で判定する形に改める（1.8）。
- Validation: `scope_add_tests.rs` に、{0,1,3} へ 5 を足すと 3 の左隣・{0,1,3,5} へ 8 を足すと 5 の左隣（SSP の測り）・記憶があればその位置・片付けの後も記憶が残ることを置く。
- Risks: 足した窓の大きさは既定の面の採寸で、最初に出す面が違えば窓の大きさが変わる（今のスコープ 1 と同じ挙動＝吸着の辺を保って置き直す）。

### areka-runtime

#### ScopeCueSink・ScopeGate

| Field | Detail |
|---|---|
| Intent | 台本がスコープ n（n≧2）を名指したことを UI へ送る。上限を越えるスコープの合図を seriko と文字の層へ渡さない |
| Requirements | 6.1, 6.5, 6.9, 6.10, 6.11, 1.5 |

**Responsibilities & Constraints**
- `ScopeCueSink` は合図の `actor` だけを見る（コマンドの担当ではないので消費者台帳には載せない）。台本 1 回のあいだに初めて見たスコープについて 1 回だけ働く。受け口は台本ごとに複製されるので、「見たスコープ」の集まり（疎な集合）は台本ごとに空から始まる。
  - スコープ 0・1: 何もしない。
  - 2 以上で上限に収まる: `ScopeNamed { scope }` を送り、起床の旗 `tick_wake::PRESENT` を立てる。
  - 数で、上限を越える: warn を 1 件残す（スコープ番号とゴーストの名前）。これが要件 6.10 の「台本 1 回・スコープごとに 1 件」。
- `ScopeCueSink` は受け口の並びの**先頭**に登録する（順の約束 O1）。
- `ScopeGate<S>` は seriko の受け口と文字の受け口を包み、`actor` が数で上限を越える合図を内側へ渡さない（debug の記録だけ）。数でない `actor` は台本からは生まれず、届いても今どおり内側へ渡す（今の扱いを変えない）。判定は `target_map` に足す 1 つの関数（収まる・上限越え・数でない、の 3 値）で行い、`ScopeCueSink` と `ScopeGate` が同じ答えを使う。`CueSink`・`BootCueSink` のほかの口（`emit_with`・`preview`・`choice_wait_began`・起点の知らせ・`begin_talk`）は内側へそのまま渡す。上限に収まる合図の配送は変えない。
- 上限を越えるスコープの合図は、ほかの受け口（位置・寿命・重なり ほか）には今どおり届く。台本の時刻は変わらず、会話は最後まで進む。

**Contracts**: Event [x]
- Published: `ScopeNamed { scope: u32 }`（`std::sync::mpsc`・受信端は席の `RuntimeWiring`）。
- Ordering: 名指しの合図は、同じ名指しに続くどの合図よりも先に送られる。重複して届いてよい（受け手が冪等）。

#### ScopeBuild

| Field | Detail |
|---|---|
| Intent | 1 スコープぶんの資産・採寸・配置の値・記憶を、背景のスレッドで作る |
| Requirements | 2.4, 5.7 |

**Responsibilities & Constraints**
- シェルの面の表は、起動（または切り替え）で読み込んだ `ShellTarget` を残しておき、`build_world` で組む（絵の復号をやり直さない・アトラスは共有）。残した元は `ShellWorldSource`（`Arc<Mutex<ShellTarget>>`＋シェルのフォルダ）で、鍵を持つのは背景のスレッドが面の表を組むあいだだけ。
- バルーンは今の関数（`build_balloon_assets` をそのスコープ 1 つで呼ぶ）で作る。箱の矢印の絵（`resolve_box_markers`）もそのスコープの分を解く。
- 採寸は、組んだ面の表とバルーンの表から測る（配置の `measure` の公開の関数）。シェルの合成に失敗したら、起動と同じくスコープ 0 の既定の面の大きさで代える。
- バルーンの `windowposition` と位置の記憶（`load_restored_state`）もここで読む（UI スレッドでファイルを読まない）。
- 結果を送った後に `tick_wake::PRESENT` を立てる（旗を立てる呼び出しは `scope_build.rs` に書き、起こし方の総称の関数へ閉包で渡す）。

**Contracts**: Batch [x]

```rust
pub struct ScopeBuildRequest {
    pub scope: u32,
    pub shell: ShellWorldSource,
    pub default_surfaces: DefaultSurfaces,
    pub ghost_root: PathBuf,
    pub balloon_root: PathBuf,
    pub author_dpi: AuthorDpi,
    pub compose_mode: ComposeMode,
    /// 採寸の倍率の分子（主モニタの DPI）。
    pub measure_dpi: u32,
}
pub struct ScopeBuilt {
    pub scope: u32,
    pub shell: ScopeAssets,
    pub balloon: BalloonScopeAssets,
    pub balloon_table: AnimationTable,
    pub box_markers: BTreeMap<BoxName, MarkerPair>,
    pub sizes: ScopeInput,
    pub windowposition: ScopeWindowPosition,
    pub restored: Vec<(PersistKey, String)>,
}
#[derive(Debug, thiserror::Error)]
pub enum ScopeBuildError { Assets(#[from] BootWiringError), Placement(#[from] PlacementError) }

/// 組み立ての差し替え口（本番は背景のスレッド・テストは手元で作った結果を返す）。
pub type ScopeBuilder =
    Box<dyn Fn(ScopeBuildRequest) -> Receiver<Result<ScopeBuilt, ScopeBuildError>>>;
```
- Trigger: `ensure_scope`。Idempotency: 受信端を捨てれば結果は捨てられる（やり直しは新しい依頼）。
- Recovery: 失敗は背景のスレッドで `error!`（`event = "scope_build_failed"`）を 1 件残し `Err` を返す。スレッドが倒れたら受け手は切断を見る。

#### ScopeAdds（名指しの相）

| Field | Detail |
|---|---|
| Intent | 席ごとの作成待ちの表と預かりの列を持ち、スコープを足す・外す |
| Requirements | 2.2, 2.7, 2.8, 5.6, 5.7, 6.1, 6.2, 6.4 |

**Responsibilities & Constraints**
- 席の `RuntimeWiring` の欄として持つ（席ごと・ほかの席に触らない）。
- `sync_named_scopes`: 名指しの線を取り出し、1 件ごとに `ensure_scope` を呼ぶ。起動の装着が済むまでは取り出さない（線が預かる）。
- `ensure_scope(n)`: 窓がある・作成待ちである、なら何もしない。そうでなければ組み立てを頼み、作成待ちに入れ、文字の層へ `expect_actor` を呼ぶ。名指し（`ScopeNamed`）で呼ばれたときは `failed` の印を外してから試みる。
- `route(cmd)`（表示の指令の取り出しから呼ばれる）: 指令のスコープが作成待ちなら預かりの列へ入れる。`failed` なら debug で読み捨てる。切り替えの確定から後始末までに窓の無いスコープ 2 以降へ宛てたものは確定の段の預かりへ入れる。それ以外は今どおり表示の層へ当てる。
- 名指しの相（装着の相の直後・取り出しの前）: 組み立ての結果が届いた作成待ちについて、窓を作る（`add_scope_windows`）→ 窓の受け手を付ける（`SessionHooks::scope_windows_changed`）→ 装着（`attach_scope`）→ seriko へバルーンのアニメ表を足し（`send_scope_added`）、strict の判定の事実を入れ直す（`set_facts`）→ 箱の矢印の絵を文字の層へ足す → 預かった指令を順に当てる（当てた `ShowSurface` は、取り出しと同じく `balloon_face::after_drain` の控えへ入れる）→ 作成待ちから外す。
- `remove_scope(n)`: 表示対象 2 つを外す（`detach_target`）→ 文字の層に actor を忘れさせる（`forget_actor`）→ 席の欄（`balloon_models`・`balloon_definitions`・`balloon_faces`・`unconnected_text`・`text_scale_warned`・バルーンの可視性の覚え）と、入力の側の覚え（`BalloonWiring.hover`・`MouseWiring.throttle`・`CharCursors.windows`）、位置の預かりの列（`move_held`）に残るそのスコープ宛ての指令からそのスコープを外す → 窓を片付ける（`remove_scope_windows`）→ `scope_windows_changed`。
- `RuntimeWiring::attached()` は「起動の装着が済み、作成待ちが無い」を返す（MCP の `dump_surface`・`dump_balloon`・`check_script` は、今と同じ後回しで作成待ちが済むのを待つ。MCP のファイルは触らない）。

**Contracts**: State [x]

```rust
pub(super) struct ScopeAdds {
    rx: Receiver<ScopeNamed>,
    /// 作成待ちのスコープ（番号で引く疎な表）。
    pending: BTreeMap<u32, PendingScope>,
    /// 作れなかったスコープ（次の名指しまで）。
    failed: BTreeSet<u32>,
    sources: ScopeSources,
    builder: ScopeBuilder,
    /// 文字の層へ渡した箱の矢印の絵の写し（1 スコープを足すときに合わせて渡し直す）。
    box_markers: BTreeMap<ActorKey, BTreeMap<BoxName, MarkerPair>>,
}
struct PendingScope {
    build: Receiver<Result<ScopeBuilt, ScopeBuildError>>,
    held: VecDeque<PresentCommand>,
    origin: ScopeOrigin,
}
/// 組み立ての材料（起動で据え、シェルとバルーンの切り替えの後始末が入れ替える）。
pub struct ScopeSources {
    pub ghost_root: PathBuf,
    pub shell: ShellWorldSource,
    pub balloon_root: PathBuf,
    pub author_dpi: AuthorDpi,
    pub compose_mode: ComposeMode,
    pub default_surfaces: DefaultSurfaces,
}
```
- State model: 「スコープの状態」の図。`pending` と `failed` と `GhostWindows` は互いに重ならない。
- Concurrency: UI スレッドだけが触る。背景のスレッドとは受信端 1 本でつながる。

**Implementation Notes**
- Integration: 預かりの列へ入れるとき、同じ表示対象へ続く返信の無い `ShowSurface` は最後の 1 件に畳む（seriko のアニメのコマで列が伸びない）。
- Validation: `frame/scope_add_hold_tests.rs` で、名指し → 面の指令 → 文字 → 資産の到着、の順をフレームの切れ目を変えて回し、当たる順と件数が同じことを見る。
- 鎖の走査: 起動の確定と拡大率の後の詰め直しの走査（`frame/drain_resnap.rs` の `collect_chain_states`）は、スコープ 2 以降の窓を、由来（`Declared`／`Named`）を問わず、1 度も表示していないあいだ読み飛ばす（待たせず、動かさず、次の窓の基準にもしない）。スコープ 0・1 の待ち方は今と同じ。
- 初めての表示の詰め直し: スコープ 2 以降の窓が初めて表示されて大きさが決まった巡に、その窓から番号の大きい側へ、実際の大きさで左隣を詰め直す。基準にするのは、番号の小さい側で直前の、1 度は表示した窓（無ければスコープ 0）の今の位置。動かさない窓の決まりは起動の確定と同じ（記憶から戻した窓・利用者が動かした窓は動かさない）。置いた位置は、記憶に無ければ今の書き方で保存する（3.8）。窓を作った時の位置（`add_scope_windows`）は、この詰め直しまでの仮の位置である。
- Risks: 窓の entity を `Update` の排他の系の中で作る。起動は作業プール経由（`Input` 段）だが、装着は窓を作った巡の `Update` で既に走っているので、HWND を待つ前提は無い。実装の最初に 1 スコープを足す通しで確かめる。同じ巡に作れない事情が出たら、起動と同じ作業プール経由（次の `Input` 段）へ倒せる（そのあいだも作成待ちが預かるので、順の約束は変わらない）。

#### AttachScope

| Field | Detail |
|---|---|
| Intent | 1 スコープぶんの装着（シェルとバルーンの表示対象・文字の層の接続） |
| Requirements | 2.2, 2.3, 2.6, 6.6 |

`run_attach_phase` のループの中身を関数に出す。起動の装着は計画の項目ごとにこれを呼び、名指しの相は 1 スコープでこれを呼ぶ（装着の決まり＝シェルは `ShowSurface` を出さない・バルーンは外部所有へ移してから面 0 で確立・背景色と名前を装着の前に渡す、を 2 か所に書かない）。読み直しの持ち越し（`shell_carry`）は起動の装着だけが使う。

#### SkinDelta

| Field | Detail |
|---|---|
| Intent | シェルとバルーンの切り替えの後始末で、窓の集まりを新しい答えに合わせる |
| Requirements | 1.4, 5.1, 5.2, 6.8 |

**Responsibilities & Constraints**
- 資産づくりの依頼（`SwitchBuildRequest`）は、依頼の時点の窓のスコープの列を運ぶ。シェルは、背景のスレッドが新しい descript から `declared_scopes` で集まり D を導き、「D かつ依頼の列」のスコープの面の表を作る。バルーンは依頼の列のスコープの資産を作る。`derive_scopes` は消す。
- 後始末（`finish_shell`・`finish_balloon`）が差分を当てる（中身は `frame/scope_add.rs` の `apply_skin_delta`）: ⑴ 今の窓のうち荷物に無かったスコープを `remove_scope` で外す（見た目の値の入れ直し `apply_shell_descript` より前＝残る窓だけを入れ直す）⑵ 組み立ての材料（`ScopeSources`）を新しいものへ入れ替える ⑶ シェルなら、標準の位置の材料（`DefaultPlacementBasis`）を置き換えた後に、D にあって窓の無いスコープを `ensure_scope` で足す（足す窓は新しい descript の値で置かれる）⑷ 確定の時点の作成待ちは取り消してあり（上の「シェルの切り替えの差分」）、確定の後に届いた名指しを最後に取り出して `ensure_scope` する。
- seriko への差し替えの依頼（`SerikoReplace`）は「残すスコープ」を運び、seriko は合図 `Rebased` を出す前に、残さないスコープの状態を忘れる（下の SerikoScope）。これで、外した窓のスコープを次に名指したとき、面の指令が「変化なし」として握りつぶされない。

#### MoveHold

| Field | Detail |
|---|---|
| Intent | 作成待ちのスコープに関わる位置の指令を、窓ができるまで預かる |
| Requirements | 3.5, 6.4 |

位置の取り出しは、自分の線から集めた後に `sync_named_scopes` を呼び、今の預かりの判定（`release_ready`）へ「作成待ちのスコープ」の集まりを渡す。動かす窓・基準の窓・バルーンの位置の指令の対象のどれかが作成待ちなら、その指令は列に残す（順は保つ）。窓ができた後は、今の決まり（最初の面が出て倍率が取れるまで預かる）に続く。

### areka-seriko・areka-sakura

#### ScopeCarrier（areka-sakura）

`compile` は `Instruction::SpeakerScope { n }` で、今までどおり現在のスコープを替え、**n≧2 のときだけ**再生時間 0 の合図 `CueCommand::command_carrier(SCOPE_TAG_CARRIER, [])` を、そのスコープを `actor` にして出す（`\f` の `FONT_TAG_CARRIER` と同じ運び方・名前は `"\\p"`＝`\!` の名前と衝突しない）。スコープ 0・1 の名指しは合図を作らない＝scope 0・1 だけの台本の合図の列は 1 件も変わらない（1.6）。消費者台帳に `(SCOPE_TAG_CARRIER, None, Seriko)` を足す。

キャリアは「面の指令が続く」の印を 1 つ運べる。`compile` は、名指しの後、時間を使う命令（文字・待ち）か次のスコープの切り替えに当たるまでに、そのスコープへのシェルの面の指令（`\s`）があれば印を付ける（`\p[2]\s[214]` は印つき・`\p[2]こんにちは。\s[214]` は印なし）。台本を組む時点で決まるので、再生の側は先を読まない。

#### SerikoScope

| Field | Detail |
|---|---|
| Intent | 名指しで既定の面を出す・足したスコープのバルーンのアニメ表を受ける・外したスコープの状態を忘れる |
| Requirements | 2.1, 2.6, 6.5 |

**Responsibilities & Constraints**
- **名指し**: `\p` のキャリアを受けたとき、そのスコープがシェルの面の指令をまだ 1 度も受けていなければ（表示とも非表示とも決まっていなければ）、既定の面の候補のうち今のシェルに在る最初の面で `Show` を出す。候補は起動で受ける `NamingDefaults`（descript に書かれたスコープの候補の並びと、書かれていないスコープの候補の並び。組み込みの既定の面の知識は配置の `descript_window_keys` に置いたまま）。候補がどれもシェルに無ければ何も出さない。既に表示・非表示が決まっているスコープは変えない（`\s[-1]` で隠したスコープは、次の面の指令まで隠れたまま）。キャリアが「面の指令が続く」の印を運んでいるときは、既定の面を出さない（続く面の指令が、そのスコープの最初の面になる＝既定の面が 1 コマだけ映ることが無い）。
- **足す**: `SerikoMsg::ScopeAdded { actor, balloon_table }` で、そのスコープのバルーンのアニメ表を足す。
- **残す**: `SerikoReplace::Shell`・`SerikoReplace::Balloon` に「残すスコープ」の集まりを足す。seriko は、残さないスコープの面の状態・パターンの進行・再生・バルーンのアニメ表を、合図 `Rebased` を出す前に消す。

**Contracts**: Event [x] / State [x]

```rust
pub const SCOPE_TAG_CARRIER: &str = "\\p"; // areka-sakura の contract

pub struct NamingDefaults {
    /// descript に既定の面が書かれたスコープ → 候補の並び。
    pub written: BTreeMap<ActorKey, Vec<u32>>,
    /// 書かれていないスコープの候補の並び。
    pub others: Vec<u32>,
}
impl SerikoSink {
    pub fn send_scope_added(&self, actor: ActorKey, balloon_table: AnimationTable) -> bool;
}
```
- Ordering: 名指しの既定の面の `Show` は、同じ名指しに続くどの合図よりも前に出る（同じスレッドの合図の順）。名指しのすぐ後に面の指令が続く台本では、印によって既定の面の `Show` そのものを出さない。

### areka-kanade・メニュー・入力

#### ResourceId

| Field | Detail |
|---|---|
| Intent | SHIORI の資源の名前を、固定の名前と番号つきの名前の型で運ぶ |
| Requirements | 4.4 |

**Responsibilities & Constraints**
- `ResourceId::popupmenu_visible(scope)` が名前を決める唯一の所: 0 は `sakura.popupmenu.visible`、1 は `kero.popupmenu.visible`、2 以上は `char{n}.popupmenu.visible`。
- 番号つきの名前は `EventId::NumberedResource` として SHIORI へ渡る。作れるのは `schedule/resource_id.rs` の構築関数だけ（`EventId::Choice` と同じ、出どころを型で閉じる形）。送り出しの関門は、この腕を「型が許可の族を示す」として通す（改行の検査は今どおり掛かる）。固定の名前は今どおり `EventId::Static` と許可表で判定する。
- `KanadeMsg::ResourceQuery` の `ids` と返信は `ResourceId` を運ぶ。起動の先読みの口（`ResourceSink`）は固定の名前のまま変えない。

**Contracts**: Service [x]

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResourceId {
    Fixed(&'static str),
    Numbered(NumberedResource),
}
/// `char{n}.<名前>` の族（今は `popupmenu.visible` だけ）。欄は非公開。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NumberedResource { /* scope: u32, wire: String */ }
impl ResourceId {
    pub fn popupmenu_visible(scope: u32) -> ResourceId;
    pub fn as_str(&self) -> &str;
}
// msg.rs
pub enum EventId { /* 今の腕 */ NumberedResource(NumberedResource) }
ResourceQuery { ids: Vec<ResourceId>, reply: ReplySender<Vec<(ResourceId, ResourceOutcome)>> }
```

**形の比べ（設計へ回された事項 1）**

| 形 | 触る所 | 評価 |
|---|---|---|
| 採る形: `ResourceId`＋`EventId` の腕 1 つ | `msg.rs` の 2 項目・`actor.rs` の網羅の腕 2 つ・`request_origin.rs`・`schedule/resources.rs`・`actor_resources.rs`・新しい `schedule/resource_id.rs` | 名前を型で運ぶ。番号に上限が無くても漏れが無い。許可の族が型の変種で閉じる |
| `schedule/resources.rs` だけで済ませる形 | `resources.rs` と新しいファイル | **成り立たない**。照会の id（`KanadeMsg::ResourceQuery`）と SHIORI へ渡る id（`EventId::Static`）がどちらも `&'static str` で、どちらも `msg.rs` にある。番号つきの名前を `&'static str` にするには、文字列を漏らす（`Box::leak`）か、番号を限った固定の表を持つしかない。前者は小細工、後者は「窓の数に上限を置かない」に反する |

#### MenuVisible・InputScope

- `menu/captions.rs` の `visible_resource_for(scope)` は `ResourceId::popupmenu_visible(scope)` を返すだけにし、`debug_assert!` を消す。値の読み（`"0"` のときだけ出さない）は変えない。`UNQUERIED_POPUPMENU_RESOURCES` から `char*.popupmenu.visible` を外す。
- `areka-input` の `char_scope` は `window_scope(marker.scope)` を返す（上限を越える窓は `None`＝今の「印が無い」と同じ縮退・記録は `window_scope` の warn）。`debug_assert!` を消す。

### RuntimeWire・SessionGlue

- `PreparedPlacement`／`StartupDescriptValues` にスコープの集まりを載せ、`wire_runtime` が引数で受けて資産を組む（配置と絵が同じ答えを使う）。
- `CueSinkSources` に名指しの線の送出端を足す。`runtime_sinks`（areka-session）は `ScopeCueSink` を先頭に置き、seriko と文字の受け口を `ScopeGate` で包む。
- 窓の受け手を付ける手続き（キャラクターの窓のポインタ・メニューの解放・バルーンのポインタ・投げ込み・近道）を `ghost_session.rs` の関数 1 つに出し、起動の閉包と `SessionHooks::scope_windows_changed` の両方が呼ぶ（どれも席の窓へ付け直す形で、既にある窓へ重ねて呼んでも害が無い）。

```rust
// SessionHooks に足す口
/// 席の窓が増減した（足した直後・外した直後に呼ぶ）。
pub scope_windows_changed: fn(&mut World, GhostSeatId),
```

### emo-present・emo-text に足す口

brief は「変えない見込み」としていた。足す理由と中身は次のとおりで、どれも公開の口の追加であり、合成と文字の描き方は変えない（2026-12-05 の設計ディスカッションで承認）。

| crate | 口 | 理由 |
|---|---|---|
| areka-emo-present | `EmoPresenter::detach_target` を公開にする（今は `pub(super)`・中身は変えない） | 要件 5.1・6.8 は、ゴーストを動かしたまま 1 スコープの窓を外すことを求める。今はゴーストごと片付ける道しか無い |
| areka-emo-text | `TextLayerRuntime::forget_actor(world, actor)`（装着先・解いた入力・描き手・溜めた状態・警告の覚えを消す） | 同上。外した窓の差し込み口を文字の層が指したまま残さない |
| areka-emo-text | `TextLayerRuntime::expect_actor(actor)`（「未解決」の記録を debug に落とす印を先に置く） | 作成待ちは正常な経路で、今の warn（「装着先が未解決」）は誤った知らせになる。作成に失敗したときは `forget_actor` で印ごと消す |

## Data Models

- **窓の正本**: `GhostWindows`（`BTreeMap<usize, ScopeWindows>`）。`ScopeWindows` に `origin: ScopeOrigin` を足す。保存はしない（起動のたびに descript から決まる）。
- **作成待ち**: `ScopeAdds.pending`（`BTreeMap<u32, PendingScope>`）・`failed`（`BTreeSet<u32>`）。席の `RuntimeWiring` と一緒に消える。
- **位置の記憶**: 今の鍵（`PersistKey::WindowPos { scope }`・`BalloonOffset { scope }`・`WindowAdjacent { scope }`）をそのまま使う。新しい鍵は足さない。名指しで作った窓の位置も同じ鍵で、窓を片付けても消さない。
- **合図**: `\p` のキャリアは `Custom { command: "\\p", params }`。`params` は空か、「面の指令が続く」の印 1 つ。対象のスコープは `actor`。

## Error Handling

### Error Strategy

失敗はスコープ 1 つに閉じ、ほかのスコープと会話を止めない。どの失敗の経路も理由を記録する（9.4）。

| 失敗 | 記録 | 帰結 |
|---|---|---|
| descript の `char{n}.` の n が上限越え | warn（番号ごとに 1 件） | そのスコープを集まりに入れない |
| 台本が上限越えのスコープを名指す | warn（台本 1 回・スコープごとに 1 件・番号とゴーストの名前） | そのスコープ宛ての合図を seriko と文字の層へ渡さない |
| 起動: スコープ n≧2 の採寸の失敗 | error | そのスコープを集まりから外して起動を続ける（0・1 は今と同じ） |
| 起動: スコープ n≧2 の資産づくりの失敗 | error | そのスコープの窓を作らずに続ける（窓づくりの後に分かったときは、装着の計画の前にその窓を片付ける）。後の名指しが作り直しを試みる |
| 名指し: 組み立ての失敗・スレッドが倒れた | error（`scope_build_failed`） | 預かった指令を捨てた件数を記録し、`failed` に入れ、`forget_actor` を呼ぶ。次の台本の名指しで 1 度だけ作り直しを試みる |
| 名指し: 窓づくりの材料が無い・装着の失敗 | error | 同上（作りかけの窓は片付ける） |
| `failed` のスコープ宛ての指令 | debug | 読み捨て（毎フレームの ERROR を作らない） |
| 作成待ちでも窓でもないスコープ宛ての指令 | 表示の層の今の error（未装着） | 順の約束が破れた印＝結線の誤りとして残す |
| `char{n}.popupmenu.visible` の照会の失敗・時間切れ | 今の記録 | メニューを出す（今の規則） |
| 名指しの線の送り出しの失敗 | warn | 台本は続ける |

### Monitoring

- 名指しで窓を作った: info（`event = "scope_added"`・席・ゴースト・スコープ・由来・置いた位置・記憶から戻したか）。
- 窓を外した: info（`event = "scope_removed"`・理由＝シェルの切り替え／バルーンの切り替え）。
- 実機の確かめは、この 2 つの記録と、ERROR「未装着ターゲット」が無いことで判定する。

## Testing Strategy

常時のテストは x64・偽の境界。テストは実装と同じフォルダの兄弟のファイルに置く。

### Unit Tests
- `scope_set_tests.rs`: `char2.` と `char4.` で {0,2,4}（間を埋めない）・`charset` と `char1.` は足さない・`char02.` は読まない・上限越えは入れず warn 1 件・ゴーストだけ／シェルだけの鍵でも入る（1.1〜1.5）。
- `frame/scope_add_tests.rs` の `remove_scope` の檻は、上の掃除の一覧の欄を名前で 1 つずつ確かめる。
- `scope_add_tests.rs`: 左隣の出発点（{0,1,3}＋5・{0,1,3,5}＋8）・隠れた窓も「1 つ前」になる・記憶からの復元・片付けの後の記憶・`keep_restored_groups` の番号の飛び（1.8・3.1・3.4・6.3・6.7）。
- `scope_cue_tests.rs`: 台本ごとにスコープ 1 つにつき `ScopeNamed` 1 件・0 と 1 は送らない・上限越えは warn 1 件で次の台本ではまた 1 件・`ScopeGate` は上限越えだけを落とし、ほかの口を素通しする（6.1・6.9〜6.11）。
- `actor_scope_tests.rs`（seriko）: 面の指令を受けていないスコープの名指しで既定の面・印つきの名指しは既定の面を出さない・隠したスコープは出さない・候補がシェルに無ければ出さない・残さないスコープを忘れた後の `\s` が `Show` を出す（2.1・6.5）。
- `resource_id_tests.rs`: 0・1・2 以上の名前・送り出しの関門が番号つきを通す・`char2.popupmenu.type` は作れない（4.4）。
- areka-sakura の compile のテスト: `\p[2]` はキャリア 1 件・`\0`／`\1`／`\p[1]` は 0 件・時刻の列が変わらない（1.6）。`\p[2]\s[5]` は印つき・`\p[2]文字\s[5]` と `\p[2]\p[3]\s[5]` の 2 は印なし（2.1）。

### Integration Tests
- `frame/scope_add_hold_tests.rs`: 順の約束。名指し → `\s[3]` → 文字 → 資産の到着を、フレームの切れ目と線の取り出しの前後を変えて回し、当たる指令の順と件数が同じ・ERROR 0 件（2.8・6.4）。`\p[3]\s[-1]` で窓ができて非表示のまま（6.5）。`\p[5]` だけで 2〜4 ができない（6.2）。組み立ての失敗で `failed`・次の名指しでやり直し（5.7）。
- `frame/scope_add_tests.rs`: `remove_scope` の後に席の欄・表示対象・文字の層にそのスコープが残らない。2 つの席で片方の足し外しがもう片方の窓を変えない（5.6）。
- `switch_assets_tests.rs`・切り替えのテスト: シェルの切り替えで D に無い窓が外れ、D にある窓が足される。確定の時点の作成待ちは取り消され、確定の後の名指しは後始末で作り直される。シェルの `kero.` の鍵だけで立つスコープ 1 が、鍵の無いシェルで外れ、鍵のあるシェルで戻る。`kero.name` を持つゴーストのスコープ 1 は変わらない。位置の記憶が残る（1.6・5.1・5.2・6.8）。
- `frame_move_hold_*`: 作成待ちのスコープを動かす窓・基準にした `\![move]` が、窓ができて表示された後に当たる（3.5）。
- `frame_chain_*`: 1 度も表示していないスコープ 2 以降の窓（起動で作った窓・名指しで作った窓）が、スコープ 0・1 の確定・詰め直し・位置の保存を待たせない。初めて表示した巡に、その窓から番号の大きい側が実際の幅で左隣へ詰まり、記憶から戻した窓と動かした窓は動かない（3.8）。
- kanade の `actor_resources_tests.rs`: `char2.popupmenu.visible` が SHIORI へ GET で届き、値 0 が返る（4.4）。

### E2E（本体の `runtime_tests/`）
- `spine_many_scope_tests.rs`: 3〜4 人の構成（emo2 のシェルとバルーンを使い、N スコープの配置を偽の境界で組む）で起動 → 装着の件数が N → `\p[2]\s[…]` の画素が出る → スコープ 2 の窓のポインタの移動・クリックの Reference に 2 → 右クリックで `char2.popupmenu.visible` の照会が 1 件（2.2・4.1・4.4・4.5・9.1）。
- `mcp/named_scope_gpu_tests.rs`（本体の `GpuRig`。`SpineHarness` は名指しの線を持たないので）: descript に無い `\p[3]\s[…]文字` で窓とバルーンができ、文字が出る。`dump_surface`／`dump_balloon` の判定がスコープ 3 を返す（2.7・6.1）。
- `spine_third_scope_talk_tests.rs` を「3 人目の窓がある」前提へ改める。`menu/trigger_wired_tests.rs`・`char_clamp_tests.rs`・`placement_char_clamp_tests.rs` は `emily_shaped_scopes()` が `[0, 1, 2, 3, 4]` を返す前提へ改める（9.2）。
- `\![set,sticky-window,2,0]`・`\![set,zorder,2,0]` を 3 人の構成で流し、panic せず、ほかの窓の位置が変わらない（5.8）。

### 実機
- 検体は `vendors/sample_ghost/emily4.nar`。置き場の根・記憶・一時フォルダはワークツリーの `target\char3-verify\` の下。`RUST_LOG` は `areka_runtime::frame=debug` まで開ける。有界で自動終了する走らせ方で、⑴ `scope_added` がスコープ 2 に出ない（起動で作る）・3 人目の窓とバルーンが出る ⑵ ERROR「未装着ターゲット」0 件 ⑶ `\p3` で `scope_added scope=3 origin=Named` ⑷ スコープ 2 をドラッグして終え、次の起動で同じ位置、を記録で確かめる（9.3）。

## Performance & Scalability

- UI スレッドで行うのは、窓の entity づくり・装着・配置の計算だけ。絵の復号・ファイルの読み・面の表の組み立ては背景のスレッド。
- スコープごとの持ち物は使った番号の分だけ（`\p[100000]` で確保は 1 スコープ分）。番号の範囲を回す所は作らない。
- `ShellTarget` を残すぶん、`surfaces.txt` の解析結果がゴーストの寿命のあいだ残る（焼いた絵は今も共有で、増えない）。

## 設計ディスカッションの決め（2026-12-05・6 件とも推奨案で確定）

1. **見せ方**: スコープ 2 以降だけ、面の指令をまだ受けていないスコープの名指しで既定の面を出す。`\s[-1]` で隠したスコープは次の面の指令まで出さない。スコープ 0・1 は変えない。名指しのすぐ後に面の指令が続くときは既定の面を出さない（キャリアの印）。根拠は ukadoc の `\p[ID番号]`「スコープを表示する」と SSP の測り（`\p[7]\e` で面 10・隠した後の名指しは -1 のまま）。
2. **emo-present・emo-text の公開の口 3 つ**: 足す。
3. **切り替えの差分とスコープ 1**: 足し外しをスコープ 1 にも同じ規則で当てる（要件 1.6・5.1 を改めた）。名指しで作るのはスコープ 2 以降のまま。
4. **未表示の窓と詰め直し**: スコープ 2 以降は未表示のあいだ走査から外し、初めて表示したときにその窓から番号の大きい側を詰め直す（要件 3.8 を足した）。
5. **切り替えのときの作成待ち**: 確定の時点の作成待ちは取り消して預かりを捨てる。確定の後に届いた名指しは後始末で作り直す。
6. **作れなかったスコープ**: 失敗はそのスコープに閉じる。起動で失敗したスコープ 2 以降は窓を作らない。名指しで失敗したら、次の台本の名指しで 1 度だけ作り直しを試みる。スコープ 0・1 の失敗は今と同じ。

### 併せて決まったこと

- kanade の `msg.rs`・`lib.rs` と本体の `menu/captions.rs` の重なりは、`multi-ghost-closing` と「どちらも足すだけ・後から着地する側が main を取り込んで合わせる」で合意した。
- `\p` の合図はスコープ 2 以降だけ（スコープ 0・1 の台本の合図の列は 1 件も変えない）。スコープ 1 は名指しで作らない。
- 網羅台帳の持ち主の表（`roadmap-draft.md` の `[[spec]]`）へ本 spec を足すのは本 spec の仕事で、注記が古くなる行は全部書き直す。
- 要件の「Requirement 6b」は要件 6 の 9〜11 に振り直した。

### 測っていないこと

- SSP で、descript に `char2` を持つゴーストが起動の時点から窓を見せるか。名指しで作った窓の位置の記憶が起こし直しの後に残るか（窓そのものは残っていなかった）。要件が areka の振る舞いを決めているので、実装は待たない。

### 実装で確かめること

- `ShellTarget` が背景のスレッドへ渡せること（`Send`）。
- 窓の entity を `Update` の中で作り、同じ巡に装着できること（できなければ作業プール経由へ倒す）。
- 1 スコープを外した後に、入力の帳簿と位置の預かりの列へ残りが出ないこと。
- `areka-seriko` の `actor.rs`（925 行）・`looper.rs`（983 行）が 1,000 行を越えないこと。
