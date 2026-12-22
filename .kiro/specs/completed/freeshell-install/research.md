# ギャップ分析: freeshell-install

- 日付: 2026-12-20。対象の版: `da55a701b`（main `1626df968` の上）。
- 調べ方: コードと文書を読んだだけ。ビルド・テスト・実機の走りはしていない。書庫の実物と SSP の動きも見ていない。
- 要件は未承認。この文書は材料と選択肢を示すもので、決めるのは要件の討議と設計。

> **読むときの注意**: フリーシェルは areka が定める仕様なので、SSP の実測（6 章の 2 ほか）は行わない。要件の討議で、`install.txt` の無い書庫は受け入れの対象から外した。この文書のうち、要件 2（書庫の見分け）・3.c・5.4・6 章の 1 と 3・7 章の 3・4・8、8 章の 2.4 と 3.7 は、設計で使わない。要件の番号は、3.7〜3.10 が 3.6〜3.9 に、10.3・10.4 が 10.2・10.3 に変わった。規模は、3.f の表から「`install.txt` の無い書庫」の 5 を除いた **約 22 タスク**（幅 19〜24）。`crates/areka/src/file_drop.rs`・`crates/areka/src/install/terms.rs`・`crates/areka-nar/src/container.rs` は触らない見込み。

## 1. 要約

- **土台はそろっている**。根の並び・書ける根への写し・入れ先の決め方はバルーンに、ゴーストのフォルダの外のシェルで起きる道は開発用のエイリアスに前例がある。新しい依存は要らない。
- **足りないもの**は、最上位の `shell/` の目録、段ごとの名前の照合、`install.txt` の無い書庫の見分け、記憶の置き場の分岐、シェルを書ける根へ写す口の 5 つ。
- **いちばん重いのは `install.txt` の無い書庫（要件 2）**。`areka-nar` は「最上位に `install.txt` が在る」ことを前提に作られていて、読み取り・投げ込みの振り分け・利用条件の検索の 3 か所に手が入る。
- **規模は 12〜18 でなく 24〜29 タスク**の見込み（上限の 30 に近い）。要件 2 と要件 3.8 が増えた分の大半を占める。
- **要件のうち、コードと合わない・書き足しが要る所が 9 件**ある（8 章）。

## 2. 今のコードの形

### 2.1 シェルを探す・使う流れ

| 段 | 場所 | 今の動き |
|---|---|---|
| 一覧 | `crates/areka-ghost/src/catalog_roots.rs:299` `shells_for` | エイリアス → `<ゴースト>/shell/`。同じフォルダ名は隠れる。最後に全部をフォルダ名の順に並べ直す（340 行） |
| 名前の照合 | `crates/areka-runtime/src/shell_balloon_resolve.rs:211` `find_by_name_or_folder` | 全部の候補を `name` で探し、無ければ全部の候補をフォルダ名で探す |
| 切り替え | `crates/areka-session/src/shell_balloon_switch.rs:334-350` | エイリアスなら絶対パス、ほかはフォルダ名を組み立ての依頼に渡す |
| 起動 | `crates/areka-session/src/boot_resolve.rs:434` `decide_boot_shell` | 記憶したフォルダ名 → エイリアス → `<ゴースト>/shell/<名>` → 既定 |
| フォルダを開く | `crates/areka-parsers/src/package/resolve_shell.rs:192` | 名前が絶対パスなら、そのフォルダをそのまま使う |

`resolve_with_shell` が絶対パスを受けるので、起動・切り替え・採寸・資産の組み立ては、絶対パスを渡せば最上位のシェルでも動く。**この下の層は変えなくてよい**。

### 2.2 入れる流れ

`NarArchive::open`（読み取りと検査）→ `judge_accept`（照合）→ 利用条件 → `CatalogDestinations`（根を答える）→ `build_plan`（配置）→ 作業フォルダで組み立てて `rename`。入れ先の根は `InstallRoots` の口（`ghost_root`・`balloon_root`）で尋ねる（`crates/areka-nar/src/install.rs:53`）。実装は本番 1 つ（`crates/areka/src/install/destination.rs:131`）・単一の根 1 つ・テスト 1 つ。

### 2.3 決まり

- 1 ファイル 1,000 行まで（`crates/log-capture-kit/tests/file_length_guard_test.rs` が見張る）。テストは本体の隣の `*_tests.rs` に置く。
- `InstallKind`・`StoreKind`・`RefuseReason` の `match` は、ほとんどがワイルドカードなし。種類を足すと、直す所がビルドで見つかる。
- 比べ方は `same_folder_name`（NTFS の大文字小文字）に統一されている。

