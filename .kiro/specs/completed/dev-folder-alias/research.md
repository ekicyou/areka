# ギャップ分析: dev-folder-alias

- 実施: 2026-12-07（`/kiro-start` のギャップ分析の段・main 8dfc7a88 の上の作業ブランチ）
- 入力: `requirements.md`（未承認の草案）・`brief.md`（末尾「2026-12-07 棚卸51の再測定」を正とした）・steering（tech と structure の関係する所だけを拾い読み）
- 方針: 決めはせず、選べる形と、それぞれが何を変えるかを示す。議題は末尾の「要件の議論へ渡す論点」にまとめた。

## 1. 要約

- **土台は揃っている。** 探す関数・和の列挙・隠れの記録は `crates/areka-ghost/src/catalog_roots.rs` の `union` 1 本に集まっていて、ゴーストとバルーンの呼び手（起動・切替・メニュー・`\![call,ghost,…]`・インストール・更新・MCP）は約 25 か所すべてが `&BasewareRoots` を渡して呼ぶ。エイリアスを `BasewareRoots` の中に持たせれば、呼び手を変えずに探す順の先頭へ入れられる。
- **いちばん大きい穴は「名前」の扱い。** 動いているゴースト・シェル・バルーンの「フォルダ名」は、目録の `identity.folder` ではなく、多くの所で `dir.file_name()`（フォルダの末尾）から作り直している（約 15 か所）。エイリアスの名前を先のフォルダの末尾と違う名前にできる形にすると、その全部を直す必要があり、その中に `windows` クレートを使うファイル（`ghost_session_handle.rs`）が入る＝ウェーブの約束に当たる。名前を「先のフォルダの末尾と同じ」に縛れば、この穴はほぼ消える。
- **記憶の行は「新しい型つきの鍵（`PersistKey`）」にすると止まる。** `PersistKey` を網羅して `match` する `crates/areka-session/src/alert.rs` が `windows` クレートを使うため。型を付けない名前の読み口を sylphya に足すか、MCP の窓口だけで特別に扱う形が要る。
- **書き込みの守りは前例に乗る。** インストールは「一時の置き場は入れ先にしない」（`RootMark::Temporary` の除外）と同じ形でエイリアスを除けば、置き場の方へ入る。ただし起動中のゴーストへの上書きの宛先（`running_root` が `dir` の 2 つ上を根とみなす）と、シェル・追加ファイルの宛先のゴースト探しは、エイリアスを除くだけでは誤った場所へ書くので、明示の断りが要る。更新は対象 1 つの一周（`run_target`）の頭に断りの腕を 1 本足せば、`OnUpdateFailure`／`OnUpdateOtherFailure` と総括の `NG`・理由の語が今の仕組みのまま出る。
- **規模と危険**: 規模 M（タスク 10〜14 の見込みは brief どおり）。危険 中（隠れの順・名前の縛り・記憶の書ける鍵の方針が新しく、`windows` の約束で取れない形がある）。

## 2. 今の姿（調べた所）

### 2.1 根の並びと和の列挙（`areka-ghost`）

| 物 | 場所 | 中身 |
|---|---|---|
| `RootMark` | `catalog.rs:33` | `Plain`・`UserRoot { from_env }`・`Temporary`。`Copy` の値型。 |
| `BasewareRoot` | `catalog.rs:44` | `dir` と `mark` だけ。`ghost_store()` は `Temporary` ならフォルダそのもの。 |
| `BasewareRoots` | `catalog_roots.rs:17` | `Vec<BasewareRoot>` だけを持つ。`present()`・`ghost_stores()`・`balloon_stores()`・`user_root()`。`PartialEq, Eq, Clone`。 |
| `union` | `catalog_roots.rs:221` | 見つかる根を上から走査し、同じ `fold_key` を隠れとして控え、最後にフォルダ名のバイト順に並べ直す。 |
| `survey`・`list_ghosts`・`list_balloons`・`find_ghost`・`find_balloon` | `catalog_roots.rs:86-143` | どれも `union` の上。 |
| `balloons_for` | `catalog_roots.rs:156` | 「ゴーストの中（`scan_ghost_balloons`）が先 → 根の和」。ゴーストの中が隠した根の項目だけを `hidden` に返す。 |
| `install_root` | `catalog_roots.rs:188` | 一時の置き場を除いた並びを `BasewareRoots::new` で作り直してから探す。 |
| `list_shells`・`list_all_shells` | `catalog.rs:181-205` | `<ゴースト>/shell/` の直下 1 段だけ。引数は `ghost_dir` だけ（根を受けない）。 |
| `fold_key`・`same_folder_name` | `catalog_roots.rs:252-270` | 大文字・小文字を区別しない比べ方の正本。 |

- `catalog.rs` 冒頭の決まり: 「外から一覧と引き当てを得る口は和の部品（`catalog_roots`）だけ」。シェルだけはこの決まりの外（`catalog::list_shells` が公開）。
- `BasewareRoots::new` を呼ぶ本番の所は 6 か所: `roots/resolve.rs:188`（決め）・`boot_config.rs:235`（`--ghost` の一時の置き場を先頭に足す）・`catalog_roots.rs:189`（入れる根）・`install/destination.rs:38`（入れ先）・`crates/areka/src/roots/edit.rs:103,133,170`（置き場の追加・外す・先頭へ）。

### 2.2 並びの決めと環境変数の前例（`areka-session/src/roots`）

- `roots/mod.rs:30` `resolve_roots(app_profile_dir)` が薄い読み口で、`std::env::var_os("AREKA_ROOT")` と記憶（`load_scope(App)` から `PersistKey::BasewareRoots`）を読んで、純粋な `resolve_roots_from(env, memory, exe_dir, user_root)` へ値で渡す。
- `AREKA_ROOT` が在れば記憶は見ない（置き換え・混ぜない）。区切りは `;`（引用符は解かない・`encode_wide` で分ける）。空の項目は控えて飛ばす。相対はカレント基準で絶対化。
- 記憶の値は `|` 区切りの 1 本の文字列（`decode_memory`・`encode_memory`）。空・相対・使えない字（`<>"?*` と制御文字）は理由つきで控える（`RootSkip::Unreadable { reason }`）。
- 控えの記録は `roots/report.rs` が残す（`log_roots`・`log_hidden`）。隠れの記録 `Hidden { kind, folder, hidden, by }` は和の側が返す。
- `resolve.rs` の `std::os::windows::ffi` は標準ライブラリで、`windows` クレートではない。
- `resolve_roots` の呼び手は `crates/areka/src/install/startup.rs:235` の 1 か所（起動の前のインストールと起動の両方が通る）。ここで決まった並びが `BootContext.roots`（`boot_config.rs:173`）になり、以後の全部の呼び手が `ctx.roots` を読む。

