# 設計検証レポート: dev-folder-alias

- 対象: `.kiro/specs/dev-folder-alias/design.md`（要件 `requirements.md`・研究 `research.md`）
- 実施: 2026-12-07・非対話（`kiro-validate-design` の手順: 分析 → 重大な問題 → 良い点 → GO/NO-GO）
- 判定: **GO**（下の重大な問題 2 件は設計の議論で直す。どちらも `vet_aliases`・`is_alias_origin`・入れ先の作り直しの所に閉じた直しで、構造の組み替えは要らない）

## 設計の総評

エイリアスを `BasewareRoots` の並びとは別の欄に持たせる形（研究の案 A）は、`roots()` を読む所（置き場の記憶・メニューの置き場の項目・`user_root()`・写しの判断・`log_roots`）を何も変えずにエイリアスから外せるので、要件 3.7 と写しの安全を構造で満たす。ウェーブ C36 の約束（`windows` を使うファイルに触らない・新しいファイルの置き場所）も守られており、実装の道筋ははっきりしている。残る危うさは「作業ツリーへ書かない」の守りが**パスの綴りの比べ**と**`BasewareRoots::new` が黙って層を落とす働き**に頼っている 2 点で、ここだけ固めれば実装へ進んでよい。

## コードとの突き合わせ（指定の 4 点）