## 3. 確かめた点への答え

### 3.a 動いているゴーストは、シェルの絵を後から読むか

**絵は読み込みのときに全部メモリへ載せる。後から読むのは下の表の物だけ**。要件の仮定（今動いているゴーストは古い絵のまま動き続ける）は成り立つ。

| 読む物 | いつ | 場所 | 更新と重なったとき |
|---|---|---|---|
| サーフェスの絵・動く絵の全コマ・当たり判定の絵・`surfaces.txt`・`alias.txt` | 起動・切り替え・読み直し | `crates/areka-runtime/src/assets.rs:396`、`crates/areka-emo-present/src/shell_target.rs:581`、`crates/areka-emo-atlas/src/decode/image_arm.rs:30` | 後から読まない |
| カーソルのファイル | 同上（バイト列で持つ） | `crates/areka-runtime/src/shell_cursor_assets.rs:161` | 後から読まない |
| **シェルの中の箱の矢印の絵** | 走っている途中で **3 人目以降のスコープが増えたとき** | `crates/areka-runtime/src/scope_build.rs:143-150` | 矢印だけ新しい絵になる。無ければ既定の矢印 |
| `surfacetable.txt` | MCP の道具を呼ぶたび | `crates/areka/src/mcp/get_expression_table.rs:76` | 表だけ新しくなる |
| 説明書 | 窓を開くたび | `crates/areka/src/menu/readme_load.rs` | 新しい文が出る |

3 人目のスコープの面は、読み込み済みの元（`ShellWorldSource.target`）から組むので、古い絵のままになる。

**錠**: 絵のファイルを開いたままにする所は見つからなかった。記憶の `sylphya.sqlite` も操作の間だけ付ける（`crates/areka-sylphya/src/store/mod.rs:33`）。残るのは次の 2 つで、どちらもバルーンや今のシェルの更新に在る性質と同じ。

- ほかのゴーストが起動か切り替えで読んでいる最中に更新が確定すると、新旧の絵が混ざりうる。更新は 1 ファイルずつ置く（`crates/areka-update/src/commit.rs:46`）。次の読み直しで直る。
- 読んでいる最中のファイルの `rename` は断られることがある。インストールは約 2 秒待って試し直す（`install.rs:733`）。更新は待たずに元へ戻して失敗を知らせる。

### 3.b シェルのフォルダを名前で引く所・ゴーストの中に在ると決めている所

「brief」の列は、brief か要件に書かれているかどうか。

| 場所 | 何をしているか | 直すか | brief |
|---|---|---|---|
| `crates/areka-ghost/src/catalog.rs:189,195,200` | `<ゴースト>/shell/` の走査 | 最上位の走査を足す | ○ |
| `crates/areka-ghost/src/catalog_roots.rs:299` `shells_for` | 一覧 | 3 段目を足す | ○ |
| `crates/areka-ghost/src/catalog_roots.rs:346` `shell_alias_dir` | 名前 → エイリアスの先 | 最上位まで引く関数にする | ○ |
| `crates/areka-ghost/src/catalog_roots.rs:153` `survey`、`:382` `vet_aliases`、`:512` `install_root`、`:120` `StoreKind` | 隠れの記録・エイリアスの検査・入れる根 | 最上位のシェルを足す | 一部 |
| `crates/areka-ghost/src/runtime.rs:654`、`:258-261` | シェルの層の記憶の根（起動・切り替え） | 分ける | ○（切り替えの方は要件だけ） |
| `crates/areka-session/src/boot_resolve.rs:415` `running_shell_field` | 読み直し・実行系の組み直しの名前 → フォルダ（呼び手は `reload.rs:710`・`ghost_session_runtime.rs:122`） | 直す | **×** |
| `crates/areka-session/src/boot_resolve.rs:434,454` | 起動のシェル（呼び手は `ghost_session.rs:133,186`） | 直す | ○ |
| `crates/areka-session/src/shell_balloon_switch.rs:338` | 組み立ての依頼 | 候補の `dir` を渡す | ○ |
| `crates/areka-runtime/src/shell_balloon_resolve.rs:109,147,178,211,226` | 候補・`lastinstalled`・照合・`random` | 段の印を足し、段ごとに照合する | **×** |
| `crates/areka-session/src/readme/opener.rs:324,333` | `\![open,explorer,shell,名前]`。照合を自前で持つ | 同じ照合の関数に替える | **×**（要件 4.7 に在る） |
| `crates/areka/src/menu/shell_frame.rs:52,61` | 右クリックの一覧と今のシェルの印 | `shells_for` の並びに従う。直しは小さい | **×**（議題 8 に在る） |
| `crates/areka/src/update/desk.rs:742` | `updateother` の名前 | `shells_for` が広がれば当たる | ○ |
| `crates/areka/src/update/desk.rs:533,709,730` | 今のシェルの更新 | フォルダをそのまま使うので変えなくてよい | ○ |
| `crates/areka/src/update/worker.rs:285-296` `prepare_targets` | 書ける根への写し。**バルーンだけ**が対象 | 最上位のシェルを足す。ゴーストの中のシェルは今のまま写さない | ○ |
| `crates/areka-session/src/roots/user_root.rs:60,99` | 写す判断の種類 | `StoreKind` の腕を足す | ○ |
| `crates/areka/src/install/desk.rs:521`、`worker.rs:412-451` | 入れた後の記録・隠れの記録・目録の綴り | 最上位の場合を足す | 一部 |
| `crates/areka/src/install/terms.rs:26` `find_terms` | 利用条件を書庫の最上位だけで探す | 包みのフォルダの中も見る | **×** |
| `crates/areka/src/roots/edit.rs:99` | 足した置き場が空かの判断（`ghost/` と `balloon/` だけを見る） | `shell/` だけの置き場を空と扱わない | **×** |
| `crates/areka-session/src/roots/report.rs:126` | 隠れの記録の種類の語 | 腕を足せば出る | **×** |
| `crates/areka/src/offline_dump/mod.rs:156` | `--dump-shell`。ゴーストの中だけを見て、根の並びを持たない | 決めが要る（7 章の 9） | **×** |
| `crates/areka-runtime/src/switch_assets.rs:82` | 記録用のパス（`<ゴースト>/shell/<名>` に継ぐ） | 絶対パスを渡せば正しく出る。変えなくてよい | **×** |
| `crates/areka-session/src/boot_seam.rs:124`、`ghost_session_handle.rs:53` | 今のシェルのフォルダ名（末尾だけ） | 変えなくてよい | − |

