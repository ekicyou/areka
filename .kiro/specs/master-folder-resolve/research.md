# ギャップ分析: master-folder-resolve

- 測った日とコミット: 2026-12-23・`1a6b032`
- 調べ方: コードと文書を読み、検索した。検体の書庫は一覧と `descript.txt` を読んだ。**ビルドもテストも走らせていない**。
- §8 の指摘（R1〜R9）は、2026-12-23 の要件の討議で要件に反映した。新しい置き場の条件は §4.2 の c（`type,ghost` を必須にする）、入れ物の中の `ghost\`・`shell\` は断る、に決まった。§9 の 10 件は設計で決めた（§11）。
- §1〜§10 はギャップ分析のときの記録で、案と、推す案の理由だけを書く。決めたことは §11 と `design.md` にある。

## 1. 要約

- master を組む箇所は、本番のコードで 13 か所・11 ファイル。要件の数と合う。ほかに、組んだ master を受け取って使う箇所と、`ghost_root` だけを受け取って毎回 master を組み直す箇所がある。
- master から上がって入れ物を求める箇所は、本番のコードに 2 か所だけある。要件の表と合う。ほかの「2 つ上」は、入れ物から根へ上がるもので、master の置き場に左右されない。
- 解く関数の置き場は `areka-parsers` が合う。13 か所を持つ 4 crate（`areka-parsers`・`areka-ghost`・`areka-session`・`areka`）のすべてから届き、ファイルを読む処理も同じファイルにもうある。
- いちばん大きい不足は、**動いているゴーストの master を持ち回る仕組み**である。今は入れ物のパスだけを持ち回り、使うたびに `ghost\master` を足す。今までは足すだけなので食い違わなかったが、足す代わりに「在るほうを選ぶ」と、読む時刻によって答えが変わる。要件 3.8・4.3 は、呼び手を関数に寄せるだけでは満たせない。
- 見分けの条件を `master\descript.txt` の有無だけにすると、要件 2.4 に書かれたもののほかにも、ゴーストでないフォルダがゴーストに見える（4.2）。
- 規模は M（3〜7 日）、危険度は中。

## 2. いまのコード

### 2.1 master を組む箇所（本番・13 か所）

「席」は、動いているゴーストについて呼ばれる箇所を指す。

| 場所 | 使い道 | 呼ばれるとき |
|---|---|---|
| `crates/areka-parsers/src/package/resolve_shell.rs:34` `shiori_dir` | マウント・名前・既定のシェル | 起動の前・起動・席 |
| `crates/areka-ghost/src/catalog.rs:476` `master_descript` | ゴーストかの見分け・素性・`icon`・`sakura.name`・`install.accept`・既定のバルーン | 目録・起動の前・席 |
| `crates/areka-ghost/src/shell_id.rs:68` `shell_memory_root` | 最上位のシェルの記憶 | 起動・席（シェルの切り替え） |
| `crates/areka-session/src/boot_config.rs:284` | 前回きれいに終わらなかったゴーストの名前 | 起動の前 |
| `crates/areka-session/src/boot_resolve.rs:411` `ghost_roots` | 最後のシェル・バルーンの記憶 | 起動の前 |
| `crates/areka-session/src/boot_resolve.rs:606` `running_name` | 動いているゴーストの名前 | 席（読み直し・同じフォルダへの切り替え） |
| `crates/areka-session/src/write_failure.rs:164` `check_boot_dirs` | 記憶の置き場に書けるかの確かめ | 起動の前（`crates/areka/src/main.rs:176`） |
| `crates/areka-session/src/reload.rs:730` | 読めなかったファイルの記録 | 席 |
| `crates/areka-session/src/readme/opener.rs:196` `runner_of` | 説明書のリンクなどを開くときの置き場 | 席 |
| `crates/areka/src/menu/readme_window.rs:154` | `readme.charset` の読み | 席 |
| `crates/areka/src/reactor/icon_image.rs:21` | 通知領域のアイコン | 席 |
| `crates/areka/src/update/desk.rs:536` `can_update` | 更新を選べるか | 席（メニューを開くたび） |
| `crates/areka/src/update/desk.rs:780` `target` | 更新の対象の `homeurl` と名前 | 席 |

`shiori_dir` を呼ぶだけの本番の箇所が、ほかに 2 つある。`crates/areka-placement/src/persist.rs:302`（位置などの記憶の先読み）と `crates/areka-runtime/src/assets.rs:484`（合成の色空間）である。`shiori_dir` を選ぶ関数に替えれば、この 2 つは書き換えずに新しい置き場を読む。

### 2.2 master を受け取って使う箇所（置き場を決めない）

マウントの結果 `MountModel.shiori.dir`（`crates/areka-parsers/src/package/model.rs:111`）か、引数のフォルダを使う。どれも段数を仮定しない。

- SHIORI の読み込み: `crates/areka-ghost/src/shiori_wiring.rs:149`、DLL の選び `crates/areka-shiori-client/src/helper_select.rs:200`。
- ゴーストの記憶の根: `crates/areka-ghost/src/runtime.rs:663`。
- 問い合わせ元の印（`AskerId`）: `crates/areka-ghost/src/sylphya_wiring.rs:111`。master のパスの文字列をそのまま使う。使う側（`runtime.rs:292`・`:690`、`crates/areka/src/install/names.rs:78`、`settings/apply.rs:93`、`mcp/get_property.rs:41`）はどれも動いている実行系の `mount()` から作るので、選び直しは起きない。
- マウスカーソルと箱のフォント: `crates/areka-runtime/src/assets.rs:428`・`:450`。
- 配置の値: `crates/areka-placement/src/source.rs:149`。
- 台本の相対パス: `crates/areka-sakura/src/talk_path.rs`。`GhostPlace { master, root }`（`crates/areka-talk/src/meta.rs:54`）の 2 つを別々に受け取るので、値が正しければそのまま動く。

### 2.3 master から入れ物へ上がる箇所（2 か所）

| 場所 | 新しい置き場で起きること |
|---|---|
| `crates/areka-ghost/src/config.rs:53`〜`:55` `ghost_root`（`ancestors().nth(2)`） | 入れ物が `<根>\ghost` になる。`name` の無いゴーストの記録の名前（`listed_ghost_name`）と、`GhostPlace.root`（`:77`）が違うフォルダを指す |
| `crates/areka-ghost/src/shiori_wiring.rs:353` `ghost_label` | SHIORI の記録の `ghost` 欄が、どのゴーストでも `ghost` という名前になる |

- `MountModel` は入れ物のパスを持たない。`resolve_with_shell` は引数で受け取っているので、欄を 1 つ足せば `config.rs` は上がらずに済む。`MountModel` と `ShioriMount` は `#[non_exhaustive]` で、組む所は `resolve_shell.rs` だけなので、欄を足しても呼び手は壊れない（分解の `validation_tests.rs:121` は同じ crate の中なので確かめる）。
- `real_connect`（`shiori_wiring.rs:132`）は `ShioriMount` だけを受け取る。名前か入れ物を渡すには、引数を足すか、`ShioriMount` に持たせる。引数を足すと、結合テストの 5 か所ほどの呼び出しも直す。

