# ギャップ分析: crate-tangle-owners

- 日付: 2026-12-23（UTC）
- 対象のコード: main `42f78cf`（作業ブランチの `aaf26ec` は文書だけの差）
- 調べ方: ソースと着地した spec の文書の読み取り。ソースは、コメントと文字列を除いて `use` の木と本文中の道を展開して数えた。あわせて、リポジトリの外の写しで引っ越しと書き直しを実際に行い、Linux の上で型検査した。リポジトリのソースは変えていない。
- 要件は未承認（`approved: false`）。この文書は選択肢と根拠を並べ、決定はしない。

## 1. 要点

- **再公開の削除は、名前を付け替えるだけで成り立つ。** 写しで対象の再公開を全部消し、`.rs` 497 ファイルを機械で書き直すと、根のワークスペースの本番・テスト・例の全部が Windows 向けの型検査を通った。増えた行は差し引き 84 行。1,000 行を超えたファイルは無い。
- **要件 1.1 は、着地済みの 2 つの設計とぶつかる。** `composite-shell` と `ghost-material-metadata` は、どちらも配置（areka-placement）の本番のソースから areka-ghost を新しく使う。これらが先に実装されると、関数を移しても依存の行を消せない（3 章）。
- **要件の参考の「areka-runtime（テスト）」は足りない。** 記憶の根の関数を使う areka-runtime のテストの支えは、機能 `test-support` で本体のテストへ公開されている。`[dev-dependencies]` だけでは組めないことを写しで確かめた（4.2）。
- **型検査は Linux でもできる。** ただし Linux 向けのままでは大半のクレートが組めず、`x86_64-pc-windows-gnu` を指定する。テストの実行は Windows が要る（6 章）。
- 規模は M、リスクは中。書き直しは機械でできる。難しいのは、ほかの spec と触るファイルが重なることと、着手の順番である。

## 2. 今のコード

### 2.1 記憶の根の関数

`crates/areka-ghost/src/sylphya_wiring.rs:103`。中身は `base.join("profile").join("areka")` の 1 行で、記録もフォルダの読み書きもしない。使う所は 27 ファイル（areka-session 11・areka-ghost 6・areka-placement 5・areka 3・areka-runtime 2）。関数を直接確かめるテストは areka-ghost に無い（要件 6.3 の条件は今は当たらない）。

### 2.2 再公開

別のクレートの物を外へ出す `pub use` は次の 9 文だけ。

| 場所 | 出している物 |
|---|---|
| `areka-sakura/src/contract.rs:52・57・60` | areka-talk の 16 個 |
| `areka-sakura/src/contract.rs:71・77` | dola の `cue` 11 個と `time` 3 個 |
| `areka-kanade/src/talk.rs:10` | `areka_talk::*` |
| `areka-kanade/src/shiori/real.rs:42` | areka-shiori-client の `ABSENT_REFERENCE` |
| `areka-ghost/src/sink.rs:20・21` | areka-sakura の `talk_path` と、areka-talk の 4 個 |

`areka-sakura/src/lib.rs:54` の `pub use contract::*` と、`areka-kanade/src/lib.rs:81` の `pub use talk::{…}` が、これをクレートの根にも出している。

### 2.3 引く側

数え直した数は、要件の表と全部一致した。要件の表に無い分は次のとおり。

| 事柄 | 数 |
|---|---|
| areka-kanade の中で `crate::talk` を通す所 | `src/` 82 ファイル。クレート全体では 100 ファイルが変わった |
| areka-sakura の中で `crate::contract` を通して dola・areka-talk の物を引く所 | 16 ファイル |
| areka-ghost の中で `crate::sink` を通す所 | 2 ファイル |
| 写しで変わった `.rs` の合計 | 497（emo-text 123・kanade 100・runtime 64・seriko 63・session 46・ghost 32・areka 30・sakura 18・input 17・placement 3・先進坑 1）。引っ越しだけで変わったファイルは先に数えたので含まない |

