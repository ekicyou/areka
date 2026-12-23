# 設計の検証: shell-descript-default-surface

- 対象: `8d4354c` の `design.md` と `requirements.md`。`research.md` と、`origin/main`（`3f30b32`）に在る関連 spec の設計も読んだ。
- 調べ方: 設計が挙げる関数・行・呼び出し元をソースと突き合わせた。Linux のセッションなので、ビルド・テスト・SSP の測りはしていない。
- 開発者への質問はしていない。判断が要る点は「設計の話し合いで決める事」に置いた。

## まとめ

**判定は GO。** 読み手 1 つで値を決め、`ShellWorldSource` と `SerikoReplace::Shell` の 2 つの道で運ぶ形は、今のコードにそのまま載る。成功する切り替えでは、途中の名指しも新しいシェルの既定の面になり、要件 3.3 を満たす。直す点は 3 つで、どれも設計の骨組みを変えない。

## 重大な指摘

### 🔴 指摘 1: 頼んだ後に失敗すると、途中に名指しされたスコープの絵が出ず、要件 3.3 の文と合わない

- **問題**: 設計は、途中に名指しされた 3 人目以降の窓は作られるが、選んだ面の指令は当てられないと書く。ソースでもそのとおりだった。要件 3.3 は「差し替えを頼んでから終わるまで」の名指しに面を出すと決め、失敗した場合を除いていない。要件 3.7 が決めるのは面の選び方だけで、面を出さなくてよいとは書いていない。
- **影響**: 選んだ番号が元のシェルに在っても、窓は空のまま残る。seriko は面を出したつもりなので、同じ番号の `\s` でも名指しでも直らない。設計は要件 3.7 の範囲として閉じており、3.3 の例外だと書いていない。
- **提案**: 次のどちらかを選ぶ。**⑴ を推す。**
  - ⑴ `step_committed` の失敗の腕で、戻る前に `settle_after_switch(wiring, seat, world, None)` を呼ぶ。元の材料で窓を作り、預かった指令をその作成待ちへ移し、seriko に面を出し直させる。元のシェルへ戻す道ではないので、Non-Goals に触れない。選んだ番号が元のシェルに無ければ絵は出ないので、その場合だけを対応表に残す。
  - ⑵ 今の作りのままにし、要件 3.3 に「頼んだ後の失敗では 3.7 に従い、面が出ないことがある」と足す。
- **要件**: 3.3・3.7・4.6
- **設計の場所**: 「差し替えを頼んだ後の失敗」の表の最後の行と「途中に名指しされていた 3 人目以降」、「Open Questions / Risks」
- **ソース**: `frame/switch.rs:548-561`（後始末を呼ばずに戻る）、`frame/scope_add.rs:603`（預かりを移すのは `settle_after_switch` だけ）、`areka-seriko/src/actor_scope.rs:40`（面が決まっていれば選び直さない）、`areka-seriko/src/actor.rs:684`（変わったときだけ指令を出す）

### 🔴 指摘 2: プロパティの既定の面を替える場所が、`OnShellChanged` を送った後になりうる

- **問題**: 「ほかの spec との合わせ方」の `currentghost-property-others` の行 ⑴ は、`set_defaults` を「`step_committed` で `swap_shell_sources` へ渡す前」に呼ぶと書く。この場所は `finish_shell` の後である。`finish_shell` は最後に `OnShellChanged` を kanade のスレッドへ送る。
- **影響**: SHIORI が `OnShellChanged` の中で `currentghost.scope(0).seriko.defaultsurface` を読むと、前のシェルの番号が返ることがある。切り替えの後に読むので、要件 3.8 に反する。2 つのスレッドの速さで結果が変わり、テストでも見つけにくい。
- **提案**: 呼ぶ場所を「`finish_shell` の中の `set_shell` と同じ所で、`OnShellChanged` を送る前」に直す。材料は `shell_source` から、`finish_shell` を呼ぶ前に取り出して渡す。⑶ のテストに「`OnShellChanged` を送った時点で新しい値である」を足す。
- **要件**: 3.8
- **設計の場所**: 「ほかの spec との合わせ方」の `currentghost-property-others` の行
- **ソース**: `frame/switch.rs:592-599`（`finish_shell` → `swap_shell_sources` の順）、同 `794-802`（`OnShellChanged`）。`currentghost-property-others/design.md` の 292・392 行は、`set_shell` を `finish_shell` に置く

### 🔴 指摘 3: 3 つの受け入れの条件に、最後まで確かめるテストが無い

- **問題**: 値が届くことは確かめるが、結果の窓を確かめない条件が在る。
  - 3.3: seriko が選ぶ番号だけを見る。預かった指令が、後始末の後に新しい窓へ当たるまでを見るシェルの切り替えのテストが無い。近い今のテスト（`scope_delta_tests.rs:331`）はバルーンの切り替えで、番号も手で渡している。
  - 3.2: 組み立ての依頼が運ぶ値だけを見る。`build_scope` が `shell.default_surfaces` で測った窓の大きさを見ない。
  - 2.1: ゴーストの読み直しの戻り先（`frame/attach.rs:298`）に、シェルの値を通すテストが無い。
