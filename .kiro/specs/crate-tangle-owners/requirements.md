# Requirements Document

## Project Description (Input)
areka の開発者にとって、どのクレートが本当にどのクレートを使っているかが、`use` と `Cargo.toml` から読めない。型と関数が、持ち主でないクレートを通って引かれているためである。同じ型に入口が 2〜3 つあり、記憶の置き場を組む 1 行の関数のために、配置（areka-placement）がゴーストの結線の層（areka-ghost）へ依存している。

この spec は、型と関数を持ち主のクレートから直接引く形にそろえる。`profile_areka_root` を areka-ghost の外へ移して配置から areka-ghost への依存を消し、areka-sakura・areka-kanade・areka-ghost の再公開を消し、使わなくなった依存の行を消す。振る舞いは変えない。詳細は `brief.md`。

## Introduction
この文書は、要件・設計・タスク分解だけを先に `main` へ入れるウェーブで書く。実装は後で別のセッションが行う。それまでにほかの spec の実装が着地して、触るファイルが増減するので、この文書は**ファイルの一覧でなく、どれを移し、どれを残すかの決まり**を書く。下の数は 2026-12-23 の main `42f78cf` の参考で、完了の条件には使わない。優先度の区分は A。

この文書で使う語:
- **持ち主**: 型・関数・定数・モジュールを定義しているクレート。今の `main` で対象になる持ち主は dola・areka-talk・areka-sakura・areka-shiori-client の 4 つ。
- **再公開**: 別のクレートが定義した物を `pub use` で自分の名前の下に出し、クレートの外から引けるようにすること。同じクレートの中で道を短くする `pub use` は含まない。
- **対象の 3 クレート**: 再公開を消す areka-sakura・areka-kanade・areka-ghost。
- **引く側**: 対象の 3 クレートの再公開を通して物を引いている全部のソース。対象の 3 クレート自身の中も含む。
- **記憶の根の関数**: `profile_areka_root`。フォルダを 1 つ受け取り、その下の `profile/areka` のパスを返す。
- **本番の依存**・**テストの依存**: `Cargo.toml` の `[dependencies]` の行と `[dev-dependencies]` の行。

## 調べて分かったこと

2026-12-23 に main `42f78cf` のソースを、コメントと文字列を除いて数えた。引く側の数はファイルの数で、本番とテストの両方を含む。

| 事柄 | 分かったこと |
|---|---|
| 配置 → areka-ghost | 配置のソースが areka-ghost から引くのは、テストも含めて記憶の根の関数だけ。関数が移れば依存の行を消せる |
| 依存を消した結果 | 配置の下から areka-ghost・areka-kanade・areka-sakura・areka-talk・areka-shiori-client・areka-shiori-host-ipc の 6 クレートが消える。**配置の依存の段は 4 のまま下がらない**。areka-emo-present を通る道も同じ長さのため。brief の「この 1 本の線のせいで段 4 まで上がっている」は当たらない |
| 記憶の根の関数を呼ぶ所 | areka-ghost・配置・areka-runtime（テストだけ）・areka-session（本番とテスト）・areka（テストだけ） |
| areka-sakura を通して dola か areka-talk の物を引く所 | areka-emo-text 123・areka-seriko 63・areka-runtime 59・areka-ghost 30・areka 26・areka-input 16・areka-session 1・先進坑（`crates/pilot/`）1。brief の「emo-text 23」は古い |
| areka-kanade を通して areka-talk の物を引く所 | areka-session 29・areka-runtime 9・areka-ghost 1・areka-input 1。ほかに areka-kanade の中 |
| areka-ghost の `sink` を通して引く所 | areka-talk の物が areka-session 9・areka-runtime 5・areka 2。areka-sakura の `talk_path` が areka-session 1（本番） |
| areka-sakura に固有の物を使う所 | areka-emo-text 49・areka-runtime 37・areka-ghost 14・areka-seriko 10・areka 9・先進坑 1。areka-input と areka-session は 0（`talk_path` を除く） |
| areka-kanade の `ABSENT_REFERENCE` | areka-shiori-client の定数の再公開。引いているのは areka-kanade の中だけ |
| 独立したワークスペースの先進坑 | `crates/pilot/examples/pilot-windows-rs-next/q7-vertical` が、道の依存で areka-sakura の再公開を引く。根のワークスペースのビルドとテストには現れない |
| 直接の依存の数 | 今まで再公開で済ませていたクレートに areka-talk などの行が要るので、直接の依存の行は増えうる。`crate-tangle-survey` の「重複した依存」の数も増えうる |
| 着地した spec の文書（再公開） | 再公開を新しく足す設計が 5 本ある。`balloon-markers` は areka-sakura に areka-talk の `SstpShow` を、`ghost-uuid` は areka-ghost に areka-sylphya の `is_uuid_shape` を、`mcp-shiori-query` は areka-kanade に通す見出しの頭の文字列と `has_prefix` を、`shiori-capability-notify` は areka-kanade に `announced_references` を足す。`click-wait-tag` も areka-sakura の `contract.rs` に再公開を足す |
| 着地した spec の文書（配置 → areka-ghost） | 配置の本番のソースから areka-ghost を新しく使う設計が 2 本ある。`composite-shell` は `shell_locator.rs`（`BasewareRoots`・`find_lender`）、`ghost-material-metadata` は `shell_facts.rs`（`ShellFacts`・`ShellFactsSource`）を配置に置く。どちらも v0.5.0 の spec |

