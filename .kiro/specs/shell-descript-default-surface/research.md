# ギャップ分析: shell-descript-default-surface

- 対象: `ce19e6b`（要件は生成済み・未承認）
- 調べ方: ソースと、`main` に在るほかの spec の設計を読んだ。Linux で動かせる範囲だけビルドを試した（6 節）。**Windows のビルド・テスト・実機・SSP は確かめていない**
- この文書は材料と選択肢を示す。決めるのは要件と設計の話し合いである

## 1. 要約

- 優先の順を変える所は、読み手 `read_default_surfaces` の 1 つで済む。本番の呼び出しは 2 か所で、どちらもシェルの値（`shell_kv`）をもう持っている。
- 主な作業は、シェルの切り替えの後も起動の値を使い続ける 2 か所の直しである。`ScopeSources.default_surfaces`（窓の測り）と、seriko の `NamingDefaults`（最初に出す面）。片方だけ直すと、窓の大きさと絵が食い違う。
- 起動の値を使い続ける場面は、要件が挙げる「名指し」のほかにもう 1 つ在る。**新しいシェルの `descript.txt` が `char<n>.` を書いていて、切り替えで足す窓**も同じ材料で作る。
- `SerikoReplace::Shell` に欄を足す形は、`composite-shell` の設計と同じである。難しいのは時機で、名指しが使う面の番号の集合は、候補より数フレーム遅れて替わる。
- リポジトリの検体に、シェルの側へこのキーを書いた物は無い。検体の見た目は変わらない見込みである。手間は S〜M、危なさは中。

## 2. 今のコード

### 2.1 読み手と呼び出し元

| 場所 | 今 | この spec での扱い |
|---|---|---|
| `crates/areka-placement/src/descript_window_keys.rs:90` `read_default_surfaces(ghost_kv)` | ゴーストの値だけを読む。冒頭の説明に「シェルの KV を引数に持たない＝型で守る」と在る | 引数に `shell_kv` を足す。冒頭の説明も直す |
| 同 176 行 `insert_readable` | 読めなければ `descript_value_unreadable` を 1 件残し、欄 `to` に組み込みの面を書く | 次の段へ進むので、`to` はいつも正しいとは限らない。どちらのファイルかを示す欄も無い |
| `crates/areka-placement/src/lib.rs:444` `prepare_stages_for_shell` | 起動・ゴーストの切り替え・ゴーストの読み直し・2 体目以降の起動が通る | 引数に `&src.shell_kv` を足す |
| `crates/areka-runtime/src/switch_assets.rs:265` `build_shell` | シェルの切り替えと読み直しが通る（裏のスレッド） | 引数に `&source.shell_kv` を足す。「同じファイルなので値も同じ」のコメントは合わなくなる |

手本は同じファイルに 2 つ在る。

- `read_balloon_dontmove`（133 行）: シェルの段を読み、読めなければゴーストの段へ進む。1 つのファイルの中は `scoped_entry` が `sakura.` を先に選び、読めなくても `char0.` へは進まない。要件 1.3・1.5 と同じ順である。ただしゴーストの段は全スコープ共通の 1 つの鍵なので、そのままは写せない。
- `config.rs:194` の `cascade2`: シェル → ゴーストの順に「書かれている値」を選ぶ。読めるかどうかは見ないので、要件 1.5 には足りない。

要件 1.6 は、使わなかったファイルの読めない値も記録するよう求める。シェルの値が決まってもゴーストのファイルを読み飛ばせない。

### 2.2 既定の面を持つ所の全部

`0`・`10` の直書き、`builtin_default_surface`、`DefaultSurfaces`、`fallback_candidates`、`initial_surface_id` を引いて数えた。