- **再公開を消すと、対象の 3 クレート自身の中も組めなくなる。** `crate::contract::X` と `crate::talk::X` は再公開を通して見えている名前だからである。`contract.rs`・`sink.rs` が自分で使う分（`StartTalk`・`TalkId`・`PendingChoice`・`TimePoint`・`TalkMeta`）には、非公開の `use` を足す。
- **一括の取り込み**: `use areka_sakura::*`・`contract::*`・`talk::*` で引くソースは無い（上の再公開の 2 文だけ）。
- **トレイト**: `CueSink` は、メソッドを呼ぶ所の `use` も持ち主から引けば足りる。写しで不足は出なかった。
- **マクロ**: 再公開の道を展開の中に持つ `macro_rules!` は、写しの型検査では見つからなかった。
- **`use` の外の道**: `areka_sakura::contract::TalkCue` のように本文で名指す所が 20〜30 か所ある。`use` だけを直すと漏れる。

## 3. 着地済みの設計との重なり

### 3.1 配置から areka-ghost への新しい線（要件 1.1・7.4 とぶつかる）

| spec | 段階 | 配置に足す物 | areka-ghost から使う物 |
|---|---|---|---|
| `composite-shell` | タスクまで生成・実装可 | `areka-placement/src/shell_locator.rs` の `RootsShellLocator { roots: BasewareRoots }`（`design.md:59・146・303`） | `BasewareRoots`・`find_lender` |
| `ghost-material-metadata` | タスクまで生成 | `areka-placement/src/shell_facts.rs` の `FolderShellFacts`（`design.md:223-224・457・976-1000`） | `ShellFacts`・`ShellFactsSource`（`actor_swap.rs`） |

どちらも設計に「areka-ghost は areka-placement の下」と書いている。要件は「同じウェーブのほかの spec が `main` に入った後に実装する」としているので、今の順ではこの 2 本が先に入る。要件 1.6（一覧を報告して決めを得る）は発動するが、起きることは今の時点で分かっている。

選べる形:

| 案 | 中身 | 良い点 | 引き換え |
|---|---|---|---|
| ア | この spec のうち引っ越しだけを 2 本より先に実装し、2 本の設計の置き場を直してもらう | 線が 1 度も増えない | 着地済みの設計 2 本を直す。順番の約束が要る |
| イ | 2 本の後に実装し、`shell_locator.rs` と `shell_facts.rs` を areka-runtime へ移す | 2 本の設計はそのまま。areka-runtime は配置と areka-ghost の両方に依存しているので置ける | この spec の範囲（道と依存の行だけ）を超える。配置の中で実装を直に組む所が在れば、引数で受ける形へ直す |
| ウ | 口の型（`ShellFacts`・`BasewareRoots` など）を下の層へ降ろす | 配置に実装を残せる | 型の持ち主が変わる。要件の範囲の外で、`crate-tangle-interface` の仕事に近い |
| エ | 配置から areka-ghost への依存を認め、1.1 と 7.4 を「記憶の根の関数のためには依存しない」に弱める | 追加の作業が無い | brief の目的の 1 つを落とす |

イで足りるかは、2 本の実装が着地した形を見ないと決まらない（**要調査**）。`composite-shell` の探す口はトレイト `ShellLocator`（areka-emo-present が持つ）を通すので、実装だけを上へ移せる見込みがある。

### 3.2 再公開を使う・足す設計

- `balloon-markers`: `areka-sakura/src/contract.rs` に `SstpShow` の再公開を足し、areka-emo-text がそこから引く（`design.md:55・257`・`tasks.md:101`）。`tasks.md` は「文字の層は areka-talk に依存しない」と書く。この spec の決まりに直すと **areka-emo-text に areka-talk の本番の行が増える**。要件 4 の参考には無い。
- `ghost-uuid`: areka-ghost の `uuid` が areka-sylphya の `is_uuid_shape` を再公開する（`design.md:92・342`）。要件 2.6 に当たる。
- `ghost-material-metadata`: areka-session が areka-placement の `ratio_for` を再公開する（`design.md:1119`）。対象の 3 クレートの外なので、要件では触らない。

### 3.3 記憶の根の関数を使う・取り囲む設計