## Boundary Context
- **In scope**:
  - 記憶の根の関数の引っ越しと、呼び出し元の全部。
  - 対象の 3 クレートの再公開の削除と、引く側の `use` と道の書き直し（本番・テスト・テストの支え・例・先進坑）。
  - 要る依存の行の追加と、この作業で使わなくなった依存の行の削除。
  - 配置から areka-ghost を使う部品（`composite-shell`・`ghost-material-metadata` が置く物）を areka-runtime に置くこと。先に着地していれば移し、まだなら 2 本の文書を直す。
  - 再公開と依存が戻るのを止める見張りのテスト 1 本。
  - 消えた道を書いているコメントと文書の直し。
- **Out of scope**:
  - 型と関数の名前・形・持ち主を変えること。記憶の根の関数と、1.6 の部品だけは置き場を変える。
  - 対象の 3 クレートのほかにある再公開（emo の各クレート・areka-runtime・areka-session・areka-input・areka-placement・wintf）。
  - areka-sakura が自分で定義した物の入口（`areka_sakura::X` と `areka_sakura::contract::X` の 2 通り）と、dola の中の複数の道を 1 つにそろえること。
  - 上の層を呼び返す口の束（`crate-tangle-interface`）、本体の中のテストの引っ越し（`crate-tangle-tests-home`）、ファイルのフォルダ分け（`crate-tangle-src-folders`）。
  - この作業の前から使われていなかった依存の行を探して消すこと。
- **Adjacent expectations**:
  - `crate-tangle-survey` が先に着地し、前後の数を測る道具と許す値の表を持っている。
  - `master-folder-resolve`・`ghost-material-metadata` は記憶の根の関数を使う設計で、`balloon-markers` は areka-sakura の再公開を使う設計である。先に着地した分は、この spec が新しい道へ直す。`ghost-uuid`・`mcp-shiori-query`・`click-wait-tag`・`shiori-capability-notify` が足す再公開も同じ。この spec の後に実装する分は、その spec が持ち主から引く。
  - `Cargo.lock` の依存の行が変わるので、実装のウェーブでは「依存を足す・外す spec は 1 本だけ」の席を取る。
  - 引く側が約 500 ファイルあるので、実装は `/release 0.4.0` の直後に、この spec だけのウェーブで行う。（決め 2）

## Requirements

### Requirement 1: 配置をゴーストの結線の層から離す
**Objective:** As a areka の開発者, I want 配置が areka-ghost に依存しないこと, so that 配置を直すときに、会話と SHIORI の通信の層を読まずに済む