| 持つ所 | 元 | シェルの切り替えの後 |
|---|---|---|
| `PreparedPlacement.default_surfaces`・`StartupDescriptValues.default_surfaces`（`areka-session/src/ghost_session.rs:112`・253・677） | `lib.rs:444` | 起動の結線へ渡すだけ。後から読まれない |
| 測り `measure_scope_sizes`・`measure_char_native` | 引数 | 切り替えは `build_shell` の値で測る。引数を足せば新しい値になる |
| `ScopeAssets.initial_surface_id`（`assets.rs:413`）→ 読み直しの戻り先（`frame/attach.rs:298`） | 引数 | 同上 |
| `ShellBoxAssets.fallback_candidates`（`assets.rs:429`）→ `SerikoReplace::Shell.fallback` と文字の層 | 引数 | 同上 |
| **`ScopeSources.default_surfaces`**（`frame/scope_add.rs:43`） | 起動で 1 回（`areka-runtime/src/lib.rs:687`） | **起動の値のまま**。`swap_shell_sources`（139 行）は `..sources` で引き継ぐ |
| **`SerikoLoopConfig.naming_defaults`** → `on_scope_named`（`areka-seriko/src/actor_scope.rs:43`） | 起動で 1 回（`areka-runtime/src/lib.rs:608`） | **起動の値のまま**。入れ替える口が無い |

- `DefaultPlacementBasis`・`reset_pos.rs`・`reseed.rs`・`frame/default_pos_query.rs` は、既定の面の番号を持たない。標準の位置に使う大きさは、切り替えの測り `natives` から受ける。直しは要らない。
- `shell_carry.rs` は番号を持たず、並びを引数で受ける。`areka-session/src/reload.rs` も番号を持たない。`shell`・`descript` の読み直しは `build_shell` を通る。`\![reload,descript]` の `ghost` の語も、シェルの段を続けて回す（`skin_steps`）ので、ゴーストの値の書き換えも拾う。
- `\![reload,shiori]` は結線を残すので、今着ているシェルの値が続く。直しは要らない。
- 組み込みの `0`・`10` を本番で直書きしている所は、`builtin_default_surface` のほかに無い。
- 2 体目以降は、席ごとに `prepare_ghost_windows` と結線を持つ（`ghost_seat_extra.rs`）。要件 2.5 は今の形で満たす。
- 着ているシェルが別のゴーストの物でも、`ghost_kv` は `ghost_root` の `ghost/master/descript.txt` から読む（`source.rs` の `load_descript_source_for_shell`）。要件 1.7 も今の形で満たす。

### 2.3 切り替えの順と時機

1. `commit`（`frame/switch.rs`）が `cancel_pending` で作成待ちを取り消し、`SerikoReplace::Shell` を送る。
2. seriko は `Replace` を受けて、解決器・着せ替え・アニメ表をその場で入れ替える。箱の材料 `text_routing` は預かるだけである（`next_routing`）。
3. 表示の層の返信がそろうと、`finish_shell` が `TextRoutingApplied` を送る。seriko はここで `text_routing` を入れ替える。
4. `swap_shell_sources` の後、`settle_after_switch` が 2 種類の窓を足す。新しい `descript.txt` に在るスコープ（`ScopeOrigin::Declared`）と、預かっていた名指し（`ScopeOrigin::Named`）である。

`on_scope_named` は、候補を `naming_defaults`、在る番号を `text_routing().surface_ids` から引く。2 と 3 の間に名指しが届くと、次のようになる。

| 候補を替える時 | 2 と 3 の間の名指し |
|---|---|
| T1: `Replace` で候補だけ | 新しい候補を**古い**番号の集合で選ぶ。例では 2000 が古い集合に無いので、組み込みの面か「出さない」になる |
| T2: `TextRoutingApplied` で候補と集合を一緒に | 古い候補を古い集合で選ぶ。選んだ番号の表示は預かられ、**新しいシェル**の面の表へ当たる。無い番号なら絵が出ない |
| T3: `Replace` で候補と集合を一緒に | 新しい候補を新しい集合で選ぶ。集合は `fallback.surface_ids` か、`seriko-missing-surface-default` が解決器に持たせる集合から取れる |

- 1 度面が決まると `shell_decided` が真になり、名指し直しても選び直さない。T1・T2 の誤りは、次の `\s` まで残る。
- 番号の集合が古い点は今も同じで、`currentghost-property-others` の設計も制限として書いている（同 569 行の付近）。
- 台詞の切れ目を待って切り替えるので、この間に名指しが届くのはまれである。

### 2.4 失敗したとき

- 資産づくりの失敗・中止・取りやめは `Replace` の前に終わる。何も替わらないので、要件 3.5 を満たす。
- `Replace` の後に表示の層の返信が失敗すると、`step_committed` は記録を残して印を消す。**seriko の解決器・着せ替え・アニメ表はもう新しい**。今のコードに元へ戻す道は無い。`NamingDefaults` を `Replace` で替えると、この場合だけ、名指しの候補は新しく、`ScopeSources` は古いままになる。