- `master-folder-resolve`: 呼び出しの引数が `GhostHome` の `master()` に変わる（`design.md:248`）。関数は変わらない。本番のソースの語の回数を許可表と比べる見張り `master_dir_guard_test.rs` を足すが、数えるのは `master` の綴りなので、道の書き直しでは回数は変わらない見込み。
- `ghost-material-metadata`: areka-ghost の新しいファイルが関数を使う（`design.md:54・798-800`）。
- `msix-app-identity`: areka-user-data に `windows-core` を足す。配置は既に `windows-core` に依存し、areka-ghost も `ghost-uuid` で依存するので、外部のクレートは増えない。

## 4. 引っ越し先と依存の行

### 4.1 記憶の根の関数の置き場

- areka-user-data の説明は「書ける根を使う形の判断・場所・記憶の置き場と、その手続きを areka と中継が共有する葉のクレート」。
- 同じクレートの `app_profile_dir`（`lib.rs:232`）と `establish.rs:310-311` も `<土台>/profile/areka` を組む。ただし土台が違う。areka-user-data の土台は**アプリの根**で、記憶の根の関数の土台は**ゴースト・シェル・バルーンのフォルダ**である。
- 2 つは綴りが偶然同じなのではない。areka-sylphya の `ScopeRoots`（ghost・shell・app・balloon）の 4 層に、同じ決まりで渡す根である。一方で「利用者ごとの書ける根」というクレートの目的からは、ゴーストの側の根は外れる。
- 今 areka-user-data に依存するのは areka-session・areka-mcp-bridge・real-run-kit（本番）と areka（テスト）。中継は、使わない関数を 1 つ余分に見ることになる。依存の輪はできない。
- areka-user-data の依存を縛るテストは無い。`structure.md:458` の「ワークスペース内の本番クレートへの依存は 0」は守れる。「依存の向き」の文には、areka-placement・areka-ghost・areka-runtime を足す。

| 置き場 | 増える依存の行 | 合う点 | 合わない点 |
|---|---|---|---|
| areka-user-data | 3 行（areka-placement・areka-ghost は本番、areka-runtime は任意の依存） | 「記憶の置き場」を持つクレート。同じ字の組み立てが既に在り、後で 1 つにできる | 説明を広げる必要がある |
| areka-sylphya | 0 行（呼び出し元の全部が既に本番で依存） | 根を受け取る `ScopeRoots` と同じ場所 | `persist/mod.rs:40-41` の「`profile/areka/` に取る運用は結線側の契約」「パスを解釈しない」に反する。要件 1.5 とも反する |
| areka-parsers | 0 行（呼び出し元の全部が既に本番で依存） | `master-folder-resolve` がゴーストのフォルダの型 `GhostHome` をここに置く | 伺かの資産を読むクレートに、areka だけの記憶の置き場を持ち込む。シェルとバルーンの根にも使うので `GhostHome` のメソッドには収まらない |

要件の仮の答え（areka-user-data）を妨げる物は見つからなかった。

### 4.2 `test-support` の落とし穴

`areka-runtime/src/frame.rs:371-373` は `frame_persist_test_support.rs` を `any(test, feature = "test-support")` で公開し、本体の `runtime_tests/` の 3 ファイルが使う。このファイルが記憶の根の関数を呼ぶ。

areka-runtime の `[dev-dependencies]` にだけ行を足した写しでは、本体を組むときに `unresolved import areka_user_data` で止まった。直すには、`areka-shiori-client`・`crash-report-kit` と同じ形にする:

```toml
test-support = ["dep:areka-user-data", …]
areka-user-data = { path = "../areka-user-data", optional = true }
```

要件 4.2 は「本番か、テストか」の 2 つしか決めていない。`test-support` で開くソースが使う依存の行を決める文が要る。areka-session・areka-input・areka-placement にも `test-support` で開くソースがあるが、要る行がどれも本番の依存に入るので、今は問題にならない。

### 4.3 写しで組めた依存の行

