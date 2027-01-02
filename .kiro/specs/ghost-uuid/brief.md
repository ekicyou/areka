# Brief: ghost-uuid

> 起票: 2026-12-18（`/kiro-discovery`）。区分 C・版は「いつか」（割り込みに取ってよい）。出どころは `other-ghost-talk` の要件の議題 1（開発者の承認・2026-12-18）＝UUID の宛先は raiseother の一族だけで作らず、ゴースト名を取るタグ全部をまとめる別の spec にする。

## Problem

SSP 2.9.35 から、ゴースト・シェル・バルーンを名前の代わりに UUID で指せる。UUID は descript.txt の値から計算するので、ゴーストの名前が変わっても、同じ名前のゴーストが別にあっても、1 つに決まる。areka は UUID を計算せず、どこでも受けない。

- ゴーストの作者が `\![call,ghost,R5dVNluBvKjtQqjP0dAuoA==]` や `\![raiseother,R5dVNluBvKjtQqjP0dAuoA==,OnFoo]` と書くと、SSP では相手に届くが、areka では「見つからない」になる。
- 辞書が `ghostlist(R5dVNluBvKjtQqjP0dAuoA==).name` のように UUID でプロパティを引いても、値が無い。
- 外のアプリが SSTP の `ReceiverGhostUUID` や起動オプション `--ghost R5dVNluBvKjtQqjP0dAuoA==` で宛先を指しても、areka は受けられない。

## Current State（main `0bc5cd0c5`・読んだだけ・cargo は回していない）

- **UUID を計算する所が無い。** MD5 のクレートも無い。`Cargo.lock` に `base64`（0.23.1）・`digest`・`sha2` はあるが、どれも `rmcp` から入るだけで、areka の crate の `Cargo.toml` は直に依存していない。
- **descript.txt の値は読めるが、捨てている。** `crates/areka-ghost/src/catalog.rs` の `read_descript`（514 行目）は全部の鍵を小文字にした表を返す。目録の素性 `Identity`（113 行目）は 7 項目だけを持ち、`metainfo`・`githubrepo`・`uuid_base` は残らない。1 つの鍵だけを読む関数（`homeurl()` 430 行目・`sakura_name()` 390 行目ほか）は、そのたびにファイルを読み直す。
- **名前の突き合わせは 2 か所にまとまっている。**
  - ゴースト: `crates/areka-session/src/ghost_switch_entry.rs` の `resolve_switch_target`（78 行目）＝descript の `name` と大小まで一致 → フォルダ名（大小を問わない・`areka_ghost::same_folder_name`）。`\![call,ghost]`（`ghost_call.rs` の `resolve_call_target` 291 行目）・`\![change,ghost]`（`request_ghost_switch_with` 123 行目）・`--ghost`（`boot_config.rs` の `point_ghost` 421 行目）がこれを通る。
  - シェル・バルーン: `crates/areka-runtime/src/shell_balloon_resolve.rs` の `find_by_name_or_folder`（211 行目）。`\![change,shell]`・`\![change,balloon]`（`resolve_skin_target` 178 行目）と `--dump-shell` が通る。`readme/opener.rs` の `skin_by_name`（`\![open,explorer,種類,名前]`）は同じ決まりの写し。
  - descript の `balloon` は `boot_resolve.rs` の `find_balloon_by_name`（162 行目）が名前 → フォルダで引く。
  - 特別な名前（`random`・`sequential`・`lastinstalled`）は `special_name.rs` の `resolve_special_name` が名前の突き合わせより先に解く。
- **プロパティの括弧の中は小文字にされる。** `crates/areka-sylphya/src/key.rs` の `parse_dotted` が括弧の中を `to_ascii_lowercase`（146 行目）してから `Selector::ByName` にする。base64 は大小を区別するので、このままでは UUID が壊れる。`ghostlist`・`activeghostlist`・`balloonlist` は語彙だけで、値を出す所がまだ無い（`property-catalog-lists` の持ち物）。
- **SSTP の受信は無い**（`sstp-receive` は brief だけ）。
- **raiseother の宛先の解き方は `other-ghost-talk` が作っている最中。** そこでは、名前に一致しない UUID の形の宛先を `notfound` として記録する。
- **網羅の台帳に UUID の行が無い。** `doc/ukadoc-coverage/ledger/` の写しが SSP 2.9.35 の追加の前なので、`uuid`・`uuid_base`・`metainfo`・`githubrepo` のどれも行が無い。

## 正典（ukadoc・2026-12-18 に ukadoc の MCP で読んだ）