| 点検 | 結果 |
|---|---|
| (a) 触るファイルに `windows` クレートが無いか | 変更表の本番ファイル 26 本すべてで `(^\|[^_:A-Za-z0-9])windows(_core\|_numerics)?::` と `use windows` が 0 件。行数も設計の記載どおり（例 `catalog_roots.rs` 301・`update/desk.rs` 819）。`TargetSpec {` の字面は本番 1 か所（`desk.rs`）＋設計が挙げたテスト 6 ファイルで漏れなし。 |
| (b) 並びの作り直しの所 | 本番の `BasewareRoots::new` は 7 か所: 出どころの `roots/resolve.rs:188`（この後でエイリアスを付ける）、持ち越しが要る `boot_config.rs:235` と `roots/edit.rs:103/133/170`、落とすのが働きの `catalog_roots.rs:189`（`install_root`）と `install/destination.rs:38`。`single()` は test-support の `single_env` だけ。`ctx.roots` への代入は `edit.rs:289`（上の 3 か所の結果）だけで、ほかは `clone()`。**黙ってエイリアスを落とす作り直しはほかに無い。** |
| (c) インストール・更新の書き込みの守り | 起動中のエイリアスのゴーストと同じ名前の `.nar`: 今の `destination_of` は `RunningGhost` を返し、`with_running` は `<作業フォルダ>` の 2 つ上（例 `D:\`）を根とみなすので、設計の 2 つの直し（`Elsewhere`・`with_running` の除外）が両方要り、両方とも設計にある。シェル・追加ファイルは `target_ghost = 今のゴーストのフォルダ名` なので `alias_target_refused` で止まる。起動の前のインストール（`before_boot_ports.rs`）は `running_dir: None`＋落とした並びで安全。`copy_for_write` は親が `<exe>\ghost`／`<exe>\balloon` のときだけ写す（`plan_copy`）ので、エイリアスが置き場の直下でない限り写らない。更新の `TargetSpec` は本番 1 か所で作られ、`prepare_targets` の写しも同じ条件。**ただし綴りで別の場所に見えるが実体が同じ・置き場の項目の中に入れ子のエイリアスは素通りする（重大な問題 1）。** |
| (d) `get_property` が新しいファイルの行の App の値を返すか | `rule_of` は名前の形の行を根・葉の行より先に当てるので `areka.alias.*` は `file()` の行に当たる。`Reader::lookup` → `Store::read(…, None, Home::File)` は `OVERLAY`（バルーン → シェル → ゴースト → アプリ）を重ねて読み、ほかの層は名前の書き手が `FixedWriterOnly` で断られるので App の値が返る。`Store::read_layer` が（名前, 値）を返すので `load_scope_raw` も素直に書ける。**成り立つ。** |

## 重大な問題

### 重大な問題 1: 作業ツリーの守りが綴りの比べだけで、ジャンクションと入れ子のエイリアスを見逃す

- **懸念**: `is_alias_origin` は「`same_root` と同じ鍵・実体は見ない」綴りの比べで、`vet_aliases` の `inside_root` も「置き場の `ghost\`・`balloon\` の直下」だけを飛ばす。そのため (1) この機能の前によく使われた回避策＝置き場の項目を作業ツリーへのジャンクションにしている（`mklink /J C:\areka\ghost\emo2 D:\repos\emo2`）状態でエイリアスを足すと、隠れた置き場の項目の実体が作業ツリーで、要件 7.2 の「置き場の方へ入れる」が作業ツリーへ書き込む。(2) 置き場のゴーストの中を指すシェル・バルーンのエイリアス（`emo2>C:\areka\ghost\emo2\shell\dev`）は、そのゴーストへのシェルの `.nar`（7.6 の道）とゴーストのネットワーク更新でエイリアスの先へ書き込む。
- **影響**: 要件 7.1・8.1・9.3（エイリアスの先へ書き込まない）が破れ、開発中のファイルが公開版で上書きされる。この spec がいちばん守りたい性質。
- **提案**: `vet_aliases`（起動の 1 回・I/O を持ってよい所）で、エイリアスの先と各置き場の `ghost\`・`balloon\` の下の項目を `std::fs::canonicalize` した実体で比べ、エイリアスの先が置き場の項目と同じ実体、またはその**下**（直下に限らない）にあれば `inside_root` で飛ばす。逆向き（置き場の項目がエイリアスの実体を含む・同じ）も同じ理由で飛ばす。標準ライブラリだけで書け、`windows` を使わない。`inside_root` を要件 6 の飛ばす理由に足すこと（OPEN QUESTION 5）も議論で確定する。
- **追跡**: 要件 7.1・7.2・7.6・8.1・9.3・6.1〜6.3
- **根拠**: design.md「AliasLayer」の `vet_aliases`・`is_alias_origin` の契約、「Open Questions / Risks」5

### 重大な問題 2: 入れ先の安全が「`BasewareRoots::new` は層を落とす」という暗黙の働きに乗っている

- **懸念**: インストールの入れ先（`install_root`・`CatalogDestinations::new`）は `BasewareRoots::new` で作り直してエイリアスを落とすことを安全の要にしているが、Revalidation Triggers は「`new` で作り直すとエイリアスが落ちる。持ち越すなら `with_roots`」と、`with_roots` へ寄せる方向に読める。後の直しで `destination.rs:38` を `roots.with_roots(kept)` へ「揃える」と、エイリアスの `GhostEntry.root` はエイリアスのフォルダそのもの（設計の決め）なので、`answer()` がエイリアスのフォルダを根として返し、`areka-nar` が作業ツリーの中（`<作業フォルダ>\ghost\<名>`）へ書く。型でも名前でも止まらない。
- **影響**: 要件 7.1・7.2 の守りが 1 行の「整理」で黙って外れる。今の設計の決定論テストは手続きの一周（`procedure_alias_tests.rs`）でしか見ておらず、入れ先の部品そのものの不変は固まらない。
- **提案**: 入れ先の 2 か所は `new` に頼らず、目的を名前に出す口（例 `roots.without_aliases()`）で作り直す。Revalidation Triggers の文を「持ち越すなら `with_roots`・入れ先は `without_aliases`」の 2 本に改める。`destination_tests.rs` に「エイリアス付きの並びで作った `CatalogDestinations` の答えは、どの名前でもエイリアスの下を指さない（起動中のゴーストがエイリアスでも）」の決定論テストを 1 本足す。
- **追跡**: 要件 7.1・7.2・7.4・11.2
- **根拠**: design.md「Architecture / Existing Architecture Analysis」（6 か所の作り直し）、「InstallGuard」、「Revalidation Triggers」、「Risks」2 項目め

## 良い点

1. **層を並びと別の欄に置いた選択**: `RootMark` に腕を足す案 B を退け、`roots()` を読む全部の所（置き場の記憶 `encode_memory`・メニュー・`user_root()`・`plan_copy`・`log_roots`）を無変更でエイリアスから外した。コードで確かめたとおり、写しの判断（`plan_copy`）も置き場の記憶も並びだけを見るので、3.7 と 9.2 が除外の書き忘れに左右されない。
2. **約束を守ったうえでのシェルの道の作り**: `windows` を使う `switch_assets.rs`・`ghost_session_handle.rs` に触れず、シェルの欄に絶対パスを入れる約束で全部のマウントの道へ届けている。`Path::join` は絶対パスを渡すとそのパスに置き換わるので、`switch_assets.rs:80` のような素通しの所も壊れない。名前の欄の読み手（メニューの印・`other_ghost_notice`・`seat_face`）は名前のまま使えるので、`LastShell` に名前を書く 9.4 とも整合している。要件の全項目が Traceability 表で部品と流れに当たっている。

## 最終判定

- **判定: GO**
- **理由**: 層の置き方・依存の向き・ウェーブ C36 の約束は正しく、指定の 4 点のうち (a)(b)(d) は成り立ち、(c) の穴は `vet_aliases` の比べ方と入れ先の作り直しの口という局所の直しで塞がる。設計の作り直しは要らない。
- **次の段取り**:
  1. 設計の議論（`/kiro-design-discussion dev-folder-alias`）で重大な問題 1・2 と OPEN QUESTION 1〜9 を議題にし、決まった形を design.md に反映する。
  2. 反映の後に `/kiro-spec-tasks dev-folder-alias` でタスクを作る。重大な問題 1 の実体の比べと、重大な問題 2 の入れ先の不変のテストを、インストール・更新の断りのタスクより前に置く。

## 補足（重大でない気付き）

- `set_property` の受け口は宛先のゴーストの席の `Kvs` で App の層へ書く。検査用の入口の席は App の層を書かない（`writes_app_scope`）ので、その席を宛先にしたときは今の `FAILED` になる。今の App の層の書きと同じ振る舞いなので直しは要らないが、`doc/ssp-mcp/areka-tools.md` の答えの表に足す 3 行と併せて説明書きを検討してよい。
- `Kvs::put` の失敗の記録（`PersistFailure.keys`）は `PersistKey` へ戻せる鍵だけを載せるので、エイリアスの鍵の書きの失敗では鍵の欄が空になる。受け口の info／warn に `kind` を載せる設計なので実害は無い。
