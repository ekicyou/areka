# Requirements Document

## Project Description (Input)
areka の開発者にとって、背骨の 4 クレート（areka → areka-session → areka-input → areka-runtime）の流れが追いにくい。`Cargo.toml` の上では依存が下向きの一本道なのに、下の層が関数ポインタの束で上の層を呼び返すためである。束の据え忘れはコンパイルで見つからず、走らせて `session_hooks_missing` などの記録が出て初めて分かる。

この spec は、背骨のクレート同士がやり取りする型（コンポーネント・リソース・メッセージ）を新しいインターフェースのクレートに置き、各層が World からその型を直接読み書きする形にする。関数ポインタの束は、なくすか、どうしても残る口だけにし、残す口は据え忘れがコンパイルで見つかる形にする。要らなくなった依存の行も消す。振る舞いは変えない。詳細は `brief.md`。

## Introduction
この文書は、どの口を消し、どの口を残すかの**決まり**を書く。口の数と名前はほかの spec の着地で変わるので、対象は「着手の時に在る口の全部」とする。表の数は main `56ceff094` の参考で、完了の条件には使わない。優先度の区分は A。

「（仮 n）」の印は、末尾の「話し合いで決めること」の n 番の仮の答えに従って書いた所を示す。

この文書で使う語:
- **背骨の 4 クレート**: areka（本体）・areka-session・areka-input・areka-runtime。前のものほど上の層である。
- **口**: `Resource` の構造体が持つ、関数を値とするフィールド。数え方は `doc/crate-survey.md` に従う。
- **対象の口**: 背骨の 4 クレートのうち下の層が束の型を持ち、上の層が中身を据える口。今は `SessionHooks`・`BodySystems`・`InputHooks`・`TooltipPort` の 4 つの束の口が当たる。
- **状態の口**: 上の層が持つ値を読むか、書き換えるだけの口。
- **振る舞いの口**: 上の層の処理を走らせる口。
- **据え忘れ**: 下の層が使う口の中身を、上の層が渡していないこと。
- **インターフェースのクレート**: この spec が新しく作るクレート。名前は `areka-interface` とする。（仮 1）

## 調べて分かったこと

| 事柄 | 分かったこと |
|---|---|
| 対象の口 | 35。`BodySystems` 16・`SessionHooks` 14・`TooltipPort` 4・`InputHooks` 1 |
| 対象でない口 | ワークスペースの口は全部で 41。残りの 6 つは、areka-placement の `GhostSeatForgetters`、areka-session の中で閉じる `ScopeMonitorReadSeam`・`ScopeRectReadSeam`、wintf の `CursorQuery`・`OutputProbe`・`BandCeiling` |
| 据え忘れのときの動き | 束ごとに違う。`SessionHooks` と `BodySystems` は error を記録し、何もしない束で続ける。`InputHooks` は error を記録し、終了だけを指示する。`TooltipPort` は「使えない」として扱う。`SessionHooks` を直接引く 3 か所（`char_watch.rs`・`tooltip_turn.rs`・`default_pos_query.rs`）は、記録を残さずに続ける |
| 状態の持ち主 | `GhostSession` は、実行系・スレッドの取っ手・画面の結線を持つ大きな型で、そのままでは下の層へ降ろせない。下の層が使うのは、kanade と seriko への送り手、名前、フォルダだけである |
| 送り手を落とす時点 | seriko の送り手は、ゴーストを降ろす最初の段で落とす決まりがある（`ghost_session.rs`）。落とす時点が遅れると、相手のスレッドの終わりを待つ所に影響する |
| 答えを返す口 | 振る舞いの口のうち `set_shell_dir`・`set_current_balloon`・`record_last_skin`・`reload_skin_applied`・`cue_sinks`・`TooltipPort` の `ready`・`show`・`progress` は、呼んだ所がその場で答えを使う。メッセージでは答えを返せない |
| メニューの開閉 | `menu_open` の答えは World でなく、areka-input のスレッドごとの変数が持つ |
| areka-talk | areka-kanade・areka-sakura が使う下の段（段 1）にある。インターフェースのクレートが areka-kanade の型を名指す場合、areka-talk を取り込むと依存が輪になる |
| 依存の段 | 席の番号 `GhostSeatId` は areka-placement（段 4）が持つ。インターフェースのクレートがこれを名指すと段 5 になり、背骨の段は 1 つずつ上がる。ワークスペース全体の段の数は 9 から 10 になる |
| 依存の行 | 通常の内部依存は areka 23・areka-session 14・areka-runtime 15・areka-input 12。重複した依存は 18・13・11・11。**どの行にも、相手を使う本番のソースが 1 つ以上ある** |
| 本体が下の段を直接使う理由 | areka-emo-compose・areka-emo-present・areka-seriko などは、MCP の答え・絵の書き出し・設定の窓が使っている。背骨のやり取りとは別の用なので、口を消してもこの行は残る |
| 束の名前を設計で名指す未完了の spec | 10 本。うち `balloon-delete`・`dressup-state-save`・`network-update-canon-order`・`surface-restore-event` は新しい口を足し、`tasktray-balloon`・`tasktray-ghost-icon` は `cue_sinks` の長さを変える。ほかに `balloon-link-hover` の brief が `TooltipPort` を名指し、`check-script-arg-checks`・`crate-tangle-src-folders`・`dressup-change-events` の `research.md` が束を名指す |