**SHIORI とプロパティ**:

- `currentghost.shelllist` は書き込みを断る語彙の表に在るだけで、値を答える所は無い（`crates/areka-sylphya/src/vocab/dotted.rs:207-209`）。`installedshellname` や `OnNotifyShellInfo` の送り手も無い。直す所は 0。
- `OnShellChanging`・`OnShellChanged` の Reference のパスは候補の `dir` から作る（`shell_balloon_switch.rs:264`、`crates/areka-runtime/src/frame/switch.rs:801`）。最上位のパスがそのまま載る。

**落とし穴**: `shells_for` は `menu,hidden` を除く指定のとき、ゴーストの中の隠しシェルの名前を覚えない。今のまま 3 段目を足すと、隠しシェルと同じ名前の最上位のシェルがメニューに出て、選ぶと隠しシェルへ切り替わる。名前は、隠しを含めて先に取る必要がある。

### 3.c `install.txt` の無い書庫の投げ込み

今の道筋（`crates/areka/src/file_drop.rs:216` `sort_drops`）:

1. フォルダは `OnDirectoryDrop`。
2. 拡張子が `.nar`・`.zip` でない物は `OnFileDrop2`。
3. `.nar`・`.zip` は目次だけを読む（`areka_nar::peek_install_txt`）。最上位に `install.txt` が在ればインストール、**無ければ `OnFileDrop2`**、目次が読めなければ記録して `OnFileDrop2`。

ukadoc では、`.nar` のインストールは `OnFileDrop2` より前に処理される（`\![execute,dropdefault,file]` の説明）。ゴーストが `OnFileDrop2` に応えなければ、SSP は書庫をアーカイブビューアーで開く。

シェルと分かった書庫をインストールへ回すと、`OnFileDrop2` を受けるゴーストは、その書庫について次を受け取れなくなる。

- Reference0（書庫のパス）・Reference1（落とされたスコープ）・Reference2（MIME）。
- 書庫を自分で扱う機会（解凍や中身の紹介など）。代わりに `OnInstallBegin` が届くが、パスもスコープも載らない。
- 一緒に落とした物があれば、Reference0 の並びからその書庫だけが抜ける。

失うのはシェルと分かった書庫だけで、ほかの `.zip` は今までどおり届く。areka にアーカイブビューアーと `dropdefault` は無いので、既定の動作として失うものは無い。

**技術の制約**: 振り分けは UI スレッドで走り、今は目次しか読まない。要件 2.2 の「`descript.txt` の `type` が `shell`」は、中身を 1 件伸ばさないと分からない。目次だけの読みは中身の位置を持たない（`crates/areka-nar/src/container.rs:94-96`）。書庫を丸ごと読むと、大きな `.zip` を落としたときに画面が止まる。`descript.txt` の 1 件だけをファイルの位置から読む口を新しく作る必要がある。