#### Acceptance Criteria
1. The areka-placement shall 本番の依存にもテストの依存にも areka-ghost を持たず、別のクレートを通しても areka-ghost に届かない。
2. The ワークスペース shall 記憶の根の関数を areka-user-data の 1 か所だけで定義し、すべての呼び出し元がそこから直接引く。
3. The areka-ghost shall 記憶の根の関数を、定義としても再公開としても外へ出さない。
4. When 記憶の根の関数へ引っ越しの前と同じフォルダを渡す, the 記憶の根の関数 shall 引っ越しの前と同じパスを返し、ファイルやフォルダを読まず、作らない。
5. The areka-sylphya shall 今と同じく記憶の根を受け取るだけにし、`profile/areka` の組み立てを持たない。
6. When `composite-shell` か `ghost-material-metadata` が先に着地して、配置に areka-ghost を使う部品がある, the その部品 shall areka-runtime へ移り、配置は部品の実体でなく口（トレイト）を引数で受ける。（決め 1）
7. When この spec が先に着地する, the 実装の担当者 shall 着地の前に、2 本の spec の設計とタスクの「配置に置く」という記述を「areka-runtime に置く」へ直す。対象の 3 クレートに再公開を足す設計（今は `balloon-markers`・`click-wait-tag`・`ghost-uuid`・`mcp-shiori-query`・`shiori-capability-notify`）の記述も、持ち主から引く形へ直す。直す相手は着手の時点で探し直す。（決め 1・決め 8）
8. If 実装を始める時点の配置が、記憶の根の関数と 1.6 の部品のほかにも areka-ghost の物を引いている, the 実装の担当者 shall その物の一覧と移せるかどうかを開発者に報告し、決めを得てから 1.1 に進む。

### Requirement 2: 再公開を残さない
**Objective:** As a areka の開発者, I want 対象の 3 クレートが他のクレートの物を自分の名前で出さないこと, so that `use` の行を見れば本当の依存が分かる

#### Acceptance Criteria
1. The areka-sakura shall dola と areka-talk の物を再公開しない。
2. The areka-kanade shall areka-talk の物を、`areka_kanade::talk` の下にもクレートの根にも再公開しない。
3. The areka-ghost shall areka-talk の物と、areka-sakura の `talk_path` を再公開しない。
4. The areka-kanade shall areka-shiori-client の `ABSENT_REFERENCE` をクレートの外へ出さない。areka-kanade の中で境界の内側の名前として使うことは変えない。
5. The 対象の 3 クレート shall 自分で定義した型・関数・定数・モジュールを、今と同じ道で公開し続ける。再公開を消して中身が空になったモジュール（今は `areka_kanade::talk`）は消してよい。
6. If 実装を始める時点の対象の 3 クレートに、上に名前の無い別のクレートの物の再公開が増えている, the 実装 shall それも同じ決まりで消す。

### Requirement 3: 引く側を持ち主へ向ける
**Objective:** As a areka の開発者, I want どのソースも持ち主のクレートの名前で物を引くこと, so that 同じ型を何通りもの道で探さずに済む

#### Acceptance Criteria
1. The 引く側 shall dola の物を dola から、areka-talk の物を areka-talk から、areka-sakura の物を areka-sakura から直接引く。
2. The 引く側 shall 1 つの `use` に持ち主の違う物が混ざっているとき、持ち主ごとに分けて引く。
3. The 引く側 shall 道だけを変え、型・関数の名前、引数、戻り値を変えない。名前を隠すための別名も足さない。
4. The 書き直し shall 本番・単体テスト・結合テスト・テストの支え・例と、機能や対象の OS の条件でふだん組まれないソースを含む。
5. The 書き直し shall 根のワークスペースに入っていない先進坑も含む。
6. If 引く側が、消えた再公開の代わりに自分のクレートの中で別のクレートの物を再公開しようとする, the 実装 shall それを採らず、使う所で持ち主から引く。クレートの中だけで見える `pub(crate) use` も同じに扱う。2.4 の `ABSENT_REFERENCE` だけは例外とする。（決め 4）

### Requirement 4: 依存の行
**Objective:** As a areka の開発者, I want `Cargo.toml` の行がソースの使い方と合っていること, so that 依存の一覧をそのまま信じられる