### 2.3 記憶の鍵の表（`areka-sylphya`）

- `keytable.rs:123` `KEY_TABLE`。覚える値（`Home::File`）の 12 行は**すべて** `ByName::Refused(FixedWriterOnly)`。名前で書けるのは揮発（`Home::Memory`）の自由な鍵だけ。
- テストがこの方針を固定している: `keytable_tests.rs` の `production_table_has_12_file_rows_and_4_fast_rows`（12 行）と `every_persist_key_canonical_name_hits_a_file_row`（全部の `PersistKey` が `FixedWriterOnly`）。
- 書きの道そのものは、名前で書く書き（`Writer::ByName`）でも `rule_of(...).home == File` ならファイルの層へ積む（`kvs.rs:258 split_write`・`guardian.rs:270`）。**仕組みとしては「名前で書ける覚える値」の行を足せば動く**。止めているのは表の方針だけ。
- 今 `areka.alias.ghost` のような名前を `set_property` で書くと、根 `areka` は `DOTTED_ROOTS` に無く葉も汎用名でないので自由な鍵（揮発）に当たり、**書けたと答えるが再起動で消える**（R1.2 を満たさない）。
- 起動の前の読み `load_scope` は型つきの鍵（`PersistKey`）に戻る名前しか返さない（`persist/mod.rs`）。型を付けない読み口は crate の中（`Store::read_layer`・`store/read.rs:92`）にしか無い。
- `PersistKey` は `Copy` の閉じた列挙。網羅の `match` が `crates/areka-session/src/alert.rs:127`（記憶の失敗の告知の文）にあり、**このファイルは `windows` クレートを使う**（`alert.rs:23`）。sylphya の中の `import.rs:375` も型つきの鍵の並びを持つ。
- 名前で書く書き手のうち、層を選べるのは MCP の `set_property` だけ（`crates/areka/src/mcp/set_property.rs:172`）。ゴーストの台本・SHIORI のホスト要求の書きは `PersistScope::Ghost` 固定（`host_request_sink.rs:75`・`prop_write_queue.rs:104`）。
- `set_property` は宛先のゴーストの問い手の口（`kvs`）で書くので、動いているゴーストが 1 体要る（App の層を選べば App の記憶のファイルへ書く）。読み取りだけの走りでは `Withheld` で答える。
- 点つきの名前の括弧の選択子（`ghostlist(名前)` の形）は使えるが、半角英字を小文字へ畳み、括弧そのものを含む名前は読めない（`key.rs`）。

### 2.4 「フォルダ名」の作り直し（名前の縛りの根拠）

動いている物の名前を目録の `identity.folder` ではなくフォルダの末尾から作る所（本番のコードだけ）:

| 所 | 用途 | `windows` |
|---|---|---|
| `areka-session/src/ghost_session_handle.rs:55` `current_shell_folder` | メニューのシェル枠の印 | **使う（阻害）** |
| `areka-session/src/ghost_seats.rs:74,157` | 席が動いているかの比べ・席の名前 | 使わない |
| `areka-session/src/hooks.rs:59`・`seat_arrival.rs:93` | Reference のゴースト名の倒れ先 | 使わない |
| `areka-session/src/ghost_call.rs:313` | 呼び出しの相手の比べ | 使わない |
| `areka-session/src/boot_resolve.rs:542` `running_folder` | 起動中の印の項目 | 使わない |
| `areka-session/src/boot_seam.rs:129` | 前回のシェル（`LastShell`）の書き込み | 使わない |
| `areka-session/src/reload.rs:400,681` | 読み直しの切替先の名前 | 使わない |
| `areka-ghost/src/runtime.rs:688` | kanade へ渡すシェルのフォルダ名（SHIORI へのイベントの値） | 使わない |
| `areka-runtime/src/shell_balloon_resolve.rs:134` | `lastinstalled` のシェルの比べ | 使わない |
| `areka-runtime/src/assets.rs:564` | バルーンの名前 | 使わない |
| `areka/src/install/destination.rs:70` `running_root` | 起動中のゴーストの宛先 | 使わない |
| `areka/src/update/desk.rs:770` | 更新の対象の名前の倒れ先 | 使わない |

- `LastGhost`（`seat_roster.rs:307`）は `GhostDecision.folder`＝目録の `identity.folder` から書く。`LastShell` は上の `boot_seam.rs` のとおりシェルのフォルダの末尾。

### 2.5 シェルのマウント

- 起動のシェルは名前で運ぶ: `boot_resolve.rs:406 decide_boot_shell(ghost_dir)` が `ghost_dir/shell/<名>/descript.txt` の在否で記憶を確かめ → `runtime_boot.rs:137`／`ghost_session.rs:470` → `areka_ghost::boot_with_balloon(…, shell: Option<&str>, …)`（`runtime.rs:615`）→ `areka_parsers::package::resolve_with_shell(ghost_root, enc, shell)`（`resolve_shell.rs:141`）が `ghost_root.join("shell").join(名)` を作る。名前が無ければ `seriko.defaultsurfacedirectoryname`、それも無ければ `master`。
- 切替の候補は `areka-runtime/src/shell_balloon_resolve.rs:88 shell_candidates(ghost_dir)`（`list_shells` と `list_all_shells` の差で隠しの印）。メニューは `crates/areka/src/menu/shell_frame.rs:42`、更新の `updateother` は `update/desk.rs:737`。切替は候補の `dir` を `set_shell_dir(dir)` で渡す（名前でなくフォルダ）。
- 3 つのシェルの呼び手はどれも根（`roots`）を手元に持っている（`ctx.roots`・`here.roots`・`balloon_candidates(roots, …)` の隣）。

### 2.6 インストール（`crates/areka/src/install`）