- **プロパティ `uuid`**: 手元の情報だけで計算し、ネットワークは使わない。
  1. 元の文字列を選ぶ。metainfo フォルダがあればその URL＝descript.txt の `metainfo`、無ければ `githubrepo` から導いた URL（既定の枝を master とみなし `https://raw.githubusercontent.com/<owner>/<repo>/master/.ukagaka/`）。無ければ descript.txt の `homeurl`（URL の変換はしない・var.txt や SHIORI から取った値は使わない）。それも無ければ名前（`name`）。
  2. descript.txt に `uuid_base` があれば、後ろにそのまま足す。
  3. UTF-8（末尾に改行を足さない）の MD5 を base64 にする。例: `https://raw.githubusercontent.com/Taromati2/Taromati2/master/.ukagaka/` → `R5dVNluBvKjtQqjP0dAuoA==`。
  - metainfo フォルダは読みに行かない（`jump_to.txt` の移転や過去の UUID は効かない）。元の文字列が空なら取得に失敗する。
  https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#uuid
- **名前の代わりに UUID を書ける所**: さくらスクリプトの `\![change,ghost]`・`\![call,ghost]`・`\![change,shell]`・`\![change,balloon]`・`\![raiseother]`・`\![notifyother]`・`\![timerraiseother]`・`\![timernotifyother]`（プラグイン宛の 4 つも）・起動オプション `--ghost`・プロパティの `ghostlist`・`balloonlist`・`activeghostlist`・`pluginlist`・`history.ghost`・`history.balloon`・`history.plugin`・`rateofuselist` の括弧の中・SSTP の `ReceiverGhostUUID` と `IfGhost`・ゴーストの descript.txt の `balloon`・`recommended.balloon`・バルーンの descript.txt の `recommended.ghost`。**名前などと一致しないときに、UUID の形（base64 の 22 文字と `==`）のものだけを照合する。**
- **同じ UUID が複数起きているとき**（raiseother の一族）: 表示中のもの、無ければ起動中の並びの先頭。
- **プロパティ `uuid_base`・`metainfo`・`githubrepo`**: descript.txt の値をそのまま返す。書かれていなければ取得に失敗する。ゴースト・シェル・バルーンの descript.txt のどれにも鍵がある（`metainfo` と `uuid_base` はシェルとバルーンにも、`githubrepo` はゴースト）。
  https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#metainfo ・ #githubrepo ・ #uuid_base
- **プラグイン**: descript.txt の `id`（GUID）と `uuid` は別物。areka にプラグインは無い。

## Desired Outcome

- ゴースト・シェル・バルーンの UUID を、正典の手順どおりに descript.txt から計算できる。Taromati2 の例の値が一致する。
- `\![call,ghost]`・`\![change,ghost]`・`\![change,shell]`・`\![change,balloon]`・`--ghost`・descript の `balloon`／`recommended.balloon`／`recommended.ghost` が、名前とフォルダ名に一致しない UUID の形の値を UUID で照合する。名前の突き合わせの順と特別な名前の扱いは変えない。
- `\![raiseother]`・`\![notifyother]` が UUID で相手を指せる（`other-ghost-talk` の宛先の解き方に、UUID の照合を 1 段足す）。同じ UUID が複数起きていれば、表示中のもの、無ければ起動中の並びの先頭。
- プロパティ `uuid`・`uuid_base`・`metainfo`・`githubrepo` を、今値を出している根（`currentghost` ほか）で読める。括弧の中の UUID が小文字にされず、`property-catalog-lists` が一覧の根を作るときにそのまま使える。
- 網羅の台帳に UUID の行を足し、この spec の分を present にする。

## Approach（推す形・要件の段で覆してよい）

1. **計算は 1 か所**: `areka-ghost` に「descript の表 → UUID」の関数を 1 つ置く（元の文字列の選び方・`uuid_base` の足し方・MD5・base64）。目録を作るときに計算して素性に持たせ、突き合わせのたびにファイルを読み直さない。素性の 7 項目の決まり（完了 `baseware-root-layout` の要件 2.9）を広げるかは要件で決める。
2. **照合は突き合わせの最後の 1 段**: `resolve_switch_target` と `find_by_name_or_folder` に「名前にもフォルダにも当たらず、値が UUID の形なら UUID で照合」を足す。写しの `skin_by_name` は `find_by_name_or_folder` を使う形にそろえる。特別な名前は今のまま先に解く。
3. **raiseother の一族**: `other-ghost-talk` が作る宛先の解き方の `notfound` の手前に UUID の照合を足す。
4. **プロパティ**: `key.rs` の括弧の中の小文字化を、UUID の形の値では止める（または照合の側で大小を区別する）。語彙に 4 つの名前を足す。
5. **MD5**: RustCrypto の `md-5` を足す案を推す（`digest` は既に `Cargo.lock` にある）。`base64` を直の依存にする。

## Scope