### 3.d 根が複数あるとき

前提は、書ける根（例 `%LOCALAPPDATA%\areka`）が並びの上、実行ファイルの隣の根が下、利用者が足した根がその前後。

| 場面 | バルーンの今の動き | 最上位のシェルを同じにしたとき |
|---|---|---|
| 新しく入れる | 見つかるいちばん上の根（一時の置き場は除く・`catalog_roots.rs:512`） | 同じ。ふだんは書ける根 |
| 在る物へ上書き | その物が見えている根（`destination.rs:111`） | 同じ |
| 在る物が実行ファイルの隣に在る | 書ける根へ写してから、写しへ書く（`destination.rs:99`） | `StoreKind` に `Shell` を足せば同じ |
| 在る物が利用者の足した根に在る | その根へ直に書く。写さない | 同じ |
| 更新で、実行ファイルの隣に在る | `prepare_targets` が写す（バルーンだけ） | **足さないと、入れ先のフォルダへ直に書く**。書けない形では失敗し、winget の形では次の版で消える |
| `AREKA_ROOT` で渡した並び | 書ける根を足さないので、写さない | 同じ |
| zip を展開して使う形 | 根は実行ファイルの隣の 1 つ。写さない | 同じ |

- 写した後も、動いているゴーストの「今のシェル」は元のフォルダを指す。更新なら続けてゴーストを読み直すので、起動の決め方が写しを見つける。**インストールの上書きでは読み直さない**ので、`\![reload,shell]` をしても古い方を読み、次の起動で替わる。
- **同梱のバルーンの制約**: `areka-nar` は 1 本の書庫の配置を全部、本体と同じ根に置く（`crates/areka-nar/src/lib.rs` の `place` の `debug_assert`）。要件 3.8 で最上位の `balloon/<名>/` に置くとき、同じ名前のバルーンがほかの根に見えていると、置いた物が隠れるか、見えている物が古いまま残る。
- ゴーストのフォルダそのものを根に足すと、その `shell/` が最上位と読まれる。今はゴーストもバルーンも見つからず「空」の警告だけが出る。実害は小さいが、文書に一言あるとよい。

### 3.e C45 のほかの spec との重なりと、行数

**ソースの重なりは 0**。ただし ⑥ が触るファイルは、ウェーブの表より多い。足りないのは次のとおりで、どれもほかの 5 本の表には無い。

- `crates/areka/src/file_drop.rs`・`crates/areka/src/menu/shell_frame.rs`・`crates/areka/src/roots/edit.rs`
- `crates/areka-runtime/src/shell_balloon_resolve.rs`
- `crates/areka-session/src/{hooks,reload,ghost_session,ghost_session_handle,ghost_session_runtime,runtime_boot}.rs`・`roots/report.rs`・`readme/opener.rs`
- `crates/areka-nar/src/{lib,error,container}.rs`
- 決めしだいで `crates/areka/src/offline_dump/mod.rs`

注意が要る相手:

- `readme-viewer` の brief は `readme/opener.rs` を「呼ぶだけ」と書く。⑥ は同じファイルの 315〜343 行を直す。口の形は変えないので並べられる。
- `readme-viewer` は `catalog_tests.rs` を触る。⑥ は触らない約束を守れる。
- 文書は重なる。`doc/COMPAT_ARCHITECTURE.md` は ②・⑤ と、`doc/ukadoc-coverage/ledger/assets.toml` は ③・⑤ と、`dist/README.txt` は（行を足すなら）③ と分け合う。行は離れているが、マージのときに確かめる。

**1,000 行に近いファイル**（足せる行）:

| ファイル | 行数 | 対応 |
|---|---|---|
| `crates/areka/src/update/worker_tests.rs` | 974 | 新しいテストのファイルへ |
| `crates/areka-nar/src/install_tests.rs`・`install_commit_tests.rs` | 950・945 | 同上 |
| `crates/areka-nar/src/lib_tests.rs`・`plan_tests.rs` | 934・889 | 同上 |
| `crates/areka-runtime/src/frame/switch.rs` | 937 | 触らずに済む見込み（案は 5.3） |
| `crates/areka-ghost/src/runtime.rs` | 880 | 足すのは数行に抑える |
| `crates/areka-session/src/reload.rs` | 842 | 1 か所を直すだけ |
| `crates/areka/src/update/desk.rs` | 831 | 「ほかのゴースト」の記録は別のファイルへ |

