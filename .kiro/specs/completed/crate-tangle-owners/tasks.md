# Implementation Plan

> 直す決まり・置き換える文・テストの組み立てと判定は `design.md` の C1〜C11 に在る。ここには順番と、終わったと分かる形だけを書く。
> 実装はウェーブ C51 で、この spec だけで、Windows の PC の上で行う。
> 数は 2026-12-23 の main `42f78cf` の参考である。1.1 で数え直した値に従い、この文書の数に合わせない。
> **開発者の指示により、サブエージェントのチームで並べて進める。** 1 タスクずつ進める `/kiro-impl` の既定より、この組み方を優先する。係の分担・触ってよい物・組の割り方は `design.md` の「チームの組み方」に在る。
> 並べる段: ① 1.1・1.2・1.3・5.2（1.2 が終わるまで、ソースと依存の行を変えない。1.3 の突き合わせは 1.1 の後） → ② 2.1、続けて 2.2 → ③ 3.1〜3.5 → ④ 4.1 → ⑤ 4.2・5.1・5.3 → ⑥ 6。
> ③ は台本を全クレートに一度に当ててから手直しを分ける。完了の印は、タスクごとに「終わった姿」とレビューを満たしたときに付ける。
> 「触ったクレートのテスト」は `cargo test -p <クレート>` を指す。全体テストは `/kiro-complete` の 1 回だけで、ここでは走らせない。

- [x] 1. 着手前の数え直しと、書き直しの台本
- [x] 1.1 今の `main` で対象と前提を数え直す
  - `crate-survey` の実装が着地していることを見る。着地していなければ、始めずに開発者へ報告する
  - 対象の 3 クレートの再公開・記憶の根の関数の呼び出し元・配置が areka-ghost から引く物・関数を直接確かめるテスト・関わるクレートの今の依存の行を、名前でなく定義の場所で決めて数える。引く側の数は、台本のできる 1.3 で数える
  - 配置が、記憶の根の関数と「配置に入りうる 2 組の部品」のほかに areka-ghost の物を引いていれば、一覧と移せるかどうかを開発者に報告し、決めを得るまで先へ進まない
  - 走っているほかの spec と触るファイルが重なるかを数え、重なりがあれば開発者に報告する。`Cargo.lock` を変えるので、「依存を足す・外す spec は 1 本だけ」の席を取る
  - 部品の 2 本（`composite-shell`・`ghost-material-metadata`）と、再公開を足す 5 本が、着地済みか未実装かを 1 本ずつ決める
  - 終わった姿: 数えた値・この文書と違った点・7 本の状態が、このファイルの Implementation Notes に書かれている
  - _Boundary: C1_
  - _Dispatch: standard — 数の違いと重なりを読み取り、止めるかどうかを決める_
  - _Requirements: 1.8, 5.1, 5.2, 5.3, 5.4_
