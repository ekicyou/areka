# 設計の検証: crate-tangle-owners

- 日付: 2026-12-23（UTC）
- 対象: `design.md`（コミット `29f58ce`）、ブランチの `0564f30`
- 方法: 設計の記述を今のソースと着地済みの設計に照らした。書き直し済みの写しで型検査し（x86_64 の Windows gnu 向け）、C8 の判定は決まりどおりの試作を作って、変更前と後のソースに当てた。リポジトリのソースは変えていない。テストの実行と先進坑は確かめていない。

## まとめ

順番・依存の行・部品の置き場は、今のコードで成り立つ。要件 46 件は全部が対応表に在る。直す必要があるのは C8 のクレートの名前の集め方で、書かれたとおりに作ると、正しいコードで見張りが失敗する。

## 重大な問題

### 🔴 1. 見張りが、areka-kanade の自分のモジュール `shiori` を別のクレートと取り違える

- **問題**: C8 の `workspace_crate_names` は `[lib]` の `name` も集める。`crates/areka-shiori-testdll/Cargo.toml` の `[lib]` は `name = "shiori"` なので、集まりに `shiori` が入る。areka-kanade の `src/lib.rs:75` の `pub use shiori::{ShioriBackend, …};` は自分のモジュールの公開だが、決まり 4 に当たる。試作では、再公開を全部消した後のソースでも 8 件が残った。「今は 1 つも無い」という設計の文は誤りである。
- **影響**: `the_three_crates_reexport_nothing_from_other_crates` が、正しく書き直した後も失敗する。C1 と C5 も同じ判定を使うので、`areka_kanade::ShioriBackend` を試験用の DLL の物とみなし、対象の数と書き直しの表を誤る。
- **直し方**: 集めるのを `[package]` の `name` だけにする。`[lib]` の名前がパッケージ名と違うのは、`use` で引けない試験用の DLL（`shiori`・`shiori_loadu`・`shiori_v4`）だけである。この形の試作は、変更前のソースで設計の挙げた 9 文（37 項目）だけに当たり、変更後は 0 件だった。`own_and_private_uses_are_ignored` に `pub use shiori::ShioriBackend;` を、`the_scan_sees_real_sources_and_names` に「名前の集まりに `shiori` が無い」を足す。「今は 1 つも無い」の文は、この理由に書き替える。
- **要件**: 2.5・5.2・7.5・7.6
- **設計の場所**: C8 の関数の形・決まり 4・「捕まえない物」の後の段落、C1 の手順 1、C5 の「持ち主の決め方」

ほかに重大な問題は無い。

## 良い点

- **途中でも組める順番になっている。** 引く側を直し終え、再公開をまだ残した状態を写しで作ると、全クレートの `cargo check --all-targets` が通った。再公開を消した後も、触る 12 クレートを 1 つずつ、本番だけ・`--all-targets`・`test-support` 付きで組めた。C6 の順 2 の「2 行が要る」も正しい。areka-runtime のテストの行を外すと `unresolved import areka_user_data` で止まった。
- **着地済みの設計との食い違いを、実装の前に文の単位で解いている。** C2 が引用した 7 本の字は、省略の `…` を除いてどれも実物に在る。`own_home` を足した `ShellSource` は、シェル自身の鍵と入れ物を使うのが合成シェルの取り込みだけなので成り立つ。`actor_swap_ratio` が使う `CastDecision`・`measure_char_native`・`DefaultSurfaces`・`MemoryDecoder` は、どれも areka-runtime から引ける。

## 確かめた事実

| 観点 | 結果 |
|---|---|
| `workspace_scan` の部品 | `strip_comments`・`manifest_lines`・`ManifestLine`・`mentions_crate`・`workspace_manifests`・`read_source`・`walk_workspace_sources`・`Hit`・`render` は在り、設計の使い方に合う |
| 着地済みの設計が足す再公開の形 | `pub use areka_sylphya::key::is_uuid_shape;` など、5 本が使う `pub use` の形は試作で当たった。`mcp-shiori-query` が定数を値で写す形にすれば当たらないが、C2 がその公開をやめる |
| 決まり 6 の別名の形 | `as` の別名・モジュールの取り込み・`{self as t}` は試作で当たった |
| 記憶の根のパス | `app_profile_dir` と `migrate_source` の 3 か所は、同じ順の `join` 2 回なので、関数に替えても同じパスを返す |
| 配置の依存の先 | 写しの `cargo tree -e normal,dev` に areka-ghost と areka-kanade は無い |
| 文書コメントの中のコード | 消える道を `use` で引く物は無い |

## 軽い指摘

| # | 場所 | 指摘 | 直し方 |
|---|---|---|---|
| 1 | C3・C6 | C3 の呼び出し元に要る依存の行を足す時期が書かれていない。順の図では C6 が後なので、C3 の終わりで組めなくなる | C3 に「areka-placement・areka-ghost・areka-runtime の areka-user-data の行（areka-runtime は 2 行）を同じ段で足し、配置の areka-ghost の行を消す」と書く。C4 が当たるときは、配置の行は C4 の後に消す |
| 2 | C2 `composite-shell` | 部品の表の「`ShellLocator` \| present・placement」（`design.md:189`）が表に無い | 「present・runtime」に直す行を足す |
| 3 | C2 `composite-shell` | `measure_scope_sizes` と配置の `build_shell_assets` はゴーストのフォルダを受けていない。`ShellSource` に `ghost_dir` が要るので、口のほかに引数がもう 1 つ増える | 「起動の測り」の行に「`ghost_dir` も `measure_scope_sizes` から渡す」と足す |
| 4 | D7 | `<土台>/profile/areka` の本番の組み立ては、areka-session の `boot_config.rs:704`（`.` を土台にする代わりの値）にも在る | 同じ関数を呼ぶ形に替える。替えないなら、残す理由を D7 に書く |
| 5 | C5「残りが無いことの確かめ」 | C7 の前は、再公開の文そのもの（`contract.rs`・`sink.rs`・`talk.rs`・`real.rs`・areka-kanade の `lib.rs`）が残るので、そのまま数えると 0 にならない | 「C7 で消す文を除いて 0」とする |
| 6 | C8 決まり 6 | ファイル全体で名前を集めるので、`mod tests` の中の `use areka_talk::meta;` と、外の `pub use meta::X;`（自分のモジュール）を取り違える。今は当たる所が無い | 「捕まえない物」の後の段落に、誤って当たる形として足す |
| 7 | C8「捕まえない物」 | `Cargo.toml` で依存の名前を付け替えた形（`t = { package = "areka-talk" }`）と `r#` つきの名前は当たらない | 一覧に足す |
| 8 | 「確かめた範囲」 | 写しは dola の時刻の型を `dola::time::X` に直していて、D3 の `dola::X` とは違う。`dola` の根に 3 つの型が在るので、組める見込みは変わらない | 違いを 1 文書く |
| 9 | 「Linux で済ませた確かめ」 | クレートを 1 つずつ組む確かめは、この検証で済んだ | 状態を直す。`test-support` を持つ 4 クレートは機能を付けた形も通った |

## 判定

**GO（条件つき）**

- **理由**: 層の分け方・順番・依存の行は写しで裏付けが取れ、要件の漏れも無い。重大な問題は名前の集め方の 1 か所だけで、直し方も試作で確かめた。設計の組み立ては変わらない。
- **条件**: タスクを作る前に、重大な問題 1 を `design.md` に反映する。軽い指摘は 1〜3 を同じ時に直すことを勧める。
- **次の手順**: 設計の話し合いで上の直しを決め、`/kiro-spec-tasks crate-tangle-owners` に進む。