`catalog_roots.rs` は 624 行で、足す余地はある。段の組み立てが増えるので、シェルの分を `catalog_roots_shells.rs` などへ分ける案もある。

### 3.f 規模

| まとまり | タスク |
|---|---|
| 目録と根（置き場・走査・隠れ・入れる根・エイリアスの検査・置き場の追加の判断） | 3 |
| 3 段の一覧と、段ごとの照合・`random`・`lastinstalled`・フォルダを開く・メニュー | 4 |
| シェルの識別子と、記憶のフォルダ名への直し方 | 1 |
| 起動・切り替え・読み直しの決め方 | 2 |
| 記憶の根の分岐（起動・切り替え・`refresh,1` と更新の後のテスト） | 2 |
| `install.txt` のあるフリーシェル（種別・計画・照合・入れ先・記録） | 3 |
| `install.txt` の無い書庫（見分け・包みと名前・別のシェルとの衝突・投げ込み・利用条件） | 5 |
| 同梱のバルーンを最上位へ | 1 |
| 更新（写し・対象・ほかのゴーストの記録） | 2 |
| 文書・対応表・台帳 | 2 |
| 全体のテストと実機の確かめ | 2 |
| **合計** | **27（幅 24〜29）** |

- 1 本で収まる。同じ作りの完了 spec は、`dev-folder-alias` が 18、`areka-P0-nar-install` が 30。
- 要件 2 を「`install.txt` の無い書庫は受けない」に変えると約 6、要件 3.8 を落とすと 1 減る。これは量の目安で、落とす理由にはしない。`install.txt` の無い書庫を受けることは brief の Desired Outcome に入っている。
- 工数 **L**（1〜2 週間）: 触る層が 6 クレートにまたがる。リスク **中**: 前例のある形の拡張が多い。実物の書庫の形だけが分かっていない。

## 4. 要件と今ある物の対応

印は **無**＝作る、**延**＝今の物を広げる、**済**＝変えずに満たす、**制**＝今の作りが制約になる、**調**＝調べが要る。

| 要件 | 今ある物 | 印 | 足りないもの |
|---|---|---|---|
| 1 `install.txt` あり | `parse_kind`（`manifest.rs:235`）・`judge_accept`（`judge.rs:44`） | 延 | 種別 `freeshell` と `accept` の無い `shell` を同じ扱いにする。`accept` の空は済（`non_empty`） |
| 1.6 起動の前 | `BootPorts`（`before_boot_ports.rs`） | 延 | 照合が今のゴーストを見ない道。エイリアスの断り（`judge.rs:92`）の外に置く |
| 2 `install.txt` なし | 無い。`locate_install_txt`（`manifest.rs:153`）が断る | 無・調 | 見分け・包みを外す計画・名前・衝突の確かめ |
| 2.3 断りの語 | `MissingInstallTxt` → `invalid type`（`judge.rs:142`） | 済 | − |
| 3.1〜3.4 入れ先・写し・巻き戻し | `install_root`・`copy_for_write`・`commit_all` | 延 | `InstallRoots` にシェルの根の口 |
| 3.7 利用条件 | `find_terms` は最上位だけ | 延 | 包みのフォルダの中 |
| 3.8 同梱のバルーン | 今の計画は `shell/<名>/balloon/` に置く（`plan.rs:114`・確かめた） | 制 | 本体と同じ根にしか置けない |
| 3.9 `lastinstalled` | `installed_for` は、ゴーストの控えが無いと断る（`shell_balloon_resolve.rs:158`） | 延 | 最上位の控え |
| 4 探す順 | `shells_for` | 延 | 3 段目・段の印・段ごとの照合 |
| 5 起動 | `decide_boot_shell` | 延 | 3 段目 |
| 6.1 今のシェル | `desk.rs:730` | 済 | − |
| 6.3 写し | `prepare_targets` | 延 | シェルの腕 |
| 6.6 ほかのゴースト | `GhostSeats` を回せる | 無 | 同じフォルダを使う席を探して記録する |
| 7 記憶 | `profile_areka_root` を 2 か所で使う | 延 | 置き場を外から渡す口 |
| 8 識別子 | `Identity.id` と、`install.txt` を読む前例（`companion_balloon`） | 無 | 引く関数 |
| 9 エイリアス | `vet_aliases` | 延 | 最上位の `shell/` の項目を検査に足す |
| 11 文書 | `doc/COMPAT_ARCHITECTURE.md` 353 行ほか | 延 | 8 章の 8 |

## 5. 実装の案

### 5.1 全体の組み方

