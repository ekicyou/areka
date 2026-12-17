# Implementation Plan

- [x] 1. MCP の受け口の土台
- [x] 1.1 (P) 共通の引数の検査が、欄の決まった値の並び（`enum`）に照らして値を確かめるようにする
  - 必須・型・配列の要素の型の検査の後に、決まった値のどれとも JSON の値として等しくない値を、決まった形の理由の文（`argument <名前> must be one of <値, …>`）で断る
  - 理由の文が `failed to deserialize parameters:` で始まらず、`null` と省略は今のまま調べない
  - SSP と同じ 10 本と `check_script` の定義に決まった値の並びが 1 つも無いことを試験で固定し、11 本の答えが変わらないことを確かめる
  - 完了の状態: 引数の検査の兄弟の試験で、並びの外の値の誤りの文・並びの中と `null` と省略が通ること・型の誤りが先に返ること・11 本の定義に並びが 0 件であることが緑になる
  - _Boundary: ArgumentCheck_
  - _Dispatch: standard — 検査の新しい分岐と理由の文の組み立て_
  - _Requirements: 2.1, 2.2_

- [x] 1.2 (P) `set_property` の定義・層の名前・型の付いた引数・help の 1 行を、独自のツールの新しい部品として用意する
  - 定義の文字列は設計の文案どおり（説明の英文・`property_name`・`value`・`layer` の決まった値の並び 4 つ・`ghost_name`・必須は 2 つ）にし、`get_property` と同じ欄の説明の文をそろえる
  - 部品は定義の文字列・層の 4 つの名前・型の付いた引数・help の 1 行までを持ち、独自のツールの表の部品の宣言（`pub mod`）を 1 行足す。詰め替えの口・型の付いた呼び出しの変種とその名前・表の 2 行目は 3.1 で足す（変種を先に足すと本体の振り分けの網羅が崩れるため）
  - 表に載るまでの間の使われない警告は 3.1 で消える
  - 完了の状態: 部品の兄弟の試験で、定義が JSON として読め、欄 4 つ・必須 2 つ・層の並びが層の名前の 4 つと同じ順で、説明の英文が独自のツール・名前で書く・断られうる・`get_property` で読み返すの 4 点の語を含むことが緑になる
  - _Boundary: ToolDefinition_
  - _Dispatch: mechanical — 定義の文と形を設計が与え、`check_script` の部品に倣う_
  - _Requirements: 1.4, 1.5, 1.7_

- [x] 2. 本体の書きの処理
- [x] 2.1 結果から答えへの写しと、その正本の答えの表を作る
  - 本体の新しい部品のファイルとその兄弟の試験のファイルをこのタスクで作り、本体の MCP の部品の並びに宣言を足す（振り分けの腕は 3.1）
  - `doc/ssp-mcp/areka-tools.md` に `set_property` の節を新しく足し、答えの表（書けた・断った 3 種と理由が引けない場合・書けなかった・控えた・実行系が無い・引数の誤り・宛先の誤り・時間切れ・終了の途中・ゴーストが替わった）を印で挟んで置き、層ごとの寿命と見え方・重ねて読むことと読み返し・書ける名前と覚える名前は鍵の表が決めること・途中で起きること 3 つ・SSP との違いを書く
  - 書きの結果 4 つと断りの理由を答えの文と失敗の印へ写し、断った後にだけ公開の鍵の表を引き直して理由を読む（判断はしない）
  - 控えたときだけ warn を 1 件、理由が引けない断りのときだけ error を 1 件残し、ほかは MCP の側で記録しない
  - 完了の状態: 写しの兄弟の試験で、全部の結果（書けなかった 3 つ・断った理由 3 つと理由なし）× 層 4 つの答えが文書の印の表の行と本文・失敗の印で一致し、記録の件数が決まりどおりになる
  - _Depends: 1.2_
  - _Dispatch: standard — 写しの網羅と文書の表を試験が読む形の新しい組み立て_
  - _Requirements: 3.3, 3.4, 3.5, 3.6, 3.7, 3.9, 4.4, 4.6, 7.1_