### 口の仕分けの案（仮 3）

着手の時に、Requirement 2 の決まりで仕分け直す。

| 仕分け | 口 |
|---|---|
| 状態を降ろし、口を消す | `SessionHooks`: `kanade`・`seriko_sink`・`ghost_ref_name`・`ghost_folder`・`ghost_switch_in_flight`・`events_withheld`・`seat_leaving`・`menu_open`<br>`BodySystems`: `update_busy`・`install_busy` |
| 答えの要らない知らせ。メッセージに置き換え、今と同じ順と時点で処理できないものは残す | `SessionHooks`: `skin_phase_ended`・`scope_windows_changed`<br>`BodySystems`: `on_switch_end`・`on_steady`・`open_readme`・`open_settings`<br>`InputHooks`: `escape` |
| 答えか、その場での実行が要る。据え忘れがコンパイルで見つかる形で残す | `SessionHooks`: `set_shell_dir`・`set_current_balloon`・`record_last_skin`・`reload_skin_applied`<br>`BodySystems`: `menu_poll`・`after_input`・`after_char_pointer`・`after_balloon_pointer`・`after_runtime_wired`・`bind_seat`・`forget_seat`・`overwrite_between`・`cue_sinks`・`stop_reactor`<br>`TooltipPort`: `ready`・`show`・`hide`・`progress` |

## Boundary Context
- **In scope**:
  - インターフェースのクレートの新設と、背骨のやり取りの型の引っ越し。
  - 着手の時に在る対象の口の全部の仕分けと置き換え。呼び出し元（本番・テスト・テストの支え）の書き直しも含む。
  - この作業で使わなくなった依存の行の削除。
  - 口の束の名前を名指す未完了の spec の文書の直し。
  - `structure.md`・`tech.md`・許す値の表の更新。
- **Out of scope**:
  - 振る舞いの変更と、新しい機能。
  - 対象でない口。areka-placement と wintf の口、areka-session の中で閉じる口が当たる。（仮 6）
  - 本体の中のテストの引っ越し（`crate-tangle-tests-home`）、ファイルのフォルダ分け（`crate-tangle-src-folders`）、型の入口の整理（`crate-tangle-owners`・着地済み）。
  - 背骨の外のクレート（emo の 4 段・wintf・areka-kanade・areka-sakura）の中の構成。
  - 背骨のやり取りと関わりのない用で、本体が下の段を直接使う所の付け替え。（仮 5）
- **Adjacent expectations**:
  - `crate-tangle-survey` の道具で前後の数を測り、許す値の表を更新する。
  - `crate-tangle-owners` の決まり（型は持ち主のクレートから直接引き、再公開しない）に従う。
  - `crate-tangle-tests-home` は、この spec の後に、下へ降りた型を使うテストを持ち主のクレートへ移す。
  - 実装はこの spec だけのウェーブで行い、着地するまで背骨のクレートを触るほかの直しを `main` へ入れない。`Cargo.lock` を変えるので、依存を足す spec の席も取る。

## Requirements

### Requirement 1: インターフェースのクレート
**Objective:** As a areka の開発者, I want 背骨のやり取りの型が 1 つのクレートに集まっていること, so that 層の間で何が受け渡されるかを 1 か所で読める