| クレート | 足した行 | 消した行 |
|---|---|---|
| areka-placement | areka-user-data | areka-ghost |
| areka-ghost | areka-user-data | — |
| areka-runtime | areka-talk・areka-user-data（任意） | — |
| areka-session | areka-talk・areka-sakura（テストから本番へ） | areka-sakura（テストの側） |
| areka-input | areka-talk・dola | areka-sakura |
| areka | areka-talk | — |
| areka-seriko | areka-talk（テスト） | — |
| 先進坑 q7-vertical | dola が要る（写しでは足していない） | — |

- areka-input と areka-session は、`[dev-dependencies]` の dola（`test-support` 付き）などの行を今のまま残す。
- areka-emo-text の areka-sakura の行は残る。本番の 6 ファイルが `cluster`・`held`・`reveal`・`strict`・`APPEND_TAG_CARRIER`・`FONT_TAG_CARRIER` を使う。
- 外部のクレートは増えない。`Cargo.lock` は自前のクレートの依存の行だけが動く。

### 4.4 前後の数（写し・通常の依存だけ・任意の依存は除く）

| 数 | 前 | 後 |
|---|---|---|
| 内部の依存の本数 | 124 | 130 |
| 重複した依存 | 73 | 77 |
| 配置の下のクレート | 15 | 10（6 つ消え、areka-user-data が増える） |
| 配置の依存の段 | 4 | 4 |
| いちばん深い段 | 8 | 8 |

段は 0 から数えた。重複の数え方は `crate-tangle-survey` の道具と違うことがあるので、絶対値でなく増減を見る。

## 5. 見張りと台帳への影響

| 見張り | 影響 |
|---|---|
| `log-capture-kit/tests/file_length_guard_test.rs`（1 ファイル 1,000 行） | 写しでは超過なし。近いのは `areka-emo-text/tests/visual_tree_answer_test.rs`（995 → 996）と `areka-kanade/src/actor.rs`（988 のまま）。先に着地する spec が行を足すと超えうる。`areka-kanade/src/schedule/events.rs`（1,000）は書き直しの対象ではない |
| `areka-emo-text/src/lib.rs` のファイルの一覧（純粋層 122 本の数と、`src/*.rs` の実物の突き合わせ） | ファイルを足さず消さないので影響なし。禁止の語にも、新しい道は当たらない |
| `areka-emo-text`・`areka`・`areka-session` の、ソースの字を読むテスト | 読むのは呼び出しの字で、`use` の道ではない。影響は見つからなかった |
| `with_default_guard_test`・`alloc_count_guard_test`（`Cargo.toml` を読む） | テストの道具のクレートの行だけを見る。影響なし |
| `areka-reactor/src/lib_tests.rs`（上の層への依存の禁止） | areka-reactor は触らない。影響なし |
| 束縛の見張り（`bindings_visibility_guard_test`・`tool-bindings --check`） | 束縛を触らないので影響なし |
| 記録の `target` の字（`areka_ghost::…`） | 動かす関数は記録を出さない。影響なし |

### 5.1 文書コメントのリンク

`cargo doc --document-private-items` の解けないリンクは、前が 239 件、書き直しだけをした写しが 259 件。増えた 20 件の内訳:

- `areka-sakura/src/contract.rs` と `areka-kanade/src/lib.rs` の `TalkDone`・`TalkEndReason`・`TalkCommand`・`ChoiceWaiting`・`StartTalk`・`TalkId`・`TalkCue`・`CueSink::choice_wait_kept`・`CueCommand::command_carrier`・`talk` など
- `areka-ghost/src/sink.rs` の `areka_sakura::contract::CueSink` 3 件
- `areka-kanade/src/msg.rs` と `schedule/types.rs` の `crate::talk` 4 件

全体テストに `cargo doc` の段は無いので、**要件 8.1 のリンクは、手で前後を比べないと確かめられない**。もともと 239 件が解けないので、合格の線は「増えない」にするのが現実的である。リンクでないコメントの道（`contract.rs:8・65・69`、`areka-sakura/src/lib.rs:53`、`areka-ghost/tests/ghost/spine_e2e_test.rs:5` など）は `cargo doc` にも出ないので、字で探す。

### 5.2 steering