- **影響**: 要件 4.2 は、測った大きさと 3 人目の名指しの面を求める。今の一覧では、途中の 1 か所のつなぎ忘れを見逃す。
- **提案**:
  - `scope_default_surface_tests.rs` に、`Committed` の間に名指しし、後始末の後の作成待ちが新しい番号の指令を持つことを足す。
  - 同じ所で、今の `Rig::deliver_real` を使い、足した窓の大きさが新しいシェルの既定の面の大きさであることを見る。
  - 読み直しは、シェルにだけ値を書いた資産を `run_attach_phase` に通し、戻り先の番号を見る。
  - `the_added_window_and_the_named_surface_change_together` は、往復のたびに作成待ちを届けるか取り消す。残したまま次の切り替えへ進むと、`ensure_scope` が早く戻り、2 回目の依頼が出ない（`scope_add.rs` の `ensure_scope` の先頭）。
- **要件**: 2.1・3.2・3.3・4.2
- **設計の場所**: 「Testing Strategy」

## 良い点

- **片方だけ古い値になる道を、型でなくしている。** 既定の面を `ShellWorldSource` に入れ、`ScopeSources` と `ScopeBuildRequest` の欄を消すので、面の表と既定の面は必ず一緒に替わる。`ShellWorldSource::new` を呼ぶのは `assets.rs:478` の 1 か所だけで、起動も切り替えもそこを通る。
- **候補と番号の集合を同じ解決器で替えるので、途中の名指しの食い違いが消える。** 集合の写しも、入れ替えの口も増えない。

## 確かめた事

### 途中の名指し（要件 3.3）の道筋

切り替えが成功するときは、次の順で面が出る。設計の図と合う。

1. `commit` が `SerikoReplace::Shell` を送り、同じフレームで段が `Committed` になる。`cancel_pending` が作成待ちを取り消し、名指しの世代（`naming_generation`）を進める。走っている台本は、もう名指ししたスコープも名指しし直す。
2. seriko は `Replace` で解決器と候補を替える。受け口は届いた順に捌くので、その後の名指しは新しい候補と新しい集合で選ぶ。
3. 表示の指令は `route` が `committed_held` へ預かる（`scope_add.rs:119-133`）。名指しの線は `sync_named_scopes` が取り出さずに残す（同 283）。
4. 後始末は `swap_shell_sources` の後に `settle_after_switch` を呼ぶ。名指しを取り出して新しい材料で窓を頼み、預かった指令を作成待ちへ移し、seriko に面を出し直させる。
5. 窓の装着（`attach_scope`）は、シェルの最初の面を自分では出さない。絵が出るのは、預かった指令か出し直しが当たったときだけである。このため、4 を通らない失敗の道では窓が空になる（指摘 1）。

### 「差し替えを頼んだ後の失敗」の表

表の行をソースと突き合わせた。新しくなる物と元のまま残る物の分け方は、下の「事実の直し」の 1・2 を除いて正しい。

### `seriko-missing-surface-default` への依存

- 今のソースに `SurfaceResolver::fallback()` は無い。同 spec の設計は、`with_fallback`・`fallback`・`ActorRig::with_resolver` を足し、起動と `Replace` の両方の解決器に集合を持たせる。着地していれば、この設計はそのまま組める。
- 同 spec はタスクまで承認済みで、実装はまだである。設計は順を前提として書き、逆の順の仮の形も決めてあるので、依存の扱いは足りている。
- 集合が空の解決器では、名指しは面を出さず `warn!` を残す。今と同じである。`actor_scope_tests.rs` の `rig()` だけを直せばよいという記述も正しい。

### ほかの設計との一致

| spec | 結果 |
|---|---|
| `composite-shell` | 合う。同 spec の 172・597 行は、`SerikoReplace` に候補を足し、起動と差し替えで作り直すと決めている |
| `currentghost-property-others` | `ShownSurfaces::send_replaced` に候補を足す直しは正しい。`set_defaults` の場所は直す（指摘 2） |
| `balloon-canon-residue` | 決め方は合う。触るファイルは重なる（事実の直し 5） |
| `ghost-material-metadata` | 優先の順は合う。`main` の `crate-tangle-owners` が置き場を変えるので、書き足す（事実の直し 6） |
| `config-parse-diagnostics` | 合う。699 行の「ゴースト（番号つき）」を `(Ghost, Shell)` へ広げる約束は、730 行と同じ形である |

### 受け入れの条件とテスト