### 2.5 `char<n>.` を書くと窓も増える

`declared_scopes`（`scope_set.rs`）は、シェルとゴーストの `char<n>.` で始まる鍵の番号を、窓を作るスコープに数える。シェルに `char2.seriko.defaultsurface` だけを書いても、起動と切り替えで 3 人目の窓が作られる。今もそうであり、この spec で変わるのはその窓の大きさと最初の面である。

## 3. 要件と資産の対応

区分: 在る＝今の形で満たす・足りない＝作る・制約＝今の作りかほかの spec の着地が縛る。調べが要る事は 10 節に置く。

| 要件 | 資産 | 区分 | 中身 |
|---|---|---|---|
| 1.1・1.2 | `read_default_surfaces` | 足りない | スコープごとに、シェル → ゴースト → 組み込みの順で決める |
| 1.3 | `scoped_entry` | 在る | ファイルごとに呼べば求める順になる |
| 1.4 | `numbered_scope` | 在る | 両方のファイルに当てる |
| 1.5・1.6 | `insert_readable` | 足りない | 次の段へ進むことと、ファイルの別の欄。欄 `to` の扱いを決める |
| 1.7・2.5 | `load_descript_source_for_shell`・席ごとの結線 | 在る | テストだけ足す |
| 1.8・4.3 | 今のテスト | 在る | 呼び出しの形は変わり、期待は変わらない見込み |
| 2.1（起動・戻り先・切り替えの大きさ） | 2.2 節の引数の道 | 在る | 読み手を直せば届く |
| 2.1（名指し）・3.2 | `ScopeSources`・`NamingDefaults` | 足りない | 2 か所の入れ替え |
| 2.1（無い面の `\s`） | `seriko-missing-surface-default` | 制約 | 未実装。着地していれば、`build_shell_assets` の引数から届く |
| 2.2 | `prepare_stages_for_shell` | 在る | 測りの前に 1 回だけ読む |
| 2.3・2.4 | `fallback_candidates`・`initial_surface_of` | 在る | 並びは 2 つのまま |
| 3.1・3.3 | `build_shell`・`decide` | 在る（名指しは足りない） | — |
| 3.4 | `skin_steps`・`build_shell`・`areka/src/update/desk.rs` の `reload` | 在る | ネットワーク更新の後は「同じゴーストへの切り替え」を頼むので、起動の準備を通る。最上位の共有のシェルだけが更新されたとき（`DeskAsk::ShellChanged`）は、今は記録を残すだけで読み直さない。値が替わるのは次の読み直しの時である |
| 3.5 | `step_waiting`・`step_committed` | 制約 | 2.4 節 |
| 3.6 | `ShellPropsTable::set_defaults` | 制約 | 未実装。5 節 |
| 4.1・4.2 | 今のテストの足場 | 足りない | 6 節 |
| 4.4・4.5 | `compat-architecture.md`・`ledger/assets.toml` | 足りない | 直す行は要件の記述と一部違う（8 節） |

## 4. 実装の選択肢

### 4.1 読み手の形

どの案も同じである。`read_default_surfaces(ghost_kv, shell_kv) -> DefaultSurfaces` とし、`read_balloon_dontmove`・`read_balloon_syncscale`・`build_placement_config` と引数の順をそろえる。戻り値の型と `candidates` などの口は変えない。

読めない値の記録の欄 `to` は、⑴ なくす、⑵ 全部の段を見た後に、決まった番号を書く、のどちらかになる。⑴ は `read_flag` と同じ形、⑵ は作者が結果を知れる。今のテストは `scope`・`key`・`value` だけを確かめ、`to` は見ていない。

### 4.2 新しい値を、切り替えの後の 2 か所へ運ぶ道

窓の側（`ScopeSources`）:

