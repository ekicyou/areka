# Requirements Document

## Project Description (Input)
areka 本体が落ちたとき、開発者と利用者が落ちた理由を知る手がかりは panic の知らせ（error の記録と OS の一時フォルダのファイル）である。本体の panic の受け手（`crates/areka/src/panic_report.rs` の `install()`）は、知らせのファイルを先に書き、その後に `event="panic"` の error の記録を出し、最後に前の受け手を呼ぶ。ところが、記録の層そのものの中で panic が起きると、その error の記録が同じ層へ入り直す。層が排他を持ったまま panic していれば受け手はそこで固まり、層の排他の外で panic していれば入り直した層がもう一度 panic して、受け手の中の panic でプロセスが前の受け手まで進まずに止まる。どちらでもファイルの知らせは先に書くので残るが、前の受け手（標準の panic の文と巻き戻し）まで進まない。

記録の層の中で panic が起きても、受け手が固まらず、二重の panic を起こさず、知らせのファイルを残して前の受け手まで進むようにする。層の外で起きたふつうの panic の記録（記録と `get_log` の控えに残る `event="panic"` の error）は今のまま残す。層の中の panic はテストだけの panic する層で決定論に再現し、固まらないことを固定する。詳細は `brief.md`（特に「2026-12-09 棚卸54の再測定」の節）。

## Introduction
この spec は、記録の層の中で起きた panic が panic の受け手を固めたり二重の panic でプロセスを止めたりしないようにするバグの直しである。利用者に見える変化は「記録の層の中で panic が起きたときにも、標準の panic の文が出て、今と同じ終わり方をする」ことだけで、ふつうの panic の知らせ（ファイルの名前と中身・記録の欄・`get_log` の控え）は変えない。

直し方は 4 つの案（受け手が「層の中」の印を見て記録を省く・記録の用事を別のスレッドへ渡す・層の排他を取れなければ捨てる・一時の宛先を据えたままにして tracing の再入の見張りを常に効かせる。4 つ目はギャップ分析 `research.md` で足した）から、1 つ目の「層の中」の印に決めた。記録の層に入っている間だけ areka 自身がスレッドごとの印を立て、panic の受け手は印が立っていれば記録を省く。印の立て方（層ごとに包むか購読者全体を包むか）は設計で決める。

この文書で使う語:
- **panic の受け手**: 本体が起動の先頭で据える panic の受け手（`panic_report::install()`）。知らせのファイルを書き、error の記録を出し、前の受け手を呼ぶ。
- **前の受け手**: panic の受け手を据える前に置かれていた受け手。標準の panic の文を標準エラーへ出す。
- **記録の層**: 本体がログの出口（`log_history::init()`）で全体の既定の受け手に重ねる層。標準出力の層・`get_log` の控えの層（履歴の層）・写しの窓の層の 3 つ。テストでは同じ形に積んだテストだけの層も含む。
- **層の中の panic**: 記録の層が購読者から呼ばれている最中（出来事を受ける・区間を作る・区間の欄を記録する・区間に入る・出る・閉じる・区間のつながりや番号の付け替えを伝える・出来事や区間を通すかを判定する）に、同じスレッドで起きた panic。呼び出し口の登録の最中（`register_callsite`・水準の見込み `max_level_hint`）は含めない。
- **ふつうの panic**: 層の中の panic でない panic。
- **知らせのファイル**: panic の受け手が panic 1 つにつき一時フォルダに新しく作る `areka-panic-<unix ミリ秒>-<pid>-<連番>.txt`（名前と中身の形は `windows-rs-boundary-prep` で決めたもの）。
- **入り直し**: 層の中の panic から panic の受け手が出した記録が、同じスレッドの同じ記録の層へもう一度届くこと。全体の既定の受け手だけで配られているとき（どのスレッドも一時の宛先を差し替えていないとき）に起きる。一時の宛先が差し替えられている間は、入り直した記録は宛先なしとして黙って落ちる。

## Boundary Context
- **In scope**:
  - panic の受け手の判断（層の中の panic で記録を出すか・どう出すか）。
  - 記録の層の入口（「層の中」の印を立てて下ろすこと）。
  - 層の中の panic を再現する決定論のテスト。