次は入れ物から根へ上がるもので、対象にならない: `crates/areka/src/install/destination.rs:85`・`:199`・`:328`、`install/procedure.rs:511`、`crates/areka-session/src/shell_memory.rs:24`、`roots/user_root.rs:78`、`boot_config.rs:450`。

### 2.4 決め打ちの文言・テスト・道具

- 画面と記録の文言: `crates/areka-session/src/alert.rs:95`（告知。`alert_tests.rs:131`・`:151` が全文を固定）、`boot_config.rs:447`（`--ghost`）、`resolve_shell.rs:177`（`shiori の値が ghost/master の外を指す`）。3 つ目は要件に無い。
- doc コメント: 本番のコードに約 60 行。働きには関わらない。`meta.rs:57` の「ghost/master の 2 つ上」のように、変更後は誤りになる行がある。
- テスト: `ghost/master` を名指すテストのファイルは約 160 本。ほとんどは今までの置き場の足場を作るだけで、直さずに回帰の確かめに使える。
- 開発の道具: `crates/pilot/examples/shiori-host-32/sample_support.rs:18`・`tools/package.ps1:155`・`:368`・`tools/perf/invoke-perf-run.ps1:601`・`invoke-perf-run.procs.ps1:185`・`:308`・`tools/perf/talk-rig.ps1:63`。どれも今までの置き場の検体を指すので、要件の対象外のまま動く。`crates/sample-ghost-kit/src/` に出るのは doc コメントだけである。
- MCP: `crates/areka/src/mcp/resolve.rs:62`・`:89` は入れ物のパスを返し、master を組まない。
- `crates/areka-shiori-host` と IPC に置き場の決め打ちは無い。brief が数えた `shiori-abi` という crate は、今は無い。

### 2.5 消す処理・写す処理

- ゴーストを丸ごと消す（アンインストールする）機能は無い。`uninstall` という名前は通知領域のアイコンの片付けだけである（`crates/areka-reactor/src/reactor_thread/tray.rs:762`）。
- 更新の `delete.txt`（`crates/areka-update/src/delete.rs`）と、インストールの退避・入れ替え（`crates/areka-nar/src/install.rs`）は、入れ物からの相対パスで働く。
- 同梱のゴーストを利用者ごとの置き場へ写す処理（`crates/areka-user-data/src/copy.rs`）は、木を丸ごと写す。
- どれも置き場を仮定しないので、変更は要らない。

### 2.6 SHIORI・SAORI・ファイルを扱う台本