- 入れ先は `destination.rs` の `CatalogDestinations`（`areka_nar::InstallRoots` の実装）が「根」を答え、`areka-nar` が `<根>/ghost/<フォルダ>` を組む。`new()` で一時の置き場を `partition` して除き、`BasewareRoots::new(kept)` で作り直す。
- `with_running` は、起動中のゴーストの親が一時の置き場ならその宛先を捨てる。`running_root`（68 行目）は起動中のゴーストの `dir` の **2 つ上を根とみなす**。エイリアスのゴーストが動いていると、そのままでは `D:\repos\emo2` の 2 つ上（`D:\`）を根として `D:\ghost\emo2` へ書く＝守りが要る。
- 起動中のゴーストへの上書き（`judge.rs:79 destination_of` が `RunningGhost`）は、ゴーストを降ろして起動中のゴーストの根へ入れる一周（`overwrite_running`）。`GhostFacts`（`judge.rs:16`）は `roots`・`dir`・`folder`・`running_dir` を持つ。`folder` が `None`（引数で根の外から起こした）なら `Elsewhere` へ倒す前例がある。
- シェル・追加ファイルの宛先のゴーストは `judge_accept` が `ghost.folder` を `target_ghost` に入れ、`areka-nar` が `ghost_root(folder)` で引く。エイリアスを除いた並びで引くと、隠れていた置き場の同じ名前のゴーストへ入れてしまう（別のゴースト）か、`TargetGhostMissing`。
- 失敗の知らせは `procedure.rs:417 fail` が `OnInstallFailure` を Reference0＝正典の語 1 つで送る。語は `judge.rs:87 FailureWord`（`extraction`／`invalid type`／`unsupported`／借りた `fileio`）。
- 読み取りだけの走りは、積む前に断って `info!(readonly_refused)` だけ（`install/mod.rs:91`）。
- 入れた後の切替（`worker.rs:395`）は `find_ghost(roots, folder)` で引く。エイリアスが同じ名前を隠していれば、入れた物ではなくエイリアスへ切り替わる。

### 2.7 ネットワーク更新（`crates/areka/src/update`）

- 対象は `desk.rs:719 resolve` が組む `TargetSpec { kind, dir, name, descript_homeurl }`（`mod.rs:88`）。手元に `here.roots`（`BootContext.roots`）がある。
- 背景のスレッドの `procedure.rs:79 run_order` が対象ごとに `run_target`（215 行目）を回す。`TargetEnd::Failed { word, file }` を返せば、総括（`refs.rs:270 summary_refs`）が自動で `NG`＋語を載せる。失敗のイベント名は `EventNames::for_kind`（ゴースト＝`OnUpdateFailure`、シェル・バルーン＝`OnUpdateOtherFailure`）、Reference は `refs::failure_refs(word, file, Ref34)`（Reference3＝種別・Reference4＝理由）。
- 読み取りだけの断り（`readonly_refusal.rs`）は背景のスレッドへ渡さず、成否の欄が空の `OnUpdateResultEx` → `OnUpdateResult` だけを送る（readonly の SSP の測り）。要件 R8 の形（対象ごとの `OnUpdateFailure(readonly)`＋総括の `NG`）はこれとは別の形で、`run_target` の側に入る。
- 受付（`update/mod.rs` の `submit`）は読み取りだけの断りを背景のスレッドの前で済ませるので、R8.7（readonly を優先・重ねない）は順の上で自然に満たされる。
- 書く前の写し（`worker.rs:290 copy_for_write`）は対象のフォルダが `<exe>\ghost`／`<exe>\balloon` の直下のときだけ写す（`user_root.rs:68 plan_copy`）。エイリアスの先は普通そこに無い。

### 2.8 説明書

- `dist/README.txt`（521 行）に「■ 置き場（ゴーストとバルーンを置くフォルダ）」（200 行目〜）と `AREKA_ROOT`（182 行目）・`--ghost` の一時の置き場（39 行目）・読み取りだけの走りの「書かない物」（96 行目）の節がある。エイリアスの節を足す場所の候補は置き場の節の後。

## 3. 要件と今の資産の対応

| 要件 | 使える物 | 穴（Missing／Unknown／Constraint） |
|---|---|---|
| R1.1–1.3 表の登録・保存・読み返し | `set_property`（App の層）・`kvs`・`Home::File` の書きの道 | **Missing**: 覚える値の行。**Constraint**: 覚える値は全部 `FixedWriterOnly` の方針とそのテスト。**Constraint**: 新しい `PersistKey` は `alert.rs`（`windows`）の網羅 `match` に当たる。 |
| R1.4 名前の照合 | `fold_key`・`same_folder_name` | なし |
| R1.5 メニューを作らない | — | なし |
| R1.6–1.8 行の検査・重複 | `decode_memory` の `RootSkip::Unreadable { reason }`・`has_invalid_chars` | **Missing**: エイリアスの行の読み（新しい純粋な関数）。**Unknown**: 名前と先を分ける字（`=` はフォルダ名に使える）。 |
| R1.9 次の起動から | `resolve_roots` が起動の前に 1 回読む | なし（走行中に効かせるなら Missing） |
| R2 環境変数 | `AREKA_ROOT` の読み口と「在れば記憶を見ない」 | **Missing**: 変数名と書式。 |
| R3 先頭の段・隠す・一覧 | `union`・`Hidden`・`report::log_hidden`・全部の呼び手が `&BasewareRoots` | **Missing**: エイリアスの層。**Constraint**: 名前の作り直し（2.4）。 |
| R3.6 `--ghost <絶対パス>` が勝つ | `Pointed::Path` はフォルダを直に使う | なし（確かめのテストだけ） |
| R3.7 置き場の一覧に載せない | メニューと記憶は `roots()` の並びを読む | 形による（エイリアスを `roots()` の外に置けば 0、`RootMark` に混ぜれば全部の `roots()` の読み手の除外が要る） |
| R4 バルーンの 3 段 | `balloons_for`（ゴーストの中 → 根） | **Missing**: エイリアスの段と順（OPEN QUESTION 1）。`NoBalloon` の条件が狭まる（`boot_config_last_resort_tests.rs`・`ghost_switch_last_resort_tests.rs` の見直し）。 |
| R5 シェルのエイリアス | `list_shells`・`shell_candidates`・`decide_boot_shell`・`resolve_with_shell` | **Missing**: シェルの列挙と起動のマウントにエイリアスを渡す道（名前で運んでいる）。 |
| R6 無い・形が違うを飛ばす | `scan_*` の判定（`master_descript`・`type` の検査） | **Missing**: 1 フォルダを直に検査する口（今は格納フォルダの直下 1 段の走査だけ）。 |
| R7 インストール | 一時の置き場の除外・`FailureWord`・`OnInstallFailure` | **Missing**: 起動中のゴーストの宛先の除外、シェル・追加ファイルの断り、隠れの info。**Unknown**: 断りの語（OPEN QUESTION 6）。 |
| R8 更新 | `run_target`・`TargetEnd::Failed`・`summary_refs`・`EventNames::for_kind` | **Missing**: 断りの腕と、対象がエイリアス由来かの印。**Unknown**: 断りの前に `OnUpdateBegin` を送るか、`homeurl` が無い対象を飛ばすのと断るのとどちらが先か。 |
| R9 記憶・写し | `profile_areka_root`・`plan_copy` | 記憶はそのまま。写しは普通は起きないが、先が `<exe>\ghost` の直下を指すと写す（端の場合）。 |
| R10 説明書 | `dist/README.txt` の置き場の節 | 文を足すだけ |
| R11 決定論テスト | `catalog_roots_*_tests.rs`・`destination_*_tests.rs`・`desk_resolve_tests.rs`・`procedure_test_support.rs`・`resolve_tests.rs` | 兄弟のテストファイルは `areka-ghost` の中では新しいファイルになる＝約束に当たる（下の 5 節）。 |

## 4. 実装の形の候補

### 4.1 エイリアスをどこに持たせるか（探す順の先頭の段）

**案 A: `BasewareRoots` に別の欄として持たせる（`roots()` の並びとは別）**
- `BasewareRoots { roots, aliases }`。`aliases` はゴースト・バルーン・シェルの 3 つの表（型は `catalog_roots.rs` に置く）。
- `union` はエイリアスの層を最初に足してから根を走査する（隠れは今の `Hidden` に載る）。`list_ghosts`・`find_*`・`survey`・`balloons_for` の呼び手は変わらない。
- `roots()` は今のまま＝置き場のメニュー・記憶の `encode_memory`・`plan_copy`・`report::log_roots` は何も変えずにエイリアスを見ない（R3.7）。
- `BasewareRoots::new(Vec)` はエイリアス無しで作る。`install_root` と `CatalogDestinations::new` は作り直しでエイリアスを落とす＝**入れ先からの除外がタダで付く**（R7.1・R7.2）。
- 反面、並びを作り直して `ctx.roots` を置き換える所（`boot_config.rs:235` の一時の置き場・`roots/edit.rs` の 3 つ）はエイリアスを持ち越さないと黙って消える。持ち越す口（例: `with_roots`）を 1 つ用意して 4 か所を通す。
- 項目（`GhostEntry`・`BalloonEntry`）の `root` 欄の値をエイリアスのとき何にするかを決める（入れ先には届かないので、記録と同じ根の判定に使われないことの確かめ）。

**案 B: `RootMark` に `Alias` の腕を足し、エイリアスを根の並びに混ぜる**
- brief の「`RootMark` の新しい腕」の案。`Temporary` と同じく「フォルダそのものが 1 項目」の根として走査する。
- `RootMark` は `Copy` のまま足せる（名前を末尾から作るなら文字列を持たなくてよい）。
- 反面、`roots()` を読む全部の所（`encode_memory`＝**記憶へ置き場として書いてしまう**・メニューの置き場の項目・`user_root()`・`plan_copy`・`roots/edit.rs` の数え方・`report`・`balloon_stores`・`ghost_stores`）で除外を足す必要がある。1 つ漏れるとエイリアスが置き場として覚えられる。`Temporary` の除外が今 10 か所以上に散っているのと同じ道。
- ゴーストのエイリアスとバルーンのエイリアスとシェルのエイリアスで走査が違い、シェルは根の段に乗らない（ゴーストの中の段）。

**案 C: プロセスの大域の表（`OnceLock` 等）を `union` と `list_shells` が読む**
- 呼び手もシグネチャも変わらない。
- 反面、値で受けて判断する今の形（`resolve_roots_from` は値で受ける）に反し、並走するテストで表を差し替えられない（決定論テストが書きにくい）。今の流儀と合わない。

### 4.2 名前の扱い

**案 N1: 名前は先のフォルダの末尾と同じ（違えば飛ばす）**
- 表の行は「名前 → フォルダ」のまま、末尾が名前と `same_folder_name` で一致しない行は warn で飛ばす。
- 2.4 の 15 か所はどれも直さずに済む（`windows` を使う `ghost_session_handle.rs` にも触れない）。`LastShell`・SHIORI へのシェル名も名前と揃う。
- git のリポジトリのフォルダ名と名前を揃える手間が作者に残る（例: `D:\repos\emo2-ghost` は `emo2` として登録できない。`D:\repos\emo2-ghost\emo2` のような 1 段下げで合わせる）。

**案 N2: 名前は表から引かず、先のフォルダの末尾から作る（表はフォルダの並び）**
- N1 と同じく 2.4 は直さない。表の書式が「フォルダの並び」になり、`=` の区切りの曖昧さ（フォルダ名に `=` は使える）と「名前が空・使えない形」（R1.6）の検査がほぼ消える。シェルだけは「ゴーストのフォルダ名」と組にする必要が残る。
- 要件の「名前 → フォルダ」の表の語と、R1.6 の一部を書き直すことになる。

**案 N3: 名前は自由（先の末尾と違ってよい）**
- 要件の字面にいちばん近い。
- 2.4 の 15 か所すべてで「動いている物のフォルダ → エイリアスの名前」の引き直しが要る。その中に `windows` を使う `ghost_session_handle.rs` が入る＝**ウェーブ C36 の約束のもとでは取れない**（`windows-rs-migration` の着地待ち）。`areka-runtime`・`areka-ghost/runtime.rs` にも手が入る。
- 目録の外の `\![change,shell,…]` の受け取り（SHIORI へ返るシェル名）も名前と末尾がずれる。

### 4.3 記憶の行（R1.2 の「再起動の後も保つ」）

**案 M1: 覚える値の行を名前で書けるようにする（`KEY_TABLE` に `Home::File`＋`ByName::Writable` の行を足す）**
- 書きの道は今のままで動く（2.3）。`get_property` の App の層もそのまま読める。
- 変わる方針: 「覚える値はすべて areka の中の決まった書き手だけが書く」が崩れる。`keytable_tests.rs` の 2 本を改める。
- 名前で書く書き手のうち App の層へ届くのは MCP だけ。ゴーストの台本の書き（Ghost の層固定）が同じ名前を書くとゴーストの記憶のファイルへ残る（読まれないゴミ）。層を App に絞る印を表に足すなら、表の型（`ByName`）に新しい腕が要る＝方針の追加。
- 起動の前の読みは、新しい `PersistKey` の腕にすると `alert.rs`（`windows`）の網羅 `match` が壊れる＝**阻害**。型を付けない名前で 1 つの層を読む口（`persist/mod.rs` に `load_scope_raw` の類）を sylphya に足す形なら当たらない。

**案 M2: 鍵は `FixedWriterOnly` のまま、MCP の `set_property` の窓口でエイリアスの名前だけ特別に受け、決まった書き手（`kvs.put`）で App の層へ書く**
- sylphya の方針と表のテストは変わらない。書く時点で絶対パス・名前の形を検査して、MCP の答えに理由を返せる（信頼の境の検査）。
- 反面、`set_property` の「書けるかは鍵の表が決める」（答えの文の正本 `doc/ssp-mcp/areka-tools.md`）に例外が 1 つ入る。`crates/areka/src/mcp/set_property.rs` の断りの答えの作り（表を引き直す）にも分岐が入る。
- 起動の前の読みは M1 と同じく型を付けない読み口が要る（`PersistKey` を足さない限り）。

**案 M3: 鍵の形を 1 行 1 エイリアスにする（`areka.alias.ghost(emo2)` の選択子つき）**
- `set_property` で 1 件ずつ書け、消すときも 1 件。
- 反面、選択子は半角英字を小文字へ畳み、括弧を含むフォルダ名は書けない。R1.8（同じ名前の 2 行）は鍵が一意なので起きない＝要件の書き直し。起動の前の読みは「形に当たる全部の名前」を読む口が要り、M1・M2 より読み口が大きい。

（参考）表を 1 種類 1 本の文字列にする形（`areka.alias.ghost`・`areka.alias.balloon`・`areka.alias.shell`、`|` 区切り）は `areka.baseware.roots` と同じ形で、`|` はパスに使えないので区切りに安全。表を書き換えるたびに全体を書き直す。

### 4.4 シェルのエイリアスを運ぶ道

- **列挙**: `list_shells(ghost_dir)` の代わりに根を受ける口（例: `catalog_roots::shells_for(roots, ghost_dir, include_hidden)`）を足し、3 つの呼び手（メニュー・`shell_candidates`・更新の `updateother`）を移す。`catalog.rs` の「外から一覧を得る口は和の部品だけ」に揃う。`menu,hidden` の判定は今の `scan_shells` の本体を 1 フォルダ用に分けて使う。
- **起動のマウント**: 名前で運んでいる（2.5）ので、次のどれか。
  - S1: `resolve_with_shell` に「シェルの名前 → フォルダ」を引く引数を足す（既定のシェル `master` のエイリアスにも効く）。`GhostBootOptions` に今のゴーストのシェルのエイリアスを持たせて `runtime.rs` から渡す。触る: `resolve_shell.rs`・`areka-ghost/src/runtime.rs`・`GhostBootOptions` を組む所（`runtime_boot.rs`・`ghost_session.rs`）・`decide_boot_shell`・`offline_dump/mod.rs`・`config.rs`・`test_support.rs` の呼び手。
  - S2: `shell: Option<&str>` を「名前かフォルダか」の値に替える。呼び手の全部の型が変わり、既定のシェルのエイリアスは呼び手の側で先に解く必要がある。
- **前回のシェルの確かめ**: `decide_boot_shell` が `ghost_dir/shell/<名>/descript.txt` だけを見るので、エイリアスも見るように直す（`boot_resolve.rs`）。
- **シェルの記憶の置き場**: シェルの層は `<shell>/profile/areka/` なので、エイリアスの先に書く（R9.1 どおり・変更なし）。

### 4.5 書き込みを断る印（「エイリアス由来か」）

- 案 A なら `BasewareRoots` が表を持つので、「このフォルダはエイリアス由来か（エイリアスの先そのもの、またはエイリアスのゴーストのフォルダの下）」を答える関数を `catalog_roots.rs` に 1 本置き、インストール（`GhostFacts.roots`）と更新（`here.roots`）の両方から引ける。項目の型に印の欄を足す必要は無い。
- インストールで要る分岐（`crates/areka/src/install`）:
  - `with_running`（`destination.rs:58`）: 起動中のゴーストがエイリアス由来なら宛先を捨てる（一時の置き場と同じ扱い）＝R7.4 のゴーストの `.nar` は置き場の方へ入る。
  - `destination_of`（`judge.rs:79`）: エイリアス由来のゴーストへの上書きを `RunningGhost` にしない（降ろして入れる一周へ入らない）。
  - シェル・追加ファイルの宛先がエイリアス由来なら、`areka-nar` へ渡す前に断って `OnInstallFailure`（`procedure.rs` の `fail` の道）。
  - 入れた物が同じ名前のエイリアスに隠れるときの info（`install_into` の `install_placed` の隣）。
- 更新で要る分岐（`crates/areka/src/update`）:
  - `TargetSpec` に断りの印を 1 つ足し、`desk.rs` の `target()` で `here.roots` から付ける。
  - `run_target` の頭（`homeurl` の確かめの前か後かは議題）で、印があれば `names.failure` を `failure_refs("readonly", None, tail)` で送り `TargetEnd::Failed { word: "readonly" }` を返す。総括の `NG`・`readonly` は今の `summary_refs` がそのまま作る。通信も写し（`copy_for_write`）も走らない。
  - 新しいファイルを足すなら `readonly_refusal.rs` の隣（`crates/areka` は新しいファイルの制限が無い）。

## 5. ウェーブ C36 の約束との突き合わせ

| 約束 | 当たる所 | 見立て |
|---|---|---|
| `windows` クレートを使うファイルに触らない | `ghost_session_handle.rs`（名前を自由にする案 N3 のとき）・`alert.rs`（新しい `PersistKey` の腕を足すとき）・`main.rs`・`install/pick.rs` | **N3 と「`PersistKey` を足す形」は阻害**。N1／N2 と「型を付けない読み口」なら当たらない。`main.rs`・`pick.rs` はどの案でも触らない見込み。 |
| `Cargo.toml`・`Cargo.lock` に触らない | — | どの案も依存を足さない（環境変数は `std::env`・パスは `std::path`）。 |
| `areka-ghost` に新しいファイルを足さない | 表の型・和の層・シェルの列挙・1 フォルダの検査は `catalog_roots.rs`（301 行）と `catalog.rs`（499 行）の中に収まる | **テストの兄弟ファイル**（`catalog_roots_alias_tests.rs` の類）は新しいファイルになる。今の兄弟（`catalog_roots_tests.rs`・`catalog_roots_ghost_balloon_tests.rs`・`catalog_roots_temporary_tests.rs`）へ足す形なら当たらない。 |
| `areka-runtime` に新しいファイルを足さない | `shell_balloon_resolve.rs` の `shell_candidates` に根を渡す編集だけ | 当たらない。 |
| `dist/README.txt` は自分の行だけ | 置き場の節の後に節を足す | 当たらない。 |
| 1,000 行 | `update/desk.rs` 819・`boot_config.rs` 807・`areka-ghost/src/runtime.rs` 871・`reload.rs` 834 | 足すのは数十行の見込みで超えない。`catalog_roots.rs` は表の型と層で 150〜250 行増える見込み。 |

- 重なり（brief の再測定）: `master-folder-resolve`（`boot_resolve.rs`・`update/desk.rs`）・`config-parse-diagnostics`（`catalog.rs`・`package/`）。S1 は `package/resolve_shell.rs` に手が入るので `config-parse-diagnostics` と同じファイルになる。

## 6. 規模と危険

- **規模: M**（3〜7 日相当・タスク 10〜14）。案 A＋N1（または N2）＋M1／M2＋S1 の組で、触るファイルは brief の一覧に `install/judge.rs`・`install/procedure.rs`・`update/procedure.rs`・`update/mod.rs`・`menu/shell_frame.rs`・`shell_balloon_resolve.rs`・`areka-ghost/src/runtime.rs`・`runtime_boot.rs`・`ghost_session.rs`・`roots/edit.rs`・`persist/mod.rs` が加わる（どれも `windows` を使わない）。
- **危険: 中**。理由: (1) 並びを作り直す所でエイリアスを落とす漏れが黙って起きうる（案 A）、または置き場として記憶へ書く漏れ（案 B）。(2) 覚える値を名前で書ける方針の変更（M1）。(3) 起動中のゴーストへの上書きの宛先が `dir` の 2 つ上を根とみなす前提が、エイリアスでは作業ツリーの外へ書く形になる＝守りの漏れが利用者のデータに触れる。

## 7. 設計の段へ持ち越す調べ（Research Needed）

1. エイリアスの項目の `GhostEntry.root`／`BalloonEntry.root` に入れる値と、その値を読む所（`mcp/resolve.rs:226` のパスでの照合・`listed_name`）での見え方。
2. シェルのエイリアスを起動のマウントへ運ぶ道（S1／S2）と、読み直し（`reload.rs`）・切替（`shell_balloon_switch.rs`）・オフラインの書き出し（`offline_dump`）での同じ道。
3. 型を付けない名前で 1 つの層を読む口を sylphya に足すときの形（`load_scope` と同じ「層の root が無ければ空」の縮退・取り込み `import.rs` を通るか）。
4. 更新の断りで、`OnUpdateProcessExec`（メニューからのとき）と `OnUpdate(Other)Begin` を送るか。SSP の readonly の測りは何も送らないが、R8 の形は SSP に無い組み合わせ。ukadoc の「ネットワーク更新イベントの発生順序」で `Failure` の前に `Begin` が要るかを引き直す。
5. 入れた後の切替（`worker.rs:395` の `find_ghost`）が、同じ名前のエイリアスへ切り替わることの扱い（R7.3 の「隠れている」の記録だけでよいか）。
6. `plan_copy` の端の場合（エイリアスの先が `<exe>\ghost\<名>` そのもの）を断るか。
7. `doc/ssp-mcp/areka-tools.md` の `set_property` の答えの表（書ける名前の説明）を直す要があるか（説明書の範囲は R10 で `dist/README.txt` だけ）。

## 8. 要件の議論へ渡す論点

1. **名前の縛り**（新しい論点・最重要）: エイリアスの名前を先のフォルダの末尾と同じに縛るか（N1）、表をフォルダの並びにして名前を末尾から作るか（N2）、自由にするか（N3）。N3 は動いている物の名前を末尾から作る 15 か所の直しが要り、その 1 つが `windows` を使うファイル＝この spec の約束のもとでは取れない。N1／N2 なら直しは要らない。推奨の材料: N1 は要件の「名前 → フォルダ」の語を保ち、N2 は書式の曖昧さ（`=`）と R1.6 の検査がほぼ消える。
2. **記憶の行の方針**（新しい論点）: 覚える値の行を名前で書けるようにする（M1・鍵の表の方針とそのテストが変わる）か、MCP の窓口だけで特別に受けて決まった書き手で書く（M2・`set_property` の「表が決める」に例外）か。どちらも起動の前の読みは「型を付けない読み口」を sylphya に足す（新しい `PersistKey` は `alert.rs` の `windows` に当たる）。
3. **表の書式**: 1 種類 1 本の文字列（`|` 区切り・`areka.baseware.roots` と同じ）か、1 行 1 エイリアスの鍵（選択子つき・括弧の名前は書けない・R1.8 は起きない）か。名前と先の区切りの字。
4. **エイリアスの層の持たせ方**: `BasewareRoots` の別の欄（案 A・`roots()` を読む所は無変更・作り直す 4 か所で持ち越しが要る）か、`RootMark` の新しい腕（案 B・`roots()` を読む全部の所で除外が要る）か。
5. **バルーンの 3 段の順**（OPEN QUESTION 1）: エイリアスをゴーストの中より上に置く（要件の前提）か下に置くか。どちらも `balloons_for` の数行の違いで、`NoBalloon` の最後の段のテスト 2 本の見直しは同じ。
6. **環境変数の名前と、記憶との合わせ方**（OPEN QUESTION 2）: 3 種類で 3 本か 1 本か。`AREKA_ROOT` と同じ「在れば記憶を見ない」（種類ごとか、全体でか）。
7. **走行中の書き込みを効かせる時**（OPEN QUESTION 3）: 次の起動から（今の並びの決めは起動の前に 1 回）か、走行中にも効かせるか（`ctx.roots` の置き換えと一覧の作り直しが要る）。
8. **先の形**（OPEN QUESTION 4）: 絶対パスだけか、相対を何か基準で解くか（`AREKA_ROOT` は相対をカレント基準で絶対化・記憶は相対を断る＝前例が 2 通り）。
9. **更新の断りの語と順**（OPEN QUESTION 5）: `readonly` を採るか。断りの前に `OnUpdate(Other)Begin` を送るか。`homeurl` が無い対象（今は黙って飛ばす）とどちらを先に判断するか。
10. **インストールの断りの語**（OPEN QUESTION 6）: シェル・追加ファイルをエイリアスのゴーストへ入れるときの `OnInstallFailure` の Reference0。今の語は `extraction`／`invalid type`／`unsupported`／借りた `fileio`。
11. **起動中のエイリアスのゴーストと同じ名前のゴーストの `.nar`**: 置き場の方へ入れた後、入れた物へ切り替える道（入れた直後の切替・`lastinstalled`）がエイリアスへ当たる。入れた物は隠れたままでよいか（要件 R7.3 の記録だけ）。
12. **メニューの「ネットワーク更新」**: エイリアスのゴーストのときに選べる形のまま（押すと失敗が知らされる）か、選べない形にするか（要件は触れていない・`can_update` の数行）。

**要件の議論の結果（2026-12-07・全議題を推奨案で確定）**: 1＝表は作業フォルダの並びで名前はその末尾（N2）・2＝MCP の `set_property` の受け口でエイリアスの鍵だけを受ける（M2）・5＝エイリアス → ゴーストの中 → 置き場・6＝環境変数は種類ごとに 3 本で記憶と混ぜず置き換え・7＝次の起動から・8＝絶対パスだけ・9＝`readonly`・10＝`OnInstallFailure` の Reference0＝`unsupported`・11＝隠れたままで info・12＝メニューの更新は選べるまま。表の持たせ方（4）と書式（3）は設計の段で決める。

---

# 設計の段の調べと決め（2026-12-07・`kiro-spec-design -y`）

## Summary
- **Feature**: `dev-folder-alias`
- **Discovery Scope**: Extension（既存の根の並び・和の列挙・インストール・更新・MCP の受け口への足し算）。調べは light（外の依存の追加なし）。
- **使った手引き**: `kiro-spec-design` の `design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`、steering の `structure.md`（兄弟テスト・1,000 行）・`logging.md`（`event` の構造化欄）。領域のスキル（UI・アクセシビリティ）は当たらない。
- **Key Findings**:
  - 鍵の表の行が無い名前は、決まった書き手（`Kvs::put`）で書いても住み場所が揮発（自由な鍵）になり、ファイルに残らない（`kvs.rs` の `split_write` は書き手に関わらず `rule_of(...).home` で振り分ける）。ギャップ分析の案 M2 の「`kvs.put` で App の層へ書く」は、鍵の表に `Home::File` の行が在ることが前提になる。
  - シェルのマウントは 5 か所が名前で運ぶ（起動の決め・SHIORI の組み直し・読み直し・切替・配置）。うち `switch_assets.rs`（`windows` を使う）と `current_shell_folder`（`ghost_session_handle.rs`・同）は触れない。どれも最後は `resolve_with_shell` の `shell: Option<&str>` を素通しするので、その欄に絶対パスを入れる約束 1 つで全部に届く。
  - `offline_dump/mod.rs` は `windows` を使う（COM の初期化）。`shell_candidates(ghost_dir)` の形はそのために残す。

## Research Log

### 鍵の表と書きの道（`areka-sylphya`）
- **Sources**: `keytable.rs`（`file()`＝`Home::File`＋`FixedWriterOnly`・`rule_of` の見つけ方）・`kvs.rs`（`Kvs::set`＝名前の書き手・`Kvs::put`＝決まった書き手・`split_write`）・`persist/mod.rs`（`load_scope` は `PersistKey` に戻る名前だけ）・`keytable_tests.rs`（ファイルの行の数 12 と、全部の `PersistKey` が `FixedWriterOnly` の行に当たること）。
- **Findings**: 行を足せば、`get_property`（`resolve_dotted_str`）も App の層を読み返せ、ゴーストの台本・SHIORI の名前の書きは今の断りで止まる。方針（ファイルの行は全部 `FixedWriterOnly`）は崩れない。変わるのは行の数のテスト 1 本。
- **Implications**: 決め D3。行の数のテストの扱いは議題（設計書の OPEN QUESTION 1）。

### シェルの名前の流れ
- **Sources**: `resolve_shell.rs:141`・`areka-ghost/src/runtime.rs:615,688`・`areka-runtime/src/assets.rs:372`・`switch_assets.rs:48,206-259`・`areka-placement/src/source.rs:143`・`ghost_session.rs:129,177`・`ghost_session_runtime.rs:113,157`・`reload.rs:705-709`・`shell_balloon_switch.rs:138,335`。
- **Findings**: `SwitchBuildRequest::Shell { folder }` の `folder` は `switch_assets.rs` の中で `load_descript_source_for_shell` と `build_shell_assets_with_limits` へ素通しされ、表示も `ghost_root.join("shell").join(folder)`（絶対パスならそのまま）。kanade のシェル名と `LastShell` はシェルのフォルダの末尾から作られる。
- **Implications**: 決め D6。欄を作る 4 か所（`decide_boot_shell`・SHIORI の組み直し・`reload_names`・切替の依頼）で名前をエイリアスの先へ引き直す。

### ネットワーク更新の順（ukadoc）
- **Sources**: ukadoc「ネットワーク更新イベントの発生順序」（`https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#caption_updateorder`）。
- **Findings**: メニューからの更新の順は `OnUpdateProcessExec` → `OnUpdateBegin` → `OnUpdateReady`（更新ファイルがあるときだけ）→ …。途中の失敗は「その時点で OnUpdateFailure が発生して終了する」。自動更新だけは確認前の失敗で Begin も Failure も送らないが、areka の更新の理由は `manual`・`script` の 2 つだけ（`update/mod.rs` の `UpdateReason`）で当たらない。ゴースト以外は `OnUpdateOther〜` に置き換わり順は同じ。
- **Implications**: 断りは `OnUpdate(Other)Begin` → `OnUpdate(Other)Failure(readonly)`。`OnUpdateReady` 以降と通信は無い。断りの判断は `homeurl` の確かめの前（議題 4）。