#### Acceptance Criteria
1. The ワークスペース shall 背骨のクレート同士がやり取りするためにこの spec が降ろす型（降ろす型が名指す areka-runtime の型を含む）と、新しく作るメッセージの型を、インターフェースのクレートだけで定義する。
2. The インターフェースのクレート shall 型の定義と、その型の値を読み書きするだけの関数を持ち、系の登録・ファイルの読み書き・窓の操作・スレッドの起動を持たない。
3. The インターフェースのクレート shall 背骨の 4 クレートに、本番の依存でもテストの依存でも依存しない。
4. The インターフェースのクレート shall 内部の依存を、自分の型が名指す型の持ち主のクレートだけにする。
5. The インターフェースのクレート shall ほかのクレートの型を再公開しない。
6. When 背骨のクレートがインターフェースのクレートの型を使う, the そのクレート shall インターフェースのクレートから直接引き、自分の名前で再公開しない。
7. The areka-talk shall 今の名前と中身のまま、別のクレートとして残る。（仮 2）
8. If 降ろす型が、実行系の取っ手や画面の結線のように上の層でしか使わない値を持っている, the 実装 shall その値を上の層に残し、下の層が使う値だけを降ろす。
9. The この spec の変更 shall ワークスペースの外のクレートを足さず、版を変えない。

### Requirement 2: 口の仕分けと置き換え
**Objective:** As a areka の開発者, I want 上の層を呼び返す口が必要なものだけになること, so that 1 つの流れを追うときに 4 つのクレートを行き来せずに済む

#### Acceptance Criteria
1. When 実装を始める, the 実装の担当者 shall その時点の `main` で対象の口を数え直し、口ごとに「状態を降ろす」「メッセージに置き換える」「残す」のどれにするかを 1 つの表に書く。
2. When 対象の口が状態の口である, the 実装 shall 状態の型をインターフェースのクレートへ降ろして口を消し、下の層が World からその値を直接読み書きする形にする。
3. When 対象の口が、答えを使わない振る舞いの口で、メッセージにしても今と同じ順と時点で処理できる, the 実装 shall 口を消してメッセージに置き換える。
4. If 対象の口が、呼んだ所がその場で答えを使う振る舞いの口か、メッセージにすると処理の順か時点が変わる口である, the 実装 shall その口を Requirement 3 の形で残し、残す理由を 2.1 の表に書く。
5. The 実装 shall 口を、`crate-survey` が数えない形（`Component` の関数のフィールド、`insert_non_send` で入れる構造体、自前のトレイトの箱など）へ移しただけのものを「消した」と数えない。
6. The 下の層が読む状態 shall 1 つの事実について 1 か所だけに置く。下の層のための写しを上の層の値と並べて持たない。
7. When 状態の置き場を移す, the 実装 shall その値が作られる時点と消える時点を今と同じにする。kanade と seriko の送り手は、ゴーストを降ろす・切り替える・起動に失敗する・終わるのどの道でも、今と同じ時点に落とす。
8. If 着手の時に、4 つの束のほかにも対象の口の束が在る, the 実装 shall それも同じ決まりで仕分ける。

### Requirement 3: 残す口の据え忘れをコンパイルで見つける
**Objective:** As a areka の開発者, I want 口の中身を渡し忘れるとビルドが通らないこと, so that 走らせて記録を見るまで気付かないことがなくなる

#### Acceptance Criteria
1. If 残す口の中身を 1 つでも渡さないか、束を World に据えずに本番の起動を書く, the 本番のビルド shall コンパイルの誤りになる。
2. While areka が起動してから終わるまでの間, the 残す口を使う所 shall 中身が据わっていない場合の分かれ道を持たない。（仮 4）
3. When ある束の据え忘れが起きえなくなる, the 実装 shall その束の据え忘れの記録（`session_hooks_missing`・`body_systems_missing`・`input_hooks_missing`）と、据え忘れのときに使う代わりの束を本番のコードから消す。（仮 4）
4. The 下の層のテスト shall 上の層のクレートに依存せずに、残す口の中身を差し替えて組める。
5. The 据え忘れがコンパイルの誤りになること shall 開発者が確かめられる形で示される。口を 1 つ渡さない変更と、束を据えない変更のそれぞれでビルドが失敗することを、実装の記録に残す。
6. While WinUI3 の部品の土台が使えない, the areka shall ツールチップを出す求めに、今と同じく「使えない」と答える。

### Requirement 4: 振る舞いを変えない
**Objective:** As a areka の利用者, I want この整理の前と後で areka が同じに動くこと, so that 内部の整理で困らない