- **Out of scope**:
  - 知らせのファイルの名前と中身の形（`windows-rs-boundary-prep` で決めたもの）。
  - panic の後の終わり方（巻き戻し・終了コード。`panic = 'unwind'` のまま）。
  - 記録の層の働き（控えの件数とバイトの上限・種別の振り分け・残さない出所の表 `UNKEPT_TARGETS`・`get_log` の返し方・写しの窓・標準出力の出し方とフィルタ）を変えること。
  - wintf の例や pilot の panic の扱い。
  - 本物の記録の層に panic の道を作ること。
  - 層の中の panic を記録の層（`get_log` の控え・標準出力）へ残すこと。手がかりは知らせのファイルと前の受け手の標準の panic の文とする（別のスレッドから壊れた層へ流し直すと、同じ層がまた panic する連鎖の道ができるため）。
  - 呼び出し口の登録の最中（`register_callsite`・水準の見込み `max_level_hint`）の panic（今の層のフィルタは純粋な関数で、その最中は tracing の全体の錠を持つ別の扱いになるため）。
- **Adjacent expectations**:
  - `windows-rs-boundary-prep`（着地済み）が置いた知らせのファイルと記録の欄を、この spec はそのまま使う。
  - `audit-app-leftovers`・`clippy-199-lints` は `crates/areka-session/src/log_history.rs` を分け合うので、この spec と同じウェーブに置かない（ウェーブ C40 には入っていない）。
  - ウェーブ C40 のほかの 5 本（`taskbar-button`・`balloon-scroll-fade`・`idle-talk-growth-followup`・`reactor-popup-menu`・`element-animation-easing`）とは触るファイルが重ならない。

## Requirements

### Requirement 1: 層の中の panic で固まらず前の受け手まで進む
**Objective:** As an areka の利用者と開発者, I want 記録の層の中で panic が起きても panic の受け手が最後まで進むこと, so that 標準の panic の文と今と同じ終わり方が失われず、落ちた理由を追える

#### Acceptance Criteria
1. If 記録の層の中で panic が起きた, then the panic の受け手 shall 固まらずに処理を終え、前の受け手を 1 度呼ぶ。
2. If 記録の層が排他を持ったまま panic した, then the panic の受け手 shall その排他が解かれるのを待たずに前の受け手まで進む。
3. If 記録の層の排他の外で panic が起きた, then the panic の受け手 shall 受け手の中で 2 度目の panic を起こさず（入り直した層がもう一度 panic してプロセスが止まることを含む）、前の受け手まで進む。
4. The panic の受け手 shall 1〜3 を、記録の層の 3 つ（外のクレートの標準出力の層・履歴の層・写しの窓の層）のどれで panic が起きても満たす。
5. The panic の受け手 shall 1〜3 を、ほかのスレッドが一時の宛先を差し替えているかどうか（入り直しが起きる配り方か、入り直した記録が落ちる配り方か）に依らず満たす。
6. When 層の中の panic で前の受け手まで進んだ, the areka 本体 shall 今と同じ巻き戻しと終わり方（終了コードを含む）を続ける。

### Requirement 2: 知らせのファイルは必ず残す
**Objective:** As an areka の開発者, I want 記録の層の状態に関わらず知らせのファイルが残ること, so that 記録の層が壊れていても落ちた場所と中身を後から読める

#### Acceptance Criteria
1. If 記録の層の中で panic が起きた, then the panic の受け手 shall ふつうの panic と同じ名前と中身の形の知らせのファイルを一時フォルダに 1 つ残す。
2. The panic の受け手 shall 知らせのファイルを、記録の層の状態（排他を持ったまま止まっている・panic している）に左右されずに書き終える。
3. If 層の中の panic で知らせのファイルを書けなかった, then the panic の受け手 shall 固まらず、2 度目の panic を起こさず、前の受け手まで進む（前の受け手の標準の panic の文が残る手がかりになる。ほかの逃げ道は足さない）。
4. The panic の受け手 shall 知らせのファイルの名前と中身の形を今から変えない。

### Requirement 3: ふつうの panic の記録は今のまま
**Objective:** As an areka の開発者, I want 層の外で起きた panic が今と同じく記録と `get_log` の控えに残ること, so that 直しの後も MCP の `get_log` と標準出力から panic を追える

#### Acceptance Criteria
1. When ふつうの panic が起きた, the panic の受け手 shall 今と同じ欄（`event="panic"`・`thread`・`location`・`message`、および `report` か `report_error` のどちらか）の error の記録を 1 件出す。
2. When ふつうの panic が起きた, the areka 本体 shall その記録を `get_log` の error 種別の控えと標準出力に残す。
3. When ふつうの panic が起きた, the panic の受け手 shall その記録を前の受け手を呼ぶ前に記録の層へ渡し終える（その panic でプロセスが終わっても記録が残る）。
4. While ほかのスレッドで記録の層が出来事を受けている, when ふつうの panic が起きた, the panic の受け手 shall その panic をふつうの panic として扱い、記録を省かず落とさない。
5. When 層の中の panic が巻き戻しで捕まえられてそのスレッドが動き続けた, the 記録の層 shall その後の出来事を今と同じに受け、そのスレッドのその後の panic をふつうの panic として扱う。