### インストールの宛先と判断
- **Sources**: `install/destination.rs`（`CatalogDestinations::new` が並びを `BasewareRoots::new(kept)` で作り直す・`with_running`・`running_root` は起動中のゴーストの 2 つ上を根とみなす）・`judge.rs`（`GhostFacts.roots` は `ctx.roots` の写し＝エイリアスを含む・`destination_of`）・`procedure.rs`（`fail()` は `error!` を残す）・`install/desk.rs:567 ghost_facts`。
- **Findings**: `GhostFacts` に欄を足さずに、`is_alias_origin(&facts.roots, &facts.dir)` で判断できる（綴りの比べだけ＝`judge.rs` の「fs を読まない」を保つ）。断りは意図したものなので `fail()` の `error!` でなく warn にする。
- **Implications**: 決め D9。

### `windows` クレートの使用の確かめ
- 正規表現 `(^|[^_:A-Za-z0-9])windows(_core|_numerics)?::` で、設計書の File Structure Plan の全ファイルが 0 件。単語 `windows` の素朴な grep は `seat_windows`・`std::os::windows` に当たるので、この正規表現で見る。使うファイル（触らない）: `ghost_session_handle.rs`・`alert.rs`・`switch_assets.rs`・`offline_dump/mod.rs`・`install/pick.rs`。