#### Acceptance Criteria
1. The areka shall 会話・表示・入力・ゴーストとシェルとバルーンの切り替え・読み直し・更新・インストール・終了の動きを、この spec の前と同じにする。
2. When 口をメッセージか状態の読み書きに置き換える, the areka shall 今と同じフレームで、今と同じ順に処理を終える。
3. The areka shall 記録の文・記録の名前・記録の出所（`RUST_LOG` で選ぶ道と、MCP の `get_log` の種別を決める道）を変えない。3.3 で消す記録は除く。
4. When 起動・ゴーストの切り替え・終了が進む, the areka shall 本体の処理（受け手の差し込み・結線・席の忘れ・書き込みの間の一周・部品の土台を止めること）を、今と同じ所で、今と同じ回数だけ行う。
5. If 強制退避のキーが押される, the areka shall 今と同じく全部の窓を閉じて終わる。
6. The 今あるテスト shall 期待する値を変えずに全部通る。変えてよいのは、型の道と、口の組み立て方に関わる所だけとする。（仮 7）
7. If 今あるテストが、据え忘れのときの動きか、消えた束が据わっていることだけを確かめている, the 実装 shall そのテストを消してよい。消したテストの名前と理由は、実装の記録に残す。（仮 7）
8. The 確かめ shall 根のワークスペースの本番・テスト・例が、`test-support` などの機能を付けた形も含めて、新しい警告なしで組めることを示す。

### Requirement 5: 依存の行
**Objective:** As a areka の開発者, I want `Cargo.toml` の行が実際に使うクレートだけになること, so that どの層がどの層を使うかを依存の一覧で読める

#### Acceptance Criteria
1. When この作業の結果、背骨のクレートの本番のソースが依存先の物を使わなくなった, the そのクレートの `Cargo.toml` shall その通常の依存の行を持たない。テストだけが使うときは、テストの依存へ移す。
2. While 背骨のクレートのソースが依存先の物を直接使っている, the そのクレートの `Cargo.toml` shall 重複した依存であっても、その行を残す。（仮 5）
3. When 本体が、背骨のやり取りのためだけに下の段のクレートの型を使っている, the 実装 shall その所をインターフェースのクレートの型を使う形に変える。
4. The 依存の変更 shall 依存の輪を作らず、背骨の 4 クレートの間の向き（areka → areka-session → areka-input → areka-runtime）を変えない。
5. When 依存の行を足すか外す, the 変更 shall `Cargo.lock` と `THIRD-PARTY-NOTICES.md` を、今の道具で作り直したものと一致させる。

### Requirement 6: 前後の数と、絡まり直しの防止
**Objective:** As a areka の開発者, I want ほどけた量を数で見て、口が増えたら気付けること, so that 後の spec が口を足し直しても見逃さない

#### Acceptance Criteria
1. When 実装が終わる, the 実装の担当者 shall `crate-survey` で着地の前後の数を測り、差を報告する。
2. The 報告 shall 束ごとの口の数・残した口とその理由・消した口の移し先・背骨の 4 クレートの直接の依存と重複した依存の数・依存の段を含む。
3. If 依存の段か、重複した依存の数が増えた, the 報告 shall 増えた分がインターフェースのクレートを足したためかどうかを示す。この理由による増加は、失敗としない。
4. When 実装が終わる, the 許す値の表 shall 背骨の 4 クレートのそれぞれの口の数に、着地の時の値を上限とする行を持つ。
5. The 許す値の表 shall インターフェースのクレートの再公開と、インターフェースのクレートから背骨の 4 クレートへの依存（本番とテスト）の上限を 0 とする行を持つ。
6. When 着地の時の `main` で `crate-survey gate` を走らせる, the 門 shall 上限を超えた行を 0 件と答える。

### Requirement 7: 未完了の spec の文書
**Objective:** As a 後で実装する担当者, I want 設計とタスクが新しい形に合っていること, so that 消えた口を足す設計のまま実装を始めずに済む

#### Acceptance Criteria
1. When 実装を始める, the 実装の担当者 shall 口の束の名前か口の名前を名指す未完了の spec の一覧を作り直す。
2. When 口が消えるか、残す口の形が変わる, the 実装の担当者 shall 一覧の spec の設計とタスクのうち、変わった口を名指す所を着地の前に直す。設計がまだ無い spec は brief を直す。
3. If 未完了の spec が新しい口を足す設計になっている, the 文書の直し shall Requirement 2 の決まりでその口を仕分け、状態の型・メッセージ・残す口のどれにするかへ書き直す。
4. If 直すと、その spec の要件か、利用者に見える動きが変わる, the 実装の担当者 shall その spec を直さずに開発者へ報告し、決めを得てから進む。
5. The 文書の直し shall 完了した spec の文書（`.kiro/specs/completed/`）と履歴（`roadmap-history.md`）を書き換えない。