### Requirement 4: 層の中の panic の記録の扱い
**Objective:** As an areka の開発者, I want 層の中の panic の記録が同じ層へ入り直さないこと, so that 壊れた層をもう一度通って受け手が止まる道が無い

#### Acceptance Criteria
1. If 記録の層の中で panic が起きた, then the panic の受け手 shall その panic の記録を、panic したスレッドの上で同じ記録の層へ入り直させない。
2. If 層の中の panic で記録の層への記録を出さなかった, then the panic の受け手 shall 知らせのファイル（要件 2）と前の受け手の標準の panic の文を、その panic の手がかりとして残す（記録の失敗を黙って捨てない）。
3. The panic の受け手 shall 層の中かどうかを、記録の層に入っている間だけ areka 自身が立てるスレッドごとの印で判断し、tracing の配り方の作りの細部（一時の宛先の有無で再入の見張りを飛ばすこと）に頼らない。

### Requirement 5: 決定論のテスト
**Objective:** As an areka の開発者, I want 層の中の panic を決定論のテストで再現して固定すること, so that 固まる道と二重の panic の道が戻ってきたらテストが赤になる

#### Acceptance Criteria
1. The 決定論のテスト shall 本物の記録の層に panic の道を作らず、テストだけの panic する層を積んで層の中の panic を再現する。
2. The 決定論のテスト shall 入り直しが同じ層へ届く配り方（全体の既定の受け手だけで配られ、どのスレッドも一時の宛先を差し替えていない状態）で層の中の panic を再現する。
3. The 決定論のテスト shall 層が排他を持ったまま panic する形と、層の排他の外で panic する形の両方を再現する。
4. When 層の中の panic を再現した, the 決定論のテスト shall 受け手が固まらないこと・2 度目の panic が起きないこと・前の受け手まで進んだこと・知らせのファイルが 1 つ残ったことを確かめる。
5. If 受け手が固まった, then the 決定論のテスト shall 決めた時間の内に赤で終わり、テストの走り全体を固めない。
6. The 決定論のテスト shall 直しの前の受け手では赤になることを、実装のときに 1 度示し、その証を実装の記録に残す（危険を確かに再現していることの証。直しの前の受け手をテストに常設しない）。
7. The 決定論のテスト shall ふつうの panic の記録（要件 3 の 1・2）が残ることを固定し、今の試験（`panic_report_tests.rs` の 8 本）を緑のまま保つ。
8. The 決定論のテスト shall 走る順・並べて回すほかのテスト・時間の揺れに依らず同じ結果を出す。
9. The 決定論のテスト shall 知らせのファイルをワークツリーの `target` の下の一時の根に書き、OS の一時フォルダや `C:\` の直下を使わない。

### Requirement 6: 変更の範囲
**Objective:** As an areka の開発者, I want この直しが受け手と層の入口に閉じること, so that 同じウェーブのほかの spec と触る所が重ならず、依存も変わらない

#### Acceptance Criteria
1. The areka ワークスペース shall 新しいクレートを足さない。`Cargo.toml` と `Cargo.lock` の変更は、すでに間接の依存として入っている `tracing-core` 0.1.36 を直の依存に上げる分（ワークスペースの表の 1 行・`areka-session` の 1 行・`Cargo.lock` の `areka-session` の依存の 1 項目）だけに限る（包みが `current_span` の戻り値 `tracing_core::span::Current` に名前を付けるため。`tracing` も `tracing-subscriber` もこの型を出さない）。
2. The areka ワークスペース shall 触るファイルを `crates/areka/src/panic_report.rs` とその兄弟のテスト、層の入口の印のための `crates/areka-session/src/log_history.rs` とその兄弟のテスト（上限の試験 `log_history_cap_tests.rs` ほか）に限る。
3. The areka ワークスペース shall 本体の `main.rs` の panic の受け手を据える順（ログの出口より先）を変えない。
4. The areka ワークスペース shall 記録の層の働き（Boundary Context の Out of scope に挙げたもの）を変えず、`log_history` の今の試験を緑のまま保つ。