## Architecture Pattern Evaluation

| 案 | 中身 | 強み | 危険 | 採否 |
|---|---|---|---|---|
| A: `BasewareRoots` の別の欄 | 層を並びと別に持つ | `roots()` の読み手は無変更・入れ先から落ちるのがタダ | 作り直す 4 か所で持ち越しの漏れ | **採る**（`with_roots` で持ち越す） |
| B: `RootMark` の新しい腕 | 層を並びに混ぜる | 型の足し算が小さい | `roots()` の読み手全部に除外・漏れると記憶に置き場として書く | 採らない |
| C: プロセスの大域の表 | 呼び手もシグネチャも不変 | 変更が最小 | 値で受けて判断する流儀に反する・並走テストで差し替えられない | 採らない |

## Design Decisions

### Decision D1: 層の持たせ方
- **Selected**: 案 A。`BasewareRoots { roots, aliases }`・`with_aliases`・`aliases`・`with_roots`。持ち越すのは `boot_config.rs:235` と `roots/edit.rs` の 3 か所、落とすのは `install_root` と `CatalogDestinations::new`（意図して落とす）。
- **Rationale**: 3.7（置き場の一覧に載せない）と 7.1・7.2（入れ先にしない）が構造で満たされる。

### Decision D2: 表の書式
- **Selected**: 種類ごとに 1 本の文字列・`|` 区切り（`areka.baseware.roots` と同じ）。シェルは `<ゴーストのフォルダ名>><フォルダ>`。環境変数も同じ書式。
- **Alternatives**: 1 行 1 鍵（選択子つき）＝括弧の名前が書けず、起動の前の読みが「形に当たる全部の名前」を要る。環境変数だけ `;`＝フォルダ名の `;` を取りこぼす。
- **Follow-up**: 議題 2・3。