- **In**: UUID の計算・descript の `metainfo`／`githubrepo`／`uuid_base` の読み取り・上の照合の場所（ゴースト・シェル・バルーンのタグ・`--ghost`・descript の `balloon`／`recommended.balloon`／`recommended.ghost`・raiseother の一族）・同じ UUID が複数あるときの選び方・プロパティ `uuid`／`uuid_base`／`metainfo`／`githubrepo`・括弧の中の大小・網羅の台帳の行・`doc/compat-architecture.md` の登記・`THIRD-PARTY-NOTICES.md`（新しい依存の分）・決定論テスト。`property-catalog-lists`・`sstp-receive` が先に着地していれば、その一覧の根と SSTP の宛先に UUID の照合をつなぐこと（後に着地した方がつなぐ）。
- **Out**: 一覧の根そのもの（`ghostlist`・`balloonlist`・`activeghostlist`＝`property-catalog-lists`）・`history.*` と `rateofuselist`（areka に値の出どころが無い）・SSTP の受け口（`sstp-receive`）・`\![timerraiseother]`／`\![timernotifyother]`（タグそのものがまだ無い）・プラグイン宛のタグと `pluginlist`（プラグインが無い）・metainfo フォルダを読みに行くこと（正典も読まない）・MCP の `ghost_name`（正典の UUID を受ける場所に入っていない）。

## Boundary Candidates

- UUID の計算（descript の表 → 文字列）。突き合わせも World も知らない。
- 名前の突き合わせの最後の 1 段（ゴースト・シェル・バルーンの 2 か所）。
- プロパティの読み手と括弧の中の大小。

## Out of Boundary

- 名前の突き合わせの順と特別な名前の決まり（`ghost-call`・`shell-balloon` の持ち物。最後に 1 段足すだけ）。
- 素材 ID（`ghost-material-metadata` の `種別:id`）。UUID とは別の宛名で、置き換えない。

## Upstream / Downstream

- **Upstream**: `other-ghost-talk`（v0.4.0・要件定義中）が raiseother／notifyother の宛先の解き方を作り、UUID の形の宛先は今は `notfound` として扱う。raiseother の一族の分だけはその着地を待つ。ほかの照合（`ghost-call`・`shell-balloon`・`startup-options-core`）は着地済み。
- **Downstream**: `property-catalog-lists`（`ghostlist(UUID)` などの括弧の中をこの spec の照合で引く）・`sstp-receive`（`ReceiverGhostUUID`・`IfGhost` と EXECUTE の `Get(Ghost|Balloon|Shell)UUIDList` をこの spec の計算で答える）・待ち時間つきの一族（`\![timerraiseother]` ほか）。

## Existing Spec Touchpoints

- **Extends**: なし（新しい境界）。
- **Adjacent**: `ghost-material-metadata`（v0.5.0・`catalog.rs` の `Identity` を広げる＝同じウェーブに置かない）・`double-boot-guard`（`--ghost` の引き渡し・`cli/parse.rs`）・プロパティの動く値の列（`key.rs`・`vocab/dotted.rs`＝`currentghost-property-others`・`system-property-values`・`property-catalog-lists` と同時に走らせない）・`other-ghost-talk`（宛先の解き方のファイル）。

## Constraints

- 外部クレートはフォークも `[patch]` もせずそのまま使う。新しい依存は `THIRD-PARTY-NOTICES.md` とライセンスの検査を通す。
- 名前で当たるものは今までどおり名前で当てる（UUID の形でも、名前やフォルダ名に一致すればそちら）。既定の動作を変えない。
- 見つからないときは今と同じ失敗の道（記録を残して黙らない）。
- 計算はネットワークも別のプロセスも使わない。目録の読み込みの時に済ませ、UI のスレッドで突き合わせのたびにファイルを読まない。

## 起票の見積もり