#### Acceptance Criteria
1. When クレートのソースが持ち主の物を直接引く, the そのクレートの `Cargo.toml` shall その持ち主の行を持つ。
2. The 依存の行 shall 本番のソースが使うなら本番の依存に、テストと例だけが使うならテストの依存に置く。`test-support` の機能で開くソースだけが使うなら、その機能が有効にする任意の依存（`optional = true`）に置く。
3. When この作業の結果、あるクレートのどのソースも依存先の物を使わなくなった, the そのクレートの `Cargo.toml` shall その依存の行を持たない。本番のソースだけが使わなくなったときは、テストの依存へ移す。
4. While areka-emo-text が areka-sakura に固有の物を 1 つでも使っている, the areka-emo-text shall areka-sakura の依存の行を残し、固有の物を使う所だけが areka-sakura を引く。
5. The 依存の変更 shall ワークスペースの外のクレートを足さず、版を変えない。
6. The 依存の変更 shall 依存の輪を作らず、areka-user-data・areka-talk・dola に、今より上の層への依存を足さない。

参考（main `42f78cf`・着手のときに 4.1〜4.3 の決まりで決め直す）: 本番の areka-talk の行が新しく要るのは areka-runtime・areka-session・areka-input・areka、テストの行は areka-seriko。areka-input の dola はテストの依存から本番へ移り、areka-sakura の行は消える。areka-session の areka-sakura は `talk_path` のためにテストの依存から本番へ移る。areka-user-data の行が新しく要るのは areka-placement と areka-ghost（本番）、areka-runtime（`test-support` が有効にする任意の依存と、自分のテストのためのテストの依存の両方。テストの依存だけでは本体のテストが組めないことを写しで確かめた）。`balloon-markers` が先に着地していれば、areka-emo-text にも areka-talk の本番の行が要る。

### Requirement 5: 着手のときに対象を数え直す
**Objective:** As a 後で実装する担当者, I want 対象を決まりから求められること, so that この文書の後に着地した spec の分も漏らさない

#### Acceptance Criteria
1. When 実装を始める, the 実装の担当者 shall その時点の `main` で、記憶の根の関数の呼び出し元・再公開・引く側・依存の行を数え直す。
2. The 対象の判定 shall 物の名前の一覧でなく、その物がどのクレートで定義されているかで決める。
3. When 数え直した対象がこの文書の数や名前と違う, the 実装の担当者 shall 数え直したほうに従い、この文書の数に合わせない。
4. When 実装を始める, the 実装の担当者 shall その時点で走っているほかの spec と触るファイルが重なるかを数え、重なりがあれば開発者に報告する。

### Requirement 6: 振る舞いを変えない
**Objective:** As a areka の利用者, I want この整理の前と後で areka が同じに動くこと, so that 内部の整理で困らない

#### Acceptance Criteria
1. The areka shall 記憶の置き場・記憶の中身・会話・表示・入力・記録の文を、この spec の前と同じにする。
2. The 今あるテスト shall 期待する値とテストの数を変えずに全部通る。変えてよいのは、道と依存の行に関わる所だけとする。
3. If 記憶の根の関数を直接確かめるテストが areka-ghost にある, the 実装 shall そのテストを、期待する値を変えずに関数と同じクレートへ移す。
4. The 確かめ shall 根のワークスペースの本番・テスト・例が、`test-support` などの機能を付けた形も含めて、新しい警告なしで組めることを示す。
5. The 確かめ shall 先進坑が、この変更の前に組めていたなら、後でも組めることを示す。前から組めないときは、その理由を記録し、道の書き直しだけを行う。

### Requirement 7: 前後の数と、絡まり直しの防止
**Objective:** As a areka の開発者, I want ほどけた量を数で見て、戻ったら気付けること, so that 後の spec が再公開を足し直しても見逃さない

#### Acceptance Criteria
1. When 実装が終わる, the 実装の担当者 shall `crate-tangle-survey` の道具で着地の前後の数を測り、差を報告する。
2. The 報告 shall 対象の 3 クレートの再公開の数・同じ物を引く道の数・配置の下にあるクレートの数・依存の段・重複した依存の数を含む。
3. If 重複した依存の数が増えた, the 報告 shall 増えた依存の行と、その行を使うソースがあることを示す。持ち主から引くために要る行の増加は、失敗としない。
4. When 実装が終わる, the `crate-tangle-survey` の許す値の表 shall 対象の 3 クレートの再公開の上限と、配置から areka-ghost への依存（本番とテスト）の上限を 0 とする行を持つ。
5. The 全体テスト shall 対象の 3 クレートがワークスペースの別のクレートの物を外へ再公開したときと、配置の `Cargo.toml` に areka-ghost の行が入ったときに失敗する。失敗の文は、該当する場所と、持ち主から引くという決まりを示す。（決め 5）
6. The 見張り shall ほかのクレートの再公開や、同じクレートの中の `pub use` では失敗しない。