- [x] 2.2 名前で書く仕事を届いた順に 1 本のスレッドで行う書きの列を作る
  - 2.1 が作った同じファイルに足すので、2.1 と並べて走らせない
  - 置き場の変更の記録の係（`roots/edit.rs` の `queue_change_log`）に倣い、最初の積み込みで起こす・1 件ごとに panic を受け止める・送れなければ起こし直す・1 件ごとに積んだ側の記録の行き先を持たせてスレッドの中で入る、を備える
  - 置き場は World の NonSend とし、起こせない・積めないときは error を 1 件残して呼び手へ失敗を返す。外したら（終了の始め）スレッドは今の仕事を終えて抜け、UI スレッドは待たない
  - 完了の状態: 書きの列の兄弟の試験で、積んだ順に走ること・1 件の panic の後も次の仕事が走ること・スレッドで出た記録が積んだ側の記録の流れに載ること・外した後に置き場が空になることが、合図の仕事を待つ決まった待ち方で緑になる
  - _Dispatch: standard — 前例の型に倣う 1 本のスレッドの FIFO_
  - _Requirements: 3.1, 5.1, 5.4, 5.5_

- [x] 2.3 宛先の実行系から問い手の書く口を作って書きの列へ積み、結果を後で受けて 1 回答える処理を作る
  - UI スレッドでは実行系の取り出し・ゴースト自身の問い手の書く口の取り出し・層の写し・積み込み・後で答える預かりへの預けまでにし、書く口の返事を UI スレッドで待たない
  - 実行系が無いときは `get_property` と同じ文（その定数を本体の中で共有できる見え方にする）と warn 1 件で答え、何も積まない。名前と値は手直しせずに渡す
  - 覗く関数は毎回、起動中のゴーストが積んだ時と同じかを確かめ、違えば結果を待たずに `NG:Specified ghost is not active`、同じなら結果を 1 度覗いて届いていれば写して答え、仕事が答えずに消えていたら error 1 件と `NG:failed to write the property` で答える
  - 完了の状態: 処理の兄弟の試験で、実行系が無い World への呼び出しが決まった文と warn 1 件で答えて何も積まないことと、積んだ呼び出しが合図の後の最初の覗きで 1 回だけ答えることが緑になる
  - _Depends: 2.1, 2.2_
  - _Dispatch: standard — 既存の宛先の解決と後で答える型の上の新しい処理_
  - _Requirements: 2.4, 2.5, 2.8, 3.1, 3.2, 3.8, 4.2, 4.3, 5.2, 5.6_

- [x] 3. 登録と配線
- [x] 3.1 `set_property` を 12 本目として登録し、本体の振り分けと終了の始めにつなぐ
  - 独自のツールの表に 2 行目を足し、型の付いた呼び出しの変種とその名前・詰め替えの口（省略と `null` の層は `ghost`）を足し、SSP と同じ 10 本の表には触らない
  - 今ある一覧の本数の試験と説明（実ソケットの試験の 11 本と 11 本目の期待・一覧の試験の本数の説明）を 12 本の形に改める（新しい実ソケットの場合は 3.2）
  - 本体の振り分けに宛先の解決を通した腕を足し、終了の始めに書きの列を外す
  - 道具の一覧・help・橋渡しの組み込みの一覧が同じ表から組まれることを使い、橋渡しのコードは直さない
  - 完了の状態: 一覧の兄弟の試験で 12 本・先頭 10 本が SSP と同じ・11 本目 `check_script`・12 本目 `set_property`・名前の重複 0・組み込みの一覧の 12 本目が `set_property`、help の独自のツールの節に `set_property` と日本語の 1 行が出ること・詰め替えの口が省略と `null` を `ghost` に 4 つの名前をそれぞれの層にすることが緑になり、今ある実ソケットの試験も緑のまま、ワークスペース全体がビルドできる
  - _Depends: 1.1, 2.3_
  - _Dispatch: standard — 2 つのクレートをまたぐ登録と配線（形は設計が与える）_
  - _Requirements: 1.1, 1.2, 1.3, 2.3, 2.6, 2.7, 5.3, 5.4, 6.1, 6.2, 6.3, 8.1_