### Decision D3: 記憶の鍵と受け口
- **Selected**: `KEY_TABLE` に `file("areka.alias.{ghost,balloon,shell}")` の 3 行（`FixedWriterOnly`）。MCP の `set_property` は App の層でこの 3 行に当たる名前だけを受け口で引き取り、検査してから `Kvs::put`。起動の前は `load_scope_raw`（型を付けない読み口）で読む。
- **Rationale**: 要件の議論の決め（受け口でエイリアスの鍵だけを受け、鍵の表の方針は変えない）を、書きの道が実際にファイルへ届く形で満たす唯一の小さい形。行を足さないと `get_property` の読み返しと書きの両方に番人の外の特別扱いが要る。
- **Trade-offs**: 行の数のテストが 12 → 15（議題 1）。

### Decision D4: 表の読みと検査の置き場
- **Selected**: 書式の読み（純粋）は `areka-session/src/roots/alias.rs`（新しいファイル・`areka-session` は新しいファイルの制限が無い）、環境変数と記憶の薄い読みは `roots/mod.rs`、先の在否と形の検査（fs）は `areka-ghost` の `vet_aliases`（目録の判定を持つ crate）。起動の 1 回だけ検査と記録を行い、和の呼び出しのたびには warn を出さない。

### Decision D5: シェルのマウントの欄
- **Selected**: `resolve_with_shell` のシェルの欄が絶対パスならそのフォルダを使う。名前 → エイリアスの先は `shell_alias_dir` 1 本で引き、欄を作る 4 か所で使う。既定のシェル名は `default_shell_folder` を公開して同じ規則で引く。
- **Alternatives**: `resolve_with_shell` に表を渡す引数を足す（呼び手約 15 か所・テストの fixture も変わる）。名前と先の 2 値の型へ替える（S2・`switch_assets.rs` の型が変わる＝`windows` の約束に当たる）。