直す所は、`tech.md:75`（dola を引くクレート・再輸出の文）、`structure.md:318・327・336・347・356`（依存の一覧）、`structure.md:454-458`（User Data Crate）。

## 6. 検証の方法

この Linux の机（cargo 1.97.0）で試した結果:

| 確かめ | 結果 |
|---|---|
| Linux 向けの `cargo check` | 通る: areka-talk・areka-sakura・areka-sylphya。通らない: areka-user-data（`std::os::windows`）・areka-kanade と areka-ghost（areka-shiori-client）・areka-placement・areka-emo-text・areka-runtime（areka-emo-atlas） |
| `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu` | **全クレートが通る。** 冷えた状態で約 2 分。`rustup target add` と、下の C コンパイラの代わりが要る |
| 同じ命令を書き直し後の写しで | 通る。新しい警告は 1 件（`sylphya_wiring.rs` の使わなくなった `PathBuf`）。消せば増減 0 |
| `areka-sakura` の Linux でのテスト | 前後とも 234 件合格・3 件不合格。不合格は `C:\` のパスの判定で、Linux で走らせたため |

- `rusqlite` が C のソースを組むので、gnu 向けのコンパイラが要る。型検査だけなら、何もせず空のファイルを作る台本を `CC_x86_64_pc_windows_gnu` と `AR_x86_64_pc_windows_gnu` に渡せば足りる。
- 型検査はリンクもテストの実行もしない。要件 6.2 と画面・記憶の動きは、Windows の PC の全体テストで確かめる。
- 32 ビットと arm64 の条件つきのソースは、x86_64 の型検査に出ない。i686 の gnu 向けは `windows-link` が組めず、確かめられなかった。msvc 向けは試していない。
- 機能の統合に注意する。ワークスペース全体で組むと `test-support` が必ず付くので、`cargo check -p <クレート>` も 1 つずつ走らせると、依存の行の不足が見つかる。
- 先進坑は、本線が `bevy_ecs` 0.20.1、先進坑の `Cargo.lock` が 0.19.1 なので、**今も組めない見込み**である（`World` の型が 2 つになる）。組んで確かめてはいない。要件 6.5 の「前から組めないとき」に当たる可能性が高い。

## 7. 要件と資産の対応

| 要件 | 今ある物 | 差 |
|---|---|---|
| 1 配置を離す | 関数 1 つ・areka-user-data | **Constraint**: `composite-shell`・`ghost-material-metadata` の新しい線（3.1） |
| 2 再公開を残さない | `pub use` 9 文 | Missing: 削除。**Constraint**: `areka_kanade::talk` は空のモジュールになり、2.5 の字面とぶつかる（10 章） |
| 3 引く側 | 約 500 ファイル | Missing: 書き直し。写しで成り立つと確認 |
| 4 依存の行 | `Cargo.toml` 8 つと先進坑 | **Constraint**: `test-support` の任意の依存が決まりに無い |
| 5 数え直し | 道具は無い | Unknown: `crate-tangle-survey` は brief だけ |
| 6 振る舞い | 今のテスト・全体テスト | Windows での実行が要る |
| 7 前後の数・防止 | 無い | Unknown: 道具・表・全体テストの段のどれも未定 |
| 8 コメントと文書 | 5.1・5.2 | Missing: リンクの前後の比べ方 |

## 8. 進め方の選択肢

| 案 | 中身 | 良い点 | 引き換え |
|---|---|---|---|
| A 一括 | 再公開を先に消し、組めるまで全部を直す | コンパイラが漏れを全部見つける。途中の形が残らない | 直し終わるまで約 500 ファイルが組めない。タスクごとの検証ができない |
| B 引く側から順に | クレートごとに `use` と依存の行を直し、再公開は最後に消す | どの段でも組めてテストが回る。クレートごとに分担できる | 最後に消すまで漏れが見えない。各段の終わりに数えて 0 を確かめる |
| C 分けて着地 | 引っ越し（約 30 ファイル）と再公開の整理を別の PR にする | 3.1 の順番の問題を、小さい方だけで先に解ける | 「1 機能 = 1 PR」の決まりから外れるので、spec を分けることになる |
| D 古い道に廃止の印を付けて残す | `#[deprecated]` で警告を出す | — | **成り立たない。** `pub use` に付けた印は、使う側に警告を出さなかった（1.97.0 の小さな見本で確認） |