| 案 | 運び方 | 直す所 | 良い点・悪い点 |
|---|---|---|---|
| R1 | `SwapBuilt::Shell` と `SwapFinish::Shell` に欄を足し、`swap_shell_sources` の引数にする | テストで組む所: `SwapFinish::Shell` 10 か所（5 ファイル）・`SwapBuilt::Shell` 4 か所と、分解 2 か所 | 道が見える。テストの直しが多く、`switch.rs`（937 行）も増える |
| R2 | `ShellWorldSource`（面の表の元とフォルダの組・`scope_build.rs:33`）に既定の面を持たせ、`ScopeSources` と `ScopeBuildRequest` の欄をなくす | `ShellWorldSource::new` 1 か所、`ScopeSources` と `ScopeBuildRequest` を組むテスト各 1 か所、`scope_build.rs`・`scope_add.rs`・`areka-runtime/src/lib.rs`。`split` は `assets.shell_source` から名指しの候補を作る（`None` は合成の資産のテストだけ） | 面の表と既定の面が必ず一緒に替わり、入れ替え忘れが起きない。`switch.rs` の後始末は変えずに済む。型の役目は少し広がる |
| R3 | 後始末で `source`（2 つの KV を持つ）から読み直す | 1 か所 | 欄は増えないが、読めない値の記録が 1 回の切り替えで 2 件ずつになり、要件 1.6 に合わない |

seriko の側（`NamingDefaults`）:

| 案 | 運び方 | 直す所 | 良い点・悪い点 |
|---|---|---|---|
| S1 | `SerikoReplace::Shell` に欄を足す | 組む所 10 か所（本番 1・テスト 9 か所＝5 ファイル）・`actor.rs`（791 行）・`looper.rs`（933 行）か `looper_stage.rs`（243 行） | `composite-shell` の設計（172 行・597 行）と同じ形。候補を持つ物が 2 つ残る |
| S2 | `NamingDefaults` をやめ、`seriko-missing-surface-default` が解決器に持たせる `ShellSurfaceFallback` の `candidates_of` を使う | `naming_defaults:` を書く所 44 か所（27 ファイル・ほとんどが既定値の 1 行）と、`actor_scope_tests.rs` の組み立て | 運ぶ物が増えず、2.3 節の T3 に自然になる。同 spec が済んでいないと使えない。同 spec の決め 4（`NamingDefaults` は残す）と、`currentghost-property-others`・`composite-shell` の設計を改めることになる |
| S3 | 別の知らせ（新しい `SerikoMsg`）で送る | 送り手と受け手 1 つずつ | テストの直しは少ないが、`Replace` と別に届くので、順の決まりが 1 つ増える |

- 同 spec の決め 4 は「どちらも同じ `DefaultSurfaces` から作り、ゴーストが動く間は変わらないので、食い違わない」を理由の 1 つにする。**この spec の後は、シェルの切り替えで変わる**。`NamingDefaults` を残すなら、切り替えで必ず一緒に替える必要がある。
- `fallback_candidates` を名指しにそのまま使うことは、今の形ではできない。資産を組んだスコープしか載らず、まだ窓の無いスコープが抜ける。

### 4.3 組み合わせ

| | 案 A: 今の部品に欄を足す | 案 B: 1 つの材料へまとめる | 案 C: 混ぜる |
|---|---|---|---|
| 中身 | R1 ＋ S1 | R2 ＋ S2 | R2 ＋ S1 |
| 新しいファイル | テストだけ | テストだけ | テストだけ |
| 手間 | S〜M。機械的な直しが多い | M。テスト 24 ファイルを含む直しと、ほかの設計の改め | S〜M。3 案のうちで直す所が最も少ない |
| 危なさ | 中。替え忘れをコンパイラが見つけない所が残る | 中。承認済みの設計 3 本に響く | 中〜低。窓の側は型で守られ、seriko の側は既存の設計に沿う |

新しい部品を作る案（既定の面を持つ共有の表を UI と seriko が引く）も考えた。2 つのスレッドが別の時に読むので、台本の順と値の順がずれる。今の「合図と同じ口で送る」形より悪い。

**設計の段へ推す案は C と T3** である。先に `main` へ入った `composite-shell` の決めに沿い、`switch.rs` の増えが最も少ない。T3 の集合は、`seriko-missing-surface-default` が先に着地していれば解決器から、まだなら `fallback.surface_ids` の写しから取る。写しを足す手間が合わなければ、T1 にして制限として書く道も在る。

### 4.4 行数の上限（1 ファイル 1,000 行）