### Decision D6: バルーンの 3 段とシェルの並べ方
- **Selected**: `balloons_for` は「ゴーストの中（エイリアスに隠れる）→ 和（エイリアスを含む）」。シェルはエイリアスとゴーストの下を合わせてフォルダ名の順。印は付けない。

### Decision D7: 「エイリアス由来か」と書き込みの断り
- **Selected**: `is_alias_origin(roots, dir)`（綴りの比べ）。インストールは `destination_of` の腕・照合の直後の断り（warn＋`OnInstallFailure(unsupported)`）・`with_running` の除外。更新は `TargetSpec.alias` と `run_target` の頭の腕（info＋`Begin`→`Failure(readonly)`）。
- **Follow-up**: 置き場の直下を指すエイリアスは `inside_root` で飛ばす（議題 5）。

## 合成（synthesis）の結果
- **一般化**: ゴースト・バルーン・シェルの 3 種類を `AliasKind` 1 つと `ALIAS_SPECS` の表 1 つで扱う（鍵・環境変数・記録の欄が同じ形）。「書き込まない」はインストール・更新・写しで同じ判断 `is_alias_origin` 1 本。
- **作るか採るか**: 外の物で解く問題は無い（パスの比べ・環境変数・既存の記憶）。新しい依存なし。
- **簡素化**: 層の項目に「エイリアス由来」の欄を足さない（判断は並びから引く）。`GhostFacts` に欄を足さない。走行中の差し替え・見張りの仕組みは作らない。`offline_dump` は対象にしない。