A と B はどちらも、`use` の木を読んで持ち主ごとに分ける台本で書き直せる。写しでは、名前と持ち主の表を使う約 90 行の台本と `cargo fmt` で、手の直しなしに組めた。台本は道具として残さなくてよいが、要件 5.2（名前の一覧でなく持ち主で決める）に従うなら、表は着手のときの areka-talk と dola の公開の名前から作る。

B の順の例: ① 引っ越し ② areka-sakura・areka-kanade・areka-ghost の中 ③ areka-emo-text ④ areka-seriko ⑤ areka-runtime・areka-input・areka-session・areka ⑥ 再公開と使わない行の削除 ⑦ コメント・steering・表。③ と ④ は互いに待たない。

### 8.1 areka-kanade の中の `crate::talk`

クレートの中だけで見える `pub(crate) use` に替えれば、areka-kanade の書き直しは 100 ファイルから 20 ファイル弱に減る（外から引くテストの 15 ファイルと、宣言の 2〜3 ファイル）。今の要件 3.1 は「対象の 3 クレート自身の中も含む」と書くので、この形を採れない。

- 全部直す: 決まりが 1 つで済む。areka-kanade を触るほかの spec とぶつかる範囲が広い。
- 中だけ残す: 差分が約 80 ファイル減る。`ABSENT_REFERENCE` の扱い（要件 2.4）と同じ形になる。クレートの中を読む人には、持ち主が見えないままになる。

### 8.2 dola の道の書き方

dola の時刻の型は `dola::TimePoint` と `dola::time::TimePoint` のどちらでも引ける。今のソースは前者が大半（約 400 対 30）。`cue` の型は `dola::cue::` だけ。どちらも持ち主なので要件には反しないが、新しく書く側をどちらにするかを設計で 1 つに決める。

## 9. 再公開が戻るのを止める方法

| 方法 | 見つける時 | 費用 | 弱点 |
|---|---|---|---|
| `crate-tangle-survey` の表 | 道具を回したとき | この spec では表の値だけ | 道具は brief だけ。brief は全体テストの段にせず手で回す形を勧めているので、戻っても次に回すまで気付かない |
| `log-capture-kit/tests/` に見張りを 1 本足す | 毎回の全体テスト | 1 ファイル。`workspace_scan` に、ソースの走査・`Cargo.toml` の読み・依存の行の判定が既に在る。先例は `bindings_visibility_guard_test.rs` | 数え方が道具と 2 か所になる |
| 配置と 3 クレートのテストが自分の `Cargo.toml` とソースを読む | 毎回のテスト | 数十行ずつ。先例は `areka-reactor/src/lib_tests.rs` の上の層の一覧 | 4 か所に散る |
| `deny.toml` で areka-ghost に直接依存してよいクレートを限る | `-License` を付けた全体テストとリリース | 数行 | 直接の依存しか見ない。再公開は見ない。ふだんの全体テストでは走らない |

要件 7.4 は「後で増えたら赤になる」と書く。`crate-tangle-survey` が手で回す道具に決まると、表だけでは普段のテストで赤にならない。要件の仮の答え（表だけ）を保つか、2 行目を足すかは、`crate-tangle-survey` の要件の後に決めるのが安全である。

## 10. 要件の文で直すとよい所