- areka が SHIORI へ渡すのは、master の絶対パス 1 つだけである（`helper_load_dir`、`shiori_wiring.rs`）。入れ物のパスは渡さない。
- SAORI を読むコードは areka に無い。SAORI は SHIORI が読む。湊の文書は、SAORI のパスを「ghost/master からの相対パス」とし、`..` を断ると書く。master ごと移すなら変わらない。
- `\![open,…]` と `\j[file:///…]` は、`GhostPlace.master` からだけ探す（`readme/opener.rs:368`）。`icon` は master → 入れ物の順（`icon_image.rs:24`）。`\![open,explorer,種類,名前]` は目録と入れ物のパスを使う。
- 辞書や台本に作者が `..\..\shell\…` のように書いた相対パスは、置き場を移すと 1 段ずれる。areka からは直せない。作者向けの文書に書く候補になる。
- 作者の道具は今までの置き場を前提にする。pasta の VS Code 拡張は「`descript.txt` を持つ `ghost/master`」を探し（pasta のマニュアル「どの操作でも先に起きること」）、`pasta_check` の書庫の説明も `ghost/master/` だけを書く（`.claude/skills/pasta-check/references/nar-spec.md`）。新しい置き場では、VS Code からゴーストを特定できない見込みである（試していない）。

## 3. どこに解く関数を置くか

| crate | 届く範囲 | 評価 |
|---|---|---|
| `areka-parsers` | `areka-ghost`・`areka-session`・`areka`・`areka-placement`・`areka-runtime`・`areka-nar` がもう依存する。自分は areka のどの crate にも依存しない | 依存を足さずに全部の呼び手が使える。`shiori_dir` と `std::fs::read` が同じファイルにあるので、有無の確かめを足しても層の決まりは変わらない |
| `areka-ghost` | `areka-parsers` から使えない | `resolve_with_shell` が別の決まりを持つことになり、決まりが 2 つに割れる |
| 新しい crate | どこからでも使える | 関数 2〜3 個のために crate を足す理由が無い |

純粋な選び（2 つの置き場の状態 → 選んだ置き場と理由）と、ファイルシステムの読みは分けられる。先例は `talk_path::resolve` と `resolve_in`（有無の確かめを引数で受け取る）である。要件 9.1 の 9 通りは、純粋な側で固定できる。

## 4. 働きの詰め

### 4.1 1 回だけ解いて持ち回るか、使うたびに解くか

> 今の形: `hooks.rs` は無い。シェルの切り替えの置き場は `areka-runtime/src/frame/switch.rs` の `set_shell_dir` が `shell_memory::layer_root` で決める。

> 今の形: `ConfigInputs`・`BalloonRoute` は `areka-interface/src/seat_current.rs`、`BootContext` は `boot_context.rs`。

今は、起動の 1 回で少なくとも次の場面が別々に master を組む: 目録 → 記憶の先読み → 書けるかの確かめ → 配置の準備 → 位置の記憶 → 資産 → 実行系の起動。動き始めた後は、実行系の `mount().shiori.dir` が最初の値を持ち続けるが、2.1 の「席」の箇所はそれを使わずに組み直す。

使うたびに解くと、動いている間に `master\descript.txt` が増えたとき、次の食い違いが起きる。

| 操作 | 動いている実行系 | 解き直した側 |
|---|---|---|
| シェルの切り替え（最上位のシェル） | ゴーストの記憶は古い master | シェルの記憶は新しい master（`crates/areka-session/src/hooks.rs:76` → `shell_memory_root`） |
| シェルの切り替え | 位置の記憶を古い master へ書く | 新しい master から読む（`crates/areka-runtime/src/switch_assets.rs:287`）。保存した位置が戻らない |
| `\![reload,descript]` | SHIORI は古い master | 名前は新しい master（`reload.rs:722`） |
| 説明書・アイコン・更新 | 古い master | 新しい master |
| 書庫の `accept` の照合 | 古い master | 新しい master（`crates/areka/src/install/worker.rs:263`） |

増えるきっかけは、手での書き換え、開発中のエイリアス、ネットワーク更新、追加ファイルの書庫の 4 つである。`\![reload,ghost]` と更新の後の読み直しは、ゴーストを起こし直すので（`reload.rs:362` の `start_switch`）、そこで選び直せる。

持ち回る値の置き場の候補:

- **実行系の `mount()`**: もう在る。ただし実行系の起動に失敗した席では `None` になる（`ghost_session.rs` の倒れ先）。その席の説明書や更新のために、解き直しへ倒す決まりが要る。
- **`GhostSession` か `GhostDecision`**: 席が在れば必ず値がある。起動の前の段もそろえるには `ConfigInputs`（`boot_config.rs:18`）に足すことになる。`ConfigInputs { … }` の字面は、型の定義とテストを含めて 32 か所ある。
- **`areka-placement` と `areka-runtime` の関数**: 引数が `ghost_root` だけなので、master を渡すなら `resolve_with_shell`・`load_restored_state`・`load_descript_source_for_shell`・`build_shell_assets`・`read_ghost_compose_mode` の引数を替える。`ghost_root` の代わりに「入れ物と master の組」の型を渡す形にすれば、上がる処理も一緒に消える。