| 要件 | テスト |
|---|---|
| 1.1–1.6・1.8・2.3 | 純関数の表のテストが在る |
| 1.7 | 最上位のシェルのテストが在る。ほかのゴーストのシェルは同じ読み込みの関数を通るので、足さなくてよい |
| 2.1 | 起動・切り替え・名指しは在る。ゴーストの読み直しの戻り先が無い（指摘 3）。`\s` は 3.7 のテストが見る |
| 2.2 | `prepare_measures_with_the_shell_default_surface` |
| 2.4 | 新しいテストは無い。動きを変えないので、今のテストが通ることで確かめる。設計にそう書く |
| 2.5 | テストを足さない理由が設計に在る |
| 3.1・3.4・3.5・3.6・3.7 | 在る |
| 3.2・3.3 | 途中までは在る（指摘 3） |
| 3.8 | 後に着地する方が書く |
| 4.1–4.3 | 在る。4.2 は指摘 3 の分が足りない |
| 4.4–4.7 | 文書の条件。台帳は `ukadoc-survey` が見る |

ukadoc の 3 項目の優先の文と既定値は、2026-12-23 に引き直し、要件の引用と同じだった。

## 事実の直し（骨組みに影響しない）

1. **失敗の表「seriko の字の行き先…元のまま」**: 字の行き先の表は元のままだが、seriko が控えた `\s` の答えは `Replace` で新しいシェルの戻り先へ替わる（`areka-seriko/src/actor.rs:288`・`fall_back_text_surfaces`）。行を分ける。
2. **失敗の表に無い物**: 時間つきの移動は止まらずに続く。`on_shell_switched` を通らないためである（`frame/switch.rs:573-577`）。
3. **「荷物の世代が合わなければ」失敗する、という条件**: 世代の違う荷物は置き場に残り、返信の送り手も生きている（`adapter.rs:192-197`）。それだけでは脱落にならず、段は `Committed` で待ち続ける。脱落になるのは、荷物が無いか、seriko が止まったときである。299 行と 297 行を直す。
4. **`seriko-missing-surface-default` の直す所**: 決め 4 の理由だけでなく、決め 5 の「名指しの既定の面は今の `text_routing()` の集合のまま」も、この設計で合わなくなる。合わせ方の表に足す。
5. **`balloon-canon-residue` の「コードは重ならない」**: 同 spec は `areka-seriko/src/actor.rs`（791 行）・`areka-runtime/src/lib.rs`（787 行）・`frame/switch.rs`（937 行）も触る（同 design.md の 219・229・234 行）。行数を確かめるファイルに足す。
6. **`main` に入った 2 本**: 枝は `origin/main` より 3 コミット古い。`crate-tangle-owners` は、`ghost-material-metadata` の `shell_facts.rs` を `areka-runtime` へ移し、`DefaultSurfaces` の作り手を `pub` にすると決めた。設計の「`pub(crate)` の作り手を消す」を合わせる。`crate-tangle-src-folders` が先に着地したら、ファイルの道は対応表 `moved-files.tsv` で読み替える。
7. **頼む直前の名指し**: seriko が `Replace` の前に名指しを捌き、その指令が `commit` の後に UI へ届くと、古い番号の指令が預かられて新しいシェルの窓へ当たる。荷物に無いスコープは seriko が忘れているので、出し直しも起きない（`actor.rs:265`・`actor_scope.rs:165-168`）。頼む前の名指しなので要件 3.3 の外で、起きるのは 1 フレームの中の短い間だけである。今も同じ作りなので、制限として 1 行書けば足りる。

行番号・行数・呼び出しの数（`read_default_surfaces` の本番 2 か所とテスト 13 か所、`SerikoReplace::Shell` を組むテスト 9 か所、対応表の 383・459・463 行、台帳の 2724・3075・3464 行）は、どれもソースと合った。

## 最終の判定

**GO**

- **理由**: 今の層と依存の向きを守り、要件の全部に実装の道が在る。指摘は、失敗の腕の扱い・合わせ方の表の 1 行・テストの追加で直せて、設計を作り直す必要は無い。
- **残る危なさ**: 触る 3 つのクレートを、まだ 1 度も Windows で組んでいない。設計は、変える前の結果を採ることをタスクの先頭に置いている。

### 設計の話し合いで決める事

1. 指摘 1 の ⑴（失敗の腕で後始末の終わりだけを回す）と ⑵（要件 3.3 に例外を書く）のどちらにするか。推す案は ⑴。
2. 指摘 2 の場所の直しと、指摘 3 のテストの追加を入れるか。推す案は、どちらも入れる。
3. 事実の直し 1〜7 を `design.md` に入れるか。推す案は、全部入れる。

### 次の手順

上の 3 つを設計の話し合いで決めて `design.md` を直し、承認の後に `/kiro-spec-tasks shell-descript-default-surface` へ進む。実装の前に、`seriko-missing-surface-default` の着地を確かめ、この検証をもう 1 度行う。