1. **要件 4 の参考「areka-runtime（テスト）」**: 誤り。`test-support` で開く任意の依存が要る（4.2）。4.2 の本文にも、この種類の行の決まりを足す。
2. **要件 1.1・7.4**: `composite-shell`・`ghost-material-metadata` が先に着地すると、道と依存の行を変えるだけでは満たせない（3.1）。「Adjacent expectations」にもこの 2 本の配置の側の設計が書かれていない。
3. **要件 2.5 と 2.2**: `areka_kanade::talk` は areka-kanade が定義したモジュールなので、2.5 の字面では「今と同じ道で公開し続ける」対象になる。再公開を消すと中身が空になる。空のモジュールは消してよいと書く。
4. **要件 3.6 と 2.4**: 用語の「再公開」は外へ出すものだけを指すが、3.6 の「自分のクレートの中で…再公開」は `pub(crate) use` も含むように読める。8.1 の決めに合わせて書き分ける。
5. **要件 4 の参考**: `balloon-markers` の着地の後は、areka-emo-text に areka-talk の本番の行が要る（3.2）。
6. **要件 8.1「文書コメントのリンクは、新しい道で解ける」**: 今も 239 件が解けず、確かめる段も無い。「この変更で増えない」とすれば測れる。

## 11. 設計で決めること

1. 3.1 のぶつかりの解き方（ア〜エ）と、着手の順番。
2. 記憶の根の関数の置き場（4.1）。areka-user-data なら、`app_profile_dir` と `establish.rs` の同じ組み立てを、この関数へまとめるか。
3. areka-runtime の `test-support` への任意の依存の足し方（4.2）。
4. areka-kanade の中の `crate::talk` を直すか、`pub(crate)` で残すか（8.1）。
5. 進め方（8 章の A・B・C）と、書き直しに台本を使うか。
6. dola の時刻の型の道（8.2）。
7. 再公開が戻るのを止める方法（9 章）。
8. 検証の組み立て: 途中は gnu 向けの型検査、最後は Windows の全体テストとし、文書のリンクの前後の比べと、クレートを 1 つずつ組む確かめを入れるか（6 章・5.1）。
9. 先進坑を、組めるかどうかを確かめずに道と dola の行だけ直すか（6 章）。

## 12. 設計へ持ち越す調べ

- `composite-shell` と `ghost-material-metadata` の配置の側の新しいファイルを、areka-runtime へ移せるか。配置の中から実装を直に組む所が在るか。
- `crate-tangle-survey` の表が、クレートごとの再公開の数と、特定の依存の線の禁止を表せるか。全体テストの段になるか。
- 着手の時点の `main` での数え直しと、走っている spec との重なり（`areka-emo-text`・`areka-kanade`・`areka-runtime` を触る spec の全部）。
- 先進坑が今も組めないことの確認。

## 13. 規模とリスク

- **規模: M（3〜7 日）**。書き直しは機械でできるが、約 500 ファイルの見直しと Windows での全体テストが要る。3.1 のイを選ぶと、ファイルの引っ越しの分が増える。
- **リスク: 中**。型の間違いはコンパイラが見つける。残るのは、ほかの spec との差分のぶつかりと、配置から areka-ghost への新しい線である。

**設計へ渡す見立て**: 進め方は B、置き場は areka-user-data が、この調べで分かった制約といちばん少なくぶつかる。どちらも決めるのは討議と設計である。

## 14. 追記: 要件の話し合いの前に確かめたこと（2026-12-23・main `ffbd579`）

- **3.1 のイは成り立つ見込み。** `composite-shell` の `ShellSource` は `&dyn ShellLocator` を、`ghost-material-metadata` の判定は `&dyn ShellFactsSource` を引数で受ける。実装の構造体だけを areka-runtime に置き、配置へは口で渡せる。`composite-shell` の「起動の測り」（配置の `prepare_ghost_windows_for_shell`）は、根の並びでなく `&dyn ShellLocator` を受ける形にする。`swap_default_surfaces` は areka-ghost を使わないので、配置に残せる。
- **実装の順。** 2 本は v0.5.0 の spec で、この spec は v0.4.0 の割り込みの予定なので、ふつうはこの spec が先になる。
- **`crate-tangle-survey` の要件**（ブランチの上で確定・`main` には未着地）: 道具の名前は `crate-survey`。許す値の表は、クレートごとの再公開の数（項目で数える・制限の付かない `pub use` だけ）と、クレート A から B への依存の有無（通常の依存とテストの依存を分ける）を門にできる。`tools/test-all.ps1` の段にはしない。式の中に直接書いた道は数えない。
- **`mcp-shiori-query`**: `areka-kanade/src/shiori/real.rs` に、頭の文字列と `has_prefix` の再公開を足す（`design.md:186・414`）。頭の文字列は `areka_kanade::pass_thru::MCP_PASS_THRU` としても外へ出す。要件 2.6 に当たる。