| 案 | 中身 | 良い点 | 難点 |
|---|---|---|---|
| A 今の部品を広げる | `StoreKind::Shell`・`InstallKind::FreeShell`・`InstallRoots::shell_root` を足し、バルーンと同じ道を通す | 写し・入れる根・隠れの記録がそのまま使える。直し漏れはビルドで見つかる | `catalog_roots.rs`・`install.rs` が伸びる |
| B 別の部品を作る | フリーシェル専用の目録と入れる手続きを新しく書く | 今の道に触らない | 写し・巻き戻し・根の決め方が 2 つになり、片方だけ直る危険がある |
| C 合わせる | 根・入れ先・更新は A。書庫の見分け（`areka-nar` の新しいファイル）と、シェルの一覧・識別子（`areka-ghost` の新しいファイル）だけを分ける | 今の道を使い回しながら、判断の多い所を単独で試せる | ファイルが 2〜3 増える |

**勧めるのは C**。

### 5.2 書庫の種別の表し方

- 案 1: `InstallKind::FreeShell` を足し、読み取りの段で「`type,freeshell`」「`accept` の無い `type,shell`」「`install.txt` なし」の 3 つをこれに寄せる。後ろの段は 1 つの種類だけを見ればよく、`alias_target_refused` や `destination_of` も腕を足すだけで分かれる。
- 案 2: `InstallKind::Shell` のまま、宛先のゴーストが無いことで見分ける。型は増えないが、後ろの 5 か所で毎回「宛先が無ければ最上位」と書くことになる。

勧めるのは案 1。

### 5.3 記憶の根の渡し方

`areka-ghost` の実行系は根の並びを知らないので、最上位かどうかを自分では決められない。

- 案 1: 起動の入口と `set_shell_dir` に「シェルの層の置き場」を渡す。決めるのは根の並びを持つ `areka-session`（`hooks.rs:71` と起動の結線）。`areka-runtime` の口 `set_shell_dir(world, seat, dir)` は変えずに済む。
- 案 2: 実行系に「最上位の `shell/` の一覧」を渡し、フォルダの親で見分けさせる。起動の後に根の並びが変わると古くなる。
- 起動の入口は、`GhostBootOptions` に欄を足すと 30 か所ほどのテストの組み立てを直す。`boot_with_balloon` と同じように引数を足した派生を作れば、直すのは呼び手だけになる。

勧めるのは案 1 と、引数を足した派生。

### 5.4 投げ込みの見分け

- 案 1: UI スレッドで、目次と `descript.txt` の 1 件だけを読んで決める。順はゴーストのインストールと同じ（イベントより前）。3.c の読む口が要る。
- 案 2: 目次だけで決める（`descript.txt` と `surfaces.txt` か `surface<数字>.png` が在り、ゴーストとバルーンの印が無い）。速く、新しい読む口が要らない。`type` は見ないので、背景の本番の読み取りで違うと分かったら失敗になり、`OnFileDrop2` は届かない。
- 案 3: 先に `OnFileDrop2` を送り、ゴーストが応えなかったときだけ入れる。ゴーストは何も失わない。インストールが先という ukadoc の順とは違い、応えたゴーストではフリーシェルが入らない。

## 6. 調べが要ること（設計へ持ち越す）

1. 実物のフリーシェルの書庫の形。特に、`descript.txt` の無い物・包みが 2 段の物・最上位に `__MACOSX` や説明書のフォルダが混ざる物の割合。要件 2.2 の「最上位に 1 つだけあるフォルダ」は、余分なフォルダが 1 つあるだけで外れる。
2. SSP が `accept` の無い `type,shell` を入れる先。仮定のまま進めても作りは変わらず、文書の一文だけが変わる。
3. 目次だけの読みに、1 件の中身の位置を足すときの作り（3.c）。
4. 識別子をフォルダ名にするときの字の直し方。NTFS は大文字小文字を分けないので、`ABC` と `abc` を別の識別子と見なすなら、字だけでは分けられない。

## 7. 決めが要る点（要件の討議へ）

