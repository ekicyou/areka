# Implementation Plan

> 実装を始める前に `/kiro-validate-design shiori-error-level-keep-value` を行い、今のコードとのずれを直す（文書だけのウェーブの約束）。
> 実装・テスト・測りは Windows で行う。この計画を書いた環境では、SSP の測定も、`areka-shiori-client` と `areka-kanade` の組み立てとテストもしていない。

- [x] 1. SSP の動きを測る
- [x] 1.1 決まった応答を返す最小のゴーストを作る
  - 要求の ID で応答の文字列を選ぶ小さな YAYA の辞書を書き、design.md の「測り方」のとおり、選択肢から組を選べるようにする。書いた文字列がそのまま応答になるかを最初に確かめ、ならなければ同じ応答を返す別の手段に替える
  - 作ったゴーストと DLL はワークツリーの `target\` の下に置き、リポジトリに入れない
  - 完了の形: SSP の SHIORI のログに、`ErrorLevel` の無い 200 と、`warning` の付いた 200 が書いたとおりに出る。辞書の全文が `research.md` に在る
  - _Dispatch: standard — 測り方は設計に在るが、辞書を書き起こして動かす必要がある_
  - _Requirements: 1.1_
- [x] 1.2 表の組を全部測り、先へ進めるかを決める
  - design.md の「測る値と仮の答え」の組を 1 つずつ流し、台詞が出たか・エラーログ・知らせるレベルの設定・SSP の版を控える
  - `warning` か `critical` の台詞を SSP が再生しなければ、ここで止めて開発者に報告する。`username` か `OnTranslate` だけが違うときも、報告して決め直すまで止める
  - ほかの組が仮の答えと違うときは、表の「外れたら」の欄のとおり design.md と requirements.md を直してから進む
  - 完了の形: `research.md` に、組ごとの結果・仮の答えとの違い・先へ進めるかどうかの判定が書いてある
  - _Depends: 1.1_
  - _Dispatch: standard — 結果を読み取り、判定と文書の直しをする_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.7, 2.1_

- [x] 2. `ErrorLevel` の付いた応答の値を使い、記録に残す
- [x] 2.1 値を使う条件を 1 つに書き、GET と他のゴーストからの NOTIFY の判定に使う
  - 条件は「204 を除く 200 番台で、値の見出しが在る」。エラーの判定を 204 の判定より先に行う順は保つ
  - 値を捨てる形を固定している今のテスト 2 件（`map_get_result_200_with_error_level_is_error` と、`carried_reply_keeps_the_status_and_headers_beside_the_get_judgment` の値の在る行）を、値が返る形に逆にする
  - 新しいテストのファイルに、状態 × 値 × レベルの表を GET（3.0 と SHIORI4・`SecurityLevel` つきの 1 組を含む）と NOTIFY で書く。期待値は表に直に書く。2.x がレベルを読まないことも確かめる
  - 先に着地した spec（`ondestroy-on-exit` など）のテストが、値と `ErrorLevel` の両方が在る応答をエラーと期待していれば、設計の「ほかの spec との順」の表に従い、ここで新しい決まりに直す。2.2 と 2.3 で落ちる相手のテストも、そのタスクの中で直す
  - 完了の形: `areka-shiori-client` のテストが通る。今の動きから変わるのは、設計の真理値表の 1 行目だけである。`areka-kanade` のテストは、先に着地した spec の物を除き、直さずに通る
  - _Depends: 1.2_
  - _Dispatch: standard — 判定の順と表のテストを書き起こす_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 2.1, 2.2, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 5.1, 5.2, 5.4_
- [x] 2.2 値を使った応答を 1 行記録し、同じ中身の 2 度目から段を下げる
  - 欄・名前・文は設計の表のとおりにする。制御文字を含む値でも 1 行に収める
  - 同じ接続で同じ中身なら DEBUG に下げる。覚える数が上限に達した後の新しい中身は WARN のままにする。文字コードの警告の集まりとは分けて持つ
  - GET の読みと、他のゴーストからの NOTIFY の成功の両方から呼ぶ。今の NOTIFY のテストは、呼び方の変わった所だけを直す
  - 完了の形: `areka-shiori-client` のテストで、値を使う応答では記録が 1 行だけ出て欄が合い、ほかの応答では 0 行である。同じ中身の 2 度目が DEBUG、上限の後の新しい中身が WARN になる
  - _Depends: 2.1_
  - _Dispatch: standard — 段の決まりと上限の扱いを新しく書く_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.5, 3.7, 3.8, 5.3, 5.4_
- [x] 2.3 ふつうの NOTIFY の応答に付いた `ErrorLevel` も記録する
  - 応答からレベルを読み、在れば状態と値によらず 2.2 と同じ記録を残す。結果はいつも成功で、台詞・状態・`Charset` は使わない。読めない応答では何も書かない
  - 応答を読まないことを本文で縛っている今のテスト 1 件を、成否と文字コードに使わないことを縛る形に直す
  - 完了の形: `areka-shiori-client` のテストで、レベルの付いた応答だけが 1 行の記録になり、400・500 でも成功のままで、交渉の文字コードが変わらない。`areka-kanade` のテストが通る
  - _Depends: 2.2_
  - _Dispatch: standard — 今まで読まなかった応答を読む道を足す_
  - _Requirements: 3.6, 3.7, 4.6, 5.2, 5.3, 5.4_

- [x] 3. コードの説明を新しい決まりに合わせる
  - 設計の「説明の直し」の表の全部を直す。spec の名前と要件の番号は書かない。`shiori3.rs` の説明に、見出しの個数を数える検査に当たる綴りを書かない
  - 完了の形: 「`ErrorLevel` が付けばいつもエラー」「NOTIFY の応答は読まない」と読める説明が、表の所に残っていない。`areka-shiori-client`・`areka-kanade`・`areka-ghost` のテストが通る
  - _Depends: 2.3_
  - _Dispatch: mechanical — 直す所と中身は設計の表に在る_
  - _Requirements: 4.6_

- [x] 4. 決めの文書を合わせる
- [x] 4.1 (P) 互換の対応表を直す
  - SHIORI のエラー応答・`OnTranslate`・片道のイベントの応答の 3 行を、設計の下書きで直す。SSP で測った結果と版を根拠に足す
  - 正典との違いとして、画面に出さず記録だけに残すことを、開発者の決めの日付と理由つきで書く。エラー応答を致命の失敗にしない決めは残す
  - 前の決まり（片道の応答は読まずに捨てる）を改めた点もここに書く。完了した spec の文書は直さない
  - 完了の形: `doc/compat-architecture.md` の 3 行が、2 の実装と 1.2 の結果に合っている
  - _Boundary: `doc/compat-architecture.md`_
  - _Depends: 1.2, 2.3_
  - _Dispatch: mechanical — 文の下書きは設計に在る_
  - _Requirements: 6.1, 6.4_
- [x] 4.2 (P) 網羅台帳とその写しを直し、報告を作り直す
  - 直す順と文は設計の「Documents」に従う。`ErrorLevel` の行は `degraded` にし、開発者の決めの日付と理由を書く。4 行の担当の欄は変えない
  - 応答の `Charset` と `SecurityLevel` の行に在る、NOTIFY の応答を読まないという文も、設計の文に直す
  - `briefing-shiori.md` の冒頭の件数は変えず、調査時点の数だと断る 1 文を足す
  - 台帳の道具で報告 2 本を作り直し、検査とテストを設計の順で走らせる。台帳の頭の注記と `briefing-shiori.md` の写しが同じ文かは検査が見ないので、行単位で比べる
  - 完了の形: 台帳の検査が食い違い 0 件で終わり、`ukadoc-survey` の整合のテストが通り、変わった報告が 2 本だけである
  - _Boundary: `doc/ukadoc-coverage/`_
  - _Depends: 2.3_
  - _Dispatch: mechanical — 直す文と数は設計に在り、残りは道具が作る_
  - _Requirements: 6.2, 6.3, 6.4, 6.5_
- [x] 4.3 先に着地した相手の、古くなった説明とテストを直す
  - `shiori-capability-notify`・`ondestroy-on-exit`・`mcp-shiori-query`・`ghost-communicate` のうち、先に着地した物を確かめ、設計の「ほかの spec との順」の表の右の欄を行う。着地していない相手には触らない
  - `mcp-shiori-query` は着地した。`doc/ssp-mcp/areka-tools.md` の「エラー応答とは」の項を、設計の「`query_shiori` の説明」の文に直す。値とレベルの両方が在る応答が成功になり、記録も 1 行出ることを、2 のテストが確かめているかを見て、不足だけをここで足す
  - 完了の形: 4 本のそれぞれについて、着地の有無と、直した所（無ければ無い）が `research.md` に書いてある。コードかテストを直したときは、そのクレートのテストが通る。台帳を直したときは、4.2 の道具と検査をもう 1 度走らせる
  - _Depends: 3, 4.1, 4.2_
  - _Dispatch: standard — 着地の状況で直す所が変わる_
  - _Requirements: 6.1, 6.2_

- [x] 5. 実機で確かめる
  - 1.1 のゴーストを areka で動かし、1.2 と同じ組で、台詞が SSP と同じに出ること、記録が 1 行出ること、同じ組の 2 度目が既定の記録に出ないことを見る
  - 辞書に誤りを入れた YAYA と里々の検体で、台詞が消えずに記録が出ること、会話中の NOTIFY で起きたエラーも記録に出ることを見る
  - `get_log` でも同じ記録が読めることを見る
  - 完了の形: 上の確かめが全部通り、`research.md` に、組と検体ごとの結果と、SSP との違いの有無が書いてある。違いは、1.2 で受け入れて `doc/compat-architecture.md` に書いた物だけである。ほかの違いや記録の欠けが在れば、完了にせず、原因の在るタスクへ戻って直す
  - _Depends: 3, 4.3_
  - _Dispatch: standard — 実機の記録を読んで判定する_
  - _Requirements: 1.1, 1.2, 2.1, 3.1, 3.6, 3.7_

## Implementation Notes

- 1.2: SSP 2.9.53 の動きは全部の組で仮の答えのとおりだった（`research.md` の 17 章）。測る道具とゴーストは `target\error-level-ghost\` に在り、5 でも同じゴーストを使う。`none` の走りの `T50` の出力には SSP に設定した個人の名前が入るので、リポジトリへ写さない。
- 1.2（範囲外・完了時の棚卸で起票する）: 会話中のふつうのイベント（`OnMouseDoubleClick` など）に空の `Value` が返ると、SSP は今の台詞を続けるが、areka は空の台本に入れ替える（`crates/areka-kanade/src/schedule/steady.rs` の `on_reply`。5 の実機の走りで確かめた）。`ErrorLevel` の無い応答で今も在る違いで、要件 1.4 の実装の後は `ErrorLevel` つきの応答にも及ぶ。
- 2.1・3: 新しいワークツリーでは、`areka-shiori-client` と `areka-ghost` のテストの前に、`cargo build -p areka-shiori-testdll-v4 -p areka-shiori-host -p areka-shiori-testdll --target i686-pc-windows-msvc` と `cargo build -p areka-shiori-host -p areka-shiori-testdll-v4 --target x86_64-pc-windows-msvc` が要る。
- 2.3: `the_plain_notify_never_reads_status_and_the_new_one_never_adopts` は `the_plain_notify_never_judges_by_the_reply_and_the_status_reading_one_never_adopts` に改名した。`notify`・`notify_with_headers`・`map_get_result`・`read_notify_status` の説明は 2.1 と 2.3 で直した。
- 5（範囲外・完了時の棚卸で起票する）: 403・501 の応答に `ErrorLevel` が無く `Value` が在ると、areka は再生し、SSP は再生しない（両方を実機で測った）。本 spec の前から在る違いで、`design.md` の Non-Goals により直していない。`doc/compat-architecture.md` の「SHIORI のエラー応答」の行に書いた。
- 最終検証（完了時に申し送る）: 未着地の `shiori-capability-notify`（`design.md` の 212・335 行）・`ondestroy-on-exit`（352・386 行）・`ghost-communicate`（331・706 行）の設計は、古い決まり（`ErrorLevel` の付いた応答は値ごと失敗になる・ふつうの NOTIFY の応答は読まずに捨てる）のままである。それぞれの `brief.md` へ、値を使う条件と、ふつうの NOTIFY でも `ErrorLevel` を記録することを申し送る。
- 完了時の棚卸: その場で解決 0 件。申し送り 3 件（`shiori-capability-notify`・`ondestroy-on-exit`・`ghost-communicate` の `brief.md`）。起票 1 件（`shiori-reply-value-gaps`。空の `Value` と 403・501 の 2 件をまとめた。どちらも承認済みの決めを変えるので、開発者の裁定が要る）。
- 完了時の全体テスト（`77f5e0082`・2026-12-31）: `alloc_talk_ways_tests` の 12 本中 3 本だけが赤で、ほかの 37 段は緑。ずれは 768 バイトで、起票済みの揺れ `alloc-talk-cage-flakes` と同じ大きさである。`crates/areka` に差分は無い。赤の 3 本を 1 本ずつ 3 回と、組の全体を 1 回、回し直して全部緑だった。開発者の指示で、申し送りをもって緑として扱った。記録を同 spec の `brief.md` に足した。