- [x] 3.2 接続の指示文に 4 文目を足し、実ソケットで一覧と引数の誤りを確かめる
  - 指示文の今の 3 文を字のまま保ち、設計の文案の 4 文目を足す（橋渡しは定数を読むだけなので直さない）
  - 完了の状態: 実ソケットの兄弟の試験で、一覧が 12 本で 12 本目が定義そのもの・全部の引数がある呼び出しが型の付いた呼び出しとして届く・`value` が無い／`layer` が数／`layer` が並びの外の 3 つが `-32602` で受け手に届かない・指示文が 4 文と字のまま一致することが緑になる
  - _Depends: 3.1_
  - _Dispatch: mechanical — 文案と期待の値を設計が与える_
  - _Requirements: 1.6, 2.1, 2.2, 8.1, 8.2_

- [x] 4. 本物の実行系での確かめ
- [x] 4.1 書いて読み返すこと・層の見え方と寿命・断りと失敗を本物の実行系で確かめる
  - 自由な名前を `ghost` へ書くと書けたの答えで、続く `get_property` が書いた値を返し、空の値は空の値として読み返せる
  - `app` と `ghost` に同じ名前で違う値を書くと読み返しは `ghost` の値で、`app` への答えは書いた層のまま
  - 本物の切り替えの後、別のゴーストの宛先では `app` の値が見え `ghost` の値は見えず、再読み込みの後は `ghost` の値が消え `app` の値が残る
  - `surface.num` と `areka.boot.count` は鍵の表から導いた理由の答えで、sylphya の warn が全体で 1 件・値は変わらない。書く口の番人を止めてから書くと書けなかったの答えで、書きのスレッドで出た sylphya の記録が積んだ側の流れにちょうど 1 件、MCP の側は 0 件
  - 完了の状態: 本体の処理の兄弟の試験でこれらが、合図の仕事を待つ決まった待ち方で緑になる
  - _Depends: 3.1_
  - _Dispatch: standard — 本物の実行系と切り替え・再読み込みの道具を組む試験_
  - _Requirements: 2.5, 3.4, 3.5, 3.7, 4.1, 4.2, 4.3, 4.4, 4.6, 8.3, 8.4_

- [x] 4.2 待たないこと・届いた順・ゴーストの替わり・終了の途中を確かめる
  - 書きの列を塞ぐ仕事を先に積んだ間に、同じ名前へ `1` と `2` を積み、その間の `get_property` がその場で答える。放して合図を待つと 2 件とも書けたで、読み返しは `2`、答えは合図の後の最初の覗きで届く
  - 塞いでいる間に本物の切り替えを通すと `NG:Specified ghost is not active` と失敗の印で、`[mcp]` の ERROR は 0 件
  - 塞いでいる間に終了の始めを通すと、預けた答え口が答えずに落ち（橋が "shutting down" と答える道）、置き場に書きの列が残らない
  - 完了の状態: 本体の処理の兄弟の試験でこれら 3 つが緑になる
  - _Depends: 3.1_
  - _Dispatch: standard — 塞ぐ仕事で順と替わりを決定論にする試験_
  - _Requirements: 5.1, 5.2, 5.4, 5.5, 5.6, 8.5_

- [x] 5. 文書の本数と下流の brief を改める
  - `doc/ssp-mcp/areka-tools.md` の独自のツールの本数を述べた箇所（3・11・13・153・158 行目と ⑹）を 12 本の形に改め、13 行目に「決まった値のどれでもない」を足し、⑸ の表に `set_property` の行を足す。`property-query-channels` の持ち場（112 行目付近）には触らない
  - `.kiro/specs/completed/shell-balloon-scale-setting/brief.md` の置き場の行を各層の `profile\areka\sylphya.sqlite` に、手順の行を `set_property` で書く形と鍵の表の行を変える必要の注に改め、冒頭の出どころの引用は残す
  - 完了の状態: 両方の文書から「11 本」「`check_script` の 1 本」「`sylphya.toml` を手で書く」の記述が消え、逆斜線が 1 つのまま残っていることをバイトで確かめてある
  - _Dispatch: mechanical — 書き換えの文を設計が与える_
  - _Requirements: 4.5, 7.2, 7.3, 7.4_