## 15. 設計の段の記録（2026-12-23・main `1d633ce` まで）

- **調べの種類**: 今あるコードへの変更なので、軽い調べ（design-discovery-light）にした。1〜14 章の結果を使い、足りない所だけを読んだ。外の資料は要らなかった。
- **使ったスキル**: `kiro-spec-design` の 4 つの決まりと、`japanese-writing`（文の書き方）。

### 15.1 新しく分かったこと

| 事柄 | 中身 | 効く所 |
|---|---|---|
| `composite-shell` は、口を渡すだけでは足りない（14 章の 1 つ目の訂正） | `ShellSource` が、出すシェル自身の `key` と `home` を呼び手に求める。作る関数 `lender_home`・`root_key` は areka-ghost に在る。`root_key` は `pub(crate)` | 設計の C2。口に `own_home` を足す |
| `ghost-material-metadata` は、部品が 2 つ | `actor_swap_ratio.rs` の `ratio_for(&CastDecision, …)` も areka-ghost の型を取る。3.1 の表と 14 章は `shell_facts.rs` だけを挙げていた | C2・C4 |
| `swap_default_surfaces` | areka-ghost を使わないので配置にも残せるが、使うのは移す 2 つの部品だけなので一緒に移す | C4 |
| 4.3 の areka-runtime の行の補い | 任意の依存に加えて `[dev-dependencies]` の行も要る。写しはワークスペース全体で組んだので、`test-support` が必ず付き、不足が見えなかった。先例は同じクレートの `areka-shiori-client`・`crash-report-kit`。クレートを 1 つだけ組む確かめは、まだしていない | C6・C11 |
| 再公開を足す設計が、あと 2 本 | `shiori-capability-notify`（`real.rs` に `announced_references`）と、着地したばかりの `click-wait-tag`（`contract.rs`） | C2 |
| 同じ日に着地したほかの設計 | `balloon-offset-rescale-fix`・`config-parse-diagnostics`・`ghost-communicate` に、対象の 3 クレートの再公開も、配置から areka-ghost への新しい線も無い。`config-parse-diagnostics` は配置で `MAX_WINDOW_SCOPE` を再公開するが、対象の外 | — |
| `mcp-shiori-query` の公開する定数 | areka-kanade の外で使うのは areka の `mcp/query_shiori.rs` だけ。関数 `PassThru::mcp` で足りる | C2 |
| 名指しの中継 | `use a::X; pub use self::X;` と `pub(crate) use` を通した形は E0364 で組めない。`use a as t; pub use t::X;` と `use a::meta; pub use meta::X;` は組める（rustc の小さな見本） | C8 の決まり 6 |
| `crate-survey` の表 | `reexports` は `class` が必須、`reason` は空にできない。守れている `dep_edge` は `ABSENT` を出さない | C9 |

### 15.2 まとめ方の検討

- **一般化**: 再公開の 3 クレートと、後から足される再公開は、「道の先頭が別のワークスペースのクレート」の 1 つの決まりで扱える。数え直し・書き直し・見張りが同じ決まりを使う。
- **作るか、在る物を使うか**: 見張りは `workspace_scan` の部品を使い、`use` の木の読みだけを足す。`syn` は新しい依存になるので使わない。`deny.toml` は再公開を見ず、`-License` のときしか走らない。
- **減らした物**: 書き直しの台本は道具として残さない。`limits.toml` に型ごとの `non_owner_routes` の行を足さない。`pub(crate) use` の見張りは作らず、最後の数え直しで見る。

### 15.3 見直しの結果

見直しの関門は、1 回の直しの後に通った。要件 46 件は全部が対応表に在り、C2 で引用した文書の字は、`main` `1d633ce` の文書にどれも 1 か所だけ在る。直したのは、`dep_edge` の `ABSENT` の説明と、`click-wait-tag` の追加である。