### 4.2 ゴーストでないフォルダがゴーストに見える場合

`<フォルダ>\master\descript.txt` の有無だけで見分けると、次が当たる。

| フォルダ | 当たる理由 | 要件 |
|---|---|---|
| 今までのゴーストの `ghost\`・`shell\` | 直下に `master\descript.txt` がある | 2.4 |
| **新しい置き場のゴーストの `shell\`** | シェルの標準の名前が `master` | 無い（2.4 は「今までのゴーストの中の」に限る） |
| **シェルだけの作業フォルダ** | `dist/README.txt:300` が例に挙げる `D:\repos\emo2-shell\master` がこの形。`--ghost D:\repos\emo2` で起こすと、親の `D:\repos` が一時の置き場になり（`boot_config.rs:450`〜`:461`）、隣の `emo2-shell` が目録に並ぶ | 無い |
| `<根>\shell\`・`balloon\` | 中に `master` という名前のシェルやバルーンを手で置いたとき（インストールは最上位のシェルの `master` を断る。`crates/areka-nar/src/manifest.rs:207`） | 無い |

3 行目は、フォルダを渡し間違えなくても起きる。目録に並ぶと、メニューに出るほか、`--random` や最後の段の無作為の選びで選ばれうる。選ばれても SHIORI が無いので動かない。今は並ばないので、要件 6 の「今までどおり」に反する。

見分けを強める条件の候補（検体 6 体の `descript.txt` で比べた）:

| 条件 | 効くもの | 弱いところ |
|---|---|---|
| a. 名前が `ghost`・`shell` で、親が入れ物なら断る | 1 行目。2 行目は「入れ物」に新しい置き場も含めれば効く | 3 行目に効かない。`<根>\ghost\ghost\` という名前の、新しい置き場のゴーストを断ってしまう（親の `<根>\ghost` が今までのゴーストと同じ形に見えるため） |
| b. `descript.txt` の `type` が `shell` か `balloon` なら断る | 2・3 行目と、シェルのほうの 1 行目。検体のシェル 8 個はどれも `type,shell`、ゴースト 6 体はどれも `type,ghost` | `ghost\` は `type,ghost` なので効かない。`type` を書かないシェルにも効かない |
| c. 新しい置き場では `type,ghost`（劇なら劇の種別）を必須にする | b に加えて、`type` を書かないシェル | `ghost\` に効かない。今までのゴーストより条件が厳しくなり、ukadoc にも無い決まりになる |
| d. 入れ物に `shell\` フォルダがあることを求める | 4 行とも、ふつうは効く | 自分のシェルを持たず、最上位のシェルだけを使うゴーストを断る |

1 つで全部には効かない。a と b の組なら、表の 1〜3 行目を断れる。a の弱いところは、`<根>\ghost\` の直下を走査するときに a を使わなければ避けられる。

`--offline-dump` は `is_ghost_dir` を通らず、`read_ghost_names` を直接呼ぶ（`crates/areka/src/offline_dump/mod.rs:129`）。見分けを `areka-ghost` の `is_ghost_dir` だけに置くと、ここには効かない。

### 4.3 有無の確かめと失敗の扱い

- 要件 1.4 は「あるのに読めないときは移らない」とする。今の見分けの `is_file()`（`catalog.rs:466`）は、権限が無くて調べられないときも `false` を返す。同じ書き方で選ぶと、**黙って今までの置き場へ移る**。`std::fs::metadata` の結果を「無い（`NotFound`）」と「ほかの失敗」に分ける必要がある。
- 状態は「フォルダが無い・フォルダだけ・`descript.txt` がある」の 3 つに、「調べられない」を加えた 4 つになる。`master` がファイルのとき、`descript.txt` がフォルダのときの扱いも決める。
- どちらにも無いときは、失敗のパスとして今までの置き場を返せば、今の `StartPointMissing { expected }` と同じ値になる。
- Windows はファイル名の大文字と小文字を区別しないので、`Master` というフォルダも当たる。Linux のテストでは確かめられない。

### 4.4 記録を 1 件にする場所

- 解く関数は起動 1 回で何度も呼ばれ、目録やメニューからも呼ばれる。関数の中で記録すると要件 5.3 に反する。関数は選んだ理由を返し、記録は起動の側で出す。
- 候補 1 は実行系の起動（`crates/areka-ghost/src/runtime.rs:640` の直後）。ただし `boot_ghost`（`ghost_session.rs:476`）は、1 度目が失敗すると倒れ先でもう 1 度起動を試みるので、1 度目が途中で落ちたときに 2 件になりうる。
- 候補 2 は起動の成功の後の `boot_seam::on_boot_ok`。2 件にはならないが、起動に失敗したときに何も残らない。両方の置き場があるための失敗こそ、作者が記録を見たい場面である。
- 候補 3 は、起動のシェルを 1 度だけ取り出す `take_boot_shell` の所。成否によらず 1 件になる。`take_boot_shell` を呼ぶ所は 3 つ（`ghost_session.rs:493`・`:596`・`:622`）あるので、記録は関数の中に置くか、3 か所にそろえる。

### 4.5 重さ

目録の走査で、ゴースト 1 体につきファイルの有無の確かめが 1〜2 回増える。今も 1 体ごとに `descript.txt` を読むので、増える分は小さい見込みである。測っていない。

## 5. 要件とコードの対応

印: ○＝今のコードで足りる、△＝今の形を広げる、×＝無い、？＝確かめが要る。

| 要件 | 使える物 | 不足 |
|---|---|---|
| 1.1〜1.3・1.5・1.6 | `shiori_dir` | × 選ぶ処理が無い |
| 1.4 | `MountError::StartPointUnreadable` | × 「無い」と「調べられない」の区別が無い（4.3） |
| 2.1・2.2 | `ghost_at`・`is_ghost_dir`・`read_ghost_names` | △ 選ぶ関数を通す |
| 2.3 | `holds_shared_shells`（`catalog_shells.rs:24`） | △ `is_ghost_dir` が直れば効く |
| 2.4 | なし | × 見分けの条件が無い（4.2） |
| 3.1 | `mount.shiori.dir` | ○ マウントが正しければよい |
| 3.2 | `GhostPlace`・`talk_path`・`assets.rs` | △ 組む所を寄せる |
| 3.3・3.4 | `config.rs:53`・`shiori_wiring.rs:353` | × 上がる処理をやめ、入れ物を渡す |
| 3.5・3.6 | `reload.rs:722`・`desk.rs:536`・`:780` | △ |
| 3.7 | `areka-nar`・`master_install_keys` | ○ 書き先はそのまま。照合だけ △ |
| 3.8 | `mount()` は起動のときの値を持つ | × 使う側が持ち回らない（4.1） |
| 4.1・4.2 | `profile_areka_root`・`shell_memory_root` | △ |
| 4.3 | — | × 段ごとに組み直す（4.1） |
| 4.4 | 移す処理は今も無い | ○ |
| 5.1〜5.4 | `tracing` | × 記録の場所を決める（4.4） |
| 6.1・6.2 | 今あるテスト約 160 本 | ○ 値を変えずに通るかで見る |
| 6.3 | — | △ 1.1・1.2 で満たす |
| 7.1〜7.3 | `alert.rs:95`・`boot_config.rs:447`・`reload.rs:730` | △ 7.3 は `MountError` が持つパスを使える |
| 8.1〜8.6 | `doc/compat-architecture.md` 8 章・`dist/README.txt`・`doc/freeshell.md` | × ゴーストの作者向けの文書が無い |
| 9.1〜9.5 | 各 crate の足場 | △ 新しい置き場の足場を足す |
| 9.6 | `crates/log-capture-kit/tests/` のワークスペース走査の見張り | △ 走査器を使い回せる |

## 6. 実装の案

### 案 A: `shiori_dir` を選ぶ関数に育て、使うたびに解く

`areka-parsers` の `shiori_dir` に選びを入れ、11 か所（`shiori_dir` と `reload.rs` の記録を除く）をそこへ寄せる。上がる 2 か所は入れ物を渡す形に替える。

- 良い点: 変更が小さい。`areka-placement` と `areka-runtime` は触らない。
- 困る点: 要件 3.8 と 4.3 を満たさない（4.1）。採るなら、この 2 つの要件を緩める必要がある。

### 案 B: 入れ物と master の組の型を作り、起動から最後まで持ち回る

`areka-parsers` に「入れ物・master・選んだ理由」を持つ型を作り、起動の前に 1 回だけ解いて、配置・資産・実行系・席の全部へ渡す。

- 良い点: 食い違いが型の上で起きない。上がる処理も消える。
- 困る点: `ghost_root: &Path` を受け取る関数の引数が 4 crate で変わり、テストの呼び出しも多く直す。`resolve_boot` は確かめとゴーストの写しを挟むので、どの時点の値を持つかを決める必要がある。

### 案 C: 解く関数は 1 つにし、動いている席だけは起動のときの値を使う

> 今の形: `hooks.rs` は無い。シェルの切り替えの置き場は `areka-runtime/src/frame/switch.rs` の `set_shell_dir` が `shell_memory::layer_root` で決める。

1. `areka-parsers` に純粋な選び・有無の確かめ・`shiori_dir` の置き換えを作る。
2. `MountModel` に入れ物を足し、上がる 2 か所をやめる。
3. 目録と起動の前の段は、解く関数を呼ぶ。
4. 席の箇所（2.1 の 8 か所と、`hooks.rs:76`・`switch_assets.rs`・`reload.rs:722`・`worker.rs:263`）は、席が持つ master を受け取る。master を渡せる版の関数を足し、今の引数の関数は「解いてから呼ぶ」薄い入口として残す。

- 良い点: 要件 3.8 を満たす。今の引数の関数が残るので、テストの直しが案 B より少ない。段階に分けて進められる。
- 困る点: 起動の前の段から実行系の起動までの短い間は、別々に解く。要件 4.3 を厳密に満たすには、起動の前に解いた値をこの間も渡す（案 B に近づく）。入口が 2 通り残るので、席から薄い入口を呼んだ誤りを見張りか名前で防ぐ必要がある。

### 比べ

| | 案 A | 案 B | 案 C |
|---|---|---|---|
| 要件 3.8 | 満たさない | 満たす | 満たす |
| 要件 4.3 | 途中で増減すると崩れる | 満たす | 起動の途中の分を足せば満たす |
| 規模 | S〜M | M〜L | M |
| 危険度 | 低（食い違いは残る） | 中 | 中 |

**推す案は C**。要件 3.8 を満たし、直す量が B より少ないためである。設計では、起動の前の段の値も渡すかを先に決める。

- 規模 M の理由: 決まりは小さいが、席への渡しと見分けの条件で 5 crate（`areka-parsers`・`areka-ghost`・`areka-session`・`areka`・`areka-runtime`）を触る。`areka-placement` は `load_restored_state` などに master を渡す版を足すなら加わる。brief の「8〜12 タスク」の上のほうになる。
- 危険度が中の理由: 使う技術は今あるものだけだが、記憶の読み書きの場所を触るので、誤ると利用者の記憶が戻らなく見える。
- 1 ファイル 1000 行の見張り（`file_length_guard_test.rs`）がある。近いのは `runtime.rs`（891）・`reload.rs`（847）・`desk.rs`（839）・`boot_config.rs`（811）。

## 7. ほかの未完了の spec と重なるファイル

| spec | 重なるファイル | 重なり方 |
|---|---|---|
| `ghost-material-metadata` | `catalog.rs`・`catalog_shells.rs`・`shell_id.rs` | 借りた素材の記憶の置き場は `shell_memory_root` を先例にする。こちらが先なら、向こうは解いた master を使える。文書は `ghost\master\descript.txt` を名指すので、着地の後に読み替えが要る |
| `ghost-uuid` | `catalog.rs`・`boot_config.rs`・`boot_resolve.rs` | `Identity` と読み手の追加。同じ関数の近くを触る |
| `install-package-type` | なし（`manifest.rs`・`plan.rs`・`procedure.rs`・`judge.rs`） | この spec は `areka-nar` を触らない。案 C で触る `install/worker.rs` は、向こうの一覧に無い |
| `property-catalog-lists` | `doc/compat-architecture.md` の 8 章 | コードは重ならない。目録の結果を読む側なので、新しい置き場のゴーストも一覧に載る |
| `currentghost-property-others` | `doc/compat-architecture.md` の 8 章。`catalog.rs` と `catalog_shells.rs` は読むだけ | brief の再測定の一覧に `areka-runtime` があるが、触る場所は面とカーソルの事実の写しで、`switch_assets.rs` とは別 |
| `play-package`（後ろの spec） | — | 劇の master をこの関数で解く。劇の `ghost\` は配下のゴーストの置き場なので、4.2 の条件 a が劇の配下のゴーストを断らないかを確かめる |

## 8. 要件について見つけたこと

| 番号 | 要件 | 見つけたこと |
|---|---|---|
| R1 | 2.4 | 「今までのゴーストの中の」だけでは足りない。新しい置き場のゴーストの `shell\` も同じ形をしている。また「渡されたフォルダ」だけを述べ、目録の走査に触れない。シェルだけの作業フォルダが目録に並ぶ場合（4.2 の 3 行目）が抜けていて、要件 6 とも食い違う |
| R2 | 3.2 | 「今までの置き場を基準にしていたファイルの探し方（…説明書…）」は、説明書については正しくない。説明書のファイルは入れ物の直下で探す（`crates/areka-session/src/readme.rs:51`・`catalog.rs:166`）。master から読むのは `readme` と `readme.charset` の値だけ。アイコンは master → 入れ物の順で正しい。このまま読むと、説明書の探し先を変える要件に見える |
| R3 | 1.4・9.1 | 9.1 の 9 通りに「あるのに読めない」が無く、1.4 を固定するテストが要件に無い |
| R4 | 3.5・3.6・3.7 と 3.8 | 3.5〜3.7 の「master」が、起動のときに決めたものか、その時点で選び直したものかが読み取れない。3.8 からは前者である（`accept` の照合の宛先も、いつも動いている席のゴースト。`crates/areka/src/install/desk.rs:568`）。「起動のときに決めた master」と書けば決まる |
| R5 | 3.8 | 「次に起動したとき」に `\![reload,ghost]` と更新の後の読み直しを含むかが書かれていない。コードの上では起動し直しである |
| R6 | 5.1・5.2・5.3 | 起動に失敗したときも記録するかが書かれていない。今の作りは倒れ先でもう 1 度起動を試みるので、「1 回の起動」の数え方も決める（4.4） |
| R7 | 7.2 | `resolve_shell.rs:177` の記録の文言「ghost/master の外を指す」も決め打ちだが、要件に無い |
| R8 | 8.3・8.4 | 置き場を移すと、辞書に書いた `..\..\` の相対パスがずれることと、作者の道具（VS Code 拡張・`pasta_check`）が今までの置き場だけを見ることが、文書の項目に無い |
| R9 | 6.3 | 「偶然持つゴースト」のうち `descript.txt` 入りのものは動きが変わる。未決の論点の仮定 1 に書いてあり、要件 6 の本文には無い |

コードと合っていた点: 13 か所・11 ファイルの数、上がる 2 か所、書き先が入れ物であること、検体 6 体の最上位に `master` が無いこと、`dist/README.txt` の 41・115・146・218・314・414 行。README には、ほかに 419・424 行にも記憶の場所の例があるが、同梱のゴーストのパスなので今のままで正しい。

## 9. 設計で決めること

1. 解く関数の形: 返す値に選んだ理由を含めるか。純粋な選びと有無の確かめをどう分けるか。
2. 「在る」の確かめ方: `NotFound` とほかの失敗の区別、`master` がファイルのときの扱い（4.3）。
3. ゴーストの見分けの条件: 4.2 の a〜d のどれを使い、目録の走査と渡されたフォルダで分けるか。置く crate（`--offline-dump` にも効かせるか）。
4. 動いている席の master の持ち方: `mount()`・`GhostSession`・`GhostDecision` のどれか。実行系が無い席での倒し方。
5. 起動の前の段から実行系の起動まで、同じ値を渡すか（要件 4.3 の厳しさ）。
6. `areka-placement` と `areka-runtime` の関数に master を渡す形: 引数を替えるか、渡せる版を足すか。
7. 入れ物を `MountModel` に持たせるか。`real_connect` へ名前をどう渡すか。
8. 両方あるときの記録を出す場所（4.4）と、起動の 3 つの入口（`ghost_session.rs:493`・`:596`・`:622`）でのそろえ方。
9. 要件 9.6 の見張り: `log-capture-kit` の走査に足すか。`join("ghost").join("master")` の字面だけを見るか、`ancestors().nth(2)` も見るか。
10. 作者向けの文書の置き場（要件の論点 8）。

## 10. 調べ残し

- **Windows で確かめていないこと**: この環境は Linux なので、次は一切試していない。新しい置き場からの SHIORI の DLL の読み込み（pasta・YAYA・里々など）、読めない `descript.txt` のエラーの種類、`Master` と `master` の同一視、ジャンクションを挟んだ置き場、告知の表示。
- 世の中のゴーストの最上位に `master\descript.txt` があるか。検体 6 体では無い。`pasta-in-windows` は開いていない。
- `type` を書かないシェルやゴーストがどれだけあるか（4.2 の b と c の判断に要る）。検体では全部に書いてある。
- pasta の VS Code 拡張と `pasta_check` が、新しい置き場で実際にどう動くか。pasta のリポジトリの側の調べになる。
- 新しい外部の依存は要らない。

## 11. 設計の調べと決めたこと（2026-12-23・`bdb6814`）

- **調べの種類**: 今ある仕組みの拡張なので、`design-discovery-light.md` の手順で調べた。新しい依存が無いので、Web は調べていない。
- **使ったスキル**: `kiro-spec-design`（手順・見直しの関門）、`japanese-writing`（文章）。推敲スキル yomiyasu はこの環境に無いので使っていない。
- ビルドもテストも走らせていない。行の番号は `bdb6814` で読んだ。

### 11.1 新しく分かったこと

> 今の形: `ConfigInputs`・`BalloonRoute` は `areka-interface/src/seat_current.rs`、`BootContext` は `boot_context.rs`。

| 事柄 | 分かったこと | 設計への影響 |
|---|---|---|
| `ConfigInputs` を組む本番の箇所 | 3 か所だけ（`boot_config.rs:377`・`ghost_switch_boot.rs:412`・`ghost_seat_extra.rs:86`）。起動の 3 つの入口と 1 対 1 で、倒れ先の再試行は組み直さない | 選ぶ所と記録する所をここにできる。§4.4 の候補 1〜3 より前の段なので、窓やバルーンの準備の失敗でも記録が残る |
| 実行系の無い席 | `CurrentGhost.cfg` と `GhostSession` は、実行系の起動に失敗しても残る | `mount()` を使わず席の値を使えば、倒し方を決めなくてよい |
| `\![reload,shiori]` | 席の `cfg` から実行系だけを組み直す（`rebuild_runtime_in_place`） | 選び直さない。要件 3.8 の「ゴーストを起動し直す」に入らない |
| 中の `ghost\` の見分け | `D\master\descript.txt` があるフォルダ `D` の名前が `ghost` なら、親は必ず今までの置き場を持つ形になる | 名前だけで決まり、親を調べなくてよい。`<根>\ghost\ghost\` は、親が登録した置き場かどうかでしか分けられない |
| `boot_config.rs:284` | 目録の項目が `identity.name` を持つのに、同じ `descript.txt` を読み直している | 読み直しをやめる。寄せる箇所が 1 つ減る |
| `resolve_tests.rs:105` | `descript.txt` をフォルダとして作り、「あるのに読めない」を OS に依らず再現している | 要件 9.7 のテストに同じ手を使う |
| `decode` | 失敗を返さない。化けた字は警告を出して読み続ける | 文字コードの失敗という分岐は要らない |
| 見張りの土台 | `sync_send_guard_test.rs` に、本番のソースの見分けと、ファイルの中のテストモジュールを除く処理がある | `workspace_scan` へ移して使い回す。`config.rs` のテストを外へ出さなくてよい |

### 11.2 §9 の答え

| §9 | 決めたこと | `design.md` |
|---|---|---|
| 1 | 返す値に選んだ理由を含める。読んだ結果から状態を決める部分だけを純粋にする | D1・GhostHome |
| 2 | `NotFound`・`NotADirectory` が「無い」、ほかは「あるのに読めない」。`master` がファイルならフォルダが無いのと同じ | D2 |
| 3 | 条件は `type,ghost`（討議で決定）と、内側のフォルダの見分け。選ぶ型に置くので `--offline-dump` にも効く | D5 |
| 4 | `SeatGhost.home`。実行系の無い席でも値がある | D6 |
| 5 | 渡す。`ConfigInputs.home` が起動の前の段と実行系の起動の両方へ行く | 起動 1 回の流れ |
| 6 | 引数の型を `&GhostHome` に替える | 案 C から変えた点 |
| 7 | `ShioriMount.ghost_root` に持たせる。`real_connect` の引数は変えない | D8 |
| 8 | `boot_home`（`ConfigInputs` を組む 3 か所の直前） | D7 |
| 9 | `log-capture-kit` に新しい見張りを足す。直に組む・段数を上がる・選び直す、の 3 つを回数つきの許可表で見る | 見張り |
| 10 | `doc/ghost-master-folder.md` | 文言と文書 |

### 11.3 まとめ方（synthesis）

- **まとめたもの**: 要件 1.5（劇）・2.4（内側のフォルダ）・3.8・4.3（同じ master）は、どれも「選んだ結果を値にして渡す」で満たせる。型を 1 つにし、個別の仕組みは作らない。
- **作るか使うか**: 選び方は areka だけの決まりなので作る。読み・文字コード・鍵の読みは `charset` と `kv`、根の比べは `same_root`、見張りは `workspace_scan` を使う。
- **削ったもの**: 選ぶ条件を引数で渡す口、読んだ `descript.txt` の表を持ち回る型、World の資源で master を引く表（`BootShellChoices` と同じ形）、`GhostEntry`・`MountModel` への欄。

### 11.4 選ばなかった案

| 案 | 選ばなかった理由 |
|---|---|
| `&Path` を受ける薄い入口を残す（§6 の案 C のまま） | テストの直しは半分ほどになるが、席から呼んでもコンパイルが通る。見張りも関数ごとに要る |
| `ghost_root` の隣に `master: PathBuf` を足す | どちらも `&Path` なので、取り違えてもコンパイルが通る |
| 根のパスを鍵にした World の資源に master を置く | 起動の前の段には World が無い。値が無いときに黙って選び直す道が残る |
| `take_boot_shell` で記録する（§4.4 の候補 3） | 窓の準備やバルーンの解決で失敗した起動の記録が残らない |
| `GhostBootOptions` の `ghost_root` を替える | 欄を変えない決まりがあり、テストの組み立てが 36 か所ほどある。`BootShell` で渡せる |

### 11.5 危ない所と備え

- 選び直しが席に残ると、記憶の場所が食い違う。型・見張り・「後から新しい置き場を書き足す」テストの 3 つで見る。
- `ghost-uuid`・`ghost-material-metadata` と同じ関数を触る。同じウェーブに置かない（brief のとおり）。
- Windows でだけ分かることは `design.md` の W1〜W4。どれも部品の分け方を変えない。

### 11.6 見直しの関門

1 回目で 2 点を直した。(1) 席の動きのテストが、選び直しを見つけられる手順になっていなかった。(2) 2 体目の入口に起動の文脈が無いときの見分け方が書かれていなかった。2 回目で、要件 48 件がすべて対応表にあること、境界の 4 つの節とファイルの計画が埋まっていること、部品がすべてファイルの計画にあることを確かめた。

## 12. 設計の討議で変えたこと（2026-12-23）

- §11 にある `locate_in_store`・`catalog_roots::ghost_home`・「置き場の直下は例外」は取りやめた。検証（`design-validation.md` の指摘 1）で、書庫を `<根>\ghost\` へ直に展開した形の `<根>\ghost\ghost\` が目録に載ると分かったため。名前が `ghost`・`shell` のフォルダでは、どの入口でも新しい置き場を見ない。
- ほかの 3 件（引数の型・劇の配下の `master`・権限の無い `master`）は、設計のまま確定した。