1. **エイリアスとゴーストの中のシェルを、別の段にするか**。要件 4.2 のとおり段を 3 つに分けると、最上位のシェルが無いときの照合も今と変わる。例: エイリアスのフォルダ名が `A`、ゴーストの中のシェルの `name` が `A` のとき、今は後者、分けると前者に当たる。要件 4.9（この spec の前と同じに動かす）とぶつかる。エイリアスとゴーストの中を 1 つの段のまま残し、最上位だけを次の段にすれば、どちらも満たせる。**勧めるのは後者**。
2. **入れた物が隠れるときの `lastinstalled`**。控えはフォルダ名なので、同じ名前のシェルがゴーストの中に在ると、入れた物でなく隠している方へ切り替わる（要件 3.9 と 3.10 の間の穴）。入れたフォルダのパスで覚えれば、隠れていても入れた物へ切り替えられる。隠れたら該当なしにする案もある。
3. **台本の URL から入れたときの名前**。落とした書庫のファイル名は `<プロセス番号>-<連番>-<名前>` で、英数字以外は `_` になる（`crates/areka/src/install/fetch_url.rs:119`）。要件 2.4 のまま書庫のファイル名を使うと、フォルダ名が `12345-0-___.zip` の形から決まり、入れるたびに変わる。元の URL の末尾を使う・`descript.txt` の `name` を使う・この場合だけ断る、のどれか。
4. **シェルと分かった書庫の投げ込みで、`OnFileDrop2` を送るか**（3.c・5.4）。
5. **同じ名前のバルーンがほかの根に見えているとき、同梱のバルーンをどうするか**（3.d）。本体と同じ根へ置いて隠れを記録する・見えている方の根へ別に入れる・置かずに飛ばす。
6. **識別子が更新で変わったときの記憶**。作者が後から `id` を書き足すと、鍵が変わって前の記憶が読めなくなる。受け入れて文書に書くか、フォルダ名でも探すか。
7. **違うシェルが同じ `id` を持つときに記憶を分けるか**（議題 14）。今、覚える値をシェルの層へ書く機能は無いので、どちらに決めても利用者のデータは動かない。
8. **見分けるときに読み飛ばす最上位の項目**。`__MACOSX` などを無いものとして数えるか。
9. **`--offline-dump` の `--dump-shell` で最上位のシェルを探すか**。今は根の並びを読まずに動く。範囲の外に書いておく案もある。
10. **上書きで書ける根へ写した後、今のゴーストを読み直すか**。今のバルーンと同じに次の起動へ任せるか。

## 8. 要件のうち、直すか書き足す方がよい所

| 要件 | 分かったこと | 直し方の案 |
|---|---|---|
| 3.9・3.10 | 控えがフォルダ名だけだと、隠れた物には切り替えられない | 7 章の 2 で決めて書く |
| 2.4 | 台本の URL から入れたとき、書庫のファイル名は一時の名前になる | 7 章の 3 で決めて書く |
| 4.2・4.9 | 段を 3 つに分けると、今の照合の結果が変わる場合がある | 7 章の 1 で決めて書く |
| 4.5 | 「前の段に隠れたシェルは並べない」だけでは、`menu,hidden` のシェルが名前を隠すかが読めない | 「`menu,hidden` のシェルも名前を隠す」と足す |
| 3.7 | 利用条件は書庫の最上位だけで探している | 「包みのフォルダの中の利用条件も見る」と足す |
| 3.8 | 最上位の `balloon/` に置くとき、根を本体と別に選べない | 7 章の 5 で決めて書く |
| 7.6 | NTFS は大文字小文字を分けないので、`ABC` と `abc` の扱いが決まっていない | 同じ識別子と見るか、別と見るかを書く |
| 11.4 | 対応表で改める行は 353 行だけではない。376 行（シェルの `lastinstalled` は今のゴーストのもの）・441 行（シェルの書庫の同梱はゴーストの中へ入る）も古くなる | 2 行を足す |
| 10 の範囲 | 置き場を足すときの「空」の判断（`roots/edit.rs:99`）が、`shell/` だけの置き場を空と扱う | 要件 4 か 10 に 1 行足す |

要件に反映した行: 4.2（7 章の 1 の勧めの案）・4.5・3.7・7.6（大文字と小文字だけの違いは同じ識別子）・11.4・置き場の「空」の判断（要件 4.10）。3.9・2.4・3.8 と 7 章の残りの点は要件の討議で決めた（`requirements.md` の「決めたこと」）。5.4 の案 3 は採らない。

合っていると確かめた記述:

- シェルの層の記憶へ向く所は、起動と切り替えの 2 か所。
- 覚える値をシェルの層へ書く機能は無い。MCP の `set_property` は `layer=shell` を受けるが、書けるのは走っている間だけの値（`crates/areka-sylphya/src/keytable.rs` の自由な鍵）。ただし、古い形の記憶 `profile/areka/sylphya.toml` がシェルのフォルダに在ると、読んだときに `sylphya.sqlite` を作る。要件 7.3 のとおりに根を移せば、最上位のシェルでは起きない。
- 同梱のバルーンは、今の計画のままだと `shell/<名>/balloon/` に入る。
- 今のシェルの更新と、`homeurl` の無い対象を飛ばす決まりは、フォルダの場所に関わらず働く。