### Requirement 8: コメントと文書
**Objective:** As a areka の開発者, I want 説明が新しい道と合っていること, so that 消えた入口を探さずに済む

#### Acceptance Criteria
1. The ソースのコメント shall 消えた道を、正しい参照の道として書かない。文書コメントの解けないリンクの数は、この変更で増えない（main `42f78cf` で 239 件。全体テストに確かめる段が無いので、前後を手で比べる）。
2. The areka-user-data の説明 shall 記憶の根の関数を持つことを書く。
3. The steering（`structure.md`・`tech.md`） shall 依存の一覧、記憶の根の関数の置き場、dola を引くクレートの説明を、着地した形に合わせる。`tech.md` の「areka-input は areka-sakura の再輸出で dola の型を名指す」の文も直す。
4. The steering shall 「別のクレートの型は持ち主から引き、対象の 3 クレートで再公開しない」という決まりを 1 か所に書く。
5. The 文書の直し shall 完了した spec の文書（`.kiro/specs/completed/`）と履歴（`roadmap-history.md`）を書き換えない。

## 決めたこと

2026-12-23 の要件の話し合いで、7 件（決め 1〜7）を全部推奨案で決めた。決め 8 は同じ日の設計の話し合いで足した。承認は、開発者の指示（親セッションが条件に従って承認する）による。

| 番号 | 問い | 決め | 理由 | 要件 |
|---|---|---|---|---|
| 決め 1 | 配置から areka-ghost を新しく使う `composite-shell`・`ghost-material-metadata` の設計との食い違い | 配置は areka-ghost に依存しない。2 本の部品は areka-runtime に置く | どちらの設計も部品をトレイトの引数で受けるので、置き場だけを変えれば済む見込み。「先に `main` に入った設計に従う」の例外にする | 1.1・1.6・1.7 |
| 決め 2 | 実装の時期 | `/release 0.4.0` の直後に、この spec だけのウェーブで行う | 約 500 ファイルを触る。後の spec は初めから新しい道で書ける。`roadmap.md` の「v0.4.0 の割り込み」からの変更なので、登記は次の棚卸が行う | Boundary Context |
| 決め 3 | 記憶の根の関数の引っ越し先 | areka-user-data | 同じ `profile/areka` の組み立てを既に持つ。areka-sylphya は「パスを解釈しない」と決めている | 1.2・1.5 |
| 決め 4 | areka-ghost の `sink` の再公開と、areka-kanade の中の `crate::talk` の近道 | どちらも消す。`ABSENT_REFERENCE` は、外へ出すのだけをやめて中の名前を残す | 決まりを 1 つにする。`ABSENT_REFERENCE` には「areka-shiori-client を直接引く場所を絞る」という理由がある | 2.3・2.4・3.6 |
| 決め 5 | 再公開が戻るのを何で止めるか | 許す値の表に行を足し、全体テストで走る見張りを 1 本足す | 表は手で回す物なので、普段のテストで気付けない。再公開を足す設計が既に 5 本ある | 7.4・7.5・7.6 |
| 決め 6 | 根のワークスペースに入っていない先進坑を直すか | 道と依存の行だけを直す。組めるようにする作業はしない | areka-sakura を道の依存で引くので、放置すると直す所が増える | 3.5・6.5 |
| 決め 7 | 重複した依存の数が増えることを認めるか | 認めて、増えた行を報告する | 隠れていた依存が見えるようになった分である。減らすのは `crate-tangle-interface` の仕事とする | 7.3 |
| 決め 8 | 実装のときに文書を直す相手 | 配置の 2 本に、再公開を足す 5 本を加えた 7 本。着手の時点で一覧を作り直す | 直さずに実装すると見張りが失敗し、実装の途中で設計と食い違う。設計の話し合いで決めた | 1.7 |