- [x] 1.2 着地の前の値を控える
  - コードを変える前に、`crate-survey` の細部のファイル・テストの名前の一覧・警告の数・解けない文書のリンクの数・`pub(crate) use` の数を取り、`target\` の下に置く
  - 先進坑が今組めるかを見る。組めなければ、最初の失敗を控える
  - 終わった姿: 前の値の数と置き場が Implementation Notes に在り、控えのファイルが全部在る
  - _Boundary: C1, C11_
  - _Dispatch: mechanical — 走らせる命令を設計が決めている_
  - _Requirements: 6.2, 6.4, 6.5, 7.1_
- [x] 1.3 持ち主の表を作り、道を書き直す台本を用意する
  - 台本は `target\` の下に置き、コミットしない。表はソースの再公開から作り、名前を手で書かない
  - 「書き直す」「数えるだけ」の 2 つの形を持たせ、`use` の木・`use` の外の道・対象の 3 クレート自身の中の道を扱う。手で直す形は場所を出す
  - 持ち主の混ざる `use`・入れ子の波かっこ・別名・本文の道・文字列とコメントの中の字の小さな見本で、答えを確かめる
  - 引く側の数を、数えるだけの形でクレートごとに数える
  - 終わった姿: 見本の答えが設計の決まりの表と合い、台本が表にした再公開の項目が 1.1 で数えた再公開と一致し、引く側の数がクレートごとに Implementation Notes に在る。ソースの差分は無い
  - _Boundary: C5_
  - _Dispatch: standard — `use` の木を読んで分ける処理を自分で組む_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 5.1, 5.2, 5.3_

- [x] 2. 記憶の根の関数を移し、配置を areka-ghost から離す
- [x] 2.1 記憶の根の関数を areka-user-data へ移す
  - 関数と説明を移し、同じ組み立てをしている 4 か所（areka-user-data の 3 か所と areka-session の逃げ道）も同じ関数を通す
  - 呼び出し元を全部新しい道へ直し、要る依存の行を同じ段で足す。areka-ghost には定義も再公開も残さない
  - areka-ghost に関数を直接確かめるテストが在れば、期待する値を変えずに一緒に移す
  - 返る値と、フォルダを作らないことを確かめるテストを 1 本足す
  - 配置に areka-ghost を使う部品が無ければ、配置の areka-ghost の行もここで消し、`cargo tree -p areka-placement -e normal,dev` に areka-ghost が無いことを見る
  - 終わった姿: 定義が 1 か所だけになり、`cargo check --workspace --all-targets`・areka-runtime の単独の `cargo check`（素と `--features test-support`）・触った 6 クレート（areka-user-data・areka-ghost・areka-placement・areka-runtime・areka-session・areka）のテストが緑である。areka-sylphya に差分が無い
  - _Boundary: C3_
  - _Dispatch: mechanical — 移す形と依存の行を設計が決めている_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 4.1, 4.2, 4.5, 4.6, 6.3, 8.2_
- [x] 2.2 先に着地した部品を areka-runtime へ移す
  - 1.1 で着地済みと決めた分だけを行う。どちらも未実装なら「当たる物なし」と Implementation Notes に書いて終える
  - 部品とそのテストを丸ごと移し、配置は口（トレイト）か値を引数で受ける形にする。部品の判断と期待する値は変えない
  - 配置の areka-ghost の行を消す
  - 終わった姿: `cargo tree -p areka-placement -e normal,dev` に areka-ghost が無く、移したテストが areka-runtime で同じ数だけ緑になる
  - _Boundary: C4_
  - _Dispatch: standard — 着地した形を読んで、口の受け渡しを組む_
  - _Requirements: 1.1, 1.6, 6.2_

- [x] 3. 引く側を、クレートごとに持ち主へ向ける
- [x] 3.1 areka-emo-text を直す
  - 台本で書き直して整形し、手で直す分を片付ける。依存の行は設計の決まりの順で決める。areka-sakura の行は、固有の物を使う間は残す
  - 1,000 行に近いテストのファイルが上限を超えないことを見る
  - 終わった姿: 台本の数えるだけの形がこのクレートで 0 件になり、クレート単独の `cargo check`（`--all-targets` と `--features test-support` も）に新しい警告が無く、areka-emo-text のテストが緑である
  - _Boundary: C5, C6_
  - _Dispatch: mechanical — 台本と依存の行の決まりどおりに替える_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.6, 4.1, 4.2, 4.3, 4.4_
- [x] 3.2 areka-seriko を直す
  - 3.1 と同じ手順で直す。依存の行の古い理由のコメントも直す
  - 終わった姿: 台本が 0 件・クレート単独の `cargo check` に新しい警告なし・areka-seriko のテストが緑
  - _Boundary: C5, C6_
  - _Dispatch: mechanical — 3.1 と同じ形_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.6, 4.1, 4.2, 4.3_
- [x] 3.3 areka-runtime を直す
  - 3.1 と同じ手順で直す。`test-support` を付けた形と付けない形の両方で、単独で組めることを見る
  - 終わった姿: 台本が 0 件・3 通りの `cargo check`（素・`--all-targets`・`--features test-support`）に新しい警告なし・areka-runtime のテストが緑
  - _Boundary: C5, C6_
  - _Dispatch: mechanical — 3.1 と同じ形_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.6, 4.1, 4.2, 4.3_
- [x] 3.4 areka-input・areka-session・areka を直す
  - 3.1 と同じ手順で、下の層から 1 クレートずつ直す。areka-ghost の再公開を通す道も持ち主へ替える
  - `mcp-shiori-query` が着地済みなら、台本で書き直す前に、MCP の頭で組を作る入口を areka-kanade に足し、areka はそれを呼ぶ形にする（C2 の表）。areka に areka-shiori-client の依存は足さない
  - 終わった姿: 3 クレートとも台本が 0 件・単独の `cargo check`（`test-support` を持つものはその形も）に新しい警告なし・テストが緑。使わなくなった依存の行が残っていない
  - _Boundary: C2, C5, C6_
  - _Dispatch: mechanical — 3.1 と同じ形_
  - _Requirements: 2.6, 3.1, 3.2, 3.3, 3.4, 3.6, 4.1, 4.2, 4.3_
- [x] 3.5 対象の 3 クレート自身の中と、先進坑を直す
  - areka-sakura・areka-kanade・areka-ghost の中で再公開を通して引いている所と、そのテストを直す。再公開の文はまだ消さない
  - 変えた行が `target_arch` などの条件の中に在れば、その対象でも `cargo check` する
  - 先進坑は道と依存の行だけを直し、固定の版の一覧は要る 1 行だけを手で足す。組めるようにする作業はしない
  - 終わった姿: 台本の全体の数が、再公開の文を除いて 0 件になり、3 クレートのテストが緑である。先進坑は、1.2 で組めていたなら組め、組めなかったなら前と同じ理由で止まる
  - _Boundary: C5, C6_
  - _Dispatch: mechanical — 台本と設計の表どおりに替える_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 4.1, 4.2, 4.5, 6.5_

- [x] 4. 再公開を消し、戻らないように見張る
- [x] 4.1 対象の 3 クレートの再公開を消す
  - 設計の表の再公開と、1.1 で見つかった表に無い再公開（着地済みの 5 本が足した物と、`mcp-shiori-query` の公開の定数を含む）を消す。自分が使う型には非公開の取り込みを足す。空になったモジュールは消す
  - 「値なし」の定数は、クレートの中だけの名前として残す
  - 組めなければ再公開を戻さず、引く側を直す
  - 先進坑をもう 1 度組み、1.2 の結果と比べる。新しい理由の失敗が在れば、道の漏れとして直す
  - 終わった姿: `cargo check --workspace --all-targets` に新しい警告が無く、3 クレートが自分で定義した物は前と同じ道で引け、3 クレートのテストが緑である
  - _Boundary: C7_
  - _Dispatch: mechanical — 消す文と残す文を設計が決めている_
  - _Requirements: 1.3, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 3.5, 3.6, 6.4, 6.5_
- [x] 4.2 再公開と配置の依存を見張るテストを足す
  - 設計の決まりで 1 ファイルに 6 本を足す。捕まえない形と、誤って当たる形を、ファイルの冒頭の説明に書く
  - 赤にする手（再公開・別名をはさんだ再公開・配置のテストの依存の行）を 1 つずつ当て、該当する場所と決まりが失敗の文に出ることを見て戻す
  - 終わった姿: 6 本が緑で、赤にする手の 3 つとも赤になることを見ている。ほかのクレートに今在る再公開では赤にならない
  - _Boundary: C8_
  - _Dispatch: standard — ソースの字から宣言を読み分ける判定を組む_
  - _Requirements: 1.1, 7.5, 7.6_

- [x] 5. コメント・文書・許す値の表を合わせる
- [x] 5.1 消えた道を書いているコメントと steering を直す
  - コメントの中の消えた道を字で探して直す。解けなくなったリンクは、`use` を足さずに道を書く形で直す
  - `tech.md` と `structure.md` の依存の一覧・関数の置き場を着地した形に合わせ、「持ち主から引く」の決まりを `structure.md` の 1 か所に書く
  - 完了した spec の文書と `roadmap-history.md` には触らない
  - 終わった姿: 消えた道がソースのコメントと steering に残らず、解けないリンクの数が 1.2 の値より増えていない
  - _Boundary: C10_
  - _Dispatch: mechanical — 直す所と文を設計が決めている_
  - _Requirements: 8.1, 8.3, 8.4, 8.5_
- [x] 5.2 未実装の spec の文書を、着地する形に合わせる
  - 着手の時点の一覧をここで作り直す。設計の「探す字」と、配置の中の areka-ghost の字で、未完了の spec の設計とタスクを全部引く。7 本の後に増えた物も拾う
  - 直す文は行番号でなく引用した字で探す。未実装の spec だけを直し、着地済みの分はコードが 2.2・3 の各タスク・4.1 で直っていることを確かめる
  - 置き場と引く道のほかの設計は変えない
  - 終わった姿: 作り直した一覧と、1 本ずつの扱い（文書を直した・コードを直した・当たらない）が Implementation Notes に在り、未完了の spec の設計とタスクに、配置から areka-ghost を使う記述と、対象の 3 クレートへ再公開を足す記述が残っていない
  - _Boundary: C2_
  - _Dispatch: standard — 表に無い spec が同じ決まりに当たるかを読んで決める_
  - _Requirements: 1.7_
- [x] 5.3 許す値の表に行を足す
  - 3 クレートの再公開と、配置から areka-ghost への本番・テストの依存の上限を 0 とする 5 行を、理由を添えて足す
  - 表がどちらかを表せなければ、開発者に報告して止め方の決めを得る
  - 終わった姿: `crate-survey gate` が成功で終わり、5 行の数の今の値がどれも 0 である
  - _Boundary: C9_
  - _Dispatch: mechanical — 足す行を設計が決めている_
  - _Requirements: 7.4_

- [x] 6. 前後を比べて報告する
  - 触った全クレートを 1 つずつ組み（`test-support` の形も）、新しい警告が無いことを見る
  - テストの名前を前と比べる。減った名前が無く、増えたのは 2.1 の 1 本と 4.2 の 6 本だけである（2.2 で移した分は、道の変わった同じ名前が在る）
  - 触ったクレートのテストを走らせる。期待する値を変えないと通らないテストが在れば、書き直しの誤りとして原因を探す
  - 配置の依存の先に areka-ghost が無いことと、固定の版の一覧に外のクレートの増減が無いことを見る
  - `crate-survey` で前の値との差を出し、再公開の数・同じ物を引く道の数・配置の下のクレートの数・依存の段・重複した依存の数を報告にまとめる。重複が増えた行には、使っているソースを添える
  - 終わった姿: 設計の C11 の表の全体テストを除く全部の行に、合格か、合格でない理由が付いた報告が Implementation Notes に在る
  - _Boundary: C11_
  - _Dispatch: standard — 前後の違いが許された物だけかを読み取る_
  - _Requirements: 1.1, 3.6, 4.3, 4.5, 4.6, 6.1, 6.2, 6.4, 7.1, 7.2, 7.3_

## Implementation Notes

- 1.1（main `1bb174cfc`）: 止まる条件に当たる物は 0。再公開は 9 文・38 項目（`sink.rs` に `ParallelId` が増えた）で、`areka_talk::*` を広げると 67 項目、消える入口の道は 102。別のクレートの物を引く `pub(crate) use` は、対象の 3 クレートでは 0。
- 1.1: `profile_areka_root` を使うファイルは定義を除いて 30（本番 5）。直接確かめるテストは areka-ghost に無い。配置が areka-ghost から引くのはこの関数だけなので、2.2 は当たる物なし。配置の areka-ghost の行は 2.1 で消す。
- 1.1: C2 の 7 本は全部未実装。走っている spec との重なりは 0。`areka-kanade/src/lib.rs` の `pub use talk::{…}` は C8 の判定に当たらないので、4.1 で `pub mod talk;` と一緒に消す。
- 机（`areka-impl-watch`）は、この PC で動くセッションが 1 つだけなので、開発者の指示で使わない。重いビルドを並べない決まりは守る。
- 5.2: 未完了の 59 spec の設計とタスクを引き直し、11 本を直した。表の 7 本（`composite-shell`・`ghost-material-metadata`・`balloon-markers`・`click-wait-tag`・`ghost-uuid`・`mcp-shiori-query`・`shiori-capability-notify`）は表のとおり。表に無い `master-folder-resolve`・`property-catalog-lists`・`currentghost-property-others` は依存の向きの文、`ghost-communicate` は「`real.rs` だけ」の文を直した。どれも未実装なので、コードの直しは無い。ほかの spec は当たらない（`text-combine-upright` の `TEXT_COMMAND` は、出し直すのが対象でない areka-emo-text）。
- 1.2 の前の値（`target/crate-tangle-owners/before/summary.md`・ソースは main `1bb174cfc` と同じ）: crate-survey はクレート 45・段 9・内部依存 124・重複 73・再公開 本番 58／テスト 7（対象は sakura 30・kanade 2・ghost 6）、gate は成功。配置の下 15・段 4。check の警告 351（全部が生成物の `bindings.rs` の dead_code）。解けない文書リンク 220。別クレートを引く `pub(…) use` 24。テストの名前 23,356。
- 1.2: 先進坑 q7-vertical は変更の前から組めない。`--locked` では固定の版の一覧が古くて止まり、一覧の写し（`target/crate-tangle-owners/pilot-lock/Cargo.lock`）で解くと `old_side.rs:69` の E0277 ほか計 7 件で止まる（windows_core と bevy_ecs の版が 2 つずつ在るため）。
- 1.3: 引く側は 527 ファイル・1,288 か所。areka-emo-text 132・areka-kanade の中 107・areka-runtime 74・areka-seriko 63・areka-session 41・areka 35・areka-ghost の中 34・areka-sakura の中 22・areka-input 18・先進坑 1。台本（`target/crate-tangle-owners/rewrite/`）の表は 1.1 の 102 の道と一致し、写しに当てると再公開の文を除いて残り 0・手直し 0。
- 1.3: 4.1 で足す非公開の取り込みは、`contract.rs` に `areka_talk::{StartTalk, TalkId}` と `dola::TimePoint`、`sink.rs` に `areka_talk::{ParallelId, TalkMeta}`。
- 2.1: areka-ghost の `--test ghost` は、helper と試験用 DLL（`areka-shiori-host`・`areka-shiori-testdll-v4`）が x86_64 と i686 の両方で建っていないと 9 本が赤になる。
- 2.2: 当たる物なし（配置に areka-ghost を使う部品は無い）。
- 3: 台本を全クレートに一度に当て、手直しは 0。依存の行は C6 の見込みのとおり。12 クレートのテスト（areka の確保のテストは別のプロセス）は 12,840 件が緑で失敗 0、クレート単独の `cargo check` 3 通りに `bindings.rs` のほかの警告は 0。レビューの差し戻しは 2 件で、どちらも `Cargo.toml` の古い理由のコメント（areka・areka-emo-text）。
- 4.1: 再公開 9 文と `areka-kanade` の `talk` を消した。引く側の漏れは 0。先進坑は前と同じ 7 件で止まる（`old_side.rs` の行番号が 1 ずれただけ）。
- 4.2: 「消す前は赤」は、消す前のソースの写しで 38 件を挙げることで見た。赤にする手 3 つも、作業ツリーでなく写しに当てて赤になることを見た。
- 5.1: 解けない文書リンクは前後とも 220 件で、増えた物も減った物も 0。`structure.md` の依存の一覧に前から在ったずれ（本体・Session・areka-talk）も直した。
- 5.3: `crate-survey gate` は `5 limits, 0 over`。変更前の値なら 4 行が上限を超える（配置のテストの依存の行は前から 0 で、後から戻るのを防ぐ）。
- 6: 前後の報告。

  | 確かめ | 結果 |
  |---|---|
  | 再公開を消した後の check（ワークスペースと、触った 11 クレートを 1 つずつ・`test-support` の形も） | 合格。警告は前後とも 351 件で、全部が `bindings.rs` |
  | 配置の依存の先 | 合格。`cargo tree -p areka-placement`（本番・テスト）に areka-ghost は 0 行。`Cargo.lock` の差は自前のクレートの行だけ |
  | テストの名前 | 合格。23,356 → 23,363。減った名前は 0、増えたのは 2.1 の 1 本と 4.2 の 6 本 |
  | 触ったクレートのテスト | 合格。12 クレートで 12,846 件が緑、失敗 0。`crate-survey` のテストも緑。期待する値の変更は 0 |
  | 文書の解けないリンク | 合格。前後とも 220 件 |
  | 別のクレートを引く `pub(…) use` | 合格。24 → 25。増えたのは `ABSENT_REFERENCE` の 1 つ |
  | 先進坑 | 合格。前と同じ 7 件で止まり、新しい理由の失敗は 0 |
  | 全体テスト | `/kiro-complete` の 1 回に残す |

  | `crate-survey` の数 | 前 | 後 |
  |---|---|---|
  | 再公開（本番）: areka-sakura／areka-kanade／areka-ghost | 30／2／6 | 0／0／0 |
  | 再公開（本番）の合計 | 58 | 20 |
  | 持ち主でない道で引ける物 | 57 | 15 |
  | 配置の下のクレート | 15 | 10 |
  | 配置の依存の段 | 4 | 4 |
  | 重複した依存 | 73 | 77 |

  式の中に直接書いた道は `crate-survey` が数えないので、台本の数（引く側の残り 0 件）を添える。重複になった行と、その行を使うソースの数（本番／テスト）と例は次の 6 つ。areka → areka-talk（5／10・`install/install_cue.rs`）、areka-input → areka-talk（1／1・`user_break.rs`）、areka-input → dola（6／16・`balloon_exit.rs`）、areka-runtime → areka-talk（18／25・`balloon_visibility.rs`）、areka-session → areka-talk（7／33・`ghost_swap/board.rs`）、areka-session → areka-sakura（1／0・`readme/opener.rs`）。areka-session → areka-user-data（6／17・`boot_config.rs`）は前から在る行で、配置が areka-user-data を引くようになって重複に数えられた。減ったのは areka-input → areka-sakura、areka-placement → areka-sylphya、areka-runtime → areka-ghost の 3 つ。
- 最終検証: GO。受け入れ基準の欠けは 0。本物の areka を起動して終わらせる `smoke_boot_loop_exit` の `gui_` 5 本も緑（32bit の `shiori_loadu.dll` を先に建てる。無いと 1 本が赤になり、文が建て方を示す）。
- 完了時にその場で解決: 消えた再公開を書いた brief 4 本、`master-folder-resolve` の brief の古い場所、直し済みの設計を「合わない」と書いた申し送り 7 本、`structure.md` の見張りの一覧。