| ファイル | 行数 | 注意 |
|---|---|---|
| `areka-runtime/src/frame/switch.rs` | 937 | ほかの 5 本の設計も触る。足すのは `split` の数行まで |
| `areka-seriko/src/looper.rs` | 933 | 入れ替えの口は `looper_stage.rs` に置ける |
| `areka/src/runtime_tests/frame/switch_tests.rs`・`switch_finish_tests.rs` | 934・956 | 新しいテストは新しいファイルに置く |
| `areka-runtime/src/frame/scope_add_tests.rs` | 818 | 切り替えの後に足す窓のテストは `scope_delta_tests.rs`（534）が近い |
| `areka-runtime/src/lib.rs`・`areka-seriko/src/actor.rs` | 787・791 | 余裕はある |
| `areka-placement` の `lib.rs`・`descript_window_keys.rs`・同 `_tests.rs` | 662・281・467 | 余裕はある |

## 5. ほかの spec との合わせ方

どれも設計が `main` に在り、実装はまだである。「この spec が後」は相手が先に着地した場合を指す。

| spec | この spec が後 | この spec が先 |
|---|---|---|
| `seriko-missing-surface-default` | `\s` の材料は `ShellBoxAssets` の `candidates_by_scope(default_surfaces, scopes)` が作るので、直さなくてよい。名指しの集合を `resolver.fallback().surface_ids` から引ける。§8 の行と台帳の 3 行は、同 spec が書き足した文を残して直す | 要件 2.1 の 5 つ目の場面は同 spec が満たす。決め 4 の理由の文は合わなくなるので、同 spec の実装の前の見直しで直す |
| `composite-shell`（588〜597 行） | `NamingDefaults` の作り直しと `SerikoReplace` の欄はもう在る。この spec は読み手の引数と `ScopeSources` の入れ替えだけを足す。同じ設計に `ScopeSources` の入れ替えは書かれていないので、着地したコードで確かめる | 同 spec は `naming_defaults()` の中身を `candidates_in` に替え、別名の在るスコープを `written` に足すだけになる。`candidates_in` の元の `surface(scope)` は、もうシェルの値を含む |
| `currentghost-property-others`（526〜569・729・736 行） | ⑴ 設計は `set_defaults` を起動で呼ぶとだけ書き、**切り替えで呼ぶ所が無い**。`finish_shell` の `set_shell` の隣で `set_defaults` を呼ぶ。⑵ `ShownSurfaces` は `NamingDefaults` を `new` で 1 回だけ受け、`send_replaced` には無い。引数に足し、seriko と同じ時に替える | 同 spec が ⑴⑵ を行う。材料は、R2 なら `ShellWorldSource`、R1 なら `SwapFinish::Shell` から取る |
| `ghost-material-metadata`（986〜997 行） | 同 spec の `swap_default_surfaces(shell, owner_ghost)` は、この spec の読み手と同じ順である。中身を `read_default_surfaces` の呼び出しに替え、`DefaultSurfaces` に足された `pub(crate)` の作り手をなくす。「表示の側は変えない」の文も合わなくなる | 同 spec は作り手を足さず、持ち主のゴーストが無いときは空の KV を渡す薄い包みにする |
| `config-parse-diagnostics`（699・730 行） | 登録の行 `%.seriko.defaultsurface` を `(Ghost)` から `(Ghost, Shell)` へ広げ、引数を `&Descript<Ghost>`・`&Descript<Shell>` にする。`ghost-material-metadata` が先に広げていれば、登録は済んでいる | 同 spec が最初から `(Ghost, Shell)` で登録する。表の「ゴースト（番号つき）」の行をそのまま写すと、シェルの値が「未対応」と記録される |
| `balloon-canon-residue`（119・535 行） | コードは分かれている（`balloon_default_face.rs`）。`areka-placement/src/lib.rs` と `switch.rs` の行数だけを確かめる | 同左。別名の順が違う（下） |
| `shell-companion-balloon`（126・584・591 行） | 後始末が `frame/switch_finish.rs` へ移っている。関数の名前は同じで、`swap_shell_sources` はシェルの段の終わりに呼ばれる。シェルの段の後にバルーンの段が続いても、既定の面はシェルの段で決まる | 同 spec が動かすだけの移しをする。R2 なら触る行は重ならない |
| `ukadoc-catalog-refresh` | シェルの項目になった台帳の行を直し、ソースの `// ukadoc:` をシェルの項目の URL にする | ゴーストの行を直す。**ソースの `// ukadoc:` は今の URL のまま残す**。写しに無い URL を書くと、`ukadoc-survey` の検査が解けない URL として知らせる。今の URL を消すと、台帳の「実装済み」の証拠が無くなる |