- **触るファイル**: `crates/areka-ghost/src/{catalog.rs, lib.rs}`＋新しい計算のファイルと試験・`crates/areka-ghost/Cargo.toml`・`Cargo.lock`・`crates/areka-session/src/{ghost_switch_entry.rs, boot_config.rs, boot_resolve.rs}`・`crates/areka-runtime/src/shell_balloon_resolve.rs`・`crates/areka-session/src/readme/opener.rs`・`crates/areka-sylphya/src/{key.rs, vocab/dotted.rs}`＋読み手・`other-ghost-talk` が作る宛先のファイル・`doc/ukadoc-coverage/ledger/property.toml`・`doc/compat-architecture.md`・`THIRD-PARTY-NOTICES.md`。
- **規模**: M（14〜18 タスク＝計算と依存 3・descript の読み取りと素性 2・ゴーストの照合 2・シェルとバルーンの照合 2・descript の `balloon` ほか 1〜2・raiseother の一族 1〜2・プロパティと括弧の大小 3・台帳と文書 1・通しの試験 1）。
- **優先度の区分**: C（ukadoc の拾い残し・SSP 2.9.35 の追加）。**要件定義のモデル**: Opus（照合の 1 段を足すだけで、順や並行の新しい約束を作らない）。
- **議題の候補**:
  1. MD5 を外のクレート（`md-5`）で入れるか、自前で書くか（推し: `md-5`）。
  2. 素性に UUID を持たせるか、要るときに計算するか（推し: 目録を作るときに計算して持つ）。
  3. インストール済みの中で同じ UUID が複数あるとき（`\![call,ghost]`・`\![change,*]`・`--ghost`）の選び方（ukadoc は raiseother の一族の分しか書いていない＝SSP で測る）。
  4. プロパティの括弧の中の大小を、どこで区別するか（`key.rs` で小文字化を止めるか、照合の側で原文を持つか）。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- **前提の変化**: `other-ghost-talk` が着地した。raiseother の一族の宛先は `crates/areka-session/src/other_ghost_target.rs`（95）の `by_name` が解く。`Missing` を返す手前に UUID の照合を足す。待つ相手はもう無い。
- **古くなった記述**: 「MD5 のクレートも無い」は正しいが、自前の MD5 は在る（`crates/areka-update/src/md5.rs`・OS の CNG を呼ぶ・crate の中だけの口）。議題 1 は「`md-5` を足す・CNG の口を分け合う」の 2 つで比べる。CNG の道なら `Cargo.lock` と `THIRD-PARTY-NOTICES.md` は `base64` の分だけになる。
- **写しは無くなった**: `readme/opener.rs` は `find_by_name_or_folder` をそのまま呼ぶ＝シェルとバルーンの照合は 1 か所に足せば済む。`freeshell-install` で最上位の `shell/` のシェルも候補に入る。
- **正典の追加（ukadoc の MCP・12-23）**: `ghostlist(UUID)`・`activeghostlist(UUID)` は、同じ UUID が複数あれば並びの先頭。議題 3 の、インストール済みの中での選び方の手がかりになる。
- **台帳**: `uuid` などの行は、正典の写しを更新する `ukadoc-catalog-refresh` が先に要る見込み（行を足せるかを要件で確かめる）。
- **触るファイル**: 起票の一覧に `other_ghost_target.rs` を足し、`readme/opener.rs` を外す。**規模**: M（14〜18）。**先に要るもの**: 無し。
- **同じファイルを作り直す相手**: `ghost-material-metadata`（`catalog.rs` の `Identity`）・`master-folder-resolve`（`catalog.rs`）。
- **優先度の区分**: C。**要件定義のモデル**: Opus。

## 申し送り（`ghost-material-metadata` より・2026-12-24）

- 素材 ID の id の所には、UUID の形も書ける。そのときの照合は、この spec の計算と照合を使う（`ghost-material-metadata` の要件 3.12）。
- 後に着地した側がつなぐ。
- 出どころ: `ghost-material-metadata/requirements.md`「次の棚卸へ渡すこと」。

## 申し送り（`master-folder-resolve` より・2026-12-24）

- `master-folder-resolve` は、master の場所を `&GhostHome` という型で渡す。後に着地した側が、`ghost_uuid_keys` と `master_descript_keys` の引数をこの形に合わせる。
- 設計の `ghost_uuid_keys(ghost_dir: &Path)` と引数の型が合わない。`master-folder-resolve` が先に着地していれば、実装を始めるときの /kiro-validate-design で直す。
- 出どころ: `master-folder-resolve/design.md`「討議で決めたことと残る危険」と「Non-Goals」。

## 申し送り（`crate-tangle-owners` より・2026-12-24）

- `areka-ghost` で `is_uuid_shape` を再公開しない。使う所が `areka_sylphya::key` から直接引く。
- 設計とタスクの文は、この形に直してある。
- 出どころ: `completed/crate-tangle-owners/design.md`「再公開を足す 5 本」。

## 申し送り（`double-boot-guard` より・2027-01-02・着地）

- **変わった事実**: 2 つ目の areka の `--ghost` は、動いている areka へ渡る。絶対パスは `GhostPoint::Path`、ほかの値は `GhostPoint::Name` で、名前は `crates/areka-session/src/boot_handoff.rs` が起動のときと同じ `resolve_switch_target` で引く。この関数の `GhostSpec::Name` の枝に UUID の照合を足せば、引き渡しでも UUID が効く。
- **見直しが要る論点**: 引き渡しを通った UUID の値で、もう動いているゴーストと、まだ動いていないゴーストの両方が見つかるかを、試験で確かめる。`/` で始まる値は `cli/parse.rs` が読んだ後の値が渡るので、足す処理は無い見込み。
- **参照先**: `completed/double-boot-guard/design.md`の `serve_ghost_point`。