- [x] 6. 実 emo2 で書いて読み返し、断りを確かめる
  - 排他テストの机で順を取り、ワークツリーの `target\` の下の根で、絶対パスの短い置き場から実 emo2 を起動する
  - MCP の `set_property` で自由な名前（例 `test.mcp_set_property`）を書いて `get_property` で読み返し、`areka.boot.count` が `NG:this property cannot be written by name (only areka itself writes it)` で前後の値が変わらないことを確かめる
  - 完了の状態: 答えの本文と `get_log` の該当行が spec の実機の記録に残り、机を返してある
  - _Depends: 3.2, 4.1_
  - _Dispatch: standard — 実機の起動と MCP の操作と記録_
  - _Requirements: 8.6_

## Implementation Notes
- 並走の property-query-channels（11-28 設計承認）から: 読めない名前は `rule_of(KEY_TABLE, 名前).by_name` が `ByName::Refused(Refusal::Unreadable)`（新しい変種・表の外の行 `UNREADABLE_ROW`）を返す。答えの写しでは既存の「理由が引けない」（`NG:this property cannot be written by name`）に当て、文書の答えの表は変えない。写しの match の腕と、本体の `runtime_tests/` に足す「MCP の口でも同じ結果」の試験（フルキーの運行の値・読めない名前・括弧の中に `.` がある名前）は、両 spec のうち後に着地する側が足す。`parse_dotted` は括弧の外の `.` だけで区切る形に直る。
- 1.2 で `tools/set_property.rs` の `DEFINITION`・`SUMMARY_JA` は使われない警告を避けるため一時的に `pub const`。3.1 で `OWN_TABLE` に載せるときに設計どおり `pub(super)` へ戻す。
- 2.1 の `answer_reading_the_table`・`refusal_of`・`answer` は 2.3 で使い始めるまで `#[cfg_attr(not(test), allow(dead_code))]`。2.3 で外す。`areka` はバイナリだけなので試験は `cargo test -p areka --bin areka mcp::set_property`。
- 範囲外: rustc 1.100.1 で `cargo clippy -D warnings` が触っていないクレート（`areka-parsers/src/shell/decode.rs:245` の collapsible_if ほか、areka-emo-text・areka-placement・areka-runtime・areka-session）で落ちる。`tools/test-all.ps1` に clippy の段は無い。完了の棚卸で起票する。
- 2.2 の `push`・`close` も `#[cfg_attr(not(test), allow(dead_code))]`（2.3・3.1 で外す）。書きの列は panic した仕事を記録なしで飲み込むので、2.3 の覗く関数が `mcp_set_property_job_lost` の error を必ず出すこと。
- 2.3 の `handle` と 2.2 の `close` は 3.1 で配線するまで `#[cfg_attr(not(test), allow(dead_code))]`。3.1 で外す。2.3 の試験は `ToolCall::SetProperty` が無いので `GetActiveGhostList` の `ToolRequest` で返し口を作っている（3.1 で変種ができたら置き換えてよい）。
- 範囲外: `mcp::check_script::check_script_tests::omitted_or_matching_name_answers_with_the_running_ghost` が `mcp::` を並列で回したとき 1 回だけ赤（単独と続けて 4 回は緑）。空の World での目印のない有界の待ちが負荷に弱いもとからの性質とみる。完了の棚卸で扱う。
- 11-28 追記: property-query-channels が先に着地する見込み。main に入ったら取り込み、`refusal_of` の `match` に `Refusal::Unreadable` → 「理由が引けない」の腕を足し、本体の `runtime_tests/` に MCP の `set_property` と `\![set,property]`（`crates/areka-ghost/src/prop_set_script_sink.rs`・`prop_write_queue.rs`）の両方の口で、フルキーの運行の値・読めない名前・括弧の中に `.` のある名前が同じ結果・同じ区分になる試験を足す（こちらの仕事）。
- 最終検証 1 回目: 全体テストで `areka-mcp-bridge` の `exe_test` 2 本（5 秒の上限まわり）が赤。15 秒の止まりがあり負荷による揺れとみて、そのクレートだけ回し直して 10 本とも緑。
- 完了時の棚卸（11-29）: その場で解決 0 件・申し送り 1 件・起票 0 件。clippy 1.100 の件は `clippy-199-lints` の brief へ申し送り。`check_script_tests` の 1 回の赤は `check-script-arg-checks` の件 2 で起票済み。`areka-mcp-bridge` の `exe_test` 2 本の 1 回の赤は roadmap の「一度だけ落ちた試験」に載せる（再発したら起票）。property-query-channels との取り決めはこちらが先に着地するので、`Refusal::Unreadable` の腕と 2 つの口の試験は向こうの持ち分になる（着地の後に伝える）。任意の返し口の置き換えはしない。