### Requirement 8: コメントと steering
**Objective:** As a areka の開発者, I want 説明が新しい形と合っていること, so that 消えた口を探さずに済む

#### Acceptance Criteria
1. The ソースのコメント shall 消えた束・口・記録の名前を、今も在るものとして書かない。
2. The `structure.md` shall インターフェースのクレートの節を持ち、背骨の各クレートの節の、上の層へ向かう呼び出しと依存の一覧の説明を、着地した形に合わせる。
3. The `structure.md` shall 「下の層が上の層の値を使うときは、インターフェースのクレートに型を置く。関数の口を足すのは、その場で答えか実行が要るときだけにする」という決まりを 1 か所に書く。
4. The インターフェースのクレートの説明 shall 何を置き、何を置かないかを書く。
5. If 文書コメントの解けないリンクが着手の前より増える, the 実装 shall 増えた分を直してから終える。

### Requirement 9: 進め方
**Objective:** As a areka の開発者, I want 途中で止めても `main` が壊れないこと, so that 大きな書き換えを安全に着地させられる

#### Acceptance Criteria
1. The 実装 shall 口の束ごとに段を分け、どの段の終わりでもワークスペースが組め、触ったクレートのテストが通る。
2. The この spec shall 1 本の spec、1 つの PR で着地する。（仮 8）
3. If タスクの数が 30 を超える見込みになる, the 設計の担当者 shall タスクを作る前に、束ごとに spec を分ける案を開発者に示す。（仮 8）
4. When 実装を始める, the 実装の担当者 shall 走っているほかの spec と触るファイルが重なるかを数え、重なりがあれば開発者に報告する。

## 話し合いで決めること

どれも仮の答えで上の要件を書いた。

| 番号 | 問い | 仮の答え | 根拠と、ほかの選び方 | 要件 |
|---|---|---|---|---|
| 仮 1 | インターフェースのクレートの名前 | `areka-interface` | `areka-interface` の語は、今のリポジトリの文書とソースに 1 件も無いので、検索で一揃いを引ける。`areka-spine` も 0 件だが、`spine` は実行系のファイル名（`spine*.rs`）と areka-ghost のテストが使っている | 用語・1 |
| 仮 2 | areka-talk を取り込むか | 取り込まず、別のまま置く | areka-kanade が areka-talk に依存する。インターフェースのクレートが areka-kanade の送り手の型を名指すと、取り込みは依存の輪になる | 1.7 |
| 仮 3 | 口の仕分け | 上の「口の仕分けの案」の表 | 答えを使う口は、メッセージにすると次のフレームへ遅れるか、答えを受け取れない。口を 0 にすることを目標にするなら、呼ぶ側の処理を上の層へ移すなど、流れの組み替えが要る | 2.2〜2.4 |
| 仮 4 | 据え忘れの記録と代わりの束 | 据え忘れが起きえなくなった束は、記録も代わりの束も本番から消す。テスト用の空の束は、テストの支えに置いてよい | 残すと、通らない分かれ道が残る。据え忘れをコンパイルで見つける具体的な形（起動の引数にするなど）は設計で決める | 3.2・3.3 |
| 仮 5 | 依存の行をどこまで消すか | 使う所がなくなった行だけを消す。背骨のやり取りと別の用の行は残す | brief は「本体が下の段を直接触る所を付け替える」と書くが、今はどの行にも使う本番のソースがあり、消える行は少ない見込みである。もっと減らすなら、MCP の答えや絵の書き出しを別のクレートへ移すことになり、範囲が広がる | 5.1〜5.3 |
| 仮 6 | `GhostSeatForgetters` など、対象の束のほかの口 | 範囲に入れない | `GhostSeatForgetters` は areka-placement が持つ、席を忘れる処理の登録の列で、背骨の 4 クレートの束ではない。登録し忘れがコンパイルで見つからない点は同じなので、入れる選び方もある | Boundary Context |
| 仮 7 | 「今あるテストは全部そのまま緑」の読み方 | 期待する値は変えない。口の組み立て方の書き直しと、据え忘れだけを確かめるテストの削除は認める | 束の名前を書くテストは、束が消えるとそのままでは組めない | 4.6・4.7 |
| 仮 8 | 30 タスクを超えるとき | 1 本の spec で進め、超える見込みが出たら設計の段で諮る | 見立ては 22〜30 タスク。分けるなら、`SessionHooks` と `InputHooks`、`BodySystems` と `TooltipPort` の 2 本が境目になる | 9.2・9.3 |