## Risks & Mitigations
- 並びを作り直す所が増えて `BasewareRoots::new` を使うとエイリアスが落ちる — `with_roots` を用意し、Revalidation Triggers に書く。決定論テストで `--ghost` と置き場の変更の後も層が残ることを固める。
- `switch_assets.rs` がシェルの欄の値を別の用途に使うようになると、絶対パスが漏れる — 切替の依頼の決定論テストで欄の値を固める。
- 鍵の表の行の数のテストを改めることが「方針のテストを変えない」の決めと食い違わないか — 議題 1 として開発者に確かめる。

**設計の議論の結果（2026-12-07・全設計議題を推奨案で確定）**: 検証の重大な指摘 2 件を取り込んだ＝(1) 起動の `vet_aliases` で先の実体（`canonicalize`）と置き場の項目の実体を比べ、同じ・下・上に当たるエイリアスを `inside_root` で飛ばす（要件 6.7 を追加）。(2) 入れ先は `without_aliases()` で作る（`BasewareRoots::new` の暗黙の落としに頼らない）。ほかは下書きの前提どおり（鍵の表の数 12 → 15・区切り `|`・シェルは `ゴースト>フォルダ`・Begin → Failure(readonly) を homeurl の前・書く時点の検査・環境変数のあいだは断る・`areka-tools.md` ⑻ に 3 行・一覧の並べ方）。