- **バルーンの既定の面と、別名の順が違う。** `balloon-canon-residue` は「`sakura.` が読めなければ同じファイルの `char0.` を見る」と決めた。この spec の仮の答え 3 は「見ない」である。名前の似た 2 つのキーで扱いが分かれる。
- `ghost-material-metadata` は、差し替えの候補として多くのシェルを調べる。読み手を共にすると、着ていないシェルの読めない値も警告に出うる。記録を出さない入口が要るかを、後に着地する方が決める。

## 6. テスト

### 6.1 影響を受ける今のテスト

- **古い決めを固定したテストは見つからない**。シェルのキーを無視することは、型（引数が無いこと）だけで守られている。
- `read_default_surfaces` を呼ぶテストは 13 か所（5 ファイル）: `descript_window_keys_tests.rs` 9、`measure_default_surface_tests.rs` 1、`switch_assets_tests.rs` 1、`wire_tests.rs` 1、`areka/src/runtime_tests/assets_tests.rs` 1。空のシェルの値を渡せば、期待は同じである。`switch_assets_tests.rs:507` だけは `source.shell_kv` を渡す。
- `SerikoReplace::Shell` を組むテストは 9 か所: `actor_replace_tests.rs` 5、`actor_scope_tests.rs`・`actor_calls_tests.rs`・`actor_balloon_face_tests.rs`・`actor_strict_tests.rs` 各 1。S1 で直す。
- 切り替えの組み立ての値を見る `switch_tests.rs:889` の付近は `..` で受けるので、S1 では壊れない。

### 6.2 足すテストの置き場所

| 要件 | 置き場所 | 足場 |
|---|---|---|
| 4.1 | `descript_window_keys_tests.rs` | 純関数と `capture`。画面も時刻も使わない |
| 2.1・2.2 | `placement_prepare_descript_keys_tests.rs` | 合成ゴーストのシェルに値を書き、`placements` の大きさを見る。WIC を使う |
| 3.1・3.2 の測り、4.2 の往復 | `switch_assets_tests.rs`・`scope_delta_tests.rs` | 後者は組み立ての依頼の中身を見られる（`request(index)`） |
| 3.2 の面 | 新しい `actor_scope_replace_tests.rs`（`areka-seriko`） | `spawn_seriko` と記録する出力。`Replace` と `TextRoutingApplied` の間の名指しも並べる |
| 3.5 | `areka/src/runtime_tests/frame/` の新しいファイル | 資産づくりの失敗の後に、材料が替わらないこと |

`ScopeSources` と `NamingDefaults` の両方が替わることを 1 本で確かめるテストが要る。片方だけ替え忘れても、別々のテストでは見つけにくい。

### 6.3 Linux で動くか

このセッションで `cargo test --locked` を試した（出力先は作業用の一時フォルダ）。

| クレート | 結果 |
|---|---|
| `areka-seriko` | 組めない（依存する `areka-emo-atlas` が Windows の型を使う） |
| `areka-placement`・`areka-runtime`・`areka-session`・`areka` | 試していない。`wintf` に依存するので、組めない見込み |
| `areka-emo-compose`・`areka-parsers`・`areka-ghost`・`log-capture-kit`（行数の番人） | 組めない（テストの依存か本体が `std::os::windows` を使う） |
| `ukadoc-survey` | 組める。最初に走る lib のテストは 520 件合格・6 件失敗。失敗は `io::snapshot` のパスの書き方のテストだけで、この spec とは関わらない。台帳の一貫性のテスト（`--test consistency`）は別に走らせ、105 件が全部合格した |

**この spec が触る 3 つのクレートのテストは、どれも Windows でしか回せない。** Linux で回せるのは台帳の側だけである。

## 7. 検体と固定物