## 9. 設計へ勧めること

設計で決める事: 全体の組み方（5.1）・書庫の種別の表し方（5.2）・記憶の根の渡し方（5.3）・識別子をフォルダ名にするときの字の直し方（6 章の 4）。

- 組み方は C（5.1）、種別は `InstallKind::FreeShell`（5.2）、記憶の根は外から渡す（5.3）。
- 段の順と照合は 1 つの関数に置き、切り替え・起動・読み直し・更新・フォルダを開く・メニューの全部から呼ぶ。今は照合が `shell_balloon_resolve.rs` と `readme/opener.rs` の 2 か所に在る。

## 10. 設計の段で調べたことと決めたこと（2026-12-20）

- **調べの種類**: 今あるしくみの拡張（軽い調べ）。コードを読んだだけで、ビルド・テスト・実機の走りはしていない。新しい依存が無いので、外の資料は調べていない。
- **使ったスキル**: `kiro-spec-design`（調べ・まとめ・見直しの決まり）と `japanese-writing`（文の書き方）。

### 新しく分かったこと

| 事柄 | 分かったこと | 設計への効き目 |
|---|---|---|
| `ShellEntry` | `catalog_tests.rs` が全部の欄で組み立てている（253・357 行）。このファイルには触れない | `ShellEntry` に欄を足さず、段はパスから `shell_tier` で決める |
| 記憶の保存の失敗 | 保存に失敗すると areka は知らせて終了する（`write_failure.rs`） | 長い識別子でも必ず作れるフォルダ名にする |
| 根の追加 | `vet_aliases` は起動のときだけ働く。走っている途中で、エイリアスのフォルダを含む根を足せる | 書く直前に `overlaps_alias` で確かめる |
| ゴーストのフォルダを根に足したとき | `<根>/shell` がゴースト自身の `shell/` と同じになる | その根を最上位の走査から除く |
| `set_shell_dir` | フォルダが同じなら層を付け替えない | 識別子だけが変わる場合を拾うため、記憶の置き場どうしを比べる |
| `\![reload,shell]` | 今のフォルダのパスをそのまま使う（`reload.rs` の `current_skin`） | 書ける根へ写した後に古い元を読むので、探し直してから読む |
| 起動の入口 | `boot_with_gate` の引数は 7 つで、足すと clippy の上限を超える | シェルの名前と置き場を `BootShell` の 1 つにまとめる |
| `accept` の無い `type,shell` の材料 | `areka-nar` のテストの 7 か所が、ゴーストへ入る材料に使っている | `accept` の行を足す |
| 既定のシェル | 今は、フォルダが在れば `descript.txt` が無くても開く | ゴーストの中にフォルダが在れば、最上位を探さない |
| 入れた後の表示名 | `installed_items` は「置いた場所の 2 つ上」の `balloon/` を先に見る | 根の `balloon/` へ入れた同梱でも、そのまま名前を引ける |

### まとめ方

- **共通にする**: 起動・切り替え・読み直し・更新・フォルダを開く・メニューは、どれも「ゴーストから見えるシェルの一覧から選ぶ」。一覧を `shells_for` の 1 つにし、ほかは一覧からの選び方だけを持つ。
- **今ある物を使う**: 根の決め方・写し・巻き戻し・隠れの記録はバルーンと同じ関数に種類を足す。5.1 の案 C、5.2 の案 1、5.3 の案 1 を採った。
- **作らないもの**: 一覧の控え、識別子で引く口、シェルの `type` の検査、長い識別子のためのハッシュのクレート（十数行の FNV-1a で足りる）。

### 記憶のフォルダ名の案

| 案 | 良い点 | 難点 |
|---|---|---|
| 使えない字だけを `%XX` に替える（採った） | 短い識別子は違えば必ず違う名前になり、人が読める | 長い値には別の決まりが要る |
| いつもハッシュ | 長さが決まる | 人が読めず、どのシェルの記憶か分からない |
| 使えない字を `_` に替える | 短い | `a/b` と `a:b` が同じ名前になり、要件 7.6 に合わない |

### 残る危険

- 更新は 1 ファイルずつ置くので、ほかのゴーストが読んでいる最中に重なると、新旧の絵が混ざりうる。次の読み直しで直る（3.a）。
- `fold_key` と NTFS の大文字の表が食い違う字では、違う識別子が同じフォルダになりうる。`fold_key` の今の制限と同じ。
- 最上位のシェルが数百あるときの一覧の速さは測っていない。実機の確かめで見る。