- リポジトリの `descript.txt`（固定物 5 つ）と `vendors/sample_ghost/` の `.nar` 10 個の中の `descript.txt` を全部引いた。**シェルの `descript.txt` に `*.seriko.defaultsurface` を書いた物は 0 個**である。
- ゴーストの側では `emily4.nar` の `ghost/master/descript.txt` に `char2.seriko.defaultsurface,200` が在るだけ。シェルに同じキーが無いので、値は変わらない。
- テストがその場で書く `descript.txt` は `wire_tests.rs` と `placement_prepare_descript_keys_tests.rs` の 2 つで、どちらもゴーストの側である。
- `vendors/pasta`（別のリポジトリ）はこの環境に取り出されていないので、見ていない。

## 8. 要件の文で直しを検討する点

| 要件 | 気付いた事 | 案 |
|---|---|---|
| 2.1・3.2 | **場面が 1 つ足りない**。新しいシェルの `descript.txt` の `char<n>.` で、切り替えのときに足す窓（2.3 節の 4）も、起動の値で測っている。要件は「台本の名指し」だけを挙げる | 2.1 の列挙と 3.2 に「シェルの切り替えで新しく足すスコープ」を足す。背景の「今の areka」の 4 番にも書く |
| 3.5 | 差し替えを頼んだ後に表示の層で失敗すると、seriko の定義はもう新しい。今のコードに戻す道が無く、このままでは満たせない | 「資産を作れなかったとき・取りやめたとき」に絞るか、頼んだ後の失敗の扱いを別に書く |
| 1.3・1.5（仮の答え 3） | `balloon-canon-residue` の決め（読めなければ `char0.` も見る）と違う。根拠の欄には配置のキーと `dontmove` だけが挙がっている | どちらにそろえるかを決め、違えるなら理由を書く |
| 4.4 | 直す行は 1 つではない。§8 の 459 行（無い面の戻り先）のほかに、463 行が「読めない既定の面は**組み込みの既定の面**を使う」と書いている | 「既定の面の行」を「既定の面に触れる行（今は 459 と 463）」にする |
| 4.5 | 「シェルの descript からは読まない」と書いてあるのは `sakura.` と `kero.` の 2 行だけで、`char*.` の行には無い。3 行とも「読めない値は組み込みの面」か「書かれていなければ 10」と書いており、こちらも直しが要る | 「3 つの行の、読む所と読めない値の説明を直す」にする |
| 3.6 | 相手の spec が着地するまで確かめられない | 後に着地する方のテストで確かめる、と受け入れの条件に書く |
| 3.2 | 「切り替えが終わった後」の名指しだけを決めている。差し替えの途中の数フレームに届いた名指しの扱いが無い | T3 を選ぶなら範囲に入れる。選ばないなら制限として書く |

## 9. 設計で決めること

1. 切り替えで足す窓（`descript.txt` で宣言したスコープ）を要件に足すか。推す案: 足す（同じ直しで満たせる）。
2. 窓の側の運び方 R1・R2。推す案: R2。
3. seriko の側の運び方 S1・S2・S3。推す案: S1（`composite-shell` の決めに沿う）。
4. 名指しの候補を替える時 T1・T2・T3。推す案: T3。
5. `NamingDefaults` を残すか。残すなら、`seriko-missing-surface-default` の決め 4 の理由をどこで直すか。
6. 差し替えを頼んだ後の失敗で、既定の面をどうするか（要件 3.5）。推す案: 今の作りのまま、要件を絞る。
7. 1 つのファイルの中で `sakura.` が読めないとき、`char0.` を見るか。バルーンの既定の面とそろえるか。
8. 読めない値の記録の形。ファイルの別をどの欄に書くか（`read_flag` の側にも足すか）と、欄 `to` をなくすか、最後に決まった番号にするか。
9. `ghost-material-metadata` の `swap_default_surfaces` とまとめるときに、記録を出さない入口を今から用意するか。推す案: 後に着地する方が足す。
10. `// ukadoc:` の行の扱い。`ukadoc-catalog-refresh` の前なら、今の URL を残す。

## 10. 調べが要る事

| # | 事 | いつ |
|---|---|---|
| 1 | SSP の読めない値・別名の重なり・無い面の扱い（要件の「まだ確かめていない事」の 1〜3） | 実装のとき。骨組みは変わらない |
| 2 | 差し替えの途中の名指しが実際に起きる条件（`naming_generation` で名指し直す台本を含む） | 設計。T3 を選ぶなら要らない |
| 3 | 3 クレートのビルドと今のテストの基準の結果 | 実装の最初（Windows） |
| 4 | ほかの spec の着地の順と、着地したコードの形 | 実装の前の `/kiro-validate-design` |

## 11. 要件の話し合いで決まった事（2026-12-23）

9 節の番号に対応する。残りは設計で決める。

- 1: 足す（要件 3.2）。
- 4: 途中の名指しも新しいシェルの既定の面にする（要件 3.3）。T1 と T2 は満たさないので、T3 か同じ結果になる形を選ぶ。
- 6: 差し替えを頼んだ後の失敗では、名指しと `\s` の既定の面を別名・着せ替えと同じシェルの値にする（要件 3.7）。対応表の「シェル・バルーンの切替の途中で失敗したとき」の行も実物に合わせる（要件 4.6）。
- 7: 同じファイルの `char0.`（`char1.`）を見る。`balloon.defaultsurface` にそろえる。
- 8: 読めない値の記録は、書かれた鍵ごとに 1 件。欄の形は設計で決める。

## 12. 設計の段で確かめた事と決めた事（2026-12-23）

### 調べ方

- 今あるコードへの足し込みなので、軽い調べ（結線の点・依存・危なさ）で済ませた。新しい依存は無く、外の資料は引いていない。
- 使ったスキル: `kiro-spec-design`（手順と審査の関門）、`japanese-writing`（文章の決まり）。
- `ukadoc-survey` の台帳の一貫性のテスト（`--test consistency`）は、この時点で 105 件が全部合格する。ほかのクレートは Linux で組めないので回していない。

### 設計で分かった事

1. **名指しの集合は `resolver.fallback()` から引ける。** `seriko-missing-surface-default` の後は、起動の解決器も `Replace` の解決器も集合を持つ。`on_scope_named` に解決器を渡せば T3 になり、集合の写しは要らない。直すテストの足場は `actor_scope_tests.rs` の `rig()` の 1 つで、同 spec が足す `ActorRig::with_resolver` を使える。
2. **候補も解決器から引く形（S2 の軽い版）は採らない。** スコープ 2 以上では `candidates_of` と `NamingDefaults` の答えが同じになるので、動きの上では足りる。ただし `NamingDefaults` が使われない設定として残るか、27 ファイルの直しになる。隣の設計 2 本も `NamingDefaults` を前提にしている。
3. **頼んだ後の失敗では、途中に名指しされたスコープの面の指令が当てられない。** `committed_held` を作成待ちへ移すのは `settle_after_switch` だけで、失敗の道は通らない。前からの作りで、対応表 383 行に含めて書く。
4. **SSP の測り 3 が外れたときに直す所は、並びの作り方だけではない。** ゴーストの読み直しの戻り先（`frame/attach.rs:298`）は、`initial_surface_id` の番号 1 つから並びを組み直している。並びを 3 つにするなら、ここへ並びを運ぶ必要がある。
5. `split` は、機能 `test-support` の無いビルドでは `switch` の中からしか見えない。窓の側と seriko の側を 1 本で確かめるテストを `areka-runtime` に置くため、`run_switch_phase` と同じ見え方にする。

### まとめ・既存の物の利用・削り

- **まとめ**: 窓の測り・足す窓・戻り先・名指し・`\s` は、どれも「今のシェルの `DefaultSurfaces`」の使い手である。値を `build_shell_assets` の引数 1 つに集め、`ShellWorldSource` がシェルと一緒に運ぶ。
- **既存の物の利用**: 鍵の綴りは `scope_prefixes` と `char_key_scope`、記録の形は `balloon-canon-residue`、番号の集合は `ShellSurfaceFallback` を使う。
- **削り**: `ScopeSources` と `ScopeBuildRequest` の欄、記録の欄 `to`、記録を出さない入口、`SwapBuilt`・`SwapFinish` の新しい欄を置かない。

### 審査の関門

- 機械の検査: 要件の番号は全部、設計の対応表に在る。境界の 4 つの節とファイルの表は埋まっている。設計の部品はどれもファイルの表に載っている。
- 判断の検査で直した所（1 回）: 頼んだ後の失敗が起きる条件に、荷物の世代の食い違いと seriko の停止が抜けていた。表と箇条書きを直した。
- 要件の抜けや食い違いは見つからなかった。
